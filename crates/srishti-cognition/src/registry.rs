//! Model registry: which models a world may use, read from the host config. Each entry
//! names the environment variable holding its key; the key itself never enters config,
//! logs or the API.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::Backend;

/// The built-in offline mind. Always present.
pub const SCRIPTED_ID: &str = "scripted";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Scripted,
    Anthropic,
    /// OpenAI or any OpenAI-compatible server (set `base_url`).
    Openai,
    /// OpenRouter, through Rig's OpenRouter dialect. Model ids look like
    /// "anthropic/claude-haiku-4.5"; the key defaults to `OPENROUTER_API_KEY`.
    Openrouter,
    Ollama,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Scripted => "scripted",
            Provider::Anthropic => "anthropic",
            Provider::Openai => "openai",
            Provider::Openrouter => "openrouter",
            Provider::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSpec {
    /// Stable id used in assignments and history, e.g. "claude-haiku".
    pub id: String,
    pub provider: Provider,
    /// Provider's model name, e.g. "claude-haiku-4-5".
    #[serde(default)]
    pub model: String,
    /// Environment variable that holds the API key. Not needed for scripted or a local Ollama.
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default = "default_output_tokens")]
    pub max_output_tokens: u32,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    /// Reasoning for models that think before answering: "off", "minimal", "low", "medium",
    /// "high", or a token budget such as "512". Unset sends nothing (the model's default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
    /// Ask for a JSON object reply (`response_format: json_object`). Defaults to on for
    /// OpenRouter, which ignores it for models that lack it, and off for everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json_mode: Option<bool>,
    /// Price in ₹ per million input and output tokens, for the monthly spend cap. Zero (the
    /// default) counts the model as free: scripted, local and `:free` models.
    #[serde(default)]
    pub inr_per_million_input: f64,
    #[serde(default)]
    pub inr_per_million_output: f64,
    /// OpenRouter only: models OpenRouter tries, in order, when this one errors, rate-limits
    /// or is down (sent as its `models` array). Billed at the price of the one that answers,
    /// so keep them at this model's price or below, or all `:free`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_models: Vec<String>,
}

impl ModelSpec {
    pub fn json_mode(&self) -> bool {
        self.json_mode
            .unwrap_or(self.provider == Provider::Openrouter)
    }

    /// What a call with these token counts costs, in ₹.
    pub fn cost_inr(&self, tokens_in: u32, tokens_out: u32) -> f64 {
        (f64::from(tokens_in) * self.inr_per_million_input
            + f64::from(tokens_out) * self.inr_per_million_output)
            / 1_000_000.0
    }

    pub fn with_id(mut self, id: &str) -> Self {
        self.id = id.into();
        self
    }

    pub fn is_paid(&self) -> bool {
        self.inr_per_million_input > 0.0 || self.inr_per_million_output > 0.0
    }

    /// A registry entry for an OpenRouter model named only by its OpenRouter id, as listed
    /// in `SRISHTI_OPENROUTER_MODELS`. Free unless priced in config.
    pub fn openrouter(model: &str) -> Self {
        Self {
            id: openrouter_id(model),
            provider: Provider::Openrouter,
            model: model.to_string(),
            api_key_env: None,
            base_url: None,
            max_output_tokens: default_output_tokens(),
            temperature: default_temperature(),
            reasoning: None,
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        }
    }
}

/// Registry id for an OpenRouter model name: "meta-llama/llama-3.3-70b-instruct:free"
/// becomes "or.meta-llama.llama-3.3-70b-instruct.free".
pub fn openrouter_id(model: &str) -> String {
    let body: String = model
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '.'
            }
        })
        .collect();
    let mut id = format!("or.{body}");
    id.truncate(64);
    id
}

/// Reasoning models count their thinking as output, so a small cap can leave no room for
/// the answer. Non-reasoning models stop after ~100 tokens whatever the cap.
fn default_output_tokens() -> u32 {
    1024
}

/// Largest `max_output_tokens` accepted.
pub const MAX_OUTPUT_TOKENS: u32 = 32_768;

fn default_temperature() -> f32 {
    0.7
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CognitionConfig {
    /// When false, nobody deliberates and routine goals (tier 1) carry on alone.
    pub enabled: bool,
    pub default_model: String,
    /// Calls in flight at once, across the world.
    pub max_concurrent: usize,
    pub timeout_secs: u64,
    /// Minimum simulated days between two deliberations of the same person.
    pub cooldown_days: f32,
    /// Tokens (in + out) the world may spend per simulated day. 0 = no limit.
    pub tokens_per_day: u64,
    /// Population-aware ceiling: at most this many deliberations per simulated day for each
    /// unit of the square root of the living population (10 gives 32 a day for 10 people,
    /// 224 for 500). Past it only urgent triggers are taken. 0 = no ceiling.
    pub ceiling_factor: f32,
    /// How often the host looks for people waiting to think, in milliseconds.
    pub poll_ms: u64,
    pub models: Vec<ModelSpec>,
    /// The model call audit log.
    pub audit: AuditConfig,
    /// Monthly spend cap in ₹ across priced models (calendar month, UTC). At the
    /// cap, priced models are skipped and free ones still run. 0 = no cap. Overridden by
    /// `SRISHTI_LLM_MONTHLY_CAP_INR`, and at runtime from the admin API.
    pub monthly_cap_inr: f64,
    /// Registry ids tried in order after a person's own model (or the default) fails: a
    /// timeout, an error, a rate limit, no credits, or an empty or unreadable reply.
    pub fallback: Vec<String>,
    /// Most models one deliberation may try, the first included.
    pub max_attempts: u8,
    /// How long a model is left alone after a rate limit, and after a credit or quota error.
    pub rate_limit_cooldown_secs: u64,
    pub credit_cooldown_secs: u64,
}

/// What the host keeps of each model call. Keys are never kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuditConfig {
    pub enabled: bool,
    /// Keep prompt and reply text; false keeps metadata only (who, model, outcome, cost).
    pub record_text: bool,
    /// Each of prompt, context and reply is cut to this many bytes.
    pub max_text_bytes: usize,
    /// Calls kept per world; the oldest are deleted beyond this.
    pub keep_calls: u64,
    /// Also log the offline scripted mind's answers.
    pub include_scripted: bool,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            record_text: true,
            max_text_bytes: 16 * 1024,
            keep_calls: 10_000,
            include_scripted: true,
        }
    }
}

impl Default for CognitionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_model: SCRIPTED_ID.into(),
            max_concurrent: 4,
            timeout_secs: 30,
            cooldown_days: 3.0,
            tokens_per_day: 200_000,
            ceiling_factor: 10.0,
            poll_ms: 500,
            models: Vec::new(),
            audit: AuditConfig::default(),
            monthly_cap_inr: 0.0,
            fallback: Vec::new(),
            max_attempts: 3,
            rate_limit_cooldown_secs: 60,
            credit_cooldown_secs: 3600,
        }
    }
}

impl CognitionConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1000.0).contains(&self.ceiling_factor) {
            return Err("cognition.ceiling_factor must be in 0..=1000".into());
        }
        if self.max_concurrent == 0 || self.max_concurrent > 64 {
            return Err("cognition.max_concurrent must be in 1..=64".into());
        }
        if self.timeout_secs == 0 || self.timeout_secs > 600 {
            return Err("cognition.timeout_secs must be in 1..=600".into());
        }
        if !(self.cooldown_days >= 0.0 && self.cooldown_days <= 365.0) {
            return Err("cognition.cooldown_days must be in 0..=365".into());
        }
        if !(self.monthly_cap_inr >= 0.0 && self.monthly_cap_inr.is_finite()) {
            return Err("cognition.monthly_cap_inr must be 0 or more".into());
        }
        if self.max_attempts == 0 || self.max_attempts > 8 {
            return Err("cognition.max_attempts must be in 1..=8".into());
        }
        if self.poll_ms < 50 {
            return Err("cognition.poll_ms must be at least 50".into());
        }
        if self.audit.max_text_bytes < 256 || self.audit.max_text_bytes > 1024 * 1024 {
            return Err("cognition.audit.max_text_bytes must be in 256..=1048576".into());
        }
        if self.audit.keep_calls == 0 || self.audit.keep_calls > 10_000_000 {
            return Err("cognition.audit.keep_calls must be in 1..=10000000".into());
        }
        let mut seen = std::collections::BTreeSet::from([SCRIPTED_ID.to_string()]);
        for m in &self.models {
            if m.id.is_empty()
                || m.id.len() > 64
                || !m
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            {
                return Err(format!(
                    "model id '{}' must be 1-64 of [A-Za-z0-9-_.]",
                    m.id
                ));
            }
            if !seen.insert(m.id.clone()) {
                return Err(format!("model id '{}' is defined twice", m.id));
            }
            if m.provider != Provider::Scripted && m.model.is_empty() {
                return Err(format!("model '{}' needs a provider model name", m.id));
            }
            if m.max_output_tokens == 0 || m.max_output_tokens > MAX_OUTPUT_TOKENS {
                return Err(format!(
                    "model '{}': max_output_tokens must be in 1..={MAX_OUTPUT_TOKENS}",
                    m.id
                ));
            }
            for p in [m.inr_per_million_input, m.inr_per_million_output] {
                if !(p >= 0.0 && p.is_finite()) {
                    return Err(format!("model '{}': prices must be 0 or more", m.id));
                }
            }
            if !m.fallback_models.is_empty() && m.provider != Provider::Openrouter {
                return Err(format!(
                    "model '{}': fallback_models works with OpenRouter only; use cognition.fallback",
                    m.id
                ));
            }
            if let Some(r) = &m.reasoning {
                crate::rig_backend::parse_reasoning(r)
                    .map_err(|e| format!("model '{}': {e}", m.id))?;
            }
        }
        for f in &self.fallback {
            if !seen.contains(f) {
                return Err(format!(
                    "cognition.fallback names '{f}', which is not in the registry"
                ));
            }
        }
        if !seen.contains(&self.default_model) {
            return Err(format!(
                "cognition.default_model '{}' is not in the registry",
                self.default_model
            ));
        }
        Ok(())
    }
}

/// What observers may know about a model. No keys, no URLs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub provider: Provider,
    pub model: String,
    pub available: bool,
    /// Priced in config (counts towards the monthly cap).
    #[serde(default)]
    pub paid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub default: bool,
}

struct Entry {
    info: ModelInfo,
    spec: ModelSpec,
    backend: Option<Arc<dyn Backend>>,
}

pub struct Registry {
    entries: BTreeMap<String, Entry>,
    default_model: String,
    fallback: Vec<String>,
    max_attempts: usize,
    /// Key values in use, kept only to scrub them from anything recorded.
    secrets: Vec<String>,
}

impl Registry {
    /// Build every backend once. A missing key makes that model unavailable, not an error,
    /// so a host starts even when a provider is not configured on this machine.
    pub fn new(cfg: &CognitionConfig) -> Self {
        Self::with_env(cfg, |k| std::env::var(k).ok().filter(|v| !v.is_empty()))
    }

    pub fn with_env(cfg: &CognitionConfig, env: impl Fn(&str) -> Option<String>) -> Self {
        let mut entries = BTreeMap::new();
        let mut secrets = Vec::new();
        let scripted = ModelSpec {
            id: SCRIPTED_ID.into(),
            provider: Provider::Scripted,
            model: "rules".into(),
            api_key_env: None,
            base_url: None,
            max_output_tokens: default_output_tokens(),
            temperature: 0.0,
            reasoning: None,
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        };
        for spec in std::iter::once(&scripted).chain(&cfg.models) {
            let built: Result<Arc<dyn Backend>, String> = match spec.provider {
                Provider::Scripted => Ok(Arc::new(crate::scripted::Scripted)),
                _ => {
                    let key_env =
                        spec.api_key_env
                            .as_deref()
                            .or((spec.provider == Provider::Openrouter)
                                .then_some("OPENROUTER_API_KEY"));
                    let key = key_env.map(|k| (k, env(k)));
                    if let Some((_, Some(v))) = &key
                        && v.len() >= 8
                    {
                        secrets.push(v.clone());
                    }
                    match key {
                        Some((k, None)) => Err(format!("{k} is not set")),
                        Some((_, key)) => crate::rig_backend::RigBackend::new(spec, key)
                            .map(|b| Arc::new(b) as Arc<dyn Backend>),
                        None if spec.provider == Provider::Ollama || spec.base_url.is_some() => {
                            crate::rig_backend::RigBackend::new(spec, None)
                                .map(|b| Arc::new(b) as Arc<dyn Backend>)
                        }
                        None => Err("api_key_env is not configured".into()),
                    }
                }
            };
            let (backend, reason) = match built {
                Ok(b) => {
                    tracing::info!(model = %spec.id, provider = ?spec.provider, name = %spec.model, "model available");
                    (Some(b), None)
                }
                Err(e) => {
                    tracing::warn!(model = %spec.id, reason = %e, "model unavailable");
                    (None, Some(e))
                }
            };
            entries.insert(
                spec.id.clone(),
                Entry {
                    info: ModelInfo {
                        id: spec.id.clone(),
                        provider: spec.provider,
                        model: spec.model.clone(),
                        available: backend.is_some(),
                        paid: spec.is_paid(),
                        reason,
                        default: spec.id == cfg.default_model,
                    },
                    spec: spec.clone(),
                    backend,
                },
            );
        }
        Self {
            entries,
            default_model: cfg.default_model.clone(),
            fallback: cfg.fallback.clone(),
            max_attempts: usize::from(cfg.max_attempts.max(1)),
            secrets,
        }
    }

    pub fn models(&self) -> Vec<ModelInfo> {
        self.entries.values().map(|e| e.info.clone()).collect()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// Provider and provider model name for a registry id.
    pub fn describe(&self, id: &str) -> Option<(Provider, &str)> {
        self.entries
            .get(id)
            .map(|e| (e.info.provider, e.info.model.as_str()))
    }

    /// Replace any configured key that appears in `text`. Providers sometimes echo request
    /// details in errors; nothing recorded may carry a key.
    pub fn scrub(&self, text: &str) -> String {
        let mut out = text.to_string();
        for k in &self.secrets {
            if out.contains(k.as_str()) {
                out = out.replace(k.as_str(), "[redacted]");
            }
        }
        out
    }

    pub fn default_model(&self) -> &str {
        &self.default_model
    }

    pub fn spec(&self, id: &str) -> Option<&ModelSpec> {
        self.entries.get(id).map(|e| &e.spec)
    }

    pub fn fallback(&self) -> &[String] {
        &self.fallback
    }

    /// Models to try for one deliberation, in order: the assigned model (or the default),
    /// then the fallback list, skipping duplicates and models that cannot run, at most
    /// `max_attempts`. `usable` can rule out a model for now (cooling down, over the cap).
    pub fn chain(
        &self,
        assigned: Option<&str>,
        usable: impl Fn(&ModelSpec) -> bool,
    ) -> Vec<(String, Arc<dyn Backend>)> {
        let first = assigned
            .filter(|a| self.entries.get(*a).is_some_and(|e| e.backend.is_some()))
            .unwrap_or(&self.default_model);
        let mut out: Vec<(String, Arc<dyn Backend>)> = Vec::new();
        for id in std::iter::once(first).chain(self.fallback.iter().map(String::as_str)) {
            if out.len() >= self.max_attempts || out.iter().any(|(k, _)| k == id) {
                continue;
            }
            if let Some(e) = self.entries.get(id)
                && let Some(b) = &e.backend
                && usable(&e.spec)
            {
                out.push((id.to_string(), b.clone()));
            }
        }
        out
    }

    /// The backend for an assignment: the assigned model if it can run, else the default.
    pub fn resolve(&self, assigned: Option<&str>) -> Option<(&str, Arc<dyn Backend>)> {
        let pick = |id: &str| {
            self.entries
                .get_key_value(id)
                .and_then(|(k, e)| e.backend.clone().map(|b| (k.as_str(), b)))
        };
        assigned
            .and_then(pick)
            .or_else(|| pick(&self.default_model))
    }
}
