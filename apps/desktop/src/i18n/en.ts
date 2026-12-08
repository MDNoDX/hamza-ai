import type { Messages } from "./types";

/** English catalog. Typed to the shape of `uz.ts`: a missing or extra key is a compile error. */
export const en: Messages = {
  common: {
    loading: "Loading…",
    notRegistered: "Not registered",
    unknownError: "unknown error",
  },

  nav: {
    skipLink: "Skip to content",
    primary: "Primary",
    brandHome: "HAMZA home",
    sectionPages: "{section} pages",
    shortcut: "{section} (⌘{n})",
    sections: {
      home: "Home",
      ask: "Ask",
      tasks: "Tasks",
      studio: "Studio",
      mac: "Mac",
      projects: "Projects",
      settings: "Settings",
    },
  },

  destinations: {
    home: { title: "Home", summary: "Your Mac and HAMZA at a glance — real data only." },
    activity: { title: "Activity", summary: "Every action HAMZA records in its append-only audit log." },
    ask: {
      title: "Ask HAMZA",
      summary: "Talk to a cloud or local model, with approvals for anything that acts.",
    },
    voice: { title: "Live Voice", summary: "Hands-free conversation with push-to-talk and barge-in." },
    research: { title: "Research", summary: "Web research that opens real pages and cites them." },
    memory: {
      title: "Memory",
      summary: "What HAMZA remembers about you and your projects — viewable and editable.",
    },
    tasks: { title: "Tasks", summary: "Running and queued jobs with progress and cancel." },
    studio: { title: "Creative Studio", summary: "One place for image, GIF, video, audio and document work." },
    image: { title: "Image", summary: "Local image generation and editing within the memory budget." },
    gif: { title: "GIF", summary: "GIFs from video with exact size, frame rate and loop targets." },
    video: { title: "Video", summary: "Transcripts, chapters and subtitles for your videos." },
    audio: { title: "Audio", summary: "Recording, cleanup, loudness and text-to-speech." },
    documents: { title: "Documents", summary: "PDF, Word, Excel and PowerPoint files, checked after rendering." },
    mac: { title: "Mac Control", summary: "Live system metrics and app control through the native helper." },
    storage: { title: "Storage", summary: "See what uses disk space and clean up reversibly." },
    files: { title: "Files", summary: "Find and organise files without silent deletes." },
    apps: { title: "Applications", summary: "Open, quit and inspect installed apps." },
    browser: { title: "Browser", summary: "An automated browser that treats every page as untrusted data." },
    projects: { title: "Projects", summary: "Your creative projects, kept non-destructive." },
    settings: { title: "Settings", summary: "This build, its data folder and your interface preferences." },
    models: { title: "AI Models", summary: "Cloud providers and local models with size, RAM and license." },
    integrations: { title: "Integrations", summary: "Connected accounts with minimal scopes and one-click revoke." },
    skills: { title: "Skills", summary: "Installed skills; generated ones run only after your approval." },
  },

  core: {
    connecting: "Connecting…",
    connected: "Core connected",
    notConnected: "Core not connected",
    error: "Core error",
    refreshAria: "Refresh core status",
    refresh: "Refresh",
  },

  coreNotice: {
    notConnectedTitle: "Core not connected",
    notConnectedBody:
      "This window is running outside the HAMZA app, so there is no core to ask about {subject}. Start it with {command}.",
    errorTitle: "Core error",
    errorBadge: "Error",
    subjects: {
      capabilities: "capabilities",
      auditLog: "the audit log",
      thisBuild: "this build",
      macMetrics: "Mac metrics",
      activity: "activity",
      roadmap: "the roadmap",
      chat: "chat",
    },
  },

  status: {
    available: "Available",
    missing: "Not connected",
    planned: "Planned · Phase {phase}",
    plannedShort: "Planned",
    blocked: "Unavailable",
    needs: "Needs {list}",
  },

  risk: {
    READ_ONLY: "Read-only",
    LOW: "Low risk",
    MODIFYING: "Modifies data",
    HIGH_IMPACT: "High impact",
  },

  network: {
    offline: "Works offline",
    optional: "Network optional",
    required: "Needs network",
  },

  dependency: {
    binary: "{name} program",
    api_key: "{provider} API key",
    worker: "{name} worker",
    permission: "{name} permission",
    model: "{id} model",
    cloudKey: "a cloud provider API key",
    localModel: "a local model (Ollama)",
  },

  capabilities: {
    core: {
      audit: {
        title: "Audit log",
        description: "Append-only record of every action HAMZA takes, with hash-chain verification.",
      },
    },
    chat: {
      cloud: { title: "Cloud chat", description: "Chat with a cloud model using your own API key." },
      local: { title: "Local chat", description: "Chat with a local model through Ollama." },
    },
    system: {
      metrics: { title: "Mac metrics", description: "CPU, memory pressure, swap, disk and battery." },
      time: { title: "Current time", description: "Current time and app info." },
    },
    storage: {
      scan: { title: "Storage scan", description: "Find what uses disk space." },
      cleanup: {
        title: "Storage cleanup",
        description: "Move approved items to Trash or quarantine, with restore.",
      },
    },
    browser: {
      research: { title: "Web research", description: "Search and read pages, report with citations." },
    },
    media: {
      gif: { title: "GIF Studio", description: "Make GIFs from video with size/fps/loop targets." },
    },
    video: {
      generate: {
        title: "Local video generation",
        description: "Text/image-to-video generation on this Mac.",
        reason: "Not usable within 16 GB of unified memory.",
      },
      subtitles: {
        title: "Transcripts and subtitles",
        description: "Transcribe video, edit subtitles and export or burn them in.",
      },
    },
    tasks: {
      queue: {
        title: "Task queue",
        description: "Background jobs with progress, cancellation and resource limits.",
      },
    },
    mac: {
      apps: { title: "Applications", description: "List, open and quit apps through the native helper." },
    },
    projects: {
      creative: {
        title: "Creative projects",
        description: "Non-destructive project files that reference your originals.",
      },
    },
    image: {
      generate: {
        title: "Local image generation",
        description: "Generate and edit images on this Mac within the memory budget.",
      },
    },
    models: {
      manage: {
        title: "Model manager",
        description: "Download local models after consent, showing size, RAM and license.",
      },
    },
    audio: {
      process: { title: "Audio tools", description: "Record, denoise, normalize and speak text aloud." },
    },
    voice: {
      live: { title: "Live voice", description: "Push-to-talk conversation with barge-in." },
      mic: {
        title: "Microphone",
        description: "Listen through the Mac's microphone; only the sound level is used so far, no audio is kept.",
      },
    },
    documents: {
      office: { title: "Documents", description: "Read and produce PDF, DOCX, XLSX and PPTX files." },
    },
    memory: {
      manage: { title: "Memory", description: "View, edit and export what HAMZA remembers." },
    },
    skills: {
      manage: {
        title: "Skills",
        description: "Load skills and activate generated ones only after approval.",
      },
    },
    integrations: {
      connect: {
        title: "Integrations",
        description: "Connect accounts with minimal scopes; revoke at any time.",
      },
    },
    notes: {
      create: { title: "Create note", description: "Create a note in HAMZA's workspace folder." },
    },
  },

  errors: {
    test_unsupported: "This provider has no model list, so HAMZA cannot check the key without sending a request. Send a short chat message to check it.",
    open_failed: "Could not open the browser. Open the provider's website yourself.",
    mic_unavailable: "No microphone found. Check that one is connected.",
    mic_denied: "Microphone access is off. Allow HAMZA in System Settings → Privacy & Security → Microphone.",
    mic_failed: "The microphone stopped (the device may have been disconnected). Try turning it on again.",
    mic_off: "The microphone is off or nothing was recorded. Press “Talk”, then speak.",
    no_speech: "No speech was heard. Speak closer to the microphone and try again.",
    asr_off: "Speech to text is not set up. Pick a model in Settings → Voice.",
    asr_cloud_blocked: "Local-only mode is on, but speech to text runs in the cloud. Turn the mode off or type instead.",
    tts_off: "Read-aloud is not set up. Pick a model in Settings → Voice.",
    tts_cloud_blocked: "Local-only mode is on, but read-aloud runs in the cloud. Turn the mode off.",
    speaker_unavailable: "No speaker (output device) found.",
    speaker_failed: "Playback stopped (the device may have been disconnected).",
    metrics_unavailable: "macOS did not return system readings. HAMZA will try again shortly.",
    provider_auth: "The provider rejected the key. Check your API key in Settings and enter it again.",
    rate_limited: "The provider is temporarily limiting requests. Wait a moment and try again.",
    network: "Could not reach the network. Check your internet connection and try again.",
    timeout: "The reply did not arrive in time. Try again or pick another model.",
    cancelled: "The action was cancelled. Start it again if you still need it.",
    invalid_request: "The request was malformed. Change the text and send it again.",
    model_not_found: "The selected model was not found. Pick another model in Settings.",
    provider_unavailable: "The provider is down right now. Try again shortly or use another provider.",
    bad_response: "The provider sent a reply HAMZA could not read. Try again.",
    policy_denied: "The safety policy did not allow this action. Nothing was changed.",
    approval_denied: "The action was not approved, so it did not run.",
    tool_failed: "The tool could not finish. See the details on the Activity page.",
    tool_timeout: "The tool ran too long and was stopped. Try again.",
    invalid_plan: "The plan turned out to be invalid and did not run. Try rephrasing the request.",
    budget_exceeded: "The spending limit was reached. Raise the limit in Settings or try later.",
    no_eligible_model: "No suitable model for this task. Connect a provider or a local model in Settings.",
    keychain: "Keychain failed. Check the macOS permission and try again.",
    internal: "An internal error occurred. Restart the app; if it repeats, check the Activity page.",
    unknown: "Unknown error. Try again.",
    busy: "HAMZA is still working on the previous reply. Wait for it or stop it.",
  },

  audit: {
    listLabel: "Audit records",
    decision: "decision: {decision}",
    chain: {
      valid: "Chain verified",
      broken: "Chain broken at #{seq}",
      truncated: "Chain truncated: {anchored} records expected, {last} found",
      anchor_mismatch: "Record #{seq} does not match the Keychain anchor",
      anchor_missing: "Keychain anchor missing ({records} records)",
      anchor_unavailable: "Chain verified, but the Keychain anchor could not be read",
    },
  },

  clock: {
    greeting: {
      night: "Good night",
      morning: "Good morning",
      afternoon: "Good afternoon",
      evening: "Good evening",
    },
    zoneSource: "{zone} · from your Mac's clock",
  },

  home: {
    hero: {
      facts: "This build",
      build: "Build",
      database: "Database",
      databaseValue: "Schema v{schema} · {journal} · {fts}",
      ftsOn: "FTS5",
      ftsOff: "no FTS5",
      auditChain: "Audit chain",
      core: "Core",
      coreConnecting: "Connecting…",
      coreError: "Error — see below",
      coreNotConnected: "Not connected",
    },
    capabilities: {
      title: "Capabilities",
      description: "Counted from the capability registry. Nothing is shown as working until it is.",
      loading: "Loading capabilities…",
      ofTotal: "of {total} available",
      meterItem: "{value} {label}",
      workingNow: "Working now",
      registryLink: "Full registry in Settings",
    },
    metrics: {
      title: "Mac metrics",
      loading: "Reading metrics…",
      notRegisteredBody: "This build's registry has no metrics capability.",
      cpu: "CPU",
      memory: "Memory",
      disk: "Disk",
      battery: "Battery",
      percent: "{value}%",
      measuring: "Measuring…",
      cpuDetail: "{cores} cores",
      cpuDetailLoad: "{cores} cores · load average {load}",
      memoryValue: "{used} / {total} GB in use",
      swapUsed: "Swap: {used} GB in use",
      swapNone: "No swap in use",
      pressure: { normal: "Pressure: normal", warning: "Pressure: high", critical: "Pressure: critical" },
      diskValue: "{free} GB free of {total} GB",
      notReported: "macOS did not report it",
      noBattery: "No battery",
      charging: "Charging",
      onAc: "On power adapter",
      estimating: "Estimating time left",
      remaining: "About {hours}:{minutes} left",
      note: "Read from this Mac every 3 seconds; nothing is sent anywhere.",
      notConnectedTitle: "Not connected yet",
      notConnectedBody: "{description} HAMZA does not measure these yet, so no numbers are shown.",
    },
    activity: {
      title: "Recent activity",
      loading: "Loading activity…",
      records: {
        one: "{count} append-only record",
        other: "{count} append-only records",
      },
      emptyTitle: "No activity yet",
      emptyBody: "Actions HAMZA takes will be recorded here.",
      open: "Open activity",
    },
    roadmap: {
      title: "Coming next",
      description: "Planned capabilities by roadmap phase, as the registry reports them.",
      loading: "Loading roadmap…",
      nothing: "Nothing is planned in this build's registry.",
      phase: "Phase {phase}",
    },
  },

  activity: {
    lead: "Every action HAMZA records in its append-only, hash-chained audit log.",
    title: "Audit log",
    summary: {
      one: "{count} record in total · showing the {recent} most recent",
      other: "{count} records in total · showing the {recent} most recent",
    },
    loading: "Loading audit log…",
    emptyTitle: "No activity yet",
    emptyBody: "Actions HAMZA takes will be recorded here.",
  },

  ask: {
    checking: "Checking chat status…",
    noCore: "Not connected: the HAMZA core is not available in this window.",
    noChat: "Not connected: no chat capability is registered in this build.",
    notConnectedYet: "Not connected yet — {parts}.",
    part: "{title}: {status}",
    welcomeTitle: "Chat is not connected yet",
    welcomeLead:
      "This is where you talk to HAMZA. No model is connected right now, so nothing you type is sent anywhere. Add an API key in Settings or start Ollama.",
    loading: "Loading chat status…",
    approvalsTitle: "Approvals before actions",
    approvalsBody:
      "When HAMZA wants to change something on your Mac, it will stop and show an approval card with the exact preview and the risk level. Nothing runs until you approve it.",
    readyTitle: "What shall we talk about?",
    readyLead:
      "Ask a question or give a task. The local model keeps data on your Mac; a cloud model is used only for providers you added a key for.",
    instructHint: "While HAMZA is replying, what you send becomes an extra instruction",
    localOnly: "Local only",
    modelLabel: "Choose model",
    modelAuto: "Automatic",
    servedLocal: "Local · {model}",
    servedCloud: "Cloud · {model}",
    pause: "Pause",
    resume: "Resume",
    stop: "Stop",
    newConversation: "New conversation",
    runPanel: "Current run",
    toolActivity: "Tools",
    toolState: {
      proposed: "Requested",
      running: "Running",
      ok: "Done",
      failed: "Failed",
      denied: "Denied",
    },
    plan: { label: "Plan steps", title: "Plan", progress: "{done} of {total} done" },
    stepState: {
      pending: "Pending",
      running: "Running",
      waiting_approval: "Waiting for approval",
      succeeded: "Done",
      failed: "Failed",
      skipped: "Skipped",
      cancelled: "Cancelled",
    },
  },

  composer: {
    formLabel: "Message HAMZA",
    inputLabel: "Message",
    placeholder: "Ask HAMZA anything…",
    hint: "Enter to send · Shift+Enter for a new line",
    sendAria: "Send message",
  },

  messages: {
    listLabel: "Conversation",
    you: "You",
    assistant: "HAMZA",
    said: "{who} said",
    replying: "HAMZA is replying…",
    failed: "Reply failed: {error}",
    stopped: "Stopped.",
  },

  approval: {
    needed: "Approval needed",
    previewLabel: "Exact preview",
    targets: "What it affects",
    details: "Content (written by the model, check it)",
    summary: "HAMZA wants to run “{tool}”. Check the preview below, then decide.",
    step: "Step {n}",
    reasons: "Technical reason",
    alwaysAllow: "Always allow this kind of action",
    neverAlways: "High-impact actions can never be pre-approved — you are asked every time.",
    deny: "Deny",
    approveOnce: "Approve once",
    approveAlways: "Approve and remember",
  },
  tools: {
    system_time: "Check the time and date",
    notes_create: "Create a note",
    plan_submit: "Make a plan",
  },

  notices: {
    budget_warning: "{provider}: over 80% of the monthly budget is used.",
    budget_exceeded: "{provider}: the monthly budget is used up; this provider is not used.",
    audit_integrity:
      "The audit log failed its check: for safety, no tool is allowed. See the Activity page.",
    tools_unavailable: "The chosen model cannot use tools, so HAMZA answers with text only.",
  },

  providers: {
    title: "AI providers",
    description:
      "API keys are stored only in the macOS Keychain and are never shown again. The local model (Ollama) keeps data on your Mac.",
    unavailableTitle: "Core not connected",
    unavailableBody: "This is only available inside the HAMZA app.",
    listLabel: "Providers",
    state: {
      disabled: "Disabled",
      budget: "Budget used up",
      notRunning: "Not running",
      ready: "Ready",
      noModel: "No model installed",
      noKey: "No key",
    },
    local: "Local",
    cloud: "Cloud",
    models: { one: "{count} model", other: "{count} models" },
    unverifiedUrl: "address not verified yet",
    custom: "added by you",
    enabled: "Enabled",
    test: "Test connection",
    testing: "Testing…",
    testOk: { one: "Connected: {count} model found.", other: "Connected: {count} models found." },
    testFailed: "Not connected: {error}",
    keyStored: "Key stored in Keychain",
    replaceKey: "Replace key",
    removeKey: "Remove key",
    keyLabel: "{provider} API key",
    keyPlaceholder: "Paste the API key here",
    saveKey: "Save",
    cancel: "Cancel",
    budgetLabel: "Monthly budget (USD)",
    budgetNone: "no limit",
    saveBudget: "Save budget",
    spent: "This month: {amount} (estimate)",
    unknownCost: { one: "{count} request with unknown cost", other: "{count} requests with unknown cost" },
    unpricedSkipped: "While a budget is set, models without a known price are not used: their cost cannot be counted.",
    free: { rate_limited: "Free (rate-limited)", monthly_credits: "Free monthly credit", trial: "Free trial" },
    freeTrains: "On the free tier your prompts may be used to train or improve the provider's models. Do not send confidential data.",
    freeLimits: "Free-tier limits ({date}, provider's wording): {limits}",
    getKey: "Get a key",
    getKeyHint: "Opens the provider's official page in your browser. Create the key there, copy it and paste it here.",
  },

  grants: {
    title: "Standing permissions",
    description: "Permissions you gave with “Always allow this kind of action”. Revoke one and HAMZA asks again next time. Every revoke is written to the audit log.",
    listLabel: "Permissions",
    emptyTitle: "No standing permissions",
    emptyBody: "When you choose “Always allow this kind of action” in an approval, the permission appears here.",
    scopeAny: "Everywhere",
    scopeLimited: "Only: {scope}",
    created: "Given: {date}",
    expires: "Expires: {date}",
    noExpiry: "no expiry",
    revoke: "Revoke",
  },

  orb: {
    state: {
      idle: "Ready",
      listening: "Listening",
      thinking: "Thinking",
      speaking: "Answering",
      executing: "Working on it",
      error: "Something went wrong",
      sleep: "Paused",
    },
  },
  mic: {
    start: "Turn on microphone",
    stop: "Turn off microphone",
    starting: "Opening the microphone…",
    device: "Microphone:",
    silent:
      "No sound is coming from the microphone. Allow HAMZA in System Settings → Privacy & Security → Microphone.",
    note: "Only the sound level is used for now; speech recognition comes next. No audio is kept.",
  },
  voice: {
    title: "Voice",
    description: "Choose which model turns your push-to-talk speech into text. Off by default. Audio is recorded only while you press “Talk” and goes only to this model; HAMZA does not keep it.",
    asrLabel: "Speech to text",
    off: "Off",
    cloudNote: "Cloud: the recording is sent to this provider's servers.",
    trains: "On the free tier the provider uses data to improve its products — don't say anything confidential.",
    noKey: "No API key for this provider yet (Providers section).",
    noOptions: "No model that accepts audio is listed.",
    ttsLabel: "Read aloud (text to speech)",
    ttsCloudNote: "Cloud: the reply text is sent to this provider's servers.",
  },

  talk: {
    start: "Talk",
    stop: "Done",
    transcribing: "Turning speech into text…",
  },
  readAloud: {
    auto: "Read replies aloud automatically",
    read: "Read the reply aloud",
    preparing: "Preparing audio… (stop)",
    stop: "Stop reading",
  },




  usage: {
    title: "Usage ledger",
    description: "Every model request, failed and cancelled ones included. Costs are estimates from registry prices.",
    emptyTitle: "No requests yet",
    emptyBody: "After a chat, each request appears here.",
    col: {
      time: "Time",
      model: "Provider · model",
      input: "Input tokens",
      output: "Output tokens",
      cost: "Cost",
      duration: "Duration",
      outcome: "Outcome",
    },
    fallback: "{n} fallback attempts",
    unknownCost: "unknown",
    seconds: "{s} s",
    outcome: { ok: "Succeeded", cancelled: "Cancelled", error: "Error" },
  },

  tasksView: {
    title: "Tasks",
    description: "Recent chats and plans with their steps.",
    emptyTitle: "No tasks yet",
    emptyBody: "Tasks appear here once you start a chat.",
    status: {
      queued: "Queued",
      running: "Running",
      paused: "Paused",
      waiting_approval: "Waiting for approval",
      succeeded: "Done",
      failed: "Failed",
      cancelled: "Cancelled",
    },
    kind: { chat: "Chat", plan: "Plan", subagent: "Subagent" },
  },


  destinationPage: {
    status: "Status",
    loading: "Loading status…",
    unknownTitle: "Status unknown",
    unknownBody:
      "Without the HAMZA core this window cannot tell what {name} can do. Nothing here works yet.",
    notRegisteredTitle: "Not registered",
    notRegisteredBody: "No capability for {name} is registered in this build.",
    availableTitle: "{name} has a working capability",
    availableBody: "The registry reports a capability here as available. Its screen arrives with the feature's phase.",
    plannedTitle: "{name} is planned for Phase {phase}",
    plannedBody:
      "It is not built yet. This page will fill in when the registry marks it available — until then nothing here pretends to work.",
    missingTitle: "{name} is not connected",
    missingBody: "Something it depends on is missing on this Mac.",
    blockedTitle: "{name} is unavailable",
    blockedBody: "It will not be offered on this hardware or license.",
    panelTitle: "What powers this",
    panelDescription: "Live status from HAMZA's capability registry.",
    panelLoading: "Loading capability status…",
    panelUnregistered: "The registry in this build has no entry for this capability.",
  },

  settings: {
    build: {
      title: "This build",
      loading: "Loading build info…",
      app: "App",
      schema: "Database schema",
      journal: "Journal mode",
      fts: "Full-text search",
      ftsOn: "FTS5 available",
      ftsOff: "FTS5 missing",
      dataDir: "Data folder",
    },
    registry: {
      title: "Capability registry",
      description: "Every capability this build knows about, with its live status.",
      loading: "Loading registry…",
      listLabel: "All capabilities",
    },
    motion: {
      title: "Motion",
      description: "Stored on this Mac only, in the interface.",
      legend: "Motion preference",
      systemLabel: "Follow macOS",
      systemHintReduced: "macOS currently asks to reduce motion.",
      systemHintAllowed: "macOS currently allows motion.",
      reduceLabel: "Reduce motion",
      reduceHint: "Turn off animation in HAMZA regardless of macOS.",
    },
    keyboard: {
      title: "Keyboard",
      moveBetween: "Move between sections in the sidebar",
    },
  },

  language: {
    title: "Language / Til",
    description: "The interface language is stored on this Mac and changes immediately.",
    legend: "Interface language",
    uz: "Oʻzbekcha",
    en: "English",
  },
};
