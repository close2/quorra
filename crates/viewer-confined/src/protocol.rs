//! The wire format between the host and the confined viewer.
//!
//! `viewer-core`'s vocabulary, made of bytes. Everything here is fixed-width, big-endian and
//! length-checked before anything is allocated from it, for the reason `pdf_sandbox::protocol`
//! gives: the confined side is the untrusted side of this boundary, so a length it states is a
//! claim rather than a fact.
//!
//! # Two properties this module exists to hold
//!
//! **Nothing is dropped in silence.** Every `match` over a `viewer_core` enum here names every
//! variant, so a message added to that crate fails to compile in this one rather than falling
//! into a catch-all arm — and every `let` over a `pdf-model` *struct* in [`panels`] names every
//! field, which is the same property for a type that has no arms. The two messages this transport
//! deliberately does not carry —
//! [`viewer_core::Command::RenderReady`] and [`viewer_core::Event::NeedsRender`] — are named as
//! [`Uncarried`], which is a refusal a caller can read, and they are not carried because the
//! confined process answers them *itself*: it holds the rasteriser, so the render round trip
//! never crosses the pipe. That is `doc/ui-boundary.md`'s "one boundary, not two".
//! [`viewer_core::Command::Archive`] crosses for the worker's policy to grant, and its grant
//! crosses back without the document's bytes: the conversion runs in `quorra-transform-worker`,
//! which the window starts over the file it holds, so neither side of this pipe converts (ADR
//! 4444).
//!
//! **A message that cannot be decoded is a refusal that says so.** [`ProtocolError`] names what
//! was truncated or unrecognised; nothing here defaults, clamps or guesses.
//!
//! # Where each concern lives
//!
//! This file holds the greeting, the frame kinds and what a sibling file reads; the codecs are
//! one module per concern (ADR 2256).
//!
//! | module | holds |
//! |---|---|
//! | `wire` | [`Writer`] and [`Reader`], the primitives every codec uses |
//! | `frame` | a frame header and the greeting |
//! | `error` | [`Uncarried`] and [`ProtocolError`] |
//! | `command`, `event`, `query`, `answer` | one message family each: discriminants, encode, decode |
//! | `view_fields`, `edit` | the fields a command shares |
//! | `marks`, `payload` | what a page crosses as, and the lists a host holds |
//! | `by_method` | whether an operation is allowed, and which pages have marks for removal |
//! | `steps` | what *Undo* and *Redo* would do |
//! | `measurement` | §12.9's measurement and a located point |
//! | `panels`, `display_list`, `windowed`, `script_dialogues`, `published_policy` | the larger payloads |
//! | `script_calls` | a call on the window's script runner, and its answer |

mod answer;
mod by_method;
pub(crate) mod changes;
mod command;
mod crosses;
pub(crate) mod display_list;
mod edit;
mod error;
mod event;
pub(crate) mod form_calls;
mod frame;
mod last_sent;
mod links;
mod marks;
mod measurement;
mod methods;
mod panels;
mod payload;
mod published_policy;
mod query;
mod readings;
pub(crate) mod script_calls;
mod script_dialogues;
mod signed;
mod steps;
#[cfg(test)]
mod tests;
mod view_fields;
pub(crate) mod windowed;
mod wire;

#[cfg(test)]
pub(crate) use answer::encode_answer;
pub(crate) use answer::{decode_answer, decode_answer_reusing, encode_answer_after};
pub(crate) use by_method::{
    decode_allowed, decode_allowed_of, decode_marked_pages, decode_marked_pages_of, encode_allowed,
    encode_allowed_of, encode_marked_pages, encode_marked_pages_of,
};
pub(crate) use command::{
    command_descriptor, decode_command, decode_command_holding, encode_command,
};
pub use error::{ProtocolError, Uncarried};
pub(crate) use event::{decode_events, encode_events};
pub(crate) use frame::{encode_handshake, header, parse_frame_header};
pub(crate) use marks::{Carries, Marks, decode_route, encode_route};
pub(crate) use methods::{
    body_of_answered, decode_answered, decode_method, encode_answered, encode_method, still_stands,
};
pub(crate) use payload::HeldLists;
pub(crate) use query::{OwnedQuery, decode_query, encode_frame_query, encode_query};
pub(crate) use steps::{decode_steps, decode_steps_of, encode_steps, encode_steps_of};
pub(crate) use wire::{Reader, Writer};

/// Greeting bytes, changed whenever this format changes incompatibly.
///
/// A host and a worker from different builds must not talk to each other, and the cheapest
/// place to find that out is the first thing either says.
///
/// It moves where something new genuinely crosses, and only there: a frame's payload discriminant
/// and the display list on one arm of it moved it, where the codec alone did not, because nothing
/// crossed in a frame then (ADR 0626). It also moves when a command, a question and an answer are
/// added even though each takes the *next* discriminant and nothing that crossed before changes
/// meaning, for a reason the bytes alone would not demand: an older worker cannot answer the new
/// question — and a host would discover that at the worst moment there is, in the middle of putting
/// a reader back after a death, as a refusal of something the reader never asked for. The greeting
/// is the cheap place to find it out instead.
pub(crate) const MAGIC: &[u8; 8] = b"PDFVCF56";

/// This protocol as its greeting names it: [`MAGIC`], and the build stamp of the sources on both
/// ends, which refuses a worker built from another tree (ADR 4123).
pub(crate) const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(MAGIC, env!("CONFINED_BUILD"));

/// Length of the worker's greeting: the magic, the build stamp, the Landlock level, the
/// address-space limit, and whether system calls are filtered — the same three facts of
/// confinement `pdf_sandbox`'s own worker reports, because they are the same
/// [`Confinement`](pdf_sandbox::lockdown::Confinement).
///
/// The bytes are `confined_transport`'s, because a greeting is transport rather than vocabulary:
/// `pdf-vfs`'s worker says the same three things under its own [`MAGIC`] (ADR 0846).
pub(crate) const HANDSHAKE_LEN: usize = confined_transport::greeting::LEN;

/// Length of a frame header: the kind and the payload length.
pub(crate) const FRAME_HEADER_LEN: usize = confined_transport::frame::HEADER_LEN;

/// How many elements a list reserves before it has read any of them.
///
/// A count on the wire is a claim, and the claim's *reservation* is a separate cost from the claim's
/// length. Two hundred and fifty-six is past every list a real
/// document produces here — a page's popups, a document's schema columns, an outline level — so
/// the growth path is the exceptional one and the reallocations it costs are nobody's hot loop.
const RESERVE: usize = 256;

/// The most memory the lists of one message take on the side that reads it, their elements counted
/// at their size here and not at their size on the wire.
///
/// A choice, and far past what an honest worker sends: a gibibyte holds the structure of a hundred
/// full pages, or some ten million of a document's fields' names.
const MOST_LISTED: usize = 1 << 30;

/// The most memory the marks of one message's display lists take on the side that reads them, counted
/// as [`MOST_LISTED`] counts.
///
/// **What an honest worker can have held**: it builds these same structures before it sends them, under
/// the interpreter's address space of four gibibytes, with the message and everything else of the page
/// beside them. `pdf_model` charges one page's list up to half of that
/// ([`pdf_model::MAX_LIST_BYTES`]); its charge leaves out glyph outlines, which are counted here.
const MOST_DRAWN: usize = pdf_model::MAX_LIST_BYTES.saturating_mul(2);

/// Frame kind: a command for the viewer, from the host.
pub(crate) const FRAME_COMMAND: u8 = 1;
/// Frame kind: a question for the viewer, from the host.
pub(crate) const FRAME_QUERY: u8 = 2;
/// Frame kind: everything a command caused, from the worker.
pub(crate) const FRAME_EVENTS: u8 = 3;
/// Frame kind: the answer to a question, from the worker.
pub(crate) const FRAME_ANSWER: u8 = 4;
/// Frame kind: the worker refused the message, and this says why.
///
/// A refusal is a *response*, not a transport failure: a host that asked for something this
/// transport does not carry gets a sentence back and keeps its worker, exactly as a malformed
/// image keeps `pdf-sandbox`'s.
pub(crate) const FRAME_REFUSAL: u8 = 5;
/// Frame kind: how a page past the bound whose marks cross is to cross from its next frame on,
/// from the host, which prices the two routes (ADR 2017, `doc/questions/A477`).
///
/// A frame of its own rather than a command, because it is not `viewer-core`'s vocabulary: the
/// viewer asks for a page and is answered `Listed` either way, and which of the two forms crosses
/// is a question between this process and its host alone.
pub(crate) const FRAME_ROUTE: u8 = 6;
/// Frame kind: the host's loop rests, so the worker may read the page after the screen's on a
/// thread of its own (`doc/questions/A1203`, ADR 4244); and the worker's answer, one byte of
/// [`ahead_state`]. The host's payload is the pages not to be read ahead, which are those that ended
/// a worker before this one ([`encode_not_ahead`], ADR 10406).
///
/// A frame of its own rather than a command for the reason [`FRAME_ROUTE`] is one: it is not
/// `viewer-core`'s vocabulary. The core hands a read ahead out by a method, because the thread
/// it runs on is a host's (rule 4), and in this pair of processes that host is the worker.
pub(crate) const FRAME_READ_AHEAD: u8 = 7;
/// Frame kind: stop the read ahead the worker has out without a command — a host about to hide
/// its window, or one that wants the processor back — answered by an events frame with nothing
/// in it (ADR 4244). Any command stops it as well. No payload.
pub(crate) const FRAME_CANCEL_READ_AHEAD: u8 = 8;
/// Frame kind: interpret the page the document just opened stands at, before the host has a
/// viewport — `viewer_core::Viewer::anticipate` across the boundary (ADRs 1539, 4271) — answered
/// by an events frame with what the interpretation said. No payload.
///
/// A frame of its own rather than a command for the reason [`FRAME_READ_AHEAD`] is one: the core
/// offers it as a method its host calls, and here that host is the worker. It is its own
/// exchange rather than the tail of the open's, so that the open is answered as soon as the
/// document is, and so that a face the page asks the host for is asked inside an exchange the
/// host is waiting on.
pub(crate) const FRAME_ANTICIPATE: u8 = 9;
/// Frame kind: a call on the window's script runner for one of the worker's documents, from the
/// worker, inside the exchange of the command whose trigger made it; the window answers it with
/// [`FRAME_SCRIPT_ANSWER`] and goes on reading for the command's own answer (ADRs 5382, 5397).
///
/// The worker can start no process, so the runner a reader's level makes is the window's, and the
/// worker's viewer holds one that asks it: `script_calls` has the calls and their answers.
pub(crate) const FRAME_SCRIPT: u8 = 10;
/// Frame kind: the window's answer to a [`FRAME_SCRIPT`], from the host.
pub(crate) const FRAME_SCRIPT_ANSWER: u8 = 11;
/// Frame kind: a question about the worker's form that a form's script asks while the window's
/// runner runs it, from the host, inside the exchange of a [`FRAME_SCRIPT`] that asked for the
/// run; the worker answers it from the form with [`FRAME_FORM_ANSWER`] and reads on for the run's
/// own answer (ADR 5501). `form_calls` has the questions and their answers.
pub(crate) const FRAME_FORM_QUESTION: u8 = 12;
/// Frame kind: the worker's form's answer to a [`FRAME_FORM_QUESTION`], from the worker.
pub(crate) const FRAME_FORM_ANSWER: u8 = 13;
/// Frame kind: a [`FRAME_COMMAND`] whose answer does not wait for a page it brings onto the screen
/// (ADR 10620). The payload is a [`FRAME_COMMAND`]'s; the answer is a [`FRAME_EVENTS`], or a
/// [`FRAME_EVENTS_READING`] where the page is still being read, or a [`FRAME_EVENTS_DRAWING`].
pub(crate) const FRAME_COMMAND_BESIDE: u8 = 14;
/// Frame kind: the host has nothing else to say, so the worker goes on with the page the view waits
/// for before it answers, for a short while or to its end ([`encode_read_on`], ADR 10620). Answered as a
/// [`FRAME_COMMAND_BESIDE`] is, and at once where nothing is being read.
pub(crate) const FRAME_READ_ON: u8 = 15;
/// Frame kind: a [`FRAME_EVENTS`] from a worker that is still reading a page the view waits for. Sent
/// only in answer to the two frames above.
pub(crate) const FRAME_EVENTS_READING: u8 = 16;
/// Frame kind: what an undo would take back in one document and a redo do again, from the host with the
/// document's number, and from the worker with the two (`steps`, ADR 11283).
///
/// A frame of its own rather than a question for the reason [`FRAME_READ_AHEAD`] is one:
/// `viewer-core` answers it by a method, and to its host.
pub(crate) const FRAME_STEPS: u8 = 17;
/// Frame kind: whether an operation is allowed on the document in front, from the host with the
/// operation, and from the worker with what is made of it (`by_method`, ADR 11597).
pub(crate) const FRAME_ALLOWED: u8 = 18;
/// Frame kind: which pages of one document have marks for removal on them, from the host with the
/// document's number, and from the worker with the pages (`by_method`, ADR 11597).
pub(crate) const FRAME_MARKED_PAGES: u8 = 19;
/// Frame kind: what else a window asks that `viewer-core` answers by a method, from the host with the
/// question, and from the worker with the answer (`methods`, ADR 11639).
pub(crate) const FRAME_METHOD: u8 = 20;
/// Frame kind: a [`FRAME_EVENTS`] from a worker that has read every page the view waits for and is still
/// drawing one, so that only its picture is to come (ADR 11716). Sent where [`FRAME_EVENTS_READING`] is.
pub(crate) const FRAME_EVENTS_DRAWING: u8 = 21;

/// Writes a [`FRAME_READ_ON`]'s payload: whether the answer waits for the page's end.
pub(crate) fn encode_read_on(to_its_end: bool) -> Vec<u8> {
    vec![u8::from(to_its_end)]
}

/// Reads a [`FRAME_READ_ON`]'s payload.
///
/// # Errors
///
/// [`ProtocolError`] where the byte is missing, is neither, or has bytes after it.
pub(crate) fn decode_read_on(bytes: &[u8]) -> Result<bool, ProtocolError> {
    let what = "how long to read a page on";
    let mut reader = Reader::new(bytes);
    let to_its_end = match reader.u8(what)? {
        0 => false,
        1 => true,
        other => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: other.into(),
            });
        }
    };
    reader.end(what)?;
    Ok(to_its_end)
}

/// ISO 19005's target as `--archive` names it: `2b`, `4f`. The word rather than a byte of its own,
/// so that the wire reads a target by the one grammar every face already reads (ADR 4444).
fn archiving_word(target: pdf_archive::Target) -> String {
    target
        .to_string()
        .to_ascii_lowercase()
        .replace("pdf/a-", "")
}

/// The target [`archiving_word`] wrote.
fn archiving_target(word: &str) -> Result<pdf_archive::Target, ProtocolError> {
    pdf_archive::Target::parse(word).ok_or(ProtocolError::Unbuildable {
        what: "an archive's target",
        why: "it is not one of the six archive forms this program converts to",
    })
}

/// A moment of the list of what was done, as [`command`] and [`event`] both write it.
fn moment(reader: &mut Reader<'_>) -> Result<viewer_core::Moment, ProtocolError> {
    Ok(viewer_core::Moment {
        edits: reader.u32("how many edits a moment stands after")?,
        acts: reader.u32("how many of the document's own acts since")?,
    })
}

/// Writes a [`FRAME_READ_AHEAD`]'s payload: the pages the worker is not to read ahead.
pub(crate) fn encode_not_ahead(pages: &[usize]) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.usize(pages.len());
    for page in pages {
        writer.usize(*page);
    }
    writer.finish()
}

/// Reads a [`FRAME_READ_AHEAD`]'s payload.
///
/// # Errors
///
/// [`ProtocolError`] where the list is cut short, claims more than it holds, or has bytes after it.
pub(crate) fn decode_not_ahead(bytes: &[u8]) -> Result<Vec<usize>, ProtocolError> {
    let what = "the pages not to be read ahead";
    let mut reader = Reader::new(bytes);
    let pages = reader.list(what, |reader| reader.usize(what))?;
    reader.end(what)?;
    Ok(pages)
}

/// Writes a [`FRAME_READ_AHEAD`]'s answer: one byte of [`ahead_state`].
pub(crate) fn encode_ahead_state(ahead: crate::Ahead) -> Vec<u8> {
    vec![match ahead {
        crate::Ahead::Nothing => ahead_state::NOTHING,
        crate::Ahead::Started => ahead_state::STARTED,
        crate::Ahead::Reading => ahead_state::READING,
    }]
}

/// Reads a [`FRAME_READ_AHEAD`]'s answer: its one byte of [`ahead_state`].
///
/// # Errors
///
/// [`ProtocolError`] where the byte is missing, is not one of the three, or has bytes after it.
pub(crate) fn decode_ahead_state(bytes: &[u8]) -> Result<crate::Ahead, ProtocolError> {
    let what = "a read ahead's state";
    let mut reader = Reader::new(bytes);
    let ahead = match reader.u8(what)? {
        ahead_state::NOTHING => crate::Ahead::Nothing,
        ahead_state::STARTED => crate::Ahead::Started,
        ahead_state::READING => crate::Ahead::Reading,
        other => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: other.into(),
            });
        }
    };
    reader.end(what)?;
    Ok(ahead)
}

/// The one byte a [`FRAME_READ_AHEAD`] is answered with: where the worker's read ahead stands.
pub(crate) mod ahead_state {
    /// Nothing to read: the pages on the screen are not all drawn, the next spread is already
    /// read and kept, or there is no next page.
    pub(crate) const NOTHING: u8 = 0;
    /// A read was started by this frame.
    pub(crate) const STARTED: u8 = 1;
    /// A read started earlier is still running.
    pub(crate) const READING: u8 = 2;
}

/// Frame payload: the pixels the confined process drew.
const PAYLOAD_RASTER: u8 = 0;
/// Frame payload: the marks, for a host that draws them itself (ADR 0607).
const PAYLOAD_LIST: u8 = 1;
/// Frame payload discriminant: a window of a page whose marks cannot cross, drawn here (ADRs 1986,
/// 2016).
const PAYLOAD_WINDOW: u8 = 2;
/// Frame payload: the pixels, whole or a window, that the last frame answer the host took carried of
/// this page. Nothing follows: the host holds them (ADR 10210).
const PAYLOAD_PIXELS_AGAIN: u8 = 3;
/// Frame payload: the marks the last frame answer the host took carried of this page, at the target
/// that follows, which a zoom changes and the marks do not (ADR 10210).
const PAYLOAD_LIST_AGAIN: u8 = 4;
/// Frame payload: the boxes in which the pixels, whole or a window, are others than the ones the last
/// frame answer the host took carried of this page (ADR 11199).
const PAYLOAD_PIXELS_CHANGED: u8 = 5;

/// A restriction level byte that is not a level: this document departs from the window in nothing
/// here.
///
/// The fifth value of a four-value field, and only under the document's scope. `None` is not a
/// level — it is the absence of one — so it is spelled as a value the level arms do not claim
/// rather than by leaving the byte out, which keeps a policy six bytes wide whichever scope sent
/// it (ADR 1145).
const NO_DEPARTURE: u8 = 4;
