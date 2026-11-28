// Tier 1 deterministic functions. Every app command, lookup or calculation the offline router can perform is a
// typed function here; numbers always come from the Rust engine (Engine.quick / module runs), never from text
// generation. Each handler extracts its parameters first and asks for them when they are missing.
import type { Engine } from "../engine";
import type { FormValues, ModDef, ModResult } from "../types";
import type { IntentId } from "./intents";
import * as P from "./params";
import { toPlainText } from "./plain";

export type ExportKind = "html" | "doc" | "print";

/** What the assistant may do in the app. Implemented by the workbench page. */
export interface AssistantApp {
  engine: Engine;
  module: ModDef;
  values: FormValues;
  result: ModResult | null;
  setModule(id: string): void;
  setValue(key: string, value: number): void;
  exportSheet(kind: ExportKind): void;
  reset(): void;
  toggleTheme(): void;
  navigate(path: string): void;
}

const MODULE_WORDS: Record<string, string[]> = {
  combos: ["load combination", "combinations", "combos", "load case"],
  beam: ["rc beam", "concrete beam", "reinforced beam", "reinforced concrete beam"],
  steelbeam: ["steel beam", "i beam", "universal beam", "ub", "rolled beam", "girder"],
  steelcol: ["steel column", "steel strut", "uc column"],
  beamcol: ["beam column", "beam-column", "combined axial and bending", "axial and moment steel"],
  steeltension: ["tension member", "steel tie", "tie member", "steel tension"],
  baseplate: ["base plate", "baseplate", "column base"],
  timber: ["timber beam", "joist", "wooden beam"],
  timbercol: ["timber column", "timber post", "wooden column"],
  timbertension: ["timber tension", "timber tie"],
  masonry: ["masonry", "blockwork", "brick wall", "block wall", "masonry wall"],
  retaining: ["retaining wall", "cantilever wall"],
  raft: ["raft", "mat foundation"],
  bolted: ["bolted connection", "bolts", "bolt group", "lap joint"],
  weld: ["fillet weld", "weld"],
  column: ["rc column", "concrete column", "reinforced column"],
  wall: ["rc wall", "concrete wall", "shear wall"],
  slab: ["one-way slab", "one way slab", "slab"],
  twoway: ["two-way slab", "two way slab", "2-way slab", "two-way"],
  punching: ["punching", "punching shear", "flat slab"],
  torsion: ["torsion", "torsional"],
  prestressed: ["prestressed", "pre-stressed", "post-tensioned", "pretensioned", "pt beam", "prestress"],
  stairs: ["stair", "staircase", "stairs", "flight"],
  pad: ["pad footing", "isolated footing", "pad foundation", "column footing"],
  padecc: ["eccentric footing", "footing with moment", "overturning", "sliding check", "eccentric pad"],
  strip: ["strip footing", "wall footing", "strip foundation"],
};

/** Best module for a phrase (longest keyword hit; module names count too). */
export function findModule(msg: string, defs: ModDef[]): ModDef | null {
  const s = ` ${msg.toLowerCase()} `;
  let best: { d: ModDef; len: number } | null = null;
  for (const d of defs) {
    const words = [...(MODULE_WORDS[d.id] ?? []), d.name.toLowerCase()];
    for (const w of words) if (s.includes(w) && (!best || w.length > best.len)) best = { d, len: w.length };
  }
  return best?.d ?? null;
}

const clean = (s: string) => s.toLowerCase().replace(/[^a-z0-9φγψ ]/g, " ").replace(/\s+/g, " ").trim();

/** Field of the active module that a phrase such as "width", "fck" or "design moment" names. */
export function findField(phrase: string, def: ModDef, mode: string) {
  const p = clean(phrase);
  if (!p) return null;
  let best: { f: ModDef["fields"][number]; score: number } | null = null;
  for (const f of def.fields) {
    if (f.check_only && mode !== "check") continue;
    const label = clean(f.label);
    const key = f.key.toLowerCase();
    let score = 0;
    if (p === key || p === label) score = 100;
    else if (label.startsWith(p) || p.endsWith(key)) score = 60 + p.length;
    else if (label.includes(p)) score = 40 + p.length;
    else {
      const words = p.split(" ").filter((w) => w.length > 1);
      const hit = words.filter((w) => label.split(" ").includes(w) || w === key).length;
      if (hit) score = 10 * hit;
    }
    if (score > 0 && (!best || score > best.score)) best = { f, score };
  }
  return best && best.score >= 10 ? best.f : null;
}

const pct = (u: number) => (u >= 9.99 ? "n/a" : `${(u * 100).toFixed(0)}%`);

function verdict(r: ModResult): string {
  if (!r.ok) return `The calculation cannot run yet.\n\n${r.errors.join("\n")}`;
  if (r.checks.length === 0) return "This module gives design values only; it has no PASS or FAIL verdict. See the Summary tab.";
  const failing = r.checks.filter((c) => !c.pass);
  const gov = [...r.checks].sort((a, b) => b.utilisation - a.utilisation)[0];
  const head = failing.length ? "RESULT: FAIL" : r.max_util >= 0.85 ? "RESULT: PASS, REVIEW" : "RESULT: PASS";
  const lines = [head, "", `${r.checks.length - failing.length} of ${r.checks.length} checks satisfied. Governing: ${gov.name} at η = ${gov.utilisation.toFixed(2)} (${pct(gov.utilisation)}), ${gov.reference}.`];
  if (failing.length) lines.push("", `Failing: ${failing.map((c) => c.name).join(", ")}.`);
  lines.push("", "Implemented checks only; not an engineer's approval.");
  return lines.join("\n");
}

const HELP = `WHAT I CAN DO OFFLINE (instant, no internet)

1. Open a module: "open punching shear", "design a two-way slab".
2. Change inputs: "set width to 300", "make fck 35".
3. Report the result: "does it pass", "which check governs", "what is failing".
4. Quick engineering values: "area of 4H20", "H12 at 150 per metre", "properties of C30/37", "fy of S355".
5. Simple statics: "moment for 10 kN/m over 6 m", "self weight of a 300x600 beam", "ULS load gk 5 qk 3".
6. Units: "convert 100 kN to kips".
7. App actions: "export the calculation sheet", "reset inputs", "dark mode", "go to projects".

ONLINE (signed in)

General engineering questions are answered from the shared answer cache when possible, otherwise by the online model with StruCal facts. Explanations of the calculation on screen use the summarise, governing, explain and missing buttons.`;

/** Runs the deterministic function for an intent. Returns plain text. */
export function runIntent(id: IntentId, msg: string, app: AssistantApp): string {
  const q = (kind: string, args: Record<string, unknown>) => {
    const r = app.engine.quick(kind, args);
    return toPlainText(r.text);
  };
  switch (id) {
    case "greet_user": {
      const h = new Date().getHours();
      const part = h < 12 ? "Good morning" : h < 17 ? "Good afternoon" : "Good evening";
      return `${part}. I am the StruCal Assistant. You are in the ${app.module.name} module. Ask me to open a module, change an input, check the result, or for quick values such as the area of 4H20. Type "help" for the full list.`;
    }
    case "help_menu":
      return HELP;
    case "open_module": {
      const d = findModule(msg, app.engine.defs);
      if (!d) return `Which module? Available: ${app.engine.defs.map((x) => x.name).join(", ")}.`;
      app.setModule(d.id);
      return `Opened ${d.name}. ${d.subtitle}`;
    }
    case "set_input": {
      const a = P.assignment(msg);
      if (!a) return `Tell me the input and the value, for example "set ${app.module.fields[0]?.label.toLowerCase() ?? "width"} to 300".`;
      const f = findField(a.phrase, app.module, String(app.values.mode));
      if (!f) return `I could not find an input called "${a.phrase}" in ${app.module.name}. Inputs: ${app.module.fields.filter((x) => !x.check_only || app.values.mode === "check").map((x) => x.label).join(", ")}.`;
      if (f.options && !f.options.some(([v]) => v === a.value)) return `${f.label} accepts: ${f.options.map(([v, l]) => `${v} (${l})`).join(", ")}.`;
      app.setValue(f.key, a.value);
      return `${f.label} set to ${a.value}${f.unit && f.unit !== "-" ? ` ${f.unit}` : ""}. The calculation has been re-run.`;
    }
    case "show_verdict":
      return app.result ? verdict(app.result) : "No calculation has run yet.";
    case "governing_check": {
      const r = app.result;
      if (!r?.ok || r.checks.length === 0) return r?.ok ? "This module has no utilisation checks." : "The calculation cannot run yet; fix the highlighted inputs first.";
      const g = [...r.checks].sort((a, b) => b.utilisation - a.utilisation)[0];
      return `GOVERNING CHECK\n\n${g.name} (${g.reference})\nEd = ${g.demand}\nRd = ${g.capacity}\nη = Ed ÷ Rd = ${g.utilisation.toFixed(3)} (${pct(g.utilisation)}), ${g.pass ? (g.utilisation >= 0.85 ? "passes, at or above the 0.85 review threshold" : "passes") : "fails"}.`;
    }
    case "list_failing": {
      const r = app.result;
      if (!r?.ok) return r ? `The calculation cannot run:\n${r.errors.join("\n")}` : "No calculation has run yet.";
      const f = r.checks.filter((c) => !c.pass);
      if (!f.length) return `Nothing is failing. ${r.checks.length} checks satisfied; the highest utilisation is ${r.max_util.toFixed(2)}.`;
      return `FAILING CHECKS\n\n${f.map((c, i) => `${i + 1}. ${c.name}: Ed = ${c.demand}, Rd = ${c.capacity}, η = ${c.utilisation.toFixed(2)} (${c.reference})`).join("\n")}`;
    }
    case "export_sheet": {
      if (!app.result?.ok) return "The calculation must run without errors before the sheet can be exported.";
      const kind: ExportKind = /word|doc/i.test(msg) ? "doc" : /print|pdf/i.test(msg) ? "print" : "html";
      app.exportSheet(kind);
      return kind === "doc" ? "Exporting the Word document (.doc)." : kind === "print" ? "Opening the print dialog. Choose Save as PDF to create a PDF." : "Exporting the calculation sheet (.html).";
    }
    case "reset_inputs":
      app.reset();
      return `Resetting ${app.module.name} inputs to their defaults (confirm in the dialog).`;
    case "toggle_theme":
      app.toggleTheme();
      return "Theme switched.";
    case "navigate": {
      const s = msg.toLowerCase();
      const path = /project/.test(s) ? "/project" : /standard|registry|formula/.test(s) ? "/standards" : /account|profile|setting|sign/.test(s) ? "/account" : /home|landing/.test(s) ? "/" : "/workspace";
      app.navigate(path);
      return `Opening ${path === "/" ? "the home page" : path.slice(1)}.`;
    }
    case "bar_area": {
      const b = P.bars(msg);
      if (!b) return "Give a bar size, for example 4H20 or H16.";
      return q("bar_area", { dia: b.dia, n: b.n });
    }
    case "bar_spacing_area": {
      const b = P.bars(msg);
      if (!b?.spacing) return "Give a bar size and spacing, for example H12 @ 150.";
      return q("bar_spacing_area", { dia: b.dia, spacing: b.spacing });
    }
    case "concrete_class": {
      const fck = P.concreteFck(msg);
      if (fck === null) return "Give a concrete class, for example C30/37.";
      const ps = app.engine.paramSets.find((p) => p.id === app.values.param_set);
      return q("concrete_class", { fck, gamma_c: ps?.gamma_c ?? 1.5, alpha_cc: ps?.alpha_cc ?? 1.0 });
    }
    case "steel_grade": {
      const fy = P.steelFy(msg);
      if (fy === null) return "Give a steel grade: S235, S275, S355 or S460.";
      return q("steel_grade", { fy });
    }
    case "convert_units": {
      const c = P.conversion(msg);
      if (!c) return "Tell me the value and units, for example convert 100 kN to kip.";
      return q("convert", { value: c.value, from: c.from, to: c.to });
    }
    case "udl_moment": {
      const u = P.udl(msg);
      if (!u) return "Give the load and span, for example 10 kN/m over 6 m.";
      return q("udl_moment", { w: u.w, span: u.span });
    }
    case "point_moment": {
      const pl = P.pointLoad(msg);
      if (!pl) return "Give the point load and span, for example 50 kN on a 4 m span.";
      return q("point_moment", { p: pl.p, span: pl.span });
    }
    case "self_weight": {
      const s = P.section(msg);
      if (!s) return "Give the section, for example 300x600.";
      return q("self_weight", { b: s.b, h: s.h });
    }
    case "uls_load": {
      const g = P.gkqk(msg);
      if (!g) return "Give gk and qk, for example gk 5 qk 3.";
      const ps = app.engine.paramSets.find((p) => p.id === app.values.param_set);
      return q("uls_load", { gk: g.gk, qk: g.qk, gamma_g: ps?.gamma_g ?? 1.35, gamma_q: ps?.gamma_q ?? 1.5 });
    }
    case "formula_lookup": {
      const terms = msg.toLowerCase().replace(/[^a-z0-9. ]/g, " ").split(/\s+/).filter((w) => w.length > 2 && !["show", "the", "formula", "for", "which", "clause", "covers", "what", "registry", "entry", "where", "rule", "find"].includes(w));
      const hits = app.engine.formulas
        .map((f) => ({ f, s: terms.filter((t) => `${f.id} ${f.name} ${f.clause} ${f.standard}`.toLowerCase().includes(t)).length }))
        .filter((x) => x.s > 0)
        .sort((a, b) => b.s - a.s)
        .slice(0, 5);
      if (!hits.length) return "No matching formula in the registry. Open the Standards page to browse all formulas.";
      return `FORMULA REGISTRY\n\n${hits.map(({ f }) => `${f.id}: ${f.name}. ${f.standard}, ${f.clause}. ${f.verification}.`).join("\n")}`;
    }
    case "engine_version":
      return `StruCal engine v${app.engine.version}, ${app.engine.defs.length} modules, ${app.engine.formulas.length} registered formulas.`;
  }
}
