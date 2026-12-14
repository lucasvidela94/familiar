use crate::agent::AgentClient;
use crate::audio::{Capture, StreamResampler};
use crate::clock;
use crate::error::AppError;
use crate::hex::client::{HexClient, HexError, HexEvents, StreamInfo};
use crate::hex::sse::StreamEvent;
use crate::hex::wav::encode_f32le;
use crate::session;
use familiar_desktop::Desktop;
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::Duration;

const CHUNK_SAMPLES: usize = 1_600;
const HEARTBEAT_MS: u64 = 3_000;

pub fn run(
    seconds: Option<u64>,
    no_agent: bool,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
) -> Result<(), AppError> {
    let config = session::load_config()?;
    let hex = HexClient::from_config(&config.hex)?;
    let stream = hex.create_stream()?;
    let events = hex.open_events(&stream)?;
    let capture = Capture::start()?;
    let stop = Arc::new(AtomicBool::new(false));
    let interrupt_flag = Arc::clone(&stop);
    ctrlc::set_handler(move || interrupt_flag.store(true, Ordering::SeqCst))
        .map_err(|error| AppError::Protocol(format!("no se pudo instalar Ctrl+C: {error}")))?;
    writeln!(output, "Escuchando… Ctrl+C para terminar.")?;
    output.flush()?;
    let mut resampler = StreamResampler::new(capture.sample_rate())?;
    let mut pending: Vec<f32> = Vec::new();
    let start_ms = clock::now_ms();
    let mut last_activity = start_ms;
    while !stop.load(Ordering::SeqCst) {
        if reached_limit(start_ms, seconds) {
            break;
        }
        match capture.receiver().recv_timeout(Duration::from_millis(50)) {
            Ok(chunk) => {
                let samples_16k = resampler.push(&chunk);
                pending.extend(samples_16k);
                push_pending(&hex, &stream, &mut pending, false)?;
                last_activity = clock::now_ms();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        drain_events(&events, output)?;
        let now = clock::now_ms();
        if now.saturating_sub(last_activity) >= HEARTBEAT_MS {
            hex.heartbeat(&stream)?;
            last_activity = now;
        }
    }
    drop(capture);
    push_pending(&hex, &stream, &mut pending, true)?;
    let transcript = hex.finish_stream(&stream)?;
    drain_events(&events, output)?;
    let text = transcript.text.trim();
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
    session::run_with_agent_and_desktop(text, &agent, &desktop, input, output)
}

fn reached_limit(started_ms: u64, seconds: Option<u64>) -> bool {
    seconds.is_some_and(|limit| {
        clock::now_ms().saturating_sub(started_ms) >= limit.saturating_mul(1_000)
    })
}

fn push_pending(
    client: &HexClient,
    stream: &StreamInfo,
    pending: &mut Vec<f32>,
    flush: bool,
) -> Result<(), HexError> {
    while pending.len() >= CHUNK_SAMPLES || (flush && !pending.is_empty()) {
        let take = pending.len().min(CHUNK_SAMPLES);
        let samples: Vec<f32> = pending.drain(..take).collect();
        let bytes = encode_f32le(&samples);
        client.push_audio(stream, &bytes)?;
    }
    Ok(())
}

fn drain_events(events: &HexEvents, output: &mut dyn Write) -> Result<(), AppError> {
    loop {
        match events.try_recv() {
            Ok(Ok(event)) => {
                if print_event(output, event)? {
                    return Ok(());
                }
            }
            Ok(Err(error)) => return Err(error.into()),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => return Ok(()),
        }
    }
}

fn print_event(output: &mut dyn Write, event: StreamEvent) -> Result<bool, AppError> {
    match event {
        StreamEvent::Ready { .. } => Ok(false),
        StreamEvent::Partial {
            stable, tentative, ..
        } => {
            writeln!(output, "… {stable}{tentative}")?;
            Ok(false)
        }
        StreamEvent::Segment { text, .. } => {
            writeln!(output, "segmento: {text}")?;
            Ok(false)
        }
        StreamEvent::Final { .. } | StreamEvent::Cancelled => Ok(true),
        StreamEvent::Error { code, message } => {
            Err(AppError::Protocol(format!("Hex: {code}: {message}")))
        }
    }
}
