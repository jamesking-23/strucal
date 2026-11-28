// Client for the "assistant" Supabase Edge Function (Tiers 2 and 3 of the StruCal Assistant pipeline) and cache
// administration helpers. The assistant explains results; it never calculates design values.
import { supabase } from "./supabase";

export type AssistantTask = "summarise" | "governing" | "explain" | "missing" | "chat" | "ask" | "propose" | "compare";

export interface AskOptions {
  /** bge-small-en-v1.5 embedding of the question (384-d), reused from Tier 1. */
  embedding?: number[];
  /** Allow the answer to be shared through the semantic cache (general questions without personal numbers). */
  cacheable?: boolean;
  /** Standard identifiers that change the answer; part of the cache key. */
  keyNumbers?: string[];
  /** Retrieved StruCal facts (RAG) — their ids are stored with the cached answer for invalidation. */
  facts?: { id: string; text: string }[];
}

export interface AssistantAnswer { answer: string; tier: 2 | 3; cached?: boolean }

/** Thrown when the device is offline or the service cannot be reached. */
export class OfflineError extends Error {
  constructor() { super("offline"); this.name = "OfflineError"; }
}

export const OFFLINE_MESSAGE = "YOU ARE OFFLINE\n\nThis question needs the online assistant, and this device has no internet connection right now. Offline commands still work: try \"help\", \"area of 4H20\", \"which check governs\" or \"open punching shear\". Your question will work as soon as you are back online.";

/** Calls the assistant and returns its answer with the tier that produced it. */
export async function askAssistantFull(task: AssistantTask, question: string, context: unknown, opts: AskOptions = {}): Promise<AssistantAnswer> {
  if (typeof navigator !== "undefined" && navigator.onLine === false) throw new OfflineError();
  type Body = { answer?: string; tier?: number; cached?: boolean; error?: string };
  let res: { data: Body | null; error: unknown };
  try {
    res = await supabase.functions.invoke<Body>("assistant", {
      body: { task, question, context, embedding: opts.embedding, cacheable: !!opts.cacheable, key_numbers: opts.keyNumbers ?? [], facts: opts.facts ?? [] },
    });
  } catch {
    throw new OfflineError();
  }
  const { data, error } = res;
  if (error) {
    const name = (error as { name?: string }).name ?? "";
    if (name === "FunctionsFetchError") throw new OfflineError();
    let msg = (error as { message?: string }).message ?? "The assistant could not be reached.";
    try {
      const body = await (error as { context?: { json?: () => Promise<{ error?: string }> } }).context?.json?.();
      if (body?.error) msg = body.error;
    } catch { /* keep the transport message */ }
    throw new Error(msg);
  }
  if (data?.error) throw new Error(String(data.error));
  if (typeof data?.answer !== "string" || !data.answer.trim()) throw new Error("The assistant returned an empty answer.");
  return { answer: data.answer, tier: data.tier === 2 ? 2 : 3, cached: !!data.cached };
}

/** Backwards-compatible text-only call (project change explanations). */
export async function askAssistant(task: AssistantTask, question: string, context: unknown): Promise<string> {
  try {
    return (await askAssistantFull(task, question, context)).answer;
  } catch (e) {
    if (e instanceof OfflineError) throw new Error("You are offline. Reconnect to use the online assistant.");
    throw e;
  }
}

/** Parses a "propose" answer into numeric proposals restricted to the allowed field keys. */
export function parseProposal(answer: string, allowed: Set<string>): { proposals: Record<string, number>; missing: string[]; notes: string } {
  const txt = answer.trim().replace(/^```(?:json)?/i, "").replace(/```$/, "").trim();
  let j: { proposals?: Record<string, unknown>; missing?: unknown; notes?: unknown };
  try { j = JSON.parse(txt); } catch { throw new Error("The assistant's proposal could not be read. Try rephrasing the description."); }
  const proposals: Record<string, number> = {};
  for (const [k, v] of Object.entries(j.proposals ?? {})) if (allowed.has(k) && typeof v === "number" && Number.isFinite(v)) proposals[k] = v;
  return { proposals, missing: Array.isArray(j.missing) ? j.missing.map(String) : [], notes: j.notes ? String(j.notes) : "" };
}

/**
 * Removes every cached answer built from a fact that has changed (developer accounts only). The LRU cap of 10,000
 * entries is enforced server-side on every cache write (trim_response_cache).
 */
export async function invalidateCacheByFact(factId: string): Promise<number> {
  const { data, error } = await supabase.rpc("dev_invalidate_cache_fact", { p_fact_id: factId });
  if (error) throw new Error(error.message);
  return Number(data ?? 0);
}

export async function cacheStats(): Promise<{ entries: number; hits: number; oldest: string | null; newest: string | null }> {
  const { data, error } = await supabase.rpc("dev_cache_stats");
  if (error) throw new Error(error.message);
  const r = Array.isArray(data) ? data[0] : data;
  return { entries: Number(r?.entries ?? 0), hits: Number(r?.hits ?? 0), oldest: r?.oldest ?? null, newest: r?.newest ?? null };
}
