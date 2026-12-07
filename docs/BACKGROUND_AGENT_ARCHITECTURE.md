# Background Agent Architecture (Always-On HAMZA)

Status: DESIGN for Phase 6. No code yet. Evidence: `research/05-voice-wake-background.md`.
Requirements: `EXPANDED_PRODUCT_REQUIREMENTS.md` §4, §11.

## 1. Goals
HAMZA keeps listening for "Hamza" and keeps running tasks after the main window is closed; the
user can always see the mic state, pause it instantly, or stop everything. Uses only registered,
documented macOS mechanisms — no hidden shell processes or unmanaged binaries.

## 2. Two-stage design

### Stage 6a — single process (ship first)
```
HAMZA.app (Tauri, one process)
 ├─ window closed → app keeps running: prevent exit on last window close,
 │   ActivationPolicy::Accessory (no Dock icon), menu bar (tray) icon stays
 ├─ hamza-core: agent, tasks, policy, audit (unchanged)
 ├─ audio thread (Rust, CoreAudio/cpal): ring buffer + VAD + wake-word engine
 └─ launch at login: SMAppService main-app login item (via Tauri autostart plugin or a tiny objc2 call)
```
Simple, one TCC identity (the app), easy to test. Limit: no system echo cancellation yet;
barge-in by button/PTT.

### Stage 6b — native helper (when 6a is stable)
```
HAMZA.app
 ├─ Contents/Library/LaunchAgents/ai.hamza.voice-agent.plist   (registered with SMAppService.agent)
 ├─ HAMZA Voice Agent (Swift helper, per-user LaunchAgent)
 │    AVAudioEngine VoiceProcessingIO (AEC) · wake word · VAD · TTS playback · MenuBarExtra status
 │    ↕ XPC (Mach service) or 0600 Unix socket + per-launch secret (SECURITY_ARCHITECTURE §3)
 ├─ hamza-core (main app, may be closed) ─ started on wake event if not running
 └─ ASR / TTS heavy workers: separate restartable processes, unloaded when idle
```
- **Per-user LaunchAgent, not a LaunchDaemon**: TCC microphone permission is per user; a daemon
  is the wrong identity.
- Microphone permission attribution for an embedded LaunchAgent is not well documented → must be
  tested with a **stable signing identity**. Ad-hoc signing changes on every build and resets TCC
  grants (K4/K13), so Phase 6 needs at least a stable local code-signing certificate, ideally a
  Developer ID.

## 3. Settings and state (all shown truthfully)

| Setting | Effect |
|---|---|
| Launch at login | Registers/unregisters login item (6a) or agent (6b) via SMAppService |
| Background agent enabled | App/helper stays alive when window closes |
| Wake-word listening | Audio thread/helper captures mic and runs the detector |
| Listen while window closed | Allows wake detection without the main window |
| Pause microphone (temporary) | Stops capture immediately; auto-resume timer optional |
| Stop HAMZA completely | Stops capture, cancels tasks, unregisters nothing, exits all HAMZA processes |

State machine: `Off → Starting → Listening ↔ Paused → Activated (conversation) → Listening`, plus
`PermissionMissing`, `MicUnavailable`, `Error(reason)`. Menu bar icon + window + orb (SLEEP state)
all read the same state from core; none can show "listening" while capture is off, or vice versa.

## 4. Wake word "Hamza"

| Candidate | License / terms | Verdict |
|---|---|---|
| Picovoice Porcupine | No personal/non-commercial tier per FAQ; free AccessKeys reported to stop working after 2026-06-30; SDK needs a key; no Uzbek | **Rejected** |
| sherpa-onnx keyword spotting | Apache-2.0, open-vocabulary (no training needed), C/Rust API, macOS arm64 (v2.0.3, 2026-11-22) | **Candidate 1** |
| openWakeWord, custom "hamza" model | Code Apache-2.0; **pre-trained models CC BY-NC-SA 4.0** (not usable commercially); custom model trained on synthetic + real recordings — training-data licenses must be checked | **Candidate 2** |
| Apple built-in | No third-party "Hey Siri"-style API found | Not available |

Plan: provider-independent `WakeWordEngine` trait (`start(stream)`, `events()`, `sensitivity`,
`stop()`); bake-off on real Uzbek pronunciations (several speakers, noise, TV/music background)
measuring false accepts per hour and false rejects. "Hamza" is short → higher false-accept risk;
offer "Hey Hamza" as an option and keep push-to-talk always available. Custom phrases later.

## 5. Privacy rules
- Wake detection is local; nothing before the wake word is uploaded or persisted; in-memory ring
  buffer ~1.5–2 s.
- macOS shows its orange microphone indicator whenever capture is on — HAMZA never tries to hide
  it and offers "mute listening" in the menu bar.
- Audit log records listening on/off/pause events (not audio).

## 6. Lifecycle & resilience
- Sleep/wake: observe NSWorkspace `willSleep`/`didWake` → stop audio engine before sleep, restart
  after wake, re-check device and permission.
- Audio device change (headset plug/unplug) → restart capture on the new default device.
- App Nap: audio capture keeps the process active; verify energy impact with Activity Monitor.
- Worker crash → supervised restart with backoff; repeated crashes → `Error` state, user notified.
- Runaway protection: CPU/RAM watchdog for workers; heavy-model lock (PERFORMANCE_STRATEGY §2).

## 7. What cannot work (documented to the user)
Mac powered off · asleep (lid closed without external display, or system sleep) · background
service stopped · microphone permission revoked · mic hardware disconnected/disabled. Closing the
window ≠ stopping the service; "Stop HAMZA completely" is a separate, explicit action.

## 8. Acceptance (Phase 6) — on the packaged app, not dev mode
Window closed → saying "Hamza" opens a conversation; pause → indicator off and detector stopped;
stop completely → no HAMZA process remains; login item works after reboot; sleep/wake recovers;
idle CPU/RAM of the listening state measured and recorded; no audio leaves the device before the
wake word (verified with network monitoring).

## 9. Open items
SMAppService behaviour details (Apple page not read), Tauri 2.13 exit-prevention API shape,
LaunchAgent bundling via Tauri `bundle.macOS.files`, XPC from Rust, mic TCC attribution for the
helper, measured CPU/energy of each wake engine on the M1 Pro.
