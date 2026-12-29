//! Whether an interface's address is in a segment's network, and its host part there
//! (layout/spec.md §4 bus: B-4, H-1〜H-3). The checker's W-2 and W-5 read addresses the same way,
//! so a line to a bus is drawn exactly when the address is not reported as outside the segment.

use std::net::IpAddr;

use crate::cidr::Cidr;

/// The host part of the interface address `address` in the network `network`, or `None` when
/// it is not in that network: either cannot be read (W-2) or their first p bits differ.
/// `v6` selects the field (`ipv4` or `ipv6`); an address of the other family is not read.
///
/// The interface's own prefix length, if written, is not used: only the network's (p).
/// IPv4 drops the first ⌊p / 8⌋ octets (`.1`), IPv6 the first ⌊p / 16⌋ groups (`::1`);
/// when none or all would be dropped, the address is given as written (H-3).
pub fn host(address: &str, network: &str, v6: bool) -> Option<String> {
    let ip = Cidr::parse_interface(address, v6)?;
    let net = Cidr::parse(network, v6)?;
    if !net.contains(ip) {
        return None;
    }
    let p = usize::from(net.prefix);
    Some(match ip {
        IpAddr::V4(a) => {
            let drop = p / 8;
            if drop == 0 || drop == 4 {
                return Some(address.to_string());
            }
            let rest: Vec<String> = a.octets()[drop..].iter().map(u8::to_string).collect();
            format!(".{}", rest.join("."))
        }
        IpAddr::V6(a) => {
            let drop = p / 16;
            if drop == 0 || drop == 8 {
                return Some(address.to_string());
            }
            let rest = &a.segments()[drop..];
            let first = rest.iter().position(|&g| g != 0).unwrap_or(rest.len() - 1);
            let shown: Vec<String> = rest[first..].iter().map(|g| format!("{g:x}")).collect();
            format!("::{}", shown.join(":"))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_examples() {
        // layout/spec.md H-1〜H-3
        assert_eq!(
            host("10.0.10.1", "10.0.10.0/24", false).as_deref(),
            Some(".1")
        );
        assert_eq!(
            host("10.0.10.1", "10.0.0.0/16", false).as_deref(),
            Some(".10.1")
        );
        assert_eq!(
            host("192.168.1.65", "192.168.1.64/26", false).as_deref(),
            Some(".65")
        );
        assert_eq!(
            host("2001:db8:10::1", "2001:db8:10::/64", true).as_deref(),
            Some("::1")
        );
        assert_eq!(
            host("2001:db8:10::a:0:0", "2001:db8:10::/64", true).as_deref(),
            Some("::a:0:0")
        );
        assert_eq!(
            host("2001:db8:10::", "2001:db8:10::/64", true).as_deref(),
            Some("::0")
        );
        assert_eq!(
            host("10.0.0.1/8", "0.0.0.0/0", false).as_deref(),
            Some("10.0.0.1/8")
        );
        assert_eq!(
            host("10.0.0.1", "10.0.0.1/32", false).as_deref(),
            Some("10.0.0.1")
        );
    }

    #[test]
    fn uses_the_network_prefix_only() {
        assert_eq!(
            host("10.0.10.1/16", "10.0.10.0/24", false).as_deref(),
            Some(".1")
        );
        // A segment written with host bits (W-4) still has its network.
        assert_eq!(
            host("10.0.10.7", "10.0.10.1/24", false).as_deref(),
            Some(".7")
        );
        assert_eq!(
            host("2001:DB8:10::A", "2001:db8:10::/64", true).as_deref(),
            Some("::a")
        );
    }

    #[test]
    fn not_in_the_network() {
        for (a, n, v6) in [
            ("10.0.20.1", "10.0.10.0/24", false),
            // Not read, as W-2 does not read them.
            ("10.0.0.01", "10.0.0.0/24", false),
            ("10.0.0.1/99", "10.0.0.0/24", false),
            ("10.0.0.1", "10.0.0.0/99", false),
            ("10.0.0.1", "10.0.0.0", false),
            ("10.0.0.1", "10.0.0.0/024", false),
            ("2001:db8::1", "10.0.0.0/8", false),
            ("10.0.0.1", "10.0.0.0/8", true),
            ("host", "10.0.0.0/8", false),
        ] {
            assert_eq!(host(a, n, v6), None, "{a} {n}");
        }
    }

    #[test]
    fn zone_ids_are_read_as_the_checker_reads_them() {
        assert_eq!(
            host("fe80::1%eth0", "fe80::/64", true).as_deref(),
            Some("::1")
        );
        assert_eq!(host("2001:db8::1%eth0", "2001:db8::/64", true), None);
    }
}
