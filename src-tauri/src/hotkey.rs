//! Горячая клавиша: сочетание («Ctrl+Shift+KeyD») или одиночный модификатор («AltRight»).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use stt_core::trigger::{Action, Trigger};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::i18n::tr;
use crate::platform::{self, UserInput};
use crate::App;

const MODIFIERS: [&str; 8] =
    ["AltLeft", "AltRight", "ControlLeft", "ControlRight", "MetaLeft", "MetaRight", "ShiftLeft", "ShiftRight"];
/// Модификатор вместе с другой клавишей: человек вводил сочетание, а не начинал диктовку.
const CHORD: Duration = Duration::from_millis(1000);

#[derive(Default)]
pub struct Hotkey {
    trigger: Mutex<Trigger>,
    /// Клавиша не действует, пока в настройках записывают новую.
    pub paused: std::sync::atomic::AtomicBool,
}

fn is_modifier(key: &str) -> bool {
    MODIFIERS.contains(&key)
}

/// Заменяет действующую клавишу. При ошибке прежняя остаётся.
pub fn apply(app: &AppHandle, old: Option<&str>, new: &str) -> Result<(), String> {
    if old == Some(new) {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    if !is_modifier(new) {
        shortcuts
            .on_shortcut(new, |app, _, event| on_key(app, event.state == ShortcutState::Pressed))
            .map_err(|e| {
                let why = tr("Сочетание не подходит или занято другим приложением", "This shortcut is invalid or used by another app");
                format!("{why} ({e})")
            })?;
    }
    if let Some(old) = old.filter(|k| !is_modifier(k)) {
        let _ = shortcuts.unregister(old);
    }
    Ok(())
}

/// Вызывать из главного потока.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    platform::watch_input(move |input| {
        let state = app.state::<App>();
        match input {
            UserInput::Modifier(name, down) => {
                if state.settings.lock().unwrap().hotkey == name {
                    on_key(&app, down);
                }
            }
            UserInput::Key => {
                let chord = state.hotkey.trigger.lock().unwrap().just_started(CHORD, Instant::now());
                if chord && is_modifier(&state.settings.lock().unwrap().hotkey) {
                    state.recorder.cancel();
                } else {
                    state.recorder.touched();
                }
            }
            UserInput::Click => state.recorder.touched(),
        }
    });
}

fn on_key(app: &AppHandle, down: bool) {
    let state = app.state::<App>();
    if state.hotkey.paused.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let mode = state.settings.lock().unwrap().activation;
    let recording = state.recorder.is_recording();
    let mut trigger = state.hotkey.trigger.lock().unwrap();
    let action = if down {
        trigger.press(mode, recording, Instant::now())
    } else {
        trigger.release(mode, recording, Instant::now())
    };
    match action {
        Action::Start => state.recorder.start(),
        Action::Stop => state.recorder.stop(),
        Action::None => {}
    }
}

/// Esc занят только на время записи.
pub fn capture_escape(app: &AppHandle) {
    let _ = app.global_shortcut().on_shortcut("Escape", |app, _, event| {
        if event.state == ShortcutState::Pressed {
            app.state::<App>().recorder.cancel();
        }
    });
}

pub fn release_escape(app: &AppHandle) {
    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered("Escape") {
        let _ = shortcuts.unregister("Escape");
    }
}
