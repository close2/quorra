//! How long one question to a confined worker may take, and what ends one that takes longer.
//!
//! The wire has no deadline by decision (`confined_transport`'s `Canceller` is what a host has
//! instead): only the host knows what it is
//! waiting for. A mount does know. A program that opened a file in it is standing still until the
//! worker answers, every other question to the same worker is behind that one, and the document
//! decides how long the work takes. So the limit is decided here, once for every face, and a face
//! has nothing to remember ([`AnswerWithin`], ADR 10485).
//!
//! **Two clocks, because one is not enough either way.** Processor time is what an honest page and
//! a hostile one can be told apart by on a busy machine, and a worker that sleeps spends none of
//! it; the wall clock ends that one, and is set where a stalled machine does not reach it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use confined_transport::Canceller;
use pdf_sandbox::Allowance;

use crate::worker::WorkerError;

/// How long a worker has for one question, on each of the two clocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerWithin {
    /// The processor time it may spend, over all its threads.
    pub processor: Duration,
    /// The wall-clock time that may pass, whatever it spent.
    pub wall: Duration,
}

impl Default for AnswerWithin {
    /// Two minutes of processor time and five minutes of clock.
    ///
    /// Stated choices. One picture has thirty seconds of processor time and three hundred of clock
    /// (`pdf_sandbox`, ADR 3133), and a page may hold several, so a question has more of the first
    /// and the same of the second.
    fn default() -> Self {
        Self {
            processor: Duration::from_mins(2),
            wall: Duration::from_mins(5),
        }
    }
}

/// The question a worker is on, as the thread that watches it sees it.
#[derive(Debug)]
struct Question {
    /// When it was put.
    began: Instant,
    /// Its processor time, where the worker has a process to read it from.
    allowance: Option<Allowance>,
}

/// What the watching thread and the thread that asks share.
#[derive(Debug, Default)]
struct Shared {
    /// The question being waited for, if one is.
    question: Option<Question>,
    /// What ended the worker, once this watch has.
    overran: Option<Overran>,
    /// Whether the watch is over.
    closed: bool,
}

/// Which limit a question passed, and when.
#[derive(Debug, Clone, Copy)]
struct Overran {
    /// How long it had been waited for.
    after: Duration,
    /// Whether it was the processor time.
    working: bool,
}

/// One thread for a worker's life, which ends the worker if a question takes too long.
///
/// A thread for the worker rather than one for each question: a listing of a large directory is
/// thousands of questions, and each is answered in less time than a thread takes to start.
#[derive(Debug)]
pub(crate) struct Watch {
    /// The state, and what is signalled when it changes.
    shared: Arc<(Mutex<Shared>, Condvar)>,
    /// What ends the worker.
    canceller: Canceller,
    /// The limits.
    within: AnswerWithin,
    /// The thread, taken when the watch is dropped.
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// A watch over the worker `canceller` ends, with no question on it yet.
    ///
    /// # Errors
    ///
    /// The system's, for a thread that could not be started. The worker is not used without one.
    pub(crate) fn start(canceller: &Canceller, within: AnswerWithin) -> std::io::Result<Self> {
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let thread = {
            let (shared, canceller) = (Arc::clone(&shared), canceller.clone());
            std::thread::Builder::new()
                .name(String::from("pdf-vfs-deadline"))
                .spawn(move || watch(&shared, &canceller, within))?
        };
        Ok(Self {
            shared,
            canceller: canceller.clone(),
            within,
            thread: Some(thread),
        })
    }

    /// Runs `asking`, one question to the worker, and answers what it answered — or, where the
    /// question took too long and the worker was ended for it, that.
    pub(crate) fn over<T>(
        &self,
        asking: impl FnOnce() -> Result<T, WorkerError>,
    ) -> Result<T, WorkerError> {
        self.set(Some(Question {
            began: Instant::now(),
            // `None` while the worker is only being started: there is no process to read yet, and
            // the wall clock is the bound.
            allowance: self
                .canceller
                .process_id()
                .map(|process| Allowance::start(process, self.within.processor)),
        }));
        let answered = asking();
        let overran = self.set(None);
        match (answered, overran) {
            // An answer that arrived as the time ran out is an answer still.
            (Ok(answer), _) => Ok(answer),
            (Err(_), Some(Overran { after, working })) => {
                Err(WorkerError::Overran { after, working })
            }
            (Err(error), None) => Err(error),
        }
    }

    /// Whether this watch has ended its worker.
    pub(crate) fn has_ended_it(&self) -> bool {
        held(&self.shared.0).overran.is_some()
    }

    /// Puts `question` in front of the watching thread, and answers what it has ended so far.
    fn set(&self, question: Option<Question>) -> Option<Overran> {
        let mut shared = held(&self.shared.0);
        shared.question = question;
        self.shared.1.notify_all();
        shared.overran
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        held(&self.shared.0).closed = true;
        self.shared.1.notify_all();
        if let Some(thread) = self.thread.take() {
            // It holds nothing and waits for nothing but the signal just given.
            let _ = thread.join();
        }
    }
}

/// The lock. Nothing under it can panic, so a poisoned one holds what it held.
fn held(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The watching thread: sleeps until the question on the worker could have run out, looks, and
/// ends the worker where it has.
fn watch(shared: &(Mutex<Shared>, Condvar), canceller: &Canceller, within: AnswerWithin) {
    let mut state = held(&shared.0);
    while !state.closed {
        let Some(question) = &state.question else {
            state = shared.1.wait(state).unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        let after = question.began.elapsed();
        let left = within.wall.saturating_sub(after);
        // The allowance's own ceiling is a multiple of its processor time and is past the wall
        // clock here, so an `Err` is the processor time unless the wall clock is out as well.
        let wait = match question.allowance.as_ref().map(Allowance::next_wait) {
            Some(Ok(wait)) => wait.min(left),
            Some(Err(_)) => Duration::ZERO,
            None => left,
        };
        if wait.is_zero() {
            state.overran = Some(Overran {
                after,
                working: !left.is_zero(),
            });
            state.question = None;
            // Under the lock, so that the question is answered as overrun and never as cancelled;
            // the call only signals.
            canceller.cancel();
            continue;
        }
        state = shared
            .1
            .wait_timeout(state, wait)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}
