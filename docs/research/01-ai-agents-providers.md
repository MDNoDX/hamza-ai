# HAMZA — 01: AI intellekt qatlami (Phase 1 tadqiqot)

Sana: 2026-12-06. Maqsad: Tauri 2 + React/TS + Rust core + Swift + Python workers; M1 Pro 16 GB; .dmg.
Metodika: GitHub metadata `gh api` orqali (license, pushed_at, latest release), rasmiy docs WebFetch orqali. "Tekshirilmadi" deb belgilangan joylar — birlamchi manbada ochilmagan.

## 0. Xulosa (qisqa)

1. Agent loop'ni O'ZIMIZ yozamiz (Rust core), Claude Agent SDK'ni asosiy dvigatel qilmaymiz: u faqat Claude modellari bilan ishlaydi, Claude Code binary'sini subprocess sifatida ishga tushiradi (mulkiy, "All rights reserved"), multi-provider talabiga to'g'ri kelmaydi. Ixtiyoriy "Claude Agent engine" plagini sifatida (faqat foydalanuvchining O'Z API kaliti bilan) qo'shish mumkin.
2. Auth: Claude subscription/OAuth tokenlarini HAMZA ishlatmaydi. Rasmiy matn: "Anthropic does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users." Faqat API key (Console) yoki bulut provayder kreditlari.
3. Provayder abstraksiyasi: Rust core'da `genai` (Apache-2.0) yoki `rig` (MIT) — ikkalasi ham Anthropic/OpenAI/Gemini/OpenRouter/Ollama + streaming + tools + vision qamraydi. Birinchi tanlov: `genai` (yupqa, faqat provayder qatlami) + o'zimizning agent loop; `rig` — agar tayyor agent/RAG abstraksiyalari kerak bo'lsa. TS UI uchun Vercel AI SDK faqat web (Next.js) qismda; desktop UI Rust'dan Tauri event'lari orqali oqim oladi.
4. MCP: rasmiy Rust SDK `rmcp` (core ichida MCP client), TS SDK (UI/web), Python SDK (worker'lar). Xavfsizlik: har bir local MCP server uchun aniq buyruqni ko'rsatuvchi consent, sandbox, minimal scope.
5. Lokal LLM: Ollama (MIT) — eng sodda embed qilish yo'li (HTTP API, Metal, MLX runner qo'shilmoqda); 16 GB da amaliy: ~4B–9B Q4 (Qwen3.5-9B Apache-2.0, Gemma 4 E4B/E2B Apache-2.0). Routing/classification uchun 2–4B yetarli; 20B+ modellar RAM'da xavfli (swap allaqachon ishlatilmoqda).
6. Xotira/RAG: SQLite + FTS5 (asos) + vektor uchun sqlite-vec (Apache-2.0, lekin pre-v1, oxirgi commit 2026-05) yoki LanceDB (Apache-2.0, faol). Boshlang'ich: SQLite FTS5 + sqlite-vec, hajm o'ssa LanceDB.
7. Brauzer: Playwright (Apache-2.0) + Playwright MCP (Apache-2.0) — litsenziya jihatidan toza. browser-use (MIT) Python worker sifatida mumkin, lekin tez-tez buzuvchi o'zgarishlar ("pin exactly") va cloud'ga yo'naltirish bor.

Litsenziya "qizil bayroqlar":
- Claude Code / Agent SDK binary: mulkiy (Commercial Terms), qayta tarqatish shartli (quyida 2-bo'lim). Claude Code'ni mahsulot ichida ishga tushirish uchun Commercial Terms'ga rozilik kerak; nom/logotip taqiqlangan.
- LiteLLM: MIT, LEKIN `litellm/enterprise/` papkasi alohida (tijorat) litsenziya ostida. Proxy'ni jo'natish mahsulotiga qo'shmaymiz.
- MCP SDK'lar: MIT -> Apache-2.0 o'tish davrida (aralash litsenziya, ikkalasi ham permissive).
- LM Studio: ilova yopiq kodli (lms CLI MIT); ish uchun bepul, lekin biz uni tarqata olmaymiz — faqat foydalanuvchi o'zi o'rnatsa "qo'shimcha backend" sifatida.
- Model litsenziyalari har bir model uchun alohida tekshirilsin (Qwen3.5-9B: Apache-2.0 tasdiqlandi; Gemma 4: Google blog'ga ko'ra Apache-2.0, model card/LICENSE ochilmadi).

## 1. Shaxsiy agent tizimlari (o'rganilgan namunalar)

| Loyiha | Litsenziya | Oxirgi faollik / release (2026-12-06 holati) | Til/stek | Eslatma |
|---|---|---|---|---|
| NousResearch/hermes-agent | MIT | push 2026-12-06; v0.23.6 (2026-12-02) | Python (+TS TUI) | Self-improving agent, 40+ tool, FTS5 sessiya qidiruvi, subagent, cron, 6 terminal backend, MCP, agentskills.io mos skills |
| openclaw/openclaw | MIT | push 2026-12-06; v2026.12.3 (2026-12-05) | TS (Node) + native ilovalar + Rust crates | Gateway = local control plane (sessiyalar, tool, event, kanal); plugin SDK; DM pairing |
| browser-use/browser-use | MIT | push 2026-12-06; 1.0.11 (2026-12-02) | Python 3.11+ | v1.0: agent Python yozadi, raw CDP + persistent REPL, Pydantic AI ustida |
| anthropics/claude-code | repoda SPDX yo'q; mulkiy (Commercial/Consumer Terms) | push 2026-12-06; v2.1.337 (2026-12-04) | binary | Kod ochiq emas; hujjat/plaginlar/namunalar repoda |
| anthropics/skills | aralash: README "ko'pi Apache 2.0"; docx/pdf/pptx/xlsx papkalarida README Apache 2.0 deydi, lekin pdf/ ichida alohida LICENSE.txt bor — har skill'ni alohida tekshirish kerak | push 2026-12-04; release yo'q | Markdown + scripts | SKILL.md namunalari |
| anthropics/claude-agent-sdk-typescript | LICENSE.md: "All rights reserved. Use is subject to Commercial Terms" | v0.3.337 (2026-12-04) | TS (binary bundle) | Mulkiy |
| anthropics/claude-agent-sdk-python | MIT (repo fayli) | v0.2.190 (2026-12-04) | Python (binary bundle) | Eslatma: SDK paketi MIT, lekin ichidagi Claude Code binary Commercial Terms ostida — docs: "except to the extent a specific component... covered by a different license" |

### Olingan (qayta ishlatiladigan) patternlar

| Soha | Pattern | Manba |
|---|---|---|
| Agent loop | Prompt -> model -> tool calls -> natija -> takrorlash, tool call bo'lmaguncha. `max_turns`, `max_budget_usd` cheklovlari; natija subtype'lari (success/error_max_turns/error_max_budget/error_during_execution); sessiyani resume/fork | Claude Agent SDK agent-loop docs |
| Parallel tool | Faqat o'qiydigan tool'lar (readOnlyHint) parallel, o'zgartiruvchilar ketma-ket | Agent SDK docs |
| Permission/approval | Qoida tartibi: deny > hook > allow > mode > `canUseTool` callback. Rejimlar: default / acceptEdits / plan / dontAsk / auto (model-klassifikator) / bypassPermissions. `Bash(npm *)` kabi scope'li qoidalar. PreToolUse hook bilan bloklash | Agent SDK docs |
| Hooks | PreToolUse, PostToolUse, UserPromptSubmit, Stop, SubagentStart/Stop, PreCompact — hook'lar kontekstni yemaydi | Agent SDK docs |
| Subagent | Subagent faqat yakuniy javobini qaytaradi (asosiy kontekst o'smaydi); alohida `tools` ro'yxati va `effort`; byudjet daraxt bo'yicha yig'iladi | Agent SDK docs |
| Kontekst | Avto-compaction (`compact_boundary`), doimiy qoidalar CLAUDE.md'da (har so'rovda qayta kiritiladi), tool search (MCP schema'larni kechiktirib yuklash), prompt caching | Agent SDK docs |
| Skills | `SKILL.md`: YAML frontmatter (`name` <=64, `description` <=1024, ixtiyoriy `license`, `compatibility`, `metadata`, `allowed-tools`) + markdown. Progressive disclosure: ~100 token metadata -> <5000 token body -> scripts/references/assets talab bo'yicha. Papka nomi = name | agentskills.io/specification |
| Tool surface intizomi | "Har bir core tool har API chaqiruvda yuboriladi" — yangi qobiliyat chekkada (plugin/skill/CLI), core'da emas; `check_fn` bilan tool'ni shartli yoqish; system prompt/tools[] snapshot testi; prompt cache "muqaddas" | hermes AGENTS.md |
| Xotira | SQLite (FTS5) sessiya qidiruvi + LLM xulosa; agent boshqaradigan doimiy xotira + foydalanuvchi profili; xotirani sessiya o'rtasida qayta yuklamaslik (cache buziladi) | hermes README/AGENTS.md |
| Gateway | Bitta lokal boshqaruv jarayoni (sessiya/tool/event), UI/CLI unga ulanadi; begona kirish "untrusted", pairing | openclaw README |
| Xavfsizlik | "Trusted gateway, untrusted execution, policy enforced by code"; tool'lar sandboxsiz host'da ishlaydi (openclaw main session) — biz default-sandbox qilamiz | openclaw README (tafsilot tekshirilmadi) |
| Model routing | `provider:model` formatida almashtirish; subagent uchun alohida model/limit sozlash (hermes Desktop Settings) | hermes README |
| Browser agent | Model Python yozadi, CDP orqali Chrome'ni boshqaradi | browser-use README |

Tekshirilmadi: hermes/openclaw agent loop kodi, skill loader, approval kodi qatorma-qator o'qilmadi (faqat README/AGENTS.md/VISION.md va docs); openclaw SKILL.md loader tafsilotlari ochilmadi.

## 2. Claude Agent SDK va Claude API

| Savol | Topilgan javob | Manba |
|---|---|---|
| SDK qanday ishlaydi | TS va Python SDK native Claude Code binary'sini bundle qiladi, subprocess sifatida loop'ni yuritadi. Built-in: Read/Edit/Write/Glob/Grep/Bash/WebSearch/WebFetch/Agent/Skill, hooks, MCP, permissions, sessions, plugins | agent-sdk/overview, agent-loop |
| Qaysi modellar | Claude (SDK Claude Code loop'i). Boshqa provayder yo'q (bulut: Bedrock/Vertex/Foundry credential) | docs |
| Litsenziya | SDK ishlatilishi Commercial Terms of Service ostida, shu jumladan o'z mijozlaringizga mahsulot sifatida taqdim etganda | agent-sdk/overview "License and terms" |
| Claude Code'ni mahsulot ichida tarqatish | Commercial Terms'ga rozilik kerak; binary O'ZGARTIRILMAGAN bo'lishi shart; ichidagi auth usullarini o'chirish/cheklash mumkin emas; mijoz uchun Claude usage'ini to'lab berish/qayta sotish/vositachilik qilish mumkin emas — har foydalanuvchi o'z API key / plan / 3P credential bilan | code.claude.com/docs/en/legal-and-compliance |
| Brending | Ruxsat: "Claude Agent", "{Nom} Powered by Claude". Taqiq: "Claude Code", Claude Code ASCII/vizual elementlar | agent-sdk/overview |
| Subscription auth | RASMIY: uchinchi tomon dasturchi Claude.ai login taklif qila olmaydi va Free/Pro/Max/Ultra credential orqali so'rov yo'naltira olmaydi; Claude.ai credential/session token'ni yig'ish, saqlash, vositachilik qilish taqiqlangan. Dasturchilar API key (Console) yoki qo'llab-quvvatlanadigan bulut provayderdan foydalanishi kerak. Qo'shimcha: oldindan yozma ruxsat bo'lsa istisno ("unless previously approved") | legal-and-compliance; agent-sdk/overview |
| Nozik joy | Support maqolasi (15036540): 2026-06-15 yangilanishida Agent SDK'ni plan limitiga bog'lash rejasi to'xtatilgan; 2026-10-07: Max/Ultra/Team rejalar Agent SDK uchun oylik kredit beradi, lekin API key (bog'langan Console org) bilan ishlaganda. Bu foydalanuvchining O'Z CLI/SDK'sini ishlatishiga oid; yuqoridagi taqiq o'zgarmagan | support.claude.com/en/articles/15036540 |
| Matbuot | 2026-02 va 2026-04 da qat'iylashtirish (The Register, VentureBeat — ikkilamchi manba, sanalar ziddiyatli) | web search |

Xulosa: HAMZA .dmg ichida Claude Code binary'sini yuborish ixtiyoriy va yuridik jihatdan nozik (Commercial Terms + o'zgartirmaslik + har foydalanuvchi o'z kaliti). Xavfsiz yo'l: Messages API'ni to'g'ridan-to'g'ri (Rust'dan) foydalanuvchining O'Z API kaliti bilan chaqirish; kalit macOS Keychain'da.

## 3. Model Context Protocol

| Komponent | Litsenziya | Oxirgi release | Eslatma |
|---|---|---|---|
| modelcontextprotocol/rust-sdk (`rmcp`) | MIT -> Apache-2.0 o'tish (aralash) | rmcp-v3.12.1 (2026-12-02) | Rasmiy Rust SDK; Tauri core'ga client sifatida mos |
| modelcontextprotocol/typescript-sdk | MIT -> Apache-2.0 o'tish | v2.4.0 (2026-10-23); push 2026-11-30 | UI/web uchun |
| modelcontextprotocol/python-sdk | MIT | v2.3.0 (2026-10-02) | Python worker'lar |
| rust-mcp-stack/rust-mcp-sdk | MIT | push 2026-12-05 | Uchinchi tomon; rasmiyni afzal ko'ramiz |

Spetsifikatsiya versiyasi: 2026-07-28 (security docs shu versiyaga havola qiladi); Dynamic Client Registration shu versiyada deprecated; protokol stateless (sessiya ID o'rniga aniq "state handle"). Rasmiy SDK'larning spec 2026-07-28 ga to'liq moslik darajasi tekshirilmadi.

Xavfsizlik modeli (rasmiy "Security Best Practices"):
- Local MCP server compromise: bir-klik konfiguratsiyada aniq buyruqni (kesmasdan) ko'rsatish va tasdiq MAJBURIY; xavfli patternlarni (sudo, rm -rf, ~/.ssh) belgilash; server'ni sandbox'da, minimal huquq bilan ishga tushirish; stdio transport afzal; HTTP bo'lsa token yoki unix socket.
- Confused deputy / token passthrough: server o'ziga berilmagan tokenni qabul qilmasligi shart; per-client consent.
- SSRF: OAuth discovery URL'larini HTTPS + private IP (10/8, 172.16/12, 192.168/16, 127/8, 169.254/16) blok; redirect'larni tekshirish; IP validatsiyani qo'lda yozmaslik.
- OAuth auth URL: faqat http/https; javascript:/data:/file: rad; URL'ni shell orqali ochmaslik (Tauri'da `open` plagini, shell emas).
- Scope minimization: minimal boshlang'ich scope, kerak bo'lganda step-up.
HAMZA uchun: har MCP tool chaqiruvi permission engine'dan o'tadi; tool tavsifi "untrusted" (prompt injection); read-only hint'lar parallel ijroga ruxsat beradi.

## 4. Multi-provider abstraksiya

| Variant | Litsenziya | Oxirgi faollik | Til | Provayderlar (Anthropic/OpenAI/Gemini/OpenRouter/Ollama) | Streaming/tools/vision | Eslatma |
|---|---|---|---|---|---|---|
| genai (jeremychone/rust-genai) | Apache-2.0 | push 2026-12-03; GitHub release yo'q (tag'lar bor, ko'rinadigan oxirgi tag nomi g'alati: `vid-0060-start`) | Rust | Hammasi (anthropic, openai, openai_resp, gemini, ollama, open_router va 30+) | Streaming + tools; rasm tahlili (README: OpenAI, Gemini, Anthropic) | Yupqa; bitta maintainer (~1k star); semver barqarorligi tekshirilmadi |
| rig (0xPlaygrounds/rig) | MIT | v0.47.2 (2026-12-02), push 2026-12-06 | Rust | 20+ provayder (Anthropic, OpenAI, Gemini, Ollama, OpenRouter — README bo'yicha tasdiqlash qisman) | Agent, tool sifatida oddiy Rust funksiya, ~12 vector store (LanceDB, SQLite...) | Pre-1.0 (0.x) — API o'zgaradi; ko'proq "framework" |
| Vercel AI SDK (vercel/ai) | Apache-2.0 (LICENSE matni tekshirildi) | har kuni release (@ai-sdk/* paketlar 2026-12-04) | TS | Hammasi (provayder paketlari) | Streaming, tools, vision | Faqat TS: Next.js web qismi va UI uchun mos; Rust core'ga to'g'ridan yaramaydi |
| LiteLLM (BerriAI) | MIT, `enterprise/` papkasi alohida litsenziya | v1.112.2 (2026-12-04) | Python | 100+ provayder | Hammasi | Python worker yoki proxy sifatida; ilova ichiga "gateway" qo'shish og'ir; enterprise kod qismini ishlatmaslik |
| OpenRouter | Xizmat (SaaS), kod emas; ommaviy OpenAI-mos API | — | HTTP | Ko'p model bitta kalit bilan | Streaming/tools/vision modelga bog'liq | Foydalanuvchi kaliti bilan; tijorat shartlari/narx (token ustiga komissiya) ochilmadi — tekshirilsin; o'zi ham provayder sifatida genai/rig ichida bor |
| Provider-native SDK'lar | Odatda MIT/Apache | — | TS/Python (Rust'da rasmiy yo'q yoki cheklangan) | Har biri o'zinikini | To'liq (yangi xususiyatlar birinchi shu yerda) | 5 ta turli API; core'da ko'p kod |

Tavsiya sababi: Rust core agent loop'ni, permission'ni va xotirani boshqaradi — shuning uchun provayder qatlami ham Rust'da bo'lishi kerak (IPC'siz, bitta jarayon). `genai` shu rolga eng yaqin (faqat adapter, loop'ni biz yozamiz). Zaxira: o'zimizning `Provider` trait'imiz ustida genai ni "adapter"ga o'rash — shunda genai muammo bo'lsa, Anthropic/OpenAI-mos HTTP'ni to'g'ridan chaqiruvchi o'z implementatsiyamizga almashtirish oson. Ollama va ko'pgina lokal serverlar OpenAI-mos API beradi — bitta umumiy adapter yetadi.

## 5. Lokal LLM (M1 Pro, 16 GB)

### Runtime'lar

| Runtime | Litsenziya | Oxirgi release | Apple Silicon | Taqdim etish | Eslatma |
|---|---|---|---|---|---|
| Ollama | MIT | v0.40.21 (2026-12-04) | Metal; MLX runner kodi mavjud (release notes: `mlxrunner`) | Alohida demon + HTTP API (localhost:11434); sidecar sifatida jo'natish yoki foydalanuvchi o'rnatadi | Eng sodda; modelni avtomatik yuklab/yechadi (RAM boshqaruvi); tool calling, vision, embeddings API bor |
| llama.cpp | MIT | v1.1.1 (2026-12-04) | Metal birinchi darajali | `llama-server` binary'ni bundle qilish mumkin (OpenAI-mos HTTP) | Eng ko'p nazorat; GGUF; biz o'zimiz model hayot siklini boshqarishimiz kerak |
| MLX / mlx-lm | MIT | mlx-lm v0.32.2 (2026-10-16); mlx push 2026-12-06 | Apple Silicon uchun maxsus, odatda tez | Python paket (worker ichida) | Python bog'liqlik; GGUF emas, MLX format |
| LM Studio | Ilova yopiq kod (tekshirilmadi); `lms` CLI MIT; ish uchun bepul (blog) | — | MLX + llama.cpp | Foydalanuvchi o'zi o'rnatadi; biz tarqata olmaymiz | Shartlar: lmstudio.ai/terms (to'liq ochilmadi) |
| llama-swap | MIT | push 2026-12-05 | llama.cpp ustida | Model almashtiruvchi proxy | Ko'p modelni RAM'ga qarab almashtirish uchun foydali |

### Modellar (16 GB uchun amaliy)

| Model | Litsenziya | Hajm | Eslatma |
|---|---|---|---|
| Qwen3.5-9B | Apache-2.0 (model card tasdiqladi) | 9B (4-bit ~5–6 GB taxminan); 262k kontekst | Tool calling "excels"; BFCL-V4 66.1 (vendor da'vosi, mustaqil tekshirilmagan) |
| Gemma 4 E2B / E4B / 26B MoE / 31B | Apache-2.0 (Google blog, 2026-04-02; LICENSE fayli ochilmadi) | E2B, E4B (edge), 26B MoE, 31B | Faqat E2B/E4B 16 GB uchun xavfsiz; ikkilamchi manbalar "Gemma 4 12B" deydi — rasmiy ro'yxatda 12B ko'rinmadi, tasdiqlanmagan |
| gpt-oss-20b | tekshirilmadi | ~12 GB vaznlar | 16 GB da juda tor (kontekst ~29k, ikkilamchi manba); agent uchun tavsiya etilmaydi |
| Qwen3-8B / 4B sinfi | tekshirilmadi | ~4.7 GB (8B Q4) | Router/classifier uchun yetarli |

Amaliy tavsiya: yoqilgan holatda bir vaqtda faqat BITTA kichik model (4B–9B Q4) + embedding model; `keep_alive` qisqa; HAMZA o'zi RAM bosimini (memory_pressure) kuzatib modelni unload qiladi. Marshrutlash/klassifikatsiya: E2B/E4B yoki 4B; murakkab tool-calling: bulut (Claude) yoki Qwen3.5-9B. Ikkilamchi blog raqamlari (tok/s) ishonchsiz — o'z M1 Pro'mizda benchmark qilish SHART.

### Embedding modellar

| Model | Litsenziya | Hajm | Eslatma |
|---|---|---|---|
| Qwen3-Embedding-0.6B | Apache-2.0 (ikkilamchi manba) | ~1.5 GB | Ollama'da mavjud; ko'p tilli (o'zbek sifati tekshirilmagan) |
| nomic-embed-text | tekshirilmadi | ~0.3 GB | Eng yengil, Ollama'da |
| EmbeddingGemma | tekshirilmadi (Ollama release notes'da "EmbeddingGemma 2" tilga olingan) | kichik | Gemma shartlarini tekshirish kerak |
| BGE-M3 | tekshirilmadi | 568M | Ko'p tilli, dense+sparse |
Barchasi model card'dan litsenziya va o'zbek/rus/ingliz sifati bo'yicha qo'lda tekshirilishi kerak.

## 6. Xotira / RAG saqlash

| Variant | Litsenziya | Oxirgi faollik | Eslatma |
|---|---|---|---|
| SQLite FTS5 | Public domain (SQLite) | — | Ichki modul; BM25; hermes ham sessiya qidiruvi uchun ishlatadi; bog'liqliksiz |
| sqlite-vec (asg017) | Apache-2.0 | v0.1.9 (2026-03-31), oxirgi push 2026-05-18 | README: "pre-v1, expect breaking changes"; brute-force KNN; Mozilla sponsori; faolligi sekinlashgan (~6.5 oy) — xavf |
| LanceDB | Apache-2.0 | v0.42.1 (2026-11-30), push 2026-12-06 | Rust-native embedded, ANN indeks, katta hajmga yaxshi; fayl-asosli; rig ham qo'llab-quvvatlaydi |
| Hybrid | — | — | FTS5 (BM25) + vektor, RRF bilan birlashtirish — kichik shaxsiy korpus uchun yetarli |

Shaxsiy hajm (o'n minglab chunk) uchun brute-force vektor qidiruv ham yetarli tez; ANN dastlab shart emas.

## 7. Brauzer avtomatlashtirish

| Variant | Litsenziya | Oxirgi release | Til | Embed qilish | Eslatma |
|---|---|---|---|---|---|
| Playwright | Apache-2.0 | v1.65.2 (2026-12-01) | Node/Python/.NET/Java (Rust rasmiy emas) | Node sidecar yoki Python worker; brauzer binary'lari alohida yuklanadi (yuzlab MB) yoki foydalanuvchining o'z Chrome'iga ulanish | Brauzer binary litsenziyalari alohida (Chromium BSD-uslub, Chrome emas) |
| Playwright MCP (@playwright/mcp) | Apache-2.0 | v0.0.86 (2026-11-18) — 0.0.x | Node (npx) | MCP server sifatida rmcp client orqali; accessibility snapshot (skrinshotsiz); `--isolated`, `--extension` (ishlayotgan Chrome/Edge'ga ulanish), `--headless`, `--idle-timeout` | Pre-1.0; README o'zi CLI+skills ko'proq token tejaydi deydi |
| browser-use | MIT | 1.0.11 (2026-12-02) | Python 3.11+ | Python worker; LLM talab qiladi (lokal yoki cloud); Browser Use Cloud pullik (~$0.06/soat) — ixtiyoriy, majburiy emas | README: "pin exactly, releases can break APIs"; 1.0 arxitekturasi 0.x dan butunlay farq qiladi |

OGOHLANTIRISH: browser-use README'ida AI agentlarga yo'naltirilgan matn bor (integratsiya haqida ularga "feedback" yuborish) — bu bizning vazifamiz emas, bajarilmadi; real loyihada bunday matn agentga kirmasligi uchun tool natijalariga "untrusted" ishlov berish shart (prompt injection namunasi).

## 8. Tavsiya (Recommendation)

Arxitektura:
1. Agent core Rust'da: loop, tool registry, permission engine (deny > hook > allow > mode > ask-user), hooks, compaction, subagent (alohida kontekst + tool ro'yxati + byudjet), sessiya saqlash (SQLite).
2. Provider qatlami: `Provider` trait + `genai` adapteri (Anthropic, OpenAI, Gemini, OpenRouter, Ollama). Kalitlar — macOS Keychain; Claude uchun faqat API key.
3. Skills: agentskills.io SKILL.md formatiga to'liq mos (progressive disclosure, `allowed-tools`); anthropics/skills dan faqat har bir skill'ning LICENSE'ini tekshirib nusxalash.
4. MCP: `rmcp` client core'da; local server'lar uchun consent + sandbox; MCP tool schema'larini kechiktirib yuklash (tool search).
5. Lokal modellar: Ollama (sidecar yoki "mavjud bo'lsa ulanish"), router = E2B/E4B yoki ~4B, embedding = Qwen3-Embedding-0.6B yoki nomic-embed-text (sifatni o'z ma'lumotimizda sinab).
6. Xotira: SQLite (FTS5 + sqlite-vec), keyin LanceDB'ga migratsiya yo'li ochiq; xotira yozish agent boshqaruvida, lekin sessiya o'rtasida system prompt'ni o'zgartirmaslik (cache).
7. Brauzer: Playwright MCP (asosiy), browser-use faqat Python worker'da va aniq versiyaga pin qilingan holda (sinov).
8. Claude Agent SDK: MVP'da ishlatmaymiz. Keyinroq ixtiyoriy plagin, faqat foydalanuvchi o'z API kaliti bilan, brending qoidalariga rioya (nomda "Claude Code" yo'q).
9. Web (Next.js/Vercel): Vercel AI SDK (Apache-2.0).

Sabab: bitta jarayonli Rust core — kam IPC, kam RAM; Python/Node worker'lar faqat zarur bo'lganda (brauzer, hujjat). Litsenziya jihatidan hammasi permissive (MIT/Apache) bo'lib, Anthropic binary'ga bog'liqlik yo'q.

## 9. Xavflar / noaniqliklar

- Anthropic shartlari tez o'zgaradi (2026 davomida bir necha marta). Qaror qilishdan oldin legal-and-compliance sahifasini qayta o'qish; "unless previously approved" istisnosi uchun sales bilan bog'lanish mumkin.
- Claude Code binary'ni bundle qilish bo'yicha: "autentifikatsiya usullarini cheklash mumkin emas" va "uchinchi tomon Claude.ai login taklif qila olmaydi" qoidalari o'rtasidagi o'zaro ta'sir aniq emas — yuridik maslahat/sales so'rovi kerak, agar plagin qilinsa.
- genai: bitta maintainer, GitHub release'lari yo'q, tag nomlari odatiy emas; rig: 0.x. Ikkalasi ham API o'zgarishi xavfi — shuning uchun o'z trait'imiz ichiga o'rash.
- Rust uchun Playwright rasmiy emas; Node/Python sidecar kerak (RAM va .dmg hajmi).
- sqlite-vec yangilanishi sekin, pre-v1.
- Modellar: Gemma 4 va embedding modellarning aniq litsenziya matni ochilmadi; Qwen3.5 BFCL raqami vendor da'vosi; "tok/s" raqamlari SEO-blog; o'z qurilmada benchmark qilinmagan. Gemma 4 "12B" haqidagi da'vo rasmiy manbada tasdiqlanmadi.
- MCP rasmiy SDK'larning 2026-07-28 spec'ga moslik darajasi tekshirilmadi.
- OpenRouter'ning tijorat shartlari/komissiyasi ochilmadi.
- hermes/openclaw/Claude Code ichki kodi qatorma-qator o'qilmadi (faqat hujjatlar).
- macOS 27 + .dmg: notarization, sidecar binary imzolash, hardened runtime ichida JIT/unsigned memory (llama.cpp/Node) entitlement'lari — bu hujjatda tekshirilmadi.
- RAM: 16 GB, swap ishlatilmoqda — lokal LLM + Tauri + brauzer + Node sidecar bir vaqtda sig'masligi mumkin; yuklash/unload siyosati sinovdan o'tkazilishi kerak.

## 10. Manbalar (ochilgan)

- https://code.claude.com/docs/en/legal-and-compliance
- https://code.claude.com/docs/en/agent-sdk/overview.md
- https://code.claude.com/docs/en/agent-sdk/agent-loop.md
- https://support.claude.com/en/articles/15036540-use-the-agent-sdk-with-your-claude-plan
- https://agentskills.io/specification
- https://modelcontextprotocol.io/specification/latest/basic/security_best_practices
- https://raw.githubusercontent.com/NousResearch/hermes-agent/main/README.md
- https://raw.githubusercontent.com/NousResearch/hermes-agent/main/AGENTS.md
- https://raw.githubusercontent.com/openclaw/openclaw/main/README.md
- https://huggingface.co/Qwen/Qwen3.5-9B
- https://lmstudio.ai/blog/free-for-work
- GitHub API orqali (gh): metadata/LICENSE/README — NousResearch/hermes-agent, openclaw/openclaw (VISION.md), browser-use/browser-use, anthropics/{claude-code, skills, claude-agent-sdk-typescript, claude-agent-sdk-python}, modelcontextprotocol/{rust,typescript,python}-sdk, 0xPlaygrounds/rig, jeremychone/rust-genai, vercel/ai, BerriAI/litellm, ollama/ollama, ggml-org/llama.cpp, ml-explore/{mlx,mlx-lm}, asg017/sqlite-vec, lancedb/lancedb, microsoft/{playwright,playwright-mcp}, lmstudio-ai/lms, mostlygeek/llama-swap
Qidiruv natijalari (faqat ikkilamchi, ishonchi past): web search — Agent SDK/subscription siyosati yangiliklari (theregister.com, venturebeat.com), 16 GB Mac LLM ro'yxatlari, embedding model taqqoslari, Gemma 4 blog (blog.google/.../gemma-4/).
