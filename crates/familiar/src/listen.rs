use crate::agent::AgentClient;
use crate::error::AppError;
use crate::hex::client::HexClient;
use crate::live::{self, LiveUpdate};
use crate::session;
use familiar_desktop::Desktop;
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
    let hex = HexClient::from_config(&config.hex)?;
    let stop = Arc::new(AtomicBool::new(false));
    let interrupt_flag = Arc::clone(&stop);
    ctrlc::set_handler(move || interrupt_flag.store(true, Ordering::SeqCst))
        .map_err(|error| AppError::Protocol(format!("no se pudo instalar Ctrl+C: {error}")))?;
    writeln!(output, "Escuchando… Ctrl+C para terminar.")?;
    output.flush()?;
    let text = live::record(&hex, &stop, seconds, |update| write_update(output, update))?;
    if text.is_empty() {
        writeln!(output, "sin texto")?;
        return Ok(());
    }
    writeln!(output, "transcripción: {text}")?;
    if no_agent {
        return Ok(());
    }
    let agent = AgentClient::from_config(&config.agent)?;
    let desktop = Desktop::new(config.desktop);
    session::run_with_agent_and_desktop(&text, &agent, &desktop, input, output)
}

fn write_update(output: &mut dyn Write, update: LiveUpdate) -> Result<(), AppError> {
    match update {
        LiveUpdate::Partial(text) => writeln!(output, "… {text}")?,
        LiveUpdate::Segment(text) => writeln!(output, "segmento: {text}")?,
    }
    Ok(())
}
