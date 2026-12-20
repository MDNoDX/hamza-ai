//! Phase 11 web reading for the owner's own clicks: open one public page on the Research page.
//! The agent reads pages through the `web_fetch` tool (policy gate, taint, audit) instead.
//! Every read is audited, because it is a network request made from this Mac.

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_web::Fetcher;

use crate::ipc::{WebLinkView, WebPageView};
use crate::{AppCore, CoreError};

/// Characters shown on the Research page (the agent can read further in parts).
pub const SHOWN_CHARS: usize = 50_000;

impl AppCore {
    pub async fn web_open(&self, url: &str) -> Result<WebPageView, CoreError> {
        let result = Fetcher::new().fetch(url).await;
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "web.read".into(),
            targets: vec![
                result
                    .as_ref()
                    .map(|p| p.final_url.clone())
                    .unwrap_or_else(|_| url.chars().take(hamza_web::MAX_URL_CHARS).collect()),
            ],
            risk: RiskLevel::ReadOnly.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: match &result {
                Ok(_) => "read".to_owned(),
                Err(e) => format!("not read: {}", e.code()),
            },
            detail: None,
        })?;
        let page = result.map_err(|e| CoreError::coded(e.code(), e.to_string()))?;
        let chars = page.text.chars().count();
        Ok(WebPageView {
            url: page.url,
            final_url: page.final_url,
            title: page.title,
            kind: page.kind,
            chars: u32::try_from(chars).unwrap_or(u32::MAX),
            truncated: page.truncated || chars > SHOWN_CHARS,
            text: page.text.chars().take(SHOWN_CHARS).collect(),
            links: page
                .links
                .into_iter()
                .map(|l| WebLinkView {
                    text: l.text,
                    url: l.url,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[tokio::test]
    async fn local_and_bad_addresses_are_refused_and_audited() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &data.path().join("d"),
            home.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        for (url, code) in [
            ("http://localhost:1420/", "web_private"),
            ("http://169.254.169.254/latest/meta-data/", "web_private"),
            ("file:///etc/passwd", "web_bad_url"),
        ] {
            assert_eq!(core.web_open(url).await.unwrap_err().code(), code, "{url}");
        }
        let audit = core
            .activity(&crate::ipc::ActivityQueryView {
                group: crate::ipc::ActivityGroupView::All,
                since_ts: None,
                text: None,
                before_seq: None,
            })
            .unwrap();
        assert_eq!(
            audit
                .items
                .iter()
                .filter(|e| e.capability == "web.read" && e.outcome.starts_with("not read"))
                .count(),
            3
        );
    }
}
