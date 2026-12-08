# Next Steps

> Phase order: `UPDATED_MASTER_ROADMAP.md`. Phase 4 leftovers: `PHASE_04_NEXT_STEPS.md`.

## Phase 5 checkpoint (2026-12-08, branch `main`)
Done: orb (`apps/desktop/src/orb/`: `orbState.ts` derives idle/thinking/speaking/executing/error/sleep
from real Ask run state; `OrbScene.tsx` lazy R3F scene, calm states at 20/8 fps, stops when the
window is hidden; `Orb.tsx` static fallback for reduced motion / no WebGL2). Tests: `orbState.test.ts`.
Next, in order:
1. Look at the orb in the packaged app (WKWebView) and measure fps/CPU/GPU per state with Activity
   Monitor/Instruments → `docs/BENCHMARKS.md` (acceptance needs numbers).
2. Native mic capture (Rust `cpal`) → level stream over a Tauri Channel → LISTENING state + orb
   membrane driven by RMS. Needs mic TCC; ad-hoc signing may reset it (K4/K13).
3. Silero VAD + push-to-talk turn; ASR: English local (whisper.cpp) and Uzbek via an owner-approved
   cloud option (Gemini audio input with the free key is a candidate — verify Uzbek quality first).
4. TTS + SPEAKING driven by playback level; barge-in by button (AEC is Phase 6).

## Waiting on the owner
1. Answer open questions: Apple Developer Program membership; commercial intent; HAMZA's own
   license; which cloud provider keys come first.
2. ~~Approve the private GitHub repo~~ — done 2026-12-06: https://github.com/MDNoDX/hamza-ai
   (private). Pushes still need owner approval per change set.

## Phase 2 leftovers (small)
1. ~~Run CI on GitHub~~ — done: run 47654228918 on `ccf3013` green (build/lint/test on macOS,
   license gate, secret scan). Other action versions in `ci.yml` still not checked against latest.
2. ~~Replace the default Tauri icons~~ — done in Phase 3 (`8188821`).
3. Optional: use Node 24 LTS locally (Node 23 works but jsdom declares it unsupported).

## Phase 3 — leftovers
1. ~~Push Phase 3 and confirm CI~~ — done 2026-12-07: run 47745802190 green.
2. Toggle macOS System Settings → Accessibility → Display → Reduce motion once and confirm the
   app follows it (only the in-app override was exercised).
3. Quick VoiceOver pass over the rail, tabs, composer and status badges.
4. Rebuild the ad-hoc DMG to check the new icon in Finder/Dock.

## Carry into Phase 4
- Wire Ask HAMZA: pass `onSend` to `Composer`, dispatch `conversationReducer` events from the
  streaming provider, render `ApprovalCard` from a ts-rs approval DTO (replace the UI-side
  `ApprovalRequest` type).

## Carry into Phase 4 (from Phase 2 findings)
- Grant persistence API on the existing `grants` table (only user-origin grants; DB CHECK
  already rejects HIGH_IMPACT).
- Wire `PolicyEngine::evaluate` + `PathGuard::recheck` + audit record into the first real tool
  execution path; there are no tools yet, so the engine is tested but not yet used.
- Anchor the audit chain head outside SQLite (e.g. Keychain) so truncating the newest rows or
  dropping the table is detectable (see KNOWN_ISSUES K12).
- `SystemProbe`: Keychain key presence, worker runtimes, TCC permissions (currently always
  reported "missing").
