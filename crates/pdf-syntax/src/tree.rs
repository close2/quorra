//! ISO 32000-2 §7.9.6's name trees and §7.9.7's number trees.
//!
//! Both are the same shape — a balanced tree of dictionaries whose leaves hold sorted
//! key-value pairs, with intermediate nodes carrying a `/Limits` pair so that a lookup can
//! descend without reading the whole structure. §7.9.6 states why they exist rather than
//! dictionaries:
//!
//! > The data structure can represent an arbitrarily large collection of key-value pairs,
//! > which can be looked up efficiently without requiring the entire data structure to be
//! > read from the PDF file.
//!
//! That sentence is `CLAUDE.md` principle 2 written by ISO, and it is the reason this module
//! *descends* rather than flattening: a document with ten thousand named destinations should
//! cost one path from root to leaf, not ten thousand dictionary reads.
//!
//! # One structure, four clauses waiting on it
//!
//! The conformance ledger found this before any document did. §12.3.2.4's named destinations,
//! §12.4.2's page labels, §12.7.7's named pages and §14.7.5.4's `/ParentTree` all need a name
//! or number tree and nothing else in this tree read one, so four families in two clauses were
//! blocked on one small piece of clause 7.
//!
//! # What Errata Collection 3 changes here
//!
//! Two issues reach these clauses and neither moves a line of this module. `doc/md/` carries
//! neither, because the sponsored copy records EC3 as review markup and the conversion dropped
//! every annotation (ADR 0252).
//!
//! **Issue #214** (`/State` `Review` `Completed`, published on pdf-issues.pdfa.org) strikes the
//! word *lexically* out of the sentence that says the leaf keys are sorted by key, which now
//! reads *shall be sorted in ascending order by key*, and the phrase *in lexical order* out of
//! Table 36's `/Names` row. What is left is the ordering §7.9.6 already defined in the two
//! sentences after it, and nothing else:
//!
//! > Shorter keys shall appear before longer ones beginning with the same byte sequence. Any
//! > encoding of the keys may be used as long as it is self-consistent; keys shall be compared
//! > for equality on a simple byte-by-byte basis.
//!
//! That is `<[u8] as Ord>` exactly, which is what `TreeKey::compare` has always used. The
//! erratum withdraws a word that *named* an order and leaves the words that *define* one, so
//! the code is unchanged and its reason is now the clause's rather than the word's.
//!
//! **Issue #307** (`/State` `Review` `Completed`) is two `Caret`s with nothing struck beneath
//! them, adding one sentence to Table 36's `/Names` row and the same sentence to §7.9.7's Table
//! 37 `/Nums` row: *Keys shall not be the null object.* Nothing is retired, so `spec-errata
//! check` — which compares this tree's quotations against text an erratum struck — cannot see
//! it at all. It is a requirement on whoever writes the file; what a reader owes is to meet one
//! that breaks it without losing the pairs around it, which
//! `a_null_key_yields_nothing_and_leaves_its_neighbours_paired` is.
//!
//! **The writer's half is one function's signature**, and the two halves meet there:
//! `pdf_model::attachment::filing::tree_root` is the only place this tree writes a §7.9.6
//! `/Names` node, its keys are `Vec<u8>`, and every key that reaches it came out of this reader —
//! which drops a null one. So a null key cannot cross a document this program writes, by
//! construction rather than by a check (ADR 1211).

use crate::allowance::Allowance;
use crate::object::{Dictionary, Object};
use crate::repair::{Cut, Site};
use crate::walk::{Depth, Mode, Visit, WALK_ENTRIES};

/// How deep a tree will be followed.
///
/// A resource bound, and not a test of validity: §7.9.6's node forms admit an intermediate node
/// with a single kid, so a valid tree can be as deep as it has entries, though a balanced tree
/// over any collection a PDF can hold is far shallower than this. The walk's record of what it has
/// entered catches a cycle directly, so for a cycle this is the second line of defence — the same
/// arrangement `xref.rs` uses for the `/Prev` chain — and for a valid tree deeper than this it is a
/// cut, [`TREE_DEPTH`]: the pair collectors return the entries before it and name it in
/// [`Collected::cut`], and [`lookup`] answers what lies past it as absent (ADR 2981, ADR 6214;
/// Annex C's informative limits being the standard's only word on any such bound).
const MAX_DEPTH: usize = 64;

/// How deep the reference walk under a tree nests: each level of the tree is two entries of it,
/// the node and its `/Kids` array, and a leaf's pairs array one more, so [`MAX_DEPTH`] levels
/// below the root are this many (ADR 6214).
const WALK_DEPTH: usize = 2 * MAX_DEPTH + 1;

/// The most key-value pairs one whole-tree walk ([`number_pairs_within`] and its two siblings)
/// collects.
///
/// §7.9.6's tree "can represent an arbitrarily large collection of key-value pairs", so the
/// standard bounds nothing and this is a resource bound under `CLAUDE.md` principle 3. A walk
/// with none collected 2^28 pairs from a file of a megabyte: 4096 leaves each naming one shared
/// `/Nums` array of 65 536 pairs (review 2497's D05). 2^20 is several times the largest named
/// destination tree a reference manual carries, and the pairs it admits are each a key and an
/// `Object` that shares what it holds, so tens of mebibytes at the bound (ADR 5689).
pub const MAX_TREE_PAIRS: usize = 1 << 20;

/// The most bytes of name-tree keys one walk copies out, since [`name_pairs`] hands each key back
/// as owned bytes: 2^20 keys of a shared 64 KiB string would be 64 GiB under the pair bound
/// alone. 64 MiB, sixty-four bytes a key at the pair bound (ADR 5689).
pub const MAX_TREE_KEY_BYTES: usize = 1 << 26;

crate::bound_classes! {
    /// Nodes, `/Kids` arrays and pairs arrays one walk of a name or number tree enters (ADR 6214).
    TREE_OBJECTS = "syntax/tree-objects",
        "nodes, /Kids arrays and pairs arrays entered, per walk of a name or number tree",
        "the walk stops: a whole-tree walk keeps the pairs before the cut, and a lookup answers \
         the key as absent";
    /// Levels of `/Kids` one walk of a name or number tree descends: sixty-four (ADR 2981).
    TREE_DEPTH = "syntax/tree-depth",
        "levels of /Kids, per walk of a name or number tree",
        "the walk stops: a whole-tree walk keeps the pairs before the cut, and a lookup answers \
         the key as absent";
    /// Pairs one whole-tree walk of a name or number tree collects (§7.9.6, §7.9.7).
    TREE_PAIRS = "syntax/tree-pairs",
        "key-value pairs, per whole-tree walk of a name or number tree",
        "the walk stops, and the pairs before the cut are what the tree is read as holding";
    /// Bytes of name-tree keys one whole-tree walk copies out (§7.9.6).
    TREE_KEY_BYTES = "syntax/tree-key-bytes",
        "bytes of name-tree keys, per whole-tree walk",
        "the walk stops, and the pairs before the cut are what the tree is read as holding";
}

/// What a whole-tree walk collected, and the cut that stopped it if one did.
///
/// A walk past [`MAX_TREE_PAIRS`], a caller's own smaller bound, or [`MAX_TREE_KEY_BYTES`] keeps
/// the pairs before the bound and says so here, so a caller holding the document records the
/// cut (`Document::record_cut`) rather than reading a cut tree as a whole one (ADR 5689).
#[derive(Debug, Clone)]
pub struct Collected<T> {
    /// The pairs, in the order the tree holds them.
    pub pairs: Vec<T>,
    /// The bound the walk reached, where it reached one.
    pub cut: Option<Cut>,
}

/// The reference walk one read of a tree makes: review 2498's construction C2 (ADR 4395), in
/// [`Mode::Once`], so that a node, a `/Kids` array or a pairs array named twice is entered once
/// and every entry is charged before it is resolved (ADR 6214).
///
/// Once rather than once per path because §7.9.6 makes the structure a tree: a node two parents
/// name holds its keys once, and its second naming adds nothing a reader can use. An array is
/// entered as well as a node because nodes are not the only thing a file can share — `n` nodes
/// naming one `/Kids` array of `n` kids were `n²` steps over a record of nodes alone (review 2497's
/// D05, read together in review 2498's R01).
fn objects() -> crate::walk::Walk {
    crate::walk::Walk::new(
        Mode::Once,
        Allowance::new(&TREE_OBJECTS, WALK_ENTRIES),
        Depth {
            bound: &TREE_DEPTH,
            limit: WALK_DEPTH,
        },
    )
}

/// What one walk may still collect: its pairs and its key bytes.
struct Walk {
    pairs: Allowance,
    key_bytes: Allowance,
    cut: Option<Cut>,
}

impl Walk {
    fn new(most: usize) -> Self {
        let most = most.min(MAX_TREE_PAIRS);
        // not a repair: a count of this reader's own bound, which saturates rather than wraps.
        Self {
            pairs: Allowance::new(&TREE_PAIRS, u64::try_from(most).unwrap_or(u64::MAX)),
            key_bytes: Allowance::new(
                &TREE_KEY_BYTES,
                u64::try_from(MAX_TREE_KEY_BYTES).unwrap_or(u64::MAX),
            ),
            cut: None,
        }
    }

    /// Charges one pair whose key is `key`; false, with the cut kept, past either bound.
    fn admits(&mut self, key: &Object, at: Site) -> bool {
        let bytes = match key {
            Object::String(bytes) => bytes.len(),
            _ => 0,
        };
        // not a repair: a count of this reader's own output, which saturates rather than wraps.
        let charged = self.pairs.charge(1, at).and_then(|()| {
            self.key_bytes
                .charge(u64::try_from(bytes).unwrap_or(u64::MAX), at)
        });
        match charged {
            Ok(()) => true,
            Err(cut) => {
                self.cut = Some(cut);
                false
            }
        }
    }

    /// The pairs, and the first cut of either the collection's bounds or the reference walk's.
    fn finish<T>(self, pairs: Vec<T>, objects: &crate::walk::Walk) -> Collected<T> {
        Collected {
            pairs,
            cut: self.cut.or_else(|| objects.cut().copied()),
        }
    }
}

/// A key in either kind of tree.
///
/// The two clauses differ in exactly this: §7.9.6's keys are strings and §7.9.7's are
/// integers. Everything else — `/Kids`, `/Limits`, the ordering, the descent — is shared,
/// which is why one module answers both rather than two answering one each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeKey<'a> {
    /// §7.9.6: a name tree's key, compared as bytes.
    ///
    /// Bytes rather than text because the clause makes them *strings*, which §7.9.2 says may
    /// be any of three encodings — and the ordering a producer sorted them by is over the
    /// bytes it wrote, whatever they mean.
    Name(&'a [u8]),
    /// §7.9.7: a number tree's key.
    ///
    /// The clause's "keys shall be integers", and a key written as a real of integral value is
    /// read as the integer it spells, as every entry that names one is: a page whose
    /// `/StructParents 3.0` is 3 finds the entry its producer wrote under `3.0` (ADR 9716,
    /// ADR 9926). Nothing is logged here, because this module reads a tree without a document to
    /// log at.
    Number(i64),
}

impl TreeKey<'_> {
    /// The entry naming this kind of tree's key-value pairs: `/Names` or `/Nums`.
    fn entries(&self) -> &'static str {
        match self {
            Self::Name(_) => "Names",
            Self::Number(_) => "Nums",
        }
    }

    /// Orders this key against a value from a `/Limits` array or a pairs list.
    ///
    /// Returns `None` when the object is not a key of this tree's kind, which a malformed
    /// file can produce and which the caller treats as "this node cannot answer".
    fn compare(&self, other: &Object) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Self::Name(key), Object::String(bytes)) => Some(key.cmp(&bytes.as_ref())),
            (Self::Number(key), other) => Some(key.cmp(&other.as_integral()?)),
            (Self::Name(_), _) => None,
        }
    }
}

/// Looks a key up in a name or number tree, descending from `root`.
///
/// `resolve` is how an indirect reference is followed; in practice it is
/// `|object| document.resolve(object)`, and it is a parameter rather than a `&Document`
/// because this module is pure structure and has no business knowing what a document is.
///
/// Returns the value the tree associates with the key, already resolved, or `None` when no
/// leaf holds it.
///
/// # The `/Limits` are a hint, not a gate
///
/// The clause requires an intermediate or leaf node to carry `/Limits` and requires the keys
/// to be sorted, and a file that gets either wrong is common enough that trusting them blindly
/// loses entries that are present. So a node whose `/Limits` exclude the key is skipped and a
/// node with *no* `/Limits` is searched — which costs a wrong-but-not-fatal file a wider walk
/// and never costs a well-formed one anything, since a well-formed file's limits exclude at
/// most one subtree per level.
pub fn lookup(
    root: &Dictionary,
    key: &TreeKey<'_>,
    resolve: &dyn Fn(&Object) -> Object,
) -> Option<Object> {
    lookup_unresolved(root, key, resolve).map(|found| resolve(&found))
}

/// [`lookup`], with the value left **as the tree states it**: a reference stays a reference.
///
/// Almost every consumer of a name or number tree wants the value itself, which is why
/// [`lookup`] resolves before it answers. ISO 32000-2 §14.7.5.4's structural parent tree is the
/// exception, and it is the reason this exists: its values *are* references — "the value shall be
/// an indirect reference to the parent structure element" — so a caller asking which structure
/// element a content item belongs to is asking for an identity, and resolving throws exactly that
/// away. Two elements of one document can be equal dictionaries; they are never the same object.
///
/// `resolve` is still needed, because descending the tree follows references whatever the value
/// turns out to be.
pub fn lookup_unresolved(
    root: &Dictionary,
    key: &TreeKey<'_>,
    resolve: &dyn Fn(&Object) -> Object,
) -> Option<Object> {
    descend(root, key, resolve, &mut objects())
}

/// One level of the walk; see [`lookup`]. Answers the value unresolved.
///
/// The pairs array, the `/Kids` array and each kid are entered through `objects`, once each: a
/// pairs array or a kid met a second time held no key the first time, or the walk would have
/// answered then (ADR 6214).
fn descend(
    node: &Dictionary,
    key: &TreeKey<'_>,
    resolve: &dyn Fn(&Object) -> Object,
    objects: &mut crate::walk::Walk,
) -> Option<Object> {
    // A leaf's or the root's own pairs. The clause says a node has `/Kids` or the pairs entry
    // "but not both"; a file writing both is answered by whichever holds the key, which is
    // more than the clause promises and costs nothing.
    // not a repair: an absent entry reads as Null so that the `if` below sees no array; the entry
    // is optional by node kind, not a value the file states.
    let stated = node.get(key.entries()).unwrap_or(&Object::Null);
    if !matches!(stated, Object::Null) {
        let found = objects.enter(stated.as_reference(), |_| {
            let Object::Array(pairs) = resolve(stated) else {
                return None;
            };
            // `[key1 value1 key2 value2 …]`, so the keys are the even positions.
            pairs.as_chunks::<2>().0.iter().find_map(|pair| {
                let (Some(candidate), Some(value)) = (pair.first(), pair.get(1)) else {
                    return None;
                };
                (key.compare(&resolve(candidate)) == Some(std::cmp::Ordering::Equal))
                    .then(|| value.clone())
            })
        });
        if let Visit::Entered(Some(found)) = found {
            return Some(found);
        }
    }

    // not a repair: an absent entry reads as Null so that the `if` below sees no array; the entry
    // is optional by node kind, not a value the file states.
    let kids = node.get("Kids").unwrap_or(&Object::Null);
    if matches!(kids, Object::Null) {
        return None;
    }
    let found = objects.enter(kids.as_reference(), |objects| {
        let Object::Array(kids) = resolve(kids) else {
            return None;
        };
        for kid in kids.iter() {
            // A `/Kids` entry "shall be an array of indirect references", so a cycle is possible;
            // the walk meets it as an object on its own path and does not enter it.
            let found = objects.enter(kid.as_reference(), |objects| {
                let child = resolve(kid);
                let child = child.as_dict()?;
                if !admits(child, key, resolve) {
                    return None;
                }
                descend(child, key, resolve, objects)
            });
            match found {
                Visit::Entered(Some(found)) => return Some(found),
                Visit::Cut => return None,
                _ => {}
            }
        }
        None
    });
    match found {
        Visit::Entered(found) => found,
        _ => None,
    }
}

/// Whether a node's `/Limits` allow the key to be inside it.
///
/// §7.9.7's Table 37 makes it two keys, the least and the greatest held by this node or by any
/// leaf below it — so a node whose limits exclude the key holds nothing worth descending into.
///
/// A node with no `/Limits`, or with limits this key cannot be compared against, is admitted:
/// see [`lookup`] for why a missing hint widens the search rather than ending it.
fn admits(node: &Dictionary, key: &TreeKey<'_>, resolve: &dyn Fn(&Object) -> Object) -> bool {
    // not a repair: an absent entry reads as Null so that the `let` below sees no array; the entry
    // is optional by node kind, not a value the file states.
    let Object::Array(limits) = resolve(node.get("Limits").unwrap_or(&Object::Null)) else {
        return true;
    };
    let (Some(low), Some(high)) = (limits.first(), limits.get(1)) else {
        return true;
    };
    let below = key.compare(&resolve(low)) == Some(std::cmp::Ordering::Less);
    let above = key.compare(&resolve(high)) == Some(std::cmp::Ordering::Greater);
    !below && !above
}

/// Every key-value pair in a number tree, in ascending key order.
///
/// §12.4.2's page labels need this rather than a lookup: a labelling range covers every page
/// from its own key up to the next one, so the *neighbouring* keys are the answer and no single
/// lookup produces them. Walking the whole tree is right here for the reason the clause's own
/// efficiency argument is not: a document has as many labelling ranges as it has numbering
/// styles, which is a handful, and never as many as it has pages.
///
/// Returns pairs in the order the tree holds them, which the clause requires to be ascending;
/// a file that sorted them wrongly gets them back in its own order rather than corrected,
/// because correcting it would hide the defect from anything that checks.
///
/// At most [`MAX_TREE_PAIRS`] pairs; [`number_pairs_within`] says whether the walk was cut.
#[must_use]
pub fn number_pairs(root: &Dictionary, resolve: &dyn Fn(&Object) -> Object) -> Vec<(i64, Object)> {
    number_pairs_within(root, resolve, MAX_TREE_PAIRS).pairs
}

/// [`number_pairs`], collecting at most `most` pairs (never more than [`MAX_TREE_PAIRS`]) and
/// naming the cut where the tree holds more.
#[must_use]
pub fn number_pairs_within(
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    most: usize,
) -> Collected<(i64, Object)> {
    let mut out = Vec::new();
    let mut walk = Walk::new(most);
    let mut objects = objects();
    collect(
        root,
        "Nums",
        resolve,
        &mut objects,
        &mut walk,
        &mut |key, value, out: &mut Vec<(i64, Object)>| {
            if let Some(key) = key.as_integral() {
                out.push((key, resolve(&value)));
            }
        },
        &mut out,
    );
    walk.finish(out, &objects)
}

/// What [`number_floor`] found: the pair a number tree holds at the greatest key not above the
/// one asked, or that it holds none, or that its structure cannot say without being read whole.
#[derive(Debug, Clone, PartialEq)]
pub enum Floor {
    /// The pair with the greatest key at or below the one asked, its value resolved.
    Found(i64, Object),
    /// The tree holds no key at or below the one asked.
    Below,
    /// The path the descent took did not settle it: a node with both `/Nums` and `/Kids`, a kid
    /// whose `/Limits` are absent, not two integers or not after its elder sibling's, keys out of
    /// ascending order, a value-less key, a node named twice, or a bound reached. A caller that
    /// must answer reads the whole tree ([`number_pairs_within`]), which keeps what such a file
    /// holds and records its cut.
    Unsaid,
}

/// The pair a number tree holds at the greatest key not above `key`, by one descent from `root`.
///
/// §12.4.2's page labels ask this of one page: each of the tree's keys "is the page index of the
/// first page in a labelling range", so a page's range is the one at the greatest key not above
/// its index. §7.9.7 makes the descent possible: a number tree's keys "shall be sorted in
/// ascending numerical order", and Table 37's `/Limits` "specify the (numerically) least and
/// greatest keys" below each intermediate node and leaf. So the floor lies under the last kid whose least key is
/// not above `key`, and every other kid's subtree is never entered; at a leaf only the found
/// value is resolved.
///
/// **Only a path that states its order is trusted**, where [`lookup`] treats `/Limits` as a hint:
/// an exact lookup that searches a node with no limits still finds its key, but a floor taken
/// from the wrong subtree is a wrong answer that looks like a right one. So every kid of a node
/// the descent visits has its limits read and checked against its elder sibling's, and every
/// key of the leaf it reaches is checked ascending; anything that does not state its order
/// answers [`Floor::Unsaid`]. Bounded as every walk of a tree is, by [`TREE_OBJECTS`] and
/// [`TREE_DEPTH`].
#[must_use]
pub fn number_floor(root: &Dictionary, key: i64, resolve: &dyn Fn(&Object) -> Object) -> Floor {
    floor_under(root, key, resolve, &mut objects())
}

/// One level of [`number_floor`].
fn floor_under(
    node: &Dictionary,
    key: i64,
    resolve: &dyn Fn(&Object) -> Object,
    objects: &mut crate::walk::Walk,
) -> Floor {
    match (node.get("Nums"), node.get("Kids")) {
        (Some(pairs), None) => match objects.enter(pairs.as_reference(), |_| {
            floor_of_pairs(&resolve(pairs), key, resolve)
        }) {
            Visit::Entered(found) => found,
            _ => Floor::Unsaid,
        },
        (None, Some(kids)) => {
            let chosen = objects.enter(kids.as_reference(), |objects| {
                let Object::Array(kids) = resolve(kids) else {
                    return None;
                };
                // `Some(None)` is a node whose every kid begins above the key.
                let mut chosen: Option<Dictionary> = None;
                let mut elder: Option<i64> = None;
                for kid in kids.iter() {
                    let read = objects.enter(kid.as_reference(), |_| {
                        let child = resolve(kid);
                        let child = child.as_dict()?;
                        // not a repair: an absent /Limits reads as Null so that the `else` below
                        // sees no array; the entry is optional by node kind, not a value stated.
                        let Object::Array(limits) =
                            resolve(child.get("Limits").unwrap_or(&Object::Null))
                        else {
                            return None;
                        };
                        let least = resolve(limits.first()?).as_integral()?;
                        let greatest = resolve(limits.get(1)?).as_integral()?;
                        Some((least, greatest, child.clone()))
                    });
                    let Visit::Entered(Some((least, greatest, child))) = read else {
                        return None;
                    };
                    if greatest < least || elder.is_some_and(|elder| least <= elder) {
                        return None;
                    }
                    elder = Some(greatest);
                    if least <= key {
                        chosen = Some(child);
                    }
                }
                Some(chosen)
            });
            match chosen {
                Visit::Entered(Some(None)) => Floor::Below,
                Visit::Entered(Some(Some(child))) => {
                    // A kid whose least key is not above `key` holds that key, so a descent
                    // that finds nothing in it has met a node that misstates its limits.
                    match objects.enter(None, |objects| floor_under(&child, key, resolve, objects))
                    {
                        Visit::Entered(Floor::Found(at, value)) => Floor::Found(at, value),
                        _ => Floor::Unsaid,
                    }
                }
                _ => Floor::Unsaid,
            }
        }
        // A tree with neither holds no key, which is what reading it whole would say.
        (None, None) => Floor::Below,
        (Some(_), Some(_)) => Floor::Unsaid,
    }
}

/// The floor of `key` in one `/Nums` array, which must state its keys ascending.
///
/// Every key is read, so that a leaf out of order is said rather than answered from its first
/// part; only the found value is resolved.
fn floor_of_pairs(pairs: &Object, key: i64, resolve: &dyn Fn(&Object) -> Object) -> Floor {
    let Object::Array(pairs) = pairs else {
        return Floor::Unsaid;
    };
    let (pairs, odd) = pairs.as_chunks::<2>();
    if !odd.is_empty() {
        return Floor::Unsaid;
    }
    let mut found = None;
    let mut elder: Option<i64> = None;
    for [candidate, value] in pairs {
        let Some(candidate) = resolve(candidate).as_integral() else {
            return Floor::Unsaid;
        };
        if elder.is_some_and(|elder| candidate <= elder) {
            return Floor::Unsaid;
        }
        elder = Some(candidate);
        if candidate <= key {
            found = Some((candidate, value));
        }
    }
    found.map_or(Floor::Below, |(at, value)| Floor::Found(at, resolve(value)))
}

/// Every key-value pair in a *name* tree, in the order the tree holds them.
///
/// The same walk as [`number_pairs`] over §7.9.6's `/Names` array rather than §7.9.7's `/Nums`,
/// because the two clauses define one structure twice — "\[a] name tree serves a similar purpose
/// to a dictionary … but by different means", and §7.9.7 opens by saying a number tree "shall
/// serve a similar purpose to a name tree … except that its keys shall be integers".
///
/// A whole-tree walk rather than a lookup for the reason §7.11.4's attachments need: a caller
/// listing a document's embedded files has no key to look up. Keys come back as the bytes the
/// file wrote, because §7.9.6 settles them as bytes rather than as text — "\[a]ny encoding of the
/// keys may be used as long as it is self-consistent" — and what they *mean* is §7.9.2's
/// question.
///
/// **That clause is cited here without a quotation, because the words a paraphrase would put
/// in its mouth are printed nowhere**: `spec-errata check` compares a quotation against text an
/// erratum *struck*, and the conformance gate reads rustdoc blockquotes rather than a quotation
/// inside a sentence of prose, so neither would catch an invented one.
///
/// At most [`MAX_TREE_PAIRS`] pairs; [`name_pairs_within`] says whether the walk was cut.
#[must_use]
pub fn name_pairs(
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
) -> Vec<(Vec<u8>, Object)> {
    name_pairs_within(root, resolve, MAX_TREE_PAIRS).pairs
}

/// [`name_pairs`], collecting at most `most` pairs (never more than [`MAX_TREE_PAIRS`]) and
/// naming the cut where the tree holds more.
#[must_use]
pub fn name_pairs_within(
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    most: usize,
) -> Collected<(Vec<u8>, Object)> {
    let mut out = Vec::new();
    let mut walk = Walk::new(most);
    let mut objects = objects();
    collect(
        root,
        "Names",
        resolve,
        &mut objects,
        &mut walk,
        &mut |key, value, out: &mut Vec<(Vec<u8>, Object)>| {
            if let Object::String(bytes) = key {
                out.push((bytes.to_vec(), resolve(&value)));
            }
        },
        &mut out,
    );
    walk.finish(out, &objects)
}

/// The same walk as [`name_pairs`], keeping each value **as the leaf states it**.
///
/// §12.7.7's two page-naming trees are why this exists: what identifies a page is its object
/// identity — it is what §12.3.2's destinations carry and what `Pages::index_of` compares — and
/// [`name_pairs`] resolves a leaf's value, which throws the identity away before a caller can
/// ask for it. A tree whose leaves are direct objects yields those objects unchanged, which is
/// a file naming a page it did not make an indirect object of.
///
/// At most [`MAX_TREE_PAIRS`] pairs; [`name_entries_within`] says whether the walk was cut.
#[must_use]
pub fn name_entries(
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
) -> Vec<(Vec<u8>, Object)> {
    name_entries_within(root, resolve, MAX_TREE_PAIRS).pairs
}

/// [`name_entries`], collecting at most `most` pairs (never more than [`MAX_TREE_PAIRS`]) and
/// naming the cut where the tree holds more.
#[must_use]
pub fn name_entries_within(
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    most: usize,
) -> Collected<(Vec<u8>, Object)> {
    let mut out = Vec::new();
    let mut walk = Walk::new(most);
    let mut objects = objects();
    collect(
        root,
        "Names",
        resolve,
        &mut objects,
        &mut walk,
        &mut |key, value, out: &mut Vec<(Vec<u8>, Object)>| {
            if let Object::String(bytes) = key {
                out.push((bytes.to_vec(), value));
            }
        },
        &mut out,
    );
    walk.finish(out, &objects)
}

/// One level of the walk [`number_pairs`] and [`name_pairs`] share.
///
/// `entry` is the leaf array's key — `/Nums` or `/Names` — and `push` is what a pair means to
/// the caller. The two trees differ in exactly those two places, which is why this is one
/// function: §7.9.7 defines a number tree as a name tree with integer keys, and a second copy
/// of the descent would be a second place for the cycle guard to be got wrong.
fn collect<T>(
    node: &Dictionary,
    entry: &str,
    resolve: &dyn Fn(&Object) -> Object,
    objects: &mut crate::walk::Walk,
    walk: &mut Walk,
    push: &mut dyn FnMut(Object, Object, &mut Vec<T>),
    out: &mut Vec<T>,
) {
    if walk.cut.is_some() {
        return;
    }
    // not a repair: an absent entry reads as Null so that the `if` below sees no array; the entry
    // is optional by node kind, not a value the file states.
    let stated = node.get(entry).unwrap_or(&Object::Null);
    if !matches!(stated, Object::Null) {
        // A pairs array named by two leaves is entered once: §7.9.6 makes each key the tree's
        // once, and a tree whose leaves share one array would otherwise hold its keys twice.
        let at = stated.as_reference().map_or(Site::WholeFile, Site::Object);
        let read = objects.enter(stated.as_reference(), |_| {
            let Object::Array(pairs) = resolve(stated) else {
                return;
            };
            for pair in pairs.as_chunks::<2>().0 {
                let (Some(key), Some(value)) = (pair.first(), pair.get(1)) else {
                    continue;
                };
                // The key is resolved and the value is not. A caller almost always wants the
                // object a leaf names, and resolves it — but §12.7.7's named pages want the
                // *reference*, because what identifies a page is its object identity, and a
                // resolution here would throw that away before anybody could ask for it.
                let key = resolve(key);
                // Charged before the pair is kept, so the bound is on what the walk holds.
                if !walk.admits(&key, at) {
                    return;
                }
                push(key, value.clone(), out);
            }
        });
        if matches!(read, Visit::Cut) {
            return;
        }
    }
    // not a repair: an absent entry reads as Null so that the `if` below sees no array; the entry
    // is optional by node kind, not a value the file states.
    let kids = node.get("Kids").unwrap_or(&Object::Null);
    if matches!(kids, Object::Null) {
        return;
    }
    // Whatever became of the `/Kids` array — read, met before, on the path, or past a bound the
    // walk names in its cut — nothing more is read at this node.
    let _ = objects.enter(kids.as_reference(), |objects| {
        let Object::Array(kids) = resolve(kids) else {
            return;
        };
        for kid in kids.iter() {
            let read = objects.enter(kid.as_reference(), |objects| {
                if let Some(child) = resolve(kid).as_dict() {
                    collect(child, entry, resolve, objects, walk, push, out);
                }
            });
            if matches!(read, Visit::Cut) || walk.cut.is_some() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{TreeKey, lookup, name_pairs, number_pairs};
    use crate::object::{Dictionary, Name, Object};

    /// Builds a node dictionary from entries, keeping the test fixtures readable.
    fn node(entries: &[(&str, Object)]) -> Dictionary {
        let mut dict = Dictionary::new();
        for (key, value) in entries {
            dict.insert(Name::new(key.as_bytes().to_vec()), value.clone());
        }
        dict
    }

    fn string(text: &str) -> Object {
        Object::String(text.as_bytes().into())
    }

    /// Everything here is direct, so resolution is the identity.
    fn direct(object: &Object) -> Object {
        object.clone()
    }

    /// A three-level tree: root, two intermediate nodes, four leaves.
    ///
    /// Deliberately not one leaf: §7.9.6's whole point is that a lookup descends, and a
    /// single-node fixture would pass with the descent deleted.
    fn names() -> Dictionary {
        let leaf = |low: &str, high: &str, pairs: Vec<Object>| {
            Object::Dictionary(node(&[
                (
                    "Limits",
                    Object::Array(vec![string(low), string(high)].into()),
                ),
                ("Names", Object::Array(pairs.into())),
            ]))
        };
        let branch = |low: &str, high: &str, kids: Vec<Object>| {
            Object::Dictionary(node(&[
                (
                    "Limits",
                    Object::Array(vec![string(low), string(high)].into()),
                ),
                ("Kids", Object::Array(kids.into())),
            ]))
        };
        let pair = |key: &str, value: i64| vec![string(key), Object::Integer(value)];
        let two = |a: &str, av: i64, b: &str, bv: i64| {
            let mut out = pair(a, av);
            out.extend(pair(b, bv));
            out
        };
        node(&[(
            "Kids",
            Object::Array(
                vec![
                    branch(
                        "aa",
                        "ad",
                        vec![
                            leaf("aa", "ab", two("aa", 1, "ab", 2)),
                            leaf("ac", "ad", two("ac", 3, "ad", 4)),
                        ],
                    ),
                    branch(
                        "ba",
                        "bd",
                        vec![
                            leaf("ba", "bb", two("ba", 5, "bb", 6)),
                            leaf("bc", "bd", two("bc", 7, "bd", 8)),
                        ],
                    ),
                ]
                .into(),
            ),
        )])
    }

    /// Every key in the tree is found, and one that is not in it is not invented.
    ///
    /// Three levels and four leaves on purpose: §7.9.6's whole point is that a lookup
    /// *descends*, and every key here sits two `/Kids` below the root, so the test fails if
    /// the descent is deleted. `bd`, the last key under the second branch, is asserted
    /// alongside `aa` so that stopping after the first subtree fails too.
    #[test]
    fn a_key_is_found_through_intermediate_nodes() {
        let root = names();
        for (key, value) in [
            ("aa", 1),
            ("ab", 2),
            ("ac", 3),
            ("ad", 4),
            ("ba", 5),
            ("bb", 6),
            ("bc", 7),
            ("bd", 8),
        ] {
            assert_eq!(
                lookup(&root, &TreeKey::Name(key.as_bytes()), &direct),
                Some(Object::Integer(value)),
                "{key}"
            );
        }
        assert_eq!(lookup(&root, &TreeKey::Name(b"az"), &direct), None);
        // A number key cannot address a name tree, and asking must answer nothing rather
        // than falling through to the first pair.
        assert_eq!(lookup(&root, &TreeKey::Number(1), &direct), None);
    }

    /// A node whose `/Limits` exclude the key is skipped, and one with no `/Limits` is not.
    ///
    /// The clause requires intermediate and leaf nodes to carry `/Limits`; real files omit
    /// them, and a reader that treated a missing hint as "no keys here" would lose the
    /// entries. Both halves are asserted because they pull in opposite directions.
    #[test]
    fn limits_narrow_the_search_and_their_absence_widens_it() {
        let unlimited = node(&[(
            "Kids",
            Object::Array(
                vec![Object::Dictionary(node(&[(
                    "Names",
                    Object::Array(vec![string("only"), Object::Integer(9)].into()),
                )]))]
                .into(),
            ),
        )]);
        assert_eq!(
            lookup(&unlimited, &TreeKey::Name(b"only"), &direct),
            Some(Object::Integer(9)),
            "a leaf with no /Limits still holds its keys"
        );

        let lying = node(&[(
            "Kids",
            Object::Array(
                vec![Object::Dictionary(node(&[
                    (
                        "Limits",
                        Object::Array(vec![string("a"), string("b")].into()),
                    ),
                    (
                        "Names",
                        Object::Array(vec![string("zzz"), Object::Integer(9)].into()),
                    ),
                ]))]
                .into(),
            ),
        )]);
        assert_eq!(
            lookup(&lying, &TreeKey::Name(b"zzz"), &direct),
            None,
            "a key outside a node's stated limits is not searched for inside it"
        );
    }

    /// A number tree's pairs come back in the order the tree holds them, across nodes.
    ///
    /// §12.4.2 needs the *sequence* rather than one key, because a labelling range runs to
    /// the start of the next one — so this asserts the order and not only the membership.
    #[test]
    fn a_number_trees_pairs_come_back_in_order() {
        let leaf =
            |pairs: Vec<Object>| Object::Dictionary(node(&[("Nums", Object::Array(pairs.into()))]));
        let root = node(&[(
            "Kids",
            Object::Array(
                vec![
                    leaf(vec![
                        Object::Integer(0),
                        string("i"),
                        Object::Integer(4),
                        string("1"),
                    ]),
                    leaf(vec![Object::Integer(7), string("A-8")]),
                ]
                .into(),
            ),
        )]);

        let pairs = number_pairs(&root, &direct);
        assert_eq!(
            pairs.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            [0, 4, 7]
        );
        assert_eq!(
            pairs.first().map(|(_, value)| value.clone()),
            Some(string("i"))
        );
    }

    /// A floor descends to one leaf and answers the greatest key not above the one asked.
    ///
    /// §7.9.7's `/Limits` under each kid; the fixture's two leaves are the reason the test can
    /// fail: a descent that took the first leaf for every key would answer 4 for 9.
    #[test]
    fn a_floor_is_the_greatest_key_not_above_the_one_asked() {
        use super::{Floor, number_floor};
        let leaf = |least: i64, greatest: i64, pairs: Vec<Object>| {
            Object::Dictionary(node(&[
                (
                    "Limits",
                    Object::Array(vec![Object::Integer(least), Object::Integer(greatest)].into()),
                ),
                ("Nums", Object::Array(pairs.into())),
            ]))
        };
        let root = node(&[(
            "Kids",
            Object::Array(
                vec![
                    leaf(
                        0,
                        4,
                        vec![
                            Object::Integer(0),
                            string("i"),
                            Object::Integer(4),
                            string("1"),
                        ],
                    ),
                    leaf(7, 7, vec![Object::Integer(7), string("A-8")]),
                ]
                .into(),
            ),
        )]);
        assert_eq!(
            number_floor(&root, 0, &direct),
            Floor::Found(0, string("i"))
        );
        assert_eq!(
            number_floor(&root, 3, &direct),
            Floor::Found(0, string("i"))
        );
        assert_eq!(
            number_floor(&root, 6, &direct),
            Floor::Found(4, string("1"))
        );
        assert_eq!(
            number_floor(&root, 9, &direct),
            Floor::Found(7, string("A-8"))
        );
        assert_eq!(number_floor(&root, -1, &direct), Floor::Below);
    }

    /// §7.9.7: a number tree's "keys shall be integers", and one written as a real of integral value
    /// is read as the integer it spells, in the pairs and in `/Limits` alike (ADR 9716, ADR 9926).
    /// One that spells none is no key.
    #[test]
    fn a_key_written_as_a_real_is_the_integer_it_spells() {
        use super::{Floor, number_floor};
        let real =
            |keys: &[f64]| -> Vec<Object> { keys.iter().map(|key| Object::Real(*key)).collect() };
        let leaf = |low: f64, high: f64| {
            Object::Dictionary(node(&[
                ("Limits", Object::Array(real(&[low, high]).into())),
                (
                    "Nums",
                    Object::Array(
                        vec![
                            Object::Real(low),
                            string("low"),
                            Object::Real(high),
                            string("high"),
                        ]
                        .into(),
                    ),
                ),
            ]))
        };
        let tree = node(&[(
            "Kids",
            Object::Array(vec![leaf(0.0, 3.0), leaf(5.0, 9.0)].into()),
        )]);
        for (key, expected) in [(3, Some("high")), (5, Some("low")), (4, None)] {
            assert_eq!(
                lookup(&tree, &TreeKey::Number(key), &direct),
                expected.map(string),
                "key {key}"
            );
        }
        assert_eq!(
            number_pairs(&tree, &direct)
                .iter()
                .map(|(key, _)| *key)
                .collect::<Vec<_>>(),
            [0, 3, 5, 9]
        );
        assert_eq!(
            number_floor(&tree, 7, &direct),
            Floor::Found(5, string("low"))
        );
        // A `/Limits` read as nothing would let the search into a node that says it has no such
        // key; the second leaf is misstated so that its pairs would answer.
        let shut = node(&[(
            "Kids",
            Object::Array(
                vec![Object::Dictionary(node(&[
                    ("Limits", Object::Array(real(&[5.0, 9.0]).into())),
                    (
                        "Nums",
                        Object::Array(vec![Object::Integer(3), string("misplaced")].into()),
                    ),
                ]))]
                .into(),
            ),
        )]);
        assert_eq!(lookup(&shut, &TreeKey::Number(3), &direct), None);
        let half = node(&[(
            "Nums",
            Object::Array(vec![Object::Real(3.5), string("none")].into()),
        )]);
        assert_eq!(number_pairs(&half, &direct), []);
        assert_eq!(number_floor(&half, 4, &direct), Floor::Unsaid);
    }

    /// A path that does not state its order is not answered: a floor from the wrong subtree
    /// would look like a right one.
    #[test]
    fn a_floor_without_stated_order_is_unsaid() {
        use super::{Floor, number_floor};
        let out_of_order = node(&[(
            "Nums",
            Object::Array(
                vec![
                    Object::Integer(5),
                    string("b"),
                    Object::Integer(0),
                    string("a"),
                ]
                .into(),
            ),
        )]);
        assert_eq!(number_floor(&out_of_order, 6, &direct), Floor::Unsaid);
        let no_limits = node(&[(
            "Kids",
            Object::Array(
                vec![Object::Dictionary(node(&[(
                    "Nums",
                    Object::Array(vec![Object::Integer(0), string("a")].into()),
                )]))]
                .into(),
            ),
        )]);
        assert_eq!(number_floor(&no_limits, 0, &direct), Floor::Unsaid);
    }

    /// A null key holds nothing, and the pairs after it keep their own values.
    ///
    /// Errata Collection 3's Issue #307 adds *Keys shall not be the null object.* to Table 36's
    /// `/Names` row and to §7.9.7's Table 37 `/Nums` row; the module comment has the annotation
    /// and why no sweep can see it. A `shall not` addressed to a writer is a malformed file to a
    /// reader, so what is asserted here is the reader's half: the pair with the null key answers
    /// nothing, and **every pair after it still holds the value the file put beside it**.
    ///
    /// The second half is the one worth a test. Both walks chunk the array by two, so a null in
    /// a key position costs exactly its own pair — where a reader that dropped the null *element*
    /// before pairing would re-pair the whole remainder against itself and hand back the wrong
    /// value for every key past the fault. The fixture puts the null in the middle and gives
    /// every key a different value so that a shift by one cannot pass.
    ///
    /// Hand-built rather than taken from a document (trap 8): a file that states one is by this
    /// erratum's own words a file that should not exist.
    #[test]
    fn a_null_key_yields_nothing_and_leaves_its_neighbours_paired() {
        let names = node(&[(
            "Names",
            Object::Array(
                vec![
                    string("aa"),
                    Object::Integer(1),
                    Object::Null,
                    Object::Integer(2),
                    string("ac"),
                    Object::Integer(3),
                ]
                .into(),
            ),
        )]);
        assert_eq!(
            name_pairs(&names, &direct),
            vec![
                (b"aa".to_vec(), Object::Integer(1)),
                (b"ac".to_vec(), Object::Integer(3)),
            ],
            "a null key costs its own pair and no other"
        );
        assert_eq!(
            lookup(&names, &TreeKey::Name(b"ac"), &direct),
            Some(Object::Integer(3)),
            "the key after the null still finds its own value"
        );

        let nums = node(&[(
            "Nums",
            Object::Array(
                vec![
                    Object::Integer(0),
                    string("i"),
                    Object::Null,
                    string("skipped"),
                    Object::Integer(7),
                    string("A-8"),
                ]
                .into(),
            ),
        )]);
        assert_eq!(
            number_pairs(&nums, &direct),
            vec![(0, string("i")), (7, string("A-8"))],
            "the same sentence is stated twice, once per tree"
        );
    }

    /// A tree whose `/Kids` point back at an ancestor terminates.
    ///
    /// Not hypothetical: `/Kids` "shall be an array of indirect references", so a file can
    /// name any object, and a reader that followed them without a visited set would walk
    /// forever on one that names its own parent.
    #[test]
    fn a_cycle_in_the_kids_terminates() {
        use crate::object::ObjectId;

        let root = node(&[(
            "Kids",
            Object::Array(vec![Object::Reference(ObjectId::new(1, 0))].into()),
        )]);
        let cyclic = |object: &Object| match object {
            Object::Reference(_) => Object::Dictionary(node(&[(
                "Kids",
                Object::Array(vec![Object::Reference(ObjectId::new(1, 0))].into()),
            )])),
            other => other.clone(),
        };

        assert_eq!(lookup(&root, &TreeKey::Name(b"anything"), &cyclic), None);
        assert_eq!(number_pairs(&root, &cyclic), [] as [(i64, Object); 0]);
    }

    /// A root of 4096 kids, kid `n` naming object `leaf(n)` as its `/Nums` or `/Names` array, and
    /// every such object resolving to `array`: review 2497's D05 shape.
    ///
    /// **Every test that calls this carries `#[cfg_attr(miri, ignore = …)]`.** Its subject is a
    /// count bound — [`super::MAX_TREE_PAIRS`] pairs or [`super::MAX_TREE_KEY_BYTES`] bytes of keys
    /// reached through 4096 leaves — and reaching the bound is the point, so the plant cannot
    /// be made smaller without making it a different test. Under the interpreter one such test runs
    /// past CI's 30-minute ceiling on its own and takes the job with it (ADR 6061); Miri is there for
    /// aliasing and undefined behaviour in the parsers (ADR 0450), and the walk's code is the same
    /// code the small trees above take through it, so what is skipped is arithmetic, not memory.
    fn shared_leaves(
        entry: &'static str,
        leaf: fn(u32) -> u32,
        array: Object,
    ) -> (Dictionary, impl Fn(&Object) -> Object) {
        use crate::object::ObjectId;

        let kids: Vec<Object> = (1..=4096)
            .map(|number| Object::Reference(ObjectId::new(number, 0)))
            .collect();
        let root = node(&[("Kids", Object::Array(kids.into()))]);
        let resolve = move |object: &Object| match object {
            Object::Reference(id) if id.number <= 4096 => Object::Dictionary(node(&[(
                entry,
                Object::Reference(ObjectId::new(leaf(id.number), 0)),
            )])),
            Object::Reference(_) => array.clone(),
            other => other.clone(),
        };
        (root, resolve)
    }

    /// `[0 0 1 1 … n−1 n−1]`, a leaf of `n` number-tree pairs.
    fn numbered(n: i64) -> Object {
        Object::Array(
            (0..n)
                .flat_map(|key| [Object::Integer(key), Object::Integer(key)])
                .collect::<Vec<_>>()
                .into(),
        )
    }

    /// 4096 leaves naming one array of 65 536 pairs were 2^28 pairs; the array is read once.
    #[cfg_attr(
        miri,
        ignore = "a walk to the tree bound, past CI's ceiling under the interpreter; ADR 6061"
    )]
    #[test]
    fn leaves_that_share_one_array_read_it_once() {
        let (root, resolve) = shared_leaves("Nums", |_| 9999, numbered(65_536));
        let collected = super::number_pairs_within(&root, &resolve, super::MAX_TREE_PAIRS);
        assert_eq!(collected.pairs.len(), 65_536);
        assert!(collected.cut.is_none(), "one array is within the bound");
    }

    /// Distinct leaves holding 2^21 pairs between them stop at the bound, and say so; a caller's
    /// smaller bound is the walk's.
    #[cfg_attr(
        miri,
        ignore = "a walk to the tree bound, past CI's ceiling under the interpreter; ADR 6061"
    )]
    #[test]
    fn a_walk_past_its_bound_keeps_the_pairs_before_it_and_names_the_cut() {
        let (root, resolve) = shared_leaves("Nums", |number| number + 10_000, numbered(512));
        let collected = super::number_pairs_within(&root, &resolve, super::MAX_TREE_PAIRS);
        assert_eq!(collected.pairs.len(), super::MAX_TREE_PAIRS);
        let cut = collected.cut.expect("2^21 pairs pass the bound");
        assert_eq!(cut.bound.name, "syntax/tree-pairs");

        let collected = super::number_pairs_within(&root, &resolve, 10);
        assert_eq!(collected.pairs.len(), 10);
        assert!(collected.cut.is_some(), "the caller's bound is a cut too");
    }

    /// `n` nodes each naming one `/Kids` array of `n` leaves by reference: review 2498's R01 over
    /// review 2497's D05 (ADR 6214). With a record of the nodes alone, every node read the whole
    /// array again — `n²` steps from a file of `2n` small objects — so the array is a thing the
    /// walk enters, once, as a leaf array is. Counted as resolutions of the array.
    #[test]
    fn nodes_that_share_one_kids_array_read_it_once() {
        use crate::object::ObjectId;
        use std::cell::Cell;

        const NODES: u32 = 1024;
        const KIDS: u32 = 9999;
        let references = |numbers: std::ops::RangeInclusive<u32>| {
            Object::Array(
                numbers
                    .map(|number| Object::Reference(ObjectId::new(number, 0)))
                    .collect::<Vec<_>>()
                    .into(),
            )
        };
        let root = node(&[("Kids", references(1..=NODES))]);
        let reads = Cell::new(0_usize);
        let resolve = |object: &Object| match object {
            Object::Reference(id) if id.number == KIDS => {
                reads.set(reads.get() + 1);
                references(NODES + 1..=2 * NODES)
            }
            Object::Reference(id) if id.number <= NODES => {
                Object::Dictionary(node(&[("Kids", Object::Reference(ObjectId::new(KIDS, 0)))]))
            }
            Object::Reference(_) => Object::Dictionary(node(&[])),
            other => other.clone(),
        };

        let collected = super::number_pairs_within(&root, &resolve, super::MAX_TREE_PAIRS);
        assert_eq!(collected.pairs, []);
        assert_eq!(
            reads.get(),
            1,
            "the number tree's walk reads the shared /Kids once"
        );

        reads.set(0);
        assert_eq!(lookup(&root, &TreeKey::Name(b"absent"), &resolve), None);
        assert_eq!(reads.get(), 1, "a lookup reads the shared /Kids once");
    }

    /// Keys a name tree hands back as owned bytes are bounded in bytes as well as in count: a 64
    /// KiB key named 2048 times stops at 64 MiB of keys.
    #[cfg_attr(
        miri,
        ignore = "a walk to the tree bound, past CI's ceiling under the interpreter; ADR 6061"
    )]
    #[test]
    fn name_keys_are_bounded_in_bytes() {
        let key = Object::String(vec![b'k'; 1 << 16].into());
        let array = Object::Array(
            (0..2048)
                .flat_map(|_| [key.clone(), Object::Integer(1)])
                .collect::<Vec<_>>()
                .into(),
        );
        let (root, resolve) = shared_leaves("Names", |_| 9999, array);
        let collected = super::name_pairs_within(&root, &resolve, super::MAX_TREE_PAIRS);
        assert_eq!(collected.pairs.len(), super::MAX_TREE_KEY_BYTES >> 16);
        let cut = collected.cut.expect("2048 keys of 64 KiB pass the bound");
        assert_eq!(cut.bound.name, "syntax/tree-key-bytes");
    }
}
