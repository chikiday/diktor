use stt_core::catalog;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::i18n::tr;
use crate::{languages, windows, App};

const ID: &str = "main";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon_templated(icon(false))
        .tooltip("Diktor")
        .menu(&menu(app, false)?)
        .on_menu_event(|app, event| {
            let state = app.state::<App>();
            match event.id().as_ref() {
                "toggle" if state.recorder.is_recording() => state.recorder.stop(),
                "toggle" => state.recorder.start(),
                "copy" => {
                    if let Some(text) = state.last_text.lock().unwrap().clone() {
                        let _ = app.clipboard().write_text(text);
                    }
                }
                "settings" => windows::open_settings(app, "general"),
                "languages" => windows::open_settings(app, "languages"),
                "history" => windows::open_settings(app, "history"),
                "quit" => app.exit(0),
                id => {
                    if let Some(language) = id.strip_prefix("lang:") {
                        let mut settings = state.settings();
                        settings.language = language.into();
                        let _ = crate::commands::store_settings(app, settings);
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn menu(app: &AppHandle, recording: bool) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let settings = app.state::<App>().settings();
    let languages_menu = Submenu::new(app, tr("Язык речи", "Speech language"), true)?;
    for (_, language) in settings.languages.iter().filter_map(|c| catalog::find(c)) {
        let (id, chosen) = (format!("lang:{}", language.code), language.code == settings.language);
        languages_menu.append(&CheckMenuItem::with_id(app, id, languages::name(language), true, chosen, None::<&str>)?)?;
    }
    languages_menu.append(&PredefinedMenuItem::separator(app)?)?;
    languages_menu.append(&item("languages", tr("Добавить язык…", "Add language…"))?)?;
    let separator = || PredefinedMenuItem::separator(app);
    Menu::with_items(
        app,
        &[
            &item("toggle", if recording { tr("Остановить запись", "Stop recording") } else { tr("Начать запись", "Start recording") })?,
            &item("copy", tr("Скопировать последний текст", "Copy last text"))?,
            &separator()?,
            &languages_menu,
            &item("history", tr("История…", "History…"))?,
            &item("settings", tr("Настройки…", "Settings…"))?,
            &separator()?,
            &item("quit", tr("Выйти", "Quit"))?,
        ],
    )
}

pub fn refresh(app: &AppHandle) {
    set_recording(app, app.state::<App>().recorder.is_recording());
}

pub fn set_recording(app: &AppHandle, recording: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(tray) = handle.tray_by_id(ID) else { return };
        // шаблонный значок система красит под строку меню сама, а во время записи он должен быть красным
        let _ = if recording { tray.set_icon(Some(icon(true))) } else { tray.set_icon_templated(Some(icon(false))) };
        if let Ok(menu) = menu(&handle, recording) {
            let _ = tray.set_menu(Some(menu));
        }
    });
}

/// Пять столбиков осциллограммы, 36×36 точек.
fn icon(recording: bool) -> Image<'static> {
    const SIZE: i32 = 36;
    let color = if recording { [255, 59, 48] } else { [0, 0, 0] };
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for (i, half) in [4, 9, 14, 7, 4].into_iter().enumerate() {
        let left = 4 + i as i32 * 6;
        for y in SIZE / 2 - half..SIZE / 2 + half {
            for x in left..left + 4 {
                // срезанные углы вместо скругления
                let corner = (y == SIZE / 2 - half || y == SIZE / 2 + half - 1) && (x == left || x == left + 3);
                let p = ((y * SIZE + x) * 4) as usize;
                rgba[p..p + 3].copy_from_slice(&color);
                rgba[p + 3] = if corner { 90 } else { 255 };
            }
        }
    }
    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}
