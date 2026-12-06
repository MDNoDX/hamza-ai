# 02 - Creative Studio and Media (Phase 1 research)

Date: 2026-12-06. Target: M1 Pro 16 GB (17,179,869,184 bytes confirmed), macOS 27, shipped as .dmg.
Legend: [V] = verified on a page I opened; [S] = from search-result summary only; [U] = unverified / from memory.
Dates are from GitHub API (pushed_at / latest release) queried today.

Local finding: the installed Homebrew ffmpeg 9.0.2 is configured with --enable-gpl --enable-version3 --enable-libx264 --enable-libx265. It is a GPL build and MUST NOT be what we bundle. gifski, gifsicle, tesseract, blender are not installed.

---------------------------------------------------------------
## 1. Image generation / editing

### 1.1 Models (weights license is separate from code license)

| Model | Weights license | Commercial? | Size | 16 GB Mac verdict |
|---|---|---|---|---|
| FLUX.1 [schnell] | Apache-2.0 [V] | Yes | 12B (BF16 ~23 GB, needs 4-8 bit quant) | Runs only quantized (GGUF Q4/Q5 or mflux -q 4/8); slow (minutes) |
| FLUX.1 [dev] | FLUX.1 [dev] Non-Commercial License [V]; outputs may be used commercially per card, but model/derivatives NC | NO for model use inside a product | 12B | Do not ship / do not bundle |
| FLUX.2 [klein] 4B | Apache-2.0 [V] | Yes | 4B, ~13 GB VRAM bf16 per card [V] | Best Flux candidate; quantized 8-bit fits |
| FLUX.2 [klein] 9B (+ base 9B) | FLUX Non-Commercial License (renamed dev NCL) [S] | NO without BFL agreement | 9B | Red flag; do not ship |
| FLUX.2 [dev] | FLUX.2-dev Non-Commercial [S] | NO | 32B | Not feasible on 16 GB anyway |
| Qwen-Image | Apache-2.0 [V] | Yes | 20B (BF16 ~40 GB) | Not realistic on 16 GB (even Q4 ~11-12 GB + text encoder 7B) - swap thrash |
| Z-Image-Turbo (Tongyi-MAI) | Apache-2.0 [S] | Yes | 6B, 8 steps | Best "quality per RAM" candidate; claims fit in 16 GB [S, vendor claim] |
| SDXL 1.0 | CreativeML OpenRAIL++-M [U-ish] | Yes (use restrictions) | 3.5B / ~6.9 GB | Runs fine on MPS (~512-1024 px, 30-120 s) [U, no benchmark opened] |
| SD 1.5 | CreativeML OpenRAIL-M [U-ish] | Yes (use restrictions) | ~2 GB | Fast, mature ControlNet ecosystem |
| SD 3.5 (Large/Medium) | Stability Community License: free < USD 1M annual revenue, otherwise Enterprise license [S: stability.ai/license] | Conditional | 2.5B-8B | Usable only while revenue-limited; avoid as a core dependency |
| Illustrious / community SDXL finetunes | Varies per checkpoint (often CivitAI-specific, some NC) | Check each | ~7 GB | Never bundle; user downloads |

No reliable first-hand M1 16 GB benchmark was found. Proxies [S]: Flux.1-dev GGUF on M2 Mac mini 16 GB, ComfyUI, 512x512 ~252 s; M1 Ultra ComfyUI Flux-schnell template ~81 s (much more RAM/GPU than ours). Expect: SD1.5 512px ~10-30 s; SDXL 1024px ~1-3 min; Z-Image-Turbo / Klein-4B (quantized) ~1-4 min at 1024; all must be measured on the actual machine (Phase 2 benchmark task).

### 1.2 Runtimes / orchestration

| Tool | License | Latest (GitHub API) | Apple Silicon | Notes |
|---|---|---|---|---|
| ComfyUI | GPL-3.0 [V API] | v0.47.0 2026-12-02, pushed today | MPS (PyTorch), some ops fall back to CPU; fp8 dtypes fail on Metal [S: lilting.ch] | HTTP/WebSocket API, headless (`main.py --listen`), workflow JSON. Run as separate process (child process) - keeps GPL boundary at process level (arm's-length; not legal advice). Bundling ComfyUI source in the .dmg means shipping GPL source/offer. |
| diffusers (HF) | Apache-2.0 [V API] | v0.43.0 2026-11-12 | MPS; Flux2/Klein/Qwen pipelines | Pure-Python embed option, lets us avoid GPL. Heavier to maintain pipelines ourselves. |
| mflux (filipstrand) | MIT [V] | active (page shows no release tag) | MLX native, quantization -q 4/8 | Supports Z-Image, FLUX.1/2, Klein, Qwen-Image etc. [V]. Best-fit native-Apple runtime; lower RAM than torch-MPS. Verify per-model weight license. |
| stable-diffusion.cpp | MIT [V API] | master-1202 2026-12-06 | Metal | Single binary, GGUF, no Python; easy to bundle. One report of very slow Z-Image on M3 (600 s/it vs ComfyUI 19 s/it) [S] - benchmark needed. |
| apple/ml-stable-diffusion (Core ML) | MIT [V API] | last release 1.1.1 2024-05; last push 2026-09 | Core ML / ANE | SD1.x/2.x/SDXL only; effectively stale for new models. |
| argmaxinc/DiffusionKit | MIT | ARCHIVED, last push 2025-04 [V API] | MLX | Do not depend on it. |
| Acly/krita-ai-diffusion | GPL-3.0 [V] | v1.53.0 2026-08-22, pushed today | MPS on macOS 14+; needs ComfyUI backend [V] | Krita plugin, not embeddable in Tauri. Option: use as reference for ControlNet/inpaint workflow JSONs, or let user install Krita separately. Recommended NVIDIA 6 GB+; Mac is second-class. |
| ControlNet / IP-Adapter | Per-model (lllyasviel ControlNet Apache-2.0 [U]); SDXL/SD1.5 variants OK on MPS | - | MPS ok | Works with SD1.5/SDXL; Flux/Z-Image ControlNets exist but are heavy on 16 GB. |

### 1.3 Background removal, upscaling, OCR

| Task | Candidate | License | Latest | Notes |
|---|---|---|---|---|
| BG removal | rembg (u2net, isnet, birefnet via ONNX) | MIT [V API] | v2.0.89 2026-12-04 | pip, CLI+lib, ONNX Runtime CoreML EP possible; check each model's weight license (U2Net Apache-2.0, BiRefNet MIT code [V API]; some BiRefNet variants trained on datasets with NC terms [U]) |
| BG removal | BiRefNet | MIT code [V API] | active (pushed 2026-12-05) | ~0.2B params, best edges; ~1-3 GB RAM; slow-ish on CPU, fine on MPS |
| BG removal (native) | Apple Vision `VNGenerateForegroundInstanceMaskRequest` (macOS 14+) | system API | OS-bundled | Zero download, fast, no license burden; Swift only. [U, API from memory - verify in Phase 2] |
| Upscale | Real-ESRGAN | BSD-3-Clause [V API] | last release 2022-09, last push 2024-08 (stale) | PyTorch version works on MPS; official ncnn binary Intel-only on macOS [S] |
| Upscale | Upscayl engine / HiPixel | AGPL-3.0 [S] | - | AGPL - avoid linking; CLI ncnn-vulkan via MoltenVK. Prefer Real-ESRGAN weights (BSD) via own ONNX/Core ML conversion. |
| Upscale | SeedVR2 (in mflux list [V]) | license not verified | - | video/image restoration, heavy |
| OCR | Apple Vision `VNRecognizeTextRequest` | system | OS-bundled, Neural Engine | Fast and accurate for Latin/CJK; supported list is OS-dependent, and Uzbek was NOT found in any list [S]; query `supportedRecognitionLanguages` at runtime. Uzbek Latin script may work partly via Latin-script models (en/tr) but accents/oʻ gʻ unverified. |
| OCR | Tesseract 5 (`uzb`, `uzb_cyrl` traineddata exist) | Apache-2.0 [U] | - | Offline, small (~15 MB/lang), fallback for Uzbek; accuracy lower on photos. |

Recommendation (section 1):
- Default engine: ComfyUI as a managed child process (pinned version, own venv via uv) OR mflux for MLX-native path. Start with mflux/diffusers (permissive, lower RAM) for "generate image" and keep ComfyUI as optional advanced/ControlNet/inpaint backend.
- Default models: Z-Image-Turbo (Apache) and FLUX.2 klein 4B (Apache), plus SDXL for ControlNet/inpaint. Treat FLUX.1 dev, FLUX.2 dev, Klein 9B as "user-supplied, personal use only", never bundled/downloaded by default for a commercial product.
- BG removal: Apple Vision first, rembg/BiRefNet fallback. OCR: Apple Vision first, Tesseract for Uzbek.

---------------------------------------------------------------
## 2. GIF

| Tool | License | Latest | Notes |
|---|---|---|---|
| FFmpeg palettegen + paletteuse | (FFmpeg build license) | 9.0.2 installed | Best practice (2-pass in one command): `ffmpeg -i in.mp4 -vf "fps=15,scale=480:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" out.gif` [U: standard practice from memory; verify]. Part of core LGPL filters - safe in LGPL build. |
| gifski | AGPL-3.0-or-later (LICENSE file opened [V]); author offers commercial license [V] | 1.34.0 2025-07-13; pushed 2026-06 | Best quality (temporal dithering, thousands of colors per frame). AGPL: bundling into a closed-source commercial app is NOT OK without commercial license. Calling it as a separate user-installed binary is a gray area; safest is not to bundle. |
| gifsicle | GPL-2.0 [V API] | active, pushed 2026-12-02 | Optimizer. Bundling GPL binary requires source offer; running as separate executable is OK-ish (mere aggregation) but adds obligations. |

Recommendation: FFmpeg palettegen/paletteuse as default (no extra license). Optional "high quality" via gifski only if user installs it (brew) or we buy the commercial license. Skip gifsicle, or implement lossy-ish size reduction via FFmpeg (reduce fps/colors/scale).

---------------------------------------------------------------
## 3. Video

### 3.1 FFmpeg bundling (critical)

Facts [V ffmpeg.org/legal.html]: FFmpeg is LGPL-2.1+; optional parts are GPL-2+ and enabling them makes the whole thing GPL. LGPL compliance checklist: configure WITHOUT --enable-gpl and --enable-nonfree; do not use GPL libs (libx264 named explicitly; libx265 is also GPL); link dynamically; ship exact matching source + configure line + your patches; credits in About/EULA; do not obfuscate DLL names. Patent warning: commercial products may owe MPEG LA-style fees for H.264/H.265/AAC.

Implications for HAMZA:
- The Homebrew binary on this Mac is GPL (see top). Do not copy it into the DMG (it would force GPL on the whole app or be a violation).
- Build our own LGPL FFmpeg 7.x/8.x (or 9.x): `--enable-shared --disable-gpl --disable-nonfree --enable-videotoolbox --enable-audiotoolbox` + LGPL libs (libopus, libvpx, libdav1d BSD, SVT-AV1 BSD-2 [U], libmp3lame LGPL). H.264/HEVC encode through VideoToolbox (hardware, Apple's patent licence covers the OS codec; note for third-party redistribution remains legal-gray) instead of libx264/x265. Dynamic dylibs + ship source tarball + license text in app.
- Alternative avoiding all of it: call user-installed ffmpeg (Homebrew) as an external process; HAMZA ships no FFmpeg. Cleanest legally, worst UX (offline, version drift).
- Alternative: AVFoundation/VideoToolbox in Swift for basic transcode/trim, FFmpeg only for exotic filters.
- Fonts/libass: ISC [V API], fine in LGPL build (`--enable-libass`; libass itself needs fribidi/harfbuzz/freetype - all permissive/LGPL).
- Cross-check: FFmpeg `-L` output / `ffmpeg -buildconf` must not print --enable-gpl before release (add as CI test).

### 3.2 Other video tooling

| Tool | License | Latest | Verdict |
|---|---|---|---|
| Remotion | Custom "Remotion License", source-available, NOT OSI [V]. Free for individuals, for-profit orgs up to 3 people, non-profits, and evaluation [V]. Larger companies need a Company License: Creators USD 25/seat/month, Automators USD 0.01/render (min USD 100/mo), Enterprise from USD 500/mo [S, pricing page via search]. v5.0 will count contractors toward team size and require telemetry for licensees [S: remotion.dev 5.0 migration] | v4.0.548 2026-11-30 [V API] | Needs Node + headless Chromium (~300 MB+) - heavy for 16 GB. Distribution of an app that embeds Remotion to OTHER users: each end user/company may need a license; unclear for a consumer app [U - ask Remotion in writing]. Free only while HAMZA is a personal project (<=3 people). Red flag for a distributable product. |
| Kdenlive / MLT | Kdenlive GPL-3.0 [V API]; MLT LGPL-2.1 (some modules GPL) [V API] | MLT v7.42.0 2026-10-03 | Do not embed Kdenlive (GPL, Qt GUI). MLT as library (`melt` CLI/XML timeline) is LGPL-OK if built without GPL modules; macOS packaging is painful. Reimplement the timeline model (JSON -> FFmpeg filtergraph) for MVP; consider MLT for multi-track later. |
| PySceneDetect | BSD-3-Clause [V API] | v0.7.4 2026-12-05 | Good; uses OpenCV (Apache-2.0) + optional ffmpeg. Safe to bundle in Python worker. |
| Video understanding | keyframe sampling (PySceneDetect or ffmpeg `select='gt(scene,0.3)'`) + VLM (Qwen2.5-VL / Qwen3-VL, Gemma 3, MiniCPM-V via Ollama or MLX-VLM) + Whisper transcript | model licenses vary (Qwen mostly Apache-2.0; check size) [U] | Feasible on 16 GB with 3-7B VLM at Q4 (~4-6 GB), 1 frame per 2-5 s, batch sequentially. Do not run Whisper + VLM + diffusion simultaneously. |

### 3.3 Local AI video generation

| Model | License | Result on Apple Silicon |
|---|---|---|
| LTX-Video (original) | Apache-2.0 code [V API]; early weights OpenRAIL-type [U] | small 2B distilled variants possible, low quality |
| LTX-2 / 2.3 / 2.5 | LTX-2 Community License: free below USD 10M annual revenue, paid above; "Proprietary Free", not OSI [S] | MLX ports exist (ltx-2-mlx claims 16 GB min with int4, 32 GB+ recommended [S]); torch/ComfyUI: FP8 fails on Metal, official pipeline gives NaN/1-frame output on M1 Max 64 GB; 512x288x33f took ~7 min with unrecognizable result [V lilting.ch] |
| Wan 2.2 (14B / 5B TI2V) | Apache-2.0 code [V API]; weights Apache-2.0 [U] | 14B GGUF on M1 Max 64 GB: 832x480, 33 frames (~2 s) = 1 h 22 min [V lilting.ch]. 5B: no 16 GB data found. |
| HunyuanVideo (13B) | Tencent Hunyuan Community License: territory EXCLUDES EU, UK, South Korea (use of weights or outputs outside the territory not permitted) [S]; also user-count limits [U] | Needs 40+ GB; infeasible |

Realistic answer: NO for useful local text-to-video on 16 GB (and even 64 GB is borderline and slow). At best: experimental 2-4 s low-res LTX-2 distilled via MLX, minutes per clip, with RAM pressure; not a product feature. Offer optional cloud API plugin (user key, user consent) later, or image-to-short-motion via ffmpeg (Ken Burns/zoompan) as practical substitute.

Recommendation (section 3): LGPL-only self-built FFmpeg or external ffmpeg; own JSON timeline -> filtergraph/AVFoundation; PySceneDetect; skip Remotion unless license is purchased/clarified (consider Motion Canvas MIT or plain HTML canvas/`ffmpeg drawtext`/Skia render instead [U]); skip Kdenlive.

---------------------------------------------------------------
## 4. Audio / speech

### 4.1 ASR

| Tool | License | Latest | Apple Silicon | Notes |
|---|---|---|---|---|
| whisper.cpp | MIT [V] | v1.9.6 2026-11-23 | Metal (full GPU) + optional Core ML ANE encoder (>3x vs CPU) [V]; Q5_0 quantization [V]; Silero VAD [V] | Memory: large ~3.9 GB, medium ~2.1 GB, small ~0.85 GB [V]. C library/CLI - easiest to embed in Rust/Swift (Tauri sidecar). Best default. |
| mlx-whisper | MIT [V API: mlx-examples MIT] | mlx-examples last push 2026-04 | MLX GPU | pip; fast; fine for Python worker. Maintenance of the examples repo is slowing. |
| faster-whisper | MIT [V API] | v1.2.1 2025-10-31 (pushed 2026-11) | CTranslate2 has NO Metal; CPU-only on Mac (int8) | Slower than whisper.cpp on Mac; use only if cross-platform needed. |
| WhisperX | BSD-2-Clause [V API] | v3.8.6 2026-05-25 | Built on faster-whisper -> CPU on Mac; alignment wav2vec2 via torch (MPS partial) | Diarization requires pyannote. |
| pyannote speaker-diarization-community-1 | CC-BY-4.0 [V]; pyannote.audio code MIT [V API], 4.2.0 2026-12-03 | - | CPU default, MPS possible [U] | Gated on Hugging Face: user must accept conditions and use an HF token for the FIRST download; afterwards works fully offline from a local clone [V]. Distribution in our DMG: CC-BY needs attribution; whether we may redistribute gated weights is unclear [U] - safest is a first-run download wizard where the user accepts terms. DER VoxConverse 11.2, AMI 17.0 [V]. Whisper+diarization on 16 GB is OK sequentially. |
| Apple SpeechAnalyzer / SpeechTranscriber (macOS 26+) | system API, free | OS-bundled | on-device, ANE | Locale list is runtime-queried (`SpeechTranscriber.supportedLocales`); Uzbek NOT confirmed [U - docs page did not render]. Likely strong for English, weak/absent for Uzbek. Good for live dictation. |
| Meta Omnilingual ASR (omniASR CTC/LLM 300M-7B) | Apache-2.0 models [S] | 2025-11 launch | torch; MLX/ONNX ports [U] | 1600+ languages; Uzbek coverage and quality NOT verified [U]. Worth a Phase 2 test. |

### 4.2 Uzbek accuracy

- Stock Whisper large-v3 is poor on Uzbek: zero-shot CER 28.4 on FLEURS per the BuzzASR card (self-reported) [S]. Stock small/medium are worse.
- Fine-tunes help a lot: BuzzASR/uzbek (large-v3 fine-tune) self-reports FLEURS WER 25.64 / CER 6.6 and Common Voice 25 WER 11.84 [S, self-reported, license not checked]. Whisper-small Uz fine-tunes: FLEURS WER 47, CV11 WER 23.7 [S]. A model card warns FLEURS understates spontaneous speech: a whisper-large-v3-turbo-uzbek fine-tune got 39.6% WER on a 311-clip spontaneous benchmark vs 16.1% for a GigaAM-based model (different test sets) [S].
- Conclusion: English -> whisper large-v3-turbo / distil / small.en class (turbo ~1.6 GB; MIT per OpenAI [U]). Uzbek -> a community fine-tuned large-v3(-turbo) converted to ggml/MLX, only after license check on that exact checkpoint (many HF fine-tunes have no license or CC-BY-NC, and Common Voice data is CC0). Plan: Phase 2 bench set of ~30 min of own Uzbek audio (Latin script output matters: Whisper may output Cyrillic or Latin inconsistently).
- Mixed uz/ru/en code-switching is a known weak spot [U].

### 4.3 TTS

| Tool | License | Latest | Uzbek? | Notes |
|---|---|---|---|---|
| Piper (OHF-Voice/piper1-gpl) | GPL-3.0 [V API] (the old MIT rhasspy/piper is ARCHIVED, last push 2025-08 [V API]) | v1.9.0 2026-12-03 | No Uzbek voice found in official voices list [S, unconfirmed] | Voices carry their own dataset licenses; many NC [S]. GPL engine - run as separate process or use old MIT build. Tiny (~60 MB/voice), real-time on CPU. |
| Kokoro-82M | Apache-2.0 [V] | v1.0 (54 voices, 8 languages) [V]; repo last push 2025-08 | No (Uzbek not listed [V]) | 82M params, ~350 MB, fast on MLX/ONNX; needs espeak-ng (GPL-3.0!) for phonemization in the reference code [V mentions install; license of espeak-ng GPL-3 [U]] - red flag for bundling; misaki G2P alternative for some languages. |
| Navoiy TTS (aisha-org) | Apache-2.0 [V] | undated | YES, Uzbek, expressive, voice cloning | Built on CosyVoice2-0.5B (separate runtime + base weights), 1.88 GiB checkpoint [V]; no benchmarks claimed [V]. Heavy for 16 GB but possible on CPU/MPS (slow). Best Uzbek lead; check CosyVoice2 license (Apache-2.0 [U]). |
| Chatterbox-based Uzbek (Tohirju/chatterbox-mtl-uzbek) | MIT [S] | - | Yes | Community fine-tune; quality unverified; another fine-tune (abbos2332) has restricted weights [S]. |
| Meta MMS-TTS uzb-script_cyrillic | CC-BY-NC-4.0 [S] | - | Yes, Cyrillic only | NON-COMMERCIAL - red flag. |
| Coqui XTTS-v2 | CPML (non-commercial) [S] | project defunct | no Uzbek | Avoid. |
| Apple AVSpeechSynthesizer | system API | OS-bundled | Uzbek system voice: NOT confirmed [U] (macOS has many languages but Uzbek not known) | Free, offline, zero size; excellent for English. Query `AVSpeechSynthesisVoice.speechVoices()` at runtime. |

Recommendation TTS: English = Apple AVSpeechSynthesizer default + Kokoro (Apache) optional (avoid espeak-ng bundling or run via ONNX with permissive G2P). Uzbek = Navoiy TTS (opt-in, heavy download) or Chatterbox-uz; label "experimental". Never ship MMS/XTTS.

### 4.4 Noise reduction / audio editing

| Tool | License | Latest | Notes |
|---|---|---|---|
| DeepFilterNet (DF3) | MIT OR Apache-2.0 for code and weights [V] | v0.5.6 2023-08; repo pushed 2026-11 [V API] | Rust `libdf`/`deep-filter` binary, macOS supported [V]; real-time on CPU; best quality OSS denoiser for speech. Good fit for Rust core. |
| RNNoise | BSD-3-Clause [V API] | v0.2 2024-04; pushed 2025-02 | Tiny C lib, lower quality; ffmpeg has `arnndn` filter (uses RNNoise models) - already in LGPL build. |
| ffmpeg afftdn / arnndn | in FFmpeg | - | Zero extra dependency, decent. |
| Audacity | GPL-2.0+ [U] | - | Use only as user-installed external app (open file via `open -a`); do not embed. Audacity lacks a stable CLI; scripting via mod-script-pipe, fragile. |

---------------------------------------------------------------
## 5. Subtitles

| Tool | License | Latest | Notes |
|---|---|---|---|
| SubtitleEdit | MIT [V] | v5.4.0 2026-11-06 [V API] | v5 now has macOS (Apple Silicon + Intel, signed/notarized .dmg since 5.2.0, bundles libmpv + ffmpeg) and Linux builds [V]. No CLI documented [V]. Usable as an optional external editor app; MIT code could be read for format conversion logic (many formats), but it is C#/.NET -> do not port wholesale. |
| libass | ISC [V API] | 0.17.5 2026-06-24 [V API] | Burn-in via ffmpeg `subtitles`/`ass` filter (needs `--enable-libass` in our LGPL build). Permissive; needs fonts (fontconfig/CoreText). |
| Parsing libs | Rust: `subtp`, `srtparse`, `ass_parser` crates [U]; Python: `pysubs2` (MIT) [U], `srt` (MIT) [U], `webvtt-py` (MIT) [U]; TS: `subsrt-ts`, `@plussub/srt-vtt-parser`, `ass-compiler` [U] | - | Package names from memory; verify license/maintenance in Phase 2. Pragmatic: pysubs2 in the Python worker (SRT/VTT/ASS/SSA/MicroDVD, MIT) and a tiny own SRT/VTT parser in TS for UI. |

Recommendation: store canonical cue list as JSON {start,end,text,style}; import/export via pysubs2; render ASS -> burn-in with ffmpeg+libass; word-level timestamps from whisper.cpp (`-ml 1` / `--max-len`) or WhisperX alignment.

---------------------------------------------------------------
## 6. 3D - Blender

- Headless: `blender -b file.blend -P script.py -- args` (documented standard CLI) [U-from memory, verify]. Apple Silicon native build, Metal Cycles/EEVEE; Blender app ~350-450 MB download [U]; Python bundled.
- License: Blender is GPL (GitHub shows NOASSERTION because of mixed licenses [V API]). Blender FAQ: .blend outputs/renders are program output owned by the user [S]; scripts using the bpy API must be GPL if shared/published [S: blender.org FAQ]. Running Blender as a separate process from HAMZA (not linked, not bundled in our DMG - user downloads/installs Blender or we download it at runtime) keeps HAMZA's own code outside the GPL; community consensus, not a legal ruling [S].
- Our bpy scripts shipped with HAMZA should be licensed GPL-compatible (or generated at runtime and kept separate). Simplest: ship scripts under GPL-3 in a separate directory, or AGPL/MIT-compatible? Use GPL to be safe.
- 16 GB: Blender itself is OK for modest scenes; Cycles on M1 Pro GPU shares RAM with everything else. Do not run alongside diffusion model.
- Recommendation: optional "Blender plugin" - detect /Applications/Blender.app; run `-b -P` with JSON in/out; do not bundle.

---------------------------------------------------------------
## 7. Recommendation summary (what to build on)

1. Image: mflux/diffusers (permissive) + ComfyUI child process for advanced; models Z-Image-Turbo + FLUX.2 klein 4B + SDXL. No Flux dev / klein 9B / SD3.5 in default catalog.
2. Utility: Apple Vision (OCR + foreground mask), rembg/BiRefNet fallback, Tesseract for Uzbek OCR, Real-ESRGAN weights (BSD) via own conversion.
3. GIF: ffmpeg palettegen/paletteuse. No gifski bundling.
4. Video: self-built LGPL FFmpeg (VideoToolbox) or external ffmpeg; own timeline JSON; PySceneDetect; VLM keyframe sampling. No Remotion/Kdenlive for now.
5. Speech: whisper.cpp (Metal + optional Core ML) as default ASR; Uzbek via fine-tuned checkpoint (license-checked); optional pyannote diarization via user-accepted HF token; Apple SpeechAnalyzer for English live/dictation.
6. TTS: Apple AVSpeech (+Kokoro for English), Navoiy TTS for Uzbek (experimental).
7. Denoise: DeepFilterNet (Rust) or ffmpeg arnndn.
8. Subs: pysubs2 + libass burn-in; SubtitleEdit as optional external editor.
9. 3D: external Blender via `-b -P`.

## 8. NOT feasible on 16 GB (with realistic usability)

- Qwen-Image 20B, FLUX.2 [dev] 32B, HunyuanVideo 13B, Wan 2.2 14B: not practical (Wan 14B = 83 min for 2 s on a 64 GB M1 Max [V]).
- Any text-to-video product feature (LTX-2 on M1 gave unusable output at 7 min per 1 s clip even with 64 GB [V]).
- Running diffusion + Whisper large + VLM + Ollama LLM concurrently: swap storm. Needs a job scheduler/GPU-memory lock (one heavy model resident at a time).
- fp8 checkpoints on MPS (Float8_e4m3fn unsupported) [V]; use GGUF/MLX quantizations.
- 1536+ px native generation; use 1024 + tiled upscaling.

## 9. Risks / unknowns

- Licensing red flags: Flux.1 dev / Flux.2 dev / Klein 9B (NC); Stability Community (USD 1M cap); LTX-2 (USD 10M cap, not OSI); HunyuanVideo (EU/UK/KR excluded); Remotion (>3 people = paid; contractors count in v5; unclear for redistribution); gifski (AGPL); Piper new repo (GPL-3), espeak-ng (GPL) behind Kokoro; MMS-TTS (CC-BY-NC); XTTS (CPML); Homebrew ffmpeg (GPL); Upscayl/HiPixel (AGPL). Many HF community fine-tunes (Uzbek ASR/TTS) have unclear/no license.
- Open-source != allowed to redistribute: gated models (pyannote, Flux) require per-user acceptance - use first-run download with user consent instead of bundling.
- No first-hand Mac benchmarks done by me; every speed number above is a proxy or anecdote. Phase 2 must benchmark on the real M1 Pro 16 GB (image 1024 px, whisper turbo on 10 min audio, VLM keyframes).
- Not verified: Apple Speech/Vision/AVSpeech Uzbek support (runtime query needed on macOS 27); Omnilingual ASR Uzbek quality; Wan 2.2 5B on 16 GB; SDXL/OpenRAIL exact text; Tesseract/Audacity/CosyVoice2 licenses (from memory); parsing-library maintenance; exact FFmpeg build flags for an LGPL build with VideoToolbox + libass.
- Dates: GitHub "pushed_at" includes non-release commits; mlx-examples/whisper maintenance may be slowing; DeepFilterNet last tagged release is 2023 (repo still has commits 2026-11).
- Legal: patents (H.264/HEVC/AAC) and GPL boundaries are not legal advice; get counsel before commercial release.
- Remotion v5 terms may change; check https://www.remotion.dev/docs/license/pricing before committing.

## 10. Sources (opened via fetch or search; [V] fetched page, [S] search result only)

[V] https://raw.githubusercontent.com/remotion-dev/remotion/main/LICENSE.md
[V] https://raw.githubusercontent.com/ImageOptim/gifski/main/README.md
[V] https://raw.githubusercontent.com/ImageOptim/gifski/main/LICENSE
[V] https://huggingface.co/black-forest-labs/FLUX.1-schnell
[V] https://huggingface.co/black-forest-labs/FLUX.1-dev
[V] https://huggingface.co/black-forest-labs/FLUX.2-klein-4B
[V] https://huggingface.co/Qwen/Qwen-Image
[V] https://ffmpeg.org/legal.html
[V] https://lilting.ch/en/articles/ltx2-wan22-mac-local-video-gen
[V] https://github.com/filipstrand/mflux
[V] https://github.com/Rikorose/DeepFilterNet
[V] https://huggingface.co/hexgrad/Kokoro-82M
[V] https://huggingface.co/aisha-org/navoiy-tts
[V] https://huggingface.co/pyannote/speaker-diarization-community-1
[V] https://github.com/ggml-org/whisper.cpp
[V] https://github.com/SubtitleEdit/subtitleedit
[V] https://github.com/Acly/krita-ai-diffusion
[V] https://github.com/ml-explore/mlx-examples/tree/main/whisper
[V] GitHub REST API (repos/*, releases/latest) for: ComfyUI, krita-ai-diffusion, flux, Qwen-Image, mlx-examples, DiffusionKit, ml-stable-diffusion, rembg, BiRefNet, Real-ESRGAN, gifski, gifsicle, remotion, PySceneDetect, faster-whisper, whisperX, whisper.cpp, piper (archived), piper1-gpl, kokoro, DeepFilterNet, rnnoise, subtitleedit, libass, LTX-Video, Wan2.2, HunyuanVideo, blender, kdenlive, mlt, pyannote-audio, diffusers, stable-diffusion.cpp
[V] local: `ffmpeg -version` / `-buildconf` on this Mac
[S] https://huggingface.co/ModelsLab/FLUX.2-klein-9B/blob/main/LICENSE.md (Klein 9B NC)
[S] https://huggingface.co/BuzzASR/uzbek
[S] https://huggingface.co/rustam1221/uzbek-asr-gigaam
[S] https://huggingface.co/facebook/mms-tts-uzb-script_cyrillic
[S] https://huggingface.co/Tohirju/chatterbox-mtl-uzbek
[S] https://github.com/dgrauet/ltx-2-mlx
[S] https://static.lightricks.com/legal/ltx-2-open-weights-license-0.X.pdf
[S] https://huggingface.co/tencent/HunyuanVideo/commit/a4ed25a99d7eb9cf21e12f5fd8052d266f2105fc
[S] https://stability.ai/license
[S] https://huggingface.co/TONGYI-MAI/Z-Image-Turbo
[S] https://www.remotion.dev/docs/license/pricing and https://remotion.dev/docs/5-0-migration
[S] https://www.blender.org/support/faq/
[S] https://huggingface.co/rhasspy/piper-voices
[S] https://huggingface.co/facebook/omniASR-LLM-3B/blob/main/README.md
[S] https://developer.apple.com/documentation/speech/speechtranscriber (page did not render; content from memory)
[S] https://alternativeto.net/software/real-esrgan/ and https://awesome.ecosyste.ms/projects/github.com%2Fkhou%2Fupscaler
[S] https://github.com/leejet/stable-diffusion.cpp/issues/1030 ; https://mail.mybyways.com/blog/using-flux1-in-gguf-format-on-macos
