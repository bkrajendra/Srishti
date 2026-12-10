use std::path::PathBuf;

use clap::{Parser, Subcommand};
use srishti_domain::WorldConfig;
use srishti_host::config::HostConfig;

/// Srishti host: runs a persistent world headlessly and serves the observer API.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Path to srishti.toml. Defaults apply when omitted.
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
        .init();
    let cli = Cli::parse();
    let cfg = HostConfig::load(cli.config.as_deref())?;
    tracing::info!(
        backend = cfg.database.backend.as_str(),
        "configuration loaded"
    );

    match cli.command {
        Cmd::Init {
            name,
            seed,
            world_id,
            humans,
            width,
            height,
            ticks_per_day,
        } => {
            let world = WorldConfig {
                name,
                seed,
                humans,
                width,
                height,
                ticks_per_day,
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
