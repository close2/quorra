//! An errand carried out where no document is on the screen: on the start page, and for
//! `--errand <word> <file>` (ADR 11657).
//!
//! [`Desk`] opens the file as a window does, under the same levels and with the same password asked for, and
//! draws no page of it. What it has to ask is a dialogue a window has already: [`Stage::Asks`] is the list
//! ([`crate::list_dialogue`]), and [`Stage::InRows`] is the errand's own ([`crate::smaller::InRows`]). A window
//! shows the stage whenever [`Desk::number`] is another, hands back the answer, and looks again on its timer
//! ([`Desk::look`]). At the end there is a sentence ([`Desk::says`]) and what can be done with the file
//! ([`Desk::offers`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use pdf_model::restriction::Operation;
use pdf_model::view::WidgetAppearances;
use pdf_syntax::FileBytes;
use viewer_core::{Allowed, Archiving, Command, Event, QuestionNumber, Secret};

use super::Errand;
use super::ending::Written;
use super::hands::Hands;
use crate::archiving::steps::{Kept, Of, Steps};
use crate::archiving::{Arrived, Choosing, Converted, Converter, NotStarted, Wake};
use crate::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use crate::locked::Told;
use crate::message_line::{Act, Saying, about};
use crate::native_window::{DOCUMENT, opening_commands, standing};
use crate::password::{Ask, Asking, CANCELLED, EXHAUSTED, Supplied};
use crate::restriction::GO_AHEAD;
use crate::side::Waited;
use crate::smaller::{Did, InRows, Making, Shown};
use crate::{Loading, Settings, Side};

/// What a button says that gives up what is being made.
pub const STOP: &str = "Stop";

/// How many lines of a conversion that wrote nothing are shown under its sentence.
const MOST_LINES: usize = 12;

/// What is said while a file is read.
const READING: &str = "The file is being read.";

/// What is said while the archive copy is made.
pub const ARCHIVING: &str = "The archive copy is being made.";

/// What is said of a second errand begun while a copy is being made.
pub const ONE_AT_A_TIME: &str = "A copy is being made still. Stop it first, or wait for it.";

/// What is said of a file that only certain people can open.
const FOR_A_KEY: &str = "Only certain people can open this file, each with a key of their own, so nothing was \
                         done with it. Open it first.";

/// What is to be shown now.
#[derive(Debug)]
pub enum Stage<'a> {
    /// No dialogue.
    Nothing,
    /// A question, answered by [`Desk::answered`].
    Asks(&'a ListAsked),
    /// The dialogue of *Make Smaller…* or the three steps of an archive copy, answered by [`Desk::did`],
    /// [`Desk::goes_on`] and [`Desk::save`]. It changes while it is up.
    InRows(Box<Shown>),
}

/// What a question is about.
#[derive(Debug)]
enum About {
    Password,
    Restricted(QuestionNumber),
    /// Whether the converter runs in this process, since its worker is missing.
    Unconfined,
}

/// What the thread brings back that speaks with the document: the document, what came of what it was sent,
/// and what an errand asks of one before it begins.
#[derive(Debug)]
struct Spoken {
    seat: Waited,
    events: Vec<Event>,
    signed: bool,
    /// What the document and the reader's level make of changing it; `None` where nobody is left to say.
    may_be_changed: Option<Allowed>,
}

impl Spoken {
    /// Sends `commands` to `seat` and waits until everything they caused is heard.
    fn with(mut seat: Waited, commands: impl IntoIterator<Item = Command>) -> Self {
        let mut events = Vec::new();
        for command in commands {
            events.extend(seat.viewer.handle(command));
        }
        events.extend(seat.hears());
        let signed = seat.settled(crate::clean::is_signed, &mut events);
        let allowed = seat.settled(|viewer| viewer.allowed(Operation::Modify), &mut events);
        Self {
            seat,
            events,
            signed,
            may_be_changed: allowed.ok(),
        }
    }
}

#[derive(Debug, Default)]
enum Doing {
    #[default]
    Nothing,
    Reading(Loading<Spoken>),
    Asks(About, ListAsked),
    InRows(Box<InRows>),
    /// The archive is made without the steps, which its missing worker ended (ADR 4443).
    Converting,
}

/// The file the errand is done with.
#[derive(Debug)]
struct File {
    errand: Errand,
    path: PathBuf,
    bytes: FileBytes,
    password: Option<Secret>,
    asking: Asking,
    /// The document, once it was read.
    seat: Option<Waited>,
    signed: bool,
    may_be_changed: Option<Allowed>,
}

impl File {
    fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

/// One errand after another, without a document on the screen.
#[derive(Debug, Default)]
pub struct Desk {
    settings: Settings,
    /// Who reads the documents.
    side: Side,
    doing: Doing,
    file: Option<File>,
    number: u64,
    says: String,
    longer: String,
    written: Option<Written>,
    hands: Option<Hands>,
    converter: Converter,
    /// What was chosen last in the three steps, and answered for this file.
    kept: Option<(PathBuf, Kept)>,
    /// What the conversion said so far.
    lines: Vec<String>,
}

impl Desk {
    /// A desk whose documents are opened under `settings`, the levels of this reader.
    #[must_use]
    pub fn under(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// The same desk, whose documents are read by whom `side` says.
    #[must_use]
    pub fn read_by(self, side: Side) -> Self {
        Self { side, ..self }
    }

    /// Begins `errand` with the file at `path`, in the place of what was begun before.
    pub fn begin(&mut self, errand: Errand, path: &Path) {
        if self.converter.is_running() {
            ONE_AT_A_TIME.clone_into(&mut self.says);
            return;
        }
        self.written = None;
        self.longer.clear();
        self.lines.clear();
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        match FileBytes::on_disk(&path) {
            Ok(bytes) => {
                self.file = Some(File {
                    errand,
                    path,
                    bytes,
                    password: None,
                    asking: Asking::new(),
                    seat: None,
                    signed: false,
                    may_be_changed: None,
                });
                self.read(None);
            }
            Err(error) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.ends_with(&about::not_opened(&name, &error.to_string()));
            }
        }
    }

    /// Opens the file on a thread of its own, with `password` where one was typed.
    fn read(&mut self, password: Option<Secret>) {
        let Some(file) = &mut self.file else {
            return;
        };
        let commands = opening_commands(
            standing(self.settings).window(),
            WidgetAppearances::Delegated,
            false,
            file.bytes.clone(),
            password.as_ref().map(crate::password::copy),
            None,
        );
        file.password = password;
        READING.clone_into(&mut self.says);
        let side = self.side.clone();
        self.turns_to(Doing::Reading(Loading::start(move || {
            // No extent, so no page is drawn.
            Spoken::with(side.waited((0, 0)), commands)
        })));
    }

    /// Sends `command` to the document that is open: on the spot where this process reads it, and where a
    /// worker does on the thread that waits for one, whose answer is taken with the next look.
    fn send(&mut self, command: Command) {
        let Some(mut seat) = self.file.as_mut().and_then(|file| file.seat.take()) else {
            return;
        };
        if seat.viewer.answers_later() {
            READING.clone_into(&mut self.says);
            let spoken = Loading::start(move || Spoken::with(seat, [command]));
            self.turns_to(Doing::Reading(spoken));
            return;
        }
        let events = seat.viewer.handle(command);
        if let Some(file) = &mut self.file {
            file.seat = Some(seat);
        }
        self.take(events);
    }

    /// The thread has come back.
    fn heard(&mut self, spoken: Spoken) {
        let Spoken {
            seat,
            events,
            signed,
            may_be_changed,
        } = spoken;
        let Some(file) = &mut self.file else {
            return;
        };
        let gone = seat.viewer.ended().map(ToString::to_string);
        file.seat = Some(seat);
        file.signed = signed;
        file.may_be_changed = may_be_changed;
        self.says.clear();
        self.take(events);
        // A worker that is missing, or has ended for good, causes no event.
        if let (Some(why), Some(file), Doing::Nothing) = (gone, &self.file, &self.doing) {
            let name = file.name();
            self.ends_with(&about::not_opened(&name, &why));
        }
    }

    /// `next` is what is done now, and another thing to show.
    fn turns_to(&mut self, next: Doing) {
        self.doing = next;
        self.number = self.number.wrapping_add(1);
    }

    /// Nothing more is done, and `saying` is why.
    fn ends_with(&mut self, saying: &Saying) {
        self.says = crate::plain::plain(&saying.sentence).into_owned();
        let longer = std::iter::once(&saying.longer).chain(&saying.details);
        let longer: Vec<&str> = longer.map(String::as_str).collect();
        self.longer = crate::plain::plain(longer.join("\n").trim()).into_owned();
        self.file = None;
        self.turns_to(Doing::Nothing);
    }

    fn ask(&mut self, about: About, asked: ListAsked) {
        self.says.clear();
        self.turns_to(Doing::Asks(about, asked));
    }

    /// What the document answered. `Event::Opened` begins the errand's own part.
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Opened { .. } => self.the_document_is_there(),
                Event::OpenFailed { reason, .. } => {
                    let name = self.file.as_ref().map_or_else(String::new, File::name);
                    self.ends_with(&about::not_opened(&name, &reason));
                }
                Event::PasswordRequired { .. } => self.ask_for_the_password(),
                Event::RecipientRequired { .. } => {
                    self.ends_with(&about::why_not(FOR_A_KEY));
                }
                Event::Asking {
                    operation,
                    notes,
                    number,
                    ..
                } => self.ask_whether(operation, &notes, number),
                Event::Refused { notes, .. } => self.ends_with(&about::not_allowed(&notes)),
                Event::Archiving { bytes, .. } => self.begins_the_steps(bytes),
                // What else a document says is said where its pages are seen.
                _ => {}
            }
        }
    }

    fn ask_for_the_password(&mut self) {
        let Some(file) = &mut self.file else {
            return;
        };
        match file.asking.required() {
            Ask::Prompt { attempt, of } => {
                let words = crate::password::prompt(&file.name(), attempt, of);
                let asked = ListAsked {
                    title: "Password".to_owned(),
                    about: vec![words.question, words.counted],
                    rows: vec![ListRow {
                        title: "Password".to_owned(),
                        sentence: String::new(),
                        role: Role::Password,
                        further: false,
                    }],
                    go: "Open".to_owned(),
                    other: None,
                    people: None,
                    pages: None,
                };
                self.ask(About::Password, asked);
            }
            Ask::Exhausted => {
                let name = file.name();
                self.ends_with(&about::not_opened(&name, EXHAUSTED));
            }
        }
    }

    fn ask_whether(&mut self, operation: Operation, notes: &[String], number: QuestionNumber) {
        let asked = yes_or_no(&crate::asked(operation, notes));
        self.ask(About::Restricted(number), asked);
    }

    /// The document opened: the errand's own dialogue.
    fn the_document_is_there(&mut self) {
        let Some(file) = &mut self.file else {
            return;
        };
        match file.errand {
            Errand::Smaller => {
                let Some(allowed) = file.may_be_changed.clone() else {
                    return;
                };
                match Told::of(file.signed, file.password.is_some(), allowed) {
                    Ok(told) => {
                        let password = file.password.as_ref().map(crate::password::copy);
                        let making =
                            Making::of(DOCUMENT, told, false, file.bytes.clone(), password);
                        self.says.clear();
                        self.turns_to(Doing::InRows(Box::new(InRows::Smaller(Box::new(making)))));
                    }
                    Err(why) => self.ends_with(&about::not_allowed(&why)),
                }
            }
            Errand::Archive => {
                self.says.clear();
                // The steps need the document's bytes, which come with the grant of the reader's level.
                self.send(Command::Archive(Choosing::new().chosen()));
            }
            // It is done in the document's own window ([`Errand::needs_the_pages`]).
            Errand::BlackOut => self.turns_to(Doing::Nothing),
        }
    }

    /// Which stage there is: another number is another dialogue, and the one before it goes.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// What is to be shown now.
    #[must_use]
    pub fn stage(&self) -> Stage<'_> {
        match &self.doing {
            Doing::Nothing | Doing::Reading(_) | Doing::Converting => Stage::Nothing,
            Doing::Asks(_, asked) => Stage::Asks(asked),
            Doing::InRows(up) => Stage::InRows(Box::new(up.shown())),
        }
    }

    /// The sentence of the page: what is being done, or what came of it. Empty where there is none.
    #[must_use]
    pub fn says(&self) -> &str {
        &self.says
    }

    /// The words under it, where something was not done.
    #[must_use]
    pub fn longer(&self) -> &str {
        &self.longer
    }

    /// What can be done with the file that was written; nothing where none was.
    #[must_use]
    pub fn offers(&self) -> Vec<Act> {
        self.written
            .as_ref()
            .zip(self.hands)
            .map_or_default(|(written, hands)| written.offers(hands))
    }

    /// `what` is said in the place of what was, and the file that was written stays there to be acted on.
    pub fn say(&mut self, what: String) {
        self.says = what;
    }

    /// The file that was written, until the next errand.
    #[must_use]
    pub const fn written(&self) -> Option<&Written> {
        self.written.as_ref()
    }

    /// Whether [`STOP`] is there to be pressed.
    #[must_use]
    pub const fn can_stop(&self) -> bool {
        matches!(self.doing, Doing::Reading(_) | Doing::Converting)
    }

    /// [`STOP`] was pressed.
    pub fn stop(&mut self) {
        if self.converter.stop().is_none() {
            self.put_away();
        }
    }

    /// How long to wait before looking again; `None` where nothing is waited for.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        match &self.doing {
            Doing::Nothing | Doing::Asks(..) => None,
            Doing::Reading(_) => Some(crate::loading::TICK),
            Doing::InRows(up) => up.interval(),
            Doing::Converting => Some(crate::submit::LOOK),
        }
    }

    /// Looks for what has come; whether there is something new to show. `wake` is for a loop that can be
    /// woken from another thread, and `None` for one that looks on [`Self::interval`].
    pub fn look(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        match &mut self.doing {
            Doing::Nothing | Doing::Asks(..) => false,
            Doing::InRows(up) => {
                let moved = up.look(wake);
                self.keeps_the_steps();
                moved
            }
            Doing::Converting => self.take_the_conversion(),
            Doing::Reading(reading) => {
                if !reading.ended() {
                    return false;
                }
                let Doing::Reading(reading) = std::mem::take(&mut self.doing) else {
                    return false;
                };
                match reading.join() {
                    Ok(spoken) => self.heard(spoken),
                    // The thread has said on the terminal where it ended.
                    Err(_) => {
                        self.ends_with(&about::not_opened("The file", "Reading it ended early."));
                    }
                }
                true
            }
        }
    }

    /// The question of [`Stage::Asks`] was answered.
    pub fn answered(&mut self, answer: ListAnswer) {
        let Doing::Asks(about, _) = std::mem::take(&mut self.doing) else {
            return;
        };
        self.turns_to(Doing::Nothing);
        match about {
            About::Password => {
                let typed = answer.typed.0.into_iter().next().unwrap_or_default();
                match crate::password::supplied(typed) {
                    Supplied::Open(password) => self.read(Some(password)),
                    Supplied::Cancelled => self.password_not_given(),
                }
            }
            About::Restricted(number) => self.goes_ahead(number, true),
            About::Unconfined => self.converts_here(true),
        }
    }

    fn password_not_given(&mut self) {
        let name = self.file.as_ref().map_or_else(String::new, File::name);
        self.ends_with(&about::not_opened(&name, CANCELLED));
    }

    fn goes_ahead(&mut self, question: QuestionNumber, proceed: bool) {
        if !proceed {
            // The document is let go of, and the question with it.
            self.ends_with(&about::why_not("Nothing was done with the file."));
            return;
        }
        let answer = Command::Answer {
            document: DOCUMENT,
            proceed,
        };
        self.send(answer.in_answer_to(question));
    }

    /// The dialogue of this stage was closed without an answer.
    pub fn put_away(&mut self) {
        match std::mem::take(&mut self.doing) {
            Doing::Asks(About::Password, _) => self.password_not_given(),
            Doing::Asks(About::Restricted(number), _) => self.goes_ahead(number, false),
            Doing::Asks(About::Unconfined, _) => self.converts_here(false),
            Doing::Nothing | Doing::Reading(_) | Doing::InRows(_) | Doing::Converting => {}
        }
        if matches!(self.doing, Doing::Nothing) {
            if self.says == READING {
                self.says.clear();
            }
            self.file = None;
            self.turns_to(Doing::Nothing);
        }
    }

    /// Whether this process may read a document, which it does not where workers do.
    const fn reads_here(&self) -> bool {
        matches!(self.side, Side::Here)
    }

    /// The three steps over `bytes`, which the reader's level has granted.
    fn begins_the_steps(&mut self, bytes: FileBytes) {
        let Some(file) = &self.file else {
            return;
        };
        let of = Of {
            document: DOCUMENT,
            bytes,
            password: file.password.as_ref().map(crate::password::copy),
            unsaved: false,
            path: file.path.clone(),
            is_read_here: self.reads_here(),
        };
        let kept = self.kept.clone().map(|(path, kept)| {
            if path == file.path {
                kept
            } else {
                kept.without_the_answers()
            }
        });
        let steps = Steps::of(of, None, kept.as_ref());
        self.turns_to(Doing::InRows(Box::new(InRows::Archive(Box::new(steps)))));
    }

    /// What the three steps hold of the person's is kept for the next archive, and where the worker is missing
    /// they end in the question whether this process may do its work (ADR 4443).
    fn keeps_the_steps(&mut self) {
        let Doing::InRows(up) = &self.doing else {
            return;
        };
        let (InRows::Archive(steps), Some(file)) = (&**up, &self.file) else {
            return;
        };
        if let Some(kept) = steps.kept() {
            self.kept = Some((file.path.clone(), kept));
        }
        if let Some((bytes, asked)) = steps.is_without_the_worker() {
            self.turns_to(Doing::Nothing);
            self.convert(bytes, asked);
        }
    }

    /// A person did this in the dialogue that is rows.
    pub fn did(&mut self, did: Did, wake: impl FnOnce() -> Wake) {
        if let Doing::InRows(up) = &mut self.doing {
            up.did(did);
            let _shown_again_whatever_came = up.look(wake);
            self.keeps_the_steps();
        }
    }

    /// The button that goes on was pressed in it: whether the place for the file is to be asked for, and it is
    /// not the dialogue itself that went on.
    pub fn goes_on(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        let Doing::InRows(up) = &mut self.doing else {
            return false;
        };
        if !up.goes_on() {
            return up.is_ready();
        }
        let _shown_again_whatever_came = up.look(wake);
        self.keeps_the_steps();
        false
    }

    /// The person wants out of what it shows; whether there was a way back in it, and it is not to be closed.
    pub fn goes_back(&mut self) -> bool {
        match &mut self.doing {
            Doing::InRows(up) => up.goes_back(),
            _ => false,
        }
    }

    /// What the window is to put on the clipboard now, where a person asked for it in the dialogue.
    pub fn for_the_clipboard(&mut self) -> Option<String> {
        match &mut self.doing {
            Doing::InRows(up) => up.for_the_clipboard(),
            _ => None,
        }
    }

    /// The title of the dialogue for the place, the folder it begins in and the name it starts with.
    #[must_use]
    pub fn asks_where(&self) -> Option<(&'static str, Option<PathBuf>, String)> {
        let (Doing::InRows(up), Some(file)) = (&self.doing, &self.file) else {
            return None;
        };
        let copying = up.copying();
        let (folder, name) = copying.begins(&file.path);
        Some((copying.place_title(), folder, name))
    }

    /// The file that is chosen in it is written at `place`. One that is not written leaves the dialogue, for
    /// another place.
    pub fn save(&mut self, place: &Path) {
        let Doing::InRows(up) = &self.doing else {
            return;
        };
        let (saying, written) = up.saved(place);
        tell(&saying);
        if let Some(written) = written {
            self.has_written(written, &saying);
        } else {
            self.says = crate::plain::plain(&saying.sentence).into_owned();
            self.longer = crate::plain::plain(&saying.longer).into_owned();
        }
    }

    fn has_written(&mut self, written: Written, saying: &Saying) {
        self.ends_with(saying);
        self.hands.get_or_insert_with(Hands::of_this_system);
        self.written = Some(written);
    }

    /// The archive is made without the steps: the converter asks first whether it may be made in this process,
    /// where its worker is missing still.
    fn convert(&mut self, bytes: FileBytes, asked: Archiving) {
        let Some(file) = &self.file else {
            return;
        };
        let password = file.password.as_ref().map(crate::password::copy);
        let path = file.path.clone();
        let started = self
            .converter
            .start(DOCUMENT, path, bytes, asked, password, None);
        match started {
            Ok(said) => {
                crate::tell!("note: {said}");
                ARCHIVING.clone_into(&mut self.says);
                self.turns_to(Doing::Converting);
            }
            Err(NotStarted::WorkerMissing(question)) if !self.reads_here() => {
                // The yes would read the document in this process, which a worker reads so that this one
                // does not (ADR 11701).
                let _said_below = self.converter.answer_unconfined(false, None);
                let why = crate::archiving::not_converted_here(&question);
                self.ends_with(&about::no_archive_copy(&why));
            }
            Err(NotStarted::WorkerMissing(question)) => {
                self.ask(About::Unconfined, yes_or_no(&question));
            }
            Err(NotStarted::Busy(said) | NotStarted::NoThread(said)) => {
                self.ends_with(&about::no_archive_copy(&said));
            }
            Err(NotStarted::Refused(lines)) => {
                self.ends_with(&about::no_archive_copy(&lines.join("\n")));
            }
        }
    }

    fn converts_here(&mut self, proceed: bool) {
        let said = self.converter.answer_unconfined(proceed, None);
        if self.converter.is_running() {
            crate::tell!("note: {said}");
            ARCHIVING.clone_into(&mut self.says);
            self.turns_to(Doing::Converting);
        } else {
            self.ends_with(&about::no_archive_copy(&said));
        }
    }

    fn take_the_conversion(&mut self) -> bool {
        let mut moved = false;
        for arrived in self.converter.collect() {
            match arrived {
                Arrived::Started(_) => {}
                Arrived::Said(line) => {
                    crate::tell!("note: {line}");
                    self.lines.push(line);
                }
                Arrived::Stopped(line) => {
                    crate::tell!("note: {line}");
                    self.ends_with(&about::archive_copy_stopped());
                    moved = true;
                }
                Arrived::Finished { path, converted } => {
                    self.converted(&path, &converted);
                    moved = true;
                }
            }
        }
        moved
    }

    fn converted(&mut self, path: &Path, converted: &Converted) {
        match crate::archiving::put_beside(path, converted) {
            Ok(written) => {
                let saying = about::a_new_file(&written, &crate::archiving::kind_of(converted));
                tell(&saying);
                self.has_written(written, &saying);
            }
            Err(why) => {
                let hidden = self.lines.len().saturating_sub(MOST_LINES);
                let mut longer = vec![why];
                longer.extend(self.lines.drain(..).take(MOST_LINES));
                if hidden > 0 {
                    longer.push(format!("{hidden} more lines are on the terminal."));
                }
                self.ends_with(&about::no_archive_copy(&longer.join("\n")));
            }
        }
    }
}

/// `saying` on the terminal.
fn tell(saying: &Saying) {
    crate::tell!("note: {} {}", saying.sentence, saying.longer);
}

/// A question with two answers as a list of no rows: going on is its button, and closing it is the other.
fn yes_or_no(question: &crate::Question) -> ListAsked {
    ListAsked {
        title: "Before This Is Done".to_owned(),
        about: vec![question.reasons.clone(), question.choice.clone()],
        rows: Vec::new(),
        go: GO_AHEAD.to_owned(),
        other: None,
        people: None,
        pages: None,
    }
}
