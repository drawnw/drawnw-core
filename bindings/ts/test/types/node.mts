// Type-checked with moduleResolution "nodenext": the "node" condition (no init).
import { applyEdits, check, checkLayout, hostPart, layoutSchema, memberships, parse, taps, type ApplyEditsResult, type CheckResult, type Edit, type ParseResult, type Membership, type Tap } from "@drawnw/core";
import type { DrawnwDocument } from "@drawnw/core/types";
import type { DrawnwLayoutDocument } from "@drawnw/core/layout/types";

const r: CheckResult = check("drawnw: '0.4.0'", "en");
const p: ParseResult = parse("drawnw: '0.4.0'");
const doc = p.value as DrawnwDocument;
console.log(r.errorCount, doc.network.id, doc.network.name);
const edits: Edit[] = [{ op: "set", pointer: "/network/name", value: "n" }, { op: "remove", pointer: "/areas/0" }];
const a: ApplyEditsResult = applyEdits("drawnw: '0.4.0'", edits, "ja");
console.log(a.ok, a.src, a.value);
const t: Tap[] = taps(p.value);
const h: string | undefined = hostPart("10.0.0.1", "10.0.0.0/24", "ipv4");
console.log(t[0]?.addresses, h);
const v = parse("drawnwLayout: '0.4.0'").value as DrawnwLayoutDocument;
const c: CheckResult = checkLayout("drawnwLayout: '0.4.0'", "drawnw: '0.4.0'", "ja");
console.log(v.title, v.layout?.[0]?.row, c.ok, checkLayout("x").ok, layoutSchema());
const m: Membership[] = memberships(p.value);
console.log(m[0]?.segment, m[0]?.candidates);
