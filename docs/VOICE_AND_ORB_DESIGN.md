# Voice & Holographic Orb Design

Status: DESIGN for Phase 5 (voice pipeline + orb). No code yet. Evidence:
`research/05-voice-wake-background.md`, `research/06-orb-and-multidevice.md` (Part 1).
Requirements: `EXPANDED_PRODUCT_REQUIREMENTS.md` §2, §3, §10, §11. Reference image:
`design/reference/hamza-orb-reference.webp`.

---

## Part A — Live voice pipeline

### A1. Stages (each separately replaceable and measured)

```
mic capture ─▶ wake word ─▶ VAD/endpoint ─▶ ASR ─▶ language ID ─▶ intent/agent (Phase 4 core)
   (native)    (local only)  (Silero)       (uz/en)                 │
                                                                     ▼
playback ◀── TTS (streaming, uz/en) ◀── response text stream ◀── tools/plan
   └─ AEC reference ─▶ barge-in detector (VAD on mic during playback) ─▶ cancel TTS + stream
```

| Stage | v1 choice | Notes / evidence |
|---|---|---|
| Mic capture | Native: Rust (`cpal`/CoreAudio) in Phase 5; moves to Swift helper with VoiceProcessingIO (echo cancellation) in Phase 6 | One mic owner only. WKWebView `getUserMedia` avoided (wry #1195 double permission prompt, no Tauri mic-permission backend on macOS) |
| Wake word | See `BACKGROUND_AGENT_ARCHITECTURE.md` §4 (sherpa-onnx KWS vs custom openWakeWord model, bake-off) | Push-to-talk is always available as fallback |
| VAD / endpoint | **Silero VAD** (MIT, v6.3) | Endpoint silence threshold tuned per language |
| ASR — English | Local: whisper.cpp (Metal) chunked, or Apple SpeechAnalyzer/SpeechTranscriber (supports en) | whisper.cpp is not true streaming → chunk + partials |
| ASR — Uzbek | **No Apple support on macOS 27.2.1 (verified locally)**. Local option: NVIDIA FastConformer Uzbek (CC-BY-4.0, WER ~16.5 on CV17, non-streaming → chunked). Cloud options (opt-in, privacy tier P1): Azure Speech `uz-UZ`, Gemini Live `uz` | Bake-off on the owner's own Uzbek recordings (names, accents, technical terms, code-switching); report measured WER/CER honestly |
| Language ID | ASR-provided language tag + text heuristics; user-selected language wins | Mixed uz/en vocabulary kept verbatim for code/identifiers |
| TTS — English | Apple AVSpeechSynthesizer (local) | Optional Kokoro later (espeak-ng GPL question unresolved) |
| TTS — Uzbek | **No Apple or Google Cloud Uzbek voice (verified)**. Cloud: Azure neural voices Madina/Sardor (Latin script), opt-in. Local: Navoiy TTS (Apache-2.0, ~1.9 GB) as EXPERIMENTAL, latency unknown | Honest default: good Uzbek speech output needs a cloud voice in v1; the UI says so |
| Barge-in | Voice-processing AEC (Phase 6 helper) + VAD during playback → stop TTS, cancel generation, keep context | Before AEC exists (Phase 5), barge-in uses push-to-talk / button |

### A2. Latency instrumentation
Every stage emits timestamps into a per-turn trace: `wake_detected → speech_start → speech_end
(endpoint) → asr_final → first_token → first_tool_start/end → tts_first_audio → playback_start`.
Shown in a developer panel and stored for benchmarks (`docs/BENCHMARKS.md`). Targets in
`PERFORMANCE_STRATEGY.md`; no number is claimed until measured.

### A3. Conversation control
Voice commands map to agent controls: "Hamza, to'xta / stop" → cancel active task + TTS; "pauza"
→ pause; questions about the current task are answered from task state, not by re-running it.
Mid-task instructions are appended to the task's instruction log and handled by the planner.

### A4. Privacy
Before the wake word: audio stays in an in-memory ring buffer (~1.5–2 s), never written to disk,
never sent anywhere. After the wake word: audio goes to the selected ASR; if that is a cloud
provider, the UI shows which one. Raw audio is not persisted unless the user turns on recording.

---

## Part B — Holographic orb

### B1. Stack (pinned at implementation, versions as checked 2026-12-07)
React Three Fiber 9.8.x + three 0.187.x (MIT), drei 10.7.x, `postprocessing` 6.39.x (Zlib) — all
on **WebGL2**. WebGPU is enabled in Safari 26 but not confirmed for WKWebView on macOS 27, so it
is a later experiment, not the baseline. All shaders are our own GLSL; no film or third-party
assets are copied — the reference image guides look only.

### B2. Layers
| Layer | Technique |
|---|---|
| Core | Small sphere, emissive shader, radial falloff, pulse uniform |
| Inner shells (2–3) | Icosphere meshes, fresnel rim + transparency, independent slow rotation |
| Energy membranes | Displaced shells with 3D simplex/curl noise in the vertex shader, additive blending, flowing UV-space caustic pattern in fragment |
| Network filaments | Line segments between points on a noise-perturbed sphere; brightness travels along lines (time-offset uniform) |
| Particles | Instanced points, positions animated in the vertex shader (no FBO needed); density set by quality tier |
| Glow | "Fake" glow sprite/billboard by default; real Bloom pass only on the high tier (bloom is the most expensive part) |

Palette: deep navy background, cyan/teal highlights, white-hot core; violet accent only for
EXECUTING; amber accent (subtle) for ERROR.

### B3. States → uniforms (driven by real events from core)
| State | Trigger (real signal) | Visual |
|---|---|---|
| IDLE | no active voice turn/task | breathing scale ±1.5 %, slow flow, low particle speed |
| LISTENING | wake detected / PTT pressed; mic level stream | core brightness ↑, scale +4 %, membranes displaced by mic RMS + 3 bands |
| THINKING | request sent, waiting first token / planning | noise frequency ↑, extra filament streams, core pulse ~1.2 Hz, shells counter-rotate |
| SPEAKING | TTS playback; playback level stream | membranes and core follow TTS amplitude; surface wave travels from core |
| EXECUTING | tool/task running (task progress events) | energy cycle speed ∝ live progress; step labels rendered **outside** the orb in DOM |
| ERROR | typed error event | brief amber rim flash, then dimmed calm state; message shown in UI; never resembles success |
| SLEEP/PAUSED | mic paused / background off | dim, near-static; badge shows wake-word & mic state exactly |

Transitions: all uniforms eased (critically damped springs, 300–600 ms); no hard cuts.
Audio levels come from the native mic/TTS pipeline via a Tauri Channel (RMS + 3 bands at ~30 Hz).

### B4. Performance & accessibility
- Hybrid frameloop: IDLE/SLEEP render on demand or at ≤ 20 fps; active states at display rate;
  window hidden/minimized → stop rendering entirely.
- `PerformanceMonitor` adapts quality tier; DPR capped at 1.5; particle count by tier (low/med/high).
- Reduced motion (system or in-app) → static CSS/SVG orb with state colour + label.
- WebGL unavailable → same static fallback.
- Acceptance (Phase 5): fps, CPU %, GPU % and energy impact **measured** on the M1 Pro for idle and
  each active state; idle cost must be near zero; numbers recorded in `docs/BENCHMARKS.md`.

### B5. Open items
WebGPU in WKWebView on macOS 27 (test later); exact CPU/GPU budget (measure); Uzbek ASR/TTS
bake-off results; whether a cloud Uzbek voice is acceptable to the owner by default.
