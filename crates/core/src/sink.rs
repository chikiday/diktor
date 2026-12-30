//! Превращает «каким должен быть текст» в правки поля ввода: сколько стереть и что дописать.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub backspaces: usize,
    pub insert: String,
}

impl Edit {
    pub fn is_empty(&self) -> bool {
        self.backspaces == 0 && self.insert.is_empty()
    }
}

/// Помнит, что уже напечатано, чтобы исправлять только изменившийся хвост.
#[derive(Default)]
pub struct Sink {
    /// Напечатанное после последней «заморозки».
    typed: String,
    /// Сколько слов диктовки заморожено: их больше нельзя стирать.
    frozen: usize,
}

impl Sink {
    pub fn update(&mut self, target: &str) -> Edit {
        let target = self.live_part(target);
        let old: Vec<&str> = self.typed.graphemes(true).collect();
        let new: Vec<&str> = target.graphemes(true).collect();
        let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let edit = Edit { backspaces: old.len() - same, insert: new[same..].concat() };
        self.typed = target;
        edit
    }

    /// Человек щёлкнул мышью, нажал клавишу или сменил окно: курсор мог уйти. Всё напечатанное
    /// остаётся как есть, дальше только дописываем.
    pub fn freeze(&mut self) {
        self.frozen += units(&self.typed).count();
        self.typed.clear();
    }

    /// Есть ли в `target` то, чего ещё нет в поле.
    pub fn behind(&self, target: &str) -> bool {
        self.live_part(target) != self.typed
    }

    /// Отмена: стереть всё, что ещё можно безопасно стереть.
    pub fn undo(&mut self) -> Edit {
        let backspaces = self.typed.graphemes(true).count();
        self.typed.clear();
        Edit { backspaces, insert: String::new() }
    }

    fn live_part(&self, target: &str) -> String {
        if self.frozen == 0 {
            return target.to_string();
        }
        let end = units(target).nth(self.frozen - 1).map_or(target.len(), |u| u.end);
        let rest = &target[end..];
        if rest.trim().is_empty() { String::new() } else { rest.to_string() }
    }
}

/// Слова вместе с их знаками препинания. В письме без пробелов единицей служит один знак.
fn units(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut graphemes = text.grapheme_indices(true).peekable();
    std::iter::from_fn(move || {
        let (start, first) = graphemes.find(|(_, g)| !g.trim().is_empty())?;
        let mut end = start + first.len();
        if !solid(first) {
            while let Some((i, g)) = graphemes.next_if(|(_, g)| !g.trim().is_empty() && !solid(g)) {
                end = i + g.len();
            }
        }
        Some(start..end)
    })
}

/// Письменности без пробелов между словами: тайская, лаосская, бирманская, кхмерская, китайская и японская.
fn solid(grapheme: &str) -> bool {
    let c = grapheme.chars().next().map_or(0, u32::from);
    matches!(c, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3000..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF | 0xFF00..=0xFF65 | 0x20000..=0x3FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(backspaces: usize, insert: &str) -> Edit {
        Edit { backspaces, insert: insert.into() }
    }

    #[test]
    fn types_only_the_difference() {
        let mut s = Sink::default();
        assert_eq!(s.update("Привет"), edit(0, "Привет"));
        assert_eq!(s.update("Привет мир"), edit(0, " мир"));
        assert_eq!(s.update("Привет, мир!"), edit(4, ", мир!"));
        assert!(s.update("Привет, мир!").is_empty());
    }

    #[test]
    fn counts_graphemes_not_code_points() {
        let mut s = Sink::default();
        s.update("и\u{306} 👨‍👩‍👧");
        assert_eq!(s.update(""), edit(3, ""));
    }

    #[test]
    fn frozen_text_is_never_erased() {
        let mut s = Sink::default();
        s.update("один два");
        s.freeze();
        assert!(s.update("один двадцать").is_empty());
        assert_eq!(s.update("один двадцать три"), edit(0, " три"));
        assert_eq!(s.update("один двадцать триста"), edit(0, "ста"));
        assert_eq!(s.undo(), edit(7, ""));
    }

    #[test]
    fn freezes_text_without_spaces() {
        let mut s = Sink::default();
        s.update("今天天气");
        s.freeze();
        assert!(s.update("今天天气").is_empty());
        assert_eq!(s.update("今天天气很好。"), edit(0, "很好。"));
        assert_eq!(s.update("今天天气很好吗？"), edit(1, "吗？"));
        s.freeze();
        assert_eq!(s.update("今天天气很好吗？OK then"), edit(0, "OK then"));
    }

    #[test]
    fn keeps_the_space_at_the_end_after_freezing() {
        let mut s = Sink::default();
        s.update("один");
        s.freeze();
        assert_eq!(s.update("один два "), edit(0, " два "));
    }

    #[test]
    fn applying_edits_reproduces_the_target() {
        let steps = ["", "Это", "Эта", "Эта модель", "Эта модель,", "Это модели, да.", "Это"];
        let mut s = Sink::default();
        let mut field = String::new();
        for step in steps {
            let e = s.update(step);
            let mut g: Vec<&str> = field.graphemes(true).collect();
            g.truncate(g.len() - e.backspaces);
            field = g.concat() + &e.insert;
            assert_eq!(field, step);
        }
    }
}
