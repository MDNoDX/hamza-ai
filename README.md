# HAMZA

Personal AI operating companion for macOS — local-first, multi-model, permission-controlled.

**Status:** Phase 2 (foundation) — app shell, Rust core crates, database, policy/audit
skeletons, design tokens, CI and project tooling. No AI features yet; the UI shows only real
core state and "planned / not connected" capability statuses. See `docs/PROJECT_STATUS.md`.

## Layout

| Path | What |
|---|---|
| `apps/desktop` | Tauri 2 + React 19 + TypeScript (strict) + Vite app; `src-tauri/` is the shell crate |
| `crates/hamza-core` | Wiring: `AppCore`, IPC DTOs (TS bindings via ts-rs) |
| `crates/hamza-policy` | Risk levels, grants, taint, path guard (canonicalization, protected roots, symlinks), redaction |
| `crates/hamza-audit` | Append-only audit log with SHA-256 hash chain |
| `crates/hamza-db` | SQLite (bundled, WAL, FTS5) + migrations |
| `crates/hamza-tools` | Capability registry (Available / Missing / Planned / Blocked) |
| `packages/ui` | Design tokens (dark-first, deep blue/violet) + base components |
| `packages/ipc-types` | Generated TypeScript types for IPC (do not edit `src/generated/`) |
| `scripts/` | License gate for JS dependencies |
| `.claude/` | Project rules, skills, subagents, hooks for Claude Code |

## Requirements

macOS (Apple silicon), Rust stable (1.92+), Node 22/24 LTS, pnpm 12, Xcode command line tools.

## Commands

```bash
pnpm install
pnpm tauri dev                          # run the app
cargo test --workspace                  # Rust tests (also regenerates IPC TS bindings)
pnpm test                               # Vitest
pnpm typecheck
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
cargo deny check licenses bans sources  # Rust license gate
node scripts/license-scan.mjs           # JS license gate
pnpm tauri build --bundles app,dmg      # ad-hoc signed DMG (target/release/bundle/dmg)
```

The DMG is ad-hoc signed (`signingIdentity: "-"`), not notarized: on another Mac it needs
System Settings → Privacy & Security → "Open Anyway".

## Documents

| Topic | File |
|---|---|
| Product vision (condensed spec) | `docs/PRODUCT_SPEC.md` |
| Environment (Phase 0) | `docs/ENVIRONMENT_REPORT.md` |
| Research index & findings | `docs/RESEARCH_CATALOG.md`, `docs/research/` |
| Dependency audit | `docs/OPEN_SOURCE_AUDIT.md` |
| Licensing rules | `docs/LICENSE_COMPLIANCE.md` |
| Technology decisions | `docs/TECHNOLOGY_DECISIONS.md` |
| Architecture | `docs/ARCHITECTURE.md` |
| Security | `docs/SECURITY_ARCHITECTURE.md` |
| Performance | `docs/PERFORMANCE_STRATEGY.md` |
| Roadmap | `docs/PRODUCT_ROADMAP.md` |

Private project — all rights reserved.
