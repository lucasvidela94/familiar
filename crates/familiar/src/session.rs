use crate::agent::AgentClient;
use crate::clock;
use crate::config::Config;
use crate::error::AppError;
use crate::hex::client::HexClient;
use familiar_core::{Effect, Event, RiskTier, SessionMachine, TurnId};
use familiar_desktop::{Desktop, DesktopConfig, Outcome};
use familiar_i18n::{Key, Lang, tr, trf};
use std::io::{BufRead, Write};
use std::path::Path;

pub fn run(prompt: &str, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<(), AppError> {
    let config = load_config()?;
    let lang = lang_for(&config);
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop, lang);
    run_with_agent_and_desktop(prompt, &agent, &desktop, lang, input, output)
}

pub fn run_wav(
    path: &Path,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let config = load_config()?;
    let lang = lang_for(&config);
    let transcript = HexClient::from_config(&config.hex)?.transcribe_wav(path)?;
    let text = transcript.text.trim();
    if text.is_empty() {
        return Err(AppError::Protocol(tr(lang, Key::HexNoText).to_owned()));
    }
    writeln!(
        output,
        "{}",
        trf(lang, Key::TranscriptPrefix, &[("text", text)])
    )?;
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop, lang);
    run_with_agent_and_desktop(text, &agent, &desktop, lang, input, output)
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

pub(crate) fn lang_for(config: &Config) -> Lang {
    Lang::resolve(config.language.as_deref())
}

pub(crate) fn current_lang() -> Result<Lang, AppError> {
    Ok(lang_for(&load_config()?))
}

pub fn run_with_agent(
    prompt: &str,
    agent: &AgentClient,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let desktop = Desktop::new(DesktopConfig::default(), Lang::En);
    run_with_agent_and_desktop(prompt, agent, &desktop, Lang::En, input, output)
}

pub fn run_with_agent_and_desktop(
    prompt: &str,
    agent: &AgentClient,
    desktop: &Desktop,
    lang: Lang,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let mut machine = SessionMachine::with_lang(lang);
    let effects = machine.apply(Event::SubmitText {
        text: prompt.to_owned(),
    });
    let turn = request_turn(lang, &effects)?;
    let action = agent.propose(prompt)?;
    let effects = machine.apply(Event::PlanReady {
        turn,
        action,
        now_ms: clock::now_ms(),
    });
    process_effects(&mut machine, effects, desktop, lang, input, output)
}

fn request_turn(lang: Lang, effects: &[Effect]) -> Result<TurnId, AppError> {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::RequestPlan { turn, .. } => Some(*turn),
            _ => None,
        })
        .ok_or_else(|| AppError::Protocol(tr(lang, Key::MachineNoPlan).to_owned()))
}

fn process_effects(
    machine: &mut SessionMachine,
    effects: Vec<Effect>,
    desktop: &Desktop,
    lang: Lang,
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
                write_confirmation(lang, output, &rendered, tier, expires_at_ms)?;
                let event = match read_choice(lang, input, output)? {
                    Choice::Confirm => Event::Confirm {
                        turn,
                        action_id,
                        now_ms: clock::now_ms(),
                    },
                    Choice::Reject => Event::Reject { turn, action_id },
                    Choice::Cancel => Event::Cancel,
                };
                let next = machine.apply(event);
                process_effects(machine, next, desktop, lang, input, output)?;
                return Ok(());
            }
            Effect::Execute {
                turn,
                action,
                authorization,
            } => {
                let who = match authorization {
                    familiar_core::Authorization::Policy => tr(lang, Key::AuthPolicy),
                    familiar_core::Authorization::User(_) => tr(lang, Key::AuthUser),
                };
                let outcome = desktop.execute(turn, &action, &authorization, clock::now_ms())?;
                match outcome {
                    Outcome::DryRun { summary } => {
                        writeln!(
                            output,
                            "{}",
                            trf(
                                lang,
                                Key::DryRunWith,
                                &[("who", who), ("summary", &summary)]
                            )
                        )?;
                    }
                    Outcome::Completed { summary } => {
                        writeln!(
                            output,
                            "{}",
                            trf(lang, Key::OkWith, &[("summary", &summary)])
                        )?;
                    }
                }
                let next = machine.apply(Event::ActionFinished { turn });
                process_effects(machine, next, desktop, lang, input, output)?;
                return Ok(());
            }
            Effect::Rejected { .. } => {
                writeln!(output, "{}", tr(lang, Key::ActionRejected))?;
                return Ok(());
            }
            Effect::ConfirmationExpired { .. } => {
                writeln!(output, "{}", tr(lang, Key::ConfirmationExpiredMessage))?;
                return Ok(());
            }
            Effect::ActionFailed { message, .. } => {
                return Err(AppError::Protocol(trf(
                    lang,
                    Key::ActionFailedWithMessage,
                    &[("message", &message)],
                )));
            }
            Effect::CancelWork { .. } | Effect::PauseWork { .. } => {
                writeln!(output, "{}", tr(lang, Key::HudCancelled))?;
                return Ok(());
            }
        }
    }
    Ok(())
}

fn write_confirmation(
    lang: Lang,
    output: &mut dyn Write,
    rendered: &str,
    tier: RiskTier,
    expires_at_ms: u64,
) -> Result<(), AppError> {
    let remaining = expires_at_ms
        .saturating_sub(clock::now_ms())
        .saturating_div(1_000);
    let tier_label = match tier {
        RiskTier::ReadOnly => tr(lang, Key::TierReadOnly),
        RiskTier::Reversible => tr(lang, Key::TierReversible),
        RiskTier::HighImpact => tr(lang, Key::TierHighImpact),
    };
    let seconds = remaining.to_string();
    write!(
        output,
        "{}",
        trf(
            lang,
            Key::ConfirmPrompt,
            &[
                ("preview", rendered),
                ("tier", tier_label),
                ("seconds", &seconds)
            ]
        )
    )?;
    output.flush()?;
    Ok(())
}

enum Choice {
    Confirm,
    Reject,
    Cancel,
}

fn read_choice(
    lang: Lang,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<Choice, AppError> {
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
                writeln!(output, "{}", tr(lang, Key::InvalidOption))?;
                output.flush()?;
            }
        }
    }
}
