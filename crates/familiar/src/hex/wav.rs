use hound::{SampleFormat, WavReader};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WavError {
    #[error("no se pudo leer el WAV {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: hound::Error,
    },
    #[error("WAV inválido: {0}")]
    Invalid(String),
    #[error(
        "el WAV debe ser mono a 16 kHz (tiene {channels} canales a {sample_rate} Hz); convertí con: ffmpeg -i entrada -ar 16000 -ac 1 -c:a pcm_s16le salida.wav"
    )]
    Unsupported { channels: u16, sample_rate: u32 },
}

pub fn load_wav_f32(path: &Path) -> Result<Vec<f32>, WavError> {
    let file = File::open(path)
        .map_err(|_| WavError::Invalid(format!("no se pudo abrir {}", path.display())))?;
    let reader = WavReader::new(BufReader::new(file)).map_err(|error| WavError::Open {
        path: path.to_path_buf(),
        source: error,
    })?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != 16_000 {
        return Err(WavError::Unsupported {
            channels: spec.channels,
            sample_rate: spec.sample_rate,
        });
    }
    let samples = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) => {
            let mut reader = reader;
            let mut out = Vec::new();
            for sample in reader.samples::<i16>() {
                let value = sample.map_err(|error| WavError::Invalid(error.to_string()))?;
                out.push(f32::from(value) / 32_768.0);
            }
            out
        }
        (SampleFormat::Float, 32) => {
            let mut reader = reader;
            let mut out = Vec::new();
            for sample in reader.samples::<f32>() {
                let value = sample.map_err(|error| WavError::Invalid(error.to_string()))?;
                if !value.is_finite() {
                    return Err(WavError::Invalid(
                        "el WAV contiene muestras no finitas".to_owned(),
                    ));
                }
                out.push(value);
            }
            out
        }
        (format, bits) => {
            return Err(WavError::Invalid(format!(
                "formato no soportado: {format:?} de {bits} bits (usá PCM 16 o float 32)"
            )));
        }
    };
    if samples.is_empty() {
        return Err(WavError::Invalid("el WAV está vacío".to_owned()));
    }
    Ok(samples)
}

#[must_use]
pub fn encode_f32le(samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::{WavError, encode_f32le, load_wav_f32};
    use hound::{SampleFormat, WavSpec, WavWriter};
    use std::fs::File;

    fn write_wav(spec: WavSpec, samples: &[i16]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audio.wav");
        let mut writer = WavWriter::create(&path, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
        dir
    }

    #[test]
    fn reads_mono_16khz_pcm16() {
        let dir = write_wav(
            WavSpec {
                channels: 1,
                sample_rate: 16_000,
                bits_per_sample: 16,
                sample_format: SampleFormat::Int,
            },
            &[0, 16_384, -16_384],
        );
        let samples = load_wav_f32(&dir.path().join("audio.wav")).unwrap();
        assert_eq!(samples.len(), 3);
        assert!((samples[0] - 0.0).abs() < 1e-6);
        assert!((samples[1] - 0.5).abs() < 1e-6);
        assert!((samples[2] + 0.5).abs() < 1e-6);
        assert_eq!(encode_f32le(&[1.0_f32]).len(), 4);
    }

    #[test]
    fn rejects_wrong_rate_or_channels() {
        let dir = write_wav(
            WavSpec {
                channels: 2,
                sample_rate: 16_000,
                bits_per_sample: 16,
                sample_format: SampleFormat::Int,
            },
            &[0, 0],
        );
        let error = load_wav_f32(&dir.path().join("audio.wav")).unwrap_err();
        assert!(matches!(error, WavError::Unsupported { channels: 2, .. }));
        let _ = File::open(dir.path().join("audio.wav"));
    }
}
