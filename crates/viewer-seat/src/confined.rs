//! The side of a [`Seat`](crate::Seat) whose document is read by a confined worker.
//!
//! [`Across`] is what the window's thread holds of it. **Nothing here waits.** A command and a question
//! are put on a channel, a thread of its own carries them over ([`courier`]), and what came back is
//! taken in when the window says so ([`Across::hear`]), which its `wake` tells it to do (ADR 11568).
//!
//! What has not come back is said as that ([`NotYet`]) wherever something is decided on it, and is
//! drawn as it was last known where it is only drawn (ADR 11569).

mod courier;
mod held;
mod pages;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use pdf_model::view::{QualifiedName, ShownValue};
use pdf_sandbox::lockdown::Confinement;
use pdf_syntax::FileBytes;
use viewer_confined::wire::Question;
use viewer_confined::{Canceller, ConfinedError, Reply, Traffic};
use viewer_core::{
    Answer, Command, DocumentId, Event, FileElsewhere, InFront, Matching, Query,
    RestrictionOverride, RestrictionScope,
};

use crate::NotYet;
use courier::{Answered, Ask, Inbox, Said};
use held::{Held, Lately};
use pages::Pages;

/// What the window's own process knows of a document the worker reads.
#[derive(Debug)]
struct Opened {
    /// Which file it is, for whoever compares ([`InFront`]).
    file: FileElsewhere,
    /// The file, where this window gave it. An earlier state of another document, and a document the
    /// worker found inside one, are not files of the window's.
    bytes: Option<FileBytes>,
    /// The page that shows, from zero, and how many there are.
    page: (usize, usize),
    /// What the person set for this document alone.
    departures: RestrictionOverride,
}

/// The viewer of one window, read by a confined worker, as the window's thread holds it.
#[derive(Debug)]
pub struct Across {
    /// The way to the thread that holds the worker.
    asks: Sender<Ask>,
    /// The way back.
    inbox: Arc<Inbox>,
    /// The end of the worker, from outside.
    canceller: Canceller,
    /// The number of the last command sent.
    sent: u64,
    /// The number of the last command heard of.
    through: u64,
    /// How many times the viewer has been heard.
    heard: u64,
    /// Whether a page of the screen was still being read when it was last heard.
    reading: bool,
    /// The answers.
    answers: Held,
    /// What is asked ahead.
    lately: RefCell<Lately>,
    /// What was asked since the last command, answered or not.
    coming: RefCell<Vec<Question>>,
    /// The pages on the screen.
    pages: Pages,
    /// The documents open in the worker.
    documents: BTreeMap<DocumentId, Opened>,
    /// The files on their way there.
    opening: BTreeMap<DocumentId, FileBytes>,
    /// The document in front.
    front: Option<DocumentId>,
    /// The document in front is shown as it once was.
    as_it_was: bool,
    /// The document that was in front as the last one opened.
    opened_over: Option<DocumentId>,
    /// The window's size.
    viewport: (u32, u32),
    /// How words are looked for.
    matching: Matching,
    /// What confines the worker, once it runs.
    confinement: Option<Confinement>,
    /// What had crossed when it was last heard.
    traffic: Traffic,
    /// Why nothing more will be heard.
    ended: Option<ConfinedError>,
}

/// Why a question is not put to the worker: nobody would get the answer.
///
/// - [`Query::PrintPage`]: a page for paper is built out of what stays with the document, and printing
///   through the worker has a route of its own, which this seat does not have yet.
/// - [`Query::Attachments`]: the answer in the viewer's shape has each file's stream, and what crosses
///   has not, on purpose ([`viewer_confined::Attachment`]).
/// - [`Query::Find`] read otherwise than the worker reads words: it is not told how they are to be
///   matched, so its places would be another search's.
fn is_owed(query: Query<'_>, matching: Matching) -> bool {
    match query {
        Query::PrintPage(_) | Query::Attachments => true,
        Query::Find(_) => matching != Matching::default(),
        _ => false,
    }
}

impl Across {
    /// Starts a worker on a thread of its own, for a viewport of `width` by `height` device pixels at
    /// `scale`. `wake` is called on that thread whenever there is something to [`Self::hear`].
    pub(crate) fn start(
        (width, height, scale): (u32, u32, f32),
        wake: Box<dyn Fn() + Send>,
    ) -> Self {
        let (asks, asked) = mpsc::channel();
        let inbox = Arc::new(Inbox::default());
        let canceller = Canceller::new();
        let started = std::thread::Builder::new()
            .name("confined courier".to_owned())
            .spawn({
                let (inbox, canceller) = (Arc::clone(&inbox), canceller.clone());
                move || courier::run(&canceller, &asked, &inbox, &*wake)
            });
        let mut across = Self {
            asks,
            inbox,
            canceller,
            sent: 0,
            through: 0,
            heard: 0,
            reading: false,
            answers: Held::default(),
            lately: RefCell::default(),
            coming: RefCell::default(),
            pages: Pages::default(),
            documents: BTreeMap::new(),
            opening: BTreeMap::new(),
            front: None,
            as_it_was: false,
            opened_over: None,
            viewport: (width, height),
            matching: Matching::default(),
            confinement: None,
            traffic: Traffic::default(),
            ended: started.err().map(ConfinedError::Spawn),
        };
        // As the viewer in this process is made with its viewport.
        across.send(Command::Resize {
            width,
            height,
            scale,
        });
        across
    }

    /// Sends `command`, and answers at once with what this side of the pipe can say of it: a page the
    /// window drew is taken in here, and everything else is heard later.
    pub(crate) fn handle(&mut self, command: Command) -> Vec<Event> {
        match command {
            Command::RenderReady { token, rendered } => {
                self.pages.drawn(token, rendered, self.viewport)
            }
            command => {
                self.send(command);
                Vec::new()
            }
        }
    }

    /// Notes what the window's process knows by `command` and hands it to the courier.
    fn send(&mut self, command: Command) {
        match command.bare() {
            Command::Open { id, bytes, .. } => {
                self.opening.insert(*id, bytes.clone());
            }
            Command::Resize { width, height, .. } => self.viewport = (*width, *height),
            Command::Restrict(RestrictionScope::Document(departures)) => {
                if let Some(open) = self.front.and_then(|front| self.documents.get_mut(&front)) {
                    open.departures = *departures;
                }
            }
            _ => {}
        }
        let pointer = match command.bare() {
            Command::Pointer { at, .. } => Some(*at),
            _ => None,
        };
        self.sent = self.sent.saturating_add(1);
        let questions = self.lately.get_mut().behind(pointer);
        self.coming.get_mut().clone_from(&questions);
        self.ask_the_courier(Ask::Perform {
            command: Box::new(command),
            number: self.sent,
            questions,
        });
    }

    /// Hands `ask` over. Where the courier has ended there is nobody to take it, which
    /// [`Self::ended`] says and the next [`Self::hear`] learns.
    fn ask_the_courier(&self, ask: Ask) {
        let _nobody_there = self.asks.send(ask);
    }

    /// [`Seat::anticipate`](crate::Seat::anticipate): asked for, and heard later.
    pub(crate) fn anticipate(&self) {
        self.ask_the_courier(Ask::Anticipate);
    }

    /// Whether what was sent has not all been heard of, or a page of the screen is still being read.
    pub(crate) fn waits(&self) -> bool {
        self.ended.is_none() && (self.through < self.sent || self.reading)
    }

    /// Takes in what has come back, and returns the events: what the commands caused, and a request for
    /// each page that is to be drawn here.
    pub(crate) fn hear(&mut self) -> Vec<Event> {
        let Some(said) = self.inbox.take() else {
            return Vec::new();
        };
        let Said {
            mut events,
            mut answers,
            through,
            reading,
            refusals,
            confinement,
            traffic,
            ended,
        } = said;
        self.confinement = confinement.or(self.confinement);
        for event in &events {
            self.note(event);
        }
        // Whatever ended the worker, or began it, says nothing of the document.
        if !answers.is_empty() || !events.is_empty() {
            self.through = self.through.max(through);
            self.heard = self.heard.saturating_add(1);
            self.traffic = traffic;
            let a_page_came = self.reading && !reading;
            self.reading = reading;
            self.know_the_front(&answers);
            events.extend(self.take_the_pages(&mut answers));
            let dropped = self.answers.take(answers, a_page_came);
            self.coming
                .get_mut()
                .retain(|question| !dropped.contains(question));
            self.lately.get_mut().heard(self.heard);
        }
        if !refusals.is_empty() {
            events.push(Event::Reported {
                document: self.front.unwrap_or(DocumentId(0)),
                page: None,
                notes: refusals,
            });
        }
        if ended.is_some() {
            self.ended = ended;
            self.reading = false;
        }
        events
    }

    /// What this process learns of its documents from `event`.
    fn note(&mut self, event: &Event) {
        match event {
            Event::Opened { document, pages } => {
                if self.front != Some(*document) {
                    self.opened_over = self.front;
                }
                self.front = Some(*document);
                self.documents.insert(
                    *document,
                    Opened {
                        file: FileElsewhere::new(),
                        bytes: self.opening.remove(document),
                        page: (0, *pages),
                        departures: RestrictionOverride::NONE,
                    },
                );
            }
            Event::OpenFailed { document, .. } => {
                self.opening.remove(document);
            }
            Event::Closed(document) => {
                self.documents.remove(document);
                if self.front == Some(*document) {
                    self.front = None;
                }
            }
            Event::PageChanged {
                document,
                index,
                of,
                ..
            } => {
                if let Some(open) = self.documents.get_mut(document) {
                    open.page = (*index, *of);
                }
            }
            _ => {}
        }
    }

    /// Which document is in front, which the worker says with every exchange.
    ///
    /// One shown as it once was is there under a name of the viewer's own, and the window goes on
    /// knowing it by the document's.
    fn know_the_front(&mut self, answers: &[Answered]) {
        let Some(answer) = answers
            .iter()
            .find(|answer| answer.question.as_query() == Query::CurrentPage)
        else {
            return;
        };
        let Reply::Page {
            document,
            index,
            of,
            ..
        } = &answer.reply
        else {
            self.front = None;
            self.as_it_was = false;
            return;
        };
        if let Some(open) = self.documents.get_mut(document) {
            open.page = (*index, *of);
            self.front = Some(*document);
            self.as_it_was = false;
        } else {
            self.as_it_was = self.front.is_some();
        }
    }

    /// Takes the frame out of `answers` into the pages on the screen.
    fn take_the_pages(&mut self, answers: &mut [Answered]) -> Vec<Event> {
        let shown_of = answers.iter().find_map(|answer| match &answer.reply {
            Reply::Page { document, .. } => Some(*document),
            _ => None,
        });
        answers
            .iter_mut()
            .filter(|answer| answer.question.as_query() == Query::Frame)
            .flat_map(|answer| {
                // What stays in its place is that it was answered.
                match std::mem::replace(&mut answer.reply, Reply::None) {
                    Reply::Frame(frames) => self.pages.take(shown_of, frames),
                    _ => self.pages.take(None, Vec::new()),
                }
            })
            .collect()
    }

    /// [`Seat::ask`](crate::Seat::ask).
    pub(crate) fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        if is_owed(query, self.matching) {
            return Err(NotYet);
        }
        self.is_wanted(query);
        if self.reading && held::is_of_the_page(query) {
            return Err(NotYet);
        }
        let reply = self.answers.current(query, self.sent).ok_or(NotYet)?;
        Ok(self.lent(query, reply))
    }

    /// [`Seat::query`](crate::Seat::query): the last answer, which is of the state the window shows.
    pub(crate) fn query(&self, query: Query<'_>) -> Answer<'_> {
        if is_owed(query, self.matching) {
            return Answer::None;
        }
        self.is_wanted(query);
        self.answers
            .last(query)
            .map_or(Answer::None, |reply| self.lent(query, reply))
    }

    /// `reply` as the answer to `query`.
    fn lent<'a>(&'a self, query: Query<'_>, reply: &'a Reply) -> Answer<'a> {
        if matches!(query, Query::Frame) {
            self.pages.frame()
        } else {
            held::lent(reply)
        }
    }

    /// Notes that the window asks `query`, and has it asked where no exchange under way brings it.
    fn is_wanted(&self, query: Query<'_>) {
        if self.ended.is_some() {
            return;
        }
        self.lately.borrow_mut().asked(query, self.heard);
        let mut coming = self.coming.borrow_mut();
        if !coming.iter().any(|asked| asked.as_query() == query) {
            let question = Question::of(query);
            coming.push(question.clone());
            self.ask_the_courier(Ask::Answer(question));
        }
    }

    /// Ends the worker at whatever it is doing.
    pub(crate) fn stop(&self) {
        self.canceller.cancel();
    }

    /// What confines the worker, once it runs.
    pub(crate) const fn confinement(&self) -> Option<Confinement> {
        self.confinement
    }

    /// Why nothing more will be heard, where that is so.
    pub(crate) const fn ended(&self) -> Option<&ConfinedError> {
        self.ended.as_ref()
    }

    /// What had crossed when the viewer was last heard.
    pub(crate) const fn traffic(&self) -> Traffic {
        self.traffic
    }

    /// The document in front and which file it is.
    pub(crate) fn in_front(&self) -> Option<InFront> {
        self.stands_in(self.front?)
    }

    /// `document` and which file stands under its name.
    pub(crate) fn stands_in(&self, document: DocumentId) -> Option<InFront> {
        let open = self.documents.get(&document)?;
        Some(InFront::elsewhere(document, open.file.clone()))
    }

    /// The document that was in front as the last one opened.
    pub(crate) const fn opened_over(&self) -> Option<DocumentId> {
        self.opened_over
    }

    /// The page of `document` that shows, and how many it has.
    pub(crate) fn page_of(&self, document: DocumentId) -> Option<(usize, usize)> {
        self.documents.get(&document).map(|open| open.page)
    }

    /// The pages on the screen.
    pub(crate) fn pages_in_sight(&self) -> Vec<usize> {
        self.pages.in_sight()
    }

    /// The file `document` was opened from, where this window gave it.
    pub(crate) fn file_of(&self, document: DocumentId) -> Option<FileBytes> {
        self.documents.get(&document)?.bytes.clone()
    }

    /// What the field of that name holds, where it stands on a page the window shows.
    pub(crate) fn field_holds(&self, field: &QualifiedName) -> Option<ShownValue> {
        let Some(Reply::Fields(fields)) = self.answers.last(Query::Fields) else {
            return None;
        };
        fields
            .iter()
            .find(|shown| shown.name.qualified == *field)?
            .value
            .clone()
    }

    /// Whether the document in front is shown as it once was.
    pub(crate) const fn looks_as_signed(&self) -> bool {
        self.as_it_was
    }

    /// What the person set for the document in front alone.
    pub(crate) fn departures(&self) -> RestrictionOverride {
        self.front
            .and_then(|front| self.documents.get(&front))
            .map_or(RestrictionOverride::NONE, |open| open.departures)
    }

    /// What [`Self::match_as`] was last given.
    pub(crate) const fn matching(&self) -> Matching {
        self.matching
    }

    /// How words are looked for from now on.
    pub(crate) const fn match_as(&mut self, matching: Matching) {
        self.matching = matching;
    }
}

impl Drop for Across {
    /// Ends the worker, whatever it is doing: nobody is left to hear it. The courier's thread finds it
    /// gone, waits for its process and ends, and the window does not wait for that.
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}
