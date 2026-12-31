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

use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_sandbox::lockdown::Confinement;
use viewer_confined::wire::Question;
use viewer_confined::{Canceller, Confined, ConfinedError, Reply, Traffic};
use viewer_core::{Command, Event, Query};

use super::held::is_of_the_page;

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
        /// The command.
        command: Box<Command>,
        /// Its number, which comes back as [`Said::through`].
        number: u64,
        /// What the window will ask next, as far as that is foreseen.
        questions: Vec<Question>,
    },
    /// Answer this too.
    Answer(Question),
    /// Read the page the document just opened stands at ([`Confined::anticipate`]).
    Anticipate,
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
    /// The number of the last command that was performed before these answers were given.
    pub(super) through: u64,
    /// Whether a page of the screen is still being read, by the worker's word.
    pub(super) reading: bool,
    /// What the worker would not do or answer, in its own words.
    pub(super) refusals: Vec<String>,
    /// What confines the worker, said once, when it runs.
    pub(super) confinement: Option<Confinement>,
    /// What has crossed so far.
    pub(super) traffic: Traffic,
    /// Why there will be no more, where the worker is gone.
    pub(super) ended: Option<ConfinedError>,
}

/// A page that was being read is there: what was answered of it before is not known any longer.
pub(super) fn a_page_came(answers: &mut [Answered]) {
    for answer in answers {
        if is_of_the_page(answer.question.as_query()) {
            answer.through = None;
        }
    }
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
        before.events.extend(said.events);
        before.refusals.extend(said.refusals);
        if before.reading && !said.reading {
            a_page_came(&mut before.answers);
        }
        for answer in said.answers {
            before.answers.retain(|old| old.question != answer.question);
            before.answers.push(answer);
        }
        before.through = said.through;
        before.reading = said.reading;
        before.confinement = said.confinement.or(before.confinement);
        before.traffic = said.traffic;
        before.ended = said.ended.or(before.ended.take());
    }

    /// The lock, whoever panicked while holding it: each write above leaves a whole value.
    fn held(&self) -> std::sync::MutexGuard<'_, Option<Said>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Starts a worker under `canceller` and answers `asks` into `inbox` until the window lets go of its end
/// or the worker is gone, calling `wake` whenever there is something to take.
///
/// The worker is started here rather than by the caller, so that the process's start and its confinement
/// are no wait of the window's either.
pub(super) fn run(
    canceller: &Canceller,
    asks: &Receiver<Ask>,
    inbox: &Inbox,
    wake: &(dyn Fn() + Send),
) {
    let ended = match Confined::start_with(canceller) {
        Ok(mut confined) => {
            inbox.put(Said {
                confinement: Some(confined.confinement()),
                ..Said::default()
            });
            wake();
            serve(&mut confined, asks, inbox, wake)
            // The worker is ended and waited for here, before the window hears that it is gone: one that
            // starts another at once never has two.
        }
        Err(problem) => Err(problem),
    };
    if let Err(problem) = ended {
        inbox.put(Said {
            ended: Some(problem),
            ..Said::default()
        });
        wake();
    }
}

/// The worker as this thread uses it.
trait Worker {
    /// [`Confined::is_reading`].
    fn is_reading(&self) -> bool;
    /// Performs `commands`, with `questions` behind them.
    fn perform(
        &mut self,
        commands: &[Command],
        questions: &[Query<'_>],
    ) -> Result<Vec<Event>, ConfinedError>;
    /// Reads the page further, with `questions` behind.
    fn read_on(&mut self, questions: &[Query<'_>]) -> Result<Vec<Event>, ConfinedError>;
    /// [`Confined::anticipate`].
    fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError>;
    /// The answer to one question, which may be here already.
    fn answer(&mut self, question: Query<'_>) -> Result<Reply, ConfinedError>;
    /// [`Confined::traffic`].
    fn traffic(&self) -> Traffic;
}

impl Worker for Confined {
    fn is_reading(&self) -> bool {
        Self::is_reading(self)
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

    fn read_on(&mut self, questions: &[Query<'_>]) -> Result<Vec<Event>, ConfinedError> {
        self.ask_behind(questions)?;
        Self::read_on(self)
    }

    fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError> {
        Self::anticipate(self)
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
}

/// What goes down in one exchange.
#[derive(Debug, Default)]
struct Batch {
    /// The commands, in order.
    commands: Vec<Command>,
    /// Whether page one is read first.
    anticipate: bool,
    /// The questions asked by themselves. Where nothing else goes down, only these do: what the window
    /// holds beside them is still true.
    asked: Vec<Question>,
}

impl Batch {
    /// Whether this changes nothing the window was told before.
    const fn only_asks(&self) -> bool {
        self.commands.is_empty() && !self.anticipate
    }
}

/// [`run`]'s loop: `Ok` where the window has let go of its end.
fn serve(
    worker: &mut impl Worker,
    asks: &Receiver<Ask>,
    inbox: &Inbox,
    wake: &(dyn Fn() + Send),
) -> Result<(), ConfinedError> {
    let mut standing = Standing::default();
    let mut left_over = None;
    loop {
        let first = match left_over.take() {
            Some(ask) => ask,
            None => match next(worker, &mut standing, asks, inbox, wake)? {
                Some(ask) => ask,
                None => return Ok(()),
            },
        };
        let batch;
        (batch, left_over) = gather(first, &mut standing, || asks.try_recv().ok());
        let said = exchange(worker, &mut standing, &batch)?;
        inbox.put(said);
        wake();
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
            Ask::Answer(question) => {
                standing.also([question.clone()]);
                batch.asked.push(question);
            }
            Ask::Anticipate if batch.commands.is_empty() => {
                (batch.anticipate, alone) = (true, true);
            }
            Ask::Perform {
                command,
                number,
                questions,
            } if !alone && (batch.commands.is_empty() || goes_with_others(&command)) => {
                if batch.commands.is_empty() {
                    standing.questions.clear();
                }
                alone = !goes_with_others(&command);
                standing.also(questions);
                standing.through = number;
                batch.commands.push(*command);
            }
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
    )
}

/// Performs `batch` and answers the standing questions after it.
fn exchange(
    worker: &mut impl Worker,
    standing: &mut Standing,
    batch: &Batch,
) -> Result<Said, ConfinedError> {
    let asked = if batch.only_asks() {
        batch.asked.clone()
    } else {
        standing.questions.clone()
    };
    let questions: Vec<Query<'_>> = asked.iter().map(Question::as_query).collect();
    let mut refusals = Vec::new();
    let mut events = Vec::new();
    if batch.anticipate {
        events = unless_refused(worker.anticipate(), &mut refusals)?.unwrap_or_default();
    }
    events.extend(
        unless_refused(worker.perform(&batch.commands, &questions), &mut refusals)?
            .unwrap_or_default(),
    );
    if worker.is_reading() && !batch.only_asks() {
        // An ordinary page is read within this, and arrives with the command that asked for it.
        events.extend(worker.read_on(&questions)?);
    }
    answers(worker, standing, asked, events, refusals)
}

/// Reads the answers to `asked`, after what caused `events`.
fn answers(
    worker: &mut impl Worker,
    standing: &mut Standing,
    asked: Vec<Question>,
    events: Vec<Event>,
    mut refusals: Vec<String>,
) -> Result<Said, ConfinedError> {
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
    Ok(Said {
        events,
        answers: given,
        through: standing.through,
        reading: worker.is_reading(),
        refusals,
        confinement: None,
        traffic: worker.traffic(),
        ended: None,
    })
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

/// The next thing the window asks, waited for, with the page that is being read told when it is there:
/// `None` where the window has let go of its end.
///
/// The worker is asked for no more of the page while the window has not taken what it was told last: a
/// worker that a document has taken over can neither fill this process with what it says nor keep the
/// window taking it.
fn next(
    worker: &mut impl Worker,
    standing: &mut Standing,
    asks: &Receiver<Ask>,
    inbox: &Inbox,
    wake: &(dyn Fn() + Send),
) -> Result<Option<Ask>, ConfinedError> {
    while worker.is_reading() {
        match asks.try_recv() {
            Ok(ask) => return Ok(Some(ask)),
            Err(TryRecvError::Disconnected) => return Ok(None),
            Err(TryRecvError::Empty) => {}
        }
        let began = Instant::now();
        if !inbox.is_waiting() {
            let events = worker.read_on(&[])?;
            if !events.is_empty() || !worker.is_reading() {
                let asked = standing.questions.clone();
                let questions: Vec<Query<'_>> = asked.iter().map(Question::as_query).collect();
                worker.perform(&[], &questions)?;
                inbox.put(answers(worker, standing, asked, events, Vec::new())?);
                wake();
            }
        }
        if worker.is_reading() {
            match asks.recv_timeout(PACE.saturating_sub(began.elapsed())) {
                Ok(ask) => return Ok(Some(ask)),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
    Ok(asks.recv().ok())
}

#[cfg(test)]
#[path = "courier_tests.rs"]
mod tests;
