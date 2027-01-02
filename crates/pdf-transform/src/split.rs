//! `split` — one document into many, RFC 0002 section 6.1.
//!
//! The suite's first verb on a whole-file writer, and the first thing this project has written
//! that is a *new* document rather than an update to one somebody else made. What makes that
//! legal is `CLAUDE.md`'s redrawn exclusion (RFC 0002 section 11.1, ratified 2026-09-03, ADR 0816):
//! assembling documents from existing documents is in scope, and "every content stream in their
//! output is a producer's, carried byte for byte".
//!
//! # What a piece is
//!
//! A new file whose page tree is one flat `/Pages` node over the pages the piece names, in the
//! order it names them, each page object the source's own with two changes and no others:
//!
//! - **`/Parent` names the piece's page tree**, which Table 30 requires of every page and which
//!   cannot be the source's node, since that node is not coming along.
//! - **ISO 32000-2 §7.7.3.4's inheritable attributes are flattened onto the page.** The clause:
//!
//!   > If such an attribute is omitted from a page object, its value shall be inherited from an
//!   > ancestor node in the page tree.
//!
//!   Table 31 marks exactly four of a page's entries inheritable — `/Resources`, `/MediaBox`,
//!   `/CropBox` and `/Rotate` — and the ancestors that carried them are not coming along, so an
//!   attribute the source stated on one of them is written onto the page here. One the page
//!   states itself is left alone, because the clause makes inheritance what happens when the
//!   entry is *omitted*. The value is copied **unresolved**, so a `/Resources` several pages
//!   shared through one indirect object is still one object in the piece.
//!
//! Everything else in the page dictionary — its `/Contents`, its `/Annots`, its `/Group`, its
//! `/StructParents` — is the producer's, and reaches the output through the closure walk below
//! without being read for meaning.
//!
//! # The closure, and where it stops
//!
//! From each emitted page, every indirect reference is followed and the object it names is
//! copied, transitively. It stops at exactly one thing: **an object that is a page or a
//! page-tree node**. A reference to a page *of this piece* becomes that page's new number; a
//! reference to any other page becomes `null`, which is §7.3.10's own answer — "\[a]n indirect
//! reference to an undefined object … shall be treated as a reference to the null object" — and
//! is counted and warned about, because RFC 0002 section 6.1 requires that destinations pointing out of
//! the piece are "dropped with a warning (exit 3), not silently".
//! An annotation whose `/Dest` or go-to `/A` names such a page crosses without the entry instead,
//! since Table 149 states no destination whose page is null (`Piece::goes_outside`, ADR 8918).
//!
//! Without that stop a split would copy the whole document into every piece, since a page's
//! `/Parent` reaches the tree and the tree reaches every other page.
//!
//! The form's field tree is the other route to every page's objects — a widget's `/Parent`
//! reaches its field, and `/Fields` reaches every field — so the walk also refuses the fields
//! whose widgets all sit on pages the piece does not hold, and the widgets on those pages
//! (`crate::form_subset`, ADR 4023). Every field left behind is named in the report.
//!
//! # What a piece carries, and what it does not
//!
//! The catalog is synthesised. It carries `/Pages`, and the entries whose absence would change
//! what the pages *look like*: `/Version`, `/Lang`, `/ViewerPreferences`, `/PageLayout`,
//! `/PageMode`, §8.11's `/OCProperties`, §12.7.3's `/AcroForm`, §14.11.5's
//! `/OutputIntents` and — through `crate::structure` (ADR 0834) — §14.7's
//! `/StructTreeRoot` and `/MarkInfo`; and three that state something about the content that
//! crosses — `/URI`, `/Extensions` and `/NeedsRendering` (ADR 3970).
//!
//! It also carries RFC 0002 section 6.1's three document-level constructs (ADR 0862), and
//! `carry_navigation` holds the derivation of each: §12.3.3's outline pruned to the items that
//! reach the piece, §12.4.2's labels recomputed one entry per page, and §12.3.2.4's named
//! destinations subsetted to the ones that resolve inside it. §14.3.2's `/Metadata` packet crosses
//! with §14.3.3's `/Info`, and with it the PDF/UA claim the packet holds (ADR 4357). Everything
//! else the source catalog states — `/Threads`, `/Collection`, `/AF` and the rest of `NOT_CARRIED`, and any
//! key no table lists — is **not carried, and every one of them is named in a warning**, found by
//! difference against the piece's own catalog so that a construct nobody thought about is named
//! too.
//!
//! # Signatures
//!
//! A piece is a file no signature was computed over, so every signature field crosses without
//! its `/V`, named in a warning, and Table 225's bit 2 is cleared where none is left —
//! `pdf_syntax::serialize::Unsigning`, which every whole-file writer shares (ADRs 3969, 4236).
//!
//! # Encryption
//!
//! A piece of an encrypted document is **not encrypted**: the serializer emits no `/Encrypt`
//! (its module comment says why), and every object it is handed is plaintext because a
//! `pdf_syntax::Document` decrypts on load. That is a warning on every piece, by name, and
//! `--restrictions=on` is what refuses the operation outright before it starts.
//!
//! # Determinism and parallelism
//!
//! Pieces are independent, so they are written across rayon (RFC 0002 section 12: a transform is
//! throughput-first). The report is assembled in piece order whatever order the threads
//! finished in, and each piece's bytes are a function of its sources and its plan alone — RFC
//! 0002 section 9's first layer, with no flag and no clock.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write as _;
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::attachment::filing;
use pdf_model::destination::Destination;
use pdf_model::outline::{Item, Outline};
use pdf_model::page_label::PageLabels;
use pdf_model::page_tree_edit::inheritance;
use pdf_model::pdfua::{self, Claim, Unshown};
use pdf_model::retrieval::sections;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Assembly, AssemblyError, Form, Options, Unsigning};
use pdf_syntax::{Document, Version};
use rayon::prelude::{IndexedParallelIterator, IntoParallelRefIterator, ParallelIterator};

use crate::form_subset::{FormFields, FormSubset};
use crate::pattern::{Fill, Pattern};
use crate::range::Selection;
use crate::structure::{CarriedPage, Carry, Hierarchy, Host};
use crate::{
    Declined, Origin, Output, Protect, Refusal, Report, Sinks, Warning, page_resources, structure,
};

/// One document into many files.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitPlan {
    /// Which source.
    pub source: usize,
    /// Which pages, in which order.
    pub pages: Selection,
    /// How the selected pages are cut into pieces.
    pub pieces: Pieces,
    /// How the outputs are named.
    pub names: Pattern,
}

/// Where the cuts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pieces {
    /// One file per page — pdftk's `burst`, poppler's `pdfseparate`, and the default.
    EachPage,
    /// Pieces of this many pages, the last one shorter where the count does not divide —
    /// qpdf's `--split-pages=n`.
    Every(usize),
    /// One file per comma-separated group of the selection, which is RFC 0002 section 6.1's
    /// `--pages 1-3,7-end` writing two files.
    Groups,
    /// One file per §12.3.3 outline item at this depth or shallower — RFC 0002 section 6.1's
    /// `--at-bookmarks[=depth]`, with 1 naming the top-level items.
    ///
    /// `bookmark_cuts` states where a piece begins and `cut` states what runs to the next
    /// one.
    AtBookmarks(usize),
}

/// One piece of the split: the pages it holds, and the title of the item that begins it.
struct Cut {
    /// Its pages, as zero-based indices into the source.
    pages: Vec<usize>,
    /// Table 151's `/Title` of the outline item that cut it, for the pattern's `%t`. `None` for
    /// every other mode, and for the leading piece of an `--at-bookmarks` split.
    title: Option<String>,
}

/// How deep a page dictionary's own value tree is rewritten before the tail is dropped.
///
/// The parser's own `max_depth` is 256, so nothing it admitted is deeper; a page dictionary
/// deeper than this could only come from a synthesised object, and there are none here.
const MAX_DEPTH: usize = 257;

/// The catalog entries a piece carries, because a page drawn without them draws differently.
///
/// Nothing here names a page: `/OCProperties` names optional-content groups (§8.11.4.3) and
/// `/AcroForm` names fields, and both reach their own objects through the closure walk. The
/// list is short on purpose — an entry is here because it changes the marks, not because it
/// would be nice to keep.
///
/// **`/OutputIntents` is here on evidence rather than on foresight.** §14.11.5 makes an output
/// intent a statement about the *document*'s colour, and `pdf_model::content::colour` reads its
/// `/DestOutputProfile` to decide what a device colour means; two corpus documents drew
/// differently without it — `issue17671.pdf` and `issue20513.pdf`, the only two of the 974 that
/// state one on page one — which is the walk finding what the reading had missed. The clause
/// makes it the right entry to carry as well as the observed one: a piece's pages mark with the
/// colours the source's pages marked with, and the intent is what says so.
///
/// **Three entries are here because each is a statement about content that crosses**, and the
/// piece would otherwise mean less by it. Table 29's `/URI` is "\[a] URI dictionary containing
/// document-level information for URI (uniform resource identifier) actions", and §12.6.4.8's
/// `/Base` is what relative URI actions resolve against: the links cross, so the base they
/// resolve against does. §7.12's `/Extensions` names the developer extensions the document's
/// content uses, and the content crosses byte for byte. `/NeedsRendering` is a claim about
/// the `/XFA` packet, and crosses where `/AcroForm` carries the packet: not where the piece leaves
/// a field behind, whose data the packet holds (§K.1, [`carry_form`], ADR 8104).
const CARRIED: [&str; 11] = [
    "Version",
    "Extensions",
    "Lang",
    "ViewerPreferences",
    "PageLayout",
    "PageMode",
    "OCProperties",
    "AcroForm",
    "OutputIntents",
    "URI",
    "NeedsRendering",
];

/// The catalog entries a piece does not carry, each named in a warning where the source has one.
///
/// This array is where the reason for each is recorded; **it is not what decides the warning**.
/// [`name_what_was_left`] warns about every source entry the piece's catalog does not state, by
/// difference, so an entry nobody listed — a later edition's, a producer's private key — is
/// named too rather than dropped in silence (ADR 3970). Table 29's closed list is the test's.
///
/// - `/Threads`, `/SpiderInfo`, `/Collection`, `/Legal`, `/Requirements` and
///   `/DPartRoot` are document-level constructs whose *subsetting* is a decision RFC 0002 §6.1
///   describes and this verb has not taken (doc/todo/57).
/// - `/Perms` and `/DSS` are §12.8's: a certification or usage-rights signature, and the
///   validation data for the document's signatures, neither of which survives a rewrite
///   ([`crate::signatures`]).
/// - `/OpenAction` and `/AA` are actions the source's producer attached to opening, closing,
///   saving and printing *that* file, and a piece is another file; a destination among them may
///   name a page the piece does not hold.
/// - `/PieceInfo` is §14.5's page-piece data, private to the producer that wrote it and dated
///   against the source's own modification date, which a piece does not carry.
/// - `/AF` is §14.13.2's association "with the PDF document as a whole", and a piece is not that
///   whole: the e-invoice or source data a document carries describes every page of it.
///
/// `/Outlines`, `/Names`, `/Dests` and `/PageLabels` are not on this list: they are carried by
/// [`carry_navigation`] (ADR 0862), which is where the three clauses that decide them are read,
/// and `/StructTreeRoot` and `/MarkInfo` are [`crate::structure`]'s.
const NOT_CARRIED: [&str; 12] = [
    "Threads",
    "SpiderInfo",
    "Collection",
    "Perms",
    "Legal",
    "Requirements",
    "DPartRoot",
    "DSS",
    "OpenAction",
    "AA",
    "PieceInfo",
    "AF",
];

/// The catalog entries some other part of this verb reconciles and reports on its own: an entry
/// among them that a piece does not state was found to have nothing to carry, and said so there.
const RECONCILED: [&str; 9] = [
    "Metadata",
    "Type",
    "Pages",
    "Outlines",
    "Names",
    "Dests",
    "PageLabels",
    "StructTreeRoot",
    "MarkInfo",
];

/// One piece's assembly, and the bookkeeping the walk needs.
struct Piece<'a> {
    /// The document being split.
    document: &'a Document,
    /// The object table being built.
    assembly: Assembly<'a>,
    /// Every page object the document has, so that the walk knows where to stop.
    all_pages: &'a BTreeSet<ObjectId>,
    /// This piece's pages, and the output number each was given.
    mine: Vec<(ObjectId, ObjectId)>,
    /// Objects whose contents have still to be reached.
    pending: VecDeque<ObjectId>,
    /// Objects that cross changed, and the slot each was given.
    to_rebuild: VecDeque<(ObjectId, ObjectId)>,
    /// How many references named a page outside the piece and became null.
    dropped: u64,
    /// Every page of the document by object, with its zero-based index, so that a destination
    /// can be placed ([`Destination::page_index_with`]).
    indices: &'a BTreeMap<ObjectId, usize>,
    /// This piece's pages, as zero-based indices into the source.
    held: &'a [usize],
    /// The annotations whose destination names a page outside the piece, which cross without it
    /// ([`Piece::goes_outside`]).
    cut_links: BTreeSet<ObjectId>,
    /// The document's structure hierarchy: an element that reaches no page of the piece is one
    /// the walk refuses outright, and every one that does was numbered by [`Carry::plan`].
    hierarchy: &'a Hierarchy,
    /// Whether the document states a §14.7 structure tree this piece is carrying.
    ///
    /// Asked by [`Piece::map`] from the first object the walk reaches, before [`Carry::plan`]
    /// has answered, so that an object stating Table 359's `/StructParent` crosses *replaced*
    /// and can have its key renumbered.
    tagged: bool,
    /// §14.7's carry, once planned.
    structure: Option<Carry>,
    /// The signature fields whose `/V` does not cross ([`crate::signatures`]).
    unsigned: &'a BTreeSet<ObjectId>,
    /// The form fields and widgets this piece's pages show (`doc/questions/A1227`, ADR 4023).
    form: FormSubset,
}

impl Piece<'_> {
    /// The new number for a source object, or `None` where the walk stops at it.
    fn map(&mut self, id: ObjectId) -> Option<ObjectId> {
        if let Some((_, placed)) = self.mine.iter().find(|(source, _)| *source == id) {
            return Some(*placed);
        }
        if self.form.prunes(id) {
            self.form.count_null();
            return None;
        }
        if let Some(already) = self.assembly.copied(0, id) {
            return Some(already);
        }
        if self.hierarchy.holds(id) || self.all_pages.contains(&id) || self.is_tree_node(id) {
            self.dropped = self.dropped.saturating_add(1);
            return None;
        }
        if self.goes_outside(id) {
            self.cut_links.insert(id);
        }
        // §14.7.5.4's third home. Table 359 puts `/StructParent` on "the stream dictionary of a
        // form or image XObject, or in an annotation dictionary", and its value is the key of
        // "this object's entry in the structural parent tree" — the *piece's* tree, so the
        // object crosses with its key restated rather than byte for byte.
        //
        // A signed field crosses rebuilt for the same reason: without its `/V` (§12.8.1). And a
        // field crosses rebuilt where some of its `/Kids` stay behind (ADR 4023).
        if self.unsigned.contains(&id)
            || self.cut_links.contains(&id)
            || self.form.kids_of(id).is_some()
            || (self.tagged && structure::states_a_key(self.document, &self.document.get(id)))
        {
            let placed = self.assembly.replace(0, id).ok()?;
            self.to_rebuild.push_back((id, placed));
            return Some(placed);
        }
        let placed = self.assembly.copy(0, id).ok()?;
        self.pending.push_back(id);
        Some(placed)
    }

    /// One object that crosses changed: §14.7.5.4's key restated in the piece's own parent tree,
    /// a signature field's `/V` removed (§12.8.1, [`crate::signatures`]), and a field's `/Kids`
    /// cut to the ones that cross (ADR 4023).
    ///
    /// A stream is the one object rebuilt that keeps its bytes — the dictionary is rewritten and
    /// the encoded data is the same `Arc` the source holds, never decoded and never re-encoded.
    fn rebuild(&mut self, id: ObjectId) -> Object {
        match self.document.get(id) {
            Object::Dictionary(dict) => {
                let mut out = dict.clone();
                if self.unsigned.contains(&id) {
                    out.remove("V");
                }
                if let Some(kids) = self.form.kids_of(id) {
                    out.insert(Name::new(&b"Kids"[..]), Object::Array(kids.to_vec().into()));
                }
                if self.cut_links.contains(&id) {
                    crate::merge::remove_destination(&mut out);
                }
                self.restate_structure_key(&mut out);
                self.carry(&Object::Dictionary(out), 0)
            }
            Object::Stream(stream) => {
                // Out of the source's §7.6 encryption, so out of its `/Crypt` stage too (ADR 3685).
                let mut dict =
                    pdf_syntax::serialize::carried_stream_dictionary(self.document, &stream.dict);
                self.restate_structure_key(&mut dict);
                let Object::Dictionary(dict) = self.carry(&Object::Dictionary(dict), 0) else {
                    return Object::Null;
                };
                Object::Stream(Arc::new(Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            }
            other => self.carry(&other, 0),
        }
    }

    /// Whether an object is an annotation whose destination names a page this piece does not
    /// hold, which crosses without the entry — the answer an outline item whose destination
    /// leaves the piece gets too ([`build_outline_item`]), and
    /// [`crate::merge::annotation_destination_page`] says why.
    fn goes_outside(&self, id: ObjectId) -> bool {
        crate::merge::annotation_destination_page(self.document, id, self.indices)
            .is_some_and(|index| !self.held.contains(&index))
    }

    /// §14.7.5.4's keys for one object, restated in the piece's own parent tree
    /// ([`structure::restate_keys`]).
    fn restate_structure_key(&mut self, dict: &mut Dictionary) {
        structure::restate_keys(self.document, 0, self.structure.as_mut(), dict);
    }

    /// Whether an object is a page-tree node, which the walk stops at for the same reason a page
    /// is: §7.7.3.2's `/Kids` reaches every other page in the document.
    fn is_tree_node(&self, id: ObjectId) -> bool {
        self.document
            .get_key_of(id, "Type")
            .as_ref()
            .and_then(Object::as_name)
            .is_some_and(|name| name.as_bytes() == b"Pages")
    }

    /// One value with every reference mapped into the piece's numbering.
    ///
    /// Used for the objects this verb *builds* — the emitted page dictionaries and the catalog —
    /// whose references must already be the output's. A copied object needs none of this: the
    /// serializer renumbers it, and answers §7.3.10's null for whatever the piece does not hold.
    fn carry(&mut self, value: &Object, depth: usize) -> Object {
        if depth >= MAX_DEPTH {
            return Object::Null;
        }
        match value {
            Object::Reference(id) => match self.map(*id) {
                Some(placed) => Object::Reference(placed),
                None => Object::Null,
            },
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.carry(item, depth.saturating_add(1)))
                    .collect(),
            ),
            Object::Dictionary(dict) => {
                let mut out = Dictionary::new();
                for (key, entry) in dict.iter() {
                    out.insert(key.clone(), self.carry(entry, depth.saturating_add(1)));
                }
                Object::Dictionary(out)
            }
            other => other.clone(),
        }
    }

    /// Copies everything the pending objects reach, transitively.
    ///
    /// The objects themselves cross verbatim, so this only has to *register* what they refer to;
    /// the serializer's own renumbering is what rewrites the references inside them, and what
    /// turns a reference to something never registered into null.
    fn drain(&mut self) {
        loop {
            if let Some((id, placed)) = self.to_rebuild.pop_front() {
                let rebuilt = self.rebuild(id);
                let _ = self.assembly.place(placed, rebuilt);
                continue;
            }
            let Some(id) = self.pending.pop_front() else {
                break;
            };
            let value = self.document.get(id);
            self.reach(&value, 0);
        }
    }

    /// Registers every object one value refers to.
    fn reach(&mut self, value: &Object, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        match value {
            Object::Reference(id) => {
                let _ = self.map(*id);
            }
            Object::Array(items) => {
                for item in items.iter() {
                    self.reach(item, depth.saturating_add(1));
                }
            }
            Object::Dictionary(dict) => {
                for (_, entry) in dict.iter() {
                    self.reach(entry, depth.saturating_add(1));
                }
            }
            Object::Stream(stream) => {
                for (_, entry) in stream.dict.iter() {
                    self.reach(entry, depth.saturating_add(1));
                }
            }
            _ => {}
        }
    }
}

/// [`crate::structure`]'s view of this piece's object table.
///
/// One document, so `at` is always zero; §14.7 is read and written in that module for this verb
/// and for the two on `merge`'s engine alike.
impl Host for Piece<'_> {
    fn source(&self, at: usize) -> Option<&Document> {
        (at == 0).then_some(self.document)
    }

    fn carry_value(&mut self, _at: usize, value: &Object) -> Object {
        self.carry(value, 0)
    }

    fn reserve_slot(&mut self) -> Result<ObjectId, AssemblyError> {
        self.assembly.reserve()
    }

    fn replace_object(&mut self, _at: usize, id: ObjectId) -> Result<ObjectId, AssemblyError> {
        self.assembly.replace(0, id)
    }

    fn place_object(&mut self, id: ObjectId, object: Object) {
        // The slot was reserved by that module a moment ago and nothing else can have filled it.
        drop(self.assembly.place(id, object));
    }

    /// Nothing to note: [`Piece::map`] asks the hierarchy, which knows every element, and an
    /// element this piece keeps has its number already.
    fn block_elements(&mut self, _at: usize, _elements: &mut dyn Iterator<Item = ObjectId>) {}
}

/// What one piece produced, or why it did not.
struct Done {
    /// The output and what became of the source's PDF/UA claim in it, or the refusal that named
    /// the piece.
    outcome: Result<(Output, pdfua::Settlement), Problem>,
    /// What was met on the way.
    warnings: Vec<Warning>,
}

/// Why one piece produced nothing.
enum Problem {
    /// This program declined the piece by name; the others were still written.
    Declined(Declined),
    /// The sink failed, which stops everything.
    Sink(String, std::io::Error),
}

/// Cuts the selection into pieces and writes each one.
pub(crate) fn run(
    plan: &SplitPlan,
    document: &Document,
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    report: &mut Report,
) -> Result<(), Refusal> {
    let pages = Pages::new(document);
    let labels = PageLabels::read(document);
    let groups = plan
        .pages
        .groups(pages.len(), |index| labels.label(index))
        .map_err(|error| Refusal::Selection {
            at: plan.source,
            error,
        })?;
    let mut indices = pages.indices();
    // The object that holds each page is the one a piece builds anew; one that only names it
    // crosses as it is, and a destination may name a page by either (§7.3.10, ADR 10362).
    let places: BTreeMap<ObjectId, usize> = indices
        .iter()
        .map(|(id, index)| (document.place_of(*id).0, *index))
        .collect();
    let all_pages: BTreeSet<ObjectId> = places.keys().copied().collect();
    indices.extend(places);
    let outline = Outline::read(document, &pages);
    let name_trees = NameTrees::read(document, &indices);
    let hierarchy = Hierarchy::of(document);
    let fields = Arc::new(FormFields::read(document));
    let shared = page_resources::Shared::of(
        document,
        &(0..pages.len())
            .map(|index| pages.get(index).and_then(|page| page.id))
            .map(|id| id.map(|id| document.place_of(id).0))
            .collect::<Vec<_>>(),
    );
    let mut landing = BTreeMap::new();
    outline_pages(document, &indices, &outline.items, &mut landing);
    let marks = match plan.pieces {
        Pieces::AtBookmarks(depth) => {
            let marks = bookmark_cuts(document, &pages, &outline, depth);
            if marks.is_empty() {
                return Err(Refusal::NoBookmarks {
                    at: plan.source,
                    depth,
                });
            }
            marks
        }
        Pieces::EachPage | Pieces::Every(_) | Pieces::Groups => BTreeMap::new(),
    };
    let cuts = cut(&groups, plan.pieces, &marks);
    if !plan.names.distinguishes(cuts.len()) {
        return Err(Refusal::Pattern(format!(
            "{} pieces would be written and the output name {:?} has no %d to tell them apart",
            cuts.len(),
            plan.names.to_string()
        )));
    }
    if plan.names.names_a_title() && !matches!(plan.pieces, Pieces::AtBookmarks(_)) {
        return Err(Refusal::Pattern(
            "%t names a title, and only --at-bookmarks gives a piece one".to_owned(),
        ));
    }

    let version = document.version().unwrap_or(Version { major: 1, minor: 7 });
    let form = Form::of(document);
    let count = cuts.len();
    let unsigning = Unsigning::of(document);
    // §14.3.2's packet crosses into every piece, as §14.3.3's `/Info` does ([`carry_info`]): a piece
    // is the source's own content under the source's own description, and the packet is where
    // ISO 14289-1 and ISO 14289-2 clause 5 put the PDF/UA claim and section 7.1 its `dc:title`.
    // A piece does nothing the part reads that the source did not (ADR 4357): the structure carry
    // keeps every element that reaches a page of it and drops what reaches none, and a page is
    // never in a piece twice. What a piece can still lose is a sequence: ISO 14289-1 section 7.4.2
    // reads the numbered headings in order, and a piece that starts inside a chapter starts at an
    // `H2`. So each piece settles its own copy of the packet ([`heading_loss`], ADR 4577).
    let packet = pdfua::catalog_packet(document);
    let sequence_asked = Claim::of(document).is_some_and(|claim| claim.part_number() == Some(1))
        && !pdfua::Headings::of(document).generic;

    let done: Vec<Done> = cuts
        .par_iter()
        .enumerate()
        .map(|(ordinal, piece)| {
            write_piece(&Job {
                plan,
                document,
                pages: &pages,
                labels: &labels,
                all_pages: &all_pages,
                indices: &indices,
                outline: &outline,
                outline_pages: &landing,
                name_trees: &name_trees,
                hierarchy: &hierarchy,
                fields: &fields,
                shared: &shared,
                version,
                form,
                sinks,
                protect,
                count,
                ordinal,
                piece: &piece.pages,
                title: piece.title.as_deref(),
                unsigning: &unsigning,
                packet: packet.as_deref(),
                sequence_asked,
            })
        })
        .collect();

    told(done, plan.source, report)
}

/// What each piece came to, in the pieces' own order: the outputs, the refusals and the warnings
/// in the report, and the first sink that failed as the run's own end.
fn told(done: Vec<Done>, source: usize, report: &mut Report) -> Result<(), Refusal> {
    for Done { outcome, warnings } in done {
        report.warnings.extend(warnings);
        match outcome {
            Ok((output, settlement)) => {
                report.settled(source, &output.name, settlement);
                report.outputs.push(output);
            }
            Err(Problem::Declined(declined)) => report.refused.push(declined),
            Err(Problem::Sink(name, error)) => return Err(Refusal::Sink { name, error }),
        }
    }
    Ok(())
}

/// Everything one piece's job needs, so that the parallel closure takes one value.
struct Job<'a> {
    /// The plan.
    plan: &'a SplitPlan,
    /// The document.
    document: &'a Document,
    /// Its pages.
    pages: &'a Pages<'a>,
    /// Its §12.4.2 labels, for `%l`.
    labels: &'a PageLabels,
    /// Every page object it has.
    all_pages: &'a BTreeSet<ObjectId>,
    /// Its pages by object number, prepared once so that resolving many destinations is not a
    /// page-tree walk apiece.
    indices: &'a BTreeMap<ObjectId, usize>,
    /// §12.3.3's outline, read once for the whole split.
    outline: &'a Outline,
    /// The page each of its items lands on, by the item ([`outline_pages`]).
    outline_pages: &'a BTreeMap<ObjectId, usize>,
    /// The name trees and the catalog `/Dests`, read once for the whole split.
    name_trees: &'a NameTrees,
    /// §14.7's hierarchy, read once for the whole split.
    hierarchy: &'a Hierarchy,
    /// §12.7.4's field tree, read once for the whole split.
    fields: &'a Arc<FormFields>,
    /// Which pages have their resources in common, read once for the whole split.
    shared: &'a page_resources::Shared,
    /// The header's version.
    version: Version,
    /// Which cross-reference form.
    form: Form,
    /// Where the output goes.
    sinks: &'a dyn Sinks,
    /// §7.6 over the piece, where the caller supplied the means.
    protect: Option<&'a Protect>,
    /// How many pieces there are.
    count: usize,
    /// Which piece this is, from 0.
    ordinal: usize,
    /// Its pages, as zero-based indices into the source.
    piece: &'a [usize],
    /// The title of the outline item that began it, where `--at-bookmarks` gave it one.
    title: Option<&'a str>,
    /// The document's signatures, which no piece states ([`crate::signatures`]).
    unsigning: &'a Unsigning,
    /// The source's §14.3.2 packet, which every piece carries, settled for that piece.
    packet: Option<&'a [u8]>,
    /// Whether ISO 14289-1 section 7.4.2's heading sequence is asked of each piece: the source
    /// claims part 1 and is not strongly structured.
    sequence_asked: bool,
}

/// Where the pieces of an `--at-bookmarks` split begin: a page, and the title of the item.
///
/// §12.3.3's outline is "a tree-structured hierarchy of outline items … which serve as a visual
/// table of contents", and §12.3.2's destinations are what turn one into a page. The resolution
/// is `pdf_model::retrieval::sections`, the machinery ADR 0257 built for `pdf-retrieve`, so a
/// destination is read here exactly as the reader reads it — a named one through §12.3.2.4's two
/// tables included.
///
/// **`depth` counts §12.3.3's levels from 1**, so `--at-bookmarks=1` cuts at the top-level items
/// and `=2` at those and their immediate children; a [`Section`](sections)'s own `depth` counts
/// the same levels from 0. Where two items land on one page the *first* in the outline's own
/// order names the piece, which makes the answer a function of the file rather than of the
/// iteration.
fn bookmark_cuts(
    document: &Document,
    pages: &Pages<'_>,
    outline: &Outline,
    depth: usize,
) -> BTreeMap<usize, String> {
    let mut out: BTreeMap<usize, String> = BTreeMap::new();
    for section in sections(document, pages, outline) {
        if section.depth < depth.max(1) {
            out.entry(section.first_page).or_insert(section.title);
        }
    }
    out
}

/// The selected pages cut into pieces.
///
/// **Where a piece begins**, for `--at-bookmarks`: at every selected page that an outline item
/// at the stated depth or shallower resolves to, and each piece runs to the page before the next
/// such page. The pages before the first mark are a piece of their own with no title — a split
/// whose pieces do not cover the selection would have lost pages, and front matter ahead of the
/// first bookmark is exactly that case. A page that carries two marks starts one piece, not two.
fn cut(groups: &[Vec<usize>], pieces: Pieces, marks: &BTreeMap<usize, String>) -> Vec<Cut> {
    let untitled = |pages: Vec<usize>| Cut { pages, title: None };
    match pieces {
        Pieces::Groups => groups.iter().cloned().map(untitled).collect(),
        Pieces::EachPage => groups
            .concat()
            .into_iter()
            .map(|page| untitled(vec![page]))
            .collect(),
        Pieces::Every(every) => groups
            .concat()
            .chunks(every.max(1))
            .map(|pages| untitled(pages.to_vec()))
            .collect(),
        Pieces::AtBookmarks(_) => {
            let mut out = Vec::new();
            let mut current: Vec<usize> = Vec::new();
            let mut title: Option<String> = None;
            for page in groups.concat() {
                if let Some(mark) = marks.get(&page) {
                    if !current.is_empty() {
                        out.push(Cut {
                            pages: std::mem::take(&mut current),
                            title: title.take(),
                        });
                    }
                    title = Some(mark.clone());
                }
                current.push(page);
            }
            if !current.is_empty() {
                out.push(Cut {
                    pages: current,
                    title,
                });
            }
            out
        }
    }
}

/// Builds and writes one piece.
fn write_piece(job: &Job<'_>) -> Done {
    let mut warnings = Vec::new();
    let first = job.piece.first().copied().unwrap_or_default();
    let label = job.labels.label(first);
    let expanded = job.plan.names.expand(&Fill {
        ordinal: job.ordinal.saturating_add(1),
        count: job.count,
        page: Some(first.saturating_add(1)),
        label: label.as_deref(),
        title: job.title,
    });

    let (assembly, settlement) = match assemble(job, &expanded.name, &mut warnings) {
        Ok(assembled) => assembled,
        Err(detail) => {
            return Done {
                outcome: Err(Problem::Declined(Declined {
                    source: job.plan.source,
                    page: Some(first.saturating_add(1)),
                    subject: expanded.name,
                    detail,
                })),
                warnings,
            };
        }
    };

    let mut writer = match job.sinks.open(&expanded.name) {
        Ok(writer) => writer,
        Err(error) => {
            return Done {
                outcome: Err(Problem::Sink(expanded.name, error)),
                warnings,
            };
        }
    };
    let written = match Protect::write(
        job.protect,
        &assembly,
        job.version,
        Options::new(job.form),
        &mut writer,
    ) {
        Ok(written) => written,
        Err(error) => {
            // The serializer writes as it walks, so part of the piece is in the sink already.
            // The piece is declined and the others are still written, so this one is taken back
            // here: the commit that follows a run which answered puts in place only what is whole
            // (2472-T01, ADR 4375). Sinks that cannot take it back fail the run instead, since a
            // part under the name is what nothing may leave.
            drop(writer);
            if let Err(kept) = job.sinks.discard(&expanded.name) {
                return Done {
                    outcome: Err(Problem::Sink(
                        expanded.name,
                        std::io::Error::new(
                            kept.kind(),
                            format!("the piece could not be written ({error}), and {kept}"),
                        ),
                    )),
                    warnings,
                };
            }
            return Done {
                outcome: Err(Problem::Declined(Declined {
                    source: job.plan.source,
                    page: Some(first.saturating_add(1)),
                    subject: expanded.name.clone(),
                    detail: error.to_string(),
                })),
                warnings,
            };
        }
    };
    if let Err(error) = writer.flush() {
        return Done {
            outcome: Err(Problem::Sink(expanded.name, error)),
            warnings,
        };
    }

    Done {
        outcome: Ok((
            Output {
                name: expanded.name,
                bytes: written.bytes,
                sanitised: expanded.sanitised,
                origin: Origin::Piece {
                    source: job.plan.source,
                    first_page: first.saturating_add(1),
                    pages: job.piece.len(),
                    label,
                    objects: written.objects,
                },
            },
            settlement,
        )),
        warnings,
    }
}

/// Every page of the piece, built under its number with the resources it uses.
fn place_pages(piece: &mut Piece<'_>, job: &Job<'_>, tree: ObjectId) -> Result<(), String> {
    for (source, placed) in piece.mine.clone() {
        let index = job.indices.get(&source).copied();
        let used = index.and_then(|index| {
            let stated = page_resources::stated(job.document, source);
            page_resources::used(
                job.document,
                job.pages,
                job.shared,
                stated.as_ref(),
                index,
                job.piece,
            )
        });
        let page = build_page(piece, source, tree, used);
        piece
            .assembly
            .place(placed, page)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The piece's object table — its pages, their closure, its page tree and its catalog — and what
/// became of the source's PDF/UA claim in it.
///
/// `Err` is a sentence naming why this piece cannot be assembled, which the caller turns into a
/// refusal by name — the other pieces are still written, which is what a batch tool owes.
fn assemble<'a>(
    job: &Job<'a>,
    name: &str,
    warnings: &mut Vec<Warning>,
) -> Result<(Assembly<'a>, pdfua::Settlement), String> {
    /// The sentence every numbering failure opens with, the assembly's own reason after it.
    const TOO_MANY: &str = "the piece needs more objects than one file can number";

    let mut piece = Piece {
        document: job.document,
        assembly: Assembly::new(vec![job.document]),
        all_pages: job.all_pages,
        mine: Vec::new(),
        pending: VecDeque::new(),
        to_rebuild: VecDeque::new(),
        dropped: 0,
        indices: job.indices,
        held: job.piece,
        cut_links: BTreeSet::new(),
        hierarchy: job.hierarchy,
        tagged: structure::states_a_tree(Some(job.document)),
        structure: None,
        unsigned: job.unsigning.fields(),
        form: FormSubset::default(),
    };

    // The catalog and the page tree take the first two numbers, so that a piece's numbering
    // starts where a reader looking at it would expect and does not depend on how many objects
    // the pages happened to reach.
    let numbered = |error: AssemblyError| format!("{TOO_MANY}: {error}");
    let catalog = piece.assembly.reserve().map_err(numbered)?;
    let tree = piece.assembly.reserve().map_err(numbered)?;

    // Every page is given its number before any of them is built, so that a reference from one
    // page's annotation to another page of the same piece maps to a page rather than to null.
    for index in job.piece {
        let id = job
            .pages
            .get(*index)
            .and_then(|page| page.id)
            .map(|id| job.document.place_of(id).0)
            .ok_or_else(|| {
                format!(
                    "page {} is not an indirect object, and a page tree's /Kids is \"an array of \
                 indirect references\" (§7.7.3.2)",
                    index.saturating_add(1)
                )
            })?;
        let placed = piece
            .assembly
            .replace(0, id)
            .map_err(|error| error.to_string())?;
        piece.mine.push((id, placed));
    }
    let carried: BTreeSet<ObjectId> = piece.mine.iter().map(|(source, _)| *source).collect();
    if !job.all_pages.is_subset(&carried) {
        piece.form = FormSubset::holding(job.document, job.fields, &carried);
    }

    piece.structure = plan_structure(&mut piece, job, warnings).map_err(|e| e.to_string())?;

    place_pages(&mut piece, job, tree)?;

    let mut root = build_catalog(&mut piece, job, tree, name, warnings);
    let mut settlement = pdfua::Settlement::Unclaimed;
    if let Some(packet) = job.packet {
        let (packet, settled) = pdfua::settle_packet(packet, &heading_loss(&piece, job));
        settlement = settled;
        let stream = pdfua::metadata_stream(&Dictionary::new(), packet);
        let metadata = piece
            .assembly
            .add(stream)
            .map_err(|error| error.to_string())?;
        // §14.3.2: the metadata stream is "the value of the Metadata entry in the document's
        // catalog".
        root.insert(Name::new(&b"Metadata"[..]), Object::Reference(metadata));
    }
    piece.drain();
    // The elements, the parent tree and the structure tree root, built last because the object
    // keys above are assigned by the walk that has just finished — and drained again, because an
    // element's attributes reach objects nothing else did.
    if let Some(carry) = piece.structure.take() {
        carry.finish(&mut piece, warnings);
        piece.drain();
    }
    // RFC 0002 section 6.1's document-level carrying, last because two of its three answers are
    // *what the closure walk copied* — and drained again, because carrying a destination or a
    // name-tree value reaches objects nothing else did.
    carry_navigation(&mut piece, job, &mut root, name, warnings);
    piece.drain();
    name_what_was_left(job, &root, name, warnings);
    warnings.extend(crate::signatures::warnings(
        job.unsigning,
        job.plan.source,
        name,
    ));

    let kids: Vec<Object> = piece
        .mine
        .iter()
        .map(|(_, placed)| Object::Reference(*placed))
        .collect();
    let mut node = Dictionary::new();
    node.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Pages"[..])),
    );
    node.insert(
        Name::new(&b"Count"[..]),
        Object::Integer(i64::try_from(kids.len()).unwrap_or(i64::MAX)),
    );
    node.insert(Name::new(&b"Kids"[..]), Object::Array(kids.into()));
    piece
        .assembly
        .place(tree, Object::Dictionary(node))
        .and_then(|()| piece.assembly.place(catalog, Object::Dictionary(root)))
        .map_err(|error| error.to_string())?;
    piece.assembly.set_root(catalog);

    carry_info(&mut piece, job).map_err(|error| error.to_string())?;
    report_losses(&piece, job, name, warnings);
    Ok((piece.assembly, settlement))
}

/// What the piece's numbered headings cost its PDF/UA-1 claim: ISO 14289-1 section 7.4.2's
/// [`Unshown::HeadingSequence`] where the sequence the piece carries, read in its logical order,
/// is not one the clause allows ([`pdfua::numbered_sequence_met`]).
///
/// Renumbering the headings is no remedy: a heading's level is the producer's statement of where
/// it sits in the document, and the piece is that document's content (ADR 4577).
fn heading_loss(piece: &Piece<'_>, job: &Job<'_>) -> Vec<Unshown> {
    if !job.sequence_asked {
        return Vec::new();
    }
    let levels = piece.structure.as_ref().map_or_else(Vec::new, |carry| {
        carry.numbered_headings(&|_| Some(job.document))
    });
    if pdfua::numbered_sequence_met(&levels) {
        Vec::new()
    } else {
        vec![Unshown::HeadingSequence]
    }
}

/// §14.3.3's information dictionary, which is one object with no page in it, so it crosses whole.
///
/// Nothing here writes a `/ModDate`: this crate has no clock, and RFC 0002 section 9 makes the
/// absence of one the determinism the gates rest on.
///
/// Direct or indirect (`information`, ADR 3719); a direct dictionary's references are mapped
/// as the piece maps every other one.
///
/// # Errors
///
/// [`AssemblyError::TooManyObjects`] where a restated dictionary has no number left.
fn carry_info(piece: &mut Piece<'_>, job: &Job<'_>) -> Result<(), AssemblyError> {
    let carried =
        crate::information::carry(job.document, |id| Ok::<_, AssemblyError>(piece.map(id)))?;
    if let Some(carried) = carried {
        let placed = carried.place(&mut piece.assembly)?;
        piece.assembly.set_info(Some(placed));
        piece.drain();
    }
    Ok(())
}

/// What the piece lost that no carrying could keep: §7.6's protection, and §7.3.10's nulls.
fn report_losses(piece: &Piece<'_>, job: &Job<'_>, name: &str, warnings: &mut Vec<Warning>) {
    if piece.assembly.has_encrypted_source() && job.protect.is_none() {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!("{name}: {}", Protect::lost("this piece")),
        });
    }
    if let Some(line) = piece.form.warning("the piece") {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!("{name}: {line}"),
        });
    }
    if !piece.cut_links.is_empty() {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: {} annotation(s) went to a page outside the piece, and each crosses \
                 without its /Dest or /A (Table 176 makes both optional)",
                piece.cut_links.len()
            ),
        });
    }
    if piece.dropped > 0 {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: {} reference(s) named a page outside the piece and were written as \
                 §7.3.10's null",
                piece.dropped
            ),
        });
    }
}

/// §14.7's carry, planned after every page has its number and before any page is built.
///
/// The order is what makes it work: a page's `/StructParents` is the carry's to state, so it has
/// to be decided before [`build_page`] runs, and every kept element needs its slot before the
/// closure walk can reach one by reference. A piece is one document's, so no cross-source
/// collision is possible and the refusal path cannot fire.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the numbering is spent.
fn plan_structure(
    piece: &mut Piece<'_>,
    job: &Job<'_>,
    warnings: &mut Vec<Warning>,
) -> Result<Option<Carry>, Refusal> {
    let carried: Vec<CarriedPage> = piece
        .mine
        .iter()
        .map(|(source, placed)| CarriedPage {
            at: 0,
            source: *source,
            placed: *placed,
            duplicate: false,
        })
        .collect();
    let source = job.plan.source;
    Carry::plan(
        piece,
        &[0],
        &carried,
        warnings,
        &|_| source,
        Some(job.hierarchy),
    )
}

/// One emitted page: the source's dictionary, its `/Parent` replaced, §7.7.3.4's inheritance
/// flattened onto it, and every reference in it mapped into the piece. `used` is the resources
/// the page is written with where it has them in common with a page left behind
/// ([`page_resources::used`]).
fn build_page(
    piece: &mut Piece<'_>,
    source: ObjectId,
    tree: ObjectId,
    used: Option<Dictionary>,
) -> Object {
    let structure_key = piece
        .mine
        .iter()
        .find(|(from, _)| *from == source)
        .and_then(|(_, placed)| {
            piece
                .structure
                .as_ref()
                .and_then(|carry| carry.page_key(*placed))
        });
    // §7.7.3.3 makes a page a dictionary, and `Pages` would not have counted anything else as
    // one — so an empty dictionary here is a page the reader already disowned, not a panic.
    let mut dict = match piece.document.get(source) {
        Object::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    if let Some(used) = used {
        dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(used));
    }
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        // Table 31 makes a page's `/DPart` "( Required, if this page is within the range of a
        // DPart, not permitted otherwise; PDF 2.0 )", and §14.12.2's hierarchy is one of the
        // catalog entries this output does not carry (`NOT_CARRIED`), so no page of it is in a
        // DPart's range: the back-pointer goes with the tree it pointed into. ADR 1461.
        if matches!(key.as_bytes(), b"Parent" | b"DPart") {
            continue;
        }
        let carried = piece.carry(value, 0);
        out.insert(key.clone(), carried);
    }
    // The piece's one tree node states none of the four, so an entry the source's tree left at its
    // default needs nothing written to stay there.
    for (key, value) in inheritance(piece.document, &dict).taken {
        let carried = piece.carry(&value, 0);
        out.insert(Name::new(key.as_bytes()), carried);
    }
    // Table 359's `/StructParents` is "[t]he integer key of this object's entry in the
    // structural parent tree" — the piece's tree, so the carry states it, and a page whose
    // source stated one that this piece has no tree for loses the entry rather than keeping a
    // number that names nothing.
    if piece.structure.is_some() {
        out.remove("StructParents");
        if let Some(key) = structure_key {
            out.insert(Name::new(&b"StructParents"[..]), Object::Integer(key));
        }
    }
    out.insert(Name::new(&b"Parent"[..]), Object::Reference(tree));
    Object::Dictionary(out)
}

/// The piece's catalog: its page tree, and the entries [`CARRIED`] names.
fn build_catalog(
    piece: &mut Piece<'_>,
    job: &Job<'_>,
    tree: ObjectId,
    name: &str,
    warnings: &mut Vec<Warning>,
) -> Dictionary {
    let source_catalog = job.document.catalog().unwrap_or_default();
    let mut root = Dictionary::new();
    root.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    root.insert(Name::new(&b"Pages"[..]), Object::Reference(tree));
    let mut xfa_left = false;
    for key in CARRIED {
        if let Some(value) = source_catalog.get(key) {
            // A claim about a packet the piece does not carry is not the piece's to make.
            if key == "NeedsRendering" && xfa_left {
                continue;
            }
            let carried = if key == "AcroForm" {
                let (carried, left) = carry_form(piece, job, value);
                xfa_left = left;
                let Some(carried) = carried else {
                    continue;
                };
                carried
            } else {
                piece.carry(value, 0)
            };
            root.insert(Name::new(key.as_bytes()), carried);
        }
    }
    if xfa_left {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: §K.1: the source's /XFA packet holds the data of every field, and this \
                 piece leaves fields behind, so it carries no /XFA{}; the annex makes the \
                 AcroForm the consistent copy — \"[t]he other entries in the interactive form \
                 dictionary shall be consistent with the information in the XFA resource\"",
                if source_catalog.get("NeedsRendering").is_some() {
                    " and no /NeedsRendering"
                } else {
                    ""
                }
            ),
        });
    }
    // §14.7.2 locates the whole construct: the structure tree root is "located by means of the
    // StructTreeRoot entry in the document catalog dictionary".
    if let Some((structure, mark_info)) = piece
        .structure
        .as_ref()
        .map(|carry| (carry.root(), carry.mark_info()))
    {
        root.insert(
            Name::new(&b"StructTreeRoot"[..]),
            Object::Reference(structure),
        );
        if let Some(flags) = mark_info {
            root.insert(Name::new(&b"MarkInfo"[..]), flags);
        }
    }
    root
}

/// §12.7.3's interactive form dictionary, carried with the fields the piece's pages show and
/// Table 225's flags as the piece states them.
///
/// The dictionary crosses as it is unless something in it changes, and is then written direct,
/// since the source's object says the other thing: Table 224's `/Fields` and `/CO` lose the
/// fields whose widgets are all on pages left behind (ADR 4023), and `/SigFlags` changes where
/// every signature went and bit 2 with them ([`Unsigning::flags`]).
///
/// **And `/XFA` is left where a field is** (ADR 8104): Annex K.1's packet is the form's other
/// copy, its `datasets` holding every field's value, so a piece that carried it whole would carry
/// the values of the fields its pages left behind, which A1227 forbids, and two copies of the form
/// that disagree about which fields exist. The annex makes the `AcroForm` the copy that stands — "the
/// other entries in the interactive form dictionary shall be consistent with the information in
/// the XFA resource" — which is the reading `merge` takes for the same reason. Pruning the
/// packet's own nodes instead would be a rewrite of the producer's XML that this verb does not
/// make. The second value says the packet was left.
///
/// **A piece without fields carries no form dictionary** (ADR 11059), as a merge without fields
/// states none: Table 224 makes `/Fields` the form's whole contents, and the rest of the
/// dictionary is defaults for them. Two things keep it all the same: a widget the field tree does
/// not name, and a note of text with no appearance, whose font §12.7.4.3 resolves in `/DR` — for
/// the note only the entries its appearance is made from cross. Where the dictionary does cross,
/// its `/DR` holds what the piece asks for ([`FormSubset::default_resources`]), and not every font
/// of a form whose fields are on other pages.
fn carry_form(piece: &mut Piece<'_>, job: &Job<'_>, value: &Object) -> (Option<Object>, bool) {
    let resolved = job.document.resolve(value);
    let Some(form) = resolved.as_dict() else {
        return (Some(piece.carry(value, 0)), false);
    };
    let mut edited = form.clone();
    let mut changed = false;
    let mut xfa_left = false;
    let mut fields = 0_usize;
    for key in ["Fields", "CO"] {
        let stated = job.document.get_key(form, key);
        let Some(entries) = stated.as_array() else {
            continue;
        };
        let kept = piece.form.filter(entries);
        if key == "Fields" {
            fields = kept.len();
        }
        if kept.len() < entries.len() {
            // `/CO` is optional and an empty order says nothing; `/Fields` is required.
            if key == "CO" && kept.is_empty() {
                edited.remove("CO");
            } else {
                edited.insert(Name::new(key.as_bytes()), Object::Array(kept.into()));
            }
            changed = true;
            if key == "Fields" && edited.remove("XFA").is_some() {
                xfa_left = true;
            }
        }
    }
    // A packet that stays is a form of its own (Annex K), whatever `/Fields` holds.
    if fields == 0 && edited.get("XFA").is_none() {
        if !piece.form.asks_for_the_form() {
            return (None, xfa_left);
        }
        if !piece.form.shows_a_widget() {
            let mut defaults = Dictionary::new();
            defaults.insert(Name::new(&b"Fields"[..]), Object::Array(Vec::new().into()));
            for key in ["DA", "DR", "Q"] {
                if let Some(stated) = edited.get(key) {
                    defaults.insert(Name::new(key.as_bytes()), stated.clone());
                }
            }
            edited = defaults;
            changed = true;
        }
    }
    if let Some(stated) = job.document.integer_key(&edited, "SigFlags") {
        let flags = job.unsigning.flags(stated);
        if flags != stated {
            edited.insert(Name::new(&b"SigFlags"[..]), Object::Integer(flags));
            changed = true;
        }
    }
    let defaults = job.document.get_key(form, "DR");
    if let Some(asked) = defaults
        .as_dict()
        .and_then(|stated| piece.form.default_resources(job.document, stated))
    {
        edited.insert(Name::new(&b"DR"[..]), Object::Dictionary(asked));
        changed = true;
    }
    if !changed {
        return (Some(piece.carry(value, 0)), false);
    }
    (Some(piece.carry(&Object::Dictionary(edited), 0)), xfa_left)
}

/// The warning naming every entry of the source's catalog a piece does not state.
///
/// By difference, against the piece's finished catalog: the source's keys, less the ones written
/// and the ones [`RECONCILED`] answers for. [`NOT_CARRIED`] records why each Table 29 entry
/// among them is left; an entry that table does not list is named all the same (ADR 3970).
fn name_what_was_left(job: &Job<'_>, root: &Dictionary, name: &str, warnings: &mut Vec<Warning>) {
    let source_catalog = job.document.catalog().unwrap_or_default();
    let (listed, unlisted): (Vec<String>, Vec<String>) = source_catalog
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(key.as_bytes()).into_owned())
        // A `CARRIED` key the piece does not state was left on purpose, and said where it was.
        .filter(|key| {
            root.get(key).is_none()
                && !RECONCILED.contains(&key.as_str())
                && !CARRIED.contains(&key.as_str())
        })
        .partition(|key| NOT_CARRIED.contains(&key.as_str()));
    if !listed.is_empty() {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: the document states /{} and a piece carries none of them; why each is \
                 left is split's NOT_CARRIED, and subsetting them is doc/todo/57's",
                listed.join(", /")
            ),
        });
    }
    if !unlisted.is_empty() {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: the document's catalog states /{}, which ISO 32000-2's Table 29 does \
                 not list and a piece does not carry",
                unlisted.join(", /")
            ),
        });
    }
}

/// RFC 0002 section 6.1's three document-level constructs, written onto the piece's catalog.
///
/// The three are one question — *what does a document say about its pages that a piece of it
/// still says* — and ISO 32000-2 answers it three different ways. Each verdict below is the
/// clause's, and the code under it is what the verdict allows.
///
/// **§12.3.3's outline: permitted.** "A PDF document may contain a document outline", so a piece
/// without one conforms and nothing requires a derivative to keep its source's. What binds is
/// the *shape*, once there is one: Table 150 makes `/First` and `/Last` "( Required if there are
/// any open or closed outline entries )", Table 151 makes `/Parent` required with "\[t]he parent
/// of a top-level item … the outline dictionary itself", `/Prev` and `/Next` required at every
/// position but the ends of a level, and `/Count` required of an item "if the item has any
/// descendants". So the piece keeps the subset of the hierarchy that reaches its pages and
/// rebuilds all five, and [`visible_descendants`] runs §12.3.3's own counting algorithm over the
/// subset rather than carrying a number that counted something else.
///
/// **§12.4.2's labels: permitted, and the source's own are forbidden.** "\[A] document may
/// optionally define page labels" — permitted. But a label is a *position*. The clause makes a
/// page index "the page's relative position within the document", makes the `/PageLabels` number
/// tree's keys "the page index of the first page in a labelling range", and states outright that
/// "\[t]he tree shall include a value for page index 0". A piece is a document and its indices run
/// from 0, so a piece that begins at the source's page 13 and carried the source's tree would
/// state a tree whose lowest key is 12 and which therefore breaks that `shall`. The labels are
/// recomputed instead, one entry per page, each stating the label that page carried in the
/// source — which is `merge`'s construction seen from the other side, and is `merge`'s code.
///
/// **§12.3.2.4's named destinations: carried by whatever still names them.** A destination may be
/// "referred to indirectly by means of a name object … or a byte string", and the correspondence
/// "shall be defined by the Dests entry in the document catalog dictionary" or, in PDF 1.2 and
/// later, by the `/Dests` name tree. §7.3.10's null — the answer this verb gives every reference
/// to a page it does not hold — **is not available here**, because a name is not an indirect
/// reference: a piece that kept a link and dropped the tables would state a destination the
/// standard gives no meaning to at all. So the entries that resolve into the piece are carried,
/// the rest are dropped and counted, and an outline item whose own destination is among them
/// loses the entry rather than naming nothing.
fn carry_navigation(
    piece: &mut Piece<'_>,
    job: &Job<'_>,
    root: &mut Dictionary,
    name: &str,
    warnings: &mut Vec<Warning>,
) {
    let held: BTreeSet<usize> = job.piece.iter().copied().collect();

    let carried = carry_name_trees(piece, job, &held);
    if let Some(names) = carried.names {
        root.insert(Name::new(&b"Names"[..]), names);
    }
    if let Some(dests) = carried.dests {
        root.insert(Name::new(&b"Dests"[..]), dests);
    }
    for detail in &carried.cut_short {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!("{name}: {detail}"),
        });
    }
    for (category, entries) in &carried.web_capture {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: {}",
                crate::merge::web_capture_left_behind(category, *entries)
            ),
        });
    }
    if carried.dropped > 0 {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: {} §12.3.2.4 named destination(s) named a page this piece does not hold \
                 and were dropped; anything left in the piece that states one of those names now \
                 names nothing, which §7.3.10's null cannot answer because a name is not an \
                 indirect reference",
                carried.dropped
            ),
        });
    }
    for (category, keys) in &carried.left {
        warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: left_behind_in_a_tree(name, category, keys),
        });
    }

    if let Some(labels) = crate::merge::page_labels(
        std::slice::from_ref(job.labels),
        &job.piece
            .iter()
            .map(|index| (0_usize, *index))
            .collect::<Vec<_>>(),
    ) {
        root.insert(Name::new(&b"PageLabels"[..]), labels);
    }

    let kept = keep_items(job, &held, &job.outline.items);
    if kept.is_empty() {
        if !job.outline.items.is_empty() {
            warnings.push(Warning {
                source: job.plan.source,
                page: None,
                detail: format!(
                    "{name}: the document states §12.3.3's outline and no item in it resolves to \
                     a page of this piece, so the piece has none"
                ),
            });
        }
        return;
    }
    match place_outline(piece, &kept) {
        Some(outlines) => {
            root.insert(Name::new(&b"Outlines"[..]), Object::Reference(outlines));
        }
        None => warnings.push(Warning {
            source: job.plan.source,
            page: None,
            detail: format!(
                "{name}: §12.3.3's outline subset needs more objects than this file can number, \
                 so the piece carries none"
            ),
        }),
    }
}

/// What §7.9.6's name trees leave in one piece.
struct CarriedNames {
    /// §7.7.4's name dictionary, where any category kept an entry.
    names: Option<Object>,
    /// §12.3.2.4's PDF 1.1 home, the catalog's own `/Dests` dictionary.
    dests: Option<Object>,
    /// How many destinations were dropped because the page they name is not in the piece.
    dropped: usize,
    /// The other categories' entries dropped because no page of the piece reaches what they
    /// name, by category and key — an attachment or a script named rather than counted among
    /// the destinations — and, with no keys, a category Table 33 does not list.
    left: Vec<(String, Vec<Vec<u8>>)>,
    /// The web capture trees left behind whole, with how many entries each held.
    web_capture: Vec<(&'static str, usize)>,
    /// One sentence for each tree whose walk stopped at a bound, the entries past it not carried.
    cut_short: Vec<String>,
}

/// The warning for one name tree's entries a piece left behind, naming each key (J12).
///
/// A category Table 33 does not list comes with no keys, and is named whole.
fn left_behind_in_a_tree(name: &str, category: &str, keys: &[Vec<u8>]) -> String {
    /// How many keys one warning lists before it counts the rest.
    const LISTED: usize = 10;
    if keys.is_empty() {
        return format!(
            "{name}: §7.7.4: the document's name dictionary states /{category}, which Table 33 \
             does not list, and a piece does not carry it"
        );
    }
    let mut listed: Vec<String> = keys
        .iter()
        .take(LISTED)
        .map(|key| crate::merge::printable(key))
        .collect();
    if keys.len() > LISTED {
        listed.push(format!("and {} more", keys.len().saturating_sub(LISTED)));
    }
    format!(
        "{name}: §7.9.6: {} /{category} name-tree entr(ies) named an object no page of this piece \
         reaches and were dropped: {}",
        keys.len(),
        listed.join(", ")
    )
}

/// The name-tree entries this piece still reaches, in both of §12.3.2.4's homes.
///
/// Two tests, because a name tree is used two ways and the standard says so in two places:
///
/// - **`/Dests` is entered by name**, so an entry survives when the destination it holds
///   resolves to a page the piece holds. That is §12.3.2.4's own operation, run by
///   `Destination::read` — the reader's, so the tree is asked here exactly as it is asked when a
///   link is followed.
/// - **Every other category maps a name to an *object***, and the piece reaches those objects
///   through its pages rather than by name: §12.5.6.15's file attachment annotation names its
///   own file specification, a widget names its own appearance. So an entry survives when the
///   closure walk has already copied what it names, and is dropped when it has not — a tree
///   listing objects the piece does not hold would be an index of nothing.
///
/// No key can collide, because a piece has one source; §7.9.6's "\[t]he keys contained within the
/// various nodes' Names entries shall not overlap" is `merge`'s problem and not this one.
fn carry_name_trees(piece: &mut Piece<'_>, job: &Job<'_>, held: &BTreeSet<usize>) -> CarriedNames {
    let trees_read = job.name_trees;
    let mut out = CarriedNames {
        names: None,
        dests: None,
        dropped: 0,
        left: trees_read.unknown.clone(),
        web_capture: trees_read.web_capture.clone(),
        cut_short: Vec::new(),
    };
    let mut catalog: BTreeMap<Vec<u8>, Object> = BTreeMap::new();
    let landing = trees_read.catalog.landing_in(held);
    out.dropped = out
        .dropped
        .saturating_add(trees_read.catalog.pairs.len().saturating_sub(landing.len()));
    for at in landing {
        if let Some((key, value)) = trees_read.catalog.pairs.get(at) {
            let carried = piece.carry(value, 0);
            catalog.insert(key.clone(), carried);
        }
    }
    let mut trees: Vec<(&'static str, BTreeMap<Vec<u8>, Object>)> = Vec::new();
    for tree in &trees_read.trees {
        let mut kept: BTreeMap<Vec<u8>, Object> = BTreeMap::new();
        let mut left: Vec<Vec<u8>> = Vec::new();
        if let Some(cut_short) = &tree.cut_short {
            out.cut_short.push(cut_short.clone());
        }
        if let Some(dests) = &tree.dests {
            let landing = dests.landing_in(held);
            out.dropped = out
                .dropped
                .saturating_add(dests.pairs.len().saturating_sub(landing.len()));
            for at in landing {
                if let Some((key, value)) = dests.pairs.get(at) {
                    let carried = piece.carry(value, 0);
                    kept.insert(key.clone(), carried);
                }
            }
        } else {
            for (key, value) in &tree.pairs {
                let keep = value
                    .as_reference()
                    .is_some_and(|id| piece.assembly.copied(0, id).is_some());
                if keep {
                    let carried = piece.carry(value, 0);
                    kept.insert(key.clone(), carried);
                } else {
                    left.push(key.clone());
                }
            }
        }
        if !kept.is_empty() {
            trees.push((tree.category, kept));
        }
        if !left.is_empty() {
            out.left.push((tree.category.to_owned(), left));
        }
    }
    // The categories Table 33 does not list follow the ones it does, as they were found.
    out.left.rotate_left(trees_read.unknown.len());

    if !trees.is_empty() {
        let mut dict = Dictionary::new();
        for (category, entries) in trees {
            // §7.9.6: a root that is also a leaf states `/Names`, "an array of the form [ key1
            // value1 key2 value2 … keyn valuen ] … The keys shall be sorted in lexical order".
            // `filing::tree_root` is the one place this tree writes such a node, which is what
            // makes Errata Collection 3's Issue #307 — *Keys shall not be the null object.* —
            // a property of its key type rather than a check here (ADR 1211).
            dict.insert(
                Name::new(category.as_bytes()),
                filing::tree_root(entries.into_iter().collect()),
            );
        }
        out.names = Some(Object::Dictionary(dict));
    }
    if !catalog.is_empty() {
        let mut dict = Dictionary::new();
        for (key, value) in catalog {
            dict.insert(Name::new(key), value);
        }
        out.dests = Some(Object::Dictionary(dict));
    }
    out
}

/// The document's name trees and its catalog `/Dests`, read once for the whole split (review
/// 2500's W11, ADR 8832).
///
/// Every piece asks the same trees the same questions, and the answers that do not depend on
/// the piece are read here: each tree flattened, each destination resolved to the page it lands
/// on, and the destinations indexed by that page, so a piece takes the entries its own pages own
/// rather than resolving every destination of the document again. What does depend on the piece
/// — whether the closure walk copied an object a tree names — is still asked per piece, and
/// those categories' left-behind keys are named in each piece's warning, so that question is as
/// large as the warning it answers.
struct NameTrees {
    /// §12.3.2.4's PDF 1.1 home, the catalog's own `/Dests`.
    catalog: Landings,
    /// Each category of [`crate::merge::NAME_TREES`] but the web capture ones, in that order.
    trees: Vec<NameTree>,
    /// The web capture trees, left behind whole, with how many entries each holds.
    web_capture: Vec<(&'static str, usize)>,
    /// The name dictionary's keys Table 33 does not list, each named with no keys.
    unknown: Vec<(String, Vec<Vec<u8>>)>,
}

/// One §7.9.6 tree of [`NameTrees`].
struct NameTree {
    /// Table 33's key for it.
    category: &'static str,
    /// Its entries, for a category whose values are objects the closure walk reaches.
    pairs: Vec<(Vec<u8>, Object)>,
    /// Its entries with where each lands, for `/Dests`, which is entered by name.
    dests: Option<Landings>,
    /// The sentence for a walk that stopped at its bound.
    cut_short: Option<String>,
}

/// Destinations in the order the document states them, and which of them land on each page.
struct Landings {
    /// Key and unresolved value, as stated.
    pairs: Vec<(Vec<u8>, Object)>,
    /// For each page index, the positions in [`Self::pairs`] of the destinations landing there.
    by_page: BTreeMap<usize, Vec<usize>>,
}

impl Landings {
    /// Resolves each destination once, `Destination::read` being the reader's own §12.3.2.4.
    fn of(
        document: &Document,
        indices: &BTreeMap<ObjectId, usize>,
        pairs: Vec<(Vec<u8>, Object)>,
    ) -> Self {
        let mut by_page: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (at, (_, value)) in pairs.iter().enumerate() {
            #[cfg(test)]
            READINGS.with(|count| count.set((count.get().0, count.get().1.saturating_add(1))));
            if let Some(page) = Destination::read(document, value)
                .and_then(|destination| destination.page_index_with(document, indices))
            {
                by_page.entry(page).or_default().push(at);
            }
        }
        Self { pairs, by_page }
    }

    /// The positions of the destinations landing on a page of `held`, in the document's order,
    /// which is the order they are carried in.
    fn landing_in(&self, held: &BTreeSet<usize>) -> Vec<usize> {
        let mut landing: Vec<usize> = held
            .iter()
            .filter_map(|page| self.by_page.get(page))
            .flatten()
            .copied()
            .collect();
        landing.sort_unstable();
        landing
    }
}

#[cfg(test)]
thread_local! {
    /// How many trees and destinations this thread's splits read: the instrument of
    /// `tests::the_name_trees_are_read_once_per_split`, the calling thread's so that a test
    /// running beside it is not counted (ADR 7885).
    static READINGS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

impl NameTrees {
    /// Reads every tree once.
    fn read(document: &Document, indices: &BTreeMap<ObjectId, usize>) -> Self {
        let catalog = Landings::of(document, indices, crate::merge::catalog_dests(document));
        let mut trees = Vec::new();
        let mut web_capture = Vec::new();
        for category in crate::merge::NAME_TREES {
            let collected = crate::merge::tree_entries(document, category);
            #[cfg(test)]
            READINGS.with(|count| count.set((count.get().0.saturating_add(1), count.get().1)));
            if crate::merge::is_web_capture(category) {
                if !collected.pairs.is_empty() {
                    web_capture.push((category, collected.pairs.len()));
                }
                continue;
            }
            let cut_short = collected
                .cut
                .as_ref()
                .map(|cut| crate::merge::tree_cut_short(category, cut, collected.pairs.len()));
            let (pairs, dests) = if category == "Dests" {
                (
                    Vec::new(),
                    Some(Landings::of(document, indices, collected.pairs)),
                )
            } else {
                (collected.pairs, None)
            };
            trees.push(NameTree {
                category,
                pairs,
                dests,
                cut_short,
            });
        }
        // Table 33 closes §7.7.4's name dictionary, so a key outside [`crate::merge::NAME_TREES`]
        // is one this program has no rule for subsetting; it is named rather than passed through,
        // so that the warning is about everything the piece lost rather than everything it
        // recognised.
        let mut unknown = Vec::new();
        if let Ok(catalog_dict) = document.catalog() {
            let names = document.get_key(&catalog_dict, "Names");
            if let Some(names) = names.as_dict() {
                for (key, _) in names.iter() {
                    if !crate::merge::NAME_TREES
                        .iter()
                        .any(|known| known.as_bytes() == key.as_bytes())
                    {
                        unknown.push((
                            String::from_utf8_lossy(key.as_bytes()).into_owned(),
                            Vec::new(),
                        ));
                    }
                }
            }
        }
        Self {
            catalog,
            trees,
            web_capture,
            unknown,
        }
    }
}

/// One §12.3.3 outline item a piece keeps, and the kept items under it.
struct Kept {
    /// The source's own object, which is what the rebuilt item is copied from.
    source: ObjectId,
    /// Whether the source states an open `/Count`, which decides this item's sign.
    open: bool,
    /// Whether the item's own destination resolves to a page this piece holds.
    lands_here: bool,
    /// Whether the item states a destination at all — Table 151's `/Dest`, or the `/D` of a
    /// go-to action in its `/A`.
    states_destination: bool,
    /// The kept children, in the source's own order.
    children: Vec<Kept>,
}

/// The outline subset that reaches this piece's pages.
///
/// An item is kept when its own destination lands in the piece **or** when one of its
/// descendants' does, because Table 151 makes `/Parent` "( Required )" and dropping an ancestor
/// would leave a kept item with nothing to name. An item that resolves nowhere at all — §12.3.3
/// permits one whose `/A` runs a script or opens another file — is kept only as such an ancestor,
/// which is `pdf_model::retrieval::sections`'s rule for the same reason.
///
/// The recursion is bounded by the read: `pdf_model::outline` follows at most 32 levels and
/// refuses to visit an object twice, so this walks a finite tree whatever the file says.
fn keep_items(job: &Job<'_>, held: &BTreeSet<usize>, items: &[Item]) -> Vec<Kept> {
    let mut out = Vec::new();
    for item in items {
        let children = keep_items(job, held, &item.children);
        let lands_here = job
            .outline_pages
            .get(&item.id)
            .is_some_and(|index| held.contains(index));
        if !lands_here && children.is_empty() {
            continue;
        }
        out.push(Kept {
            source: item.id,
            open: item.open,
            lands_here,
            states_destination: item.destination.is_some(),
            children,
        });
    }
    out
}

/// The page each outline item's destination lands on, resolved once for the whole split.
fn outline_pages(
    document: &Document,
    indices: &BTreeMap<ObjectId, usize>,
    items: &[Item],
    out: &mut BTreeMap<ObjectId, usize>,
) {
    for item in items {
        if let Some(index) = item
            .destination
            .as_ref()
            .and_then(|destination| destination.page_index_with(document, indices))
        {
            out.insert(item.id, index);
        }
        outline_pages(document, indices, &item.children, out);
    }
}

/// Every kept item, pre-order, which is the order the slots are handed out in.
fn flatten<'k>(kept: &'k [Kept], out: &mut Vec<&'k Kept>) {
    for item in kept {
        out.push(item);
        flatten(&item.children, out);
    }
}

/// §12.3.3's own counting algorithm, run over the kept hierarchy.
///
/// > Step 1. Initialize Count to zero. Step 2. Add to Count the number of immediate children.
/// > During repetitions of this step, update only the Count of the original outline item.
/// > Step 3. For each of those immediate children whose Count is positive and non-zero, repeat
/// > steps 2 and 3.
///
/// The answer is the number of descendants that would be visible with this item open, which
/// Table 151 makes `/Count` where the item is open and `-/Count` where it is closed: "\[i]f the
/// outline item is closed, Count is negative and its absolute value is the number of descendants
/// that would be visible if the outline item were opened."
fn visible_descendants(item: &Kept) -> i64 {
    let mut total = i64::try_from(item.children.len()).unwrap_or(i64::MAX);
    for child in &item.children {
        if child.open && !child.children.is_empty() {
            total = total.saturating_add(visible_descendants(child));
        }
    }
    total
}

/// The piece's outline dictionary and every item under it, placed; the dictionary's number.
///
/// `None` where the piece's numbering is spent, and then nothing is left half-written: ADR 0817's
/// serializer refuses an assembly holding a slot nobody filled, so every slot already reserved is
/// filled with null before the answer is given.
fn place_outline(piece: &mut Piece<'_>, kept: &[Kept]) -> Option<ObjectId> {
    let mut flat: Vec<&Kept> = Vec::new();
    flatten(kept, &mut flat);
    let mut slots: Vec<ObjectId> = Vec::new();
    // One for the outline dictionary, then one per item in the order [`flatten`] produced.
    for _ in 0..=flat.len() {
        let Ok(id) = piece.assembly.reserve() else {
            for id in slots {
                drop(piece.assembly.place(id, Object::Null));
            }
            return None;
        };
        slots.push(id);
    }
    let root = *slots.first()?;
    let placed: BTreeMap<ObjectId, ObjectId> = flat
        .iter()
        .zip(slots.iter().skip(1))
        .map(|(item, slot)| (item.source, *slot))
        .collect();
    build_level(piece, kept, root, &placed);

    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Outlines"[..])),
    );
    // Table 150: `/First` and `/Last` are "( Required if there are any open or closed outline
    // entries; shall be an indirect reference )", and this piece has entries or it would not be
    // here.
    if let (Some(first), Some(last)) = (kept.first(), kept.last())
        && let (Some(first), Some(last)) = (placed.get(&first.source), placed.get(&last.source))
    {
        dict.insert(Name::new(&b"First"[..]), Object::Reference(*first));
        dict.insert(Name::new(&b"Last"[..]), Object::Reference(*last));
    }
    // Table 150's `/Count` is "( Required if the document has any open outline entries ) Total
    // number of visible outline items at all levels of the outline … This entry shall be omitted
    // if there are no open outline items." Both halves are obeyed against the *subset*: the
    // number is §12.3.3's algorithm over what the piece kept, and where nothing it kept is open
    // the entry is not written at all.
    if flat
        .iter()
        .any(|item| item.open && !item.children.is_empty())
    {
        let mut total = i64::try_from(kept.len()).unwrap_or(i64::MAX);
        for item in kept {
            if item.open {
                total = total.saturating_add(visible_descendants(item));
            }
        }
        dict.insert(Name::new(&b"Count"[..]), Object::Integer(total));
    }
    drop(piece.assembly.place(root, Object::Dictionary(dict)));
    Some(root)
}

/// One level of the kept hierarchy, and everything under it.
fn build_level(
    piece: &mut Piece<'_>,
    level: &[Kept],
    parent: ObjectId,
    placed: &BTreeMap<ObjectId, ObjectId>,
) {
    for (position, item) in level.iter().enumerate() {
        let Some(slot) = placed.get(&item.source).copied() else {
            continue;
        };
        let previous = position
            .checked_sub(1)
            .and_then(|before| level.get(before))
            .and_then(|sibling| placed.get(&sibling.source).copied());
        let next = level
            .get(position.saturating_add(1))
            .and_then(|sibling| placed.get(&sibling.source).copied());
        let first = item
            .children
            .first()
            .and_then(|child| placed.get(&child.source).copied());
        let last = item
            .children
            .last()
            .and_then(|child| placed.get(&child.source).copied());
        let built = build_outline_item(piece, item, parent, [previous, next, first, last]);
        drop(piece.assembly.place(slot, built));
        build_level(piece, &item.children, slot, placed);
    }
}

/// One kept outline item: the source's Table 151 entries, with the hierarchy this piece's own.
///
/// `chain` is `/Prev`, `/Next`, `/First` and `/Last`, in that order — four references that are
/// each "( Required for all but … )" or "( Required if the item has any descendants )", so an
/// absent one is a position at the end of a level rather than an omission.
fn build_outline_item(
    piece: &mut Piece<'_>,
    item: &Kept,
    parent: ObjectId,
    chain: [Option<ObjectId>; 4],
) -> Object {
    // §12.3.3 makes an outline item a dictionary, and `pdf_model::outline` would not have read
    // anything else as one — so an empty dictionary here is an item the reader already disowned.
    let source = match piece.document.get(item.source) {
        Object::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let mut out = Dictionary::new();
    for (key, value) in source.iter() {
        if matches!(
            key.as_bytes(),
            b"Parent" | b"Prev" | b"Next" | b"First" | b"Last" | b"Count"
        ) {
            continue;
        }
        let carried = piece.carry(value, 0);
        out.insert(key.clone(), carried);
    }
    // An item kept because a *descendant* reaches this piece may state a destination that does
    // not. Table 151 makes `/Dest` and `/A` alike optional and §12.3.3 describes activation as a
    // jump "to a destination or trigger an action" — so an item with neither is a heading, which
    // the clause admits. Removing the entry is a stronger answer than §7.3.10's null: Table 149
    // states no destination array whose page is null, and a named destination whose key this
    // piece dropped is not an indirect reference for §7.3.10 to be about.
    if item.states_destination && !item.lands_here {
        if source.get("Dest").is_some() {
            out.remove("Dest");
        } else {
            out.remove("A");
        }
    }
    // Table 151's `/SE` "shall be an indirect reference" to a structure element. Where §14.7's
    // carry kept no such element the reference became null, and an entry that shall be a
    // reference and is not is worse than an absent optional one.
    if out.get("SE").is_some_and(Object::is_null) {
        out.remove("SE");
    }
    // "The parent of a top-level item shall be the outline dictionary itself", which is what
    // `parent` is for the first level.
    out.insert(Name::new(&b"Parent"[..]), Object::Reference(parent));
    for (key, value) in [&b"Prev"[..], b"Next", b"First", b"Last"]
        .into_iter()
        .zip(chain)
    {
        if let Some(id) = value {
            out.insert(Name::new(key), Object::Reference(id));
        }
    }
    if !item.children.is_empty() {
        let visible = visible_descendants(item);
        out.insert(
            Name::new(&b"Count"[..]),
            Object::Integer(if item.open {
                visible
            } else {
                visible.saturating_neg()
            }),
        );
    }
    Object::Dictionary(out)
}

#[cfg(test)]
mod tests {
    use super::{CARRIED, NOT_CARRIED, READINGS, RECONCILED};
    use crate::range::Selection;
    use crate::split::{Pieces, SplitPlan};
    use crate::{Budget, MemorySinks, Plan, Policy, Source, apply};

    /// A document of `pages` pages whose `/Names /Dests` tree holds `dests` destinations, the
    /// `n`th landing on page `n % pages`.
    fn named_destinations(pages: usize, dests: usize) -> Vec<u8> {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /Names 3 0 R >>".to_owned(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {pages} >>",
                (0..pages)
                    .map(|page| format!("{} 0 R", page.saturating_add(4)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ];
        let names: Vec<String> = (0..dests)
            .map(|at| {
                format!(
                    "(d{at:06}) [{} 0 R /Fit]",
                    at.checked_rem(pages).unwrap_or_default().saturating_add(4)
                )
            })
            .collect();
        objects.push(format!("<< /Dests << /Names [{}] >> >>", names.join(" ")));
        for _ in 0..pages {
            objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned());
        }
        file_of(&objects)
    }

    /// A document of `pages` pages with one field and its widget on each.
    fn a_field_on_each_page(pages: usize) -> Vec<u8> {
        let all = |first: usize| {
            (0..pages)
                .map(|page| format!("{} 0 R", first.saturating_add(page)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let widgets = pages.saturating_add(3);
        let mut objects = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{}] >> >>",
                all(widgets)
            ),
            format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", all(3)),
        ];
        for page in 0..pages {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{} 0 R] >>",
                widgets.saturating_add(page)
            ));
        }
        for page in 0..pages {
            objects.push(format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (f{page}) /V (v{page}) /Rect [0 0 9 9] >>"
            ));
        }
        file_of(&objects)
    }

    /// The file that holds `objects`, the first of them its catalog.
    fn file_of(objects: &[String]) -> Vec<u8> {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        bytes
    }

    /// Every page of `bytes` as a piece, and what `count` says of the thread that wrote them all;
    /// it starts over each time it is asked.
    fn each_page_of<N: Send>(
        bytes: Vec<u8>,
        count: impl Fn() -> N + Sync,
    ) -> (N, Vec<(String, Vec<u8>)>) {
        // One thread, so that every piece is written on the thread whose count is read.
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a pool of one thread");
        pool.install(|| {
            drop(count());
            let sinks = MemorySinks::new();
            apply(
                &Plan::Split(SplitPlan {
                    source: 0,
                    pages: "1-end".parse::<Selection>().expect("a selection"),
                    pieces: Pieces::EachPage,
                    names: "piece-%d.pdf".parse().expect("a pattern"),
                }),
                &[Source::new(bytes)],
                &sinks,
                &Policy::default(),
                &Budget::default(),
            )
            .expect("the split applies");
            (count(), sinks.into_outputs())
        })
    }

    /// The field tree is read once for all the pieces, and each holds the field its page shows and no
    /// other (ADRs 11745, 4023).
    #[test]
    fn the_fields_of_a_form_are_read_once_per_split() {
        let pages = 60;
        let count = || crate::form_subset::READINGS.with(std::cell::Cell::take);
        let (readings, outputs) = each_page_of(a_field_on_each_page(pages), count);
        assert_eq!((readings, outputs.len()), (1, pages));
        for (page, (_, piece)) in outputs.into_iter().enumerate() {
            let piece = pdf_syntax::Document::open(piece).expect("a piece opens");
            let catalog = piece.catalog().expect("a catalog");
            let form = piece.get_key(&catalog, "AcroForm");
            let fields = piece.get_key(form.as_dict().expect("a form"), "Fields");
            let values: Vec<_> = (fields.as_array().expect("fields").iter())
                .filter_map(|field| {
                    let field = piece.resolve(field);
                    Some(piece.get_key(field.as_dict()?, "V").as_string()?.to_vec())
                })
                .collect();
            assert_eq!(values, [format!("v{page}").into_bytes()]);
        }
    }

    /// `split --each-page` of a 200-page document with 2 000 named destinations reads each tree
    /// and resolves each destination once, not once per piece (review 2500's W11, ADR 8832).
    #[test]
    fn the_name_trees_are_read_once_per_split() {
        let (pages, dests) = (200, 2_000);
        let bytes = named_destinations(pages, dests);
        let (readings, outputs) =
            each_page_of(bytes, || READINGS.with(|count| count.replace((0, 0))));
        assert_eq!(outputs.len(), pages);
        assert_eq!(readings, (crate::merge::NAME_TREES.len(), dests));
    }

    /// Every Table 29 entry has exactly one stated fate in a piece (ADR 3970).
    #[test]
    fn every_table_29_entry_is_carried_reconciled_or_named_once() {
        for key in crate::TABLE_29 {
            let fates = [
                CARRIED.contains(&key),
                NOT_CARRIED.contains(&key),
                RECONCILED.contains(&key),
            ];
            assert_eq!(
                fates.iter().filter(|fate| **fate).count(),
                1,
                "/{key} has one fate, not {fates:?}"
            );
        }
        for key in CARRIED.iter().chain(&NOT_CARRIED).chain(&RECONCILED) {
            assert!(crate::TABLE_29.contains(key), "/{key} is a Table 29 entry");
        }
    }
}
