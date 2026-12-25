# Phase 1–3 Baseline Report

Re-validated from the real repository on 2026-12-07 before Phase 4, as required by
`EXPANDED_PRODUCT_REQUIREMENTS.md` §1.1. Earlier "VERIFIED" marks were **not** taken on trust; every
check below was re-run today on the dev Mac (MacBook Pro M1 Pro, 16 GB, macOS 27.2.1).

## Repository state
- Branch `main`, clean working tree, in sync with private `origin/main` (MDNoDX/hamza-ai).
- HEAD `cee27a3`; last CI run on that SHA: **success**.
- Crates: `hamza-policy`, `hamza-audit`, `hamza-db`, `hamza-tools`, `hamza-core`;
  app `apps/desktop` (+ `src-tauri`), packages `ui`, `ipc-types`.
- `claude` CLI is not on PATH here (sessions run from the Claude desktop app), so
  `claude --resume --fork-session` is not used; the Phase 4 session is created with the app's
  session API instead (see `PHASE_04_PLAN.md`).

## Checks run today

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --all --check` | ✅ |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | ✅ clean |
| Rust tests | `cargo test --workspace` | ✅ 73 passed, 0 failed |
| JS tests | `pnpm test` (vitest) | ✅ 130 passed (81 desktop + 49 ui) |
| Typecheck | `pnpm typecheck` | ✅ |
| License gate | `pnpm license-scan` | ✅ 6 production packages, all allowlisted |
| Secret scan | `gitleaks git` (full history) | ✅ no leaks |
| Release build | `pnpm tauri build --bundles app,dmg` | ✅ `HAMZA.app` 7.25 MiB, DMG 4.39 MiB, ad-hoc signed (`ai.hamza.desktop`) |
| Packaged launch | `open -n …/HAMZA.app` | ✅ starts; main process ~101–106 MB RSS, ~0% CPU idle after 16 s (WebKit helper processes not isolated — not measured) |

## Milestone classification

| Milestone | Classification | Evidence / notes |
|---|---|---|
| Phase 0 — environment report | VERIFIED_COMPLETE | `ENVIRONMENT_REPORT.md`, measured |
| Phase 1 — research & architecture docs | VERIFIED_COMPLETE | All 8 documents present; decisions D1–D30 approved by owner |
| Phase 2 — Cargo/pnpm workspace, crates, migrations | VERIFIED_COMPLETE | Tests + clippy re-run today |
| Phase 2 — policy engine (risk, grants, taint, path guard, redaction) | VERIFIED_COMPLETE (as library) | Unit tests; not yet exercised by a real agent loop (Phase 4) |
| Phase 2 — audit log (append-only, hash chain) | PARTIALLY_COMPLETE | Tail truncation undetectable until chain head is anchored in Keychain (K12) — **Phase 4 item, not a blocker** |
| Phase 2 — CI (fmt, clippy, tests, typecheck, license, secrets) | VERIFIED_COMPLETE | Green on GitHub for `cee27a3` |
| Phase 2 — `.claude/` rules, skills, agents, hooks | IMPLEMENTED_BUT_UNVERIFIED | Files exist; whether rule `paths:` frontmatter is honoured was never confirmed |
| Phase 2 — ad-hoc DMG | VERIFIED_COMPLETE (this Mac) | Rebuilt and launched today; clean/second Mac + Gatekeeper path not tested |
| Phase 3 — app shell, contextual navigation, Home, Ask workspace | VERIFIED_COMPLETE (original criteria) | Tests, screenshots in `docs/history/phase3-screenshots/`, CI green |
| Phase 3 — reduced motion | PARTIALLY_COMPLETE | In-app override verified; macOS system Reduce Motion toggle not tested |
| Phase 3 — Uzbek UI (new requirement §10) | NOT_IMPLEMENTED | No i18n layer; ~100 hard-coded English strings in `apps/desktop/src` → **Phase 4 scope** |
| AI chat, providers, tools, tasks | NOT_IMPLEMENTED | Correctly shown as "Planned · Phase 4" in UI |

## Defects / gaps found and whether they block Phase 4

| Gap | Blocks Phase 4? | Plan |
|---|---|---|
| No localization (new Uzbek-first requirement) | No — it **is** Phase 4 work | i18n layer + `uz` default + `en` switch in Phase 4 |
| K12 audit tail truncation | No | Keychain anchor in Phase 4 |
| An older copy of HAMZA is installed and running from `/Applications/HAMZA.app` (not placed by any session) | No | Owner may remove it; it can confuse TCC/permission tests later |
| `.claude/rules` path scoping unverified | No | Check during Phase 4 |

**Conclusion:** Phases 0–3 are intact. No defect blocks Phase 4.
