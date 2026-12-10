//! Remote models through Rig 0.47: one erased completion model per registry entry.

use rig_core::completion::{AssistantContent, CompletionRequest, Message};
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
        let req = CompletionRequest::new(Message::user(user))
            .preamble(system)
            .max_tokens(self.max_tokens)
            .temperature(self.temperature);
        let call = self.model.call(req);
        Box::pin(async move {
            let r = call.await.map_err(|e| e.to_string())?;
            if let Some(err) = r.error {
                return Err(err);
            }
            let clamp = |v: Option<u64>| v.unwrap_or(0).min(u64::from(u32::MAX)) as u32;
            Ok(Completion {
                text: AssistantContent::concat_text(&r.choice),
                tokens_in: clamp(r.usage.input_tokens),
                tokens_out: clamp(r.usage.output_tokens),
            })
        })
    }
}
