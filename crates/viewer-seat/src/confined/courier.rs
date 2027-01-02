//! The thread that holds the confined worker, so that a window's thread never waits on a pipe.
//!
//! [`Confined`] is an exchange that blocks: a command goes down and its answer is read back, and a page
//! that takes long holds the thread that reads. So the exchange is here, and the window's thread holds
//! what can be done without waiting: it sends on a channel, takes what has been said out of an
//! [`Inbox`], and ends the worker from outside.
//!
//! **One exchange is commands, what they caused, and the answers to the questions behind them.** The
//! questions go down with the commands (ADR 11197), so what a window draws after a command has cost it
//! one wait, and this thread is the one that waited.
//!
//! **A page that is being read holds up nothing** (ADR 10620). An exchange is answered with what there
//! is after [`Confined::read_on`]'s few milliseconds, and while the page is still being read the next
//! command goes down before the page is asked for again. When it is there the window is told, with its
//! last questions answered anew.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_model::progress::Progress;
use pdf_sandbox::lockdown::Confinement;
use pdf_syntax::FileBytes;
use viewer_confined::wire::Question;
use viewer_confined::{
    Answered as ByMethod, Canceller, Confined, ConfinedError, Method, Reply, Traffic,
};
use viewer_core::{Command, Event, Matching, Query};

use super::by_method::Made;
use super::held::{is_always_asked, is_of_the_page};
use super::keeper::{Exchanged, Heard, Keeper};
use super::numbered::Questions;
use super::suspects::Suspects;
use crate::kept_edits::{Goes, together};

/// How often at most the worker is asked for a page it is still reading: [`Confined::read_on`]'s own
/// wait, kept on this side too, so that a worker which answers at once has neither thread run in a circle.
const PACE: Duration = Duration::from_millis(12);

/// How many commands go down in one exchange, of those that may go together ([`goes_with_others`]).
///
/// All of them are written before the first answer is read, so they and the questions behind them have
/// to fit the socket's buffer. Each is some tens of bytes.
const MOST_TOGETHER: usize = 32;

/// What the window asks of this thread.
#[derive(Debug)]
pub(super) enum Ask {
    /// Perform this command, the window's `number`th, and answer `questions` after it.
    Perform {
        /// The command, or `None` where it goes with what has gone and only its number is left.
        command: Option<Box<Command>>,
        /// Its number, which comes back as [`Said::through`].
        number: u64,
        /// What the window will ask next, as far as that is foreseen.
        questions: Vec<Question>,
        /// The same of what a viewer answers by a method.
        methods: Vec<Method>,
    },
    /// Answer this too.
    Answer(Question),
    /// Answer this too, by a method.
    ByMethod(Method),
    /// The same in an exchange of its own.
    ByMethodAlone(Method),
    /// Read this page for a list beside the page, and say so here: on a thread of the worker's, which this
    /// one is told to ask again after a while (`Answered::Later`).
    Beside(Method, Sender<Option<ByMethod>>),
    /// Look for words so from here on, which is the window's `number`th command.
    MatchAs {
        /// How.
        matching: Matching,
        /// Its number.
        number: u64,
    },
    /// Answer this in an exchange of its own: a worker ended while it was among what was asked.
    AnswerAlone(Question),
    /// Read the page the document just opened stands at ([`Confined::anticipate`]).
    Anticipate,
    /// The window rests, so that the page a person comes to next is read beside the one that shows
    /// ([`Confined::read_ahead`]).
    Rests,
    /// Lend the worker the faces of this machine ([`Confined::offer_machine_faces`]).
    LendFaces,
}

/// One answer.
#[derive(Debug)]
pub(super) struct Answered {
    /// What was asked.
    pub(super) question: Question,
    /// What the worker said.
    pub(super) reply: Reply,
    /// The number of the last command performed before it was given, or `None` where a page has been
    /// read since that it may be of.
    pub(super) through: Option<u64>,
}

/// What has been said since the window last took it.
#[derive(Debug, Default)]
pub(super) struct Said {
    /// What the commands caused, in order.
    pub(super) events: Vec<Event>,
    /// The answers, each the last one given to its question.
    pub(super) answers: Vec<Answered>,
    /// The answers a viewer gives by a method, likewise.
    pub(super) by_method: Vec<Made>,
    /// The number of the last command that was performed before these answers were given.
    pub(super) through: u64,
    /// What of a page of the screen is still to come, by the worker's word.
    pub(super) coming: Coming,
    /// Whether the worker is gone and another is on its way to where that one was.
    pub(super) reopening: bool,
    /// Whether one took a dead one's place.
    pub(super) replaced: bool,
    /// The file that is open, where another one opened than was handed over first.
    pub(super) file: Option<FileBytes>,
    /// The number of the order the pages have in the last file that was made to be saved
    /// ([`viewer_core::Viewer::pages_put_in`]): the document may have gone on since.
    pub(super) pages_as_saved: Option<usize>,
    /// What the worker would not do or answer, in its own words.
    pub(super) refusals: Vec<String>,
    /// What confines the worker, said once, when it runs.
    pub(super) confinement: Option<Confinement>,
    /// What has crossed so far.
    pub(super) traffic: Option<Traffic>,
    /// Why there will be no more, where the worker is gone.
    pub(super) ended: Option<ConfinedError>,
}

/// What of the pages on the screen a worker has still to say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Coming {
    /// Nothing.
    #[default]
    Nothing,
    /// The picture of one that is being drawn. Every other answer is of the view as it stands.
    Picture,
    /// One that is being read, so that nothing is known of it.
    Page,
}

/// A page that was being read is there: what was answered of it before is not known any longer.
pub(super) fn a_page_came(answers: &mut [Answered]) {
    for answer in answers {
        if is_of_the_page(answer.question.as_query()) {
            answer.through = None;
        }
    }
}

/// Puts `answer` in the place of the one given to the same question before.
///
/// While a page is `reading` there is nothing on the screen for the worker to answer out of: no field, no
/// link, nothing marked. The window still shows the page as it was, so what was said of that one stands
/// until the other is there, and only counts as asked again. Taken for an answer, it would have the window
/// take its controls down and put up new ones, and the person typing in one would lose the keyboard.
pub(super) fn put_in_place(answers: &mut Vec<Answered>, answer: Answered, reading: bool) {
    let standing = answers
        .iter()
        .position(|old| old.question == answer.question)
        .map(|at| answers.remove(at));
    // The last answered stands last, which is what the oldest are told by.
    answers.push(match standing {
        Some(standing) if reading && is_of_the_page(answer.question.as_query()) => Answered {
            through: answer.through,
            ..standing
        },
        _ => answer,
    });
}

/// Where this thread leaves what was said, for the window to take when it comes to it.
///
/// **Later answers take the place of earlier ones**, so a window that is slow to take them finds one
/// set and never a queue of pictures.
#[derive(Debug, Default)]
pub(super) struct Inbox(Mutex<Option<Said>>);

impl Inbox {
    /// Takes what is there.
    pub(super) fn take(&self) -> Option<Said> {
        self.held().take()
    }

    /// Whether something waits to be taken.
    fn is_waiting(&self) -> bool {
        self.held().is_some()
    }

    /// Adds `said` to what is there.
    fn put(&self, said: Said) {
        let mut held = self.held();
        let Some(before) = held.as_mut() else {
            *held = Some(said);
            return;
        };
        let unread = said.coming == Coming::Page;
        before.events.extend(said.events);
        before.refusals.extend(said.refusals);
        if before.coming == Coming::Page && !unread {
            a_page_came(&mut before.answers);
        }
        for answer in said.answers {
            put_in_place(&mut before.answers, answer, unread);
        }
        for made in said.by_method {
            before.by_method.retain(|old| old.method != made.method);
            before.by_method.push(made);
        }
        before.through = said.through;
        before.coming = said.coming;
        before.reopening = said.reopening;
        before.replaced |= said.replaced;
        before.file = said.file.or(before.file.take());
        before.pages_as_saved = said.pages_as_saved.or(before.pages_as_saved);
        before.confinement = said.confinement.or(before.confinement);
        before.traffic = said.traffic.or(before.traffic);
        before.ended = said.ended.or(before.ended.take());
    }

    /// The lock, whoever panicked while holding it: each write above leaves a whole value.
    fn held(&self) -> std::sync::MutexGuard<'_, Option<Said>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the window told this thread and the worker was not yet given.
struct Waiting<'a> {
    /// Where it comes in.
    asks: &'a Receiver<Ask>,
    /// What was taken out of there, in order.
    held: VecDeque<Ask>,
}

impl Waiting<'_> {
    /// The next of it, where there is some: `Err` says that the window has let go of its end.
    fn now(&mut self) -> Result<Ask, TryRecvError> {
        self.held
            .pop_front()
            .map_or_else(|| self.asks.try_recv(), Ok)
    }

    /// The next of it, waited for no longer than `long`.
    fn within(&mut self, long: Duration) -> Result<Ask, RecvTimeoutError> {
        self.held
            .pop_front()
            .map_or_else(|| self.asks.recv_timeout(long), Ok)
    }

    /// The next of it, however long that takes, or `None` where the window has let go.
    fn next(&mut self) -> Option<Ask> {
        self.held.pop_front().or_else(|| self.asks.recv().ok())
    }

    /// Takes the commands out of it that `goes` names. Their numbers stay, so that the window hears that
    /// they are over.
    fn take_out(&mut self, goes: Goes) -> Vec<Command> {
        self.held.extend(self.asks.try_iter());
        let mut taken = Vec::new();
        for ask in &mut self.held {
            if let Ask::Perform { command, .. } = ask
                && command.as_ref().is_some_and(|command| {
                    // A file handed over is opened by whichever worker there is.
                    goes.takes(command) && !matches!(**command, Command::Open { .. })
                })
            {
                taken.extend(command.take().map(|command| *command));
            }
        }
        taken
    }
}

/// What this thread is given beside its two ends.
#[derive(Debug)]
pub(super) struct Beginning {
    /// What the worker is held to and brought back by.
    pub(super) keeper: Keeper,
    /// The names of what it asks.
    pub(super) questions: Questions,
    /// Whether it is lent the faces of this machine from the first.
    pub(super) lends_faces: bool,
    /// Where it says how far the page it reads has got.
    pub(super) progress: Progress,
}

/// How the serving of one worker came to its end.
#[derive(Debug)]
enum Over {
    /// The window has let go of its end.
    TheWindowWent,
    /// The document did not open again, for this reason.
    DidNotOpen(String),
    /// The worker is gone.
    Died(ConfinedError),
}

impl From<ConfinedError> for Over {
    fn from(problem: ConfinedError) -> Self {
        Self::Died(problem)
    }
}

/// Starts a worker under `canceller` and answers `asks` into `inbox` until the window lets go of its end
/// or the worker is gone for good, calling `wake` whenever there is something to take.
///
/// **A worker that dies is replaced** as long as that is worth trying ([`viewer_confined::Resuming`]), and
/// the new one is brought to where the dead one was ([`Keeper`], ADR 11572). What the window asks
/// meanwhile waits.
///
/// The worker is started here rather than by the caller, so that the process's start and its confinement
/// are no wait of the window's either.
pub(super) fn run(
    canceller: &Canceller,
    asks: &Receiver<Ask>,
    inbox: &Inbox,
    wake: &dyn Fn(),
    beginning: Beginning,
) {
    let progress = beginning.progress.clone();
    let mut courier = Courier::new(asks, inbox, wake, beginning);
    let mut again = None;
    let mut died = None;
    let ended = loop {
        // The worker is ended and waited for before another is started or the window hears that it is
        // gone: there are never two.
        let over = match Confined::start_with(canceller) {
            Ok(mut confined) => {
                confined.remember_in(courier.keeper.memory());
                confined.report_progress_to(progress.clone());
                let confinement = confined.confinement();
                courier.serve(&mut confined, Some(confinement), again.take())
            }
            Err(problem) => Over::Died(problem),
        };
        let problem = match over {
            Over::TheWindowWent => return,
            Over::DidNotOpen(reason) => {
                let events = courier.keeper.gave_up(&reason);
                courier.tell(Said {
                    events,
                    ..Said::default()
                });
                // The worker that is there now has nothing open, and is not what ended.
                break died.unwrap_or(ConfinedError::WorkerDied { detail: reason });
            }
            Over::Died(problem) => problem,
        };
        let Some(commands) = courier.starts_over(&problem) else {
            break problem;
        };
        again = Some(commands);
        died = Some(problem);
    };
    courier.tell(Said {
        ended: Some(ended),
        ..Said::default()
    });
}

/// The worker as this thread uses it.
trait Worker {
    /// [`Confined::is_reading`].
    fn is_reading(&self) -> bool;
    /// [`Confined::is_drawing`].
    fn is_drawing(&self) -> bool;
    /// Performs `commands`, with `questions` behind them.
    fn perform(
        &mut self,
        commands: &[Command],
        questions: &[Query<'_>],
    ) -> Result<Vec<Event>, ConfinedError>;
    /// Has `methods` go down with the next questions.
    fn asks_methods(&mut self, methods: &[Method]);
    /// The answer to one of them, which may be here already.
    fn by_method(&mut self, method: &Method) -> Result<ByMethod, ConfinedError>;
    /// Reads the page further, with `questions` behind.
    fn read_on(&mut self, questions: &[Query<'_>]) -> Result<Vec<Event>, ConfinedError>;
    /// [`Confined::anticipate`].
    fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError>;
    /// [`Confined::read_ahead`].
    fn read_ahead(&mut self) -> Result<(), ConfinedError>;
    /// [`Confined::offer_machine_faces`].
    fn offer_machine_faces(&mut self);
    /// The answer to one question, which may be here already.
    fn answer(&mut self, question: Query<'_>) -> Result<Reply, ConfinedError>;
    /// [`Confined::traffic`].
    fn traffic(&self) -> Traffic;
}

impl Worker for Confined {
    fn is_reading(&self) -> bool {
        Self::is_reading(self)
    }

    fn is_drawing(&self) -> bool {
        Self::is_drawing(self)
    }

    fn perform(
        &mut self,
        commands: &[Command],
        questions: &[Query<'_>],
    ) -> Result<Vec<Event>, ConfinedError> {
        if commands.is_empty() {
            self.ask_together(questions)?;
            return Ok(Vec::new());
        }
        self.ask_behind(questions)?;
        self.handle_all_beside(commands)
    }

    fn asks_methods(&mut self, methods: &[Method]) {
        self.ask_methods_behind(methods);
    }

    fn by_method(&mut self, method: &Method) -> Result<ByMethod, ConfinedError> {
        Self::by_method(self, method)
    }

    fn read_on(&mut self, questions: &[Query<'_>]) -> Result<Vec<Event>, ConfinedError> {
        self.ask_behind(questions)?;
        Self::read_on(self)
    }

    fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError> {
        Self::anticipate(self)
    }

    fn read_ahead(&mut self) -> Result<(), ConfinedError> {
        // How far it has come is the worker's to know: a turn that finds the page read is answered with it.
        Self::read_ahead(self).map(|_| ())
    }

    fn offer_machine_faces(&mut self) {
        Self::offer_machine_faces(self);
    }

    fn answer(&mut self, question: Query<'_>) -> Result<Reply, ConfinedError> {
        Self::query(self, question)
    }

    fn traffic(&self) -> Traffic {
        Self::traffic(self)
    }
}

/// What this thread knows of the window between two exchanges.
#[derive(Debug, Default)]
struct Standing {
    /// The questions whose answers the window holds, which are asked again when a page has been read.
    questions: Vec<Question>,
    /// The same of what is answered by a method.
    methods: Vec<Method>,
    /// The number of the last command performed.
    through: u64,
    /// The last thing the worker refused: a question refused is asked again behind every command, and is
    /// said once.
    refused: Option<String>,
}

impl Standing {
    /// Adds `questions` to those the window holds the answers of.
    fn also(&mut self, questions: impl IntoIterator<Item = Question>) {
        for question in questions {
            if !self.questions.contains(&question) {
                self.questions.push(question);
            }
        }
    }

    /// The same of `methods`.
    fn also_by_method(&mut self, methods: impl IntoIterator<Item = Method>) {
        for method in methods {
            if !self.methods.contains(&method) {
                self.methods.push(method);
            }
        }
    }
}

/// What goes down in one exchange.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "things asked for beside each other, any of which may go with any"
)]
struct Batch {
    /// The commands, in order.
    commands: Vec<Command>,
    /// Whether page one is read first.
    anticipate: bool,
    /// Whether a command was given up, and the window is told that it is over.
    passes_over: bool,
    /// Whether the window rests.
    rests: bool,
    /// Whether the worker is lent the faces of this machine from here on.
    lends_faces: bool,
    /// The questions asked by themselves. Where nothing else goes down, only these do: what the window
    /// holds beside them is still true.
    asked: Vec<Question>,
    /// The same of what is answered by a method.
    methods: Vec<Method>,
    /// How words are looked for from here on.
    matches: Option<Matching>,
}

impl Batch {
    /// Whether this changes nothing the window was told before.
    const fn only_asks(&self) -> bool {
        self.commands.is_empty() && !self.anticipate && !self.passes_over
    }

    /// Whether there is nothing in it for the window to hear of.
    fn is_silent(&self) -> bool {
        self.only_asks() && self.asked.is_empty() && self.methods.is_empty()
    }

    /// Adds `command` to those already here, or gives it back where it may not go down with them: in one
    /// write, and so that what becomes of an edit can be told from what becomes of the rest
    /// ([`together`]).
    fn take(&mut self, command: Command) -> Option<Command> {
        if !self.commands.is_empty() && !goes_with_others(&command) {
            return Some(command);
        }
        self.commands.push(command);
        if together(&self.commands) < self.commands.len() {
            return self.commands.pop();
        }
        None
    }
}

/// Takes `first` and what may go down with it out of `more`, and the first thing that may not.
///
/// Questions go with whatever is before them: what they are asked of is the state the window will have
/// heard of when their answers come.
fn gather(
    first: Ask,
    standing: &mut Standing,
    mut more: impl FnMut() -> Option<Ask>,
) -> (Batch, Option<Ask>) {
    let mut batch = Batch::default();
    let mut alone = false;
    let mut next = Some(first);
    while let Some(ask) = next {
        match ask {
            Ask::AnswerAlone(question) if batch.is_silent() && !alone => {
                standing.also([question.clone()]);
                batch.asked.push(question);
                return (batch, None);
            }
            Ask::ByMethodAlone(method) if batch.is_silent() && !alone => {
                standing.also_by_method([method.clone()]);
                batch.methods.push(method);
                return (batch, None);
            }
            Ask::ByMethod(method) => {
                standing.also_by_method([method.clone()]);
                batch.methods.push(method);
            }
            Ask::Answer(question) => {
                standing.also([question.clone()]);
                batch.asked.push(question);
            }
            Ask::Anticipate if batch.commands.is_empty() => {
                (batch.anticipate, alone) = (true, true);
            }
            Ask::Perform {
                command: None,
                number,
                questions,
                methods,
            } if !alone => {
                batch.passes_over = true;
                standing.also(questions);
                standing.also_by_method(methods);
                standing.through = number;
            }
            Ask::Perform {
                command: Some(command),
                number,
                questions,
                methods,
            } if !alone => {
                alone = !goes_with_others(&command);
                if let Some(command) = batch.take(*command) {
                    let ask = Ask::Perform {
                        command: Some(Box::new(command)),
                        number,
                        questions,
                        methods,
                    };
                    return (batch, Some(ask));
                }
                if batch.commands.len() == 1 {
                    standing.questions.clear();
                    standing.methods.clear();
                }
                standing.also(questions);
                standing.also_by_method(methods);
                standing.through = number;
            }
            Ask::MatchAs { matching, number } if batch.commands.is_empty() && !alone => {
                batch.matches = Some(matching);
                // What the window holds was looked for the other way.
                batch.passes_over = true;
                standing.through = number;
            }
            Ask::Rests if batch.commands.is_empty() => batch.rests = true,
            Ask::LendFaces if batch.commands.is_empty() => batch.lends_faces = true,
            ask => return (batch, Some(ask)),
        }
        if batch.commands.len() >= MOST_TOGETHER {
            break;
        }
        next = more();
    }
    (batch, None)
}

/// Whether `command` may be written before the answer to another is read: it is a few bytes, what it
/// causes is, and the worker never refuses it. A refusal among several would lose what the others caused
/// ([`Confined::handle_all`]).
fn goes_with_others(command: &Command) -> bool {
    matches!(
        command,
        Command::Pointer { .. }
            | Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::Resize { .. }
            | Command::GoTo(_)
            | Command::View(_)
            | Command::Focused(_)
            | Command::Keys(_)
            | Command::Tick { .. }
            | Command::Presented
            | Command::Present(_)
            | Command::Restrict(_)
            | Command::Clock(_)
            | Command::TypingLanguage(_)
            | Command::Separations(_)
            | Command::Guidelines(_)
            | Command::NullFontSubstitute(_)
            | Command::PlaysHere(_)
            | Command::ShowsVideoHere(_)
            | Command::OpensMediaWindows(_)
            | Command::Oversize(_)
            | Command::Scripts(_)
            | Command::SequenceBudget(_)
            | Command::MemoBudget(_)
            | Command::LayoutWhereUnstated(_)
    )
}

/// What one exchange brought, as the worker said it.
#[derive(Debug)]
struct Brought {
    /// What the commands caused, in order.
    events: Vec<Event>,
    /// The answers to the questions behind them.
    answers: Vec<Answered>,
    /// Those that are given by a method.
    by_method: Vec<Made>,
    /// What the worker would not do or answer.
    refusals: Vec<String>,
    /// Whether it would not take the commands.
    was_refused: bool,
}

/// Performs `batch` and answers `asked` and `methods` after it.
fn exchange(
    worker: &mut impl Worker,
    standing: &mut Standing,
    batch: &Batch,
    asked: Vec<Question>,
    methods: &[Method],
) -> Result<Brought, ConfinedError> {
    let questions: Vec<Query<'_>> = asked.iter().map(Question::as_query).collect();
    let mut refusals = Vec::new();
    let mut events = Vec::new();
    if batch.anticipate {
        events = unless_refused(worker.anticipate(), &mut refusals)?.unwrap_or_default();
    }
    worker.asks_methods(methods);
    let performed = unless_refused(worker.perform(&batch.commands, &questions), &mut refusals)?;
    let was_refused = performed.is_none() && !batch.commands.is_empty();
    events.extend(performed.unwrap_or_default());
    if worker.is_reading() && !batch.only_asks() {
        // An ordinary page is read within this, and arrives with the command that asked for it.
        worker.asks_methods(methods);
        events.extend(worker.read_on(&questions)?);
    }
    let answers = answers(worker, standing, asked, &mut refusals)?;
    let by_method = answers_by_method(worker, standing, methods)?;
    Ok(Brought {
        events,
        answers,
        by_method,
        refusals,
        was_refused,
    })
}

/// Reads the answers to `asked`.
fn answers(
    worker: &mut impl Worker,
    standing: &mut Standing,
    asked: Vec<Question>,
    refusals: &mut Vec<String>,
) -> Result<Vec<Answered>, ConfinedError> {
    let mut given = Vec::with_capacity(asked.len());
    for question in asked {
        let mut refused = Vec::new();
        // What the worker will not answer has no answer, and that it would not is said beside it.
        let reply = unless_refused(worker.answer(question.as_query()), &mut refused)?;
        for why in refused {
            if standing.refused.as_ref() != Some(&why) {
                refusals.push(why.clone());
                standing.refused = Some(why);
            }
        }
        given.push(Answered {
            question,
            reply: reply.unwrap_or(Reply::None),
            through: Some(standing.through),
        });
    }
    Ok(given)
}

/// The same of `methods`. What the worker refuses of these the window goes on not knowing.
fn answers_by_method(
    worker: &mut impl Worker,
    standing: &Standing,
    methods: &[Method],
) -> Result<Vec<Made>, ConfinedError> {
    methods
        .iter()
        .map(|method| {
            Ok(Made {
                method: method.clone(),
                answer: unless_refused(worker.by_method(method), &mut Vec::new())?,
                through: standing.through,
            })
        })
        .collect()
}

/// What `result` brought, or `None` where the worker refused, which leaves it and its document as they
/// were: the sentence goes to `refusals`. Every other error ends the worker.
fn unless_refused<T>(
    result: Result<T, ConfinedError>,
    refusals: &mut Vec<String>,
) -> Result<Option<T>, ConfinedError> {
    match result {
        Ok(brought) => Ok(Some(brought)),
        Err(problem @ (ConfinedError::Refused { .. } | ConfinedError::Uncarried(_))) => {
            refusals.push(problem.to_string());
            Ok(None)
        }
        Err(problem) => Err(problem),
    }
}

/// No command, a page read as far as it goes, and everything the window holds the answer of.
fn everything() -> Batch {
    Batch {
        passes_over: true,
        ..Batch::default()
    }
}

/// What is asked behind a command of this side's own, whose answers are for [`Keeper::heard`] alone.
fn asked_by_the_keeper() -> Vec<Question> {
    vec![Question::of(Query::View), Question::of(Query::Focus)]
}

/// One worker after another, as this thread serves the window with them.
struct Courier<'a> {
    waiting: Waiting<'a>,
    inbox: &'a Inbox,
    wake: &'a dyn Fn(),
    keeper: Keeper,
    questions: Questions,
    lends_faces: bool,
    standing: Standing,
    /// What crossed to the workers before this one.
    crossed: Traffic,
    /// The questions a worker may have ended over.
    asked: Suspects<Question>,
    /// The same of what is answered by a method.
    asked_by_method: Suspects<Method>,
    /// How words are looked for.
    matching: Matching,
    /// The page the worker reads for a list beside the page, as far as it has said.
    beside: Option<Method>,
    /// Those a worker ended over, which are not asked for again.
    given_up: Vec<Method>,
    /// Whether the worker is being brought to where the last one was.
    reopening: bool,
    /// What the new worker caused on the way there, which the window hears of when it is there.
    on_the_way: Vec<Event>,
}

impl<'a> Courier<'a> {
    fn new(
        asks: &'a Receiver<Ask>,
        inbox: &'a Inbox,
        wake: &'a dyn Fn(),
        beginning: Beginning,
    ) -> Self {
        Self {
            waiting: Waiting {
                asks,
                held: VecDeque::new(),
            },
            inbox,
            wake,
            keeper: beginning.keeper,
            questions: beginning.questions,
            lends_faces: beginning.lends_faces,
            standing: Standing::default(),
            crossed: Traffic::default(),
            asked: Suspects::default(),
            asked_by_method: Suspects::default(),
            matching: Matching::default(),
            beside: None,
            given_up: Vec::new(),
            reopening: false,
            on_the_way: Vec::new(),
        }
    }

    /// Leaves `said` for the window, behind what is still to be told of the way there.
    fn tell(&mut self, mut said: Said) {
        let mut events = std::mem::take(&mut self.on_the_way);
        events.append(&mut said.events);
        self.inbox.put(Said {
            events,
            through: self.standing.through,
            reopening: self.reopening,
            ..said
        });
        (self.wake)();
    }

    /// The worker ended of `problem`: what another is sent first, where one is worth starting.
    fn starts_over(&mut self, problem: &ConfinedError) -> Option<Vec<Command>> {
        self.questions.forget();
        let again = self.suspects();
        let (reopen, events) = self.keeper.died(problem);
        self.on_the_way.extend(events);
        self.reopening = reopen.is_some();
        let commands = reopen.map(|reopen| {
            let waiting = &mut self.waiting;
            let (commands, events) = self
                .keeper
                .opens_again(reopen, &mut |goes| waiting.take_out(goes));
            self.on_the_way.extend(events);
            commands
        });
        if commands.is_some() {
            for ask in again {
                self.waiting.held.push_front(ask);
            }
        }
        self.tell(Said::default());
        commands
    }

    /// What the dead worker was asked and had not answered may be what it died of ([`Suspects`]). None of
    /// it is asked with the rest again, and each is asked by itself when the document is back.
    fn suspects(&mut self) -> Vec<Ask> {
        let questions = self
            .asked
            .died(|question| is_always_asked(question.as_query()));
        let methods = self.asked_by_method.died(|_| false);
        self.given_up.extend(self.beside.take());
        self.standing
            .questions
            .retain(|question| !questions.contains(question));
        self.standing
            .methods
            .retain(|method| !methods.contains(method));
        questions
            .into_iter()
            .map(Ask::AnswerAlone)
            .chain(methods.into_iter().map(Ask::ByMethodAlone))
            .collect()
    }

    /// Has `worker` answer the window until one of the two is gone, after `again` has brought it to where
    /// the last one was, where there was one.
    fn serve(
        &mut self,
        worker: &mut impl Worker,
        confinement: Option<Confinement>,
        again: Option<Vec<Command>>,
    ) -> Over {
        if self.lends_faces {
            worker.offer_machine_faces();
        }
        self.tell(Said {
            confinement,
            ..Said::default()
        });
        let over = self
            .tells_how_words_match(worker)
            .and_then(|()| match again {
                Some(commands) => self.restore(worker, commands),
                None => Ok(()),
            })
            .and_then(|()| self.answer_the_window(worker))
            .map_or_else(|over| over, |()| Over::TheWindowWent);
        self.crossed = self.crossed.and(&worker.traffic());
        over
    }

    /// Has `worker` look for words as the window does, where that is not how it begins.
    fn tells_how_words_match(&self, worker: &mut impl Worker) -> Result<(), Over> {
        if self.matching != Matching::default() {
            worker.by_method(&Method::MatchAs(self.matching))?;
        }
        Ok(())
    }

    /// Has `worker` read the page `method` asks for, and tells `tells` what came of it.
    ///
    /// A page that ended a worker is given up: a list goes without it, and the document it is in stays.
    fn reads_beside(
        &mut self,
        worker: &mut impl Worker,
        method: &Method,
        tells: &Sender<Option<ByMethod>>,
    ) -> Result<(), Over> {
        let mut answer = None;
        if !self.given_up.contains(method) {
            self.beside = Some(method.clone());
            answer = unless_refused(worker.by_method(method), &mut Vec::new())?;
            if !matches!(answer, Some(ByMethod::Later)) {
                self.beside = None;
            }
        }
        // A list that was closed meanwhile has nobody to tell.
        let _nobody_there = tells.send(answer);
        Ok(())
    }

    /// Brings a new worker to where the last one was: `commands` open the document, the edits are made
    /// again, and what the window holds the answers of is asked anew.
    fn restore(&mut self, worker: &mut impl Worker, commands: Vec<Command>) -> Result<(), Over> {
        let mut file = self.of_its_own(worker, commands)?;
        while let Some(commands) = self.keeper.next_of_the_edits() {
            file = self.of_its_own(worker, commands)?.or(file);
        }
        let commands = self.keeper.at_the_end();
        if !commands.is_empty() {
            self.keeper.sending(&commands);
            file = self.of_its_own(worker, commands)?.or(file);
        }
        let commands = self.keeper.the_print();
        if !commands.is_empty() {
            file = self.of_its_own(worker, commands)?.or(file);
        }
        keep_the_last_of_each(&mut self.on_the_way);
        self.reopening = false;
        self.standing.refused = None;
        let mut said = self.exchange(worker, &everything())?;
        said.replaced = true;
        said.file = said.file.or(file);
        self.tell(said);
        Ok(())
    }

    /// Performs `commands` of this side's own, and what they in turn call for, in exchanges the window is
    /// not answered by. Answers the file that is open since, where another one is.
    fn of_its_own(
        &mut self,
        worker: &mut impl Worker,
        commands: Vec<Command>,
    ) -> Result<Option<FileBytes>, Over> {
        let mut file = None;
        let mut waiting = VecDeque::from([commands]);
        while let Some(commands) = waiting.pop_front() {
            let batch = Batch {
                commands: self.as_the_worker_says(commands),
                ..Batch::default()
            };
            let brought = exchange(
                worker,
                &mut self.standing,
                &batch,
                asked_by_the_keeper(),
                &[],
            )?;
            let heard = self.heard(brought.events, &brought.answers, true, brought.was_refused);
            if let Some(reason) = heard.did_not_open {
                return Err(Over::DidNotOpen(reason));
            }
            self.on_the_way.extend(heard.events);
            file = heard.file.or(file);
            for command in heard.first {
                if let Some(command) = self.keeper.goes_first(command) {
                    self.keeper.sending(std::slice::from_ref(&command));
                    waiting.push_back(vec![command]);
                }
            }
        }
        Ok(file)
    }

    /// `commands` under the numbers the worker knows its questions by.
    fn as_the_worker_says(&self, commands: Vec<Command>) -> Vec<Command> {
        commands
            .into_iter()
            .map(|command| self.questions.as_the_worker_says(command))
            .collect()
    }

    /// [`Keeper::heard`] of `events`, whose questions get this seat's numbers first.
    fn heard(
        &mut self,
        mut events: Vec<Event>,
        answers: &[Answered],
        answers_commands: bool,
        was_refused: bool,
    ) -> Heard {
        for event in &mut events {
            self.questions.arrived(event);
        }
        let mut exchanged = Exchanged {
            answers_commands,
            was_refused,
            focus: None,
            view: None,
            shows_a_page: false,
        };
        for answer in answers {
            match &answer.reply {
                Reply::View(view) => exchanged.view = Some(*view),
                Reply::Focus { object, .. } => exchanged.focus = Some(*object),
                Reply::Frame(pages) => exchanged.shows_a_page = !pages.is_empty(),
                _ => {}
            }
        }
        let waiting = &mut self.waiting;
        self.keeper
            .heard(events, exchanged, &mut |goes| waiting.take_out(goes))
    }

    /// Performs `batch` of the window's and answers what it holds the answers of, or, where `batch` only
    /// asks, what it asks: what the window holds beside that is still true.
    fn exchange(&mut self, worker: &mut impl Worker, batch: &Batch) -> Result<Said, Over> {
        let brought = self.asked_of(worker, batch)?;
        self.taken_in(worker, brought, !batch.commands.is_empty())
    }

    /// [`exchange`], without what was given up, whose answer is that there is none.
    fn asked_of(
        &mut self,
        worker: &mut impl Worker,
        batch: &Batch,
    ) -> Result<Brought, ConfinedError> {
        let (questions, methods) = if batch.only_asks() {
            (batch.asked.clone(), batch.methods.clone())
        } else {
            (
                self.standing.questions.clone(),
                self.standing.methods.clone(),
            )
        };
        let (questions, none) = self.asked.asks(questions);
        let (methods, unanswered) = self.asked_by_method.asks(methods);
        let mut brought = exchange(worker, &mut self.standing, batch, questions, &methods)?;
        self.asked.answered();
        self.asked_by_method.answered();
        let through = self.standing.through;
        brought
            .answers
            .extend(none.into_iter().map(|question| Answered {
                question,
                reply: Reply::None,
                through: Some(through),
            }));
        brought
            .by_method
            .extend(unanswered.into_iter().map(|method| Made {
                method,
                answer: None,
                through,
            }));
        Ok(brought)
    }

    /// What the window is told of `brought`, once what this side sends of its own on account of it has
    /// been answered too.
    fn taken_in(
        &mut self,
        worker: &mut impl Worker,
        mut brought: Brought,
        commanded: bool,
    ) -> Result<Said, Over> {
        let events = std::mem::take(&mut brought.events);
        let pages_as_saved = pages_as_saved(&events, &brought.by_method);
        let heard = self.heard(events, &brought.answers, commanded, brought.was_refused);
        self.on_the_way.extend(heard.events);
        let mut file = heard.file;
        if !heard.first.is_empty() {
            self.keeper.sending(&heard.first);
            file = self.of_its_own(worker, heard.first)?.or(file);
            // Those that are here are of the state before.
            let asked = self.standing.questions.clone();
            brought.answers = answers(worker, &mut self.standing, asked, &mut brought.refusals)?;
            let methods = self.standing.methods.clone();
            brought.by_method = answers_by_method(worker, &self.standing, &methods)?;
        }
        Ok(Said {
            answers: brought.answers,
            by_method: brought.by_method,
            refusals: brought.refusals,
            file,
            pages_as_saved,
            coming: match (worker.is_reading(), worker.is_drawing()) {
                (false, _) => Coming::Nothing,
                (true, true) => Coming::Picture,
                (true, false) => Coming::Page,
            },
            traffic: Some(self.crossed.and(&worker.traffic())),
            ..Said::default()
        })
    }

    /// Takes what the window asks and has `worker` answer it, until the window lets go of its end.
    fn answer_the_window(&mut self, worker: &mut impl Worker) -> Result<(), Over> {
        while let Some(first) = self.next(worker)? {
            let first = match first {
                Ask::Beside(method, tells) => {
                    self.reads_beside(worker, &method, &tells)?;
                    continue;
                }
                ask => ask,
            };
            let waiting = &mut self.waiting;
            let (mut batch, left) = gather(first, &mut self.standing, || waiting.now().ok());
            if let Some(left) = left {
                waiting.held.push_front(left);
            }
            if batch.lends_faces {
                self.lends_faces = true;
                worker.offer_machine_faces();
            }
            if let Some(matching) = batch.matches {
                self.matching = matching;
                worker.by_method(&Method::MatchAs(matching))?;
            }
            if !batch.is_silent() {
                self.keeper.sending(&batch.commands);
                batch.commands = self.as_the_worker_says(std::mem::take(&mut batch.commands));
                let said = self.exchange(worker, &batch)?;
                self.tell(said);
            }
            if batch.rests {
                // One that will not read ahead is a slower turn and nothing else.
                unless_refused(worker.read_ahead(), &mut Vec::new())?;
            }
        }
        Ok(())
    }

    /// The next thing the window asks, waited for, with the page that is being read told when it is
    /// there: `None` where the window has let go of its end.
    ///
    /// The worker is asked for no more of the page while the window has not taken what it was told last:
    /// a worker that a document has taken over can neither fill this process with what it says nor keep
    /// the window taking it.
    fn next(&mut self, worker: &mut impl Worker) -> Result<Option<Ask>, Over> {
        while worker.is_reading() {
            match self.waiting.now() {
                Ok(ask) => return Ok(Some(ask)),
                Err(TryRecvError::Disconnected) => return Ok(None),
                Err(TryRecvError::Empty) => {}
            }
            let began = Instant::now();
            if !self.inbox.is_waiting() {
                self.reads_on(worker)?;
            }
            if worker.is_reading() {
                match self.waiting.within(PACE.saturating_sub(began.elapsed())) {
                    Ok(ask) => return Ok(Some(ask)),
                    Err(RecvTimeoutError::Disconnected) => return Ok(None),
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        }
        Ok(self.waiting.next())
    }

    /// Has the worker read its page further, and tells the window where something came of it.
    fn reads_on(&mut self, worker: &mut impl Worker) -> Result<(), Over> {
        let events = worker.read_on(&[])?;
        if events.is_empty() && worker.is_reading() {
            return Ok(());
        }
        let asked = Batch {
            asked: self.standing.questions.clone(),
            methods: self.standing.methods.clone(),
            ..Batch::default()
        };
        let mut brought = self.asked_of(worker, &asked)?;
        brought.events.splice(0..0, events);
        let said = self.taken_in(worker, brought, false)?;
        self.tell(said);
        Ok(())
    }
}

/// How the pages stand in the file `events` hand over, where they do: a save goes down alone, so that what
/// is answered behind it is of that file.
fn pages_as_saved(events: &[Event], answers: &[Made]) -> Option<usize> {
    let saved = |event| matches!(event, &Event::Saved { .. } | &Event::Appended { .. });
    events.iter().any(saved).then_some(())?;
    answers.iter().find_map(|made| match &made.answer {
        Some(ByMethod::Standing(standing)) => Some(standing.pages_put_in),
        _ => None,
    })
}

/// Of the pages that showed on the way the window hears of the last, which is the one that stands.
fn keep_the_last_of_each(events: &mut Vec<Event>) {
    let mut later = false;
    let mut kept: Vec<Event> = std::mem::take(events)
        .into_iter()
        .rev()
        .filter(|event| {
            !matches!(event, Event::PageChanged { .. }) || !std::mem::replace(&mut later, true)
        })
        .collect();
    kept.reverse();
    *events = kept;
}

#[cfg(test)]
#[path = "courier_tests.rs"]
mod tests;
