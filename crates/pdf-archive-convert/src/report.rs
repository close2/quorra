//! What one conversion did, as a report rather than a log.
//!
//! `doc/adr/0927`: the owner's four permissions to write something a producer did not all carry one
//! condition, that **what was written is reported**, named per document rather than inferable from
//! a diff. [`Conversion`] is that report — what conformed already, what was decided and under which
//! clause, what was refused and why, what was lost with authorisation, and what holding the
//! *output* to the target found — and it reaches a caller through [`super::Converted::conversion`]
//! whether or not a file was written.
//!
//! Nothing here changes a document or takes a decision. It words what the other three files did,
//! for a person and for `--json` alike.
use std::collections::BTreeSet;

use pdf_archive::{Judgement, MisusedProperty, Outcome, Target};

use pdf_signature::signature::SignerName;
use pdf_syntax::object::ObjectId;
use pdf_transform::json::Value;

use super::actions::RemovedAction;
use super::decision::Decision;
use super::fonts::{Fitting, RestatedFont, SubstitutedFont};
use super::prepare::{DestinationProfile, RemovedAnnotation, WrittenAppearance};
use super::signatures::SourceSignature;

mod records;

/// What the conversion decided about the signatures the source carries, and what they were.
///
/// `doc/pdf-a-conversion-limits.md` section 3.6's report, and a field of its own rather than a
/// row of [`Conversion::decided`] because it is not the answer to a requirement: a rewrite
/// invalidates every signature whatever requirement asked for it, so the question is put by the
/// conversion itself and is put whenever a non-conforming source carries one. The decision is
/// the same kind of answer a requirement gets — [`Decision::Authorised`],
/// [`Decision::Unauthorised`] or [`Decision::Refused`] — and stops the conversion the same way.
#[derive(Debug, Clone, PartialEq)]
pub struct SignatureDecision {
    /// What was decided: authorised, waiting for `--authorise signature-assertion`, or refused.
    pub decision: Decision,
    /// Each signature the source carries, named and verified over the source.
    ///
    /// Filled whatever the decision, so that a refused document's report still says what it
    /// carried — which is the half of section 3.6's report a person can act on.
    pub each: Vec<SourceSignature>,
    /// How many places the rewrite touched: each value removed, each permissions entry, the
    /// form's flag.
    pub changed: usize,
}

/// What one departure did to the conversion.
///
/// `doc/rfc/0007` section 4.7. A departure is named per requirement and carries a narrowing
/// predicate; whether it *applies* to a given document is a question about that document's
/// attachments, so a departure the caller named can either cover the file — the requirement is
/// tolerated and the output does not conform on purpose — or leave a file its predicate does not
/// admit in place, where the requirement stays refused as it would with no departure at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepartureOutcome {
    /// The predicate covered the document; the requirement is departed from.
    Applied {
        /// Whether the output still claims the target (`--claim-conformance`, `A59`).
        claimed: bool,
    },
    /// An embedded file the predicate does not admit; the requirement is not departed from.
    LeftInPlace {
        /// The offending file's name.
        file: String,
        /// The media type it stated, or `None` where it stated none.
        media_type: Option<String>,
    },
}

/// One departure the caller's configuration named, and what it did to this document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departed {
    /// The requirement identifier departed from.
    pub requirement: &'static str,
    /// Its clause, as cited for the target asked for.
    pub citation: String,
    /// The media types the departure admits.
    pub media_types: Vec<String>,
    /// The `/AFRelationship` values it admits, where it narrowed by relationship.
    pub relationships: Vec<String>,
    /// The operator's stated reason, copied verbatim.
    pub reason: String,
    /// What the departure did.
    pub outcome: DepartureOutcome,
}

/// The `xmpMM:History` parameters recording every applied departure, where any applied.
///
/// `doc/rfc/0007` section 4.7.3. `None` where nothing was departed from, so the packet gains no
/// entry. The string names the requirement, the predicate that narrowed the departure, and the
/// reason — everything a reader of the archive needs to know the file goes against the standard on
/// purpose and why.
#[must_use]
pub(super) fn departure_history(departures: &[Departed]) -> Option<String> {
    use std::fmt::Write as _;
    let mut applied = departures
        .iter()
        .filter(|departed| matches!(departed.outcome, DepartureOutcome::Applied { .. }))
        .peekable();
    applied.peek()?;
    let mut out = String::from(
        "this file departs from ISO 19005 on purpose, so it does not conform to the target: ",
    );
    for (index, departed) in applied.enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let _ = write!(out, "{} accepted for", departed.requirement);
        if departed.media_types.is_empty() {
            out.push_str(" attachments of any media type");
        } else {
            let _ = write!(out, " {} attachments", departed.media_types.join(", "));
        }
        let _ = write!(out, " ({})", departed.reason);
    }
    Some(out)
}

/// What became of one attempt to derive an artefact with an external program.
///
/// `doc/questions/A55` and `doc/rfc/0007` section 4.1: a tool can produce a result, decline one, or
/// fail — and a fourth outcome is this converter's own, where what came back is not what the tool
/// promised (section 4.2, *what comes back is not trusted*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivedOutcome {
    /// The tool produced what it promised, and the derived artefact is in the output.
    Attached,
    /// The tool exited with the declining status, which is *not this one* rather than a failure.
    Declined,
    /// The tool's declared media type is not what it returned, so nothing was used.
    NotWhatItPromised,
    /// The tool could not be run, ran and failed, overran its timeout or its output limit.
    Failed(String),
    /// The tool's PDF was not converted to the part the target admits, for the reason stated
    /// (`doc/rfc/0014` section 5's second stage, `doc/adr/2539`).
    NotConverted(String),
}

impl DerivedOutcome {
    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Attached => "attached",
            Self::Declined => "declined",
            Self::NotWhatItPromised => "not-what-it-promised",
            Self::Failed(_) => "failed",
            Self::NotConverted(_) => "not-converted",
        }
    }
}

/// One artefact a `derive` remedy made, and everything `doc/questions/A55` asks be said about it.
///
/// The answer's condition, in its own words: *the report says, per document, what was derived, from
/// what, and by which tool*. The digest and the resolved program path are `doc/rfc/0007` section
/// 4.4's, so a re-run can be **checked** even though it cannot be **guaranteed**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    /// The requirement the derivation answered.
    pub site: &'static str,
    /// The embedded file's own name, as the source states it.
    pub attachment: String,
    /// The media type the source stated for it, where it stated one.
    pub was: Option<String>,
    /// The `[tool.…]` block's name.
    pub tool: String,
    /// The program as it was declared and, once run, as the operating system resolved it.
    pub program: String,
    /// The media type the tool promised.
    pub expects: String,
    /// The SHA-256 of what came back, lower-case hexadecimal.
    pub digest: String,
    /// How many bytes came back.
    pub bytes: usize,
    /// What the tool wrote to standard error, bounded. Section 4.1: a tool's own explanation of
    /// why it declined is the most useful thing a report can carry.
    pub stderr: String,
    /// What became of it.
    pub outcome: DerivedOutcome,
    /// What this converter made of the tool's PDF before it reached the archive, where it did.
    pub converted: Option<ConvertedTo>,
}

/// A derived PDF as this converter converted it — `doc/rfc/0014` section 5's second stage.
///
/// The tool's bytes are what [`Derived::digest`] identifies; what the archive holds is this
/// converter's conversion of them, and a reader checking the claim needs both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedTo {
    /// The part it was converted to, as [`pdf_archive::Target`] names it.
    pub target: String,
    /// Where it went, as the configuration's `placement` word.
    pub placement: &'static str,
    /// How many bytes the converted file has.
    pub bytes: usize,
    /// The requirements the inner conversion decided, in its own order.
    pub decided: Vec<&'static str>,
    /// The losses the inner conversion took, in [`crate::Loss::ALL`]'s order: the
    /// outer plan's authorisations are the inner run's, so each is one the operator authorised,
    /// and the outer report names it (`doc/adr/3517`).
    pub lost: Vec<crate::Loss>,
}

/// One stream whose data an operator's tool fetched from outside the document.
///
/// `doc/adr/1209`. The rewrite makes the bytes indistinguishable from any other stream's, so the
/// report and the file's own `xmpMM:History` are the only places a reader of the archive can
/// learn that they came from outside it. Every field is what that reader needs to check the
/// claim: what the document said its data was, which object holds it, which program was run, and
/// `doc/rfc/0007` section 4.4's digest of what came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The requirement the fetch answered.
    pub site: &'static str,
    /// The file specification the document wrote, as a person reads it.
    pub names: String,
    /// The stream object, in the source's own numbering.
    pub object: String,
    /// The `[tool.…]` block's name.
    pub tool: String,
    /// The program as the operating system resolved it.
    pub program: String,
    /// How many bytes came back.
    pub bytes: usize,
    /// The SHA-256 of what came back, lower-case hexadecimal.
    pub digest: String,
    /// What the tool wrote to standard error, bounded.
    pub stderr: String,
    /// What became of it.
    pub outcome: DerivedOutcome,
}

impl Resolved {
    /// The row in the report's machine-readable form.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("site".to_owned(), Value::text(self.site.to_owned())),
            ("names".to_owned(), Value::text(self.names.clone())),
            ("object".to_owned(), Value::text(self.object.clone())),
            ("tool".to_owned(), Value::text(self.tool.clone())),
            ("program".to_owned(), Value::text(self.program.clone())),
            (
                "bytes".to_owned(),
                Value::Integer(i64::try_from(self.bytes).unwrap_or(i64::MAX)),
            ),
            ("digest".to_owned(), Value::text(self.digest.clone())),
            ("stderr".to_owned(), Value::text(self.stderr.clone())),
            (
                "outcome".to_owned(),
                Value::text(self.outcome.word().to_owned()),
            ),
        ])
    }
}

/// One piece of the document's own content a `preserve` remedy kept on an appended page.
///
/// **`doc/adr/1014` section 5's fourth bullet, which is the condition every step onto that line
/// carries**: *a page was appended, carrying this, from there, placed so*. The three are
/// [`Self::pages`], [`Self::subject`] and [`Self::placement`], and together they are what makes the
/// page's content checkable against the input — the property a page composed of the document's own
/// content has and a watermark has not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preserved {
    /// The requirement whose refusal the remedy answered.
    pub site: &'static str,
    /// What was preserved, named as the document names it.
    pub subject: String,
    /// The zero-based pages of the output it now sits on.
    pub pages: Vec<usize>,
    /// How it was placed, in one sentence — every choice in it argued in `doc/adr/1025` section 4.
    pub placement: &'static str,
    /// The typeface the appended page is set in, where anything on it is set at all.
    ///
    /// **`doc/questions/A47`'s condition**, which the appended page inherits along with the
    /// permission: a face this program ships rather than one the document carried is named, so a
    /// reader can see that the letters on the page are this program's shapes and the words are the
    /// document's.
    pub face: SetIn,
    /// Why an appearance went onto an appended page rather than back onto the producer's own.
    ///
    /// **`doc/adr/1123`, the two honest costs made legible.** `None` for content relocated onto
    /// the producer's page and for a text packet, which was never on a page to relocate onto.
    /// `Some(sentence)` names the refusal that made the appended page the answer — a producer whose
    /// `q`/`Q` do not balance, or a remaining annotation over where the marks would land — so the
    /// report says which of the two constructions each preserved thing got.
    pub declined: Option<&'static str>,
    /// Whether these marks stand outside the document's structure tree, as an artifact — the loss
    /// [`crate::Loss::TaggingOfPreservedMarks`], taken on each of [`Self::pages`].
    ///
    /// `true` only for an annotation's marks on an appended page of a tagged document
    /// (`doc/questions/A1011`, `doc/adr/3509`); a text packet on a tagged document's page is
    /// described in its structure tree, and an untagged document has no tree to stand outside.
    pub outside_the_tree: bool,
}

/// What an appended page's content is set in.
///
/// Three states rather than an `Option`, because the third is not the absence of the second:
/// a page carrying an annotation's normal appearance sets no text at all, so no face was chosen
/// for it and none could have been named. `doc/adr/1099`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetIn {
    /// Nothing on the page is text: it carries marks the producer already drew.
    NoText,
    /// A face the document itself embeds, which puts nothing on the page from outside the file.
    ///
    /// What this prefers, and `doc/adr/1014`'s rule read strictly.
    TheDocumentsOwnFace,
    /// A face this program ships, named — `doc/questions/A47`'s permission and its condition.
    AFaceThisProgramShips(String),
}

impl SetIn {
    /// The clause the report adds after the placement sentence.
    fn sentence(&self) -> String {
        match self {
            Self::NoText => String::new(),
            Self::TheDocumentsOwnFace => ", in a face this document itself embeds".to_owned(),
            Self::AFaceThisProgramShips(face) => format!(
                ", in a face this document does not carry: {face}, embedded for it \
                 (doc/questions/A47)"
            ),
        }
    }

    /// The face's name as JSON, which is `null` for either face this program did not embed.
    fn to_json(&self) -> Value {
        match self {
            Self::NoText | Self::TheDocumentsOwnFace => Value::Null,
            Self::AFaceThisProgramShips(face) => Value::text(face.clone()),
        }
    }
}

impl Preserved {
    /// One preserved thing as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.site)),
            ("subject".to_owned(), Value::text(self.subject.clone())),
            (
                "pages".to_owned(),
                Value::Array(self.pages.iter().copied().map(Value::count).collect()),
            ),
            ("placement".to_owned(), Value::text(self.placement)),
            ("face".to_owned(), self.face.to_json()),
            (
                "declined_relocation".to_owned(),
                self.declined.map_or(Value::Null, Value::text),
            ),
            (
                "losses".to_owned(),
                Value::Array(
                    self.outside_the_tree
                        .then(|| Value::text(crate::Loss::TaggingOfPreservedMarks.word()))
                        .into_iter()
                        .collect(),
                ),
            ),
            ("warns".to_owned(), Value::text(crate::PRESERVED_AS_A_PAGE)),
        ])
    }
}

/// One fact the operator stated that the document does not.
///
/// `doc/rfc/0007` section 5b.1's obligation: the report states the supplied value beside the
/// requirement it answered, because `supply` is the one remedy kind the converter cannot get wrong
/// and the person can.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuppliedFact {
    /// The requirement it answered.
    pub site: &'static str,
    /// What it is about — an embedded file's own name.
    pub subject: String,
    /// What the operator said it is.
    pub value: String,
}

/// The clause naming what a conversion inside this one lost, `", losing a, b"`, or nothing where it
/// lost nothing (`doc/adr/3517`): the rendered report's sentence and `xmpMM:History` alike, so the
/// two name one set.
pub(super) fn losing_clause(lost: &[crate::Loss]) -> String {
    if lost.is_empty() {
        return String::new();
    }
    let words: Vec<&str> = lost.iter().map(|loss| loss.word()).collect();
    format!(", losing {}", words.join(", "))
}

impl Derived {
    /// What became of the artefact, as the rendered report's sentence says it.
    fn became(&self) -> String {
        let row = self;
        match &row.outcome {
            DerivedOutcome::Attached => match &row.converted {
                Some(converted) => format!(
                    "became {} of {} byte(s), SHA-256 {}, converted here to {} \
                     ({} byte(s), {} requirement(s) decided{}) and placed by {}",
                    row.expects,
                    row.bytes,
                    row.digest,
                    converted.target,
                    converted.bytes,
                    converted.decided.len(),
                    losing_clause(&converted.lost),
                    converted.placement
                ),
                None => format!(
                    "became {} of {} byte(s), SHA-256 {}",
                    row.expects, row.bytes, row.digest
                ),
            },
            DerivedOutcome::Declined => {
                "was declined by the tool, so it is unchanged and the requirement \
                 stays refused"
                    .to_owned()
            }
            DerivedOutcome::NotWhatItPromised => format!(
                "was not converted: what came back is not the {} the tool promised, \
                 and doc/rfc/0007 section 4.2 does not trust it",
                row.expects
            ),
            DerivedOutcome::Failed(sentence) => format!("was not converted: {sentence}"),
            DerivedOutcome::NotConverted(sentence) => {
                format!("was derived but not taken into the archive: {sentence}")
            }
        }
    }

    /// One derived artefact as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.site)),
            (
                "attachment".to_owned(),
                Value::text(self.attachment.clone()),
            ),
            (
                "was".to_owned(),
                self.was.as_ref().map_or(Value::Null, Value::text),
            ),
            ("tool".to_owned(), Value::text(self.tool.clone())),
            ("program".to_owned(), Value::text(self.program.clone())),
            ("expects".to_owned(), Value::text(self.expects.clone())),
            ("digest".to_owned(), Value::text(self.digest.clone())),
            ("bytes".to_owned(), Value::count(self.bytes)),
            ("stderr".to_owned(), Value::text(self.stderr.clone())),
            ("outcome".to_owned(), Value::text(self.outcome.word())),
            (
                "converted".to_owned(),
                self.converted.as_ref().map_or(Value::Null, |converted| {
                    Value::Object(vec![
                        ("target".to_owned(), Value::text(converted.target.clone())),
                        ("placement".to_owned(), Value::text(converted.placement)),
                        ("bytes".to_owned(), Value::count(converted.bytes)),
                        (
                            "decided".to_owned(),
                            Value::Array(
                                converted
                                    .decided
                                    .iter()
                                    .map(|id| Value::text(*id))
                                    .collect(),
                            ),
                        ),
                        (
                            "losses".to_owned(),
                            Value::Array(
                                converted
                                    .lost
                                    .iter()
                                    .map(|loss| Value::text(loss.word()))
                                    .collect(),
                            ),
                        ),
                    ])
                }),
            ),
            ("warns".to_owned(), Value::text(crate::DERIVED_NOT_ORIGINAL)),
        ])
    }
}

impl SuppliedFact {
    /// One supplied fact as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.site)),
            ("subject".to_owned(), Value::text(self.subject.clone())),
            ("value".to_owned(), Value::text(self.value.clone())),
            (
                "warns".to_owned(),
                Value::text(crate::SUPPLIED_BY_THE_OPERATOR),
            ),
        ])
    }
}

/// What became of one embedded file an embedded-file requirement failed at.
///
/// **The configuration is per site and the outcome is per object** (`doc/pdf-a-mitigations.md`
/// section 14 point 10, `doc/adr/2536`): one row answers every attachment of a document, and one
/// attachment may be laid out as pages while the next is removed. So the report names each file
/// and its own answer rather than one verdict for the site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentOutcome {
    /// The requirement identifier whose row answered it.
    pub site: &'static str,
    /// The file specification, in the source's numbering.
    pub object: ObjectId,
    /// §7.11.3's `/UF`, else its `/F`, else the words for a specification naming none.
    pub name: String,
    /// What this conversion did with it.
    pub answer: AttachmentAnswer,
    /// Each file attachment annotation that named it, now a link to its first page or to nothing.
    ///
    /// §12.5.6.15's annotation stays on its page with the producer's appearance and names no file
    /// (`doc/adr/2537`); empty where no annotation on a kept page named the file.
    pub annotations: Vec<ObjectId>,
    /// The first page (zero-based) of the statement `append-statement` appended naming this
    /// file's removal, where the row's loss was stated (`doc/rfc/0014` section 4).
    pub stated_on: Option<usize>,
    /// What the conversion of a PDF laid out as pages lost, in [`crate::Loss::ALL`]'s
    /// order (`doc/adr/3517`). A PDF an embedded file holds, or one a tool derived from it, is
    /// converted by a run of its own under the outer plan's authorisations before its pages are
    /// imported; empty for a file laid out as text or drawn as an image, for a removed file, and
    /// for a conversion that lost nothing.
    pub lost: Vec<crate::Loss>,
}

/// The page `append-statement` appended, stating what the conversion removed.
///
/// `doc/rfc/0014` section 4 and `A706`: one statement per document, listing every object whose
/// loss the step took; each such object's [`AttachmentOutcome::stated_on`] points at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementPage {
    /// The requirements whose rows' steps it states, in the order it lists their objects: an
    /// embedded-file row first, then the halftone rows (`doc/adr/2562`).
    pub sites: Vec<&'static str>,
    /// The zero-based pages of the output it sits on.
    pub pages: Vec<usize>,
    /// How many entries it lists, of each kind.
    pub listed: Listed,
    /// The typeface it is set in.
    pub face: SetIn,
}

/// How many entries a statement page lists, by what each entry is.
///
/// The page lists objects removed, characters left off a packet's page, keys removed from the
/// document information dictionary, halftone entries removed or rewritten, and the records of the
/// font, run and recovery steps, so the report's sentence counts each kind by its own name rather
/// than calling every entry an object.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Listed {
    /// Embedded files and metadata streams removed.
    pub removed_objects: usize,
    /// Characters left off a packet's page (`doc/adr/2682`).
    pub omitted_characters: usize,
    /// Document information entries removed (`doc/adr/2681`).
    pub removed_keys: usize,
    /// Objects whose halftone entry was removed or rewritten.
    pub halftone_entries: usize,
    /// Pages photographed and faces embedded with a loss.
    pub font_records: usize,
    /// Runs the font step drew as shapes.
    pub run_records: usize,
    /// Type 3 glyph procedure widths written as their fonts' `/Widths` state them (`doc/adr/2917`).
    pub type3_width_records: usize,
    /// A recovered structure and the pages the file does not hold.
    pub recovery_records: usize,
    /// Annotations and attached files whose marks stand outside the structure tree (`doc/adr/3518`, ADR
    /// 11617).
    pub marks_records: usize,
    /// Requirements whose loss is stated by the places the source failed them at
    /// (`doc/adr/3995`).
    pub requirement_records: usize,
    /// Signatures the conversion removed, each with what it stated over the source (ADR 9134).
    pub signature_records: usize,
}

impl Listed {
    /// Every entry, whatever its kind.
    #[must_use]
    pub const fn total(&self) -> usize {
        self.removed_objects
            .saturating_add(self.omitted_characters)
            .saturating_add(self.removed_keys)
            .saturating_add(self.halftone_entries)
            .saturating_add(self.font_records)
            .saturating_add(self.run_records)
            .saturating_add(self.type3_width_records)
            .saturating_add(self.recovery_records)
            .saturating_add(self.marks_records)
            .saturating_add(self.requirement_records)
            .saturating_add(self.signature_records)
    }

    /// The two lists' entries together.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self {
            removed_objects: self.removed_objects.saturating_add(other.removed_objects),
            omitted_characters: self
                .omitted_characters
                .saturating_add(other.omitted_characters),
            removed_keys: self.removed_keys.saturating_add(other.removed_keys),
            halftone_entries: self.halftone_entries.saturating_add(other.halftone_entries),
            font_records: self.font_records.saturating_add(other.font_records),
            run_records: self.run_records.saturating_add(other.run_records),
            type3_width_records: self
                .type3_width_records
                .saturating_add(other.type3_width_records),
            recovery_records: self.recovery_records.saturating_add(other.recovery_records),
            marks_records: self.marks_records.saturating_add(other.marks_records),
            requirement_records: self
                .requirement_records
                .saturating_add(other.requirement_records),
            signature_records: self
                .signature_records
                .saturating_add(other.signature_records),
        }
    }

    /// Each kind with a count, as the words the report prints and its count.
    fn kinds(&self) -> [(&'static str, usize); 11] {
        [
            ("removed object(s)", self.removed_objects),
            ("omitted character(s)", self.omitted_characters),
            ("removed key(s)", self.removed_keys),
            (
                "halftone entr(ies) removed or rewritten",
                self.halftone_entries,
            ),
            ("font record(s)", self.font_records),
            ("run record(s)", self.run_records),
            ("Type 3 width record(s)", self.type3_width_records),
            ("recovery record(s)", self.recovery_records),
            (
                "annotation(s) or file(s) outside the structure tree",
                self.marks_records,
            ),
            ("requirement record(s)", self.requirement_records),
            ("signature record(s)", self.signature_records),
        ]
    }

    /// The kinds with a count, as "1 removed object(s), 2 omitted character(s)".
    #[must_use]
    pub fn words(&self) -> String {
        let said: Vec<String> = self
            .kinds()
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect();
        if said.is_empty() {
            "no entry".to_owned()
        } else {
            said.join(", ")
        }
    }
}

impl StatementPage {
    /// The page as one sentence, for the text report and `xmpMM:History`.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "{} is on page(s) {} of this document, listing {} under {}, in facts computed from the \
             source and this program's fixed labels{}",
            super::statement::SUBJECT,
            self.pages
                .iter()
                .map(|page| page.saturating_add(1).to_string())
                .collect::<Vec<_>>()
                .join(", "),
            self.listed.words(),
            self.sites.join(", "),
            match &self.face {
                SetIn::NoText => String::new(),
                SetIn::TheDocumentsOwnFace => ", in a face this document itself embeds".to_owned(),
                SetIn::AFaceThisProgramShips(face) =>
                    format!(", in {face}, a face this program embedded for it"),
            }
        )
    }

    /// The page as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(
            [
                (
                    "sites".to_owned(),
                    Value::Array(self.sites.iter().map(|site| Value::text(*site)).collect()),
                ),
                (
                    "pages".to_owned(),
                    Value::Array(
                        self.pages
                            .iter()
                            .map(|page| Value::count(page.saturating_add(1)))
                            .collect(),
                    ),
                ),
                ("entries".to_owned(), Value::count(self.listed.total())),
                (
                    "listed".to_owned(),
                    Value::Object(
                        self.listed
                            .kinds()
                            .into_iter()
                            .map(|(kind, count)| (kind.to_owned(), Value::count(count)))
                            .collect(),
                    ),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

/// A site whose row names `append-statement`, whose objects no statement lists, and which the
/// row's next step answered.
///
/// `doc/rfc/0014` section 3: a page that cannot be composed hands each object to the next step,
/// and the report names each object's step. The step that answered is the site's row in
/// [`Conversion::decided`]; this says why the statement before it did not, in the composition's
/// own sentence (`doc/adr/2591`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unstated {
    /// The requirement whose row named the step.
    pub site: &'static str,
    /// The step the objects were handed to.
    pub then: super::RemedyKind,
    /// Why no page lists them.
    pub because: &'static str,
}

impl Unstated {
    /// The site as one sentence, for the text report.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "{}: no page lists what append-statement would have stated, so its objects were \
             handed to {} \u{2014} {}",
            self.site,
            self.then.word(),
            self.because
        )
    }

    /// The site as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("site".to_owned(), Value::text(self.site)),
            ("then".to_owned(), Value::text(self.then.word())),
            ("because".to_owned(), Value::text(self.because)),
        ])
    }
}

/// A step of a site that did not answer this document, where a later one was then asked or the site
/// stopped there (ADR 9870).
///
/// The step that answered is the site's row in [`Conversion::decided`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tried {
    /// The requirement whose site named the step.
    pub site: &'static str,
    /// The step, where it is one the site names by its word; `None` where it is everything the
    /// site's row does before its picture, one decision whose sentence names what it asked.
    pub step: Option<&'static str>,
    /// Why it did not answer this document.
    pub because: String,
}

impl Tried {
    /// The step as one sentence, for the text report.
    #[must_use]
    pub fn sentence(&self) -> String {
        match self.step {
            Some(step) => format!("{}: {step} \u{2014} {}", self.site, self.because),
            None => format!(
                "{}: the page was kept as a picture because nothing before that step answered it \
                 \u{2014} {}",
                self.site, self.because
            ),
        }
    }

    /// The step as JSON.
    pub(super) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("site".to_owned(), Value::text(self.site)),
            (
                "step".to_owned(),
                self.step.map_or(Value::Null, Value::text),
            ),
            ("because".to_owned(), Value::text(&self.because)),
        ])
    }
}

/// The answers one embedded file can take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentAnswer {
    /// Its content laid out on pages appended to the document (zero-based), the file itself gone.
    ///
    /// The loss is `ATTACHMENT_AS_PAGES`: what a reader can read is kept, and the file as a
    /// file — its bytes to open, its name and type as metadata — is not.
    AppendedAsPages(Vec<usize>),
    /// Kept as an attached file, converted by this converter to the part named, which the target
    /// admits an attachment of (`doc/adr/11651`).
    ///
    /// The losses are its own conversion's, [`AttachmentOutcome::lost`].
    KeptConverted(String),
    /// Removed, with the sentence saying why no page carries it, or that the row discards it.
    ///
    /// The loss is `embedded-file`.
    Removed(String),
}

/// The loss word an attachment appended as pages takes (`doc/adr/2490`, `doc/adr/2536`).
pub(super) const ATTACHMENT_AS_PAGES: &str = "attachment-as-pages";

/// What a row that discards an embedded file states for each one it removes.
pub(super) const DISCARDED_BY_THE_ROW: &str = "the configuration discards an embedded file this target \
     does not admit";

impl AttachmentOutcome {
    /// The loss word this answer takes: none where the file is still a file.
    #[must_use]
    pub const fn loss(&self) -> Option<&'static str> {
        match self.answer {
            AttachmentAnswer::AppendedAsPages(_) => Some(ATTACHMENT_AS_PAGES),
            AttachmentAnswer::KeptConverted(_) => None,
            AttachmentAnswer::Removed(_) => Some("embedded-file"),
        }
    }

    /// One outcome as JSON.
    pub(super) fn to_json(&self) -> Value {
        let mut entries = vec![
            ("site".to_owned(), Value::text(self.site)),
            (
                "object".to_owned(),
                Value::text(format!("{} {}", self.object.number, self.object.generation)),
            ),
            ("name".to_owned(), Value::text(self.name.clone())),
        ];
        if let Some(loss) = self.loss() {
            entries.push(("loss".to_owned(), Value::text(loss)));
        }
        match &self.answer {
            AttachmentAnswer::AppendedAsPages(pages) => {
                entries.push(("answer".to_owned(), Value::text("appended-as-pages")));
                entries.push((
                    "pages".to_owned(),
                    Value::Array(
                        pages
                            .iter()
                            .map(|page| Value::count(page.saturating_add(1)))
                            .collect(),
                    ),
                ));
            }
            AttachmentAnswer::KeptConverted(target) => {
                entries.push(("answer".to_owned(), Value::text("kept-converted")));
                entries.push(("converted_to".to_owned(), Value::text(target.clone())));
            }
            AttachmentAnswer::Removed(because) => {
                entries.push(("answer".to_owned(), Value::text("removed")));
                entries.push(("because".to_owned(), Value::text(because.clone())));
            }
        }
        if let Some(page) = self.stated_on {
            entries.push(("stated-on".to_owned(), Value::count(page.saturating_add(1))));
        }
        if !self.lost.is_empty() {
            entries.push((
                "losses_of_its_conversion".to_owned(),
                Value::Array(
                    self.lost
                        .iter()
                        .map(|loss| Value::text(loss.word()))
                        .collect(),
                ),
            ));
        }
        if !self.annotations.is_empty() {
            entries.push((
                "annotations".to_owned(),
                Value::Array(
                    self.annotations
                        .iter()
                        .map(|at| Value::text(format!("{} {}", at.number, at.generation)))
                        .collect(),
                ),
            ));
        }
        Value::Object(entries.into_iter().collect())
    }

    /// One outcome as the clause of a sentence, for the text report and `xmpMM:History`.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut answer = self.answer_sentence();
        if let Some(page) = self.stated_on {
            answer = format!(
                "{answer}; its removal is stated on page {}",
                page.saturating_add(1)
            );
        }
        if self.annotations.is_empty() {
            return answer;
        }
        let objects = self
            .annotations
            .iter()
            .map(|at| format!("{} {}", at.number, at.generation))
            .collect::<Vec<_>>()
            .join(", ");
        let target = match &self.answer {
            AttachmentAnswer::AppendedAsPages(pages) => pages.first().map_or_else(
                || "to nothing".to_owned(),
                |page| format!("to page {}", page.saturating_add(1)),
            ),
            AttachmentAnswer::KeptConverted(_) | AttachmentAnswer::Removed(_) => {
                "to nothing".to_owned()
            }
        };
        format!(
            "{answer}; the file attachment annotation(s) {objects} that named it keep their \
             appearance as a link {target} and name no file"
        )
    }

    /// The answer alone, without the annotations that named the file.
    fn answer_sentence(&self) -> String {
        match &self.answer {
            AttachmentAnswer::AppendedAsPages(pages) => format!(
                "the embedded file {} (object {} {}) is laid out on page(s) {} of this document \
                 and is no longer a file ({}){}",
                self.name,
                self.object.number,
                self.object.generation,
                pages
                    .iter()
                    .map(|page| page.saturating_add(1).to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                ATTACHMENT_AS_PAGES,
                if self.lost.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; this converter converted it first{}",
                        losing_clause(&self.lost)
                    )
                }
            ),
            AttachmentAnswer::KeptConverted(target) => format!(
                "the PDF {} (object {} {}) stays an attached file, converted to {target} by this \
                 converter because this target does not admit it as it was{}",
                self.name,
                self.object.number,
                self.object.generation,
                if self.lost.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; its conversion took its own losses{}",
                        losing_clause(&self.lost)
                    )
                }
            ),
            AttachmentAnswer::Removed(because) => format!(
                "the embedded file {} (object {} {}) is removed (embedded-file): {because}",
                self.name, self.object.number, self.object.generation
            ),
        }
    }
}

/// The `xmpMM:History` entry one conversion's attachment outcomes take, or `None` for none.
#[must_use]
pub(super) fn attachments_history(outcomes: &[AttachmentOutcome]) -> Option<String> {
    (!outcomes.is_empty()).then(|| {
        outcomes
            .iter()
            .map(AttachmentOutcome::sentence)
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// One requirement the input failed, with what was decided and what was done about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Decided {
    /// The `pdf_archive` requirement identifier.
    pub requirement: &'static str,
    /// Its clause, as cited for the target that was asked for.
    pub citation: String,
    /// What it asks, in `pdf_archive`'s own words.
    pub asks: &'static str,
    /// How many places the input failed it, including any past the validator's own bound.
    pub places: usize,
    /// What the converter decided.
    pub decision: Decision,
    /// How many places the rewrite actually touched.
    ///
    /// Zero for a decision that performed none, and for a requirement the writer met by
    /// construction — there is no place to count when the whole file is the rewrite.
    pub changed: usize,
    /// The source's objects the rewrite was written in, by number.
    ///
    /// Several of the sentences a decision carries say the report names each one, and an entry
    /// that is gone or restated leaves nothing in the output to find it by (ADR 9594). Empty
    /// where the rewrite is the file's own shape or was written only in objects this conversion
    /// adds.
    pub objects: Vec<ObjectId>,
    /// The places the validator kept of the input's failure, by the source's numbers: what a window
    /// finds the pages by, of a requirement that stopped the conversion too. Empty for one only the
    /// second conversion met, whose numbers are another file's.
    pub at: Vec<pdf_archive::Where>,
    /// What the second conversion decided about this requirement, where one ran and did.
    ///
    /// Kept beside [`Self::decision`] rather than in its place: the two answer different places,
    /// and either may cost a loss the other does not (ADR 9595).
    pub again: Option<Again>,
    /// The notes the validator's verdict on the input carried for this requirement, said again
    /// beside the decision because the decision answers that verdict: a `CIDFont` whose
    /// supplement this conversion restated was judged under erratum #77's direction
    /// ([`pdf_archive::errata::SUPPLEMENT_DIRECTION`], ADR 3605).
    pub noted: Vec<pdf_archive::Note>,
    /// What this file makes the decision's loss cost, where the preparation read it off the file:
    /// the annotations `annotation-printing` writes Print into all marking nothing (ADR 4853).
    /// Said beside the loss, so whoever authorises it, or a profile's author, knows the cost.
    pub in_this_file: Option<&'static str>,
    /// The ecosystem's tolerance of the places the input failed, where the validator's finding
    /// carried one (ADRs 7509, 7789).
    ///
    /// Said beside the decision and never in place of it: the requirement is still failed, and
    /// the decision is the one a finding without a tolerance gets. `None` where no place carried
    /// one, which says no tolerance was argued and not that the departure is breakage.
    pub tolerated: Option<Tolerated>,
}

/// What a second conversion over this one's own output did about one requirement
/// ([`Conversion::settled`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    /// What it decided.
    pub decision: Decision,
    /// How many places its rewrite touched, which [`Decided::changed`] counts too.
    pub changed: usize,
    /// The objects it rewrote, numbered as the first conversion's output numbers them, which is
    /// the document it read.
    pub objects: Vec<ObjectId>,
}

/// One structure type a refused `logical-structure/role-map-terminates-at-a-standard-type` waits
/// on: a type the source's tree ends at that maps to no standard type, and that the operator's
/// `role-map` does not answer (ISO 19005-2 section 6.7.3.4, ADR 9367).
///
/// The refusal's sentence says what a `role-map` is; this says what it has to name, because
/// which types a producer wrote is in the file and nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmappedType {
    /// The type the element's chain ends at, as the file names it.
    pub name: String,
    /// How many elements end at it, over the places the validator kept.
    pub elements: usize,
    /// Whether it is a type only PDF 2.0 defines, which a part 2 file maps like any other
    /// because the clause names ISO 32000-1's list (ADR 5857).
    pub only_pdf_two: bool,
    /// The ISO 32000-1 section 14.8.4 standard types a `role-map` could name for it, in the order of
    /// that clause's tables: all of them, less the grouping types where [`Self::holds_content`].
    /// An offer the standard narrows, never a choice among them (ADR 9391).
    pub could_map_to: Vec<&'static str>,
    /// Whether an element ending at it holds a content item directly, which ISO 32000-1
    /// section 14.8.4.2 forbids a grouping element: why the grouping types are not offered.
    pub holds_content: bool,
    /// The standard type whose name has the same letters in other case, where one does: §7.3.5
    /// makes the two different names, so the file's is not that type until a `role-map` says so.
    pub same_letters: Option<&'static str>,
    /// The entry the `pdf-2.0-types` preset gives it, where it gives one; offered by name, since
    /// the preset answers only where the operator names it (`doc/questions/A2218`).
    pub preset_maps_to: Option<&'static str>,
}

impl UnmappedType {
    /// The line the rendered report gives it.
    #[must_use]
    pub fn sentence(&self) -> String {
        let plural = if self.elements == 1 { "" } else { "s" };
        let since = if self.only_pdf_two {
            ", a type only PDF 2.0 defines"
        } else {
            ""
        };
        format!("{}, at {} element{plural}{since}", self.name, self.elements)
    }

    /// The line under [`Self::sentence`] that says what a `role-map` could name for it.
    #[must_use]
    pub fn offer(&self) -> String {
        use std::fmt::Write as _;

        let mut offer = format!("could map to {}", self.could_map_to.join(" "));
        if self.holds_content {
            offer.push_str(
                "; no grouping type, since its elements hold content directly (ISO 32000-1 \
                 14.8.4.2)",
            );
        }
        if let Some(standard) = self.same_letters {
            // Writing into a `String` cannot fail.
            let _ = write!(offer, "; {standard} has the same letters in other case");
        }
        if let Some(standard) = self.preset_maps_to {
            // Writing into a `String` cannot fail.
            let _ = write!(offer, "; the pdf-2.0-types preset maps it to {standard}");
        }
        offer
    }

    /// The entry in the report's machine-readable form.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("type".to_owned(), Value::text(self.name.clone())),
            ("elements".to_owned(), Value::count(self.elements)),
            ("only_pdf_2_0".to_owned(), Value::Bool(self.only_pdf_two)),
            (
                "could_map_to".to_owned(),
                Value::Array(
                    self.could_map_to
                        .iter()
                        .map(|name| Value::text(*name))
                        .collect(),
                ),
            ),
            ("holds_content".to_owned(), Value::Bool(self.holds_content)),
            (
                "same_letters_as".to_owned(),
                self.same_letters.map_or(Value::Null, Value::text),
            ),
            (
                "preset_maps_to".to_owned(),
                self.preset_maps_to.map_or(Value::Null, Value::text),
            ),
        ])
    }
}

/// What the validator said the rest of the PDF world tolerates of one failed requirement, carried
/// across to the decision that answers it (ADR 7789).
///
/// **Evidence about the ecosystem, never a reading of the standard**
/// ([`pdf_archive::tolerance`]): a conversion answers a tolerated finding exactly as it answers
/// any other, because ISO 19005 states a `shall` and no tolerance is an erratum
/// (`doc/questions/A2355`, amended). What this adds is the fact a person deciding on the loss
/// needs: that what the decision costs is spent on a departure other readers, standards or
/// validators accept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tolerated {
    /// Whether every place the requirement failed carries a tolerance and the validator kept
    /// every place ([`pdf_archive::Judgement::tolerated`]).
    pub wholly: bool,
    /// How many of the kept places carry one.
    pub places: usize,
    /// Each distinct tolerance, in the order the validator found it, with its evidence as the
    /// validator gives it.
    pub each: Vec<pdf_archive::Tolerance>,
}

impl Tolerated {
    /// What `judgement` says the ecosystem tolerates, or `None` where no place carries a
    /// tolerance.
    #[must_use]
    pub fn of(judgement: &Judgement) -> Option<Self> {
        let Outcome::Failed { places, .. } = &judgement.outcome else {
            return None;
        };
        let mut each: Vec<pdf_archive::Tolerance> = Vec::new();
        let mut counted = 0_usize;
        for tolerance in places.iter().filter_map(|finding| finding.tolerated) {
            counted = counted.saturating_add(1);
            if !each.contains(&tolerance) {
                each.push(tolerance);
            }
        }
        (counted > 0).then(|| Self {
            wholly: judgement.tolerated(),
            places: counted,
            each,
        })
    }

    /// One requirement's tolerances over two passes, as [`Decided`]'s places are summed over
    /// them: wholly tolerated only where both passes were.
    #[must_use]
    pub fn fold(first: Option<Self>, second: Option<Self>) -> Option<Self> {
        match (first, second) {
            (Some(mut held), Some(row)) => {
                held.wholly = held.wholly && row.wholly;
                held.places = held.places.saturating_add(row.places);
                for tolerance in row.each {
                    if !held.each.contains(&tolerance) {
                        held.each.push(tolerance);
                    }
                }
                Some(held)
            }
            (Some(mut only), None) | (None, Some(mut only)) => {
                // The other pass failed the requirement at places none of which was tolerated.
                only.wholly = false;
                Some(only)
            }
            (None, None) => None,
        }
    }

    /// The tolerance as JSON: what it is, how much of the failure it covers, and each with its
    /// evidence in the validator's report's own shape (`pdf_archive::json`).
    fn to_json(&self) -> Value {
        let each = self
            .each
            .iter()
            .map(|tolerance| {
                let evidence = tolerance
                    .evidence
                    .iter()
                    .map(|evidence| {
                        Value::Object(vec![
                            ("kind".to_owned(), Value::text(evidence.kind())),
                            ("says".to_owned(), Value::text(evidence.says())),
                        ])
                    })
                    .collect();
                Value::Object(vec![
                    ("tolerated".to_owned(), Value::text(tolerance.tolerated)),
                    ("argued_in".to_owned(), Value::text(tolerance.argued_in)),
                    ("evidence".to_owned(), Value::Array(evidence)),
                ])
            })
            .collect();
        Value::Object(vec![
            (
                "is".to_owned(),
                Value::text(pdf_archive::json::TOLERANCE_IS),
            ),
            ("wholly".to_owned(), Value::Bool(self.wholly)),
            ("places".to_owned(), Value::count(self.places)),
            (
                "answered_because".to_owned(),
                Value::text(ANSWERED_ALL_THE_SAME),
            ),
            ("each".to_owned(), Value::Array(each)),
        ])
    }

    /// The tolerance under its decision, as a person reads it.
    fn render(&self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = writeln!(
            out,
            "      tolerated elsewhere at {} place(s){} ({}): {ANSWERED_ALL_THE_SAME}",
            self.places,
            if self.wholly { ", every place" } else { "" },
            pdf_archive::json::TOLERANCE_IS,
        );
        for tolerance in &self.each {
            let _ = writeln!(
                out,
                "        {} ({}):",
                tolerance.tolerated, tolerance.argued_in
            );
            for evidence in tolerance.evidence {
                let _ = writeln!(out, "          {}", evidence.says());
            }
        }
    }
}

/// Why a conversion answers a tolerated finding as it answers any other (ADR 7789).
const ANSWERED_ALL_THE_SAME: &str = "the requirement is still failed as ISO 19005 states it, so \
     the decision above answers it as it answers any other";

/// One requirement the validator did not check, carried into the conversion's report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotChecked {
    /// The requirement identifier.
    pub requirement: &'static str,
    /// Its clause.
    pub citation: String,
    /// Why it was not checked, in the validator's own words.
    ///
    /// **Never shortened and never softened.** `doc/questions/A20`: the reason *is* the report,
    /// and a conversion that trimmed it would be making its own verdict look better than the
    /// evidence for it.
    pub because: &'static str,
}

/// What holding the *output* to the target found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achieved {
    /// Whether every requirement the validator checks was met by the output.
    pub conforms: bool,
    /// Every requirement the output still fails, by identifier.
    pub still_failing: Vec<&'static str>,
    /// Every requirement the *input* met and the output does not.
    ///
    /// A regression is what stops the file being written at all: a conversion that broke a
    /// requirement its source satisfied has not converted the document, it has damaged it.
    pub regressions: Vec<&'static str>,
    /// How many requirements the validator checked, of those that bind the target and are
    /// about a file at all.
    pub checked: usize,
    /// The objects this conversion wrote that the verdict above did not judge, by unchecked row.
    ///
    /// The verdict licenses the file, and four of its rows judge nothing (`pdf_archive::unjudged`);
    /// these are the conversion's own writings under them — a font program, an ICC profile, an
    /// XMP packet — so a reader sees by name what the licence did not cover (review 2320's L11,
    /// `doc/adr/5677`). Not a failure, and it does not move `conforms`.
    pub unjudged_writings: Vec<UnjudgedWriting>,
    /// Where the reading of the output stopped at one of the reader's own bounds, so that the
    /// verdict is over a reading that was not whole ([`pdf_archive::Report::cuts`]). Not a
    /// failure, and it does not move `conforms`.
    pub cuts: Vec<pdf_syntax::Cut>,
    /// Where the output was refused, the source's streams it still held whose data no filter
    /// decodes (ISO 32000-2 §7.4), in the source's numbering: what a conversion that keeps pages as
    /// pictures then chooses the pages by (ADR 11609). Empty for an output that stands.
    pub undecodable: BTreeSet<ObjectId>,
}

/// One unchecked row's objects that this conversion wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnjudgedWriting {
    /// The row's identifier.
    pub requirement: &'static str,
    /// The written objects, in the output's numbering.
    pub objects: Vec<ObjectId>,
    /// Whether the output held more objects under the row than the validator names, so that the
    /// list is not every writing.
    pub cut_short: bool,
}

/// What one conversion did, per document.
///
/// The report `doc/adr/0927` makes the condition of the owner's four permissions, and section 7 of
/// `doc/pdf-a-conversion-limits.md` the promise it keeps: what conformed already, what was
/// changed and under which clause, what was refused and why, what was lost with authorisation
/// — and the list of requirements the verdict is a verdict *over*.
// `Eq` is deliberately absent: `removed_boundaries` carries the rectangles a reader computed
// for a page boundary before and after its entry went, which are §7.9.5 real numbers, and a
// type holding one has no reflexive equality to claim (`doc/adr/1210`).
#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    /// Which source.
    pub source: usize,
    /// The target asked for.
    pub target: Target,
    /// The profile whose rows answered this conversion's refusals, by the name it states.
    ///
    /// `None` where the run named no configuration, or one that states no `[profile] name`.
    /// **Set by the face that read the configuration and not by the conversion**, because the
    /// plan carries what a configuration *contributes* and not where it came from: the command
    /// line knows which `--profile` or `--config` it read, and a window knows which profile a
    /// person chose (ADR 1954). The rendered report leaves it to that face, which says it once
    /// above the per-site lines; the JSON report carries it so that a pipeline can read it.
    pub configuration: Option<String>,
    /// The first target of the request, where this conversion is the one a refusal sent the
    /// document on to (ADR 2498).
    ///
    /// `None` for a request that named one target or whose first target wrote the file. **Set by
    /// the face that ran both conversions**, as [`Conversion::configuration`] is: a plan names one
    /// target, so `apply` cannot know a conversion before this one refused.
    pub fallback: Option<super::Fallback>,
    /// Every requirement the input already met, by identifier.
    pub conformed: Vec<&'static str>,
    /// Every requirement the input failed, with the decision taken about it.
    pub decided: Vec<Decided>,
    /// Every requirement the validator did not check.
    pub not_checked: Vec<NotChecked>,
    /// Where the reading of the source stopped at one of the reader's own bounds: what lies past
    /// one was judged by no requirement, so no decision here is about it
    /// ([`pdf_archive::Report::cuts`]).
    pub cuts: Vec<pdf_syntax::Cut>,
    /// What the output was found to be, where one was written.
    ///
    /// `None` means no file was written: some decision refused, and [`Conversion::decided`]
    /// says which.
    pub achieved: Option<Achieved>,
    /// The destination profile the output intent this conversion added names.
    ///
    /// `None` where no output intent was added. `doc/questions/A18` makes this half of the
    /// report the condition on the permission: a conversion that adds an output intent has
    /// changed what every device colour in the file means to a conforming reader, and a user is
    /// entitled to be told which profile decided that and whose profile it is.
    ///
    /// **Named for either of the two rewrites that use it**: the output intent states it as its
    /// destination profile, and the `/DefaultCMYK` states the same object as the alternate space
    /// its tint transform's result is interpreted in.
    pub profile: Option<DestinationProfile>,
    /// What this conversion wrote into the document's own `xmpMM:History`, where it wrote
    /// anything.
    ///
    /// `doc/questions/A48`'s second condition, and the reason it is a field rather than a line of
    /// prose: the permission to write a `/DefaultCMYK` is conditional on the clause being named
    /// in the file's own provenance, so a report that could not say whether the entry was written
    /// could not say whether the permission had been honoured. `doc/adr/0927` has the argument.
    pub recorded: Option<String>,
    /// Every metadata property this conversion removed, with the value that was there.
    ///
    /// `doc/pdf-a-conversion-limits.md` section 3.9's condition on the loss, and the reason it is
    /// a list rather than a count: a property that is gone leaves nothing in the output to notice,
    /// so the report is the only place a user can read what the file used to say — and it names
    /// the namespace as well as the property, because two schemas may spell a local name the same
    /// way. With those three a user can put the property back by hand, or go back to the source
    /// and correct it there.
    pub removed: Vec<MisusedProperty>,
    /// Every metadata property this conversion restated rather than removed, with the value the
    /// producer wrote and why its schema did not admit it as written: an unordered array of one
    /// item (ADR 4610) or a date's difference from UTC in the other format (ADR 4717). Nothing is
    /// lost, and the list is what lets a reader see the spelling the producer chose.
    pub restated_properties: Vec<MisusedProperty>,
    /// What a source stating PDF 2.0 holds past ISO 32000-1, where the target is PDF/A-2: each
    /// construct `pdf_archive::version_survey` found, with how many places hold it and whether it
    /// was kept or stopped the conversion (`doc/adr/4718`, `doc/adr/4774`).
    ///
    /// A list rather than a sentence because the refusal it explains is one per construct: a user
    /// told only that the file "states PDF 2.0" cannot tell a file that needs PDF/A-4 from one a
    /// single edit would bring to PDF/A-2. Empty for every other source and target.
    pub past_iso_32000_1: Vec<String>,
    /// Every metadata stream whose packet this conversion replaced with one of its own.
    ///
    /// The same obligation the list above carries, for the same reason: a packet this tree
    /// cannot read is replaced rather than edited (`doc/adr/1245`), so everything the producer
    /// recorded in it stops being metadata and nothing in the output says it was ever there.
    /// The report names the stream, whether it was the one the catalog states, and what the
    /// producer's packet broke — and where the configuration answered the site with `preserve`,
    /// `preserved` beside this says which appended pages the original bytes went onto.
    pub replaced_packets: Vec<super::prepare::ReplacedPacket>,
    /// Every `/Lang` this conversion restated, with the value the producer wrote there.
    ///
    /// ISO 19005-2 section 6.7.4, and the same obligation: the producer's malformed tag is gone
    /// from the output, and a reader who wants to know what it said reads it here
    /// (`doc/adr/2066`).
    pub restated_languages: Vec<super::languages::RestatedLanguage>,
    /// Every extension schema this conversion described in a container of its own writing.
    ///
    /// ISO 19005-2 section 6.6.2.3.2's container states three fields no file holds, so a
    /// container written here is partly this converter's statement rather than the producer's -
    /// and an archive's owner is entitled to see which schemas that happened to
    /// (`doc/adr/1245`).
    pub described_schemas: Vec<super::prepare::DescribedSchema>,
    /// Every structure field this conversion described in its value type.
    ///
    /// ISO 19005-2 section 6.6.2.3.3's Table 6 requires a description no file states for a field
    /// its producer left out, so the description written is this converter's statement, for the
    /// list above's reason (`doc/adr/2050`).
    pub described_fields: Vec<super::prepare::DescribedField>,
    /// Every document information dictionary entry this conversion moved, dropped or kept.
    ///
    /// ISO 19005-4 section 6.1.3, and the same obligation the lists above carry: a reader's
    /// File → Properties panel reads from somewhere else afterwards, and an entry §14.3.4 left
    /// the packet's own value standing for is one whose dictionary value is gone from the file
    /// (`doc/adr/1269`).
    pub moved_information: Vec<super::prepare::MovedEntry>,
    /// Every file this conversion kept as an attachment rather than losing.
    ///
    /// `doc/rfc/0007` section 4.6.1's other `preserve` mechanism: the bytes are in the archive
    /// under a §7.9.6 name nothing else in the document states, so the report is where an
    /// archivist reads what was kept and where to look for it (`doc/adr/1270`).
    pub attached: Vec<super::AttachedFile>,
    /// Every file the document already held that this conversion filed in the name tree, because
    /// the annotation that named it was removed (`doc/adr/2067` section 4).
    pub kept_attachments: Vec<super::KeptAttachment>,
    /// Every annotation appearance this conversion constructed.
    ///
    /// `doc/questions/A21`'s condition on the permission, in the answer's own words: report every
    /// appearance written, so the difference between the producer's file and ours is visible in
    /// the report rather than only in the bytes.
    pub appearances: Vec<WrittenAppearance>,
    /// Every field whose widget this conversion could not give an appearance, by name.
    ///
    /// The other half of the same condition, at ISO 19005's `/NeedAppearances` site: §12.7.3's
    /// Table 224 makes an absent flag the claim that appearance streams have been provided for
    /// every visible widget, so a conversion that could not build one refuses to make the claim —
    /// and what a person needs told is *which field*. Named by field rather than by widget
    /// because §12.7.4.1 lets one field spread over two of them.
    pub unconstructed: Vec<String>,
    /// Every structure type a refused `logical-structure/role-map-terminates-at-a-standard-type`
    /// waits on, by name: what the operator's `role-map` would have to state (ADR 9367).
    pub unmapped_types: Vec<UnmappedType>,
    /// Every embedded file this conversion took out of the document, by name.
    ///
    /// ISO 19005-2 section 6.8's loss, named the way `doc/pdf-a-conversion-limits.md` section 3.2
    /// asks a removal to be named: an attachment that is gone leaves nothing in the output to
    /// notice, so the report says which file it was. The name is §7.11.3's `/UF`, or its `/F`.
    pub removed_files: Vec<String>,
    /// Every named resource entry no content stream names that this conversion took out, because
    /// ISO 19005 section 6.2.2's exemption withdrew a finding at what it reached (ADR 3410): the
    /// resource name and the object it was written in.
    pub removed_unreferenced_resources: Vec<String>,
    /// Every ICC profile whose data its own filter refuses and whose colour spaces this conversion
    /// wrote as the space they were drawn in, by object, with that space (ADR 11649).
    pub undecodable_profiles: Vec<String>,
    /// What became of each embedded file an embedded-file requirement failed at, one entry per
    /// file (`doc/adr/2536`).
    pub attachments: Vec<AttachmentOutcome>,
    /// What was done with transfer functions carried in the colours of the marks they decided, and the
    /// functions (ADR 11618).
    pub carried_transfers: Option<String>,
    /// Where the data of an XFA form that went is kept (ADR 11619).
    pub form_data: Option<String>,
    /// What is said of a document that is a folder of files (ISO 32000-2 §12.3.5): how many it holds, what
    /// became of them, and what the folder said of each that left it (ADR 11617).
    pub collection: Option<String>,
    /// Every annotation this conversion removed for its subtype.
    ///
    /// `doc/pdf-a-conversion-limits.md` section 3.2's condition on the loss, in its own words:
    /// *remove the annotation and report it*, and *where the removed annotation had a normal
    /// appearance the page loses that mark, and the report says which page*. So each row names the
    /// page, the subtype and whether it drew anything — and where `remedy = "preserve"` answered
    /// the site, [`Self::preserved`] says which appended page the marks went to instead.
    pub removed_annotations: Vec<RemovedAnnotation>,
    /// Every stream whose data this file keeps outside itself, with what its `/F` names.
    ///
    /// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 forbid the keys that put a
    /// stream's data elsewhere, and nothing in the document supplies what they point at — so this
    /// list is what a caller has to resolve before the conversion can embed anything, and what it
    /// resolved goes back in [`super::ArchivePlan::external_data`]. **The same shape as a tool
    /// request** (`doc/questions/A54`): a pass says what it needs, the caller performs the act,
    /// and the next pass is a pure function of what came back. Empty for every document whose
    /// streams keep their own bytes (`doc/adr/1199`).
    pub external_data: Vec<super::ExternalStream>,
    /// Every action, and every action-holding entry, this conversion removed.
    ///
    /// `doc/pdf-a-conversion-limits.md` section 3.3's condition on the loss it classes *Ask*: an
    /// action that is gone leaves nothing in the output to notice, so each row names the
    /// dictionary it was written in, the entry it was reached through and what it was. Empty for
    /// every conversion whose target admitted what the document held (`doc/adr/1175`).
    pub removed_actions: Vec<RemovedAction>,
    /// Every out-of-range page boundary entry this conversion removed.
    ///
    /// ISO 19005-2 section 6.1.13's limit, answered by ISO 32000-2 §7.7.3.3's Table 31 and
    /// §14.11.2.1's defaults. Each row names the page, the entry, and the rectangle a conforming
    /// reader computed for that boundary before and after — which is what says whether the
    /// removal cost anything, since §14.11.2.1 had already made an over-sized box its
    /// intersection with the media box. Empty for every conversion whose pages met the limit
    /// (`doc/adr/1210`).
    pub removed_boundaries: Vec<super::RemovedBoundary>,
    /// Every page that failed ISO 19005-2 section 6.1.13's limit at its media box and was
    /// restated in larger units: ISO 32000-2 §7.7.3.3's `/UserUnit` multiplied by the factor,
    /// every box divided by it, the content bracketed by the matching `cm`. Each row names the
    /// page, the factor, the unit before and after and each box before and after; nothing a
    /// reader shows moves, measured in inches (`doc/adr/2888`). A media box with a side of no
    /// length is a row at factor 1, its boxes written as this viewer drew the page
    /// (`doc/adr/3142`).
    pub restated_pages: Vec<super::RestatedPage>,
    /// Every `/ActualText` entry holding a Private Use character this conversion removed, the
    /// loss `actual-text-private-use`: each by its object and the value it held, every character
    /// as `U+XXXX`. Empty for every conversion whose entries held none (`doc/adr/2889`).
    pub removed_actual_texts: Vec<super::RemovedActualText>,
    /// Every run a content stream held that ISO 32000-2 §7.3.3 spells as no number and this
    /// conversion wrote as the number this reader draws, the loss `content-as-drawn`: each by its
    /// pages, its content stream, its bytes and the number. Empty for every conversion whose
    /// content streams named no such run (`doc/adr/2638`).
    pub runs_written_as_drawn: Vec<super::WrittenRun>,
    /// Every Type 3 glyph procedure's `d0` or `d1` width written as its font's `/Widths` states
    /// it, the loss `type3-width-as-drawn`: each by its font, its glyph, the procedure written (the
    /// producer's, or the copy made for a font reaching it at another width), the operand the
    /// producer wrote and the width. Empty for every conversion whose procedures agreed with their
    /// fonts (`doc/adr/2907`).
    pub restated_type3_widths: Vec<super::RestatedType3Width>,
    /// Every stream whose filter no reader of the standard decodes, written as this reader drew
    /// it, absent, the loss `undecodable-stream`: each by its object, its role, the filters it
    /// states and its length. Empty for every conversion whose streams named no such filter
    /// (`doc/adr/2689`).
    pub undecodable_streams: Vec<super::UndecodableStream>,
    /// Every stream whose `ASCIIHexDecode` or `ASCII85Decode` data stopped before its
    /// end-of-data marker, written as the bytes this reader decoded, the loss
    /// `ascii-data-as-decoded`: each by its object, the stage cut and its length. Empty for every
    /// conversion whose ASCII data ended at its marker (`doc/adr/3462`).
    pub ascii_data_restated: Vec<super::AsciiDataRestated>,
    /// Every stream whose data a stage decoded only in part, written as the bytes this reader
    /// decoded, the loss `damaged-data-as-decoded`: each by its object, the stage that reported
    /// the damage, what it reported and its length. Empty for every conversion whose streams
    /// decoded whole (ADR 3522).
    pub damaged_data_restated: Vec<super::DamagedDataRestated>,
    /// Each text string written without the bytes its encoding defines no character for, as one
    /// sentence (ADR 11584).
    pub text_strings_restated: Vec<String>,
    /// The names, strings and numbers written within ISO 19005-2 section 6.1.13's bounds, a line for each
    /// name and for each kind of the others, with the places (ADR 10628).
    pub within_the_limits: Vec<String>,
    /// The inks defined more than one way, a line for each with the names its definitions were given
    /// (ADR 10630).
    pub inks_renamed: Vec<String>,
    /// Every damaged font program removed because no page shows text with its font, the loss
    /// `unshown-damaged-program`: each by its object, its fonts, the stage that reported the damage
    /// and how many bytes it handed over. Empty for every conversion that removed none (ADR 9815).
    pub unshown_programs_removed: Vec<super::UnshownProgramRemoved>,
    /// Every graphics state or halftone whose transfer function other than the identity this
    /// conversion removed, with what the function said (`doc/adr/1964`, `doc/adr/2007`).
    ///
    /// ISO 19005-2 section 6.2.5 and ISO 19005-4 section 6.2.5, answered by
    /// [`super::Loss::TransferFunction`]: ISO 32000-2 §10.5's function is drawn, so the colours it
    /// adjusted move, and each row's statement is the one the output's own `xmpMM:History` keeps.
    /// Empty for every conversion whose `/TR` entries were all `Identity` (`doc/adr/1964`).
    pub removed_transfer_functions: Vec<super::RemovedTransferFunction>,
    /// The pages those functions reached, drawn with them and without them before they went, where
    /// a configured row's `evidence` asks for it (`doc/adr/9817`).
    ///
    /// `when-it-changes` leaves out a page no pixel of which moved. A page that was not drawn both
    /// ways is here with the reason under either word. Empty where no row asks and where no page
    /// reaches one.
    pub pages_drawn_twice: Vec<super::PageDrawnTwice>,
    /// Every font map this conversion restated as this reader read it, one line per entry: the
    /// font, the entry, and what was written or dropped there (`doc/adr/3570`, `doc/adr/3804`).
    ///
    /// ISO 19005-2 and ISO 19005-4 section 5.1, answered by [`super::Loss::FontMapsAsRead`]: what
    /// the producer wrote at those places is gone from the output, and a reader with a convention
    /// of its own may have read it, so the report is where it is still named. A `/ToUnicode` map
    /// written again without the map it was based on, because this reader did not read that one, is
    /// named here too (`doc/adr/10224`). Empty for every conversion that restated none.
    pub restated_font_maps: Vec<String>,
    /// Every annotation this conversion kept on its page and showed, rather than removing it.
    ///
    /// ISO 19005-2 section 6.3.2's other future, reached by `preserve` at the flag site: the page
    /// now carries a mark its producer kept off the screen or off paper, and each row names the
    /// flags it had and the flags it has (`doc/adr/1285`).
    pub shown_annotations: Vec<super::ShownAnnotation>,
    /// Every reference `XObject` whose `Ref` entry this conversion removed, keeping its proxy.
    ///
    /// ISO 19005-2 section 6.2.9.2, answered with `preserve`: what goes is a pointer to a page of
    /// another file, and nothing in the output says it was there, so each row names the file and
    /// the page (`doc/adr/1285`).
    pub proxied_references: Vec<super::ProxiedReference>,
    /// Every JPEG 2000 image this conversion transcoded to `FlateDecode`, or to JPEG 2000 again
    /// where a component is deeper than sixteen bits (`doc/adr/2484`).
    ///
    /// ISO 19005-2 section 6.2.8.3, answered with `preserve` where the image states its own
    /// colour space: the samples are this program's decoder's output from here on and the stream
    /// grows, so each row names the image, its depths and its size under both filters
    /// (`doc/adr/1400`).
    pub transcoded_images: Vec<super::TranscodedImage>,
    /// Every `CMap` this conversion embedded from Adobe's published programs.
    ///
    /// ISO 19005-2 section 6.2.11.3.3, answered with `preserve`: the mapping is the one the name
    /// meant, and the bytes are Adobe's under the licence their own header carries, so the report
    /// names which font now holds which program (`doc/adr/1286`).
    pub embedded_cmaps: Vec<super::EmbeddedCMap>,
    /// Every font this conversion embedded a face for, with what was asked for and what was used.
    ///
    /// `doc/pdf-a-conversion-limits.md` section 4.9's condition, in its own words: report per
    /// font, naming the face requested, the face used and which of the two metric routes was
    /// taken. `doc/questions/A47` makes substitution the default, and this list is what keeps
    /// that default honest — a reader of the output can see which of its typefaces are the
    /// producer's and which are this program's.
    pub substituted: Vec<SubstitutedFont>,
    /// The fonts whose `/ToUnicode` map holds U+FFFD for codes no character was found for, or at part
    /// 4 leaves out codes this reader read a character for ([`crate::Loss::UnknownCharacter`]).
    pub unknown_characters: Vec<crate::UnknownCharacters>,
    /// The envelope written in place of an archive, where the document could not be opened: this
    /// report is then the envelope's, and the document needs a person.
    pub enveloped: Option<crate::Enveloped>,
    /// The line of the list of passwords whose password opened the document, from 1, where a list
    /// was given and one of it did (`doc/questions/A2797`). The number and no more: no field of this
    /// report holds a password.
    pub opened_by_line: Option<usize>,
    /// Every page this conversion replaced by a photograph of itself, because it showed an
    /// `Adobe-Identity` font whose codes no reader can name (`doc/questions/A570`, `doc/adr/2394`),
    /// or, where the profile authorised `page-as-image`, a font no route could carry or a fault
    /// of its content stream the target refuses (`doc/questions/A694`, `doc/adr/2516`).
    ///
    /// The loss `text-as-image` per page, named where it was incurred: which page, at which
    /// resolution, which fonts the window drew blank on it, and for the wider gate the text the
    /// page held.
    pub photographed: Vec<super::PhotographedPage>,
    /// Every embedded font program whose stated advances this conversion restated.
    ///
    /// Section 4.9's second metric route, listed for the same reason: nothing on the page moved,
    /// and all the same the bytes of somebody's font program are not the bytes they were.
    pub restated: Vec<RestatedFont>,
    /// The signatures the source carries and what was decided about them.
    ///
    /// `None` where the source carries none, or where it was copied rather than rewritten and
    /// so keeps every one it has.
    pub signatures: Option<SignatureDecision>,
    /// The departures the caller's configuration named, and what each did.
    ///
    /// `doc/rfc/0007` section 4.7. Empty for every conversion that departs from nothing, which is
    /// every conversion until an operator names one and it covers the document. A departure makes
    /// the output *not* conform on purpose, so the report says so in those words — the whole of
    /// what keeps a departed file from passing as a conforming one it is not.
    pub departures: Vec<Departed>,
    /// Every artefact a `derive` remedy made, with the tool that made it.
    ///
    /// **`doc/questions/A55`'s condition on the whole mode.** Empty for every conversion that
    /// derives nothing, which is every conversion until an operator's configuration names both a
    /// site and a tool. Where it is not empty the report says, in the answer's own words, that
    /// *this is derived, not original* — and the same sentence goes into the file's `xmpMM:History`,
    /// so the archive carries the fact rather than relying on a report nobody kept.
    pub derived: Vec<Derived>,
    /// Every stream whose data an operator's tool fetched from outside the document.
    ///
    /// `doc/adr/1209`. Empty for every conversion whose configuration names no fetching tool,
    /// which is every conversion until an operator's file does. The rewrite leaves the fetched
    /// bytes indistinguishable from any other stream's, so this list and the file's own
    /// `xmpMM:History` are where the archive says they came from outside it.
    pub resolved: Vec<Resolved>,
    /// Every fact the operator's configuration stated that the document does not.
    ///
    /// `doc/rfc/0007` section 5b.1. Empty until a configuration supplies one.
    pub supplied: Vec<SuppliedFact>,
    /// Everything a `preserve` remedy kept on a page appended to the document.
    ///
    /// **`doc/adr/1014`'s condition on the permission.** Empty for every conversion that appends
    /// nothing, which is every conversion until an operator's configuration names a `preserve`
    /// remedy whose site this document failed. Where it is not empty the report names the page and
    /// what it carries, and the same is recorded in the file's own `xmpMM:History`.
    pub preserved: Vec<Preserved>,
    /// The page `append-statement` appended, where a row's loss was stated (`doc/rfc/0014`
    /// section 4); `None` for every other conversion.
    pub statement: Option<StatementPage>,
    /// Every site whose `append-statement` composed no page and handed its objects on.
    ///
    /// Empty for every conversion whose statement listed what each such row took, and for every
    /// conversion no row of which names the step.
    pub unstated: Vec<Unstated>,
    /// Every step of a site that was tried before the one that answered it, or that stopped the
    /// site, each with why it did not answer this document (ADR 9870).
    ///
    /// Empty where the first step a site names answered it, which is nearly every conversion.
    pub tried: Vec<Tried>,
    /// The requirements kept as pictures without being decided once more beside the others'.
    ///
    /// A row whose fault went with another row's pictures needs none of its own, which one more
    /// decision each finds out; past a bound on those decisions a row keeps its pictures and is
    /// named here. Empty for nearly every conversion.
    pub pictures_not_weighed: Vec<&'static str>,
    /// How many times the document was decided before its file was written, over everything it was
    /// tried as: with its pictures, with fewer of them, with its fonts redrawn (ADR 9983).
    pub decisions: usize,
    /// How many pictures of pages were drawn for it, over all those decisions: one for each page,
    /// unless the pictures together passed what one file is let hold (ADR 10059).
    pub drawings: usize,
    /// What the source's encryption asserted about its reader, where the source carried one.
    ///
    /// **`doc/pdf-a-mitigations.md` section 2's `preserve` beside the `discard`**, and
    /// `doc/adr/1187`'s condition on the loss: no conforming output can be encrypted, so none can
    /// enforce ISO 32000-2 §7.6.4.2's Table 22 flags — what the producer claimed about printing,
    /// extraction and modification would otherwise leave the archive without a trace. `None` for a
    /// source that carried no `/Encrypt`, which is nearly every document.
    pub protection: Option<crate::SourceProtection>,
    /// The page tree this viewer recovered and the output now states, where the source stated
    /// none this program writes.
    ///
    /// The loss [`Loss::RecoveredStructure`](super::Loss::RecoveredStructure) in the report's
    /// own terms: how many pages, how the viewer found them, how the catalog was written, and the
    /// sentence that declined the source. `None` for a source whose structure was written as it
    /// stood, which is nearly every document (`doc/adr/2502`).
    pub recovered_structure: Option<crate::RecoveredStructure>,
    /// The document written as a new file of one picture a page, because nothing that keeps more made a
    /// file: the loss [`Loss::DocumentAsImages`](super::Loss::DocumentAsImages) in the report's own
    /// terms, with each page in [`Self::photographed`] (ADR 11577). `None` for nearly every document.
    pub document_as_pictures: Option<crate::DocumentAsPictures>,
    /// The fonts the archive holds with programs built from the outlines this viewer drew, the
    /// loss [`Loss::ProgramRedrawn`](super::Loss::ProgramRedrawn) in the report's own terms, and
    /// those that needed it and could not be. Empty for nearly every document (ADR 9901).
    pub redrawn: crate::Redrawing,
    /// The CMYK profile this program ships, where the conversion wrote it as the file's
    /// `/DefaultCMYK` because the operator named no press: the loss
    /// [`Loss::PressAssumed`](super::Loss::PressAssumed) in the report's own terms.
    ///
    /// `None` for every conversion that wrote no such default, which is nearly every conversion
    /// (`doc/adr/2518`).
    pub press_assumed: Option<DestinationProfile>,
    /// Each destination profile this reader drew through that the archive's output intent, or a
    /// page's own, may not name, and what became of it: the page's default colour space, or
    /// replaced at the loss `destination-profile-replaced`. `None` for every conversion that
    /// rejected none (ADR 9816, ADR 10510).
    pub rejected_destination: Option<String>,
    /// The rewrites the file's own `xmpMM:History` does not name because its XMP packet takes no
    /// entry, each of which this report and the file's bytes alone state. Empty for every
    /// conversion whose packet took its entries, which is nearly every conversion (ADR 9818).
    pub absent_from_the_history: BTreeSet<super::Rewrite>,
    /// The requirements a second conversion over this one's own output answered.
    ///
    /// An appearance this conversion constructs is content no pass over the source saw, so the
    /// first output can fail a requirement the source met (a font it names that nothing embeds,
    /// a device colour no default licenses), and so can a face substituted for an unembedded font
    /// or an object the source's check never reached, whether the source met that requirement or
    /// failed it elsewhere; the output is then converted once more as a source of its own, and the
    /// requirements that second conversion decided are named here (`doc/adr/2534`,
    /// `doc/adr/2795`, `doc/adr/2803`). Empty for every conversion whose first output stood.
    pub settled: Vec<&'static str>,
}

impl Conversion {
    /// The report on a conversion of `source` to `target` that has done nothing yet.
    pub(super) fn over(source: usize, target: Target) -> Self {
        Self {
            source,
            target,
            configuration: None,
            fallback: None,
            conformed: Vec::new(),
            decided: Vec::new(),
            not_checked: Vec::new(),
            cuts: Vec::new(),
            achieved: None,
            profile: None,
            recorded: None,
            removed: Vec::new(),
            restated_properties: Vec::new(),
            past_iso_32000_1: Vec::new(),
            replaced_packets: Vec::new(),
            restated_languages: Vec::new(),
            described_schemas: Vec::new(),
            described_fields: Vec::new(),
            moved_information: Vec::new(),
            attached: Vec::new(),
            kept_attachments: Vec::new(),
            appearances: Vec::new(),
            unconstructed: Vec::new(),
            unmapped_types: Vec::new(),
            removed_files: Vec::new(),
            removed_unreferenced_resources: Vec::new(),
            undecodable_profiles: Vec::new(),
            attachments: Vec::new(),
            collection: None,
            carried_transfers: None,
            form_data: None,
            removed_annotations: Vec::new(),
            external_data: Vec::new(),
            removed_actions: Vec::new(),
            removed_boundaries: Vec::new(),
            restated_pages: Vec::new(),
            removed_actual_texts: Vec::new(),
            runs_written_as_drawn: Vec::new(),
            restated_type3_widths: Vec::new(),
            undecodable_streams: Vec::new(),
            ascii_data_restated: Vec::new(),
            damaged_data_restated: Vec::new(),
            text_strings_restated: Vec::new(),
            within_the_limits: Vec::new(),
            inks_renamed: Vec::new(),
            unshown_programs_removed: Vec::new(),
            removed_transfer_functions: Vec::new(),
            pages_drawn_twice: Vec::new(),
            restated_font_maps: Vec::new(),
            shown_annotations: Vec::new(),
            proxied_references: Vec::new(),
            transcoded_images: Vec::new(),
            embedded_cmaps: Vec::new(),
            substituted: Vec::new(),
            unknown_characters: Vec::new(),
            enveloped: None,
            opened_by_line: None,
            photographed: Vec::new(),
            restated: Vec::new(),
            signatures: None,
            departures: Vec::new(),
            derived: Vec::new(),
            resolved: Vec::new(),
            supplied: Vec::new(),
            preserved: Vec::new(),
            statement: None,
            unstated: Vec::new(),
            tried: Vec::new(),
            pictures_not_weighed: Vec::new(),
            decisions: 0,
            drawings: 0,
            protection: None,
            recovered_structure: None,
            document_as_pictures: None,
            redrawn: crate::Redrawing::default(),
            press_assumed: None,
            rejected_destination: None,
            absent_from_the_history: BTreeSet::new(),
            settled: Vec::new(),
        }
    }

    /// Whether every decision lets the conversion proceed.
    #[must_use]
    pub fn proceeds(&self) -> bool {
        self.decided
            .iter()
            .all(|decided| decided.decision.proceeds())
            && self
                .signatures
                .as_ref()
                .is_none_or(|signed| signed.decision.proceeds())
    }

    /// Every loss this conversion took, once each, in [`crate::Loss::ALL`]'s order.
    ///
    /// What a conversion inside this one took is carried out of it by this set (`doc/adr/3517`):
    /// a PDF an embedded file holds, drawn as pages, and a PDF a tool returned are each converted
    /// by a run of their own, and the outer report and `xmpMM:History` name what that run lost.
    /// The set is the union of every authorised decision's losses and of the losses rows record
    /// beside their decision — a substituted face's, a photographed page's, marks standing outside
    /// the structure tree, a recovered structure and the pages it does not hold, and an assumed
    /// press — so a loss named in either place is named here. The signatures' decision is one of
    /// them, since no row of a PDF/A-4 target asks its question, and so is every loss a
    /// conversion inside this one took of a file whose pages or bytes this archive holds.
    #[must_use]
    pub fn losses(&self) -> crate::Losses {
        use crate::{Loss, Losses};
        let mut losses = self
            .decided
            .iter()
            .flat_map(|decided| {
                std::iter::once(&decided.decision)
                    .chain(decided.again.as_ref().map(|again| &again.decision))
            })
            .filter_map(|decision| match decision {
                Decision::Authorised { losses, .. } => Some(*losses),
                _ => None,
            })
            .flat_map(Losses::iter)
            .chain(self.substituted.iter().flat_map(|font| font.losses.iter()))
            .chain(
                self.photographed
                    .iter()
                    .flat_map(crate::PhotographedPage::losses),
            )
            .fold(Losses::default(), Losses::with);
        if self.preserved.iter().any(|row| row.outside_the_tree) {
            losses = losses.with(Loss::TaggingOfPreservedMarks);
        }
        if let Some(recovered) = &self.recovered_structure {
            losses = losses.with(Loss::RecoveredStructure);
            if recovered.not_held.is_some() {
                losses = losses.with(Loss::PageNotHeld);
            }
        }
        if let Some(pictured) = &self.document_as_pictures {
            losses = losses.with(Loss::DocumentAsImages);
            if pictured.not_held.is_some() {
                losses = losses.with(Loss::PageNotHeld);
            }
        }
        if !self.redrawn.fonts.is_empty() {
            losses = self
                .redrawn
                .fonts
                .iter()
                .flat_map(|font| font.readings.iter())
                .fold(losses.with(Loss::ProgramRedrawn), Losses::with);
        }
        if self.press_assumed.is_some() {
            losses = losses.with(Loss::PressAssumed);
        }
        if let Some(SignatureDecision {
            decision: Decision::Authorised { losses: taken, .. },
            ..
        }) = &self.signatures
        {
            losses = taken.iter().fold(losses, Losses::with);
        }
        let inner = self
            .attachments
            .iter()
            .map(|file| &file.lost)
            .chain(
                self.derived
                    .iter()
                    .filter_map(|made| made.converted.as_ref())
                    .map(|converted| &converted.lost),
            )
            .flatten();
        inner.copied().fold(losses, Losses::with)
    }

    /// The report as RFC 0002 section 4.5's JSON.
    #[expect(
        clippy::too_many_lines,
        reason = "one entry per field of the report, in the order the rendered form states them. \
                  The entries that need a shape of their own are functions; what is left is a \
                  flat list, and splitting a flat list into two would put a reader of the schema \
                  in two places to read one object"
    )]
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("source".to_owned(), Value::count(self.source)),
            ("target".to_owned(), Value::text(self.target.to_string())),
            (
                "profile".to_owned(),
                self.configuration
                    .as_ref()
                    .map_or(Value::Null, |name| Value::text(name.clone())),
            ),
            (
                "refused_first".to_owned(),
                self.fallback
                    .as_ref()
                    .map_or(Value::Null, super::Fallback::to_json),
            ),
            (
                "conformed".to_owned(),
                Value::Array(self.conformed.iter().map(|id| Value::text(*id)).collect()),
            ),
            (
                "decided".to_owned(),
                Value::Array(self.decided.iter().map(Decided::to_json).collect()),
            ),
            (
                "not_checked".to_owned(),
                Value::Array(self.not_checked.iter().map(NotChecked::to_json).collect()),
            ),
            ("cuts".to_owned(), cuts_json(&self.cuts)),
            (
                "achieved".to_owned(),
                self.achieved
                    .as_ref()
                    .map_or(Value::Null, Achieved::to_json),
            ),
            (
                "icc_profile".to_owned(),
                self.profile
                    .as_ref()
                    .map_or(Value::Null, DestinationProfile::to_json),
            ),
            (
                "recorded_in_xmp_history".to_owned(),
                self.recorded
                    .as_ref()
                    .map_or(Value::Null, |action| Value::text(action.clone())),
            ),
            (
                "removed_metadata_properties".to_owned(),
                Value::Array(self.removed.iter().map(removed_to_json).collect()),
            ),
            (
                "restated_metadata_properties".to_owned(),
                Value::Array(
                    self.restated_properties
                        .iter()
                        .map(removed_to_json)
                        .collect(),
                ),
            ),
            (
                "past_iso_32000_1".to_owned(),
                Value::Array(
                    self.past_iso_32000_1
                        .iter()
                        .map(|line| Value::text(line.clone()))
                        .collect(),
                ),
            ),
            (
                "removed_annotations".to_owned(),
                Value::Array(
                    self.removed_annotations
                        .iter()
                        .map(RemovedAnnotation::to_json)
                        .collect(),
                ),
            ),
            (
                "external_stream_data".to_owned(),
                Value::Array(self.external_data.iter().map(external_to_json).collect()),
            ),
            (
                "removed_actions".to_owned(),
                Value::Array(
                    self.removed_actions
                        .iter()
                        .map(RemovedAction::to_json)
                        .collect(),
                ),
            ),
            (
                "resolved_external_data".to_owned(),
                Value::Array(self.resolved.iter().map(Resolved::to_json).collect()),
            ),
            (
                "removed_page_boundaries".to_owned(),
                Value::Array(
                    self.removed_boundaries
                        .iter()
                        .map(boundary_to_json)
                        .collect(),
                ),
            ),
            (
                "pages_restated_in_larger_units".to_owned(),
                Value::Array(
                    self.restated_pages
                        .iter()
                        .map(restated_page_to_json)
                        .collect(),
                ),
            ),
            (
                "removed_actual_texts".to_owned(),
                Value::Array(
                    self.removed_actual_texts
                        .iter()
                        .map(|removed| {
                            Value::Object(vec![
                                (
                                    "object".to_owned(),
                                    Value::Integer(i64::from(removed.object)),
                                ),
                                (
                                    "generation".to_owned(),
                                    Value::Integer(i64::from(removed.generation)),
                                ),
                                ("value".to_owned(), Value::text(removed.value.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "runs_written_as_drawn".to_owned(),
                Value::Array(self.runs_written_as_drawn.iter().map(run_to_json).collect()),
            ),
            (
                "restated_type3_widths".to_owned(),
                Value::Array(
                    self.restated_type3_widths
                        .iter()
                        .map(type3_width_to_json)
                        .collect(),
                ),
            ),
            (
                "undecodable_streams".to_owned(),
                Value::Array(
                    self.undecodable_streams
                        .iter()
                        .map(undecodable_to_json)
                        .collect(),
                ),
            ),
            (
                "ascii_data_restated".to_owned(),
                Value::Array(
                    self.ascii_data_restated
                        .iter()
                        .map(ascii_data_to_json)
                        .collect(),
                ),
            ),
            (
                "within_the_limits".to_owned(),
                Value::Array(
                    self.within_the_limits
                        .iter()
                        .map(|line| Value::text(line.clone()))
                        .collect(),
                ),
            ),
            (
                "inks_renamed".to_owned(),
                Value::Array(
                    self.inks_renamed
                        .iter()
                        .map(|line| Value::text(line.clone()))
                        .collect(),
                ),
            ),
            (
                "text_strings_restated".to_owned(),
                Value::Array(
                    self.text_strings_restated
                        .iter()
                        .map(|line| Value::text(line.clone()))
                        .collect(),
                ),
            ),
            (
                "damaged_data_restated".to_owned(),
                Value::Array(
                    self.damaged_data_restated
                        .iter()
                        .map(damaged_data_to_json)
                        .collect(),
                ),
            ),
            (
                "unshown_programs_removed".to_owned(),
                Value::Array(
                    self.unshown_programs_removed
                        .iter()
                        .map(unshown_program_to_json)
                        .collect(),
                ),
            ),
            (
                "removed_transfer_functions".to_owned(),
                Value::Array(
                    self.removed_transfer_functions
                        .iter()
                        .map(transfer_to_json)
                        .collect(),
                ),
            ),
            (
                "pages_drawn_twice".to_owned(),
                Value::Array(
                    self.pages_drawn_twice
                        .iter()
                        .map(drawn_twice_to_json)
                        .collect(),
                ),
            ),
            (
                "restated_font_maps".to_owned(),
                Value::Array(
                    self.restated_font_maps
                        .iter()
                        .map(|line| Value::text(line.clone()))
                        .collect(),
                ),
            ),
            (
                "shown_annotations".to_owned(),
                Value::Array(
                    self.shown_annotations
                        .iter()
                        .map(super::ShownAnnotation::to_json)
                        .collect(),
                ),
            ),
            (
                "embedded_cmaps".to_owned(),
                Value::Array(
                    self.embedded_cmaps
                        .iter()
                        .map(super::EmbeddedCMap::to_json)
                        .collect(),
                ),
            ),
            (
                "proxied_reference_xobjects".to_owned(),
                Value::Array(
                    self.proxied_references
                        .iter()
                        .map(super::ProxiedReference::to_json)
                        .collect(),
                ),
            ),
            (
                "transcoded_jpeg2000_images".to_owned(),
                Value::Array(
                    self.transcoded_images
                        .iter()
                        .map(super::TranscodedImage::to_json)
                        .collect(),
                ),
            ),
            (
                "attached_files".to_owned(),
                Value::Array(
                    self.attached
                        .iter()
                        .map(super::AttachedFile::to_json)
                        .collect(),
                ),
            ),
            (
                "kept_attachments".to_owned(),
                Value::Array(
                    self.kept_attachments
                        .iter()
                        .map(super::KeptAttachment::to_json)
                        .collect(),
                ),
            ),
            (
                "moved_information_entries".to_owned(),
                Value::Array(
                    self.moved_information
                        .iter()
                        .map(super::prepare::MovedEntry::to_json)
                        .collect(),
                ),
            ),
            (
                "described_extension_schemas".to_owned(),
                Value::Array(
                    self.described_schemas
                        .iter()
                        .map(super::prepare::DescribedSchema::to_json)
                        .collect(),
                ),
            ),
            (
                "described_extension_fields".to_owned(),
                Value::Array(
                    self.described_fields
                        .iter()
                        .map(super::prepare::DescribedField::to_json)
                        .collect(),
                ),
            ),
            (
                "restated_language_identifiers".to_owned(),
                Value::Array(
                    self.restated_languages
                        .iter()
                        .map(super::languages::RestatedLanguage::to_json)
                        .collect(),
                ),
            ),
            (
                "replaced_metadata_packets".to_owned(),
                Value::Array(
                    self.replaced_packets
                        .iter()
                        .map(super::prepare::ReplacedPacket::to_json)
                        .collect(),
                ),
            ),
            (
                "constructed_appearances".to_owned(),
                Value::Array(
                    self.appearances
                        .iter()
                        .map(WrittenAppearance::to_json)
                        .collect(),
                ),
            ),
            (
                "attachments".to_owned(),
                Value::Array(
                    self.attachments
                        .iter()
                        .map(AttachmentOutcome::to_json)
                        .collect(),
                ),
            ),
            (
                "undecodable_profiles".to_owned(),
                Value::Array(
                    self.undecodable_profiles
                        .iter()
                        .map(|entry| Value::text(entry.clone()))
                        .collect(),
                ),
            ),
            (
                "removed_unreferenced_resources".to_owned(),
                Value::Array(
                    self.removed_unreferenced_resources
                        .iter()
                        .map(|entry| Value::text(entry.clone()))
                        .collect(),
                ),
            ),
            (
                "form_data".to_owned(),
                self.form_data.clone().map_or(Value::Null, Value::text),
            ),
            (
                "carried_transfer_functions".to_owned(),
                self.carried_transfers
                    .clone()
                    .map_or(Value::Null, Value::text),
            ),
            (
                "collection".to_owned(),
                self.collection.clone().map_or(Value::Null, Value::text),
            ),
            (
                "removed_embedded_files".to_owned(),
                Value::Array(
                    self.removed_files
                        .iter()
                        .map(|name| Value::text(name.clone()))
                        .collect(),
                ),
            ),
            (
                "unconstructed".to_owned(),
                Value::Array(
                    self.unconstructed
                        .iter()
                        .map(|name| Value::text(name.clone()))
                        .collect(),
                ),
            ),
            (
                "unmapped_structure_types".to_owned(),
                Value::Array(
                    self.unmapped_types
                        .iter()
                        .map(UnmappedType::to_json)
                        .collect(),
                ),
            ),
            (
                "envelope".to_owned(),
                self.enveloped
                    .as_ref()
                    .map_or(Value::Null, crate::Enveloped::to_json),
            ),
            (
                "opened_by_password_list_line".to_owned(),
                Value::optional_count(self.opened_by_line),
            ),
            (
                "unknown_characters".to_owned(),
                Value::Array(
                    self.unknown_characters
                        .iter()
                        .map(unknown_characters_to_json)
                        .collect(),
                ),
            ),
            (
                "substituted_fonts".to_owned(),
                Value::Array(self.substituted.iter().map(substituted_to_json).collect()),
            ),
            (
                "photographed_pages".to_owned(),
                Value::Array(self.photographed.iter().map(photographed_to_json).collect()),
            ),
            (
                "restated_font_metrics".to_owned(),
                Value::Array(self.restated.iter().map(restated_to_json).collect()),
            ),
            (
                "signatures".to_owned(),
                self.signatures
                    .as_ref()
                    .map_or(Value::Null, SignatureDecision::to_json),
            ),
            (
                "departures".to_owned(),
                Value::Array(self.departures.iter().map(Departed::to_json).collect()),
            ),
            (
                "derived".to_owned(),
                Value::Array(self.derived.iter().map(Derived::to_json).collect()),
            ),
            (
                "supplied".to_owned(),
                Value::Array(self.supplied.iter().map(SuppliedFact::to_json).collect()),
            ),
            (
                "preserved".to_owned(),
                Value::Array(self.preserved.iter().map(Preserved::to_json).collect()),
            ),
            (
                "statement".to_owned(),
                self.statement
                    .as_ref()
                    .map_or(Value::Null, StatementPage::to_json),
            ),
            (
                "unstated".to_owned(),
                Value::Array(self.unstated.iter().map(Unstated::to_json).collect()),
            ),
            (
                "tried".to_owned(),
                Value::Array(self.tried.iter().map(Tried::to_json).collect()),
            ),
            (
                "protection".to_owned(),
                protection_json(self.protection.as_ref()),
            ),
            (
                "recovered_structure".to_owned(),
                recovered_structure_json(self.recovered_structure.as_ref()),
            ),
            (
                "document_as_pictures".to_owned(),
                self.document_as_pictures
                    .as_ref()
                    .map_or(Value::Null, |pictured| Value::text(pictured.sentence())),
            ),
            (
                "pictures_not_weighed".to_owned(),
                Value::Array(
                    self.pictures_not_weighed
                        .iter()
                        .map(|row| Value::text(*row))
                        .collect(),
                ),
            ),
            ("redrawn_fonts".to_owned(), redrawn_json(&self.redrawn)),
            (
                "press_assumed".to_owned(),
                self.press_assumed
                    .as_ref()
                    .map_or(Value::Null, DestinationProfile::to_json),
            ),
            (
                "rejected_destination".to_owned(),
                self.rejected_destination
                    .as_ref()
                    .map_or(Value::Null, |sentence| Value::text(sentence.clone())),
            ),
            (
                "absent_from_the_history".to_owned(),
                Value::Array(
                    self.absent_from_the_history
                        .iter()
                        .map(|rewrite| Value::text(rewrite.word()))
                        .collect(),
                ),
            ),
            (
                "settled".to_owned(),
                Value::Array(self.settled.iter().map(|id| Value::text(*id)).collect()),
            ),
        ])
    }

    /// The report as text, for a person.
    ///
    /// The shape is the one section 7 of that document asks for: what the target was, what
    /// conformed, what was done and under which clause, what was refused and why — and the
    /// not-checked list last, never
    /// omitted, so that a reader who has learned to look for it can see it is empty rather than
    /// absent.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one report, in the order a person reads it: what was already met, what was \
                  decided, the signatures, the profile, the provenance, what was written, the \
                  departures, the configured remedies, the verdict. The sections that carry a \
                  list of their own are functions; the spine is this, and a spine split in two \
                  would be a reader's problem rather than a writer's"
    )]
    pub fn render(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        if let Some(fallback) = &self.fallback {
            out.push_str(&fallback.render(self.target));
        }
        if let Some(enveloped) = &self.enveloped {
            out.push_str(&enveloped.render());
        }
        if let Some(line) = self.opened_by_line {
            let _ = writeln!(
                out,
                "The document asked for a password, and the one on line {line} of the list opened it."
            );
        }
        let _ = writeln!(
            out,
            "{}: {} of the requirements this file was held to were already met",
            self.target,
            self.conformed.len()
        );
        // One rewrite can answer a dozen requirements — an output intent answers most of the
        // colour subclause at once — and its sentence about what the file now asserts is the same
        // sentence every time. Said once, so that a reader meets it rather than skims past it;
        // the JSON keeps it against each decision, where a machine wants it.
        let mut said: BTreeSet<&'static str> = BTreeSet::new();
        for decided in &self.decided {
            let repeated = match decided.decision {
                Decision::Stated { reinterprets, .. } => !said.insert(reinterprets),
                _ => false,
            };
            let _ = writeln!(
                out,
                "  {} ({}) — {} place(s)\n      {}",
                decided.requirement,
                decided.citation,
                decided.places,
                describe_decision(decided, repeated)
            );
            decided.render_where(&mut out);
            for note in &decided.noted {
                let _ = writeln!(out, "      {}: {}", note.label(), note.says);
            }
            if let Some(tolerated) = &decided.tolerated {
                tolerated.render(&mut out);
            }
        }
        if let Some(signed) = &self.signatures {
            let _ = writeln!(
                out,
                "  the source carries {} signature(s), and a conversion rewrites every byte a \
                 signature covered, so no output of it can carry them as signatures (ISO \
                 32000-2 \u{a7}12.8.1)\n      {}",
                signed.each.len(),
                describe(&signed.decision, signed.changed, false)
            );
            for signature in &signed.each {
                let _ = writeln!(out, "      {}", describe_signature(signature));
            }
        }
        if let Some(profile) = &self.profile {
            let _ = writeln!(
                out,
                "  the ICC profile this conversion states is {}{}, over {}",
                profile.source.describe(),
                profile
                    .describes
                    .as_ref()
                    .map_or_else(String::new, |name| format!(" ({name})")),
                profile.space
            );
            if let Some(copyright) = &profile.copyright {
                let _ = writeln!(out, "      its copyright tag says: {copyright}");
            }
        }
        if let Some(protection) = &self.protection {
            let _ = writeln!(
                out,
                "  {} \u{2014} {}",
                crate::PERMISSIONS_NO_LONGER_ASSERTED,
                protection.sentence()
            );
        }
        if let Some(recovered) = &self.recovered_structure {
            let _ = writeln!(out, "  {}", recovered.sentence());
        }
        if let Some(pictured) = &self.document_as_pictures {
            let _ = writeln!(out, "  {}", pictured.sentence());
        }
        if !self.redrawn.fonts.is_empty() {
            let _ = writeln!(out, "  {}", crate::redrawn::sentence(&self.redrawn.fonts));
        }
        if self.redrawn.withheld {
            out.push_str(
                "  nothing authorised program-redrawn ([profile] program-redrawn), the loss at \
                 which a font no rewrite answers is written from the outlines this viewer drew\n",
            );
        }
        if !self.redrawn.still_stopped.is_empty() {
            let rows: Vec<&str> = self.redrawn.still_stopped.iter().copied().collect();
            let _ = writeln!(
                out,
                "  written with its fonts from the outlines this viewer drew, the document was \
                 still stopped at {}",
                rows.join(", ")
            );
        }
        for (font, why) in &self.redrawn.not_redrawn {
            let _ = writeln!(
                out,
                "  the font {font} was not written from its outlines: {why}"
            );
        }
        if let Some(ended) = self.redrawn.ended {
            let _ = writeln!(out, "  {ended}");
        }
        if let Some(rejected) = &self.rejected_destination {
            let _ = writeln!(out, "  {rejected}");
        }
        if !self.absent_from_the_history.is_empty() {
            let _ = writeln!(
                out,
                "  this file's XMP packet takes no xmpMM:History entry, so its own history does not \
                 name {} rewrite(s) made here:",
                self.absent_from_the_history.len()
            );
            for rewrite in &self.absent_from_the_history {
                let _ = writeln!(out, "      {}: {}", rewrite.word(), rewrite.describe());
            }
        }
        if let Some(press) = &self.press_assumed {
            let _ = writeln!(
                out,
                "  press-assumed: this file names no press, so the DefaultCMYK states {}{} over \
                 {} - the press's colours, not the ones this viewer's window showed",
                press.source.describe(),
                press
                    .describes
                    .as_ref()
                    .map_or_else(String::new, |name| format!(" ({name})")),
                press.space
            );
            if let Some(copyright) = &press.copyright {
                let _ = writeln!(out, "      its copyright tag says: {copyright}");
            }
        }
        if !self.settled.is_empty() {
            let _ = writeln!(
                out,
                "  settled by a second conversion over this one's own output, because that \
                 output held what no pass over the source judged, and an object number in a \
                 row that conversion added is the number in that output: {}",
                self.settled.join(", ")
            );
        }
        if let Some(recorded) = &self.recorded {
            let _ = writeln!(
                out,
                "  recorded in this file's own xmpMM:History: {recorded}"
            );
        }
        for line in &self.past_iso_32000_1 {
            let _ = writeln!(out, "  past ISO 32000-1: {line}");
        }
        out.push_str(&self.render_what_was_written());
        self.render_records(&mut out);
        out.push_str(&self.render_departures());
        out.push_str(&self.render_configured());
        if let Some(achieved) = &self.achieved {
            let verdict = if achieved.conforms {
                "conforms"
            } else {
                "does not conform"
            };
            let _ = writeln!(
                out,
                "  the output was held to {} again and {verdict}, over {} requirements",
                self.target, achieved.checked
            );
            for id in &achieved.still_failing {
                let sharper = if achieved.regressions.contains(id) {
                    " — which this document met, so the conversion broke it"
                } else {
                    ""
                };
                let _ = writeln!(out, "      still failed: {id}{sharper}");
            }
            render_cuts(&mut out, "      the output was ", &achieved.cuts);
            for written in &achieved.unjudged_writings {
                let _ = writeln!(
                    out,
                    "      not judged, and written by this conversion: {} ({}{})",
                    written.requirement,
                    written
                        .objects
                        .iter()
                        .map(|id| format!("{} {} R", id.number, id.generation))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if written.cut_short { ", and more" } else { "" }
                );
            }
            if !achieved.conforms && !self.departed_output_stands() {
                let _ = writeln!(
                    out,
                    "  no file was written, because a conversion whose result is not {} has not \
                     converted the document",
                    self.target
                );
            } else if !achieved.conforms {
                let _ = writeln!(
                    out,
                    "  the file is written all the same: it departs from ISO 19005 on purpose \
                     (above), so every requirement it still fails is one the configuration named"
                );
            }
        } else {
            let _ = writeln!(out, "  no file was written");
        }
        let _ = writeln!(out, "  not checked ({}):", self.not_checked.len());
        for row in &self.not_checked {
            let _ = writeln!(out, "      {} ({})", row.requirement, row.citation);
        }
        render_cuts(&mut out, "  the source was ", &self.cuts);
        out
    }
}

/// Where a reading stopped at the reader's own bounds, in the validator's words after `whose`;
/// nothing for a file read whole.
fn render_cuts(out: &mut String, whose: &str, cuts: &[pdf_syntax::Cut]) {
    use std::fmt::Write as _;

    if cuts.is_empty() {
        return;
    }
    let _ = writeln!(out, "{whose}{}:", pdf_archive::repairs::NOT_FULLY_READ);
    for cut in cuts {
        let _ = writeln!(out, "      {}", pdf_archive::report::cut_says(cut));
    }
}

/// The same cuts as the validator's own JSON report writes them.
fn cuts_json(cuts: &[pdf_syntax::Cut]) -> Value {
    let cut = |cut: &pdf_syntax::Cut| {
        Value::Object(vec![
            ("bound".to_owned(), Value::text(cut.bound.name)),
            (
                "at".to_owned(),
                Value::text(pdf_archive::report::cut_site(cut)),
            ),
            ("spent".to_owned(), Value::bytes(cut.spent)),
            ("limit".to_owned(), Value::bytes(cut.limit)),
            ("not_read".to_owned(), Value::text(cut.bound.not_read)),
        ])
    };
    Value::Array(cuts.iter().map(cut).collect())
}

/// What the source's encryption asserted, as `doc/rfc/0002` section 4.5's JSON.
///
/// `null` where the source carried none, which is nearly every document.
fn protection_json(protection: Option<&crate::SourceProtection>) -> Value {
    protection.map_or(Value::Null, |protection| {
        Value::Object(vec![
            ("handler".to_owned(), Value::text(&protection.handler)),
            (
                "revision".to_owned(),
                Value::text(protection.revision.to_string()),
            ),
            (
                "withheld".to_owned(),
                Value::Array(protection.withheld().into_iter().map(Value::text).collect()),
            ),
            ("says".to_owned(), Value::text(protection.sentence())),
        ])
    })
}

/// The fonts redrawn, and those that could not be, as JSON.
fn redrawn_json(redrawn: &crate::Redrawing) -> Value {
    let count = |value: usize| Value::Integer(i64::try_from(value).unwrap_or(i64::MAX));
    let fonts = redrawn.fonts.iter().map(|font| {
        Value::Object(vec![
            ("font".to_owned(), Value::text(&font.font)),
            (
                "object".to_owned(),
                font.object
                    .map_or(Value::Null, |id| Value::Integer(i64::from(id.number))),
            ),
            ("written_as".to_owned(), Value::text(&font.written)),
            ("glyphs".to_owned(), count(font.glyphs)),
            ("characters".to_owned(), count(font.characters)),
            ("counted".to_owned(), count(font.counted)),
            ("counted_written".to_owned(), count(font.counted_written)),
            ("not_drawn".to_owned(), count(font.undrawn)),
            ("without_a_shape".to_owned(), count(font.unshaped)),
            ("stand_in".to_owned(), Value::Bool(font.stand_in)),
            (
                "further_losses".to_owned(),
                Value::text(font.readings.words()),
            ),
        ])
    });
    let not = redrawn.not_redrawn.iter().map(|(font, why)| {
        Value::Object(vec![
            ("font".to_owned(), Value::text(font)),
            ("why".to_owned(), Value::text(*why)),
        ])
    });
    Value::Object(vec![
        ("fonts".to_owned(), Value::Array(fonts.collect())),
        ("not_redrawn".to_owned(), Value::Array(not.collect())),
        ("withheld".to_owned(), Value::Bool(redrawn.withheld)),
        (
            "ended".to_owned(),
            redrawn.ended.map_or(Value::Null, Value::text),
        ),
        (
            "still_stopped".to_owned(),
            Value::Array(
                redrawn
                    .still_stopped
                    .iter()
                    .map(|row| Value::text(*row))
                    .collect(),
            ),
        ),
    ])
}

/// What this viewer recovered of a page tree, as `doc/rfc/0002` section 4.5's JSON.
///
/// `null` where the source's structure was written as it stood (`doc/adr/2502`).
fn recovered_structure_json(recovered: Option<&crate::RecoveredStructure>) -> Value {
    recovered.map_or(Value::Null, |recovered| {
        Value::Object(vec![
            (
                "pages".to_owned(),
                Value::Integer(i64::try_from(recovered.pages).unwrap_or(i64::MAX)),
            ),
            (
                "found_by_scanning".to_owned(),
                recovered.scanned.map_or(Value::Null, |count| {
                    Value::Integer(i64::try_from(count).unwrap_or(i64::MAX))
                }),
            ),
            (
                "catalog".to_owned(),
                Value::text(match recovered.catalog {
                    crate::RecoveredCatalog::Kept => "kept",
                    crate::RecoveredCatalog::Written => "written",
                }),
            ),
            (
                "read_in_part".to_owned(),
                Value::Array(
                    recovered
                        .read_in_part
                        .iter()
                        .map(|partly| {
                            let number =
                                |n: usize| Value::Integer(i64::try_from(n).unwrap_or(i64::MAX));
                            Value::Object(vec![
                                ("page".to_owned(), number(partly.page)),
                                ("entries".to_owned(), number(partly.entries)),
                                ("stopped_at".to_owned(), number(partly.stopped_at)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "kids_naming_nothing".to_owned(),
                Value::Integer(i64::try_from(recovered.naming_nothing).unwrap_or(i64::MAX)),
            ),
            (
                "page_not_held".to_owned(),
                recovered.not_held.map_or(Value::Null, |not_held| {
                    let number = |n: usize| Value::Integer(i64::try_from(n).unwrap_or(i64::MAX));
                    Value::Object(vec![
                        ("stated_by".to_owned(), Value::text(not_held.stated_by)),
                        ("stated".to_owned(), number(not_held.stated)),
                        ("carried".to_owned(), number(not_held.carried)),
                    ])
                }),
            ),
            (
                "declined_because".to_owned(),
                Value::text(&recovered.because),
            ),
            ("says".to_owned(), Value::text(recovered.sentence())),
        ])
    })
}

impl Conversion {
    /// The rows a `preserve` kept on appended pages, each with why it declined the producer's page
    /// and the loss it took there, where it took one.
    fn render_preserved(&self, out: &mut String) {
        use std::fmt::Write as _;
        if !self.preserved.is_empty() {
            let _ = writeln!(
                out,
                "  {} thing(s) this conversion preserved rather than lost — {}:",
                self.preserved.len(),
                crate::PRESERVED_AS_A_PAGE
            );
            for row in &self.preserved {
                let _ = writeln!(
                    out,
                    "      {} is on page(s) {}, answering {} — {}{}",
                    row.subject,
                    row.pages
                        .iter()
                        .map(|page| page.saturating_add(1).to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    row.site,
                    row.placement,
                    row.face.sentence()
                );
                if let Some(declined) = row.declined {
                    let _ = writeln!(
                        out,
                        "          onto an appended page rather than the producer's own, because \
                         {declined}"
                    );
                }
                if row.outside_the_tree {
                    let _ = writeln!(
                        out,
                        "          outside this document's structure tree, an artifact by ISO \
                         32000-2 \u{a7}14.8.2.2.2, losing {}: {}",
                        crate::Loss::TaggingOfPreservedMarks.word(),
                        crate::Loss::TaggingOfPreservedMarks.describe()
                    );
                }
            }
        }
    }

    /// What a `derive` remedy made and what a `supply` remedy stated, per document.
    ///
    /// **`doc/questions/A55`'s condition, in the answer's own words**: the report says *what was
    /// derived, from what, and by which tool*, and it says *this is derived, not original* rather
    /// than leaving a reader to infer it — a PDF/A file whose attachment has become something a
    /// program made is a different document from the one that went in. The digest and the resolved
    /// program are `doc/rfc/0007` section 4.4's, so a re-run can be checked.
    ///
    /// And `doc/rfc/0007` section 5b.1's, which is `supply`'s alone: the supplied value is stated
    /// beside the requirement it answered, because it is the one remedy the converter cannot get
    /// wrong and the person can.
    fn render_configured(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        if !self.derived.is_empty() {
            let _ = writeln!(
                out,
                "  {} artefact(s) a configured tool derived — {}:",
                self.derived.len(),
                crate::DERIVED_NOT_ORIGINAL
            );
            for row in &self.derived {
                let _ = writeln!(
                    out,
                    "      {} ({}) {} by the tool {:?} ({}), answering {}",
                    row.attachment,
                    row.was.as_deref().unwrap_or("of no stated media type"),
                    row.became(),
                    row.tool,
                    row.program,
                    row.site
                );
                if !row.stderr.is_empty() {
                    let _ = writeln!(out, "          the tool said: {}", row.stderr.trim_end());
                }
            }
        }
        if let Some(statement) = &self.statement {
            let _ = writeln!(out, "  stated: {}", statement.sentence());
        }
        // A replaced packet leaves nothing in the output to notice, so one that no page kept is
        // named here (`doc/adr/2678`).
        for removed in self
            .replaced_packets
            .iter()
            .filter_map(|packet| packet.removed.as_ref())
        {
            let _ = writeln!(out, "  removed: {}", removed.sentence());
        }
        // And a character the same step left off the page that kept its packet (`doc/adr/2682`).
        for omitted in self
            .replaced_packets
            .iter()
            .flat_map(|packet| packet.omitted.iter())
        {
            let _ = writeln!(out, "  omitted: {}", omitted.sentence());
        }
        // So does a document information entry the packet had no form for (`doc/adr/2681`).
        for removed in self
            .moved_information
            .iter()
            .filter_map(|entry| entry.removed.as_ref())
        {
            let _ = writeln!(out, "  removed: {}", removed.sentence());
        }
        // And the bytes a value moved without, because they hold no character (ADR 9857).
        for (entry, left_off) in self
            .moved_information
            .iter()
            .filter_map(|entry| Some((entry, entry.left_off.as_ref()?)))
        {
            let _ = writeln!(out, "  left off: {}", left_off.sentence(&entry.key));
        }
        for unstated in &self.unstated {
            let _ = writeln!(out, "  not stated: {}", unstated.sentence());
        }
        for tried in &self.tried {
            let _ = writeln!(out, "  tried first: {}", tried.sentence());
        }
        if !self.pictures_not_weighed.is_empty() {
            let _ = writeln!(
                out,
                "  kept as pictures without asking whether the others' pictures answer them too, \
                 which this conversion asks of a bounded number of requirements: {}",
                self.pictures_not_weighed.join(", ")
            );
        }
        self.render_preserved(&mut out);
        if !self.supplied.is_empty() {
            let _ = writeln!(
                out,
                "  {} value(s) this configuration supplied — {}:",
                self.supplied.len(),
                crate::SUPPLIED_BY_THE_OPERATOR
            );
            for row in &self.supplied {
                let _ = writeln!(
                    out,
                    "      {} is stated to be {}, answering {}",
                    row.subject, row.value, row.site
                );
            }
        }
        out
    }

    /// The two lists the owner's conditions make part of the report rather than of a diff.
    ///
    /// `doc/questions/A21` asks for every appearance written and
    /// `doc/pdf-a-conversion-limits.md` section 3.9 for every property removed, each named rather
    /// than counted. They are one function because they are one obligation seen twice: what this
    /// program wrote that the producer did not, and what it took away that the producer did.
    #[expect(
        clippy::too_many_lines,
        reason = "one block per thing this conversion wrote or took away, each with the sentence \
                  its own permission made a condition. They are a list a reader goes down, and \
                  splitting it would put half the list behind a call"
    )]
    fn render_what_was_written(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        // Each annotation is filed under the cause it was removed or kept for (ADR 8621): a
        // removal for its subtype carries no flags, a removal for its flags carries the `/F` its
        // producer wrote.
        let (for_flags, for_subtype): (Vec<_>, Vec<_>) = self
            .removed_annotations
            .iter()
            .partition(|removed| removed.flags.is_some());
        for (removed, cause) in [
            (for_subtype, "for a subtype ISO 19005 does not admit"),
            (
                for_flags,
                "for an F entry ISO 19005 forbids, Print clear or Hidden, Invisible, NoView or \
                 ToggleNoView set",
            ),
        ] {
            write_removed(&mut out, &removed, cause);
        }
        let (bit_only, shown): (Vec<_>, Vec<_>) = self
            .shown_annotations
            .iter()
            .partition(|shown| shown.only_a_meaningless_bit());
        let (hover, shown): (Vec<_>, Vec<_>) = shown
            .into_iter()
            .partition(|shown| shown.only_hidden_on_hover());
        let (on_screen, shown): (Vec<_>, Vec<_>) = shown
            .into_iter()
            .partition(|shown| shown.only_hidden_on_screen());
        for (kept, cause) in [
            (
                shown,
                "whose F ISO 19005 forbids are kept instead of removed, each with the Print flag \
                 set and the four ISO 19005 forbids clear, so a mark its producer hid or kept off \
                 paper is now shown",
            ),
            (
                bit_only,
                "kept whose only forbidden bit was an Invisible ISO 32000-2 Table 167 gives no \
                 meaning on its subtype, written clear with nothing drawn or printed changed",
            ),
            (
                hover,
                "kept whose only forbidden bit was ToggleNoView with NoView clear, written clear \
                 at the loss hidden-on-hover: each is drawn at rest as before, and is \
                 now drawn too while the pointer is over it or it is selected, where ISO 32000-2 \
                 Table 167 had it hidden",
            ),
            (
                on_screen,
                "kept whose NoView was set with Print set, written clear at the loss \
                 hidden-on-screen: each is printed as before, and is now drawn on the screen too, \
                 where ISO 32000-2 Table 167 had it hidden",
            ),
        ] {
            if kept.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  {} annotation(s) {cause}:", kept.len());
            for shown in kept {
                let _ = writeln!(
                    out,
                    "      a {} annotation on page {}, whose F was {} and is {}",
                    shown.subtype,
                    shown.page.saturating_add(1),
                    shown.stated,
                    shown.written
                );
            }
        }
        if !self.embedded_cmaps.is_empty() {
            let _ = writeln!(
                out,
                "  {} CMap(s) embedded from Adobe's published programs, byte for byte, their \
                 copyright notice with them:",
                self.embedded_cmaps.len()
            );
            for embedded in &self.embedded_cmaps {
                let _ = writeln!(
                    out,
                    "      {} for the font in object {} {}",
                    embedded.name, embedded.font.number, embedded.font.generation
                );
            }
        }
        if !self.proxied_references.is_empty() {
            let _ = writeln!(
                out,
                "  {} reference XObject(s) keep the proxy their producer drew and no longer name \
                 a page of another file:",
                self.proxied_references.len()
            );
            for proxied in &self.proxied_references {
                let _ = writeln!(
                    out,
                    "      object {} {}, which named page {} of {}",
                    proxied.at.number,
                    proxied.at.generation,
                    proxied.page.as_deref().unwrap_or("(none stated)"),
                    proxied
                        .file
                        .as_deref()
                        .unwrap_or("a file it did not name readably")
                );
            }
        }
        if !self.transcoded_images.is_empty() {
            let _ = writeln!(
                out,
                "  {} JPEG 2000 image(s) decoded and written again in the colour space each \
                 states, this program's decoder's output kept as the picture:",
                self.transcoded_images.len()
            );
            for image in &self.transcoded_images {
                let _ = writeln!(
                    out,
                    "      object {} {}, depths {:?} written under {} at {} bits, {} bytes before \
                     and {} after",
                    image.at.number,
                    image.at.generation,
                    image.depths,
                    image.filter,
                    image.bits,
                    image.before,
                    image.after
                );
            }
        }
        if !self.appearances.is_empty() {
            let _ = writeln!(
                out,
                "  {} appearance stream(s) constructed, each from the entries the annotation's \
                 own subtype clause states:",
                self.appearances.len()
            );
            for appearance in &self.appearances {
                let _ =
                    writeln!(
                    out,
                    "      a {} annotation on page {}{}",
                    appearance.subtype,
                    appearance.page.saturating_add(1),
                    appearance.stood_in.as_ref().map_or_else(String::new, |name| format!(
                        ", its text set in this viewer's stand-in for /{name}, a font its /DA \
                         names and the form's /DR does not define or defines without codes for \
                         every character of the text (loss {}; the face embedded for it is named \
                         with the fonts below)",
                        super::Loss::StandInFace.word()
                    ))
                );
                if let Some(why) = &appearance.undrawn {
                    let _ = writeln!(
                        out,
                        "        this viewer draws nothing for it, and so does the appearance written \
                         ({why}; loss {})",
                        super::Loss::UndrawnAnnotation.word()
                    );
                }
                // A toggle written with no mark of its state names its states and the loss (ADR 3340).
                if !appearance.blank_states.is_empty() {
                    let _ = writeln!(
                        out,
                        "        a check box or radio button stating no appearance and no caption, \
                         which this viewer draws alike in every state: its states /{} are each \
                         written as it draws them (loss {})",
                        appearance.blank_states.join(" /"),
                        super::Loss::FieldAppearances.word()
                    );
                }
            }
        }
        if !self.undecodable_profiles.is_empty() {
            let _ = writeln!(
                out,
                "  {} ICC profile(s) hold data that does not decode, so each colour space over one is \
                 written as the space the page was drawn in (ISO 32000-2 \u{a7}8.6.5.5):",
                self.undecodable_profiles.len()
            );
            for entry in &self.undecodable_profiles {
                let _ = writeln!(out, "      {entry}");
            }
        }
        if !self.removed_unreferenced_resources.is_empty() {
            let _ = writeln!(
                out,
                "  {} named resource(s) that no content stream this file keeps draws with are no longer \
                 in the document:",
                self.removed_unreferenced_resources.len()
            );
            for entry in &self.removed_unreferenced_resources {
                let _ = writeln!(out, "      {entry}");
            }
        }
        if !self.removed_files.is_empty() {
            let _ = writeln!(
                out,
                "  {} embedded file(s) this target does not admit are no longer in the \
                 document:",
                self.removed_files.len()
            );
            for name in &self.removed_files {
                let _ = writeln!(out, "      {name}");
            }
        }
        if !self.attachments.is_empty() {
            let _ = writeln!(
                out,
                "  {} embedded file(s), each with its own answer:",
                self.attachments.len()
            );
            for outcome in &self.attachments {
                let _ = writeln!(out, "      {}", outcome.sentence());
            }
        }
        if let Some(said) = &self.form_data {
            let _ = writeln!(out, "  {said}");
        }
        if let Some(said) = &self.carried_transfers {
            let _ = writeln!(out, "  {said}");
        }
        if let Some(said) = &self.collection {
            let _ = writeln!(out, "  {said}");
        }
        if !self.unconstructed.is_empty() {
            let _ = writeln!(
                out,
                "  {} form field(s) ask a reader to build an appearance this conversion could \
                 not, so the NeedAppearances flag asking stays and the requirement with it:",
                self.unconstructed.len()
            );
            for field in &self.unconstructed {
                let _ = writeln!(out, "      {field}");
            }
        }
        if !self.unmapped_types.is_empty() {
            let _ = writeln!(
                out,
                "  {} structure type(s) map to no standard type, and a role-map naming the \
                 standard type each means is what the requirement waits on:",
                self.unmapped_types.len()
            );
            for unmapped in &self.unmapped_types {
                let _ = writeln!(out, "      {}", unmapped.sentence());
                let _ = writeln!(out, "        {}", unmapped.offer());
            }
        }
        for (left_out, each) in [
            (false, "mapped to U+FFFD"),
            (true, "left out of the map written"),
        ] {
            let fonts: Vec<_> = self
                .unknown_characters
                .iter()
                .filter(|font| font.unknown > 0 && font.left_out == left_out)
                .collect();
            if fonts.is_empty() {
                continue;
            }
            let _ = writeln!(
                out,
                "  {} font(s) show codes the archive states no character for, each {each}:",
                fonts.len()
            );
            for font in fonts {
                let _ = writeln!(out, "    {}", font.describe());
            }
        }
        let counted: Vec<_> = self
            .unknown_characters
            .iter()
            .filter(|font| font.unknown == 0 && font.written > 0)
            .collect();
        if !counted.is_empty() {
            let _ = writeln!(
                out,
                "  {} font(s) show codes the source maps to no character and this converter counted on \
                 to one for, which the archive holds:",
                counted.len()
            );
            for font in counted {
                let _ = writeln!(out, "    {}", font.describe());
            }
        }
        if !self.substituted.is_empty() {
            let _ = writeln!(
                out,
                "  {} font(s) this file names and does not carry now embed a face \
                 this conversion chose; no glyph moved, because the widths the font dictionaries state were not \
                 touched:",
                self.substituted.len()
            );
            for font in &self.substituted {
                // A font that stated no widths has none for the face's advances to agree with:
                // the widths written are this viewer's layout (`doc/adr/2504`, ADR 2898).
                let route = if font
                    .losses
                    .contains(super::decision::Loss::LayoutFromThisViewer)
                {
                    "the file states no widths for it, so the widths this viewer laid it out by \
                     are written as its own"
                } else {
                    font.route.describe()
                };
                let _ = write!(
                    out,
                    "      {} (resource {}) is drawn from {} — {route}",
                    font.requested, font.resource, font.face
                );
                if let Some(described) = font.described {
                    let _ = write!(out, "; {}", described.describe());
                }
                if !font.losses.is_empty() {
                    let _ = write!(out, "; it loses {}", font.losses.words());
                }
                if let Some(left) = &font.machine_face_left {
                    let _ = write!(out, "; {}", left.describe());
                }
                if let Some(Fitting::Removed(fitting)) = font.fitting {
                    let _ = write!(
                        out,
                        ", the horizontal scale {fitting} this viewer drew the face at"
                    );
                }
                if let Some(Fitting::Written(written)) = font.fitting {
                    let _ = write!(
                        out,
                        "; its outlines were given the horizontal scale {written} this viewer \
                         draws the face at, so it draws what the window drew"
                    );
                }
                if !font.empty_glyphs.is_empty() {
                    let _ = write!(out, "; {}", super::fonts::empty_glyphs_given(font));
                }
                if !font.empty_cids.is_empty() {
                    let _ = write!(
                        out,
                        "; {}",
                        super::fonts::empty_cids_given(&font.empty_cids, font.descendant_written)
                    );
                }
                if !font.twin_codes.is_empty() {
                    let _ = write!(
                        out,
                        "; {}",
                        super::fonts::twin_codes_named(&font.twin_codes)
                    );
                }
                if let Some(cut) = &font.cut_program {
                    let _ = write!(out, "; {}", cut.describe());
                }
                let _ = writeln!(out);
            }
        }
        if !self.runs_written_as_drawn.is_empty() {
            let _ = writeln!(
                out,
                "  {} run(s) ISO 32000-2 \u{a7}7.3.3 spells as no number, lone delimiters \
                 \u{a7}7.2.3 opens nothing with, operators this viewer repaired, or inline \
                 image entries it did not read, are written as this viewer draws each \u{2014} a \
                 run as its number, a colour operator as the device operator it drew it by, the \
                 rest as white space \u{2014} losing content-as-drawn:",
                self.runs_written_as_drawn.len()
            );
            for written in &self.runs_written_as_drawn {
                let pages: Vec<String> = written.pages.iter().map(usize::to_string).collect();
                let _ = writeln!(
                    out,
                    "      page {}, object {} {}: {} written as {}",
                    pages.join(", "),
                    written.object.number,
                    written.object.generation,
                    super::as_drawn::spelled(&written.run),
                    super::as_drawn::written_as(&written.number)
                );
            }
        }
        if !self.restated_type3_widths.is_empty() {
            let _ = writeln!(
                out,
                "  {} Type 3 glyph width(s) are written into their procedures' d0 or d1 as the \
                 font's Widths states them, the width the page is laid out by, losing \
                 type3-width-as-drawn:",
                self.restated_type3_widths.len()
            );
            for written in &self.restated_type3_widths {
                let _ = writeln!(
                    out,
                    "      /{} in object {} {}: {} {} written as {}",
                    written.glyph,
                    written.written_at.number,
                    written.written_at.generation,
                    written.operator,
                    written.was,
                    written.width
                );
            }
        }
        if !self.undecodable_streams.is_empty() {
            let _ = writeln!(
                out,
                "  {} stream(s) under a filter no reader of the standard decodes are written as \
                 this viewer drew them, absent, losing undecodable-stream:",
                self.undecodable_streams.len()
            );
            for stream in &self.undecodable_streams {
                let _ = writeln!(out, "      {}", stream.sentence());
            }
        }
        if !self.ascii_data_restated.is_empty() {
            let _ = writeln!(
                out,
                "  {} stream(s) whose ASCII data stopped before its end-of-data marker are \
                 written as the bytes this viewer decoded, losing ascii-data-as-decoded:",
                self.ascii_data_restated.len()
            );
            for stream in &self.ascii_data_restated {
                let _ = writeln!(out, "      {}", stream.sentence());
            }
        }
        if !self.within_the_limits.is_empty() {
            let _ = writeln!(
                out,
                "  values past a bound of this part are written within it:"
            );
            for line in &self.within_the_limits {
                let _ = writeln!(out, "    {line}");
            }
        }
        if !self.inks_renamed.is_empty() {
            let _ = writeln!(out, "  inks of more than one definition:");
            for line in &self.inks_renamed {
                let _ = writeln!(out, "    {line}");
            }
        }
        if !self.damaged_data_restated.is_empty() {
            let _ = writeln!(
                out,
                "  {} stream(s) whose data decodes only in part are written as the bytes this \
                 viewer decoded, losing damaged-data-as-decoded:",
                self.damaged_data_restated.len()
            );
            for stream in &self.damaged_data_restated {
                let _ = writeln!(out, "      {}", stream.sentence());
            }
        }
        if !self.text_strings_restated.is_empty() {
            let _ = writeln!(
                out,
                "  text strings holding bytes their encoding defines no character for:"
            );
            for line in &self.text_strings_restated {
                let _ = writeln!(out, "      {line}");
            }
        }
        if !self.unshown_programs_removed.is_empty() {
            let _ = writeln!(
                out,
                "  {} damaged font program(s) no page shows text with are removed, losing \
                 unshown-damaged-program:",
                self.unshown_programs_removed.len()
            );
            for program in &self.unshown_programs_removed {
                let _ = writeln!(out, "      {}", program.sentence());
            }
        }
        if !self.photographed.is_empty() {
            // The clause about a font is said only where a page was photographed for one: a page
            // photographed for a fault of its content stream or its colour left nothing blank.
            let blank = if self.photographed.iter().any(|page| !page.fonts.is_empty()) {
                ", text in a font this program embeds no face into being as the window draws it, \
                 blank where it draws none"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "  {} page(s) are replaced by a photograph of themselves as this viewer draws \
                 them{blank}:",
                self.photographed.len()
            );
            for page in &self.photographed {
                let mut why = page.fonts.clone();
                why.extend(page.requirements.iter().cloned());
                if self.document_as_pictures.is_some() {
                    why.push("the document as a whole".to_owned());
                }
                let _ = writeln!(
                    out,
                    "      page {} at {}, {} by {} pixels{}, for {}; it loses {}{}",
                    page.page,
                    page.resolution_named(),
                    page.width,
                    page.height,
                    if page.parts > 1 {
                        format!(" in {} pictures side by side", page.parts)
                    } else {
                        String::new()
                    },
                    why.join(", "),
                    page.loss_words(),
                    super::fonts::leaves_named(page.structure_leaves),
                );
                if let Some(groups) = &page.optional_content {
                    let _ = writeln!(out, "          {}", groups.named());
                }
                for clause in [
                    page.not_tried_named(),
                    page.missing_named(),
                    page.annotations_named(),
                    page.text_layer_named(),
                ] {
                    if !clause.is_empty() {
                        let _ = writeln!(out, "          {clause}");
                    }
                }
                if !page.text.is_empty() {
                    let _ = writeln!(
                        out,
                        "          its text: \"{}\"{}",
                        page.text,
                        super::fonts::elided(page.text_elided),
                    );
                }
            }
        }
        if !self.restated.is_empty() {
            let _ = writeln!(
                out,
                "  {} embedded font program(s) had their own stated advances restated to the \
                 widths their font dictionary already states, which is what ISO 32000-2 \
                 \u{a7}9.2.4 makes a reader position glyphs by:",
                self.restated.len()
            );
            for font in &self.restated {
                let _ = write!(
                    out,
                    "      {} (resource {}): {} glyph(s) restated across the page and {} down \
                     it, no outline changed",
                    font.requested, font.resource, font.glyphs, font.heights
                );
                if !font.twin_codes.is_empty() {
                    let _ = write!(
                        out,
                        "; {}",
                        super::fonts::twin_codes_named(&font.twin_codes)
                    );
                }
                let _ = writeln!(out);
            }
        }
        if !self.removed.is_empty() {
            let _ = writeln!(
                out,
                "  {} metadata propert(ies) removed, each for the reason beside it:",
                self.removed.len()
            );
            for property in &self.removed {
                let _ = writeln!(
                    out,
                    "      {} in {} held {} — {}",
                    property.spelled, property.name.namespace, property.stated, property.because
                );
            }
        }
        out
    }

    /// The departures the configuration named, worded for a person.
    ///
    /// `doc/rfc/0007` section 4.7: reported per document, in the words that keep the difference
    /// between a departed file and a conforming one visible — a departed file is a PDF that meets
    /// the target in every respect but the ones listed, and does not claim to be PDF/A unless the
    /// operator demanded the claim with a second switch.
    fn render_departures(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        for departed in &self.departures {
            match &departed.outcome {
                DepartureOutcome::Applied { claimed } => {
                    let _ = writeln!(
                        out,
                        "  departed from {} ({}): the requirement is not enforced for {}",
                        departed.requirement,
                        departed.citation,
                        predicate(departed),
                    );
                    let _ = writeln!(out, "      because: {}", departed.reason);
                    let _ = writeln!(
                        out,
                        "      {}",
                        if *claimed {
                            "the output claims to be PDF/A anyway, on your instruction — a \
                             validator will fail it, and it stated the claim before it failed"
                        } else {
                            "the output does not claim to be PDF/A: its identification schema is \
                             omitted, so it meets the target in every respect but this one"
                        }
                    );
                }
                DepartureOutcome::LeftInPlace { file, media_type } => {
                    let described = media_type.as_deref().map_or_else(
                        || "no declared media type".to_owned(),
                        |it| format!("of {it}"),
                    );
                    let _ = writeln!(
                        out,
                        "  the departure from {} does not cover this document: {file:?} is {}, \
                         which the predicate {} does not admit, so the requirement stays refused",
                        departed.requirement,
                        described,
                        predicate(departed),
                    );
                }
            }
        }
        out
    }

    /// Whether a departed conversion's output was written, from the report alone.
    ///
    /// The same reckoning as `super::stands_as_departed`, made here so the report is self-contained:
    /// the file was written where every requirement it still fails is one an applied departure
    /// named, or — where the identification was omitted — one the omission costs.
    fn departed_output_stands(&self) -> bool {
        let departed: BTreeSet<&str> = self
            .departures
            .iter()
            .filter(|d| matches!(d.outcome, DepartureOutcome::Applied { .. }))
            .map(|d| d.requirement)
            .collect();
        if departed.is_empty() {
            return false;
        }
        let omit = self
            .departures
            .iter()
            .any(|d| matches!(d.outcome, DepartureOutcome::Applied { claimed: false }));
        self.achieved.as_ref().is_some_and(|achieved| {
            achieved.still_failing.iter().all(|id| {
                departed.contains(id)
                    || (omit && super::decision::IDENTIFICATION_CLAIM.contains(id))
            })
        })
    }
}

/// A departure's narrowing predicate, worded for a person.
fn predicate(departed: &Departed) -> String {
    let mut parts = Vec::new();
    if !departed.media_types.is_empty() {
        parts.push(format!(
            "attachments of {}",
            departed.media_types.join(", ")
        ));
    }
    if !departed.relationships.is_empty() {
        parts.push(format!(
            "relationship {}",
            departed.relationships.join(", ")
        ));
    }
    if parts.is_empty() {
        "attachments of any media type".to_owned()
    } else {
        parts.join(", ")
    }
}

/// The optional content groups a photographed page fixed, each by its name and the state drawn.
fn fixed_groups_to_json(groups: &super::fonts::FixedGroups) -> Value {
    Value::Object(vec![
        (
            "groups".to_owned(),
            Value::Array(
                groups
                    .groups
                    .iter()
                    .map(|group| {
                        Value::Object(vec![
                            ("name".to_owned(), Value::text(group.name.clone())),
                            ("drawn".to_owned(), Value::text(group.state_word())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "groups_left_out".to_owned(),
            Value::Integer(i64::try_from(groups.left_out).unwrap_or(i64::MAX)),
        ),
    ])
}

/// One photographed page as JSON.
fn photographed_to_json(page: &super::PhotographedPage) -> Value {
    let count = |number: usize| Value::Integer(i64::try_from(number).unwrap_or(i64::MAX));
    let texts = |of: &[String]| Value::Array(of.iter().cloned().map(Value::text).collect());
    Value::Object(vec![
        (
            "page".to_owned(),
            Value::Integer(i64::try_from(page.page).unwrap_or(i64::MAX)),
        ),
        (
            "dots_per_inch".to_owned(),
            Value::Integer(i64::from(page.dots_per_inch)),
        ),
        ("width".to_owned(), Value::Integer(i64::from(page.width))),
        ("height".to_owned(), Value::Integer(i64::from(page.height))),
        ("pictures".to_owned(), count(page.parts)),
        ("not_drawn".to_owned(), texts(&page.missing)),
        (
            "not_drawn_left_out".to_owned(),
            count(page.missing_left_out),
        ),
        (
            "annotations_drawn_into_it".to_owned(),
            count(page.annotations_drawn),
        ),
        (
            "appearance_states_that_draw_nothing_any_more".to_owned(),
            texts(&page.states_emptied),
        ),
        (
            "characters_the_page_does_not_show".to_owned(),
            count(page.unseen_characters),
        ),
        (
            "characters_of_content_not_drawn_and_not_placed".to_owned(),
            count(page.unplaced_characters),
        ),
        (
            "codes_without_a_character".to_owned(),
            count(page.unnamed_codes),
        ),
        (
            "codes_without_a_character_by_font".to_owned(),
            codes_by_font_to_json(&page.unnamed_in),
        ),
        (
            "codes_without_a_character_read_as_unknown".to_owned(),
            Value::Bool(page.unknown_characters && page.text_laid && page.unnamed_codes > 0),
        ),
        (
            "codes_counted_on_to_by_font".to_owned(),
            codes_by_font_to_json(&page.counted_in),
        ),
        ("text_not_read".to_owned(), Value::Bool(page.text_unread)),
        ("fonts".to_owned(), texts(&page.fonts)),
        (
            "fonts_no_face_was_looked_for".to_owned(),
            texts(&page.fonts_not_tried),
        ),
        (
            "requirements".to_owned(),
            Value::Array(page.requirements.iter().cloned().map(Value::text).collect()),
        ),
        ("text".to_owned(), Value::text(page.text.clone())),
        (
            "text_characters_left_out".to_owned(),
            count(page.text_elided),
        ),
        ("structure_leaves".to_owned(), count(page.structure_leaves)),
        (
            "optional_content".to_owned(),
            page.optional_content
                .as_ref()
                .map_or(Value::Null, fixed_groups_to_json),
        ),
        (
            "losses".to_owned(),
            Value::Array(
                page.losses()
                    .into_iter()
                    .map(|loss| Value::text(loss.word()))
                    .collect(),
            ),
        ),
    ])
}

/// One font with codes no character was found for, as JSON, and what of its own map was not read.
/// How many codes of a page are counted in each font.
fn codes_by_font_to_json(fonts: &[(String, usize)]) -> Value {
    Value::Array(
        fonts
            .iter()
            .map(|(font, codes)| {
                Value::Object(vec![
                    ("font".to_owned(), Value::text(font)),
                    (
                        "codes".to_owned(),
                        Value::Integer(i64::try_from(*codes).unwrap_or(i64::MAX)),
                    ),
                ])
            })
            .collect(),
    )
}

fn unknown_characters_to_json(font: &crate::UnknownCharacters) -> Value {
    let count = |n: usize| Value::Integer(i64::try_from(n).unwrap_or(i64::MAX));
    Value::Object(vec![
        ("font".to_owned(), Value::text(&font.font)),
        ("unknown".to_owned(), count(font.unknown)),
        ("counted".to_owned(), count(font.counted)),
        ("counted_written".to_owned(), count(font.written)),
        ("codes".to_owned(), count(font.codes)),
        ("left_out".to_owned(), Value::Bool(font.left_out)),
        (
            "map_cut_by".to_owned(),
            font.map_cut_by.map_or(Value::Null, Value::text),
        ),
        (
            "map_entries_unread".to_owned(),
            count(font.map_entries_unread),
        ),
        (
            "map_unread".to_owned(),
            font.map_unread
                .map_or(Value::Null, |why| Value::text(why.word())),
        ),
    ])
}

/// One substituted font as JSON.
fn substituted_to_json(font: &SubstitutedFont) -> Value {
    let mut fields = vec![
        ("resource".to_owned(), Value::text(font.resource.clone())),
        ("requested".to_owned(), Value::text(font.requested.clone())),
        ("face".to_owned(), Value::text(font.face.clone())),
        (
            "face_authority".to_owned(),
            Value::text(font.authority.word()),
        ),
        ("metric_route".to_owned(), Value::text(font.route.word())),
    ];
    if let Some(described) = font.described {
        fields.push(("described".to_owned(), Value::text(described.word())));
    }
    if !font.losses.is_empty() {
        fields.push((
            "losses".to_owned(),
            Value::Array(
                font.losses
                    .iter()
                    .map(|loss| Value::text(loss.word()))
                    .collect(),
            ),
        ));
    }
    if let Some(Fitting::Removed(fitting)) = font.fitting {
        fields.push(("fitting".to_owned(), Value::text(fitting.to_string())));
    }
    if let Some(Fitting::Written(written)) = font.fitting {
        fields.push((
            "fitting_written".to_owned(),
            Value::text(written.to_string()),
        ));
    }
    if !font.empty_glyphs.is_empty() {
        fields.push((
            "empty_glyphs".to_owned(),
            Value::Array(
                font.empty_glyphs
                    .iter()
                    .map(|code| Value::text(format!("{code:#04x}")))
                    .collect(),
            ),
        ));
    }
    if font.descendant_written {
        fields.push(("descendant_written".to_owned(), Value::Bool(true)));
    }
    if !font.empty_cids.is_empty() {
        fields.push((
            "empty_cids".to_owned(),
            Value::Array(
                font.empty_cids
                    .iter()
                    .map(|cid| Value::text(cid.to_string()))
                    .collect(),
            ),
        ));
    }
    if !font.twin_codes.is_empty() {
        fields.push((
            "twin_codes".to_owned(),
            Value::Array(
                font.twin_codes
                    .iter()
                    .map(|code| Value::text(format!("{code:#04x}")))
                    .collect(),
            ),
        ));
    }
    if let Some(cut) = &font.cut_program {
        let mut held = vec![
            ("key".to_owned(), Value::text(cut.key.to_owned())),
            (
                "damage".to_owned(),
                cut.damage
                    .map_or(Value::Null, |damage| Value::text(format!("{damage:?}"))),
            ),
        ];
        // The producer's `/CIDToGIDMap` name, where the program was refused over it (ADR 7382).
        if let Some(value) = &cut.refused_map {
            held.push(("refused_map".to_owned(), Value::text(value.clone())));
        }
        fields.push(("cut_program".to_owned(), Value::Object(held)));
    }
    if let Some(left) = &font.machine_face_left {
        fields.push((
            "machine_face_left".to_owned(),
            Value::Object(vec![
                ("face".to_owned(), Value::text(left.face.clone())),
                ("why".to_owned(), Value::text(left.why.to_owned())),
            ]),
        ));
    }
    Value::Object(fields)
}

/// One font whose program's advances were restated, as JSON.
fn restated_to_json(font: &RestatedFont) -> Value {
    let mut fields = vec![
        ("resource".to_owned(), Value::text(font.resource.clone())),
        ("base_font".to_owned(), Value::text(font.requested.clone())),
        ("glyphs".to_owned(), Value::count(font.glyphs)),
        ("vertical_glyphs".to_owned(), Value::count(font.heights)),
    ];
    if !font.twin_codes.is_empty() {
        fields.push((
            "twin_codes".to_owned(),
            Value::Array(
                font.twin_codes
                    .iter()
                    .map(|code| Value::text(format!("{code:#04x}")))
                    .collect(),
            ),
        ));
    }
    Value::Object(fields)
}

/// One removed property as JSON.
fn removed_to_json(property: &MisusedProperty) -> Value {
    Value::Object(vec![
        ("property".to_owned(), Value::text(property.spelled.clone())),
        (
            "namespace".to_owned(),
            Value::text(property.name.namespace.clone()),
        ),
        ("local".to_owned(), Value::text(property.name.local.clone())),
        ("stated".to_owned(), Value::text(property.stated.clone())),
        ("because".to_owned(), Value::text(property.because.clone())),
    ])
}

/// One stream whose data is outside the file: where it is, and where the file says the bytes are.
fn external_to_json(stream: &super::ExternalStream) -> Value {
    let (form, names) = match &stream.data {
        super::ExternalData::Named { shown, .. } => ("file-specification", shown.clone()),
        super::ExternalData::AtUrl(url) => ("url", url.clone()),
        super::ExternalData::NoneNamed => ("no-file-named", String::new()),
        super::ExternalData::Unreadable => ("unreadable", String::new()),
    };
    Value::Object(vec![
        (
            "object".to_owned(),
            Value::text(format!("{} {}", stream.at.number, stream.at.generation)),
        ),
        ("form".to_owned(), Value::text(form.to_owned())),
        ("names".to_owned(), Value::text(names)),
    ])
}

fn undecodable_to_json(stream: &super::UndecodableStream) -> Value {
    let integer = |value: usize| Value::Integer(i64::try_from(value).unwrap_or(i64::MAX));
    Value::Object(vec![
        (
            "object".to_owned(),
            Value::text(format!("{} {}", stream.at.number, stream.at.generation)),
        ),
        ("role".to_owned(), Value::text(stream.role.word())),
        ("written".to_owned(), Value::text(stream.role.written())),
        (
            "filters".to_owned(),
            Value::Array(
                stream
                    .filters
                    .iter()
                    .map(|name| Value::text(name.clone()))
                    .collect(),
            ),
        ),
        ("length".to_owned(), integer(stream.length)),
        (
            "stated_on".to_owned(),
            stream
                .stated_on
                .map_or(Value::Null, |page| integer(page.saturating_add(1))),
        ),
    ])
}

/// One stream written as the bytes this reader decoded, for the report's machine-readable form.
fn ascii_data_to_json(stream: &super::AsciiDataRestated) -> Value {
    Value::Object(vec![
        (
            "object".to_owned(),
            Value::text(format!("{} {}", stream.object, stream.generation)),
        ),
        ("stage".to_owned(), Value::text(stream.stage.clone())),
        (
            "length".to_owned(),
            Value::Integer(i64::try_from(stream.encoded).unwrap_or(i64::MAX)),
        ),
    ])
}

/// One stream written as the bytes this reader decoded from its damaged data, for the report's
/// machine-readable form (ADR 3522).
fn damaged_data_to_json(stream: &super::DamagedDataRestated) -> Value {
    Value::Object(vec![
        (
            "object".to_owned(),
            Value::text(format!("{} {}", stream.object, stream.generation)),
        ),
        ("stage".to_owned(), Value::text(stream.stage.clone())),
        ("damage".to_owned(), Value::text(stream.damage.to_owned())),
        (
            "length".to_owned(),
            Value::Integer(i64::try_from(stream.encoded).unwrap_or(i64::MAX)),
        ),
    ])
}

/// One damaged font program removed, for the JSON report (ADR 9815).
fn unshown_program_to_json(program: &super::UnshownProgramRemoved) -> Value {
    Value::Object(vec![
        (
            "object".to_owned(),
            Value::text(format!("{} {}", program.object, program.generation)),
        ),
        (
            "fonts".to_owned(),
            Value::Array(
                program
                    .fonts
                    .iter()
                    .map(|(object, generation)| Value::text(format!("{object} {generation}")))
                    .collect(),
            ),
        ),
        ("stage".to_owned(), Value::text(program.stage.clone())),
        ("damage".to_owned(), Value::text(program.damage.to_owned())),
        (
            "decoded".to_owned(),
            Value::Integer(i64::try_from(program.decoded).unwrap_or(i64::MAX)),
        ),
    ])
}

/// One Type 3 width written, for the JSON report (`doc/adr/2907`).
fn type3_width_to_json(written: &super::RestatedType3Width) -> Value {
    let object = |id: ObjectId| Value::text(format!("{} {}", id.number, id.generation));
    Value::Object(vec![
        ("font".to_owned(), written.font.map_or(Value::Null, object)),
        ("glyph".to_owned(), Value::text(written.glyph.clone())),
        ("procedure".to_owned(), object(written.procedure)),
        ("written_at".to_owned(), object(written.written_at)),
        ("operator".to_owned(), Value::text(written.operator.clone())),
        ("was".to_owned(), Value::text(written.was.clone())),
        ("width".to_owned(), Value::Number(written.width)),
    ])
}

/// One run written as the number this reader draws, for the report's machine-readable form.
fn run_to_json(written: &super::WrittenRun) -> Value {
    let integer = |value: usize| Value::Integer(i64::try_from(value).unwrap_or(i64::MAX));
    Value::Object(vec![
        (
            "pages".to_owned(),
            Value::Array(written.pages.iter().copied().map(integer).collect()),
        ),
        (
            "object".to_owned(),
            Value::text(format!(
                "{} {}",
                written.object.number, written.object.generation
            )),
        ),
        (
            "run".to_owned(),
            Value::text(super::as_drawn::spelled(&written.run)),
        ),
        (
            "number".to_owned(),
            Value::text(super::as_drawn::spelled(&written.number)),
        ),
    ])
}

fn restated_page_to_json(restated: &super::RestatedPage) -> Value {
    let rect = |sides: [f64; 4]| Value::Array(sides.iter().copied().map(Value::Number).collect());
    Value::Object(vec![
        (
            "page".to_owned(),
            Value::Integer(i64::try_from(restated.page).unwrap_or(i64::MAX)),
        ),
        ("factor".to_owned(), Value::Number(restated.factor)),
        (
            "user_unit_was".to_owned(),
            Value::Number(restated.user_unit_was),
        ),
        (
            "user_unit_now".to_owned(),
            Value::Number(restated.user_unit_now),
        ),
        (
            "boxes".to_owned(),
            Value::Array(
                restated
                    .boxes
                    .iter()
                    .map(|(entry, was, now)| {
                        Value::Object(vec![
                            ("entry".to_owned(), Value::text((*entry).to_owned())),
                            ("was".to_owned(), rect(*was)),
                            ("now".to_owned(), rect(*now)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// One removed page boundary entry, with what a reader computed for it before and after.
///
/// The two rectangles are what says whether the removal cost anything: equal means
/// §14.11.2.1 had already made the entry its intersection with the media box and no reader used
/// what it said (`doc/adr/1210`).
fn boundary_to_json(removed: &super::RemovedBoundary) -> Value {
    let rect = |sides: [f32; 4]| {
        Value::Array(
            sides
                .iter()
                .map(|side| Value::Number(f64::from(*side)))
                .collect(),
        )
    };
    Value::Object(vec![
        (
            "page".to_owned(),
            Value::Integer(i64::try_from(removed.page).unwrap_or(i64::MAX)),
        ),
        ("entry".to_owned(), Value::text(removed.entry.to_owned())),
        ("removed".to_owned(), Value::Bool(removed.removed)),
        ("was".to_owned(), rect(removed.was)),
        ("now".to_owned(), rect(removed.now)),
        (
            "costs_nothing".to_owned(),
            Value::Bool(removed.costs_nothing()),
        ),
    ])
}

/// One page drawn with its transfer functions and without them: `outcome` is `unchanged`,
/// `changed` with the two counts, or `not-drawn` with the reason.
fn drawn_twice_to_json(page: &super::PageDrawnTwice) -> Value {
    use super::WithoutTheFunction::{Changed, NotDrawn, Unchanged};
    let mut out = vec![("page".to_owned(), Value::count(page.page))];
    match page.found {
        Unchanged => out.push(("outcome".to_owned(), Value::text("unchanged"))),
        Changed { pixels, of } => {
            out.push(("outcome".to_owned(), Value::text("changed")));
            out.push(("pixels".to_owned(), Value::count(pixels)));
            out.push(("of".to_owned(), Value::count(of)));
        }
        NotDrawn(why) => {
            out.push(("outcome".to_owned(), Value::text("not-drawn")));
            out.push(("why".to_owned(), Value::text(why)));
        }
    }
    Value::Object(out)
}

/// One removed transfer function: the graphics state it went from and what it said.
fn transfer_to_json(removed: &super::RemovedTransferFunction) -> Value {
    Value::Object(vec![
        (
            "state".to_owned(),
            Value::text(format!(
                "{} {}",
                removed.state.number, removed.state.generation
            )),
        ),
        (
            "statement".to_owned(),
            Value::text(removed.statement.clone()),
        ),
    ])
}

/// Who signed, and whether the certificate says so or only the file (ADR 11111).
pub(super) fn signer_named(name: &SignerName) -> String {
    match name {
        SignerName::Certificate(name) => format!("{name} (named by the certificate)"),
        SignerName::Dictionary(name) => {
            format!("{name} (named by /Name alone, which no certificate here bears out)")
        }
    }
}

/// One signature of the source, in one line: where, who, when, and what verifying it found.
///
/// `doc/pdf-a-conversion-limits.md` section 3.6's line, worded without the word *valid* for the
/// reason `pdf_signature::signature` gives: what was checked is that the value, the certificate and
/// the bytes belong together, and not who the signer is.
pub(super) fn describe_signature(signature: &SourceSignature) -> String {
    use std::fmt::Write as _;
    let mut out = signature.at.to_string();
    out.push_str(if signature.timestamp {
        ", a document timestamp"
    } else if signature.permitted.is_some() {
        ", a certification signature"
    } else {
        ", a signature"
    });
    if let Some(name) = &signature.name {
        let _ = write!(out, " by {}", signer_named(name));
    }
    if let Some(stated) = &signature.stated_name {
        let _ = write!(out, ", whom /Name calls {stated:?}");
    }
    if let Some(when) = &signature.signed_at {
        let _ = write!(out, " at {when}");
    }
    if let Some(reason) = &signature.reason {
        let _ = write!(out, ", stating the reason {reason:?}");
    }
    for (what, said) in signature.stated.each() {
        let _ = write!(out, "; {}, not verified here: {said}", what.to_lowercase());
    }
    if let Some(permitted) = &signature.permitted {
        let _ = write!(
            out,
            ", whose DocMDP entry had every processor permit {permitted} and nothing else"
        );
    }
    let _ = write!(
        out,
        ": over the source, {}; {}; {}",
        signature.coverage, signature.integrity, signature.authenticity
    );
    out
}

/// The signature decision and each signature, worded for a refusal a person reads.
pub(super) fn describe_signatures(signed: &SignatureDecision) -> String {
    let mut out = describe(&signed.decision, signed.changed, false);
    for signature in &signed.each {
        out.push_str("; ");
        out.push_str(&describe_signature(signature));
    }
    out
}

/// One list of removed annotations under the cause they were removed for, where it has any.
fn write_removed(out: &mut String, removed: &[&RemovedAnnotation], cause: &str) {
    use std::fmt::Write as _;
    if removed.is_empty() {
        return;
    }
    let drew = removed
        .iter()
        .filter(|removed| removed.appearance.is_some())
        .count();
    let _ = writeln!(
        out,
        "  {} annotation(s) removed {cause}, {drew} of which drew marks the page no longer \
         carries:",
        removed.len()
    );
    for removed in removed {
        let _ = write!(
            out,
            "      a {} annotation on page {}, which {}",
            removed.subtype,
            removed.page.saturating_add(1),
            if removed.appearance.is_some() {
                "had a normal appearance"
            } else {
                "drew nothing of its own"
            }
        );
        let _ = match removed.flags {
            Some(flags) => write!(out, ", whose F was {flags}"),
            None => Ok(()),
        };
        // ADR 8942: the marks a `preserve` row's second step took are named with the reason.
        let _ = match &removed.marks_not_kept {
            Some(because) => writeln!(out, "; its marks were not kept, because {because}"),
            None => writeln!(out),
        };
    }
}

/// One decision, worded for a person.
pub(super) fn describe_decision(decided: &Decided, repeated: bool) -> String {
    let described = describe(&decided.decision, decided.changed, repeated);
    match decided.in_this_file {
        Some(cost) => format!("{described}\n      in this file: {cost}"),
        None => described,
    }
}

/// One decision, worded for a person, wherever it was taken.
fn describe(decision: &Decision, changed: usize, repeated: bool) -> String {
    match decision {
        Decision::Mechanical(rewrite) => {
            format!(
                "changed, losing nothing: {} ({} done)",
                rewrite.describe(),
                changed
            )
        }
        Decision::Stated {
            rewrite,
            reinterprets,
        } => {
            let sentence = if repeated {
                "the same interpretation as above"
            } else {
                reinterprets
            };
            format!(
                "changed, stating an interpretation the standard defines: {} ({} done)\n      {}",
                rewrite.describe(),
                changed,
                sentence
            )
        }
        Decision::Authorised { losses, rewrite } => format!(
            "changed with your authorisation: {} — {} ({} done)",
            rewrite.describe(),
            losses.describe(),
            changed
        ),
        // Every loss the rewrite incurs is named, and the flag for each: one decision is
        // authorised whole or not at all (`doc/adr/2262`).
        Decision::Unauthorised { losses, rewrite } => format!(
            "not done, because it loses something nobody authorised: {} — {}; \
             {} allows it",
            rewrite.describe(),
            losses.describe(),
            losses
                .iter()
                .map(|loss| format!("--authorise {}", loss.word()))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        // The cause follows on a line of its own, so the sentence stays the line it always was
        // and the program that failed, and how, is named under it (ADR 6653).
        Decision::Refused(because) => match because.cause() {
            Some(cause) => format!("refused: {}\n      stopped on {cause}", because.sentence()),
            None => format!("refused: {}", because.sentence()),
        },
        Decision::Configured {
            kind,
            rewrite,
            warns,
        } => format!(
            "changed, because this configuration answered it with `{}`: {} ({} done)\n      {}",
            kind.word(),
            rewrite.describe(),
            changed,
            warns
        ),
    }
}

impl SignatureDecision {
    /// The signatures and the decision as JSON.
    fn to_json(&self) -> Value {
        let mut fields = vec![
            ("decision".to_owned(), Value::text(self.decision.word())),
            ("changed".to_owned(), Value::count(self.changed)),
        ];
        match &self.decision {
            Decision::Authorised { losses, rewrite }
            | Decision::Unauthorised { losses, rewrite } => {
                fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
                fields.push(("loss".to_owned(), Value::text(losses.words())));
                fields.push(("loses".to_owned(), Value::text(losses.describe())));
            }
            Decision::Refused(because) => {
                fields.push(("because".to_owned(), Value::text(because.word())));
                fields.push(("reason".to_owned(), Value::text(because.sentence())));
                if let Some(cause) = because.cause() {
                    fields.push(("cause".to_owned(), Value::text(cause.to_string())));
                }
            }
            Decision::Mechanical(rewrite)
            | Decision::Stated { rewrite, .. }
            | Decision::Configured { rewrite, .. } => {
                fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
            }
        }
        fields.push((
            "each".to_owned(),
            Value::Array(self.each.iter().map(signature_to_json).collect()),
        ));
        Value::Object(fields)
    }
}

/// One signature of the source as JSON.
fn signature_to_json(signature: &SourceSignature) -> Value {
    Value::Object(vec![
        ("reached".to_owned(), Value::text(signature.reached.word())),
        ("at".to_owned(), Value::text(signature.at.to_string())),
        (
            "name".to_owned(),
            signature
                .name
                .as_ref()
                .map_or(Value::Null, |name| Value::text(name.text())),
        ),
        (
            "named_by".to_owned(),
            match &signature.name {
                Some(SignerName::Certificate(_)) => Value::text("certificate"),
                Some(SignerName::Dictionary(_)) => Value::text("Name"),
                None => Value::Null,
            },
        ),
        (
            "stated_name".to_owned(),
            signature
                .stated_name
                .as_ref()
                .map_or(Value::Null, |name| Value::text(name.clone())),
        ),
        (
            "signed_at".to_owned(),
            signature
                .signed_at
                .as_ref()
                .map_or(Value::Null, |when| Value::text(when.clone())),
        ),
        (
            "reason".to_owned(),
            signature
                .reason
                .as_ref()
                .map_or(Value::Null, |reason| Value::text(reason.clone())),
        ),
        ("timestamp".to_owned(), Value::Bool(signature.timestamp)),
        (
            "stated_and_not_verified".to_owned(),
            Value::Object(
                signature
                    .stated
                    .each()
                    .into_iter()
                    .map(|(what, said)| (what.to_owned(), Value::text(said)))
                    .collect(),
            ),
        ),
        (
            "permitted".to_owned(),
            signature
                .permitted
                .as_ref()
                .map_or(Value::Null, |permitted| Value::text(permitted.clone())),
        ),
        (
            "byte_range".to_owned(),
            Value::text(signature.coverage.clone()),
        ),
        (
            "digest".to_owned(),
            Value::text(signature.integrity.clone()),
        ),
        (
            "verification".to_owned(),
            Value::text(signature.authenticity.clone()),
        ),
    ])
}

/// A verdict's notes as JSON: each erratum's issue number and the sentence (ADR 3605).
fn notes_json(noted: &[pdf_archive::Note]) -> Value {
    Value::Array(
        noted
            .iter()
            .map(|note| {
                Value::Object(vec![
                    (
                        "issue".to_owned(),
                        note.issue
                            .map_or(Value::Null, |issue| Value::count(issue as usize)),
                    ),
                    ("says".to_owned(), Value::text(note.says)),
                ])
            })
            .collect(),
    )
}

impl Decided {
    /// One decision as JSON.
    fn to_json(&self) -> Value {
        let mut fields = vec![
            ("requirement".to_owned(), Value::text(self.requirement)),
            ("clause".to_owned(), Value::text(self.citation.clone())),
            ("asks".to_owned(), Value::text(self.asks)),
            ("places".to_owned(), Value::count(self.places)),
            ("decision".to_owned(), Value::text(self.decision.word())),
            ("changed".to_owned(), Value::count(self.changed)),
        ];
        if !self.objects.is_empty() {
            fields.push(("objects".to_owned(), records::objects_json(&self.objects)));
        }
        if let Some(again) = &self.again {
            let mut second = vec![("decision".to_owned(), Value::text(again.decision.word()))];
            second.push(("changed".to_owned(), Value::count(again.changed)));
            second.extend(decision_fields(&again.decision));
            second.push(("objects".to_owned(), records::objects_json(&again.objects)));
            fields.push(("second_conversion".to_owned(), Value::Object(second)));
        }
        if !self.noted.is_empty() {
            fields.push(("notes".to_owned(), notes_json(&self.noted)));
        }
        if let Some(cost) = self.in_this_file {
            fields.push(("in_this_file".to_owned(), Value::text(cost)));
        }
        if let Some(tolerated) = &self.tolerated {
            fields.push(("tolerated".to_owned(), tolerated.to_json()));
        }
        fields.extend(decision_fields(&self.decision));
        Value::Object(fields)
    }
}

/// What a decision carries beside its word, as JSON fields.
fn decision_fields(decision: &Decision) -> Vec<(String, Value)> {
    let mut fields = Vec::new();
    match decision {
        Decision::Mechanical(rewrite) => {
            fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
        }
        Decision::Stated {
            rewrite,
            reinterprets,
        } => {
            fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
            fields.push(("reinterprets".to_owned(), Value::text(*reinterprets)));
        }
        Decision::Authorised { losses, rewrite } | Decision::Unauthorised { losses, rewrite } => {
            fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
            fields.push(("loss".to_owned(), Value::text(losses.words())));
            fields.push(("loses".to_owned(), Value::text(losses.describe())));
        }
        Decision::Refused(because) => {
            fields.push(("because".to_owned(), Value::text(because.word())));
            fields.push(("reason".to_owned(), Value::text(because.sentence())));
            if let Some(cause) = because.cause() {
                fields.push(("cause".to_owned(), Value::text(cause.to_string())));
            }
        }
        Decision::Configured {
            kind,
            rewrite,
            warns,
        } => {
            fields.push(("rewrite".to_owned(), Value::text(rewrite.word())));
            fields.push(("remedy".to_owned(), Value::text(kind.word())));
            fields.push(("warns".to_owned(), Value::text(*warns)));
        }
    }
    fields
}

impl NotChecked {
    /// One of the validator's unchecked rows, carried across.
    pub(super) fn of(judgement: &Judgement) -> Self {
        Self {
            requirement: judgement.id,
            citation: judgement.citation.clone(),
            because: match judgement.outcome {
                Outcome::Unchecked(why) => why,
                // `Report::unchecked` yields only `Outcome::Unchecked`, so this arm is
                // unreachable; it names the bug rather than panicking.
                _ => "the validator reported no reason",
            },
        }
    }

    /// One unchecked requirement as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.requirement)),
            ("clause".to_owned(), Value::text(self.citation.clone())),
            ("not_checked_because".to_owned(), Value::text(self.because)),
        ])
    }
}

impl Achieved {
    /// The output's verdict as JSON.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("conforms".to_owned(), Value::Bool(self.conforms)),
            ("checked".to_owned(), Value::count(self.checked)),
            (
                "still_failing".to_owned(),
                Value::Array(
                    self.still_failing
                        .iter()
                        .map(|id| Value::text(*id))
                        .collect(),
                ),
            ),
            (
                "regressions".to_owned(),
                Value::Array(self.regressions.iter().map(|id| Value::text(*id)).collect()),
            ),
            (
                "unjudged_writings".to_owned(),
                Value::Array(
                    self.unjudged_writings
                        .iter()
                        .map(UnjudgedWriting::to_json)
                        .collect(),
                ),
            ),
            ("cuts".to_owned(), cuts_json(&self.cuts)),
        ])
    }
}

impl UnjudgedWriting {
    /// One row's unjudged writings as JSON, each object as `"<number> <generation> R"`.
    fn to_json(&self) -> Value {
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.requirement)),
            (
                "objects".to_owned(),
                Value::Array(
                    self.objects
                        .iter()
                        .map(|id| Value::text(format!("{} {} R", id.number, id.generation)))
                        .collect(),
                ),
            ),
            ("cut_short".to_owned(), Value::Bool(self.cut_short)),
        ])
    }
}

impl Departed {
    /// One departure as JSON.
    fn to_json(&self) -> Value {
        let (outcome, claimed, left) = match &self.outcome {
            DepartureOutcome::Applied { claimed } => ("applied", Some(*claimed), None),
            DepartureOutcome::LeftInPlace { file, .. } => {
                ("left-in-place", None, Some(file.clone()))
            }
        };
        Value::Object(vec![
            ("requirement".to_owned(), Value::text(self.requirement)),
            ("clause".to_owned(), Value::text(self.citation.clone())),
            (
                "media_types".to_owned(),
                Value::Array(
                    self.media_types
                        .iter()
                        .map(|it| Value::text(it.clone()))
                        .collect(),
                ),
            ),
            (
                "relationships".to_owned(),
                Value::Array(
                    self.relationships
                        .iter()
                        .map(|it| Value::text(it.clone()))
                        .collect(),
                ),
            ),
            ("reason".to_owned(), Value::text(self.reason.clone())),
            ("outcome".to_owned(), Value::text(outcome)),
            (
                "claims_conformance".to_owned(),
                claimed.map_or(Value::Null, Value::Bool),
            ),
            (
                "left_in_place".to_owned(),
                left.map_or(Value::Null, Value::text),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::{Decision, describe};
    use crate::decision::Because;

    /// The sentence a refused requirement gives.
    const STOPPED: &str = "a step stopped";

    /// ADR 6653: a refusal carrying its cause keeps its sentence as the line it was, and names the
    /// program that failed, and how, on the line under it; one without a cause reads as before.
    #[test]
    fn a_refusal_names_the_program_that_stopped_it_under_its_sentence() {
        let error = pdf_syntax::Document::open(b"not a PDF".to_vec()).expect_err("no header");
        let caused = Decision::Refused(Because::not_built_yet_from(STOPPED, error.clone()));
        assert_eq!(
            describe(&caused, 0, false),
            format!("refused: {STOPPED}\n      stopped on the file as written: {error}")
        );
        let plain = Decision::Refused(Because::NotBuiltYet(STOPPED));
        assert_eq!(describe(&plain, 0, false), format!("refused: {STOPPED}"));
        assert_eq!(caused.word(), plain.word());
    }
}
