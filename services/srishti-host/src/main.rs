use std::path::PathBuf;

use clap::{Parser, Subcommand};
use srishti_domain::WorldConfig;
use srishti_host::config::HostConfig;

/// Srishti host: runs a persistent world headlessly and serves the observer API.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Path to srishti.toml. When omitted, ./srishti.toml is used if it exists, else defaults.
    #[arg(short, long, env = "SRISHTI_CONFIG", global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create the database (if needed) and a new world.
    Init {
        #[arg(long, default_value = "Valley")]
        name: String,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long)]
        world_id: Option<String>,
        #[arg(long, default_value_t = 10)]
        humans: u32,
        #[arg(long, default_value_t = 96)]
        width: u32,
        #[arg(long, default_value_t = 96)]
        height: u32,
        /// Logical ticks per simulated day (1440 = one tick per simulated minute).
        #[arg(long, default_value_t = 1440)]
        ticks_per_day: u32,
        /// Do nothing when the database already holds a world (for container init steps).
        #[arg(long)]
        if_empty: bool,
    },
    /// Run the world continuously until SIGINT/SIGTERM. Never creates a database.
    Run {
        #[arg(long)]
        world: Option<String>,
    },
    /// Advance a world headlessly by N ticks at maximum speed, checkpoint and exit.
    Advance {
        #[arg(long)]
        world: Option<String>,
        #[arg(long)]
        ticks: u64,
    },
    /// List worlds in the configured database.
    Worlds,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        // Logs go to stderr so `init` and `worlds` output on stdout stays scriptable.
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let config_path = cli.config.clone().or_else(|| {
        let local = PathBuf::from("srishti.toml");
        local.is_file().then_some(local)
    });
    let mut cfg = HostConfig::load(config_path.as_deref())?;
    if cfg.server.web_dir.is_none() {
        cfg.server.web_dir = bundled_web_dir();
    }
    match &config_path {
        Some(p) => tracing::info!(
            file = %std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()).display(),
            backend = cfg.database.backend.as_str(),
            models = cfg.cognition.models.len(),
            "configuration loaded"
        ),
        None => tracing::warn!(
            cwd = %std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(),
            "no srishti.toml in the working directory and no --config or SRISHTI_CONFIG; \
             using built-in defaults (only the scripted mind)"
        ),
    }

    match cli.command {
        Cmd::Init {
            name,
            seed,
            world_id,
            humans,
            width,
            height,
            ticks_per_day,
            if_empty,
        } => {
            if if_empty
                && let Ok(worlds) = srishti_host::list_worlds(&cfg).await
                && let Some(w) = worlds.first()
            {
                tracing::info!(world = %w.id, name = %w.name, tick = w.runtime.tick, "a world already exists; not creating another");
                return Ok(());
            }
            // Limits and animals grow with the founders; ten founders give the defaults.
            let max_humans = (humans * 2).clamp(200, 4000);
            let world = WorldConfig {
                name,
                seed,
                humans,
                width,
                height,
                ticks_per_day,
                max_humans,
                animals_min: humans.clamp(10, 1000),
                animals_max: (humans * 2).clamp(20, 1000),
                max_animals: (humans * 4).clamp(80, 5000 - max_humans),
                ..Default::default()
            };
            let record = srishti_host::init_world(&cfg, world, world_id).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "world_id": record.id,
                    "name": record.name,
                    "seed": record.seed,
                    "backend": cfg.database.backend.as_str(),
                }))?
            );
        }
        Cmd::Run { world } => {
            let host = srishti_host::start(&cfg, world.as_deref()).await?;
            shutdown_signal().await;
            tracing::info!("shutdown requested");
            host.stop().await?;
        }
        Cmd::Advance { world, ticks } => {
            let tick = srishti_host::advance(&cfg, world.as_deref(), ticks).await?;
            println!("{tick}");
        }
        Cmd::Worlds => {
            for w in srishti_host::list_worlds(&cfg).await? {
                println!(
                    "{}\t{}\tseed={}\ttick={}\tpaused={}\tspeed={}{}",
                    w.id,
                    w.name,
                    w.seed,
                    w.runtime.tick,
                    w.runtime.paused,
                    w.runtime.speed,
                    w.lease_owner
                        .map(|o| format!("\towner={o}"))
                        .unwrap_or_default()
                );
            }
        }
    }
    Ok(())
}

/// Release archives ship the built observer in `web/` next to the executable; serve it when
/// neither the config nor `SRISHTI_WEB_DIR` names another directory.
fn bundled_web_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let dir = exe.parent()?.join("web");
    dir.join("index.html").is_file().then_some(dir)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}
