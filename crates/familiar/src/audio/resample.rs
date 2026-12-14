use crate::audio::AudioError;

pub struct StreamResampler {
    step: f64,
    next_pos: f64,
    buffer: Vec<f32>,
    buffer_start: u64,
}

impl StreamResampler {
    pub fn new(input_rate: u32) -> Result<Self, AudioError> {
        if input_rate == 0 {
            return Err(AudioError::InvalidRate(input_rate));
        }
        Ok(Self {
            step: f64::from(input_rate) / 16_000.0,
            next_pos: 0.0,
            buffer: Vec::new(),
            buffer_start: 0,
        })
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "DSP de audio: posiciones y fracciones acotadas por el buffer en memoria"
    )]
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.buffer.extend_from_slice(samples);
        let mut out = Vec::new();
        loop {
            let rel = self.next_pos - self.buffer_start as f64;
            let idx_float = rel.floor();
            let idx = usize::try_from(idx_float.max(0.0) as u64).unwrap_or(usize::MAX);
            if idx.saturating_add(1) >= self.buffer.len() {
                break;
            }
            let frac = (rel - idx_float) as f32;
            let left = self.buffer[idx];
            let right = self.buffer[idx + 1];
            out.push(left + (right - left) * frac);
            self.next_pos += self.step;
        }
        let consumed =
            self.next_pos.floor().max(self.buffer_start as f64) as u64 - self.buffer_start;
        let drain_count = usize::try_from(consumed).unwrap_or(self.buffer.len());
        if drain_count > 0 && drain_count < self.buffer.len() {
            self.buffer.drain(..drain_count);
            self.buffer_start += drain_count as u64;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::StreamResampler;

    #[test]
    fn sixteen_k_passes_samples_through() {
        let mut resampler = StreamResampler::new(16_000).unwrap();
        let input = vec![0.0_f32, 0.5, -0.5, 0.25];
        let out = resampler.push(&input);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6);
        assert!((out[2] + 0.5).abs() < 1e-6);
    }

    #[test]
    fn forty_eight_k_down_samples_by_roughly_three() {
        let mut resampler = StreamResampler::new(48_000).unwrap();
        let input: Vec<f32> = (0_u16..4800).map(|i| f32::from(i) / 4800.0).collect();
        let mut out = Vec::new();
        for chunk in input.chunks(512) {
            out.extend(resampler.push(chunk));
        }
        assert!(out.len().abs_diff(1600) <= 2, "len={}", out.len());
        assert!((out[0] - 0.0).abs() < 1e-6);
    }

    #[test]
    fn chunking_does_not_change_output() {
        let input: Vec<f32> = (0_u16..1000).map(|i| (f32::from(i) * 0.13).sin()).collect();
        let mut whole = StreamResampler::new(44_100).unwrap();
        let whole_out = whole.push(&input);
        let mut split = StreamResampler::new(44_100).unwrap();
        let mut split_out = Vec::new();
        for chunk in input.chunks(37) {
            split_out.extend(split.push(chunk));
        }
        assert_eq!(whole_out.len(), split_out.len());
        for (left, right) in whole_out.iter().zip(split_out.iter()) {
            assert!((left - right).abs() < 1e-6);
        }
    }
}
