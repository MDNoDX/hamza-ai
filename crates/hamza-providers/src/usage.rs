//! Cost estimates for the usage ledger (PHASE_04_PLAN deliverable 3).
//!
//! **Token semantics (normalized by every adapter):** `Usage::input_tokens` counts input tokens
//! billed at the full input rate, i.e. it EXCLUDES prompt-cache reads
//! (`cached_input_tokens`) and cache writes (`cache_write_tokens`). Anthropic reports it this
//! way natively; the OpenAI-compatible adapter subtracts `cached_tokens` from `prompt_tokens`.
//! Total prompt size = input + cache read + cache write.
//!
//! An estimate is returned only when every needed price and token count is known; otherwise
//! `None` ("unknown"). Nothing is guessed.

use serde::{Deserialize, Serialize};

use crate::registry::{ModelEntry, Pricing};
use crate::types::Usage;

/// An estimated request cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostEstimate {
    /// Millionths of a US dollar.
    pub usd_micros: u64,
    /// Where the prices came from: `"<source_url> (as of <date>)"` or `"local"`.
    pub pricing_source: String,
    /// True when the real price can differ (cache TTL surcharges, peak/off-peak, batch...).
    pub is_estimate_only: bool,
}

/// Estimate the cost of one request. `None` when pricing is unknown, input/output token counts
/// are missing, or a reported cache read/write has no known price. A cache count of `None`
/// means the provider reported no caching and is treated as zero.
pub fn estimate_cost(model: &ModelEntry, usage: &Usage) -> Option<CostEstimate> {
    let pricing = model.pricing.as_ref()?;
    let input = usage.input_tokens?;
    let output = usage.output_tokens?;
    let cache_read = usage.cached_input_tokens.unwrap_or(0);
    let cache_write = usage.cache_write_tokens.unwrap_or(0);
    let prompt_total = input.saturating_add(cache_read).saturating_add(cache_write);

    let (p_in, p_out, p_cr, p_cw) = match &pricing.long_prompt {
        Some(lp) if prompt_total > lp.above_prompt_tokens => {
            (lp.input, lp.output, lp.cache_read, lp.cache_write)
        }
        _ => (
            pricing.input,
            pricing.output,
            pricing.cache_read,
            pricing.cache_write,
        ),
    };

    // tokens * USD-per-million-tokens = micro-USD.
    let part = |tokens: u64, price: Option<f64>| -> Option<f64> {
        if tokens == 0 {
            return Some(0.0);
        }
        Some(tokens as f64 * price?)
    };
    let total = part(input, p_in)?
        + part(output, p_out)?
        + part(cache_read, p_cr)?
        + part(cache_write, p_cw)?;
    if !total.is_finite() || total < 0.0 {
        return None;
    }
    Some(CostEstimate {
        usd_micros: total.round() as u64,
        pricing_source: source_label(pricing),
        is_estimate_only: pricing.tiered,
    })
}

fn source_label(p: &Pricing) -> String {
    if p.source_url == "local" {
        "local".to_string()
    } else {
        format!("{} (as of {})", p.source_url, p.as_of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Locality, LongPromptPricing, ProviderRegistry};

    fn usage(i: u64, o: u64, cr: Option<u64>, cw: Option<u64>) -> Usage {
        Usage {
            input_tokens: Some(i),
            output_tokens: Some(o),
            cached_input_tokens: cr,
            cache_write_tokens: cw,
        }
    }

    #[test]
    fn sonnet_cost_with_cache_read_and_write() {
        let reg = ProviderRegistry::builtin().unwrap();
        let m = reg.model("anthropic", "claude-sonnet-5-5").unwrap();
        // 1000 in * $2 + 500 out * $10 + 10_000 read * $0.10 + 2000 write * $2.50 (per MTok)
        // = 2000 + 5000 + 1000 + 5000 micro-USD
        let c = estimate_cost(m, &usage(1000, 500, Some(10_000), Some(2000))).unwrap();
        assert_eq!(c.usd_micros, 13_000);
        assert!(c.pricing_source.contains("platform.claude.com"));
        assert!(c.pricing_source.contains("2026-12-07"));
        assert!(c.is_estimate_only);
    }

    #[test]
    fn opus_cost() {
        let reg = ProviderRegistry::builtin().unwrap();
        let m = reg.model("anthropic", "claude-opus-5-5").unwrap();
        // 1M input at $4 = $4 = 4_000_000 micros; 100k output at $20 = $2
        let c = estimate_cost(m, &usage(1_000_000, 100_000, Some(0), Some(0))).unwrap();
        assert_eq!(c.usd_micros, 6_000_000);
    }

    #[test]
    fn unknown_when_pricing_or_counts_missing() {
        let reg = ProviderRegistry::builtin().unwrap();
        let unknown = reg.model("deepseek", "deepseek-flash").unwrap();
        assert!(unknown.pricing.is_none());
        assert_eq!(estimate_cost(unknown, &usage(10, 10, None, None)), None);

        let m = reg.model("anthropic", "claude-sonnet-5-5").unwrap();
        let mut u = usage(10, 10, None, None);
        u.output_tokens = None;
        assert_eq!(estimate_cost(m, &u), None);
        let mut u = usage(10, 10, None, None);
        u.input_tokens = None;
        assert_eq!(estimate_cost(m, &u), None);
    }

    #[test]
    fn cache_read_without_price_is_unknown_but_zero_reads_are_fine() {
        let reg = ProviderRegistry::builtin().unwrap();
        let haiku = reg.model("anthropic", "claude-haiku-5-5").unwrap();
        assert!(haiku.pricing.as_ref().unwrap().cache_read.is_none());
        assert_eq!(
            estimate_cost(haiku, &usage(100, 100, Some(50), Some(0))),
            None
        );
        // 1000 * 0.10 + 1000 * 0.50 = 600 micros
        let c = estimate_cost(haiku, &usage(1000, 1000, Some(0), None)).unwrap();
        assert_eq!(c.usd_micros, 600);
    }

    #[test]
    fn long_prompt_tier_applies_above_threshold() {
        let reg = ProviderRegistry::builtin().unwrap();
        let haiku = reg.model("anthropic", "claude-haiku-5-5").unwrap();
        // 200k input > 100k threshold: 200_000 * 0.5 + 1000 * 2.5 = 100_000 + 2_500
        let c = estimate_cost(haiku, &usage(200_000, 1000, Some(0), Some(0))).unwrap();
        assert_eq!(c.usd_micros, 102_500);

        // xAI: prices above 200k are unknown -> None
        let grok = reg.model("xai", "grok-4.7").unwrap();
        assert!(estimate_cost(grok, &usage(1000, 10, None, None)).is_some());
        assert_eq!(estimate_cost(grok, &usage(250_000, 10, None, None)), None);
    }

    #[test]
    fn local_models_cost_zero_with_local_source() {
        let reg = ProviderRegistry::builtin().unwrap();
        let q = reg.model("ollama", "qwen3:8b").unwrap();
        let c = estimate_cost(q, &usage(5000, 500, None, None)).unwrap();
        assert_eq!(c.usd_micros, 0);
        assert_eq!(c.pricing_source, "local");
        assert!(!c.is_estimate_only);
    }

    #[test]
    fn custom_long_prompt_with_missing_cache_price() {
        let mut m = ModelEntry::discovered("x", Locality::Cloud);
        m.pricing = Some(Pricing {
            input: Some(1.0),
            output: Some(2.0),
            cache_read: Some(0.1),
            cache_write: None,
            long_prompt: Some(LongPromptPricing {
                above_prompt_tokens: 10,
                input: Some(2.0),
                output: Some(4.0),
                cache_read: None,
                cache_write: None,
            }),
            tiered: false,
            source_url: "https://example.com/p".into(),
            as_of: "2026-12-07".into(),
            notes: None,
        });
        // below threshold, cache read priced
        assert_eq!(
            estimate_cost(&m, &usage(5, 1, Some(4), None))
                .unwrap()
                .usd_micros,
            (5.0f64 + 2.0 + 0.4).round() as u64
        );
        // above threshold with cache reads -> unknown cache price above threshold
        assert_eq!(estimate_cost(&m, &usage(5, 1, Some(10), None)), None);
    }
}
