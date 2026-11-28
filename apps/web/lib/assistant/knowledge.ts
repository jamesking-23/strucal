// Retrieval for Tier 3 (RAG): StruCal's own facts — formula registry entries, module statements and platform rules —
// ranked against the question with the same bge-small embeddings. Fact ids are stable (formula:<ID>, module:<id>,
// app:<topic>); they are stored with cached answers so invalidateCacheByFact(id) can retire answers when a fact
// changes. The engine version is part of every cache key, so an engine release never serves stale answers.
import type { Engine } from "../engine";
import { cosine } from "./vector";

export interface Fact { id: string; text: string }

const APP_FACTS: Fact[] = [
  { id: "app:verification", text: "Every StruCal number comes from the deterministic Rust calculation engine, with a step-by-step trace, clause references and a SHA-256 trace hash. A PASS covers only the implemented checks listed and is not an engineer's approval." },
  { id: "app:review-threshold", text: "StruCal flags a passing check for review when utilisation η = Ed ÷ Rd is at or above 0.85, and marks it failing above 1.00." },
  { id: "app:roles", text: "Project roles: Admin manages members and settings; Designer edits calculations and saves revisions; Checker reviews submitted revisions; Approver approves checked revisions; Viewer reads only. A revision must be checked and approved by people other than its author." },
  { id: "app:accounts", text: "Developer accounts administer the whole platform and can promote other users to Developer. User accounts create projects and assign project roles." },
  { id: "app:parameter-sets", text: "Parameter sets hold partial factors (γc, γs, αcc, γG, γQ, γM0, γM1). The recommended EN values are not a verified National Annex; confirm the governing annex before issue." },
  { id: "app:notation", text: "Reinforcement uses H for high-yield bars, for example 4H20 means four 20 mm high-yield bars, and H12 @ 150 means 12 mm bars at 150 mm centres." },
];

export function buildFacts(engine: Engine): Fact[] {
  const formulas = engine.formulas.map((f) => ({ id: `formula:${f.id}`, text: `${f.name}. ${f.standard}, clause ${f.clause}. Status: ${f.verification}.` }));
  const modules = engine.defs.map((d) => ({ id: `module:${d.id}`, text: `${d.title} (StruCal module "${d.name}"). ${d.subtitle}. Inputs: ${d.fields.map((x) => x.label).join(", ")}.` }));
  return [...APP_FACTS, ...modules, ...formulas];
}

let cache: { version: string; facts: Fact[]; vecs: number[][] } | null = null;

/** Embeds the fact base once per engine version (in batches), then keeps it in memory. */
export async function factIndex(engine: Engine, embed: (t: string[]) => Promise<number[][]>): Promise<{ facts: Fact[]; vecs: number[][] }> {
  if (cache && cache.version === engine.version) return cache;
  const facts = buildFacts(engine);
  const vecs: number[][] = [];
  for (let i = 0; i < facts.length; i += 32) vecs.push(...(await embed(facts.slice(i, i + 32).map((f) => f.text))));
  cache = { version: engine.version, facts, vecs };
  return cache;
}

/** Top facts for a question: embedding similarity when available, keyword overlap otherwise. */
export function retrieve(q: number[] | null, question: string, idx: { facts: Fact[]; vecs: number[][] } | null, engine: Engine, k = 5): Fact[] {
  if (q && idx) {
    return idx.facts.map((f, i) => ({ f, s: cosine(q, idx.vecs[i]) })).sort((a, b) => b.s - a.s).slice(0, k).filter((x) => x.s > 0.3).map((x) => x.f);
  }
  const words = question.toLowerCase().split(/\W+/).filter((w) => w.length > 3);
  return buildFacts(engine)
    .map((f) => ({ f, s: words.filter((w) => f.text.toLowerCase().includes(w)).length }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s)
    .slice(0, k)
    .map((x) => x.f);
}
