//! Один поток ведёт диктовку от нажатия клавиши до готового текста.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use stt_core::catalog;
use stt_core::history::Entry;
use stt_core::settings::Insertion;
use stt_core::sink::{Edit, Sink};
use stt_core::{Dictation, Engine, Settings, Transcript};
use tauri::{AppHandle, Manager};

use crate::audio::{self, Input};
use crate::i18n::tr;
use crate::overlay::{self, Phase, Scope};
use crate::platform::{self, Access, FrontApp};
use crate::sound::{self, Cue};
use crate::{hotkey, tray, windows, App};

/// Клавишу часто отпускают на последнем слоге, поэтому микрофон работает ещё немного.
const TAIL: Duration = Duration::from_millis(250);
/// Забытая запись останавливается сама, если столько времени нет новых слов.
const IDLE_LIMIT: Duration = Duration::from_secs(180);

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
                let mut worker = Worker { app, tx, rx, again: false };
                let mut loaded = None;
                worker.prepare(&mut loaded);
                while let Ok(msg) = worker.rx.recv() {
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
}

impl Worker {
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
        let mut field = Field { sink: Sink::default(), app: platform::front_app() };
        let target = field.app.clone().and_then(|a| a.name);

        let end = self.listen(&mut dictation, &mut field, settings);
        drop(mic);
        let seconds = begun.elapsed().as_secs_f32();
        overlay::phase(&app, Phase::Finishing);
        if settings.sound_stop {
            sound::play(settings.sound_theme, Cue::Stop, settings.sound_volume);
        }

        match end {
            End::Cancelled => field.type_edit(|s| s.undo()),
            End::Finished => {
                let text = dictation.finish().full;
                if !text.is_empty() {
                    let spaced = catalog::find(&settings.language).is_none_or(|(_, l)| l.spaced);
                    let space = if settings.trailing_space && spaced { " " } else { "" };
                    field.type_edit(|s| s.update(&format!("{text}{space}")));
                    self.remember(settings, Entry { id: 0, at, text, seconds, language: settings.language.clone(), app: target });
                }
            }
        }
        overlay::hide(&app);
        Ok(())
    }

    fn listen(&mut self, dictation: &mut Dictation, field: &mut Field, settings: &Settings) -> End {
        let mut stop_at: Option<Instant> = None;
        let mut last_word = Instant::now();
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
                    Msg::Touched => field.sink.freeze(),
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
                field.show(&text, settings.insertion);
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

/// Поле ввода, в которое идёт диктовка.
struct Field {
    sink: Sink,
    app: Option<FrontApp>,
}

impl Field {
    fn show(&mut self, text: &Transcript, mode: Insertion) {
        match mode {
            Insertion::Live => self.type_edit(|s| s.update(&text.full)),
            Insertion::Sentences => self.type_edit(|s| s.update(&text.settled)),
            Insertion::AtEnd => {}
        }
    }

    fn type_edit(&mut self, edit: impl FnOnce(&mut Sink) -> Edit) {
        // в другом окне стирать уже нечего: дальше только дописываем
        let now = platform::front_app();
        if now.as_ref().map(|a| a.pid) != self.app.as_ref().map(|a| a.pid) {
            self.sink.freeze();
            self.app = now;
        }
        let edit = edit(&mut self.sink);
        if !edit.is_empty() {
            platform::type_edit(&edit);
        }
    }
}
