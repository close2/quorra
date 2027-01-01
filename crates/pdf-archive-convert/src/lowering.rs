//! A source stating PDF 2.0 or later, written at PDF/A-2: what it holds past ISO 32000-1, and whether each
//! of those is restated in ISO 32000-1's terms (ADR 4718, ADR 4774, ADR 4775, ADR 4814, ADR 4815).
//!
//! ISO 19005-2 section 6.1.2 admits a `%PDF-1.n` header and section 5.1 asks the file to meet
//! ISO 32000-1, while the same section says the version number decides nothing about conformance.
//! So a source whose header or catalog states PDF 2.0 is written at part 2 exactly where nothing
//! in it is PDF 2.0's but what a PDF 1.7 reader reads alike. `pdf_archive::version_survey` says
//! what in the file is past ISO 32000-1; this module decides, of each, whether it is a
//! restatement:
//!
//! - **The header and the catalog's `/Version`** are the version number itself. Written `1.7`,
//!   the source's first line kept in `xmpMM:History` and the report as ADR 3748 keeps a 1.8 one
//!   ([`super::header::history`]).
//! - **The structure namespaces** (`/Namespaces` in the structure tree root, `/NS` on an element)
//!   are kept, because ISO 32000-1 does not forbid a key it does not define. What changes is how
//!   `/S` is read: §14.8.6.1 has an element stating no namespace read in the default namespace,
//!   which is the PDF 1.7 one, through `/RoleMap`, and a PDF 1.7 reader reads every element so.
//!   Where that reading ends at the same standard type the element's own namespace and its role
//!   maps end at, and the type is one the PDF 1.7 namespace defines, a PDF 1.7 reader reads the
//!   element as its producer stated it: ISO/TS 32005 clause 5.3's types common to both namespaces
//!   are such types, and so is a PDF 2.0 type the document's own `/RoleMapNS` maps to a PDF 1.7
//!   one that `/RoleMap` states too. Where only the namespace states that mapping, `/RoleMap`
//!   gains it where the entry changes no other element's reading (ADR 4814). An element a PDF 1.7
//!   reader still reads as no standard type is kept at the loss `unmapped-structure-type` at 2b
//!   and 2u and refused at 2a (ADR 4815); one it reads as another standard type is refused.
//! - **A page's `/OutputIntents`** (ISO 32000-2 Table 31, PDF 2.0) is written on the catalog,
//!   whose `/OutputIntents` ISO 32000-1 defines, where every page states the same array and the
//!   catalog states none, and taken off the pages: §14.11.5 has a page's own intent used for that
//!   page, so an intent every page states is the one every page is read under either way. Where
//!   the pages differ, or the catalog states an array of its own, moving it would change what some
//!   page means, and the key is refused with that reason (ADR 6869).
//! - **An annotation's `/BM /Normal`** (ISO 32000-2 Table 166, PDF 2.0) is taken off: the same
//!   row makes `Normal` the blend mode of an annotation stating none, so nothing drawn changes.
//!   Any other blend mode, which a PDF 1.7 reader would paint as `Normal`, goes into the
//!   annotation's appearance, where that reader knows it (ADR 11613, `super::annotation_blends`).
//! - **A go-to action's `/SD`** (ISO 32000-2 Table 202, PDF 2.0) is taken off where the `/D`
//!   beside it names the same page and the same view: §12.3.2.3 has a structure destination
//!   "behave identically to a destination" on the page its element identifies, so every reader
//!   goes where a PDF 2.0 reader went. Where the two differ, or a structure destination stands
//!   with no `/D` beside it, the key is refused with that reason (ADR 6893).
//! - **A graphics state's `/UseBlackPtComp /Default`** (Table 57, PDF 2.0) is taken off where
//!   every graphics state stating the key states `Default`: Table 51 makes `Default` the
//!   parameter's initial value, and §8.6.5.9 leaves `Default` to the processor, which is what a
//!   PDF 1.7 reader does. `ON` and `OFF` decide a conversion a PDF 1.7 reader leaves to itself,
//!   and are refused (ADR 6894).
//! - **An output intent's `/DestOutputProfileRef`** (Table 401, PDF 2.0) is taken off where the
//!   same intent embeds its `/DestOutputProfile`, ADR 2083's statement: the profile its colours
//!   are referred to is in the file either way (ADR 6896).
//! - **A graphics state's `/HTO`** (Table 57, PDF 2.0) is taken off at the loss `halftone`: it
//!   places a press's screen, and nothing a screen shows moves without it (ADR 2034). The header's
//!   decision asks the loss of the operator's authorisations as a row asks its own, and refuses the
//!   file naming it where they do not grant it (ADR 6917). Where the row granting the loss states
//!   it, the appended page lists each graphics state the key is taken off (ADR 6949).
//! - **The associated files** — `/AF` in the catalog or a structure element, and `/AFRelationship`
//!   and `/Thumb` in a file specification — are kept byte for byte at the loss
//!   `associated-file-relationship`: ISO 32000-1 does not forbid a key it does not define and a
//!   PDF 1.7 reader draws every page the same, while what it does not read is which attached file
//!   is the document's source or data, and the attachment's thumbnail (Q2332, ADR 7029). The same
//!   keys anywhere else are not among the owner's answer, and stay refused.
//! - **What no PDF/A-2 file holds** — the encryption dictionary, the requirements array, and an
//!   annotation ISO 19005-2 section 6.3.1 keeps out — is not read at all: its own requirement refuses it or writes the
//!   file without it, so the header has nothing of it to answer for (ADR 6853, ADR 6895).
//! - **A destination naming a structure element** is written as the destination on its page, which
//!   §12.3.2.3 has it behave identically to ([`super::structure_destinations`], ADR 11583).
//! - **Any other key**, and one of the above where its own answer does not hold, is kept as it is at
//!   the loss `later-construct`: a PDF 2.0 reader reads the file as before, and a PDF 1.7 reader
//!   passes over the key (ADR 11581).
//! - **Anything else** - a value or an object ISO 32000-1's own key does not admit - is named and
//!   refused, the construct rather than the version (ADR 4718's fourth decision).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use pdf_archive::version_survey::{Construct, VersionSurvey};
use pdf_archive::{Examination, Level, Part, Target};
use pdf_model::destination::Destination;
use pdf_model::structure::{Child, StandardNamespace, StandardType, Tree};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Version};

use super::{Loss, Losses};

/// Why a source stating PDF 2.0 is not written at PDF/A-2 where the survey stopped at its bound.
pub(super) const SURVEY_STOPPED: &str = "this document states PDF 2.0 or later, and the survey of what it \
     holds past ISO 32000-1 stopped at its bound before it had read the whole file, so nothing says \
     the file is ISO 32000-1's; PDF/A-2 requires a %PDF-1.n header (ISO 19005-2 section 6.1.2) over \
     a file that meets ISO 32000-1 (section 5.1), and PDF/A-4 admits this one";

/// Why a source stating PDF 2.0 is not written at PDF/A-2 where it holds a construct no
/// restatement reaches.
pub(super) const PAST_ISO_32000_1: &str = "this document states PDF 2.0 or later and holds constructs ISO \
     32000-1 does not define, each named in the report's past_iso_32000_1; PDF/A-2 requires a \
     %PDF-1.n header (ISO 19005-2 section 6.1.2) over a file that meets ISO 32000-1 (section 5.1), \
     and this converter restates only the version, and structure namespaces a PDF 1.7 reader reads \
     alike or as no standard type (doc/adr/4718, doc/adr/4815); PDF/A-4 admits its header";

/// Why a source stating PDF 2.0 is not written at PDF/A-2a where an element's type reaches no
/// type ISO 32000-1 defines.
pub(super) const UNMAPPED_AT_LEVEL_A: &str = "this document states PDF 2.0 or later and holds structure \
     elements whose namespace's type no mapping in the file brings to a standard type ISO 32000-1 \
     defines, each named in the report's past_iso_32000_1; PDF/A-2a requires every non-standard \
     structure type to be mapped to the nearest functionally equivalent standard type in the role \
     map (ISO 19005-2 section 6.7.3.4), which nothing in the file states and this converter does \
     not choose (doc/adr/4718); PDF/A-2b and 2u admit the file at the loss \
     unmapped-structure-type, and PDF/A-4 admits its header";

/// The role map entries the document's own namespaces state and its `/RoleMap` does not, and
/// the object they are written into (ADR 4814).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NamespaceRoles {
    /// The object whose dictionary holds the role map: the structure tree root where the map is
    /// written inside it or is absent, or the map itself where the root names it by reference.
    pub(super) at: ObjectId,
    /// Whether `at` is the root, whose `/RoleMap` entry is the dictionary to extend.
    pub(super) in_the_root: bool,
    /// Each element type and the PDF 1.7 standard type its namespace maps it to.
    pub(super) entries: BTreeMap<String, String>,
}

/// The output intents every page states, written on a catalog that states none (ADR 6869).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LiftedIntents {
    /// The array every page states, each entry as the pages write it.
    pub(super) entries: Vec<Object>,
    /// The page objects whose own `/OutputIntents` is taken off.
    pub(super) pages: BTreeSet<ObjectId>,
    /// How many pages state it, for the report.
    places: usize,
}

/// What the survey and the structure reading found, for one document.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Lowering {
    /// Whether the survey read the whole file and the structure walk every element.
    complete: bool,
    /// Constructs past ISO 32000-1 a PDF 1.7 reader reads alike, kept: the namespace keys.
    kept: Vec<(String, usize)>,
    /// What a namespace's `/RoleMapNS` states and `/RoleMap` gains, with how many elements each
    /// entry reaches (ADR 4814).
    roles: Option<NamespaceRoles>,
    /// How many elements each entry of [`Self::roles`] reaches, for the report.
    mapped: BTreeMap<String, usize>,
    /// Element types a PDF 1.7 reader reads as no standard type and no mapping in the file can
    /// bring to one: the loss `unmapped-structure-type` at 2b and 2u, refused at 2a (ADR 4718's
    /// third decision, ADR 4815).
    unmapped: Vec<(String, usize)>,
    /// The associated-file keys, kept at the loss `associated-file-relationship` (ADR 7029).
    associated: Vec<(String, usize)>,
    /// The pages' output intents, written on the catalog (ADR 6869).
    lifted: Option<LiftedIntents>,
    /// The annotations whose `/BM /Normal` is taken off, with how many places the survey read
    /// it at (ADR 6870).
    normal_blends: Option<(BTreeSet<ObjectId>, usize)>,
    /// The annotations whose `/BM` names another mode, which their appearance is painted in.
    carried_blends: BTreeMap<ObjectId, Name>,
    /// The keys taken off the objects stating them, each with how many places the survey read
    /// it at (ADRs 6893, 6894, 6896).
    removals: Vec<Removal>,
    /// The page each destination naming a structure element is written with, and how many places
    /// the survey read such a one at (ADR 11583).
    destinations: Option<(super::structure_destinations::AsPages, usize)>,
    /// Keys past ISO 32000-1 nothing above answers, kept at the loss `later-construct` (ADR 11581).
    later: Vec<(String, usize)>,
    /// Constructs past ISO 32000-1 no restatement here reaches.
    refused: Vec<(String, usize)>,
}

/// A key PDF 2.0 added that a part-2 conversion takes off every object stating it, where each
/// value restates what a PDF 1.7 reader does without the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Removed {
    /// A go-to action's `/SD` beside a `/D` naming the same page and view (ADR 6893).
    StructureDestination,
    /// A graphics state's `/UseBlackPtComp /Default` (ADR 6894).
    DefaultCompensation,
    /// An output intent's `/DestOutputProfileRef` beside its embedded profile (ADR 6896).
    ProfileReference,
    /// A graphics state's `/HTO`, at the loss `halftone` (ADR 6917).
    HalftoneOrigin,
}

/// One [`Removed`] key, and the objects it is taken off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Removal {
    /// Which key.
    pub(super) removed: Removed,
    /// The objects stating it.
    pub(super) objects: BTreeSet<ObjectId>,
    /// How many places the survey read it at, for the report.
    places: usize,
}

impl Lowering {
    /// Why the document cannot be written with a `%PDF-1.7` header at `level`; `None` where it
    /// can, at no loss or at [`Self::losses`]'s.
    pub(super) fn refusal(&self, level: Level) -> Option<&'static str> {
        if !self.complete {
            Some(SURVEY_STOPPED)
        } else if !self.refused.is_empty() {
            Some(PAST_ISO_32000_1)
        } else if !self.unmapped.is_empty() && level == Level::A {
            Some(UNMAPPED_AT_LEVEL_A)
        } else {
            None
        }
    }

    /// The losses a `%PDF-1.7` header over this document takes, for the header's decision to ask
    /// of the operator's authorisations (ADR 6917): `unmapped-structure-type` where the lowering
    /// keeps an element a PDF 1.7 reader reads as no standard type, `associated-file-relationship`
    /// where it keeps an associated-file key (ADR 7029), and each loss a key taken off costs.
    /// Empty where the header is refused outright, since then no loss is asked.
    pub(super) fn losses(&self) -> Losses {
        if !self.complete || !self.refused.is_empty() {
            return Losses::default();
        }
        let unmapped = (!self.unmapped.is_empty()).then_some(Loss::UnmappedStructureType);
        let associated = (!self.associated.is_empty()).then_some(Loss::AssociatedFileRelationship);
        self.removals
            .iter()
            .filter_map(|removal| removal.removed.loss())
            .chain(unmapped)
            .chain(associated)
            .chain((!self.later.is_empty()).then_some(Loss::LaterConstruct))
            .fold(Losses::default(), Losses::with)
    }

    /// Each type a PDF 1.7 reader reads as no standard type, with how many elements are of it:
    /// what the loss `unmapped-structure-type` keeps, for the appended page (ADR 4942).
    pub(super) fn unmapped(&self) -> &[(String, usize)] {
        &self.unmapped
    }

    /// The role map entries the document's namespaces state, where any are written.
    pub(super) fn namespace_roles(&self) -> Option<&NamespaceRoles> {
        self.roles.as_ref()
    }

    /// The output intents every page states, where the catalog is to state them instead.
    pub(super) fn lifted_intents(&self) -> Option<&LiftedIntents> {
        self.lifted.as_ref()
    }

    /// The annotations whose `/BM /Normal` is taken off.
    pub(super) fn normal_blends(&self) -> Option<&BTreeSet<ObjectId>> {
        self.normal_blends
            .as_ref()
            .map(|(annotations, _)| annotations)
    }

    /// The annotations whose `/BM` goes into their appearance, each with the mode it names.
    pub(super) const fn carried_blends(&self) -> &BTreeMap<ObjectId, Name> {
        &self.carried_blends
    }

    /// The page each destination naming a structure element is written with, where there is one.
    pub(super) fn destinations(&self) -> Option<&super::structure_destinations::AsPages> {
        self.destinations.as_ref().map(|(pages, _)| pages)
    }

    /// The keys taken off the objects stating them.
    pub(super) fn removals(&self) -> &[Removal] {
        &self.removals
    }

    /// The report's lines: every construct, how many places hold it, and what was done.
    pub(super) fn lines(&self) -> Vec<String> {
        let refused = self.refused.iter().map(|(construct, places)| {
            format!("{construct} ({places}): no restatement reaches it")
        });
        let unmapped = self.unmapped.iter().map(|(element, places)| {
            format!(
                "a structure element of type {element} ({places}): kept with its namespace, and a \
                 PDF 1.7 reader reads it as no standard type, since no mapping in the file brings \
                 it to one ISO 32000-1 defines; what it means is read only by a PDF 2.0 reader \
                 (the loss unmapped-structure-type)"
            )
        });
        let mapped = self
            .roles
            .iter()
            .flat_map(|roles| roles.entries.iter())
            .map(|(from, to)| {
                let places = self.mapped.get(from).copied().unwrap_or(0);
                format!(
                    "a structure element of type {from} ({places}): /RoleMap states /{from} /{to}, \
                     the mapping its namespace's /RoleMapNS states, so a PDF 1.7 reader reads it \
                     as the {to} its producer mapped it to"
                )
            });
        let reading = if self.unmapped.is_empty() {
            "a PDF 1.7 reader reads every element's type alike"
        } else {
            "a PDF 1.7 reader reads every other element's type alike"
        };
        let kept = self.kept.iter().map(move |(construct, places)| {
            format!(
                "{construct} ({places}): kept, since ISO 32000-1 does not forbid a key it does not \
                 define and {reading}"
            )
        });
        let associated = self.associated.iter().map(|(construct, places)| {
            format!(
                "{construct} ({places}): kept byte for byte, since ISO 32000-1 does not forbid a \
                 key it does not define and a PDF 1.7 reader draws every page the same; what it \
                 does not read is which attached file is the document's source or data, nor the \
                 attachment's thumbnail (the loss associated-file-relationship)"
            )
        });
        let lifted = self.lifted.iter().map(|lifted| {
            format!(
                "{PAGE_OUTPUT_INTENTS} ({}): written on the catalog, which states no OutputIntents \
                 array of its own, and taken off the pages, since every page states the same array \
                 and a page's own output intent is the one its page is read under (ISO 32000-2 \
                 14.11.5)",
                lifted.places
            )
        });
        let blends = self.normal_blends.iter().map(|(_, places)| {
            format!(
                "an annotation's /BM /Normal ({places}): taken off, since an annotation stating no \
                 /BM is painted in the Normal blend mode (ISO 32000-2 Table 166)"
            )
        });
        let carried = self.carried_blends.len();
        let carried = (carried > 0).then(|| {
            format!(
                "an annotation's /BM naming another blend mode than Normal ({carried}): written into \
                 the annotation's appearance, which a PDF 1.7 reader composites the same (ISO 32000-1 \
                 12.5.5 and 11.4.8)"
            )
        });
        let removals = self.removals.iter().map(|removal| {
            format!(
                "{} ({}): {}",
                removal.removed.named(),
                removal.places,
                removal.removed.why()
            )
        });
        let destinations = self.destinations.iter().map(|(_, places)| {
            format!(
                "a destination naming a structure element ({places}): written as the destination on \
                 the page that element identifies, which it behaves identically to (ISO 32000-2 \
                 12.3.2.3)"
            )
        });
        let later = self.later.iter().map(|(construct, places)| {
            format!(
                "{construct} ({places}): kept as it is, since ISO 32000-1 does not forbid a key it \
                 does not define; what it says is read by a PDF 2.0 reader and not by a PDF 1.7 \
                 one (the loss later-construct)"
            )
        });
        refused
            .chain(destinations)
            .chain(later)
            .chain(unmapped)
            .chain(mapped)
            .chain(lifted)
            .chain(blends)
            .chain(carried)
            .chain(removals)
            .chain(associated)
            .chain(kept)
            .collect()
    }
}

/// The memo [`Document::derived`] keeps, so that the deciding and the writing ask once.
#[derive(Default)]
struct Memo(OnceLock<Arc<Lowering>>);

/// The lowering of one document, read once.
pub(super) fn of(document: &Document) -> Arc<Lowering> {
    let memo = document.derived::<Memo>();
    Arc::clone(memo.0.get_or_init(|| Arc::new(read(document))))
}

/// The catalog as a part-2 conversion of a PDF 2.0 source writes it, as far as its output intents
/// go: stating the pages' array where [`LiftedIntents`] lifts one, so that the output intent a
/// conversion prepares reads the profile those entries already name, as it would the catalog's
/// own (ADR 6869).
pub(super) fn catalog_as_lowered(
    document: &Document,
    target: Target,
    catalog: &Dictionary,
) -> Dictionary {
    let mut lowered = catalog.clone();
    if target.part() == Part::Two
        && document.version().is_some_and(answers)
        && catalog.get("OutputIntents").is_none()
        && let Some(lifted) = of(document).lifted_intents()
    {
        lowered.insert(
            Name::new(&b"OutputIntents"[..]),
            Object::Array(lifted.entries.clone().into()),
        );
    }
    lowered
}

/// Whether a version is one this module answers for at part 2: 2.0 or later.
///
/// A version past ISO 32000-2's is a number no standard defines, over a file this reader read as
/// PDF 2.0. What the survey finds of PDF 2.0 is answered as in a 2.0 file, and a key no standard
/// defines is one ISO 32000-1 does not forbid and every reader passes over (ADR 11581).
pub(super) fn answers(stated: Version) -> bool {
    stated.major >= Version::SUPPORTED.major
}

/// Reads the survey and the structure.
fn read(document: &Document) -> Lowering {
    // The level decides nothing the survey reads; the examination only carries it. The part
    // does: what no PDF/A-2 file holds is left to the requirement whose subject it is.
    let exam = Examination::new(document, Target::Two(Level::B));
    let survey = VersionSurvey::of_what_part_two_admits(&exam);
    let mut lowering = Lowering {
        complete: survey.is_complete(),
        ..Lowering::default()
    };
    let mut namespaces = Vec::new();
    let mut blends = Vec::new();
    let mut destinations = 0usize;
    for (construct, places) in survey.constructs() {
        if is_namespace_key(construct) {
            namespaces.push((construct.to_string(), places));
        } else if is_annotation_blend_mode(construct) {
            blends.push((construct.to_string(), places));
        } else if is_associated_file_key(construct) {
            lowering.associated.push((construct.to_string(), places));
        } else if let Some(removed) = Removed::of(construct) {
            match removed.objects(document, places) {
                Ok(objects) => lowering.removals.push(Removal {
                    removed,
                    objects,
                    places,
                }),
                Err(why) => lowering.later.push((format!("{construct}, {why}"), places)),
            }
        } else if super::structure_destinations::is_one(construct) {
            destinations = destinations.saturating_add(places);
        } else if is_page_output_intents(construct) {
            match LiftedIntents::of(document) {
                Ok(lifted) => lowering.lifted = Some(lifted),
                Err(why) => lowering.later.push((format!("{construct}, {why}"), places)),
            }
        } else if matches!(construct, Construct::Key { .. }) {
            lowering.later.push((construct.to_string(), places));
        } else {
            lowering.refused.push((construct.to_string(), places));
        }
    }
    if !blends.is_empty() {
        let read: usize = blends.iter().map(|(_, places)| *places).sum();
        match annotation_blends(document, read) {
            Ok((normal, carried)) => {
                lowering.normal_blends = (!normal.is_empty()).then(|| {
                    let places = normal.len();
                    (normal, places)
                });
                lowering.carried_blends = carried;
            }
            Err(why) => lowering.later.extend(
                blends
                    .into_iter()
                    .map(|(construct, places)| (format!("{construct}, {why}"), places)),
            ),
        }
    }
    if destinations > 0 {
        match super::structure_destinations::AsPages::of(document) {
            Some(pages) => lowering.destinations = Some((pages, destinations)),
            None => lowering.refused.push((
                "a structure destination, in a document of no page it could name".to_owned(),
                destinations,
            )),
        }
    }
    if namespaces.is_empty() {
        return lowering;
    }
    let Some(readings) = Readings::of(document) else {
        lowering.complete = false;
        return lowering;
    };
    if readings.otherwise.is_empty() {
        lowering.kept = namespaces;
        lowering.unmapped = readings.unmapped.into_iter().collect();
        lowering.mapped = readings.mapped_places;
        lowering.roles = readings.roles;
    } else {
        lowering.refused.extend(namespaces);
        lowering
            .refused
            .extend(readings.otherwise.into_iter().map(|(element, places)| {
                (
                    format!(
                        "a structure element of type {element}, which a PDF 1.7 reader reads as \
                         another standard type"
                    ),
                    places,
                )
            }));
    }
    lowering
}

impl Removed {
    /// The key a construct names, where it is one this module takes off.
    fn of(construct: &Construct) -> Option<Self> {
        let Construct::Key { object, key } = construct else {
            return None;
        };
        match (*object, key.as_str()) {
            ("ActionGoTo", "SD") => Some(Self::StructureDestination),
            ("GraphicsStateParameter", "UseBlackPtComp") => Some(Self::DefaultCompensation),
            ("OutputIntents", "DestOutputProfileRef") => Some(Self::ProfileReference),
            ("GraphicsStateParameter", "HTO") => Some(Self::HalftoneOrigin),
            _ => None,
        }
    }

    /// The rewrite that takes the key off.
    pub(super) fn rewrite(self) -> super::Rewrite {
        match self {
            Self::StructureDestination => super::Rewrite::StructureDestinationRemoved,
            Self::DefaultCompensation => super::Rewrite::DefaultCompensationRemoved,
            Self::ProfileReference => super::Rewrite::ProfileReferenceBesideEmbeddedRemoved,
            Self::HalftoneOrigin => super::Rewrite::HalftoneOriginRemoved,
        }
    }

    /// What taking the key off loses, where a reader does without it something other than what
    /// it did with it.
    pub(super) fn loss(self) -> Option<Loss> {
        match self {
            Self::StructureDestination | Self::DefaultCompensation | Self::ProfileReference => None,
            Self::HalftoneOrigin => Some(Loss::Halftone),
        }
    }

    /// The key, without its solidus.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::StructureDestination => "SD",
            Self::DefaultCompensation => "UseBlackPtComp",
            Self::ProfileReference => "DestOutputProfileRef",
            Self::HalftoneOrigin => "HTO",
        }
    }

    /// The row whose statement entry says what taking the key off loses, where it loses one: the
    /// appended page states a key the header takes in that row's words, under the header's
    /// requirement (ADR 6949).
    pub(super) fn stated_as(self) -> Option<&'static str> {
        match self {
            Self::StructureDestination | Self::DefaultCompensation | Self::ProfileReference => None,
            Self::HalftoneOrigin => Some(super::halftones::ORIGIN_SITE),
        }
    }

    /// How the report names what is taken off.
    fn named(self) -> &'static str {
        match self {
            Self::StructureDestination => "a go-to action's /SD",
            Self::DefaultCompensation => "a graphics state's /UseBlackPtComp /Default",
            Self::ProfileReference => "an output intent's /DestOutputProfileRef",
            Self::HalftoneOrigin => "a graphics state's /HTO",
        }
    }

    /// Why taking it off changes nothing a reader does, or what it loses, for the report.
    fn why(self) -> &'static str {
        match self {
            Self::StructureDestination => {
                "taken off, since the D beside it names the same page and view, and a structure \
                 destination behaves as a destination on the page its element identifies (ISO \
                 32000-2 12.3.2.3)"
            }
            Self::DefaultCompensation => {
                "taken off, since Default is the parameter's initial value and leaves black point \
                 compensation to the processor, as a PDF 1.7 reader leaves it (ISO 32000-2 Table \
                 51, 8.6.5.9)"
            }
            Self::ProfileReference => {
                "taken off, since the same intent embeds its DestOutputProfile, so the profile its \
                 colours are referred to is in the file (doc/adr/2083)"
            }
            Self::HalftoneOrigin => {
                "taken off at the loss halftone, since a halftone origin places a press's screen \
                 and nothing a screen shows moves without it (doc/adr/2034)"
            }
        }
    }

    /// How the file's history names what is taken off.
    pub(super) fn history(self) -> &'static str {
        match self {
            Self::StructureDestination => {
                "; a go-to action's /SD is taken off where the D beside it names the same page \
                 and view (doc/adr/6893)"
            }
            Self::DefaultCompensation => {
                "; a graphics state's /UseBlackPtComp /Default, the parameter's initial value, is \
                 taken off (doc/adr/6894)"
            }
            Self::ProfileReference => {
                "; an output intent's /DestOutputProfileRef is taken off where the intent embeds \
                 its profile (doc/adr/6896)"
            }
            Self::HalftoneOrigin => {
                "; a graphics state's halftone origin /HTO is taken off at the loss halftone \
                 (doc/adr/6917)"
            }
        }
    }

    /// The objects stating the key, where every one restates what a PDF 1.7 reader does without
    /// it and they are as many as the survey read the key at; otherwise why the key stays.
    ///
    /// The objects are read from the cross-reference table, so an object written inside another
    /// is not among them; where the survey read the key at more places than that, the key stays
    /// refused rather than half taken off.
    fn objects(self, document: &Document, read: usize) -> Result<BTreeSet<ObjectId>, &'static str> {
        let pages = pdf_model::Pages::new(document);
        let mut objects = BTreeSet::new();
        for number in document.xref().object_numbers() {
            let id = document.defined_id(number);
            let object = document.get(id);
            let Some(dict) = object.as_dict() else {
                continue;
            };
            if dict.get(self.key()).is_none() || !self.holder(document, dict) {
                continue;
            }
            self.restates(document, &pages, dict)?;
            objects.insert(id);
        }
        if objects.len() == read {
            Ok(objects)
        } else {
            Err(KEY_NOT_ALL_IN_OBJECTS)
        }
    }

    /// Whether a dictionary stating the key is of the type the survey read it in: a go-to
    /// action for `/SD`, since §12.3.2.4's destination dictionary may state one too.
    fn holder(self, document: &Document, dict: &Dictionary) -> bool {
        match self {
            Self::StructureDestination => document
                .get_key(dict, "S")
                .as_name()
                .is_some_and(|kind| kind.as_bytes() == b"GoTo"),
            Self::DefaultCompensation | Self::ProfileReference | Self::HalftoneOrigin => true,
        }
    }

    /// Whether one object's value restates what a PDF 1.7 reader does without the key.
    fn restates(
        self,
        document: &Document,
        pages: &pdf_model::Pages<'_>,
        dict: &Dictionary,
    ) -> Result<(), &'static str> {
        match self {
            Self::StructureDestination => same_place(document, pages, dict),
            Self::DefaultCompensation => {
                if document
                    .get_key(dict, "UseBlackPtComp")
                    .as_name()
                    .is_some_and(|value| value.as_bytes() == b"Default")
                {
                    Ok(())
                } else {
                    Err(COMPENSATION_STATED)
                }
            }
            Self::ProfileReference => {
                if matches!(
                    document.get_key(dict, "DestOutputProfile"),
                    Object::Stream(_)
                ) {
                    Ok(())
                } else {
                    Err(NO_PROFILE_EMBEDDED)
                }
            }
            // Every value places a press's screen alike: what goes is the loss, not a value.
            Self::HalftoneOrigin => Ok(()),
        }
    }
}

/// Whether a go-to action's `/SD` and `/D` name the same page and the same view.
///
/// ISO 32000-2 §12.3.2.3:
///
/// > The structure element shall be used to identify the page to which the content belongs and,
/// > using that page, the structure destination shall behave identically to a destination.
///
/// So a structure destination is its page, found by the clause's algorithm
/// ([`Destination::page_index`]), and Table 149's view of it. Where `/D` names that page and that
/// view, a PDF 2.0 reader, which Table 202 has prefer `/SD`, and a PDF 1.7 reader, which reads
/// only `/D`, go to the same place, and nothing a reader does is lost with `/SD`.
fn same_place(
    document: &Document,
    pages: &pdf_model::Pages<'_>,
    action: &Dictionary,
) -> Result<(), &'static str> {
    let Some(page_destination) = action.get("D") else {
        return Err(NO_PAGE_DESTINATION);
    };
    let read = |entry: &Object| {
        Destination::read(document, entry).and_then(|destination| {
            Some((destination.page_index(document, pages)?, destination.view))
        })
    };
    let structure = action.get("SD").and_then(read);
    match (structure, read(page_destination)) {
        (Some(structure), Some(page)) if structure == page => Ok(()),
        _ => Err(STRUCTURE_DESTINATION_ELSEWHERE),
    }
}

/// Why a removable key stays refused where an object stating it is not one of its own.
const KEY_NOT_ALL_IN_OBJECTS: &str = "which some object the cross-reference table does not list \
     states, one written inside another or read by the survey under more than one type, so this \
     conversion cannot say it takes off every one";

/// Why a go-to action's `/SD` stays refused where its `/D` names another page or view.
const STRUCTURE_DESTINATION_ELSEWHERE: &str = "whose structure destination this reader does not \
     read as the page and view the D beside it names, and a PDF 2.0 reader should go to the \
     structure destination (ISO 32000-2 Table 202) where a PDF 1.7 reader goes to D";

/// Why a go-to action's `/SD` stays refused where no `/D` stands beside it.
const NO_PAGE_DESTINATION: &str = "beside which no D names a page destination, so nothing in the \
     action says where a PDF 1.7 reader goes (ISO 32000-1 Table 199)";

/// Why a graphics state's `/UseBlackPtComp` stays refused where it states `ON` or `OFF`.
const COMPENSATION_STATED: &str = "which states ON or OFF, deciding whether a CIE-based colour \
     conversion compensates for black point, which a PDF 1.7 reader decides for itself (ISO \
     32000-2 8.6.5.9)";

/// Why an output intent's `/DestOutputProfileRef` stays refused where the intent embeds no profile.
const NO_PROFILE_EMBEDDED: &str = "in an output intent embedding no DestOutputProfile, so the \
     reference names the one profile its colours are referred to";

/// Whether a construct is one of the associated-file keys the owner's answer to Q2332 keeps at the
/// loss `associated-file-relationship` (ADR 7029): §14.13's `/AF` in the catalog (Table 29) or a
/// structure element (Table 355), and Table 43's `/AFRelationship` and `/Thumb` in a file
/// specification. Each is ISO 32000-2's "(PDF 2.0)" key, and a PDF 1.7 reader passes over it.
fn is_associated_file_key(construct: &Construct) -> bool {
    matches!(
        construct,
        Construct::Key { object: "Catalog" | "StructElem", key } if key == "AF"
    ) || matches!(
        construct,
        Construct::Key { object: "FileSpecification", key }
            if key == "AFRelationship" || key == "Thumb"
    )
}

/// Whether a construct is Table 166's annotation `/BM`, which PDF 2.0 added.
fn is_annotation_blend_mode(construct: &Construct) -> bool {
    matches!(
        construct,
        Construct::Key { object, key } if object.starts_with("Annot") && key == "BM"
    )
}

/// The annotations whose `/BM` names the mode they are painted in without it, and the ones whose
/// appearance takes the mode they name, where the two are as many as the survey read the key at;
/// otherwise why the key stays.
///
/// ISO 32000-2 §12.5.2, Table 166's `/BM` row:
///
/// > If this key is not present, blending shall take place using the Normal blend mode.
///
/// So an annotation stating `/Normal` is painted as one stating nothing, and taking the key off
/// changes nothing drawn; `Compatible` is the same mode (§11.3.5's Table 134). Another blend mode is
/// one a PDF 1.7 reader, which knows no annotation `/BM`, would paint as `Normal`, and the
/// appearance takes it (`super::annotation_blends`). The annotations are those the pages'
/// `/Annots` list; where the survey read the key at more places than that, one it reached
/// elsewhere would keep it, and the key stays refused rather than half taken off.
fn annotation_blends(
    document: &Document,
    read: usize,
) -> Result<(BTreeSet<ObjectId>, BTreeMap<ObjectId, Name>), &'static str> {
    let mut normal = BTreeSet::new();
    let mut carried = BTreeMap::new();
    for page in pdf_model::Pages::new(document)
        .every()
        .into_iter()
        .flatten()
    {
        let listed = document.get_key(&page.dict, "Annots");
        for entry in listed.as_array().map_or(&[][..], |entries| entries) {
            let annotation = document.resolve(entry);
            let Some(dict) = annotation.as_dict() else {
                continue;
            };
            let Some(mode) = dict.get("BM") else {
                continue;
            };
            let Some(id) = entry.as_reference() else {
                return Err(BLEND_IN_NO_OBJECT);
            };
            let mode = document.resolve(mode);
            let mode = mode
                .as_name()
                .filter(|name| super::sites::BLEND_MODES.contains(&name.as_bytes()))
                .ok_or(BLEND_UNDEFINED)?;
            // A pop-up window is drawn from no appearance (§12.5.6.14), so its mode paints nothing.
            if matches!(mode.as_bytes(), b"Normal" | b"Compatible")
                || is_of(document, dict, b"Popup")
            {
                normal.insert(id);
                continue;
            }
            let streams = super::annotation_blends::streams_of(document, dict);
            // ISO 19005-2 section 6.3.3 asks an appearance of every other annotation without one, which
            // this conversion constructs, and excepts a link, whose border every reader draws itself.
            if streams.is_empty() && is_of(document, dict, b"Link") {
                return Err(BLEND_OF_A_BORDER);
            }
            let placed = streams.iter().all(|stream| {
                document.get(*stream).as_stream().is_some_and(|stream| {
                    super::annotation_blends::appearance_box(document, &stream.dict).is_some()
                })
            });
            if !placed {
                return Err(BLEND_NOT_PLACED);
            }
            carried.insert(id, mode.clone());
        }
    }
    if normal.len().saturating_add(carried.len()) == read {
        Ok((normal, carried))
    } else {
        Err(BLEND_NOT_ALL_LISTED)
    }
}

/// Whether an annotation is of the subtype `subtype`.
fn is_of(document: &Document, annotation: &Dictionary, subtype: &[u8]) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == subtype)
}

/// Why an annotation's `/BM` stays refused where it names no blend mode.
const BLEND_UNDEFINED: &str = "which names no blend mode ISO 32000-2 11.3.5 defines, so there is \
     none to write into the annotation's appearance";

/// Why a link's `/BM` stays refused where the link has no appearance.
const BLEND_OF_A_BORDER: &str = "which a link states that has no appearance, so its border is drawn \
     by the reader and no stream of this file can hold the blend mode";

/// Why an annotation's `/BM` stays refused where an appearance's box is not known.
const BLEND_NOT_PLACED: &str = "which an annotation states whose appearance has no box of some area \
     that its /BBox and /Matrix give (ISO 32000-2 12.5.5), so a form around it has no place";

/// Why an annotation's `/BM` stays refused where the annotation is not an object of its own.
const BLEND_IN_NO_OBJECT: &str = "in an annotation written inside its page's Annots array rather \
     than as an object of its own, whose entry this conversion has no object to take off";

/// Why an annotation's `/BM` stays refused where some annotation stating it is listed by no page.
const BLEND_NOT_ALL_LISTED: &str = "which an annotation no page's Annots array lists states, or \
     which the survey read under more than one annotation type, so this conversion cannot say it \
     takes off every one";

/// How the report names a page's `/OutputIntents`, as [`Construct`]'s display writes it.
const PAGE_OUTPUT_INTENTS: &str = "the key /OutputIntents in a PageObject";

/// Whether a construct is Table 31's page `/OutputIntents`, which PDF 2.0 added.
fn is_page_output_intents(construct: &Construct) -> bool {
    matches!(
        construct,
        Construct::Key { object: "PageObject", key } if key == "OutputIntents"
    )
}

impl LiftedIntents {
    /// The array every page states, where the catalog states none; otherwise why it stays on the
    /// pages.
    ///
    /// ISO 32000-2 §14.11.5:
    ///
    /// > If a PDF processor chooses to respect output intents, then when processing a page that
    /// > has an associated (page-level) output intent, that page-level output intent shall be
    /// > used.
    ///
    /// So a page reads its own array and the catalog's is read only by a page stating none. Where
    /// every page states one array and the catalog none, the catalog stating it instead leaves
    /// every page read under the same intents, which is what the move needs: the producer's
    /// statement, at the place a PDF 1.7 reader reads one. The arrays are compared as written,
    /// entry by entry, so two pages naming different objects of equal content are two arrays.
    fn of(document: &Document) -> Result<Self, &'static str> {
        let catalog = document.catalog().map_err(|_| NO_CATALOG_TO_STATE_IT)?;
        if catalog.get("OutputIntents").is_some() {
            return Err(CATALOG_STATES_ITS_OWN);
        }
        let mut entries: Option<Vec<Object>> = None;
        let mut pages = BTreeSet::new();
        for page in pdf_model::Pages::new(document).every() {
            let Some((page, id)) = page.and_then(|page| page.id.map(|id| (page, id))) else {
                return Err(NOT_EVERY_PAGE_AN_OBJECT);
            };
            let Some(array) = document
                .get_key(&page.dict, "OutputIntents")
                .as_array()
                .map(<[Object]>::to_vec)
            else {
                return Err(NOT_EVERY_PAGE_STATES_IT);
            };
            match &entries {
                Some(first) if *first != array => return Err(PAGES_STATE_DIFFERENT_ARRAYS),
                Some(_) => {}
                None => entries = Some(array),
            }
            pages.insert(id);
        }
        let entries = entries.ok_or(NOT_EVERY_PAGE_STATES_IT)?;
        Ok(Self {
            entries,
            places: pages.len(),
            pages,
        })
    }
}

/// Why a page's `/OutputIntents` stays refused where the catalog states an array of its own.
const CATALOG_STATES_ITS_OWN: &str = "which the catalog's own OutputIntents array would replace \
     for that page if it were taken off it, since a page's array is used for its page in place \
     of the catalog's (ISO 32000-2 14.11.5)";

/// Why a page's `/OutputIntents` stays refused where a page states none.
const NOT_EVERY_PAGE_STATES_IT: &str = "which not every page states, so a catalog stating it \
     would give the pages stating none an output intent their producer did not give them \
     (ISO 32000-2 14.11.5)";

/// Why a page's `/OutputIntents` stays refused where the pages state different arrays.
const PAGES_STATE_DIFFERENT_ARRAYS: &str = "whose arrays differ from page to page, and the \
     catalog states one array for every page (ISO 32000-2 14.11.5)";

/// Why a page's `/OutputIntents` stays refused where a page is not an object of its own.
const NOT_EVERY_PAGE_AN_OBJECT: &str = "on pages one of which is not an object of its own, \
     whose entry this conversion has no object to take off";

/// Why a page's `/OutputIntents` stays refused where the catalog cannot be read.
const NO_CATALOG_TO_STATE_IT: &str = "in a document whose catalog this reader cannot read, so \
     there is no catalog to state it on";

/// Whether a construct is one of the two keys §14.8.6 adds for structure namespaces.
fn is_namespace_key(construct: &Construct) -> bool {
    matches!(
        construct,
        Construct::Key { object: "StructTreeRoot", key } if key == "Namespaces"
    ) || matches!(
        construct,
        Construct::Key { object: "StructElem", key } if key == "NS"
    )
}

/// How a PDF 1.7 reader reads every element stating a namespace, sorted by what the lowering
/// does about it.
///
/// The PDF 1.7 reading is the element's `/S` in the default namespace through `/RoleMap`, which
/// is the element read with its `/NS` taken away (§14.8.6.1); the stated reading is
/// [`Tree::mapped_role`] of the element as written, which follows its namespace's `/RoleMapNS`
/// (§14.8.6.2). The two agree where both end at one standard type and the PDF 1.7 namespace
/// defines it. Where they do not, there are three cases (ADR 4814, ADR 4815):
///
/// - the stated reading ends at a PDF 1.7 type and the PDF 1.7 reading at none: `/RoleMap` can
///   carry the producer's own mapping, and does where writing it changes no other element's
///   reading — no element stating no namespace has the same `/S`, no role map entry already names
///   it as a key or a target, and every namespaced element of that `/S` maps to the same type,
///   none of them to no PDF 1.7 type;
/// - the PDF 1.7 reading ends at no standard type and no such entry can be written: unmapped;
/// - the PDF 1.7 reading ends at another standard type: read otherwise, and refused, since a PDF
///   1.7 reader would then read the element as a type its producer did not state.
#[derive(Default)]
struct Readings {
    /// The role map entries to write, and where.
    roles: Option<NamespaceRoles>,
    /// How many elements each written entry reaches.
    mapped_places: BTreeMap<String, usize>,
    /// Types a PDF 1.7 reader reads as no standard type, by the name stated, with how many.
    unmapped: BTreeMap<String, usize>,
    /// Types a PDF 1.7 reader reads as another standard type, with how many.
    otherwise: BTreeMap<String, usize>,
}

impl Readings {
    /// The readings of one document; `None` where the tree is past the walk's bound.
    fn of(document: &Document) -> Option<Self> {
        let mut readings = Self::default();
        let Some(tree) = Tree::of(document) else {
            return Some(readings);
        };
        let walk = tree.walk(document);
        if walk.truncated {
            return None;
        }
        // Each `/S` a namespaced element would have `/RoleMap` carry, with every type its
        // namespaces map it to and how many elements state it.
        let mut wanted: BTreeMap<String, (BTreeSet<String>, usize)> = BTreeMap::new();
        // Each `/S` an entry would change the reading of: one an element stating no namespace
        // states, and one an element of a namespace that maps it to no PDF 1.7 type does.
        let mut read_elsewhere = BTreeSet::new();
        for (_, child) in &walk.items {
            let Child::Element(element) = child else {
                continue;
            };
            let stated_name = document
                .get_key(element, "S")
                .as_name()
                .map_or_default(|name| String::from_utf8_lossy(&name.0).into_owned());
            if element.get("NS").is_none() {
                read_elsewhere.insert(stated_name);
                continue;
            }
            let stated = tree.mapped_role(document, element);
            let mut without = element.clone();
            without.remove("NS");
            let read = tree.mapped_role(document, &without);
            // A PDF 1.7 reader knows only the PDF 1.7 namespace's types: a name the PDF 2.0
            // namespace alone defines is no standard type to it.
            let in_pdf_1_7 =
                |standard: &StandardType| standard.defined_in(StandardNamespace::Pdf1_7);
            let ends = stated
                .standard
                .as_ref()
                .ok()
                .filter(|ends| in_pdf_1_7(ends));
            match (
                ends,
                read.standard.as_ref().ok().filter(|read| in_pdf_1_7(read)),
            ) {
                (Some(ends), Some(read)) if ends == read => {}
                (Some(_), None) => {
                    let entry = wanted.entry(stated_name).or_default();
                    entry.0.insert(stated.name.clone());
                    entry.1 = entry.1.saturating_add(1);
                }
                (None, None) => {
                    tally(&mut readings.unmapped, shown(&stated_name));
                    read_elsewhere.insert(stated_name);
                }
                (_, Some(_)) => {
                    tally(&mut readings.otherwise, shown(&stated.name));
                    read_elsewhere.insert(stated_name);
                }
            }
        }
        if wanted.is_empty() {
            return Some(readings);
        }
        let place = role_map_place(document);
        let held = place.as_ref().map(|(_, _, held)| held);
        let mut entries = BTreeMap::new();
        for (from, (targets, places)) in wanted {
            let writable = held.is_some_and(|held| !held.names(&from))
                && !read_elsewhere.contains(&from)
                && targets.len() == 1;
            match targets.into_iter().next() {
                Some(to) if writable => {
                    readings.mapped_places.insert(from.clone(), places);
                    entries.insert(from, to);
                }
                _ => {
                    let count = readings.unmapped.entry(shown(&from)).or_insert(0);
                    *count = count.saturating_add(places);
                }
            }
        }
        if let Some((at, in_the_root, _)) = place
            && !entries.is_empty()
        {
            readings.roles = Some(NamespaceRoles {
                at,
                in_the_root,
                entries,
            });
        }
        Some(readings)
    }
}

/// One more element of a type.
fn tally(counts: &mut BTreeMap<String, usize>, name: String) {
    let count = counts.entry(name).or_insert(0);
    *count = count.saturating_add(1);
}

/// A type's name as a report prints it.
fn shown(name: &str) -> String {
    if name.is_empty() {
        "(none)".to_owned()
    } else {
        name.to_owned()
    }
}

/// The names the structure tree root's `/RoleMap` already uses, as keys or as targets.
struct HeldRoles(BTreeSet<Vec<u8>>);

impl HeldRoles {
    /// Whether the map already names `name`: an entry for it would replace the producer's, or
    /// change the reading of a type the producer mapped to it.
    fn names(&self, name: &str) -> bool {
        self.0.contains(name.as_bytes())
    }
}

/// Where the role map is written — the structure tree root, or the map it names by reference —
/// whether that is the root, and the names the map already uses; `None` where the root is not an
/// object of its own or its `/RoleMap` is neither a dictionary nor a reference to one, which
/// leaves no place this conversion writes an entry into (`super::roles`'s rule).
fn role_map_place(document: &Document) -> Option<(ObjectId, bool, HeldRoles)> {
    let catalog = document.catalog().ok()?;
    let root = catalog.get("StructTreeRoot")?.as_reference()?;
    let root_dict = document.get(root);
    let root_dict = root_dict.as_dict()?;
    let (at, in_the_root) = match root_dict.get("RoleMap") {
        None | Some(Object::Dictionary(_)) => (root, true),
        Some(Object::Reference(map)) => (*map, false),
        Some(_) => return None,
    };
    let mut held = BTreeSet::new();
    match document.get_key(root_dict, "RoleMap") {
        Object::Dictionary(map) => {
            for (key, value) in map.iter() {
                held.insert(key.0.to_vec());
                if let Some(target) = value.as_name() {
                    held.insert(target.0.to_vec());
                }
            }
        }
        Object::Null => {}
        _ => return None,
    }
    Some((at, in_the_root, HeldRoles(held)))
}
