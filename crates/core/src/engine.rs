//! Обёртка над tinyasr: звук 16 кГц на входе, готовый текст на выходе.

use std::path::Path;

use tinyasr::{Event, Models, Options, Session, Word};

use crate::dictionary::{self, Term};
use crate::region::Region;

pub const SAMPLE_RATE: u32 = tinyasr::SAMPLE_RATE;

/// Тишина перед записью. Без неё детектор речи может открыться поздно и съесть первое слово,
/// если человек заговорил одновременно с нажатием клавиши (dkaraush/tinyasr, issue 107).
const LEAD_IN: usize = SAMPLE_RATE as usize / 2;

pub struct Engine {
    models: Models,
}

impl Engine {
    pub fn load(asr: &Path, vad: &Path, threads: usize) -> Result<Engine, String> {
        let mut models = Models::load_file(asr, vad).map_err(str::to_string)?;
        models.set_threads(threads);
        Ok(Engine { models })
    }

    pub fn languages(&self) -> Vec<String> {
        self.models.langs().into_iter().map(str::to_string).collect()
    }

    pub fn dictation(&self, lang: &str, terms: &[Term]) -> Result<Dictation<'_>, String> {
        let mut session = Session::new(&self.models, lang, Options::default())?;
        let phrases = dictionary::hints(terms);
        session.set_context_phrases(&phrases, 0.0);
        session.push(&[0.0; LEAD_IN]);
        Ok(Dictation { session, terms: terms.to_vec(), region: Region::default(), committed: Vec::new(), partial: Vec::new() })
    }
}

/// Текст диктовки на текущий момент.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transcript {
    /// Законченные предложения: больше не изменятся.
    pub settled: String,
    /// Весь текст вместе с ещё не окончательными словами.
    pub full: String,
}

pub struct Dictation<'m> {
    session: Session<'m>,
    terms: Vec<Term>,
    region: Region,
    committed: Vec<Word>,
    partial: Vec<Word>,
}

impl Dictation<'_> {
    /// Возвращает текст, если он изменился.
    pub fn push(&mut self, pcm: &[f32]) -> Option<Transcript> {
        let events = self.session.push(pcm);
        self.apply(events).then(|| self.transcript())
    }

    pub fn finish(mut self) -> Transcript {
        let events = self.session.finish();
        self.apply(events);
        self.partial = self.region.leftover();
        self.transcript()
    }

    fn apply(&mut self, events: Vec<Event>) -> bool {
        let mut changed = false;
        for event in events {
            match event {
                Event::Commit(words) => self.committed.extend(self.region.commit(words)),
                Event::Replace(words) => self.committed = words,
                Event::Partial { open, tail } => {
                    self.partial = self.region.partial(open.into_iter().chain(tail).collect());
                }
                Event::Eou { .. } => continue,
            }
            changed = true;
        }
        changed
    }

    fn transcript(&self) -> Transcript {
        let settled = join(self.committed.iter());
        let full = join(self.committed.iter().chain(&self.partial));
        Transcript {
            settled: dictionary::apply(&self.terms, &settled),
            full: dictionary::apply(&self.terms, drop_ellipsis(&full)),
        }
    }
}

fn join<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    let mut out = String::new();
    for w in words {
        if !out.is_empty() && !w.join {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out
}

/// Модель ставит «...» на последнем слове, когда считает, что мысль не закончена.
/// При диктовке это выглядит как мусор: многоточие то появляется, то исчезает.
fn drop_ellipsis(text: &str) -> &str {
    text.strip_suffix("...").or_else(|| text.strip_suffix('…')).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word { text: text.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn joins_words() {
        let ws = [word("Привет,", false), word("мир", false), word("!", true)];
        assert_eq!(join(ws.iter()), "Привет, мир!");
    }

    #[test]
    fn only_trailing_ellipsis_is_dropped() {
        assert_eq!(drop_ellipsis("ну... ладно..."), "ну... ладно");
        assert_eq!(drop_ellipsis("Готово."), "Готово.");
    }
}
