// Client-side manager for the embedding worker. One worker per page; requests are queued by id. If the model cannot
// load (unsupported browser, blocked WASM, files missing), `available` turns false and the router uses its lexical
// fallback — the assistant never stops working because of the model.
"use client";

const BASE = process.env.NEXT_PUBLIC_BASE_PATH ?? "";
type Pending = { resolve: (v: number[][]) => void; reject: (e: Error) => void };

let worker: Worker | null = null;
let seq = 0;
const pending = new Map<number, Pending>();
let initP: Promise<boolean> | null = null;
export let embedderStatus: "idle" | "loading" | "ready" | "unavailable" = "idle";
const listeners = new Set<() => void>();
const setStatus = (s: typeof embedderStatus) => { embedderStatus = s; listeners.forEach((l) => l()); };
export function onEmbedderStatus(l: () => void): () => void { listeners.add(l); return () => listeners.delete(l); }

function post<T>(msg: Record<string, unknown>, timeoutMs: number): Promise<T> {
  return new Promise((resolve, reject) => {
    if (!worker) return reject(new Error("no worker"));
    const id = ++seq;
    const timer = setTimeout(() => { pending.delete(id); reject(new Error("embedding timed out")); }, timeoutMs);
    pending.set(id, { resolve: (v) => { clearTimeout(timer); resolve(v as T); }, reject: (e) => { clearTimeout(timer); reject(e); } });
    worker.postMessage({ ...msg, id });
  });
}

/** Starts loading the model in the background. Resolves true when ready. Safe to call repeatedly. */
export function warmEmbedder(): Promise<boolean> {
  if (initP) return initP;
  if (typeof window === "undefined" || typeof Worker === "undefined" || typeof WebAssembly === "undefined") {
    setStatus("unavailable");
    return (initP = Promise.resolve(false));
  }
  setStatus("loading");
  initP = (async () => {
    try {
      worker = new Worker(new URL("./embed.worker.ts", import.meta.url), { type: "module" });
      worker.onmessage = (e: MessageEvent<{ id: number; ok: boolean; vectors?: number[][]; error?: string }>) => {
        const p = pending.get(e.data.id);
        if (!p) return;
        pending.delete(e.data.id);
        if (e.data.ok) p.resolve(e.data.vectors ?? []);
        else p.reject(new Error(e.data.error ?? "embedding failed"));
      };
      worker.onerror = () => setStatus("unavailable");
      await post<number[][]>({ type: "init", base: BASE }, 90_000);
      setStatus("ready");
      return true;
    } catch {
      setStatus("unavailable");
      worker?.terminate();
      worker = null;
      return false;
    }
  })();
  return initP;
}

/** Embeds texts (384-d, normalised). Rejects when the model is unavailable. */
export async function embed(texts: string[]): Promise<number[][]> {
  const ok = await warmEmbedder();
  if (!ok) throw new Error("embedding model unavailable");
  return post<number[][]>({ type: "embed", texts }, 30_000);
}
