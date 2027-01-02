//! §7.7.3.2's tree written so that it states another order of pages (ADR 11675).
//!
//! The longest run of the file's pages that stand in the wanted order already stays where it is, and
//! every other page is put behind its new neighbour, in the neighbour's node. So the nodes of a
//! producer's tree stay, and what an update holds is the pages that moved and the nodes they left
//! and joined, each with the nodes above it.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::{INHERITABLE, inheritance, state_defaults, supplies};
use crate::page::{MAX_TREE_DEPTH, MOST_PAGES, Pages};

/// The page wanted at one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wanted {
    /// Which page.
    pub(crate) page: Which,
    /// Table 31's `/Rotate`, where the page is to state another than it does.
    pub(crate) rotate: Option<u16>,
}

/// A page by what the tree has of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    /// Page `n` of the tree as it is, from 0.
    OfTheTree(usize),
    /// A page object the tree does not hold.
    New(ObjectId),
}

/// The objects that state the wanted order.
#[derive(Debug, Default)]
pub(crate) struct Arranged {
    /// The nodes and pages to write.
    pub(crate) objects: BTreeMap<ObjectId, Object>,
    /// The nodes left without a page and the pages no longer named.
    pub(crate) freed: Vec<ObjectId>,
}

/// One node of the tree.
struct Node {
    /// Its object, or `None` for one written inside its parent's `/Kids`.
    id: Option<ObjectId>,
    dict: Dictionary,
    kids: Vec<Kid>,
    parent: Option<usize>,
}

/// One entry of a `/Kids`.
enum Kid {
    /// A page, by its number in the tree.
    Page(usize),
    /// A node, and the entry that names it.
    Node(usize, Object),
    /// What names neither: it stays as it is, and stands for no page.
    Other(Object),
}

/// One page of the tree.
struct Leaf {
    /// What its node's `/Kids` states.
    entry: Object,
    /// The node.
    node: usize,
}

/// The tree read whole.
struct Tree {
    nodes: Vec<Node>,
    leaves: Vec<Leaf>,
    /// Whether every page has to be given its parent anew, the nodes that were there being gone.
    flat: bool,
}

impl Tree {
    /// The tree of `document`, or `None` where its nodes do not say what the reader makes of them: a
    /// count that is wrong, a node named twice, a depth past the reader's.
    fn read(document: &Document, root: ObjectId, pages: usize) -> Option<Self> {
        let mut tree = Self {
            nodes: Vec::new(),
            leaves: Vec::new(),
            flat: false,
        };
        let dict = document.value_of(root).as_dict().cloned()?;
        tree.descend(
            document,
            (Some(root), dict, None),
            &mut BTreeSet::from([document.place_of(root).0]),
            0,
        )?;
        (tree.leaves.len() == pages).then_some(tree)
    }

    /// Reads one node and all beneath it, and answers its place and how many pages it holds.
    fn descend(
        &mut self,
        document: &Document,
        (id, dict, parent): (Option<ObjectId>, Dictionary, Option<usize>),
        seen: &mut BTreeSet<ObjectId>,
        depth: usize,
    ) -> Option<(usize, usize)> {
        if depth > MAX_TREE_DEPTH {
            return None;
        }
        let here = self.nodes.len();
        let entries = document.get_key(&dict, "Kids");
        let count = document.integer_key(&dict, "Count");
        self.nodes.push(Node {
            id,
            dict,
            kids: Vec::new(),
            parent,
        });
        let mut kids = Vec::new();
        let mut held = 0_usize;
        // not a repair: a node without `/Kids` holds no page, and the count below is then wrong.
        for entry in entries.as_array().unwrap_or_default() {
            let value = document.resolve(entry);
            let Some(below) = value.as_dict() else {
                kids.push(Kid::Other(entry.clone()));
                continue;
            };
            let is_node = document.get_key(below, "Kids").as_array().is_some()
                || document
                    .get_key(below, "Type")
                    .as_name()
                    .is_some_and(|kind| kind.as_bytes() == b"Pages");
            if !is_node {
                if self.leaves.len() >= MOST_PAGES {
                    return None;
                }
                kids.push(Kid::Page(self.leaves.len()));
                self.leaves.push(Leaf {
                    entry: entry.clone(),
                    node: here,
                });
                held = held.saturating_add(1);
                continue;
            }
            let id = entry.as_reference();
            if let Some(id) = id
                && !seen.insert(document.place_of(id).0)
            {
                return None;
            }
            let (node, pages) = self.descend(
                document,
                (id, below.clone(), Some(here)),
                seen,
                depth.saturating_add(1),
            )?;
            kids.push(Kid::Node(node, entry.clone()));
            held = held.saturating_add(pages);
        }
        // not a repair: a tree that miscounts is not believed, and is written anew.
        if count.and_then(|count| usize::try_from(count).ok()) != Some(held) {
            return None;
        }
        if let Some(node) = self.nodes.get_mut(here) {
            node.kids = kids;
        }
        Some((here, held))
    }

    /// Every page the reader finds, directly under the root: what is written where the tree's own
    /// nodes cannot be kept.
    fn flat(document: &Document, root: ObjectId, pages: &Pages<'_>) -> Option<Self> {
        let dict = document.value_of(root).as_dict().cloned()?;
        let leaves: Vec<Leaf> = pages
            .every()
            .into_iter()
            .map(|page| {
                Some(Leaf {
                    entry: Object::Reference(page?.id?),
                    node: 0,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            nodes: vec![Node {
                id: Some(root),
                dict,
                kids: (0..leaves.len()).map(Kid::Page).collect(),
                parent: None,
            }],
            leaves,
            flat: true,
        })
    }

    /// The value a page under `node` takes for `key` from the nearest node that states one.
    fn inherited(&self, document: &Document, node: usize, key: &str) -> Option<Object> {
        let mut at = Some(node);
        while let Some(node) = at.and_then(|at| self.nodes.get(at)) {
            if supplies(document, &node.dict, key) {
                return node.dict.get(key).cloned();
            }
            at = node.parent;
        }
        None
    }
}

/// The largest set of places whose pages stand in the order the tree has them in already.
fn standing(wanted: &[Wanted]) -> BTreeSet<usize> {
    // Patience sorting: for each length, the smallest page a run of that length can end with, and
    // for each place the one before it in the best run it ends.
    let mut ends: Vec<(usize, usize)> = Vec::new();
    let mut before: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    for (place, wanted) in wanted.iter().enumerate() {
        let Which::OfTheTree(page) = wanted.page else {
            continue;
        };
        let length = ends.partition_point(|(end, _)| *end < page);
        let previous = length.checked_sub(1).and_then(|last| ends.get(last));
        before.insert(place, previous.map(|(_, place)| *place));
        if let Some(end) = ends.get_mut(length) {
            *end = (page, place);
        } else {
            ends.push((page, place));
        }
    }
    let mut run = BTreeSet::new();
    let mut at = ends.last().map(|(_, place)| *place);
    while let Some(place) = at {
        run.insert(place);
        at = before.get(&place).copied().flatten();
    }
    run
}

/// Where the pages of one rewriting go.
struct Plan {
    /// The pages that stay, by their number in the tree, each with the places that follow it.
    stays: BTreeMap<usize, (usize, Vec<usize>)>,
    /// The places before the first page that stays.
    first: Vec<usize>,
}

impl Plan {
    fn of(wanted: &[Wanted]) -> Self {
        let standing = standing(wanted);
        let mut plan = Self {
            stays: BTreeMap::new(),
            first: Vec::new(),
        };
        let mut last = None;
        for (place, one) in wanted.iter().enumerate() {
            match (one.page, standing.contains(&place)) {
                (Which::OfTheTree(page), true) => {
                    plan.stays.insert(page, (place, Vec::new()));
                    last = Some(page);
                }
                _ => match last.and_then(|last| plan.stays.get_mut(&last)) {
                    Some((_, follow)) => follow.push(place),
                    None => plan.first.push(place),
                },
            }
        }
        plan
    }
}

/// What [`arrange`] works with.
struct Arranging<'a> {
    document: &'a Document,
    tree: Tree,
    wanted: &'a [Wanted],
    /// A page or node as it is written so far.
    current: &'a dyn Fn(ObjectId) -> Option<Dictionary>,
    out: Arranged,
}

impl Arranging<'_> {
    /// The entry of `/Kids` for the page wanted at `place`, now under `node`, with its object written
    /// where that changes.
    fn placed(&mut self, place: usize, node: usize, moved: bool) -> Option<Object> {
        let wanted = self.wanted.get(place)?;
        let (entry, from) = match wanted.page {
            Which::OfTheTree(page) => {
                let leaf = self.tree.leaves.get(page)?;
                (leaf.entry.clone(), Some(leaf.node))
            }
            Which::New(id) => (Object::Reference(id), None),
        };
        let moved = moved || self.tree.flat;
        if !moved && wanted.rotate.is_none() {
            return Some(entry);
        }
        let mut dict = match entry.as_reference() {
            Some(id) => (self.current)(id)?,
            None => entry.as_dict().cloned()?,
        };
        if moved {
            let parent = self.tree.nodes.get(node)?.id?;
            let unstated = if let Some(from) = from.filter(|_| !self.tree.flat) {
                let mut unstated = Vec::new();
                for key in INHERITABLE {
                    if supplies(self.document, &dict, key) {
                        continue;
                    }
                    match self.tree.inherited(self.document, from, key) {
                        Some(value) => {
                            dict.insert(Name::new(key.as_bytes()), value);
                        }
                        None => unstated.push(key),
                    }
                }
                unstated
            } else {
                let inherits = inheritance(self.document, &dict);
                for (key, value) in inherits.taken {
                    dict.insert(Name::new(key.as_bytes()), value);
                }
                inherits.unstated
            };
            state_defaults(self.document, parent, &unstated, &mut dict);
            dict.insert(Name::new(&b"Parent"[..]), Object::Reference(parent));
        }
        if let Some(rotate) = wanted.rotate {
            dict.insert(
                Name::new(&b"Rotate"[..]),
                Object::Integer(i64::from(rotate)),
            );
        }
        Some(match entry.as_reference() {
            Some(id) => {
                let object = self.document.place_of(id).0;
                self.out.objects.insert(object, Object::Dictionary(dict));
                entry
            }
            None => Object::Dictionary(dict),
        })
    }

    /// Writes node `at` and those beneath it, and answers its entry and how many pages it holds.
    /// `None` where it holds none, or where a page cannot be put where it is wanted.
    fn write(&mut self, at: usize, plan: &mut Plan) -> Option<(Option<Object>, usize)> {
        let kids = std::mem::take(&mut self.tree.nodes.get_mut(at)?.kids);
        let was = kids.len();
        let mut entries = Vec::with_capacity(was);
        let mut held = 0_usize;
        let mut changed = self.tree.flat;
        for kid in kids {
            match kid {
                Kid::Other(entry) => entries.push(entry),
                Kid::Node(node, entry) => {
                    let (written, pages) = self.write(node, plan)?;
                    held = held.saturating_add(pages);
                    changed |= written.as_ref() != Some(&entry);
                    // A node whose pages have all gone goes with them.
                    if pages == 0 {
                        changed = true;
                        self.out.freed.extend(entry.as_reference());
                    } else {
                        entries.extend(written);
                    }
                }
                Kid::Page(page) => {
                    let Some((place, follow)) = plan.stays.remove(&page) else {
                        changed = true;
                        continue;
                    };
                    let first = std::mem::take(&mut plan.first);
                    changed |= !(first.is_empty() && follow.is_empty());
                    for place in &first {
                        entries.push(self.placed(*place, at, true)?);
                    }
                    let stated = self.tree.leaves.get(page)?.entry.clone();
                    let entry = self.placed(place, at, false)?;
                    changed |= entry != stated;
                    entries.push(entry);
                    for place in &follow {
                        entries.push(self.placed(*place, at, true)?);
                    }
                    held = held
                        .saturating_add(first.len())
                        .saturating_add(follow.len())
                        .saturating_add(1);
                }
            }
        }
        let node = self.tree.nodes.get(at)?;
        if node.parent.is_none() && !plan.first.is_empty() {
            // No page of the file is left, so nothing says which node the others belong in.
            let first = std::mem::take(&mut plan.first);
            held = held.saturating_add(first.len());
            changed = true;
            for place in &first {
                entries.push(self.placed(*place, at, true)?);
            }
        }
        let node = self.tree.nodes.get(at)?;
        // not a repair: no tree inside the reader's bound counts past `i64`.
        let count = i64::try_from(held).unwrap_or(i64::MAX);
        changed |= self.document.integer_key(&node.dict, "Count") != Some(count);
        let id = node.id;
        if !changed {
            return Some((
                Some(id.map_or_else(|| Object::Dictionary(node.dict.clone()), Object::Reference)),
                held,
            ));
        }
        let mut dict = node.dict.clone();
        dict.insert(Name::new(&b"Kids"[..]), Object::Array(entries.into()));
        dict.insert(Name::new(&b"Count"[..]), Object::Integer(count));
        let Some(id) = id else {
            return Some((Some(Object::Dictionary(dict)), held));
        };
        if held > 0 {
            let object = self.document.place_of(id).0;
            self.out.objects.insert(object, Object::Dictionary(dict));
        }
        Some((Some(Object::Reference(id)), held))
    }
}

/// The objects that make `document`'s tree state the pages `wanted`, in that order, or `None` where
/// the file has no tree to state them in.
///
/// `current` answers a page as the same update writes it so far. A page that gets another parent takes
/// with it what §7.7.3.4 gave it where it stood ([`inheritance`]).
pub(crate) fn arrange(
    document: &Document,
    wanted: &[Wanted],
    current: &dyn Fn(ObjectId) -> Option<Dictionary>,
) -> Option<Arranged> {
    // not a repair: a document without a tree of pages has no order to write, which the save says.
    let root = document.catalog().ok()?.get("Pages")?.as_reference()?;
    let pages = Pages::new(document);
    if pages.found_by_scanning().is_some() {
        return None;
    }
    let kept = Tree::read(document, root, pages.len());
    let trees = kept
        .into_iter()
        .chain(std::iter::once_with(|| Tree::flat(document, root, &pages)).flatten());
    for tree in trees {
        let whole: Vec<Option<ObjectId>> = tree
            .leaves
            .iter()
            .map(|leaf| leaf.entry.as_reference())
            .collect();
        let mut arranging = Arranging {
            document,
            tree,
            wanted,
            current,
            out: Arranged::default(),
        };
        let mut plan = Plan::of(wanted);
        if arranging.write(0, &mut plan).is_none() {
            continue;
        }
        let mut out = arranging.out;
        let named: BTreeSet<ObjectId> = wanted
            .iter()
            .filter_map(|one| match one.page {
                Which::OfTheTree(page) => whole.get(page).copied().flatten(),
                Which::New(id) => Some(id),
            })
            .map(|id| document.place_of(id).0)
            .collect();
        let gone: BTreeSet<ObjectId> = whole
            .into_iter()
            .flatten()
            .map(|id| document.place_of(id).0)
            .filter(|id| !named.contains(id))
            .collect();
        out.freed.extend(gone);
        return Some(out);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Wanted, Which, standing};

    fn wanted(pages: &[usize]) -> Vec<Wanted> {
        pages
            .iter()
            .map(|page| Wanted {
                page: Which::OfTheTree(*page),
                rotate: None,
            })
            .collect()
    }

    /// One page moved leaves every other where it is.
    #[test]
    fn one_page_moved_is_one_page_written() {
        let run = standing(&wanted(&[0, 4, 1, 2, 3, 5]));
        assert_eq!(run.into_iter().collect::<Vec<_>>(), [0, 2, 3, 4, 5]);
        assert_eq!(standing(&wanted(&[3, 2, 1, 0])).len(), 1);
        assert!(standing(&[]).is_empty());
    }
}
