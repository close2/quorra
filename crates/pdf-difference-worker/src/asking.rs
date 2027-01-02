//! One question after another to a worker: how it is started, what it is handed, and what ends one that does
//! not come back.

use std::borrow::Cow;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use confined_transport::{Canceller, Host, Provided, SentDescriptor, TransportError};
use pdf_sandbox::lockdown::Profile;
use pdf_sandbox::{Allowance, Ended};
use pdf_syntax::FileBytes;

use crate::wire::{self, Held};
use crate::{IDENTITY, WORKER_PATH_VARIABLE, WORKER_PROGRAM};

/// How many threads of the worker spend processor time at once: the two it draws on, and the one that
/// waits for them and does the rest.
const THREADS: u32 = 3;

/// The most bytes of a worker's sentence that are kept.
const LONGEST_SENTENCE: usize = 512;

/// Why a question has no answer.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Lost {
    /// The worker is gone, or not to be believed, and another may do better.
    #[error("{0}")]
    Worker(String),
    /// No worker will answer it: the document does not open, or there is no worker.
    #[error("{0}")]
    ForGood(String),
}

/// A document as it crosses: its bytes, or how long the file is whose descriptor goes beside them.
pub(crate) enum Handed<'a> {
    Bytes(Cow<'a, [u8]>),
    /// No descriptor crosses on another system.
    #[cfg(unix)]
    OnDisk(u64),
}

impl<'a> Handed<'a> {
    /// `bytes`, and the descriptor to send with them where the document is on disk and one can cross.
    pub(crate) fn of(bytes: &'a FileBytes) -> (Self, Option<SentDescriptor<'a>>) {
        #[cfg(unix)]
        if let Some(descriptor) = bytes.descriptor() {
            let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            return (Self::OnDisk(length), Some(descriptor));
        }
        (Self::whole(bytes), None)
    }

    /// `bytes` themselves, wherever they are.
    pub(crate) fn whole(bytes: &'a FileBytes) -> Self {
        Self::Bytes(bytes.read(0..bytes.len()))
    }

    pub(crate) fn as_held(&self) -> Held<'_> {
        match self {
            Self::Bytes(bytes) => Held::Bytes(bytes),
            #[cfg(unix)]
            Self::OnDisk(length) => Held::OnDisk(*length),
        }
    }
}

/// The worker program, and what one answer of it may take.
#[derive(Clone, Copy)]
pub(crate) struct Worker<'a> {
    /// The program where it is not to be looked for beside this one.
    pub(crate) program: Option<&'a Path>,
    /// The processor time of one answer.
    pub(crate) an_answer: Duration,
    /// What ends it from another thread.
    pub(crate) canceller: &'a Canceller,
}

impl Worker<'_> {
    /// Starts one, which has read nothing yet.
    pub(crate) fn start(&self) -> Result<Host, Lost> {
        let program = match self.program {
            Some(program) => program.to_path_buf(),
            None => {
                confined_transport::program_beside_executable(WORKER_PROGRAM, WORKER_PATH_VARIABLE)
                    .map_err(|missing| {
                        Lost::ForGood(format!(
                            "{WORKER_PROGRAM} was {missing}; build it with `cargo build -p \
                             {WORKER_PROGRAM}`, or name it in {WORKER_PATH_VARIABLE}"
                        ))
                    })?
            }
        };
        let mut host = Host::start_under(&program, &IDENTITY, Profile::Interpreter, self.canceller)
            .map_err(|error| Lost::ForGood(error.to_string()))?;
        host.offer(Box::new(|request| {
            pdf_font::provider::open_a_face(request)
                .map(|(identity, content)| Provided { identity, content })
        }));
        Ok(host)
    }

    /// One question and its answer, with the worker ended where it spends more than its time on it.
    pub(crate) fn exchange(
        &self,
        host: &mut Host,
        kind: u8,
        payload: &[u8],
        descriptor: Option<SentDescriptor<'_>>,
    ) -> Result<(u8, Vec<u8>), Lost> {
        let gone = || Lost::Worker("the worker is gone".to_owned());
        let canceller = self.canceller;
        let process = canceller.process_id().ok_or_else(gone)?;
        let allowance = Allowance::start_on(process, self.an_answer, THREADS);
        let (answered, ended) = std::thread::scope(|scope| {
            let (done, waiting) = channel::<()>();
            let watching = std::thread::Builder::new()
                .name("what-changed-clock".to_owned())
                .spawn_scoped(scope, move || watch(canceller, &allowance, &waiting))
                .map_err(|error| Lost::ForGood(format!("no clock could be kept: {error}")))?;
            let answered = host.exchange(kind, payload, descriptor);
            drop(done);
            // The watch ends the worker or nothing; a fault in it is a worker nobody timed.
            let ended = watching.join().map_err(|_| gone())?;
            Ok((answered, ended))
        })?;
        match (answered, ended) {
            (_, Some(Ended::Spent)) => Err(Lost::Worker(
                "the worker spent its time on one answer".to_owned(),
            )),
            (_, Some(Ended::Ceiling { after })) => Err(Lost::Worker(format!(
                "the worker gave no answer in {} seconds",
                after.as_secs()
            ))),
            (Err(TransportError::Cancelled), None) => Err(Lost::ForGood("stopped".to_owned())),
            (Err(error), None) => Err(Lost::Worker(error.to_string())),
            (Ok((_, bytes)), None) if bytes.len() > wire::MOST_ANSWERED => {
                Err(Lost::Worker(format!("an answer of {} bytes", bytes.len())))
            }
            (Ok(answer), None) => Ok(answer),
        }
    }
}

/// Waits until the answer is there, and kills the worker where its time is over first.
fn watch(canceller: &Canceller, allowance: &Allowance, answered: &Receiver<()>) -> Option<Ended> {
    loop {
        let wait = match allowance.next_wait() {
            Ok(wait) => wait,
            Err(ended) => {
                canceller.kill();
                return Some(ended);
            }
        };
        if answered.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
            return None;
        }
    }
}

/// An answer that is not the one asked for: the worker's own sentence, or one about its kind.
pub(crate) fn refused(kind: u8, bytes: &[u8], lost: fn(String) -> Lost) -> Lost {
    if kind == wire::FRAME_REFUSED {
        lost(confined_transport::untrusted::sentence(
            bytes,
            LONGEST_SENTENCE,
        ))
    } else {
        Lost::Worker(format!("an answer of kind {kind}, which is none to this"))
    }
}
