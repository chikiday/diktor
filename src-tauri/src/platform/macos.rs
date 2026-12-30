use std::ffi::CStr;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::Bool;
use objc2_app_kit::{
    NSEvent, NSEventMask, NSEventType, NSRunningApplication, NSWindow, NSWindowCollectionBehavior, NSWorkspace,
};
use objc2_application_services::{kAXTrustedCheckOptionPrompt, AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFDictionary};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
};
use stt_core::sink::Edit;
use tauri::{ActivationPolicy, AppHandle, WebviewWindow};

use super::{Access, FrontApp, Permission, Permissions, UserInput};

/// Метка наших событий, чтобы не принять собственную печать за действия человека.
const OURS: i64 = 0x4449_4b54;
const KEY_BACKSPACE: u16 = 51;
/// Больше за одно событие система не принимает (в единицах UTF-16).
const UNICODE_CHUNK: usize = 20;
/// Пауза между событиями: без неё часть приложений теряет символы.
const KEY_GAP: Duration = Duration::from_micros(1200);

pub fn permissions() -> Permissions {
    let microphone = match unsafe { AVMediaTypeAudio.map(|t| AVCaptureDevice::authorizationStatusForMediaType(t)) } {
        Some(AVAuthorizationStatus::Authorized) => Access::Granted,
        Some(AVAuthorizationStatus::NotDetermined) => Access::Unknown,
        _ => Access::Denied,
    };
    let accessibility = if unsafe { AXIsProcessTrusted() } { Access::Granted } else { Access::Denied };
    Permissions { microphone, accessibility }
}

/// Показывает системный запрос; если на него уже отвечали, открывает нужный раздел Системных настроек.
pub fn request(what: Permission) {
    let pane = match what {
        Permission::Microphone => {
            if permissions().microphone == Access::Unknown {
                let done = RcBlock::new(|_: Bool| {});
                if let Some(audio) = unsafe { AVMediaTypeAudio } {
                    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done) };
                }
                return;
            }
            "Privacy_Microphone"
        }
        Permission::Accessibility => {
            // добавляет приложение в список, где остаётся включить переключатель
            let options =
                CFDictionary::from_slices(&[unsafe { kAXTrustedCheckOptionPrompt }], &[CFBoolean::new(true)]);
            unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
            "Privacy_Accessibility"
        }
    };
    let _ = Command::new("/usr/bin/open")
        .arg(format!("x-apple.systempreferences:com.apple.preference.security?{pane}"))
        .status();
}

pub fn type_edit(edit: &Edit) {
    // экран заблокирован: диктовка не должна попасть в поле пароля
    let front = NSWorkspace::sharedWorkspace().frontmostApplication();
    if front.and_then(|a| a.bundleIdentifier()).is_some_and(|id| id.to_string() == "com.apple.loginwindow") {
        return;
    }
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let post = |key: u16, down: bool, text: &[u16]| {
        let event = CGEvent::new_keyboard_event(source.as_deref(), key, down);
        let event = event.as_deref();
        // горячая клавиша может быть ещё зажата: без сброса Option+Backspace стёр бы целое слово
        CGEvent::set_flags(event, CGEventFlags(0));
        CGEvent::set_integer_value_field(event, CGEventField::EventSourceUserData, OURS);
        if !text.is_empty() {
            unsafe { CGEvent::keyboard_set_unicode_string(event, text.len() as _, text.as_ptr()) };
        }
        CGEvent::post(CGEventTapLocation::HIDEventTap, event);
        std::thread::sleep(KEY_GAP);
    };
    for _ in 0..edit.backspaces {
        post(KEY_BACKSPACE, true, &[]);
        post(KEY_BACKSPACE, false, &[]);
    }
    for chunk in utf16_chunks(&edit.insert) {
        post(0, true, &chunk);
        post(0, false, &chunk);
    }
}

/// Режет текст на части, не разрывая символы.
fn utf16_chunks(text: &str) -> Vec<Vec<u16>> {
    let mut chunks = vec![Vec::new()];
    for c in text.chars() {
        let mut buf = [0; 2];
        let units = c.encode_utf16(&mut buf);
        if chunks[chunks.len() - 1].len() + units.len() > UNICODE_CHUNK {
            chunks.push(Vec::new());
        }
        chunks.last_mut().unwrap().extend_from_slice(units);
    }
    chunks.retain(|c| !c.is_empty());
    chunks
}

pub fn front_app() -> Option<FrontApp> {
    // во время записи вызывается много раз в секунду из потока без своего пула
    autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some(FrontApp { pid: app.processIdentifier(), name: app.localizedName().map(|n| n.to_string()) })
    })
}

pub fn is_running(pid: i32) -> bool {
    autoreleasepool(|_| NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some())
}

/// Вызывать из главного потока. Без разрешения «Универсальный доступ» чужие окна не видны,
/// после выдачи разрешения события начинают приходить сами.
pub fn watch_input(handler: impl Fn(UserInput) + 'static) {
    let mask = NSEventMask::FlagsChanged | NSEventMask::KeyDown | NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
    let handler = Arc::new(handler);

    let global = handler.clone();
    let block = RcBlock::new(move |event: NonNull<NSEvent>| {
        if let Some(input) = user_input(unsafe { event.as_ref() }) {
            global(input);
        }
    });
    let outside = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &block);

    // события собственных окон глобальный наблюдатель не получает
    let block = RcBlock::new(move |event: NonNull<NSEvent>| {
        if let Some(input) = user_input(unsafe { event.as_ref() }) {
            handler(input);
        }
        event.as_ptr()
    });
    let inside = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };

    // наблюдатели нужны всё время работы приложения
    std::mem::forget((outside, inside));
}

fn user_input(event: &NSEvent) -> Option<UserInput> {
    if event.CGEvent().is_some_and(|e| CGEvent::integer_value_field(Some(&e), CGEventField::EventSourceUserData) == OURS) {
        return None;
    }
    match event.r#type() {
        NSEventType::FlagsChanged => {
            // биты конкретных клавиш, IOLLEvent.h
            let (name, bit) = match event.keyCode() {
                54 => ("MetaRight", 0x10),
                55 => ("MetaLeft", 0x08),
                56 => ("ShiftLeft", 0x02),
                58 => ("AltLeft", 0x20),
                59 => ("ControlLeft", 0x01),
                60 => ("ShiftRight", 0x04),
                61 => ("AltRight", 0x40),
                62 => ("ControlRight", 0x2000),
                _ => return None,
            };
            Some(UserInput::Modifier(name, event.modifierFlags().0 & bit != 0))
        }
        NSEventType::KeyDown => Some(UserInput::Key),
        _ => Some(UserInput::Click),
    }
}

fn ns_window(window: &WebviewWindow) -> Option<&NSWindow> {
    window.ns_window().ok().and_then(|p| unsafe { p.cast::<NSWindow>().as_ref() })
}

/// Плашка видна на всех рабочих столах и поверх полноэкранных окон. Вызывать из главного потока.
pub fn setup_overlay(window: &WebviewWindow) {
    let Some(ns) = ns_window(window) else { return };
    ns.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    ns.setLevel(objc2_app_kit::NSStatusWindowLevel);
}

/// Показывает, не отбирая фокус у поля ввода. Вызывать из главного потока.
pub fn show_overlay(window: &WebviewWindow) {
    if let Some(ns) = ns_window(window) {
        ns.orderFrontRegardless();
    }
}

/// Значок в Dock и в переключателе приложений.
pub fn show_in_dock(app: &AppHandle, show: bool) {
    let policy = if show { ActivationPolicy::Regular } else { ActivationPolicy::Accessory };
    let _ = app.set_activation_policy(policy);
}

/// Распознавание не должно попасть на медленные ядра.
pub fn prioritize_thread() {
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INITIATED, 0) };
}

pub fn fast_cores() -> usize {
    let name: &CStr = c"hw.perflevel0.physicalcpu";
    let (mut n, mut size) = (0i32, std::mem::size_of::<i32>());
    let r = unsafe {
        libc::sysctlbyname(name.as_ptr(), (&mut n as *mut i32).cast(), &mut size, std::ptr::null_mut(), 0)
    };
    // больше четырёх потоков модель не ускоряют
    if r == 0 && n > 0 { (n as usize).min(4) } else { 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_fit_and_keep_surrogates_together() {
        let text = "Привет, это длинная строка с эмодзи 😀😀😀😀😀 и ещё немного текста";
        let chunks = utf16_chunks(text);
        assert!(chunks.iter().all(|c| c.len() <= UNICODE_CHUNK));
        let back: String = chunks.iter().map(|c| String::from_utf16(c).unwrap()).collect();
        assert_eq!(back, text);
        assert!(utf16_chunks("").is_empty());
    }
}
