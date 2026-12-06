# Next Steps

## Waiting on the owner
1. Answer open questions: Apple Developer Program membership; commercial intent; HAMZA's own
   license; which cloud provider keys come first.
2. Approve creating the private GitHub repo `hamza-ai` and pushing — needed to run CI for the
   first time and close the last Phase 2 exit check ("green in CI").

## Phase 2 leftovers (small)
1. After the remote exists: run CI, fix whatever the hosted runners disagree on (action
   versions in `ci.yml` were not checked against their latest releases).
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
