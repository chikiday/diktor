//! Поле, в которое идёт диктовка. Закрепляется за приложением, где прозвучало первое слово: если человек
//! ушёл в другое, текст копится и печатается после возвращения.

use std::time::{Duration, Instant};

use crate::sink::{Edit, Sink};

/// После возвращения приложению нужно время, чтобы вернуть курсор в поле.
const SETTLE: Duration = Duration::from_millis(250);

pub struct Field {
    sink: Sink,
    /// Приложение (pid), в котором печатаем; `None`: система его не назвала.
    home: Option<i32>,
    /// `false`: печатать там, где курсор, даже если приложение сменилось.
    wait: bool,
    /// Первое слово уже прозвучало, приложение больше не меняется.
    anchored: bool,
    away: bool,
    back_since: Option<Instant>,
    target: String,
    /// `target` ещё не напечатан.
    unsent: bool,
}

impl Field {
    pub fn new(front: Option<i32>, wait: bool) -> Field {
        Field {
            sink: Sink::default(),
            home: front,
            wait,
            anchored: false,
            away: false,
            back_since: None,
            target: String::new(),
            unsent: false,
        }
    }

    /// Прозвучало слово. До первого можно было спокойно перейти в нужное окно.
    pub fn heard(&mut self, front: Option<i32>) {
        if !self.anchored {
            self.home = front;
            self.anchored = true;
        }
    }

    /// Каким должен стать весь текст диктовки.
    pub fn set(&mut self, target: &str) {
        self.unsent |= self.target != target;
        self.target = target.into();
    }

    /// Вызывать почаще: возвращает правку, когда её можно печатать.
    pub fn step(&mut self, front: Option<i32>, now: Instant) -> Option<Edit> {
        if !self.here(front, now) || !std::mem::take(&mut self.unsent) {
            return None;
        }
        Some(self.sink.update(&self.target)).filter(|e| !e.is_empty())
    }

    /// Отмена: стереть напечатанное, если оно перед курсором.
    pub fn undo(&mut self, front: Option<i32>, now: Instant) -> Option<Edit> {
        if !self.here(front, now) {
            return None;
        }
        Some(self.sink.undo()).filter(|e| !e.is_empty())
    }

    /// Человек щёлкнул мышью или нажал клавишу: курсор мог уйти.
    pub fn touched(&mut self) {
        self.sink.freeze();
    }

    pub fn home(&self) -> Option<i32> {
        self.home
    }

    pub fn away(&self) -> bool {
        self.away
    }

    /// Есть текст, который ждёт возвращения.
    pub fn waiting(&self) -> bool {
        self.away && self.unsent && self.sink.behind(&self.target)
    }

    fn here(&mut self, front: Option<i32>, now: Instant) -> bool {
        if front != self.home {
            // в другом окне стирать нечего, а после возвращения курсор может стоять уже не там
            self.sink.freeze();
            self.back_since = None;
            self.away = self.wait && self.anchored;
            if !self.away {
                self.home = front;
            }
        } else if self.away {
            let since = *self.back_since.get_or_insert(now);
            self.away = now.duration_since(since) < SETTLE;
        }
        !self.away
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use unicode_segmentation::UnicodeSegmentation;

    const NOTES: Option<i32> = Some(1);
    const CHAT: Option<i32> = Some(2);

    /// Приложения с полями ввода; печать идёт в активное, как в системе.
    struct Desk {
        field: Field,
        front: Option<i32>,
        now: Instant,
        texts: HashMap<Option<i32>, String>,
    }

    impl Desk {
        fn new(wait: bool) -> Desk {
            Desk { field: Field::new(NOTES, wait), front: NOTES, now: Instant::now(), texts: HashMap::new() }
        }

        fn print(&mut self, edit: Option<Edit>) {
            let Some(edit) = edit else { return };
            let text = self.texts.entry(self.front).or_default();
            let mut g: Vec<&str> = text.graphemes(true).collect();
            g.truncate(g.len() - edit.backspaces);
            *text = g.concat() + &edit.insert;
        }

        fn wait(&mut self, ms: u64) {
            self.now += Duration::from_millis(ms);
            let edit = self.field.step(self.front, self.now);
            self.print(edit);
        }

        fn say(&mut self, text: &str) {
            self.field.heard(self.front);
            self.field.set(text);
            self.wait(30);
        }

        fn go(&mut self, app: Option<i32>) {
            self.front = app;
            self.wait(30);
        }

        fn text(&self, app: Option<i32>) -> &str {
            self.texts.get(&app).map_or("", |s| s)
        }
    }

    #[test]
    fn text_waits_for_the_return() {
        let mut d = Desk::new(true);
        d.say("один");
        d.go(CHAT);
        d.say("один два");
        d.say("один два три");
        assert_eq!((d.text(NOTES), d.text(CHAT)), ("один", ""));
        assert!(d.field.waiting());

        d.go(NOTES);
        assert_eq!(d.text(NOTES), "один", "курсор ещё не вернулся в поле");
        d.wait(300);
        assert_eq!((d.text(NOTES), d.text(CHAT)), ("один два три", ""));
        assert!(!d.field.waiting() && !d.field.away());
        d.say("один два три, четыре");
        assert_eq!(d.text(NOTES), "один два три, четыре");
    }

    #[test]
    fn nothing_to_wait_for_when_all_words_are_typed() {
        let mut d = Desk::new(true);
        d.say("один два");
        d.go(CHAT);
        d.say("один два. ");
        assert!(d.field.away() && !d.field.waiting());
    }

    #[test]
    fn passing_by_does_not_count_as_return() {
        let mut d = Desk::new(true);
        d.say("один");
        d.go(CHAT);
        d.say("один два");
        d.go(NOTES);
        d.go(Some(3));
        d.wait(300);
        d.go(NOTES);
        assert_eq!(d.text(NOTES), "один");
        d.wait(300);
        assert_eq!(d.text(NOTES), "один два");
    }

    #[test]
    fn leaving_before_the_first_word_changes_the_target() {
        let mut d = Desk::new(true);
        d.go(CHAT);
        d.say("привет");
        d.go(NOTES);
        d.say("привет всем");
        d.go(CHAT);
        d.wait(300);
        assert_eq!((d.text(NOTES), d.text(CHAT)), ("", "привет всем"));
    }

    #[test]
    fn text_typed_only_at_the_end_still_goes_to_the_first_app() {
        let mut d = Desk::new(true);
        d.field.heard(NOTES);
        d.go(CHAT);
        d.field.set("всё сразу");
        d.wait(30);
        assert_eq!(d.text(CHAT), "");
        d.go(NOTES);
        d.wait(300);
        assert_eq!(d.text(NOTES), "всё сразу");
    }

    #[test]
    fn follows_the_cursor_when_asked() {
        let mut d = Desk::new(false);
        d.say("один");
        d.go(CHAT);
        d.say("один два");
        assert_eq!((d.text(NOTES), d.text(CHAT)), ("один", " два"));
        assert!(!d.field.away());
    }

    #[test]
    fn cancelling_elsewhere_erases_nothing() {
        let mut d = Desk::new(true);
        d.texts.insert(CHAT, "чужое".into());
        d.say("один");
        d.go(CHAT);
        d.say("один два");
        let edit = d.field.undo(d.front, d.now);
        d.print(edit);
        assert_eq!((d.text(NOTES), d.text(CHAT)), ("один", "чужое"));
    }

    #[test]
    fn cancelling_in_place_erases_the_text() {
        let mut d = Desk::new(true);
        d.say("один два");
        let edit = d.field.undo(d.front, d.now);
        d.print(edit);
        assert_eq!(d.text(NOTES), "");
    }
}
