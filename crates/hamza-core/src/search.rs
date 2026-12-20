//! Phase 11e web search: the owner's Brave Search key (Keychain) and a monthly search count that
//! keeps use inside Brave's free monthly credit. The agent searches through the `web_search` tool
//! (policy gate, approval with the query shown); the Research page searches through
//! [`AppCore::web_search`] (audited).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use hamza_agent::tools::{SearchAccount, SearchUsage};
use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_web::{BraveSearch, WebError};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::ipc::{WebSearchHitView, WebSearchStatusView, WebSearchView};
use crate::keychain::{SecretStore, provider_account, validate_api_key};
use crate::{AppCore, CoreError};

/// The Keychain item (`provider:brave`) and the catalog dependency name.
pub const SEARCH_PROVIDER: &str = hamza_tools::SEARCH_PROVIDER;
/// Searches per calendar month (UTC). Brave's free monthly credit covers about 1,000 web
/// searches; HAMZA stops below that so the owner is never charged without deciding to.
pub const MONTHLY_SEARCH_LIMIT: u32 = 900;
/// Where Brave's dashboard (sign-up, keys, usage) is; opened in the default browser.
pub const KEY_PAGE: &str = "https://api-dashboard.search.brave.com/";
const USAGE_FILE: &str = "web-search-usage.json";
const RESULTS_SHOWN: usize = 10;

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct Usage {
    month: String,
    used: u32,
}

/// The key and the count, shared by the agent tool and the Research page.
pub struct CoreSearchAccount {
    secrets: Arc<dyn SecretStore>,
    usage_path: PathBuf,
    lock: Mutex<()>,
}

fn this_month() -> String {
    chrono::Utc::now().format("%Y-%m").to_string()
}

impl CoreSearchAccount {
    pub(crate) fn new(secrets: Arc<dyn SecretStore>, data_dir: &std::path::Path) -> Self {
        Self {
            secrets,
            usage_path: data_dir.join(USAGE_FILE),
            lock: Mutex::new(()),
        }
    }

    fn account() -> Result<String, WebError> {
        provider_account(SEARCH_PROVIDER).map_err(|e| WebError::Failed(e.to_string()))
    }

    /// This month's count (an old month or a missing/unreadable file counts as 0 used).
    fn usage(&self) -> Usage {
        let month = this_month();
        std::fs::read(&self.usage_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Usage>(&b).ok())
            .filter(|u| u.month == month)
            .unwrap_or(Usage { month, used: 0 })
    }

    fn save(&self, usage: &Usage) -> Result<(), WebError> {
        let tmp = self.usage_path.with_extension("json.tmp");
        let bytes = serde_json::to_vec(usage).map_err(|e| WebError::Failed(e.to_string()))?;
        std::fs::write(&tmp, bytes)
            .and_then(|()| std::fs::rename(&tmp, &self.usage_path))
            .map_err(|e| WebError::Failed(format!("could not count the search: {e}")))
    }

    fn key_saved(&self) -> bool {
        Self::account()
            .ok()
            .and_then(|a| self.secrets.exists(&a).ok())
            .unwrap_or(false)
    }
}

impl SearchAccount for CoreSearchAccount {
    fn key(&self) -> Result<Option<Zeroizing<String>>, WebError> {
        match self.secrets.get(&Self::account()?) {
            Ok(Some(v)) => Ok(Some(Zeroizing::new(v.expose().to_owned()))),
            Ok(None) => Ok(None),
            Err(e) => Err(WebError::Failed(format!("Keychain: {e}"))),
        }
    }

    fn reserve(&self) -> Result<SearchUsage, WebError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| WebError::Failed("search count is locked".into()))?;
        let mut usage = self.usage();
        if usage.used >= MONTHLY_SEARCH_LIMIT {
            return Err(WebError::SearchBudget(MONTHLY_SEARCH_LIMIT));
        }
        // Counted before the request: a failed search is counted too (never under-counted).
        usage.used += 1;
        self.save(&usage)?;
        Ok(SearchUsage {
            used: usage.used,
            limit: MONTHLY_SEARCH_LIMIT,
        })
    }
}

fn coded(e: &WebError) -> CoreError {
    CoreError::coded(e.code(), e.to_string())
}

impl AppCore {
    pub fn web_search_status(&self) -> WebSearchStatusView {
        let usage = self.search.usage();
        WebSearchStatusView {
            key_saved: self.search.key_saved(),
            used: usage.used,
            limit: MONTHLY_SEARCH_LIMIT,
            month: usage.month,
        }
    }

    /// Store the Brave key in the Keychain. It is never returned, logged or audited.
    pub fn web_search_set_key(&self, raw_key: &str) -> Result<WebSearchStatusView, CoreError> {
        let value = validate_api_key(raw_key)?;
        self.secrets
            .set(&provider_account(SEARCH_PROVIDER)?, &value)?;
        self.audit_settings_change("web.search", "brave", "search key stored in Keychain");
        Ok(self.web_search_status())
    }

    pub fn web_search_remove_key(&self) -> Result<WebSearchStatusView, CoreError> {
        self.secrets.delete(&provider_account(SEARCH_PROVIDER)?)?;
        self.audit_settings_change("web.search", "brave", "search key removed from Keychain");
        Ok(self.web_search_status())
    }

    /// One search from the Research page (the owner typed it and pressed the button).
    pub async fn web_search(&self, query: &str) -> Result<WebSearchView, CoreError> {
        let query = hamza_web::check_query(query).map_err(|e| coded(&e))?;
        let key = self
            .search
            .key()
            .map_err(|e| coded(&e))?
            .ok_or_else(|| coded(&WebError::SearchNoKey))?;
        let usage = self.search.reserve().map_err(|e| coded(&e))?;
        let result = BraveSearch::new().search(&key, &query, RESULTS_SHOWN).await;
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: "web.search".into(),
            targets: vec![hamza_web::BRAVE_HOST.into()],
            risk: RiskLevel::ReadOnly.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: match &result {
                Ok(r) => format!("searched: {} results", r.hits.len()),
                Err(e) => format!("not searched: {}", e.code()),
            },
            detail: None,
        })?;
        let r = result.map_err(|e| coded(&e))?;
        Ok(WebSearchView {
            query: r.query,
            hits: r
                .hits
                .into_iter()
                .map(|h| WebSearchHitView {
                    title: h.title,
                    url: h.url,
                    snippet: h.snippet,
                    age: h.age,
                })
                .collect(),
            used: usage.used,
            limit: usage.limit,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::MemorySecretStore;

    #[test]
    fn the_monthly_count_stops_at_the_limit_and_resets_each_month() {
        let dir = tempfile::tempdir().unwrap();
        let acc = CoreSearchAccount::new(Arc::new(MemorySecretStore::new()), dir.path());
        assert_eq!(acc.key().unwrap(), None);
        assert_eq!(acc.reserve().unwrap().used, 1);
        assert_eq!(acc.reserve().unwrap().used, 2);
        acc.save(&Usage {
            month: this_month(),
            used: MONTHLY_SEARCH_LIMIT,
        })
        .unwrap();
        assert_eq!(
            acc.reserve().unwrap_err(),
            WebError::SearchBudget(MONTHLY_SEARCH_LIMIT)
        );
        // Last month's count does not carry over.
        acc.save(&Usage {
            month: "2000-01".into(),
            used: MONTHLY_SEARCH_LIMIT,
        })
        .unwrap();
        assert_eq!(acc.reserve().unwrap().used, 1);
    }

    #[tokio::test]
    async fn keys_are_kept_in_the_keychain_and_searching_needs_one() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &data.path().join("d"),
            home.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        assert!(!core.web_search_status().key_saved);
        assert_eq!(
            core.web_search("Toshkent").await.unwrap_err().code(),
            "web_search_no_key"
        );
        // Nothing was counted for a search that never ran.
        assert_eq!(core.web_search_status().used, 0);
        assert!(core.web_search_set_key("  short ").is_err());
        let s = core.web_search_set_key("BSA-test-key-0123456789").unwrap();
        assert!(s.key_saved);
        assert_eq!(s.limit, MONTHLY_SEARCH_LIMIT);
        assert_eq!(
            core.search.key().unwrap().as_deref().map(String::as_str),
            Some("BSA-test-key-0123456789")
        );
        assert_eq!(
            core.web_search("  ").await.unwrap_err().code(),
            "web_search_query"
        );
        assert!(!core.web_search_remove_key().unwrap().key_saved);
    }
}
