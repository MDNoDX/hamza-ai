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
