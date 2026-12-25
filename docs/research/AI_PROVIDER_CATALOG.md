# HAMZA AI Provider Catalog

Research date: 2026-12-07. Author: research subagent.
Evidence tags: [V] = official page opened today; [S] = search snippet only; [K] = memory, unverified (re-check before relying on it).
Prices are quoted only when [V] and always with a link to the official page. Prices and model names change fast: HAMZA must refresh them at runtime or let the user override them (see section 5).

Note on tooling: the page-fetch tool returns a model-generated summary of each page, not raw HTML. [V] therefore means "summary of the opened official page", and a few summaries contained caveats about inconsistent doc examples (flagged below).

---

## 1. Summary and recommended first adapters

Conclusions:

1. Build the `Provider` trait around three wire protocols, not around vendors: (a) Anthropic Messages, (b) OpenAI-compatible Chat Completions (plus Responses where needed), (c) Gemini native GenerateContent. Almost every provider and every local runtime below speaks (b). Provider-specific differences live in a small "quirks" table (cache usage field location, unsupported params, model id format).
2. Recommended adapter order:
   1. Ollama (local, no key; `/v1` OpenAI-compatible and native API) and generic "OpenAI-compatible endpoint" (covers LM Studio, llama.cpp server, vLLM, Groq, Cerebras, Together, Fireworks, xAI, Mistral, DeepSeek, HF router, Perplexity-like). This is the cheapest way to cover about 10 targets.
   2. Anthropic (native Messages; richest `/v1/models` capability metadata; explicit cache fields).
   3. OpenAI (Responses API for GPT-6.x; Chat Completions for compatibility).
   4. Gemini (native; large context, video/audio, Live API, image gen; Uzbek is the only language-specific signal found).
   5. OpenRouter (one key for hundreds of models; machine-readable pricing; OAuth PKCE for user-owned keys; usage/cost accounting in every response).
   6. DeepSeek, Groq, Cerebras, Mistral, xAI, Together, Fireworks, Cohere, HF router, Perplexity as profiles of the OpenAI-compatible adapter or small dedicated adapters.
3. `genai` (Rust) is viable as the FIRST adapter but must not leak into HAMZA's core types: it does not yet report Gemini cached tokens ("N/A for now") and has no Cerebras/HF/Perplexity/LM Studio adapter (reachable only via custom OpenAI-compatible `genai_N` namespace). HAMZA must show cached tokens, so keep a thin raw-usage pass-through or write native Anthropic/Gemini usage parsing yourself.
4. Do NOT build any "log in with ChatGPT / Claude subscription" feature. Anthropic states in writing that third-party developers may not offer Claude.ai login or route requests through Free/Pro/Max/Ultra credentials, and may not collect or intermediate Claude.ai credentials [V]. Only API keys (or OpenRouter OAuth PKCE, which yields a user-owned OpenRouter API key [V]) are safe.
5. Red flags: version churn is extreme (new model families every few weeks; some doc pages contradict themselves), so hard-coded model lists will rot. Use runtime model discovery plus a user-editable registry.

---

## 2. Provider table

Base URLs marked [K] must be re-verified before shipping. "Models list" = public/authenticated endpoint usable for runtime refresh. "Machine-readable pricing" = official endpoint returning prices.

| Provider | API style | Base URL | Auth | Models list endpoint | Machine-readable official pricing | genai support (README, [V]) |
|---|---|---|---|---|---|---|
| Anthropic | Native Messages API (also an OpenAI-SDK compat layer exists [K]) | `https://api.anthropic.com` (`/v1/models` shown in docs [V]) | API key, `Authorization: Bearer` shown in docs example [V] (`x-api-key` historically [K]); `anthropic-version` header | `GET /v1/models` with `capabilities`, `max_input_tokens`, `max_tokens`, `lifecycle`, `retires_at` [V] | No (pricing page only) | Native `anthropic` adapter (own mapping column; cached/cache_creation supported) |
| Google Gemini | Native GenerateContent / Interactions API; OpenAI-compat layer | Compat: `https://generativelanguage.googleapis.com/v1beta/openai/` [V]; native base [K] `.../v1beta` | API key (Bearer on compat layer) [V]; OAuth for third-party apps not verified | `GET /models` on compat layer [V]; native `models.list` [K] | No (pricing page only) | Native `gemini` (+ `gemini_ix`, `vertex`); cached tokens "N/A for now" |
| OpenAI | Responses API (primary) + Chat Completions [K] | `https://api.openai.com/v1` [K] | API key. Docs auth page returned 404; no official third-party OAuth found [not verified] | `GET /v1/models` [K] (no prices) | No | `openai` and `openai_resp` (routes `gpt-5-*`, `gpt-6-*` to Responses) |
| OpenRouter | OpenAI-compatible (Chat Completions + Responses) | `https://openrouter.ai/api/v1` | API key; OAuth PKCE for third-party apps (user gets own key) [V] | `GET /api/v1/models`, public, filterable by `supported_parameters`, `input_modalities`, `output_modalities`, `context` [V] | YES: `pricing` object (USD per token as strings; `input_cache_read` seen) [V] | `open_router` adapter |
| DeepSeek | OpenAI format + Anthropic format | `https://api.deepseek.com` and `https://api.deepseek.com/anthropic` [V] | API key | Not documented on opened page [V]; `/models` [K] | No | `deepseek` (OpenAI-compatible layer) |
| Mistral | Own API (OpenAI-like) | `https://api.mistral.ai/v1` [K] (docs page gave only paths) | API key (header not stated on page) | `GET /v1/models` ("List Models" endpoint exists [V]) | No | Namespace only (`mistral::...`) |
| Groq | OpenAI-compatible | `https://api.groq.com/openai/v1` [V] | API key | `GET https://api.groq.com/openai/v1/models` [V] | No | `groq` (usage under `x_groq.usage`) |
| Cerebras | OpenAI-compatible | `https://api.cerebras.ai/v1` [V] | API key | `/v1/models` [K] | No | Not in README adapter list: use custom `genai_N` |
| Together AI | OpenAI-compatible | `https://api.together.ai/v1` (US-only: `https://us-api.together.ai/v1`, 1.25x rates) [V] | API key (Bearer) | `GET /v1/models` [V] | No | `together` |
| Fireworks AI | OpenAI-compatible (+ Anthropic SDK mentioned) | `https://api.fireworks.ai/inference/v1` [V] | API key | Not described on opened page; use fireworks.ai/models [V] | No | `fireworks` (note: genai routes by names containing `fireworks`) |
| Cohere | Native Chat API + OpenAI compat layer | Compat: `https://api.cohere.ai/compatibility/v1` (one example uses `api.cohere.com`; verify) [V] | API key | Native models endpoint [K] | No | `cohere` (native) |
| Hugging Face Inference Providers | OpenAI-compatible router (+ native clients for image etc.) | `https://router.huggingface.co/v1` [V] | HF fine-grained token with "Make calls to Inference Providers" [V] | `GET /v1/models` returns per-provider pricing (incl. prompt-cache prices), context, max output, supported params, latency, throughput [V] | YES (via `/v1/models`) | Not in README list: custom `genai_N` |
| Perplexity | Agent API (`/v1/agent`, Responses-like) + Search API; Sonar | `https://api.perplexity.ai/v1/agent` [V] | API key [K] | Not verified | No | Not in README list |
| xAI (Grok) | OpenAI-compatible Responses API (+ chat completions [K]) | `https://api.x.ai/v1` [V] | Bearer API key [V] | Not on opened page; `/v1/models` [K] | No (page lists prices in docs HTML) | `xai` |
| Ollama (local + cloud) | OpenAI-compat + native API | `http://localhost:11434/v1/`; cloud `https://ollama.com/v1` [V] | None locally (key ignored); `OLLAMA_API_KEY` for cloud [V] | `/v1/models` [V]; `/api/show` for per-model reasoning options [V] | n/a | `ollama`, `ollama_cloud` |
| LM Studio | OpenAI-compat (+ Responses) | `http://localhost:1234/v1` [V] | None | `GET /v1/models` [V] | n/a | No dedicated adapter: custom `genai_N` |
| llama.cpp server | OpenAI-compat | Page says default `127.0.0.1:9931` [V] (my memory says 8080 [K]: verify, version dependent) | Optional API key [K] | `/v1/models` with `multimodal` capability flag [V] | n/a | No dedicated adapter: custom `genai_N` |
| vLLM | OpenAI-compat server | user-defined | optional | `/v1/models` [K] | n/a | custom `genai_N` |
| MLX servers (`mlx_lm.server`, oMLX) | OpenAI-compat [K] | user-defined | none | [K] | n/a | `omlx` adapter exists in genai README list [V]; `mlx_lm.server` page did not document endpoints [V] |

Other notable providers seen (not researched in depth): Z.AI (GLM), Moonshot/Kimi, MiniMax, Nebius, Alibaba/Qwen Cloud, Amazon Bedrock, Vertex AI, GitHub Copilot (all appear in the genai adapter list [V]); NVIDIA models appear in Perplexity's list [V]. Not recommended as first targets.

---

## 3. Per-provider notes

### Anthropic
- Current lineup [V, https://platform.claude.com/docs/en/models/overview]: `claude-fable-5-2`, `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`. All: text+image input, text output, tool use, 1M context, 128K max output, adaptive thinking. Mythos 5.x is limited availability (verification programs only).
- Pricing [V, https://platform.claude.com/docs/en/about-claude/pricing]: Haiku 5.5 from $0.10 in / $0.50 out per MTok (prompts up to 100k; higher above 100k), Sonnet 5.5 $2/$10, Opus 5.5 $4/$20, Fable 5.2 $8/$40. Batch API 50% off. Cache write 1.25x (5m) or 2x (1h); cache read 0.1x on most models, 0.05x on Opus 5.5/Sonnet 5.5, 0.025x on Fable 5.x. New tokenizer (4.7+) yields about 30% more tokens for the same text [V].
- No free tier; minimum credit purchase $5 [V].
- Capabilities not in the lineup table (audio in/out, realtime voice, image generation, native video input): none documented on the opened page; treat as unsupported [V by absence only]. Server tools: web search ($10 per 1,000 searches), code execution, web fetch [V].
- Models API exposes `capabilities` (thinking types, effort levels, image_input, pdf_input, structured_outputs, server_tools, citations, batch, context_management) [V]: ideal for the capability registry.
- Caching: `cache_control: {"type":"ephemeral"}` (optional `ttl: "1h"`), top-level automatic caching or up to 4 explicit breakpoints; min cacheable 512 tokens for the 5.x models [V].
- Auth/ToS [V, https://code.claude.com/docs/en/legal-and-compliance]: developers building products must use API key auth via Claude Console or supported cloud provider; Anthropic "does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials"; developers may not collect/store/intermediate Claude.ai credentials. Customer-provisioned own API keys are fine if billed to the key owner. So a desktop app where the user pastes their own API key is the supported path.
- Data: API inputs/outputs not used for training by default; deleted within 30 days; ZDR available with configured keys, but Fable/Mythos 5.x require 30-day retention [S, via privacy.claude.com and platform.claude.com/docs/en/build-with-claude/api-and-data-retention].
- Uzbek: no provider documentation found [not verified].

### Google Gemini
- Model page [V, https://aistudio.google.com/docs/models; ai.google.dev redirects here]: Gemini 4 family `gemini-4-carbon` (strongest reasoning), `gemini-4-neon`, `gemini-4-hydrogen` (fast, everyday coding/agents): each 1M context, text/image/audio/video/documents input. `gemini-4-live` (Live API, 128K), `gemini-4-live-translate` (speech-to-speech translation, 70+ languages). Gemini 3.x stable: `gemini-3.8-flash`, `gemini-3.6-flash`, `gemini-3.5-flash-lite`, `gemini-3.1-flash-lite`. TTS: `gemini-3.8-flash-tts` (130 languages), `gemini-3.8-flash-lite-tts` (101). STT: `gemini-3.5-transcribe` (diarization, word timestamps). Image gen/edit: `gemini-3.1-flash-image`, `gemini-3.1-flash-lite-image`, `gemini-3-pro-image`, `gemini-nano-banana-2.1`. Video generation: `gemini-omni-1.2-flash` (up to 15 s with native audio). Interactive world model `genie-4`. Deprecated: `gemini-2.5-flash` and `gemini-2.5-pro` redirect to newer models; `gemini-4-argon` routes to Carbon.
- The page does not give per-model thinking or tool-calling support [V]; check each model page or the models endpoint.
- Compat layer [V, https://aistudio.google.com/docs/openai]: chat completions with streaming, function calling, image/audio input, structured output; images; embeddings; batch. Video generation not via `/v1/videos`. The page itself had inconsistent examples; confirm model ids with `models.list`.
- Caching [V, https://aistudio.google.com/docs/caching]: implicit caching on by default for 2.5+; explicit caching for Gemini 3/2.5 only (Gemini 4 and Interactions API: implicit only). Min input 4,096 tokens (Gemini 3/4), 2,048 (2.5). Discount on cached input: 95% for Gemini 4, 90% for 3.8/3.6 Flash. Usage field: `usageMetadata.cachedContentTokenCount` (REST) or `usage_metadata.cached_content_token_count`; Interactions API: `usage.total_cached_tokens`.
- Tiers/limits [V, https://aistudio.google.com/docs/billing]: free tier then Tier 1 (billing linked, $250/month cap), Tier 2 ($100 paid + 3 days, $2,000 cap), Tier 3 ($1,000 + 30 days). Per billing account, not per project. Paid usage is described as "not used to improve Google products"; the free-tier data policy is NOT stated on that page. A desktop app whose users use free-tier keys may have their prompts used for product improvement [uncertain: confirm in Gemini API Terms, `/docs/terms#data-use-paid`].
- Uzbek: Gemini consumer app added Uzbek in Nov 2025 per news [S: kun.uz, daryo.uz]; this is not API documentation.
- OAuth for third-party apps: not verified. Use API keys.

### OpenAI
- Models [V, https://developers.openai.com/api/docs/models]: `gpt-6.2-astra` (flagship, $8/$40 per MTok), `gpt-6.2-sol` ($2/$10), `gpt-6.1-terra` ($1/$5), `gpt-6-luna` ($0.10/$0.50, cheapest). All: text+image input, text output, 1.05M context, 128K max output, tools (functions, web search, file search, computer use), reasoning levels low..max (Terra/Luna also "none"). Knowledge cutoffs May-Jun 2026.
- Voice/audio/image [V]: realtime voice GPT-Live-1.1 (full-duplex multilingual), GPT-Realtime-2.1 (+ mini), GPT-Realtime-Translate, transcription GPT-Transcribe / GPT-Live-Transcribe / GPT-Realtime-Whisper, image generation GPT-Image-2.6 Sunburst/Flare and 2.5 variants. The page gives no ids or prices for these; read the individual model pages.
- Perplexity docs mention OpenAI shutting down `gpt-5`, `gpt-5-mini`, `gpt-5-nano` on 2026-12-11 [V, secondary]: HAMZA must handle model retirement.
- Caching [V, https://developers.openai.com/api/docs/guides/prompt-caching]: on by default. GPT-5.6+: implicit or explicit breakpoints (`prompt_cache_breakpoint`), min 1,024 visible tokens, TTL 30m (default, 1.25x write) or 12h (Responses only, 2.5x write). Earlier models: implicit only, `prompt_cache_retention` `in_memory` or `24h`. Usage (Responses API): `usage.input_tokens_details.cached_tokens`; for 5.6+ also `input_tokens_details.cache_write_tokens` and `cache_write_tokens_details.{ttl_30m_tokens, ttl_12h_tokens}`. On earlier models `cached_tokens` excludes hidden system tokens and is rounded down to a multiple of 128. Chat Completions equivalent `prompt_tokens_details.cached_tokens` [K; not shown on the opened page].
- Data [S]: API data not used for training unless opted in; abuse-monitoring logs retained up to 30 days; Responses API application state 30 days when `store` is true; ZDR requires approval.
- Third-party OAuth: not found; the authentication doc URL returned 404. ChatGPT consumer plans are not API access (per task brief).

### OpenRouter
- `GET /api/v1/models` public [V, https://openrouter.ai/docs/api-reference/list-available-models]: `id`, `canonical_slug`, `name`, `pricing` (strings in USD per token; "-1" dynamic routers, "0" free), filters for `supported_parameters` (e.g. `tools`, `structured_outputs`), `input_modalities`, `output_modalities`, `context`. Per-endpoint records have `context_length`. Full schema not visible on the page.
- OAuth PKCE [V, https://openrouter.ai/docs/guides/overview/auth/oauth]: redirect to `https://openrouter.ai/auth` with `code_challenge` (S256), exchange at `POST https://openrouter.ai/api/v1/auth/keys` and receive a user-owned API key (store in OS keychain). Headless flow supported (no callback URL). This is the only official "login" style flow found that is compatible with a desktop app.
- Usage accounting [V, https://openrouter.ai/docs/guides/guides/usage-accounting]: always included. Chat Completions: `usage.prompt_tokens_details.cached_tokens`, `.cache_write_tokens`, `.audio_tokens`, `completion_tokens_details.reasoning_tokens`, `cost` (credits), `cost_details.upstream_inference_cost`. Responses API: `input_tokens_details.cached_tokens` etc. Cost is returned per call: HAMZA can display real cost without its own price table when routing through OpenRouter.
- Data [V, https://openrouter.ai/docs/guides/features/zdr]: three tiers (ZDR, Safety Retention, Retention and Training) per endpoint; `provider.zdr: true` per request; if policy unclear, assumed to retain and train. All traffic screened for CSAM from 2026-10-27; Google models on Vertex require Safety Retention (flagged prompts up to 90 days) from 2026-10-18.
- OpenRouter is a middleman: adds a third party to the data path. State this in the UI for confidential tasks.

### DeepSeek
- [V, https://api-docs.deepseek.com/ and /quick_start/pricing/]: models `deepseek-flash` (DeepSeek-V4.1-Flash-1017; supports vision) and `deepseek-v4-pro` (V4-Pro-0813; no vision). 1M context, up to 384K output, thinking and non-thinking, JSON output, tool calls, Responses API, Anthropic API, FIM (non-thinking, beta). Legacy names `deepseek-v4-flash` still accepted but retired (billed at Flash price). Concurrency limits 2,500 (flash) and 500 (pro), 429 on excess; no RPM/TPM style limits [V, /quick_start/rate_limit].
- Pricing has peak/off-peak tiers (peak 01:00-04:00 and 06:00-10:00 UTC Mon-Fri) and distinct cache-hit vs cache-miss rates: see https://api-docs.deepseek.com/quick_start/pricing/. HAMZA's cost model must support time-of-day pricing and cache-hit price, or show "estimate" only. (Example quoted: flash off-peak cache-miss input $0.15, output $0.6 per MTok [V]; do not hard-code.)
- Caching [V, https://api-docs.deepseek.com/guides/kv_cache]: automatic disk cache, best effort. Usage: `prompt_cache_hit_tokens`, `prompt_cache_miss_tokens`.
- Data/privacy terms and server location were not verified on any opened page. Treat as non-confidential [uncertain; check DeepSeek privacy policy before recommending for private data].

### Mistral
- Models page [V, https://docs.mistral.ai/getting-started/models/models_overview/]: Mistral Large 4, Mistral Small 4 (instruct+reasoning+coding), Ministral 3 (14B/8B/3B, vision), Magistral Small/Medium (reasoning), OCR 4.1, Voxtral family (transcription incl. realtime, Voxtral Mini TTS 3 with voice cloning, 35+ languages; Voxtral Small audio input), embeddings, moderation. Page lists no context windows for most and no API ids for current models.
- Chat endpoint `POST /v1/chat/completions`, `GET /v1/models` exist [V]; base URL not stated on the opened pages [K: `https://api.mistral.ai/v1`]. Usage includes `prompt_tokens_details.cached_tokens` and `prompt_audio_seconds` [V].
- genai: reachable only via the `mistral::` namespace [V].
- Voice cloning in Voxtral TTS: HAMZA must follow the user's rule (own voice or consented voices only).

### Groq
- [V, https://console.groq.com/docs/models]: production `openai/gpt-oss-120b` (~500 tok/s, 131,072 ctx, $0.33/$0.71 per MTok), `openai/gpt-oss-20b` (~1,000 tok/s, $0.17/$0.36), `llama-3.3-70b-versatile`, `llama-3.1-8b-instant`, `whisper-large-v3` and `-turbo` (STT). Preview models (evaluation only): Qwen3.8-27B, MiniMax M2.7, Orpheus TTS, Prompt Guard etc. Do not rely on preview models in production [V].
- Limits [V, https://console.groq.com/docs/rate-limits]: per organization; RPM, RPD, TPM, TPD, audio seconds per hour/day, ITPM/OTPM; cached tokens do not count; headers `x-ratelimit-*` and `retry-after` on 429. HAMZA should parse these headers.
- Fast, cheap: good for fast system tasks (classification, routing, titles) and STT.

### Cerebras
- [V, https://inference-docs.cerebras.ai/models/overview]: shared inference currently lists `gpt-oss-120b` (~3,000 tok/s, 65k free / 131k paid context) and `qwen-3.8-27b` (~1,850 tok/s, 64k/128k). Compat notes [V, /resources/openai]: only `n: 1`; images only as base64 data URIs; `gpt-oss-120b` rejects `tools` + `response_format` together; `reasoning_format` and `clear_thinking` are Cerebras-specific. Other model names appear in the compat page (`kimi-k3`, `kimi-k2.7-code`, Gemma 4 dedicated): availability tiers vary.
- Very small public catalog: treat as optional speed provider.

### Together AI
- [V, https://docs.together.ai/docs/serverless-models; /docs/openai-api-compatibility]: categories chat, vision, image, video, audio. Example ids (namespaced `org/model`): `deepseek-ai/DeepSeek-V4.1-Flash` (1M ctx), `zai-org/GLM-5.3`, `moonshotai/Kimi-K3`, `Qwen/Qwen3.5-9B`; image `black-forest-labs/FLUX.2-pro`, `openai/gpt-image-2`; video `google/veo-3.1`, `ByteDance/Seedance-2.0`; audio TTS `cartesia/sonic-3`, STT `openai/whisper-large-v3`. OpenAI-style ids like `gpt-4o` return 404.
- Cached-token usage location varies by model: `usage.prompt_tokens_details.cached_tokens` (reasoning models) or top-level `usage.cached_tokens` (some non-reasoning models). HAMZA must check both [V].
- US-only endpoint costs 1.25x [V].

### Fireworks AI
- [V, https://docs.fireworks.ai/tools-sdks/openai-compatibility]: base `https://api.fireworks.ai/inference/v1`; ids like `accounts/fireworks/models/<name>`; chat and completions shown. No models-list endpoint documented on the opened page. Catalog: "100+ text, vision, audio, image, and embedding models" [V]. Capabilities per model not verified.

### Cohere
- [V, https://docs.cohere.com/docs/models]: `command-a-plus-05-2026` (128k ctx, 64k out, vision, reasoning), `command-a-03-2025` (256k, tool use), `command-a-reasoning-08-2025` (256k), `command-a-vision-07-2025`, `command-a-translate-08-2025` (8k, translation specialist), older `command-r*`.
- Compat API [V, https://docs.cohere.com/docs/compatibility-api]: `https://api.cohere.ai/compatibility/v1` (chat, embeddings, audio transcriptions); `reasoning_effort` only `none`/`high`; many params unsupported (`n`, `parallel_tool_calls`, `service_tier`, `store`...). Prefer genai's native `cohere` adapter or native API for citations/documents.
- Cohere's multilingual strength was not verified for Uzbek on the opened pages.

### Hugging Face Inference Providers
- [V, https://huggingface.co/docs/inference-providers/index]: one HF token; no markup on provider rates; routing powered by OpenRouter; OpenAI-compatible chat, speech-to-text, text-to-speech and embeddings at `https://router.huggingface.co/v1`; other tasks (text-to-image, video) need HF clients. Model suffixes `:fastest`, `:cheapest`, or `:<provider>`. `GET /v1/models` returns per-provider pricing (with prompt-cache prices), context length, max output tokens, supported parameters, latency, throughput: this is machine-readable pricing and a good registry source.
- Provider-dependent request formats and data policies: data handling is per underlying provider, not documented on this page.

### Perplexity
- [V, https://docs.perplexity.ai/getting-started/models]: Agent API `POST https://api.perplexity.ai/v1/agent` (Responses-like `client.responses.create`) that can route to Anthropic, OpenAI, Google, xAI and open models by provider-prefixed ids; Search API `POST /search` (per-request billing, no model); `sonar` grounded model ($0.25 in / $2.50 out per MTok, as stated on that page). Citations appear as output items (`url`, `title`, `snippet`, `date`) with `[web:N]` markers. OpenAI compatibility not stated.
- Use case: research with citations. Not needed for v1 (HAMZA can do web search via Anthropic server tools or its own tools).

### xAI (Grok)
- [V, https://docs.grok.com/docs/models; docs.x.ai redirects here]: `grok-4.7` (500k ctx; $2.00 in / $0.50 cached / $6.00 out per MTok below 200k prompt tokens; recommended for code and chat), `grok-4.6`, `grok-4.5`, `grok-4.3` and `grok-4.20-*` (1M ctx, $1.25/$0.20/$2.50). Image `grok-imagine-image` ($0.02 per image), video `grok-imagine-video*` ($0.05/s and up), voice `grok-voice-3.0` ($0.08/min), STT, TTS ($15 per 1M chars). Base `https://api.x.ai/v1`, Responses API, stored responses kept 30 days [V, docs.grok.com/docs/api-reference]. grok-4.7 always returns `reasoning.encrypted_content` on Responses API.
- Pricing page is the models page itself; there is no separate machine-readable source.

---

## 4. Local runtimes (M1 Pro 16 GB)

| Runtime | API | Notes |
|---|---|---|
| Ollama | `http://localhost:11434/v1/`: chat completions (streaming, JSON mode, vision with base64 data URIs only, tools, `reasoning_effort`), `/v1/responses` (stateless), embeddings, `/v1/models`, audio speech/transcriptions/translations [V, https://docs.ollama.com/api/openai-compatibility]. `tool_choice` unsupported on chat completions. Cloud: `https://ollama.com/v1` with `OLLAMA_API_KEY`. | Best default local backend. Use native `/api/show` for per-model capabilities [V]. License not verified here [K: MIT]. |
| LM Studio | `http://localhost:1234/v1`: `/v1/models`, `/v1/chat/completions`, `/v1/responses`, `/v1/embeddings`, `/v1/completions` [V, https://lmstudio.ai/docs/developer/openai-compat]. | App is closed-source freeware [K]. MLX engine not mentioned on the opened page. Good for users who already have it. |
| llama.cpp server | OpenAI-compatible chat, responses, embeddings, completions, rerank; function calling; experimental multimodal; `GET /props`; `/v1/models` lists `multimodal` capability [V, https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md]. Default port reported as 9931 on that page [V; conflicts with memory of 8080, so make the port configurable and verify]. | License not seen on page [K: MIT]. Most flexible, lowest overhead. |
| vLLM | OpenAI-compatible server [K]. On Apple Silicon: "experimental support for macOS with Apple Silicon", must build from source, CPU only, FP32/FP16; Metal GPU only via community plugin `vllm-metal` (MLX backend) [V, https://docs.vllm.ai/en/latest/getting_started/installation/cpu.html]. | Not recommended for HAMZA on M1 Pro. Support only as a generic remote OpenAI-compatible endpoint (users with a Linux GPU box). |
| MLX (`mlx-lm`, `mlx_lm.server`; genai `omlx`) | `mlx-lm` is MIT [V]. The README summary did not document the server's endpoints [V]; OpenAI-compatible nature is [K]. genai lists an `omlx` adapter [V]. | Best raw speed on Apple Silicon for supported models [K]. Treat as an optional, advanced backend; verify endpoint behavior (tool calling, usage fields) before adoption. |

Local-first guidance: 16 GB unified memory limits practical models to roughly 7-14B at 4-bit plus context [K, estimate]. Always probe `/v1/models` and capability endpoints at runtime; never assume a model is installed.

---

## 5. Capability registry schema suggestion

Store as a versioned file (JSON/TOML) plus a SQLite cache. Source precedence: user override > live provider metadata (Anthropic `/v1/models`, OpenRouter `/models`, HF `/v1/models`, Ollama `/api/show`, llama.cpp `/v1/models`) > bundled snapshot > community metadata (LiteLLM JSON, see section 7) as a fallback only.

```
provider: { id, display_name, protocol (anthropic|openai_chat|openai_responses|gemini|cohere|ollama),
            base_url, auth (api_key|none|oauth_pkce_openrouter), key_ref (Keychain item name),
            models_endpoint, locality (local|cloud|aggregator), data_policy_ref,
            rate_limit_style (rpm_tpm|concurrency|headers), supports_zdr }
model: { provider_id, model_id (exact wire id), alias, family, display_name,
         lifecycle (active|preview|deprecated|retired), retires_at, last_verified_at, source (live|snapshot|user),
         modalities_in [text,image,audio,video,pdf], modalities_out [text,image,audio,video],
         context_tokens, max_output_tokens,
         capabilities: { streaming, tool_calling, parallel_tools, structured_output (json_schema|json_mode|none),
                         reasoning { supported, controllable, levels[], always_on }, vision, audio_in, audio_out,
                         realtime_voice, image_gen, video_gen, video_understanding, web_search_builtin,
                         code_exec_builtin, fim, embeddings },
         params_unsupported [n, tool_choice, logprobs, ...],
         caching: { mode (none|implicit|explicit|both), min_tokens, ttl_options[], usage_fields (see below) },
         pricing: { currency, per_million: { input, output, cache_read, cache_write_5m, cache_write_1h, reasoning?, audio_in?, audio_out? },
                    tiers: [ { when (prompt_tokens>N | peak/off-peak | batch | region), multiplier_or_prices } ],
                    per_unit: { image, second_of_video, minute_of_audio, search_request },
                    source_url, verified_at, confidence (official_api|official_page|community|user) },
         quality_notes: { languages_verified [uz?], user_rating },
         health: { last_error, last_latency_ms } }
usage_mapping (per provider/model, so cached tokens can be shown):
  cached_read_path, cache_write_path, input_total_semantics (includes_cache|excludes_cache), reasoning_tokens_path
```

Cached-token field map [V unless marked]:

| Provider | Cache read field | Cache write field | Input semantics |
|---|---|---|---|
| Anthropic | `usage.cache_read_input_tokens` | `usage.cache_creation_input_tokens` (+ `cache_creation.ephemeral_5m_input_tokens` / `ephemeral_1h_input_tokens`) | `input_tokens` EXCLUDES cache; total = read + creation + input_tokens |
| OpenAI (Responses) | `usage.input_tokens_details.cached_tokens` | `input_tokens_details.cache_write_tokens` (5.6+) | cached counted inside input; rounded down to multiple of 128 on older models |
| OpenAI (Chat Completions) | `usage.prompt_tokens_details.cached_tokens` [K] | n/a | included in `prompt_tokens` [K] |
| Gemini | `usageMetadata.cachedContentTokenCount` (Interactions: `usage.total_cached_tokens`) | n/a | included in prompt count [K] |
| DeepSeek | `usage.prompt_cache_hit_tokens` | `prompt_cache_miss_tokens` (this is the miss count, not a write) | hit + miss = input |
| OpenRouter | `usage.prompt_tokens_details.cached_tokens` (Responses: `input_tokens_details.cached_tokens`) | `prompt_tokens_details.cache_write_tokens` | plus `cost` in credits |
| Mistral | `usage.prompt_tokens_details.cached_tokens` | n/a | |
| Together | `usage.prompt_tokens_details.cached_tokens` OR top-level `usage.cached_tokens` (check both) | n/a | |
| Groq | `x_groq.usage` in genai's mapping; cached tokens do not count toward rate limits | | |
| xAI | cached input price listed; usage field name not verified | | |

---

## 6. Routing strategy suggestions per task class

Principle: route by capability flags and cost class from the registry, not by hard-coded vendor. Candidate names below were verified on the official pages above on 2026-12-07; none were benchmarked by me, so "quality" claims are the vendors' own positioning, not tested. Always let the user pin a model per task class.

| Task class | Requirements | Candidate models (verified to exist and fit the capability) | Notes |
|---|---|---|---|
| Simple chat | low latency, cheap | `claude-haiku-5-5`, `gpt-6-luna`, `deepseek-flash`, Gemini `gemini-3.5-flash-lite`; local: Ollama model of choice | Cost class "cheap". Haiku 5.5 price rises above 100k-token prompts [V]. |
| Complex reasoning | reasoning on, long context | `claude-opus-5-5`, `claude-fable-5-2`, `gpt-6.2-astra`, `gemini-4-carbon`, `deepseek-v4-pro`, `grok-4.7` | Expose effort/reasoning level control (Anthropic `effort`, OpenAI low..max, Cohere only none/high). |
| Large coding | tools, 1M context, caching | `claude-sonnet-5-5` / `claude-opus-5-5`, `gpt-6.2-sol`, `gemini-4-hydrogen`, `grok-4.7` ("recommended for code"), `deepseek-flash` (cheap) | Cache the repo prefix; show cache hit rate. |
| Research (web) | search + citations | Anthropic web search tool ($10 per 1,000 searches [V]), OpenAI web search tool, xAI web/X search tools, Perplexity Agent/Sonar, Gemini | Search results count as input tokens. Perplexity cites sources. |
| Vision | image input | all four Claude 5.x, GPT-6.x family, Gemini 4, `deepseek-flash` (vision yes; `deepseek-v4-pro` no), Cohere `command-a-vision-07-2025`, Ministral 3; local: llama.cpp multimodal / Ollama vision (base64) | Ollama and Cerebras accept only base64 data URIs, not URLs [V]. |
| Audio in (STT) | transcription | OpenAI GPT-Transcribe / GPT-Realtime-Whisper, Gemini `gemini-3.5-transcribe`, Groq `whisper-large-v3(-turbo)`, Mistral Voxtral Transcribe, Together `openai/whisper-large-v3` | Uzbek support per STT model NOT verified (ElevenLabs/Gladia/AssemblyAI list Uzbek [S], they are not LLM providers). |
| Audio out (TTS) / realtime voice | TTS, full-duplex | OpenAI GPT-Realtime-2.1 / GPT-Live-1.1, Gemini `gemini-4-live` + `gemini-3.8-flash-tts`, xAI `grok-voice-3.0`, Mistral Voxtral Mini TTS 3 | Voice cloning only with the user's own or consented voice. |
| Video understanding | video input | Gemini 4 family (video input listed [V]) | Other providers: not verified. |
| Video generation | | Gemini `gemini-omni-1.2-flash`, xAI `grok-imagine-video*`, Together (`google/veo-3.1` etc.) | Priced per second; require explicit user confirmation before paid calls. |
| Image generation | | Gemini image models (`gemini-3.1-flash-image`, `gemini-3-pro-image`), OpenAI GPT-Image-2.6, xAI `grok-imagine-image`, Together `black-forest-labs/FLUX.2-pro` | Anthropic: none documented. |
| Translation incl. Uzbek | multilingual | Candidates: Gemini (Uzbek announced for the Gemini app [S]), Cohere `command-a-translate-08-2025` (specialist, 8k ctx; Uzbek not verified), Claude/GPT/others (claims "multilingual" generally [V], Uzbek unverified), Gemini Live Translate (70+ languages; Uzbek not verified) | No provider documents Uzbek quality. Build a small Uzbek evaluation set in HAMZA (translation round-trip, grammar, Latin vs Cyrillic script) and let the registry store `languages_verified`. |
| Fast system tasks | titles, intent routing, summaries | Groq `openai/gpt-oss-20b` (~1,000 tok/s), Cerebras `gpt-oss-120b`, `claude-haiku-5-5`, `gpt-6-luna`, local small model | Parse Groq rate-limit headers. |
| Local confidential | no network | Ollama / llama.cpp / LM Studio / MLX with user-chosen weights | Enforce a "local only" policy flag that blocks any cloud adapter; never fall back to cloud silently. Cloud aggregators (OpenRouter, HF router) add a third party. |

Routing safeguards: (1) per-task budget and per-day cap with a hard stop; (2) confirmation before paid media generation; (3) fallback chain only inside the same confidentiality class; (4) circuit breaker on 429 using provider-specific rate-limit signals (Groq headers, DeepSeek concurrency 429).

---

## 7. Token/cost tooling verdicts

Metadata from GitHub API and READMEs on 2026-12-07.

| Tool | What it does | License | Maintenance | Verdict |
|---|---|---|---|---|
| Graphify (Graphify-Labs/graphify) | Builds a queryable knowledge graph of a codebase/docs (tree-sitter AST locally, no LLM for code; semantic pass for docs/PDF/images/video via the assistant's model or API key). Installs as a `/graphify` skill for Claude Code, Cursor, Codex, Gemini CLI, Copilot, Aider and 20+ others; query via `graphify query` or MCP [V]. | Apache-2.0 and MIT (README) [V]; GitHub API reports Apache-2.0 | Created 2026-04-03; latest release v0.9.127 on 2026-12-05; last push 2026-12-06; 1,855 open issues; about 158k stars [V, GitHub API]. Stars are not evidence of quality. | DEVELOPMENT only (Claude Code token saving when working on HAMZA's repo). Not part of HAMZA's runtime. Version is 0.9.x, so expect churn; the semantic pass sends docs to a model, so check what leaves the machine. Not tested by me. |
| CodeBurn (getagentseal/codeburn) | Local CLI/desktop tracker of AI coding-tool token usage and cost across many agents; reads session files on disk (e.g. `~/.claude/`), no proxy, no key; prices pulled from LiteLLM's table daily; optional MCP server and desktop app (telemetry can be disabled) [V]. | MIT | Created 2026-04-13; latest release desktop-v0.9.28 on 2026-11-08; last push 2026-12-05 [V, GitHub API]. | DEVELOPMENT only (shows what Claude Code spends while building HAMZA). Not relevant to HAMZA runtime, since HAMZA reads usage directly from API responses. Its dependence on LiteLLM prices shows the community-price-table pattern, with the accuracy risk that implies. Not tested by me. |
| LiteLLM (BerriAI/litellm) | Python SDK and proxy gateway for 100+ providers: virtual keys, spend tracking, guardrails, load balancing [V]. Publishes `model_prices_and_context_window.json`. | MIT outside `litellm/enterprise/`, which has its own commercial license [V, raw LICENSE file]; GitHub API shows NOASSERTION | Created 2023-07; latest release v1.112.2 on 2026-12-04; last push 2026-12-07; 5,986 open issues [V, GitHub API]. Page mentions signed images and a Security tab with 31 items; I did not review advisories. | NOT as a runtime dependency (Python proxy conflicts with a Rust, local-first, single-binary desktop app; adds a network service and a large attack surface). USEFUL AS DATA: the JSON price/capability file (7,342 entries today; entries carry `cache_read_input_token_cost`, `supports_vision`, `supports_reasoning`, `max_input_tokens`, `prompt_cache_min_tokens`, `source` URL [V, fetched]) can seed the offline snapshot and cross-check live metadata. It is community-maintained (not official), so mark `confidence: community`. Check its license text for the file and attribute it if bundled. Recheck the security record before trusting any LiteLLM install even in dev tooling. |

Overall: Graphify and CodeBurn = Claude Code development only; LiteLLM = neither as a dependency, but its JSON is a useful fallback data source for the registry.

Prompt caching summary (details in section 3 and the field map in section 5):
- Anthropic: opt-in via `cache_control` (automatic top-level or up to 4 explicit breakpoints); write premium 1.25x/2x, read 0.1x (0.05x/0.025x on newest) [V].
- OpenAI: automatic; GPT-5.6+ explicit breakpoints and TTLs 30m/12h; older models retention `in_memory`/`24h` [V].
- Gemini: implicit automatic (2.5+), explicit objects on Gemini 3/2.5; 90-95% discount on cached input for listed models [V].
- DeepSeek: automatic disk cache, best effort, hit/miss counters, separate hit price [V].
- Others: Groq says cached tokens do not count toward limits [V]; Mistral/Together/OpenRouter report `cached_tokens` [V]; xAI lists a cached-input price [V].

---

## 8. Risks and unknowns

1. Doc fetching limits: all [V] facts come from summarized fetches; some summaries flagged inconsistencies (Gemini compat page examples, Cohere base domain, llama.cpp port). Recheck exact strings in code against raw docs.
2. Extreme model churn: new ids appear and old ones retire within weeks (OpenAI `gpt-5*` shutdown on 2026-12-11 per Perplexity page; Gemini redirects `2.5` ids to newer models). Pin nothing without a lifecycle check; surface retirement dates (Anthropic `retires_at` is exposed).
3. Not verified: OpenAI base URL and Chat Completions usage field names (memory), OpenAI/Gemini third-party OAuth (none found), Mistral base URL, Cerebras/xAI/DeepSeek models endpoints, Fireworks list endpoint, Perplexity auth and compatibility, DeepSeek data/privacy terms and data location, Gemini free-tier training terms, Fireworks/Together/Groq/Cerebras/Mistral/xAI data-use terms, per-provider rate limits for most vendors, Cohere Uzbek quality.
4. Uzbek: no provider documents Uzbek quality for its API models. Only news about the Gemini consumer app. Needs own evaluation.
5. genai: v0.7 stable (2026-10-19 per README), v0.8.0-alpha.1 on crates.io (2026-12-03), repo pushed 2026-12-03, Apache-2.0 and MIT, 962 stars, 52 open issues [V]. Gaps: Gemini cached tokens not mapped; Anthropic completion details N/A; model routing by name prefix can misroute (default fallback is Ollama); Mistral/Cerebras/HF/LM Studio need namespaces or custom adapters. Single-vendor-style API churn (v0.8 alpha) means pin the version and isolate it behind HAMZA's `Provider` trait.
6. Third-party gateways (OpenRouter, HF router) change who sees the data; ZDR default can be weaker on self-serve accounts (OpenRouter allows Safety Retention by default) [V].
7. End-user key terms: Anthropic confirms own-key usage is fine as long as billed to the key owner and not resold [V]. Other vendors' ToS on client apps that proxy users' keys were NOT reviewed; HAMZA should never proxy keys through its own server (it is local-first, so this holds) and should not ship shared/embedded keys.
8. Rate limits: Gemini tiers per billing account [V], Groq per organization with 8 dimensions [V], DeepSeek concurrency only [V]; other vendors unverified.
9. Cost display accuracy: cached tokens are priced differently per provider (Anthropic cache write premiums, DeepSeek peak/off-peak, Haiku 5.5 long-prompt tier, Gemini 4 95% cached discount). A single flat price per model will mislead; mark estimates and prefer provider-reported cost (OpenRouter `cost`) when present.
10. Tokenizer drift: Anthropic's newer tokenizer produces about 30% more tokens for the same text [V], so local token estimators are approximate; use provider `usage` as truth and Anthropic's token counting endpoint when a pre-send estimate is needed.
11. Items I could not test: no API call was made with any key; nothing in this document was executed against a live endpoint except fetching public docs, GitHub metadata, crates.io and the LiteLLM JSON.

---

## 9. Sources (URLs opened or searched on 2026-12-07)

Opened:
- https://github.com/jeremychone/rust-genai
- https://github.com/Graphify-Labs/graphify
- https://github.com/getagentseal/codeburn
- https://github.com/BerriAI/litellm
- https://raw.githubusercontent.com/BerriAI/litellm/main/LICENSE
- https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json
- GitHub REST API repo/release metadata for the four repos above; https://crates.io/api/v1/crates/genai
- https://platform.claude.com/docs/en/about-claude/models/overview (redirect of docs.anthropic.com)
- https://platform.claude.com/docs/en/about-claude/pricing
- https://platform.claude.com/docs/en/build-with-claude/prompt-caching
- https://platform.claude.com/docs/en/api/models/list
- https://code.claude.com/docs/en/legal-and-compliance
- https://aistudio.google.com/docs/models
- https://aistudio.google.com/docs/caching
- https://aistudio.google.com/docs/openai
- https://aistudio.google.com/docs/billing
- https://developers.openai.com/api/docs/models
- https://developers.openai.com/api/docs/guides/prompt-caching
- https://developers.openai.com/api/docs/guides/authentication (404)
- https://openrouter.ai/docs/api-reference/list-available-models
- https://openrouter.ai/docs/guides/overview/auth/oauth
- https://openrouter.ai/docs/guides/guides/usage-accounting
- https://openrouter.ai/docs/guides/features/zdr
- https://api-docs.deepseek.com/
- https://api-docs.deepseek.com/quick_start/pricing/
- https://api-docs.deepseek.com/guides/kv_cache
- https://api-docs.deepseek.com/quick_start/rate_limit
- https://docs.mistral.ai/getting-started/models/models_overview/
- https://docs.mistral.ai/api
- https://docs.mistral.ai/api/endpoint/chat
- https://docs.grok.com/docs/models
- https://docs.grok.com/docs/api-reference
- https://console.groq.com/docs/models
- https://console.groq.com/docs/rate-limits
- https://inference-docs.cerebras.ai/models/overview
- https://inference-docs.cerebras.ai/resources/openai
- https://docs.together.ai/docs/serverless-models
- https://docs.together.ai/docs/openai-api-compatibility
- https://docs.fireworks.ai/getting-started/introduction
- https://docs.fireworks.ai/tools-sdks/openai-compatibility
- https://docs.cohere.com/docs/models
- https://docs.cohere.com/docs/compatibility-api
- https://huggingface.co/docs/inference-providers/index
- https://docs.perplexity.ai/getting-started/models
- https://docs.ollama.com/api/openai-compatibility
- https://lmstudio.ai/docs/developer/openai-compat
- https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md
- https://github.com/ml-explore/mlx-lm
- https://docs.vllm.ai/en/latest/getting_started/installation/cpu.html

Search snippets only [S]:
- https://www.theregister.com/2026/02/20/anthropic_clarifies_ban_third_party_claude_access
- https://privacy.claude.com/en/articles/7996866-is-my-data-used-for-model-training
- https://platform.claude.com/docs/en/build-with-claude/api-and-data-retention
- https://developers.openai.com/api/docs/guides/your-data
- https://kun.uz/en/news/2025/11/29/google-gemini-introduces-uzbek-language-support-on-its-ai-platform
- https://daryo.uz/en/2025/11/29/googles-gemini-ai-now-supports-uzbek-language/
