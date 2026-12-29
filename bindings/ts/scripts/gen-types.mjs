// Generates types/drawnw.d.ts from the drawnw JSON Schema, and types/layout.d.ts from the
// drawnw-layout JSON Schema.
//
// The schema is taken from `drawnw-check --print-schema`, i.e. the schema embedded in the
// checker and read by drawnw-syntax, so the types always match what the checker validates.
//
// Usage: node scripts/gen-types.mjs [--check]
//   --check  fail if the types are not up to date (for CI)
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compile } from "json-schema-to-typescript";

const check = process.argv.includes("--check");

/** The schema embedded in the checker (`drawnw-check <flag>`). */
function schemaOf(flag) {
  return JSON.parse(
    execFileSync("cargo", ["run", "--quiet", "-p", "drawnw-cli", "--", flag], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
    }),
  );
}

const targets = [
  {
    file: "types/drawnw.d.ts",
    flag: "--print-schema",
    name: "DrawnwDocument",
    banner: [
      " * Types of a drawnw document, generated from the drawnw JSON Schema (drawnw/spec).",
      " * Do not edit: run `npm run gen:types` in bindings/ts.",
      " *",
      " * The schema cannot express every rule (see docs/spec.md of drawnw/spec); use `check` for those.",
    ],
  },
  {
    file: "types/layout.d.ts",
    flag: "--print-layout-schema",
    name: "DrawnwLayoutDocument",
    banner: [
      " * Types of a drawnw-layout file (a view), generated from the drawnw-layout JSON Schema (drawnw/spec).",
      " * Do not edit: run `npm run gen:types` in bindings/ts.",
      " *",
      " * Matching a view with its drawnw file is not expressed here; use `checkLayout` for it.",
    ],
  },
];

let stale = false;
for (const t of targets) {
  const out = fileURLToPath(new URL(`../${t.file}`, import.meta.url));
  const schema = schemaOf(t.flag);
  // The schema's title names the file format; the root type is the whole document.
  schema.title = t.name;
  const ts = await compile(schema, t.name, {
    bannerComment: ["/**", ...t.banner, " */"].join("\n"),
    additionalProperties: false,
    unreachableDefinitions: true,
    style: { singleQuote: false, semi: true, printWidth: 100 },
  });
  if (check) {
    let current = "";
    try {
      current = readFileSync(out, "utf8");
    } catch {}
    if (current !== ts) {
      console.error(`${t.file} is out of date. Run \`npm run gen:types\` in bindings/ts.`);
      stale = true;
    } else {
      console.log(`${t.file} is up to date`);
    }
  } else {
    writeFileSync(out, ts);
    console.log(`wrote ${out}`);
  }
}
if (stale) process.exit(1);
