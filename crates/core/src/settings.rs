use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::dictionary::Term;

/// Как клавиша управляет записью.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Activation {
    /// Короткое нажатие включает и выключает, удержание пишет, пока держишь.
    #[default]
    Smart,
    Hold,
    Toggle,
}

/// Язык самого приложения, не распознавания.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UiLanguage {
    Ru,
    #[default]
    En,
}

/// Когда текст попадает в поле ввода.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Insertion {
    /// Сразу, с исправлением последних слов.
    #[default]
    Live,
    /// Законченными предложениями, без исправлений.
    Sentences,
    /// Целиком после остановки.
    AtEnd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayStyle {
    /// Тонкая полоска с осциллограммой.
    #[default]
    Flat,
    /// Маленькая капсула со столбиками.
    Compact,
    /// Широкая карточка с осциллограммой, текстом и временем.
    Wide,
    /// Линия во всю ширину экрана.
    Edge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayPosition {
    #[default]
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundTheme {
    #[default]
    Soft,
    Drop,
    Click,
    Chime,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Имя клавиши («AltRight») или сочетание («Ctrl+Shift+KeyD»).
    pub hotkey: String,
    pub activation: Activation,
    /// Esc во время записи отменяет её.
    pub escape_cancels: bool,
    pub insertion: Insertion,
    /// Диктовка закреплена за приложением, где началась: в другом текст ждёт возвращения.
    pub wait_for_return: bool,
    /// Пробел после текста, чтобы следующая диктовка не слиплась с этой.
    pub trailing_space: bool,
    /// Язык речи.
    pub language: String,
    /// Языки, между которыми человек переключается; `language` всегда среди них.
    pub languages: Vec<String>,
    /// Идентификатор микрофона; `None`: системный по умолчанию.
    pub microphone: Option<String>,
    pub overlay: bool,
    pub overlay_style: OverlayStyle,
    pub overlay_position: OverlayPosition,
    pub sound_start: bool,
    pub sound_stop: bool,
    pub sound_theme: SoundTheme,
    /// 0..1
    pub sound_volume: f32,
    pub dictionary: Vec<Term>,
    pub history: bool,
    /// 0: хранить всегда.
    pub history_days: u32,
    /// Значок в Dock и в переключателе приложений; без него остаётся только строка меню.
    pub show_in_dock: bool,
    pub ui_language: UiLanguage,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            hotkey: "AltRight".into(),
            activation: Activation::default(),
            escape_cancels: true,
            insertion: Insertion::default(),
            wait_for_return: true,
            trailing_space: true,
            language: "en".into(),
            languages: ["en", "ru", "uk"].map(String::from).to_vec(),
            microphone: None,
            overlay: true,
            overlay_style: OverlayStyle::default(),
            overlay_position: OverlayPosition::default(),
            sound_start: true,
            sound_stop: true,
            sound_theme: SoundTheme::default(),
            sound_volume: 0.5,
            dictionary: Vec::new(),
            history: true,
            history_days: 0,
            show_in_dock: false,
            ui_language: UiLanguage::default(),
        }
    }
}

impl Settings {
    /// Незнакомые поля пропускаются, недостающие берутся по умолчанию. Испорченный файл откладывается в сторону.
    pub fn load(path: &Path) -> Settings {
        let Ok(bytes) = fs::read(path) else { return Settings::default() };
        let mut settings: Settings = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = fs::rename(path, path.with_extension("broken.json"));
            Settings::default()
        });
        settings.fix_languages();
        settings
    }

    /// Файл настроек можно править руками, а каталог языков может измениться с новой версией.
    fn fix_languages(&mut self) {
        let mut seen = HashSet::new();
        self.languages.retain(|c| catalog::find(c).is_some() && seen.insert(c.clone()));
        if catalog::find(&self.language).is_none() {
            self.language = self.languages.first().cloned().unwrap_or(Settings::default().language);
        }
        if !self.languages.contains(&self.language) {
            self.languages.push(self.language.clone());
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::store::write_private(path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_get_defaults() {
        let s: Settings = serde_json::from_str(r#"{"language":"en","overlayStyle":"wide","unknown":1}"#).unwrap();
        assert_eq!(s.language, "en");
        assert_eq!(s.overlay_style, OverlayStyle::Wide);
        assert_eq!(s.hotkey, "AltRight");
        assert!(s.wait_for_return);
        assert_eq!(s.languages, ["en", "ru", "uk"]);
        assert_eq!(s.ui_language, UiLanguage::En);
    }

    #[test]
    fn languages_always_contain_the_current_one() {
        let fixed = |language: &str, languages: &[&str]| {
            let languages = languages.iter().map(|s| s.to_string()).collect();
            let mut s = Settings { language: language.into(), languages, ..Settings::default() };
            s.fix_languages();
            (s.language, s.languages)
        };
        assert_eq!(fixed("fr", &["ru", "ru", "xx"]), ("fr".into(), vec!["ru".into(), "fr".into()]));
        assert_eq!(fixed("xx", &["de"]), ("de".into(), vec!["de".into()]));
        assert_eq!(fixed("xx", &[]), ("en".into(), vec!["en".into()]));
    }
}
