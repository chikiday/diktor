//! Один поток ведёт диктовку от нажатия клавиши до готового текста.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use stt_core::catalog;
use stt_core::field::Field;
use stt_core::history::Entry;
use stt_core::settings::Insertion;
use stt_core::{Dictation, Engine, Settings};
use tauri::{AppHandle, Manager};

use crate::audio::{self, Input};
use crate::i18n::tr;
use crate::overlay::{self, Phase, Scope};
use crate::platform::{self, Access};
use crate::sound::{self, Cue};
use crate::{hotkey, tray, windows, App};

/// Клавишу часто отпускают на последнем слоге, поэтому микрофон работает ещё немного.
const TAIL: Duration = Duration::from_millis(250);
/// Забытая запись останавливается сама, если столько времени нет новых слов.
const IDLE_LIMIT: Duration = Duration::from_secs(180);
/// Как часто проверять, не вернулся ли человек в приложение, где ждёт текст.
const RETURN_POLL: Duration = Duration::from_millis(120);
/// Позже текст в поле был бы уже неожиданностью; он остаётся в истории и в меню.
const RETURN_LIMIT: Duration = Duration::from_secs(600);

enum Msg {
    /// Заранее загрузить модель выбранного языка.
    Prepare,
    Start,
    Stop,
    Cancel,
    /// Человек нажал клавишу или щёлкнул мышью.
    Touched,
    Input(Input),
}

pub struct Recorder {
    tx: Sender<Msg>,
    recording: AtomicBool,
}

impl Recorder {
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Acquire)
    }

    pub fn prepare(&self) {
        let _ = self.tx.send(Msg::Prepare);
    }

    pub fn start(&self) {
        if !self.recording.swap(true, Ordering::AcqRel) {
            let _ = self.tx.send(Msg::Start);
        }
    }

    pub fn stop(&self) {
        if self.recording.swap(false, Ordering::AcqRel) {
            let _ = self.tx.send(Msg::Stop);
        }
    }

    pub fn cancel(&self) {
        if self.recording.swap(false, Ordering::AcqRel) {
            let _ = self.tx.send(Msg::Cancel);
        }
    }

    pub fn touched(&self) {
        if self.is_recording() {
            let _ = self.tx.send(Msg::Touched);
        }
    }
}

/// Возвращает управление записью и функцию, которая запускает её поток.
pub fn create() -> (Recorder, impl FnOnce(AppHandle)) {
    let (tx, rx) = channel();
    let recorder = Recorder { tx: tx.clone(), recording: AtomicBool::new(false) };
    let run = move |app: AppHandle| {
        std::thread::Builder::new()
            .name("dictation".into())
            .spawn(move || {
                platform::prioritize_thread();
                let mut worker = Worker { app, tx, rx, again: false, waiting: Vec::new() };
                let mut loaded = None;
                worker.prepare(&mut loaded);
                while let Some(msg) = worker.next() {
                    match msg {
                        Msg::Start => {
                            worker.dictate(&mut loaded);
                            while std::mem::take(&mut worker.again) {
                                worker.dictate(&mut loaded);
                            }
                            // язык могли сменить во время записи
                            worker.prepare(&mut loaded);
                        }
                        Msg::Prepare => worker.prepare(&mut loaded),
                        _ => {}
                    }
                }
            })
            .expect("поток диктовки");
    };
    (recorder, run)
}

/// В памяти только модель выбранного языка.
struct Loaded {
    file: &'static str,
    engine: Engine,
}

fn load<'a>(app: &AppHandle, language: &str, loaded: &'a mut Option<Loaded>) -> Result<&'a Engine, String> {
    let failed = tr("Модель не загрузилась", "The speech model failed to load");
    let (model, _) = catalog::find(language).ok_or(failed)?;
    if loaded.as_ref().is_none_or(|l| l.file != model.file) {
        *loaded = None;
        let models = &app.state::<App>().languages.models;
        let path = models.path(model).ok_or_else(|| {
            tr("Модель этого языка не скачана: добавьте его в настройках", "This language is not downloaded: add it in settings")
        })?;
        let engine = Engine::load(&path, &models.vad(), platform::fast_cores()).map_err(|e| format!("{failed}: {e}"))?;
        *loaded = Some(Loaded { file: model.file, engine });
    }
    loaded.as_ref().map(|l| &l.engine).ok_or_else(|| failed.into())
}

enum End {
    Finished,
    Cancelled,
}

struct Worker {
    app: AppHandle,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Клавишу нажали снова, пока дописывалась прошлая диктовка.
    again: bool,
    /// Законченные диктовки, которые ждут возвращения в своё приложение.
    waiting: Vec<Waiting>,
}

struct Waiting {
    field: Field,
    until: Instant,
}

impl Worker {
    /// Следующая команда. Пока её нет, печатает то, чего человек дождался.
    fn next(&mut self) -> Option<Msg> {
        while !self.waiting.is_empty() {
            match self.rx.recv_timeout(RETURN_POLL) {
                Ok(msg) => return Some(msg),
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => {
                    if self.deliver() {
                        overlay::hide(&self.app);
                    }
                }
            }
        }
        self.rx.recv().ok()
    }

    /// Печатает диктовки, в чьё приложение человек вернулся. Возвращает, было ли что печатать.
    fn deliver(&mut self) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        let (front, now) = (front(), Instant::now());
        let (mut typed, mut lost) = (false, false);
        self.waiting.retain_mut(|w| {
            if let Some(edit) = w.field.step(front, now) {
                platform::type_edit(&edit);
                typed = true;
            }
            let expired = now >= w.until || !w.field.home().is_none_or(platform::is_running);
            lost |= w.field.waiting() && expired;
            w.field.waiting() && !expired
        });
        // во время новой записи плашка занята, а текст всё равно есть в истории и в меню
        if lost && !self.app.state::<App>().recorder.is_recording() {
            self.not_inserted();
        }
        typed
    }

    fn not_inserted(&self) {
        let message = tr(
            "Текст не вставлен. Его можно взять в меню «Диктора»: «Скопировать последний текст»",
            "The text was not inserted. To get it, choose “Copy last text” in the Diktor menu",
        );
        overlay::notice(&self.app, &self.app.state::<App>().settings(), message);
    }

    /// Диктовка окончена, но человек сейчас в другом приложении.
    fn keep(&mut self, field: Field, name: Option<&str>, settings: &Settings) {
        if !field.home().is_none_or(platform::is_running) {
            self.not_inserted();
            return;
        }
        if front() == field.home() {
            // только что вернулся: текст появится через мгновение
            overlay::hide(&self.app);
        } else {
            overlay::notice(&self.app, settings, &tr("Текст вставится, когда вы вернётесь в {}", "The text will be inserted when you return to {}")
                .replace("{}", name.unwrap_or(tr("исходное приложение", "the original app"))));
        }
        self.waiting.push(Waiting { field, until: Instant::now() + RETURN_LIMIT });
    }

    /// Запись закончилась сама, а не по команде. После команды флаг уже снят, и трогать его нельзя:
    /// он может относиться к следующей записи.
    fn ended_by_itself(&self) {
        self.app.state::<App>().recorder.recording.store(false, Ordering::Release);
    }

    /// Ошибку человек увидит, когда начнёт запись.
    fn prepare(&self, loaded: &mut Option<Loaded>) {
        let language = self.app.state::<App>().settings().language;
        let _ = load(&self.app, &language, loaded);
    }

    fn dictate(&mut self, loaded: &mut Option<Loaded>) {
        let app = self.app.clone();
        let state = app.state::<App>();
        let settings = state.settings();

        let access = platform::permissions();
        let testing = cfg!(debug_assertions) && std::env::var_os("DIKTOR_TEST_WAV").is_some();
        if !testing && (access.microphone != Access::Granted || access.accessibility != Access::Granted) {
            self.ended_by_itself();
            windows::open_settings(&app, "permissions");
            return;
        }
        if let Err(e) = self.try_dictate(loaded, &settings) {
            self.ended_by_itself();
            overlay::fail(&app, &settings, &e);
        }
        hotkey::release_escape(&app);
        tray::set_recording(&app, false);
    }

    fn try_dictate(&mut self, loaded: &mut Option<Loaded>, settings: &Settings) -> Result<(), String> {
        let app = self.app.clone();
        let engine = load(&app, &settings.language, loaded)?;
        let mut dictation = engine.dictation(&settings.language, &settings.dictionary)?;

        overlay::show(&app, settings);
        tray::set_recording(&app, true);
        if settings.escape_cancels {
            hotkey::capture_escape(&app);
        }

        let (tx, scope) = (self.tx.clone(), Scope::new(&app, settings.overlay));
        let mic = audio::capture(settings.microphone.as_deref(), move |input| {
            if let Input::Audio(pcm) = &input {
                scope.push(pcm);
            }
            let _ = tx.send(Msg::Input(input));
        })?;
        if settings.sound_start {
            sound::play(settings.sound_theme, Cue::Start, settings.sound_volume);
        }

        let begun = Instant::now();
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let mut target = Target::new(settings);

        let end = self.listen(&mut dictation, &mut target, settings);
        drop(mic);
        let seconds = begun.elapsed().as_secs_f32();
        overlay::phase(&app, Phase::Finishing);
        if settings.sound_stop {
            sound::play(settings.sound_theme, Cue::Stop, settings.sound_volume);
        }

        match end {
            End::Cancelled => target.undo(),
            End::Finished => {
                let text = dictation.finish().full;
                if !text.is_empty() {
                    let spaced = catalog::find(&settings.language).is_none_or(|(_, l)| l.spaced);
                    let space = if settings.trailing_space && spaced { " " } else { "" };
                    target.heard();
                    target.field.set(&format!("{text}{space}"));
                    target.step();
                    let name = target.name;
                    self.remember(settings, Entry { id: 0, at, text, seconds, language: settings.language.clone(), app: name.clone() });
                    if target.field.waiting() {
                        self.keep(target.field, name.as_deref(), settings);
                        return Ok(());
                    }
                }
            }
        }
        overlay::hide(&app);
        Ok(())
    }

    fn listen(&mut self, dictation: &mut Dictation, target: &mut Target, settings: &Settings) -> End {
        let mut stop_at: Option<Instant> = None;
        let mut last_word = Instant::now();
        let mut away = false;
        loop {
            let deadline = stop_at.unwrap_or(last_word + IDLE_LIMIT);
            let wait = deadline.saturating_duration_since(Instant::now());
            let first = match self.rx.recv_timeout(wait) {
                Ok(msg) => msg,
                Err(RecvTimeoutError::Timeout) => {
                    if stop_at.is_none() {
                        self.ended_by_itself();
                    }
                    return End::Finished;
                }
                Err(RecvTimeoutError::Disconnected) => return End::Cancelled,
            };
            // распознавание могло отстать от микрофона: весь накопленный звук обрабатывается разом
            let mut pcm = Vec::new();
            for msg in std::iter::once(first).chain(std::iter::from_fn(|| self.rx.try_recv().ok())) {
                match msg {
                    Msg::Input(Input::Audio(chunk)) => pcm.extend(chunk),
                    Msg::Input(Input::Lost) => {
                        if stop_at.is_none() {
                            self.ended_by_itself();
                        }
                        stop_at = Some(Instant::now());
                    }
                    Msg::Stop => stop_at = Some(Instant::now() + TAIL),
                    Msg::Cancel => return End::Cancelled,
                    Msg::Prepare => {}
                    Msg::Touched => target.field.touched(),
                    // следующая запись начнётся сразу после этой; её команды остаются в очереди
                    Msg::Start => {
                        self.again = true;
                        stop_at = Some(Instant::now());
                        break;
                    }
                }
            }
            if let Some(text) = dictation.push(&pcm) {
                last_word = Instant::now();
                overlay::text(&self.app, &text.full);
                if !text.full.is_empty() {
                    target.heard();
                }
                match settings.insertion {
                    Insertion::Live => target.field.set(&text.full),
                    Insertion::Sentences => target.field.set(&text.settled),
                    Insertion::AtEnd => {}
                }
            }
            if self.deliver() {
                // прошлая диктовка напечаталась в это же поле
                target.field.touched();
            }
            target.step();
            if target.field.away() != away {
                away = !away;
                overlay::away(&self.app, away.then(|| target.name.as_deref().unwrap_or("…")));
            }
            if stop_at.is_some_and(|t| Instant::now() >= t) {
                return End::Finished;
            }
        }
    }

    fn remember(&self, settings: &Settings, entry: Entry) {
        let state = self.app.state::<App>();
        *state.last_text.lock().unwrap() = Some(entry.text.clone());
        if settings.history {
            let mut history = state.history.lock().unwrap();
            let now = entry.at;
            if let Err(e) = history.add(entry).and_then(|()| history.expire(settings.history_days, now)) {
                eprintln!("история не сохранена: {e}");
            }
            drop(history);
            windows::history_changed(&self.app);
        }
    }
}

fn front() -> Option<i32> {
    platform::front_app().map(|a| a.pid)
}

/// Поле ввода вместе с именем приложения.
struct Target {
    field: Field,
    name: Option<String>,
    heard: bool,
}

impl Target {
    fn new(settings: &Settings) -> Target {
        Target { field: Field::new(front(), settings.wait_for_return), name: None, heard: false }
    }

    fn heard(&mut self) {
        if !self.heard {
            self.heard = true;
            let app = platform::front_app();
            self.field.heard(app.as_ref().map(|a| a.pid));
            self.name = app.and_then(|a| a.name);
        }
    }

    fn step(&mut self) {
        if let Some(edit) = self.field.step(front(), Instant::now()) {
            platform::type_edit(&edit);
        }
    }

    fn undo(&mut self) {
        if let Some(edit) = self.field.undo(front(), Instant::now()) {
            platform::type_edit(&edit);
        }
    }
}
