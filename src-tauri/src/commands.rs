use std::sync::atomic::Ordering;

use stt_core::history::Entry;
use stt_core::settings::SoundTheme;
use stt_core::Settings;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::audio::{self, Microphone};
use crate::i18n::{self, tr};
use crate::platform::{self, Permission, Permissions};
use crate::sound::{self, Cue};
use crate::{hotkey, tray, windows, App};

type Result<T> = std::result::Result<T, String>;

fn text(e: impl ToString) -> String {
    e.to_string()
}

/// Применяет и сохраняет. Если клавиша не подошла, не меняется ничего.
pub fn store_settings(app: &AppHandle, new: Settings) -> Result<()> {
    let state = app.state::<App>();
    let old = state.settings();
    hotkey::apply(app, Some(&old.hotkey), &new.hotkey)?;
    new.save(&state.settings_path).map_err(|e| format!("{}: {e}", tr("Настройки не сохранены", "Settings were not saved")))?;
    let dock_changed = (old.show_in_dock != new.show_in_dock).then_some(new.show_in_dock);
    let language_changed = old.language != new.language || old.languages != new.languages || old.ui_language != new.ui_language;
    i18n::set(new.ui_language);
    if old.history_days != new.history_days {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
        state.history.lock().unwrap().expire(new.history_days, now).map_err(text)?;
        windows::history_changed(app);
    }
    *state.settings.lock().unwrap() = new;
    if let Some(show) = dock_changed {
        platform::show_in_dock(app, show);
        // при смене режима macOS прячет окна приложения, а человек ещё в настройках
        windows::refocus_settings(app);
    }
    if language_changed {
        state.recorder.prepare();
        tray::refresh(app);
        windows::settings_changed(app);
    }
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<App>) -> Settings {
    state.settings()
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, settings: Settings) -> Result<()> {
    store_settings(&app, settings)
}

/// Пока в настройках ждут новое сочетание, старое не должно включать запись.
#[tauri::command]
pub fn pause_hotkey(state: State<App>, paused: bool) {
    state.hotkey.paused.store(paused, Ordering::Relaxed);
}

#[tauri::command]
pub async fn list_microphones() -> Vec<Microphone> {
    audio::microphones()
}

#[tauri::command]
pub fn permissions() -> Permissions {
    platform::permissions()
}

#[tauri::command]
pub fn request_permission(what: Permission) {
    platform::request(what);
}

#[tauri::command]
pub fn preview_sound(theme: SoundTheme, cue: Cue, volume: f32) {
    sound::play(theme, cue, volume);
}

#[tauri::command]
pub fn list_history(state: State<App>) -> Vec<Entry> {
    state.history.lock().unwrap().list()
}

#[tauri::command]
pub fn remove_history(state: State<App>, id: u64) -> Result<()> {
    state.history.lock().unwrap().remove(id).map_err(text)
}

#[tauri::command]
pub fn restore_history(state: State<App>, entry: Entry) -> Result<()> {
    state.history.lock().unwrap().restore(entry).map_err(text)
}

#[tauri::command]
pub fn clear_history(state: State<App>) -> Result<()> {
    state.history.lock().unwrap().clear().map_err(text)
}

#[tauri::command]
pub fn copy_text(app: AppHandle, value: String) -> Result<()> {
    app.clipboard().write_text(value).map_err(text)
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<()> {
    let auto = app.autolaunch();
    if enabled { auto.enable() } else { auto.disable() }.map_err(text)
}
