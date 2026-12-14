use super::discovery::{Discovery, DiscoveryError};
use super::sse::{SegmentData, SseDecoder, StreamEvent};
use super::wav::{WavError, encode_f32le, load_wav_f32};
use crate::config::HexConfig;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;
use thiserror::Error;

const SAMPLE_RATE: u32 = 16_000;
const AUDIO_CHUNK_BYTES: usize = 6_400;

pub struct HexEvents {
    receiver: Receiver<Result<StreamEvent, HexError>>,
}

impl HexEvents {
    pub fn try_recv(&self) -> Result<Result<StreamEvent, HexError>, TryRecvError> {
        self.receiver.try_recv()
    }

    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<Result<StreamEvent, HexError>, RecvTimeoutError> {
        self.receiver.recv_timeout(timeout)
    }
}

#[derive(Debug, Error)]
pub enum HexError {
    #[error("discovery de Hex: {0}")]
    Discovery(#[from] DiscoveryError),
    #[error("WAV: {0}")]
    Wav(#[from] WavError),
    #[error("error de transporte con Hex: {0}")]
    Transport(String),
    #[error("JSON inválido de Hex: {0}")]
    Json(#[from] serde_json::Error),
    #[error("SSE inválido de Hex: {0}")]
    Sse(#[from] super::sse::SseError),
    #[error("protocolo de Hex: {0}")]
    Protocol(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub id: u64,
    pub owner_token: String,
    pub model: String,
    pub language: String,
    pub sample_rate: u32,
    pub sample_format: String,
    pub partials: bool,
    pub lease_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub text: String,
    #[serde(default)]
    pub segments: Vec<SegmentData>,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub processed: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HexClient {
    base_url: String,
    token: String,
}

impl HexClient {
    pub fn from_config(config: &HexConfig) -> Result<Self, HexError> {
        let discovery = match &config.data_dir {
            Some(dir) => Discovery::load_from_dir(Path::new(dir))?,
            None => Discovery::load_default()?,
        };
        Ok(Self::from_discovery(discovery))
    }

    #[must_use]
    pub fn from_discovery(discovery: Discovery) -> Self {
        Self {
            base_url: discovery.base_url(),
            token: discovery.token,
        }
    }

    pub fn create_stream(&self) -> Result<StreamInfo, HexError> {
        let mut response = ureq::post(&self.url("/streams"))
            .header("authorization", &self.bearer())
            .send_json(serde_json::json!({
                "sampleFormat": "f32le",
                "sampleRate": SAMPLE_RATE
            }))
            .map_err(|error| transport(&error))?;
        read_json(&mut response)
    }

    pub fn push_audio(&self, stream: &StreamInfo, audio: &[u8]) -> Result<(), HexError> {
        let path = format!("/streams/{}/audio", stream.id);
        ureq::post(&self.url(&path))
            .header("authorization", &self.bearer())
            .header("x-hex-stream-token", &stream.owner_token)
            .header("content-type", "application/octet-stream")
            .send(audio)
            .map_err(|error| transport(&error))?;
        Ok(())
    }

    pub fn finish_stream(&self, stream: &StreamInfo) -> Result<Transcript, HexError> {
        let path = format!("/streams/{}/finish", stream.id);
        let mut response = ureq::post(&self.url(&path))
            .header("authorization", &self.bearer())
            .header("x-hex-stream-token", &stream.owner_token)
            .send_empty()
            .map_err(|error| transport(&error))?;
        read_json(&mut response)
    }

    pub fn events(&self, stream: &StreamInfo) -> Result<Vec<StreamEvent>, HexError> {
        let events = self.open_events(stream)?;
        let mut collected = Vec::new();
        loop {
            match events.receiver.recv() {
                Ok(Ok(event)) => {
                    let ends = matches!(
                        event,
                        StreamEvent::Final { .. }
                            | StreamEvent::Error { .. }
                            | StreamEvent::Cancelled
                    );
                    collected.push(event);
                    if ends {
                        break;
                    }
                }
                Ok(Err(error)) => return Err(error),
                Err(_) => break,
            }
        }
        Ok(collected)
    }

    pub fn open_events(&self, stream: &StreamInfo) -> Result<HexEvents, HexError> {
        let path = format!("/streams/{}/events", stream.id);
        let mut response = ureq::get(&self.url(&path))
            .header("authorization", &self.bearer())
            .header("x-hex-stream-token", &stream.owner_token)
            .call()
            .map_err(|error| transport(&error))?;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut decoder = SseDecoder::new();
            let mut buffer = [0_u8; 4096];
            let mut reader = response.body_mut().as_reader();
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => match decoder.feed(&buffer[..read]) {
                        Ok(events) => {
                            for event in events {
                                let ends = matches!(
                                    event,
                                    StreamEvent::Final { .. }
                                        | StreamEvent::Error { .. }
                                        | StreamEvent::Cancelled
                                );
                                if sender.send(Ok(event)).is_err() {
                                    return;
                                }
                                if ends {
                                    return;
                                }
                            }
                        }
                        Err(error) => {
                            let _ = sender.send(Err(error.into()));
                            return;
                        }
                    },
                    Err(error) => {
                        let _ = sender.send(Err(HexError::Transport(error.to_string())));
                        return;
                    }
                }
            }
        });
        Ok(HexEvents { receiver })
    }

    pub fn heartbeat(&self, stream: &StreamInfo) -> Result<(), HexError> {
        let path = format!("/streams/{}/heartbeat", stream.id);
        ureq::post(&self.url(&path))
            .header("authorization", &self.bearer())
            .header("x-hex-stream-token", &stream.owner_token)
            .send_empty()
            .map_err(|error| transport(&error))?;
        Ok(())
    }

    pub fn transcribe_samples(&self, samples_f32le: &[u8]) -> Result<Transcript, HexError> {
        if samples_f32le.is_empty() {
            return Err(HexError::Protocol(
                "no hay audio para transcribir".to_owned(),
            ));
        }
        let stream = self.create_stream()?;
        for chunk in samples_f32le.chunks(AUDIO_CHUNK_BYTES) {
            self.push_audio(&stream, chunk)?;
        }
        self.finish_stream(&stream)
    }

    pub fn transcribe_wav(&self, path: &Path) -> Result<Transcript, HexError> {
        let samples = load_wav_f32(path)?;
        let encoded = encode_f32le(&samples);
        self.transcribe_samples(&encoded)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }
}

fn transport(error: &impl ToString) -> HexError {
    HexError::Transport(error.to_string())
}

fn read_json<T: for<'de> Deserialize<'de>>(
    response: &mut ureq::http::Response<ureq::Body>,
) -> Result<T, HexError> {
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| transport(&error))?;
    Ok(serde_json::from_str(&body)?)
}
