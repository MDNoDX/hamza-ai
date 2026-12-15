# HAMZA research 07: OpenUltron review (2026-12-15)

Source material the owner shared:
- PDF "ULTRON - OpenUltron setup guide" (7 pages, Dec 2026). It is a setup guide, not a Claude skill. It gives a paste-into-Claude-Code install prompt, the NVIDIA free key, Gmail/Calendar setup and FAQ.
- Instagram reel (35 s, an animated presenter). It is a promo for the same project and ends with "comment Ultron and I'll send you the guide".
- Code: github.com/codeWithNitish01/OpenUltron.
  - Apache-2.0. Created 2026-11-28. 459 stars, 86 forks. 48 commits upstream; the shallow clone shows one squashed commit.
  - Built on Stanford Hazy Research's OpenJarvis framework (Apache-2.0, ~22k stars).
  - It was read only. Nothing from it was installed or run.

## Verdict

Do **not** rebase HAMZA on OpenUltron. Keep HAMZA's architecture, and port a handful of small ideas (listed below).

Why:
- **Thin layer.** OpenUltron is ~7k lines of Ultron-specific Python plus a 1.6k-line React HUD, sitting on a 180k-line inherited framework. It is a demo layer, not an engine.
- **No Mac support.** PC control is Windows-only (`winreg`, `ctypes.windll`, UI Automation, PowerShell, SAPI). On macOS you only get a browser HUD. HAMZA is Mac-native.
- **Marketing claims do not match the code:**
  - "Offline wake word with openWakeWord": `openwakeword` is declared in `pyproject.toml` but never imported. The wake word is an energy gate, then Whisper `tiny.en` on each loud burst, then a regex of mishearings.
  - "Your voice stays on your PC": the HUD's default `ears: 'browser'` uses the browser's Web Speech API, which is cloud speech-to-text. Local Whisper is only the fallback.
  - "Free fast brain with failover": the failover lives in an external Node gateway (OmniRoute) that the user configures by hand. In-repo, any exception triggers a fallback to Ollama after a timeout of up to 60 s. There is no offline detector.
- **Weaker safety than HAMZA, in every area:**

  | Area | OpenUltron | HAMZA |
  |---|---|---|
  | Approval | A regex over the next utterance ("ok", "sure" = yes), not bound to an action id, untested | Policy engine + approval cards + grants |
  | Audit | SQLite table capped at 5000 rows, deletes old rows | Hash-chained append-only log |
  | Secrets | Plaintext `~/.openjarvis/cloud-keys.env` | Keychain |
  | Local API | No auth; Origin/Host checks only, so any local process can drive every tool and say "yes" | — |
  | Taint | Taint tracking exists but is unused | — |

- **Thin tests.** The tests specific to Ultron number ~20. The wake word, confirm gate, instant commands and redactor have no unit tests.
- **No Uzbek.** Its TTS is Edge's online voice, which is an unofficial endpoint.

## Worth porting (ordered by value / effort)

| # | Idea | Where in OpenUltron | HAMZA fit | Effort |
|---|---|---|---|---|
| P1 | **Instant local commands**: anchored full-sentence patterns (time, date, volume, media keys, open app) are answered without any model call. Fillers ("please", "hey") are stripped first. | `src/ultron/server/ultron_brain.py:716-852` | Uzbek + English patterns in the agent front door. Runs before routing; still goes through policy and audit. Big latency win for voice. | S |
| P2 | **Intent gating from the user's own words**: privacy tools (screen read, clipboard, remember) refuse unless the user's utterance asked for them. Opening a URL needs approval unless its host appears in the user's own words (anti-exfiltration). | `assistant_tools.py:177`, `pc_control.py:~283` | Extends our taint/origin model. User-origin text grants intent; External text never does. | S |
| P3 | **Echo suppression**: drop an ASR result that mostly overlaps the last spoken TTS text. Raise the energy threshold while speaking. | `ultron_desktop.py:346, 586` | Hands-free mode with speakers (no headphones), next to Silero VAD barge-in. | S |
| P4 | **Secret redactor before cloud**: key formats, OTP codes, Luhn-checked card numbers, labelled passwords, and live values of env vars named *KEY/TOKEN/PASSWORD/SECRET*. | `ultron_safety.py:20-85` | A Rust redactor applied to tool results and memory before any cloud provider call. Fits the privacy tiers. | S |
| P5 | **Code-built readback for side effects**: the confirmation text (recipient, body, file move) is built from the tool arguments, never from the model's words. | `ultron_brain.py:657-690, ~1060` | Our approval cards already show tool args. Check the voice path reads the same args aloud. | S |
| P6 | **Prefetch live data**: weather and web results are fetched in parallel with routing when the question obviously needs them. | `ultron_brain.py:904` | Later, when web/weather tools exist. | S |
| P7 | **Speaker verification**: owner-voice-only "yes" and wake. | `src/ultron/voice_id.py` (WeSpeaker ResNet34 ONNX) | Optional extra gate for risky voice approvals. The model is CC BY 4.0 (needs attribution; VoxCeleb data terms need checking). Their threshold 0.3 comes from one tester, and the check fails open on errors, so we must fail **closed**. | M |
| P8 | **"Answer stays local" for screen reads**: a local vision model answers screen questions directly to the user; the screenshot and its text never reach the cloud model. | `assistant_tools.py:401` | Adopt when HAMZA builds screen understanding. | M |
| P9 | **Follow-up window**: no wake word needed for N seconds after a reply. | `ultron_desktop.py`, `UltronPage.tsx` | Part of the Phase 6 wake-word work. | S |

### Not ported

- The wake-word approach: energy gate + Whisper on every burst burns CPU and is not a keyword spotter. Keep research 05's plan: sherpa-onnx KWS, or openWakeWord with a self-trained "hamza" model (never the CC BY-NC-SA pretrained ones).
- OmniRoute (an external Node gateway with its own key store). HAMZA's router already does fallback with Keychain secrets.
- Gmail via app password over IMAP/SMTP. Phase 12 uses OAuth with minimal scopes.
- Persona post-processing that rewrites "Nemotron/NVIDIA" to "Ultron".
- The bug-bounty tools. Their scope list is set by the model itself.
- The WebGL "neural orb". HAMZA has its own orb design (`VOICE_AND_ORB_DESIGN.md`).

## License notes

- Repo: Apache-2.0. Reimplementing ideas is fine. If code is copied, keep the NOTICE attribution.
- WeSpeaker model: CC BY 4.0, so attribution is needed.
- edge-tts: LGPL, and it calls an online service with unclear terms. Not used.
- openWakeWord pretrained models: CC BY-NC-SA 4.0 (also noted in research 05). Never ship them.
