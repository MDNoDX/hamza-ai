//! Capability registry (ARCHITECTURE §4.1). The UI renders availability only from
//! [`CapabilityRegistry::status`] — never from hard-coded flags.

mod catalog;
mod probe;

use std::collections::BTreeMap;

use hamza_policy::RiskLevel;
use serde::Serialize;
use thiserror::Error;

pub use catalog::{CLOUD_PROVIDER, LOCAL_MODEL, SEARCH_PROVIDER, builtin_catalog};
pub use probe::{DependencyProbe, SystemProbe};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Dependency {
    /// An executable found on PATH or a well-known install dir (e.g. `ollama`, `ffmpeg`).
    Binary { name: String },
    /// An API key stored in the macOS Keychain for a provider.
    ApiKey { provider: String },
    /// An on-demand worker runtime (Python/Node) installed with the user's consent.
    Worker { name: String },
    /// A macOS TCC permission (Accessibility, Screen Recording, Full Disk Access, ...).
    Permission { name: String },
    /// A downloaded model.
    Model { id: String },
}

impl Dependency {
    pub fn label(&self) -> String {
        match self {
            Dependency::Binary { name } => format!("program `{name}`"),
            Dependency::ApiKey { provider } => format!("{provider} API key"),
            Dependency::Worker { name } => format!("{name} worker"),
            Dependency::Permission { name } => format!("{name} permission"),
            Dependency::Model { id } => format!("model {id}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkNeed {
    Offline,
    Optional,
    Required,
}

/// Whether HAMZA itself has code for this capability yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum Implementation {
    Implemented,
    /// Not built yet; planned for the given roadmap phase.
    Planned {
        phase: u8,
    },
    /// Will not be offered on this hardware/licensing (status UNAVAILABLE in the roadmap).
    Unavailable {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Capability {
    pub id: String,
    pub title: String,
    pub description: String,
    pub risk: RiskLevel,
    pub dependencies: Vec<Dependency>,
    pub network: NetworkNeed,
    pub implementation: Implementation,
}

/// What the UI may claim about a capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum CapabilityStatus {
    Available,
    Missing {
        missing: Vec<Dependency>,
    },
    /// Not implemented yet. `missing` still reports real dependency checks.
    Planned {
        phase: u8,
        missing: Vec<Dependency>,
    },
    Blocked {
        reason: String,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RegistryError {
    #[error("capability {0} is already registered")]
    Duplicate(String),
    #[error("capability id {0:?} must be non-empty dotted lowercase (e.g. storage.scan)")]
    InvalidId(String),
    #[error("unknown capability {0}")]
    Unknown(String),
}

#[derive(Debug, Default)]
pub struct CapabilityRegistry {
    caps: BTreeMap<String, Capability>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registry pre-filled with HAMZA's built-in catalog.
    pub fn with_builtins() -> Result<Self, RegistryError> {
        let mut reg = Self::new();
        for cap in builtin_catalog() {
            reg.register(cap)?;
        }
        Ok(reg)
    }

    pub fn register(&mut self, cap: Capability) -> Result<(), RegistryError> {
        if !valid_id(&cap.id) {
            return Err(RegistryError::InvalidId(cap.id));
        }
        if self.caps.contains_key(&cap.id) {
            return Err(RegistryError::Duplicate(cap.id));
        }
        self.caps.insert(cap.id.clone(), cap);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Capability> {
        self.caps.get(id)
    }

    pub fn len(&self) -> usize {
        self.caps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.caps.is_empty()
    }

    pub fn status(
        &self,
        id: &str,
        probe: &dyn DependencyProbe,
    ) -> Result<CapabilityStatus, RegistryError> {
        let cap = self
            .get(id)
            .ok_or_else(|| RegistryError::Unknown(id.to_owned()))?;
        Ok(status_of(cap, probe))
    }

    /// All capabilities with their current status, ordered by id.
    pub fn statuses(&self, probe: &dyn DependencyProbe) -> Vec<(&Capability, CapabilityStatus)> {
        self.caps
            .values()
            .map(|c| (c, status_of(c, probe)))
            .collect()
    }
}

fn status_of(cap: &Capability, probe: &dyn DependencyProbe) -> CapabilityStatus {
    let missing = || -> Vec<Dependency> {
        cap.dependencies
            .iter()
            .filter(|d| !probe.is_satisfied(d))
            .cloned()
            .collect()
    };
    match &cap.implementation {
        Implementation::Unavailable { reason } => CapabilityStatus::Blocked {
            reason: reason.clone(),
        },
        Implementation::Planned { phase } => CapabilityStatus::Planned {
            phase: *phase,
            missing: missing(),
        },
        Implementation::Implemented => {
            let missing = missing();
            if missing.is_empty() {
                CapabilityStatus::Available
            } else {
                CapabilityStatus::Missing { missing }
            }
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Probe that reports a fixed set of dependencies as satisfied.
    struct FakeProbe(Vec<Dependency>);
    impl DependencyProbe for FakeProbe {
        fn is_satisfied(&self, dep: &Dependency) -> bool {
            self.0.contains(dep)
        }
    }

    fn bin(name: &str) -> Dependency {
        Dependency::Binary { name: name.into() }
    }

    fn cap(id: &str, deps: Vec<Dependency>, implementation: Implementation) -> Capability {
        Capability {
            id: id.into(),
            title: id.into(),
            description: String::new(),
            risk: RiskLevel::ReadOnly,
            dependencies: deps,
            network: NetworkNeed::Offline,
            implementation,
        }
    }

    #[test]
    fn implemented_with_all_deps_is_available() {
        let mut reg = CapabilityRegistry::new();
        reg.register(cap(
            "media.gif",
            vec![bin("ffmpeg")],
            Implementation::Implemented,
        ))
        .unwrap();
        let probe = FakeProbe(vec![bin("ffmpeg")]);
        assert_eq!(
            reg.status("media.gif", &probe).unwrap(),
            CapabilityStatus::Available
        );
    }

    #[test]
    fn implemented_with_missing_deps_lists_exactly_the_missing_ones() {
        let mut reg = CapabilityRegistry::new();
        let key = Dependency::ApiKey {
            provider: "anthropic".into(),
        };
        reg.register(cap(
            "chat.cloud",
            vec![bin("curl"), key.clone()],
            Implementation::Implemented,
        ))
        .unwrap();
        let probe = FakeProbe(vec![bin("curl")]);
        assert_eq!(
            reg.status("chat.cloud", &probe).unwrap(),
            CapabilityStatus::Missing { missing: vec![key] }
        );
    }

    #[test]
    fn planned_capability_is_never_available_even_with_deps() {
        let mut reg = CapabilityRegistry::new();
        reg.register(cap(
            "chat.local",
            vec![bin("ollama")],
            Implementation::Planned { phase: 4 },
        ))
        .unwrap();
        let probe = FakeProbe(vec![bin("ollama")]);
        assert_eq!(
            reg.status("chat.local", &probe).unwrap(),
            CapabilityStatus::Planned {
                phase: 4,
                missing: vec![]
            }
        );
    }

    #[test]
    fn unavailable_capability_is_blocked() {
        let mut reg = CapabilityRegistry::new();
        reg.register(cap(
            "video.generate",
            vec![],
            Implementation::Unavailable {
                reason: "16 GB".into(),
            },
        ))
        .unwrap();
        assert!(matches!(
            reg.status("video.generate", &FakeProbe(vec![])).unwrap(),
            CapabilityStatus::Blocked { .. }
        ));
    }

    #[test]
    fn rejects_duplicates_invalid_ids_and_unknown_lookups() {
        let mut reg = CapabilityRegistry::new();
        reg.register(cap("a.b", vec![], Implementation::Implemented))
            .unwrap();
        assert_eq!(
            reg.register(cap("a.b", vec![], Implementation::Implemented)),
            Err(RegistryError::Duplicate("a.b".into()))
        );
        for bad in ["", "A.b", "a..b", "a b", ".a"] {
            assert!(matches!(
                reg.register(cap(bad, vec![], Implementation::Implemented)),
                Err(RegistryError::InvalidId(_))
            ));
        }
        assert_eq!(
            reg.status("nope", &FakeProbe(vec![])),
            Err(RegistryError::Unknown("nope".into()))
        );
    }

    #[test]
    fn builtin_catalog_registers_cleanly_and_is_honest() {
        let reg = CapabilityRegistry::with_builtins().unwrap();
        assert!(!reg.is_empty());
        // Only what has code and tests is marked implemented (Phase 5: voice; Phase 7: Mac control; Phase 9: media.gif, audio.process; Phase 11: documents.read, documents.pdf, documents.office, web.read, web.search; Phase 13: skills.manage).
        let mut implemented: Vec<_> = builtin_catalog()
            .into_iter()
            .filter(|c| c.implementation == Implementation::Implemented)
            .map(|c| c.id)
            .collect();
        implemented.sort();
        assert_eq!(
            implemented,
            vec![
                "audio.process",
                "chat.cloud",
                "chat.local",
                "core.audit",
                "documents.office",
                "documents.pdf",
                "documents.read",
                "files.dedupe",
                "files.find",
                "mac.apps",
                "mac.open",
                "media.gif",
                "memory.manage",
                "notes.create",
                "reminders.manage",
                "skills.manage",
                "storage.cleanup",
                "storage.scan",
                "system.metrics",
                "system.permissions",
                "system.processes",
                "system.time",
                "tasks.queue",
                "video.subtitles",
                "voice.live",
                "voice.mic",
                "web.read",
                "web.search"
            ]
        );
        // The SystemProbe never claims a key or a local model, so chat stays unavailable until
        // the core's probe confirms them.
        let probe = SystemProbe::with_dirs(vec![]);
        assert!(matches!(
            reg.status("chat.cloud", &probe).unwrap(),
            CapabilityStatus::Missing { .. }
        ));
    }
}
