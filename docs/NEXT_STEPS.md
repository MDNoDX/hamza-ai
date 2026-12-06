# Next Steps

## Waiting on the owner
1. Approve or amend decisions D1–D30 (`TECHNOLOGY_DECISIONS.md`) and the architecture.
2. Answer open questions: Apple Developer Program membership; commercial intent; HAMZA's own
   license; which cloud provider keys come first.
3. Approve creating the private GitHub repo `hamza-ai` and pushing.

## Phase 2 — Foundation (next session)
1. Install Tauri CLI and pnpm (corepack or brew).
2. Cargo workspace: `hamza-core`, `hamza-db`, `hamza-policy`, `hamza-audit`, `hamza-tools`
   (skeletons with real unit tests: risk evaluation, path canonicalization/protected roots,
   audit append).
3. `apps/desktop` Tauri 2 + React + TS + Vite; minimal capability files; typed IPC.
4. `packages/ui` design tokens (dark, deep blue/violet), base components.
5. SQLite migrations (settings, grants, audit, tasks).
6. CI (GitHub Actions, macOS runner): fmt, clippy, cargo test, typecheck, vitest, license scan,
   secret scan.
7. `.claude/`: rules, first skills (tauri-engineering, rust-engineering, filesystem-security,
   security-audit, testing-and-debugging), subagents, safe hooks (format, secret block).
8. Ad-hoc signed DMG build that launches.

Exit check: see `PRODUCT_ROADMAP.md` Phase 2 row.
