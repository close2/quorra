//! Asks a document a question and prints the answer as JSON.
//!
//! ```sh
//! pdf-retrieve document doc/ISO_32000-2_sponsored_EC3.pdf
//! pdf-retrieve outline  doc/ISO_32000-2_sponsored_EC3.pdf
//! pdf-retrieve sections doc/ISO_32000-2_sponsored_EC3.pdf
//! pdf-retrieve structure doc/ISO_32000-2_sponsored_EC3.pdf
//! pdf-retrieve archive-check somefile.pdf 4
//! pdf-retrieve page     doc/ISO_32000-2_sponsored_EC3.pdf 339 --annotations
//! pdf-retrieve text     doc/ISO_32000-2_sponsored_EC3.pdf --logical
//! pdf-retrieve section  doc/ISO_32000-2_sponsored_EC3.pdf 9.6.5.4 --annotations --no-artifacts
//! ```
//!
//! **Every question is answered in a confined worker**, `quorra-retrieve-worker`, and this process
//! only reads the words and opens the file: the document is untrusted bytes whatever the question,
//! so its parse is under seccomp-BPF and Landlock with no filesystem and no network (ADRs 7597,
//! 7629). `--in-process` answers here instead, unconfined, and says so on stderr; where the worker
//! is missing, the program says that and answers nothing.
//!
//! **A password** a document needs comes from a file (`--password-file`), from an open descriptor
//! (`--password-fd`), or from a person at a terminal, who is asked without what they type being shown.
//! It is never one of the words of the command. A script is not asked: the exit status is 8 (ADR
//! 11374).
//!
//! **The answer is JSON on stdout and nothing else**, so a caller may pipe it; a diagnostic goes
//! to stderr as an object of its own and the exit status is non-zero. That is the shape
//! `tools/conformance` and `tools/spec-errata` already have, and it is what `doc/todo/36`
//! chose over a network service: no listener, no socket, nothing added to the surface principle
//! 3 defends.
//!
//! **Its output is derived from whatever document it is pointed at.** Run against the
//! specifications under `doc/`, that output is the standard's text and ADR 0187's licence
//! discipline applies to it exactly as it does to `doc/md/` — it may be read, and it may not be
//! committed.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool whose entire output is a report"
)]

use std::path::PathBuf;

use pdf_retrieve::answer::{Question, Unasked};
use pdf_retrieve::json::Value;

/// What went wrong, which is either the document's fault or the caller's.
#[derive(Debug, thiserror::Error)]
enum Refused {
    /// The retrieval itself could not be done.
    #[error("{0}")]
    Retrieval(#[from] pdf_retrieve::Error),
    /// The words name no question.
    #[error("{0}")]
    Unasked(#[from] Unasked),
    /// The words that hand over a password do not.
    #[error("{0}")]
    Password(String),
    /// The confined route gave no answer.
    #[error("{0}")]
    Confined(#[from] pdf_retrieve::confined::Unanswered),
}

impl Refused {
    /// Whether the document opens only with a password that was not given.
    fn wants_a_password(&self) -> bool {
        matches!(
            self,
            Self::Retrieval(pdf_retrieve::Error::PasswordRequired(_))
                | Self::Confined(pdf_retrieve::confined::Unanswered::PasswordRequired(_))
        )
    }
}

/// The exit status that says a password is needed, the same as `quorra-transform`'s (ADR 11065).
const PASSWORD_NEEDED: u8 = 8;

/// The flag that answers in this process, unconfined.
const IN_PROCESS: &str = "--in-process";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(answer) => {
            print!("{answer}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprint!(
                "{}",
                Value::Object(vec![("error".to_owned(), Value::text(error.to_string()))]).render()
            );
            if error.wants_a_password() {
                std::process::ExitCode::from(PASSWORD_NEEDED)
            } else {
                std::process::ExitCode::FAILURE
            }
        }
    }
}

/// Reads the arguments and answers, as the JSON text printed.
///
/// The question is read here, before any worker starts, so that a word naming no question is said
/// at once; the same words then cross to the worker, which reads them the same way.
fn run() -> Result<String, Refused> {
    let mut written: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let given = terminal_password::taken_from(&mut written).map_err(Refused::Password)?;
    let mut arguments = written
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned());
    let command = arguments.next().unwrap_or_default();
    let path = PathBuf::from(arguments.next().unwrap_or_default());
    let rest: Vec<String> = arguments.collect();
    let question = Question::parse(&command, &rest).inspect_err(|unasked| {
        if matches!(unasked, Unasked::Question(_)) {
            usage();
        }
    })?;
    let to_open = format!("Password for {}: ", path.display());
    if rest.iter().any(|argument| argument == IN_PROCESS) {
        note(
            "--in-process: this run parses the document in this process, unconfined, with this \
             process's filesystem and network (ADR 7597)",
        );
        let (document, _password) = terminal_password::that_opens(
            given,
            &to_open,
            Refused::wants_a_password,
            |password| Ok(pdf_retrieve::read(&path, password)?),
        )?;
        return Ok(pdf_retrieve::answer::answer(document, &question)?);
    }
    let (answered, _password) =
        terminal_password::that_opens(given, &to_open, Refused::wants_a_password, |password| {
            Ok(pdf_retrieve::confined::ask(
                &path, &command, &rest, password,
            )?)
        })?;
    if !answered.confinement.is_enforced() {
        note(&format!(
            "the confined worker is not confined on this machine — {:?} — so the document was \
             parsed with this user's filesystem and network after all",
            answered.confinement
        ));
    }
    Ok(answered.answer)
}

/// What the tool takes, printed where a caller got it wrong.
fn usage() {
    eprintln!(
        "usage: quorra-retrieve <document|outline|sections|structure|archive-check|text|page|section> \
         <file.pdf> \
         [<n>|<address>|<target>] \
         [--annotations] [--subtype <Name,Name>] [--no-artifacts] [--logical] [--in-process] \
         [--password-file <file> | --password-fd <n>]"
    );
}

/// A sentence for the person running the program, on standard error as an object of its own, so
/// that standard output stays the answer alone.
fn note(sentence: &str) {
    eprintln!(
        "{}",
        Value::Object(vec![("note".to_owned(), Value::text(sentence.to_owned()))]).render()
    );
}
