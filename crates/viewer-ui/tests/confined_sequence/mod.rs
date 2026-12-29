//! What a confined host sends its worker for each thing a person does, shared by the gate that counts
//! it and by the program that times it.
//!
//! `tests/confined_path.rs` counts the frames, the bytes and the instructions of each gesture at
//! every merge; `examples/confined_against_in_process.rs` times the same document in both shapes on a
//! graphics device. Each includes this file by `#[path]`, so that what is counted is what is timed.

#![allow(
    dead_code,
    reason = "each including binary uses the part it needs, and a #[path] module is compiled per crate"
)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "an instrument that cannot set itself up must fail loudly rather than measure nothing; \
              `allow` rather than `expect` because the including programs' lint sets differ"
)]

use std::path::Path;
use std::time::{Duration, Instant};

use pdf_syntax::FileBytes;
use viewer_confined::{Ahead, Confined, ConfinedError, Framed, Reply};
use viewer_core::{
    Command, DocumentId, Event, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope,
};

/// The document every child opens.
pub(crate) const DOCUMENT: DocumentId = DocumentId(0);

/// The reader's policy, as `launch_sequence`'s open sets it.
pub(crate) fn restrict() -> Command {
    Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
        RestrictionLevel::On,
    )))
}

/// The window's size, at a scale of one.
pub(crate) fn resize((width, height): (u32, u32)) -> Command {
    Command::Resize {
        width,
        height,
        scale: 1.0,
    }
}

/// A viewport of nothing before the open, as `quorra-confined` sends it: the worker's own starting
/// size would have page one interpreted inside `Command::Open`, at a size nobody asked for, where
/// the in-process window's `Viewer::new(0, 0, 1.0)` interprets nothing until its first `Resize`.
pub(crate) fn no_viewport() -> Command {
    resize((0, 0))
}

/// The document at `path`, opened here and sent as its descriptor (ADR 0812).
pub(crate) fn open(path: &Path) -> Command {
    Command::Open {
        id: DOCUMENT,
        bytes: FileBytes::on_disk(path).expect("the document opens"),
        password: None,
        fragment: None,
    }
}

/// How many pages an open's events say the document has.
pub(crate) fn pages_of(events: &[Event]) -> usize {
    events
        .iter()
        .find_map(|event| match event {
            Event::Opened { pages, .. } => Some(*pages),
            _ => None,
        })
        .unwrap_or(0)
}

/// A `/proc/<pid>/status` field in kibibytes.
pub(crate) fn status_kib(pid: &str, key: &str) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()
}

/// Tells the worker the host rests, as `quorra-confined` does, until the read it started has been
/// taken in: [`Ahead::Nothing`] once the next page is read and kept, or there is none. `between` is
/// what the host does before it asks again.
pub(crate) fn rest_until_read(
    confined: &mut Confined,
    within: Duration,
    mut between: impl FnMut(&Confined),
) {
    let began = Instant::now();
    while began.elapsed() < within {
        match confined.read_ahead().expect("the read ahead crosses") {
            Ahead::Nothing => return,
            Ahead::Started | Ahead::Reading => between(confined),
        }
    }
    panic!("the worker's read ahead did not end in {within:?}");
}

/// What a window asks about beside the pages themselves.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Beside<'a> {
    /// Where the pointer is over the pages, or nowhere.
    pub(crate) pointer: Option<(f32, f32)>,
    /// What the find bar holds, which is empty while there is none.
    pub(crate) needle: &'a str,
    /// Whether the document holds an edit that is not saved.
    pub(crate) unsaved: bool,
}

/// What one exchange of the window's came to: what it caused, and the pages it left.
pub(crate) type Exchanged = (Vec<Event>, Vec<Framed>);

/// Sends `commands` and asks everything a window reads off the answer: the most complete confined
/// window's own list, question by question.
///
/// **Copied out of `viewer-gtk`'s `confined/courier.rs` and `confined/heard.rs`**, which a test
/// outside that crate cannot call. So a question added to that window alone is not counted here;
/// what is held is the boundary under the list, until one interface stands in every window and this
/// function is a call of it (`doc/questions/Q2871`, ADR 10428).
///
/// **The questions go down behind the commands**, in one wait ([`Confined::ask_behind`], ADR 11197).
pub(crate) fn exchange(
    confined: &mut Confined,
    commands: &[Command],
    beside: Beside<'_>,
) -> Result<Exchanged, ConfinedError> {
    let mut questions = vec![Query::Frame, Query::View, Query::Selection];
    if !beside.needle.is_empty() {
        questions.push(Query::Find(beside.needle));
    }
    questions.extend([Query::Highlight, Query::Focus]);
    if let Some(at) = beside.pointer {
        questions.extend([Query::LinkAt(at), Query::TextAt(at), Query::FieldAt(at)]);
    }
    questions.extend([Query::Fields, Query::Popups]);
    if beside.unsaved {
        questions.push(Query::SaveReadsTypingLanguage);
    }
    confined.ask_behind(&questions)?;
    let events = confined.handle_all(commands)?;
    let mut frames = Vec::new();
    for question in questions {
        if let Reply::Frame(pages) = confined.query(question)? {
            frames = pages;
        }
    }
    Ok((events, frames))
}
