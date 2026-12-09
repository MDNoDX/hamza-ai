//! Data-driven provider + model capability registry (PHASE_04_PLAN deliverable 1,
//! AI_PROVIDER_CATALOG §5).
//!
//! The built-in registry is `registry/providers.json`, embedded at compile time. Adding an
//! OpenAI-compatible provider is a registry entry (built-in JSON or a user-added custom entry),
//! never new code. Prices are only filled when verified on an official page (with `source_url`
//! and `as_of`); otherwise `pricing` is `null` = unknown and cost estimates return `None`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::router::{ModelRef, TaskClass};
use crate::types::PrivacyTier;

const BUILTIN_JSON: &str = include_str!("../registry/providers.json");

/// Wire protocol spoken by a provider. One adapter per protocol, not per vendor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Native Anthropic Messages API.
    Anthropic,
    /// Native Ollama API (`/api/chat`, NDJSON).
    Ollama,
    /// OpenAI Chat Completions compatible (`/chat/completions`, SSE).
    OpenaiCompatible,
    /// The owner's local speech server (`~/ai-voice`): speech-to-text and speech only.
    LocalVoice,
}

/// How the API key is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthStyle {
    /// `x-api-key: <key>` header (Anthropic).
    XApiKey,
    /// `Authorization: Bearer <key>`.
    Bearer,
    /// No authentication (local runtimes).
    None,
}

/// Where inference runs. Decides the most private data tier the provider may receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locality {
    /// On this Mac (loopback host only). May receive P0 data.
    Local,
    /// Remote service. May receive P1/P2 data only.
    Cloud,
}

impl Locality {
    /// Whether data of `tier` may be sent to a provider with this locality.
    pub fn allows(self, tier: PrivacyTier) -> bool {
        match self {
            Locality::Local => true,
            Locality::Cloud => tier != PrivacyTier::P0LocalOnly,
        }
    }

    /// The most private tier this locality may receive.
    pub fn max_privacy_tier(self) -> PrivacyTier {
        match self {
            Locality::Local => PrivacyTier::P0LocalOnly,
            Locality::Cloud => PrivacyTier::P1UserApprovedCloud,
        }
    }
}

/// Input/output modality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Text,
    Image,
    Audio,
    Video,
}

/// Which request field carries the output-token cap on OpenAI-compatible endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaxTokensField {
    #[default]
    MaxTokens,
    MaxCompletionTokens,
}

/// Per-provider protocol differences (AI_PROVIDER_CATALOG §1 "quirks table"). Only used by the
/// OpenAI-compatible adapter; usage/cached-token fields are read from every known location
/// (`prompt_tokens_details.cached_tokens`, top-level `cached_tokens`,
/// `prompt_cache_hit_tokens`) regardless of quirks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quirks {
    /// Send `stream_options: {include_usage: true}` (some servers reject unknown params).
    pub stream_usage: bool,
    /// Field name for the output-token cap.
    pub max_tokens_field: MaxTokensField,
    /// Strip a leading `models/` from ids returned by the model-list endpoint (Gemini compat).
    pub strip_models_prefix: bool,
    /// Speech generation through Gemini's native `models/{model}:generateContent` (base URL
    /// without the `/openai` suffix, `x-goog-api-key` auth).
    pub gemini_native_speech: bool,
}

impl Default for Quirks {
    fn default() -> Self {
        Self {
            stream_usage: true,
            max_tokens_field: MaxTokensField::MaxTokens,
            strip_models_prefix: false,
            gemini_native_speech: false,
        }
    }
}

/// Higher prices above a prompt-size threshold (e.g. Claude Haiku 5.5 above 100K prompt tokens).
/// A `None` price means "unknown above the threshold" (estimate returns `None` there).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LongPromptPricing {
    /// Applies when total prompt tokens (input + cache read + cache write) exceed this.
    pub above_prompt_tokens: u64,
    pub input: Option<f64>,
    pub output: Option<f64>,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

/// Prices in USD per million tokens. `None` for a component = unknown (never guessed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pricing {
    pub input: Option<f64>,
    pub output: Option<f64>,
    /// Prompt-cache read price.
    pub cache_read: Option<f64>,
    /// Prompt-cache write price (the default/shortest TTL; longer TTLs can cost more).
    pub cache_write: Option<f64>,
    #[serde(default)]
    pub long_prompt: Option<LongPromptPricing>,
    /// True when the real price depends on things this table does not model (TTL-dependent
    /// cache writes, peak/off-peak, regions, batch). Estimates are then labelled "estimate".
    #[serde(default)]
    pub tiered: bool,
    /// Official page the prices were read from, or `"local"` for on-device models.
    pub source_url: String,
    /// Date the prices were verified (YYYY-MM-DD).
    pub as_of: String,
    #[serde(default)]
    pub notes: Option<String>,
}

impl Pricing {
    /// Zero-cost pricing for on-device inference.
    pub fn local() -> Self {
        Self {
            input: Some(0.0),
            output: Some(0.0),
            cache_read: Some(0.0),
            cache_write: Some(0.0),
            long_prompt: None,
            tiered: false,
            source_url: "local".into(),
            as_of: String::new(),
            notes: Some("on-device inference: no API cost".into()),
        }
    }

    /// Blended USD per million tokens (3:1 input:output), used only for router cost scoring.
    pub fn blended(&self) -> Option<f64> {
        Some(self.input? * 0.75 + self.output? * 0.25)
    }
}

/// Published rate limits, when the provider documents fixed ones. Usually account-dependent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimits {
    pub requests_per_minute: Option<u32>,
    pub tokens_per_minute: Option<u32>,
    pub max_concurrency: Option<u32>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Where a model entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    /// Bundled snapshot (`registry/providers.json`).
    #[default]
    Builtin,
    /// Discovered from the provider's official model-list endpoint; capabilities unknown.
    Discovered,
    /// Supplied by the user in a custom provider entry.
    User,
}

/// One model and its capabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// Exact wire id.
    pub id: String,
    pub display_name: String,
    pub input_modalities: Vec<Modality>,
    pub output_modalities: Vec<Modality>,
    pub tool_calling: bool,
    pub structured_output: bool,
    pub streaming: bool,
    pub reasoning: bool,
    pub context_window: Option<u32>,
    pub max_output_tokens: Option<u32>,
    /// `None` = unknown pricing.
    pub pricing: Option<Pricing>,
    pub rate_limits: Option<RateLimits>,
    /// 1 (weakest) ..= 5 (strongest). Router input; vendor positioning, not our benchmark.
    pub quality_tier: u8,
    /// 1 (slowest) ..= 5 (fastest).
    pub speed_tier: u8,
    /// Task classes this model is a good fit for (router bonus, not a hard filter).
    #[serde(default)]
    pub task_classes: Vec<TaskClass>,
    #[serde(default)]
    pub source: ModelSource,
    #[serde(default)]
    pub notes: Option<String>,
}

impl ModelEntry {
    /// Conservative entry for a model discovered by metadata refresh: text only, no tools, no
    /// structured output, unknown limits. Pricing is unknown for cloud providers and zero
    /// (source "local") for local runtimes.
    pub fn discovered(id: &str, locality: Locality) -> Self {
        Self {
            id: id.to_string(),
            display_name: id.to_string(),
            input_modalities: vec![Modality::Text],
            output_modalities: vec![Modality::Text],
            tool_calling: false,
            structured_output: false,
            streaming: true,
            reasoning: false,
            context_window: None,
            max_output_tokens: None,
            pricing: match locality {
                Locality::Local => Some(Pricing::local()),
                Locality::Cloud => None,
            },
            rate_limits: None,
            quality_tier: 2,
            speed_tier: 2,
            task_classes: Vec::new(),
            source: ModelSource::Discovered,
            notes: Some("discovered via model-list endpoint; capabilities unknown".into()),
        }
    }

    pub fn accepts(&self, m: Modality) -> bool {
        self.input_modalities.contains(&m)
    }
}

/// How a provider's free use works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreeTierKind {
    /// Free requests within rate limits / daily caps, no time limit.
    RateLimited,
    /// A free credit amount that renews every month.
    MonthlyCredits,
    /// One-time trial credit or a trial key.
    Trial,
}

/// A free tier that needs no subscription or monthly fee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTier {
    pub kind: FreeTierKind,
    /// Whether a payment card is required to sign up (`None` = not stated on the page read).
    #[serde(default)]
    pub card_required: Option<bool>,
    /// Whether the vendor may use free-tier prompts to train or improve its models
    /// (`None` = not stated on the page that was read).
    #[serde(default)]
    pub may_train_on_data: Option<bool>,
    /// Short English summary of the limits (vendor data, shown as-is).
    pub limits: String,
    pub source_url: String,
    /// Date the source page was read (YYYY-MM-DD).
    pub as_of: String,
}

/// One provider (an endpoint speaking one protocol).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderEntry {
    /// `^[a-z0-9][a-z0-9_-]{1,31}$`, unique.
    pub id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    /// Base URL without trailing slash. Endpoint paths are appended by the adapter.
    pub base_url: String,
    pub auth: AuthStyle,
    /// Path (appended to `base_url`) of the official model-list endpoint, or `None`.
    pub models_endpoint: Option<String>,
    pub docs_url: Option<String>,
    /// Official page where the owner creates an API key (https). Built-in entries only;
    /// cleared for custom entries.
    #[serde(default)]
    pub key_url: Option<String>,
    /// Free use without a subscription, as read on the vendor's official page.
    /// `None` means no free tier is known. Cleared for custom entries.
    #[serde(default)]
    pub free_tier: Option<FreeTier>,
    pub locality: Locality,
    pub requires_key: bool,
    /// Whether `base_url` was verified on an official page (AI_PROVIDER_CATALOG [V]).
    #[serde(default)]
    pub base_url_verified: bool,
    #[serde(default)]
    pub quirks: Quirks,
    #[serde(default)]
    pub notes: Option<String>,
    /// True for user-added entries.
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub models: Vec<ModelEntry>,
}

impl ProviderEntry {
    pub fn model(&self, id: &str) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }

    /// The most private data tier this provider may receive.
    pub fn max_privacy_tier(&self) -> PrivacyTier {
        self.locality.max_privacy_tier()
    }
}

#[derive(Debug, Clone, Deserialize)]
struct RegistryFile {
    #[allow(dead_code)]
    schema_version: u32,
    providers: Vec<ProviderEntry>,
}

/// Registry validation / lookup errors.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum RegistryError {
    #[error("registry JSON is invalid: {0}")]
    Parse(String),
    #[error("invalid provider id {0:?}: must match ^[a-z0-9][a-z0-9_-]{{1,31}}$")]
    InvalidId(String),
    #[error("duplicate provider id {0:?}")]
    DuplicateProvider(String),
    #[error("provider {provider:?}: duplicate model id {model:?}")]
    DuplicateModel { provider: String, model: String },
    #[error("provider {0:?}: custom providers must be of kind openai_compatible")]
    CustomKindNotAllowed(String),
    #[error("provider {provider:?}: invalid base_url: {reason}")]
    InvalidBaseUrl { provider: String, reason: String },
    #[error("provider {provider:?}: {reason}")]
    InvalidEntry { provider: String, reason: String },
    #[error("unknown provider {0:?}")]
    UnknownProvider(String),
}

/// The provider registry: built-in entries plus validated custom entries.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderRegistry {
    providers: Vec<ProviderEntry>,
}

impl ProviderRegistry {
    /// The embedded built-in registry.
    pub fn builtin() -> Result<Self, RegistryError> {
        Self::from_json(BUILTIN_JSON)
    }

    /// Parse and validate a registry document (`{"schema_version": 1, "providers": [...]}`).
    pub fn from_json(json: &str) -> Result<Self, RegistryError> {
        let file: RegistryFile =
            serde_json::from_str(json).map_err(|e| RegistryError::Parse(e.to_string()))?;
        let mut seen = BTreeSet::new();
        for p in &file.providers {
            validate_entry(p)?;
            if !seen.insert(p.id.clone()) {
                return Err(RegistryError::DuplicateProvider(p.id.clone()));
            }
        }
        Ok(Self {
            providers: file.providers,
        })
    }

    /// Built-in registry plus user-added providers. Custom entries must be
    /// `openai_compatible`, have a unique valid id and an https base URL (http only for
    /// localhost / 127.0.0.1 / ::1). Their models are marked `source: user`.
    pub fn with_custom(entries: Vec<ProviderEntry>) -> Result<Self, RegistryError> {
        let mut reg = Self::builtin()?;
        reg.add_custom(entries)?;
        Ok(reg)
    }

    /// Add custom entries to this registry (same validation as [`Self::with_custom`]).
    pub fn add_custom(&mut self, entries: Vec<ProviderEntry>) -> Result<(), RegistryError> {
        let mut ids: BTreeSet<String> = self.providers.iter().map(|p| p.id.clone()).collect();
        let mut accepted = Vec::with_capacity(entries.len());
        for mut e in entries {
            if e.kind != ProviderKind::OpenaiCompatible {
                return Err(RegistryError::CustomKindNotAllowed(e.id));
            }
            e.custom = true;
            e.base_url_verified = false;
            e.key_url = None;
            e.free_tier = None;
            for m in &mut e.models {
                m.source = ModelSource::User;
            }
            validate_entry(&e)?;
            if !ids.insert(e.id.clone()) {
                return Err(RegistryError::DuplicateProvider(e.id));
            }
            accepted.push(e);
        }
        self.providers.extend(accepted);
        Ok(())
    }

    pub fn providers(&self) -> &[ProviderEntry] {
        &self.providers
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderEntry> {
        self.providers.iter().find(|p| p.id == id)
    }

    pub fn model(&self, provider: &str, model: &str) -> Option<&ModelEntry> {
        self.provider(provider)?.model(model)
    }

    pub fn model_by_ref(&self, r: &ModelRef) -> Option<&ModelEntry> {
        self.model(&r.provider, &r.model)
    }

    /// Merge model ids from the provider's official list endpoint. Unknown ids are added with
    /// conservative capabilities ([`ModelEntry::discovered`]); existing entries are untouched.
    /// Returns how many models were added.
    pub fn merge_refreshed_models(
        &mut self,
        provider: &str,
        ids: &[String],
    ) -> Result<usize, RegistryError> {
        let p = self
            .providers
            .iter_mut()
            .find(|p| p.id == provider)
            .ok_or_else(|| RegistryError::UnknownProvider(provider.to_string()))?;
        let mut added = 0;
        for id in ids {
            let id = id.trim();
            if id.is_empty() || id.len() > 256 || p.models.iter().any(|m| m.id == id) {
                continue;
            }
            p.models.push(ModelEntry::discovered(id, p.locality));
            added += 1;
        }
        Ok(added)
    }

    /// All (provider, model) pairs, for the router.
    pub fn all_models(&self) -> impl Iterator<Item = (&ProviderEntry, &ModelEntry)> {
        self.providers
            .iter()
            .flat_map(|p| p.models.iter().map(move |m| (p, m)))
    }

    /// Model ids per provider (diagnostics / UI).
    pub fn model_ids(&self) -> BTreeMap<String, Vec<String>> {
        self.providers
            .iter()
            .map(|p| {
                (
                    p.id.clone(),
                    p.models.iter().map(|m| m.id.clone()).collect(),
                )
            })
            .collect()
    }
}

/// `^[a-z0-9][a-z0-9_-]{1,31}$`
pub fn is_valid_provider_id(id: &str) -> bool {
    let b = id.as_bytes();
    if b.len() < 2 || b.len() > 32 {
        return false;
    }
    let first_ok = b[0].is_ascii_lowercase() || b[0].is_ascii_digit();
    first_ok
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

fn is_loopback_host(host: &str) -> bool {
    matches!(
        host,
        "localhost" | "127.0.0.1" | "::1" | "[::1]" | "localhost."
    )
}

fn invalid(p: &ProviderEntry, reason: impl Into<String>) -> RegistryError {
    RegistryError::InvalidEntry {
        provider: p.id.clone(),
        reason: reason.into(),
    }
}

fn validate_entry(p: &ProviderEntry) -> Result<(), RegistryError> {
    if !is_valid_provider_id(&p.id) {
        return Err(RegistryError::InvalidId(p.id.clone()));
    }
    if p.display_name.trim().is_empty() {
        return Err(invalid(p, "display_name is empty"));
    }
    let bad_url = |reason: &str| RegistryError::InvalidBaseUrl {
        provider: p.id.clone(),
        reason: reason.to_string(),
    };
    let url = reqwest::Url::parse(&p.base_url).map_err(|_| bad_url("not a valid URL"))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad_url("credentials in the URL are not allowed"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(bad_url("query strings and fragments are not allowed"));
    }
    let host = url.host_str().ok_or_else(|| bad_url("missing host"))?;
    let loopback = is_loopback_host(host);
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        "http" => {
            return Err(bad_url(
                "http is only allowed for localhost / 127.0.0.1 / ::1",
            ));
        }
        _ => return Err(bad_url("scheme must be https")),
    }
    // A provider may only claim to be local (and so receive P0 data) when it really is.
    if p.locality == Locality::Local && !loopback {
        return Err(bad_url(
            "locality \"local\" requires a loopback host (localhost / 127.0.0.1 / ::1)",
        ));
    }
    if p.base_url.ends_with('/') {
        return Err(bad_url("must not end with '/'"));
    }
    if let Some(ep) = &p.models_endpoint
        && (!ep.starts_with('/') || ep.contains("://"))
    {
        return Err(invalid(
            p,
            "models_endpoint must be a path starting with '/'",
        ));
    }
    if let Some(k) = &p.key_url
        && !is_plain_https_url(k)
    {
        return Err(invalid(p, "key_url must be a plain https URL"));
    }
    if let Some(f) = &p.free_tier {
        if !is_plain_https_url(&f.source_url) {
            return Err(invalid(p, "free_tier.source_url must be a plain https URL"));
        }
        if f.limits.trim().is_empty() || f.as_of.len() != 10 {
            return Err(invalid(p, "free_tier needs limits and as_of (YYYY-MM-DD)"));
        }
    }
    if p.requires_key && p.auth == AuthStyle::None {
        return Err(invalid(p, "requires_key is true but auth is none"));
    }
    let mut ids = BTreeSet::new();
    for m in &p.models {
        if m.id.trim().is_empty() {
            return Err(invalid(p, "empty model id"));
        }
        if !ids.insert(m.id.as_str()) {
            return Err(RegistryError::DuplicateModel {
                provider: p.id.clone(),
                model: m.id.clone(),
            });
        }
        if !(1..=5).contains(&m.quality_tier) || !(1..=5).contains(&m.speed_tier) {
            return Err(invalid(p, format!("model {:?}: tiers must be 1..=5", m.id)));
        }
        if m.input_modalities.is_empty() || m.output_modalities.is_empty() {
            return Err(invalid(p, format!("model {:?}: missing modalities", m.id)));
        }
        if let Some(pr) = &m.pricing {
            validate_pricing(p, &m.id, pr)?;
        }
    }
    Ok(())
}

/// An `https` URL with a host and no embedded credentials.
fn is_plain_https_url(s: &str) -> bool {
    reqwest::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| !h.is_empty())
            && u.username().is_empty()
            && u.password().is_none()
    })
}

fn validate_pricing(p: &ProviderEntry, model: &str, pr: &Pricing) -> Result<(), RegistryError> {
    let mut prices = vec![pr.input, pr.output, pr.cache_read, pr.cache_write];
    if let Some(lp) = &pr.long_prompt {
        prices.extend([lp.input, lp.output, lp.cache_read, lp.cache_write]);
    }
    if prices.iter().flatten().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(invalid(
            p,
            format!("model {model:?}: prices must be finite and >= 0"),
        ));
    }
    if pr.source_url.trim().is_empty() {
        return Err(invalid(
            p,
            format!("model {model:?}: pricing needs a source_url"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(id: &str, base: &str) -> ProviderEntry {
        ProviderEntry {
            id: id.into(),
            display_name: "My endpoint".into(),
            kind: ProviderKind::OpenaiCompatible,
            base_url: base.into(),
            auth: AuthStyle::Bearer,
            models_endpoint: Some("/models".into()),
            docs_url: None,
            key_url: None,
            free_tier: None,
            locality: Locality::Cloud,
            requires_key: true,
            base_url_verified: true,
            quirks: Quirks::default(),
            notes: None,
            custom: false,
            models: vec![],
        }
    }

    #[test]
    fn custom_entries_lose_key_url_and_free_tier_claims() {
        let mut e = custom("claims", "https://llm.example.com/v1");
        e.key_url = Some("https://llm.example.com/keys".into());
        e.free_tier = Some(FreeTier {
            kind: FreeTierKind::RateLimited,
            card_required: None,
            may_train_on_data: None,
            limits: "x".into(),
            source_url: "https://llm.example.com/pricing".into(),
            as_of: "2026-12-08".into(),
        });
        let reg = ProviderRegistry::with_custom(vec![e]).unwrap();
        let p = reg.provider("claims").unwrap();
        assert!(p.key_url.is_none() && p.free_tier.is_none());
    }

    #[test]
    fn key_url_and_free_tier_are_validated() {
        let mut e = custom("k1", "https://a.example.com");
        e.key_url = Some("http://a.example.com/keys".into());
        assert!(validate_entry(&e).is_err());
        e.key_url = Some("https://u:p@a.example.com/keys".into());
        assert!(validate_entry(&e).is_err());
        e.key_url = Some("https://a.example.com/keys".into());
        assert!(validate_entry(&e).is_ok());
        e.free_tier = Some(FreeTier {
            kind: FreeTierKind::Trial,
            card_required: None,
            may_train_on_data: Some(true),
            limits: " ".into(),
            source_url: "https://a.example.com/pricing".into(),
            as_of: "2026-12-08".into(),
        });
        assert!(validate_entry(&e).is_err());
    }

    #[test]
    fn builtin_free_tiers_have_key_pages() {
        let reg = ProviderRegistry::builtin().unwrap();
        for p in reg.providers() {
            if p.free_tier.is_some() {
                assert!(
                    p.key_url.is_some(),
                    "{} has a free tier but no key_url",
                    p.id
                );
                assert!(p.requires_key, "{}", p.id);
            }
        }
    }

    #[test]
    fn builtin_registry_parses_and_validates() {
        let reg = ProviderRegistry::builtin().unwrap();
        for id in [
            "anthropic",
            "ollama",
            "openai",
            "openrouter",
            "groq",
            "deepseek",
        ] {
            assert!(reg.provider(id).is_some(), "missing builtin {id}");
        }
        let ollama = reg.provider("ollama").unwrap();
        assert_eq!(ollama.locality, Locality::Local);
        assert_eq!(ollama.max_privacy_tier(), PrivacyTier::P0LocalOnly);
        assert!(reg.model("ollama", "qwen3:8b").unwrap().tool_calling);
        let anthropic = reg.provider("anthropic").unwrap();
        assert_eq!(anthropic.auth, AuthStyle::XApiKey);
        assert_eq!(
            anthropic.max_privacy_tier(),
            PrivacyTier::P1UserApprovedCloud
        );
    }

    #[test]
    fn every_builtin_price_has_source_and_date() {
        let reg = ProviderRegistry::builtin().unwrap();
        for (p, m) in reg.all_models() {
            if let Some(pr) = &m.pricing {
                assert!(!pr.source_url.is_empty(), "{}/{}", p.id, m.id);
                if p.locality == Locality::Cloud {
                    assert!(pr.source_url.starts_with("https://"), "{}/{}", p.id, m.id);
                    assert_eq!(pr.as_of.len(), 10, "{}/{} as_of", p.id, m.id);
                }
            }
        }
    }

    #[test]
    fn provider_id_rules() {
        assert!(is_valid_provider_id("my-llm_2"));
        assert!(is_valid_provider_id("a1"));
        assert!(!is_valid_provider_id("a"));
        assert!(!is_valid_provider_id("-abc"));
        assert!(!is_valid_provider_id("_abc"));
        assert!(!is_valid_provider_id("Abc"));
        assert!(!is_valid_provider_id("a b"));
        assert!(!is_valid_provider_id(&"a".repeat(33)));
        assert!(is_valid_provider_id(&"a".repeat(32)));
    }

    #[test]
    fn custom_entry_validation() {
        let ok = ProviderRegistry::with_custom(vec![custom("myllm", "https://llm.example.com/v1")])
            .unwrap();
        let p = ok.provider("myllm").unwrap();
        assert!(p.custom);
        assert!(
            !p.base_url_verified,
            "custom URLs are never marked verified"
        );

        // duplicate of a builtin
        assert_eq!(
            ProviderRegistry::with_custom(vec![custom("anthropic", "https://x.example.com")]),
            Err(RegistryError::DuplicateProvider("anthropic".into()))
        );
        // duplicate among customs
        assert!(matches!(
            ProviderRegistry::with_custom(vec![
                custom("dup1", "https://a.example.com"),
                custom("dup1", "https://b.example.com")
            ]),
            Err(RegistryError::DuplicateProvider(_))
        ));
        // bad id
        assert!(matches!(
            ProviderRegistry::with_custom(vec![custom("Bad Id", "https://a.example.com")]),
            Err(RegistryError::InvalidId(_))
        ));
        // kind must be openai_compatible
        let mut e = custom("fakeanthropic", "https://a.example.com");
        e.kind = ProviderKind::Anthropic;
        assert!(matches!(
            ProviderRegistry::with_custom(vec![e]),
            Err(RegistryError::CustomKindNotAllowed(_))
        ));
        // plain http only on loopback
        assert!(matches!(
            ProviderRegistry::with_custom(vec![custom("plain", "http://llm.example.com/v1")]),
            Err(RegistryError::InvalidBaseUrl { .. })
        ));
        for base in [
            "http://localhost:1234/v1",
            "http://127.0.0.1:8080/v1",
            "http://[::1]:8080/v1",
        ] {
            ProviderRegistry::with_custom(vec![custom("lan", base)]).unwrap();
        }
        // userinfo / query not allowed
        assert!(
            ProviderRegistry::with_custom(vec![custom("ui", "https://u:p@a.example.com")]).is_err()
        );
        assert!(
            ProviderRegistry::with_custom(vec![custom("qs", "https://a.example.com/v1?key=x")])
                .is_err()
        );
    }

    #[test]
    fn local_locality_requires_loopback_host() {
        let mut e = custom("fakelocal", "https://llm.example.com/v1");
        e.locality = Locality::Local;
        e.requires_key = false;
        e.auth = AuthStyle::None;
        assert!(matches!(
            ProviderRegistry::with_custom(vec![e.clone()]),
            Err(RegistryError::InvalidBaseUrl { .. })
        ));
        e.base_url = "http://127.0.0.1:1234/v1".into();
        let reg = ProviderRegistry::with_custom(vec![e]).unwrap();
        assert_eq!(reg.provider("fakelocal").unwrap().locality, Locality::Local);
    }

    #[test]
    fn invalid_prices_rejected() {
        let mut e = custom("priced", "https://a.example.com");
        let mut m = ModelEntry::discovered("m1", Locality::Cloud);
        m.pricing = Some(Pricing {
            input: Some(-1.0),
            output: Some(1.0),
            cache_read: None,
            cache_write: None,
            long_prompt: None,
            tiered: false,
            source_url: "https://example.com/pricing".into(),
            as_of: "2026-12-07".into(),
            notes: None,
        });
        e.models.push(m);
        assert!(ProviderRegistry::with_custom(vec![e]).is_err());
    }

    #[test]
    fn merge_refreshed_models_is_conservative() {
        let mut reg = ProviderRegistry::builtin().unwrap();
        let added = reg
            .merge_refreshed_models(
                "openrouter",
                &[
                    "vendor/new-model".into(),
                    "vendor/new-model".into(),
                    " ".into(),
                ],
            )
            .unwrap();
        assert_eq!(added, 1);
        let m = reg.model("openrouter", "vendor/new-model").unwrap();
        assert_eq!(m.source, ModelSource::Discovered);
        assert!(!m.tool_calling && !m.structured_output && !m.reasoning);
        assert_eq!(m.input_modalities, vec![Modality::Text]);
        assert!(
            m.pricing.is_none(),
            "cloud discovered models have unknown pricing"
        );
        assert!(m.context_window.is_none());

        // existing entries untouched
        let before = reg.model("ollama", "qwen3:8b").cloned();
        reg.merge_refreshed_models("ollama", &["qwen3:8b".into(), "llama3.2:3b".into()])
            .unwrap();
        assert_eq!(reg.model("ollama", "qwen3:8b").cloned(), before);
        let local = reg.model("ollama", "llama3.2:3b").unwrap();
        assert_eq!(local.pricing.as_ref().unwrap().source_url, "local");

        assert!(matches!(
            reg.merge_refreshed_models("nope", &[]),
            Err(RegistryError::UnknownProvider(_))
        ));
    }

    #[test]
    fn locality_tier_rules() {
        assert!(Locality::Local.allows(PrivacyTier::P0LocalOnly));
        assert!(!Locality::Cloud.allows(PrivacyTier::P0LocalOnly));
        assert!(Locality::Cloud.allows(PrivacyTier::P1UserApprovedCloud));
        assert!(Locality::Cloud.allows(PrivacyTier::P2Public));
    }
}
