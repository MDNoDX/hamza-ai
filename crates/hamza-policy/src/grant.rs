//! Standing grants (SECURITY_ARCHITECTURE §4.1). Only the user creates grants; the model can
//! only request them. Fields are private so a grant can only be built through [`Grant::new`],
//! which refuses to pre-approve HIGH_IMPACT actions.

use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

use crate::risk::RiskLevel;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GrantError {
    #[error("HIGH_IMPACT actions can never be pre-approved by a grant")]
    HighImpactNotPreApprovable,
    #[error("grant capability must not be empty")]
    EmptyCapability,
    #[error("path scope must be an absolute, canonical path: {0}")]
    NonCanonicalScope(PathBuf),
}

/// Who created the grant. There is deliberately no variant for the model or for HAMZA itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantOrigin {
    /// Created on the Permissions screen.
    UserSettings,
    /// Created by the user while approving a specific request ("always allow for this folder").
    UserApproval,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum GrantScope {
    /// Any target (used for capabilities without targets, e.g. reading system metrics).
    Any,
    /// A canonical directory tree; matched component-wise.
    PathTree(PathBuf),
    /// An exact identifier such as a bundle ID or provider name.
    Identifier(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Grant {
    capability: String,
    scope: GrantScope,
    max_risk: RiskLevel,
    /// Unix seconds; `None` = never expires.
    expires_at: Option<i64>,
    origin: GrantOrigin,
}

impl Grant {
    pub fn new(
        capability: impl Into<String>,
        scope: GrantScope,
        max_risk: RiskLevel,
        expires_at: Option<i64>,
        origin: GrantOrigin,
    ) -> Result<Self, GrantError> {
        let capability = capability.into();
        if capability.trim().is_empty() {
            return Err(GrantError::EmptyCapability);
        }
        if !max_risk.is_pre_approvable() {
            return Err(GrantError::HighImpactNotPreApprovable);
        }
        if let GrantScope::PathTree(p) = &scope
            && (!p.is_absolute() || has_dot_components(p))
        {
            return Err(GrantError::NonCanonicalScope(p.clone()));
        }
        Ok(Self {
            capability,
            scope,
            max_risk,
            expires_at,
            origin,
        })
    }

    pub fn capability(&self) -> &str {
        &self.capability
    }
    pub fn scope(&self) -> &GrantScope {
        &self.scope
    }
    pub fn max_risk(&self) -> RiskLevel {
        self.max_risk
    }
    pub fn expires_at(&self) -> Option<i64> {
        self.expires_at
    }
    pub fn origin(&self) -> GrantOrigin {
        self.origin
    }

    pub fn is_expired(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|t| now >= t)
    }

    /// `capability` matches exactly, or the grant ends in `.*` and is a prefix (`fs.*`).
    pub fn matches_capability(&self, capability: &str) -> bool {
        match self.capability.strip_suffix(".*") {
            Some(prefix) => capability
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('.')),
            None => self.capability == capability,
        }
    }

    /// Does this grant cover an action at `risk` on a canonical `path`?
    pub fn covers_path(&self, capability: &str, path: &Path, risk: RiskLevel, now: i64) -> bool {
        self.usable(capability, risk, now)
            && match &self.scope {
                GrantScope::Any => true,
                GrantScope::PathTree(root) => path.starts_with(root),
                GrantScope::Identifier(_) => false,
            }
    }

    pub fn covers_identifier(&self, capability: &str, id: &str, risk: RiskLevel, now: i64) -> bool {
        self.usable(capability, risk, now)
            && match &self.scope {
                GrantScope::Any => true,
                GrantScope::Identifier(own) => own == id,
                GrantScope::PathTree(_) => false,
            }
    }

    pub fn covers_untargeted(&self, capability: &str, risk: RiskLevel, now: i64) -> bool {
        self.usable(capability, risk, now) && self.scope == GrantScope::Any
    }

    fn usable(&self, capability: &str, risk: RiskLevel, now: i64) -> bool {
        // Defense in depth: even a corrupted grant never covers HIGH_IMPACT.
        risk.is_pre_approvable()
            && risk <= self.max_risk
            && !self.is_expired(now)
            && self.matches_capability(capability)
    }
}

fn has_dot_components(p: &Path) -> bool {
    p.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abs(path: &str) -> PathBuf {
        format!("{}{path}", if cfg!(windows) { "C:" } else { "" }).into()
    }

    fn tree(path: &str, risk: RiskLevel) -> Grant {
        Grant::new(
            "fs.write",
            GrantScope::PathTree(abs(path)),
            risk,
            None,
            GrantOrigin::UserSettings,
        )
        .unwrap()
    }

    #[test]
    fn high_impact_grant_cannot_be_created() {
        let err = Grant::new(
            "fs.delete_permanent",
            GrantScope::Any,
            RiskLevel::HighImpact,
            None,
            GrantOrigin::UserSettings,
        )
        .unwrap_err();
        assert_eq!(err, GrantError::HighImpactNotPreApprovable);
    }

    #[test]
    fn rejects_relative_or_dotted_scopes_and_empty_capability() {
        // ("/a/./b" is fine: Path::components() already normalizes "." away.)
        for p in ["relative/dir", "/Users/a/../b", "../x"] {
            assert!(
                Grant::new(
                    "fs.read",
                    GrantScope::PathTree(p.into()),
                    RiskLevel::ReadOnly,
                    None,
                    GrantOrigin::UserSettings
                )
                .is_err(),
                "{p}"
            );
        }
        assert_eq!(
            Grant::new(
                " ",
                GrantScope::Any,
                RiskLevel::Low,
                None,
                GrantOrigin::UserSettings
            )
            .unwrap_err(),
            GrantError::EmptyCapability
        );
    }

    #[test]
    fn path_scope_is_component_wise() {
        let g = tree("/Users/a/Projects", RiskLevel::Modifying);
        let now = 0;
        assert!(g.covers_path(
            "fs.write",
            &abs("/Users/a/Projects/x/y.rs"),
            RiskLevel::Modifying,
            now
        ));
        assert!(!g.covers_path(
            "fs.write",
            &abs("/Users/a/ProjectsEvil/y.rs"),
            RiskLevel::Modifying,
            now
        ));
    }

    #[test]
    fn grant_never_covers_more_risk_than_its_max() {
        let g = tree("/w", RiskLevel::Low);
        assert!(g.covers_path("fs.write", &abs("/w/a"), RiskLevel::Low, 0));
        assert!(!g.covers_path("fs.write", &abs("/w/a"), RiskLevel::Modifying, 0));
        assert!(!g.covers_path("fs.write", &abs("/w/a"), RiskLevel::HighImpact, 0));
    }

    #[test]
    fn expired_grants_do_not_apply() {
        let g = Grant::new(
            "system.metrics",
            GrantScope::Any,
            RiskLevel::ReadOnly,
            Some(100),
            GrantOrigin::UserApproval,
        )
        .unwrap();
        assert!(g.covers_untargeted("system.metrics", RiskLevel::ReadOnly, 99));
        assert!(!g.covers_untargeted("system.metrics", RiskLevel::ReadOnly, 100));
    }

    #[test]
    fn wildcard_capability_matches_dotted_children_only() {
        let g = Grant::new(
            "fs.*",
            GrantScope::Any,
            RiskLevel::ReadOnly,
            None,
            GrantOrigin::UserSettings,
        )
        .unwrap();
        assert!(g.matches_capability("fs.read"));
        assert!(!g.matches_capability("fsx.read"));
        assert!(!g.matches_capability("fs"));
    }

    #[test]
    fn identifier_scope_matches_exactly() {
        let g = Grant::new(
            "app.control",
            GrantScope::Identifier("com.apple.Safari".into()),
            RiskLevel::Low,
            None,
            GrantOrigin::UserSettings,
        )
        .unwrap();
        assert!(g.covers_identifier("app.control", "com.apple.Safari", RiskLevel::Low, 0));
        assert!(!g.covers_identifier("app.control", "com.apple.Mail", RiskLevel::Low, 0));
        assert!(!g.covers_untargeted("app.control", RiskLevel::Low, 0));
    }
}
