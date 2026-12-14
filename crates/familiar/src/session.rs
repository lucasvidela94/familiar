use crate::agent::AgentClient;
use crate::clock;
use crate::config::Config;
use crate::error::AppError;
use crate::hex::client::HexClient;
use familiar_core::{Effect, Event, RiskTier, SessionMachine, TurnId};
use familiar_desktop::{Desktop, DesktopConfig, Outcome};
use std::io::{BufRead, Write};
use std::path::Path;

pub fn run(prompt: &str, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<(), AppError> {
    let config = load_config()?;
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop);
    run_with_agent_and_desktop(prompt, &agent, &desktop, input, output)
}

pub fn run_wav(
    path: &Path,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let config = load_config()?;
    let transcript = HexClient::from_config(&config.hex)?.transcribe_wav(path)?;
    let text = transcript.text.trim();
    if text.is_empty() {
        return Err(AppError::Protocol("Hex no transcribió texto".to_owned()));
    }
    writeln!(output, "transcripción: {text}")?;
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop);
    run_with_agent_and_desktop(text, &agent, &desktop, input, output)
}

pub fn transcribe(path: &Path, output: &mut dyn Write) -> Result<(), AppError> {
    let config = load_config()?;
    let transcript = HexClient::from_config(&config.hex)?.transcribe_wav(path)?;
    writeln!(output, "{}", transcript.text.trim())?;
    Ok(())
}

pub(crate) fn load_config() -> Result<Config, AppError> {
    let config_path = Config::default_path()?;
    Ok(Config::load_or_default(&config_path)?)
}

pub fn run_with_agent(
    prompt: &str,
    agent: &AgentClient,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let desktop = Desktop::new(DesktopConfig::default());
    run_with_agent_and_desktop(prompt, agent, &desktop, input, output)
}

pub fn run_with_agent_and_desktop(
    prompt: &str,
    agent: &AgentClient,
    desktop: &Desktop,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let mut machine = SessionMachine::new();
    let effects = machine.apply(Event::SubmitText {
        text: prompt.to_owned(),
    });
    let turn = request_turn(&effects)?;
    let action = agent.propose(prompt)?;
    let effects = machine.apply(Event::PlanReady {
        turn,
        action,
        now_ms: clock::now_ms(),
    });
    process_effects(&mut machine, effects, desktop, input, output)
}

fn request_turn(effects: &[Effect]) -> Result<TurnId, AppError> {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::RequestPlan { turn, .. } => Some(*turn),
            _ => None,
        })
        .ok_or_else(|| AppError::Protocol("la máquina no pidió un plan".to_owned()))
}

fn process_effects(
    machine: &mut SessionMachine,
    effects: Vec<Effect>,
    desktop: &Desktop,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    for effect in effects {
        match effect {
            Effect::RequestPlan { .. } => {}
            Effect::RequestConfirmation {
                turn,
                action_id,
                tier,
                preview: rendered,
                expires_at_ms,
            } => {
                write_confirmation(output, &rendered, tier, expires_at_ms)?;
                let event = match read_choice(input, output)? {
                    Choice::Confirm => Event::Confirm {
                        turn,
                        action_id,
                        now_ms: clock::now_ms(),
                    },
                    Choice::Reject => Event::Reject { turn, action_id },
                    Choice::Cancel => Event::Cancel,
                };
                let next = machine.apply(event);
                process_effects(machine, next, desktop, input, output)?;
                return Ok(());
            }
            Effect::Execute {
                turn,
                action,
                authorization,
            } => {
                let who = match authorization {
                    familiar_core::Authorization::Policy => "política",
                    familiar_core::Authorization::User(_) => "usuario",
                };
                let outcome = desktop.execute(turn, &action, &authorization, clock::now_ms())?;
                match outcome {
                    Outcome::DryRun { summary } => {
                        writeln!(output, "dry-run [{who}]: {summary}")?;
                    }
                    Outcome::Completed { summary } => {
                        writeln!(output, "ok: {summary}")?;
                    }
                }
                let next = machine.apply(Event::ActionFinished { turn });
                process_effects(machine, next, desktop, input, output)?;
                return Ok(());
            }
            Effect::Rejected { .. } => {
                writeln!(output, "Acción rechazada.")?;
                return Ok(());
            }
            Effect::ConfirmationExpired { .. } => {
                writeln!(output, "La confirmación expiró.")?;
                return Ok(());
            }
            Effect::ActionFailed { message, .. } => {
                return Err(AppError::Protocol(format!("la acción falló: {message}")));
            }
            Effect::CancelWork { .. } | Effect::PauseWork { .. } => {
                writeln!(output, "Cancelado.")?;
                return Ok(());
            }
        }
    }
    Ok(())
}

fn write_confirmation(
    output: &mut dyn Write,
    rendered: &str,
    tier: RiskTier,
    expires_at_ms: u64,
) -> Result<(), AppError> {
    let remaining = expires_at_ms
        .saturating_sub(clock::now_ms())
        .saturating_div(1_000);
    let tier_label = match tier {
        RiskTier::ReadOnly => "solo lectura",
        RiskTier::Reversible => "reversible",
        RiskTier::HighImpact => "alto impacto",
    };
    write!(
        output,
        "\nAcción propuesta: {rendered}\nRiesgo: {tier_label}\nVence en {remaining}s\n[s] confirmar / [n] rechazar / [c] cancelar: "
    )?;
    output.flush()?;
    Ok(())
}

enum Choice {
    Confirm,
    Reject,
    Cancel,
}

fn read_choice(input: &mut dyn BufRead, output: &mut dyn Write) -> Result<Choice, AppError> {
    loop {
        let mut line = String::new();
        let read = input.read_line(&mut line)?;
        if read == 0 {
            return Ok(Choice::Cancel);
        }
        match line.trim().to_lowercase().as_str() {
            "s" | "si" | "sí" | "y" | "yes" => return Ok(Choice::Confirm),
            "n" | "no" => return Ok(Choice::Reject),
            "c" | "cancel" | "cancelar" => return Ok(Choice::Cancel),
            _ => {
                writeln!(output, "Opción inválida: usá s, n o c.")?;
                output.flush()?;
            }
        }
    }
}
