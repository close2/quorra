//! ISO 32000-2 §14.7's logical structure, carried into a document derived from others.
//!
//! §14.7.1 states the shape of the thing in one sentence, and both of its halves are this
//! module's subject:
//!
//! > A PDF document's logical structure shall be stored separately from its visible content,
//! > with pointers from each to the other.
//!
//! The structure is the catalog's `/StructTreeRoot` and the hierarchy of elements under it
//! (§14.7.2); the pointers from the content back to it are §14.7.5.4's *parent tree*, keyed by
//! the `/StructParents` a page states and by the `/StructParent` an annotation or an `XObject`
//! states. A verb that carries pages out of one document into another has to carry both, and the
//! pointers are what make it more than a copy: the keys are the source document's numbering and
//! the output has its own.
//!
//! # What crosses, and what does not
//!
//! **The marked-content identifiers inside the carried content streams are not rewritten**, and
//! that is a claim to check rather than to assume. §14.7.5.2 makes an `/MCID` "an integer
//! marked-content identifier that uniquely identifies the marked-content sequence within its
//! content stream", and §14.7.5.4 says what the number is then used for:
//!
//! > The array element corresponding to each sequence shall be found by using the
//!
//! and Issue #308 (published on pdf-issues.pdfa.org) writes the rest as *sequence's
//! marked-content identifier (MCID) as a zero-based index into the array*.
//!
//! So an identifier means nothing outside the stream that holds it and the one array that
//! stream's key names. RFC 0002 section 11.1 makes every content stream cross byte for byte, and this
//! module carries each page's parent-tree array **at its own length and in its own order** —
//! only the *key* is renumbered. Both ends of the index therefore move together, and no
//! identifier in any content stream has to change. The corpus walks assert the consequence:
//! every carried page's key resolves in the output's parent tree, and every carried element's
//! `/Pg` names a page the output holds.
//!
//! # Three namespaces two sources can collide in, and three different answers
//!
//! Table 354's `/RoleMap`, `/ClassMap` and `/IDTree` are each a map whose keys two documents can
//! both use. They are **not** one problem, and the clauses say why they are not:
//!
//! - **`/RoleMap` — a colliding type is renamed for the later source, and every element of that
//!   source in the default namespace has its `/S` rewritten.** §14.7.3 is not permissive here:
//!   "\[a] structure type shall always be mapped to its corresponding name in the role map, if
//!   there is one". Its NOTE 1 calls the mapping "an approximate analogy between types", which
//!   says how near a custom type is to its target and not that another document's analogy will
//!   do: a source mapping `/Heading` to `/H1` merged after one mapping it to `/P` would otherwise
//!   have its headings read as paragraphs. The set of things that name a structure type in the
//!   default namespace is closed — an element's `/S`, and the role map's keys and values — which
//!   is the condition the class map's rename below rests on too. A key whose value names a
//!   renamed type is renamed as well, until nothing more changes (ADR 7864, superseding ADR 0834's
//!   first-wins reading).
//! - **`/ClassMap` — a colliding class is renamed, and every carried element's `/C` is
//!   rewritten.** An attribute class is not an approximation: §14.7.6.2 makes the attributes
//!   "attached to the given structure element", so an element given another source's `/Pa5` would
//!   be laid out by properties it never had. The rename is safe because the clause closes the set
//!   of things that name a class — "\[s]tructure elements shall refer to the class by name", and
//!   "\[t]he C entry in a structure element dictionary … shall contain a class name or an array of
//!   class names" — which is ADR 0821 section 3's rule for `/Dests`: chase the references where the
//!   standard says what states them.
//! - **`/IDTree` — refused by name.** Table 355 makes an element's `/ID` "unique among all
//!   elements in the document's structure hierarchy" and the derived document is one hierarchy,
//!   so two elements cannot both keep it. A rename is what the class map got, and here the same
//!   rule forbids it: §14.8.5's `/Headers` attribute is "an array of byte strings, where each
//!   byte string shall be the element identifier", Annex E permits further attributes, and this
//!   program does not know what else names an identifier. So it is
//!   [`Refusal::StructureConflict`], naming the clause and every colliding identifier, at RFC
//!   0002 section 4.4's exit status 4 — §12.7.4.2's precedent (ADR 0821 section 2): the request is
//!   well formed and this program declines to write a document a clause forbids.
//!
//! Where two sources agree on a key, the entry is carried once and nothing is reported.
//!
//! # One `Document` under the root, which Annex L requires
//!
//! Table L.2's first row gives `StructTreeRoot` one child type, `Document`, at an occurrence of
//! `1`; the legend defines `1..n` and `0..1` beside it, so the bare `1` reads as exactly one. Two
//! sources whose roots each hold a PDF 2.0 `Document` would therefore give the merged root two,
//! and the annex binds them: "\[e]lements in the standard structure namespace for PDF 2.0 shall
//! not have child or parent elements in the standard structure namespace for PDF 2.0 that are not
//! explicitly listed in Table L.2". So where the root's top-level elements include a PDF 2.0
//! `Document` and come from more than one source, **every** top-level element is written inside
//! **one** `Document` of that namespace, in the order the sources contributed them, each one's
//! `/P` naming it — Table L.2 lists `Document`, `Part`, `Sect` and `Div` among a `Document`'s
//! children at `0..n`, an element in PDF 1.7's namespace is outside the annex, and Table 364's
//! EXAMPLE 2 is this shape exactly: "the PDF at the top level is one document containing several
//! documents". Holding every element keeps §14.8.2.5.1's depth-first order the order of the
//! sources (ADR 9095). Every source element crosses as the producer
//! typed it, so a carried `Document` is not re-typed `DocumentFragment` (ADR 1474 says why), and a
//! source whose own root already held two crosses as written — the annex binds the file that held
//! them, which is ADR 0821 section 2's distinction again.
//!
//! §14.7.4's namespaces are the construction that would resolve the first two without a choice:
//! Table 356's `/RoleMapNS` maps one namespace's types to another's, so each source could keep
//! its own mapping under its own namespace. It is **not** taken, because a namespace name "should
//! take the form of a uniform resource identifier" and this program has no basis for inventing
//! one per source — the same reason ADR 0821 section 4 gives for not synthesising an outline item's
//! `/Title`.
//!
//! # Where the code is
//!
//! This file holds the types, the [`Host`] seam and [`Carry::plan`]; `impl Carry` continues in
//! `reconcile` (the root's entries), `hierarchy` (which elements are kept), `wrapper` (Annex L's
//! `Document`), `keys` (the parent-tree keys), `write` (the rebuilt tree) and `report` (the
//! warnings).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::AssemblyError;
use pdf_syntax::{Document, Site};

use crate::{Refusal, Warning};

mod hierarchy;
mod keys;
mod reconcile;
mod report;
mod wrapper;
mod write;

pub(crate) use hierarchy::Hierarchy;

/// How deep the structure hierarchy is walked.
///
/// §14.7.2 puts no bound on the hierarchy's height, so this one is the parser's `max_depth`: a
/// `/K` chain deeper than that is a file whose own objects the reader would have refused to
/// nest. What stops the walk in practice is the visited set — a `/K` cycle is what a hostile
/// file writes, and an element reached twice is not descended twice.
const MAX_DEPTH: usize = 256;

/// Table 354's entries that are arrays and concatenate across sources.
///
/// `/Namespaces` is, by Issue #396 (published on pdf-issues.pdfa.org), an array of *at least all*
/// namespaces used within the document *as referenced from structure elements in the structure
/// hierarchy*, `/PronunciationLexicon` "one or more indirect references to file specification
/// dictionaries", `/AF` "one or more file specification dictionaries" — three lists, none of them a
/// namespace two sources can collide in, so the union is the whole reconciliation.
const LIST_VALUED: [&str; 3] = ["Namespaces", "PronunciationLexicon", "AF"];

/// One page of the output, as the structure carry needs to see it.
pub(crate) struct CarriedPage {
    /// The document's position among the opened ones.
    pub(crate) at: usize,
    /// The source page object.
    pub(crate) source: ObjectId,
    /// Its number in the output.
    pub(crate) placed: ObjectId,
    /// Whether an earlier placement already stands in for this source page.
    pub(crate) duplicate: bool,
}

/// What a verb's own object table lets this module do.
///
/// `split` builds one piece out of one document and `merge` builds one file out of several; they
/// hold different walk state and neither's is this module's business. What both can answer is
/// the questions below, so §14.7 is read and written **once** rather than once per verb.
pub(crate) trait Host {
    /// The document at this position among the opened ones.
    fn source(&self, at: usize) -> Option<&Document>;
    /// One value with every reference mapped into the output's numbering.
    fn carry_value(&mut self, at: usize, value: &Object) -> Object;
    /// A number for an object this module will build.
    ///
    /// # Errors
    ///
    /// The assembly's own, unaltered — see [`Host::replace_object`] for why that matters.
    fn reserve_slot(&mut self) -> Result<ObjectId, AssemblyError>;
    /// A number that **stands in for** a source object, so that references to it map here.
    ///
    /// # Errors
    ///
    /// The assembly's own, unaltered. **This used to be an `Option`, and the `None` was reported
    /// as "the derived document needs more objects than one file can number"** — a sentence about
    /// `u32::MAX` that a five-page document could produce, because
    /// [`AssemblyError::AlreadyPlaced`] arrives here too and was flattened into it. Principle 1:
    /// an error is propagated, not renamed.
    fn replace_object(&mut self, at: usize, id: ObjectId) -> Result<ObjectId, AssemblyError>;
    /// Fills a slot this module reserved.
    fn place_object(&mut self, id: ObjectId, object: Object);
    /// Refuses source elements to the closure walk, so that nothing drags them in by reference.
    ///
    /// A host that holds the source's [`Hierarchy`] knows an element without being told, and may
    /// leave the iterator alone.
    fn block_elements(&mut self, at: usize, elements: &mut dyn Iterator<Item = ObjectId>);
}

/// One kept child of a structure element, before the output's numbering is known.
enum Child {
    /// Another structure element, named by its object in the source.
    Element(ObjectId),
    /// §14.7.5.2's second form: "\[a]n integer that specifies the marked-content identifier".
    ///
    /// Nothing in it refers to anything, so there is nothing to carry.
    Item(Object),
    /// Table 357's marked-content reference or Table 358's object reference, held **as the
    /// source wrote it**, beside the output number of the page it was placed on.
    ///
    /// **Uncarried on purpose, and the ordering is the whole point.** [`Carry::plan`]'s own
    /// promise is that "\[e]very kept element is given its slot here, before any page is built,
    /// so that a reference to one from anywhere in the closure maps to the rebuilt element
    /// rather than dragging the source's whole subtree in behind it" — and carrying a content
    /// item's values inside [`Carry::keep`] would break it, because `keep` runs while the
    /// hierarchy is still being decided and [`Carry::number`] has not handed out a slot yet. A
    /// document that writes a `/P` back-reference on its object references would then copy the
    /// containing element through the closure walk, and the element's own `replace` a moment
    /// later would be [`AssemblyError::AlreadyPlaced`] — and ISO 32000-2 itself is such a
    /// document, on every one of its 1023 pages. Carried in [`Carry::element`] instead, after
    /// `number`.
    Reference {
        /// The source's dictionary, every value still in the source's numbering.
        dictionary: Dictionary,
        /// The output number of the page it belongs to, which overrides any `/Pg` it states.
        page: ObjectId,
    },
}

/// One structure element that reaches a page the output holds.
struct Element {
    /// The document's position among the opened ones.
    at: usize,
    /// The element in the source.
    source: ObjectId,
    /// Its parent in the source, or `None` for a child of the structure tree root.
    parent: Option<ObjectId>,
    /// Its children, in the source's order, content items included.
    children: Vec<Child>,
    /// The output's page for its `/Pg`, where the source stated one the output holds.
    page: Option<ObjectId>,
}

/// §14.7's structure, planned over what the output's pages reach.
pub(crate) struct Carry {
    /// The output's `/StructTreeRoot`.
    root: ObjectId,
    /// Every element that reaches a carried page, in the order it was decided.
    elements: Vec<Element>,
    /// The output slot each kept source element was given.
    placed: BTreeMap<(usize, ObjectId), ObjectId>,
    /// The kept top-level elements, in the order their sources contribute.
    tops: Vec<(usize, ObjectId)>,
    /// Each carried page's new `/StructParents`, by the page's number in the output.
    page_keys: BTreeMap<ObjectId, i64>,
    /// Where each page's, and each form `XObject`'s, parent-tree array comes from: the source, the
    /// key it had, and the key the output gives it.
    page_sources: Vec<(usize, i64, i64)>,
    /// The same for §14.7.5.4's objects, filled as the closure walk reaches them.
    object_keys: Vec<(usize, i64, i64)>,
    /// The next free key, which §14.7.5.4 also makes `/ParentTreeNextKey`'s value.
    next_key: i64,
    /// Table 354's `/RoleMap`, merged.
    role_map: BTreeMap<Vec<u8>, Object>,
    /// The sources some of whose elements were dropped.
    pruned: BTreeSet<usize>,
    /// Table 354's `/ClassMap`, merged.
    class_map: BTreeMap<Vec<u8>, Object>,
    /// Per source, the class names §14.7.6.2 made this carry rename: the old bytes to the new.
    class_renames: BTreeMap<usize, BTreeMap<Vec<u8>, Vec<u8>>>,
    /// Per source, the structure types §14.7.3 made this carry rename in `/RoleMap`: the old
    /// bytes to the new, which each of that source's elements in the default namespace follows in
    /// its `/S`.
    role_renames: BTreeMap<usize, BTreeMap<Vec<u8>, Vec<u8>>>,
    /// Table 355's `/ID` for each kept element, for Table 354's `/IDTree`.
    ids: BTreeMap<Vec<u8>, (usize, ObjectId)>,
    /// Table 354's list-valued entries, concatenated across the sources that state them.
    lists: BTreeMap<&'static str, Vec<Object>>,
    /// Table 353's `/Marked`, true only where every contributing document claimed it.
    marked: bool,
    /// Table 353's `/UserProperties`, true where any contributing document claimed it.
    user_properties: bool,
    /// Table 353's `/Suspects`, deprecated in PDF 2.0 and carried for the same reason.
    suspects: bool,
    /// The plan's source index to name in a warning.
    speaks_for: usize,
    /// Elements that reach no carried page, so are not written.
    dropped: u64,
    /// §14.7.5.4 array members the source filled with an element and the output writes as
    /// §7.3.9's null, because the element is not in the hierarchy the output carries.
    orphaned_items: u64,
    /// Elements with a marked-content child and no `/Pg` to place it on.
    unplaceable: u64,
    /// Content items dropped because the page they name is not in the output.
    dropped_items: u64,
    /// Table 384 `/Headers` strings taken out because they name an identifier no element the
    /// output holds states ([`Carry::attributes`]).
    dangling_headers: u64,
    /// Table 355 `/Ref` entries taken out because the output does not hold the element they name.
    dropped_references: u64,
    /// Pages the output holds a second time, whose `/StructParents` is therefore not written.
    duplicated_pages: u64,
    /// Carried pages stating a `/StructParents` the source's parent tree has no entry for, which
    /// are therefore written with none.
    keyless_pages: u64,
    /// Structure elements written directly into their parent's `/K`, which this carry does not
    /// write, with their subtrees.
    inline_elements: u64,
    /// Elements [`MAX_DEPTH`] below the root, which are not carried, with their subtrees.
    too_deep: u64,
    /// The one `Document` under the root that holds every top-level element, where Annex L or a
    /// part 1 claim needs it ([`Carry::wrap_documents`]).
    wrapper: Option<Wrapper>,
    /// Each source whose catalog `/Lang` is not the one the output's catalog states, with its own,
    /// written onto its top-level elements ([`Carry::languages`]).
    languages: BTreeMap<usize, Object>,
}

/// The `Document` the module comment's Annex L section writes under the structure tree root.
struct Wrapper {
    /// Its slot in the output.
    id: ObjectId,
    /// Table 355's `/NS`: an indirect reference to the PDF 2.0 namespace dictionary, or `None`
    /// for a part 1 claim's wrapper, which is in the default namespace, PDF 1.7's (ADR 4888).
    namespace: Option<Object>,
    /// How many of the top-level elements it holds are PDF 2.0 `Document`s; every top-level
    /// element is its child, in the order the sources contributed them.
    documents: usize,
}

impl Carry {
    /// Reads every contributing document's structure tree and plans what the output carries.
    ///
    /// `Ok(None)` where no contributing document states a `/StructTreeRoot`, which is the common
    /// case and costs nothing at all.
    ///
    /// `shared` is the hierarchy of a verb that writes many outputs out of its one source and read
    /// the tree once for all of them; `None` has each contributing document's read here.
    ///
    /// Every kept element is given its slot here, before any page is built, so that a reference
    /// to one from anywhere in the closure maps to the rebuilt element rather than dragging the
    /// source's whole subtree in behind it.
    ///
    /// # Errors
    ///
    /// [`Refusal::StructureConflict`] where two sources state a `/RoleMap`, `/ClassMap` or
    /// `/IDTree` entry the derived document cannot hold both of, and [`Refusal::Assembly`] where
    /// the numbering is spent.
    pub(crate) fn plan(
        host: &mut dyn Host,
        contributing: &[usize],
        pages: &[CarriedPage],
        warnings: &mut Vec<Warning>,
        source_of: &dyn Fn(usize) -> usize,
        shared: Option<&Hierarchy>,
    ) -> Result<Option<Self>, Refusal> {
        let mut roots: Vec<(usize, Dictionary)> = Vec::new();
        for at in contributing {
            if let Some(root) = structure_root(host.source(*at)) {
                roots.push((*at, root));
            }
        }
        if roots.is_empty() {
            return Ok(None);
        }

        let root = host
            .reserve_slot()
            .map_err(|why| Refusal::Assembly(why.to_string()))?;
        let mut carry = Self {
            root,
            elements: Vec::new(),
            placed: BTreeMap::new(),
            tops: Vec::new(),
            page_keys: BTreeMap::new(),
            page_sources: Vec::new(),
            object_keys: Vec::new(),
            next_key: 0,
            role_map: BTreeMap::new(),
            pruned: BTreeSet::new(),
            class_map: BTreeMap::new(),
            class_renames: BTreeMap::new(),
            role_renames: BTreeMap::new(),
            ids: BTreeMap::new(),
            lists: BTreeMap::new(),
            marked: true,
            user_properties: false,
            suspects: false,
            speaks_for: contributing.first().map_or(0, |at| source_of(*at)),
            dropped: 0,
            orphaned_items: 0,
            unplaceable: 0,
            dropped_items: 0,
            dangling_headers: 0,
            dropped_references: 0,
            duplicated_pages: 0,
            keyless_pages: 0,
            inline_elements: 0,
            too_deep: 0,
            wrapper: None,
            languages: BTreeMap::new(),
        };
        carry.languages = Self::languages(&*host, contributing);

        // §14.7.5.4's page keys are assigned in output order, so that a reader of the derived
        // file meets them the way it meets the pages. A page the output holds twice keeps one
        // key: Table 355's `/Pg` is one page object, so a marked-content sequence's parent
        // element can name only one of the two placements, and a second key naming the same
        // elements would tell a reader the content is on both.
        let tagged: BTreeSet<usize> = roots.iter().map(|(at, _)| *at).collect();
        let mut carried: BTreeMap<usize, BTreeMap<ObjectId, ObjectId>> = BTreeMap::new();
        for page in pages {
            if !tagged.contains(&page.at) {
                continue;
            }
            if page.duplicate {
                carry.duplicated_pages = carry.duplicated_pages.saturating_add(1);
                continue;
            }
            carried
                .entry(page.at)
                .or_default()
                .insert(page.source, page.placed);
            let source = host.source(page.at);
            let old = source.and_then(|document| page_key(document, page.source));
            // A key the source's tree has no entry for would be carried as a key naming nothing in
            // a tree the output states, which [`Carry::object_key`] refuses for the same reason:
            // the page is written with no `/StructParents` and counted (ADR 0831).
            let old = old.filter(|&old| {
                let entered =
                    source.is_some_and(|document| Self::source_entry(document, old).is_some());
                if !entered {
                    carry.keyless_pages = carry.keyless_pages.saturating_add(1);
                }
                entered
            });
            if let Some(old) = old {
                let key = carry.next_key;
                carry.next_key = carry.next_key.saturating_add(1);
                carry.page_keys.insert(page.placed, key);
                carry.page_sources.push((page.at, old, key));
            }
        }

        for (at, root_dict) in &roots {
            let pages_here = carried.get(at).cloned().unwrap_or_default();
            let read;
            let tree = if let Some(shared) = shared {
                shared
            } else {
                read = host.source(*at).map_or_default(Hierarchy::of);
                &read
            };
            carry.decide(host, *at, tree, &pages_here);
            // After the elements are decided, because a class only a dropped one names stays.
            carry.read_root(host, *at, root_dict, warnings, source_of);
        }
        carry.number(host)?;
        carry.wrap_documents(host)?;
        carry.check_ids(host, source_of)?;
        carry.read_mark_info(host, contributing);
        Ok(Some(carry))
    }
}

impl Carry {
    /// The sources whose catalog `/Lang` differs from the output's, with their own.
    ///
    /// The output's catalog takes the first contributing source's `/Lang` (`merge`'s first-wins
    /// entries), so every later source that states another would otherwise have its pages read
    /// in the first one's language. §14.9.2.2 gives a structure element a `/Lang` of its own, and
    /// a source that states none has no language to move.
    fn languages(host: &dyn Host, contributing: &[usize]) -> BTreeMap<usize, Object> {
        let stated: Vec<(usize, Object)> = contributing
            .iter()
            .filter_map(|at| {
                let document = host.source(*at)?;
                // not a repair: an unreadable catalog states no language to move.
                let catalog = document.catalog().ok()?;
                let language = document.get_key(&catalog, "Lang");
                matches!(language, Object::String(_)).then_some((*at, language))
            })
            .collect();
        let Some((_, output)) = stated.first().cloned() else {
            return BTreeMap::new();
        };
        stated
            .into_iter()
            .filter(|(_, language)| *language != output)
            .collect()
    }

    /// Pages the output holds a second time, whose marked content the tree therefore cannot hold
    /// (ISO 32000-2 §14.7.5.4, Table 355's one `/Pg`).
    pub(crate) fn duplicated_pages(&self) -> u64 {
        self.duplicated_pages
    }

    /// The levels of the numbered headings the output holds, `H1` as 1, in its logical reading
    /// order: each kept top-level element in the order the sources contribute, then its kept
    /// children depth first — §14.7.2's order, which §14.8.2 calls the logical one.
    ///
    /// Each element's type is read through its own source's role map (§14.7.3), as
    /// [`pdf_model::pdfua::Headings::numbered_levels`] reads a whole document's, so that ISO 14289-1
    /// section 7.4.2 is asked of the output's sequence rather than the source's.
    pub(crate) fn numbered_headings<'d>(
        &self,
        source: &dyn Fn(usize) -> Option<&'d Document>,
    ) -> Vec<u32> {
        let by_source: BTreeMap<(usize, ObjectId), &Element> = self
            .elements
            .iter()
            .map(|element| ((element.at, element.source), element))
            .collect();
        let mut trees: BTreeMap<usize, Option<pdf_model::structure::Tree>> = BTreeMap::new();
        let mut levels = Vec::new();
        let mut pending: Vec<(usize, ObjectId)> = self.tops.iter().rev().copied().collect();
        let mut seen: BTreeSet<(usize, ObjectId)> = BTreeSet::new();
        while let Some((at, id)) = pending.pop() {
            if !seen.insert((at, id)) {
                continue;
            }
            let Some(element) = by_source.get(&(at, id)) else {
                continue;
            };
            if let Some(document) = source(at) {
                let tree = trees
                    .entry(at)
                    .or_insert_with(|| pdf_model::structure::Tree::of(document));
                if let (Some(tree), Object::Dictionary(dict)) =
                    (tree.as_ref(), document.value_of(id))
                    && let Some(pdf_model::structure::StandardType::Heading(level)) =
                        tree.standard_role(document, &dict)
                {
                    levels.push(level);
                }
            }
            for child in element.children.iter().rev() {
                if let Child::Element(child) = child {
                    pending.push((at, *child));
                }
            }
        }
        levels
    }
}

/// A dictionary's `/K` children, **unresolved**.
///
/// Table 354 and Table 355 both make `/K` "either a dictionary … or an array of such
/// dictionaries", and either the entry or its items may be indirect. The items come back as the
/// file states them, because §14.7.2 makes a child that is a structure element an *object* — its
/// `/P` "shall be an indirect reference" and its parent tree entry is one too — so resolving a
/// child before asking which element it is throws away the only thing that identifies it.
fn children_of(document: &Document, dict: &Dictionary) -> Vec<Object> {
    let Some(value) = dict.get("K") else {
        return Vec::new();
    };
    match value {
        Object::Array(items) => items.clone().to_vec(),
        Object::Reference(_) => match document.resolve(value) {
            Object::Array(items) => items.to_vec(),
            _ => vec![value.clone()],
        },
        other => vec![other.clone()],
    }
}

/// A document's `/StructTreeRoot`, where its catalog states one that is a dictionary.
fn structure_root(document: Option<&Document>) -> Option<Dictionary> {
    let document = document?;
    let catalog = document.catalog().ok()?;
    match catalog
        .get("StructTreeRoot")
        .map(|value| document.resolve(value))
    {
        Some(Object::Dictionary(root)) => Some(root),
        _ => None,
    }
}

/// Whether this document states a structure tree at all.
///
/// Asked before [`Carry::plan`] runs, because the closure walk has to know — from the first
/// object it reaches — that an annotation's or an `XObject`'s `/StructParent` is a key it will
/// renumber rather than a value that crosses.
pub(crate) fn states_a_tree(document: Option<&Document>) -> bool {
    structure_root(document).is_some()
}

/// Table 359's key for an object that is a content item in its own right, where it states one.
///
/// §14.7.5.4's Table 359 gives the entry in one sentence:
///
/// > The integer key of this object's entry in the structural parent tree.
///
/// Read as the reader reads it (`pdf_model::structure`): through a reference, and a real of
/// integral value as the integer it spells (ADR 9716). A key met and not read here would cross as
/// written into a tree where that number is another object's (ADR 9927).
fn struct_parent(document: &Document, dict: &Dictionary) -> Option<i64> {
    document.integer_key(dict, "StructParent")
}

/// Table 359's `/StructParents` of the page `page`, read as [`struct_parent`] reads its key.
pub(crate) fn page_key(document: &Document, page: ObjectId) -> Option<i64> {
    let stated = document.get_key_of(page, "StructParents")?;
    document.integer(&stated, Site::Object(page))
}

/// Table 359's `/StructParent` of the annotation `annotation`, read as [`struct_parent`] reads it.
pub(crate) fn annotation_key(document: &Document, annotation: ObjectId) -> Option<i64> {
    let stated = document.get_key_of(annotation, "StructParent")?;
    document.integer(&stated, Site::Object(annotation))
}

/// `value` resolved, with a real of integral value read as the integer it spells: a child of an
/// element's `/K`, where Table 355's integer is a content item and nothing else is told by being
/// a number. `/K [0.0]` is the item `/K [0]` is to the reader (ADR 9716), so it is one here.
pub(crate) fn resolved_kid(document: &Document, value: &Object) -> Object {
    let at = value.as_reference().map_or(Site::WholeFile, Site::Object);
    document.read_as_integer(document.resolve(value), at)
}

/// Table 359's key for a form `XObject` whose content stream holds marked-content sequences that
/// are content items, where it states one.
///
/// §14.7.5.4's Table 359 gives `/StructParents` "for all content streams containing marked-content
/// sequences that are structural content items", and a form `XObject` is the content stream that is
/// an object of its own; its key is the closure walk's to restate, as a page's is the carry's.
fn struct_parents(document: &Document, dict: &Dictionary) -> Option<i64> {
    let form = document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Form");
    form.then(|| document.integer_key(dict, "StructParents"))
        .flatten()
}

/// Whether `value` states either of Table 359's keys a closure walk restates
/// ([`struct_parent`], [`struct_parents`]).
pub(crate) fn states_a_key(document: &Document, value: &Object) -> bool {
    let dict = match value {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return false,
    };
    struct_parent(document, dict).is_some() || struct_parents(document, dict).is_some()
}

/// §14.7.5.4's keys for one object of the source at `at`, restated in the output's own parent
/// tree: Table 359's `/StructParent`, and a form `XObject`'s `/StructParents`, whose array is
/// carried as a page's is ([`Carry::stream_key`]).
///
/// Removed rather than kept where the carry has nothing to point the key at, because a key into a
/// tree the output *does* state, naming nothing, tells an assistive processor that the content has
/// a parent element and then hands it none (ADR 0831 section 2's distinction).
pub(crate) fn restate_keys(
    document: &Document,
    at: usize,
    mut carry: Option<&mut Carry>,
    dict: &mut Dictionary,
) {
    if let Some(old) = struct_parents(document, dict) {
        let key = carry
            .as_mut()
            .and_then(|carry| carry.stream_key(document, at, old));
        write_key(dict, "StructParents", key);
    }
    if let Some(old) = struct_parent(document, dict) {
        let key = carry.and_then(|carry| carry.object_key(document, at, old));
        write_key(dict, "StructParent", key);
    }
}

/// `entry` of `dict` stated as `key`, or taken out where there is none.
fn write_key(dict: &mut Dictionary, entry: &str, key: Option<i64>) {
    match key {
        Some(key) => {
            dict.insert(Name::new(entry.as_bytes()), Object::Integer(key));
        }
        None => {
            dict.remove(entry);
        }
    }
}
