//! Язык интерфейса для меню и сообщений. Экраны переводятся в `ui/src/i18n.svelte.js`.

use std::sync::atomic::{AtomicBool, Ordering};

use stt_core::settings::UiLanguage;

static ENGLISH: AtomicBool = AtomicBool::new(true);

pub fn set(language: UiLanguage) {
    ENGLISH.store(language == UiLanguage::En, Ordering::Relaxed);
}

pub fn tr(ru: &'static str, en: &'static str) -> &'static str {
    if ENGLISH.load(Ordering::Relaxed) { en } else { ru }
}
