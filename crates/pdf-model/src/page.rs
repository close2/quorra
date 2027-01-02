//! The page tree, and the attributes pages inherit through it.
//!
//! # Inheritance is not optional
//!
//! `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate` may be set on any node of the page
//! tree, and a page without them takes its nearest ancestor's value (ISO 32000-2 table 31,
//! and confirmed against the generated model in `pdf-spec`). A reader that ignores this
//! renders pages at the wrong size or with no resources at all, which looks like a
//! rendering bug and is really a model bug.
//!
//! # Lazy, and bounded
//!
//! Pages are found by walking the tree on demand rather than by building a list at open
//! time, because time-to-first-page is what a user perceives. The walk is bounded in both
//! depth and total nodes visited, and a node met again beneath itself is a cycle and walked no
//! further: a tree claiming a million nodes should cost a bounded amount of work rather than all
//! available memory.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use pdf_syntax::{Damage, Dictionary, Document, Object, ObjectId, Site};

use crate::narrowing::finite;
use crate::page_order::{PageOfFile, PageOrder, PageSource, Placed};
use crate::repair;

use passed::{Passed, Passing, Place, Step, Way};

mod passed;

/// Deepest page-tree nesting that will be followed.
///
/// A balanced tree over a hundred thousand pages is about six levels, but §7.7.3.1 lets a
/// producer use "any form of tree structure", and a tree that hangs each node under the last is
/// as valid as a balanced one and as deep as the document is long — so depth is no sign of a
/// malformed file, and this bound is a resource bound and not a validity test (ADR 2981). It is
/// set where the walks' recursion stays well inside a test thread's two-megabyte stack (the
/// `a_thousand_level_tree_keeps_its_order` test walks one at that depth) and far past any tree a
/// producer writes on purpose. A tree deeper than this is not read as though it had fewer pages:
/// the lookups fall back to the declarations' scan, and [`Pages::found_by_scanning`] says so.
pub(crate) const MAX_TREE_DEPTH: usize = 1024;

/// Most nodes visited while looking for one page.
///
/// Bounds the work a single lookup can cost regardless of what the tree claims.
const MAX_NODES_VISITED: usize = 1 << 20;

/// Most pages a document is read as having, whatever its tree or its `/Count` claims: a page is a
/// node the walk visits. A count past it, from anything that says it read a document, is false.
pub const MOST_PAGES: usize = MAX_NODES_VISITED;

/// Where a repair of a page tree node or page object is logged: the object, where the file
/// names one, and the whole file for a node written directly inside another.
fn site_of(id: Option<ObjectId>) -> Site {
    id.map_or(Site::WholeFile, Site::Object)
}

/// What one walk of the page tree has spent, and the nodes it is beneath.
///
/// §7.7.3.2 makes the page tree a *tree*: `/Kids` is "\[a]n array of indirect references to the
/// immediate children of this node", and each child names this node as its `/Parent`. So a node
/// met again beneath itself is a cycle, which stands for no pages. Walked as though it were one
/// more subtree it branched at every level it was named, until `MAX_NODES_VISITED`: two nodes of
/// one file that named themselves and each other counted 449 367 pages, and every lookup among
/// them cost a million visits (ADR 1496). The path is what tells the two apart, and it is a set
/// of at most `MAX_TREE_DEPTH` identities, so asking it costs a lookup. A node named twice by *different* parents —
/// a DAG rather than a cycle — is still walked twice, under the visit bound.
#[derive(Debug, Default)]
struct Walk {
    /// `/Kids` entries read and nodes entered, against `MAX_NODES_VISITED`.
    ///
    /// Every entry is charged once — one walked into when it is entered, one naming no dictionary,
    /// no object or a node above it where it is skipped — so that a node named `k` times whose
    /// `/Kids` holds `m` entries that are no nodes costs `k × m` of the budget and not `k`
    /// (`doc/adr/5679`).
    visited: usize,
    /// The identities of the nodes above the one being walked — a set, so that asking whether a
    /// kid is one of them costs a lookup rather than a pass over a path up to `MAX_TREE_DEPTH`
    /// long for every kid visited.
    path: BTreeSet<ObjectId>,
    /// Each resource dictionary this walk has resolved through a reference, by the object it is.
    ///
    /// §7.8.3 lets many pages name one resource dictionary by reference, and every node naming
    /// the object shares one handle to it (ADR 2588): the dictionary's own map is shared already
    /// (ADR 4413), and this keeps the page's `Arc<Dictionary>` one allocation per object rather
    /// than one per page. It holds at most one entry per node visited, so `MAX_NODES_VISITED`
    /// bounds it with the walk.
    resources: BTreeMap<ObjectId, Option<Arc<Dictionary>>>,
    /// Whether a node this walk entered states fewer pages than it has `/Kids`
    /// ([`states_too_few`]), which [`reaches_a_page`] looks for on its way.
    understated: bool,
}

impl Walk {
    /// A walk whose root, given to it without its identity, is still known by `root`.
    fn rooted(root: Option<ObjectId>) -> Self {
        Self {
            visited: 0,
            path: root.into_iter().collect(),
            resources: BTreeMap::new(),
            understated: false,
        }
    }

    /// The resource dictionary `node` itself states, shared with every node of this walk that
    /// names the same object, or `None` where the node states none.
    ///
    /// A value that is not a dictionary states none, and the node inherits as though the entry
    /// were absent.
    fn stated_resources(&mut self, document: &Document, node: Node<'_>) -> Option<Arc<Dictionary>> {
        let stated = node.stated_key(document, "Resources")?;
        // not a repair: a null, written or reached, is §7.3.9's absent entry, which the
        // ancestor's value replaces by §7.7.3.4's inheritance.
        let read = if let Object::Reference(id) = stated {
            let read = self
                .resources
                .entry(id)
                .or_insert_with(|| owned_dictionary(document.resolve(&stated)).map(Arc::new))
                .clone();
            (read.is_some() || document.resolve(&stated).is_null()).then_some(read)
        } else {
            let null = stated.is_null();
            let read = owned_dictionary(stated).map(Arc::new);
            (read.is_some() || null).then_some(read)
        };
        read.unwrap_or_else(|| {
            document.record_repair(&repair::RESOURCES_NOT_A_DICTIONARY, site_of(node.id()));
            None
        })
    }

    /// Whether `kid`, named in `node`'s `/Kids`, is `node` itself or a node above it — which
    /// §7.7.3.2's tree cannot state, so stepping over it is a repair and is logged (ADR 3541).
    fn closes_a_cycle(&self, document: &Document, node: Node<'_>, kid: Node<'_>) -> bool {
        let closes = kid
            .id()
            .is_some_and(|id| node.id() == Some(id) || self.path.contains(&id));
        if closes {
            document.record_repair(&repair::PAGE_TREE_CYCLE, site_of(node.id()));
        }
        closes
    }

    /// Whether a walk `depth` levels down has passed `MAX_TREE_DEPTH` or `MAX_NODES_VISITED`:
    /// bounds of this reader's, each a cut on the document's channel (ADR 9630).
    fn past_a_bound(&self, document: &Document, node: Node<'_>, depth: usize) -> bool {
        let (bound, spent, limit) = if depth > MAX_TREE_DEPTH {
            (&repair::PAGE_TREE_DEPTH, depth, MAX_TREE_DEPTH)
        } else if self.visited > MAX_NODES_VISITED {
            (&repair::PAGE_TREE_NODES, self.visited, MAX_NODES_VISITED)
        } else {
            return false;
        };
        document.record_cut(repair::cut(bound, site_of(node.id()), spent, limit));
        true
    }

    /// Steps beneath `node`.
    fn enter(&mut self, node: Node<'_>) {
        self.path.extend(node.id());
    }

    /// Steps back out from beneath `node`, as [`Self::enter`] stepped in.
    fn leave(&mut self, node: Node<'_>) {
        if let Some(id) = node.id() {
            self.path.remove(&id);
        }
    }
}

/// The dictionary an object is, or the dictionary of the stream it is, taken without a copy where
/// it is a dictionary — the reading [`Object::as_dict`] gives, owned.
fn owned_dictionary(object: Object) -> Option<Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        other => other.as_dict().cloned(),
    }
}

/// A node of the page tree, as the walk holds it: by name where the file named it.
///
/// §7.7.3.2 makes `/Kids` "an array of indirect references to the immediate children of this
/// node", so nearly every node a walk meets arrives as an object number — and copying the
/// object out of the document to ask it two questions is the whole cost of the walk. A
/// thousand-page document has a `/Kids` a thousand entries wide, and finding page *n* in it
/// used to hand the walk *n* page dictionaries, each with its `/Annots`, its `/Resources` and
/// its `/Contents`, so that Table 30's `/Count` could be read off it and the copy dropped: 17.1%
/// of a document-wide search (ADR 0330).
///
/// So a node is a *name* until something needs the node itself, and the only thing that does is
/// [`build_page`] — once per lookup, on the page that was asked for.
#[derive(Debug, Clone, Copy)]
enum Node<'a> {
    /// A child of a `/Kids` array, read one entry at a time through its object number.
    Indirect(ObjectId),
    /// A node this walk was handed whole: the root, which the catalogue resolved, a page found
    /// by [`Pages::new`]'s scan, or a `/Kids` entry a producer wrote out directly instead of by
    /// reference. The identity is carried beside it because a dictionary does not know its own
    /// object number.
    Direct(&'a Dictionary, Option<ObjectId>),
}

impl<'a> Node<'a> {
    /// The node a `/Kids` entry names, or `None` where the entry names no node at all.
    ///
    /// A reference is what §7.7.3.2 asks for and is the whole point of this type. The other two
    /// are what producers write anyway and what resolving the entry used to accept without
    /// anybody deciding to: a dictionary written straight into the array, and a stream, which
    /// has a dictionary and is not a page but was read as one before this and still is.
    ///
    /// A `null` is none of the three and answers `None` here, which Errata Collection 3's Issue
    /// #271 turns from this reader's reading into the entry's own rule: it inserts *null entries
    /// shall not be present* into Table 30's `/Kids` cell, so stepping over one is a recovery
    /// from a file the standard now calls malformed rather than an interpretation of a legal
    /// array.
    fn of(entry: &'a Object) -> Option<Self> {
        match entry {
            Object::Reference(id) => Some(Self::Indirect(*id)),
            Object::Dictionary(dict) => Some(Self::Direct(dict, None)),
            Object::Stream(stream) => Some(Self::Direct(&stream.dict, None)),
            _ => None,
        }
    }

    /// [`Self::of`] for an element of `parent`'s `/Kids`, which Table 30 makes "an array of
    /// indirect references": an element that is neither a reference nor a dictionary is skipped,
    /// and the skip is logged (ADR 3541).
    fn kid(document: &Document, parent: Node<'_>, entry: &'a Object) -> Option<Self> {
        let kid = Self::of(entry);
        if kid.is_none() {
            document.record_repair(&repair::KIDS_ENTRY_NOT_A_NODE, site_of(parent.id()));
        }
        kid
    }

    /// One entry of this node as the file states it, a reference left unfollowed, or `None` where
    /// this is not a dictionary at all — [`Self::key`] before §7.3.10's chain is followed.
    fn stated_key(self, document: &'a Document, key: &str) -> Option<Object> {
        match self {
            Self::Indirect(id) => document.stated_key_of(id, key),
            Self::Direct(dict, _) => Some(dict.get(key).cloned().unwrap_or(Object::Null)),
        }
    }

    /// One entry of this node, resolved, or `None` where this is not a dictionary at all.
    ///
    /// The distinction is [`Document::get_key_of`]'s and the reason it exists: a `/Kids` entry
    /// naming something that is not a dictionary is neither a node nor a page, and a walk that
    /// read it as a page with no entries would count it and shift every later page's index.
    fn key(self, document: &'a Document, key: &str) -> Option<Object> {
        match self {
            Self::Indirect(id) => document.get_key_of(id, key),
            Self::Direct(dict, _) => Some(document.get_key(dict, key)),
        }
    }

    /// Which object this node is, where it was reached through one. See [`Page::id`].
    fn id(self) -> Option<ObjectId> {
        match self {
            Self::Indirect(id) => Some(id),
            Self::Direct(_, id) => id,
        }
    }

    /// The node's own dictionary, copied out of the document where it took one.
    ///
    /// The one copy the walk makes, and it makes it for the page it was asked for rather than
    /// for every page it stepped over.
    fn dictionary(self, document: &Document) -> Option<Dictionary> {
        match self {
            Self::Indirect(id) => document.value_of(id).as_dict().cloned(),
            Self::Direct(dict, _) => Some(dict.clone()),
        }
    }
}

/// Whether a node states that it is a page tree *node* rather than a page object.
///
/// §7.7.3.3 Table 31 makes `/Type` required of a page object, and says which name it takes:
///
/// > ( Required ) The type of PDF object that this dictionary describes; shall be Page for a
/// > page object or Template for an invisible Template page (see 12.7.7, "Named pages").
///
/// So a dictionary saying `/Type /Pages` has said in its own words that it is neither. §7.7.3.2
/// Table 30 then makes `/Kids` required of the node it says it is, and a node whose required
/// children are absent has *no* children rather than being one:
///
/// > ( Required ) An array of indirect references to the immediate children of this node. The
/// > children shall only be page objects or other page tree nodes.
///
/// The question is only ever asked where `/Kids` is missing, and the asymmetry is the point.
/// A dictionary with no `/Kids` and no `/Type` is a leaf, because a page object that omits the
/// entry is common and trusting `/Type` in that direction would drop those pages from their
/// documents. A dictionary with no `/Kids` and `/Type /Pages` is the file contradicting itself,
/// and this reads the entry the file *did* write rather than drawing a node as a page.
///
/// Where that empties the tree, [`Pages::new`]'s recovery scan asks every object what it says
/// it is — which is how the witness in `doc/corpora/format-corpus` finds its page — and where
/// the scan finds nothing the document has no first page and says so. ADR 0305.
fn declares_a_node(document: &Document, node: Node<'_>) -> bool {
    node.key(document, "Type")
        .as_ref()
        .and_then(Object::as_name)
        .is_some_and(|kind| kind.as_bytes() == b"Pages")
}

/// Attributes a page inherits from its ancestors.
#[derive(Debug, Clone, Default)]
struct Inherited {
    /// Shared rather than copied, because every page beneath the node that states it reads it.
    resources: Option<Arc<Dictionary>>,
    media_box: Option<[f32; 4]>,
    /// Why the nearest node that *wrote* `/MediaBox` supplied no usable rectangle.
    ///
    /// Read only where `media_box` is `None`, and it exists because a file that states the entry
    /// and states something unusable has made a different mistake from one that states nothing at
    /// all — and the two unusable values are different mistakes from each other again.
    /// [`MediaBoxSubstitution`] is what tells a reader which.
    media_box_fault: Option<MediaBoxSubstitution>,
    crop_box: Option<[f32; 4]>,
    /// Whether the array `media_box`, and the one `crop_box`, was read from holds more than §7.9.5's
    /// four numbers. The page that uses the box is where that is logged ([`build_page`]).
    past_four: [bool; 2],
    rotate: Option<i64>,
    /// Whether the walk up `/Parent` stopped at this reader's bound, so an entry it found nowhere
    /// may be stated above where it stopped: an absence is then not the file's, and is not logged
    /// as a repair of it (ADR 3541).
    cut_short: bool,
}

impl Inherited {
    /// Overlays the inheritable attributes present on `node`.
    ///
    /// Values found deeper in the tree win, which is what "inherited" means: the nearest
    /// ancestor's value applies, not the root's.
    fn overlay(&self, document: &Document, node: Node<'_>, walk: &mut Walk) -> Self {
        // not a repair: an entry the node does not state is Null, its absence, not a default value.
        let entry = |key| node.key(document, key).unwrap_or(Object::Null);
        // A node that states the entry and states something unusable does not take the ancestor's
        // rectangle away — the file has still said how big the page is, one level up — so the
        // value falls back and only the *fault* is remembered, for the case where nothing falls
        // back to.
        let [mut media_past, mut crop_past] = self.past_four;
        let (media_box, media_box_fault) = match entry("MediaBox") {
            Object::Null => (self.media_box, self.media_box_fault),
            stated => match usable_media_box(document, &stated) {
                Ok(rectangle) => {
                    media_past = past_four(&stated);
                    (Some(rectangle), None)
                }
                Err(fault) => (self.media_box, Some(fault)),
            },
        };
        let crop_stated = entry("CropBox");
        let crop_box = stated_crop_box(document, &crop_stated, node.id());
        if crop_box.is_some() {
            crop_past = past_four(&crop_stated);
        }
        Self {
            resources: walk
                .stated_resources(document, node)
                .or_else(|| self.resources.clone()),
            media_box,
            media_box_fault,
            crop_box: crop_box.or(self.crop_box),
            past_four: [media_past, crop_past],
            rotate: stated_rotation(document, &entry("Rotate"), node.id()).or(self.rotate),
            cut_short: self.cut_short,
        }
    }
}

/// A `/CropBox` (or another optional boundary) as the node at `id` states it: `None` where it is
/// absent, and where it is no rectangle, which is read as absent and logged (ADR 3541).
fn stated_rectangle(document: &Document, entry: &Object, id: Option<ObjectId>) -> Option<[f32; 4]> {
    if entry.is_null() {
        return None;
    }
    let read = rectangle(document, entry);
    if read.is_none() {
        document.record_repair(&repair::PAGE_BOUNDARY_UNUSABLE, site_of(id));
    }
    read
}

/// A `/CropBox` as the node at `id` states it, where it is a rectangle that encloses an area.
///
/// **A box enclosing no area is read as absent, and that is a repair**, logged as
/// `PAGE_BOUNDARY_UNUSABLE` beside the box that is no rectangle at all. §7.7.3.4 inherits an
/// attribute only where it "is omitted from a page object", and `[0 0 0 0]` — the form damaged
/// files write — is stated rather than omitted; no clause says what a crop box that encloses
/// nothing crops to. Reading it as absent makes it what an absent one is: "inherited from an
/// ancestor node", or Table 31's default, the media box, where no ancestor states one. The
/// ancestor's box is still the file's own statement of the page's crop, which a reader of the
/// media box instead would set aside (ADR 7861).
fn stated_crop_box(document: &Document, entry: &Object, id: Option<ObjectId>) -> Option<[f32; 4]> {
    let stated = stated_rectangle(document, entry, id)?;
    if has_area(stated) {
        return Some(stated);
    }
    document.record_repair(&repair::PAGE_BOUNDARY_UNUSABLE, site_of(id));
    None
}

/// A `/Rotate` as the node at `id` states it: Table 31 makes it an integer, so a real of integral
/// value is the integer it spells (ADR 9716) and anything else is read as absent — the ancestor's
/// value, or none. Both are logged.
fn stated_rotation(document: &Document, entry: &Object, id: Option<ObjectId>) -> Option<i64> {
    if entry.is_null() {
        return None;
    }
    let read = document.integer(entry, site_of(id));
    if read.is_none() {
        document.record_repair(&repair::ROTATE_NOT_AN_INTEGER, site_of(id));
    }
    read
}

/// Why a page's [`Page::media_box`] is [`Page::DEFAULT_MEDIA_BOX`] rather than the file's own.
///
/// ISO 32000-2 §7.7.3.3 Table 31 makes `/MediaBox` "( Required; inheritable )", and §7.7.3.4
/// says where an inheritable required entry may be written instead:
///
/// > If such an attribute is omitted from a page object, its value shall be inherited from an
/// > ancestor node in the page tree. If the attribute is a required one, a value shall be
/// > supplied in an ancestor node.
///
/// A page whose whole ancestry states no usable rectangle has broken both sentences, and the
/// standard states no recovery for it — so the geometry every mark on such a page is placed
/// against is this program's rather than the producer's, and that is a *choice* rather than a
/// reading. This is what makes the choice sayable; `crate::content::Unsupported::MediaBox` is
/// where it gets said. ADR 0389.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaBoxSubstitution {
    /// No node in the page's ancestry writes `/MediaBox` at all.
    Absent,
    /// A node writes it, and no node writes §7.9.5's rectangle: four numbers, each finite.
    NotARectangle,
    /// A node writes §7.9.5's rectangle and it encloses no area.
    ///
    /// §7.9.5 admits the value at the *type* level and says so in as many words —
    ///
    /// > NOTE Rectangles can have a width of zero or height of zero.
    ///
    /// — which is why this is not [`Self::NotARectangle`]: the array is a rectangle, and the
    /// requirement it fails is Table 31's, that this particular rectangle "shall define the
    /// boundaries of the physical medium on which the page shall be displayed or printed". A
    /// medium of zero extent bounds nothing, so §7.7.3.4's "a value shall be supplied in an
    /// ancestor node" is unmet exactly as it is when the entry is absent.
    ///
    /// It is a third variant rather than a wider [`Self::NotARectangle`] because the two are
    /// different mistakes by the producer, and because this reader had no name for it: the
    /// enum's own vocabulary said the only two ways to fail were absence and malformation, and
    /// the case §7.9.5's NOTE describes went through both tests and out the other side. ADR 0410.
    Empty,
}

/// Whether `value`, resolved, is one this reader takes for the inheritable entry `key` of Table 31,
/// rather than reading on to an ancestor's.
///
/// The predicate [`Inherited::overlay`] applies through its four readings, without their log: a
/// writer that moves a page asks it (`crate::page_tree_edit::inheritance`), and what a writer asks
/// is not a repair of the page.
pub(crate) fn supplies_attribute(document: &Document, key: &str, value: &Object) -> bool {
    match key {
        "Resources" => value.as_dict().is_some(),
        "MediaBox" | "CropBox" => rectangle(document, value).is_some_and(has_area),
        "Rotate" => value.as_integral().is_some(),
        _ => false,
    }
}

/// Whether an array read as a rectangle holds more than the four numbers §7.9.5 has it state:
/// "\[a] rectangle shall be written as an array of four numbers".
fn past_four(stated: &Object) -> bool {
    stated.as_array().is_some_and(|numbers| numbers.len() > 4)
}

/// Reads a rectangle's four numbers, normalising the corner order; an array of more is read by its
/// first four, which each caller logs where the box is used ([`past_four`]).
///
/// PDF rectangle arrays are two opposite corners in any order, so `[0 842 595 0]` is the
/// same rectangle as `[0 0 595 842]`. Producers emit both.
fn rectangle(document: &Document, array: &Object) -> Option<[f32; 4]> {
    let items = array.as_array()?;
    if items.len() < 4 {
        return None;
    }

    let mut values = [0f32; 4];
    for (slot, item) in values.iter_mut().zip(items) {
        *slot = finite(document.resolve(item).as_number()?)?;
    }

    Some([
        values[0].min(values[2]),
        values[1].min(values[3]),
        values[0].max(values[2]),
        values[1].max(values[3]),
    ])
}

/// A stated `/MediaBox` that can serve as a page's extent, or why it cannot.
///
/// Two questions in order, because the standard asks them in two places. §7.9.5 decides whether
/// the array is a rectangle at all; Table 31 then requires *this* rectangle to "define the
/// boundaries of the physical medium on which the page shall be displayed or printed", which one
/// enclosing no area does not — and §7.9.5's own NOTE makes such a value well formed, so nothing
/// earlier in the read rejects it.
///
/// **Only the media box asks the second question**, and that asymmetry is the clause's rather
/// than this reader's convenience: §14.11.2.1 gives the crop, bleed, trim and art boxes a
/// *default* — "\[t]he default value is the page's media box", "the page's crop box" — so an empty
/// one falls back to a
/// larger box that is already known good, and [`build_page`] has done exactly that for all four
/// since they were read. The media box is what they fall back *to*, so there is nothing behind
/// it and an empty one takes the whole page's geometry with it.
fn usable_media_box(
    document: &Document,
    stated: &Object,
) -> Result<[f32; 4], MediaBoxSubstitution> {
    let rectangle = rectangle(document, stated).ok_or(MediaBoxSubstitution::NotARectangle)?;
    // `rectangle` has already put the corners in ascending order, so a strict comparison is the
    // whole test for "encloses an area".
    if rectangle[2] > rectangle[0] && rectangle[3] > rectangle[1] {
        Ok(rectangle)
    } else {
        Err(MediaBoxSubstitution::Empty)
    }
}

/// One of §14.11.2's five page boundaries.
///
/// The vocabulary is shared by two clauses that name a boundary rather than stating one:
/// §12.2's `/ViewArea`, `/ViewClip`, `/PrintArea` and `/PrintClip` each hold "the key
/// designating the relevant page boundary in the page object", and §14.11.2.2's box colour
/// information dictionary has an entry per boundary. So this is the key, and [`Page::boundary`]
/// is the rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Boundary {
    /// `/MediaBox`: "the boundaries of the physical medium on which the page is to be
    /// printed".
    Media,
    /// `/CropBox`: "the region to which the contents of the page shall be clipped (cropped)
    /// when displayed or printed". The default everywhere a boundary is named.
    #[default]
    Crop,
    /// `/BleedBox`: "the region to which the contents of the page shall be clipped when
    /// output in a production environment".
    Bleed,
    /// `/TrimBox`: "the intended dimensions of the finished page after trimming".
    Trim,
    /// `/ArtBox`: "the extent of the page's meaningful content (including potential
    /// white-space) as intended by the page's creator".
    Art,
}

impl Boundary {
    /// One of Table 31's five box keys, or `None` for a name that is not one.
    #[must_use]
    pub fn read(name: &pdf_syntax::Name) -> Option<Self> {
        match name.as_bytes() {
            b"MediaBox" => Some(Self::Media),
            b"CropBox" => Some(Self::Crop),
            b"BleedBox" => Some(Self::Bleed),
            b"TrimBox" => Some(Self::Trim),
            b"ArtBox" => Some(Self::Art),
            _ => None,
        }
    }
}

/// The two pairs of §14.11.2 boundaries §12.2's Table 147 names, as a document states them.
///
/// A pair each because the table states two, and they differ only in which output they are
/// about: `/ViewArea` and `/ViewClip` decide what a *screen* shows, `/PrintArea` and
/// `/PrintClip` what is "rendered when printing the document". Carried together because they
/// are read together, off one catalog, and a page built from one of them is the same page built
/// from the other with two of its four rectangles swapped. ADR 1227.
#[derive(Debug, Clone, Copy)]
struct Boundaries {
    /// Table 147's `/ViewArea` and `/ViewClip`, in that order.
    view: (Boundary, Boundary),
    /// Table 147's `/PrintArea` and `/PrintClip`, in that order.
    print: (Boundary, Boundary),
}

/// How a reader knows that an object whose dictionary is damaged is a page at all.
///
/// The two are different claims about the file and a reader owes the difference out loud, which
/// is why they are a type rather than a `bool`: the first is Table 31's own required entry read
/// off the producer's bytes, and the second is an inference from what §7.7.3.2 lets a page tree
/// node be.
///
/// **There is no third, and the reason is worth having before a round adds one.** `doc/todo/03`
/// section 34 named one — resynchronising past a value that will not parse, so that a `/Type /Page`
/// four bytes past the damage could be read — and ADR 0787 closed it. Both variants below name
/// evidence that reached this reader through an unbroken tokenisation from the object's own `<<`,
/// which is what makes the entries carrying it the producer's; a variant naming evidence read
/// across a gap would be naming an entry one byte of damage can manufacture, and it is the
/// *discriminating* entry that gets manufactured.
/// `pdf-model/tests/damaged_page_dictionaries.rs::the_third_door`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageIdentification {
    /// The entries whole before the damage state Table 31's `/Type /Page` themselves.
    ///
    /// The declaration the whole recovery scan rests on, read off the prefix rather than off a
    /// dictionary. ADR 0784.
    ItsOwnDeclaration,
    /// §7.7.3.2's `/Kids` names the object, and one entry whole before the damage is one only a
    /// page object may carry.
    ///
    /// The name is the entry that discriminated — where the prefix holds several, the first in
    /// the order [`pdf_syntax::Dictionary`] keeps them, which §7.3.7 makes as good as any other.
    /// ADR 0786.
    TheTreeAndAPageOnlyEntry(&'static str),
}

/// What is known about a page whose dictionary the file states only in part.
///
/// ISO 32000-2 §7.3.7 makes a dictionary "a sequence of key-value pairs enclosed in double
/// angle brackets" and states no extent for one beyond that closing `>>`, so a reader that
/// never reaches it does not know how many entries the producer wrote. What it does know is
/// what is here: how many were whole, where the bytes stopped being readable, and what stopped
/// them. `pdf_syntax::Parser::parse_damaged_dictionary` carries the reading; ADR 0784 carries
/// the argument for taking such a prefix at all, and ADR 0786 the second door by which one
/// arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryDamage {
    /// How many key–value pairs were read whole before the damage.
    pub entries: usize,
    /// The byte offset in the file at which reading stopped.
    pub stopped_at: usize,
    /// What stopped it, in the parser's own words.
    pub reason: String,
    /// How this reader knows the object is a page, which is not the same claim for every one.
    pub identification: PageIdentification,
}

/// One page of a document.
#[derive(Debug, Clone)]
pub struct Page {
    /// Which object the page *is*, where it was reached through one.
    ///
    /// A page is always an indirect object in a well-formed file — §7.7.3.2's `/Kids` is "an
    /// array of indirect references" — so this is `Some` for every page reached through the tree
    /// and for every page found by [`Pages`]' scan. It is `None` for [`Pages::detached`], which
    /// builds a page from a dictionary a caller already holds (§12.7.7's templates).
    ///
    /// **It exists because an *edit* has to be filed against a page.** A markup annotation a
    /// person adds belongs to the page they added it on, and `ViewState` — which is a log beside
    /// an immutable document — has no other key to file it under. `Pages::indices` inverts the
    /// tree for the same question in two other places, and doing that a third time inside the
    /// interpreter would put a page-tree walk on the render path.
    pub id: Option<ObjectId>,
    /// Which page an import appended this is, counted from the first, where it is one.
    ///
    /// `None` for every page of the document's own tree. A §12.7.8.3.3 template page appended
    /// twice is one dictionary drawn twice, its widgets the same objects on both, and the values
    /// a renaming template's `/Fields` state belong to one appended page's copies and not to the
    /// other's — so this, and not [`Self::id`], is what tells the interpreter whose they are
    /// (ADR 6205). Set by [`Pages::get`], the one place an added page is built.
    pub appended: Option<usize>,
    /// The page dictionary.
    pub dict: Dictionary,
    /// The resource dictionary in effect, after inheritance.
    ///
    /// Shared with every other page of one [`Pages::every`] that names the same dictionary, by
    /// reference or by inheriting it, because §7.8.3 lets a producer write one resource
    /// dictionary for many pages and a copy per page multiplies it by them (ADR 2588). A caller
    /// that changes it changes its own copy: [`Arc::make_mut`] copies a dictionary another page
    /// still holds.
    pub resources: Arc<Dictionary>,
    /// The media box, after inheritance, as `[x0, y0, x1, y1]`.
    pub media_box: [f32; 4],
    /// Set where [`Self::media_box`] is [`Self::DEFAULT_MEDIA_BOX`] because the file states none.
    ///
    /// `None` for every page whose ancestry supplies §7.7.3.3's required entry, which is every
    /// page of every conforming file. Where it is set, the whole page's geometry — its size, and
    /// therefore where each of its marks lands on a raster — is this program's guess, and
    /// `crate::content::interpret` says so out loud rather than letting a guessed page look like
    /// a stated one.
    pub substituted_media_box: Option<MediaBoxSubstitution>,
    /// Set where [`Self::dict`] is only the part of the page's dictionary the file states
    /// readably, rather than the whole of what its producer wrote.
    ///
    /// `None` for every page whose object parses, which is every page of every conforming file
    /// and of nearly every damaged one. Where it is set, each entry in `dict` is the producer's
    /// own and every entry the producer wrote *after* the damage is missing — so each of Table
    /// 31's absent entries is being read as a default this reader chose rather than as a value
    /// the file did not state, and `crate::content::interpret` says so out loud. ADR 0784.
    pub damaged_dictionary: Option<DictionaryDamage>,
    /// The crop box, after inheritance, defaulting to the media box.
    pub crop_box: [f32; 4],
    /// Whether the page object, or an ancestor it inherits the entry from, states a usable
    /// `/CropBox` — rather than [`Self::crop_box`] being the media box by default.
    ///
    /// Kept because §14.11.2.2's Table 396 conditions an entry on it: the `/CropBox` style
    /// "shall be ignored if no crop box is defined in the page object", and an inherited value is
    /// the page object's own under §7.7.3.4. The other three boxes are not inheritable, so
    /// [`Self::defines`] reads them off [`Self::dict`]. ADR 2440.
    pub crop_box_defined: bool,
    /// §14.11.2.1's bleed box, defaulting to the crop box. Not inheritable (§7.7.3.4).
    pub bleed_box: [f32; 4],
    /// §14.11.2.1's trim box, defaulting to the crop box. Not inheritable (§7.7.3.4).
    pub trim_box: [f32; 4],
    /// §14.11.2.1's art box, defaulting to the crop box. Not inheritable (§7.7.3.4).
    pub art_box: [f32; 4],
    /// The region actually displayed: §12.2's `/ViewArea` boundary, the crop box by default.
    ///
    /// This is what the rasteriser draws and what [`Self::width`] and [`Self::height`]
    /// measure, and for every document that states no `/ViewArea` it *is* `crop_box` —
    /// Table 147's default for the entry is `CropBox`, and 0 of the 974 corpus documents
    /// state anything else. Kept as its own field rather than overwriting `crop_box`, because
    /// the crop box is what the file says and this is what a preference did with it.
    pub display_box: [f32; 4],
    /// The region the contents are clipped to: §12.2's `/ViewClip` boundary.
    ///
    /// Distinct from [`Self::display_box`] because the clause makes them distinct entries:
    /// one is "the area of a page that shall be displayed", the other "the page boundary to
    /// which the contents of a page shall be clipped when viewing the document on the
    /// screen". A document may display the media box while clipping to the trim box, and the
    /// margin between them is then blank rather than absent.
    pub clip_box: [f32; 4],
    /// The region rendered onto paper: §12.2's `/PrintArea` boundary, the crop box by default.
    ///
    /// The print half of the pair above, and a separate field for the reason there are two
    /// entries: Table 147 states `/PrintArea` as "\[t]he name of the page boundary representing
    /// the area of a page that shall be rendered when printing the document", against
    /// `/ViewArea`'s "when viewing the document on the screen", so one page has both answers at
    /// once and which of them is drawn is decided by what the output is for.
    /// [`Self::render_for_printing`] is where that decision is carried out. ADR 1227.
    pub print_box: [f32; 4],
    /// The region paper contents are clipped to: §12.2's `/PrintClip` boundary.
    ///
    /// [`Self::clip_box`]'s print half, on the same footing: "\[t]he name of the page boundary to
    /// which the contents of a page shall be clipped when printing the document". ADR 1227.
    pub print_clip_box: [f32; 4],
    /// Clockwise rotation in degrees, normalised to 0, 90, 180 or 270.
    pub rotate: u16,
    /// §7.7.3.3 Table 31's `/UserUnit`: how big a default user space unit is.
    ///
    /// > A positive number that shall give the size of default user space units, in
    /// > multiples of 1 ⁄ 72 inch. The range of supported values shall be
    /// > implementation-dependent. Default value: 1.0 (user space unit is 1 ⁄ 72 inch).
    ///
    /// So a page is `width() × user_unit` seventy-seconds of an inch across, and a device
    /// asked to draw at a resolution has to scale by it. Table 31 does **not** mark the
    /// entry inheritable, and §7.7.3.4 says "attributes that are not explicitly identified
    /// in the table as inheritable shall not be inherited", so it is read from the page
    /// object alone — unlike `/MediaBox`, `/CropBox`, `/Resources` and `/Rotate`, which are
    /// the four entries beside it that are.
    pub user_unit: f32,
}

impl Page {
    /// A4, used when a page declares no media box anywhere in its ancestry.
    ///
    /// The specification makes `/MediaBox` required, but files omit it, and every viewer
    /// substitutes a default rather than refusing the page. A4 is chosen over US Letter
    /// because this project's corpus and locale are metric; the choice is visible here
    /// rather than buried at a call site.
    ///
    /// **It stays A4, and that is principle 5 rather than inertia.** `pdftoppm`, `mutool` and
    /// `gs` all draw such a page 612 × 792, and moving to match them would be curve-fitting to
    /// three renderers on a question ISO 32000-2 answers nowhere — the standard requires the
    /// entry and states no default for a file that omits it. What the disagreement earns is a
    /// *report*, not a new constant: [`Self::substituted_media_box`] carries the fact and
    /// `crate::content::Unsupported::MediaBox` says it. ADR 0389.
    pub const DEFAULT_MEDIA_BOX: [f32; 4] = [0.0, 0.0, 595.276, 841.89];

    /// Returns the visible width in PDF units: the width of [`Self::display_box`].
    #[must_use]
    pub fn width(&self) -> f32 {
        self.display_box[2] - self.display_box[0]
    }

    /// Returns the visible height in PDF units: the height of [`Self::display_box`].
    #[must_use]
    pub fn height(&self) -> f32 {
        self.display_box[3] - self.display_box[1]
    }

    /// Puts this page onto Table 147's *print* pair of boundaries, for an operation rendering
    /// it onto paper.
    ///
    /// §12.2 states two pairs of §14.11.2 boundaries and the difference between them is which
    /// output each is about. `/ViewClip` is "\[t]he name of the page boundary to which the
    /// contents of a page shall be clipped when viewing the document on the screen" and
    /// `/PrintClip` "\[t]he name of the page boundary to which the contents of a page shall be
    /// clipped when printing the document"; `/ViewArea` and `/PrintArea` are the same sentence
    /// about the area displayed. So one page holds both answers and which of them
    /// [`Self::display_box`] and [`Self::clip_box`] carry is decided by what the output is for
    /// — `crate::optional_content::Purpose::Print` and nothing else.
    ///
    /// **The selection is here and the decision is the caller's**, which is `CLAUDE.md`'s rule
    /// 1 in the shape every other host-stated fact takes: this crate is never told what a person
    /// is doing and never infers it, so an operation that has said it is producing paper says so
    /// again here. `pdf_transform`'s named-box render writes the two rectangles directly for the
    /// same reason.
    ///
    /// Idempotent: [`Self::print_box`] and [`Self::print_clip_box`] are left where they are, so
    /// a page put onto them twice is the page put onto them once. ADR 1227.
    pub fn render_for_printing(&mut self) {
        self.display_box = self.print_box;
        self.clip_box = self.print_clip_box;
    }

    /// The rectangle one of §14.11.2's five boundaries names on this page.
    ///
    /// Every one of them has been defaulted and intersected with the media box already, which
    /// is §14.11.2.1's own rule for all four of the others: "\[i]f the bounds of the crop,
    /// trim, bleed or art box extends outside of the bounds of the media box, a processor
    /// shall treat the box as its intersection with the media box."
    #[must_use]
    pub fn boundary(&self, boundary: Boundary) -> [f32; 4] {
        match boundary {
            Boundary::Media => self.media_box,
            Boundary::Crop => self.crop_box,
            Boundary::Bleed => self.bleed_box,
            Boundary::Trim => self.trim_box,
            Boundary::Art => self.art_box,
        }
    }

    /// Whether the page object defines one of §14.11.2's boundaries, rather than taking it by
    /// default — Table 396's condition on each of its entries ("\[t\]his entry shall be ignored if
    /// no crop box is defined in the page object", and the same sentence for the bleed, trim and
    /// art boxes).
    ///
    /// The media box is always defined: §7.7.3.3 requires it, and a page whose ancestry omits it
    /// is drawn on [`Self::DEFAULT_MEDIA_BOX`] with a report rather than on no box. ADR 2440.
    #[must_use]
    pub fn defines(&self, document: &Document, boundary: Boundary) -> bool {
        let key = match boundary {
            Boundary::Media => return true,
            Boundary::Crop => return self.crop_box_defined,
            Boundary::Bleed => "BleedBox",
            Boundary::Trim => "TrimBox",
            Boundary::Art => "ArtBox",
        };
        rectangle(document, &document.get_key(&self.dict, key)).is_some()
    }

    /// Returns the content streams for this page, concatenated and decoded.
    ///
    /// `/Contents` may be one stream or an array of them. ISO 32000-2 §7.7.3.3, Table 31:
    ///
    /// > If the value is an array, the effect shall be as if all of the streams in the array
    /// > were concatenated with at least one white-space character added between the streams'
    /// > data, in order, to form a single stream.
    ///
    /// The same entry says the division "may occur only at the boundaries between lexical
    /// tokens", so no token is split across two parts; what joining keeps whole is everything
    /// else — an operator's operands in one part and the operator in the next, a `q` in one part
    /// and its `Q` in another. The white space is a newline, so that a part ending in a token and
    /// the next starting with one are never run together.
    ///
    /// Equivalent to [`Self::content_with_report`], discarding the report. Prefer that one
    /// anywhere the result reaches a user: a part that does not decode contributes nothing,
    /// and a page silently short of a content stream is indistinguishable from a page that
    /// was meant to be empty.
    #[must_use]
    pub fn content(&self, document: &Document) -> Vec<u8> {
        self.content_with_report(document).0
    }

    /// The same, also naming the content streams that could not be decoded.
    ///
    /// A `/Contents` part fails to decode when its filter chain is one this reader does not
    /// implement — `LZWDecode` is the one that occurs — or when the stream is damaged. Both
    /// produce a page missing some or all of its drawing, and neither is visible in the
    /// result: the page renders, it is simply not the page the document describes.
    ///
    /// Returning the failures rather than swallowing them is what lets `interpret` report
    /// them, which principle 3 of `CLAUDE.md` requires of every layer.
    #[must_use]
    pub fn content_with_report(&self, document: &Document) -> (Vec<u8>, Vec<ContentIssue>) {
        // **This function used to assemble the parts itself, and now it drains the reader that
        // does.** The interpreter reads a page's `/Contents` through a fixed window (ADR 0365,
        // `crate::content::reader`), and two assemblies of one entry — Table 31's parts, its
        // white space between them, its bound on the whole — is exactly the second decode path
        // `doc/HANDOVER.md` trap 6 is about. So there is one, and this is the caller that
        // pays the allocation the window exists to avoid: an examiner, a test, a census.
        let mut reader = crate::content::reader::ContentReader::for_page(document, self);
        let bytes = reader.read_to_end();
        (bytes, reader.take_issues())
    }
}

/// A page beside the tree: one an import added to what a person has open (ISO 32000-2
/// §12.7.8.3.3), which [`crate::view::ViewState::pages_of`] puts after the tree's own.
#[derive(Debug, Clone)]
pub(crate) struct AddedPage {
    /// What it is made of.
    pub(crate) page: crate::view::AppendedPage,
    /// The object the page is, or is written as: the page a second file brought, or the number
    /// held for a page made of a template of this document (ADR 10337). `None` for one no save can
    /// put in the page tree.
    pub(crate) id: Option<ObjectId>,
}

/// The pages of a document, resolved on demand.
///
/// [`Self::new`] answers the pages of the **file**, which is its page tree's. What a person has
/// open may hold more, once an import added some, and
/// [`crate::view::ViewState::pages_of`] answers those: the same questions of the same type, so
/// whoever takes a `&Pages` answers for an added page without knowing of one (ADR 10227).
#[derive(Debug)]
pub struct Pages<'a> {
    document: &'a Document,
    root: Option<Dictionary>,
    /// Which object the root node is, so that a one-node tree's leaf knows its own identity.
    root_id: Option<ObjectId>,
    /// How many pages this document has.
    ///
    /// Table 30's `/Count` wherever the tree yields a page, which is what makes opening a large
    /// document cheap, and wherever the tree yields none and the recovery below found none
    /// either — a `/Count` this reader could not check is still the only statement anybody has
    /// made. [`Self::scanned`]'s length where the recovery *did* find pages, because there the
    /// entry has been checked against the descendants Table 30 defines it by and contradicted.
    /// [`Pages::new`] has the reading.
    count: usize,
    /// §12.2's four boundary entries, read once with the catalog.
    ///
    /// Here rather than per page because they are a property of the *document*, and read at
    /// all because a page cannot say which boundary is displayed without them. The cost is
    /// one dictionary lookup in a catalog this function already holds — 58 of the 974 corpus
    /// documents state a `/ViewerPreferences` at all and none of them states any of the four.
    ///
    /// **Two pairs, because Table 147 states two and this program now produces both outputs.**
    /// `/PrintArea` and `/PrintClip` name the same §14.11.2 boundaries as `/ViewArea` and
    /// `/ViewClip` and default the same way, of a renderer producing *paper*, and a page is
    /// rendered for paper here since ADR 1180's print operation. ADR 1227.
    boundaries: Boundaries,
    /// Pages found by scanning, where the page *tree* yielded none.
    ///
    /// Empty for every document whose tree yields a page, which is every well-formed file —
    /// see [`Pages::new`] for why this exists, what it costs and where it declines to run.
    scanned: Arc<[Recovered]>,
    /// How many walks of the tree [`Self::index_of`] and [`Self::indices`] have begun, which
    /// [`Self::searches`] answers.
    ///
    /// One relaxed increment a walk, never one a node, so that the cost a caller pays for a
    /// reference — a walk apiece, or one map — is a number a test can count where a clock under
    /// load would lie about it (ADR 3420). Atomic so that `Pages` stays `Sync`.
    searches: AtomicUsize,
    /// What the document's one page tree has cost so far, which [`Self::nodes_visited`] answers.
    read: Arc<PageTreeRead>,
    /// The pages after the tree's, none of a file read alone.
    added: Vec<AddedPage>,
    /// The order a person gave all of them, where they gave one: every answer about a place is then
    /// through it (ADR 11675).
    order: Option<Arc<PageOrder>>,
}

impl<'a> Pages<'a> {
    /// Builds a page index for a document.
    ///
    /// Reads only the catalogue and the root of the page tree; individual pages are found
    /// when asked for.
    ///
    /// **What it reads is read once per document.** The count, the believed flag's descent and
    /// the recovery scan are a function of the bytes alone, and a file decides whether they cost
    /// a lookup or a walk of every object — a tree leading nowhere made every page arriving on
    /// screen and every thumbnail scan the whole file again (review 2497, D03; review 2498, R07).
    /// So they are kept in [`Document::derived`] as the field inheritance is (ADR 2448), and a
    /// second `Pages::new` costs a lookup and a copy of the root. ADR 4459.
    #[must_use]
    pub fn new(document: &'a Document) -> Self {
        let shared = document.derived::<PageTreeRead>();
        let read = shared.read.get_or_init(|| Read::of(document));
        Self {
            document,
            root: read.root.clone(),
            root_id: read.root_id,
            count: read.count,
            boundaries: read.boundaries,
            scanned: Arc::clone(&read.scanned),
            searches: AtomicUsize::new(0),
            read: Arc::clone(&shared),
            added: Vec::new(),
            order: None,
        }
    }

    /// The same with `added` after the pages of the tree, all of them in `order` where there is one.
    pub(crate) fn with_added(
        document: &'a Document,
        added: Vec<AddedPage>,
        order: Option<Arc<PageOrder>>,
    ) -> Self {
        Self {
            added,
            order,
            ..Self::new(document)
        }
    }
}

/// What [`Pages::new`] reads of one document, kept beside it (ADR 4459).
#[derive(Debug, Default)]
struct PageTreeRead {
    /// The tree as every [`Pages`] over the document starts from it.
    read: OnceLock<Read>,
    /// How many nodes [`Pages::get`] and [`Pages::every`] have visited, over every [`Pages`] of
    /// the document: one relaxed addition a walk, for the reason [`Pages::searches`] counts.
    visited: AtomicUsize,
    /// What the lookups have noted of the `/Kids` entries they passed (ADR 9985).
    passed: Passed,
}

/// The catalogue's page tree as [`Pages::new`] reads it: [`Pages`]' own fields but the document.
#[derive(Debug)]
struct Read {
    root: Option<Dictionary>,
    root_id: Option<ObjectId>,
    count: usize,
    boundaries: Boundaries,
    scanned: Arc<[Recovered]>,
}

impl Read {
    /// Reads the catalogue, the root of the page tree, and — where the tree yields no page —
    /// the recovery scan.
    fn of(document: &Document) -> Self {
        let catalog = document.catalog().ok();
        if catalog.is_none() {
            document.record_repair(&repair::CATALOG_UNREADABLE, Site::WholeFile);
        }
        let root = catalog
            .as_ref()
            .map(|catalog| document.get_key(catalog, "Pages"))
            .and_then(|pages| pages.as_dict().cloned());
        // The catalog's `/Pages` is a reference in every well-formed file, and a tree whose root
        // is also its only leaf is the case that needs it: `Lookup::find` learns a node's identity
        // from the `/Kids` entry that named it, and the root was named by nobody.
        let root_id = catalog
            .as_ref()
            .and_then(|catalog| catalog.get("Pages"))
            .and_then(Object::as_reference);

        // `/Count` is authoritative when present and plausible, and the tree is counted
        // only when it is not — which keeps opening a large document cheap.
        //
        // It is not authoritative over a root with no `/Kids`, which is the one shape where
        // the entry describes a subtree the file did not write: §7.7.3.2 Table 30 requires
        // both entries of a node, so a root stating `/Count 1` and no children has contradicted
        // itself and the walk below is what settles it. One dictionary lookup, and only where
        // the root has no children — a tree with children never reaches the second condition.
        //
        // An **empty** `/Kids` is that same contradiction, and Errata Collection 3's Issue #271
        // is what says so: it inserts into Table 30's `/Kids` cell that the array's *length
        // shall be at least one*, so a node writing `[]` has stated its children and stated
        // none of them. Reading it as children left `/Count` authoritative over a tree with no
        // pages in it at all — a document reporting the pages it claimed and producing none.
        let root_has_kids = root.as_ref().is_some_and(|node| {
            document
                .get_key(node, "Kids")
                .as_array()
                .is_some_and(|kids| !kids.is_empty())
        });
        let declared = root
            .as_ref()
            .filter(|_| root_has_kids)
            .and_then(|node| document.integer(&document.get_key(node, "Count"), site_of(root_id)))
            .and_then(|value| usize::try_from(value).ok());

        // `count > 0` was this reader's plausibility test and is the entry's own floor since
        // Issue #271, whose third insertion makes `/Count` *1 or greater*. The corpus's one
        // witness of an empty `/Kids` writes `/Count 0` beside it, so the two halves of that
        // erratum describe one file between them.
        let believed = declared.filter(|&count| count > 0 && count <= MAX_NODES_VISITED);
        // A count past `MAX_NODES_VISITED` is a bound of this reader's, and the walk that
        // replaces it says so where it reaches the bound; what is logged here is the file's own.
        if root_has_kids && declared.is_none_or(|count| count == 0) {
            document.record_repair(&repair::PAGE_COUNT_UNUSABLE, site_of(root_id));
        }
        let mut count = match believed {
            Some(count) => count,
            None => root.as_ref().map_or(0, |node| {
                count_leaves(document, Node::Direct(node, root_id))
            }),
        };

        let preferences = catalog.as_ref().map_or_else(
            crate::viewer_preferences::ViewerPreferences::default,
            |catalog| crate::viewer_preferences::ViewerPreferences::in_catalog(document, catalog),
        );

        // §7.7.3.2 makes a page tree a tree, and a file whose tree is broken has no page one —
        // which for eleven corpus documents means no render at all. But Table 31 makes `/Type`
        // **required** of a page object and says it "shall be Page", so a document that cannot be
        // walked can still be *asked*: every object declaring itself a page is one, whatever the
        // tree says. That is a recovery from the file's own declarations rather than from any
        // other reader's behaviour, and it is the same shape as `xref::rebuild`'s.
        //
        // **The condition is that the tree produced nothing, and for a long time the code tested
        // `count == 0` instead** — which is `/Count`'s *claim*, so a root stating `/Count 5` over
        // five children that are not in the file produced no page, no scan and no report, and
        // `len()` went on saying five. Table 30 settles which of the two is authoritative in the
        // entry's own cell:
        //
        // > ( Required ) The number of leaf nodes (page objects) that are descendants of this
        // > node within the page tree. NOTE Since the number of pages descendent from a Pages
        // > dictionary can be accurately determined by examining the tree itself using the Kids
        // > arrays, the Count entry is redundant. A PDF writer shall ensure that the value of the
        // > Count key is consistent with the number of entries in the Kids array and its
        // > descendants which definitively determines the number of descendant pages.
        //
        // So `/Count` is defined *by* the descendants rather than beside them, the `shall` that
        // keeps the two consistent is the **writer's**, and where a file has broken it the
        // standard has already said which side wins — the `Kids` arrays "definitively
        // determine[]" the number. A node whose children are not in the file has no descendants
        // within the page tree and therefore, by that definition, no pages, whatever integer sits
        // in the entry. ADR 0782.
        //
        // **But that sentence is about a tree this reader has *examined*, and a tree it merely
        // failed on is a third case.** The NOTE's determination is made "by examining the tree
        // itself using the Kids arrays"; where a `/Kids` names an object this reader refused —
        // §7.5.7's object stream that decoded only in part is the standing example — nothing has
        // been examined and the number of descendants is *unknown* rather than nought. So the
        // recovery moves `len()` only where it has positive evidence of its own: pages it found.
        // Where it finds none, `/Count` stands as the one statement in evidence and the page is
        // asked for, refused, and said out loud — which is louder than a document that reports
        // no pages and therefore has nowhere to put a report at all
        // (`doc/traps/parsers-and-streams.md` trap 5, and `viewer-core`'s
        // `objects_lost_inside_a_damaged_object_stream_are_said_out_loud`, which is the test that
        // caught this half being got wrong).
        //
        // **Where the recovery declines is the other half of the reading.** It runs where the
        // tree yields *no page at all*, never where it yields fewer than `/Count` claims: a tree
        // that produced one page of five has stated an order and a set, and §7.7.3.1's tree is
        // what "defines the ordering of pages in the document", so replacing them with a scan's
        // ascending object numbers would substitute an invented order for a stated one. Reading
        // Table 31's `/Type` off an object adds a page the file declared and displaces nothing;
        // that is the line between a recovery and a guess (`doc/traps/parsers-and-streams.md`
        // trap 5's additive-or-substitutive test).
        //
        // **Two conditions, in this order, because of what they cost rather than what they mean.**
        // `count == 0` is an integer comparison and short-circuits the pageless file straight to
        // the scan; the probe runs only where `/Count` was *believed without a walk*, since a
        // count that came from `count_leaves` above has already answered the question by
        // walking. So a well-formed document pays one leftmost-spine descent — the descent
        // `get(0)` is about to perform anyway — and `CLAUDE.md`'s "a 500-page document must
        // reach its first page no slower than a 5-page one" is what fixes the order.
        let mut probe = Walk::default();
        let recovering = count == 0
            || (believed.is_some()
                && !root.as_ref().is_some_and(|node| {
                    reaches_a_page(document, Node::Direct(node, root_id), &mut probe, 0)
                }));
        // A `/Count` below the number of the node's own `/Kids` contradicts the array it stands
        // beside, and the descent above has read both of every node it passed. Then the tree is
        // counted, which is what Table 30 says determines the number. The larger of the two
        // stands: a child this reader could not read is not known to hold no page (ADR 0782), so
        // a walk that found fewer has not refuted the entry. ADR 9801.
        if probe.understated
            && !recovering
            && let Some(node) = root.as_ref()
        {
            let counted = count_leaves(document, Node::Direct(node, root_id));
            if counted > count {
                document.record_repair(&repair::PAGE_COUNT_UNUSABLE, site_of(root_id));
                count = counted;
            }
        }
        let scanned = if recovering {
            scan_for_pages(document, &tree_named(document, root.as_ref(), root_id))
        } else {
            Vec::new()
        };
        if !scanned.is_empty() {
            document.record_repair(&repair::PAGE_TREE_FOUND_BY_SCANNING, Site::WholeFile);
        }

        Self {
            root,
            root_id,
            // The recovery's own length where it found pages, and the tree's number where it
            // found none — the asymmetry the comment above argues for, and the reason it is
            // written as `!scanned.is_empty()` rather than as `recovering`.
            count: if scanned.is_empty() {
                count
            } else {
                scanned.len()
            },
            boundaries: Boundaries {
                view: (preferences.view_area, preferences.view_clip),
                print: (preferences.print_area, preferences.print_clip),
            },
            scanned: scanned.into(),
        }
    }
}

impl Pages<'_> {
    /// How many times this tree has been searched for a page's index: one for each
    /// [`Self::index_of`] and each [`Self::indices`], however far the walk went.
    ///
    /// The measure of ADR 0124's bound: resolving many references costs one search when they are
    /// resolved through [`Self::indices`]' map, and one apiece when each asks [`Self::index_of`].
    #[must_use]
    pub fn searches(&self) -> usize {
        self.searches.load(Ordering::Relaxed)
    }

    /// Returns the number of pages.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.order {
            Some(order) => order.len(),
            None => self.count.saturating_add(self.added.len()),
        }
    }

    /// How many pages the file's own tree holds, whatever is open.
    pub(crate) const fn of_the_file(&self) -> usize {
        self.count
    }

    /// Which page stands at `index`: what stays with it when the order changes (ADR 11675).
    #[must_use]
    pub fn source(&self, index: usize) -> Option<PageSource> {
        if let Some(order) = &self.order {
            return order.places().get(index).map(|place| place.source);
        }
        match index.checked_sub(self.count) {
            None => Some(PageSource::File(PageOfFile::new(index))),
            Some(offset) => (offset < self.added.len()).then_some(PageSource::Added(offset)),
        }
    }

    /// The quarter turns a person gave the page at `index`, clockwise, beside what it states.
    #[must_use]
    pub fn turned(&self, index: usize) -> u8 {
        self.order
            .as_ref()
            .and_then(|order| order.places().get(index))
            .map_or(0, |place| place.turned)
    }

    /// Where `source` stands, or `None` where it is no page of what is open.
    #[must_use]
    pub fn place_of(&self, source: PageSource) -> Option<usize> {
        if let Some(order) = &self.order {
            return order.place_of(source);
        }
        let index = match source {
            PageSource::File(page) => page.index(),
            PageSource::Added(offset) => self.count.saturating_add(offset),
        };
        (index < self.len()).then_some(index)
    }

    /// The place in what is open of each page of the file, `None` for one taken out, and of each
    /// page added behind them.
    fn places(&self, order: &PageOrder) -> Vec<Option<usize>> {
        let mut places = vec![None; self.count.saturating_add(self.added.len())];
        for (index, place) in order.places().iter().enumerate() {
            let at = match place.source {
                PageSource::File(page) => page.index(),
                PageSource::Added(offset) => self.count.saturating_add(offset),
            };
            if let Some(slot) = places.get_mut(at) {
                *slot = Some(index);
            }
        }
        places
    }

    /// `page` as it stands at `place`: turned as the person turned it, in its dictionary too, which is
    /// what a reader of Table 31's `/Rotate` asks.
    fn as_placed(mut page: Page, place: &Placed) -> Page {
        if place.turned != 0 {
            let turned = u16::from(place.turned % 4).saturating_mul(90);
            page.rotate = page.rotate.saturating_add(turned) % 360;
            page.dict.insert(
                pdf_syntax::Name::new(&b"Rotate"[..]),
                Object::Integer(i64::from(page.rotate)),
            );
        }
        page
    }

    /// Returns `true` if the document has no pages.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many pages were found by scanning, where the page tree yielded none; `None` where
    /// the tree is what the pages came from.
    ///
    /// §7.7.3.1 makes the tree the statement of which pages a document has and in what order —
    /// it "defines the ordering of pages in the document" — and a recovery that answers both
    /// questions from Table 31's `/Type /Page` declarations instead has put this reader's order,
    /// ascending object number, where the producer's stood. Every page it finds is the file's;
    /// the order and the membership are not, and a host that shows the pages without saying so
    /// shows a scan as if it were a tree (`doc/traps/parsers-and-streams.md` trap 5). So this is
    /// the recovery's statement, read by the host's open notes and by the corpus gate's held
    /// population, the way `pdf_syntax::Document::was_recovered` is the cross-reference
    /// rebuild's. ADR 1533.
    #[must_use]
    pub fn found_by_scanning(&self) -> Option<usize> {
        (!self.scanned.is_empty()).then_some(self.scanned.len())
    }

    /// Returns the page at a zero-based index.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Page> {
        if let Some(order) = &self.order {
            let place = order.places().get(index)?;
            let page = match place.source {
                PageSource::File(page) => self.page_of_the_tree(page.index()),
                PageSource::Added(offset) => self.added_page(offset),
            };
            return page.map(|page| Self::as_placed(page, place));
        }
        match index.checked_sub(self.count) {
            Some(offset) if offset < self.added.len() => self.added_page(offset),
            _ => self.page_of_the_tree(index),
        }
    }

    /// Added page `offset`: §12.7.7's detached page, marked as the added page it is so that the
    /// values a renaming template stated for that page's copies are the ones drawn
    /// (`Page::appended`, ADR 6205).
    ///
    /// Neither a template page of this document nor one a second file brought is in the page tree,
    /// so both are read as a detached page and neither needs a `/Parent`. A page §12.7.7's
    /// `/Pages` tree names does have one, and takes §7.7.3.4's four entries from it here as it does
    /// where it stands and where the save writes it (ADR 9694).
    fn added_page(&self, offset: usize) -> Option<Page> {
        let added = self.added.get(offset)?;
        let mut page = match &added.page {
            crate::view::AppendedPage::Named(of) => {
                let mut dict = self.document.value_of(*of).as_dict()?.clone();
                for (key, value) in crate::page_tree_edit::inheritance(self.document, &dict).taken {
                    dict.insert(pdf_syntax::Name::new(key.as_bytes()), value);
                }
                self.detached(&dict)
            }
            crate::view::AppendedPage::Carried(dict) => self.detached(dict),
        };
        page.id = added.id;
        page.appended = Some(offset);
        Some(page)
    }

    /// The added pages that are objects of their own, each with its index.
    fn added_objects(&self) -> impl Iterator<Item = (ObjectId, usize)> + '_ {
        self.added
            .iter()
            .enumerate()
            .filter_map(|(offset, added)| Some((added.id?, self.count.saturating_add(offset))))
    }

    /// [`Self::get`] for a page of the file.
    fn page_of_the_tree(&self, index: usize) -> Option<Page> {
        // The recovered list, in ascending object number — the only order a scan has, and a
        // documented choice rather than a claim about what the producer meant. §7.7.3.2's tree is
        // where page order lives, and a file whose tree is gone has not stated one.
        if !self.scanned.is_empty() {
            let recovered = self.scanned.get(index)?;
            let id = recovered.id;
            // The prefix where the object does not parse, and the document's own answer where it
            // does — never the other way round, because a `Document::get` that succeeds is the
            // whole dictionary and a prefix of it would be strictly less of the file.
            let object;
            let (dict, damage) = if let Some((entries, damage)) = recovered.prefix.as_ref() {
                (entries, Some(damage.clone()))
            } else {
                object = self.document.get(id);
                (object.as_dict()?, None)
            };
            // §7.7.3.4's inheritance runs up `/Parent`, and a page found by scanning may still
            // have a usable chain — the *tree* is what failed, which is a walk downwards from the
            // catalog. So the ancestry is collected upwards here and applied from the top, which
            // is the same order `Lookup::find` applies it in and gives a recovered page its
            // `/MediaBox` where its parents state one.
            //
            // §7.7.3.2 makes each node's `/Parent` the node above it, so a `/Parent` the climb has
            // already passed through is a cycle the tree cannot state: every ancestor is read by
            // then, and the climb stops there and says so rather than going round to the depth
            // bound (review 2497's D04, ADR 5881).
            let mut ancestry = vec![dict.clone()];
            let mut current = dict.clone();
            let mut climbed = BTreeSet::from([id]);
            let mut cut_short = true;
            for _ in 0..MAX_TREE_DEPTH {
                if let Some(Object::Reference(parent)) = current.get("Parent")
                    && !climbed.insert(*parent)
                {
                    self.document
                        .record_repair(&repair::PAGE_TREE_CYCLE, Site::Object(id));
                    cut_short = false;
                    break;
                }
                let Some(parent) = self.document.get_key(&current, "Parent").as_dict().cloned()
                else {
                    cut_short = false;
                    break;
                };
                ancestry.push(parent.clone());
                current = parent;
            }
            if cut_short {
                self.document.record_cut(repair::cut(
                    &repair::PAGE_TREE_DEPTH,
                    Site::Object(id),
                    ancestry.len(),
                    MAX_TREE_DEPTH,
                ));
            }
            let mut walk = Walk::default();
            let start = Inherited {
                cut_short,
                ..Inherited::default()
            };
            let inherited = ancestry.iter().rev().fold(start, |so_far, node| {
                so_far.overlay(self.document, Node::Direct(node, None), &mut walk)
            });
            let mut page = build_page(self.document, dict, &inherited, self.boundaries, Some(id));
            if damage.is_some() {
                self.document
                    .record_repair(&repair::PAGE_DICTIONARY_DAMAGED, Site::Object(id));
            }
            page.damaged_dictionary = damage;
            return Some(page);
        }
        let root = self.root.as_ref()?;
        let mut lookup = Lookup {
            document: self.document,
            boundaries: self.boundaries,
            passed: &self.read.passed,
            remaining: index,
            walk: Walk::default(),
            unread: 0,
        };
        let descent = lookup.find(
            Node::Direct(root, self.root_id),
            Way::Root,
            &Inherited::default(),
            0,
        );
        let visited = lookup.walk.visited.saturating_sub(lookup.unread);
        self.read.visited.fetch_add(visited, Ordering::Relaxed);
        match descent {
            Descent::Found(page) => Some(*page),
            Descent::APage | Descent::NoPage | Descent::Walked => None,
        }
    }

    /// How many nodes of the tree [`Self::get`] and [`Self::every`] have visited since the
    /// document was opened, whichever [`Pages`] asked.
    ///
    /// What an operation over a document's pages costs, as a number that does not move with the
    /// machine's load. A node an earlier lookup read and this one stepped over is not visited, so an
    /// operation that asks page after page by index reads each page of a flat tree twice at most.
    #[must_use]
    pub fn nodes_visited(&self) -> usize {
        self.read.visited.load(Ordering::Relaxed)
    }

    /// Every page, in order, the tree's from one walk of it instead of one walk per page.
    ///
    /// [`Self::get`] descends from the root for each page it is asked for, and reads again what its
    /// notes hold no answer for. The validator enumerates every page of a document several times, and
    /// Isartor's `6-1-12-t01-fail-a.pdf` holds ten thousand pages in one `/Kids` array (ADR 1953).
    ///
    /// **The walk's leaves are the answer, and nothing is sized from `/Count`** (review 2497's
    /// D10, ADR 5847). ISO 32000-2 Table 30 calls `/Count` redundant — the `/Kids` arrays are what
    /// "definitively determines the number of descendant pages" — so where a `/Count` disagrees
    /// with the pages beneath it the walk's order is the tree's, and where the counts agree it is
    /// exactly what [`Self::get`] answers index by index. The answer is as long as the pages the
    /// walk found, never padded to a root `/Count` the file states: a caller reads an index past
    /// it as a page the tree does not hold, which is what `get`'s `None` there said.
    ///
    /// Only a tree past the walk's visit bound, which a lookup that skips subtrees by trusted
    /// counts reaches later, is answered by the per-page lookups, and a recovered document's
    /// scanned pages by them too.
    #[must_use]
    pub fn every(&self) -> Vec<Option<Page>> {
        let mut every = self.every_of_the_tree();
        if let Some(order) = &self.order {
            // The object of a page stands at one place, so each is taken and none copied.
            return order
                .places()
                .iter()
                .map(|place| {
                    let page = match place.source {
                        PageSource::File(page) => {
                            every.get_mut(page.index()).and_then(Option::take)
                        }
                        PageSource::Added(offset) => self.added_page(offset),
                    };
                    page.map(|page| Self::as_placed(page, place))
                })
                .collect();
        }
        if !self.added.is_empty() {
            // Added pages stand after as many as the document counts, whatever the walk found.
            every.resize_with(self.count, || None);
            every.extend((0..self.added.len()).map(|offset| self.added_page(offset)));
        }
        every
    }

    /// [`Self::every`] for the pages of the file.
    fn every_of_the_tree(&self) -> Vec<Option<Page>> {
        if self.scanned.is_empty()
            && let Some(root) = self.root.as_ref()
        {
            let mut every = Every::default();
            let mut walk = Walk::default();
            every_leaf(
                self.document,
                Node::Direct(root, self.root_id),
                &Inherited::default(),
                &mut every,
                &mut walk,
                0,
                self.boundaries,
            );
            self.read.visited.fetch_add(walk.visited, Ordering::Relaxed);
            if !every.bounded {
                return every.pages.into_iter().map(Some).collect();
            }
        }
        (0..self.count)
            .map(|at| self.page_of_the_tree(at))
            .collect()
    }

    /// Builds a page from a dictionary that is **not** in the page tree.
    ///
    /// §12.7.7's template pages are exactly that: a page named by the document's `/Templates`
    /// tree "shall have an object type of Template rather than Page and shall have no Parent or
    /// B entry", so §7.7.3.4's inheritance — which runs up `/Parent` — has nowhere to run and
    /// such a page states everything it needs itself. This is [`Self::get`]'s own assembly with
    /// an empty ancestry, so a template page gets the same defaults, the same intersections and
    /// the same `/ViewArea` and `/ViewClip` treatment as every other page.
    ///
    /// It is not a way to draw an arbitrary dictionary: nothing here checks that the argument is
    /// a page, because the caller reached it through a tree that says it is one.
    #[must_use]
    pub fn detached(&self, dict: &Dictionary) -> Page {
        build_page(
            self.document,
            dict,
            &Inherited::default().overlay(
                self.document,
                Node::Direct(dict, None),
                &mut Walk::default(),
            ),
            self.boundaries,
            None,
        )
    }

    /// Returns the index of the page a reference names, or `None` when the tree has no such
    /// page.
    ///
    /// The inverse of [`Self::get`], and it is the operation §12.3.2's destinations need: a
    /// destination names its page by reference and a reader shows a page by index.
    ///
    /// Unlike [`Self::get`], this cannot use `/Count` to skip a subtree — the whole point is
    /// that the target's position is unknown, so a subtree cannot be dismissed without being
    /// searched. It therefore costs a walk of the tree in the worst case, which is why it is
    /// on the path of a person following a link and not on the path of opening a document.
    ///
    /// A reference to an intermediate node rather than to a leaf answers with the first page
    /// beneath it, which is the only page such a reference could sensibly mean.
    ///
    /// One caller is on the startup path — the catalog's `/OpenAction`, which decides which
    /// page opens — and it is the exception `CLAUDE.md`'s "no full page-tree walk" rule cannot
    /// avoid: a viewer cannot show the page a document asks for without finding it. It costs
    /// nothing for the 919 corpus documents that state no open action, and for the 55 that do
    /// it costs the walk as far as their page, which is page one for most of them.
    #[must_use]
    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        let stated = self.index_unordered(id)?;
        let Some(order) = &self.order else {
            return Some(stated);
        };
        order.place_of(match stated.checked_sub(self.count) {
            None => PageSource::File(PageOfFile::new(stated)),
            Some(offset) => PageSource::Added(offset),
        })
    }

    /// [`Self::index_of`] with the added pages behind the file's and no order over them.
    fn index_unordered(&self, id: ObjectId) -> Option<usize> {
        // Asked first, being a list in hand: no node of the tree has the number of an added page.
        let added = self.added_objects().find(|(added, _)| *added == id);
        if let Some((_, index)) = added {
            return Some(index);
        }
        if !self.scanned.is_empty() {
            return index_in(self.document, &self.indices_of_the_tree(), id);
        }
        let root = self.root.as_ref()?;
        let place = self.document.place_of(id).0;
        self.searches.fetch_add(1, Ordering::Relaxed);
        let mut counted = 0usize;
        locate(
            self.document,
            Node::Direct(root, self.root_id),
            (id, place),
            &mut counted,
            &mut Walk::default(),
            0,
        )
    }

    /// Every page's object and index, in **one** walk of the tree.
    ///
    /// [`Self::index_of`] answers one reference and cannot skip a subtree, because the target's
    /// position is exactly what is unknown — so a caller resolving *many* references pays a walk
    /// apiece, and that multiplies. §12.3.3's outline of ISO 32000-2 is 988 items over a
    /// 1023-page tree, and asking `index_of` for each costs **344 ms of every page turn**
    /// (ADR 0124). This is the same information gathered once: `O(pages + references)` where
    /// the loop was `O(pages × references)`.
    ///
    /// Built on demand rather than held, because most documents never need it: a page turn
    /// wants one page and a link wants one destination, and both are what `index_of` is for.
    /// The map is the caller's to keep for as long as the answers stay useful, which is as long
    /// as the document is open — `pdf_syntax::Document` is immutable.
    ///
    /// A recovered document — one whose tree was unusable and whose pages were found by
    /// scanning — answers from that list, in the same ascending-object-number order
    /// [`Self::get`] uses, because the tree that would have stated an order is gone.
    ///
    /// A page the tree names through a chain of references (§7.3.10) is here twice, by the object
    /// `/Kids` names and by the one that holds the page, so a caller that wants each page once
    /// reads the values. One that looks an object up asks [`index_in`], which finds the page by
    /// any other chain as well (ADR 10399).
    #[must_use]
    pub fn indices(&self) -> BTreeMap<ObjectId, usize> {
        let mut indices = self.indices_of_the_tree();
        indices.extend(self.added_objects());
        if let Some(order) = &self.order {
            let places = self.places(order);
            indices.retain(|_, index| {
                let place = places.get(*index).copied().flatten();
                // not a repair: an entry of a page taken out goes, whatever it says.
                *index = place.unwrap_or(*index);
                place.is_some()
            });
        }
        indices
    }

    /// [`Self::indices`] for the pages of the file.
    fn indices_of_the_tree(&self) -> BTreeMap<ObjectId, usize> {
        self.searches.fetch_add(1, Ordering::Relaxed);
        let mut out = BTreeMap::new();
        if !self.scanned.is_empty() {
            for (index, recovered) in self.scanned.iter().enumerate() {
                out.insert(recovered.id, index);
            }
            return out;
        }
        let Some(root) = self.root.as_ref() else {
            return out;
        };
        let mut counted = 0usize;
        collect(
            self.document,
            // With no identity, deliberately: see the entry `collect` records. The walk is told
            // the root's identity apart, so that a `/Kids` naming the root is still its cycle.
            Node::Direct(root, None),
            &mut out,
            &mut counted,
            &mut Walk::rooted(self.root_id),
            0,
        );
        out
    }
}

/// A page the recovery scan found, and what it had to read to find it.
#[derive(Debug, Clone)]
struct Recovered {
    /// Which object it is.
    id: ObjectId,
    /// The entries the file states readably, where the object itself does not parse.
    ///
    /// `None` — the ordinary case — where [`Document::get`] answered a whole dictionary, which
    /// [`Pages::get`] then reads out of the document as it always did.
    prefix: Option<(Dictionary, DictionaryDamage)>,
}

/// Every object declaring itself a page, in ascending object number.
///
/// Table 31: `/Type` is "(Required) The type of PDF object that this dictionary describes; shall
/// be Page for a page object." So this asks each object what it says it is. A node of the page
/// *tree* says `Pages` and is not collected; an object stream's contents are reached because
/// `Document::get` resolves them like any other.
///
/// # The object that will not parse is asked the same question
///
/// An object whose own dictionary is damaged answers [`Document::get`] with nothing at all, so a
/// scan that only asks `get` cannot tell *this file declares no page* from *this file declares a
/// page in bytes that stop part-way*. Those are different statements about the document and the
/// second is the commoner one: across the 16 818 documents of the Tika issue-tracker corpus that
/// open at all, 18 stated a page count this reader produced no page for **before either door
/// below existed**, and 6 of the 18 held an object whose dictionary opens, states `/Type /Page`,
/// and then stops. `examples/standing_count_census` prints what is left rather than this comment
/// stating it, which is the rule; what the sentence is here for is the *shape* the doors were
/// argued from.
///
/// So such an object is asked through [`Document::damaged_dictionary`], and taken **on the
/// strength of the entries that were whole**: the prefix has to say `/Type /Page` itself, which
/// is the same declaration the whole objects above are taken on and the same one ADR 0782's
/// recovery rests on.
///
/// # And the tree is asked about the object the prefix says nothing about
///
/// A prefix whose damage falls before its own `/Type` says nothing about what the object *is* —
/// out of a scan of the whole file, which is where the sentence above was written and where it
/// is right. But `named` is a different question and a stronger one: it holds the object numbers
/// the page tree's own `/Kids` arrays state, which is the file's statement about an object made
/// somewhere the object's damage cannot reach. §7.7.3.2 Table 30 closes what that statement
/// leaves open:
///
/// > An array of indirect references to the immediate children of this node. The children shall
/// > only be page objects or other page tree nodes.
///
/// So a named object is one of exactly two things, and the clause then says which entries the
/// second of them may carry, which is what makes the two separable:
///
/// > In addition to the entries shown in "Table 30 -Required entries in a page tree node" , a
/// > page tree node may contain further entries defining inherited attributes for the page
/// > objects that are its descendants
///
/// §7.7.3.4's inherited attributes are `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate`, so a
/// node's legitimate keys are Table 30's four and those four and no others. A prefix carrying one
/// of [`PAGE_ONLY_ENTRIES`] was therefore written by a producer describing a **page object**, and
/// the evidence is an entry Table 31 defines being *present* rather than a node's entry being
/// absent — which §7.3.7 could not support, since a subset can only say what the producer did
/// write. ADR 0786.
///
/// **It is additive in both directions, which is what makes it a recovery rather than a guess.**
/// This runs only where the tree yielded no page at all ([`Pages::new`]), so no page that draws
/// today is displaced; and within the object, the entries taken are the producer's own while the
/// ones after the damage are simply absent — read as Table 31's defaults, which is a
/// substitution, which is why the page carries [`DictionaryDamage`] and
/// `crate::content::interpret` says so out loud (`doc/traps/parsers-and-streams.md` trap 5).
/// ADRs 0784 and 0786.
///
/// Bounded by the cross-reference table's own size, which the parser already bounds.
fn scan_for_pages(document: &Document, named: &BTreeSet<u32>) -> Vec<Recovered> {
    let mut found = Vec::new();
    // The cross-reference information names the objects that parse; the second set is the ones
    // whose dictionary stops part-way, which `xref::scan_for_objects` keeps no offset for and
    // which are therefore not merely unparsed but *unnamed* in a rebuilt file. Merged into one
    // ascending order because the recovered list's order is a documented choice and has to stay
    // one rule rather than two.
    let numbers: BTreeSet<u32> = document
        .xref()
        .object_numbers()
        .chain(document.damaged_dictionaries().keys().copied())
        .collect();
    for number in numbers {
        if found.len() >= MAX_NODES_VISITED {
            break;
        }
        let id = document.defined_id(number);
        let object = document.get(id);
        if let Some(dict) = object.as_dict() {
            if declares_a_page(document, dict) {
                found.push(Recovered { id, prefix: None });
            }
            continue;
        }
        // `get` answered nothing. Ask what the file states readably, and believe it only where
        // what it states includes the declaration this whole scan is built on — or, where the
        // tree named the object, where it includes an entry only a page object may carry.
        let Some(damaged) = document.damaged_dictionary(id) else {
            continue;
        };
        let identification = if declares_a_page(document, &damaged.entries) {
            PageIdentification::ItsOwnDeclaration
        } else if named.contains(&number)
            && let Some(entry) = a_page_only_entry(document, &damaged.entries)
        {
            PageIdentification::TheTreeAndAPageOnlyEntry(entry)
        } else {
            continue;
        };
        let damage = DictionaryDamage {
            entries: damaged.entries.len(),
            stopped_at: damaged.stopped_at,
            reason: damaged.error.to_string(),
            identification,
        };
        found.push(Recovered {
            id,
            prefix: Some((damaged.entries, damage)),
        });
    }
    found
}

/// Whether a dictionary states Table 31's required `/Type /Page`.
fn declares_a_page(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|kind| kind.as_bytes() == b"Page")
}

/// The entries §7.7.3.3 Table 31 defines for a page object and §7.7.3.2 does not let a page tree
/// node carry.
///
/// Table 30's four required entries — `/Type`, `/Parent`, `/Kids`, `/Count` — are a node's, and
/// §7.7.3.2's sentence after the table closes the rest: a node "may contain further entries
/// defining inherited attributes for the page objects that are its descendants", which §7.7.3.4
/// enumerates as `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate`. Everything else in Table 31
/// is here.
///
/// **It is a list of Table 31's own keys and not the complement of Table 30's**, and the
/// difference decides a real document. A key that is in neither table — `poppler-355-0.pdf`'s
/// `/WinAnsiEncope` — is evidence of nothing at all, and reading it as "not a node's, therefore a
/// page's" would take an object on the strength of it not looking like a node, which is the
/// substitutive direction `doc/traps/parsers-and-streams.md` trap 5 forbids.
///
/// In the byte order §7.3.5 gives names, which is the order [`Dictionary`] keeps its keys in and
/// therefore the order the discriminating entry is chosen in.
const PAGE_ONLY_ENTRIES: [&str; 27] = [
    "AA",
    "AF",
    "Annots",
    "ArtBox",
    "B",
    "BleedBox",
    "BoxColorInfo",
    "Contents",
    "DPart",
    "Dur",
    "Group",
    "ID",
    "LastModified",
    "Metadata",
    "OutputIntents",
    "PZ",
    "PieceInfo",
    "PresSteps",
    "SeparationInfo",
    "StructParents",
    "Tabs",
    "TemplateInstantiated",
    "Thumb",
    "Trans",
    "TrimBox",
    "UserUnit",
    "VP",
];

/// The first of [`PAGE_ONLY_ENTRIES`] a dictionary states, where it has not called itself a node.
///
/// The `/Type` test is what keeps this from contradicting the file: Table 30 makes the entry
/// required of a node and says it "shall be Pages", so a prefix that reached its own `/Type` and
/// wrote something other than `Page` there has stated what it is and is believed. Where the
/// damage fell before `/Type` there is no such statement, and the entries are the only evidence.
fn a_page_only_entry(document: &Document, dict: &Dictionary) -> Option<&'static str> {
    let declared = document.get_key(dict, "Type");
    if let Some(kind) = declared.as_name()
        && kind.as_bytes() != b"Page"
    {
        return None;
    }
    PAGE_ONLY_ENTRIES
        .into_iter()
        .find(|entry| dict.get(entry).is_some())
}

/// Every object number the page tree's own `/Kids` arrays name, root included.
///
/// **This is the *tree* asking, which is why it descends from the catalogue's `/Pages` rather
/// than reading every `/Kids` in the file.** Table 29 makes that entry "\[t]he page tree node that
/// shall be the root of the document's page tree", so the root is a node by the catalogue's
/// declaration whatever its own `/Type` says — which matters, because three of the five corpus
/// witnesses have a root that states no `/Type` at all. A scan of every array called `/Kids`
/// would also collect §12.7.4.2's field kids and §7.9.6's name-tree kids, and those name objects
/// §7.7.3.2 says nothing whatever about.
///
/// The walk is [`reaches_a_page`]'s under the same two bounds, and it collects a child *before*
/// asking whether it resolves — the whole point is the children that do not.
fn tree_named(
    document: &Document,
    root: Option<&Dictionary>,
    root_id: Option<ObjectId>,
) -> BTreeSet<u32> {
    let mut named = BTreeSet::new();
    let Some(root) = root else {
        return named;
    };
    collect_named(
        document,
        Node::Direct(root, root_id),
        &mut named,
        &mut Walk::default(),
        0,
    );
    named
}

/// Records every object number beneath `node`'s `/Kids`; see [`tree_named`].
fn collect_named(
    document: &Document,
    node: Node<'_>,
    named: &mut BTreeSet<u32>,
    walk: &mut Walk,
    depth: usize,
) {
    if walk.past_a_bound(document, node, depth) {
        return;
    }
    // Charged before the node is read, so an entry naming no dictionary costs the budget
    // too (`doc/adr/5679`).
    walk.visited = walk.visited.saturating_add(1);
    let Some(kids) = node.key(document, "Kids") else {
        return;
    };
    let Some(kids) = kids.as_array() else {
        return;
    };
    for entry in kids {
        if let Object::Reference(id) = entry {
            named.insert(id.number);
        }
        let Some(kid) = Node::kid(document, node, entry) else {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        };
        if walk.closes_a_cycle(document, node, kid) {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        }
        walk.enter(node);
        collect_named(document, kid, named, walk, depth.saturating_add(1));
        walk.leave(node);
    }
}

/// The index `indices` ([`Pages::indices`]) gives the page a reference to `id` leads to: by `id`
/// itself, and otherwise by the object that holds the value, so that a page is found by whatever
/// chain of references names it (§7.3.10, ADR 10399).
#[must_use]
pub fn index_in(
    document: &Document,
    indices: &BTreeMap<ObjectId, usize>,
    id: ObjectId,
) -> Option<usize> {
    indices
        .get(&id)
        .or_else(|| indices.get(&document.place_of(id).0))
        .copied()
}

/// Each page of `indices` ([`Pages::indices`]) once, in page order, by the object that holds it.
pub(crate) fn once_each(
    document: &Document,
    indices: &BTreeMap<ObjectId, usize>,
) -> Vec<(usize, ObjectId)> {
    let mut pages: Vec<(usize, ObjectId)> = indices
        .iter()
        .filter(|(page, _)| document.place_of(**page).0 == **page)
        .map(|(page, index)| (*index, *page))
        .collect();
    pages.sort_unstable();
    pages
}

/// Walks the tree in page order looking for `id`; see [`Pages::index_of`].
///
/// `id` is the object asked for and the one that holds its value, and a kid is the one asked for
/// where it is the first or leads to the second.
fn locate(
    document: &Document,
    node: Node<'_>,
    id: (ObjectId, ObjectId),
    counted: &mut usize,
    walk: &mut Walk,
    depth: usize,
) -> Option<usize> {
    if walk.past_a_bound(document, node, depth) {
        return None;
    }

    // Charged before the node is read, so an entry naming no dictionary costs the budget
    // too (`doc/adr/5679`).
    walk.visited = walk.visited.saturating_add(1);
    let kids = node.key(document, "Kids")?;

    let Some(kids) = kids.as_array() else {
        // A leaf, and not the one asked for, since a match is recognised at the reference in
        // the parent's `/Kids` — the only place a page's object number is written down. A node
        // that states `/Type /Pages` is not a leaf and counts as no page, which is the same
        // arithmetic `Lookup::find` does.
        if !declares_a_node(document, node) {
            *counted = counted.saturating_add(1);
        }
        return None;
    };

    for entry in kids {
        if entry
            .as_reference()
            .is_some_and(|kid| kid == id.0 || document.place_of(kid).0 == id.1)
        {
            return Some(*counted);
        }
        let Some(kid) = Node::kid(document, node, entry) else {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        };
        if walk.closes_a_cycle(document, node, kid) {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        }
        walk.enter(node);
        let found = locate(document, kid, id, counted, walk, depth.saturating_add(1));
        walk.leave(node);
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Records every page's object and index, in the order the tree states them.
///
/// [`locate`]'s walk without the early exit, and with the same two bounds: a `/Kids` cycle in a
/// hostile file is what `MAX_NODES_VISITED` is for, and a page beyond it is left out of the map
/// rather than found later by a search that would also stop.
fn collect(
    document: &Document,
    node: Node<'_>,
    out: &mut BTreeMap<ObjectId, usize>,
    counted: &mut usize,
    walk: &mut Walk,
    depth: usize,
) {
    if walk.past_a_bound(document, node, depth) {
        return;
    }

    // Charged before the node is read, so an entry naming no dictionary costs the budget
    // too (`doc/adr/5679`).
    walk.visited = walk.visited.saturating_add(1);
    let Some(kids) = node.key(document, "Kids") else {
        return;
    };

    // A reference to a *leaf* is the entry; a reference to an intermediate node is recorded too,
    // answering with the first page beneath it — which is what `index_of` answers for such a
    // reference and the only page it could sensibly mean. Recorded here rather than in the loop
    // below so that a `/Kids` entry naming something that is not a node is not recorded at all,
    // and so that the *root* is not: nothing in the tree names it, and `index_of` — which starts
    // at it and matches only what a `/Kids` states — cannot answer for it either.
    if let Some(id) = node.id() {
        out.entry(id).or_insert(*counted);
        let place = document.place_of(id).0;
        out.entry(place).or_insert(*counted);
    }

    let Some(kids) = kids.as_array() else {
        // A leaf. Its own object number is written down in the parent's `/Kids` and not here,
        // which is why the entry is inserted by the parent below and this only counts — and a
        // node that states `/Type /Pages` is not one, on the same reading as `Lookup::find`'s.
        if !declares_a_node(document, node) {
            *counted = counted.saturating_add(1);
        }
        return;
    };

    for entry in kids {
        let Some(kid) = Node::kid(document, node, entry) else {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        };
        if walk.closes_a_cycle(document, node, kid) {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        }
        walk.enter(node);
        collect(document, kid, out, counted, walk, depth.saturating_add(1));
        walk.leave(node);
    }
}

/// The leaf nodes below the node `node` names, counted by this module's own walk and its bounds:
/// what a writer raising a `/Count` asks, so that the number it writes is the number this reader
/// would count (`crate::page_tree_edit::count_of`, ADR 6110).
pub(crate) fn leaves_under(document: &Document, node: ObjectId) -> usize {
    count_leaves(document, Node::Indirect(node))
}

/// Counts leaf nodes, for a tree whose `/Count` is missing or implausible.
fn count_leaves(document: &Document, node: Node<'_>) -> usize {
    fn leaves(document: &Document, node: Node<'_>, depth: usize, walk: &mut Walk) -> usize {
        if walk.past_a_bound(document, node, depth) {
            return 0;
        }
        // A `/Kids` entry naming something that is not a dictionary is no page and no node.
        // Charged before the node is read, so an entry naming no dictionary costs the budget
        // too (`doc/adr/5679`).
        walk.visited = walk.visited.saturating_add(1);
        let Some(kids) = node.key(document, "Kids") else {
            return 0;
        };

        let Some(kids) = kids.as_array() else {
            // No `/Kids` means this is a leaf, whatever its `/Type` *omits*: trusting `/Type`
            // in that direction would drop pages from files that leave it out. A node that
            // states `/Type /Pages` is the one case the file itself has answered, and Table 30
            // makes its missing `/Kids` an absence of children rather than a page.
            return usize::from(!declares_a_node(document, node));
        };

        let mut count = 0usize;
        for entry in kids {
            let Some(kid) = Node::kid(document, node, entry) else {
                walk.visited = walk.visited.saturating_add(1);
                continue;
            };
            if walk.closes_a_cycle(document, node, kid) {
                walk.visited = walk.visited.saturating_add(1);
                continue;
            }
            walk.enter(node);
            count = count.saturating_add(leaves(document, kid, depth.saturating_add(1), walk));
            walk.leave(node);
        }
        count
    }

    leaves(document, node, 0, &mut Walk::default())
}

/// Whether a node stating `/Count` `stated` over `kids` children has contradicted itself.
///
/// Every child of a node is a page or a node of at least one page, since Table 30 gives `/Kids` a
/// length of at least one, so the number of pages below a node is never less than that of its
/// children. It is a suspicion rather than a finding: a child may name no object, and then holds
/// no page.
fn states_too_few(stated: usize, kids: &[Object]) -> bool {
    stated < kids.len()
}

/// The `/Count` `node` states, where it is one a page tree node can have.
fn stated_count(document: &Document, node: Node<'_>) -> Option<usize> {
    node.key(document, "Count")
        .as_ref()
        .and_then(|count| document.integer(count, site_of(node.id())))
        // not a repair: a negative count is none a node can have; the caller then walks the node.
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&count| count > 0)
}

/// Whether the tree beneath `node` reaches a page object at all.
///
/// On the way it marks the walk where a node it enters states too few pages for its children.
///
/// [`count_leaves`]'s walk stopped at the first leaf it arrives at, and it exists because
/// [`Pages::new`] needs the *question* that walk answers without the walk's price: `any` short
/// circuits, so a tree whose leftmost spine ends in a page costs that spine and nothing else,
/// while `count_leaves` costs every node of every subtree.
///
/// It reads a node exactly as `count_leaves` and [`Lookup::find`] do, and the three agree by
/// construction: a `/Kids` this reader cannot resolve is no children (Table 30 makes the entry
/// required, so a node without it has stated none), a `/Kids` that is not an array is a leaf
/// unless the node's own `/Type` says `Pages`, and both bounds are the same two constants. What
/// it must not do is *build* the page — a probe that copied the leaf's dictionary and its
/// `/Resources` would pay ADR 0330's cost twice on every launch, once here and once in `get(0)`.
fn reaches_a_page(document: &Document, node: Node<'_>, walk: &mut Walk, depth: usize) -> bool {
    if walk.past_a_bound(document, node, depth) {
        return false;
    }
    // Charged before the node is read, so an entry naming no dictionary costs the budget
    // too (`doc/adr/5679`).
    walk.visited = walk.visited.saturating_add(1);
    let Some(kids) = node.key(document, "Kids") else {
        return false;
    };

    let Some(kids) = kids.as_array() else {
        return !declares_a_node(document, node);
    };
    walk.understated |=
        stated_count(document, node).is_some_and(|stated| states_too_few(stated, kids));

    for entry in kids {
        let Some(kid) = Node::kid(document, node, entry) else {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        };
        if walk.closes_a_cycle(document, node, kid) {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        }
        walk.enter(node);
        let reached = reaches_a_page(document, kid, walk, depth.saturating_add(1));
        walk.leave(node);
        if reached {
            return true;
        }
    }
    false
}

/// One search for the page at an index: what it reads by, and what it has spent.
struct Lookup<'a> {
    document: &'a Document,
    boundaries: Boundaries,
    /// What earlier lookups noted of the entries they passed.
    passed: &'a Passed,
    /// The pages still to pass before the one asked for.
    remaining: usize,
    walk: Walk,
    /// How much of `walk.visited` was charged for entries the notes passed, none of them read.
    unread: usize,
}

/// What a lookup did with one node.
enum Descent {
    /// The page asked for is here.
    Found(Box<Page>),
    /// It is a page, before the one asked for.
    APage,
    /// It is no page and holds none: no dictionary, or a node without `/Kids`.
    NoPage,
    /// It was entered, or a bound kept the walk out, and the page was not found: what it took off the
    /// countdown may be otherwise for another page.
    Walked,
}

impl Lookup<'_> {
    /// Descends to the leaf at `self.remaining` pages from here, accumulating inherited attributes.
    ///
    /// **Nothing is copied out of the document until the page asked for has been found.** §7.7.3.4's
    /// inheritance is applied to the node the walk descends *into* and to the leaf it stops on, and
    /// not to the leaves it steps over — their overlay was always discarded, and computing it copied
    /// each one's whole `/Resources` dictionary. ADR 0330.
    ///
    /// `way` is how the node was reached, which says where the notes about its `/Kids` are.
    fn find(&mut self, node: Node<'_>, way: Way, inherited: &Inherited, depth: usize) -> Descent {
        let document = self.document;
        if self.walk.past_a_bound(document, node, depth) {
            return Descent::Walked;
        }

        // A `/Kids` entry that is not a dictionary is neither a node nor a page, and consumes none
        // of `remaining`. Charged before the node is read, so an entry naming no dictionary costs
        // the budget too (`doc/adr/5679`).
        self.walk.visited = self.walk.visited.saturating_add(1);
        let Some(kids) = node.key(document, "Kids") else {
            return Descent::NoPage;
        };

        let Some(kids) = kids.as_array() else {
            // A node whose own `/Type` says it is not a page has no page here to take, and none
            // beneath it either — so it is stepped over without consuming one of `remaining`.
            if declares_a_node(document, node) {
                return Descent::NoPage;
            }
            // A leaf. Take it if this is the one asked for.
            if self.remaining == 0 {
                let Some(dict) = node.dictionary(document) else {
                    return Descent::Walked;
                };
                let inherited = inherited.overlay(document, node, &mut self.walk);
                return Descent::Found(Box::new(build_page(
                    document,
                    &dict,
                    &inherited,
                    self.boundaries,
                    node.id(),
                )));
            }
            self.remaining = self.remaining.saturating_sub(1);
            return Descent::APage;
        };

        let inherited = inherited.overlay(document, node, &mut self.walk);
        self.find_among(node, self.passed.place(way), kids, &inherited, depth)
    }

    /// [`Self::find`] over a node's children: those already noted passed at once, the others read.
    fn find_among(
        &mut self,
        node: Node<'_>,
        place: Option<Place>,
        kids: &[Object],
        inherited: &Inherited,
        depth: usize,
    ) -> Descent {
        let mut passing = Passing::begin(self.passed, place);
        let mut at = 0usize;
        let mut found = Descent::Walked;
        while at < kids.len() {
            let allowed = MAX_NODES_VISITED.saturating_sub(self.walk.visited);
            let run = passing.run(at, self.remaining, allowed);
            self.remaining = self.remaining.saturating_sub(run.pages);
            self.walk.visited = self.walk.visited.saturating_add(run.visits);
            self.unread = self.unread.saturating_add(run.visits);
            at = at.saturating_add(run.entries);
            let Some(entry) = kids.get(at) else {
                break;
            };
            match self.pass(node, entry, Way::under(place, at), inherited, depth) {
                Ok(step) => passing.read(at, step),
                Err(page) => {
                    found = Descent::Found(page);
                    break;
                }
            }
            at = at.saturating_add(1);
        }
        passing.finish();
        found
    }

    /// Passes one `/Kids` entry of `node`, or answers with the page asked for where it is there.
    fn pass(
        &mut self,
        node: Node<'_>,
        entry: &Object,
        way: Way,
        inherited: &Inherited,
        depth: usize,
    ) -> Result<Step, Box<Page>> {
        const NO_PAGE: Step = Step::Settled {
            pages: 0,
            visits: 1,
        };
        let document = self.document;
        // The entry is read before it is resolved, because that is where the child's identity
        // is: §7.7.3.2 makes `/Kids` "an array of indirect references to the immediate
        // children", and a child held by name is a child nothing has copied yet.
        let kid = Node::kid(document, node, entry)
            .filter(|&kid| !self.walk.closes_a_cycle(document, node, kid));
        let Some(kid) = kid else {
            self.walk.visited = self.walk.visited.saturating_add(1);
            return Ok(NO_PAGE);
        };

        // Skip whole subtrees using `/Count` where it is trustworthy: for a hundred-thousand
        // page document this is the difference between a lookup costing six node reads and
        // costing fifty thousand.
        //
        // Trustworthy means the subtree has children to count, and an empty `/Kids` is not
        // children — Issue #271 again, and here the cost of reading it as children was a page
        // *index* rather than a page count: the skip consumed as many of `remaining` as the
        // childless node claimed, so every page after it answered to an earlier page's number.
        //
        // Nor is a count below the number of the node's own children: that subtree is walked, and
        // where it holds the pages its children promise the entry is recorded as wrong. ADR 9801.
        let before = self.remaining;
        let passed = stated_count(document, kid).filter(|&count| count <= before);
        let mut understated = None;
        if let Some(count) = passed
            && let Some(kids) = kid.key(document, "Kids")
            && let Some(kids) = kids.as_array()
            && !kids.is_empty()
        {
            if states_too_few(count, kids) {
                understated = Some(count);
            } else {
                self.remaining = before.saturating_sub(count);
                return Ok(Step::Settled {
                    pages: count,
                    visits: 0,
                });
            }
        }

        self.walk.enter(node);
        let descent = self.find(kid, way, inherited, depth.saturating_add(1));
        self.walk.leave(node);
        // A page found here stands at or past the count, which was no more than `before`; and a
        // subtree walked to its end has as many as it took off the countdown.
        if understated.is_some_and(|count| {
            matches!(descent, Descent::Found(_)) || before.saturating_sub(self.remaining) > count
        }) {
            document.record_repair(&repair::PAGE_COUNT_UNUSABLE, site_of(kid.id()));
        }
        match descent {
            Descent::Found(page) => Err(page),
            Descent::APage => Ok(Step::Settled {
                pages: 1,
                visits: 1,
            }),
            Descent::NoPage => Ok(NO_PAGE),
            Descent::Walked => Ok(Step::Walked),
        }
    }
}

/// What [`every_leaf`] has gathered, and whether it stopped short of pages a lookup can reach.
#[derive(Default)]
struct Every {
    /// The pages in the order the walk reached them.
    pages: Vec<Page>,
    /// `true` once the walk stopped at the visit bound, or at a leaf whose dictionary cannot be
    /// copied out, short of pages a per-page lookup can still reach.
    bounded: bool,
}

/// [`Lookup::find`]'s walk taken to the end, building every leaf it reaches; returns how many.
///
/// It reads each node exactly as `Lookup::find` does — the same two bounds, the same cycle test, a
/// `/Kids` entry that is no dictionary stepped over, `/Type /Pages` without `/Kids` no page — and
/// records the two places it stops short of pages a lookup can still reach: the visit bound, which
/// a lookup that skips subtrees reaches later than this walk does, and a leaf whose dictionary
/// cannot be copied out. [`Pages::every`] falls back to the lookups at either.
fn every_leaf(
    document: &Document,
    node: Node<'_>,
    inherited: &Inherited,
    every: &mut Every,
    walk: &mut Walk,
    depth: usize,
    boundaries: Boundaries,
) -> usize {
    if every.bounded || depth > MAX_TREE_DEPTH {
        return 0;
    }
    if walk.visited > MAX_NODES_VISITED {
        every.bounded = true;
        return 0;
    }
    // Charged before the node is read, so an entry naming no dictionary costs the budget
    // too (`doc/adr/5679`).
    walk.visited = walk.visited.saturating_add(1);
    let Some(kids) = node.key(document, "Kids") else {
        return 0;
    };

    let Some(kids) = kids.as_array() else {
        if declares_a_node(document, node) {
            return 0;
        }
        let Some(dict) = node.dictionary(document) else {
            every.bounded = true;
            return 0;
        };
        let inherited = inherited.overlay(document, node, walk);
        every.pages.push(build_page(
            document,
            &dict,
            &inherited,
            boundaries,
            node.id(),
        ));
        return 1;
    };

    let inherited = inherited.overlay(document, node, walk);
    let mut found = 0usize;
    for entry in kids {
        let Some(kid) = Node::kid(document, node, entry) else {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        };
        if walk.closes_a_cycle(document, node, kid) {
            walk.visited = walk.visited.saturating_add(1);
            continue;
        }
        walk.enter(node);
        let beneath = every_leaf(
            document,
            kid,
            &inherited,
            every,
            walk,
            depth.saturating_add(1),
            boundaries,
        );
        walk.leave(node);
        found = found.saturating_add(beneath);
    }
    found
}

/// §14.11.2.1's intersection of a boundary with the media box, empty where they do not meet.
///
/// An empty intersection is kept as a rectangle of no area at the corner where the two boxes
/// come nearest — a clip to it draws nothing, and [`shown_area`] tells it from a box.
fn within_medium(stated: [f32; 4], media_box: [f32; 4]) -> [f32; 4] {
    let x0 = stated[0].max(media_box[0]);
    let y0 = stated[1].max(media_box[1]);
    let x1 = stated[2].min(media_box[2]);
    let y1 = stated[3].min(media_box[3]);
    if has_area([x0, y0, x1, y1]) {
        [x0, y0, x1, y1]
    } else {
        let (x, y) = (x0.min(x1), y0.min(y1));
        [x, y, x, y]
    }
}

/// A boundary as an area to show a page at: the box itself, or `fallback` where the box is
/// empty, because a page shown at no size is not a page shown (see `build_page`).
fn shown_area(exact: [f32; 4], fallback: [f32; 4]) -> [f32; 4] {
    if has_area(exact) { exact } else { fallback }
}

/// Whether a normalised rectangle encloses any area.
fn has_area(rect: [f32; 4]) -> bool {
    rect[2] > rect[0] && rect[3] > rect[1]
}

/// Assembles a page from its dictionary and the attributes it inherited.
fn build_page(
    document: &Document,
    dict: &Dictionary,
    inherited: &Inherited,
    boundaries: Boundaries,
    id: Option<ObjectId>,
) -> Page {
    // §7.7.3.4 puts a required inheritable entry in the page or in an ancestor; a page whose
    // whole ancestry supplies neither leaves this reader with no geometry to place its marks
    // against, and the substitute is remembered so that it can be reported rather than assumed.
    let substituted_media_box = match inherited.media_box {
        Some(_) => None,
        None => Some(
            inherited
                .media_box_fault
                .unwrap_or(MediaBoxSubstitution::Absent),
        ),
    };
    if substituted_media_box.is_some() && !inherited.cut_short {
        document.record_repair(&repair::MEDIA_BOX_SUBSTITUTED, site_of(id));
    }
    // The other three boxes are the page's own.
    let own_past_four = ["BleedBox", "TrimBox", "ArtBox"].iter().any(|key| {
        let stated = document.get_key(dict, key);
        past_four(&stated) && rectangle(document, &stated).is_some_and(has_area)
    });
    if inherited.past_four.contains(&true) || own_past_four {
        document.record_repair(&repair::PAGE_BOUNDARY_PAST_FOUR, site_of(id));
    }
    let media_box = inherited.media_box.unwrap_or(Page::DEFAULT_MEDIA_BOX);

    // §14.11.2.1: "If the bounds of the crop, trim, bleed or art box extends outside of the
    // bounds of the media box, a processor shall treat the box as its intersection with the
    // media box." The clause states no exception for an intersection that is empty, so a box
    // wholly outside the medium is an empty box and *clips* everything (ADR 2981). What it
    // cannot do is be the *area* a page is shown at, which has to have a size: there the
    // stated box gives way to the medium, and since the clip is still the empty box the page
    // shows nothing, which is what the clause makes of it.
    //
    // A stated box with no area of its own never reaches here: `stated_crop_box` read it as
    // absent where the node stated it, so the ancestor's box, or the media box, stands in.
    let crop_exact = inherited
        .crop_box
        .map_or(media_box, |crop| within_medium(crop, media_box));
    let crop_box = shown_area(crop_exact, media_box);

    // §14.11.2.1's other three boxes, each defaulting to the crop box and each intersected
    // with the medium by the clause's own rule. None of the three is inheritable — Table 31
    // marks only `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate`, and §7.7.3.4 says
    // "attributes that are not explicitly identified in the table as inheritable shall not
    // be inherited" — so they are read from the page object alone.
    let production_box = |key: &str| {
        stated_rectangle(document, &document.get_key(dict, key), id)
            .filter(|stated| {
                let usable = has_area(*stated);
                if !usable {
                    document.record_repair(&repair::PAGE_BOUNDARY_UNUSABLE, site_of(id));
                }
                usable
            })
            .map_or(crop_exact, |stated| within_medium(stated, media_box))
    };
    let bleed_exact = production_box("BleedBox");
    let trim_exact = production_box("TrimBox");
    let art_exact = production_box("ArtBox");
    let (bleed_box, trim_box, art_box) = (
        shown_area(bleed_exact, crop_box),
        shown_area(trim_exact, crop_box),
        shown_area(art_exact, crop_box),
    );

    // §12.2's four boundary entries, which name boundaries rather than stating them. All four
    // are `CropBox` for every document that says nothing, so each is the crop box in every
    // corpus document and the rest of this crate reads `display_box` regardless. An area is
    // the shown box; a clip is the exact one, empty where the clause makes it empty.
    let area = |boundary| match boundary {
        Boundary::Media => media_box,
        Boundary::Crop => crop_box,
        Boundary::Bleed => bleed_box,
        Boundary::Trim => trim_box,
        Boundary::Art => art_box,
    };
    let clip = |boundary| match boundary {
        Boundary::Media => media_box,
        Boundary::Crop => crop_exact,
        Boundary::Bleed => bleed_exact,
        Boundary::Trim => trim_exact,
        Boundary::Art => art_exact,
    };
    let (display_box, clip_box) = (area(boundaries.view.0), clip(boundaries.view.1));
    let (print_box, print_clip_box) = (area(boundaries.print.0), clip(boundaries.print.1));

    // Rotation must be a multiple of 90. Negative and out-of-range values occur, so the
    // value is normalised rather than trusted.
    let rotate = inherited.rotate.unwrap_or(0).rem_euclid(360);
    let rotate = u16::try_from(rotate).unwrap_or(0);
    if rotate % 90 != 0 {
        document.record_repair(&repair::ROTATE_NOT_A_MULTIPLE_OF_NINETY, site_of(id));
    }
    let rotate = (rotate / 90).saturating_mul(90) % 360;

    // "A positive number": zero, a negative and a non-finite one are all refused in favour
    // of the default rather than scaling the page by nonsense. The upper bound is this
    // implementation's answer to "the range of supported values shall be
    // implementation-dependent" — a page is at most 14 400 units on a side, so a unit of
    // 1000 is a 200-metre page, and the rasteriser's own pixel budget refuses what is left.
    let stated_unit = document.get_key(dict, "UserUnit");
    let user_unit = stated_unit
        .as_number()
        .map(narrow)
        .filter(|unit| unit.is_finite() && *unit > 0.0 && *unit <= 1000.0)
        .unwrap_or(1.0);
    // not a repair: a unit past 1000 is a positive number Table 31 admits, and "the range of
    // supported values shall be implementation-dependent" makes refusing it this reader's bound.
    if !stated_unit.is_null()
        && !stated_unit
            .as_number()
            .is_some_and(|unit| unit.is_finite() && unit > 0.0)
    {
        document.record_repair(&repair::USER_UNIT_UNUSABLE, site_of(id));
    }
    if inherited.resources.is_none() && !inherited.cut_short {
        document.record_repair(&repair::RESOURCES_ABSENT, site_of(id));
    }

    Page {
        id,
        appended: None,
        dict: dict.clone(),
        resources: inherited.resources.clone().unwrap_or_default(),
        media_box,
        substituted_media_box,
        // Set by the one caller that has a prefix rather than a dictionary — `Pages::get`'s
        // recovered page — because that is the only place in this crate where the difference
        // is known, and a parameter here would ask every other caller to say *no damage* about
        // a dictionary it read whole.
        damaged_dictionary: None,
        crop_box,
        crop_box_defined: inherited.crop_box.is_some(),
        bleed_box,
        trim_box,
        art_box,
        display_box,
        clip_box,
        print_box,
        print_clip_box,
        rotate,
        user_unit,
    }
}

/// Narrows a PDF number to the precision the geometry is carried in.
fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "bounded to 0.0..=1000.0 by the caller"
    )]
    {
        value as f32
    }
}

/// The `/Filter` names on a stream, for reporting one that could not be applied.
pub(crate) fn filter_names(document: &Document, dict: &Dictionary) -> Vec<String> {
    let filter = document.get_key(dict, "Filter");
    let named = |object: &Object| {
        object
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    };
    match &filter {
        Object::Array(items) => items
            .iter()
            .map(|item| document.resolve(item))
            .filter_map(|item| named(&item))
            .collect(),
        other => named(other).into_iter().collect(),
    }
}

/// A `/Contents` part that did not become drawable bytes.
///
/// Reported rather than skipped: a page short of one of its content streams still renders,
/// and looks like a page that was meant to be sparser than it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ContentIssue {
    /// A part, or the parts together, passed [`pdf_syntax::Limits::max_stream_len`].
    ///
    /// **Not [`Self::Undecodable`], and the difference is which of the two is being described.**
    /// An undecodable part is one this reader could not read; this one it could read and
    /// declined to, which is a statement about a bound of ours. A page that reports this has
    /// content the document states and this program refused, and saying so is trap 5.
    TooLarge {
        /// Which part of `/Contents`, counting from zero, or `None` where it was the
        /// concatenation of all of them that passed the bound rather than any single part.
        part: Option<usize>,
        /// The bound, in bytes.
        limit: usize,
    },
    /// A part's filter chain could not be applied, or the stream is damaged.
    ///
    /// **Not a part this reader declined on a bound** — that is [`Self::TooLarge`], and the two
    /// were one report until ADR 0306.
    Undecodable {
        /// Which part of `/Contents`, counting from zero.
        index: usize,
        /// The `/Filter` names it declared, which is normally why.
        filters: Vec<String>,
    },
    /// A part that decoded only as far as its damage, and whose prefix is on the page.
    ///
    /// **The eighth place this program reports while drawing** (trap 5), and the argument is
    /// ADR 0343's. §7.4.1 asks a reader to "invoke the corresponding decoding filter or filters
    /// to convert the information back to its original form"; a damaged stream is a decode that
    /// did the first half and could not finish the second, so the bytes that came out are the
    /// producer's own — emitted by the producer's own compressor from the bytes that were there
    /// — while the marks that did not are gone for good.
    ///
    /// Suppressing either statement loses information, which is trap 5's own test for adding a
    /// place: drawing nothing throws away marks nothing else in the file can supply, and drawing
    /// in silence makes a page that was cut short look like a page meant to be sparse.
    ///
    /// **Not [`Self::Undecodable`]**, which is the case where nothing survived at all, and not
    /// [`Self::TooLarge`], which is a bound of ours rather than damage in the file.
    Damaged {
        /// Which part of `/Contents`, counting from zero.
        index: usize,
        /// Why the decode stopped short.
        damage: Damage,
        /// How many bytes did decode, which is what the page is drawing.
        kept: usize,
        /// The `/Filter` names it declared.
        filters: Vec<String>,
    },
    /// A single lexical token longer than the window the content is read through.
    ///
    /// The one thing a bounded buffer cannot do, and therefore the one thing it has to say out
    /// loud. `crate::content::reader` grows its window to
    /// [`crate::content::reader::CEILING`] for one token, which is above every token in the
    /// 225 775 555 that `examples/token_window_census` measured — the largest anywhere in
    /// 39 976 documents is 390.16 KiB — so a stream that reaches this is stating something no
    /// document has been seen to state.
    ///
    /// The token is stepped over rather than cut: a truncated token would put bytes the file
    /// never wrote in front of the interpreter, which is exactly the silent clamp ADR 0306
    /// removed one layer down.
    TokenTooLong {
        /// The longest token the window can hold, in bytes.
        limit: usize,
    },
    /// A `/Contents` entry that is neither a stream nor null.
    NotAStream {
        /// Which part of `/Contents`, counting from zero.
        index: usize,
    },
    /// A `/Contents` entry naming an object this reader could not reach.
    ///
    /// ISO 32000-2 §7.3.10 makes this *conforming* rather than an error — "\[a]n indirect
    /// reference to an undefined object shall not be considered an error by a PDF processor;
    /// it shall be treated as a reference to the null object" — and §7.3.9 then makes a null
    /// value "equivalent to omitting the entry". So the standard permits drawing nothing.
    /// What it does not permit is drawing nothing *in silence*: a page whose producer named a
    /// content stream and got a blank page is not the same thing as a page whose producer
    /// stated no contents, and Table 31's `/Contents` is the entry that tells them apart.
    ///
    /// This is ADR 0255's shape one clause over — a name the file never defines, said out
    /// loud — and its first witness came from outside the pdf.js corpus:
    /// `pdf-differences`' `UnknownFilter-PageContentStream.pdf`, whose content stream's own
    /// dictionary ends with one `>` where §7.3.7 requires two, so the object does not parse
    /// and the page drew nothing and said nothing. `poppler` prints *Illegal character '>'*.
    Unreachable {
        /// Which part of `/Contents`, counting from zero.
        index: usize,
        /// The object the entry named.
        object: ObjectId,
    },
}
