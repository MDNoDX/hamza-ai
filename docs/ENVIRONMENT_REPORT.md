# Phase 0 — Environment Report

Measured on 2026-12-06 on the actual development machine (not estimated).

## Hardware

| Item | Value |
|---|---|
| Model | MacBookPro18,1 (MacBook Pro 16", 2021) |
| Chip | Apple M1 Pro — 10 CPU cores (8 performance + 2 efficiency), 16-core GPU, Metal 4 |
| RAM | 16 GB unified memory |
| Swap at measurement | 2.7 GB of 4 GB used; 60% memory free |
| Disk | 460 GB APFS, ~131 GB free (Data volume 70% used) |
| macOS | 27.2.1 (build 26B131) |

**Implication:** 16 GB unified memory is the main constraint. Swap was already in use with normal
desktop load. Any local model + the app + a browser must fit together. Default local models must be
small (≤ ~8B quantized for text; image models with low-VRAM settings). Large video-generation models
are likely out of reach — see `docs/research/02-media-creative.md`.

## Installed developer tools

| Tool | Version | Status |
|---|---|---|
| git | 2.50.0 | OK |
| gh | 2.104.0 | OK — logged in (two accounts; primary active) |
| node / npm | 23.10.0 / 10.9.2 | OK |
| bun | 1.4.5 | OK |
| deno | 2.9.7 | OK |
| pnpm | — | MISSING (install via corepack or brew if chosen) |
| rustc / cargo / rustup | 1.100.0 / 1.100.0 / 1.29.3 | OK |
| cargo-tauri (Tauri CLI) | — | MISSING (install in Phase 2) |
| python3 / uv / pip | 3.13.2 / 0.13.1 / 26.2 | OK |
| swift | 6.4.2 | OK |
| Xcode | /Applications/Xcode.app (selected) | OK |
| Homebrew | 7.0.18 | OK |
| ffmpeg / ffprobe | 9.0.2 | OK (Homebrew build — likely GPL-enabled; not redistributable as-is, see LICENSE_COMPLIANCE) |
| ollama | 0.40.19 | OK — model present: `qwen3:8b` (5.2 GB) |
| docker | 28.5.1 | OK |
| vercel CLI | 55.0.0 | OK — logged in |
| yt-dlp | 2026.08.19 | OK |
| sqlite3 | 3.54.0 | OK |
| jq, ripgrep | 1.7.1, 14.1.1 | OK |
| whisper-cli (whisper.cpp) | — | MISSING |
| tesseract | — | MISSING (Apple Vision OCR is an alternative) |
| Blender | — | MISSING (3D Studio will report UNAVAILABLE until installed) |
| Google Chrome | installed | OK (browser automation target) |

## Accounts / credentials (presence only — no values recorded)

- GitHub CLI: authenticated. No `hamza-ai` remote created yet — creating the private GitHub repo
  and pushing waits for explicit user approval.
- Vercel CLI: authenticated.
- AI provider API keys: not inspected. HAMZA will read them from macOS Keychain at runtime only.
- Apple Developer Program membership: unknown → signing/notarization status UNKNOWN (see Phase 16).

## Readiness summary

- Ready for Phase 2 scaffolding: Rust, Node/Bun, Swift/Xcode, uv, SQLite.
- To install in Phase 2: Tauri CLI, (optionally) pnpm.
- To install when the related phase starts (with user approval, sizes shown first): whisper.cpp
  or alternative, OCR backend, Blender, ComfyUI, models.
