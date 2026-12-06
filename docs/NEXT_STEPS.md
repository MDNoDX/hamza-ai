# Next Steps

## Waiting on the owner
1. Answer open questions: Apple Developer Program membership; commercial intent; HAMZA's own
   license; which cloud provider keys come first.
2. ~~Approve the private GitHub repo~~ — done 2026-12-06: https://github.com/MDNoDX/hamza-ai
   (private). Pushes still need owner approval per change set.

## Phase 2 leftovers (small)
1. ~~Run CI on GitHub~~ — done: run 47654228918 on `ccf3013` green (build/lint/test on macOS,
   license gate, secret scan). Other action versions in `ci.yml` still not checked against latest.
2. Replace the default Tauri icons with a HAMZA icon (`pnpm tauri icon <1024px png>`).
3. Optional: use Node 24 LTS locally (Node 23 works but jsdom declares it unsupported).

## Phase 3 — Interface (next session)
See `PRODUCT_ROADMAP.md` Phase 3: app shell + contextual navigation, Home dashboard (real
time/date, "not connected" placeholders), Ask HAMZA workspace, capability-status components,
empty/loading states. Build on `packages/ui` tokens and `apps/desktop/src/status.ts`.

## Carry into Phase 4 (from Phase 2 findings)
- Grant persistence API on the existing `grants` table (only user-origin grants; DB CHECK
  already rejects HIGH_IMPACT).
- Wire `PolicyEngine::evaluate` + `PathGuard::recheck` + audit record into the first real tool
  execution path; there are no tools yet, so the engine is tested but not yet used.
- Anchor the audit chain head outside SQLite (e.g. Keychain) so truncating the newest rows or
  dropping the table is detectable (see KNOWN_ISSUES K12).
- `SystemProbe`: Keychain key presence, worker runtimes, TCC permissions (currently always
  reported "missing").
