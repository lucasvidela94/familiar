use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("no hay dispositivo de entrada de audio")]
    NoInputDevice,
    #[error("error de captura de audio: {0}")]
    Capture(String),
    #[error("formato de audio no soportado: {0}")]
    UnsupportedFormat(String),
    #[error("frecuencia de muestreo inválida: {0}")]
    InvalidRate(u32),
}

pub struct Capture {
    _stream: cpal::Stream,
    receiver: Receiver<Vec<f32>>,
    sample_rate: u32,
}

impl Capture {
    pub fn start() -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or(AudioError::NoInputDevice)?;
        let supported = device
            .default_input_config()
            .map_err(|error| AudioError::Capture(error.to_string()))?;
        let sample_rate = supported.sample_rate();
        let sample_format = supported.sample_format();
        let config = supported.config();
        let channels = config.channels;
        let (sender, receiver) = std::sync::mpsc::sync_channel(64);
        let stream = match sample_format {
            SampleFormat::F32 => build_input::<f32>(&device, &config, channels, sender)?,
            SampleFormat::I16 => build_input::<i16>(&device, &config, channels, sender)?,
            SampleFormat::U16 => build_input::<u16>(&device, &config, channels, sender)?,
            other => {
                return Err(AudioError::UnsupportedFormat(format!("{other:?}")));
            }
        };
        stream
            .play()
            .map_err(|error| AudioError::Capture(error.to_string()))?;
        Ok(Self {
            _stream: stream,
            receiver,
            sample_rate,
        })
    }

    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[must_use]
    pub fn receiver(&self) -> &Receiver<Vec<f32>> {
        &self.receiver
    }
}

fn build_input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: u16,
    sender: SyncSender<Vec<f32>>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    device
        .build_input_stream::<T, _, _>(
            *config,
            move |data, _| {
                let channel_count = usize::from(channels);
                let mono: Vec<f32> = data
                    .chunks_exact(channel_count)
                    .map(|frame| {
                        let sum: f32 = frame.iter().map(|sample| f32::from_sample(*sample)).sum();
                        sum / f32::from(channels)
                    })
                    .collect();
                match sender.try_send(mono) {
                    Ok(()) | Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
                }
            },
            |_error| {},
            None,
        )
        .map_err(|error| AudioError::Capture(error.to_string()))
}
