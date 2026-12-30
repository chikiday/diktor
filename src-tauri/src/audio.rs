//! Микрофон: любой формат устройства на входе, моно 16 кГц на выходе.

use std::str::FromStr;
use std::sync::mpsc::{channel, Sender};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, DeviceId, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use serde::Serialize;
use stt_core::resample::Resampler;

use crate::i18n::tr;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Microphone {
    id: String,
    name: String,
}

pub fn microphones() -> Vec<Microphone> {
    let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
    devices
        .filter_map(|d| Some(Microphone { id: d.id().ok()?.to_string(), name: d.description().ok()?.name().to_string() }))
        .collect()
}

pub enum Input {
    /// Моно 16 кГц.
    Audio(Vec<f32>),
    /// Микрофон отключили или он перестал отвечать.
    Lost,
}

/// Пока значение живо, микрофон включён.
pub struct Capture {
    _stream: Option<cpal::Stream>,
}

/// Если выбранного микрофона сейчас нет, берётся системный.
pub fn capture(id: Option<&str>, sink: impl Fn(Input) + Send + 'static) -> Result<Capture, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("DIKTOR_TEST_WAV") {
        return replay(path.as_ref(), sink);
    }
    let host = cpal::default_host();
    let chosen = id.and_then(|id| DeviceId::from_str(id).ok()).and_then(|id| host.device_by_id(&id));
    let device = chosen.or_else(|| host.default_input_device()).ok_or_else(|| tr("Микрофон не найден", "No microphone found"))?;
    let supported = device.default_input_config().map_err(|e| format!("{}: {e}", tr("Микрофон недоступен", "Microphone is unavailable")))?;
    let config: StreamConfig = supported.config();

    // Звуковой поток системы нельзя задерживать, поэтому обработка идёт в своём.
    let (tx, rx) = channel::<Input>();
    let mut resampler = Resampler::new(config.sample_rate);
    std::thread::spawn(move || {
        for input in rx {
            match input {
                Input::Audio(raw) => {
                    let mut pcm = Vec::with_capacity(raw.len());
                    resampler.push(&raw, &mut pcm);
                    if !pcm.is_empty() {
                        sink(Input::Audio(pcm));
                    }
                }
                lost => sink(lost),
            }
        }
    });

    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config, tx),
        SampleFormat::I16 => build::<i16>(&device, config, tx),
        SampleFormat::I32 => build::<i32>(&device, config, tx),
        SampleFormat::U16 => build::<u16>(&device, config, tx),
        other => return Err(format!("{} {other}", tr("Микрофон отдаёт неподдерживаемый формат", "Unsupported microphone format"))),
    }
    .map_err(|e| format!("{}: {e}", tr("Не удалось включить микрофон", "Could not turn on the microphone")))?;
    stream.play().map_err(|e| format!("{}: {e}", tr("Не удалось включить микрофон", "Could not turn on the microphone")))?;
    Ok(Capture { _stream: Some(stream) })
}

fn build<T>(device: &Device, config: StreamConfig, tx: Sender<Input>) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    let errors = tx.clone();
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mono = data
                .chunks_exact(channels)
                .map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32)
                .collect();
            let _ = tx.send(Input::Audio(mono));
        },
        move |e| {
            // переполнение буфера и смена маршрута запись не прерывают
            use cpal::ErrorKind::*;
            if matches!(e.kind(), DeviceNotAvailable | StreamInvalidated) {
                let _ = errors.send(Input::Lost);
            }
        },
        None,
    )
}

/// Проверка без микрофона: WAV (16 кГц, моно, 16 бит) подаётся с обычной скоростью.
#[cfg(debug_assertions)]
fn replay(path: &std::path::Path, sink: impl Fn(Input) + Send + 'static) -> Result<Capture, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let data = bytes.windows(4).position(|w| w == b"data").ok_or("не WAV")? + 8;
    let pcm: Vec<f32> = bytes[data..].as_chunks().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32768.0).collect();
    std::thread::spawn(move || {
        for chunk in pcm.chunks(320) {
            sink(Input::Audio(chunk.to_vec()));
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        sink(Input::Lost); // запись закончится сама
    });
    Ok(Capture { _stream: None })
}
