//! Короткие сигналы начала и конца записи. Синтезируются на лету, файлов нет.

use std::f32::consts::TAU;
use std::sync::mpsc::channel;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use serde::Deserialize;
use stt_core::settings::SoundTheme;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cue {
    Start,
    Stop,
}

/// Одна нота: начало (с), частота в начале и в конце (Гц), затухание (с), громкость.
type Note = (f32, f32, f32, f32, f32);

fn notes(theme: SoundTheme, cue: Cue) -> Vec<Note> {
    use SoundTheme::*;
    // начало звучит вверх, конец вниз: их не спутать, не глядя на экран
    match (theme, cue) {
        (Soft, Cue::Start) => vec![(0.0, 523.0, 523.0, 0.07, 0.6), (0.07, 784.0, 784.0, 0.09, 0.6)],
        (Soft, Cue::Stop) => vec![(0.0, 784.0, 784.0, 0.07, 0.6), (0.07, 523.0, 523.0, 0.09, 0.6)],
        (Drop, Cue::Start) => vec![(0.0, 420.0, 1150.0, 0.05, 0.8)],
        (Drop, Cue::Stop) => vec![(0.0, 1150.0, 420.0, 0.05, 0.8)],
        (Click, Cue::Start) => vec![(0.0, 1900.0, 1700.0, 0.008, 0.9)],
        (Click, Cue::Stop) => vec![(0.0, 1100.0, 900.0, 0.010, 0.9)],
        (Chime, Cue::Start) => {
            vec![(0.0, 659.0, 659.0, 0.12, 0.4), (0.08, 880.0, 880.0, 0.12, 0.4), (0.16, 1319.0, 1319.0, 0.16, 0.4)]
        }
        (Chime, Cue::Stop) => {
            vec![(0.0, 1319.0, 1319.0, 0.12, 0.4), (0.08, 880.0, 880.0, 0.12, 0.4), (0.16, 659.0, 659.0, 0.16, 0.4)]
        }
    }
}

fn render(theme: SoundTheme, cue: Cue, volume: f32, rate: f32) -> Vec<f32> {
    let notes = notes(theme, cue);
    let length = notes.iter().map(|n| n.0 + n.3 * 6.0).fold(0.0, f32::max);
    let mut out = vec![0.0f32; (length * rate) as usize];
    for (at, from, to, decay, gain) in notes {
        let mut phase = 0.0f32;
        for (i, s) in out.iter_mut().skip((at * rate) as usize).enumerate() {
            let t = i as f32 / rate;
            let hz = to + (from - to) * (-t / decay).exp();
            phase = (phase + hz / rate) % 1.0;
            // мягкая атака 3 мс, иначе слышен щелчок
            let envelope = (t / 0.003).min(1.0) * (-t / decay).exp();
            *s += gain * envelope * (TAU * phase).sin();
        }
    }
    // громкость воспринимается нелинейно
    let volume = volume.clamp(0.0, 1.0).powi(2);
    out.iter_mut().for_each(|s| *s = (*s * volume).clamp(-1.0, 1.0));
    out
}

/// Не ждёт окончания. Если звук вывести некуда, просто молчит.
pub fn play(theme: SoundTheme, cue: Cue, volume: f32) {
    std::thread::spawn(move || {
        let Some(device) = cpal::default_host().default_output_device() else { return };
        let Ok(config) = device.default_output_config() else { return };
        let samples = render(theme, cue, volume, config.sample_rate() as f32);
        match config.sample_format() {
            SampleFormat::F32 => run::<f32>(&device, config.config(), samples),
            SampleFormat::I16 => run::<i16>(&device, config.config(), samples),
            SampleFormat::I32 => run::<i32>(&device, config.config(), samples),
            _ => {}
        }
    });
}

fn run<T: SizedSample + FromSample<f32> + 'static>(device: &cpal::Device, config: cpal::StreamConfig, samples: Vec<f32>) {
    let (done_tx, done) = channel();
    let channels = config.channels as usize;
    let mut next = samples.into_iter();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            for frame in data.chunks_mut(channels) {
                let s = next.next();
                if s.is_none() {
                    let _ = done_tx.send(());
                }
                frame.fill(T::from_sample(s.unwrap_or(0.0)));
            }
        },
        |_| {},
        None,
    );
    let Ok(stream) = stream else { return };
    if stream.play().is_ok() {
        let _ = done.recv_timeout(Duration::from_secs(3));
        // последний буфер ещё звучит
        std::thread::sleep(Duration::from_millis(80));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_are_short_audible_and_end_in_silence() {
        for theme in [SoundTheme::Soft, SoundTheme::Drop, SoundTheme::Click, SoundTheme::Chime] {
            for cue in [Cue::Start, Cue::Stop] {
                let s = render(theme, cue, 1.0, 48000.0);
                assert!(s.len() < 60_000);
                assert!(s.iter().fold(0.0f32, |m, x| m.max(x.abs())) > 0.2);
                assert!(s[s.len() - 10..].iter().all(|x| x.abs() < 0.01));
            }
        }
        assert!(render(SoundTheme::Soft, Cue::Start, 0.0, 48000.0).iter().all(|s| *s == 0.0));
    }
}
