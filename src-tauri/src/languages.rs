//! Языки речи: список для настроек, загрузка и удаление моделей.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use stt_core::catalog::{self, Language, MODELS};
use stt_core::models::{Failure, Models};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::store_settings;
use crate::i18n::tr;
use crate::{windows, App};

pub struct Languages {
    pub models: Models,
    /// Скачивается не больше одного языка за раз.
    job: Mutex<Option<Job>>,
}

#[derive(Clone)]
struct Job {
    code: &'static str,
    cancel: Arc<AtomicBool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    code: &'static str,
    ru: &'static str,
    en: &'static str,
    rough: bool,
    /// Модель уже есть на компьютере.
    ready: bool,
    bytes: u64,
}

#[derive(Clone, Serialize)]
struct Progress {
    code: &'static str,
    done: u64,
    total: u64,
}

#[derive(Clone, Serialize)]
struct Ended {
    code: &'static str,
    error: Option<String>,
}

impl Languages {
    pub fn new(models: Models) -> Languages {
        Languages { models, job: Mutex::new(None) }
    }

    /// Завершает загрузку, если её не отменили и не сменили другой.
    fn finish(&self, job: &Job) -> bool {
        let mut current = self.job.lock().unwrap();
        let ours = current.as_ref().is_some_and(|j| Arc::ptr_eq(&j.cancel, &job.cancel));
        if ours {
            *current = None;
        }
        ours
    }
}

pub fn name(language: &Language) -> &'static str {
    tr(language.ru, language.en)
}

#[tauri::command]
pub fn list_languages(state: State<App>) -> Vec<Item> {
    let mut items = Vec::new();
    for model in MODELS {
        let ready = state.languages.models.path(model).is_some();
        items.extend(model.languages.iter().map(|l| Item {
            code: l.code,
            ru: l.ru,
            en: l.en,
            rough: l.rough,
            ready,
            bytes: model.packed,
        }));
    }
    items
}

/// Добавляет язык и сразу выбирает его. Если модель нужно скачать, возвращает управление сразу, а ход
/// загрузки приходит событиями `language:progress` и `language:ended`.
#[tauri::command]
pub async fn add_language(app: AppHandle, code: String) -> Result<(), String> {
    let state = app.state::<App>();
    let (model, language) = catalog::find(&code).ok_or("unknown language")?;
    if state.languages.models.path(model).is_some() {
        return choose(&app, language.code);
    }
    let job = Job { code: language.code, cancel: Arc::default() };
    {
        let mut current = state.languages.job.lock().unwrap();
        if current.is_some() {
            return Err(tr("Дождитесь, пока скачается другой язык", "Wait for the other language to finish downloading").into());
        }
        *current = Some(job.clone());
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<App>();
        let total = model.packed;
        let mut shown: Option<Instant> = None;
        let result = state.languages.models.download(model, &job.cancel, |done| {
            if shown.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) && !job.cancel.load(Ordering::Relaxed) {
                shown = Some(Instant::now());
                let _ = app.emit("language:progress", Progress { code: job.code, done: done.min(total), total });
            }
        });
        if state.languages.finish(&job) {
            let error = result.map_err(explain).and_then(|()| choose(&app, job.code)).err();
            let _ = app.emit("language:ended", Ended { code: job.code, error });
        }
    });
    Ok(())
}

/// Отменяет сразу: поток загрузки может ещё ждать сеть, но его результат уже никому не нужен.
#[tauri::command]
pub fn cancel_language(app: AppHandle, state: State<App>) {
    if let Some(job) = state.languages.job.lock().unwrap().take() {
        job.cancel.store(true, Ordering::Relaxed);
        let _ = app.emit("language:ended", Ended { code: job.code, error: None });
    }
}

/// Убирает язык из списка и удаляет скачанную модель, если она больше не нужна.
#[tauri::command]
pub async fn remove_language(app: AppHandle, code: String) -> Result<(), String> {
    let state = app.state::<App>();
    let mut settings = state.settings();
    settings.languages.retain(|c| *c != code);
    let Some(first) = settings.languages.first() else { return Ok(()) };
    if settings.language == code {
        settings.language = first.clone();
    }
    let kept = settings.languages.clone();
    store_settings(&app, settings)?;
    state.languages.models.remove_unused(&kept).map_err(|e| e.to_string())
}

fn choose(app: &AppHandle, code: &str) -> Result<(), String> {
    let mut settings = app.state::<App>().settings();
    if !settings.languages.iter().any(|c| c == code) {
        settings.languages.push(code.into());
    }
    settings.language = code.into();
    store_settings(app, settings)?;
    windows::settings_changed(app);
    Ok(())
}

fn explain(failure: Failure) -> String {
    let (what, why) = match failure {
        Failure::Cancelled => return String::new(),
        Failure::Damaged => {
            return tr("Файл модели скачался с ошибкой, попробуйте ещё раз", "The model file is damaged, please try again").into()
        }
        Failure::Network(e) => (tr("Не удалось скачать язык, проверьте интернет", "Could not download the language, check your connection"), e),
        Failure::Disk(e) => (tr("Не удалось сохранить модель", "Could not save the model"), e.to_string()),
    };
    format!("{what} ({why})")
}
