# HAMZAʼni oʻrnatish · Installing HAMZA

**Oʻzbekcha:** [Mac](#oʻzbekcha) · [Windows](#windows-oʻzbekcha) — **English:** [Mac](#english) · [Windows](#windows-english)

**Hozircha ishlab chiquvchilar sinovi; ommaviy imzolangan oʻrnatuvchilar mavjud emas.**
**Developer preview only; signed public installers are not yet available.** See [release gate](RELEASE_GATE.md).

## Oʻzbekcha

**Kerak:** Apple silicon Mac (M1 yoki yangiroq), macOS 13+, 8 GB xotira (16 GB tavsiya etiladi).

### 1-usul: tayyor ilova (DMG)
1. Loyihaning GitHub sahifasida **Releases** boʻlimidan `.dmg` faylni yuklang (agar chiqarilgan boʻlsa).
2. Nashrda Developer ID noshiri va notarizatsiya holati koʻrsatilganini tekshiring.
3. Nashr sahifasidagi SHA-256 bilan faylni tekshiring: `shasum -a 256 <fayl>`. Imzolangan va
   notarizatsiyadan oʻtgan versiyani kuting. macOS ilovani ishonchsiz deb topsa, ochmang,
   GitHubʼda xabar bering. Himoya sozlamalarini oʻzgartirmang.
4. Tekshiruvlar muvaffaqiyatli boʻlsagina DMGʼni oching va HAMZAʼni **Applications** papkasiga torting.
   Ilovani ishga tushirishdan oldin `spctl --assess --type execute --verbose=4 /Applications/HAMZA.app`
   qabul qilganini va noshir mosligini tekshiring.

### 2-usul: koddan yigʻish (mahalliy sinov)
```bash
git clone https://github.com/MDNoDX/hamza-ai.git hamza-ai && cd hamza-ai
scripts/install.sh --check
```
Kodni koʻrib chiqib, `scripts/install.sh` ni bajaring. Agar tizim himoyasi toʻssa, toʻxtang.
Mahalliy ishlab chiqish uchun; bu umumiy tarqatish uchun tayyor paket emas.
Skript avval Macʼni tekshiradi, yetishmagan narsani oʻrnatishdan oldin **soʻraydi**, ilovani yigʻadi
va Applicationsʼga qoʻyadi. Faqat tekshirish uchun: `scripts/install.sh --check`. Birinchi yigʻish
10 daqiqacha va 5–10 GB joy oladi; keyin `cargo clean` bilan boʻshatiladi.

### Model ulash (bittasi yetadi)
- **Shu Macʼda (maxfiy, internetsiz):** [Ollama](https://ollama.com/download)ʼni oʻrnating va
  Terminalʼda `ollama pull qwen3:8b` (16 GB xotira) yoki `ollama pull qwen3:4b` (8 GB) ni bajaring.
  Sifat modelga bogʻliq: sinovda `qwen3:8b` oʻzbekcha vazifalarning koʻpida xato qildi, `qwen3:4b`
  sinalmagan. Muhim matnni oʻzingiz tekshiring.
  Ollama roʻyxatidagi **bulut modellari** (`…:cloud`, `…-cloud`) bu yerda ishlamaydi: ular suhbatni
  ollama.com ga yuboradi, shuning uchun HAMZA ularni mahalliy deb koʻrsatmaydi. Ollamaʼning oʻzida ham
  oʻchirib qoʻyish uchun uni `OLLAMA_NO_CLOUD=1` bilan ishga tushiring.
- **Bulut (Macʼni band qilmaydi):** HAMZA → Sozlamalar → Modellar boʻlimida API kalitni kiriting.
  Kalit faqat macOS Keychainʼda saqlanadi.

### Ovoz bilan ishlatish
1. **Ovoz** sahifasini oching va nutq modellarini tanlang (odatda oʻchiq): biri gapingizni matnga
   aylantiradi, biri javobni oʻqiydi. Bulut modeli tanlansa, ovozingiz oʻsha provayderga yuboriladi.
2. **Suhbatni boshlash** tugmasini yoki istalgan ilovada **⌥ Space** ni bosing va gapiring. HAMZA javobni
   ovozda aytadi va yana tinglaydi. Tugmani Sozlamalar → Umumiy → Fon rejimida almashtirish mumkin.
   Quloqchin bilan HAMZAning gapini boʻlsangiz ham boʻladi; karnayda uni tugma bilan toʻxtating.
   «Toʻxta» — oʻqishni toʻxtatadi, «Suhbatni tugat» — suhbatni yopadi.
3. «Hamza, …» deb nom bilan chaqirish faqat nutq modeli shu Macʼda ishlasa yoqiladi. Hozir buning
   uchun alohida mahalliy nutq serveri kerak (`~/ai-voice`); u HAMZA bilan birga kelmaydi.

### Xotira
Oyna yopilgach, HAMZA menyu satrida qoladi va bir daqiqadan keyin oyna xotirasini boʻshatadi. Mahalliy
model faqat javob berayotganda va undan keyin bir necha daqiqa xotirada turadi.

### Ixtiyoriy
`brew install ffmpeg poppler` — GIF/audio studiyasi va PDF oʻqish uchun.

### Oʻchirish
Sozlamalar → Umumiy → Fon rejimida «Mac yonganda ishga tushsin» ni oʻchiring, HAMZAʼdan chiqing va
`HAMZA.app` ni Trashʼga tashlang. Maʼlumotlar: `~/Library/Application Support/ai.hamza.desktop`.
API kalitlar Keychainʼda qoladi: oldin ularni HAMZA → Sozlamalarʼda oʻchiring yoki Keychain Accessʼda
`ai.hamza.desktop` deb qidirib oʻchiring.

### Qayta oʻrnatish
Maʼlumotlar papkasi oʻchirilib, Keychain yozuvi qolgan boʻlsa, HAMZA xavfsizlik uchun ruxsat kerak
boʻlgan amallarni toʻsadi. **Faollik** sahifasidagi «HAMZA qayta oʻrnatilgan, yangi jurnal boshlansin»
tugmasini bosing. Maʼlumotlarni oʻzingiz oʻchirmagan boʻlsangiz, bosmang. Papkaning eski nusxasi
qaytarilsa, bu tugma chiqmaydi va amallar toʻsilgan holda qoladi.

## Windows (oʻzbekcha)

**Kerak:** Windows 10 yoki 11 (x64), 8 GB xotira (16 GB tavsiya etiladi). Windows versiyasi yangi:
xato koʻrsangiz, GitHubʼda issue oching.

### 1-usul: tayyor oʻrnatuvchi
1. **Releases** boʻlimidan `HAMZA_…_x64-setup.exe` faylni yuklang (agar chiqarilgan boʻlsa).
2. Oʻrnatuvchi administrator huquqisiz, oʻzbek tilini tanlash imkoniyati bilan ishlashga moʻljallangan.
3. Oʻrnatuvchini ochishdan oldin `Get-FileHash <fayl> -Algorithm SHA256` bilan
   `SHA256SUMS-windows.txt` ni solishtiring; `Get-AuthenticodeSignature <fayl>` holati
   `Valid` va nashrda koʻrsatilgan noshirga mos boʻlishi kerak. SmartScreen yoki boshqa himoya
   ogohlantirsa, oʻrnatishni toʻxtating va xabar bering. Himoyani chetlab oʻtmang.

4. Tekshiruvlar muvaffaqiyatli boʻlsagina oʻrnatuvchini oching. HAMZA oynasi uchun Microsoft Edge WebView2 kerak. Windows 11 va yangilangan Windows 10 da u bor;
   boʻlmasa, oʻrnatuvchi uni Microsoftʼdan yuklab oladi, buning uchun **internet kerak**.

### 2-usul: koddan yigʻish (PowerShell)
```powershell
git clone https://github.com/MDNoDX/hamza-ai.git; cd hamza-ai; .\scripts\install.ps1 -Check
```
Kodni koʻrib chiqing. Mavjud PowerShell siyosati ruxsat bersa, `.\scripts\install.ps1`
ni ishga tushiring; aks holda toʻxtang. Mahalliy sinov, tarqatish uchun emas.
Skript yetishmagan vositalarni (Rust, Node.js, pnpm, Visual Studio C++ build tools) winget bilan,
har birini **soʻrab** oʻrnatadi. Yuqoridagi `-Check` hech narsa oʻrnatmaydi.

### Macʼdan farqlari
- Chaqirish tugmasi — **Alt+Space**. Band boʻlsa, Sozlamalar → Umumiy → Fon rejimida almashtiring.
- Kalitlar Windows Credential Managerʼda, yaratilgan fayllar `Documents\HAMZA` va `Videos\HAMZA` da.
- Oyna yopilgach, HAMZA soat yonidagi belgilar orasida qoladi.
- Ixtiyoriy: `winget install Ollama.Ollama`, `winget install Gyan.FFmpeg` (studiya),
  `winget install oschwartz10612.Poppler` (PDF).
- Tarmoqdagi umumiy papkalar (`\\server\…`) xavfsizlik uchun ochilmaydi.

### Oʻchirish
Settings → Apps → Installed apps → HAMZA → Uninstall. Maʼlumotlar: `%APPDATA%\ai.hamza.desktop`
(oʻchirish oynasidagi belgi bilan ular ham oʻchadi). API kalitlar Credential Managerʼda qoladi: oldin
ularni HAMZA → Sozlamalarʼda oʻchiring yoki Credential Manager → Windows Credentials boʻlimida
`ai.hamza.desktop` yozuvlarini oʻchiring. Qayta oʻrnatishda jurnal haqida soʻralsa, yuqoridagi
«Qayta oʻrnatish» boʻlimiga qarang.

## English

**Needs:** an Apple silicon Mac (M1 or newer), macOS 13+, 8 GB of memory (16 GB recommended).

### Option 1: ready-made app (DMG)
1. Download the `.dmg` from **Releases** on the project's GitHub page (when one is published).
2. Confirm the release lists the Developer ID publisher and notarization status.
3. Compare `shasum -a 256 <file>` with the release checksum. Wait for a signed, notarized
   release; if macOS reports that the app is untrusted, stop and report the problem.
   Leave security settings unchanged.
4. Only after verification succeeds, open the DMG and drag HAMZA to **Applications**.
   Before first launch, check `spctl --assess --type execute --verbose=4 /Applications/HAMZA.app`
   accepts it and reports the expected publisher.

### Option 2: build from source (local QA)
```bash
git clone https://github.com/MDNoDX/hamza-ai.git hamza-ai && cd hamza-ai
scripts/install.sh --check
```
Review the source before running `scripts/install.sh`. Stop if OS protection blocks it.
Local development only; this does not produce a publicly distributable package.
The script checks the Mac, **asks** before installing anything that is missing, builds the app and puts
it in Applications. To only check: `scripts/install.sh --check`. The first build takes about 10 minutes
and 5–10 GB of disk space, which `cargo clean` frees again.

### Connect a model (one is enough)
- **On this Mac (private, offline):** install [Ollama](https://ollama.com/download), then run
  `ollama pull qwen3:8b` (16 GB of memory) or `ollama pull qwen3:4b` (8 GB) in Terminal.
  How good it is depends on the model: in our test `qwen3:8b` got most Uzbek tasks wrong, and
  `qwen3:4b` was not tested. Check important text yourself.
  Ollama's own **cloud models** (`…:cloud`, `…-cloud`) do not work here: they send the conversation to
  ollama.com, so HAMZA does not show them as local. To turn them off in Ollama too, start it with
  `OLLAMA_NO_CLOUD=1`.
- **Cloud (uses no Mac memory):** HAMZA → Settings → Models, add an API key. It is stored only in
  the macOS Keychain.

### Using your voice
1. Open the **Voice** page and choose the speech models (off by default): one turns your speech into
   text, one reads replies aloud. With a cloud model your voice is sent to that provider.
2. Press **Start conversation**, or **⌥ Space** in any app, and talk. HAMZA answers aloud and listens
   again. Change the key in Settings → General → Background mode. With headphones you can talk over HAMZA; on
   loudspeakers stop it with the button. "Stop" ends the reading, "end the conversation" closes it.
3. Calling it by name ("Hamza, …") is offered only when the speech model runs on this Mac. Today that
   needs a separate local speech server (`~/ai-voice`), which does not come with HAMZA.

### Memory
After you close the window, HAMZA stays in the menu bar and frees the window's memory a minute later. A
local model is in memory only while it answers and for a few minutes after.

### Optional
`brew install ffmpeg poppler` for the GIF/audio studio and reading PDFs.

### Uninstall
Turn off "Start HAMZA when the Mac starts" in Settings → General → Background mode, quit HAMZA and move
`HAMZA.app` to the Trash. Data: `~/Library/Application Support/ai.hamza.desktop`.
API keys stay in the Keychain: remove them in HAMZA → Settings first, or search for `ai.hamza.desktop`
in Keychain Access and delete the items.

### Installing again
When the data folder was deleted but the Keychain item stayed, HAMZA blocks every action that needs
approval, for safety. Press "I reinstalled HAMZA, start a new log" on the **Activity** page. Do not
press it if you did not delete the data yourself. After restoring an old copy of the folder the button
is not offered and actions stay blocked.

## Windows (English)

**Needs:** Windows 10 or 11 (x64), 8 GB of memory (16 GB recommended). The Windows version is new:
please open an issue when something is wrong.

### Option 1: ready-made installer
1. Download `HAMZA_…_x64-setup.exe` from **Releases** (when one is published).
2. The installer is designed for per-user installation without administrator rights.
3. Before opening it, compare `Get-FileHash <file> -Algorithm SHA256` against
   `SHA256SUMS-windows.txt`. Check that `Get-AuthenticodeSignature <file>` reports `Valid`
   and matches the publisher listed in the release. If SmartScreen or another protection
   warns, stop and report the problem. Do not override it.

4. Open the installer only after the checks pass. HAMZA's window needs Microsoft Edge WebView2. Windows 11 and an updated Windows 10 have it;
   otherwise the installer downloads it from Microsoft, which **needs the internet**.

### Option 2: build from source (PowerShell)
```powershell
git clone https://github.com/MDNoDX/hamza-ai.git; cd hamza-ai; .\scripts\install.ps1 -Check
```
Review the source. If permitted by the existing PowerShell policy, run `.\scripts\install.ps1`;
otherwise stop. Local developer QA only, not for distribution.
The script installs missing tools (Rust, Node.js, pnpm, Visual Studio C++ build tools) with winget and
**asks** before each one. The `-Check` command above does not install anything.

### What differs from the Mac
- The key that calls HAMZA is **Alt+Space**. If it is taken, change it in Settings → General → Background mode.
- Keys are in the Windows Credential Manager; new files go to `Documents\HAMZA` and `Videos\HAMZA`.
- After you close the window, HAMZA stays among the icons next to the clock.
- Optional: `winget install Ollama.Ollama`, `winget install Gyan.FFmpeg` (studio),
  `winget install oschwartz10612.Poppler` (PDF).
- Shared network folders (`\\server\…`) are refused for safety.

### Uninstall
Settings → Apps → Installed apps → HAMZA → Uninstall. Data: `%APPDATA%\ai.hamza.desktop` (the check box
in the uninstaller removes it too). API keys stay in the Credential Manager: remove them in HAMZA →
Settings first, or delete the `ai.hamza.desktop` entries under Credential Manager → Windows
Credentials. If HAMZA asks about the log after installing again, see "Installing again" above.
