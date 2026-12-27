// Type-checked with moduleResolution "nodenext": the "node" condition (no init).
import { check, parse, type CheckResult, type ParseResult } from "@drawnw/core";
import type { DrawnwDocument } from "@drawnw/core/types";

const r: CheckResult = check("drawnw: '0.3.0'", "en");
const p: ParseResult = parse("drawnw: '0.3.0'");
const doc = p.value as DrawnwDocument;
console.log(r.errorCount, doc.network.id, doc.network.name);
