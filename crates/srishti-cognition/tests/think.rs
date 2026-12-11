use std::time::Duration;

use srishti_cognition::{CognitionConfig, ModelSpec, Provider, Registry, prompt, think};
use srishti_domain::{
    AgentContext, DeliberationRequest, Emotions, EntityId, GoalKind, PRIORITIES, PersonBrief,
    Personality, SettlementBrief, Sex, Skills, Trigger,
};

fn person(id: u64, name: &str, relation: &str, affinity: f32, learn: &[&str]) -> PersonBrief {
    PersonBrief {
        id: EntityId(id),
        name: name.into(),
        relation: relation.into(),
        age_years: 25,
        distance: 3,
        trust: 0.6,
        affinity,
        hungry: false,
        could_learn: learn.iter().map(|s| s.to_string()).collect(),
    }
}

fn request(trigger: Trigger) -> DeliberationRequest {
    DeliberationRequest {
        entity: EntityId(1),
        tick: 100,
        trigger,
        model: None,
        context: AgentContext {
            name: "Asha".into(),
            age_years: 24,
            sex: Sex::Female,
            day: 10,
            is_daylight: true,
            hunger: 0.2,
            thirst: 0.1,
            fatigue: 0.3,
            loneliness: 0.2,
            health: 1.0,
            personality: Personality {
                curiosity: 0.5,
                courage: 0.5,
                empathy: 0.7,
                aggression: 0.2,
                patience: 0.5,
                sociability: 0.5,
            },
            emotions: Emotions::default(),
            skills: Skills::default(),
            knowledge: vec![],
            food_carried: 2,
            roles: vec![],
            reputation: 0.5,
            goal: None,
            memories: vec![],
            people: vec![
                person(2, "Bodhi", "friend", 0.6, &["stone_tool"]),
                person(3, "Chand", "rival", -0.4, &[]),
            ],
            children: 0,
            shelter_nearby: true,
            allowed_goals: vec![
                GoalKind::MasterCraft,
                GoalKind::TeachOthers,
                GoalKind::BeWithPeople,
                GoalKind::Explore,
            ],
            leads: None,
            beliefs: Vec::new(),
        },
    }
}

fn timeout() -> impl std::future::Future<Output = ()> {
    tokio::time::sleep(Duration::from_secs(5))
}

#[test]
fn parse_accepts_lenient_replies_and_refuses_bad_ones() {
    let ctx = request(Trigger::Reconsider).context;
    let p = prompt::parse_proposal(
        "Sure!\n```json\n{\"goal\": \"Teach Others\", \"target\": \"bodhi\", \"explanation\": \"He is ready.\", \"mood\": 1}\n```",
        &ctx,
    )
    .unwrap();
    assert_eq!(p.goal, GoalKind::TeachOthers);
    assert_eq!(p.target, Some(EntityId(2)));
    let p = prompt::parse_proposal(
        r#"{"goal":"explore","target":null,"explanation":"x"}"#,
        &ctx,
    )
    .unwrap();
    assert_eq!((p.goal, p.target), (GoalKind::Explore, None));
    for bad in [
        "no json here",
        r#"{"goal":"build_shelter","explanation":"x"}"#,
        r#"{"goal":"explore","target":99,"explanation":"x"}"#,
        r#"{"goal":"explore","target":"Zed","explanation":"x"}"#,
        r#"{"goal":"explore","explanation":"   "}"#,
        r#"{"goal":"explore","target":[1],"explanation":"x"}"#,
    ] {
        assert!(prompt::parse_proposal(bad, &ctx).is_err(), "accepted {bad}");
    }
}

#[test]
fn prompt_lists_only_allowed_goals_and_no_secrets() {
    let r = request(Trigger::Bereaved);
    let u = prompt::user_prompt(&r);
    assert!(u.starts_with("Someone close to you has just died."));
    assert!(u.contains("teach_others") && !u.contains("build_shelter"));
    assert!(prompt::system_prompt().contains("exactly one JSON object"));
}

#[tokio::test]
async fn scripted_mind_answers_each_trigger() {
    let reg = Registry::new(&CognitionConfig::default());
    let (id, backend) = reg.resolve(None).unwrap();
    assert_eq!(id, "scripted");
    let cases = [
        (Trigger::Bereaved, GoalKind::BeWithPeople, Some(EntityId(2))),
        (Trigger::Quarrel, GoalKind::BeWithPeople, Some(EntityId(2))),
        (
            Trigger::Discovered,
            GoalKind::TeachOthers,
            Some(EntityId(2)),
        ),
        (
            Trigger::Reconsider,
            GoalKind::TeachOthers,
            Some(EntityId(2)),
        ),
    ];
    for (trigger, goal, target) in cases {
        let r = request(trigger);
        let out = think(backend.as_ref(), id, &r, Duration::from_secs(5), timeout()).await;
        let p = out.result.unwrap_or_else(|e| panic!("{trigger:?}: {e}"));
        assert_eq!((p.goal, p.target), (goal, target), "{trigger:?}");
        assert_eq!(out.prompt_version, prompt::PROMPT_VERSION);
    }
}

#[tokio::test]
async fn scripted_leader_names_what_the_settlement_lacks() {
    let reg = Registry::new(&CognitionConfig::default());
    let (id, backend) = reg.resolve(None).unwrap();
    let base = SettlementBrief {
        name: "Sarghar".into(),
        residents: 10,
        beds: 12,
        stored_food: 100,
        quarrels: 0,
        unfinished: 0,
        could_learn: 0,
    };
    let cases = [
        (
            SettlementBrief {
                stored_food: 5,
                ..base.clone()
            },
            GoalKind::ProvideFamily,
        ),
        (
            SettlementBrief {
                beds: 6,
                ..base.clone()
            },
            GoalKind::BuildShelter,
        ),
        (
            SettlementBrief {
                could_learn: 6,
                ..base.clone()
            },
            GoalKind::TeachOthers,
        ),
        (base, GoalKind::MasterCraft),
    ];
    for (leads, want) in cases {
        let mut r = request(Trigger::Lead);
        r.context.allowed_goals = PRIORITIES.to_vec();
        r.context.leads = Some(leads);
        let user = prompt::user_prompt(&r);
        assert!(user.contains("chosen you to lead") && user.contains("fills the stores"));
        let out = think(backend.as_ref(), id, &r, Duration::from_secs(5), timeout()).await;
        let p = out.result.unwrap();
        assert_eq!((p.goal, p.target), (want, None));
    }
}

#[test]
fn registry_marks_models_without_keys_unavailable() {
    let cfg = CognitionConfig {
        models: vec![ModelSpec {
            id: "claude".into(),
            provider: Provider::Anthropic,
            model: "claude-haiku-4-5".into(),
            api_key_env: Some("SRISHTI_TEST_NO_SUCH_KEY".into()),
            base_url: None,
            max_output_tokens: 300,
            temperature: 0.7,
            reasoning: None,
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        }],
        ..Default::default()
    };
    cfg.validate().unwrap();
    let reg = Registry::with_env(&cfg, |_| None);
    let claude = reg.models().into_iter().find(|m| m.id == "claude").unwrap();
    assert!(!claude.available);
    assert_eq!(
        claude.reason.as_deref(),
        Some("SRISHTI_TEST_NO_SUCH_KEY is not set")
    );
    // An unavailable assignment falls back to the default.
    assert_eq!(reg.resolve(Some("claude")).unwrap().0, "scripted");
    let mut bad = cfg.clone();
    bad.default_model = "nope".into();
    assert!(bad.validate().is_err());
    bad.default_model = "scripted".into();
    bad.models.push(bad.models[0].clone());
    assert!(bad.validate().is_err());
}

#[test]
fn registry_scrubs_keys_and_describes_models() {
    let cfg = CognitionConfig {
        models: vec![ModelSpec {
            id: "claude".into(),
            provider: Provider::Anthropic,
            model: "claude-haiku-4-5".into(),
            api_key_env: Some("SRISHTI_TEST_KEY".into()),
            base_url: None,
            max_output_tokens: 300,
            temperature: 0.7,
            reasoning: None,
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        }],
        ..Default::default()
    };
    let reg = Registry::with_env(&cfg, |_| Some("sk-test-0123456789".into()));
    assert_eq!(
        reg.scrub("401 for key sk-test-0123456789, again sk-test-0123456789"),
        "401 for key [redacted], again [redacted]"
    );
    let (p, m) = reg.describe("claude").unwrap();
    assert_eq!((p.as_str(), m), ("anthropic", "claude-haiku-4-5"));
    assert_eq!(reg.describe("scripted").unwrap().1, "rules");
}

#[tokio::test]
async fn traced_thinking_keeps_prompts_and_reply() {
    let reg = Registry::new(&CognitionConfig::default());
    let (id, backend) = reg.resolve(None).unwrap();
    let r = request(Trigger::Reconsider);
    let (out, t) = srishti_cognition::think_traced(
        backend.as_ref(),
        id,
        &r,
        Duration::from_secs(5),
        timeout(),
    )
    .await;
    assert!(out.result.is_ok());
    assert!(t.failure.is_none());
    assert_eq!(t.user, prompt::user_prompt(&r));
    assert_eq!(t.system, prompt::system_prompt());
    assert!(t.reply.unwrap().contains("\"goal\""));
}

/// A minimal OpenAI-compatible server, to prove the Rig path end to end without a network.
async fn fake_openai(reply: &'static str, delay: Duration) -> String {
    let doc = completion_doc(
        serde_json::json!({"role": "assistant", "content": reply}),
        "stop",
    );
    fake_server(vec![doc], delay).await.0
}

/// A Chat Completions response document with `message` and `finish_reason`.
fn completion_doc(message: serde_json::Value, finish: &str) -> serde_json::Value {
    serde_json::json!({
        "id": "gen-1",
        "object": "chat.completion",
        "created": 1,
        "model": "fake",
        "choices": [{"index": 0, "message": message, "finish_reason": finish}],
        "usage": {"prompt_tokens": 120, "completion_tokens": 30, "total_tokens": 150}
    })
}

type Seen = std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>;

/// Serves `docs` in order (the last one repeats) and records each request body.
async fn fake_server(docs: Vec<serde_json::Value>, delay: Duration) -> (String, Seen) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Seen = Default::default();
    let log = seen.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let log = log.clone();
            let docs = docs.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let body_at = loop {
                    let n = sock.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&buf);
                    if let Some(h) = text.find("\r\n\r\n") {
                        let len = text[..h]
                            .lines()
                            .find_map(|l| {
                                let l = l.to_ascii_lowercase();
                                l.strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if buf.len() >= h + 4 + len {
                            break h + 4;
                        }
                    }
                };
                let req: serde_json::Value =
                    serde_json::from_slice(&buf[body_at..]).unwrap_or_default();
                let n = {
                    let mut l = log.lock().unwrap();
                    l.push(req);
                    l.len()
                };
                tokio::time::sleep(delay).await;
                let body = docs[(n - 1).min(docs.len() - 1)].to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            });
        }
    });
    (format!("http://{addr}/v1"), seen)
}

fn openai_cfg(base: String) -> CognitionConfig {
    CognitionConfig {
        default_model: "local".into(),
        models: vec![ModelSpec {
            id: "local".into(),
            provider: Provider::Openai,
            model: "fake".into(),
            api_key_env: Some("FAKE_KEY".into()),
            base_url: Some(base),
            max_output_tokens: 200,
            temperature: 0.5,
            reasoning: None,
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn rig_backend_round_trip_through_openai_compatible_server() {
    let base = fake_openai(
        r#"{"goal":"teach_others","target":2,"explanation":"Bodhi watches me work; I will show him."}"#,
        Duration::ZERO,
    )
    .await;
    let reg = Registry::with_env(&openai_cfg(base), |_| Some("k".into()));
    let (id, backend) = reg.resolve(None).unwrap();
    assert_eq!(id, "local");
    let out = think(
        backend.as_ref(),
        id,
        &request(Trigger::Discovered),
        Duration::from_secs(5),
        timeout(),
    )
    .await;
    let p = out.result.expect("proposal");
    assert_eq!(
        (p.goal, p.target),
        (GoalKind::TeachOthers, Some(EntityId(2)))
    );
    assert_eq!((out.tokens_in, out.tokens_out), (120, 30));
}

#[tokio::test]
async fn slow_model_times_out_into_a_recorded_failure() {
    let base = fake_openai("{}", Duration::from_secs(10)).await;
    let reg = Registry::with_env(&openai_cfg(base), |_| Some("k".into()));
    let (id, backend) = reg.resolve(None).unwrap();
    let out = think(
        backend.as_ref(),
        id,
        &request(Trigger::Reconsider),
        Duration::from_millis(200),
        tokio::time::sleep(Duration::from_millis(200)),
    )
    .await;
    assert!(out.result.unwrap_err().starts_with("no answer within"));
}

#[tokio::test]
async fn openrouter_uses_its_dialect_and_default_key_variable() {
    let base = fake_openai(
        r#"{"goal":"explore","target":null,"explanation":"The hills call me."}"#,
        Duration::ZERO,
    )
    .await;
    let spec = ModelSpec {
        id: "or-haiku".into(),
        provider: Provider::Openrouter,
        model: "anthropic/claude-haiku-4.5".into(),
        api_key_env: None,
        base_url: Some(base),
        max_output_tokens: 200,
        temperature: 0.5,
        reasoning: None,
        json_mode: None,
        inr_per_million_input: 0.0,
        inr_per_million_output: 0.0,
        fallback_models: Vec::new(),
    };
    let cfg = CognitionConfig {
        default_model: "or-haiku".into(),
        models: vec![spec],
        ..Default::default()
    };
    cfg.validate().unwrap();
    let none = Registry::with_env(&cfg, |_| None);
    assert_eq!(
        none.models()
            .iter()
            .find(|m| m.id == "or-haiku")
            .unwrap()
            .reason
            .as_deref(),
        Some("OPENROUTER_API_KEY is not set")
    );
    let reg = Registry::with_env(&cfg, |k| (k == "OPENROUTER_API_KEY").then(|| "k".into()));
    let (id, backend) = reg.resolve(None).unwrap();
    assert_eq!(id, "or-haiku");
    let out = think(
        backend.as_ref(),
        id,
        &request(Trigger::Reconsider),
        Duration::from_secs(5),
        timeout(),
    )
    .await;
    assert_eq!(out.result.expect("proposal").goal, GoalKind::Explore);
}

#[test]
fn parse_finds_the_object_in_prose_fences_and_think_blocks() {
    let ctx = request(Trigger::Reconsider).context;
    let ok = [
        // Braces in the prose before the answer.
        "I weighed {hunger} and {kin}. My answer: {\"goal\":\"explore\",\"target\":null,\"explanation\":\"The hills call.\"} Done.",
        // Reasoning inline in the content, with a stray object.
        "<think>maybe {\"goal\": \"nonsense\"} or explore?</think>\n{\"goal\":\"explore\",\"explanation\":\"The hills call.\"}",
        // Fence with a language tag, braces inside a string.
        "```json\n{\"goal\":\"explore\",\"explanation\":\"I go {far} away.\"}\n```",
        // Fence without a tag.
        "```\n{\"goal\":\"explore\",\"explanation\":\"Off I go.\"}\n```",
    ];
    for text in ok {
        let p = prompt::parse_proposal(text, &ctx).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(p.goal, GoalKind::Explore, "{text}");
    }
    assert_eq!(
        prompt::parse_proposal("  ", &ctx).unwrap_err(),
        "reply was empty"
    );
}

fn openrouter_cfg(base: String, reasoning: Option<&str>) -> CognitionConfig {
    CognitionConfig {
        default_model: "or-free".into(),
        models: vec![ModelSpec {
            id: "or-free".into(),
            provider: Provider::Openrouter,
            model: "meta/some-reasoning-model:free".into(),
            api_key_env: None,
            base_url: Some(base),
            max_output_tokens: 300,
            temperature: 0.7,
            reasoning: reasoning.map(str::to_string),
            json_mode: None,
            inr_per_million_input: 0.0,
            inr_per_million_output: 0.0,
            fallback_models: Vec::new(),
        }],
        ..Default::default()
    }
}

async fn ask(
    docs: Vec<serde_json::Value>,
    reasoning: Option<&str>,
) -> (
    srishti_domain::DeliberationOutcome,
    srishti_cognition::Transcript,
    Vec<serde_json::Value>,
) {
    let (base, seen) = fake_server(docs, Duration::ZERO).await;
    let cfg = openrouter_cfg(base, reasoning);
    cfg.validate().unwrap();
    let reg = Registry::with_env(&cfg, |_| Some("sk-or-test-key".into()));
    let (id, backend) = reg.resolve(None).unwrap();
    let (out, t) = srishti_cognition::think_traced(
        backend.as_ref(),
        id,
        &request(Trigger::Reconsider),
        Duration::from_secs(5),
        timeout(),
    )
    .await;
    let seen = seen.lock().unwrap().clone();
    (out, t, seen)
}

const ANSWER: &str = r#"{"goal":"explore","target":null,"explanation":"The hills call me."}"#;

/// The reported bug: a reasoning model spends the whole budget thinking. The reply text is
/// empty; the audit must still show why, and nothing is retried with the same budget.
#[tokio::test]
async fn openrouter_reasoning_only_reply_cut_by_length_is_explained() {
    let doc = completion_doc(
        serde_json::json!({
            "role": "assistant",
            "content": null,
            "reasoning": "Asha is hungry but curious. Let me weigh exploring against"
        }),
        "length",
    );
    let (out, t, seen) = ask(vec![doc], None).await;
    let err = out.result.unwrap_err();
    assert!(err.contains("spent its output tokens reasoning"), "{err}");
    assert!(err.contains("max_output_tokens"), "{err}");
    assert_eq!(t.failure, Some(srishti_cognition::Failure::Unparsable));
    assert_eq!(t.reply.as_deref(), Some(""));
    assert!(t.reasoning.as_deref().unwrap().contains("Asha is hungry"));
    assert_eq!(t.finish_reason.as_deref(), Some("length"));
    assert!(
        t.raw
            .as_deref()
            .unwrap()
            .contains("\"finish_reason\":\"length\"")
    );
    assert_eq!((t.attempts, seen.len()), (1, 1), "no retry on a length cut");
    // JSON mode is on for OpenRouter by default; the configured cap is sent.
    assert_eq!(seen[0]["response_format"]["type"], "json_object");
    assert_eq!(seen[0]["max_tokens"], 300);
    assert!(seen[0].get("reasoning").is_none());
}

#[tokio::test]
async fn openrouter_answer_in_reasoning_field_is_used_when_content_is_empty() {
    let doc = completion_doc(
        serde_json::json!({"role": "assistant", "content": "", "reasoning": ANSWER}),
        "stop",
    );
    let (out, t, _) = ask(vec![doc], None).await;
    assert_eq!(out.result.expect("proposal").goal, GoalKind::Explore);
    assert!(t.from_reasoning && t.failure.is_none());
}

#[tokio::test]
async fn openrouter_fenced_reply_and_reasoning_content_are_read() {
    let doc = completion_doc(
        serde_json::json!({
            "role": "assistant",
            "content": format!("Here is my choice:\n```json\n{ANSWER}\n```"),
            "reasoning_content": "short thought"
        }),
        "stop",
    );
    let (out, t, _) = ask(vec![doc], Some("low")).await;
    assert_eq!(out.result.expect("proposal").goal, GoalKind::Explore);
    assert_eq!(t.attempts, 1);
    assert_eq!(t.finish_reason.as_deref(), Some("stop"));
    assert!(
        t.raw.is_none(),
        "raw document kept only for unusable replies"
    );
}

#[tokio::test]
async fn openrouter_reasoning_setting_is_sent() {
    let doc = completion_doc(
        serde_json::json!({"role": "assistant", "content": ANSWER}),
        "stop",
    );
    let (_, _, seen) = ask(vec![doc], Some("off")).await;
    assert_eq!(seen[0]["reasoning"]["effort"], "none");
    let doc = completion_doc(
        serde_json::json!({"role": "assistant", "content": ANSWER}),
        "stop",
    );
    let (_, _, seen) = ask(vec![doc], Some("256")).await;
    assert_eq!(seen[0]["reasoning"]["max_tokens"], 256);
}

#[tokio::test]
async fn openrouter_unreadable_reply_is_retried_once_with_a_stricter_prompt() {
    let prose = completion_doc(
        serde_json::json!({"role": "assistant", "content": "I would go exploring the hills."}),
        "stop",
    );
    let good = completion_doc(
        serde_json::json!({"role": "assistant", "content": ANSWER}),
        "stop",
    );
    let (out, t, seen) = ask(vec![prose.clone(), good], None).await;
    assert_eq!(out.result.expect("proposal").goal, GoalKind::Explore);
    assert_eq!((t.attempts, seen.len()), (2, 2));
    assert_eq!(
        t.first_reply.as_deref(),
        Some("I would go exploring the hills.")
    );
    assert!(
        t.user
            .contains("could not be used (reply had no JSON object)")
    );
    assert_eq!(
        (out.tokens_in, out.tokens_out),
        (240, 60),
        "both attempts counted"
    );
    let last = seen[1]["messages"].to_string();
    assert!(last.contains("could not be used"), "{last}");

    // Two unreadable replies: one retry, then a recorded failure with the raw document.
    let (out, t, seen) = ask(vec![prose], None).await;
    let err = out.result.unwrap_err();
    assert!(err.ends_with("after a retry"), "{err}");
    assert_eq!((t.attempts, seen.len()), (2, 2));
    assert!(t.raw.is_some());
}

#[tokio::test]
async fn openrouter_content_parts_array_is_joined() {
    let doc = completion_doc(
        serde_json::json!({
            "role": "assistant",
            "content": [{"type": "text", "text": "{\"goal\":\"explore\","},
                        {"type": "text", "text": "\"explanation\":\"Off I go.\"}"}]
        }),
        "stop",
    );
    let (out, t, _) = ask(vec![doc], None).await;
    assert!(out.result.is_ok(), "{:?} / {:?}", out.result, t.reply);
}

#[test]
fn registry_rejects_a_bad_reasoning_setting() {
    let mut cfg = openrouter_cfg("http://x".into(), Some("lots"));
    assert!(cfg.validate().unwrap_err().contains("reasoning 'lots'"));
    cfg.models[0].reasoning = None;
    cfg.models[0].max_output_tokens = 40_000;
    assert!(cfg.validate().is_err());
}

#[tokio::test]
async fn openrouter_fallbacks_are_sent_and_the_answering_model_is_reported() {
    let mut doc = completion_doc(
        serde_json::json!({"role": "assistant", "content": ANSWER}),
        "stop",
    );
    doc["model"] = "google/gemma-3-27b-it:free".into();
    let (base, seen) = fake_server(vec![doc], Duration::ZERO).await;
    let mut cfg = openrouter_cfg(base, None);
    cfg.models[0].fallback_models = vec!["google/gemma-3-27b-it:free".into()];
    cfg.validate().unwrap();
    let reg = Registry::with_env(&cfg, |_| Some("sk-or-test-key".into()));
    let (id, backend) = reg.resolve(None).unwrap();
    let (out, t) = srishti_cognition::think_traced(
        backend.as_ref(),
        id,
        &request(Trigger::Reconsider),
        Duration::from_secs(5),
        timeout(),
    )
    .await;
    assert!(out.result.is_ok());
    assert_eq!(t.answered_by.as_deref(), Some("google/gemma-3-27b-it:free"));
    let seen = seen.lock().unwrap().clone();
    assert_eq!(
        seen[0]["models"],
        serde_json::json!([
            "meta/some-reasoning-model:free",
            "google/gemma-3-27b-it:free"
        ])
    );
    assert_eq!(seen[0]["response_format"]["type"], "json_object");
}

#[test]
fn the_fallback_chain_runs_in_order_and_skips_what_cannot_run() {
    let spec = |id: &str, model: &str| {
        ModelSpec {
            api_key_env: Some("KEY".into()),
            base_url: Some("http://127.0.0.1:9/v1".into()),
            ..ModelSpec::openrouter(model)
        }
        .with_id(id)
    };
    let mut cfg = CognitionConfig {
        default_model: "a".into(),
        models: vec![
            spec("a", "x/a:free"),
            spec("b", "x/b:free"),
            spec("c", "x/c"),
        ],
        fallback: vec!["b".into(), "a".into(), "c".into(), "scripted".into()],
        max_attempts: 3,
        ..Default::default()
    };
    cfg.models[2].inr_per_million_output = 400.0;
    cfg.validate().unwrap();
    let reg = Registry::with_env(&cfg, |_| Some("k-123456789".into()));
    let ids = |c: Vec<(String, _)>| c.into_iter().map(|(i, _)| i).collect::<Vec<_>>();
    assert_eq!(ids(reg.chain(None, |_| true)), ["a", "b", "c"]);
    assert_eq!(ids(reg.chain(Some("c"), |_| true)), ["c", "b", "a"]);
    // Over the spend cap, priced models drop out and the free ones carry on.
    assert_eq!(
        ids(reg.chain(None, |s| !s.is_paid())),
        ["a", "b", "scripted"]
    );
    assert!((cfg.models[2].cost_inr(1000, 1000) - 0.4).abs() < 1e-9);
    assert_eq!(
        srishti_cognition::openrouter_id("meta-llama/llama-3.3-70b-instruct:free"),
        "or.meta-llama.llama-3.3-70b-instruct.free"
    );
    cfg.fallback.push("missing".into());
    assert!(cfg.validate().is_err());
}
