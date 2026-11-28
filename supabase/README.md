# StruCal backend (Supabase)

Project: `strucal` (Frankfurt). Public client key is in `apps/web/lib/supabase.ts` and `apps/desktop/src/cloud.rs`. Never commit secret keys.

## Edge functions
| Function | verify_jwt | Purpose |
|---|---|---|
| `functions/assistant/index.ts` | true | Tiers 2 and 3 of the assistant: semantic cache (`response_cache`, cosine ≥ 0.90 plus identical key numbers), then Gemini with retrieved StruCal facts; the answer is normalised to plain text and written back to the cache. Secrets: `GEMINI_API_KEY`; optional `ASSISTANT_MODEL`, `ASSISTANT_DAILY_LIMIT` (default 40). |
| `functions/signup/index.ts` | false | Creates accounts already confirmed (`auth.admin.createUser`, `email_confirm: true`), so no email is sent. Validates input; rate-limited to 5 per IP per hour (`signup_attempts`, stores an IP hash only). |

See `docs/DEVELOPER_GUIDE.md` (architecture) and `docs/HANDOVER.md` (deployment and troubleshooting).

## Database migrations
Exported from the project's migration history into `migrations/` (same SQL, same order, version-prefixed). Apply in file order to a fresh Supabase project.

| File | Purpose |
|---|---|
| `20261119010422_stage5_tables.sql` | organisations, memberships, profiles, projects, drafts, revisions, reviews, audit events; row-level security enabled on every table; grants limited |
| `20261119010436_stage5_helpers_policies.sql` | role helpers, policies, sign-up profile trigger, immutability and append-only guards |
| `20261119085030_stage5_functions.sql` | audit hash chain, organisation/member/project functions, revision workflow (submit, check, approve) |
| `20261119085139_stage5_private_helpers.sql` | internal helpers moved to the `private` schema |
| `20261119194858_dev_autoconfirm_signups.sql` | auto-confirm trigger (kept as a backstop; sign-up now goes through the `signup` function, which confirms accounts itself) |
| `20261120011203_stage5_mfa_export_close.sql` | two-factor rule for review/approval, organisation export, account closure |
| `20261120090928_stage6_assistant_quota.sql` | daily assistant allowance |
| `20261125145846_stage6_response_cache.sql` | pgvector `response_cache` (384-d, HNSW), service-role RPCs: match, store, trim (LRU 10 000), invalidate by fact |
| `20261126035810_stage6_response_cache_touch_clock.sql` | `touch_response_cache` (updates `last_used_at` on a hit) |
| `20261128070000_stage7_accounts_roles.sql` | account tiers (developer/user, original developer seeded), project roles (admin, approver, checker, designer, viewer), personal workspaces, role-based policies and revision workflow, developer console RPCs, platform events, sign-up rate-limit table |

Not captured here: Auth dashboard settings (MFA, leaked-password protection, which should be turned on) and Edge Function secrets.
