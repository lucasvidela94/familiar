use crate::AppError;
use crate::config::Config;
use crate::hex::discovery::Discovery;
use crate::hud;
use crate::ipc::{self, Request};
use crate::listen;
use crate::session;
use clap::{Parser, Subcommand, ValueEnum};
use familiar_core::{Action, ActionId, RiskTier, preview, tier};
use familiar_i18n::{Key, tr, trf};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "familiar",
    version,
    about = "Personal voice companion over Hex"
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
        #[arg(long, value_name = "FILE")]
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
    Hud,
    Ptt {
        #[arg(value_enum)]
        action: PttAction,
    },
    Confirm,
    Reject,
    Cancel,
    Status,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PttAction {
    Start,
    Stop,
    Toggle,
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
                let lang = session::current_lang()?;
                return Err(AppError::Protocol(tr(lang, Key::CliUseRun).to_owned()));
            }
        },
        Command::Transcribe { wav } => session::transcribe(&wav, output)?,
        Command::Listen { seconds, no_agent } => {
            listen::run(seconds, no_agent, input, output)?;
        }
        Command::Hud => hud::run()?,
        Command::Ptt { action } => {
            let request = match action {
                PttAction::Start => Request::PttStart,
                PttAction::Stop => Request::PttStop,
                PttAction::Toggle => Request::PttToggle,
            };
            send_ipc(request, output)?;
        }
        Command::Confirm => send_ipc(Request::Confirm, output)?,
        Command::Reject => send_ipc(Request::Reject, output)?,
        Command::Cancel => send_ipc(Request::Cancel, output)?,
        Command::Status => send_ipc(Request::Status, output)?,
    }
    Ok(())
}

fn send_ipc(request: Request, output: &mut dyn Write) -> Result<(), AppError> {
    let response = ipc::send_request(&ipc::default_endpoint_path(), request)?;
    writeln!(output, "{}", response.render())?;
    Ok(())
}

fn doctor() -> Result<String, AppError> {
    let config_path = Config::default_path()?;
    let exists = config_path.exists();
    let config = Config::load_or_default(&config_path)?;
    let lang = session::lang_for(&config);
    let status = if exists {
        tr(lang, Key::DoctorFound)
    } else {
        tr(lang, Key::DoctorDefaults)
    };
    let mut lines = vec![
        trf(
            lang,
            Key::DoctorConfig,
            &[
                ("path", &config_path.display().to_string()),
                ("status", status),
            ],
        ),
        trf(
            lang,
            Key::DoctorAgent,
            &[
                ("base_url", &config.agent.base_url),
                ("model", &config.agent.model),
            ],
        ),
        trf(
            lang,
            Key::DoctorApiKeyEnv,
            &[("env", &config.agent.api_key_env)],
        ),
    ];
    let hex_result = match &config.hex.data_dir {
        Some(dir) => Discovery::load_from_dir(Path::new(dir)),
        None => Discovery::load_default(),
    };
    match hex_result {
        Ok(discovery) => {
            let pid = match discovery.pid {
                Some(value) => value.to_string(),
                None => "none".to_owned(),
            };
            lines.push(trf(
                lang,
                Key::DoctorHex,
                &[
                    ("url", &discovery.base_url()),
                    ("version", &discovery.api_version),
                    ("pid", &pid),
                ],
            ));
        }
        Err(error) => lines.push(trf(
            lang,
            Key::DoctorHexUnavailable,
            &[("error", &error.to_string())],
        )),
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
    let config = session::load_config()?;
    let lang = session::lang_for(&config);
    let action_tier = match tier(&action) {
        RiskTier::ReadOnly => "read_only",
        RiskTier::Reversible => "reversible",
        RiskTier::HighImpact => "high_impact",
    };
    Ok(format!(
        "preview: {}\ntier: {action_tier}\nid: {action_id}\n",
        preview(lang, &action)
    ))
}
