// Type-checked with moduleResolution "bundler": the web build (init first).
import init, { check, parse, type Diagnostic } from "@drawnw/core";
import type { DrawnwDocument, Endpoint } from "@drawnw/core/types";

await init();
const d: Diagnostic[] = check("drawnw: '0.3.0'").diagnostics;
const doc = parse("drawnw: '0.3.0'").value as DrawnwDocument;
const e: Endpoint = { unknown: true };
const n: Endpoint = { none: true };
console.log(d, doc.links?.[0]?.type, e, n, doc.areas?.[0]?.parent);
