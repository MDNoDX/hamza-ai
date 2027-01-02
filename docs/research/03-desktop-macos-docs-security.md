# HAMZA — Phase 1: Desktop, macOS, hujjatlar, xavfsizlik, distribution (2026-12-06)

> Historical record, not current installation advice. Distribution and security guidance is superseded by [release gate](../RELEASE_GATE.md); do not override operating-system protections.

Belgilar: [V] = bugun primary manbada ochib tekshirildi; [K] = tekshirilmadi, umumiy bilimga asoslangan (ishonishdan oldin qayta tekshir).

## 0. Qisqa xulosa
- Tauri 2 (hozir core 2.13.0, 2026-11-28 [V]) ma'qul tanlov. Tauri 3 hali alpha (3.0.0-alpha.3 [V]) — ishlatma.
- Swift bilan bog'lash: asosiy yo'l — alohida Swift helper (bundled sidecar, XPC/stdin-JSON) + kichik hajmli joylar uchun `objc2` crate'lari. swift-rs/swift-bridge faqat kichik, sinxron FFI uchun.
- Apple Developer Program ($99/yr [K]) bo'lmasa: ad-hoc signing (`signingIdentity: "-"`) ishlaydi, lekin foydalanuvchi Privacy & Security > "Open Anyway" bosishi shart; notarization yo'q [V]. TCC ruxsatlari ad-hoc imzoda har yangilanishda yo'qolishi mumkin [K].
- LICENSE QIZIL BAYROQLAR: PyMuPDF = AGPL-3.0 yoki tijoriy (Artifex) [V] -> bundle qilma, `pypdfium2` (BSD/Apache) + `pypdf` (BSD-3) ishlat. Gmail restricted scope (`gmail.readonly/modify/compose`) = verification + yillik CASA [V]. Instagram API faqat professional (business/creator) akkauntlar uchun [V]. Telegram API Terms AI/ML uchun Telegram ma'lumotini ishlatishni taqiqlaydi (§1.5) [V].

## 1. Tauri 2 vs Electron vs SwiftUI vs Flutter

| Mezon | Tauri 2 | Electron | Native SwiftUI | Flutter desktop |
|---|---|---|---|---|
| Joriy versiya | tauri 2.13.0 (2026-11-28) [V]; v3 alpha.3 [V] | 45.6.1, Chromium 156 (2026-12-03) [V] | Xcode (Apple) | [K] tekshirilmadi |
| Litsenziya | Apache-2.0/MIT [V crates] | MIT [K] | Apple SDK | BSD-3 [K] |
| Footprint | System WebKit; kichik binary, RAM odatda Electron'dan past [K, o'lchanmadi] | Har ilovada Chromium (~100+ MB, RAM yuqori) [K] | Eng kichik | O'rta [K] |
| Sidecar | `bundle.externalBin`, target-triple nom, shell plugin + capability [V] | child_process, erkin | Helper/XPC | Process |
| IPC xavfsizlik | Capabilities/permissions per-window, remote URL allowlist [V] | contextIsolation, qo'lda | Sandbox/XPC | Qo'lda |
| WebKit cheklovlari | Chromium'ga xos API'lar (ba'zi Web API, WebGPU/WebCodecs holati) farq qilishi mumkin [K] | Yo'q | n/a | n/a |
| Rust core | Tabiiy | Yo'q (N-API kerak) | Yo'q | FFI |
| Native macOS API | Rust/Swift orqali | Native addon | To'liq | Plugin |

Tauri sidecar eslatmalari [V docs]: har sidecar uchun `name-<target-triple>` fayl (`rustc --print host-tuple`); docs sidecar'larni imzolash va Python-spetsifik masalalarni yoritmaydi. Python workerlar uchun PyInstaller/Nuitka onefile yoki `uv`-managed venv bundle varianti bor; onefile kodni har ishga tushishda tmp'ga ochadi (sekin start, imzo/notarization muammolari) [K] -> onedir + har bir .so/.dylib alohida imzolash tavsiya [K].
Capabilities xavfsizlik chegarasi [V]: compromised frontend zararini cheklaydi, lekin Rust kodidagi bug, keng scope, WebView 0-day, supply chain'dan himoya qilmaydi. Remote URL'ga (Vercel web komponent) IPC ruxsati berma yoki minimal qil.
Plugin ekotizimi (crates.io [V]): global-shortcut, updater, shell, fs ... hammasi stable 2.x (latest stable 2.14.1 updater/global-shortcut'da 3.0.0-alpha.3 prerelease ham bor); stronghold 0.9.1/plugin 2.4.0 docs'da faol [V] lekin quyida 5-bo'limga qara.

## 2. Swift <-> Rust

| Variant | Litsenziya / oxirgi release | Afzallik | Kamchilik |
|---|---|---|---|
| swift-rs 1.0.9 (2026-10-10) [V crates] | MIT/Apache-2.0 | Tauri jamoasiga yaqin, SwiftPM static lib, `@_cdecl` | Faqat ObjC-mos turlar, hamma chaqiruv `unsafe`, async/callback qiyin, Tauri uchun min macOS >= 10.15 [V README] |
| swift-bridge 0.1.59 (2026-01-06) [V crates] | MIT/Apache-2.0 | Tipli codegen, Swift<->Rust | 0.1.x (pre-1.0), 92 ochiq issue [V], build murakkabligi |
| objc2 0.6.5 (2026-10-05) [V crates] + objc2-* framework crate'lar | MIT | Swift kerak emas, Rust'da to'g'ridan AppKit/ScreenCaptureKit/Foundation | ObjC-faqat API'lar (Swift-only API'lar — masalan ba'zi yangi framework'lar — yo'q), keng API bo'lsa verbose |
| Swift helper process (XPC yoki stdin/stdout JSON, sidecar) | O'zing | Crash izolyatsiyasi, alohida TCC identity bo'lishi mumkin, Swift concurrency to'liq, mustaqil test | IPC sxemasi, qo'shimcha imzolash, kech start |

Tavsiya: katta/uzun yashovchi Swift qismlar (ScreenCaptureKit, AX observer, EventKit, Shortcuts) -> signed Swift helper (JSON-RPC over stdin/stdout yoki Unix socket; XPC faqat bundle ichidagi XPC Service sifatida mantiqli). Oddiy NSWorkspace/NSFileManager chaqiruvlari -> objc2. TCC prompt'ni kim chaqirsa o'sha binary "responsible process" bo'ladi [K] — helper alohida bundle ID/imzo bilan bo'lsa ruxsat sahifasida alohida ko'rinadi; buni erta prototipda sinab ko'r.

## 3. macOS system info va control (public API'lar)

| Vazifa | API / crate | Izoh |
|---|---|---|
| CPU/RAM/swap/process | `sysinfo` 0.40.5 (MIT, 2026-11-30) [V]; swap `total_swap/used_swap` [V] | `multithread` feature macOS'da xotirani oshiradi [V]. Memory pressure darajasi (normal/warn/critical) sysinfo'da yo'q [K] -> `host_statistics64` / `sysctl kern.memorystatus_vm_pressure_level` / `memory_pressure` [K] |
| Batareya | IOPowerSources (IOKit) yoki `starship-battery` [K] | sysinfo'da batareya yo'q (README'da eslatilmagan [V]) |
| Ilovani ishga tushirish/yopish | NSWorkspace / NSRunningApplication (`terminate()`, `forceTerminate()`) | Sandbox'siz ishlaydi; boshqa foydalanuvchi/system process'larni yopib bo'lmaydi |
| UI nazorat | Accessibility (AXUIElement) | TCC "Accessibility" kerak; `AXIsProcessTrustedWithOptions` prompt dialog ko'rsatadi, lekin ruxsatni dasturiy BERIB bo'lmaydi [K; Apple doc sahifasi 404] |
| Ekran | ScreenCaptureKit (macOS 12.3+), `CGRequestScreenCaptureAccess` | Screen Recording TCC; OS davriy eslatma beradi [K, fetch vositasi bilimidan — rasmiy sahifa JS tufayli o'qilmadi] |
| Apple Events | NSAppleScript/`osascript`, Automation TCC (per target app) | Birinchi chaqiruvda prompt; `NSAppleEventsUsageDescription` Info.plist + hardened runtime'da `com.apple.security.automation.apple-events` entitlement [K] |
| Shortcuts | `shortcuts run <name>` CLI [K] | Ishonchli, foydalanuvchi o'zi yaratgan avtomatlar uchun yaxshi |
| Trash | `trash` crate 5.4.0 (MIT, 2026-11-17) [V]; yoki NSFileManager.trashItem | Crate macOS implementatsiyasi (Finder vs NSFileManager) tekshirilmadi [K]; Finder varianti Automation TCC so'rashi mumkin -> NSFileManager varianti afzal |

## 4. Storage tahlili
| Vosita | Izoh |
|---|---|
| `jwalk` (parallel, rayon) — 0.8.x [K versiya] | Tez parallel walk; `walkdir` — oddiy, bitta thread. dust/dua (MIT) yondashuvi: parallel walk + inode dedup [K] |
| Double counting | `(st_dev, st_ino)` set bilan hardlink'lar; APFS clone (`clonefile`) fayllari alohida inode, lekin bloklarni ulashadi -> `st_blocks` yig'indisi haqiqiy bandlikni oshirib ko'rsatadi; aniq bo'lish uchun faqat taxmin sifatida belgila [K] |
| Purgeable space | `URLResourceValues.volumeAvailableCapacityForImportantUsage` vs `volumeAvailableCapacity` (Swift/objc2) [K] |
| Xavfsiz cache joylari [K] | `~/Library/Caches/*` (ilova bo'yicha), `~/Library/Logs`, Xcode DerivedData (`~/Library/Developer/Xcode/DerivedData`), `~/Library/Caches/Homebrew`, npm/cargo/uv cache, Trash. Hech qachon avto-o'chirma: avval Trash'ga ko'chir + foydalanuvchi tasdig'i |
| Himoyalangan hududlar | `~/Library/Mail`, Messages, Safari — Full Disk Access kerak, yo'qsa EPERM |

## 5. Secrets
| Variant | Litsenziya / reliz | Izoh |
|---|---|---|
| `keyring` 4.2.0 [V crates] (keyring-core'ga bo'lingan [V README]) | MIT/Apache-2.0 | Maintainer faol (3 ochiq issue) [V]; macOS Keychain |
| `security-framework` 3.7.0 (2026-02-20) [V] | MIT/Apache-2.0 | To'g'ridan Keychain API, ko'proq nazorat (access group, ACL) |
| tauri-plugin-stronghold 2.4.0 (docs 2026-09-26) [V] | MIT/Apache-2.0 | Fayl-asosida shifrlangan vault + parol; OS Keychain emas. IOTA Stronghold asosida; olib tashlash e'loni topilmadi [V search] |
Tavsiya: tokenlar/API key -> Keychain (`security-framework` yoki `keyring`), Rust tomonda; frontend'ga hech qachon bermaslik. Stronghold shart emas. Eslatma: ad-hoc imzoda Keychain item ACL har yangi build'da qayta so'rashi mumkin [K].

## 6. Signing, notarization, updater
- Tauri docs [V]: macOS signing uchun Apple Developer account kerak (paid $99/yr yoki free plan); notarization Developer ID uchun majburiy; free account notarize qila olmaydi — ilova "unverified" bo'lib qoladi. Ad-hoc: `"signingIdentity": "-"`; Apple Silicon'da internetdan kelgan ilova imzolangan bo'lishi kerak, lekin foydalanuvchi baribir Privacy & Security'da ruxsat berishi mumkin.
- Sequoia (15)+ da Control-click > Open bypass olib tashlangan; endi System Settings > Privacy & Security > "Open Anyway" (birinchi urinishdan keyin ko'rinadi) [V Apple News/MacRumors qidiruvi]. macOS 27 da xatti-harakat qayta tekshirilmadi [unknown].
- $99/yr narxi Apple sahifasida bugun tasdiqlanmadi (sahifa narxni bermadi) [K].
- Sidecar'lar: har bir ichki binary (Python .so/.dylib, Swift helper) Developer ID bilan + hardened runtime (`--options runtime`) imzolanishi, aks holda notarization yiqiladi [K]. Python/JIT uchun entitlement'lar: `com.apple.security.cs.allow-unsigned-executable-memory`, `disable-library-validation` (3rd-party dylib uchun) [K].
- Updater: imzo majburiy, o'chirib bo'lmaydi; `tauri signer generate`, `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`, `plugins.updater.pubkey`, `bundle.createUpdaterArtifacts: true` [V search natijasi, community+docs]. Updater imzosi Apple imzosidan MUSTAQIL — Apple Developer'siz ham ishlaydi, lekin kalitni yo'qotsang eski o'rnatmalar yangilanmaydi [V]. Yangilangan ad-hoc binary'ning quarantine/Gatekeeper holati [K, sinab ko'rish kerak].

## 7. Hujjatlar

| Kutubxona | Versiya [V] | Litsenziya | Eslatma |
|---|---|---|---|
| PptxGenJS | 4.0.1 | MIT | Node'da .pptx yaratish |
| docx (npm) | 9.16.2 | MIT | .docx yaratish |
| python-docx | 1.2.0 (2025-06-16) | MIT | Oxirgi reliz ~6 oy oldin |
| openpyxl | 3.1.5 | MIT | |
| pypdf | 7.2.0 | BSD-3 | Sof Python |
| pdfplumber | 0.11.11 | MIT (classifier) | pdfminer.six ustida |
| pypdfium2 | 5.15.2 | BSD-3 / Apache-2.0 + dep | PDFium binding, tez, render ham qiladi |
| pdfium-render (Rust) | 0.9.6 (2026-11-21) | MIT/Apache-2.0 | Rust'dan PDFium (binary alohida bundle) |
| PyMuPDF | 2.2?? (PyPI "2.2" ko'rsatildi, aniq emas) | **AGPL-3.0 yoki Artifex tijoriy** [V] | QIZIL BAYROQ: yopiq .dmg ichiga bundle qilish AGPL majburiyatini tug'diradi -> ishlatma yoki tijoriy litsenziya ol |
| pdf.js | [K] | Apache-2.0 | Brauzer/WebView ichida render |
| LibreOffice | stable 26.8.3 [V] | MPL-2.0 [V] | Headless `soffice --convert-to pdf` -> keyin pdfium bilan PNG; o'rnatilgan hajm ~700 MB+ [K]; bundle qilmaslik, foydalanuvchida bo'lsa ishlat (ixtiyoriy bog'liqlik) |

Slayd vizual QA quvuri: PptxGenJS -> .pptx -> `soffice --headless --convert-to pdf` -> `pypdfium2` render PNG -> modelga ko'rsatish. LibreOffice render PowerPoint'dan farq qilishi mumkin (shrift, effektlar) [K].

## 8. Code intelligence
- `tree-sitter` 0.27.2 (MIT, 2026-11-07) [V crates]; grammar crate'lar alohida (har birining litsenziyasi alohida tekshirilsin).
- LSP: Rust'da `async-lsp`/`tower-lsp` [K versiya]; til serverlarni foydalanuvchi o'rnatadi (rust-analyzer, pyright, tsserver) — bundle qilma (hajm/litsenziya).
- SQLite FTS5: incremental indekslash = fayl mtime+hash jadvali + `fts5` content-less/external-content jadval + FSEvents (`notify` crate) [K]. FTS5 bundled SQLite'da yoqilgan bo'lishi kerak (rusqlite `bundled` feature) [K].

## 9. Lokal saqlash
| | rusqlite 0.43.0 (2026-11-15) [V] | sqlx 0.9.1 (2026-11-18) [V] |
|---|---|---|
| Litsenziya | MIT | MIT/Apache-2.0 |
| Model | Sinxron, yengil, `bundled` / `bundled-sqlcipher` feature [K] | Async, compile-time query check, ko'p DB |
| Migratsiya | `rusqlite_migration` yoki qo'lda `user_version` [K] | `sqlx::migrate!` ichki |
Tavsiya: rusqlite (+ `spawn_blocking`/bitta writer thread, WAL). Shifrlash kerak bo'lsa SQLCipher Community — BSD-uslub, yopiq tijoriy uchun ruxsat, notice kerak, nomni primary sifatida ishlatma [V]. Lekin FileVault + Keychain'dagi kalit ko'p holda yetarli; SQLCipher build murakkabligini oshiradi [K].

## 10. Web komponent (Next.js / Vercel)
| Auth | Holat [V] | Izoh |
|---|---|---|
| Better Auth | MIT, 8187 commit; Auth.js jamoasi unga qo'shildi, yangi loyihalarga Better Auth tavsiya [V] | Self-hosted, ro'yxat/DB sizda, narx yo'q; Google OAuth va email/parol sahifada tasdiqlanmadi (docs'da bor deb o'ylayman [K]); Device Authorization plugin (RFC 8628) bor, maturity belgilanmagan [V] |
| Auth.js/next-auth | v5 hamon beta, 2026-iyul xavfsizlik yangilanishi [V search] | Yangi loyiha uchun tavsiya emas |
| Clerk | Hobby bepul 50k MRU; MFA/passkey pullik; 7 kun sessiya [V] | Vendor lock-in, SaaS |
| Supabase Auth | Free 50k MAU, 1 haftalik nofaollikda pauza, backup yo'q [V] | Postgres ham beradi |
Device pairing: desktop ilova uchun loopback + PKCE brauzer oqimi yoki RFC 8628 device code (Better Auth plugin) — ikkalasi ham mumkin; HAMZA local-first bo'lgani uchun web akkaunt ixtiyoriy bo'lsin.

## 11. Telegram, Instagram, Google
| Servis | Fakt [V] | Xulosa |
|---|---|---|
| Telegram Bot API | Bot, foydalanuvchi akkauntiga kirish yo'q | Xavfsiz, lekin shaxsiy chatlarni o'qimaydi |
| TDLib (MTProto) | Boost Software License 1.0 [V]; o'z `api_id` shart; Telegram API Terms: foydalanuvchi bilimisiz harakat, "ghost mode" taqiq; §1.5 Telegram ma'lumotlarini AI/ML o'qitish/deploy uchun ishlatish taqiqlangan | Shaxsiy akkaunt + AI = ToS xavfi, ban xavfi; LLM'ga chat mazmunini berish §1.5 bilan to'qnashishi mumkin -> yuridik ehtiyotkorlik |
| Instagram Graph / IG Login | Faqat professional akkaunt; Advanced Access uchun App Review + Business Verification; messaging 24 soat oynasi [V] | Shaxsiy akkaunt qo'llab-quvvatlanmaydi; shaxsiy DM yordamchisi uchun yaroqsiz |
| Google OAuth (desktop) | Loopback `127.0.0.1:port` + PKCE S256; desktop client_secret maxfiy emas [V] | Standart yo'l |
| Gmail scope'lar | `gmail.readonly/modify/compose/metadata` = restricted; `gmail.send` = sensitive; restricted + server orqali -> yillik CASA [V]; faqat o'zing/tanish foydalanuvchilar uchun verification kerak emas ("unverified app" ekrani) [V] | Local-first (token va ma'lumot faqat qurilmada, serversiz) bo'lsa CASA talabi "third-party server" shartiga tushmasligi mumkin [V qisman], lekin ommaviy tarqatishda baribir verification kerak |
7-kunlik Testing-rejim refresh token cheklovi va 100 foydalanuvchi chegarasi — bu sessiyada tasdiqlanmadi [K].

## Recommendation
1. Tauri 2.13 + React/TS; Rust core; capabilities'ni minimal (frontend'ga fs/shell keng ruxsat berma); remote URL'ga IPC yo'q.
2. Swift: signed helper sidecar (JSON-RPC) uzoq yashovchi/TCC'li ishlar uchun; objc2 oddiy chaqiruvlar uchun. swift-bridge'dan qoch (0.1.x).
3. Sirlar: Keychain (security-framework/keyring). Stronghold ishlatma.
4. DB: rusqlite + FTS5 (bundled), WAL; SQLCipher faqat talab bo'lsa.
5. PDF: pypdfium2/pdfium-render + pypdf; PyMuPDF yo'q. LibreOffice ixtiyoriy tashqi bog'liqlik.
6. Distribution: dev bosqichida ad-hoc; ommaviy tarqatishdan oldin $99 Developer ID + notarization. Updater kalitini zaxiralab saqla.
7. Web auth: Better Auth (self-host) — sinov asosida; Clerk/Supabase muqobil.
8. Google: loopback+PKCE; boshida faqat `gmail.send`/minimal scope; restricted scope'ni kechiktir.
9. Telegram: avval Bot API; TDLib faqat ToS/§1.5 ni ko'rib chiqqandan keyin. Instagram: professional akkaunt bo'lmasa chiqarib tashla.

## macOS limitations (public API'lar nima QILA OLMAYDI)
- TCC ruxsatlarini (Accessibility, Screen Recording, Full Disk Access, Automation, Microphone) dasturiy ravishda BERIB bo'lmaydi; faqat so'rash/prompt ko'rsatish yoki Settings sahifasini ochish mumkin. Full Disk Access uchun prompt API yo'q — foydalanuvchi qo'lda qo'shadi [K]. `tccutil reset` faqat o'z ilovang ruxsatini tiklaydi [K]. MDM (PPPC profile) tashqari.
- Boshqa ilovalarning sandbox ma'lumotlari, SIP-himoyalangan joylar, boshqa foydalanuvchi process'lari yopilmaydi/o'qilmaydi.
- Memory pressure/purgeable aniq qiymati va APFS clone'ning haqiqiy bandligi to'liq aniqlanmaydi.
- Ad-hoc imzoda TCC/Keychain identity build'lar orasida beqaror bo'lishi mumkin [K].

## Risks / unknowns
- macOS 27 va Rust 1.100, Node 23 uchun Tauri 2.13 mosligi sinalmadi; Gatekeeper xatti-harakati macOS 27'da tekshirilmadi.
- Python sidecar (PyInstaller) imzolash/notarization oqimi sinalmadi — erta prototip kerak.
- Tauri vs Electron RAM raqamlari bu sessiyada o'lchanmadi; faqat umumiy bilim.
- Flutter, pdf.js, jwalk, tree-sitter grammar, LSP crate'lar versiya/litsenziyasi to'liq tekshirilmadi.
- Apple $99 narxi va ScreenCaptureKit/AX Apple docs sahifalari o'qilmadi (JS/404).
- Better Auth: Google OAuth/email-parol/"device pairing" yetuklik darajasi docs orqali tasdiqlanmadi.
- Google Testing-mode refresh token muddati va foydalanuvchi limiti tasdiqlanmadi.
- PyPI "PyMuPDF 2.2" versiyasi g'alati — aniq raqam tasdiqlanmadi (litsenziya ma'lumoti esa ishonchli).

## Sources (ochilgan)
- https://github.com/tauri-apps/tauri/releases
- https://v2.tauri.app/develop/sidecar/
- https://v2.tauri.app/distribute/sign/macos/
- https://v2.tauri.app/security/capabilities/
- https://v2.tauri.app/plugin/stronghold (qidiruv natijasi)
- https://github.com/pymupdf/PyMuPDF ; https://pypi.org/pypi/PyMuPDF/json
- https://github.com/Brendonovich/swift-rs ; https://github.com/chinedufn/swift-bridge
- https://github.com/hwchen/keyring-rs ; https://github.com/GuillaumeGomez/sysinfo
- crates.io API: trash, rusqlite, jwalk, swift-bridge, swift-rs, keyring, sysinfo, objc2, security-framework, pdfium-render, tree-sitter, tauri-plugin-stronghold, sqlx, tauri-plugin-global-shortcut, tauri-plugin-updater
- https://registry.npmjs.org/pptxgenjs/latest ; https://registry.npmjs.org/docx/latest
- https://pypi.org/pypi/{python-docx,openpyxl,pypdf,pdfplumber,pypdfium2}/json
- https://www.libreoffice.org/download/download-libreoffice/
- https://github.com/electron/electron/releases
- https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification
- https://developers.google.com/identity/protocols/oauth2/native-app
- https://developers.google.com/workspace/gmail/api/auth/scopes ; https://support.google.com/cloud/answer/13463073
- https://core.telegram.org/tdlib ; https://core.telegram.org/api/terms ; https://github.com/tdlib/td/blob/master/LICENSE_1_0.txt
- https://developers.facebook.com/docs/instagram-platform/overview
- https://github.com/better-auth/better-auth ; https://www.better-auth.com/docs/plugins/device-authorization ; https://better-auth.com/blog/authjs-joins-better-auth (qidiruv)
- https://clerk.com/pricing ; https://supabase.com/pricing
- https://www.zetetic.net/sqlcipher/open-source/
- https://developer.apple.com/news/?id=saqachfa ; https://www.macrumors.com/2024/08/06/macos-sequoia-gatekeeper-security-change/ (qidiruv natijalari)
- https://developer.apple.com/support/compare-memberships/ (narx ko'rinmadi)
