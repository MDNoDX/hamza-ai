<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128@2x.png" alt="" width="96">

# HAMZA

**Oʻzbekcha gaplashadigan shaxsiy AI yordamchi — Mac va Windows uchun.**
A personal, local-first AI companion that speaks Uzbek. For Mac and Windows.

[Oʻrnatish · Install](docs/INSTALL.md) · [Oʻzbekcha](#oʻzbekcha) · [English](#english) · [Holat · Status](docs/PROJECT_STATUS.md)

<img src="docs/screenshots/home.webp" alt="HAMZA bosh sahifasi · Home page" width="860">

</div>

## Oʻzbekcha

HAMZA kompyuteringizda ishlaydi, siz bilan oʻzbekcha gaplashadi va ish bajaradi: fayl topadi, hujjat
oʻqiydi, eslatma qoʻyadi, internetdan qidiradi. Xavfli amaldan oldin har doim sizdan soʻraydi.

| Imkoniyat | Nima qiladi |
|---|---|
| **Jonli suhbat** | Istalgan ilovada **⌥ Space** (Windowsʼda **Alt+Space**) ni bosib gapiring: tinglaydi, ovozda javob beradi, yana tinglaydi |
| **Suhbat** | Ollama orqali shu kompyuterdagi model yoki oʻzingizning bulut kalitingiz; odatda faqat bepul modellar |
| **Koʻnikmalar** | 13 ta tayyor: tarjimon, xat yozuvchi, kun rejasi, ustoz va boshqalar. Oʻzingiz yozasiz yoki `SKILL.md` qoʻshasiz |
| **Kompyuter** | Jonli koʻrsatkichlar, diskni tozalash (faqat savatga), nusxa fayllar, ilovalar |
| **Hujjatlar** | PDF, Word, Excel, PowerPoint oʻqish; Word va Excel yaratish |
| **Internet** | Sahifani manbasi bilan qisqacha aytib berish; oʻz Brave kalitingiz bilan qidiruv |
| **Studiya** | Oʻrnatilgan ffmpeg bilan GIF, audio va video |
| **Eslatmalar** | Bir martalik va takrorlanadigan, tizim bildirishnomasi bilan |

<p align="center">
  <img src="docs/screenshots/voice.webp" alt="Jonli ovoz · Live voice" width="49%">
  <img src="docs/screenshots/chat.webp" alt="Suhbat · Chat" width="49%">
  <img src="docs/screenshots/skills.webp" alt="Koʻnikmalar · Skills" width="49%">
  <img src="docs/screenshots/computer.webp" alt="Kompyuter · Computer" width="49%">
</p>

**Maxfiylik.** API kalitlar faqat macOS Keychain yoki Windows Credential Managerʼda turadi. Mahalliy
model tanlansa, suhbat kompyuterdan chiqmaydi. Telemetriya yoʻq.

**Xavfsizlik.** Har bir amal ruxsat tekshiruvidan oʻtadi va jurnalga yoziladi. Oʻchirish — savatga
koʻchirish degani.

**Hozirgi cheklovlar.** Mahalliy modellarning oʻzbekchasi hali kuchsiz, tabiiy ovoz uchun bulut nutq
modeli kerak. Windows versiyasi yangi va kam sinalgan. Toʻliq roʻyxat:
[KNOWN_ISSUES](docs/KNOWN_ISSUES.md).

## English

HAMZA runs on your computer, talks with you in Uzbek or English and gets things done: finds files,
reads documents, sets reminders, searches the web. It always asks before anything risky.

| Feature | What it does |
|---|---|
| **Live conversation** | Press **⌥ Space** (**Alt+Space** on Windows) in any app and talk: it listens, answers aloud and listens again |
| **Chat** | A model on this computer through Ollama, or your own cloud key; only free models by default |
| **Skills** | 13 ready-made (translator, letters, day plan, tutor…), your own, or any `SKILL.md` file |
| **Computer** | Live readings, disk cleanup (to the Trash only), duplicate files, apps |
| **Documents** | Reads PDF, Word, Excel and PowerPoint; creates Word and Excel files |
| **Internet** | Sums up a page with its source; web search with your own Brave key |
| **Studio** | GIF, audio and video with your installed ffmpeg |
| **Reminders** | One-time and repeating, as system notifications |

**Private.** API keys live only in the macOS Keychain or the Windows Credential Manager. With a local
model the conversation never leaves the computer. No telemetry.

**Safe.** Every action goes through a policy gate and an audit log. Deleting means moving to the Trash
or the Recycle Bin.

**Limits today.** Local models are still weak in Uzbek, and a natural voice needs a cloud speech model.
The Windows version is new and little tested. Full list: [KNOWN_ISSUES](docs/KNOWN_ISSUES.md).

## Holat va reja · Status and plan

**Holat: ishlab chiquvchilar uchun sinov versiyasi (2027-yil yanvar).** Hozircha faol ishlab chiqish
va ommaviy reliz toʻxtatilgan. Lokal oʻzbekcha javob sifati, haqiqiy Windows va mikrofon sinovlari,
imzolangan oʻrnatuvchi fayllar hali yakunlanmagan. Mavjud kod keyinchalik davom ettirish uchun saqlangan.

**Status: developer preview (January 2027).** Active development and public release are on hold.
Local Uzbek answer quality, real Windows and microphone acceptance, and signed installers are
not yet complete. The source is preserved for future work.

[Keyingi qadamlar · Next steps](docs/NEXT_STEPS.md) · [Yoʻl xaritasi · Roadmap](docs/product/UPDATED_MASTER_ROADMAP.md) · [Arxitektura · Architecture](docs/architecture/ARCHITECTURE.md)

## Tez boshlash · Quick start

**Hozircha faqat ishlab chiquvchilar uchun.** Ommaviy imzolangan oʻrnatuvchi hali yoʻq.
**Developer preview only.** No signed public installer is available yet.

macOS (Apple silicon):

```bash
git clone https://github.com/MDNoDX/hamza-ai.git && cd hamza-ai
# Review scripts/install.sh first.
scripts/install.sh --check
```

Windows 10/11 (PowerShell):

```powershell
git clone https://github.com/MDNoDX/hamza-ai.git; cd hamza-ai; .\scripts\install.ps1 -Check
```

Macʼda ham kodni koʻrib chiqib, `scripts/install.sh` ni bajaring.
On Mac, review the source before running `scripts/install.sh`. Stop if OS protection blocks it.
Windowsʼda avval tekshiring; siyosat ruxsat etsa, kodni koʻrib chiqib `.\scripts\install.ps1` ni ishga tushiring.
On Windows, review the source and run `.\scripts\install.ps1` only if your existing policy allows it; otherwise stop.
Ikkala skript ham biror narsani oʻrnatishdan oldin soʻraydi. Tayyor oʻrnatuvchi fayllar chiqarilganda
**Releases** boʻlimida faqat imzo va haqiqiy qurilma sinovidan keyin turadi. · Both scripts ask before installing anything. Ready-made installers
will be on **Releases** only after signing and real-device acceptance. See [release gate](docs/RELEASE_GATE.md). Details: [docs/INSTALL.md](docs/INSTALL.md).

## Development

Tauri 2, Rust, React 19, TypeScript (strict). Needs Rust 1.92+, Node 22/24 and pnpm 12, plus the Xcode
command line tools on a Mac or the Visual Studio C++ build tools on Windows.

```bash
pnpm install
pnpm tauri dev         # run the app
scripts/check.sh all   # every check: format, clippy, tests, types
```

| Path | What |
|---|---|
| `apps/desktop` | The app: React page in `src/`, Tauri shell in `src-tauri/` |
| `crates/` | The Rust core: policy, audit, database, agent, providers, voice, tools |
| `packages/` | Design tokens and components (`ui`), generated IPC types (`ipc-types`) |
| `scripts/` | Install, build, checks, license gate, screenshots |
| `docs/` | [Index of all documents](docs/README.md) |

Yordam bermoqchimisiz? · Want to help? [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md)

## License

[MIT](LICENSE). Libraries and models keep their own licenses:
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).
