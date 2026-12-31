//! Message catalogue (Japanese / English).

use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

impl Lang {
    /// Parses a language tag such as `ja`, `ja-JP`, `ja_JP.UTF-8`, `en`, `en-US`.
    /// Anything that is not Japanese falls back to English.
    pub fn from_tag(tag: &str) -> Lang {
        if tag.trim().to_ascii_lowercase().starts_with("ja") {
            Lang::Ja
        } else {
            Lang::En
        }
    }
}

/// Top-level collections of a drawnw file that can be referenced by ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Areas,
    Devices,
    Clouds,
    Circuits,
    Segments,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Areas => "areas",
            Kind::Devices => "devices",
            Kind::Clouds => "clouds",
            Kind::Circuits => "circuits",
            Kind::Segments => "segments",
        }
    }
}

/// Every message the checker can emit. Rendering is deferred so one report can be shown in any language.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    // --- YAML stage ---
    YamlSyntax {
        info: String,
    },
    YamlDuplicateKey {
        key: String,
        first_line: usize,
    },
    YamlMultipleDocuments,
    YamlNonScalarKey,
    YamlUnsupportedTag {
        tag: String,
    },
    YamlTagMismatch {
        tag: String,
        text: String,
    },
    YamlNonFiniteFloat {
        text: String,
    },
    /// An anchor (`&`) or alias (`*`): drawnw files do not use them (spec ADR-0006).
    YamlAnchor,

    // --- editing (`applyEdits`); `n` is the 1-based number of the edit ---
    EditBadPointer {
        n: usize,
    },
    EditBadIndex {
        n: usize,
    },
    EditNotFound {
        n: usize,
    },
    EditNotAnArray {
        n: usize,
    },
    EditRoot {
        n: usize,
    },
    EditInternal {
        n: usize,
    },

    // --- schema stage ---
    UnknownField {
        field: String,
    },
    MissingField {
        field: String,
    },
    WrongType {
        expected: Vec<String>,
        actual: &'static str,
    },
    NotInEnum {
        options: Vec<String>,
    },
    NotConst {
        expected: String,
    },
    /// `drawnw: 0.1` written without quotes.
    VersionNotString {
        expected: String,
    },
    /// A version outside the line the schema accepts (`line` is like `0.4`).
    UnsupportedVersion {
        line: String,
    },
    TooFewItems {
        limit: u64,
    },
    TooManyItems {
        limit: u64,
    },
    DuplicateItems,
    BelowMinimum {
        limit: String,
    },
    AboveMaximum {
        limit: String,
    },
    BadEndpoint,
    /// A cell of a drawnw-layout file that does not name exactly one element.
    BadCell,
    SchemaOther {
        detail: String,
    },

    // --- drawnw-layout files: cells that do not match the facts (`LW-*`) ---
    /// LW-1: `element` is written as in the file (`device: rt01`); `first` is the index of its first cell.
    CellDuplicate {
        element: String,
        first: usize,
    },
    /// LW-2
    CellUnknown {
        element: String,
    },

    // --- semantic stage ---
    DuplicateId {
        kind: Kind,
        id: String,
        first_index: usize,
    },
    DuplicateInterface {
        device: String,
        id: String,
        first_index: usize,
    },
    UnknownRef {
        kind: Kind,
        id: String,
    },
    /// A-1: following `parent` from `area` comes back to it. `cycle` is preformatted (`a → b → a`).
    AreaCycle {
        area: String,
        cycle: String,
    },
    SameEndpoints,
    CloudInCable,
    CloudInWireless,
    CarrierWithoutDevice,
    UnknownNotCable {
        link_type: String,
    },
    NoneNotCable {
        link_type: String,
    },
    /// Both endpoints are `{ unknown: true }` / `{ none: true }` (in any combination).
    PlaceholderBothSides,
    SpeedWithNone,
    CarrierMissingCircuit,
    CircuitNotAllowed {
        link_type: String,
    },
    CableOnlyField {
        field: &'static str,
        link_type: String,
    },
    InterfaceReused {
        device: String,
        interface: String,
        first_link: usize,
    },
    CircuitReused {
        circuit: String,
        first_link: usize,
    },
    UndeclaredInterface {
        device: String,
        interface: String,
    },
    InvalidCidr {
        field: &'static str,
        value: String,
    },
    /// An interface address: CIDR, or an address without a prefix length.
    InvalidInterfaceAddress {
        field: &'static str,
        value: String,
    },
    Ipv6LinkLocal {
        value: String,
    },
    SegmentHostBits {
        value: String,
        network: String,
    },
    /// W-5: an interface whose addresses are in several segments' networks belongs to none.
    AmbiguousSegment {
        interface: String,
        /// Preformatted list such as `tokyo-lan, osaka-lan`.
        segments: String,
    },
    /// W-8: an interface address in no segment's network.
    AddressInNoSegment {
        address: String,
    },
    DecommissionedCircuit {
        circuit: String,
    },
    CableSameDevice {
        device: String,
    },
}

fn address_example(field: &str) -> &'static str {
    if field == "ipv6" {
        "2001:db8::1"
    } else {
        "192.0.2.1"
    }
}

fn cidr_example(field: &str) -> &'static str {
    if field == "ipv6" {
        "2001:db8::1/64"
    } else {
        "192.0.2.1/24"
    }
}

fn type_name(t: &str, lang: Lang) -> &str {
    match lang {
        Lang::En => t,
        Lang::Ja => match t {
            "string" => "文字列",
            "integer" => "整数",
            "number" => "数値",
            "boolean" => "真偽値",
            "array" => "配列",
            "object" => "オブジェクト",
            "null" => "null",
            other => other,
        },
    }
}

fn join_types(types: &[String], lang: Lang) -> String {
    let sep = match lang {
        Lang::En => " or ",
        Lang::Ja => " / ",
    };
    types
        .iter()
        .map(|t| type_name(t, lang))
        .collect::<Vec<_>>()
        .join(sep)
}

impl Msg {
    pub fn render(&self, lang: Lang) -> String {
        use Lang::{En, Ja};
        use Msg::*;
        let mut s = String::new();
        let _ = match (self, lang) {
            (YamlSyntax { info }, Ja) => write!(s, "YAML の構文エラー: {info}"),
            (YamlSyntax { info }, En) => write!(s, "YAML syntax error: {info}"),
            (YamlDuplicateKey { key, first_line }, Ja) => {
                write!(s, "キー \"{key}\" が重複しています ({first_line} 行目で定義済み)")
            }
            (YamlDuplicateKey { key, first_line }, En) => {
                write!(s, "duplicate key \"{key}\" (first defined on line {first_line})")
            }
            (YamlMultipleDocuments, Ja) => {
                write!(s, "1 つのファイルに書ける YAML 文書は 1 つだけです")
            }
            (YamlMultipleDocuments, En) => write!(s, "a file must contain exactly one YAML document"),
            (YamlNonScalarKey, Ja) => write!(s, "マッピングのキーは文字列でなければなりません"),
            (YamlNonScalarKey, En) => write!(s, "mapping keys must be scalars"),
            (YamlUnsupportedTag { tag }, Ja) => write!(s, "タグ {tag} は使えません"),
            (YamlUnsupportedTag { tag }, En) => write!(s, "unsupported tag {tag}"),
            (YamlTagMismatch { tag, text }, Ja) => {
                write!(s, "\"{text}\" はタグ {tag} の値として解釈できません")
            }
            (YamlTagMismatch { tag, text }, En) => {
                write!(s, "\"{text}\" is not a valid value for tag {tag}")
            }
            (YamlNonFiniteFloat { text }, Ja) => {
                write!(s, "\"{text}\" (無限大 / NaN) は使えません")
            }
            (YamlNonFiniteFloat { text }, En) => {
                write!(s, "\"{text}\" (infinity / NaN) is not supported")
            }
            (YamlAnchor, Ja) => write!(
                s,
                "アンカー (&) とエイリアス (*) は使えません。同じ内容をそれぞれの場所に書いてください"
            ),
            (YamlAnchor, En) => write!(
                s,
                "anchors (&) and aliases (*) cannot be used; write the same content in each place"
            ),

            (UnknownField { field }, Ja) => {
                write!(s, "項目 \"{field}\" はスキーマに定義されていません")
            }
            (UnknownField { field }, En) => {
                write!(s, "field \"{field}\" is not defined in the schema")
            }
            (MissingField { field }, Ja) => write!(s, "必須の項目 \"{field}\" がありません"),
            (MissingField { field }, En) => write!(s, "required field \"{field}\" is missing"),
            (WrongType { expected, actual }, Ja) => write!(
                s,
                "型が違います: {} が必要ですが、{} が書かれています",
                join_types(expected, lang),
                type_name(actual, lang)
            ),
            (WrongType { expected, actual }, En) => write!(
                s,
                "expected {}, found {}",
                join_types(expected, lang),
                actual
            ),
            (NotInEnum { options }, Ja) => {
                write!(s, "次のいずれかを指定してください: {}", options.join(", "))
            }
            (NotInEnum { options }, En) => write!(s, "must be one of: {}", options.join(", ")),
            (NotConst { expected }, Ja) => write!(s, "値は {expected} でなければなりません"),
            (NotConst { expected }, En) => write!(s, "value must be {expected}"),
            (VersionNotString { expected }, Ja) => write!(
                s,
                "バージョンは文字列 {expected} で書いてください (引用符がないと数値として読まれます)"
            ),
            (VersionNotString { expected }, En) => write!(
                s,
                "version must be the string {expected} (without quotes it is read as a number)"
            ),
            (EditBadPointer { n }, Ja) => {
                write!(s, "{n} 番目の編集: JSON Pointer は / で始めてください")
            }
            (EditBadPointer { n }, En) => write!(s, "edit {n}: a JSON Pointer starts with /"),
            (EditBadIndex { n }, Ja) => write!(s, "{n} 番目の編集: 配列の番号が正しくありません"),
            (EditBadIndex { n }, En) => write!(s, "edit {n}: not a valid array index"),
            (EditNotFound { n }, Ja) => write!(s, "{n} 番目の編集: 指している場所がありません"),
            (EditNotFound { n }, En) => write!(s, "edit {n}: nothing is at this pointer"),
            (EditNotAnArray { n }, Ja) => write!(s, "{n} 番目の編集: insert は配列にしか使えません"),
            (EditNotAnArray { n }, En) => write!(s, "edit {n}: insert works on arrays only"),
            (EditRoot { n }, Ja) => {
                write!(s, "{n} 番目の編集: 文書全体には insert / remove を使えません")
            }
            (EditRoot { n }, En) => write!(s, "edit {n}: cannot insert or remove the whole document"),
            (EditInternal { n }, Ja) => write!(
                s,
                "{n} 番目の編集: 書き換えた文書を読み直すと値が合いませんでした (drawnw-core の不具合)"
            ),
            (EditInternal { n }, En) => write!(
                s,
                "edit {n}: the edited text did not read back as the edited value (a bug in drawnw-core)"
            ),
            (UnsupportedVersion { line }, Ja) => write!(
                s,
                "この版には対応していません。\"{line}.0\" のように {line} の版を書いてください"
            ),
            (UnsupportedVersion { line }, En) => write!(
                s,
                "unsupported version; write a {line} version such as \"{line}.0\""
            ),
            (TooFewItems { limit }, Ja) => write!(s, "要素は {limit} 個以上必要です"),
            (TooFewItems { limit }, En) => write!(s, "must have at least {limit} item(s)"),
            (TooManyItems { limit }, Ja) => write!(s, "要素は {limit} 個以下にしてください"),
            (TooManyItems { limit }, En) => write!(s, "must have at most {limit} item(s)"),
            (DuplicateItems, Ja) => write!(s, "配列の要素が重複しています"),
            (DuplicateItems, En) => write!(s, "array items must be unique"),
            (BelowMinimum { limit }, Ja) => write!(s, "{limit} 以上の値を指定してください"),
            (BelowMinimum { limit }, En) => write!(s, "must be greater than or equal to {limit}"),
            (AboveMaximum { limit }, Ja) => write!(s, "{limit} 以下の値を指定してください"),
            (AboveMaximum { limit }, En) => write!(s, "must be less than or equal to {limit}"),
            (BadEndpoint, Ja) => write!(
                s,
                "端点は {{ device, interface }} / {{ cloud }} / {{ unknown: true }} / {{ none: true }} のいずれか 1 つの形で書いてください"
            ),
            (BadEndpoint, En) => write!(
                s,
                "an endpoint must be exactly one of {{ device, interface }}, {{ cloud }}, {{ unknown: true }} or {{ none: true }}"
            ),
            (BadCell, Ja) => write!(
                s,
                "cell は area / device / cloud / segment / unknown / none のいずれか 1 つで要素を指してください"
            ),
            (BadCell, En) => write!(
                s,
                "a cell must name exactly one element: area, device, cloud, segment, unknown or none"
            ),
            (CellDuplicate { element, first }, Ja) => write!(
                s,
                "{element} の cell が重なっています。layout[{first}] の cell が使われ、この cell は無視されます"
            ),
            (CellDuplicate { element, first }, En) => write!(
                s,
                "another cell of {element}: the cell at layout[{first}] is used and this one is ignored"
            ),
            (CellUnknown { element }, Ja) => write!(
                s,
                "{element} は drawnw ファイルにないため、この cell は無視されます (ID を変えたか、要素を消しましたか)"
            ),
            (CellUnknown { element }, En) => write!(
                s,
                "{element} is not in the drawnw file, so this cell is ignored (was its ID changed or the element removed?)"
            ),
            (SchemaOther { detail }, Ja) => write!(s, "スキーマ違反: {detail}"),
            (SchemaOther { detail }, En) => write!(s, "schema violation: {detail}"),

            (DuplicateId { kind, id, first_index }, Ja) => write!(
                s,
                "{k}[].id \"{id}\" が重複しています ({k}[{first_index}] で定義済み)",
                k = kind.key()
            ),
            (DuplicateId { kind, id, first_index }, En) => write!(
                s,
                "duplicate {k}[].id \"{id}\" (first defined at {k}[{first_index}])",
                k = kind.key()
            ),
            (DuplicateInterface { device, id, first_index }, Ja) => write!(
                s,
                "機器 \"{device}\" の IF の id \"{id}\" が重複しています (interfaces[{first_index}] で定義済み)"
            ),
            (DuplicateInterface { device, id, first_index }, En) => write!(
                s,
                "duplicate interface id \"{id}\" on device \"{device}\" (first defined at interfaces[{first_index}])"
            ),
            (UnknownRef { kind, id }, Ja) => {
                write!(s, "\"{id}\" は {}[].id に存在しません", kind.key())
            }
            (UnknownRef { kind, id }, En) => {
                write!(s, "\"{id}\" is not defined in {}[].id", kind.key())
            }
            (AreaCycle { area, cycle }, Ja) => write!(
                s,
                "エリア \"{area}\" の parent をたどると自分自身に戻ります ({cycle})"
            ),
            (AreaCycle { area, cycle }, En) => write!(
                s,
                "following parent from area \"{area}\" leads back to itself ({cycle})"
            ),
            (SameEndpoints, Ja) => write!(s, "2 つの端点が同一です"),
            (SameEndpoints, En) => write!(s, "both endpoints are identical"),
            (CloudInCable, Ja) => write!(
                s,
                "cable の端点には機器の IF を指定してください (クラウドは carrier でのみ使えます)"
            ),
            (CloudInCable, En) => write!(
                s,
                "cable endpoints must be device interfaces (clouds are only allowed on carrier links)"
            ),
            (CloudInWireless, Ja) => {
                write!(s, "wireless の端点は両側とも機器の IF でなければなりません")
            }
            (CloudInWireless, En) => {
                write!(s, "both endpoints of a wireless link must be device interfaces")
            }
            (CarrierWithoutDevice, Ja) => {
                write!(s, "carrier の端点の少なくとも片側は機器の IF でなければなりません")
            }
            (CarrierWithoutDevice, En) => {
                write!(s, "at least one endpoint of a carrier link must be a device interface")
            }
            (UnknownNotCable { link_type }, Ja) => write!(
                s,
                "接続先不明の端点 {{ unknown: true }} は cable でのみ使えます ({link_type} には使えません)"
            ),
            (UnknownNotCable { link_type }, En) => write!(
                s,
                "{{ unknown: true }} endpoints are only allowed on cable links, not on {link_type}"
            ),
            (NoneNotCable { link_type }, Ja) => write!(
                s,
                "接続先なしの端点 {{ none: true }} は cable でのみ使えます ({link_type} には使えません)"
            ),
            (NoneNotCable { link_type }, En) => write!(
                s,
                "{{ none: true }} endpoints are only allowed on cable links, not on {link_type}"
            ),
            (PlaceholderBothSides, Ja) => write!(
                s,
                "両方の端点を接続先不明 {{ unknown: true }} / 接続先なし {{ none: true }} にすることはできません (片側のみ)"
            ),
            (PlaceholderBothSides, En) => write!(
                s,
                "only one endpoint may be {{ unknown: true }} or {{ none: true }}"
            ),
            (SpeedWithNone, Ja) => write!(
                s,
                "接続先なしの端点 {{ none: true }} を含む link には speed を指定できません (リンクが確立していないため速度は観測できません)"
            ),
            (SpeedWithNone, En) => write!(
                s,
                "speed is not allowed on a link with a {{ none: true }} endpoint (no link is established, so no speed can be observed)"
            ),
            (CarrierMissingCircuit, Ja) => write!(s, "carrier には circuit が必須です"),
            (CarrierMissingCircuit, En) => write!(s, "carrier links require a circuit"),
            (CircuitNotAllowed { link_type }, Ja) => {
                write!(s, "circuit は carrier でのみ指定できます ({link_type} には指定できません)")
            }
            (CircuitNotAllowed { link_type }, En) => {
                write!(s, "circuit is only allowed on carrier links, not on {link_type}")
            }
            (CableOnlyField { field, link_type }, Ja) => {
                write!(s, "{field} は cable でのみ指定できます ({link_type} には指定できません)")
            }
            (CableOnlyField { field, link_type }, En) => {
                write!(s, "{field} is only allowed on cable links, not on {link_type}")
            }
            (InterfaceReused { device, interface, first_link }, Ja) => write!(
                s,
                "機器 \"{device}\" の IF \"{interface}\" は links[{first_link}] ですでに使われています (cable / carrier の端点には 1 回しか使えません)"
            ),
            (InterfaceReused { device, interface, first_link }, En) => write!(
                s,
                "interface \"{interface}\" of device \"{device}\" is already used by links[{first_link}] (a port can terminate only one cable / carrier link)"
            ),
            (CircuitReused { circuit, first_link }, Ja) => write!(
                s,
                "回線 \"{circuit}\" は links[{first_link}] ですでに使われています (1 回線につき link は 1 つ)"
            ),
            (CircuitReused { circuit, first_link }, En) => write!(
                s,
                "circuit \"{circuit}\" is already used by links[{first_link}] (one circuit per link)"
            ),
            (UndeclaredInterface { device, interface }, Ja) => write!(
                s,
                "IF \"{interface}\" は機器 \"{device}\" の interfaces に宣言されていません (表記の揺れや書き間違いではありませんか)"
            ),
            (UndeclaredInterface { device, interface }, En) => write!(
                s,
                "interface \"{interface}\" is not declared in the interfaces of device \"{device}\" (possible typo or naming mismatch)"
            ),
            (InvalidCidr { field, value }, Ja) => write!(
                s,
                "\"{value}\" は {field} の CIDR 形式 (例: {}) として正しくありません",
                cidr_example(field)
            ),
            (InvalidCidr { field, value }, En) => write!(
                s,
                "\"{value}\" is not a valid {field} CIDR (e.g. {})",
                cidr_example(field)
            ),
            (InvalidInterfaceAddress { field, value }, Ja) => write!(
                s,
                "\"{value}\" は {field} のアドレス (例: {} または {}) として正しくありません",
                address_example(field),
                cidr_example(field)
            ),
            (InvalidInterfaceAddress { field, value }, En) => write!(
                s,
                "\"{value}\" is not a valid {field} address (e.g. {} or {})",
                address_example(field),
                cidr_example(field)
            ),
            (Ipv6LinkLocal { value }, Ja) => write!(
                s,
                "\"{value}\" はリンクローカルアドレス (fe80::/10) です (自動で付くリンクローカルアドレスは書きません)"
            ),
            (Ipv6LinkLocal { value }, En) => write!(
                s,
                "\"{value}\" is a link-local address (fe80::/10); automatically assigned link-local addresses are not recorded"
            ),
            (SegmentHostBits { value, network }, Ja) => write!(
                s,
                "セグメントのアドレス \"{value}\" にホスト部があります (ネットワークアドレス \"{network}\" の誤りではありませんか)"
            ),
            (SegmentHostBits { value, network }, En) => write!(
                s,
                "segment address \"{value}\" has host bits set (did you mean the network address \"{network}\"?)"
            ),
            (AmbiguousSegment { interface, segments }, Ja) => write!(
                s,
                "IF \"{interface}\" のアドレスが複数のセグメント ({segments}) の範囲内にあるため、どのセグメントにも属しません"
            ),
            (AmbiguousSegment { interface, segments }, En) => write!(
                s,
                "the addresses of interface \"{interface}\" are in more than one segment ({segments}), so it belongs to none"
            ),
            (AddressInNoSegment { address }, Ja) => write!(
                s,
                "アドレス \"{address}\" は、どのセグメントの範囲にも入りません (セグメントにこのネットワークの ipv4 / ipv6 を書くと、そのセグメントに属します)"
            ),
            (AddressInNoSegment { address }, En) => write!(
                s,
                "address \"{address}\" is in no segment's network (write the network as a segment's ipv4 / ipv6 for the interface to belong to it)"
            ),
            (DecommissionedCircuit { circuit }, Ja) => write!(
                s,
                "解約済み (status: decommissioned) の回線 \"{circuit}\" を参照しています (links には現在ある接続を記録します)"
            ),
            (DecommissionedCircuit { circuit }, En) => write!(
                s,
                "circuit \"{circuit}\" is decommissioned but referenced by a link (links record existing connections)"
            ),
            (CableSameDevice { device }, Ja) => write!(
                s,
                "cable が同じ機器 \"{device}\" の IF 同士を結んでいます (機器 ID の書き間違いではありませんか)"
            ),
            (CableSameDevice { device }, En) => write!(
                s,
                "cable connects two interfaces of the same device \"{device}\" (possible typo in a device ID)"
            ),
        };
        s
    }
}
