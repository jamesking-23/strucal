// Web Worker: runs Xenova/bge-small-en-v1.5 (int8, bundled under /models) with ONNX Runtime Web WASM (bundled under
// /ort). No network access to model hubs: allowRemoteModels = false. Embeddings use CLS pooling + L2 normalisation,
// the configuration bge models are trained for.
import { env, pipeline, type FeatureExtractionPipeline } from "@huggingface/transformers";

type Req = { id: number; type: "init"; base: string } | { id: number; type: "embed"; texts: string[] };

let extractor: FeatureExtractionPipeline | null = null;
let loading: Promise<FeatureExtractionPipeline> | null = null;

function load(base: string): Promise<FeatureExtractionPipeline> {
  if (extractor) return Promise.resolve(extractor);
  if (loading) return loading;
  env.allowRemoteModels = false;
  env.allowLocalModels = true;
  env.localModelPath = `${base}/models/`;
  env.useBrowserCache = true;
  const onnx = env.backends.onnx as { wasm?: { wasmPaths?: string; numThreads?: number; proxy?: boolean } };
  if (onnx.wasm) {
    onnx.wasm.wasmPaths = `${base}/ort/`;
    onnx.wasm.numThreads = 1; // no SharedArrayBuffer requirement (static hosting without COOP/COEP)
    onnx.wasm.proxy = false;
  }
  loading = (pipeline("feature-extraction", "Xenova/bge-small-en-v1.5", { dtype: "q8", device: "wasm" }) as Promise<FeatureExtractionPipeline>).then((p) => {
    extractor = p;
    return p;
  });
  loading.catch(() => { loading = null; });
  return loading;
}

let base = "";
self.onmessage = async (e: MessageEvent<Req>) => {
  const msg = e.data;
  try {
    if (msg.type === "init") {
      base = msg.base;
      await load(base);
      (self as unknown as Worker).postMessage({ id: msg.id, ok: true });
      return;
    }
    const p = await load(base);
    const out = await p(msg.texts, { pooling: "cls", normalize: true });
    const list = out.tolist() as number[][];
    (self as unknown as Worker).postMessage({ id: msg.id, ok: true, vectors: list });
  } catch (err) {
    (self as unknown as Worker).postMessage({ id: msg.id, ok: false, error: err instanceof Error ? err.message : String(err) });
  }
};
