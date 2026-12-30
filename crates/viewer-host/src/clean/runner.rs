//! One clean copy at a time, made in `quorra-transform-worker` on a thread of its own: started, looked
//! for on the window's timer, and stopped with a kill.
//!
//! The worker, its fences and what it is served from are the archive's ([`crate::archiving::runner`]).
//! A window whose worker is missing makes no clean copy and says so: this process parses the document
//! already, but to read a copy again and call it clean is the worker's, and one place says it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use confined_transport::Canceller;
use pdf_transform::clean::{FILES, LEFT, Without};
use pdf_transform::confined::Fences;
use viewer_core::{DocumentId, Secret};

use super::CopyTo;
use crate::archiving::Wake;
use crate::archiving::runner::{Serving, serve, worker};

/// The name the worker is given for the document.
const DOCUMENT: &str = "document.pdf";
/// The copy's name, held in memory on this side.
const OUTPUT: &str = "clean.pdf";
/// The descriptor the worker is told the password is on.
const PASSWORD_DESCRIPTOR: u32 = 3;

/// A finished copy, read again in the worker that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The whole file.
    pub bytes: Vec<u8>,
    /// How many bytes the document was, with what the person changed.
    pub before: usize,
    /// What was to go and is still there, in the worker's words; empty for a copy that is clean.
    pub left: Vec<String>,
    /// How many files are inside it.
    pub files: usize,
}

/// How a run ended.
#[derive(Debug)]
pub struct Finished {
    /// The document the copy is of, and where it goes.
    pub document: DocumentId,
    /// The place the person chose.
    pub place: PathBuf,
    /// The copy, not written yet; `None` where the person stopped it; or why there is none.
    pub made: Result<Option<Made>, String>,
}

/// A window's clean copies: at most one being made.
#[derive(Debug)]
pub struct Cleaner {
    sender: Sender<Finished>,
    receiver: Receiver<Finished>,
    running: Option<Canceller>,
}

impl Default for Cleaner {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            running: None,
        }
    }
}

impl Cleaner {
    /// Starts the copy `to` of the document whose bytes, as a save would write them, are `bytes`, and
    /// which opened with `password` where it needed one. `wake` is called when it has ended.
    ///
    /// # Errors
    ///
    /// The sentence that says why nothing was started: one is being made, the worker is not there, or
    /// no thread could be had.
    pub fn start(
        &mut self,
        to: CopyTo,
        bytes: pdf_syntax::FileBytes,
        password: Option<Secret>,
        wake: Wake,
    ) -> Result<(), String> {
        if self.running.is_some() {
            return Err(
                "A clean copy is being made already, so this one was not started.".to_owned(),
            );
        }
        let program = worker().map_err(|missing| {
            format!(
                "A part of this program is missing, so no clean copy was made. Installing it again \
                 helps (ADR 11330: {missing})"
            )
        })?;
        let canceller = Canceller::new();
        let (sender, stop) = (self.sender.clone(), canceller.clone());
        std::thread::Builder::new()
            .name("clean-copy".to_owned())
            .spawn(move || {
                let CopyTo {
                    document,
                    place,
                    clean,
                } = to;
                let made = made(
                    program,
                    clean.unwrap_or_default(),
                    bytes,
                    password,
                    canceller,
                );
                // A window that has closed has no receiver, and nobody is owed its copy.
                let _ = sender.send(Finished {
                    document,
                    place,
                    made,
                });
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|error| {
                format!("No clean copy was made: this computer gave no room for it ({error}).")
            })?;
        self.running = Some(stop);
        Ok(())
    }

    /// Stops the copy being made; whether there was one. Nothing is written of it.
    pub fn stop(&mut self) -> bool {
        if let Some(canceller) = &self.running {
            canceller.cancel();
        }
        self.running.is_some()
    }

    /// Whether one is being made.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// How the copy ended, where it has since the last look. One that ended in the moment before its
    /// stop reached it is stopped all the same: the person was told that nothing is written.
    pub fn collect(&mut self) -> Option<Finished> {
        let mut finished = self.receiver.try_recv().ok()?;
        if self.running.take().is_some_and(|stop| stop.is_cancelled()) {
            finished.made = Ok(None);
        }
        Some(finished)
    }

    /// How long to wait before looking again, or `None` where nothing is being made.
    #[must_use]
    pub const fn interval(&self) -> Option<Duration> {
        if self.running.is_some() {
            Some(crate::submit::LOOK)
        } else {
            None
        }
    }
}

/// The command line that asks for the copy, as `quorra-transform` reads it.
fn command_line(without: Without, password: bool) -> Vec<String> {
    let mut arguments = vec!["clean".to_owned()];
    for (ticked, flag) in [
        (without.notes, "--without-notes"),
        (without.who_and_when, "--without-who-and-when"),
        (without.picture_dots, "--smaller-pictures"),
    ] {
        if ticked {
            arguments.push(flag.to_owned());
        }
    }
    if password {
        arguments.push("--password-fd".to_owned());
        arguments.push(PASSWORD_DESCRIPTOR.to_string());
    }
    arguments.extend([DOCUMENT.to_owned(), "-o".to_owned(), OUTPUT.to_owned()]);
    arguments
}

/// The copy made in the worker, waited for on this thread.
fn made(
    program: PathBuf,
    without: Without,
    bytes: pdf_syntax::FileBytes,
    password: Option<Secret>,
    canceller: Canceller,
) -> Result<Option<Made>, String> {
    let before = bytes.len();
    let fences = Fences {
        password_list: None,
        named: vec![PathBuf::from(DOCUMENT)],
        descriptors: password
            .is_some()
            .then_some(PASSWORD_DESCRIPTOR)
            .into_iter()
            .collect(),
        outputs: OUTPUT.parse().into_iter().collect(),
        to_stdout: false,
        beside: None,
        tools: Vec::new(),
        target: String::new(),
    };
    // What the worker says is read from its lines at the end, so nobody listens as they come.
    let (sender, _) = channel();
    let mut served = serve(Serving {
        arguments: command_line(without, password.is_some()),
        bytes,
        password,
        program,
        fences,
        canceller,
        lines: Vec::new(),
        sender,
        wake: None,
        json: false,
        held: false,
    });
    if served.stopped {
        return Ok(None);
    }
    let copy = served.output(OUTPUT);
    let lines = &served.said.lines;
    let Some(bytes) = copy else {
        let why = match &served.ended {
            Err(why) => why.clone(),
            Ok(()) => lines.join("; "),
        };
        return Err(why);
    };
    let said = |word: &str| -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| line.trim_start().strip_prefix(word))
            .map(str::to_owned)
            .collect()
    };
    Ok(Some(Made {
        bytes,
        before,
        left: said(LEFT),
        files: said(FILES)
            .first()
            .and_then(|many| many.trim().parse().ok())
            .unwrap_or(0),
    }))
}

#[cfg(test)]
mod tests;
