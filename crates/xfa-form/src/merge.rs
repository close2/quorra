//! XFA 3.3's merge: the template's containers made into the Form DOM from the data, the first
//! slice of the dynamic half (`doc/todo/78` section 4, ADR 3917).
//!
//! The processing model puts the merge before everything a page shows: chapter 4's data binding
//! (pages 171–213) and chapter 9's data binding for dynamic forms (pages 333–370) build the Form
//! DOM, and only then do the `initialize` events, the Form DOM's `ready` and the layout run
//! (pages 181 and 388). This module is the merge in `consumeData` mode, the default page 172
//! gives `mergeMode` (its other value is refused, below):
//!
//! - **instances by `occur`** (pages 337 and 339–345): an empty merge makes `initial` of each
//!   repeatable container; a merge with data makes `min`, then one more for each further match
//!   while fewer than `max` are made, each instance bound and its contents merged before the
//!   next is sought;
//! - **greedy matching** (pages 346–349): past the minimum an instance is made for its contents'
//!   matches too — the container's own name matching nothing, a field inside it matching data by
//!   an ancestor match, or a transparent container's contents matching in its parent's place —
//!   and kept only where something inside it bound data no other node holds. A global's data
//!   (page 348) and an explicit reference's already bound node (page 349) drag nothing in, and a
//!   container whose own explicit reference finds nothing unbound is not made at all (page 349);
//! - **a container bound by name** (pages 181–185): a subform to a data group and a field to a
//!   data value of its name, same-named ones paired in document order, a data node bound once
//!   (page 200); the direct match first, then the ancestor match, then the sibling match, nearer
//!   scopes before farther within each (pages 185–187);
//! - **transparent containers** (pages 193–194): a nameless subform or field without a data
//!   reference, a subform stating `scope="none"`, an area — copied into the Form DOM and bound to
//!   nothing, their contents binding in their parent's place;
//! - **`bind`'s four values** (pages 176 and 199–200, page 349 for dynamic forms): `once`,
//!   `none`, `global` (a data value outside the record, which several fields may share) and
//!   `dataRef` (a SOM expression naming the data, which may name a node already bound);
//! - **a `subformSet`'s relation** (pages 349–353): `ordered` as a nameless subform, `choice` the
//!   member whose data comes first, `unordered` the members that match data first, in data
//!   order;
//! - **a field's default** (page 182): a field the data does not fill — unbound, or every field of
//!   an empty merge — takes the content of its template `value` (ADR 4412).
//!
//! **The merge runs no script, at any level.** `presence` is the template's: page 68 says it
//! leaves data binding alone, and an `initialize` script that would change it runs after
//! the merge (page 388) and only at a script level that runs scripts — `off`, the default, runs
//! none (`doc/todo/78` section 5). [`FormDom::unrun_initializers`] counts the instances whose
//! template states an `initialize` event, which is what a window says did not run.
//!
//! What a later slice owes, by name, is in `doc/todo/78` section 4a; where a template reaches
//! one of those constructions the merge records it in [`FormDom::declined`] rather than
//! guessing.
//!
//! **What the form states outside its containers** ([`MergeOptions`]) is read too. Page 172 has
//! the root subform's `mergeMode` choose the algorithm, `consumeData` by default; page 847 lists
//! `matchTemplate` as its one other value, and page 991 has the attribute ignored on any other
//! subform. `matchTemplate` changes every automatic binding of the form — only direct matches
//! (page 175), a data node made where none matches directly (page 185), a data node bound again
//! under a different parent subform (page 200), reach through relational data by a data
//! description (pages 199 and 988) — so no node a `consumeData` walk would bind can stand for it,
//! and the merge refuses the form by name ([`MergeError::MergeMode`]) rather than build one
//! (ADR 7181). The config packet's extended mapping rules this program does not carry out (pages
//! 508–509, [`crate::config::Config::unfollowed`]) — a record element, a start node or a range
//! among them, each of which changes which data group is the record (page 531) — are recorded in
//! [`FormDom::declined`] under the name `config`, the merge going ahead over the data as loaded
//! without them. Several data groups under `xfa:data` with no such rule are not several records:
//! page 531 has the data loader take the first data group as the one record by default, the
//! others supplying data only where something reaches outside the record.
//!
//! **Budgets** (principle 3). A template's nesting is bounded by `xml::MAX_DEPTH` and its
//! elements by `xml::MAX_ELEMENTS`, but `occur` multiplies: nested `initial` counts compound
//! (page 340), so [`MAX_FORM_NODES`] bounds the instances made, and the walk keeps its own stack
//! rather than the call stack. A trial instance greedy matching makes and then discards counts
//! against the same bound, so the work a merge does is bounded and not only what it keeps; and a
//! trial kept has bound a data node, so a run of them ends with the data.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::config::Config;
use super::datasets::Datasets;
use super::template::{Bind, Class, Presence, Relation, Template};
use super::xml::{self, Tree};
use crate::PacketError;

/// The most Form DOM nodes one merge makes, counting those it makes on trial and discards.
///
/// XFA 3.3 states no limit, so this is a resource bound rather than a reading (principle 3):
/// the largest template `doc/todo/78` section 1 sampled, a government form, holds some thousands
/// of containers, and a list of records is bounded by the data packet's own element bound, so a
/// quarter of a million nodes is far past every form read and still a few tens of megabytes.
pub const MAX_FORM_NODES: usize = 1 << 18;

/// Why a merge stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MergeError {
    /// The template's `occur` counts would make more than [`MAX_FORM_NODES`] nodes.
    #[error("the merge would make more than {MAX_FORM_NODES} form nodes")]
    TooLarge,
    /// The template holds no subform to be the root.
    #[error("the template holds no root subform")]
    NoRoot,
    /// The resource's template, or a packet stated beside it, could not be read.
    #[error(transparent)]
    Unread(#[from] PacketError),
    /// The root subform states a `mergeMode` other than `consumeData`, the one algorithm this
    /// merge carries out (XFA 3.3 pages 172 and 847; ADR 7181).
    #[error(
        "the root subform states mergeMode=\"{0}\", and this merge carries out only consumeData"
    )]
    MergeMode(String),
}

/// The algorithm the root subform's `mergeMode` names (XFA 3.3 pages 172 and 847).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MergeMode {
    /// A data node binds one form node by name; the default, and the one this merge carries out.
    #[default]
    ConsumeData,
    /// Page 172's newer, more restrictive method, which this merge refuses.
    MatchTemplate,
    /// A value page 847 does not list, as the template states it.
    Unlisted(String),
}

impl MergeMode {
    /// The `mergeMode` of the root subform of the template element `template` in `tree`: its
    /// first `subform` child, the container [`FormDom::merge`] takes as the root. Page 991 has the
    /// attribute ignored on every other subform, so no other is read.
    #[must_use]
    pub fn read(tree: &Tree, template: usize) -> Self {
        let stated = tree
            .get(template)
            .into_iter()
            .flat_map(|element| element.children.iter().copied())
            .filter_map(|child| tree.get(child))
            .find(|child| child.local == "subform")
            .and_then(|root| root.attribute("mergeMode"));
        match stated {
            None | Some("consumeData") => Self::ConsumeData,
            Some("matchTemplate") => Self::MatchTemplate,
            Some(other) => Self::Unlisted(other.to_owned()),
        }
    }

    /// The value as the template states it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::ConsumeData => "consumeData",
            Self::MatchTemplate => "matchTemplate",
            Self::Unlisted(value) => value,
        }
    }
}

/// What a form states about its merge outside the template's containers: the root subform's
/// `mergeMode` and the config packet's extended mapping rules (ADR 7181).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeOptions {
    /// The root subform's `mergeMode` ([`MergeMode::read`]).
    pub mode: MergeMode,
    /// The sentence naming the config packet's extended mapping rules this program does not carry
    /// out, where it states any ([`crate::config::Config::unfollowed`]).
    pub unfollowed: Option<String>,
}

/// How a form node found its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matched {
    /// The root subform and the record, bound to each other whatever their names (page 182).
    Record,
    /// A direct match: the node's name in the data group its nearest bound ancestor binds
    /// (page 181).
    Direct,
    /// An ancestor match: the name found in the data group of the nearest bound ancestor, where
    /// only unbound containers stand between — a portion of the template enclosed in a subform
    /// the data has no group for (page 185).
    Ancestor,
    /// A sibling match: the name found in a data group bound farther up than the nearest bound
    /// ancestor, so the data node is a peer of a data group bound between — a portion of the
    /// data enclosed in a group of its own (pages 185–187, Example 4.54).
    Sibling,
    /// A `global` field's data value, outside the record (page 176).
    Global,
    /// A `dataRef`'s data (page 199).
    Explicit,
}

/// A construction the merge reached and does not follow, with the container it was reached at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declined {
    /// The container's name, or its class where it has none.
    pub container: String,
    /// What was not followed, with its page.
    pub reason: String,
}

/// One node of the Form DOM.
#[derive(Debug, Clone)]
pub(crate) struct FormNode {
    /// The template container it is an instance of.
    pub(crate) template: usize,
    /// Its parent; `None` for the root.
    pub(crate) parent: Option<usize>,
    /// Its own nodes, in Form DOM order.
    pub(crate) children: Vec<usize>,
    /// Which instance of its container it is among its siblings, from 0.
    pub(crate) instance: u32,
    /// The data element it binds, an index into the `datasets` packet's tree.
    pub(crate) data: Option<usize>,
    /// How it found that data.
    pub(crate) matched: Option<Matched>,
    /// Its `presence`, the template's (page 68).
    pub(crate) presence: Presence,
    /// The content of the data value it binds, which page 180 copies to the form node, or the
    /// template's default where the data does not fill it (page 182).
    pub(crate) value: Option<String>,
}

/// One node of the Form DOM as a host reads it ([`FormDom::node`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeView<'a> {
    /// The template container it is an instance of, an index for [`Template::get`].
    pub template: usize,
    /// Its parent; `None` for the root.
    pub parent: Option<usize>,
    /// Its own nodes, in Form DOM order.
    pub children: &'a [usize],
    /// Which instance of its container it is among its siblings, from 0.
    pub instance: u32,
    /// How it was bound to data, where it was.
    pub matched: Option<Matched>,
    /// Its `presence`, the template's (page 68).
    pub presence: Presence,
    /// Its value: its data value's content (page 180), or the template's default where the data
    /// does not fill it (page 182).
    pub value: Option<&'a str>,
}

/// The Form DOM a merge built.
#[derive(Debug, Clone)]
pub struct FormDom {
    nodes: Vec<FormNode>,
    empty: bool,
    declined: Vec<Declined>,
    unrun_initializers: usize,
}

impl FormDom {
    /// Merges `template` with `datasets`' data, or with none: an empty merge (page 172) where
    /// there is no packet, no `xfa:data` or no record under it. `options` is what the form states
    /// about the merge outside the template's containers.
    ///
    /// # Errors
    ///
    /// [`MergeError`]: a template with no root subform, one that would pass the node budget, or a
    /// `mergeMode` other than `consumeData`.
    pub fn merge(
        template: &Template,
        datasets: Option<&Datasets>,
        options: &MergeOptions,
    ) -> Result<Self, MergeError> {
        if options.mode != MergeMode::ConsumeData {
            return Err(MergeError::MergeMode(options.mode.as_str().to_owned()));
        }
        let data = datasets.and_then(|datasets| Data::new(datasets.tree(), datasets.data()?));
        let mut merge = Merge::new(template, data);
        if let Some(unfollowed) = &options.unfollowed {
            merge.declined.push(Declined {
                container: "config".to_owned(),
                reason: unfollowed.clone(),
            });
        }
        merge.run()
    }

    /// Merges the template and the data of one XDP document's bytes — a form's whole resource
    /// as one document — the entry point for bytes nobody has checked (`fuzz/`'s `xfa_merge`).
    /// A `datasets` element is optional: without one the merge is empty.
    ///
    /// # Errors
    ///
    /// [`MergeError`]: bytes past [`crate::MAX_PACKET_BYTES`], bytes that are not XML this
    /// module reads, no `template` element, or a merge [`FormDom::merge`] refuses.
    pub fn from_xdp(bytes: &[u8]) -> Result<Self, MergeError> {
        if bytes.len() > crate::MAX_PACKET_BYTES {
            return Err(PacketError::TooLarge {
                packet: "XDP",
                bytes: bytes.len(),
            }
            .into());
        }
        let tree = xml::parse(bytes).map_err(|error| PacketError::Xml {
            packet: "XDP",
            error,
        })?;
        let template = tree
            .child(0, "template")
            .or_else(|| tree.first("template"))
            .ok_or(PacketError::Missing("template"))?;
        // not a repair: the reading's repair classes are dropped because no document holds these
        //   bytes to record them at; `pdf_model::xfa::merged` records them where one does.
        let options = MergeOptions {
            mode: MergeMode::read(&tree, template),
            unfollowed: Config::read(&tree).unfollowed(),
        };
        let (template, _) = Template::read_noting(&tree, template);
        let datasets = tree.first("datasets");
        let datasets = datasets.map(|at| {
            // not a repair: the text is held only for a writer's splice, which a merge never
            //   makes; the elements were parsed from the bytes themselves.
            let text = String::from_utf8_lossy(bytes).into_owned();
            Datasets::new(text, tree, at)
        });
        Self::merge(&template, datasets.as_ref(), &options)
    }

    /// The Form DOM's nodes, the root first, which the layout processor walks.
    pub(crate) fn nodes(&self) -> &[FormNode] {
        &self.nodes
    }

    /// The node at `at`, an index a layout node's [`crate::layout::Source::Container`] carries,
    /// read for a host: what draws a field's value or state, hit-tests its widget, or reads its
    /// data. `None` for an index this Form DOM did not hand out.
    #[must_use]
    pub fn node(&self, at: usize) -> Option<NodeView<'_>> {
        self.nodes.get(at).map(|node| NodeView {
            template: node.template,
            parent: node.parent,
            children: &node.children,
            instance: node.instance,
            matched: node.matched,
            presence: node.presence,
            value: node.value.as_deref(),
        })
    }

    /// How many nodes the Form DOM holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether it holds no node; never, for a merge that returned one, which made the root.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// How many of its nodes are bound to data.
    #[must_use]
    pub fn bound(&self) -> usize {
        self.nodes.iter().filter(|node| node.data.is_some()).count()
    }

    /// Whether it was an empty merge, made without data (page 172).
    #[must_use]
    pub fn is_empty_merge(&self) -> bool {
        self.empty
    }

    /// The constructions the merge reached and did not follow.
    #[must_use]
    pub fn declined(&self) -> &[Declined] {
        &self.declined
    }

    /// How many instances' template states an `initialize` event: the scripts page 388 runs
    /// after the merge, which at script level `off` do not run, so what they would set — a
    /// `presence`, a value, an instance count — stays as the template and the data left it.
    #[must_use]
    pub fn unrun_initializers(&self) -> usize {
        self.unrun_initializers
    }

    /// The Form DOM as text, one line a node in Form DOM order, indented two spaces a level:
    /// its name (its class where it has none) and instance, the value its data gave it, how it
    /// was bound, and a `presence` other than `visible`. What a test compares against XFA 3.3's
    /// figures, and what a census dumps.
    #[must_use]
    pub fn outline(&self, template: &Template) -> String {
        let mut out = String::new();
        let mut pending: Vec<(usize, usize)> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.parent.is_none())
            .map(|(at, _)| (at, 0))
            .collect();
        while let Some((at, depth)) = pending.pop() {
            let Some(node) = self.nodes.get(at) else {
                continue;
            };
            let name = template
                .get(node.template)
                // not a repair: an outline's label for a nameless container is its class, as
                //   page 96's `#class` names it; no value is read.
                .map_or("?", |c| c.name.as_deref().unwrap_or_else(|| c.class.name()));
            let _ = write!(
                out,
                "{:indent$}{name}[{}]",
                "",
                node.instance,
                indent = depth.saturating_mul(2)
            );
            if let Some(value) = &node.value {
                let _ = write!(out, " = {value:?}");
            }
            if let Some(matched) = node.matched {
                let _ = write!(out, " ({matched:?})");
            }
            if node.presence != Presence::Visible {
                let _ = write!(out, " {:?}", node.presence);
            }
            out.push('\n');
            pending.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|&child| (child, depth.saturating_add(1))),
            );
        }
        out
    }
}

/// The data the merge reads: the `datasets` tree, its record, and which nodes are bound.
struct Data<'a> {
    tree: &'a Tree,
    /// `xfa:data`.
    root: usize,
    /// The record, the first data group under `xfa:data` (page 182).
    record: usize,
    /// The data nodes a binding by name or by reference has taken (page 200).
    consumed: Vec<bool>,
    /// Every node `consumed` has marked, in the order taken, so that a trial instance's bindings
    /// can be counted and taken back.
    taken: Vec<usize>,
    /// Each data group's children by name, built when a group is first searched.
    by_name: HashMap<usize, HashMap<&'a str, Vec<usize>>>,
}

impl<'a> Data<'a> {
    fn new(tree: &'a Tree, root: usize) -> Option<Self> {
        let record = tree
            .get(root)?
            .children
            .iter()
            .copied()
            .find(|&child| is_group(tree, child))?;
        Some(Self {
            tree,
            root,
            record,
            consumed: vec![false; tree.elements.len()],
            taken: Vec::new(),
            by_name: HashMap::new(),
        })
    }

    /// The first child of `group` named `name` and of the kind wanted, not yet consumed.
    fn unconsumed(&mut self, group: usize, name: &str, want_group: bool) -> Option<usize> {
        let tree = self.tree;
        let children = self.by_name.entry(group).or_insert_with(|| {
            let mut map: HashMap<&'a str, Vec<usize>> = HashMap::new();
            if let Some(element) = tree.get(group) {
                for &child in &element.children {
                    if let Some(c) = tree.get(child) {
                        map.entry(c.local.as_str()).or_default().push(child);
                    }
                }
            }
            map
        });
        children.get(name)?.iter().copied().find(|&child| {
            // not a repair: an index outside the data tree names no node, so it is never free
            //   to bind.
            !self.consumed.get(child).copied().unwrap_or(true)
                && is_group(tree, child) == want_group
        })
    }

    fn consume(&mut self, node: usize) {
        if let Some(flag) = self.consumed.get_mut(node)
            && !*flag
        {
            *flag = true;
            self.taken.push(node);
        }
    }

    /// Frees every node taken after the first `kept`.
    fn give_back(&mut self, kept: usize) {
        for node in self.taken.drain(kept..) {
            if let Some(flag) = self.consumed.get_mut(node) {
                *flag = false;
            }
        }
    }

    fn is_consumed(&self, node: usize) -> bool {
        // not a repair: an index outside the data tree names no node, so it counts as taken.
        self.consumed.get(node).copied().unwrap_or(true)
    }

    /// A global field's data value: the first data value of its name under `xfa:data` and
    /// outside the record: page 176's global data is a data value inside no record and no lower
    /// in the hierarchy than a record.
    fn global(&self, name: &str) -> Option<usize> {
        self.tree
            .get(self.root)?
            .children
            .iter()
            .copied()
            .filter(|&child| child != self.record)
            .find(|&child| {
                self.tree.get(child).is_some_and(|c| c.local == name) && !is_group(self.tree, child)
            })
    }
}

/// Whether a data element loads as a data group rather than a data value: an element holding
/// elements and no character data, unless `xfa:dataNode` says otherwise (chapter 4 pages 137–
/// 138 and 150). An empty element and one with mixed content are data values.
fn is_group(tree: &Tree, at: usize) -> bool {
    let Some(element) = tree.get(at) else {
        return false;
    };
    match element.attribute("dataNode") {
        Some("dataGroup") => true,
        Some("dataValue") => false,
        _ => !element.children.is_empty() && element.text.trim().is_empty(),
    }
}

/// One step of the walk, kept on an explicit stack in Form DOM order.
enum Task {
    /// Merge the template children of `node`, in `order`, from `next`.
    Children {
        node: usize,
        order: Vec<usize>,
        next: usize,
    },
    /// Make the instances of `container` under `parent`; `made` so far.
    Instances {
        parent: usize,
        container: usize,
        made: u32,
    },
    /// Settle the trial instance made at `mark`, whose contents are now merged: keep it and seek
    /// the next if they bound data, or take it back.
    Trial {
        parent: usize,
        container: usize,
        made: u32,
        mark: Mark,
    },
}

/// What the merge held before a trial instance was made, for taking it back.
#[derive(Clone, Copy)]
struct Mark {
    nodes: usize,
    declined: usize,
    taken: usize,
}

/// An instance [`Merge::instance`] made.
enum Made {
    /// Owed by `min` or bound to data of its own; its contents are merged next.
    Owed(usize),
    /// Made on trial for its contents' matches (pages 346–347).
    Trial(usize, Mark),
}

struct Merge<'t, 'd> {
    template: &'t Template,
    data: Option<Data<'d>>,
    nodes: Vec<FormNode>,
    declined: Vec<Declined>,
    /// Every node made, the discarded trial instances among them, which [`MAX_FORM_NODES`]
    /// bounds.
    made_ever: usize,
}

impl<'t, 'd> Merge<'t, 'd> {
    fn new(template: &'t Template, data: Option<Data<'d>>) -> Self {
        Self {
            template,
            data,
            nodes: Vec::new(),
            declined: Vec::new(),
            made_ever: 0,
        }
    }

    fn run(mut self) -> Result<FormDom, MergeError> {
        let root = self
            .template
            .roots()
            .iter()
            .copied()
            .find(|&at| {
                self.template
                    .get(at)
                    .is_some_and(|c| c.class == Class::Subform)
            })
            .ok_or(MergeError::NoRoot)?;
        // Page 340: the root subform occurs once, and it binds the record whatever the two are
        // named (page 182).
        let record = self.data.as_ref().map(|data| data.record);
        let at = self.make(root, None, 0, record, record.map(|_| Matched::Record))?;
        let mut stack = vec![self.children_task(at)];
        while let Some(task) = stack.pop() {
            match task {
                Task::Children { node, order, next } => {
                    if let Some(&container) = order.get(next) {
                        stack.push(Task::Children {
                            node,
                            order,
                            next: next.saturating_add(1),
                        });
                        stack.push(Task::Instances {
                            parent: node,
                            container,
                            made: 0,
                        });
                    }
                }
                Task::Instances {
                    parent,
                    container,
                    made,
                } => match self.instance(parent, container, made)? {
                    Some(Made::Owed(made_node)) => {
                        stack.push(Task::Instances {
                            parent,
                            container,
                            made: made.saturating_add(1),
                        });
                        stack.push(self.children_task(made_node));
                    }
                    Some(Made::Trial(made_node, mark)) => {
                        stack.push(Task::Trial {
                            parent,
                            container,
                            made,
                            mark,
                        });
                        stack.push(self.children_task(made_node));
                    }
                    None => {}
                },
                Task::Trial {
                    parent,
                    container,
                    made,
                    mark,
                } => {
                    if self.taken() > mark.taken {
                        stack.push(Task::Instances {
                            parent,
                            container,
                            made: made.saturating_add(1),
                        });
                    } else {
                        self.take_back(parent, mark);
                    }
                }
            }
        }
        let unrun_initializers = self
            .nodes
            .iter()
            .filter(|node| {
                self.template
                    .get(node.template)
                    .is_some_and(|c| c.events.iter().any(|event| event.activity == "initialize"))
            })
            .count();
        Ok(FormDom {
            nodes: self.nodes,
            empty: self.data.is_none(),
            declined: self.declined,
            unrun_initializers,
        })
    }

    /// The task that merges `node`'s template children, in the order its relation gives them.
    fn children_task(&mut self, node: usize) -> Task {
        let container = self.nodes.get(node).map(|n| n.template);
        let Some(container) = container.and_then(|at| self.template.get(at)) else {
            return Task::Children {
                node,
                order: Vec::new(),
                next: 0,
            };
        };
        let mut order = container.children.clone();
        if container.class == Class::SubformSet {
            match container.relation {
                Relation::Ordered => {}
                Relation::Choice => order = self.chosen(node, &order).into_iter().collect(),
                Relation::Unordered => order = self.data_first(node, order),
            }
        }
        Task::Children {
            node,
            order,
            next: 0,
        }
    }

    /// A choice set's member: the first in data order whose name has an unbound data group in
    /// scope; in an empty merge the first member (page 349). With data and no match, none.
    fn chosen(&mut self, node: usize, members: &[usize]) -> Option<usize> {
        let Some(scope) = self.scopes(node).first().copied() else {
            return members.first().copied();
        };
        let data = self.data.as_ref()?;
        let children = data.tree.get(scope)?.children.clone();
        children.into_iter().find_map(|child| {
            if data.is_consumed(child) || !is_group(data.tree, child) {
                return None;
            }
            let name = &data.tree.get(child)?.local;
            members.iter().copied().find(|&member| {
                self.template
                    .get(member)
                    .is_some_and(|m| m.name.as_deref() == Some(name.as_str()))
            })
        })
    }

    /// An unordered set's members: those whose name has an unbound data group in scope first, in
    /// the order of their first such group, and then the rest in template order (page 349).
    fn data_first(&mut self, node: usize, members: Vec<usize>) -> Vec<usize> {
        let Some(scope) = self.scopes(node).first().copied() else {
            return members;
        };
        let Some(data) = self.data.as_ref() else {
            return members;
        };
        let Some(children) = data.tree.get(scope).map(|g| g.children.clone()) else {
            return members;
        };
        let position = |member: usize| {
            let name = self.template.get(member)?.name.as_deref()?;
            children.iter().position(|&child| {
                !data.is_consumed(child)
                    && is_group(data.tree, child)
                    && data.tree.get(child).is_some_and(|c| c.local == name)
            })
        };
        let mut matched: Vec<(usize, usize)> = members
            .iter()
            .filter_map(|&member| Some((position(member)?, member)))
            .collect();
        matched.sort_unstable();
        let first: Vec<usize> = matched.iter().map(|&(_, member)| member).collect();
        let rest = members.into_iter().filter(|member| !first.contains(member));
        let mut order = first.clone();
        order.extend(rest);
        order
    }

    /// Makes the next instance of `container` under `parent`, the `made`-th, if one is owed or
    /// may be tried; answers the node made and which of the two it is.
    fn instance(
        &mut self,
        parent: usize,
        container: usize,
        made: u32,
    ) -> Result<Option<Made>, MergeError> {
        let Some(c) = self.template.get(container) else {
            return Ok(None);
        };
        // A choice set's member is copied once whatever its occurrence attributes (pages 340
        // and 349).
        let in_choice = self
            .nodes
            .get(parent)
            .and_then(|p| self.template.get(p.template))
            .is_some_and(|p| p.class == Class::SubformSet && p.relation == Relation::Choice);
        let repeatable = matches!(c.class, Class::Subform | Class::SubformSet) && !in_choice;
        if !repeatable {
            if made > 0 {
                return Ok(None);
            }
            let (data, matched) = self.find(parent, container, true);
            return self
                .make(container, Some(parent), 0, data, matched)
                .map(|at| Some(Made::Owed(at)));
        }
        let occur = c.occur;
        if self.data.is_none() {
            // Page 345: an empty merge always uses `initial`.
            if made >= occur.initial {
                return Ok(None);
            }
            return self
                .make(container, Some(parent), made, None, None)
                .map(|at| Some(Made::Owed(at)));
        }
        if occur.max.is_some_and(|max| made >= max) && made >= occur.min {
            return Ok(None);
        }
        // Page 349: past the minimum a container is dragged in only by data no other node holds.
        let (data, matched) = self.find(parent, container, made < occur.min);
        if made < occur.min || data.is_some() {
            return self
                .make(container, Some(parent), made, data, matched)
                .map(|at| Some(Made::Owed(at)));
        }
        // Page 349: a container whose explicit reference names only bound data is not dragged
        // in, so its contents' matches are not sought.
        if matches!(c.bind, Bind::DataRef(_)) {
            return Ok(None);
        }
        // Pages 346–347's greedy matching: the full permitted number of instances is matched to
        // the data, an instance's contents' matches included, and whether they match is known
        // only once they are merged; `Task::Trial` settles it.
        let mark = Mark {
            nodes: self.nodes.len(),
            declined: self.declined.len(),
            taken: self.taken(),
        };
        self.make(container, Some(parent), made, None, None)
            .map(|at| Some(Made::Trial(at, mark)))
    }

    /// How many data nodes the merge has taken so far.
    fn taken(&self) -> usize {
        self.data.as_ref().map_or(0, |data| data.taken.len())
    }

    /// Takes back the trial instance made under `parent` at `mark`, with everything its contents
    /// made, declined and bound. It is the last node made under `parent`, and every node made
    /// after it is inside it.
    fn take_back(&mut self, parent: usize, mark: Mark) {
        self.nodes.truncate(mark.nodes);
        if let Some(p) = self.nodes.get_mut(parent) {
            p.children.retain(|&child| child < mark.nodes);
        }
        self.declined.truncate(mark.declined);
        if let Some(data) = self.data.as_mut() {
            data.give_back(mark.taken);
        }
    }

    /// The data `container`'s next instance under `parent` binds, and how; `may_share` lets an
    /// explicit reference take a node already bound (page 200), which past the minimum page 349
    /// forbids.
    fn find(
        &mut self,
        parent: usize,
        container: usize,
        may_share: bool,
    ) -> (Option<usize>, Option<Matched>) {
        let Some(c) = self.template.get(container) else {
            return (None, None);
        };
        if self.data.is_none() || matches!(c.class, Class::PageSet | Class::PageArea) {
            return (None, None);
        }
        // Page 196: where a named exclusion group takes its data in the short format, the
        // group's own fields stay unbound.
        if self.nodes.get(parent).is_some_and(|p| {
            p.data.is_some()
                && self
                    .template
                    .get(p.template)
                    .is_some_and(|t| t.class == Class::ExclGroup)
        }) {
            return (None, None);
        }
        if self.in_page_set(parent) {
            return (None, None);
        }
        if let Bind::DataRef(reference) = &c.bind {
            let reference = reference.clone();
            return match self.resolve(parent, &reference) {
                Ok(found) => {
                    let data = self.data.as_mut();
                    let pick = data.and_then(|data| {
                        found
                            .iter()
                            .copied()
                            .find(|&n| !data.is_consumed(n))
                            .or_else(|| may_share.then(|| found.first().copied()).flatten())
                    });
                    if let (Some(at), Some(data)) = (pick, self.data.as_mut()) {
                        data.consume(at);
                    }
                    (pick, pick.map(|_| Matched::Explicit))
                }
                Err(reason) => {
                    self.decline(container, reason);
                    (None, None)
                }
            };
        }
        if c.transparent_to_binding() || c.bind == Bind::None {
            return (None, None);
        }
        let Some(name) = c.name.clone() else {
            return (None, None);
        };
        let want_group = match c.class {
            Class::Subform | Class::SubformSet => true,
            // Page 198: a multiple-selection choice list binds a data group of its values.
            Class::Field => {
                matches!(&c.ui, Some((ui, Some(open))) if ui == "choiceList" && open == "multiSelect")
            }
            _ => false,
        };
        let global = c.bind == Bind::Global && c.class == Class::Field;
        let scopes = self.scopes(parent);
        let direct = self.direct_scope(parent);
        // Page 185's order is direct, then ancestor, then sibling, fewer generations first within
        // each; the scopes nearest first are that order. The nearest is the direct match's where
        // the parent is bound and the ancestor match's where only unbound containers stand
        // between; every farther one has a bound data group between, which the name found there
        // is a peer of (pages 185–187).
        for (generation, scope) in scopes.into_iter().enumerate() {
            let Some(data) = self.data.as_mut() else {
                break;
            };
            if let Some(at) = data.unconsumed(scope, &name, want_group) {
                data.consume(at);
                let how = if Some(scope) == direct {
                    Matched::Direct
                } else if generation == 0 {
                    Matched::Ancestor
                } else {
                    Matched::Sibling
                };
                return (Some(at), Some(how));
            }
        }
        if global && let Some(at) = self.data.as_ref().and_then(|data| data.global(&name)) {
            // A global data value may bind many fields, so it is not consumed (page 176).
            return (Some(at), Some(Matched::Global));
        }
        (None, None)
    }

    /// The data groups bound by `node` and its ancestors, nearest first: the scopes page 185's
    /// direct, ancestor and sibling matches search, in that order.
    fn scopes(&self, node: usize) -> Vec<usize> {
        let mut scopes = Vec::new();
        let mut at = Some(node);
        while let Some(n) = at.and_then(|at| self.nodes.get(at)) {
            if let Some(data) = n.data
                && self.data.as_ref().is_some_and(|d| is_group(d.tree, data))
            {
                scopes.push(data);
            }
            at = n.parent;
        }
        scopes
    }

    /// The data group of a direct match under `node`: the one its nearest ancestor that takes
    /// part in binding is bound to, if it is bound; transparent nodes are looked through (page
    /// 193).
    fn direct_scope(&self, node: usize) -> Option<usize> {
        let mut at = Some(node);
        while let Some(n) = at.and_then(|at| self.nodes.get(at)) {
            let transparent = self
                .template
                .get(n.template)
                .is_some_and(super::template::Container::transparent_to_binding);
            if !transparent {
                return n.data;
            }
            at = n.parent;
        }
        None
    }

    /// Whether `node` is a page set, a page area, or inside one: the master pages, which take no
    /// part in data binding (page 194).
    fn in_page_set(&self, node: usize) -> bool {
        let mut at = Some(node);
        while let Some(n) = at.and_then(|at| self.nodes.get(at)) {
            if self
                .template
                .get(n.template)
                .is_some_and(|c| matches!(c.class, Class::PageSet | Class::PageArea))
            {
                return true;
            }
            at = n.parent;
        }
        false
    }

    /// The data nodes a `dataRef`'s SOM expression names (pages 177 and 199–200): `$data.` from
    /// `xfa:data`, `$record.` from the record, `$.` or a bare name from the data group in
    /// scope; each step a name with `[n]` or `[*]`. A `[*]` names every match.
    fn resolve(&self, parent: usize, reference: &str) -> Result<Vec<usize>, &'static str> {
        let refused = "a data reference in SOM grammar this merge does not follow (`..`, a \
                       class, or a step with no name; page 199)";
        let Some(data) = self.data.as_ref() else {
            return Ok(Vec::new());
        };
        let reference = reference.trim();
        let (start, rest) = if let Some(rest) = reference.strip_prefix("$data.") {
            (Some(data.root), rest)
        } else if let Some(rest) = reference.strip_prefix("$record.") {
            (Some(data.record), rest)
        } else if let Some(rest) = reference.strip_prefix("$.") {
            (self.scopes(parent).first().copied(), rest)
        } else if reference.starts_with('$') || reference.is_empty() {
            return Err(refused);
        } else {
            (self.scopes(parent).first().copied(), reference)
        };
        let Some(start) = start else {
            return Ok(Vec::new());
        };
        if rest.contains("..") {
            return Err(refused);
        }
        let mut at = vec![start];
        for step in rest.split('.') {
            let (name, index) = match step.split_once('[') {
                Some((name, index)) => (name, Some(index.strip_suffix(']').ok_or(refused)?.trim())),
                None => (step, None),
            };
            if name.is_empty() || name.starts_with('#') {
                return Err(refused);
            }
            let mut next = Vec::new();
            for &node in &at {
                let named = data
                    .tree
                    .get(node)
                    .map_or_default(|n| n.children.as_slice())
                    .iter()
                    .copied()
                    .filter(|&child| data.tree.get(child).is_some_and(|c| c.local == name));
                match index {
                    Some("*") => next.extend(named),
                    Some(index) => {
                        // An index that is not a whole number is outside the grammar `refused`
                        // names.
                        let index: usize = index.parse().map_err(|_| refused)?;
                        next.extend(named.skip(index).take(1));
                    }
                    None => next.extend(named.take(1)),
                }
            }
            at = next;
        }
        Ok(at)
    }

    fn make(
        &mut self,
        container: usize,
        parent: Option<usize>,
        instance: u32,
        data: Option<usize>,
        matched: Option<Matched>,
    ) -> Result<usize, MergeError> {
        if self.made_ever >= MAX_FORM_NODES {
            return Err(MergeError::TooLarge);
        }
        self.made_ever = self.made_ever.saturating_add(1);
        let at = self.nodes.len();
        let presence = self.template.get(container).map_or_default(|c| c.presence);
        // A data group's content is its children, which their own form nodes hold.
        let value = match data {
            Some(at) => self.data.as_ref().and_then(|data| {
                (!is_group(data.tree, at)).then(|| data.tree.get(at).map(|e| e.text.clone()))?
            }),
            // Page 182: a field the data does not fill is initialised with the template's
            // default, in an empty merge (page 172) as in one with data.
            None => self
                .template
                .get(container)
                .filter(|c| c.class == Class::Field)
                .and_then(|c| c.default.clone()),
        };
        self.nodes.push(FormNode {
            value,
            template: container,
            parent,
            children: Vec::new(),
            instance,
            data,
            matched,
            presence,
        });
        if let Some(parent) = parent.and_then(|p| self.nodes.get_mut(p)) {
            parent.children.push(at);
        }
        Ok(at)
    }

    fn decline(&mut self, container: usize, reason: &str) {
        let name = self.template.get(container).map_or_else(String::new, |c| {
            // not a repair: a nameless container is reported by its class; nothing is bound by it.
            c.name.clone().unwrap_or_else(|| c.class.name().to_owned())
        });
        let declined = Declined {
            container: name,
            reason: reason.to_owned(),
        };
        if !self.declined.contains(&declined) {
            self.declined.push(declined);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Every expected Form DOM below is XFA 3.3's own: a worked example's figure, or a rule's
    //! sentence applied to the smallest template and data that exercise it, each under its page.

    use std::fmt::Write as _;

    use super::{FormDom, MergeError, MergeMode, MergeOptions};
    use crate::datasets::Datasets;
    use crate::template::Template;
    use crate::xml::parse;

    /// Merges `template` (the inside of a `template` element) with `data` (the inside of
    /// `xfa:data`), or with no `datasets` packet where `data` is `None`; answers the outline.
    fn merged(template: &str, data: Option<&str>) -> (FormDom, String) {
        let tree = parse(format!("<template>{template}</template>").as_bytes()).expect("XML");
        let template = Template::read(&tree, 0);
        let datasets = data.map(|data| {
            let text = format!(
                "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                 <xfa:data>{data}</xfa:data></xfa:datasets>"
            );
            let tree = parse(text.as_bytes()).expect("XML");
            Datasets::new(text, tree, 0)
        });
        let form =
            FormDom::merge(&template, datasets.as_ref(), &MergeOptions::default()).expect("merges");
        let outline = form.outline(&template);
        (form, outline)
    }

    const MEMBERS: &str = "<subform name=\"Members\"><field name=\"Date\"/>\
         <subform name=\"Member\"><occur min=\"1\" max=\"20\"/>\
         <field name=\"First\"/><field name=\"Last\"/></subform></subform>";

    /// Pages 336–337, Example 9.3 and its figure: one `Member` instance a `Member` data group,
    /// each bound and its fields with it, the data's order kept.
    #[test]
    fn example_9_3_makes_one_member_a_data_group() {
        let (form, outline) = merged(
            MEMBERS,
            Some(
                "<Members><Date>2004-01-01</Date>\
                 <Member><First>John</First><Last>Brown</Last></Member>\
                 <Member><First>Betty</First><Last>White</Last></Member></Members>",
            ),
        );
        assert_eq!(
            outline,
            "Members[0] (Record)\n  Date[0] = \"2004-01-01\" (Direct)\n  Member[0] (Direct)\n    \
             First[0] = \"John\" (Direct)\n    Last[0] = \"Brown\" (Direct)\n  Member[1] (Direct)\n    \
             First[0] = \"Betty\" (Direct)\n    Last[0] = \"White\" (Direct)\n"
        );
        assert!(!form.is_empty_merge());
        assert_eq!(form.declined(), &[]);
    }

    /// Page 337: a data group past `max`, with no other subform to take it, is ignored — `max`
    /// caps the instances whatever the data holds.
    #[test]
    fn data_past_max_is_left_unbound() {
        let (form, outline) = merged(
            "<subform name=\"M\"><subform name=\"Member\"><occur min=\"1\" max=\"2\"/>\
             <field name=\"F\"/></subform></subform>",
            Some(
                "<M><Member><F>a</F></Member><Member><F>b</F></Member>\
                 <Member><F>c</F></Member></M>",
            ),
        );
        assert_eq!(outline.matches("Member[").count(), 2);
        assert!(!outline.contains("\"c\""));
        assert_eq!(form.bound(), 5);
    }

    /// Pages 345–346, Example 9.8: an empty merge makes `initial` instances, unbound.
    #[test]
    fn example_9_8_empty_merge_makes_initial_instances() {
        let template = MEMBERS.replace("min=\"1\" max=\"20\"", "initial=\"3\"");
        let (form, outline) = merged(&template, None);
        assert!(form.is_empty_merge());
        assert_eq!(
            outline,
            "Members[0]\n  Date[0]\n  Member[0]\n    First[0]\n    Last[0]\n  Member[1]\n    \
             First[0]\n    Last[0]\n  Member[2]\n    First[0]\n    Last[0]\n"
        );
        assert_eq!(form.bound(), 0);
    }

    /// Pages 339–340, Example 9.5: nested `initial` counts compound in an empty merge, two
    /// spouses of three employers each.
    #[test]
    fn example_9_5_nested_initial_compounds() {
        let (form, outline) = merged(
            "<subform name=\"jointFiling\"><subform name=\"spouse\"><occur initial=\"2\"/>\
             <subform name=\"employer\"><occur initial=\"3\"/><field name=\"empName\"/>\
             </subform></subform></subform>",
            None,
        );
        assert_eq!(outline.matches("spouse[").count(), 2);
        assert_eq!(outline.matches("employer[").count(), 6);
        assert_eq!(outline.matches("empName[0]").count(), 6);
        assert_eq!(form.len(), 15);
    }

    /// An empty merge is also a `datasets` packet whose `xfa:data` holds no record (page 172:
    /// it uses no data from the Data DOM).
    #[test]
    fn data_without_a_record_is_an_empty_merge() {
        let (form, _) = merged(MEMBERS, Some(""));
        assert!(form.is_empty_merge());
    }

    /// Pages 343–344, Example 9.7: `min` instances are made at each place whatever the data, and
    /// the one data value binds the first `empName`, by an ancestor match because neither
    /// `spouse` nor `employer` has a data group (page 185).
    #[test]
    fn example_9_7_min_instances_at_each_place() {
        let (_, outline) = merged(
            "<subform name=\"jointFiling\"><subform name=\"spouse\"><occur min=\"2\"/>\
             <subform name=\"employer\"><occur min=\"3\"/><field name=\"empName\"/>\
             </subform></subform></subform>",
            Some("<jointFiling><empName>AnyCo</empName></jointFiling>"),
        );
        assert_eq!(outline.matches("employer[").count(), 6);
        assert_eq!(outline.matches("\"AnyCo\" (Ancestor)").count(), 1);
        assert!(
            outline.starts_with(
                "jointFiling[0] (Record)\n  spouse[0]\n    employer[0]\n      \
                 empName[0] = \"AnyCo\" (Ancestor)\n    employer[1]\n"
            ),
            "{outline}"
        );
    }

    /// Pages 341–342, Example 9.6 and its figure: eight flat `empName` values fill three
    /// `employer` instances under each of two `spouse` instances by greedy matching (page 346),
    /// every `employer` past the first and the second `spouse` made for their fields' ancestor
    /// matches; the last two values are left unbound, no `empName` field being left for them.
    #[test]
    fn example_9_6_greedy_matching_fills_both_spouses() {
        let values: String = [
            "FraudCo",
            "Scrooge PLC",
            "Smash! Shipping",
            "FlyByNightCo",
            "Scams Unlimited",
            "Incompetent Inc.",
            "Shaky Bank",
            "Bozo Labs",
        ]
        .iter()
        .fold(String::new(), |mut out, v| {
            let _ = write!(out, "<empName>{v}</empName>");
            out
        });
        let (form, outline) = merged(
            "<subform name=\"jointFiling\"><subform name=\"spouse\"><occur max=\"2\"/>\
             <subform name=\"employer\"><occur max=\"3\"/><field name=\"empName\"/>\
             </subform></subform></subform>",
            Some(&format!("<jointFiling>{values}</jointFiling>")),
        );
        assert_eq!(
            outline,
            "jointFiling[0] (Record)\n  spouse[0]\n    employer[0]\n      \
             empName[0] = \"FraudCo\" (Ancestor)\n    employer[1]\n      \
             empName[0] = \"Scrooge PLC\" (Ancestor)\n    employer[2]\n      \
             empName[0] = \"Smash! Shipping\" (Ancestor)\n  spouse[1]\n    employer[0]\n      \
             empName[0] = \"FlyByNightCo\" (Ancestor)\n    employer[1]\n      \
             empName[0] = \"Scams Unlimited\" (Ancestor)\n    employer[2]\n      \
             empName[0] = \"Incompetent Inc.\" (Ancestor)\n"
        );
        assert_eq!(form.declined(), &[]);
    }

    /// Pages 346–347, Example 9.9 and its figure: a second `sponsor` is made for its `last`
    /// field's ancestor match to the applicant's name, so the applicant's own `last` is left
    /// unbound — the result page 347 calls surprising, and states. A trial instance whose
    /// contents find nothing is not kept: there is no third `sponsor`.
    #[test]
    fn example_9_9_greedy_matching_devours_the_applicants_name() {
        let (form, outline) = merged(
            "<subform name=\"application\"><subform name=\"sponsor\"><occur max=\"7\"/>\
             <field name=\"last\"/></subform><field name=\"last\"/></subform>",
            Some(
                "<application><last>Abbot</last><sponsor><last>Costello</last></sponsor></application>",
            ),
        );
        assert_eq!(
            outline,
            "application[0] (Record)\n  sponsor[0] (Direct)\n    last[0] = \"Costello\" (Direct)\n  \
             sponsor[1]\n    last[0] = \"Abbot\" (Ancestor)\n  last[0]\n"
        );
        assert_eq!(form.declined(), &[]);
    }

    /// Page 348: a global plays a passive role, and the binding process does not drag in a
    /// subform because a field inside it matches a global. The one instance `min` owes binds it;
    /// no further instance is made for it.
    #[test]
    fn a_global_drags_in_no_instance() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"s\"><occur max=\"5\"/>\
             <field name=\"g\"><bind match=\"global\"/></field></subform></subform>",
            Some("<r><x>1</x></r><g>shared</g>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  s[0]\n    g[0] = \"shared\" (Global)\n"
        );
    }

    /// Pages 346–347 with page 193: a nameless subform is transparent, so past its minimum an
    /// instance of it is made for its fields' direct matches in its parent's place, and the data
    /// left decides how many.
    #[test]
    fn a_transparent_subform_is_made_for_its_contents_matches() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform><occur min=\"0\" max=\"-1\"/>\
             <field name=\"a\"/></subform></subform>",
            Some("<r><a>1</a><a>2</a></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  subform[0]\n    a[0] = \"1\" (Direct)\n  subform[1]\n    \
             a[0] = \"2\" (Direct)\n"
        );
    }

    /// Page 357, Example 9.17: `<occur min="3"/>` makes three instances, `max` and `initial`
    /// both duplicating `min` (ADR 3917's reading of the defaults).
    #[test]
    fn example_9_17_min_alone_fixes_max_and_initial() {
        let template = "<subform name=\"M\"><subform name=\"Member\"><occur min=\"3\"/>\
                        <field name=\"F\"/></subform></subform>";
        let (_, empty) = merged(template, None);
        assert_eq!(empty.matches("Member[").count(), 3);
        let (_, full) = merged(
            template,
            Some(
                "<M><Member><F>a</F></Member><Member><F>b</F></Member><Member><F>c</F></Member>\
                 <Member><F>d</F></Member></M>",
            ),
        );
        assert_eq!(full.matches("Member[").count(), 3);
    }

    const REGISTRATION: &str = "<registration><first>Jack</first><last>Spratt</last>\
         <apt></apt><street>99 Candlestick Lane</street><city>London</city>\
         <country>UK</country><postalcode>SW1</postalcode></registration>";

    /// Pages 180–182, Examples 4.49–4.50: every field binds its same-named data value directly,
    /// and the root subform binds the record whatever it is named.
    #[test]
    fn example_4_50_binds_directly_by_name() {
        let (form, outline) = merged(
            "<subform name=\"form1\"><field name=\"first\"/><field name=\"last\"/>\
             <field name=\"apt\"/><field name=\"street\"/><field name=\"city\"/>\
             <field name=\"country\"/><field name=\"postalcode\"/></subform>",
            Some(REGISTRATION),
        );
        assert!(outline.starts_with("form1[0] (Record)\n  first[0] = \"Jack\" (Direct)\n"));
        assert!(outline.contains("apt[0] = \"\" (Direct)"));
        assert_eq!(form.bound(), 8);
    }

    /// Pages 182–184, Examples 4.52–4.53: fields inside an `address` subform the data has no
    /// group for bind the record's values by an ancestor match (page 185).
    #[test]
    fn example_4_53_binds_by_ancestor_match() {
        let (_, outline) = merged(
            "<subform name=\"registration\"><field name=\"first\"/><field name=\"last\"/>\
             <subform name=\"address\"><field name=\"apt\"/><field name=\"street\"/>\
             <field name=\"city\"/><field name=\"country\"/><field name=\"postalcode\"/>\
             </subform></subform>",
            Some(REGISTRATION),
        );
        assert!(outline.contains("  address[0]\n    apt[0] = \"\" (Ancestor)\n"));
        assert!(outline.contains("city[0] = \"London\" (Ancestor)"));
    }

    /// Pages 187–188, Example 4.54 and its figure: the data encloses the address in a group the
    /// template's `address` subform binds, while the template encloses the names there too; no
    /// ancestor match being possible, `first` and `last` bind the record's values by a sibling
    /// match, peers of the `address` group.
    #[test]
    fn example_4_54_binds_by_sibling_match() {
        let (form, outline) = merged(
            "<subform name=\"registration\"><subform name=\"address\">\
             <field name=\"first\"/><field name=\"last\"/><field name=\"apt\"/>\
             <field name=\"street\"/><field name=\"city\"/></subform></subform>",
            Some(
                "<registration><first>Jack</first><last>Spratt</last><address><apt>7</apt>\
                 <street>99 Candlestick Lane</street><city>London</city></address></registration>",
            ),
        );
        assert_eq!(
            outline,
            "registration[0] (Record)\n  address[0] (Direct)\n    \
             first[0] = \"Jack\" (Sibling)\n    last[0] = \"Spratt\" (Sibling)\n    \
             apt[0] = \"7\" (Direct)\n    street[0] = \"99 Candlestick Lane\" (Direct)\n    \
             city[0] = \"London\" (Direct)\n"
        );
        assert_eq!(form.bound(), 7);
    }

    /// Page 185: only where no ancestor match is found does the merge fall back on a sibling
    /// match. `x` sits in an unbound `inner` inside a bound `a`; the `x` in `a`'s group is the
    /// ancestor match and binds, the record's `x` (a sibling match) is left.
    #[test]
    fn an_ancestor_match_outranks_a_sibling_match() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\"><subform name=\"inner\">\
             <field name=\"x\"/></subform></subform></subform>",
            Some("<r><x>sibling</x><a><x>ancestor</x></a></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] (Direct)\n    inner[0]\n      x[0] = \"ancestor\" (Ancestor)\n"
        );
    }

    /// Page 185: within the sibling matches the one ascending through fewer generations wins.
    /// `x` in a bound `b` inside a bound `a` finds no `x` of its own or by ancestor match; the
    /// `x` beside `b` binds before the record's.
    #[test]
    fn a_nearer_sibling_match_outranks_a_farther_one() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\"><subform name=\"b\">\
             <field name=\"x\"/></subform></subform></subform>",
            Some("<r><x>far</x><a><x>near</x><b><y>1</y></b></a></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] (Direct)\n    b[0] (Direct)\n      x[0] = \"near\" (Sibling)\n"
        );
    }

    /// Pages 193–194, Example 4.58: a nameless subform is copied into the Form DOM, stays
    /// unbound, and its fields' matches are still direct.
    #[test]
    fn example_4_58_a_nameless_subform_is_transparent() {
        let (_, outline) = merged(
            "<subform name=\"registration\"><field name=\"first\"/><field name=\"last\"/>\
             <subform><field name=\"apt\"/><field name=\"street\"/><field name=\"city\"/>\
             <field name=\"country\"/><field name=\"postalcode\"/></subform></subform>",
            Some(REGISTRATION),
        );
        assert!(outline.contains("  subform[0]\n    apt[0] = \"\" (Direct)\n"));
        assert!(outline.contains("postalcode[0] = \"SW1\" (Direct)"));
    }

    /// Page 185: same-named siblings pair with same-named data nodes by index, in document
    /// order; page 200: a data node bound by name is not bound again in `consumeData` mode.
    #[test]
    fn same_named_siblings_pair_in_order_and_consume() {
        let (_, outline) = merged(
            "<subform name=\"r\"><field name=\"x\"/><field name=\"x\"/><field name=\"x\"/>\
             </subform>",
            Some("<r><x>1</x><x>2</x></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  x[0] = \"1\" (Direct)\n  x[0] = \"2\" (Direct)\n  x[0]\n"
        );
    }

    /// Page 181: a subform binds a data group and never a data value, a field a data value and
    /// never a data group.
    #[test]
    fn a_subform_takes_a_group_and_a_field_a_value() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\"/><field name=\"b\"/></subform>",
            Some("<r><a>text</a><b><c>1</c></b></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  a[0]\n  b[0]\n");
    }

    /// Pages 137–138 and 150: an empty element is a data value unless `xfa:dataNode` makes it a
    /// group, which a subform may then bind (page 352's `pepperoni`).
    #[test]
    fn data_node_attribute_makes_an_empty_element_a_group() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\"><occur min=\"0\" max=\"-1\"/></subform>\
             </subform>",
            Some("<r><a/><a xfa:dataNode=\"dataGroup\"/></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  a[0] (Direct)\n");
    }

    /// Page 176: `bind match="none"` binds nothing, even where the data holds a node of the
    /// field's name.
    #[test]
    fn bind_none_binds_nothing() {
        let (_, outline) = merged(
            "<subform name=\"r\"><field name=\"x\"><bind match=\"none\"/></field></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  x[0]\n");
    }

    /// Page 176: a `global` field that finds no data in the record binds a data value of its
    /// name outside the record, and one global data value may bind many fields.
    #[test]
    fn global_fields_share_data_outside_the_record() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\"><field name=\"g\"><bind match=\"global\"/>\
             </field></subform><subform name=\"b\"><field name=\"g\"><bind match=\"global\"/>\
             </field></subform><field name=\"g\"/></subform>",
            Some("<r><a/><b/></r><g>shared</g>"),
        );
        assert_eq!(outline.matches("g[0] = \"shared\" (Global)").count(), 2);
        // A field without `global` does not reach outside the record.
        assert!(outline.ends_with("  g[0]\n"), "{outline}");
    }

    /// Pages 347–348, Example 9.10: an explicit reference keeps the repeated `sponsor` from
    /// taking the applicant's `last`, and page 349 drags in no second `sponsor` for data already
    /// bound.
    #[test]
    fn example_9_10_data_ref_binds_the_sponsor_alone() {
        let (_, outline) = merged(
            "<subform name=\"application\"><subform name=\"sponsor\"><occur max=\"7\"/>\
             <bind match=\"dataRef\" ref=\"sponsor\"/><field name=\"last\"/></subform>\
             <field name=\"last\"/></subform>",
            Some(
                "<application><last>Abbot</last><sponsor><last>Costello</last></sponsor></application>",
            ),
        );
        assert_eq!(
            outline,
            "application[0] (Record)\n  sponsor[0] (Explicit)\n    last[0] = \"Costello\" (Direct)\n  \
             last[0] = \"Abbot\" (Direct)\n"
        );
    }

    /// Pages 200–201, Example 4.63 in `consumeData` mode: the first `section` takes both data
    /// groups by `$.section[*]`, and the second `section` gets no instance. The example's `bind`
    /// states no `match`; page 177's `ref` is read under `match="dataRef"`, written here.
    #[test]
    fn example_4_63_consume_data_leaves_the_second_section_empty() {
        let section = "<subform name=\"section\"><occur min=\"0\" max=\"-1\"/>\
                       <bind match=\"dataRef\" ref=\"$.section[*]\"/><field name=\"line-item\"/>\
                       </subform>";
        let (_, outline) = merged(
            &format!("<subform name=\"root\">{section}{section}</subform>"),
            Some(
                "<root><section><line-item>item1</line-item></section>\
                 <section><line-item>item2</line-item></section></root>",
            ),
        );
        assert_eq!(
            outline,
            "root[0] (Record)\n  section[0] (Explicit)\n    line-item[0] = \"item1\" (Direct)\n  \
             section[1] (Explicit)\n    line-item[0] = \"item2\" (Direct)\n"
        );
    }

    /// Page 199: `$data.` resolves from `xfa:data` and `$record.` from the record; a field's
    /// explicit reference may bind a node already bound (page 200).
    #[test]
    fn data_and_record_references_resolve() {
        let (_, outline) = merged(
            "<subform name=\"r\"><field name=\"x\"/>\
             <field name=\"y\"><bind match=\"dataRef\" ref=\"$record.x\"/></field>\
             <field name=\"z\"><bind match=\"dataRef\" ref=\"$data.other.v[1]\"/></field>\
             </subform>",
            Some("<r><x>1</x></r><other><v>a</v><v>b</v></other>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  x[0] = \"1\" (Direct)\n  y[0] = \"1\" (Explicit)\n  \
             z[0] = \"b\" (Explicit)\n"
        );
    }

    /// Page 199: a reference with `..` names no node a merge can find or make; the merge says
    /// it did not follow it.
    #[test]
    fn an_ambiguous_reference_is_declined() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"y\"><bind match=\"dataRef\" ref=\"$data..x\"/>\
             </field></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  y[0]\n");
        assert_eq!(form.declined().len(), 1);
    }

    /// Page 196: a named exclusion group given its data in the short format binds it, and its
    /// fields stay unbound.
    #[test]
    fn exclusion_group_short_format() {
        let (_, outline) = merged(
            "<subform name=\"main\"><exclGroup name=\"sex\"><field name=\"male\"/>\
             <field name=\"female\"/><field name=\"NA\"/></exclGroup></subform>",
            Some("<main><sex>M</sex></main>"),
        );
        assert_eq!(
            outline,
            "main[0] (Record)\n  sex[0] = \"M\" (Direct)\n    male[0]\n    female[0]\n    NA[0]\n"
        );
    }

    /// Pages 196–197: in the long format the fields bind their own data values.
    #[test]
    fn exclusion_group_long_format() {
        let (_, outline) = merged(
            "<subform name=\"main\"><exclGroup name=\"sex\"><field name=\"male\"/>\
             <field name=\"female\"/></exclGroup></subform>",
            Some("<main><male>M</male><female></female></main>"),
        );
        assert!(outline.contains("male[0] = \"M\" (Ancestor)"), "{outline}");
    }

    const PIZZA: &str = "<subform name=\"pizza\"><subformSet name=\"topping\" relation=\"REL\">\
         <subform name=\"pepperoni\"><occur min=\"0\" max=\"2\"/></subform>\
         <subform name=\"greenPeppers\"><occur min=\"0\" max=\"2\"/></subform>\
         <subform name=\"olives\"><occur min=\"0\" max=\"2\"/></subform></subformSet></subform>";

    /// Page 349: a choice set added in an empty merge copies its first member only, whatever the
    /// occurrence attributes of the others.
    #[test]
    fn choice_set_in_an_empty_merge_copies_its_first_member() {
        let (_, outline) = merged(&PIZZA.replace("REL", "choice"), None);
        assert_eq!(outline, "pizza[0]\n  topping[0]\n    pepperoni[0]\n");
    }

    /// Page 349: with data, a choice set copies the member whose match comes first in the Data
    /// DOM's order, once.
    #[test]
    fn choice_set_with_data_copies_the_first_in_data_order() {
        let (_, outline) = merged(
            &PIZZA.replace("REL", "choice"),
            Some("<pizza><olives><a>1</a></olives><pepperoni><a>1</a></pepperoni></pizza>"),
        );
        assert_eq!(
            outline,
            "pizza[0] (Record)\n  topping[0]\n    olives[0] (Direct)\n"
        );
    }

    /// Page 349: an unordered set copies the members that match data groups first, in data
    /// order, and the rest after them in template order.
    #[test]
    fn unordered_set_puts_data_order_first() {
        let (_, outline) = merged(
            &PIZZA.replace("REL", "unordered"),
            Some("<pizza><olives><a>1</a></olives><greenPeppers><a>1</a></greenPeppers></pizza>"),
        );
        assert_eq!(
            outline,
            "pizza[0] (Record)\n  topping[0]\n    olives[0] (Direct)\n    \
             greenPeppers[0] (Direct)\n"
        );
    }

    /// Page 68: `presence` leaves data binding alone, and the merge runs no
    /// script — an `initialize` that would hide the subform runs after the merge (page 388), and
    /// at script level `off` not at all, so the template's `presence` stands and the script is
    /// counted as not run.
    #[test]
    fn presence_is_the_templates_and_initializers_do_not_run() {
        let (form, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\" presence=\"hidden\"><field name=\"x\"/>\
             </subform><subform name=\"b\"><event activity=\"initialize\">\
             <script>this.presence = \"hidden\";</script></event><field name=\"y\"/>\
             </subform></subform>",
            Some("<r><a><x>1</x></a><b><y>2</y></b></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] (Direct) Hidden\n    x[0] = \"1\" (Direct)\n  b[0] (Direct)\n    \
             y[0] = \"2\" (Direct)\n"
        );
        assert_eq!(form.unrun_initializers(), 1);
    }

    /// Page 182: the template may give a field a default value, which initialises the field
    /// wherever the data does not fill it — an unbound field of a merge with data, and every field
    /// of an empty merge (page 172) alike (2489-Z05).
    #[test]
    fn an_unbound_field_takes_its_template_default() {
        const DEFAULTED: &str = "<subform name=\"A\"><field name=\"F\"><value><text>none given\
                                 </text></value></field></subform>";
        let (_, outline) = merged(DEFAULTED, Some("<A><G>unbound</G></A>"));
        assert_eq!(outline, "A[0] (Record)\n  F[0] = \"none given\"\n");
        let (form, outline) = merged(DEFAULTED, None);
        assert!(form.is_empty_merge());
        assert_eq!(outline, "A[0]\n  F[0] = \"none given\"\n");
    }

    /// Page 182's default stands only where the data does not fill the field: a bound data
    /// value's content is the field's (page 180), the default notwithstanding.
    #[test]
    fn a_bound_value_outranks_the_default() {
        let (_, outline) = merged(
            "<subform name=\"A\"><field name=\"F\"><value><integer>7</integer></value></field>\
             </subform>",
            Some("<A><F>12</F></A>"),
        );
        assert_eq!(outline, "A[0] (Record)\n  F[0] = \"12\" (Direct)\n");
    }

    /// The node budget (principle 3): nested `initial` counts that compound past
    /// [`MAX_FORM_NODES`] stop the merge rather than the machine.
    #[test]
    fn compounding_initial_counts_stop_at_the_budget() {
        let tree = parse(
            b"<template><subform name=\"r\"><subform name=\"a\"><occur initial=\"100000\"/>\
              <subform name=\"b\"><occur initial=\"100000\"/></subform></subform></subform>\
              </template>",
        )
        .expect("XML");
        let template = Template::read(&tree, 0);
        assert_eq!(
            FormDom::merge(&template, None, &MergeOptions::default()).map(|f| f.len()),
            Err(MergeError::TooLarge)
        );
    }

    /// The same budget counts a trial instance greedy matching makes and then discards: here
    /// the one trial of `s` would hold 600 × 600 instances its `min` counts owe and bind nothing,
    /// and the merge stops rather than build them to find that out.
    #[test]
    fn a_discarded_trial_counts_against_the_budget() {
        let tree = parse(
            b"<template><subform name=\"r\"><subform name=\"s\"><occur min=\"0\" max=\"1\"/>\
              <subform name=\"t\"><occur min=\"600\"/><subform name=\"u\"><occur min=\"600\"/>\
              </subform></subform></subform></subform></template>",
        )
        .expect("XML");
        let template = Template::read(&tree, 0);
        let text = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                    <xfa:data><r><x>1</x></r></xfa:data></xfa:datasets>";
        let data = parse(text.as_bytes()).expect("XML");
        let datasets = Datasets::new(text.to_owned(), data, 0);
        assert_eq!(
            FormDom::merge(&template, Some(&datasets), &MergeOptions::default()).map(|f| f.len()),
            Err(MergeError::TooLarge)
        );
    }

    const XDP_DATA: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                            <xfa:data><root><section><line-item>item1</line-item></section>\
                            <section><line-item>item2</line-item></section></root></xfa:data>\
                            </xfa:datasets>";

    /// Page 172: the root subform's `mergeMode="matchTemplate"` asks for the newer method, whose
    /// bindings differ from `consumeData`'s throughout (pages 175, 185 and 200), so the merge
    /// refuses it by name rather than bind it as `consumeData`. The template is Example 4.63's
    /// second (pages 201–202).
    #[test]
    fn match_template_mode_is_refused_by_name() {
        let section = "<subform name=\"section\"><occur min=\"0\" max=\"-1\"/>\
                       <bind match=\"dataRef\" ref=\"$.section[*]\"/><field name=\"line-item\"/>\
                       </subform>";
        let xdp = format!(
            "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template>\
             <subform name=\"root\" mergeMode=\"matchTemplate\">{section}{section}</subform>\
             </template>{XDP_DATA}</xdp:xdp>"
        );
        let refused = FormDom::from_xdp(xdp.as_bytes()).expect_err("refused");
        assert_eq!(refused, MergeError::MergeMode("matchTemplate".to_owned()));
        assert!(refused.to_string().contains("matchTemplate"), "{refused}");
        // `consumeData` stated outright is page 172's default and merges as Example 4.63's first.
        let consume = xdp.replace("matchTemplate", "consumeData");
        assert_eq!(
            FormDom::from_xdp(consume.as_bytes())
                .expect("merges")
                .bound(),
            5
        );
    }

    /// Page 847 lists two values for `mergeMode`, and a value outside them is named rather than
    /// read as either; page 991 has the attribute ignored on every subform but the root.
    #[test]
    fn merge_mode_is_read_from_the_root_subform_alone() {
        let mode = |template: &str| {
            let tree = parse(template.as_bytes()).expect("XML");
            MergeMode::read(&tree, 0)
        };
        assert_eq!(
            mode("<template><subform/></template>"),
            MergeMode::ConsumeData
        );
        assert_eq!(
            mode("<template><subform mergeMode=\"matchTemplate\"/></template>"),
            MergeMode::MatchTemplate
        );
        assert_eq!(
            mode("<template><subform mergeMode=\"both\"/></template>"),
            MergeMode::Unlisted("both".to_owned())
        );
        assert_eq!(
            mode(
                "<template><subform name=\"r\"><subform mergeMode=\"matchTemplate\"/></subform>\
                 </template>"
            ),
            MergeMode::ConsumeData
        );
        let unlisted = FormDom::from_xdp(b"<template><subform mergeMode=\"both\"/></template>");
        assert_eq!(
            unlisted.err(),
            Some(MergeError::MergeMode("both".to_owned()))
        );
    }

    /// Page 531: a config `record` element nominates the data groups that are records, which
    /// changes which group the root subform binds (page 182); this merge does not carry the rule
    /// out, so it records it under `config` and merges the data as loaded.
    #[test]
    fn a_config_that_nominates_records_is_declined() {
        let form = FormDom::from_xdp(
            b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><config><present><common><data>\
              <record>section</record></data></common></present></config><template>\
              <subform name=\"root\"><field name=\"x\"/></subform></template></xdp:xdp>",
        )
        .expect("merges");
        let [declined] = form.declined() else {
            panic!("{:?}", form.declined());
        };
        assert_eq!(declined.container, "config");
        assert!(declined.reason.contains("record"), "{}", declined.reason);
    }

    /// Page 531: with no `record` element the data loader takes the first data group as the one
    /// record, so a second data group under `xfa:data` is not a record left unmerged, and nothing
    /// is declined for it.
    #[test]
    fn further_data_groups_are_not_further_records() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"x\"/></subform>",
            Some("<a><x>1</x></a><b><x>2</x></b>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  x[0] = \"1\" (Direct)\n");
        assert_eq!(form.declined(), &[]);
    }

    /// The bytes entry point reads a whole XDP, `datasets` optional.
    #[test]
    fn from_xdp_merges_with_and_without_data() {
        let with = FormDom::from_xdp(
            b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template>\
              <subform name=\"r\"><field name=\"x\"/></subform></template>\
              <xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
              <r><x>1</x></r></xfa:data></xfa:datasets></xdp:xdp>",
        )
        .expect("merges");
        assert_eq!(with.bound(), 2);
        let without =
            FormDom::from_xdp(b"<template><subform name=\"r\"/></template>").expect("merges");
        assert!(without.is_empty_merge());
        assert!(matches!(
            FormDom::from_xdp(b"<form/>"),
            Err(MergeError::Unread(_))
        ));
    }

    /// `from_xdp` is the entry for bytes nobody has checked, so it holds the packet bound itself
    /// and refuses by name before reading (2489-Z08).
    #[test]
    fn an_xdp_past_the_bound_is_refused_before_it_is_read() {
        let bytes = vec![b' '; crate::MAX_PACKET_BYTES + 1];
        assert!(matches!(
            FormDom::from_xdp(&bytes),
            Err(MergeError::Unread(crate::PacketError::TooLarge {
                packet: "XDP",
                bytes: _,
            }))
        ));
    }
}
