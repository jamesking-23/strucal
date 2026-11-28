# StruCal Technical Handover and Maintenance

## 1. What is deployed

| Component | Where | How it is updated |
|---|---|---|
| Web app (static) | GitHub Pages, deployed as a Pages artifact by `.github/workflows/web.yml` on push to `main` (Settings → Pages → Source must be "GitHub Actions") | Automatic |
| Desktop app | GitHub Releases, from `.github/workflows/desktop.yml` | Tag or workflow run; the app updates itself from Settings |
| Database, auth and functions | Supabase project `bunshysrzoozplnvxhui` (Frankfurt) | Migrations in `supabase/migrations`; functions in `supabase/functions` |
| Online model | Google Gemini, called from the `assistant` Edge Function | Secret `GEMINI_API_KEY` |

## 2. Environment and secrets

| Name | Where | Purpose |
|---|---|---|
| Supabase URL and publishable key | `apps/web/lib/supabase.ts`, `apps/desktop/src/cloud.rs` | Public client access. Safe to commit. |
| `GEMINI_API_KEY` | Supabase → Edge Functions → Secrets | Tier 3 answers. Without it the assistant replies "not switched on yet". |
| `ASSISTANT_MODEL` (optional) | Supabase secret | Preferred Gemini model. Otherwise it falls back through the built-in list. |
| `ASSISTANT_DAILY_LIMIT` (optional) | Supabase secret | Online answers per user per day. Default 40. |
| `NEXT_PUBLIC_BASE_PATH`, `STATIC_EXPORT` | Web build (CI) | GitHub Pages sub-path build |
| `STRUCAL_SKIP_MODEL`, `STRUCAL_REQUIRE_MODEL` | Web build | Control the offline model download |

Never commit the service-role key. The Edge Functions read it from the runtime environment.

## 3. Deployment steps

### Fresh Supabase project

1. Create the project and enable the `vector` extension.
2. Apply `supabase/migrations/*.sql` in file order.
3. Deploy `supabase/functions/assistant` with `verify_jwt = true` and `supabase/functions/signup` with `verify_jwt = false`.
4. Set the `GEMINI_API_KEY` secret.
5. Put the new URL and publishable key in `apps/web/lib/supabase.ts` and `apps/desktop/src/cloud.rs`.
6. In Auth settings, turn on leaked-password protection (it is a dashboard toggle). Keep MFA (TOTP) enabled.

### Web

Merging to `main` publishes the site. For a manual build:

```bash
cd apps/web && npm ci && STATIC_EXPORT=1 NEXT_PUBLIC_BASE_PATH=/strucal npm run build
```

The build downloads the embedding model into `public/models` (about 35 MB) and copies ONNX Runtime into `public/ort`. Both are shipped in `out/`.

### Desktop

Run the Desktop release workflow. It tests the engine, builds the release and the installer, and publishes them.

## 4. Routine maintenance

| Task | How |
|---|---|
| Promote a Developer | Account → Developer console → find the user → Make developer. At least one developer always remains. |
| Clear stale assistant answers after a fact changes | Account → Developer console → enter the fact id (for example `formula:EC2-6.4`) → Invalidate answers using this fact. An engine version bump also bypasses old entries automatically. |
| Cache size | Capped at 10 000 rows (least recently used are deleted on each write). Stats are in the Developer console. |
| Engine change | Update the module and tests, bump the workspace version, rebuild the WASM bundle and commit it. CI fails if the bundle is stale. |
| Schema change | Add a new version-prefixed migration. Never edit an applied one. |
| Dependency updates | Keep `wasm-bindgen` and `wasm-bindgen-cli` on the same version (CI checks this). Pin `@huggingface/transformers`, because the ORT file names it ships are copied by name. |

## 5. Troubleshooting

| Symptom | Likely cause | Fix |
|---|---|---|
| Assistant: "not switched on yet" | `GEMINI_API_KEY` missing | Set the secret and redeploy (or wait about a minute) |
| Assistant: "key was rejected" | Invalid or revoked key | Replace the secret |
| Assistant: "busy or free quota used up" | Gemini 429 | Wait, or raise the quota in Google AI Studio |
| Offline model stays on "keyword mode" | `public/models` or `public/ort` missing in the deployment | Rebuild without `STRUCAL_SKIP_MODEL`. Check that `/models/Xenova/bge-small-en-v1.5/onnx/model_quantized.onnx` and `/ort/*.wasm` return 200 |
| Sign-up: "Too many sign-ups" | More than 5 per IP per hour | Wait an hour. Entries in `signup_attempts` expire |
| "Two-factor authentication required" on check or approve | Organisation requires MFA | The user enrols TOTP on the Account page and verifies a code |
| CI: "Committed WASM matches the engine" fails | Engine changed without a rebuilt bundle | Run the WASM rebuild commands and commit `apps/web/public/wasm` |
| Pages deploy fails with "Get Pages site failed" or "not enabled" | Pages source still set to a branch | Settings → Pages → Source: GitHub Actions, then re-run the workflow |
| Desktop cannot reach the cloud | Firewall or offline | Calculations still work offline. Cloud features resume when connected |

## 6. Known limitations

- **Desktop assistant.** Tier 1 uses lexical matching because the native build carries no ONNX runtime, and desktop online answers are not cached because no embedding is sent.
- **Two-way slab.** It uses BS 8110 coefficients for rectangular panels with uniform load. Use a finite-element or yield-line analysis for irregular panels, openings or concentrated loads.
- **Prestressed beam.** It covers a simply supported rectangular section with a parabolic tendon and user-supplied loss percentages. Losses are not computed in detail.
- **Raft foundation.** It is a single column-line strip with equal symmetric loads, not a plate analysis.
