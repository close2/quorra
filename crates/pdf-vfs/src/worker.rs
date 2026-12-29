//! The confined side of RFC 0003 section 6, and the broker's half of the wire.
//!
//! # The posture, stated where the code is
//!
//! RFC 0003 section 6's diagram puts two thin, privileged frontends over one core over one
//! confined worker, and it says what each may hold: "\[t]he frontends and the core never parse PDF
//! bytes. They hold paths, verbs, caches and the wire protocol. The confined worker parses,
//! renders, extracts". This module is the seam that makes that true of *this* crate: every
//! question that requires looking at a PDF is a [`Query`], every answer is an [`Answer`], and
//! [`crate::Vfs`] — the broker — holds no `Document` and calls no reader.
//!
//! [`InProcess`] is the one implementation this round, and it is deliberately the *unconfined*
//! one: it answers in the calling process, which is what a test harness and a first face need
//! and what `pdf-transform` itself defaulted to (RFC 0002 section 13 question 3, ADR 0800 section
//! 6). What makes the confined one a **transport** change rather than a redesign is that
//! [`Query`] and [`Answer`] are plain data with no borrow, no path and no descriptor in them, and
//! that a worker is created once per generation — which is exactly the moment a broker would
//! open the file and pass the descriptor across with `SCM_RIGHTS`, admitting the two syscalls
//! ADR 0812 admitted and not one more. `pdf_syntax::FileBytes::from_handle` is the receiving end
//! and already exists.
//!
//! # Why the readers are reached through `pdf-transform` and not directly
//!
//! RFC 0003 section 7: the core "\[c]onsumes the transform layer (RFC 0002) for every write and
//! for page extraction; consumes the existing readers … through the confined worker". Six of the
//! eight generators below are a [`pdf_transform::Plan`] and nothing else, so a page taken out of
//! the mount is byte-for-byte a page taken out by `pdf-transform split`, and there is no second
//! implementation of extraction, rendering, image decoding or attachment saving anywhere in this
//! crate. The two that are not — a page's text and §14.3's metadata — have no verb, so they call
//! the `pdf-model` reader directly and add nothing to it.

use std::collections::BTreeMap;

use pdf_model::Pages;
use pdf_model::content::interpret_with;
use pdf_model::outline::{Item, Outline};
use pdf_model::page_label::PageLabels;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, FileBytes};
use pdf_transform::attachments::{Action, AttachmentEntry, AttachmentsPlan, Payload};
use pdf_transform::images::ImagesPlan;
use pdf_transform::json::Value;
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::{self, UpdatePlan};
use pdf_transform::{
    Budget, Consulted, Level, MemorySinks, Operation, Plan, Policy, Refusal, Report, Secret,
    Source, apply_borrowed, consult, consult_in_place, pattern,
};

/// One question about the document, as data.
///
/// Every page number here is counted from 1, because that is what the layout's names are and a
/// second convention across one boundary is a defect waiting for a fencepost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    /// How many pages ISO 32000-2 §7.7.3.2's tree holds.
    PageCount,
    /// One page as a complete single-page PDF.
    ExtractPage {
        /// Which page.
        page: usize,
    },
    /// One page drawn at a resolution.
    RenderPage {
        /// Which page.
        page: usize,
        /// Dots per inch over §8.3.2.3's 72 units to the inch.
        dpi: u32,
    },
    /// Every image one page places, extracted, keyed by the name its output took.
    ///
    /// One query rather than an inventory *and* an extraction, which is what makes the
    /// `images/NNNN/` listing and a read out of it incapable of disagreeing: the directory's
    /// entries are this answer's keys (`crate::layout`'s departure note).
    ExtractImages {
        /// Which page.
        page: usize,
    },
    /// One page's text readback.
    PageText {
        /// Which page.
        page: usize,
    },
    /// §7.11.4's embedded files, listed.
    AttachmentInventory,
    /// One embedded file's bytes, by its place in [`Query::AttachmentInventory`]'s answer.
    ///
    /// A place and not a name, because a document may give two files one name — a tree key and
    /// an annotation's `/UF`, or two annotations' — and a name asked for answers the first of them
    /// (review 2395's F01). The place is stable for one generation's bytes, which is the only
    /// lifetime a query has.
    ExtractAttachment {
        /// The place in the inventory, counted from 1.
        ordinal: usize,
    },
    /// §14.3.3's document information dictionary.
    Information,
    /// §14.3.2's document-level metadata stream, undecoded of nothing but its filters.
    MetadataStream,
    /// §12.3.3's outline.
    Outline,
    /// Another document's pages inserted before a position, counted from 1; one past the end
    /// appends. RFC 0003 section 5.2's first write verb.
    InsertPages {
        /// Where they go, counted from 1.
        at: usize,
        /// The document whose pages are being carried in, whole.
        document: Vec<u8>,
    },
    /// One page taken out of §7.7.3.2's tree.
    DeletePage {
        /// Which page, counted from 1.
        page: usize,
    },
    /// One page replaced by every page of another document, as one §7.5.6 update. RFC 0003
    /// section 5.2's overwrite of an existing page (A1532).
    ReplacePage {
        /// Which page, counted from 1.
        page: usize,
        /// The document whose pages take its place, whole.
        document: Vec<u8>,
    },
    /// A file written into the document as a §7.11.4 embedded file.
    Attach {
        /// The name §7.7.4's tree files it under.
        name: String,
        /// Its bytes.
        bytes: Vec<u8>,
    },
    /// An embedded file taken out of §7.7.4's tree, by its place in
    /// [`Query::AttachmentInventory`]'s answer, for the reason [`Query::ExtractAttachment`] gives.
    Detach {
        /// The place in the inventory, counted from 1.
        ordinal: usize,
    },
    /// §14.3.3's entries set to what this JSON states — `meta/info.json`'s own form, which is
    /// what [`Query::Information`] answers with.
    SetInformation {
        /// The file the caller wrote.
        json: Vec<u8>,
        /// The language the person typed it in, from the host's setting ([`crate::Config`]'s
        /// `language`); `None` states none (ADR 4603).
        language: Option<String>,
    },
    /// **Would this operation be restricted, and why** — the first of ADR 0874's two round
    /// trips, and the only query here that changes nothing and reads no page.
    ///
    /// RFC 0003 section 6 puts every byte of parsing in a process with no channel to a person,
    /// and `CLAUDE.md` principle 3's *ask* level needs one. So the question crosses as data and
    /// comes back as [`Answer::Consulted`]: the level's verdict, the operation and the document's
    /// own reasons, worded once by `pdf_transform::consult`. A face with somewhere to put the
    /// question puts it; a face with nowhere says so.
    Consult {
        /// What the caller is about to do.
        operation: Operation,
        /// Whether it is done to the mounted document itself — a file written or deleted in the
        /// mount — rather than read out of it as another file, which is what §12.8.2.2's
        /// certification turns on for a page (`pdf_transform::consult_in_place`, ADR 9695).
        in_place: bool,
    },
    /// The second round trip: this query, with a person's *yes* behind it.
    ///
    /// The wrapper carries the **answer**, never a second copy of the policy — the inner query
    /// runs at `Level::Off`, which is the level `CLAUDE.md` says "shall always be possible" and
    /// is what a person consenting to one operation has chosen for it. A broker sends this only
    /// where a [`Query::Consult`] asked and was answered yes; nothing here can tell, which is
    /// why the answer is `crate::Vfs`'s to keep and this is only how it crosses.
    ///
    /// Boxed because `Query` would otherwise be infinitely sized; a `Consented` inside a
    /// `Consented` is not a shape the broker builds and needs no special case — running an inner
    /// `Consented` at `Off` gives the same answer as running it at whatever it held.
    Consented(Box<Query>),
}

impl Query {
    /// Which of `pdf_model::restriction`'s operations this question performs, if any.
    ///
    /// **The broker's copy of `pdf_transform::Plan::operation`**, and it exists because a
    /// consent is spent against an operation rather than against a query: a person who said yes
    /// to deleting a page said yes to `Operation::Assemble`, and the broker has to be able to
    /// tell that the query it is about to send is the one that was asked about.
    ///
    /// `tests/a_write.rs` holds it to the plan's own answer rather than to this list, because
    /// two mappings that must agree and are only *said* to agree is how they stop agreeing.
    #[must_use]
    pub fn operation(&self) -> Option<Operation> {
        match self {
            // Read-only questions no Table 22 bit names: a count, a listing, §14.3's metadata,
            // §12.3.3's outline. `Query::PageText` is here for a reason of its own —
            // `doc/todo/38` holds Table 22 bit 5's "copy or otherwise extract" for the day a
            // host can say *this is a copy*, and until then this crate does not invent one.
            Self::PageCount
            | Self::PageText { .. }
            | Self::AttachmentInventory
            | Self::Information
            | Self::MetadataStream
            | Self::Outline
            | Self::Consult { .. } => None,
            // Table 22 bit 11 names all three in as many words: "[a]ssemble the document
            // (insert, rotate, or delete pages …)", and a page taken *out* of the mount is
            // `pdf_transform split`'s own output, which is a file made of pages the source
            // stated.
            Self::ExtractPage { .. }
            | Self::InsertPages { .. }
            | Self::DeletePage { .. }
            | Self::ReplacePage { .. } => Some(Operation::Assemble),
            Self::RenderPage { .. } => Some(Operation::Print),
            Self::ExtractImages { .. } | Self::ExtractAttachment { .. } => Some(Operation::Extract),
            Self::Attach { .. } | Self::Detach { .. } | Self::SetInformation { .. } => {
                Some(Operation::Modify)
            }
            // The operation is the inner query's; the wrapper is an answer about it.
            Self::Consented(inner) => inner.operation(),
        }
    }

    /// Whether the question's answer is the mounted document changed, rather than something read
    /// out of it: the half of a consent [`Self::operation`] does not say (ADR 9695).
    #[must_use]
    pub fn changes_the_document(&self) -> bool {
        match self {
            Self::InsertPages { .. }
            | Self::DeletePage { .. }
            | Self::ReplacePage { .. }
            | Self::Attach { .. }
            | Self::Detach { .. }
            | Self::SetInformation { .. } => true,
            Self::PageCount
            | Self::ExtractPage { .. }
            | Self::RenderPage { .. }
            | Self::ExtractImages { .. }
            | Self::PageText { .. }
            | Self::AttachmentInventory
            | Self::ExtractAttachment { .. }
            | Self::Information
            | Self::MetadataStream
            | Self::Outline
            | Self::Consult { .. } => false,
            Self::Consented(inner) => inner.changes_the_document(),
        }
    }
}

impl Query {
    /// What this question is **about**, where asking it twice must give the same answer.
    ///
    /// The key [`crate::Vfs::questions`] counts a repeat by, and the reason it exists is
    /// `doc/traps/instruments-and-reports.md`'s trap 33: a counter of what a tree *produced*
    /// read one while a mount re-ran an extraction twenty thousand times to validate a name
    /// (ADR 0886), so the property "the expensive call happens once" has to count the expensive
    /// call. That call is [`Worker::ask`], and this is what makes two of them comparable.
    ///
    /// **`None` means asking twice is not a repeat**, and there are two such families:
    ///
    /// - the six write verbs, because each one *is* an edit — two [`Query::Attach`]es are two
    ///   files in the document, not one question asked twice; and
    /// - [`Query::Consult`] and [`Query::Consented`], because `CLAUDE.md` principle 3's *ask*
    ///   level is two round trips per operation by design (ADR 0874), so a consultation before
    ///   every operation is the feature rather than a cost.
    ///
    /// A page's ordinal, a resolution and a name are all part of the subject; nothing that would
    /// grow with the document's own bytes is, so the set a mount keeps is bounded by the layout
    /// rather than by what crosses the wire.
    #[must_use]
    pub fn subject(&self) -> Option<String> {
        match self {
            Self::PageCount => Some("page-count".to_owned()),
            Self::ExtractPage { page } => Some(format!("page/{page}")),
            Self::RenderPage { page, dpi } => Some(format!("render/{page}@{dpi}")),
            Self::ExtractImages { page } => Some(format!("images/{page}")),
            Self::PageText { page } => Some(format!("text/{page}")),
            Self::AttachmentInventory => Some("attachments".to_owned()),
            Self::ExtractAttachment { ordinal } => Some(format!("attachment/{ordinal}")),
            Self::Information => Some("information".to_owned()),
            Self::MetadataStream => Some("metadata".to_owned()),
            Self::Outline => Some("outline".to_owned()),
            Self::InsertPages { .. }
            | Self::DeletePage { .. }
            | Self::ReplacePage { .. }
            | Self::Attach { .. }
            | Self::Detach { .. }
            | Self::SetInformation { .. }
            | Self::Consult { .. }
            | Self::Consented(_) => None,
        }
    }
}

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A count.
    Count(usize),
    /// A file's bytes.
    Bytes(Vec<u8>),
    /// Several files, by the name the transform seam's sinks were opened with.
    ///
    /// A `BTreeMap` rather than a `Vec` because trap 30 is about exactly this: `MemorySinks`
    /// hands its outputs back **in the order they were opened**, which is not the order a plan
    /// names them in, so anything that keys them by position is keying them by a race. The
    /// [`pdf_transform::Report`]'s own output names are the key here.
    Files(BTreeMap<String, Vec<u8>>),
    /// An attachment inventory.
    Attachments(Vec<AttachmentEntry>),
    /// The document states nothing here — no `/Metadata`, no such attachment.
    Absent,
    /// The whole document, with ISO 32000-2 §7.5.6's update appended.
    ///
    /// **The whole file, not the suffix**, which is the shape RFC 0003 section 6 needs: "the
    /// confined worker *computes* the transform output (the §7.5.6 append bytes); the broker
    /// validates the frame … and performs the actual file append". A broker that received only
    /// a suffix would have to trust that it belonged to the file it holds; one that receives the
    /// whole document can *check* the clause's own property — "changes shall be appended to the
    /// end of the file, leaving its original contents intact" — against the bytes on disk,
    /// which is a comparison and not a parse.
    Written {
        /// The updated document.
        bytes: Vec<u8>,
        /// What the transform said on the way, including the levels of `CLAUDE.md` principle 3
        /// that proceed and speak.
        warnings: Vec<String>,
    },
    /// What [`Query::Consult`] came back with: the verdict, the operation and the reasons.
    ///
    /// Never a refusal, even when the verdict is one — a question answered is an answer. What a
    /// broker does with it is `crate::Vfs::consult`'s, and what a *face* does with it is the
    /// face's, which is the whole point of asking before acting.
    Consulted(Consulted),
}

/// Why a question could not be answered.
///
/// # Why a refusal is a sentence and a kind rather than `pdf_transform::Refusal`
///
/// **Because the confined worker has to be a transport change and nothing else** (ADR 0847). A
/// `Refusal` is a dozen structured variants, and re-encoding each of them on the wire would put a
/// second copy of that vocabulary in this crate — with a face that behaved differently depending
/// on which worker answered it, which is the one thing the seam exists to prevent. So both
/// implementations produce the same population here: the sentence the seam wrote, under the one
/// distinction a face actually acts on — [`Self::PasswordRequired`], which is the answer that
/// means *ask somebody for something* rather than *this cannot be done*.
#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    /// The document asserts something over its reader and the host's level is `on`.
    ///
    /// Its own variant because a face turns it into an `errno` a file manager shows, and because
    /// it is the answer that means *the document said no* rather than *this cannot be done*. The
    /// sentence names every bit and clause that applied — `pdf_transform` words the list and
    /// `pdf_model::restriction` supplies it, once, at the seam inside `apply`.
    #[error("{0}")]
    Restricted(String),
    /// The host's level is `ask` and there is nobody to ask.
    ///
    /// A file system has no dialogue. RFC 0003 section 5.3 already records what that costs —
    /// FUSE "returns … `EPERM` with no message channel" — so the level is answered here the way
    /// `viewer_host::unanswerable` answers it for a host that cannot put the question: as a
    /// refusal, never as a silent proceed, because proceeding would be doing the very thing the
    /// person asked to be consulted about.
    #[error("{0}")]
    Unanswerable(String),
    /// ISO 32000-2 §7.6.4.1: the document is encrypted, and neither the empty password nor the
    /// one supplied opens it.
    ///
    /// Its own variant because it is the only refusal here a face can do something about: a mount
    /// that could ask would ask, and `crate::Vfs::shortfalls` already names the design that is
    /// missing for it.
    #[error("{0}")]
    PasswordRequired(String),
    /// The transform seam refused the whole operation, in its own words.
    #[error("{0}")]
    Refused(String),
    /// The transform seam produced the output but declined an item on the way — a codec the
    /// confined worker does not have, a page the rasteriser would not draw. Kept as its own
    /// variant so that a face can tell "this file cannot be made" from "this document cannot be
    /// read at all" (trap 5: it stays loud either way).
    #[error("{subject}: {detail}")]
    Declined {
        /// What was declined.
        subject: String,
        /// Why.
        detail: String,
    },
    /// The document has no such page, image or file.
    #[error("{0}")]
    NotPresent(String),
    /// The worker answered with something the broker did not ask for. Unreachable in
    /// [`InProcess`] and not unreachable across a pipe, which is why it is a variant rather than
    /// an assertion.
    #[error("the worker answered a {got} where a {wanted} was asked for")]
    Mismatched {
        /// What came back.
        got: &'static str,
        /// What was asked for.
        wanted: &'static str,
    },
    /// The confined worker could not be started, stopped without answering, or sent something
    /// this build cannot read.
    ///
    /// **A named error rather than a hang**, which is what a face shows: RFC 0003 section 6's
    /// worker is killable by design — by its own seccomp filter, by the address-space ceiling, by
    /// a panic — and every one of those has to arrive somewhere a file manager can print it.
    /// [`InProcess`] cannot produce it.
    #[error("{0}")]
    Transport(#[from] confined_transport::TransportError),
    /// The worker had not answered this question within what a question may take, and was ended.
    ///
    /// The document chooses how long a question takes, so the host does not wait for as long as it
    /// likes ([`crate::AnswerWithin`], ADR 10485). The next question starts another worker.
    #[error(
        "the generator had not answered after {} seconds{}, so it was ended; the next question \
         starts another",
        after.as_secs(),
        if *working { " in which it used all the processor time a question may have" } else { "" }
    )]
    Overran {
        /// How long the question had been waited for.
        after: std::time::Duration,
        /// Whether what ran out was the worker's processor time rather than the clock.
        working: bool,
    },
    /// The worker ended before this question reached it, under somebody else's question.
    ///
    /// Not the answer to anything: [`crate::Vfs`] asks a new worker, and a face meets this only
    /// where every worker started for the question ended the same way.
    #[error("the generator ended under other questions before this one reached it; ask it again")]
    NotAsked,
}

impl WorkerError {
    /// The refusal a `pdf_transform::Refusal` is, in this vocabulary.
    ///
    /// The one place the seam's structured population is narrowed, so that the in-process worker
    /// and the confined one cannot disagree about what a document that wants a password is.
    fn of(refusal: &Refusal) -> Self {
        match refusal {
            Refusal::PasswordRequired { .. } => Self::PasswordRequired(refusal.to_string()),
            Refusal::Restricted { .. } => Self::Restricted(refusal.to_string()),
            Refusal::Unanswered { .. } => Self::Unanswerable(refusal.to_string()),
            _ => Self::Refused(refusal.to_string()),
        }
    }
}

impl From<Refusal> for WorkerError {
    fn from(refusal: Refusal) -> Self {
        Self::of(&refusal)
    }
}

/// Something that can answer questions about one generation of one document.
pub trait Worker: Send + Sync + std::fmt::Debug {
    /// Answers one question.
    ///
    /// # Errors
    ///
    /// [`WorkerError`] for a refusal, a declined item, or a page the document does not have; and
    /// [`WorkerError::Transport`] where a confined worker is gone.
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError>;

    /// The same question, with a person's *yes* behind it — `CLAUDE.md` principle 3's *ask*
    /// level, answered.
    ///
    /// **The second of ADR 0874's two round trips.** The first is [`Query::Consult`], which a
    /// broker puts to this worker and a face puts to a person; this is the operation issued
    /// afterwards, at the level a consent *is* — `Level::Off`, the one `CLAUDE.md` says "shall
    /// always be possible", for this one operation and no other.
    ///
    /// Defaulted to [`Worker::ask`], which is the safe direction rather than a convenience: an
    /// implementation that does not override it refuses the operation again instead of
    /// performing something nobody consented to. Both implementations in this crate override it.
    ///
    /// # Errors
    ///
    /// [`Worker::ask`]'s.
    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.ask(query)
    }

    /// Whether this worker can still be asked anything.
    ///
    /// **What makes "the next query gets a fresh worker" a property rather than a hope.** A
    /// confined worker that the kernel killed answers `false` for ever after, and
    /// [`crate::Vfs`] throws the generation away rather than asking a corpse — so a face that
    /// showed the death and was asked again gets a new worker rather than a second, stranger
    /// error about a closed pipe. [`InProcess`] is always alive: there is nothing to die.
    fn is_alive(&self) -> bool {
        true
    }
}

/// What creates a worker for one generation of a document.
///
/// The broker's factory, and the place a confined implementation would fork, hand over the
/// descriptor and keep the pipe. Separate from [`Worker`] because the *lifetime* is the design:
/// one worker per generation, so a document that changed under the mount is a new worker rather
/// than a worker asked to change its mind.
pub trait Workers: Send + Sync + std::fmt::Debug {
    /// A worker over these bytes.
    ///
    /// **§7.6.4.1's password is lent, not given**, and that is what lets a mount outlive one
    /// generation of an encrypted document. One worker per generation is this trait's whole
    /// design, and `viewer_core::Secret` is not `Clone` on purpose — so a factory handed the
    /// password by value would leave the mount with none for the next generation, which is the
    /// shortfall [`crate::Vfs::shortfalls`] used to declare. A borrow costs neither implementation
    /// anything it did not already pay: the confined one writes the password onto the wire and the
    /// in-process one puts it in the [`Source`] it owns, and neither wants the mount's buffer
    /// afterwards.
    ///
    /// # Errors
    ///
    /// Whatever starting one costs; [`InProcess`] cannot fail, and a confined one can.
    fn spawn(
        &self,
        bytes: FileBytes,
        password: Option<&Secret>,
        policy: Policy,
        budget: Budget,
    ) -> Result<Box<dyn Worker>, WorkerError>;
}

/// Workers that answer in this process.
#[derive(Debug, Default, Clone, Copy)]
pub struct InProcessWorkers;

impl Workers for InProcessWorkers {
    fn spawn(
        &self,
        bytes: FileBytes,
        password: Option<&Secret>,
        policy: Policy,
        budget: Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        let source = match password {
            // `Source` owns its password, so this generation gets a `Secret` of its own — built
            // through the type's own buffer rather than through a `String`, so that the only
            // copies of §7.6.4.1's password are ones a `Drop` clears. `Secret::from` would take a
            // `String` this function would have no way to clear afterwards.
            Some(password) => {
                let mut lent = Secret::new();
                lent.push_str(password.reveal());
                Source::with_password(bytes, lent)
            }
            None => Source::new(bytes),
        };
        Ok(Box::new(InProcess::new(
            source,
            policy,
            budget,
            Some(crate::serve::STRIPS),
        )))
    }
}

/// One document, answered in the calling process.
///
/// **One [`Source`], held for the worker's whole life**, because `viewer_core::Secret` is not
/// `Clone` on purpose — "\[a] copy is a second buffer to clear and a second lifetime to reason
/// about" — so §7.6.4.1's password is held once here and both the verbs and the readers reach the
/// document through it (`pdf_transform::Source::document`).
#[derive(Debug)]
pub struct InProcess {
    /// The file and its password.
    source: Source,
    /// What the host decided about the document's assertions over its reader — asked once per
    /// `pdf_transform::apply`, which is where `CLAUDE.md` principle 3's four levels are honoured.
    policy: Policy,
    /// The ceilings.
    budget: Budget,
    /// How many strips a page's raster is cut into, or `None` to let `render-cpu` ask the machine.
    ///
    /// **Both routes state it, and they state the same number**, `crate::serve`'s `STRIPS`. A
    /// confined worker has to state one: `std::thread::available_parallelism` reads
    /// `/proc/self/cgroup` on Linux and a process with no filesystem is *killed* for it rather
    /// than told no (ADR 0218). The in-process route states the same one because a page drawn in
    /// strips is the page drawn whole only up to the rasteriser's arithmetic at a shifted origin
    /// (ADR 0219), and `tests/confined.rs` compares the two routes byte for byte as one
    /// configuration over two transports (ADRs 1082, 1774). `None` remains for the caller that
    /// means it.
    strips: Option<u32>,
}

impl InProcess {
    /// A worker over one source, drawing with `strips` strips a page.
    ///
    /// Public because a confinement probe has to be able to do the work *inside* a confined
    /// process without a broker on the other end of a socket — which is what
    /// `tests/confined.rs`'s positive probe is, and what says `Profile::Interpreter` is wide
    /// enough for this worker.
    #[must_use]
    pub fn new(source: Source, policy: Policy, budget: Budget, strips: Option<u32>) -> Self {
        Self {
            source,
            policy,
            budget,
            strips,
        }
    }

    /// Opens the document for a reader that has no verb.
    fn document(&self) -> Result<Document, WorkerError> {
        Ok(self.source.document(self.budget.limits)?)
    }

    /// The text of page `page`, counted from 1, as `pdf_model::interpret` reads it back — under
    /// the budget's allowance of nested content streams, as a render is held to: a mount has no
    /// person to stop a page that fans out (ADR 6709).
    fn page_text(&self, page: usize) -> Result<Answer, WorkerError> {
        let document = self.document()?;
        let pages = Pages::new(&document);
        let index = page
            .checked_sub(1)
            .filter(|index| *index < pages.len())
            .ok_or_else(|| {
                WorkerError::NotPresent(format!("page {page}: the document has {}", pages.len()))
            })?;
        let found = pages
            .get(index)
            .ok_or_else(|| WorkerError::NotPresent(format!("page {page} could not be read")))?;
        let mut state = ViewState::of(&document);
        state.set_form_entry_allowance(self.budget.form_entries);
        let interpretation = interpret_with(&document, &found, &state);
        if let Some(refusal) = interpretation.past_form_entry_allowance() {
            return Err(WorkerError::Declined {
                subject: format!("page {page}'s text"),
                detail: refusal.to_string(),
            });
        }
        Ok(Answer::Bytes(interpretation.text.into_bytes()))
    }

    /// Runs one plan and hands back every output it wrote, by name.
    fn run(
        &self,
        plan: &Plan,
        policy: Policy,
    ) -> Result<(Report, BTreeMap<String, Vec<u8>>), WorkerError> {
        self.run_beside(plan, None, policy)
    }

    /// [`InProcess::run`], with a second document opened beside the mounted one.
    ///
    /// `pdf_transform::apply_borrowed` rather than `apply`, and the reason is a deliberate
    /// property of `viewer_core::Secret`: this worker holds one [`Source`] for the generation's
    /// whole life, §7.6.4.1's password inside it, and a `Secret` is not `Clone`.
    fn run_beside(
        &self,
        plan: &Plan,
        beside: Option<&Source>,
        policy: Policy,
    ) -> Result<(Report, BTreeMap<String, Vec<u8>>), WorkerError> {
        let mut sources: Vec<&Source> = vec![&self.source];
        sources.extend(beside);
        let sinks = MemorySinks::new();
        let report = apply_borrowed(plan, &sources, &sinks, &policy, &self.budget)?;
        let files = sinks.into_outputs().into_iter().collect();
        Ok((report, files))
    }

    /// Refuses a copied document that opens only by §C.4's rebuild (2472-T02, ADR 4376).
    ///
    /// A write into `pages/` is committed on `flush`, and the kernel flushes a killed writer's
    /// descriptors too, so a `cp` cut short arrives here as a document whose cross-reference
    /// table and trailer never came. `pdf-syntax` opens such a file by rebuilding the table from
    /// the objects' own headers, and finds whatever pages had arrived; a replacement would then
    /// take the person's page out of the tree for them. So the face does not decide from a rebuilt
    /// document: the copy is refused, `close(2)` says why, and the document is unchanged. The
    /// command line's `--insert` keeps its warning, because there a person named a file they
    /// hold rather than a copy that may have stopped part-way.
    fn stated_whole(&self, beside: &Source) -> Result<(), WorkerError> {
        if beside.document(self.budget.limits)?.was_recovered() {
            return Err(WorkerError::Refused(String::from(
                "the copied document opens only by rebuilding its cross-reference table from \
                 its objects (ISO 32000-2 §C.4), which is what a copy cut short or written past a \
                 gap looks like; no page is inserted or replaced from it, and the document is \
                 unchanged",
            )));
        }
        Ok(())
    }

    /// One in-place edit, as the whole updated document and what was said on the way.
    ///
    /// The output is §7.5.6's: "the contents of a PDF file can be updated incrementally without
    /// rewriting the entire file … changes shall be appended to the end of the file, leaving its
    /// original contents intact", so what comes back is the source's bytes and then the update.
    fn amend(
        &self,
        edit: update::Edit,
        beside: Option<&Source>,
        policy: Policy,
    ) -> Result<Answer, WorkerError> {
        let plan = Plan::Update(UpdatePlan {
            source: 0,
            edit,
            names: page_pattern()?,
        });
        let (report, files) = self.run_beside(&plan, beside, policy)?;
        if let Some(declined) = report.refused.first() {
            return Err(WorkerError::Declined {
                subject: declined.subject.clone(),
                detail: declined.detail.clone(),
            });
        }
        let bytes = files
            .into_values()
            .next()
            .ok_or_else(|| WorkerError::NotPresent(String::from("the update wrote no document")))?;
        Ok(Answer::Written {
            bytes,
            warnings: report
                .warnings
                .into_iter()
                .map(|warning| warning.detail)
                .collect(),
        })
    }

    /// The one output a single-file plan wrote, or the reason there is none.
    fn only(&self, plan: &Plan, policy: Policy) -> Result<Answer, WorkerError> {
        let (report, files) = self.run(plan, policy)?;
        if let Some(declined) = report.refused.first() {
            return Err(WorkerError::Declined {
                subject: declined.subject.clone(),
                detail: declined.detail.clone(),
            });
        }
        match files.into_values().next() {
            Some(bytes) => Ok(Answer::Bytes(bytes)),
            None => Err(WorkerError::NotPresent(String::from(
                "the transform wrote no output for this request",
            ))),
        }
    }

    /// One page as a `Selection`, refused where the document does not have it.
    fn one_page(page: usize) -> Result<Selection, WorkerError> {
        page.to_string().parse().map_err(|error| {
            WorkerError::NotPresent(format!("page {page} is not a page number: {error}"))
        })
    }
}

impl Worker for InProcess {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        match query {
            // **ADR 0874's second round trip, and the one place a policy other than this
            // worker's own is used.** The wrapper says a person was asked about this operation
            // and said yes, so the operation runs at the level `CLAUDE.md` says "shall always be
            // possible" — which is what a yes *is*. Nothing here can check that the question was
            // put; that is `crate::Vfs`'s, which is the only thing that builds this wrapper.
            Query::Consented(inner) => self.answer(inner, Policy::uniform(Level::Off)),
            other => self.answer(other, self.policy),
        }
    }

    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.answer(query, Policy::uniform(Level::Off))
    }
}

impl InProcess {
    /// One question, under the policy that governs *this* question.
    ///
    /// The policy is a parameter rather than `self.policy` because of [`Query::Consented`]:
    /// everything else about the worker is the same, and a second worker under a second policy
    /// would be a second confinement, a second parse and a second copy of §7.6.4.1's password.
    fn answer(&self, query: &Query, policy: Policy) -> Result<Answer, WorkerError> {
        match query {
            // `CLAUDE.md` principle 3's two round trips, split off so that this function stays
            // under this tree's own line-count lint — and split at the line the round drew
            // anyway: neither of them is a question about what the document *contains*.
            Query::Consult { .. } | Query::Consented(_) => self.policy_answer(query, policy),
            Query::PageCount => {
                let document = self.document()?;
                Ok(Answer::Count(Pages::new(&document).len()))
            }
            Query::ExtractPage { page } => self.only(
                &Plan::Split(SplitPlan {
                    source: 0,
                    pages: Self::one_page(*page)?,
                    pieces: Pieces::EachPage,
                    names: page_pattern()?,
                }),
                policy,
            ),
            Query::RenderPage { page, dpi } => self.only(
                &Plan::Render(RenderPlan {
                    source: 0,
                    pages: Self::one_page(*page)?,
                    // Dots per inch over ISO 32000-2 §8.3.2.3's 72 units to the inch, which is
                    // `Sizing::Dpi`'s own statement of the conversion; nothing is computed here.
                    size: Sizing::Dpi(dpi_as_scale(*dpi)),
                    format: ImageFormat::Png,
                    page_box: None,
                    annotations: true,
                    names: page_pattern()?,
                    strips: self.strips,
                }),
                policy,
            ),
            Query::ExtractImages { page } => {
                let (report, files) =
                    self.run(&Plan::Images(images_plan(Self::one_page(*page)?)?), policy)?;
                if files.is_empty()
                    && let Some(declined) = report.refused.first()
                {
                    return Err(WorkerError::Declined {
                        subject: declined.subject.clone(),
                        detail: declined.detail.clone(),
                    });
                }
                Ok(Answer::Files(files))
            }
            Query::PageText { page } => self.page_text(*page),
            Query::AttachmentInventory => {
                let (report, _) = self.run(
                    &Plan::Attachments(AttachmentsPlan {
                        source: 0,
                        action: Action::List,
                    }),
                    policy,
                )?;
                Ok(Answer::Attachments(
                    report
                        .listed
                        .into_iter()
                        .filter_map(|listed| match listed {
                            pdf_transform::Listed::Attachment(entry) => Some(entry),
                            // This plan lists attachments and nothing else.
                            pdf_transform::Listed::Image(_)
                            | pdf_transform::Listed::Weighing(_)
                            | pdf_transform::Listed::Repair(_) => None,
                        })
                        .collect(),
                ))
            }
            Query::ExtractAttachment { ordinal } => self.only(
                &Plan::Attachments(AttachmentsPlan {
                    source: 0,
                    action: Action::SaveAt {
                        ordinal: *ordinal,
                        names: page_pattern()?,
                    },
                }),
                policy,
            ),
            // Named rather than caught, so that a query added to this module fails to compile
            // here as well as on the wire.
            meta @ (Query::Information | Query::MetadataStream | Query::Outline) => {
                self.meta_answer(meta)
            }
            write @ (Query::InsertPages { .. }
            | Query::DeletePage { .. }
            | Query::ReplacePage { .. }
            | Query::Attach { .. }
            | Query::Detach { .. }
            | Query::SetInformation { .. }) => self.write_answer(write, policy),
        }
    }

    /// `CLAUDE.md` principle 3's two round trips: the question, and the operation with a yes
    /// behind it.
    ///
    /// `pdf_transform::consult` is the same call `apply` makes, so a face that asks and then
    /// acts is answered by one reading rather than by two that could disagree (ADR 0874).
    fn policy_answer(&self, query: &Query, policy: Policy) -> Result<Answer, WorkerError> {
        match query {
            Query::Consult {
                operation,
                in_place,
            } => {
                let asked = if *in_place { consult_in_place } else { consult };
                Ok(Answer::Consulted(asked(
                    policy.level(*operation),
                    &self.document()?,
                    *operation,
                )))
            }
            // Unreachable through `Worker::ask`, which strips the wrapper before this is called;
            // named rather than caught so that the wire cannot smuggle one past.
            Query::Consented(inner) => self.answer(inner, Policy::uniform(Level::Off)),
            // `InProcess::answer` is this function's one caller and names the two it sends.
            Query::PageCount
            | Query::ExtractPage { .. }
            | Query::RenderPage { .. }
            | Query::ExtractImages { .. }
            | Query::PageText { .. }
            | Query::AttachmentInventory
            | Query::ExtractAttachment { .. }
            | Query::Information
            | Query::MetadataStream
            | Query::Outline
            | Query::InsertPages { .. }
            | Query::DeletePage { .. }
            | Query::ReplacePage { .. }
            | Query::Attach { .. }
            | Query::Detach { .. }
            | Query::SetInformation { .. } => Err(WorkerError::Mismatched {
                got: "a question about the document",
                wanted: "a consultation or a consent",
            }),
        }
    }

    /// The three answers `meta/` holds, which are the ones no transform verb covers: §14.3.3's
    /// information dictionary, §14.3.2's stream and §12.3.3's outline.
    fn meta_answer(&self, query: &Query) -> Result<Answer, WorkerError> {
        let document = self.document()?;
        match query {
            Query::Information => Ok(Answer::Bytes(
                information_json(&update::stated_information(&document)).into_bytes(),
            )),
            Query::MetadataStream => {
                Ok(metadata_stream(&document).map_or(Answer::Absent, Answer::Bytes))
            }
            Query::Outline => {
                let pages = Pages::new(&document);
                let outline = Outline::read(&document, &pages);
                let labels = PageLabels::read(&document);
                Ok(Answer::Bytes(
                    outline_json(&document, &pages, &labels, &outline).into_bytes(),
                ))
            }
            // `Worker::ask` is this function's one caller and names the three it sends.
            Query::PageCount
            | Query::ExtractPage { .. }
            | Query::RenderPage { .. }
            | Query::ExtractImages { .. }
            | Query::PageText { .. }
            | Query::AttachmentInventory
            | Query::ExtractAttachment { .. }
            | Query::InsertPages { .. }
            | Query::DeletePage { .. }
            | Query::ReplacePage { .. }
            | Query::Attach { .. }
            | Query::Detach { .. }
            | Query::SetInformation { .. }
            | Query::Consult { .. }
            | Query::Consented(_) => Err(WorkerError::Mismatched {
                got: "a question about the document",
                wanted: "one of meta/'s three",
            }),
        }
    }

    /// The six write queries, split off so that `Worker::ask` stays under this tree's own
    /// line-count lint — and split at the line the round drew anyway: everything above answers a
    /// question about the document, everything here changes it.
    fn write_answer(&self, query: &Query, policy: Policy) -> Result<Answer, WorkerError> {
        match query {
            Query::InsertPages { at, document } => {
                // The incoming document is opened for this one operation and let go of again:
                // a mount holds the document it is over, and a `cp` names its second file once.
                let beside = Source::new(document.clone());
                self.stated_whole(&beside)?;
                self.amend(
                    update::Edit::InsertPages { from: 1, at: *at },
                    Some(&beside),
                    policy,
                )
            }
            Query::DeletePage { page } => {
                self.amend(update::Edit::DeletePage { page: *page }, None, policy)
            }
            Query::ReplacePage { page, document } => {
                // Opened for this one operation, as an insertion's incoming document is.
                let beside = Source::new(document.clone());
                self.stated_whole(&beside)?;
                self.amend(
                    update::Edit::ReplacePage {
                        from: 1,
                        page: *page,
                    },
                    Some(&beside),
                    policy,
                )
            }
            Query::Attach { name, bytes } => {
                let (report, files) = self.run(
                    &Plan::Attachments(AttachmentsPlan {
                        source: 0,
                        action: Action::Attach {
                            payload: Payload::new(bytes.clone()),
                            name: name.clone(),
                            description: None,
                            // No clock in this tree, and none here: the same file attached twice is
                            // the same bytes (RFC 0002 section 9's first layer). A face that wants
                            // Table 45's dates states them, and none does yet.
                            date: None,
                            names: page_pattern()?,
                            on_page: None,
                        },
                    }),
                    policy,
                )?;
                written(report, files)
            }
            Query::Detach { ordinal } => {
                let (report, files) = self.run(
                    &Plan::Attachments(AttachmentsPlan {
                        source: 0,
                        action: Action::RemoveAt {
                            ordinal: *ordinal,
                            names: page_pattern()?,
                        },
                    }),
                    policy,
                )?;
                written(report, files)
            }
            Query::SetInformation { json, language } => {
                let entries = information_entries(json)?;
                // The host's setting is the only source of a language here (ADR 4603), so an
                // edit with none states none rather than one this worker chose.
                let edit = match language {
                    Some(language) => update::Edit::SetInformationIn {
                        entries,
                        language: language.clone(),
                    },
                    None => update::Edit::SetInformation { entries },
                };
                self.amend(edit, None, policy)
            }
            // Every question about the document is `Worker::ask`'s, which is this function's one
            // caller; naming them keeps the wire's own property — nothing is dropped in silence.
            Query::PageCount
            | Query::ExtractPage { .. }
            | Query::RenderPage { .. }
            | Query::ExtractImages { .. }
            | Query::PageText { .. }
            | Query::AttachmentInventory
            | Query::ExtractAttachment { .. }
            | Query::Information
            | Query::MetadataStream
            | Query::Outline
            | Query::Consult { .. }
            | Query::Consented(_) => Err(WorkerError::Mismatched {
                got: "a question",
                wanted: "a write",
            }),
        }
    }
}

/// The output-name pattern every single-file query uses.
///
/// One output, so the name carries nothing: [`Answer::Bytes`] is keyed by the query rather than
/// by a name, and `Pattern::distinguishes` is satisfied for a count of one.
fn page_pattern() -> Result<pattern::Pattern, WorkerError> {
    // `%d` is the ordinal within the run, which for a one-output run is always `1` — and for the
    // images route is what makes an output's name state its index within the page. A pattern
    // this crate wrote and never shows anybody, so its literal text is not a decision; the error
    // arm is unreachable and is written rather than asserted, because a literal that stopped
    // parsing is a change to the grammar and should be a message rather than a panic.
    "%d".parse::<pattern::Pattern>()
        .map_err(|error: pattern::PatternError| WorkerError::Refused(error.to_string()))
}

/// The images plan for one page: the codec's own stream where the codec has a file form.
///
/// `native` is on because RFC 0003 section 4 states it as a decision — "pass the original stream
/// through untouched where it is already a complete image file (`DCTDecode`, `JPXDecode` —
/// re-encoding would be a lie about the bytes), decode to PNG where it is not" — and `min_pixels`
/// is zero because a mount inventories what the document holds rather than what is worth looking
/// at.
fn images_plan(pages: Selection) -> Result<ImagesPlan, WorkerError> {
    Ok(ImagesPlan {
        source: 0,
        pages,
        min_pixels: 0,
        list_only: false,
        native: true,
        no_mask: false,
        format: ImageFormat::Png,
        // `%02d` rather than `%d`, so an output's name sorts the way a listing reads and the
        // index within the page is two digits as RFC 0003 section 4's own example spells it.
        names: "%02d"
            .parse::<pattern::Pattern>()
            .map_err(|error: pattern::PatternError| WorkerError::Refused(error.to_string()))?,
    })
}

/// Dots per inch as the scale `Sizing::Dpi` takes.
fn dpi_as_scale(dpi: u32) -> f32 {
    // A resolution a caller typed, far below `f32`'s exact integer range; the layout's own
    // resolutions are 150 and 300.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a dots-per-inch figure the layout table states, two of them, both small"
    )]
    let scale = dpi as f32;
    scale
}

/// The catalog's `/Metadata` stream, decoded, or `None` where the document states none.
///
/// ISO 32000-2 §14.3.2:
///
/// > The contents of a metadata stream shall be the metadata represented in Extensible Markup
/// > Language (XML) and the grammar of the XML representing the metadata shall be defined
/// > according to the extensible metadata platform specification (ISO 16684-1).
///
/// So the file at `meta/xmp.xml` is the stream's own bytes and nothing else: the clause says
/// they are XML, `pdf_model::xmp` is what *parses* them for a properties panel, and a mount that
/// re-serialised a parse would be handing back this program's reading of the packet under a name
/// that claims to be the packet. The only thing undone is §7.4's filters, because a `/Filter` is
/// how the bytes are stored rather than what they are.
fn metadata_stream(document: &Document) -> Option<Vec<u8>> {
    let catalog = document.catalog().ok()?;
    let object = document.get_key(&catalog, "Metadata");
    let stream = object.as_stream()?;
    document
        .decoded_stream_data(stream)
        .map(|bytes| bytes.to_vec())
}

/// Table 349's entries as the document states them, as JSON.
///
/// ISO 32000-2 §14.3.3:
///
/// > Where a document information dictionary contains keys other than CreationDate and ModDate ,
/// > the value associated with any such key shall be a text string.
///
/// Which is why every entry below is a JSON string or `null` and none is a number. The values are
/// [`update::stated_information`]'s: each entry from the dictionary where the file keeps it, and
/// otherwise from its counterpart in §14.3.2's packet, because §14.3.1 sends every entry but the
/// two dates into the packet in a PDF 2.0 file and a view of the dictionary alone would call a
/// title the file states absent (ADR 1473 section 5). The write side compares against the same
/// reading, so the file read and written straight back changes nothing. The two date entries are
/// handed back **as the file spells them** rather than reformatted — a §7.9.4 date string is what
/// the document said, and a mount that normalised it would be answering a question about this
/// program. `trapped` is Table 349's default, `Unknown`, where nothing states it.
fn information_json(stated: &[update::InfoEntry]) -> String {
    let value = |key: &str| {
        stated
            .iter()
            .find(|entry| entry.key == key)
            .and_then(|entry| entry.value.clone())
    };
    let mut fields: Vec<(String, Value)> = INFORMATION_NAMES
        .iter()
        .filter(|(_, key)| *key != "Trapped")
        .map(|(name, key)| ((*name).to_owned(), Value::optional(value(key))))
        .collect();
    let trapped = match value("Trapped").as_deref() {
        Some("True") => "True",
        Some("False") => "False",
        _ => "Unknown",
    };
    fields.push(("trapped".to_owned(), Value::text(trapped)));
    Value::Object(fields).render()
}

/// §12.3.3's outline, as JSON, with each item's page ordinal beside it.
///
/// ISO 32000-2 §12.3.3:
///
/// > The outline consists of a tree-structured hierarchy of outline items (sometimes called
/// > bookmarks ), which serve as a visual table of contents to display the document's structure
/// > to the user.
///
/// A tree, so the JSON is a tree: nothing here flattens it, because the clause's own structure is
/// what a consumer of the mount is reading it for. The page is the ordinal the `pages/` and
/// `text/` directories use, so an outline entry names a file that exists — which is the join this
/// file is for — and §12.4.2's label is beside it, because a label is what a person calls the
/// page and is not usable as a name (`crate::layout`).
fn outline_json(
    document: &Document,
    pages: &Pages<'_>,
    labels: &PageLabels,
    outline: &Outline,
) -> String {
    let indices = pages.indices();
    Value::Object(vec![
        (
            "stated_count".to_owned(),
            outline.stated_count.map_or(Value::Null, Value::Integer),
        ),
        (
            "items".to_owned(),
            Value::Array(
                outline
                    .items
                    .iter()
                    .map(|item| item_json(document, labels, &indices, item))
                    .collect(),
            ),
        ),
    ])
    .render()
}

/// One outline item, and its children under it.
fn item_json(
    document: &Document,
    labels: &PageLabels,
    indices: &BTreeMap<pdf_syntax::ObjectId, usize>,
    item: &Item,
) -> Value {
    let index = item
        .destination
        .and_then(|destination| destination.page_index_with(document, indices));
    Value::Object(vec![
        ("title".to_owned(), Value::text(item.title.clone())),
        (
            "page".to_owned(),
            Value::optional_count(index.map(|index| index.saturating_add(1))),
        ),
        (
            "label".to_owned(),
            Value::optional(index.and_then(|index| labels.label(index))),
        ),
        ("open".to_owned(), Value::Bool(item.open)),
        ("bold".to_owned(), Value::Bool(item.bold)),
        ("italic".to_owned(), Value::Bool(item.italic)),
        (
            "children".to_owned(),
            Value::Array(
                item.children
                    .iter()
                    .map(|child| item_json(document, labels, indices, child))
                    .collect(),
            ),
        ),
    ])
}

/// The one output an update wrote, with what the transform said on the way.
fn written(report: Report, files: BTreeMap<String, Vec<u8>>) -> Result<Answer, WorkerError> {
    if let Some(declined) = report.refused.first() {
        return Err(WorkerError::Declined {
            subject: declined.subject.clone(),
            detail: declined.detail.clone(),
        });
    }
    let bytes = files
        .into_values()
        .next()
        .ok_or_else(|| WorkerError::NotPresent(String::from("the update wrote no document")))?;
    Ok(Answer::Written {
        bytes,
        warnings: report
            .warnings
            .into_iter()
            .map(|warning| warning.detail)
            .collect(),
    })
}

/// `meta/info.json`'s own keys, and the Table 349 key each names.
///
/// The one place the two spellings meet, in both directions: [`information_json`] writes the
/// left column and this reads it. A file that named a key on neither side would be a file this
/// program invented an entry from, so the list is closed and a key outside it is refused.
const INFORMATION_NAMES: [(&str, &str); 9] = [
    ("title", "Title"),
    ("author", "Author"),
    ("subject", "Subject"),
    ("keywords", "Keywords"),
    ("creator", "Creator"),
    ("producer", "Producer"),
    ("created", "CreationDate"),
    ("modified", "ModDate"),
    ("trapped", "Trapped"),
];

/// The §14.3.3 entries a written `meta/info.json` states.
///
/// **The file is the whole of Table 349 and nothing else.** A key the file omits is an entry the
/// document shall no longer state, which is what makes `cat info.json > info.json` a no-op and
/// therefore what makes the read and the write one thing rather than two. A key the dictionary
/// holds that Table 349 does not define is untouched: §14.3.3 permits such a key —"\[w]here a
/// document information dictionary contains keys other than `CreationDate` and `ModDate` , the
/// value associated with any such key shall be a text string" — and this file does not show it,
/// so this file is not the place it would be deleted from.
fn information_entries(json: &[u8]) -> Result<Vec<update::InfoEntry>, WorkerError> {
    let text = std::str::from_utf8(json)
        .map_err(|error| WorkerError::Refused(format!("meta/info.json: not UTF-8: {error}")))?;
    let stated = read_flat_object(text).map_err(WorkerError::Refused)?;
    let mut entries = Vec::with_capacity(INFORMATION_NAMES.len());
    for (name, _) in &stated {
        if !INFORMATION_NAMES.iter().any(|(known, _)| known == name) {
            return Err(WorkerError::Refused(format!(
                "meta/info.json: {name:?} is not one of its keys ({})",
                INFORMATION_NAMES
                    .iter()
                    .map(|(known, _)| *known)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    }
    for (name, key) in INFORMATION_NAMES {
        let value = stated
            .iter()
            .find(|(stated, _)| stated == name)
            .and_then(|(_, value)| value.clone());
        entries.push(update::InfoEntry {
            key: key.to_owned(),
            value,
        });
    }
    Ok(entries)
}

/// RFC 8259's object, restricted to what `meta/info.json` is: string keys, string or null
/// values, no nesting.
///
/// A reader for one file's grammar rather than a JSON library, and the restriction is the point:
/// everything this file can hold is a Table 349 entry, so a nested value, a number or a boolean
/// is a file that means something this edit has no way to write — refused by name rather than
/// coerced (trap 5). The escapes are exactly the ones `pdf_transform::json` writes, so the two
/// are inverses.
fn read_flat_object(text: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut chars = text.chars().peekable();
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let skip = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
        while chars.peek().is_some_and(char::is_ascii_whitespace) {
            chars.next();
        }
    };
    skip(&mut chars);
    if chars.next() != Some('{') {
        return Err(String::from("meta/info.json: it is not a JSON object"));
    }
    loop {
        skip(&mut chars);
        match chars.peek() {
            Some('}') => {
                chars.next();
                break;
            }
            Some(',') if !out.is_empty() => {
                chars.next();
                continue;
            }
            Some('"') => {}
            other => {
                return Err(format!(
                    "meta/info.json: expected a key and found {}",
                    other.map_or_else(|| String::from("the end of the file"), |c| format!("{c:?}"))
                ));
            }
        }
        let key = read_string(&mut chars)?;
        skip(&mut chars);
        if chars.next() != Some(':') {
            return Err(format!(
                "meta/info.json: {key:?} is not followed by a colon"
            ));
        }
        skip(&mut chars);
        let value = match chars.peek() {
            Some('"') => Some(read_string(&mut chars)?),
            Some('n') => {
                for expected in "null".chars() {
                    if chars.next() != Some(expected) {
                        return Err(format!("meta/info.json: {key:?} is not a string or null"));
                    }
                }
                None
            }
            _ => {
                return Err(format!(
                    "meta/info.json: {key:?} is not a string or null, and every entry §14.3.3's \
                     Table 349 defines is one of those two"
                ));
            }
        };
        if out.iter().any(|(known, _)| *known == key) {
            return Err(format!("meta/info.json: {key:?} is stated twice"));
        }
        out.push((key, value));
    }
    skip(&mut chars);
    match chars.next() {
        None => Ok(out),
        Some(extra) => Err(format!(
            "meta/info.json: {extra:?} after the object, and the file is one object"
        )),
    }
}

/// One RFC 8259 string, with the escapes `pdf_transform::json` writes.
fn read_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Result<String, String> {
    if chars.next() != Some('"') {
        return Err(String::from(
            "meta/info.json: a string does not start with a quote",
        ));
    }
    let mut out = String::new();
    loop {
        let Some(character) = chars.next() else {
            return Err(String::from("meta/info.json: a string is not closed"));
        };
        match character {
            '"' => return Ok(out),
            '\\' => {
                let Some(escape) = chars.next() else {
                    return Err(String::from("meta/info.json: a string ends in a backslash"));
                };
                match escape {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut digits = String::new();
                        for _ in 0..4 {
                            digits.push(chars.next().ok_or_else(|| {
                                String::from("meta/info.json: a \\u escape is cut short")
                            })?);
                        }
                        // Four characters neither overflow a `u32` nor are empty, so a refusal is
                        // a character that is not a hexadecimal digit, which the sentence names.
                        let code = u32::from_str_radix(&digits, 16).map_err(|_| {
                            format!("meta/info.json: \\u{digits} is not four hexadecimal digits")
                        })?;
                        // A lone surrogate is not a character, and this file's writer emits
                        // `\u` only for the controls below U+0020; a pair would be a file
                        // somebody else wrote, and refusing is better than inventing U+FFFD.
                        out.push(char::from_u32(code).ok_or_else(|| {
                            format!("meta/info.json: \\u{digits} is not a character")
                        })?);
                    }
                    other => {
                        return Err(format!("meta/info.json: \\{other} is not an escape"));
                    }
                }
            }
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InProcess, WorkerError};

    /// Page zero is refused with the selection grammar's own reason, not only as "not a page".
    #[test]
    fn page_zero_says_why_it_is_no_page() {
        match InProcess::one_page(0) {
            Err(WorkerError::NotPresent(sentence)) => {
                assert!(sentence.contains("count from 1"), "{sentence}");
            }
            other => panic!("expected NotPresent, read {other:?}"),
        }
    }
}
