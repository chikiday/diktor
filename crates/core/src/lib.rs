//! Ядро диктовки без привязки к ОС и к интерфейсу.

pub mod catalog;
pub mod dictionary;
pub mod engine;
pub mod field;
pub mod history;
pub mod models;
mod region;
pub mod resample;
pub mod settings;
pub mod sink;
mod store;
pub mod trigger;

pub use dictionary::Term;
pub use engine::{Dictation, Engine, Transcript};
pub use settings::Settings;
