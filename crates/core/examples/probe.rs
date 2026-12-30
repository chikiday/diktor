//! Прогон WAV (16 кГц, моно, s16le) через живое распознавание:
//! `cargo run --release -p stt-core --example probe -- файл.wav ru [Термин=вариант|вариант ...]`
//! `DIKTOR_MODELS` — папка со скачанными моделями, если язык не встроенный.

use std::path::Path;
use std::time::Instant;

use stt_core::models::Models;
use stt_core::{catalog, Engine, Term};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/models");
    let t = Instant::now();
    let downloaded = std::env::var_os("DIKTOR_MODELS").unwrap_or_default().into();
    let models = Models { bundled: models, downloaded };
    let (model, _) = catalog::find(&args[1]).expect("нет такого языка");
    let engine = Engine::load(&models.path(model).expect("модель не скачана"), &models.vad(), 4).unwrap();
    println!("загрузка {:?}, языки {:?}", t.elapsed(), engine.languages());

    let terms: Vec<Term> = args[2..]
        .iter()
        .map(|a| {
            let (text, heard) = a.split_once('=').unwrap_or((a, ""));
            Term { text: text.into(), heard: heard.split('|').filter(|s| !s.is_empty()).map(Into::into).collect() }
        })
        .collect();

    let bytes = std::fs::read(&args[0]).unwrap();
    let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
    let pcm: Vec<f32> =
        bytes[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();

    let mut d = engine.dictation(&args[1], &terms).unwrap();
    let (mut busy, mut worst) = (0.0f64, 0.0f64);
    for (i, chunk) in pcm.chunks(1600).enumerate() {
        let t = Instant::now();
        let text = d.push(chunk);
        let dt = t.elapsed().as_secs_f64();
        busy += dt;
        worst = worst.max(dt);
        if let Some(text) = text {
            println!("{:5.1}s  {}", (i + 1) as f32 / 10.0, text.full);
        }
    }
    let t = Instant::now();
    let last = d.finish();
    let audio = pcm.len() as f64 / 16000.0;
    println!("ИТОГ: {}", last.full);
    println!(
        "звук {audio:.1} с, счёт {busy:.2} с ({:.0}x), худший шаг {:.0} мс, завершение {:.0} мс",
        audio / busy,
        worst * 1000.0,
        t.elapsed().as_secs_f64() * 1000.0
    );
}
