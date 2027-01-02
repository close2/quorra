//! The viewer's document, interpretation and rasterisation in a confined process.
//!
//! `pdf-sandbox` confines three image decoders. This confines everything above them: the
//! document, the content interpreter and the rasteriser — which is where a PDF's bytes actually
//! go, and by far the larger attack surface. `CLAUDE.md` principle 3 asks for it, and
//! `doc/ui-boundary.md` says why it costs one protocol rather than two: the boundary is
//! `Command`/`Event`, and the confined process owns document, interpretation and rasterisation.
//!
//! **What a page crosses as is a measurement rather than a tier** (ADR 0607): [`Payload::Raster`]
//! where the pixels are smaller, [`Payload::List`] where the marks are — which is almost every
//! page, and which is what a host holding the graphics device needs, because a process holding one
//! cannot be confined at all. It is still one protocol: `Rendered::{Raster, Presented}` was already
//! a payload choice on this boundary, and this makes the choice a comparison of two byte counts.
//!
//! **And a page on the marks arm is not drawn here at all**, since ADR 0640: the worker answers
//! [`viewer_core::Rendered::Listed`], which says *the host took this request's own list* about
//! one page rather than about the viewer, so `viewer_core::MAX_PIXELS` goes on bounding every
//! raster this process draws and `Query::Frame` goes on answering for the pages that must still
//! cross as pixels. A page past the bound is asked for only where the host said it draws one from
//! its marks (`Command::Oversize`), and then it crosses as marks (ADR 1944) or, where its marks cannot,
//! as the window this process draws of it (ADR 1986). One consequence is worth stating rather than discovering: **the cancel is
//! about the work this process does**, so on the marks arm it covers the interpretation and there
//! is no rasterisation of ours for it to stop. Drawing the marks is the host's, as it always was
//! — the worker was drawing a second copy and throwing it away.
//!
//! # The shape of it
//!
//! ```text
//!   host                            pdf-view-worker (confined)
//!   ────                            ─────────────────────────
//!   Command  ──────────────────────▶ viewer_core::Viewer
//!                                     │  NeedsRender
//!                                     ▼
//!                                    render_cpu::CpuRasterizer
//!                                     │  RenderReady
//!   Event    ◀──────────────────────  ┘
//!   Query    ──────────────────────▶ Viewer::query
//!   Reply    ◀──────────────────────
//! ```
//!
//! **The confined process is a host of `viewer-core`, and this crate's caller is a host of
//! pixels.** That is the whole design, and it is why so little in `viewer-core` had to change:
//! rules 2, 3 and 4 already forbid it a filesystem, a clock and threads it was not handed, so a
//! process with none of those three is exactly the environment it was written for. **One
//! outcome** in all of it — [`viewer_core::Rendered::Listed`], ADR 0640 — and it was needed
//! because this host is the first that keeps *some* pages' marks and hands *others* back as
//! pixels, which nothing in that vocabulary could say.
//!
//! Two messages therefore never cross, and both because the confined side answers them itself:
//! [`viewer_core::Event::NeedsRender`] and [`viewer_core::Command::RenderReady`]. **Everything else
//! crosses**, including every question — the eleven a panel is made of (ADR 0223), `Offset` and
//! `FieldSelection` (ADR 0225), `Fields` (ADR 0235) and `FreeTextAt` (ADR 0238). What is left of
//! [`Uncarried`] is those two and three contents an *answer* can hold that this build cannot name;
//! each is refused **by name**, which is the difference between a boundary that is incomplete and
//! one that is quietly wrong.
//!
//! # What the host still owns
//!
//! Rule 2's division survives the process boundary unchanged, which is the second reason this
//! was cheap. A confined process has no filesystem *at all*, and it does not need one:
//!
//! - the document arrives in [`viewer_core::Command::Open`] — as bytes where the host holds
//!   it in memory, and **as the open file's descriptor where the host opened it on disk**
//!   (ADR 0812): the host sends the descriptor beside the frame with `SCM_RIGHTS`, and the
//!   worker holds the same open file and reads it where the document's offsets point, through
//!   the one system call the filter admits on it. A descriptor to one file is not a file
//!   system: the worker can still name no path, and a 6 GB document costs it its trailer,
//!   its table and page one rather than 6 GB down a pipe and twice that in its address space;
//! - a file the document asks for arrives in [`viewer_core::Command::Supply`], after
//!   [`viewer_core::Event::NeedsFile`] asked the host for it;
//! - a saved file and an extracted attachment leave as bytes, for the host to write.
//!
//! `Command::Save`'s own documentation predicted this before there was a confined process to
//! prove it: the host writes the bytes, "which is also what lets a confined process with none
//! still produce a saved file".
//!
//! # What bounds a hostile document
//!
//! Not a deadline, and not the confined process's cooperation. A page's cost is bounded by the
//! document *and* the magnification together, so any fixed number refuses work a viewer permits;
//! and a check the interpreter polls is a check a document decides when to reach. What is here
//! instead is [`Canceller`] — a handle another thread holds, whose `cancel` ends the worker with
//! a signal it cannot decline — beside the address-space ceiling the confinement already
//! installs. ADR 0241 argues both halves.
//!
//! # And what a host does once the worker is gone
//!
//! A worker dies for reasons the document chose — the ceiling refusing an allocation, the filter
//! firing — and until [`Resuming`] existed the only host on this boundary read every one of them
//! as the end of the document. **It is the end of one worker.** The confinement is what makes
//! another one cheap and safe: the process held nothing but the document's bytes, which are the
//! host's by rule 2, so a host starts a second worker, opens the file again, goes back to the page
//! the reader was on, and does not send the command that killed the first. `Resuming` owns the
//! part two confined hosts must not disagree about — which errors are worth another worker, and
//! how many in a row are enough — and nothing else, because the file and the window are a host's.
//!
//! # What this is not, yet
//!
//! It is not on the flagship's launch path: `quorra`, `quorra-gtk` and `quorra-qt` still hold their
//! viewer in process, so a transport cannot cost their first frame anything before the decision to
//! spend it has been argued. **What uses it is a window of its own** — `viewer-ui`'s
//! `quorra-confined`, deliberately the smallest complete host on this boundary (ADR 0713).
//! `doc/todo/34` holds what is left; ADR 0218 holds the argument.

#![forbid(unsafe_code)]
// Nothing here needs it. The confinement is `pdf-sandbox`'s, which reaches seccomp-BPF and
// Landlock through safe wrappers, and everything else in this crate is bytes and pipes.

mod answering;
mod asked;
mod by_method;
mod memory;
mod notice;
mod printing;
mod protocol;
mod relay;
mod resume;
mod saves_named;
mod script_level;
mod window_runners;
mod worker;

pub use by_method::{About, Answered, Method, Past, Standing, Under};
pub use memory::Memory;
pub use printing::{CrossedPage, PageLoss};
pub use protocol::display_list::{Crossing, RasterReason, Uncodable};
pub use protocol::{ProtocolError, Uncarried};
pub use resume::{RESTARTS, Reopen, Resume, Resuming};
pub use worker::{WorkerLimits, confine, serve, serve_unconfined};

/// What a host holds so that it can end a confined viewer from another thread.
///
/// `confined_transport`'s, because a cancel is a `SIGKILL` and a `SIGKILL` knows nothing about
/// what the process was doing (ADR 0846). Everything the type's own documentation says about why
/// a cancel is a kill rather than a message applies here unchanged.
pub use confined_transport::Canceller;

/// What has crossed between a host and its worker ([`Confined::traffic`]).
///
/// `confined_transport`'s, because it is counted where the wire is (ADR 10426).
pub use confined_transport::Traffic;

/// The decoders on their own, without the process that produced the bytes.
///
/// [`Confined`] spawns a worker and holds both ends of the pipe, which is what a host normally
/// wants. This is the *reading* half by itself, and it is public for one reason said twice:
///
/// - **The confined side is the untrusted side of this boundary.** A worker interprets hostile
///   documents by design, so what it writes back is untrusted input in exactly the sense a content
///   stream is — and this project's rule is that a parser is fuzzed. A fuzz target lives outside
///   this crate and cannot reach a private module, which is why [`answer`](wire::answer) and
///   [`events`](wire::events) are here: `fuzz/fuzz_targets/confined_wire.rs`.
/// - **`pdf-view-worker` is a program**, so its standard input is whatever was piped into it
///   rather than necessarily a host of this crate's making. [`command`](wire::command) and
///   [`query`](wire::query) are the decoders it runs on those bytes, and they are fuzzed for the
///   same reason.
///
/// A host that connects a worker over something other than a pipe reads its frames with the same
/// four functions.
pub mod wire {
    use pdf_render::DisplayList;
    use viewer_core::{Command, Event, Query};

    use crate::{Crossing, ProtocolError, Reply, Uncodable, protocol};

    /// Decodes how long a page is to be read on, which the worker reads from its host.
    ///
    /// # Errors
    ///
    /// [`ProtocolError`] where the bytes are not one of the two.
    pub fn read_on(bytes: &[u8]) -> Result<bool, ProtocolError> {
        protocol::decode_read_on(bytes)
    }

    /// A question that owns what it asks about: one read from the wire, or one a host keeps to ask
    /// again or on another thread ([`Self::of`]).
    ///
    /// [`Query::Find`] borrows the string a host already has, and there is no such string on the
    /// receiving side — it arrived in the message. So this owns it, and [`Self::as_query`] lends
    /// it back for as long as this value lives.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Question(protocol::OwnedQuery);

    impl Question {
        /// `query`, owned.
        #[must_use]
        pub fn of(query: Query<'_>) -> Self {
            Self(protocol::OwnedQuery::of(query))
        }

        /// The question, borrowed for as long as this value lives.
        #[must_use]
        pub fn as_query(&self) -> Query<'_> {
            self.0.as_query()
        }
    }

    /// Reads everything one command caused, as a worker writes it.
    ///
    /// # Errors
    ///
    /// [`ProtocolError`] where a field is truncated, a discriminant is not one this build defines,
    /// a length is larger than the message that states it, or bytes are left over.
    pub fn events(bytes: &[u8]) -> Result<Vec<Event>, ProtocolError> {
        protocol::decode_events(bytes)
    }

    /// Reads one answer, as a worker writes it.
    ///
    /// # Errors
    ///
    /// See [`events`].
    pub fn answer(bytes: &[u8]) -> Result<Reply, ProtocolError> {
        protocol::decode_answer(bytes)
    }

    /// Reads `bytes` as the answer a worker writes behind `first`: a frame answer names pages of the one
    /// before it and sends the pixels that are others, which is read against what `first` left here.
    ///
    /// # Errors
    ///
    /// See [`events`], for either answer.
    pub fn answer_behind(first: &[u8], bytes: &[u8]) -> Result<Reply, ProtocolError> {
        let mut held = protocol::HeldLists::default();
        protocol::decode_answer_reusing(first, &mut held)?;
        protocol::decode_answer_reusing(bytes, &mut held)
    }

    /// One command as the bytes a confined worker reads: what a list of unsaved changes is written
    /// in (ADR 11291). `None` for one that stays on this side.
    #[must_use]
    pub fn encode_command(command: &Command) -> Option<Vec<u8>> {
        protocol::encode_command(command).ok()
    }

    /// The command those bytes are; `None` where they are none.
    #[must_use]
    pub fn decode_command(bytes: &[u8]) -> Option<Command> {
        protocol::decode_command(bytes).ok()
    }

    /// Reads one command, as a confined worker reads it.
    ///
    /// # Errors
    ///
    /// See [`events`].
    pub fn command(bytes: &[u8]) -> Result<Command, ProtocolError> {
        protocol::decode_command(bytes)
    }

    /// Reads one question, as a confined worker reads it.
    ///
    /// # Errors
    ///
    /// See [`events`].
    pub fn query(bytes: &[u8]) -> Result<Question, ProtocolError> {
        protocol::decode_query(bytes).map(Question)
    }

    /// Reads a question [`viewer_core::Viewer`] answers by a method, as a confined worker reads it.
    ///
    /// # Errors
    ///
    /// See [`events`].
    pub fn method(bytes: &[u8]) -> Result<crate::Method, ProtocolError> {
        protocol::decode_method(bytes).map(|(method, _)| method)
    }

    /// Reads the answer to `method`, as a worker writes it; `None` where it says that the one before still
    /// stands.
    ///
    /// # Errors
    ///
    /// See [`events`].
    pub fn answered(
        method: &crate::Method,
        bytes: &[u8],
    ) -> Result<Option<crate::Answered>, ProtocolError> {
        protocol::decode_answered(method, bytes)
    }

    /// Reads one page's resolved marks, as a confined worker writes them (ADR 0607).
    ///
    /// **The fifth decoder, and the one whose input is a whole page of geometry.** It is public
    /// for this module's own reason — `fuzz/fuzz_targets/display_list.rs` cannot reach a private
    /// module — and it is the one a host runs on the payload a confined process chose to send as
    /// a list rather than as pixels.
    ///
    /// # Errors
    ///
    /// See [`events`], and [`ProtocolError::OutOfTable`] and [`ProtocolError::Unbuildable`],
    /// which are this decoder's own.
    pub fn display_list(bytes: &[u8]) -> Result<DisplayList, ProtocolError> {
        protocol::display_list::decode(bytes)
    }

    /// Writes one page's resolved marks down, as a confined worker does.
    ///
    /// # Errors
    ///
    /// [`Uncodable`] where the list holds one of the two deferred producers ADR 0607 leaves to
    /// the raster arm, or nests past what a backend composites. [`crossing`] is the caller that
    /// turns those into the payload choice.
    pub fn encode_display_list(list: &DisplayList) -> Result<Vec<u8>, Uncodable> {
        protocol::display_list::encode(list)
    }

    /// Which payload one page crosses as, given what its raster would cost (ADR 0607).
    #[must_use]
    pub fn crossing(list: &DisplayList, raster_bytes: u64) -> Crossing {
        protocol::display_list::crossing(list, raster_bytes)
    }
}

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use confined_transport::{Host, TransportError};
use pdf_render::DisplayList;
use pdf_sandbox::lockdown::Confinement;
use pdf_syntax::ObjectId;
use viewer_core::{Command, DocumentId, Event, PageGeometry, PagePixels, Query};

/// The name of the worker program, **without the platform's executable suffix**.
///
/// A separate executable rather than this one re-invoked with a flag, for the reason
/// [`pdf_sandbox::WORKER_PROGRAM`] gives: everything it links is reachable only from a `main`
/// whose first statement gives away the ability to do anything but interpret a page.
pub const WORKER_PROGRAM: &str = "pdf-view-worker";

/// Environment variable naming the worker program explicitly.
///
/// Set it when the executable is not installed alongside its worker and is not in a Cargo build
/// directory that `pdf_sandbox::beside::program` recognises.
pub const WORKER_PATH_VARIABLE: &str = "PDF_VIEW_WORKER";

/// The most bytes of questions sent behind a command ([`Confined::ask_behind`]): a dozen of a few bytes
/// each and what a find bar holds, and far below a socket's buffer, which has to take them while the
/// worker is at the command.
const MOST_BEHIND: usize = 16 * 1024;

/// Why a confined viewer could not do what was asked.
///
/// Every variant is a *refusal*, and none of them is a reason to carry on as though the work had
/// happened somewhere else: there is deliberately no path in this crate that interprets a
/// document in the calling process when the worker cannot be started, which is the same rule
/// `pdf-sandbox` states and for the same reason.
///
/// # Why this one *is* `#[non_exhaustive]`, beside a vocabulary where nothing is
///
/// `doc/ui-boundary.md` says of the messages this transport carries: *"Nothing is
/// `#[non_exhaustive]`, deliberately: it forces a catch-all arm on every host, and a catch-all arm
/// is where a message added later goes to be ignored in silence."* ADR 0734 recorded the tension
/// and left it; the line between the two is where a value comes from, and it is worth stating
/// rather than leaving as an inconsistency somebody trips over.
///
/// **That rule binds what crosses inside a message.** A [`viewer_core::Event`] is a *vocabulary*:
/// its population is this project's own, every member of it means something a host has to decide
/// about, and one added later that a host silently ignores is a feature that never reached a
/// person. So the enum stays closed, the host fails to compile, and somebody decides. The rule
/// reaches types this crate does not declare for the same reason — `pdf_render::RasterFormat`
/// crosses *inside* [`Reply::Frame`] and stopped being `#[non_exhaustive]` for it.
///
/// **This is not a vocabulary; it is a failure population, and it is the kernel's.** A seccomp
/// filter, a Landlock ruleset, a pipe and an address-space ceiling can fail in ways this crate
/// will learn about after a host has shipped, and a host recompiled by every one of them would be
/// paying for a fact about somebody's kernel. What a host must *decide* about a refusal is not
/// which one it is: it is whether another worker is worth starting, and that question has a closed
/// answer — [`Resume`], two arms, matched exhaustively, with [`Resuming::after`] holding the
/// wildcard-free match over every variant here **inside this crate**, where `#[non_exhaustive]`
/// does not apply. So the decision a host takes is protected by exactly the mechanism the rule
/// asks for, and the attribute costs nothing: a variant added here stops *this* crate's build
/// until somebody has said which of the two answers it is, and a host that only prints the
/// sentence goes on printing it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfinedError {
    /// The worker program could not be found.
    #[error(
        "a part of this program is missing, so nothing can be shown; installing it again helps \
         (ADR 0846: the confined viewer `{WORKER_PROGRAM}` was not found in the folder of {executable} — \
         build it with `cargo build -p viewer-confined --bins`, or name it with \
         ${WORKER_PATH_VARIABLE})"
    )]
    WorkerMissing {
        /// The path whose folder was searched.
        executable: PathBuf,
    },
    /// The worker program could not be started.
    #[error("starting the confined viewer failed: {0}")]
    Spawn(#[source] std::io::Error),
    /// The worker stopped before answering.
    #[error("the confined viewer stopped without answering ({detail})")]
    WorkerDied {
        /// How it stopped, as far as the host can tell.
        detail: String,
    },
    /// The pipe to or from the worker failed.
    #[error("the connection to the confined viewer failed: {0}")]
    Connection(#[source] std::io::Error),
    /// The worker sent something that is not a well-formed message.
    #[error("the confined viewer sent a malformed message: {0}")]
    Malformed(#[from] ProtocolError),
    /// The worker sent a frame this build does not define, or one too large to be honest.
    #[error("the confined viewer sent an unrecognised frame")]
    UnrecognisedFrame,
    /// The worker answered a question with the reply to another, and was ended for it.
    #[error(
        "the confined viewer answered a question that takes {takes} with an answer of kind \
         {answer:#04x}, and was ended"
    )]
    WrongAnswer {
        /// The reply the question takes.
        takes: &'static str,
        /// The kind byte of the answer it sent.
        answer: u8,
    },
    /// The message does not cross this boundary.
    #[error(transparent)]
    Uncarried(#[from] Uncarried),
    /// The worker refused the message, in its own words.
    ///
    /// What a host gets when it asks the *worker* for something the worker will not do — the
    /// mirror of [`Self::Uncarried`], which is the same refusal caught on this side before
    /// anything was sent.
    #[error("the confined viewer refused: {detail}")]
    Refused {
        /// The worker's own sentence.
        detail: String,
    },
    /// The worker sent a message this process could not find room for.
    ///
    /// **The mirror of the worker's own refusal, and it is here because the worker is the
    /// untrusted side of this boundary**: a length it states is a claim, and a host that believed
    /// a two-gibibyte claim would abort on the allocation instead of refusing it. The frame's
    /// bytes are read and thrown away, so the worker and its document survive the refusal —
    /// which is the same reason its side reads past a message it will not hold.
    #[error("the confined viewer sent {bytes} bytes and this process could not find room for them")]
    NoRoom {
        /// What the frame header claimed.
        bytes: usize,
    },
    /// A [`Canceller`] ended the worker, so this viewer has nothing left to ask.
    ///
    /// Distinct from [`Self::WorkerDied`] on purpose: a worker that died is a fault to report,
    /// and a worker the host itself ended is not. Once this is returned it is what every later
    /// call returns — the worker is gone, and with it the document, so there is nothing to
    /// resume. A host that wants to go on starts another one.
    #[error("the confined viewer was cancelled, and its worker ended with it")]
    Cancelled,
}

impl From<TransportError> for ConfinedError {
    /// The transport's failure population, in this crate's words.
    ///
    /// **Every variant the transport has today is named**, each with the refusal it is here, so
    /// ADR 0846's split between the shared wire and this crate's vocabulary is decided arm by
    /// arm rather than by default. The match still ends in a wildcard, and cannot do otherwise:
    /// `TransportError` is `#[non_exhaustive]` and declared in `confined-transport`, so a crate
    /// that matches it must answer the variants it cannot see. A variant added there therefore
    /// does not stop this build; it arrives as [`Self::WorkerDied`] with its own sentence, which
    /// [`Resuming::after`] — the match that *is* wildcard-free, over this crate's own enum —
    /// answers with a bounded number of restarts.
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Spawn(error) => Self::Spawn(error),
            TransportError::WorkerDied { detail } => Self::WorkerDied { detail },
            TransportError::Connection(error) => Self::Connection(error),
            TransportError::UnrecognisedFrame => Self::UnrecognisedFrame,
            TransportError::NoRoom { bytes } => Self::NoRoom { bytes },
            TransportError::Cancelled => Self::Cancelled,
            // A worker from other sources fails the start, and starting another from the same
            // place would fail it again, so it is a start that failed rather than a death that a
            // restart answers (ADR 4123).
            error @ TransportError::OtherBuild { .. } => {
                Self::Spawn(std::io::Error::other(error.to_string()))
            }
            // `TransportError` is `#[non_exhaustive]` for the reason this enum is: a kernel can
            // fail in ways this tree learns about after a host has shipped. A refusal nobody has
            // named yet is still a refusal, and it arrives with its own sentence.
            other => Self::WorkerDied {
                detail: other.to_string(),
            },
        }
    }
}

/// One page as it crossed the confinement, and where it belongs on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Framed {
    /// Which page this is of.
    pub page: usize,
    /// The pixels, or the marks that make them — see [`Payload`].
    pub payload: Payload,
    /// How many bytes of the frame the payload took: what crossed the pipe for this page, which a
    /// host that prices the crossing reads per byte (ADR 2017).
    pub bytes: usize,
    /// Whether the worker named the page as the one it last sent rather than sending it (ADR 10210):
    /// [`Self::payload`] is then the pixels or the marks this side already held, whole, and
    /// [`Self::bytes`] the few that named them.
    pub again: bool,
    /// Where the page's top-left corner sits in the viewport, in device pixels.
    ///
    /// The same number for either payload: it is where the *page* goes, and a host that
    /// rasterises a list for itself puts the result exactly where it would have put pixels.
    pub origin: (f32, f32),
    /// Whether a draw of this page in the confined process left marks to the library's converter
    /// (ADRs 2290, 2316): a page the worker drew as pixels, whole or as windows, whose decline
    /// the worker's viewer has said and which the host names in its title as it names a page it
    /// drew itself. Always `false` for a page that crossed as marks, which the host draws.
    pub declined: bool,
    /// Under which ink the worker's viewer had the page made ([`viewer_core::RenderRequest::ink`]), so that a
    /// host which keeps a picture of it knows when that is no longer the page's (ADR 11717). Another
    /// worker counts its own.
    pub ink: u64,
}

/// What one page crossed the confinement as (ADR 0607).
///
/// **Chosen per page, by size, in the confined process**, which is the whole of ADR 0607's
/// decision: a display list is scale-invariant and a raster is quadratic in the scale, so the
/// list is a small fraction of the pixels for almost every page — and larger for exactly one
/// population, a scan, whose decoded samples *are* its display list. Two of `doc/pdf.js`'s first
/// pages carry a producer this format defers ([`Uncodable`]) and cross as pixels for that reason
/// instead.
///
/// **Nothing is `#[non_exhaustive]`**, for `doc/ui-boundary.md`'s reason: a third payload should
/// fail to compile in every host rather than fall into a catch-all arm.
#[derive(Debug, Clone)]
pub enum Payload {
    /// The pixels, drawn in the confined process on the processor.
    ///
    /// Row-major RGBA, no padding. What every page crossed as before ADR 0607, and what a page
    /// still crosses as when its pixels are the smaller of the two.
    ///
    /// Shared, and **the identity holds across frames** as [`Self::List`]'s does: a page whose
    /// pixels are the ones last sent is named by the worker and not sent, and comes back as this
    /// same `Arc`, so a host that keeps what it made of the pixels makes nothing (ADR 10210).
    Raster(Arc<PagePixels>),
    /// The page's marks, for a host that holds the graphics device to draw for itself.
    ///
    /// **The device is the host's by necessity and not by preference**: a process holding one
    /// dies on its first `ioctl` under this confinement, measured over four orderings (ADR 0607),
    /// so the process that interprets a hostile document cannot be the process that draws it on a
    /// device. What crosses instead is what is left after the standard has been read.
    List {
        /// The marks, resolution-independent.
        ///
        /// Shared because a host keeps it: a zoom or a scroll is a new [`pdf_render::TargetSpec`]
        /// over the same list, which is the difference between re-rasterising and asking the
        /// confined process for another frame. **The identity holds across frames, not only
        /// inside one**: [`Confined`] hands back the same `Arc` while a page's encoded bytes are
        /// unchanged (ADR 0725) — for the whole of this crate's life before that, every
        /// [`Query::Frame`] decoded a fresh `Arc` and everything a host keyed by this identity
        /// missed on every scroll.
        list: Arc<DisplayList>,
        /// What the confined process would have drawn into, and the transform to it.
        ///
        /// Carried rather than rebuilt from the list's page size and a scale, because a target
        /// carries the y flip and any tile offset besides — and `doc/traps/the-interactive-loop.md`'s
        /// trap 12a is a doc comment that claimed the display list's space *was* the raster's.
        target: pdf_render::TargetSpec,
    },
    /// A window of a page whose marks cannot cross, drawn in the confined process: the part of
    /// `target` the viewport shows with a margin round it (ADRs 1986, 2016).
    ///
    /// The page that needs it is one the list format refuses ([`Uncodable`]) or one whose list is
    /// larger than its pixels, at a target past [`viewer_core::MAX_PIXELS`], no raster of which
    /// may be allocated, or under it where the toolkit windows would draw it as a window — its
    /// largest window leaving out an eighth of its commands or half its pixels (ADR 1994). **The
    /// worker states the window rather than the host asking for one**, so the
    /// host places what it is given at `corner` and needs no agreement with the worker about the
    /// margin; a scroll that leaves the window is drawn again in the command that scrolled.
    Window {
        /// The whole target the window is a part of, which places it on the page.
        target: pdf_render::TargetSpec,
        /// The window's first column and row in `target`'s pixels.
        corner: (u32, u32),
        /// The window's pixels, `raster.width` × `raster.height` of `target` from `corner`, shared as
        /// [`Self::Raster`]'s are.
        raster: Arc<PagePixels>,
    },
}

impl PartialEq for Payload {
    /// By what is drawn: two rasters with the same samples are one picture, whatever their serials.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Raster(one), Self::Raster(two)) => ***one == ***two,
            (
                Self::List { list, target },
                Self::List {
                    list: other,
                    target: at,
                },
            ) => list == other && target == at,
            (
                Self::Window {
                    target,
                    corner,
                    raster,
                },
                Self::Window {
                    target: at,
                    corner: from,
                    raster: other,
                },
            ) => target == at && corner == from && ***raster == ***other,
            _ => false,
        }
    }
}

/// How a page past [`viewer_core::MAX_PIXELS`] whose marks cross is to cross, which the host
/// chooses by price ([`Confined::route`], ADR 2017).
///
/// **The host chooses because the host waits.** A page past the bound whose marks cross is drawn
/// by the host's device from its marks, and every frame of it carries the marks across the pipe;
/// or it is drawn by the worker as the window shows it, and only the window's pixels cross. Which
/// is the quicker is the device's frame and the crossing against the processor's window, and the
/// host is where all three are measured (`doc/questions/A477`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The page's marks, which the host's device draws at the window's size (ADR 1944).
    Marks,
    /// The worker's window of it, drawn on its processor (ADR 1986).
    Window,
}

/// Where the worker's read ahead stands, as [`Confined::read_ahead`] answers it
/// (`doc/questions/A1203`, ADR 4244).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ahead {
    /// Nothing to read: the pages on the screen are not all drawn, the next spread is already
    /// read and kept, or there is no next page.
    Nothing,
    /// A read was started by this asking.
    Started,
    /// A read started earlier is still running.
    Reading,
}

/// One page's sentences about what it could not draw, as they crossed the confinement.
///
/// [`viewer_core::PageReports`] with the notes owned, for the reason [`Reply`] gives: there is no
/// viewer on this side of the pipe to borrow them from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    /// Which page these are about, zero-based.
    pub page: usize,
    /// What that page could not draw, already worded.
    pub notes: Vec<String>,
}

/// One page's counts of what could not be *read*, as they crossed the confinement.
///
/// [`viewer_core::PageReadback`], and a count rather than a report for the reason that type gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadShort {
    /// Which page these counts are about, zero-based.
    pub page: usize,
    /// What that page's text cost the reader.
    pub shortfall: pdf_model::content::Shortfall,
}

/// One page's text, as it crossed the confinement.
///
/// [`viewer_core::PageText`], owned: the worker's interpretation it borrowed from stays on the
/// far side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText {
    /// Which page this is the text of, zero-based.
    pub page: usize,
    /// Its characters, in the order the content stream showed them.
    pub text: String,
}

/// One page's §14.7 structure, as it crossed the confinement.
///
/// [`viewer_core::PageStructure`], with that type's rule about the indices: a node's parent and
/// its headers index **this page's** list and no other.
#[derive(Debug, Clone, PartialEq)]
pub struct Structured {
    /// Which page this tree is of, zero-based.
    pub page: usize,
    /// §14.7's structure for it, parent-first, in §14.8.2.5's logical order.
    pub nodes: Vec<viewer_core::AccessibilityNode>,
    /// The page's widget annotations no element reaches, as
    /// [`viewer_core::PageStructure::widgets`] states them (ADRs 1369, 1381).
    pub widgets: Vec<viewer_core::AccessibilityNode>,
    /// Which of four answers `nodes` is, as [`viewer_core::PageStructure::tagging`] states it
    /// (ADR 1393).
    pub tagging: viewer_core::Tagging,
    /// An untagged page's text in page content or article order, as
    /// [`viewer_core::PageStructure::drawn`] states it (ADRs 3993, 5214).
    pub drawn: Option<viewer_core::DrawnText>,
    /// Which bounds cut `nodes`, as [`viewer_core::PageStructure::cut`] states them (ADR 8974).
    pub cut: viewer_core::StructureCut,
}

/// What an undo would take back and a redo do again, each where there is something
/// ([`Confined::undo_and_redo`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    /// What an undo takes back.
    pub undo: Option<viewer_core::Step>,
    /// What a redo does again.
    pub redo: Option<viewer_core::Step>,
}

/// The answer to a [`Query`], owned.
///
/// [`viewer_core::Answer`] borrows the viewer's own state, and there is no viewer on this side of
/// the pipe — so what arrives is the same answer with its parts owned. **One variant per question
/// [`viewer_core::Query`] states**, the eleven a panel is made of among them, so a host on this
/// boundary has panels. ADR 0223.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Nothing to answer with: no document is focused, or the question named a page that is not
    /// showing.
    None,
    /// A count of pages.
    Count(usize),
    /// Where the reader is looking: the page, the magnification and the scroll.
    ///
    /// The one reply a host hands straight back, as [`viewer_core::Command::View`] — which is
    /// what puts a reader where they were after [`Resuming`] has started another worker. It
    /// carries [`viewer_core::Viewing`] itself rather than an owned copy of it, because unlike
    /// every borrowed answer beside it there is nothing here to own: three numbers and a mode.
    View(viewer_core::Viewing),
    /// Which page is showing.
    Page {
        /// Which document.
        document: DocumentId,
        /// The zero-based index.
        index: usize,
        /// §12.4.2's label, where the document states one.
        label: Option<String>,
        /// How many pages there are.
        of: usize,
    },
    /// Where the page sits and how large it is drawn.
    Geometry(PageGeometry),
    /// §12.4.2's label for the page asked about.
    Label(String),
    /// Whether a link is under the point asked about.
    Link(bool),
    /// Whether a glyph of the page's text is under the point asked about (ADR 2856).
    OverText(bool),
    /// What is selected, and the shapes covering it in device pixels.
    Selected {
        /// The selected text, as the page reads back.
        text: String,
        /// One quadrilateral per run of a line.
        quads: Vec<[f32; 8]>,
    },
    /// What the field at a point is called, and what it says now.
    Field {
        /// §12.7.4.2's fully qualified name, read from the wire's links (ADR 4933).
        qualified: pdf_model::view::QualifiedName,
        /// Table 226's `/TU`, where the field states one.
        alternative: Option<String>,
        /// The value as §12.7.4.3 would lay it out, or `None` where it is not text.
        ///
        /// Carries Table 231 bit 14's `obscured` beside the characters, because
        /// [`viewer_core::Answer::Field`] does and a reply that dropped it would be a host on
        /// this side of the pipe learning less than a host on the other (ADR 0247).
        value: Option<pdf_model::view::ShownValue>,
    },
    /// Where the caret is, in device pixels of the viewport.
    Caret {
        /// The end on the descent side of the baseline.
        from: (f32, f32),
        /// The end on the ascent side.
        to: (f32, f32),
    },
    /// How far into a field's value a point is, in bytes — the caret's inverse.
    Offset(usize),
    /// The shapes covering a range of a field's value, one per line it touches.
    FieldSelection(Vec<[f32; 8]>),
    /// §12.5.6.6's annotation at a point, and Table 166's `/Contents` as it now stands.
    FreeText {
        /// The object, which [`viewer_core::Edit::SetFreeText`] names it by.
        annotation: ObjectId,
        /// What it says.
        text: String,
        /// The colour of its letters.
        ink: [f32; 3],
    },
    /// Where a string occurs, one entry per occurrence.
    Found(Vec<Vec<[f32; 8]>>),
    /// Annex O's highlighted rectangles on the page being shown.
    Highlighted(Vec<[f32; 8]>),
    /// Whether anything has been edited.
    Dirty(bool),
    /// [`viewer_core::Answer::SaveReadsTypingLanguage`]: whether a save would read the typing
    /// language (ADR 5125).
    SaveReadsTypingLanguage(bool),
    /// [`viewer_core::Answer::HiddenAnnotations`] (ADR 11802).
    HiddenAnnotations(Vec<(ObjectId, bool)>),
    /// [`viewer_core::Answer::TimerDue`]'s milliseconds, or `None` where no timer is held.
    TimerDue(Option<u32>),
    /// The quadrilateral of the screen annotation a clip plays in (ADR 3538).
    Screen([f32; 8]),
    /// The annotation a person takes hold of, and its rectangle in device pixels.
    Annotation {
        /// The object, which [`viewer_core::Edit::Delete`], [`viewer_core::Edit::Move`] and
        /// [`viewer_core::Edit::Resize`] name it by.
        annotation: ObjectId,
        /// Its `/Rect` as shown, in device pixels of the viewport.
        quad: [f32; 8],
    },
    /// The focused annotation and the quadrilateral covering it.
    Focus {
        /// The annotation itself.
        object: ObjectId,
        /// Its `/Rect` on the screen.
        quad: [f32; 8],
    },
    /// §14.8.2.5's logical content order for the selection.
    LogicalSelection(String),
    /// **The page**, interpreted behind the seccomp filter — one entry per page on the screen.
    ///
    /// The payload the whole boundary exists for. What each entry carries is [`Payload`]'s
    /// subject and is chosen per page by size: the pixels the confined process drew, or the marks
    /// for a host to draw itself. A *list* of entries since Table 29's `/PageLayout` was obeyed,
    /// because `OneColumn` puts several pages in one window.
    Frame(Vec<Framed>),
    /// What the pages on the screen could not draw, one entry per page.
    ///
    /// A list, for the reason [`Reply::Frame`] is one: a column shows several pages and a status
    /// bar carrying the current page's sentences for four of them would be silent about three.
    Reports(Vec<Reported>),
    /// What the pages on the screen could not be read as: the per-code counts, never a report.
    ///
    /// See [`viewer_core::Query::Readback`] for why counting is the answer here and reporting is
    /// not.
    Readback(Vec<ReadShort>),
    /// §9.10.1's text of the pages on the screen, one entry per page. See
    /// [`viewer_core::Query::Text`].
    Text(Vec<PageText>),
    /// The trusted lists the focused document's bound signature policies reference, by location.
    /// See [`viewer_core::Query::TrustedListReferences`].
    TrustedListReferences(Vec<String>),
    /// The focused document's signatures, one sentence each. See
    /// [`viewer_core::Query::Signatures`].
    Signatures(Vec<String>),
    /// The certificates whose status is wanted and where each names it. See
    /// [`viewer_core::Query::RevocationLocations`].
    RevocationLocations(Vec<pdf_signature::revocation::wanted::Wanted>),
    /// §12.3.3's outline, whole.
    Outline(pdf_model::outline::Outline),
    /// §8.11.4.3's layers, in `/Order`.
    Layers(Vec<viewer_core::Layer>),
    /// §7.11.4's embedded files, listed.
    ///
    /// [`Attachment`] rather than [`pdf_model::attachment::Attachment`], and the difference is the
    /// stream: see that type.
    Attachments(Vec<Attachment>),
    /// §14.13.2's associated files outside the document, each a name and a relationship.
    ///
    /// [`pdf_model::attachment::ExternalAssociatedFile`] itself, because it has no stream to leave
    /// behind: the form it is for has none.
    ExternalFiles(Vec<pdf_model::attachment::ExternalAssociatedFile>),
    /// §12.3.5's portable collection, read, and the document it opens on.
    ///
    /// Boxed because it is Table 153, Table 155's columns, Table 156's sort, Table 158's split,
    /// Table 159's folder tree and Table 160's navigator together, and an enumeration is as large
    /// as its largest variant — a `Reply::Count` would otherwise cost what a collection costs.
    Collection {
        /// Table 153, whole.
        collection: Box<pdf_model::collection::Collection>,
        /// §12.3.5.1's `/D`, resolved against the `/EmbeddedFiles` name tree the confined process
        /// holds and this one does not. See [`viewer_core::Answer::Collection`].
        initial: pdf_model::collection::Initial,
        /// Table 153's `/Sort` applied, for the same reason and across the same boundary: the
        /// `/EmbeddedFiles` keys in the order the collection states, or empty where it states
        /// no `/Sort`.
        order: Vec<String>,
    },
    /// §12.4.3's article threads, in the `/Threads` array's own order.
    Articles(Vec<pdf_model::article::Thread>),
    /// §12.3.4's thumbnail for the page asked about, decoded.
    Thumbnail(pdf_model::thumbnail::Thumbnail),
    /// §14.3.3's Table 349, and §14.3.2's metadata stream beside it.
    Properties {
        /// What the trailer's `/Info` says. Boxed for [`Self::Collection`]'s reason.
        information: Box<pdf_model::metadata::Information>,
        /// The catalog's `/Metadata`, read — `None` where the document names none, and
        /// `Some(Err(_))` where it names one this reader refused.
        metadata: Option<Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
    },
    /// Table 29's `/PageMode` and `/PageLayout`.
    Opening(pdf_model::viewer_preferences::Opening),
    /// §12.2's Table 147, whole. Boxed for [`Self::Collection`]'s reason.
    Preferences(Box<pdf_model::viewer_preferences::ViewerPreferences>),
    /// §12.5.6.14's open popup windows, in the `/Annots` array's order.
    Popups(Vec<viewer_core::PopupWindow>),
    /// §12.7's form fields with a widget on the page being shown, in `/Annots` order.
    ///
    /// The twelfth answer a host builds an interface out of, and the one that makes a *form*
    /// possible on this boundary: without it a confined host could place native controls over
    /// every other kind of chrome and would have had to take fields as pixels. ADR 0235.
    Fields(Vec<viewer_core::FormField>),
    /// §14.7's structure for the page being shown, in §14.8.2.5's logical order, parent-first.
    Accessibility(Vec<Structured>),
    /// One page of a print operation's extent in user space units, from the page dictionary —
    /// what [`viewer_core::Query::PrintSize`] answers, so that a sheet can be chosen by it before
    /// the page is drawn (ADR 2919).
    PrintSize(pdf_render::Size),
    /// One page of a print operation, interpreted for paper in the confined process.
    ///
    /// **The marks rather than the pixels, and that is the confinement's own arrangement read
    /// once more**: the process that interprets a hostile document is not the process that holds
    /// a device (see [`Payload::List`]), and it is not the process that holds a printer either.
    /// The worker interprets under §12.5.3's and §8.11.4.5's print reading and this side
    /// rasterises what came back and hands it to the print system.
    ///
    /// `target` is `None` where the confined process refused the resolution for this page, with
    /// the reason among the `reports` — see [`viewer_core::PrintPage`]. ADR 1180.
    PrintPage {
        /// Which page, zero-based.
        page: usize,
        /// Its marks, resolution-independent.
        list: Arc<DisplayList>,
        /// Which of `list`'s fills are glyphs, each holding the decoded list's own outline, so
        /// that a spool on this side writes text as glyph runs — see
        /// [`viewer_core::PrintPage::glyphs`] (ADR 4494).
        glyphs: Arc<[pdf_render::GlyphMark]>,
        /// Which of `list`'s images were decoded from a `DCTDecode` codestream, and that
        /// codestream — see [`viewer_core::PrintPage::images`].
        images: Arc<[pdf_render::ImageMark]>,
        /// The glyphs painted without a mark, by why — see
        /// [`viewer_core::PrintPage::unmarked_glyphs`].
        unmarked_glyphs: pdf_render::UnmarkedGlyphs,
        /// Which of `list`'s fills and strokes are an `ICCBased` colour, with its components and
        /// profile, each holding the decoded list's own path — see
        /// [`viewer_core::PrintPage::colours`] (ADR 4618).
        colours: Arc<[pdf_render::ColourMark]>,
        /// The `ICCBased` colours left in sRGB, by why — see
        /// [`viewer_core::PrintPage::colours_in_srgb`].
        colours_in_srgb: pdf_render::ColoursInSrgb,
        /// Which paths of `list` were filled or stroked with a tiling pattern, and what it
        /// expanded, each holding the decoded list's own outline and cell — see
        /// [`viewer_core::PrintPage::tiled_fills`] (ADRs 5031 and 5045).
        tiled_fills: Arc<[pdf_render::TiledFill]>,
        /// The raster to draw them onto at the job's resolution, where one could be made.
        target: Option<pdf_render::TargetSpec>,
        /// What could not be drawn on it, already worded.
        reports: Vec<String>,
        /// ADR 4340's first check, run where the page was interpreted: each field's verdict, so
        /// that the side holding the printer can refuse a job for a loss by its verdict rather
        /// than by reading the sentences in `reports` (ADR 4337 point 5).
        fields: Vec<pdf_model::printed::FieldOnPaper>,
        /// The annotations the page should print and did not draw, each with the page and the
        /// object, so that a silent job here refuses by their kind (ADR 4337 point 5) — see
        /// [`viewer_core::PrintPage::annotations_lost`].
        annotations_lost: Vec<String>,
        /// The press the page converts into on the press's route, its profile parsed on this
        /// side from the bytes that crossed — see [`viewer_core::PrintPage::press`] (ADR 9054).
        ///
        /// Boxed because a press is two `Arc`s and two strings, which would make every reply
        /// this worker sends that much larger.
        press: Option<Box<CrossedPress>>,
    },
    /// §12.9's measurement of a traced path, formatted as the document states.
    ///
    /// Carried as `pdf_model::measurement::Traced` itself rather than as an owned copy of it,
    /// for [`Self::View`]'s reason: the answer is already owned — strings §12.9.2's algorithm
    /// produced, and what §12.10 states about a geospatial viewport beside them (ADR 1191).
    ///
    /// Boxed because seven optional strings and §12.10's reading are four times the next largest
    /// variant, and every reply this worker sends would otherwise be that size.
    Measured {
        /// What Table 267's arrays make of the path.
        traced: Box<pdf_model::measurement::Traced>,
        /// §12.10's position of the path's last point, where its viewport is geospatial
        /// (ADR 1593).
        located: Option<viewer_core::Located>,
    },
}

/// A print page's press as it crossed ([`Reply::PrintPage`]'s `press`): the output intent's
/// `/DestOutputProfile`, parsed on this side from the bytes the worker sent, and the strings a
/// person recognises it by.
///
/// A type of its own so that a reply compares: two presses are one press where their profile
/// bytes and their names are, since the parsed profile is a function of the bytes.
#[derive(Debug, Clone)]
pub struct CrossedPress(pub pdf_model::output_intent::PrintPress);

impl PartialEq for CrossedPress {
    fn eq(&self, other: &Self) -> bool {
        self.0.bytes == other.0.bytes && self.0.intent == other.0.intent
    }
}

/// One of §7.11.4's embedded files, as a panel lists them.
///
/// [`pdf_model::attachment::Attachment`] without its stream, and **the absence is in the type
/// rather than in a comment**. A panel showing five attachments shows five names, five
/// descriptions and five sizes; making it also pull five payloads across the pipe would be paying
/// a document's whole weight to draw a list. The bytes have their own channel and always did —
/// [`viewer_core::Command::Extract`] names one file and [`viewer_core::Event::Extracted`] brings
/// it back — and it is the channel a host uses when a person clicks *save*.
///
/// Everything else Table 43, Table 44 and Table 45 state crosses, field for field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The name the `/EmbeddedFiles` tree filed it under, or the file specification's own name.
    pub name: String,
    /// Table 43's `/UF`, or `/F` where the file states no Unicode form.
    pub file_name: Option<String>,
    /// Table 43's `/Desc`.
    pub description: Option<String>,
    /// Table 44's `/Subtype`: the embedded file's MIME media type, as the file spells it.
    pub media_type: Option<String>,
    /// Table 45's `/Size`, which is the document's claim rather than a measurement.
    pub size: Option<i64>,
    /// Table 45's `/CreationDate`, as the §7.9.4 date string the file wrote.
    pub created: Option<String>,
    /// Table 45's `/ModDate`, likewise.
    pub modified: Option<String>,
    /// Table 45's `/CheckSum`, carried rather than checked — checking means inflating the stream,
    /// and the stream is on the other side of this boundary.
    pub checksum: Option<Vec<u8>>,
    /// Table 43's `/AFRelationship`, §14.13's own subject.
    pub relationship: pdf_model::attachment::Relationship,
    /// Table 155's `CompressedSize`, measured by the worker from the stream that stays behind
    /// ([`pdf_model::attachment::compressed_size`]): the one fact about the stream a collection's
    /// column shows, and a number rather than the bytes (ADR 5301).
    pub compressed_size: i64,
}

impl Attachment {
    /// Whether the bytes [`viewer_core::Event::Extracted`] brought back are the ones Table 45's
    /// `/CheckSum` describes.
    ///
    /// The half of §7.11.4.1 this boundary would otherwise have taken away. `pdf-model` answers
    /// it on an attachment that has its stream; a host on this boundary has the checksum in one
    /// message and the payload in another, and asking would have meant reimplementing the clause
    /// or not asking. [`pdf_model::attachment::checksum_matches`] is the one implementation.
    ///
    /// `None` where the file states none, which is most of them. The clause is explicit about
    /// what an answer is worth: it "is strictly a checksum, and is not used for security
    /// purposes", so a mismatch is a producer's mistake worth reporting rather than a reason to
    /// withhold the bytes.
    #[must_use]
    pub fn checksum_matches(&self, bytes: &[u8]) -> Option<bool> {
        pdf_model::attachment::checksum_matches(self.checksum.as_deref(), bytes)
    }
}

/// A confined viewer: a `viewer-core` host in a process with no filesystem and no network.
///
/// **Every call here blocks for as long as the document takes**, and that is deliberate — see
/// [`Canceller`] for why a page has no deadline and what a host holds instead.
#[derive(Debug)]
pub struct Confined {
    /// The wire: the child, the socket its frames go down, and the pipe they come back up.
    host: Host,
    /// The lists the last frame handed this host, so an unchanged page's bytes come back as the
    /// same `Arc` on the next one — what makes [`Payload::List`]'s sharing promise true across
    /// two [`Query::Frame`]s rather than only inside one (ADR 0725).
    held: protocol::HeldLists,
    /// The runners the reader's level made, which answer the worker's relays inside the exchange
    /// of the command whose trigger called them (ADRs 5382, 5397).
    scripts: window_runners::WindowRunners,
    /// Where the worker's figure for the page it reads goes ([`Self::report_progress_to`]).
    progress: Option<pdf_model::progress::Progress>,
    /// What outlives this worker ([`Self::remember_in`]).
    memory: Memory,
    /// Whether this worker has been sent a document, so that another is another's pages.
    opened: bool,
    /// What [`Self::is_reading`] answers.
    reading: bool,
    /// What [`Self::is_drawing`] answers.
    drawing: bool,
    /// What the person asked for that has an effect outside the window, which the worker's events
    /// are held against (ADR 10442).
    asked: asked::Asked,
    /// What the saves this worker hands over are called here.
    saves: saves_named::SavesNamed,
    /// The questions that go down behind the next command, encoded ([`Self::ask_behind`]).
    behind: Vec<(u8, Vec<u8>)>,
    /// What goes down behind those and is answered by a method ([`Self::ask_methods_behind`]).
    methods_behind: Vec<Method>,
    /// The answers to those that the worker need not send again.
    remembered: by_method::Remembered,
    /// The answers that came before they were asked for. Dropped by whatever may make them another's:
    /// every message that is no question. In the order they were asked, which is the order they are read
    /// in, so that the one looked for is nearly always the first.
    early: VecDeque<Early>,
}

impl Confined {
    /// Starts a confined viewer and reads its greeting.
    ///
    /// The greeting is what the worker reached, not what it asked for: a kernel can refuse what a
    /// build offers, so [`Self::confinement`] is a report rather than a promise.
    ///
    /// This blocks until the worker has confined itself and said so. Use [`Self::start_with`]
    /// where a host wants to be able to give up on that too.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`]. A worker that cannot confine itself never sends a greeting, so it
    /// arrives here as [`ConfinedError::WorkerDied`] — never as a viewer that quietly runs
    /// unconfined.
    pub fn start() -> Result<Self, ConfinedError> {
        Self::start_with(&Canceller::new())
    }

    /// Starts a confined viewer that the given [`Canceller`] can end, including while it starts.
    ///
    /// The canceller is armed before the worker is spawned, which closes the one gap
    /// [`Self::canceller`] cannot: `start` blocks reading the greeting, and a handle obtained from
    /// the value `start` returns does not exist while it is blocked.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`], and [`ConfinedError::Cancelled`] where the canceller fired — before
    /// the spawn, in which case nothing was started, or during the greeting, in which case what
    /// was started has been ended and waited for.
    pub fn start_with(canceller: &Canceller) -> Result<Self, ConfinedError> {
        let program = worker_program()?;
        // The worker applies `Profile::Interpreter` itself on Linux and macOS; on Windows the
        // starter lays that profile's layers and ceiling on before it runs (ADRs 5285, 5309).
        Ok(Self {
            host: Host::start_under(
                &program,
                &protocol::IDENTITY,
                pdf_sandbox::lockdown::Profile::Interpreter,
                canceller,
            )?,
            held: protocol::HeldLists::default(),
            scripts: window_runners::WindowRunners::default(),
            progress: None,
            memory: Memory::default(),
            opened: false,
            reading: false,
            drawing: false,
            asked: asked::Asked::default(),
            saves: saves_named::SavesNamed::default(),
            behind: Vec::new(),
            methods_behind: Vec::new(),
            remembered: by_method::Remembered::default(),
            early: VecDeque::new(),
        })
    }

    /// Offers this viewer's worker the faces installed on this machine.
    ///
    /// **A port, not a permission** (`doc/todo/59`, ADR 0880). The worker's system-call set does
    /// not change and this call cannot change it: what it gains is that a *description* it sends
    /// — a family, a weight, the characters a script needs, never a path — may come back as a
    /// descriptor **this** process opened. A `/BaseFont` out of an untrusted file therefore never
    /// becomes a path lookup inside the process parsing untrusted bytes.
    ///
    /// A host that never calls this is the host that shipped before the port existed: its worker
    /// substitutes from `pdf_font::standard`'s compiled-in faces and reports the shortfall under
    /// §9.10.2 (ADR 0870). What calling it costs is written down rather than implied — the faces
    /// are parsed **here**, unconfined, and they are the user's own files rather than the
    /// document's.
    pub fn offer_machine_faces(&mut self) {
        self.host.offer(Box::new(|request| {
            pdf_font::provider::open_a_face(request)
                .map(|(identity, content)| confined_transport::Provided { identity, content })
        }));
    }

    /// Stores how far the worker's page has got into `progress`, for a window to read while it
    /// waits on this viewer (ADR 1811).
    ///
    /// The worker relays a reading every `pdf_model::progress::RELAY_EVERY` operators of a page's
    /// own stream, whether anybody listens or not; this is the host listening. A reading arrives
    /// inside whichever exchange the page is being interpreted in, on the thread that holds this
    /// viewer, so the figure moves while that thread is blocked and a window's thread reads it.
    pub fn report_progress_to(&mut self, progress: pdf_model::progress::Progress) {
        self.progress = Some(progress);
        self.listen();
    }

    /// Remembers in `memory` what a worker started after this one is to know (ADR 10406): which page
    /// this one was reading when it died, and what the person did that no frame had shown them. The
    /// pages `memory` already holds are left out of this worker's reads ahead.
    ///
    /// A host gives every worker of a document [`Resuming::memory`], before it sends the first
    /// command. One that never does restarts a worker as it would without this: the page the person
    /// comes to next is read ahead whatever it did to the worker before.
    pub fn remember_in(&mut self, memory: Memory) {
        self.memory = memory;
        self.listen();
    }

    /// Hears the worker's notices, each for whoever asked for it.
    fn listen(&mut self) {
        let (progress, memory) = (self.progress.clone(), self.memory.clone());
        self.host
            .listen(Box::new(move |payload| match notice::decode(payload) {
                Some(notice::Notice::Progress(reading)) => {
                    if let Some(progress) = &progress {
                        progress.store(reading);
                    }
                }
                Some(notice::Notice::Reads(reads)) => memory.reads(reads),
                None => {}
            }));
    }

    /// What is noted of `command` on this side before it is sent.
    fn told(&mut self, command: &Command) {
        self.held.told(command);
        if matches!(command, Command::Open { .. }) && std::mem::replace(&mut self.opened, true) {
            self.memory.another_document();
        }
        self.memory.sending(command);
    }

    /// A handle another thread can end this viewer with.
    ///
    /// Cheap, and any number of them may exist. See [`Canceller`] for why the only cancel this
    /// offers is one the confined process cannot decline.
    #[must_use]
    pub fn canceller(&self) -> Canceller {
        self.host.canceller()
    }

    /// What has crossed between this side and the worker since the greeting: the round trips this
    /// side waited for, and the bytes each way.
    ///
    /// What a gate holds a gesture to (`doc/checks/confined-path.toml`, ADR 10426): neither
    /// count moves with the machine.
    #[must_use]
    pub fn traffic(&self) -> Traffic {
        self.host.traffic()
    }

    /// Whether this viewer has been cancelled, in which case every call returns
    /// [`ConfinedError::Cancelled`].
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.host.is_cancelled()
    }

    /// What confinement the worker reached.
    ///
    /// [`Confinement::shortfall`] is the sentence to print when it is not everything: a host that
    /// believed itself confined and was not is the failure this whole arrangement exists to
    /// prevent.
    #[must_use]
    pub fn confinement(&self) -> Confinement {
        self.host.confinement()
    }

    /// Performs one command in the confined process and returns everything it caused.
    ///
    /// The render round trip happens on the other side, so a command that changes the page comes
    /// back with the page already drawn: [`Query::Frame`] has the pixels.
    ///
    /// **An event that acts outside the window is here only where `command` asked for it**, and once:
    /// text for the clipboard, a saved or extracted file, the grant of a conversion or of a print. One
    /// that nobody asked for is taken out, and an [`Event::Reported`] at the end says so (ADR 10442).
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`]. [`ConfinedError::Uncarried`] for
    /// [`viewer_core::Command::RenderReady`], which the confined process answers itself.
    pub fn handle(&mut self, command: &Command) -> Result<Vec<Event>, ConfinedError> {
        self.carry_out(command, Page::Whole)
    }

    /// [`Self::handle`] without waiting for a page the command brings onto the screen (ADR 10620):
    /// where [`Self::is_reading`] answers true afterwards, the page is still being read, everything
    /// else this viewer is asked is answered meanwhile, and [`Self::read_on`] brings it.
    ///
    /// A second command that takes the view elsewhere lets the page go: the worker stops reading it and
    /// nothing of it arrives. Two commands do wait: an open for page one, and a scroll or a zoom for a
    /// page whose own contents say where the view stands on it.
    ///
    /// # Errors
    ///
    /// See [`Self::handle`].
    pub fn handle_beside(&mut self, command: &Command) -> Result<Vec<Event>, ConfinedError> {
        self.carry_out(command, Page::Beside)
    }

    /// Whether the worker said with its last answer to a command that a page of the screen is still
    /// being read.
    ///
    /// The worker's word, which a document may have subverted (ADR 10442): a host that goes on asking
    /// while it says so asks for the person's sake, never without taking what they do between.
    #[must_use]
    pub const fn is_reading(&self) -> bool {
        self.reading
    }

    /// Whether, where [`Self::is_reading`] answers true, every page is read and only a picture of one is
    /// still being drawn: whatever else is asked is then answered of the view as it stands (ADR 11716).
    #[must_use]
    pub const fn is_drawing(&self) -> bool {
        self.drawing
    }

    /// Gives the worker a few milliseconds to end the page it is reading, and returns what that caused:
    /// the page, drawn, where [`Self::is_reading`] answers false afterwards. Nothing is asked where
    /// nothing is being read.
    ///
    /// A host calls it again and again while nobody asks for anything else.
    ///
    /// # Errors
    ///
    /// See [`Self::handle`].
    pub fn read_on(&mut self) -> Result<Vec<Event>, ConfinedError> {
        self.go_on(false)
    }

    /// [`Self::read_on`] for as long as the page takes, for a host with nobody at it.
    ///
    /// # Errors
    ///
    /// See [`Self::handle`].
    pub fn read_to_the_end(&mut self) -> Result<Vec<Event>, ConfinedError> {
        self.go_on(true)
    }

    /// One [`protocol::FRAME_READ_ON`], where a page is being read.
    fn go_on(&mut self, to_its_end: bool) -> Result<Vec<Event>, ConfinedError> {
        if !self.reading {
            return Ok(Vec::new());
        }
        self.early.clear();
        let payload = protocol::encode_read_on(to_its_end);
        self.host.send(protocol::FRAME_READ_ON, &payload, None)?;
        let asked = self.send_the_questions()?;
        let (kind, payload) = self.receive()?;
        let page = if to_its_end {
            Page::Whole
        } else {
            Page::Beside
        };
        let caused = self.brought(page, kind, &payload);
        self.hear_the_answers(asked)?;
        caused
    }

    /// The events of a frame that answers [`Self::read_on`], which no command asked for.
    fn brought(
        &mut self,
        page: Page,
        kind: u8,
        payload: &[u8],
    ) -> Result<Vec<Event>, ConfinedError> {
        let events = self.events(page, kind, payload)?;
        self.scripts.heard(&events);
        let mut events = self.asked.admit_unprompted(events);
        self.saves.arrived(&mut events);
        Ok(events)
    }

    /// Sends `command`, with a page it brings on the screen answered as `page` says, and reads what it
    /// caused.
    fn carry_out(&mut self, command: &Command, page: Page) -> Result<Vec<Event>, ConfinedError> {
        let payload = self.encoded(command)?;
        self.told(command);
        self.scripts.told(command);
        self.early.clear();
        self.host.send(
            page.frame(),
            &payload,
            protocol::command_descriptor(command),
        )?;
        let asked = self.send_the_questions()?;
        let (kind, payload) = self.receive()?;
        let caused = self.caused(command, page, kind, &payload);
        self.hear_the_answers(asked)?;
        caused
    }

    /// The events of an answer to a command or to [`Self::read_on`], and whether a page is still being
    /// read behind it, which only an answer that did not wait for one may say.
    fn events(
        &mut self,
        page: Page,
        kind: u8,
        payload: &[u8],
    ) -> Result<Vec<Event>, ConfinedError> {
        let was_reading = self.reading;
        self.reading = match (kind, page) {
            (protocol::FRAME_EVENTS, _) => false,
            (protocol::FRAME_EVENTS_READING | protocol::FRAME_EVENTS_DRAWING, Page::Beside) => true,
            // A refused message changed nothing of what the worker reads.
            (protocol::FRAME_REFUSAL, _) => return Err(refusal(payload)),
            _ => return Err(ConfinedError::UnrecognisedFrame),
        };
        self.drawing = kind == protocol::FRAME_EVENTS_DRAWING;
        // Where nothing was being read, the answer's arrival has cleared it already.
        if was_reading && !self.reading {
            self.memory.answered();
        }
        Ok(protocol::decode_events(payload)?)
    }

    /// `command` as it goes down the wire: a save is named there by the worker's own number for it.
    fn encoded(&self, command: &Command) -> Result<Vec<u8>, Uncarried> {
        protocol::encode_command(
            self.saves
                .as_the_worker_says(command)
                .as_ref()
                .unwrap_or(command),
        )
    }

    /// The events of a frame that answers `command`, as far as `command` asked for them.
    fn caused(
        &mut self,
        command: &Command,
        page: Page,
        kind: u8,
        payload: &[u8],
    ) -> Result<Vec<Event>, ConfinedError> {
        let events = self.events(page, kind, payload)?;
        self.scripts.heard(&events);
        let mut events = self.asked.admit(command, events);
        self.saves.arrived(&mut events);
        Ok(events)
    }

    /// Performs `commands` in the confined process, in order, and returns everything they caused:
    /// [`Self::handle`] for each, with every command sent before the first answer is read.
    ///
    /// **One wait instead of one per command** (ADR 4301). The worker answers frames in the order
    /// they arrive, so what it does is what `commands.len()` calls of [`Self::handle`] would have
    /// it do; what is saved is the time each of those calls spends with the worker idle, waiting
    /// for the host to read an answer and write the next command. The open's own split measured
    /// that wait at 0.15 to 0.4 ms an exchange, and a window's open sends four or more.
    ///
    /// **For commands whose answers are small** — the viewport, the reader's policies, an open —
    /// because nothing is read until everything is written: a run of commands whose answers
    /// together filled the socket's buffer would have the worker wait to write while this side
    /// waits to write too. A command that draws (one whose answer carries a page) goes through
    /// [`Self::handle`].
    ///
    /// Every answer is read even where one is a refusal, so the conversation stays in step; the
    /// first refusal or undecodable answer is the error, and the events the others caused are
    /// then dropped with it.
    ///
    /// # Errors
    ///
    /// See [`Self::handle`]. A command that cannot be encoded is refused before any is sent.
    pub fn handle_all(&mut self, commands: &[Command]) -> Result<Vec<Event>, ConfinedError> {
        self.carry_out_all(commands, Page::Whole)
    }

    /// [`Self::handle_all`], each command as [`Self::handle_beside`] performs it.
    ///
    /// # Errors
    ///
    /// See [`Self::handle_all`].
    pub fn handle_all_beside(&mut self, commands: &[Command]) -> Result<Vec<Event>, ConfinedError> {
        self.carry_out_all(commands, Page::Beside)
    }

    /// [`Self::handle_all`], with a page the commands bring on the screen answered as `page` says.
    fn carry_out_all(
        &mut self,
        commands: &[Command],
        page: Page,
    ) -> Result<Vec<Event>, ConfinedError> {
        // **At once even where a script may call this window** (ADR 5486): a relay's call is
        // answered on the socket the commands went down, behind the commands already sent, and
        // the worker's link holds those for its reader while the relay reads its answer. **One at
        // a time where the batch sets the level**: this side answers each call with the runners of
        // the level last told, and a call from a command before the change would be answered by
        // the level after it.
        if commands.iter().any(sets_the_level) {
            self.behind.clear();
            self.methods_behind.clear();
            return self.handle_each(commands, page);
        }
        let encoded = commands
            .iter()
            .map(|command| self.encoded(command))
            .collect::<Result<Vec<_>, _>>()?;
        self.early.clear();
        for (command, payload) in commands.iter().zip(&encoded) {
            self.told(command);
            self.host
                .send(page.frame(), payload, protocol::command_descriptor(command))?;
        }
        let asked = self.send_the_questions()?;
        let mut events = Vec::new();
        let mut first_error = None;
        for command in commands {
            // Now and not as it was sent: the calls read up to its answer are its own, and the events of
            // the commands before it have been heard.
            self.scripts.told(command);
            let (kind, payload) = self.receive()?;
            match self.caused(command, page, kind, &payload) {
                Ok(caused) => events.extend(caused),
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        self.hear_the_answers(asked)?;
        first_error.map_or(Ok(events), Err)
    }

    /// [`Self::handle`] for each of `commands` in turn, with [`Self::handle_all`]'s answer: every
    /// command performed, the events they caused, and the first refusal the error.
    fn handle_each(
        &mut self,
        commands: &[Command],
        page: Page,
    ) -> Result<Vec<Event>, ConfinedError> {
        let mut events = Vec::new();
        let mut first_error = None;
        for command in commands {
            match self.carry_out(command, page) {
                Ok(caused) => events.extend(caused),
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(events), Err)
    }

    /// Has `questions` go down behind the next command, so that the window waits once for what the
    /// command did and for everything it asks after it (ADR 11197).
    ///
    /// **One wait instead of one per question.** A window asks the same questions after every command,
    /// and each waited for its own answer: eight waits a turn of the page and eleven a move of the
    /// pointer (`doc/checks/confined-path.toml`), where one is enough. The worker answers frames in
    /// the order they arrive, so each answer is the one the question asked by itself would have had. The
    /// price is that a question is named twice, here and where its answer is read.
    ///
    /// The answers are read by [`Self::query`], each once, with the same question, and are dropped by the
    /// next message that is no question. A question not named here, or one asked after that, is asked
    /// then. For the next [`Self::handle`], [`Self::handle_all`], [`Self::read_on`] or one of the forms
    /// of those; where the restrictions' level is among the commands ([`Self::handle_all`]), the
    /// questions are not sent and each is asked by itself.
    ///
    /// # Errors
    ///
    /// [`ConfinedError::Uncarried`] for a question that cannot be encoded.
    pub fn ask_behind(&mut self, questions: &[Query<'_>]) -> Result<(), ConfinedError> {
        self.behind.clear();
        let mut bytes = 0_usize;
        for question in questions {
            let payload = self.asked_as(*question)?;
            bytes = bytes.saturating_add(payload.len());
            // Everything is written before anything is read, so it has to fit the socket's buffer while
            // the worker waits for this side to read. What does not is asked by itself.
            if bytes > MOST_BEHIND {
                break;
            }
            self.behind.push((protocol::FRAME_QUERY, payload));
        }
        Ok(())
    }

    /// Asks `questions` now, in one wait, for [`Self::query`] to read their answers: what
    /// [`Self::ask_behind`] does where there is no command to go behind.
    ///
    /// # Errors
    ///
    /// See [`Self::query`]. A question the worker refuses is refused where it is read.
    pub fn ask_together(&mut self, questions: &[Query<'_>]) -> Result<(), ConfinedError> {
        self.ask_behind(questions)?;
        self.early.clear();
        let asked = self.send_the_questions()?;
        self.hear_the_answers(asked)
    }

    /// Writes the questions that go behind what was just written, and gives them back.
    fn send_the_questions(&mut self) -> Result<Vec<(u8, Vec<u8>)>, ConfinedError> {
        let mut asked = std::mem::take(&mut self.behind);
        // Most windows ask none: `confined_path` counts what a turn back costs without.
        if !self.methods_behind.is_empty() {
            let methods = std::mem::take(&mut self.methods_behind);
            asked.extend(self.frames_of(&methods));
        }
        self.host.send_together(&asked)?;
        Ok(asked)
    }

    /// Reads the answer of each of `asked`, whose bytes are looked at when they are asked for.
    fn hear_the_answers(&mut self, asked: Vec<(u8, Vec<u8>)>) -> Result<(), ConfinedError> {
        self.early.reserve(asked.len());
        for (frame, asked) in asked {
            let (kind, payload) = self.receive()?;
            self.early.push_back(Early {
                frame,
                asked,
                kind,
                payload,
            });
        }
        Ok(())
    }

    /// How many calls the worker's script runners have made of this window's (ADR 5397): what a
    /// test reads to know that a level that runs nothing relayed nothing.
    #[must_use]
    pub fn script_calls(&self) -> usize {
        self.scripts.calls()
    }

    /// Writes one frame and reads the worker's answer to it, answering first every call the
    /// worker's script runners make inside the exchange.
    fn exchange(
        &mut self,
        kind: u8,
        payload: &[u8],
        descriptor: Option<confined_transport::SentDescriptor<'_>>,
    ) -> Result<(u8, Vec<u8>), ConfinedError> {
        if kind != protocol::FRAME_QUERY {
            self.early.clear();
        }
        self.host.send(kind, payload, descriptor)?;
        self.receive()
    }

    /// Reads the worker's next frame that answers this side, answering on the way every call its
    /// script runners make (ADR 5382): the worker is blocked on each such answer, inside the
    /// command, so this side answers it on the thread already waiting on the worker and reads on.
    fn receive(&mut self) -> Result<(u8, Vec<u8>), ConfinedError> {
        loop {
            let (kind, payload) = self.host.receive()?;
            if kind != protocol::FRAME_SCRIPT {
                // While a page is being read the worker may yet end of it, whatever it answers.
                let ends = !matches!(
                    kind,
                    protocol::FRAME_EVENTS_READING | protocol::FRAME_EVENTS_DRAWING
                );
                if !self.reading && ends {
                    self.memory.answered();
                }
                return Ok((kind, payload));
            }
            let mut form = window_runners::AskedForm::over(&mut self.host);
            let (answer, answered) = self.scripts.answer(&payload, &mut form);
            if let Some(lost) = form.lost() {
                return Err(lost);
            }
            self.host.send(answer, &answered, None)?;
        }
    }

    /// Asks the confined process to send `page` as `route` from now on: as its windows from the
    /// next command, or as its marks again from its next render (ADR 2017). It records the
    /// asking and draws nothing, so it answers at once whatever the page costs; a page that is
    /// not past the bound, or not held, is left as it is.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn route(&mut self, page: usize, route: Route) -> Result<(), ConfinedError> {
        let payload = protocol::encode_route(page, route);
        let (kind, payload) = self.exchange(protocol::FRAME_ROUTE, &payload, None)?;
        match kind {
            protocol::FRAME_EVENTS => protocol::decode_events(&payload)
                .map(drop)
                .map_err(Into::into),
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }

    /// Says the host's loop rests, so the worker reads the page after the screen's on a thread of
    /// its own (`doc/questions/A1203`, ADR 4244), and answers where that read stands. A read that
    /// has ended is taken in by the worker at the next frame of any kind, so the turn after it
    /// finds its page read; a command that no longer wants the page cancels a read still running, and
    /// one that comes to it first waits for the rest of it (ADR 10247). From the first call on, the
    /// worker begins the next read itself while a scroll goes on, when this host does not rest
    /// (ADR 10246). A page that ended an earlier worker is not read ([`Self::remember_in`]).
    ///
    /// A host calls it where `quorra` asks [`viewer_core::Viewer::read_ahead`]: once its frames are
    /// up and nothing is owed. It answers at once — the read runs beside the worker's loop.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn read_ahead(&mut self) -> Result<Ahead, ConfinedError> {
        let but = protocol::encode_not_ahead(&self.memory.not_ahead());
        let (kind, payload) = self.exchange(protocol::FRAME_READ_AHEAD, &but, None)?;
        match kind {
            protocol::FRAME_READ_AHEAD => Ok(protocol::decode_ahead_state(&payload)?),
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }

    /// Interprets the page the document just opened stands at, before this host has a viewport,
    /// and returns what the interpretation said — [`viewer_core::Viewer::anticipate`] across the
    /// boundary (ADRs 1539, 4271).
    ///
    /// A host calls it where `quorra` calls `anticipate`: on the thread that opened the document,
    /// after [`Command::Open`] and while its device comes up, so that the first
    /// [`Command::Resize`] finds page one read. The open's own answer does not wait for the page.
    /// A host that never calls it loses only that overlap: the first `Resize` reads the page.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn anticipate(&mut self) -> Result<Vec<Event>, ConfinedError> {
        let (kind, payload) = self.exchange(protocol::FRAME_ANTICIPATE, &[], None)?;
        match kind {
            protocol::FRAME_EVENTS => {
                let events = protocol::decode_events(&payload)?;
                // As in every answer: both that keep the person's yes hear which document went.
                self.scripts.heard(&events);
                Ok(self.asked.admit_unprompted(events))
            }
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }

    /// What [`Command::Undo`] would take back in `document` now, and what [`Command::Redo`] would do again:
    /// [`viewer_core::Viewer::undo_and_redo`] across the boundary, answered from what each edit wrote
    /// down as it was made. No page is read for it (ADR 11283).
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn undo_and_redo(&mut self, document: DocumentId) -> Result<Steps, ConfinedError> {
        let asked = protocol::encode_steps_of(document);
        let (kind, payload) = self.exchange(protocol::FRAME_STEPS, &asked, None)?;
        match kind {
            protocol::FRAME_STEPS => Ok(protocol::decode_steps(&payload)?),
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }

    /// Stops the worker's read ahead without a command (ADR 4244). A read that was not out, or
    /// had ended, is left as it is.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn cancel_read_ahead(&mut self) -> Result<(), ConfinedError> {
        let (kind, payload) = self.exchange(protocol::FRAME_CANCEL_READ_AHEAD, &[], None)?;
        match kind {
            protocol::FRAME_EVENTS => protocol::decode_events(&payload)
                .map(drop)
                .map_err(Into::into),
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }

    /// Asks the confined viewer a question.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`]. **Every question crosses**; what can still come back is
    /// [`ConfinedError::Refused`], where the *answer* held something this build cannot name — a
    /// raster in a second pixel layout, a §7.11.6 collection value outside Table 47's three
    /// kinds, or a metadata failure `pdf_model::xmp` grew after this build. Each says which.
    pub fn query(&mut self, query: Query<'_>) -> Result<Reply, ConfinedError> {
        if matches!(query, Query::Frame) {
            return self.frame();
        }
        let payload = self.asked_as(query)?;
        self.ask(query, &payload)
    }

    /// `query` as it goes down the wire: a frame's says what this side holds already, so that a page the
    /// host has and that has not changed is named and not sent (ADRs 10210, 11198).
    fn asked_as(&self, query: Query<'_>) -> Result<Vec<u8>, Uncarried> {
        if matches!(query, Query::Frame) {
            return Ok(protocol::encode_frame_query(self.held.held()));
        }
        protocol::encode_query(query)
    }

    /// The pages on the screen. After an answer that did not arrive or could not be read, every page is
    /// asked for whole again.
    fn frame(&mut self) -> Result<Reply, ConfinedError> {
        let payload = self.asked_as(Query::Frame)?;
        let reply = self.ask(Query::Frame, &payload);
        if !matches!(reply, Ok(Reply::Frame(_))) {
            self.held.lost_the_answer();
        }
        reply
    }

    /// The kind and the bytes of the answer to what was asked in `frame` as `asked`, where that came before
    /// it was asked for.
    pub(crate) fn take_early(&mut self, frame: u8, asked: &[u8]) -> Option<(u8, Vec<u8>)> {
        let is_it = |early: &Early| early.frame == frame && early.asked == asked;
        let at = self.early.iter().position(is_it)?;
        let Early { kind, payload, .. } = if at == 0 {
            self.early.pop_front()?
        } else {
            self.early.remove(at)?
        };
        Some((kind, payload))
    }

    /// Asks `query`, encoded as `payload`, and reads its answer, which may be here already.
    fn ask(&mut self, query: Query<'_>, payload: &[u8]) -> Result<Reply, ConfinedError> {
        let (kind, payload) = match self.take_early(protocol::FRAME_QUERY, payload) {
            Some(answer) => answer,
            None => self.exchange(protocol::FRAME_QUERY, payload, None)?,
        };
        match kind {
            protocol::FRAME_ANSWER => {
                let reply = protocol::decode_answer_reusing(&payload, &mut self.held)?;
                // An answer to another question is a broken contract, not a reply: the worker
                // is ended, as one that sends an undefined frame is (review 2385's W09).
                answering::check(query, &reply).map_err(|takes| {
                    self.host.canceller().cancel();
                    ConfinedError::WrongAnswer {
                        takes,
                        answer: payload.first().copied().unwrap_or_default(),
                    }
                })?;
                Ok(reply)
            }
            protocol::FRAME_REFUSAL => Err(refusal(&payload)),
            _ => Err(ConfinedError::UnrecognisedFrame),
        }
    }
}

/// Whether an answer waits for a page of the screen that is being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    /// It has the page, whatever that takes.
    Whole,
    /// It does not wait for it (ADR 10620).
    Beside,
}

/// An answer that came before it was asked for ([`Confined::ask_behind`]).
#[derive(Debug)]
struct Early {
    /// The kind of the frame that asked.
    frame: u8,
    /// The question it answers, encoded.
    asked: Vec<u8>,
    /// The frame's kind.
    kind: u8,
    /// The frame's bytes, which are looked at when the question is asked.
    payload: Vec<u8>,
}

impl Page {
    /// The frame a command crosses in.
    const fn frame(self) -> u8 {
        match self {
            Self::Whole => protocol::FRAME_COMMAND,
            Self::Beside => protocol::FRAME_COMMAND_BESIDE,
        }
    }
}

/// Whether `command` sets the level at which the worker's viewer runs scripts, and so the runners
/// this side answers its calls with.
fn sets_the_level(command: &Command) -> bool {
    matches!(command, Command::Scripts(_))
}

/// Reads a refusal frame into an error: the worker's sentence escaped and bounded, because a host
/// prints it on the reader's terminal and in a window's title (review 2385's W02, ADR 4040).
fn refusal(payload: &[u8]) -> ConfinedError {
    ConfinedError::Refused {
        detail: confined_transport::untrusted::sentence(
            payload,
            confined_transport::untrusted::SENTENCE_BYTES,
        ),
    }
}

/// The worker program where [`Confined`] will look for it, for a host that is to say that there is none
/// before it asks for a document.
///
/// # Errors
///
/// [`ConfinedError::WorkerMissing`], or why it could not be looked for.
pub fn worker_is_there() -> Result<PathBuf, ConfinedError> {
    worker_program()
}

/// Finds the worker program.
///
/// The environment variable first, then `pdf_sandbox::beside::worker`'s places (ADRs 2914, 11806). The
/// search is `confined_transport`'s; the *sentence* a missing worker produces is this crate's,
/// because it names this crate's build command.
fn worker_program() -> Result<PathBuf, ConfinedError> {
    confined_transport::program_beside_executable(WORKER_PROGRAM, WORKER_PATH_VARIABLE).map_err(
        |missing| match missing {
            confined_transport::ProgramMissing::NotBeside { executable } => {
                ConfinedError::WorkerMissing { executable }
            }
            confined_transport::ProgramMissing::Unlocatable(error) => ConfinedError::Spawn(error),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{ConfinedError, refusal};
    use confined_transport::untrusted::{SENTENCE_BYTES, escaped};

    fn detail(error: ConfinedError) -> String {
        match error {
            ConfinedError::Refused { detail } => detail,
            other => panic!("a refusal, not {other:?}"),
        }
    }

    /// Review 2385's W02: a worker's refusal reaches a host with no control character in it, and
    /// a refusal of a mebibyte is cut to the bound.
    #[test]
    fn a_refusal_is_escaped_and_bounded() {
        let shown = detail(refusal(b"\x1b[2Jno"));
        assert!(!shown.chars().any(escaped), "{shown:?}");
        assert_eq!(shown, "\\u{1b}[2Jno");
        let long = detail(refusal(&vec![b'n'; 1 << 20]));
        assert!(long.len() <= SENTENCE_BYTES, "{} bytes", long.len());
    }
}
