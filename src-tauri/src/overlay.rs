//! Плашка поверх всех окон: окно создаётся один раз и потом только показывается и прячется.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use stt_core::settings::{OverlayPosition, OverlayStyle, UiLanguage};
use stt_core::Settings;
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::platform;

const LABEL: &str = "overlay";
/// Точек осциллограммы в одном кадре и отсчётов звука на точку: кадр каждые 32 мс.
const POINTS: usize = 64;
const PER_POINT: usize = 8;
/// Время на анимацию исчезновения.
const FADE: Duration = Duration::from_millis(220);
const ERROR_SHOWN: Duration = Duration::from_millis(3500);
const NOTICE_SHOWN: Duration = Duration::from_millis(5000);

/// Растёт при каждом показе, чтобы отложенное скрытие не убрало уже новую плашку.
static SHOWN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Recording,
    Finishing,
    Error,
    /// Запись окончена, текст ждёт возвращения в приложение.
    Notice,
    Hidden,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct View<'a> {
    phase: Phase,
    style: OverlayStyle,
    position: OverlayPosition,
    language: &'a str,
    ui_language: UiLanguage,
    message: &'a str,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Diktor")
        .inner_size(300.0, 60.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        // иначе WebKit может остановить анимацию, посчитав окно закрытым другими
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .build()?;
    window.set_ignore_cursor_events(true)?;
    platform::setup_overlay(&window);
    Ok(())
}

pub fn show(app: &AppHandle, settings: &Settings) {
    if settings.overlay {
        present(app, settings, Phase::Recording, "");
    }
}

/// Ошибка видна, даже если плашка выключена: иначе непонятно, почему нет текста.
pub fn fail(app: &AppHandle, settings: &Settings, message: &str) {
    present(app, settings, Phase::Error, message);
    hide_after(app, ERROR_SHOWN);
}

/// Как и ошибка, видно всегда: иначе непонятно, куда делся текст.
pub fn notice(app: &AppHandle, settings: &Settings, message: &str) {
    present(app, settings, Phase::Notice, message);
    hide_after(app, NOTICE_SHOWN);
}

pub fn phase(app: &AppHandle, phase: Phase) {
    let _ = app.emit_to(LABEL, "overlay:phase", phase);
}

pub fn text(app: &AppHandle, text: &str) {
    let _ = app.emit_to(LABEL, "overlay:text", text);
}

/// Приложение, в котором текст появится после возвращения; `None`: человек уже там.
pub fn away(app: &AppHandle, name: Option<&str>) {
    let _ = app.emit_to(LABEL, "overlay:away", name);
}

pub fn hide(app: &AppHandle) {
    hide_after(app, Duration::ZERO);
}

fn present(app: &AppHandle, settings: &Settings, phase: Phase, message: &str) {
    SHOWN.fetch_add(1, Ordering::AcqRel);
    let style = if matches!(phase, Phase::Error | Phase::Notice) { OverlayStyle::Wide } else { settings.overlay_style };
    let view = View { phase, style, position: settings.overlay_position, language: &settings.language, ui_language: settings.ui_language, message };
    let _ = app.emit_to(LABEL, "overlay:show", view);
    let position = settings.overlay_position;
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(LABEL) {
            let _ = place(&window, style, position);
            platform::show_overlay(&window);
        }
    });
}

fn hide_after(app: &AppHandle, delay: Duration) {
    let (app, shown) = (app.clone(), SHOWN.load(Ordering::Acquire));
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let current = || SHOWN.load(Ordering::Acquire) == shown;
        if current() {
            phase(&app, Phase::Hidden);
            std::thread::sleep(FADE);
        }
        if current() {
            if let Some(window) = app.get_webview_window(LABEL) {
                let _ = window.hide();
            }
        }
    });
}

/// Экран, на котором сейчас курсор мыши.
fn place(window: &WebviewWindow, style: OverlayStyle, position: OverlayPosition) -> tauri::Result<()> {
    let cursor = window.cursor_position()?;
    let monitor = window.available_monitors()?.into_iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        let inside = |v: f64, from: i32, len: u32| v >= from as f64 && v < from as f64 + len as f64;
        inside(cursor.x, p.x, s.width) && inside(cursor.y, p.y, s.height)
    });
    let Some(monitor) = monitor.or(window.primary_monitor()?) else { return Ok(()) };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let area_width = area.size.width as f64 / scale;

    // размеры вместе с полями под тень
    let (width, height) = match style {
        OverlayStyle::Flat => (380.0, 64.0),
        // капсула становится шире, когда на ней появляется имя приложения
        OverlayStyle::Compact => (380.0, 74.0),
        OverlayStyle::Wide => (660.0_f64.min(area_width), 160.0),
        OverlayStyle::Edge => (area_width, 72.0),
    };
    let (w, h) = ((width * scale) as i32, (height * scale) as i32);
    let gap = if style == OverlayStyle::Edge { 0 } else { (6.0 * scale) as i32 };
    let x = area.position.x + (area.size.width as i32 - w) / 2;
    let y = match position {
        OverlayPosition::Bottom => area.position.y + area.size.height as i32 - h - gap,
        OverlayPosition::Top => area.position.y + gap,
    };
    window.set_size(LogicalSize::new(width, height))?;
    window.set_position(PhysicalPosition::new(x, y))
}

/// Превращает звук в кадры осциллограммы.
pub struct Scope {
    app: Option<AppHandle>,
    pending: Mutex<Vec<f32>>,
}

impl Scope {
    pub fn new(app: &AppHandle, visible: bool) -> Scope {
        Scope { app: visible.then(|| app.clone()), pending: Mutex::new(Vec::new()) }
    }

    pub fn push(&self, pcm: &[f32]) {
        let Some(app) = &self.app else { return };
        let mut pending = self.pending.lock().unwrap();
        pending.extend_from_slice(pcm);
        while pending.len() >= POINTS * PER_POINT {
            let frame: Vec<f32> = pending.drain(..POINTS * PER_POINT).collect();
            let _ = app.emit_to(LABEL, "overlay:scope", points(&frame));
        }
    }
}

/// Самое громкое значение каждого отрезка, со знаком: форма волны сохраняется, пики не теряются.
fn points(frame: &[f32]) -> Vec<f32> {
    let loudest = |c: &[f32]| c.iter().copied().fold(0.0f32, |m, x| if x.abs() > m.abs() { x } else { m });
    frame.chunks(PER_POINT).map(|c| (loudest(c) * 1000.0).round() / 1000.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_keeps_peaks_and_signs() {
        let mut frame = vec![0.0; POINTS * PER_POINT];
        frame[3] = -0.5;
        frame[9] = 0.25;
        let p = points(&frame);
        assert_eq!(p.len(), POINTS);
        assert_eq!(p[..3], [-0.5, 0.25, 0.0]);
    }
}
