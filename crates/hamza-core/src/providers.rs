//! Provider service: registry (built-in + user entries), local-runtime health, Keychain key
//! presence, budgets, and the router's `Availability`. Keys are read from the Keychain only
//! when a provider is built for a request; they never leave the core.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use hamza_db::rusqlite::{self, Connection, params};
use hamza_providers::{
    ApiKey, Availability, Locality, Provider, ProviderEntry, ProviderError, ProviderErrorKind,
    ProviderRegistry, RegistryError, build_provider_with_client, shared_http_client,
};

use crate::keychain::{SecretStore, provider_account};

/// How long a local-runtime health check may take before it counts as unreachable.
const LOCAL_CHECK_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Default)]
pub struct ProviderSettings {
    pub enabled: bool,
    pub monthly_budget_usd_micros: Option<u64>,
}

#[derive(Debug, Clone, Default)]
struct LocalHealth {
    /// provider id -> installed model ids (present only when reachable at the last check).
    reachable: BTreeMap<String, BTreeSet<String>>,
    checked: BTreeSet<String>,
}

pub struct ProviderService {
    registry: RwLock<ProviderRegistry>,
    local: RwLock<LocalHealth>,
    client: Option<reqwest::Client>,
    /// Test-only provider instances (scripted mocks) used instead of real adapters.
    #[cfg(test)]
    overrides: RwLock<BTreeMap<String, Arc<dyn Provider>>>,
}

impl ProviderService {
    pub fn new(custom: Vec<ProviderEntry>) -> Result<Self, RegistryError> {
        let mut registry = ProviderRegistry::builtin()?;
        if !custom.is_empty() {
            registry.add_custom(custom)?;
        }
        Ok(Self {
            registry: RwLock::new(registry),
            local: RwLock::new(LocalHealth::default()),
            client: shared_http_client().ok(),
            #[cfg(test)]
            overrides: RwLock::new(BTreeMap::new()),
        })
    }

    /// Test hook: serve `id` with `provider` and (local) pretend `models` are installed.
    #[cfg(test)]
    pub fn install_test_provider(&self, id: &str, provider: Arc<dyn Provider>, models: &[&str]) {
        if let Ok(mut o) = self.overrides.write() {
            o.insert(id.to_owned(), provider);
        }
        if !models.is_empty()
            && let Ok(mut h) = self.local.write()
        {
            h.checked.insert(id.to_owned());
            h.reachable.insert(
                id.to_owned(),
                models.iter().map(|m| (*m).to_owned()).collect(),
            );
        }
    }

    pub fn with_registry<T>(&self, f: impl FnOnce(&ProviderRegistry) -> T) -> Option<T> {
        self.registry.read().ok().map(|r| f(&r))
    }

    pub fn entry(&self, id: &str) -> Option<ProviderEntry> {
        self.with_registry(|r| r.provider(id).cloned()).flatten()
    }

    pub fn is_local_reachable(&self, id: &str) -> Option<bool> {
        let h = self.local.read().ok()?;
        h.checked.contains(id).then(|| h.reachable.contains_key(id))
    }

    pub fn installed_local_models(&self, id: &str) -> BTreeSet<String> {
        self.local
            .read()
            .ok()
            .and_then(|h| h.reachable.get(id).cloned())
            .unwrap_or_default()
    }

    /// At least one local runtime is reachable with at least one model.
    pub fn local_ready(&self) -> bool {
        self.local
            .read()
            .map(|h| h.reachable.values().any(|m| !m.is_empty()))
            .unwrap_or(false)
    }

    /// Check every local runtime (e.g. Ollama `/api/tags`) and merge discovered models.
    pub async fn refresh_local(&self) {
        #[cfg(test)]
        if self.overrides.read().is_ok_and(|o| !o.is_empty()) {
            return;
        }
        let locals: Vec<ProviderEntry> = self
            .with_registry(|r| {
                r.providers()
                    .iter()
                    .filter(|p| p.locality == Locality::Local)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for entry in locals {
            let models = match self.build(&entry, None) {
                Ok(p) => tokio::time::timeout(LOCAL_CHECK_TIMEOUT, p.list_models())
                    .await
                    .ok()
                    .and_then(Result::ok),
                Err(_) => None,
            };
            if let Some(ids) = &models
                && let Ok(mut reg) = self.registry.write()
            {
                let _ = reg.merge_refreshed_models(&entry.id, ids);
            }
            if let Ok(mut h) = self.local.write() {
                h.checked.insert(entry.id.clone());
                match models {
                    Some(ids) => {
                        h.reachable
                            .insert(entry.id.clone(), ids.into_iter().collect());
                    }
                    None => {
                        h.reachable.remove(&entry.id);
                    }
                }
            }
        }
    }

    fn build(
        &self,
        entry: &ProviderEntry,
        key: Option<ApiKey>,
    ) -> Result<Arc<dyn Provider>, ProviderError> {
        let client = self.client.clone().ok_or_else(|| {
            ProviderError::new(
                ProviderErrorKind::Network,
                &entry.id,
                "HTTP client unavailable",
            )
        })?;
        build_provider_with_client(entry, key, client)
    }

    /// Build a provider for a request, reading its key from the Keychain when it needs one.
    pub fn provider(
        &self,
        id: &str,
        secrets: &dyn SecretStore,
    ) -> Result<Arc<dyn Provider>, ProviderError> {
        #[cfg(test)]
        if let Some(p) = self.overrides.read().ok().and_then(|o| o.get(id).cloned()) {
            return Ok(p);
        }
        let entry = self.entry(id).ok_or_else(|| {
            ProviderError::new(ProviderErrorKind::ModelNotFound, id, "unknown provider")
        })?;
        let key = if entry.requires_key {
            let account = provider_account(id)
                .map_err(|_| ProviderError::new(ProviderErrorKind::Auth, id, "invalid id"))?;
            match secrets.get(&account) {
                Ok(Some(v)) => Some(ApiKey::new(v.expose())),
                Ok(None) => None,
                Err(e) => {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Auth,
                        id,
                        format!("Keychain: {e}"),
                    ));
                }
            }
        } else {
            None
        };
        self.build(&entry, key)
    }

    /// Whether a key is stored (attribute query, never reads the secret).
    pub fn key_present(&self, id: &str, secrets: &dyn SecretStore) -> bool {
        provider_account(id)
            .ok()
            .and_then(|a| secrets.exists(&a).ok())
            .unwrap_or(false)
    }

    /// Providers the router may use now: enabled, not over budget, and (cloud) a key present or
    /// (local) reachable with installed models.
    pub fn availability(
        &self,
        secrets: &dyn SecretStore,
        settings: &BTreeMap<String, ProviderSettings>,
        over_budget: &BTreeSet<String>,
    ) -> Availability {
        let entries: Vec<ProviderEntry> = self
            .with_registry(|r| r.providers().to_vec())
            .unwrap_or_default();
        let mut a = Availability::default();
        for e in entries {
            let enabled = settings.get(&e.id).is_none_or(|s| s.enabled);
            if !enabled || over_budget.contains(&e.id) {
                continue;
            }
            match e.locality {
                Locality::Local => {
                    for m in self.installed_local_models(&e.id) {
                        a = a.with_local_model(&e.id, &m);
                    }
                }
                Locality::Cloud => {
                    if !e.requires_key || self.key_present(&e.id, secrets) {
                        a = a.with_provider(&e.id);
                    }
                }
            }
        }
        a
    }

    /// Any enabled cloud provider with a key (capability `chat.cloud`).
    pub fn any_cloud_key(
        &self,
        secrets: &dyn SecretStore,
        settings: &BTreeMap<String, ProviderSettings>,
    ) -> bool {
        self.with_registry(|r| {
            r.providers().iter().any(|e| {
                e.locality == Locality::Cloud
                    && e.requires_key
                    && settings.get(&e.id).is_none_or(|s| s.enabled)
                    && self.key_present(&e.id, secrets)
            })
        })
        .unwrap_or(false)
    }
}

// ---- provider_settings table ----------------------------------------------------------------

pub fn load_settings(conn: &Connection) -> rusqlite::Result<BTreeMap<String, ProviderSettings>> {
    let mut stmt = conn.prepare(
        "SELECT provider_id, enabled, monthly_budget_usd_micros
         FROM provider_settings",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            ProviderSettings {
                enabled: r.get::<_, i64>(1)? == 1,
                monthly_budget_usd_micros: r
                    .get::<_, Option<i64>>(2)?
                    .and_then(|v| u64::try_from(v).ok()),
            },
        ))
    })?;
    rows.collect()
}

/// User-added provider entries stored as JSON.
pub fn load_custom_entries(conn: &Connection) -> rusqlite::Result<Vec<ProviderEntry>> {
    let mut stmt = conn.prepare(
        "SELECT custom_entry FROM provider_settings WHERE custom_entry IS NOT NULL
         ORDER BY provider_id",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for json in rows {
        if let Ok(e) = serde_json::from_str::<ProviderEntry>(&json?) {
            out.push(e);
        }
    }
    Ok(out)
}

pub fn set_budget(
    conn: &Connection,
    provider: &str,
    budget_usd_micros: Option<u64>,
    now: i64,
) -> rusqlite::Result<()> {
    let budget = budget_usd_micros.and_then(|v| i64::try_from(v).ok());
    conn.execute(
        "INSERT INTO provider_settings (provider_id, monthly_budget_usd_micros, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT (provider_id) DO UPDATE SET
             monthly_budget_usd_micros = excluded.monthly_budget_usd_micros,
             updated_at = excluded.updated_at",
        params![provider, budget, now],
    )?;
    Ok(())
}

pub fn set_enabled(
    conn: &Connection,
    provider: &str,
    enabled: bool,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO provider_settings (provider_id, enabled, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (provider_id) DO UPDATE SET enabled = excluded.enabled,
                                                 updated_at = excluded.updated_at",
        params![provider, i64::from(enabled), now],
    )?;
    Ok(())
}
