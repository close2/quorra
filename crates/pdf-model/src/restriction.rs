//! What a document asserts about what its reader may do — read, never decided.
//!
//! Four clauses put a restriction on the person holding the file: §7.6.4.2's Table 22, which a
//! security handler encrypts into the document; §12.8.2.2's `/DocMDP`, which an author's
//! certification signature states; §12.8.6's permissions dictionary, which is what makes the
//! second binding rather than advisory; and §12.7.5.5's signature field lock, which is the only
//! one of the four addressed to a **named field** rather than to the document. This module reads
//! all four and answers one question —
//! *what does this document assert about this operation* — and it answers it with **reasons**
//! rather than with a verdict.
//!
//! **A fifth is §12.5.3's Table 167 bit 10** (ADR 0304), `LockedContents`, which is addressed to a
//! **named annotation** the way the fourth is addressed to a named field. It arrived here rather
//! than at the point of the edit for this module's whole reason — a refusal that cannot become an
//! *ask* is the thing `CLAUDE.md` says to avoid — and `crate::view::ViewState::set_free_text`
//! therefore does not consult it.
//!
//! **And a sixth, which is the fourth's other half**: §12.8.2.4's `FieldMDP` transform names the
//! same fields the signature field lock does — the standard has a writer copy one into the other
//! — but from *inside* the signature rather than from the field dictionary, and it states a
//! different thing about them. A lock says the value shall not change; a transform says a change
//! invalidates the signature. Both are what the file says, neither is a verdict, and a person
//! being asked whether to go ahead is owed the distinction rather than one sentence covering
//! both. ADR 0403.
//!
//! **A seventh is not about an operation a reader performs on a document at all**: §12.11.6's
//! requirements processing, where a document's unmet requirements total more penalty than
//! §12.11.3 admits and "the processing of the document shall not continue". What it withholds is
//! the document being *processed*, which is why [`Operation::Process`] is an arm here rather than
//! a refusal taken where a document opens — a refusal that cannot become an *ask* is the thing
//! `CLAUDE.md` says to avoid, and this one could not become one until it reached this vocabulary.
//! ADR 1167.
//!
//! **And one more that no clause of ISO 32000-2 states**: an XFA form's `preSave` script that sets
//! `$event.cancelAction`, the document declining its reader's save (XFA 3.3 page 402). It is not
//! read from the file but from what the form's scripts did, so [`asserted`] never returns it; the
//! caller that ran them hands [`Restriction::SaveCancelled`] to [`Level::verdict`] itself, as
//! [`media`]'s caller does (ADR 2763). A `prePrint` script's is the same flag against a print,
//! [`Restriction::PrintCancelled`] (ADR 2777), and a `preOpen` script's the same flag against the
//! opening of a drop-down list a person is filling in, [`Restriction::OpeningCancelled`] (ADR
//! 2791). The form's validations before a print failing at the level `error`, which page 1340 has
//! cancel the print, are [`Restriction::PrintInvalid`], handed over the same way (ADR 7182).
//!
//! # Why a reason and not a boolean
//!
//! The verdict is not this crate's to give. `CLAUDE.md`'s "A document's restrictions are the
//! reader's to set, and they have levels" makes how much of somebody else's file a person's own
//! program obeys a *policy*, supplied by whoever is running the program; the four levels the
//! project owner named — `off`, `on`, ask before the operation, warn before the operation — all
//! need the operation to be **describable** before it happens, and two of them need it to be
//! describable to a person. A function answering `false` has thrown away everything the question
//! would need. So [`asserted`] hands back every restriction that applies, each naming its clause,
//! and `viewer_core` decides what its reader does with them.
//!
//! # The policy is here too, and it is a value a host supplies
//!
//! The four levels are one type, [`Level`] (ADR 0803), and the one place they are applied is
//! [`Level::verdict`] — a pure function from what the document asserts to what the caller does,
//! answered as a [`Verdict`] the caller matches exhaustively. Nothing here refuses: `Refuse` is a
//! value, and the caller that receives it is the one that declines. `viewer_core` supplies its
//! level through `Command::Restrict` and `pdf_transform` through `--restrictions`, and neither
//! decides anything at the point of the operation. ADR 0803.
//!
//! # Every restriction that applies, not the first
//!
//! §12.8.6 states the composition rule outright, and it is why this returns a list:
//!
//! > For a permission to be actually granted for a document, it shall be allowed by each
//! > permission handler that is present in the permissions dictionary as well as by the security
//! > handler.
//!
//! Two handlers can withhold one operation for two different reasons, and a person being asked
//! whether to go ahead is owed both.

use pdf_syntax::{Document, Permissions};

use pdf_signature::signature::Modification;

/// One position of §7.6.4.2's Table 22, named whether or not anything here consumes it.
///
/// > PDF readers shall ignore all flags other than those at bit positions 3, 4, 5, 6, 9, 10, 11,
/// > and 12.
///
/// Seven of those eight are the variants, and the other positions are stated here so that the
/// table is read whole rather than as far as the first consumer: **1–2** are "Reserved. Must be
/// zero (0)"; **7–8** and **13–32** are "Reserved. Must be 1"; and **10**, which the sentence
/// above lists and the table's own row retires, is "Not used" — it once carved accessibility
/// out of bit 5, "that restriction has been deprecated in PDF 2.0", and the row ends "PDF
/// readers shall ignore this bit". The row is the later and the more specific statement (the
/// table "was re-titled and corrected in this document (2020)"), so 10 has no variant.
/// `pdf_syntax::Permissions` reads the word and this enumeration names what it read.
///
/// A position's meaning depends on the security handler's revision, and Table 22 says so on the
/// rows it applies to: 9, 11 and 12 are "( Security handlers of revision 3 or greater )", and at
/// revision 2 those positions are inside the range the table reserves and requires to be 1.
/// [`Operation::bit`] is where that reading is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bit {
    /// 3 — "Print the document", and at revision 3 or greater "(possibly not at the highest
    /// quality level, depending on whether bit 12 is also set)". Consumed by
    /// [`Operation::Print`].
    Print,
    /// 4 — "Modify the contents of the document by operations other than those controlled by
    /// bits 6, 9, and 11": the residual every modification not named elsewhere falls under.
    /// Consumed by [`Operation::Modify`].
    Modify,
    /// 5 — "Copy or otherwise extract text and graphics from the document", with the carve-out
    /// "for the limited purpose of providing this content to assistive technology, a PDF reader
    /// should behave as if this bit was set to 1". Consumed by [`Operation::Extract`], and
    /// deliberately not by anything that feeds §14.9's tree.
    Extract,
    /// 6 — "Add or modify text annotations, fill in interactive form fields, and, if bit 4 is
    /// also set, create or modify interactive form fields (including signature fields)".
    /// Consumed by [`Operation::Annotate`], and by [`Operation::FillInForm`] where bit 9 does
    /// not apply.
    Annotate,
    /// 9 — "( Security handlers of revision 3 or greater ) Fill in existing interactive form
    /// fields (including signature fields), even if bit 6 is clear". Consumed by
    /// [`Operation::FillInForm`] from revision 3.
    FillInForm,
    /// 11 — "( Security handlers of revision 3 or greater ) Assemble the document (insert,
    /// rotate, or delete pages and create document outline items or thumbnail images), even if
    /// bit 4 is clear". Consumed by [`Operation::Assemble`], which `pdf_transform`'s `split` asks
    /// when it takes a document's pages into a new document (ADR 0818).
    Assemble,
    /// 12 — "( Security handlers of revision 3 or greater ) Print the document to a
    /// representation from which a faithful digital copy of the PDF content could be generated,
    /// based on an implementation-dependent algorithm. When this bit is clear (and bit 3 is
    /// set), printing shall be limited to a low-level representation of the appearance,
    /// possibly of degraded quality." Consumed by [`Operation::PrintFaithfully`].
    ///
    /// **The implementation-dependent algorithm the cell hands to a processor is chosen and
    /// written down** (ADR 1203): a print job here is a page raster, so the two things that
    /// decide whether a faithful digital copy could be generated from it are its resolution and
    /// whether the job goes to a file at all. `viewer_host::printing` states both — the
    /// resolution floor is the low-level representation, and a destination that writes a
    /// document is refused by name.
    PrintFaithfully,
}

impl Bit {
    /// The position, as Table 22 numbers it from 1.
    #[must_use]
    pub const fn position(self) -> u8 {
        match self {
            Self::Print => 3,
            Self::Modify => 4,
            Self::Extract => 5,
            Self::Annotate => 6,
            Self::FillInForm => 9,
            Self::Assemble => 11,
            Self::PrintFaithfully => 12,
        }
    }

    /// The operation this tree performs that the bit governs.
    ///
    /// `Option` rather than a plain [`Operation`] because a bit nothing here consumes is a
    /// statement rather than a gap, and Table 22 may state one again: every position the table
    /// names other than bit 10 — which "PDF readers shall ignore" — is consumed today.
    #[must_use]
    pub const fn consumed_by(self) -> Option<Operation> {
        match self {
            Self::Print => Some(Operation::Print),
            Self::Modify => Some(Operation::Modify),
            Self::Extract => Some(Operation::Extract),
            Self::Annotate => Some(Operation::Annotate),
            Self::FillInForm => Some(Operation::FillInForm),
            Self::Assemble => Some(Operation::Assemble),
            Self::PrintFaithfully => Some(Operation::PrintFaithfully),
        }
    }

    /// Whether the flag word grants this bit, as `pdf_syntax::Permissions` read it.
    ///
    /// Revision is not applied here: a position the table reserves at revision 2 reads as set,
    /// because the word is required to set it, and [`Operation::bit`] is what keeps such a
    /// position from being consulted.
    #[must_use]
    pub const fn granted(self, permissions: Permissions) -> bool {
        match self {
            Self::Print => permissions.print,
            Self::Modify => permissions.modify,
            Self::Extract => permissions.copy,
            Self::Annotate => permissions.annotate,
            Self::FillInForm => permissions.fill_forms,
            Self::Assemble => permissions.assemble,
            Self::PrintFaithfully => permissions.print_faithfully,
        }
    }
}

/// One thing a reader does to a document that a clause can restrict.
///
/// One variant per verb this program has and that a clause names, which is deliberately not the
/// whole of Table 22: an operation nothing here performs is an operation no restriction can bite
/// on, and an enum arm for it would claim otherwise. The same discipline
/// [`pdf_signature::signature::Right`] follows. The bits themselves are all named, in [`Bit`], so
/// that the absence of an arm is legible as a decision about this program rather than a reading of
/// the table that stopped early.
///
/// Some of them are the viewer's verbs and some are `pdf_transform`'s; [`Operation::Process`] is
/// every face's, because every face processes a document before it does anything else with one.
/// One module reads every restriction source for every operation this tree performs (ADR 0803).
///
/// [`Operation::Extract`] is asked by both: by `viewer_core`'s `Command::Copy`, where text leaves a
/// window's document — a command rather than a query, because a readback also answers a drag that
/// merely *shows* a selection and a query can raise no question to ask (ADR 1144) — and by
/// `pdf_transform`'s verbs, where a file written out is unambiguously a copy. Table 22's carve-out
/// for bit 5, "for the limited purpose of providing this content to assistive technology, a PDF
/// reader should behave as if this bit was set to 1", is answered by where the level is asked: at
/// the copy, and never at the queries a page's text and §14.9's structure are read through (ADR
/// 2844).
///
/// **What is missing and why**, because the absences are decisions rather than gaps:
///
/// - **Bit 10** is the one position of Table 22 with no arm here, and the table says why: "PDF
///   readers shall ignore this bit". [`Bit`] does not name it either.
/// - **Saving** is not in §7.6.4.1's list of operations user access can be controlled over, and
///   §12.8.2.3's usage rights are a *grant* rather than a restriction — what a save owes them is
///   the withdrawal in `crate::view::ViewState::save`, which is correctness rather than policy
///   and is not asked here. The one restriction a document can put on a save is a script's, XFA
///   3.3's `$event.cancelAction` under a `preSave` event, and [`Operation::Save`] is that one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    /// Putting a value into a field the document already holds —
    /// `crate::view::ViewState::set_field`.
    ///
    /// §7.6.4.1's own words for it: "\[f]illing in forms (that is, filling in existing interactive
    /// form fields) and signing the document".
    FillInForm,
    /// Adding an annotation to a page, or changing one — `crate::view::ViewState::add_markup` and
    /// `crate::view::ViewState::set_free_text`.
    ///
    /// §7.6.4.1's "\[a]dding or modifying text annotations", and Table 257's "annotation creation,
    /// deletion, and modification", which `/DocMDP` permits only at its third level. **One verb for
    /// both halves**, because both of those sentences name both: adding and modifying are one
    /// permission everywhere the standard states one.
    Annotate,
    /// Rasterising a page to a file — `pdf_transform`'s `render`.
    ///
    /// Table 22 bit 3, "Print the document". A choice: a page raster is what a print driver
    /// produces, and it is the nearest of the bits; it is written down as a choice because the
    /// clause does not mention rasterisation.
    Print,
    /// Printing at a quality a copy of the document could be rebuilt from.
    ///
    /// §7.6.4.2, Table 22 bit 12:
    ///
    /// > ( Security handlers of revision 3 or greater ) Print the document to a representation
    /// > from which a faithful digital copy of the PDF content could be generated, based on an
    /// > implementation- dependent algorithm. When this bit is clear (and bit 3 is set), printing
    /// > shall be limited to a low- level representation of the appearance, possibly of degraded
    /// > quality.
    ///
    /// **A second operation rather than a second answer to [`Self::Print`]**, because the cell
    /// states two different consequences: bit 3 clear withholds printing, and bit 12 clear
    /// withholds *fidelity* while printing goes ahead. A reader's level therefore attaches to
    /// each separately — a person may want to be asked before a document is printed at all and
    /// never asked about its quality, or the reverse — and `CLAUDE.md`'s four levels are stated
    /// per operation for exactly that. ADR 1203.
    ///
    /// The implementation-dependent algorithm the cell names is
    /// `viewer_host::printing::Fidelity`'s: the resolution floor, and a destination that writes
    /// a document rather than marking paper.
    PrintFaithfully,
    /// Taking images or embedded files out of the document as files — `pdf_transform`'s
    /// `images` and `attachments --save`.
    ///
    /// Table 22 bit 5, "\[c]opy or otherwise extract text and graphics from the document".
    Extract,
    /// Writing something into the document that is neither an annotation, a field value nor a
    /// page — `pdf_transform`'s `attachments --attach` and `--remove`.
    ///
    /// Table 22 bit 4, "\[m]odify the contents of the document by operations other than those
    /// controlled by bits 6, 9, and 11". No bit *names* an embedded file; bits 6, 9 and 11 carve
    /// annotations, form filling and page assembly out of bit 4, and an embedded file is none of
    /// those three, so bit 4 is the bit that binds it (ADR 0802).
    Modify,
    /// Taking a document's pages into a new document — `pdf_transform`'s `split`.
    ///
    /// Table 22 bit 11, and the clause names the operation in as many words: "\[a]ssemble the
    /// document (insert, rotate, or delete pages and create document outline items or thumbnail
    /// images)". A split writes a file made of pages the source stated, which is inserting and
    /// deleting pages by any reading of that sentence.
    ///
    /// The bit exists only "( Security handlers of revision 3 or greater )"; at revision 2 its
    /// position is inside the range Table 22 reserves and requires to be 1, so consulting it
    /// there would let every conforming revision-2 document be assembled. At that revision the
    /// operation falls back to bit 4 — "modify the contents of the document by operations other
    /// than those controlled by bits 6, 9, and 11", whose carve-out for bit 11 is exactly what
    /// does not exist at revision 2. The same construction [`Operation::FillInForm`] uses for
    /// bit 9, for the same reason.
    Assemble,
    /// Going on with a document at all — §12.11.6's requirements processing.
    ///
    /// > If requirements cannot be met, as determined by the computation of the penalty value as
    /// > described in 12.11.3, "Requirement penalty values", then the processing of the document
    /// > shall not continue.
    ///
    /// **The one operation here that Table 22 states no position for**, and that is a fact about
    /// the table rather than a gap: its eight positions are all about what a reader does *to* a
    /// document that is open, and this clause is about whether it is opened at all.
    /// [`Operation::bit`] answers `None` for it.
    ///
    /// The computation §12.11.6 sends a reader to §12.11.3 for is
    /// [`crate::requirements::penalty_total`], and the threshold is §12.11.3's own last
    /// paragraph, quoted there. What this arm adds is the *level*: the clause's word for the
    /// consequence is "should not attempt to display or process the document", so obeying it is a
    /// reader's decision like every other restriction a document asserts, and `off` is the
    /// default `CLAUDE.md` requires. ADR 1167.
    Process,
    /// Handing a media clip's data to the host for a player — §13.2.4.2's media clip data, after
    /// `crate::media::judge` called it viable, and §13.3's sound and §13.4's movie files, over
    /// which no Table 286 stands and so the document asserts nothing (ADR 2382).
    ///
    /// **Table 286's `/TF` is the document's statement about it**, and a permission rather than a
    /// fact about the clip: "permissions that control the use of the media data", which "allow
    /// authors control over how their data are exposed to operations that could allow it to be
    /// copied". A player started on an embedded clip is handed a file, so the temporary file the
    /// entry governs is exactly what the hand-off makes. [`media`] reads it; the reader's level
    /// decides, `off` by default as every other (ADR 1961).
    ///
    /// Table 22 states no position for it — `/TF`'s own values name bit 5 where they need one —
    /// so [`Operation::bit`] answers `None`, as it does for [`Operation::Process`].
    HandOverMedia,
    /// Writing the reader's update to the file — `viewer_core`'s save — where the document's own
    /// script has declined it.
    ///
    /// **No clause of ISO 32000-2 restricts a save**; the one statement that can is XFA 3.3's, in
    /// a hybrid form whose `preSave` event sets `$event.cancelAction`, which page 402 describes
    /// as a flag whose setting "at any time before the action is consumated causes the action to
    /// abort and a cleanup process to take place". A save is the reader's own operation, so a
    /// document's script stopping it is a document's restriction on its reader, and `CLAUDE.md`
    /// makes obeying it the reader's to set at four levels with `off` the default — here, as for
    /// every other arm, rather than a refusal taken where the file is written. ADR 2763.
    ///
    /// Table 22 states no position for it, so [`Operation::bit`] answers `None`.
    Save,
    /// Choosing, in this program's interface, a viewer preference other than the one the
    /// document states — today the print scaling a print dialogue offers.
    ///
    /// ISO 32000-2 §12.2, Table 147's `/Enforce`:
    ///
    /// > An array of names of Viewer preference settings that shall be enforced by PDF processors
    /// > and that shall not be overridden by subsequent selections in the application user
    /// > interface.
    ///
    /// A document telling its reader what they may not choose is a restriction on the reader, so
    /// `CLAUDE.md` makes obeying it the reader's to set at four levels; the owner set this one's
    /// default at `warn` (`doc/questions/A834`, item 2; ADR 2840). Table 22 states no position for
    /// it, so [`Operation::bit`] answers `None`.
    OverridePreference,
    /// Changing what the document marks read-only: filling in a field that sets Table 227 bit 1,
    /// or retyping an annotation that sets Table 167 bit 7 (§12.5.3). The first is ISO 32000-2
    /// §12.7.4.1's:
    ///
    /// > If set, an interactive PDF processor shall not allow a user to change the value of the
    /// > field.
    ///
    /// The file's flag is the document limiting what its reader does, so `CLAUDE.md` makes
    /// obeying it the reader's to set at four levels, and the owner set this one's default at
    /// `on`, so that a calculated field stays out of reach until a reader chooses otherwise
    /// (`doc/questions/A1156`, ADR 4007). **One operation for both flags**, because Table 167's
    /// bit 7 row has a widget's function taken by its form field's `ReadOnly` — they are one
    /// request in two places, and a reader who turned one off and not the other would meet the
    /// same field refused or not by which of its dictionaries said so. Asked beside the edit's own
    /// operation, never instead of it: a read-only field in a document Table 22 forbids filling
    /// is two restrictions. The flag depends on what scripts did, so [`asserted`] never returns
    /// it; [`read_only`] does. Table 22 states no position for it.
    ChangeReadOnly,
    /// Switching an optional content group a configuration locks — §8.11.4.3's Table 99
    /// `/Locked`:
    ///
    /// > An array of optional content groups that shall be locked when this configuration is
    /// > applied. The state of a locked group cannot be changed through the user interface of an
    /// > interactive PDF processor.
    ///
    /// A document deciding which layers its reader may switch is a restriction on the reader,
    /// four levels and `off` by default like the others (`doc/questions/A1156`, ADR 4008). The
    /// document's own actions are not the user interface and are not asked: §12.6.4.13's
    /// `SetOCGState` switches a locked group whatever the level. [`locked`] states it.
    SwitchLockedLayer,
    /// Making a change a certifying signature does not allow, whatever the change is — §12.8.2.2's
    /// Table 257:
    ///
    /// > No changes to the document shall be permitted; any change to the document shall invalidate
    /// > the signature.
    ///
    /// Asked beside the change's own operation, as [`Self::ChangeReadOnly`] is, and at a level of its
    /// own, since what is lost is somebody else's signature and not a wish of the document's maker:
    /// `ask` as delivered (ADR 11520). [`breaking`] states it.
    BreakCertification,
}

impl Operation {
    /// The verb, for a sentence a host words about it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FillInForm => "filling in a form field",
            Self::Annotate => "adding an annotation",
            Self::Print => "rendering a page",
            // Table 22 bit 12's own subject, in a sentence a host can put after "this document
            // does not permit": the fidelity rather than the printing.
            Self::PrintFaithfully => "printing at full quality",
            Self::Extract => "extracting from the document",
            Self::Modify => "modifying the document",
            Self::Assemble => "assembling a document out of these pages",
            // §12.11.6's own verb, so that the sentences a host words around it — "… was not
            // done", "… is waiting on your answer" — say what the clause says.
            Self::Process => "continuing to process this document",
            Self::HandOverMedia => "handing a media clip to a player",
            Self::Save => "saving the document",
            Self::OverridePreference => "changing a viewer preference the document enforces",
            Self::ChangeReadOnly => "changing what the document marks read-only",
            Self::SwitchLockedLayer => "switching a layer the document locks",
            Self::BreakCertification => "a change that breaks a certification",
        }
    }

    /// Every operation, in the one order a policy is enumerated in.
    ///
    /// The confined window's wire, the C ABI, the batch tool's wire and a restriction list all
    /// enumerate a policy in this order, so that they cannot drift: a policy is one level per
    /// operation, and this says which operations and in what sequence (ADR 1144).
    pub const ALL: [Self; 14] = [
        Self::Extract,
        Self::Annotate,
        Self::FillInForm,
        Self::Print,
        Self::PrintFaithfully,
        Self::Modify,
        Self::Assemble,
        Self::Process,
        Self::HandOverMedia,
        Self::Save,
        Self::OverridePreference,
        Self::ChangeReadOnly,
        Self::SwitchLockedLayer,
        Self::BreakCertification,
    ];

    /// The word a person types for the operation, in every window and every tool that takes a
    /// level per operation, and the word a wire spells it as.
    ///
    /// Chosen for the reader rather than for Table 22: `copy` is what a person presses and what
    /// bit 5's own row calls it first — "\[c]opy or otherwise extract text and graphics from the
    /// document" — while [`Operation::Extract`] is named for the batch tool's verb. The batch tool
    /// takes `copy` as well, because one meaning has one word (ADR 6637).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Extract => "copy",
            Self::Annotate => "annotate",
            Self::FillInForm => "fill",
            Self::Print => "print",
            // Table 22 bit 12's subject is the *quality* of a print, so the word names that
            // rather than a second kind of printing: a person setting `print-quality:ask` is
            // asking to be told when a document wants its pages degraded.
            Self::PrintFaithfully => "print-quality",
            Self::Modify => "modify",
            Self::Assemble => "assemble",
            // §12.11.6's own noun. Not "open": the clause evaluates the requirements *before*
            // the document is processed and stops it going on, which is a wider thing than
            // opening a file and is what this level decides.
            Self::Process => "process",
            // Table 286's subject is the media clip's data, and what this level decides is whether
            // a clip goes to a player at all (ADR 1961).
            Self::HandOverMedia => "media",
            // The reader's own verb: what this level decides is whether a document's script may
            // stop the person saving (ADR 2763).
            Self::Save => "save",
            // Table 147's own word for what the entry restricts.
            Self::OverridePreference => "enforce",
            // Table 227's and Table 167's own flag name, for both (ADR 4007).
            Self::ChangeReadOnly => "read-only",
            // Table 99's entry is `/Locked` and its subject a layer (ADR 4008).
            Self::SwitchLockedLayer => "locked-layer",
            Self::BreakCertification => "certified",
        }
    }

    /// The operation a word names, if any — [`Operation::word`] read backwards.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|operation| operation.word() == word)
    }

    /// The bit that decides this operation at this security handler revision, where Table 22
    /// states one.
    ///
    /// One position rather than a set, and the revision is what chooses it: Table 22 marks bit
    /// 9 "( Security handlers of revision 3 or greater )", and at revision 2 that position is
    /// inside the range the table reserves and requires to be 1, so reading it there would turn
    /// every conforming revision-2 document into one that permits form filling — including the
    /// clause's own example, whose `/P` of -44 "disallows modifying the contents and
    /// annotations". Bit 9 is also the only one of the five whose row grants "even if bit 6 is
    /// clear", which is why filling in is the one operation two bits can grant.
    ///
    /// `None` for [`Operation::Process`], and that is a reading of Table 22 rather than a hole in
    /// this match: every position the table states is about what a reader does to a document it
    /// has open, and §12.11.6 is about whether the document is processed at all. A security
    /// handler withholds nothing from it.
    #[must_use]
    pub const fn bit(self, revision: u8) -> Option<Bit> {
        Some(match self {
            Self::FillInForm if revision >= 3 => Bit::FillInForm,
            Self::FillInForm | Self::Annotate => Bit::Annotate,
            // Bit 12 exists only "( Security handlers of revision 3 or greater )", and at
            // revision 2 its position is inside the range Table 22 reserves and requires to be 1
            // — the same construction bits 9 and 11 get. What it falls back to is the arm below,
            // and that is the table's own reading rather than a convenience: the revision-2 cell
            // for bit 3 is "Print the document" with no quality qualification at all, so a
            // revision-2 document that permits printing has stated nothing about fidelity and a
            // reader has nothing to withhold.
            Self::PrintFaithfully if revision >= 3 => Bit::PrintFaithfully,
            Self::Print | Self::PrintFaithfully => Bit::Print,
            Self::Extract => Bit::Extract,
            Self::Assemble if revision >= 3 => Bit::Assemble,
            Self::Modify | Self::Assemble => Bit::Modify,
            Self::Process
            | Self::HandOverMedia
            | Self::Save
            | Self::OverridePreference
            | Self::ChangeReadOnly
            | Self::SwitchLockedLayer
            | Self::BreakCertification => {
                return None;
            }
        })
    }
}

/// One reason a document gives for not permitting an operation.
///
/// Never a refusal by itself: it is what the *file* says, and what a reader does about it is
/// [`Operation`]'s caller's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restriction {
    /// §12.8.2.2's `/DocMDP`, made binding by §12.8.6's permissions dictionary.
    ///
    /// The sentence that makes it a restriction rather than a statement is §12.8.2.2.1's, in a
    /// parenthesis:
    ///
    /// > (These changes to the document shall also be prevented if the signature dictionary is
    /// > referred from the DocMDP entry in the permissions dictionary.)
    ///
    /// The level is what Table 257's `/P` states, so that a host can say which of the three the
    /// author chose.
    Certified {
        /// Table 257's `/P`, as [`Modification`] reads it.
        level: Modification,
    },
    /// §7.6.4.2's Table 22, as the security handler granted it to whoever opened the document.
    ///
    /// §7.6.4.1 is where the obligation on a reader is stated, and it is a `shall`:
    ///
    /// > PDF readers shall respect the intent of the document creator by restricting user access
    /// > to an encrypted PDF file according to the permissions contained in the file.
    ///
    /// A `shall` on a reader, and the one this module's whole shape is about: `CLAUDE.md` makes
    /// obeying it the reader's own decision, with obeying as the default and a host able to say
    /// otherwise.
    AccessDenied {
        /// The bit that would have granted this — the one that decides the operation at this
        /// document's revision, [`Operation::bit`].
        bit: Bit,
    },
    /// §12.7.5.5's signature field lock, asserted by a signature field that has been signed.
    ///
    /// > The signature field lock dictionary … contains the names of form fields whose values
    /// > shall no longer be changed after this signature has been signed.
    ///
    /// The only one of the four that is about **one field** rather than about the document, and
    /// therefore the only reason [`asserted`] needs to be told which field is being filled in.
    FieldLocked,
    /// §12.7.5.5's signature field lock dictionary, as a permission over the whole document.
    ///
    /// Table 236's `/P`, whose entry opens:
    ///
    /// > The access permissions granted for this document.
    ///
    /// **Not [`Restriction::FieldLocked`] under another name, and not
    /// [`Restriction::Certified`] either.** The lock's `/Action` and `/Fields` name *fields*
    /// whose values "shall no longer be changed"; this entry names none and states instead what
    /// may be done to the file — "\[t]he new permission applies to any incremental changes to the
    /// document following the signature of which this key is part", which is what §7.5.6's update
    /// makes. And it is a different clause from §12.8.2.2's `/DocMDP`, reached without §12.8.6's
    /// permissions dictionary, so a person told the one would not have been told the other.
    ///
    /// The level is what Table 236's `/P` states, composed over every signed lock that states one
    /// by `pdf_signature::signature::field_lock_permissions`, so that a host can say which of the
    /// three stands. ADR 1156.
    LockPermission {
        /// Table 236's `/P`, read into Table 257's own three levels.
        level: Modification,
    },
    /// §12.8.2.4's `FieldMDP` transform, asserted by a signature that names this field.
    ///
    /// > The FieldMDP transform method shall be used to detect changes to the values of a list of
    /// > form fields.
    ///
    /// **Not [`Restriction::FieldLocked`] under another name, and the difference is the whole
    /// reason it is its own variant.** §12.7.5.5's lock is a prohibition — the field's value
    /// "shall no longer be changed" — while this clause states a *consequence*, in the sentence
    /// addressed to the author who asks for it: "any modifications to specific form fields shall
    /// invalidate that recipient's signature". A person is owed which of the two they are being
    /// told, because one says the document forbids the edit and the other says the edit costs a
    /// signature; a reader who would accept the second may well refuse the first.
    ///
    /// The two arrive together on a document written the way §12.8.2.4 tells a writer to write
    /// one, because Table 259's entries "shall be copied from the corresponding fields in the
    /// signature field lock dictionary" — and [`asserted`] then returns both, which is §12.8.6's
    /// composition rule doing its job rather than a duplicate.
    FieldCovered,
    /// §12.5.3's Table 167 bit 10, asserted by the annotation being edited or the field being filled.
    ///
    /// > LockedContents … If set, do not allow the contents of the annotation to be modified by
    /// > the user. This flag does not restrict deletion of the annotation or changes to other
    /// > annotation properties, such as position and size.
    ///
    /// **Bit 8 is the one that sounds like this and is not**, and the difference is the table's own
    /// rather than a reading of it: `Locked` is "do not allow the annotation to be deleted or its
    /// properties (including position and size) to be modified by the user", and its row ends
    /// "\[h]owever, this flag does not restrict changes to the annotation's contents, such as the
    /// value of a form field". So an annotation carrying bit 8 and not bit 10 may be typed into;
    /// bit 8 is [`Restriction::AnnotationPropertiesLocked`], asked of a deletion or a move.
    ///
    /// That same sentence is why a field is asked too: a widget's contents include its field's
    /// value, so [`Operation::FillInForm`] asserts this where a widget of the field being filled
    /// sets bit 10 (ADR 3415).
    AnnotationLocked,
    /// §12.5.3's Table 167 bit 8, `Locked`, asserted by an annotation being deleted or moved.
    ///
    /// > (PDF 1.4) If set, do not allow the annotation to be deleted or its properties (including
    /// > position and size) to be modified by the user.
    ///
    /// [`Restriction::AnnotationLocked`]'s twin, and the two rows each say what the other does not
    /// restrict, so neither is asked of the other's edits: bit 10's "does not restrict deletion
    /// of the annotation or changes to other annotation properties, such as position and size".
    /// Asserted against [`Operation::Annotate`] by [`locked_in_place`], beside what [`asserted`]
    /// says of the document, so that one level decides both (ADR 8125).
    AnnotationPropertiesLocked,
    /// Requirements §12.11.3's threshold does not admit a penalty for, as §12.11.6 states it:
    ///
    /// > If requirements cannot be met, as determined by the computation of the penalty value as
    /// > described in 12.11.3, "Requirement penalty values", then the processing of the document
    /// > shall not continue.
    ///
    /// **The only reason here that names no party**: the other six are a security handler's, an
    /// author's or a signer's statement about what this reader may do, and this one is the
    /// document saying it needs something this program has not got. It is a restriction all the
    /// same, because what the clause does about it is withhold the document.
    ///
    /// The number is carried so that a person being asked can see how far over the line the
    /// document is rather than only that it is.
    RequirementsUnmet {
        /// What [`crate::requirements::penalty_total`] came to — a total that passed
        /// [`crate::requirements::PENALTY_LIMIT`].
        penalty: u32,
    },
    /// Table 286's `/TF`, which withholds the temporary file a player handed the clip would need.
    ///
    /// The value is carried so that a person is told which of the table's four the author chose:
    /// `TEMPNEVER` withholds it outright, and `TEMPEXTRACT` and `TEMPACCESS` only where §7.6.4.2's
    /// bit 5 withholds extraction. [`media`] is the reading.
    MediaTemporaryFile {
        /// The value Table 286 states, its default and unrecognised values read as `TEMPNEVER`.
        value: crate::media::TemporaryFile,
    },
    /// An XFA form's `preSave` script that set `$event.cancelAction`, a flag whose setting "at any
    /// time before the action is consumated causes the action to abort and a cleanup process to
    /// take place" (XFA 3.3 page 402).
    ///
    /// The document's own script, then, stating that the save it was told of should not happen —
    /// asserted only against [`Operation::Save`], and only by the activation that ran the
    /// `preSave` events of the save being asked about, which is why nothing in [`asserted`]
    /// produces it: the caller that ran them is the only one that knows (ADR 2763).
    SaveCancelled,
    /// An XFA form's `prePrint` script that set `$event.cancelAction`, the flag page 399 says
    /// cancels "whatever action fired the event" — the document declining its reader's print.
    ///
    /// Asserted only against [`Operation::Print`], by the caller that ran the `prePrint` events
    /// of the print being asked about, for [`Self::SaveCancelled`]'s reason (ADR 2777).
    PrintCancelled,
    /// An XFA form's validations before a print, which its `config` asks for with page 1340's
    /// `prePrint`, failing at the level `error`: page 1340 has such a failure cancel every pending
    /// action but a save — the document declining its reader's print until its fields are valid.
    ///
    /// Asserted only against [`Operation::Print`], by the caller that ran
    /// [`crate::xfa::before_print`] for the print being asked about, for [`Self::SaveCancelled`]'s
    /// reason (ADR 7182).
    PrintInvalid,
    /// An XFA form's `preOpen` script that set `$event.cancelAction` under the opening of a
    /// drop-down choice list, the flag page 399 says cancels "whatever action fired the event" —
    /// the document declining to show its reader the choices of a field the reader is filling in
    /// (XFA 3.3 page 392).
    ///
    /// Asserted only against [`Operation::FillInForm`], by the caller that ran the `preOpen`
    /// events of the opening being asked about, for [`Self::SaveCancelled`]'s reason (ADR 2791).
    OpeningCancelled,
    /// §12.2's Table 147 `/Enforce` names `/PrintScaling`, the one name Table 148 defines:
    ///
    /// > This name may appear in the Enforce array only if the corresponding entry in the viewer
    /// > preferences dictionary ("Table 147 - Entries in a viewer preferences dictionary")
    /// > specifies a valid value other than AppDefault .
    ///
    /// Asserted against [`Operation::OverridePreference`] only, and only where
    /// [`crate::viewer_preferences::ViewerPreferences::enforce_print_scaling`] holds, which
    /// applies that condition (ADR 2840).
    PrintScalingEnforced,
    /// §12.7.4.1's Table 227 bit 1, `ReadOnly`, on the field being filled in — in the file, or
    /// as a script or an import of the form's data set it (ADRs 1603, 3965). Asserted against
    /// [`Operation::ChangeReadOnly`] by [`read_only`] (ADR 4007).
    FieldReadOnly,
    /// §12.5.3's Table 167 bit 7, `ReadOnly`, on the annotation being retyped:
    ///
    /// > If set, do not allow the annotation to interact with the user.
    ///
    /// Asserted against [`Operation::ChangeReadOnly`] by [`read_only`] (ADR 4007).
    AnnotationReadOnly,
    /// §8.11.4.3's Table 99 `/Locked`, naming the group being switched. Asserted against
    /// [`Operation::SwitchLockedLayer`] by [`locked`] (ADR 4008).
    LayerLocked,
}

/// What a field's or an annotation's own read-only flag asserts against
/// [`Operation::ChangeReadOnly`], as the view state stands.
///
/// Not part of [`asserted`], because the flag is not the file's alone: a script's `readonly` and
/// an import's Table 249 flags are the document changing its own flag, and both are the view
/// state's (ADRs 1603, 3965). The caller hands the list to [`Level::verdict`] at the reader's
/// level for [`Operation::ChangeReadOnly`], as [`media`]'s caller does (ADR 4007).
///
/// A field is read-only where any of its widgets is, since §12.7.4.1 shares one value between
/// them; an annotation is read-only where its own `/F`, as a script left it, sets bit 7.
#[must_use]
pub fn read_only(
    document: &Document,
    view: &crate::view::ViewState,
    field: Option<&crate::view::QualifiedName>,
    annotation: Option<pdf_syntax::ObjectId>,
) -> Vec<Restriction> {
    let mut out = Vec::new();
    if field.is_some_and(|field| view.field_read_only(document, field)) {
        out.push(Restriction::FieldReadOnly);
    }
    if annotation.is_some_and(|annotation| view.annotation_read_only(document, annotation)) {
        out.push(Restriction::AnnotationReadOnly);
    }
    out
}

/// What Table 99's `/Locked` asserts against [`Operation::SwitchLockedLayer`] for one group, in
/// the configuration the view state has applied.
///
/// Not part of [`asserted`] for [`read_only`]'s reason: which configuration is applied is the view
/// state's (ADR 4008).
#[must_use]
pub fn locked(view: &crate::view::ViewState, group: pdf_syntax::ObjectId) -> Vec<Restriction> {
    if view.group_locked(group) {
        vec![Restriction::LayerLocked]
    } else {
        Vec::new()
    }
}

/// What Table 167's bit 8 asserts against [`Operation::Annotate`] for a deletion or a move of
/// these annotations, as the view state stands: [`Restriction::AnnotationPropertiesLocked`] once
/// where any of them sets it.
///
/// Not part of [`asserted`], because [`asserted`]'s annotation is the one whose *contents* are
/// being changed, and bit 8 "does not restrict changes to the annotation's contents"; and because
/// an import's `/F` change and an annotation this session added are the view state's (ADR 8125).
/// Every annotation a deletion takes with it — its popup, its replies — is asked, since each is
/// an annotation deleted.
#[must_use]
pub fn locked_in_place(
    document: &Document,
    view: &crate::view::ViewState,
    annotations: &[pdf_syntax::ObjectId],
) -> Vec<Restriction> {
    if annotations
        .iter()
        .any(|annotation| view.annotation_locked_in_place(document, *annotation))
    {
        vec![Restriction::AnnotationPropertiesLocked]
    } else {
        Vec::new()
    }
}

/// What §13.2.4.2's Table 286 `/TF` asserts against [`Operation::HandOverMedia`] in this document.
///
/// > (TEMPNEVER) Never allowed. (TEMPEXTRACT) Allowed only if the document permissions allow
/// > content extraction; when bit 5 of the user access permissions (see "Table 22 - Standard
/// > security handler user access permissions") is set. (TEMPACCESS) Allowed only if the document
/// > permissions allow content extraction, including for accessibility purposes; when bits 5 or 10
/// > of the user access permissions (see "Table 22 - Standard security handler user access
/// > permissions") are set, or both. (TEMPALWAYS) Always allowed.
///
/// **Bit 10 grants nothing here**, on §7.6.4.2's Table 22 row for it: "Not used. This bit was previously
/// used to determine whether content could be extracted for the purposes of accessibility, however,
/// that restriction has been deprecated in PDF 2.0. PDF readers shall ignore this bit" — so
/// `TEMPACCESS` and `TEMPEXTRACT` read the same bit. A document no security handler protects
/// withholds no extraction, so both are allowed there.
#[must_use]
pub fn media(document: &Document, value: crate::media::TemporaryFile) -> Vec<Restriction> {
    use crate::media::TemporaryFile;
    let allowed = match value {
        TemporaryFile::Never => false,
        TemporaryFile::Always => true,
        TemporaryFile::Extract | TemporaryFile::Access => document
            .permissions()
            .is_none_or(|permissions| withheld(permissions, Operation::Extract).is_none()),
    };
    if allowed {
        Vec::new()
    } else {
        vec![Restriction::MediaTemporaryFile { value }]
    }
}

/// Every restriction this document asserts against this operation.
///
/// Empty means nothing in the file withholds it — which is the answer for a document that is not
/// encrypted and states no `/Perms`, and for 963 of the 973 corpus documents that open
/// (`tests/restrictions.rs`'s census).
///
/// # What is read
///
/// §12.8.6's `/Perms /DocMDP` first, because it applies whether or not the document is encrypted
/// — the clause says these permissions "do not require that the document be encrypted" — and
/// then §7.6.4.2's Table 22, which applies only where a security handler granted anything, and
/// last the two that name a field: §12.7.5.5's signature field lock and §12.8.2.4's `FieldMDP`
/// transform, which a conforming writer states as copies of each other and which are therefore
/// both returned where a document states both.
///
/// # `field` and `annotation`
///
/// The fully qualified name (§12.7.4.2) of the field being filled in, and the object of the
/// annotation being changed — each `None` for every operation that names no such thing. Two of the
/// clauses restrict the *document*, one restricts a named field and one a named annotation, so the
/// verb alone cannot decide it; a `Some` an operation's clause does not read is ignored rather than
/// made an error.
#[must_use]
pub fn asserted(
    document: &Document,
    operation: Operation,
    field: Option<&str>,
    annotation: Option<pdf_syntax::ObjectId>,
) -> Vec<Restriction> {
    asserted_of(
        document,
        operation,
        field.map(crate::view::QualifiedName::parse).as_ref(),
        annotation,
    )
}

/// [`asserted`] of an operation whose result is this document, updated, rather than another file
/// written beside it.
///
/// **The one operation the two differ on is [`Operation::Assemble`]**, because it is the one that
/// is performed both ways. A split leaves the signed bytes where they were, and no level of
/// §12.8.2.2's Table 257 speaks to it. A page taken out of the document, put into it or replaced
/// in it by §7.5.6's incremental update is a change to the document, and neither form filling, a
/// page template, signing nor an annotation — so all three levels withhold it, exactly as they
/// withhold [`Operation::Modify`], and it is asked of them as that. §12.8.2.2's first level:
///
/// > No changes to the document shall be permitted; any change to the document shall invalidate
/// > the signature.
///
/// §7.6.4.2's Table 22 is asked as [`asserted`] asks it, of bit 11, which names inserting and
/// deleting pages and grants them "even if bit 4 is clear" (ADR 9695).
#[must_use]
pub fn asserted_in_place(document: &Document, operation: Operation) -> Vec<Restriction> {
    let mut out = if operation == Operation::Assemble {
        certified(document, Operation::Modify)
    } else {
        Vec::new()
    };
    out.extend(asserted_of(document, operation, None, None));
    out
}

/// What the document's certification asserts against a change made by `operation`, in it — an edit of
/// its pages among them, as [`asserted_in_place`] reads one — for a caller that asks
/// [`Operation::BreakCertification`]'s level beside the operation's own (ADR 11520). Empty where the
/// change is one Table 257 permits, or no change.
#[must_use]
pub fn breaking(document: &Document, operation: Operation) -> Vec<Restriction> {
    match operation {
        Operation::Assemble => certified(document, Operation::Modify),
        change if certification_binds(change) => certified(document, change),
        _ => Vec::new(),
    }
}

/// Every restriction this document asserts against §12.7.8.3.3's pages, instantiated in it from
/// page templates by an import.
///
/// §7.6.4.2's Table 22 is asked as [`asserted`] asks it of [`Operation::Assemble`]: bit 11 names
/// inserting pages. §12.8.2.2's Table 257 is not asked as [`asserted_in_place`] asks it, because its
/// second level names this one way of adding a page beside filling in forms and permits both:
///
/// > 2 Permitted changes shall be filling in forms, instantiating page templates, and signing;
/// > other changes shall invalidate the signature.
///
/// So the certification's answer here is the one it gives [`Operation::FillInForm`] (ADR 10040).
#[must_use]
pub fn asserted_of_template_pages(document: &Document) -> Vec<Restriction> {
    let mut out = certified(document, Operation::FillInForm);
    out.extend(asserted_of(document, Operation::Assemble, None, None));
    out
}

/// What the two certification sources assert against `operation`.
fn certified(document: &Document, operation: Operation) -> Vec<Restriction> {
    let mut out = Vec::new();
    if let Some(level) = pdf_signature::signature::permissions(document).doc_mdp
        && !certification_permits(level, operation)
    {
        out.push(Restriction::Certified { level });
    }
    // §12.7.5.5's Table 236 `/P` next, and beside the entry above rather than beside the field
    // lock it shares a dictionary with: both state a permission over the whole document in the
    // same three levels, and the `/P`'s own words put them in one regime — "[i]f MDP permission
    // is already in effect … the number shall specify permissions less than or equal to the
    // permissions already in effect". Each refuses on its own, which is §12.8.6's composition
    // rule: a permission needs every handler that speaks to it (ADR 1156).
    if let Some(level) = pdf_signature::signature::field_lock_permissions(document)
        && !certification_permits(level, operation)
    {
        out.push(Restriction::LockPermission { level });
    }
    out
}

/// [`asserted`] of a field named as a field tree holds its name, which a host hands back from an
/// answer: the name's text is made only where a signature's lock lists fields to compare it with
/// (ADR 4933).
fn asserted_of(
    document: &Document,
    operation: Operation,
    field: Option<&crate::view::QualifiedName>,
    annotation: Option<pdf_syntax::ObjectId>,
) -> Vec<Restriction> {
    let mut out = Vec::new();
    // **The two certification sources are asked only where one of them can bind**, which is
    // `CLAUDE.md` principle 2 applied where it bites: `field_lock_permissions` walks §12.7.4's
    // field tree, and [`Operation::Process`] is asked once per document *open*, so a walk that
    // could not change the answer would be on the launch path. [`certification_binds`] is the
    // operation half of [`certification_permits`]'s first arm, and a test holds the two together.
    if certification_binds(operation) {
        out.extend(certified(document, operation));
    }
    if let Some(permissions) = document.permissions()
        && let Some(restriction) = withheld(permissions, operation)
    {
        out.push(restriction);
    }
    if operation == Operation::FillInForm
        && let Some(field) = field
    {
        let locks = pdf_signature::signature::field_locks(document);
        let covered = pdf_signature::signature::field_mdp(document);
        // Table 233's `/Fields` lists names as text, so the name is written out to be compared
        // with them, and only where a lock lists any.
        let text = if locks.is_empty() && covered.is_empty() {
            String::new()
        } else {
            field.to_string()
        };
        if locks.iter().any(|lock| lock.covers(&text)) {
            out.push(Restriction::FieldLocked);
        }
        if covered
            .iter()
            .any(|covered| covered.selection.covers(&text))
        {
            out.push(Restriction::FieldCovered);
        }
    }
    if operation == Operation::Annotate && annotation.is_some_and(|id| locks_contents(document, id))
    {
        out.push(Restriction::AnnotationLocked);
    }
    // Bit 10 again, for a field: Table 167's bit 8 row names "the value of a form field" as one
    // of "the annotation's contents", so a field whose widget locks its contents is one a person
    // may not fill — asserted here, where the four levels attach, and never refused at the
    // keyboard (ADR 3415). Any widget of the field speaks for it, as §12.7.4.1 makes the value
    // one value shared by all of them.
    if operation == Operation::FillInForm
        && (annotation.is_some_and(|id| locks_contents(document, id))
            || field.is_some_and(|field| {
                crate::view::widgets_by_field_name(document)
                    .widgets_of(field)
                    .is_some_and(|widgets| {
                        widgets
                            .iter()
                            .any(|widget| locks_contents(document, *widget))
                    })
            }))
    {
        out.push(Restriction::AnnotationLocked);
    }
    // §12.11.6, and it is asked only of the operation it is about: the clause withholds the
    // *processing* of the document and says nothing whatever about filling in a field or copying
    // out of one that is already open. NOTE 1 is what makes that reading safe rather than narrow
    // — "there is no formal connection between the requirement type and the operation of the
    // associated feature(s)" — so a requirement is never a reason to refuse a particular verb.
    if operation == Operation::Process {
        let penalty = crate::requirements::penalty_total(document);
        if penalty > crate::requirements::PENALTY_LIMIT {
            out.push(Restriction::RequirementsUnmet { penalty });
        }
    }
    // §12.2's `/Enforce`, asked only of the operation it is about: Table 147 forbids overriding
    // a preference "by subsequent selections in the application user interface", which is a
    // reader choosing in a dialogue and nothing else a reader does (ADR 2840).
    if operation == Operation::OverridePreference
        && crate::viewer_preferences::ViewerPreferences::read(document).enforce_print_scaling
    {
        out.push(Restriction::PrintScalingEnforced);
    }
    out
}

/// Table 167 bit 10, counted from 1 as the table numbers its positions.
const LOCKED_CONTENTS: i64 = 1 << 9;

/// Whether an annotation sets Table 167's bit 10, `LockedContents`.
fn locks_contents(document: &Document, annotation: pdf_syntax::ObjectId) -> bool {
    document.value_of(annotation).as_dict().is_some_and(|dict| {
        document
            .integer_key(dict, "F")
            .is_some_and(|flags| flags & LOCKED_CONTENTS != 0)
    })
}

/// Whether any of Table 257's three levels can withhold this operation at all.
///
/// A question about the *operation* alone, answered before the document is read, because reading
/// the answer costs a walk: `pdf_signature::signature::field_lock_permissions` visits every signed
/// field §12.7.4's tree holds. The operations Table 257 says nothing about are the ones
/// [`certification_permits`] permits at every level, and the test named
/// `no_operation_is_asked_of_a_level_that_permits_it` is what keeps this from drifting away from
/// that function.
const fn certification_binds(operation: Operation) -> bool {
    match operation {
        Operation::Print
        | Operation::PrintFaithfully
        | Operation::Extract
        | Operation::Assemble
        | Operation::Process
        | Operation::HandOverMedia
        | Operation::Save
        | Operation::OverridePreference
        | Operation::ChangeReadOnly
        | Operation::SwitchLockedLayer
        | Operation::BreakCertification => false,
        Operation::Modify | Operation::FillInForm | Operation::Annotate => true,
    }
}

/// Whether Table 257's `/P` leaves room for this operation.
///
/// §12.8.2.2's Table 257 states the three levels:
///
/// > 1 No changes to the document shall be permitted; any change to the document shall invalidate
/// > the signature. 2 Permitted changes shall be filling in forms, instantiating page templates,
/// > and signing; other changes shall invalidate the signature. 3 Permitted changes shall be the
/// > same as for 2, as well as annotation creation, deletion, and modification; other changes
/// > shall invalidate the signature.
///
/// So the two operations part company at level 2, which permits the first and not the second —
/// and that is the whole of why a `/DocMDP` restriction has to name its level rather than answer
/// yes or no.
///
/// A `/P` outside 1..=3 permits, because refusing on a value Table 257 does not define would let
/// a malformed number lock a document a person is entitled to fill in.
///
/// **Reading and extracting are not changes.** Every level of Table 257 is about "changes to
/// the document", and rendering a page or copying a file out of it changes nothing, so a
/// certification withholds neither at any level; and **attaching a file is a change no level
/// permits** — it is not form filling, a page template, a signature or an annotation — so
/// [`Operation::Modify`] is withheld at all three.
///
/// **And neither is assembling a new document out of this one's pages**, which is the reading
/// [`Operation::Assemble`] gets here and it is the same reading as extracting's. Every sentence
/// of Table 257 is about a change that "shall invalidate the signature" — the signature *of this
/// document* — and a split leaves the signed bytes exactly where they were and writes a
/// different file beside them. What the new file does or does not carry of the certification is
/// its own question and not this one; Table 22's bit 11 is where a document says it does not
/// want its pages taken apart, and that bit is read. Pages assembled *into this document* are the
/// other reading, and [`asserted_in_place`] asks it.
fn certification_permits(level: Modification, operation: Operation) -> bool {
    match operation {
        // And neither is *processing* one: §12.11.6 decides whether the document is opened at
        // all, which is not a change to it, so no level of Table 257 speaks to it. Nor does
        // a save: what it writes are the edits each of which was asked about as its own
        // operation, and writing them is no further change (ADR 2763). Nor is choosing a viewer
        // preference, which changes how this program shows the document and not the document.
        Operation::Print
        | Operation::PrintFaithfully
        | Operation::Extract
        | Operation::Assemble
        | Operation::Process
        | Operation::HandOverMedia
        | Operation::Save
        | Operation::OverridePreference
        | Operation::ChangeReadOnly
        | Operation::SwitchLockedLayer
        | Operation::BreakCertification => true,
        Operation::Modify => matches!(level, Modification::Unknown(_)),
        Operation::FillInForm | Operation::Annotate => match level {
            Modification::None => false,
            Modification::FormFilling => operation == Operation::FillInForm,
            Modification::FormFillingAndAnnotation | Modification::Unknown(_) => true,
        },
    }
}

/// What Table 22 withholds from this operation, given the flags a reader was granted.
///
/// Separate from [`asserted`] because it is a pure function of the flag word and can therefore be
/// stated as arithmetic in a test: building an encrypted fixture would mean running this
/// project's own cipher to check its own reading of a table.
///
/// Three rules, in the order they are applied:
///
/// - **The owner may do anything.** §7.6.4.1: "\[o]pening the document with the correct owner
///   password should allow full (owner) access to the document."
/// - **Bit 6 grants both of the viewer's operations.** Table 22: "\[a]dd or modify text
///   annotations, fill in interactive form fields, and, if bit 4 is also set, create or modify
///   interactive form fields (including signature fields)."
/// - **Bit 9 grants the narrower one, and only from revision 3.** Table 22: "( Security handlers
///   of revision 3 or greater ) Fill in existing interactive form fields (including signature
///   fields), even if bit 6 is clear." At revision 2 that position is inside the range Table 22
///   reserves and requires to be 1, so reading it there would turn every conforming revision-2
///   document into one that permits form filling — including the clause's own example, whose
///   `/P` of -44 "disallows modifying the contents and annotations".
///
/// The other three operations each have one bit at every revision, [`Operation::bit`].
#[must_use]
pub fn withheld(permissions: Permissions, operation: Operation) -> Option<Restriction> {
    if permissions.owner {
        return None;
    }
    // Table 22 states no position for §12.11.6's processing, so a security handler withholds
    // nothing from it — see [`Operation::bit`], where the reading is.
    let bit = operation.bit(permissions.revision)?;
    let granted = match operation {
        // Bit 9's row says "even if bit 6 is clear", so either grants it.
        Operation::FillInForm if bit == Bit::FillInForm => {
            permissions.fill_forms || permissions.annotate
        }
        _ => bit.granted(permissions),
    };
    (!granted).then_some(Restriction::AccessDenied { bit })
}

/// How much of what a document asserts over its reader this program obeys — `CLAUDE.md`
/// principle 3's four levels, in the project owner's words: `off`, `on`, *ask before the
/// operation*, and *warn before the operation*.
///
/// A value a host supplies, never a default this crate chooses for it: `viewer_core` has one
/// per viewer and `pdf_transform` one per run. **Two of the four need somebody to tell**, and a
/// caller that has nobody — a pipe, a batch job — says so where it degrades them rather than
/// here; [`Level::verdict`] answers every level and a [`Verdict`] is exhaustive, so the caller
/// that cannot ask is the one that writes the arm saying what it does instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    /// The document's assertions are not consulted: the operation proceeds. The program is the
    /// reader's, and `CLAUDE.md` makes this level the one that "shall always be possible".
    Off,
    /// The operation is refused with the document's reasons.
    ///
    /// §7.6.4.1's `shall` — "PDF readers shall respect the intent of the document creator by
    /// restricting user access to an encrypted PDF file according to the permissions contained
    /// in the file" — is kept by a reader at this level.
    On,
    /// The person is asked, with the reasons, and the operation waits on the answer.
    Ask,
    /// The operation proceeds and the reasons are said afterwards.
    Warn,
}

impl Level {
    /// The word a command line takes for each, and each takes.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Ask => "ask",
            Self::Warn => "warn",
        }
    }

    /// The level a word names, if any.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "off" => Some(Self::Off),
            "on" => Some(Self::On),
            "ask" => Some(Self::Ask),
            "warn" => Some(Self::Warn),
            _ => None,
        }
    }

    /// The policy applied, once, to what the document asserts.
    ///
    /// A pure function: an empty list is [`Verdict::Proceed`] at every level, because a
    /// document that asserts nothing gives nobody anything to obey, ask about or warn of; and
    /// [`Level::Off`] is `Proceed` whatever the list holds, and drops it — the reasons were read
    /// so that the reading is one code path, and a caller at `Off` was told nothing because it
    /// asked to be told nothing.
    #[must_use]
    pub fn verdict(self, restrictions: Vec<Restriction>) -> Verdict {
        if restrictions.is_empty() {
            return Verdict::Proceed;
        }
        match self {
            Self::Off => Verdict::Proceed,
            Self::On => Verdict::Refuse(restrictions),
            Self::Ask => Verdict::Ask(restrictions),
            Self::Warn => Verdict::Warn(restrictions),
        }
    }
}

/// Reads a restriction list — `copy:ask,assemble:on`, or a bare `on` — as the levels it sets, in
/// the order it sets them.
///
/// **The one grammar of `--restrictions`, for every window and every tool** (ADRs 1144, 6637).
/// Each comma-separated entry is an operation's [`Operation::word`], a colon and a level's
/// [`Level::as_str`]; or a bare level, which sets every operation in [`Operation::ALL`] — the
/// shorthand ADR 1144 kept because `--restrictions=on` was the batch tool's spelling first. A later
/// entry for an operation replaces an earlier one, so a caller folds the pairs onto its own
/// policy in the order given. Nothing here chooses a level the list does not state: an operation
/// it does not name keeps whatever the caller's policy held.
///
/// # Errors
///
/// [`ListError`]'s variant for the first word that is wrong, whose sentence names it and the
/// words that would have been right. An empty list is [`ListError::Empty`] rather than nothing
/// set: a person who typed the flag meant something.
pub fn read_levels(list: &str) -> Result<Vec<(Operation, Level)>, ListError> {
    if list.is_empty() {
        return Err(ListError::Empty);
    }
    let level = |word: &str| {
        Level::parse(word).ok_or_else(|| ListError::NotALevel {
            word: word.to_owned(),
        })
    };
    let mut levels = Vec::new();
    for entry in list.split(',') {
        match entry.split_once(':') {
            None => {
                let every = level(entry)?;
                levels.extend(Operation::ALL.map(|operation| (operation, every)));
            }
            Some((operation, word)) => {
                let operation =
                    Operation::named(operation).ok_or_else(|| ListError::NotAnOperation {
                        word: operation.to_owned(),
                    })?;
                levels.push((operation, level(word)?));
            }
        }
    }
    Ok(levels)
}

/// Why a restriction list sets nothing, said of the word that is wrong.
///
/// Each sentence names the word and the words that would have been right, which is what a person
/// at a command line needs; a tool puts its own flag's name in front, and a window that asks
/// again asks for the one entry the variant names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    /// Nothing at all.
    #[error(
        "nothing is listed; it takes off, on, ask or warn, or an operation, a colon and one of them"
    )]
    Empty,
    /// A level the list does not take, alone or after an operation's colon.
    #[error("{word:?} is not off, on, ask or warn")]
    NotALevel {
        /// The word as it was given.
        word: String,
    },
    /// An operation the list does not name.
    #[error("{word:?} is not one of {}", Operation::ALL.map(Operation::word).join(", "))]
    NotAnOperation {
        /// The word as it was given.
        word: String,
    },
}

/// What a caller does about an operation, as [`Level::verdict`] answers it.
///
/// Exhaustive, and deliberately not `#[non_exhaustive]`: a consumer that cannot ask has to say
/// what it does with [`Verdict::Ask`], in an arm of its own, and the compiler is what holds it
/// to that. Each carrying variant holds every restriction that applied, not the first —
/// §12.8.6's composition rule, [`asserted`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Go ahead; nothing to say.
    Proceed,
    /// Go ahead, and then say these.
    Warn(Vec<Restriction>),
    /// Put these to the person and wait; go ahead only on a yes.
    Ask(Vec<Restriction>),
    /// Do not, and say why.
    Refuse(Vec<Restriction>),
}

/// The whole question in one call: what the document asserts against the operation, under the
/// level the host supplied.
///
/// [`asserted`] and then [`Level::verdict`], which is the shape every consumer follows so that
/// the policy is asked exactly once per operation, at the point the caller can still not do it.
#[must_use]
pub fn decide(
    level: Level,
    document: &Document,
    operation: Operation,
    field: Option<&crate::view::QualifiedName>,
    annotation: Option<pdf_syntax::ObjectId>,
) -> Verdict {
    level.verdict(asserted_of(document, operation, field, annotation))
}

/// [`decide`] for an operation whose result is this document, updated: [`asserted_in_place`] and
/// then [`Level::verdict`], at the same level the host set for the operation.
#[must_use]
pub fn decide_in_place(level: Level, document: &Document, operation: Operation) -> Verdict {
    level.verdict(asserted_in_place(document, operation))
}

#[cfg(test)]
mod tests {
    use super::{Bit, Level, ListError, Operation, Restriction, Verdict, read_levels, withheld};
    use pdf_syntax::Permissions;

    /// A flag word with everything granted, which each case then takes one thing away from.
    fn granted(revision: u8) -> Permissions {
        Permissions {
            owner: false,
            revision,
            print: true,
            modify: true,
            copy: true,
            annotate: true,
            fill_forms: true,
            assemble: true,
            print_faithfully: true,
        }
    }

    /// Table 22 bit 9 is a grant from revision 3 and a reserved bit before it.
    ///
    /// The standard's own example is the witness, under Table 21: "assuming revision 2 of the
    /// security handler, the value -44 permits printing and copying but disallows modifying the
    /// contents and annotations". −44 has bit 9 set — Table 22 requires positions 13 to 32 to be
    /// 1 and every conforming revision-2 word therefore sets it — so a reader that consulted it
    /// at that revision would permit exactly the filling in the example disallows.
    ///
    /// `bug900822.pdf` is the corpus's one revision-2 encrypted document and states `/P −60`,
    /// which is the same shape: bit 6 clear, bit 9 set by the reservation.
    #[test]
    fn bit_nine_only_grants_from_revision_three() {
        let mut permissions = granted(3);
        permissions.annotate = false;
        assert_eq!(withheld(permissions, Operation::FillInForm), None);
        assert_eq!(
            withheld(permissions, Operation::Annotate),
            Some(Restriction::AccessDenied { bit: Bit::Annotate }),
            "bit 9 says nothing about annotating"
        );

        permissions.revision = 2;
        assert_eq!(
            withheld(permissions, Operation::FillInForm),
            Some(Restriction::AccessDenied { bit: Bit::Annotate }),
            "at revision 2 the only bit that grants form filling is 6"
        );
    }

    /// Both bits clear withholds both operations; the owner password withholds neither.
    ///
    /// §7.6.4.1: "[o]pening the document with the correct owner password should allow full
    /// (owner) access to the document." `print_protection.pdf` is the corpus document where that
    /// matters — its `/P` of −3392 clears every bit this reads, and `1234` is its *owner*
    /// password, so a reader that honoured the flags anyway would be restricting the person the
    /// clause says has full access.
    #[test]
    fn everything_clear_withholds_both_and_the_owner_is_exempt() {
        let mut permissions = granted(4);
        permissions.annotate = false;
        permissions.fill_forms = false;
        assert_eq!(
            withheld(permissions, Operation::FillInForm),
            Some(Restriction::AccessDenied {
                bit: Bit::FillInForm
            })
        );
        assert_eq!(
            withheld(permissions, Operation::Annotate),
            Some(Restriction::AccessDenied { bit: Bit::Annotate })
        );

        permissions.owner = true;
        assert_eq!(withheld(permissions, Operation::FillInForm), None);
        assert_eq!(withheld(permissions, Operation::Annotate), None);
    }

    /// The three batch operations each read one bit, at every revision — Table 22's rows 3, 4
    /// and 5 carry no revision condition — and clearing one bit withholds one operation.
    #[test]
    fn print_extract_and_modify_each_read_their_own_bit() {
        for revision in [2, 3, 4, 6] {
            let mut permissions = granted(revision);
            permissions.print = false;
            assert_eq!(
                withheld(permissions, Operation::Print),
                Some(Restriction::AccessDenied { bit: Bit::Print })
            );
            assert_eq!(withheld(permissions, Operation::Extract), None);
            assert_eq!(withheld(permissions, Operation::Modify), None);

            let mut permissions = granted(revision);
            permissions.copy = false;
            assert_eq!(
                withheld(permissions, Operation::Extract),
                Some(Restriction::AccessDenied { bit: Bit::Extract })
            );
            let mut permissions = granted(revision);
            permissions.modify = false;
            assert_eq!(
                withheld(permissions, Operation::Modify),
                Some(Restriction::AccessDenied { bit: Bit::Modify })
            );
            assert_eq!(
                withheld(permissions, Operation::Annotate),
                None,
                "bit 6 is its own grant, carved out of bit 4 by bit 4's own row"
            );
        }
    }

    /// Every bit names its position as Table 22 numbers it, and every one reaches an operation.
    #[test]
    fn every_bit_has_its_position_and_an_operation_that_consumes_it() {
        let all = [
            Bit::Print,
            Bit::Modify,
            Bit::Extract,
            Bit::Annotate,
            Bit::FillInForm,
            Bit::Assemble,
            Bit::PrintFaithfully,
        ];
        assert_eq!(
            all.map(Bit::position),
            [3, 4, 5, 6, 9, 11, 12],
            "§7.6.4.2: the seven positions a reader shall not ignore"
        );
        for bit in all {
            let operation = bit
                .consumed_by()
                .unwrap_or_else(|| panic!("{bit:?} is a position with no operation behind it"));
            assert_eq!(
                operation.bit(4),
                Some(bit),
                "{bit:?} says {operation:?} consumes it, and the operation agrees"
            );
        }
    }

    /// Table 22's bit 12, and the revision that decides whether it exists at all.
    ///
    /// The cell is addressed to "( Security handlers of revision 3 or greater )", and at revision
    /// 2 its position is inside the range the table reserves and requires to be 1 — so reading it
    /// there would let every conforming revision-2 document withhold a fidelity it never spoke
    /// about. What it falls back to is bit 3, whose revision-2 cell is "Print the document" with
    /// no quality qualification at all.
    ///
    /// The pair with [`Operation::Print`] is what discriminates: a word that clears bit 3 and
    /// sets bit 12 withholds printing and not its fidelity, and the other way round.
    #[test]
    fn bit_twelve_is_read_from_revision_three_and_falls_back_to_bit_three_below_it() {
        let word = |print: bool, faithful: bool, revision: u8| {
            let mut permissions = granted(revision);
            permissions.print = print;
            permissions.print_faithfully = faithful;
            permissions
        };
        // Bit 3 set, bit 12 clear: printing is permitted and its fidelity is not, which is the
        // one case the cell's second sentence is written for.
        assert_eq!(withheld(word(true, false, 4), Operation::Print), None);
        assert_eq!(
            withheld(word(true, false, 4), Operation::PrintFaithfully),
            Some(Restriction::AccessDenied {
                bit: Bit::PrintFaithfully
            })
        );
        // And the other way round, which a reader consulting one bit for both would fail.
        assert_eq!(
            withheld(word(false, true, 4), Operation::Print),
            Some(Restriction::AccessDenied { bit: Bit::Print })
        );
        assert_eq!(
            withheld(word(false, true, 4), Operation::PrintFaithfully),
            None
        );
        // At revision 2 the position is reserved, so the fidelity is bit 3's answer whatever the
        // word says about position 12.
        assert_eq!(
            withheld(word(true, false, 2), Operation::PrintFaithfully),
            None
        );
        assert_eq!(
            withheld(word(false, false, 2), Operation::PrintFaithfully),
            Some(Restriction::AccessDenied { bit: Bit::Print })
        );
    }

    /// An operation the certification cannot bind is one every level of Table 257 permits.
    ///
    /// The two are separate functions because one is asked before the document is read and the
    /// other after — see `asserted`, where the first saves a walk of §12.7.4's field tree on the
    /// launch path — and a reader would rightly want to know they cannot disagree. Over every
    /// operation and every level Table 257 defines, plus a value it does not.
    #[test]
    fn no_operation_is_asked_of_a_level_that_permits_it() {
        use super::certification_binds;
        use pdf_signature::signature::Modification;
        for operation in [
            Operation::FillInForm,
            Operation::Annotate,
            Operation::Print,
            Operation::Extract,
            Operation::Modify,
            Operation::Assemble,
            Operation::Process,
            Operation::PrintFaithfully,
        ] {
            let permitted = [
                Modification::None,
                Modification::FormFilling,
                Modification::FormFillingAndAnnotation,
                Modification::Unknown(9),
            ]
            .into_iter()
            .all(|level| super::certification_permits(level, operation));
            assert_eq!(
                certification_binds(operation),
                !permitted,
                "{operation:?}: the guard and the rule disagree about Table 257"
            );
        }
    }

    /// The four levels over one list of reasons: `Off` drops it, the other three carry it, and
    /// an empty list proceeds at every level.
    #[test]
    fn a_level_is_a_pure_function_of_the_reasons() {
        let reasons = vec![Restriction::AccessDenied { bit: Bit::Modify }];
        assert_eq!(Level::Off.verdict(reasons.clone()), Verdict::Proceed);
        assert_eq!(
            Level::On.verdict(reasons.clone()),
            Verdict::Refuse(reasons.clone())
        );
        assert_eq!(
            Level::Ask.verdict(reasons.clone()),
            Verdict::Ask(reasons.clone())
        );
        assert_eq!(
            Level::Warn.verdict(reasons),
            Verdict::Warn(vec![Restriction::AccessDenied { bit: Bit::Modify }])
        );
        for level in [Level::Off, Level::On, Level::Ask, Level::Warn] {
            assert_eq!(level.verdict(Vec::new()), Verdict::Proceed);
            assert_eq!(Level::parse(level.as_str()), Some(level));
        }
        assert_eq!(Level::parse("maybe"), None);
    }

    /// 2316-R12: the one grammar is pairs, or a bare level for every operation, read in order so
    /// that a later entry for an operation replaces an earlier one when a caller folds them.
    #[test]
    fn a_restriction_list_is_pairs_or_a_bare_level_for_every_operation() {
        assert_eq!(
            read_levels("copy:ask,assemble:on"),
            Ok(vec![
                (Operation::Extract, Level::Ask),
                (Operation::Assemble, Level::On)
            ])
        );
        let mut every: Vec<_> = Operation::ALL
            .into_iter()
            .map(|operation| (operation, Level::Warn))
            .collect();
        assert_eq!(read_levels("warn"), Ok(every.clone()));
        every.push((Operation::Extract, Level::Off));
        assert_eq!(read_levels("warn,copy:off"), Ok(every));
    }

    /// 2316-R12: each word the grammar does not take is refused by name, and the sentence names
    /// what would have been right. `extract` is not a second word for copying: the operation's
    /// word is `copy` in every tool.
    #[test]
    fn a_restriction_list_refuses_each_wrong_word_by_name() {
        assert_eq!(read_levels(""), Err(ListError::Empty));
        for (list, word, refused) in [
            ("maybe", "maybe", "is not off, on, ask or warn"),
            ("copy:maybe", "maybe", "is not off, on, ask or warn"),
            ("copy:on,", "", "is not off, on, ask or warn"),
            (
                "extract:on",
                "extract",
                "is not one of copy, annotate, fill",
            ),
            (
                "copy:on,assemble",
                "assemble",
                "is not off, on, ask or warn",
            ),
        ] {
            let error = read_levels(list).expect_err(list);
            let sentence = error.to_string();
            assert!(
                sentence.starts_with(&format!("{word:?} ")),
                "{list}: {sentence}"
            );
            assert!(sentence.contains(refused), "{list}: {sentence}");
        }
        assert!(
            ListError::Empty
                .to_string()
                .contains("off, on, ask or warn"),
            "the empty list's sentence names the levels"
        );
    }

    /// Every operation is listed once, and its word is its own and names it back.
    #[test]
    fn every_operation_has_one_word_that_names_it() {
        let mut words: Vec<_> = Operation::ALL.map(Operation::word).to_vec();
        for operation in Operation::ALL {
            assert_eq!(Operation::named(operation.word()), Some(operation));
        }
        words.sort_unstable();
        words.dedup();
        assert_eq!(
            words.len(),
            Operation::ALL.len(),
            "two operations share a word"
        );
        assert_eq!(Operation::named("extract"), None);
    }
}
