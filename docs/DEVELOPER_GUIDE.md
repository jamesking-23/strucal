# StruCal Developer and Architecture Guide

## 1. Monorepo

```
crates/engine     Rust calculation engine: modules, units, trace, formula registry, report, quick calculations
crates/wasm       wasm-bindgen wrapper → apps/web/public/wasm (committed; CI checks it matches the engine)
apps/web          Next.js 15 App Router (static export for GitHub Pages); workbench, projects, account, assistant
apps/desktop      Native Windows app (egui 0.31). Links the engine directly — no webview, no WASM
supabase          SQL migrations and Edge Functions (assistant, signup)
scripts           wasm-smoke.mjs (WASM parity), release helpers
installer         Windows installer definition
docs              user, developer and handover documentation; verification register
```

**Single source of truth.** All design numbers come from `crates/engine`. Web and desktop only render engine output. The assistant explains output and runs `strucal_engine::quick` for small lookups. Neither UI re-implements a formula. If a value appears in a UI, it came from `ModResult` or `quick()`.

## 2. Engine

- **Module interface.** A module provides `def() -> ModDef` (inputs with units, groups, defaults and options) and `run(&Value) -> ModResult` (checks, summary, observations, scope notes, drawing, trace). Register it in `modules.rs` (`defs`, `run`) and add its formulas to `registry.rs`.
- **Trace.** Every step records section, title, clause reference, formula, substitution and output. `trace_hash` is the SHA-256 of the ordered trace, so identical inputs give an identical hash on every platform.
- **Validation.** `module::require` validates the required numeric fields. The robustness sweep (`robustness_tests.rs`) runs every module on extreme and malformed inputs and requires no panic and no non-finite output.
- **Drawings.** `module::Drawing` is a tagged enum: Rect, Steel, Plate, Punching, Masonry, TwoWay, Prestressed, BasePlate and others. Each variant is rendered in three places: `report.rs` (SVG on the calculation sheet), `apps/web/app/workspace/SectionDrawing.tsx` and `apps/desktop/src/viewport.rs`. Loading diagrams are rendered in `LoadingDiagram.tsx` and `loading.rs`, keyed by module id.
- **Quick calculations.** `quick.rs` implements bar_area, bar_spacing_area, concrete_class, steel_grade, rebar_design_strength, udl_moment, point_moment, self_weight, uls_load and convert. It is exposed to WASM as `quick_calc(kind, args_json)` and is used by both assistants.
- **Notation.** Bars are written `nHd` (for example 4H20), with `H d @ s` for spacing, B1/T1 for layers and EF for each face.

### Adding a module (checklist)

1. Create `crates/engine/src/<name>.rs` with `def()` and `run()`, using `fld`, `chk`, `kv` and the trace builder.
2. Register it in `modules.rs`. Add formulas to `registry.rs` and add hand-calculation tests in `modules_tests.rs`.
3. If the module has a drawing, add a `Drawing` variant and render it in `report.rs`, `SectionDrawing.tsx`, `lib/types.ts` and `viewport.rs`.
4. Add a loading diagram in `LoadingDiagram.tsx` and `loading.rs`.
5. Set the discipline in `apps/web/lib/form.ts` (`DISCIPLINES`) and `apps/desktop/src/main.rs` (`discipline_of`).
6. Add a row to the landing coverage table (`apps/web/app/page.tsx`) and to `docs/USER_GUIDE.md`.
7. Rebuild the WASM bundle (section 6) and run `node scripts/wasm-smoke.mjs`.

## 3. Web app

- **Engine client.** `lib/engine.ts` loads `/wasm/strucal_wasm.js` and exposes `defs`, `run`, `report`, `registry`, `quick` and `analyse`.
- **Workbench.** `app/workspace/` contains the inspector, viewport, sheet, rail and assistant. Design tokens live in `app/globals.css` (light and dark). The palette is monochrome with a single signal colour, without decorative accents.
- **Supabase client.** `lib/supabase.ts` holds the public URL and publishable key only.
- **Static export.** Set `STATIC_EXPORT=1` and `NEXT_PUBLIC_BASE_PATH=/strucal` for GitHub Pages. All asset URLs (model, ORT, wasm) respect the base path.

## 4. The 3-tier assistant pipeline

```
message ──► Tier 1  offline router (client)
              embed with local bge-small-en-v1.5 (q8, Web Worker) ─► cosine vs INTENTS bank
              ≥ 0.72 → regex parameter extraction → deterministic handler (engine / app command)
              no model → stricter lexical matcher
          ──► Tier 2  shared semantic cache (Edge Function, service role)
              same embedding → match_response_cache (cosine ≥ 0.90 AND identical sorted key numbers)
              hit → touch last_used_at → return
          ──► Tier 3  Gemini + RAG (Edge Function)
              retrieved StruCal facts (formula registry, module statements, app topics) in <facts>
              answer → toPlainText → store_response_cache (if general) → trim to 10 000 rows (LRU)
```

| File | Role |
|---|---|
| `lib/assistant/intents.ts` | 22 intents with 5–8 examples each, including casual and Ugandan phrasing. Holds `INTENT_THRESHOLD = 0.72`. |
| `lib/assistant/embed.worker.ts`, `embedder.ts` | transformers.js 4.3.2 running in a worker with `allowRemoteModels = false`, `allowLocalModels = true`, `localModelPath = <base>/models/` and `wasmPaths = <base>/ort/`. Uses CLS pooling with normalisation. |
| `lib/assistant/params.ts` | Bars, materials, units, loads, sections and assignments. Also `keyNumbers` (cache key) and `hasPersonalNumbers`. |
| `lib/assistant/handlers.ts` | Deterministic handlers. All numbers come from `engine.quick` or the current `ModResult`. |
| `lib/assistant/knowledge.ts` | Fact building and retrieval. Fact ids look like `formula:<ID>`, `module:<id>` and `app:<topic>`. |
| `lib/assistant/pipeline.ts` | Orchestration, the open-ended question guard, and the offline and signed-out notices. |
| `lib/assistant/plain.ts` | `toPlainText`, the plain-text rule. The same function runs in the Edge Function. |
| `lib/assistant.ts` | Edge Function client (`askAssistantFull`), `OfflineError`, `invalidateCacheByFact` and `cacheStats`. |

### Model bundling

`scripts/download-model.js` runs automatically on `predev` and `prebuild`. It does two things:

- downloads `Xenova/bge-small-en-v1.5` (config, tokenizer and `onnx/model_quantized.onnx`, about 35 MB) into `public/models/`;
- copies every ONNX Runtime web variant (plain, jsep, asyncify and jspi; `.wasm` and `.mjs`) from `node_modules` into `public/ort/`. ORT chooses the asyncify build at runtime in some browsers, so every variant must be present.

Both folders are git-ignored. Two environment variables control the script:

| Variable | Effect |
|---|---|
| `STRUCAL_SKIP_MODEL=1` | Skips the download. The router falls back to lexical matching. |
| `STRUCAL_REQUIRE_MODEL=1` | Makes a failed download fail the build. |

### Caching rules

- Only task `ask` is cached, and only with a valid 384-dimensional embedding, `cacheable` set by the client, and the server-side `hasPersonalNumbers` guard passing.
- Questions about the user's own calculation (task `chat`) are never cached.
- `key_numbers` hold the material classes, steel grades, standards, clause numbers, bar sizes and the engine version, so an engine upgrade never serves a stale answer.
- When a fact changes, call `invalidateCacheByFact("formula:EC2-6.4")`. This is RPC `dev_invalidate_cache_fact` and is limited to developers.
- The desktop sends no embedding, so its online answers are never cached.

### Desktop Tier 1

`apps/desktop/src/router.rs` implements the same intents lexically: keywords plus the same regular expressions. It calls `strucal_engine::quick::quick` and reads the current `ModResult`. It returns an `Action` (Text, Open, Set, Reset or Online). Unit tests sit in the same file.

## 5. Supabase

### Schema

| Area | Contents |
|---|---|
| Workspace | organisations (workspace and audit boundary), memberships (organisation roles) and profiles (`account_tier`: user or developer) |
| Projects | projects, project_members (`project_role`: admin, approver, checker, designer, viewer), project_drafts, revisions (immutable), reviews |
| Audit | audit_events (hash chain, append-only) and platform_events (tier changes) |
| Assistant | assistant quota (daily allowance) and response_cache (pgvector 384-d, HNSW). The cache is service-role only. |
| Sign-up | signup_attempts (IP-hash rate limit) |

### Security model

- Row-level security is on for every table.
- Policies call `private.*` security-definer helpers: `project_role`, `can_view_project`, `can_edit_project` and `shares_project_or_org`.
- The effective project role is the explicit project role, otherwise the organisation role mapped onto a project role. Developers act as admin.
- Profile updates are limited by column grants to `display_name`, so a user cannot raise their own tier.
- Tier changes go through `set_account_tier`, which is developer only and always keeps at least one developer.
- Revision workflow: `submit_revision`, then `check_revision` (checker or admin, not the author, MFA where required), then `approve_revision` (approver or admin, not the author).

### Auth and sign-up

Email confirmation is not used. The `signup` Edge Function (`verify_jwt = false`) creates the user with `auth.admin.createUser({ email_confirm: true })` and is rate-limited to 5 sign-ups per IP per hour.

This replaces the default email-confirmation flow for these reasons:

- the free tier's email rate limits silently blocked new users;
- confirmation links land in spam;
- sending no email removes both failure modes.

`handle_new_user` creates the profile and a personal workspace, and seeds the original Developer account.

### Functions

| Function | `verify_jwt` | Secrets |
|---|---|---|
| assistant | true | `GEMINI_API_KEY`; optional `ASSISTANT_MODEL` and `ASSISTANT_DAILY_LIMIT` |
| signup | false | (does its own validation and rate limit) |

## 6. Builds and tests

```bash
cargo fmt --all --check
cargo test -p strucal-engine
cargo test -p strucal-desktop
cargo build -p strucal-wasm --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/strucal_wasm.wasm --target web --out-dir apps/web/public/wasm --no-typescript
node scripts/wasm-smoke.mjs
cd apps/web && npx tsc --noEmit && npm test && npm run build
cargo check -p strucal-desktop --target x86_64-pc-windows-gnu
```

## 7. Development lifecycle

The project moves through six stages: **Architecture → Planning → Performance → Scaling → Collaboration → Maintenance**.

| Stage | Practice in this repository |
|---|---|
| Architecture | The engine is the only place where design maths lives. New features start as an engine module or a `quick` kind, then gain UI. |
| Planning | Each change names its standard and clause, its validation and its tests before code is written. Record scope limits as `scope_notes`. |
| Performance | Engine runs are sub-millisecond. WASM is loaded once. The embedding model loads lazily in a worker when the assistant opens. Intent vectors are computed once per session. |
| Scaling | Static web hosting. Supabase RLS keeps tenants apart. The semantic cache absorbs repeated questions with an LRU cap of 10 000. The daily allowance protects the model quota. |
| Collaboration | Use branches and pull requests. CI runs format, engine tests, the WASM parity check and the web build. Follow the conventions in `CONTRIBUTING.md`. |
| Maintenance | Keep migrations append-only and version-prefixed. When engine output changes, bump `version` in the workspace `Cargo.toml` and the registry `module_version`. Keep the verification register in `docs/verification/` up to date. |
