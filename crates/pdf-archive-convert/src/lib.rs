//! `pdf-archive-convert` — one document converted to a stated part and level of ISO 19005 (PDF/A).
//!
//! # Provenance, and the one rule about quotation
//!
//! ISO 19005-2:2011 and ISO 19005-4:2020 are licensed to a single reader
//! (`doc/questions/A16`), so **nothing here quotes them**: a requirement is named by the
//! identifier `pdf-archive` gives it and cited by clause, and a reader who needs the sentence
//! opens `doc/pdfa/` at the clause. ISO 32000-2 is quoted normally, because `doc/md/` carries it
//! and `tools/conformance` checks the quotation. A section sign marks a clause of ISO 32000-2 and
//! nothing else.
//!
//! # Three stages, and the middle one is the product
//!
//! `doc/pdf-a-conversion-limits.md` is this verb's specification of behaviour, and its shape is
//! why converting is not one operation:
//!
//! 1. **Validate.** `pdf_archive::check` holds the document to the target and answers a
//!    requirement at a time. Nothing here re-reads the standard: the validator is the reading.
//! 2. **Decide.** Each requirement the document *failed* gets one of three answers, and they are
//!    three different things rather than three degrees of one thing — sections 2, 3 and 4 of
//!    `doc/pdf-a-conversion-limits.md` are a refusal, an authorised loss and a default.
//!    [`Decision`] is that answer, `decision::REMEDIES` is the table it comes from, and
//!    everything else in this module hangs off it.
//! 3. **Apply.** The rewrites the decisions call for, through the serializer this tree already
//!    has, and then **the output is validated again**. A file leaves this verb only if it
//!    conforms; anything less is refused, with the requirements it would still have failed
//!    named, and a requirement its *source* met is named again as the worse case. That is what
//!    makes the report's claim about the output a measurement rather than a promise, and it is
//!    what catches the cases the decision table cannot see.
//!
//! ADR 0947 has the argument for all three, and for the two rules the whole verb rests on:
//! nothing is changed that no failed requirement asked for, and no file is written that does not
//! conform.
//!
//! # What this verb does and what it refuses
//!
//! The mechanical rewrites of `doc/pdf-a-conversion-limits.md` section 4.7, the two section 4
//! *defaults* without which almost no real document can be made to conform at all — **the output
//! intent** (section 4.1) and **the identification schema** (section 4.2) — the appearance
//! stream section 4.4 makes the third of them, and, for the four targets past PDF/A-2b,
//! everything each of them adds that the file itself already evidences:
//!
//! - **Every target** (section 4.4): an `/AP` whose `/N` names a form `XObject` constructed from
//!   the entries the annotation's own subtype clause states. `doc/questions/A21` allows it on
//!   condition that every appearance written is reported, which [`Conversion::appearances`] is.
//! - **Level U** (section 4.3): a `/ToUnicode` `CMap` derived from a font's own encoding, by
//!   ISO 32000-2 §9.10.2's second method. `to_unicode`.
//! - **Level A** (section 5.1): `/MarkInfo` with `/Marked true`, where the file already carries
//!   the structure tree that flag is a claim about. **The tree itself is never invented.**
//! - **PDF/A-4f and PDF/A-4e** (ISO 19005-4 section 6.9, Annexes A.2 and B.4): an embedded file's
//!   `/F` and `/UF`, each written from the other, and its `/AFRelationship` written as §7.11.3's
//!   Table 43 own default.
//! - **Every target** (section 4.9): the font programs. A font a content stream renders and the
//!   file does not embed gains one of the faces this program ships — `doc/questions/A47` makes
//!   that the default, because a file whose font is not embedded has no appearance of its own —
//!   and an embedded program whose stated advances disagree with its own font dictionary has the
//!   *program's* numbers restated. Never the dictionary's: §9.2.4 makes those what positions the
//!   glyphs, so section 4.9 calls restating them never and `tests/archive_corpus.rs` checks over
//!   the whole corpus that no width ever changed. `fonts` is both halves, and
//!   `--no-substitute` is section 4.9's flag for the curator who would rather be told.
//!
//! **And the losses a caller authorises before the run** (section 3), because a batch tool has
//! nobody to ask: `--authorise metadata-property` takes out an XMP property whose own predefined
//! schema does not define the value it holds (section 3.9), `--authorise annotation-printing`
//! gives an annotation stating no flags the `Print` bit ISO 19005 requires (section 3.7),
//! `--authorise jpeg2000-colour-fallback` keeps only the colour space specification a JPEG 2000
//! image uses, dropping the ones the part directs a processor to ignore (`jpeg2000`),
//! `--authorise forbidden-annotation` takes an annotation of a subtype ISO 19005 does not admit
//! off the page it was on and everything it carried with it (section 3.2, `doc/adr/1099`), and
//! `--authorise signature-assertion` lets a signed source be rewritten at all — every signature
//! loses its value and keeps its field and appearance, and the report names each one, its
//! signer, its time and what verifying it over the source found (section 3.6, `signatures`).
//! Each names in the report exactly what it did — [`Conversion::removed`],
//! [`Conversion::removed_annotations`], [`Conversion::signatures`] and the flag's own count —
//! because a loss nobody can see afterwards is the failure section 3 exists against.
//!
//! **And the one of those a `preserve` remedy makes smaller.** An annotation's normal appearance
//! is a form `XObject` the *producer* wrote, and §12.5.5 fixes where a reader draws it — so `remedy
//! = "preserve"` at either section 6.3.1 site puts those marks back where they were, on the
//! producer's own page under §12.5.5's own matrix (`doc/adr/1123`), or on a page this conversion
//! appends where one of that ADR's two refusals sends them (`doc/adr/1099`, the fallback).
//!
//! **Everything else is refused by name**: the fonts section 4.9 cannot answer — a composite font
//! nothing embedded (section 2.1), a page that draws a glyph its own embedded program has not got
//! (section 2.2), and a document needing a face this program does not ship (`doc/questions/A47`'s
//! *refuse rather than guess*) — the structure tree and the role map (section 5.1), a
//! `/ToUnicode` entry no code in the file evidences (section 4.3),
//! encryption (section 3.5), an embedded file that would itself have to be converted
//! (section 3.1), `/Info` reconciliation and the extension schemas a producer's private XMP
//! property needs (section 4.2's other halves). A document needing one of those is told which
//! requirement, at which clause, this converter cannot meet — and no file is written. A stub that
//! wrote one anyway would be producing a file wearing a conformance claim it had not earned,
//! which is the failure section 7 of that document exists to prevent.
//!
//! **And "cannot meet" is two different sentences**, which `decision::refused_by_name_rows` exists
//! to keep apart: a slice this converter still owes, and an act it will never perform. A user
//! told the first comes back tomorrow for the same answer if it was really the second.
//!
//! # The report is an output, not a log
//!
//! `doc/adr/0927`: the owner's four permissions to write something a producer did not — `A18`,
//! `A21`, `A48`, `A50` — all carry one condition, that **what was written is reported**, named
//! per document rather than inferable from a diff. `A18` is the first of the four this verb
//! exercises, and its condition is why [`Decision::Stated`] exists as a variant of its own: an
//! output intent loses nothing and all the same changes what every device colour in the file
//! means to a conforming reader, so the sentence saying so travels with the decision rather than
//! being left to a caller to remember. [`Conversion`] is the report, and it reaches a caller
//! through [`Converted::conversion`] whether or not a file was written.
//!
//! # The files, and the seam each is on
//!
//! The three stages are the seam, because they are three different kinds of work over the same
//! document, and a file that held two of them could not be read without reading both:
//!
//! | file | one responsibility |
//! |---|---|
//! | `decision` | the decision table and the five answers a failed requirement can get |
//! | `numbered` | an object number for each dictionary a repair edits and the source wrote inside its parent |
//! | `prepare` | what a decision needs built from the document before it can be taken |
//! | `rewrite` | the rewrites themselves, one object at a time, and the serializer walk |
//! | `to_unicode` | the `/ToUnicode` `CMap` a font's own encoding derives, and what it cannot |
//! | `fonts` | the face a font that embedded none is given, and the advances restated in it |
//! | `signatures` | every signature the source carries, verified over the source and named before its value goes |
//! | `remedies` | what the *operator's* configuration answered, carried out over one document |
//! | `report` | what was decided and done, worded for a person and for `--json` |
//! | this file | the three stages in order, the plan they run from, and the output's version |
//!
//! # One cost, stated
//!
//! The output is assembled in memory before it reaches the sink, because stage 3 validates what
//! it wrote and a validator needs a document rather than a stream of bytes. So this verb's peak
//! is the whole output file, where every writer of `pdf-transform` hands the sink an `Arc` and
//! keeps nothing. That is the price of the re-validation, and the re-validation is what the
//! verdict rests on.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod accessibility;
mod actions;
mod actual_text;
mod annotation_blends;
mod as_drawn;
mod as_pictures;
mod ascii_data;
mod attach;
mod attached_pdfs;
mod base;
mod base_font_names;
mod base_standard;
mod boundaries;
mod carried_transfer;
mod census;
mod cid_keyed_programs;
mod cmaps;
mod collections;
mod compact_layout;
mod compact_reals;
mod component_counts;
mod config;
mod configuration_names;
mod content_edits;
mod cover_sheet;
mod decision;
mod decisions;
mod default_gray;
mod default_rgb;
mod derived;
mod destination;
mod drawn;
mod drawn_twice;
mod duplicate_profiles;
mod encoding_cmaps;
mod envelope;
mod every_page;
mod extension_container;
mod external;
pub mod facts;
mod fallback;
mod fenced;
mod font_files;
mod font_maps;
mod font_subtypes;
mod font_widths;
mod fonts;
mod form_data;
mod halftones;
mod header;
mod hexadecimal;
mod hidden_for_good;
mod icc;
mod in_place;
mod inks;
mod inline_filters;
mod inline_smoothing;
mod integer_reals;
mod jpeg2000;
mod languages;
mod larger_units;
mod limits;
mod lowering;
mod nesting;
mod numbered;
mod overprint;
mod page_colours;
mod page_profiles;
mod parent_tree;
mod prepare;
mod preserve;
mod press;
pub mod profiles;
mod protection;
mod reader_resources;
mod recovered;
mod redrawn;
mod rejected_destination;
mod relocated_by_default;
mod remedies;
mod removed_structure;
mod report;
mod rewrite;
mod roles;
mod settle;
mod sfnt_format;
mod shown_alternates;
mod shown_fonts;
mod signatures;
mod site_answers;
mod sites;
mod smoothing;
mod spot_separation;
mod statement;
mod structure_destinations;
mod supplied_cmyk;
mod tagged;
mod to_unicode;
mod toml;
mod transcode;
mod transfer;
mod type1_format;
mod type3_glyphs;
mod type3_widths;
mod undecodable;
mod unjudged;
mod unreferenced;
mod unshown_programs;
mod xfdf;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;

use pdf_archive::{Outcome, Target, Verdict};
use pdf_model::Pages;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Version};

use pdf_transform::json::Value;
use pdf_transform::pattern::{Fill, Pattern};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{
    Budget, Declined, Opened, Operation, Origin, Output, Policy, Refusal, Report, Sinks, Source,
    Warning,
};

pub use actions::RemovedAction;
pub use actual_text::RemovedActualText;
pub use as_drawn::WrittenRun;
pub use as_pictures::{Carried, DocumentAsPictures, Files, Ways};
pub use ascii_data::AsciiDataRestated;
pub use base::ReadFrom;
pub use base_standard::DamagedDataRestated;
pub use boundaries::RemovedBoundary;
pub use census::{Kind, Standing, census, standing, unconsidered};
pub use cmaps::EmbeddedCMap;
pub use config::{
    AdmittedElsewhere, AnnotationFlagAnswers, ConfigError, Configuration, Coverage, Departure,
    Derivation, Kind as RemedyKind, Original, Placement, Preservation, Resolution, RoleMapPreset,
    Site, SiteRefusal, SiteShape, Skipped, Statement, Supplied, Supply, UNTRUSTED_INPUT_WARNING,
    Unbuilt, Unmapped, Winner, WriteModeSource, sites,
};
pub use decision::{
    Authorisations, Because, Cause, Conditional, Decision, Loss, Losses, answered, conditional,
    refused_by_name,
};
pub use drawn_twice::{PageDrawnTwice, TransferEvidence, WithoutTheFunction};
pub use envelope::{Envelope, Enveloped, MOST_ENCLOSED_BYTES, Unconvertible};
pub use fallback::Fallback;
pub use fonts::{
    CjkPack, Collection, DOTS_PER_INCH, Described, FaceAuthority, Fitting, FixedGroup, FixedGroups,
    LgcFace, LgcPack, MAX_GROUP_NAME_CHARS, MAX_GROUPS_NAMED, MAX_MISSING_NAMED, MAX_TEXT_CHARS,
    MachineFaceLeft, MetricRoute, PackFiles, PackGap, PhotographedPage, RestatedFont,
    SubstitutedFont,
};
pub use halftones::{
    PRESERVED_HALFTONE_NAME, PRESERVED_HALFTONE_ORIGIN, PRESERVED_THRESHOLD_SCREEN,
};
pub use in_place::{ProxiedReference, ShownAnnotation};
pub use languages::RestatedLanguage;
pub use larger_units::RestatedPage;
pub use prepare::{
    CARRIED_INFORMATION_NAMESPACE, CARRIED_INFORMATION_PREFIX, DestinationProfile, ProfileSource,
    RemovedAnnotation, WrittenAppearance, carried_local_name,
};
pub use press::{PressRefused, configured_press};
pub use protection::{PERMISSIONS_NO_LONGER_ASSERTED, SourceProtection};
pub use recovered::{NotHeld, PartlyRead, RecoveredCatalog, RecoveredStructure, StatedCount};
pub use redrawn::{Redrawing, RedrawnFont};
pub use report::{
    Achieved, Again, AttachmentAnswer, AttachmentOutcome, Conversion, ConvertedTo, Decided,
    Departed, DepartureOutcome, Derived, DerivedOutcome, Listed, NotChecked, Preserved, Resolved,
    SetIn, SignatureDecision, StatementPage, SuppliedFact, Tolerated, Tried, UnjudgedWriting,
    UnmappedType, Unstated,
};
pub use rewrite::Rewrite;
pub use signatures::{
    Reached, SignatureAt, SourceSignature, StatedByTheValue, StatedCertificate, StatedTime,
};
pub use site_answers::SiteAnswers;
use to_unicode::unknown::UnknownByRow;
pub use to_unicode::unknown::UnknownCharacters;
pub use transcode::TranscodedImage;
pub use transfer::{PRESERVED_TRANSFER_FUNCTION, RemovedTransferFunction};
pub use type3_widths::RestatedType3Width;
pub use undecodable::{Role as UndecodableRole, UndecodableStream};
pub use unshown_programs::UnshownProgramRemoved;

pub use external::{ExternalData, ExternalStream, external_stream_data};

pub use attach::{AttachedFile, KeptAttachment, PRESERVED_AS_AN_ATTACHMENT};
use decision::decide;
use decisions::Decisions;
use fonts::Pictures;
use prepare::{
    DEFAULT_CMYK_ACTION, DEFAULT_CMYK_PARAMETERS, FlaglessAnnotations, HEADER_ACTION, Prepared,
    Provenance, SUBSTITUTED_FONTS_ACTION,
};
pub use preserve::{
    PLACEMENT_IN_A_PICTURE, PLACEMENT_OF_MARKS, PLACEMENT_ON_PAGE, PRESERVED_AS_A_PAGE,
    PRESERVED_MARKS_AS_A_PAGE,
};
use remedies::Remedies;
pub use remedies::{DERIVED_NOT_ORIGINAL, FETCHED_BY_THE_OPERATORS_TOOL, SUPPLIED_BY_THE_OPERATOR};
use report::describe_decision;
pub use xfdf::PRESERVED_AS_XFDF;

/// zlib's effort for a stream this verb re-encodes.
///
/// The serializer's own default, measured in ADR 0842 over the pdf.js corpus: level 9 saves
/// 13.30% of the whole against level 6's 12.60%. A conversion is not on a latency path, so the
/// same choice is made here and there is no flag, because a caller cannot choose the filter
/// either — ISO 19005 chose it.
const COMPRESSION_LEVEL: u32 = 9;

/// Why a stream this verb composes is not written: a number it computed for an operand is an
/// infinity or a NaN, which ISO 32000-2 §7.3.3 has no real for (`doc/adr/3699`).
const NUMBER_NOT_FINITE: &str = "a number this conversion computed for an operand of a content \
     stream it writes is an infinity or not a number, which ISO 32000-2 §7.3.3 has no real for, \
     so the stream is not written";

/// One operand this verb computed, written by `pdf_syntax::write`'s one formatter for §7.3.3's
/// real (`doc/adr/3686`): an integral value as an integer, any other as the shortest decimal that
/// reads back as the same `f32`, never with an exponent; an infinity or a NaN refuses the stream
/// with [`NUMBER_NOT_FINITE`] (`doc/adr/3699`).
fn operand(value: f32) -> Result<String, Because> {
    pdf_syntax::write::real_number_f32(value).map_err(|_| Because::NotBuiltYet(NUMBER_NOT_FINITE))
}

/// [`operand`] for one operand of ISO 32000-2 §12.5.5's matrix, written so that it reads back as
/// the `f32` it is.
///
/// §12.5.5 computes `A` with no rounding step and §8.3.4's `cm` composes the operands it is
/// given, so the marks land where the annotation drew them only if the reader recovers the same
/// number. The reader holds a §7.3.3 real as an `f64` and the interpreter narrows it, so the
/// operand is the `f32` widened and written as the shortest decimal that reads back as the same
/// double (`doc/adr/2090`).
fn widened_operand(value: f32) -> Result<String, Because> {
    pdf_syntax::write::real_number(f64::from(value))
        .map_err(|_| Because::NotBuiltYet(NUMBER_NOT_FINITE))
}

/// What a configuration answers at ISO 19005's two interactive form sites.
///
/// Two keys rather than a remedy word each, because at both sites the *word* is `discard` and
/// what the operator is choosing is what goes with the removal: whether the field appearances a
/// removed `/NeedAppearances` was asking for are built first
/// (`forms/need-appearances-absent-or-false`'s `construct`), and whether a form the document
/// itself says is dynamic may lose its `/XFA` at all (`forms/no-xfa-key`'s `dynamic`).
/// `doc/pdf-a-mitigations.md` sections 7 and `doc/adr/1257` are the arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormAnswers {
    /// Whether every visible widget the file provides no normal appearance for is given one, and
    /// every stored one of a text or choice field shows the value its field holds.
    ///
    /// `true` is what a caller who says nothing gets, and the catalogue calls the pair *owed, not
    /// optional*: the flag removal is then lossless. `false` is the operator's other answer and
    /// costs [`Loss::FieldAppearances`].
    pub construct_appearances: bool,
    /// Whether a form whose document states `/NeedsRendering` true still loses its `/XFA`.
    ///
    /// `false` is the default and is `dynamic = "stop"`: ISO 32000-2 Table 29 makes that entry
    /// the claim that the document's pages are regenerated when it is first opened, so the pages
    /// in the file are not the form and the `AcroForm` left behind is not the document either.
    pub remove_dynamic_xfa: bool,
    /// Whether such a form's data is set on an appended page when its `/XFA` goes, and the `/XFA` stays
    /// where no page can hold it: `dynamic = "preserve"` (ADR 11619).
    pub dynamic_data_as_pages: bool,
}

impl Default for FormAnswers {
    fn default() -> Self {
        Self {
            construct_appearances: true,
            remove_dynamic_xfa: false,
            dynamic_data_as_pages: false,
        }
    }
}

/// One document converted to a stated part and level of ISO 19005.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchivePlan {
    /// Which source.
    pub source: usize,
    /// How the one output is named.
    pub names: Pattern,
    /// The part, level or flavour to convert to.
    ///
    /// All six of `pdf_archive`'s targets are selectable, and none is a default: section 9 of
    /// `doc/pdf-a-conversion-limits.md` is the case of a user whose deposit rule names one and
    /// for whom "use PDF/A-4f instead" is a restatement of their problem rather than an answer.
    pub target: Target,
    /// What the caller has authorised this conversion to lose wherever the document costs it: the
    /// losses named for the conversion as a whole, and those that belong to no site.
    pub authorised: Authorisations,
    /// The ICC profile an output intent this conversion adds states as its destination profile.
    ///
    /// `None` is one of the two profiles this program ships, which is `doc/questions/A18`'s
    /// answer and `prepare::SRGB`'s and `prepare::CMYK`'s reason for existing; which of them a
    /// document gets is `prepare::colour_and_graphics::shipped_for`'s decision, argued in
    /// `doc/adr/1153`. A caller supplies one — `--output-intent-profile` — for a document
    /// produced for a particular press, which is the case `doc/pdf-a-conversion-limits.md`
    /// section 10.1 says nobody but the
    /// document's owner can decide. Whichever profile is embedded, its own `cprt` tag is named in
    /// the report, because a user embedding somebody else's profile is entitled to be told whose
    /// it is.
    pub profile: Option<std::sync::Arc<[u8]>>,
    /// The operator's CMYK press, named once in their configuration (`[profile] press`) and
    /// checked by [`configured_press`]: it stands in for the CMYK press this program ships, and
    /// only there — where the plan authorises [`Loss::PressAssumed`] and an output intent or part
    /// 4's `DefaultCMYK` would otherwise state `GRACoL2006_Coated1v2.icc` (`doc/questions/A784`,
    /// `doc/adr/2705`). [`Self::profile`] outranks it, as it outranks the shipped press; the report
    /// names it as the operator's, with its own `cprt` tag.
    pub press: Option<std::sync::Arc<[u8]>>,
    /// Whether a font the file renders and does not embed may be given a face this program ships.
    ///
    /// `doc/pdf-a-conversion-limits.md` section 4.9 makes substitution the **default** and offers
    /// the other behaviour as a flag: "`--no-substitute` for the user who wants the other
    /// behaviour, which turns every such font back into a refusal. Batch archiving wants the
    /// default; a curator checking one document may want the flag." So `true` here is what a
    /// caller who says nothing gets, and `false` refuses the font by name — [`Because::Declined`]
    /// rather than any of the three reasons that are facts about the document or the program.
    pub substitute_fonts: bool,
    /// The departures the caller's configuration named that this conversion carries out.
    ///
    /// `doc/rfc/0007` section 4.7, read by the caller from a configuration file and handed in as
    /// data — the same seam `authorised` sits on. Empty for every conversion that names none, which
    /// is every conversion until the owner's XML-attachment case (`A60`). A departure produces a
    /// file that does *not* conform to the target, so by default the output omits the PDF/A
    /// identification and does not claim to; `claim_conformance` is the second, separate switch
    /// (`A59`) that keeps the claim anyway.
    pub departures: Vec<Departure>,
    /// Whether a departed conversion still states the PDF/A identification schema.
    ///
    /// `A59`: departing from a clause and claiming conformance anyway are two decisions, taken
    /// twice. `false` — the default — leaves the identification off, so the file states it meets
    /// the target in every respect but the departed ones and does not claim to be PDF/A. `true`
    /// keeps the claim, which a downstream validator fails either way; the only difference is
    /// whether the file lied before it failed, and that is the operator's to own explicitly.
    pub claim_conformance: bool,
    /// What the caller's configuration answers at the two interactive form sites.
    pub forms: FormAnswers,
    /// The `derive` remedies the caller's configuration named.
    ///
    /// `doc/questions/A55`, and the type is the guardrail: a [`Derivation`] cannot exist without
    /// the tool it names, so *never reachable without the configuration naming the site and the
    /// tool* is a property of the shape rather than of a check. Empty for every conversion that
    /// derives nothing, which is every conversion until an operator's file says otherwise.
    pub derivations: Vec<Derivation>,
    /// The `supply` remedies the caller's configuration named — facts the document does not state.
    pub supplies: Vec<Supply>,
    /// The `preserve` remedies the caller's configuration named that fetch what a stream points at.
    ///
    /// `doc/adr/1209`, into the seam `doc/adr/1199` built. Like [`Self::derivations`] the type is
    /// the guardrail — a [`Resolution`] cannot exist without its tool — and the fetch is the
    /// caller's executor's, never this crate's: [`pdf_transform::apply`] opens no path and no socket, so
    /// a pass names what it needs and the next pass is a function of what came back. Empty for
    /// every conversion that resolves nothing, which is every conversion until an operator's
    /// file says otherwise.
    pub resolutions: Vec<Resolution>,
    /// The `preserve` remedies the caller's configuration named that append pages.
    ///
    /// `doc/adr/1014`, on the owner's `A58`: a page composed solely of content the document
    /// already holds is on the near side of `CLAUDE.md`'s authoring exclusion, so this is the one
    /// place a caller can ask this program to compose a page. Empty for every conversion that
    /// preserves nothing, which is every conversion until an operator's file says otherwise, and
    /// a site named here whose requirement the document meets is inert — there is nothing to keep.
    pub preservations: Vec<Preservation>,
    /// Optional per-object answers for the two bounded annotation flag shapes.
    /// Without shape rows, existing site-wide authorisations and preservation apply unchanged.
    pub annotation_flags: Option<AnnotationFlagAnswers>,
    /// The answers the caller's configuration gives site by site: the losses each site's own answer
    /// admits, and the sites answered `stop` though each costs one.
    ///
    /// A loss named at one site is taken there and at no other ([`Self::authorised_at`], ADR 9869).
    /// [`Self::authorised`] grants a loss for the whole document, and a configuration states a few
    /// there (a signature's assertion, an assumed press); a site that stops keeps its refusal
    /// whatever was accepted for the document (ADR 9554).
    pub stopped: SiteAnswers,
    /// The font program the caller states for each `/BaseFont` the document does not embed.
    ///
    /// **`doc/rfc/0007`'s `supply` in its oldest form** (`doc/adr/1200` section 4,
    /// `doc/adr/1209`). ISO 19005-2 section 6.2.11.4.1 admits only a program that may lawfully
    /// be embedded for unlimited universal rendering, and ISO 32000-2 §9.9.1 makes that a fact
    /// about a licence rather than about the bytes: "\[o]ne of the conditions may be that the
    /// font program cannot be embedded, in which case it should not be incorporated into a PDF
    /// file." Nothing in a document states it and nothing on a machine states it either, so it
    /// is the **operator's** to state — and naming a file is the statement, which is why the
    /// report and the output's own `xmpMM:History` record whose authority it was.
    ///
    /// Keyed by `/BaseFont`, with §9.9.2's six-letter subset tag passed over. Never a default:
    /// a font nobody named takes `doc/questions/A47`'s shipped-face route exactly as before, and
    /// no shipped profile states one.
    pub supplied_fonts: BTreeMap<String, std::sync::Arc<[u8]>>,
    /// The CJK pack the caller found, for a composite font of an Adobe character collection the
    /// file does not embed (owner answer A569, `doc/adr/2302`).
    ///
    /// **Found and read by the caller**, as [`Self::supplied_fonts`] is: `apply` opens no path,
    /// and a pack is read only when a font of its collection is met. `None` where the caller has
    /// none to offer, which every such font then reports as the pack's absence.
    pub cjk_pack: Option<CjkPack>,
    /// The Latin-Greek-Cyrillic pack the caller found, for a simple serif or fixed-pitch font
    /// showing a code the face this program ships has no glyph for (`doc/adr/2934`).
    ///
    /// Found and read by the caller, as [`Self::cjk_pack`] is; `None` where the caller has none,
    /// and such a font keeps the shipped face's refusal.
    pub lgc_pack: Option<LgcPack>,
    /// The bytes of each stream whose data the source keeps outside its own file.
    ///
    /// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 forbid the keys that put a
    /// stream's data somewhere else, and nothing in the document supplies what they point at —
    /// so the conversion can only embed bytes somebody else resolved. **The caller resolves
    /// them**, for `doc/questions/A54`'s reason and RFC 0002 section 9's: [`pdf_transform::apply`] opens
    /// no path and starts no process, so what reaches it is data, exactly as
    /// [`Self::profile`] is. `external` is the reading a caller decides from, and
    /// `doc/adr/1199` is where the resolution's own rule lives. Empty for every conversion whose
    /// caller resolved nothing, which is every conversion that did not ask.
    pub external_data: BTreeMap<ObjectId, std::sync::Arc<[u8]>>,
    /// What the caller's executor got back from the programs the derivations name.
    ///
    /// **`doc/questions/A54`'s second half.** The first pass over a document whose configuration
    /// names a tool returns the invocations in [`pdf_transform::Report::requested`] and writes nothing; the
    /// caller runs them through [`pdf_transform::executor::execute`] and applies again with the results
    /// here. So `apply` starts no process, and a pass handed a full set of recorded results is a
    /// pure function of its inputs — which is what makes a tool-invoking conversion replayable and
    /// deterministic (RFC 0002 section 9).
    pub tool_outputs: ToolOutputs,
    /// Whether a source nobody can open is given a PDF/A-4f envelope instead of a refusal alone,
    /// and the name it arrived under (`[profile] unopenable-source`, ADR 10022). `None` in every
    /// shipped profile.
    pub envelope: Option<Envelope>,
    /// The instant this conversion's recorded actions say they happened.
    ///
    /// ISO 19005-2 section 6.6.6 asks each action an `xmpMM:History` records for when it took
    /// place, and §14.4's file identifier is a digest of every byte written, that instant's
    /// included — so the clock is the one input of a conversion that is not data. A caller stating
    /// [`Clock::At`] makes the output a function of what it was handed alone, which a replay and
    /// a test need; [`Clock::System`] reads the machine's clock once per conversion (ADR 2306).
    pub clock: Clock,
    /// When the file system says the source was last written, where the caller has the source as a
    /// file and the file system says.
    ///
    /// ISO 32000-2 §14.13.2 dates an associated file by "the latest modification date of the
    /// source file", and a file made of this document's bytes has this document for its source. The
    /// document's own statement of that date comes first; this is asked only where it states none
    /// (`doc/adr/10225`).
    pub source_modified: Option<std::time::SystemTime>,
}

/// Where a conversion takes the instant its recorded actions state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Clock {
    /// The machine's clock, read once, when the packet that records the actions is written.
    #[default]
    System,
    /// The instant the caller states.
    At(std::time::SystemTime),
}

impl Clock {
    /// The instant this clock gives.
    pub(crate) fn now(self) -> std::time::SystemTime {
        match self {
            Self::System => std::time::SystemTime::now(),
            Self::At(instant) => instant,
        }
    }
}

/// What one conversion did: the seam's report of what it wrote, warned and declined, beside the
/// converter's own of what it decided (ADR 5725).
#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    /// The files written, the warnings, the refusals, the tools asked for — what every verb
    /// reports.
    pub report: Report,
    /// What the conversion decided, requirement by requirement.
    ///
    /// **A first-class output rather than a log.** `doc/adr/0927`: the owner's four permissions
    /// to write something a producer did not are all conditional on what was written being
    /// *named in the report the conversion produces*, per document. So it is here beside the
    /// outputs — present whether or not a file was written, because the interesting case is
    /// often the one where none was.
    pub conversion: Conversion,
}

impl Converted {
    /// RFC 0002 section 4.5's JSON: the seam's report, with this conversion in its `archive`
    /// field.
    #[must_use]
    pub fn to_json(&self) -> Value {
        self.report.to_json_beside(self.conversion.to_json())
    }
}

impl ArchivePlan {
    /// Which of Table 22's operations a conversion performs: bit 11's, assembling.
    ///
    /// The sentence fits: a converted file is the document's own pages assembled into a new
    /// one, stated so that ISO 19005 admits it. There is no Table 22 bit for "make this
    /// archivable", and the conversion is a rewrite of the whole document, so bit 11 is the one
    /// it falls under for the reason `split`, `merge`, `pages` and `optimize` do
    /// ([`pdf_transform::Plan::operation`]).
    pub const OPERATION: Operation = Operation::Assemble;
}

/// Converts one document to the target and writes it: the converter's own entry, beside the
/// seam's [`pdf_transform::apply`] (ADR 5725).
///
/// It opens the plan's one source and asks the policy of it through
/// [`pdf_transform::open_and_consult`], as every verb of the seam is asked, before anything is read.
///
/// # Errors
///
/// [`pdf_transform::open_and_consult`]'s, [`Refusal::Reconstructed`] where the source states its
/// structure only through this reader's recovery of a missing catalog or page tree, or states a
/// page tree node §7.7.3.2's Table 30 makes unwalkable (ADR 2444), and the caller has not
/// authorised [`Loss::RecoveredStructure`] or the source is one the rebuild refuses by name
/// (ADR 2502), [`Refusal::Assembly`] where the document cannot be rewritten at all, and
/// [`Refusal::Sink`] where the output cannot be written. A document that cannot be *converted*
/// is not an error: it is [`Report::refused`] beside the conversion's own report, which is where
/// a caller reads which requirement stopped it.
pub fn convert(
    plan: &ArchivePlan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    policy: &Policy,
    budget: &Budget,
) -> Result<Converted, Refusal> {
    match convert_the_document(plan, sources, sinks, *policy, budget) {
        Err(refusal) => envelope::instead_of(refusal, plan, sources, sinks, (policy, budget)),
        Ok(mut converted) => {
            converted.conversion.opened_by_line = sources
                .get(plan.source)
                .and_then(|source| source.opened_by_line());
            Ok(converted)
        }
    }
}

/// [`convert`], without the envelope the plan may ask for where the source gives nothing to convert.
fn convert_the_document(
    plan: &ArchivePlan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    policy: Policy,
    budget: &Budget,
) -> Result<Converted, Refusal> {
    let Opened {
        documents,
        mut report,
    } = pdf_transform::open_and_consult(
        &[plan.source],
        Some(ArchivePlan::OPERATION),
        sources,
        policy,
        budget,
    )?;
    let spent = decisions::Spent::default();
    let pictures = Pictures::default();
    let run = Run {
        plan,
        at: 0,
        documents: &documents,
        budget,
        decisions: Decisions::over(&spent),
        pictures: &pictures,
        redrawn: None,
        pictured: None,
    };
    let before = report.clone();
    let first = run_every_step(run, sinks, &mut report, Pass::Source);
    let mut conversion = as_pictures::instead(run, first, &before, sinks, &mut report)?;
    conversion.decisions = spent.decisions();
    conversion.drawings = pictures.drawings();
    warn_of_the_losses_taken(plan, &conversion, &mut report);
    if !report.outputs.is_empty() {
        // Every verb says what its source had to have mended (ADR 11065); a refusal says why
        // nothing was written, and has its own words for the same repairs.
        for document in &documents {
            report
                .warnings
                .extend(pdf_transform::mend::warnings(document, plan.source));
        }
    }
    Ok(Converted { report, conversion })
}

/// One warning per named loss a written archive took, so that its status is RFC 0002 section
/// 4.4's 3 rather than 0 (`doc/adr/9813`, `doc/questions/A2666`).
///
/// A caller that reads only the status learns that the archive holds less than its source, as it
/// learns it of a signature `split`, `merge`, `pages` or `optimize` removed (`doc/adr/3969`). A
/// conversion that wrote no file took nothing, and its status is the refusal's. A conversion run
/// inside this one is not warned about by itself: what it lost is in [`Conversion::losses`].
fn warn_of_the_losses_taken(plan: &ArchivePlan, conversion: &Conversion, report: &mut Report) {
    if report.outputs.is_empty() {
        return;
    }
    report
        .warnings
        .extend(conversion.losses().iter().map(|loss| Warning {
            source: plan.source,
            page: None,
            detail: format!(
                "the archive took the loss {}: {}",
                loss.word(),
                loss.describe()
            ),
        }));
}

/// One conversion's document and what it runs under.
#[derive(Clone, Copy)]
struct Run<'a> {
    /// The plan.
    plan: &'a ArchivePlan,
    /// Which of `documents` is the source.
    at: usize,
    /// The opened sources.
    documents: &'a [Document],
    /// The bounds it runs under.
    budget: &'a Budget,
    /// How many times the document may still be decided, counted over everything it is tried as.
    decisions: Decisions<'a>,
    /// The pictures drawn so far, whatever the document was tried as (ADR 10059).
    pictures: &'a Pictures,
    /// The source with fonts written from the outlines the window drew, converted in its place
    /// ([`redrawn::instead`], ADR 9901).
    redrawn: Option<&'a redrawn::Redrawn>,
    /// The source written as a new file of pictures, converted in its place
    /// ([`as_pictures::instead`], ADR 11577).
    pictured: Option<&'a as_pictures::Pictured>,
}

/// Which conversion of [`run_pass`]'s this is, which says what becomes of an output that does not
/// stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// The document asked for: its output is converted again where `settle` says so.
    Source,
    /// A conversion whose output is written only where it stands, and never converted again.
    Once,
    /// One round of a document failing a requirement at more places than one check lists: its
    /// output is handed back whether it stands or not, for the next round (`settle`, ADR 9856).
    Round,
}

/// [`run_pass`], and where the file it wrote is refused for a row whose site keeps its page as a
/// picture, that pass again with the picture taken.
///
/// The picture is the last step of its site, and a step that answered a row in the decisions and
/// left it failing in the file has not answered it. What the first pass reports stands where the
/// picture does not make a file either (ADR 9870).
fn run_every_step(
    run: Run<'_>,
    sinks: &dyn Sinks,
    report: &mut Report,
    pass: Pass,
) -> Result<Conversion, Refusal> {
    let mut first = report.clone();
    let conversion = run_pass(run, sinks, &mut first, (pass, LeftFailing::NOTHING))?;
    // A file written although it fails a row is one a departure asked for, and it stands.
    let left = if first.outputs.len() == report.outputs.len() {
        left_for_a_picture(run.plan, &conversion)
    } else {
        Vec::new()
    };
    if !left.is_empty() {
        let mut second = report.clone();
        let undecodable = conversion
            .achieved
            .as_ref()
            .map_or(LeftFailing::NOTHING.undecodable, |achieved| {
                &achieved.undecodable
            });
        let failing = LeftFailing {
            rows: &left,
            undecodable,
        };
        let pictured = run_pass(run, sinks, &mut second, (pass, failing));
        if let Ok(mut pictured) = pictured
            && second.outputs.len() > report.outputs.len()
        {
            pictured.tried.extend(left.into_iter().map(|site| Tried {
                site,
                step: None,
                because: STILL_FAILED_WITHOUT_A_PICTURE.to_owned(),
            }));
            *report = second;
            return Ok(pictured);
        }
    }
    *report = first;
    Ok(conversion)
}

/// What a file written without a picture still failed.
#[derive(Debug, Clone, Copy)]
struct LeftFailing<'a> {
    /// The rows, each to be answered by a picture.
    rows: &'a [&'static str],
    /// The source's streams that file held and no filter decodes ([`Achieved::undecodable`]).
    undecodable: &'a BTreeSet<ObjectId>,
}

impl LeftFailing<'_> {
    /// No file was written before this one.
    const NOTHING: Self = Self {
        rows: &[],
        undecodable: &BTreeSet::new(),
    };
}

/// What the report says was tried before a picture the output's own check asked for.
const STILL_FAILED_WITHOUT_A_PICTURE: &str = "the file written by the step before it still failed \
     this requirement";

/// The rows a refused output still fails whose site keeps the page as a picture no step has taken.
///
/// Section 5.1's row is asked again though pages were kept as pictures for it, where the file still
/// holds streams no filter decodes: which of them the other rewrites leave is not known before
/// a file is written, so the first pictures were chosen without them (ADR 11609).
fn left_for_a_picture(plan: &ArchivePlan, conversion: &Conversion) -> Vec<&'static str> {
    let achieved_undecodable = conversion
        .achieved
        .as_ref()
        .is_some_and(|achieved| !achieved.undecodable.is_empty());
    conversion
        .achieved
        .iter()
        .filter(|achieved| !achieved.conforms)
        .flat_map(|achieved| achieved.still_failing.iter().copied())
        .filter(|id| {
            fenced::pictured_by_its_own_step(id)
                && *id != fonts::EMBEDDED_PROGRAMS
                && !fenced::BLENDED.contains(id)
                && plan.pictures_at(id)
                && (achieved_undecodable && *id == pdf_archive::repairs::BASE_STANDARD
                    || !conversion
                        .photographed
                        .iter()
                        .any(|page| page.requirements.iter().any(|row| row == id)))
        })
        .collect()
}

/// [`convert`]'s conversion of the opened `documents[at]`, as `pass` says. The nested conversions
/// are [`Pass::Once`] and [`Pass::Round`], so none of them converts anything again itself.
#[expect(
    clippy::too_many_lines,
    reason = "the three stages in order, with the configured remedies worked out between the \
              first and the second. Splitting it would hide the order behind a call rather than \
              show it, which is the same argument `Prepared::of` carries one file over"
)]
fn run_pass(
    run: Run<'_>,
    sinks: &dyn Sinks,
    report: &mut Report,
    (pass, left_failing): (Pass, LeftFailing<'_>),
) -> Result<Conversion, Refusal> {
    let Run {
        plan,
        at,
        documents,
        budget,
        decisions,
        pictures,
        redrawn,
        pictured,
    } = run;
    let document = documents.get(at).ok_or(Refusal::NoSuchSource {
        at: plan.source,
        count: documents.len(),
    })?;
    // A source this program declines for its structure is rebuilt where the caller authorised the
    // loss, and the conversion goes on over the rebuilt file (`doc/adr/2502`).
    let source = document;
    refuse_a_document_holding_none_of_its_pages(document)?;
    let rebuilt = if pictured.is_some() {
        None
    } else {
        rebuild_a_declined_structure(plan, document)?
    };
    let recovered = match rebuilt {
        Some(recovered::Rebuilt::Recovered(recovered)) => Some(*recovered),
        None => None,
        // The rebuild reached a stream the source's decryption refused: the source is refused by
        // name, as stage 3 refuses the same stream (ADR 9102), and nothing was decided, because
        // there is no rebuilt document to decide over. The conversion says what the source met.
        Some(recovered::Rebuilt::Undecrypted(stream)) => {
            report
                .refused
                .push(declined_undecrypted(plan, source, stream));
            let input = pdf_archive::check(source, plan.target);
            return Ok(conversion_before_deciding(
                plan,
                source,
                source,
                &input,
                Vec::new(),
                &Remedies::none(),
            ));
        }
    };
    if recovered.is_none() && pictured.is_none() {
        refuse_a_document_of_no_page(document)?;
    }
    let recovered_note = recovered.as_ref().map(|recovered| recovered.note.clone());
    // What the converted document is beside the source, each a sentence of the same history entry:
    // the structure rebuilt, the fonts redrawn, and the document written as pictures.
    let mut written_first: Vec<String> = recovered_note
        .iter()
        .map(RecoveredStructure::sentence)
        .chain(redrawn.map(redrawn::Redrawn::sentence))
        .chain(pictured.map(|pictured| pictured.said.history()))
        .collect();
    let document = pictured.map_or(document, |pictured| &pictured.document);
    let document = redrawn.map_or_else(
        || {
            recovered
                .as_ref()
                .map_or(document, |recovered| &recovered.document)
        },
        |redrawn| &redrawn.document,
    );

    // Stage 1: the validator is the reading. Nothing below re-reads ISO 19005.
    let mut input = pdf_archive::check(document, plan.target);
    // Content nested past section 6.1.13's bound is moved into forms before anything else is decided, so
    // that every rewrite finds the forms as it finds the pages (`nesting`, ADR 10629).
    let unnested = input
        .failures()
        .any(|judgement| judgement.id == nesting::ROW)
        .then(|| nesting::unnested(document))
        .flatten();
    let document = unnested
        .as_ref()
        .map_or(document, |unnested| &unnested.document);
    if let Some(unnested) = &unnested {
        written_first.push(unnested.sentence());
        input = pdf_archive::check(document, plan.target);
    }
    // A transfer function is written into the colours it decides where it can be, for the same reason
    // (`carried_transfer`, ADR 11618).
    let carried = input
        .failures()
        .any(|judgement| carried_transfer::ROWS.contains(&judgement.id))
        .then(|| carried_transfer::carried(document))
        .flatten();
    let document = carried
        .as_ref()
        .map_or(document, |carried| &carried.document);
    if let Some(carried) = &carried {
        written_first.push(carried.sentence());
        input = pdf_archive::check(document, plan.target);
    }
    // The data of an XFA form that goes is filed where ISO 19005-2 Annex D puts it, in the source
    // for the same reason (`form_data`, ADR 11619).
    let filed = input
        .failures()
        .any(|judgement| judgement.id == form_data::ROW)
        .then(|| form_data::filed(document, plan))
        .flatten();
    let document = filed.as_ref().map_or(document, |filed| &filed.document);
    if let Some(filed) = &filed {
        written_first.push(filed.sentence());
        input = pdf_archive::check(document, plan.target);
    }
    let recovered_history = (!written_first.is_empty()).then(|| written_first.join("; "));
    // **A source that already conforms is copied, not rewritten.** A conversion is a rewrite,
    // and a rewrite of a file that needs nothing changed can only lose: every byte offset
    // moves, so a signature the source carries — which ISO 19005-2 6.4.3 permits and Annex
    // B.1 holds to "the entire file" — no longer covers the bytes it sits in, and the output
    // fails a requirement the source met. That is exactly what the output's own verdict caught
    // the day `signatures/digest-covers-the-whole-file` became checkable (ADR 1006), and until
    // then this verb had been writing conforming signed sources as files whose signatures
    // lied. The identity conversion is the honest one: nothing moves, nothing is lost, and
    // the report says the document conformed already. A *non*-conforming signed source takes
    // `doc/pdf-a-conversion-limits.md` section 3.6's route instead — [`signatures`] — and its
    // report says what each signature asserted before the value went.
    // A rebuilt file is not copied as it stands: the output must say that its structure was written
    // here, and the identity conversion records nothing in the file's history.
    // A trailer naming no object conforms (§7.3.9 makes the key absent), but the copy would carry
    // the reference on into the archive; the rewrite writes no such key ([`copied_whole`]).
    // A copy carries the source's PDF/UA claim as it stands, so a claim the source does not meet
    // goes through the conversion instead, which cuts it (ADR 4369).
    let stands = input.verdict() == Verdict::Conforms
        && recovered_note.is_none()
        && redrawn.is_none()
        && pictured.is_none()
        && unnested.is_none()
        && carried.is_none()
        && copied_whole(document)
        && accessibility::unshown(document, &BTreeSet::new(), false, plan.target).is_empty();
    // A repair edits objects by number, so a reference through a link is made to name the object that
    // holds the value, what a repair may have to edit and the source wrote inside its parent is given
    // a number, and everything below reads the document holding them ([`numbered`], ADRs 9853 and
    // 10388). A source that stands as it is, or holds neither, is read as it is.
    let (numbered, input) = if stands {
        (None, input)
    } else {
        match numbered::numbered(document, &input, plan.target)? {
            Some((numbered, judged)) => (Some(numbered), judged),
            None => (None, input),
        }
    };
    let document = numbered.as_ref().unwrap_or(document);
    // More places than one check lists are answered in rounds, each round answering the ones
    // listed: the lists are read as whole here, and the output's check says what is left
    // (`settle`, ADR 9856). So are the ones past what a check reads of a document's content.
    let in_rounds = pass != Pass::Once
        && (input.names_more_than_it_lists() || settle::the_survey_was_cut(&input.cuts));
    let input = if in_rounds {
        input.as_far_as_named()
    } else {
        input
    };
    let pictures = pictures.for_a_pass(
        redrawn.map(|redrawn| redrawn.at.clone()),
        in_rounds && pass == Pass::Source,
    );
    // `doc/rfc/0007` section 4.7's departures, decided over the *source*: a departure applies where
    // the requirement it names is failing and its predicate covers this document. A departure named
    // over a requirement the document meets is inert, and one whose predicate a file escapes leaves
    // the requirement refused as it stands — which is the difference between *accept XML* and
    // *accept XML and only XML*.
    let (departed_ids, departures) = departures_over(plan, document, &input);
    let departure_history = report::departure_history(&departures);
    // `doc/questions/A54`: the configured remedies that need an external program are worked out
    // here as **data**. Nothing below starts a process; a request with no recorded result goes back
    // to the caller in `report.requested`, and the requirement it answers stays refused for this
    // pass with `Because::AwaitingTool`.
    let remedies = Remedies::of(document, &input, plan, (budget, decisions));
    report.requested.clone_from(&remedies.pending);
    let derived_history = remedies::derived_history(&remedies.derived_report);
    let supplied_history = remedies::supplied_history(&remedies.supplied_report);
    let resolved_history = remedies::resolved_history(&remedies.resolved_report);
    // `doc/adr/1187`: what the source's encryption asserted, read before the conversion writes a
    // file that cannot assert it. Read whether or not the requirement is failing, because a
    // document the target does not admit encrypted is the only one whose statement is going.
    //
    // Of the source, not of a structure this program rebuilt from it: the rebuilt file is written
    // unencrypted, and the claim is the source's (`doc/adr/2523`).
    let protection = SourceProtection::of(source);
    let protection_history = protection.as_ref().map(SourceProtection::history);
    // `unmapped-structure-type` is the header rewrite's, decided after the pages are prepared;
    // where the rewrite will take it and the profile asked it stated, the types go on the appended
    // page with the others no site states (ADR 4942).
    let unmapped = lowered_at_a_loss(document, plan.target).filter(|lowering| {
        plan.authorised.unmapped_structure_type_stated
            && lowering.losses().contains(Loss::UnmappedStructureType)
    });
    let provenance = Provenance {
        // A first preparation keeps no page as a picture (`with_the_pictures_last`), but where a file
        // written without one was refused (`run_every_step`).
        pictured: left_failing.rows,
        still_undecodable: Some(left_failing.undecodable),
        along: None,
        pictures: Some(&pictures),
        departure: departure_history.as_deref(),
        derived: derived_history.as_deref(),
        supplied: supplied_history.as_deref(),
        protection: protection_history.as_deref(),
        resolved: resolved_history.as_deref(),
        recovered: recovered_history.as_deref(),
        // A taken `recovered-structure` or `page-not-held` is stated on the appended page only
        // where the profile asked for it there (`doc/adr/2669`, `doc/adr/2596`).
        stated: recovered::Stated {
            structure: recovered_note
                .as_ref()
                .filter(|_| plan.authorised.recovered_structure_stated),
            not_held: recovered_note
                .as_ref()
                .and_then(|note| note.not_held)
                .filter(|_| plan.authorised.page_not_held_stated),
            unmapped: unmapped
                .as_deref()
                .map_or(&[], lowering::Lowering::unmapped),
            pictured: pictured
                .filter(|_| plan.authorised.document_as_images_stated)
                .map(|pictured| &pictured.said),
            redrawn: redrawn
                .filter(|_| plan.authorised.program_redrawn_stated || fonts_are_stated(plan))
                .map_or(&[], |redrawn| &redrawn.fonts),
            // Read by the preparation, which finds the signatures (ADR 9134, ADR 9166).
            signatures: &[],
            signed_original: None,
        },
        // Read off the decisions, which `decide_every_failure` takes before the page (ADR 6973).
        decided: &[],
        unknown: UnknownByRow::NONE,
        // Known once a first preparation has tried to write into the packet (ADR 9854).
        packet_takes_no_entry: false,
        departed: Some(&departed_ids),
    };
    // `A59`: a departed conversion omits the PDF/A identification by default, so the output does not
    // claim what it has not earned. `--claim-conformance` is the second, separate switch that keeps
    // the claim anyway. Nothing departs unless the caller named a departure that covered the file.
    let omit_identification = !departed_ids.is_empty() && !plan.claim_conformance;
    if stands {
        let (mut conversion, _, _) = decide_every_failure(
            plan,
            document,
            source,
            &input,
            &departed_ids,
            departures,
            false,
            &Provenance::default(),
            &Remedies::none(),
        );
        conversion.achieved = Some(Achieved {
            conforms: true,
            still_failing: Vec::new(),
            regressions: Vec::new(),
            checked: input.checked(),
            // The source's own bytes are copied, so the conversion wrote nothing to judge.
            unjudged_writings: Vec::new(),
            undecodable: BTreeSet::new(),
            cuts: input.cuts.clone(),
        });
        let output = copy_the_source(plan, document, sinks)?;
        // The source's own bytes, so whatever it claimed it still claims, and still meets.
        report.settled(
            plan.source,
            &output.name,
            pdf_model::pdfua::carried(document),
        );
        report.outputs.push(output);
        return Ok(conversion);
    }
    // Stage 2: one decision per failed requirement.
    let decided_with = |provenance: &Provenance<'_>| {
        with_the_pictures_last(
            (plan, document, &input, decisions),
            |provenance: &Provenance<'_>| {
                // A round's first decision is the rounds' own to bound (`settle`).
                if pass != Pass::Round || !provenance.pictured.is_empty() {
                    decisions.take();
                }
                decide_every_failure(
                    plan,
                    document,
                    source,
                    &input,
                    &departed_ids,
                    departures.clone(),
                    omit_identification,
                    provenance,
                    &remedies,
                )
            },
            provenance,
        )
    };
    let (mut conversion, version, prepared) =
        with_a_packet_that_takes_the_history(decided_with, &provenance, omit_identification);
    // Fonts the decisions refuse, or would photograph a page for, are written from the outlines
    // the window drew, and the document is converted with them. Not again over a file already
    // written so, nor where the picture is being taken because nothing before it made a file.
    let may_redraw = pass == Pass::Source && redrawn.is_none() && left_failing.rows.is_empty();
    if may_redraw
        && let Some(asked) = redrawn::Asked::by_the_decisions(
            plan,
            &conversion,
            prepared
                .substitutes
                .as_ref()
                .map_or(&[], |substitutes| &substitutes.photographed),
        )
        && let Some(carried) = redrawn::instead(
            run,
            (document, &input, in_rounds, &prepared.constructed),
            &mut conversion,
            &asked,
            sinks,
            report,
        )?
    {
        return Ok(carried);
    }
    // A `recovered-structure`, `page-not-held` or `unmapped-structure-type` the profile asked to
    // be stated is taken only with its page: where the page cannot be composed the source is
    // refused with the composition's reason, rather than the loss taken and stated nowhere but the
    // report (`doc/adr/2596`, `doc/adr/2669`). So is `signature-assertion` where the signatures'
    // `record` names the page (ADR 9134).
    let signatures_stated = conversion.proceeds()
        && !prepare::signatures_recorded(plan, &prepared.signatures, |preservation| {
            preservation.keeps_the_claim
        })
        .is_empty();
    let missing_stated = plan.authorised.picture_incomplete_stated
        && conversion.proceeds()
        && prepared.substitutes.as_ref().is_ok_and(|substitutes| {
            substitutes
                .photographed
                .iter()
                .any(|page| !page.missing.is_empty())
        });
    if (!provenance.stated.is_empty() || signatures_stated || missing_stated)
        && conversion.statement.is_none()
    {
        let because = prepared
            .preserved
            .as_ref()
            .err()
            .map_or(statement::NOTHING_STATED, |because| because.sentence());
        let losses: Vec<&str> = [
            provenance.stated.structure.map(|_| "recovered-structure"),
            provenance.stated.not_held.map(|_| "page-not-held"),
            provenance.stated.pictured.map(|_| "document-as-images"),
            (!provenance.stated.unmapped.is_empty()).then_some("unmapped-structure-type"),
            (!provenance.stated.redrawn.is_empty()).then_some("program-redrawn"),
            signatures_stated.then_some("signature-assertion"),
            missing_stated.then_some("picture-incomplete"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let verb = if losses.len() == 1 { "is" } else { "are" };
        return Err(Refusal::Reconstructed(format!(
            "{} {verb} to be stated on an appended page, and that page cannot be composed: \
             {because}",
            losses.join(" and ")
        )));
    }
    // And where a `preserve` asks the source attached whole: the removal is carried out only
    // with the file. The signatures' row binds part 2 alone and the permissions' removal is
    // `Mechanical`, so no decision would refuse for either, and a removal whose attachment failed
    // would otherwise be carried out with the source kept nowhere (ADR 9166, ADR 9167).
    if conversion.proceeds()
        && let Some(site) = prepared.source_kept
        && !conversion.attached.iter().any(|row| row.site == site)
    {
        let because = prepared
            .attached
            .as_ref()
            .err()
            .map_or(SIGNED_ORIGINAL_NOT_ATTACHED, |because| because.sentence());
        return Err(Refusal::Reconstructed(format!(
            "the preserve at {site} asks the source attached whole, and it cannot be attached: \
             {because}"
        )));
    }
    conversion.recovered_structure = recovered_note;
    conversion.document_as_pictures = pictured.map(|pictured| pictured.said.note.clone());
    conversion
        .within_the_limits
        .extend(unnested.as_ref().map(nesting::Unnested::sentence));
    conversion.form_data = filed.as_ref().map(form_data::Filed::sentence);
    conversion.carried_transfers = carried.as_ref().map(carried_transfer::Carried::sentence);
    if let Some(redrawn) = redrawn {
        conversion.redrawn.fonts.clone_from(&redrawn.fonts);
    }
    if !conversion.proceeds() {
        for decided in &conversion.decided {
            if decided.decision.proceeds() {
                continue;
            }
            report.refused.push(Declined {
                source: plan.source,
                page: None,
                subject: format!("{} ({})", decided.requirement, decided.citation),
                detail: conversion
                    .tried
                    .iter()
                    .filter(|tried| tried.site == decided.requirement)
                    .fold(describe_decision(decided, false), |detail, tried| {
                        format!("{detail}\n      tried too: {}", tried.sentence())
                    }),
            });
        }
        if let Some(signed) = &conversion.signatures
            && !signed.decision.proceeds()
        {
            report.refused.push(Declined {
                source: plan.source,
                page: None,
                subject: format!(
                    "the {} signature(s) this source carries (ISO 32000-2 \u{a7}12.8.1)",
                    signed.each.len()
                ),
                detail: report::describe_signatures(signed),
            });
        }
        return Ok(conversion);
    }
    // Stage 3: apply, hold the output to the same target, and write it only if it stands.
    let written = apply_the_decisions(
        plan,
        document,
        &input,
        &mut conversion,
        version,
        &prepared,
        &remedies,
        &departed_ids,
        omit_identification,
        sinks,
        (pass, in_rounds),
        (budget, decisions, &pictures),
    )?;
    match written {
        Written::Refused(declined) => {
            // A font row only the output fails is asked of the outlines as a refused one is.
            if may_redraw
                && let Some(asked) = redrawn::Asked::by_the_output(plan, &conversion)
                && let Some(carried) = redrawn::instead(
                    run,
                    (document, &input, in_rounds, &prepared.constructed),
                    &mut conversion,
                    &asked,
                    sinks,
                    report,
                )?
            {
                return Ok(carried);
            }
            report.refused.push(declined);
        }
        Written::File(output, settlement) => {
            report.settled(plan.source, &output.name, *settlement);
            report.outputs.push(output);
        }
    }
    Ok(conversion)
}

/// Whether the plan asks the fonts' losses stated on the appended page.
fn fonts_are_stated(plan: &ArchivePlan) -> bool {
    plan.preservations.iter().any(|preservation| {
        preservation.site == config::STATED_FONTS && preservation.statement.is_some()
    })
}

/// Refuses a source whose page tree counts one page or more and which holds none of them, under
/// every profile and whatever it authorised (`doc/questions/A775`, ADR 2670).
///
/// The owner's answer: such a file "really is a broken pdf", and an archive of no page, or of a
/// statement page alone, would have archived nothing a reader saw. The sentence is
/// [`pdf_archive::NoPageHeld`]'s, the one the checker's row
/// `file-structure/page-tree-holds-a-page-it-counts` records, so the two readers say the same
/// words. It runs before the structure is rebuilt, so a profile taking `recovered-structure` and
/// `page-not-held` meets it as one that takes neither does.
///
/// # Errors
///
/// [`Refusal::HoldsNoPage`] with that sentence (exit 4).
fn refuse_a_document_holding_none_of_its_pages(document: &Document) -> Result<(), Refusal> {
    match pdf_archive::NoPageHeld::of(document) {
        Some(none_held) => Err(Refusal::HoldsNoPage {
            sentence: none_held.to_string(),
            stated: Some(none_held.stated),
            list_read: true,
        }),
        None => Ok(()),
    }
}

/// Refuses a source whose page tree states no page and whose file holds none a scan finds, which
/// [`rebuild_a_declined_structure`] was asked about first.
///
/// # Errors
///
/// [`Refusal::HoldsNoPage`].
fn refuse_a_document_of_no_page(document: &Document) -> Result<(), Refusal> {
    if !Pages::new(document).is_empty() {
        return Ok(());
    }
    // Table 29's /Pages, a dictionary that "shall be" there: without one the file has not said that it
    // has no page.
    let list_read = document
        .catalog()
        .is_ok_and(|catalog| document.get_key(&catalog, "Pages").as_dict().is_some());
    let sentence = if list_read {
        COUNTS_NO_PAGE
    } else {
        NO_LIST_OF_PAGES
    };
    Err(Refusal::HoldsNoPage {
        sentence: sentence.to_owned(),
        stated: None,
        list_read,
    })
}

/// Why a source with no page tree and no page a scan finds is not converted.
const NO_LIST_OF_PAGES: &str = "the document's list of pages cannot be read (ISO 32000-2, 7.7.3), and no \
     page was found by looking through the file for one, so there is nothing to archive";

/// Why a source whose page tree counts no page is not converted: an archive of no page would have
/// archived nothing a reader saw (`doc/questions/A775`).
const COUNTS_NO_PAGE: &str = "the document's page tree counts no page and holds none, so there is \
     no page of it to archive (doc/questions/A775)";

/// The declining checks of a source's structure, and the rebuild that answers them where the caller
/// authorised [`Loss::RecoveredStructure`].
///
/// `None` for a source the checks pass. A source they decline is refused as it was before the loss
/// existed unless the loss is authorised, so a caller that does not ask never sees a file with
/// structure this program wrote (`doc/adr/2502`; `optimize` and `redact` keep the decline, since
/// they carry the producer's objects as they stand).
///
/// # Errors
///
/// The refusal of the checks, or the rebuild's own where it declines the source.
fn rebuild_a_declined_structure(
    plan: &ArchivePlan,
    document: &Document,
) -> Result<Option<recovered::Rebuilt>, Refusal> {
    let declined = pdf_transform::optimize::catalog_of(document).and_then(|root| {
        pdf_transform::optimize::refuse_a_document_only_recovery_reads(document, root)?;
        pdf_transform::page_tree::refuse_a_page_tree_node_with_no_children(document, root)?;
        pdf_transform::page_tree::refuse_a_page_tree_reaching_none_of_the_pages_drawn(document)
    });
    if matches!(declined, Err(Refusal::Reconstructed(_))) {
        // A structure to rebuild is a list of the pages found, and here none was.
        refuse_a_document_of_no_page(document)?;
    }
    match declined {
        Ok(()) => Ok(None),
        Err(refusal @ Refusal::Reconstructed(_))
            if plan.authorised.grants(Loss::RecoveredStructure) =>
        {
            let straightened = numbered::straightened(document, plan.target)?;
            recovered::rebuild(
                straightened.as_ref().unwrap_or(document),
                &refusal,
                plan.target,
                plan.authorised.grants(Loss::PageNotHeld),
            )
            .map(Some)
        }
        Err(refusal) => Err(refusal),
    }
}

/// The types a refused `logical-structure/role-map-terminates-at-a-standard-type` waits on, past
/// what the operator's `role-map` and preset already answer: they are in the file and nowhere
/// else, so the report names them (ADR 9367).
fn waiting_on_the_role_map(
    plan: &ArchivePlan,
    document: &Document,
    judgement: &pdf_archive::Judgement,
) -> Vec<UnmappedType> {
    let (table, preset) = plan
        .supplies
        .iter()
        .find_map(|supply| match &supply.fact {
            Supplied::RoleMap { by_type, preset } => Some((by_type.as_slice(), *preset)),
            _ => None,
        })
        .unwrap_or((&[], None));
    roles::waiting_on(document, judgement, table, preset)
}

/// The conversion as it stands before any requirement is decided: what the input met, what it
/// could not check, and what the caller's remedies already reported.
///
/// Every list the decisions fill starts empty, so a field that stays empty after stage 2 says that
/// nothing of its kind was done.
fn conversion_before_deciding(
    plan: &ArchivePlan,
    document: &Document,
    source: &Document,
    input: &pdf_archive::Report,
    departures: Vec<Departed>,
    remedies: &Remedies,
) -> Conversion {
    Conversion {
        conformed: input
            .judgements
            .iter()
            .filter(|judgement| judgement.outcome == Outcome::Met)
            .map(|judgement| judgement.id)
            .collect(),
        not_checked: input.unchecked().map(NotChecked::of).collect(),
        cuts: input.cuts.clone(),
        // What this file keeps outside itself, named whether or not anything was resolved: the
        // caller reads it to know what to resolve, exactly as it reads `Report::requested` to
        // know what to run (`doc/adr/1199`).
        external_data: external_stream_data(document, input),
        departures,
        derived: remedies.derived_report.clone(),
        supplied: remedies.supplied_report.clone(),
        resolved: remedies.resolved_report.clone(),
        protection: SourceProtection::of(source),
        ..Conversion::over(plan.source, plan.target)
    }
}

/// In how many places a requirement fails, and those of them the check names.
fn where_it_fails(judgement: &pdf_archive::Judgement) -> (usize, Vec<pdf_archive::Where>) {
    match &judgement.outcome {
        Outcome::Failed { total, places } => (
            *total,
            places.iter().map(|found| found.place.clone()).collect(),
        ),
        // `Report::failures` yields only `Outcome::Failed`, so this arm is unreachable; it
        // reports no places rather than panicking.
        _ => (0, Vec::new()),
    }
}

/// Stage 2: what to do about every requirement the input failed, and the header's version.
///
/// A pure function of the validator's report, the document's own version and the caller's
/// authorisations. The version is answered here rather than in the rewrite because the
/// *feasibility* of the header rewrite depends on the document — [`version_for`] — and a
/// decision that cannot be carried out is a refusal rather than a plan.
#[expect(clippy::too_many_arguments)]
fn decide_every_failure(
    plan: &ArchivePlan,
    document: &Document,
    source: &Document,
    input: &pdf_archive::Report,
    departed_ids: &BTreeSet<&'static str>,
    departures: Vec<Departed>,
    omit_identification: bool,
    provenance: &Provenance<'_>,
    remedies: &Remedies,
) -> (Conversion, Option<Version>, Prepared) {
    let mut conversion =
        conversion_before_deciding(plan, document, source, input, departures, remedies);
    let prepared = prepared_after_the_stated_decisions(
        plan,
        (document, source),
        input,
        departed_ids,
        omit_identification,
        provenance,
        remedies,
    );
    let mut version = None;
    let (raised_ids, raised) = raised_judgements(&prepared, input, document, source);
    conversion
        .conformed
        .retain(|id| !raised_ids.iter().any(|(raised, _)| raised == id));
    for judgement in input.failures().chain(raised.iter()) {
        // A requirement the caller departed from does not stop the conversion and is not decided:
        // it is reported as a departure (`conversion.departures`), the output keeps failing it, and
        // stage 3 tolerates that failure by name rather than refusing the file over it.
        if departed_ids.contains(judgement.id) {
            continue;
        }
        let (places, at) = where_it_fails(judgement);
        // **The operator's own answer comes first**, because it is an answer to a requirement the
        // table refuses: a configured remedy that reached this document is what the conversion
        // does about the requirement, and `decide` would only restate the refusal it replaces.
        // A site `derive:<tool>:append` answered is asked first: no other configured answer
        // reaches the embedded-file rows a derivation answers.
        // A requirement whose rewrite loses nothing in this document is no refusal, so nothing
        // configured answers it (ADR 5013).
        let mut decision = decision_for(plan, remedies, input, judgement, &prepared);
        if decision.rewrite() == Some(Rewrite::FileHeader) {
            match version_for(document, plan.target) {
                Ok(stated) => {
                    version = Some(stated);
                    // A PDF 2.0 source lowered to 1.7 takes each loss the lowering names — an
                    // element a PDF 1.7 reader reads as no standard type, which `version_for` has
                    // already refused at level A (ADR 4815), and a key whose removal costs one
                    // (ADR 6917) — and asks them of the operator's authorisations here, the one
                    // place the header's decision is made.
                    let losses = lowered_losses(document);
                    if stated.major == 1 && !losses.is_empty() {
                        decision = decision::losing(
                            losses,
                            Rewrite::FileHeader,
                            plan.authorised_at(header::SITE),
                        );
                    }
                    // A loss the header takes is stated where the row granting it states it
                    // (ADR 6949).
                    let (answered, unstated) =
                        header_as_stated(plan, document, &prepared, decision);
                    decision = answered;
                    conversion.unstated.extend(unstated);
                }
                Err(because) => decision = Decision::Refused(because),
            }
            conversion.past_iso_32000_1 = past_iso_32000_1(document, plan.target);
        }
        // Named only where the step it was handed to carried the site: a refusal of that step is
        // the site's reason, and a statement nobody composed is no part of it.
        if decision.proceeds() {
            conversion
                .unstated
                .extend(statement_handed_on(plan, judgement.id, &prepared));
        }
        if judgement.id == roles::SITE && !decision.proceeds() {
            conversion.unmapped_types = waiting_on_the_role_map(plan, document, judgement);
        }
        conversion.decided.push(Decided {
            requirement: judgement.id,
            citation: judgement.citation.clone(),
            asks: judgement.asks,
            places,
            decision: decision.clone(),
            changed: 0,
            objects: Vec::new(),
            again: None,
            at,
            noted: judgement.noted.clone(),
            in_this_file: printing_costs_nothing(&decision, &prepared),
            tolerated: Tolerated::of(judgement),
        });
    }
    met_by_the_replacement(&mut conversion.decided, &prepared);
    met_by_an_earlier_edit(&mut conversion.decided, &prepared);
    met_by_the_restatement(&mut conversion.decided, &prepared);
    met_by_the_retyping(&mut conversion.decided, &prepared);
    met_by_the_normal_again(&mut conversion.decided, &prepared);
    if let Ok(removals) = &prepared.actions {
        actions::met_by_the_removal(&mut conversion.decided, input, removals);
        actions::met_by_resetting_nothing(&mut conversion.decided, input, document);
        actions::met_by_triggers_that_never_fire(&mut conversion.decided, removals);
    }
    relocated_by_default::met_by_the_relocation(&mut conversion.decided, plan, &prepared);
    hidden_for_good::met_by_removing_nothing_shown(
        &mut conversion.decided,
        plan,
        document,
        &prepared,
    );
    hidden_for_good::met_by_removing_nothing(&mut conversion.decided, &prepared);
    // What the appended pages carry is the report's to say and the packet's to record, and both
    // are read off the one composition rather than recomputed: `doc/adr/1014` section 5's *a page
    // was appended, carrying this, from there, placed so*.
    if let Ok(composed) = &prepared.preserved {
        conversion.preserved.clone_from(&composed.carried);
        conversion.statement.clone_from(&composed.statement);
    }
    // The same, for the other mechanism: what was attached is read off the one attachment rather
    // than recomputed, and `rewrites_wanted` reads it back to decide whether the catalog is
    // edited at all (`doc/adr/1270`).
    if let Ok(attached) = &prepared.attached {
        conversion.attached.clone_from(&attached.rows);
        conversion.kept_attachments.clone_from(&attached.kept);
    }
    // Named whether or not the flag came out: the fields here are exactly why it did not, and a
    // refusal whose sentence points at a list has to be able to print the list (`doc/adr/1257`).
    if let Ok(built) = &prepared.field_appearances {
        conversion.unconstructed.clone_from(&built.unconstructed);
    }
    conversion.signatures = signature_decision(plan, &prepared);
    (conversion, version, prepared)
}

/// The rows no step before `picture:page` answered and whose site names that step, so that their
/// pages are kept as pictures (ADR 9870).
///
/// The font row is not here: its faces and its pictures are one preparation, which asks for a
/// picture only of a page showing a font no face could be keyed to. Nor is the `DeviceCMYK` row,
/// whose pictures stand beside the default it writes (`fenced::BLENDED`) and are asked for with it
/// unless other pages are pictured: see [`blended_beside_pictures`].
fn rows_to_picture(plan: &ArchivePlan, conversion: &Conversion) -> Vec<&'static str> {
    conversion
        .decided
        .iter()
        .filter(|row| !row.decision.proceeds())
        .map(|row| row.requirement)
        .filter(|id| {
            fenced::pictured_by_its_own_step(id)
                && *id != fonts::EMBEDDED_PROGRAMS
                && !fenced::BLENDED.contains(id)
                && plan.pictures_at(id)
        })
        .collect()
}

/// The `DeviceCMYK` row where other rows' pictures left it unanswered and its own site names the
/// picture, so that the pages it blends in four components are pictured beside theirs (ADR 9870).
fn blended_beside_pictures(
    plan: &ArchivePlan,
    conversion: &Conversion,
) -> impl Iterator<Item = &'static str> {
    refused(conversion)
        .filter(|id| fenced::BLENDED.contains(id) && plan.pictures_at(id))
        .collect::<Vec<_>>()
        .into_iter()
}

/// The `DeviceCMYK` row where the decisions ended before its pages were asked for as pictures
/// beside the other rows', so that its refusal says so (ADR 10288).
fn blended_and_unasked(
    plan: &ArchivePlan,
    conversion: &Conversion,
    pictured: &[&'static str],
) -> Vec<&'static str> {
    blended_beside_pictures(plan, conversion)
        .filter(|row| !pictured.contains(row))
        .collect()
}

/// The decisions with the pages of `pictured` kept as pictures, and of every row those pictures
/// leave unanswered in their turn, until none is added or [`MOST_TURNS`] is met.
fn pictured_until_answered(
    (plan, decisions): (&ArchivePlan, Decisions<'_>),
    decide: &impl Fn(&Provenance<'_>) -> (Conversion, Option<Version>, Prepared),
    provenance: &Provenance<'_>,
    pictured: &mut Vec<&'static str>,
) -> (Conversion, Option<Version>, Prepared) {
    let mut turns = 0_usize;
    loop {
        let last = decide(&Provenance {
            pictured,
            ..*provenance
        });
        turns = turns.saturating_add(1);
        let more: Vec<&'static str> = rows_to_picture(plan, &last.0)
            .into_iter()
            .chain(blended_beside_pictures(plan, &last.0))
            .filter(|row| !pictured.contains(row))
            .collect();
        if more.is_empty() || turns == MOST_TURNS || !decisions.allow(1) {
            return last;
        }
        pictured.extend(more);
    }
}

/// How many of the pages `prepared` keeps as pictures hold a fault of `row`.
fn pages_of(prepared: &Prepared, row: &str) -> usize {
    prepared.substitutes.as_ref().map_or(0, |substitutes| {
        substitutes
            .photographed
            .iter()
            .filter(|page| page.requirements.iter().any(|held| held == row))
            .count()
    })
}

/// `last`, or the decisions with the picture of each row left out that another row's pictures or its
/// own earlier steps answer once those are taken.
///
/// Rows are given their pictures together, and one may have failed only because of what stood on
/// another's page: a font no repair could be proved for while a page showing it could not be read.
/// Its own picture would then take the text of every page it is on. Each row is therefore decided
/// once more without its picture, and stays without where every row is still answered on no more
/// pages. **On as many is enough to go on**: two rows one font fails hold the same pages, and taking
/// either away alone gives none back. What came of it is taken only where it is fewer pages in the
/// end, so a report otherwise names every row its pages were pictured for. **The row on the most
/// pages is asked first**: a row whose pages are all among another's can go at no change, and the
/// larger one could then not, though it alone would have given pages back.
///
/// `kept` are the rows whose picture is not in question: the ones the written file still failed
/// (`provenance.pictured`), and the ones only an annotation's marks hold, which leave with the marks
/// whoever else asked for the page. A document with one picture or one row has nothing to give back
/// and is decided no further.
fn with_the_fewest_pictures(
    decisions: Decisions<'_>,
    decide: &impl Fn(&Provenance<'_>) -> (Conversion, Option<Version>, Prepared),
    provenance: &Provenance<'_>,
    last: (Conversion, Option<Version>, Prepared),
    pictured: &mut Vec<&'static str>,
) -> (Conversion, Option<Version>, Prepared) {
    let pages = |decided: &(Conversion, Option<Version>, Prepared)| {
        decided
            .2
            .substitutes
            .as_ref()
            .map_or(0, |substitutes| substitutes.photographed.len())
    };
    if refused(&last.0).next().is_some() {
        return last;
    }
    let kept = |row: &&'static str| {
        provenance.pictured.contains(row)
            || provenance.along.is_some_and(|along| {
                along.of_the_marks.contains(row) || along.unplaced.values().any(|site| site == row)
            })
    };
    let stated = pages(&last);
    let mut fewest: Option<(Conversion, Option<Version>, Prepared)> = None;
    let mut rows = pictured.clone();
    let mut unasked = Vec::new();
    let mut spent = 0_usize;
    let mut asked: Vec<&'static str> = pictured.iter().copied().filter(|row| !kept(row)).collect();
    asked.sort_by_cached_key(|row| std::cmp::Reverse(pages_of(&last.2, row)));
    for row in asked {
        let held = fewest.as_ref().map_or(stated, pages);
        if held < 2 || rows.len() < 2 {
            break;
        }
        if spent == MOST_GIVEN_BACK || !decisions.allow(1) {
            unasked.push(row);
            continue;
        }
        spent = spent.saturating_add(1);
        let without: Vec<&'static str> = rows.iter().copied().filter(|kept| *kept != row).collect();
        let fewer = decide(&Provenance {
            pictured: &without,
            ..*provenance
        });
        if refused(&fewer.0).next().is_none()
            && pages(&fewer) <= held
            && fewer.2.unplaced_marks.len() <= last.2.unplaced_marks.len()
        {
            fewest = Some(fewer);
            rows = without;
        }
    }
    let mut chosen = match fewest {
        Some(fewest) if pages(&fewest) < stated => {
            *pictured = rows;
            fewest
        }
        _ => last,
    };
    chosen.0.pictures_not_weighed = unasked;
    chosen
}

/// How many rows are decided once more without their picture ([`with_the_fewest_pictures`]).
///
/// Each decision prepares the document again, so asking every row a picture can answer would cost a
/// hostile file of a few pages some seventy preparations. The rows on the most pages are the ones
/// asked, and the report names the ones that were not. The document's own count ([`Decisions`]) may
/// be spent before this one is.
const MOST_GIVEN_BACK: usize = 8;

/// How many times rows the pictures themselves leave unanswered are given theirs in turn
/// ([`pictured_until_answered`]). Each turn asks for every such row at once; a document past it
/// keeps the refusal of the rows left.
const MOST_TURNS: usize = 8;

/// The failed rows a picture answers whose own site keeps none and which nothing answered.
fn rows_of_the_marks(plan: &ArchivePlan, conversion: &Conversion) -> Vec<&'static str> {
    refused(conversion)
        .filter(|id| {
            fenced::pictured_by_its_own_step(id)
                && *id != fonts::EMBEDDED_PROGRAMS
                && !fenced::BLENDED.contains(id)
                && !plan.pictures_at(id)
        })
        .collect()
}

/// The rows nothing answered.
fn refused(conversion: &Conversion) -> impl Iterator<Item = &'static str> {
    conversion
        .decided
        .iter()
        .filter(|row| !row.decision.proceeds())
        .map(|row| row.requirement)
}

/// The forbidden annotations whose marks the pictures are to be drawn with (ADR 9871), or `None`
/// where their row does not name the picture, where every page's own steps kept them and every row
/// is answered, or where the document holds none a picture can take.
fn marks_to_take_along(
    (plan, document, input): (&ArchivePlan, &Document, &pdf_archive::Report),
    (conversion, _, prepared): &(Conversion, Option<Version>, Prepared),
) -> Option<fenced::TakenAlong> {
    let named = prepare::SUBTYPE_REQUIREMENTS
        .into_iter()
        .any(|site| plan.pictures_at(site));
    let of_the_marks = rows_of_the_marks(plan, conversion);
    let left = rows_to_picture(plan, conversion);
    let rows_answered = of_the_marks.is_empty() && left.is_empty();
    if rows_answered && (!named || prepared.unplaced_marks.is_empty()) {
        return None;
    }
    let removals = prepared.forbidden_annotations.as_ref().ok();
    let mut shown = removals
        .filter(|_| named)
        .map_or_else(BTreeMap::new, |removals| {
            prepare::shown_and_removed(
                document,
                plan,
                removals,
                prepared.hidden_annotations.as_ref().ok(),
            )
        });
    // A row whose fault an appearance that stays holds is answered with that one's marks.
    let removed = removals.map_or_else(BTreeSet::new, |removals| removals.at.clone());
    let faults = fenced::staying::faulty_objects(input, &left, &prepared.refused_streams);
    let with_a_fault = fenced::staying::with_a_fault(document, &faults, &removed);
    let held = with_a_fault.values().flatten().copied();
    let staying = fenced::staying::unshown(document, &faults, held);
    for (page, held) in with_a_fault {
        shown.entry(page).or_default().extend(held);
    }
    // A picture answers for the marks it holds, so an annotation it leaves out asks for none.
    let unplaced: BTreeMap<_, _> = prepared
        .unplaced_marks
        .iter()
        .filter(|&((at, page), _)| shown.get(page).is_some_and(|held| held.contains(at)))
        .map(|(&at, &asked)| (at, asked))
        .collect();
    if shown.is_empty() || (rows_answered && unplaced.is_empty()) {
        return None;
    }
    Some(fenced::TakenAlong {
        shown,
        staying,
        unplaced,
        of_the_marks,
    })
}

/// Whether `last` answers every row `before` did and more, or finds a page for an annotation's
/// marks it had none for.
fn answers_more(
    last: &(Conversion, Option<Version>, Prepared),
    before: &(Conversion, Option<Version>, Prepared),
) -> bool {
    let left: BTreeSet<&str> = refused(&last.0).collect();
    let was: BTreeSet<&str> = refused(&before.0).collect();
    left.is_subset(&was)
        && last.2.unplaced_marks.len() <= before.2.unplaced_marks.len()
        && (left.len() < was.len() || last.2.unplaced_marks.len() < before.2.unplaced_marks.len())
}

/// `last`, with what each row its pictures answered said before it was given one. A row they left
/// refused has no picture to explain.
fn with_what_came_before(
    mut last: (Conversion, Option<Version>, Prepared),
    first: &Conversion,
    pictured: &[&'static str],
) -> (Conversion, Option<Version>, Prepared) {
    let left: BTreeSet<&str> = refused(&last.0).collect();
    for row in &first.decided {
        if pictured.contains(&row.requirement)
            && !row.decision.proceeds()
            && !left.contains(row.requirement)
        {
            last.0.tried.push(Tried {
                site: row.requirement,
                step: None,
                because: describe_decision(row, false),
            });
        }
    }
    last
}

/// The decisions, taken again with a page kept as a picture where nothing a site names before that
/// step answered the document (ADR 9870).
///
/// **The picture is last because it keeps least**, and what the steps before it do is known only
/// once the document has been decided without it. So a first preparation keeps no page as a picture;
/// each row it leaves unanswered whose site names the step is then given one, and a row the pictures
/// themselves leave unanswered (a default no longer written beside them) is asked the same until
/// none is added. A document no site keeps as a picture is prepared once.
///
/// Where a picture does not answer its row either, the first decisions stand, whose sentences say
/// what the document holds, and the report adds why the picture could not be taken.
fn with_the_pictures_last(
    (plan, document, input, decisions): (
        &ArchivePlan,
        &Document,
        &pdf_archive::Report,
        Decisions<'_>,
    ),
    decide: impl Fn(&Provenance<'_>) -> (Conversion, Option<Version>, Prepared),
    provenance: &Provenance<'_>,
) -> (Conversion, Option<Version>, Prepared) {
    let mut first = decide(provenance);
    let mut pictured = provenance.pictured.to_vec();
    for row in rows_to_picture(plan, &first.0) {
        if !pictured.contains(&row) {
            pictured.push(row);
        }
    }
    let kept_alone = (!pictured.is_empty())
        .then(|| pictured_until_answered((plan, decisions), &decide, provenance, &mut pictured));
    let unanswered = kept_alone
        .as_ref()
        .map_or_else(Vec::new, |last| rows_to_picture(plan, &last.0));
    // The annotations' marks are drawn into the picture only where it does not answer without them,
    // or where the step before it had no page to put them on.
    let before = kept_alone.as_ref().unwrap_or(&first);
    if let Some(along) = marks_to_take_along((plan, document, input), before) {
        let mut pictured = pictured.clone();
        pictured.extend(along.unplaced.values().copied().collect::<BTreeSet<_>>());
        pictured.extend(&along.of_the_marks);
        let provenance = Provenance {
            along: Some(&along),
            ..*provenance
        };
        let last = pictured_until_answered((plan, decisions), &decide, &provenance, &mut pictured);
        if answers_more(&last, before) {
            let mut last =
                with_the_fewest_pictures(decisions, &decide, &provenance, last, &mut pictured);
            let mut unanswered = rows_to_picture(plan, &last.0);
            unanswered.extend(blended_and_unasked(plan, &last.0, &pictured));
            let refused = why_no_picture(&last, unanswered, &pictured);
            last.0.tried.extend(refused);
            return with_what_came_before(last, &first.0, &pictured);
        }
    }
    let Some(last) = kept_alone else {
        return first;
    };
    if unanswered.is_empty() {
        let mut last =
            with_the_fewest_pictures(decisions, &decide, provenance, last, &mut pictured);
        let unasked = blended_and_unasked(plan, &last.0, &pictured);
        let refused = why_no_picture(&last, unasked, &pictured);
        last.0.tried.extend(refused);
        return with_what_came_before(last, &first.0, &pictured);
    }
    first
        .0
        .tried
        .extend(why_no_picture(&last, unanswered, &pictured));
    first
}

/// Why a row's own picture was not taken where the document's count of decisions ended first.
const PICTURE_NOT_ASKED: &str = "its pages were not asked for as pictures, because one conversion \
     decides a document a bounded number of times and the requirements and embedded files before \
     this one took them all, so this says nothing of whether the picture would answer it";

/// For each row of `unanswered`, whose site names the picture and which `last`'s pictures did not
/// answer, why they did not. A row that is not among `pictured` was never given its picture, because
/// the document was decided as often as it may be first ([`MOST_TURNS`], [`Decisions`]), and nothing
/// else is said of it (ADR 10288).
fn why_no_picture(
    last: &(Conversion, Option<Version>, Prepared),
    unanswered: Vec<&'static str>,
    pictured: &[&'static str],
) -> Vec<Tried> {
    let because = last
        .2
        .substitutes
        .as_ref()
        .err()
        .map(Because::sentence)
        .filter(|because| *because != prepare::NOT_ASKED_FOR);
    unanswered
        .into_iter()
        .map(|site| {
            // A picture that was taken at a loss the site does not admit is refused for that loss.
            let unauthorised = last.0.decided.iter().find(|row| {
                row.requirement == site && matches!(row.decision, Decision::Unauthorised { .. })
            });
            Tried {
                site,
                step: Some(config::PICTURE_PAGE),
                because: match (because, unauthorised) {
                    _ if !pictured.contains(&site) => PICTURE_NOT_ASKED.to_owned(),
                    // No picture was made, so what the row's own remedy costs is not why.
                    (Some(because), _) => because.to_owned(),
                    (None, Some(row)) => describe_decision(row, false),
                    (None, None) => fenced::NO_PAGE_TAKES_IT.to_owned(),
                },
            }
        })
        .collect()
}

/// The decisions, taken again with the document's packet replaced where this conversion has to
/// write into it and nothing can be written there.
///
/// ISO 19005-2 section 6.6.6 and ISO 19005-4 section 6.7.5 ask the file to record what was done to
/// it, and a remedy whose entry has no place is withdrawn. Refusing the document over that refuses
/// it for where a record goes, so the entries go into the fresh packet the packet rows write, and
/// the producer's is kept or lost by those rows' own remedy (ADR 9854). The first decisions stand
/// where the second gain nothing: a conversion that needs no entry keeps its packet, and one
/// refused either way says what it said.
fn with_a_packet_that_takes_the_history(
    decide: impl Fn(&Provenance<'_>) -> (Conversion, Option<Version>, Prepared),
    provenance: &Provenance<'_>,
    omit_identification: bool,
) -> (Conversion, Option<Version>, Prepared) {
    let first = decide(provenance);
    let (conversion, _, prepared) = &first;
    if !prepared.packet_takes_no_entry() {
        return first;
    }
    let recorded = !prepared.attachments.is_empty()
        || prepared.permissions_history.is_some()
        || prepared.written_first;
    if conversion.proceeds()
        && !rewrites_wanted(conversion, omit_identification, false, recorded)
            .contains(&Rewrite::IdentificationSchema)
    {
        return first;
    }
    let second = decide(&Provenance {
        packet_takes_no_entry: true,
        ..*provenance
    });
    if second.0.proceeds() || (!conversion.proceeds() && second.2.metadata.is_ok()) {
        second
    } else {
        first
    }
}

/// What every decision needs, worked out once more where a decision takes a loss the page lists.
///
/// **The page is composed after the decisions it lists** (ADR 6973). A row whose loss each document
/// decides costs it only where this document's decision takes it, and that decision is read off the
/// preparations; so where one takes a loss its profile asked stated, the preparations are made again
/// with the decided losses known, and the page lists them. No decision at those rows reads the page,
/// so the second preparation decides them as the first did. It costs a second preparation of a
/// document that takes such a loss under a profile stating it, and nothing for any other.
fn prepared_after_the_stated_decisions(
    plan: &ArchivePlan,
    (document, source): (&Document, &Document),
    input: &pdf_archive::Report,
    departed_ids: &BTreeSet<&'static str>,
    omit_identification: bool,
    provenance: &Provenance<'_>,
    remedies: &Remedies,
) -> Prepared {
    let prepare = |plan: &ArchivePlan, decided, unknown| {
        Prepared::of(
            plan,
            document,
            source,
            input,
            omit_identification,
            &Provenance {
                decided,
                unknown,
                ..*provenance
            },
            remedies,
        )
    };
    let mut prepared = prepare(plan, &[], UnknownByRow::NONE);
    // A second preparation for a second reason: an annotation of the `hidden-on-screen` shape is
    // kept on the condition that the file's history names it, and where the packet will not take
    // the entry the annotation has the answer it has with no row for the shape, which needs no
    // entry (ADR 9848). A file is not refused for an annotation the window did not show.
    let without_the_shape = prepared.hidden_on_screen_unrecorded().then(|| ArchivePlan {
        annotation_flags: plan
            .annotation_flags
            .map(AnnotationFlagAnswers::with_no_row_for_the_screen),
        ..plan.clone()
    });
    let plan = without_the_shape.as_ref().unwrap_or(plan);
    if without_the_shape.is_some() {
        prepared = prepare(plan, &[], UnknownByRow::NONE);
    }
    let decided = losses_decided_per_document(
        plan,
        (document, source),
        input,
        departed_ids,
        remedies,
        &prepared,
    );
    if decided.is_empty() {
        prepared
    } else {
        // The page names the fonts of the codes without a character, which this preparation found.
        let unknown = prepared.unknown_characters();
        prepare(plan, &decided, &unknown)
    }
}

/// One failed requirement's decision: the file's own answer, the picture of its pages where nothing
/// before that step answered it ([`with_the_pictures_last`]), a derivation's appended pages, the
/// operator's configured answer, and the decision table, in that order.
fn decision_for(
    plan: &ArchivePlan,
    remedies: &Remedies,
    input: &pdf_archive::Report,
    judgement: &pdf_archive::Judgement,
    prepared: &Prepared,
) -> Decision {
    // Every object it failed at is one the file, written whole, does not hold (ADR 10691).
    if judgement.is_left_out() {
        return Decision::Mechanical(Rewrite::WholeFileRewritten);
    }
    decided_by_the_file(judgement.id, prepared)
        .or_else(|| decision::kept_as_a_picture(judgement, plan, prepared))
        .or_else(|| appended_pages(remedies, judgement.id, prepared))
        .or_else(|| configured(plan, remedies, judgement.id, prepared))
        .unwrap_or_else(|| {
            let operators = |id| configured(plan, remedies, id, prepared);
            as_the_site_was_answered(
                plan,
                judgement.id,
                decide(input, judgement, (plan, &operators), prepared),
            )
        })
}

/// A decision taken on a loss accepted elsewhere, undone where the configuration answers this
/// site `stop` (ADR 9554).
///
/// A stop answers what this site's own remedy costs. A photograph another row grants costs none of
/// that: it keeps what the requirement forbids as the page's colours, so the page is written under
/// its own losses (ADR 2889).
fn as_the_site_was_answered(plan: &ArchivePlan, id: &str, decision: Decision) -> Decision {
    match decision {
        Decision::Authorised { losses, rewrite }
            if plan.stopped.stops_at(id)
                && config::losses_at(id)
                    .is_some_and(|own| losses.iter().any(|loss| own.contains(loss))) =>
        {
            Decision::Unauthorised { losses, rewrite }
        }
        decision => decision,
    }
}

/// The losses this document's decisions take at the rows whose loss each document decides and
/// whose profile asked it stated, each with its requirement (ADR 6973).
///
/// Each decision is [`decision_for`]'s, the one the conversion takes: before the page lists the
/// row, [`unstated`] owes it nothing, so the decision is the row's own.
fn losses_decided_per_document(
    plan: &ArchivePlan,
    (document, source): (&Document, &Document),
    input: &pdf_archive::Report,
    departed_ids: &BTreeSet<&'static str>,
    remedies: &Remedies,
    prepared: &Prepared,
) -> Vec<(&'static str, Losses)> {
    let (_, raised) = raised_judgements(prepared, input, document, source);
    input
        .failures()
        .chain(raised.iter())
        .filter(|judgement| {
            !departed_ids.contains(judgement.id)
                && config::stated_by_its_decision(judgement.id).is_some()
                && stated_by_its_row(plan, judgement.id).is_some()
        })
        .filter_map(
            |judgement| match decision_for(plan, remedies, input, judgement, prepared) {
                Decision::Authorised { losses, .. } => {
                    // An appearance row answered by the annotation's removal costs what the
                    // subtype row says of it: that row lists the annotation where its marks went,
                    // and nothing where they stayed (ADR 9871).
                    let losses = if decision::APPEARANCE_ROWS.contains(&judgement.id) {
                        losses.without(Losses::one(Loss::ForbiddenAnnotation))
                    } else {
                        losses
                    };
                    let own = plan
                        .preservations
                        .iter()
                        .any(|preservation| preservation.site == judgement.id);
                    match config::stated_elsewhere(judgement.id) {
                        // The press an operator names costs its loss at these rows whatever the
                        // borrowed row states, and that row's page is the one there is for it
                        // (ADR 9873).
                        Some((_, granted)) if !own => {
                            let stated = losses
                                .iter()
                                .filter(|loss| *loss == granted || *loss == Loss::PressAssumed)
                                .fold(Losses::default(), Losses::with);
                            (!stated.is_empty()).then_some((judgement.id, stated))
                        }
                        _ => (!losses.is_empty()).then_some((judgement.id, losses)),
                    }
                }
                _ => None,
            },
        )
        .collect()
}

/// The row stating `id`'s loss on the appended page, where one does: `append-statement` as its
/// own step rather than after a keeping one, or the row that grants the loss `id`'s decision takes
/// ([`config::stated_elsewhere`]).
fn stated_by_its_row<'a>(plan: &'a ArchivePlan, id: &str) -> Option<&'a Preservation> {
    let own = |site: &str| {
        plan.preservations.iter().find(|preservation| {
            preservation.site == site && preservation.statement.is_some() && !preservation.by_page
        })
    };
    own(id).or_else(|| own(config::stated_elsewhere(id)?.0))
}

/// The requirement no encrypted file meets.
const NO_ENCRYPTION: &str = "file-structure/no-encryption";

/// The requirements the source met and the file to be written would fail, as the failed judgements
/// they are decided as (`doc/adr/2522`), with the identifiers and the number of places of each.
///
/// The rebuilt file of an encrypted source carries no `/Encrypt` and meets
/// `file-structure/no-encryption`; the source did not, and the answer to it is the loss the
/// encryption's own decision takes, with the claim read from the source (`doc/adr/2523`).
fn raised_judgements(
    prepared: &Prepared,
    input: &pdf_archive::Report,
    document: &Document,
    source: &Document,
) -> (Vec<(&'static str, usize)>, Vec<pdf_archive::Judgement>) {
    let mut ids = prepared.raised.clone();
    if source.is_encrypted() && !document.is_encrypted() {
        ids.push((NO_ENCRYPTION, 1));
    }
    let judgements = ids
        .iter()
        .filter_map(|(id, places)| {
            input
                .judgements
                .iter()
                .find(|judgement| judgement.id == *id)
                .map(|met| pdf_archive::Judgement {
                    outcome: Outcome::Failed {
                        places: Vec::new(),
                        total: *places,
                    },
                    ..met.clone()
                })
        })
        .collect();
    (ids, judgements)
}

/// Why a metadata requirement is refused where the replacement that would meet it was decided
/// nowhere.
///
/// A requirement the caller departed from is not decided, so a replaced packet whose replacement
/// no decided row asks for is one nothing in this conversion writes.
const REPLACEMENT_NOT_DECIDED: &str = "the packet this requirement failed in is one ISO 19005-2 \
     section 6.6.2.1's replacement composes afresh, and no requirement of that section was \
     decided for this conversion, so nothing here edits or replaces it";

/// **A metadata requirement met at a stream by ISO 19005-2 section 6.6.2.1's replacement**
/// (`doc/adr/2442`, `doc/adr/2455`).
///
/// A packet this tree cannot read is replaced by one stating no property at all, and a packet
/// stating no property uses no extension schema (section 6.6.2.3.2), states no amendment
/// identifier (section 6.6.4), no structure field and no property outside its schema (section
/// 6.6.2.3.1, `doc/adr/2676`) — so where every stream
/// one of those requirements failed at is replaced and none edited, the replacement is what meets
/// it, and the decision is the one the packet's own requirement took: the same rewrite, the same
/// loss under the same authorisation or `preserve`, and nothing lost twice. The editor would have
/// written into bytes nothing writes. Where the packet requirements took different decisions, the
/// one that stops the conversion is named, since that is the one the conversion stops for.
fn met_by_the_replacement(decided: &mut [Decided], prepared: &Prepared) {
    let met: Vec<&str> = [
        (
            prepare::SCHEMA_REQUIREMENT,
            prepared
                .properties
                .as_ref()
                .is_ok_and(prepare::Cleaned::only_replaced),
        ),
        (
            prepare::SCHEMAS_REQUIREMENT,
            prepared
                .described
                .as_ref()
                .is_ok_and(prepare::SchemasDescribed::only_replaced),
        ),
        (
            prepare::FIELDS_SITE,
            prepared
                .fields_described
                .as_ref()
                .is_ok_and(prepare::FieldsDescribed::only_replaced),
        ),
    ]
    .into_iter()
    .filter_map(|(requirement, met)| met.then_some(requirement))
    .collect();
    if met.is_empty() {
        return;
    }
    let replacements: Vec<Decision> = decided
        .iter()
        .filter(|row| prepare::PACKET_REQUIREMENTS.contains(&row.requirement))
        .map(|row| row.decision.clone())
        .collect();
    let replacement = replacements
        .iter()
        .find(|decision| !decision.proceeds())
        .or_else(|| replacements.first())
        .cloned()
        .unwrap_or(Decision::Refused(Because::NotBuiltYet(
            REPLACEMENT_NOT_DECIDED,
        )));
    for row in decided
        .iter_mut()
        .filter(|row| met.contains(&row.requirement))
    {
        row.decision = replacement.clone();
    }
}

/// Why a describing row is refused where the edit that ended it was decided nowhere.
const EARLIER_EDIT_NOT_DECIDED: &str = "every property or field this requirement failed at is \
     taken out or described by another requirement's edit of the same packet, and that edit was \
     not decided for this conversion, so nothing here meets the requirement";

/// **ISO 19005-2 sections 6.6.2.3.1 and 6.6.2.3.2 met by an edit made before the describing one**
/// (ADR 8653).
///
/// Where every stream the describing row failed at was left needing nothing by an earlier editor —
/// the container's discard taking a property its incomplete description failed to describe, say —
/// the describing editor writes nothing, and the row is met by that edit or not at all. So the
/// row's decision is the edit's own row's: the same rewrite under the same authorisation, or the
/// refusal that stops the conversion, as [`met_by_the_replacement`] gives a replaced packet's.
fn met_by_an_earlier_edit(decided: &mut [Decided], prepared: &Prepared) {
    let ended = [
        (
            prepare::SCHEMAS_REQUIREMENT,
            prepared
                .described
                .as_ref()
                .ok()
                .and_then(prepare::SchemasDescribed::only_ended),
        ),
        (
            prepare::FIELDS_SITE,
            prepared
                .fields_described
                .as_ref()
                .ok()
                .and_then(prepare::FieldsDescribed::only_ended),
        ),
    ];
    for (requirement, by) in ended {
        let Some(by) = by else {
            continue;
        };
        let enders: BTreeSet<&str> = by
            .iter()
            .flat_map(|edit| edit.requirements().iter().copied())
            .collect();
        let decisions: Vec<Decision> = decided
            .iter()
            .filter(|row| enders.contains(row.requirement))
            .map(|row| row.decision.clone())
            .collect();
        let decision = decisions
            .iter()
            .find(|decision| !decision.proceeds())
            .or_else(|| decisions.first())
            .cloned()
            .unwrap_or(Decision::Refused(Because::NotBuiltYet(
                EARLIER_EDIT_NOT_DECIDED,
            )));
        for row in decided
            .iter_mut()
            .filter(|row| row.requirement == requirement)
        {
            row.decision = decision.clone();
        }
    }
}

/// **ISO 19005-2 section 6.6.2.3.1 met by restating rather than removing** (ADR 4610).
///
/// Where every property the requirement failed at is an unordered array of one item that its
/// schema defines as ordered, an ordered array of at most one item that its schema defines as
/// unordered (ADR 6029), a date whose difference from UTC alone is in the other format
/// (ADR 4717), an integer or a truth value outside its type's spelling (ADR 6077), or an array of
/// one simple item where its schema defines a simple value (ADR 6197),
/// [`prepare::Cleaned::only_restated`] holds, and the row is mechanical: nothing is cut, so the
/// loss the row's own answer names is not taken and needs nobody's authorisation. The row names
/// [`Rewrite::OneItemArrayOrdered`] where an array was restated as ordered,
/// [`Rewrite::OneItemArrayUnordered`] where one was restated only as unordered,
/// [`Rewrite::OneItemArrayAsItsItem`] where one was restated only as its item,
/// [`Rewrite::DateZoneInOneFormat`] where a date was and no array,
/// [`Rewrite::DateFromThePdfGrammar`] where only a date in §7.9.4's grammar was (ADR 6341), and
/// [`Rewrite::ValueInItsTypesSpelling`] where only spellings were; the report lists every
/// property restated, whichever way.
fn met_by_the_restatement(decided: &mut [Decided], prepared: &Prepared) {
    let Ok(cleaned) = prepared.properties.as_ref() else {
        return;
    };
    if !cleaned.only_restated() {
        return;
    }
    let rewrite = if !cleaned.restated.is_empty() {
        Rewrite::OneItemArrayOrdered
    } else if !cleaned.unordered.is_empty() {
        Rewrite::OneItemArrayUnordered
    } else if !cleaned.unwrapped.is_empty() {
        Rewrite::OneItemArrayAsItsItem
    } else if !cleaned.dates.is_empty() {
        Rewrite::DateZoneInOneFormat
    } else if !cleaned.pdf_dates.is_empty() {
        Rewrite::DateFromThePdfGrammar
    } else {
        Rewrite::ValueInItsTypesSpelling
    };
    for row in decided
        .iter_mut()
        .filter(|row| row.requirement == prepare::SCHEMA_REQUIREMENT)
    {
        row.decision = Decision::Mechanical(rewrite);
    }
}

/// **ISO 19005-2 and ISO 19005-4 section 6.3.3 met at no cost** (ADR 6103).
///
/// Where every rollover and down appearance the reduction removes is the normal appearance written
/// again, [`prepare::ExtraAppearanceStates::only_the_normal_again`] holds: ISO 32000-2 Table 170
/// defaults each removed key to `/N`, so a reader draws in every state what it drew before, and the
/// row is mechanical rather than [`Loss::AppearanceStates`]. The removal is the same either way.
fn met_by_the_normal_again(decided: &mut [Decided], prepared: &Prepared) {
    if !prepared
        .extra_appearance_states
        .as_ref()
        .is_ok_and(prepare::ExtraAppearanceStates::loses_nothing)
    {
        return;
    }
    for row in decided.iter_mut() {
        if let Decision::Unauthorised {
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
            ..
        }
        | Decision::Authorised {
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::ExtraAppearanceStatesRemoved);
        }
    }
}

/// Why a row the retyping would end is refused where the refiling was not decided: it is the
/// refiling that takes the font out of the row's population.
const REFILING_NOT_DECIDED: &str = "a requirement ISO 19005 states of TrueType fonts alone failed \
     only at fonts that would be written as Type1 fonts, which their font programs' refiling \
     does, and that refiling was not decided for this conversion, so nothing ends the \
     requirement";

/// Gives each row ISO 19005 states of TrueType fonts alone that failed only at fonts the
/// refiling writes as `Type1` the refiling's own decision: those fonts leave the row's population
/// with the retyping, so the row is ended if the refiling proceeds and refused by its sentence if
/// it does not (`doc/adr/3089`). The row's own rewrite never reaches those fonts, because its
/// preparation read the report without them.
fn met_by_the_retyping(decided: &mut [Decided], prepared: &Prepared) {
    if prepared.ended_by_retyping.is_empty() {
        return;
    }
    let refiling = decided
        .iter()
        .find(|row| row.requirement == font_files::REQUIREMENT)
        .map_or(
            Decision::Refused(Because::NotBuiltYet(REFILING_NOT_DECIDED)),
            |row| row.decision.clone(),
        );
    for row in decided
        .iter_mut()
        .filter(|row| prepared.ended_by_retyping.contains(row.requirement))
    {
        row.decision = refiling.clone();
    }
}

/// The sentence a person is owed where an embedded-file row answered each file on its own.
///
/// Not [`PRESERVED_AS_A_PAGE`]'s, because a file the row's `on-failure = "discard"` removed is
/// lost rather than kept, and the report's list per file says which each was (`doc/adr/2536`).
const EACH_FILE_ANSWERED: &str = "each embedded file this target does not admit is laid out on \
     pages appended to the document where this reader can lay it out, and is otherwise removed \
     as the configuration's on-failure says; the report names each file with its own answer";

/// What a `preserve` by page that answered a site says the operator agreed to.
///
/// Two sentences rather than one at the annotation sites, and `preserve::PRESERVED_MARKS_AS_A_PAGE`
/// says why: the remedy keeps the marks and does not keep the annotation, so an operator told the
/// packet site's sentence would think nothing had gone; and a third where the row's second step
/// took some annotation's marks as well (ADR 8942).
fn preserved_warning(rewrite: Rewrite, composed: &preserve::Composed) -> &'static str {
    match rewrite {
        Rewrite::ForbiddenAnnotationRemoved if !composed.unkept_marks.is_empty() => {
            MARKS_KEPT_OR_NAMED
        }
        Rewrite::ForbiddenAnnotationRemoved => PRESERVED_MARKS_AS_A_PAGE,
        Rewrite::EmbeddedFileRemoved => EACH_FILE_ANSWERED,
        _ => PRESERVED_AS_A_PAGE,
    }
}

/// The warning at a forbidden-annotation row whose second step took some annotation's marks.
///
/// Not [`PRESERVED_MARKS_AS_A_PAGE`]'s alone, because an annotation the row's `on-failure =
/// "discard"` removed, or one the flag row removes (ADR 9551), loses its marks as well, and the report's list of removed annotations names
/// each with the reason no page carried them (ADR 8942).
const MARKS_KEPT_OR_NAMED: &str = "each annotation ISO 19005 does not admit is gone with the sound, \
     movie, rendition or 3D artwork it named; what it drew is kept where ISO 32000-2 \u{a7}12.5.5 \
     had it — on the producer's own page where nothing forbids it and on an appended page \
     otherwise — and where no page can carry it, or its flags kept it off a device and the \
     configuration removes such an annotation, it goes with the annotation; the report names each \
     such annotation with its reason";

/// The decision at a site `derive:<tool>:append` answered, where it answered one.
///
/// `doc/rfc/0014` section 5: the attachment is removed — the table's rewrite for the site — and the
/// derived file's pages are what keep it, so the decision is the removal's and `rewrites_wanted`
/// adds the pages beside it, as for a `preserve` by page (`doc/adr/2539`).
fn appended_pages(remedies: &Remedies, id: &str, prepared: &Prepared) -> Option<Decision> {
    if !remedies.derive_sites.contains(id)
        || !remedies.appended.values().any(|file| file.site == id)
    {
        return None;
    }
    if !prepared.recorded_provenance {
        return Some(Decision::Refused(Because::NotBuiltYet(NOT_RECORDED)));
    }
    Some(match &prepared.preserved {
        Ok(composed)
            if composed
                .attachments
                .iter()
                .any(|outcome| outcome.site == id) =>
        {
            Decision::Configured {
                kind: RemedyKind::Derive,
                rewrite: Rewrite::EmbeddedFileRemoved,
                warns: DERIVED_NOT_ORIGINAL,
            }
        }
        Ok(_) => Decision::Refused(Because::NotBuiltYet(NOTHING_TO_PRESERVE)),
        Err(because) => Decision::Refused(because.clone()),
    })
}

/// The `derive` or `supply` answer a site was given, with its rewrite and the sentence it warns.
fn derived_or_supplied(
    remedies: &Remedies,
    id: &'static str,
) -> Option<(RemedyKind, Rewrite, &'static str)> {
    if remedies.derive_sites.contains(id) {
        Some((
            RemedyKind::Derive,
            Rewrite::DerivedEmbeddedFile,
            DERIVED_NOT_ORIGINAL,
        ))
    } else {
        // The rewrite is the site's rather than the kind's: `supply` writes an embedded file's
        // media type at one site and a colourant's agreed definition at another.
        remedies.supply_sites.get(id).map(|rewrite| {
            let warns = if *rewrite == Rewrite::SeparationAgreed {
                remedies::RECOLOURED_BY_THE_OPERATOR
            } else {
                SUPPLIED_BY_THE_OPERATOR
            };
            (RemedyKind::Supply, *rewrite, warns)
        })
    }
}

/// Whether `id` is a transfer-function row the operator answered by keeping the functions as a
/// file (`doc/adr/9431`).
fn keeps_the_transfer_functions(plan: &ArchivePlan, id: &str) -> bool {
    transfer::ROWS.contains(&id)
        && plan
            .preservations
            .iter()
            .any(|preservation| preservation.site == id && preservation.by_attachment)
}

/// The decision a transfer-function row's `preserve` by attachment takes (`doc/adr/9431`).
///
/// The three rows share one removal and one cost ([`decision`]'s `stated_where_free`), so the
/// question is about the document rather than the row: where every function removed is the
/// identity there is nothing to keep and the table's statement stands (`None`); where any is not,
/// the answer is the file only if every row whose removal took a function has its file, and
/// otherwise it is the table's loss again, which the operator may or may not have authorised. A
/// file that could not be filed refuses with the filing's own reason, as every attachment does.
fn transfer_functions_kept(prepared: &Prepared) -> Option<Decision> {
    let transfers = match &prepared.owed.transfers {
        Ok(transfers) => transfers,
        Err(because) => return Some(Decision::Refused(because.clone())),
    };
    if transfers.costs_nothing() {
        return None;
    }
    let attached = match &prepared.attached {
        Ok(attached) => attached,
        Err(because) => return Some(Decision::Refused(because.clone())),
    };
    transfer::ROWS
        .iter()
        .filter(|row| transfers.file_for(row).is_some())
        .all(|row| attached.rows.iter().any(|file| file.site == *row))
        .then_some(Decision::Configured {
            kind: RemedyKind::Preserve,
            rewrite: Rewrite::TransferFunctionRemoved,
            warns: PRESERVED_TRANSFER_FUNCTION,
        })
}

/// The sentence a `preserve` by attachment at `id` is owed: the XFDF file and the three halftone
/// rows' files each say what their removal costs beside what the file keeps (ADRs 9407, 9447,
/// 9471), and every other file keeps bytes nothing read.
fn preserved_by_attachment(id: &str) -> &'static str {
    if id == config::PRESERVABLE_AS_XFDF {
        PRESERVED_AS_XFDF
    } else {
        halftones::preserved(id).unwrap_or(PRESERVED_AS_AN_ATTACHMENT)
    }
}

/// The decision a configured remedy takes about one requirement, where one reached it.
///
/// Three answers, in the order they are reached:
///
/// - the remedy was carried out at **every** place the requirement failed, so the conversion
///   changes the file and the decision carries the sentence a person is owed about it
///   (`doc/questions/A55`'s *this is derived, not original*, and `supply`'s own);
/// - the remedy needs a program the caller has not run yet, so the requirement is refused for this
///   pass with [`Because::AwaitingTool`] and the invocation is in `report.requested`;
/// - the configuration named nothing that reached this requirement, and `None` sends it to the
///   decision table as before.
///
/// **A packet that will not take the provenance entry withdraws the remedy**, which is
/// `doc/questions/A48`'s construction applied to `A55`'s: the permission and its condition are one
/// thing, and a converter that kept the first while dropping the second would be helping itself to
/// a licence it had not earned.
fn configured(
    plan: &ArchivePlan,
    remedies: &Remedies,
    id: &'static str,
    prepared: &Prepared,
) -> Option<Decision> {
    // **`preserve` answers before the other two are looked at**, because it is the only configured
    // remedy that answers a requirement the table would otherwise *authorise a loss* for: the
    // properties come out of the packet either way, and what the operator asked for is that what
    // comes out is still in the archive. A preservation that could not be composed refuses with
    // the composition's own reason rather than falling through to the loss — the operator asked
    // for the content kept, and losing it instead would be answering a question nobody put.
    // **ISO 19005-4 Annex A.2, answered by a remedy the operator asked for at another site.** A
    // PDF/A-4f file states an `/EmbeddedFiles` key, and a document holding nothing embedded is
    // refused for that target with the sentence *attaching one would be adding content no source
    // states*. A `preserve` by attachment files one — out of the document's own bytes — so the
    // sentence is not true of this conversion and the requirement is met by its output
    // (`doc/adr/1270`).
    if let Some(answer) = configured_prepared(plan, id, prepared) {
        return Some(answer);
    }
    if keeps_the_transfer_functions(plan, id) {
        return transfer_functions_kept(prepared);
    }
    // **The attachment is asked first, and for the page's own reason.** `doc/rfc/0007` section
    // 4.6.1 makes the two mechanisms a choice rather than a fallback, so a row asking for the
    // bytes kept as a file is answered by the file or refused with the attachment's own reason —
    // never by a page nobody asked for. `original = "both"` asks for the two together, and then
    // the page is what the sentence names, because the page is what a reader of the archive sees.
    if plan
        .preservations
        .iter()
        .any(|preservation| preservation.site == id && preservation.by_attachment)
        && !plan
            .preservations
            .iter()
            .any(|preservation| preservation.site == id && preservation.by_page)
    {
        return Some(match &prepared.attached {
            Ok(attached) if attached.rows.iter().any(|row| row.site == id) => {
                match decision::rewrite_for(id) {
                    Some(rewrite) => Decision::Configured {
                        kind: RemedyKind::Preserve,
                        rewrite,
                        warns: preserved_by_attachment(id),
                    },
                    None => Decision::Refused(Because::NotBuiltYet(NO_REWRITE_TO_PRESERVE_BESIDE)),
                }
            }
            Ok(_) => Decision::Refused(Because::NotBuiltYet(NOTHING_TO_PRESERVE)),
            Err(because) => Decision::Refused(because.clone()),
        });
    }
    if plan
        .preservations
        .iter()
        .any(|preservation| preservation.site == id && preservation.by_page)
    {
        // An annotation row whose removed annotations drew nothing owes no page, so neither the
        // composition nor its record decides it (ADR 3359).
        if drew_nothing_row(id, prepared) {
            return Some(DREW_NOTHING_TO_PRESERVE);
        }
        return Some(match &prepared.preserved {
            // The rewrite named is the *table's* for this site — the property removal, the
            // annotation removal — because that is what makes the file conform; the pages are
            // what keep what it takes away, and `rewrites_wanted` adds `PreservedAsPage` beside
            // it. A site the table answers with no single rewrite cannot be preserved, and says
            // so rather than writing pages beside a requirement still failing.
            // An embedded-file row is answered per file (`doc/adr/2536`), and a row whose every
            // file took `on-failure = "discard"` has answered the site with no page at all.
            // One removal takes the annotations all four subtype rows report, so marks carried
            // under one of them answer each (`doc/adr/2051` section 4, `doc/adr/3359`).
            Ok(composed)
                if composed.carried.iter().any(|row| {
                    row.site == id
                        || (prepare::SUBTYPE_REQUIREMENTS.contains(&row.site)
                            && prepare::SUBTYPE_REQUIREMENTS.contains(&id))
                }) || composed
                    .attachments
                    .iter()
                    .any(|outcome| outcome.site == id)
                    || (prepare::SUBTYPE_REQUIREMENTS.contains(&id)
                        && !composed.unkept_marks.is_empty()) =>
            {
                match decision::rewrite_for(id) {
                    Some(rewrite) => Decision::Configured {
                        kind: RemedyKind::Preserve,
                        rewrite,
                        warns: preserved_warning(rewrite, composed),
                    },
                    None => Decision::Refused(Because::NotBuiltYet(NO_REWRITE_TO_PRESERVE_BESIDE)),
                }
            }
            Ok(composed) => carrying_nothing(id, prepared, composed),
            Err(because) => Decision::Refused(because.clone()),
        });
    }
    if let Some(kept) = kept_where_it_is(plan, id, prepared) {
        return Some(kept);
    }
    if remedies.unlisted_stopped.contains(id) {
        return Some(UNLISTED_STOPPED);
    }
    if let Some((kind, rewrite, warns)) = derived_or_supplied(remedies, id) {
        if !prepared.recorded_provenance {
            return Some(Decision::Refused(Because::NotBuiltYet(NOT_RECORDED)));
        }
        if let Some(refused) = supply_not_carried_out(kind, rewrite, prepared) {
            return Some(refused);
        }
        return Some(Decision::Configured {
            kind,
            rewrite,
            warns,
        });
    }
    if remedies.pending.iter().any(|request| request.site == id) {
        return Some(Decision::Refused(Because::AwaitingTool(
            remedies::AWAITING_TOOL,
        )));
    }
    // **A derivation that was run and did not answer refuses the site**, rather than falling
    // through to whatever the decision table would have done. `doc/rfc/0007` section 4.2: what
    // comes back is not trusted, so a tool that failed, declined or produced something other than
    // what it promised has answered nothing — and offering the operator the table's authorised
    // loss instead would be answering a question they did not put. The report already carries the
    // row saying which of the three it was.
    remedies
        .derived_report
        .iter()
        .any(|row| row.site == id && row.outcome != DerivedOutcome::Attached)
        .then_some(Decision::Refused(Because::NotBuiltYet(
            DERIVATION_DID_NOT_ANSWER,
        )))
}

/// The refusal a `supply` takes where this document cannot take the rewrite that carries it out.
///
/// **A supplied fact carried out by the table's own rewrite is gated as the table is**: the
/// operator answered the question, and whether this document can take the rewrite is still the
/// preparation's to say, with its own reason — a structure field in another namespace than its
/// type's is refused whoever wrote the sentence (`doc/adr/2082`). A rewrite no preparation stops
/// has no obstacle, so a `supply` carried out by its own rewrite passes untouched.
fn supply_not_carried_out(
    kind: RemedyKind,
    rewrite: Rewrite,
    prepared: &Prepared,
) -> Option<Decision> {
    if kind != RemedyKind::Supply {
        return None;
    }
    prepared.obstacle(rewrite).map(Decision::Refused)
}

/// **`append-statement` takes its loss only with its page** (`doc/rfc/0014` section 4).
///
/// Where the statement is the row's first step the site is answered by the table's own removal,
/// as `discard` answers it, and the page is what the step adds. A page that could not be composed
/// refuses the site with the composition's own sentence rather than letting the removal go ahead
/// unstated, which would be a different step from the one the operator named. The step after
/// `preserve:append` is the preservation's, and [`configured`]'s page branch answers it. At a
/// halftone row whose list goes on to `discard` (`doc/adr/2562`), the objects a page that could
/// not be composed would have listed are handed to it, `doc/rfc/0014` section 3's rule for a step
/// that fails, and the removal goes ahead with the report naming the composition's sentence
/// beside it ([`statement_handed_on`]).
fn statement_not_composed(
    plan: &ArchivePlan,
    id: &'static str,
    prepared: &Prepared,
) -> Option<Decision> {
    match unstated(plan, id, prepared)? {
        (Some(_), _) => None,
        (None, because) => Some(Decision::Refused(because)),
    }
}

/// The site `append-statement` handed on, where it did: the step that took its objects and the
/// composition's own sentence for why no page lists them (`doc/adr/2591`).
fn statement_handed_on(
    plan: &ArchivePlan,
    id: &'static str,
    prepared: &Prepared,
) -> Option<Unstated> {
    match unstated(plan, id, prepared)? {
        (Some(then), because) => Some(Unstated {
            site: id,
            then,
            because: because.sentence(),
        }),
        (None, _) => None,
    }
}

/// Why no statement lists the site's objects, where its row names `append-statement` and none
/// does, with the step that takes them where the row hands them on.
///
/// `None` where the row names no statement, or the page lists the site.
///
/// At a row whose loss each document decides, `None` too where this document's decision took no
/// loss to state, which is every such row before the page is composed (ADR 6973).
fn unstated(
    plan: &ArchivePlan,
    id: &'static str,
    prepared: &Prepared,
) -> Option<(Option<RemedyKind>, Because)> {
    let preservation = stated_by_its_row(plan, id)?;
    // Every annotation the flag row was asked about was kept by a shape, so there is no removal to
    // state (ADR 9872).
    if id == in_place::PRINTABLE_AND_VISIBLE
        && prepared
            .hidden_annotations
            .as_ref()
            .is_ok_and(|hidden| hidden.at.is_empty())
    {
        return None;
    }
    if config::stated_by_its_decision(id).is_some()
        && !prepared.decided_losses.iter().any(|(site, _)| *site == id)
    {
        return None;
    }
    unstated_by(preservation, id, prepared)
}

/// [`unstated`] for the requirement `id`, whose loss `preservation`'s row states: the row's own
/// site, or the header's, whose losses the row granting them states (ADR 6949).
fn unstated_by(
    preservation: &Preservation,
    id: &'static str,
    prepared: &Prepared,
) -> Option<(Option<RemedyKind>, Because)> {
    // An information row's statement lists the entries its second step removed and nothing else,
    // under the row the document failed (`doc/adr/2681`): where the preparation removed none, or
    // refused the row for its own reason, there is nothing for a page to state, and where the page
    // lists either row it states them all.
    if prepare::INFORMATION_REQUIREMENTS.contains(&id)
        && (prepared.information.as_ref().map_or(true, |moved| {
            moved.entries.iter().all(|entry| entry.removed.is_none())
        }) || prepared.preserved.as_ref().is_ok_and(|composed| {
            composed.statement.as_ref().is_some_and(|page| {
                page.sites
                    .iter()
                    .any(|site| prepare::INFORMATION_REQUIREMENTS.contains(site))
            })
        }))
    {
        return None;
    }
    let handed_on = config::statement_hands_on(&preservation.site)
        && preservation.no_page_carries == RemedyKind::Discard;
    let because = match &prepared.preserved {
        Ok(composed)
            if composed
                .statement
                .as_ref()
                .is_some_and(|page| page.sites.contains(&id)) =>
        {
            return None;
        }
        Ok(_) if handed_on => Because::NotBuiltYet(statement::NOTHING_LISTED),
        Ok(_) => Because::NotBuiltYet(statement::NOTHING_STATED),
        Err(because) => because.clone(),
    };
    Some((handed_on.then_some(preservation.no_page_carries), because))
}

/// The decision a `preserve` that moves nothing takes, where one answers this requirement.
///
/// **`doc/adr/1285` and `doc/adr/1286`.** The clause at each of these sites leaves one way to
/// conform that takes nothing out of the document, so the answer is a rewrite of its own rather
/// than a page or a file beside the table's removal — and a preparation that cannot reach the
/// object refuses with its own sentence rather than falling through to the removal the operator
/// did not choose.
///
/// A row whose own step is `append-statement` keeps nothing: it takes the table's removal and
/// lists it on the appended page ([`stated_by_its_row`]), so it is not answered here (ADR 9556).
fn kept_where_it_is(plan: &ArchivePlan, id: &'static str, prepared: &Prepared) -> Option<Decision> {
    if !plan
        .preservations
        .iter()
        .any(|preservation| preservation.site == id && preservation.statement.is_none())
    {
        return None;
    }
    let (obstacle, rewrite, warns) = match id {
        in_place::PRINTABLE_AND_VISIBLE => (
            prepared.hidden_annotations.as_ref().err().cloned(),
            Rewrite::HiddenAnnotationShown,
            in_place::SHOWN,
        ),
        cmaps::SITE => (
            prepared.shipped_cmaps.as_ref().err().cloned(),
            Rewrite::ShippedCMapEmbedded,
            cmaps::EMBEDDED,
        ),
        in_place::FLAGS_ENTRY_PRESENT => (
            prepared.obstacle(Rewrite::AnnotationFlags),
            Rewrite::AnnotationFlags,
            in_place::GIVEN_PRINT,
        ),
        in_place::NO_REFERENCE_XOBJECTS => (
            prepared.reference_xobjects.as_ref().err().cloned(),
            Rewrite::ReferenceXObjectProxied,
            in_place::PROXIED,
        ),
        _ if transcode::SITES.contains(&id) => (
            prepared.transcodes.as_ref().err().cloned(),
            Rewrite::Jpeg2000TranscodedToFlate,
            transcode::TRANSCODED,
        ),
        _ => return None,
    };
    Some(match obstacle {
        Some(because) => Decision::Refused(because),
        None => Decision::Configured {
            kind: RemedyKind::Preserve,
            rewrite,
            warns,
        },
    })
}

/// ISO 19005-4 Annex A.2's row: a PDF/A-4f file states an `/EmbeddedFiles` key.
const FOUR_F_EMBEDDED_FILES: &str = "embedded-files/pdfa-4f-carries-embedded-files";

/// Why ISO 19005-4 Annex A.2's row is refused in a document that holds a clip a removed Screen or
/// Movie annotation plays and nobody asked for it to be filed (ADR 6574).
const FOUR_F_CLIP_NOT_FILED: &str = "ISO 19005-4 Annex A.2 makes an EmbeddedFiles key required of \
     a PDF/A-4f file, and this document files nothing there, though it holds as an embedded file \
     a clip a Screen or Movie annotation plays, an annotation ISO 19005-4 section 6.3.1 does not \
     admit and the conversion removes. The clip is the producer's own bytes, and keeping it as a \
     file is the operator's choice: a remedy = \"preserve\" row at \
     annotations/subtype-defined-in-iso-32000-2 qualified to target \"4f\", with keep-media = \
     \"attach\", files it in the tree as the producer wrote it, which meets the requirement; \
     without one, ask for PDF/A-4";

/// Why a site whose declared tool was run and did not answer keeps its refusal.
const DERIVATION_DID_NOT_ANSWER: &str = "this configuration answers this requirement by deriving \
     a new representation with a program it declares, the program was run, and what came back \
     did not answer it — it failed, it declined, or it produced something other than the media \
     type the tool promised. doc/rfc/0007 section 4.2 does not trust what comes back, so the \
     requirement keeps its refusal rather than being answered by a remedy nobody asked for; the \
     report's derived row says which of the three happened";

/// Why a conversion whose `preserve` asks the source attached is refused where the attachments
/// were filed without it.
///
/// The preparation files the source wherever it is asked and fails as a whole otherwise, so
/// nothing reaches this; it is a refusal rather than a comment claiming the case away, which is
/// what the rest of this verb does with an impossible shape (ADR 9166).
const SIGNED_ORIGINAL_NOT_ATTACHED: &str = "the attachments were filed without the source the \
     profile asked for";

/// Why a `preserve` at a site the table answers with no single rewrite is refused.
///
/// `preserve` keeps what a rewrite takes away, so it needs the rewrite: a site whose answer
/// depends on what the caller supplied — ISO 19005-2 section 6.2.4.3's `DeviceCMYK`, which the
/// profile in hand decides between two licences for — has no one rewrite to keep content beside,
/// and no such site has content to keep either.
const NO_REWRITE_TO_PRESERVE_BESIDE: &str = "this configuration answers this requirement by \
     preserving what it would otherwise lose on a page appended to the document, and this \
     requirement is not one the converter answers with a single rewrite — so there is \
     nothing for the appended page to sit beside";

/// Why a `preserve` that composed pages answered no requirement.
const NOTHING_TO_PRESERVE: &str = "this configuration answers this requirement by preserving what \
     it would otherwise lose on a page appended to the document, and this conversion composed \
     pages for other content but none for this requirement — so nothing here is preserved and the \
     requirement keeps its own refusal";

/// The decision of a site answered by page whose preservation carried nothing for it.
///
/// [`NOTHING_TO_PRESERVE`], except at a packet row whose every replaced packet held no bytes to
/// lay out: the fresh packet is then the remedy and no page is owed, since a page keeps bytes and
/// there were none (`doc/adr/2676`). A packet that decoded is carried, or removed by the row's
/// second step where no page could lay it out: a packet row whose second step removed one has
/// answered the site per packet, as an embedded-file row answers per file (`doc/adr/2678`), with
/// the fresh packet the remedy and each removal named. Otherwise a packet row carrying nothing
/// beside a fresh packet prepared is the no-bytes case.
fn carrying_nothing(id: &str, prepared: &Prepared, composed: &preserve::Composed) -> Decision {
    if prepare::PACKET_REQUIREMENTS.contains(&id) && !composed.removed_packets.is_empty() {
        REMOVED_PACKET_ANSWERED
    } else if prepare::PACKET_REQUIREMENTS.contains(&id)
        && prepared.fresh.is_ok()
        && !composed
            .carried
            .iter()
            .any(|row| prepare::PACKET_REQUIREMENTS.contains(&row.site))
    {
        REPLACED_WITHOUT_BYTES
    } else {
        Decision::Refused(Because::NotBuiltYet(NOTHING_TO_PRESERVE))
    }
}

/// The decision of a media-type `supply` site an unlisted attachment left unanswered (ADR 3357).
const UNLISTED_STOPPED: Decision =
    Decision::Refused(Because::NotBuiltYet(remedies::UNLISTED_STOPS));

/// The decision a requirement takes before any configured answer, because in this document its
/// rewrite loses nothing and a configuration answers refusals only.
///
/// ISO 19005-2 and ISO 19005-4 section 6.3.2's flags row, where every annotation given Print marks
/// nothing on any page (`doc/questions/A2079`, ADR 5013): a profile that would remove such an
/// annotation and state it, which `no-data-loss` does to a refused one, would lose a link this
/// rewrite keeps whole. The same row at a part 4 target, where every annotation given Print states
/// no appearance dictionary and ISO 32000-2 Table 167 ignores the flag (`doc/questions/A2235`,
/// ADR 6198), for the same reason. And ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section
/// 6.7.2.1's packet rows, where every packet they failed at is carried with its header's NUL
/// `begin` value respelled (ADR 6429): a `preserve` would replace a packet the respelling keeps
/// whole. And ISO 19005-2 section 6.7.4's two rows, where every entry they failed at is the
/// producer's own tag beside bytes ISO 32000-2 Table D.3 gives no character
/// (`doc/questions/A2645`, ADR 9814): a `supply` would write the operator's tag over a language the
/// file states, and a `discard` would call it unknown.
fn decided_by_the_file(id: &str, prepared: &Prepared) -> Option<Decision> {
    if id == in_place::FLAGS_ENTRY_PRESENT
        && (decision::print_marks_nothing(prepared) || decision::print_ignored(prepared))
    {
        return Some(Decision::Mechanical(Rewrite::AnnotationFlags));
    }
    if let Some(rewrite) = prepared.producers_language(id) {
        return Some(
            prepared
                .obstacle(rewrite)
                .map_or(Decision::Mechanical(rewrite), Decision::Refused),
        );
    }
    (prepare::PACKET_REQUIREMENTS.contains(&id) && prepared.begins_respelled()).then(|| {
        prepared
            .obstacle(Rewrite::PacketHeaderBeginRespelled)
            .map_or(
                Decision::Mechanical(Rewrite::PacketHeaderBeginRespelled),
                Decision::Refused,
            )
    })
}

/// The sentence the flags row's decision carries where every annotation the rewrite gives Print
/// marks nothing on any page (ADR 4853, ADR 5013).
///
/// Where the row decided itself (`doc/questions/A2079`) it says why nothing was asked, and a
/// decision that reached the loss `annotation-printing` by another route is told what the file
/// makes that loss cost.
fn printing_costs_nothing(decision: &Decision, prepared: &Prepared) -> Option<&'static str> {
    let costs_printing = match decision {
        Decision::Authorised { losses, .. } | Decision::Unauthorised { losses, .. } => {
            losses.contains(Loss::AnnotationPrinting)
        }
        Decision::Mechanical(rewrite) => *rewrite == Rewrite::AnnotationFlags,
        _ => false,
    };
    if !costs_printing {
        return None;
    }
    match prepared.flagless_annotations {
        FlaglessAnnotations::MarkNothing => Some(MARKS_NOTHING),
        FlaglessAnnotations::PrintIgnored => Some(PRINT_IGNORED),
        FlaglessAnnotations::MayMark => None,
    }
}

/// What [`printing_costs_nothing`] says at a part 4 target where no annotation given Print states
/// an appearance dictionary (ADR 6198).
const PRINT_IGNORED: &str = "every annotation stating no F entry states no appearance dictionary, \
     and ISO 32000-2 Table 167, the base standard of this target, says of the Print flag that if \
     the annotation does not contain any appearance streams the flag shall be ignored, so writing \
     it changes nothing the standard says about the printed page (doc/questions/A2235)";

/// What [`printing_costs_nothing`] says.
const MARKS_NOTHING: &str = "every annotation stating no F entry marks nothing on any page — a Link \
     with no appearance dictionary whose border ISO 32000-2 Table 166 or Table 168 makes a width \
     of 0, or whose C entry is the empty array — so with Print set it prints nothing, and nothing \
     a reader shows or prints changes (ADR 4853)";

/// Whether `id` is an annotation row whose removed annotations all drew nothing (ADR 3359).
fn drew_nothing_row(id: &str, prepared: &Prepared) -> bool {
    decision::rewrite_for(id) == Some(Rewrite::ForbiddenAnnotationRemoved)
        && prepared
            .forbidden_annotations
            .as_ref()
            .is_ok_and(|removals| removals.drew_nothing)
}

/// The decision of an annotation row every removed annotation of which no reader draws anything
/// for (`doc/adr/3359`).
const DREW_NOTHING_TO_PRESERVE: Decision = Decision::Configured {
    kind: RemedyKind::Preserve,
    rewrite: Rewrite::ForbiddenAnnotationRemoved,
    warns: DREW_NOTHING,
};

/// What an annotation row's `preserve` did where the annotations it removed drew nothing.
const DREW_NOTHING: &str = "each annotation this conversion removes states no Subtype and no \
     normal appearance, so no reader draws anything for it (ISO 32000-2 Table 167's Invisible \
     flag: such an annotation is rendered by its appearance stream, if any): the annotation and \
     its Contents go, and nothing is appended for marks that were never drawn";

/// The decision of a packet row whose replaced packets held no bytes ([`carrying_nothing`]).
const REPLACED_WITHOUT_BYTES: Decision = Decision::Configured {
    kind: RemedyKind::Preserve,
    rewrite: Rewrite::FreshMetadataPacket,
    warns: NO_BYTES_TO_PRESERVE,
};

/// What a packet row's `preserve` did where no replaced packet decoded to bytes a page could keep.
const NO_BYTES_TO_PRESERVE: &str = "the packet this conversion replaces will not decode through \
     the filters its stream states, so there are no bytes for a page to keep: it is replaced with \
     a fresh packet and nothing is appended for it";

/// The decision of a packet row whose second step removed a packet no page could lay out.
const REMOVED_PACKET_ANSWERED: Decision = Decision::Configured {
    kind: RemedyKind::Preserve,
    rewrite: Rewrite::FreshMetadataPacket,
    warns: PACKET_REMOVED,
};

/// What a packet row's `preserve` did where its second step took a packet (`doc/adr/2678`).
const PACKET_REMOVED: &str = "the packet this conversion replaces is replaced with a fresh \
     packet, every packet a page could lay out is kept on one, and each one no page could lay out \
     is removed by the row's second step and named per stream — on the statement page as well, \
     where that step is append-statement";

/// Why a configured remedy is withdrawn even though it could have been carried out.
const NOT_RECORDED: &str = "this configuration answers this requirement with a remedy that is \
     allowed on condition that it is recorded in the file's own xmpMM:History — doc/questions/A55 \
     for a derived artefact, doc/rfc/0007 section 5b.1 for a fact the operator supplied — and this \
     document's XMP packet will not take that entry, so the remedy is not carried out either";

/// `doc/pdf-a-conversion-limits.md` section 3.6's question, put by the conversion itself.
///
/// Not a row of the decision table, because no requirement asks it: a rewrite invalidates every
/// signature whatever requirement asked for the rewrite, and a part 4 target has no row that
/// would notice. So it is asked whenever a source that will be rewritten carries a signature,
/// and answered the way a `Loses` row is — refused where the rewrite cannot reach every
/// signature, authorised where the caller said so, and otherwise the question a person has to
/// answer.
fn signature_decision(plan: &ArchivePlan, prepared: &Prepared) -> Option<SignatureDecision> {
    let found = &prepared.signatures;
    if found.each.is_empty() {
        return None;
    }
    let decision = match &found.obstacle {
        Some(because) => Decision::Refused(because.clone()),
        None if plan.authorised.grants(Loss::SignatureAssertion) => Decision::Authorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        },
        None => Decision::Unauthorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        },
    };
    Some(SignatureDecision {
        decision,
        each: found.each.clone(),
        changed: 0,
    })
}

/// What stage 3 produced: a file, or a refusal to write one.
enum Written {
    /// The converted document, written to the sink, and what became of its PDF/UA claim.
    ///
    /// The settlement is boxed so that the refusal, which carries none, is not the size of both.
    File(Output, Box<pdf_model::pdfua::Settlement>),
    /// The conversion was carried out and its result would not stand. Nothing was written.
    Refused(Declined),
}

/// What became of the source's PDF/UA claim in the converted file, settled from the file itself.
///
/// The rewriter cuts ISO 14289's identification from the catalog's packet wherever
/// [`accessibility::unshown`] names a reason, and keeps it where it names none (ADR 4369). So the
/// output claims a part only where every rewrite is neutral to it and the source met it; this
/// reads the claim back, holds a kept one to `pdf_model::pdfua::check` once more, and names the
/// reasons of a removed one. `rewrites` are the first pass's, and the decisions are read beside
/// them because a second pass folds its own into the conversion (`settle`).
fn settle_claim(
    document: &Document,
    bytes: &pdf_syntax::FileBytes,
    conversion: &Conversion,
    rewrites: &BTreeSet<Rewrite>,
) -> Result<pdf_model::pdfua::Settlement, Refusal> {
    use pdf_model::pdfua::{Claim, How, Settlement, Unshown};
    let Some(claim) = Claim::of(document) else {
        return Ok(Settlement::Unclaimed);
    };
    let output = Document::open(bytes.clone()).map_err(|error| {
        Refusal::Assembly(format!(
            "the converted file could not be read back for its PDF/UA identification: {error}"
        ))
    })?;
    let mut rewrites = rewrites.clone();
    rewrites.extend(
        conversion
            .decided
            .iter()
            .filter_map(|decided| decided.decision.rewrite()),
    );
    let because = accessibility::unshown(
        document,
        &rewrites,
        !conversion.photographed.is_empty(),
        conversion.target,
    );
    match Claim::of(&output) {
        None => Ok(Settlement::Removed {
            claim,
            because: if because.is_empty() {
                // A pass whose packet carried no identification for a reason this list does not
                // name: the packet is what it changed.
                vec![Unshown::ArchivalRewrite {
                    rewrite: Rewrite::IdentificationSchema.word(),
                    reads: "the metadata packet, which carries the identification (ISO 14289-1 \
                            and ISO 14289-2 clause 5)",
                }]
            } else {
                because
            },
            how: How::Identification,
        }),
        Some(kept) => {
            let unmet = pdf_model::pdfua::check(&output, &kept);
            if because.is_empty() && unmet.is_empty() {
                Ok(Settlement::Kept(kept))
            } else {
                Err(Refusal::Assembly(format!(
                    "the converted file would still claim {} and does not meet it ({unmet:?}), or \
                     made rewrites not shown to keep it ({because:?})",
                    kept.name()
                )))
            }
        }
    }
}

/// Stage 3: the rewrites, the output's own verdict, and the sink.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "stage three is one sequence — the rewrites, the output's own verdict, the sink — and \
its inputs are that sequence's; splitting it would put the order in two places"
)]
fn apply_the_decisions(
    plan: &ArchivePlan,
    document: &Document,
    input: &pdf_archive::Report,
    conversion: &mut Conversion,
    version: Option<Version>,
    prepared: &Prepared,
    remedies: &Remedies,
    departed_ids: &BTreeSet<&'static str>,
    omit_identification: bool,
    sinks: &dyn Sinks,
    (pass, in_rounds): (Pass, bool),
    (budget, decisions, pictures): (&Budget, Decisions<'_>, &Pictures),
) -> Result<Written, Refusal> {
    // Asked here for a document whose header already conformed, which is every document that
    // reaches this line without a `FileHeader` decision.
    let version = if let Some(version) = version {
        version
    } else {
        if conversion.past_iso_32000_1.is_empty() {
            conversion.past_iso_32000_1 = past_iso_32000_1(document, plan.target);
        }
        version_for(document, plan.target).map_err(|because| {
            Refusal::Assembly(format!(
                "the header's version cannot be stated for {}: {}",
                plan.target,
                because.sentence()
            ))
        })?
    };
    let has_relocations = prepared
        .preserved
        .as_ref()
        .is_ok_and(|composed| !composed.relocations.is_empty());
    let attachments_recorded = !prepared.attachments.is_empty();
    let mut wanted = rewrites_wanted(
        conversion,
        omit_identification,
        has_relocations,
        // The removed signatures are named in the history where the profile's `record` asked
        // (ADR 9134).
        attachments_recorded
            // What was written before the first rewrite, content nested too deep among it (ADR 10629).
            || prepared.written_first
            // The destination profile this reader drew through, which the history names with what
            // became of it (ADR 9816).
            || prepared
                .replaced_destination
                .as_ref()
                .is_ok_and(|replaced| replaced.rejected.is_some())
            // Characters a part 4 map leaves out or a map states as this reader's, which only the
            // history can say (ADRs 10279, 10626).
            || prepared
                .to_unicode
                .as_ref()
                .is_ok_and(|maps| maps.history().is_some())
            || prepared
                .owed
                .standard_encodings
                .as_ref()
                .is_ok_and(|given| to_unicode::history_of(&given.unknown.values()).is_some())
            // Marks a removed annotation took with it, which the history names (ADR 9551).
            || prepared
                .preserved
                .as_ref()
                .is_ok_and(|composed| !composed.unkept_marks.is_empty())
            || prepared.permissions_history.is_some()
            || !prepare::signatures_recorded(plan, &prepared.signatures, |preservation| {
                preservation.claim_in_history
            })
            .is_empty(),
    );
    // An attached PDF kept as a file is answered under the row that lays the others out, whose own
    // rewrite takes files away; this one writes the file that stays.
    if prepared
        .attachments
        .iter()
        .any(|file| matches!(file.answer, AttachmentAnswer::KeptConverted(_)))
    {
        wanted.insert(Rewrite::AttachedPdfConverted);
    }
    // Section 5.1's row is named by what it loses, and an integer written as the real of its value
    // loses nothing, so the write is asked for beside whatever names the row (ADR 11612).
    if prepared
        .base_standard
        .as_ref()
        .is_ok_and(|answered| answered.integers_written_out)
    {
        wanted.insert(Rewrite::IntegerWrittenAsReal);
    }
    // The target's header over one that named no version ISO 32000-2 defines is written only with
    // its record, so the packet is written whenever the record is, and a packet that will not take
    // it writes no file (`doc/adr/2558`, `doc/adr/2692`). Asked here and not only of the `FileHeader` decision, because a structure
    // this program rebuilt states the target's version already and fails no header requirement.
    let header_recorded = prepared.header_recorded.as_ref().map_err(|because| {
        Refusal::Assembly(format!(
            "the header's version cannot be stated for {}: {}",
            plan.target,
            because.sentence()
        ))
    })?;
    let header_recorded = header_recorded.as_deref();
    if header_recorded.is_some() {
        wanted.insert(Rewrite::IdentificationSchema);
    }
    // A source stating PDF 2.0 written at part 2 states 1.7 in its catalog as well as in its
    // header: Table 29's `/Version` is the version the document conforms to where it is later
    // than the header's, and a `/Version` 2.0 over `%PDF-1.7` would state the version the header
    // was lowered from (`doc/adr/4774`).
    if version.major == 1 && catalog_states_later(document, version) {
        wanted.insert(Rewrite::CatalogVersion);
    }
    // And a namespace's own mapping to a type ISO 32000-1 defines is restated in `/RoleMap`,
    // where the PDF 1.7 reader its header now addresses looks for it (`doc/adr/4814`).
    if version.major == 1
        && document.version().is_some_and(lowering::answers)
        && lowering::of(document).namespace_roles().is_some()
    {
        wanted.insert(Rewrite::RoleMapFromNamespaces);
    }
    // And the output intents every page states are stated by the catalog, which a PDF 1.7 reader
    // reads, where it states none (`doc/adr/6869`).
    if version.major == 1
        && document.version().is_some_and(lowering::answers)
        && lowering::of(document).lifted_intents().is_some()
    {
        wanted.insert(Rewrite::OutputIntentsFromPages);
    }
    // And an annotation's `/BM /Normal` is taken off, which paints as the default it states
    // (`doc/adr/6870`).
    if version.major == 1
        && document.version().is_some_and(lowering::answers)
        && lowering::of(document).normal_blends().is_some()
    {
        wanted.insert(Rewrite::NormalBlendModeRemoved);
    }
    // And any other blend mode an annotation states goes into its appearance (ADR 11613).
    let blended = prepared
        .blended
        .as_ref()
        .map_err(|because| Refusal::Assembly((*because).to_owned()))?;
    if version.major == 1 && !blended.at.is_empty() {
        wanted.insert(Rewrite::BlendModeIntoAppearance);
    }
    // And a destination naming a structure element names that element's page (ADR 11583).
    if version.major == 1
        && document.version().is_some_and(lowering::answers)
        && lowering::of(document).destinations().is_some()
    {
        wanted.insert(Rewrite::StructureDestinationAsPage);
    }
    // And each key the lowering takes off the objects stating it, where a reader does without it
    // what it did with it (`doc/adr/6893`, `doc/adr/6894`, `doc/adr/6896`).
    if version.major == 1 && document.version().is_some_and(lowering::answers) {
        for removal in lowering::of(document).removals() {
            wanted.insert(removal.removed.rewrite());
        }
    }
    // A profile whose data does not decode is written as its alternate too, which the base
    // standard's row asks for and no row of section 6.2.4.2 does (ADR 11649).
    if let Ok(alternates) = &prepared.owed.profile_alternates
        && !alternates.at.is_empty()
    {
        wanted.insert(Rewrite::ProfileAlternateWritten);
        conversion
            .undecodable_profiles
            .clone_from(&alternates.undecodable);
    }
    // The device colour an unreadable profile's alternate brings into the output is licensed by
    // the output intent its preparation asked for (`doc/adr/1990`).
    if wanted.contains(&Rewrite::ProfileAlternateWritten)
        && prepared
            .owed
            .profile_alternates
            .as_ref()
            .is_ok_and(|alternates| !alternates.families.is_empty())
    {
        wanted.insert(Rewrite::OutputIntent);
    }
    // And the device colour a derived file's appended pages bring, the same way (`doc/adr/2539`).
    if wanted.contains(&Rewrite::PreservedAsPage) && prepared.derived_pages_need_an_intent {
        wanted.insert(Rewrite::OutputIntent);
    }
    // The named resource entries ISO 19005 section 6.2.2's exemption withdrew findings at are
    // removed, which no requirement asks for and nothing on a page draws (ADR 3410).
    if let Some(removal) = &prepared.unreferenced {
        wanted.insert(Rewrite::UnreferencedResourceRemoved);
        conversion.removed_unreferenced_resources = removal.described();
    }
    let wanted = wanted;
    // The profile is reported wherever it is *used*, which is `doc/questions/A18`'s condition
    // and now two rewrites: the output intent names it as its destination profile, and the
    // `/DefaultCMYK` names the same object as its alternate space.
    if (wanted.contains(&Rewrite::OutputIntent)
        || wanted.contains(&Rewrite::DefaultCmyk)
        || wanted.contains(&Rewrite::DestinationProfileReplaced)
        || wanted.contains(&Rewrite::DestinationProfileSupplied))
        && let Ok(intent) = &prepared.intent
    {
        conversion.profile = Some(intent.reported.clone());
    }
    // `doc/adr/0927`'s condition on two of the four permissions, and they share one field
    // because a reader asking "what did this conversion write into my file's provenance" is
    // asking one question: an entry each, joined, in the order the packet holds them.
    let mut recorded: Vec<String> = Vec::new();
    if let Some(header) = header_recorded {
        recorded.push(format!("{HEADER_ACTION} — {header}"));
    }
    if wanted.contains(&Rewrite::DefaultCmyk) {
        recorded.push(format!("{DEFAULT_CMYK_ACTION} — {DEFAULT_CMYK_PARAMETERS}"));
    }
    if wanted.contains(&Rewrite::SuppliedDefaultCmyk) {
        let parameters = match &prepared.supplied_cmyk {
            Ok(default) if default.press.is_assumed() => {
                // The profile is named in the report beside the history's entry (`doc/adr/2518`),
                // as the operator's where their configuration named it (`doc/adr/2705`).
                conversion.press_assumed = supplied_cmyk::assumed_profile(plan);
                match default.press {
                    supplied_cmyk::Press::Configured => supplied_cmyk::CONFIGURED_PARAMETERS,
                    _ => supplied_cmyk::ASSUMED_PARAMETERS,
                }
            }
            Ok(default) if default.press == supplied_cmyk::Press::Inks => {
                supplied_cmyk::INKS_PARAMETERS
            }
            _ => supplied_cmyk::PARAMETERS,
        };
        recorded.push(format!("{DEFAULT_CMYK_ACTION} — {parameters}"));
    }
    // section 4.9's own condition, and ISO 19005-2 section 6.6.6's NOTE 1 names the act: a face
    // embedded for a font the file never carried is recorded in the file itself, not only here.
    if wanted.contains(&Rewrite::SubstituteFontProgram)
        && let Ok(substitutes) = &prepared.substitutes
    {
        conversion.substituted.clone_from(&substitutes.done);
        conversion
            .restated_font_maps
            .extend(substitutes.said.iter().map(|(_, line)| line.clone()));
        conversion
            .unknown_characters
            .extend(substitutes.unknown.iter().map(|(_, lost)| lost.clone()));
        conversion
            .photographed
            .clone_from(&substitutes.photographed);
        // **`doc/rfc/0007` section 5b.1's obligation, which `supply` carries and no other
        // remedy does.** A face the operator named is in the file on the operator's authority:
        // ISO 32000-2 §9.9.1 makes embeddability a fact about a licence, and ISO 19005-2
        // section 6.2.11.4.1 admits only a program that may lawfully be embedded for unlimited
        // universal rendering. So the report says whose statement that was, beside the
        // requirement it answered (`doc/adr/1209`).
        for font in substitutes
            .done
            .iter()
            .filter(|font| font.authority == FaceAuthority::Operator)
        {
            conversion.supplied.push(SuppliedFact {
                site: "fonts/font-programs-embedded",
                subject: format!(
                    "the font program embedded for {}, {}",
                    font.requested,
                    if font.cut_program.is_some() {
                        "whose own program this conversion removed"
                    } else {
                        "which this file did not carry"
                    }
                ),
                value: format!(
                    "{}, which the operator states may lawfully be embedded for unlimited, \
                     universal rendering (ISO 19005-2 section 6.2.11.4.1)",
                    font.face
                ),
            });
        }
        recorded.push(format!(
            "{SUBSTITUTED_FONTS_ACTION} — {}",
            substitutes.recorded()
        ));
    }
    if wanted.contains(&Rewrite::ToUnicode)
        && let Ok(maps) = &prepared.to_unicode
    {
        conversion
            .unknown_characters
            .extend(maps.unknown.values().cloned());
        conversion
            .restated_font_maps
            .extend(maps.said.iter().cloned());
    }
    if wanted.contains(&Rewrite::StandardTrueTypeEncoding)
        && let Ok(encodings) = &prepared.owed.standard_encodings
    {
        conversion
            .restated_font_maps
            .extend(encodings.said.values().cloned());
        conversion
            .unknown_characters
            .extend(encodings.unknown.values().cloned());
    }
    if wanted.contains(&Rewrite::FontProgramRefiled)
        && let Ok(refiled) = &prepared.owed.font_files
    {
        conversion
            .restated_font_maps
            .extend(refiled.said.iter().cloned());
        conversion
            .unknown_characters
            .extend(refiled.unknown.values().cloned());
    }
    if (wanted.contains(&Rewrite::RestateFontMetrics)
        || wanted.contains(&Rewrite::RestateVerticalFontMetrics))
        && let Ok(metrics) = &prepared.metrics
    {
        conversion.restated.clone_from(&metrics.done);
    }
    if !recorded.is_empty() {
        conversion.recorded = Some(recorded.join("; "));
    }
    // A21's condition on the permission: every appearance written is named, with the page it is
    // on, because a constructed appearance is this program's rendering rather than the file's.
    if wanted.contains(&Rewrite::AppearanceDictionary)
        && let Ok(appearances) = &prepared.appearances
    {
        conversion.appearances.clone_from(&appearances.constructed);
    }
    // The widgets §12.7.3's Table 224 asked for are named in the same list and for the same
    // reason: the construction is this program's either way, and which requirement asked for it
    // is the decision's to say rather than the list's.
    if wanted.contains(&Rewrite::WidgetAppearance)
        && let Ok(built) = &prepared.field_appearances
    {
        conversion
            .appearances
            .extend(built.constructed.iter().cloned());
    }
    // The same condition at the embedded-file site: what went is a file nothing in the output
    // points at any more, so the report is the only place a reader learns it was ever there.
    if wanted.contains(&Rewrite::EmbeddedFileRemoved)
        && let Ok(removed) = &prepared.embedded_files
    {
        conversion.removed_files.clone_from(&removed.names);
    }
    conversion.attachments.clone_from(&prepared.attachments);
    conversion.collection.clone_from(&prepared.collection);
    // What went off the page, beside what was put on it: `doc/pdf-a-conversion-limits.md` section
    // 3.2 asks for the page each removed annotation was on, and whether it drew anything, because
    // an annotation that is gone leaves nothing in the output to notice.
    if wanted.contains(&Rewrite::ForbiddenAnnotationRemoved)
        && let Ok(forbidden) = &prepared.forbidden_annotations
    {
        conversion
            .removed_annotations
            .clone_from(&forbidden.removed);
        // Each annotation whose marks the row's second step took says so on its own line (ADR
        // 8942), since the output holds neither the annotation nor its marks.
        if let Ok(composed) = &prepared.preserved {
            for removed in &mut conversion.removed_annotations {
                removed.marks_not_kept = composed
                    .unkept_marks
                    .iter()
                    .find(|unkept| unkept.at == removed.at)
                    .map(preserve::UnkeptMarks::why);
            }
        }
    }
    // The section 6.3.2 removal names its annotations in the same list and for the same reason,
    // each carrying the `/F` its producer wrote so that a reader of the report can see which of
    // Table 167's bits took it off the page (`doc/adr/1234`).
    if (wanted.contains(&Rewrite::HiddenAnnotationRemoved)
        || wanted.contains(&Rewrite::AnnotationFlagsByShape))
        && let Ok(hidden) = &prepared.hidden_annotations
    {
        for gone in &hidden.removed {
            // One a subtype row names already is one removal, said once with its flags.
            match conversion
                .removed_annotations
                .iter_mut()
                .find(|named| (named.at, named.page) == (gone.at, gone.page))
            {
                Some(named) => named.flags = gone.flags,
                None => conversion.removed_annotations.push(gone.clone()),
            }
        }
    }
    // The other future of the same population: an annotation shown rather than removed is named
    // with the flags it had and the flags it has, because the page now carries a mark its
    // producer kept off it (`doc/adr/1285`). One kept under the removal, because its failing bit
    // means nothing on its subtype, is named the same way (ADR 8621).
    if (wanted.contains(&Rewrite::HiddenAnnotationShown)
        || wanted.contains(&Rewrite::HiddenAnnotationRemoved)
        || wanted.contains(&Rewrite::AnnotationFlagsByShape))
        && let Ok(hidden) = &prepared.hidden_annotations
    {
        conversion.shown_annotations = hidden
            .written(wanted.contains(&Rewrite::HiddenAnnotationShown))
            // One the subtype rows take off its page is not shown there.
            .filter(|row| {
                !wanted.contains(&Rewrite::ForbiddenAnnotationRemoved)
                    || !prepared
                        .forbidden_annotations
                        .as_ref()
                        .is_ok_and(|forbidden| forbidden.at.contains(&row.at))
            })
            .filter_map(ShownAnnotation::of)
            .collect();
    }
    if wanted.contains(&Rewrite::ShippedCMapEmbedded)
        && let Ok(shipped) = &prepared.shipped_cmaps
    {
        conversion.embedded_cmaps.clone_from(&shipped.embedded);
    }
    if wanted.contains(&Rewrite::ReferenceXObjectProxied)
        && let Ok(references) = &prepared.reference_xobjects
    {
        conversion
            .proxied_references
            .clone_from(&references.proxied);
    }
    // ADR 1400: the file grows and the decoder's output becomes the archive's copy, so each
    // image is named with its size under both filters.
    if wanted.contains(&Rewrite::Jpeg2000TranscodedToFlate)
        && let Ok(transcodes) = &prepared.transcodes
    {
        conversion.transcoded_images.clone_from(&transcodes.rows);
    }
    // `doc/pdf-a-conversion-limits.md` section 3.3's condition on its own loss: an action that is
    // gone leaves nothing in the output to notice, so what went is named one row at a time — the
    // holder, the entry it was reached through and the action's own type — and only the rows
    // whose rewrite this conversion actually carried out.
    if let Ok(removals) = &prepared.actions {
        conversion.removed_actions = removals
            .removed
            .iter()
            .filter(|row| wanted.contains(&row.by))
            .cloned()
            .collect();
    }
    // `doc/adr/1210`: a removed page boundary leaves nothing in the output to notice, so what
    // went is named per entry with the rectangle a reader computed for it before and after —
    // which is what says whether the removal cost anything.
    if wanted.contains(&Rewrite::PageBoundaryRemoved)
        && let Ok(removals) = &prepared.boundaries
    {
        conversion.removed_boundaries.clone_from(&removals.done);
        conversion
            .restated_pages
            .clone_from(&removals.restated.done);
    }
    // `doc/adr/2889`: a removed ActualText leaves nothing in the output to notice, so each entry
    // is named with its object and the value it held.
    if wanted.contains(&Rewrite::ActualTextRemoved)
        && let Ok(removed) = &prepared.actual_texts
    {
        conversion.removed_actual_texts = removed.at.values().cloned().collect();
    }
    // `doc/adr/2638`: each run written as the number this reader draws is named with its pages,
    // its bytes and the number, because the characters after the number are what went.
    if wanted.contains(&Rewrite::RunWrittenAsDrawn)
        && let Ok(drawn) = &prepared.as_drawn
    {
        conversion.runs_written_as_drawn.clone_from(&drawn.runs);
    }
    // `doc/adr/2907`: each Type 3 width written is named with its procedure, its glyph and the
    // operand the producer wrote, because that operand is what went.
    if wanted.contains(&Rewrite::Type3WidthRestated)
        && let Ok(restated) = &prepared.type3_widths
    {
        conversion
            .restated_type3_widths
            .clone_from(&restated.widths);
    }
    // `doc/adr/2689`: a stream written absent is named with its role, its filters and its length,
    // because its bytes are what went.
    if wanted.contains(&Rewrite::UndecodableStreamRemoved)
        && let Some(found) = prepared.undecodable()
    {
        conversion.undecodable_streams.clone_from(&found.streams);
    }
    // `doc/adr/3462`: a stream written as the bytes this reader decoded is named with its stage
    // and its length, because the characters of the group its cut ended are what went.
    if wanted.contains(&Rewrite::AsciiDataAsDecoded)
        && let Ok(restated) = &prepared.ascii_data
    {
        conversion.ascii_data_restated.clone_from(&restated.streams);
    }
    // ADR 3522: the same for a stream whose data decodes only in part, named with the stage that
    // reported the damage, because the encoded bytes past it are what went.
    if wanted.contains(&Rewrite::DamagedDataAsDecoded)
        && let Ok(answered) = &prepared.base_standard
    {
        conversion
            .damaged_data_restated
            .clone_from(&answered.streams);
    }
    // ADR 11584: the same for a text string, also where only zero bytes at its end go.
    if let Ok(answered) = &prepared.base_standard {
        conversion.text_strings_restated = answered.strings.sentences();
    }
    // ADR 10628: every value past a bound, with what it is written as.
    if wanted.contains(&Rewrite::WithinTheLimits)
        && let Ok(limits) = &prepared.limits
    {
        conversion.within_the_limits = limits.said();
        if let Ok(restated) = &prepared.integer_reals {
            conversion.within_the_limits.extend(restated.said());
        }
    }
    // ADR 10630: every ink given a second name for its second definition.
    if wanted.contains(&Rewrite::InkRenamed)
        && let Ok(inks) = &prepared.inks
    {
        conversion.inks_renamed = inks.said();
    }
    // ADR 9818: a rewrite made though the packet took no entry for it is named as that.
    conversion.absent_from_the_history = prepared
        .absent_from_the_history
        .intersection(&wanted)
        .copied()
        .collect();
    // ADR 9816: a destination profile this reader drew through is named with what became of it.
    if wanted.contains(&Rewrite::DestinationProfileReplaced)
        && let Ok(replaced) = &prepared.replaced_destination
    {
        conversion.rejected_destination = replaced
            .rejected
            .as_ref()
            .map(rejected_destination::Rejected::sentence);
    }
    // ADR 10510: and so is one a page's own output intent named.
    if wanted.contains(&Rewrite::PageSharedDestinationProfile)
        && let Some(said) = prepared
            .owed
            .page_profiles
            .as_ref()
            .ok()
            .and_then(page_profiles::PageProfiles::sentence)
    {
        conversion.rejected_destination = Some(match conversion.rejected_destination.take() {
            Some(before) => format!("{before}; {said}"),
            None => said,
        });
    }
    // ADR 9815: a removed font program leaves a descriptor naming none, so each is named with its
    // fonts and where its data stopped.
    if wanted.contains(&Rewrite::UnshownProgramRemoved) {
        conversion.unshown_programs_removed = prepared.owed.unshown_programs.removed();
    }
    // `doc/adr/1964`: a removed transfer function leaves nothing on the page to notice, so each
    // graphics state it went from is named with what it said — the same statement the output's
    // own `xmpMM:History` keeps.
    if wanted.contains(&Rewrite::TransferFunctionRemoved)
        && let Ok(functions) = &prepared.owed.transfers
    {
        conversion.removed_transfer_functions = functions.removed();
        // `doc/adr/9817`: what each page showed with them and without them, where a row asked.
        if let Some(compared) = &functions.compared {
            conversion.pages_drawn_twice.clone_from(&compared.named);
        }
    }
    // `doc/adr/3804`: a font map restated as read leaves no trace of the producer's words in the
    // output, so each font and entry is named with what was written or dropped there.
    if wanted.contains(&Rewrite::FontMapsAsRead)
        && let Ok(restated) = &prepared.owed.font_maps
    {
        conversion
            .restated_font_maps
            .extend(restated.entries.iter().cloned());
    }
    // section 3.9's condition on the loss: what went is named per property, because a removed
    // property leaves nothing in the output for a user to find it by.
    if wanted.contains(&Rewrite::PropertyOutsideItsSchema)
        && let Ok(cleaned) = &prepared.properties
    {
        conversion.removed.clone_from(&cleaned.removed);
    }
    // What a restating row wrote in place of the producer's spelling, named per property with
    // the value the producer wrote (ADR 4717).
    if (wanted.contains(&Rewrite::PropertyOutsideItsSchema)
        || wanted.contains(&Rewrite::OneItemArrayOrdered)
        || wanted.contains(&Rewrite::OneItemArrayUnordered)
        || wanted.contains(&Rewrite::DateZoneInOneFormat)
        || wanted.contains(&Rewrite::DateFromThePdfGrammar)
        || wanted.contains(&Rewrite::ValueInItsTypesSpelling)
        || wanted.contains(&Rewrite::OneItemArrayAsItsItem))
        && let Ok(cleaned) = &prepared.properties
    {
        conversion.restated_properties = cleaned
            .restated
            .iter()
            .chain(&cleaned.unordered)
            .chain(&cleaned.dates)
            .chain(&cleaned.pdf_dates)
            .chain(&cleaned.spellings)
            .chain(&cleaned.unwrapped)
            .cloned()
            .collect();
    }
    // The same condition on the same loss, where a container missing a field the file states
    // nowhere was discarded with the properties it described.
    if wanted.contains(&Rewrite::ExtensionContainerDiscarded)
        && let Ok(respelled) = &prepared.respelled
    {
        conversion.removed.extend(respelled.removed.iter().cloned());
    }
    // The same condition on the same loss, where an incomplete history entry was cut (ADR 8501).
    if wanted.contains(&Rewrite::HistoryEntryRemoved)
        && let Ok(history) = &prepared.history_cut
    {
        conversion.removed.extend(history.removed.iter().cloned());
    }
    // The same condition on the same kind of loss: a replaced packet leaves nothing in the
    // output to notice, so the report is the only place the stream and its fault are named
    // (`doc/adr/1245`).
    if wanted.contains(&Rewrite::FreshMetadataPacket)
        && let Ok(fresh) = &prepared.fresh
    {
        conversion.replaced_packets.clone_from(&fresh.replaced);
        // Each packet the row's second step removed is named on the stream it came from
        // (`doc/adr/2678`).
        if let Ok(composed) = &prepared.preserved {
            for packet in &mut conversion.replaced_packets {
                packet.removed = composed
                    .removed_packets
                    .iter()
                    .find(|removed| removed.at == packet.at)
                    .cloned();
                packet.omitted = composed
                    .omitted_characters
                    .iter()
                    .filter(|omitted| omitted.at == packet.at)
                    .cloned()
                    .collect();
            }
        }
    }
    // `doc/adr/2066`: the same for section 6.7.4's `/Lang`, named per entry with the value the
    // producer wrote, the restated half of each site only where its rewrite is carried out.
    if let Ok(restated) = &prepared.languages {
        conversion.restated_languages = restated
            .rows
            .iter()
            .filter(|row| {
                wanted.contains(&match row.class {
                    languages::Class::Catalog => Rewrite::CatalogLanguageRestated,
                    languages::Class::Marked => Rewrite::MarkedLanguagesRestated,
                })
            })
            .cloned()
            .collect();
    }
    // `doc/adr/1245`: a container this conversion wrote is partly its own statement, so which
    // schemas it described is named rather than counted.
    if wanted.contains(&Rewrite::ExtensionSchemaDescribed)
        && let Ok(described) = &prepared.described
    {
        conversion
            .described_schemas
            .clone_from(&described.described);
        conversion.removed.extend(described.cut.iter().cloned());
    }
    // `doc/adr/2050`: the same for a field described in its value type, one level down.
    if wanted.contains(&Rewrite::ExtensionFieldDescribed)
        && let Ok(fields) = &prepared.fields_described
    {
        conversion.described_fields.clone_from(&fields.described);
    }
    // `doc/adr/1269`: the dictionary is gone from the output, so the report is the only place a
    // reader can see which of its entries the packet took and which value went with it.
    if wanted.contains(&Rewrite::InformationMovedIntoThePacket)
        && let Ok(information) = &prepared.information
    {
        conversion
            .moved_information
            .clone_from(&information.entries);
        // Each entry the row's second step removed is named with the page that states it
        // (`doc/adr/2681`).
        if let Ok(composed) = &prepared.preserved {
            for entry in &mut conversion.moved_information {
                if let Some(removed) = &mut entry.removed
                    && let Some(stated) = composed
                        .removed_information
                        .iter()
                        .find(|stated| stated.key == removed.key)
                {
                    removed.stated_on = stated.stated_on;
                }
            }
        }
    }
    let converted =
        match rewrite::convert(document, plan.target, &wanted, version, prepared, remedies)? {
            rewrite::Serialized::File(converted) => converted,
            rewrite::Serialized::Undecrypted(stream) => {
                return Ok(Written::Refused(declined_undecrypted(
                    plan, document, stream,
                )));
            }
        };
    for decided in &mut conversion.decided {
        if let Some(rewrite) = decided.decision.rewrite() {
            let applied = &converted.applied;
            decided.changed = applied.places.get(&rewrite).copied().unwrap_or(0);
            decided.objects = applied.objects.get(&rewrite).cloned().unwrap_or_default();
            decided.objects.sort_unstable();
        }
    }
    count_signature_places(conversion, &converted.applied.places);

    // One buffer from here on, shared by whoever reads it and no longer than it is: a file of
    // pictures is hundreds of mebibytes, and each copy of it is as many again in a confined worker.
    let mut bytes = converted.bytes;
    bytes.shrink_to_fit();
    let mut bytes = pdf_syntax::FileBytes::from(bytes);
    let (mut output, mut achieved, mut findings) =
        hold_the_output_to_the_target(document, bytes.clone(), input, plan.target)?;
    // **An output that would be refused is converted once more** where this conversion
    // constructed appearances, where the output fails a requirement the source met, or where it
    // still fails one whose places this pass changed: each is content no earlier pass judged
    // (`settle`). The requirements an appearance's output fails need not be ones the source met:
    // a face the source never embedded and a face the appearance names are two sites of the one
    // requirement (`doc/adr/2534`, `doc/adr/2795`). And a requirement changed at every place the
    // source's check enumerated, still failed, failed at a place that check never reached, which
    // the output's fresh cross-reference table lists (`doc/adr/2803`).
    let changed_and_still_failed = conversion.decided.iter().any(|decided| {
        decided.changed > 0 && achieved.still_failing.contains(&decided.requirement)
    });
    if pass == Pass::Source
        && !in_rounds
        && (!conversion.appearances.is_empty()
            || !achieved.regressions.is_empty()
            || changed_and_still_failed)
        && !stands_as_departed(&achieved, departed_ids, omit_identification)
        && let Ok(second) = settle::converted_again(
            plan,
            document,
            &bytes,
            input,
            Pass::Once,
            (
                budget,
                decisions,
                &pictures.beside(&conversion.photographed),
            ),
        )
        && stands_as_departed(&second.achieved, departed_ids, omit_identification)
    {
        settle::fold(conversion, second.conversion, settle::Joined::NewPlaces);
        bytes = second.bytes;
        output = second.output;
        achieved = second.achieved;
    }
    // A document failing at more places than one check lists is converted again for the rest,
    // which the output's check has just listed, until the output stands or a bound is met.
    let mut past_the_rounds = None;
    if pass == Pass::Source && in_rounds {
        let mut rounds = settle::Rounds::new();
        let mut reads_further = false;
        while !stands_as_departed(&achieved, departed_ids, omit_identification) {
            let next = rounds
                .admit(bytes.len(), findings, reads_further)
                .map_err(|bound| {
                    format!(
                        "the source fails at more places than one check lists \
                     (pdf_archive::MAX_NAMED, 4096) or holds more content than one check reads, so \
                     its output was converted again for the rest, and {bound}"
                    )
                });
            let second = next.and_then(|()| {
                settle::converted_again(
                    plan,
                    document,
                    &bytes,
                    input,
                    Pass::Round,
                    (
                        budget,
                        decisions,
                        &pictures.beside(&conversion.photographed),
                    ),
                )
                .map_err(|declined| {
                    declined.map_or_else(
                        || "a later round over its own output could not be made".to_owned(),
                        |declined| {
                            format!(
                                "a later round over its own output is refused at {}: {}",
                                declined.subject, declined.detail
                            )
                        },
                    )
                })
            });
            match second {
                Ok(second) => {
                    // A page kept as its picture is content the next check need not read, so it
                    // reads as much further, and finds as many new places there.
                    reads_further = !second.conversion.photographed.is_empty()
                        && settle::the_survey_was_cut(&second.achieved.cuts);
                    settle::fold(conversion, second.conversion, settle::Joined::PlacesLeft);
                    bytes = second.bytes;
                    output = second.output;
                    achieved = second.achieved;
                    findings = second.findings;
                }
                Err(because) => {
                    past_the_rounds = Some(because);
                    break;
                }
            }
        }
    }
    // A departed conversion produces a file that does not conform, on purpose. It is written where
    // the *only* requirements it still fails are the ones the caller departed from and — where the
    // identification was deliberately omitted — the identification-schema requirements that omission
    // costs. Anything else still failing is a real failure, and the file is refused as it would be
    // without any departure: stage three's net is narrowed by a departure, never switched off.
    let stands = stands_as_departed(&achieved, departed_ids, omit_identification);
    let mut declined = declined_output(plan, &achieved, &output);
    if !stands {
        achieved.undecodable = base_standard::undecodable_still_held(document, &output);
    }
    if let Some(because) = past_the_rounds {
        declined.detail.push_str(". ");
        declined.detail.push_str(&because);
    }
    conversion.achieved = Some(achieved);
    if !stands && pass != Pass::Round {
        return Ok(Written::Refused(declined));
    }
    if let Some(declined) = a_signature_remains(plan, &wanted, &output) {
        return Ok(Written::Refused(declined));
    }

    let settlement = settle_claim(document, &bytes, conversion, &wanted)?;

    let expanded = plan.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
    });
    let mut writer = sinks.open(&expanded.name).map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    let sank = |error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    };
    writer
        .write_all(&bytes.read(0..bytes.len()))
        .map_err(sank)?;
    writer.flush().map_err(sank)?;
    drop(writer);

    Ok(Written::File(
        Output {
            name: expanded.name,
            bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            sanitised: expanded.sanitised,
            origin: Origin::Archived {
                source: plan.source,
                target: plan.target.to_string(),
                pages: Pages::new(document).len(),
                changed: conversion
                    .decided
                    .iter()
                    .filter(|decided| decided.decision.rewrite().is_some())
                    .count(),
            },
        },
        Box::new(settlement),
    ))
}

/// Whether what was converted is a file this program built from the source and not the source as it
/// stands: its structure rebuilt (`doc/adr/2502`), or its pages drawn (ADR 11577).
const fn restated_whole(conversion: &Conversion) -> bool {
    conversion.recovered_structure.is_some() || conversion.document_as_pictures.is_some()
}

/// Every rewrite the decisions call for: one per proceeding requirement, and the signature
/// rewrite where the conversion itself asked for it.
///
/// `recorded_in_preparation` is whether the prepared packet's history names the embedded-file
/// site's outcomes or the removed signatures, which only the preparation knows.
fn rewrites_wanted(
    conversion: &Conversion,
    omit_identification: bool,
    has_relocations: bool,
    recorded_in_preparation: bool,
) -> BTreeSet<Rewrite> {
    let mut wanted: BTreeSet<Rewrite> = conversion
        .decided
        .iter()
        .filter_map(|decided| decided.decision.rewrite())
        .collect();
    if let Some(rewrite) = conversion
        .signatures
        .as_ref()
        .and_then(|signed| signed.decision.rewrite())
    {
        wanted.insert(rewrite);
    }
    let takes = |loss| {
        conversion.decided.iter().any(|decided| {
            matches!(decided.decision, Decision::Authorised { losses, .. }
                if losses.contains(loss))
        })
    };
    // A row photographed for an operator that is no run still has the runs on every other page
    // written as the numbers this reader draws, so the loss its decision carries asks for that
    // rewrite beside its own (`doc/adr/2638`).
    if takes(Loss::ContentAsDrawn) {
        wanted.insert(Rewrite::RunWrittenAsDrawn);
    }
    // The inline image rows the same way: the pages their rewrites wrote keep their text beside the
    // ones photographed for an image no rewrite reaches (ADR 9855).
    for (site, rewrite) in [
        (inline_smoothing::SITE, Rewrite::InlineInterpolationOff),
        (inline_filters::SITE, Rewrite::InlineFlateInsteadOfLzw),
    ] {
        if conversion.decided.iter().any(|decided| {
            decided.requirement == site
                && matches!(decided.decision, Decision::Authorised { losses, .. }
                    if losses.contains(Loss::PageAsImage))
        }) {
            wanted.insert(rewrite);
        }
    }
    // Section 5.1's row carries one rewrite and may take several losses: a document whose operators
    // or photographs answer it beside a stream decoded in part has that stream written again by
    // its own rewrite, which the loss asks for (ADR 9776).
    if takes(Loss::DamagedDataAsDecoded) {
        wanted.insert(Rewrite::DamagedDataAsDecoded);
    }
    // A format requirement restates the programs it can and removes the damaged one no page shows
    // text with, so the loss its decision carries asks for the removal beside it (ADR 9815).
    if takes(Loss::UnshownDamagedProgram) {
        wanted.insert(Rewrite::UnshownProgramRemoved);
    }
    // The `DeviceCMYK` row whose default is written beside photographs of the pages a mark is
    // blended in four components on carries the photographs' losses, and asks for them beside its
    // own rewrite (`doc/adr/3358`).
    // So does a picture taken only for a forbidden annotation's marks, whose row states the
    // annotation's removal (ADR 9871).
    let holds_marks = conversion
        .preserved
        .iter()
        .any(|kept| kept.placement == PLACEMENT_IN_A_PICTURE);
    if takes(Loss::PageAsImage) || holds_marks {
        wanted.insert(Rewrite::SubstituteFontProgram);
    }
    // A `CIDFont` whose `/CIDToGIDMap` names something other than `Identity` is answered by the
    // substitution writing the nothing the window drew, so the row's loss asks for it (ADR 7382).
    if takes(Loss::RefusedMapAsDrawn) {
        wanted.insert(Rewrite::SubstituteFontProgram);
    }
    // A departed conversion writes the metadata packet even where no requirement asked for it, so
    // the file carries the departure in its own `xmpMM:History` (`doc/rfc/0007` section 4.7.3) —
    // and, where the identification is deliberately omitted (`A59`), so the packet is stripped of a
    // PDF/A claim the source stated. `IdentificationSchema` is the rewrite that writes the packet.
    let departed = conversion
        .departures
        .iter()
        .any(|departed| matches!(departed.outcome, DepartureOutcome::Applied { .. }));
    // And for the same reason, a conversion that derived an artefact or wrote a fact the operator
    // supplied writes the packet whether or not a requirement asked for it: `doc/questions/A55` and
    // `doc/rfc/0007` section 5b.1 both make the `xmpMM:History` entry a *condition* of the remedy,
    // so the file itself carries what a report might not outlive.
    let configured = conversion
        .derived
        .iter()
        .any(|row| row.outcome == DerivedOutcome::Attached)
        || !conversion.supplied.is_empty()
        || !conversion.preserved.is_empty()
        || conversion.statement.is_some();
    // And what the source itself was is recorded the same way, each entry the prepared packet's
    // own: the structure this program rebuilt (`doc/adr/2502`), the document written as pictures (ADR
    // 11577), what the removed encryption asserted
    // (`doc/adr/1187`), the data an operator's tool fetched (`doc/adr/1209`), the file kept as an
    // attachment (`doc/adr/1270`), the embedded files the site's own row answered and the
    // signatures a profile's `record` asked named there (ADR 9134). None of them
    // is a rewrite that writes the packet, so a source already claiming its target would otherwise
    // cross with its packet unchanged and the report's entry nowhere in the file (ADR 8701).
    let told = restated_whole(conversion)
        || !conversion.redrawn.fonts.is_empty()
        || conversion.protection.is_some()
        || conversion
            .resolved
            .iter()
            .any(|row| row.outcome == DerivedOutcome::Attached)
        || !conversion.attached.is_empty()
        || recorded_in_preparation;
    // A transfer function other than the identity is written into `xmpMM:History` before it
    // goes, and that record is a condition of the removal, so the packet is written whenever the
    // removal is (`doc/adr/1964`). A rebuilt parent tree says in the same history how many
    // entries it wrote, a condition of the rebuild (`doc/adr/2674`). A halftone's name, and an
    // overprint mode a DeviceCMYK mark was painted under, are named there before they go
    // (`doc/adr/2693`), and so is a stream whose ASCII data stops before its marker before it is
    // written as the bytes decoded (`doc/adr/3494`), and a stream whose data decodes only in part
    // (ADR 3522). An annotation whose appearance dictionary selected nothing is named there before
    // its unselected appearances go, wherever a decision carries that loss (ADR 7093), and so is
    // each run written as the number this reader draws (`doc/adr/2638`, ADR 8701), and each name, string
    // and number written within a bound and each ink given a second name (ADRs 10628 and 10630).
    let recorded_removal = takes(Loss::UnselectedAppearance)
        || wanted.contains(&Rewrite::TransferFunctionRemoved)
        || wanted.contains(&Rewrite::ParentTreeRebuilt)
        || wanted.contains(&Rewrite::HalftoneNameRemoved)
        || wanted.contains(&Rewrite::OverprintModeZeroed)
        || wanted.contains(&Rewrite::Type3WidthRestated)
        || wanted.contains(&Rewrite::AsciiDataAsDecoded)
        || wanted.contains(&Rewrite::DamagedDataAsDecoded)
        || wanted.contains(&Rewrite::WithinTheLimits)
        || wanted.contains(&Rewrite::InkRenamed)
        || wanted.contains(&Rewrite::UnshownProgramRemoved)
        || wanted.contains(&Rewrite::RunWrittenAsDrawn)
        || prepare::NAMED_HERE
            .iter()
            .any(|rewrite| wanted.contains(rewrite));
    if omit_identification || departed || configured || told || recorded_removal {
        wanted.insert(Rewrite::IdentificationSchema);
    }
    // The pages themselves are a rewrite of the page tree rather than of the requirement the
    // remedy answered — that one is answered by taking the properties out of the packet — so the
    // decision names the removal and this names the pages. Both happen or neither does:
    // `Prepared` composes nothing it cannot record and removes nothing it cannot cut.
    if !conversion.preserved.is_empty() || conversion.statement.is_some() {
        wanted.insert(Rewrite::PreservedAsPage);
    }
    // And the attachment the same way: the file is a rewrite of the catalog rather than of the
    // requirement the remedy answered, so the decision names the removal and this names the file.
    if !conversion.attached.is_empty() {
        wanted.insert(Rewrite::PreservedAsAttachment);
    }
    // And where a preservation relocated marks onto the producer's own page rather than appending
    // one for them, that page's `/Contents` and `/Resources` are edited: `doc/adr/1123`'s
    // construction, gated the same way as the appended page it is the alternative to.
    if has_relocations {
        wanted.insert(Rewrite::RelocatedOnPage);
    }
    // §12.7.3's Table 224 makes an absent `/NeedAppearances` a claim that appearance streams have
    // been provided for every visible widget, so the construction that makes the claim true is
    // wanted whenever the removal is. Both happen or neither does: the preparation refuses the
    // removal where it could not build one, and builds none where `construct = false` said so.
    if wanted.contains(&Rewrite::NeedAppearancesCleared) {
        wanted.insert(Rewrite::WidgetAppearance);
    }
    wanted
}

/// Whether a departed conversion's output may be written.
///
/// `doc/rfc/0007` section 4.7.3: the output does not conform — it departed — so the plain
/// conformance gate would refuse it. What is written instead is a file whose *only* remaining
/// failures are the departed requirements and, where the identification was omitted, the
/// identification-schema requirements that omission costs. A failure outside that set is a real
/// one, and the file is refused. A conversion with no departures reduces to `achieved.conforms`.
fn stands_as_departed(
    achieved: &Achieved,
    departed_ids: &BTreeSet<&'static str>,
    omit_identification: bool,
) -> bool {
    if departed_ids.is_empty() {
        return achieved.conforms;
    }
    achieved.still_failing.iter().all(|id| {
        departed_ids.contains(id)
            || (omit_identification && decision::IDENTIFICATION_CLAIM.contains(id))
    })
}

/// The departures applied to this document, and the identifiers of the requirements they cover.
///
/// A departure named over a requirement the document meets is inert (no failure to tolerate). One
/// whose predicate the file escapes is reported as *left in place* and the requirement stays
/// refused — the file still carries a non-XML attachment, so it is refused as it would be with no
/// departure at all. Only a covered departure enters `departed_ids`.
fn departures_over(
    plan: &ArchivePlan,
    document: &Document,
    input: &pdf_archive::Report,
) -> (BTreeSet<&'static str>, Vec<Departed>) {
    let mut ids = BTreeSet::new();
    let mut reported = Vec::new();
    for departure in &plan.departures {
        let Some(judgement) = input
            .failures()
            .find(|judgement| judgement.id == departure.requirement)
        else {
            // The requirement the departure names is met; there is nothing to depart from.
            continue;
        };
        let outcome = match departure.covers(document) {
            Coverage::Covers => {
                ids.insert(judgement.id);
                DepartureOutcome::Applied {
                    claimed: plan.claim_conformance,
                }
            }
            Coverage::Leaves { file, media_type } => {
                DepartureOutcome::LeftInPlace { file, media_type }
            }
        };
        reported.push(Departed {
            requirement: judgement.id,
            citation: judgement.citation.clone(),
            media_types: departure.media_types.clone(),
            relationships: departure.relationships.clone(),
            reason: departure.reason.clone(),
            outcome,
        });
    }
    (ids, reported)
}

/// How many places the signature rewrite touched, into the report.
fn count_signature_places(conversion: &mut Conversion, applied: &BTreeMap<Rewrite, usize>) {
    if let Some(signed) = &mut conversion.signatures
        && let Some(rewrite) = signed.decision.rewrite()
    {
        signed.changed = applied.get(&rewrite).copied().unwrap_or(0);
    }
}

/// Section 3.6's proof: a report that says the assertion is gone may not sit beside an output
/// that still carries it. The output is walked the same three ways the source was, and a
/// signature still found refuses the file by name.
fn a_signature_remains(
    plan: &ArchivePlan,
    wanted: &BTreeSet<Rewrite>,
    output: &Document,
) -> Option<Declined> {
    if !wanted.contains(&Rewrite::SignatureValueRemoved) {
        return None;
    }
    let left = signatures::remaining(output);
    if left.is_empty() {
        return None;
    }
    Some(Declined {
        source: plan.source,
        page: None,
        subject: "the converted file would still carry a signature".to_owned(),
        detail: format!(
            "the conversion undertook to remove every signature the source carries and the \
             output still holds {}: {}. No file is written, because the report would say the \
             cryptographic assertion was gone from a file that still states it",
            left.len(),
            named(&left)
        ),
    })
}

/// The first eight of `left`, by name, and how many more: a field's name is written
/// out here, where the refusal says it, and a file holding thousands of signed fields is refused
/// with the count rather than with every name it holds (ADR 4959).
fn named(left: &[SignatureAt]) -> String {
    const NAMED_REMAINING: usize = 8;
    let mut said: Vec<String> = left
        .iter()
        .take(NAMED_REMAINING)
        .map(ToString::to_string)
        .collect();
    if left.len() > NAMED_REMAINING {
        said.push(format!(
            "and {} more",
            left.len().saturating_sub(NAMED_REMAINING)
        ));
    }
    said.join(", ")
}

/// Whether a source that already conforms is copied byte for byte rather than rewritten.
///
/// ISO 32000-2 §7.3.9:
///
/// > An indirect object reference (see 7.3.10, "Indirect objects") to a nonexistent object shall
/// > be treated the same as a null object. Specifying the null object as the value of a dictionary
/// > entry (7.3.7, "Dictionary objects") shall be equivalent to omitting the entry entirely.
///
/// So a trailer key whose reference names no object — or an object that is null — states nothing,
/// and the source conforms with it. An archive is read long after its producer is gone, though, and
/// a reference to nothing asks every later reader to know that rule; the rewrite's trailer states
/// no such key, because it carries `/Info` only where it names a dictionary
/// ([`pdf_transform::information::stated`]). So such a source is rewritten, unless it is signed: a rewrite
/// moves every byte a signature covers, and a valid signature is not traded for a key that already
/// states nothing (`doc/adr/3989`).
fn copied_whole(document: &Document) -> bool {
    let names_nothing = document.trailer().iter().any(|(_, value)| {
        matches!(value, pdf_syntax::object::Object::Reference(id)
            if document.value_of(*id) == pdf_syntax::object::Object::Null)
    });
    !names_nothing || !signatures::remaining(document).is_empty()
}

/// The source written to the sink byte for byte, for a document that already conforms.
///
/// The one conversion that cannot regress a requirement is the one that changes no byte.
fn copy_the_source(
    plan: &ArchivePlan,
    document: &Document,
    sinks: &dyn Sinks,
) -> Result<Output, Refusal> {
    let expanded = plan.names.expand(&Fill {
        ordinal: 1,
        count: 1,
        page: None,
        label: None,
        title: None,
    });
    let mut writer = sinks.open(&expanded.name).map_err(|error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    })?;
    let sank = |error| Refusal::Sink {
        name: expanded.name.clone(),
        error,
    };
    let bytes = document.bytes();
    writer
        .write_all(&bytes.read(0..bytes.len()))
        .map_err(sank)?;
    writer.flush().map_err(sank)?;
    drop(writer);
    Ok(Output {
        name: expanded.name,
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sanitised: expanded.sanitised,
        origin: Origin::Archived {
            source: plan.source,
            target: plan.target.to_string(),
            pages: Pages::new(document).len(),
            changed: 0,
        },
    })
}

/// Why an assembled output was not written.
///
/// **The rule is that a file leaves this verb only if it conforms**, and it is stronger than
/// checking that nothing regressed: a conversion whose output still fails a requirement has not
/// converted the document, and writing it would put a file into an archive under a claim
/// nothing had established. A *regression* — a requirement the source met and the output does
/// not — is named separately inside that, because it is the worse of the two failures and a
/// reader should not have to diff two lists to find it.
///
/// Section 5.1 is named down to the repairs: the output's own log says which classes this reader
/// still made reading it, so a failure there is never only the row's name (ADR 3521).
fn declined_output(plan: &ArchivePlan, achieved: &Achieved, output: &Document) -> Declined {
    use std::fmt::Write as _;

    let mut detail = format!(
        "the output would still fail {} requirement(s): {}. No file is written, because a \
         conversion whose result is not {} has not converted the document",
        achieved.still_failing.len(),
        achieved.still_failing.join(", "),
        plan.target,
    );
    if !achieved.regressions.is_empty() {
        let _ = write!(
            detail,
            ". {} of them the source met, which is worse: {}",
            achieved.regressions.len(),
            achieved.regressions.join(", ")
        );
    }
    if achieved
        .still_failing
        .contains(&pdf_archive::repairs::BASE_STANDARD)
    {
        let classes: BTreeSet<String> = output
            .repairs()
            .iter()
            .filter(|repair| {
                pdf_archive::repairs::breaches_row(
                    repair.class.name,
                    pdf_archive::repairs::BASE_STANDARD,
                )
            })
            .map(|repair| format!("{} ({})", repair.class.name, repair.class.clause))
            .collect();
        let _ = write!(
            detail,
            ". The output fails ISO 19005 section 5.1 because reading it still needs the repair \
             {}",
            classes.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    Declined {
        source: plan.source,
        page: None,
        subject: format!("the converted file would not be {}", plan.target),
        detail,
    }
}

/// The refusal of an output that would carry a stream the source's §7.6 decryption refused.
///
/// The reader holds such a stream empty ([`pdf_syntax::Stream::decryption_failed`]), so writing
/// it would put a stream of no bytes where the producer's data was, and an archive would keep the
/// absence as though it were the content (ADR 3685). No profile word answers it: the data is not
/// in this process to convert, preserve or state, so the source is refused by name, as a
/// document the conversion cannot carry rather than a file the machine could not write. Where the
/// document opened without its key because the only filter wanting one states §7.6.6 Table 25's
/// `EFOpen`, the sentence says which credential decrypts it, because then the refusal is the
/// password's absence and not the file's (ADR 9102).
fn declined_undecrypted(
    plan: &ArchivePlan,
    document: &Document,
    stream: rewrite::Undecrypted,
) -> Declined {
    let which = stream.source.map_or_else(
        || "a stream the output carries".to_owned(),
        |id| format!("the source's object {} {}", id.number, id.generation),
    );
    let why = match document.key_withheld() {
        Some(pdf_syntax::Credential::Password) => {
            "the document opened without its file encryption key: its crypt filters ask for it \
             only when an embedded file is accessed (/AuthEvent /EFOpen, ISO 32000-2 \u{a7}7.6.6, \
             Table 25), no password was supplied, and every stream they protect is held empty; \
             the user or owner password (\u{a7}7.6.4.1) supplies the key"
        }
        Some(pdf_syntax::Credential::Recipient) => {
            "the document opened without its file encryption key: its crypt filters ask for it \
             only when an embedded file is accessed (/AuthEvent /EFOpen, ISO 32000-2 \u{a7}7.6.6, \
             Table 25), no recipient's certificate and private key (\u{a7}7.6.5.1) was supplied, \
             and every stream they protect is held empty"
        }
        None => {
            "its security handler or crypt filter could not decrypt it (ISO 32000-2 \u{a7}7.6), \
             so this reader holds its data empty"
        }
    };
    Declined {
        source: plan.source,
        page: None,
        subject: format!(
            "{which}, a stream \u{a7}7.6's decryption refused (ISO 32000-2 \u{a7}7.6.2)"
        ),
        detail: format!(
            "{why}. Written, it would be a stream of no bytes standing where the producer's data \
             was, so no file is written"
        ),
    }
}

/// Holds the bytes just written to the same target, and says how they differ from the input.
///
/// The opened output is handed back with the verdict, because section 3.6's proof walks it
/// too and a document is opened once. `source` is the document `input` judged, which the
/// output's unjudged objects are read against to find the ones this conversion wrote
/// ([`unjudged::writings`], ADR 5677).
fn hold_the_output_to_the_target(
    source: &Document,
    bytes: pdf_syntax::FileBytes,
    input: &pdf_archive::Report,
    target: Target,
) -> Result<(Document, Achieved, usize), Refusal> {
    let output = Document::open(bytes).map_err(|error| {
        Refusal::Assembly(format!("the converted document does not re-open: {error}"))
    })?;
    let held = pdf_archive::check(&output, target);
    let findings = held.findings();

    let met: BTreeSet<&'static str> = input
        .judgements
        .iter()
        .filter(|judgement| judgement.outcome == Outcome::Met)
        .map(|judgement| judgement.id)
        .collect();
    let still_failing: Vec<&'static str> = held.failures().map(|judgement| judgement.id).collect();
    let regressions = still_failing
        .iter()
        .filter(|id| met.contains(*id))
        .copied()
        .collect();
    let achieved = Achieved {
        conforms: held.verdict() == Verdict::Conforms,
        still_failing,
        regressions,
        checked: held.checked(),
        unjudged_writings: unjudged::writings(source, input, &output, &held),
        undecodable: BTreeSet::new(),
        cuts: held.cuts,
    };
    Ok((output, achieved, findings))
}

/// The version the output's header states, or why it cannot be stated.
///
/// **Raising a version and lowering one are not the same act**, and this is where that is
/// decided rather than in the rewrite:
///
/// - The source's major already matches the part's: the minor is kept where the part admits it,
///   and clamped to the part's own floor where it does not. Nothing is asserted that the source
///   did not.
/// - **Raising** (a PDF 1.x source to a part-4 target): allowed. Every construct ISO 32000-1
///   defines, ISO 32000-2 still defines; what changes is that some are deprecated, and ISO
///   19005-4 section 5.1's prohibition on deprecated features is a requirement the validator
///   reports as not checked either way, so the raise asserts nothing the report conceals.
/// - **Lowering** (a source stating PDF 2.0 or later to a part-2 target): 1.7 where [`lowering::of`] finds nothing
///   in the file past ISO 32000-1 but the structure namespaces, and those read alike by a PDF 1.7
///   reader; refused otherwise, naming each construct. Section 6 of
///   `doc/pdf-a-conversion-limits.md` states the cost — every PDF 2.0-only construct is
///   translated or refused — and a `%PDF-1.7` header over a construct nothing translated would be
///   a file whose own header disowned its contents (`doc/adr/4718`, `doc/adr/4774`).
/// - A source whose header and catalogs state no version this tree can read: the target's own
///   ([`header::target_version`]). The output is a file this program writes, and ISO 32000-2
///   §7.5.2 has a writer state the version of the file it wrote; what the producer put where its
///   header belonged is kept in the output's `xmpMM:History` and the report rather than restated
///   as a version it never named (`doc/adr/2558`).
/// - A source stating `%PDF-1.8` or `%PDF-1.9`, which §7.5.2 does not define: 1.7 at part 2, the
///   highest ISO 19005-2 section 6.1.2 admits, and its header kept in `xmpMM:History` and the
///   report as a 3.x source's is ([`header::history`]). Annex I.2's "a PDF file's version should
///   never be changed to an older version" is a *should*, and a part 2 output has no other
///   header to write; refusing would lose the document for a digit no clause gives a meaning to
///   (`doc/adr/3748`). At part 4 it is raised to 2.0, as every 1.n is.
/// - A source stating a version later than any §7.5.2 defines (`%PDF-3.1`): 2.0 at part 4, its
///   header kept the same way, because the output holds only what this reader of ISO 32000-2 read
///   and ISO 19005-4 section 6.1.2 admits no other header (`doc/adr/2692`). At part 2 it is
///   answered as a 2.0 source is, by what the file holds: the number itself decides nothing, and a
///   key no standard this tree reads defines is one every reader of today passes over (ADR 11581).
fn version_for(document: &Document, target: Target) -> Result<Version, Because> {
    // ISO 19005-2 section 6.1.2 admits 1.0 to 1.7; ISO 19005-4 section 6.1.2 admits 2.0 to 2.9.
    let (major, top) = match target.part() {
        pdf_archive::Part::Two => (1, 7),
        pdf_archive::Part::Four => (2, 9),
    };
    let Some(stated) = document.version() else {
        return Ok(header::target_version(target));
    };
    if stated.major == major {
        return Ok(Version {
            major,
            minor: stated.minor.min(top),
        });
    }
    if stated.major < major {
        return Ok(Version { major, minor: 0 });
    }
    match target.part() {
        pdf_archive::Part::Four => Ok(header::target_version(target)),
        pdf_archive::Part::Two => {
            match lowering::of(document).refusal(target.level().unwrap_or(pdf_archive::Level::A)) {
                None => Ok(header::target_version(target)),
                Some(because) => Err(Because::NotThisTarget(because)),
            }
        }
    }
}

/// Each key the header's lowering to `%PDF-1.7` takes off at a loss a row states, with that row:
/// the one [`config::row_stating`] finds, which is the row the loss is granted by (ADR 6949).
fn lowered_and_stated<'a>(
    plan: &'a ArchivePlan,
    document: &Document,
) -> Vec<(lowering::Removal, &'a Preservation)> {
    let Some(lowering) = lowered_at_a_loss(document, plan.target) else {
        return Vec::new();
    };
    lowering
        .removals()
        .iter()
        .filter_map(|removal| {
            let row =
                config::row_stating(&plan.preservations, removal.removed.loss()?, plan.target)?;
            Some((removal.clone(), row))
        })
        .collect()
}

/// The header's decision once the statement of its losses is asked: a page that could not be
/// composed is answered as at the row granting them — the objects handed to its next step and the
/// composition's sentence reported, or the header refused with it where the row names no next step
/// (ADR 6949).
fn header_as_stated(
    plan: &ArchivePlan,
    document: &Document,
    prepared: &Prepared,
    decision: Decision,
) -> (Decision, Option<Unstated>) {
    if !decision.proceeds() {
        return (decision, None);
    }
    match header_unstated(plan, document, prepared) {
        Some((Some(then), because)) => (
            decision,
            Some(Unstated {
                site: header::SITE,
                then,
                because: because.sentence(),
            }),
        ),
        Some((None, because)) => (Decision::Refused(because), None),
        None => (decision, None),
    }
}

/// Why no statement lists a key the header takes at a loss a row states, as [`unstated`] answers
/// it for that row; `None` where the page lists the header's requirement or no row states such a
/// loss.
fn header_unstated(
    plan: &ArchivePlan,
    document: &Document,
    prepared: &Prepared,
) -> Option<(Option<RemedyKind>, Because)> {
    let stated = lowered_and_stated(plan, document);
    let (_, row) = stated.first()?;
    unstated_by(row, header::SITE, prepared)
}

/// The losses a source stating PDF 2.0 takes where it is written at part 2 (ADR 6917).
fn lowered_losses(document: &Document) -> Losses {
    match document.version() {
        Some(stated) if lowering::answers(stated) => lowering::of(document).losses(),
        _ => Losses::default(),
    }
}

/// The lowering whose losses the header's rewrite at `target` takes: `Some` where the header
/// [`version_for`] writes is a PDF 1.7 one and the lowering names a loss, the two conditions the
/// header's decision reads (ADR 6917), so the appended page states what that decision takes
/// (ADR 6949).
fn lowered_at_a_loss(
    document: &Document,
    target: Target,
) -> Option<std::sync::Arc<lowering::Lowering>> {
    (matches!(version_for(document, target), Ok(written) if written.major == 1)
        && !lowered_losses(document).is_empty())
    .then(|| lowering::of(document))
}

/// The report's account of what a source stating PDF 2.0 holds past ISO 32000-1, at a part 2
/// target; empty otherwise.
fn past_iso_32000_1(document: &Document, target: Target) -> Vec<String> {
    match (target.part(), document.version()) {
        (pdf_archive::Part::Two, Some(stated)) if lowering::answers(stated) => {
            lowering::of(document).lines()
        }
        _ => Vec::new(),
    }
}

/// Whether the catalog's `/Version` names a version later than the one the output's header
/// states.
fn catalog_states_later(document: &Document, written: Version) -> bool {
    document
        .catalog()
        .ok()
        .and_then(|catalog| {
            document
                .get_key(&catalog, "Version")
                .as_name()
                .and_then(|name| Version::parse(&name.0))
        })
        .is_some_and(|stated| stated > written)
}

/// Prepared attachments and shape answers precede unrelated blanket authorisations.
fn configured_prepared(
    plan: &ArchivePlan,
    id: &'static str,
    prepared: &Prepared,
) -> Option<Decision> {
    if let Some(refused) = statement_not_composed(plan, id, prepared) {
        return Some(refused);
    }
    if id == FOUR_F_EMBEDDED_FILES
        && prepared
            .attached
            .as_ref()
            .is_ok_and(|attached| !attached.rows.is_empty() || !attached.kept.is_empty())
    {
        return Some(Decision::Configured {
            kind: RemedyKind::Preserve,
            rewrite: Rewrite::PreservedAsAttachment,
            warns: PRESERVED_AS_AN_ATTACHMENT,
        });
    }
    // A document holding a clip a removed annotation plays holds an embedded file, and is told
    // which row files it rather than that it holds none (ADR 6574).
    if id == FOUR_F_EMBEDDED_FILES && !prepared.held_clips.is_empty() {
        return Some(Decision::Refused(Because::NotBuiltYet(
            FOUR_F_CLIP_NOT_FILED,
        )));
    }
    let answers = plan.annotation_flags?;
    if !answers.partitions() {
        return shapes_alone(id, prepared);
    }
    if id == in_place::FLAGS_ENTRY_PRESENT {
        return prepared
            .hidden_annotations
            .as_ref()
            .err()
            .map(|because| Decision::Refused(because.clone()));
    }
    (id == in_place::PRINTABLE_AND_VISIBLE).then_some(match &prepared.hidden_annotations {
        Ok(_) => Decision::Configured {
            kind: RemedyKind::Preserve,
            rewrite: Rewrite::AnnotationFlagsByShape,
            warns: in_place::BY_SHAPE,
        },
        Err(because) => Decision::Refused(because.clone()),
    })
}

/// The section 6.3.2 row where a configuration keeps annotations by their shape and answers the
/// rest with the site's own remedy (ADR 8677, ADR 9848).
///
/// Where the removal takes nothing and a shape keeps an annotation, the row is met by the flags
/// written in place, as an explicitly shaped plan meets it, and the site's one remedy is not what
/// happened. Anywhere else the site's remedy decides the row as it does with no shape row, and the
/// kept annotations are written beside it.
fn shapes_alone(id: &'static str, prepared: &Prepared) -> Option<Decision> {
    let hidden = prepared.hidden_annotations.as_ref().ok()?;
    (id == in_place::PRINTABLE_AND_VISIBLE && hidden.at.is_empty() && hidden.keeps_a_shape())
        .then_some(Decision::Configured {
            kind: RemedyKind::Preserve,
            rewrite: Rewrite::AnnotationFlagsByShape,
            warns: in_place::BY_SHAPE,
        })
}

#[cfg(test)]
mod counted;

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page file whose content invokes `/X0`, with `resources` as the page's resources.
    fn invoking_x0(resources: &str) -> Vec<u8> {
        format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R \
             /Resources << {resources} >> >>\nendobj\n\
             4 0 obj\n<< /Length 6 >>\nstream\n/X0 Do\nendstream\nendobj\n\
             5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 0 0] /Length 0 >>\nstream\n\
             \nendstream\nendobj\ntrailer\n<< /Size 6 /Root 1 0 R >>\n"
        )
        .into_bytes()
    }

    /// `doc/adr/0947`'s net, held where it acts: an output failing a requirement the source met
    /// names it as a regression, the worse of the two failures, and not only as still failing.
    #[test]
    fn a_requirement_the_source_met_and_the_output_fails_is_named_a_regression() {
        let target = Target::Two(pdf_archive::Level::B);
        let source = Document::open(invoking_x0("/XObject << /X0 5 0 R >>")).expect("opens");
        let input = pdf_archive::check(&source, target);
        let named = "graphics/named-resources-are-defined";
        assert!(
            input
                .judgements
                .iter()
                .any(|judgement| judgement.id == named && judgement.outcome == Outcome::Met),
            "the source defines the name it invokes"
        );
        let (_, achieved, _) =
            hold_the_output_to_the_target(&source, invoking_x0("").into(), &input, target)
                .expect("the output re-opens");
        assert!(!achieved.conforms);
        assert!(achieved.still_failing.contains(&named), "{achieved:?}");
        assert!(achieved.regressions.contains(&named), "{achieved:?}");
    }

    /// A one-page file whose catalog states `catalog` and whose trailer states `trailer`.
    fn trailing(catalog: &str, trailer: &str) -> Document {
        Document::open(
            format!(
                "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R {catalog} >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                 3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n\
                 4 0 obj\n<< /Title (A title) >>\nendobj\n\
                 trailer\n<< /Size 5 /Root 1 0 R {trailer} >>\n"
            )
            .into_bytes(),
        )
        .expect("opens")
    }

    /// `doc/adr/3989`: §7.3.9 makes a reference to no object an absent key, so the source may
    /// conform, but the copy would carry the reference on; a signature keeps the copy, since a
    /// rewrite moves every byte it covers.
    #[test]
    fn a_trailer_naming_no_object_is_rewritten_unless_a_signature_covers_it() {
        assert!(copied_whole(&trailing("", "/Info 4 0 R")));
        assert!(copied_whole(&trailing("", "")));
        assert!(!copied_whole(&trailing("", "/Info 9999 0 R")));
        assert!(copied_whole(&trailing(
            "/Perms << /DocMDP << /Type /Sig >> >>",
            "/Info 9999 0 R"
        )));
    }
}
