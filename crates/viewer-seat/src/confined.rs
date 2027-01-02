//! The side of a [`Seat`](crate::Seat) whose documents are read by confined workers.
//!
//! [`Across`] is what the window's thread holds of them: a worker for each document ([`one`]) and which
//! document is in front. **Nothing here waits.** A command and a question are put on a channel, a
//! thread of the document's carries them over ([`courier`]), and what came back is taken in when the
//! window says so ([`Across::hear`]), which its `wake` tells it to do (ADR 11568).
//!
//! What has not come back is said as that ([`NotYet`]) wherever something is decided on it, and is
//! drawn as it was last known where it is only drawn (ADR 11569).
//!
//! **A document that hangs its worker or ends it touches no other** (ADR 11593): the others' workers are
//! other processes, and nothing here waits for one of them in the name of another. A worker that dies is
//! replaced, and the new one brought to where the dead one was ([`keeper`], ADR 11572).

mod by_method;
mod courier;
mod held;
mod keeper;
mod numbered;
mod one;
mod pages;
mod reads_there;
mod steps;
mod suspects;
mod told;
mod window_wide;

use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;

use pdf_model::action::RemoteGoTo;
use pdf_model::progress::Reading;
use pdf_model::restriction::Operation;
use pdf_model::view::{QualifiedName, ShownValue};
use pdf_sandbox::lockdown::Confinement;
use pdf_syntax::FileBytes;
use viewer_confined::{Answered, ConfinedError, Method, Reply, Traffic};
use viewer_core::{
    Allowed, Answer, Command, DocumentId, Event, InFront, MarkedPage, Matching, Purpose, Query,
    QuestionNumber, RenderToken, Rendered, RestrictionOverride, Step, Viewer,
};

use crate::NotYet;
use courier::Ask;
use keeper::{Earlier, Which};
use numbered::number_of;
use one::{One, Shared, Size};
pub use pages::{Arrived, PagePart};
use window_wide::{For, ToldOfTheWindow, again, whom};

/// How many questions of the workers the seat remembers the askers of, newest kept.
const MOST_QUESTIONS: usize = 256;

/// Why an earlier state of a document cannot be opened.
const NO_FILE: &str = "the file it is a state of is not this window's to open again";

/// A file supplied for a link, under the name of a document that may open beside the one it is in.
#[derive(Debug)]
struct Supplied {
    /// The document the link is in.
    from: DocumentId,
    /// The name.
    into: DocumentId,
    /// The file, until it is opened under the name.
    bytes: Option<FileBytes>,
}

/// The viewer of one window, whose documents are read by a confined worker each, as the window's thread
/// holds it.
#[derive(Debug)]
pub struct Across {
    /// The documents, those on their way in and out among them.
    documents: BTreeMap<DocumentId, One>,
    /// The document the window shows, as far as it was told.
    front: Option<DocumentId>,
    /// The document that what is sent now is for: the one in front, or the one that will be when what was
    /// sent is done.
    aim: Option<DocumentId>,
    /// The document that was in front as the last one opened.
    opened_over: Option<DocumentId>,
    /// What every worker is started with.
    shared: Shared,
    /// What was said of the window, for the workers still to come.
    told: ToldOfTheWindow,
    /// The window's size.
    size: Size,
    /// How words are looked for.
    matching: Matching,
    /// Which document asked what.
    askers: VecDeque<(QuestionNumber, DocumentId)>,
    /// The name held out for a document a link opens beside this one, until the next file is supplied.
    offered: Option<DocumentId>,
    /// The file last supplied under such a name, until the worker it went to has answered.
    supplied: Option<Supplied>,
    /// What is answered while no document is there.
    nobody: Box<Viewer>,
    /// What confines the workers, once one has run.
    confinement: Option<Confinement>,
    /// What crossed to the workers of the documents that are closed.
    crossed: Traffic,
}

impl Across {
    /// Nothing open, in a window of `size`. `wake` is called on another thread whenever there is
    /// something to [`Self::hear`].
    pub(crate) fn new(size: Size, wake: Box<dyn Fn() + Send>) -> Self {
        let (width, height, scale) = size;
        let mut told = ToldOfTheWindow::default();
        told.note(&Command::Resize {
            width,
            height,
            scale,
        });
        Self {
            documents: BTreeMap::new(),
            front: None,
            aim: None,
            opened_over: None,
            shared: Shared::new(wake),
            told,
            size,
            matching: Matching::default(),
            askers: VecDeque::new(),
            offered: None,
            supplied: None,
            nobody: Box::new(Viewer::new(width, height, scale)),
            confinement: None,
            crossed: Traffic::default(),
        }
    }

    /// Sends `command` to whom it is for, and answers at once with what this side of the pipe can say of
    /// it: a page the window drew is taken in here, another document comes in front, and everything else
    /// is heard later.
    pub(crate) fn handle(&mut self, command: Command) -> Vec<Event> {
        match command {
            Command::RenderReady { token, rendered } => return self.drawn(token, rendered),
            Command::Focus(id) => return self.focus(id),
            Command::Close(id) => return self.close(id),
            Command::Beside(name) => {
                self.offered = name;
                return Vec::new();
            }
            Command::OpenEarlierState { id, of, state } => {
                return self.open_earlier(id, of, Which::State(state));
            }
            Command::OpenSignedRevision { id, of, signature } => {
                return self.open_earlier(id, of, Which::Signed(signature));
            }
            _ => {}
        }
        let whose = match whom(&command) {
            For::TheWindow => return self.tell_everyone(command),
            For::Document(id) => Some(id),
            For::TheFront => self.asker_of(&command).or(self.aim),
        };
        let mut events = Vec::new();
        if let Command::Open { id, .. } = command {
            events = self.starts(id, None);
        }
        if let Some(from) = whose {
            self.supplies(from, &command, &mut events);
        }
        match whose.and_then(|id| self.documents.get_mut(&id)) {
            Some(one) => one.send(command),
            // An answer to a document that is gone answers nothing, and says so as a viewer does.
            None => events.extend(self.nobody.handle(command)),
        }
        events
    }

    /// `command` goes to the worker of `from`. Where it carries a file a link named and a name is held out
    /// for it, that worker is told of the name and the file is kept for the one that may open it.
    ///
    /// Where it says that no such file comes after all, the prompt for its password was closed, and the
    /// worker that was to open it goes.
    fn supplies(&mut self, from: DocumentId, command: &Command, events: &mut Vec<Event>) {
        let (Command::Supply { purpose, bytes } | Command::SupplyFor { purpose, bytes, .. }) =
            command.bare()
        else {
            return;
        };
        if !matches!(purpose, Purpose::RemoteDocument | Purpose::LaunchDocument) {
            return;
        }
        let Some(bytes) = bytes else {
            let unopened = self
                .supplied
                .as_ref()
                .filter(|supplied| supplied.from == from)
                .map(|supplied| supplied.into)
                .filter(|into| {
                    self.documents
                        .get(into)
                        .is_some_and(|one| one.opened().is_none())
                });
            if let Some(into) = unopened {
                self.documents.remove(&into);
                self.supplied = None;
                self.leaves(into, events);
            }
            return;
        };
        let Some(into) = self.offered.take() else {
            return;
        };
        if let Some(one) = self.documents.get_mut(&from) {
            one.send(Command::OpensElsewhere(into));
            self.supplied = Some(Supplied {
                from,
                into,
                bytes: Some(bytes.clone().into()),
            });
        }
    }

    /// A link out of the document `from` opens its file under `into`, in a worker of its own.
    fn reached(
        &mut self,
        from: DocumentId,
        into: DocumentId,
        link: Box<RemoteGoTo>,
        events: &mut Vec<Event>,
    ) {
        // A worker is believed about the name it was offered and no other.
        let Some(bytes) = self
            .supplied
            .as_mut()
            .filter(|supplied| supplied.from == from && supplied.into == into)
            .and_then(|supplied| supplied.bytes.take())
        else {
            return;
        };
        events.extend(self.starts(into, None));
        if let Some(one) = self.documents.get_mut(&into) {
            one.send(Command::ReachedBy { id: into, link });
            one.send(Command::Open {
                id: into,
                bytes,
                password: None,
                fragment: None,
            });
        }
    }

    /// The document that asked what `command` answers.
    fn asker_of(&self, command: &Command) -> Option<DocumentId> {
        let Command::InAnswerTo { question, .. } = command else {
            return None;
        };
        self.askers
            .iter()
            .find(|(asked, _)| asked == question)
            .map(|(_, document)| *document)
    }

    /// Something of the window or the person at it: every document's worker is told, and those still to
    /// come will be.
    fn tell_everyone(&mut self, command: Command) -> Vec<Event> {
        self.told.note(&command);
        match command {
            Command::Resize {
                width,
                height,
                scale,
            } => {
                self.size = (width, height, scale);
                let events = self.nobody.handle(Command::Resize {
                    width,
                    height,
                    scale,
                });
                let events: Vec<Event> = events.collect();
                // The others are told when they come in front: a drag of the window's edge reads no
                // page nobody sees.
                if let Some(one) = self.aim.and_then(|aim| self.documents.get_mut(&aim)) {
                    one.is_sized(self.size);
                    return Vec::new();
                }
                return events;
            }
            Command::Tick { millis } => {
                for (id, one) in &mut self.documents {
                    // Time does not pile up in front of one that does not answer.
                    if self.aim == Some(*id) || one.is_answered() {
                        one.send(Command::Tick { millis });
                    }
                }
                return Vec::new();
            }
            _ => {}
        }
        for one in self.documents.values_mut() {
            if let Some(command) = again(&command) {
                one.send(command);
            }
        }
        if self.documents.is_empty() {
            return self.nobody.handle(command).collect();
        }
        Vec::new()
    }

    /// There is a worker for the document `id` from here on, told of the window, and what is sent next is
    /// for that document.
    fn starts(&mut self, id: DocumentId, earlier: Option<Earlier>) -> Vec<Event> {
        let mut events = Vec::new();
        if self.documents.get(&id).is_some_and(|one| one.closing) {
            self.is_closed(id, &mut events);
        }
        if self
            .documents
            .get(&id)
            .is_none_or(|one| one.ended().is_some())
        {
            let mut one = One::start(id, earlier, &self.shared);
            for command in self.told.again() {
                one.send(command);
            }
            if self.matching != Matching::default() {
                one.match_as(self.matching);
            }
            self.documents.insert(id, one);
        }
        self.aim_at(Some(id));
        events
    }

    /// Opens an earlier state of `of` as `id`, in a worker of its own that is handed `of`'s file.
    fn open_earlier(&mut self, id: DocumentId, of: DocumentId, which: Which) -> Vec<Event> {
        let from = self.documents.get(&of);
        let Some(open) = from.and_then(|one| one.opens_as(of)) else {
            return vec![Event::OpenFailed {
                document: id,
                reason: NO_FILE.to_owned(),
            }];
        };
        let earlier = || Earlier {
            which,
            of,
            view: from.and_then(One::view),
        };
        let commands = earlier().opens(id, open);
        let earlier = earlier();
        let events = self.starts(id, Some(earlier));
        if let Some(one) = self.documents.get_mut(&id) {
            for command in commands {
                one.send(command);
            }
        }
        events
    }

    /// The document `id` comes in front, which is known here at once.
    fn focus(&mut self, id: DocumentId) -> Vec<Event> {
        let Some(one) = self.documents.get(&id).filter(|one| !one.closing) else {
            return Vec::new();
        };
        let is_open = one.opened().is_some();
        self.aim_at(Some(id));
        if !is_open || self.front == Some(id) {
            return Vec::new();
        }
        self.front = Some(id);
        self.comes_in_front()
    }

    /// What is sent from here on is for `id`.
    fn aim_at(&mut self, id: Option<DocumentId>) {
        self.aim = id;
        if let Some(one) = id.and_then(|id| self.documents.get_mut(&id)) {
            one.is_sized(self.size);
        }
    }

    /// What the window is told as the document in front has become another.
    fn comes_in_front(&mut self) -> Vec<Event> {
        let Some(one) = self.front.and_then(|front| self.documents.get_mut(&front)) else {
            return Vec::new();
        };
        let mut events: Vec<Event> = one.announced().into_iter().collect();
        events.extend(one.drawn_again());
        events
    }

    /// Closes `id`. One whose worker has ended is closed at once, and so is one that was told to close
    /// before and has not: that is the gentler end the document did not take.
    fn close(&mut self, id: DocumentId) -> Vec<Event> {
        let Some(one) = self.documents.get_mut(&id) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        if one.ended().is_some() || one.closing {
            self.is_closed(id, &mut events);
        } else {
            one.send(Command::Close(id));
            if self.aim == Some(id) {
                let next = self.the_next();
                self.aim_at(next);
            }
        }
        events
    }

    /// The document that comes in front when the one there closes: the lowest number, as in
    /// [`Viewer`].
    fn the_next(&self) -> Option<DocumentId> {
        self.documents
            .iter()
            .find(|(_, one)| one.opened().is_some() && !one.closing)
            .map(|(id, _)| *id)
    }

    /// `id` is closed: its worker ends, and where it was in front another document is.
    fn is_closed(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        if let Some(one) = self.documents.remove(&id) {
            self.crossed = self.crossed.and(&one.traffic());
        }
        events.push(Event::Closed(id));
        self.leaves(id, events);
    }

    /// `id` is not a document of the window's any longer, or did not become one.
    fn leaves(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        if self.aim == Some(id) {
            let next = self
                .front
                .filter(|front| *front != id)
                .or_else(|| self.the_next());
            self.aim_at(next);
        }
        if self.front == Some(id) {
            self.front = self.the_next();
            events.extend(self.comes_in_front());
        }
    }

    /// Takes in what the window made of the request `token`.
    fn drawn(&mut self, token: RenderToken, rendered: Rendered) -> Vec<Event> {
        let front = self.front;
        let Some((id, one)) = self
            .documents
            .iter_mut()
            .find(|(_, one)| one.asked_for(token))
        else {
            return Vec::new();
        };
        let events = one.drawn(token, rendered);
        if front == Some(*id) {
            events
        } else {
            Vec::new()
        }
    }

    /// [`Seat::anticipate`](crate::Seat::anticipate): asked for, and heard later.
    pub(crate) fn anticipate(&self) {
        self.ask_the_courier(Ask::Anticipate);
    }

    /// [`Seat::read_ahead`](crate::Seat::read_ahead): the worker reads the next page beside the one that
    /// shows, on a thread of its own, and has it when the person comes to it.
    pub(crate) fn rests(&mut self) {
        if let Some(one) = self.aim.and_then(|aim| self.documents.get_mut(&aim)) {
            one.rests();
        }
    }

    /// Has the courier of the document in front do `ask`.
    fn ask_the_courier(&self, ask: Ask) {
        if let Some(one) = self.aimed() {
            one.ask_the_courier(ask);
        }
    }

    /// [`Seat::lends_machine_faces`](crate::Seat::lends_machine_faces).
    pub(crate) const fn lends_machine_faces(&self) -> bool {
        self.shared.lends_faces
    }

    /// Lends every worker the faces of this machine, those there are and those to come.
    pub(crate) fn lend_machine_faces(&mut self) {
        if !std::mem::replace(&mut self.shared.lends_faces, true) {
            for one in self.documents.values() {
                one.ask_the_courier(Ask::LendFaces);
            }
        }
    }

    /// [`Seat::print_losses`](crate::Seat::print_losses).
    pub(crate) fn print_losses(&self, page: usize) -> Result<Vec<String>, NotYet> {
        self.aimed()
            .map_or(Ok(Vec::new()), |one| one.print_losses(page))
    }

    /// [`Seat::allowed`](crate::Seat::allowed).
    pub(crate) fn allowed(&self, operation: Operation) -> Result<Allowed, NotYet> {
        let Some(one) = self.aimed() else {
            return Ok(self.nobody.allowed(operation));
        };
        match one.ask_by_method(&Method::Allowed(operation))? {
            Answered::Allowed(allowed) => Ok(allowed.clone()),
            _ => Err(NotYet),
        }
    }

    /// [`Seat::marked_pages`](crate::Seat::marked_pages).
    pub(crate) fn marked_pages(&self, document: DocumentId) -> Result<Vec<MarkedPage>, NotYet> {
        let Some(one) = self.documents.get(&document) else {
            return Ok(Vec::new());
        };
        match one.ask_by_method(&Method::MarkedPages(document))? {
            Answered::MarkedPages(pages) => Ok(pages.clone()),
            _ => Err(NotYet),
        }
    }

    /// [`Seat::undo_and_redo`](crate::Seat::undo_and_redo): of the state the window shows.
    pub(crate) fn undo_and_redo(&self, document: DocumentId) -> (Option<Step>, Option<Step>) {
        let answer = self
            .documents
            .get(&document)
            .and_then(|one| one.by_method(&Method::UndoAndRedo(document)));
        match answer {
            Some(Answered::UndoAndRedo(steps)) => (steps.undo.clone(), steps.redo.clone()),
            _ => (None, None),
        }
    }

    /// Whether the window waits: for the document in front, or for one to open or to close.
    pub(crate) fn waits(&self) -> bool {
        self.aimed().is_some_and(One::waits) || self.documents.values().any(One::comes_or_goes)
    }

    /// [`One::being_read`] of the document in front.
    pub(crate) fn being_read(&self) -> Option<(Instant, Reading)> {
        self.aimed()?.being_read()
    }

    /// Whether something the window asked is still to be answered: of the document in front, or of the one
    /// that will be.
    pub(crate) fn owes_an_answer(&self) -> bool {
        [self.front, self.aim]
            .into_iter()
            .flatten()
            .filter_map(|id| self.documents.get(&id))
            .any(One::owes_an_answer)
    }

    /// Takes in what has come back, and returns the events of every document, each document's in the
    /// order of its commands.
    pub(crate) fn hear(&mut self) -> Vec<Event> {
        let ids: Vec<DocumentId> = self.documents.keys().copied().collect();
        let mut events = Vec::new();
        for id in ids {
            let Some(one) = self.documents.get_mut(&id) else {
                continue;
            };
            let heard = one.hear();
            self.confinement = one.confinement().or(self.confinement);
            for event in heard {
                self.one_event(id, event, &mut events);
            }
            self.did_not_come(id, &mut events);
        }
        // The worker it was supplied to has made something else of it, or nothing.
        if self.supplied.as_ref().is_some_and(|supplied| {
            supplied.bytes.is_some()
                && self
                    .documents
                    .get(&supplied.from)
                    .is_none_or(One::is_answered)
        }) {
            self.supplied = None;
        }
        events
    }

    /// What the window is told of `event`, which the worker of `id` said.
    fn one_event(&mut self, id: DocumentId, mut event: Event, events: &mut Vec<Event>) {
        if let Some(number) = number_of(&mut event) {
            if self.askers.len() >= MOST_QUESTIONS {
                self.askers.pop_front();
            }
            self.askers.push_back((*number, id));
        }
        match event {
            Event::ReachedElsewhere { into, link, .. } => self.reached(id, into, link, events),
            Event::Opened { .. } => {
                events.push(event);
                if self.front != Some(id) {
                    self.opened_over = self.front;
                }
                if self.front.is_none() || self.aim == Some(id) {
                    self.front = Some(id);
                    if self.aim.is_none() {
                        self.aim_at(Some(id));
                    }
                } else {
                    // The person has gone elsewhere since they opened it.
                    events.extend(self.comes_in_front());
                }
            }
            Event::Closed(_) => self.is_closed(id, events),
            Event::OpenFailed { .. }
            | Event::PasswordRequired { .. }
            | Event::RecipientRequired { .. }
            | Event::Asking { .. } => {
                events.push(event);
                self.did_not_open_yet(id);
            }
            // What shows of a document nobody sees is told as it comes in front.
            Event::PageChanged { .. } | Event::NeedsRender(_) | Event::Damage(_)
                if self.front != Some(id) => {}
            event => events.push(event),
        }
    }

    /// The file `id` was handed is not open, and what is sent meanwhile is for the document in front.
    fn did_not_open_yet(&mut self, id: DocumentId) {
        let waits = self
            .documents
            .get(&id)
            .is_some_and(|one| one.opened().is_none() && one.is_answered());
        if waits && self.aim == Some(id) {
            self.aim_at(self.front);
        }
    }

    /// The worker of `id` ended before anything opened in it. Beside another document that is a file that
    /// did not open; where there is no other it is what became of the window ([`Self::ended`]).
    fn did_not_come(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        let Some(problem) = self
            .documents
            .get(&id)
            .filter(|one| one.opened().is_none())
            .and_then(One::ended)
        else {
            return;
        };
        if self.front.is_none() {
            return;
        }
        events.push(Event::OpenFailed {
            document: id,
            reason: problem.to_string(),
        });
        self.documents.remove(&id);
        self.leaves(id, events);
    }

    /// The document that what is sent now is for.
    fn aimed(&self) -> Option<&One> {
        self.documents.get(&self.aim?)
    }

    /// The document the window shows.
    fn shown(&self) -> Option<&One> {
        self.documents.get(&self.front?)
    }

    /// The same, to be told of.
    fn shown_mut(&mut self) -> Option<&mut One> {
        self.documents.get_mut(&self.front?)
    }

    /// [`Seat::ask`](crate::Seat::ask).
    pub(crate) fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        let Some(one) = self.aimed() else {
            return Ok(self.nobody.query(query));
        };
        let answer = one.ask(query)?;
        Ok(self.first_timer(query).unwrap_or(answer))
    }

    /// [`Seat::query`](crate::Seat::query): the last answer, which is of the state the window shows.
    pub(crate) fn query(&self, query: Query<'_>) -> Answer<'_> {
        let Some(one) = self.shown().or_else(|| self.aimed()) else {
            return self.nobody.query(query);
        };
        let answer = one.query(query);
        self.first_timer(query).unwrap_or(answer)
    }

    /// When the first timer of any document is due, where `query` asks for that: the scripts of a
    /// document behind another run on.
    fn first_timer(&self, query: Query<'_>) -> Option<Answer<'_>> {
        if query != Query::TimerDue {
            return None;
        }
        let due = self
            .documents
            .values()
            .filter(|one| one.ended().is_none())
            .filter_map(|one| match one.last(Query::TimerDue) {
                Some(Reply::TimerDue(due)) => *due,
                _ => None,
            })
            .min();
        Some(Answer::TimerDue(due))
    }

    /// Ends the worker of the document in front at whatever it is doing.
    pub(crate) fn stop(&self) {
        if let Some(one) = self.aimed() {
            one.stop();
        }
    }

    /// What confines the workers, once one has run.
    pub(crate) const fn confinement(&self) -> Option<Confinement> {
        self.confinement
    }

    /// Why nothing more will be heard of the document in front, where that is so.
    pub(crate) fn ended(&self) -> Option<&ConfinedError> {
        self.aimed().or_else(|| self.shown())?.ended()
    }

    /// The same of `document`.
    pub(crate) fn ended_of(&self, document: DocumentId) -> Option<&ConfinedError> {
        self.documents.get(&document)?.ended()
    }

    /// The documents whose worker is another one than when this was last asked.
    pub(crate) fn replaced(&mut self) -> Vec<DocumentId> {
        self.documents
            .iter_mut()
            .filter_map(|(id, one)| std::mem::take(&mut one.replaced).then_some(*id))
            .collect()
    }

    /// What had crossed when the viewer was last heard, to all its workers.
    pub(crate) fn traffic(&self) -> Traffic {
        self.documents
            .values()
            .fold(self.crossed, |crossed, one| crossed.and(&one.traffic()))
    }

    /// The document in front and which file it is.
    pub(crate) fn in_front(&self) -> Option<InFront> {
        self.stands_in(self.front?)
    }

    /// `document` and which file stands under its name.
    pub(crate) fn stands_in(&self, document: DocumentId) -> Option<InFront> {
        let open = self.documents.get(&document)?.opened()?;
        Some(InFront::elsewhere(document, open.file.clone()))
    }

    /// The document that was in front as the last one opened.
    pub(crate) const fn opened_over(&self) -> Option<DocumentId> {
        self.opened_over
    }

    /// The page of `document` that shows, and how many it has.
    pub(crate) fn page_of(&self, document: DocumentId) -> Option<(usize, usize)> {
        self.documents.get(&document)?.page()
    }

    /// [`Seat::changes_are_owed`](crate::Seat::changes_are_owed).
    pub(crate) fn changes_are_owed(&self, document: DocumentId) -> bool {
        self.documents
            .get(&document)
            .is_some_and(One::changes_are_owed)
    }

    /// The pages on the screen.
    pub(crate) fn pages_in_sight(&self) -> Vec<usize> {
        self.shown().map_or_else(Vec::new, One::pages_in_sight)
    }

    /// [`Seat::part_of`](crate::Seat::part_of).
    pub(crate) fn part_of(&self, page: usize) -> Option<PagePart> {
        self.shown()?.pages_shown().part_of(page)
    }

    /// [`Seat::arrived`](crate::Seat::arrived).
    pub(crate) fn arrived(&mut self) -> Vec<Arrived<'_>> {
        self.shown_mut()
            .map_or_else(Vec::new, |one| one.pages_shown_mut().arrived())
    }

    /// The file `document` was opened from, where this window gave it.
    pub(crate) fn file_of(&self, document: DocumentId) -> Option<FileBytes> {
        self.documents.get(&document)?.opened()?.bytes.clone()
    }

    /// What the field of that name holds, where it stands on a page the window shows.
    pub(crate) fn field_holds(&self, field: &QualifiedName) -> Option<ShownValue> {
        self.shown()?.field_holds(field)
    }

    /// Whether the document in front is shown as it once was.
    pub(crate) fn looks_as_signed(&self) -> bool {
        self.shown().is_some_and(One::looks_as_signed)
    }

    /// What the person set for the document in front alone.
    pub(crate) fn departures(&self) -> RestrictionOverride {
        self.shown()
            .and_then(One::opened)
            .map_or(RestrictionOverride::NONE, |open| open.departures)
    }

    /// What [`Self::match_as`] was last given.
    pub(crate) const fn matching(&self) -> Matching {
        self.matching
    }

    /// How words are looked for from now on.
    pub(crate) fn match_as(&mut self, matching: Matching) {
        if std::mem::replace(&mut self.matching, matching) != matching {
            for one in self.documents.values_mut() {
                one.match_as(matching);
            }
        }
    }
}
