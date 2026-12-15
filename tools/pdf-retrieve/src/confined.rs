//! `archive-check`'s process split: the document is parsed in a confined worker, and this
//! process only opens the file and hands it across (ADR 7597, `CLAUDE.md` principle 3).
//!
//! # Why a worker of its own
//!
//! `confined-transport` carries frames and knows nothing of what they mean, so each confined
//! program states its own small vocabulary over it, as `pdf-vfs-worker` and
//! `quorra-transform-worker` do. This one has a question and two answers: the question is the
//! target and the document, and the answer is the validator's report as `pdf-archive-report/1`
//! JSON (ADR 7565), or the sentence that says why there is none. Everything the confinement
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
pub const MAGIC: &[u8; 8] = b"QRETRV01";

/// This protocol as its greeting names it: [`MAGIC`], and the build stamp of the sources on both
/// ends, which refuses a worker built from another tree (ADR 4123).
pub const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(MAGIC, env!("CONFINED_BUILD"));

/// The frame kinds, which no other protocol's frames reach: each worker has a pipe of its own.
pub mod kind {
    /// Host to worker: the question — the target, the path's text and the document.
    pub const ASK: u8 = 1;
    /// Worker to host: the report, as `pdf-archive-report/1` JSON.
    pub const REPORT: u8 = 2;
    /// Worker to host: why there is no report, as a sentence.
    pub const REFUSED: u8 = 3;
}

/// How the document travels in an [`kind::ASK`] frame.
mod carried {
    /// Beside the header, as a descriptor; the payload ends with its length.
    pub(super) const DESCRIPTOR: u8 = 0;
    /// In the payload, after the path.
    pub(super) const BYTES: u8 = 1;
}

/// The PDF/A target a word names; no word is part 4 with no flavour, `archive-check`'s default.
///
/// # Errors
///
/// The word, where it names no target.
pub fn target(word: &str) -> Result<pdf_archive::Target, String> {
    if word.is_empty() {
        return Ok(pdf_archive::Target::Four(pdf_archive::Flavour::Plain));
    }
    pdf_archive::Target::parse(word).ok_or_else(|| word.to_owned())
}

/// The validator's report on `document` for `target`, as the program prints it.
#[must_use]
pub fn report(document: &pdf_syntax::Document, target: pdf_archive::Target) -> String {
    let mut answer = pdf_archive::check(document, target).to_json();
    // A line of its own, as every other answer is printed.
    answer.push('\n');
    answer
}

/// The report read in this process, unconfined: `--in-process`'s route, which reads the file as
/// the worker reads what it is handed, so that the two routes differ in the process alone.
///
/// # Errors
///
/// The file cannot be read, or does not open as a PDF.
pub fn here(path: &Path, target: pdf_archive::Target) -> Result<String, crate::Error> {
    let bytes = pdf_syntax::FileBytes::on_disk(path)
        .map_err(|error| crate::Error::Unreadable(path.to_owned(), error))?;
    let document = pdf_syntax::Document::open(bytes)
        .map_err(|error| crate::Error::Unopenable(path.to_owned(), error))?;
    Ok(report(&document, target))
}

/// Why the confined route gave no report.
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
    /// The worker read the question and gave no report: the document did not open.
    #[error("{0}")]
    Refused(String),
    /// The worker answered with a frame this protocol does not define.
    #[error(
        "the confined worker answered with a frame of kind {0}, which this protocol does not define"
    )]
    Unexpected(u8),
}

/// What the confined route answered, and whether the kernel held the worker.
#[derive(Debug)]
pub struct Answered {
    /// The report, as printed.
    pub report: String,
    /// What the worker's greeting said the kernel granted.
    pub confinement: pdf_sandbox::lockdown::Confinement,
}

/// Asks a confined worker for the report on the document at `path`, which this process opens and
/// does not parse.
///
/// # Errors
///
/// See [`Unanswered`]; a file this process cannot open is [`crate::Error::Unreadable`]'s
/// sentence, as the in-process route words it.
pub fn ask(path: &Path, target: &str) -> Result<Answered, Unanswered> {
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
    push_text(&mut payload, target);
    push_text(&mut payload, &path.display().to_string());
    if descriptor.is_some() {
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        payload.extend_from_slice(&length.to_le_bytes());
    } else {
        payload.extend_from_slice(&bytes.read(0..bytes.len()));
    }
    let (answered, answer) = host.exchange(kind::ASK, &payload, descriptor)?;
    drop(payload);
    let confinement = host.confinement();
    match answered {
        kind::REPORT => Ok(Answered {
            report: String::from_utf8_lossy(&answer).into_owned(),
            confinement,
        }),
        kind::REFUSED => Err(Unanswered::Refused(
            String::from_utf8_lossy(&answer).into_owned(),
        )),
        other => Err(Unanswered::Unexpected(other)),
    }
}

/// Appends a text as its length, four bytes little-endian, and its UTF-8.
fn push_text(payload: &mut Vec<u8>, text: &str) {
    let length = u32::try_from(text.len()).unwrap_or(u32::MAX);
    payload.extend_from_slice(&length.to_le_bytes());
    payload.extend_from_slice(text.as_bytes());
}

/// The question as the worker reads it.
#[derive(Debug)]
pub struct Question<'a> {
    /// The target's word, as the command line gave it.
    pub target: &'a str,
    /// The path's text, for sentences.
    pub path: &'a str,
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
    let (target, rest) = take_text(rest)?;
    let (path, rest) = take_text(rest)?;
    match how {
        carried::DESCRIPTOR => {
            let length: [u8; 8] = rest.try_into().ok()?;
            Some(Question {
                target,
                path,
                bytes: None,
                length: u64::from_le_bytes(length),
            })
        }
        carried::BYTES => Some(Question {
            target,
            path,
            bytes: Some(rest),
            length: u64::try_from(rest.len()).ok()?,
        }),
        _ => None,
    }
}

/// Splits a text written by [`push_text`] off the front of `bytes`.
fn take_text(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let (length, rest) = bytes.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let (text, rest) = rest.split_at_checked(length)?;
    Some((std::str::from_utf8(text).ok()?, rest))
}

#[cfg(test)]
mod tests {
    use super::{carried, decode, push_text};

    /// A question written as the host writes it reads back as the same question, in both of its
    /// carriages, and a truncated or unknown one reads as none.
    #[test]
    fn a_question_reads_back_as_it_was_written() {
        let mut bytes = vec![carried::BYTES];
        push_text(&mut bytes, "2b");
        push_text(&mut bytes, "a.pdf");
        bytes.extend_from_slice(b"%PDF-1.7");
        let question = decode(&bytes).expect("a question");
        assert_eq!(
            (
                question.target,
                question.path,
                question.bytes,
                question.length
            ),
            ("2b", "a.pdf", Some(&b"%PDF-1.7"[..]), 8)
        );

        let mut described = vec![carried::DESCRIPTOR];
        push_text(&mut described, "");
        push_text(&mut described, "b.pdf");
        described.extend_from_slice(&42_u64.to_le_bytes());
        let question = decode(&described).expect("a question");
        assert_eq!(
            (question.target, question.bytes, question.length),
            ("", None, 42)
        );

        assert!(
            decode(&described[..described.len() - 1]).is_none(),
            "truncated"
        );
        let mut unknown = described.clone();
        unknown[0] = 9;
        assert!(decode(&unknown).is_none(), "an unknown carriage");
    }
}
