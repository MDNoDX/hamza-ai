# Open-Source Audit

State as of 2026-12-06, from GitHub API / crates.io / PyPI / official docs opened by the research
agents. Full evidence and markers (`[V]` opened, `[S]` search snippet only, `[K]` from memory,
unverified) are in `research/01…03`. Re-check before pinning.

Verdicts: **ADOPT** (use / bundle) · **OPTIONAL** (user-installed or on-demand) · **EXTERNAL** (separate
program only, never linked) · **DEFER** · **REJECT**.

## Desktop / core

| Project | License | Latest seen | Apple Silicon | Verdict | Notes |
|---|---|---|---|---|---|
| Tauri | MIT/Apache-2.0 | 2.13.0 (2026-11-28); v3 alpha | Yes | ADOPT 2.x | Avoid v3 alpha |
| Electron | MIT | 45.6.1 (2026-12-03) | Yes | REJECT | Heavier RAM |
| objc2 | MIT | 0.6.5 (2026-10-05) | Yes | ADOPT | Simple AppKit/Foundation calls |
| swift-rs | MIT/Apache-2.0 | 1.0.9 (2026-10-10) | Yes | OPTIONAL | Small FFI only |
| swift-bridge | MIT/Apache-2.0 | 0.1.59 (2026-01-06) | Yes | REJECT | Pre-1.0 |
| sysinfo | MIT | 0.40.5 (2026-11-30) | Yes | ADOPT | No pressure level → host_statistics |
| trash (crate) | MIT | 5.4.0 (2026-11-17) | Yes | ADOPT* | *Prefer NSFileManager path (avoid Finder Automation prompt) |
| security-framework / keyring | MIT/Apache-2.0 | 3.7.0 / 4.2 | Yes | ADOPT | Keychain |
| tauri-plugin-stronghold | MIT/Apache-2.0 | 2.4.0 | Yes | REJECT | Keychain preferred |
| rusqlite | MIT | 0.43.0 (2026-11-15) | Yes | ADOPT | bundled + FTS5 |
| sqlx | MIT/Apache-2.0 | 0.9.1 | Yes | REJECT | Async unnecessary |
| sqlite-vec | Apache-2.0 | 0.1.9 (2026-03-31), pre-v1, slowing | Yes | ADOPT (watch) | Migration path to LanceDB |
| LanceDB | Apache-2.0 | 0.42.1 (2026-11-30) | Yes | DEFER | If vector scale demands |

## AI / agents

| Project | License | Latest seen | Verdict | Notes |
|---|---|---|---|---|
| hermes-agent | MIT | v0.23.6 (2026-12-02) | Reference | Patterns: FTS5 session search, skills, subagents, cron |
| openclaw | MIT | v2026.12.3 (2026-12-05) | Reference | Gateway/control-plane, plugin SDK, DM pairing |
| browser-use | MIT | 1.0.11 (2026-12-02) | OPTIONAL | Pin exactly; README contains text addressed to AI agents → treat as untrusted |
| claude-code | Proprietary | v2.1.337 | Reference only | Not bundled |
| claude-agent-sdk (TS) | All rights reserved / Commercial Terms | v0.3.337 | DEFER | Optional future plugin |
| anthropics/skills | Mixed per skill | — | Reference | Check each LICENSE before copying |
| rmcp (MCP Rust SDK) | MIT→Apache-2.0 | 3.12.1 (2026-12-02) | ADOPT | Official |
| MCP TS / Python SDKs | MIT/Apache-2.0 | 2.4.0 / 2.3.0 | ADOPT (workers) | |
| genai | Apache-2.0 | active, no GH releases, single maintainer | ADOPT behind trait | Bus-factor risk mitigated by own trait |
| rig | MIT | 0.47.2 (2026-12-02) | Fallback | 0.x |
| Vercel AI SDK | Apache-2.0 | daily | ADOPT (web only) | |
| LiteLLM | MIT + commercial `enterprise/` | 1.112.2 | REJECT | |
| Ollama | MIT | 0.40.21 (2026-12-04) | OPTIONAL (external) | Installed: 0.40.19 |
| llama.cpp | MIT | 2026-12-04 | DEFER | Possible bundled runtime later |
| mlx-lm | MIT | 0.32.2 (2026-10-16) | DEFER | |
| LM Studio | Proprietary | — | REJECT | |
| Playwright / @playwright/mcp | Apache-2.0 | 1.65.2 / 0.0.86 | ADOPT | MCP is 0.0.x |

## Media / creative

| Project | License | Latest seen | Verdict | Notes |
|---|---|---|---|---|
| FFmpeg | LGPL / GPL by build | 9.0.2 installed (GPL build) | ADOPT (self-built LGPL for release) | Homebrew build dev-only |
| ComfyUI | GPL-3.0 | 0.47.0 (2026-12-02) | EXTERNAL | fp8 fails on MPS |
| diffusers | Apache-2.0 | 0.43.0 (2026-11-12) | ADOPT | |
| mflux | MIT | active | ADOPT | MLX-native |
| stable-diffusion.cpp | MIT | 2026-12-06 | DEFER | Benchmark first (slow report) |
| apple/ml-stable-diffusion | MIT | stale (2024) | REJECT | |
| DiffusionKit | MIT | archived | REJECT | |
| krita-ai-diffusion | GPL-3.0 | 1.53.0 | Reference | Workflow ideas only |
| rembg / BiRefNet | MIT (check weights) | 2.0.89 / active | OPTIONAL | Apple Vision first |
| Real-ESRGAN | BSD-3 | stale (2022) | OPTIONAL | Weights only, own conversion |
| gifski | AGPL-3.0 | 1.34.0 | REJECT (bundle) | |
| gifsicle | GPL-2.0 | active | EXTERNAL/REJECT | ffmpeg pipeline suffices |
| Remotion | Source-available company license | — | DEFER | Need written license answer |
| Kdenlive / MLT | GPL-3 / LGPL-2.1 | MLT 7.42.0 | EXTERNAL / DEFER | |
| PySceneDetect | BSD-3 | 0.7.4 (2026-12-05) | ADOPT | |
| whisper.cpp | MIT | 1.9.6 (2026-11-23) | ADOPT | Metal + Core ML |
| mlx-whisper | MIT | slowing | OPTIONAL | |
| faster-whisper / WhisperX | MIT / BSD-2 | 1.2.1 / 3.8.6 | REJECT default | CPU-only on Mac |
| pyannote community-1 | CC-BY-4.0 weights, MIT code, gated | 4.2.0 | OPTIONAL | HF terms per user |
| Omnilingual ASR | Apache-2.0 [S] | 2025-11 | RESEARCH | Uzbek quality unknown |
| Piper (new) | GPL-3.0 | 1.9.0 | REJECT | Old MIT repo archived |
| Kokoro-82M | Apache-2.0 | v1.0 | OPTIONAL | espeak-ng GPL dependency to resolve |
| DeepFilterNet | MIT/Apache-2.0 | code active | ADOPT | |
| RNNoise (ffmpeg arnndn) | BSD-3 | — | ADOPT | Lightweight fallback |
| SubtitleEdit | MIT | 5.4.0 (2026-11-06), macOS DMG | EXTERNAL | No CLI |
| pysubs2 | MIT [K] | — | ADOPT | Verify license at pin |
| libass | ISC | 0.17.5 | ADOPT | via ffmpeg |
| Blender | GPL | — (not installed) | EXTERNAL | `-b -P` |

## Documents / web / integrations

| Project | License | Latest seen | Verdict |
|---|---|---|---|
| PptxGenJS | MIT | 4.0.1 | ADOPT |
| docx (npm) | MIT | 9.16.2 | OPTIONAL |
| python-docx | MIT | 1.2.0 (2025-06) | ADOPT |
| openpyxl | MIT | 3.1.5 | ADOPT |
| pypdf / pypdfium2 / pdfium-render | BSD / Apache-BSD / MIT-Apache | active | ADOPT |
| PyMuPDF | AGPL-3.0 | — | REJECT |
| LibreOffice | MPL-2.0 | 26.8.3 | EXTERNAL (optional) |
| tree-sitter | MIT | — | ADOPT (Phase 11, verify grammars) |
| Better Auth | MIT | — | ADOPT (Phase 15, verify features) |
| Auth.js v5 | ISC | still beta | REJECT |
| Clerk / Supabase Auth | Commercial SaaS (free tiers) | — | Alternates |
| TDLib | Boost | — | DEFER (ToS) |
