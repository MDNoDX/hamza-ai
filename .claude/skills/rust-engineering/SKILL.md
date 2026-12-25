---
name: rust-engineering
description: Use when writing or reviewing Rust in the HAMZA Cargo workspace (hamza-core, hamza-db, hamza-policy, hamza-audit, hamza-tools) - crate boundaries, errors, SQLite migrations, tests, fmt/clippy.
---
# Rust engineering (HAMZA)

## Workspace
Crates in `crates/`; dependencies point downward only. `hamza-policy`, `hamza-db`, `hamza-audit` depend on no other
internal crate. `hamza-core` wires everything (AppCore, IPC DTOs with ts-rs). `hamza-tools` holds the capability registry
(Available / Missing deps / Planned / Blocked). Rust edition 2024.

## Commands
- `cargo fmt --all`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace` (also regenerates ts-rs bindings)
- `cargo test -p <crate> <name>` for a focused run.

## Conventions
- Libraries: `thiserror` enums, no `anyhow` in library crates. No `unwrap()`/`expect()` outside tests.
- Public types that cross IPC derive `TS`; keep them plain data (no secrets, no paths that are not canonicalized).
- Do not log or `Debug`-print secret-bearing types; redact via `hamza-policy` redaction before logging.
- Unit tests next to code. Use `tempfile` for filesystem and SQLite tests; never touch the real home directory.
- Look up crate APIs via context7 (rusqlite, ts-rs, tauri, thiserror) before writing against them.

## SQLite (hamza-db)
- rusqlite with `bundled`; WAL mode; foreign keys on.
- Migrations are ordered, idempotent steps keyed by `PRAGMA user_version`. Add a new migration; never edit a shipped one.
- Each migration needs a test: fresh DB reaches latest version, and upgrading from the previous version keeps data.
- Audit tables are special: append-only triggers (see `security-audit` skill). Do not add UPDATE/DELETE paths to them.

## Policy integration checklist (new tool or capability)
1. Declare the tool's risk level (ReadOnly / Low / Modifying / HighImpact) and its target resolution.
2. Execute only after a policy decision (allow / ask / deny), then verify, then write an audit record.
3. Register the capability with an honest status; do not mark Available until it works on the real Mac.
4. Tests: allowed, denied, ask path, tainted-input path, and an audit record assertion.

## Pitfalls
- Clippy is strict (`-D warnings`): fix, do not `#[allow]` without a comment.
- Adding a dependency: check its license against `docs/licensing/LICENSE_COMPLIANCE.md` (`cargo deny check` if configured).
- A cyclic or upward dependency is a design bug; move the shared type down instead.
- Blocking SQLite or filesystem calls inside async tasks: use `spawn_blocking`.
