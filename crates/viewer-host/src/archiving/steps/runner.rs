//! The conversion of the third step: run in `quorra-transform-worker` into this process's memory, its
//! losses or what stands in its way told as facts (ADR 11666), and stopped with a kill.
//!
//! The worker, its fences, the tools a profile names and what it is served from are
//! [`crate::archiving::runner`]'s. A profile with answers of the person's is a file the worker reads by
//! name and gets out of this process's memory, so nothing is written for it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use confined_transport::Canceller;
use pdf_archive_convert::facts::{Answer, Fact, with_answers};
use viewer_core::{Archiving, Secret};

use crate::archiving::runner::{OUTPUT, Serving, command_line, fences, serve, worker};
use crate::archiving::{Wake, planned_by, the_profile};

/// What is added to a profile's name where a person's answers are in it.
const WITH_ANSWERS: &str = "-with-answers";

/// The name of the profile's file that is in this process's memory.
const ANSWERED: &str = "with-answers.toml";

/// What the worker answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Came {
    /// What it told.
    pub(super) facts: Vec<Fact>,
    /// The archive, where one was made.
    pub(super) file: Option<Vec<u8>>,
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NoAnswer {
    /// The worker ended before it answered, as one does that reaches the bound of its memory.
    Died,
    /// In its own words.
    Said(String),
}

/// Why nothing was begun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NotBegun {
    /// The worker is not there, which is a question of its own (ADR 4443).
    Missing,
    /// This sentence says it.
    Said(String),
}

/// A conversion on its way.
#[derive(Debug)]
pub(super) struct Running {
    canceller: Canceller,
    receiver: Receiver<Result<Came, NoAnswer>>,
}

/// Nobody waits for it any more, so the worker is ended.
impl Drop for Running {
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}

impl Running {
    /// Converts `bytes` as `asked`, with `answers` in the profile's text. `wake` is called when it ends.
    pub(super) fn begin(
        asked: &Archiving,
        answers: &[(String, Answer)],
        bytes: pdf_syntax::FileBytes,
        password: Option<Secret>,
        wake: Wake,
    ) -> Result<Self, NotBegun> {
        let program = worker().map_err(|_| NotBegun::Missing)?;
        let mut lines = Vec::new();
        let mut files = Vec::new();
        let planned = the_profile(asked, &mut lines).and_then(|(name, text, file)| {
            if answers.is_empty() {
                return planned_by(asked, (name, text, file), &mut lines);
            }
            let name = format!("{name}{WITH_ANSWERS}");
            let text = with_answers(&text, &name, answers);
            // Beside the profile it was, so that a press it names relative to itself is found.
            let place = file
                .as_deref()
                .and_then(Path::parent)
                .map_or_else(|| PathBuf::from(ANSWERED), |folder| folder.join(ANSWERED));
            files.push((place.clone(), text.clone().into_bytes()));
            planned_by(asked, (name, text, Some(place)), &mut lines)
        });
        let Some(planned) = planned else {
            return Err(NotBegun::Said(lines.pop().unwrap_or_default())); // not a repair: the last line says why.
        };
        let arguments = command_line(asked, &planned, password.is_some(), Some("facts"));
        let fences = fences(asked, &planned, password.is_some());
        let canceller = Canceller::new();
        let stop = canceller.clone();
        let (sender, receiver) = channel();
        std::thread::Builder::new()
            .name("archive-steps".to_owned())
            .spawn(move || {
                // What the worker says is an operator's report; the facts are what is shown.
                let (unheard, _) = channel();
                let served = serve(Serving {
                    bytes,
                    password,
                    chosen: Vec::new(),
                    files,
                    program,
                    arguments,
                    fences,
                    canceller: stop,
                    lines: Vec::new(),
                    sender: unheard,
                    wake: None,
                    json: true,
                    held: false,
                });
                // A dialogue that was put away has no receiver, and nobody is owed the answer.
                let _ = sender.send(answered(served));
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|error| {
                NotBegun::Said(format!("This computer gave no room for it ({error})."))
            })?;
        Ok(Self {
            canceller,
            receiver,
        })
    }

    /// The answer, where it is there.
    pub(super) fn look(&self) -> Option<Result<Came, NoAnswer>> {
        match self.receiver.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Disconnected) => Some(Err(NoAnswer::Died)),
            Err(TryRecvError::Empty) => None,
        }
    }
}

fn answered(mut served: crate::archiving::runner::Served) -> Result<Came, NoAnswer> {
    let facts: Vec<Fact> = served.printed().lines().filter_map(Fact::read).collect();
    let file = served.output(OUTPUT);
    let stands = facts.iter().any(|fact| matches!(fact, Fact::Stands { .. }));
    if file.is_some() || stands {
        return Ok(Came { facts, file });
    }
    Err(match served.ended {
        Err(_) if served.died => NoAnswer::Died,
        Err(why) => NoAnswer::Said(why),
        Ok(()) => NoAnswer::Said(served.said.lines.pop().unwrap_or_default()), // not a repair: nothing said is nothing shown.
    })
}
