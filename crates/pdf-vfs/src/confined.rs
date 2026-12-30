//! The broker's side of RFC 0003 section 6: a [`crate::worker::Worker`] that is another process.
//!
//! # What this is, and what it is not
//!
//! [`crate::InProcessWorkers`] answers in the calling process. **A face may not ship on it**, and
//! `doc/todo/58` §4 says why in one sentence: a mount is entered by anything that touches a
//! folder, so a file manager will open a document nobody chose to open, with the user's full
//! privileges. This module is the other implementation — and it is a *transport* change and
//! nothing else, which is the property `crate::worker`'s seam was shaped to make true:
//!
//! - [`crate::worker::Query`] and [`crate::worker::Answer`] are plain data with no borrow, no
//!   path and no descriptor in them, so a question is a message.
//! - A worker is created once per generation, which is exactly the moment a broker opens the file
//!   and passes the descriptor across with `SCM_RIGHTS` (ADR 0812).
//! - [`crate::worker::WorkerError`] is the same population from both, so a face cannot behave
//!   differently depending on which one answered it.
//!
//! # The document crosses as an open file, not as bytes
//!
//! `pdf_syntax::FileBytes::on_disk` is what `crate::FileBacking` produces, and its descriptor
//! rides beside the open frame's header. The worker reads it with `pread64` where the file's
//! offsets point and can ask the filesystem nothing about it — not even its length, which crosses
//! in the frame. A document held in memory (a test's `crate::MemoryBacking`, a face that has
//! already read the bytes) crosses whole instead, which is the same choice `viewer-confined` makes
//! and for the same reason: there is no descriptor to send.
//!
//! # A dead worker is an error, never a hang
//!
//! The worker is killable by design — by its own seccomp filter, by the address-space ceiling, by
//! a panic under `panic = "abort"`. Every one of those closes its output, which is what makes the
//! broker's blocking read return, and it arrives as [`crate::worker::WorkerError::Transport`] with
//! the worker's own last words in it. [`Confined::is_alive`] then answers `false` for ever, and
//! `crate::Vfs` throws the generation away rather than asking a corpse — so the *next* operation
//! on the mount starts a fresh worker over the same file.
//!
//! A worker that neither answers nor dies is ended by [`crate::AnswerWithin`]'s clocks, and the
//! questions that were waiting behind the one it was ended for are asked of the next worker
//! ([`WorkerError::NotAsked`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use confined_transport::{Canceller, Host, Provided};
use pdf_font::provider::MachineFaces;
use pdf_syntax::FileBytes;
use pdf_transform::{Budget, Policy, Secret};

use crate::deadline::{AnswerWithin, Watch};
use crate::serve::{WORKER_PATH_VARIABLE, WORKER_PROGRAM};
use crate::wire::{self, Document};
use crate::worker::{Answer, Query, Worker, WorkerError, Workers};

/// Workers that answer in a confined process of their own.
///
/// One per generation of one document, started by [`Workers::spawn`] and ended when the
/// [`Confined`] it produced is dropped.
#[derive(Debug, Default, Clone, Copy)]
pub struct ConfinedWorkers {
    /// Whether this broker offers its workers the faces installed on this machine.
    ///
    /// `doc/todo/59`'s port. The default is [`MachineFaces::Withheld`], which is the worker ADR
    /// 0870 left: it substitutes from the compiled-in faces and says so under §9.10.2. A face
    /// that offers instead has decided that its user's own font files may be read on its user's
    /// behalf — and pays for it by parsing them in *this* process, which is the trade ADR 0880
    /// writes down.
    pub faces: MachineFaces,
    /// How long a worker has to answer one question before it is ended.
    ///
    /// A field with a default rather than an argument, so that a face that says nothing has the
    /// limit every other face has.
    pub answer_within: AnswerWithin,
}

impl ConfinedWorkers {
    /// Starts one, and hands back the worker itself rather than the trait object.
    ///
    /// [`Workers::spawn`] is this boxed. The concrete form is what a face wants when it needs
    /// [`Confined::confinement`] — the sentence to print where the kernel granted less than the
    /// build asked for — or [`Confined::canceller`].
    ///
    /// # Errors
    ///
    /// [`WorkerError::Refused`] where the program is not beside this one,
    /// [`WorkerError::Transport`] where it could not be started or never greeted, and whatever
    /// the document itself is refused for.
    pub fn start(
        bytes: &FileBytes,
        password: Option<&Secret>,
        policy: Policy,
        budget: Budget,
        faces: MachineFaces,
        answer_within: AnswerWithin,
    ) -> Result<Confined, WorkerError> {
        let program = confined_transport::program_beside_executable(
            WORKER_PROGRAM,
            WORKER_PATH_VARIABLE,
        )
        .map_err(|missing| {
            WorkerError::Refused(format!(
                "the confined generator `{WORKER_PROGRAM}` {missing} — build it with `cargo build \
                 -p pdf-vfs --bins`, or name it with ${WORKER_PATH_VARIABLE}"
            ))
        })?;
        // The profile the worker applies itself on Unix (`serve::confine`); on Windows the starter
        // lays its layers and ceiling on before it runs, which a Windows face would inherit (ADR
        // 5389). Off Windows `start_under` is `start`.
        // Watched from before it exists: a program that starts and never greets is as stuck as one
        // that never answers.
        let canceller = Canceller::new();
        let watch = Watch::start(&canceller, answer_within).map_err(|error| {
            WorkerError::Refused(format!(
                "the thread that ends a generator that does not answer could not be started \
                 ({error}), and no generator is started without it"
            ))
        })?;
        let mut host = watch.over(|| {
            Ok(Host::start_under(
                &program,
                &wire::IDENTITY,
                pdf_sandbox::lockdown::Profile::Interpreter,
                &canceller,
            )?)
        })?;
        // The resource port, before the first frame, because the worker may ask during any of
        // them. A host that says nothing here answers *nothing offered* and its worker draws the
        // page from the compiled-in faces — see [`MachineFaces`].
        if faces == MachineFaces::Offered {
            host.offer(Box::new(|request| {
                pdf_font::provider::open_a_face(request)
                    .map(|(identity, content)| Provided { identity, content })
            }));
        }

        // The document, once, at spawn. `descriptor()` answers `Some` only for a file this
        // process opened on disk, which is what makes the two arms below exhaustive rather than a
        // preference: there is nothing else a `FileBytes` can be. Off Unix no descriptor crosses
        // the pipe, so the document crosses as bytes, as the transform worker's does (ADR 5389).
        #[cfg(unix)]
        let descriptor = bytes.descriptor();
        #[cfg(not(unix))]
        let descriptor: Option<confined_transport::SentDescriptor<'_>> = None;
        // In memory this borrows; on disk it would read the whole file, which is exactly why the
        // descriptor arm exists and is taken first. `Cow::Borrowed` either way for the memory
        // case, so nothing is copied on the way into the frame.
        let whole = if descriptor.is_some() {
            std::borrow::Cow::Borrowed(&[][..])
        } else {
            bytes.read(0..bytes.len())
        };
        let payload = wire::encode_open(
            policy,
            &budget,
            password.map(Secret::reveal),
            match descriptor {
                Some(_) => Document::OnDisk {
                    length: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                },
                None => Document::Bytes(&whole),
            },
        );
        let (kind, answer) =
            watch.over(|| Ok(host.exchange(wire::FRAME_OPEN, &payload, descriptor)?))?;
        drop(payload);
        drop(whole);
        match kind {
            wire::FRAME_READY => Ok(Confined {
                canceller,
                confinement: host.confinement(),
                host: Mutex::new(host),
                alive: AtomicBool::new(true),
                watch,
            }),
            wire::FRAME_REFUSAL => Err(refusal(&answer)),
            _ => Err(WorkerError::Mismatched {
                got: "an unrecognised frame",
                wanted: "a worker holding the document",
            }),
        }
    }
}

impl ConfinedWorkers {
    /// Whether the document at `document` opens with `password`, which a face asks before it makes a
    /// folder of it, while there is still somebody to ask for one. The worker that says so ends here.
    ///
    /// # Errors
    ///
    /// [`WorkerError::PasswordRequired`] where it does not, and whatever [`Self::start`] says else.
    pub fn opens(
        &self,
        document: &std::path::Path,
        password: Option<&Secret>,
        config: &crate::Config,
    ) -> Result<(), WorkerError> {
        let bytes = FileBytes::on_disk(document)
            .map_err(|error| WorkerError::Refused(format!("it cannot be read ({error})")))?;
        self.spawn(bytes, password, config.policy, config.budget)
            .map(drop)
    }
}

impl Workers for ConfinedWorkers {
    fn spawn(
        &self,
        bytes: FileBytes,
        password: Option<&Secret>,
        policy: Policy,
        budget: Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(Self::start(
            &bytes,
            password,
            policy,
            budget,
            self.faces,
            self.answer_within,
        )?))
    }
}

/// One document, answered by a confined process.
#[derive(Debug)]
pub struct Confined {
    /// The wire. Behind a mutex because [`Worker::ask`] takes `&self` — a `Vfs` is shared between
    /// a face's threads — and one worker answers one question at a time.
    host: Mutex<Host>,
    /// The handle that ends the worker, taken once beside the wire rather than through its lock:
    /// the lock is held for a whole exchange, and the canceller is what
    /// ends one (review 2317's C03, ADR 3944).
    canceller: Canceller,
    /// What the worker reported in its greeting, kept for the same reason.
    confinement: pdf_sandbox::lockdown::Confinement,
    /// Whether it can still be asked anything. Set once, never cleared.
    alive: AtomicBool,
    /// What ends it where a question takes too long.
    watch: Watch,
}

impl Confined {
    /// What confinement the worker reached.
    ///
    /// A **report** rather than a promise: a kernel can refuse what a build offers, so a face that
    /// has to say what it got asks the worker rather than the build.
    /// `pdf_sandbox::lockdown::Confinement::shortfall` is the sentence to print when it is not
    /// everything.
    #[must_use]
    pub fn confinement(&self) -> pdf_sandbox::lockdown::Confinement {
        self.confinement
    }

    /// A handle another thread can end this worker with.
    ///
    /// See [`Canceller`] for why the only cancel on this boundary is one the confined process
    /// cannot decline. A face holds one so that a person who navigated away from a folder is not
    /// waiting on a render nobody wants any more; ending it makes the next operation on the mount
    /// start a fresh worker.
    #[must_use]
    ///
    /// Answered without the wire's lock, so it is there while a question is in flight — which is
    /// when it is wanted.
    pub fn canceller(&self) -> Canceller {
        self.canceller.clone()
    }
}

impl Worker for Confined {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.exchange(&wire::encode_query(query))
    }

    /// The question with a person's *yes* behind it, as the one extra byte `Query::Consented`
    /// is on the wire.
    ///
    /// Encoded rather than *built*: wrapping would mean owning the query, and an insertion
    /// carries a whole document. `wire::encode_consented` writes the tag and then the same bytes
    /// `encode_query` writes, so a copy of that document is not the price of a consent.
    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.exchange(&wire::encode_consented(query))
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

impl Confined {
    /// One encoded question across the wire, and the answer or the refusal that came back.
    fn exchange(&self, payload: &[u8]) -> Result<Answer, WorkerError> {
        let exchanged = {
            let mut host = self
                .host
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Asked once the lock is held, because this question may have waited for it behind the
            // one that ended the worker: nothing is known about this one then, and it is asked
            // again of the next worker rather than answered with somebody else's failure.
            if !self.alive.load(Ordering::SeqCst) || self.watch.has_ended_it() {
                self.alive.store(false, Ordering::SeqCst);
                return Err(WorkerError::NotAsked);
            }
            let exchanged = self
                .watch
                .over(|| Ok(host.exchange(wire::FRAME_QUERY, payload, None)?));
            if exchanged.is_err() {
                // While the lock is still held, so that the next in line finds it.
                self.alive.store(false, Ordering::SeqCst);
            }
            exchanged
        };
        let (kind, answer) = match exchanged {
            Ok(answered) => answered,
            Err(error) => {
                // Every transport failure ends this worker for good. A worker that answered a
                // pipe error and was asked again would produce a second, stranger error about a
                // closed descriptor; a face that showed the first and tried again gets a *new*
                // worker instead, which is `Vfs`'s doing and this flag's.
                return Err(error);
            }
        };
        match kind {
            wire::FRAME_ANSWER => wire::decode_answer(&answer)
                .map_err(|error| WorkerError::Refused(undecoded(&error))),
            wire::FRAME_REFUSAL => Err(refusal(&answer)),
            _ => Err(WorkerError::Mismatched {
                got: "an unrecognised frame",
                wanted: "an answer or a refusal",
            }),
        }
    }
}

/// Reads a refusal frame into the error it is.
///
/// A refusal this build cannot decode is still a refusal — the worker said *something* and the
/// frame said it was a refusal — so it comes back as one rather than as a decoding fault nobody
/// can act on.
fn refusal(payload: &[u8]) -> WorkerError {
    wire::decode_refusal(payload).unwrap_or_else(|error| {
        WorkerError::Refused(format!(
            "the confined generator refused, in words this build cannot read: {}",
            undecoded(&error)
        ))
    })
}

/// Why a message could not be read, as a face may show it: the error quotes what the worker sent,
/// at the length the worker sent it (ADR 10413).
fn undecoded(error: &wire::WireError) -> String {
    use confined_transport::untrusted::{SENTENCE_BYTES, said};

    said(&error.to_string(), SENTENCE_BYTES)
}

#[cfg(all(test, unix))]
#[path = "../../../tools/conformance/test-support/runnable.rs"]
mod runnable;

#[cfg(all(test, unix))]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "test code: a fixture that cannot be written has found no defect in the mount"
    )]

    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use confined_transport::{Canceller, Host, TransportError, greeting};
    use pdf_sandbox::lockdown::{Confinement, LandlockLevel, SystemCalls};

    use super::Confined;
    use crate::deadline::{AnswerWithin, Watch};
    use crate::wire;
    use crate::worker::WorkerError;

    /// A worker that greets as this mount's worker does and then answers nothing: a script that
    /// writes the greeting and becomes `sleep`, holding its output open. It confines nothing and
    /// says so, because the host's half is what is under test.
    fn a_worker_that_never_answers(test: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "pdf-vfs-never-answers-{test}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).expect("a directory for the script");
        let said = directory.join("greeting");
        let unconfined = Confinement {
            landlock: LandlockLevel::Unavailable,
            address_space_limit: 0,
            system_calls: SystemCalls::Unfiltered,
        };
        std::fs::write(&said, greeting::encode(&wire::IDENTITY, unconfined)).expect("the greeting");
        let script = directory.join("worker");
        super::runnable::write_runnable(
            &script,
            format!("#!/bin/sh\ncat '{}'\nexec sleep 60\n", said.display()),
        )
        .expect("the script, runnable");
        script
    }

    /// The mount's half over that worker, with these limits on a question.
    fn stuck(script: &std::path::Path, within: AnswerWithin) -> Confined {
        let host = Host::start(script, &wire::IDENTITY, &Canceller::new()).expect("it greets");
        let canceller = host.canceller();
        Confined {
            watch: Watch::start(&canceller, within).expect("a thread"),
            canceller,
            confinement: host.confinement(),
            host: Mutex::new(host),
            alive: AtomicBool::new(true),
        }
    }

    /// A question that is never answered ends by the mount's own clock, with nobody holding a
    /// canceller, and the sentence says how long it was waited for. The question behind it is told
    /// that it was never asked, which is what has it asked again (review 2387's Y34).
    #[test]
    fn a_question_nobody_answers_ends_by_the_clock_and_the_next_one_was_not_asked() {
        let script = a_worker_that_never_answers("clock");
        let within = AnswerWithin {
            wall: Duration::from_millis(500),
            ..AnswerWithin::default()
        };
        let confined = Arc::new(stuck(&script, within));
        let (answered, answers) = mpsc::channel();
        for _ in 0..2 {
            let (asking, answered) = (Arc::clone(&confined), answered.clone());
            std::thread::spawn(move || {
                let _ = answered.send(asking.exchange(&[0]));
            });
        }
        let mut said = [(); 2].map(|()| {
            answers
                .recv_timeout(Duration::from_secs(30))
                .expect("both questions are answered")
                .expect_err("neither by the worker")
        });
        said.sort_by_key(|error| matches!(error, WorkerError::NotAsked));
        assert!(
            matches!(&said[0], WorkerError::Overran { after, working: false }
                if *after >= within.wall),
            "{said:?}"
        );
        assert!(matches!(said[1], WorkerError::NotAsked), "{said:?}");
        assert!(!crate::worker::Worker::is_alive(&*confined));
        let _ = std::fs::remove_dir_all(script.parent().expect("the script's directory"));
    }

    /// The canceller is there while a question is in flight, and it ends the question (review
    /// 2317's C03): what `Confined::canceller` documents a face holding it for.
    #[test]
    fn the_canceller_is_reached_while_a_question_is_in_flight() {
        let script = a_worker_that_never_answers("cancelled");
        let confined = Arc::new(stuck(&script, AnswerWithin::default()));
        let (answered, answer) = mpsc::channel();
        let asking = Arc::clone(&confined);
        std::thread::spawn(move || {
            let _ = answered.send(asking.exchange(&[0]));
        });
        std::thread::sleep(Duration::from_millis(100));
        let (handed, handle) = mpsc::channel();
        let reaching = Arc::clone(&confined);
        std::thread::spawn(move || {
            let _ = handed.send(reaching.canceller());
        });
        let canceller = handle
            .recv_timeout(Duration::from_secs(1))
            .expect("the canceller is handed over while the question waits");
        canceller.cancel();
        let outcome = answer
            .recv_timeout(Duration::from_secs(5))
            .expect("the question ends once the worker is cancelled");
        assert!(
            matches!(
                outcome,
                Err(WorkerError::Transport(TransportError::Cancelled))
            ),
            "{outcome:?}"
        );
        let _ = std::fs::remove_dir_all(script.parent().expect("the script's directory"));
    }
}
