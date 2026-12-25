# HAMZA

Shaxsiy, avvalo mahalliy ishlaydigan AI yordamchi — macOS uchun. Oʻzbekcha va inglizcha.
A personal, local-first AI companion for macOS, in Uzbek and English.

**Oʻrnatish · Install:** [docs/INSTALL.md](docs/INSTALL.md) — `scripts/install.sh`

| | |
|---|---|
| Suhbat · Chat | Local models through Ollama, or your own cloud API key; free models only by default |
| Jonli suhbat · Live conversation | **⌥ Space** from any app, then just talk: HAMZA listens, answers aloud and listens again |
| Koʻnikmalar · Skills | 13 ready-made (translator, letters, day plan, documents, English practice…), your own, or a `SKILL.md` file |
| Mac | Live metrics, storage scan and cleanup to the Trash, apps, files |
| Hujjatlar · Documents | Read PDF, Word, Excel, PowerPoint; create Word and Excel files |
| Internet | Read and summarize a page with its source; web search with your own Brave key |
| Studio | GIF and audio with your installed ffmpeg |
| Eslatmalar · Reminders | One-time and repeating, as macOS notifications |

**Xavfsizlik · Safety:** every action the assistant takes goes through a policy gate and an audit log;
risky ones ask first. API keys live only in the macOS Keychain. Deleting means moving to the Trash.

**Yengil · Light:** after the window closes, HAMZA stays in the menu bar and frees the window's memory.

**Holat · Status:** in development. What is built, tested and not yet tried on a real Mac is listed
honestly in [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md).

# Development

## Layout

| Path | What |
|---|---|
| `apps/desktop` | Tauri 2 + React 19 + TypeScript (strict) + Vite app; `src-tauri/` is the shell crate |
| `crates/hamza-core` | Wiring: `AppCore`, IPC DTOs (TS bindings via ts-rs) |
| `crates/hamza-policy` | Risk levels, grants, taint, path guard (canonicalization, protected roots, symlinks), redaction |
| `crates/hamza-audit` | Append-only audit log with SHA-256 hash chain |
| `crates/hamza-db` | SQLite (bundled, WAL, FTS5) + migrations |
| `crates/hamza-skills` | `SKILL.md` parsing, built-in skills, choosing one for a message |
| `crates/hamza-tools` | Capability registry (Available / Missing / Planned / Blocked) |
| `packages/ui` | Design tokens (dark-first, deep blue/violet) + base components |
| `packages/ipc-types` | Generated TypeScript types for IPC (do not edit `src/generated/`) |
| `scripts/` | Install, build, local signing, checks, license gate |
| `.claude/` | Project rules, skills, subagents, hooks for Claude Code |

## Requirements

macOS (Apple silicon), Rust stable (1.92+), Node 22/24 LTS, pnpm 12, Xcode command line tools.

## Commands

`scripts/check.sh all` runs every gate; `scripts/build-app.sh` builds the signed app.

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
| Product vision (condensed spec) | `docs/product/PRODUCT_SPEC.md` |
| Environment (Phase 0) | `docs/research/ENVIRONMENT_REPORT.md` |
| Research index & findings | `docs/research/RESEARCH_CATALOG.md`, `docs/research/` |
| Dependency audit | `docs/licensing/OPEN_SOURCE_AUDIT.md` |
| Licensing rules | `docs/licensing/LICENSE_COMPLIANCE.md` |
| Technology decisions | `docs/architecture/TECHNOLOGY_DECISIONS.md` |
| Architecture | `docs/architecture/ARCHITECTURE.md` |
| Security | `docs/architecture/SECURITY_ARCHITECTURE.md` |
| Performance | `docs/architecture/PERFORMANCE_STRATEGY.md` |
| Roadmap | `docs/product/PRODUCT_ROADMAP.md` |

## License

[MIT](LICENSE). Libraries and models keep their own licenses: see `docs/licensing/LICENSE_COMPLIANCE.md`.
