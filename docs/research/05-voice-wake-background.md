# HAMZA research 05: wake word, voice pipeline, always-on macOS background

Date of research: 2026-12-07. Machine: macOS 27.2.1 (build 26B131), Apple Silicon.
Evidence tags: [V] opened/ran today, [S] search snippet only, [K] memory / unverified.
Rule applied: "free" never means "commercially usable"; every license is listed separately for code, model and data.

## 0. Executive summary

1. Porcupine is effectively not an option: Picovoice's own FAQ says it has "no dedicated free or paid plans for personal or non-commercial use" (enterprise only, one-time Free Trial) [V], and a Picovoice reply quoted on the Home Assistant forum says Free Tier AccessKeys stop working after 2026-06-30, "There is no non-commercial tier planned", and "The SDK does not run without a valid key" [V forum page, second-hand quote]. Also no Uzbek, and no custom language outside 9 listed ones.
2. Primary wake-word candidates: (a) sherpa-onnx KWS (Apache-2.0 code, open-vocabulary, Rust/C API, macOS arm64, very active) and (b) openWakeWord with a self-trained "hamza" model (Apache-2.0 code; BUT shipped pre-trained models are CC BY-NC-SA 4.0 so never ship them; training data licenses need an audit). Run a small bake-off with real Uzbek-accented recordings; no published false-accept data exists for "Hamza" on either.
3. Apple has no third-party "Hey Siri" API. Nothing in the Speech/SoundAnalysis frameworks gives a custom always-on wake word [K]. Do not rely on Apple for wake word.
4. Uzbek ASR: Apple SpeechTranscriber / DictationTranscriber / SFSpeechRecognizer do NOT list Uzbek on macOS 27.2.1 (ran `supportedLocales` locally) [V]. Local Uzbek ASR means open models (NVIDIA FastConformer uz, CC-BY-4.0, non-streaming, WER ~16.5 on Common Voice 17 [V]) or cloud (Azure uz-UZ, Gemini Live `uz`, ElevenLabs Scribe). No sherpa-onnx streaming Uzbek model found [S].
5. Uzbek TTS: Apple has no Uzbek voice installed/listed [V local]; Google Cloud TTS voices page has zero "Uzbek" matches [V]; Azure has uz-UZ Madina and Sardor (Latin script) [V]; ElevenLabs advertises Uzbek [S]; open model Navoiy TTS (Apache-2.0, CosyVoice2-0.5B finetune, 1.88 GB checkpoint) [V] is heavy and streaming is unverified.
6. Architecture: start with ONE Tauri process (tray + Accessory policy + prevent_exit + autostart) that owns the mic, and add the Swift LaunchAgent helper only when needed (AEC via VoiceProcessingIO, survival across main-app crash). Mic TCC attribution for an embedded LaunchAgent is not documented; must be tested on a Developer-ID-signed build. Ad-hoc signing will reset TCC on rebuilds [K].

## 1. Wake-word engines for "Hamza"

| Item | Picovoice Porcupine | openWakeWord | sherpa-onnx KWS | Apple built-in |
|---|---|---|---|---|
| Code license | Apache-2.0 repo [V] (GitHub API, v4.0 released 2025-12-11) but engine/models need AccessKey | Apache-2.0 [V] | Apache-2.0 [V] | n/a |
| Model license | Proprietary, via Console, bound by Picovoice Terms (revocable, non-transferable license) [S] | Pre-trained: CC BY-NC-SA 4.0 (non-commercial, share-alike) [V]. Custom models you train: your own, but depend on data licenses (see below) | Per-model; KWS zipformer models (zh-en 2025-12-20, wenetspeech, gigaspeech) listed [V]; their individual licenses NOT verified | n/a |
| AccessKey / online | Required for every SDK [V]. "The SDK does not run without a valid key" (Picovoice quote via forum) [V]. Whether it needs periodic internet validation: NOT confirmed (FAQ pages silent) | None | None | n/a |
| Free tier | Ended: Free Tier keys disabled 2026-06-30; no non-commercial tier planned (forum quote of Picovoice) [V second-hand]. Picovoice FAQ: B2B, no personal plans, enterprise Free Trial only [V]. Pricing page was not machine-readable today; conflicting older text exists ("Forever-Free Plan") [S] | Free | Free | n/a |
| Custom wake word | Console training, .ppn files; languages: EN, FR, DE, IT, JA, KO, ZH, PT, ES only [V FAQ]; Uzbek not listed | Yes: Colab notebook or automated pipeline; synthetic TTS positives + ~30,000 h negatives for shipped models [V]. Only English officially (TTS data is English) [V] | Yes, no retraining: keyword converted to tokens (BPE etc.) with `text2token`, per-keyword boost score and threshold [V]. Pronunciation depends on the model's token set (English BPE / Chinese pinyin) | No API |
| Apple Silicon | macOS arm64 listed [V] | ONNX runtime works on macOS in general; README only documents Linux/Windows installs and Speex only on Linux [V]. macOS arm64 run: NOT tested by me | macOS arm64 supported [V] | n/a |
| Rust / C | C and others; Rust crate not verified | Python only officially; C++ port by rhasspy exists [V]; Rust means ort + custom mel/embedding glue | C API, Rust API with examples [V] | n/a |
| Resource data | Porcupine: ~1 MB RAM, <4% of one Raspberry Pi 3 core [V FAQ] | "15-20 models on one Raspberry Pi 3 core" [V]; no Apple Silicon numbers | No published KWS CPU numbers found; model name says 3M parameters [V] | n/a |
| Accuracy data | Vendor benchmarks only | Target <0.5 false accepts/h, <5% false reject on its Dinner Party Corpus (5.5 h) [V]; README itself warns small sample sizes and benchmark issues [V] | None published for custom words | n/a |
| Maintenance | Repo pushed 2026-12-06 [V] | Last push 2025-12-30; last release v0.6.0 2024-02-11 [V]. Slow but not archived | v2.0.3 released 2026-11-22; pushed 2026-12-05 [V] | n/a |

Training a custom "Hamza" model with openWakeWord:
- Feasible in principle: models are a small classifier on a frozen Google speech-embedding backbone (Apache-2.0), trained on synthetic positives [V]. "Hamza" is a short 2-syllable word (about 5 phonemes), which is on the weak side: short phrases raise false accepts; README suggests VAD gating and custom verifier models to cut them [V]. Consider a longer phrase ("Hey Hamza") if product allows. This is a recommendation, not verified data.
- Uzbek pronunciation: pipeline is English-TTS based [V]. "Hamza" is an Arabic-origin name, and English TTS renders it close to Uzbek /hamza/ [K]. For robustness, generate positives with several accent/voice variants (English, Turkish, Russian Piper voices plus real recordings of Uzbek speakers). No Uzbek TTS in that pipeline [K]. Collecting 50-100 real Uzbek-speaker recordings for threshold tuning is the cheapest reliable measure.
- License risk: shipped models are CC BY-NC-SA because of "datasets with unknown or restrictive licensing" in the training mix [V]. For a self-trained model, audit every negative/noise/RIR dataset used by the training notebook before commercial release; I did not audit it.
- sherpa-onnx KWS risk: tokens are English BPE (gigaspeech) or zh-en; no Uzbek-trained KWS. "Hamza" must be spelled in tokens approximating the sound; accuracy unknown until tested [K].

Apple/third-party wake word: I found no public API for a system-level always-on phrase for third-party apps; "Hey Siri" is private [K, unverified today]. Closest alternative is continuously running on-device SpeechAnalyzer and string-matching, which costs more CPU/battery and lacks Uzbek [V locale list].

## 2. VAD, ASR, TTS pipeline

### 2.1 VAD
- Silero VAD: MIT [V], latest tag v6.3 (2026-11-23) [V], repo active. One 30+ ms chunk "takes less than 1 ms" on one CPU thread (vendor claim) [V]. ONNX available; Rust/C++/Go examples are community-level [V]. Trained on 6000+ languages per README [V] (so Uzbek is plausible; not tested).
- sherpa-onnx also bundles Silero VAD runtime support [K], so one runtime can cover KWS + VAD + ASR + TTS.

### 2.2 ASR

| Option | Uzbek | English | Streaming | License / terms | Notes |
|---|---|---|---|---|---|
| Apple SpeechTranscriber (macOS 26+) | NO (not in list on macOS 27.2.1) [V] | en-US/GB/AU/etc. [V] | Yes (volatile results) [K] | System framework | `supportedLocales` printed locally; mul-IN and several Indic locales exist but no `uz` |
| Apple DictationTranscriber / SFSpeechRecognizer | NO [V]; Russian (ru-RU), Turkish (tr-TR) present [V] | Yes | Yes | System | Russian/Turkish are not substitutes for Uzbek |
| sherpa-onnx streaming zipformer | No Uzbek model found [S]; model list shows zh, en, ko, fr, ru, th etc. | Yes | Yes | Code Apache-2.0 [V]; per-model licenses vary | Could host custom exported models |
| NVIDIA stt_uz_fastconformer_hybrid_large_pc | Yes, ~1,000 h (CV17 ~90 h, UzbekVoice ~900 h, FLEURS ~10 h) [V] | No | NO ("non-streaming") [V] | CC-BY-4.0 [V] (attribution; check UzbekVoice data terms separately) | 115M params; WER 16.46 CV17 / 17.52 FLEURS with punctuation, 7.18 / 10.73 without [V]. Use with Silero VAD endpointing (utterance-level, not word-level streaming) |
| Community Uzbek fine-tunes (piyola-v2, BuzzASR whisper-large-v3, gigaam) | Yes | n/a | no | not checked per model | Self-reported WER only: BuzzASR 11.84 CV25, 25.64 FLEURS; gigaam 12.2 on 311-clip spontaneous set [S]. Treat as unverified |
| whisper.cpp (MIT, v1.9.6 2026-11-23 [V]) | Base Whisper Uzbek is poor: ElevenLabs vendor page claims Whisper large-v3 FLEURS WER 96.7 for Uzbek [S, vendor, likely biased]; fine-tunes needed | Good | Only a "naive" rolling-window example [V] | MIT | Not true streaming; fine for English fallback |
| Azure Speech | uz-UZ STT supported [V] | Yes | Yes | Cloud, paid | Sends audio to cloud |
| Gemini Live API | `uz` in supported-language table [V] | Yes | Yes (realtime) | Cloud, paid | Audio leaves device; quality for Uzbek not measured by me |
| OpenAI Realtime | Uzbek NOT confirmed; no official language list found [S] | Yes | Yes | Cloud | Test directly before relying on it |
| ElevenLabs Scribe | Uzbek listed (99 languages) [S]; vendor WER claims inconsistent (15.9 vs 3.1 FLEURS) [S] | Yes | Scribe realtime variant not verified | Cloud | Marketing numbers |

Local-first conclusion for ASR: English can be fully local (Apple SpeechAnalyzer en-US, or sherpa-onnx zipformer). Uzbek local = FastConformer uz non-streaming after VAD end-of-speech (adds latency of utterance length + decode time; decode speed on M1 Pro not measured by me). Uzbek streaming is only available via cloud (Azure/Gemini).

### 2.3 TTS

| Option | Uzbek | English | Streaming | License / notes |
|---|---|---|---|---|
| Apple AVSpeechSynthesizer | No `uz` voice among installed voices on this Mac [V]; full list of languages printed locally has no uz (has ru-RU, tr-TR, kk? no). Downloadable-but-not-installed voices not enumerated; Settings > Spoken Content could differ [uncertain] | Yes | Buffer callback API exists [K] | System |
| Azure Neural TTS | uz-UZ-MadinaNeural (F), uz-UZ-SardorNeural (M), Latin script [V] | Yes | Yes | Cloud, paid |
| Google Cloud TTS | Not on the voices page (0 matches for "Uzbek"/"uz") [V, page 840 KB, Turkish present] | Yes (Chirp 3 HD streaming) [V] | Chirp 3 HD only [V] | Cloud |
| ElevenLabs | Uzbek TTS page, Eleven v4 "90+ languages" [S]; Flash/v3 coverage unverified | Yes | Yes (WebSocket) [K] | Cloud, paid |
| Navoiy TTS (aisha-org) | Yes | Not stated | Not stated | Apache-2.0; CosyVoice2-0.5B finetune; 1.88 GB checkpoint; needs upstream CosyVoice runtime; no RTF/MOS published [V]. Training data license not stated |
| Chatterbox-MTL Uzbek (Tohirju) | Yes | multilingual | not stated | MIT code/weights; voice-cloning needs reference wav; FLEURS-uz WER 19.1 reported [S]; read dataset terms |
| CosyVoice3 Central-Asian (Tohirju) | Yes | n/a | not stated | Apache-2.0, gated [S] |
| F5-TTS Uzbek (mrmuminov) | Yes | n/a | no | UzbekVoice corpus license unclear, research-only risk [S] |

Conclusion: no polished local streaming Uzbek TTS verified. Practical v1: cloud Azure (Madina/Sardor) for Uzbek with a clear "cloud" privacy toggle, Apple voices for English, and evaluate Navoiy locally (Apache-2.0) as a later offline option on 16 GB (memory and latency unmeasured).

Script note: Azure voices are Latin script; the Uzbek ASR models above may output Latin or Cyrillic, check per model [K]. Define one internal script (Latin) and transliterate.

### 2.4 Barge-in / echo cancellation on macOS
- AVAudioEngine voice processing (`inputNode.setVoiceProcessingEnabled(true)`) gives system AEC/AGC/noise suppression via the VoiceProcessingIO unit [K]. Reported caveats from Apple forum/WWDC19: it cannot be toggled while engine runs (stop first); needs a short convergence period (suppression above ~20 dB only after a moment), so very early barge-in is weaker; gain/ducking side effects on other audio; failures with mismatched input/output devices (aggregate device channel count error); only one process effectively can use voice processing well [S].
- Because AEC needs the playback reference signal, TTS playback and mic capture should live in the SAME process (the helper). If TTS plays in a different process, the VPIO unit still sees system output on built-in devices but behavior with other output devices is fragile [S/K].
- Fallback: software AEC (WebRTC AEC3, speexdsp) with an explicit reference stream. Not evaluated.
- Barge-in design: while HAMZA speaks, run VAD on the AEC-cleaned stream; on speech > ~200 ms, stop TTS and duck. Thresholds untested.

## 3. macOS always-on background architecture

### 3.1 SMAppService choices (docs fetch via Apple page returned only the title; content below from framework knowledge [K], to be confirmed on a real build)
| Type | Plist location | Runs as | Fit for mic-listening helper |
|---|---|---|---|
| `SMAppService.mainApp` | none | main app in the user session at login | Simplest. Tauri app = the always-on process |
| `loginItem(identifier:)` | helper .app in `Contents/Library/LoginItems` | user session, separate bundle | Good for a helper with its OWN bundle identity and Info.plist (own mic usage string) |
| `agent(plistName:)` | `Contents/Library/LaunchAgents/*.plist` (BundleProgram relative to app bundle) | per-user launchd agent | Good for a headless Swift binary; supports KeepAlive/XPC Mach services; user sees it under System Settings > General > Login Items & Extensions; `requiresApproval` status possible |
| `daemon(plistName:)` | `Contents/Library/LaunchDaemons` | root, system-wide | WRONG: microphone/TCC are per-user, no GUI session audio. Apple DTS says a daemon cannot reliably inherit its app's TCC [V forum thread 853725] |

Recommendation: per-user LaunchAgent (or LoginItem helper app) for the helper; never a daemon.

Tauri side: `bundle.macOS.files` maps destination paths under `<App>.app/Contents`, so `Library/LaunchAgents/<label>.plist` should land correctly, but docs show no LaunchAgents example [V, unverified in practice]. Test it. The Tauri autostart plugin (requires Rust 1.94+; `MacosLauncher::LaunchAgent`) installs a user LaunchAgent in ~/Library/LaunchAgents via its own mechanism, not SMAppService [V partially]; for a Developer-ID app prefer your own `SMAppService.mainApp.register()` from Swift/objc for a native Login Items entry [K].

### 3.2 XPC
- Helper registers a Mach service in the agent plist (`MachServices`), main app connects with `NSXPCConnection(machServiceName:)`, validates peer with code-signing requirement (`setCodeSigningRequirement`, macOS 13+) [K]. Rust side: no first-party NSXPC binding; options are (1) Swift part of the Tauri app using a plugin, (2) Unix domain socket in an app-group/Application Support directory with peer-credential check, or (3) `objc2` crate bindings. Option 2 is simplest for a Rust core and portable; use XPC only if you need launchd on-demand launching.
- Not verified: XPC from Tauri's Rust process.

### 3.3 Menu bar
- Tauri: `tray-icon` cargo feature on `tauri`; TrayIconBuilder, menu events, click events; Linux emits no tray click events [V docs]. Page has no macOS template-icon guidance [V]; set `icon_as_template(true)` [K].
- SwiftUI MenuBarExtra: native, belongs to the Swift helper if the helper becomes a LoginItem app. Having BOTH a Tauri tray and a Swift menu-bar item would show two icons; pick one owner (Tauri tray recommended for v1).

### 3.4 Keeping Tauri alive with no window
- `RunEvent::ExitRequested { api, code, .. }`: call `api.prevent_exit()` when `code` is `None` (window close / implicit exit); a deliberate quit passes `Some(code)` and `restart()` ignores prevent [S docs.rs source]. Payload fields changed between 2.x versions: check on the pinned Tauri 2.13 [uncertain].
- `app.set_activation_policy(ActivationPolicy::Accessory)` (macOS-only) hides Dock icon and app switcher entry [S]. Trade-off: with Accessory the app can't show a regular menu bar / Cmd-Tab entry; switch to `Regular` while the main window is shown, back to `Accessory` on hide [K].
- Hide the window on CloseRequested (`prevent_close` + `hide`) instead of destroying it, so webview state is retained [K].
- Tauri versions: tauri repo active (pushed 2026-12-06), plugins-workspace active (2026-12-07), both Apache-2.0 [V] (GitHub API). Autostart/positioner plugin need capability permissions in `capabilities` (default set allow-enable/disable/is-enabled) [V].

### 3.5 Microphone TCC identity
- TCC tracks "responsible code" for a request; for a launchd-started agent inside an app, attribution is tied to the agent's own signing identity, not automatically to the enclosing app [S: Apple DTS posts on responsible process; forum 853725 says daemon cannot reliably inherit app grants; undocumented workaround of putting the helper in `Contents/MacOS` exists for Accessibility only] [V/S]. There is no authoritative Apple doc on mic attribution for embedded LaunchAgents; I found none.
- Practical rules [K, need test]: (1) the capturing binary's own embedded Info.plist needs `NSMicrophoneUsageDescription` (use `__TEXT,__info_plist` linker section for a bare executable); (2) the prompt should be triggered by the capturing process, in a user session context (LoginItem helper app has the best prompt UX); (3) mic entitlement `com.apple.security.device.audio-input` required if Hardened Runtime is on (Tauri entitlements file via `bundle.macOS.entitlements` [V]); (4) sign helper and app with the same Developer ID Team ID.
- Ad-hoc signing: identity is the code hash (cdhash), so each rebuild is a "new app" and the mic grant is lost/prompted again; moving/rebuilding invalidates it [K]. For development use a stable self-signed or Apple Development certificate. Developer-ID + notarization needed for distribution [K]. Tauri docs: Info.plist merge file `src-tauri/Info.plist` with NSMicrophoneUsageDescription [V]; ad-hoc signing not covered on that page [V].

### 3.6 Sleep/wake, App Nap, energy
- Observe `NSWorkspace.shared.notificationCenter`: `willSleepNotification`, `didWakeNotification`, plus `screensDidSleep/Wake` and session active/resign for fast-user-switch [K]. On willSleep: stop the audio engine and cancel XPC streams; on didWake: restart the engine after a short delay (device may not be ready) and re-check the default input device [K].
- Audio `AVAudioEngine` config change notification (device switches e.g. AirPods connect) must restart the graph [K].
- App Nap: apps with audio actively playing/recording are generally exempt, but an idle background helper holding an input stream may still be throttled in timers; use `ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .idleSystemSleepDisabled? NO])`. Use `.userInitiatedAllowingIdleSystemSleep` or `.background` with a reason string, not `idleSystemSleepDisabled` unless the user wants the Mac kept awake [K]. LaunchAgent plist `ProcessType = Interactive` helps avoid throttling [K]. Not tested.
- Energy: always-on KWS runs at ~100% of a small slice of one core; keep the pipeline gated (VAD first -> KWS only on speech) to save power [K]. No Apple Silicon numbers measured for any engine. Measure with Activity Monitor "Energy Impact" and `powermetrics`.

## 4. Hardware / OS limits
- Sleep (display or system), lid closed (without external display and power), shutdown: no audio capture, no wake word [K]. The Mac does not listen while asleep; "Hey Siri" on Mac works only when awake (Apple's own feature). Power Nap/dark wake does not give mic access to third-party apps [K].
- Lid closed with external display + power (clamshell) works but built-in mics are unavailable; need external mic [K].
- Apple Silicon firmware-gated: the hardware mic privacy disconnect on lid closure exists on Apple notebooks with T2/Apple silicon (mics are physically disabled when lid closed) [K].
- `caffeinate`/IOPMAssertion can prevent idle sleep but not lid-close sleep on battery [K].
- Orange mic indicator: macOS shows an orange dot in the menu bar while any app is capturing audio, and Control Center shows which app [S Apple/macrumors]. An always-on wake-word helper will therefore keep the orange dot lit continuously whenever the stream is open; this cannot be hidden (OS privacy feature). Users reported helper processes leaving the dot on [S]. Design: show a clear in-app tray state, document that the dot means local wake detection, offer a "mute listening" toggle that fully closes the audio engine. The indicator name shown is the app owning the capturing process (for an embedded helper this may be the helper's name) [K, untested].
- Other: Bluetooth headsets (AirPods) switch to low-quality HFP profile when mic is open, and VPIO + mismatched devices fails [S/K].

## 5. Recommendation

### 5.1 Stack
- Audio capture + AEC: Swift helper (AVAudioEngine VoiceProcessingIO) in phase 2; phase 1 Rust `cpal` capture inside Tauri core (no AEC; use headphones or push-to-talk during TTS).
- Wake word: bake-off between sherpa-onnx KWS and self-trained openWakeWord "hamza"; ship whichever meets target (e.g. <1 false accept/hour on your own 24 h home recording, >90% accept on Uzbek-accented recordings). Fallback and safety: hotkey / push-to-talk always available.
- VAD: Silero VAD (MIT), gates everything.
- ASR: English local (Apple SpeechAnalyzer en-US or sherpa-onnx), Uzbek local = FastConformer uz (CC-BY-4.0, non-streaming, utterance-level) with optional cloud streaming (Azure/Gemini) behind explicit consent.
- TTS: Uzbek via Azure (Madina/Sardor) with cloud-consent toggle; English via Apple voices; evaluate Navoiy local.
- Do NOT use: Porcupine, shipped openWakeWord pre-trained models in a commercial build, Google Cloud TTS for Uzbek, Apple Speech for Uzbek.

### 5.2 Process diagram (target, phase 2)

```
 login ──> launchd (user domain)
             │ SMAppService.agent / loginItem
             v
  ┌───────────────────────────────┐   XPC / Unix socket   ┌──────────────────────────────┐
  │ HAMZA Helper (Swift, signed   │<─────────────────────>│ HAMZA.app (Tauri 2)          │
  │ same Team ID, own mic TCC)    │  events: wake, partial │  Rust core: orchestration,   │
  │  - AVAudioEngine + VPIO (AEC) │  ASR, tts-state, mute  │  LLM, memory, tools          │
  │  - Silero VAD -> KWS          │                        │  React UI (hidden window)    │
  │  - sleep/wake observer        │  audio chunks (post-   │  tray icon, Accessory policy,│
  │  - TTS playback (same graph)  │  wake only)            │  prevent_exit                │
  └───────────────┬───────────────┘                        └───────────────┬──────────────┘
                  │ spawn / pipe                                           │ spawn
                  v                                                        v
        ┌──────────────────┐                                  ┌───────────────────────┐
        │ ASR worker       │ (sherpa-onnx / FastConformer uz) │ TTS worker / cloud    │
        │ separate process │ restartable, memory-capped       │ client (Azure etc.)   │
        └──────────────────┘                                  └───────────────────────┘
```
Rules: only the helper opens the mic and the speaker (needed for AEC); raw audio leaves the helper only after the wake word fired; heavy models run in restartable worker processes so a crash or OOM does not kill the listener; main app can be closed without stopping the helper.

Phase 1 (simplest): merge helper + Tauri core into one process (cpal capture, Rust sherpa-onnx), tray + Accessory + autostart. Split when AEC or crash isolation requires it.

## 6. Uzbek-specific findings
- Apple: no Uzbek in SpeechTranscriber, DictationTranscriber, SFSpeechRecognizer, or AVSpeech voices on macOS 27.2.1 [V]. Ask Apple via Feedback only; do not plan on it.
- Only Uzbek-capable local ASR found: FastConformer-Hybrid-Large uz (non-streaming, CC-BY-4.0, ~16.5% WER with punctuation) [V]; sherpa-onnx has no Uzbek model in its release notes/lists checked [S, V partial].
- Wake word "Hamza": no engine trains on Uzbek speech; the word is short; test with Uzbek, Russian-accented and English speakers.
- Cloud: Azure (STT+TTS), Gemini Live (`uz`) [V]; ElevenLabs [S]; OpenAI Realtime Uzbek unconfirmed [S]; Google Cloud TTS has no Uzbek [V].
- Scripts: Uzbek Latin vs Cyrillic; Azure TTS voices are Latin [V]. ASR output script must be checked per model.
- Data licensing: UzbekVoice (largest corpus, used by NVIDIA model) license not verified; Common Voice is CC0 [K].

## 7. Risks / unknowns
- Picovoice Free Tier shutdown is second-hand (forum post quoting email/reply); picovoice.ai/pricing could not be parsed today. Contact Picovoice only if Porcupine is still wanted.
- openWakeWord macOS arm64 and ONNX performance not tested; project slow-moving (last release 2024-02). Training-data licenses of the custom pipeline not audited.
- sherpa-onnx KWS model licenses unchecked; open-vocabulary quality for "Hamza" untested.
- No published false-accept/false-reject numbers for "Hamza" on any engine.
- SMAppService doc page returned only a title; table in 3.1 is from memory.
- TCC attribution for an embedded LaunchAgent mic capture: undocumented; must test with Developer ID and also with ad-hoc.
- XPC from Rust/Tauri not verified; Tauri `bundle.macOS.files` LaunchAgents path not verified.
- Tauri 2.13 `ExitRequested` payload shape not checked against 2.13 source.
- App Nap, sleep/wake, VPIO behavior statements are from memory/forums, not measured.
- Apple Silicon CPU/RAM/energy for KWS, VAD, FastConformer and Navoiy TTS not measured.
- Whisper/Deepgram/Gemini WER numbers for Uzbek come from competitor vendor pages (ElevenLabs), not independent.
- OpenAI Realtime and Azure Voice Live Uzbek support unconfirmed.
- Navoiy TTS and CosyVoice runtime on macOS (MPS vs CPU) unknown; 1.88 GB checkpoint on 16 GB shared with LLM may not fit.

## 8. Sources
- Porcupine repo: https://github.com/Picovoice/porcupine [V]
- Picovoice general FAQ: https://picovoice.ai/docs/faq/general/ [V]
- Picovoice Porcupine FAQ: https://picovoice.ai/docs/faq/porcupine/ [V]
- Picovoice Terms of Use: https://picovoice.ai/docs/terms-of-use/ [S]
- Free tier shutdown thread: https://community.home-assistant.io/t/fyi-picovoice-confirmed-free-tier-accesskeys-will-stop-working-after-june-30-2026/1012744 [V]
- Related thread: https://community.home-assistant.io/t/porcupine-free-tier-shutdown-alternatives-for-home-assistant-voice-users/1012382 [S]
- openWakeWord: https://github.com/dscripka/openWakeWord (README + GitHub API) [V]
- sherpa-onnx: https://github.com/k2-fsa/sherpa-onnx ; releases https://github.com/k2-fsa/sherpa-onnx/releases ; KWS docs https://k2-fsa.github.io/sherpa/onnx/kws/index.html [V]
- Silero VAD: https://github.com/snakers4/silero-vad [V]
- whisper.cpp stream example: https://github.com/ggml-org/whisper.cpp/tree/master/examples/stream [V]
- NVIDIA Uzbek ASR: https://huggingface.co/nvidia/stt_uz_fastconformer_hybrid_large_pc [V]
- Uzbek ASR community models: https://huggingface.co/BuzzASR/uzbek , https://huggingface.co/idrock/piyola-v2 , https://huggingface.co/rustam1221/uzbek-asr-gigaam [S]
- Navoiy TTS: https://huggingface.co/aisha-org/navoiy-tts [V]; other Uzbek TTS: https://huggingface.co/Tohirju/chatterbox-mtl-uzbek , https://huggingface.co/mrmuminov/f5-tts-uzbek [S]
- Azure language support (uz-UZ STT/TTS): https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-support?tabs=tts [V via curl]
- Google Cloud TTS voices: https://docs.cloud.google.com/text-to-speech/docs/voices [V, no Uzbek]
- Gemini Live capabilities: https://ai.google.dev/gemini-api/docs/live-api/capabilities [V, `uz` listed]
- ElevenLabs Uzbek pages: https://elevenlabs.io/text-to-speech/uzbek , https://elevenlabs.io/speech-to-text/uzbek [S]
- OpenAI realtime guide: https://developers.openai.com/api/docs/guides/realtime [V, no language list]
- Apple Speech locales: run locally on macOS 27.2.1 with `SpeechTranscriber.supportedLocales`, `DictationTranscriber.supportedLocales`, `SFSpeechRecognizer.supportedLocales()`, `AVSpeechSynthesisVoice.speechVoices()` [V]
- Apple forum on daemon TCC inheritance: https://developer.apple.com/forums/thread/853725 [V]
- Responsible process: https://developer.apple.com/forums/thread/731504 , https://www.qt.io/blog/the-curious-case-of-the-responsible-process [S]
- VPIO / AEC forum threads: https://developer.apple.com/forums/thread/128518 , https://developer.apple.com/forums/thread/810129 , https://developer.apple.com/forums/thread/733733 [S]
- Mic indicator: https://macrumors.com/how-to/menu-bar-dot-explanation , https://support.apple.com/en-asia/guide/facetime/aside/glos269670b4/mac [S]
- SMAppService: https://developer.apple.com/documentation/servicemanagement/smappservice [page content not retrieved; K]
- Tauri tray: https://v2.tauri.app/learn/system-tray/ [V]; autostart: https://v2.tauri.app/plugin/autostart/ [V]; macOS bundle: https://v2.tauri.app/distribute/macos-application-bundle/ [V]
- Tauri exit/activation policy: https://docs.rs/tauri/latest/src/tauri/app.rs.html , https://github.com/tauri-apps/tauri/discussions/2684 [S]
