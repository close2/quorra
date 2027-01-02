//! What a decision needs before it can be taken, worked out from the document once.
//!
//! Two constructions this converter can add to a file — ISO 19005-2 section 6.2.3's output intent
//! and the `DeviceN` `/DefaultCMYK` of its section 6.2.4.3, plus the metadata stream that carries
//! both parts' identification schema — and each of them depends on the *document* rather than on
//! the requirement alone: whether a profile can be shared with one the file already holds, whether
//! a producer's XMP packet can be edited in place, whether an object number is free.
//!
//! **A decision that cannot be carried out is a refusal rather than a plan**, so every preparation
//! either succeeds or yields the [`Because`] the requirements it would have answered are refused
//! with. [`super::decision::decide`] reads those reasons; nothing here decides anything.
//!
//! **The preparations are divided by requirement family**, the families `super::decision` uses,
//! one module each under `prepare/`: `font_rewrites`, `colour_and_graphics`,
//! `files_and_structure`, `annotations_and_attachments`, `metadata`, and `appended_pages` for the
//! pages a conversion adds or edits to carry what its target would otherwise lose. This file
//! keeps what more than one family reads — [`Prepared`] and `Prepared::of`, the one entry that
//! fills it, the objects a preparation still owes and the spare object numbers they take.
use super::ArchivePlan;
use super::content_edits::ContentEdits;
use super::decision::{Because, Loss};
use super::destination::RestatedDestination;
use super::fonts::{self, Metrics, Substitutes};
use super::jpeg2000::{self, Specifications};
use super::page_colours::PageColours;
use super::page_profiles::PageProfiles;
use super::preserve::{self, Composed};
use super::reader_resources::{self, ReaderResources};
use super::rewrite::Rewrite;
use super::signatures::{self, ForeignHandlers, Signatures, Site};
use super::sites::{
    self, AppearanceStates, ColorantEntries, CompletedOrders, DescriptorSets, PageResources,
    SharedProfile, Sites, StandardEncodings, StandardRouteNames, Type3Renames,
};
use super::to_unicode::{self, DerivedMaps};
use pdf_archive::Verdict;
use pdf_archive::survey::{DeviceFamily, Survey};
use pdf_archive::{MisusedProperty, Outcome};
use pdf_model::xmp;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};
use pdf_transform::json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod annotations_and_attachments;
mod appended_pages;
pub(super) use appended_pages::{filters_stated, stated_rect};
mod colour_and_graphics;
mod files_and_structure;
mod font_rewrites;
mod history_entries;
mod metadata;
mod named_rewrites;
mod same_value;
pub(super) mod text_bytes;
mod value_saves;

pub use annotations_and_attachments::WrittenAppearance;
pub(super) use annotations_and_attachments::{
    Appearances, BlankGranted, ExtraAppearanceStates, FieldAppearances, FlaglessAnnotations,
    HiddenAnnotations, nothing_drawn,
};
use annotations_and_attachments::{
    appends_derived_pages, attachment_outcomes, constructed_ahead, flagless_annotations,
    in_reserve, prepare_appearances, prepare_extra_appearance_states, prepare_field_appearances,
    prepare_forbidden_annotations, prepare_hidden_annotations, the_attached_files,
};
use appended_pages::{
    FlagAnswers, Unplaced, annotations_may_be_stated, fonts_may_be_stated, marks_may_go,
    names_discarded, names_removed, packets_may_be_preserved, runs_may_be_stated, stated_runs,
    stated_type3_widths, the_preserved_pages, type3_widths_may_be_stated,
};
pub(super) use appended_pages::{
    MOST_ATTACHMENTS_AS_PAGES, SUBTYPE_REQUIREMENTS, attached_bytes, shown_and_removed,
};
pub(super) use colour_and_graphics::DEVICE_CMYK_ROWS;
pub(super) use colour_and_graphics::{
    ASSUMED_INKS, CMYK, DefaultCmyk, Intent, ReplacedDestination, SRGB, SuppliedDestination,
    admitted_family, intent_dictionary, needs_a_profile, output_intent_entries, profile_stream,
    the_destination_object,
};
use colour_and_graphics::{
    DEVICE_RGB_ROWS, prepare_default_cmyk, prepare_intent, replaced_destination,
    states_an_output_intent, supplied_destination,
};
pub use colour_and_graphics::{DestinationProfile, ProfileSource};
use files_and_structure::structure_tree;
use font_rewrites::{
    KeptAsPictures, PreparedFonts, metric_directions, prepare_fonts, unicode_fonts,
};
pub(super) use font_rewrites::{substituted_fonts_recorded, wanted_by};
pub(super) use history_entries::HistoryCut;
pub use metadata::{CARRIED_INFORMATION_NAMESPACE, CARRIED_INFORMATION_PREFIX, carried_local_name};
pub(super) use metadata::{
    CONTROL_NOT_SET, DEFAULT_CMYK_ACTION, DescribedField, DescribedSchema, FieldsDescribed,
    HEADER_ACTION, Headers, Metadata, MovedEntry, OmittedCharacter, RemovedInformation,
    RemovedPacket, ReplacedPacket, Respelled, SUBSTITUTED_FONTS_ACTION, SchemasDescribed,
    field_key, metadata_stream, names_a_field, undescribed_fields_in, xmp_date,
    xmp_date_to_the_second,
};
use metadata::{
    Edited, Framing, Gained, Information, NotCarried, Recording, document_packet,
    prepare_field_descriptions, prepare_fresh_packets, prepare_headers, prepare_information,
    prepare_properties, prepare_respellings, prepare_schema_descriptions, schema_packets,
    the_packet,
};
pub(super) use named_rewrites::{Kept, NAMED_HERE};

/// The `parameters` field of that action.
///
/// The clause is named in words rather than with a section sign, because this string is written
/// into somebody else's file and the sign is this project's convention rather than the standard's.
pub(super) const DEFAULT_CMYK_PARAMETERS: &str = "a DeviceN DefaultCMYK was added over Cyan, \
     Magenta, \
     Yellow and Black, whose tint transform is the DeviceCMYK to DeviceRGB conversion of \
     ISO 32000-2 clause 10.4.2.5, with this file's ICC sRGB profile as the alternate space";

/// Why the `DeviceN` `/DefaultCMYK` was not written even though it could have been built.
///
/// `doc/questions/A48` allows the construction *on condition* that it is recorded in the file's
/// own `xmpMM:History` naming the clause. So a document whose packet will not take that entry
/// does not get the construction either: the permission and its condition are one thing, and a
/// converter that kept the first while dropping the second would be helping itself to a licence
/// it had not earned.
const NO_PLACE_TO_RECORD: &str = "the DeviceN DefaultCMYK is allowed on condition that it is \
     recorded in this file's own xmpMM:History naming the clause, and this document's XMP packet \
     will not take that entry — so the construction is not written either";

/// Why a font's `cmap` was not restated even though the conversion could prove it.
const NO_PLACE_TO_RECORD_CMAP: &str = "restating a TrueType font's cmap writes the fonts it \
     reached into this file's own xmpMM:History naming the clause, and this document's XMP \
     packet will not take that entry \u{2014} so the fonts stay as they are and no file is \
     written (doc/adr/2520)";

/// Why an absent `/CIDToGIDMap` was not written `Identity` even though the row asked for it.
const NO_PLACE_TO_RECORD_CID_TO_GID: &str = "writing an absent CIDToGIDMap as Identity records the \
     fonts it reached in this file's own xmpMM:History, naming the clause and whether the value is \
     the first edition's default or this reader's reading of a silence, and this document's XMP \
     packet will not take that entry \u{2014} so the fonts stay as they are and no file is written \
     (doc/questions/A48, doc/adr/2246, doc/adr/7157)";

/// Why a font's maps were not written as read even though the row asked for it.
const NO_PLACE_TO_RECORD_FONT_MAPS: &str = "writing a font's maps as this reader read them records \
     the objects it wrote in this file's own xmpMM:History naming the clauses, and this document's \
     XMP packet will not take that entry \u{2014} so the fonts stay as they are and no file is \
     written (doc/questions/A48, doc/adr/3570)";

/// Why a transfer function was not removed even though the removal was authorised.
const NO_PLACE_TO_RECORD_A_TRANSFER: &str = "removing a transfer function other than the \
     identity writes what it said into this file's own xmpMM:History first, and this document's \
     XMP packet will not take that entry — so the function stays and no file is written \
     (doc/adr/1964)";

/// Why the parent tree was not rebuilt.
const NO_PLACE_TO_RECORD_A_REBUILD: &str = "rebuilding the structural parent tree writes how many \
     entries it wrote into this file's own xmpMM:History, and this document's XMP packet will not \
     take that entry — so the tree stays as it is and no file is written (doc/adr/2674)";

/// Why `/Interpolate` was not written false even though the loss was authorised.
const NO_PLACE_TO_RECORD_SMOOTHING: &str = "turning an image's smoothing off writes the images \
     it reached into this file's own xmpMM:History, and this document's XMP packet will not take \
     that entry — so the images stay as they are and no file is written (doc/adr/2498)";

/// Why a rewrite [`named_rewrites::NAMED_HERE`] lists was not taken: its entry has no place.
const NO_PLACE_TO_RECORD_A_REWRITE: &str = "this rewrite alters what the file shows, prints or \
     asserts, and it writes the clause, the loss and the objects it reached into this file's own \
     xmpMM:History; this document's XMP packet will not take that entry - so the objects stay as \
     they are and no file is written (ADR 9278)";

/// Why a press statement was not taken out even though its loss was authorised.
const NO_PLACE_TO_RECORD_A_PRESS: &str = "taking a halftone's name, or an overprint mode a \
     DeviceCMYK mark was painted under, out of the file writes where each was stated into this \
     file's own xmpMM:History, and this document's XMP packet will not take that entry - so the \
     statement stays and no file is written (doc/adr/2693)";

/// Why an annotation of the `hidden-on-screen` shape was not kept though a configuration answered
/// the shape with `preserve` (ADR 9848).
const NO_PLACE_TO_RECORD_HIDDEN_ON_SCREEN: &str = "keeping an annotation whose NoView and Print \
     are set, and writing NoView clear, names it in this file's own xmpMM:History, and this \
     document's XMP packet will not take that entry - so the annotation stays as it is and no file \
     is written (doc/adr/9848)";

/// Why an annotation selecting no appearance was not written drawing nothing though the loss
/// `unselected-appearance` was authorised.
const NO_PLACE_TO_RECORD_UNSELECTED: &str = "writing an annotation whose appearance dictionary \
     selects no stream as one drawing nothing names it and the states that leave the file in this \
     file's own xmpMM:History, and this document's XMP packet will not take that entry - so the \
     annotation stays as it is and no file is written (doc/adr/7093)";

/// Why a run was not written as the number this reader draws even though the loss was authorised.
const NO_PLACE_TO_RECORD_A_RUN: &str = "writing a run as the number this reader draws names \
     each run in this file's own xmpMM:History, and this document's XMP packet will not take that \
     entry, so the runs stay as they are and no file is written (doc/adr/2638)";

/// Why a Type 3 width was not written even though the loss was authorised.
const NO_PLACE_TO_RECORD_A_TYPE3_WIDTH: &str = "writing a Type 3 glyph procedure's width as its \
     font's Widths states it names each operand the producer wrote in this file's own \
     xmpMM:History, and this document's XMP packet will not take that entry, so the procedures \
     stay as they are (doc/adr/2907)";

/// Why the target's header was not written over one stating no version ISO 32000-2 defines.
/// Why a restated modification date was withdrawn even though it could have been carried out.
const NO_PLACE_TO_RECORD_A_DATE: &str = "the catalog states a PieceInfo, so ISO 19005-4 section \
     6.1.3 keeps this document's ModDate in the dictionary, and the packet's xmp:ModifyDate names \
     another instant; the configuration answers `disagreeing = \"discard\"`, which restates the \
     packet's from the dictionary's and writes the value that went into this file's own \
     xmpMM:History, and this document's XMP packet will not take that entry — so no file is \
     written (doc/adr/2748)";

const NO_PLACE_TO_RECORD_HEADER: &str = "this document states no version ISO 32000-2 defines \
     (none this tree reads, or one later than 2.0's major version), so the output's header states \
     the target's and the source's header line is written into this file's own xmpMM:History, and \
     this document's XMP packet will not take that entry — so no file is written (doc/adr/2558, \
     doc/adr/2692)";

/// Why a substitution was withdrawn even though it could have been carried out.
const NO_PLACE_TO_RECORD_A_SUBSTITUTION: &str = "embedding a face for a font this file never \
     carried is allowed on condition that it is recorded in the file's own xmpMM:History, which \
     is where ISO 19005-2 section 6.6.6's NOTE 1 puts font substitution by name — and this \
     document's XMP packet will not take that entry, so no face is embedded either";

/// Why a metadata stream that is not one is not cleaned.
const NOT_A_PACKET: &str = "this document fails the schema requirement in an object that is not \
     a stream this tree can decode, so there is no packet to take the property out of";

/// Why the removal was withdrawn even though it could have been carried out.
///
/// `doc/pdf-a-conversion-limits.md` section 4.2 makes one `xmpMM:History` entry the audit trail of
/// every **Ask**, and a removal is the loss whose trace is hardest to find afterwards: a property
/// that is gone leaves nothing behind to notice. So a packet that will not take the entry does not
/// get the removal either.
const NO_PLACE_TO_RECORD_A_REMOVAL: &str = "removing a metadata property is recorded in this \
     file's own xmpMM:History, and this document's XMP packet will not take that entry — so the \
     properties are left where their producer wrote them and no file is written";

/// Why a `/NeedAppearances` a conversion could not make true is left standing.
const WIDGET_APPEARANCE_NOT_CONSTRUCTED: &str = "this document asks a processor to build the \
     appearances of its form fields, and this conversion could not build one for every visible \
     widget the file provides none for, or could not lay a field's value out again in the one it \
     provides — the report names each field it could not, under `unconstructed`. Clearing the \
     flag would leave the file stating that appearances showing its values had been provided \
     where they have not, so the flag stays and the requirement with it";

/// Why a dynamic XFA form's `/XFA` is not removed unless the operator says so.
const DYNAMIC_XFA_DECLINED: &str = "this document states NeedsRendering true, which ISO 32000-2 \
     Table 29 makes the claim that its pages are regenerated when it is first opened — so the \
     pages in the file are not what a reader of this form shows, and the AcroForm this conversion \
     would keep is not the form. Answer forms/no-xfa-key to remove the \
     key and set the form's data on a page of its own with dynamic = \"preserve\", or remove the key alone \
     with dynamic = \"discard\", accepting a document whose form nothing will build the pages of";

/// The placeholder for a construction no failed requirement asked for.
///
/// Never reported: `decide` reads a preparation's reason only for a requirement the table answers
/// with the rewrite that preparation builds, and such a requirement is exactly what makes the
/// preparation happen. It says so rather than borrowing another reason's sentence.
pub(super) const NOT_ASKED_FOR: &str = "no requirement this document failed asked for this construction, so \
     none was prepared";

/// Why neither construction could be prepared for a document with no readable catalog.
///
/// Unreachable through [`super::convert`], which refuses such a document before stage 1; it exists so that
/// the reason a requirement is refused with is never a reason that is not the actual one.
pub(super) const NO_CATALOG: &str = "this document has no readable catalog, so there is nowhere \
     to state an output intent or a metadata stream";

/// Why an object could not be added to the output.
const NO_SPARE_OBJECT: &str = "this document uses every object number a conversion could give to \
     the stream it has to add";

/// The packets a conversion is in a position to take a property out of.
///
/// ISO 19005-2 section 6.6.2.3.1 requires every property to *use* the schema it names, and
/// `doc/pdf-a-conversion-limits.md` section 3.9 records why removal is the only open route: a
/// corrected value would be content this converter invented, and an extension schema container
/// describing a predefined schema would misrepresent it in the file itself. What is restated
/// instead is only a value already the schema's, spelled another way: an array of one item in the
/// other of the two array forms that differ only in order (ADRs 4610, 6029), a date whose
/// difference from UTC alone is in the other format (ADR 4717), an integer or a truth value
/// outside its type's spelling that names one of the type's values (ADR 6077), and an array of
/// one simple item where the schema defines a simple value, as that item (`doc/questions/A2229`,
/// ADR 6197).
#[derive(Debug)]
pub(super) struct Cleaned {
    /// The packet each metadata stream is to carry in place of the one it holds.
    pub(super) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// Every property removed, for the report, in the order the packets state them.
    pub(super) removed: Vec<MisusedProperty>,
    /// Every property restated as the ordered array of one item its schema defines rather than
    /// removed ([`Rewrite::OneItemArrayOrdered`]), for the report.
    pub(super) restated: Vec<MisusedProperty>,
    /// Every property restated as the unordered array of at most one item its schema defines
    /// rather than removed ([`Rewrite::OneItemArrayUnordered`]), for the report.
    pub(super) unordered: Vec<MisusedProperty>,
    /// Every date restated with its difference from UTC in the format of the rest of its
    /// expression rather than removed ([`Rewrite::DateZoneInOneFormat`]), for the report.
    pub(super) dates: Vec<MisusedProperty>,
    /// Every date written in §7.9.4's grammar, restated as the same instant in ISO 8601 rather
    /// than removed ([`Rewrite::DateFromThePdfGrammar`]), for the report.
    pub(super) pdf_dates: Vec<MisusedProperty>,
    /// Every integer or truth value restated in its type's spelling rather than removed
    /// ([`Rewrite::ValueInItsTypesSpelling`]), for the report.
    pub(super) spellings: Vec<MisusedProperty>,
    /// Every property its schema defines as a simple value, restated from an array of one simple
    /// item as that item rather than removed ([`Rewrite::OneItemArrayAsItsItem`]), for the report.
    pub(super) unwrapped: Vec<MisusedProperty>,
    /// How many streams the requirement failed at carry a fresh packet instead, which states no
    /// property and so none outside its schema.
    pub(super) replaced: usize,
}

impl Cleaned {
    /// Whether every stream the requirement failed at was replaced and none cut, so that the
    /// replacement's decision is the row's (`doc/adr/2676`, as `doc/adr/2442` for the schemas).
    pub(crate) fn only_replaced(&self) -> bool {
        self.packets.is_empty() && self.replaced > 0
    }

    /// Whether every property the requirement failed at was restated and none cut or replaced,
    /// so that the restatement meets the requirement and nothing is lost (ADR 4610).
    pub(crate) fn only_restated(&self) -> bool {
        self.removed.is_empty()
            && self.replaced == 0
            && !(self.restated.is_empty()
                && self.unordered.is_empty()
                && self.dates.is_empty()
                && self.pdf_dates.is_empty()
                && self.spellings.is_empty()
                && self.unwrapped.is_empty())
    }
}

/// What this slice's two constructions need, worked out before any decision is taken.
///
/// Both depend on the *document* rather than on the requirement alone — whether a profile can be
/// shared with one the file already holds, whether the packet a producer wrote can be edited in
/// place — and **a decision that cannot be carried out is a refusal rather than a plan**, which
/// is the rule [`super::version_for`] already answers to. So both are settled here, in stage 2, and the
/// reason each failed is the reason the requirements it would have answered are refused with.
///
/// Nothing is prepared that no failed requirement asked for: a document that already conforms
/// does not have its packet read, which is what keeps `doc/adr/0947`'s first rule true of this
/// slice as well.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent fact of the document, and none a state of another"
)]
pub(super) struct Prepared {
    /// The appearances this conversion constructs, by annotation, as the fonts' survey walks them
    /// (ADR 6629): empty where nothing that reads them was asked.
    pub(super) constructed: BTreeMap<ObjectId, Object>,
    /// The rows ISO 19005 states of TrueType fonts alone that failed only at fonts the refiling
    /// writes as `Type1`, which the retyping ends (`doc/adr/3089`).
    pub(super) ended_by_retyping: BTreeSet<&'static str>,
    /// The requirements this preparation found failing in the file it will write although the
    /// source met them, each with the places: `fonts/font-programs-embedded` where a name was
    /// defined as one of §9.6.2.2's fourteen (`doc/adr/2522`).
    pub(super) raised: Vec<(&'static str, usize)>,
    /// The destination profile written over one this reader does not draw through, or why none
    /// is (`doc/adr/2007`).
    ///
    /// Prepared **before** the intent, which then names the profile written rather than the one
    /// it replaces.
    pub(super) replaced_destination: Result<ReplacedDestination, Because>,
    /// The destination profile whose header is restated as what its own bytes are, or why it is
    /// not (`doc/adr/2021`).
    pub(super) restated_destination: Result<RestatedDestination, Because>,
    /// The output intent to add, or why one cannot be.
    pub(super) intent: Result<Intent, Because>,
    /// The PDF/A output intents stating no destination profile, given the intent's, or why they
    /// are not (`doc/adr/2035`).
    pub(super) supplied_destination: Result<SuppliedDestination, Because>,
    /// The `/DefaultCMYK` to write, or why one cannot be.
    ///
    /// Prepared **after** the intent and **before** the metadata, because the three depend on
    /// each other in that order: the default's alternate space is the profile the intent settled,
    /// and the packet has to carry the `xmpMM:History` entry `doc/questions/A48` makes the
    /// default conditional on.
    pub(super) default_cmyk: Result<DefaultCmyk, Because>,
    /// The `/DefaultRGB` to write, or why one cannot be (`doc/adr/2114`).
    ///
    /// Prepared after the survey, because whether the document draws in `DeviceRGB` at all is
    /// the survey's to say: six of the rows it answers state no family of their own.
    pub(super) default_rgb: Result<super::default_rgb::DefaultRgb, Because>,
    /// The `/DefaultGray` to write beside a CMYK intent this conversion adds, or why one cannot
    /// be (`doc/adr/4066`). Prepared after the survey, which says whether anything is grey.
    pub(super) default_gray: Result<super::default_gray::DefaultGray, Because>,
    /// The images written as the alternate the window drew in their place, and whether paper drew
    /// one otherwise (`doc/adr/4143`, `doc/adr/4187`); `Err` where the row was not asked.
    pub(super) shown_alternates: Result<super::shown_alternates::Shown, Because>,
    /// The `/DefaultCMYK` over the operator's press profile, or why one cannot be
    /// (`doc/adr/2130`).
    ///
    /// Prepared before the `DeviceN` default, which is then not prepared at all: an operator who
    /// named the press has said what the four numbers mean, and the file records one statement
    /// about them rather than two.
    pub(super) supplied_cmyk: Result<super::supplied_cmyk::SuppliedCmyk, Because>,
    /// Whose press the `/DefaultCMYK` would have stated, where only the unauthorised loss
    /// `overprint-mode` kept [`Self::supplied_cmyk`] from being prepared (`doc/adr/6774`).
    pub(super) cmyk_modes_unauthorised: Option<super::supplied_cmyk::Press>,
    /// The metadata stream to write, or why one cannot be.
    pub(super) metadata: Result<Metadata, Because>,
    /// The `/ToUnicode` `CMaps` to write, or why none can be.
    pub(super) to_unicode: Result<DerivedMaps, Because>,
    /// The appearances to construct, or why they cannot be.
    pub(super) appearances: Result<Appearances, Because>,
    /// The packets given a container describing the extension schemas they use, or why not.
    ///
    /// Prepared **last of the four writers over a packet**: ISO 19005-2 section 6.6.2.3.2's
    /// container describes what the packet says once the three editors before it have said their
    /// piece (`doc/adr/1245`).
    pub(super) described: Result<SchemasDescribed, Because>,
    /// The packets whose value types gain a description of every structure field they state, or
    /// why not.
    ///
    /// Prepared **last of the five writers over a packet**, for the container's reason: ISO
    /// 19005-2 section 6.6.2.3.1 is held against the value type the packet states once the four
    /// editors before it have said their piece (`doc/adr/2050`).
    pub(super) fields_described: Result<FieldsDescribed, Because>,
    /// The packets with their container fields respelled, or why they cannot be.
    ///
    /// Prepared **after** the property removal and **before** the metadata, because all three
    /// write the same packets and each has to start from what the one before it left.
    pub(super) respelled: Result<Respelled, Because>,
    /// The catalog's packet with every history entry ISO 19005-4 section 6.7.5 faults removed, or
    /// why it cannot be (ADR 8501). Prepared after the five packet editors and before the
    /// metadata, which appends this conversion's own entries to what it left.
    pub(super) history_cut: Result<HistoryCut, Because>,
    /// The packets replaced outright because this tree cannot read them, or why none are.
    ///
    /// Prepared **before every other writer over a packet**, and the streams it names are
    /// excluded from all of them: ISO 19005-2 section 6.6.2.1's packet is composed afresh where
    /// the producer's will not parse, states more than one `rdf:RDF` element or breaks the data
    /// model, and an edit by span has nothing to write into there.
    pub(super) fresh: Result<Fresh, Because>,
    /// The packets with their unusable properties taken out, or why they cannot be.
    ///
    /// Prepared **before** the metadata, because the catalog's own packet is one of these: the
    /// identification schema is restated into the packet the removal already edited, so that a
    /// document needing both edits gets one packet rather than two writers overwriting each other.
    pub(super) properties: Result<Cleaned, Because>,
    /// The font programs to embed where the file embedded none, or why none can be.
    ///
    /// Prepared **before** the metadata, like the `/DefaultCMYK` and for the same reason:
    /// ISO 19005-2 section 6.6.6's NOTE 1 and ISO 19005-4 section 6.7.5's NOTE name font
    /// substitution outright as a converter action to record in `xmpMM:History`, so a packet
    /// that will not take the entry withdraws the substitution rather than leaving it unrecorded.
    pub(super) substitutes: Result<Substitutes, Because>,
    /// The font programs whose stated advances are to be restated, or why none can be.
    ///
    /// **Not conditional on the packet**, unlike the substitution beside it: restating a
    /// program's advances changes no mark and no appearance, so it is not one of the actions
    /// either part's `xmpMM:History` subclause asks a converter to record.
    pub(super) metrics: Result<Metrics, Because>,
    /// Whether the file already carries the structure tree `/MarkInfo` would be a claim about.
    ///
    /// `Ok(())` where the catalog states a `/StructTreeRoot`, and the reason otherwise.
    /// `doc/pdf-a-conversion-limits.md` section 5.1: the converter will not invent a structure
    /// tree, and writing `/Marked true` over a file that has none would be the same act in one
    /// key — a claim that the file follows §14.8's conventions, made by the converter rather
    /// than demonstrated by the file.
    pub(super) structure: Result<(), Because>,
    /// Every signature the source carries, each verified over the source, and where the
    /// rewrite reaches it.
    ///
    /// **Prepared whenever the source will be rewritten, whether or not a failed requirement
    /// named a signature** — the one preparation not gated on `wanted`, and the reason is
    /// `doc/pdf-a-conversion-limits.md` section 3.6's: a rewrite moves every byte, so it
    /// invalidates every signature whatever requirement asked for it, and a part 4 target has
    /// no row that would notice. A conforming source is copied and never reaches here, so
    /// nothing is walked or hashed for it.
    pub(super) signatures: Signatures,
    /// The requirement whose `preserve` asks the source attached whole, where one does and its
    /// condition holds: the signatures' where their removal is carried out (ADR 9166), the
    /// permissions' where its row failed (ADR 9167). A conversion whose attachments are filed
    /// without the source is refused (`super::convert`), so nothing names a file the output lacks.
    pub(super) source_kept: Option<&'static str>,
    /// What the `xmpMM:History` entry naming each removed permission handler says, where the
    /// permissions' `preserve` names `history` in `record` and the row failed (ADR 9167).
    pub(super) permissions_history: Option<String>,
    /// `doc/pdf-a-mitigations.md` section 13.3's *owed, not optional* preparations.
    ///
    /// One field rather than seven because they are one class of work — see [`Owed`] — and
    /// because a reader of this struct should be able to see which of its parts are the two
    /// constructions this verb was built around and which are the lossless rewrites it grew.
    pub(super) owed: Owed,
    /// Whether the file's history can say that images were set to `/Interpolate false`
    /// (`doc/adr/2498`).
    pub(super) smoothing_recorded: Result<(), Because>,
    /// Whether the file's history can name each halftone whose `HalftoneName` goes
    /// (`doc/adr/2693`).
    pub(super) halftone_names_recorded: Result<(), Because>,
    /// The rewrites of [`named_rewrites::NAMED_HERE`], and the few prepared beside them, whose
    /// entry the file's history names, and
    /// whether it can (ADR 9278). One that stands without its entry is in
    /// [`Self::absent_from_the_history`] instead where the packet takes none.
    pub(super) named_rewrites: (BTreeSet<Rewrite>, Result<(), Because>),
    /// Whether the file's history can name each annotation whose appearance dictionary selected
    /// no stream and is written drawing nothing (ADR 7093).
    pub(super) unselected_recorded: Result<(), Because>,
    /// Whether the file's history can name each graphics state whose overprint mode 1 goes where
    /// that is the loss `overprint-mode` (`doc/adr/2693`).
    pub(super) overprint_modes_recorded: Result<(), Because>,
    /// Whether the file's history can name each run written as the number this reader draws
    /// (`doc/adr/2638`).
    pub(super) as_drawn_recorded: Result<(), Because>,
    /// Whether the file's history can name each Type 3 width written (`doc/adr/2907`).
    pub(super) type3_widths_recorded: Result<(), Because>,
    /// What the file's history says the source's header was, where the source's header stated no
    /// version and the output's states the target's (`doc/adr/2558`): `Ok(None)` where nothing is
    /// recorded, an error where the packet will not take the entry.
    pub(super) header_recorded: Result<Option<String>, Because>,
    /// The streams whose data is brought inside the file, or why none can be.
    ///
    /// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1, answered out of the bytes
    /// the caller resolved ([`ArchivePlan::external_data`]) and, where a stream states the
    /// filter keys without a `/F`, out of the file's own (`doc/adr/1199`).
    pub(super) external_data: Result<super::external::Embedded, Because>,
    /// The out-of-range optional page boundary entries removed, or why none can be.
    ///
    /// ISO 19005-2 section 6.1.13's limit, answered by ISO 32000-2 §7.7.3.3's Table 31 and
    /// §14.11.2.1's defaults (`doc/adr/1210`), and a failing media box's page restated in larger
    /// units under Table 31's `/UserUnit` (`doc/adr/2888`).
    pub(super) boundaries: Result<super::boundaries::Boundaries, Because>,
    /// The objects whose `/ActualText` holds a Private Use character, or why they are not
    /// answered by its removal (ISO 19005-4 section 6.2.10.8, `doc/adr/2889`).
    pub(super) actual_texts: Result<super::actual_text::Removed, Because>,
    /// The streams whose ASCII data stops before its end-of-data marker, written as the bytes
    /// this reader decoded, or why they are not (ISO 19005-2 and ISO 19005-4 section 5.1,
    /// `doc/adr/3462`).
    pub(super) ascii_data: Result<super::ascii_data::Restated, Because>,
    /// Section 5.1's answer over the reader's log of repairs: the streams whose damaged data is
    /// written as the bytes this reader decoded, none where the rewrite alone answers, or the
    /// refusal by name of a repair nothing undoes (ADR 3521, ADR 3522).
    pub(super) base_standard: Result<super::base_standard::Answered, Because>,
    /// The appearances that paint an annotation in the blend mode it states, for a PDF 1.7 reader
    /// (ADR 11613), or why they cannot be written.
    pub(super) blended: Result<super::annotation_blends::Blended, &'static str>,
    /// The streams section 5.1 refuses and nothing here writes: the ones known before any file is
    /// written, and those a file written before this one still held (ADR 11609).
    pub(super) refused_streams: BTreeSet<ObjectId>,
    /// The named resource entries section 6.2.2's exemption withdrew findings at, to be removed,
    /// or `None` where it withdrew none (ADR 3410).
    pub(super) unreferenced: Option<super::unreferenced::Removal>,
    /// The Type 3 glyph procedures written with their fonts' widths, or why they are not (ISO
    /// 19005-4 section 6.2.10.5, `doc/adr/2907`).
    pub(super) type3_widths: Result<super::type3_widths::Restated, Because>,
    /// The content streams written with each inline image's `/I` stated false, or why none are
    /// (`doc/questions/A978`, `doc/adr/3373`).
    pub(super) inline_smoothing: Result<super::inline_smoothing::Unsmoothed, Because>,
    /// The content streams with their inline images' LZW data written as Flate, or why none are
    /// (`super::inline_filters`, `doc/adr/8453`).
    pub(super) inline_filters: Result<super::inline_filters::Reencoded, Because>,
    /// The content streams written with each integer past ISO 19005-2 section 6.1.13's bound as
    /// the real of its value, or why none are (`doc/adr/3533`).
    pub(super) integer_reals: Result<super::integer_reals::Restated, Because>,
    /// The names, strings and numbers past a bound of ISO 19005-2 section 6.1.13 as they are written, and
    /// the bound names as UTF-8 (`super::limits`, ADR 10628).
    pub(super) limits: Result<super::limits::Limits, Because>,
    /// The inks of more than one definition, each definition after the first under a name of its own
    /// (`super::inks`, ADR 10630).
    pub(super) inks: Result<super::inks::Inks, Because>,
    /// Whether the history names what was done to the document before these rewrites began.
    pub(super) written_first: bool,
    /// The Type 3 fonts given a glyph procedure for each code they show and describe no glyph
    /// for, or why they are not (ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1,
    /// `doc/adr/2918`).
    pub(super) type3_glyphs: Result<super::type3_glyphs::Described, Because>,
    /// The content streams whose hexadecimal strings gain the final digit, or why none can.
    ///
    /// ISO 19005-2 section 6.1.6 and ISO 19005-4 section 6.1.5, inside a content stream: the
    /// whole-file rewrite writes every *object's* strings in the even-digit form by construction,
    /// and a string on a page is bytes that cross byte for byte unless this repair writes into
    /// them (`doc/adr/1176`).
    pub(super) hexadecimal: Result<super::hexadecimal::Completed, Because>,
    /// The content streams written with the number this reader draws in place of each run it
    /// salvages, or why none are (`doc/adr/2638`).
    ///
    /// ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2, where the operator the base
    /// standard does not define is a run ISO 32000-2 §7.3.3 spells as no number.
    pub(super) as_drawn: Result<super::as_drawn::Drawn, Because>,
    /// The `/Lang` entries that are not language identifiers, and what each object becomes.
    ///
    /// ISO 19005-2 section 6.7.4, at the catalog, the structure elements and the property lists
    /// the survey's content streams reach. `Err` only where neither site was asked for; a half
    /// that cannot be carried out says so in its own obstacle (`doc/adr/2066`).
    pub(super) languages: Result<super::languages::Restated, Because>,
    /// The entries the action clauses ask each holder to restate, or why none can be.
    ///
    /// ISO 19005-2 sections 6.4.1, 6.5.1 and 6.5.2 and ISO 19005-4 sections 6.4.1, 6.6.1 and
    /// 6.6.3, worked out once over the sites `pdf_archive` walks: three rewrites share one reading
    /// of §12.6's action trees, and computing them apart would walk the same trees three times
    /// (`doc/adr/1175`).
    pub(super) actions: Result<super::actions::Removals, Because>,
    /// Every annotation a target's section 6.3.1 does not admit, or why none can be removed.
    ///
    /// Prepared **before** [`Self::preserved`], because a `preserve` remedy at either subtype site
    /// keeps the normal appearances of exactly these annotations: the population is the removal's
    /// and the pages are composed from it.
    pub(super) forbidden_annotations: Result<ForbiddenAnnotations, Because>,
    /// Every annotation whose stated `/F` section 6.3.2 forbids, or why none can be removed.
    pub(super) hidden_annotations: Result<HiddenAnnotations, Because>,
    /// What the annotations [`Rewrite::AnnotationFlags`] gives a flags entry draw, so that the
    /// report can say the Print bit it writes prints nothing where none of them marks (ADR 4853).
    pub(super) flagless_annotations: FlaglessAnnotations,
    /// The reference `XObject`s whose `Ref` entry a `preserve` removes, or why none can be.
    ///
    /// `Err(NOT_ASKED_FOR)` unless the requirement failed **and** a configuration answered it with
    /// `preserve`: the decision table refuses the site, so nothing but the operator's answer asks
    /// for this (`doc/adr/1285`).
    pub(super) reference_xobjects: Result<super::in_place::ReferenceXObjects, Because>,
    /// The JPEG 2000 images a `preserve` transcodes to `FlateDecode`, or why they cannot be.
    ///
    /// `Err(NOT_ASKED_FOR)` unless the baseline requirement failed and a configuration answered it
    /// with `preserve` (`doc/adr/1400`).
    pub(super) transcodes: Result<super::transcode::Transcodes, Because>,
    /// The `CMap` streams a `preserve` embeds from the published set, or why none can be.
    ///
    /// `Err(NOT_ASKED_FOR)` unless the requirement failed and a configuration answered it with
    /// `source = "shipped-cmaps"` (`doc/adr/1286`).
    pub(super) shipped_cmaps: Result<super::cmaps::ShippedCMaps, Because>,
    /// The appearance dictionaries that lose every key but `/N`, or why none do.
    pub(super) extra_appearance_states: Result<ExtraAppearanceStates, Because>,
    /// The optional content configurations that lose their `/AS`, or why none do.
    pub(super) automatic_states: Result<sites::AutomaticStates, Because>,
    /// Where the interactive form dictionary is, for the two section 6.4 rewrites that edit it.
    pub(super) form: Result<Site, Because>,
    /// The same site, refused where the document says its own pages are generated.
    ///
    /// A second field rather than a second read: the `/XFA` removal is the one of the two whose
    /// answer depends on what kind of form this is, and `doc/adr/1257` is the predicate.
    pub(super) xfa: Result<Site, Because>,
    /// The widget appearances Table 224's condition asks for, or why they cannot be built.
    pub(super) field_appearances: Result<FieldAppearances, Because>,
    /// The embedded files a target's own rule does not admit, or why none can be removed.
    pub(super) embedded_files: Result<sites::EmbeddedFiles, Because>,
    /// Whether the operator asked for those appearances at all (`construct`).
    ///
    /// Carried beside the construction rather than read from the plan again, because it is what
    /// `super::decision::answer_of` routes on: with the appearances built the flag's removal
    /// loses nothing, and without them it loses a field its producer gave no stream.
    pub(super) constructs_field_appearances: bool,
    /// The pages a `preserve` remedy appends, or why none can be.
    ///
    /// `doc/adr/1014`, and the field is `Err(NOT_ASKED_FOR)` for every conversion whose caller
    /// named no `preserve` remedy — which is every conversion until an operator's configuration
    /// says otherwise, so nothing is composed, no font is loaded and no page is measured for a
    /// document that asked for none.
    pub(super) preserved: Result<Composed, Because>,
    /// The forbidden annotations whose marks an appended page was to carry and none could be written
    /// for, each with the zero-based page it is on, and the row that asked (ADRs 9871, 9946). Two
    /// pages that list one annotation hold its marks each.
    pub(super) unplaced_marks: BTreeMap<(ObjectId, usize), &'static str>,
    /// The parent tree's rebuilt keys and entries, or why none can be (`doc/adr/2674`).
    pub(super) parent_tree: Result<super::parent_tree::Rebuilt, Because>,
    /// What became of each embedded file the embedded-file requirements failed at, one entry per
    /// file (`doc/adr/2536`); empty where none failed or the files are derived rather than removed.
    pub(super) attachments: Vec<super::report::AttachmentOutcome>,
    /// What is said of a document that is a folder of files (ADR 11617).
    pub(super) collection: Option<String>,
    /// The producer's own bytes kept as embedded files, or why none can be.
    ///
    /// `doc/adr/1270`, and the field is `Err(NOT_ASKED_FOR)` for every conversion whose caller
    /// named no attaching `preserve` — which is every conversion until an operator's
    /// configuration says otherwise, so nothing is read and no object is numbered for a document
    /// that asked for none.
    pub(super) attached: Result<super::attach::Attached, Because>,
    /// Where ISO 19005-4 Annex A.2's row failed, each Screen or Movie annotation the removal takes
    /// that plays a clip the document holds as an embedded file, which `keep-media = "attach"`
    /// files (ADR 6574); empty where the row did not fail.
    pub(super) held_clips: Vec<ObjectId>,
    /// [`Provenance::decided`]: the requirements whose loss this document's decision took and the
    /// page was asked to list, which [`super::unstated`] reads (ADR 6973).
    pub(super) decided_losses: Vec<(&'static str, super::decision::Losses)>,
    /// What §14.3.3's document information dictionary becomes, or why it cannot move.
    ///
    /// Prepared **after the five writers over a packet and before the packet itself**: what the
    /// packet already states is what decides whether an entry may be written at all (§14.3.4),
    /// and the properties this settles are supplemented into the packet the writer below composes.
    pub(super) information: Result<Information, Because>,
    /// Whether this document's packet took the `xmpMM:History` entries this conversion has to
    /// record.
    ///
    /// **The condition on both configured remedies.** `doc/questions/A55` makes an `xmpMM:History`
    /// record part of the permission to derive at all, and `doc/rfc/0007` section 5b.1 makes the
    /// same demand of a supplied fact — so a document whose packet will not take the entry does not
    /// get the remedy either, exactly as `doc/questions/A48`'s constructions do not. The permission
    /// and its condition are one thing.
    pub(super) recorded_provenance: bool,
    /// The rewrites this conversion makes though the packet took no entry for them, each of which
    /// the report names as absent from the file's own history (ADR 9818).
    pub(super) absent_from_the_history: BTreeSet<Rewrite>,
    /// Whether pages appended from a derived file were licensed by that file's own output intent,
    /// which does not come across, so that the archive's intent licenses them (`doc/adr/2539`) —
    /// or a statement page lists pages not held, which no failed row's intent licenses
    /// (`doc/adr/2596`).
    pub(super) derived_pages_need_an_intent: bool,
}

/// Whether an appearance row admits a toggle written with no mark of its state
/// (`Loss::FieldAppearances`), and an annotation written with none (`Loss::UndrawnAnnotation`), so
/// that one is prepared: the decision asks the row that failed.
fn blank_appearances_admitted(plan: &ArchivePlan) -> BlankGranted {
    let granted = plan.authorised_at_any(&super::decision::APPEARANCE_ROWS);
    BlankGranted {
        toggles: granted.grants(Loss::FieldAppearances),
        undrawn: granted.grants(Loss::UndrawnAnnotation),
    }
}

/// What this conversion has to write into the document's own provenance.
///
/// One argument rather than three, and the three are one question: *what does a reader of this
/// archive need told about how it was made that the file itself should say?* Each is `None` where
/// the conversion did none of that thing.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Provenance<'a> {
    /// The applied departures (`doc/rfc/0007` section 4.7.3).
    pub(super) departure: Option<&'a str>,
    /// The derived artefacts (`doc/questions/A55`).
    pub(super) derived: Option<&'a str>,
    /// The facts the operator supplied (`doc/rfc/0007` section 5b.1).
    pub(super) supplied: Option<&'a str>,
    /// What the source's encryption asserted, where one was removed (`doc/adr/1187`).
    pub(super) protection: Option<&'a str>,
    /// The streams an operator's tool fetched from outside the document (`doc/adr/1209`).
    pub(super) resolved: Option<&'a str>,
    /// The structure this viewer recovered and the file now states (`doc/adr/2502`).
    pub(super) recovered: Option<&'a str>,
    /// The rebuilt structure and the pages the source states and the rebuilt file does not hold,
    /// each where the profile asked for its loss to be stated on the appended page
    /// (`doc/adr/2669`, `doc/adr/2596`).
    pub(super) stated: super::recovered::Stated<'a>,
    /// The losses this document's decisions took at the rows whose loss each document decides and
    /// whose profile asked it stated, each with its requirement: the page is composed after those
    /// decisions and lists them (ADR 6973).
    pub(super) decided: &'a [(&'static str, super::decision::Losses)],
    /// The fonts of the codes those decisions found no character for, which the page names under
    /// their loss (ADR 10224).
    pub(super) unknown: &'a to_unicode::unknown::UnknownByRow,
    /// Whether the document's own packet is replaced because nothing can be written into it: known
    /// only once a first preparation has tried, so the decisions are then taken again with it
    /// (ADR 9854).
    pub(super) packet_takes_no_entry: bool,
    /// The requirements a departure leaves failing, whose repairs are not made (`doc/rfc/0007`
    /// section 4.7).
    pub(super) departed: Option<&'a BTreeSet<&'static str>>,
    /// The failed rows whose site keeps its pages as pictures and that nothing before that step
    /// answered: none in a first preparation, which is what says so (ADR 9870).
    pub(super) pictured: &'a [&'static str],
    /// The streams of the source no filter decodes that a file written before this one still held
    /// (`super::base_standard::undecodable_still_held`), so that nothing but a picture answers them.
    pub(super) still_undecodable: Option<&'a BTreeSet<ObjectId>>,
    /// The annotations those pictures may be drawn with, where neither step before the picture
    /// keeps their marks (ADR 9871).
    pub(super) along: Option<&'a super::fenced::TakenAlong>,
    /// The pictures drawn so far, which every decision of this document shares (ADR 10059).
    pub(super) pictures: Option<&'a fonts::Pictures>,
}

/// The requirements that failed, and the device rows an output intent is prepared as where this
/// conversion writes device colour the input did not use: worked out first, because every
/// preparation after it asks what failed.
struct FailedRows {
    /// The failed rows' identifiers, with the device rows the intent is prepared as.
    failed: BTreeSet<&'static str>,
    /// Whether a page this conversion appends paints device colour only an intent licenses.
    derived_pages_need_an_intent: bool,
}

impl FailedRows {
    /// The input's failed rows, with a device row added for each route below that writes device
    /// colour the input did not use.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        input: &pdf_archive::Report,
        provenance: &Provenance<'_>,
        remedies: &super::remedies::Remedies,
    ) -> Self {
        // A row whose every object the file written whole left out has nothing to prepare (ADR 10691).
        let mut failed: BTreeSet<&'static str> = input
            .failures()
            .filter(|judgement| !judgement.is_left_out())
            .map(|judgement| judgement.id)
            .collect();
        if provenance.packet_takes_no_entry {
            failed.insert(metadata::PACKET_ROW);
        }
        // An unreadable profile's alternate route writes device colour the input did not use, and
        // section 6.2.4.3 of either part licenses it through an output intent: so the intent is
        // prepared as the input's own device rows would have asked for it (`doc/adr/1990`).
        for family in super::icc::Alternates::of(document, plan.target, &failed).families {
            failed.insert(match family {
                DeviceFamily::Gray => DEVICE_GRAY_ROW,
                DeviceFamily::Rgb => DEVICE_RGB_ROWS[0],
                DeviceFamily::Cmyk => DEVICE_CMYK_ROWS[0],
            });
        }
        // The same for a derived file's appended pages: their device colour was licensed by the
        // derived file's own output intent, which does not come across, so the archive's intent
        // is prepared as the colour of that intent's family would ask for it (`doc/adr/2539`).
        // A drawn attachment's pages the same way (`doc/adr/2536`): a converted PDF's colour was
        // licensed by its own intent, and an image's samples are in the family its file states.
        let mut derived_pages_need_an_intent = false;
        let drawn = remedies
            .drawn
            .values()
            .filter_map(|drawn| drawn.as_ref().ok())
            .map(|file| (file.site, &file.families));
        for (site, families) in remedies
            .appended
            .values()
            .map(|file| (file.site, &file.families))
            .chain(drawn)
        {
            if !failed.contains(site) {
                continue;
            }
            derived_pages_need_an_intent |= !families.is_empty();
            for family in families {
                failed.insert(match family {
                    DeviceFamily::Gray => DEVICE_GRAY_ROW,
                    DeviceFamily::Rgb => DEVICE_RGB_ROWS[0],
                    DeviceFamily::Cmyk => DEVICE_CMYK_ROWS[0],
                });
            }
        }
        // And for a statement page listing a rebuilt structure or pages not held, which no failed
        // row composes: its text paints in Table 51's initial `DeviceGray`, so the intent is
        // prepared as a gray row would have asked for it (`doc/adr/2596`, `doc/adr/2669`).
        if !provenance.stated.is_empty() {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for a statement page the font row may compose, the same way: whether it lists
        // anything is known only once the fonts are prepared, below the intent, so the intent is
        // prepared wherever that preparation can photograph a page or embed a face — and written
        // only where a page is appended (`doc/adr/2600`).
        if fonts_may_be_stated(plan, &failed) {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for one the operator row may compose over the runs it writes (`doc/adr/2638`).
        if runs_may_be_stated(plan, &failed) {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for one listing an annotation no page could carry the marks of, or that no reader was
        // shown (ADR 9871).
        if annotations_may_be_stated(plan, &failed) {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for one the Type 3 width row may compose over the widths it writes
        // (`doc/adr/2917`).
        if type3_widths_may_be_stated(plan, &failed) {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for one the information rows may compose over the entries their second step
        // removes, which is known only once the information is prepared, below the intent
        // (`doc/adr/2681`).
        if information_may_be_stated(plan, &failed) {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for one that lists the marks and the files whose pages stand outside the document's structure
        // tree (ADR 11617): whether any do is known once they are composed.
        if plan.authorised.tagging_of_preserved_marks_stated
            && SUBTYPE_REQUIREMENTS
                .iter()
                .chain(&ATTACHMENT_REQUIREMENTS)
                .any(|row| failed.contains(row))
            && super::tagged::describes_its_content(document)
            && !states_an_output_intent(document, document.catalog().ok().as_ref())
        {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        // And for a page a `preserve` row sets a packet's text on, where the source states no intent of its
        // own: that text paints in Table 51's initial `DeviceGray` as the statement's does, and
        // ISO 19005-2 and ISO 19005-4 section 6.2.4.3 license it through an intent of any family
        // (`doc/adr/2676`). A source stating one licenses the page already.
        // The data of a form nobody here lays out is set the same way (ADR 11619).
        if (packets_may_be_preserved(plan, &failed)
            || (failed.contains(super::form_data::ROW)
                && super::form_data::asks_for_a_page(document, plan)))
            && !states_an_output_intent(document, document.catalog().ok().as_ref())
        {
            derived_pages_need_an_intent = true;
            failed.insert(DEVICE_GRAY_ROW);
        }
        Self {
            failed,
            derived_pages_need_an_intent,
        }
    }
}

/// The destination profiles, the output intent and the press a `/DefaultCMYK` states: worked out
/// second, because every colour preparation after them asks which intent this conversion writes
/// and whether it answers the `DeviceCMYK` sentence itself.
struct Destinations<'a> {
    /// [`Prepared::replaced_destination`], prepared before the intent names it.
    replaced_destination: Result<ReplacedDestination, Because>,
    /// [`Prepared::restated_destination`].
    restated_destination: Result<RestatedDestination, Because>,
    /// [`Prepared::intent`].
    intent: Result<Intent, Because>,
    /// [`Prepared::supplied_destination`], which names the intent's profile.
    supplied_destination: Result<SuppliedDestination, Because>,
    /// Whether the intent is a CMYK one, the better of the `DeviceCMYK` sentence's two licences.
    by_intent: bool,
    /// The press a `/DefaultCMYK` states where the operator supplied none.
    assumed_press: (super::supplied_cmyk::Press, &'a [u8]),
    /// Whether the `/DefaultCMYK` over a supplied or assumed press is prepared, which asks the
    /// survey.
    cmyk_by_supply: bool,
}

impl<'a> Destinations<'a> {
    /// Each in the order the next reads it: the replaced destination before the intent that names
    /// it, the intent before the supplied destination and the press that answer to its family.
    fn of(
        plan: &'a ArchivePlan,
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        failed: &BTreeSet<&'static str>,
        spare: &mut Spare,
    ) -> Self {
        let replaced_destination = Self::replaced(plan, document, catalog, failed, spare);
        let restated_destination = Self::restated(document, catalog, failed);
        let intent = Self::intent(
            plan,
            document,
            catalog,
            failed,
            spare,
            &replaced_destination,
        );
        let supplied_destination = Self::supplied(document, catalog, failed, &intent);
        // The `DeviceCMYK` sentence offers two licences and the output intent is the better one,
        // so the default is prepared only where the profile in hand cannot answer the clause —
        // which is `Answer::CmykUnderPartTwo`'s choice, taken here so that the packet knows
        // whether it has an action to record.
        let by_intent = intent
            .as_ref()
            .is_ok_and(|intent| intent.family == DeviceFamily::Cmyk);
        // A press is always in hand, supplied or stood in for (ADR 4065), so the default is
        // asked for wherever the row failed beside an intent of another family (ADR 8878).
        let assumed_press = Self::assumed_press(plan);
        let cmyk_by_supply =
            wanted_by(failed, Rewrite::SuppliedDefaultCmyk) && !by_intent && intent.is_ok();
        Self {
            replaced_destination,
            restated_destination,
            intent,
            supplied_destination,
            by_intent,
            assumed_press,
            cmyk_by_supply,
        }
    }

    /// The destination profile written over one neither part admits.
    fn replaced(
        plan: &ArchivePlan,
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        failed: &BTreeSet<&'static str>,
        spare: &mut Spare,
    ) -> Result<ReplacedDestination, Because> {
        match (
            wanted_by(failed, Rewrite::DestinationProfileReplaced),
            catalog,
        ) {
            (true, Some(catalog)) => replaced_destination(plan, document, catalog, spare),
            (true, None) => Err(Because::NotBuiltYet(NO_CATALOG)),
            (false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        }
    }

    /// The destination profile whose header is restated as what its own bytes are.
    fn restated(
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        failed: &BTreeSet<&'static str>,
    ) -> Result<RestatedDestination, Because> {
        match (
            wanted_by(failed, Rewrite::DestinationProfileRestated),
            catalog,
        ) {
            (true, Some(catalog)) => super::destination::restated(document, catalog),
            (true, None) => Err(Because::NotBuiltYet(NO_CATALOG)),
            (false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        }
    }

    /// The output intent to add, or why one cannot be.
    ///
    /// A PDF/A entry stating no profile is given the profile this conversion's own entry would
    /// name, so the intent is prepared for it as for the entry (`doc/adr/2035`).
    fn intent(
        plan: &ArchivePlan,
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        failed: &BTreeSet<&'static str>,
        spare: &mut Spare,
        replaced_destination: &Result<ReplacedDestination, Because>,
    ) -> Result<Intent, Because> {
        match (
            replaced_destination,
            wanted_by(failed, Rewrite::OutputIntent)
                || wanted_by(failed, Rewrite::DestinationProfileSupplied),
            catalog,
        ) {
            // The intent names the profile every entry already names, and that object is the one
            // this conversion writes: so it is what the report names and what any entry added
            // beside them must name too.
            (Ok(replaced), _, _) => Ok(replaced.intent()),
            (Err(_), true, Some(catalog)) => {
                let catalog = super::lowering::catalog_as_lowered(document, plan.target, catalog);
                prepare_intent(plan, document, &catalog, failed, spare)
            }
            (Err(_), true, None) => Err(Because::NotBuiltYet(NO_CATALOG)),
            // Nothing failed that an output intent answers, so nothing is prepared and the
            // reason is never read: `decide` consults this only for a requirement `wanted`
            // has already found in the table.
            (Err(_), false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        }
    }

    /// The PDF/A output intents stating no destination profile, given the intent's.
    fn supplied(
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        failed: &BTreeSet<&'static str>,
        intent: &Result<Intent, Because>,
    ) -> Result<SuppliedDestination, Because> {
        match (
            wanted_by(failed, Rewrite::DestinationProfileSupplied),
            catalog,
            intent.as_ref(),
        ) {
            (true, Some(catalog), Ok(intent)) => supplied_destination(document, catalog, intent),
            (true, None, _) => Err(Because::NotBuiltYet(NO_CATALOG)),
            (true, Some(_), Err(because)) => Err(because.clone()),
            (false, _, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        }
    }

    /// The press a `/DefaultCMYK` states where the operator supplied none.
    ///
    /// The target's own second licence states no press, so something always stands in for a
    /// supply: the shipped press where the caller authorised the loss `press-assumed`
    /// (`doc/adr/2518`), or the operator's configured press there (`doc/adr/2705`); and
    /// otherwise the profile of this renderer's own assumed inks, which states what the
    /// window drew and is no loss (`doc/adr/2747`). Part 2 asks for the same stand-in: its
    /// `DeviceN` default draws every mark through §10.4.2.5's formula where the source drew
    /// them through the inks, so it is the answer only where no `ICCBased` default can be
    /// written, and then a named loss (`doc/adr/4065`).
    fn assumed_press(plan: &'a ArchivePlan) -> (super::supplied_cmyk::Press, &'a [u8]) {
        match (
            plan.authorised.grants(Loss::PressAssumed),
            plan.press.as_deref(),
        ) {
            (true, Some(configured)) => (super::supplied_cmyk::Press::Configured, configured),
            (true, None) => (super::supplied_cmyk::Press::Assumed, CMYK),
            (false, _) => (super::supplied_cmyk::Press::Inks, ASSUMED_INKS),
        }
    }
}

/// The content survey, and every reason this conversion has to walk the pages for it: worked out
/// third, because the survey is asked for by the destinations' intent and press as by the failed
/// rows, and every preparation after it that reads what a page drew reads this one walk.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate reason to walk that a later preparation reads by name, \
              carried out of the function that decides them; a set would read them back as words \
              no arm is checked against, and they are not a state machine's states"
)]
struct Surveyed {
    /// Whether a page shows a hexadecimal string of an odd number of digits, which
    /// `super::hexadecimal` completes.
    odd_digits: bool,
    /// The part 4 page overrides a `/DefaultRGB` is written for, or why none is.
    rgb_page_contexts: Result<Option<super::default_rgb::PageContexts>, Because>,
    /// Whether a page whose `DeviceCMYK` marks are blended under a non-zero overprint mode is
    /// photographed beside the `ICCBased` default.
    photographs_blended: bool,
    /// Whether the pages of ISO 19005-2 section 6.2.8.1's inline image row are kept as pictures.
    smoothing_pictured: bool,
    /// Whether a run the reader draws as a number is written so.
    runs_drawn: bool,
    /// Whether an operator this reader repaired is written out.
    operators_drawn: bool,
    /// Whether an `ri` operand naming no intent is written as the one drawn.
    intents_drawn: bool,
    /// Whether a `CIDFont` names a `/CIDToGIDMap` this reader refuses.
    refused_maps: bool,
    /// The one walk of every content stream, where anything above asked for it.
    survey: Option<Survey>,
}

impl Surveyed {
    /// Each reason to walk, then the walk where any of them holds.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        (input, pictured): (&pdf_archive::Report, &[&'static str]),
        failed: &BTreeSet<&'static str>,
        intent: &Result<Intent, Because>,
        (cmyk_by_supply, departed): (bool, &BTreeSet<&'static str>),
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // **One survey, for every preparation that asks what the pages actually drew** — the two
        // that read a font's advances and the two that prove a change of encoding moves no mark —
        // because a second walk of every content stream would double a large document's cost.
        // The repair `super::hexadecimal` makes needs the same walk the font rewrites do, so the
        // one survey answers both: a document that fails neither is never walked.
        let odd_digits = super::decision::odd_hexadecimal_digits_on_a_page(input);
        // A non-RGB intent, or a proved part-4 page override, can need `/DefaultRGB`.
        // Ordinary sRGB output with no override still requests no extra content survey
        // (`doc/adr/2114`, `doc/adr/2230`).
        let rgb_page_contexts = match (wanted(Rewrite::DefaultRgb), intent.as_ref()) {
            (true, Ok(intent)) => super::default_rgb::page_contexts(document, plan.target, intent),
            _ => Ok(None),
        };
        let rgb_by_default = wanted(Rewrite::DefaultRgb)
            && intent
                .as_ref()
                .is_ok_and(|intent| intent.family != DeviceFamily::Rgb)
            || matches!(&rgb_page_contexts, Ok(Some(_)));
        // A grey row asks the survey only where the intent is a CMYK one this conversion adds,
        // the one intent that moves a grey the window drew (`doc/adr/4066`).
        let grey_by_default =
            wanted(Rewrite::DefaultGray) && intent.as_ref().is_ok_and(super::default_gray::beside);
        // The pages a row keeps as pictures are found in the survey, so a site that names that
        // step asks for it as a font rewrite does (A694 item 1, ADR 9870).
        let photographs = !pictured.is_empty();
        // A page whose `DeviceCMYK` mark is blended in four components under a non-zero overprint
        // mode is photographed where the `ICCBased` default is written for the rest, at 2b as at
        // part 4: the `DeviceN` default would move that page's window too (ADR 6798), and A694
        // item 1 grants the photograph at both (`super::overprint::blended_pages`, `doc/adr/3358`,
        // ADR 6821). Beside another row's pictures only where those left the `DeviceCMYK` row
        // unanswered (`with_the_pictures_last` then names it): they answer it where they take its
        // page groups (ADR 2804), and a further page this reader does not draw whole would refuse
        // every photograph.
        let blended_row = super::fenced::blended_row(plan.target.part());
        let photographs_blended = cmyk_by_supply
            && (!photographs || pictured.contains(&blended_row))
            && plan.pictures_at(blended_row);
        // Each of the three writes below is asked of the row it answers (ADR 9869). A run the
        // reader draws as a number is found in the content streams the survey reaches, where the
        // operators' row admits writing it so (`doc/adr/2638`). A row the operator's departure
        // leaves failing asks for no write.
        let as_drawn_at = |sites: &[&str]| {
            sites.iter().any(|site| {
                !departed.contains(site) && plan.authorised_at(site).grants(Loss::ContentAsDrawn)
            })
        };
        let runs_drawn = as_drawn_at(&[super::fenced::OPERATORS])
            && input
                .failures()
                .any(|judgement| judgement.id == super::fenced::OPERATORS);
        // So is an operator this reader repaired, written out where the page draws the same
        // without it (`doc/adr/3558`).
        let operators_drawn = as_drawn_at(&[
            pdf_archive::repairs::BASE_STANDARD,
            super::fenced::STRAY_BYTES,
        ]) && super::base_standard::operators_repaired(document, input);
        // And an `ri` operand naming no intent ISO 32000-2 Table 69 lists, written as the one
        // §8.6.5.8 draws, before any photograph is asked for its page (A1176, `doc/adr/3997`).
        let intents_drawn = as_drawn_at(&[super::fenced::RENDERING_INTENT_OPERATOR])
            && input
                .failures()
                .any(|judgement| judgement.id == super::fenced::RENDERING_INTENT_OPERATOR);
        // A `CIDFont` whose `/CIDToGIDMap` names something other than `Identity` is written by the
        // substitution as the nothing the window drew, from the codes its pages show (ADR 7382).
        let refused_maps =
            wanted(Rewrite::CidToGidIdentity) && sites::names_a_refused_map(document, input);
        let survey = (SURVEYED.iter().any(|rewrite| wanted(*rewrite))
            || refused_maps
            || odd_digits
            || runs_drawn
            || operators_drawn
            || super::base_standard::integers_repaired(document, input)
            || intents_drawn
            || rgb_by_default
            || grey_by_default
            || cmyk_by_supply
            || photographs
            || photographs_blended)
            .then(|| Survey::of(document));
        Self {
            odd_digits,
            rgb_page_contexts,
            photographs_blended,
            smoothing_pictured: pictured.contains(&super::inline_smoothing::SITE),
            runs_drawn,
            operators_drawn,
            intents_drawn,
            refused_maps,
            survey,
        }
    }
}

/// The names this conversion defines for a page's resources, and the font row a definition raises:
/// worked out fourth, from the survey, for the reason `Prepared::of` states where it asks.
struct Definitions {
    /// The resource dictionaries written onto pages that state or inherit none.
    page_resources: Result<PageResources, Because>,
    /// The copies of a form's resources a page reaching it is given.
    form_resources: Result<ReaderResources, Because>,
    /// The colours of the forms that state no resources, where the streams were surveyed.
    page_colours: Option<PageColours>,
    /// The names the resources row defines.
    defined_resources: Result<ReaderResources, Because>,
    /// The fonts this reader draws from its own faces that the definitions name.
    standard_fonts: BTreeMap<Vec<u8>, ObjectId>,
    /// The rows this conversion raises, each with the number of sites it raises it at.
    raised: Vec<(&'static str, usize)>,
    /// The failed rows, with the raised ones.
    failed: BTreeSet<&'static str>,
}

impl Definitions {
    /// The page resources, then the forms' copies they hold, then the names defined; and the font
    /// row raised where a definition names one of this reader's faces.
    fn of(
        document: &Document,
        input: &pdf_archive::Report,
        survey: Option<&Survey>,
        failed: BTreeSet<&'static str>,
        spare: &mut Spare,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(&failed, rewrite);
        let page_resources = asked(
            wanted(Rewrite::PageResources)
                || !sites::resources_absent(document).is_empty()
                || !sites::boxes_substituted(document).is_empty(),
            || sites::page_resources(document, input, survey),
        );
        let form_resources = asked(wanted(Rewrite::PageResources), || {
            let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
            reader_resources::assign(document, survey, spare, page_resources.as_ref().ok())
        });
        let page_colours = survey
            .filter(|_| {
                [
                    Rewrite::DefaultGray,
                    Rewrite::DefaultRgb,
                    Rewrite::DefaultCmyk,
                    Rewrite::SuppliedDefaultCmyk,
                    Rewrite::DestinationProfileReplaced,
                ]
                .into_iter()
                .any(wanted)
            })
            .map(|survey| PageColours::of(document, survey, spare, form_resources.as_ref().ok()));
        let defined_resources = asked(wanted(Rewrite::EmptyResourceDefined), || {
            let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
            reader_resources::supply(document, survey, spare, form_resources.as_ref().ok())
        });
        let standard_fonts: BTreeMap<Vec<u8>, ObjectId> = defined_resources
            .as_ref()
            .ok()
            .zip(survey)
            .map_or_default(|(defined, survey)| defined.rendered_standard_fonts(survey));
        let raised: Vec<(&'static str, usize)> = if standard_fonts.is_empty()
            || failed.contains(fonts::EMBEDDED_PROGRAMS)
            || !input.judgements.iter().any(|judgement| {
                judgement.id == fonts::EMBEDDED_PROGRAMS && judgement.outcome == Outcome::Met
            }) {
            Vec::new()
        } else {
            vec![(fonts::EMBEDDED_PROGRAMS, standard_fonts.len())]
        };
        let failed = if raised.is_empty() {
            failed
        } else {
            let mut raising = failed;
            raising.extend(raised.iter().map(|(id, _)| *id));
            raising
        };
        Self {
            page_resources,
            form_resources,
            page_colours,
            defined_resources,
            standard_fonts,
            raised,
            failed,
        }
    }
}

/// The colour-space defaults the intent leaves to be written, each over the survey: worked out after
/// the stream repairs, which say whether a page is photographed beside a default.
struct ColourDefaults {
    /// [`Prepared::supplied_cmyk`].
    supplied_cmyk: Result<super::supplied_cmyk::SuppliedCmyk, Because>,
    /// [`Prepared::cmyk_modes_unauthorised`].
    cmyk_modes_unauthorised: Option<super::supplied_cmyk::Press>,
    /// [`Prepared::default_cmyk`], prepared only where the supplied one is not.
    default_cmyk: Result<DefaultCmyk, Because>,
    /// [`Prepared::shown_alternates`].
    shown_alternates: Result<super::shown_alternates::Shown, Because>,
    /// [`Prepared::default_gray`].
    default_gray: Result<super::default_gray::DefaultGray, Because>,
    /// [`Prepared::default_rgb`].
    default_rgb: Result<super::default_rgb::DefaultRgb, Because>,
}

impl ColourDefaults {
    /// The `/DefaultCMYK` over a press first, the formula's only where that one is not, then the
    /// alternates shown, the grey and the RGB defaults.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        failed: &BTreeSet<&'static str>,
        destinations: &Destinations<'_>,
        surveyed: &Surveyed,
        spare: &mut Spare,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // Each default is written into every page's own resources, a copy of what the page
        // inherits where it states none, so what the copies come to refuses each of them.
        let copies = if [
            Rewrite::SuppliedDefaultCmyk,
            Rewrite::DefaultCmyk,
            Rewrite::DefaultGray,
            Rewrite::DefaultRgb,
        ]
        .into_iter()
        .any(wanted)
        {
            sites::inherited_copies_fit(document)
        } else {
            Ok(())
        };
        let intent = copies.as_ref().and(destinations.intent.as_ref());
        let (supplied_cmyk, cmyk_modes_unauthorised) =
            match (wanted(Rewrite::SuppliedDefaultCmyk), intent) {
                (true, Ok(intent)) => match super::supplied_cmyk::prepare(
                    document,
                    intent,
                    plan.profile.as_deref(),
                    destinations.assumed_press,
                    surveyed.survey.as_ref(),
                    super::supplied_cmyk::Reach {
                        zero_modes: plan
                            .authorised_at(super::overprint::SITE)
                            .grants(Loss::OverprintMode),
                        photographed: surveyed.photographs_blended,
                    },
                    spare,
                ) {
                    Ok(supplied) => (Ok(supplied), None),
                    Err(not) => (Err(not.because), not.unauthorised),
                },
                (true, Err(because)) => (Err(because.clone()), None),
                (false, _) => (Err(Because::NotBuiltYet(NOT_ASKED_FOR)), None),
            };
        let default_cmyk = match (
            wanted(Rewrite::DefaultCmyk) && !destinations.by_intent && supplied_cmyk.is_err(),
            intent,
        ) {
            (true, Ok(intent)) => {
                prepare_default_cmyk(document, intent, surveyed.survey.as_ref(), spare)
            }
            (true, Err(because)) => Err(because.clone()),
            (false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        };
        let shown_alternates = if wanted(Rewrite::ImageAlternatesAndOpi) {
            Ok(super::shown_alternates::prepare(document))
        } else {
            Err(Because::NotBuiltYet(NOT_ASKED_FOR))
        };
        let default_gray = match (wanted(Rewrite::DefaultGray), intent) {
            (true, Ok(intent)) => {
                super::default_gray::prepare(document, intent, surveyed.survey.as_ref(), spare)
            }
            (true, Err(because)) => Err(because.clone()),
            (false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        };
        let default_rgb = match (wanted(Rewrite::DefaultRgb), intent) {
            (true, Ok(intent)) => super::default_rgb::prepare(
                document,
                intent,
                surveyed.survey.as_ref(),
                &surveyed.rgb_page_contexts,
                plan.target,
                spare,
            ),
            (true, Err(because)) => Err(because.clone()),
            (false, _) => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
        };
        Self {
            supplied_cmyk,
            cmyk_modes_unauthorised,
            default_cmyk,
            shown_alternates,
            default_gray,
            default_rgb,
        }
    }
}

/// The repairs written into content streams, each made of what the ones before it left
/// (`super::content_edits`, whose order this keeps): worked out before the colour defaults.
struct StreamRepairs {
    /// The hexadecimal strings of an odd number of digits completed.
    hexadecimal: Result<super::hexadecimal::Completed, Because>,
    /// The language entries restated.
    languages: Result<super::languages::Restated, Because>,
    /// The runs, operators and rendering intents written as this reader drew them.
    as_drawn: Result<super::as_drawn::Drawn, Because>,
    /// The inline images' `/I` written false.
    inline_smoothing: Result<super::inline_smoothing::Unsmoothed, Because>,
    /// The inline images' LZW data written as Flate.
    inline_filters: Result<super::inline_filters::Reencoded, Because>,
    /// Whether the profile grants the loss `type3-width-as-drawn`.
    type3_granted: bool,
    /// The Type 3 glyph widths restated, written only where [`Self::type3_granted`].
    type3_widths: Result<super::type3_widths::Restated, Because>,
    /// The streams as these repairs leave them, for the repairs made once the photographs are
    /// known ([`SettledRepairs`]).
    edits: ContentEdits,
}

impl StreamRepairs {
    /// Each repair in `super::content_edits`' order, reading what the ones before it left.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        remedies: &super::remedies::Remedies,
        (input, failed): (&pdf_archive::Report, &BTreeSet<&'static str>),
        surveyed: &Surveyed,
        spare: &mut Spare,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        let survey = surveyed.survey.as_ref();
        let mut edits = ContentEdits::default();
        let hexadecimal = asked(surveyed.odd_digits, || {
            super::hexadecimal::complete(document, survey)
        });
        if let Ok(completed) = &hexadecimal {
            edits.take(&completed.at);
        }
        // The value written is the operator's where a `supply` answered the site, and §14.9.2.2's
        // empty identifier otherwise (`doc/adr/2066`).
        let marked_languages = wanted(Rewrite::MarkedLanguagesRestated);
        let languages = asked(
            wanted(Rewrite::CatalogLanguageRestated) || marked_languages,
            || {
                let tag = |site: &str| remedies.languages.get(site).map_or("", String::as_str);
                Ok(super::languages::restate(
                    document,
                    survey,
                    &edits,
                    super::languages::Values {
                        catalog: tag(super::languages::CATALOG_SITE),
                        marked: tag(super::languages::MARKED_SITE),
                    },
                ))
            },
        );
        // Only where its row failed: the catalog's row alone writes no stream.
        if let Ok(restated) = &languages
            && marked_languages
        {
            edits.take(&restated.streams);
        }
        let operators = surveyed.operators_drawn || surveyed.intents_drawn;
        let as_drawn = asked(surveyed.runs_drawn || operators, || {
            super::as_drawn::write(document, survey, &edits, operators)
        });
        if let Ok(drawn) = &as_drawn {
            edits.take(&drawn.at);
        }
        // Written before any page is kept as a picture for its row, because it keeps the page's text
        // (ADR 9855). A site that names the picture and not `image-smoothing` has the picture for
        // its answer; one that names neither is told the loss.
        let inline_smoothing = asked(
            wanted(Rewrite::InlineInterpolationOff)
                && (!surveyed.smoothing_pictured
                    || plan
                        .authorised_at(super::inline_smoothing::SITE)
                        .grants(Loss::ImageSmoothing)),
            || super::inline_smoothing::write(document, survey, &edits),
        );
        if let Ok(unsmoothed) = &inline_smoothing {
            edits.take(&unsmoothed.at);
        }
        // Every LZW image, wherever another names a filter with no Flate form: only that one's
        // page is the fence's (ADRs 8453, 9855).
        let inline_filters = asked(wanted(Rewrite::InlineFlateInsteadOfLzw), || {
            super::inline_filters::write(document, input, survey, &edits)
        });
        if let Ok(reencoded) = &inline_filters {
            edits.take(&reencoded.at);
        }
        // Prepared wherever the row failed, so that a profile that does not grant the loss is told
        // which loss it is; written, recorded and kept from the photograph only where it does.
        let type3_granted = plan
            .authorised_at(super::config::STATED_TYPE3_WIDTHS)
            .grants(Loss::Type3WidthAsDrawn);
        let type3_widths = asked(wanted(Rewrite::Type3WidthRestated), || {
            let restated = super::type3_widths::restate(document, survey, &edits, spare)?;
            Ok(if type3_granted {
                restated
            } else {
                restated.unwritten()
            })
        });
        if let Ok(restated) = &type3_widths {
            edits.take(&restated.at);
        }
        Self {
            hexadecimal,
            languages,
            as_drawn,
            inline_smoothing,
            inline_filters,
            type3_granted,
            type3_widths,
            edits,
        }
    }

    /// What these repairs wrote, for the photographs to leave its pages alone.
    fn written<'a>(
        &'a self,
        unreferenced: Option<&'a super::unreferenced::Removal>,
    ) -> super::fenced::Written<'a> {
        super::fenced::Written {
            drawn: self.as_drawn.as_ref().ok(),
            type3_restated: self.type3_granted
                && self
                    .type3_widths
                    .as_ref()
                    .is_ok_and(super::type3_widths::Restated::writes_anything),
            inline_smoothing: self.inline_smoothing.as_ref().ok(),
            inline_filters: self.inline_filters.as_ref().ok(),
            unreferenced,
            limits: None,
            inks: None,
        }
    }

    /// Leaves out every stream the photographs take off their pages: it is no content stream of
    /// the output, so no repair is written there and neither the report nor the file's history
    /// names one (`doc/adr/2640`, ADR 9855).
    fn leaving_out(self, taken_off: &BTreeSet<ObjectId>) -> Self {
        let mut edits = self.edits;
        edits.leave_out(taken_off);
        Self {
            hexadecimal: self.hexadecimal.map(|done| done.leaving_out(taken_off)),
            languages: self.languages.map(|done| done.leaving_out(taken_off)),
            as_drawn: self.as_drawn.map(|done| done.leaving_out(taken_off)),
            inline_smoothing: self
                .inline_smoothing
                .map(|done| done.leaving_out(taken_off)),
            inline_filters: self.inline_filters.map(|done| done.leaving_out(taken_off)),
            type3_granted: self.type3_granted,
            type3_widths: self.type3_widths.map(|done| done.leaving_out(taken_off)),
            edits,
        }
    }
}

/// The edits made to the document's XMP packets, each in what the one before it left: worked out
/// before the appended pages, whose history entry the packet carries, and the pages read what the
/// removal found.
struct PacketEdits {
    /// The packets composed afresh where this tree cannot read the one the file holds.
    fresh: Result<Fresh, Because>,
    /// The packet headers and framing restated.
    headers: Result<Headers, Because>,
    /// The properties outside their schema removed.
    properties: Result<Cleaned, Because>,
    /// The extension schemas' prefixes respelled.
    respelled: Result<Respelled, Because>,
    /// The names of the properties removed, for the recorded action.
    removals: String,
    /// The names of the containers discarded, for theirs.
    discards: String,
    /// The extension schemas described.
    described: Result<SchemasDescribed, Because>,
    /// The structure fields described.
    fields_described: Result<FieldsDescribed, Because>,
}

impl PacketEdits {
    /// The replacement, the framing, then the four editors in the order each reads the last.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        input: &pdf_archive::Report,
        failed: &BTreeSet<&'static str>,
        remedies: &super::remedies::Remedies,
        takes_no_entry: bool,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // **The replacement comes before every editor**, because a stream it replaces has no
        // producer bytes left for one to write into: ISO 19005-2 section 6.6.2.1's packet is
        // composed afresh where this tree cannot read the one the file holds, and the three
        // editors below skip those streams rather than editing bytes nothing will write. A packet
        // whose one fault is a NUL as its header's `begin` value is passed over instead, and the
        // framing below carries it respelled (ADR 6429).
        let fresh = asked(wanted(Rewrite::FreshMetadataPacket), || {
            prepare_fresh_packets(document, catalog, failed, takes_no_entry)
        });
        // ISO 19005-2 section 6.6.2.1's header attributes are cut before the two writers that
        // rewrite the RDF this header wraps, on the bytes the file holds rather than theirs, and
        // the character data ISO 16684-1 section 7.2 admits nowhere goes in the same pass, as does
        // ISO 19005-4 section 6.7.2.1's restatement in UTF-8, and the header's `begin` respelled
        // where the replacement passed a packet over for it: all four leave every property as it
        // was, so the writers after them read the same RDF.
        let framing = Framing {
            headers: wanted(Rewrite::PacketHeaderAttributes),
            strays: wanted(Rewrite::StrayCharacterDataRemoved),
            encodings: wanted(Rewrite::PacketRestatedInUtf8),
        };
        let begins = fresh
            .as_ref()
            .is_ok_and(|fresh| !fresh.respelled.is_empty());
        let headers = asked(
            framing.headers || framing.strays || framing.encodings || begins,
            || prepare_headers(document, input, fresh.as_ref().ok(), framing),
        );
        // Section 6.6.2.3.1's removals precede the restate — the catalog's packet is one they edit.
        let properties = asked(wanted(Rewrite::PropertyOutsideItsSchema), || {
            prepare_properties(document, input, headers.as_ref().ok(), fresh.as_ref().ok())
        });
        // Section 6.6.2.3.3's prefixes move in what the removal left: the catalog's packet is one
        // both writers may edit, and a writer starting from the producer's original would undo
        // the one before it.
        let respelled = asked(wanted(Rewrite::ExtensionSchemaSpellings), || {
            prepare_respellings(
                document,
                input,
                headers.as_ref().ok(),
                properties.as_ref().ok(),
                fresh.as_ref().ok(),
            )
        });
        let removals = properties
            .as_ref()
            .map_or_default(|cleaned| names_removed(&cleaned.removed));
        // A discarded container is its own recorded action, because its reason is section
        // 6.6.2.3.3's and not the misused property's.
        let discards = respelled
            .as_ref()
            .map_or_default(|respelled| names_discarded(&respelled.removed));
        // Section 6.6.2.3.2's container is written last of the four editors, into what the three
        // before it left: a schema described from a packet the removal has already cut is
        // described from what that packet now says.
        let described = asked(wanted(Rewrite::ExtensionSchemaDescribed), || {
            prepare_schema_descriptions(
                document,
                catalog,
                &schema_packets(document, input, SCHEMAS_REQUIREMENT),
                plan.preservations.iter().any(|preservation| {
                    preservation.site == SCHEMAS_REQUIREMENT && preservation.discard_undeterminable
                }),
                Edited {
                    fresh: fresh.as_ref().ok(),
                    headers: headers.as_ref().ok(),
                    cleaned: properties.as_ref().ok(),
                    respelled: respelled.as_ref().ok(),
                    described: None,
                    fields: None,
                    history: None,
                },
            )
        });
        // Section 6.6.2.3.1's undescribed structure fields are described last of the five editors,
        // in what the four before it left: the value type a field is added to is the one the
        // packet states once every other edit is in it (`doc/adr/2050`).
        let fields_described = asked(wanted(Rewrite::ExtensionFieldDescribed), || {
            prepare_field_descriptions(
                document,
                catalog,
                &schema_packets(document, input, FIELDS_SITE),
                Edited {
                    fresh: fresh.as_ref().ok(),
                    headers: headers.as_ref().ok(),
                    cleaned: properties.as_ref().ok(),
                    respelled: respelled.as_ref().ok(),
                    described: described.as_ref().ok(),
                    fields: None,
                    history: None,
                },
                &remedies.field_descriptions,
            )
        });
        Self {
            fresh,
            headers,
            properties,
            respelled,
            removals,
            discards,
            described,
            fields_described,
        }
    }
}

/// The preparations that read the annotations the section 6.3 rows are about, and what reads
/// their removal: none takes an object number from [`Spare`], so they are worked out together
/// before the shipped character maps and the transcodes, which do, and no number moves.
struct AnnotationReads {
    /// The annotations the two section 6.3.1 rows remove.
    forbidden_annotations: Result<ForbiddenAnnotations, Because>,
    /// The annotations the section 6.3.2 and 6.3.3 losses remove.
    hidden_annotations: Result<HiddenAnnotations, Because>,
    /// Whether the annotations with no `/F` may be marked.
    flagless_annotations: FlaglessAnnotations,
    /// The appearance states beyond the one a dictionary selects.
    extra_appearance_states: Result<ExtraAppearanceStates, Because>,
    /// The states an appearance names automatically.
    automatic_states: Result<sites::AutomaticStates, Because>,
    /// The embedded files, less those the removal takes off the page.
    embedded_files: Result<sites::EmbeddedFiles, Because>,
    /// Whether the removal's marks are relocated though nobody asked (ADR 6149).
    relocated_by_default: bool,
    /// The annotations whose clip the document holds and the removal would take with them.
    held_clips: Vec<ObjectId>,
}

impl AnnotationReads {
    /// The removals, each over its own requirement's population, then what reads them.
    fn of(
        plan: &ArchivePlan,
        document: &Document,
        input: &pdf_archive::Report,
        failed: &BTreeSet<&'static str>,
        remedies: &super::remedies::Remedies,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // The annotations the two section 6.3.1 rows are about, worked out before the pages are
        // composed: a `preserve` remedy at either site keeps these annotations' normal
        // appearances, so the removal's population is what the composition is built from.
        let forbidden_annotations = asked(wanted(Rewrite::ForbiddenAnnotationRemoved), || {
            prepare_forbidden_annotations(document, plan.target)
        });
        // The three section 6.3.2 and 6.3.3 losses, each over the population its own requirement
        // reported, so that none of them can act on an annotation that requirement passed.
        let hidden_annotations = asked(
            wanted(Rewrite::HiddenAnnotationRemoved)
                || (plan.annotation_flags.is_some() && wanted(Rewrite::AnnotationFlags)),
            || prepare_hidden_annotations(document, plan.target, plan.annotation_flags),
        );
        let flagless_annotations = if wanted(Rewrite::AnnotationFlags) {
            flagless_annotations(document, plan.target.part() == pdf_archive::Part::Four)
        } else {
            FlaglessAnnotations::MayMark
        };
        let extra_appearance_states = asked(wanted(Rewrite::ExtraAppearanceStatesRemoved), || {
            prepare_extra_appearance_states(document, plan.target)
        });
        let automatic_states = asked(wanted(Rewrite::AutomaticStatesRemoved), || {
            sites::automatic_states(document)
        });
        // **Read before the pages are composed and after the annotations' removal**: an
        // attachment the plan appends as pages is one of these files, and a file attachment
        // annotation section 6.3.1 takes off the page no longer reaches its file (`doc/adr/2536`).
        let as_pages = ATTACHMENT_REQUIREMENTS.into_iter().any(|site| {
            failed.contains(site)
                && (plan
                    .preservations
                    .iter()
                    .any(|preservation| preservation.site == site && preservation.by_page)
                    || appends_derived_pages(remedies, site))
        });
        let embedded_files = asked(wanted(Rewrite::EmbeddedFileRemoved), || {
            sites::embedded_files(
                document,
                input,
                forbidden_annotations
                    .as_ref()
                    .ok()
                    .map(|removals| &removals.at),
                as_pages,
                &remedies.attached.files,
            )
        });
        // ADR 6149: the removal's marks are relocated though nobody asked, where all they gave a
        // reader was their appearance.
        let relocated_by_default = super::relocated_by_default::applies(
            plan,
            document,
            forbidden_annotations.as_ref().ok(),
        );
        // ISO 19005-4 Annex A.2's row, where it failed: the annotations whose clip the document
        // holds and the removal would take with them, which the row's refusal names (ADR 6574).
        let held_clips = if failed.contains(super::FOUR_F_EMBEDDED_FILES) {
            annotations_and_attachments::held_clips(document, forbidden_annotations.as_ref().ok())
        } else {
            Vec::new()
        };
        Self {
            forbidden_annotations,
            hidden_annotations,
            flagless_annotations,
            extra_appearance_states,
            automatic_states,
            embedded_files,
            relocated_by_default,
            held_clips,
        }
    }
}

/// What the phases after the survey read of the conversion and the document, borrowed once.
struct Reads<'a> {
    /// The conversion the operator asked for.
    plan: &'a ArchivePlan,
    /// The document converted.
    document: &'a Document,
    /// The validator's report on it.
    input: &'a pdf_archive::Report,
    /// The rows it failed.
    failed: &'a BTreeSet<&'static str>,
    /// The one walk of its content, where a reason to walk asked for it.
    survey: Option<&'a Survey>,
}

/// The losses named in the packet's history before the packet is written, each a condition of
/// its rewrite, and the three stream preparations whose entries they are: none takes an object
/// number from [`Spare`], so they are worked out together and no number moves.
struct NamedLosses {
    /// The transfer functions section 6.2.5 removes.
    transfers: Result<super::transfer::TransferFunctions, Because>,
    /// Their entry: each function other than the identity.
    transfer_history: Option<String>,
    /// The images, inline or not, written with interpolation off.
    smoothing_history: Option<String>,
    /// The halftones whose name is removed.
    halftone_name_history: Option<String>,
    /// The annotations written drawing the nothing their appearance dictionary selected.
    unselected_history: Option<String>,
    /// The `hidden-on-hover` annotations kept with `ToggleNoView` clear.
    hover_history: Option<String>,
    /// The `hidden-on-screen` annotations kept with `NoView` clear.
    on_screen_history: Option<String>,
    /// The overprint modes restated over `DeviceCMYK` marks.
    overprint_mode_history: Option<String>,
    /// The states the supplied `/DefaultCMYK` needs set to 0.
    default_overprint_history: Option<String>,
    /// The runs written as numbers.
    as_drawn_history: Option<String>,
    /// The Type 3 widths written.
    type3_history: Option<String>,
    /// The streams no reader decodes.
    undecodable: Result<super::undecodable::Undecodable, Because>,
    /// Their entry.
    undecodable_history: Option<String>,
    /// The streams whose ASCII data stops before its marker.
    ascii_data: Result<super::ascii_data::Restated, Because>,
    /// Their entry.
    ascii_data_history: Option<String>,
}

impl NamedLosses {
    /// Each entry from the preparation it names, in the order the history lists them.
    fn of(
        reads: &Reads<'_>,
        hidden_annotations: Option<&HiddenAnnotations>,
        supplied_cmyk: Option<&super::supplied_cmyk::SuppliedCmyk>,
        inline_smoothing: Option<&super::inline_smoothing::Unsmoothed>,
        as_drawn: Option<&super::as_drawn::Drawn>,
        type3_widths: Option<&super::type3_widths::Restated>,
    ) -> Self {
        let &Reads {
            plan,
            document,
            input,
            failed,
            survey,
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // ISO 19005-2 section 6.2.5's transfer functions, prepared before the packet: a function
        // other than the identity is written into its `xmpMM:History` before it goes, and the
        // record is a condition of the removal (`doc/adr/1964`).
        let transfers = asked(wanted(Rewrite::IdentityTransferFunctionRemoved), || {
            super::transfer::removal_as_asked(plan, document, input)
        });
        let transfer_history = transfers
            .as_ref()
            .ok()
            .and_then(super::transfer::TransferFunctions::history);
        // The images set to `/Interpolate false` are named in the same history, and the entry is a
        // condition of the rewrite, withdrawn below where the packet will not take it (ADRs 2498,
        // 1964).
        // An inline image's `/I` written false is the same loss and the same entry's second half
        // (`doc/questions/A978`).
        let inline_smoothing_history = inline_smoothing
            .filter(|unsmoothed| unsmoothed.entries() > 0)
            .map(|unsmoothed| super::inline_smoothing::history(unsmoothed, input));
        let smoothing_history = match (
            wanted(Rewrite::InterpolationOff)
                .then(|| super::smoothing::history(input))
                .flatten(),
            inline_smoothing_history,
        ) {
            (Some(images), Some(inline)) => Some(format!("{images}; {inline}")),
            (images, inline) => images.or(inline),
        };
        // The two press statements the archive cannot carry, a halftone's name and overprint mode
        // 1 over the DeviceCMYK marks it governed, are named in the same history with where each
        // was stated, a condition of the rewrite as smoothing's entry is of its own
        // (`doc/adr/2693`).
        let halftone_name_history = wanted(Rewrite::HalftoneNameRemoved)
            .then(|| super::halftones::name_history(document, input))
            .flatten();
        // The annotations written drawing the nothing their appearance dictionary selected are
        // named in the same history, the loss `unselected-appearance` (ADR 7093).
        let unselected_history = wanted(Rewrite::NormalAppearanceFromState)
            .then(|| sites::unselected_history(document, input))
            .flatten();
        // The annotations of the `hidden-on-hover` shape kept with `ToggleNoView` clear are named in
        // the same history, the loss that shape's answer takes (ADR 8677), and those of the
        // `hidden-on-screen` shape kept with `NoView` clear beside them (ADR 9848).
        let flags_citation = input
            .failures()
            .find(|judgement| judgement.id == super::in_place::PRINTABLE_AND_VISIBLE)
            .map_or("", |judgement| judgement.citation.as_str());
        let hover_history = hidden_annotations
            .and_then(|hidden| super::in_place::hover_history(&hidden.hover, flags_citation));
        let on_screen_history = hidden_annotations.and_then(|hidden| {
            super::in_place::on_screen_history(&hidden.on_screen, flags_citation)
        });
        // The table answers the overprint site with the restatement and the decision turns it into
        // the loss where a DeviceCMYK mark was governed, so the site is asked for by the first.
        let overprint_mode_history = survey
            .filter(|_| wanted(Rewrite::OverprintModeRestated))
            .and_then(|survey| super::overprint::zeroed_history(document, survey, input));
        // The states the `/DefaultCMYK` needs set to 0 are named the same way, in an entry of their
        // own; the default is already a condition of the record, so the entry goes with it
        // (`doc/adr/2749`).
        let default_overprint_history = supplied_cmyk.and_then(|supplied| {
            super::overprint::default_history(&supplied.modes, plan.target.part())
        });
        // Each run written as a number is named in the same history, a condition of the rewrite
        // as smoothing's entry is of its own (`doc/adr/2638`).
        let as_drawn_history = as_drawn.map(|drawn| {
            let citation = input
                .failures()
                .find(|judgement| judgement.id == super::fenced::OPERATORS)
                .map_or("", |judgement| judgement.citation.as_str());
            super::as_drawn::history(drawn, citation)
        });
        // Each Type 3 width written is named in the same history, the operand the producer wrote
        // kept there (`doc/adr/2907`).
        let type3_history = type3_widths
            .filter(|restated| restated.writes_anything())
            .map(|restated| {
                let citation = input
                    .failures()
                    .find(|judgement| judgement.id == super::type3_widths::SITE)
                    .map_or("", |judgement| judgement.citation.as_str());
                restated.history(citation)
            });
        // The streams no reader decodes, each named in the same history before it is written
        // absent, a condition of the rewrite as smoothing's entry is of its own (`doc/adr/2689`).
        let undecodable = asked(wanted(Rewrite::FilterNamesSpelledOut), || {
            super::undecodable::survey(document, input)
        });
        let undecodable_history = undecodable
            .as_ref()
            .ok()
            .and_then(super::undecodable::Undecodable::history);
        // The streams whose ASCII data stops before its marker, each named in the same history
        // before it is written as the bytes decoded, a condition of the rewrite as the streams no
        // reader decodes are of theirs (`doc/adr/3494`).
        let ascii_data = asked(wanted(Rewrite::AsciiDataAsDecoded), || {
            super::ascii_data::restate(document, input)
        });
        let ascii_data_history = ascii_data
            .as_ref()
            .ok()
            .and_then(super::ascii_data::Restated::history);
        Self {
            transfers,
            transfer_history,
            smoothing_history,
            halftone_name_history,
            unselected_history,
            hover_history,
            on_screen_history,
            overprint_mode_history,
            default_overprint_history,
            as_drawn_history,
            type3_history,
            undecodable,
            undecodable_history,
            ascii_data,
            ascii_data_history,
        }
    }
}

/// The two answers settled once the photographs are known — section 5.1's damaged data written
/// as decoded, and section 6.1.13's values written as reals — each kept off a stream another
/// repair writes: neither takes an object number from [`Spare`].
struct SettledRepairs {
    /// The values written as reals.
    integer_reals: Result<super::integer_reals::Restated, Because>,
    /// The streams written as decoded from their damaged data.
    base_standard: Result<super::base_standard::Answered, Because>,
    /// Their entry in the packet's history.
    damaged_data_history: Option<String>,
}

impl SettledRepairs {
    /// The damaged data answered, the reals walked and settled in the streams as every other
    /// repair left them (`edits`), then the answer settled.
    fn of(
        reads: &Reads<'_>,
        base_standard: Result<super::base_standard::Answered, Because>,
        held: &dyn Fn(ObjectId) -> bool,
        (photographed, taken_off): (&BTreeSet<ObjectId>, &BTreeSet<ObjectId>),
        (as_drawn, limits): (
            Option<&super::as_drawn::Drawn>,
            Option<&super::limits::Limits>,
        ),
        mut edits: ContentEdits,
        resources_defined: bool,
    ) -> Self {
        let &Reads {
            document,
            input,
            failed,
            survey,
            ..
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // Its repairs inside content are answered where a photograph or the run rewrite writes
        // the content again, and refused by name elsewhere; a damaged stream only photographed
        // pages named is not written (ADR 3521).
        // The values section 6.1.13 bounds inside a content stream, written as reals once the
        // photographs are known: a stream a photograph takes off its page is not this repair's to
        // write, and its values are not the output's (`doc/adr/3533`). Last, so that a damaged
        // stream's values are read as the bytes the output carries (`super::content_edits`).
        if let Ok(answered) = &base_standard {
            edits.take_the_unwritten(&answered.at);
        }
        let integer_reals_refused =
            Because::NotThisTarget(super::decision::LIMITS_IN_A_CONTENT_STREAM);
        let asked_for = wanted(Rewrite::IntegerWrittenAsReal);
        let renamed = limits.is_some_and(super::limits::Limits::renames);
        // At a part that bounds no value, section 5.1 asks for the integers it needed a repair to
        // read (ADR 11612).
        let read_past_64_bits =
            !(asked_for || renamed) && super::base_standard::integers_repaired(document, input);
        let bound = if read_past_64_bits {
            super::integer_reals::Bound::TheReaders
        } else {
            super::integer_reals::Bound::TheParts
        };
        let integer_reals = asked(asked_for || renamed || read_past_64_bits, || {
            let refused = integer_reals_refused.clone();
            super::integer_reals::walk(document, survey, &edits, (bound, limits), refused)?
                .asked_for(asked_for || read_past_64_bits)
                .settle(
                    document,
                    (taken_off, photographed),
                    &edits,
                    integer_reals_refused,
                )
        });
        // The blend-mode rows restate every `/BM` the validator found undefined, the bare name
        // this reader logs a repair at among them (`doc/adr/3643`); the output's own check holds
        // the rewrite to having reached each.
        let blend_modes_restated = wanted(Rewrite::BlendModeNormal)
            && sites::blend_modes(document, input).is_ok_and(|sites| sites.bare);
        let base_standard = super::base_standard::settled(
            base_standard,
            document,
            (
                as_drawn,
                integer_reals.as_ref().ok(),
                resources_defined,
                blend_modes_restated,
            ),
            (photographed, taken_off),
            held,
        );
        let damaged_data_history = base_standard
            .as_ref()
            .ok()
            .and_then(super::base_standard::Answered::history);
        Self {
            integer_reals,
            base_standard,
            damaged_data_history,
        }
    }
}

/// The two edits of the one dictionary §12.7.3 puts `/NeedAppearances` and `/XFA` in, and the
/// reference `XObject`s an operator's `preserve` keeps: reads of the document alone, none of which
/// takes an object number from [`Spare`].
struct FormReads {
    /// The reference `XObject`s kept, where the requirement failed and the plan preserves it.
    reference_xobjects: Result<super::in_place::ReferenceXObjects, Because>,
    /// The interactive form whose `/NeedAppearances` is cleared.
    form: Result<Site, Because>,
    /// The interactive form whose `/XFA` is removed.
    xfa: Result<Site, Because>,
}

impl FormReads {
    /// The reference `XObject`s, then the form read once for each of its two keys.
    fn of(reads: &Reads<'_>) -> Self {
        let &Reads {
            plan,
            document,
            failed,
            ..
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        let reference_xobjects = asked(
            failed.contains(super::in_place::NO_REFERENCE_XOBJECTS)
                && plan.preservations.iter().any(|preservation| {
                    preservation.site == super::in_place::NO_REFERENCE_XOBJECTS
                }),
            || super::in_place::prepare_reference_xobjects(document, plan.target),
        );
        // ISO 19005-2 section 6.4.1 and 6.4.2, and ISO 19005-4's same two: both edit the one
        // dictionary §12.7.3 puts `/NeedAppearances` and `/XFA` in, so the site is read once.
        let form = asked(wanted(Rewrite::NeedAppearancesCleared), || {
            sites::interactive_form(document)
        });
        let xfa = asked(wanted(Rewrite::XfaRemoved), || {
            // `doc/adr/1257`: a form whose own document says its pages are regenerated is the
            // dynamic case, where the AcroForm is not the form and removing the key leaves a
            // document nothing will build the pages of. `dynamic` is the operator's word for it.
            if sites::xfa_form_is_dynamic(document) && !plan.forms.remove_dynamic_xfa {
                return Err(Because::Declined(DYNAMIC_XFA_DECLINED));
            }
            if super::form_data::asks_for_a_page(document, plan)
                && super::form_data::for_a_page(document, plan).is_none()
            {
                return Err(Because::NotBuiltYet(super::form_data::NO_DATA));
            }
            sites::interactive_form(document)
        });
        Self {
            reference_xobjects,
            form,
            xfa,
        }
    }
}

/// The catalog's packet with its incomplete history entries cut, the information rows read
/// against the packet as that cut leaves it, and the parent tree rebuilt: none takes an object
/// number from [`Spare`], and the preserved pages read all three.
struct HistoryReads {
    /// The incomplete history entries cut.
    history_cut: Result<HistoryCut, Because>,
    /// What the cut records in the history, empty where nothing was cut.
    history_cut_recorded: String,
    /// The information dictionary's entries moved into the packet.
    information: Result<Information, Because>,
    /// The entries the information rows' `append-statement` removed, which the statement page
    /// lists.
    stated_information: Vec<RemovedInformation>,
    /// The parent tree rebuilt.
    parent_tree: Result<super::parent_tree::Rebuilt, Because>,
}

impl HistoryReads {
    /// The cut from the packets as the editors before it left them (`packets`, with no history
    /// yet), the information rows from the packet the cut leaves, then the parent tree.
    fn of(
        reads: &Reads<'_>,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        packets: Edited<'_>,
        removed_annotations: &BTreeSet<ObjectId>,
    ) -> Self {
        let &Reads {
            plan,
            document,
            failed,
            ..
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        // ISO 19005-4 section 6.7.5's incomplete history entries come out of the catalog's packet
        // last of the editors, from what the five before it left, and before this conversion's own
        // entries are appended, so the positions cut are the producer's (ADR 8501).
        let history_cut = asked(wanted(Rewrite::HistoryEntryRemoved), || {
            history_entries::prepare(document, catalog, packets)
        });
        let history_cut_recorded = history_cut.as_ref().map_or_default(HistoryCut::history);
        let edited = Edited {
            history: history_cut.as_ref().ok(),
            ..packets
        };
        // ISO 19005-4 section 6.1.3's two rows, read against the packet as the writers above
        // left it: §14.3.4 permits an addition only into a silence, so what the packet
        // already says has to be the packet this conversion is actually going to write. Before
        // the preserved pages, because the statement page lists each entry the rows' second step
        // removed (`doc/adr/2681`).
        let information = asked(wanted(Rewrite::InformationMovedIntoThePacket), || {
            prepare_information(
                document,
                catalog,
                document_packet(document, catalog, edited).as_deref(),
                // The operator's answers for a key Table 349 names nothing for and for a value
                // not of its key's form. A site the configuration says nothing about carries the
                // first, which loses nothing (`doc/questions/A2257`, ADR 6533), and states `stop`
                // for the second and for a value the packet cannot carry as stated, which refuses
                // either by name, as the extension schema container reads `undeterminable`.
                plan.preservations
                    .iter()
                    .find(|preservation| {
                        INFORMATION_REQUIREMENTS.contains(&preservation.site.as_str())
                    })
                    .map_or(
                        (
                            super::config::Unmapped::Carry,
                            false,
                            NotCarried::Refused,
                            false,
                        ),
                        |preservation| {
                            (
                                preservation.unmapped,
                                preservation.unreadable == super::config::Kind::Discard,
                                not_carried(plan, failed),
                                preservation.disagreeing == super::config::Kind::Discard,
                            )
                        },
                    ),
            )
        });
        // The entries the information rows' `append-statement` removed, which the statement page
        // lists (`doc/adr/2681`); an entry merely dropped is the report's alone.
        let stated_information: Vec<RemovedInformation> =
            information.as_ref().map_or_default(|moved| {
                moved
                    .entries
                    .iter()
                    .filter_map(|entry| entry.removed.clone())
                    .collect()
            });
        // Read before any page is composed, because an appended page's parent tree key comes after
        // every key the rebuild hands out (`doc/adr/2674`).
        let parent_tree = asked(wanted(Rewrite::ParentTreeRebuilt), || {
            super::parent_tree::Rebuilt::of(document, removed_annotations)
        });
        Self {
            history_cut,
            history_cut_recorded,
            information,
            stated_information,
            parent_tree,
        }
    }
}

/// The two font restatements each named in the packet's history — the identity `CIDToGIDMap`
/// and the font maps as read — neither of which takes an object number from [`Spare`].
struct FontRestatements {
    /// The fonts whose `/CIDToGIDMap` is written `/Identity`.
    cid_to_gid: Result<sites::CidToGidSites, Because>,
    /// Their entry in the packet's history.
    cid_to_gid_history: Option<String>,
    /// The font maps restated as this reader read them.
    font_maps: Result<super::font_maps::Restated, Because>,
    /// Their entry in the packet's history.
    font_maps_history: Option<String>,
}

impl FontRestatements {
    /// Both restatements with their entries, after the substitution (`substitutes`), which writes
    /// the fonts stating a name other than `Identity` as the nothing the window drew (ADR 7382).
    fn of(reads: &Reads<'_>, substitutes: &Result<Substitutes, Because>) -> Self {
        let &Reads {
            plan,
            document,
            input,
            failed,
            ..
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        let cid_to_gid = asked(wanted(Rewrite::CidToGidIdentity), || {
            sites::cid_to_gid_maps(
                document,
                input,
                plan.target,
                substitutes.as_ref().map(|written| &written.refused_maps),
            )
        });
        let cid_to_gid_history = cid_to_gid
            .as_ref()
            .ok()
            .and_then(sites::CidToGidSites::history);
        let font_maps = asked(wanted(Rewrite::FontMapsAsRead), || {
            super::font_maps::restated(document)
        });
        let font_maps_history = font_maps
            .as_ref()
            .ok()
            .and_then(super::font_maps::Restated::history);
        Self {
            cid_to_gid,
            cid_to_gid_history,
            font_maps,
            font_maps_history,
        }
    }
}

/// Four reads none of which takes an object number from [`Spare`] — the structure tree's fence,
/// §12.6's action trees, the streams whose data is kept outside the file, and the `/ActualText`
/// entries removed — made before the pages are composed, which ask what the actions' removal took.
struct NumberlessReads {
    /// The structure tree's fence: the converter does not invent one.
    structure: Result<(), Because>,
    /// The actions the action rows remove.
    actions: Result<super::actions::Removals, Because>,
    /// The external streams embedded.
    external_data: Result<super::external::Embedded, Because>,
    /// The `/ActualText` entries removed.
    actual_texts: Result<super::actual_text::Removed, Because>,
}

impl NumberlessReads {
    /// The four reads, the actions after the annotations the subtype rows remove
    /// (`forbidden_annotations`), the external data out of what the caller resolved
    /// (`remedies`) and what the plan names.
    fn of(
        reads: &Reads<'_>,
        catalog: Option<&pdf_syntax::object::Dictionary>,
        remedies: &super::remedies::Remedies,
        forbidden_annotations: &Result<ForbiddenAnnotations, Because>,
    ) -> Self {
        let &Reads {
            plan,
            document,
            input,
            failed,
            ..
        } = reads;
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        let structure = structure_tree(wanted(Rewrite::MarkInfo), document, catalog);
        // One reading of §12.6's action trees for the three rewrites the action clauses ask for,
        // and the rules in force are the ones *this document failed*: a rule the file already
        // meets asks for nothing, which is `doc/adr/0947`'s second rule read over a population.
        let actions = asked(
            [
                Rewrite::ForbiddenActionRemoved,
                Rewrite::AdditionalActionsRemoved,
                Rewrite::WidgetActionEntryRemoved,
            ]
            .into_iter()
            .any(wanted),
            || {
                // The annotations the subtype rows remove take their action trees with them
                // (ADR 2568), so the walk reads that removal first.
                let removed = forbidden_annotations
                    .as_ref()
                    .map_or_default(|forbidden| forbidden.at.clone());
                super::actions::prepare(document, plan.target, failed, &removed)
            },
        );
        // The streams whose data the source keeps outside the file, answered out of what the
        // caller resolved and, for a stream stating the filter keys without a `/F`, out of the
        // file's own bytes (`doc/adr/1199`).
        // **The bytes are the same whoever fetched them** — `doc/adr/1199`'s seam, reached from
        // both sides: `--resolve-external-data` puts what this program's own rule permits in the
        // plan, and a configured `preserve` with a tool puts what the operator's program
        // returned here (`doc/adr/1209`). The plan wins a collision, because a caller who named
        // bytes for an object said so outright.
        let resolved: BTreeMap<ObjectId, std::sync::Arc<[u8]>> = remedies
            .external
            .iter()
            .map(|(at, bytes)| (*at, std::sync::Arc::clone(bytes)))
            .chain(
                plan.external_data
                    .iter()
                    .map(|(at, bytes)| (*at, std::sync::Arc::clone(bytes))),
            )
            .collect();
        let external_data = asked(wanted(Rewrite::ExternalDataEmbedded), || {
            super::external::embed(document, input, &resolved)
        });
        let actual_texts = asked(wanted(Rewrite::ActualTextRemoved), || {
            super::actual_text::removal(document, input)
        });
        Self {
            structure,
            actions,
            external_data,
            actual_texts,
        }
    }
}

impl Prepared {
    /// The fonts whose written maps leave a shown code without its character, by what wrote each.
    pub(super) fn unknown_characters(&self) -> to_unicode::unknown::UnknownByRow {
        to_unicode::unknown::UnknownByRow {
            by_their_maps: self.to_unicode.as_ref().map_or_else(
                |_| Vec::new(),
                |maps| maps.unknown.values().cloned().collect(),
            ),
            beside_an_encoding: self.owed.standard_encodings.as_ref().map_or_else(
                |_| Vec::new(),
                |given| given.unknown.values().cloned().collect(),
            ),
            beside_a_face: self.substitutes.as_ref().map_or_else(
                |_| Vec::new(),
                |faces| faces.unknown.iter().map(|(_, lost)| lost.clone()).collect(),
            ),
            beside_type1_names: self.owed.font_files.as_ref().map_or_else(
                |_| Vec::new(),
                |refiled| refiled.unknown.values().cloned().collect(),
            ),
        }
    }

    /// Whether an annotation of the `hidden-on-screen` shape was not kept because this document's
    /// packet will not take the entry naming it (ADR 9848).
    pub(super) fn hidden_on_screen_unrecorded(&self) -> bool {
        matches!(
            &self.hidden_annotations,
            Err(Because::NotBuiltYet(why)) if *why == NO_PLACE_TO_RECORD_HIDDEN_ON_SCREEN
        )
    }

    /// Whether an associated file states a `/Subtype` that is no media type, which the rewrite
    /// writes over (ADR 11589).
    pub(super) fn media_type_replaced(&self) -> bool {
        self.owed.media_types.as_ref().is_ok_and(|sites| sites.bare)
    }

    /// Whether a `/BM` the blend-mode rows restate is a bare name the standard does not define,
    /// the loss `content-as-drawn` (`doc/adr/3643`).
    pub(super) fn bare_blend_modes(&self) -> bool {
        self.owed.blend_modes.as_ref().is_ok_and(|sites| sites.bare)
    }

    /// Whether the names the resources row defines include a colour space, a pattern or a
    /// shading, written as what this reader drew for it, at the loss `content-as-drawn` (ADR 8733,
    /// ADR 8773).
    pub(super) fn defined_as_drawn(&self) -> bool {
        self.owed
            .defined_resources
            .as_ref()
            .is_ok_and(|defined| defined.defined_as_drawn)
    }

    /// Whether the widths the fonts row writes include this viewer's layout of a font outside
    /// §9.6.2.2's fourteen that stated none, the loss `layout-from-this-viewer` (ADR 2898).
    pub(super) fn widths_from_this_viewer(&self) -> bool {
        self.owed
            .font_widths
            .as_ref()
            .is_ok_and(super::font_widths::WidthArrays::lays_out_by_this_viewer)
    }

    /// Whether every place `requirement`'s repair wrote was in a content stream a photograph took
    /// off its page, so that no stream is left for the repair and the photograph is the answer
    /// (`StreamRepairs::leaving_out`, ADR 9855).
    pub(super) fn only_on_photographed_pages(&self, requirement: &str) -> bool {
        match requirement {
            super::decision::ODD_HEXADECIMAL_DIGITS => self
                .hexadecimal
                .as_ref()
                .is_ok_and(super::hexadecimal::Completed::only_on_photographed_pages),
            super::languages::MARKED_SITE => self
                .languages
                .as_ref()
                .is_ok_and(|restated| restated.only_on_photographed_pages),
            super::fenced::OPERATORS
            | super::fenced::STRAY_BYTES
            | super::fenced::RENDERING_INTENT_OPERATOR => self
                .as_drawn
                .as_ref()
                .is_ok_and(super::as_drawn::Drawn::only_on_photographed_pages),
            super::inline_smoothing::SITE => self
                .inline_smoothing
                .as_ref()
                .is_ok_and(super::inline_smoothing::Unsmoothed::only_on_photographed_pages),
            super::inline_filters::SITE => self
                .inline_filters
                .as_ref()
                .is_ok_and(super::inline_filters::Reencoded::only_on_photographed_pages),
            super::type3_widths::SITE => self
                .type3_widths
                .as_ref()
                .is_ok_and(super::type3_widths::Restated::only_on_photographed_pages),
            _ => false,
        }
    }

    /// `photographs`' losses with those of the repairs that keep a page's text and wrote the pages
    /// no photograph took, at a row whose other pages a photograph answers: the row costs both
    /// (`doc/adr/2638`, ADR 9855). One the row does not admit was written for another row, which
    /// states it (ADR 9869).
    pub(super) fn losses_beside_photographs(
        &self,
        requirement: &str,
        photographs: super::Losses,
        admitted: super::Authorisations,
    ) -> super::Losses {
        let drawn = self
            .as_drawn
            .as_ref()
            .is_ok_and(|drawn| !drawn.at.is_empty())
            && [
                super::fenced::OPERATORS,
                super::fenced::STRAY_BYTES,
                super::fenced::RENDERING_INTENT_OPERATOR,
                pdf_archive::repairs::BASE_STANDARD,
            ]
            .contains(&requirement);
        let unsmoothed = requirement == super::inline_smoothing::SITE
            && self
                .inline_smoothing
                .as_ref()
                .is_ok_and(|unsmoothed| !unsmoothed.at.is_empty());
        [
            (drawn, Loss::ContentAsDrawn),
            (unsmoothed, Loss::ImageSmoothing),
        ]
        .into_iter()
        .filter_map(|(taken, loss)| (taken && admitted.grants(loss)).then_some(loss))
        .fold(photographs, super::Losses::with)
    }

    /// The streams written absent under `undecodable-stream`, where the filter row's preparation
    /// ran and found any (`doc/adr/2689`).
    pub(super) fn undecodable(&self) -> Option<&super::undecodable::Undecodable> {
        self.owed
            .filter_names
            .as_ref()
            .ok()
            .filter(|found| !found.streams.is_empty())
    }

    /// Works out what can be built for this document, and only what a failed requirement asks for.
    #[expect(
        clippy::too_many_lines,
        reason = "this orchestrates every preparation the verb has — each a distinct fact about \
                  the document worked out once, in the dependency order the comments state — and \
                  splitting it would hide that order behind a call rather than reveal it"
    )]
    pub(super) fn of(
        plan: &ArchivePlan,
        document: &Document,
        source: &Document,
        input: &pdf_archive::Report,
        omit_identification: bool,
        provenance: &Provenance<'_>,
        remedies: &super::remedies::Remedies,
    ) -> Self {
        // Read first: the statement page lists what each signature stated where the profile's
        // `record` asks for it there, and a page listing it is one an output intent is prepared
        // for; the packet's history names the same signatures further down (ADR 9134).
        let signatures = signatures_if_rewritten(document, source, input);
        // The page names the attached original only where the attachment is asked and the removal
        // carried out; a conversion whose attachment then fails is refused, so the page never
        // names a file the output does not hold (ADR 9166).
        let source_attached = !signatures_recorded(plan, &signatures, |preservation| {
            preservation.attaches_the_source
        })
        .is_empty();
        let stated = super::recovered::Stated {
            signatures: signatures_recorded(plan, &signatures, |preservation| {
                preservation.keeps_the_claim
            }),
            signed_original: source_attached.then_some(super::attach::SIGNED_ORIGINAL_NAME),
            ..provenance.stated
        };
        let FailedRows {
            failed,
            derived_pages_need_an_intent,
        } = FailedRows::of(
            plan,
            document,
            input,
            &Provenance {
                stated,
                ..*provenance
            },
            remedies,
        );
        let none_departed = BTreeSet::new();
        let departed = provenance.departed.unwrap_or(&none_departed);
        let mut spare = Spare::of(document);
        let catalog = document.catalog().ok();
        let destinations = Destinations::of(plan, document, catalog.as_ref(), &failed, &mut spare);
        let surveyed = Surveyed::of(
            plan,
            document,
            (input, provenance.pictured),
            &failed,
            &destinations.intent,
            (destinations.cmyk_by_supply, departed),
        );
        // An operator's `winner` leaves one definition of each ink, and nothing to tell apart.
        let inks = asked(
            wanted_by(&failed, Rewrite::InkRenamed) && remedies.separations.is_empty(),
            || super::inks::Inks::of(document, plan),
        );
        // Before the photographs, because a page whose values past a bound are written needs none.
        let limits = asked(
            wanted_by(&failed, Rewrite::WithinTheLimits)
                || failed.contains(super::integer_reals::ROW),
            || {
                super::limits::Limits::of(
                    document,
                    &failed,
                    surveyed.survey.as_ref(),
                    plan,
                    &mut spare,
                )
            },
        );
        // **The definitions are worked out before the fonts**, because a name this reader draws
        // from its own faces is defined as a font the embedding route then has to embed
        // (`doc/adr/2522`). `fonts/font-programs-embedded` did not fail in the source, which
        // defined no such font; it fails in the file this conversion writes, so it is raised here
        // as a failed requirement of the source would have been, and the output is held to it
        // afterwards like any other (the same rule as the device rows above, `doc/adr/1990`).
        // Before the forms' resources: a page given the dictionary it inherits holds that copy's
        // `XObject` table, which is where a form it reaches is given its own copy (`doc/adr/8381`).
        let Definitions {
            page_resources,
            form_resources,
            page_colours,
            defined_resources,
            standard_fonts,
            raised,
            failed,
        } = Definitions::of(
            document,
            input,
            surveyed.survey.as_ref(),
            failed,
            &mut spare,
        );
        // The source's packet meets its row, and the fresh one written for want of a place for an
        // entry is decided as that row's failure is (ADR 9854).
        let mut raised = raised;
        if provenance.packet_takes_no_entry
            && input.judgements.iter().any(|judgement| {
                judgement.id == metadata::PACKET_ROW && judgement.outcome == Outcome::Met
            })
        {
            raised.push((metadata::PACKET_ROW, 1));
        }
        let wanted = |rewrite: Rewrite| wanted_by(&failed, rewrite);
        // A row the operator's departure leaves failing is no rewrite's to answer, so its repair is
        // not made: a later repair of the same stream would carry it into the output (ADR 9855).
        let not_departed: BTreeSet<&'static str> = failed.difference(departed).copied().collect();
        let repairs = StreamRepairs::of(
            plan,
            document,
            remedies,
            (input, &not_departed),
            &surveyed,
            &mut spare,
        );
        let ColourDefaults {
            supplied_cmyk,
            cmyk_modes_unauthorised,
            default_cmyk,
            shown_alternates,
            default_gray,
            default_rgb,
        } = ColourDefaults::of(
            plan,
            document,
            &failed,
            &destinations,
            &surveyed,
            &mut spare,
        );
        let Destinations {
            replaced_destination,
            restated_destination,
            intent,
            supplied_destination,
            ..
        } = destinations;
        let Surveyed {
            refused_maps,
            survey,
            ..
        } = surveyed;
        // Whether a colour moves is what the pages drew, read once the survey is in hand.
        let mut replaced_destination = replaced_destination;
        if let Ok(replaced) = &mut replaced_destination
            && let Some(rejected) = &mut replaced.rejected
        {
            rejected.settle(
                document,
                survey.as_ref(),
                (
                    plan.target,
                    plan.authorised_at_any(&super::rejected_destination::ROWS),
                ),
                (
                    sites::inherited_copies_fit(document).is_ok(),
                    super::attach::is_dated(document, plan.source_modified),
                ),
            );
        }
        let reads = Reads {
            plan,
            document,
            input,
            failed: &failed,
            survey: survey.as_ref(),
        };
        // The procedures a Type 3 font's undescribed codes are given: no stream is edited, so no
        // stream repair is in its way, and a font another Type 3 rewrite also writes is
        // [`Prepared::obstacle`]'s to refuse (`super::type3_glyphs`).
        let type3_glyphs = asked(wanted(Rewrite::Type3GlyphDescribed), || {
            super::type3_glyphs::describe(document, input, survey.as_ref(), &mut spare)
        });
        let PacketEdits {
            fresh,
            headers,
            properties,
            respelled,
            removals,
            discards,
            described,
            fields_described,
        } = PacketEdits::of(
            plan,
            document,
            catalog.as_ref(),
            input,
            &failed,
            remedies,
            provenance.packet_takes_no_entry,
        );
        // **The appended pages, composed before the packet** and for the packet's sake: the
        // history entry naming them is a condition of the permission (`doc/adr/1014` section 5),
        // and an entry cannot be written for pages nobody has worked out yet. What they carry is
        // the producer's own packets — the bytes the removal above is about to edit — so this is
        // prepared after `properties` and reads what it found.
        let AnnotationReads {
            forbidden_annotations,
            hidden_annotations,
            flagless_annotations,
            extra_appearance_states,
            automatic_states,
            embedded_files,
            relocated_by_default,
            held_clips,
        } = AnnotationReads::of(plan, document, input, &failed, remedies);
        // `doc/adr/1286`: the table refuses the site, so only an operator's `preserve` asks for
        // this, and the streams take object numbers from the same spare range as every addition.
        let shipped_cmaps = asked(
            failed.contains(super::cmaps::SITE)
                && plan
                    .preservations
                    .iter()
                    .any(|preservation| preservation.site == super::cmaps::SITE),
            || super::cmaps::prepare(document, plan.target, &mut spare),
        );
        // ADR 1412: the four JPEG 2000 sites one transcode answers, each where it failed and
        // the plan preserves it.
        let transcode_sites: Vec<&str> = super::transcode::SITES
            .into_iter()
            .filter(|site| {
                failed.contains(site)
                    && plan
                        .preservations
                        .iter()
                        .any(|preservation| preservation.site == *site)
            })
            .collect();
        let transcodes = asked(!transcode_sites.is_empty(), || {
            super::transcode::prepare(document, input, &mut spare, &transcode_sites)
        });
        let FormReads {
            reference_xobjects,
            form,
            mut xfa,
        } = FormReads::of(&reads);
        // **The appearances this conversion constructs are content the fonts are prepared for**:
        // a value laid out in a `/DR` font is shown by that font in the written file, so the
        // survey the fonts are prepared from walks them as their annotations' normal appearances
        // (ADR 6629). A second walk, and only where something will be constructed and a reader
        // of the fonts' survey or of the `ToUnicode` derivation's is asked; the survey every other
        // rewrite reads stays the source's.
        // The redrawing of fonts, which may follow a conversion granted it, reads them too: what a
        // value shows in a font is held by the font written from its outlines (ADR 10004).
        let redrawing = plan.authorised.grants(Loss::ProgramRedrawn);
        let constructed = if survey.is_some() || wanted(Rewrite::ToUnicode) || redrawing {
            constructed_ahead(
                document,
                plan.target,
                wanted(Rewrite::AppearanceDictionary).then(|| {
                    (
                        forbidden_annotations.as_ref().ok(),
                        blank_appearances_admitted(plan),
                    )
                }),
                wanted(Rewrite::NeedAppearancesCleared) && plan.forms.construct_appearances,
                (&spare, plan.lgc_pack.as_ref()),
            )
        } else {
            BTreeMap::new()
        };
        let fonts_survey = survey
            .as_ref()
            .filter(|_| !constructed.is_empty())
            .map(|_| Survey::with_appearances(document, &constructed));
        // Before the fonts, whose names a font only these entries reached no longer has to hold
        // (ADR 8437).
        // The streams section 5.1's answer writes as the bytes decoded from their damaged data,
        // each named in the same history before it is written, as the ASCII restatement's are (ADR
        // 3522). Before the pictures, whose pages are chosen by the streams it refuses.
        let base_standard = asked(wanted(Rewrite::DamagedDataAsDecoded), || {
            let mut answered = super::base_standard::answer(document, input, plan.target)?;
            if let Some(held) = provenance.still_undecodable {
                answered.refuse_undecodable(held);
            }
            Ok(answered)
        });
        let mut refused_streams = provenance.still_undecodable.cloned().unwrap_or_default();
        if let Ok(answered) = &base_standard {
            refused_streams.extend(answered.refused_streams());
        }
        let mut unreferenced =
            super::unreferenced::removal(document, input, plan.target, &refused_streams);
        // Before the preserved pages, because the statement page lists the pages the fonts'
        // preparation photographed and the faces it embedded with a loss (`doc/adr/2600`).
        let PreparedFonts {
            substitutes,
            metrics,
            left_out,
            recorded: font_history,
        } = prepare_fonts(
            (
                plan,
                &failed,
                KeptAsPictures {
                    rows: provenance.pictured,
                    along: provenance.along,
                    refused: &refused_streams,
                    drawn: provenance.pictures,
                },
            ),
            document,
            &mut spare,
            wanted(Rewrite::SubstituteFontProgram) || refused_maps,
            metric_directions(&failed),
            (
                fonts_survey.as_ref().or(survey.as_ref()),
                input,
                super::fenced::Written {
                    limits: limits.as_ref().ok(),
                    inks: inks.as_ref().ok(),
                    ..repairs.written(unreferenced.as_ref())
                },
                surveyed.photographs_blended && supplied_cmyk.is_ok(),
            ),
            &standard_fonts,
        );
        if !left_out.at.is_empty() {
            unreferenced.get_or_insert_default().take_in(left_out);
        }
        // A page photographed no longer names the content stream it did, so no repair writes into a
        // stream only such pages reached: what is left there is whatever else the file names it as.
        let photographed: BTreeSet<ObjectId> = substitutes
            .as_ref()
            .map_or_default(|substitutes| substitutes.photographs.keys().copied().collect());
        let taken_off = super::hexadecimal::taken_off_by(document, survey.as_ref(), &photographed);
        let StreamRepairs {
            hexadecimal,
            languages,
            as_drawn,
            inline_smoothing,
            inline_filters,
            type3_granted,
            type3_widths,
            mut edits,
        } = repairs.leaving_out(&taken_off);
        // A stand-in `/DefaultCMYK` built only for page groups the photographs take off their
        // pages is written nowhere, so it is neither kept nor recorded in the history (ADR 2804).
        let only_photographed_groups = supplied_cmyk.is_ok()
            && substitutes.as_ref().is_ok_and(|substitutes| {
                super::decision::only_photographed_page_groups_want_a_supplied_default(
                    input,
                    substitutes,
                )
            });
        let supplied_cmyk = if only_photographed_groups {
            Err(Because::NotBuiltYet(ONLY_PHOTOGRAPHED_GROUPS))
        } else {
            supplied_cmyk
        };
        let packets = Edited {
            fresh: fresh.as_ref().ok(),
            headers: headers.as_ref().ok(),
            cleaned: properties.as_ref().ok(),
            respelled: respelled.as_ref().ok(),
            described: described.as_ref().ok(),
            fields: fields_described.as_ref().ok(),
            history: None,
        };
        // What the two annotation rows take off their pages, which the parent tree is rebuilt
        // without and the appended pages keep the marks of.
        let flag_answers = FlagAnswers::of(plan, hidden_annotations.as_ref().ok());
        let mut removed_annotations = flag_answers.removed();
        if let Ok(forbidden) = &forbidden_annotations {
            removed_annotations.extend(forbidden.at.iter().copied());
        }
        let HistoryReads {
            history_cut,
            history_cut_recorded,
            information,
            stated_information,
            parent_tree,
        } = HistoryReads::of(&reads, catalog.as_ref(), packets, &removed_annotations);
        let edited = Edited {
            history: history_cut.as_ref().ok(),
            ..packets
        };
        let NumberlessReads {
            structure,
            actions,
            external_data,
            actual_texts,
        } = NumberlessReads::of(&reads, catalog.as_ref(), remedies, &forbidden_annotations);
        // What the page lists beside the input's failures: the requirements raised in the file
        // this conversion writes, and the encryption of a source rebuilt from its decrypted
        // objects, which `super::raised_judgements` raises from the source (`doc/adr/3995`).
        let mut stated_raised = raised.clone();
        if source.is_encrypted() && !document.is_encrypted() {
            stated_raised.push((super::NO_ENCRYPTION, 1));
        }
        let met_at_no_cost = rows_met_at_no_cost(
            &failed,
            input,
            document,
            hidden_annotations.as_ref().ok(),
            extra_appearance_states.as_ref().ok(),
            actions.as_ref().ok(),
            properties.as_ref().ok(),
        );
        let preserving = |spare: &mut Spare, unplaced: &mut Unplaced| {
            the_preserved_pages(
                plan,
                document,
                input,
                &failed,
                relocated_by_default,
                properties.as_ref(),
                fresh.as_ref(),
                forbidden_annotations.as_ref(),
                &flag_answers,
                embedded_files.as_ref(),
                intent.is_ok() || states_an_output_intent(document, catalog.as_ref()),
                remedies,
                stated,
                &met_at_no_cost,
                substitutes.as_ref().ok(),
                as_drawn.as_ref().ok(),
                stated_runs(plan, &failed, as_drawn.as_ref().ok()),
                stated_type3_widths(plan, &failed, type3_widths.as_ref().ok()),
                parent_tree.as_ref().ok(),
                &stated_information,
                &stated_raised,
                (provenance.decided, provenance.unknown),
                (spare, unplaced),
            )
        };
        let mut unplaced = Unplaced::default();
        let before = spare.next;
        let mut preserved = preserving(&mut spare, &mut unplaced);
        // Where the page the fallback marks were to go onto cannot be written, the row's last step
        // takes them, each named with the reason, and everything else is composed without them.
        if let Err(Because::NotBuiltYet(because)) = &preserved
            && !unplaced.marks.is_empty()
            && marks_may_go(plan, &failed)
        {
            unplaced.because = Some(because);
            let taken = std::mem::replace(&mut spare.next, before);
            let without = preserving(&mut spare, &mut unplaced);
            if without.is_ok() {
                preserved = without;
            } else {
                spare.next = taken;
            }
        } else if preserved.is_ok() {
            unplaced.marks.clear();
        }
        // A form nobody here lays out goes only with its data on a page (ADR 11619).
        if let Err(because) = &preserved
            && super::form_data::asks_for_a_page(document, plan)
        {
            xfa = xfa.and(Err(because.clone()));
        }
        // The signed original, where the signatures' `preserve` asks it attached and the removal
        // is carried out: the bytes every signature was made over, which are `source`'s even where
        // `document` is a structure this reader rebuilt from them (ADR 9166).
        // Or the source with its permissions dictionary as the producer wrote it, where the
        // permissions' `preserve` asks it attached and the row failed (ADR 9167): one file either
        // way, filed under the signatures' row where both ask.
        let source_kept = if source_attached {
            Some(super::config::SIGNATURES_RECORDED)
        } else {
            (failed.contains(super::config::PERMISSIONS_RECORDED)
                && plan.preservations.iter().any(|preservation| {
                    preservation.site == super::config::PERMISSIONS_RECORDED
                        && preservation.attaches_the_source
                }))
            .then_some(super::config::PERMISSIONS_RECORDED)
        };
        let signed_source = source_kept.map(|site| {
            (
                site,
                source
                    .bytes()
                    .whole()
                    .map_err(|_| Because::NotBuiltYet(SOURCE_NOT_HELD)),
            )
        });
        // Before the attachments, which keep the transfer functions a `preserve` asks for as a
        // file (`doc/adr/9431`).
        let NamedLosses {
            transfers,
            transfer_history,
            smoothing_history,
            halftone_name_history,
            unselected_history,
            hover_history,
            on_screen_history,
            overprint_mode_history,
            default_overprint_history,
            as_drawn_history,
            type3_history,
            undecodable,
            undecodable_history,
            ascii_data,
            ascii_data_history,
        } = NamedLosses::of(
            &reads,
            hidden_annotations.as_ref().ok(),
            supplied_cmyk.as_ref().ok(),
            // Neither where every stream it wrote was on a photographed page: nothing was edited.
            inline_smoothing
                .as_ref()
                .ok()
                .filter(|unsmoothed| unsmoothed.entries() > 0),
            as_drawn
                .as_ref()
                .ok()
                .filter(|drawn| !drawn.only_on_photographed_pages()),
            type3_widths.as_ref().ok().filter(|_| type3_granted),
        );
        let attached = the_attached_files(
            plan,
            document,
            catalog.as_ref(),
            &failed,
            fresh.as_ref(),
            xfa.as_ref().ok().copied(),
            forbidden_annotations.as_ref().ok(),
            embedded_files.as_ref().ok(),
            signed_source,
            transfers.as_ref(),
            replaced_destination
                .as_ref()
                .ok()
                .and_then(|replaced| replaced.rejected.as_ref())
                .filter(|rejected| rejected.filed),
            input,
            &mut spare,
        );
        // The statement's own entry beside what the pages preserved: it carries no content of
        // the document's, so it is not one of the rows `preserved_history` opens with
        // `PRESERVED_AS_A_PAGE` (`doc/rfc/0014` section 4).
        let preserved_history = preserved.as_ref().ok().and_then(|composed| {
            let kept = preserve::preserved_history(&composed.carried);
            let stated = composed
                .statement
                .as_ref()
                .map(super::report::StatementPage::sentence);
            // Each packet a packet row's second step removed, named for itself as an embedded
            // file is (`doc/adr/2678`).
            let removed = composed
                .removed_packets
                .iter()
                .map(RemovedPacket::sentence)
                .collect::<Vec<_>>();
            let removed = (!removed.is_empty()).then(|| removed.join("; "));
            // Each character the same step left off a page that kept its packet (`doc/adr/2682`).
            let omitted = composed
                .omitted_characters
                .iter()
                .map(OmittedCharacter::sentence)
                .collect::<Vec<_>>();
            let omitted = (!omitted.is_empty()).then(|| omitted.join("; "));
            // And each information entry an information row's second step removed (`doc/adr/2681`).
            let entries = composed
                .removed_information
                .iter()
                .map(RemovedInformation::sentence)
                .collect::<Vec<_>>();
            let entries = (!entries.is_empty()).then(|| entries.join("; "));
            // And each annotation whose marks a subtype row's second step took (ADR 8942).
            let unkept = composed
                .unkept_marks
                .iter()
                .map(preserve::UnkeptMarks::sentence)
                .collect::<Vec<_>>();
            let unkept = (!unkept.is_empty()).then(|| unkept.join("; "));
            let parts: Vec<String> = [kept, removed, omitted, entries, unkept, stated]
                .into_iter()
                .flatten()
                .collect();
            (!parts.is_empty()).then(|| parts.join("; "))
        });
        let attachments = attachment_outcomes(
            plan,
            &failed,
            embedded_files.as_ref().ok(),
            preserved.as_ref().ok(),
        );
        let left = embedded_files.as_ref().ok();
        let collection = super::cover_sheet::said(
            document,
            left.map_or(&BTreeSet::new(), |files| &files.at),
            &attachments,
            left.is_none_or(|files| !files.empties_the_folder) || attached.is_ok(),
        );
        // A folder that kept every file is as it was, and its history has nothing to say of it.
        let history: Vec<String> = super::report::attachments_history(&attachments)
            .into_iter()
            .chain(
                collection
                    .iter()
                    .filter(|_| left.is_some_and(|files| !files.at.is_empty()))
                    .cloned(),
            )
            .collect();
        let attachments_history = (!history.is_empty()).then(|| history.join("; "));
        let attached_history = attached
            .as_ref()
            .ok()
            .and_then(|files| super::attach::attached_history(&files.rows));
        let gained: Vec<Gained> = information
            .as_ref()
            .map_or_default(|moved| moved.supplements.clone());
        let supplements: Vec<xmp::Supplement<'_>> = gained.iter().map(Gained::supplement).collect();
        let modification_history = information
            .as_ref()
            .ok()
            .and_then(Information::restated_history);
        // The rewrites named from the validator's own places, each a condition of its rewrite as
        // smoothing's entry is of its own; `/DefaultRGB` is taken only where it was built, so its
        // entry is asked of the construction rather than of the table alone (ADR 9278).
        // A damaged font program no page shows text with leaves its descriptor, and the file's
        // history names it as it names every loss (ADR 9278, ADR 9815).
        let unshown_programs =
            super::unshown_programs::found(document, input, plan.target, substitutes.as_ref().ok());
        let mut named_rewrites = named_rewrites::entries(
            input,
            &failed,
            |rewrite| wanted(rewrite) && (rewrite != Rewrite::DefaultRgb || default_rgb.is_ok()),
            |id| super::languages::said_of(languages.as_ref().ok(), id),
        );
        // A destination profile this reader drew through is named before it leaves the intent (ADR
        // 9816).
        named_rewrites.extend(
            replaced_destination
                .as_ref()
                .ok()
                .and_then(|replaced| replaced.rejected.as_ref())
                .map(|rejected| {
                    (
                        Rewrite::DestinationProfileReplaced,
                        rejected.history(plan.target),
                    )
                }),
        );
        // So is one a page's own intent named (ADR 10510).
        let page_profiles = asked(wanted(Rewrite::PageSharedDestinationProfile), || {
            let around = super::page_profiles::Around {
                named: plan.profile.as_deref(),
                gives_resources: [
                    Rewrite::PageResources,
                    Rewrite::EmptyResourceDefined,
                    Rewrite::DefaultGray,
                    Rewrite::DefaultRgb,
                    Rewrite::DefaultCmyk,
                    Rewrite::SuppliedDefaultCmyk,
                ]
                .into_iter()
                .any(wanted),
                copies_fit: sites::inherited_copies_fit(document).is_ok(),
            };
            sites::page_destination_profiles(document, survey.as_ref(), around, &mut spare)
        });
        named_rewrites.extend(
            page_profiles
                .as_ref()
                .ok()
                .and_then(PageProfiles::sentence)
                .map(|said| (Rewrite::PageSharedDestinationProfile, said)),
        );
        named_rewrites.extend(unshown_programs.history(plan.target).map(|entry| {
            let removed = Rewrite::UnshownProgramRemoved;
            (removed, format!("{}: {entry}", removed.describe()))
        }));
        // The fonts are the validator's own findings rather than a walk of this converter's:
        // the clause has four exemptions and reading them belongs to `pdf_archive`, so the set of
        // fonts that need a CMap is the set it named, every one of them.
        let mut to_unicode = asked(wanted(Rewrite::ToUnicode), || {
            unicode_fonts(input)
                .map_err(Because::NotBuiltYet)
                .and_then(|fonts| {
                    to_unicode::derive(
                        document,
                        &constructed,
                        &fonts,
                        (plan.target, plan.counting()),
                        wanted(Rewrite::FontMapsAsRead),
                        &mut spare,
                    )
                })
        });
        if let Ok(restated) = &ascii_data {
            edits.take_the_unwritten(&restated.at);
        }
        // What the output holds of the source once the pictures and what goes with them are written.
        let none_written = Substitutes::default();
        let held_beside_the_pictures = std::cell::LazyCell::new(|| {
            fonts::reached(
                document,
                substitutes.as_ref().unwrap_or(&none_written),
                unreferenced.as_ref(),
            )
        });
        let SettledRepairs {
            integer_reals,
            mut base_standard,
            damaged_data_history,
        } = SettledRepairs::of(
            &reads,
            base_standard,
            &|id| held_beside_the_pictures.contains(&id),
            (&photographed, &taken_off),
            (as_drawn.as_ref().ok(), limits.as_ref().ok()),
            edits,
            defined_resources
                .as_ref()
                .is_ok_and(|defined| !defined.at.is_empty()),
        );
        // Section 5.1's log names the program's damage too, and its row costs the removal.
        if let Ok(answered) = &mut base_standard {
            answered.unshown_program_removed = !unshown_programs.is_empty();
        }
        // The source's header, where it named no version ISO 32000-2 defines: the output's header
        // states the target's, and the record of what the producer wrote there is a condition of
        // writing it (`doc/adr/2558`, `doc/adr/2692`). Read off the source, not a structure this program rebuilt from it.
        let header_history = super::header::history((document, source), plan.target);
        let parent_tree_history = parent_tree
            .as_ref()
            .ok()
            .and_then(super::parent_tree::Rebuilt::history);
        // A simple `TrueType` font the refiling writes as `Type1` leaves the population of the
        // rows ISO 19005 states of TrueType fonts alone, so their findings at it are taken out
        // of the report the TrueType routes and the refiling read, and a row left with none is
        // ended by the retyping (`doc/adr/3089`).
        let retyped = if wanted(Rewrite::FontProgramRefiled) {
            super::font_files::retyped_to_type1(document, input)
        } else {
            BTreeMap::new()
        };
        // The names the retyping writes answer for a code a map written again leaves out, as a
        // predefined encoding's do.
        if let Ok(maps) = &mut to_unicode
            && let Err(why) = super::font_files::beside_the_names(
                (document, plan.target, plan.counting()),
                &retyped,
                survey.as_ref(),
                (maps, wanted(Rewrite::FontMapsAsRead)),
            )
        {
            to_unicode = Err(why);
        }
        let (truetype_input, ended_by_retyping) =
            super::font_files::without_retyped(input, &retyped.keys().copied().collect());
        let truetype_input = truetype_input.as_ref();
        let truetype_failed: BTreeSet<&'static str> = truetype_input
            .failures()
            .map(|judgement| judgement.id)
            .collect();
        // The TrueType routes are prepared before the packet too, because a restated `cmap` is
        // written into the file's own history (`doc/questions/A48`, `doc/adr/2520`).
        let truetype = {
            let input = truetype_input;
            let failed = &truetype_failed;
            let survey = survey.as_ref();
            let symbolic_encodings =
                asked(wanted(Rewrite::SymbolicTrueTypeEncodingRemoved), || {
                    let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
                    sites::symbolic_truetype_encodings(document, input, survey, &mut spare)
                });
            let standard_encodings = asked(wanted(Rewrite::StandardTrueTypeEncoding), || {
                let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
                sites::standard_truetype_encodings(
                    document,
                    input,
                    survey,
                    (plan.target, plan.counting()),
                    (to_unicode.as_ref().ok(), wanted(Rewrite::FontMapsAsRead)),
                    &mut spare,
                )
            });
            let standard_route = asked(wanted(Rewrite::StandardRouteNames), || {
                let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
                sites::standard_route_names(document, input, survey)
            });
            // The restatement answers a font the three rows' own preparations refuse, so it is
            // made for them only where one of those rows failed and its preparation refused. It
            // is made whatever another row decides: a row's answer is its own clause read against
            // the file, so a refusal elsewhere neither withholds it nor speaks for it, and the
            // copies it costs are bounded as they are for a file that converts (`doc/adr/6597`).
            let rows = fonts::TRUETYPE_ENCODING_ROWS;
            let encoding_row_refused = [
                (rows[0], standard_route.is_err()),
                (rows[1], symbolic_encodings.is_err()),
                (rows[2], standard_encodings.is_err()),
                (rows[3], standard_route.is_err()),
            ]
            .iter()
            .any(|(row, refused)| *refused && failed.contains(row));
            let restated_programs = metrics
                .as_ref()
                .map_or_default(|metrics| metrics.at.clone());
            // The `.notdef` rows join the restatement only where every font they name has a
            // TrueType program, because a font the restatement cannot carry refuses it whole,
            // and the fonts the other rows name should not lose their answer to it
            // (`doc/adr/2543`).
            let notdef_too = wanted(Rewrite::NotdefGlyphGiven)
                && fonts::TRUETYPE_NOTDEF_ROWS
                    .iter()
                    .any(|row| failed.contains(row))
                && fonts::notdef_fonts_have_truetype_programs(document, input);
            let mut restated = |for_the_encoding_rows: bool| {
                let asks = (wanted(Rewrite::TrueTypeCmapRestated)
                    && (fonts::TRUETYPE_CMAP_ROWS
                        .iter()
                        .any(|row| failed.contains(row))
                        || for_the_encoding_rows))
                    || notdef_too;
                asked(asks, || {
                    fonts::truetype_cmaps_restated(
                        document,
                        input,
                        &mut spare,
                        &restated_programs,
                        (for_the_encoding_rows, notdef_too),
                        survey,
                        substitutes.as_ref().ok(),
                    )
                })
            };
            // An encoding that costs characters is refused where the restatement can carry every font
            // of its row: that font states no encoding, so nothing answers before a count (ADR 10302).
            let without_the_encodings = standard_encodings
                .as_ref()
                .ok()
                .filter(|encodings| encodings.costs_what_a_symbolic_font_keeps(plan.target))
                .and_then(|encodings| {
                    restated(true).ok().filter(|restated| {
                        encodings
                            .at
                            .keys()
                            .all(|id| restated.descriptors.contains_key(id))
                    })
                });
            let (standard_encodings, cmap_restated) = match without_the_encodings {
                Some(carried) => (
                    Err(Because::NotBuiltYet(sites::ENCODING_COSTS_CHARACTERS)),
                    Ok(carried),
                ),
                None => (standard_encodings, restated(encoding_row_refused)),
            };
            // A font whose `cmap` is restated is written without the encoding, so nothing goes beside
            // it.
            let standard_encodings = standard_encodings.map(|encodings| {
                let restated = cmap_restated.as_ref().ok();
                let mut encodings = encodings.beside_no_encoding_removed(|id| {
                    restated.is_some_and(|restated| {
                        restated.descriptors.contains_key(&id)
                            && (wanted(Rewrite::TrueTypeCmapRestated)
                                || restated.notdef_given.contains(&id))
                    })
                });
                if let Ok(maps) = &mut to_unicode {
                    encodings.hand_over_to(maps);
                }
                encodings
            });
            TrueTypeRoutes {
                symbolic_encodings,
                standard_encodings,
                standard_route,
                cmap_restated,
            }
        };
        // Once the maps are the ones written, because the history names what those of a part 4 archive
        // leave out (ADR 10279).
        named_rewrites.extend(
            to_unicode
                .as_ref()
                .ok()
                .and_then(DerivedMaps::history)
                .map(|entry| (Rewrite::ToUnicode, entry)),
        );
        named_rewrites.extend(
            truetype
                .standard_encodings
                .as_ref()
                .ok()
                .and_then(|encodings| to_unicode::history_of(&encodings.unknown.values()))
                .map(|entry| (Rewrite::StandardTrueTypeEncoding, entry)),
        );
        let named_rewrite_history: Vec<String> = named_rewrites
            .iter()
            .map(|(_, entry)| entry.clone())
            .collect();
        // A face whose written route reaches other glyphs than the window drew stands only
        // beside the restatement of its `cmap` (`doc/adr/6685`).
        let substitutes = fonts::owed_routes_restated(substitutes, &truetype.cmap_restated);
        let cmap_history = truetype
            .cmap_restated
            .as_ref()
            .ok()
            .and_then(fonts::CmapRestated::history);
        // The two font restatements are prepared before the packet as well, because each states
        // an interpretation the file's own history has to name (`doc/questions/A48`; ADRs 2246,
        // 3570, 7157). After the substitution, which writes the fonts stating a name other than
        // `Identity` as the nothing the window drew (ADR 7382).
        let FontRestatements {
            cid_to_gid,
            cid_to_gid_history,
            font_maps,
            font_maps_history,
        } = FontRestatements::of(&reads, &substitutes);
        let signatures_history = signatures_history(plan, &signatures);
        let permissions_history = permissions_history(plan, document, &failed);
        // A font name an embedded program or a removed entry answers is not written by this.
        let answered_by_the_fonts = substitutes
            .as_ref()
            .is_ok_and(|substitutes| substitutes.font_names_restated)
            || unreferenced
                .as_ref()
                .is_some_and(|removal| removal.answers_bound_names);
        let limits_history = limits
            .as_ref()
            .ok()
            .filter(|_| {
                !answered_by_the_fonts
                    || super::limits::ROWS
                        .iter()
                        .any(|row| *row != super::limits::BOUND_NAMES && failed.contains(row))
            })
            .and_then(|limits| {
                limits.history(
                    integer_reals
                        .as_ref()
                        .ok()
                        .and_then(super::integer_reals::Restated::clamped_said),
                )
            });
        let inks_history = inks.as_ref().ok().and_then(super::inks::Inks::history);
        let now = xmp::instant(plan.clock.now());
        let metadata = the_packet(
            plan.target,
            document,
            catalog.as_ref(),
            &mut spare,
            &Recording {
                // Edited when the schema is wanted or when it is deliberately omitted (`A59`), and
                // when the catalog's packet is composed afresh: the replacement states no property,
                // so an identification the producer's packet already stated rightly goes with it
                // unless it is written again (`doc/adr/2455`).
                schema: wanted(Rewrite::IdentificationSchema)
                    || omit_identification
                    || fresh.as_ref().is_ok_and(|fresh| {
                        catalog
                            .as_ref()
                            .and_then(|catalog| catalog.get("Metadata"))
                            .and_then(Object::as_reference)
                            .is_some_and(|at| fresh.packet(at).is_some())
                    }),
                omit_identification,
                departure: provenance.departure,
                derived: provenance.derived,
                supplied: provenance.supplied,
                resolved: provenance.resolved,
                protection: provenance.protection,
                signatures: signatures_history.as_deref(),
                permissions: permissions_history.as_deref(),
                recovered: provenance.recovered,
                preserved: preserved_history.as_deref(),
                attachments: attachments_history.as_deref(),
                attached: attached_history.as_deref(),
                transfers: transfer_history.as_deref(),
                smoothing: smoothing_history.as_deref(),
                halftone_names: halftone_name_history.as_deref(),
                unselected: unselected_history.as_deref(),
                hidden_on_hover: hover_history.as_deref(),
                hidden_on_screen: on_screen_history.as_deref(),
                overprint_modes: overprint_mode_history.as_deref(),
                default_overprint_modes: default_overprint_history.as_deref(),
                as_drawn: as_drawn_history.as_deref(),
                type3_widths: type3_history.as_deref(),
                undecodable: undecodable_history.as_deref(),
                ascii_data: ascii_data_history.as_deref(),
                damaged_data: damaged_data_history.as_deref(),
                limits: limits_history.as_deref(),
                inks: inks_history.as_deref(),
                header: header_history.as_deref(),
                parent_tree: parent_tree_history.as_deref(),
                cmap: cmap_history.as_deref(),
                cid_to_gid: cid_to_gid_history.as_deref(),
                font_maps: font_maps_history.as_deref(),
                named_rewrites: &named_rewrite_history,
                when: now.as_deref(),
                // At most one of the two constructions is prepared, so one entry says which.
                default_cmyk: if let Ok(supplied) = &supplied_cmyk {
                    Some(match supplied.press {
                        super::supplied_cmyk::Press::Supplied => super::supplied_cmyk::PARAMETERS,
                        super::supplied_cmyk::Press::Assumed => {
                            super::supplied_cmyk::ASSUMED_PARAMETERS
                        }
                        super::supplied_cmyk::Press::Configured => {
                            super::supplied_cmyk::CONFIGURED_PARAMETERS
                        }
                        super::supplied_cmyk::Press::Inks => super::supplied_cmyk::INKS_PARAMETERS,
                    })
                } else {
                    default_cmyk.is_ok().then_some(DEFAULT_CMYK_PARAMETERS)
                },
                removals: &removals,
                discards: &discards,
                history_cut: &history_cut_recorded,
                substituted: &font_history,
                supplements: &supplements,
                modification: modification_history.as_deref(),
                edited,
            },
        );
        let recorded_it = now.is_some() && metadata.is_ok();
        let recorded_provenance = recorded_it;
        let nothing_removed = properties
            .as_ref()
            .is_ok_and(|cleaned| cleaned.removed.is_empty());
        let default_cmyk = unless_recorded(default_cmyk, recorded_it, NO_PLACE_TO_RECORD);
        let mut named_rewrites: BTreeSet<Rewrite> = named_rewrites
            .into_iter()
            .map(|(rewrite, _)| rewrite)
            .collect();
        // The rewrites that stand without their entry: refusing the document would cost its holder
        // more than the entry does, and the report names each with the entry that is missing (ADR
        // 9818).
        let mut absent_from_the_history = BTreeSet::new();
        if !recorded_it {
            absent_from_the_history = named_rewrites
                .extract_if(.., |rewrite| match rewrite {
                    Rewrite::UnshownProgramRemoved
                    | Rewrite::DestinationProfileReplaced
                    | Rewrite::ToUnicode => true,
                    Rewrite::CatalogLanguageRestated | Rewrite::MarkedLanguagesRestated => {
                        languages
                            .as_ref()
                            .is_ok_and(|restated| restated.keeps_every_tag(*rewrite))
                    }
                    _ => false,
                })
                .collect();
            if hover_history.is_some() {
                absent_from_the_history.insert(Rewrite::AnnotationFlagsByShape);
            }
            if transfers.as_ref().is_ok_and(|functions| {
                !functions.costs_nothing() && functions.held_as_files(attached.as_ref().ok())
            }) {
                absent_from_the_history.insert(Rewrite::TransferFunctionRemoved);
            }
        }
        let named_rewrites_recorded = if named_rewrites.is_empty() || recorded_it {
            Ok(())
        } else {
            Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_REWRITE))
        };
        // `/DefaultRGB` is decided on its construction rather than through `obstacle`, so its
        // entry's condition is put on the construction itself, as `/DefaultCMYK`'s is.
        let default_rgb = unless_recorded(
            default_rgb,
            recorded_it || !named_rewrites.contains(&Rewrite::DefaultRgb),
            NO_PLACE_TO_RECORD_A_REWRITE,
        );
        let cmyk_not_recorded = match &supplied_cmyk {
            Ok(supplied) if supplied.press == super::supplied_cmyk::Press::Assumed => {
                super::supplied_cmyk::ASSUMED_NO_PLACE_TO_RECORD
            }
            Ok(supplied) if supplied.press == super::supplied_cmyk::Press::Configured => {
                super::supplied_cmyk::CONFIGURED_NO_PLACE_TO_RECORD
            }
            Ok(supplied) if supplied.press == super::supplied_cmyk::Press::Inks => {
                super::supplied_cmyk::INKS_NO_PLACE_TO_RECORD
            }
            _ => super::supplied_cmyk::NO_PLACE_TO_RECORD,
        };
        let supplied_cmyk = unless_recorded(supplied_cmyk, recorded_it, cmyk_not_recorded);
        // A preparation that substituted nothing has nothing to record: a program written whole
        // again is the producer's own (`doc/adr/3256`).
        let substitutes = unless_recorded(
            substitutes,
            recorded_it || font_history.is_empty(),
            NO_PLACE_TO_RECORD_A_SUBSTITUTION,
        );
        let undecodable = match undecodable {
            Ok(_) if undecodable_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(super::undecodable::NO_PLACE_TO_RECORD))
            }
            undecodable => undecodable,
        };
        let ascii_data = match ascii_data {
            Ok(_) if ascii_data_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(super::ascii_data::NO_PLACE_TO_RECORD))
            }
            ascii_data => ascii_data,
        };
        let limits = unless_recorded(
            limits,
            recorded_it || limits_history.is_none(),
            super::limits::NO_PLACE_TO_RECORD,
        );
        let inks = unless_recorded(
            inks,
            recorded_it || inks_history.is_none(),
            super::inks::NO_PLACE_TO_RECORD,
        );
        let base_standard = match base_standard {
            Ok(_) if damaged_data_history.is_some() && !recorded_it => Err(Because::NotBuiltYet(
                super::base_standard::NO_PLACE_TO_RECORD,
            )),
            base_standard => base_standard,
        };
        let properties = unless_recorded(
            properties,
            recorded_it || nothing_removed,
            NO_PLACE_TO_RECORD_A_REMOVAL,
        );
        let nothing_discarded = respelled
            .as_ref()
            .is_ok_and(|respelled| respelled.discarded == 0);
        let respelled = unless_recorded(
            respelled,
            recorded_it || nothing_discarded,
            NO_PLACE_TO_RECORD_A_REMOVAL,
        );
        let history_cut = unless_recorded(
            history_cut,
            recorded_it || history_cut_recorded.is_empty(),
            NO_PLACE_TO_RECORD_A_REMOVAL,
        );
        // The same construction, for the same reason: `doc/adr/1014` section 5 makes the history
        // entry part of the permission to append a page at all, so a packet that will not take it
        // withdraws the pages rather than leaving them unrecorded.
        let preserved = unless_recorded(preserved, recorded_it, NO_PLACE_TO_RECORD_A_PRESERVATION);
        // The rebuilt parent tree is named in the same history, and its root edits ride in the
        // appended pages' extension of the tree wherever a page carries them, else in their own,
        // so the two never rewrite the same dictionary (`doc/adr/2674`).
        let carried = preserved
            .as_ref()
            .ok()
            .and_then(|composed| composed.structure.as_ref())
            .is_some_and(|described| described.carries_rebuilt);
        let parent_tree = match parent_tree {
            Ok(rebuilt) if !rebuilt.is_empty() && !recorded_it => {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_REBUILD))
            }
            Ok(mut rebuilt) if !carried => rebuilt.alone(document, &mut spare).map(|()| rebuilt),
            other => other,
        };
        // And for a transfer function: what it said is the one trace of it the archive keeps, so
        // a packet that will not take the record withdraws the removal (`doc/adr/1964`), unless the
        // archive holds each function as a file too. An identity-only removal records nothing and
        // needs nothing taken.
        let transfers = match transfers {
            Ok(functions)
                if !functions.costs_nothing()
                    && !recorded_it
                    && !functions.held_as_files(attached.as_ref().ok()) =>
            {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_TRANSFER))
            }
            transfers => transfers,
        };
        // And for the images set to `/Interpolate false`: the entry is how the file itself says
        // that smoothing was turned off, so a packet that will not take it withdraws the rewrite
        // (`doc/adr/2498`).
        // And for the restated `cmap`: the file's own history is where A48 requires the clause to
        // be named, so a packet that will not take the entry withdraws the restatement
        // (`doc/adr/2520`).
        let mut truetype = truetype;
        if cmap_history.is_some() && !recorded_it {
            truetype.cmap_restated = Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_CMAP));
        }
        // And for the two font restatements, under the same condition (ADRs 2246, 3570, 7157).
        let cid_to_gid = match cid_to_gid {
            Ok(_) if cid_to_gid_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_CID_TO_GID))
            }
            cid_to_gid => cid_to_gid,
        };
        let font_maps = match font_maps {
            Ok(_) if font_maps_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_FONT_MAPS))
            }
            font_maps => font_maps,
        };
        let smoothing_recorded = match smoothing_history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_SMOOTHING)),
            _ => Ok(()),
        };
        let press_recorded = |history: Option<&String>| match history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_PRESS)),
            _ => Ok(()),
        };
        let halftone_names_recorded = press_recorded(halftone_name_history.as_ref());
        let unselected_recorded = match unselected_history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_UNSELECTED)),
            _ => Ok(()),
        };
        let overprint_modes_recorded = press_recorded(overprint_mode_history.as_ref());
        // An annotation kept at the loss `hidden-on-screen` is shown on the condition that the
        // file's history names it, so a packet that will not take the entry withdraws the flag
        // rewrites, and the document is prepared again without the shape (ADR 9848). One kept at
        // `hidden-on-hover` was drawn already and stays: the report says the history has no entry
        // for it (ADR 9818).
        let hidden_annotations = match hidden_annotations {
            Ok(_) if on_screen_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_HIDDEN_ON_SCREEN))
            }
            hidden_annotations => hidden_annotations,
        };
        // And for the restated `xmp:ModifyDate`: the entry is where the packet's own former value
        // stays in the file, so a packet that will not take it withdraws the restatement
        // (`doc/adr/2748`).
        let information = match information {
            Ok(_) if modification_history.is_some() && !recorded_it => {
                Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_DATE))
            }
            information => information,
        };
        let as_drawn_recorded = match as_drawn_history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_RUN)),
            _ => Ok(()),
        };
        let type3_widths_recorded = match type3_history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_A_TYPE3_WIDTH)),
            _ => Ok(()),
        };
        let header_recorded = match header_history {
            Some(_) if !recorded_it => Err(Because::NotBuiltYet(NO_PLACE_TO_RECORD_HEADER)),
            history => Ok(history),
        };
        // **Prepared after the removal and from it**, for the reason the composed pages are:
        // section 6.3.3's population is the annotations the *output* holds, and section 6.3.1's
        // removal is what says which of the source's those are (ADR 1105).
        // ISO 32000-2 §9.9.2 binds the subset tags of the whole converted file, so the
        // appearances constructed here name their subsets through the record the font embedding
        // wrote its own into (ADR 2838).
        let mut subset_names = substitutes
            .as_ref()
            .map_or_default(|substitutes| substitutes.names.clone())
            .reserving(in_reserve(plan.lgc_pack.as_ref()))
            .setting_whole();
        let appearances = asked(wanted(Rewrite::AppearanceDictionary), || {
            prepare_appearances(
                document,
                plan.target,
                forbidden_annotations.as_ref().ok(),
                blank_appearances_admitted(plan),
                (&mut spare, &mut subset_names),
            )
        });
        // **Prepared after the section 6.3.3 construction and from it**: an annotation with no
        // appearance dictionary at all is that rewrite's, and a widget in both populations would
        // otherwise have its `/AP` written twice. `construct = false` is the operator's other
        // answer — the flag goes and the blank fields go with it — so nothing is built.
        let field_appearances = asked(wanted(Rewrite::NeedAppearancesCleared), || {
            if plan.forms.construct_appearances {
                prepare_field_appearances(
                    document,
                    plan.target,
                    appearances.as_ref().ok(),
                    (&mut spare, &mut subset_names),
                )
            } else {
                Ok(FieldAppearances::default())
            }
        });
        // ISO 19005-2 section 6.1.13's page-boundary limit, answered by the entry's own
        // absence: §7.7.3.3's Table 31 makes four of the five boxes optional and §14.11.2.1
        // gives each of those a default that is another box in the same file (`doc/adr/1210`).
        let boundaries = asked(wanted(Rewrite::PageBoundaryRemoved), || {
            super::boundaries::removal(document, input, as_drawn.as_ref().ok(), &mut spare)
        });
        let already = Already {
            packet_headers: headers,
            survey: survey.as_ref(),
            transfers,
            page_resources,
            form_resources,
            page_colours,
            defined_resources,
            truetype,
            undecodable,
            substitutes: substitutes.as_ref().ok(),
            cid_to_gid,
            font_maps,
            metrics: metrics.as_ref().ok(),
            unshown_programs,
            to_unicode: to_unicode.as_ref().ok(),
            page_profiles,
        };
        let owed = Owed::of(
            plan,
            document,
            (input, truetype_input),
            &mut spare,
            &failed,
            already,
        );
        // After every appearance this conversion constructs, which an annotation's blend mode goes
        // around as it goes around the producer's (ADR 11613).
        let constructed_for = |at: &BTreeMap<ObjectId, ObjectId>,
                               written: &'_ [(ObjectId, Object)]|
         -> Vec<(ObjectId, ObjectId, Object)> {
            at.iter()
                .filter_map(|(annotation, stream)| {
                    let (_, object) = written.iter().find(|(id, _)| id == stream)?;
                    Some((*annotation, *stream, object.clone()))
                })
                .collect()
        };
        let blended = if matches!(plan.target.part(), pdf_archive::Part::Two)
            && document.version().is_some_and(super::lowering::answers)
            && !super::lowering::of(document).carried_blends().is_empty()
        {
            let mut streams = Vec::new();
            if let Ok(built) = &appearances {
                streams.extend(constructed_for(&built.at, &built.written));
            }
            if let Ok(built) = &field_appearances {
                streams.extend(constructed_for(&built.at, &built.written));
            }
            super::annotation_blends::written(
                document,
                super::lowering::of(document).carried_blends(),
                &streams,
                &mut spare,
            )
        } else {
            Ok(super::annotation_blends::Blended::default())
        };
        Self {
            blended,
            constructed,
            raised,
            replaced_destination,
            restated_destination,
            intent,
            supplied_destination,
            default_cmyk,
            default_rgb,
            default_gray,
            shown_alternates,
            supplied_cmyk,
            cmyk_modes_unauthorised,
            metadata,
            to_unicode,
            appearances,
            fresh,
            described,
            fields_described,
            history_cut,
            properties,
            respelled,
            substitutes,
            metrics,
            structure,
            signatures,
            source_kept,
            permissions_history,
            owed,
            ended_by_retyping,
            smoothing_recorded,
            halftone_names_recorded,
            named_rewrites: (named_rewrites, named_rewrites_recorded),
            unselected_recorded,
            overprint_modes_recorded,
            as_drawn_recorded,
            type3_widths_recorded,
            header_recorded,
            hexadecimal,
            as_drawn,
            languages,
            external_data,
            boundaries,
            actual_texts,
            ascii_data,
            base_standard,
            refused_streams,
            unreferenced,
            type3_widths,
            inline_smoothing,
            inline_filters,
            integer_reals,
            limits,
            inks,
            written_first: provenance.recovered.is_some(),
            type3_glyphs,
            actions,
            forbidden_annotations,
            hidden_annotations,
            flagless_annotations,
            reference_xobjects,
            transcodes,
            shipped_cmaps,
            extra_appearance_states,
            automatic_states,
            form,
            xfa,
            field_appearances,
            embedded_files,
            constructs_field_appearances: plan.forms.construct_appearances,
            preserved,
            unplaced_marks: unplaced.marks,
            parent_tree,
            attachments,
            collection,
            attached,
            held_clips,
            decided_losses: provenance.decided.to_vec(),
            information,
            recorded_provenance,
            absent_from_the_history,
            derived_pages_need_an_intent,
        }
    }

    /// Whether this conversion has something to write into the document's packet and the packet
    /// takes nothing, which a fresh one answers under the packet row's own remedy (ADR 9854).
    pub(super) fn packet_takes_no_entry(&self) -> bool {
        self.metadata.as_ref().is_err_and(metadata::not_editable)
    }

    /// Whether the packet rows are answered by respelling a NUL `begin` value in every packet they
    /// failed at, with nothing replaced, so that the rows lose nothing (ADR 6429).
    pub(super) fn begins_respelled(&self) -> bool {
        self.fresh
            .as_ref()
            .is_ok_and(|fresh| fresh.packets.is_empty() && !fresh.respelled.is_empty())
    }

    /// The rewrite answering `id`, where it is one of ISO 19005-2 section 6.7.4's two rows and
    /// every entry it failed at is the producer's own tag beside bytes Table D.3 leaves undefined,
    /// so that the row loses nothing (ADR 9814).
    pub(super) fn producers_language(&self, id: &str) -> Option<Rewrite> {
        let (class, rewrite) = super::languages::answered(id)?;
        self.languages
            .as_ref()
            .is_ok_and(|restated| restated.costs_nothing(class))
            .then_some(rewrite)
    }

    /// Why `rewrite` is withdrawn for want of its `xmpMM:History` entry, where it is one of
    /// [`NAMED_HERE`] and this document's packet will not take the entry (ADR 9278).
    pub(super) fn unrecorded(&self, rewrite: Rewrite) -> Option<Because> {
        let (named, recorded) = &self.named_rewrites;
        if named.contains(&rewrite) {
            recorded.as_ref().err().cloned()
        } else {
            None
        }
    }

    /// Whether the profile alternate route writes a space that names no stream (ADR 11649).
    pub(super) fn spaces_without_a_stream(&self) -> bool {
        self.owed
            .profile_alternates
            .as_ref()
            .is_ok_and(|alternates| alternates.without_a_stream)
    }

    /// Why `requirement`'s own reading of ISO 19005 section 6.2.4.2 cannot take the profile
    /// alternate route, where it is one the route was asked for and cannot answer.
    ///
    /// [`Self::obstacle`] is asked by rewrite, and two requirements share this one; the reading
    /// each is refused under is its own, never the other's (2391-Y18).
    pub(super) fn profile_alternate_refused(&self, requirement: &str) -> Option<Because> {
        self.owed
            .profile_alternates
            .as_ref()
            .ok()?
            .refused_for(requirement)
    }

    /// What stops a rewrite this document's failures asked for, where something does.
    ///
    /// **The gate between the table and the document.** [`REMEDIES`](super::decision::REMEDIES) answers a requirement with a
    /// rewrite on the standard's evidence alone; whether *this* document can take that rewrite is
    /// a fact only a preparation knows, and `doc/adr/0947`'s rule is that a decision which cannot
    /// be carried out is a refusal rather than a plan. The reason returned is the preparation's
    /// own, never a paraphrase of it.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per rewrite a preparation can stop, each naming the preparation it reads; \
                  split, the one place a reader sees which rewrites a document can refuse would \
                  become several"
    )]
    pub(super) fn obstacle(&self, rewrite: Rewrite) -> Option<Because> {
        // A rewrite whose entry the packet would not take is withdrawn whatever its own
        // preparation says (ADR 9278).
        if let Some(because) = self.unrecorded(rewrite) {
            return Some(because);
        }
        match rewrite {
            Rewrite::IdentificationSchema => self.metadata.as_ref().err().cloned(),
            Rewrite::InterpolationOff => self.smoothing_recorded.as_ref().err().cloned(),
            Rewrite::InlineFlateInsteadOfLzw => match &self.inline_filters {
                Ok(reencoded) => reencoded.obstacle(),
                Err(because) => Some(because.clone()),
            },
            Rewrite::InlineInterpolationOff => match &self.inline_smoothing {
                Ok(unsmoothed) => unsmoothed.left.values().next().cloned(),
                Err(because) => Some(because.clone()),
            }
            .or_else(|| self.smoothing_recorded.as_ref().err().cloned()),
            Rewrite::FileHeader => self.header_recorded.as_ref().err().cloned(),
            Rewrite::DestinationProfileReplaced => {
                self.replaced_destination.as_ref().err().cloned()
            }
            Rewrite::DestinationProfileRestated => {
                self.restated_destination.as_ref().err().cloned()
            }
            Rewrite::DestinationProfileSupplied => {
                self.supplied_destination.as_ref().err().cloned()
            }
            Rewrite::MarkInfo => self.structure.as_ref().err().cloned(),
            Rewrite::ParentTreeRebuilt => self.parent_tree.as_ref().err().cloned(),
            Rewrite::ToUnicode => self.to_unicode.as_ref().err().cloned(),
            Rewrite::PropertyOutsideItsSchema
            | Rewrite::OneItemArrayOrdered
            | Rewrite::OneItemArrayUnordered
            | Rewrite::DateZoneInOneFormat
            | Rewrite::DateFromThePdfGrammar
            | Rewrite::ValueInItsTypesSpelling
            | Rewrite::OneItemArrayAsItsItem => self.properties.as_ref().err().cloned(),
            Rewrite::FreshMetadataPacket => self.fresh.as_ref().err().cloned(),
            Rewrite::ExtensionSchemaDescribed => self.described.as_ref().err().cloned(),
            Rewrite::ExtensionFieldDescribed => self.fields_described.as_ref().err().cloned(),
            Rewrite::ExtensionSchemaSpellings | Rewrite::ExtensionContainerDiscarded => {
                self.respelled.as_ref().err().cloned()
            }
            Rewrite::HistoryEntryRemoved => self.history_cut.as_ref().err().cloned(),
            Rewrite::AppearanceDictionary => self.appearances.as_ref().err().cloned(),
            Rewrite::SubstituteFontProgram | Rewrite::FontProgramAsRead => {
                self.substitutes.as_ref().err().cloned()
            }
            Rewrite::RestateFontMetrics | Rewrite::RestateVerticalFontMetrics => {
                self.metrics.as_ref().err().cloned()
            }
            Rewrite::RenderingIntent => self.owed.rendering_intents.as_ref().err().cloned(),
            Rewrite::BlendModeNormal => self.owed.blend_modes.as_ref().err().cloned(),
            Rewrite::MetadataStreamType => self.owed.untyped_metadata.as_ref().err().cloned(),
            Rewrite::NormalAppearanceFromState => self
                .owed
                .appearance_states
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.unselected_recorded.as_ref().err().cloned()),
            Rewrite::OptionalContentOrder => self.owed.orders.as_ref().err().cloned(),
            Rewrite::PageResources => self
                .owed
                .page_resources
                .as_ref()
                .err()
                .or_else(|| self.owed.form_resources.as_ref().err())
                .cloned(),
            Rewrite::EmptyResourceDefined => self.owed.defined_resources.as_ref().err().cloned(),
            Rewrite::PageCountRestated => self.owed.page_counts.as_ref().err().cloned(),
            Rewrite::PageTreeRestated => self.owed.page_nodes.as_ref().err().cloned(),
            Rewrite::PageTypeStated => self.owed.page_types.as_ref().err().cloned(),
            Rewrite::DescriptorSetRemoved => self.owed.descriptor_sets.as_ref().err().cloned(),
            Rewrite::CidToGidIdentity => self.owed.cid_to_gid.as_ref().err().cloned(),
            Rewrite::FontTypeStated => self.owed.font_types.as_ref().err().cloned(),
            Rewrite::CidToGidMapRemoved => self.owed.cid_to_gid_removed.as_ref().err().cloned(),
            Rewrite::BaseFontNamed => self.owed.base_font_names.as_ref().err().cloned(),
            Rewrite::FontSubtypeStated => self.owed.font_subtypes.as_ref().err().cloned(),
            Rewrite::FontMapsAsRead => self.owed.font_maps.as_ref().err().cloned(),
            Rewrite::CompactFontRealsRestated => self.owed.compact_reals.as_ref().err().cloned(),
            Rewrite::CompactFontLayoutFollowed => self.owed.compact_layout.as_ref().err().cloned(),
            Rewrite::Type1FontFormatFollowed => self.owed.type1_format.as_ref().err().cloned(),
            Rewrite::SfntFontFormatFollowed => self.owed.sfnt_format.as_ref().err().cloned(),
            Rewrite::EncodingCmapRestated => self.owed.encoding_cmaps.as_ref().err().cloned(),
            Rewrite::CidKeyedProgramWritten => self.owed.cid_keyed_programs.as_ref().err().cloned(),
            Rewrite::FontProgramRefiled => self.owed.font_files.as_ref().err().cloned(),
            Rewrite::CollectionRestated => self.owed.collections.as_ref().err().cloned(),
            Rewrite::FilterNamesSpelledOut | Rewrite::UndecodableStreamRemoved => {
                self.owed.filter_names.as_ref().err().cloned()
            }
            Rewrite::HalftoneNameRemoved => self
                .owed
                .halftone_names
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.halftone_names_recorded.as_ref().err().cloned()),
            Rewrite::HalftoneWrittenDefault => self.owed.halftone_defaults.as_ref().err().cloned(),
            Rewrite::AssociatedFileMediaType => self.owed.media_types.as_ref().err().cloned(),
            Rewrite::HalftonePhaseRemoved => self.owed.halftone_phases.as_ref().err().cloned(),
            Rewrite::HalftoneOriginRemoved => self.owed.halftone_origins.as_ref().err().cloned(),
            Rewrite::DestinationProfileReferenceRemoved => {
                self.owed.profile_references.as_ref().err().cloned()
            }
            Rewrite::OverprintModeRestated => self.owed.overprint_modes.as_ref().err().cloned(),
            Rewrite::OverprintModeZeroed => self
                .owed
                .overprint_modes
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.overprint_modes_recorded.as_ref().err().cloned()),
            Rewrite::IdentityTransferFunctionRemoved | Rewrite::TransferFunctionRemoved => {
                self.owed.transfers.as_ref().err().cloned()
            }
            Rewrite::ProfileAlternateWritten => match &self.owed.profile_alternates {
                Err(because) => Some(because.clone()),
                Ok(alternates) => {
                    alternates.unlicensed_by(self.intent.as_ref().ok().map(|intent| intent.family))
                }
            },
            Rewrite::FontWidthArrayRestated | Rewrite::FontWidthsStated => {
                self.owed.font_widths.as_ref().err().cloned()
            }
            Rewrite::IccComponentCountRestated => {
                self.owed.component_counts.as_ref().err().cloned()
            }
            Rewrite::DuplicateProfileWrittenDeviceCmyk => {
                self.owed.duplicate_profiles.as_ref().err().cloned()
            }
            Rewrite::PacketHeaderAttributes
            | Rewrite::StrayCharacterDataRemoved
            | Rewrite::PacketRestatedInUtf8
            | Rewrite::PacketHeaderBeginRespelled => {
                self.owed.packet_headers.as_ref().err().cloned()
            }
            Rewrite::SymbolicTrueTypeEncodingRemoved => {
                self.owed.symbolic_encodings.as_ref().err().cloned()
            }
            Rewrite::StandardTrueTypeEncoding => {
                self.owed.standard_encodings.as_ref().err().cloned()
            }
            Rewrite::StandardRouteNames => self.owed.standard_route.as_ref().err().cloned(),
            Rewrite::TrueTypeCmapRestated => self.owed.cmap_restated.as_ref().err().cloned(),
            // The restatement goes unasked for a failed `.notdef` row only where a font the row
            // names has no program the copy reaches, so that is the reason it states, naming the
            // program's format (`doc/adr/2601`).
            Rewrite::NotdefGlyphGiven => match &self.owed.cmap_restated {
                Err(Because::NotBuiltYet(NOT_ASKED_FOR)) => {
                    Some(Because::NotBuiltYet(self.owed.notdef_not_given))
                }
                Err(because) => Some(because.clone()),
                Ok(restated) if restated.notdef_answered => None,
                Ok(_) => Some(Because::NotBuiltYet(self.owed.notdef_not_given)),
            },
            Rewrite::Type3NotdefRenamed => self.owed.type3_notdef.as_ref().err().cloned(),
            Rewrite::Type3GlyphDescribed => match &self.type3_glyphs {
                Err(because) => Some(because.clone()),
                Ok(described) => described
                    .fonts()
                    .any(|font| {
                        self.owed
                            .type3_notdef
                            .as_ref()
                            .is_ok_and(|renames| renames.at.contains_key(font))
                            || self
                                .type3_widths
                                .as_ref()
                                .is_ok_and(|restated| restated.char_procs.contains_key(font))
                    })
                    .then_some(Because::NotBuiltYet(
                        super::type3_glyphs::ALSO_ANOTHER_REWRITE,
                    )),
            },
            Rewrite::SharedDestinationProfile => self.owed.shared_profile.as_ref().err().cloned(),
            Rewrite::PageSharedDestinationProfile => {
                self.owed.page_profiles.as_ref().err().cloned()
            }
            Rewrite::SpotColorantEntry => self.owed.colorants.as_ref().err().cloned(),
            Rewrite::Jpeg2000ColourSpecifications => {
                self.owed.specifications.as_ref().err().cloned()
            }
            Rewrite::PreservedAsPage => self.preserved.as_ref().err().cloned(),
            Rewrite::ForbiddenAnnotationRemoved => {
                self.forbidden_annotations.as_ref().err().cloned()
            }
            Rewrite::HiddenAnnotationRemoved
            | Rewrite::HiddenAnnotationShown
            | Rewrite::AnnotationFlagsByShape => self.hidden_annotations.as_ref().err().cloned(),
            Rewrite::ReferenceXObjectProxied => self.reference_xobjects.as_ref().err().cloned(),
            Rewrite::Jpeg2000TranscodedToFlate => self.transcodes.as_ref().err().cloned(),
            Rewrite::ShippedCMapEmbedded => self.shipped_cmaps.as_ref().err().cloned(),
            Rewrite::ExtraAppearanceStatesRemoved => {
                self.extra_appearance_states.as_ref().err().cloned()
            }
            Rewrite::AutomaticStatesRemoved => self.automatic_states.as_ref().err().cloned(),
            Rewrite::NeedAppearancesCleared => self
                .form
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.field_appearances.as_ref().err().cloned())
                .or_else(|| {
                    self.field_appearances
                        .as_ref()
                        .ok()
                        .filter(|built| !built.unconstructed.is_empty())
                        .map(|_| Because::TheFence(WIDGET_APPEARANCE_NOT_CONSTRUCTED))
                }),
            Rewrite::XfaRemoved => self.xfa.as_ref().err().cloned(),
            Rewrite::EmbeddedFileRemoved => self.embedded_files.as_ref().err().cloned(),
            Rewrite::HexadecimalDigitCompleted => self.hexadecimal.as_ref().err().cloned(),
            Rewrite::IntegerWrittenAsReal => self.integer_reals.as_ref().err().cloned(),
            // A name written anew in the objects is written anew in the content that names them.
            Rewrite::InkRenamed => self.inks.as_ref().err().cloned(),
            Rewrite::WithinTheLimits => match &self.limits {
                Err(because) => Some(because.clone()),
                Ok(limits) if limits.renames() => self.integer_reals.as_ref().err().cloned(),
                Ok(_) => None,
            },
            Rewrite::RunWrittenAsDrawn => self
                .as_drawn
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.as_drawn_recorded.as_ref().err().cloned()),
            Rewrite::CatalogLanguageRestated => match &self.languages {
                Ok(restated) => restated.catalog_obstacle.clone(),
                Err(because) => Some(because.clone()),
            },
            Rewrite::MarkedLanguagesRestated => match &self.languages {
                Ok(restated) => restated.marked_obstacle.clone(),
                Err(because) => Some(because.clone()),
            },
            Rewrite::ExternalDataEmbedded => self.external_data.as_ref().err().cloned(),
            Rewrite::PageBoundaryRemoved => self.boundaries.as_ref().err().cloned(),
            Rewrite::ActualTextRemoved => self.actual_texts.as_ref().err().cloned(),
            Rewrite::AsciiDataAsDecoded => self.ascii_data.as_ref().err().cloned(),
            Rewrite::DamagedDataAsDecoded => self.base_standard.as_ref().err().cloned(),
            Rewrite::Type3WidthRestated => self
                .type3_widths
                .as_ref()
                .err()
                .cloned()
                .or_else(|| self.type3_widths_recorded.as_ref().err().cloned()),
            Rewrite::InformationMovedIntoThePacket => self.information.as_ref().err().cloned(),
            Rewrite::PreservedAsAttachment => self.attached.as_ref().err().cloned(),
            Rewrite::ForbiddenActionRemoved
            | Rewrite::AdditionalActionsRemoved
            | Rewrite::WidgetActionEntryRemoved => self.actions.as_ref().err().cloned(),
            Rewrite::SignatureValueRemoved => self.signatures.obstacle.clone(),
            Rewrite::ForeignPermissionHandlers => {
                self.owed.foreign_handlers.as_ref().err().cloned()
            }
            // Every other rewrite is decided by the standard and the requirement alone: it
            // either applies to an object or finds none, and finding none is not a refusal.
            _ => None,
        }
    }

    /// The Type 3 glyph procedures this conversion adds: the copies of procedures reached at a
    /// second width (`super::type3_widths`) and the procedures painting nothing given to codes
    /// their fonts did not describe (`super::type3_glyphs`).
    fn type3_procedures(&self) -> impl Iterator<Item = (ObjectId, Object)> + '_ {
        self.type3_widths
            .iter()
            .flat_map(|restated| restated.written.iter())
            .chain(
                self.type3_glyphs
                    .iter()
                    .flat_map(|described| described.written.iter()),
            )
            .map(|(id, object)| (*id, object.clone()))
    }

    /// The objects the conversion adds, in the source's numbering, for `super::rewrite::enter` to find.
    /// Writes each program the embedding, the metrics route or the `cmap` restatement added,
    /// restated to follow its format's specification, over the one they wrote (ADRs 7277, 7325
    /// and 7621).
    fn write_followed_programs_over(&self, out: &mut BTreeMap<ObjectId, Object>) {
        let followed = [
            self.owed
                .compact_layout
                .as_ref()
                .ok()
                .map(|followed| &followed.programs),
            self.owed
                .type1_format
                .as_ref()
                .ok()
                .map(|followed| &followed.programs),
            self.owed
                .sfnt_format
                .as_ref()
                .ok()
                .map(|followed| &followed.programs),
        ];
        for (id, program) in followed.into_iter().flatten().flatten() {
            if let Some(added) = out.get_mut(id) {
                added.clone_from(program);
            }
        }
    }

    /// Whether the program written as read at `id` is the metrics route's to write, its advances
    /// restated in the same bytes as read (ADR 3569).
    fn restated_from_the_program_as_read(&self, substitutes: &Substitutes, id: ObjectId) -> bool {
        substitutes.written_as_read.contains(&id)
            && self
                .metrics
                .as_ref()
                .is_ok_and(|metrics| metrics.at.contains_key(&id))
    }

    /// The `/Default` constructions' objects, each a profile stream and an array naming it: the
    /// `DeviceN` and the `ICCBased` `/DefaultCMYK`, the `/DefaultRGB`, the `/DefaultGray`, and the
    /// one a rejected destination profile is moved to (ADR 9816).
    fn add_defaults(&self, out: &mut BTreeMap<ObjectId, Object>) {
        let defaults = [
            self.default_cmyk
                .as_ref()
                .ok()
                .map(|default| &default.written),
            self.supplied_cmyk
                .as_ref()
                .ok()
                .map(|default| &default.written),
            self.default_rgb
                .as_ref()
                .ok()
                .map(|default| &default.written),
            self.default_gray
                .as_ref()
                .ok()
                .map(|default| &default.written),
        ];
        let moved = self
            .replaced_destination
            .as_ref()
            .ok()
            .and_then(|replaced| replaced.rejected.as_ref())
            .and_then(|rejected| rejected.moved.as_ref())
            .map(|moved| &moved.written);
        for (id, object) in defaults.into_iter().chain([moved]).flatten().flatten() {
            out.insert(*id, object.clone());
        }
        // A form's copy for each set of defaults is built where the walk meets it, from the object it is a copy of.
        if let Some(colours) = &self.owed.page_colours {
            for id in colours.copies.keys() {
                out.insert(*id, Object::Null);
            }
        }
        self.add_intent_profiles(out);
    }

    /// What the output intents name in place of a profile the target does not admit (ADR 10694), and
    /// the default colour spaces a page's become (ADR 10695).
    fn add_intent_profiles(&self, out: &mut BTreeMap<ObjectId, Object>) {
        if let Ok(replaced) = &self.replaced_destination {
            out.insert(replaced.to, replaced.written.clone());
        }
        if let Ok(profiles) = &self.owed.page_profiles {
            for (id, object) in &profiles.written {
                out.insert(*id, object.clone());
            }
        }
    }

    /// The streams that hold what an implementation limit moved: the ones bracketing a page restated in
    /// larger units (`doc/adr/2888`), and the ones holding a long string whole (ADR 10628).
    fn add_restated_within_bounds(&self, out: &mut BTreeMap<ObjectId, Object>) {
        if let Ok(boundaries) = &self.boundaries {
            for (id, object) in &boundaries.restated.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(limits) = &self.limits {
            for (id, object) in &limits.added {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(blended) = &self.blended {
            out.extend(blended.written.iter().cloned());
        }
    }

    pub(super) fn added(&self) -> BTreeMap<ObjectId, Object> {
        let mut out: BTreeMap<ObjectId, Object> = self.type3_procedures().collect();
        if let Ok(intent) = &self.intent
            && let Some(object) = &intent.written
        {
            out.insert(intent.destination, object.clone());
        }
        if let Ok(metadata) = &self.metadata
            && let Some(object) = &metadata.written
        {
            out.insert(metadata.at, object.clone());
        }
        self.add_defaults(&mut out);
        self.add_restated_within_bounds(&mut out);
        if let Ok(maps) = &self.to_unicode {
            for (id, object) in &maps.written {
                out.insert(*id, object.clone());
            }
        }
        // The maps a symbolic font's removed encoding is restated as (`doc/adr/4917`).
        if let Ok(sites) = &self.owed.symbolic_encodings {
            for (id, object) in sites.to_unicode.values() {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(encodings) = &self.owed.standard_encodings {
            for (id, object) in encodings.to_unicode.values() {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(rebuilt) = &self.parent_tree {
            for (id, object) in &rebuilt.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(appearances) = &self.appearances {
            for (id, object) in &appearances.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(built) = &self.field_appearances {
            for (id, object) in &built.written {
                out.insert(*id, object.clone());
            }
        }
        // Before the substitutes: a standard font defined here is written plain, and the font the
        // embedding route made of it is written over it at the same number.
        for resources in [&self.owed.form_resources, &self.owed.defined_resources]
            .into_iter()
            .flatten()
        {
            for (id, object) in &resources.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(substitutes) = &self.substitutes {
            for (id, object) in &substitutes.written {
                if !self.restated_from_the_program_as_read(substitutes, *id) {
                    out.insert(*id, object.clone());
                }
            }
        }
        if let Ok(metrics) = &self.metrics {
            for (id, object) in &metrics.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(states) = &self.owed.appearance_states {
            for (id, object) in &states.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(composed) = &self.preserved {
            for (id, object) in &composed.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(attached) = &self.attached {
            for (id, object) in &attached.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(shipped) = &self.shipped_cmaps {
            for (id, object) in &shipped.written {
                out.insert(*id, object.clone());
            }
        }
        if let Ok(transcodes) = &self.transcodes {
            for (id, object) in &transcodes.written {
                out.insert(*id, object.clone());
            }
        }
        for (id, object) in self.owed.written() {
            out.insert(*id, object.clone());
        }
        // Over the descriptors the embedding route wrote, and any copy a later route made of one.
        if let Ok(widths) = &self.owed.font_widths {
            widths.state_flags(&mut out);
        }
        // Last, because each followed program is made from what the routes above write at its
        // number, the owed `cmap` restatement's programs included (ADR 7621).
        self.write_followed_programs_over(&mut out);
        out
    }
}

/// `doc/pdf-a-mitigations.md` section 13.3's *owed, not optional* preparations, taken together.
///
/// A type of its own rather than seven more lines inside [`Prepared::of`], and the grouping is
/// the catalogue's own: each of these answers a requirement that was refused only because the
/// lossless rewrite had not been written. They share a rule with every other preparation —
/// **nothing is prepared that no failed requirement asked for** — so a conforming document has
/// its fonts, its annotations and its optional content left unread.
pub(super) struct Owed {
    /// The simple fonts whose widths-array length is restated, or why none are.
    pub(super) font_widths: Result<super::font_widths::WidthArrays, Because>,
    /// The graphics states and images whose rendering intent is restated, or why none are.
    pub(super) rendering_intents: Result<Sites, Because>,
    /// The dictionaries whose `/BM` array is restated as `Normal`, or why none are.
    pub(super) blend_modes: Result<Sites, Because>,
    /// The metadata streams that state `/Type /Metadata`, or why none do.
    pub(super) untyped_metadata: Result<Sites, Because>,
    /// The annotations whose normal appearance collapses to one state, or why none do.
    pub(super) appearance_states: Result<AppearanceStates, Because>,
    /// The optional content configurations whose `/Order` is completed, or why none are.
    pub(super) orders: Result<CompletedOrders, Because>,
    /// The pages given the resources dictionary they inherit, or why none are.
    pub(super) page_resources: Result<PageResources, Because>,
    /// The forms, patterns and appearances given the dictionary of their page, or why none are
    /// (`doc/adr/2500`).
    pub(super) form_resources: Result<ReaderResources, Because>,
    /// The colours of the forms that state no resources, where the streams were surveyed, and the
    /// copies of those that pages colour differently (ADR 10509).
    pub(super) page_colours: Option<PageColours>,
    /// The empty resources that define the names nothing defined, or why none do (`doc/adr/2500`).
    pub(super) defined_resources: Result<ReaderResources, Because>,
    /// The page tree nodes whose `/Count` is restated, or why none are (`doc/adr/2456`).
    pub(super) page_counts: Result<pdf_transform::page_tree::RestatedCounts, Because>,
    /// The page tree nodes restated where Table 30 rules out what they state, or why none are
    /// (`doc/adr/3905`).
    pub(super) page_nodes: Result<pdf_transform::page_tree::RestatedNodes, Because>,
    /// The page objects given `/Type /Page`, or why none are (`doc/adr/5870`).
    pub(super) page_types: Result<BTreeSet<ObjectId>, Because>,
    /// The font descriptors whose incomplete subset description goes, or why none do.
    pub(super) descriptor_sets: Result<DescriptorSets, Because>,
    /// The `CIDFont`s given `/CIDToGIDMap` `/Identity`, or why none are.
    pub(super) cid_to_gid: Result<sites::CidToGidSites, Because>,
    /// The font dictionaries given `/Type /Font`, or why none are (`doc/adr/2608`).
    pub(super) font_types: Result<sites::FontTypeSites, Because>,
    /// The `CIDFont`s that lose a `/CIDToGIDMap` Table 117 does not permit, by where each is
    /// written, or why none do (ADRs 5869, 9224).
    pub(super) cid_to_gid_removed: Result<sites::CidToGidRemovals, Because>,
    /// The fonts given their program's PostScript name, or why none are (ADR 3395).
    pub(super) base_font_names: Result<super::base_font_names::Restated, Because>,
    /// The kind each font stating none is given from its program (ADR 3409).
    pub(super) font_subtypes: Result<super::font_subtypes::Stated, Because>,
    /// The fonts whose maps this reader read past, written as read, or why they are not (ISO
    /// 19005-2 and ISO 19005-4 section 5.1, ADR 3570).
    pub(super) font_maps: Result<super::font_maps::Restated, Because>,
    /// The CFF programs whose digitless DICT reals are restated, or why none are (ADR 3426).
    pub(super) compact_reals: Result<super::compact_reals::Restated, Because>,
    /// The CFF programs restated in Technical Note #5176's layout, or why one is not (ADR 7277).
    pub(super) compact_layout: Result<super::compact_layout::Followed, Because>,
    /// The damaged font programs no page shows text with, which leave their descriptors (ADR
    /// 9815); empty where there is none.
    pub(super) unshown_programs: super::unshown_programs::Unshown,
    /// The Type 1 programs restated to follow Adobe Type 1 Font Format, or why one is not (ADR
    /// 7325).
    pub(super) type1_format: Result<super::type1_format::Followed, Because>,
    /// The sfnt programs whose font directory is laid out again, or why one is not (ADR 7557).
    pub(super) sfnt_format: Result<super::sfnt_format::Followed, Because>,
    /// The `Encoding` `CMap`s restated with `begincidchar`, or why none are (ADR 3428).
    pub(super) encoding_cmaps: Result<super::encoding_cmaps::Restated, Because>,
    /// The `CIDFontType0` programs written CID-keyed, or why none are (ADR 3446).
    pub(super) cid_keyed_programs: Result<super::cid_keyed_programs::Rekeyed, Because>,
    /// The font programs filed under the key and name of their format, or why none are (ADR 2307).
    pub(super) font_files: Result<super::font_files::Refiled, Because>,
    /// The `CIDFont`s whose `/CIDSystemInfo` is restated as their `CMap`'s, or why none is
    /// (ADR 2717).
    pub(super) collections: Result<super::collections::Restated, Because>,
    /// The packets whose header loses a deprecated attribute, or why none do.
    ///
    /// **Prepared by [`Prepared::of`] rather than here**, and the reason is the one the field
    /// above it does not have: a packet takes up to three edits and this is the first of them, so
    /// it has to exist before the property removal and the identification schema are worked out.
    pub(super) packet_headers: Result<Headers, Because>,
    /// The symbolic TrueType fonts whose `/Encoding` goes, or why none do.
    pub(super) symbolic_encodings: Result<Sites, Because>,
    /// The non-symbolic TrueType fonts given one of the two admitted names, or why none are.
    pub(super) standard_encodings: Result<StandardEncodings, Because>,
    /// The TrueType fonts whose shown codes are named so §9.6.5.4's own route reaches their
    /// glyphs, or why none are.
    pub(super) standard_route: Result<StandardRouteNames, Because>,
    /// The TrueType fonts whose program's `cmap` is restated, with the objects that hold them.
    pub(super) cmap_restated: Result<fonts::CmapRestated, Because>,
    /// What a `.notdef` row the restatement does not answer is refused with: the format of the
    /// program a font it names embeds, where the restatement does not extend that format
    /// (`doc/adr/2601`).
    pub(super) notdef_not_given: &'static str,
    /// The Type 3 fonts whose `.notdef` glyph is renamed, or why none are.
    pub(super) type3_notdef: Result<Type3Renames, Because>,
    /// The output intents pointed at one shared destination profile, or why none are.
    pub(super) shared_profile: Result<SharedProfile, Because>,
    /// The output intents and pages whose own arrays name one shared profile, or why none do.
    pub(super) page_profiles: Result<PageProfiles, Because>,
    /// The `/Colorants` entries each `DeviceN` colour space gains, or why none are written.
    pub(super) colorants: Result<ColorantEntries, Because>,
    /// The `JPXDecode` images whose colour specification boxes are reduced, or why none are.
    pub(super) specifications: Result<Specifications, Because>,
    /// The permissions dictionary's keys outside Table 263, or why none are removed.
    pub(super) foreign_handlers: Result<ForeignHandlers, Because>,
    /// The streams under a filter that is no abbreviation, each written absent by its role,
    /// or why one cannot be (`doc/adr/2689`); an abbreviation is spelled out either way.
    pub(super) filter_names: Result<super::undecodable::Undecodable, Because>,
    /// The halftones whose `HalftoneName` goes, or why none do.
    pub(super) halftone_names: Result<Sites, Because>,
    /// The associated files' streams given §14.13.2's unknown media type (`doc/adr/3357`).
    pub(super) media_types: Result<Sites, Because>,
    /// The graphics states whose `HT` is written `Default`, or why none are (`doc/adr/2034`).
    pub(super) halftone_defaults: Result<Sites, Because>,
    /// The graphics states whose `HTP` goes, or why none do (`doc/adr/2035`).
    pub(super) halftone_phases: Result<Sites, Because>,
    /// The graphics states whose `HTO` goes, or why none do (`doc/adr/2034`).
    pub(super) halftone_origins: Result<Sites, Because>,
    /// The output intents whose `DestOutputProfileRef` goes, or why none do (`doc/adr/2083`).
    pub(super) profile_references: Result<Sites, Because>,
    /// The graphics states whose overprint mode becomes 0, or why none do.
    pub(super) overprint_modes: Result<super::overprint::OverprintModes, Because>,
    /// The graphics states whose `/TR` goes, or why none do.
    pub(super) transfers: Result<super::transfer::TransferFunctions, Because>,
    /// The space each unreadable ICC profile's arrays are written as, or why none are.
    pub(super) profile_alternates: Result<super::icc::Alternates, Because>,
    /// The profiles whose `ICCBased` arrays are named `DeviceCMYK`, or why none are
    /// (`doc/adr/2098`).
    pub(super) duplicate_profiles: Result<super::duplicate_profiles::Duplicates, Because>,
    /// The `ICCBased` profile streams whose `N` is restated, or why none are (`doc/adr/2099`).
    pub(super) component_counts: Result<super::component_counts::ComponentCounts, Because>,
}

impl Owed {
    /// The objects the owed preparations add, at the spare numbers they took: the descriptors of
    /// fonts drawn only in mode 3, the refiled programs, the restated `cmap`s and the derived
    /// spot colourants' tint transforms.
    fn written(&self) -> impl Iterator<Item = (&ObjectId, &Object)> {
        let widths = self
            .font_widths
            .iter()
            .flat_map(|widths| widths.written.iter());
        let refiled = self
            .font_files
            .iter()
            .flat_map(super::font_files::Refiled::written);
        let restated = self
            .cmap_restated
            .iter()
            .flat_map(fonts::CmapRestated::written);
        let colorants = self
            .colorants
            .iter()
            .flat_map(|entries| entries.written.iter());
        widths.chain(refiled).chain(restated).chain(colorants)
    }

    /// Each of them, where a failed requirement asked for it.
    #[expect(
        clippy::too_many_lines,
        reason = "one field per preparation, each asked only where a failed requirement wants \
                  it; the list is read straight down, and splitting it would hide which \
                  preparation a rewrite is given behind a call"
    )]
    pub(super) fn of(
        plan: &ArchivePlan,
        document: &Document,
        (input, truetype_input): (&pdf_archive::Report, &pdf_archive::Report),
        spare: &mut Spare,
        failed: &BTreeSet<&'static str>,
        already: Already<'_>,
    ) -> Self {
        let wanted = |rewrite: Rewrite| wanted_by(failed, rewrite);
        let Already {
            packet_headers,
            survey,
            transfers,
            page_resources,
            form_resources,
            page_colours,
            defined_resources,
            truetype,
            undecodable,
            substitutes,
            cid_to_gid,
            font_maps,
            metrics,
            unshown_programs,
            to_unicode,
            page_profiles,
        } = already;
        let TrueTypeRoutes {
            symbolic_encodings,
            standard_encodings,
            standard_route,
            cmap_restated,
        } = truetype;
        let mut owed = Self {
            font_widths: asked(
                wanted(Rewrite::FontWidthArrayRestated) || wanted(Rewrite::FontWidthsStated),
                || super::font_widths::restated(document, input, substitutes, spare),
            ),
            rendering_intents: asked(wanted(Rewrite::RenderingIntent), || {
                sites::rendering_intents(document, input)
            }),
            blend_modes: asked(wanted(Rewrite::BlendModeNormal), || {
                sites::blend_modes(document, input)
            }),
            untyped_metadata: asked(wanted(Rewrite::MetadataStreamType), || {
                sites::untyped_metadata(input)
            }),
            appearance_states: asked(wanted(Rewrite::NormalAppearanceFromState), || {
                sites::appearance_states(document, input, spare)
            }),
            orders: asked(wanted(Rewrite::OptionalContentOrder), || {
                sites::completed_orders(document)
            }),
            page_resources,
            defined_resources,
            form_resources,
            page_colours,
            page_counts: asked(wanted(Rewrite::PageCountRestated), || {
                pdf_transform::page_tree::restated(document).map_err(Because::from)
            }),
            page_nodes: asked(wanted(Rewrite::PageTreeRestated), || {
                pdf_transform::page_tree::restated_nodes(document).map_err(Because::from)
            }),
            page_types: asked(wanted(Rewrite::PageTypeStated), || {
                sites::page_types(document, input)
            }),
            descriptor_sets: asked(wanted(Rewrite::DescriptorSetRemoved), || {
                sites::descriptor_sets(document, input)
            }),
            cid_to_gid,
            font_types: asked(wanted(Rewrite::FontTypeStated), || {
                sites::font_types(document, input, plan.target)
            }),
            cid_to_gid_removed: asked(wanted(Rewrite::CidToGidMapRemoved), || {
                sites::cid_to_gid_maps_removed(document, input, plan.target)
            }),
            base_font_names: asked(wanted(Rewrite::BaseFontNamed), || {
                super::base_font_names::restated(document, input)
            }),
            font_subtypes: asked(wanted(Rewrite::FontSubtypeStated), || {
                super::font_subtypes::stated(document, input, substitutes)
            }),
            font_maps,
            compact_reals: asked(wanted(Rewrite::CompactFontRealsRestated), || {
                super::compact_reals::restated(document, input, metrics)
            }),
            unshown_programs,
            // Prepared below, once the refiling it reads is.
            compact_layout: Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
            type1_format: Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
            sfnt_format: Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
            encoding_cmaps: asked(wanted(Rewrite::EncodingCmapRestated), || {
                super::encoding_cmaps::restated(document, input)
            }),
            // Prepared below, once every other program written at a font's object is.
            cid_keyed_programs: Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
            font_files: asked(wanted(Rewrite::FontProgramRefiled), || {
                let mut refiled = super::font_files::refiled(document, truetype_input, spare)?;
                refiled.keep_the_characters(
                    (document, plan.target, plan.counting()),
                    survey,
                    (to_unicode, wanted(Rewrite::FontMapsAsRead)),
                    spare,
                )?;
                Ok(refiled)
            }),
            collections: asked(wanted(Rewrite::CollectionRestated), || {
                super::collections::restated(document, input)
            }),
            filter_names: undecodable,
            halftone_names: asked(wanted(Rewrite::HalftoneNameRemoved), || {
                super::halftones::removal(document, input)
            }),
            media_types: asked(wanted(Rewrite::AssociatedFileMediaType), || {
                sites::media_types(document, input)
            }),
            halftone_defaults: asked(wanted(Rewrite::HalftoneWrittenDefault), || {
                super::halftones::defaults(document, input)
            }),
            halftone_phases: asked(wanted(Rewrite::HalftonePhaseRemoved), || {
                super::halftones::phases(document, input)
            }),
            halftone_origins: asked(wanted(Rewrite::HalftoneOriginRemoved), || {
                super::halftones::origins(document, input)
            }),
            profile_references: asked(wanted(Rewrite::DestinationProfileReferenceRemoved), || {
                sites::profile_references(document, input)
            }),
            overprint_modes: asked(wanted(Rewrite::OverprintModeRestated), || {
                let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
                super::overprint::zeroing(document, survey)
            }),
            profile_alternates: asked(
                wanted(Rewrite::ProfileAlternateWritten)
                    || failed.contains(pdf_archive::repairs::BASE_STANDARD),
                || Ok(super::icc::Alternates::of(document, plan.target, failed)),
            ),
            duplicate_profiles: asked(wanted(Rewrite::DuplicateProfileWrittenDeviceCmyk), || {
                let survey = survey.ok_or(Because::NotBuiltYet(NOT_ASKED_FOR))?;
                super::duplicate_profiles::collapse(document, survey)
            }),
            component_counts: asked(wanted(Rewrite::IccComponentCountRestated), || {
                super::component_counts::restated(document)
            }),
            transfers,
            packet_headers,
            symbolic_encodings,
            standard_encodings,
            type3_notdef: asked(wanted(Rewrite::Type3NotdefRenamed), || {
                sites::type3_notdef_renames(document, input)
            }),
            cmap_restated,
            notdef_not_given: if wanted(Rewrite::NotdefGlyphGiven) {
                fonts::notdef_not_given(document, input)
            } else {
                fonts::NOTDEF_NOT_GIVEN
            },
            standard_route,
            shared_profile: asked(wanted(Rewrite::SharedDestinationProfile), || {
                let catalog = document
                    .catalog()
                    .map_err(|_| Because::NotBuiltYet(NO_CATALOG))?;
                sites::shared_destination_profile(document, &catalog)
            }),
            page_profiles,
            colorants: asked(wanted(Rewrite::SpotColorantEntry), || {
                sites::colorant_entries(document, input, spare)
            }),
            specifications: asked(wanted(Rewrite::Jpeg2000ColourSpecifications), || {
                jpeg2000::reduce_specifications(document, input)
            }),
            foreign_handlers: asked(wanted(Rewrite::ForeignPermissionHandlers), || {
                signatures::foreign_handlers(document)
            }),
        };
        // A program the refiling files as another format is no program of the format in the
        // output, so each answer reads the refiling's, and what the metrics route and the
        // embedding write: the program judged is the one written (ADRs 7277 and 7325).
        owed.compact_layout = asked(wanted(Rewrite::CompactFontLayoutFollowed), || {
            super::compact_layout::followed(
                document,
                input,
                owed.font_files.as_ref().ok(),
                substitutes,
                metrics,
                owed.cmap_restated.as_ref().ok(),
                &owed.unshown_programs,
            )
        });
        owed.type1_format = asked(wanted(Rewrite::Type1FontFormatFollowed), || {
            super::type1_format::followed(
                document,
                input,
                owed.font_files.as_ref().ok(),
                substitutes,
                metrics,
                owed.cmap_restated.as_ref().ok(),
                &owed.unshown_programs,
            )
        });
        owed.sfnt_format = asked(wanted(Rewrite::SfntFontFormatFollowed), || {
            super::sfnt_format::followed(
                document,
                input,
                owed.font_files.as_ref().ok(),
                substitutes,
                metrics,
                owed.cmap_restated.as_ref().ok(),
                &owed.unshown_programs,
            )
        });
        owed.cid_keyed_programs = asked(wanted(Rewrite::CidKeyedProgramWritten), || {
            let layout = owed.compact_layout.as_ref().ok();
            let directory = owed.sfnt_format.as_ref().ok();
            let reals = owed.compact_reals.as_ref().ok();
            super::cid_keyed_programs::rekeyed(document, input, &|id| {
                // In the order the stream rewriter asks them, each made from the ones after it.
                layout
                    .and_then(|followed| followed.programs.get(&id))
                    .or_else(|| directory.and_then(|followed| followed.programs.get(&id)))
                    .or_else(|| reals.and_then(|restated| restated.programs.get(&id)))
                    .or_else(|| metrics.and_then(|metrics| metrics.at.get(&id)))
                    .cloned()
            })
        });
        owed
    }
}

/// Every signature the source carries, where the source is going to be rewritten.
///
/// A conforming source is copied byte for byte and keeps every signature it has, so nothing is
/// walked or hashed for it; a failing one is rewritten, and a rewrite invalidates every
/// signature whatever requirement asked for it — `doc/pdf-a-conversion-limits.md` section 3.6.
///
/// Where `document` is the structure this reader recovered from `source`, it is always rewritten
/// and the signatures are read against `source`, the only bytes they were ever made over
/// (`doc/adr/2523`).
fn signatures_if_rewritten(
    document: &Document,
    source: &Document,
    input: &pdf_archive::Report,
) -> Signatures {
    if !std::ptr::eq(document, source) {
        signatures::find_over(document, source)
    } else if input.verdict() == Verdict::Fails {
        signatures::find(document)
    } else {
        Signatures::default()
    }
}

/// The signatures the conversion removes, where the profile's `preserve` at
/// `file-structure/document-signature-states-no-digest` asks them recorded in the place `asked`
/// reads off the row (`record`'s `history` or `page`); empty otherwise.
///
/// `doc/pdf-a-mitigations.md`'s `preserve` at that site: the signer, the time and what verifying
/// each signature over the source found belong in the *file*, not only in a report somebody may not
/// have kept, because the output can carry no signature that still verifies (ISO 32000-2 §12.8.1).
/// Recorded only where the removal will be carried out — every signature reachable and
/// [`Loss::SignatureAssertion`] authorised — since a record of a removal no output made would be
/// false (ADR 9134).
pub(super) fn signatures_recorded<'s>(
    plan: &ArchivePlan,
    signatures: &'s Signatures,
    asked: fn(&super::config::Preservation) -> bool,
) -> &'s [signatures::SourceSignature] {
    let wanted = plan.preservations.iter().any(|preservation| {
        preservation.site == super::config::SIGNATURES_RECORDED && asked(preservation)
    });
    if wanted && signatures.obstacle.is_none() && plan.authorised.grants(Loss::SignatureAssertion) {
        &signatures.each
    } else {
        &[]
    }
}

/// The `xmpMM:History` parameters naming every signature the conversion removes, where the profile's
/// `record` names `history` at the signatures' `preserve` ([`signatures_recorded`]).
fn signatures_history(plan: &ArchivePlan, signatures: &Signatures) -> Option<String> {
    let each = signatures_recorded(plan, signatures, |preservation| {
        preservation.claim_in_history
    });
    if each.is_empty() {
        return None;
    }
    let each: Vec<String> = each.iter().map(super::report::describe_signature).collect();
    Some(format!(
        "{SIGNATURES_NO_LONGER_CARRIED}: {}",
        each.join("; ")
    ))
}

/// Why the source cannot be attached where the process cannot hold the file.
const SOURCE_NOT_HELD: &str = "the preserve asks the source attached whole, and this process \
     cannot hold the whole file in memory to file it as one embedded file stream (ADR 9166)";

/// The `xmpMM:History` parameters naming each permission handler the conversion removes, where the
/// profile's `preserve` at `file-structure/permissions-dictionary-keys` names `history` in `record`
/// and the row failed (ADR 9167).
///
/// The removal is `Mechanical` — no conforming processor can consult a handler Table 263 does not
/// define (ISO 32000-2 §12.8.6) — so nothing a reader saw is lost; what the entry keeps is what the
/// producer wrote, in the file rather than only in a report somebody may not have kept.
fn permissions_history(
    plan: &ArchivePlan,
    document: &Document,
    failed: &BTreeSet<&'static str>,
) -> Option<String> {
    let wanted = plan.preservations.iter().any(|preservation| {
        preservation.site == super::config::PERMISSIONS_RECORDED && preservation.claim_in_history
    });
    if !wanted || !failed.contains(super::config::PERMISSIONS_RECORDED) {
        return None;
    }
    let handlers = signatures::foreign_handlers(document).ok()?;
    if handlers.keys.is_empty() {
        return None;
    }
    let keys: Vec<String> = handlers.keys.iter().map(|key| format!("/{key}")).collect();
    Some(format!("{HANDLERS_NO_LONGER_NAMED}: {}", keys.join(", ")))
}

/// The sentence the history entry carries in front of the permission handlers a conversion removed.
const HANDLERS_NO_LONGER_NAMED: &str = "this document's permissions dictionary named handlers ISO \
     32000-2 Table 263 does not define, which no conforming processor can consult, and they are \
     removed";

/// The sentence the history entry carries in front of the signatures a conversion removed.
const SIGNATURES_NO_LONGER_CARRIED: &str = "this document's signatures are recorded, not carried, because no rewritten file can carry one \
     that verifies";

/// What [`Prepared::of`] has already worked out by the time the owed rewrites are prepared.
///
/// Two things rather than seven arguments, and each is here because its *order* matters: the
/// header cut has to exist before the two writers that edit the same packets, and the survey has
/// to be made once for the four preparations that ask what the pages drew.
pub(super) struct Already<'a> {
    /// The packets whose header attributes were cut, or why none were.
    packet_headers: Result<Headers, Because>,
    /// The one content-stream survey, where any preparation asked for one.
    survey: Option<&'a Survey>,
    /// The transfer functions removed, prepared before the packet that records them.
    transfers: Result<super::transfer::TransferFunctions, Because>,
    /// The pages given the resources dictionary they inherit, prepared before the forms' resources,
    /// which are given a copy of a form in such a page's copy.
    page_resources: Result<PageResources, Because>,
    /// The resources given to the forms that state none, prepared before the fonts they define.
    form_resources: Result<ReaderResources, Because>,
    /// The colours of those forms, prepared after what they are given.
    page_colours: Option<PageColours>,
    /// The names defined as empty resources, prepared before the fonts they define.
    defined_resources: Result<ReaderResources, Because>,
    /// The four TrueType preparations, made before the packet because the restated `cmap` is
    /// recorded in it.
    truetype: TrueTypeRoutes,
    /// The streams written absent, made before the packet that records them.
    undecodable: Result<super::undecodable::Undecodable, Because>,
    /// What the font substitution wrote, where it ran: a font given a face is given its kind
    /// there (ADR 3409).
    substitutes: Option<&'a Substitutes>,
    /// The `CIDFont`s given `/CIDToGIDMap` `/Identity`, made before the packet that records them.
    cid_to_gid: Result<sites::CidToGidSites, Because>,
    /// The fonts whose maps are written as read, made before the packet that records them.
    font_maps: Result<super::font_maps::Restated, Because>,
    /// What the metrics route writes, where it ran: a font program restated to follow its
    /// format's specification is made from it (ADRs 7277 and 7325).
    metrics: Option<&'a Metrics>,
    /// The damaged font programs no page shows text with, found before the packet that records
    /// them (ADR 9815).
    unshown_programs: super::unshown_programs::Unshown,
    /// The maps the rows about `/ToUnicode` write, where they write any.
    to_unicode: Option<&'a DerivedMaps>,
    /// The pages' own destination profiles, prepared before the packet that records one replaced
    /// (ADR 10510).
    page_profiles: Result<PageProfiles, Because>,
}

/// The preparations that put a rendered TrueType font's codes on §9.6.5.4's route.
///
/// Together because the restated `cmap` answers each of the three encoding rows where that
/// row's own preparation refuses (`Answer::OrStated`), so the four are decided as one
/// (`doc/adr/2520`).
struct TrueTypeRoutes {
    /// The symbolic fonts whose `/Encoding` is removed, or why none are.
    symbolic_encodings: Result<Sites, Because>,
    /// The non-symbolic fonts given one of the two admitted names, or why none are.
    standard_encodings: Result<StandardEncodings, Because>,
    /// The fonts whose shown codes are named so the route reaches their glyphs, or why none are.
    standard_route: Result<StandardRouteNames, Because>,
    /// The fonts whose program's `cmap` is restated, or why none are.
    cmap_restated: Result<fonts::CmapRestated, Because>,
}

/// The rewrites whose preparation reads what the pages drew.
///
/// Every one of them needs `pdf_archive::survey::Survey`, which walks each page's content
/// streams — so the walk is made once where any of them is wanted and not at all where none is.
const SURVEYED: [Rewrite; 20] = [
    Rewrite::PageSharedDestinationProfile,
    Rewrite::WithinTheLimits,
    Rewrite::DestinationProfileReplaced,
    Rewrite::IntegerWrittenAsReal,
    Rewrite::InlineInterpolationOff,
    Rewrite::InlineFlateInsteadOfLzw,
    Rewrite::Type3WidthRestated,
    Rewrite::Type3GlyphDescribed,
    Rewrite::PageResources,
    Rewrite::EmptyResourceDefined,
    Rewrite::MarkedLanguagesRestated,
    Rewrite::DuplicateProfileWrittenDeviceCmyk,
    Rewrite::OverprintModeRestated,
    Rewrite::SubstituteFontProgram,
    Rewrite::RestateFontMetrics,
    Rewrite::RestateVerticalFontMetrics,
    Rewrite::SymbolicTrueTypeEncodingRemoved,
    Rewrite::StandardTrueTypeEncoding,
    Rewrite::StandardRouteNames,
    Rewrite::NotdefGlyphGiven,
];

/// One preparation, run only where a failed requirement asked for it.
fn asked<T>(wanted: bool, prepare: impl FnOnce() -> Result<T, Because>) -> Result<T, Because> {
    if wanted {
        prepare()
    } else {
        Err(Because::NotBuiltYet(NOT_ASKED_FOR))
    }
}

/// Object numbers nothing in the source resolves to, for the objects a conversion adds.
///
/// From [`Document::next_object_number_searched`] — past every number the file states or names
/// (ADRs 2362, 10334) — and then checked one at a time:
/// **the objects a conversion adds are built in the source's numbering** like every other object
/// this verb rewrites, so a number that collided with a source object would silently replace it.
pub(super) struct Spare {
    /// The next number to try.
    pub(super) next: u32,
}

impl Spare {
    /// Begins where every writer in this tree numbers its first new object.
    pub(super) fn of(document: &Document) -> Self {
        Self {
            next: document.next_object_number_searched(),
        }
    }

    /// The next number the document resolves to nothing.
    pub(super) fn take(&mut self, document: &Document) -> Option<ObjectId> {
        for _ in 0..MAX_SPARE_NUMBERS {
            let id = ObjectId::new(self.next, 0);
            self.next = self.next.checked_add(1)?;
            if document.get(document.defined_id(id.number)) == Object::Null {
                return Some(id);
            }
        }
        None
    }
}

/// The failed requirements whose removal takes nothing from anybody in this document, so that the
/// conversion decides each [`super::decision::Decision::Mechanical`] and the page stating the
/// losses taken names none of them (ADR 9553).
///
/// Each condition is the one the decision's own step reads: the rollover and down appearances that
/// are the normal one again (ADR 6103), the reset of no field (ADR 6101), the additional actions
/// no event reaches (ADR 6125), the flags whose failing bit means nothing (ADR 8621) and the
/// properties only restated (ADR 4610).
fn rows_met_at_no_cost(
    failed: &BTreeSet<&'static str>,
    input: &pdf_archive::Report,
    document: &Document,
    hidden: Option<&HiddenAnnotations>,
    states: Option<&ExtraAppearanceStates>,
    actions: Option<&super::actions::Removals>,
    properties: Option<&Cleaned>,
) -> BTreeSet<&'static str> {
    use super::actions::{ADDITIONAL_ACTION_ROWS, RESET_ROW, never_fired, resets_nothing};
    let normal_again = states.is_some_and(ExtraAppearanceStates::loses_nothing);
    let mut met = BTreeSet::new();
    for id in failed.iter().copied() {
        let free = if id == super::hidden_for_good::SITE {
            hidden.is_some_and(super::hidden_for_good::removes_nothing)
        } else if id == RESET_ROW {
            actions.is_some() && resets_nothing(input, document)
        } else if ADDITIONAL_ACTION_ROWS.contains(&id) {
            actions.is_some_and(never_fired)
        } else if id == SCHEMA_REQUIREMENT {
            properties.is_some_and(Cleaned::only_restated)
        } else {
            normal_again
                && super::decision::rewrite_for(id) == Some(Rewrite::ExtraAppearanceStatesRemoved)
        };
        if free {
            met.insert(id);
        }
    }
    met
}

/// How many object numbers [`Spare`] tries before giving up.
const MAX_SPARE_NUMBERS: usize = 64;

/// ISO 19005-2 section 6.2.4.3's grey row, which any PDF/A output intent answers.
const DEVICE_GRAY_ROW: &str = "graphics/device-gray-needs-a-default-or-an-output-intent";

/// Why no `/DefaultCMYK` is kept where only photographed page groups asked for one.
const ONLY_PHOTOGRAPHED_GROUPS: &str = "the only transparency groups blending in DeviceCMYK are \
     the /Group entries of pages this conversion photographs, which are written without them";

/// Every annotation a target's part does not admit, and what taking each off the page costs.
///
/// ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1, as one population.
/// `pdf_archive::annotations_of_a_forbidden_subtype` is the reading and this is what the rewrite
/// and the `preserve` remedy are both built from, so neither can act on an annotation the
/// requirement's own predicate would have passed.
#[derive(Debug)]
pub(super) struct ForbiddenAnnotations {
    /// The objects to take out of their pages' `/Annots` arrays.
    ///
    /// The popup of a removed annotation is in here beside it: §12.5.6.14 makes a popup the
    /// window belonging to some other annotation, and one whose parent has gone is a window onto
    /// nothing.
    pub(super) at: BTreeSet<ObjectId>,
    /// Every annotation removed, in page order, for the report and for `preserve`.
    pub(super) removed: Vec<RemovedAnnotation>,
    /// Whether every annotation removed is one no reader draws anything for
    /// (`appended_pages::drew_nothing`, `doc/adr/3359`).
    pub(super) drew_nothing: bool,
}

/// One annotation a target does not admit, as the report names it and as `preserve` reads it.
///
/// **A list rather than a count**, for the reason `Conversion::removed` is one: an annotation that
/// is gone leaves nothing in the output to notice, and `doc/pdf-a-conversion-limits.md` section
/// 3.2 asks the report to say which page lost a mark. Whether it had one to lose is
/// [`Self::appearance`], because an annotation with no appearance stream took no mark off the
/// page when it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedAnnotation {
    /// The annotation object itself.
    pub at: ObjectId,
    /// The zero-based page it was on.
    pub page: usize,
    /// Its `/Subtype`, or the words for an annotation that states none.
    pub subtype: String,
    /// The form `XObject` its `/AP` `/N` names, where it names one.
    ///
    /// `Some` means the page loses a mark when the annotation goes — the marks
    /// `remedy = "preserve"` keeps. `None` means it drew nothing of its own.
    pub appearance: Option<ObjectId>,
    /// The `/F` value its producer wrote, where the flags are why it was removed.
    ///
    /// §12.5.3's Table 167 numbers the bits, and a report that says which of them the file set is
    /// what lets a reader see whether the annotation was hidden, kept off paper or kept off the
    /// screen. `None` where the removal was about the subtype rather than the flags.
    pub flags: Option<i64>,
    /// Why no page carries the marks a `preserve` row was asked to keep: the row's `on-failure =
    /// "discard"` took them with the annotation (ADR 8942), or its flags kept them from being drawn
    /// and the configuration's answer to those flags removes it (ADR 9551).
    ///
    /// `None` for an annotation whose marks were kept, one that drew nothing, and every removal no
    /// such row answered.
    pub marks_not_kept: Option<String>,
}

impl RemovedAnnotation {
    /// One removed annotation as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(
            vec![
                ("page".to_owned(), Value::count(self.page)),
                ("subtype".to_owned(), Value::text(self.subtype.clone())),
                (
                    "object".to_owned(),
                    Value::text(format!("{} {}", self.at.number, self.at.generation)),
                ),
                ("drew".to_owned(), Value::Bool(self.appearance.is_some())),
            ]
            .into_iter()
            .chain(
                self.flags
                    .map(|flags| ("flags".to_owned(), Value::Integer(flags))),
            )
            .chain(
                self.marks_not_kept
                    .as_ref()
                    .map(|because| ("marks_not_kept".to_owned(), Value::text(because.clone()))),
            )
            .collect(),
        )
    }
}

/// The requirement a removed property answers.
pub(super) const SCHEMA_REQUIREMENT: &str = "metadata/properties-use-known-schemas";

/// The requirement the container answers.
pub(super) const SCHEMAS_REQUIREMENT: &str = "metadata/extension-schemas-embedded";

/// ISO 19005-2 section 6.6.2.3.1's half that reaches inside a structure, the site
/// [`prepare_field_descriptions`] answers.
pub(super) const FIELDS_SITE: &str = "metadata/extension-schema-structure-fields-are-described";

/// The four requirements a fresh packet answers.
///
/// ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1. The data-model row is part 2's
/// alone; its identifier from [`pdf_archive::PacketFault::requirement`] is absent from a part 4
/// target's failed requirements because the rule does not bind there, and
/// [`prepare_fresh_packets`] tests that set before replacing a packet for this fault.
pub(super) const PACKET_REQUIREMENTS: [&str; 4] = [
    "metadata/xmp-packets-well-formed",
    "metadata/xmp-packets-state-one-rdf-element",
    "metadata/xmp-packets-meet-the-xmp-data-model",
    "metadata/xmp-packets-use-only-the-rdf-xmp-presents",
];

/// The packets this conversion replaces outright, because it cannot edit them.
#[derive(Debug, Default)]
pub(super) struct Fresh {
    /// The packet each such metadata stream is to carry in place of the one it holds.
    pub(super) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// What each stream's own packet broke, for the report, in object order.
    pub(super) replaced: Vec<ReplacedPacket>,
    /// The streams whose packet's one fault is a NUL as its header's `begin` value, carried with
    /// U+FEFF there instead of being replaced: every stream the rows failed at, or none (ADR 6429).
    pub(super) respelled: BTreeSet<ObjectId>,
}

impl Fresh {
    /// The fresh packet one stream is to carry, where it is one of these.
    pub(super) fn packet(&self, at: ObjectId) -> Option<&Vec<u8>> {
        self.packets.get(&at)
    }
}

/// The two embedded-file requirements, one per part, that a `preserve` by page answers.
pub(super) const ATTACHMENT_REQUIREMENTS: [&str; 2] = [
    "embedded-files/embedded-file-is-itself-pdfa",
    "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
];

/// Why appended pages a packet could not record are not appended.
const NO_PLACE_TO_RECORD_A_PRESERVATION: &str = "preserving this content on a page appended to \
     the document is allowed on condition that the page is recorded in the file's own \
     xmpMM:History (doc/adr/1014 section 5), and this document's XMP packet will not take that \
     entry, so the page is not appended either";

/// A construction whose provenance entry could not be written, withdrawn rather than left
/// unrecorded.
///
/// **`doc/adr/0927`'s condition, applied in one place because all three of them carry it.** The
/// owner's permissions to write something a producer did not are each conditional on the writing
/// being visible — for the `/DefaultCMYK` (`doc/questions/A48`) and for a substituted face
/// (`doc/pdf-a-conversion-limits.md` section 4.9, on ISO 19005-2 section 6.6.6's NOTE 1, which
/// names font substitution outright) that means an `xmpMM:History` entry in the file itself, and
/// for a removed property (section 4.2) it is sharper still: a property that is gone leaves
/// nothing in the output to notice.
///
/// `recorded` is the test on the *event* rather than on the packet — a packet edited for the
/// identification schema alone carries no action — so a construction whose entry the packet
/// would not take, or for which no clock answered, is not made at all.
fn unless_recorded<T>(
    built: Result<T, Because>,
    recorded: bool,
    because: &'static str,
) -> Result<T, Because> {
    match built {
        Ok(_) if !recorded => Err(Because::NotBuiltYet(because)),
        built => built,
    }
}

/// What becomes of a value the information rows' `unmapped = "carry"` cannot carry: their second
/// step where they name one, otherwise their `unreadable` answer (`doc/adr/2681`).
///
/// A row whose step list ends `append-statement` asks for a statement and hands its leftovers on;
/// the page lists them under the row this document failed, which is the requirement that asked
/// for the move, and under the first configured row where neither failed.
fn not_carried(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> NotCarried {
    let rows = || {
        plan.preservations
            .iter()
            .filter(|preservation| INFORMATION_REQUIREMENTS.contains(&preservation.site.as_str()))
    };
    let stating = rows().find(|preservation| {
        preservation.statement.is_some()
            && preservation.no_page_carries == super::config::Kind::Discard
    });
    if let Some(stating) = stating {
        let site = INFORMATION_REQUIREMENTS
            .iter()
            .find(|site| failed.contains(**site) && rows().any(|row| row.site == **site))
            .or_else(|| {
                INFORMATION_REQUIREMENTS
                    .iter()
                    .find(|site| **site == stating.site)
            });
        if let Some(site) = site {
            return NotCarried::Stated(site);
        }
    }
    if rows().any(|preservation| {
        preservation.no_page_carries == super::config::Kind::Discard
            || preservation.unreadable == super::config::Kind::Discard
    }) {
        NotCarried::Dropped
    } else {
        NotCarried::Refused
    }
}

/// Whether the information rows' statement page may be composed: a row this document failed names
/// `append-statement` as its second step (`doc/adr/2681`).
fn information_may_be_stated(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> bool {
    matches!(not_carried(plan, failed), NotCarried::Stated(_))
        && INFORMATION_REQUIREMENTS
            .iter()
            .any(|site| failed.contains(site))
}

/// ISO 19005-4 section 6.1.3's two rows, whose `unmapped` answer is one answer for both.
pub(super) const INFORMATION_REQUIREMENTS: [&str; 2] = [
    "file-structure/document-information-dictionary-needs-piece-info",
    "file-structure/document-information-dictionary-holds-only-a-modification-date",
];
