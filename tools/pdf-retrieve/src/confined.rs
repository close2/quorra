//! The program's process split: every question is answered in a confined worker, and this process
//! only reads the words, opens the file and hands both across (ADRs 7597, 7629, `CLAUDE.md`
//! principle 3).
//!
//! # Why a worker of its own
//!
//! `confined-transport` carries frames and knows nothing of what they mean, so each confined
//! program states its own small vocabulary over it, as `pdf-vfs-worker` and
//! `quorra-transform-worker` do. This one has a question and two answers: the question is the
//! command's words and the document, and the answer is the JSON [`crate::answer::answer`] writes,
//! or the sentence that says why there is none. Everything the confinement
//! rests on is the tree's already: [`pdf_sandbox::lockdown::Profile::Interpreter`] unchanged,
//! the greeting that reports what the kernel granted, and `inherited-descriptors`' close.
//!
//! # What crosses
//!
//! **The document, as `pdf-vfs`'s does** (ADR 0812): on Unix the open file's descriptor rides
//! beside the frame's header and the worker reads the same open file; elsewhere no descriptor
//! crosses a pipe, so the bytes go in the frame (ADR 5389). The path crosses as text, for the
//! worker's sentences only: it names no file the worker could open.

use std::path::Path;

use pdf_syntax::Secret;

/// The name of the worker program, **without the platform's executable suffix**.
///
/// A separate executable rather than this one re-invoked with a flag, for the reason
/// `pdf_sandbox::WORKER_PROGRAM` gives: what it links is reachable only from a `main` whose first
/// statements give away the ability to do anything but read a document.
pub const WORKER_PROGRAM: &str = "quorra-retrieve-worker";

/// Environment variable naming the worker program explicitly, for a binary not installed beside
/// it.
pub const WORKER_PATH_VARIABLE: &str = "QUORRA_RETRIEVE_WORKER";

/// The greeting's eight bytes, which say the program on the other end is this one.
pub const MAGIC: &[u8; 8] = b"QRETRV02";

/// This protocol as its greeting names it: [`MAGIC`], and the build stamp of the sources on both
/// ends, which refuses a worker built from another tree (ADR 4123).
pub const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(MAGIC, env!("CONFINED_BUILD"));

/// The frame kinds, which no other protocol's frames reach: each worker has a pipe of its own.
pub mod kind {
    /// Host to worker: the question — the command, the path's text, the words after the path, and
    /// the document.
    pub const ASK: u8 = 1;
    /// Worker to host: the answer, as the program prints it.
    pub const ANSWER: u8 = 2;
    /// Worker to host: why there is no answer, as a sentence.
    pub const REFUSED: u8 = 3;
    /// Worker to host: the document opens only with a password this question did not bring, as a
    /// sentence.
    pub const LOCKED: u8 = 4;
}

/// How the document travels in an [`kind::ASK`] frame.
mod carried {
    /// Beside the header, as a descriptor; the payload ends with its length.
    pub(super) const DESCRIPTOR: u8 = 0;
    /// In the payload, after the path.
    pub(super) const BYTES: u8 = 1;
}

/// Why the confined route gave no answer.
#[derive(Debug, thiserror::Error)]
pub enum Unanswered {
    /// The worker program is not where it is looked for.
    #[error(
        "the confined worker `{WORKER_PROGRAM}` {0} — build it with `cargo build -p pdf-retrieve \
         --bins`, name it with ${WORKER_PATH_VARIABLE}, or run with --in-process, which parses the \
         document in this process, unconfined"
    )]
    Missing(confined_transport::ProgramMissing),
    /// The worker did not start, or the conversation with it failed.
    #[error("the confined worker failed: {0}")]
    Transport(#[from] confined_transport::TransportError),
    /// The worker read the question and gave no answer: the document did not open, or the
    /// question addressed what it does not hold. The sentence is the one `--in-process` says.
    #[error("{0}")]
    Refused(String),
    /// The document opens only with a password, and none was sent or the one sent does not open it.
    #[error("{0}")]
    PasswordRequired(String),
    /// The worker answered with a frame this protocol does not define.
    #[error(
        "the confined worker answered with a frame of kind {0}, which this protocol does not define"
    )]
    Unexpected(u8),
}

/// What the confined route answered, and whether the kernel held the worker.
#[derive(Debug)]
pub struct Answered {
    /// The answer, as printed.
    pub answer: String,
    /// What the worker's greeting said the kernel granted.
    pub confinement: pdf_sandbox::lockdown::Confinement,
}

/// Asks a confined worker the question `command` and `arguments` name, the words after the path,
/// of the document at `path`, which this process opens and does not parse. `password` opens it
/// where it needs one.
///
/// # Errors
///
/// See [`Unanswered`]; a file this process cannot open is [`crate::Error::Unreadable`]'s
/// sentence, as the in-process route words it.
pub fn ask(
    path: &Path,
    command: &str,
    arguments: &[String],
    password: Option<&Secret>,
) -> Result<Answered, Unanswered> {
    let bytes = pdf_syntax::FileBytes::on_disk(path).map_err(|error| {
        Unanswered::Refused(crate::Error::Unreadable(path.to_owned(), error).to_string())
    })?;
    let worker =
        confined_transport::program_beside_executable(WORKER_PROGRAM, WORKER_PATH_VARIABLE)
            .map_err(Unanswered::Missing)?;
    let mut host = confined_transport::Host::start_under(
        &worker,
        &IDENTITY,
        pdf_sandbox::lockdown::Profile::Interpreter,
        &confined_transport::Canceller::new(),
    )?;
    // The faces a document names and does not embed come from this machine through the
    // transport's port, as the other workers' do: the worker can name no path, and what it gains
    // is a descriptor this process opened for a description it sent (ADR 0880).
    host.offer(Box::new(|request| {
        pdf_font::provider::open_a_face(request)
            .map(|(identity, content)| confined_transport::Provided { identity, content })
    }));

    #[cfg(unix)]
    let descriptor = bytes.descriptor();
    #[cfg(not(unix))]
    let descriptor: Option<confined_transport::SentDescriptor<'_>> = None;
    let mut payload = Vec::new();
    payload.push(if descriptor.is_some() {
        carried::DESCRIPTOR
    } else {
        carried::BYTES
    });
    push_text(&mut payload, command);
    push_text(&mut payload, &path.display().to_string());
    push_count(&mut payload, arguments.len());
    for argument in arguments {
        push_text(&mut payload, argument);
    }
    push_text(&mut payload, password.map_or("", Secret::reveal));
    if descriptor.is_some() {
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        payload.extend_from_slice(&length.to_le_bytes());
    } else {
        payload.extend_from_slice(&bytes.read(0..bytes.len()));
    }
    let exchanged = host.exchange(kind::ASK, &payload, descriptor);
    // The frame held the password, so it is wiped as a `Secret` is.
    payload.fill(0);
    std::hint::black_box(&mut payload);
    drop(payload);
    let (answered, answer) = exchanged?;
    let confinement = host.confinement();
    match answered {
        kind::ANSWER => Ok(Answered {
            answer: String::from_utf8_lossy(&answer).into_owned(),
            confinement,
        }),
        kind::REFUSED => Err(Unanswered::Refused(
            String::from_utf8_lossy(&answer).into_owned(),
        )),
        kind::LOCKED => Err(Unanswered::PasswordRequired(
            String::from_utf8_lossy(&answer).into_owned(),
        )),
        other => Err(Unanswered::Unexpected(other)),
    }
}

/// Appends a count, four bytes little-endian.
fn push_count(payload: &mut Vec<u8>, count: usize) {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    payload.extend_from_slice(&count.to_le_bytes());
}

/// Appends a text as its length, as [`push_count`] writes it, and its UTF-8.
fn push_text(payload: &mut Vec<u8>, text: &str) {
    push_count(payload, text.len());
    payload.extend_from_slice(text.as_bytes());
}

/// The question as the worker reads it.
#[derive(Debug)]
pub struct Question<'a> {
    /// The command, the word before the path.
    pub command: &'a str,
    /// The path's text, for sentences.
    pub path: &'a str,
    /// The words after the path, as the command line gave them.
    pub arguments: Vec<String>,
    /// The password the document is to be opened with, empty where none was given.
    pub password: &'a str,
    /// The document's bytes, where they crossed in the frame; `None` where a descriptor came
    /// beside it, which is then `length` bytes long.
    pub bytes: Option<&'a [u8]>,
    /// The document's length, where a descriptor carries it.
    pub length: u64,
}

/// Reads an [`kind::ASK`] payload, or `None` where it is not one this build writes.
#[must_use]
pub fn decode(payload: &[u8]) -> Option<Question<'_>> {
    let (&how, rest) = payload.split_first()?;
    let (command, rest) = take_text(rest)?;
    let (path, mut rest) = take_text(rest)?;
    let (count, after) = take_count(rest)?;
    rest = after;
    // Each word costs at least its four-byte length, so a count past what the payload could hold
    // is refused before anything is reserved for it.
    let mut arguments = Vec::with_capacity(count.min(rest.len() / 4));
    for _ in 0..count {
        let (argument, after) = take_text(rest)?;
        arguments.push(argument.to_owned());
        rest = after;
    }
    let (password, rest) = take_text(rest)?;
    match how {
        carried::DESCRIPTOR => {
            let length: [u8; 8] = rest.try_into().ok()?;
            Some(Question {
                command,
                path,
                arguments,
                password,
                bytes: None,
                length: u64::from_le_bytes(length),
            })
        }
        carried::BYTES => Some(Question {
            command,
            path,
            arguments,
            password,
            bytes: Some(rest),
            length: u64::try_from(rest.len()).ok()?,
        }),
        _ => None,
    }
}

/// Splits a count written by [`push_count`] off the front of `bytes`.
fn take_count(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let (count, rest) = bytes.split_first_chunk::<4>()?;
    Some((usize::try_from(u32::from_le_bytes(*count)).ok()?, rest))
}

/// Splits a text written by [`push_text`] off the front of `bytes`.
fn take_text(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let (length, rest) = take_count(bytes)?;
    let (text, rest) = rest.split_at_checked(length)?;
    Some((std::str::from_utf8(text).ok()?, rest))
}

#[cfg(test)]
mod tests {
    use super::{carried, decode, push_count, push_text};

    /// A question written as the host writes it reads back as the same question, in both of its
    /// carriages, and a truncated or unknown one reads as none.
    #[test]
    fn a_question_reads_back_as_it_was_written() {
        let mut bytes = vec![carried::BYTES];
        push_text(&mut bytes, "archive-check");
        push_text(&mut bytes, "a.pdf");
        push_count(&mut bytes, 1);
        push_text(&mut bytes, "2b");
        push_text(&mut bytes, "a password");
        bytes.extend_from_slice(b"%PDF-1.7");
        let question = decode(&bytes).expect("a question");
        assert_eq!(
            (
                question.command,
                question.path,
                question.arguments.as_slice(),
                question.password,
                question.bytes,
                question.length
            ),
            (
                "archive-check",
                "a.pdf",
                &["2b".to_owned()][..],
                "a password",
                Some(&b"%PDF-1.7"[..]),
                8
            )
        );

        let mut described = vec![carried::DESCRIPTOR];
        push_text(&mut described, "section");
        push_text(&mut described, "b.pdf");
        push_count(&mut described, 2);
        push_text(&mut described, "9.6.5.4");
        push_text(&mut described, "--annotations");
        push_text(&mut described, "");
        described.extend_from_slice(&42_u64.to_le_bytes());
        let question = decode(&described).expect("a question");
        assert_eq!(
            (
                question.command,
                question.arguments.as_slice(),
                question.bytes,
                question.length
            ),
            (
                "section",
                &["9.6.5.4".to_owned(), "--annotations".to_owned()][..],
                None,
                42
            )
        );

        let (_, truncated) = described.split_last().expect("a payload");
        assert!(decode(truncated).is_none(), "truncated");
        let mut unknown = described.clone();
        if let Some(how) = unknown.first_mut() {
            *how = 9;
        }
        assert!(decode(&unknown).is_none(), "an unknown carriage");
        let mut overcounted = vec![carried::BYTES];
        push_text(&mut overcounted, "text");
        push_text(&mut overcounted, "c.pdf");
        push_count(&mut overcounted, usize::MAX);
        assert!(decode(&overcounted).is_none(), "more words than bytes");
    }
}
