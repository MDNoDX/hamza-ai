---
name: tauri-engineering
description: Use when changing the Tauri 2 desktop app in apps/desktop/src-tauri - adding or changing commands, capabilities/permissions, CSP, tauri.conf.json, bundling the ad-hoc signed DMG, or debugging a command the frontend cannot call.
---
# Tauri engineering (HAMZA)

Tauri 2.13.x only. Never use v1 APIs or the v3 alpha. Before changing config or plugin usage, look up current docs with
context7 (library `tauri`), not memory.

## Layout
- `apps/desktop/src-tauri/src/lib.rs` - command handlers and builder.
- `apps/desktop/src-tauri/build.rs` - `AppManifest::commands(&[...])` restricts which app commands exist.
- `apps/desktop/src-tauri/capabilities/*.json` - what the window may call.
- `apps/desktop/src-tauri/tauri.conf.json` - CSP, bundle, signing (`signingIdentity: "-"`, ad-hoc).
- `apps/desktop/src/ipc.ts` - the only place the frontend calls `invoke`.

## Permission model
- Commands listed in `AppManifest::commands` get generated permissions `allow-<command>` (kebab-case).
- A capability file grants those permissions to a window. A command missing from either place fails at runtime with a
  "not allowed" error even though it compiles.
- The frontend has no authority: do not add fs, shell, http or opener plugins to capabilities. Keep the list minimal.
- CSP stays strict (no `unsafe-eval`, no remote scripts, no wildcard connect-src). Ask before loosening anything.

## Add a command end to end
1. Define request/response DTOs in `hamza-core` with `#[derive(Serialize, Deserialize, TS)]` and a `#[ts(export)]`.
2. Implement the command in `lib.rs`; it must call into `AppCore` and go through `hamza-policy` for anything with side effects.
   Return `Result<T, E>` where E is serializable and carries no secrets.
3. Register it in `tauri::generate_handler![...]`.
4. Add the name to the commands list in `build.rs`.
5. Add `allow-<command>` to the capability file.
6. Regenerate bindings: `cargo test -p hamza-core` (writes `packages/ipc-types/src/generated/`). Do not hand-edit them.
7. Add a typed wrapper in `apps/desktop/src/ipc.ts`.
8. Add a Rust unit test and a vitest test for the wrapper; run `pnpm typecheck`.

## Build and launch check
- Dev: `pnpm tauri dev`.
- DMG: `pnpm tauri build --bundles dmg` (ad-hoc signed; Gatekeeper will warn on other machines, expected).
- After a build, actually launch the `.app` from `target/release/bundle/macos/` and confirm the window renders and one
  command round-trips. A successful build is not proof the app works.

## Pitfalls
- GUI apps launched from Finder get a minimal PATH (`/usr/bin:/bin:/usr/sbin:/sbin`). Tools like `brew`, `node`, `ffmpeg`
  are not found; resolve absolute paths or probe known locations, and report "Missing deps" in the registry instead of failing.
- Changing `build.rs` or capabilities requires a rebuild; the dev server hot reload does not pick it up.
- Dev (`localhost` webview) and bundled builds differ in CSP and origins; test the bundled app for CSP breakage.
- Keep window/webview permissions per capability file; do not use a wildcard `windows`.
