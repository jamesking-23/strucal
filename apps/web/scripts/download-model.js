#!/usr/bin/env node
// Bundles the StruCal Assistant's offline embedding model and ONNX Runtime WebAssembly files into public/ so the
// Tier 1 intent router and the Tier 2 cache key run 100% locally (no model download from the internet at runtime).
//
//   public/models/Xenova/bge-small-en-v1.5/   tokenizer + config + onnx/model_quantized.onnx (~33 MB, int8)
//   public/ort/                               ONNX Runtime Web WASM binaries matching the bundled JS version
//
// Runs automatically before `npm run dev` and `npm run build` (predev / prebuild). Files already present with the
// expected size are kept, so repeated builds are offline and fast. Set STRUCAL_SKIP_MODEL=1 to skip (the assistant
// then falls back to its lexical router).
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const https = require("node:https");

const ROOT = path.resolve(__dirname, "..");
const MODEL = "Xenova/bge-small-en-v1.5";
const REVISION = "main";
const MODEL_DIR = path.join(ROOT, "public", "models", ...MODEL.split("/"));
const ORT_DIR = path.join(ROOT, "public", "ort");
const FILES = [
  { name: "config.json", min: 300 },
  { name: "tokenizer.json", min: 100_000 },
  { name: "tokenizer_config.json", min: 200 },
  { name: "special_tokens_map.json", min: 50 },
  { name: "onnx/model_quantized.onnx", min: 20_000_000 },
];
// ORT picks a build at runtime (plain, JSEP, asyncify or JSPI) depending on browser features, so all are bundled.
const ORT_FILES = ["", ".jsep", ".asyncify", ".jspi"].flatMap((v) => [`ort-wasm-simd-threaded${v}.wasm`, `ort-wasm-simd-threaded${v}.mjs`]);

function get(url, dest, redirects = 0) {
  return new Promise((resolve, reject) => {
    if (redirects > 8) return reject(new Error("too many redirects"));
    const req = https.get(url, { headers: { "user-agent": "strucal-build/1.0" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        return resolve(get(new URL(res.headers.location, url).toString(), dest, redirects + 1));
      }
      if (res.statusCode !== 200) {
        res.resume();
        return reject(new Error(`HTTP ${res.statusCode} for ${url}`));
      }
      const tmp = `${dest}.part`;
      const out = fs.createWriteStream(tmp);
      res.pipe(out);
      out.on("finish", () => out.close(() => { fs.renameSync(tmp, dest); resolve(); }));
      out.on("error", reject);
    });
    req.setTimeout(120_000, () => req.destroy(new Error(`timeout for ${url}`)));
    req.on("error", reject);
  });
}

async function withRetry(fn, label) {
  let last;
  for (let i = 0; i < 4; i++) {
    try { return await fn(); } catch (e) { last = e; console.warn(`  retry ${i + 1}/4 ${label}: ${e.message}`); await new Promise((r) => setTimeout(r, 1500 * 2 ** i)); }
  }
  throw last;
}

function ortDist() {
  // onnxruntime-web as resolved from @huggingface/transformers (versions must match the JS glue code)
  const candidates = [
    path.join(ROOT, "node_modules", "@huggingface", "transformers", "node_modules", "onnxruntime-web", "dist"),
    path.join(ROOT, "node_modules", "onnxruntime-web", "dist"),
  ];
  const found = candidates.find((d) => fs.existsSync(path.join(d, ORT_FILES[0])));
  if (!found) throw new Error("onnxruntime-web is not installed (run npm install)");
  return found;
}

async function main() {
  if (process.env.STRUCAL_SKIP_MODEL === "1") { console.log("[model] STRUCAL_SKIP_MODEL=1, skipping"); return; }
  fs.mkdirSync(path.join(MODEL_DIR, "onnx"), { recursive: true });
  fs.mkdirSync(ORT_DIR, { recursive: true });
  for (const f of FILES) {
    const dest = path.join(MODEL_DIR, f.name);
    if (fs.existsSync(dest) && fs.statSync(dest).size >= f.min) continue;
    const url = `https://huggingface.co/${MODEL}/resolve/${REVISION}/${f.name}`;
    console.log(`[model] downloading ${f.name}`);
    await withRetry(() => get(url, dest), f.name);
    const size = fs.statSync(dest).size;
    if (size < f.min) throw new Error(`${f.name} is ${size} bytes, expected at least ${f.min}`);
  }
  const dist = ortDist();
  for (const f of ORT_FILES) {
    const src = path.join(dist, f);
    const dest = path.join(ORT_DIR, f);
    if (!fs.existsSync(src)) throw new Error(`missing ${src}`);
    if (fs.existsSync(dest) && fs.statSync(dest).size === fs.statSync(src).size) continue;
    fs.copyFileSync(src, dest);
  }
  const total = FILES.reduce((n, f) => n + fs.statSync(path.join(MODEL_DIR, f.name)).size, 0);
  console.log(`[model] ${MODEL} ready (${(total / 1e6).toFixed(1)} MB), ONNX Runtime WASM in public/ort`);
}

main().catch((e) => {
  console.error(`[model] failed: ${e.message}`);
  // A missing model must not break the site: the assistant degrades to its lexical router. CI can require it.
  if (process.env.STRUCAL_REQUIRE_MODEL === "1") process.exit(1);
});
