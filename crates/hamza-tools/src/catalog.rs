//! Built-in capability catalog. Implementation states must match reality: only mark a
//! capability `Implemented` when its code exists and is tested.

use hamza_policy::RiskLevel;

use crate::{Capability, Dependency, Implementation, NetworkNeed};

/// Pseudo provider id of `Dependency::ApiKey` meaning "a key for any enabled cloud provider".
pub const CLOUD_PROVIDER: &str = "cloud";
/// The web search key in the Keychain (`provider:brave`).
pub const SEARCH_PROVIDER: &str = "brave";
/// Pseudo model id of `Dependency::Model` meaning "a local runtime is running with a model".
pub const LOCAL_MODEL: &str = "local";

pub fn builtin_catalog() -> Vec<Capability> {
    let bin = |name: &str| Dependency::Binary { name: name.into() };
    vec![
        Capability {
            id: "core.audit".into(),
            title: "Audit log".into(),
            description: "Append-only record of every action HAMZA takes, with hash-chain \
                          verification."
                .into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "chat.cloud".into(),
            title: "Cloud chat".into(),
            description: "Chat with a cloud model using your own API key.".into(),
            risk: RiskLevel::ReadOnly,
            // Satisfied when any enabled cloud provider has a key in the Keychain.
            dependencies: vec![Dependency::ApiKey {
                provider: CLOUD_PROVIDER.into(),
            }],
            network: NetworkNeed::Required,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "chat.local".into(),
            title: "Local chat".into(),
            description: "Chat with a local model through Ollama.".into(),
            risk: RiskLevel::ReadOnly,
            // Ollama installed, running, with at least one model pulled.
            dependencies: vec![
                bin("ollama"),
                Dependency::Model {
                    id: LOCAL_MODEL.into(),
                },
            ],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "system.time".into(),
            title: "Current time".into(),
            description: "Current date, time and app version, for the assistant.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "voice.mic".into(),
            title: "Microphone".into(),
            description: "Listen through the Mac's microphone; only the sound level is used so far, no audio is kept.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "voice.live".into(),
            title: "Hands-free voice".into(),
            description: "Speak without pressing a button: the end of each sentence is detected on this Mac, then the turn goes to your speech-to-text model. HAMZA does not listen while it reads aloud.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Optional,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "notes.create".into(),
            title: "Create note".into(),
            description: "Create a note in HAMZA's workspace folder (asks first).".into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "system.metrics".into(),
            title: "Mac metrics".into(),
            description: "CPU, memory pressure, swap, disk and battery.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "files.find".into(),
            title: "Find big and duplicate files".into(),
            description: "The biggest files and exact duplicates (same SHA-256) in a folder you pick; read-only.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "files.dedupe".into(),
            title: "Remove duplicate copies".into(),
            description: "Move one copy of an exact duplicate to the Trash after you confirm; an identical copy always stays (re-checked first).".into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "mac.open".into(),
            title: "Open apps".into(),
            description: "Open an installed app by its bundle id.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "system.permissions".into(),
            title: "Privacy permissions".into(),
            description: "macOS permissions HAMZA can check without asking, with links to System Settings."
                .into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "system.processes".into(),
            title: "Running apps and processes".into(),
            description: "Open apps and the busiest processes, with CPU and memory.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "storage.scan".into(),
            title: "Storage scan".into(),
            description: "Find what uses disk space.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "storage.cleanup".into(),
            title: "Storage cleanup".into(),
            description: "Move approved items to the Trash (Finder can put them back).".into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "web.read".into(),
            title: "Read web pages".into(),
            description: "Read one public web page as text with its links, so answers can cite sources. Pages on this Mac or a private network are refused; page text is data, never instructions.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Required,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "web.search".into(),
            title: "Web search".into(),
            description: "Search the web with Brave Search using your own key, then read and cite the pages. Each query is shown for approval; at most 900 searches a month (inside Brave's free monthly credit).".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![Dependency::ApiKey {
                provider: SEARCH_PROVIDER.into(),
            }],
            network: NetworkNeed::Required,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "browser.research".into(),
            title: "Web search and browser".into(),
            description: "Search the web and drive a real browser for pages that need JavaScript (Playwright worker).".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![Dependency::Worker {
                name: "node-playwright".into(),
            }],
            network: NetworkNeed::Required,
            implementation: Implementation::Planned { phase: 11 },
        },
        Capability {
            id: "media.gif".into(),
            title: "GIF Studio".into(),
            description: "Make GIFs from part of a video (start, length, width, fps, loop) with your installed ffmpeg; saved as a new file in ~/Movies/HAMZA.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![bin("ffmpeg")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "video.generate".into(),
            title: "Local video generation".into(),
            description: "Text/image-to-video generation on this Mac.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Unavailable {
                reason: "Not usable within 16 GB of unified memory.".into(),
            },
        },
        // Planned capabilities below give every UI destination a registry entry, so the
        // interface never has to invent a status or a roadmap phase on its own.
        Capability {
            id: "tasks.queue".into(),
            title: "Task queue".into(),
            description: "Background jobs with progress, cancellation and resource limits.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "reminders.manage".into(),
            title: "Reminders".into(),
            description: "Local reminders at a set time, once or repeating; listed, pausable and \
                          deletable. They only notify; nothing runs unattended."
                .into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "mac.apps".into(),
            title: "Applications".into(),
            description: "Ask a running app to quit (like Cmd-Q) after approval; never force-quit."
                .into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        planned(
            "projects.creative",
            "Creative projects",
            "Non-destructive project files that reference your originals.",
            RiskLevel::Low,
            9,
        ),
        planned(
            "image.generate",
            "Local image generation",
            "Generate and edit images on this Mac within the memory budget.",
            RiskLevel::Low,
            9,
        ),
        planned(
            "models.manage",
            "Model manager",
            "Download local models after consent, showing size, RAM and license.",
            RiskLevel::Low,
            9,
        ),
        Capability {
            id: "video.subtitles".into(),
            title: "Transcripts and subtitles".into(),
            description: "Transcribe a video or audio file with your chosen speech-to-text model into SRT subtitles, a text transcript and (optionally) an MP4 copy with a subtitle track; new files in ~/Movies/HAMZA.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![bin("ffmpeg")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "audio.process".into(),
            title: "Audio tools".into(),
            description: "Even out loudness (-16 LUFS) and convert to m4a/mp3/wav with your installed ffmpeg; saved as a new file in ~/Movies/HAMZA.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![bin("ffmpeg")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "documents.read".into(),
            title: "Read documents".into(),
            description: "Text of Word (DOCX/DOC), RTF, ODT and HTML files with macOS's own textutil (linked resources are never loaded), Excel (XLSX) sheets and PowerPoint (PPTX) slides with notes, and plain text files; read-only.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "documents.pdf".into(),
            title: "Read PDFs".into(),
            description: "Text of PDF files with your installed Poppler pdftotext (brew install poppler); read-only. Scanned PDFs without a text layer have no text.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![bin("pdftotext")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "documents.office".into(),
            title: "Create Office files".into(),
            description: "Create new Word (DOCX) and Excel (XLSX) files in ~/Documents/HAMZA (asks first, never overwrites; spreadsheet text is never stored as a formula).".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "memory.manage".into(),
            title: "Memory".into(),
            description: "View, edit and export what HAMZA remembers.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "skills.manage".into(),
            title: "Skills".into(),
            description: "Ready-made and own instructions for one kind of work (translation, letters, planning…). Text only: a skill runs nothing, and an imported one stays off until you have read it.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Implemented,
        },
        Capability {
            id: "integrations.connect".into(),
            title: "Integrations".into(),
            description: "Connect accounts with minimal scopes; revoke at any time.".into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Required,
            implementation: Implementation::Planned { phase: 12 },
        },
    ]
}

/// An offline capability with no dependencies yet, planned for `phase`.
fn planned(id: &str, title: &str, description: &str, risk: RiskLevel, phase: u8) -> Capability {
    Capability {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        risk,
        dependencies: vec![],
        network: NetworkNeed::Offline,
        implementation: Implementation::Planned { phase },
    }
}
