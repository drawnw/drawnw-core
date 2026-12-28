// Type-checked with moduleResolution "nodenext": the "node" condition (no init).
import { applyEdits, check, parse, type ApplyEditsResult, type CheckResult, type Edit, type ParseResult } from "@drawnw/core";
import type { DrawnwDocument } from "@drawnw/core/types";

const r: CheckResult = check("drawnw: '0.3.0'", "en");
const p: ParseResult = parse("drawnw: '0.3.0'");
const doc = p.value as DrawnwDocument;
console.log(r.errorCount, doc.network.id, doc.network.name);
const edits: Edit[] = [{ op: "set", pointer: "/network/name", value: "n" }, { op: "remove", pointer: "/areas/0" }];
const a: ApplyEditsResult = applyEdits("drawnw: '0.3.0'", edits, "ja");
console.log(a.ok, a.src, a.value);
