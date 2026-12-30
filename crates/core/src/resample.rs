//! Потоковое понижение частоты микрофона до 16 кГц (sinc с окном Блэкмана).

const OUT_RATE: f64 = crate::engine::SAMPLE_RATE as f64;
/// Нулей sinc с каждой стороны: достаточно, чтобы шипящие не заворачивались в слышимый диапазон.
const ZEROS: f64 = 16.0;

pub struct Resampler {
    step: f64,
    cutoff: f64,
    half: usize,
    buf: Vec<f32>,
    /// Положение следующего выходного отсчёта в `buf`.
    pos: f64,
}

impl Resampler {
    pub fn new(in_rate: u32) -> Resampler {
        let step = in_rate as f64 / OUT_RATE;
        // срез чуть ниже половины меньшей из частот
        let cutoff = 0.95 * (1.0 / step).min(1.0);
        let half = (ZEROS / cutoff).ceil() as usize;
        Resampler { step, cutoff, half, buf: vec![0.0; half], pos: half as f64 }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.step == 1.0 {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        while (self.pos as usize) + self.half < self.buf.len() {
            let center = self.pos as usize;
            let mut sum = 0.0f64;
            for i in center + 1 - self.half.min(center + 1)..=center + self.half {
                let x = i as f64 - self.pos;
                sum += self.buf[i] as f64 * self.kernel(x);
            }
            out.push(sum as f32);
            self.pos += self.step;
        }
        let drop = (self.pos as usize).saturating_sub(self.half);
        self.buf.drain(..drop);
        self.pos -= drop as f64;
    }

    fn kernel(&self, x: f64) -> f64 {
        use std::f64::consts::PI;
        let r = x / self.half as f64;
        if r.abs() >= 1.0 {
            return 0.0;
        }
        let window = 0.42 + 0.5 * (PI * r).cos() + 0.08 * (2.0 * PI * r).cos();
        let t = PI * x * self.cutoff;
        let sinc = if t.abs() < 1e-9 { 1.0 } else { t.sin() / t };
        self.cutoff * sinc * window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hz: f64, chunk: usize) -> Vec<f32> {
        let input: Vec<f32> =
            (0..rate).map(|i| (2.0 * std::f64::consts::PI * hz * i as f64 / rate as f64).sin() as f32).collect();
        let mut r = Resampler::new(rate);
        let mut out = Vec::new();
        for c in input.chunks(chunk) {
            r.push(c, &mut out);
        }
        out
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn keeps_speech_band_and_length() {
        for rate in [8000, 16000, 24000, 44100, 48000, 96000] {
            let out = tone(rate, 1000.0, 480);
            assert!((out.len() as i64 - 16000).abs() < 40, "{rate}: {}", out.len());
            let level = rms(&out[1000..15000]);
            assert!((level - 0.7071).abs() < 0.01, "{rate}: {level}");
        }
    }

    #[test]
    fn removes_what_would_alias() {
        let out = tone(48000, 12000.0, 512);
        assert!(rms(&out[1000..15000]) < 0.002);
    }

    #[test]
    fn chunk_size_does_not_matter() {
        let (a, b) = (tone(44100, 440.0, 1), tone(44100, 440.0, 4096));
        assert_eq!(a.len(), b.len());
        let worst = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
        assert!(worst < 1e-5, "{worst}");
    }
}
