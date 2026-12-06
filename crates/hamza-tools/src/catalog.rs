//! Built-in capability catalog. Implementation states must match reality: only mark a
//! capability `Implemented` when its code exists and is tested.

use hamza_policy::RiskLevel;

use crate::{Capability, Dependency, Implementation, NetworkNeed};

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
            dependencies: vec![Dependency::ApiKey {
                provider: "anthropic".into(),
            }],
            network: NetworkNeed::Required,
            implementation: Implementation::Planned { phase: 4 },
        },
        Capability {
            id: "chat.local".into(),
            title: "Local chat".into(),
            description: "Chat with a local model through Ollama.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![bin("ollama")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Planned { phase: 4 },
        },
        Capability {
            id: "system.metrics".into(),
            title: "Mac metrics".into(),
            description: "CPU, memory pressure, swap, disk and battery.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Planned { phase: 5 },
        },
        Capability {
            id: "storage.scan".into(),
            title: "Storage scan".into(),
            description: "Find what uses disk space.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Planned { phase: 5 },
        },
        Capability {
            id: "storage.cleanup".into(),
            title: "Storage cleanup".into(),
            description: "Move approved items to Trash or quarantine, with restore.".into(),
            risk: RiskLevel::Modifying,
            dependencies: vec![],
            network: NetworkNeed::Offline,
            implementation: Implementation::Planned { phase: 5 },
        },
        Capability {
            id: "browser.research".into(),
            title: "Web research".into(),
            description: "Search and read pages, report with citations.".into(),
            risk: RiskLevel::ReadOnly,
            dependencies: vec![Dependency::Worker {
                name: "node-playwright".into(),
            }],
            network: NetworkNeed::Required,
            implementation: Implementation::Planned { phase: 6 },
        },
        Capability {
            id: "media.gif".into(),
            title: "GIF Studio".into(),
            description: "Make GIFs from video with size/fps/loop targets.".into(),
            risk: RiskLevel::Low,
            dependencies: vec![bin("ffmpeg")],
            network: NetworkNeed::Offline,
            implementation: Implementation::Planned { phase: 7 },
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
    ]
}
