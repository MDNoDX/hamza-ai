# Technology Decisions

Each decision cites the research file that justifies it (`research/01…03`). Status of all decisions:
**PROPOSED — awaiting owner approval** (becomes ARCHITECTURE_APPROVED when the owner confirms).
Exact library versions are pinned at scaffold time after checking current docs (context7) — the
versions below are what research saw on 2026-12-06.

## Summary table

| # | Area | Decision | Rejected alternatives | Source |
|---|---|---|---|---|
| D1 | Desktop shell | **Tauri 2** (2.13.x) + React + TypeScript + Vite | Electron (RAM), SwiftUI-only (slower UI iteration, no web reuse), Flutter; Tauri 3 (alpha) | 03 §1 |
| D2 | Core language | **Rust** workspace; agent runtime lives in Rust crates, not TS packages | TS agent runtime in Node sidecar (extra process + RAM) | 01 §8, 03 §1 |
| D3 | Native macOS | **Swift helper sidecar** (signed, JSON-RPC over stdio) for AX, ScreenCaptureKit, Speech, Vision, TCC-bound work; **objc2** for simple in-process calls (NSWorkspace, NSFileManager trash) | swift-bridge (pre-1.0), swift-rs for everything | 03 §2 |
| D4 | Agent loop | **Own agent loop in Rust** (tool registry, policy, hooks, compaction, subagents, session store) | Claude Agent SDK (Claude-only, drives proprietary binary, Commercial Terms), LangChain-style frameworks | 01 §1–2, §8 |
| D5 | AI providers | Own `Provider` trait; first adapter via **`genai`** crate (Apache-2.0), fallback **`rig`**; direct HTTP adapters where a crate lags | LiteLLM (Python proxy, enterprise dir licensing), per-provider SDKs only | 01 §4 |
| D6 | Claude access | **User's own Anthropic API key only** (Keychain). No Claude.ai login, no subscription/OAuth tokens, no Claude Code credentials | Reusing Claude Code auth (prohibited by terms) | 01 §2 |
| D7 | Local LLM runtime | **Ollama** detected as an external service (user installs; HAMZA guides). One 4B–9B Q4 model at a time | Bundling llama.cpp in v1; LM Studio (closed source); MLX-lm (later option) | 01 §5 |
| D8 | MCP | **`rmcp`** (official Rust SDK) client in core; MCP servers as consented, restricted child processes | Custom protocol | 01 §3 |
| D9 | Storage | **SQLite via rusqlite** (bundled, FTS5, WAL) + **sqlite-vec** for embeddings; migrations in-repo; SQLCipher only if encrypted-at-rest is required | sqlx (async not needed for local DB), LanceDB now (migration path kept) | 01 §6, 03 §9 |
| D10 | Secrets | **macOS Keychain** via `security-framework` / `keyring` crate | Tauri Stronghold, files | 03 §5 |
| D11 | Child-process IPC | **JSON-RPC 2.0 over stdio pipes** for workers/helpers (pipes are private to parent/child); Unix socket + per-launch secret only for long-lived shared services | localhost HTTP/TCP | 03 §1, SECURITY §3 |
| D12 | Python workers | **uv**-managed Python 3.13 project under `workers/python`; installed on demand into Application Support with user consent and size shown | Bundling every Python lib in the DMG; PyInstaller for all (to prototype) | 02, 03 §6 |
| D13 | Browser automation | **Playwright** (+ Playwright MCP) in a Node worker; `browser-use` only as pinned, optional Python worker experiment | Puppeteer, cookie/session scraping | 01 §7 |
| D14 | Media processing | **FFmpeg**: dev uses system ffmpeg; release bundles a **self-built LGPL ffmpeg** (VideoToolbox, no `--enable-gpl`) or uses user-installed ffmpeg | Bundling Homebrew GPL ffmpeg (not redistributable in closed app) | 02 §3.1 |
| D15 | Scene detection / video understanding | **PySceneDetect** + representative keyframes → vision model (local or cloud by privacy tier) | Sending all frames to a cloud VLM | 02 §3.2 |
| D16 | ASR | **whisper.cpp** sidecar (MIT, Metal, optional Core ML); Uzbek via a license-checked fine-tuned checkpoint; optional pyannote diarization with user-accepted HF terms; Apple Speech for English live dictation | WhisperX as default (heavier), cloud-only ASR | 02 §4.1–4.2 |
| D17 | TTS | **Apple AVSpeechSynthesizer** default; **Kokoro** (English, optional download); Uzbek TTS (Navoiy/CosyVoice2-based) as EXPERIMENTAL optional download | Piper new repo (GPL-3), MMS-TTS (CC-BY-NC), XTTS (non-commercial) | 02 §4.3 |
| D18 | Image generation | **mflux / diffusers** (permissive) in image worker; default models **Z-Image-Turbo** and **FLUX.2 klein 4B** (Apache-2.0), **SDXL** for ControlNet/inpaint; **ComfyUI** (GPL-3) only as optional separate process the user installs | FLUX.1/2 dev, klein 9B, SD 3.5 in default catalog (license); Qwen-Image 20B (RAM) | 02 §1 |
| D19 | Image utilities | **Apple Vision** for OCR + foreground masks; rembg/BiRefNet fallback; Tesseract (Uzbek OCR) optional; Real-ESRGAN weights (BSD) via own conversion | Upscayl (AGPL) | 02 §1.3 |
| D20 | GIF | **FFmpeg palettegen/paletteuse** pipeline + own optimizer passes | gifski bundling (AGPL-3) | 02 §2 |
| D21 | Subtitles | **pysubs2** (parse/write SRT/VTT/ASS) + **libass** via ffmpeg for burn-in; own subtitle editor UI; SubtitleEdit as optional external app | Reimplementing ASS rendering | 02 §5 |
| D22 | Video composition | Own **timeline JSON → FFmpeg filtergraph** renderer; Remotion deferred (company license unclear for distributed apps); Kdenlive/MLT as optional external hand-off | Remotion now; fake in-app NLE | 02 §3.2 |
| D23 | Documents | **PptxGenJS** (Node worker), **python-docx**, **openpyxl**, **pypdfium2 + pypdf** for PDF; **LibreOffice** optional external for rendering/conversion (slide QA: pptx → PDF → PNG) | PyMuPDF (AGPL), bundling LibreOffice | 03 §7 |
| D24 | 3D | **Blender** as external process (`blender -b -P script.py`); never bundled | Embedding Blender | 02 §6 |
| D25 | Code intelligence | **tree-sitter** + SQLite FTS5 incremental index; LSP client later | Full re-index per change | 03 §8 |
| D26 | Web component (Phase 15) | **Next.js on Vercel + Better Auth** (self-hosted, MIT) + Vercel AI SDK where needed; Clerk/Supabase as alternates | Hand-rolled auth | 03 §10 |
| D27 | Integrations | Telegram **Bot API first** (personal-account MTProto deferred: ToS §1.5 forbids AI/ML use of Telegram data, ban risk); Instagram only for professional accounts; Google via loopback + PKCE with minimal scopes, restricted Gmail scopes deferred | TDLib personal automation now; scraping | 03 §11 |
| D28 | Distribution | Dev/early: **ad-hoc signed DMG** (user must use "Open Anyway"); public release: **Apple Developer ID + notarization** (requires paid membership); Tauri updater with own signing key, backed up | Unsigned public release | 03 §6 |
| D29 | Frontend libs | React + Vite, accessible primitives (Radix-style), TanStack Virtual for lists, lightweight store (Zustand-class), typed IPC via tauri-specta (or ts-rs) — confirm at scaffold | Heavy UI kits that impose a generic look | — |
| D30 | JS package manager | **pnpm** workspaces (install via corepack/brew in Phase 2) | npm workspaces (slower), bun (fine, but less common in Tauri/Vercel docs) | ENV report |

## Key rationale

**Why Rust owns the agent.** HAMZA's agent must enforce policy on every tool call. Keeping the
loop, tool registry, policy engine and audit log in one trusted Rust process means no tool can be
called without passing the policy engine, there is no extra Node/Python process for the hot path,
and the UI (a WebView rendering model output) never holds authority. Python/Node are used only
where their ecosystems are clearly superior (media ML, documents, Playwright), as on-demand workers.

**Why not the Claude Agent SDK.** It is Claude-only, runs the proprietary Claude Code binary as a
subprocess under Anthropic's Commercial Terms, and its auth rules forbid offering Claude.ai login.
HAMZA needs multi-provider routing and local models. It may become an optional plugin later, using
the user's own API key and respecting branding rules.

**Why so many "external process" choices.** GPL/AGPL tools (ComfyUI, Blender, Audacity, gifski,
GPL ffmpeg builds, LibreOffice under MPL) are used as separate programs the user installs, invoked
with arguments — never linked or bundled into the closed DMG. See `LICENSE_COMPLIANCE.md`.

**Why one heavy model at a time.** 16 GB unified memory already swaps under normal load. A
GPU-memory lock in the task engine ensures only one of {diffusion, Whisper large, VLM, local LLM}
is resident; others queue. See `PERFORMANCE_STRATEGY.md`.

## Open questions for the owner

1. **Apple Developer Program** ($99/yr): needed for notarized public distribution. Until then the
   DMG is ad-hoc signed for your own Mac.
2. **Commercial intent**: if HAMZA will be sold, several model/tool licenses tighten (Remotion,
   SD 3.5 revenue cap, LTX-2 cap). Default catalog already avoids non-commercial weights.
3. **Project license** for HAMZA itself (currently private, all rights reserved).
4. **Which cloud providers' keys** you will add first (Anthropic is assumed primary).
