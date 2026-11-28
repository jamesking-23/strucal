# Contributing to StruCal

Read `docs/DEVELOPER_GUIDE.md` first. It covers the architecture, the 3-tier assistant pipeline, the Supabase schema and the checklist for adding a module.

## Ground rules

1. **The engine is the single source of truth.** Design maths lives only in `crates/engine`. UIs and the assistant render or explain engine output; they never compute design values.
2. **Every number is traceable.** New checks record clause, formula, substitution and result in the trace, and appear in `registry.rs`.
3. **No placeholders.** Do not merge TODO stubs, mock data or UI-only features. A module either works end to end (engine, WASM, web, desktop, tests) or it is not registered.
4. **Validate inputs.** Reject non-finite and out-of-range values with a message that names the field. The robustness sweep must stay green.
5. **Units on every field.** Use SI units consistently (mm, kN, kNm, MPa, kPa) and state the unit in the field definition.

## Conventions

| Area | Convention |
|---|---|
| Rust | `cargo fmt` (see `rustfmt.toml`). No `unwrap` on user input. Tests sit next to the code or in `modules_tests.rs`. |
| TypeScript | Strict mode. Components in `app/`, logic in `lib/`. No new UI dependencies without discussion. |
| Notation | Bars `4H20`, `H12 @ 150 B1`, `EF`; utilisation `η = Ed ÷ Rd`. |
| Assistant output | Plain text only: no Markdown and no LaTeX. Run new text through `toPlainText`. |
| Design | Monochrome tokens from `globals.css`. No decorative accent colours, gradients, glows or badges beyond verification status. |
| SQL | New version-prefixed migration files only. RLS on every table. Security-definer functions use `set search_path = ''`. |
| Commits | Imperative subject line (for example "Engine: add torsion module"); the body explains why. |

## Before you open a pull request

```bash
cargo fmt --all --check
cargo test -p strucal-engine && cargo test -p strucal-desktop
cd apps/web && npx tsc --noEmit && npm test && npm run build
```

If you changed the engine, also rebuild the WASM bundle and run `node scripts/wasm-smoke.mjs` (see the README).
