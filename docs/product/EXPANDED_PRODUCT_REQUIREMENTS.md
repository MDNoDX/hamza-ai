# Expanded Product Requirements (Phase 4+ Expansion Directive)

Condensed master copy of the owner's "HAMZA — Ultimate Expansion Directive" (received 2026-12-07).
It **extends** `PRODUCT_SPEC.md`; it does not replace it. Where the two differ, this file wins for
roadmap order and the new areas below. Section numbers match the directive.

## §1 Phase transition
- Validate Phases 1–3 from the real repository before changing anything → `PHASE_01_03_BASELINE.md`.
  Statuses: VERIFIED_COMPLETE · IMPLEMENTED_BUT_UNVERIFIED · PARTIALLY_COMPLETE · BLOCKED ·
  NOT_IMPLEMENTED. Never trust an earlier "complete" without re-checking.
- Clean checkpoint commit, then a **separate Phase 4 development session** named `HAMZA-PHASE-04`
  (owner pre-authorized this). Earlier sessions stay intact. Context is carried by docs, not by
  copying conversation history. Create new sessions only at clear scope boundaries.
- New/updated docs: PHASE_01_03_BASELINE, PHASE_04_PLAN, PHASE_04_BUILD_LOG, PHASE_04_STATUS,
  PHASE_04_NEXT_STEPS, EXPANDED_PRODUCT_REQUIREMENTS, VOICE_AND_ORB_DESIGN,
  BACKGROUND_AGENT_ARCHITECTURE, MULTI_DEVICE_ARCHITECTURE, AI_PROVIDER_CATALOG,
  UPDATED_MASTER_ROADMAP.

## §2 Holographic AI orb (HAMZA's visual identity)
- Reference: `design/reference/hamza-orb-reference.webp` — luminous blue-cyan volumetric digital
  sphere. Reproduce its visual language as a **real-time 3D** experience, not a static image or a
  plain rotating wireframe.
- Geometry: bright central core, multiple transparent shells, irregular flowing energy membranes,
  network filaments, electrical connections, floating particles, energy pulses, translucent moving
  surfaces, subtle volumetric light, deep blue/cyan palette, controlled highlights, real depth.
  Layered geometry + custom shaders + procedural noise + GPU particles (Three.js / R3F / GLSL /
  post-processing evaluated on the real Mac).
- States, each driven by **real system state**: IDLE (slow breathing, never frozen) · LISTENING
  (after "Hamza": brighter core, slight expansion, reacts to mic input) · THINKING (more complex
  inner structure, multiple streams, core pulse) · SPEAKING (reacts to TTS amplitude) · EXECUTING
  (energy cycle tied to real task status, details shown around the orb) · ERROR (distinct, consistent,
  never implies success) · SLEEP/PAUSED (dormant; wake-word and mic state shown truthfully).
- Quality: smooth transitions, no DOM animation loops, GPU-aware, configurable particle density,
  adaptive quality, reduced motion, high-DPI, fallback without WebGL, 60 fps target **measured**,
  negligible CPU/GPU when idle.

## §3 Live intelligence engine
- Natural speech, interruption (barge-in), topic changes, follow-ups, actions, asking about the
  current task, extra instructions mid-execution, pause, cancel, resume previous conversation.
- Separate stages: mic capture → wake word → VAD → ASR → language ID → intent → planning → tools →
  response → TTS → playback. Use cheap local stages; don't send every utterance to an expensive model.
- Measure every latency stage (wake, endpoint, ASR, first token, tool, TTS, time-to-first-audio);
  stream; start audio before the full response where appropriate.
- Context: conversation + relevant long-term memory + short-term task state + preferences +
  project context + language awareness + ambiguity detection; structured retrieval, never the
  whole history.
- **Uzbek-first**: Uzbek default, English second, switch anytime; uz/en ASR, mixed technical
  vocabulary, uz/en TTS, translation, auto language detection. Evaluate real Uzbek data (names,
  accents, technical terms, code-switching); don't assume English models work for Uzbek.

## §4 Always-on background agent
- HAMZA keeps working with the main window closed. Separate: main UI · menu bar agent · wake-word
  engine · local AI communication service · task workers.
- Native, properly registered macOS service (SMAppService / Login Item / LaunchAgent / native
  helper / XPC / MenuBarExtra or Tauri tray) — no hidden shell processes. Helper: starts at login if
  enabled, survives window close, receives wake events, activates conversation, secure IPC with the
  app, shows status, restart + diagnostics, clean stop.
- Separate settings: launch at login · background agent · wake-word listening · mic allowed ·
  listen while window closed · temporary mic pause · full shutdown. Shown accurately; visible way to
  stop HAMZA completely.
- Wake phrase "Hamza": evaluate Porcupine, openWakeWord, sherpa-onnx KWS, others — license,
  commercial terms, access keys, local inference, Apple Silicon, RAM/CPU, false accepts, accuracy,
  Uzbek pronunciation. Provider-independent wake-word interface; custom phrase later.
- Privacy: wake detection local; nothing uploaded or persisted before the wake word; minimal
  temporary buffer; clear mic-active state; instant mic pause; never hide mic activity.
- Document limits: no listening when powered off, asleep with audio unavailable, service stopped,
  permission revoked, mic disconnected. Closing the window ≠ stopping the service.

## §5 Multi-device ecosystem (HAMZA Device Network)
- Targets over time: Macs, Windows PCs, Android, iPhone/iPad (authorized companion features).
  Website = account + device management; local agents do OS work; Vercel never has direct device
  filesystem access.
- Device registry fields: id, name, platform, OS version, agent version, public key, auth state,
  pairing status, last seen, online, capabilities, permission profile, current tasks.
- QR pairing with short-lived single-use tokens, mutual confirmation, backend identity, secure
  credential provisioning, capability registration. Rename, revoke, disconnect, sessions, online
  status, remote activity review.
- Remote control: agent opens an authenticated **outbound** connection (WebSocket / WebRTC / relay),
  device auth, E2E encryption, signing, short-lived authorization, replay protection, capability
  negotiation. Never an internet-exposed local control port. Vercel for auth/dashboard; a persistent
  relay elsewhere if needed.
- Remote commands (eventually): device status, system info, storage reports, open apps, approved
  tasks, progress, cancel, notifications, project info, start creative/coding workflows — always
  under the target device's policy, exact target shown, no dangerous op on an arbitrary device.
- Platform order: macOS full → Windows agent → Android companion → iOS companion (App Intents,
  Shortcuts, notifications; no arbitrary remote iPhone control or always-on mic).

## §6 Maximum AI provider ecosystem
- Research and support many providers (Anthropic, Gemini, OpenAI, OpenRouter, DeepSeek, Mistral,
  Groq, Cerebras, Together, Fireworks, Cohere, Hugging Face, Perplexity, xAI, others) and local
  runtimes (Ollama, LM Studio, llama.cpp, vLLM, others) → `AI_PROVIDER_CATALOG.md`. Extensible
  **provider registry**, no hard-coded list.
- Model capability registry: text, reasoning, coding, vision, image analysis, audio in/out,
  realtime, tool calling, structured output, image gen, video understanding, context, streaming,
  input/output pricing, rate limits, availability. Refresh from official APIs where possible;
  never invent pricing.
- Routing strategies per task class (simple chat, complex reasoning, large coding, research,
  vision, audio, video, image gen, translation, fast system tasks, local confidential); user
  override; strongest model is not the default for everything.
- Credentials: API keys, official OAuth where it exists, connection test, rotation, revocation,
  usage tracking, limits, monthly budget, request history, cost reports. API keys separate from
  OAuth and sessions. Never scrape passwords/cookies, never bypass subscription limits, never treat
  ChatGPT/Claude subscriptions as API access. Keychain (or secure cloud store for cloud features).
- Token/cost module: evaluate Graphify, CodeBurn, LiteLLM, prompt caching, compression, semantic
  retrieval, AST indexing, incremental analysis, dedupe, routing, observability — separate runtime
  vs development relevance. Report per request: provider, model, input/output/cached tokens, cost
  estimate, duration, retries, task id, fallback history. No savings claims without benchmarks.

## §7 Claude Code development optimization
- Concise CLAUDE.md; progressive skills; subagents; rules; hooks; vetted MCP; isolated worktrees;
  checkpoints; task dependencies.
- Phase 4 specialist roles: Principal Architect, Agent Intelligence Engineer, LLM Provider
  Engineer, Voice & Speech Engineer, macOS Background Service Engineer, 3D Graphics Engineer,
  Security Engineer, Test Engineer, Performance Engineer — separate responsibilities, worktrees for
  conflicting changes, no concurrent edits of shared critical files.
- Evaluate CodeBurn and Graphify for development observability (context waste, repeated reads).
- Phase boundaries: docs, git checkpoint, tests, status, next tasks, preserve the original session.

## §8 New roadmap → `UPDATED_MASTER_ROADMAP.md`
Phase 4 Intelligence & agent foundation · 5 Live voice & holographic orb · 6 Always-on background
assistant · 7 Mac control & system intelligence · 8 Multi-device network · 9 Creative Studio ·
10 Software engineering studio · 11 Documents & research · 12 Automation & integrations ·
13 Self-development · 14 Production & cross-platform.

## §9 Owner-controlled capability model
Broad authority over the owner's own devices **through legitimately granted permissions only** —
never bypass macOS privacy, mic permission, Accessibility, system auth, iOS sandbox, Android
foreground-service rules, external service authorization or payment confirmation. Precise previews
for high-impact actions; a user-configurable execution policy so routine approved tasks don't
re-prompt needlessly. Always: pause, stop, revoke, inspect, audit, restrict. The agent never grants
itself privileges. (Consistent with `SECURITY_ARCHITECTURE.md` §4: HIGH_IMPACT stays per-action.)

## §10 Uzbek localization
Default locale `uz`, secondary `en`, covering every UI surface (navigation, buttons, dialogs,
errors, settings, onboarding, permissions, notifications, tool descriptions, voice settings,
progress, loading, empty states, activity, devices, studio, confirmations, accessibility labels,
menu bar, reports). No leftover English in the Uzbek UI. Centralized keys; no hard-coded strings in
components. AI explanations default to Uzbek; reply in English when the user writes/selects it.
Never mistranslate code, identifiers or original document content. Language-quality test required.

## §11 Performance & reliability (priority order)
1 low idle CPU · 2 low idle RAM · 3 fast wake word · 4 fast voice response · 5 smooth orb ·
6 non-blocking tasks · 7 efficient routing · 8 incremental indexing · 9 fast startup ·
10 reliable background recovery. No continuous heavy models; wake detection separate from
inference; adaptive graphics; workers; cancellation; runaway-process prevention; safe worker
recovery; real benchmarks on the owner's Mac.

## §12 Phase 4 acceptance criteria
Phases 1–3 intact · separate Phase 4 session exists with a reliable checkpoint · modular provider
architecture · model selection works · token usage recorded · tool calling works · structured task
planning works · task progress displayed · cancellation works · errors reported correctly · Uzbek
is the default UI language · English switching works · UI responsiveness preserved · no credentials
in git · tests pass. Voice and background features get their own acceptance tests later.

## §13 Final instruction
Merge into docs, preserve completed work, create the Phase 4 session without asking, validate
1–3, document baseline, checkpoint, then implement Phase 4 — not all future phases at once; don't
stop at a plan when implementation is possible; verify results; keep the roadmap updated; build the
real system, not a simulation.
