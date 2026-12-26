//! §14.8.2.5's logical order: the document read element by element.
//!
//! The walk of the tree in the order its `/K` arrays state, and the text each element's content
//! gives. `Tree::logical_range`, the range of one element's text, stays in the root beside the
//! entry points it calls these through (ADR 2046).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use pdf_syntax::{Dictionary, Document, ObjectId, Site};

use super::{Child, MAX_CHILDREN, MAX_DEPTH, MAX_ELEMENTS, Reading, Tree, Walk};
use crate::repair;

impl Tree {
    /// §14.8.2.5.1's logical content order, for one page.
    ///
    /// > Logical content order -the ordering for semantic purposes -shall be defined by a
    /// > depth-first traversal of the document's logical structure hierarch y.
    ///
    /// against which the other order is the stream's: "\[p]age content order shall be defined by
    /// the sequencing of graphics objects within a page's content stream". The clause says the
    /// two "should coincide" and then spends a NOTE explaining when they cannot — overlapping
    /// objects, a headline spanning two pages, two articles beginning on one page — so a
    /// consumer that wants meaning has to walk the tree and a consumer that wants pixels has to
    /// walk the stream.
    ///
    /// The items are this page's only, in the tree's order, and **annotations are among them**:
    /// §14.8.2.5.2 says an annotation "is not interleaved within the page's content stream" and
    /// that "\[t]he position of an annotation in the logical content order is determined from the
    /// document's logical structure", which is exactly the object references this walk already
    /// returns.
    ///
    /// A content item whose `/Pg` is absent is included: Table 355 makes the entry required only
    /// where an element has content items of the integer form, and an element that states none
    /// anywhere in its ancestry has left the page unstated rather than said "not this page".
    #[must_use]
    pub fn logical_order(&self, document: &Document, page: ObjectId) -> Reading<Child> {
        self.with_walk(document, |walked| {
            // An element is not a content item; the walk returns both and only the leaves are
            // ordered content, which the index holds by page — a content item stating no page
            // is on every page's list.
            let on_page = walked
                .leaves
                .get(&Some(document.place_of(page).0))
                .map_or(&[][..], Vec::as_slice);
            let unpaged = walked.leaves.get(&None).map_or(&[][..], Vec::as_slice);
            let mut positions: Vec<usize> =
                Vec::with_capacity(on_page.len().saturating_add(unpaged.len()));
            positions.extend_from_slice(on_page);
            positions.extend_from_slice(unpaged);
            positions.sort_unstable();
            Reading {
                items: positions
                    .into_iter()
                    .filter_map(|at| walked.walk.items.get(at).map(|(_, child)| child.clone()))
                    .collect(),
                truncated: walked.walk.truncated,
            }
        })
    }

    /// Runs `answer` over [`Self::walk`], made once per document and indexed by page.
    ///
    /// **One walk of the tree per document, not one per page-scoped question** (review 2497,
    /// D09; review 2498, R07). Every page's reading order, tab order and logical text walked the
    /// whole tree — up to `MAX_ELEMENTS` items — to answer for one page, on every Tab press and
    /// for every page of a copy. The walk is a function of the bytes and [`Tree::of`] is the only
    /// tree a document has, so it is kept in [`Document::derived`] (ADR 2448). ADR 4462.
    pub(super) fn with_walk<R>(&self, document: &Document, answer: impl FnOnce(&Walked) -> R) -> R {
        let memo = document.derived::<WalkMemo>();
        answer(
            memo.0
                .get_or_init(|| Walked::of(document, self.walk(document))),
        )
    }

    /// A page's readback, rearranged into §14.8.2.5.1's logical content order.
    ///
    /// Every marked-content sequence the structure tree reaches, in the tree's order, with the
    /// text each one covered in [`crate::Interpretation::text`]. Sequences the tree does not
    /// reach are **left out**, which is the clause's own position twice over: only structure
    /// elements are part of the logical content order, and §14.8.2.5.1 NOTE 3 says of the one
    /// case a reader might expect otherwise that "\[a]rtifacts not contained within an Artifact
    /// structure element are not considered part of the logical content order".
    ///
    /// A form or image `XObject` an object reference names is here, at the place the reference
    /// stands, once: §14.7.5.3 makes such an object the element's content outright, and what it
    /// read back is in the page's content stream where its `Do` stood. Bytes of it a
    /// marked-content sequence already covers are that sequence's, by §14.7.5.3's NOTE 1, as in
    /// [`Self::logical_range`].
    ///
    /// Annotations are in [`Self::logical_order`] and not here. This is the page's *content
    /// streams* in the other order, which is what `tests/logical_order.rs` compares with the
    /// order they were shown in; an appearance's readback has no stream order on the page to be
    /// compared with, and [`Self::logical_range`] is where it is placed (ADR 1970).
    ///
    /// Equal to `interpretation.text` on a page whose two orders coincide, which the clause
    /// says they *should* — and `tests/logical_order.rs` measures how often they do.
    ///
    /// `None` where [`Self::logical_order`] was truncated: a prefix of the tree gives a prefix
    /// of the page's text, and answering with it would be the one failure a caller cannot see.
    #[must_use]
    pub fn logical_text(
        &self,
        document: &Document,
        page: ObjectId,
        interpretation: &crate::Interpretation,
    ) -> Option<String> {
        let order = self.logical_order(document, page);
        if order.truncated {
            return None;
        }
        let content =
            crate::content::ContentIndex::of(&interpretation.marked, &interpretation.objects);
        let mut out = String::new();
        let mut placed_objects: BTreeSet<ObjectId> = BTreeSet::new();
        for item in order.items {
            let ranges: Vec<std::ops::Range<usize>> = match item {
                // Both halves of §14.7.5.2's key: the identifier is unique only "within its
                // content stream", so a page whose `/Contents` and whose form `XObject` both
                // number from zero has two sequences called `/MCID 0` and one of them is not
                // this element's.
                Child::MarkedContent { mcid, stream, .. } => content
                    .named(mcid, stream)
                    .iter()
                    .map(|span| span.range.clone())
                    .collect(),
                Child::Object { object, .. } if placed_objects.insert(object) => content
                    .object(object)
                    .iter()
                    .filter(|span| matches!(span.item, crate::content::ObjectItem::XObject { .. }))
                    .flat_map(|span| content.outside(span.range.clone()))
                    .collect(),
                Child::Object { .. } | Child::Element(_) => continue,
            };
            for range in ranges {
                if let Some(text) = interpretation.text.get(range) {
                    out.push_str(text);
                }
            }
        }
        Some(out)
    }

    /// One level of [`Self::walk`].
    ///
    /// The visited set holds [`ObjectId`]s and not dictionaries, which is what makes a large
    /// tree walkable at all: a `Vec<Dictionary>` searched linearly is quadratic in the number
    /// of elements *and* compares whole dictionaries at each step. Measured on ISO 32000-2
    /// (ADR 0257): **16.8 s** for 44 651 elements searched linearly, against **151 ms** for all
    /// 78 468 with the set. `logical_order` walks the whole tree once per page, so the linear
    /// search would cost 16.8 s of every §14.8.2.5 question asked of the document this project
    /// checks itself against.
    ///
    /// An element reached other than through a reference has no identity to remember and is
    /// always descended into. That loses nothing: a dictionary written inline in its parent's
    /// `/K` is contained by that parent, so it can be reached once and cannot close a cycle,
    /// and [`MAX_DEPTH`] bounds it regardless.
    pub(super) fn descend(
        &self,
        document: &Document,
        element: Option<(&Dictionary, Site)>,
        depth: usize,
        out: &mut Walk,
        seen: &mut BTreeSet<ObjectId>,
    ) {
        let (element, at) = element.unzip();
        // not a repair: the place a cut is said at. The root is the catalog's, so its place is the
        // file; an element written inside its parent has its parent's.
        let at = at.unwrap_or(Site::WholeFile);
        let (children, cut) = self.bounded_children_past(document, element, seen);
        // All three bounds are this reader's, not §14.7.2's, which sets none: an element at the
        // depth bound that still has children, a `/K` array longer than `MAX_CHILDREN`, or a tree
        // of more than `MAX_ELEMENTS` leaves a prefix of the tree. The walk says so to its caller,
        // and to the document's channel for a report that judges what the walk yields (ADR 9656).
        let stop = |out: &mut Walk, bound, spent, limit| {
            // The first cut of a walk is what every later one follows from.
            if !out.truncated {
                document.record_cut(repair::cut(bound, at, spent, limit));
            }
            out.truncated = true;
        };
        if cut {
            let spent = MAX_CHILDREN.saturating_add(1);
            stop(out, &repair::STRUCTURE_CHILDREN, spent, MAX_CHILDREN);
        }
        if depth >= MAX_DEPTH {
            if !children.is_empty() {
                let spent = depth.saturating_add(1);
                stop(out, &repair::STRUCTURE_DEPTH, spent, MAX_DEPTH);
            }
            return;
        }
        for (child, id) in children {
            if out.items.len() >= MAX_ELEMENTS {
                let spent = MAX_ELEMENTS.saturating_add(1);
                stop(out, &repair::STRUCTURE_ITEMS, spent, MAX_ELEMENTS);
                return;
            }
            let descend_into = match (&child, id) {
                (Child::Element(dict), None) => Some(dict.clone()),
                (Child::Element(dict), Some(id)) if seen.insert(id) => Some(dict.clone()),
                _ => None,
            };
            out.items.push((depth, child));
            if let Some(dict) = descend_into {
                let below = Some((&dict, id.map_or(at, Site::Object)));
                self.descend(document, below, depth.saturating_add(1), out, seen);
            }
        }
    }
}

/// [`Tree::with_walk`]'s memo, beside the document.
#[derive(Default)]
struct WalkMemo(OnceLock<Walked>);

/// The tree walked once: the walk, and its content items' positions by the page each states.
pub(super) struct Walked {
    /// [`Tree::walk`]'s answer.
    pub(super) walk: Walk,
    /// The positions in `walk` of the content items, by the object that holds the page `/Pg` leads
    /// to (ADR 10399); `None` for those stating none.
    leaves: BTreeMap<Option<ObjectId>, Vec<usize>>,
}

impl Walked {
    /// Indexes `walk`'s content items by page.
    fn of(document: &Document, walk: Walk) -> Self {
        let mut places = BTreeMap::new();
        let mut leaves: BTreeMap<Option<ObjectId>, Vec<usize>> = BTreeMap::new();
        for (at, (_, child)) in walk.items.iter().enumerate() {
            if let Child::MarkedContent { page, .. } | Child::Object { page, .. } = child {
                let page = page.map(|page| {
                    *places
                        .entry(page)
                        .or_insert_with(|| document.place_of(page).0)
                });
                leaves.entry(page).or_default().push(at);
            }
        }
        Self { walk, leaves }
    }
}
