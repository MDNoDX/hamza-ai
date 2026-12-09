//! Model router (PHASE_04_PLAN deliverable 2, AI_PROVIDER_CATALOG §6).
//!
//! Order of decisions: **privacy filter first** (P0 data ⇒ local providers only;
//! `LocalConfidential` always means P0), then availability (caller-supplied), exclusions and
//! capability filters, then a per-task-class score over quality / cost / speed. The whole
//! fallback chain is computed up front from the same filtered set, so it can never contain a
//! model less private than the request allows. A user override is honoured only when it passes
//! the same filters; otherwise a typed error is returned (never a silent swap).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::registry::{Locality, Modality, ModelEntry, ProviderEntry, ProviderRegistry};
use crate::types::PrivacyTier;

/// What kind of work a request is. Drives capability filters and scoring weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskClass {
    SimpleChat,
    ComplexReasoning,
    Coding,
    Research,
    Vision,
    Audio,
    Translation,
    FastSystem,
    LocalConfidential,
}

impl TaskClass {
    pub const ALL: [TaskClass; 9] = [
        TaskClass::SimpleChat,
        TaskClass::ComplexReasoning,
        TaskClass::Coding,
        TaskClass::Research,
        TaskClass::Vision,
        TaskClass::Audio,
        TaskClass::Translation,
        TaskClass::FastSystem,
        TaskClass::LocalConfidential,
    ];

    /// Stable snake_case name (same as the serde form).
    pub fn as_str(self) -> &'static str {
        match self {
            TaskClass::SimpleChat => "simple_chat",
            TaskClass::ComplexReasoning => "complex_reasoning",
            TaskClass::Coding => "coding",
            TaskClass::Research => "research",
            TaskClass::Vision => "vision",
            TaskClass::Audio => "audio",
            TaskClass::Translation => "translation",
            TaskClass::FastSystem => "fast_system",
            TaskClass::LocalConfidential => "local_confidential",
        }
    }
}

impl fmt::Display for TaskClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A (provider, model) pair.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

impl ModelRef {
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
        }
    }
}

impl fmt::Display for ModelRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.provider, self.model)
    }
}

/// A routing request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteRequest {
    pub class: TaskClass,
    /// The most sensitive data tier contained in the request.
    pub privacy: PrivacyTier,
    pub needs_tools: bool,
    pub needs_vision: bool,
    /// User-pinned model (per task class or per request).
    pub user_override: Option<ModelRef>,
    /// Models that must not be used (e.g. failed earlier in this task).
    pub excluded: Vec<ModelRef>,
    /// Automatic routing uses only models that cost nothing: local models, cloud providers
    /// with a known free tier, and models priced at zero. A user-pinned model is not affected.
    #[serde(default)]
    pub free_only: bool,
}

impl RouteRequest {
    pub fn new(class: TaskClass, privacy: PrivacyTier) -> Self {
        Self {
            class,
            privacy,
            needs_tools: false,
            needs_vision: false,
            user_override: None,
            excluded: Vec::new(),
            free_only: false,
        }
    }

    /// The privacy tier actually enforced: `LocalConfidential` is always P0.
    pub fn effective_privacy(&self) -> PrivacyTier {
        if self.class == TaskClass::LocalConfidential {
            PrivacyTier::P0LocalOnly
        } else {
            self.privacy
        }
    }
}

/// What is usable right now, supplied by the caller (hamza-core): providers with a key present
/// / Ollama running / not over budget, and which models local runtimes have installed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Availability {
    pub usable_providers: BTreeSet<String>,
    /// For local providers: installed model ids. A local model is only eligible when listed.
    pub installed_local_models: BTreeMap<String, BTreeSet<String>>,
}

impl Availability {
    pub fn with_provider(mut self, id: &str) -> Self {
        self.usable_providers.insert(id.to_string());
        self
    }

    pub fn with_local_model(mut self, provider: &str, model: &str) -> Self {
        self.usable_providers.insert(provider.to_string());
        self.installed_local_models
            .entry(provider.to_string())
            .or_default()
            .insert(model.to_string());
        self
    }

    fn is_available(&self, p: &ProviderEntry, m: &ModelEntry) -> bool {
        if !self.usable_providers.contains(&p.id) {
            return false;
        }
        match p.locality {
            Locality::Cloud => true,
            Locality::Local => self
                .installed_local_models
                .get(&p.id)
                .is_some_and(|s| s.contains(&m.id)),
        }
    }
}

/// The routing decision: primary model plus an ordered fallback chain (all eligible).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutePlan {
    pub primary: ModelRef,
    pub fallbacks: Vec<ModelRef>,
    /// Short English explanation for logs / the usage ledger (not user-facing copy).
    pub reason: String,
}

impl RoutePlan {
    /// Primary followed by fallbacks.
    pub fn chain(&self) -> impl Iterator<Item = &ModelRef> {
        std::iter::once(&self.primary).chain(self.fallbacks.iter())
    }
}

/// Why a user override was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "detail")]
pub enum OverrideRejection {
    UnknownModel,
    /// The provider may not receive data of this privacy tier.
    PrivacyTier,
    Unavailable,
    Excluded,
    MissingCapability(String),
}

/// Routing errors.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum RouteError {
    #[error(
        "no eligible model for {class} at {privacy:?}: {considered} considered, \
         {rejected_privacy} blocked by privacy, {rejected_unavailable} unavailable, \
         {rejected_capability} missing capabilities, {rejected_excluded} excluded"
    )]
    NoEligibleModel {
        class: TaskClass,
        privacy: PrivacyTier,
        considered: usize,
        rejected_privacy: usize,
        rejected_unavailable: usize,
        rejected_capability: usize,
        rejected_excluded: usize,
    },
    #[error("model override {model} rejected: {reason:?}")]
    OverrideRejected {
        model: ModelRef,
        reason: OverrideRejection,
    },
}

/// Maximum number of fallbacks in a plan.
pub const MAX_FALLBACKS: usize = 4;

enum Verdict {
    Ok,
    Privacy,
    Unavailable,
    Excluded,
    Capability(String),
}

fn check(req: &RouteRequest, avail: &Availability, p: &ProviderEntry, m: &ModelEntry) -> Verdict {
    // 1. Privacy first.
    if !p.locality.allows(req.effective_privacy()) {
        return Verdict::Privacy;
    }
    // 2. Availability and exclusions.
    if !avail.is_available(p, m) {
        return Verdict::Unavailable;
    }
    if req
        .excluded
        .iter()
        .any(|r| r.provider == p.id && r.model == m.id)
    {
        return Verdict::Excluded;
    }
    // 3. Capabilities.
    if !m.output_modalities.contains(&Modality::Text) {
        return Verdict::Capability("text output".into());
    }
    if !m.streaming {
        return Verdict::Capability("streaming".into());
    }
    if req.needs_tools && !m.tool_calling {
        return Verdict::Capability("tool calling".into());
    }
    if (req.needs_vision || req.class == TaskClass::Vision) && !m.accepts(Modality::Image) {
        return Verdict::Capability("image input".into());
    }
    if req.class == TaskClass::Audio && !m.accepts(Modality::Audio) {
        return Verdict::Capability("audio input".into());
    }
    Verdict::Ok
}

/// Whether using `m` costs nothing: a local model, a zero price, or (no price known) a cloud
/// provider with a free tier.
pub fn is_free(p: &ProviderEntry, m: &ModelEntry) -> bool {
    match m.pricing.as_ref().and_then(|pr| pr.blended()) {
        Some(b) => b <= 0.0,
        None => p.locality == Locality::Local || p.free_tier.is_some(),
    }
}

/// Cost score 1 (expensive / unknown-ish) ..= 5 (free).
fn cost_score(p: &ProviderEntry, m: &ModelEntry) -> f64 {
    match m.pricing.as_ref().and_then(|p| p.blended()) {
        // No price but a free tier: free within limits, so ahead of unknown-price models and
        // still behind a truly free local model.
        None if is_free(p, m) => 4.0,
        None => 2.0, // unknown: prefer models with known prices, but do not exclude
        Some(b) if b <= 0.0 => 5.0,
        Some(b) if b < 0.5 => 4.0,
        Some(b) if b < 3.0 => 3.0,
        Some(b) if b < 10.0 => 2.0,
        Some(_) => 1.0,
    }
}

struct Weights {
    quality: f64,
    /// Quality above this tier earns nothing (keeps the strongest model off cheap tasks).
    quality_cap: u8,
    speed: f64,
    cost: f64,
    local_bonus: f64,
    reasoning_bonus: f64,
}

fn weights(class: TaskClass) -> Weights {
    let w = |quality, quality_cap, speed, cost| Weights {
        quality,
        quality_cap,
        speed,
        cost,
        local_bonus: 0.0,
        reasoning_bonus: 0.0,
    };
    match class {
        // Local-first: an installed local model wins simple chat over a similar cheap cloud one.
        TaskClass::SimpleChat => Weights {
            local_bonus: 3.0,
            ..w(1.0, 3, 2.0, 3.0)
        },
        TaskClass::FastSystem => Weights {
            local_bonus: 1.0,
            ..w(0.5, 2, 3.0, 3.0)
        },
        TaskClass::ComplexReasoning => Weights {
            reasoning_bonus: 2.0,
            ..w(4.0, 5, 0.0, 0.5)
        },
        TaskClass::Coding => w(3.0, 5, 0.5, 1.0),
        TaskClass::Research => w(2.0, 5, 1.0, 1.0),
        TaskClass::Vision | TaskClass::Audio => w(2.0, 5, 1.0, 1.0),
        TaskClass::Translation => w(2.0, 5, 1.0, 1.5),
        TaskClass::LocalConfidential => w(2.0, 5, 1.0, 0.0),
    }
}

fn score(class: TaskClass, p: &ProviderEntry, m: &ModelEntry) -> f64 {
    let w = weights(class);
    let q = f64::from(m.quality_tier.min(w.quality_cap));
    let mut s = w.quality * q + w.speed * f64::from(m.speed_tier) + w.cost * cost_score(p, m);
    if p.locality == Locality::Local {
        s += w.local_bonus;
    }
    if m.reasoning {
        s += w.reasoning_bonus;
    }
    if m.task_classes.contains(&class) {
        s += 2.0;
    }
    s
}

/// Pick a primary model and fallback chain for `req`.
pub fn route(
    registry: &ProviderRegistry,
    req: &RouteRequest,
    avail: &Availability,
) -> Result<RoutePlan, RouteError> {
    let privacy = req.effective_privacy();

    if let Some(ov) = &req.user_override {
        let (p, m) = registry
            .provider(&ov.provider)
            .and_then(|p| p.model(&ov.model).map(|m| (p, m)))
            .ok_or_else(|| RouteError::OverrideRejected {
                model: ov.clone(),
                reason: OverrideRejection::UnknownModel,
            })?;
        let reason = match check(req, avail, p, m) {
            Verdict::Ok => None,
            Verdict::Privacy => Some(OverrideRejection::PrivacyTier),
            Verdict::Unavailable => Some(OverrideRejection::Unavailable),
            Verdict::Excluded => Some(OverrideRejection::Excluded),
            Verdict::Capability(c) => Some(OverrideRejection::MissingCapability(c)),
        };
        if let Some(reason) = reason {
            return Err(RouteError::OverrideRejected {
                model: ov.clone(),
                reason,
            });
        }
        // A pinned model is never silently replaced by another one: no fallbacks.
        return Ok(RoutePlan {
            primary: ov.clone(),
            fallbacks: Vec::new(),
            reason: format!(
                "user override {ov} for {} (privacy {privacy:?}); no fallbacks for pinned models",
                req.class
            ),
        });
    }

    let mut considered = 0;
    let (mut r_priv, mut r_unav, mut r_cap, mut r_excl) = (0, 0, 0, 0);
    let mut eligible: Vec<(f64, ModelRef)> = Vec::new();
    for (p, m) in registry.all_models() {
        considered += 1;
        let verdict = match check(req, avail, p, m) {
            Verdict::Ok if req.free_only && !is_free(p, m) => Verdict::Excluded,
            v => v,
        };
        match verdict {
            Verdict::Ok => eligible.push((score(req.class, p, m), ModelRef::new(&p.id, &m.id))),
            Verdict::Privacy => r_priv += 1,
            Verdict::Unavailable => r_unav += 1,
            Verdict::Excluded => r_excl += 1,
            Verdict::Capability(_) => r_cap += 1,
        }
    }
    eligible.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    let mut chain = eligible.into_iter();
    let Some((best_score, primary)) = chain.next() else {
        return Err(RouteError::NoEligibleModel {
            class: req.class,
            privacy,
            considered,
            rejected_privacy: r_priv,
            rejected_unavailable: r_unav,
            rejected_capability: r_cap,
            rejected_excluded: r_excl,
        });
    };
    let fallbacks: Vec<ModelRef> = chain.take(MAX_FALLBACKS).map(|(_, r)| r).collect();
    Ok(RoutePlan {
        reason: format!(
            "{} at {privacy:?}: best score {best_score:.1} of {} eligible \
             ({r_priv} blocked by privacy, {r_unav} unavailable, {r_cap} missing capabilities)",
            req.class,
            1 + fallbacks.len()
        ),
        primary,
        fallbacks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> ProviderRegistry {
        ProviderRegistry::builtin().unwrap()
    }

    /// Everything with a key + Ollama running with qwen3:8b installed.
    fn all_available(reg: &ProviderRegistry) -> Availability {
        let mut a = Availability::default();
        for p in reg.providers() {
            a = a.with_provider(&p.id);
        }
        a.with_local_model("ollama", "qwen3:8b")
    }

    fn local_of(reg: &ProviderRegistry, r: &ModelRef) -> bool {
        reg.provider(&r.provider).unwrap().locality == Locality::Local
    }

    fn strongest(reg: &ProviderRegistry, r: &ModelRef) -> bool {
        reg.model_by_ref(r).unwrap().quality_tier == 5
    }

    #[test]
    fn task_class_names_round_trip() {
        for c in TaskClass::ALL {
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.as_str()));
            assert_eq!(serde_json::from_str::<TaskClass>(&json).unwrap(), c);
        }
    }

    #[test]
    fn free_only_routes_to_free_models_and_free_ones_come_first() {
        let reg = reg();
        // Cloud only (no local model): every key present.
        let mut avail = Availability::default();
        for p in reg.providers() {
            if p.locality == Locality::Cloud {
                avail = avail.with_provider(&p.id);
            }
        }
        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        req.free_only = true;
        let plan = route(&reg, &req, &avail).unwrap();
        for r in plan.chain() {
            let p = reg.provider(&r.provider).unwrap();
            assert!(is_free(p, p.model(&r.model).unwrap()), "{r} is not free");
        }
        // Without free_only paid models may follow, but a free one leads simple chat.
        req.free_only = false;
        let plan = route(&reg, &req, &avail).unwrap();
        let p = reg.provider(&plan.primary.provider).unwrap();
        assert!(is_free(p, p.model(&plan.primary.model).unwrap()));
        // A pinned paid model is still honoured in free-only mode.
        req.free_only = true;
        let paid = reg
            .all_models()
            .find(|(p, m)| p.locality == Locality::Cloud && !is_free(p, m) && m.streaming)
            .map(|(p, m)| ModelRef::new(&p.id, &m.id))
            .unwrap();
        req.user_override = Some(paid.clone());
        assert_eq!(route(&reg, &req, &avail).unwrap().primary, paid);
    }

    #[test]
    fn every_task_class_routes_with_full_availability() {
        let reg = reg();
        let avail = all_available(&reg);
        for class in TaskClass::ALL {
            let privacy = if class == TaskClass::LocalConfidential {
                PrivacyTier::P0LocalOnly
            } else {
                PrivacyTier::P1UserApprovedCloud
            };
            let plan = route(&reg, &RouteRequest::new(class, privacy), &avail)
                .unwrap_or_else(|e| panic!("{class}: {e}"));
            assert!(plan.fallbacks.len() <= MAX_FALLBACKS);
            assert!(!plan.fallbacks.contains(&plan.primary));
        }
    }

    #[test]
    fn simple_chat_and_fast_system_do_not_default_to_strongest() {
        let reg = reg();
        let avail = all_available(&reg);
        for class in [TaskClass::SimpleChat, TaskClass::FastSystem] {
            let plan = route(
                &reg,
                &RouteRequest::new(class, PrivacyTier::P1UserApprovedCloud),
                &avail,
            )
            .unwrap();
            assert!(
                !strongest(&reg, &plan.primary),
                "{class} picked strongest {}",
                plan.primary
            );
        }
        // Cloud only (no Ollama): still not the strongest.
        let mut cloud = all_available(&reg);
        cloud.usable_providers.remove("ollama");
        let plan = route(
            &reg,
            &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P2Public),
            &cloud,
        )
        .unwrap();
        assert!(!strongest(&reg, &plan.primary), "{}", plan.primary);
    }

    #[test]
    fn simple_chat_is_local_first_when_a_local_model_is_installed() {
        let reg = reg();
        let plan = route(
            &reg,
            &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud),
            &all_available(&reg),
        )
        .unwrap();
        assert_eq!(plan.primary, ModelRef::new("ollama", "qwen3:8b"));
        assert!(
            plan.fallbacks.iter().any(|r| !local_of(&reg, r)),
            "P1 may fall back to cloud"
        );
    }

    #[test]
    fn complex_reasoning_prefers_a_strong_model() {
        let reg = reg();
        let plan = route(
            &reg,
            &RouteRequest::new(
                TaskClass::ComplexReasoning,
                PrivacyTier::P1UserApprovedCloud,
            ),
            &all_available(&reg),
        )
        .unwrap();
        assert!(strongest(&reg, &plan.primary), "{}", plan.primary);
    }

    #[test]
    fn coding_with_tools_picks_tool_capable_models_only() {
        let reg = reg();
        let mut req = RouteRequest::new(TaskClass::Coding, PrivacyTier::P1UserApprovedCloud);
        req.needs_tools = true;
        let plan = route(&reg, &req, &all_available(&reg)).unwrap();
        for r in plan.chain() {
            assert!(reg.model_by_ref(r).unwrap().tool_calling, "{r}");
        }
        assert!(reg.model_by_ref(&plan.primary).unwrap().quality_tier >= 4);
    }

    #[test]
    fn research_translation_route_to_cloud_when_allowed() {
        let reg = reg();
        for class in [TaskClass::Research, TaskClass::Translation] {
            let plan = route(
                &reg,
                &RouteRequest::new(class, PrivacyTier::P2Public),
                &all_available(&reg),
            )
            .unwrap();
            assert!(!local_of(&reg, &plan.primary), "{class}: {}", plan.primary);
        }
    }

    #[test]
    fn vision_and_audio_require_modalities() {
        let reg = reg();
        let avail = all_available(&reg);
        let plan = route(
            &reg,
            &RouteRequest::new(TaskClass::Vision, PrivacyTier::P1UserApprovedCloud),
            &avail,
        )
        .unwrap();
        for r in plan.chain() {
            assert!(reg.model_by_ref(r).unwrap().accepts(Modality::Image), "{r}");
        }
        let plan = route(
            &reg,
            &RouteRequest::new(TaskClass::Audio, PrivacyTier::P1UserApprovedCloud),
            &avail,
        )
        .unwrap();
        for r in plan.chain() {
            assert!(reg.model_by_ref(r).unwrap().accepts(Modality::Audio), "{r}");
        }
        // needs_vision on a simple chat also filters
        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        req.needs_vision = true;
        let plan = route(&reg, &req, &avail).unwrap();
        assert!(
            reg.model_by_ref(&plan.primary)
                .unwrap()
                .accepts(Modality::Image)
        );
    }

    #[test]
    fn p0_routes_local_only_and_whole_chain_is_local() {
        let reg = reg();
        let avail = all_available(&reg);
        for class in TaskClass::ALL {
            if matches!(class, TaskClass::Vision | TaskClass::Audio) {
                continue; // no local vision/audio model installed
            }
            let plan = route(
                &reg,
                &RouteRequest::new(class, PrivacyTier::P0LocalOnly),
                &avail,
            )
            .unwrap_or_else(|e| panic!("{class}: {e}"));
            for r in plan.chain() {
                assert!(local_of(&reg, r), "{class}: cloud model {r} in P0 chain");
            }
        }
    }

    #[test]
    fn local_confidential_forces_p0_even_if_request_says_public() {
        let reg = reg();
        let plan = route(
            &reg,
            &RouteRequest::new(TaskClass::LocalConfidential, PrivacyTier::P2Public),
            &all_available(&reg),
        )
        .unwrap();
        assert_eq!(plan.primary, ModelRef::new("ollama", "qwen3:8b"));
        assert!(plan.fallbacks.iter().all(|r| local_of(&reg, r)));
    }

    #[test]
    fn p0_without_local_runtime_is_no_eligible_model_never_cloud() {
        let reg = reg();
        let mut avail = all_available(&reg);
        avail.usable_providers.remove("ollama");
        let err = route(
            &reg,
            &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P0LocalOnly),
            &avail,
        )
        .unwrap_err();
        match err {
            RouteError::NoEligibleModel {
                rejected_privacy,
                rejected_unavailable,
                ..
            } => {
                assert!(rejected_privacy > 0);
                // Every local model (Ollama and the local voice server) is unavailable.
                let local = reg
                    .all_models()
                    .filter(|(p, _)| p.locality == Locality::Local)
                    .count();
                assert_eq!(rejected_unavailable, local);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn local_model_not_installed_is_unavailable() {
        let reg = reg();
        let avail = Availability::default().with_provider("ollama"); // running, nothing installed
        assert!(matches!(
            route(
                &reg,
                &RouteRequest::new(TaskClass::LocalConfidential, PrivacyTier::P0LocalOnly),
                &avail
            ),
            Err(RouteError::NoEligibleModel { .. })
        ));
    }

    #[test]
    fn excluded_models_are_skipped() {
        let reg = reg();
        let avail = all_available(&reg);
        let req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        let first = route(&reg, &req, &avail).unwrap();
        let mut req2 = req.clone();
        req2.excluded.push(first.primary.clone());
        let second = route(&reg, &req2, &avail).unwrap();
        assert_ne!(second.primary, first.primary);
        assert!(!second.chain().any(|r| *r == first.primary));
    }

    #[test]
    fn override_honoured_when_eligible() {
        let reg = reg();
        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        let pin = ModelRef::new("anthropic", "claude-opus-5-5");
        req.user_override = Some(pin.clone());
        let plan = route(&reg, &req, &all_available(&reg)).unwrap();
        assert_eq!(plan.primary, pin);
        assert!(plan.fallbacks.is_empty());
    }

    #[test]
    fn override_rejected_never_swapped() {
        let reg = reg();
        let avail = all_available(&reg);
        let cloud = ModelRef::new("anthropic", "claude-sonnet-5-5");

        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P0LocalOnly);
        req.user_override = Some(cloud.clone());
        assert_eq!(
            route(&reg, &req, &avail),
            Err(RouteError::OverrideRejected {
                model: cloud.clone(),
                reason: OverrideRejection::PrivacyTier
            })
        );

        let mut req = RouteRequest::new(TaskClass::Coding, PrivacyTier::P1UserApprovedCloud);
        req.needs_tools = true;
        req.user_override = Some(ModelRef::new("groq", "openai/gpt-oss-20b"));
        assert!(matches!(
            route(&reg, &req, &avail),
            Err(RouteError::OverrideRejected {
                reason: OverrideRejection::MissingCapability(_),
                ..
            })
        ));

        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        req.user_override = Some(ModelRef::new("anthropic", "claude-nope"));
        assert!(matches!(
            route(&reg, &req, &avail),
            Err(RouteError::OverrideRejected {
                reason: OverrideRejection::UnknownModel,
                ..
            })
        ));

        let mut req = RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P1UserApprovedCloud);
        req.user_override = Some(cloud.clone());
        let mut no_key = avail.clone();
        no_key.usable_providers.remove("anthropic");
        assert!(matches!(
            route(&reg, &req, &no_key),
            Err(RouteError::OverrideRejected {
                reason: OverrideRejection::Unavailable,
                ..
            })
        ));
    }

    #[test]
    fn nothing_available_is_typed_error() {
        let reg = reg();
        let err = route(
            &reg,
            &RouteRequest::new(TaskClass::SimpleChat, PrivacyTier::P2Public),
            &Availability::default(),
        )
        .unwrap_err();
        assert!(matches!(err, RouteError::NoEligibleModel { considered, .. } if considered > 0));
    }

    #[test]
    fn fallbacks_never_less_private_than_request() {
        let reg = reg();
        let avail = all_available(&reg);
        for privacy in [
            PrivacyTier::P0LocalOnly,
            PrivacyTier::P1UserApprovedCloud,
            PrivacyTier::P2Public,
        ] {
            for class in TaskClass::ALL {
                if let Ok(plan) = route(&reg, &RouteRequest::new(class, privacy), &avail) {
                    let eff = RouteRequest::new(class, privacy).effective_privacy();
                    for r in plan.chain() {
                        let p = reg.provider(&r.provider).unwrap();
                        assert!(p.locality.allows(eff), "{class} {privacy:?}: {r}");
                    }
                }
            }
        }
    }
}
