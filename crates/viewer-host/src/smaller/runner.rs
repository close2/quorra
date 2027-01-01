//! One question to the worker about a document that is to be smaller: what takes its room, or a file
//! made one way, whole and in memory.
//!
//! The worker, its fences and what it is served from are the archive's ([`crate::archiving::runner`]).
//! What it answers are the facts of [`pdf_transform::smaller::facts`], which no window shows as they
//! are.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use confined_transport::Canceller;
use pdf_transform::confined::Fences;
use pdf_transform::smaller::facts::Fact;
use viewer_core::Secret;

use super::{Loss, Way};
use crate::archiving::Wake;
use crate::archiving::runner::{Serving, serve, worker};

/// The name the worker is given for the document.
const DOCUMENT: &str = "document.pdf";
/// The smaller file's name, held in memory on this side.
const OUTPUT: &str = "smaller.pdf";
/// The descriptor the worker is told the document's password is on.
const PASSWORD_DESCRIPTOR: u32 = 3;
/// The one of the password the smaller file is to have, which is the same.
const KEPT_DESCRIPTOR: u32 = 4;

/// The longest one answer may take. On a busy machine ISO 32000-2, a thousand pages and 19 MB, takes up to
/// 24 seconds for one, and a drawing of 1.7 million instructions is drawn as a picture in 51; what is not
/// there after this is given up, and said.
pub(super) const LONGEST: Duration = Duration::from_mins(5);

/// What the worker is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Asked {
    /// What takes the room.
    Shares,
    /// A file made this way.
    File(Way),
}

/// What it answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Answer {
    /// What it told.
    pub(super) facts: Vec<Fact>,
    /// The file, where one was made.
    pub(super) file: Option<Vec<u8>>,
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NoAnswer {
    /// It took longer than [`LONGEST`].
    TookTooLong,
    /// The worker ended before it answered: it has a bound on its memory, and a file that needs more ends
    /// it.
    Died,
    /// In its own words.
    Said(String),
}

/// A question on its way.
#[derive(Debug)]
pub(super) struct Running {
    pub(super) asked: Asked,
    canceller: Canceller,
    since: Instant,
    receiver: Receiver<Result<Answer, NoAnswer>>,
}

/// A window that puts the dialogue away wants no answer any more, and the worker is ended with the
/// question.
impl Drop for Running {
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}

impl Running {
    /// Asks. `wake` is called when the answer is there.
    ///
    /// # Errors
    ///
    /// The sentence that says why nothing is asked: the worker is not there, or no thread could be had.
    pub(super) fn begin(
        asked: Asked,
        bytes: pdf_syntax::FileBytes,
        password: Option<Secret>,
        wake: Wake,
    ) -> Result<Self, String> {
        let program = worker().map_err(|missing| {
            format!(
                "A part of this program is missing, so nothing can be made smaller. Installing it \
                 again helps (ADR 11586: {missing})"
            )
        })?;
        let canceller = Canceller::new();
        let (stop, question) = (canceller.clone(), asked.clone());
        let (sender, receiver) = channel();
        std::thread::Builder::new()
            .name("make-smaller".to_owned())
            .spawn(move || {
                // A window that has closed has no receiver, and nobody is owed the answer.
                let _ = sender.send(answered(program, &question, bytes, password, stop));
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|error| format!("This computer gave no room for it ({error})."))?;
        Ok(Self {
            asked,
            canceller,
            since: Instant::now(),
            receiver,
        })
    }

    /// The answer, where it is there or is not waited for any longer.
    pub(super) fn look(&self) -> Option<Result<Answer, NoAnswer>> {
        match self.receiver.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Disconnected) => Some(Err(NoAnswer::Died)),
            Err(TryRecvError::Empty) => {
                (self.since.elapsed() >= LONGEST).then_some(Err(NoAnswer::TookTooLong))
            }
        }
    }
}

/// The command line for `asked`, as `quorra-transform` reads it. No password is among its words.
pub(super) fn command_line(asked: &Asked, password: bool) -> Vec<String> {
    let mut words = vec!["optimize".to_owned(), "--report=facts".to_owned()];
    match asked {
        Asked::Shares => words.extend(["--what", "--shares-only"].map(str::to_owned)),
        Asked::File(way) => {
            words.extend(way.words());
            if password {
                words.extend(["--encrypt-user-fd".to_owned(), KEPT_DESCRIPTOR.to_string()]);
            }
            words.extend(["-o".to_owned(), OUTPUT.to_owned()]);
        }
    }
    if password {
        words.extend(["--password-fd".to_owned(), PASSWORD_DESCRIPTOR.to_string()]);
    }
    words.push(DOCUMENT.to_owned());
    words
}

impl Way {
    /// The flags that ask for it.
    fn words(self) -> Vec<String> {
        let mut words = Vec::new();
        if self.loss.shortens() {
            words.extend(["--paths".to_owned(), "shorten".to_owned()]);
        }
        if let Some((dots, above, quality)) = self.loss.pictures() {
            let grey = if self.grey { ",grey" } else { "" };
            words.push("--images".to_owned());
            words.push(format!(
                "downsample={dots},above={above},quality={quality}{grey}"
            ));
        }
        if let Loss::AtMost(bytes) = self.loss {
            words.extend(["--at-most".to_owned(), format!("{bytes}b")]);
        }
        words.extend(self.draw.map(|dots| format!("--draw-heavy={dots}")));
        words
    }
}

/// The question put to the worker and waited for on this thread.
fn answered(
    program: PathBuf,
    asked: &Asked,
    bytes: pdf_syntax::FileBytes,
    password: Option<Secret>,
    canceller: Canceller,
) -> Result<Answer, NoAnswer> {
    let makes_a_file = matches!(asked, Asked::File(_));
    let chosen: Vec<_> = password
        .iter()
        .filter(|_| makes_a_file)
        .map(|password| (KEPT_DESCRIPTOR, crate::password::copy(password)))
        .collect();
    let fences = Fences {
        password_list: None,
        chooses_a_password: false,
        named: vec![PathBuf::from(DOCUMENT)],
        descriptors: password
            .iter()
            .map(|_| PASSWORD_DESCRIPTOR)
            .chain(chosen.iter().map(|(descriptor, _)| *descriptor))
            .collect(),
        outputs: OUTPUT
            .parse()
            .into_iter()
            .filter(|_| makes_a_file)
            .collect(),
        to_stdout: false,
        beside: None,
        tools: Vec::new(),
        target: String::new(),
    };
    // What the worker says is read from its lines at the end, so nobody listens as they come.
    let (sender, _) = channel();
    let mut served = serve(Serving {
        arguments: command_line(asked, password.is_some()),
        bytes,
        password,
        chosen,
        files: Vec::new(),
        program,
        fences,
        canceller,
        lines: Vec::new(),
        sender,
        wake: None,
        // The facts are on its standard output, apart from what it says for a person.
        json: true,
        held: false,
    });
    let facts = served
        .printed()
        .lines()
        .filter_map(Fact::read)
        .collect::<Vec<_>>();
    let file = served.output(OUTPUT);
    let none_fits = facts.iter().any(|fact| matches!(fact, Fact::Nearest(_)));
    let is_an_answer = match asked {
        Asked::Shares => facts.iter().any(|fact| matches!(fact, Fact::Rest(_))),
        Asked::File(_) => file.is_some() || none_fits,
    };
    if is_an_answer {
        return Ok(Answer { facts, file });
    }
    Err(match served.ended {
        Err(_) if served.died => NoAnswer::Died,
        Err(why) => NoAnswer::Said(why),
        Ok(()) => NoAnswer::Said(served.said.lines.join("; ")),
    })
}
