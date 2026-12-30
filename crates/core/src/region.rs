//! Защита от пропавших слов.
//!
//! Модель несколько раз в секунду заново разбирает незаконченное предложение и иногда теряет его начало:
//! «Сегодня мы посмотрим» превращается в «Мы посмотрим», хотя «Сегодня» уже было на экране. Слово, которое
//! держалось несколько обновлений подряд, возвращается на место.

use tinyasr::Word;

/// Сколько обновлений подряд слово должно продержаться, чтобы ему верить.
const TRUSTED: u32 = 3;
/// Насколько время одного и того же слова может сдвинуться между разборами, с.
const SHIFT: f32 = 0.6;

#[derive(Default)]
pub struct Region {
    /// Слова незаконченной части и число обновлений, в которых каждое встретилось.
    seen: Vec<(Word, u32)>,
}

impl Region {
    /// Новая версия незаконченной части.
    pub fn partial(&mut self, words: Vec<Word>) -> Vec<Word> {
        let words = self.restore(words);
        self.seen = words
            .iter()
            .map(|w| (w.clone(), 1 + self.seen.iter().find(|(s, _)| same(s, w)).map_or(0, |(_, n)| *n)))
            .collect();
        words
    }

    /// Предложение закончено: возвращает его слова, забывает всё, что было до его конца.
    pub fn commit(&mut self, words: Vec<Word>) -> Vec<Word> {
        let words = self.restore(words);
        if let Some(end) = words.last().map(|w| w.end) {
            self.seen.retain(|(w, _)| w.start >= end - 0.05);
        }
        words
    }

    /// Запись окончена: слова, которым можно верить, но которые так и не попали в готовый текст.
    pub fn leftover(&mut self) -> Vec<Word> {
        let seen = std::mem::take(&mut self.seen);
        seen.into_iter().filter(|(_, n)| *n >= TRUSTED).map(|(w, _)| w).collect()
    }

    fn restore(&self, mut words: Vec<Word>) -> Vec<Word> {
        let Some(first) = words.first() else { return words };
        let lost: Vec<Word> = self
            .seen
            .iter()
            .take_while(|(w, _)| w.end <= first.start + 0.05)
            .filter(|(w, n)| *n >= TRUSTED && !words.iter().take(3).any(|new| same(w, new)))
            .map(|(w, _)| w.clone())
            .collect();
        if lost.is_empty() {
            return words;
        }
        // без потерянного начала модель написала следующее слово с большой буквы: берём прежнее написание
        if let Some((old, _)) = self.seen.iter().find(|(s, _)| same(s, first)) {
            let lower = old.text.chars().next().is_some_and(char::is_lowercase);
            if lower {
                words[0].text = decapitalize(&words[0].text);
            }
        }
        lost.into_iter().chain(words).collect()
    }
}

fn same(a: &Word, b: &Word) -> bool {
    (a.start - b.start).abs() < SHIFT && norm(&a.text) == norm(&b.text)
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn decapitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |c| c.to_lowercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[(&str, f32)]) -> Vec<Word> {
        list.iter().map(|&(t, s)| Word { text: t.into(), start: s, end: s + 0.3, join: false }).collect()
    }

    fn text(ws: &[Word]) -> String {
        ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    fn after(times: u32, shown: &[(&str, f32)]) -> Region {
        let mut r = Region::default();
        for _ in 0..times {
            r.partial(words(shown));
        }
        r
    }

    const SHOWN: [(&str, f32); 3] = [("Сегодня", 2.5), ("мы", 3.0), ("посмотрим,", 3.4)];

    #[test]
    fn returns_a_lost_start_with_the_right_case() {
        let mut r = after(3, &SHOWN);
        let next = r.partial(words(&[("Мы", 3.0), ("посмотрим,", 3.4), ("насколько", 4.0)]));
        assert_eq!(text(&next), "Сегодня мы посмотрим, насколько");
        assert_eq!(text(&r.commit(words(&[("Мы", 3.1), ("посмотрим.", 3.5)]))), "Сегодня мы посмотрим.");
    }

    #[test]
    fn a_brief_guess_is_not_kept() {
        let mut r = after(2, &[("Роман", 0.5)]);
        assert_eq!(text(&r.partial(words(&[("проверка", 1.0)]))), "проверка");
    }

    #[test]
    fn a_retimed_word_is_not_doubled() {
        let mut r = after(5, &[("Привет", 0.2)]);
        assert_eq!(text(&r.partial(words(&[("Привет,", 0.6), ("мир", 1.0)]))), "Привет, мир");
    }

    #[test]
    fn a_corrected_word_is_replaced() {
        let mut r = after(5, &[("декора", 1.0)]);
        assert_eq!(text(&r.partial(words(&[("диктовки", 1.0)]))), "диктовки");
    }

    #[test]
    fn commit_keeps_only_the_next_sentence() {
        let mut r = after(4, &[("Первое.", 0.5), ("Второе", 2.0)]);
        assert_eq!(text(&r.commit(words(&[("Первое.", 0.5)]))), "Первое.");
        assert_eq!(text(&r.leftover()), "Второе");
        assert!(r.leftover().is_empty());
    }
}
