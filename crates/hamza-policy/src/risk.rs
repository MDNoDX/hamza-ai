use serde::{Deserialize, Serialize};

/// Risk level of an action (SECURITY_ARCHITECTURE §4.2). Ordered from least to most risky.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLevel {
    /// System info, metadata, reading approved files. Auto within granted scope.
    ReadOnly,
    /// Open app, create report/folder in workspace. Auto within scope; logged.
    Low,
    /// Edit code, move files, change settings. Preview + approval; may be pre-approved per scope.
    Modifying,
    /// Permanent delete, send, publish, push, security config. Approval every time.
    HighImpact,
}

impl RiskLevel {
    /// HIGH_IMPACT actions can never be covered by a standing grant.
    pub fn is_pre_approvable(self) -> bool {
        self != RiskLevel::HighImpact
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RiskLevel::ReadOnly => "READ_ONLY",
            RiskLevel::Low => "LOW",
            RiskLevel::Modifying => "MODIFYING",
            RiskLevel::HighImpact => "HIGH_IMPACT",
        }
    }
}

/// Where the intent for an action came from (taint label, SECURITY_ARCHITECTURE §4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    User,
    System,
    /// HAMZA's own measurements.
    ToolTrusted,
    /// Web, email, files, repos, transcripts, OCR, MCP results.
    External,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_ordered_by_risk() {
        assert!(RiskLevel::ReadOnly < RiskLevel::Low);
        assert!(RiskLevel::Low < RiskLevel::Modifying);
        assert!(RiskLevel::Modifying < RiskLevel::HighImpact);
        assert_eq!(
            RiskLevel::Low.max(RiskLevel::HighImpact),
            RiskLevel::HighImpact
        );
    }

    #[test]
    fn only_high_impact_is_not_pre_approvable() {
        assert!(RiskLevel::ReadOnly.is_pre_approvable());
        assert!(RiskLevel::Low.is_pre_approvable());
        assert!(RiskLevel::Modifying.is_pre_approvable());
        assert!(!RiskLevel::HighImpact.is_pre_approvable());
    }

    #[test]
    fn serializes_with_spec_names() {
        for level in [
            RiskLevel::ReadOnly,
            RiskLevel::Low,
            RiskLevel::Modifying,
            RiskLevel::HighImpact,
        ] {
            let json = serde_json::to_string(&level).unwrap();
            assert_eq!(json, format!("\"{}\"", level.as_str()));
            let back: RiskLevel = serde_json::from_str(&json).unwrap();
            assert_eq!(back, level);
        }
    }
}
