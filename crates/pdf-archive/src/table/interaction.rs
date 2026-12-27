//! ISO 19005-2 clauses 6.3 to 6.5 and ISO 19005-4 clauses 6.3 to 6.6: what a document lets a
//! reader *do* — its annotations, its form fields, its signatures and its actions.
//!
//! # The tranche where the two parts disagree, and where they do not
//!
//! Every other area of clause 6 is mostly one rule cited twice. This one is not, and the
//! difference is the whole of PDF/A-4's change of posture: ISO 19005-2 forbids everything that
//! could execute or that reaches outside the file, while ISO 19005-4 permits ECMAScript and
//! additional-actions dictionaries and puts the restriction on *when a processor may run them*
//! instead. The rows below are split wherever that happens: a rule the two parts state
//! differently is two rows, each citing the part that states it.
//!
//! The four sharpest divergences, each a row of its own:
//!
//! - **Annotation subtypes.** Part 2 admits the ISO 32000-1 set less `3D`, `Sound`, `Screen`
//!   and `Movie`; part 4 admits the ISO 32000-2 set less `Sound`, `Screen` and `Movie`, and
//!   then confines `3D` and `RichMedia` to PDF/A-4e and `FileAttachment` to PDF/A-4f. Those
//!   last two are [`Applies::Flavours`] rows, written the way the annexes leave them: the
//!   prohibition is the rule, and it binds every flavour the annex does not relax.
//! - **ECMAScript.** Part 2 forbids the action outright; part 4 permits it and constrains its
//!   execution, which is a processor obligation rather than a fact about the file. The same
//!   split, one step milder, holds for `SetOCGState` and `GoTo3DView`: forbidden outright by
//!   part 2, and by part 4 everywhere but a PDF/A-4e file.
//! - **Additional actions.** Part 2 forbids `/AA` on the catalog, on a page and on a widget or
//!   field; part 4 permits it on a widget and limits which trigger keys an `/AA` elsewhere may
//!   hold.
//! - **Annotation appearances.** Part 2 states the have-an-appearance rule itself; part 4's
//!   section 6.3.3 states only the `/N`-only rule and attributes the other to ISO 32000-2 §12.5.2,
//!   whose exempt list is one subtype longer.
//!
//! # The rows no document can fail
//!
//! This is the tranche where a processor's obligations are thickest, because part 4's whole change
//! of posture is to permit a construct and constrain what a reader *does* with it. The rows
//! that are [`Check::Processor`] — displaying an annotation's `/Contents`, rendering a form field
//! from its appearance rather than its value, running ECMAScript only on an explicit user action,
//! and showing the target of a `GoToR` action are among them — are
//! carried and named rather than left out, and they sit outside the coverage denominator: counting
//! them as debts this crate owes overstated the gap, and counting them as met would claim
//! something about a *program* in a verdict about a file.
//!
//! One row that looks like they do is not one, and the line is worth stating. ISO 19005-4 section
//! 6.4.1's rule about a stripped form's XFDF binds a processor **writing** a file, and a clause
//! that tells a writer what to do constrains the file it produces. It stays `Unchecked`, for a
//! different reason: a document with no XFDF attachment may simply be one nobody stripped, so this
//! crate cannot tell a conforming file from a violating one.
//!
//! # What the walks are bounded by
//!
//! Annotations are those the page tree reaches through `/Annots`, and fields those the
//! catalog's `/AcroForm` reaches through `/Fields`; an annotation dictionary that is in the
//! file but on no page and in no field tree is not visited, because nothing in the document
//! says it is an annotation of anything. Actions are those reachable from a place a reader
//! could perform one — `/OpenAction`, an `/AA` entry, an annotation's or field's `/A`, an
//! outline item's `/A`, the document-level ECMAScript name tree — followed through `/Next`.

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::outline::{Item, Outline};
use pdf_signature::signature::{Coverage, Excluded, Integrity, Signature, SignedEnd};
use pdf_signature::timestamp::TokenRefusal;
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::Examination;
use crate::finding::{Findings, Where};
use crate::requirement::{Applies, Check, Clauses, Requirement};
use crate::table::{stated_keys, states};
use crate::target::{Flavour, Part, Target};

mod pkcs7;

/// The rows this module contributes, which `super::TRANCHES` concatenates.
pub(super) static REQUIREMENTS: &[Requirement] = &[
    Requirement {
        id: "annotations/subtype-defined-in-iso-32000-1",
        asks: "Every annotation shall have a subtype ISO 32000-1 defines, and shall not be a \
               3D, Sound, Screen or Movie annotation.",
        clauses: Clauses::only_two("6.3.1"),
        applies: Applies::Always,
        check: Check::Implemented(subtype_permitted_by_part_two),
    },
    Requirement {
        id: "annotations/subtype-defined-in-iso-32000-2",
        asks: "Every annotation shall have a subtype ISO 32000-2 Table 171 defines, and shall \
               not be a Sound, Screen or Movie annotation.",
        clauses: Clauses::only_four("6.3.1"),
        applies: Applies::Always,
        check: Check::Implemented(subtype_permitted_by_part_four),
    },
    Requirement {
        id: "annotations/three-dimensional-only-in-engineering-files",
        asks: "A 3D or RichMedia annotation shall appear only in a PDF/A-4e file.",
        clauses: Clauses::only_four("6.3.1"),
        applies: Applies::Flavours(&[Flavour::Plain, Flavour::F]),
        check: Check::Implemented(no_three_dimensional_annotation),
    },
    Requirement {
        id: "annotations/file-attachment-only-in-embedded-file-files",
        asks: "A FileAttachment annotation shall appear only in a PDF/A-4f file.",
        clauses: Clauses::only_four("6.3.1"),
        applies: Applies::Flavours(&[Flavour::Plain, Flavour::E]),
        check: Check::Implemented(no_file_attachment_annotation),
    },
    Requirement {
        id: "annotations/three-dimensional-stream-format",
        asks: "A 3D stream dictionary's Subtype shall be U3D or PRC.",
        clauses: Clauses::only_four("B.2.2"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Implemented(three_dimensional_stream_format),
    },
    Requirement {
        id: "annotations/three-dimensional-artwork-displayed",
        asks: "A processor that can render 3D artwork shall display it as the base standard \
               defines, and one that cannot shall display the annotation's normal appearance.",
        clauses: Clauses::only_four("B.2.1"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Processor(
            "Annex B's one sentence about a file here is the format rule above; this pair is what \
             the two kinds of processor do with the artwork, and the appearance a file has to \
             carry for the second of them is the section 6.3.3 rows'",
        ),
    },
    Requirement {
        id: "annotations/flags-entry-present",
        asks: "Every annotation whose subtype is not Popup shall state an F entry holding its \
               annotation flags.",
        clauses: Clauses::both("6.3.2", "6.3.2"),
        applies: Applies::Always,
        check: Check::Implemented(flags_entry_present),
    },
    Requirement {
        id: "annotations/printable-and-visible",
        asks: "An annotation's F entry shall set the Print flag and clear the Hidden, \
               Invisible, ToggleNoView and NoView flags.",
        clauses: Clauses::both("6.3.2", "6.3.2"),
        applies: Applies::Always,
        check: Check::Implemented(printable_and_visible),
    },
    Requirement {
        id: "annotations/appearance-dictionary-present",
        asks: "Every annotation, except one whose subtype is Popup or Link and one whose Rect \
               is degenerate, shall have at least one appearance dictionary.",
        clauses: Clauses::only_two("6.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(appearance_dictionary_present_two),
    },
    Requirement {
        id: "annotations/appearance-dictionary-present-from-base-standard",
        asks: "Every annotation, except one whose subtype is Popup, Projection or Link and one \
               whose Rect is degenerate, shall have at least one appearance dictionary.",
        clauses: Clauses::only_four("6.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(appearance_dictionary_present_four),
    },
    Requirement {
        id: "annotations/appearance-dictionary-holds-only-normal",
        asks: "An annotation's appearance dictionary shall contain the N key and no other.",
        clauses: Clauses::both("6.3.3", "6.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(appearance_dictionary_holds_only_normal),
    },
    Requirement {
        id: "annotations/normal-appearance-shape",
        asks: "The N entry shall be an appearance subdictionary for a button field's widget and \
               an appearance stream for every other annotation.",
        clauses: Clauses::both("6.3.3", "6.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(normal_appearance_shape),
    },
    Requirement {
        id: "annotations/appearance-rendered-without-the-other-entries",
        asks: "A processor shall render an annotation from its appearance dictionary alone, \
               ignoring the colour, border, caption and style entries of the annotation \
               dictionary.",
        clauses: Clauses::only_two("6.3.3"),
        applies: Applies::Always,
        check: Check::Processor(
            "the file's half is the three rows above — an appearance is present, its dictionary \
             holds only N, and N has the right shape — and this sentence says what a processor \
             does with the entries it then has to leave alone. Part 4 states no equivalent \
             sentence, which is why this row is part 2's only",
        ),
    },
    Requirement {
        id: "annotations/appearance-graphics-conform",
        asks: "The graphics content of every appearance dictionary shall meet the same colour, \
               image, transparency and font rules as page content.",
        clauses: Clauses::only_four("6.3.3"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "delegated, and the delegation is real rather than promised: the sentence sends an \
             appearance dictionary's graphics to clause 6.2, and clause 6.2's rows already \
             reach it. The content survey walks every /AP entry of every page annotation as the \
             form XObject ISO 32000-2 section 12.5.5 makes it, so the colour, transparency, \
             operator and content-stream rows judge what an appearance stream draws exactly as \
             they judge a page's content, and the object-population rows reach the images, \
             profiles and fonts it uses because those are objects a cross-reference section \
             names. A predicate here would report those same failures under a clause number \
             that adds nothing to them. Two limits, and they are the survey's rather than this \
             row's: an appearance on no page's /Annots is not walked, nor is a shading's \
             function anywhere; and a fault inside an appearance is \
             reported against the page the annotation is on",
        ),
    },
    Requirement {
        id: "annotations/contents-displayable",
        asks: "An interactive processor shall offer a way to display the Contents entry of \
               every annotation except a signature widget.",
        clauses: Clauses::both("6.3.4", "6.3.4"),
        applies: Applies::Always,
        check: Check::Processor(
            "a requirement on the interactive processor rather than on the file: no property of \
             a document can satisfy or break it",
        ),
    },
    Requirement {
        id: "forms/field-value-not-used-for-rendering",
        asks: "A conforming processor shall render a form field from its appearance dictionary \
               rather than from the field's value.",
        clauses: Clauses::both("6.4.1", "6.4.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "a requirement on the processor's rendering rather than on the file; what the file \
             must carry for it to be satisfiable is the appearance-dictionary rows above",
        ),
    },
    Requirement {
        id: "forms/no-action-on-widget-or-field",
        asks: "A widget annotation dictionary or field dictionary shall not contain the A key.",
        clauses: Clauses::both("6.4.1", "6.4.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_action_on_widget_or_field),
    },
    Requirement {
        id: "forms/need-appearances-absent-or-false",
        asks: "The interactive form dictionary's NeedAppearances flag shall be absent or false.",
        clauses: Clauses::both("6.4.1", "6.4.1"),
        applies: Applies::Always,
        check: Check::Implemented(need_appearances_absent_or_false),
    },
    Requirement {
        id: "forms/removed-scripts-kept-as-xfdf",
        asks: "A processor that strips ECMAScript actions but keeps the form's logic shall keep \
               it as an XFDF embedded file whose relationship is FormData.",
        clauses: Clauses::only_four("6.4.1"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "it binds a processor that removes scripts while writing a file, so it says nothing \
             about a file being read: a document with no XFDF attachment may simply be one \
             nobody stripped",
        ),
    },
    Requirement {
        id: "forms/no-xfa-key",
        asks: "The interactive form dictionary shall not contain the XFA key.",
        clauses: Clauses::both("6.4.2", "6.4.2"),
        applies: Applies::Always,
        check: Check::Implemented(no_xfa_key),
    },
    Requirement {
        id: "forms/no-needs-rendering",
        asks: "The document catalog dictionary shall not contain the NeedsRendering key.",
        clauses: Clauses::both("6.4.2", "6.4.2"),
        applies: Applies::Always,
        check: Check::Implemented(no_needs_rendering),
    },
    Requirement {
        id: "signatures/signature-widgets-meet-the-annotation-rules",
        asks: "Every annotation belonging to a signature field shall meet the annotation flag \
               and appearance rules.",
        clauses: Clauses::both("6.4.3", "6.5.1"),
        applies: Applies::Always,
        check: Check::Implemented(signature_widgets_meet_the_annotation_rules),
    },
    Requirement {
        id: "signatures/signatures-use-signature-fields",
        asks: "A signature shall be specified through a signature field, as the base standard \
               defines one.",
        clauses: Clauses::both("6.4.3", "6.5.1"),
        applies: Applies::Always,
        check: Check::Implemented(signatures_use_signature_fields),
    },
    Requirement {
        id: "signatures/signing-does-not-break-conformance",
        asks: "A processor generating a signature appearance, or any other object, as part of \
               signing shall not thereby break the file's conformance.",
        clauses: Clauses::both("6.4.3", "6.5.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "a rule about what a signing processor may produce, and the file it produces is \
             judged by every other row of this table. A document in front of a validator has \
             already been signed or has not; nothing in it says what the signer would have done",
        ),
    },
    Requirement {
        id: "signatures/pades-profile",
        asks: "A digital signature shall conform to one of the PAdES profiles of ISO 32000-2 or \
               ISO 14533-3.",
        clauses: Clauses::only_four("6.5.2"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "half of the disjunction is ISO 14533-3, which this project does not hold, so a \
             signature departing from ISO 32000-2 §12.8.3.4 could still meet the clause by the \
             other route; `pdf_signature::signature::pades_departures` already answers the half we \
             can read",
        ),
    },
    Requirement {
        id: "signatures/timestamped-signature-meets-a-pades-t-profile",
        asks: "A signature given a timestamp, and that timestamp, shall comply with one of \
               ISO 14533-3's two PAdES-T profiles.",
        clauses: Clauses::only_four("6.5.2"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "the sentence's condition is one a file states — a timestamp added to a signature, \
             as a signature timestamp attribute or a document timestamp — so a file can fail it; \
             what it would fail is ISO 14533-3's PAdES-T profile, which this project does not \
             hold, and the half of `signatures/pades-profile` this crate can read does not \
             narrow to it",
        ),
    },
    Requirement {
        id: "signatures/timestamped-file-follows-the-base-standard",
        asks: "A timestamped conforming file shall follow the base standard's document \
               timestamp clause.",
        clauses: Clauses::only_four("6.5.3"),
        applies: Applies::Always,
        check: Check::Implemented(timestamped_file_follows_the_base_standard),
    },
    Requirement {
        id: "signatures/digest-covers-the-whole-file",
        asks: "A signature's digest shall be computed over the entire file, excluding only the \
               signature value itself.",
        clauses: Clauses::only_two("B.1"),
        applies: Applies::Always,
        check: Check::Implemented(digest_covers_the_whole_file),
    },
    Requirement {
        id: "signatures/signature-is-a-single-signer-cms-object",
        asks: "The signature value shall be a DER-encoded PKCS#7 object carrying at least the \
               signer's X.509 certificate and exactly one signer.",
        clauses: Clauses::only_two("B.1"),
        applies: Applies::Always,
        check: Check::Implemented(signature_is_a_single_signer_cms_object),
    },
    Requirement {
        id: "signatures/signature-object-conforms-to-pkcs7",
        asks: "The signature value shall be a PKCS#7 object conforming to the specification the \
               annex names.",
        clauses: Clauses::only_two("B.1"),
        applies: Applies::Always,
        check: Check::Implemented(signature_object_conforms_to_pkcs7),
    },
    Requirement {
        id: "signatures/revocation-information-is-a-signed-attribute",
        asks: "Revocation information, and as much of the certificate chain as is available, \
               shall be captured before the signature is completed, and the revocation \
               information shall be a signed attribute of it.",
        clauses: Clauses::only_two("B.1"),
        applies: Applies::Always,
        check: Check::Implemented(revocation_information_is_a_signed_attribute),
    },
    Requirement {
        id: "signatures/signature-handlers-available",
        asks: "A processor shall be able to call the appropriate signature handler, and shall \
               support the two subfilters the base standard documents.",
        clauses: Clauses::only_two("B.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "an obligation on the program rather than on the file: a conforming file may state \
             either subfilter, and what a processor can do about it is `doc/PLAN.md` section \
             5a's ledger to record",
        ),
    },
    Requirement {
        id: "signatures/signatures-validated-as-the-annex-describes",
        asks: "A processor validating a signature shall compare the document digest, validate \
               the certificate path at the indicated time, and check revocation status.",
        clauses: Clauses::only_two("B.2"),
        applies: Applies::Always,
        check: Check::Processor(
            "the whole subclause is a validation procedure a processor carries out, and no \
             property of a document satisfies or breaks it",
        ),
    },
    Requirement {
        id: "actions/no-launch-multimedia-or-form-actions",
        asks: "No action shall be of type Launch, Sound, Movie, ResetForm, ImportData, Hide, \
               Rendition or Trans.",
        clauses: Clauses::both("6.5.1", "6.6.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_launch_multimedia_or_form_actions),
    },
    Requirement {
        id: "actions/no-deprecated-set-state-or-no-op-actions",
        asks: "No action shall be one of the two deprecated actions earlier PDF specifications \
               called set-state and no-op.",
        clauses: Clauses::both("6.5.1", "6.6.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_deprecated_set_state_or_no_op_actions),
    },
    Requirement {
        id: "actions/no-javascript-action",
        asks: "No action shall be of type JavaScript.",
        clauses: Clauses::only_two("6.5.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_javascript_action),
    },
    Requirement {
        id: "actions/no-optional-content-or-view-action",
        asks: "No action shall be of type SetOCGState or GoTo3DView.",
        clauses: Clauses::only_two("6.5.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_optional_content_or_view_action),
    },
    Requirement {
        id: "actions/optional-content-or-view-action-only-in-engineering-files",
        asks: "A SetOCGState or GoTo3DView action shall appear only in a PDF/A-4e file.",
        clauses: Clauses::only_four("6.6.1"),
        applies: Applies::Flavours(&[Flavour::Plain, Flavour::F]),
        check: Check::Implemented(no_optional_content_or_view_action),
    },
    Requirement {
        id: "actions/named-action-is-page-navigation",
        asks: "A named action shall name one of NextPage, PrevPage, FirstPage and LastPage.",
        clauses: Clauses::both("6.5.1", "6.6.1"),
        applies: Applies::Always,
        check: Check::Implemented(named_action_is_page_navigation),
    },
    Requirement {
        id: "actions/named-actions-performed",
        asks: "A conforming interactive processor shall perform the base standard's action for \
               each of the four named actions the parts leave permitted.",
        clauses: Clauses::both("6.5.1", "6.6.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "the sentence beside the prohibition above, and it faces the other way: what the file \
             may name is the row above, and this is what a reader does when the user invokes one",
        ),
    },
    Requirement {
        id: "actions/no-additional-actions-dictionary",
        asks: "The document catalog, a page, a widget annotation and a field shall not state an \
               AA entry.",
        clauses: Clauses::only_two("6.5.2"),
        applies: Applies::Always,
        check: Check::Implemented(no_additional_actions_dictionary),
    },
    Requirement {
        id: "actions/additional-actions-outside-widgets-hold-only-annotation-triggers",
        asks: "An AA entry on the catalog, a page or a non-widget annotation shall hold no keys \
               but E, X, D, U, Fo and Bl.",
        clauses: Clauses::only_four("6.6.3"),
        applies: Applies::Always,
        check: Check::Implemented(additional_actions_hold_only_annotation_triggers),
    },
    Requirement {
        id: "actions/javascript-only-on-explicit-user-action",
        asks: "An interactive processor shall run an ECMAScript action only when a user invokes \
               it explicitly, and a non-interactive one shall never run it.",
        clauses: Clauses::only_four("6.6.2"),
        applies: Applies::Always,
        check: Check::Processor(
            "a requirement on when a processor executes a script, which no property of a \
             document can satisfy or break",
        ),
    },
    Requirement {
        id: "actions/external-targets-displayable",
        asks: "An interactive processor shall offer a way to display the file, destination and \
               URI a GoToR, GoToE, URI or SubmitForm action names.",
        clauses: Clauses::both("6.5.3", "6.6.4"),
        applies: Applies::Always,
        check: Check::Processor(
            "a requirement on what the interactive processor shows the reader rather than on \
             the file",
        ),
    },
    Requirement {
        id: "actions/a-processor-that-declines-scripts-says-so",
        asks: "An interactive processor that renders 3D content but does not process \
               ECMAScript actions shall tell the user so.",
        clauses: Clauses::only_four("B.3.1"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Processor(
            "an obligation on the program, and an unusual one: the annex lets a processor \
             decline the scripts a 3D annotation would run and requires it to say that it has. \
             Nothing in a file bears on it",
        ),
    },
    Requirement {
        id: "actions/on-instantiate-script-only-on-explicit-user-action",
        asks: "A processor that runs a 3D stream's OnInstantiate script shall run it only when \
               the user explicitly initiates an action.",
        clauses: Clauses::only_four("B.3.2"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Processor(
            "the annex permits a processor to ignore the entry outright, so a file may state it \
             and conform; what is constrained is when a processor that honours it may run the \
             script",
        ),
    },
];

/// ISO 32000-2 Table 171's annotation subtypes, less the three both parts forbid outright.
///
/// The `Sound`, `Screen` and `Movie` types are absent because ISO 19005-2 section 6.3.1 and ISO
/// 19005-4 section 6.3.1 each strike them by name, so a file naming one has broken the same rule
/// that a file naming a subtype outside the table has.
static PERMITTED_IN_PART_FOUR: &[&str] = &[
    "Text",
    "Link",
    "FreeText",
    "Line",
    "Square",
    "Circle",
    "Polygon",
    "PolyLine",
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Caret",
    "Stamp",
    "Ink",
    "Popup",
    "FileAttachment",
    "Widget",
    "PrinterMark",
    "TrapNet",
    "Watermark",
    "3D",
    "Redact",
    "Projection",
    "RichMedia",
];

/// The two subtypes ISO 32000-2 Table 171 marks `(PDF 2.0)`, and which ISO 32000-1 therefore
/// does not define.
///
/// Subtracting them from [`PERMITTED_IN_PART_FOUR`] is how ISO 19005-2 section 6.3.1's set is
/// obtained: the later table says of each row which edition introduced it, so what is left is the
/// earlier edition's set.
///
/// **This comment used to call that a derivation made "without reading ISO 32000-1, which this
/// project does not hold", and cited `Part::Two`'s note for it — a note that has said the opposite
/// since the owner obtained ISO 32000-1:2008 on 2026-09-07** (`doc/questions/A49`; the text is
/// `doc/PDF32000_2008.pdf` and `doc/md/ISO_32000-1_2008.md`). So the derivation is no longer the
/// only route to the set, and `the_part_two_subtypes_are_the_ones_iso_32000_1_defines` now holds
/// it to the table itself, spelled out from that edition's 12.5.6.1. It agrees, which is worth
/// having recorded: a subtraction that has been checked against the document it stands in for is a
/// different claim from one that has not. ADR 0964.
static ADDED_BY_ISO_32000_2: &[&str] = &["Projection", "RichMedia"];

/// The subtype ISO 19005-2 section 6.3.1 strikes and ISO 19005-4 section 6.3.1 only confines to
/// PDF/A-4e.
static THREE_DIMENSIONAL: &str = "3D";

/// One annotation a target's section 6.3.1 does not admit, with what it would take off the page.
///
/// **The reading as a population rather than as a verdict**, on the same footing as
/// [`MissingAppearance`] and `crate::properties_outside_their_schema`: a converter that removes
/// these annotations has to be given exactly the ones the requirement reported, and a findings
/// list is capped where a document's annotations are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForbiddenSubtype {
    /// The object the annotation is, where it is an indirect one.
    ///
    /// `None` for an annotation written directly into a page's `/Annots` array, which nothing
    /// that rewrites objects can reach.
    pub at: Option<ObjectId>,
    /// The zero-based page it is on.
    pub page: usize,
    /// Its `/Subtype`, where it states one.
    pub subtype: Option<String>,
    /// The object its `/AP` `/N` names, where that is a stream of its own.
    ///
    /// The one thing a removal takes off the page that the file could still hold somewhere else:
    /// §12.5.5 makes the normal appearance the marks a reader draws for the annotation, and
    /// `doc/adr/1099` is what keeping them costs. `None` where the annotation states no appearance
    /// stream — a subdictionary of states is `None` too, because no single stream is *the* normal
    /// appearance until the annotation's own `/AS` picks one, and §12.5.5's own words make that a
    /// question about which state the document is in.
    pub normal_appearance: Option<ObjectId>,
}

/// Whether a part's section 6.3.1 admits an annotation of this subtype at all.
///
/// The two rows above, read as one predicate: ISO 19005-2 section 6.3.1 admits the ISO 32000-1
/// set less `3D`, `Sound`, `Screen` and `Movie`, and ISO 19005-4 section 6.3.1 admits the ISO
/// 32000-2 Table 171 set less `Sound`, `Screen` and `Movie`.
///
/// **A part rather than a target, and the flavour conditions are deliberately outside it.** ISO
/// 19005-4 section 6.3.1's later paragraphs confine `3D` and `RichMedia` to PDF/A-4e and
/// `FileAttachment` to PDF/A-4f, and those are two rows of their own because the answer to them is
/// a different one: the flavour that admits the subtype is the shorter route, and for a
/// `FileAttachment` the file it names may stay in the document when the annotation does not. A
/// caller answering *this* predicate's refusals must not be given their population as well.
///
/// `None` — an annotation stating no `/Subtype` — is admitted by neither part: it is of no type
/// either edition's table defines, which is what the first sentence of each clause forbids.
#[must_use]
pub fn annotation_subtype_permitted(subtype: Option<&str>, part: Part) -> bool {
    let Some(subtype) = subtype else {
        return false;
    };
    if !PERMITTED_IN_PART_FOUR.contains(&subtype) {
        return false;
    }
    match part {
        Part::Two => !ADDED_BY_ISO_32000_2.contains(&subtype) && subtype != THREE_DIMENSIONAL,
        Part::Four => true,
    }
}

/// Every annotation of a subtype the target's part does not admit at all.
///
/// The population [`annotation_subtype_permitted`] rejects, in page order, with the normal
/// appearance each one would take off the page.
#[must_use]
pub fn annotations_of_a_forbidden_subtype(
    document: &Document,
    target: Target,
) -> Vec<ForbiddenSubtype> {
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter_map(|annotation| {
            let subtype = name_at(document, &annotation.dict, "Subtype");
            if annotation_subtype_permitted(subtype.as_deref(), target.part()) {
                return None;
            }
            Some(ForbiddenSubtype {
                at: annotation.id,
                page: annotation.page,
                subtype,
                normal_appearance: normal_appearance_stream(document, &annotation.dict),
            })
        })
        .collect()
}

/// Every annotation of a subtype ISO 19005-4 section 6.3.1 confines to PDF/A-4e, at a target that
/// is not one.
///
/// The population `no_three_dimensional_annotation` reports — a `3D` or `RichMedia` annotation
/// at PDF/A-4 or PDF/A-4f — in page order, in [`annotations_of_a_forbidden_subtype`]'s shape so
/// that one removal takes both. Empty at every other target, where the row does not bind.
/// `FileAttachment`, the other subtype section 6.3.1 confines to a flavour, is
/// [`file_attachments_outside_their_flavour`]'s, because its removal keeps the file it names.
#[must_use]
pub fn annotations_outside_the_engineering_flavour(
    document: &Document,
    target: Target,
) -> Vec<ForbiddenSubtype> {
    if !matches!(target, Target::Four(Flavour::Plain | Flavour::F)) {
        return Vec::new();
    }
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter_map(|annotation| {
            let subtype = name_at(document, &annotation.dict, "Subtype")?;
            if subtype != THREE_DIMENSIONAL && subtype != "RichMedia" {
                return None;
            }
            Some(ForbiddenSubtype {
                at: annotation.id,
                page: annotation.page,
                subtype: Some(subtype),
                normal_appearance: normal_appearance_stream(document, &annotation.dict),
            })
        })
        .collect()
}

/// Every `FileAttachment` annotation at a part 4 target that is not PDF/A-4f.
///
/// The population `no_file_attachment_annotation` reports — ISO 19005-4 section 6.3.1 confines
/// the subtype to PDF/A-4f — in [`annotations_of_a_forbidden_subtype`]'s shape, so that one removal
/// takes it with the others. Empty at every other target, where the row does not bind.
#[must_use]
pub fn file_attachments_outside_their_flavour(
    document: &Document,
    target: Target,
) -> Vec<ForbiddenSubtype> {
    if !matches!(target, Target::Four(Flavour::Plain | Flavour::E)) {
        return Vec::new();
    }
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter_map(|annotation| {
            let subtype = name_at(document, &annotation.dict, "Subtype")?;
            (subtype == "FileAttachment").then(|| ForbiddenSubtype {
                at: annotation.id,
                page: annotation.page,
                subtype: Some(subtype),
                normal_appearance: normal_appearance_stream(document, &annotation.dict),
            })
        })
        .collect()
}

/// One annotation whose stated flags ISO 19005 section 6.3.2 forbids.
///
/// The population [`flags_permitted`] rejects, read as a population rather than as a verdict for
/// [`ForbiddenSubtype`]'s reason: a converter acting on these has to be handed exactly the
/// annotations the requirement reported, and a findings list is capped where a document's
/// annotations are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForbiddenFlags {
    /// The object the annotation is, where it is an indirect one.
    ///
    /// `None` for an annotation written directly into a page's `/Annots` array, which nothing
    /// that rewrites objects can reach.
    pub at: Option<ObjectId>,
    /// The zero-based page it is on.
    pub page: usize,
    /// Its `/Subtype`, where it states one.
    pub subtype: Option<String>,
    /// The `/F` value the producer wrote, for a report that says what the file said.
    pub flags: i64,
    /// The object its `/AP` `/N` names, where that is a stream of its own.
    ///
    /// [`ForbiddenSubtype::normal_appearance`]'s reading, for the same reason: it is what a
    /// removal takes off the page, and `None` where the annotation drew nothing of its own.
    pub normal_appearance: Option<ObjectId>,
}

/// Whether a `/F` value meets what ISO 19005-2 and ISO 19005-4 section 6.3.2 require of one.
///
/// Both parts require the `Print` flag set and the `Hidden`, `Invisible`, `NoView` and
/// `ToggleNoView` flags clear. ISO 32000-2 §12.5.3 states the numbering the values are read by —
/// bits "from low-order to high-order, with the lowest-order bit numbered 1" — and every other
/// bit of Table 167 is the producer's and says nothing this requirement is about.
#[must_use]
pub const fn flags_permitted(flags: i64) -> bool {
    flags & PRINT != 0 && flags & (HIDDEN | INVISIBLE | NO_VIEW | TOGGLE_NO_VIEW) == 0
}

/// The `/F` value that meets section 6.3.2 and changes the fewest of the producer's other bits.
///
/// The `Print` bit set and the four forbidden ones cleared, with every remaining bit of Table 167
/// — `NoZoom`, `NoRotate`, `ReadOnly`, `Locked`, `LockedContents` — carried across untouched,
/// because none of them is what either part's section 6.3.2 is about.
#[must_use]
pub const fn flags_permitting(flags: i64) -> i64 {
    (flags | PRINT) & !(HIDDEN | INVISIBLE | NO_VIEW | TOGGLE_NO_VIEW)
}

/// Every annotation whose stated `/F` fails section 6.3.2, in page order.
///
/// **An annotation stating no `/F` at all is not here.** §12.5.2's Table 166 gives the entry a
/// default of 0, and the row about an absent entry is its own requirement with its own remedy;
/// this population is the annotations whose producer wrote flags the parts forbid.
#[must_use]
pub fn annotations_the_flags_forbid(document: &Document, target: Target) -> Vec<ForbiddenFlags> {
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter_map(|annotation| {
            let flags = document.get_key(&annotation.dict, "F").as_integer()?;
            if flags_permitted(flags) {
                return None;
            }
            Some(ForbiddenFlags {
                at: annotation.id,
                page: annotation.page,
                subtype: name_at(document, &annotation.dict, "Subtype"),
                flags,
                normal_appearance: normal_appearance_stream(document, &annotation.dict),
            })
        })
        .collect()
}

/// One annotation whose appearance dictionary states more than the normal appearance.
///
/// The population `appearance_dictionary_holds_only_normal` reports, read as a population for
/// [`ForbiddenSubtype`]'s reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraAppearances {
    /// The object the annotation is, where it is an indirect one.
    pub at: Option<ObjectId>,
    /// The zero-based page it is on.
    pub page: usize,
    /// The keys the appearance dictionary states beside `/N`, in the order it states them.
    ///
    /// ISO 32000-2 §12.5.5's Table 170 defines `/R` and `/D` and nothing else, so in a file whose
    /// producer wrote only what that table defines this is those two; a key neither the table nor
    /// either part admits is here as well, because both parts' section 6.3.3 name `/N` and
    /// exclude every other key by naming it.
    pub states: Vec<String>,
    /// Whether the dictionary states an `/N` at all.
    ///
    /// §12.5.5's Table 170 makes the default of both `/R` and `/D` "the value of the N entry", so
    /// a dictionary that states one is a dictionary a reader already falls back from — and one
    /// that states none has nothing to fall back to.
    pub normal: bool,
}

/// Every annotation whose appearance dictionary states a key other than `/N`, in page order.
#[must_use]
pub fn annotations_with_extra_appearance_states(
    document: &Document,
    target: Target,
) -> Vec<ExtraAppearances> {
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter_map(|annotation| {
            let Object::Dictionary(appearance) = document.get_key(&annotation.dict, "AP") else {
                return None;
            };
            let states: Vec<String> = stated_keys(document, &appearance)
                .into_iter()
                .filter(|key| key != "N")
                .collect();
            if states.is_empty() {
                return None;
            }
            Some(ExtraAppearances {
                at: annotation.id,
                page: annotation.page,
                states,
                // `states` is the list above; the table's reading of an entry is named in full.
                normal: super::states(document, &appearance, "N"),
            })
        })
        .collect()
}

/// The object an annotation's `/AP` `/N` names, where that object is a stream.
fn normal_appearance_stream(document: &Document, annotation: &Dictionary) -> Option<ObjectId> {
    let appearances = document.get_key(annotation, "AP");
    let normal = appearances.as_dict()?.get("N")?;
    let id = crate::named(document, normal)?;
    document.get(id).as_stream().map(|_| id)
}

/// ISO 32000-2 Table 167's flag values, which are `1 << (bit position - 1)`.
///
/// §12.5.3 states the numbering: bits run "from low-order to high-order, with the lowest-order
/// bit numbered 1", so Table 167's position 3 — `Print` — is the value 4.
const INVISIBLE: i64 = 1;
/// Table 167 bit 2.
const HIDDEN: i64 = 1 << 1;
/// Table 167 bit 3.
const PRINT: i64 = 1 << 2;
/// Table 167 bit 6.
const NO_VIEW: i64 = 1 << 5;
/// Table 167 bit 9.
const TOGGLE_NO_VIEW: i64 = 1 << 8;

/// The four named actions ISO 19005-2 section 6.5.1 and ISO 19005-4 section 6.6.1 leave permitted.
static PERMITTED_NAMED_ACTIONS: &[&str] = &["NextPage", "PrevPage", "FirstPage", "LastPage"];

/// The action types both parts forbid in every file.
static PROHIBITED_ACTIONS: &[&str] = &[
    "Launch",
    "Sound",
    "Movie",
    "ResetForm",
    "ImportData",
    "Hide",
    "Rendition",
    "Trans",
];

/// The two action types ISO 19005-2 forbids outright and ISO 19005-4 confines to PDF/A-4e.
static ENGINEERING_ACTIONS: &[&str] = &["SetOCGState", "GoTo3DView"];

/// ISO 19005-4 section 6.6.3's permitted keys in an additional-actions dictionary outside a widget.
///
/// They are ISO 32000-2 Table 197's annotation triggers, which is why an `/AA` on a catalog or
/// a page can hold none of them: Table 199's `/WC` and Table 198's `/O` are not in this list.
static ANNOTATION_TRIGGERS: &[&str] = &["E", "X", "D", "U", "Fo", "Bl"];

/// How many links of a `/Parent` chain are climbed for an inheritable entry, per field.
///
/// The field trees and the `/Next` chains are walked whole, each object once, which the file's own
/// size bounds. A climb is made again from every field, so a chain as long as the file would cost
/// its square; past this figure the climb is recorded as cut (ADR 9558).
const MAX_PARENT_LINKS: usize = pdf_syntax::serialize::MAX_FIELD_DEPTH;

// ---------------------------------------------------------------------------------------
// The walks every predicate below is built from.
// ---------------------------------------------------------------------------------------

/// One place inside a page, which is what an annotation's witness needs.
fn on_page(object: Option<ObjectId>, page: usize) -> Where {
    Where {
        object,
        page: Some(page),
        name: None,
    }
}

/// A name entry read as a string a report can print.
fn name_at(document: &Document, dictionary: &Dictionary, key: &str) -> Option<String> {
    document
        .get_key(dictionary, key)
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// Every annotation the page tree reaches, with the page it is on.
///
/// `/Annots` is a page's own array, and a file may name the same annotation twice in it, so the
/// identities seen are kept and a repeat is visited once — the same bound
/// `pdf_model::retrieval::annotations` applies, for the same reason.
fn for_each_annotation(exam: &Examination<'_>, mut visit: impl FnMut(&Where, &Dictionary)) {
    for annotation in exam.annotations() {
        visit(&on_page(annotation.id, annotation.page), &annotation.dict);
    }
}

/// The catalog's interactive form dictionary, where the document states one.
fn acro_form(document: &Document) -> Option<Dictionary> {
    let catalog = document.catalog().ok()?;
    document.get_key(&catalog, "AcroForm").as_dict().cloned()
}

/// Every node of the interactive form's field tree, fields and merged widgets alike.
///
/// §12.7.4.1 lets a terminal field's `/Kids` hold widget annotations rather than fields, and
/// both parts' prohibitions are addressed to "a widget annotation dictionary or field
/// dictionary" — so the walk visits every node and does not try to sort them.
fn for_each_field(document: &Document, mut visit: impl FnMut(&Where, &Dictionary)) {
    let Some(form) = acro_form(document) else {
        return;
    };
    // Depth first in the tree's order, on a stack of its own: §12.7.4.1 sets no depth. Each field
    // that is an object of its own is entered once and so is each array, which is what ends the
    // walk where a field written directly in an array names that array as its `/Kids` (ADR 9598).
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    let mut waiting: Vec<Object> = Vec::new();
    if let Some(roots) = array_once(document, form.get("Fields"), &mut seen) {
        waiting.extend(roots.iter().rev().cloned());
    }
    while let Some(entry) = waiting.pop() {
        let resolved = document.resolve(&entry);
        let Some(dictionary) = resolved.as_dict() else {
            continue;
        };
        if let Some(id) = crate::named(document, &entry)
            && !seen.insert(id)
        {
            continue;
        }
        let place = crate::named(document, &entry).map_or_else(Where::file, Where::object);
        visit(&place, dictionary);
        if let Some(kids) = array_once(document, dictionary.get("Kids"), &mut seen) {
            waiting.extend(kids.iter().rev().cloned());
        }
    }
}

/// The array `entry` holds or names, unless it names one `seen` holds already.
///
/// A dictionary written directly has no identity to remember, and it is met again only through an
/// object above it: a dictionary, which the walks remember when they enter it, or an array (§7.3.10
/// lets any object be labelled as an indirect one), which is remembered here.
fn array_once(
    document: &Document,
    entry: Option<&Object>,
    seen: &mut BTreeSet<ObjectId>,
) -> Option<Arc<[Object]>> {
    let entry = entry?;
    let Object::Array(items) = document.resolve(entry) else {
        return None;
    };
    if let Some(id) = crate::named(document, entry)
        && !seen.insert(id)
    {
        return None;
    }
    Some(items)
}

/// Every widget annotation and every field, each visited once.
///
/// The two populations overlap wherever §12.7.4.1's merged dictionary is both, and they are not
/// the same set either way round: a widget can sit in `/Annots` and in no field tree, and a
/// non-terminal field is in the tree and on no page.
fn for_each_widget_or_field(exam: &Examination<'_>, mut visit: impl FnMut(&Where, &Dictionary)) {
    let document = exam.document;
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    for_each_annotation(exam, |place, dictionary| {
        if name_at(document, dictionary, "Subtype").as_deref() != Some("Widget") {
            return;
        }
        if let Some(id) = place.object
            && !seen.insert(id)
        {
            return;
        }
        visit(place, dictionary);
    });
    for_each_field(document, |place, dictionary| {
        if let Some(id) = place.object
            && !seen.insert(id)
        {
            return;
        }
        visit(place, dictionary);
    });
}

/// A field entry, looked up through §12.7.4.1's `/Parent` chain.
///
/// `/FT` is inheritable, so a widget merged into a kid of a terminal field states no `/FT` of
/// its own and the rules that turn on the field type have to climb to find it.
fn inherited(document: &Document, dictionary: &Dictionary, key: &str) -> Option<String> {
    let mut node = dictionary.clone();
    let mut climbed: BTreeSet<ObjectId> = BTreeSet::new();
    for _ in 0..MAX_PARENT_LINKS {
        if let Some(value) = name_at(document, &node, key) {
            return Some(value);
        }
        // A chain back to a field already climbed states the entry nowhere.
        if let Some(id) = node
            .get("Parent")
            .and_then(|value| crate::named(document, value))
            && !climbed.insert(id)
        {
            return None;
        }
        let parent = document.get_key(&node, "Parent");
        node = parent.as_dict()?.clone();
    }
    let limit = u64::try_from(MAX_PARENT_LINKS).unwrap_or(u64::MAX);
    document.record_cut(pdf_syntax::Cut {
        bound: &crate::repairs::FIELD_PARENT_CHAIN,
        at: dictionary
            .get("Parent")
            .and_then(|value| crate::named(document, value))
            .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object),
        spent: limit.saturating_add(1),
        limit,
    });
    None
}

/// Every additional-actions dictionary on the catalog and on a page.
fn for_each_document_additional_actions(
    document: &Document,
    mut visit: impl FnMut(&Where, &Object),
) {
    if let Ok(catalog) = document.catalog()
        && states(document, &catalog, "AA")
    {
        visit(
            &Where::file().named("AA"),
            &document.get_key(&catalog, "AA"),
        );
    }
    for (index, page) in crate::every_page(document).enumerate() {
        let Some(page) = page else {
            continue;
        };
        // `/AA` is not one of §7.7.3.4's inheritable entries, so the page's own dictionary is
        // the whole of what it states.
        if states(document, &page.dict, "AA") {
            visit(
                &on_page(page.id, index).named("AA"),
                &document.get_key(&page.dict, "AA"),
            );
        }
    }
}

/// Every action dictionary the document reaches from a place a reader could perform one.
///
/// Both parts' prohibitions are about which actions a *file contains*, so the roots are every
/// entry the base standard defines as holding one, and each root's `/Next` chain is followed:
/// §12.6.2 makes a `/Next` action performed as surely as the action naming it.
fn for_each_action(exam: &Examination<'_>, mut visit: impl FnMut(&Where, &Dictionary)) {
    let document = exam.document;
    let mut roots: Vec<(Where, Object)> = Vec::new();
    let pages = Pages::new(document);
    if let Ok(catalog) = document.catalog() {
        if let Some(open) = catalog.get("OpenAction") {
            roots.push((Where::file().named("OpenAction"), open.clone()));
        }
        push_additional_actions(document, &catalog, &Where::file(), &mut roots);
        push_document_scripts(document, &catalog, &mut roots);
        let outline = Outline::read(document, &pages);
        push_outline_actions(document, &outline.items, &mut roots);
    }
    for_each_document_additional_actions(document, |place, actions| {
        if let Some(actions) = actions.as_dict() {
            for (key, entry) in actions.iter() {
                let trigger = String::from_utf8_lossy(key.as_bytes()).into_owned();
                roots.push((place.clone().named(trigger), entry.clone()));
            }
        }
    });
    for_each_annotation(exam, |place, annotation| {
        push_actions_of(document, annotation, place, &mut roots);
    });
    for_each_field(document, |place, field| {
        push_actions_of(document, field, place, &mut roots);
    });

    let mut seen = BTreeSet::new();
    for (place, root) in &roots {
        follow_actions(document, root, place, &mut seen, &mut visit);
    }
}

/// One dictionary's `/A` and every entry of its `/AA`, as action roots.
fn push_actions_of(
    document: &Document,
    dictionary: &Dictionary,
    place: &Where,
    roots: &mut Vec<(Where, Object)>,
) {
    if let Some(action) = dictionary.get("A") {
        roots.push((place.clone().named("A"), action.clone()));
    }
    push_additional_actions(document, dictionary, place, roots);
}

/// Every entry of a dictionary's `/AA`, as action roots.
fn push_additional_actions(
    document: &Document,
    dictionary: &Dictionary,
    place: &Where,
    roots: &mut Vec<(Where, Object)>,
) {
    let additional = document.get_key(dictionary, "AA");
    let Some(additional) = additional.as_dict() else {
        return;
    };
    for (key, entry) in additional.iter() {
        let named = String::from_utf8_lossy(key.as_bytes()).into_owned();
        roots.push((place.clone().named(named), entry.clone()));
    }
}

/// §12.6.4.17's document-level scripts, which are action dictionaries in a name tree.
///
/// The row this serves binds both parts, and the subclause is **12.6.4.16** in
/// ISO 32000-1:2008 — the edition PDF/A-2 adheres to, which calls the action JavaScript rather
/// than ECMAScript. The two editions describe the same name tree under `/JavaScript`.
fn push_document_scripts(
    document: &Document,
    catalog: &Dictionary,
    roots: &mut Vec<(Where, Object)>,
) {
    let tree = document.get_key(catalog, "Names");
    let Some(tree) = tree.as_dict() else {
        return;
    };
    let scripts = document.get_key(tree, "JavaScript");
    let Some(scripts) = scripts.as_dict() else {
        return;
    };
    let resolve = |object: &Object| document.resolve(object);
    // The walk's cut is recorded on the document rather than read as a tree that holds no more,
    // so a verdict over a tree cut short is "not fully read" (ADR 4397, review 2497's D05).
    let collected =
        pdf_syntax::tree::name_entries_within(scripts, &resolve, pdf_syntax::tree::MAX_TREE_PAIRS);
    if let Some(cut) = collected.cut {
        document.record_cut(cut);
    }
    for (key, entry) in collected.pairs {
        let script = String::from_utf8_lossy(&key).into_owned();
        roots.push((Where::file().named(script), entry));
    }
}

/// §12.3.3's outline items, each of which may carry an `/A`.
fn push_outline_actions(document: &Document, items: &[Item], roots: &mut Vec<(Where, Object)>) {
    for item in items {
        if let Some(action) = document
            .get(item.id)
            .as_dict()
            .and_then(|dict| dict.get("A"))
        {
            roots.push((Where::object(item.id).named("A"), action.clone()));
        }
        push_outline_actions(document, &item.children, roots);
    }
}

/// One action, and every action its `/Next` chain performs after it: each action that is an
/// object of its own once, and each `/Next` array once ([`array_once`]).
fn follow_actions(
    document: &Document,
    root: &Object,
    place: &Where,
    seen: &mut BTreeSet<ObjectId>,
    visit: &mut impl FnMut(&Where, &Dictionary),
) {
    let mut waiting: Vec<(Object, Where)> = vec![(root.clone(), place.clone())];
    while let Some((entry, place)) = waiting.pop() {
        // Only a dictionary is entered, so an array met where one action is asked for (an
        // `/OpenAction` naming a destination) is still read where a `/Next` names it.
        let resolved = document.resolve(&entry);
        let Some(dictionary) = resolved.as_dict() else {
            continue;
        };
        if let Some(id) = crate::named(document, &entry)
            && !seen.insert(id)
        {
            continue;
        }
        let here = match crate::named(document, &entry) {
            Some(id) => Where {
                object: Some(id),
                page: place.page,
                name: place.name.clone(),
            },
            None => place,
        };
        visit(&here, dictionary);
        let Some(next) = dictionary.get("Next") else {
            continue;
        };
        // An array read already is no dictionary, so nothing is entered for it above.
        match array_once(document, Some(next), seen) {
            Some(items) => {
                waiting.extend(items.iter().rev().map(|item| (item.clone(), here.clone())));
            }
            None => waiting.push((next.clone(), here)),
        }
    }
}

// ---------------------------------------------------------------------------------------
// 6.3 Annotations
// ---------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.3.1.
///
/// The permitted set is ISO 32000-2 Table 171 less the two rows that table marks `(PDF 2.0)` —
/// which is ISO 32000-1's set — less the four subtypes the clause strikes by name.
fn subtype_permitted_by_part_two(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        let Some(subtype) = name_at(document, annotation, "Subtype") else {
            findings.record(
                place.clone(),
                "an annotation states no Subtype, so it is of no type ISO 32000-1 defines",
            );
            return;
        };
        let known = PERMITTED_IN_PART_FOUR.contains(&subtype.as_str())
            && !ADDED_BY_ISO_32000_2.contains(&subtype.as_str());
        if !known || subtype == THREE_DIMENSIONAL {
            findings.record(
                place.clone().named(subtype),
                "an annotation is of a subtype PDF/A-2 does not permit",
            );
        }
    });
}

/// ISO 19005-4 section 6.3.1's first paragraph.
///
/// `3D`, `RichMedia` and `FileAttachment` are permitted here: this row is the table membership
/// and the three struck names, and the two rows below carry the flavour conditions the clause's
/// later paragraphs put on those three.
fn subtype_permitted_by_part_four(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        let Some(subtype) = name_at(document, annotation, "Subtype") else {
            findings.record(
                place.clone(),
                "an annotation states no Subtype, so it is of no type Table 171 defines",
            );
            return;
        };
        if !PERMITTED_IN_PART_FOUR.contains(&subtype.as_str()) {
            findings.record(
                place.clone().named(subtype),
                "an annotation is of a subtype PDF/A-4 does not permit",
            );
        }
    });
}

/// ISO 19005-4 section 6.3.1's third paragraph, which Annex B relaxes for PDF/A-4e alone.
fn no_three_dimensional_annotation(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        let Some(subtype) = name_at(document, annotation, "Subtype") else {
            return;
        };
        if subtype == THREE_DIMENSIONAL || subtype == "RichMedia" {
            findings.record(
                place.clone().named(subtype),
                "a 3D or RichMedia annotation is permitted only in a PDF/A-4e file",
            );
        }
    });
}

/// The two 3D formats ISO 19005-4 section B.2.2 admits, which are also the only two ISO 32000-2's
/// Table 311 recognises.
static THREE_DIMENSIONAL_FORMATS: &[&str] = &["U3D", "PRC"];

/// ISO 19005-4 section B.2.2, the one sentence of Annex B's 3D subclauses that is about a file.
///
/// The rest of ISO 19005-4 section B.2 is addressed to a processor — which artwork it displays, how it colour-manages
/// it — and `CLAUDE.md`'s clause-13 exclusion is about building that. Reading a name out of a
/// dictionary is neither, so this row is implemented while its neighbours are
/// [`Check::Processor`]: the exclusion is on the media engine, not on the validator.
///
/// **The population is where the sentence puts it and no wider.** section B.2.2 names the 3D stream
/// dictionary of ISO 32000-2 §13.6.3, and its own NOTE says that a stream reached from a
/// `RichMedia` assets tree *may* use another format — so a 3D stream is one a 3D annotation names
/// through `/3DD`, or one that declares itself with `/Type /3D`. An embedded file stream carrying
/// 3D data for a `RichMedia` annotation is neither, and is left alone.
///
/// Table 311 makes `/Type` optional and `/Subtype` required, which is why both routes are walked:
/// the `/3DD` route reaches a stream that states no `/Type`, and the `/Type` route reaches one no
/// annotation points at. An annotation's `/3DD` may be a 3D reference dictionary instead, whose
/// own `/3DD` is the stream (§13.6.3.3, Table 314), so that one step is followed.
fn three_dimensional_stream_format(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    // Gathered before anything is reported, because the two routes overlap: one stream a 3D
    // annotation names and that also declares `/Type /3D` is one stream, and reporting it twice
    // would count two faults against a document that has one.
    let mut judged: BTreeSet<ObjectId> = BTreeSet::new();
    let mut streams: Vec<(Where, Dictionary)> = Vec::new();

    for_each_annotation(exam, |place, annotation| {
        if name_at(document, annotation, "Subtype").as_deref() != Some(THREE_DIMENSIONAL) {
            return;
        }
        let shared = document.get_key(annotation, "3DD");
        // A stream has a dictionary of its own (§7.3.8.1) and is not one: named here, it is the
        // artwork itself.
        let names_it = match &shared {
            Object::Dictionary(reference) => reference,
            _ => annotation,
        };
        let artwork = document.get_key(names_it, "3DD");
        let Some(stream) = artwork.as_stream() else {
            return;
        };
        if let Some(id) = names_it
            .get("3DD")
            .and_then(|value| crate::named(document, value))
            && !judged.insert(id)
        {
            return;
        }
        streams.push((place.clone().named("3DD"), stream.dict.clone()));
    });

    for (id, object) in exam.objects() {
        if let Object::Stream(stream) = object
            && name_at(document, &stream.dict, "Type").as_deref() == Some(THREE_DIMENSIONAL)
            && judged.insert(*id)
        {
            streams.push((Where::object(*id), stream.dict.clone()));
        }
    }

    for (place, stream) in streams {
        match name_at(document, &stream, "Subtype") {
            Some(format) if THREE_DIMENSIONAL_FORMATS.contains(&format.as_str()) => {}
            Some(format) => findings.record(
                place.named(format),
                "a 3D stream states a format other than U3D or PRC",
            ),
            // Table 311 makes the entry required and section B.2.2 requires it to be one of two
            // values, so a stream stating none has satisfied neither.
            None => findings.record(
                place.named("Subtype"),
                "a 3D stream states no Subtype naming its format",
            ),
        }
    }
}

/// ISO 19005-4 section 6.3.1's fifth paragraph, which Annex A relaxes for PDF/A-4f alone.
fn no_file_attachment_annotation(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        if name_at(document, annotation, "Subtype").as_deref() == Some("FileAttachment") {
            findings.record(
                place.clone().named("FileAttachment"),
                "a FileAttachment annotation is permitted only in a PDF/A-4f file",
            );
        }
    });
}

/// ISO 19005-2 section 6.3.2, ISO 19005-4 section 6.3.2, first sentence.
///
/// ISO 32000-2 Table 166 makes `/F` optional with a default of 0; both parts make it required
/// on everything but a popup, which is why an absent entry is a finding here rather than a
/// value of zero read from the default.
///
/// The flags are ISO 32000-2 §12.5.3's annotation flags.
fn flags_entry_present(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        if name_at(document, annotation, "Subtype").as_deref() == Some("Popup") {
            return;
        }
        match document.get_key(annotation, "F") {
            Object::Integer(_) => {}
            Object::Null => findings.record(
                place.clone().named("F"),
                "an annotation states no F entry of annotation flags",
            ),
            other => findings.record(
                place.clone().named("F"),
                format!(
                    "an annotation's F entry is a {} rather than an integer",
                    other.type_name()
                ),
            ),
        }
    });
}

/// ISO 19005-2 section 6.3.2, ISO 19005-4 section 6.3.2, second sentence.
///
/// The flags are ISO 32000-2 §12.5.3's annotation flags.
fn printable_and_visible(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        let Some(flags) = document.get_key(annotation, "F").as_integer() else {
            return;
        };
        if flags & PRINT == 0 {
            findings.record(
                place.clone().named("Print"),
                "an annotation's F entry leaves the Print flag clear",
            );
        }
        for (bit, name) in [
            (HIDDEN, "Hidden"),
            (INVISIBLE, "Invisible"),
            (TOGGLE_NO_VIEW, "ToggleNoView"),
            (NO_VIEW, "NoView"),
        ] {
            if flags & bit != 0 {
                findings.record(
                    place.clone().named(name),
                    format!("an annotation's F entry sets the {name} flag"),
                );
            }
        }
    });
}

/// Whether `/Rect` states the degenerate rectangle both parts exempt from needing an appearance.
///
/// ISO 32000-2 §12.5.2's own Table 166 states the same two exceptions and settles the reading
/// of this one, in a NOTE dated 2020: the condition joins the two equalities with *and* rather
/// than *or*, to match what the PDF/A parts require. So a rectangle with zero width and a real
/// height is **not** exempt.
fn rect_is_degenerate(document: &Document, annotation: &Dictionary) -> bool {
    let rect = document.get_key(annotation, "Rect");
    let Some(items) = rect.as_array() else {
        return false;
    };
    let at = |index: usize| {
        items
            .get(index)
            .and_then(|item| document.resolve(item).as_number())
    };
    let (Some(first), Some(second), Some(third), Some(fourth)) = (at(0), at(1), at(2), at(3))
    else {
        return false;
    };
    // The clause asks whether the numbers the file *states* are equal, which is exact equality
    // of two values read from the same file rather than a comparison of two computed results.
    #[expect(
        clippy::float_cmp,
        reason = "the rule is about two numbers a producer wrote, not about a tolerance"
    )]
    let degenerate = first == third && second == fourth;
    degenerate
}

/// Whether the annotation states an appearance dictionary with any entry in it.
///
/// ISO 32000-2 §7.3.7:
///
/// > A dictionary entry whose value is null (see 7.3.9, "Null object") shall be treated the same
/// > as if the entry does not exist.
///
/// So an `/AP` every entry of which is null — `/N 0 0 R` is one, by §7.3.10's reference to an
/// undefined object — states no entry, as an empty one does, and describes no appearance.
pub fn states_an_appearance(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "AP")
        .as_dict()
        .is_some_and(|appearance| {
            appearance
                .iter()
                .any(|(_, entry)| !document.resolve(entry).is_null())
        })
}

/// Whether the annotation states an appearance dictionary at all, on [`states_an_appearance`]'s
/// reading.
fn has_appearance(document: &Document, annotation: &Dictionary) -> bool {
    states_an_appearance(document, annotation)
}

/// The body ISO 19005-2 section 6.3.3 and ISO 32000-2 §12.5.2 share, with the exempt subtypes
/// named.
fn appearance_dictionary_present(
    exam: &Examination<'_>,
    findings: &mut Findings,
    exempt: &[&str],
    what: &'static str,
) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        if wants_an_appearance(document, annotation, exempt) {
            findings.record(place.clone().named("AP"), what);
        }
    });
}

/// Whether ISO 19005 requires an appearance dictionary of this annotation and it states none.
fn wants_an_appearance(document: &Document, annotation: &Dictionary, exempt: &[&str]) -> bool {
    if name_at(document, annotation, "Subtype")
        .as_deref()
        .is_some_and(|name| exempt.contains(&name))
    {
        return false;
    }
    !rect_is_degenerate(document, annotation) && !has_appearance(document, annotation)
}

/// The subtypes each part's section 6.3.3 exempts from needing an appearance dictionary.
///
/// Part 4's list is longer by `Projection`, which PDF 2.0 added and ISO 19005-2 could not have
/// named — the difference [`appearance_dictionary_present_four`] exists for.
const fn exempt_from_an_appearance(part: Part) -> &'static [&'static str] {
    match part {
        Part::Two => &["Popup", "Link"],
        Part::Four => &["Popup", "Projection", "Link"],
    }
}

/// One annotation ISO 19005 requires an appearance dictionary of, which states none.
///
/// **The reading as a population rather than as a verdict**, on the same footing as
/// `crate::properties_outside_their_schema`: a converter that constructs the missing appearance
/// has to be given exactly the annotations the requirement reported, and a findings list is
/// capped where a document's annotations are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAppearance {
    /// The object the annotation is, where it is an indirect one.
    ///
    /// `None` for an annotation written directly into a page's `/Annots` array, which nothing
    /// that rewrites objects can reach.
    pub at: Option<ObjectId>,
    /// The zero-based page it is on.
    pub page: usize,
    /// Its `/Subtype`, where it states one.
    pub subtype: Option<String>,
}

/// Every annotation the target's own section 6.3.3 requires an appearance dictionary of and which
/// states none.
#[must_use]
pub fn annotations_without_an_appearance(
    document: &Document,
    target: Target,
) -> Vec<MissingAppearance> {
    let exam = Examination::new(document, target);
    let exempt = exempt_from_an_appearance(target.part());
    exam.annotations()
        .iter()
        .filter(|annotation| wants_an_appearance(document, &annotation.dict, exempt))
        .map(|annotation| MissingAppearance {
            at: annotation.id,
            page: annotation.page,
            subtype: name_at(document, &annotation.dict, "Subtype"),
        })
        .collect()
}

/// One widget annotation Table 224's writer obligation asks for an appearance stream.
///
/// **The reading as a population rather than as a verdict**, on the same footing as
/// [`MissingAppearance`]: the `/NeedAppearances` row reports one finding at one flag, and a
/// converter clearing that flag has to be given every widget the flag's own condition is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleWidget {
    /// The object the annotation is, where it is an indirect one.
    ///
    /// `None` for a widget written directly into a page's `/Annots` array, which nothing that
    /// rewrites objects can reach.
    pub at: Option<ObjectId>,
    /// The zero-based page it is on.
    pub page: usize,
}

/// Every visible widget annotation the file provides no normal appearance for, in page order.
///
/// ISO 32000-2 §12.7.3's Table 224 states the condition a writer may leave `/NeedAppearances`
/// absent under:
///
/// > A PDF writer shall include this key, with a value of true , if it has not provided appearance
/// > streams for all visible widget annotations present in the document.
///
/// So the population is the widgets that obligation is unmet at: visible, and with no `/N` in
/// their appearance dictionary. §12.5.3's Table 167 decides *visible* — a widget whose `Hidden` or
/// `NoView` bit is set is one no reader draws — and §12.5.5's Table 170 makes `/N` "the
/// annotation's normal appearance", which is what a reader draws when neither of the other two
/// states applies. A widget whose `/N` is a subdictionary of states rather than a stream has been
/// provided for as well: §12.5.2's Table 166 makes `/AS` select among them, and §12.7.5.2.3 makes
/// those states what a check box's value chooses between.
#[must_use]
pub fn visible_widgets(document: &Document, target: Target) -> Vec<VisibleWidget> {
    let exam = Examination::new(document, target);
    exam.annotations()
        .iter()
        .filter(|annotation| {
            name_at(document, &annotation.dict, "Subtype").as_deref() == Some("Widget")
        })
        .filter(|annotation| {
            let flags = document
                .get_key(&annotation.dict, "F")
                .as_integer()
                .unwrap_or(0);
            flags & (HIDDEN | NO_VIEW) == 0
        })
        .filter(|annotation| {
            document
                .get_key(&annotation.dict, "AP")
                .as_dict()
                .is_none_or(|appearance| !states(document, appearance, "N"))
        })
        .map(|annotation| VisibleWidget {
            at: annotation.id,
            page: annotation.page,
        })
        .collect()
}

/// ISO 19005-2 section 6.3.3's first paragraph, whose exempt subtypes are `Popup` and `Link`.
fn appearance_dictionary_present_two(exam: &Examination<'_>, findings: &mut Findings) {
    appearance_dictionary_present(
        exam,
        findings,
        exempt_from_an_appearance(Part::Two),
        "an annotation has no appearance dictionary",
    );
}

/// ISO 19005-4 section 6.3.3, whose NOTE 1 attributes this rule to ISO 32000-2 §12.5.2 rather than
/// restating it.
///
/// **That is a real difference between the parts and not a formality.** Table 166's own wording
/// exempts a third subtype, `Projection`, which PDF 2.0 added and which ISO 19005-2 could not
/// have named; so the part-4 row is a separate row with a longer exempt list, and the clause
/// cited is where PDF/A-4 addresses annotation appearances.
fn appearance_dictionary_present_four(exam: &Examination<'_>, findings: &mut Findings) {
    appearance_dictionary_present(
        exam,
        findings,
        exempt_from_an_appearance(Part::Four),
        "an annotation has no appearance dictionary",
    );
}

/// ISO 19005-2 section 6.3.3, ISO 19005-4 section 6.3.3: an appearance dictionary holds `/N` and
/// nothing else.
fn appearance_dictionary_holds_only_normal(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        let Object::Dictionary(appearance) = document.get_key(annotation, "AP") else {
            return;
        };
        for key in stated_keys(document, &appearance) {
            if key != "N" {
                findings.record(
                    place.clone().named(key),
                    "an appearance dictionary states a key other than N",
                );
            }
        }
    });
}

/// ISO 19005-2 section 6.3.3, ISO 19005-4 section 6.3.3: what the `/N` entry's value has to be.
///
/// A button field's widget needs the subdictionary of appearance states ISO 32000-2 §12.7.5.2.3
/// describes — **12.7.4.2.3 in ISO 32000-1:2008**, which is the edition a PDF/A-2 file adheres
/// to and in which the field-type subclauses are one level up — one per value the button takes;
/// every other annotation has one appearance and therefore a stream. `/FT` is inheritable, so the field type is looked up through `/Parent`.
///
/// # Two clarifications, both of which this row already satisfies
///
/// The published sentence is short and two of its readings have been resolved by the ISO working
/// group, which is why the record is cited beside a verdict here:
///
/// - **`TechNote 0010` A012**: a push button has no permanent value and so only one appearance,
///   which reads as though it should carry a stream — and the resolution is that it shall not.
///   Every field of type `Btn` takes an appearance subdictionary as the value of `/N`, a push
///   button included, even where the subdictionary holds a single entry. So the test above is on
///   the field type alone and admits no push-button exception.
/// - **`TechNote 0010` A023**: where a widget is not merged with its field — a radio group's kids,
///   for instance — the annotation dictionary has no `/FT` of its own, and reading the key off the
///   annotation would make the sentence say nothing about it. The resolution reads the field type
///   from the parent form field dictionary in that case, which is what `inherited` does: merged,
///   the key is on the annotation; unmerged, it is found through `/Parent`.
///
/// Both resolutions name parts 1 to 3, and the citation carries their reach. This row binds ISO
/// 19005-4 as well, whose section 6.3.3 states the sentence in the same words about the same
/// inheritable key — so the predicate is one predicate, and under part 4 the reading rests on
/// part 4's own text rather than on a resolution that does not name it.
fn normal_appearance_shape(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_annotation(exam, |place, annotation| {
        if let Some(wrong) = misshapen_normal_appearance(document, annotation) {
            findings.record(place.clone().named("N"), wrong);
        }
    });
}

/// What is wrong with the form of an annotation's `/N`, for [`normal_appearance_shape`]; `None`
/// where it is of the form its field type asks for, or there is no appearance dictionary.
fn misshapen_normal_appearance(
    document: &Document,
    annotation: &Dictionary,
) -> Option<&'static str> {
    let Object::Dictionary(appearance) = document.get_key(annotation, "AP") else {
        return None;
    };
    let button = name_at(document, annotation, "Subtype").as_deref() == Some("Widget")
        && inherited(document, annotation, "FT").as_deref() == Some("Btn");
    let normal = appearance
        .get("N")
        .map_or(Object::Null, |entry| document.resolve(entry));
    match (&normal, button) {
        (Object::Dictionary(states), true) if names_no_appearance(document, states) => {
            Some("a button widget's N subdictionary maps no state to an appearance stream")
        }
        (Object::Dictionary(_), true) | (Object::Stream(_), false) => None,
        (Object::Null, _) => Some("an appearance dictionary states no N entry"),
        (_, true) => Some("a button widget's N entry is not an appearance subdictionary"),
        (_, false) => Some("an annotation's N entry is not an appearance stream"),
    }
}

/// Whether an appearance subdictionary maps no state to an appearance stream, and names something
/// other than one.
///
/// ISO 32000-2 §12.5.5 defines the subdictionary by what its values are:
///
/// > In the latter case, the subdictionary shall define multiple appearance streams corresponding
/// > to different appearance states of the annotation.
///
/// so a subdictionary that maps no state to a stream (`issue15557`'s `/Off` and `/Yes`, each the
/// *name* `null`) defines no appearance at all and is not the subdictionary ISO 19005-2 section
/// 6.3.3 asks for. One that defines a stream for some state and names something else for another
/// (`checkbox-bad-appearance`'s `/Off /Off`) is that subdictionary with an entry that defines
/// nothing, which §7.3.9 reads for a null value and this row reads the same way for any value that
/// is no stream. A subdictionary whose every value is null states nothing either way, and is left
/// to the rows about an annotation's appearance being present (`doc/adr/3374`).
fn names_no_appearance(document: &Document, states: &Dictionary) -> bool {
    let resolved: Vec<Object> = states
        .iter()
        .map(|(_, value)| document.resolve(value))
        .collect();
    !resolved
        .iter()
        .any(|value| matches!(value, Object::Stream(_)))
        && resolved.iter().any(|value| !matches!(value, Object::Null))
}

// ---------------------------------------------------------------------------------------
// 6.4 Interactive forms, and the signature clauses that lean on 6.3
// ---------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.4.1, ISO 19005-4 section 6.4.1.
///
/// The `/A` half only: part 2 forbids `/AA` in the same sentence, but it forbids it in three
/// more places in section 6.5.2 and that is the clause this table cites for it.
fn no_action_on_widget_or_field(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_widget_or_field(exam, |place, dictionary| {
        if states(exam.document, dictionary, "A") {
            findings.record(
                place.clone().named("A"),
                "a widget annotation or field dictionary states an A entry",
            );
        }
    });
}

/// ISO 19005-2 section 6.4.1, ISO 19005-4 section 6.4.1, last sentence.
///
/// `NeedAppearances` is an entry of ISO 32000-2 §12.7.3's interactive form dictionary.
fn need_appearances_absent_or_false(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Some(form) = acro_form(document) else {
        return;
    };
    match document.get_key(&form, "NeedAppearances") {
        Object::Null | Object::Boolean(false) => {}
        _ => findings.record(
            Where::file().named("NeedAppearances"),
            "the interactive form dictionary asks the processor to build appearances",
        ),
    }
}

/// ISO 19005-2 section 6.4.2, ISO 19005-4 section 6.4.2, first sentence.
fn no_xfa_key(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Some(form) = acro_form(document) else {
        return;
    };
    if states(document, &form, "XFA") {
        findings.record(
            Where::file().named("XFA"),
            "the interactive form dictionary states an XFA key",
        );
    }
}

/// ISO 19005-2 section 6.4.2, ISO 19005-4 section 6.4.2, second sentence.
fn no_needs_rendering(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    if states(document, &catalog, "NeedsRendering") {
        findings.record(
            Where::file().named("NeedsRendering"),
            "the document catalog states a NeedsRendering key",
        );
    }
}

/// ISO 19005-2 section 6.4.3, ISO 19005-4 section 6.5.1: a signature field's annotations obey 6.3.2
/// and 6.3.3.
///
/// It is not the annotation rows over again, and the population is why: those walk `/Annots`,
/// and a signature widget the field tree names but no page lists is invisible to them. What is
/// checked here is the same two clauses, over the widgets the *form* reaches: the flags, and for
/// section 6.3.3 the three questions the page rows ask of an appearance dictionary — that there is
/// one ([`wants_an_appearance`]), what it may hold, and the form of its `/N`
/// ([`misshapen_normal_appearance`]).
fn signature_widgets_meet_the_annotation_rules(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig")
            || name_at(document, field, "Subtype").as_deref() != Some("Widget")
        {
            return;
        }
        match document.get_key(field, "F").as_integer() {
            None => findings.record(
                place.clone().named("F"),
                "a signature field's annotation states no F entry of annotation flags",
            ),
            Some(flags) => {
                if flags & PRINT == 0 {
                    findings.record(
                        place.clone().named("Print"),
                        "a signature field's annotation leaves the Print flag clear",
                    );
                }
                if flags & (HIDDEN | INVISIBLE | TOGGLE_NO_VIEW | NO_VIEW) != 0 {
                    findings.record(
                        place.clone().named("F"),
                        "a signature field's annotation sets a flag that hides it",
                    );
                }
            }
        }
        if wants_an_appearance(
            document,
            field,
            exempt_from_an_appearance(exam.target.part()),
        ) {
            findings.record(
                place.clone().named("AP"),
                "a signature field's annotation states no appearance dictionary",
            );
            return;
        }
        if let Some(wrong) = misshapen_normal_appearance(document, field) {
            findings.record(place.clone().named("N"), wrong);
        }
        let Object::Dictionary(appearance) = document.get_key(field, "AP") else {
            return;
        };
        for key in stated_keys(document, &appearance) {
            if key != "N" {
                findings.record(
                    place.clone().named(key),
                    "a signature field's appearance dictionary states a key other than N",
                );
            }
        }
    });
}

/// ISO 19005-2 section 6.4.3 and ISO 19005-4 section 6.5.1: every signature the file holds is the
/// value of a signature field.
///
/// # The reading
///
/// Each part names the kinds of signature a conforming file may hold — user rights, certification
/// and approval — and requires all of them to be specified through signature fields as the base
/// standard defines one (ISO 32000-1:2008, 12.7.4.5; ISO 32000-2 §12.7.5.5). For two of the kinds
/// that is the base standard's own rule, which ISO 32000-2 §12.8.1 states of the first as
///
/// > The signature dictionary of a certification signature shall be the value of a signature
/// > field and shall contain a ByteRange entry.
///
/// and of an approval signature in the same words, as ISO 32000-1:2008, 12.8.1 does before it.
/// For the third it is not: both editions of §12.8.1 send a usage rights signature's dictionary to
/// the permissions dictionary's `UR3` entry and say that a signature field does not reference it.
/// The two sentences meet on one file, and each part settles which governs in its section 5.1: a
/// conforming file adheres to the base standard *as modified by* the part, and the part's sentence
/// names user rights signatures among the ones it modifies. So a `UR3` signature in a conforming
/// file is a signature field's value too (ADR 6437). veraPDF's part 2 permissions witness
/// `6-1-12-t01-pass-a`, expected to pass, makes its `UR3` signature the `/V` of a widget that only
/// a page's `/Annots` names: its catalog states no `AcroForm`, and ISO 32000-2 §12.7.3 makes the
/// interactive form the dictionary that entry refers to, so the widget belongs to no form and is
/// no field, and this row fails the file. That is a disagreement with veraPDF's authors, and the
/// clause settles it (ADR 6742).
///
/// # The population
///
/// A signature dictionary is recognised by what the base standard says one is, and by nothing
/// looser:
///
/// - the value of the permissions dictionary's `DocMDP` or `UR3` entry, each of which Table 258 of
///   ISO 32000-1:2008 and Table 263 of ISO 32000-2 define as a signature dictionary;
/// - an object a cross-reference section names whose `Type` is `Sig`, the value Table 252 of ISO
///   32000-1:2008 and Table 255 of ISO 32000-2 give that optional entry. The population is the
///   cross-reference table's, as every row's is ([`Examination::objects`]).
///
/// *Held* means stated as the `/V` of a node of the interactive form's field tree whose `/FT`,
/// stated or inherited, is `Sig`, compared by object number. A permissions entry written as a
/// direct dictionary is held by no field, because a direct object belongs to the one dictionary
/// that states it.
///
/// Three things are not judged. A signature dictionary that states no `Type` and is no permissions
/// entry: the tables make the entry optional, and knowing one by its other entries would be this
/// crate's inference rather than the tables' definition. A document timestamp's dictionary (`Type`
/// `DocTimeStamp`) is none of the three kinds either part lists, and ISO 32000-2 §12.8.5.2's own
/// sentence that one is found by examining signature fields is
/// `signatures/timestamped-file-follows-the-base-standard`'s. And a field below the walk's depth
/// bound is not reached, so a signature only such a field holds reads as held by none — the
/// bound's own reading, that a tree that deep is no form.
fn signatures_use_signature_fields(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut held: BTreeSet<ObjectId> = BTreeSet::new();
    for_each_field(document, |_, field| {
        if inherited(document, field, "FT").as_deref() == Some("Sig")
            && let Some(id) = field
                .get("V")
                .and_then(|value| crate::named(document, value))
        {
            held.insert(id);
        }
    });
    let mut named_by_permissions: BTreeSet<ObjectId> = BTreeSet::new();
    let catalog = document.catalog().ok();
    let permissions = catalog.map(|catalog| document.get_key(&catalog, "Perms"));
    if let Some(permissions) = permissions.as_ref().and_then(Object::as_dict) {
        for key in ["DocMDP", "UR3"] {
            let Some(entry) = permissions.get(key) else {
                continue;
            };
            if document.resolve(entry).as_dict().is_none() {
                continue;
            }
            match crate::named(document, entry) {
                Some(id) => {
                    named_by_permissions.insert(id);
                    if !held.contains(&id) {
                        findings.record(
                            Where::object(id).named(key),
                            format!(
                                "the permissions dictionary's {key} signature is the value of no \
                                 signature field"
                            ),
                        );
                    }
                }
                None => findings.record(
                    Where::file().named(key),
                    format!(
                        "the permissions dictionary's {key} signature is written in place, so no \
                         signature field holds it as its value"
                    ),
                ),
            }
        }
    }
    for (id, object) in exam.objects() {
        if held.contains(id) || named_by_permissions.contains(id) {
            continue;
        }
        let Some(dictionary) = object.as_dict() else {
            continue;
        };
        if name_at(document, dictionary, "Type").as_deref() == Some("Sig") {
            findings.record(
                Where::object(*id),
                "a signature dictionary is the value of no signature field",
            );
        }
    }
}

/// ISO 19005-4 section 6.5.3: a file carrying a document timestamp follows ISO 32000-2 §12.8.5.
///
/// # What binds a file
///
/// The subclause's first sentence sends a timestamped file to the base standard's document
/// timestamp clause whole. Its last sentence is conditional on an aspiration, what a file needs in
/// order to be deterministically valid over the long term, and binds nothing a file states, as
/// `crate::coverage` records. So the rules are §12.8.5's own, and §12.8.5.2 states the four a file
/// can break, each a check here (ADR 6485):
///
/// > The timestamp token shall be an Internet RFC 3161 TimeStampToken, as updated by Internet RFC
/// > 5816 , obtained from a trusted timestamp authority.
///
/// `/Contents` is read as RFC 3161 section 2.4.2's token, a CMS `SignedData` encapsulating a
/// DER-encoded `TSTInfo`, by [`pdf_signature::timestamp::token_of`], and a value that is not one is
/// a finding naming what it is instead. Two of that reader's refusals are its own bounds and not
/// the token's departures, a message imprint digest this program does not compute and a serial
/// number longer than the 160 bits RFC 3161 asks a reader to accommodate, and neither is judged.
///
/// > The ByteRange key shall cover the entire PDF file, including the signature dictionary but
/// > excluding the Contents value.
///
/// Read with [`pdf_signature::signature`]'s readers and the reading they hold (ADR 3230): pairs
/// from byte zero that ascend within the file ([`Signature::coverage`]), one gap and that gap the
/// `/Contents` string ([`Signature::excluded`]), and an end at the end of the file or of the
/// revision that added the timestamp ([`Signature::signed_end`]). §12.8.5.3 appends a later
/// timestamp, and the material it rests on, after an earlier one, so the earlier one's range ends
/// at its own revision. The string is accepted with or without its delimiters, as
/// [`digest_covers_the_whole_file`] accepts it: §12.8.5.2 excludes the value, and the rule that the
/// string fit the gap precisely is §12.8.3.3.1's, the PKCS#7 sub-filters' clause.
///
/// §12.8.5.2 goes on:
///
/// > The hash value computed over that byte range shall be sent to a timestamping authority and
/// > the TimeStampToken which is received shall be placed in the Contents key.
///
/// The trace that sentence leaves in a file is the token's `messageImprint`, which Table 255's
/// `Contents` entry states as a rule of the file: "The value of the messageImprint field within
/// the `TimeStampToken` shall be a hash of the bytes of the document indicated by the
/// `ByteRange`".
/// [`Signature::integrity`] compares the two, and holds the `TSTInfo` to its signer's
/// `message-digest` attribute where the signer states attributes, so a token altered after it was
/// signed is this finding too.
///
/// > The existence of one or more document timestamps shall be determined by examining signature
/// > fields (see 12.7.5.5, "Signature fields").
///
/// So a `DocTimeStamp` dictionary no signature field holds is a timestamp no processor finds, and
/// §12.8.1 states the rule of the file: "The timestamp signature dictionary of a document
/// timestamp signature shall be the value of a signature field and shall contain a `ByteRange`
/// entry". *Held* is [`signatures_use_signature_fields`]'s: the `/V` of a node of the field tree
/// whose `/FT`, stated or inherited, is `Sig`, compared by object number (ADR 6437).
///
/// # The population
///
/// Table 255 requires `Type` of a document timestamp's dictionary, so `DocTimeStamp` is how one
/// is known: the value of a signature field stating it, and every object a cross-reference section
/// names stating it ([`Examination::objects`]).
///
/// # Not judged
///
/// - **The authority's trust, and the token's signature.** Whom to trust is a host's input (ADR
///   1039), and a signature that verifies under the certificate the token carries says only that
///   whoever held that key signed it, which is no statement about a *trusted* timestamp authority.
///   §12.8.5.2's NOTE has a timestamp validated by the procedures used for other signatures, which
///   is a processor's work.
/// - **RFC 3161's rules past the token's grammar**, and RFC 5816's update of them: neither text is
///   held in this tree, and this row reads what [`pdf_signature::timestamp`] reads.
/// - **§12.8.5.3's validation material.** Which certificates, CRLs or OCSP responses were *used*
///   to show an earlier authority's path unrevoked is the verifier's process, and the path turns on
///   the anchors above. Its last sentence, on the `DocMDP` restrictions, binds a processor.
/// - **A range the file on disk would not give back**, which `pdf_syntax::FileBytes::read_failure`
///   names: a digest over fewer bytes would read as a changed document.
fn timestamped_file_follows_the_base_standard(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut held: BTreeSet<ObjectId> = BTreeSet::new();
    let mut judged: BTreeSet<ObjectId> = BTreeSet::new();
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig") {
            return;
        }
        let id = field
            .get("V")
            .and_then(|value| crate::named(document, value));
        if let Some(id) = id {
            held.insert(id);
        }
        let value = document.get_key(field, "V");
        let Some(dict) = value.as_dict() else {
            return;
        };
        if name_at(document, dict, "Type").as_deref() != Some("DocTimeStamp")
            || id.is_some_and(|id| !judged.insert(id))
        {
            return;
        }
        for (key, departure) in document_timestamp_departures(document, dict) {
            findings.record(place.clone().named(key), departure);
        }
    });
    for (id, object) in exam.objects() {
        if held.contains(id) {
            continue;
        }
        let Some(dictionary) = object.as_dict() else {
            continue;
        };
        if name_at(document, dictionary, "Type").as_deref() == Some("DocTimeStamp") {
            findings.record(
                Where::object(*id),
                "a document timestamp dictionary is the value of no signature field, so examining \
                 the signature fields does not find it",
            );
        }
    }
}

/// What a document timestamp a signature field holds departs from in §12.8.5.2, each with the key
/// it is about, for [`timestamped_file_follows_the_base_standard`].
fn document_timestamp_departures(
    document: &Document,
    dict: &Dictionary,
) -> Vec<(&'static str, String)> {
    let file = document.bytes();
    let Some(timestamp) = pdf_signature::signature::read(document, dict) else {
        return vec![(
            "Contents",
            "the document timestamp states neither a ByteRange nor a Contents, so it holds no \
             timestamp token over any range"
                .to_owned(),
        )];
    };
    let mut departures: Vec<(&'static str, String)> = range_departures(&timestamp, file)
        .into_iter()
        .map(|departure| ("ByteRange", departure))
        .collect();
    let token = timestamp
        .signed_data()
        .map_err(|error| error.to_string())
        .and_then(|cms| match pdf_signature::timestamp::token_of(&cms) {
            Ok(_) => Ok(true),
            Err(TokenRefusal::ImprintDigestUnknown | TokenRefusal::SerialNumberTooLong) => {
                Ok(false)
            }
            Err(refusal) => Err(refusal.to_string()),
        });
    match token {
        Err(what) => departures.push((
            "Contents",
            format!("the document timestamp's Contents is not an RFC 3161 TimeStampToken: {what}"),
        )),
        Ok(true) if matches!(timestamp.integrity(file), Integrity::Changed { .. }) => {
            departures.push((
                "Contents",
                "the timestamp token's message imprint is not the digest of the bytes its \
                 ByteRange names, so the token in Contents was not made over this range"
                    .to_owned(),
            ));
        }
        Ok(_) => {}
    }
    departures
}

/// What a document timestamp's `/ByteRange` departs from in §12.8.5.2's sentence, read with
/// [`pdf_signature::signature`]'s three readers of a range.
fn range_departures(timestamp: &Signature, file: &pdf_syntax::FileBytes) -> Vec<String> {
    let length = u64::try_from(file.len()).unwrap_or(u64::MAX);
    let tail = match timestamp.coverage(length) {
        Coverage::Malformed => {
            return vec![
                "the document timestamp's ByteRange is not pairs that start at the first byte of \
                 the file and ascend within it"
                    .to_owned(),
            ];
        }
        Coverage::WholeFile => 0,
        Coverage::Unsigned { tail } => tail,
    };
    let mut departures = Vec::new();
    match timestamp.excluded(file) {
        Excluded::NotTheSignatureValue { at, length } => departures.push(format!(
            "the {length} bytes the document timestamp's ByteRange leaves out at offset {at} are \
             not its Contents value"
        )),
        Excluded::MoreThanOneRegion { regions } => departures.push(format!(
            "the document timestamp's ByteRange leaves out {regions} regions of the file, where \
             only its Contents value is to be left out"
        )),
        Excluded::Nothing => departures.push(
            "the document timestamp's ByteRange leaves nothing out, so its Contents value is \
             inside the range"
                .to_owned(),
        ),
        Excluded::TheSignatureValue
        | Excluded::TheDigitsOfTheSignatureValue
        | Excluded::RangeNotInThisFile
        | Excluded::RangeNotReadable => {}
    }
    if tail > 0 && timestamp.signed_end(file) == SignedEnd::Elsewhere {
        departures.push(format!(
            "the document timestamp's ByteRange stops {tail} bytes before the end of the file at \
             a point that is not the end-of-file marker of a revision"
        ));
    }
    departures
}

/// ISO 19005-2 Annex B.1, first sentence: a signature's digest takes in every byte of the file,
/// the signature dictionary included, and leaves out nothing but the signature itself — and
/// `/ByteRange` is where the file says so.
///
/// # The reading, which two rounds priced as a predicate and a third found was a clause
///
/// ADRs 0972 and 0981 recorded this row as one predicate away; ADR 0986 found that the
/// predicate depended on a sentence nobody had settled — whether the annex's "entire file"
/// forbids a conforming file from carrying an incremental update after a signature, which
/// would make every signature but the newest in such a file a fault. ADR 1003 settles it, and
/// this is the short form.
///
/// **The annex's sentence is about the moment of signing.** Its own subject is *computing* the
/// digest, and its NOTE 1 says what the sentence is: ISO 32000-1:2008, 12.8.1's recommendation
/// that the range be the entire file, made a requirement. Turning a *should* into a *shall*
/// changes the modal verb and not the subject, and that base clause reads "entire file" as the
/// file that exists when the digest is computed. It says so three times, and a PDF/A-2 file
/// inherits all three unchanged through ISO 19005-2 section 5.1: 12.8.1's NOTE 1, that a signed
/// document modified and saved by incremental update keeps the bytes the original signature's
/// range covers, so the state at signing can be recreated; Table 252's `Changes` entry, that
/// each signature results in an incremental save and later signatures have a greater length;
/// and 12.8.2.2.1, whose `P` values 2 and 3 permit changes after a certification signature.
///
/// **And ISO 19005-2's own section 6.4.3 requires this reading.** It permits a conforming file
/// to contain the signatures 12.8.1 permits — in the plural, and 12.8.1 has approval signatures
/// *follow* a certification signature — so a conforming PDF/A-2 file may hold two signatures,
/// and in such a file the first one's range necessarily stops where the file stopped when it
/// was signed. Reading the annex as forbidding any byte after a signature's range would make
/// section 6.4.3's permission unreachable, which `doc/habits/reading-the-specification.md`
/// names as the reading to reject when two clauses seem to disagree: the one that makes a
/// file's own words mean nothing.
///
/// What the annex adds to the base standard is therefore the *shall* alone: a signer may not
/// choose a smaller range — 12.8.1 says other ranges are not recommended because they do not
/// check for all changes — and NOTE 2 says what the restriction buys, that no byte of the file
/// as signed lies outside the digest but the signature value. On the file in front of a
/// validator that is four checks per signature, each one the annex's own:
///
/// - the range starts at byte zero and has exactly two pairs — one gap, not several, because
///   what is excluded is the signature value and nothing else;
/// - the gap *is* the signature value: the bytes the range leaves out are the `/Contents`
///   string, with or without its angle brackets. The standard says the value is excluded and
///   does not say whether a hexadecimal string's delimiters are the value's bytes, so both
///   shapes are accepted — a deliberate choice, and one every real producer read the same way;
/// - the signature dictionary is inside the range, which follows from the check above: 12.8.1
///   makes the value a direct object of the dictionary, so a dictionary whose `/Contents` is the
///   gap surrounds it;
/// - the range ends where a file ends. At the end of this file, which is the plain case; or at
///   the end of an `%%EOF` marker plus at most one end-of-line, which is where ISO 32000-1:2008,
///   7.5.5 and 7.5.6 end every revision — the file as it was when this signature was computed —
///   with an update appended afterwards, which is what 12.8.1's NOTE 1 describes and is not a
///   fault of this signature. **A marker followed by nothing but white space is not a revision
///   boundary**: then the bytes past the range were the signed file's own last line, and they
///   are outside the digest. A marker followed by an end-of-line and then more file is
///   accepted whichever revision that end-of-line belonged to, because the file cannot say.
///
/// A range that names bytes past the end of the file is one no digest over this file can have
/// been computed with, and is reported as such rather than as a range that stops short.
///
/// # The population
///
/// The form's signature fields, by the walk [`signature_widgets_meet_the_annotation_rules`]
/// makes, because ISO 32000-1:2008, 12.8.1 puts a signature dictionary in a signature field's
/// `/V` and section 6.4.3 requires it. A signature reachable only another way — from `/Perms`
/// alone, say — is [`signatures_use_signature_fields`]'s finding and not this row's. A field whose `/V` states neither `/ByteRange` nor `/Contents`
/// is prepared and unsigned, and [`pdf_signature::signature::read`] declines it.
///
/// veraPDF's rule for this clause was run on the same shapes, as evidence and not as the
/// target (`CLAUDE.md` principle 5): it passes a signature whose range ends at its own revision's
/// marker with an update appended after it, and fails one whose range stops short of the
/// marker or runs past the file — which is this reading exactly. It fails, and this row
/// accepts, a range that stops at `%%EOF` with the file's own end-of-line after it followed by
/// an update; the paragraph above says why that case is undecidable from the bytes.
fn digest_covers_the_whole_file(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let file = document.bytes();
    let length = u64::try_from(file.len()).unwrap_or(u64::MAX);
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig") {
            return;
        }
        let value = document.get_key(field, "V");
        let Some(dict) = value.as_dict() else {
            return;
        };
        let Some(signature) = pdf_signature::signature::read(document, dict) else {
            return;
        };
        let place = place.clone().named("ByteRange");
        let [(start, head), (resume, tail)] = signature.byte_range.as_slice() else {
            findings.record(
                place,
                "the signature's ByteRange is not two pairs leaving one gap for the value",
            );
            return;
        };
        if *start != 0 {
            findings.record(
                place,
                "the signature's ByteRange does not start at the first byte of the file",
            );
            return;
        }
        let gap_start = start.saturating_add(*head);
        let end = resume.saturating_add(*tail);
        if *resume < gap_start {
            findings.record(place, "the signature's ByteRange pairs overlap");
            return;
        }
        if end > length {
            findings.record(
                place,
                format!(
                    "the signature's ByteRange runs {} bytes past the end of the file, so no \
                     digest over this file was computed with it",
                    end.saturating_sub(length)
                ),
            );
            return;
        }
        if !gap_is_the_value(file, gap_start, *resume, &signature.contents) {
            findings.record(
                place.clone(),
                "the bytes the signature's ByteRange leaves out are not its Contents value",
            );
        }
        if end != length && !ends_a_signed_revision(file, end) {
            findings.record(
                place,
                format!(
                    "the signature's ByteRange stops {} bytes before the end of the file at a \
                     point that is not the end-of-file marker of a revision",
                    length.saturating_sub(end)
                ),
            );
        }
    });
}

/// ISO 19005-2 Annex B.1: a signature value is a DER-encoded PKCS#7 object that carries the
/// signer's X.509 certificate and exactly one signer.
///
/// Three questions, each answered by a reader that already exists rather than by one written
/// here (ADR 5638):
///
/// - **DER** is [`pdf_signature::der::is_canonical`], which walks every value at every depth and
///   names the first of X.690's restrictions the encoding departs from. The tolerant reader the
///   CMS parse uses accepts the indefinite lengths RFC 5652 section 2 allows a CMS object, and that
///   tolerance is why the parse alone could never answer this half: *parses as CMS* and *is DER*
///   are two sentences, and the annex says the second.
/// - **PKCS#7** is the parse, [`pdf_signature::cms::signed_data`], as far as it goes: a value that
///   is not a `ContentInfo` wrapping a `SignedData` is not the object the annex names. What the
///   parse cannot settle — the annex's reference to RFC 2315 rather than RFC 5652 — is the row
///   beside this one ([`pkcs7`]).
/// - **The signer's certificate and one signer** are the parse's `signers` count and
///   [`pdf_signature::signature::signer_certificate`], which finds the certificate the
///   `SignerInfo` names among the ones the object carries and does not fall back to "the only
///   certificate present".
///
/// **What is judged is the object, not the room reserved for it.** `/Contents` is written before
/// the value exists, because `/ByteRange` leaves the whole string out of the digest and has to be
/// fixed first, so producers reserve more room than the object needs and fill the rest with zero
/// bytes. A run of zeros after the object is that reservation and is not a value — X.690 clause
/// 8.1.5 would read its first two octets as an end-of-contents marker, which closes nothing at the
/// outermost level — so the object is the first value and only a non-zero byte after it is a
/// departure: something else was written into the value beside the one object it is.
///
/// The population is the digest row's: the `/V` of every signature field, read by
/// [`pdf_signature::signature::read`].
fn signature_is_a_single_signer_cms_object(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig") {
            return;
        }
        let value = document.get_key(field, "V");
        let Some(dict) = value.as_dict() else {
            return;
        };
        let Some(signature) = pdf_signature::signature::read(document, dict) else {
            return;
        };
        let place = place.clone().named("Contents");
        if let Some(departure) = single_signer_departure(&signature.contents) {
            findings.record(place, departure);
        }
    });
}

/// The first way `contents` fails Annex B.1's sentence, as the sentence a report shows, or `None`
/// where it is a DER-encoded `SignedData` with one signer whose certificate it carries.
fn single_signer_departure(contents: &[u8]) -> Option<String> {
    use pdf_signature::der::{Reader, is_canonical};
    let object = match Reader::new(contents).map(|mut reader| reader.next_value()) {
        Ok(Ok(Some(object))) => object.encoding(),
        Ok(Ok(None)) => return Some("the signature value holds no ASN.1 object".to_owned()),
        Ok(Err(error)) | Err(error) => {
            return Some(format!(
                "the signature value is not readable as ASN.1: {error}"
            ));
        }
    };
    let after = contents.get(object.len()..).unwrap_or_default();
    if after.iter().any(|&byte| byte != 0) {
        return Some(
            "the signature value holds bytes after its ASN.1 object that are not the zero \
             bytes of the room reserved for it"
                .to_owned(),
        );
    }
    match is_canonical(object) {
        Ok(None) => {}
        Ok(Some(departure)) => {
            return Some(format!(
                "the signature value is not DER-encoded: {departure}"
            ));
        }
        Err(error) => {
            return Some(format!(
                "the signature value is not readable as ASN.1: {error}"
            ));
        }
    }
    let cms = match pdf_signature::cms::signed_data(object) {
        Ok(cms) => cms,
        Err(error) => {
            return Some(format!(
                "the signature value is not a PKCS#7 signed-data object: {error}"
            ));
        }
    };
    if cms.signers != 1 {
        return Some(format!(
            "the signature value states {} signers where Annex B.1 requires exactly one",
            cms.signers
        ));
    }
    if pdf_signature::signature::signer_certificate(&cms).is_none() {
        return Some(
            "the signature value does not carry the X.509 certificate its signer names".to_owned(),
        );
    }
    None
}

/// ISO 19005-2 Annex B.1: the signature value is a PKCS #7 object conforming to RFC 2315, the
/// specification the annex names — judged on that document's grammar by [`pkcs7`], since the RFC
/// 5652 object `pdf_signature::cms` reads admits more (ADR 7037).
fn signature_object_conforms_to_pkcs7(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig") {
            return;
        }
        let value = document.get_key(field, "V");
        let Some(dict) = value.as_dict() else {
            return;
        };
        let Some(signature) = pdf_signature::signature::read(document, dict) else {
            return;
        };
        let Some(departure) = pkcs7::pkcs7_departure(&signature.contents) else {
            return;
        };
        let place = place.clone().named("Contents");
        match departure.tolerated {
            Some(tolerated) => findings.record_tolerated(place, departure.what, tolerated),
            None => findings.record(place, departure.what),
        }
    });
}

/// ISO 19005-2 Annex B.1: the revocation information a signature value carries is a signed
/// attribute of it.
///
/// # Which attribute
///
/// The annex's sentence builds on ISO 32000-1:2008, 12.8.3.3.1, whose list of what a PKCS#7
/// signature value should contain has revocation information *as a signed attribute*, and the
/// next subclause, 12.8.3.3.2, defines that attribute and prints its object identifier:
/// `adbe-revocationInfoArchival`, [`pdf_signature::cms::ADBE_REVOCATION_INFO_ARCHIVAL`], which ISO
/// 32000-2 §12.8.3.3.2 keeps. The identifier is therefore the base standard's and not a convention
/// this crate chose. The annex turns the base standard's *as a signed attribute* into a
/// requirement, and a signer that writes the attribute among its unsigned attributes has written a
/// file that fails it (ADR 6438).
///
/// # What is not judged
///
/// - **Whether revocation information is present.** The annex keeps the base standard's
///   recommendation a recommendation, so a signature without any is not a fault.
/// - **When it was captured.** That half of the sentence is about the signing process. RFC 5652
///   section 5.4 puts a signed attribute under the signature value, and that is the one trace the
///   process leaves in a file; it is what this row reads.
/// - **Revocation information held anywhere but that attribute**, such as a CRL in the signed-data
///   object's own `crls` member or another standard's attribute. The annex's revocation sentence
///   points back to the information 12.8.3.3.1 recommends, which is 12.8.3.3.2's attribute, so a
///   CRL in a member no attribute names lies outside it and is not a fault (the owner's reading,
///   `doc/questions/A2291`; ADR 6677). [`pdf_signature::cms`] does not record that member.
/// - **An attribute past the reader's bound.** [`pdf_signature::cms::SignedData::attributes`] keeps
///   a signer's first sixty-four attributes, and one written after them is not seen.
///
/// The population is the digest row's: the `/V` of every signature field, read by
/// [`pdf_signature::signature::read`]. A value that is not a signed-data object is
/// [`signature_is_a_single_signer_cms_object`]'s finding rather than this row's.
fn revocation_information_is_a_signed_attribute(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_field(document, |place, field| {
        if inherited(document, field, "FT").as_deref() != Some("Sig") {
            return;
        }
        let value = document.get_key(field, "V");
        let Some(dict) = value.as_dict() else {
            return;
        };
        let Some(signature) = pdf_signature::signature::read(document, dict) else {
            return;
        };
        let Some(cms) = first_signed_data(&signature.contents) else {
            return;
        };
        let unsigned = cms.attributes.iter().any(|attribute| {
            !attribute.signed && attribute.kind == pdf_signature::cms::ADBE_REVOCATION_INFO_ARCHIVAL
        });
        if unsigned {
            findings.record(
                place.clone().named("Contents"),
                "the signature carries its revocation information as an unsigned attribute, \
                 where Annex B.1 requires a signed one",
            );
        }
    });
}

/// The signed-data object at the start of a signature value, past which a producer's reserved
/// zero bytes may follow, or `None` where the value holds no such object.
fn first_signed_data(contents: &[u8]) -> Option<pdf_signature::cms::SignedData<'_>> {
    let mut reader = pdf_signature::der::Reader::new(contents).ok()?;
    let object = reader.next_value().ok()??.encoding();
    pdf_signature::cms::signed_data(object).ok()
}

/// Whether the bytes of `file` in `start..end` are the hexadecimal string holding `value`.
///
/// With or without the angle brackets: the `/Contents` string is a direct object of the
/// dictionary, written `<…>`, and a producer's `/ByteRange` gap either includes the delimiters
/// or does not. ISO 32000-1:2008, 7.3.4.3's own rules decode what is between them — white space
/// is ignored, and a missing final digit is zero — so that the comparison is with the value the
/// file states rather than with one spelling of it.
fn gap_is_the_value(file: &pdf_syntax::FileBytes, start: u64, end: u64, value: &[u8]) -> bool {
    let (Ok(start), Ok(end)) = (usize::try_from(start), usize::try_from(end)) else {
        return false;
    };
    if end <= start {
        return false;
    }
    let gap = file.read(start..end);
    let mut digits = gap.as_ref();
    if let [b'<', rest @ ..] = digits {
        digits = rest;
    }
    if let [rest @ .., b'>'] = digits {
        digits = rest;
    }
    let mut decoded = Vec::with_capacity(digits.len() / 2);
    let mut pending = None;
    for &byte in digits {
        let nibble = match byte {
            b'0'..=b'9' => byte.wrapping_sub(b'0'),
            b'a'..=b'f' => byte.wrapping_sub(b'a').saturating_add(10),
            b'A'..=b'F' => byte.wrapping_sub(b'A').saturating_add(10),
            b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x00 => continue,
            _ => return false,
        };
        match pending.take() {
            None => pending = Some(nibble),
            Some(high) => decoded.push((high << 4) | nibble),
        }
    }
    if let Some(high) = pending {
        decoded.push(high << 4);
    }
    decoded == value
}

/// Whether byte `end` of `file` is where a revision ended: just after an `%%EOF` marker, or
/// after that marker and one end-of-line — and with something other than white space after it.
///
/// ISO 32000-1:2008, 7.5.5 makes the marker the file's last line and 7.5.6 gives every appended
/// trailer its own, so a range ending here covered the whole of some earlier state of the file.
/// The white-space condition is the other half of the same sentence: a marker with nothing but
/// white space after it is the *current* file's last line, and a range that stops before its
/// end-of-line has left bytes of the signed file outside the digest.
fn ends_a_signed_revision(file: &pdf_syntax::FileBytes, end: u64) -> bool {
    /// `%%EOF`, `\r`, `\n`: the most a marker and one end-of-line occupy.
    const WINDOW: u64 = 7;
    /// How much of what follows is read at a time while looking for a byte that is not white
    /// space.
    const PROBE: usize = 512;
    let Ok(at) = usize::try_from(end) else {
        return false;
    };
    let Ok(from) = usize::try_from(end.saturating_sub(WINDOW)) else {
        return false;
    };
    let before = file.read(from..at);
    let marker_then_line_end = [
        &b"%%EOF"[..],
        &b"%%EOF\r"[..],
        &b"%%EOF\n"[..],
        &b"%%EOF\r\n"[..],
    ]
    .iter()
    .any(|shape| before.ends_with(shape));
    if !marker_then_line_end {
        return false;
    }
    // What follows has to be more file, not the tail of this line: read as much as could be
    // white space before the first byte that is not.
    let mut probe = at;
    while probe < file.len() {
        let next = probe.saturating_add(PROBE).min(file.len());
        let bytes = file.read(probe..next);
        if bytes
            .iter()
            .any(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x00))
        {
            return true;
        }
        probe = next;
    }
    false
}

// ---------------------------------------------------------------------------------------
// 6.5 / 6.6 Actions
// ---------------------------------------------------------------------------------------

/// Reports every action whose `/S` is in `prohibited`.
fn actions_of_type(
    exam: &Examination<'_>,
    findings: &mut Findings,
    prohibited: &[&str],
    what: &'static str,
) {
    let document = exam.document;
    for_each_action(exam, |place, action| {
        let Some(kind) = name_at(document, action, "S") else {
            return;
        };
        if prohibited.contains(&kind.as_str()) {
            findings.record(place.clone().named(kind), what);
        }
    });
}

/// ISO 19005-2 section 6.5.1, ISO 19005-4 section 6.6.1, first sentence of each.
///
/// An action's type is the `S` value ISO 32000-2 §12.6.4.1 lists.
fn no_launch_multimedia_or_form_actions(exam: &Examination<'_>, findings: &mut Findings) {
    actions_of_type(
        exam,
        findings,
        PROHIBITED_ACTIONS,
        "the document contains an action of a type neither part permits",
    );
}

/// ISO 19005-2 section 6.5.1, which ISO 19005-4 section 6.6.2 reverses into a permission.
///
/// An action's type is the `S` value ISO 32000-2 §12.6.4.1 lists.
fn no_javascript_action(exam: &Examination<'_>, findings: &mut Findings) {
    actions_of_type(
        exam,
        findings,
        &["JavaScript"],
        "the document contains a JavaScript action, which PDF/A-2 forbids",
    );
}

/// ISO 19005-2 section 6.5.1, ISO 19005-4 section 6.6.1, the sentence after the list of eight.
///
/// **The names come from a specification, not from another validator, and the route is worth
/// recording** because both parts describe these two actions without naming their `/S` values: part
/// 2 calls them "the deprecated set-state and no- op actions" and part 4 "the obsoleted set-state
/// and no-op actions, that were defined in earlier PDF specifications". ISO 32000-2 dropped both
/// from Table 201, and ISO 32000-1:2008 — which this tree now holds — dropped them from Table 198
/// too, keeping only a NOTE that the set-state action is obsolete. So the earlier specification the
/// sentence points at is Adobe's PDF 1.2, and what this project holds of it is the Arlington PDF
/// Model (`doc/arlington-pdf-model`, the same pinned data `pdf-spec` is generated from):
/// `tsv/1.2/ActionSetState.tsv` and `tsv/1.2/ActionNOP.tsv` each give the `/S` value as a closed
/// choice, and each records that it is documented only in Adobe PDF 1.2 and deprecated there.
///
/// The names are `SetState` and `NOP`. Nothing else in either standard admits an action of either
/// type, so a document naming one has broken this sentence whichever way it is read.
static DEPRECATED_ACTIONS: &[&str] = &["SetState", "NOP"];

/// ISO 19005-2 section 6.5.1, ISO 19005-4 section 6.6.1: the two actions earlier specifications
/// withdrew.
///
/// ISO 32000-2 §12.6.4.1's list of action types holds neither name, which is why
/// [`DEPRECATED_ACTIONS`] says where the two come from.
fn no_deprecated_set_state_or_no_op_actions(exam: &Examination<'_>, findings: &mut Findings) {
    actions_of_type(
        exam,
        findings,
        DEPRECATED_ACTIONS,
        "the document contains a set-state or no-op action, which earlier PDF specifications \
         withdrew and both parts forbid by name",
    );
}

/// ISO 19005-2 section 6.5.1 and ISO 19005-4 section 6.6.1's second paragraph, which differ only in
/// reach.
///
/// One predicate, two rows: part 2 forbids these two types in every file, and part 4 forbids
/// them in every file but a PDF/A-4e one, which is an [`Applies`] difference rather than a
/// different rule.
///
/// An action's type is the `S` value ISO 32000-2 §12.6.4.1 lists.
fn no_optional_content_or_view_action(exam: &Examination<'_>, findings: &mut Findings) {
    actions_of_type(
        exam,
        findings,
        ENGINEERING_ACTIONS,
        "the document contains a SetOCGState or GoTo3DView action",
    );
}

/// ISO 19005-2 section 6.5.1, ISO 19005-4 section 6.6.1: the four named actions and no others.
fn named_action_is_page_navigation(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_action(exam, |place, action| {
        if name_at(document, action, "S").as_deref() != Some("Named") {
            return;
        }
        let named = name_at(document, action, "N");
        match named {
            Some(named) if PERMITTED_NAMED_ACTIONS.contains(&named.as_str()) => {}
            Some(named) => findings.record(
                place.clone().named(named),
                "a named action names something other than the four page commands",
            ),
            None => findings.record(
                place.clone().named("N"),
                "a named action states no N entry naming what to perform",
            ),
        }
    });
}

/// ISO 19005-2 section 6.5.2, which forbids `/AA` in four places.
///
/// Section 6.4.1 restates the widget-and-field half of this; the table cites section 6.5.2 because
/// that is the clause stating the whole of it. Note what it does *not* reach: an `/AA` on an
/// annotation that is not a widget is outside the four places this clause enumerates.
fn no_additional_actions_dictionary(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_document_additional_actions(document, |place, _| {
        findings.record(
            place.clone(),
            "the document catalog or a page states an AA entry",
        );
    });
    for_each_widget_or_field(exam, |place, dictionary| {
        if states(document, dictionary, "AA") {
            findings.record(
                place.clone().named("AA"),
                "a widget annotation or field dictionary states an AA entry",
            );
        }
    });
}

/// ISO 19005-4 section 6.6.3's fourth paragraph.
///
/// The permitted keys are Table 197's annotation triggers, so in practice this forbids every
/// key a catalog's or a page's additional-actions dictionary could legitimately hold — Table
/// 199's `/WC`, `/WS`, `/DS`, `/WP` and `/DP` and Table 198's `/O` and `/C` are none of them.
/// A widget's `/AA` is exempt, and the preceding paragraph says so.
fn additional_actions_hold_only_annotation_triggers(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    let mut report = |place: &Where, actions: &Dictionary| {
        for key in stated_keys(document, actions) {
            if !ANNOTATION_TRIGGERS.contains(&key.as_str()) {
                findings.record(
                    place.clone().named(key),
                    "an additional-actions dictionary outside a widget states a key that is not \
                     one of E, X, D, U, Fo and Bl",
                );
            }
        }
    };
    for_each_document_additional_actions(document, |place, actions| {
        if let Some(actions) = actions.as_dict() {
            report(place, actions);
        }
    });
    for_each_annotation(exam, |place, annotation| {
        if name_at(document, annotation, "Subtype").as_deref() == Some("Widget") {
            return;
        }
        if let Some(actions) = document.get_key(annotation, "AA").as_dict() {
            report(&place.clone().named("AA"), actions);
        }
    });
}

// ---------------------------------------------------------------------------------------
// What a target admits of an action, for the converter that takes the rest out
// ---------------------------------------------------------------------------------------

/// Where an action or an additional-actions dictionary sits.
///
/// The distinction the two parts' action clauses turn on: ISO 19005-2 section 6.5.2 forbids
/// `/AA` on four kinds of holder and ISO 19005-4 section 6.6.3 exempts one of them, so a rule
/// about an `/AA` cannot be answered without knowing which dictionary it is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionHolder {
    /// ISO 32000-2 §7.7.2's document catalog.
    Catalog,
    /// §7.7.3.3's page object.
    Page,
    /// §12.5.6.19's widget annotation, whether or not §12.7.4.1 merged a field into it.
    Widget,
    /// §12.7.4.1's field dictionary that is not also a widget annotation.
    Field,
    /// Any other annotation of a page.
    Annotation,
    /// §12.3.3's outline item.
    OutlineItem,
}

/// What a target's part admits in an additional-actions dictionary at one holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdditionalActions {
    /// Every key the base standard defines there.
    Permitted,
    /// Only ISO 32000-2 Table 197's `E`, `X`, `D`, `U`, `Fo` and `Bl`.
    OnlyAnnotationTriggers,
    /// No `/AA` entry at all.
    Forbidden,
}

/// One place in a document from which an action can be performed.
///
/// The population [`action_sites`] walks, which is the population every predicate above is
/// judged over: the roots of ISO 32000-2 §12.6's action trees, each with the page it is on
/// where it is on one.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionSite {
    /// The holder's own object, or `None` where the file wrote it directly into its parent.
    pub at: Option<ObjectId>,
    /// Which kind of dictionary it is, which is what the `/AA` rules turn on.
    pub holder: ActionHolder,
    /// The zero-based page the holder is on, where it is on one.
    pub page: Option<usize>,
    /// The holder itself, so that a caller reads the entries off what was walked.
    pub dict: Dictionary,
}

/// Whether the target's part admits an action of this type at all.
///
/// One predicate over the same four lists the rows above report from, so a converter removing
/// what a part forbids cannot disagree with the validator that reported it. `kind` is the
/// action's `/S` and `named` a `Named` action's `/N`.
///
/// **An action stating no `/S` is admitted**, and that is the rows' reading rather than a
/// tolerance invented here: every prohibition names a type, and a dictionary naming none has
/// broken none of them. ISO 32000-2 Table 196 makes `/S` required, which is a base-standard
/// failure and not one of these rows.
#[must_use]
pub fn action_admitted(kind: Option<&str>, named: Option<&str>, target: Target) -> bool {
    let Some(kind) = kind else {
        return true;
    };
    if PROHIBITED_ACTIONS.contains(&kind) || DEPRECATED_ACTIONS.contains(&kind) {
        return false;
    }
    if kind == "JavaScript" {
        // ISO 19005-2 section 6.5.1 forbids it; ISO 19005-4 section 6.6.2 permits it and moves
        // the restriction onto when a processor may run one.
        return target.part() == Part::Four;
    }
    if ENGINEERING_ACTIONS.contains(&kind) {
        // ISO 19005-4 section 6.6.1's second paragraph confines both to a PDF/A-4e file.
        return target.flavour() == Some(Flavour::E);
    }
    if kind == "Named" {
        return named.is_some_and(|name| PERMITTED_NAMED_ACTIONS.contains(&name));
    }
    true
}

/// What the target's part admits in an `/AA` written in this kind of dictionary.
///
/// ISO 19005-2 section 6.5.2 forbids the entry on the catalog, on a page and on a widget
/// annotation or field dictionary, and reaches no other annotation; ISO 19005-4 section 6.6.3
/// permits it on a widget and admits only the annotation triggers elsewhere. An outline item
/// states no `/AA` in either edition's tables, so neither clause reaches one.
#[must_use]
pub const fn additional_actions_admitted(
    holder: ActionHolder,
    target: Target,
) -> AdditionalActions {
    match holder {
        // §12.3.3's Table 194 gives an outline item no `/AA` at all, so neither clause reaches one.
        ActionHolder::OutlineItem => AdditionalActions::Permitted,
        ActionHolder::Catalog | ActionHolder::Page => match target.part() {
            Part::Two => AdditionalActions::Forbidden,
            Part::Four => AdditionalActions::OnlyAnnotationTriggers,
        },
        // ISO 19005-4 section 6.6.3's paragraph before the key list exempts a widget outright.
        ActionHolder::Widget | ActionHolder::Field => match target.part() {
            Part::Two => AdditionalActions::Forbidden,
            Part::Four => AdditionalActions::Permitted,
        },
        // ISO 19005-2 section 6.5.2 enumerates four places, and an annotation that is not a
        // widget is none of them.
        ActionHolder::Annotation => match target.part() {
            Part::Two => AdditionalActions::Permitted,
            Part::Four => AdditionalActions::OnlyAnnotationTriggers,
        },
    }
}

/// Whether this `/AA` key is one of ISO 32000-2 Table 197's annotation triggers.
#[must_use]
pub fn annotation_trigger(key: &str) -> bool {
    ANNOTATION_TRIGGERS.contains(&key)
}

/// Whether either part admits an `/A` entry written in this kind of dictionary.
///
/// ISO 19005-2 section 6.4.1 and ISO 19005-4 section 6.4.1 both forbid it on a widget annotation
/// or field dictionary; nothing in either part forbids an `/A` anywhere else, so what a link
/// annotation or an outline item states is judged by its action's type alone.
#[must_use]
pub const fn action_entry_admitted(holder: ActionHolder) -> bool {
    !matches!(holder, ActionHolder::Widget | ActionHolder::Field)
}

/// Every place in the document an action can be performed from.
///
/// The walks the rows above are judged over, handed out as a population so that a converter
/// removing what a part forbids visits exactly what the validator read. A holder the file wrote
/// directly into its parent has no object of its own and is reported with `at: None` — a caller
/// that has to *edit* one has nothing to reach.
#[must_use]
pub fn action_sites(document: &Document, target: Target) -> Vec<ActionSite> {
    let exam = Examination::new(document, target);
    let mut out = Vec::new();
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    if document.catalog().is_ok() {
        // §7.5.5 makes the trailer's `/Root` the catalog's own reference, which is what an
        // edit to the catalog has to name.
        out.push(ActionSite {
            at: document
                .trailer()
                .get("Root")
                .and_then(|value| crate::named(document, value)),
            holder: ActionHolder::Catalog,
            page: None,
            dict: document.catalog().unwrap_or_default(),
        });
    }
    for (index, page) in crate::every_page(document).enumerate() {
        let Some(page) = page else {
            continue;
        };
        out.push(ActionSite {
            at: page.id,
            holder: ActionHolder::Page,
            page: Some(index),
            dict: page.dict.clone(),
        });
    }
    for annotation in exam.annotations() {
        let widget = name_at(document, &annotation.dict, "Subtype").as_deref() == Some("Widget");
        if let Some(id) = annotation.id
            && !seen.insert(id)
        {
            continue;
        }
        out.push(ActionSite {
            at: annotation.id,
            holder: if widget {
                ActionHolder::Widget
            } else {
                ActionHolder::Annotation
            },
            page: Some(annotation.page),
            dict: annotation.dict.clone(),
        });
    }
    for_each_field(document, |place, dictionary| {
        if let Some(id) = place.object
            && !seen.insert(id)
        {
            return;
        }
        out.push(ActionSite {
            at: place.object,
            holder: ActionHolder::Field,
            page: None,
            dict: dictionary.clone(),
        });
    });
    let outline = Outline::read(document, &Pages::new(document));
    push_outline_sites(document, &outline.items, &mut out);
    out
}

/// Every outline item of the tree, as a site of its own.
fn push_outline_sites(document: &Document, items: &[Item], out: &mut Vec<ActionSite>) {
    for item in items {
        if let Some(dict) = document.get(item.id).as_dict() {
            out.push(ActionSite {
                at: Some(item.id),
                holder: ActionHolder::OutlineItem,
                page: None,
                dict: dict.clone(),
            });
        }
        push_outline_sites(document, &item.children, out);
    }
}

#[cfg(test)]
mod tests {
    use crate::Examination;
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    use pdf_syntax::{Document, ObjectId};

    use crate::finding::Findings;
    use crate::target::{Flavour, Level, Target};

    use crate::target::Part;

    use super::{
        PERMITTED_IN_PART_FOUR, REQUIREMENTS, additional_actions_hold_only_annotation_triggers,
        annotation_subtype_permitted, annotations_of_a_forbidden_subtype,
        appearance_dictionary_holds_only_normal, appearance_dictionary_present_four,
        appearance_dictionary_present_two, flags_entry_present, named_action_is_page_navigation,
        no_action_on_widget_or_field, no_additional_actions_dictionary,
        no_file_attachment_annotation, no_javascript_action, no_launch_multimedia_or_form_actions,
        no_three_dimensional_annotation, normal_appearance_shape, printable_and_visible,
        subtype_permitted_by_part_four, subtype_permitted_by_part_two,
    };
    use super::{
        digest_covers_the_whole_file, first_signed_data, no_deprecated_set_state_or_no_op_actions,
        no_optional_content_or_view_action, pkcs7, revocation_information_is_a_signed_attribute,
        signature_is_a_single_signer_cms_object, signature_object_conforms_to_pkcs7,
        signatures_use_signature_fields, single_signer_departure, three_dimensional_stream_format,
    };
    use super::{range_departures, timestamped_file_follows_the_base_standard};

    /// Review 2497's D05: a document `/JavaScript` name tree holding one pair more than a walk
    /// collects. The walk's cut was dropped with the bare form, so the verdict read a tree cut
    /// short as whole; it is recorded on the document's channel, where it reads "not fully read".
    #[test]
    fn a_script_tree_past_the_walks_bound_records_its_cut() {
        // Two leaves of half the bound each and a third of one pair: an array holds at most
        // 2^20 elements, which is the bound's pairs and not its keys and values together.
        let half = format!(
            "<< /Names [{}] >>",
            "(a) null ".repeat(pdf_syntax::tree::MAX_TREE_PAIRS / 2)
        );
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Kids [4 0 R 5 0 R 6 0 R] >>",
            &half,
            &half,
            "<< /Names [(b) null] >>",
        ]);
        let catalog = document.catalog().expect("the catalog");
        let mut roots = Vec::new();
        super::push_document_scripts(&document, &catalog, &mut roots);
        assert_eq!(roots.len(), pdf_syntax::tree::MAX_TREE_PAIRS);
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["syntax/tree-pairs"]);
        assert!(crate::repairs::reads_cut(cuts[0]));
    }

    /// A file built from its objects, numbered from 1, with `/Root 1 0 R`.
    fn document(objects: &[&str]) -> Document {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("the fixture is a valid file")
    }

    /// A one-page document whose page carries the annotations given, numbered from object 4.
    fn with_annotations(annotations: &[&str]) -> Document {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            String::new(),
        ];
        let mut references = String::new();
        for (index, annotation) in annotations.iter().enumerate() {
            let number = index.saturating_add(4);
            let _ = write!(references, "{number} 0 R ");
            objects.push((*annotation).to_owned());
        }
        objects[2] =
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{references}] >>");
        let borrowed: Vec<&str> = objects.iter().map(String::as_str).collect();
        document(&borrowed)
    }

    /// An appearance dictionary's `/N` naming no object is ISO 32000-2 §7.3.10's null object,
    /// which §7.3.7 makes an absent entry: the widget has no normal appearance.
    #[test]
    fn a_normal_appearance_naming_no_object_is_no_normal_appearance() {
        let target = Target::Four(Flavour::Plain);
        let missing = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /F 4 /AP << /N 99 0 R /D << >> >> >>",
        ]);
        assert_eq!(super::visible_widgets(&missing, target).len(), 1);
        let extra = super::annotations_with_extra_appearance_states(&missing, target);
        assert_eq!(extra.len(), 1);
        assert!(!extra[0].normal, "an N naming no object is no N");

        let stated = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /F 4 /AP << /N << >> /D << >> >> >>",
        ]);
        assert_eq!(super::visible_widgets(&stated, target).len(), 0);
        let extra = super::annotations_with_extra_appearance_states(&stated, target);
        assert!(extra[0].normal);
    }

    /// How many places a predicate reported.
    /// The sentence [`pkcs7::pkcs7_departure`] reports, where it reports one.
    fn departure_text(contents: &[u8]) -> Option<String> {
        pkcs7::pkcs7_departure(contents).map(|departure| departure.what)
    }

    fn faults(document: &Document, predicate: fn(&Examination<'_>, &mut Findings)) -> usize {
        let mut findings = Findings::default();
        let exam = Examination::new(document, Target::Four(Flavour::Plain));
        predicate(&exam, &mut findings);
        findings.seen()
    }

    /// ISO 32000-1:2008, 12.5.6.1, Table 169, in that table's own order, less the three both
    /// parts strike by name.
    ///
    /// Transcribed from the edition ISO 19005-2 section 5.1 names rather than derived from the
    /// later one, which is the whole point of the test below: [`ADDED_BY_ISO_32000_2`] claims that
    /// subtracting ISO 32000-2 Table 171's two PDF 2.0 rows leaves exactly this, and a claim about
    /// a document is checked against the document.
    static ISO_32000_1_TABLE_169_LESS_THE_THREE_STRUCK: &[&str] = &[
        "Text",
        "Link",
        "FreeText",
        "Line",
        "Square",
        "Circle",
        "Polygon",
        "PolyLine",
        "Highlight",
        "Underline",
        "Squiggly",
        "StrikeOut",
        "Stamp",
        "Caret",
        "Ink",
        "Popup",
        "FileAttachment",
        "Widget",
        "PrinterMark",
        "TrapNet",
        "Watermark",
        "3D",
        "Redact",
    ];

    /// ISO 19005-2 section 6.3.1 admits what ISO 32000-1 defines, less `3D`, `Sound`, `Screen` and
    /// `Movie` — and the set this crate reaches by subtraction is that set.
    #[test]
    fn the_part_two_subtypes_are_the_ones_iso_32000_1_defines() {
        let derived: BTreeSet<&str> = PERMITTED_IN_PART_FOUR
            .iter()
            .copied()
            .filter(|subtype| !super::ADDED_BY_ISO_32000_2.contains(subtype))
            .collect();
        let transcribed: BTreeSet<&str> = ISO_32000_1_TABLE_169_LESS_THE_THREE_STRUCK
            .iter()
            .copied()
            .collect();
        assert_eq!(
            derived, transcribed,
            "subtracting Table 171's PDF 2.0 rows gives ISO 32000-1's Table 169 less the three \
             section 6.3.1 strikes"
        );
    }

    /// [`annotation_subtype_permitted`] answers exactly what the two rows report, subtype for
    /// subtype and part for part.
    ///
    /// **The predicate is what a converter removes annotations by**, so a predicate that drifted
    /// from the rows would have it removing an annotation the requirement passed or leaving one it
    /// failed. The population is derived rather than listed — every subtype either part's table
    /// names, plus the three struck ones and a name no table defines — so a row added to
    /// `PERMITTED_IN_PART_FOUR` is covered without this test being edited (trap 25).
    #[test]
    fn the_predicate_answers_what_the_two_rows_report() {
        let mut subtypes: Vec<&str> = PERMITTED_IN_PART_FOUR.to_vec();
        subtypes.extend(["Sound", "Screen", "Movie", "Salamander"]);
        for subtype in subtypes {
            let file = with_annotations(&[&format!(
                "<< /Type /Annot /Subtype /{subtype} /Rect [0 0 1 1] /F 4 /AP << /N 9 0 R >> >>"
            )]);
            for (part, row) in [
                (
                    Part::Two,
                    subtype_permitted_by_part_two as fn(&Examination<'_>, &mut Findings),
                ),
                (Part::Four, subtype_permitted_by_part_four),
            ] {
                assert_eq!(
                    annotation_subtype_permitted(Some(subtype), part),
                    faults(&file, row) == 0,
                    "{subtype} under {part:?}"
                );
            }
        }
    }

    /// An annotation stating no `/Subtype` is of no type either edition's table defines.
    #[test]
    fn an_annotation_stating_no_subtype_is_permitted_by_neither_part() {
        let file =
            with_annotations(&["<< /Type /Annot /Rect [0 0 1 1] /F 4 /AP << /N 9 0 R >> >>"]);
        for (part, row) in [
            (
                Part::Two,
                subtype_permitted_by_part_two as fn(&Examination<'_>, &mut Findings),
            ),
            (Part::Four, subtype_permitted_by_part_four),
        ] {
            assert!(!annotation_subtype_permitted(None, part));
            assert_eq!(faults(&file, row), 1, "{part:?}");
        }
    }

    /// The population a converter is handed is the annotations the rows fail, with what each drew.
    #[test]
    fn the_population_names_the_annotation_the_page_holds_and_its_normal_appearance() {
        let file = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R 5 0 R] >>",
            "<< /Type /Annot /Subtype /Sound /Rect [0 0 1 1] /F 4 /AP << /N 6 0 R >> >>",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 1 1] /F 4 /AP << /N 7 0 R >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
        ]);
        let forbidden = annotations_of_a_forbidden_subtype(&file, Target::Four(Flavour::Plain));
        assert_eq!(forbidden.len(), 1, "the Square is one part 4 admits");
        let one = &forbidden[0];
        assert_eq!(one.subtype.as_deref(), Some("Sound"));
        assert_eq!(one.page, 0);
        assert_eq!(
            one.normal_appearance,
            Some(ObjectId::new(6, 0)),
            "and the marks a removal would take off the page are named"
        );
    }

    /// An `/AP` whose `/N` is a subdictionary of states names no single normal appearance.
    ///
    /// §12.5.5 makes which of a subdictionary's streams is drawn a question the annotation's own
    /// `/AS` answers, so no one stream is *the* normal appearance until it does.
    #[test]
    fn a_normal_appearance_that_is_a_subdictionary_of_states_names_no_stream() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Sound /Rect [0 0 1 1] /F 4 /AP << /N << /On 5 0 R >> >> >>",
        ]);
        let forbidden = annotations_of_a_forbidden_subtype(&file, Target::Four(Flavour::Plain));
        assert_eq!(forbidden.len(), 1);
        assert_eq!(forbidden[0].normal_appearance, None);
    }

    /// ISO 19005-4 section 6.3.1 admits the two subtypes PDF 2.0 added; ISO 19005-2 section 6.3.1
    /// cannot.
    #[test]
    fn the_two_parts_disagree_about_the_subtypes_pdf_2_added() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Projection /Rect [0 0 1 1] /F 4 /AP << /N 9 0 R >> >>",
        ]);
        assert_eq!(
            faults(&file, subtype_permitted_by_part_four),
            0,
            "Table 171 lists Projection"
        );
        assert_eq!(
            faults(&file, subtype_permitted_by_part_two),
            1,
            "ISO 32000-1 does not, and PDF/A-2 admits only what it defines"
        );
    }

    /// ISO 19005-2 section 6.5.1, ISO 19005-4 section 6.6.1: the two actions earlier specifications
    /// withdrew.
    ///
    /// The `/S` values are the ones the Arlington PDF Model's Adobe PDF 1.2 tables give — see
    /// [`DEPRECATED_ACTIONS`] — and they are what the corpus's own witnesses for both clauses use.
    #[test]
    fn a_set_state_or_no_op_action_is_found_wherever_a_reader_could_reach_it() {
        for kind in ["SetState", "NOP"] {
            let file = with_annotations(&[&format!(
                "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /F 4 /A << /S /{kind} >> >>"
            )]);
            assert_eq!(
                faults(&file, no_deprecated_set_state_or_no_op_actions),
                1,
                "/S /{kind} is one of the two"
            );
        }
        let permitted = with_annotations(&[
            "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /F 4 /A << /S /GoTo >> >>",
        ]);
        assert_eq!(
            faults(&permitted, no_deprecated_set_state_or_no_op_actions),
            0
        );
    }

    /// ISO 19005-2 section 6.5.1 forbids the `SetOCGState` and `GoTo3DView` action types, and ISO
    /// 19005-4 section 6.6.1 forbids them outside a PDF/A-4e file: one predicate, two rows, and
    /// the second row's reach is its [`Applies`].
    #[test]
    fn an_optional_content_or_view_action_is_found_and_bound_outside_4e() {
        for kind in ["SetOCGState", "GoTo3DView"] {
            let file = with_annotations(&[&format!(
                "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /F 4 /A << /S /{kind} >> >>"
            )]);
            assert_eq!(
                faults(&file, no_optional_content_or_view_action),
                1,
                "/S /{kind} is one of the two"
            );
        }
        let permitted = with_annotations(&[
            "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /F 4 /A << /S /GoTo >> >>",
        ]);
        assert_eq!(faults(&permitted, no_optional_content_or_view_action), 0);
        let bound = |target: Target| {
            crate::table::binding(target)
                .map(|requirement| requirement.id)
                .collect::<Vec<_>>()
        };
        let four_row = "actions/optional-content-or-view-action-only-in-engineering-files";
        assert!(bound(Target::Four(Flavour::Plain)).contains(&four_row));
        assert!(bound(Target::Four(Flavour::F)).contains(&four_row));
        assert!(!bound(Target::Four(Flavour::E)).contains(&four_row));
        assert!(
            bound(Target::Two(Level::B)).contains(&"actions/no-optional-content-or-view-action")
        );
    }

    /// ISO 19005-4 section B.2.2, and the boundary its own NOTE draws.
    ///
    /// A 3D stream is one a 3D annotation names through `/3DD` or one that declares `/Type /3D`;
    /// an embedded file stream carrying 3D data for a `RichMedia` annotation is neither, which is
    /// what the clause's NOTE says in as many words.
    #[test]
    fn a_three_dimensional_stream_states_one_of_the_two_formats_annex_b_admits() {
        let with_format = |subtype: &str| {
            document(&[
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
                "<< /Type /Annot /Subtype /3D /Rect [0 0 1 1] /F 4 /3DD 5 0 R \
                 /AP << /N 6 0 R >> >>",
                &format!("<< /Type /3D /Subtype /{subtype} /Length 0 >>\nstream\n\nendstream"),
                "<< /Length 0 >>\nstream\n\nendstream",
            ])
        };
        for admitted in ["U3D", "PRC"] {
            assert_eq!(
                faults(&with_format(admitted), three_dimensional_stream_format),
                0
            );
        }
        assert_eq!(
            faults(&with_format("u3d"), three_dimensional_stream_format),
            1,
            "a PDF name is case-sensitive, so u3d is not U3D"
        );

        // Table 311 makes `/Type` optional, so a stream the annotation names directly is judged
        // whether or not it states one.
        let untyped = |entries: &str| {
            document(&[
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
                "<< /Type /Annot /Subtype /3D /Rect [0 0 1 1] /F 4 /3DD 5 0 R >>",
                &format!("<< {entries} /Length 0 >>\nstream\n\nendstream"),
            ])
        };
        for (entries, expected) in [("/Subtype /STEP", 1), ("", 1), ("/Subtype /PRC", 0)] {
            assert_eq!(
                faults(&untyped(entries), three_dimensional_stream_format),
                expected,
                "a stream without /Type stating {entries:?}"
            );
        }

        let rich_media = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /RichMedia /Rect [0 0 1 1] /F 4 /AP << /N 5 0 R >> \
             /RichMediaContent << /Subtype /3D /Assets << /Names [(a.prc) 6 0 R] >> >> >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Type /Filespec /F (a.prc) /UF (a.prc) /EF << /F 5 0 R >> >>",
        ]);
        assert_eq!(
            faults(&rich_media, three_dimensional_stream_format),
            0,
            "the clause's NOTE puts a RichMedia asset outside the rule"
        );
    }

    /// Both parts strike the same three multimedia subtypes.
    #[test]
    fn a_screen_annotation_is_refused_by_both_parts() {
        let file = with_annotations(&["<< /Type /Annot /Subtype /Screen /Rect [0 0 1 1] /F 4 >>"]);
        assert_eq!(faults(&file, subtype_permitted_by_part_two), 1);
        assert_eq!(faults(&file, subtype_permitted_by_part_four), 1);
    }

    /// ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 exempt a popup from stating
    /// flags and nothing else. (A `§` here would name ISO 32000-2, whose own 6.3.2 is about
    /// what makes a PDF processor conforming.)
    #[test]
    fn only_a_popup_may_omit_its_flags() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Popup /Rect [0 0 1 1] >>",
            "<< /Type /Annot /Subtype /Text /Rect [0 0 1 1] >>",
        ]);
        assert_eq!(faults(&file, flags_entry_present), 1);
    }

    /// The Print flag set, and the four hiding flags clear.
    #[test]
    fn the_flags_that_hide_an_annotation_are_each_reported() {
        // 1 | 2 | 32 | 256 sets Invisible, Hidden, NoView and ToggleNoView and leaves Print clear.
        let file = with_annotations(&["<< /Type /Annot /Subtype /Text /Rect [0 0 1 1] /F 291 >>"]);
        assert_eq!(
            faults(&file, printable_and_visible),
            5,
            "four flags set, and Print left clear"
        );
        let clean = with_annotations(&["<< /Type /Annot /Subtype /Text /Rect [0 0 1 1] /F 4 >>"]);
        assert_eq!(faults(&clean, printable_and_visible), 0);
    }

    /// The degenerate rectangle joins its two equalities with *and*, as ISO 32000-2 §12.5.2's
    /// 2020 NOTE settles.
    #[test]
    fn a_rectangle_flat_in_one_direction_still_needs_an_appearance() {
        let flat = with_annotations(&["<< /Type /Annot /Subtype /Square /Rect [1 2 1 9] /F 4 >>"]);
        assert_eq!(faults(&flat, appearance_dictionary_present_two), 1);
        let point = with_annotations(&["<< /Type /Annot /Subtype /Square /Rect [1 2 1 2] /F 4 >>"]);
        assert_eq!(faults(&point, appearance_dictionary_present_two), 0);
    }

    /// Part 4's exempt list is one subtype longer than part 2's.
    #[test]
    fn a_projection_annotation_needs_no_appearance_under_part_four() {
        let file =
            with_annotations(&["<< /Type /Annot /Subtype /Projection /Rect [0 0 4 4] /F 4 >>"]);
        assert_eq!(faults(&file, appearance_dictionary_present_four), 0);
        assert_eq!(
            faults(&file, appearance_dictionary_present_two),
            1,
            "part 2 exempts only Popup and Link"
        );
    }

    /// A button widget wants a subdictionary of states; everything else wants a stream.
    #[test]
    fn the_normal_appearance_takes_the_shape_the_field_type_asks_for() {
        let button = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [0 0 4 4] /F 4 /AP << /N << /Off 9 0 R >> >> >>",
        ]);
        assert_eq!(faults(&button, normal_appearance_shape), 0);
        let wrong = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [0 0 4 4] /F 4 /AP << /N << /Off 9 0 R >> >> >>",
        ]);
        assert_eq!(
            faults(&wrong, normal_appearance_shape),
            1,
            "a text field's normal appearance is a stream"
        );
    }

    /// A subdictionary whose states name no stream defines no appearance: `issue15557` maps
    /// `/Off` and `/Yes` to the *name* `null`, which §12.5.5 does not read as an appearance
    /// stream, where the null object is §7.3.9's absent entry.
    #[test]
    fn a_button_state_naming_no_stream_is_no_appearance_subdictionary() {
        let names = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [0 0 4 4] /F 4 /AP << /N << /Off /null /Yes /null >> >> >>",
        ]);
        assert_eq!(faults(&names, normal_appearance_shape), 1);
        let nulls = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [0 0 4 4] /F 4 /AP << /N << /Off null /Yes 9 0 R >> >> >>",
        ]);
        assert_eq!(
            faults(&nulls, normal_appearance_shape),
            0,
            "null is §7.3.9's absent entry"
        );
    }

    /// `/FT` is inheritable, so a widget kid of a button field is still a button.
    #[test]
    fn the_field_type_is_looked_up_through_the_parent_chain() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [0 0 4 4] /F 4 /AP << /N << /Off 9 0 R >> >> >>",
            "<< /FT /Btn /Kids [4 0 R] >>",
        ]);
        assert_eq!(faults(&file, normal_appearance_shape), 0);
    }

    /// A `/Next` chain is walked, because §12.6.2 performs what it names.
    #[test]
    fn an_action_reached_only_through_next_is_still_in_the_file() {
        let file = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /S /GoTo /D [3 0 R /Fit] /Next 5 0 R >>",
            "<< /S /Launch /F (x) >>",
        ]);
        assert_eq!(faults(&file, no_launch_multimedia_or_form_actions), 1);
    }

    /// How many fields `for_each_field` visits in a form whose `/Fields` is object 3 of `objects`.
    fn fields_visited(array: &str) -> usize {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            array,
        ]);
        let mut visited = 0_usize;
        super::for_each_field(&document, |_, _| visited = visited.saturating_add(1));
        visited
    }

    /// §7.3.10 lets any object be labelled as an indirect one, an array included, so a field
    /// written directly in an array may name that array as its own `/Kids` (ADR 9598).
    #[test]
    fn an_array_of_fields_its_own_direct_fields_name_is_read_once() {
        assert_eq!(fields_visited("[<< /T (a) /Kids 3 0 R >>]"), 1);
        assert_eq!(
            fields_visited("[<< /T (a) /Kids 3 0 R >> << /T (b) /Kids 3 0 R >>]"),
            2
        );
    }

    /// Table 196's `/Next` is "either a single action dictionary or an array of action
    /// dictionaries", and an action in such an array may name the array it stands in (ADR 9598).
    #[test]
    fn an_array_of_actions_its_own_direct_action_names_is_read_once() {
        let script = "<< /S /JavaScript /JS (1) /Next 4 0 R >>";
        for array in [format!("[{script}]"), format!("[{script} {script}]")] {
            let document = document(&[
                "<< /Type /Catalog /Pages 2 0 R /OpenAction 3 0 R >>",
                "<< /Type /Pages /Kids [] /Count 0 >>",
                "<< /S /Named /N /NextPage /Next 4 0 R >>",
                &array,
            ]);
            assert_eq!(
                faults(&document, no_javascript_action),
                array.matches("/JavaScript").count(),
                "{array}"
            );
        }
    }

    /// An array met where an action is asked for is no action, and that meeting is not its
    /// reading: `/OpenAction` may name an array, a destination (Table 29), before a `/Next` does.
    #[test]
    fn an_array_met_as_an_entry_is_still_read_as_a_next() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R /AA << /WC 3 0 R >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /S /Named /N /NextPage /Next 4 0 R >>",
            "[<< /S /JavaScript /JS (1) >>]",
        ]);
        assert_eq!(faults(&document, no_javascript_action), 1);
    }

    /// The document-level script tree is a place a JavaScript action hides from a page walk.
    #[test]
    fn a_document_level_script_is_found() {
        let file = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript << /Names [(one) 4 0 R] >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /S /JavaScript /JS (app.alert\\(1\\);) >>",
        ]);
        assert_eq!(faults(&file, no_javascript_action), 1);
    }

    /// Only the four page commands are permitted names.
    #[test]
    fn a_named_action_outside_the_four_is_reported() {
        let good = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Named /N /LastPage >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        assert_eq!(faults(&good, named_action_is_page_navigation), 0);
        let bad = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /Named /N /Print >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        assert_eq!(faults(&bad, named_action_is_page_navigation), 1);
    }

    /// Part 2 forbids `/AA` on a page outright; part 4 allows the entry and limits its keys.
    #[test]
    fn the_parts_treat_a_page_additional_actions_dictionary_differently() {
        let file = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AA << /O 4 0 R >> >>",
            "<< /S /GoTo /D [3 0 R /Fit] >>",
        ]);
        assert_eq!(
            faults(&file, no_additional_actions_dictionary),
            1,
            "PDF/A-2 forbids the entry"
        );
        assert_eq!(
            faults(&file, additional_actions_hold_only_annotation_triggers),
            1,
            "PDF/A-4 permits the entry and not the /O key in it"
        );
    }

    /// A widget's own `/AA` is exempt from part 4's key restriction.
    #[test]
    fn a_widgets_additional_actions_are_left_alone_by_part_four() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 4 4] /F 4 /AA << /K 5 0 R >> >>",
            "<< /S /GoTo /D [3 0 R /Fit] >>",
        ]);
        assert_eq!(
            faults(&file, additional_actions_hold_only_annotation_triggers),
            0
        );
        assert_eq!(
            faults(&file, no_additional_actions_dictionary),
            1,
            "PDF/A-2 forbids it on a widget"
        );
    }

    /// The flavour rows bind exactly the flavours the annexes do not relax.
    #[test]
    fn the_annex_relaxations_land_on_the_flavours_they_name() {
        let row = |id: &str| {
            REQUIREMENTS
                .iter()
                .find(|requirement| requirement.id == id)
                .expect("the row is in this module's table")
        };
        let attachment = row("annotations/file-attachment-only-in-embedded-file-files");
        assert!(attachment.binds(Target::Four(Flavour::Plain)));
        assert!(attachment.binds(Target::Four(Flavour::E)));
        assert!(
            !attachment.binds(Target::Four(Flavour::F)),
            "Annex A is what permits the annotation, so the prohibition stops at PDF/A-4f"
        );
        assert!(
            !attachment.binds(Target::Two(Level::B)),
            "ISO 19005-2 states no such rule: its FileAttachment is permitted outright"
        );
        let three_d = row("annotations/three-dimensional-only-in-engineering-files");
        assert!(three_d.binds(Target::Four(Flavour::Plain)));
        assert!(three_d.binds(Target::Four(Flavour::F)));
        assert!(
            !three_d.binds(Target::Four(Flavour::E)),
            "Annex B permits it"
        );
    }

    /// A file attachment is a subtype part 4 lists and part 2 permits without condition.
    #[test]
    fn a_file_attachment_annotation_is_the_flavour_rows_business_alone() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 4 4] /F 4 /AP << /N 9 0 R >> >>",
        ]);
        assert_eq!(faults(&file, subtype_permitted_by_part_two), 0);
        assert_eq!(faults(&file, subtype_permitted_by_part_four), 0);
        assert_eq!(faults(&file, no_file_attachment_annotation), 1);
        assert_eq!(faults(&file, no_three_dimensional_annotation), 0);
    }

    /// An appearance dictionary holds `/N` and nothing else, in both parts.
    #[test]
    fn a_rollover_appearance_is_a_key_too_many() {
        let file = with_annotations(&[
            "<< /Type /Annot /Subtype /Square /Rect [0 0 4 4] /F 4 /AP << /N 9 0 R /R << >> /D << >> >> >>",
        ]);
        assert_eq!(faults(&file, appearance_dictionary_holds_only_normal), 2);
    }

    /// Both parts forbid `/A` on a widget, and the field tree is walked as well as the page.
    #[test]
    fn an_action_on_a_field_the_page_never_lists_is_still_found() {
        let file = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /FT /Btn /T (b) /A << /S /GoTo /D [3 0 R /Fit] >> >>",
        ]);
        assert_eq!(faults(&file, no_action_on_widget_or_field), 1);
    }

    /// The bytes of a file built from its objects, numbered from 1, with `/Root 1 0 R` — the
    /// same construction as [`document`], kept as bytes so that a test can patch offsets into
    /// them before the file is opened.
    fn file(objects: &[&str]) -> Vec<u8> {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        out.into_bytes()
    }

    /// Hexadecimal characters reserved for a fixture signature's value.
    const ROOM: usize = 64;

    /// Characters the fixture reserves for its `/ByteRange` array: room for three pairs, so that
    /// a test can state one gap too many.
    const HOLE: usize = "[0000000000 0000000000 0000000000 0000000000 0000000000 0000000000]".len();

    /// A file signed the way ISO 32000-1:2008, 12.8.1 says one is, minus the cryptography: a
    /// form with one signature field whose `/V` states a `/ByteRange` naming everything but the
    /// `/Contents` string, delimiters included, which is where every real producer puts the gap.
    ///
    /// Returns the bytes and the offset of the `/ByteRange` array's first character, so that a
    /// test can overwrite the array — every number is written ten digits wide and the array is
    /// padded to [`HOLE`] for exactly that reason — with a range that breaks the annex in one
    /// particular way.
    fn signed_file() -> (Vec<u8>, usize) {
        let signature = format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0000000000 0000000000 0000000000 0000000000 0000000000 0000000000] \
             /Contents <{}> >>",
            "ab".repeat(ROOM / 2)
        );
        let mut bytes = file(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
            &signature,
        ]);
        let open = bytes
            .windows(11)
            .position(|window| window == b"/Contents <")
            .expect("the /Contents string")
            .saturating_add(10);
        let after = open.saturating_add(ROOM).saturating_add(2);
        let range_at = bytes
            .windows(11)
            .position(|window| window == b"/ByteRange ")
            .expect("the /ByteRange entry")
            .saturating_add(11);
        let tail = bytes.len().saturating_sub(after);
        write_range(&mut bytes, range_at, &[(0, open), (after, tail)]);
        (bytes, range_at)
    }

    /// Overwrites the fixture's `/ByteRange` array in place, ten digits a number.
    fn write_range(bytes: &mut [u8], at: usize, pairs: &[(usize, usize)]) {
        let mut text = String::from("[");
        for (index, (start, length)) in pairs.iter().enumerate() {
            if index > 0 {
                text.push(' ');
            }
            let _ = write!(text, "{start:010} {length:010}");
        }
        text.push(']');
        let hole = HOLE;
        assert!(
            text.len() <= hole,
            "the array fits where the fixture left room"
        );
        while text.len() < hole {
            text.insert(text.len().saturating_sub(1), ' ');
        }
        bytes[at..at.saturating_add(hole)].copy_from_slice(text.as_bytes());
    }

    /// The pairs the fixture's `/ByteRange` states.
    fn pairs_of(bytes: &[u8], at: usize) -> Vec<(usize, usize)> {
        let text = std::str::from_utf8(&bytes[at.saturating_add(1)..at.saturating_add(HOLE - 1)])
            .expect("ten-digit numbers");
        let numbers: Vec<usize> = text
            .split_whitespace()
            .map(|n| n.parse().expect("a number"))
            .collect();
        numbers.chunks(2).map(|pair| (pair[0], pair[1])).collect()
    }

    /// ISO 19005-2 Annex B.1: a range from byte zero to the end of the file, with one gap that
    /// is the `/Contents` string, is the range the annex requires.
    #[test]
    fn a_range_over_the_whole_file_but_the_value_meets_the_annex() {
        let (bytes, _) = signed_file();
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 0);
    }

    /// ISO 32000-1:2008, 12.8.1 NOTE 1: a signed document saved by incremental update keeps the
    /// bytes the signature's range covers, and ISO 19005-2 section 6.4.3 permits the signatures
    /// 12.8.1 permits — so a range ending at its own revision's `%%EOF` with an update after it
    /// covered the entire file *as it was signed*, which is what the annex asks.
    #[test]
    fn an_update_appended_after_the_signature_is_not_the_signatures_fault() {
        let (mut bytes, _) = signed_file();
        append_an_update(&mut bytes);
        let document = Document::open(bytes).expect("a valid updated file");
        assert!(
            document
                .get_key(document.trailer(), "Prev")
                .as_integer()
                .is_some()
        );
        assert_eq!(faults(&document, digest_covers_the_whole_file), 0);
    }

    /// A range that stops short of the marker has left bytes of the signed file outside the
    /// digest, which is the shape the annex's NOTE 2 says the rule exists to prevent.
    #[test]
    fn a_range_that_stops_before_the_marker_is_reported() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(&mut bytes, at, &[pairs[0], (pairs[1].0, pairs[1].1 - 3)]);
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 1);
    }

    /// A range that stops at `%%EOF` and leaves the file's own last end-of-line outside the
    /// digest has not covered the entire file: the marker is the current file's last line, not
    /// a boundary an update was appended after.
    #[test]
    fn the_files_own_last_end_of_line_is_part_of_the_entire_file() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(&mut bytes, at, &[pairs[0], (pairs[1].0, pairs[1].1 - 1)]);
        assert!(bytes.ends_with(b"%%EOF\n"));
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 1);
    }

    /// A range naming bytes the file does not have is one no digest over this file was computed
    /// with — the corpus's `6-1-12-t01-pass-a` has exactly this shape, on a signature no field
    /// reaches.
    #[test]
    fn a_range_past_the_end_of_the_file_is_reported() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(&mut bytes, at, &[pairs[0], (pairs[1].0, pairs[1].1 + 10)]);
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 1);
    }

    /// The gap has to be the signature value: one that starts a byte early excludes a byte of
    /// the dictionary from the digest and includes a delimiter-less spelling of nothing.
    #[test]
    fn a_gap_that_is_not_the_value_is_reported() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(&mut bytes, at, &[(0, pairs[0].1 - 1), pairs[1]]);
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 1);
    }

    /// The value's delimiters may be on either side of the gap: a gap over the hexadecimal
    /// digits alone still excludes exactly the signature value.
    #[test]
    fn a_gap_that_leaves_the_delimiters_in_the_digest_still_excludes_the_value() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(
            &mut bytes,
            at,
            &[(0, pairs[0].1 + 1), (pairs[1].0 - 1, pairs[1].1 + 1)],
        );
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 0);
    }

    /// Two gaps exclude more than the signature value, whatever the second one is.
    #[test]
    fn a_second_gap_is_reported() {
        let (mut bytes, at) = signed_file();
        let pairs = pairs_of(&bytes, at);
        write_range(&mut bytes, at, &[(0, 10), (12, pairs[0].1 - 12), pairs[1]]);
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(faults(&document, digest_covers_the_whole_file), 1);
    }

    /// A field prepared for a signature and never signed states neither entry, and is not a
    /// signature the annex has anything to say about.
    #[test]
    fn an_unsigned_signature_field_is_not_judged() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (Signature1) /Subtype /Widget /V 4 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite >>",
        ]);
        assert_eq!(faults(&document, digest_covers_the_whole_file), 0);
    }

    /// A one-signer CMS `SignedData`, DER-encoded, carrying its signer's self-signed P-256
    /// certificate: `openssl cms -sign -binary -md sha256 -outform DER` over twelve bytes.
    ///
    /// **A test vector rather than an oracle**, on `pdf_signature::x509_fixtures`' footing: X.690
    /// and RFC 5652 define the encoding and the structure, and what the vector pins is that the
    /// row walks them. The variations the tests below need are built from it by splicing its own
    /// values, so each departs from the annex in exactly one way.
    const ONE_SIGNER: &str = "\
        3082034e06092a864886f70d010702a082033f3082033b020101310d300b0609\
        608648016503040201300b06092a864886f70d010701a082018e3082018a3082\
        0131a003020102021477eee907c9f93e0b5e2854922e2574b34572912c300a06\
        082a8648ce3d040302301b3119301706035504030c107064662d617263686976\
        652d74657374301e170d3236313230393233313330325a170d33363132303632\
        33313330325a301b3119301706035504030c107064662d617263686976652d74\
        6573743059301306072a8648ce3d020106082a8648ce3d030107034200044b30\
        b9219897dc23906631697bd06dec3cb5886c60268f0744b783bcc07db680bf21\
        9c05ff1837bd43b2a1f28f39740d609b4bee98a0c37a6607427ed5c9c14ba353\
        3051301d0603551d0e04160414ce78629b7da9c0df728b7d67dcfd437ec663d0\
        53301f0603551d23041830168014ce78629b7da9c0df728b7d67dcfd437ec663\
        d053300f0603551d130101ff040530030101ff300a06082a8648ce3d04030203\
        4700304402204415bc308d1e1eab8db8c1df1e88d6ca4e99890599dc1047c241\
        aa24227e1e1d02204a14fb52b62e7c7170f0bacfa68b7908b36164dc2cf97cc8\
        fb63c7e34530a08831820186308201820201013033301b311930170603550403\
        0c107064662d617263686976652d74657374021477eee907c9f93e0b5e285492\
        2e2574b34572912c300b0609608648016503040201a081e4301806092a864886\
        f70d010903310b06092a864886f70d010701301c06092a864886f70d01090531\
        0f170d3236313230393233313330325a302f06092a864886f70d010904312204\
        20d6eade346b42f707c1684aa3d3c029ab0809164b8b878fcccf56fe1d83b3dc\
        1d307906092a864886f70d01090f316c306a300b060960864801650304012a30\
        0b0609608648016503040116300b0609608648016503040102300a06082a8648\
        86f70d0307300e06082a864886f70d030202020080300d06082a864886f70d03\
        02020140300706052b0e030207300d06082a864886f70d0302020128300a0608\
        2a8648ce3d04030204483046022100c7952a52b8cfc90196cade7aa0bc505ffb\
        0a505b6cafd16e2acb30dc2967ff670221008fbc6fce0137c9896b36efe0db32\
        9cdfdd69eb8825ee09ec851f87dbbe3b1ac8";

    /// [`ONE_SIGNER`] as bytes.
    fn one_signer() -> Vec<u8> {
        ONE_SIGNER
            .as_bytes()
            .chunks(2)
            .map(|pair| {
                u8::from_str_radix(std::str::from_utf8(pair).expect("ASCII"), 16).expect("hex")
            })
            .collect()
    }

    /// One tag-length-value in X.690's definite form, the length in the fewest octets clause 10.1
    /// allows.
    fn tlv(identifier: u8, contents: &[u8]) -> Vec<u8> {
        let mut out = vec![identifier];
        let length = contents.len();
        if length < 0x80 {
            out.push(u8::try_from(length).expect("under 128"));
        } else {
            let octets: Vec<u8> = length
                .to_be_bytes()
                .into_iter()
                .skip_while(|&octet| octet == 0)
                .collect();
            out.push(0x80 | u8::try_from(octets.len()).expect("a few octets"));
            out.extend_from_slice(&octets);
        }
        out.extend_from_slice(contents);
        out
    }

    /// [`ONE_SIGNER`] rebuilt with its `SignedData` members passed through `change`, which sees
    /// each member's whole encoding in order.
    fn rebuilt(change: impl Fn(Vec<Vec<u8>>) -> Vec<Vec<u8>>) -> Vec<u8> {
        use pdf_signature::der::Reader;
        let bytes = one_signer();
        let mut reader = Reader::new(&bytes).expect("small");
        let content_info = reader.next_value().expect("readable").expect("one value");
        let mut outer = content_info.children().expect("constructed");
        let content_type = outer.next_value().expect("readable").expect("the type");
        let explicit = outer.next_value().expect("readable").expect("the [0]");
        let signed = explicit
            .children()
            .expect("constructed")
            .next_value()
            .expect("readable")
            .expect("the SignedData");
        let mut members = signed.children().expect("constructed");
        let mut kept = Vec::new();
        while let Some(member) = members.next_value().expect("readable") {
            kept.push(member.encoding().to_vec());
        }
        let body = tlv(0x30, &change(kept).concat());
        tlv(
            0x30,
            &[content_type.encoding().to_vec(), tlv(0xA0, &body)].concat(),
        )
    }

    /// [`ONE_SIGNER`] with ISO 32000-1:2008, 12.8.3.3.2's revocation information attribute added
    /// to its signer's signed attributes, or written as its one unsigned attribute.
    ///
    /// The value is an empty `RevocationInfoArchival`, whose three members that subclause makes
    /// optional; the row reads where the attribute is, not what it holds.
    fn with_revocation_information(signed: bool) -> Vec<u8> {
        use pdf_signature::der::Reader;
        let attribute = tlv(
            0x30,
            &[
                tlv(0x06, pdf_signature::cms::ADBE_REVOCATION_INFO_ARCHIVAL),
                tlv(0x31, &tlv(0x30, &[])),
            ]
            .concat(),
        );
        rebuilt(|mut members| {
            let infos = members.pop().expect("the signerInfos member");
            let mut set = Reader::new(&infos).expect("small");
            let set = set.next_value().expect("readable").expect("the set");
            let first_signer = set
                .children()
                .expect("constructed")
                .next_value()
                .expect("readable")
                .expect("one signer");
            let mut fields = first_signer.children().expect("constructed");
            let mut kept = Vec::new();
            while let Some(field) = fields.next_value().expect("readable") {
                if signed && field.identifier == 0xA0 {
                    kept.push(tlv(0xA0, &[field.contents, attribute.as_slice()].concat()));
                } else {
                    kept.push(field.encoding().to_vec());
                }
            }
            if !signed {
                kept.push(tlv(0xA1, &attribute));
            }
            members.push(tlv(0x31, &tlv(0x30, &kept.concat())));
            members
        })
    }

    /// ISO 19005-2 Annex B.1 with ISO 32000-1:2008, 12.8.3.3.2: the revocation information
    /// attribute meets the annex as a signed attribute and fails it as an unsigned one, before and
    /// after the zero bytes a producer reserves; a signature carrying none is no fault, because the
    /// annex leaves its presence a recommendation.
    #[test]
    fn revocation_information_is_judged_by_where_the_signer_put_it() {
        let oid = pdf_signature::cms::ADBE_REVOCATION_INFO_ARCHIVAL;
        let signed = with_revocation_information(true);
        let unsigned = with_revocation_information(false);
        // The fixtures are read as they were built, so a pass below is not a parse that failed.
        let read = |object: &[u8]| {
            first_signed_data(object)
                .and_then(|cms| cms.attribute(oid).map(|attribute| attribute.signed))
        };
        assert_eq!(read(&signed), Some(true));
        assert_eq!(read(&unsigned), Some(false));
        let judged = |object: &[u8]| {
            faults(
                &signed_with(object),
                revocation_information_is_a_signed_attribute,
            )
        };
        assert_eq!(judged(&one_signer()), 0, "no revocation information at all");
        assert_eq!(judged(&signed), 0);
        assert_eq!(judged(&unsigned), 1);
        assert_eq!(judged(&[unsigned.as_slice(), &[0; 75]].concat()), 1);
        assert_eq!(
            judged(b"not a signature value"),
            0,
            "the single-signer row's finding"
        );
    }

    /// ISO 19005-2 section 6.4.3 and ISO 19005-4 section 6.5.1: a signature dictionary a signature
    /// field holds is specified through one, whichever other dictionary also names it.
    #[test]
    fn a_signature_a_signature_field_holds_meets_the_sentence() {
        assert_eq!(
            faults(&signed_with(&one_signer()), signatures_use_signature_fields),
            0
        );
        for key in ["DocMDP", "UR3"] {
            let named = document(&[
                &format!(
                    "<< /Type /Catalog /Pages 2 0 R /Perms << /{key} 4 0 R >> \
                     /AcroForm << /Fields [3 0 R] /SigFlags 3 >> >>"
                ),
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached >>",
            ]);
            assert_eq!(faults(&named, signatures_use_signature_fields), 0, "{key}");
        }
    }

    /// The same sentences: a signature dictionary the permissions dictionary names and no
    /// signature field holds fails them, a usage rights signature included (section 5.1's "as
    /// modified by"), and so does one written in place there; it is reported once, not again as a
    /// typed object.
    #[test]
    fn a_signature_only_the_permissions_dictionary_names_is_reported() {
        for key in ["DocMDP", "UR3"] {
            let alone = document(&[
                &format!("<< /Type /Catalog /Pages 2 0 R /Perms << /{key} 3 0 R >> >>"),
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached >>",
            ]);
            assert_eq!(faults(&alone, signatures_use_signature_fields), 1, "{key}");
            let in_place = document(&[
                &format!(
                    "<< /Type /Catalog /Pages 2 0 R /Perms << /{key} << /Filter /Adobe.PPKLite \
                     /SubFilter /adbe.pkcs7.detached >> >> >>"
                ),
                "<< /Type /Pages /Count 0 /Kids [] >>",
            ]);
            assert_eq!(
                faults(&in_place, signatures_use_signature_fields),
                1,
                "{key}"
            );
        }
    }

    /// ISO 32000-2 §12.7.3: a form's fields are the ones its interactive form dictionary, the
    /// catalog's `AcroForm`, reaches. A widget stating `/FT /Sig` and the signature as its `/V`,
    /// named only by a page's `/Annots` in a catalog with no `AcroForm`, is no field, so the
    /// signature the permissions dictionary names is held by none (ADR 6742).
    #[test]
    fn a_signature_widget_outside_any_form_holds_no_signature() {
        let outside = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 5 0 R >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature2) /Rect [0 0 0 0] /F 132 \
             /P 3 0 R /V 5 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached >>",
        ]);
        assert_eq!(faults(&outside, signatures_use_signature_fields), 1);
    }

    /// The same sentences, over the cross-reference table's population: a dictionary whose `Type`
    /// is `Sig` and that no signature field holds is reported, including one a field of another
    /// type names; a dictionary stating no `Type` and a document timestamp's are not judged.
    #[test]
    fn a_typed_signature_dictionary_no_signature_field_holds_is_reported() {
        let orphan = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Tx /T (Text1) /V 4 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached >>",
        ]);
        assert_eq!(faults(&orphan, signatures_use_signature_fields), 2);
        let unjudged = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /Contents <00> >>",
            "<< /Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161 >>",
        ]);
        assert_eq!(faults(&unjudged, signatures_use_signature_fields), 0);
    }

    /// A document whose one signature field's value states `contents`.
    fn signed_with(contents: &[u8]) -> Document {
        let hex: String = contents.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        });
        document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
            &format!(
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                 /ByteRange [0 0 0 0] /Contents <{hex}> >>"
            ),
        ])
    }

    /// ISO 19005-2 Annex B.1: a DER-encoded signed-data object with one signer and the
    /// certificate that signer names meets the sentence, and so does the same object followed by
    /// the zero bytes a producer reserves room with.
    #[test]
    fn a_der_object_with_one_signer_and_its_certificate_meets_the_annex() {
        let object = one_signer();
        assert_eq!(
            faults(
                &signed_with(&object),
                signature_is_a_single_signer_cms_object
            ),
            0
        );
        let reserved = [object.as_slice(), &[0; 301]].concat();
        assert_eq!(
            faults(
                &signed_with(&reserved),
                signature_is_a_single_signer_cms_object
            ),
            0,
            "an odd run of zeros is the reservation, not a value"
        );
        assert_eq!(
            faults(
                &signed_with(&rebuilt(|members| members)),
                signature_is_a_single_signer_cms_object
            ),
            0,
            "the splicing itself departs from nothing"
        );
    }

    /// ISO 19005-2 Annex B.1's *DER-encoded*: the same object with its outermost length in X.690
    /// clause 8.1.3.6's indefinite form is still the RFC 5652 object the parse reads, and clause
    /// 10.1 forbids that form in DER — so the row fails what a CMS parse alone would pass.
    #[test]
    fn an_indefinite_length_is_not_der() {
        let object = one_signer();
        let header = 4; // `30 82 03 4e`: a SEQUENCE whose length takes two octets.
        let indefinite = [&[0x30, 0x80][..], &object[header..], &[0x00, 0x00]].concat();
        assert!(pdf_signature::cms::signed_data(&indefinite).is_ok());
        assert!(
            single_signer_departure(&indefinite)
                .is_some_and(|why| why.contains("indefinite length"))
        );
        assert!(
            single_signer_departure(&[&[0x30, 0x83, 0x00][..], &object[2..]].concat())
                .is_some_and(|why| why.contains("10.1 needs 3"))
        );
        assert_eq!(
            faults(
                &signed_with(&indefinite),
                signature_is_a_single_signer_cms_object
            ),
            1
        );
        // And a length in more octets than clause 10.1's minimum, the other half of that clause.
        let long = [&[0x30, 0x83, 0x00][..], &object[2..]].concat();
        assert_eq!(
            faults(&signed_with(&long), signature_is_a_single_signer_cms_object),
            1
        );
    }

    /// ISO 19005-2 Annex B.1's *exactly one signer*: the `signerInfos` set holding the one
    /// `SignerInfo` twice is two signers, in an encoding that is still DER (the two members are
    /// equal, so X.690 clause 11.6's order holds).
    #[test]
    fn two_signers_are_not_one() {
        let twice = rebuilt(|mut members| {
            let infos = members.pop().expect("signerInfos is last");
            let mut reader = pdf_signature::der::Reader::new(&infos).expect("small");
            let set = reader.next_value().expect("readable").expect("the SET");
            let info = set
                .children()
                .expect("constructed")
                .next_value()
                .expect("readable")
                .expect("one SignerInfo")
                .encoding()
                .to_vec();
            members.push(tlv(0x31, &[info.clone(), info].concat()));
            members
        });
        assert!(
            single_signer_departure(&twice).is_some_and(|why| why.contains("states 2 signers"))
        );
        assert_eq!(
            faults(
                &signed_with(&twice),
                signature_is_a_single_signer_cms_object
            ),
            1
        );
    }

    /// ISO 19005-2 Annex B.1's *at least the signer's X.509 certificate*: the same object with its
    /// `certificates` member — RFC 5652's `[0] IMPLICIT`, the `A0` among the members — taken out.
    #[test]
    fn a_signer_without_its_certificate_does_not_meet_the_annex() {
        let bare = rebuilt(|members| {
            members
                .into_iter()
                .filter(|member| member.first() != Some(&0xA0))
                .collect()
        });
        assert!(single_signer_departure(&bare).is_some_and(|why| why.contains("certificate")));
        assert_eq!(
            faults(&signed_with(&bare), signature_is_a_single_signer_cms_object),
            1
        );
    }

    /// ISO 19005-2 Annex B.1's *PKCS#7 object*: a §12.8.3.2 `adbe.x509.rsa_sha1` value is a DER
    /// `OCTET STRING` holding a PKCS #1 signature, not a signed-data object; and bytes written
    /// after the one object are not the zeros of the room reserved for it.
    #[test]
    fn a_value_that_is_not_one_signed_data_object_does_not_meet_the_annex() {
        let pkcs1 = tlv(0x04, &[0x5A; 256]);
        assert!(single_signer_departure(&pkcs1).is_some_and(|why| why.contains("PKCS#7")));
        assert_eq!(
            faults(
                &signed_with(&pkcs1),
                signature_is_a_single_signer_cms_object
            ),
            1
        );
        let trailed = [one_signer().as_slice(), &[0x00, 0x01]].concat();
        assert!(single_signer_departure(&trailed).is_some_and(|why| why.contains("bytes after")));
        assert_eq!(
            faults(
                &signed_with(&trailed),
                signature_is_a_single_signer_cms_object
            ),
            1
        );
        assert_eq!(
            faults(&signed_with(&[]), signature_is_a_single_signer_cms_object),
            1
        );
    }

    /// The children of the one value `encoding` holds, each as its whole encoding.
    fn members_of(encoding: &[u8]) -> Vec<Vec<u8>> {
        let mut reader = pdf_signature::der::Reader::new(encoding).expect("small");
        let value = reader.next_value().expect("readable").expect("one value");
        let mut members = value.children().expect("constructed");
        let mut kept = Vec::new();
        while let Some(member) = members.next_value().expect("readable") {
            kept.push(member.encoding().to_vec());
        }
        kept
    }

    /// [`ONE_SIGNER`] with its one `SignerInfo`'s members — RFC 2315 section 9.2's version,
    /// `issuerAndSerialNumber`, `digestAlgorithm`, `authenticatedAttributes`, `digestEncryptionAlgorithm`
    /// and `encryptedDigest` — passed through `change`.
    fn signer_rebuilt(change: impl Fn(Vec<Vec<u8>>) -> Vec<Vec<u8>>) -> Vec<u8> {
        rebuilt(|members| {
            let last = members.len().saturating_sub(1);
            members
                .into_iter()
                .enumerate()
                .map(|(index, member)| {
                    if index != last {
                        return member;
                    }
                    let info = members_of(&member).concat();
                    tlv(0x31, &tlv(0x30, &change(members_of(&info)).concat()))
                })
                .collect()
        })
    }

    /// `members` with the one at `at` replaced by `with`.
    fn replaced(members: Vec<Vec<u8>>, at: usize, with: &[u8]) -> Vec<Vec<u8>> {
        members
            .into_iter()
            .enumerate()
            .map(|(index, member)| if index == at { with.to_vec() } else { member })
            .collect()
    }

    /// RFC 8017's `sha256WithRSAEncryption`, `1.2.840.113549.1.1.11`, with its NULL parameters.
    fn sha256_with_rsa() -> Vec<u8> {
        tlv(
            0x30,
            &[
                0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B, 0x05, 0x00,
            ],
        )
    }

    /// RFC 2315 section 14's `digestedData`, `{ pkcs-7 5 }`, as an encoded identifier.
    const DIGESTED_DATA: [u8; 11] = [
        0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x05,
    ];

    /// [`ONE_SIGNER`] as RFC 2315 writes it: its ECDSA signer's `digestEncryptionAlgorithm`
    /// replaced by PKCS #1's `sha256WithRSAEncryption`, which section 9.4's note 1 makes the
    /// digest-encryption the section describes. Nothing is verified by this row, so the octets
    /// of the signature are left as they are.
    fn rfc_2315_object() -> Vec<u8> {
        signer_rebuilt(|members| replaced(members, 4, &sha256_with_rsa()))
    }

    /// RFC 2315 sections 7, 9.1 and 9.2: version 1 throughout, an `issuerAndSerialNumber`, an X.509
    /// certificate, data signed detached with the content-type and message-digest attributes, and
    /// an RSA digest-encryption — the object the annex names — meets the row.
    #[test]
    fn an_rfc_2315_signed_data_object_meets_the_annex() {
        let object = rfc_2315_object();
        assert_eq!(departure_text(&object), None);
        assert_eq!(
            faults(&signed_with(&object), signature_object_conforms_to_pkcs7),
            0
        );
        let without_attributes = signer_rebuilt(|members| {
            let members = replaced(members, 4, &sha256_with_rsa());
            members
                .into_iter()
                .filter(|member| member.first() != Some(&0xA0))
                .collect()
        });
        assert_eq!(
            departure_text(&without_attributes),
            None,
            "section 9.2: authenticatedAttributes is optional when the content signed is data"
        );
    }

    /// RFC 2315 sections 6.4 and 9.4: the vector's own ECDSA signer encrypts no `DigestInfo`, so
    /// the RFC 5652 object `pdf_signature::cms` reads is not RFC 2315's.
    #[test]
    fn an_ecdsa_signer_is_not_a_digest_encryption() {
        let ecdsa = one_signer();
        assert!(pdf_signature::cms::signed_data(&ecdsa).is_ok());
        assert!(
            departure_text(&ecdsa).is_some_and(|why| why.contains("9.4") && why.contains("ECDSA"))
        );
        assert_eq!(
            faults(&signed_with(&ecdsa), signature_object_conforms_to_pkcs7),
            1
        );
    }

    /// ADR 7509: the ECDSA signer's departure is still reported and the row still fails, and the
    /// finding carries the ecosystem's tolerance — ISO 32000-2 Table 260's ECDSA row first.
    #[test]
    fn an_ecdsa_signer_fails_and_carries_its_tolerance() {
        let ecdsa = one_signer();
        let departure = pkcs7::pkcs7_departure(&ecdsa).expect("RFC 2315 section 9.4");
        assert_eq!(departure.tolerated, Some(crate::tolerance::ECDSA_SIGNER));
        let document = signed_with(&ecdsa);
        let mut findings = Findings::default();
        let exam = Examination::new(&document, Target::Two(Level::B));
        signature_object_conforms_to_pkcs7(&exam, &mut findings);
        assert!(!findings.met());
        assert_eq!(
            findings
                .kept()
                .first()
                .and_then(|finding| finding.tolerated),
            Some(crate::tolerance::ECDSA_SIGNER)
        );
        assert!(crate::tolerance::wholly_tolerated(
            findings.kept(),
            findings.seen()
        ));
    }

    /// ADR 7509: a value malformed past `digestEncryptionAlgorithm` is reported for the
    /// malformation, unannotated, rather than sheltered under the algorithm's tolerance.
    #[test]
    fn a_tolerated_algorithm_never_shelters_a_later_malformation() {
        let malformed = signer_rebuilt(|members| replaced(members, 5, &tlv(0x0C, b"text")));
        let departure = pkcs7::pkcs7_departure(&malformed).expect("section 9.2");
        assert!(
            departure
                .what
                .contains("encryptedDigest is not an OCTET STRING")
        );
        assert_eq!(departure.tolerated, None);
    }

    /// RFC 2315 section 9.1: `SignedData`'s version "shall be 1"; RFC 5652's 3, and PKCS #7
    /// version 1.4's 0, are not.
    #[test]
    fn a_signed_data_version_other_than_one_departs() {
        for (stated, says) in [(3, "states 3"), (0, "version 1.4")] {
            let changed = rebuilt(|members| {
                let members = replaced(members, 0, &tlv(0x02, &[stated]));
                let last = members.len().saturating_sub(1);
                replaced(members, last, &rfc_2315_signer_infos())
            });
            assert!(
                departure_text(&changed)
                    .is_some_and(|why| why.contains("section 9.1") && why.contains(says)),
                "version {stated}"
            );
        }
    }

    /// The `signerInfos` SET of [`rfc_2315_object`], for splicing into other variations.
    fn rfc_2315_signer_infos() -> Vec<u8> {
        signer_infos_of(&rfc_2315_object())
    }

    /// The last member of `object`'s `SignedData`, its `signerInfos` SET.
    fn signer_infos_of(object: &[u8]) -> Vec<u8> {
        let explicit = members_of(object).pop().expect("content [0]");
        let signed = members_of(&explicit).pop().expect("the SignedData");
        members_of(&signed).pop().expect("signerInfos")
    }

    /// RFC 2315 section 9.2: the signer named by RFC 5652's `subjectKeyIdentifier [0]`, and a
    /// `SignerInfo` version of 3, are choices the older object lacks.
    #[test]
    fn a_signer_named_by_key_identifier_or_versioned_three_departs() {
        let by_key = signer_rebuilt(|members| {
            let members = replaced(members, 4, &sha256_with_rsa());
            replaced(members, 1, &tlv(0x80, &[0x11; 20]))
        });
        assert!(
            departure_text(&by_key)
                .is_some_and(|why| why.contains("9.2") && why.contains("subjectKeyIdentifier"))
        );
        let three = signer_rebuilt(|members| {
            let members = replaced(members, 4, &sha256_with_rsa());
            replaced(members, 0, &tlv(0x02, &[3]))
        });
        assert!(
            departure_text(&three)
                .is_some_and(|why| why.contains("section 9.2") && why.contains("states 3"))
        );
    }

    /// RFC 2315 sections 6.5 and 6.1: an attribute certificate among the certificates, and RFC
    /// 5652's `other [1]` revocation information among the CRLs, are choices RFC 2315 lacks.
    #[test]
    fn certificate_and_revocation_choices_rfc_2315_lacks_depart() {
        let with_attribute_certificate = rebuilt(|members| {
            let last = members.len().saturating_sub(1);
            let members: Vec<Vec<u8>> = members
                .into_iter()
                .map(|member| {
                    if member.first() != Some(&0xA0) {
                        return member;
                    }
                    let mut entries = members_of(&member);
                    entries.push(tlv(0xA2, &tlv(0x30, &[])));
                    tlv(0xA0, &entries.concat())
                })
                .collect();
            replaced(members, last, &rfc_2315_signer_infos())
        });
        assert!(
            departure_text(&with_attribute_certificate)
                .is_some_and(|why| why.contains("6.5") && why.contains("attribute certificate"))
        );
        let with_other_revocation = rebuilt(|members| {
            let last = members.len().saturating_sub(1);
            let mut members = replaced(members, last, &rfc_2315_signer_infos());
            let other = tlv(0xA1, &[0x06, 0x01, 0x2A, 0x30, 0x00]);
            members.insert(last, tlv(0xA1, &other));
            members
        });
        assert!(
            departure_text(&with_other_revocation)
                .is_some_and(|why| why.contains("6.1") && why.contains("other [1]"))
        );
    }

    /// [`ONE_SIGNER`] with its `SignedData` version `stated`, `entry` added to its certificates
    /// (`[0]`) or as revocation information (`[1]`), and [`rfc_2315_signer_infos`]' RSA signer.
    fn with_entry(stated: u8, field: u8, entry: &[u8]) -> Vec<u8> {
        rebuilt(|members| {
            let last = members.len().saturating_sub(1);
            let mut members = replaced(members, 0, &tlv(0x02, &[stated]));
            members = replaced(members, last, &rfc_2315_signer_infos());
            if field == 0xA0 {
                members
                    .into_iter()
                    .map(|member| {
                        if member.first() != Some(&0xA0) {
                            return member;
                        }
                        let mut entries = members_of(&member);
                        entries.push(entry.to_vec());
                        tlv(0xA0, &entries.concat())
                    })
                    .collect()
            } else {
                members.insert(last, tlv(0xA1, entry));
                members
            }
        })
    }

    /// The tolerance [`pkcs7::pkcs7_departure`] reports, or `None` where it reports a departure
    /// without one; a value with no departure fails the test.
    fn tolerance_of(contents: &[u8]) -> Option<crate::tolerance::Tolerance> {
        pkcs7::pkcs7_departure(contents)
            .expect("the value departs from RFC 2315")
            .tolerated
    }

    /// ADR 7566: RFC 5652's additions to the certificates and the revocation information carry
    /// their tolerance where the `SignedData` states the version RFC 5652 section 5.1 assigns to
    /// them — 4 for a version 2 attribute certificate, 5 for an `other` format — and not under
    /// RFC 2315's version 1, which makes the value neither RFC's object. A version 1 attribute
    /// certificate, which RFC 5652 itself calls obsolete, carries none under either.
    #[test]
    fn an_rfc_5652_addition_is_tolerated_under_the_version_rfc_5652_assigns() {
        use crate::tolerance::{
            ATTRIBUTE_CERTIFICATE, OTHER_CERTIFICATE_FORMAT, OTHER_REVOCATION_INFORMATION,
        };
        let attribute = tlv(0xA2, &tlv(0x30, &[]));
        let other_certificate = tlv(0xA3, &[0x06, 0x01, 0x2A, 0x30, 0x00]);
        let other_revocation = tlv(0xA1, &[0x06, 0x01, 0x2A, 0x30, 0x00]);
        for (field, entry, assigned, tolerance) in [
            (0xA0, &attribute, 4, ATTRIBUTE_CERTIFICATE),
            (0xA0, &other_certificate, 5, OTHER_CERTIFICATE_FORMAT),
            (0xA1, &other_revocation, 5, OTHER_REVOCATION_INFORMATION),
        ] {
            assert_eq!(
                tolerance_of(&with_entry(assigned, field, entry)),
                Some(tolerance),
                "{tolerance:?} under version {assigned}"
            );
            let under_one = with_entry(1, field, entry);
            assert_eq!(tolerance_of(&under_one), None, "{tolerance:?} under 1");
            assert!(
                departure_text(&under_one).is_some_and(|why| why.contains("neither RFC's object")),
                "{tolerance:?} under 1"
            );
            let under_another = with_entry(3, field, entry);
            assert_eq!(tolerance_of(&under_another), None, "{tolerance:?} under 3");
        }
        let obsolete = tlv(0xA1, &tlv(0x30, &[]));
        assert_eq!(tolerance_of(&with_entry(3, 0xA0, &obsolete)), None);
        assert!(
            departure_text(&with_entry(3, 0xA0, &obsolete))
                .is_some_and(|why| why.contains("v1AttrCert") && why.contains("obsolete"))
        );
    }

    /// ADR 7566: a signer named by `subjectKeyIdentifier` under `SignerInfo` version 3, in a
    /// `SignedData` of version 3, is RFC 5652 section 5.3's form and carries its tolerance; the
    /// same signer in a version 1 `SignedData`, or under `SignerInfo` version 1, does not.
    #[test]
    fn a_signer_named_by_its_key_identifier_is_tolerated_in_rfc_5652s_form() {
        let by_key = |signer_version: u8, signed_version: u8| {
            rebuilt(|members| {
                let last = members.len().saturating_sub(1);
                let signers = members.get(last).cloned().expect("signerInfos");
                let info = members_of(&signers).concat();
                let signer = replaced(members_of(&info), 4, &sha256_with_rsa());
                let signer = replaced(signer, 1, &tlv(0x80, &[0x11; 20]));
                let signer = replaced(signer, 0, &tlv(0x02, &[signer_version]));
                let members = replaced(members, last, &tlv(0x31, &tlv(0x30, &signer.concat())));
                replaced(members, 0, &tlv(0x02, &[signed_version]))
            })
        };
        assert_eq!(
            tolerance_of(&by_key(3, 3)),
            Some(crate::tolerance::SUBJECT_KEY_IDENTIFIER)
        );
        assert_eq!(tolerance_of(&by_key(3, 1)), None);
        assert_eq!(tolerance_of(&by_key(1, 1)), None);
        assert_eq!(tolerance_of(&by_key(1, 3)), None);
    }

    /// ADR 7566: a `SignedData` version that is not the one RFC 5652 section 5.1 assigns carries
    /// no tolerance, and a tolerated addition never shelters a later malformation.
    #[test]
    fn a_tolerated_addition_never_shelters_another_departure() {
        let attribute = tlv(0xA2, &tlv(0x30, &[]));
        let malformed = rebuilt(|members| {
            let last = members.len().saturating_sub(1);
            let mut members = replaced(members, 0, &tlv(0x02, &[4]));
            members = members
                .into_iter()
                .map(|member| {
                    if member.first() != Some(&0xA0) {
                        return member;
                    }
                    let mut entries = members_of(&member);
                    entries.push(attribute.clone());
                    tlv(0xA0, &entries.concat())
                })
                .collect();
            let signers = members.get(last).cloned().expect("signerInfos");
            let info = members_of(&signers).concat();
            let signer = replaced(members_of(&info), 5, &tlv(0x0C, b"text"));
            replaced(members, last, &tlv(0x31, &tlv(0x30, &signer.concat())))
        });
        let departure = pkcs7::pkcs7_departure(&malformed).expect("section 9.2");
        assert!(
            departure.what.contains("encryptedDigest"),
            "{}",
            departure.what
        );
        assert_eq!(departure.tolerated, None);
        for stated in [3, 4, 5] {
            let bare = with_entry(stated, 0xA0, &tlv(0x30, &[]));
            assert_eq!(
                tolerance_of(&bare),
                None,
                "version {stated} over RFC 2315's contents"
            );
        }
    }

    /// RFC 2315 sections 7 and 8: content of type data is the OCTET STRING itself, and content of
    /// another section 14 type is its SEQUENCE — so RFC 5652's `eContent` OCTET STRING under
    /// `digestedData` is not RFC 2315's encoding.
    #[test]
    fn the_signed_content_is_its_type_s_own_value() {
        let inner = |kind: &[u8], content: &[u8]| {
            rebuilt(|members| {
                let last = members.len().saturating_sub(1);
                let members = replaced(members, last, &rfc_2315_signer_infos());
                replaced(
                    members,
                    2,
                    &tlv(0x30, &[kind, &tlv(0xA0, content)].concat()),
                )
            })
        };
        let data = [
            0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x01,
        ];
        assert_eq!(
            departure_text(&inner(&data, &tlv(0x04, b"twelve bytes"))),
            None,
            "section 8's Data is an OCTET STRING"
        );
        assert!(
            departure_text(&inner(&data, &tlv(0x0C, b"twelve bytes")))
                .is_some_and(|why| why.contains("section 8"))
        );
        assert!(
            departure_text(&inner(&DIGESTED_DATA, &tlv(0x04, b"twelve bytes")))
                .is_some_and(|why| why.contains("eContent"))
        );
    }

    /// RFC 2315 section 9.2: with content of a type other than data signed, the
    /// `authenticatedAttributes` must be present, and their content-type attribute must state that
    /// type.
    #[test]
    fn content_other_than_data_needs_its_authenticated_attributes() {
        let detached_digested = |signer: Vec<u8>| {
            rebuilt(move |members| {
                let last = members.len().saturating_sub(1);
                let members = replaced(members, last, &signer);
                replaced(members, 2, &tlv(0x30, &DIGESTED_DATA))
            })
        };
        let stated_data = detached_digested(rfc_2315_signer_infos());
        assert!(
            departure_text(&stated_data)
                .is_some_and(|why| why.contains("content-type attribute's value"))
        );
        let bare_infos = signer_infos_of(&signer_rebuilt(|members| {
            replaced(members, 4, &sha256_with_rsa())
                .into_iter()
                .filter(|member| member.first() != Some(&0xA0))
                .collect()
        }));
        assert!(
            departure_text(&detached_digested(bare_infos))
                .is_some_and(|why| why.contains("must be present"))
        );
    }

    /// RFC 2315 section 3: an Attribute holds "one or more attribute values", so an empty SET of
    /// values among the `authenticatedAttributes` departs.
    #[test]
    fn an_attribute_without_a_value_departs() {
        let empty = signer_rebuilt(|members| {
            let members = replaced(members, 4, &sha256_with_rsa());
            let attribute = tlv(
                0x30,
                &[
                    &[
                        0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x05,
                    ][..],
                    &tlv(0x31, &[]),
                ]
                .concat(),
            );
            replaced(members, 3, &tlv(0xA0, &attribute))
        });
        assert!(
            departure_text(&empty)
                .is_some_and(|why| why.contains("section 3") && why.contains("no value"))
        );
    }

    /// RFC 2315 section 7: a value that is not a `ContentInfo` of type `signedData` — a PKCS #1
    /// signature in an OCTET STRING — is no PKCS #7 signed-data object at all.
    #[test]
    fn a_value_that_is_no_content_info_departs() {
        let pkcs1 = tlv(0x04, &[0x5A; 256]);
        assert!(departure_text(&pkcs1).is_some_and(|why| why.contains("section 7")));
        assert_eq!(
            faults(&signed_with(&pkcs1), signature_object_conforms_to_pkcs7),
            1
        );
    }

    /// Appends one incremental update to a fixture of four objects, the way §7.5.6 writes one: an
    /// object, the update's own cross-reference section, a trailer restating the previous one's
    /// entries plus `/Prev`, and its own marker.
    fn append_an_update(bytes: &mut Vec<u8>) {
        let previous = bytes
            .windows(9)
            .rposition(|window| window == b"startxref")
            .expect("startxref");
        let previous: usize = std::str::from_utf8(&bytes[previous.saturating_add(10)..])
            .expect("ascii")
            .lines()
            .next()
            .expect("the offset line")
            .trim()
            .parse()
            .expect("an offset");
        let object_at = bytes.len();
        let update = format!(
            "5 0 obj\n<< /Later true >>\nendobj\nxref\n0 1\n0000000000 65535 f \n5 1\n{object_at:010} \
             00000 n \ntrailer\n<< /Size 6 /Root 1 0 R /Prev {previous} >>\nstartxref\n{}\n%%EOF\n",
            object_at.saturating_add("5 0 obj\n<< /Later true >>\nendobj\n".len())
        );
        bytes.extend_from_slice(update.as_bytes());
    }

    /// What one predicate found, as the sentences a report prints.
    fn findings_of(
        document: &Document,
        predicate: fn(&Examination<'_>, &mut Findings),
    ) -> Vec<String> {
        let mut findings = Findings::default();
        let exam = Examination::new(document, Target::Four(Flavour::Plain));
        predicate(&exam, &mut findings);
        findings
            .kept()
            .iter()
            .map(|finding| finding.what.clone())
            .collect()
    }

    /// The SHA-256 digest of `bytes`, by the function the reader under test computes with.
    fn sha256(bytes: &[u8]) -> Vec<u8> {
        pdf_signature::cms::Digest::Sha256.compute(&[bytes])
    }

    /// RFC 3161 section 2.4.2's `TimeStampToken` stating `imprint` as its SHA-256 message imprint,
    /// built from that grammar and RFC 5652's rather than taken from an authority.
    ///
    /// A `ContentInfo` wrapping a `SignedData` whose encapsulated content is a DER `TSTInfo`, with
    /// one signer stating no attributes, so that nothing binds the `TSTInfo` but the imprint the row
    /// compares. The signature value is eight zero octets and no signature: the row judges what
    /// §12.8.5.2 says a file holds, and the authority's signature is not among it.
    fn token(imprint: &[u8]) -> Vec<u8> {
        /// RFC 5652 section 5.1's `id-signedData`, 1.2.840.113549.1.7.2.
        const SIGNED_DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];
        /// RFC 5758's `ecdsa-with-SHA256`, 1.2.840.10045.4.3.2.
        const ECDSA_WITH_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];
        let sha256 = tlv(
            0x30,
            &[
                tlv(0x06, pdf_signature::cms::Digest::Sha256.oid()),
                tlv(0x05, &[]),
            ]
            .concat(),
        );
        // version v1, policy 1.2.3.4, messageImprint, serialNumber, genTime.
        let tst_info = tlv(
            0x30,
            &[
                tlv(0x02, &[1]),
                tlv(0x06, &[0x2A, 0x03, 0x04]),
                tlv(0x30, &[sha256.clone(), tlv(0x04, imprint)].concat()),
                tlv(0x02, &[1]),
                tlv(0x18, b"20261211120000Z"),
            ]
            .concat(),
        );
        let encapsulated = tlv(
            0x30,
            &[
                tlv(0x06, pdf_signature::cms::ID_CT_TST_INFO),
                tlv(0xA0, &tlv(0x04, &tst_info)),
            ]
            .concat(),
        );
        // version, issuerAndSerialNumber, digestAlgorithm, signatureAlgorithm, signature.
        let signer = tlv(
            0x30,
            &[
                tlv(0x02, &[1]),
                tlv(0x30, &[tlv(0x30, &[]), tlv(0x02, &[1])].concat()),
                sha256.clone(),
                tlv(0x30, &tlv(0x06, ECDSA_WITH_SHA256)),
                tlv(0x04, &[0; 8]),
            ]
            .concat(),
        );
        let signed_data = tlv(
            0x30,
            &[
                tlv(0x02, &[3]),
                tlv(0x31, &sha256),
                encapsulated,
                tlv(0x31, &signer),
            ]
            .concat(),
        );
        tlv(
            0x30,
            &[tlv(0x06, SIGNED_DATA), tlv(0xA0, &signed_data)].concat(),
        )
    }

    /// Hexadecimal characters reserved for a timestamp fixture's `/Contents`: room for [`token`],
    /// and for [`ONE_SIGNER`], which one test writes there in a token's place.
    const TOKEN_ROOM: usize = 2048;

    /// A file timestamped as ISO 32000-2 §12.8.5.2 says one is, less the authority: a form whose
    /// one signature field holds a `DocTimeStamp` dictionary, its `/ByteRange` everything but the
    /// `/Contents` string, delimiters included, and that string what `contents` makes of the bytes
    /// the range names.
    fn timestamped_file(contents: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let stamp = format!(
            "<< /Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161 \
             /ByteRange [0000000000 0000000000 0000000000 0000000000 0000000000 0000000000] \
             /Contents <{}> >>",
            "0".repeat(TOKEN_ROOM)
        );
        let mut bytes = file(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (Timestamp1) /V 4 0 R /Subtype /Widget >>",
            &stamp,
        ]);
        let open = bytes
            .windows(11)
            .position(|window| window == b"/Contents <")
            .expect("the /Contents string")
            .saturating_add(10);
        let after = open.saturating_add(TOKEN_ROOM).saturating_add(2);
        let range_at = range_of(&bytes);
        let tail = bytes.len().saturating_sub(after);
        write_range(&mut bytes, range_at, &[(0, open), (after, tail)]);
        let value = contents(&[&bytes[..open], &bytes[after..]].concat());
        let digits = value.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        });
        assert!(
            digits.len() <= TOKEN_ROOM,
            "the value fits the room left for it"
        );
        let first = open.saturating_add(1);
        bytes[first..first.saturating_add(digits.len())].copy_from_slice(digits.as_bytes());
        bytes
    }

    /// The offset of a fixture's `/ByteRange` array.
    fn range_of(bytes: &[u8]) -> usize {
        bytes
            .windows(11)
            .position(|window| window == b"/ByteRange ")
            .expect("the /ByteRange entry")
            .saturating_add(11)
    }

    /// ISO 32000-2 §12.8.5.2: a document timestamp whose range is the whole file but its token,
    /// and whose token's imprint is the digest of that range, follows the clause. So does one with
    /// a revision appended after its own, which is how §12.8.5.3's next timestamp arrives.
    #[test]
    fn a_document_timestamp_over_its_whole_revision_follows_the_base_standard() {
        let mut bytes = timestamped_file(|signed| token(&sha256(signed)));
        let document = Document::open(bytes.clone()).expect("a valid file");
        assert_eq!(
            findings_of(&document, timestamped_file_follows_the_base_standard),
            Vec::<String>::new()
        );
        append_an_update(&mut bytes);
        let updated = Document::open(bytes).expect("a valid updated file");
        assert_eq!(
            faults(&updated, timestamped_file_follows_the_base_standard),
            0
        );
    }

    /// ISO 32000-2 §12.8.5.2 with Table 255's `Contents` entry: a token whose imprint is the digest
    /// of other bytes was not made over this range, and a signed-data object over other content is
    /// no time-stamp token at all.
    #[test]
    fn a_token_not_made_over_the_range_departs_from_the_clause() {
        let other = timestamped_file(|signed| token(&sha256(&[signed, b"!"].concat())));
        let found = findings_of(
            &Document::open(other).expect("a valid file"),
            timestamped_file_follows_the_base_standard,
        );
        assert!(
            matches!(found.as_slice(), [one] if one.contains("message imprint")),
            "{found:?}"
        );
        let not_a_token = timestamped_file(|_| one_signer());
        let found = findings_of(
            &Document::open(not_a_token).expect("a valid file"),
            timestamped_file_follows_the_base_standard,
        );
        assert!(
            matches!(found.as_slice(), [one] if one.contains("not an RFC 3161 TimeStampToken")),
            "{found:?}"
        );
    }

    /// ISO 32000-2 §12.8.5.2: a range that stops short of the file at a point that ends no
    /// revision does not cover the entire file.
    #[test]
    fn a_range_short_of_its_revision_departs_from_the_clause() {
        let mut bytes = timestamped_file(|signed| token(&sha256(signed)));
        let at = range_of(&bytes);
        let pairs = pairs_of(&bytes, at);
        let [first, (resume, tail)] = pairs.as_slice() else {
            panic!("the fixture states two pairs");
        };
        write_range(&mut bytes, at, &[*first, (*resume, tail.saturating_sub(3))]);
        let document = Document::open(bytes).expect("a valid file");
        let value = document.resolve(&pdf_syntax::Object::Reference(ObjectId::new(4, 0)));
        let stamp = pdf_signature::signature::read(&document, value.as_dict().expect("the stamp"))
            .expect("a signature dictionary");
        let departures = range_departures(&stamp, document.bytes());
        assert!(
            matches!(departures.as_slice(), [one] if one.contains("stops 3 bytes before")),
            "{departures:?}"
        );
    }

    /// ISO 32000-2 §12.8.5.2 and §12.8.1: a document timestamp dictionary no signature field holds
    /// is one examining the signature fields does not find.
    #[test]
    fn a_document_timestamp_no_field_holds_departs_from_the_clause() {
        let orphan = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (Signature1) >>",
            "<< /Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161 >>",
        ]);
        assert_eq!(
            faults(&orphan, timestamped_file_follows_the_base_standard),
            1
        );
        assert_eq!(faults(&orphan, signatures_use_signature_fields), 0);
    }
}
