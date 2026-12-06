# Project Status

Last updated: 2026-12-06 (session 2 — Phase 2)

| Phase | Status | Notes |
|---|---|---|
| 0 Environment | VERIFIED | `ENVIRONMENT_REPORT.md` — measured on the dev Mac |
| 1 Research & architecture | VERIFIED | All Phase 1 docs written; decisions D1–D30 approved by owner 2026-12-06 |
| 2 Foundation | VERIFIED | All exit checks pass locally on the dev Mac and CI is green on GitHub (run 47654228918, `ccf3013`) |
| 3–16 | PLANNED | See `PRODUCT_ROADMAP.md` |

## Phase 2 exit check (2026-12-06)

| Check | Result |
|---|---|
| `pnpm tauri dev` opens the window | ✅ window opened, showed live core data (schema v1, WAL, FTS5, audit chain verified, registry statuses) |
| `cargo test --workspace` green | ✅ 73 Rust tests pass; `cargo fmt --check` and `clippy -D warnings` clean |
| `pnpm test` green | ✅ 79 Vitest tests (ui 72, desktop 7); `pnpm typecheck` clean |
| License gate | ✅ `cargo deny check licenses bans sources` ok; `scripts/license-scan.mjs` ok (4 prod JS packages) |
| Secret scan | ✅ `gitleaks git` (history) and `gitleaks dir` (sources) — no leaks |
| Ad-hoc DMG builds and launches | ✅ `HAMZA_0.1.0_aarch64.dmg` (3.1 MB), `codesign --verify --deep --strict` ok, `Signature=adhoc`; app launched from the mounted DMG, wrote its start record, window rendered |
| Green **in CI** | ❌ not verified — workflow `.github/workflows/ci.yml` never executed |

## Feature status
- Implemented + tested (foundation, not user features): `hamza-policy` (risk levels, grants,
  taint, path guard, redaction), `hamza-audit` (append-only + hash chain), `hamza-db`
  (migrations, WAL, FTS5, settings), `hamza-tools` (capability registry), `hamza-core`
  (AppCore + IPC DTOs), desktop shell with 3 read-only commands, `packages/ui` tokens/components.
- Only capability with status `Available` in the app: `core.audit`. Everything else shows
  `Planned · Phase N` or `Unavailable` from the registry.
- `UNAVAILABLE` on current hardware/licensing: local text/image-to-video generation, Telegram
  personal-account AI summarization, Remotion composition (pending license answer).

## Repository
- Private GitHub repo https://github.com/MDNoDX/hamza-ai, branch `main` tracks `origin/main`.
- First CI run failed only in the secret-scan job (gitleaks-action range bug on a root commit,
  0 bytes scanned — not a leak); replaced with pinned, checksum-verified gitleaks CLI scanning
  full history (`ccf3013`). Second run green.
