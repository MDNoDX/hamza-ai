# License Compliance

Not legal advice. Before any commercial release, have a lawyer review this file and every
model/weights license in the shipped catalog.

## Rules

1. **Public source ≠ free commercial use.** Every dependency, model weight, dataset and asset is
   checked individually; code license and weights license are tracked separately.
2. **Bundled into the DMG (linked or shipped):** only permissive licenses — MIT, Apache-2.0,
   BSD-2/3, ISC, Zlib, Boost, MPL-2.0 (file-level copyleft, OK if unmodified files), LGPL only when
   dynamically linked and replaceable (FFmpeg LGPL build as a separate dylib/binary).
3. **Never bundled:** GPL-2/3, AGPL-3, SSPL, non-commercial (CC-BY-NC, FLUX dev licenses, CPML),
   "source-available" with revenue caps — unless a commercial license is purchased. These may be
   used as **external programs the user installs**, invoked over CLI/HTTP with arguments, with no
   linking and no copying of their code into HAMZA.
4. **Model downloads** are user-initiated, show the license name and commercial-use flag, and are
   stored outside the app bundle.
5. **Attribution**: `THIRD_PARTY_NOTICES` is generated at build time (cargo-about / license
   checker for npm and Python) and shipped in the app's About screen.
6. **CI gate** (Phase 2): license scan fails the build on a new GPL/AGPL/unknown dependency in a
   bundled component.

## Classification of researched components

| Component | License | Treatment |
|---|---|---|
| Tauri, React, Vite, rusqlite, SQLite, sqlite-vec, genai, rig, rmcp, objc2, security-framework, keyring | MIT / Apache-2.0 / public domain | Bundle |
| whisper.cpp, DeepFilterNet, PySceneDetect, pysubs2, rembg, BiRefNet, pypdf, pypdfium2/PDFium, python-docx, openpyxl, PptxGenJS, docx (npm), Playwright, Playwright MCP, mflux, diffusers | MIT / Apache-2.0 / BSD | Bundle or install on demand |
| libass | ISC | Bundle (via LGPL ffmpeg build) |
| FFmpeg | LGPL-2.1+ (default) / GPL if built with `--enable-gpl`, x264, x265 | Bundle **only** a self-built LGPL build; the Homebrew build on this Mac is GPL → dev use only |
| Poppler (`pdftotext`, `pdfinfo`) | GPL-2.0/3.0 | External process only: the owner's Homebrew install is run, never bundled (P-46) |
| macOS `textutil` | Apple system tool | Called as a process; ships with macOS |
| `dom_query` 0.30 (+ `html5ever`, `selectors`) | MIT | HTML → text for `hamza-web`; was already in the lock file via tauri-utils, now also in the app binary (P-49) |
| `encoding_rs` | MIT/Apache-2.0 | Page charsets in `hamza-web`; already in the tree via reqwest |
| `objc2-user-notifications` 0.3, `block2` 0.6 | Zlib/Apache-2.0/MIT, MIT | Reminder notifications in `hamza-system` (P-53); already in the lock file via Tauri's tree |
| `tauri-plugin-global-shortcut` 2.4, `global-hotkey` 0.8 | MIT / Apache-2.0 | The key that calls HAMZA (P-55), Rust side only |
| LibreOffice | MPL-2.0 | Optional external app; not bundled (size) |
| TDLib | Boost | Allowed, but Telegram ToS restrictions apply (see below) |
| ComfyUI | GPL-3.0 | External process only |
| Blender | GPL-2+/3 | External process only |
| Audacity | GPL | External app only (not planned) |
| SubtitleEdit | MIT (per research) | Optional external app |
| Krita / krita-ai-diffusion | GPL | Reference only |
| PyMuPDF | AGPL-3.0 or Artifex commercial | **Do not use** |
| gifski | AGPL-3.0 (commercial license available) | **Do not bundle** |
| Upscayl, HiPixel | AGPL | **Do not use** |
| Piper (new repo) | GPL-3.0 (old repo MIT, archived) | Avoid; prefer Apple TTS / Kokoro |
| espeak-ng (used by some TTS) | GPL-3 (unverified) | Verify before any Kokoro bundling; external/optional otherwise |
| Remotion | Remotion company license (free ≤3 people incl. contractors in v5; distributed-app status unclear) | Deferred; written answer from Remotion required before use |
| Claude Code / Claude Agent SDK binary | Proprietary, Anthropic Commercial Terms | Not bundled in MVP |
| LM Studio | Proprietary | Not used |
| LiteLLM | MIT except `enterprise/` (commercial) | Not used |
| anthropics/skills | Mixed per skill | Copy a skill only after checking its own LICENSE |

## Model weights

| Model | License (per research) | Default catalog? |
|---|---|---|
| Z-Image-Turbo | Apache-2.0 | Yes |
| FLUX.2 klein 4B | Apache-2.0 | Yes |
| SDXL base | CreativeML Open RAIL++-M | Yes (use-based restrictions shown to user) |
| FLUX.1 dev / FLUX.2 dev / FLUX.2 klein 9B | Non-commercial | No (user may add manually, flagged) |
| SD 3.5 | Stability Community (paid above USD 1M revenue) | No |
| LTX-2 | Paid above USD 10M revenue, not OSI | No (also not practical on 16 GB) |
| HunyuanVideo | Territory-restricted (EU/UK/KR) — unverified | No |
| MMS-TTS | CC-BY-NC | No |
| XTTS | CPML (non-commercial) | No |
| Qwen3.5-9B, Gemma 4 E2B/E4B | Apache-2.0 (Gemma LICENSE file not opened) | Yes, via Ollama |
| Whisper (OpenAI) weights | MIT | Yes |
| Silero VAD v6.3 `silero_vad_16k_op15.onnx` (1,250,932 B, sha256 `59892301…b354b`, from the v6.3 tag) | MIT (Silero Team; text in `crates/hamza-voice/models/SILERO_LICENSE`) | **Bundled** in the binary (owner approved 2026-12-08); run with tract (MIT/Apache-2.0) |
| Uzbek fine-tuned Whisper checkpoints | Varies | Only after per-checkpoint check |
| pyannote diarization | Gated (HF token + terms) | Optional, user accepts terms |

## Service terms that limit features

- **Anthropic**: third-party apps may not offer Claude.ai login or route requests through
  Free/Pro/Max credentials; use API keys. Do not use the "Claude Code" name/logo.
- **Telegram API Terms §1.5**: restricts using Telegram data for AI/ML → personal-account
  summarization is BLOCKED pending review; Bot API features limited to the bot's own chats.
- **Meta / Instagram**: Graph API only for professional accounts; Advanced Access needs App Review.
- **Google**: Gmail read/modify/compose/metadata are restricted scopes (verification + annual CASA
  if data touches a server); `gmail.send` is sensitive. Unverified "testing" apps are limited
  (user cap, short refresh-token lifetime — to verify).
