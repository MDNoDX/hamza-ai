# Decision Log

Chronological log. Technology decisions with rationale live in `TECHNOLOGY_DECISIONS.md`; this file
records when decisions were made or changed and by whom.

| Date | ID | Decision | Status | By |
|---|---|---|---|---|
| 2026-12-06 | D1–D30 | Initial technology decisions from Phase 1 research | ACCEPTED | Owner |
| 2026-12-06 | P-1 | Repository at `~/Downloads/coding/hamza-ai`; private GitHub remote `MDNoDX/hamza-ai` created after owner approval | ACCEPTED | Owner |
| 2026-12-06 | P-2 | Agent runtime in Rust crates instead of TS packages (deviation from spec's starting layout) | ACCEPTED | Owner |
| 2026-12-06 | P-3 | MVP 0.1 = Phases 2–5 | ACCEPTED | Owner |
| 2026-12-06 | P-4 | Typed IPC via **ts-rs 12** (stable) instead of tauri-specta (still 2.0.0-rc); bindings generated into `packages/ipc-types/src/generated/` by `cargo test`, CI fails if they drift (resolves D29 "confirm at scaffold") | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-5 | Capability status has a 4th state `Planned { phase, missing }` besides Available / Missing / Blocked, so unbuilt features can never render as Available even when their dependencies are present | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-6 | Own 40-line migration runner on `PRAGMA user_version` instead of `rusqlite_migration` (one less dependency; refuses databases newer than the build) | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-7 | Workspace MSRV **1.92** — required by `tauri` 2.13 (with MSRV 1.88 cargo's resolver silently picked tauri 2.11, mismatching `@tauri-apps/api` 2.13) | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-8 | Main window capability grants only `allow-app-info`, `allow-capabilities`, `allow-audit-summary` (no `core:default`, no plugins); app commands restricted via `AppManifest::commands` in `build.rs`; strict CSP | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-9 | CI: build/lint/test on `macos-15`; license and secret scans on `ubuntu-latest` (platform-independent, saves macOS minutes) | ACCEPTED | Phase 2 session |
| 2026-12-06 | P-10 | pnpm installed via Homebrew (pnpm 12.26) — `corepack prepare pnpm@latest` failed with a module-not-found error for pnpm 12 | ACCEPTED | Phase 2 session |
| 2026-12-07 | P-11 | Every UI destination is backed by a registry entry: 13 `Planned { phase }` capabilities added to the built-in catalog (phases from the roadmap), so the UI never invents a status or phase; a Vitest test parses `catalog.rs` and fails if a destination links to an unknown id | ACCEPTED | Phase 3 session |
| 2026-12-07 | P-12 | Virtualized lists via `@tanstack/react-virtual` 3.14 (MIT, no runtime deps; dynamic row measurement and end-anchoring needed for chat in Phase 4) instead of a hand-written list | ACCEPTED | Phase 3 session |
| 2026-12-07 | P-13 | No router library: hash routes (`#/storage`) over a typed destination model; the shell owns ⌘1–⌘7 | ACCEPTED | Phase 3 session |
| 2026-12-07 | P-14 | In-app "Reduce motion" override (UI-only, `localStorage`, sets `<html data-motion="reduce">`) in addition to the macOS setting; no backend authority involved | ACCEPTED | Phase 3 session |
| 2026-12-07 | P-15 | Phase 4 runs as 4 parallel subagent workstreams (A providers, B agent+tasks, C i18n, D security) with strict file ownership in one checkout; the integrator writes shared contracts first (migration 0002, `hamza-providers` chat types + `Provider` trait + `MockProvider`, IPC `DependencyView`/`IpcError.code`) | ACCEPTED | Phase 4 session |
| 2026-12-07 | P-16 | Own HTTP adapters (reqwest 0.13, `native-tls` = macOS Security.framework, no C toolchain) for Anthropic, Ollama (native API, for `keep_alive`/unload) and generic OpenAI-compatible, instead of `genai` (D5 allows direct adapters where a crate lags; `genai` lacks cached-token reporting for some providers, see AI_PROVIDER_CATALOG §1) | ACCEPTED | Phase 4 session |
| 2026-12-07 | P-17 | K12 anchor: audit chain head `(seq, hash)` stored in the login Keychain (`audit:anchor`); verification reports Truncated / AnchorMismatch / AnchorMissing / AnchorUnavailable; anchor lag accepted when the hash at the anchored seq matches (crash window); never auto-re-anchored; a non-secret `audit.anchored_since` setting makes a lost anchor suspicious instead of re-initialized; records are always kept | ACCEPTED | Phase 4 session |
| 2026-12-07 | P-18 | Anchored status is a separate `AnchoredChainStatus` enum (existing `ChainStatus`/`verify_chain` unchanged) | ACCEPTED | Phase 4 session |
| 2026-12-07 | P-19 | Secrets in the file-based login Keychain (generic passwords, service `ai.hamza.desktop`, account `provider:<id>`), not the data-protection keychain (needs entitlements an ad-hoc signed app cannot have); `SecretValue` zeroized on drop (`zeroize`, MIT/Apache); API keys must be 8–512 printable ASCII chars (rejects invisible Unicode from copy-paste); `KeychainError` carries only OSStatus codes | ACCEPTED | Phase 4 session |
| 2026-12-07 | P-20 | i18n without a dependency: typed `uz.ts` (source of truth) + `en.ts` of the same shape (missing key = compile error), `Intl` for plurals/dates/numbers with en-US fallback when a runtime lacks Uzbek data; locale in `localStorage` (`hamza.locale`, default `uz`); Uzbek Latin with U+02BB (oʻ, gʻ) and U+02BC (tutuq belgisi) enforced by the quality test | ACCEPTED | Phase 4 session |
| 2026-12-08 | P-21 | Fail closed on audit integrity: the anchored chain status is checked live on every grant lookup, approval request and grant creation; when it is not Valid there are no grants and approvals are denied (chat without tools still works, with a notice) | ACCEPTED | Phase 4 session |
| 2026-12-08 | P-22 | Approval ids come from one process-wide counter and are bound to their run; `approval_respond(run_id, approval_id, …)` answers only the owning run | ACCEPTED | Phase 4 session |
| 2026-12-08 | P-23 | Monthly budgets are re-checked before every model request (not only at run start); providers over budget are dropped from the plan; month spend computed in UTC from the ledger; warning at 80 % | ACCEPTED | Phase 4 session |
| 2026-12-08 | P-24 | The UI shows the model that actually served the answer (`ModelServed` event on fallback), and the ledger row is attributed to it | ACCEPTED | Phase 4 session |
| 2026-12-08 | P-25 | Demo tools may write only inside `<data dir>/workspace` (PathGuard protects the data dir except the workspace); "remember" grants for writes are path-tree scoped | ACCEPTED | Phase 4 session |
