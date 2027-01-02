//! What the window's thread holds of one document and the worker that reads it.
//!
//! **A document has a worker of its own** (ADR 11593), so what one document does to its worker, a page
//! that never ends or a death, is that document's and no other's. This is one of them; which of them is
//! in front, and what a window is told of the others, is [`super::Across`]'s.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use pdf_model::progress::{Progress, Reading};
use pdf_model::view::{QualifiedName, ShownValue};
use pdf_sandbox::lockdown::Confinement;
use pdf_syntax::FileBytes;
use viewer_confined::wire::Question;
use viewer_confined::{Answered as Made, Canceller, ConfinedError, Method, Reply, Traffic};
use viewer_core::{
    Answer, Command, DocumentId, Event, FileElsewhere, Matching, PointerAction, PrintPage,
    Printing, Query, ReadsElsewhere, RenderToken, Rendered, RestrictionOverride, RestrictionScope,
    Secret, Viewing,
};

use super::by_method::ByMethod;
use super::courier::{self, Answered, Ask, Beginning, Coming, Inbox, Said};
use super::held::{self, Held, Lately};
use super::keeper::{Earlier, Keeper};
use super::numbered::{Count, Questions};
use super::pages::Pages;
use super::reads_there::ReadsThere;
use super::window_wide::secret_again;
use crate::NotYet;

/// The size of a window in device pixels, and how many of them a point of the screen has.
pub(super) type Size = (u32, u32, f32);

/// What every worker of one seat is started with.
pub(super) struct Shared {
    /// Called on a courier's thread when there is something to hear.
    wake: Arc<Mutex<Box<dyn Fn() + Send>>>,
    /// What the seat's questions and pictures are numbered by.
    count: Count,
    /// Whether the workers are lent the faces of this machine.
    pub(super) lends_faces: bool,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("count", &self.count)
            .field("lends_faces", &self.lends_faces)
            .finish_non_exhaustive()
    }
}

impl Shared {
    /// For a window that is woken by `wake`.
    pub(super) fn new(wake: Box<dyn Fn() + Send>) -> Self {
        Self {
            wake: Arc::new(Mutex::new(wake)),
            count: Count::default(),
            lends_faces: false,
        }
    }
}

/// The page a document stands at, as the window is told of it.
#[derive(Debug, Clone, Default)]
pub(super) struct AtPage {
    index: usize,
    label: Option<String>,
    of: usize,
    section: Option<String>,
}

/// What the window's own process knows of a document the worker has open.
#[derive(Debug)]
pub(super) struct Opened {
    /// Which file it is, for whoever compares ([`viewer_core::InFront`]).
    pub(super) file: FileElsewhere,
    /// The file, where this window gave it. An earlier state of another document, and a document the
    /// worker found inside one, are not files of the window's.
    pub(super) bytes: Option<FileBytes>,
    /// The page that shows.
    at: AtPage,
    /// What the person set for this document alone.
    pub(super) departures: RestrictionOverride,
}

/// One document and its worker, as the window's thread holds them.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts about the worker and its document that move separately, none a state of another"
)]
pub(super) struct One {
    /// The document's name.
    document: DocumentId,
    /// The way to the thread that holds the worker.
    ///
    /// Whoever reads its pages for a list holds this weakly ([`ReadsThere`]): the courier ends when the
    /// window lets go of the document, and not when the last list does.
    asks: Arc<Sender<Ask>>,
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
    /// What of a page of the screen was still to come when it was last heard.
    owed: Coming,
    /// Since when it has been waited for.
    waits_since: Option<Instant>,
    /// How far that page has got, which the courier's thread writes while it waits for the worker.
    progress: Progress,
    /// Whether the worker is gone and another is on its way.
    reopening: bool,
    /// Whether another took its place since the window last asked.
    pub(super) replaced: bool,
    /// The answers.
    answers: Held,
    /// Those a viewer gives by a method.
    by_method: ByMethod,
    /// What is asked ahead.
    lately: RefCell<Lately>,
    /// What was asked since the last command, answered or not.
    coming: RefCell<Vec<Question>>,
    /// The number of the last command that may have given something on a page the keyboard focus.
    focus_moved: u64,
    /// Whether anything was heard to have it since.
    has_the_focus: bool,
    /// The number of the last command that may have changed the document.
    changed: u64,
    /// The number of the last command that a page of a print may read otherwise after.
    paper_since: u64,
    /// What was asked of such pages since and is not answered.
    paper_coming: RefCell<Vec<Question>>,
    /// What each of them would leave out, of those that were read: a job asks this of all its pages before
    /// it draws the first, and no more is held of them.
    losses: BTreeMap<usize, Vec<String>>,
    /// The size of each, likewise.
    sizes: BTreeMap<usize, Reply>,
    /// The pages on the screen.
    pages: Pages,
    /// The number of the last command heard of as the document's pages last came to be others.
    pages_moved: u64,
    /// The number of the order the last saved file has its pages in.
    pub(super) pages_as_saved: Option<usize>,
    /// The document, once it is open.
    opened: Option<Opened>,
    /// Whether a file is on its way there.
    opening: bool,
    /// The password the last file was handed over with.
    password: Option<Secret>,
    /// How often the viewer had been heard as the worker was last told that the window rests.
    rested: Option<u64>,
    /// Whether the document is being closed.
    pub(super) closing: bool,
    /// The document is shown as it once was.
    as_it_was: bool,
    /// The size the worker was told the window has.
    size: Size,
    /// What confines the worker, once it runs.
    confinement: Option<Confinement>,
    /// What had crossed when it was last heard.
    traffic: Traffic,
    /// Why nothing more will be heard.
    ended: Option<ConfinedError>,
}

impl One {
    /// Starts a worker for `document` on a thread of its own, `earlier` saying which state of which
    /// other document that is, where it is one.
    pub(super) fn start(document: DocumentId, earlier: Option<Earlier>, shared: &Shared) -> Self {
        let (asks, asked) = mpsc::channel();
        let inbox = Arc::new(Inbox::default());
        let canceller = Canceller::new();
        let mut keeper = Keeper::of(document);
        if let Some(earlier) = earlier {
            keeper.is_earlier(earlier);
        }
        let progress = Progress::new();
        let beginning = Beginning {
            keeper,
            questions: Questions::counted_by(shared.count.clone()),
            lends_faces: shared.lends_faces,
            progress: progress.clone(),
        };
        let started = std::thread::Builder::new()
            .name("confined courier".to_owned())
            .spawn({
                let (inbox, canceller) = (Arc::clone(&inbox), canceller.clone());
                let wake = Arc::clone(&shared.wake);
                move || {
                    let wake = || (*wake.lock().unwrap_or_else(PoisonError::into_inner))();
                    courier::run(&canceller, &asked, &inbox, &wake, beginning);
                }
            });
        Self {
            document,
            asks: Arc::new(asks),
            inbox,
            canceller,
            sent: 0,
            through: 0,
            heard: 0,
            owed: Coming::Nothing,
            waits_since: None,
            progress,
            reopening: false,
            replaced: false,
            answers: Held::default(),
            by_method: ByMethod::default(),
            lately: RefCell::default(),
            coming: RefCell::default(),
            focus_moved: 0,
            has_the_focus: false,
            changed: 0,
            paper_since: 0,
            paper_coming: RefCell::default(),
            losses: BTreeMap::new(),
            sizes: BTreeMap::new(),
            pages: Pages::counted_by(shared.count.clone()),
            pages_moved: 0,
            pages_as_saved: None,
            opened: None,
            opening: false,
            password: None,
            rested: None,
            closing: false,
            as_it_was: false,
            size: (0, 0, 1.0),
            confinement: None,
            traffic: Traffic::default(),
            ended: started.err().map(ConfinedError::Spawn),
        }
    }

    /// Notes what the window's process knows by `command` and hands it to the courier.
    pub(super) fn send(&mut self, command: Command) {
        match command.bare() {
            Command::Open { password, .. } => {
                self.opening = true;
                self.password = password.as_ref().map(secret_again);
            }
            Command::Close(id) if *id == self.document => self.closing = true,
            Command::Resize {
                width,
                height,
                scale,
            } => self.size = (*width, *height, *scale),
            Command::Restrict(RestrictionScope::Document(departures)) => {
                if let Some(open) = self.opened.as_mut() {
                    open.departures = *departures;
                }
            }
            _ => {}
        }
        self.sent = self.sent.saturating_add(1);
        self.waits_since.get_or_insert_with(Instant::now);
        if !leaves_the_focus_alone(&command) {
            self.focus_moved = self.sent;
            self.has_the_focus = false;
        }
        if changes_the_document(&command) {
            self.changed = self.sent;
        }
        if !leaves_paper_alone(&command) {
            self.paper_since = self.sent;
            self.paper_coming.get_mut().clear();
            self.losses.clear();
            if !matches!(
                command,
                Command::Print(Printing::Paper(_) | Printing::OntoPress)
            ) {
                self.sizes.clear();
            }
        }
        let fields = self.answers.last(Query::Fields);
        let held = |field: &QualifiedName| match fields {
            Some(Reply::Fields(fields)) => fields
                .iter()
                .find(|shown| shown.name.qualified == *field)?
                .value
                .as_ref()
                .map(|value| value.text.len()),
            _ => None,
        };
        let questions = self.lately.get_mut().behind(&command, held);
        self.coming.get_mut().clone_from(&questions);
        let methods = self.by_method.behind(&command, self.document);
        self.ask_the_courier(Ask::Perform {
            command: Some(Box::new(command)),
            number: self.sent,
            questions,
            methods,
        });
    }

    /// Tells the worker the window's size, where it was told another.
    pub(super) fn is_sized(&mut self, size: Size) {
        if self.size != size {
            let (width, height, scale) = size;
            self.send(Command::Resize {
                width,
                height,
                scale,
            });
        }
    }

    /// The window rests. A window says so whenever its loop comes round, and the worker is told once for
    /// what it said last.
    pub(super) fn rests(&mut self) {
        if !self.waits() && self.rested.replace(self.heard) != Some(self.heard) {
            self.ask_the_courier(Ask::Rests);
        }
    }

    /// Hands `ask` over. Where the courier has ended there is nobody to take it, which
    /// [`Self::ended`] says and the next [`Self::hear`] learns.
    pub(super) fn ask_the_courier(&self, ask: Ask) {
        let _nobody_there = self.asks.send(ask);
    }

    /// Whether what was sent has not all been heard of, or a page of the screen is still being read, or
    /// the worker is on its way.
    pub(super) const fn waits(&self) -> bool {
        self.ended.is_none()
            && (self.through < self.sent || !matches!(self.owed, Coming::Nothing) || self.reopening)
    }

    /// Since when the worker has been waited for, and how far the page is that it reads.
    pub(super) fn being_read(&self) -> Option<(Instant, Reading)> {
        self.waits_since.map(|since| (since, self.progress.read()))
    }

    /// Whether something that was asked has not been answered since the last command.
    pub(super) fn owes_an_answer(&self) -> bool {
        self.ended.is_none()
            && (self
                .coming
                .borrow()
                .iter()
                .any(|asked| !self.answers.has_heard(asked.as_query(), self.sent))
                || !self.paper_coming.borrow().is_empty()
                || self.by_method.owes(self.sent))
    }

    /// Whether the document is on its way into the window or out of it.
    pub(super) const fn comes_or_goes(&self) -> bool {
        self.waits() && (self.opening || self.closing)
    }

    /// Whether everything sent was heard of.
    pub(super) const fn is_answered(&self) -> bool {
        self.through >= self.sent
    }

    /// Takes in what has come back, and returns the events: what the commands caused, and a request for
    /// each page that is to be drawn here.
    pub(super) fn hear(&mut self) -> Vec<Event> {
        let Some(said) = self.inbox.take() else {
            return Vec::new();
        };
        let Said {
            mut events,
            mut answers,
            by_method,
            through,
            coming,
            reopening,
            replaced,
            file,
            pages_as_saved,
            refusals,
            confinement,
            traffic,
            ended,
        } = said;
        self.confinement = confinement.or(self.confinement);
        self.traffic = traffic.unwrap_or(self.traffic);
        self.reopening = reopening;
        self.replaced |= replaced;
        if replaced {
            self.pages.counts_anew();
        }
        self.pages_as_saved = pages_as_saved.or(self.pages_as_saved);
        if events
            .iter()
            .any(|event| matches!(event, Event::PagesRearranged { .. }))
        {
            self.pages_moved = self.through.max(through);
        }
        for event in &events {
            self.note(event);
        }
        if let (Some(open), Some(file)) = (self.opened.as_mut(), file) {
            open.bytes = Some(file);
        }
        self.hands_over_the_file(&mut events);
        // Whatever ended the worker, or began it, says nothing of the document.
        let is_told = !answers.is_empty() || !by_method.is_empty() || !events.is_empty();
        if is_told || through > self.through {
            self.through = self.through.max(through);
            self.heard = self.heard.saturating_add(1);
            let unread = coming == Coming::Page;
            let a_page_came = self.owed == Coming::Page && !unread;
            self.owed = coming;
            if self.is_answered() {
                self.opening = false;
            }
            let stood = self.page();
            self.know_the_page(&answers);
            if self.page() != stood && self.waits_since.is_some() {
                // Another page is waited for from its own turn.
                self.waits_since = Some(Instant::now());
            }
            events.extend(self.take_the_pages(&mut answers));
            self.take_the_paper(&mut answers);
            let dropped = self.answers.take(answers, a_page_came, unread);
            let focus = self.answers.since(Query::Focus, self.focus_moved);
            self.has_the_focus |=
                focus.is_some_and(|reply| !matches!(held::lent(reply), Answer::None));
            self.coming
                .get_mut()
                .retain(|question| !dropped.contains(question));
            self.lately.get_mut().heard(self.heard);
            self.by_method.take(by_method, self.heard);
        }
        if !refusals.is_empty() {
            events.push(Event::Reported {
                document: self.document,
                page: None,
                notes: refusals,
            });
        }
        if ended.is_some() {
            self.ended = ended;
            self.owed = Coming::Nothing;
        }
        if !self.waits() {
            self.waits_since = None;
            // The next page begins at nothing.
            self.progress.store(Reading::default());
        }
        events
    }

    /// Puts the file of this document into each grant to convert it: the grant crosses without it, since
    /// this process holds the file already (`viewer_confined`'s `Event::Archiving`).
    fn hands_over_the_file(&self, events: &mut [Event]) {
        let file = self.opened.as_ref().and_then(|open| open.bytes.as_ref());
        for event in events {
            if let (Event::Archiving { bytes, .. }, Some(file)) = (event, file) {
                *bytes = file.clone();
            }
        }
    }

    /// What this process learns of its document from `event`.
    fn note(&mut self, event: &Event) {
        match event {
            Event::Opened { document, pages } if *document == self.document => {
                self.opened = Some(Opened {
                    file: FileElsewhere::new(),
                    bytes: None,
                    at: AtPage {
                        of: *pages,
                        ..AtPage::default()
                    },
                    departures: RestrictionOverride::NONE,
                });
            }
            Event::PageChanged {
                index,
                label,
                of,
                section,
                ..
            } => {
                if let Some(open) = self.opened.as_mut() {
                    open.at = AtPage {
                        index: *index,
                        label: label.clone(),
                        of: *of,
                        section: section.clone(),
                    };
                }
            }
            _ => {}
        }
    }

    /// Which page shows, which the worker says with every exchange.
    ///
    /// A document shown as it once was is there under a name of the viewer's own, and the window goes on
    /// knowing it by the document's.
    fn know_the_page(&mut self, answers: &[Answered]) {
        let Some(answer) = answers
            .iter()
            .find(|answer| answer.question.as_query() == Query::CurrentPage)
        else {
            return;
        };
        let Some(open) = self.opened.as_mut() else {
            return;
        };
        self.as_it_was = false;
        if let Reply::Page {
            document,
            index,
            of,
            label,
        } = &answer.reply
        {
            if *document == self.document {
                open.at.index = *index;
                open.at.of = *of;
                open.at.label.clone_from(label);
            } else {
                self.as_it_was = true;
            }
        }
    }

    /// Takes the frame out of `answers` into the pages on the screen.
    fn take_the_pages(&mut self, answers: &mut [Answered]) -> Vec<Event> {
        let shown_of = answers
            .iter()
            .find(|answer| answer.question.as_query() == Query::CurrentPage)
            .map_or_else(
                // The picture was asked for by itself, and is of what shows.
                || self.pages.document(),
                |answer| match &answer.reply {
                    Reply::Page { document, .. } => Some(*document),
                    _ => None,
                },
            );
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

    /// Notes what each page of a print among `answers` would leave out, and takes the pages' sizes out of
    /// them.
    fn take_the_paper(&mut self, answers: &mut Vec<Answered>) {
        for answer in answers.iter() {
            let query = answer.question.as_query();
            if !is_of_the_paper(query) || answer.through < Some(self.paper_since) {
                continue;
            }
            self.paper_coming
                .get_mut()
                .retain(|asked| asked.as_query() != query);
            if let Query::PrintPage(page) = query {
                let losses = match &answer.reply {
                    Reply::PrintPage {
                        fields,
                        annotations_lost,
                        ..
                    } => PrintPage::losses_of(page, fields, annotations_lost),
                    _ => Vec::new(),
                };
                self.losses.insert(page, losses);
            }
        }
        let since = self.paper_since;
        let sizes = answers.extract_if(.., |answer| {
            matches!(answer.question.as_query(), Query::PrintSize(_))
        });
        for answer in sizes {
            if let Query::PrintSize(page) = answer.question.as_query()
                && answer.through >= Some(since)
            {
                self.sizes.insert(page, answer.reply);
            }
        }
    }

    /// What was answered of a page of a print, which stands until the document or the print changes.
    fn of_the_paper(&self, query: Query<'_>) -> Option<&Reply> {
        match query {
            Query::PrintSize(page) => self.sizes.get(&page),
            _ => self.answers.since(query, self.paper_since),
        }
    }

    /// [`Seat::print_losses`](crate::Seat::print_losses) of this document.
    pub(super) fn print_losses(&self, page: usize) -> Result<Vec<String>, NotYet> {
        if let Some(losses) = self.losses.get(&page) {
            return Ok(losses.clone());
        }
        self.is_wanted(Query::PrintPage(page));
        Err(NotYet)
    }

    /// The page this document stands at, as a window is told of it when the document comes in front.
    pub(super) fn announced(&self) -> Option<Event> {
        let AtPage {
            index,
            label,
            of,
            section,
        } = self.opened.as_ref()?.at.clone();
        Some(Event::PageChanged {
            document: self.document,
            index,
            label,
            of,
            section,
        })
    }

    /// What a window is asked to draw of this document as it comes in front.
    pub(super) fn drawn_again(&mut self) -> Vec<Event> {
        self.pages.drawn_again((self.size.0, self.size.1))
    }

    /// Takes in what the window made of the request `token`, where this document made it.
    pub(super) fn drawn(&mut self, token: RenderToken, rendered: Rendered) -> Vec<Event> {
        self.pages
            .drawn(token, rendered, (self.size.0, self.size.1))
    }

    /// Whether `token` is of a request of this document's that is still to be answered.
    pub(super) fn asked_for(&self, token: RenderToken) -> bool {
        self.pages.asked_for(token)
    }

    /// [`Seat::ask`](crate::Seat::ask) of this document.
    pub(super) fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        self.is_wanted(query);
        if self.ended.is_some() || self.reopening {
            return Err(NotYet);
        }
        if query == Query::Focus
            && let Some(nothing) = self.nothing_to_have_the_focus()
        {
            return Ok(nothing);
        }
        if self.owed == Coming::Page && held::is_of_the_page(query) {
            return Err(NotYet);
        }
        let reply = if is_of_the_paper(query) {
            self.of_the_paper(query)
        } else {
            self.answers.current(query, self.sent)
        }
        .ok_or(NotYet)?;
        Ok(self.lent(query, reply))
    }

    /// That nothing has the keyboard focus, where the worker said so and nothing that was sent since may
    /// have given it to anything.
    ///
    /// Known of a page that is still being read, so that an arrow key leaves a page that takes long, which
    /// it could not if it had first to be known whether a field on that page takes the key.
    fn nothing_to_have_the_focus(&self) -> Option<Answer<'_>> {
        if self.has_the_focus {
            return None;
        }
        let reply = self.answers.since(Query::Focus, self.focus_moved)?;
        Some(held::lent(reply))
    }

    /// [`Seat::changes_are_owed`](crate::Seat::changes_are_owed) of this document.
    pub(super) const fn changes_are_owed(&self) -> bool {
        self.ended.is_none() && self.through < self.changed
    }

    /// [`Seat::query`](crate::Seat::query) of this document: the last answer, which is of the state the
    /// window shows.
    pub(super) fn query(&self, query: Query<'_>) -> Answer<'_> {
        self.is_wanted(query);
        // A page of a print that is over, or of the document before the last change, is no page to print.
        let last = if is_of_the_paper(query) {
            self.of_the_paper(query)
        } else {
            self.answers.last(query)
        };
        last.map_or(Answer::None, |reply| self.lent(query, reply))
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
        let mut coming = if is_of_the_paper(query) {
            if self.of_the_paper(query).is_some() {
                return;
            }
            self.paper_coming.borrow_mut()
        } else {
            self.coming.borrow_mut()
        };
        if !coming.iter().any(|asked| asked.as_query() == query) {
            let question = Question::of(query);
            coming.push(question.clone());
            self.ask_the_courier(Ask::Answer(question));
        }
    }

    /// Words are looked for so from now on, and what was found the other way is no answer any more: the
    /// courier has everything asked since the last command answered again.
    pub(super) fn match_as(&mut self, matching: Matching) {
        self.sent = self.sent.saturating_add(1);
        self.ask_the_courier(Ask::MatchAs {
            matching,
            number: self.sent,
        });
    }

    /// The way to the document's pages for a list beside the page.
    pub(super) fn reads_there(&self) -> Arc<dyn ReadsElsewhere> {
        Arc::new(ReadsThere(Arc::downgrade(&self.asks)))
    }

    /// What the viewer answers to `method`, which is asked for where it has not been.
    pub(super) fn ask_by_method(&self, method: &Method) -> Result<&Made, NotYet> {
        self.wants_by_method(method);
        if self.ended.is_some() || self.reopening {
            return Err(NotYet);
        }
        self.by_method.current(method, self.sent).ok_or(NotYet)
    }

    /// What it answered last, likewise.
    pub(super) fn by_method(&self, method: &Method) -> Option<&Made> {
        self.wants_by_method(method);
        self.by_method.last(method)
    }

    /// [`Seat::pages_put_in`](crate::Seat::pages_put_in) of this document.
    pub(super) fn pages_put_in(&self) -> Option<usize> {
        let method = Method::Standing(self.document);
        self.wants_by_method(&method);
        match self.by_method.since(&method, self.pages_moved)? {
            // A viewer answers nought of a document it does not hold.
            Made::Standing(standing) => self.opened().map(|_| standing.pages_put_in),
            _ => None,
        }
    }

    /// Has `method` asked where no exchange under way brings it.
    fn wants_by_method(&self, method: &Method) {
        if self.ended.is_none() && self.by_method.is_wanted(method.clone(), self.heard) {
            self.ask_the_courier(Ask::ByMethod(method.clone()));
        }
    }

    /// The last answer to `query`, unasked.
    pub(super) fn last(&self, query: Query<'_>) -> Option<&Reply> {
        self.answers.last(query)
    }

    /// Ends the worker at whatever it is doing. The question is for a courier that waits for the window
    /// rather than for the worker, and finds it gone by putting one.
    pub(super) fn stop(&self) {
        self.canceller.cancel();
        self.ask_the_courier(Ask::Answer(Question::of(Query::Dirty)));
    }

    /// What confines the worker, once it runs.
    pub(super) const fn confinement(&self) -> Option<Confinement> {
        self.confinement
    }

    /// Why nothing more will be heard, where that is so.
    pub(super) const fn ended(&self) -> Option<&ConfinedError> {
        self.ended.as_ref()
    }

    /// What had crossed when the viewer was last heard.
    pub(super) const fn traffic(&self) -> Traffic {
        self.traffic
    }

    /// The document, where it is open.
    pub(super) const fn opened(&self) -> Option<&Opened> {
        self.opened.as_ref()
    }

    /// The page that shows, and how many there are.
    pub(super) fn page(&self) -> Option<(usize, usize)> {
        self.opened.as_ref().map(|open| (open.at.index, open.at.of))
    }

    /// The pages on the screen.
    pub(super) fn pages_in_sight(&self) -> Vec<usize> {
        self.pages.in_sight()
    }

    /// Those pages as they are held here.
    pub(super) const fn pages_shown(&self) -> &Pages {
        &self.pages
    }

    /// The same, to be told of.
    pub(super) const fn pages_shown_mut(&mut self) -> &mut Pages {
        &mut self.pages
    }

    /// Whether the document is shown as it once was.
    pub(super) const fn looks_as_signed(&self) -> bool {
        self.as_it_was
    }

    /// Where the person is in it, as it was last heard.
    pub(super) fn view(&self) -> Option<Viewing> {
        match self.last(Query::View) {
            Some(Reply::View(view)) => Some(*view),
            _ => None,
        }
    }

    /// The command that opens the same file under the name `id`.
    pub(super) fn opens_as(&self, id: DocumentId) -> Option<Command> {
        Some(Command::Open {
            id,
            bytes: self.opened.as_ref()?.bytes.clone()?,
            password: self.password.as_ref().map(secret_again),
            fragment: None,
        })
    }

    /// What the field of that name holds, where it stands on a page the window shows.
    pub(super) fn field_holds(&self, field: &QualifiedName) -> Option<ShownValue> {
        let Some(Reply::Fields(fields)) = self.last(Query::Fields) else {
            return None;
        };
        fields
            .iter()
            .find(|shown| shown.name.qualified == *field)?
            .value
            .clone()
    }
}

/// Whether `query` is of a page as a print has it, which stays as it is while the person looks about.
const fn is_of_the_paper(query: Query<'_>) -> bool {
    matches!(query, Query::PrintPage(_) | Query::PrintSize(_))
}

/// Whether whatever has the keyboard focus after `command` had it before: the command moves the view and
/// nothing on a page. A script that a page runs as it is turned to may move the focus all the same, and is
/// heard of with that page.
fn leaves_the_focus_alone(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Presented
            | Command::Resize { .. }
            | Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::GoTo(_)
            | Command::View(_)
            | Command::Keys(_)
    )
}

/// Whether `command` is an edit, or takes one back or does it again.
fn changes_the_document(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Edit(_)
            | Command::Undo
            | Command::Redo
            | Command::BackTo(_)
            | Command::TakeOut(_)
            | Command::CommitField { .. }
    )
}

/// Whether a page of a print reads after `command` as it did before: it changes neither the document nor
/// the print. What is not named here is taken for something that does, which costs a page read again.
fn leaves_paper_alone(command: &Command) -> bool {
    matches!(
        command,
        Command::Tick { .. }
            | Command::Presented
            | Command::Resize { .. }
            | Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::GoTo(_)
            | Command::View(_)
            | Command::Keys(_)
            | Command::Select(_)
            | Command::Find(_)
            | Command::Guidelines(_)
            | Command::Pointer {
                action: PointerAction::Moved,
                ..
            }
    )
}

impl Drop for One {
    /// Ends the worker, whatever it is doing: nobody is left to hear it. The courier's thread finds it
    /// gone, waits for its process and ends, and the window does not wait for that.
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}
