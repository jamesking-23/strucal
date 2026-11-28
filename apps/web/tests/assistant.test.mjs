// Unit tests for the assistant's pure logic (plain-text rule, parameter extraction, intent bank, vectors).
// Run with: npm test   (Node's built-in test runner; TypeScript sources are loaded with type stripping).
import { test } from "node:test";
import assert from "node:assert/strict";
import { toPlainText, isPlainText } from "../lib/assistant/plain.ts";
import * as P from "../lib/assistant/params.ts";
import { INTENTS, lexicalScores } from "../lib/assistant/intents.ts";
import { cosine, topK } from "../lib/assistant/vector.ts";

test("plain-text rule strips Markdown and LaTeX", () => {
  const raw = "## Result\n**Pass** with `η` = $\\frac{M_{Ed}}{M_{Rd}}$ \\times 1\n- item one\n* item two";
  const t = toPlainText(raw);
  assert.ok(isPlainText(t), t);
  assert.match(t, /^RESULT/);
  assert.match(t, /÷/);
  assert.match(t, /×/);
  assert.equal(toPlainText(t), t, "idempotent");
});

test("bar notation and spacing", () => {
  assert.deepEqual(P.bars("area of 4H20"), { n: 4, dia: 20 });
  assert.deepEqual(P.bars("3 no. T16 bars"), { n: 3, dia: 16 });
  assert.deepEqual(P.bars("H12 @ 150"), { n: 1, dia: 12, spacing: 150 });
  assert.deepEqual(P.bars("y10 at 200 centres"), { n: 1, dia: 10, spacing: 200 });
  assert.equal(P.bars("no bars here"), null);
});

test("materials, conversions, statics", () => {
  assert.equal(P.concreteFck("properties of C30/37"), 30);
  assert.equal(P.steelFy("fy of S355"), 355);
  assert.deepEqual(P.conversion("convert 100 kN to kips"), { value: 100, from: "kN", to: "kip" });
  assert.deepEqual(P.conversion("how many feet is 6 m"), { value: 6, from: "m", to: "ft" });
  assert.deepEqual(P.udl("moment for 10 kN/m over 6 m"), { w: 10, span: 6 });
  assert.deepEqual(P.udl("12 kN/m span 4500 mm"), { w: 12, span: 4.5 });
  assert.deepEqual(P.section("self weight of a 300x600 beam"), { b: 300, h: 600 });
  assert.deepEqual(P.gkqk("ULS load for gk 5 qk 3"), { gk: 5, qk: 3 });
  assert.deepEqual(P.assignment("set width to 300"), { phrase: "width", value: 300 });
});

test("cache keys and personal-number guard", () => {
  assert.deepEqual(P.keyNumbers("Is C30/37 ok for clause 6.4 with H16?"), ["#6.4", "C30/37", "H16"]);
  assert.ok(P.hasPersonalNumbers("my beam has 300 mm width"));
  assert.ok(P.hasPersonalNumbers("is 450 kN ok?"));
  assert.ok(!P.hasPersonalNumbers("what is lateral torsional buckling"));
  assert.ok(!P.hasPersonalNumbers("explain C30/37 concrete"));
});

test("intent bank shape", () => {
  assert.ok(INTENTS.some((i) => i.id === "greet_user") && INTENTS.some((i) => i.id === "help_menu"));
  for (const i of INTENTS) assert.ok(i.examples.length >= 4 && i.examples.length <= 8, `${i.id} has ${i.examples.length}`);
  assert.equal(new Set(INTENTS.map((i) => i.id)).size, INTENTS.length);
});

test("lexical fallback picks the obvious intent", () => {
  assert.equal(lexicalScores("export the calculation sheet")[0].id, "export_sheet");
  assert.equal(lexicalScores("which check governs")[0].id, "governing_check");
});

test("vectors", () => {
  assert.equal(cosine([1, 0], [1, 0]), 1);
  assert.equal(cosine([1, 0], [0, 1]), 0);
  assert.equal(topK([1, 0], [{ v: [0, 1], item: "a" }, { v: [1, 0.1], item: "b" }], 1)[0].item, "b");
});
