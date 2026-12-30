#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod commands;
mod hotkey;
mod i18n;
mod languages;
mod overlay;
mod platform;
mod recorder;
mod sound;
mod tray;
mod windows;

use std::path::PathBuf;
use std::sync::Mutex;

use stt_core::history::History;
use stt_core::models::Models;
use stt_core::Settings;
use tauri::path::BaseDirectory;
use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;

pub struct App {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    history: Mutex<History>,
    /// Доступен из меню, даже если история выключена; на диск не пишется.
    last_text: Mutex<Option<String>>,
    languages: languages::Languages,
    recorder: recorder::Recorder,
    hotkey: hotkey::Hotkey,
}

impl App {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
}

fn data_dir(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("DIKTOR_TEST_DATA") {
        return Ok(dir.into());
    }
    app.path().app_data_dir()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::open_settings(app, None)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            languages::list_languages,
            languages::add_language,
            languages::cancel_language,
            languages::remove_language,
            commands::pause_hotkey,
            commands::list_microphones,
            commands::permissions,
            commands::request_permission,
            commands::preview_sound,
            commands::list_history,
            commands::remove_history,
            commands::restore_history,
            commands::clear_history,
            commands::copy_text,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = data_dir(&handle)?;
            let settings_path = dir.join("settings.json");
            let settings = Settings::load(&settings_path);
            i18n::set(settings.ui_language);
            platform::show_in_dock(&handle, settings.show_in_dock);
            let mut history = History::open(dir.join("history.json"));
            let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64);
            let _ = history.expire(settings.history_days, now);

            let (recorder, run) = recorder::create();
            let hotkey = settings.hotkey.clone();
            let models = Models {
                bundled: app.path().resolve("resources/models", BaseDirectory::Resource)?,
                downloaded: dir.join("models"),
            };
            app.manage(App {
                settings: Mutex::new(settings),
                settings_path,
                history: Mutex::new(history),
                last_text: Mutex::new(None),
                languages: languages::Languages::new(models),
                recorder,
                hotkey: hotkey::Hotkey::default(),
            });

            overlay::create(&handle)?;
            tray::create(&handle)?;
            hotkey::watch(&handle);
            let hotkey_failed = hotkey::apply(&handle, None, &hotkey).is_err();
            run(handle.clone());

            #[cfg(debug_assertions)]
            if std::env::var_os("DIKTOR_TEST_WAV").is_some() {
                std::thread::spawn(move || {
                    // две записи подряд: вторая проверяет повторный показ плашки
                    for _ in 0..2 {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        handle.state::<App>().recorder.start();
                        while handle.state::<App>().recorder.is_recording() {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                    }
                });
                return Ok(());
            }

            let access = platform::permissions();
            let ready = access.microphone == platform::Access::Granted && access.accessibility == platform::Access::Granted;
            if !ready {
                windows::open_settings(&handle, "permissions");
            } else if hotkey_failed {
                windows::open_settings(&handle, "general");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("приложение не запустилось")
        .run(|_app, event| match event {
            // закрытое окно настроек не завершает приложение: оно живёт в строке меню
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            // щелчок в Dock или повторный запуск из «Программ»
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => windows::open_settings(_app, None),
            _ => {}
        });
}
