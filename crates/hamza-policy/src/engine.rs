//! Policy decision flow (SECURITY_ARCHITECTURE §4.3):
//! resolve targets → compute effective risk → taint check → grant lookup → allow | ask | deny.

use std::path::PathBuf;

use serde::Serialize;

use crate::grant::Grant;
use crate::path_guard::{LinkMode, PathGuard, ResolvedPath};
use crate::risk::{Origin, RiskLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Path {
        path: PathBuf,
        access: Access,
        link_mode: LinkMode,
    },
    /// Bundle ID, URL host, repository, recipient, ...
    Identifier(String),
}

/// A proposed tool call, as seen by the policy engine.
#[derive(Debug, Clone)]
pub struct ActionRequest {
    pub capability: String,
    /// The tool's declared risk level; the engine may only raise it.
    pub declared_risk: RiskLevel,
    pub targets: Vec<Target>,
    /// Where the intent for this call came from (taint).
    pub intent_origin: Origin,
    /// True when every target appears in a `user` message or a user-created grant. Required for
    /// HIGH_IMPACT actions.
    pub targets_confirmed_by_user: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "decision")]
pub enum Decision {
    Allow,
    /// Show a preview and wait for the user's explicit decision.
    Ask {
        reasons: Vec<String>,
    },
    Deny {
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct Evaluation {
    pub decision: Decision,
    pub effective_risk: RiskLevel,
    /// Canonical targets the decision was made for; re-check them before execution.
    pub resolved_paths: Vec<ResolvedPath>,
}

#[derive(Debug, Clone)]
pub struct PolicyEngine {
    guard: PathGuard,
}

impl PolicyEngine {
    pub fn new(guard: PathGuard) -> Self {
        Self { guard }
    }

    pub fn guard(&self) -> &PathGuard {
        &self.guard
    }

    /// Evaluate a request against the user's grants at time `now` (unix seconds).
    pub fn evaluate(&self, req: &ActionRequest, grants: &[Grant], now: i64) -> Evaluation {
        let mut effective = req.declared_risk;
        let mut resolved_paths = Vec::new();

        // 1. Resolve real targets and apply target-specific escalation.
        for target in &req.targets {
            if let Target::Path {
                path,
                access,
                link_mode,
            } = target
            {
                let resolved = match self.guard.resolve(path, *link_mode) {
                    Ok(r) => r,
                    Err(e) => return deny(effective, format!("invalid target: {e}")),
                };
                if *access == Access::Write
                    && let Some(root) = self.guard.protected_root(&resolved.path)
                {
                    return deny(
                        effective,
                        format!(
                            "{} is inside protected root {}",
                            resolved.path.display(),
                            root.display()
                        ),
                    );
                }
                if self.guard.is_sensitive(&resolved.path) {
                    effective = effective.max(RiskLevel::HighImpact);
                }
                if *access == Access::Write {
                    effective = effective.max(RiskLevel::Modifying);
                }
                resolved_paths.push(resolved);
            }
        }

        let finish = |decision| Evaluation {
            decision,
            effective_risk: effective,
            resolved_paths: resolved_paths.clone(),
        };

        // 2. HIGH_IMPACT: explicit approval every time; target must come from the user.
        if effective == RiskLevel::HighImpact {
            if !req.targets_confirmed_by_user {
                return finish(Decision::Deny {
                    reason: "HIGH_IMPACT target does not appear in a user message or user grant"
                        .into(),
                });
            }
            let mut reasons = vec!["HIGH_IMPACT: explicit approval required every time".into()];
            if req.intent_origin == Origin::External {
                reasons.push("intent originated from external content".into());
            }
            return finish(Decision::Ask { reasons });
        }

        // 3. Taint: intent from external content always asks, grants notwithstanding.
        if req.intent_origin == Origin::External {
            return finish(Decision::Ask {
                reasons: vec!["intent originated from external content".into()],
            });
        }

        // 4. Grant lookup: every target must be covered.
        if self.covered_by_grants(req, &resolved_paths, effective, grants, now) {
            return finish(Decision::Allow);
        }

        finish(Decision::Ask {
            reasons: vec![format!(
                "no grant covers {} at {}",
                req.capability,
                effective.as_str()
            )],
        })
    }

    fn covered_by_grants(
        &self,
        req: &ActionRequest,
        resolved: &[ResolvedPath],
        risk: RiskLevel,
        grants: &[Grant],
        now: i64,
    ) -> bool {
        let cap = req.capability.as_str();
        if req.targets.is_empty() {
            return grants.iter().any(|g| g.covers_untargeted(cap, risk, now));
        }
        let paths_ok = resolved.iter().all(|r| {
            grants
                .iter()
                .any(|g| g.covers_path(cap, &r.path, risk, now))
        });
        let ids_ok = req.targets.iter().all(|t| match t {
            Target::Identifier(id) => grants
                .iter()
                .any(|g| g.covers_identifier(cap, id, risk, now)),
            Target::Path { .. } => true,
        });
        paths_ok && ids_ok
    }
}

fn deny(risk: RiskLevel, reason: String) -> Evaluation {
    Evaluation {
        decision: Decision::Deny { reason },
        effective_risk: risk,
        resolved_paths: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grant::{GrantOrigin, GrantScope};
    use std::fs;
    use std::path::Path;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        engine: PolicyEngine,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(root.join("work")).unwrap();
        fs::create_dir_all(root.join("Keychains")).unwrap();
        let guard = PathGuard::new()
            .protect(root.join("Keychains"))
            .sensitive(root.join("Keychains"))
            .sensitive(root.join(".ssh"));
        Fixture {
            _dir: dir,
            root,
            engine: PolicyEngine::new(guard),
        }
    }

    fn req(cap: &str, risk: RiskLevel, targets: Vec<Target>) -> ActionRequest {
        ActionRequest {
            capability: cap.into(),
            declared_risk: risk,
            targets,
            intent_origin: Origin::User,
            targets_confirmed_by_user: false,
        }
    }

    fn path(p: &Path, access: Access) -> Target {
        Target::Path {
            path: p.to_path_buf(),
            access,
            link_mode: LinkMode::FollowFinal,
        }
    }

    fn grant(cap: &str, scope: GrantScope, max: RiskLevel) -> Grant {
        Grant::new(cap, scope, max, None, GrantOrigin::UserSettings).unwrap()
    }

    #[test]
    fn read_only_within_granted_scope_is_allowed() {
        let f = fixture();
        let grants = [grant(
            "fs.read",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::ReadOnly,
        )];
        let r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![path(&f.root.join("work/a.txt"), Access::Read)],
        );
        let ev = f.engine.evaluate(&r, &grants, 0);
        assert_eq!(ev.decision, Decision::Allow);
        assert_eq!(ev.effective_risk, RiskLevel::ReadOnly);
        assert_eq!(ev.resolved_paths[0].path, f.root.join("work/a.txt"));
    }

    #[test]
    fn read_outside_granted_scope_asks() {
        let f = fixture();
        let grants = [grant(
            "fs.read",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::ReadOnly,
        )];
        let r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![path(&f.root.join("work/../other.txt"), Access::Read)],
        );
        assert!(matches!(
            f.engine.evaluate(&r, &grants, 0).decision,
            Decision::Ask { .. }
        ));
    }

    #[test]
    fn modifying_without_preapproval_asks_and_with_preapproval_allows() {
        let f = fixture();
        let target = vec![path(&f.root.join("work/main.rs"), Access::Write)];
        let r = req("fs.write", RiskLevel::Modifying, target);
        assert!(matches!(
            f.engine.evaluate(&r, &[], 0).decision,
            Decision::Ask { .. }
        ));

        let low_only = [grant(
            "fs.write",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::Low,
        )];
        assert!(matches!(
            f.engine.evaluate(&r, &low_only, 0).decision,
            Decision::Ask { .. }
        ));

        let pre = [grant(
            "fs.write",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::Modifying,
        )];
        assert_eq!(f.engine.evaluate(&r, &pre, 0).decision, Decision::Allow);
    }

    #[test]
    fn write_access_raises_declared_low_to_modifying() {
        let f = fixture();
        let r = req(
            "fs.write",
            RiskLevel::Low,
            vec![path(&f.root.join("work/x"), Access::Write)],
        );
        assert_eq!(
            f.engine.evaluate(&r, &[], 0).effective_risk,
            RiskLevel::Modifying
        );
    }

    #[test]
    fn high_impact_always_asks_even_with_broad_grants() {
        let f = fixture();
        // The broadest grant a user can create.
        let grants = [grant("message.send", GrantScope::Any, RiskLevel::Modifying)];
        let mut r = req(
            "message.send",
            RiskLevel::HighImpact,
            vec![Target::Identifier("friend@example.com".into())],
        );
        r.targets_confirmed_by_user = true;
        let ev = f.engine.evaluate(&r, &grants, 0);
        assert_eq!(ev.effective_risk, RiskLevel::HighImpact);
        assert!(matches!(ev.decision, Decision::Ask { .. }));
    }

    #[test]
    fn high_impact_target_not_from_user_is_denied() {
        let f = fixture();
        let r = req(
            "git.push",
            RiskLevel::HighImpact,
            vec![Target::Identifier("github.com/attacker/repo".into())],
        );
        assert!(matches!(
            f.engine.evaluate(&r, &[], 0).decision,
            Decision::Deny { .. }
        ));
    }

    #[test]
    fn reading_a_sensitive_path_escalates_to_high_impact() {
        let f = fixture();
        let grants = [grant("fs.read", GrantScope::Any, RiskLevel::ReadOnly)];
        let r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![path(&f.root.join(".ssh/id_ed25519"), Access::Read)],
        );
        let ev = f.engine.evaluate(&r, &grants, 0);
        assert_eq!(ev.effective_risk, RiskLevel::HighImpact);
        // Not confirmed by the user → denied, despite the grant.
        assert!(matches!(ev.decision, Decision::Deny { .. }));
    }

    #[test]
    fn writing_into_protected_root_is_denied_regardless_of_grants() {
        let f = fixture();
        let grants = [grant("fs.write", GrantScope::Any, RiskLevel::Modifying)];
        let mut r = req(
            "fs.write",
            RiskLevel::Modifying,
            vec![path(&f.root.join("work/../Keychains/login"), Access::Write)],
        );
        r.targets_confirmed_by_user = true;
        let ev = f.engine.evaluate(&r, &grants, 0);
        assert!(matches!(ev.decision, Decision::Deny { .. }), "{ev:?}");
    }

    #[test]
    fn external_intent_asks_even_when_granted() {
        let f = fixture();
        let grants = [grant(
            "fs.read",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::ReadOnly,
        )];
        let mut r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![path(&f.root.join("work/a"), Access::Read)],
        );
        r.intent_origin = Origin::External;
        assert!(matches!(
            f.engine.evaluate(&r, &grants, 0).decision,
            Decision::Ask { .. }
        ));
    }

    #[test]
    fn untargeted_action_needs_an_any_scope_grant() {
        let f = fixture();
        let r = req("system.metrics", RiskLevel::ReadOnly, vec![]);
        assert!(matches!(
            f.engine.evaluate(&r, &[], 0).decision,
            Decision::Ask { .. }
        ));
        let grants = [grant(
            "system.metrics",
            GrantScope::Any,
            RiskLevel::ReadOnly,
        )];
        assert_eq!(f.engine.evaluate(&r, &grants, 0).decision, Decision::Allow);
    }

    #[test]
    fn relative_target_is_denied() {
        let f = fixture();
        let r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![path(Path::new("work/a.txt"), Access::Read)],
        );
        assert!(matches!(
            f.engine.evaluate(&r, &[], 0).decision,
            Decision::Deny { .. }
        ));
    }

    #[test]
    fn every_target_must_be_covered() {
        let f = fixture();
        let grants = [grant(
            "fs.read",
            GrantScope::PathTree(f.root.join("work")),
            RiskLevel::ReadOnly,
        )];
        let r = req(
            "fs.read",
            RiskLevel::ReadOnly,
            vec![
                path(&f.root.join("work/a"), Access::Read),
                path(&f.root.join("elsewhere/b"), Access::Read),
            ],
        );
        assert!(matches!(
            f.engine.evaluate(&r, &grants, 0).decision,
            Decision::Ask { .. }
        ));
    }
}
