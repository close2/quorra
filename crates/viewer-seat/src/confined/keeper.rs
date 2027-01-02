//! What a document's worker is not trusted to outlive: everything its replacement has to be told.
//!
//! A document can end its worker at any point, and what the person did in it went with the process. This
//! side holds what it sent: the file, what was said of the window, the edits since the file was
//! opened ([`KeptEdits`], ADR 9821), and where the person was ([`Resuming`]). Out of that a new worker is
//! brought to where the dead one was, once for each death (ADR 11572). **Nothing is read back from the
//! dead one**, so nothing it said is believed.
//!
//! What cannot be brought back is said by name.

use pdf_model::restriction::Operation;
use pdf_syntax::{FileBytes, ObjectId};
use viewer_confined::{ConfinedError, Memory, Reopen, Resume, Resuming};
use viewer_core::{
    Command, DocumentId, Event, Printing, Purpose, RestrictionLevel, RestrictionOverride,
    RestrictionPolicy, RestrictionScope, Secret, Viewing,
};

use super::steps::Steps;
use super::window_wide::{ToldOfTheWindow, secret_again};
use crate::kept_edits::{
    ANOTHER_OPENED, Goes, KeptEdits, RESTORING, Shown, WITHHELD, is_for_the_last_worker, not_done,
};
use crate::stamp::Stamp;

/// What is said where unsaved work went with a worker and nothing on this side can name it: a script's, or
/// a button's of the document.
const LOST: &str = "the changes made since the last save were lost with the confined viewer";

/// Why a file did not open that ended the worker while another stood open.
const ENDED_READING: &str = "the confined viewer ended while it was reading this file";

/// The most layers whose switching is remembered.
const MOST_LAYERS: usize = 1024;

/// A file a worker was handed, with the password it was opened with.
#[derive(Debug)]
struct File {
    bytes: FileBytes,
    password: Option<Secret>,
    /// Which state of it that was.
    stamp: Option<Stamp>,
}

impl File {
    fn of(bytes: FileBytes, password: Option<&Secret>) -> Self {
        Self {
            stamp: Stamp::of(&bytes),
            bytes,
            password: password.map(secret_again),
        }
    }
}

/// An earlier state of a document, which is opened out of that document.
#[derive(Debug)]
pub(super) struct Earlier {
    /// The command that opens it: [`Command::OpenEarlierState`] or [`Command::OpenSignedRevision`].
    pub(super) which: Which,
    /// The document it is a state of.
    pub(super) of: DocumentId,
    /// Where the person was in that one.
    pub(super) view: Option<Viewing>,
}

/// Which earlier state.
#[derive(Debug, Clone, Copy)]
pub(super) enum Which {
    /// [`Command::OpenEarlierState`]'s number.
    State(usize),
    /// [`Command::OpenSignedRevision`]'s.
    Signed(usize),
}

/// What became of the exchange just answered.
#[derive(Debug, Default)]
pub(super) struct Heard {
    /// The events for the window.
    pub(super) events: Vec<Event>,
    /// The file that is open from here on, where another one opened.
    pub(super) file: Option<FileBytes>,
    /// Commands of this side's own, to be sent before the window's.
    pub(super) first: Vec<Command>,
    /// The document did not open again: there is nothing left to bring back.
    pub(super) did_not_open: Option<String>,
}

/// What an exchange was, for what is made of its answer.
#[derive(Debug, Clone, Copy)]
pub(super) struct Exchanged {
    /// Whether it answers commands, or is only more of a page that was being read.
    pub(super) answers_commands: bool,
    /// Whether the worker would not take the commands.
    pub(super) was_refused: bool,
    /// The widget that has the focus.
    pub(super) focus: Option<ObjectId>,
    /// Where the person is.
    pub(super) view: Option<Viewing>,
    /// Whether a page came with it.
    pub(super) shows_a_page: bool,
}

/// What is held of one document for the worker after this one.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts about the worker and its document that move separately, none a state of another"
)]
pub(super) struct Keeper {
    /// The document's name.
    document: DocumentId,
    /// What was said of the window.
    window: ToldOfTheWindow,
    /// The window's levels, out of that.
    levels: RestrictionPolicy,
    /// What the person set for this document alone.
    departures: RestrictionOverride,
    /// The file that is open, once one is.
    home: Option<File>,
    /// The earlier state that is opened out of it, where that is what the window has.
    earlier: Option<Earlier>,
    /// The file the exchange out carries.
    carried: Option<File>,
    /// The file read and not opened, because the person is asked whether to go on (ISO 32000-2
    /// §12.11.6).
    questioned: Option<File>,
    /// Whether the worker that runs has opened a document.
    in_the_worker: bool,
    /// The edits.
    kept: KeptEdits,
    /// Where the person was, and how many workers were tried.
    resuming: Resuming,
    /// Whether a page was ever on the screen, so that where the person was means something.
    was_seen: bool,
    /// Whether the document was presented, so that its opening scripts have run.
    presented: bool,
    /// The layers the person switched, in order, each once.
    layers: Vec<(ObjectId, bool)>,
    /// The one being switched.
    switching: Option<(ObjectId, bool)>,
    /// Which signed version is looked at in the document's place ([`Command::AsSigned`]).
    looked_at: Option<usize>,
    /// Whether the exchange out opens the document again.
    opens_again: bool,
    /// Whether the window was last told of unsaved work.
    marked: bool,
    /// The search whose steps the window asks for.
    search: Steps,
    /// The print that was granted and is not over: the messages that brought it to where it is.
    prints: Vec<Printing>,
    /// The print that was asked for and not yet granted.
    asks_to_print: Option<Printing>,
    /// Whether the exchange out has the print granted again.
    prints_again: bool,
    /// Whether the document is being closed, so that nothing of it is brought back.
    closes: bool,
}

impl Keeper {
    /// Nothing is held of `document` yet.
    pub(super) fn of(document: DocumentId) -> Self {
        Self {
            document,
            window: ToldOfTheWindow::default(),
            levels: RestrictionPolicy::default(),
            departures: RestrictionOverride::NONE,
            home: None,
            earlier: None,
            carried: None,
            questioned: None,
            in_the_worker: false,
            kept: KeptEdits::default(),
            resuming: Resuming::new(),
            was_seen: false,
            presented: false,
            layers: Vec::new(),
            switching: None,
            looked_at: None,
            opens_again: false,
            marked: false,
            search: Steps::default(),
            prints: Vec::new(),
            asks_to_print: None,
            prints_again: false,
            closes: false,
        }
    }

    /// The document is an earlier state of another, opened out of that one's file.
    pub(super) fn is_earlier(&mut self, earlier: Earlier) {
        self.earlier = Some(earlier);
    }

    /// What this document's workers are remembered by, for [`viewer_confined::Confined::remember_in`].
    pub(super) fn memory(&self) -> Memory {
        self.resuming.memory()
    }

    /// `commands` of the window's go down in one exchange.
    pub(super) fn sending(&mut self, commands: &[Command]) {
        for command in commands {
            self.window.note(command);
            match command.bare() {
                Command::Restrict(RestrictionScope::Window(levels)) => self.levels = *levels,
                Command::Restrict(RestrictionScope::Document(departures)) => {
                    self.departures = *departures;
                }
                Command::Open {
                    bytes, password, ..
                } => self.carried = Some(File::of(bytes.clone(), password.as_ref())),
                Command::Supply {
                    purpose,
                    bytes: Some(bytes),
                }
                | Command::SupplyFor {
                    purpose,
                    bytes: Some(bytes),
                    ..
                } if *purpose != Purpose::ImportData => {
                    self.carried = Some(File::of(bytes.clone().into(), None));
                }
                Command::Answer { proceed, .. } => {
                    self.carried = self.questioned.take().filter(|_| *proceed);
                }
                Command::AnswerScripts { proceed, .. } => self.kept.scripts_answered(*proceed),
                Command::Written { save, .. } => self.kept.saved(*save),
                Command::Presented => self.presented = true,
                Command::Print(printing) => match printing {
                    Printing::Start(_) => self.asks_to_print = Some(*printing),
                    Printing::Finish => self.prints.clear(),
                    // Said by a job with a viewer of its own, which no keeper stands behind.
                    Printing::Hidden { .. } => {}
                    Printing::Paper(_) | Printing::OntoPress => {
                        // Of each the last word is what stands.
                        let kind = std::mem::discriminant(printing);
                        self.prints
                            .retain(|said| std::mem::discriminant(said) != kind);
                        if !self.prints.is_empty() {
                            self.prints.push(*printing);
                        }
                    }
                },
                Command::Close(id) if *id == self.document => self.closes = true,
                Command::SetGroup { group, on } => self.switching = Some((*group, *on)),
                Command::AsSigned(which) => self.looked_at = *which,
                _ => {}
            }
        }
        self.search.sent(commands);
        self.kept.sending(commands);
    }

    /// Takes in what an exchange caused, and answers what the window is told of it. `waiting` takes out of
    /// the window's own commands what goes ([`Goes::takes`]).
    pub(super) fn heard(
        &mut self,
        events: Vec<Event>,
        exchanged: Exchanged,
        waiting: &mut dyn FnMut(Goes) -> Vec<Command>,
    ) -> Heard {
        let mut heard = Heard::default();
        let mut notes = Vec::new();
        if exchanged.answers_commands {
            let answered = if exchanged.was_refused {
                // The worker did nothing of it, which is a refusal of whatever edit it held.
                let refused = [Event::Refused {
                    document: self.document,
                    operation: Operation::FillInForm,
                    notes: Vec::new(),
                }];
                self.kept.answered(&refused, exchanged.focus)
            } else {
                self.kept.answered(&events, exchanged.focus)
            };
            notes.extend(answered);
            self.a_layer_was_switched(&events, exchanged.was_refused);
        }
        let mut withheld = false;
        for event in events {
            if self.kept.withholds(&event) {
                withheld = true;
            } else {
                self.one(event, &mut heard, &mut notes, waiting);
            }
        }
        if withheld {
            notes.push(WITHHELD.to_owned());
        }
        if exchanged.answers_commands {
            // The file an earlier state is opened out of is handed over some exchanges before that.
            if self.earlier.is_none() || self.home.is_some() {
                self.carried = None;
            }
            self.opens_again = false;
            self.prints_again = false;
        }
        if let Some(dirty) = self.kept.moved_mark()
            && dirty != self.marked
        {
            heard.events.push(self.mark(dirty));
        }
        if let Some(view) = exchanged.view {
            self.kept.looked(view);
            // Where an edit is being made again the person is not.
            if exchanged.shows_a_page && !self.kept.is_restoring() {
                self.resuming.showing(view);
                self.was_seen = true;
            }
        }
        heard.events.extend(self.said(notes));
        heard
    }

    /// One event of those.
    fn one(
        &mut self,
        mut event: Event,
        heard: &mut Heard,
        notes: &mut Vec<String>,
        waiting: &mut dyn FnMut(Goes) -> Vec<Command>,
    ) {
        if let Event::Searched { remaining, .. } = &mut event {
            *remaining = self.search.heard(*remaining);
        }
        match &event {
            // The document an earlier state is opened out of is no document of the window's.
            Event::Opened { document, .. } | Event::Closed(document)
                if self.is_the_way_to(*document) =>
            {
                return;
            }
            Event::Opened { .. } => {
                let replaces = std::mem::replace(&mut self.in_the_worker, true);
                // Opened again, it is the window's own file and stands nowhere yet.
                let supplied = self.carried.is_some() && self.home.is_some();
                if self.kept.opened(Shown::of(replaces, supplied)) {
                    let waited = waiting(Goes::AllButAnswers);
                    notes.extend(not_done(&waited, ANOTHER_OPENED));
                }
                if let Some(file) = self.carried.take() {
                    heard.file = Some(file.bytes.clone());
                    self.home = Some(file);
                }
                if self.earlier.is_some() {
                    // What the window handed over is the file this is a state of.
                    heard.file = None;
                }
                if self.opens_again {
                    // The window has it open.
                    return;
                }
                if replaces || supplied {
                    self.layers.clear();
                    self.departures = RestrictionOverride::NONE;
                    self.looked_at = None;
                    self.presented = false;
                    self.marked = false;
                }
            }
            Event::OpenFailed { document, reason } if self.is_the_way_to(*document) => {
                heard.events.push(Event::OpenFailed {
                    document: self.document,
                    reason: reason.clone(),
                });
                return;
            }
            Event::OpenFailed { reason, .. } if self.opens_again => {
                heard.did_not_open = Some(reason.clone());
                return;
            }
            Event::PasswordRequired { .. } | Event::RecipientRequired { .. }
                if self.opens_again =>
            {
                heard.did_not_open = Some("its password was not taken again".to_owned());
                return;
            }
            // Said when it was first opened.
            Event::Reported { page: None, .. } if self.opens_again => return,
            event if self.is_about_the_way(event) => return,
            Event::Asking { operation, .. } if *operation == Operation::Process => {
                self.questioned = self.carried.take();
            }
            Event::Dirty { dirty, .. } => {
                if let Some(dirty) = self.kept.told(*dirty) {
                    heard.events.push(self.mark(dirty));
                }
                return;
            }
            Event::AskingToRunScripts {
                document, number, ..
            } => {
                if let Some(answer) = self.kept.scripts_answered_again(*document) {
                    heard.first.push(answer.in_answer_to(*number));
                    return;
                }
            }
            Event::Printing { .. } => {
                if self.prints_again {
                    // The window has its print, and its dialogue.
                    return;
                }
                self.prints = self.asks_to_print.take().into_iter().collect();
            }
            _ => {}
        }
        heard.events.push(event);
    }

    /// Whether `document` is only opened so that an earlier state of it can be.
    fn is_the_way_to(&self, document: DocumentId) -> bool {
        document != self.document
            && self
                .earlier
                .as_ref()
                .is_some_and(|earlier| earlier.of == document)
    }

    /// Whether `event` says something of that document.
    fn is_about_the_way(&self, event: &Event) -> bool {
        match event {
            Event::Reported { document, .. }
            | Event::PageChanged { document, .. }
            | Event::OpenUri { document, .. }
            | Event::Refused { document, .. }
            | Event::Warned { document, .. }
            | Event::Dirty { document, .. }
            | Event::LayersChanged { document }
            | Event::PagesRearranged { document, .. }
            | Event::AttachmentsChanged { document } => self.is_the_way_to(*document),
            _ => false,
        }
    }

    /// What the exchange said of the layer it was to switch.
    fn a_layer_was_switched(&mut self, events: &[Event], was_refused: bool) {
        let Some((group, on)) = self.switching.take() else {
            return;
        };
        let held = events
            .iter()
            .any(|event| matches!(event, Event::Asking { .. } | Event::Refused { .. }));
        if was_refused || held || self.layers.len() >= MOST_LAYERS {
            return;
        }
        self.layers.retain(|(switched, _)| *switched != group);
        self.layers.push((group, on));
    }

    /// The window is told whether there is unsaved work.
    const fn mark(&mut self, dirty: bool) -> Event {
        self.marked = dirty;
        Event::Dirty {
            document: self.document,
            dirty,
        }
    }

    /// `notes` as the window is told them.
    fn said(&self, notes: Vec<String>) -> Option<Event> {
        (!notes.is_empty()).then(|| Event::Reported {
            document: self.document,
            page: None,
            notes,
        })
    }

    /// The worker ended of `problem`. Where another is worth starting, where to go back to; and what the
    /// window is told in either case.
    pub(super) fn died(&mut self, problem: &ConfinedError) -> (Option<Reopen>, Vec<Event>) {
        if self.closes {
            return (None, vec![Event::Closed(self.document)]);
        }
        let resume = self.resuming.after(problem);
        let death = self.kept.worker_died();
        self.in_the_worker = false;
        self.questioned = None;
        self.switching = None;
        let mut events = Vec::new();
        let mut notes = Vec::new();
        let lost = match resume {
            Resume::Reopen(_) => {
                notes.push(format!(
                    "{problem}; the document is opened again in another, at the place you were"
                ));
                notes.extend(death.said);
                death.lost
            }
            Resume::Stop => {
                notes.extend(death.said.into_iter().filter(|said| said != RESTORING));
                notes.extend(self.kept.abandoned());
                true
            }
        };
        if lost && self.marked {
            notes.push(LOST.to_owned());
            events.push(self.mark(false));
        }
        if self.search.ends() {
            events.push(Event::Searched {
                document: self.document,
                found: None,
                remaining: 0,
                wrapped: false,
            });
        }
        events.extend(self.said(notes));
        match resume {
            Resume::Reopen(reopen) => (Some(reopen), events),
            Resume::Stop => (None, events),
        }
    }

    /// What a new worker is sent first, and what the window is told of what is not made again.
    pub(super) fn opens_again(
        &mut self,
        reopen: Reopen,
        waiting: &mut dyn FnMut(Goes) -> Vec<Command>,
    ) -> (Vec<Command>, Vec<Event>) {
        let mut events: Vec<Event> = Vec::new();
        let (home, carried) = (self.home.take(), self.carried.take());
        if home.is_some() && carried.is_some() {
            // It was being read in the open one's place.
            events.push(Event::OpenFailed {
                document: self.document,
                reason: ENDED_READING.to_owned(),
            });
        }
        let Some(mut file) = home.or(carried) else {
            // No file has opened, and the one that will be is still to come.
            return (self.window.again(), events);
        };
        let now = Stamp::of(&file.bytes);
        let same = now
            .as_ref()
            .zip(file.stamp.as_ref())
            .is_some_and(|(now, then)| now.reads_the_same_as(then));
        file.stamp = now;
        let handed = self.kept.handed_again(same, waiting);
        if !handed.same {
            self.layers.clear();
            self.departures = RestrictionOverride::NONE;
            self.looked_at = None;
            self.presented = false;
        }
        if handed.lost && self.marked {
            events.push(self.mark(false));
        }
        events.extend(self.said(handed.said.into_iter().collect()));
        let mut commands = self.window.again();
        commands.extend(self.open_command(&file));
        if self.departures != RestrictionOverride::NONE {
            commands.push(Command::Restrict(RestrictionScope::Document(
                self.departures,
            )));
        }
        // Ahead of the view, which may be of a page the opening scripts first ran without.
        commands.extend(self.kept.reopened(self.document, self.presented));
        commands.extend(self.layers.iter().map(|(group, on)| Command::SetGroup {
            group: *group,
            on: *on,
        }));
        if let Some(view) = handed.view.or(self.was_seen.then_some(reopen.view)) {
            commands.push(Command::View(view));
        }
        self.carried = Some(file);
        self.opens_again = true;
        self.kept.sending(&commands);
        (commands, events)
    }

    /// The document did not open in the worker that was to take the last one's place, and `reason` says
    /// why: what the window is told of it.
    pub(super) fn gave_up(&mut self, reason: &str) -> Vec<Event> {
        let mut notes = vec![format!("the document could not be opened again: {reason}")];
        notes.extend(self.kept.abandoned());
        let unsaved = self.marked.then(|| self.mark(false));
        unsaved.into_iter().chain(self.said(notes)).collect()
    }

    /// The commands that open the document out of `file`.
    fn open_command(&self, file: &File) -> Vec<Command> {
        let open = |id| Command::Open {
            id,
            bytes: file.bytes.clone(),
            password: file.password.as_ref().map(secret_again),
            fragment: None,
        };
        match &self.earlier {
            None => vec![open(self.document)],
            Some(earlier) => earlier.opens(self.document, open(earlier.of)),
        }
    }

    /// The next exchange that makes the edits again, or `None` where they all are.
    pub(super) fn next_of_the_edits(&mut self) -> Option<Vec<Command>> {
        self.kept
            .next_exchange(self.document, self.levels, self.departures)
    }

    /// `command`, unless it answers something the worker asked while the edits are made again, and goes
    /// ahead of the rest of them.
    pub(super) fn goes_first(&mut self, command: Command) -> Option<Command> {
        if is_for_the_last_worker(&command) {
            self.kept.goes_first(command)
        } else {
            Some(command)
        }
    }

    /// What brings the new worker into the print the last one was in, where it was. It was granted, so it
    /// is granted again without a question, and the levels are the person's again behind it.
    pub(super) fn the_print(&mut self) -> Vec<Command> {
        if self.prints.is_empty() {
            return Vec::new();
        }
        self.prints_again = true;
        let level = |scope| Command::Restrict(scope);
        let mut commands = vec![
            level(RestrictionScope::Document(RestrictionOverride::NONE)),
            level(RestrictionScope::Window(RestrictionPolicy::uniform(
                RestrictionLevel::Off,
            ))),
        ];
        commands.extend(self.prints.iter().copied().map(Command::Print));
        commands.push(level(RestrictionScope::Window(self.levels)));
        commands.push(level(RestrictionScope::Document(self.departures)));
        commands
    }

    /// What is sent behind the edits: the version that was looked at, and what the person did that a dead
    /// worker was not at fault for (ADR 10406).
    pub(super) fn at_the_end(&self) -> Vec<Command> {
        let mut commands = self.resuming.again();
        if self.looked_at.is_some() {
            commands.push(Command::AsSigned(self.looked_at));
        }
        commands
    }
}

impl Earlier {
    /// The commands that open it as `id`, behind `open`, which opens the document it is a state of.
    pub(super) fn opens(&self, id: DocumentId, open: Command) -> Vec<Command> {
        let of = self.of;
        let mut commands = vec![open];
        commands.extend(self.view.map(Command::View));
        commands.push(match self.which {
            Which::State(state) => Command::OpenEarlierState { id, of, state },
            Which::Signed(signature) => Command::OpenSignedRevision { id, of, signature },
        });
        commands.push(Command::Close(of));
        commands
    }
}
