//! Заготовка для Windows и остальных систем: собирается, но текст не вставляет.
//!
//! Что понадобится на Windows:
//! - `type_edit`: `SendInput` с `KEYEVENTF_UNICODE` и `VK_BACK`, свои события пометить через `dwExtraInfo`;
//! - `watch_input`: `SetWindowsHookEx(WH_KEYBOARD_LL / WH_MOUSE_LL)`;
//! - `front_app`: `GetForegroundWindow` и `GetWindowThreadProcessId`;
//! - `is_running`: `OpenProcess` и `GetExitCodeProcess`;
//! - `raise_overlay`: стили окна `WS_EX_NOACTIVATE | WS_EX_TOPMOST`.

use stt_core::sink::Edit;
use tauri::{AppHandle, WebviewWindow};

use super::{Access, FrontApp, Permission, Permissions, UserInput};

pub fn permissions() -> Permissions {
    Permissions { microphone: Access::Granted, accessibility: Access::Granted }
}

pub fn request(_: Permission) {}

pub fn type_edit(_: &Edit) {}

pub fn front_app() -> Option<FrontApp> {
    None
}

pub fn is_running(_: i32) -> bool {
    true
}

pub fn watch_input(_: impl Fn(UserInput) + 'static) {}

pub fn setup_overlay(_: &WebviewWindow) {}

pub fn show_overlay(window: &WebviewWindow) {
    let _ = window.show();
}

pub fn show_in_dock(_: &AppHandle, _: bool) {}

pub fn prioritize_thread() {}

pub fn fast_cores() -> usize {
    std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4))
}
