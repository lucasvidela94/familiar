use crate::AppError;
use crate::config::Config;
use crate::hex::discovery::Discovery;
use crate::listen;
use crate::session;
use clap::{Parser, Subcommand};
use familiar_core::{Action, ActionId, RiskTier, preview, tier};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "familiar",
    version,
    about = "Compañero de voz personal sobre Hex"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Doctor,
    Config,
    Preview {
        action: String,
    },
    Run {
        text: Option<String>,
        #[arg(long, value_name = "ARCHIVO")]
        wav: Option<PathBuf>,
    },
    Transcribe {
        wav: PathBuf,
    },
    Listen {
        #[arg(long)]
        seconds: Option<u64>,
        #[arg(long)]
        no_agent: bool,
    },
}

pub fn run_with_io(
    cli: Cli,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    match cli.command {
        Command::Doctor => output.write_all(doctor()?.as_bytes())?,
        Command::Config => output.write_all(show_config()?.as_bytes())?,
        Command::Preview { action } => output.write_all(show_preview(&action)?.as_bytes())?,
        Command::Run { text, wav } => match (text, wav) {
            (Some(text), None) => session::run(&text, input, output)?,
            (None, Some(wav)) => session::run_wav(&wav, input, output)?,
            _ => {
                return Err(AppError::Protocol(
                    "usá familiar run \"texto\" o familiar run --wav archivo.wav".to_owned(),
                ));
            }
        },
        Command::Transcribe { wav } => session::transcribe(&wav, output)?,
        Command::Listen { seconds, no_agent } => {
            listen::run(seconds, no_agent, input, output)?;
        }
    }
    Ok(())
}

fn doctor() -> Result<String, AppError> {
    let config_path = Config::default_path()?;
    let exists = config_path.exists();
    let config = Config::load_or_default(&config_path)?;
    let mut lines = vec![
        format!(
            "config: {} ({})",
            config_path.display(),
            if exists { "encontrada" } else { "defaults" }
        ),
        format!(
            "agent: {} model={}",
            config.agent.base_url, config.agent.model
        ),
        format!("api key env: {}", config.agent.api_key_env),
    ];
    let hex_result = match &config.hex.data_dir {
        Some(dir) => Discovery::load_from_dir(Path::new(dir)),
        None => Discovery::load_default(),
    };
    match hex_result {
        Ok(discovery) => lines.push(format!(
            "hex: {} apiVersion={} pid={:?}",
            discovery.base_url(),
            discovery.api_version,
            discovery.pid
        )),
        Err(error) => lines.push(format!("hex: no disponible ({error})")),
    }
    Ok(lines.join("\n") + "\n")
}

fn show_config() -> Result<String, AppError> {
    let config_path = Config::default_path()?;
    let config = Config::load_or_default(&config_path)?;
    Ok(toml::to_string_pretty(&config)?)
}

fn show_preview(action_json: &str) -> Result<String, AppError> {
    let action: Action = serde_json::from_str(action_json)?;
    let action_id = ActionId::of(&action)?;
    let action_tier = match tier(&action) {
        RiskTier::ReadOnly => "read_only",
        RiskTier::Reversible => "reversible",
        RiskTier::HighImpact => "high_impact",
    };
    Ok(format!(
        "preview: {}\ntier: {action_tier}\nid: {action_id}\n",
        preview(&action)
    ))
}
