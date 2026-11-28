// StruCal Assistant — 3-tier pipeline orchestrator (client side).
//
//   Tier 1  Offline intent router. The message is embedded locally with bge-small-en-v1.5 and compared with the
//           INTENTS bank; at cosine ≥ 0.72 the matching deterministic function runs (after regex parameter
//           extraction). Zero network, zero API cost. Without the model, a stricter lexical matcher is used.
//   Tier 2  Shared semantic cache, reusing the Tier 1 embedding (Edge Function → response_cache, cosine ≥ 0.90 and
//           identical key numbers). Personal-number questions are never cached.
//   Tier 3  Gemini with retrieved StruCal facts (RAG); the answer is written to the cache for the next user.
//           Offline → a friendly offline message; signed out → a single prompt to sign in.
import { askAssistantFull, OFFLINE_MESSAGE, OfflineError } from "../assistant";
import { embed, embedderStatus, warmEmbedder } from "./embedder";
import { INTENT_THRESHOLD, INTENTS, lexicalScores, type IntentId } from "./intents";
import { findModule, runIntent, type AssistantApp } from "./handlers";
import { factIndex, retrieve } from "./knowledge";
import { hasPersonalNumbers, keyNumbers } from "./params";
import { toPlainText } from "./plain";
import { cosine } from "./vector";

export type Source = "offline" | "cache" | "online" | "notice";
export interface Reply { text: string; source: Source; tier: 0 | 1 | 2 | 3; intent?: IntentId; score?: number }

let intentVecs: Promise<{ id: IntentId; v: number[] }[]> | null = null;

function intentIndex(): Promise<{ id: IntentId; v: number[] }[]> {
  if (!intentVecs) {
    intentVecs = (async () => {
      const flat = INTENTS.flatMap((it) => it.examples.map((ex) => ({ id: it.id, ex })));
      const vecs: number[][] = [];
      for (let i = 0; i < flat.length; i += 32) vecs.push(...(await embed(flat.slice(i, i + 32).map((x) => x.ex))));
      return flat.map((x, i) => ({ id: x.id, v: vecs[i] }));
    })();
    intentVecs.catch(() => { intentVecs = null; });
  }
  return intentVecs;
}

/** Best intent and score for a message embedding (max over each intent's examples). */
export function scoreIntents(q: number[], index: { id: IntentId; v: number[] }[]): { id: IntentId; score: number } {
  const best = new Map<IntentId, number>();
  for (const e of index) best.set(e.id, Math.max(best.get(e.id) ?? -1, cosine(q, e.v)));
  let top: { id: IntentId; score: number } = { id: "help_menu", score: -1 };
  for (const [id, score] of best) if (score > top.score) top = { id, score };
  return top;
}

const CALC_REF = /\b(this|my|current|the)\s+(calc|calculation|result|design|member|beam|column|slab|footing|wall|check|section)\b|\bwhy (does|did) (it|this)\b|\b(governing|utili[sz]ation|η)\b/i;

/** Starts loading the local model (call when the assistant opens). */
export function prepareAssistant(): void { void warmEmbedder().then((ok) => { if (ok) void intentIndex(); }); }

export function modelStatus(): typeof embedderStatus { return embedderStatus; }

export async function respond(message: string, app: AssistantApp, opts: { signedIn: boolean; calcContext: () => unknown }): Promise<Reply> {
  const msg = message.trim();
  if (!msg) return { text: "Type a question or a command. Try \"help\".", source: "notice", tier: 0 };

  // ---------- Tier 1 ----------
  let q: number[] | null = null;
  let top: { id: IntentId; score: number } | null = null;
  try {
    q = (await embed([msg]))[0];
    top = scoreIntents(q, await intentIndex());
  } catch {
    q = null;
    const lex = lexicalScores(msg)[0];
    // lexical scores are on a different scale: require a clearly strong overlap
    top = lex.score >= 0.6 ? { id: lex.id, score: lex.score } : null;
  }
  // Open-ended knowledge questions ("what is…", "why…", "explain…") belong to Tiers 2/3 even when they mention a
  // topic that also appears in a lookup intent — unless they explicitly ask for a clause, formula or registry entry.
  const openEnded = /^\s*(what|why|how|explain|describe|tell me|can you explain|difference)\b/i.test(msg) && !/\b(clause|formula|registry|equation|eq\.?|area of|properties of|convert|version)\b/i.test(msg);
  const lookupOnly: IntentId[] = ["formula_lookup", "help_menu"];
  if (top && openEnded && lookupOnly.includes(top.id) && !/\b(can you do|commands|help)\b/i.test(msg)) top = null;
  // An explicit navigation verb naming a known module is always a module switch ("open RC torsion"), even when the
  // module name also resembles a registry entry.
  if (/^\s*(open|switch to|take me to|load)\b/i.test(msg) && findModule(msg, app.engine.defs)) top = { id: "open_module", score: Math.max(top?.score ?? 0, INTENT_THRESHOLD) };
  if (top && (q ? top.score >= INTENT_THRESHOLD : true)) {
    return { text: toPlainText(runIntent(top.id, msg, app)), source: "offline", tier: 1, intent: top.id, score: top.score };
  }

  // ---------- Tier 2 / 3 ----------
  if (typeof navigator !== "undefined" && navigator.onLine === false) return { text: OFFLINE_MESSAGE, source: "notice", tier: 0 };
  if (!opts.signedIn) return { text: "Online answers need a StruCal account. Sign in on the Account page; offline commands keep working without one (type \"help\").", source: "notice", tier: 0 };

  const aboutCalc = CALC_REF.test(msg) && !!app.result?.ok;
  const personal = aboutCalc || hasPersonalNumbers(msg);
  let facts: { id: string; text: string }[] = [];
  try {
    const idx = q ? await factIndex(app.engine, embed) : null;
    facts = retrieve(q, msg, idx, app.engine, 5);
  } catch {
    facts = retrieve(null, msg, null, app.engine, 5);
  }
  try {
    const r = await askAssistantFull(aboutCalc ? "chat" : "ask", msg, aboutCalc ? opts.calcContext() : { module: app.module.title }, {
      embedding: !personal && q ? q : undefined,
      cacheable: !personal && !!q,
      keyNumbers: [...keyNumbers(msg), `engine:${app.engine.version}`],
      facts,
    });
    return { text: toPlainText(r.answer), source: r.tier === 2 ? "cache" : "online", tier: r.tier };
  } catch (e) {
    if (e instanceof OfflineError) return { text: OFFLINE_MESSAGE, source: "notice", tier: 0 };
    return { text: e instanceof Error ? e.message : String(e), source: "notice", tier: 0 };
  }
}
