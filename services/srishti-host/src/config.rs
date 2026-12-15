//! Host configuration: TOML file plus environment overrides for secrets and deployment.

use std::net::SocketAddr;
use std::path::Path;

use anyhow::{Context, bail};
use serde::Deserialize;
use srishti_cognition::{CognitionConfig, ModelSpec, Provider};
use srishti_persistence::{Backend, DatabaseConfig};

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HostConfig {
    pub database: DatabaseConfig,
    pub server: ServerConfig,
    pub runtime: RuntimeConfig,
    /// Deliberation models and limits. Keys come from the environment variables it names.
    pub cognition: CognitionConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub bind: SocketAddr,
    /// Never put the token in the file for shared deployments; use `SRISHTI_ADMIN_TOKEN`.
    #[serde(skip)]
    pub admin_token: Option<String>,
    /// Directory with the built browser observer (`apps/web/dist`). Served at `/` when set.
    pub web_dir: Option<std::path::PathBuf>,
    /// URL prefix for the API and observer, e.g. `/live` behind a shared domain. Empty = `/`.
    pub base_path: String,
    /// Directory with a static landing page served at `/` when `base_path` is set.
    pub site_dir: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuntimeConfig {
    /// Logical ticks per real second at speed multiplier 1.0.
    pub base_ticks_per_second: f64,
    pub checkpoint_every_ticks: u64,
    pub checkpoint_every_secs: u64,
    pub keep_snapshots: u32,
    /// Pause the world when checkpoints have failed for this long, bounding unsaved progress.
    pub max_degraded_secs: u64,
    /// Observer frame rate. Independent of the tick rate.
    pub publish_hz: f64,
    pub lease_ttl_secs: u64,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            database: DatabaseConfig {
                backend: Backend::Sqlite,
                url: "sqlite://./data/srishti.db".into(),
                max_connections: 5,
            },
            server: ServerConfig::default(),
            runtime: RuntimeConfig::default(),
            cognition: Default::default(),
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 8080)),
            admin_token: None,
            web_dir: None,
            base_path: String::new(),
            site_dir: None,
        }
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            base_ticks_per_second: 1.0,
            checkpoint_every_ticks: 300,
            checkpoint_every_secs: 30,
            keep_snapshots: 5,
            max_degraded_secs: 120,
            publish_hz: 4.0,
            lease_ttl_secs: 30,
        }
    }
}

/// `"live"`, `"/live"` and `"/live/"` all become `"/live"`; `""` and `"/"` mean the root.
fn normalize_base_path(v: &str) -> anyhow::Result<String> {
    let trimmed = v.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let ok = trimmed.split('/').all(|seg| {
        !seg.is_empty()
            && seg != "."
            && seg != ".."
            && seg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    });
    if !ok {
        bail!("server.base_path must look like /live (letters, digits, - _ . and /), got {v:?}");
    }
    Ok(format!("/{trimmed}"))
}

fn list(v: &str) -> Vec<String> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// `SRISHTI_OPENROUTER_MODELS`: OpenRouter model names, in order of preference. Each one not
/// already in the registry is added (free unless priced in config, key from
/// `OPENROUTER_API_KEY`). Unless the config already names a fallback list, they become it;
/// and when the default is still the offline mind and no default was given by env, the first
/// one becomes the default.
fn add_openrouter_models(c: &mut CognitionConfig, names: &str, may_set_default: bool) {
    let names = list(names);
    let mut ids = Vec::new();
    for name in &names {
        let id = match c
            .models
            .iter()
            .find(|m| m.provider == Provider::Openrouter && m.model == *name)
        {
            Some(m) => m.id.clone(),
            None => {
                let spec = ModelSpec::openrouter(name);
                let id = spec.id.clone();
                if !c.models.iter().any(|m| m.id == id) {
                    c.models.push(spec);
                }
                id
            }
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if c.fallback.is_empty() {
        c.fallback = ids.clone();
    }
    if may_set_default
        && c.default_model == "scripted"
        && let Some(first) = ids.first()
    {
        c.default_model = first.clone();
    }
}

impl HostConfig {
    /// Load from `path` if it exists, otherwise defaults; then apply environment overrides.
    pub fn load(path: Option<&Path>) -> anyhow::Result<Self> {
        let mut cfg = match path {
            Some(p) => {
                let text = std::fs::read_to_string(p)
                    .with_context(|| format!("reading {}", p.display()))?;
                toml::from_str(&text).with_context(|| format!("parsing {}", p.display()))?
            }
            None => HostConfig::default(),
        };
        if let Ok(v) = std::env::var("SRISHTI_DATABASE_BACKEND") {
            cfg.database.backend = v.parse()?;
        }
        if let Ok(v) = std::env::var("SRISHTI_DATABASE_URL") {
            cfg.database.url = v;
        }
        if let Ok(v) = std::env::var("SRISHTI_BIND") {
            cfg.server.bind = v.parse().context("SRISHTI_BIND")?;
        }
        if let Ok(v) = std::env::var("SRISHTI_WEB_DIR") {
            cfg.server.web_dir =
                Some(v.into()).filter(|p: &std::path::PathBuf| !p.as_os_str().is_empty());
        }
        if let Ok(v) = std::env::var("SRISHTI_BASE_PATH") {
            cfg.server.base_path = v;
        }
        if let Ok(v) = std::env::var("SRISHTI_SITE_DIR") {
            cfg.server.site_dir =
                Some(v.into()).filter(|p: &std::path::PathBuf| !p.as_os_str().is_empty());
        }
        cfg.server.base_path = normalize_base_path(&cfg.server.base_path)?;
        if let Ok(v) = std::env::var("SRISHTI_COGNITION_ENABLED") {
            cfg.cognition.enabled = v.parse().context("SRISHTI_COGNITION_ENABLED")?;
        }
        let default_from_env = std::env::var("SRISHTI_COGNITION_DEFAULT_MODEL").ok();
        if let Some(v) = &default_from_env {
            cfg.cognition.default_model = v.clone();
        }
        if let Ok(v) = std::env::var("SRISHTI_LLM_MONTHLY_CAP_INR") {
            cfg.cognition.monthly_cap_inr =
                v.trim().parse().context("SRISHTI_LLM_MONTHLY_CAP_INR")?;
        }
        if let Ok(v) = std::env::var("SRISHTI_OPENROUTER_MODELS") {
            add_openrouter_models(&mut cfg.cognition, &v, default_from_env.is_none());
        }
        if let Ok(v) = std::env::var("SRISHTI_COGNITION_FALLBACK") {
            cfg.cognition.fallback = list(&v);
        }
        cfg.server.admin_token = std::env::var("SRISHTI_ADMIN_TOKEN")
            .ok()
            .filter(|t| !t.is_empty());
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let r = &self.runtime;
        if !(r.base_ticks_per_second > 0.0 && r.base_ticks_per_second <= 10_000.0) {
            bail!("runtime.base_ticks_per_second must be in (0, 10000]");
        }
        if !(r.publish_hz > 0.0 && r.publish_hz <= 60.0) {
            bail!("runtime.publish_hz must be in (0, 60]");
        }
        if r.checkpoint_every_ticks == 0 || r.checkpoint_every_secs == 0 || r.lease_ttl_secs < 3 {
            bail!("checkpoint intervals must be positive and lease_ttl_secs at least 3");
        }
        self.cognition.validate().map_err(|e| anyhow::anyhow!(e))?;
        Ok(())
    }

    /// Checks that only matter when serving the API (`run`), not for offline commands.
    pub fn validate_serving(&self) -> anyhow::Result<()> {
        if self.server.admin_token.is_none() && !self.server.bind.ip().is_loopback() {
            bail!(
                "SRISHTI_ADMIN_TOKEN must be set when binding to a non-loopback address ({})",
                self.server.bind
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base_path_is_normalized() {
        use super::normalize_base_path as n;
        assert_eq!(n("").unwrap(), "");
        assert_eq!(n("/").unwrap(), "");
        assert_eq!(n("live").unwrap(), "/live");
        assert_eq!(n("/live/").unwrap(), "/live");
        assert_eq!(n("/a/b-c").unwrap(), "/a/b-c");
        assert!(n("/../x").is_err());
        assert!(n("/a//b").is_err());
        assert!(n("/a b").is_err());
    }

    use super::*;

    #[test]
    fn example_config_parses_with_and_without_models() {
        let text = include_str!("../../../srishti.example.toml");
        let cfg: HostConfig = toml::from_str(text).unwrap();
        cfg.validate().unwrap();
        assert_eq!(cfg.cognition.default_model, "scripted");
        let uncommented: String = text
            .lines()
            .map(|l| {
                l.strip_prefix("# ")
                    .filter(|r| r.starts_with('[') || r.contains(" = "))
                    .unwrap_or(l)
            })
            .collect::<Vec<_>>()
            .join("\n");
        let cfg: HostConfig = toml::from_str(&uncommented).unwrap();
        cfg.validate().unwrap();
        assert_eq!(cfg.cognition.models.len(), 4);
        assert!(cfg.server.web_dir.is_some());
    }

    #[test]
    fn openrouter_models_from_env_become_the_fallback_chain() {
        let mut c = CognitionConfig::default();
        add_openrouter_models(
            &mut c,
            " meta-llama/llama-3.3-70b-instruct:free, qwen/qwen3-32b:free ,,",
            true,
        );
        assert_eq!(
            c.fallback,
            [
                "or.meta-llama.llama-3.3-70b-instruct.free",
                "or.qwen.qwen3-32b.free"
            ]
        );
        assert_eq!(c.default_model, "or.meta-llama.llama-3.3-70b-instruct.free");
        assert_eq!(c.models.len(), 2);
        c.validate().unwrap();

        // A model already in the config keeps its id and settings; a set fallback list and
        // default are left alone.
        let mut c = CognitionConfig {
            default_model: "scripted".into(),
            fallback: vec!["scripted".into()],
            models: vec![ModelSpec::openrouter("qwen/qwen3-32b:free").with_id("qwen")],
            ..Default::default()
        };
        add_openrouter_models(&mut c, "qwen/qwen3-32b:free", false);
        assert_eq!(c.models.len(), 1);
        assert_eq!(c.fallback, ["scripted"]);
        assert_eq!(c.default_model, "scripted");
    }
}
