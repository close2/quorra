//! Files derived from documents this tree can read — the transform seam of RFC 0002 section 5, and
//! the verbs that have landed on it.
//!
//! # What this is
//!
//! `tools/pdf-retrieve` is "a program asks a document questions" over the readers this tree
//! already had (ADR 0257). This crate is the same move one step further: **a program asks for a
//! new file derived from documents this tree can already read** — a page as a PNG, the images a
//! page embeds, the files a document carries. The command-line program in `src/bin/` is the first
//! consumer; a KIO worker, a FUSE filesystem and a viewer menu are the others RFC 0002 section 2 names,
//! and each of them constructs the same [`Plan`] and supplies its own [`Sinks`].
//!
//! # The seam's four rules, each inherited from a boundary this tree already proved
//!
//! 1. **A transform is a pure plan applied to sources through caller-supplied sinks.** A
//!    [`Plan`] is data — which verb, which pages, which options — with no path inside. A
//!    [`Source`] is bytes and, where the document needs one, §7.6.4.1's password. [`Sinks`] hand
//!    out one writer per output the plan names, on demand, keyed by the pattern-expanded name;
//!    the library never opens a path.
//! 2. **No filesystem, no clock, no environment.** [`apply`]'s output is a function of
//!    (sources, plan, policy, budget) and nothing else, which is what makes RFC 0002 section 9's
//!    determinism claim a test rather than a demo: the same inputs produce the same bytes, with
//!    no flag needed.
//! 3. **Streaming is in the types.** Sinks are writers, because a consumer that fills a kernel
//!    buffer cannot hold an output in memory any more than the CLI should.
//! 4. **The seam is transport-free.** Nothing in this API names a process arrangement; running
//!    [`apply`] in a confined child on the `pdf-view-worker` pattern is a transport change RFC
//!    0002 section 8 names as the follow-up, not a redesign.
//!
//! # What it is not
//!
//! It is not `viewer-core`'s boundary and does not leak into it. `viewer-core`'s vocabulary is a
//! person at a window's; a transform is a batch job over documents no window has open. The one
//! type taken from there is [`Secret`], because a second password type would be a second buffer
//! to clear.
//!
//! # The policy a document asserts, and the four levels
//!
//! `CLAUDE.md` principle 3: a document's restrictions are the reader's to set, and they have
//! four levels — off, on, ask before the operation, warn before the operation. All four are
//! `pdf_model::restriction::Level`, and [`Policy`] carries one; it is *asked once* in [`apply`],
//! through `pdf_model::restriction::decide`, rather than decided at the point of any operation.
//! **A pipe cannot ask** — but a terminal can, and [`consult`] is how a caller asks before it
//! acts (ADR 0874). Where there is nobody to ask, `Level::Ask` is answered here by a refusal that
//! says a question
//! went unanswered — the one degradation a batch tool can make without pretending to be a
//! window, and [`Refusal::Unanswered`] is its own variant so that a caller can tell it from a
//! refusal by policy. The default is `Off` because the program is the reader's. ADRs 0800, 0803.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod attachments;
pub mod clean;
pub mod confined;
pub mod executor;
pub(crate) mod form_subset;
pub mod guessing;
pub mod images;
pub mod information;
pub mod json;
pub mod mend;
pub mod merge;
pub mod optimize;
pub mod optimize_images;
pub(crate) mod page_resources;
pub mod page_tree;
pub mod pages;
pub mod passwords;
pub mod pattern;
pub mod protect;
pub mod range;
pub mod redact;
pub mod render;
pub mod repair;
pub(crate) mod signatures;
pub mod smaller;
pub mod split;
pub(crate) mod structure;
pub mod tool;
pub mod unsigned;
pub mod update;
pub mod weigh;

/// ISO 32000-2 Table 29's entries, every one, in the table's order: the closed list each
/// whole-file verb's catalog lists are tested against (ADR 3970).
#[cfg(test)]
pub(crate) const TABLE_29: [&str; 32] = [
    "Type",
    "Version",
    "Extensions",
    "Pages",
    "PageLabels",
    "Names",
    "Dests",
    "ViewerPreferences",
    "PageLayout",
    "PageMode",
    "Outlines",
    "Threads",
    "OpenAction",
    "AA",
    "URI",
    "AcroForm",
    "Metadata",
    "StructTreeRoot",
    "MarkInfo",
    "Lang",
    "SpiderInfo",
    "OutputIntents",
    "PieceInfo",
    "OCProperties",
    "Perms",
    "Legal",
    "Requirements",
    "Collection",
    "NeedsRendering",
    "DSS",
    "AF",
    "DPartRoot",
];

use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

pub use pdf_model::restriction::{Level, Operation};
use pdf_model::restriction::{Restriction, Verdict};
pub use pdf_syntax::Access;
use pdf_syntax::{Document, Limits, SyntaxError};

pub use pdf_syntax::Secret;

use crate::json::Value;
use crate::passwords::PasswordList;

/// Bytes this tree may read, with the password that opens them where one is needed.
///
/// Held as [`pdf_syntax::FileBytes`], which is whole in memory or open on disk and read where
/// the file's offsets point — RFC 0002 section 5's seekable form, which arrived with ADR 0809
/// under the syntax crate rather than here. A verb that appends to the file asks for it whole
/// through the same type and is refused by name where the process cannot hold it.
#[derive(Debug)]
pub struct Source {
    /// The file.
    bytes: pdf_syntax::FileBytes,
    /// §7.6.4.1's user or owner password, where the caller has one or a list that may hold it.
    password: Password,
}

/// What a [`Source`] is opened with.
#[derive(Debug)]
enum Password {
    /// §7.6.4.1's default user password, the empty string.
    Default,
    /// The one the caller holds.
    One(Secret),
    /// The first of a list that opens it (`doc/questions/A2797`).
    AnyOf {
        /// The list.
        list: PasswordList,
        /// Which line opened the source, once one has, counted from zero; `None` inside where the
        /// empty password did. A source is opened once a pass, and the list is worked through once
        /// however many passes there are (ADR 10238).
        opened_by: OnceLock<Option<usize>>,
    },
}

impl Source {
    /// A document with no password: §7.6.4.1's default user password, the empty string, is
    /// what an encrypted document is first tried with.
    pub fn new(bytes: impl Into<pdf_syntax::FileBytes>) -> Self {
        Self {
            bytes: bytes.into(),
            password: Password::Default,
        }
    }

    /// A document with a password the caller already holds.
    pub fn with_password(bytes: impl Into<pdf_syntax::FileBytes>, password: Secret) -> Self {
        Self {
            bytes: bytes.into(),
            password: Password::One(password),
        }
    }

    /// A document with a list of passwords, one of which may be its own: each is tried in the
    /// list's order, after the empty one, on a document that asks for a password.
    pub fn with_passwords(bytes: impl Into<pdf_syntax::FileBytes>, list: PasswordList) -> Self {
        Self {
            bytes: bytes.into(),
            password: Password::AnyOf {
                list,
                opened_by: OnceLock::new(),
            },
        }
    }

    /// The line of the list whose password opened this source, counted from 1 as the list's reader
    /// counts them, or `None` where no list was given, none was asked for or none has opened it yet.
    #[must_use]
    pub fn opened_by_line(&self) -> Option<usize> {
        match &self.password {
            Password::AnyOf { opened_by, .. } => opened_by
                .get()
                .copied()
                .flatten()
                .map(|line| line.saturating_add(1)),
            Password::Default | Password::One(_) => None,
        }
    }

    /// The password that opens this source: the one the caller holds, or the one of the list that did;
    /// `None` where it needs none, or where it has not been opened with the list yet.
    #[must_use]
    pub fn password(&self) -> Option<&Secret> {
        match &self.password {
            Password::Default => None,
            Password::One(password) => Some(password),
            Password::AnyOf { list, opened_by } => list.lines().get((*opened_by.get()?)?),
        }
    }

    /// How many bytes the source is.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// The source's bytes, all of them, for a caller that carries the file as it is and reads
    /// nothing in it. [`Self::len`] says what that costs before it is asked.
    ///
    /// # Errors
    ///
    /// [`pdf_syntax::NoRoom`] where the process cannot hold the file.
    pub fn whole(&self) -> Result<&[u8], pdf_syntax::NoRoom> {
        self.bytes.whole()
    }

    /// Whether the source is empty, which no PDF is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Opens the document, for a consumer of the seam that wants a *reader* rather than a verb.
    ///
    /// RFC 0003's `pdf-vfs` is why this is public: three of its generators — a page's text,
    /// §14.3.3's information dictionary and §14.3.2's metadata stream — are `pdf-model` readers
    /// that no verb of this suite covers, and a consumer that had to open the document itself
    /// would need its own copy of §7.6.4.1's password. [`Secret`] is deliberately not `Clone`
    /// (`pdf_syntax::secret`), so a second buffer is exactly what this avoids: one `Source`
    /// holds the password, and both the verbs and the readers reach the document through it.
    ///
    /// # Errors
    ///
    /// [`Refusal::PasswordRequired`] where §7.6.4.1's password does not open it, and
    /// [`Refusal::Unopenable`] for bytes this tree does not open at all. The source's index is
    /// reported as 0, because a caller holding one source has one.
    pub fn document(&self, limits: Limits) -> Result<Document, Refusal> {
        self.open(0, limits)
    }

    /// Opens `bytes`, a file this crate made of this source, with what opens the source.
    pub(crate) fn opened_like(&self, bytes: Vec<u8>, limits: Limits) -> Result<Document, Refusal> {
        self.open_bytes(&bytes.into(), 0, limits)
    }

    /// Opens the document.
    fn open(&self, at: usize, limits: Limits) -> Result<Document, Refusal> {
        self.open_bytes(&self.bytes, at, limits)
    }

    /// Opens `bytes`, which is the one place in this crate a password is read.
    fn open_bytes(
        &self,
        bytes: &pdf_syntax::FileBytes,
        at: usize,
        limits: Limits,
    ) -> Result<Document, Refusal> {
        // `Secret::reveal` is named so that this moment is visible at the call site; §7.6.4.1's
        // default user password is the empty string, so a source without one asks with it.
        let with = |password: &str| Document::open_with_password(bytes.clone(), limits, password);
        let mut tried = None;
        let opened = match &self.password {
            Password::Default => with(""),
            Password::One(password) => with(password.reveal()),
            Password::AnyOf { list, opened_by } => {
                if let Some(line) = opened_by.get() {
                    let line = line.and_then(|line| list.lines().get(line));
                    with(line.map_or("", Secret::reveal))
                } else {
                    tried = Some(list.passwords());
                    let opened = Document::open_with_passwords(bytes.clone(), limits, list.lines());
                    if let Ok(document) = &opened {
                        opened_by.get_or_init(|| document.opened_by_entry());
                    }
                    opened
                }
            }
        };
        opened.map_err(|error| match error {
            SyntaxError::PasswordRequired => Refusal::PasswordRequired { at, tried },
            other => Refusal::Unopenable { at, error: other },
        })
    }
}

/// Where outputs go: one writer per output the plan names, opened on demand.
///
/// The CLI's sinks open files; a FUSE consumer's fill a kernel buffer; [`MemorySinks`] fill
/// memory for a test. `Sync` because a verb writes its outputs from several threads at once
/// (RFC 0002 section 12: a transform is throughput-first), and the name is what keys them.
pub trait Sinks: Sync {
    /// Opens the output called `name`.
    ///
    /// # Errors
    ///
    /// Whatever opening it costs — a directory that does not exist, a second request for a sink
    /// that can only be opened once. Two kinds say whose the refusal is, and
    /// [`Refusal::exit`] reads them (A1413, ADR 4047): [`std::io::ErrorKind::AlreadyExists`]
    /// where the sinks decline to replace a file a name already holds, and
    /// [`std::io::ErrorKind::InvalidInput`] where the name is one the command line should not
    /// have given, an input among them.
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>>;

    /// Takes back the output called `name`, which this pass opened and whose writer has been
    /// dropped: a verb that declines one output after its first byte, and goes on writing the
    /// others, calls this so that the commit puts in place only the outputs that are whole
    /// (2472-T01, ADR 4375).
    ///
    /// # Errors
    ///
    /// Where the bytes cannot be taken back. That is the default, because sinks that hand bytes
    /// on as they are written (standard output) have already given them away; the verb then
    /// fails as a whole rather than answer with a part under the name.
    fn discard(&self, name: &str) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            format!(
                "the part of {name} already written has been handed on and cannot be taken back"
            ),
        ))
    }

    /// Puts every output this pass opened in place, called once the verb that wrote them has
    /// answered without a refusal; sinks dropped without it are a pass that failed.
    ///
    /// Sinks that can stage an output — a file written beside its name and renamed onto it —
    /// publish here and discard on drop, so that a verb failing after its first byte leaves no
    /// part of a file under the name (ADR 3812). Sinks that cannot take a byte back (standard
    /// output, memory a test reads) have nothing to do, which is the default.
    ///
    /// # Errors
    ///
    /// Whatever putting an output in place costs.
    fn commit(&self) -> std::io::Result<()> {
        Ok(())
    }
}

/// One in-memory output's bytes, shared between the sink that hands it out and the writer.
type Buffer = Arc<Mutex<Vec<u8>>>;

/// Sinks that keep every output in memory, in the order they were opened.
#[derive(Debug, Default)]
pub struct MemorySinks {
    /// Each output's name and its bytes so far.
    outputs: Mutex<Vec<(String, Buffer)>>,
}

impl MemorySinks {
    /// Empty.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every output written, by name, in the order the outputs were opened.
    #[must_use]
    pub fn into_outputs(self) -> Vec<(String, Vec<u8>)> {
        self.outputs
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .into_iter()
            .map(|(name, bytes)| {
                let bytes = bytes
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                (name, bytes)
            })
            .collect()
    }
}

/// A writer into one of [`MemorySinks`]'s buffers.
#[derive(Debug)]
struct MemoryWriter {
    /// The buffer.
    bytes: Buffer,
}

impl Write for MemoryWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.bytes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sinks for MemorySinks {
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        self.outputs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((name.to_owned(), Arc::clone(&bytes)));
        Ok(Box::new(MemoryWriter { bytes }))
    }

    /// The output leaves the list, so [`MemorySinks::into_outputs`] answers only what is whole.
    fn discard(&self, name: &str) -> std::io::Result<()> {
        let mut outputs = self
            .outputs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = outputs.len();
        outputs.retain(|(held, _)| held != name);
        if outputs.len() == before {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{name} was not opened by this pass"),
            ));
        }
        Ok(())
    }
}

/// What the host decides about a document's assertions over its reader: how much of what the
/// document asserts — Table 22's bits, §12.8.2.2's certification — a run obeys, one [`Level`] per
/// operation.
///
/// **A level per operation, as in every window** (ADRs 1144, 6637). Table 22 states eight
/// positions with eight subjects, and a person who wants assembling refused has said nothing about
/// copying; `--restrictions` folds `pdf_model::restriction::read_levels`'s pairs onto one of these,
/// the list a window reads. **Total over [`Operation`]**, including the operations no verb here
/// performs, so that a list naming one is held rather than refused, and an operation added to the
/// enumeration fails to compile here until it has a level. `Level::Ask` is honoured by
/// [`Refusal::Unanswered`], because nothing here can put a question to anybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    extract: Level,
    annotate: Level,
    fill_in_form: Level,
    print: Level,
    print_faithfully: Level,
    modify: Level,
    assemble: Level,
    process: Level,
    hand_over_media: Level,
    save: Level,
    override_preference: Level,
    change_read_only: Level,
    switch_locked_layer: Level,
    break_certification: Level,
}

impl Policy {
    /// The same level for every operation — what a bare `--restrictions=on` sets.
    #[must_use]
    pub const fn uniform(level: Level) -> Self {
        Self {
            extract: level,
            annotate: level,
            fill_in_form: level,
            print: level,
            print_faithfully: level,
            modify: level,
            assemble: level,
            process: level,
            hand_over_media: level,
            save: level,
            override_preference: level,
            change_read_only: level,
            switch_locked_layer: level,
            break_certification: level,
        }
    }

    /// The level `operation` is held to.
    #[must_use]
    pub const fn level(self, operation: Operation) -> Level {
        match operation {
            Operation::Extract => self.extract,
            Operation::Annotate => self.annotate,
            Operation::FillInForm => self.fill_in_form,
            Operation::Print => self.print,
            Operation::PrintFaithfully => self.print_faithfully,
            Operation::Modify => self.modify,
            Operation::Assemble => self.assemble,
            Operation::Process => self.process,
            Operation::HandOverMedia => self.hand_over_media,
            Operation::Save => self.save,
            Operation::OverridePreference => self.override_preference,
            Operation::ChangeReadOnly => self.change_read_only,
            Operation::SwitchLockedLayer => self.switch_locked_layer,
            Operation::BreakCertification => self.break_certification,
        }
    }

    /// This policy with `operation` held to `level` and every other operation as it was.
    #[must_use]
    pub const fn with(mut self, operation: Operation, level: Level) -> Self {
        match operation {
            Operation::Extract => self.extract = level,
            Operation::Annotate => self.annotate = level,
            Operation::FillInForm => self.fill_in_form = level,
            Operation::Print => self.print = level,
            Operation::PrintFaithfully => self.print_faithfully = level,
            Operation::Modify => self.modify = level,
            Operation::Assemble => self.assemble = level,
            Operation::Process => self.process = level,
            Operation::HandOverMedia => self.hand_over_media = level,
            Operation::Save => self.save = level,
            Operation::OverridePreference => self.override_preference = level,
            Operation::ChangeReadOnly => self.change_read_only = level,
            Operation::SwitchLockedLayer => self.switch_locked_layer = level,
            Operation::BreakCertification => self.break_certification = level,
        }
        self
    }
}

impl Default for Policy {
    /// `Level::Off` for every operation: the program is the reader's, and `pdf_model` deliberately
    /// supplies no default of its own, so the choice is stated here where a batch tool makes it.
    fn default() -> Self {
        Self::uniform(Level::Off)
    }
}

/// What a caller supplies to have a derived file protected by §7.6.4's standard security handler.
///
/// **It is supplied, never carried over**, and that is a reading of the clause rather than a
/// simplification. Every object this crate hands the serializer is plaintext, because a
/// `Document` decrypts on load; re-encrypting a derivative therefore means writing a *new*
/// encryption dictionary, and at the one revision §7.6.4.1 does not deprecate — `/R` 6 — both
/// `/U` and `/O` hold only an Algorithm 2.B hash of their password. A program that opened a
/// document with one password can compute neither the other password nor a fresh entry for the
/// one it holds, so there is nothing to carry. The passwords and the permissions of a derived
/// file are the caller's statement about the derived file. ADR 1161.
///
/// The verbs that read it are the ones that write whole files: `split`, `merge`, `pages`,
/// `optimize` and `redact`. Where it is absent each keeps what it did before — a warning naming
/// §7.6 for the four that write anyway, and for `redact` a refusal, because a redaction whose
/// output is less protected than its input is a decision somebody has to make on purpose (ADR
/// 1162).
///
/// `archive` never reads it: ISO 19005 part 2 section 6.1.3 forbids an encrypted file, so a
/// conversion that encrypted its output would not conform.
#[derive(Debug)]
pub struct Protect {
    /// §7.6.4.1's user password. Empty is the default user password, which opens without a
    /// prompt and leaves [`Protect::access`] as the whole of what the file asserts.
    pub user_password: Secret,
    /// §7.6.4.1's owner password, whose holder gets "full (owner) access". Empty, it is the user
    /// password (`pdf_syntax::Protection::owner_password`).
    pub owner_password: Secret,
    /// Table 22's flags. [`Access::ALL`] is the default a caller should want: `CLAUDE.md`
    /// principle 3 makes a restriction the reader's to set, so nothing is withheld that the
    /// person asking did not withhold.
    pub access: Access,
    /// Table 21's `/EncryptMetadata`, whose own default is `true`.
    pub encrypt_metadata: bool,
}

impl Protect {
    /// A password on the document and nothing withheld from whoever supplies it.
    #[must_use]
    pub fn owner_only(owner_password: Secret) -> Self {
        Self {
            user_password: Secret::new(),
            owner_password,
            access: Access::ALL,
            encrypt_metadata: true,
        }
    }

    /// The password that opens the file with full access.
    pub(crate) fn opens_with(&self) -> &str {
        if self.owner_password.is_empty() {
            self.user_password.reveal()
        } else {
            self.owner_password.reveal()
        }
    }

    /// What the writer is told.
    pub(crate) fn stated(&self) -> pdf_syntax::Protection<'_> {
        pdf_syntax::Protection {
            user_password: self.user_password.reveal(),
            owner_password: self.owner_password.reveal(),
            access: self.access,
            encrypt_metadata: self.encrypt_metadata,
        }
    }

    /// Writes one finished assembly, encrypted where this is `Some` and in the clear where it is
    /// not.
    ///
    /// **An encrypted output is not byte-deterministic, and the clause is why.** §7.6.3.3
    /// requires "a 16-byte random number" in front of every string and stream, so two writes of
    /// one plan differ — RFC 0002 section 9's first layer is a property of the plaintext writer
    /// and this is the standard's own exception to it. The randomness is `SystemEntropy`, which
    /// is the one place in `apply` that reaches outside its arguments.
    pub(crate) fn write<W: Write>(
        protect: Option<&Self>,
        assembly: &pdf_syntax::Assembly<'_>,
        version: pdf_syntax::Version,
        options: pdf_syntax::Options,
        out: &mut W,
    ) -> Result<pdf_syntax::Written, pdf_syntax::SerializeError> {
        let Some(protect) = protect else {
            return pdf_syntax::serialize(assembly, version, options, out);
        };
        pdf_syntax::serialize_encrypted(
            assembly,
            version,
            options,
            &protect.stated(),
            &mut pdf_syntax::SystemEntropy,
            out,
        )
    }

    /// The sentence a verb reports where it wrote an unprotected derivative of a protected
    /// source.
    pub(crate) fn lost(what: &str) -> String {
        format!(
            "§7.6: the source is encrypted and {what} is not, because no passwords were supplied \
             to encrypt it with"
        )
    }
}

/// Explicit ceilings, the same family as the interpreter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// `pdf-syntax`'s parse limits.
    pub limits: Limits,
    /// The most pixels one rendered page may have. Page dimensions come from the document, so
    /// an unbounded scale multiplication is a memory-exhaustion vector; a page past this is
    /// refused by name rather than attempted.
    pub max_pixels: u64,
    /// How many nested content streams one page may enter — each form, glyph description, tiling
    /// cell, soft-mask group and appearance stream, once per placement — before it is refused by
    /// name; `None` for no allowance.
    ///
    /// A verb runs with no person watching a progress bar, and k forms each placing the next
    /// twice are 2^k placements in a few kilobytes that keep nothing, so no memory bound ends
    /// them (ADR 6109). The owner's `doc/questions/A2239` lets a host with no person to stop it
    /// state this allowance; the interactive viewer states none (ADR 1809). ADR 6709.
    pub form_entries: Option<u64>,
}

impl Default for Budget {
    /// [`Limits::DEFAULT`]; 2^28 pixels a page — a gibibyte of RGBA, enough for A4 at 1200 dpi
    /// (≈ 1.4 × 10^8 pixels); and [`pdf_model::content::HEADLESS_FORM_ENTRIES`] nested streams a
    /// page — each a stated choice a caller overrides.
    fn default() -> Self {
        Self {
            limits: Limits::DEFAULT,
            max_pixels: 1 << 28,
            form_entries: Some(pdf_model::content::HEADLESS_FORM_ENTRIES),
        }
    }
}

impl Budget {
    /// `view` with this budget's allowance of nested content streams stated on it, borrowed where
    /// it already states it.
    #[must_use]
    pub fn view_for<'a>(
        &self,
        view: &'a pdf_model::view::ViewState,
    ) -> std::borrow::Cow<'a, pdf_model::view::ViewState> {
        if view.form_entry_allowance() == self.form_entries {
            return std::borrow::Cow::Borrowed(view);
        }
        let mut stated = view.clone();
        stated.set_form_entry_allowance(self.form_entries);
        std::borrow::Cow::Owned(stated)
    }
}

/// What to do, as data: which verb, over which source, with which options.
#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// Pages to raster images — RFC 0002 section 6.4.
    Render(render::RenderPlan),
    /// The images a document embeds, as files — RFC 0002 section 6.3.
    Images(images::ImagesPlan),
    /// §7.11.4's embedded files, listed or extracted — RFC 0002 section 6.6.
    Attachments(attachments::AttachmentsPlan),
    /// One document into many — RFC 0002 section 6.1.
    Split(split::SplitPlan),
    /// Several documents into one — RFC 0002 section 6.2.
    Merge(merge::MergePlan),
    /// One document's pages deleted, inserted, moved and rotated — RFC 0002 section 6.2.
    Pages(pages::PagesPlan),
    /// One document rewritten smaller — RFC 0002 section 6.5.
    Optimize(optimize::OptimizePlan),
    /// The same with a loss a person chose: pages whose painting is what is large drawn as
    /// pictures (ADR 11056). Its own plan, so that no rewrite carries the loss by default.
    Smaller(Box<optimize::SmallerPlan>),
    /// What takes the room in a document, said and nothing written (ADR 11056).
    Weigh(weigh::WeighPlan),
    /// One document's `/Redact` annotations applied — ISO 32000-2 §12.5.6.23, `doc/questions/A64`.
    Redact(redact::RedactPlan),
    /// The same for the person who marked the places at a window: each place gets the colour it was
    /// marked with, and the new file is read again for what went (ADRs 11450 and 11452).
    BlackOut(redact::BlackOutPlan),
    /// One damaged document saved whole, and what was lost of it said (ADR 11220).
    Repair(repair::RepairPlan),
    /// One document written whole without what it still says of its past (ADR 11329).
    Clean(clean::CleanPlan),
    /// One document written whole under a password somebody chose, or without one (ADR 11370).
    Protect(protect::ProtectPlan),
    /// One document edited **in place**, by §7.5.6's incremental update: a page taken out, a
    /// document's pages carried in, or §14.3.3's entries set.
    ///
    /// The verb RFC 0003's file-system faces write through, and the reason it is not a flag on
    /// [`Plan::Pages`] is `CLAUDE.md`'s: what a person does to a document they already have open
    /// "is written back by §7.5.6's incremental update: the new objects and a new
    /// cross-reference section appended, never a rewrite of what was there". `pages` and `merge`
    /// write a new file; this appends to the one it read. [`update`] has the whole argument.
    Update(update::UpdatePlan),
}

impl Plan {
    /// Which source the plan reads first.
    ///
    /// Every verb but [`Plan::Merge`] reads exactly one, and a merge reads its first input's —
    /// [`Plan::sources`] is what a caller wanting all of them asks.
    #[must_use]
    pub fn source(&self) -> usize {
        match self {
            Self::Render(plan) => plan.source,
            Self::Images(plan) => plan.source,
            Self::Attachments(plan) => plan.source,
            Self::Split(plan) => plan.source,
            Self::Pages(plan) => plan.source,
            Self::Optimize(plan) => plan.source,
            Self::Smaller(plan) => plan.rewrite.source,
            Self::Weigh(plan) => plan.source,
            Self::Redact(plan) => plan.source,
            Self::BlackOut(plan) => plan.redaction.source,
            Self::Repair(plan) => plan.source,
            Self::Clean(plan) => plan.source,
            Self::Protect(plan) => plan.source,
            Self::Update(plan) => plan.source,
            Self::Merge(plan) => plan.inputs.first().map_or(0, |input| input.source),
        }
    }

    /// Every source the plan reads, ascending and without repeats.
    ///
    /// The order [`apply`] opens them in, and therefore the order they take in the
    /// serializer's `Assembly`; the plan's own input order decides which pages come first and
    /// is separate from this.
    #[must_use]
    pub fn sources(&self) -> Vec<usize> {
        match self {
            Self::Merge(plan) => {
                let mut sources: Vec<usize> =
                    plan.inputs.iter().map(|input| input.source).collect();
                sources.sort_unstable();
                sources.dedup();
                sources
            }
            // An insertion reads the document it edits *and* the one whose pages it carries,
            // so both are opened and the policy below is asked of both — the same shape a merge
            // has, for the same reason: Table 22's flags are one document's assertion over its
            // reader, and taking pages out of the second is as much an assembly as putting them
            // into the first.
            Self::Update(plan) => match plan.edit {
                update::Edit::InsertPages { from, .. } | update::Edit::ReplacePage { from, .. } => {
                    let mut sources = vec![plan.source, from];
                    sources.sort_unstable();
                    sources.dedup();
                    sources
                }
                update::Edit::DeletePage { .. }
                | update::Edit::SetInformation { .. }
                | update::Edit::SetInformationIn { .. } => {
                    vec![plan.source]
                }
            },
            other => vec![other.source()],
        }
    }

    /// Which of Table 22's operations the plan performs, if any.
    #[must_use]
    pub fn operation(&self) -> Option<Operation> {
        match self {
            Self::Render(_) => Some(Operation::Print),
            Self::Images(plan) if plan.list_only => None,
            // A check writes nothing and says what the file holds; the copy is a rewrite, as
            // `optimize`'s is.
            Self::Repair(plan) => plan.names.as_ref().map(|_| Operation::Assemble),
            // Sizes and names, as a listing gives them.
            Self::Weigh(_) => None,
            Self::Images(_) => Some(Operation::Extract),
            Self::Attachments(plan) => match plan.action {
                attachments::Action::List => None,
                attachments::Action::SaveAll { .. }
                | attachments::Action::Save { .. }
                | attachments::Action::SaveAt { .. } => Some(Operation::Extract),
                attachments::Action::Attach { .. }
                | attachments::Action::Remove { .. }
                | attachments::Action::RemoveAt { .. } => Some(Operation::Modify),
            },
            // Table 22's bit 11 names this operation in as many words — "[a]ssemble the
            // document (insert, rotate, or delete pages …)" — and a split is a file made of
            // pages the source stated. `pdf_model::restriction` has the reading.
            //
            // **A merge is the same operation and is asked of every source it reads.** The
            // bit's sentence names inserting pages first of all, which is what a merge does to
            // each input's pages; and §12.8.2.2's certification permits it for the reason
            // `restriction::certification_permits` records — Table 257 is about "changes to the
            // document", and a merge leaves every source's bytes where they were and writes a
            // different file beside them.
            //
            // **`pages` is the operation the bit's sentence describes word for word** — "insert,
            // rotate, or delete pages" — so it is the same answer and no separate reading.
            //
            // **And `optimize` is the same operation for the same sentence.** Table 22 bit 11
            // is "[a]ssemble the document (insert, rotate, or delete pages …)", and a
            // rewritten file is the document's own pages assembled into a new one: the same
            // pages, in the same order, stated more compactly. Nothing here is a Table 22
            // operation of its own — there is no bit for "make this smaller" — and answering
            // `None` would make the one verb whose whole output is a derived file the one verb
            // no policy is asked about.
            Self::Split(_)
            | Self::Merge(_)
            | Self::Pages(_)
            | Self::Optimize(_)
            | Self::Smaller(_)
            | Self::Clean(_) => Some(Operation::Assemble),
            // **Redaction is a content modification, and bit 4 is the residual it falls under.**
            // §12.5.6.23's second phase removes content — none of bits 6 (annotate), 9 (fill) or
            // 11 (assemble pages) — so it is Table 22's "[m]odify the contents of the document by
            // operations other than those controlled by bits 6, 9, and 11". Returning `Some`
            // here is what makes applying a redaction a policy a host is asked, once, rather
            // than a refusal hard-coded at the point of removal (ADR 1076's shape,
            // `doc/questions/A64`).
            //
            // **A password is changed by nobody but the owner** where the document says so:
            // §7.6.4.1 gives "the ability to change the document's passwords and access permissions"
            // to whoever opened it with the owner password, and no bit of Table 22 to anybody else.
            // Bit 4 is the nearest there is (ADR 11373).
            Self::Redact(_) | Self::BlackOut(_) | Self::Protect(_) => Some(Operation::Modify),
            // The same reading, applied in place: Table 22 bit 11 is "[a]ssemble the document
            // (insert, rotate, or delete pages …)", and two of this verb's three edits are the
            // first and the third of those words. The third edit writes §14.3.3's entries, which
            // is none of bits 6, 9 or 11 and is therefore bit 4's residual — "[m]odify the
            // contents of the document by operations other than those controlled by bits 6, 9,
            // and 11" — the same bit an embedded file falls under, for the same sentence
            // (ADR 0802).
            Self::Update(plan) => Some(match plan.edit {
                update::Edit::InsertPages { .. }
                | update::Edit::DeletePage { .. }
                | update::Edit::ReplacePage { .. } => Operation::Assemble,
                update::Edit::SetInformation { .. } | update::Edit::SetInformationIn { .. } => {
                    Operation::Modify
                }
            }),
        }
    }

    /// Which source the plan puts pages into, or takes them out of, as an update of that document
    /// itself (§7.5.6) rather than as another file written beside it.
    ///
    /// [`Self::operation`] answers *what* is done, and that is one operation for a split and for a
    /// page deleted in place, because Table 22 has one bit for both. A certification does not:
    /// Table 257 is about changes to the document that carries it, so the policy is asked about
    /// this source with [`consult_in_place`] and about every other with [`consult`] (ADR 9695).
    #[must_use]
    pub fn pages_edited_in(&self) -> Option<usize> {
        match self {
            Self::Update(plan) => match plan.edit {
                update::Edit::InsertPages { .. }
                | update::Edit::DeletePage { .. }
                | update::Edit::ReplacePage { .. } => Some(plan.source),
                // Asked of `Operation::Modify`, which is a change to the document already.
                update::Edit::SetInformation { .. } | update::Edit::SetInformationIn { .. } => None,
            },
            _ => None,
        }
    }
}

/// Why the whole operation produced nothing usable.
///
/// The source's index is `at` rather than `source` because `thiserror` reads a field of that
/// name as the error's cause. **A sentence counts the inputs from 1**, as it counts pages, so
/// that `input 2` is the second file a person named; the index stays the plan's own, from zero,
/// and [`Refusal::source`] hands it to a caller that knows the inputs by their names
/// (2397-C16).
///
/// Per-item refusals — one page the rasteriser would not draw, one image whose codec is
/// unavailable — are not this: they are [`Report::refused`], beside the outputs that were
/// written, so that a caller can tell "page 7 of 300 was refused" from "nothing happened".
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    /// The plan names a source the caller did not supply.
    #[error("the plan reads source {at}, and {count} were given")]
    NoSuchSource {
        /// The index asked for.
        at: usize,
        /// How many there are.
        count: usize,
    },
    /// The bytes are not a PDF this tree opens.
    #[error("input {}: does not open as a PDF ({error})", .at.saturating_add(1))]
    Unopenable {
        /// Which source.
        at: usize,
        /// `pdf-syntax`'s own sentence.
        error: SyntaxError,
    },
    /// §7.6.4.1: the document is encrypted and neither the empty password nor any supplied opens
    /// it.
    #[error("input {}: a password is required{}", .at.saturating_add(1), none_of(*.tried))]
    PasswordRequired {
        /// Which source.
        at: usize,
        /// How many passwords of a list were tried on it, where a list was given.
        tried: Option<usize>,
    },
    /// The page selection does not resolve against this document.
    #[error("input {}: {error}", .at.saturating_add(1))]
    Selection {
        /// Which source.
        at: usize,
        /// What the grammar could not find.
        error: range::ResolveError,
    },
    /// `--at-bookmarks` on a document whose §12.3.3 outline names no page at the stated depth.
    ///
    /// The same shape as [`Refusal::Selection`] and the same status: the request is well formed
    /// and the document is readable, but it does not hold what the plan asked for. §12.3.3 makes
    /// an outline optional — "\[a] PDF document **may** contain a document outline" — so most
    /// documents land here, and a verb that answered by writing one piece would have cut nowhere
    /// while saying it cut at the bookmarks.
    #[error(
        "input {}: no outline item at depth {depth} or shallower resolves to a page of this \
         document, so §12.3.3's outline says nowhere to cut",
        .at.saturating_add(1)
    )]
    NoBookmarks {
        /// Which source.
        at: usize,
        /// The depth the plan asked for, counting §12.3.3's top-level items as 1.
        depth: usize,
    },
    /// The output-name pattern cannot name what the plan produces — a usage error.
    #[error("{0}")]
    Pattern(String),
    /// The output could not be assembled at all: a ceiling one file cannot state, a page that
    /// is not an indirect object, a serializer refusal.
    #[error("{0}")]
    Assembly(String),
    /// The source states its structure only through this reader's recovery of a missing catalog
    /// or page tree, so this program declines to write a file restating it.
    ///
    /// The standard defines no such recovery: its Annex C.4 advises rebuilding a damaged
    /// cross-reference table, which is the table's reconstruction and not the tree's. **The
    /// archive verb reopens this refusal** where the caller authorised the loss
    /// `recovered-structure`, and writes the structure it recovered (ADR 2502); `optimize` and
    /// `redact` keep it, because they carry the producer's objects as they stand and rewrite
    /// none of them, where the archive verb already rewrites the catalog and the pages.
    ///
    /// Told apart from [`Refusal::Assembly`] because the two mean opposite things to a caller,
    /// and RFC 0002 section 4.4 draws the line: 2 is "the *file* defeated us" and 4 is "*we*
    /// declined … an unsupported construct hit on the path". This tree **opens** such a
    /// document, finds its pages and draws them — `pdf_model::Pages` looks for what Table 31
    /// describes, which is right for a reader — so nothing about it defeated anybody. What
    /// happens is that a *writer* declines: Table 15's `/Root` and Table 29's `/Pages` are each
    /// "( Required; shall be an indirect reference )", so a rewrite of a reconstruction would
    /// state a structure no producer wrote. That is exit 4's own sentence, and the message names
    /// the clause.
    #[error("{0}")]
    Reconstructed(String),
    /// The document holds no page, so a verb that keeps its pages has nothing to keep: its page
    /// tree counts pages the file does not hold, or counts none.
    ///
    /// Exit 4, as [`Refusal::Reconstructed`] is.
    #[error("{sentence}")]
    HoldsNoPage {
        /// Which of the two it is, as a person is told it.
        sentence: String,
        /// How many pages the file states, where it states any: none of them was found.
        stated: Option<usize>,
        /// Whether its page tree was read, so that it is the file that says it has no page.
        list_read: bool,
    },
    /// `refusal`, of a document whose caller asked for an envelope in its place (`doc/adr/10022`),
    /// and why there is none. It is about the same source and has the same status.
    #[error("{refusal}. No envelope was written in its place: {why}")]
    NoEnvelope {
        /// The document's own refusal.
        refusal: Box<Refusal>,
        /// Why the envelope could not be had.
        why: String,
    },
    /// `optimize --linearize` was given a document the Annex F writer cannot lay out — a page that
    /// is not an indirect object its page tree names — and it says which by clause.
    ///
    /// Exit 4 rather than 2, for [`Refusal::Reconstructed`]'s reason: the request is well formed
    /// and the document readable, and it is this program's writer that declines by name rather
    /// than writing a file that states a layout it does not have (ADR 1293).
    #[error("{0}")]
    Linearization(String),
    /// A size was asked for, and the most this program offers to lose does not reach it (ADR
    /// 11143). Nothing is written.
    #[error("{}", smaller::at_most::none_fits(*most, tried))]
    NoneFits {
        /// The most bytes the file was to have.
        most: u64,
        /// What was tried, and what each came to.
        tried: Vec<smaller::at_most::Tried>,
    },
    /// A merge names one page twice, and Table 31 gives a page one `/Parent`.
    #[error(
        "input {}: page {page} would be in the merged document twice, and Table 31 makes a \
         page's /Parent \"the page tree node that is the immediate parent of this page object\"",
        .at.saturating_add(1)
    )]
    PageTwice {
        /// Which source.
        at: usize,
        /// The page, counted from 1.
        page: usize,
    },
    /// §12.7.4.2: two sources state one fully qualified field name with different contents.
    ///
    /// > In addition, actual field dictionaries with the same fully qualified field name shall
    /// > have the same field type ( FT ), value ( V ), and default value ( DV ).
    ///
    /// A merged document holding both would break that `shall`, and renaming one would change
    /// what §12.7.6.2's submit-form action exports — a change to the document's meaning that is
    /// invisible on the page. So the merge is refused by name instead.
    #[error(
        "§12.7.4.2: these fully qualified field names are stated by two sources with a different \
         /FT, /V or /DV, and one document may not hold both: {fields}"
    )]
    FieldCollision {
        /// Every colliding name, with the sources that state it, joined by `; `.
        fields: String,
    },
    /// Two sources state one §14.7 key the derived document cannot hold both values of.
    ///
    /// Table 354's `/RoleMap` and `/ClassMap` are maps over a namespace two documents can both
    /// use, and Table 355 makes a structure element's `/ID` "unique among all elements in the
    /// document's structure hierarchy". Where the sources agree the entry is carried once;
    /// where they disagree the derived document would have to state two values for one key,
    /// which is §12.7.4.2's shape and gets §12.7.4.2's answer (ADR 0821 section 2, ADR 0834).
    #[error("{clause}, and these keys are stated with different values by two sources: {keys}")]
    StructureConflict {
        /// Which clause forbids the document that would have to be written.
        clause: &'static str,
        /// Every colliding key, with the sources that state it, joined by `; `.
        keys: String,
    },
    /// Under `Level::On`, the document withholds the operation.
    #[error("this document restricts {operation}: {reasons}, and --restrictions is on")]
    Restricted {
        /// What was declined.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
    /// Under `Level::Ask`, the document withholds the operation and the caller had nobody to ask.
    ///
    /// A pipe has nobody to put the question to, and going ahead on an unanswered question would
    /// be `Level::Off` under another name; not going ahead is what a closed dialogue means
    /// everywhere else. Its own variant rather than [`Refusal::Restricted`] so that a caller can
    /// tell "refused by policy" from "a question went unanswered" without parsing the sentence.
    ///
    /// **A caller that *has* somebody to ask asks first** — [`consult`], the round trip ADR 0874
    /// added — and reaches this only where there is no terminal, no dialogue and no message box.
    #[error(
        "this document restricts {operation}: {reasons}; the restriction level is ask and there \
         was nobody to ask, so it was not done"
    )]
    Unanswered {
        /// What was declined.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
    /// Under `Level::Ask`, somebody *was* asked and said no.
    ///
    /// Its own variant rather than [`Refusal::Restricted`], and the distinction is the person:
    /// `Restricted` is this program obeying the document at `Level::On`, and this is a reader
    /// deciding. A sentence saying "--restrictions is on" for an answered question would be a
    /// statement about a level nobody chose (ADR 0874).
    #[error("this document restricts {operation}: {reasons}, and the question was answered no")]
    Declined {
        /// What was declined.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
    /// §7.7.3.3: `--rotate` was given an angle that is not a multiple of 90.
    ///
    /// > The value shall be a multiple of 90.
    ///
    /// A usage error rather than a rounding: the caller asked for a page state the clause has
    /// no way to write, and guessing which quarter turn was meant would be this program
    /// deciding what a document says.
    #[error("§7.7.3.3 makes /Rotate \"a multiple of 90\", and {degrees} is not one")]
    Rotation {
        /// The angle asked for.
        degrees: i64,
    },
    /// A `pages` edit names a position the running page list does not have.
    #[error(
        "input {}: no position {position}; the page list has {count} page(s), so the \
             positions are 1 to {count} and one past the end appends",
        .at.saturating_add(1)
    )]
    Position {
        /// Which source.
        at: usize,
        /// The position asked for, counted from 1.
        position: usize,
        /// How long the list was.
        count: usize,
    },
    /// §12.7.4.2: `--insert` would put a page carrying a widget annotation into the document
    /// twice.
    ///
    /// > In addition, actual field dictionaries with the same fully qualified field name shall
    /// > have the same field type ( FT ), value ( V ), and default value ( DV ).
    ///
    /// A widget is a field's representation on a page. Duplicating one is either a second field
    /// under a name the clause governs — a field this program would have invented — or a second
    /// representation of the same field, which needs an entry in that field's own `/Kids`. Both
    /// are a form edited rather than a page duplicated, so the operation is declined by name.
    #[error(
        "input {}: page {page} carries a widget annotation, and §12.7.4.2 makes a field's \
         fully qualified name its identity; duplicating the page would either invent a second \
         field under that name or need an entry written into the field's own /Kids, and this \
         verb does neither",
        .at.saturating_add(1)
    )]
    DuplicateWidget {
        /// Which source.
        at: usize,
        /// The page, counted from 1.
        page: usize,
    },
    /// `--to-page` names a page the document does not have.
    #[error("input {}: no page {page}; the document has {count}", .at.saturating_add(1))]
    NoSuchPage {
        /// Which source.
        at: usize,
        /// The page asked for, counted from 1.
        page: usize,
        /// How many the document has.
        count: usize,
    },
    /// No embedded file has the name asked for.
    #[error("input {}: no embedded file is named {name:?}", .at.saturating_add(1))]
    NoSuchAttachment {
        /// Which source.
        at: usize,
        /// The name asked for.
        name: String,
    },
    /// The document already files an embedded file under the name to be attached.
    ///
    /// §7.9.6's keys "shall not overlap", so a second entry under one key would be a tree the
    /// clause forbids; and quietly replacing the file the document had would be a deletion
    /// nobody asked for.
    #[error("input {}: an embedded file is already named {name:?}", .at.saturating_add(1))]
    AttachmentExists {
        /// Which source.
        at: usize,
        /// The name.
        name: String,
    },
    /// The embedded file asked to be removed is not filed by §7.7.4's tree, whose entries are
    /// what a removal takes out, and the tree's entry that shares its name is a different file.
    #[error(
        "input {}: {name:?} is carried by {home} and not by the EmbeddedFiles tree, and only \
         a tree entry is removed",
        .at.saturating_add(1)
    )]
    NotInTheTree {
        /// Which source.
        at: usize,
        /// The file's name.
        name: String,
        /// Where the document does carry it.
        home: String,
    },
    /// §7.5.6's update cannot be appended to this document, for a reason the writer names.
    #[error("input {}: {error}", .at.saturating_add(1))]
    Update {
        /// Which source.
        at: usize,
        /// The writer's own sentence.
        error: pdf_syntax::write::UpdateError,
    },

    /// A sink could not be opened or written, or declined the name (see [`Sinks::open`]).
    #[error("{name}: {error}")]
    Sink {
        /// The output being written.
        name: String,
        /// The sink's own error.
        error: std::io::Error,
    },

    /// Not one thread could be started to draw the pages on (`pdf_model::own_threads`).
    #[error("no thread could be started to draw the pages on: {0}")]
    Threads(std::io::Error),
}

/// An entry of §14.3.3 that cannot be stated is a plan that cannot be carried out, and a packet that
/// could not be begun is an output that could not be put together.
impl From<pdf_model::metadata::stating::StatingError> for Refusal {
    fn from(error: pdf_model::metadata::stating::StatingError) -> Self {
        use pdf_model::metadata::stating::StatingError;
        match error {
            StatingError::FreshPacket(_) => Self::Assembly(error.to_string()),
            _ => Self::Pattern(error.to_string()),
        }
    }
}

/// What a refusal says of the list of passwords that was tried, where there was one.
fn none_of(tried: Option<usize>) -> String {
    match tried {
        Some(1) => ", and the one in the list does not open it".to_owned(),
        Some(tried) => format!(", and none of the {tried} in the list opens it"),
        None => String::new(),
    }
}

/// Why a source did not open, as the report names it: [`Refusal::PasswordRequired`] and the
/// members of [`Refusal::Unopenable`] a caller acts on differently.
///
/// The status is RFC 0002 section 4.4's 2 — the file, not this program, stopped the run, which
/// is ADR 0852 section 4's reading — and 8 for a password (ADR 11065); this is the name beside it,
/// so that a batch counts "nine wanted a certificate" without reading the sentence standard error
/// carries (ADR 6269).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unopened {
    /// ISO 32000-2 §7.6.4.1: neither the empty user password nor any supplied opens it.
    PasswordRequired,
    /// ISO 32000-2 §7.6.5.1: the document is encrypted to recipients and no certificate was
    /// supplied that is one of them.
    CertificateRequired,
    /// ISO 32000-2 §7.6.5: a recipient key was supplied and cannot be used.
    CertificateUnusable,
    /// The encryption dictionary names a security handler or a method this tree does not open.
    EncryptionNotImplemented,
    /// ISO 32000-2 §7.5.2: no `%PDF-` header where a reader looks for one, so the bytes are not a
    /// PDF file.
    NotAPdf,
    /// ISO 32000-2 §7.5.4: no cross-reference table could be read or rebuilt, so no object of the
    /// document can be found.
    NoCrossReference,
    /// A resource limit was reached before the document opened (`pdf_syntax::Limits`).
    OverBudget,
    /// Any other malformation past what the reader repairs: `pdf-syntax`'s sentence says which.
    Malformed,
}

impl Unopened {
    /// The cause `pdf-syntax` gave, named. `SyntaxError` is `#[non_exhaustive]`, so a variant it
    /// gains later is [`Unopened::Malformed`] until it is given a name of its own here.
    fn of(error: &SyntaxError) -> Self {
        match error {
            SyntaxError::PasswordRequired => Self::PasswordRequired,
            SyntaxError::RecipientRequired => Self::CertificateRequired,
            SyntaxError::RecipientKey { .. } => Self::CertificateUnusable,
            SyntaxError::UnsupportedEncryption { .. } => Self::EncryptionNotImplemented,
            SyntaxError::NoHeader { .. } => Self::NotAPdf,
            SyntaxError::NoCrossReferences { .. } => Self::NoCrossReference,
            SyntaxError::LimitExceeded { .. } => Self::OverBudget,
            _ => Self::Malformed,
        }
    }

    /// The report's name for this cause, in the kebab case the archive report's rows use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::PasswordRequired => "password-required",
            Self::CertificateRequired => "certificate-required",
            Self::CertificateUnusable => "certificate-unusable",
            Self::EncryptionNotImplemented => "encryption-not-implemented",
            Self::NotAPdf => "not-a-pdf",
            Self::NoCrossReference => "no-cross-reference",
            Self::OverBudget => "over-budget",
            Self::Malformed => "malformed",
        }
    }
}

impl Refusal {
    /// Which of the plan's sources this refusal is about, counted from zero as the plan counts
    /// them, where it is about one: so that a caller which knows the sources by their names —
    /// the command line's positionals — can name the file rather than leave a person to count.
    #[must_use]
    pub fn source(&self) -> Option<usize> {
        match self {
            Self::Unopenable { at, .. }
            | Self::PasswordRequired { at, .. }
            | Self::Selection { at, .. }
            | Self::NoBookmarks { at, .. }
            | Self::PageTwice { at, .. }
            | Self::Position { at, .. }
            | Self::DuplicateWidget { at, .. }
            | Self::NoSuchPage { at, .. }
            | Self::NoSuchAttachment { at, .. }
            | Self::AttachmentExists { at, .. }
            | Self::NotInTheTree { at, .. }
            | Self::Update { at, .. } => Some(*at),
            Self::NoEnvelope { refusal, .. } => refusal.source(),
            _ => None,
        }
    }

    /// Which source did not open and why, by name, where this refusal is that a source did not
    /// open at all — the one family of RFC 0002 section 4.4's statuses a batch has to sort by
    /// cause, because each cause has a different remedy (ADR 6269).
    #[must_use]
    pub fn unopened(&self) -> Option<(usize, Unopened)> {
        match self {
            Self::PasswordRequired { at, .. } => Some((*at, Unopened::PasswordRequired)),
            Self::Unopenable { at, error } => Some((*at, Unopened::of(error))),
            Self::NoEnvelope { refusal, .. } => refusal.unopened(),
            _ => None,
        }
    }

    /// RFC 0002 section 4.4's exit status for this refusal.
    #[must_use]
    pub fn exit(&self) -> Exit {
        match self {
            // A pattern that cannot name the outputs, an angle §7.7.3.3 cannot state, a
            // position the page list does not have: three ways of writing an argument wrong.
            Self::Pattern(_) | Self::Rotation { .. } | Self::Position { .. } => Exit::Usage,
            // Both are this program declining a well-formed request by name: a policy, or a
            // document whose cross-reference table it will not chain an update to.
            //
            // §12.7.4.2's field collision is here too, and it is the clearest case of the
            // status's meaning: the request is well formed, the sources are readable, and this
            // program declines to write a document the clause forbids.
            Self::Restricted { .. }
            | Self::Unanswered { .. }
            | Self::Declined { .. }
            | Self::Update { .. }
            | Self::FieldCollision { .. }
            | Self::StructureConflict { .. }
            | Self::DuplicateWidget { .. }
            | Self::Reconstructed(_)
            | Self::HoldsNoPage { .. }
            | Self::Linearization(_) => Exit::Refused,
            Self::NoSuchSource { .. }
            | Self::Unopenable { .. }
            | Self::Selection { .. }
            | Self::NoBookmarks { .. }
            | Self::NoSuchPage { .. }
            | Self::NoSuchAttachment { .. }
            | Self::AttachmentExists { .. }
            | Self::NotInTheTree { .. }
            | Self::Assembly(_)
            | Self::PageTwice { .. } => Exit::Error,
            Self::PasswordRequired { .. } => Exit::PasswordNeeded,
            Self::NoneFits { .. } => Exit::NoneFits,
            // The sinks' two refusals are told by their kind (`Sinks::open`, ADR 4047): a name
            // that already holds a file this run may not replace is declined by name, and a name
            // that is an input is the command line's mistake. Any other failure to write is the
            // machine's, which RFC 0002 section 4.4 counts with the file's.
            Self::Sink { error, .. } => match error.kind() {
                std::io::ErrorKind::AlreadyExists => Exit::Refused,
                std::io::ErrorKind::InvalidInput => Exit::Usage,
                _ => Exit::Error,
            },
            Self::NoEnvelope { refusal, .. } => refusal.exit(),
            // Not a thread to draw on is this program unable to run, whatever the document.
            Self::Threads(_) => Exit::CouldNotRun,
        }
    }
}

/// RFC 0002 section 4.4's exit statuses.
///
/// qpdf's are the prior art (0 clean, 2 error, 3 warnings, never 1 because wrappers use it),
/// and 4 is this project's own: **refused by name** — the operation is well-formed but this
/// program declines it, either by policy or because an unsupported construct was hit on the
/// path (trap 5: unsupported input stays loud). 2 means the *file* defeated us, 4 means *we*
/// declined, and a caller can tell them apart without parsing stderr.
///
/// 7 and 8 tell apart three things 2 used to stand for (ADR 11065): a file that is not there and
/// a password that is wanted are the caller's to put right, and neither says anything of a
/// document. 9 is kept for a check whose answer is that a file is not what it claims to be.
///
/// 5 and 6 are the owner's (`doc/questions/A1412`, ADR 4048). 5 is 4 with files on disk, because
/// a caller that cleans up after a refusal must know whether there is anything to clean up; 6 is
/// this program unable to run at all — no confined worker, a broker that stopped, no thread — so
/// a batch halts on a broken installation instead of setting aside, as defeated by 2, the
/// healthy documents it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Success, no warnings.
    Success,
    /// The shell's and argument parsing's, never a transform's.
    Usage,
    /// The operation did not produce usable output; the message says why.
    Error,
    /// Output written, recoverable malformations or the losses the output embodies reported.
    Warnings,
    /// Refused by name, and nothing written.
    Refused,
    /// Refused by name in part, and some outputs written.
    Partial,
    /// This program could not run: the installation or the machine failed, not the document.
    CouldNotRun,
    /// A file the caller names is not there, or cannot be read.
    Unreadable,
    /// §7.6.4.1: the document needs a password, and none that was given opens it.
    PasswordNeeded,
    /// No loss this program offers makes the file as small as was asked (ADR 11143).
    NoneFits,
}

impl Exit {
    /// The process exit code.
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Usage => 1,
            Self::Error => 2,
            Self::Warnings => 3,
            Self::Refused => 4,
            Self::Partial => 5,
            Self::CouldNotRun => 6,
            Self::Unreadable => 7,
            Self::PasswordNeeded => 8,
            // 9 is ADR 11065's for a check that found the file is not what it claims to be.
            Self::NoneFits => 10,
        }
    }
}

/// What was done: every output, every inventory entry, every warning, every refusal.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// The files written, in output order.
    pub outputs: Vec<Output>,
    /// The inventory, for a plan that lists rather than writes.
    pub listed: Vec<Listed>,
    /// Recoverable trouble: output written, but this was met on the way.
    pub warnings: Vec<Warning>,
    /// Items this program declined, by name. Non-empty means [`Exit::Refused`], or
    /// [`Exit::Partial`] where [`Self::outputs`] is not empty.
    pub refused: Vec<Declined>,
    /// Per-page departures from a clause's full semantics: what was done, and what was
    /// deliberately not.
    ///
    /// **The redaction rider's home** (`doc/questions/A64`), parallel to a `Warning` but not
    /// one: a warning is recoverable trouble met on the way, and a departure is a *choice* the
    /// output embodies — §12.5.6.23's content was removed and Table 195's `/IC` fill or
    /// `/OverlayText` was not composed, because composing it is authoring a mark the document
    /// did not hold (A65's provenance fence; the producer's `/RO` form is drawn, ADR 2868). It survives into RFC 0002 section 4.5's JSON so a caller reads
    /// exactly which of the clause's semantics the file does and does not carry.
    pub departures: Vec<Departure>,
    /// What a person at a window is told of a removal, where [`Plan::BlackOut`] was asked for.
    pub redaction: Option<redact::Account>,
    /// External programs this plan needs run, which [`apply`] will not run itself.
    ///
    /// **`doc/questions/A54`'s whole shape.** A configured remedy whose answer is an external
    /// program does not make `apply` spawn one: `apply` returns the invocation as data — the
    /// program, the arguments, the input bytes, the expected media type and the bounds — and the
    /// caller executes it through [`executor::execute`], the one module in this tree that starts a
    /// process, then applies again with the results in the plan. So the seam keeps RFC 0002
    /// section 5's *no filesystem, no clock, no environment*, and a conversion whose tool output
    /// is recorded is deterministic by construction (its section 9).
    ///
    /// Empty for every plan that names no tool, which is every plan until an operator's
    /// configuration does.
    pub requested: Vec<tool::ToolRequest>,
    /// What became of the PDF/UA claim of each document a writer wrote from, one entry per output
    /// whose source claimed a part of ISO 14289.
    ///
    /// **Asked once per write, in one place** (`pdf_model::pdfua`, ADR 4346): a writer states what
    /// it did that it cannot show keeps the part, and the output either keeps the identification
    /// or loses it with the loss named here. There is no third entry, so no output of this crate
    /// claims a part it was not shown to keep (`doc/todo/81`).
    pub accessibility: Vec<Accessibility>,
}

/// One output's settlement of its source's PDF/UA claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessibility {
    /// Which source.
    pub source: usize,
    /// The output it concerns, by the name the sink was opened with.
    pub output: String,
    /// What became of the claim.
    pub settlement: pdf_model::pdfua::Settlement,
}

impl Report {
    /// Records `settlement` for `output`, where the source claimed anything.
    pub fn settled(
        &mut self,
        source: usize,
        output: &str,
        settlement: pdf_model::pdfua::Settlement,
    ) {
        if matches!(settlement, pdf_model::pdfua::Settlement::Unclaimed) {
            return;
        }
        self.accessibility.push(Accessibility {
            source,
            output: output.to_owned(),
            settlement,
        });
    }
}

/// One file written.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// The name the sink was opened with.
    pub name: String,
    /// How many bytes were written.
    pub bytes: u64,
    /// Whether a `%l` or `%t` in the name had a byte replaced by sanitisation.
    pub sanitised: bool,
    /// What it was derived from.
    pub origin: Origin,
}

/// Where an output came from.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// A rendered page.
    Page {
        /// Which source.
        source: usize,
        /// The page, counted from 1.
        page: usize,
        /// Its §12.4.2 label, where the document states one.
        label: Option<String>,
        /// The raster's width in pixels.
        width: u32,
        /// Its height.
        height: u32,
        /// The sub-pixel strip of that raster the page does not reach, on each axis.
        ///
        /// Where the renderer put the page inside the pixels it wrote. A caller comparing this
        /// raster with one of a differently shaped page — the same page turned a quarter turn is
        /// the case that forced this — needs it to know which edge the leftover fraction is on;
        /// see [`render::Overrun`].
        overrun: render::Overrun,
    },
    /// An image: an `XObject`, or §8.9.7's inline image.
    Image {
        /// Which source.
        source: usize,
        /// The first selected page it is placed on, counted from 1.
        page: usize,
        /// The object it is, where it is an indirect object.
        object: Option<String>,
        /// Whether it was written into the content stream itself (§8.9.7).
        inline: bool,
        /// Which file form it was written in — decoded PNG, or the codec's own stream.
        file: images::ImageFile,
        /// Its width in samples.
        width: u32,
        /// Its height.
        height: u32,
    },
    /// A §7.11.4 embedded file.
    Attachment {
        /// Which source.
        source: usize,
        /// The name the document files it under.
        name: String,
    },
    /// A new document assembled out of a source's pages — `split`'s output.
    Piece {
        /// Which source.
        source: usize,
        /// The first source page it holds, counted from 1.
        first_page: usize,
        /// How many pages it holds.
        pages: usize,
        /// The first page's §12.4.2 label, where the document states one.
        label: Option<String>,
        /// How many indirect objects the piece was written with.
        objects: u32,
    },
    /// One document assembled out of several sources' pages — `merge`'s output.
    Merged {
        /// The sources it drew pages from, in input order.
        sources: Vec<usize>,
        /// How many pages it holds.
        pages: usize,
        /// How many indirect objects it was written with.
        objects: u32,
    },
    /// One document's own pages, edited — `pages`'s output.
    Edited {
        /// Which source.
        source: usize,
        /// How many pages the output holds.
        pages: usize,
        /// How many indirect objects it was written with.
        objects: u32,
    },
    /// One document rewritten smaller — `optimize`'s output.
    Optimized {
        /// Which source.
        source: usize,
        /// How many pages it holds, which is how many the source held.
        pages: usize,
        /// What each pass changed.
        savings: optimize::Savings,
        /// Every page whose painting is what is large, and what became of it, where the plan
        /// asked for them to be drawn.
        heavy: Vec<smaller::HeavyPage>,
        /// Every picture and what became of it, where the plan allowed one to lose something.
        pictures: Vec<smaller::dots::PictureDone>,
        /// What shortening the numbers of the paths came to, where the plan asked for it.
        paths: Option<Box<smaller::shorten::Shortened>>,
        /// What was tried to make the file fit, the last being what was written, where the plan
        /// asked for a size.
        tried: Vec<smaller::at_most::Tried>,
    },
    /// The source document with §7.5.6's update appended, its page list or its §14.3.3 entries
    /// edited in place — `update`'s output.
    Amended {
        /// Which source.
        source: usize,
        /// How many pages the document holds after the edit.
        pages: usize,
        /// What the edit was, in a sentence.
        edit: String,
    },
    /// One document with its `/Redact` annotations applied — `redact`'s output.
    ///
    /// ISO 32000-2 §12.5.6.23, `doc/questions/A64`. The counts are the summary parallel to
    /// [`Origin::Optimized`]'s [`optimize::Savings`]: how many annotations were applied and how
    /// many glyphs, painted paths and images the removal reached. The per-page departure — content removed, an overlay not
    /// drawn — is [`Report::departures`], because it exists for a page whose output carries no
    /// distinct origin of its own.
    Redacted {
        /// Which source.
        source: usize,
        /// How many pages the output holds, which is how many the source held.
        pages: usize,
        /// How many `/Redact` annotations were applied across the document.
        annotations: usize,
        /// How many glyphs the removal deleted from the content streams.
        glyphs: usize,
        /// How many image `XObject`s had samples destroyed within the region (§12.5.6.23).
        images: usize,
        /// How many painted paths (§8.5) were cut to the region's complement, their marks under
        /// the region removed from the content stream rather than covered.
        paths: usize,
    },
    /// One damaged document saved whole — `repair`'s output. What was mended and lost is
    /// [`Listed::Repair`]'s, which exists for a file only checked too.
    Repaired {
        /// Which source.
        source: usize,
        /// How many pages it holds.
        pages: usize,
        /// How many indirect objects it was written with.
        objects: u32,
    },
    /// One document without its past — `clean`'s output.
    Cleaned {
        /// Which source.
        source: usize,
        /// How many pages it holds.
        pages: usize,
        /// What went, what the copy still says, and both sizes.
        account: Box<clean::Cleaned>,
    },
    /// One document under a new password, for certain people or under neither — `protect`'s output,
    /// opened again.
    Protected {
        /// Which source.
        source: usize,
        /// How many pages it holds.
        pages: usize,
        /// Who can open it.
        opens_for: protect::OpensFor,
    },
    /// One document converted to a part and level of ISO 19005 — `archive`'s output.
    ///
    /// What was *done* to it is `pdf_archive_convert::Converted::conversion`, which is a report rather than
    /// an origin: it exists for a refused conversion too, and no output would carry it.
    Archived {
        /// Which source.
        source: usize,
        /// The target it was converted to, as `pdf_archive::Target` spells it.
        target: String,
        /// How many pages it holds, which is how many the source held.
        pages: usize,
        /// How many of the target's requirements were reached by changing the document.
        changed: usize,
    },
    /// The source document with §7.5.6's incremental update appended: its own bytes, byte for
    /// byte, and then what was added.
    Updated {
        /// Which source.
        source: usize,
        /// The name the new embedded file is filed under.
        attached: String,
    },
}

/// One inventory entry, for a listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// An image `XObject` a selected page places.
    Image(images::ImageEntry),
    /// A §7.11.4 embedded file.
    Attachment(attachments::AttachmentEntry),
    /// What takes the room in the document.
    Weighing(weigh::Weighing),
    /// What is wrong with the document, and what became of each page.
    Repair(Box<repair::Account>),
}

/// Something met on the way that did not stop the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// Which source.
    pub source: usize,
    /// The page it concerns, counted from 1, where it concerns one.
    pub page: Option<usize>,
    /// What it was, in the reporting layer's own words.
    pub detail: String,
}

/// A deliberate departure from a clause's full semantics that the output embodies.
///
/// Not a [`Warning`] and not a [`Declined`]: the operation succeeded, and this says a part of
/// the clause it implements was, by a documented choice, not carried into the result — the
/// redaction whose content was removed but whose Table 195 `/IC` fill or `/OverlayText` was not
/// composed (§12.5.6.23, `doc/questions/A64`, A65's provenance fence, ADR 2868).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// Which source.
    pub source: usize,
    /// The page it concerns, counted from 1, where it concerns one.
    pub page: Option<usize>,
    /// What was departed from, and why, in the reporting layer's own words.
    pub detail: String,
}

/// One item this program declined, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declined {
    /// Which source.
    pub source: usize,
    /// The page it concerns, counted from 1, where it concerns one.
    pub page: Option<usize>,
    /// What was declined.
    pub subject: String,
    /// Why.
    pub detail: String,
}

impl Report {
    /// RFC 0002 section 4.4's exit status: 5 if anything was refused and something written, 4 if
    /// anything was refused and nothing written, else 3 if anything was warned about — which
    /// `strict` turns into 2 and `quiet_warnings` into 0 — else 0.
    #[must_use]
    pub fn exit(&self, strict: bool, quiet_warnings: bool) -> Exit {
        if !self.refused.is_empty() {
            if self.outputs.is_empty() {
                Exit::Refused
            } else {
                Exit::Partial
            }
        } else if self.warnings.is_empty() || quiet_warnings {
            Exit::Success
        } else if strict {
            Exit::Error
        } else {
            Exit::Warnings
        }
    }

    /// The report as RFC 0002 section 4.5's JSON, its `archive` field `null`.
    #[must_use]
    pub fn to_json(&self) -> Value {
        self.to_json_beside(Value::Null)
    }

    /// The report as RFC 0002 section 4.5's JSON, with `archive` as that field's value.
    ///
    /// The field is a shape of the output a caller reads, not a part of this seam: the converter,
    /// which reports through its own type, writes its conversion there, and every other verb
    /// writes `null` through [`Report::to_json`] (ADR 5725).
    #[must_use]
    pub fn to_json_beside(&self, archive: Value) -> Value {
        Value::Object(self.json_fields(archive))
    }

    /// RFC 0002 section 4.5's JSON for a run that ended in a failure instead of a report: every
    /// field of an empty report, so a reader of one reads the other, and `error` with the status
    /// and the sentence standard error carries (2397-C07).
    ///
    /// `unopened` is [`Refusal::unopened`]'s answer where the failure is one: `error.unopened`
    /// then names the source and the cause, and is `null` for every other failure (ADR 6269).
    #[must_use]
    pub fn failure_to_json(exit: Exit, detail: &str, unopened: Option<(usize, Unopened)>) -> Value {
        let mut fields = Self::default().json_fields(Value::Null);
        let unopened = unopened.map_or(Value::Null, |(source, cause)| {
            Value::Object(vec![
                ("source".to_owned(), Value::count(source)),
                ("because".to_owned(), Value::text(cause.name())),
            ])
        });
        fields.push((
            "error".to_owned(),
            Value::Object(vec![
                ("status".to_owned(), Value::count(usize::from(exit.code()))),
                ("detail".to_owned(), Value::text(detail)),
                ("unopened".to_owned(), unopened),
            ]),
        ));
        Value::Object(fields)
    }

    /// The report's fields, in RFC 0002 section 4.5's order.
    fn json_fields(&self, archive: Value) -> Vec<(String, Value)> {
        vec![
            (
                "outputs".to_owned(),
                Value::Array(self.outputs.iter().map(Output::to_json).collect()),
            ),
            (
                "listed".to_owned(),
                Value::Array(self.listed.iter().map(Listed::to_json).collect()),
            ),
            (
                "warnings".to_owned(),
                Value::Array(
                    self.warnings
                        .iter()
                        .map(|warning| {
                            Value::Object(vec![
                                ("source".to_owned(), Value::count(warning.source)),
                                ("page".to_owned(), Value::optional_count(warning.page)),
                                ("detail".to_owned(), Value::text(warning.detail.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("archive".to_owned(), archive),
            (
                "refused".to_owned(),
                Value::Array(
                    self.refused
                        .iter()
                        .map(|declined| {
                            Value::Object(vec![
                                ("source".to_owned(), Value::count(declined.source)),
                                ("page".to_owned(), Value::optional_count(declined.page)),
                                ("subject".to_owned(), Value::text(declined.subject.clone())),
                                ("detail".to_owned(), Value::text(declined.detail.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "accessibility".to_owned(),
                Value::Array(
                    self.accessibility
                        .iter()
                        .map(|settled| {
                            let (state, claim) = match &settled.settlement {
                                pdf_model::pdfua::Settlement::Unclaimed => ("unclaimed", None),
                                pdf_model::pdfua::Settlement::Kept(claim) => ("kept", Some(claim)),
                                pdf_model::pdfua::Settlement::Removed { claim, .. } => {
                                    ("removed", Some(claim))
                                }
                            };
                            let mut entries = vec![
                                ("source".to_owned(), Value::count(settled.source)),
                                ("output".to_owned(), Value::text(settled.output.clone())),
                                (
                                    "claim".to_owned(),
                                    Value::optional(claim.map(pdf_model::pdfua::Claim::name)),
                                ),
                                ("state".to_owned(), Value::text(state.to_owned())),
                                (
                                    "loss".to_owned(),
                                    Value::optional(settled.settlement.loss()),
                                ),
                            ];
                            entries.extend(shortfall_json(&settled.settlement));
                            Value::Object(entries)
                        })
                        .collect(),
                ),
            ),
            (
                "departures".to_owned(),
                Value::Array(
                    self.departures
                        .iter()
                        .map(|departure| {
                            Value::Object(vec![
                                ("source".to_owned(), Value::count(departure.source)),
                                ("page".to_owned(), Value::optional_count(departure.page)),
                                ("detail".to_owned(), Value::text(departure.detail.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]
    }
}

/// A claim cut because the source did not meet its part, as JSON a host reads without parsing the
/// loss's sentence: `unmet`, each finding as `pdf_model::pdfua::check` states it, and `tolerated`,
/// what the rest of the PDF world tolerates of them with its evidence, or `null` (ADR 7853, the
/// shape ADR 7789 gave a conversion's decided row). Nothing where the claim was not cut over one.
fn shortfall_json(settlement: &pdf_model::pdfua::Settlement) -> Vec<(String, Value)> {
    let pdf_model::pdfua::Settlement::Removed { because, .. } = settlement else {
        return Vec::new();
    };
    let Some(shortfall) = because.iter().find_map(|reason| match reason {
        pdf_model::pdfua::Unshown::PartNotMet(shortfall) => Some(shortfall),
        _ => None,
    }) else {
        return Vec::new();
    };
    let unmet = shortfall
        .unmet()
        .iter()
        .map(|finding| Value::text(finding.to_string()))
        .collect();
    let tolerated = shortfall.tolerated().map_or(Value::Null, |tolerated| {
        let each = tolerated
            .each
            .iter()
            .map(|tolerance| {
                Value::Object(vec![
                    ("tolerated".to_owned(), Value::text(tolerance.tolerated)),
                    ("argued_in".to_owned(), Value::text(tolerance.argued_in)),
                    (
                        "evidence".to_owned(),
                        Value::Array(
                            tolerance
                                .evidence
                                .iter()
                                .map(|evidence| {
                                    Value::Object(vec![
                                        ("kind".to_owned(), Value::text(evidence.kind())),
                                        ("says".to_owned(), Value::text(evidence.says())),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect();
        Value::Object(vec![
            ("wholly".to_owned(), Value::Bool(tolerated.wholly)),
            ("places".to_owned(), Value::count(tolerated.places)),
            ("each".to_owned(), Value::Array(each)),
        ])
    });
    vec![
        ("unmet".to_owned(), Value::Array(unmet)),
        ("tolerated".to_owned(), tolerated),
    ]
}

impl Output {
    /// One output as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("name".to_owned(), Value::text(self.name.clone())),
            ("bytes".to_owned(), Value::bytes(self.bytes)),
            ("sanitised".to_owned(), Value::Bool(self.sanitised)),
            ("origin".to_owned(), Value::Object(self.origin.to_json())),
        ])
    }
}

impl Origin {
    /// One origin's fields, in the order RFC 0002 section 4.5's report states them.
    fn to_json(&self) -> Vec<(String, Value)> {
        match self {
            Self::Page {
                source,
                page,
                label,
                width,
                height,
                overrun,
            } => vec![
                ("kind".to_owned(), Value::text("page")),
                ("source".to_owned(), Value::count(*source)),
                ("page".to_owned(), Value::count(*page)),
                ("label".to_owned(), Value::optional(label.clone())),
                ("width".to_owned(), Value::Integer(i64::from(*width))),
                ("height".to_owned(), Value::Integer(i64::from(*height))),
                ("overrun_across".to_owned(), Value::Number(overrun.across)),
                ("overrun_down".to_owned(), Value::Number(overrun.down)),
            ],
            Self::Image {
                source,
                page,
                object,
                inline,
                file,
                width,
                height,
            } => vec![
                ("kind".to_owned(), Value::text("image")),
                ("source".to_owned(), Value::count(*source)),
                ("page".to_owned(), Value::count(*page)),
                ("object".to_owned(), Value::optional(object.clone())),
                ("inline".to_owned(), Value::Bool(*inline)),
                ("file".to_owned(), Value::text(file.extension())),
                ("width".to_owned(), Value::Integer(i64::from(*width))),
                ("height".to_owned(), Value::Integer(i64::from(*height))),
            ],
            Self::Piece {
                source,
                first_page,
                pages,
                label,
                objects,
            } => vec![
                ("kind".to_owned(), Value::text("piece")),
                ("source".to_owned(), Value::count(*source)),
                ("first_page".to_owned(), Value::count(*first_page)),
                ("pages".to_owned(), Value::count(*pages)),
                ("label".to_owned(), Value::optional(label.clone())),
                ("objects".to_owned(), Value::Integer(i64::from(*objects))),
            ],
            Self::Merged {
                sources,
                pages,
                objects,
            } => vec![
                ("kind".to_owned(), Value::text("merged")),
                (
                    "sources".to_owned(),
                    Value::Array(sources.iter().map(|source| Value::count(*source)).collect()),
                ),
                ("pages".to_owned(), Value::count(*pages)),
                ("objects".to_owned(), Value::Integer(i64::from(*objects))),
            ],
            Self::Edited {
                source,
                pages,
                objects,
            } => vec![
                ("kind".to_owned(), Value::text("edited")),
                ("source".to_owned(), Value::count(*source)),
                ("pages".to_owned(), Value::count(*pages)),
                ("objects".to_owned(), Value::Integer(i64::from(*objects))),
            ],
            Self::Optimized {
                source,
                pages,
                savings,
                heavy,
                pictures,
                paths,
                tried,
            } => {
                let mut fields = vec![
                    ("kind".to_owned(), Value::text("optimized")),
                    ("source".to_owned(), Value::count(*source)),
                    ("pages".to_owned(), Value::count(*pages)),
                ];
                fields.extend(savings.to_json());
                fields.extend(smaller::to_json(heavy, pictures, paths.as_deref(), tried));
                fields
            }
            other => other.written_json(),
        }
    }

    /// The origins whose output is a *file taken out of* or *made from* a document, rather than
    /// a page or an image drawn from one. Split out because one `match` over every origin is
    /// past this tree's line-count lint, and the split is where the report's own two halves are.
    fn written_json(&self) -> Vec<(String, Value)> {
        match self {
            Self::Attachment { source, name } => vec![
                ("kind".to_owned(), Value::text("attachment")),
                ("source".to_owned(), Value::count(*source)),
                ("name".to_owned(), Value::text(name.clone())),
            ],
            Self::Repaired {
                source,
                pages,
                objects,
            } => vec![
                ("kind".to_owned(), Value::text("repaired")),
                ("source".to_owned(), Value::count(*source)),
                ("pages".to_owned(), Value::count(*pages)),
                ("objects".to_owned(), Value::Integer(i64::from(*objects))),
            ],
            Self::Protected {
                source,
                pages,
                opens_for,
            } => {
                let mut fields = vec![
                    ("kind".to_owned(), Value::text("protected")),
                    ("source".to_owned(), Value::count(*source)),
                    ("pages".to_owned(), Value::count(*pages)),
                    (
                        "password".to_owned(),
                        Value::Bool(*opens_for == protect::OpensFor::ThePassword),
                    ),
                ];
                if let protect::OpensFor::People(people) = opens_for {
                    let people = people.iter().map(protect::people::Allowed::as_json);
                    fields.push(("people".to_owned(), Value::Array(people.collect())));
                }
                fields
            }
            Self::Cleaned {
                source,
                pages,
                account,
            } => {
                let mut fields = vec![
                    ("kind".to_owned(), Value::text("cleaned")),
                    ("source".to_owned(), Value::count(*source)),
                    ("pages".to_owned(), Value::count(*pages)),
                ];
                fields.extend(account.to_json());
                fields
            }
            Self::Archived {
                source,
                target,
                pages,
                changed,
            } => vec![
                ("kind".to_owned(), Value::text("archived")),
                ("source".to_owned(), Value::count(*source)),
                ("target".to_owned(), Value::text(target.clone())),
                ("pages".to_owned(), Value::count(*pages)),
                ("changed".to_owned(), Value::count(*changed)),
            ],
            Self::Updated { source, attached } => vec![
                ("kind".to_owned(), Value::text("updated")),
                ("source".to_owned(), Value::count(*source)),
                ("attached".to_owned(), Value::text(attached.clone())),
            ],
            Self::Amended {
                source,
                pages,
                edit,
            } => vec![
                ("kind".to_owned(), Value::text("amended")),
                ("source".to_owned(), Value::count(*source)),
                ("pages".to_owned(), Value::count(*pages)),
                ("edit".to_owned(), Value::text(edit.clone())),
            ],
            Self::Redacted {
                source,
                pages,
                annotations,
                glyphs,
                images,
                paths,
            } => vec![
                ("kind".to_owned(), Value::text("redacted")),
                ("source".to_owned(), Value::count(*source)),
                ("pages".to_owned(), Value::count(*pages)),
                ("annotations".to_owned(), Value::count(*annotations)),
                ("glyphs".to_owned(), Value::count(*glyphs)),
                ("images".to_owned(), Value::count(*images)),
                ("paths".to_owned(), Value::count(*paths)),
            ],
            // Every other origin is answered by `to_json`, which is the only caller.
            Self::Page { .. }
            | Self::Image { .. }
            | Self::Piece { .. }
            | Self::Merged { .. }
            | Self::Edited { .. }
            | Self::Optimized { .. } => Vec::new(),
        }
    }
}

impl Listed {
    /// One inventory entry as JSON.
    fn to_json(&self) -> Value {
        match self {
            Self::Image(entry) => entry.to_json(),
            Self::Attachment(entry) => entry.to_json(),
            Self::Weighing(weighing) => weighing.to_json(),
            Self::Repair(account) => account.to_json(),
        }
    }
}

/// Applies a plan to its sources through the sinks, under the policy and the budget.
///
/// The one entry point. Opens **every** source the plan names, asks the policy once per opened
/// document, resolves the plan's selection against each, and runs the verb — which writes its
/// outputs through `sinks`, in parallel where the verb is embarrassingly so, and accounts for
/// every one of them in the returned [`Report`].
///
/// **The policy is asked per document and not per plan**, which is what a merge made necessary:
/// Table 22's flags and §12.8.2.2's certification are each *one document's* assertion over its
/// reader, so a merge of a document that permits assembly with one that does not is refused on
/// the second's word, by name. A verb reading one source asks once, as before.
///
/// # Errors
///
/// A [`Refusal`] where nothing usable could be produced: an unopenable source, a password
/// missing, a selection or pattern the document cannot satisfy, a restriction under
/// `Level::On` or `Level::Ask`, a sink that failed. Anything less — a page refused, an image the codec
/// worker declined, a mark the interpreter could not draw — is in the report beside what was
/// written.
pub fn apply(
    plan: &Plan,
    sources: &[Source],
    sinks: &dyn Sinks,
    policy: &Policy,
    budget: &Budget,
) -> Result<Report, Refusal> {
    let borrowed: Vec<&Source> = sources.iter().collect();
    apply_borrowed(plan, &borrowed, sinks, policy, budget)
}

/// [`apply_borrowed`], with §7.6 over whatever whole files the plan writes.
///
/// The sixth argument is separate from [`Policy`] and from [`Plan`] on purpose. It is not the
/// plan's, because a plan is data a caller can log and compare and a password is neither; it is
/// not the policy's, because [`Policy`] is about what *this document* asserts over its reader
/// and this is about what the *output* will assert over its next one. It sits beside
/// [`Source`], which is where §7.6.4.1's other password already lives.
///
/// **The protection applies to the verbs that write a whole file through the serializer** —
/// split, merge, pages, optimize, redact, repair and protect. Any other verb given one is refused rather than run
/// without it, because a caller that asked for an encrypted output and received a plain one has
/// been told nothing: `archive` writes a PDF/A file, whose trailer ISO 19005's
/// `file-structure/no-encryption` forbids to state `/Encrypt`, and the rest write images,
/// listings or an appended update, none of which an encryption dictionary belongs in.
///
/// # Errors
///
/// [`apply`]'s, plus a [`Refusal::Assembly`] naming §7.6.4 where a password or a randomness
/// source refuses, or where `protect` is given to a verb that writes no protected file.
pub fn apply_protected(
    plan: &Plan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    policy: &Policy,
    budget: &Budget,
    protect: Option<&Protect>,
) -> Result<Report, Refusal> {
    if protect.is_some()
        && !matches!(
            plan,
            Plan::Split(_)
                | Plan::Merge(_)
                | Plan::Pages(_)
                | Plan::Optimize(_)
                | Plan::Smaller(_)
                | Plan::Redact(_)
                | Plan::BlackOut(_)
                | Plan::Repair(_)
                | Plan::Protect(_)
        )
    {
        return Err(Refusal::Assembly(
            "§7.6.4's protection applies to split, merge, pages, optimize, redact, repair and protect, the \
             verbs that write a whole file; this verb writes no file an encryption dictionary belongs \
             in (an archive's PDF/A output may state no /Encrypt)"
                .to_owned(),
        ));
    }
    run_plan(plan, sources, sinks, *policy, budget, protect)
}

/// [`apply`], over sources the caller holds one at a time.
///
/// The same function; the borrow is the whole difference. A caller that keeps one [`Source`] for
/// a document's whole life and is handed a second one per operation cannot build a `&[Source]`
/// out of the two without copying the first — and a [`Source`] carries §7.6.4.1's password,
/// which `pdf_syntax::Secret` deliberately makes not `Clone` ("\[a] copy is a second buffer to
/// clear and a second lifetime to reason about"). RFC 0003's core is exactly that caller: its
/// worker holds the mounted document and is handed the document being inserted.
///
/// # Errors
///
/// [`apply`]'s.
pub fn apply_borrowed(
    plan: &Plan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    policy: &Policy,
    budget: &Budget,
) -> Result<Report, Refusal> {
    run_plan(plan, sources, sinks, *policy, budget, None)
}

/// The body of [`apply_borrowed`] and [`apply_protected`], which differ in one argument.
fn run_plan(
    plan: &Plan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    policy: Policy,
    budget: &Budget,
    protect: Option<&Protect>,
) -> Result<Report, Refusal> {
    let wanted = plan.sources();
    let Opened {
        documents: opened,
        mut report,
    } = open_and_ask(
        &wanted,
        (plan.operation(), plan.pages_edited_in()),
        sources,
        policy,
        budget,
    )?;

    // Every verb but `merge` reads one document, and `Plan::sources` gave it first.
    let first = opened.first().ok_or(Refusal::NoSuchSource {
        at: plan.source(),
        count: sources.len(),
    })?;
    match plan {
        Plan::Render(plan) => render::run(plan, first, sinks, budget, &mut report)?,
        Plan::Images(plan) => images::run(plan, first, sinks, &mut report)?,
        Plan::Attachments(plan) => attachments::run(plan, first, sinks, &mut report)?,
        Plan::Split(plan) => split::run(plan, first, sinks, protect, &mut report)?,
        Plan::Merge(plan) => merge::run(plan, &wanted, &opened, sinks, protect, &mut report)?,
        Plan::Pages(plan) => pages::run(plan, 0, &opened, sinks, protect, &mut report)?,
        Plan::Optimize(plan) => {
            optimize::run(plan, None, &opened, sinks, protect, &mut report)?;
        }
        Plan::Smaller(plan) => {
            smaller::at_most::run(plan, &opened, sinks, protect, budget, &mut report)?;
        }
        Plan::Weigh(plan) => weigh::run(*plan, first, budget, &mut report),
        Plan::BlackOut(plan) => redact::run(
            (&plan.redaction, budget.form_entries, true),
            0,
            &opened,
            sinks,
            protect,
            &mut report,
        )?,
        Plan::Redact(plan) => redact::run(
            (plan, budget.form_entries, false),
            0,
            &opened,
            sinks,
            protect,
            &mut report,
        )?,
        Plan::Repair(plan) => {
            // It says itself what was mended, in words of its own.
            repair::run(plan, first, sinks, protect, budget, &mut report)?;
            return Ok(report);
        }
        Plan::Clean(plan) => {
            let source = sources.get(plan.source).ok_or(Refusal::NoSuchSource {
                at: plan.source,
                count: sources.len(),
            })?;
            clean::run(plan, first, source, sinks, budget, &mut report)?;
        }
        Plan::Protect(plan) => protect::run(plan, first, sinks, protect, budget, &mut report)?,
        Plan::Update(plan) => update::run(plan, &wanted, &opened, sinks, &mut report)?,
    }
    // Asked last: a repair is known when the object it is in has been read (ADR 11065).
    for (source, document) in wanted.iter().zip(&opened) {
        report.warnings.extend(mend::warnings(document, *source));
    }
    Ok(report)
}

/// The documents a run reads, opened, and the report the policy's answers began.
#[derive(Debug)]
pub struct Opened {
    /// One document per source asked for, in the order they were asked for.
    pub documents: Vec<Document>,
    /// Empty but for a warning per document the policy answered *warn* about.
    pub report: Report,
}

/// Opens the sources at `wanted` and asks the policy about `operation` of each, once: the first
/// half of every verb, [`apply`]'s and the converter's own entry's alike (ADR 5725).
///
/// The policy is asked here, once per document, and nowhere else: this is the place a host
/// supplies its answer, and every verdict has an arm — a pipe's answer to *ask* included.
/// [`consult`] is the call, so that a host which asked the same question a round trip earlier and
/// is now acting on the answer cannot be told something different (ADR 0874). `None` asks
/// nothing, for a plan that only lists.
///
/// # Errors
///
/// [`Refusal::NoSuchSource`] for a position past `sources`, the source's own refusal where it
/// does not open, and [`Refusal::Restricted`] or [`Refusal::Unanswered`] where the policy says
/// *on* or *ask*.
pub fn open_and_consult(
    wanted: &[usize],
    operation: Option<Operation>,
    sources: &[&Source],
    policy: Policy,
    budget: &Budget,
) -> Result<Opened, Refusal> {
    open_and_ask(wanted, (operation, None), sources, policy, budget)
}

/// [`open_and_consult`], with the source `edited` whose own pages the operation changes in place,
/// where there is one ([`Plan::pages_edited_in`]).
fn open_and_ask(
    wanted: &[usize],
    (operation, edited): (Option<Operation>, Option<usize>),
    sources: &[&Source],
    policy: Policy,
    budget: &Budget,
) -> Result<Opened, Refusal> {
    let mut opened = Vec::with_capacity(wanted.len());
    for at in wanted {
        let source = sources.get(*at).ok_or(Refusal::NoSuchSource {
            at: *at,
            count: sources.len(),
        })?;
        opened.push(source.open(*at, budget.limits)?);
    }
    let mut report = Report::default();
    if let Some(operation) = operation {
        for (position, at) in wanted.iter().enumerate() {
            let Some(document) = opened.get(position) else {
                continue;
            };
            let level = policy.level(operation);
            let consulted = if edited == Some(*at) {
                consult_in_place(level, document, operation)
            } else {
                consult(level, document, operation)
            };
            match consulted {
                Consulted::Proceed => {}
                Consulted::Refuse { operation, reasons } => {
                    return Err(Refusal::Restricted { operation, reasons });
                }
                Consulted::Ask { operation, reasons } => {
                    return Err(Refusal::Unanswered { operation, reasons });
                }
                Consulted::Warn { operation, reasons } => report.warnings.push(Warning {
                    source: *at,
                    page: None,
                    detail: format!("this document restricts {operation}: {reasons}"),
                }),
            }
        }
    }
    Ok(Opened {
        documents: opened,
        report,
    })
}

/// What [`apply`] would decide about one operation on one document, asked *before* committing to
/// the operation.
///
/// **The first half of the two round trips ADR 0874 chose**, and the reason it exists: the
/// decision is taken where the document is — inside `pdf-vfs`'s confined worker, inside this
/// crate's own `apply` — and a confined process has no channel to a person by construction (RFC
/// 0003 section 6). So `Level::Ask` degraded to a refusal in every caller. Asking first turns the
/// question into data: a host that has somewhere to put it — a message box, a terminal, a
/// window — gets the level, the operation and the sentence, puts it to the person, and then
/// issues the operation with the answer in hand.
///
/// It carries no restriction values, only their wording, because the *policy* is
/// `pdf_model::restriction::decide`'s and stays there: what crosses a boundary is a question and
/// an answer, never a second copy of the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consulted {
    /// Nothing to say: the document asserts nothing against this operation, or the level is
    /// `Level::Off`. [`apply`] would do it in silence.
    Proceed,
    /// [`apply`] would do it and say these afterwards — `CLAUDE.md`'s *warn*.
    Warn {
        /// The operation, as `Operation::as_str` words it.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
    /// The person is to be asked — `CLAUDE.md`'s *ask*, and the one verdict this type exists for.
    ///
    /// A caller that gets this and has somebody to ask puts [`Consulted::question`] to them; one
    /// that has nobody says so and does not proceed, which is what [`Refusal::Unanswered`] is.
    Ask {
        /// The operation, as `Operation::as_str` words it.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
    /// [`apply`] would refuse it — `CLAUDE.md`'s *on*. Asking here would be theatre: the level
    /// says the document's word stands, so there is nothing for a person to decide.
    Refuse {
        /// The operation, as `Operation::as_str` words it.
        operation: &'static str,
        /// Every reason the document gave, worded, joined by `; `.
        reasons: String,
    },
}

impl Consulted {
    /// The question to put to a person, worded once here so that four hosts cannot word it four
    /// ways.
    ///
    /// `None` for every verdict but [`Consulted::Ask`], because the other three are statements
    /// rather than questions and a host that showed them as a dialogue would be asking somebody
    /// to decide something already decided.
    #[must_use]
    pub fn question(&self) -> Option<String> {
        match self {
            Self::Ask { operation, reasons } => Some(format!(
                "This document restricts {operation}: {reasons}. Do it anyway?"
            )),
            Self::Proceed | Self::Warn { .. } | Self::Refuse { .. } => None,
        }
    }

    /// Every reason the document gave, worded; empty for [`Consulted::Proceed`].
    #[must_use]
    pub fn reasons(&self) -> &str {
        match self {
            Self::Proceed => "",
            Self::Warn { reasons, .. }
            | Self::Ask { reasons, .. }
            | Self::Refuse { reasons, .. } => reasons,
        }
    }

    /// The operation asked about, as `Operation::as_str` words it; empty for
    /// [`Consulted::Proceed`], which is the one verdict that names nothing.
    #[must_use]
    pub fn operation(&self) -> &'static str {
        match self {
            Self::Proceed => "",
            Self::Warn { operation, .. }
            | Self::Ask { operation, .. }
            | Self::Refuse { operation, .. } => operation,
        }
    }
}

/// What [`apply`] would decide about `operation` on this document, without doing it.
///
/// **The one place this crate asks the policy**, and [`apply_borrowed`] is its other caller:
/// `pdf_model::restriction::decide` is called here and nowhere else in this crate (and
/// `decide_in_place` in [`consult_in_place`]), so a host that asks first and then acts gets the
/// same answer twice rather than two readings that could disagree. `CLAUDE.md` principle 3: "the *policy* is asked, once, in a place a host can
/// supply".
#[must_use]
pub fn consult(level: Level, document: &Document, operation: Operation) -> Consulted {
    worded(
        operation,
        pdf_model::restriction::decide(level, document, operation, None, None),
    )
}

/// [`consult`] about an operation whose result is this document, updated, rather than another file
/// ([`Plan::pages_edited_in`]): §12.8.2.2's certification is asked about the change as well as
/// Table 22 about the operation (ADR 9695).
#[must_use]
pub fn consult_in_place(level: Level, document: &Document, operation: Operation) -> Consulted {
    worded(
        operation,
        pdf_model::restriction::decide_in_place(level, document, operation),
    )
}

/// A verdict about `operation`, with each of its reasons worded.
fn worded(operation: Operation, verdict: Verdict) -> Consulted {
    let reasons = |restrictions: &[Restriction]| {
        restrictions
            .iter()
            .map(|restriction| describe_restriction(operation, *restriction))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let operation_word = operation.as_str();
    match verdict {
        Verdict::Proceed => Consulted::Proceed,
        Verdict::Warn(restrictions) => Consulted::Warn {
            operation: operation_word,
            reasons: reasons(&restrictions),
        },
        Verdict::Ask(restrictions) => Consulted::Ask {
            operation: operation_word,
            reasons: reasons(&restrictions),
        },
        Verdict::Refuse(restrictions) => Consulted::Refuse {
            operation: operation_word,
            reasons: reasons(&restrictions),
        },
    }
}

/// One restriction, worded for a batch tool's stderr.
///
/// `pdf_model::restriction` answers with clauses and levels and words nothing, for the reason
/// its module comment gives; `viewer_core::notes` words the same list for a window, and this is
/// the same list worded for a pipe — shorter, because a line on stderr is read beside a command
/// rather than in a dialogue.
fn describe_restriction(operation: Operation, restriction: Restriction) -> String {
    use pdf_signature::signature::Modification;
    match restriction {
        // §7.6.4.2's Table 22, the bit `Operation::bit` chose for this document's revision.
        Restriction::AccessDenied { bit } => {
            format!("Table 22 bit {} is clear", bit.position())
        }
        // §12.8.2.2's Table 257, and §12.8.6's sentence that makes it binding: "PDF processors
        // shall enforce the permissions specified by the P entry".
        Restriction::Certified { level } => match level {
            Modification::None => "its author certified it as final (§12.8.2.2's /P 1)".to_owned(),
            Modification::FormFilling => format!(
                "its author's certification permits only form filling and signing (§12.8.2.2's \
                 /P 2), not {}",
                operation.as_str()
            ),
            Modification::FormFillingAndAnnotation => format!(
                "its author's certification permits form filling, signing and annotation \
                 (§12.8.2.2's /P 3), not {}",
                operation.as_str()
            ),
            Modification::Unknown(value) => {
                format!(
                    "its author's certification states /P {value}, which Table 257 does not define"
                )
            }
        },
        // Neither names a field or an annotation this crate's verbs touch; `decide` is asked
        // with no field and no annotation, so neither can arrive. Worded all the same, because
        // a variant a match cannot word is a sentence waiting to be missing.
        // §12.7.5.5's Table 236 `/P`: "[t]he access permissions granted for this document",
        // which reach "any incremental changes to the document following the signature of which
        // this key is part" — so this one *does* arrive here, on a file this crate writes into.
        Restriction::LockPermission { level } => match level {
            Modification::None => {
                "a signature in it permits no change to the document (§12.7.5.5's /Lock /P 1)"
                    .to_owned()
            }
            Modification::FormFilling => {
                "a signature in it permits only form filling and signing (§12.7.5.5's /Lock /P 2)"
                    .to_owned()
            }
            other => format!("its /Lock /P states {other:?}"),
        },
        Restriction::FieldLocked => "a signature locks the field (§12.7.5.5)".to_owned(),
        Restriction::FieldCovered => {
            "a signature's FieldMDP transform covers the field (§12.8.2.4)".to_owned()
        }
        Restriction::AnnotationLocked => {
            "the annotation's LockedContents flag is set (Table 167 bit 10)".to_owned()
        }
        // Table 167's bit 8, asked by the window that deletes or moves an annotation and by no
        // verb of this suite (ADR 8125).
        Restriction::AnnotationPropertiesLocked => {
            "the annotation's Locked flag is set (Table 167 bit 8)".to_owned()
        }
        // §12.11.6, over §12.11.3's threshold. It cannot arrive at any verb this crate has —
        // `Operation::Process` is asked where a *viewer* opens a document — and it is worded here
        // for the reason the two above are: a variant a match cannot word is a sentence waiting
        // to be missing.
        Restriction::RequirementsUnmet { penalty } => format!(
            "the requirements it states and this program cannot meet total {penalty} penalty \
             points, over §12.11.3's 100"
        ),
        // Table 286's `/TF`, asked by the window that hands a clip to a player and by no verb of
        // this suite; worded here for the same reason (ADR 1961).
        Restriction::MediaTemporaryFile { value } => format!(
            "its media permissions say ({}) for a player's temporary file (Table 286's /TF)",
            value.as_str()
        ),
        // XFA 3.3 page 402's `cancelAction` under `preSave`, asked by the window that saves and
        // by no verb of this suite, which runs no form's scripts; worded here for the same reason
        // (ADR 2763).
        Restriction::SaveCancelled => {
            "its XFA form's preSave script set $event.cancelAction (XFA 3.3 page 402)".to_owned()
        }
        // The same flag under `prePrint`, asked by the window that prints (ADR 2777).
        Restriction::PrintCancelled => {
            "its XFA form's prePrint script set $event.cancelAction (XFA 3.3 page 399)".to_owned()
        }
        // The form's validations before a print, asked by the window that prints (ADR 7182).
        Restriction::PrintInvalid => {
            "its XFA form's validations before a print fail at the level error (XFA 3.3 page 1340)"
                .to_owned()
        }
        // The same flag under a drop-down list's `preOpen`, asked by the window that opens the
        // list (ADR 2791).
        Restriction::OpeningCancelled => {
            "its XFA form's preOpen script set $event.cancelAction (XFA 3.3 page 392)".to_owned()
        }
        // §12.2's `/Enforce`, asked by the window whose print dialogue offers a scaling; no verb
        // of this suite has such a dialogue (ADR 2840).
        Restriction::PrintScalingEnforced => {
            "its viewer preferences' /Enforce names /PrintScaling (ISO 32000-2 §12.2, Table 147)"
                .to_owned()
        }
        // A field's, an annotation's and a layer's own lock, each asked by the window whose
        // person fills, retypes or switches it; no verb of this suite does any of the three
        // (ADRs 4007, 4008).
        Restriction::FieldReadOnly => {
            "the field is marked ReadOnly (ISO 32000-2 §12.7.4.1, Table 227 bit 1)".to_owned()
        }
        Restriction::AnnotationReadOnly => {
            "the annotation is marked ReadOnly (ISO 32000-2 §12.5.3, Table 167 bit 7)".to_owned()
        }
        Restriction::LayerLocked => {
            "its optional content configuration's /Locked names the layer (ISO 32000-2 \
             §8.11.4.3, Table 99)"
                .to_owned()
        }
    }
}

/// The words for an interpreter report, which `pdf-model` deliberately does not word for a
/// person — `viewer-core` does that for a window, in its own register. The `Debug` form is what
/// `tools/pdf-retrieve` prints for the same list, so the two programs say one thing.
pub(crate) fn describe(unsupported: &pdf_model::content::Unsupported) -> String {
    format!("{unsupported:?}")
}
