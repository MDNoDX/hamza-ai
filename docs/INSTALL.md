# HAMZAʼni oʻrnatish · Installing HAMZA

[Oʻzbekcha](#oʻzbekcha) · [English](#english)

## Oʻzbekcha

**Kerak:** Apple silicon Mac (M1 yoki yangiroq), macOS 13+, 8 GB xotira (16 GB tavsiya etiladi).

### 1-usul: tayyor ilova (DMG)
1. Loyihaning GitHub sahifasida **Releases** boʻlimidan `.dmg` faylni yuklang (agar chiqarilgan boʻlsa).
2. Uni oching va HAMZAʼni **Applications** papkasiga torting.
3. Birinchi ochishda macOS «tekshirib boʻlmadi» deydi, chunki ilova Apple tomonidan notarizatsiya
   qilinmagan. **System Settings → Privacy & Security → Open Anyway** ni bosing. Buni faqat faylni
   oʻzingiz ishongan sahifadan olgan boʻlsangiz qiling.

### 2-usul: koddan yigʻish (bitta buyruq)
```bash
git clone <repo manzili> hamza-ai && cd hamza-ai && scripts/install.sh
```
Skript avval Macʼni tekshiradi, yetishmagan narsani oʻrnatishdan oldin **soʻraydi**, ilovani yigʻadi
va Applicationsʼga qoʻyadi. Faqat tekshirish uchun: `scripts/install.sh --check`. Birinchi yigʻish
10 daqiqacha va 5–10 GB joy oladi; keyin `cargo clean` bilan boʻshatiladi.

### Model ulash (bittasi yetadi)
- **Shu Macʼda (maxfiy, internetsiz):** [Ollama](https://ollama.com/download)ʼni oʻrnating va
  Terminalʼda `ollama pull qwen3:8b` (16 GB xotira) yoki `ollama pull qwen3:4b` (8 GB) ni bajaring.
- **Bulut (Macʼni band qilmaydi):** HAMZA → Sozlamalar → Provayderlar boʻlimida API kalitni kiriting.
  Kalit faqat macOS Keychainʼda saqlanadi.

### Ovoz bilan ishlatish
1. **Ovoz** sahifasini oching va nutq modellarini tanlang (odatda oʻchiq): biri gapingizni matnga
   aylantiradi, biri javobni oʻqiydi. Bulut modeli tanlansa, ovozingiz oʻsha provayderga yuboriladi.
2. **Suhbatni boshlash** tugmasini yoki istalgan ilovada **⌥ Space** ni bosing va gapiring. HAMZA javobni
   ovozda aytadi va yana tinglaydi. Tugmani Sozlamalar → Fon rejimida almashtirish mumkin.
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
Sozlamalar → Fon rejimida «Mac yonganda ishga tushsin» ni oʻchiring, HAMZAʼdan chiqing va
`HAMZA.app` ni Trashʼga tashlang. Maʼlumotlar: `~/Library/Application Support/ai.hamza.desktop`.

## English

**Needs:** an Apple silicon Mac (M1 or newer), macOS 13+, 8 GB of memory (16 GB recommended).

### Option 1: ready-made app (DMG)
1. Download the `.dmg` from **Releases** on the project's GitHub page (when one is published).
2. Open it and drag HAMZA to **Applications**.
3. The first time, macOS says it could not verify the app, because it is not notarized by Apple. Go to
   **System Settings → Privacy & Security → Open Anyway**. Do this only if the file came from a page
   you trust.

### Option 2: build from source (one command)
```bash
git clone <repo url> hamza-ai && cd hamza-ai && scripts/install.sh
```
The script checks the Mac, **asks** before installing anything that is missing, builds the app and puts
it in Applications. To only check: `scripts/install.sh --check`. The first build takes about 10 minutes
and 5–10 GB of disk space, which `cargo clean` frees again.

### Connect a model (one is enough)
- **On this Mac (private, offline):** install [Ollama](https://ollama.com/download), then run
  `ollama pull qwen3:8b` (16 GB of memory) or `ollama pull qwen3:4b` (8 GB) in Terminal.
- **Cloud (uses no Mac memory):** HAMZA → Settings → Providers, add an API key. It is stored only in
  the macOS Keychain.

### Using your voice
1. Open the **Voice** page and choose the speech models (off by default): one turns your speech into
   text, one reads replies aloud. With a cloud model your voice is sent to that provider.
2. Press **Start conversation**, or **⌥ Space** in any app, and talk. HAMZA answers aloud and listens
   again. Change the key in Settings → Background mode. With headphones you can talk over HAMZA; on
   loudspeakers stop it with the button. "Stop" ends the reading, "end the conversation" closes it.
3. Calling it by name ("Hamza, …") is offered only when the speech model runs on this Mac. Today that
   needs a separate local speech server (`~/ai-voice`), which does not come with HAMZA.

### Memory
After you close the window, HAMZA stays in the menu bar and frees the window's memory a minute later. A
local model is in memory only while it answers and for a few minutes after.

### Optional
`brew install ffmpeg poppler` for the GIF/audio studio and reading PDFs.

### Uninstall
Turn off "Start HAMZA when the Mac starts" in Settings → Background mode, quit HAMZA and move
`HAMZA.app` to the Trash. Data: `~/Library/Application Support/ai.hamza.desktop`.
