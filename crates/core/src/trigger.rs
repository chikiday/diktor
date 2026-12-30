//! Что делать при нажатии и отпускании горячей клавиши.

use std::time::{Duration, Instant};

use crate::settings::Activation;

/// Удержание дольше этого в режиме `Smart` означает «писать, пока держу».
const HOLD: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    None,
}

#[derive(Default)]
pub struct Trigger {
    /// Когда нажата клавиша, запустившая текущую запись; `None`, если клавиша отпущена.
    started: Option<Instant>,
}

impl Trigger {
    pub fn press(&mut self, mode: Activation, recording: bool, now: Instant) -> Action {
        if self.started.is_some() && recording {
            return Action::None; // автоповтор
        }
        match (recording, mode) {
            (true, Activation::Hold) => Action::None,
            (true, _) => Action::Stop,
            (false, _) => {
                self.started = Some(now);
                Action::Start
            }
        }
    }

    pub fn release(&mut self, mode: Activation, recording: bool, now: Instant) -> Action {
        let Some(started) = self.started.take() else { return Action::None };
        let stop = match mode {
            Activation::Toggle => false,
            Activation::Hold => true,
            Activation::Smart => now - started >= HOLD,
        };
        if stop && recording { Action::Stop } else { Action::None }
    }

    /// Клавиша запустила запись не позже `within` назад и всё ещё нажата.
    pub fn just_started(&self, within: Duration, now: Instant) -> bool {
        self.started.is_some_and(|t| now - t < within)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    fn run(mode: Activation, held_ms: u64) -> [Action; 4] {
        let (mut t, a) = (Trigger::default(), Instant::now());
        let b = a + Duration::from_millis(held_ms);
        let start = t.press(mode, false, a);
        let release = t.release(mode, true, b);
        let recording = release != Stop;
        let again = t.press(mode, recording, b);
        [start, release, again, t.release(mode, recording, b)]
    }

    #[test]
    fn smart_tap_toggles_and_hold_talks() {
        assert_eq!(run(Activation::Smart, 100), [Start, None, Stop, None]);
        assert_eq!(run(Activation::Smart, 900), [Start, Stop, Start, None]);
    }

    #[test]
    fn hold_and_toggle() {
        assert_eq!(run(Activation::Hold, 50)[..2], [Start, Stop]);
        assert_eq!(run(Activation::Toggle, 5000), [Start, None, Stop, None]);
    }

    #[test]
    fn key_repeat_is_ignored() {
        let (mut t, now) = (Trigger::default(), Instant::now());
        t.press(Activation::Smart, false, now);
        assert_eq!(t.press(Activation::Smart, true, now), None);
    }

    #[test]
    fn a_recording_cancelled_while_held_can_start_again() {
        let (mut t, now) = (Trigger::default(), Instant::now());
        t.press(Activation::Hold, false, now);
        assert_eq!(t.release(Activation::Hold, false, now), None);
        assert_eq!(t.press(Activation::Hold, false, now), Start);
    }
}
