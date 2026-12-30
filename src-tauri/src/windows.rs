use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::i18n::tr;

const SETTINGS: &str = "settings";

/// `page`: general, overlay, sound, dictionary, history, permissions или languages (список языков). `None`: где человек был.
pub fn open_settings(app: &AppHandle, page: impl Into<Option<&'static str>>) {
    let page = page.into();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(SETTINGS) {
            if let Some(page) = page {
                let _ = window.emit("settings:page", page);
            }
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        let page = page.unwrap_or("general");
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut builder = WebviewWindowBuilder::new(&handle, SETTINGS, WebviewUrl::App(format!("index.html#{page}").into()))
            .title(tr("Диктор", "Diktor"))
            .inner_size(860.0, 640.0)
            .min_inner_size(720.0, 480.0)
            .center();
        #[cfg(target_os = "macos")]
        {
            builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
        }
        let _ = builder.build().map(|w| w.set_focus());
    });
}

pub fn refocus_settings(app: &AppHandle) {
    if app.get_webview_window(SETTINGS).is_some() {
        open_settings(app, None);
    }
}

pub fn history_changed(app: &AppHandle) {
    let _ = app.emit_to(SETTINGS, "history:changed", ());
}

pub fn settings_changed(app: &AppHandle) {
    let _ = app.emit_to(SETTINGS, "settings:changed", ());
}
