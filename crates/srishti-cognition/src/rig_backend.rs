//! Remote models through Rig 0.47: one erased completion model per registry entry.

use rig_core::completion::{
    AssistantContent, CompletionRequest, Effort, FinishReason, Message, Reasoning,
};
use rig_core::driver::DynModel;
use rig_core::operation::Completion as CompletionOp;
use rig_core::providers::anthropic::AnthropicConfig;
use rig_core::providers::ollama::OllamaConfig;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::OPENROUTER;
use srishti_domain::DeliberationRequest;

use crate::registry::{ModelSpec, Provider};
use crate::{Backend, BoxFuture, Completion};

pub struct RigBackend {
    model: DynModel<CompletionOp>,
    max_tokens: u64,
    temperature: f64,
    reasoning: Option<Reasoning>,
    json_mode: bool,
    /// OpenRouter's `models` array: this model first, then its fallbacks.
    route: Vec<String>,
}

/// Read a model's `reasoning` setting: off, minimal, low, medium, high, or a token budget.
pub fn parse_reasoning(s: &str) -> Result<Reasoning, String> {
    let s = s.trim().to_ascii_lowercase();
    Ok(match s.as_str() {
        "off" | "none" => Reasoning::Off,
        "minimal" => Effort::Minimal.into(),
        "low" => Effort::Low.into(),
        "medium" => Effort::Medium.into(),
        "high" => Effort::High.into(),
        n => match n.parse::<u32>() {
            Ok(tokens) if tokens > 0 => Reasoning::Budget { tokens },
            _ => {
                return Err(format!(
                    "reasoning '{s}' must be off, minimal, low, medium, high or a token budget"
                ));
            }
        },
    })
}

fn finish_name(f: &FinishReason) -> String {
    match f {
        FinishReason::Stop => "stop".into(),
        FinishReason::Length => "length".into(),
        FinishReason::ToolCalls => "tool_calls".into(),
        FinishReason::ContentFilter => "content_filter".into(),
        FinishReason::Other(o) => o.clone(),
        other => format!("{other:?}").to_ascii_lowercase(),
    }
}

impl RigBackend {
    /// Build the client for `spec`. `api_key` comes from the environment, never from config.
    pub fn new(spec: &ModelSpec, api_key: Option<String>) -> Result<Self, String> {
        let key = api_key.unwrap_or_default();
        let model = match spec.provider {
            Provider::Anthropic => {
                let mut c = AnthropicConfig::new(key);
                if let Some(b) = &spec.base_url {
                    c = c.with_base_url(b);
                }
                c.client().completion(spec.model.clone()).erase()
            }
            Provider::Openai => {
                let mut c = OpenAIConfig::new(key);
                if let Some(b) = &spec.base_url {
                    c = c.with_base_url(b.clone());
                }
                // Chat Completions is the API OpenAI-compatible servers share.
                c.client().chat(spec.model.clone()).erase()
            }
            Provider::Openrouter => {
                let mut c = OpenAIConfig::with_key(&OPENROUTER, key);
                if let Some(b) = &spec.base_url {
                    c = c.with_base_url(b.clone());
                }
                c.client().chat(spec.model.clone()).erase()
            }
            Provider::Ollama => {
                let mut c = OllamaConfig::new();
                if let Some(b) = &spec.base_url {
                    c = c.with_base_url(b);
                }
                c.client().completion(spec.model.clone()).erase()
            }
            Provider::Scripted => return Err("scripted is not a Rig provider".into()),
        };
        Ok(Self {
            model,
            max_tokens: u64::from(spec.max_output_tokens),
            temperature: f64::from(spec.temperature),
            reasoning: spec.reasoning.as_deref().map(parse_reasoning).transpose()?,
            json_mode: spec.json_mode(),
            route: if spec.fallback_models.is_empty() {
                Vec::new()
            } else {
                std::iter::once(spec.model.clone())
                    .chain(spec.fallback_models.iter().cloned())
                    .collect()
            },
        })
    }
}

impl Backend for RigBackend {
    fn complete<'a>(
        &'a self,
        system: &'a str,
        user: &'a str,
        _request: &'a DeliberationRequest,
    ) -> BoxFuture<'a, Result<Completion, String>> {
        let mut req = CompletionRequest::new(Message::user(user))
            .preamble(system)
            .max_tokens(self.max_tokens)
            .temperature(self.temperature);
        if let Some(r) = self.reasoning {
            req = req.reasoning(r);
        }
        let mut extra = serde_json::Map::new();
        if self.json_mode {
            // JSON mode, not a strict schema: far more models accept it, and OpenRouter
            // ignores parameters an upstream does not support.
            extra.insert(
                "response_format".into(),
                serde_json::json!({"type": "json_object"}),
            );
        }
        if !self.route.is_empty() {
            // OpenRouter tries these in order when one errors, rate-limits or is down.
            extra.insert("models".into(), serde_json::json!(self.route));
        }
        if !extra.is_empty() {
            req = req.additional_params(serde_json::Value::Object(extra));
        }
        let call = self.model.call(req);
        Box::pin(async move {
            let r = call.await.map_err(|e| e.to_string())?;
            if let Some(err) = r.error {
                return Err(err);
            }
            let clamp = |v: Option<u64>| v.unwrap_or(0).min(u64::from(u32::MAX)) as u32;
            // Reasoning models may return reasoning parts and no text at all; concat_text
            // alone dropped them and left an empty reply with no clue why.
            Ok(Completion {
                text: AssistantContent::concat_text(&r.choice),
                reasoning: r.reasoning(),
                finish_reason: r.finish_reason().as_ref().map(finish_name),
                raw: (!r.raw.is_null()).then(|| r.raw.to_string()),
                tokens_in: clamp(r.usage.input_tokens),
                tokens_out: clamp(r.usage.output_tokens),
                model: r
                    .raw
                    .get("model")
                    .and_then(|m| m.as_str())
                    .map(str::to_string),
            })
        })
    }
}
