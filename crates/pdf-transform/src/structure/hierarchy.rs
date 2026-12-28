//! The walk that decides which structure elements reach a carried page, and the slots it gives
//! them (ISO 32000-2 §14.7.2).
//!
//! **Read once, decided per output.** Which elements the tree has, in what order they are met and
//! which page each content item is on are the document's; which of them an output keeps is a
//! question about its pages. A split asks the second question once for each piece, so the first is
//! a [`Hierarchy`] the pieces share: ISO 32000-2 itself has 78 468 elements, and a piece of one
//! page keeps about a hundred. Each element holds the span of pages its subtree is on and the
//! counts a report needs of it, so a subtree on none of an output's pages is passed over in one
//! comparison (ADR 11140 has what it measured).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{Carry, Child, Element, Host, MAX_DEPTH, children_of, structure_root};
use crate::Refusal;

/// One document's structure hierarchy, as [`Carry::decide`] asks it questions.
#[derive(Debug, Default)]
pub(crate) struct Hierarchy {
    /// Every element, each before its children, in the order the walk meets them: an element's
    /// subtree is the run of entries [`Node::subtree`] names.
    nodes: Vec<Node>,
    /// The top-level elements, as positions in [`Self::nodes`].
    tops: Vec<usize>,
    /// Top-level elements written directly into the root's `/K`.
    inline_tops: u64,
    /// Every page an element or a content item names, numbered in the order the walk meets them —
    /// close to the pages' own order wherever the tree is written in it, which is what keeps a
    /// subtree's span narrow.
    pages: BTreeMap<ObjectId, usize>,
    /// Every element in [`Self::nodes`], for [`Self::holds`].
    ids: BTreeSet<ObjectId>,
}

/// One structure element that is a dictionary.
#[derive(Debug)]
struct Node {
    /// The element's object.
    id: ObjectId,
    /// Table 355's `/Pg`, as the page's number in [`Hierarchy::pages`].
    page: Option<usize>,
    /// Table 355's `/ID`, where it is a string.
    identifier: Option<Object>,
    /// Its children that are elements or content items, in the source's order.
    kids: Vec<Kid>,
    /// Whether it states no children at all, which is not the same as [`Self::kids`] being empty.
    contentless: bool,
    /// The element's own position and its descendants'.
    subtree: Range<usize>,
    /// The first and last page a content item of the subtree is on, or `None` where none is on
    /// one.
    span: Option<(usize, usize)>,
    /// What the subtree holds, for an output that keeps nothing of it.
    tally: Tally,
    /// Children no output keeps, by why: written directly here, below [`MAX_DEPTH`], or content
    /// with no page to be on.
    lost: Lost,
}

/// One child of an element.
#[derive(Debug)]
enum Kid {
    /// An element, as its position in [`Hierarchy::nodes`].
    Element(usize),
    /// §14.7.5.2's integer, on the element's own page.
    Item(Object, usize),
    /// Table 357's or Table 358's dictionary, and the page it is on.
    Reference(Dictionary, usize),
}

/// How much one subtree holds.
#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    /// Content items that are on a page.
    items: u64,
    /// The children no output keeps.
    lost: Lost,
}

/// Children no output keeps.
#[derive(Debug, Default, Clone, Copy)]
struct Lost {
    /// Table 355 makes `/P` "( Required; shall be an indirect reference )", so an element written
    /// directly into its parent cannot be named by its own children, and a hierarchy this module
    /// rebuilds by reference cannot hold it: counted apart from the elements that reach no page,
    /// and reported for what it is (ADR 9439).
    inline: u64,
    /// Elements below [`MAX_DEPTH`].
    deep: u64,
    /// Content items with no `/Pg` anywhere to place them on.
    unplaceable: u64,
}

impl Lost {
    /// Both.
    fn add(&mut self, other: Self) {
        self.inline = self.inline.saturating_add(other.inline);
        self.deep = self.deep.saturating_add(other.deep);
        self.unplaceable = self.unplaceable.saturating_add(other.unplaceable);
    }
}

/// The wider of two spans of pages.
fn joined(one: Option<(usize, usize)>, other: Option<(usize, usize)>) -> Option<(usize, usize)> {
    match (one, other) {
        (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
        (span, None) | (None, span) => span,
    }
}

impl Hierarchy {
    /// Reads a document's hierarchy; an empty one where the document states no tree.
    pub(crate) fn of(document: &Document) -> Self {
        structure_root(Some(document)).map_or_default(|root| Self::read(document, &root))
    }

    /// Reads the hierarchy under one structure tree root.
    fn read(document: &Document, root: &Dictionary) -> Self {
        let mut hierarchy = Self::default();
        for child in children_of(document, root) {
            let Some(id) = child.as_reference().map(|named| document.place_of(named).0) else {
                hierarchy.inline_tops = hierarchy.inline_tops.saturating_add(1);
                continue;
            };
            if let Entered::At(node) = hierarchy.enter(document, id, 0) {
                hierarchy.tops.push(node);
            }
        }
        hierarchy
    }

    /// Whether an object is an element of the tree.
    pub(crate) fn holds(&self, id: ObjectId) -> bool {
        self.ids.contains(&id)
    }

    /// The number a page is known by here.
    fn page(&mut self, id: ObjectId) -> usize {
        let next = self.pages.len();
        *self.pages.entry(id).or_insert(next)
    }

    /// Reads one element and what is under it, once however many parents name it.
    fn enter(&mut self, document: &Document, id: ObjectId, depth: usize) -> Entered {
        if depth >= MAX_DEPTH {
            return Entered::TooDeep;
        }
        if self.ids.contains(&id) {
            return Entered::Nothing;
        }
        let Object::Dictionary(element) = document.value_of(id) else {
            return Entered::Nothing;
        };
        self.ids.insert(id);
        // Table 355's `/Pg`: "( Optional; required if K is an integer object or an array
        // containing integer objects; shall be an indirect reference ) A page object
        // representing a page on which some or all of the content items designated by the K
        // entry shall be rendered."
        let page = element
            .get("Pg")
            .and_then(Object::as_reference)
            .map(|page| self.page(document.place_of(page).0));
        let children = children_of(document, &element);
        let identifier = match document.get_key(&element, "ID") {
            Object::String(bytes) => Some(Object::String(bytes)),
            _ => None,
        };
        let at = self.nodes.len();
        self.nodes.push(Node {
            id,
            page,
            identifier,
            kids: Vec::new(),
            contentless: children.is_empty(),
            subtree: at..at.saturating_add(1),
            span: None,
            tally: Tally::default(),
            lost: Lost::default(),
        });
        let mut kids = Vec::new();
        let mut lost = Lost::default();
        let mut tally = Tally::default();
        let mut span = None;
        for child in &children {
            match self.child(document, child, page, depth, &mut lost) {
                Some(Kid::Element(kid)) => {
                    if let Some(node) = self.nodes.get(kid) {
                        tally.items = tally.items.saturating_add(node.tally.items);
                        tally.lost.add(node.tally.lost);
                        span = joined(span, node.span);
                    }
                    kids.push(Kid::Element(kid));
                }
                Some(kid) => {
                    if let Kid::Item(_, page) | Kid::Reference(_, page) = &kid {
                        tally.items = tally.items.saturating_add(1);
                        span = joined(span, Some((*page, *page)));
                    }
                    kids.push(kid);
                }
                None => {}
            }
        }
        tally.lost.add(lost);
        let end = self.nodes.len();
        if let Some(node) = self.nodes.get_mut(at) {
            node.kids = kids;
            node.subtree = at..end;
            node.span = span;
            node.tally = tally;
            node.lost = lost;
        }
        Entered::At(at)
    }

    /// What one child of an element is, or `None` for one no output keeps, counted in `lost`
    /// where the report names its kind.
    fn child(
        &mut self,
        document: &Document,
        child: &Object,
        stated_page: Option<usize>,
        depth: usize,
        lost: &mut Lost,
    ) -> Option<Kid> {
        let resolved = super::resolved_kid(document, child);
        let unplaceable = |lost: &mut Lost| {
            lost.unplaceable = lost.unplaceable.saturating_add(1);
            None
        };
        match &resolved {
            // §14.7.5.2's second form: "[a]n integer that specifies the marked-content
            // identifier", read against Table 355's `/Pg` on this element.
            Object::Integer(_) => match stated_page {
                Some(page) => Some(Kid::Item(resolved, page)),
                None => unplaceable(lost),
            },
            Object::Dictionary(dict) => {
                let kind = dict.get("Type").and_then(Object::as_name);
                // Table 357's marked-content reference and Table 358's object reference are the
                // two content items that are dictionaries. Each may state a `/Pg` of its own,
                // which *takes precedence over any Pg entry in the structure element containing*
                // it, as Issue #431 (published on pdf-issues.pdfa.org) words the cell. Anything
                // else is Table 355's own default: "[i]f the value of K is a dictionary
                // containing no Type entry, it shall be assumed to be a structure element
                // dictionary."
                if matches!(kind.map(Name::as_bytes), Some(b"MCR" | b"OBJR")) {
                    let here = dict
                        .get("Pg")
                        .and_then(Object::as_reference)
                        .map(|page| self.page(document.place_of(page).0));
                    return match here.or(stated_page) {
                        Some(page) => Some(Kid::Reference(dict.clone(), page)),
                        None => unplaceable(lost),
                    };
                }
                // An element written directly into this one's `/K`, as at the root.
                let Some(named) = child.as_reference() else {
                    lost.inline = lost.inline.saturating_add(1);
                    return None;
                };
                let id = document.place_of(named).0;
                match self.enter(document, id, depth.saturating_add(1)) {
                    Entered::At(node) => Some(Kid::Element(node)),
                    Entered::TooDeep => {
                        lost.deep = lost.deep.saturating_add(1);
                        None
                    }
                    Entered::Nothing => None,
                }
            }
            _ => None,
        }
    }
}

/// What [`Hierarchy::enter`] made of one reference to an element.
enum Entered {
    /// The element, at this position.
    At(usize),
    /// Nothing, because it lies below [`MAX_DEPTH`].
    TooDeep,
    /// Nothing, because it is no dictionary or was met before.
    Nothing,
}

/// What [`Carry::keep`] found one element to reach.
#[derive(Debug, PartialEq)]
enum Reach {
    /// A page the output holds, through the element's own content or a descendant's.
    Page,
    /// Nothing, because the element states no children at all; it goes where its parent goes.
    Contentless,
    /// No page the output holds.
    Nothing,
}

/// One source's part of an output, for the walk that decides what of its tree is kept.
struct Held<'a> {
    /// The document's position among the opened ones.
    at: usize,
    /// Its hierarchy.
    tree: &'a Hierarchy,
    /// The output's number for each page it holds, by the page's number in the hierarchy.
    pages: BTreeMap<usize, ObjectId>,
}

impl Held<'_> {
    /// Whether the output holds a page of this span.
    fn touches(&self, span: Option<(usize, usize)>) -> bool {
        span.is_some_and(|(first, last)| self.pages.range(first..=last).next().is_some())
    }
}

/// The object that holds what `value` leads to, where `value` is a reference: what every element
/// and page of the source is known by here, whatever chain names it ([`pdf_syntax::Document::place_of`], ADR
/// 10362).
pub(super) fn element_named(host: &dyn Host, at: usize, value: &Object) -> Option<ObjectId> {
    let named = value.as_reference()?;
    Some(
        host.source(at)
            .map_or(named, |document| document.place_of(named).0),
    )
}

impl Carry {
    /// Walks one source's hierarchy from the structure tree root, keeping what reaches a page.
    pub(super) fn decide(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        tree: &Hierarchy,
        carried: &BTreeMap<ObjectId, ObjectId>,
    ) {
        let held = Held {
            at,
            tree,
            pages: carried
                .iter()
                .filter_map(|(page, placed)| Some((*tree.pages.get(page)?, *placed)))
                .collect(),
        };
        self.inline_elements = self.inline_elements.saturating_add(tree.inline_tops);
        for top in &tree.tops {
            if self.keep(host, &held, *top, None) == Reach::Page
                && let Some(node) = tree.nodes.get(*top)
            {
                self.tops.push((at, node.id));
            }
        }
    }

    /// One element: kept where it reaches a carried page, dropped otherwise.
    ///
    /// Depth-first and bottom-up, because an element is kept for its descendants as much as for
    /// its own content: §14.7.2 makes `/K` "\[t]he children of this structure element", and an
    /// ancestor of a kept child is what holds it in the hierarchy.
    ///
    /// **An element with no children at all goes where its parent goes.** Table 355 makes `/K`
    /// optional, so an element may state no content and be on no page, and the hierarchy around
    /// it can still require it: Table 369 has a `Warichu` hold `WP`, `WT`, `WP` in that order,
    /// where a `WP` holding no punctuation is still the boundary the sequence names. Such an
    /// element is [`Reach::Contentless`], and its parent keeps it, in its place among the kept
    /// children, whenever something else keeps the parent (ADR 2999).
    fn keep(
        &mut self,
        host: &mut dyn Host,
        held: &Held<'_>,
        index: usize,
        parent: Option<ObjectId>,
    ) -> Reach {
        let Some(node) = held.tree.nodes.get(index) else {
            return Reach::Nothing;
        };
        if node.contentless && parent.is_some() {
            return Reach::Contentless;
        }
        if !held.touches(node.span) {
            // Nothing under it is on a page the output holds.
            self.pass_over(node.tally);
            self.drop_elements(host, held, node.subtree.clone());
            return Reach::Nothing;
        }
        let at = held.at;
        self.lose(node.lost);
        let mut kept: Vec<Child> = Vec::new();
        // The contentless children, by their position in `kept`, decided once the rest is.
        let mut contentless: Vec<(usize, usize)> = Vec::new();
        for kid in &node.kids {
            match kid {
                Kid::Element(kid) => match self.keep(host, held, *kid, Some(node.id)) {
                    Reach::Page => {
                        if let Some(node) = held.tree.nodes.get(*kid) {
                            kept.push(Child::Element(node.id));
                        }
                    }
                    Reach::Contentless => contentless.push((kept.len(), *kid)),
                    Reach::Nothing => {}
                },
                Kid::Item(item, page) if held.pages.contains_key(page) => {
                    kept.push(Child::Item(item.clone()));
                }
                Kid::Reference(dictionary, page) if let Some(placed) = held.pages.get(page) => {
                    kept.push(Child::Reference {
                        dictionary: dictionary.clone(),
                        page: *placed,
                    });
                }
                Kid::Item(..) | Kid::Reference(..) => {
                    self.dropped_items = self.dropped_items.saturating_add(1);
                }
            }
        }

        if kept.is_empty() {
            // The span holds a page of the output and no item under this element is on it. It is
            // *blocked* rather than merely skipped, so that a `/Ref` or an attribute naming it
            // cannot drag its subtree in.
            for (_, element) in &contentless {
                self.drop_elements(host, held, *element..element.saturating_add(1));
            }
            self.drop_elements(host, held, index..index.saturating_add(1));
            return Reach::Nothing;
        }
        // Inserted from the last, so that each position still counts the children before it.
        for (position, element) in contentless.into_iter().rev() {
            let Some(element) = held.tree.nodes.get(element) else {
                continue;
            };
            self.identify(at, element);
            self.elements.push(Element {
                at,
                source: element.id,
                parent: Some(node.id),
                children: Vec::new(),
                page: None,
            });
            kept.insert(position, Child::Element(element.id));
        }
        self.identify(at, node);
        self.elements.push(Element {
            at,
            source: node.id,
            parent,
            children: kept,
            page: node.page.and_then(|page| held.pages.get(&page).copied()),
        });
        Reach::Page
    }

    /// Records a kept element's `/ID`.
    ///
    /// Table 355: "The string shall be unique among all elements in the document's structure
    /// hierarchy." Checked once the whole hierarchy is decided, so that a collision names both
    /// sources rather than whichever was walked second.
    fn identify(&mut self, at: usize, node: &Node) {
        if let Some(Object::String(bytes)) = &node.identifier {
            self.ids.entry(bytes.to_vec()).or_insert((at, node.id));
        }
    }

    /// Counts a subtree the output keeps nothing of.
    fn pass_over(&mut self, tally: Tally) {
        self.dropped_items = self.dropped_items.saturating_add(tally.items);
        self.lose(tally.lost);
    }

    /// Counts children no output keeps.
    fn lose(&mut self, lost: Lost) {
        self.inline_elements = self.inline_elements.saturating_add(lost.inline);
        self.too_deep = self.too_deep.saturating_add(lost.deep);
        self.unplaceable = self.unplaceable.saturating_add(lost.unplaceable);
    }

    /// Counts these elements as dropped, and refuses them to the closure walk.
    fn drop_elements(&mut self, host: &mut dyn Host, held: &Held<'_>, elements: Range<usize>) {
        let count = u64::try_from(elements.len()).unwrap_or(u64::MAX);
        self.dropped = self.dropped.saturating_add(count);
        self.pruned.insert(held.at);
        let nodes = held.tree.nodes.get(elements).unwrap_or_default();
        host.block_elements(held.at, &mut nodes.iter().map(|node| node.id));
    }

    /// Gives every kept element the slot that stands in for it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    pub(super) fn number(&mut self, host: &mut dyn Host) -> Result<(), Refusal> {
        for element in &self.elements {
            let placed = host
                .replace_object(element.at, element.source)
                .map_err(|why| {
                    Refusal::Assembly(format!(
                        "§14.7's structure element {}: {why}",
                        element.source.number
                    ))
                })?;
            self.placed.insert((element.at, element.source), placed);
        }
        Ok(())
    }
}
