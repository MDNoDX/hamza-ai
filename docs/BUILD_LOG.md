# Build Log

## 2026-12-06 — Session 1: Phase 0 + Phase 1
- Measured environment (M1 Pro, 16 GB, macOS 27.2.1, 131 GB free; swap 2.7 GB at idle).
- Created local repo `~/Downloads/coding/hamza-ai` (git, branch main).
- Ran three parallel research passes (AI/agents/providers; media/creative; desktop/macOS/docs/
  security) → `docs/research/01–03`.
- Wrote: PRODUCT_SPEC, ENVIRONMENT_REPORT, RESEARCH_CATALOG, OPEN_SOURCE_AUDIT, LICENSE_COMPLIANCE,
  TECHNOLOGY_DECISIONS, ARCHITECTURE, SECURITY_ARCHITECTURE, PERFORMANCE_STRATEGY, PRODUCT_ROADMAP,
  session docs, root CLAUDE.md.
- Not done: no code, no benchmarks, no GitHub remote. Many research facts marked `[S]`/`[K]` are
  unverified (listed in research files' "Risks/unknowns").

## 2026-12-06 — Session 2: Phase 2 Foundation
- Tooling: pnpm 12.26 via Homebrew (corepack failed for pnpm 12); Tauri CLI as the
  `@tauri-apps/cli` 2.13 dev dependency; added rustfmt + clippy components (were missing);
  gitleaks 8.30 and cargo-deny 0.22 via Homebrew. Tauri config checked against current docs
  (context7) and a fresh `create-tauri-app` 4.7.5 react-ts scaffold used as reference only.
- Cargo workspace (edition 2024, MSRV 1.92): `hamza-policy`, `hamza-audit`, `hamza-db`,
  `hamza-tools`, `hamza-core`, plus `apps/desktop/src-tauri` (`hamza-desktop`). 72 unit tests:
  risk ordering, HIGH_IMPACT never pre-approvable (grant constructor, policy engine, SQL CHECK),
  canonicalization incl. non-existent targets, `..` escapes, symlink into protected root,
  act-on-link mode, dangling links, `.git` anywhere, TOCTOU recheck, taint escalation, audit
  append/verify, trigger-blocked UPDATE/DELETE, tamper and deletion detection, migrations,
  WAL, FTS5, newer-schema refusal, registry statuses, binary probe.
- Desktop: Tauri 2.13 + React 19.3 + TS 6.0 strict + Vite 8. Three read-only commands
  (`app_info`, `capabilities`, `audit_summary`), restricted with `AppManifest::commands`; the
  main capability grants only those three (no `core:default`, no plugins); strict CSP;
  data dir `~/Library/Application Support/ai.hamza.desktop` created 0700.
- Typed IPC: ts-rs 12 → `packages/ipc-types/src/generated/`.
- `packages/ui`: tokens (CSS + typed mirror, test keeps them in sync; WCAG AA contrast tests;
  reduced-motion zeroes durations), Button, Card, StatusBadge.
- CI: `.github/workflows/ci.yml` (macos-15 build/fmt/clippy/test/bindings-drift/typecheck/
  vitest; ubuntu license gate + gitleaks). **Never run** — no remote.
- `.claude/`: settings with two hooks (rustfmt after edits; block `git commit` on secrets via
  gitleaks, grep fallback), 3 path-scoped rules, 5 skills, 3 subagents. Hooks tested by piping
  sample JSON; secret hook tested in a throwaway repo (blocks a fake AWS key, passes clean files).
- DMG: `pnpm tauri build --bundles app,dmg` → ad-hoc signed app (6.6 MB) + DMG (3.1 MB);
  hdiutil verify ok; launched from the mounted DMG; window rendered live data.
- Problem found and fixed: with MSRV 1.88 cargo's MSRV-aware resolver chose `tauri` 2.11.6,
  which the CLI rejected as mismatched with `@tauri-apps/api` 2.13 → MSRV raised to 1.92.
- Observed: a copy of the built app appeared in `/Applications/HAMZA.app` at 17:59 and was
  running; this session did not copy it there (likely dragged from the DMG window that
  `bundle_dmg.sh` opens). Left untouched.
- Not verified: CI on GitHub; DMG on a second/clean Mac (Gatekeeper "Open Anyway" path);
  `.claude/rules` `paths:` frontmatter being honoured by Claude Code; light theme (none yet).
- Post-commit security review (automated) raised 3 findings; handled:
  1. Protected-root / `.git` matching was case-sensitive while APFS is case-insensitive
     (`canonicalize` only fixes case of existing components, so a new `.GIT/hooks/...` slipped
     through) → matching now ignores ASCII case; test added.
  2. Audit chain is unkeyed and tail truncation is undetectable → already K12; plan sharpened
     (HMAC with Keychain key + anchored head), Phase 4.
  3. Secret-commit hook only scanned the index, so `git commit -a`/pathspec commits could include
     unscanned changes → hook now also scans unstaged tracked changes (gitleaks and fallback);
     tested in a throwaway repo.
- Follow-up review: the case folding from fix 1 was also applied to exceptions (allow list),
  which could lift protection for `/usr/LOCAL` on a case-sensitive volume → exceptions match
  exactly again; folding applies only to deny lists. Test added.

## 2026-12-06 — Session 1 (continued): GitHub remote + first CI
- Owner approved the private repo. History scanned locally with gitleaks (no leaks), then
  `gh repo create MDNoDX/hamza-ai --private` and pushed `main`.
- CI run 47653954178: macOS build/lint/test ✅, license gate ✅, secret scan ❌ — gitleaks-action
  computed `<root>^..HEAD` on the first push, git errored, 0 bytes scanned (not a finding).
- Fix `ccf3013`: install gitleaks 8.30.1 from GitHub releases with SHA-256 checksum check, run
  `gitleaks git --redact --exit-code 1 .` over full history. CI run 47654228918: all jobs ✅.
