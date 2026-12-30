//! Всё, что зависит от ОС. Для Windows нужно написать этот же набор функций (см. `other.rs`).

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(not(target_os = "macos"))]
#[path = "other.rs"]
mod imp;

pub use imp::*;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Granted,
    Denied,
    /// Система ещё не спрашивала.
    Unknown,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    pub microphone: Access,
    /// Печать в чужих окнах и клавиши-модификаторы.
    pub accessibility: Access,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Microphone,
    Accessibility,
}

/// Приложение, в котором сейчас работает человек.
#[derive(Clone, Debug, PartialEq)]
pub struct FrontApp {
    pub pid: i32,
    pub name: Option<String>,
}

/// Что сделал человек (события, созданные нами, сюда не попадают).
#[derive(Clone, Copy, Debug)]
pub enum UserInput {
    /// Клавиша-модификатор: имя как в браузере («AltRight») и нажата ли она.
    Modifier(&'static str, bool),
    Key,
    Click,
}
