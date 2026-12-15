use crate::agent::AgentClient;
use crate::error::AppError;
use crate::hex::client::HexClient;
use crate::live::{self, LiveUpdate};
use crate::session;
use familiar_desktop::Desktop;
use familiar_i18n::{Key, tr, trf};
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn run(
    seconds: Option<u64>,
    no_agent: bool,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let config = session::load_config()?;
    let lang = session::lang_for(&config);
    let hex = HexClient::from_config(&config.hex)?;
    let stop = Arc::new(AtomicBool::new(false));
    let interrupt_flag = Arc::clone(&stop);
    ctrlc::set_handler(move || interrupt_flag.store(true, Ordering::SeqCst)).map_err(|error| {
        AppError::Protocol(format!("could not install Ctrl+C handler: {error}"))
    })?;
    writeln!(output, "{}", tr(lang, Key::ListeningPrompt))?;
    output.flush()?;
    let text = live::record(&hex, &stop, seconds, |update| {
        write_update(lang, output, update)
    })?;
    if text.is_empty() {
        writeln!(output, "{}", tr(lang, Key::NoTextLine))?;
        return Ok(());
    }
    writeln!(
        output,
        "{}",
        trf(lang, Key::TranscriptPrefix, &[("text", &text)])
    )?;
    if no_agent {
        return Ok(());
    }
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop, lang);
    session::run_with_agent_and_desktop(&text, &agent, &desktop, lang, input, output)
}

fn write_update(
    lang: familiar_i18n::Lang,
    output: &mut dyn Write,
    update: LiveUpdate,
) -> Result<(), AppError> {
    match update {
        LiveUpdate::Partial(text) => {
            writeln!(
                output,
                "{}",
                trf(lang, Key::PartialPrefix, &[("text", &text)])
            )?;
        }
        LiveUpdate::Segment(text) => {
            writeln!(
                output,
                "{}",
                trf(lang, Key::SegmentPrefix, &[("text", &text)])
            )?;
        }
    }
    Ok(())
}
