//! One copy at a time, clean or with a password or without one, made in `quorra-transform-worker` on a thread of its own: started, looked
//! for on the window's timer, and stopped with a kill.
//!
//! The worker, its fences and what it is served from are the archive's ([`crate::archiving::runner`]).
//! A window whose worker is missing makes no clean copy and says so: this process parses the document
//! already, but to read a copy again and call it clean is the worker's, and one place says it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use confined_transport::Canceller;
use pdf_transform::clean::{FILES, LEFT, NOT_JOINED, Without};
use pdf_transform::confined::Fences;
use pdf_transform::protect::Withheld;
use pdf_transform::protect::people::Allowed;
use pdf_transform::redact::Account;
use viewer_core::{DocumentId, Secret};

use super::{CopyTo, Copying};
use crate::archiving::Wake;
use crate::archiving::runner::{Serving, serve, worker};
use crate::for_people::ForPeople;
use crate::locked::NewLock;

/// The name the worker is given for the document.
const DOCUMENT: &str = "document.pdf";
/// The copy's name, held in memory on this side.
const OUTPUT: &str = "copy.pdf";
/// The descriptor the worker is told the password is on.
const PASSWORD_DESCRIPTOR: u32 = 3;
/// The one of the password the copy is to have.
const FIRST_DESCRIPTOR: u32 = 4;
/// The one of its second password.
const SECOND_DESCRIPTOR: u32 = 5;

/// A finished copy, read again in the worker that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The whole file.
    pub bytes: Vec<u8>,
    /// How many bytes the document was, with what the person changed.
    pub before: usize,
    /// What was to go and is still there, in the worker's words; empty for a copy that is clean.
    pub left: Vec<String>,
    /// The notes and fields that were to become part of the page and did not, in the worker's words.
    pub stay: Vec<String>,
    /// How many files are inside it.
    pub files: usize,
    /// How many signatures went, each with its box on the page (ADR 11519).
    pub signatures: usize,
}

/// How a run ended.
#[derive(Debug)]
pub struct Finished {
    /// The document the copy is of, and where it goes.
    pub document: DocumentId,
    /// The place the person chose.
    pub place: PathBuf,
    /// What the copy is.
    pub copying: Copying,
    /// The copy, not written yet; `None` where the person stopped it; or why there is none.
    pub made: Result<Option<Made>, String>,
    /// What became of the marks, where they were to be carried out; empty for every other copy.
    pub account: Account,
}

/// A window's copies that a worker makes: at most one being made.
#[derive(Debug)]
pub struct Cleaner {
    sender: Sender<Finished>,
    receiver: Receiver<Finished>,
    running: Option<Canceller>,
    /// The last file written that a person goes on with, for each document there is one of: without what
    /// was marked, or without signatures.
    new_files: std::collections::HashMap<DocumentId, PathBuf>,
    /// The words of the command line that makes the last copy with or without a password again, for each
    /// document there is one of. No password is among them.
    commands: std::collections::HashMap<DocumentId, (Vec<String>, PathBuf)>,
}

impl Default for Cleaner {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            running: None,
            new_files: std::collections::HashMap::new(),
            commands: std::collections::HashMap::new(),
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
            return Err("A copy is being made already, so this one was not started.".to_owned());
        }
        let program = worker().map_err(|missing| {
            format!(
                "A part of this program is missing, so no copy was made. Installing it again \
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
                    copying,
                } = to;
                let copying = copying.unwrap_or_else(|| Copying::Clean(Without::default()));
                let (made, account) = made(program, &copying, bytes, password, canceller);
                // A window that has closed has no receiver, and nobody is owed its copy.
                let _ = sender.send(Finished {
                    document,
                    place,
                    copying,
                    made,
                    account,
                });
                if let Some(wake) = wake {
                    wake();
                }
            })
            .map_err(|error| {
                format!("No copy was made: this computer gave no room for it ({error}).")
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
        if matches!(finished.copying, Copying::BlackedOut | Copying::Unsigned)
            && matches!(finished.made, Ok(Some(_)))
        {
            self.new_files
                .insert(finished.document, finished.place.clone());
        }
        if let (Some(words), Ok(Some(_))) = (words_of(&finished.copying), &finished.made) {
            self.commands
                .insert(finished.document, (words, finished.place.clone()));
        }
        Some(finished)
    }

    /// The command line that makes the last copy of `document` with or without a password again from
    /// `source`, the file it was opened from (ADR 11522). It names no password: `quorra-transform` asks for
    /// each it needs where it is typed unseen.
    #[must_use]
    pub fn command_of(&self, document: DocumentId, source: &Path) -> Option<String> {
        let (words, place) = self.commands.get(&document)?;
        let mut line = vec!["quorra-transform".to_owned()];
        line.extend(words.iter().cloned());
        line.extend([in_quotes(source), "-o".to_owned(), in_quotes(place)]);
        Some(line.join(" "))
    }

    /// Where the file without what was marked in `document`, or without its signatures, was written: what
    /// *Open the New File* and *Open the Copy* open.
    #[must_use]
    pub fn new_file_of(&self, document: DocumentId) -> Option<PathBuf> {
        self.new_files.get(&document).cloned()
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

/// The verb and the flags a person gives for `copying`, or `None` for a copy that has no command of its
/// own to copy.
fn words_of(copying: &Copying) -> Option<Vec<String>> {
    match copying {
        Copying::Locked(lock) => {
            let mut words = vec!["protect".to_owned()];
            if lock.second().is_some() {
                words.push("--owner".to_owned());
            }
            words.extend(forbidding(lock.withheld()));
            Some(words)
        }
        Copying::Unlocked => Some(vec!["protect".to_owned(), "--none".to_owned()]),
        // The files their certificates came in are not known any more.
        Copying::For(_)
        | Copying::Clean(_)
        | Copying::Unsigned
        | Copying::BlackedOut
        | Copying::Smaller => None,
    }
}

/// `path` as one word of a command line. A name on Windows has no quotation mark in it; elsewhere it may,
/// and the word is ended, the mark given by itself, and the word begun again.
fn in_quotes(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        format!("\"{path}\"")
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

/// The flag that names what a copy does not allow.
fn forbidding(withheld: &[Withheld]) -> Vec<String> {
    if withheld.is_empty() {
        return Vec::new();
    }
    let words: Vec<_> = withheld.iter().map(|held| held.word()).collect();
    vec!["--forbid".to_owned(), words.join(",")]
}

/// The command line that asks for the copy, as `quorra-transform` reads it.
///
/// No password is among its words: each is on a descriptor the window answers itself.
fn command_line(copying: &Copying, password: bool) -> Vec<String> {
    let mut arguments = match copying {
        Copying::Clean(without) => cleaning(*without),
        Copying::Locked(lock) => locking(lock),
        Copying::For(people) => naming(people),
        Copying::Unsigned => cleaning(Without::default()),
        Copying::Unlocked => vec!["protect".to_owned(), "--none".to_owned()],
        Copying::BlackedOut => blacking_out(password),
        // Made in its own dialogue (`crate::smaller`); this is the way of it that loses nothing.
        Copying::Smaller => vec!["optimize".to_owned()],
    };
    if password {
        arguments.push("--password-fd".to_owned());
        arguments.push(PASSWORD_DESCRIPTOR.to_string());
    }
    arguments.extend([DOCUMENT.to_owned(), "-o".to_owned(), OUTPUT.to_owned()]);
    arguments
}

/// The verb and the flags of a copy with a password.
fn locking(lock: &NewLock) -> Vec<String> {
    let mut arguments = vec![
        "protect".to_owned(),
        "--encrypt-user-fd".to_owned(),
        FIRST_DESCRIPTOR.to_string(),
    ];
    if lock.second().is_some() {
        arguments.extend([
            "--owner".to_owned(),
            "--encrypt-owner-fd".to_owned(),
            SECOND_DESCRIPTOR.to_string(),
        ]);
    }
    arguments.extend(forbidding(lock.withheld()));
    arguments
}

/// The verb and the flags of a copy for certain people, whose certificates are in files the window serves
/// ([`certificates`]). What somebody is asked not to do stands after their own flag, and whoever makes the
/// copy is asked nothing.
fn naming(people: &ForPeople) -> Vec<String> {
    let mut arguments = vec!["protect".to_owned()];
    let mut me = people.people().mine;
    for ((file, _), Allowed { withheld, .. }) in certificates(people)
        .into_iter()
        .zip(&people.people().chosen)
    {
        let flag = if std::mem::take(&mut me) {
            "--for-me"
        } else {
            "--for"
        };
        arguments.extend([flag.to_owned(), file.to_string_lossy().into_owned()]);
        arguments.extend(forbidding(withheld));
    }
    arguments
}

/// The certificate of each of the people, under the name the worker asks for it by.
fn certificates(people: &ForPeople) -> Vec<(PathBuf, Vec<u8>)> {
    (1_usize..)
        .zip(&people.people().chosen)
        .map(|(number, one)| {
            let name = PathBuf::from(format!("person-{number}.cer"));
            (name, one.person.certificate().to_vec())
        })
        .collect()
}

/// The verb and the flags of a file without what is marked, which opens with the password the document
/// opened with, where there is one.
fn blacking_out(password: bool) -> Vec<String> {
    let mut arguments = vec!["redact".to_owned(), "--black-out".to_owned()];
    if password {
        arguments.extend(["--encrypt-user-fd".to_owned(), FIRST_DESCRIPTOR.to_string()]);
    }
    arguments
}

/// The verb and the flags of a clean copy.
fn cleaning(without: Without) -> Vec<String> {
    let mut arguments = vec!["clean".to_owned()];
    for (ticked, flag) in [
        (without.notes, "--without-notes"),
        (without.notes_and_fields, "--notes-into-pages"),
        (without.who_and_when, "--without-who-and-when"),
        (without.hidden_layers, "--without-hidden-layers"),
        (without.picture_dots, "--smaller-pictures"),
    ] {
        if ticked {
            arguments.push(flag.to_owned());
        }
    }
    arguments
}

/// The copy made in the worker, waited for on this thread.
fn made(
    program: PathBuf,
    copying: &Copying,
    bytes: pdf_syntax::FileBytes,
    password: Option<Secret>,
    canceller: Canceller,
) -> (Result<Option<Made>, String>, Account) {
    let before = bytes.len();
    let arguments = command_line(copying, password.is_some());
    let chosen = match copying {
        Copying::Locked(lock) => [
            Some((FIRST_DESCRIPTOR, lock.first())),
            lock.second().map(|second| (SECOND_DESCRIPTOR, second)),
        ]
        .into_iter()
        .flatten()
        .collect(),
        Copying::BlackedOut => password
            .as_ref()
            .map(|password| (FIRST_DESCRIPTOR, crate::password::copy(password)))
            .into_iter()
            .collect(),
        Copying::Clean(_)
        | Copying::For(_)
        | Copying::Unlocked
        | Copying::Unsigned
        | Copying::Smaller => Vec::new(),
    };
    let files = match copying {
        Copying::For(people) => certificates(people),
        _ => Vec::new(),
    };
    let fences = Fences {
        password_list: None,
        chooses_a_password: false,
        named: std::iter::once(PathBuf::from(DOCUMENT))
            .chain(files.iter().map(|(name, _)| name.clone()))
            .collect(),
        descriptors: password
            .is_some()
            .then_some(PASSWORD_DESCRIPTOR)
            .into_iter()
            .chain(chosen.iter().map(|(descriptor, _)| *descriptor))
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
        arguments,
        bytes,
        password,
        chosen,
        files,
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
        return (Ok(None), Account::default());
    }
    let copy = served.output(OUTPUT);
    let lines = &served.said.lines;
    let account = match copying {
        Copying::BlackedOut => Account::read(lines.iter().map(String::as_str)),
        Copying::Clean(_)
        | Copying::Locked(_)
        | Copying::For(_)
        | Copying::Unlocked
        | Copying::Unsigned
        | Copying::Smaller => Account::default(),
    };
    let Some(bytes) = copy else {
        let why = match &served.ended {
            Err(why) => why.clone(),
            Ok(()) => lines.join("; "),
        };
        return (Err(why), account);
    };
    let said = |word: &str| -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| line.trim_start().strip_prefix(word))
            .map(str::to_owned)
            .collect()
    };
    let made = Made {
        bytes,
        before,
        left: said(LEFT),
        stay: said(NOT_JOINED),
        files: said(FILES)
            .first()
            .and_then(|many| many.trim().parse().ok())
            .unwrap_or(0),
        signatures: pdf_transform::unsigned::left_out_in(lines.iter().map(String::as_str)),
    };
    (Ok(Some(made)), account)
}

#[cfg(test)]
mod tests;
