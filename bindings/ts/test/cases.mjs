// Test cases shared by the Node.js and web builds: both must behave the same.
import assert from "node:assert/strict";

export function run(w) {
  const ok = w.check('drawnw: "0.4.0"\nnetwork: { id: t }\n', "en");
  assert.deepEqual(ok, { ok: true, errorCount: 0, warningCount: 0, diagnostics: [] });

  const bad = w.check('drawnw: "0.4.0"\nnetwork: { id: t }\ndevices:\n  - { id: d, area: x }\n', "ja");
  assert.equal(bad.ok, false);
  assert.equal(bad.diagnostics[0].rule, "R-1");
  assert.equal(bad.diagnostics[0].pointer, "/devices/0/area");
  assert.equal(bad.diagnostics[0].span.start.line, 4);
  assert.match(bad.diagnostics[0].message, /areas\[\]\.id に存在しません/);

  assert.match(w.checkText("drawnw: 0.3\nnetwork: { id: t }\n", "f.yaml", "en"), /without quotes/);
  assert.ok(w.schema().$defs.Link);

  const parsed = w.parse('# note\ndrawnw: "0.4.0"\nnetwork: { id: t }\nextra: [1, 2]\n', "en");
  assert.deepEqual(parsed, {
    ok: true,
    value: { drawnw: "0.4.0", network: { id: "t" }, extra: [1, 2] },
    hasComments: true,
    diagnostics: [],
  });
  assert.equal(w.parse('a: "x # y"\n').hasComments, false);

  const src = '# note\ndrawnw: "0.4.0"\nnetwork: { id: t }  # the network\n';
  const edited = w.applyEdits(src, [{ op: "set", pointer: "/network/name", value: "本社" }], "ja");
  assert.deepEqual(edited, {
    ok: true,
    src: '# note\ndrawnw: "0.4.0"\nnetwork: { id: t, name: 本社 }  # the network\n',
    value: { drawnw: "0.4.0", network: { id: "t", name: "本社" } },
    diagnostics: [],
  });
  const added = w.applyEdits(src, [{ op: "set", pointer: "/devices", value: [] }, { op: "insert", pointer: "/devices/-", value: { id: "d" } }]);
  assert.equal(added.ok, true);
  assert.deepEqual(added.value.devices, [{ id: "d" }]);
  const missing = w.applyEdits(src, [{ op: "remove", pointer: "/network/name" }], "ja");
  assert.equal(missing.ok, false);
  assert.equal(missing.src, src);
  assert.equal(missing.value, null);
  assert.equal(missing.diagnostics[0].rule, "EDIT");
  assert.equal(missing.diagnostics[0].pointer, "/network/name");
  assert.match(missing.diagnostics[0].message, /1 番目の編集/);
  assert.equal(w.applyEdits("a: &x 1\n", []).diagnostics[0].rule, "YAML");
  assert.throws(() => w.applyEdits(src, [{ op: "move", pointer: "/a" }]));

  const facts = {
    segments: [{ id: "s", ipv4: "10.0.1.0/24", ipv6: "2001:db8:1::/64" }],
    devices: [{ id: "d", interfaces: [{ id: "p", ipv4: "10.0.1.5/24", ipv6: "2001:db8:2::1" }, { id: "q", ipv4: "10.0.1.01" }, { id: "l2" }] }],
  };
  assert.deepEqual(w.taps(facts), [{ interface: "/devices/0/interfaces/0", segment: "s", addresses: [".5"] }]);
  assert.deepEqual(w.taps(null), []);
  assert.deepEqual(w.memberships(facts), [
    { interface: "/devices/0/interfaces/0", segment: "s", candidates: ["s"] },
    { interface: "/devices/0/interfaces/1", candidates: [] },
  ]);
  assert.equal(w.hostPart("10.0.10.1", "10.0.0.0/16", "ipv4"), ".10.1");
  assert.equal(w.hostPart("2001:db8:10::1", "2001:db8:10::/64", "ipv6"), "::1");
  assert.equal(w.hostPart("10.0.0.1/99", "10.0.0.0/24", "ipv4"), undefined);

  const view = 'drawnwLayout: "0.4.0"\nsource: n.yaml\nkind: diagram\ntitle: T\nlayout:\n  # a comment\n  - { device: d, row: 0, column: 0 }\n';
  const viewFacts = 'drawnw: "0.4.0"\nnetwork: { id: n }\ndevices:\n  - { id: d, area: a }\n';
  assert.deepEqual(w.checkLayout(view, viewFacts, "en"), { ok: true, errorCount: 0, warningCount: 0, diagnostics: [] });
  const unmatched = w.checkLayout(view, 'drawnw: "0.4.0"\nnetwork: { id: n }\n', "ja");
  assert.equal(unmatched.ok, true);
  assert.equal(unmatched.diagnostics[0].rule, "LW-2");
  assert.equal(unmatched.diagnostics[0].pointer, "/layout/0");
  assert.equal(w.checkLayout(view).warningCount, 0);
  assert.equal(w.checkLayout('drawnwLayout: "0.4.0"\n').diagnostics[0].rule, "SCHEMA");
  assert.equal(w.layoutSchema().title, "drawnw-layout");
  const moved = w.applyEdits(view, [{ op: "insert", pointer: "/layout/-", value: { column: 1, row: 0, device: "e" } }, { op: "set", pointer: "/show", value: { segments: ["s"] } }]);
  assert.equal(
    moved.src,
    'drawnwLayout: "0.4.0"\nsource: n.yaml\nkind: diagram\ntitle: T\nshow:\n  segments: [ s ]\nlayout:\n  # a comment\n  - { device: d, row: 0, column: 0 }\n  - { device: e, row: 0, column: 1 }\n',
  );

  const broken = w.parse("a: 1\na: 2\n", "ja");
  assert.equal(broken.ok, false);
  assert.equal(broken.value, null);
  assert.equal(broken.hasComments, false);
  assert.equal(broken.diagnostics[0].rule, "YAML");
  assert.equal(broken.diagnostics[0].span.start.line, 2);
}
