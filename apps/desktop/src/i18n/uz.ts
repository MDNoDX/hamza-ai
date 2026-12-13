/**
 * Uzbek (Latin) catalog — the SOURCE OF TRUTH for message keys. `en.ts` must have the same shape.
 *
 * Orthography: modern Uzbek Latin. Use oʻ / gʻ with U+02BB (ʻ) and the tutuq belgisi ʼ (U+02BC),
 * e.g. "maʼlumot", "oʻchirish", "gʻoya". Never ASCII ' or ` or typographic quotes in these places.
 * (quality.test.ts enforces it.)
 *
 * Plurals: a key `x.one` + `x.other` is a plural pair, used as `plural("x", n)`; `{count}` is
 * filled in automatically. Placeholders are `{name}`; both languages must use the same ones.
 *
 * Glossary (keep wording consistent):
 *   settings       = sozlamalar            capability  = imkoniyat
 *   permission     = ruxsat                registry    = reyestr
 *   approval       = tasdiq(lash)          core        = yadro
 *   task           = vazifa                build       = versiya
 *   activity       = faollik               audit log   = audit jurnali
 *   model          = model                 record      = yozuv
 *   provider       = provayder             risk        = xavf
 *   connected      = ulangan               planned     = rejada
 *   unavailable    = mavjud emas           memory      = xotira (HAMZA eslab qolgani)
 *   storage        = disk                  skills      = koʻnikmalar
 *   undo           = bekor qilish          helper      = yordamchi
 * Terms kept as is: HAMZA, Ollama, Anthropic, API, macOS, Mac, Keychain, GIF, ID, URL, JSON,
 * MCP, CPU, RAM, GPU, SQLite, WAL, FTS5 (see the allow-list in quality.test.ts).
 */
export const uz = {
  common: {
    loading: "Yuklanmoqda…",
    notRegistered: "Roʻyxatda yoʻq",
    unknownError: "nomaʼlum xato",
  },

  nav: {
    skipLink: "Asosiy qismga oʻtish",
    primary: "Asosiy",
    brandHome: "HAMZA — bosh sahifa",
    sectionPages: "{section} sahifalari",
    shortcut: "{section} (⌘{n})",
    sections: {
      home: "Bosh sahifa",
      ask: "Suhbat",
      tasks: "Vazifalar",
      studio: "Studiya",
      mac: "Mac",
      projects: "Loyihalar",
      settings: "Sozlamalar",
    },
  },

  destinations: {
    home: { title: "Bosh sahifa", summary: "Mac va HAMZA bir qarashda — faqat haqiqiy maʼlumot." },
    activity: { title: "Faollik", summary: "HAMZA faqat qoʻshiladigan audit jurnaliga yozgan har bir amal." },
    ask: {
      title: "HAMZA bilan suhbat",
      summary: "Bulutli yoki mahalliy model bilan suhbat; biror narsani oʻzgartirishdan oldin tasdiq soʻraladi.",
    },
    voice: { title: "Jonli ovoz", summary: "Bosib gaplashish va gapni boʻlish imkoniyati bilan qoʻlsiz suhbat." },
    research: { title: "Tadqiqot", summary: "Haqiqiy sahifalarni ochib, manba keltiradigan veb tadqiqot." },
    memory: {
      title: "Xotira",
      summary: "HAMZA siz va loyihalaringiz haqida nimalarni eslab qolgan — koʻrish va tahrirlash mumkin.",
    },
    tasks: { title: "Vazifalar", summary: "Ishlayotgan va navbatdagi vazifalar: jarayon koʻrsatkichi va bekor qilish." },
    studio: { title: "Ijodiy studiya", summary: "Rasm, GIF, video, audio va hujjat ishlari uchun yagona joy." },
    image: { title: "Rasm", summary: "Xotira chegarasida mahalliy rasm yaratish va tahrirlash." },
    gif: { title: "GIF", summary: "Videodan aniq oʻlcham, kadr tezligi va takrorlash maqsadi bilan GIF yaratish." },
    video: { title: "Video", summary: "Videolaringiz uchun transkript, boblar va subtitrlar." },
    audio: { title: "Audio", summary: "Yozib olish, tozalash, ovoz balandligini tekislash va matnni ovozga aylantirish." },
    documents: { title: "Hujjatlar", summary: "PDF, Word, Excel va PowerPoint fayllari — tayyor boʻlgach tekshiriladi." },
    mac: { title: "Mac boshqaruvi", summary: "Mahalliy yordamchi orqali tizim koʻrsatkichlari va ilovalarni boshqarish." },
    storage: { title: "Disk", summary: "Disk joyini nima egallaganini koʻrish va qaytariladigan tarzda tozalash." },
    files: { title: "Fayllar", summary: "Fayllarni indamay oʻchirmasdan topish va tartiblash." },
    apps: { title: "Ilovalar", summary: "Ochiq ilovalar va jarayonlarni koʻrish, keraksizini tasdiq bilan yopish." },
    browser: { title: "Brauzer", summary: "Har bir sahifani ishonchsiz maʼlumot deb biladigan avtomatik brauzer." },
    projects: { title: "Loyihalar", summary: "Ijodiy loyihalaringiz — asl fayllaringizga tegmaydi." },
    settings: { title: "Sozlamalar", summary: "Ushbu versiya, uning maʼlumotlar jildi va interfeys sozlamalari." },
    models: { title: "AI modellar", summary: "Bulutli provayderlar va mahalliy modellar — hajmi, RAM va litsenziyasi bilan." },
    integrations: { title: "Integratsiyalar", summary: "Ulangan hisoblar: minimal ruxsatlar va bir bosishda bekor qilish." },
    skills: { title: "Koʻnikmalar", summary: "Oʻrnatilgan koʻnikmalar; yaratilganlari faqat tasdiqingizdan keyin ishlaydi." },
  },

  core: {
    connecting: "Ulanmoqda…",
    connected: "Yadro ulangan",
    notConnected: "Yadro ulanmagan",
    error: "Yadro xatosi",
    refreshAria: "Yadro holatini yangilash",
    refresh: "Yangilash",
  },

  coreNotice: {
    notConnectedTitle: "Yadro ulanmagan",
    notConnectedBody:
      "Bu oyna HAMZA ilovasidan tashqarida ishlayapti, shuning uchun {subject} haqida soʻraydigan yadro yoʻq. Ilovani {command} bilan ishga tushiring.",
    errorTitle: "Yadro xatosi",
    errorBadge: "Xato",
    subjects: {
      capabilities: "imkoniyatlar",
      auditLog: "audit jurnali",
      thisBuild: "ushbu versiya",
      macMetrics: "Mac koʻrsatkichlari",
      activity: "faollik",
      roadmap: "yoʻl xaritasi",
      chat: "suhbat",
    },
  },

  status: {
    available: "Mavjud",
    missing: "Ulanmagan",
    planned: "Rejada · {phase}-bosqich",
    plannedShort: "Rejada",
    blocked: "Mavjud emas",
    needs: "Kerak: {list}",
  },

  risk: {
    READ_ONLY: "Faqat oʻqish",
    LOW: "Past xavf",
    MODIFYING: "Maʼlumotni oʻzgartiradi",
    HIGH_IMPACT: "Kuchli taʼsir",
  },

  network: {
    offline: "Internetsiz ishlaydi",
    optional: "Internet shart emas",
    required: "Internet kerak",
  },

  dependency: {
    binary: "{name} dasturi",
    api_key: "{provider} API kaliti",
    worker: "{name} ishchi jarayoni",
    permission: "{name} ruxsati",
    model: "{id} modeli",
    cloudKey: "bulutli provayder API kaliti",
    localModel: "mahalliy model (Ollama)",
  },

  capabilities: {
    core: {
      audit: {
        title: "Audit jurnali",
        description: "HAMZA bajargan har bir amalning oʻzgarmas yozuvi; zanjir yaxlitligi tekshiriladi.",
      },
    },
    chat: {
      cloud: { title: "Bulutli chat", description: "Oʻz API kalitingiz bilan bulutdagi model bilan suhbat." },
      local: { title: "Mahalliy chat", description: "Ollama orqali mahalliy model bilan suhbat." },
    },
    system: {
      metrics: {
        title: "Mac koʻrsatkichlari",
        description: "Protsessor (CPU), xotira bosimi, almashinuv xotirasi, disk va batareya.",
      },
      permissions: { title: "Maxfiylik ruxsatlari", description: "HAMZA soʻramasdan tekshira oladigan macOS ruxsatlari va Tizim sozlamalariga havolalar." },
      processes: { title: "Ochiq ilovalar va jarayonlar", description: "Ochiq ilovalar va eng band jarayonlar: protsessor va xotira." },
      time: { title: "Joriy vaqt", description: "Joriy vaqt va ilova haqida maʼlumot." },
    },
    storage: {
      scan: { title: "Diskni skanerlash", description: "Disk joyini nima egallaganini topish." },
      cleanup: {
        title: "Diskni tozalash",
        description: "Tasdiqlangan elementlarni Savatga koʻchirish; Finder orqali qaytarish mumkin.",
      },
    },
    browser: {
      research: { title: "Veb tadqiqot", description: "Sahifalarni qidirish va oʻqish, manbalar bilan hisobot berish." },
    },
    media: {
      gif: {
        title: "GIF studiyasi",
        description: "Videodan oʻlcham, kadr tezligi va takrorlash maqsadlari bilan GIF yaratish.",
      },
    },
    video: {
      generate: {
        title: "Mahalliy video yaratish",
        description: "Matn yoki rasmdan shu kompyuterda video yaratish.",
        reason: "16 GB birlashgan xotirada ishlatib boʻlmaydi.",
      },
      subtitles: {
        title: "Transkriptlar va subtitrlar",
        description: "Videoni matnga aylantirish, subtitrlarni tahrirlash va eksport qilish yoki videoga joylash.",
      },
    },
    tasks: {
      queue: {
        title: "Vazifalar navbati",
        description: "Jarayon koʻrsatkichi, bekor qilish va resurs chegaralari bilan fon vazifalari.",
      },
    },
    mac: {
      apps: { title: "Ilovani yopish", description: "Ochiq ilovani tasdiqdan soʻng yopishni soʻrash (⌘Q kabi); majburan yopmaydi." },
      open: { title: "Ilovani ochish", description: "Oʻrnatilgan ilovani nomi (bundle id) boʻyicha ochish." },
    },
    projects: {
      creative: {
        title: "Ijodiy loyihalar",
        description: "Asl fayllaringizga havola qiluvchi, ularni buzmaydigan loyiha fayllari.",
      },
    },
    image: {
      generate: {
        title: "Mahalliy rasm yaratish",
        description: "Xotira chegarasida shu kompyuterda rasm yaratish va tahrirlash.",
      },
    },
    models: {
      manage: {
        title: "Modellar menejeri",
        description: "Mahalliy modellarni rozilikdan keyin yuklab olish; hajmi, RAM va litsenziyasi koʻrsatiladi.",
      },
    },
    audio: {
      process: {
        title: "Audio vositalari",
        description: "Yozib olish, shovqinni kamaytirish, ovozni tekislash va matnni ovozda oʻqish.",
      },
    },
    voice: {
      live: { title: "Qoʻlsiz ovoz", description: "Tugma bosmasdan gapiring: gap tugashi shu Macʼda aniqlanadi, keyin tur siz tanlagan nutqni matnga aylantirish modeliga yuboriladi. HAMZA ovozda oʻqiyotganda tinglamaydi." },
      mic: {
        title: "Mikrofon",
        description: "Mac mikrofoni orqali tinglash; hozircha faqat ovoz balandligi ishlatiladi, audio saqlanmaydi.",
      },
    },
    documents: {
      office: { title: "Hujjatlar", description: "PDF, DOCX, XLSX va PPTX fayllarni oʻqish va yaratish." },
    },
    memory: {
      manage: { title: "Xotira", description: "HAMZA nimalarni eslab qolganini koʻrish, tahrirlash va eksport qilish." },
    },
    skills: {
      manage: {
        title: "Koʻnikmalar",
        description: "Koʻnikmalarni yuklash; yaratilganlarini faqat tasdiqdan keyin yoqish.",
      },
    },
    integrations: {
      connect: {
        title: "Integratsiyalar",
        description: "Hisoblarni minimal ruxsatlar bilan ulash; istalgan vaqtda bekor qilish.",
      },
    },
    notes: {
      create: { title: "Qayd yaratish", description: "HAMZA ish jildida qayd yaratish." },
    },
  },

  errors: {
    test_unsupported: "Bu provayderda modellar roʻyxati yoʻq, shuning uchun HAMZA kalitni soʻrov yubormasdan tekshira olmaydi. Tekshirish uchun qisqa xabar yuboring.",
    open_failed: "Brauzerni ochib boʻlmadi. Provayder saytini oʻzingiz oching.",
    mic_unavailable: "Mikrofon topilmadi. Mikrofon ulanganini tekshiring.",
    mic_denied: "Mikrofonga ruxsat berilmagan. Tizim sozlamalari → Maxfiylik va xavfsizlik → Mikrofon boʻlimida HAMZAʼga ruxsat bering.",
    mic_failed: "Mikrofon toʻxtab qoldi (qurilma uzilgan boʻlishi mumkin). Qayta yoqib koʻring.",
    mic_off: "Mikrofon oʻchiq yoki hech narsa yozilmadi. «Gapirish»ni bosib, keyin gapiring.",
    no_speech: "Nutq eshitilmadi. Mikrofonga yaqinroq gapirib, qayta urinib koʻring.",
    asr_off: "Nutqni matnga aylantirish yoqilmagan. Sozlamalar → Ovoz boʻlimida modelni tanlang.",
    asr_cloud_blocked: "«Faqat lokal» rejimi yoqilgan, nutqni matnga aylantirish esa bulutda ishlaydi. Rejimni oʻchiring yoki matnni yozing.",
    tts_off: "Ovozda oʻqish yoqilmagan. Sozlamalar → Ovoz boʻlimida modelni tanlang.",
    tts_cloud_blocked: "«Faqat lokal» rejimi yoqilgan, ovozda oʻqish esa bulutda ishlaydi. Rejimni oʻchiring.",
    speaker_unavailable: "Karnay (ovoz chiqarish qurilmasi) topilmadi.",
    speaker_failed: "Ovoz chiqarish toʻxtab qoldi (qurilma uzilgan boʻlishi mumkin).",
    vad_failed: "Gap tugashini aniqlovchi model ishga tushmadi. «Gapirish» tugmasidan foydalaning.",
    metrics_unavailable: "macOS tizim koʻrsatkichlarini bermadi. Birozdan keyin qayta urinib koʻriladi.",
    memory_sensitive: "Bu parol, kalit yoki karta raqamiga oʻxshaydi — bunday narsalar xotiraga saqlanmaydi.",
    export_failed: "Eksport fayli yozilmadi. «Yuklanmalar» papkasiga yozish ruxsatini tekshiring.",
    not_found: "Bu yozuv endi mavjud emas. Roʻyxat yangilandi.",
    provider_auth: "Provayder kalitni qabul qilmadi. Sozlamalarda API kalitini tekshirib, qayta kiriting.",
    not_cleanable: "Faqat Yuklanmalar, keshlar, DerivedData yoki loglar ichidagi yuqori darajadagi elementni Savatga oʻtkazish mumkin.",
    trash_failed: "Savatga oʻtkazib boʻlmadi. Element ishlatilayotgan yoki ruxsat yoʻq boʻlishi mumkin.",
    app_open_failed: "Ilova ochilmadi: u oʻrnatilganlar roʻyxatida yoʻq yoki macOS ocha olmadi.",
    app_protected: "Bu ilovani HAMZA yopmaydi (Finder, Dock yoki HAMZA oʻzi).",
    app_quit_failed: "Ilova yopilmadi: u allaqachon yopilgan yoki boshqa jarayon boʻlib qolgan.",
    not_bundled: "Bu faqat oʻrnatilgan HAMZA.app uchun ishlaydi (Ilovalar papkasidagi), ishlab chiqish nusxasi uchun emas.",
    provider_billing: "Bu provayder hisobida mablagʻ yoʻq yoki pullik tarif kerak. HAMZA boshqa provayderga oʻtadi.",
    rate_limited: "Provayder soʻrovlarni vaqtincha cheklab qoʻydi. Birozdan soʻng qayta urinib koʻring.",
    network: "Tarmoqqa ulanib boʻlmadi. Internet aloqasini tekshirib, qayta urinib koʻring.",
    timeout: "Javob oʻz vaqtida kelmadi. Qayta urinib koʻring yoki boshqa modelni tanlang.",
    cancelled: "Amal bekor qilindi. Kerak boʻlsa, uni qaytadan boshlang.",
    invalid_request: "Soʻrov notoʻgʻri tuzilgan. Matnni oʻzgartirib, qayta yuboring.",
    model_not_found: "Tanlangan model topilmadi. Sozlamalarda boshqa modelni tanlang.",
    provider_unavailable: "Provayder hozir ishlamayapti. Birozdan soʻng yoki boshqa provayder bilan urinib koʻring.",
    bad_response: "Provayderdan tushunarsiz javob keldi. Qayta urinib koʻring.",
    policy_denied: "Xavfsizlik siyosati bu amalga ruxsat bermadi. Hech narsa oʻzgarmadi.",
    approval_denied: "Amal tasdiqlanmadi, shuning uchun bajarilmadi.",
    tool_failed: "Vosita ishni yakunlay olmadi. Tafsilotni Faollik sahifasidan koʻring.",
    tool_timeout: "Vosita juda uzoq ishladi va toʻxtatildi. Qayta urinib koʻring.",
    invalid_plan: "Reja yaroqsiz chiqdi va bajarilmadi. Soʻrovni boshqacha ifodalab koʻring.",
    budget_exceeded: "Belgilangan xarajat chegarasiga yetildi. Chegarani Sozlamalarda oshiring yoki keyinroq urinib koʻring.",
    no_eligible_model: "Bu vazifa uchun mos model yoʻq. Sozlamalarda provayderni yoki mahalliy modelni ulang.",
    keychain: "Keychain bilan ishlashda xato. macOS ruxsatini tekshirib, qayta urinib koʻring.",
    internal: "Ichki xato yuz berdi. Ilovani qayta ishga tushiring; takrorlansa, Faollik sahifasini koʻring.",
    unknown: "Nomaʼlum xato. Qayta urinib koʻring.",
    busy: "HAMZA hali oldingi javobni yozmoqda. U tugashini kuting yoki toʻxtating.",
  },

  audit: {
    listLabel: "Audit yozuvlari",
    decision: "qaror: {decision}",
    chain: {
      valid: "Zanjir tekshirilgan",
      broken: "Zanjir #{seq}-yozuvda uzilgan",
      truncated: "Zanjir qirqilgan: {anchored} ta yozuv kutilgan, {last} tasi bor",
      anchor_mismatch: "#{seq}-yozuv Keychain langariga mos kelmaydi",
      anchor_missing: "Keychain langari yoʻq ({records} ta yozuv)",
      anchor_unavailable: "Zanjir tekshirildi, ammo Keychain langarini oʻqib boʻlmadi",
    },
  },

  clock: {
    greeting: {
      night: "Xayrli tun",
      morning: "Xayrli tong",
      afternoon: "Xayrli kun",
      evening: "Xayrli kech",
    },
    zoneSource: "{zone} · Mac soatidan olingan",
  },

  home: {
    hero: {
      facts: "Ushbu versiya",
      build: "Versiya",
      database: "Maʼlumotlar bazasi",
      databaseValue: "Sxema v{schema} · {journal} · {fts}",
      ftsOn: "FTS5",
      ftsOff: "FTS5 yoʻq",
      auditChain: "Audit zanjiri",
      core: "Yadro",
      coreConnecting: "Ulanmoqda…",
      coreError: "Xato — pastga qarang",
      coreNotConnected: "Ulanmagan",
    },
    capabilities: {
      title: "Imkoniyatlar",
      description: "Imkoniyatlar reyestridan sanalgan. Ishlamaguncha hech narsa ishlayotgandek koʻrsatilmaydi.",
      loading: "Imkoniyatlar yuklanmoqda…",
      ofTotal: "{total} ta imkoniyatdan mavjud",
      meterItem: "{value} {label}",
      workingNow: "Hozir ishlayapti",
      registryLink: "Reyestrning toʻliq roʻyxati — Sozlamalarda",
    },
    metrics: {
      title: "Mac koʻrsatkichlari",
      loading: "Koʻrsatkichlar oʻqilmoqda…",
      notRegisteredBody: "Bu versiya reyestrida koʻrsatkichlar imkoniyati yoʻq.",
      cpu: "Protsessor",
      memory: "Xotira (RAM)",
      disk: "Disk",
      battery: "Batareya",
      percent: "{value}%",
      measuring: "Oʻlchanmoqda…",
      cpuDetail: "{cores} yadro",
      cpuDetailLoad: "{cores} yadro · oʻrtacha yuklama {load}",
      memoryValue: "{used} / {total} GB band",
      swapUsed: "Swap: {used} GB ishlatilmoqda",
      swapNone: "Swap ishlatilmayapti",
      pressure: { normal: "Bosim: normal", warning: "Bosim: yuqori", critical: "Bosim: kritik" },
      diskValue: "{free} GB boʻsh, jami {total} GB",
      notReported: "macOS maʼlumot bermadi",
      noBattery: "Batareya yoʻq",
      charging: "Quvvatlanmoqda",
      onAc: "Quvvat manbaiga ulangan",
      estimating: "Qolgan vaqt hisoblanmoqda",
      remaining: "Taxminan {hours}:{minutes} qoldi",
      note: "Har 3 soniyada shu Macʼdan oʻqiladi; hech qayerga yuborilmaydi.",
      notConnectedTitle: "Hali ulanmagan",
      notConnectedBody: "{description} HAMZA buni hali oʻlchamaydi, shuning uchun raqamlar koʻrsatilmaydi.",
    },
    activity: {
      title: "Soʻnggi faollik",
      loading: "Faollik yuklanmoqda…",
      records: {
        one: "{count} ta oʻzgarmas yozuv",
        other: "{count} ta oʻzgarmas yozuv",
      },
      emptyTitle: "Hali faollik yoʻq",
      emptyBody: "HAMZA bajargan amallar shu yerda qayd etiladi.",
      open: "Faollikni ochish",
    },
    roadmap: {
      title: "Navbatdagi rejalar",
      description: "Reyestr maʼlumotiga koʻra, bosqichlar boʻyicha rejalashtirilgan imkoniyatlar.",
      loading: "Reja yuklanmoqda…",
      nothing: "Bu versiya reyestrida rejalashtirilgan imkoniyat yoʻq.",
      phase: "{phase}-bosqich",
    },
  },

  activity: {
    lead: "HAMZA qayd etgan har bir amal — faqat qoʻshiladigan, xesh-zanjirli audit jurnalida.",
    title: "Audit jurnali",
    summary: {
      one: "Jami {count} ta yozuv · soʻnggi {recent} tasi koʻrsatilgan",
      other: "Jami {count} ta yozuv · soʻnggi {recent} tasi koʻrsatilgan",
    },
    loading: "Audit jurnali yuklanmoqda…",
    emptyTitle: "Hali faollik yoʻq",
    emptyBody: "HAMZA bajargan amallar shu yerda qayd etiladi.",
  },

  ask: {
    newKey: "Yangi kalit olish",
    newKeyFailed: "Sahifa ochilmadi: Sozlamalar → AI provayderlar boʻlimidan oching.",
    checking: "Chat holati tekshirilmoqda…",
    noCore: "Ulanmagan: HAMZA yadrosi bu oynada mavjud emas.",
    noChat: "Ulanmagan: bu versiyada chat imkoniyati roʻyxatdan oʻtmagan.",
    notConnectedYet: "Hali ulanmagan — {parts}.",
    part: "{title}: {status}",
    welcomeTitle: "Chat hali ulanmagan",
    welcomeLead:
      "Bu yerda HAMZA bilan suhbatlashasiz. Hozir hech qanday model ulanmagan, shuning uchun yozganingiz hech qayerga yuborilmaydi. Sozlamalarda API kaliti qoʻshing yoki Ollamani ishga tushiring.",
    loading: "Chat holati yuklanmoqda…",
    approvalsTitle: "Amaldan oldin tasdiq",
    approvalsBody:
      "HAMZA Macʼingizda biror narsani oʻzgartirmoqchi boʻlsa, toʻxtab, tasdiq kartasini koʻrsatadi: aniq koʻrinish va xavf darajasi. Siz tasdiqlamaguncha hech narsa bajarilmaydi.",
    readyTitle: "Nima haqida gaplashamiz?",
    readyLead:
      "Savol bering yoki vazifa topshiring. Mahalliy model maʼlumotni Macʼdan chiqarmaydi; bulutli model faqat siz kalit qoʻshgan provayderga yuboriladi.",
    instructHint: "HAMZA javob yozayotganda yuborganingiz qoʻshimcha koʻrsatma boʻladi",
    localOnly: "Faqat mahalliy",
    modelLabel: "Modelni tanlash",
    modelAuto: "Avtomatik tanlov",
    servedLocal: "Mahalliy · {model}",
    servedCloud: "Bulut · {model}",
    pause: "Pauza",
    resume: "Davom ettirish",
    stop: "Toʻxtatish",
    newConversation: "Yangi suhbat",
    runPanel: "Joriy ish",
    toolActivity: "Vositalar",
    toolState: {
      proposed: "Soʻraldi",
      running: "Bajarilmoqda",
      ok: "Bajarildi",
      failed: "Xato",
      denied: "Rad etildi",
    },
    plan: { label: "Reja bosqichlari", title: "Reja", progress: "{done} / {total} bajarildi" },
    stepState: {
      pending: "Kutmoqda",
      running: "Bajarilmoqda",
      waiting_approval: "Tasdiq kutilmoqda",
      succeeded: "Bajarildi",
      failed: "Xato",
      skipped: "Oʻtkazib yuborildi",
      cancelled: "Bekor qilindi",
    },
  },

  composer: {
    formLabel: "HAMZAga xabar",
    inputLabel: "Xabar",
    placeholder: "HAMZAdan istalgan narsani soʻrang…",
    hint: "Yuborish — Enter · Yangi qator — Shift+Enter",
    sendAria: "Xabarni yuborish",
  },

  messages: {
    listLabel: "Suhbat",
    you: "Siz",
    assistant: "HAMZA",
    said: "{who} xabari",
    replying: "HAMZA javob yozmoqda…",
    failed: "Javob olinmadi: {error}",
    stopped: "Toʻxtatildi.",
  },

  approval: {
    needed: "Tasdiq kerak",
    previewLabel: "Aniq koʻrinish",
    targets: "Nimaga taʼsir qiladi",
    details: "Mazmuni (model yozgan, tekshiring)",
    summary: "HAMZA «{tool}» amalini bajarmoqchi. Quyidagini tekshirib, qaror qiling.",
    step: "{n}-bosqich",
    reasons: "Texnik sabab",
    alwaysAllow: "Shu turdagi amalga doim ruxsat berish",
    neverAlways: "Yuqori xavfli amalga doimiy ruxsat berib boʻlmaydi — har safar soʻraladi.",
    deny: "Rad etish",
    approveOnce: "Bir marta tasdiqlash",
    approveAlways: "Tasdiqlash va eslab qolish",
  },
  tools: {
    system_time: "Vaqt va sanani bilish",
    notes_create: "Eslatma yaratish",
    memory_remember: "Eslab qolish",
    plan_submit: "Reja tuzish",
    storage_scan: "Disk joyini oʻlchash",
    storage_trash: "Savatga oʻtkazish",
    apps_list: "Ochiq ilovalarni koʻrish",
    apps_installed: "Oʻrnatilgan ilovalarni koʻrish",
    app_open: "Ilovani ochish",
    app_quit: "Ilovani yopish",
  },

  notices: {
    provider_key_failed: "{provider}: kalit rad etildi (yoki hisob bloklangan). HAMZA boshqa kalitga oʻtdi; bu provayder 30 daqiqa ishlatilmaydi.",
    provider_no_credit: "{provider}: hisobda mablagʻ yoʻq. HAMZA boshqa kalitga oʻtdi; bu provayder 30 daqiqa ishlatilmaydi.",
    budget_warning: "{provider}: oylik xarajat chegarasining 80 foizidan koʻpi ishlatildi.",
    budget_exceeded: "{provider}: oylik xarajat chegarasiga yetildi, bu provayder ishlatilmaydi.",
    audit_integrity:
      "Audit jurnali tekshiruvdan oʻtmadi: xavfsizlik uchun vositalarga ruxsat berilmaydi. Faollik sahifasini koʻring.",
    tools_unavailable: "Tanlangan model vositalar bilan ishlay olmaydi, shuning uchun HAMZA faqat matn bilan javob beradi.",
    memory_local_only:
      "Xotira bu suhbatga berilmadi: u faqat shu Macʼdagi modellarga beriladi. Sozlamalar → Xotira boʻlimida oʻzgartirish mumkin.",
  },

  disk: {
    lead: "HAMZA faqat Yuklanmalar, keshlar, Xcode maʼlumotlari, loglar va Savatni oʻlchaydi. Tanlangan narsa faqat Savatga oʻtadi — hech narsa butunlay oʻchirilmaydi.",
    scan: "Skanerlash",
    rescan: "Qayta skanerlash",
    scanning: "Oʻlchanmoqda… bir necha soniya",
    total: "Jami: {size}",
    unknown: "Oʻlchab boʻlmadi (papka yoʻq yoki macOS ruxsat bermadi)",
    partial: "Toʻliq oʻlchanmadi — haqiqiy hajm bundan katta",
    empty: "Boʻsh",
    trash: "Savatga",
    confirm: "Ha, Savatga",
    cancel: "Bekor qilish",
    moved: "«{name}» Savatga oʻtkazildi. Joy Savat boʻshatilgach boʻshaydi; Finder orqali qaytarish mumkin.",
    folder: "papka",
    areas: {
      downloads: "Yuklanmalar",
      caches: "Ilova keshlari",
      xcode_derived: "Xcode yigʻish fayllari",
      simulator_caches: "Simulyator keshlari",
      logs: "Loglar",
      trash: "Savat",
    },
    hint: {
      downloads: "Siz yuklab olgan fayllar. Kerakligini tekshirib, keyin oʻtkazing.",
      caches: "Ilovalar bularni kerak boʻlsa qayta yaratadi.",
      xcode_derived: "Xcode yigʻish natijalari (DerivedData); keyingi yigʻishda qayta yaratiladi.",
      simulator_caches: "iOS Simulyator keshlari; qayta yaratiladi.",
      logs: "Ilova loglari; odatda xavfsiz.",
      trash: "Joyni boʻshatish uchun Savatni Finderda oʻzingiz boʻshating.",
    },
  },

  appsView: {
    refresh: "Yangilash",
    loading: "Oʻqilmoqda…",
    appsTitle: "Ochiq ilovalar",
    appsDescription: "Xotira boʻyicha saralangan. «Yopish» ⌘Q kabi ishlaydi: ilova saqlashni soʻrashi yoki rad etishi mumkin.",
    processesTitle: "Eng band jarayonlar",
    processesDescription: "Jami {count} ta jarayon. Protsessor — bitta yadroga nisbatan foiz, macOS tizim monitoridagidek.",
    cpu: "Protsessor {value}%",
    memory: "{value} MB",
    active: "faol",
    hidden: "yashirin",
    system: "tizim",
    quit: "Yopish",
    confirm: "Ha, yopilsin",
    cancel: "Bekor qilish",
    asked: "«{name}» ga yopilish soʻrovi yuborildi.",
    refused: "«{name}» yopilish soʻrovini qabul qilmadi.",
    empty: "Ochiq ilova topilmadi.",
    installedTitle: "Oʻrnatilgan ilovalar",
    installedDescription: "{count} ta ilova. Nomini yozib qidiring.",
    search: "Ilova qidirish",
    open: "Ochish",
    opened: "«{name}» ochildi.",
    more: "Yana {count} ta — qidiruvni aniqlashtiring.",
  },

  permissions: {
    title: "macOS ruxsatlari",
    description: "HAMZA bularni soʻrovsiz tekshiradi. Oʻzgartirish faqat Tizim sozlamalarida, oʻzingiz tomondan.",
    open: "Sozlamalarni ochish",
    refresh: "Qayta tekshirish",
    state: {
      granted: "Berilgan",
      not_granted: "Berilmagan",
      unknown: "Nomaʼlum",
    },
    items: {
      microphone: {
        title: "Mikrofon",
        hint: "Ovozli suhbat uchun. Mikrofon shu safar yoqilgandan keyin maʼlum boʻladi.",
      },
      screen_recording: {
        title: "Ekranni yozish",
        hint: "Hozircha ishlatilmaydi; keyinchalik ekrandagi narsani tushunish uchun.",
      },
      full_disk_access: {
        title: "Toʻliq diskka kirish",
        hint: "Shart emas. Bersangiz, Disk sahifasi Savat hajmini ham oʻlchay oladi.",
      },
      files_and_folders: {
        title: "Fayllar va papkalar",
        hint: "Yuklanmalarga ruxsat birinchi skanerlashda soʻraladi.",
      },
      accessibility: {
        title: "Maxsus imkoniyatlar",
        hint: "Hozircha kerak emas; keyingi bosqichdagi Mac yordamchisi uchun.",
      },
    },
  },

  shell: {
    title: "Fon rejimi",
    description: "Oyna yopilganda HAMZA menyu satrida qoladi va xohlasangiz Mac yonganda oʻzi ishga tushadi.",
    background: "Oyna yopilganda menyu satrida qolsin",
    backgroundHint: "Oʻchirilsa, oyna yopilganda HAMZA ovoz va mikrofonni toʻxtatadi. Butunlay chiqish: menyu satridagi belgi → «Butunlay chiqish».",
    login: "Mac yonganda HAMZA ishga tushsin",
    loginHint: "Faqat sizning foydalanuvchingiz uchun kirish elementi qoʻshiladi (~/Library/LaunchAgents). HAMZA oynasiz, menyu satrida ochiladi.",
    tray: {
      open: "HAMZAʼni ochish",
      stopVoice: "Ovoz va mikrofonni toʻxtatish",
      quit: "Butunlay chiqish",
    },
  },

  providers: {
    title: "AI provayderlar",
    description:
      "API kalitlari faqat macOS Keychainʼda saqlanadi va ekranga qaytarilmaydi. Mahalliy model (Ollama) maʼlumotni Macʼdan chiqarmaydi.",
    unavailableTitle: "Yadro ulanmagan",
    unavailableBody: "Bu maʼlumot faqat HAMZA ilovasi ichida koʻrinadi.",
    listLabel: "Provayderlar",
    freeOnly: "Faqat bepul modellar",
    freeOnlyHint: "Yoqilganda HAMZA oʻzi faqat bepul modellarni tanlaydi: Macʼdagi mahalliy model va bepul tarifli provayderlar. Ishlamagan kalitdan keyingisiga oʻzi oʻtadi. Pullik modelni chatda qoʻlda tanlasangiz, u baribir ishlaydi.",
    pausedHint: "Kalit rad etilgan yoki hisobda mablagʻ yoʻq. Yangi kalit saqlansa, darhol qayta ishlatiladi.",
    state: {
      paused: "Vaqtincha chetda",
      disabled: "Oʻchirilgan",
      budget: "Chegara tugadi",
      notRunning: "Ishlamayapti",
      ready: "Tayyor",
      noModel: "Model oʻrnatilmagan",
      noKey: "Kalit yoʻq",
    },
    local: "Mahalliy",
    cloud: "Bulut",
    models: { one: "{count} ta model", other: "{count} ta model" },
    unverifiedUrl: "manzil hali tekshirilmagan",
    custom: "qoʻlda qoʻshilgan",
    enabled: "Yoqilgan",
    test: "Ulanishni tekshirish",
    testing: "Tekshirilmoqda…",
    testOk: { one: "Ulandi: {count} ta model topildi.", other: "Ulandi: {count} ta model topildi." },
    testFailed: "Ulanmadi: {error}",
    keyStored: "Kalit Keychainʼda saqlangan",
    replaceKey: "Kalitni almashtirish",
    removeKey: "Kalitni oʻchirish",
    keyLabel: "{provider} API kaliti",
    keyPlaceholder: "API kalitini shu yerga qoʻying",
    saveKey: "Saqlash",
    cancel: "Bekor qilish",
    budgetLabel: "Oylik chegara (USD)",
    budgetNone: "chegarasiz",
    saveBudget: "Chegarani saqlash",
    spent: "Bu oy: {amount} (taxminiy)",
    unknownCost: { one: "{count} ta soʻrov narxi nomaʼlum", other: "{count} ta soʻrov narxi nomaʼlum" },
    unpricedSkipped: "Chegara qoʻyilganda narxi nomaʼlum modellar ishlatilmaydi: ularning xarajatini hisoblab boʻlmaydi.",
    free: { rate_limited: "Bepul (cheklovli)", monthly_credits: "Har oy bepul kredit", trial: "Bepul sinov" },
    freeTrains: "Bepul tarifda soʻrovlaringiz provayder modellarini oʻqitish yoki yaxshilash uchun ishlatilishi mumkin. Maxfiy maʼlumot yubormang.",
    freeLimits: "Bepul tarif cheklovlari ({date}, provayder matni): {limits}",
    getKey: "Kalit olish",
    getKeyHint: "Provayderning rasmiy sahifasi brauzerda ochiladi. Kalitni oʻsha yerda yarating, nusxalang va shu yerga qoʻying.",
  },

  grants: {
    title: "Doimiy ruxsatlar",
    description: "«Shu turdagi amalga doim ruxsat berish» orqali bergan ruxsatlaringiz. Bekor qilsangiz, HAMZA keyingi safar yana soʻraydi. Har bir bekor qilish audit jurnaliga yoziladi.",
    listLabel: "Ruxsatlar",
    emptyTitle: "Doimiy ruxsat yoʻq",
    emptyBody: "Tasdiqlash oynasida «Shu turdagi amalga doim ruxsat berish»ni tanlasangiz, ruxsat shu yerda paydo boʻladi.",
    scopeAny: "Hamma joyda",
    scopeLimited: "Faqat: {scope}",
    created: "Berilgan: {date}",
    expires: "Muddati: {date}",
    noExpiry: "muddatsiz",
    revoke: "Bekor qilish",
  },

  orb: {
    state: {
      idle: "Tayyor",
      listening: "Tinglayapman",
      thinking: "Oʻylayapman",
      speaking: "Javob bermoqda",
      executing: "Amal bajarilmoqda",
      error: "Xatolik yuz berdi",
      sleep: "Pauzada",
    },
  },

  mic: {
    start: "Mikrofonni yoqish",
    stop: "Mikrofonni oʻchirish",
    starting: "Mikrofon ochilmoqda…",
    device: "Mikrofon:",
    silent:
      "Mikrofondan ovoz kelmayapti. Tizim sozlamalari → Maxfiylik va xavfsizlik → Mikrofon boʻlimida HAMZAʼga ruxsat bering.",
    note: "Hozircha faqat ovoz balandligi ishlatiladi; nutqni tanish keyingi qadamda. Audio saqlanmaydi.",
  },
  voice: {
    title: "Ovoz",
    description: "Bosib gapirganingizda nutqni matnga qaysi model aylantirishini tanlang. Odatda oʻchiq. Audio faqat siz «Gapirish»ni bosgan paytda yoziladi va faqat shu modelga yuboriladi; HAMZA uni saqlamaydi.",
    asrLabel: "Nutqni matnga aylantirish",
    off: "Oʻchiq",
    cloudNote: "Bulut: ovoz yozuvi shu provayder serverlariga yuboriladi.",
    trains: "Bepul tarifda provayder maʼlumotlardan oʻz mahsulotlarini yaxshilash uchun foydalanadi — maxfiy narsalarni gapirmang.",
    noKey: "Bu provayder uchun API kalit hali kiritilmagan (Provayderlar boʻlimi).",
    noOptions: "Audio qabul qiladigan model roʻyxatda yoʻq.",
    ttsLabel: "Ovozda oʻqish (matndan nutq)",
    ttsCloudNote: "Bulut: javob matni shu provayder serverlariga yuboriladi.",
  },

  talk: {
    start: "Gapirish",
    stop: "Tugatish",
    transcribing: "Matnga aylantirilmoqda…",
    autoSend: "Gapirib boʻlgach avtomatik yuborish",
  },
  latency: {
    title: "Ovoz kechikishi (dasturchi paneli)",
    description: "Oxirgi ovozli turlar: gap tugagandan keyin har bosqich qancha vaqt oldi. Ilova ichida oʻlchanadi, taxmin qilinmaydi.",
    emptyTitle: "Hali ovozli tur yoʻq",
    emptyBody: "Soʻrash sahifasida «Gapirish» tugmasi bilan savol bering — bosqich vaqtlari shu yerda chiqadi.",
    clear: "Tozalash",
    median: "Mediana",
    ms: "{ms} ms",
    col: {
      time: "Vaqt",
      audio: "Nutq",
      asr: "Matnga",
      send: "Yuborish",
      firstToken: "Birinchi token",
      reply: "Toʻliq javob",
      tts: "Ovoz yaratish",
      total: "Ovoz eshitilguncha",
      outcome: "Natija",
    },
    outcome: {
      open: "Davom etmoqda",
      complete: "Toʻliq",
      text_only: "Faqat matn",
      abandoned: "Toʻxtatildi",
    },
  },
  memory: {
    title: "Xotira",
    description:
      "HAMZA siz haqingizda eslab qolgan narsalar. Ular shu Macʼdagi bazada saqlanadi va suhbatda modelga fon sifatida beriladi. Parol, kalit va karta raqamlari saqlanmaydi.",
    optionsLabel: "Xotira sozlamalari",
    enabled: "Xotira yoqilgan",
    enabledNote: "Oʻchirilsa, modelga hech narsa berilmaydi va HAMZA yangi narsa eslab qolmaydi.",
    cloud: "Bulutli modellarga ham berish",
    cloudOffNote: "Hozir xotira faqat shu Macʼdagi modellarga beriladi.",
    cloudOnNote: "Xotira tanlangan bulutli provayderlarga ham yuboriladi.",
    kindLabel: "Turi",
    textLabel: "Eslab qolinadigan matn",
    placeholder: "Masalan: Javoblarni qisqa yoz",
    kind: {
      preference: "Afzallik",
      fact: "Fakt",
      project: "Loyiha",
      convention: "Ish qoidasi",
    },
    add: "Qoʻshish",
    save: "Saqlash",
    approve: "Tasdiqlash",
    edit: "Tahrirlash",
    delete: "Oʻchirish",
    confirmDelete: "Ha, oʻchirish",
    cancel: "Bekor qilish",
    search: "Xotiradan qidirish",
    listLabel: "Eslab qolinganlar",
    byYou: "Siz yozgansiz",
    byHamza: "HAMZA taklif qilgan",
    pending: "tasdiq kutilmoqda",
    emptyTitle: "Hali hech narsa eslab qolinmagan",
    emptyBody: "Yuqorida qoʻshing yoki suhbatda «buni eslab qol» deng — HAMZA saqlashdan oldin soʻraydi.",
    noMatchTitle: "Hech narsa topilmadi",
    noMatchBody: "Boshqa soʻz bilan qidirib koʻring.",
    export: "Eksport",
    exported: "Saqlandi: {path}",
  },
  handsFree: {
    toggle: "Qoʻlsiz",
    listening: "Tinglayapman — gapiring",
    hearing: "Eshityapman…",
    transcribing: "Matnga aylantirilmoqda…",
    paused: "HAMZA gapirayotganda tinglamaydi",
  },
  readAloud: {
    auto: "Javoblarni avtomatik oʻqish",
    read: "Javobni ovozda oʻqish",
    preparing: "Ovoz tayyorlanmoqda… (toʻxtatish)",
    stop: "Oʻqishni toʻxtatish",
  },



  usage: {
    title: "Foydalanish jurnali",
    description:
      "Har bir model soʻrovi — xato bilan tugagan va bekor qilinganlari ham. Narx registrdagi narxlar boʻyicha taxmin qilinadi.",
    emptyTitle: "Hali soʻrov yoʻq",
    emptyBody: "Suhbatdan keyin har bir soʻrov shu yerda chiqadi.",
    col: {
      time: "Vaqt",
      model: "Provayder · model",
      input: "Kirish tokenlari",
      output: "Chiqish tokenlari",
      cost: "Narx",
      duration: "Davomiylik",
      outcome: "Natija",
    },
    fallback: "{n} ta zaxira urinish",
    unknownCost: "nomaʼlum",
    seconds: "{s} soniya",
    outcome: { ok: "Muvaffaqiyatli", cancelled: "Bekor qilindi", error: "Xato" },
  },

  tasksView: {
    title: "Vazifalar",
    description: "Soʻnggi suhbatlar va rejalar, bosqichlari bilan.",
    emptyTitle: "Hali vazifa yoʻq",
    emptyBody: "Suhbat boshlaganingizda vazifalar shu yerda koʻrinadi.",
    status: {
      queued: "Navbatda",
      running: "Bajarilmoqda",
      paused: "Pauzada",
      waiting_approval: "Tasdiq kutilmoqda",
      succeeded: "Bajarildi",
      failed: "Xato bilan tugadi",
      cancelled: "Bekor qilindi",
    },
    kind: { chat: "Suhbat", plan: "Reja", subagent: "Yordamchi agent" },
  },


  destinationPage: {
    status: "Holat",
    loading: "Holat yuklanmoqda…",
    unknownTitle: "Holat nomaʼlum",
    unknownBody:
      "HAMZA yadrosisiz bu oyna «{name}» nima qila olishini bilolmaydi. Hozircha bu yerda hech narsa ishlamaydi.",
    notRegisteredTitle: "Roʻyxatda yoʻq",
    notRegisteredBody: "Bu versiyada «{name}» uchun imkoniyat roʻyxatdan oʻtmagan.",
    availableTitle: "«{name}» uchun ishlaydigan imkoniyat bor",
    availableBody: "Reyestr bu yerda imkoniyat mavjudligini bildiradi. Ekrani shu imkoniyat bosqichida keladi.",
    plannedTitle: "«{name}» {phase}-bosqichga rejalashtirilgan",
    plannedBody:
      "U hali yaratilmagan. Reyestr uni mavjud deb belgilaganda bu sahifa toʻladi — shu paytgacha bu yerda hech narsa ishlayotgandek koʻrsatilmaydi.",
    missingTitle: "«{name}» ulanmagan",
    missingBody: "Unga kerak boʻlgan biror narsa bu kompyuterda yetishmayapti.",
    blockedTitle: "«{name}» mavjud emas",
    blockedBody: "U bu uskunada yoki litsenziya bilan taklif qilinmaydi.",
    panelTitle: "Bu nimaga tayanadi",
    panelDescription: "HAMZA imkoniyatlar reyestridan jonli holat.",
    panelLoading: "Imkoniyatlar holati yuklanmoqda…",
    panelUnregistered: "Bu versiya reyestrida bu imkoniyat uchun yozuv yoʻq.",
  },

  settings: {
    build: {
      title: "Ushbu versiya",
      loading: "Versiya maʼlumoti yuklanmoqda…",
      app: "Ilova",
      schema: "Maʼlumotlar bazasi sxemasi",
      journal: "Jurnal rejimi",
      fts: "Toʻliq matnli qidiruv",
      ftsOn: "FTS5 mavjud",
      ftsOff: "FTS5 yoʻq",
      dataDir: "Maʼlumotlar jildi",
    },
    registry: {
      title: "Imkoniyatlar reyestri",
      description: "Bu versiya biladigan barcha imkoniyatlar va ularning jonli holati.",
      loading: "Reyestr yuklanmoqda…",
      listLabel: "Barcha imkoniyatlar",
    },
    motion: {
      title: "Harakat",
      description: "Faqat shu kompyuterda, interfeys sozlamasi sifatida saqlanadi.",
      legend: "Harakat sozlamasi",
      systemLabel: "macOS sozlamasiga amal qilish",
      systemHintReduced: "macOS hozir harakatni kamaytirishni soʻramoqda.",
      systemHintAllowed: "macOS hozir harakatga ruxsat beradi.",
      reduceLabel: "Harakatni kamaytirish",
      reduceHint: "macOS sozlamasidan qatʼi nazar, HAMZAdagi animatsiyani oʻchiradi.",
    },
    keyboard: {
      title: "Klaviatura",
      moveBetween: "Yon paneldagi boʻlimlar orasida yurish",
    },
  },

  language: {
    title: "Til / Language",
    description: "Interfeys tili shu kompyuterda saqlanadi va darhol almashadi.",
    legend: "Interfeys tili",
    uz: "Oʻzbekcha",
    en: "English",
  },
};
