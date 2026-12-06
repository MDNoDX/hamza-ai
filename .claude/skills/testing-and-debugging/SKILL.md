---
name: testing-and-debugging
description: Use when running, writing or debugging tests in HAMZA (cargo, vitest, ts-rs binding regeneration), debugging the Tauri app, or reporting what was and was not verified.
---
# Testing and debugging (HAMZA)

## Suites
| What | Command |
|---|---|
| Rust format check | `cargo fmt --all -- --check` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust tests | `cargo test --workspace` (single crate: `cargo test -p hamza-policy`) |
| TS types | `pnpm typecheck` |
| TS tests | `pnpm test` (vitest with jsdom) |
| App, dev | `pnpm tauri dev` |
| App, DMG | `pnpm tauri build --bundles dmg` |

## ts-rs bindings
`cargo test -p hamza-core` regenerates `packages/ipc-types/src/generated/`. After changing any DTO, run it, then
`pnpm typecheck`. Never hand-edit generated files. If the diff in `generated/` is unexpected, a DTO changed.

## Frontend tests
vitest + jsdom: no real Tauri runtime. Mock the `src/ipc.ts` wrappers, not `invoke` internals. Test that the UI renders
"not connected" and capability states from registry data, and never shows invented values.

## Rust tests
Use `tempfile` for dirs and SQLite files; never touch `~` or system paths. Policy and audit changes need negative tests
(denied, tampered, symlink escape). Name tests after the behaviour.

## Debugging the app
- Logs: `RUST_LOG=debug pnpm tauri dev` (or `RUST_LOG=hamza_policy=trace` for one crate).
- Webview devtools: right-click -> Inspect in dev builds; check the console for "not allowed" errors, which usually mean a
  missing `allow-<command>` in the capability file or a missing entry in `build.rs`.
- Command works in dev but not in the bundle: compare CSP and PATH (GUI apps get a minimal PATH on macOS).
- Failing ts-rs or type errors after a Rust change: regenerate bindings first.
- Flaky SQLite tests: check WAL files in temp dirs and that each test uses its own database.

## Reporting honestly
End every task with: what was run and passed, what was run and failed, what was NOT run (and why: tool missing, needs the
real Mac, needs a signed build). "Builds" is not "works"; VERIFIED means the full workflow ran on the real Mac. Never
claim a test passed without seeing its output. Update `docs/PROJECT_STATUS.md` and `docs/BUILD_LOG.md` accordingly.
