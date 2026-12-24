//! The Data DOM a merge reads: the `datasets` packet's elements, the nodes the merge makes and
//! moves beside them, and which of them are bound (XFA 3.3 chapter 4).
//!
//! **Every lookup is by an index or by a cursor.** A merge asks for a data node once for each
//! form node it makes, so a lookup that looks at every node of a list makes a form's cost the
//! square of its data's. A group's children are found by name through a table built when the group
//! is first searched, the nodes made or moved under a group are kept by parent and name as they
//! come ([`Added`]), and the search for a free one starts where the last one ended (ADRs 8840 and
//! 9615). What these leave — a list walked for each of many askers — is counted, and
//! [`super::MAX_STEPS`] ends it.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::{Index, MAX_STEPS, OUTSIDE_THE_DATA, PARENT, TOO_MANY_STEPS};
use crate::config::{RecordRule, Records};
use crate::xml::Tree;

/// The kind of data node a container binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Wanted {
    /// A data group.
    Group,
    /// A data value.
    Value,
    /// Whichever of the two is there.
    Either,
}

impl Wanted {
    /// Whether a data group, or a data value where `group` is false, is of this kind.
    pub(super) const fn takes(self, group: bool) -> bool {
        match self {
            Self::Group => group,
            Self::Value => !group,
            Self::Either => true,
        }
    }

    /// Whether the node made where the data holds none is a data group.
    pub(super) const fn makes_a_group(self) -> bool {
        matches!(self, Self::Group)
    }
}

/// A group's children by name.
type ByName<'a> = HashMap<&'a str, Vec<usize>>;

/// The nodes appended to one data group's children: made there, or moved there by
/// re-normalisation.
#[derive(Default)]
struct Added {
    /// Every node made there, in the order made.
    made: Vec<DataNode>,
    /// Every node appended, by name, in the order appended.
    by_name: HashMap<String, Appended>,
}

/// The nodes of one name appended to one data group's children.
#[derive(Default)]
struct Appended {
    nodes: Vec<DataNode>,
    /// For each kind wanted, where the search for a free made node starts: every node before it
    /// is bound, of another kind, or no made one.
    cursors: HashMap<Wanted, usize>,
}

/// A node of the Data DOM, as the merge names it (ADR 7437).
///
/// The `datasets` packet's elements are not the whole Data DOM the merge binds: the data loader
/// makes a data value of each attribute (pages 126–127 and 202), and an explicit data reference
/// that matches nothing makes the node it names (page 199). Each form node's data is one of the
/// three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum DataNode {
    /// An element of the `datasets` packet, by its index in the packet's tree.
    Element(usize),
    /// A node the merge made for an explicit data reference, by its index in [`Data::created`].
    Created(usize),
    /// An attribute of an element, loaded as a data value whose `contentType` is `metadata`
    /// (page 202): the element's index and the attribute's position among its attributes.
    Attribute {
        /// The element whose start tag states it.
        element: usize,
        /// Its position among that element's attributes.
        at: usize,
    },
}

/// A data node the merge made where an explicit data reference matched nothing (page 199).
#[derive(Debug, Clone)]
pub(super) struct Created {
    /// The data group it was made under.
    pub(super) parent: DataNode,
    /// The name the reference's step gave it.
    pub(super) name: String,
    /// Whether it is a data group rather than a data value.
    pub(super) group: bool,
    /// Its position in its parent's [`Appended`] list of its name.
    position: usize,
}

/// What a data node gives the form node bound to it (page 180).
pub(super) enum Content {
    /// A data group, whose content is its children, which their own form nodes hold.
    Group,
    /// A data value's text.
    Text(String),
    /// A data value made with default properties (page 199), which does not fill the field.
    Unfilled,
}

/// The namespaces whose attributes page 134's document range excludes, besides the `xml` and
/// `xmlns` prefixes: the two XDP package namespaces, XML Schema's instance namespace (its `nil`
/// is read as the data value's null state instead) and the XFA data namespace (whose
/// `dataNode` the loader reads at load time).
const OUTSIDE_THE_DOCUMENT_RANGE: [&str; 4] = [
    "http://www.xfa.com/schema/xfa-package/",
    "http://www.xfa.org/schema/xfa-package/",
    "http://www.w3.org/2001/XMLSchema-instance",
    "http://www.xfa.org/schema/xfa-data/1.0/",
];

/// The data the merge reads: the `datasets` tree, its records, the nodes the merge made, and
/// which nodes are bound.
pub(super) struct Data<'a> {
    tree: &'a Tree,
    /// `xfa:data`.
    pub(super) root: usize,
    /// Every record, in document order, a record's number its position (pages 136 and 531).
    pub(super) records: Vec<usize>,
    /// The numbers of the records processed, in document order (page 530).
    pub(super) processed: Vec<usize>,
    /// How many levels below `xfa:data` the records are; global data is no deeper (page 176).
    record_depth: usize,
    /// The current record's number.
    number: usize,
    /// The current record (page 182); none where the data holds no record, whose values
    /// directly under `xfa:data` are still global data (page 176).
    pub(super) record: Option<usize>,
    /// Each global data value by name, in document order, built when a global field first
    /// seeks one.
    globals: Option<HashMap<&'a str, Vec<usize>>>,
    /// Each element's parent.
    pub(super) parents: Vec<Option<usize>>,
    /// Whether each element is a data group ([`element_is_group`]), read once: every binding
    /// asks it of every group above the node it binds, and an element's character data is
    /// looked through to answer it.
    groups: Vec<bool>,
    /// The packet's elements a binding by name or by reference has taken (page 200), by index.
    ///
    /// Kept apart from `consumed_other`, the one set every kind of node would fit, because the
    /// elements are nearly every node a merge binds and a flag by index is what each name match
    /// reads: one set of all three doubled the merge alone on the largest form `doc/todo/78`
    /// section 1 holds (ADR 7437).
    consumed: Vec<bool>,
    /// The made nodes and attributes a binding has taken.
    consumed_other: HashSet<DataNode>,
    /// Every node `consumed` has marked, in the order taken, so that a trial instance's bindings
    /// can be counted and taken back.
    pub(super) taken: Vec<DataNode>,
    /// How many times bindings have been let go: a cursor moved before the last time may stand
    /// past a node that is free again.
    pub(super) given_back: usize,
    /// The nodes explicit data references (page 199) and re-normalisation (page 210) made, in the
    /// order made.
    pub(super) created: Vec<Created>,
    /// How many times a node was made or forgotten.
    pub(super) made_ever: usize,
    /// [`Self::made_ever`] when a node of each name was last made or forgotten.
    made_names: HashMap<String, usize>,
    /// The packet's elements re-normalisation moved, each with its new parent (pages 206–209).
    pub(super) moved: HashMap<usize, DataNode>,
    /// Every node appended to a data group's children, made or moved there, with that group, in
    /// the order appended: what the Data DOM's order is after the packet's own (pages 207–210).
    pub(super) appends: Vec<(DataNode, DataNode)>,
    /// The nodes of `appends` by the group they were appended to.
    added: HashMap<DataNode, Added>,
    /// The elements in `added`, each with the group: one moved back to a group it was moved to
    /// before keeps its first place there.
    arrived: HashSet<(DataNode, usize)>,
    /// Each data group's children by name, built when a group is first searched.
    by_name: RefCell<HashMap<usize, Rc<ByName<'a>>>>,
    /// The loaded attributes of each data group's data values by name, in document order,
    /// built when page 202's step 3 first searches the group. Step 3 searches each unbound
    /// field's scopes, and a form leaves thousands unbound: walking every value's attributes for
    /// each made it the larger part of the merge on the largest form `doc/todo/78` section 1
    /// holds (ADR 7437).
    by_attribute: HashMap<usize, HashMap<&'a str, Vec<DataNode>>>,
    /// Where the search for a free child of a group's `by_name` list, by name and kind, starts:
    /// every entry before it is bound or of the other kind. A binding only ever takes, so a
    /// cursor only advances until [`Self::give_back`] frees a node of the packet, which clears
    /// them all. Without it each instance of a repeatable container skipped every record the
    /// instances before it had bound, and a list of `N` same-named records cost `N²/2` steps
    /// (review 2318's X01; ADR 8840).
    cursors: HashMap<(usize, &'a str, Wanted), usize>,
    /// [`Self::cursors`] for `by_attribute`'s lists.
    attribute_cursors: HashMap<(usize, &'a str), usize>,
    /// Under `matchTemplate`, each Form DOM parent with the data nodes bound under it: page 200
    /// excludes a bound data node only from the nodes of the same parent subform.
    pub(super) shared: HashSet<(usize, DataNode)>,
    /// The steps taken over the data, which [`MAX_STEPS`] bounds.
    steps: Cell<usize>,
}

impl<'a> Data<'a> {
    /// The data under `root`, `xfa:data`, for a merge; none where `xfa:data` holds no element,
    /// a merge that uses no data (page 172). Data with no record is still data: page 176's
    /// global data is any data value inside no record and no lower than one, which a value
    /// directly under `xfa:data` is whether or not a record stands beside it.
    pub(super) fn new(tree: &'a Tree, root: usize, stated: &Records) -> Option<Self> {
        if tree.get(root)?.children.is_empty() {
            return None;
        }
        let (records, record_depth) = find_records(tree, root, &stated.rule);
        let record = records.first().copied();
        let processed = (0..records.len())
            .filter(|&number| stated.processes(number))
            .collect();
        Some(Self {
            tree,
            root,
            records,
            processed,
            record_depth,
            number: 0,
            record,
            globals: None,
            parents: tree.parents(),
            groups: (0..tree.elements.len())
                .map(|at| element_is_group(tree, at))
                .collect(),
            consumed: vec![false; tree.elements.len()],
            consumed_other: HashSet::new(),
            taken: Vec::new(),
            given_back: 0,
            created: Vec::new(),
            made_ever: 0,
            made_names: HashMap::new(),
            moved: HashMap::new(),
            appends: Vec::new(),
            added: HashMap::new(),
            arrived: HashSet::new(),
            by_name: RefCell::new(HashMap::new()),
            by_attribute: HashMap::new(),
            cursors: HashMap::new(),
            attribute_cursors: HashMap::new(),
            shared: HashSet::new(),
            steps: Cell::new(0),
        })
    }

    /// Counts `steps` more taken over the data.
    pub(super) fn look(&self, steps: usize) {
        self.steps.set(self.steps.get().saturating_add(steps));
        #[cfg(test)]
        INSPECTED.with(|count| count.set(count.get().saturating_add(steps)));
    }

    /// Whether the merge has taken more steps than [`MAX_STEPS`].
    pub(super) fn out_of_steps(&self) -> bool {
        self.steps.get() > MAX_STEPS
    }

    /// Whether `node` is a data group rather than a data value. An attribute is always a value.
    pub(super) fn is_group(&self, node: DataNode) -> bool {
        match node {
            DataNode::Element(at) => self.element_is_group(at),
            DataNode::Created(at) => self.created.get(at).is_some_and(|c| c.group),
            DataNode::Attribute { .. } => false,
        }
    }

    /// Whether the element at `at` is a data group; no index outside the tree is.
    fn element_is_group(&self, at: usize) -> bool {
        self.groups.get(at).is_some_and(|&group| group)
    }

    /// The node's name: an element's local name, a created node's step, an attribute's local
    /// name.
    pub(super) fn name(&self, node: DataNode) -> Option<&str> {
        match node {
            DataNode::Element(at) => self.tree.get(at).map(|e| e.local.as_str()),
            DataNode::Created(at) => self.created.get(at).map(|c| c.name.as_str()),
            DataNode::Attribute { element, at } => self
                .tree
                .get(element)?
                .attributes
                .get(at)
                .map(|(name, _)| name.as_str()),
        }
    }

    /// What `node` gives the form node bound to it.
    pub(super) fn content(&self, node: DataNode) -> Content {
        if self.is_group(node) {
            return Content::Group;
        }
        match node {
            DataNode::Element(at) => self
                .tree
                .get(at)
                .map_or(Content::Unfilled, |e| Content::Text(e.text.clone())),
            DataNode::Created(_) => Content::Unfilled,
            DataNode::Attribute { element, at } => self
                .tree
                .get(element)
                .and_then(|e| e.attributes.get(at))
                .map_or(Content::Unfilled, |(_, value)| Content::Text(value.clone())),
        }
    }

    /// The child data groups and data values of `node`, in Data DOM order: its elements, then
    /// the nodes the merge made under it. Its attributes are not among them: every step before
    /// page 202's ignores them (page 181).
    pub(super) fn children(&self, node: DataNode) -> Vec<DataNode> {
        let mut children: Vec<DataNode> = match node {
            DataNode::Element(at) => self
                .tree
                .get(at)
                .map_or_default(|e| e.children.iter().copied().map(DataNode::Element).collect()),
            DataNode::Created(_) | DataNode::Attribute { .. } => Vec::new(),
        };
        children.extend(
            self.added
                .get(&node)
                .into_iter()
                .flat_map(|added| &added.made),
        );
        self.look(children.len());
        children
    }

    /// The attributes of the element at `element` that the data loader makes data values of:
    /// every one but those page 134's document range excludes — a namespace declaration, an
    /// `xml:` attribute, and an attribute of a namespace [`OUTSIDE_THE_DOCUMENT_RANGE`] names.
    /// An unprefixed attribute is in no namespace (Namespaces in XML 1.0 section 6.2), so only
    /// a prefixed one is looked up; one whose prefix nothing declares names no namespace the
    /// range could be decided by, and is not loaded.
    fn attributes(&self, element: usize) -> impl Iterator<Item = DataNode> + '_ {
        let count = self.tree.get(element).map_or(0, |e| e.attributes.len());
        (0..count).filter_map(move |at| {
            let node = DataNode::Attribute { element, at };
            let loaded = match self.tree.attribute_prefix(element, at) {
                None => self.name(node) != Some("xmlns"),
                Some("xml" | "xmlns") => false,
                Some(_) => self
                    .tree
                    .attribute_namespace(element, at)
                    .is_some_and(|name| !OUTSIDE_THE_DOCUMENT_RANGE.contains(&name)),
            };
            loaded.then_some(node)
        })
    }

    /// The first loaded attribute named `name` of a data value that is a child of `group`, not
    /// yet consumed: what page 202's step 3 binds. A made group holds no element, so no
    /// attribute.
    pub(super) fn free_attribute(&mut self, group: DataNode, name: &str) -> Option<DataNode> {
        let DataNode::Element(group) = group else {
            return None;
        };
        if !self.by_attribute.contains_key(&group) {
            let tree = self.tree;
            let mut map: HashMap<&'a str, Vec<DataNode>> = HashMap::new();
            let values = tree.get(group).map_or_default(|g| g.children.as_slice());
            for &value in values.iter().filter(|&&v| !self.element_is_group(v)) {
                for attribute in self.attributes(value) {
                    let DataNode::Attribute { element, at } = attribute else {
                        continue;
                    };
                    if let Some((named, _)) = tree.get(element).and_then(|e| e.attributes.get(at)) {
                        map.entry(named.as_str()).or_default().push(attribute);
                    }
                }
            }
            self.by_attribute.insert(group, map);
        }
        let (&key, named) = self.by_attribute.get(&group)?.get_key_value(name)?;
        let cursor = self.attribute_cursors.entry((group, key)).or_insert(0);
        let free = named
            .get(*cursor..)?
            .iter()
            .position(|attribute| !self.consumed_other.contains(attribute));
        let looked = free.map_or_else(
            || named.len().saturating_sub(*cursor),
            |free| free.saturating_add(1),
        );
        *cursor = free.map_or(named.len(), |free| cursor.saturating_add(free));
        let found = named.get(*cursor).copied();
        self.look(looked);
        found
    }

    /// The first child of `group` named `name` and of the kind wanted, not yet consumed.
    ///
    /// The search starts at the group's cursor for the name and kind, so the instances of a
    /// repeatable container together inspect each same-named child once (ADR 8840), the packet's
    /// and the made ones alike.
    pub(super) fn unconsumed(
        &mut self,
        group: DataNode,
        name: &str,
        wanted: Wanted,
    ) -> Option<DataNode> {
        let mut looked = 1_usize;
        let mut found = None;
        if let DataNode::Element(group) = group
            && let Some((&key, named)) = self.by_name_of(group).get_key_value(name)
        {
            let cursor = self.cursors.entry((group, key, wanted)).or_insert(0);
            while let Some(&child) = named.get(*cursor) {
                looked = looked.saturating_add(1);
                // not a repair: an index outside the data tree names no node, so it is never
                //   free to bind.
                if !self.consumed.get(child).copied().unwrap_or(true)
                    && wanted.takes(self.groups.get(child).is_some_and(|&group| group))
                {
                    found = Some(DataNode::Element(child));
                    break;
                }
                *cursor = cursor.saturating_add(1);
            }
        }
        if found.is_none()
            && let Some(added) = self.added.get_mut(&group)
            && let Some(named) = added.by_name.get_mut(name)
        {
            let cursor = named.cursors.entry(wanted).or_insert(0);
            while let Some(&child) = named.nodes.get(*cursor) {
                looked = looked.saturating_add(1);
                if let DataNode::Created(at) = child
                    && !self.consumed_other.contains(&child)
                    && self.created.get(at).is_some_and(|c| wanted.takes(c.group))
                {
                    found = Some(child);
                    break;
                }
                *cursor = cursor.saturating_add(1);
            }
        }
        self.look(looked);
        found
    }

    /// The children of the packet's element `group` by name, built when the group is first
    /// searched.
    fn by_name_of(&self, group: usize) -> Rc<ByName<'a>> {
        let tree = self.tree;
        let mut tables = self.by_name.borrow_mut();
        let table = tables.entry(group).or_insert_with(|| {
            let mut map: ByName<'a> = HashMap::new();
            if let Some(element) = tree.get(group) {
                for &child in &element.children {
                    if let Some(c) = tree.get(child) {
                        map.entry(c.local.as_str()).or_default().push(child);
                    }
                }
            }
            Rc::new(map)
        });
        Rc::clone(table)
    }

    /// The nodes named `name` that the merge appended to `group`'s children and that are there
    /// `now`, in the order appended: those it made, and with `now` those it moved there and has
    /// not moved on. Without `now` the binding steps' view of the Data DOM is asked for, which
    /// re-normalisation comes after (page 203).
    fn added_as<'s>(
        &'s self,
        group: DataNode,
        name: &str,
        now: bool,
    ) -> impl Iterator<Item = DataNode> + use<'s, 'a> {
        self.added
            .get(&group)
            .and_then(|added| added.by_name.get(name))
            .into_iter()
            .flat_map(|named| named.nodes.iter().copied())
            .filter(move |&child| {
                self.look(1);
                match child {
                    DataNode::Element(at) => now && self.moved.get(&at) == Some(&group),
                    DataNode::Created(_) | DataNode::Attribute { .. } => true,
                }
            })
    }

    /// Under `matchTemplate`, the first child of `group` named `name`, of the kind wanted, that
    /// no node under the Form DOM parent `parent` binds (page 200). A linear search: only a
    /// field or an exclusion group binds through it, and those do not repeat (pages 337–338).
    pub(super) fn free_under_parent(
        &self,
        parent: usize,
        group: DataNode,
        name: &str,
        wanted: Wanted,
    ) -> Option<DataNode> {
        self.children_as(group, name, false).find(|&child| {
            wanted.takes(self.is_group(child)) && !self.shared.contains(&(parent, child))
        })
    }

    /// Whether `group` has a child named `name` of the kind wanted, bound or not.
    pub(super) fn any_named(&self, group: DataNode, name: &str, wanted: Wanted) -> bool {
        self.children_as(group, name, false)
            .any(|child| wanted.takes(self.is_group(child)))
    }

    /// The children of `node` named `name`, in Data DOM order: the packet's, then those the merge
    /// appended, `now` as [`Self::added_as`] takes it.
    fn children_as<'s>(
        &'s self,
        node: DataNode,
        name: &'s str,
        now: bool,
    ) -> impl Iterator<Item = DataNode> + 's {
        let table = match node {
            DataNode::Element(element) => Some(self.by_name_of(element)),
            DataNode::Created(_) | DataNode::Attribute { .. } => None,
        };
        (0..)
            .map_while(move |at| {
                let &child = table.as_ref()?.get(name)?.get(at)?;
                Some(child)
            })
            .filter(move |child| {
                self.look(1);
                !(now && self.moved.contains_key(child))
            })
            .map(DataNode::Element)
            .chain(self.added_as(node, name, now))
    }

    pub(super) fn consume(&mut self, node: DataNode) {
        let newly = match node {
            DataNode::Element(at) => self
                .consumed
                .get_mut(at)
                .is_some_and(|flag| !std::mem::replace(flag, true)),
            DataNode::Created(_) | DataNode::Attribute { .. } => self.consumed_other.insert(node),
        };
        if newly {
            self.taken.push(node);
        }
    }

    /// Frees every node taken after the first `kept`, and forgets every node made after the
    /// first `created`.
    pub(super) fn give_back(&mut self, kept: usize, created: usize) {
        let mut freed_from_the_packet = false;
        let mut freed = false;
        for node in self.taken.drain(kept..) {
            freed = true;
            match node {
                DataNode::Element(at) => {
                    if let Some(flag) = self.consumed.get_mut(at) {
                        *flag = false;
                    }
                    freed_from_the_packet = true;
                }
                DataNode::Attribute { .. } => {
                    self.consumed_other.remove(&node);
                    freed_from_the_packet = true;
                }
                DataNode::Created(at) => {
                    self.consumed_other.remove(&node);
                    // The made nodes' cursors go back to the first freed.
                    if let Some(c) = self.created.get(at)
                        && let Some(added) = self.added.get_mut(&c.parent)
                        && let Some(named) = added.by_name.get_mut(&c.name)
                    {
                        for cursor in named.cursors.values_mut() {
                            *cursor = c.position.min(*cursor);
                        }
                    }
                }
            }
        }
        // A cursor stands past bound entries only, and a freed one may be behind it.
        if freed_from_the_packet {
            self.cursors.clear();
            self.attribute_cursors.clear();
        }
        if freed {
            self.given_back = self.given_back.saturating_add(1);
        }
        self.forget_made(created);
    }

    pub(super) fn is_consumed(&self, node: DataNode) -> bool {
        match node {
            // not a repair: an index outside the data tree names no node, so it counts as taken.
            DataNode::Element(at) => self.consumed.get(at).copied().unwrap_or(true),
            DataNode::Created(_) | DataNode::Attribute { .. } => {
                self.consumed_other.contains(&node)
            }
        }
    }

    /// Makes the record numbered `number` the current one, for a new Form DOM (page 243): the
    /// bindings the last Form DOM held are let go, and the nodes the merge made stay, being the
    /// Data DOM's.
    pub(super) fn enter(&mut self, number: usize) {
        if let Some(&record) = self.records.get(number) {
            self.number = number;
            self.record = Some(record);
        }
        let made = self.created.len();
        self.give_back(0, made);
    }

    /// The record `offset` records after the current one, before it where negative: what
    /// `$record[n]` names (page 247).
    pub(super) fn adjacent(&self, offset: isize) -> Option<usize> {
        let number = self.number.checked_add_signed(offset)?;
        self.records.get(number).copied()
    }

    /// A global field's data value (pages 176 and 246–247): a data value of its name inside no
    /// record and no deeper than a record, found as though the Data DOM were flat. Where there
    /// are several, they are siblings, and the one whose index is the current record's number
    /// binds, none where the list is shorter. A global data value's attributes bind nothing
    /// (page 247), so none is sought. Data holding no record is merged in one pass numbered 0,
    /// so the first of several binds there: a reading, the standard numbering no pass without a
    /// record.
    pub(super) fn global(&mut self, name: &str) -> Option<DataNode> {
        if self.globals.is_none() {
            self.globals = Some(global_values(self.tree, self.root, self.record_depth));
        }
        let named = self.globals.as_ref()?.get(name)?;
        let at = match named.as_slice() {
            [only] => *only,
            several => *several.get(self.number)?,
        };
        Some(DataNode::Element(at))
    }

    /// The nodes under `node` named `name`, in Data DOM order: its attributes first where
    /// `with_attributes` (page 181), then its children, `now` as [`Self::added_as`] takes it.
    fn under<'s>(
        &'s self,
        node: DataNode,
        name: &'s str,
        with_attributes: bool,
        now: bool,
    ) -> impl Iterator<Item = DataNode> + 's {
        let attributes = match node {
            DataNode::Element(element) if with_attributes => Some(element),
            _ => None,
        };
        attributes
            .into_iter()
            .flat_map(|element| self.attributes(element))
            .filter(move |&attribute| {
                self.look(1);
                self.name(attribute) == Some(name)
            })
            .chain(self.children_as(node, name, now))
    }

    /// The child of `node` named `name` with `index` others of the name before it, as the binding
    /// steps see the Data DOM.
    pub(super) fn nth(&self, node: DataNode, name: &str, index: usize) -> Option<DataNode> {
        self.look(1);
        self.children_as(node, name, false).nth(index)
    }

    /// How many children named `name` the node has, as the binding steps see the Data DOM.
    pub(super) fn count(&self, node: DataNode, name: &str) -> usize {
        self.children_as(node, name, false).count()
    }

    /// The nodes `steps` name from `start` (pages 177 and 199–200). A `[*]` names every match.
    /// The last step names an attribute as well as a data group or value: an attribute is a data
    /// value of the Data DOM, ahead of the element's children in document order (page 181), and
    /// page 202 has explicit references bind attributes. An earlier step names no attribute,
    /// which holds no node. `now` is [`Self::added_as`]'s.
    pub(super) fn follow(
        &self,
        start: DataNode,
        steps: &[(Cow<'_, str>, Index)],
        now: bool,
    ) -> Result<Vec<DataNode>, &'static str> {
        let mut at = vec![start];
        for (step, (name, index)) in steps.iter().enumerate() {
            let (name, index) = (name.as_ref(), *index);
            let last = step.saturating_add(1) == steps.len();
            let mut next = Vec::new();
            // `[*]` before a climb names siblings with one parent, named once.
            let mut climbed = HashSet::new();
            for &node in &at {
                self.look(1);
                if self.out_of_steps() {
                    return Err(TOO_MANY_STEPS);
                }
                if name == PARENT {
                    let up = self.climb(node)?;
                    if climbed.insert(up) {
                        next.push(up);
                    }
                    continue;
                }
                let mut named = self.under(node, name, last, now);
                match index {
                    Index::Every => next.extend(named),
                    Index::At(index) => next.extend(named.nth(index)),
                    Index::First => next.extend(named.next()),
                }
            }
            at = next;
        }
        Ok(at)
    }

    /// The node whose children an unqualified SOM expression's first term `name` is searched
    /// among, from the data group `scope`, by XFA 3.3 page 114's order: "1. Children of the
    /// container 2. The container and siblings of the container 3. The parent of the container
    /// and siblings of the parent", and so on "recursively up to the root". Each step of that
    /// order is the children of one more ancestor, so the answer is the nearest of `scope` and
    /// its ancestors with a child so named, the root `xfa:data` the last asked: the data this
    /// merge reads ends there. The first level that holds a match is the one taken, whatever
    /// the later terms find under it: the reference "fails if it finds a match for the first
    /// term in the expression but fails to find a match for some subsequent term". Where no
    /// level holds one, `scope` is answered, under which nothing is named, so page 199 makes the
    /// node there, where a reference relative to its container puts it.
    ///
    /// The term counts an attribute where it is the expression's only one, as a reference's last
    /// step does (pages 181 and 202).
    pub(super) fn unqualified_start(
        &self,
        scope: DataNode,
        name: &str,
        with_attributes: bool,
    ) -> DataNode {
        let mut at = Some(scope);
        while let Some(node) = at {
            if self
                .under(node, name, with_attributes, false)
                .next()
                .is_some()
            {
                return node;
            }
            if node == DataNode::Element(self.root) {
                break;
            }
            at = self.parent_of(node);
        }
        scope
    }

    /// The node `parent` names from `node`: "back up the tree one level" (page 103). The root
    /// `xfa:data`'s parent is `xfa:datasets`, outside the data this merge reads.
    pub(super) fn climb(&self, node: DataNode) -> Result<DataNode, &'static str> {
        if node == DataNode::Element(self.root) {
            return Err(OUTSIDE_THE_DATA);
        }
        self.parent_of(node).ok_or(OUTSIDE_THE_DATA)
    }

    /// Makes a data node under `parent`, after its other children (pages 199 and 210), with
    /// default properties.
    pub(super) fn create(&mut self, parent: DataNode, name: &str, group: bool) -> DataNode {
        let node = DataNode::Created(self.created.len());
        let added = self.added.entry(parent).or_default();
        added.made.push(node);
        let position = append(added, name, node);
        self.created.push(Created {
            parent,
            name: name.to_owned(),
            group,
            position,
        });
        self.appends.push((node, parent));
        self.note_made(name);
        node
    }

    /// Notes that a node named `name` was made or forgotten, for [`Self::made_since`].
    fn note_made(&mut self, name: &str) {
        self.made_ever = self.made_ever.saturating_add(1);
        if let Some(last) = self.made_names.get_mut(name) {
            *last = self.made_ever;
        } else {
            self.made_names.insert(name.to_owned(), self.made_ever);
        }
    }

    /// Whether a node of one of `names` was made or forgotten after [`Self::made_ever`] was
    /// `then`: only such a node changes what a reference of those steps names.
    pub(super) fn made_since<'n>(
        &self,
        then: usize,
        mut names: impl Iterator<Item = &'n str>,
    ) -> bool {
        self.made_ever > then
            && names.any(|name| self.made_names.get(name).is_some_and(|&last| last > then))
    }

    /// Forgets every node made after the first `kept`, none of which a binding holds. They are
    /// the last appended: re-normalisation, which moves nodes too, comes after the steps that
    /// take what they made back.
    pub(super) fn forget_made(&mut self, kept: usize) {
        while self.created.len() > kept {
            let Some(c) = self.created.pop() else {
                return;
            };
            let node = DataNode::Created(self.created.len());
            self.appends.pop_if(|(appended, _)| *appended == node);
            if let Some(added) = self.added.get_mut(&c.parent) {
                added.made.pop_if(|made| *made == node);
                if let Some(named) = added.by_name.get_mut(&c.name) {
                    named.nodes.pop_if(|made| *made == node);
                    for cursor in named.cursors.values_mut() {
                        *cursor = named.nodes.len().min(*cursor);
                    }
                }
            }
            self.note_made(&c.name);
        }
    }

    /// The data group `node` is a child of in the Data DOM as it now stands: an element's
    /// parent in the packet unless re-normalisation moved it, a made node's own, an attribute's
    /// element.
    pub(super) fn parent_of(&self, node: DataNode) -> Option<DataNode> {
        match node {
            DataNode::Element(at) => self.moved.get(&at).copied().or_else(|| {
                self.parents
                    .get(at)
                    .copied()
                    .flatten()
                    .map(DataNode::Element)
            }),
            DataNode::Created(at) => self.created.get(at).map(|c| c.parent),
            DataNode::Attribute { element, .. } => Some(DataNode::Element(element)),
        }
    }

    /// Moves the packet's element `at` to the end of `parent`'s children (pages 206–209).
    pub(super) fn relocate(&mut self, at: usize, parent: DataNode) {
        self.moved.insert(at, parent);
        if self.arrived.insert((parent, at))
            && let Some(element) = self.tree.get(at)
        {
            let added = self.added.entry(parent).or_default();
            append(added, &element.local, DataNode::Element(at));
        }
        self.appends.push((DataNode::Element(at), parent));
    }
}

/// Puts `node` last among the nodes named `name` of `added`, answering its position there.
fn append(added: &mut Added, name: &str, node: DataNode) -> usize {
    if !added.by_name.contains_key(name) {
        added.by_name.insert(name.to_owned(), Appended::default());
    }
    added.by_name.get_mut(name).map_or(0, |named| {
        named.nodes.push(node);
        named.nodes.len().saturating_sub(1)
    })
}

/// The elements under `root` no more than `max_depth` levels below it, `root` at level 0, each
/// with its level, in document order. The walk keeps its own stack: a data tree's depth is
/// bounded by `xml::MAX_DEPTH`, and the call stack is not where that bound should be spent.
fn descendants(tree: &Tree, root: usize, max_depth: usize) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut pending = vec![(root, 0_usize)];
    while let Some((at, depth)) = pending.pop() {
        found.push((at, depth));
        if depth < max_depth
            && let Some(element) = tree.get(at)
        {
            pending.extend(
                element
                    .children
                    .iter()
                    .rev()
                    .map(|&child| (child, depth.saturating_add(1))),
            );
        }
    }
    found
}

/// The global data values under `root`, `xfa:data`, by name in document order, the records
/// standing `record_depth` levels below it. Page 176: "Global data is any data value that is not
/// inside any record but that is at least as high in the hierarchy as a record." A data value no
/// deeper than a record is inside none, a record's own content being deeper; a data group is no
/// data value. The one reading the merge and the static half (`Datasets`) both take.
pub(crate) fn global_values(
    tree: &Tree,
    root: usize,
    record_depth: usize,
) -> HashMap<&str, Vec<usize>> {
    let mut globals: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, depth) in descendants(tree, root, record_depth) {
        if depth > 0
            && !element_is_group(tree, at)
            && let Some(element) = tree.get(at)
        {
            globals.entry(element.local.as_str()).or_default().push(at);
        }
    }
    globals
}

/// The records of the data under `root`, `xfa:data` and the start node, in document order, and
/// how many levels below it they stand (pages 136 and 531–532). Only data groups are records: a
/// data value of the right name or level is not one (page 532).
pub(crate) fn find_records(tree: &Tree, root: usize, rule: &RecordRule) -> (Vec<usize>, usize) {
    match rule {
        // Page 136: the first, outermost data group in the document range.
        RecordRule::First => {
            let first = tree.get(root).and_then(|element| {
                element
                    .children
                    .iter()
                    .copied()
                    .find(|&child| element_is_group(tree, child))
            });
            (first.into_iter().collect(), 1)
        }
        // Page 531: every data group at the level, the start node being level 0.
        RecordRule::Level(level) => {
            // not a repair: a level past `usize` is a depth no tree reaches, so it holds no
            //   record, as page 531's level past the data's depth does.
            let level = usize::try_from(*level).unwrap_or(usize::MAX);
            let records = descendants(tree, root, level)
                .into_iter()
                .filter(|&(at, depth)| depth == level && element_is_group(tree, at))
                .map(|(at, _)| at)
                .collect();
            (records, level)
        }
        // Pages 531–532: the first data group beneath the start node with the local name, in
        // document order, then every data group of that name at its depth.
        RecordRule::Named(name) => {
            let named: Vec<(usize, usize)> = descendants(tree, root, usize::MAX)
                .into_iter()
                .filter(|&(at, depth)| {
                    depth > 0
                        && element_is_group(tree, at)
                        && tree.get(at).is_some_and(|e| e.local == *name)
                })
                .collect();
            let Some(&(_, level)) = named.first() else {
                return (Vec::new(), 0);
            };
            let records = named
                .into_iter()
                .filter(|&(_, depth)| depth == level)
                .map(|(at, _)| at)
                .collect();
            (records, level)
        }
    }
}

/// Whether a data element loads as a data group rather than a data value: an element holding
/// elements and no character data, unless `xfa:dataNode` says otherwise (chapter 4 pages 137–
/// 138 and 150). An empty element and one with mixed content are data values.
pub(crate) fn element_is_group(tree: &Tree, at: usize) -> bool {
    let Some(element) = tree.get(at) else {
        return false;
    };
    match element.attribute("dataNode") {
        Some("dataGroup") => true,
        Some("dataValue") => false,
        _ => !element.children.is_empty() && element.text.trim().is_empty(),
    }
}

#[cfg(test)]
thread_local! {
    /// How many steps over its data the merge on this thread has taken: the instrument the tests
    /// of its growth count with (ADR 7885).
    pub(super) static INSPECTED: Cell<usize> = const { Cell::new(0) };
}
