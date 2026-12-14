use crate::audio::{Capture, StreamResampler};
use crate::clock;
use crate::error::AppError;
use crate::hex::client::{HexClient, HexError, HexEvents, StreamInfo};
use crate::hex::sse::StreamEvent;
use crate::hex::wav::encode_f32le;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::Duration;

const CHUNK_SAMPLES: usize = 1_600;
const HEARTBEAT_MS: u64 = 3_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveUpdate {
    Partial(String),
    Segment(String),
}

pub fn record(
    hex: &HexClient,
    stop: &AtomicBool,
    seconds: Option<u64>,
    mut on_update: impl FnMut(LiveUpdate) -> Result<(), AppError>,
) -> Result<String, AppError> {
    let stream = hex.create_stream()?;
    let events = hex.open_events(&stream)?;
    let capture = Capture::start()?;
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
                push_pending(hex, &stream, &mut pending, false)?;
                last_activity = clock::now_ms();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        drain_events(&events, &mut on_update)?;
        let now = clock::now_ms();
        if now.saturating_sub(last_activity) >= HEARTBEAT_MS {
            hex.heartbeat(&stream)?;
            last_activity = now;
        }
    }
    drop(capture);
    push_pending(hex, &stream, &mut pending, true)?;
    let transcript = hex.finish_stream(&stream)?;
    drain_events(&events, &mut on_update)?;
    Ok(transcript.text.trim().to_owned())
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

fn drain_events(
    events: &HexEvents,
    on_update: &mut impl FnMut(LiveUpdate) -> Result<(), AppError>,
) -> Result<(), AppError> {
    loop {
        match events.try_recv() {
            Ok(Ok(event)) => {
                if handle_event(event, on_update)? {
                    return Ok(());
                }
            }
            Ok(Err(error)) => return Err(error.into()),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => return Ok(()),
        }
    }
}

fn handle_event(
    event: StreamEvent,
    on_update: &mut impl FnMut(LiveUpdate) -> Result<(), AppError>,
) -> Result<bool, AppError> {
    match event {
        StreamEvent::Ready { .. } | StreamEvent::Final { .. } | StreamEvent::Cancelled => Ok(
            matches!(event, StreamEvent::Final { .. } | StreamEvent::Cancelled),
        ),
        StreamEvent::Partial {
            stable, tentative, ..
        } => {
            on_update(LiveUpdate::Partial(format!("{stable}{tentative}")))?;
            Ok(false)
        }
        StreamEvent::Segment { text, .. } => {
            on_update(LiveUpdate::Segment(text))?;
            Ok(false)
        }
        StreamEvent::Error { code, message } => {
            Err(AppError::Protocol(format!("Hex: {code}: {message}")))
        }
    }
}
