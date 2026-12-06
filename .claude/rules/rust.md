---
paths:
  - "crates/**/*.rs"
  - "apps/desktop/src-tauri/**/*.rs"
---
# Rust rules

- Dependency direction is downward only: `hamza-core` -> {tools, agent, tasks, ...} -> {policy, db, audit}.
  `hamza-policy`, `hamza-db`, `hamza-audit` depend on no other internal crate. Never add an upward or cyclic dependency.
- No `unwrap()` / `expect()` / `panic!` in non-test code. Return `Result`; library crates define errors with `thiserror`.
- Every tool call goes through `hamza-policy` (risk level, grants, taint). Never add a bypass, a "trusted caller" flag or a
  direct execution path that skips the policy decision and the audit record.
- Secrets never appear in logs, errors, SQLite rows, audit entries or `Debug` output. Redact before logging; do not derive
  `Debug` on types that hold secret material.
- Unit tests live next to the code (`#[cfg(test)] mod tests`); cross-crate and security tests go under `tests/`.
- IPC DTOs in `hamza-core` derive `ts_rs::TS`; do not hand-write the matching TypeScript.
- Before finishing: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Check current crate APIs with context7 before writing against them (Tauri 2.13.x, rusqlite, ts-rs).
