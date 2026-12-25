# Performance Strategy

Reference hardware: MacBook Pro M1 Pro, 16 GB, macOS 27.2.1 (see ENVIRONMENT_REPORT). Swap was
already 2.7 GB at idle desktop load, so **memory is the binding constraint**.

## 1. Budgets (targets to verify with benchmarks — none measured yet)

| Metric | Target |
|---|---|
| Cold start to interactive window | ≤ 1.5 s |
| Idle RAM (core + WebView, no workers) | ≤ 250 MB |
| UI frame time during background jobs | 60 fps, no main-thread task > 50 ms |
| Time to first token (cloud) | provider latency + ≤ 100 ms HAMZA overhead |
| Cancellation | job stops ≤ 1 s (worker SIGTERM), ≤ 5 s hard kill |
| Storage scan (home dir, warm cache) | ≥ 50k entries/s with parallel walker |
| Incremental file/code re-index | proportional to changed files only |
| Voice: end of speech → first audio reply | ≤ 1.5 s with cloud LLM; measured separately for local |

## 2. Memory policy

- **Heavy-model lock**: only one of {diffusion model, Whisper medium/large, VLM, local LLM ≥ 4B}
  resident at a time. Others queue with a visible "waiting for memory" status.
- **Pre-flight check** before heavy jobs: read memory pressure + swap (host_statistics / sysctl),
  free disk, model size → choose model size/resolution or recommend a smaller workflow.
- Workers are started on demand and exit after idle timeout (default 60 s; models unloaded).
- Ollama: request `keep_alive` short; unload before starting diffusion/whisper jobs.
- Quantized models only (GGUF Q4/Q5, MLX 4-bit); no fp8 on MPS.
- Image generation default 1024 px; larger via tiled upscaling.

## 3. CPU / IO

- Rust async (tokio) for IO; rayon / jwalk for parallel directory walks with per-job thread caps
  so the UI and other jobs stay responsive.
- Scanner: no symlink following, `(dev, inode)` dedupe, skip protected/unauthorized paths early,
  stream partial results to UI.
- FFmpeg: hardware VideoToolbox encode/decode when available; cap concurrent ffmpeg processes to 1–2.
- SQLite: WAL, prepared statements, FTS5 for text, indexes reviewed per migration; writes batched.

## 4. UI

- Virtualized lists everywhere (files, logs, transcript, audit).
- Streaming tokens rendered with batching (one paint per animation frame).
- Debounced search (150–250 ms), lazy routes, code-split heavy studios (timeline, subtitle editor).
- Animations: transform/opacity only; `prefers-reduced-motion` respected; voice orb animated from
  real audio levels on a requestAnimationFrame loop throttled when hidden.

## 5. Cost (API) efficiency

Local preprocessing (scene detection, OCR, transcription) before any cloud call; keyframes, not
all frames; prompt caching where provider supports it; context compaction; response dedupe cache
keyed by (model, prompt hash) for idempotent tasks; per-task budgets with user-visible cost.

## 6. Benchmarks

`tests/performance/` holds a benchmark runner that records: git SHA, hardware model, macOS
version, RAM, metric, value, date. Results appended to `docs/BENCHMARKS.md` (created with the first
real measurement). Metrics: startup, idle RAM, scan speed, index speed, TTFT, voice latency, render
time per minute of video, video analysis time per minute, cancellation latency, UI frame drops.
No number is reported in docs unless measured on recorded hardware.
