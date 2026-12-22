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
//!   `dataRef` (a SOM expression naming the data, which may name a node already bound, binds a
//!   node of its container's kind, and makes the node it names, with its absent ancestors,
//!   where it matches nothing: page 199; an unqualified one is searched up the data tree by
//!   page 114's order, and `parent` climbs by page 103's);
//! - **attributes matched** (page 202's step 3): once the walk is done, a field or exclusion
//!   group still unbound binds an attribute of a data value named as it is — the data loader
//!   makes each attribute in the document range a data value (pages 126 and 134–135), and every
//!   earlier step ignores them (page 181);
//! - **a `subformSet`'s relation** (pages 349–353): `ordered` as a nameless subform, `choice` the
//!   member whose data comes first, `unordered` the members that match data first, in data
//!   order;
//! - **a field's default** (page 182): a field the data does not fill — unbound, or every field of
//!   an empty merge — takes the content of its template `value` (ADR 4412).
//! - **bind to properties** (step 5, pages 210–213; ADR 7549): after step 4 in each record's pass,
//!   a `setProperty` copies a data value into a property of its own object, and a field's
//!   `bindItems` makes its items from a set of data nodes (`merge/properties.rs`).
//!
//! **The merge runs no script, at any level.** `presence` is the template's, restricted by the
//! containers each node is inside (page 68's inheritance): page 68 says it leaves data binding
//! alone, and an `initialize` script that would change it runs after the merge (page 388) and
//! only at a script level that runs scripts — `off`, the default, runs none (`doc/todo/78`
//! section 5). [`FormDom::unrun_initializers`] counts the instances whose template states an
//! `initialize` event and that are not inactive, which is what a window says did not run.
//!
//! What a later slice owes, by name, is in `doc/todo/78` section 4a; where a template reaches
//! one of those constructions the merge records it in [`FormDom::declined`] rather than
//! guessing.
//!
//! **What the form states outside its containers** ([`MergeOptions`]) is read too. Page 172 has
//! the root subform's `mergeMode` choose the algorithm, `consumeData` by default; page 847 lists
//! `matchTemplate` as its one other value, and page 991 has the attribute ignored on any other
//! subform. `matchTemplate` (ADR 9503) changes every automatic binding of the form: only a direct
//! match binds (page 175), a data node is made with default content where none matches directly
//! (page 185), a field or exclusion group may bind a data value a node under another parent
//! subform binds (page 200), and the Data DOM is not re-normalised (page 203). Two places where
//! the standard's sentences part are declined by name — a subform whose direct match another
//! node binds (page 200 states re-binding for fields and exclusion groups alone), and an
//! instance past the minimum whose explicit reference names data another container binds (page
//! 349 against Example 4.63) — and reach through relational data by a data description (pages
//! 199 and 988) is not followed, no data description being read. A value page 847 does not list
//! is refused by name ([`MergeError::MergeMode`])
//! (ADR 7181). The config packet's extended mapping rules this program does not carry out (pages
//! 508–509, [`crate::config::Config::unfollowed`]) — a start node among them — are recorded in
//! [`FormDom::declined`] under the name `config`, the merge going ahead over the data as loaded
//! without them.
//!
//! **Records** ([`crate::config::Records`], ADR 7501). The config's `record` element nominates the
//! data groups that are records, by level or by element type (pages 531–532), and its `range`
//! the record numbers processed (page 530); with neither, page 136 has the data loader take the
//! first data group as the one record, the others supplying data only where something reaches
//! outside it. Page 243's cycle merges each processed record in turn, in document order, each
//! into a new Form DOM: the root subform binds the record (page 182), `$record` names it
//! (page 92), and the walk and page 202's step 3 run over it. The data is loaded all at once,
//! page 903's default, so every record and every global is resident throughout. The Form DOMs
//! are held in one [`FormDom`], each its own root ([`FormDom::roots`]). A `global` field the
//! record cannot fill binds a data value no deeper than a record and inside none, the data
//! read as flat, and of several such the one whose index is the record's number (pages 176 and
//! 246–247).
//!
//! **Budgets** (principle 3). A template's nesting is bounded by `xml::MAX_DEPTH` and its
//! elements by `xml::MAX_ELEMENTS`, but `occur` multiplies: nested `initial` counts compound
//! (page 340), so [`MAX_FORM_NODES`] bounds the instances made, and the walk keeps its own stack
//! rather than the call stack. A trial instance greedy matching makes and then discards counts
//! against the same bound, so the work a merge does is bounded and not only what it keeps; and a
//! trial kept has bound a data node, so a run of them ends with the data.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::config::{AdjustData, Config, RecordRule, Records};
use super::datasets::Datasets;
use super::template::{Bind, Class, Container, Presence, Relation, Template};
use super::xml::{self, Tree};
use crate::PacketError;

mod properties;
mod renormalise;

pub use properties::{BoundItems, Property};
pub(crate) use renormalise::DataDom;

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
    /// The root subform states a `mergeMode` that is neither of the two XFA 3.3 page 847 lists,
    /// so it names no algorithm (ADR 7181).
    #[error(
        "the root subform states mergeMode=\"{0}\", which is neither consumeData nor \
         matchTemplate (XFA 3.3 page 847)"
    )]
    MergeMode(String),
}

/// The algorithm the root subform's `mergeMode` names (XFA 3.3 pages 172 and 847).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MergeMode {
    /// A data node binds one form node by name, by a direct or a scope match; the default.
    #[default]
    ConsumeData,
    /// Page 172's newer, more restrictive method: direct matches alone, a data node made where
    /// none matches, and a value shared across parent subforms (pages 175, 185 and 200;
    /// ADR 9503).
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
    /// Which data groups are records and which are processed, as the config packet states them
    /// ([`crate::config::Config::records`]; pages 530–531).
    pub records: Records,
    /// Whether the Data DOM is re-normalised after binding, as the config packet's `adjustData`
    /// states it ([`crate::config::Config::adjust_data`]; pages 203 and 891).
    pub adjust_data: AdjustData,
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
    /// A `dataRef`'s data (page 199): a node the data holds, or one the merge made where the
    /// reference matched nothing.
    Explicit,
    /// An attribute of a data value named as the field or exclusion group, matched once every
    /// earlier step left the node unbound (page 202's step 3).
    Attribute,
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
    /// The data node it binds: an element of the `datasets` packet, a node the merge made, or
    /// an attribute (ADR 7437).
    pub(crate) data: Option<DataNode>,
    /// How it found that data.
    pub(crate) matched: Option<Matched>,
    /// Its effective `presence`: the template's, restricted by every container it is inside
    /// (page 68, [`Presence::within`]).
    pub(crate) presence: Presence,
    /// The content of the data value it binds, which page 180 copies to the form node, or the
    /// template's default where the data does not fill it (page 182).
    pub(crate) value: Option<String>,
    /// The properties step 5's `setProperty` copied data into (page 211), in document order.
    pub(crate) properties: Vec<Property>,
    /// A field's `items` step 5's `bindItems` made from data (page 212).
    pub(crate) items: Option<BoundItems>,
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
    /// Its effective `presence`: the template's, restricted by every container it is inside
    /// (page 68, [`Presence::within`]).
    pub presence: Presence,
    /// Its value: its data value's content (page 180), or the template's default where the data
    /// does not fill it (page 182). A `setProperty` targeting `value` (page 211) is among
    /// `properties`, not here.
    pub value: Option<&'a str>,
    /// The properties step 5's `setProperty` copied data into (page 211), in document order.
    pub properties: &'a [Property],
    /// A field's `items` step 5's `bindItems` made from data (page 212), which replace the
    /// template's.
    pub items: Option<&'a BoundItems>,
}

/// The Form DOM a merge built: one for each record merged, in record order (page 243).
#[derive(Debug, Clone)]
pub struct FormDom {
    nodes: Vec<FormNode>,
    /// The Data DOM as the merge left it: the nodes it made and the nodes re-normalisation moved.
    data_dom: DataDom,
    /// Each record's Form DOM root, in record order; the one root of an empty merge.
    roots: Vec<usize>,
    empty: bool,
    declined: Vec<Declined>,
    unrun_initializers: usize,
    /// The properties step 5's `setProperty` copied into each `draw` (page 211), by the Form DOM
    /// node it is placed in and the draw's template index.
    draw_properties: HashMap<(usize, usize), Vec<Property>>,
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
        if let MergeMode::Unlisted(stated) = &options.mode {
            return Err(MergeError::MergeMode(stated.clone()));
        }
        let data = datasets
            .and_then(|datasets| Data::new(datasets.tree(), datasets.data()?, &options.records));
        let bare_data = datasets.and_then(|datasets| {
            let root = datasets.data()?;
            datasets
                .tree()
                .get(root)?
                .children
                .is_empty()
                .then_some(root)
        });
        let mut declined = Vec::new();
        if let Some(unfollowed) = &options.unfollowed {
            declined.push(Declined {
                container: "config".to_owned(),
                reason: unfollowed.clone(),
            });
        }
        // Page 530: a record whose number the range does not list is not processed. A range
        // listing none of the data's records leaves nothing to merge with, which is an empty
        // merge, said out loud.
        let data = data.filter(|data| {
            let any = data.records.is_empty() || !data.processed.is_empty();
            if !any {
                declined.push(Declined {
                    container: "config".to_owned(),
                    reason: NO_RECORD_IN_RANGE.to_owned(),
                });
            }
            any
        });
        let mut merge = Merge::new(template, data);
        merge.match_template = options.mode == MergeMode::MatchTemplate;
        merge.declined = declined;
        merge.adjust_data = options.adjust_data.clone();
        merge.bare_data = bare_data;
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
        let config = Config::read(&tree);
        let options = MergeOptions {
            mode: MergeMode::read(&tree, template),
            unfollowed: config.unfollowed(),
            records: config.records().clone(),
            adjust_data: config.adjust_data().clone(),
        };
        let (template, _) = Template::read_in_views(&tree, template, config.views());
        let datasets = tree.first("datasets");
        let datasets = datasets.map(|at| {
            // not a repair: the text is held only for a writer's splice, which a merge never
            //   makes; the elements were parsed from the bytes themselves.
            let text = String::from_utf8_lossy(bytes).into_owned();
            Datasets::new(text, tree, at)
        });
        Self::merge(&template, datasets.as_ref(), &options)
    }

    /// Each record's Form DOM root, in record order (page 243): one for a merge of one record or
    /// an empty merge. The layout processor lays out the first.
    #[must_use]
    pub fn roots(&self) -> &[usize] {
        &self.roots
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
            properties: &node.properties,
            items: node.items.as_ref(),
        })
    }

    /// The properties step 5's `setProperty` copied data into (page 211) for the `draw` at
    /// template index `draw` placed in the Form DOM node `form`, in document order.
    #[must_use]
    pub fn draw_properties(&self, form: usize, draw: usize) -> &[Property] {
        self.draw_properties
            .get(&(form, draw))
            .map_or(&[], Vec::as_slice)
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

    /// How many of its nodes the binding steps bound to data (pages 181–202): a node
    /// re-normalisation made for a container the data held none for (page 210) is not counted.
    #[must_use]
    pub fn bound(&self) -> usize {
        self.nodes.iter().filter(|node| node.data.is_some()).count()
    }

    /// The Data DOM as the merge left it, for the `datasets` writer.
    pub(crate) fn data_dom(&self) -> &DataDom {
        &self.data_dom
    }

    /// The data node the form node at `at` binds once re-normalisation is done: the binding
    /// steps' node, or the one re-normalisation made for it (page 210).
    pub(crate) fn data_of(&self, at: usize) -> Option<DataNode> {
        self.data_dom
            .renormalised
            .get(&at)
            .copied()
            .or_else(|| self.nodes.get(at)?.data)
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

    /// How many instances' template states an `initialize` event, an inactive one's left out: the
    /// scripts page 388 runs after the merge, which at script level `off` do not run, so what they
    /// would set — a `presence`, a value, an instance count — stays as the template and the data
    /// left it. Page 68 suppresses an inactive container's events at every level, its own
    /// presence or one it inherits, so those are no script the level withheld.
    #[must_use]
    pub fn unrun_initializers(&self) -> usize {
        self.unrun_initializers
    }

    /// The Form DOM as text, one line a node in Form DOM order, indented two spaces a level:
    /// its name (its class where it has none) and instance, the value its data gave it, how it
    /// was bound, and a `presence` other than `visible`; each record's Form DOM in record
    /// order. What a test compares against XFA 3.3's figures, and what a census dumps.
    #[must_use]
    pub fn outline(&self, template: &Template) -> String {
        let mut out = String::new();
        // A stack: the last root pushed is the first written, so the roots go on in reverse.
        let mut pending: Vec<(usize, usize)> = self.roots.iter().rev().map(|&at| (at, 0)).collect();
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
struct Created {
    /// The data group it was made under.
    parent: DataNode,
    /// The name the reference's step gave it.
    name: String,
    /// Whether it is a data group rather than a data value.
    group: bool,
}

/// What a data node gives the form node bound to it (page 180).
enum Content {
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
struct Data<'a> {
    tree: &'a Tree,
    /// `xfa:data`.
    root: usize,
    /// Every record, in document order, a record's number its position (pages 136 and 531).
    records: Vec<usize>,
    /// The numbers of the records processed, in document order (page 530).
    processed: Vec<usize>,
    /// How many levels below `xfa:data` the records are; global data is no deeper (page 176).
    record_depth: usize,
    /// The current record's number.
    number: usize,
    /// The current record (page 182); none where the data holds no record, whose values
    /// directly under `xfa:data` are still global data (page 176).
    record: Option<usize>,
    /// Each global data value by name, in document order, built when a global field first
    /// seeks one.
    globals: Option<HashMap<&'a str, Vec<usize>>>,
    /// Each element's parent, for the namespace an attribute's prefix names.
    parents: Vec<Option<usize>>,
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
    taken: Vec<DataNode>,
    /// The nodes explicit data references (page 199) and re-normalisation (page 210) made, in the
    /// order made.
    created: Vec<Created>,
    /// The packet's elements re-normalisation moved, each with its new parent (pages 206–209).
    moved: HashMap<usize, DataNode>,
    /// Every node appended to a data group's children, made or moved there, with that group, in
    /// the order appended: what the Data DOM's order is after the packet's own (pages 207–210).
    appends: Vec<(DataNode, DataNode)>,
    /// Each data group's children by name, built when a group is first searched.
    by_name: HashMap<usize, HashMap<&'a str, Vec<usize>>>,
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
    cursors: HashMap<(usize, &'a str, bool), usize>,
    /// [`Self::cursors`] for `by_attribute`'s lists.
    attribute_cursors: HashMap<(usize, &'a str), usize>,
    /// Under `matchTemplate`, each Form DOM parent with the data nodes bound under it: page 200
    /// excludes a bound data node only from the nodes of the same parent subform.
    shared: HashSet<(usize, DataNode)>,
}

#[cfg(test)]
thread_local! {
    /// How many entries of a `by_name` or `by_attribute` list the merge on this thread has
    /// inspected: the instrument X01's test counts the search's work with (ADR 7885).
    static INSPECTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one inspected list entry, in a test build.
fn inspected() {
    #[cfg(test)]
    INSPECTED.with(|count| count.set(count.get().saturating_add(1)));
}

impl<'a> Data<'a> {
    /// The data under `root`, `xfa:data`, for a merge; none where `xfa:data` holds no element,
    /// a merge that uses no data (page 172). Data with no record is still data: page 176's
    /// global data is any data value inside no record and no lower than one, which a value
    /// directly under `xfa:data` is whether or not a record stands beside it.
    fn new(tree: &'a Tree, root: usize, stated: &Records) -> Option<Self> {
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
            consumed: vec![false; tree.elements.len()],
            consumed_other: HashSet::new(),
            taken: Vec::new(),
            created: Vec::new(),
            moved: HashMap::new(),
            appends: Vec::new(),
            by_name: HashMap::new(),
            by_attribute: HashMap::new(),
            cursors: HashMap::new(),
            attribute_cursors: HashMap::new(),
            shared: HashSet::new(),
        })
    }

    /// Whether `node` is a data group rather than a data value. An attribute is always a value.
    fn is_group(&self, node: DataNode) -> bool {
        match node {
            DataNode::Element(at) => element_is_group(self.tree, at),
            DataNode::Created(at) => self.created.get(at).is_some_and(|c| c.group),
            DataNode::Attribute { .. } => false,
        }
    }

    /// The node's name: an element's local name, a created node's step, an attribute's local
    /// name.
    fn name(&self, node: DataNode) -> Option<&str> {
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
    fn content(&self, node: DataNode) -> Content {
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
    fn children(&self, node: DataNode) -> Vec<DataNode> {
        let mut children: Vec<DataNode> = match node {
            DataNode::Element(at) => self
                .tree
                .get(at)
                .map_or_default(|e| e.children.iter().copied().map(DataNode::Element).collect()),
            DataNode::Created(_) | DataNode::Attribute { .. } => Vec::new(),
        };
        children.extend(self.created_under(node));
        children
    }

    /// The nodes the merge made under `node`, in the order made.
    fn created_under(&self, node: DataNode) -> impl Iterator<Item = DataNode> + '_ {
        self.created
            .iter()
            .enumerate()
            .filter(move |(_, c)| c.parent == node)
            .map(|(at, _)| DataNode::Created(at))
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
                Some(prefix) => self
                    .tree
                    .namespace(element, prefix, &self.parents)
                    .is_some_and(|name| !OUTSIDE_THE_DOCUMENT_RANGE.contains(&name)),
            };
            loaded.then_some(node)
        })
    }

    /// The first loaded attribute named `name` of a data value that is a child of `group`, not
    /// yet consumed: what page 202's step 3 binds. A made group holds no element, so no
    /// attribute.
    fn free_attribute(&mut self, group: DataNode, name: &str) -> Option<DataNode> {
        let DataNode::Element(group) = group else {
            return None;
        };
        if !self.by_attribute.contains_key(&group) {
            let tree = self.tree;
            let mut map: HashMap<&'a str, Vec<DataNode>> = HashMap::new();
            let values = tree.get(group).map_or_default(|g| g.children.as_slice());
            for &value in values.iter().filter(|&&v| !element_is_group(tree, v)) {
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
        while let Some(&attribute) = named.get(*cursor) {
            inspected();
            if !self.consumed_other.contains(&attribute) {
                return Some(attribute);
            }
            *cursor = cursor.saturating_add(1);
        }
        None
    }

    /// The first child of `group` named `name` and of the kind wanted, not yet consumed.
    ///
    /// The search starts at the group's cursor for the name and kind, so the instances of a
    /// repeatable container together inspect each same-named child once (ADR 8840).
    fn unconsumed(&mut self, group: DataNode, name: &str, want_group: bool) -> Option<DataNode> {
        if let DataNode::Element(group) = group {
            self.by_name_of(group);
            let tree = self.tree;
            if let Some((&key, named)) = self
                .by_name
                .get(&group)
                .and_then(|children| children.get_key_value(name))
            {
                let cursor = self.cursors.entry((group, key, want_group)).or_insert(0);
                while let Some(&child) = named.get(*cursor) {
                    inspected();
                    // not a repair: an index outside the data tree names no node, so it is never
                    //   free to bind.
                    if !self.consumed.get(child).copied().unwrap_or(true)
                        && element_is_group(tree, child) == want_group
                    {
                        return Some(DataNode::Element(child));
                    }
                    *cursor = cursor.saturating_add(1);
                }
            }
        }
        self.created_under(group).find(|&child| {
            !self.is_consumed(child)
                && self.is_group(child) == want_group
                && self.name(child) == Some(name)
        })
    }

    /// The children of the packet's element `group` by name, built when the group is first
    /// searched.
    fn by_name_of(&mut self, group: usize) -> &HashMap<&'a str, Vec<usize>> {
        let tree = self.tree;
        self.by_name.entry(group).or_insert_with(|| {
            let mut map: HashMap<&'a str, Vec<usize>> = HashMap::new();
            if let Some(element) = tree.get(group) {
                for &child in &element.children {
                    if let Some(c) = tree.get(child) {
                        map.entry(c.local.as_str()).or_default().push(child);
                    }
                }
            }
            map
        })
    }

    /// Under `matchTemplate`, the first child of `group` named `name`, of the kind wanted, that
    /// no node under the Form DOM parent `parent` binds (page 200). A linear search: only a
    /// field or an exclusion group binds through it, and those do not repeat (pages 337–338).
    fn free_under_parent(
        &mut self,
        parent: usize,
        group: DataNode,
        name: &str,
        want_group: bool,
    ) -> Option<DataNode> {
        if let DataNode::Element(at) = group {
            self.by_name_of(at);
            let tree = self.tree;
            let shared = &self.shared;
            let found = self.by_name.get(&at).and_then(|children| {
                children.get(name)?.iter().copied().find(|&child| {
                    inspected();
                    element_is_group(tree, child) == want_group
                        && !shared.contains(&(parent, DataNode::Element(child)))
                })
            });
            if found.is_some() {
                return found.map(DataNode::Element);
            }
        }
        self.created_under(group).find(|&child| {
            self.is_group(child) == want_group
                && self.name(child) == Some(name)
                && !self.shared.contains(&(parent, child))
        })
    }

    /// Whether `group` has a child named `name` of the kind wanted, bound or not.
    fn any_named(&mut self, group: DataNode, name: &str, want_group: bool) -> bool {
        if let DataNode::Element(at) = group {
            let tree = self.tree;
            if self.by_name_of(at).get(name).is_some_and(|named| {
                named
                    .iter()
                    .any(|&child| element_is_group(tree, child) == want_group)
            }) {
                return true;
            }
        }
        self.created_under(group)
            .any(|child| self.is_group(child) == want_group && self.name(child) == Some(name))
    }

    fn consume(&mut self, node: DataNode) {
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
    fn give_back(&mut self, kept: usize, created: usize) {
        let mut freed_from_the_packet = false;
        for node in self.taken.drain(kept..) {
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
                DataNode::Created(_) => {
                    self.consumed_other.remove(&node);
                }
            }
        }
        // A cursor stands past bound entries only, and a freed one may be behind it.
        if freed_from_the_packet {
            self.cursors.clear();
            self.attribute_cursors.clear();
        }
        self.created.truncate(created);
        self.appends
            .retain(|(node, _)| !matches!(node, DataNode::Created(at) if *at >= created));
    }

    fn is_consumed(&self, node: DataNode) -> bool {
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
    fn enter(&mut self, number: usize) {
        if let Some(&record) = self.records.get(number) {
            self.number = number;
            self.record = Some(record);
        }
        let made = self.created.len();
        self.give_back(0, made);
    }

    /// The record `offset` records after the current one, before it where negative: what
    /// `$record[n]` names (page 247).
    fn adjacent(&self, offset: isize) -> Option<usize> {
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
    fn global(&mut self, name: &str) -> Option<DataNode> {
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
    /// `with_attributes` (page 181), then its children.
    fn named(&self, node: DataNode, name: &str, with_attributes: bool) -> Vec<DataNode> {
        let mut named: Vec<DataNode> = match node {
            DataNode::Element(element) if with_attributes => self
                .attributes(element)
                .filter(|&attribute| self.name(attribute) == Some(name))
                .collect(),
            _ => Vec::new(),
        };
        if let DataNode::Element(element) = node {
            let children = self
                .tree
                .get(element)
                .map_or_default(|e| e.children.as_slice());
            named.extend(
                children
                    .iter()
                    .copied()
                    .filter(|&child| self.tree.get(child).is_some_and(|c| c.local == name))
                    .map(DataNode::Element),
            );
        }
        named.extend(
            self.created_under(node)
                .filter(|&child| self.name(child) == Some(name)),
        );
        named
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
    fn unqualified_start(&self, scope: DataNode, name: &str, with_attributes: bool) -> DataNode {
        let mut at = Some(scope);
        while let Some(node) = at {
            if !self.named(node, name, with_attributes).is_empty() {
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
    fn climb(&self, node: DataNode) -> Result<DataNode, &'static str> {
        if node == DataNode::Element(self.root) {
            return Err(OUTSIDE_THE_DATA);
        }
        self.parent_of(node).ok_or(OUTSIDE_THE_DATA)
    }

    /// Makes a data node under `parent`, after its other children (pages 199 and 210), with
    /// default properties.
    fn create(&mut self, parent: DataNode, name: &str, group: bool) -> DataNode {
        let at = self.created.len();
        self.created.push(Created {
            parent,
            name: name.to_owned(),
            group,
        });
        self.appends.push((DataNode::Created(at), parent));
        DataNode::Created(at)
    }

    /// Forgets every node made after the first `kept`, none of which a binding has taken.
    fn forget_made(&mut self, kept: usize) {
        self.created.truncate(kept);
        self.appends
            .retain(|(node, _)| !matches!(node, DataNode::Created(at) if *at >= kept));
    }

    /// The data group `node` is a child of in the Data DOM as it now stands: an element's
    /// parent in the packet unless re-normalisation moved it, a made node's own, an attribute's
    /// element.
    fn parent_of(&self, node: DataNode) -> Option<DataNode> {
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
    fn relocate(&mut self, at: usize, parent: DataNode) {
        self.moved.insert(at, parent);
        self.appends.push((DataNode::Element(at), parent));
    }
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
fn element_is_group(tree: &Tree, at: usize) -> bool {
    let Some(element) = tree.get(at) else {
        return false;
    };
    match element.attribute("dataNode") {
        Some("dataGroup") => true,
        Some("dataValue") => false,
        _ => !element.children.is_empty() && element.text.trim().is_empty(),
    }
}

/// Whether a container binds a data group rather than a data value: a subform or a subform set
/// does, a field a data value — save a multiple-selection choice list, which binds a data group
/// of its values (page 198) — and an exclusion group a data value (page 196).
fn binds_a_group(c: &Container) -> bool {
    match c.class {
        Class::Subform | Class::SubformSet => true,
        Class::Field => {
            matches!(&c.ui, Some((ui, Some(open))) if ui == "choiceList" && open == "multiSelect")
        }
        _ => false,
    }
}

/// A `dataRef`'s SOM expression, read: the node it starts from and its steps.
struct Reference<'r> {
    start: DataNode,
    steps: Vec<(&'r str, Index)>,
}

/// Which of the nodes a step of a data reference names it takes.
#[derive(Debug, Clone, Copy)]
enum Index {
    /// No index: the first, as `[0]`.
    First,
    /// `[n]`: the `n`-th, from 0.
    At(usize),
    /// `[*]`: every one.
    Every,
}

/// The steps of a SOM expression's `rest`, its part after the node it starts from: each a name
/// with its index. `..`, a class, or a step with no name is grammar not followed.
fn steps(rest: &str) -> Result<Vec<(&str, Index)>, &'static str> {
    if rest.contains("..") {
        return Err(OUTSIDE_THE_GRAMMAR);
    }
    let mut steps = Vec::new();
    for step in rest.split('.') {
        let (name, index) = match step.split_once('[') {
            Some((name, index)) => (
                name,
                match index.strip_suffix(']').ok_or(OUTSIDE_THE_GRAMMAR)?.trim() {
                    "*" => Index::Every,
                    // An index that is not a whole number is outside the grammar named.
                    index => Index::At(index.parse().map_err(|_| OUTSIDE_THE_GRAMMAR)?),
                },
            ),
            None => (step, Index::First),
        };
        // A step names a node by its XML name, which starts with a letter or `_`: anything
        // else (`#` for a class, an empty step, a `$` or `!` inside) is grammar not followed.
        // `parent` is a property and not a list of nodes, so an index on it is too.
        if !name.starts_with(|c: char| c.is_alphabetic() || c == '_')
            || (name == PARENT && !matches!(index, Index::First))
        {
            return Err(OUTSIDE_THE_GRAMMAR);
        }
        steps.push((name, index));
    }
    Ok(steps)
}

/// The step that climbs: "every object except the xfa object has a property called parent",
/// and naming it in a SOM expression goes "back up the tree one level" (XFA 3.3 page 103).
const PARENT: &str = "parent";

/// What follows `head` in `reference` where `head` is its whole first term: empty where the
/// reference is `head` alone, and `.rest` where more follows; `None` where it does not start so.
fn after<'r>(reference: &'r str, head: &str) -> Option<&'r str> {
    let rest = reference.strip_prefix(head)?;
    (rest.is_empty() || rest.starts_with('.')).then_some(rest)
}

/// The steps of what [`after`] answered: none for a head alone, else those after its dot.
fn steps_after(rest: &str) -> Result<Vec<(&str, Index)>, &'static str> {
    match rest.strip_prefix('.') {
        None if rest.is_empty() => Ok(Vec::new()),
        None => Err(OUTSIDE_THE_GRAMMAR),
        Some(rest) => steps(rest),
    }
}

/// A `dataRef` in SOM grammar the merge does not follow (page 199).
const OUTSIDE_THE_GRAMMAR: &str = "a data reference in SOM grammar this merge does not follow \
                                   (`..`, a class, an index on `parent`, or a step with no \
                                   name; page 199)";

/// A `bind match="dataRef"` stating no `ref`.
const NO_REFERENCE: &str = "a `bind` whose match is `dataRef` and which states no `ref`, so no \
                            SOM expression names its data (page 199)";

/// A relative `dataRef` with no data group bound above its container to be relative to. Where
/// there is data the root subform binds the record whatever it is named (page 182), so every
/// container has one; the case is answered by name rather than as an empty resolution.
const NO_SCOPE: &str = "a relative data reference (`$.` or an unqualified name) under no bound \
                        data group, so the search pages 114 and 199 start from has no start";

/// A `dataRef` naming data nodes, none of them of the kind its container binds.
const OF_THE_OTHER_KIND: &str = "a data reference naming only data nodes of the other kind (a \
                                 data value for a subform, a data group for a field): page 199 \
                                 binds a node \"of the appropriate type\" and makes one where \
                                 none matches, and a node made beside a same-named one of the \
                                 other kind would take an index among them that the page does \
                                 not state";

/// A `dataRef` matching nothing that climbs by `parent` out of a node it would make.
const CLIMBS_OUT_OF_A_MADE_NODE: &str = "a data reference matching nothing that climbs by \
                                         `parent` (page 103) out of a node it would make: page \
                                         199 makes the node an expression names, and a step \
                                         after the climb names one beside the node just made";

/// A `dataRef` rooted outside `xfa.datasets.data`.
const OUTSIDE_THE_DATA: &str = "a data reference to a node outside `xfa.datasets.data`, which \
                                is the only dataset this merge reads (page 199)";

/// A `dataRef` matching nothing whose `[n]` lies past the next instance.
const PAST_THE_NEXT_INSTANCE: &str = "a data reference matching nothing whose `[n]` lies past \
                                      the next instance: page 199 makes the node it names and \
                                      its absent ancestors, and says nothing of the instances \
                                      before it";

/// A subform under `matchTemplate` whose direct match another node already binds.
const GROUP_BOUND_ELSEWHERE: &str = "under matchTemplate, a subform whose direct match is a data \
     group another node already binds: page 200 lets a field or an exclusion group bind data \
     again under another parent subform and states nothing of a subform, so it is left unbound \
     rather than bound again or given a group of its own (XFA 3.3 pages 172, 175 and 200)";

/// An explicit reference under `matchTemplate`, past its container's minimum, naming only data
/// another container's nodes already bind.
const REFERENCE_BOUND_ELSEWHERE: &str = "under matchTemplate, an instance past the minimum whose \
     data reference names only data another container already binds: page 349 drags in no \
     instance for bound data, while Example 4.63 (pages 200–202) shows matchTemplate dragging \
     such instances in, and no sentence states which binding excludes it, so no instance is \
     made";

/// A `$record` reference over data that holds no record.
const NO_RECORD: &str = "a $record reference, and the data holds no record for it to name: page \
                         182's current record is a data group, and the data has none (XFA 3.3 \
                         pages 136, 176 and 182)";

/// A `$record[n]` naming no record of the data.
const NO_SUCH_RECORD: &str = "a $record[n] naming a record before the first or after the last \
                              (XFA 3.3 page 247), under which no node can be made";

const NO_RECORD_IN_RANGE: &str = "its XFA config packet's range lists none of the data's records \
                                  (XFA 3.3 page 530), so no record is processed and the merge \
                                  is empty";

const LATER_RECORDS_NOT_LAID_OUT: &str = "the records after the first are each merged into a \
                                          Form DOM of its own, which the layout does not lay \
                                          out: page 243's cycle lays each out in turn, and page \
                                          531 starts each on a new page";

/// A `dataRef` matching nothing whose path runs through a data value.
const THROUGH_A_DATA_VALUE: &str = "a data reference matching nothing whose path runs through \
                                    a data value: the ancestors page 199 makes are data groups, \
                                    and a data value is not one";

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
    created: usize,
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
    /// Whether the root subform states `mergeMode="matchTemplate"` (page 172).
    match_template: bool,
    nodes: Vec<FormNode>,
    declined: Vec<Declined>,
    /// Every node made, the discarded trial instances among them, which [`MAX_FORM_NODES`]
    /// bounds.
    made_ever: usize,
    /// Whether step 4 runs (page 891's `adjustData`).
    adjust_data: AdjustData,
    /// The node re-normalisation made for each form node the binding steps left unbound
    /// (page 210), by the form node's index.
    renormalised: HashMap<usize, DataNode>,
    /// The packet's `xfa:data` element where it holds no element at all, which an empty merge's
    /// default data is made under (page 172).
    bare_data: Option<usize>,
    /// Step 5's copies into draws (page 211), by Form DOM node and draw.
    draw_properties: HashMap<(usize, usize), Vec<Property>>,
    /// How many copies step 5 has made, which [`properties::MAX_PROPERTY_COPIES`] bounds.
    copies: usize,
    /// The text of each data value the merge made, the default of the first form node bound to
    /// it, which step 5 copies (page 209).
    made_text: HashMap<DataNode, String>,
}

impl<'t, 'd> Merge<'t, 'd> {
    fn new(template: &'t Template, data: Option<Data<'d>>) -> Self {
        Self {
            template,
            data,
            match_template: false,
            nodes: Vec::new(),
            declined: Vec::new(),
            made_ever: 0,
            adjust_data: AdjustData::Renormalise,
            renormalised: HashMap::new(),
            bare_data: None,
            draw_properties: HashMap::new(),
            copies: 0,
            made_text: HashMap::new(),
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
        // Page 243's cycle: each record processed, in document order, into a new Form DOM; an
        // empty merge, and data holding no record, is one Form DOM whose root binds nothing.
        let numbers: Vec<Option<usize>> = match self.data.as_ref() {
            Some(d) if !d.records.is_empty() => d.processed.iter().copied().map(Some).collect(),
            _ => vec![None],
        };
        let mut roots = Vec::new();
        for number in numbers {
            let nodes = self.nodes.len();
            let declined = self.declined.len();
            if let (Some(number), Some(data)) = (number, self.data.as_mut()) {
                data.enter(number);
            }
            let created = self.data.as_ref().map_or(0, |data| data.created.len());
            match self.pass(root) {
                Ok(at) => roots.push(at),
                // Page one is the first record's, so a budget spent by later records leaves it
                // standing and names the records not merged (principle 3).
                Err(MergeError::TooLarge) if !roots.is_empty() => {
                    self.nodes.truncate(nodes);
                    self.declined.truncate(declined);
                    if let Some(data) = self.data.as_mut() {
                        data.give_back(0, created);
                    }
                    // not a repair: only a merge with data makes more than one pass, and each of
                    //   its passes has a record number.
                    let reason = format!(
                        "the records from number {} on are not merged: the Form DOMs before them \
                         reach the bound of {MAX_FORM_NODES} form nodes",
                        number.unwrap_or_default()
                    );
                    self.decline(root, &reason);
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        if roots.len() > 1 {
            self.decline(root, LATER_RECORDS_NOT_LAID_OUT);
        }
        if let (AdjustData::Unlisted(stated), Some(_)) = (&self.adjust_data, &self.data) {
            let reason = format!(
                "its XFA config packet's adjustData states {stated:?}, neither of page 891's 1 \
                 and 0, so the Data DOM is left as the binding steps left it and not \
                 re-normalised (page 203)"
            );
            self.decline(root, &reason);
        }
        let data_dom = if let Some(data) = self.data.as_ref() {
            DataDom::new(data, &self.nodes, &mut self.renormalised)
        } else if let (Some(bare), Some(&root)) = (self.bare_data, roots.first()) {
            self.default_data(root, bare)
        } else {
            DataDom::default()
        };
        // Page 68: an inactive container's events are suppressed, so its `initialize` would not
        // run at any script level and is no script the window may say did not run.
        let unrun_initializers = self
            .nodes
            .iter()
            .filter(|node| node.presence != Presence::Inactive)
            .filter(|node| {
                self.template
                    .get(node.template)
                    .is_some_and(|c| c.events.iter().any(|event| event.activity == "initialize"))
            })
            .count();
        Ok(FormDom {
            nodes: self.nodes,
            data_dom,
            roots,
            empty: self.data.is_none(),
            declined: self.declined,
            unrun_initializers,
            draw_properties: self.draw_properties,
        })
    }

    /// One record's Form DOM (page 243): the root subform bound to the current record whatever
    /// the two are named (pages 182 and 340), its contents merged, then page 202's step 3 over
    /// the nodes it made. Answers the root.
    fn pass(&mut self, root: usize) -> Result<usize, MergeError> {
        let record = self
            .data
            .as_ref()
            .and_then(|data| data.record)
            .map(DataNode::Element);
        let first = self.nodes.len();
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
                    if self.took_existing_data(mark) {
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
        self.match_attributes(first);
        // Page 203: "Re-normalization is not done in matchTemplate mode because it is not
        // necessary", every binding there being a direct match.
        if self.adjust_data == AdjustData::Renormalise && !self.match_template {
            self.renormalise(at);
        }
        self.bind_properties(first);
        Ok(at)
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
    ///
    /// A member is matched by a group of its own name in the nearest bound scope. Page 189 keeps
    /// a group below another group from matching it, and a member that would match only through
    /// its contents, a nameless one or one the data has no group for, is not sought here: the
    /// set then copies no member.
    ///
    /// Each member's first free group is [`Data::unconsumed`]'s, so a choice set repeated over
    /// a list of records searches by cursor rather than rescanning the scope (ADR 8840).
    fn chosen(&mut self, node: usize, members: &[usize]) -> Option<usize> {
        let Some(scope) = self.scopes(node).first().copied() else {
            return members.first().copied();
        };
        let mut first: Option<((bool, usize), usize)> = None;
        for (at, member) in self.free_groups(scope, members) {
            if first.is_none_or(|(earliest, _)| at < earliest) {
                first = Some((at, member));
            }
        }
        first.map(|(_, member)| member)
    }

    /// An unordered set's members: those whose name has an unbound data group in scope first, in
    /// the order of their first such group, and then the rest in template order (page 349).
    fn data_first(&mut self, node: usize, members: Vec<usize>) -> Vec<usize> {
        let Some(scope) = self.scopes(node).first().copied() else {
            return members;
        };
        if self.data.is_none() {
            return members;
        }
        let mut matched = self.free_groups(scope, &members);
        matched.sort_unstable();
        let first: Vec<usize> = matched.iter().map(|&(_, member)| member).collect();
        let rest = members.into_iter().filter(|member| !first.contains(member));
        let mut order = first.clone();
        order.extend(rest);
        order
    }

    /// Each member of `members` whose name has an unbound data group under `scope`, with where
    /// that group stands in Data DOM order: the packet's children first by index, the element
    /// list being in document order, then the merge's made nodes in the order made.
    fn free_groups(&mut self, scope: DataNode, members: &[usize]) -> Vec<((bool, usize), usize)> {
        let Some(data) = self.data.as_mut() else {
            return Vec::new();
        };
        members
            .iter()
            .filter_map(|&member| {
                let name = self.template.get(member)?.name.as_deref()?;
                let at = match data.unconsumed(scope, name, true)? {
                    DataNode::Element(at) => (false, at),
                    DataNode::Created(at) => (true, at),
                    DataNode::Attribute { .. } => return None,
                };
                Some((at, member))
            })
            .collect()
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
        // in, so its contents' matches are not sought. Under `matchTemplate` an instance's
        // contents match only inside the data group it binds (page 175), which an instance
        // bound to none has not got, so no trial can keep one.
        if matches!(c.bind, Bind::DataRef(_)) || self.match_template {
            return Ok(None);
        }
        // Pages 346–347's greedy matching: the full permitted number of instances is matched to
        // the data, an instance's contents' matches included, and whether they match is known
        // only once they are merged; `Task::Trial` settles it.
        let mark = Mark {
            nodes: self.nodes.len(),
            declined: self.declined.len(),
            taken: self.taken(),
            created: self.data.as_ref().map_or(0, |data| data.created.len()),
        };
        self.make(container, Some(parent), made, None, None)
            .map(|at| Some(Made::Trial(at, mark)))
    }

    /// How many data nodes the merge has taken so far.
    fn taken(&self) -> usize {
        self.data.as_ref().map_or(0, |data| data.taken.len())
    }

    /// Whether the trial instance made at `mark` took a data node the data held, which keeps
    /// it (pages 346–347). A node an explicit reference made inside it is not data that
    /// dragged it in: counting one would make a trial of a container whose contents create
    /// their data kept every time, and its next trial too, until `max`.
    fn took_existing_data(&self, mark: Mark) -> bool {
        self.data.as_ref().is_some_and(|data| {
            data.taken
                .get(mark.taken..)
                .is_some_and(|taken| taken.iter().any(|n| !matches!(n, DataNode::Created(_))))
        })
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
            data.give_back(mark.taken, mark.created);
        }
    }

    /// The data `container`'s next instance under `parent` binds, and how; `may_share` lets an
    /// explicit reference take a node already bound (page 200), or make the node it names
    /// (page 199), neither of which past the minimum page 349 allows.
    fn find(
        &mut self,
        parent: usize,
        container: usize,
        may_share: bool,
    ) -> (Option<DataNode>, Option<Matched>) {
        let Some(c) = self.template.get(container) else {
            return (None, None);
        };
        if self.data.is_none() || matches!(c.class, Class::PageSet | Class::PageArea) {
            return (None, None);
        }
        if self.in_short_format_group(parent) || self.in_page_set(parent) {
            return (None, None);
        }
        if let Bind::DataRef(reference) = &c.bind {
            let reference = reference.clone();
            let want_group = binds_a_group(c);
            return match self.resolve(parent, &reference) {
                Ok(named) => {
                    // Page 199: the container binds "any data node of the appropriate type", a
                    // data group for a subform and a data value for a field (page 200), so the
                    // nodes of the other kind are not among its candidates.
                    let found: Vec<DataNode> = self.data.as_ref().map_or_default(|data| {
                        named
                            .iter()
                            .copied()
                            .filter(|&n| data.is_group(n) == want_group)
                            .collect()
                    });
                    if found.is_empty() && !named.is_empty() {
                        self.decline(container, OF_THE_OTHER_KIND);
                        return (None, None);
                    }
                    let pick = self.data.as_ref().and_then(|data| {
                        found
                            .iter()
                            .copied()
                            .find(|&n| !data.is_consumed(n))
                            .or_else(|| may_share.then(|| found.first().copied()).flatten())
                    });
                    // Page 199: a reference matching nothing makes the node it names, with the
                    // ancestors it names that are absent. Past the minimum page 349 drags an
                    // instance in only for data no other node holds, and a node made for it is
                    // not data the document held, so none is made there.
                    if pick.is_none()
                        && self.match_template
                        && self.bound_elsewhere(container, &found)
                    {
                        self.decline(container, REFERENCE_BOUND_ELSEWHERE);
                        return (None, None);
                    }
                    let pick = match pick {
                        None if found.is_empty() && may_share => {
                            match self.create(parent, &reference, want_group) {
                                Ok(made) => made,
                                Err(reason) => {
                                    self.decline(container, reason);
                                    None
                                }
                            }
                        }
                        pick => pick,
                    };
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
        let want_group = binds_a_group(c);
        let global = c.bind == Bind::Global && c.class == Class::Field;
        if self.match_template {
            return self.find_direct(parent, container, &name, may_share);
        }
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
        if global && let Some(at) = self.data.as_mut().and_then(|data| data.global(&name)) {
            // A global data value may bind many fields, so it is not consumed (page 176).
            return (Some(at), Some(Matched::Global));
        }
        (None, None)
    }

    /// A name match under `matchTemplate` (page 172): the direct match alone (page 175: "Only a
    /// direct match is allowed"), and where there is none, page 185's "an appropriate data node
    /// is created and set to default content, ensuring that there is always a direct match". A
    /// field or exclusion group may bind a data value a node under another parent subform
    /// already binds (page 200), and a `global` field with no direct match binds its global
    /// value before one is made — a reading: page 176 sends a global field outside the record
    /// when "the normal matching rules fail", which under this mode they do once nothing is
    /// there to match directly.
    fn find_direct(
        &mut self,
        parent: usize,
        container: usize,
        name: &str,
        may_share: bool,
    ) -> (Option<DataNode>, Option<Matched>) {
        let Some(c) = self.template.get(container) else {
            return (None, None);
        };
        let want_group = binds_a_group(c);
        let shares = matches!(c.class, Class::Field | Class::ExclGroup);
        let global = c.bind == Bind::Global && c.class == Class::Field;
        let Some(scope) = self.direct_scope(parent) else {
            return (None, None);
        };
        let Some(data) = self.data.as_mut() else {
            return (None, None);
        };
        let found = if shares {
            data.free_under_parent(parent, scope, name, want_group)
        } else {
            data.unconsumed(scope, name, want_group)
        };
        if let Some(at) = found {
            data.consume(at);
            data.shared.insert((parent, at));
            return (Some(at), Some(Matched::Direct));
        }
        if !shares && data.any_named(scope, name, want_group) {
            // Page 200 lets a field or an exclusion group bind data again under another parent
            // subform and says nothing of a subform, whose direct match is bound already.
            self.decline(container, GROUP_BOUND_ELSEWHERE);
            return (None, None);
        }
        if global && let Some(at) = data.global(name) {
            return (Some(at), Some(Matched::Global));
        }
        if !may_share {
            return (None, None);
        }
        let made = data.create(scope, name, want_group);
        data.consume(made);
        data.shared.insert((parent, made));
        (Some(made), Some(Matched::Direct))
    }

    /// Whether a data node in `found` is bound to a node of a template container other than
    /// `container`: where page 349 and Example 4.63 part (pages 200–202).
    fn bound_elsewhere(&self, container: usize, found: &[DataNode]) -> bool {
        self.nodes
            .iter()
            .any(|n| n.template != container && n.data.is_some_and(|d| found.contains(&d)))
    }

    /// Whether `parent` is a named exclusion group that took its data in the short format,
    /// whose own fields page 196 leaves unbound.
    fn in_short_format_group(&self, parent: usize) -> bool {
        self.nodes.get(parent).is_some_and(|p| {
            p.data.is_some()
                && self
                    .template
                    .get(p.template)
                    .is_some_and(|t| t.class == Class::ExclGroup)
        })
    }

    /// Page 202's step 3, run once the walk is done: each field or exclusion group still unbound
    /// whose binding is the ordinary one is matched against the attributes of data values named
    /// as it is — never a data group's attribute, and never one a binding already took, an
    /// explicit reference's among them.
    ///
    /// Page 202 does not say which data values' attributes are searched. They are those of the
    /// data values in the scopes its direct match searched, nearest first (page 185's order),
    /// each value's attributes in document order: the reading that matches Example 4.64, where
    /// the `apt` field and the `street` value carrying `apt` sit under the one subform and data
    /// group, and that never reaches data a direct, ancestor or sibling match could not
    /// (ADR 7437).
    fn match_attributes(&mut self, from: usize) {
        if self.data.is_none() {
            return;
        }
        let template = self.template;
        for node in from..self.nodes.len() {
            let Some(n) = self.nodes.get(node) else {
                continue;
            };
            let (Some(parent), None) = (n.parent, n.data) else {
                continue;
            };
            let Some(c) = template.get(n.template) else {
                continue;
            };
            let ordinary = matches!(c.class, Class::Field | Class::ExclGroup)
                && c.bind == Bind::Once
                && !c.transparent_to_binding()
                && !binds_a_group(c);
            let Some(name) = c.name.as_deref().filter(|_| ordinary) else {
                continue;
            };
            if self.in_short_format_group(parent) || self.in_page_set(parent) {
                continue;
            }
            let scopes = self.scopes(parent);
            let Some(data) = self.data.as_mut() else {
                return;
            };
            let Some(found) = scopes
                .into_iter()
                .find_map(|scope| data.free_attribute(scope, name))
            else {
                continue;
            };
            data.consume(found);
            let value = match data.content(found) {
                Content::Text(text) => Some(text),
                Content::Group | Content::Unfilled => None,
            };
            if let Some(n) = self.nodes.get_mut(node) {
                n.data = Some(found);
                n.matched = Some(Matched::Attribute);
                n.value = value;
            }
        }
    }

    /// The data groups bound by `node` and its ancestors, nearest first: the scopes page 185's
    /// direct, ancestor and sibling matches search, in that order.
    fn scopes(&self, node: usize) -> Vec<DataNode> {
        let mut scopes = Vec::new();
        let mut at = Some(node);
        while let Some(n) = at.and_then(|at| self.nodes.get(at)) {
            if let Some(data) = n.data
                && self.data.as_ref().is_some_and(|d| d.is_group(data))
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
    fn direct_scope(&self, node: usize) -> Option<DataNode> {
        let mut at = Some(node);
        while let Some(n) = at.and_then(|at| self.nodes.get(at)) {
            let transparent = self
                .template
                .get(n.template)
                .is_some_and(Container::transparent_to_binding);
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

    /// A `dataRef`'s SOM expression read (pages 177 and 199–200): the node it starts from —
    /// `xfa:data` for `$data` or its long forms `xfa.datasets.data` and `!data` (page 125), the
    /// current record for `$record` and an adjacent one for `$record[n]` (page 247), the data
    /// group in scope for `$`, and for an unqualified expression the node page 114's search
    /// finds its first term under ([`Data::unqualified_start`]) — and its steps, each a name with
    /// `[n]` or `[*]`, or `parent`. Each start may stand alone, naming itself. `None` where there
    /// is no data.
    fn reference<'r>(
        &self,
        parent: usize,
        reference: &'r str,
    ) -> Result<Option<Reference<'r>>, &'static str> {
        let Some(data) = self.data.as_ref() else {
            return Ok(None);
        };
        let reference = reference.trim();
        if reference.is_empty() {
            return Err(NO_REFERENCE);
        }
        let scope = || self.scopes(parent).first().copied().ok_or(NO_SCOPE);
        let (start, rest) = if let Some(rest) = after(reference, "$data")
            .or_else(|| after(reference, "xfa.datasets.data"))
            .or_else(|| after(reference, "!data"))
        {
            (DataNode::Element(data.root), rest)
        } else if let Some(rest) = after(reference, "$record") {
            (DataNode::Element(data.record.ok_or(NO_RECORD)?), rest)
        } else if let Some(rest) = reference.strip_prefix("$record[") {
            data.record.ok_or(NO_RECORD)?;
            // Page 247: `$record[-1]` names the previous record, `$record[+1]` the next.
            let (offset, rest) = rest.split_once(']').ok_or(OUTSIDE_THE_GRAMMAR)?;
            let rest = after(rest, "").ok_or(OUTSIDE_THE_GRAMMAR)?;
            let offset: isize = offset.trim().parse().map_err(|_| OUTSIDE_THE_GRAMMAR)?;
            let record = data.adjacent(offset).ok_or(NO_SUCH_RECORD)?;
            (DataNode::Element(record), rest)
        } else if let Some(rest) = after(reference, "$") {
            // Page 114: `$.` is qualified "yet it is relative to the script container", and
            // "escapes scope-matching": its first step is searched among the scope's children
            // alone.
            (scope()?, rest)
        } else if reference.starts_with('$') {
            return Err(OUTSIDE_THE_GRAMMAR);
        } else if after(reference, "xfa").is_some() || reference.starts_with('!') {
            // A first term `xfa` or a first character `!` qualifies an expression, `!` standing
            // for `xfa.datasets.` and `$data` for `xfa.datasets.data` (pages 114 and 125): one
            // that is not `xfa.datasets.data` names a node outside the data this merge reads,
            // which a relative reading would make under the scope.
            return Err(OUTSIDE_THE_DATA);
        } else {
            let steps = steps(reference)?;
            let start = match steps.first() {
                Some(&(name, _)) if name != PARENT => {
                    data.unqualified_start(scope()?, name, steps.len() == 1)
                }
                _ => scope()?,
            };
            return Ok(Some(Reference { start, steps }));
        };
        Ok(Some(Reference {
            start,
            steps: steps_after(rest)?,
        }))
    }

    /// The data nodes a `dataRef`'s SOM expression names (pages 177 and 199–200), read by
    /// [`Self::reference`]. A `[*]` names every match. The last step names an attribute as well
    /// as a data group or value: an attribute is a data value of the Data DOM, ahead of the
    /// element's children in document order (page 181), and page 202 has explicit references
    /// bind attributes. An earlier step names no attribute, which holds no node.
    fn resolve(&self, parent: usize, reference: &str) -> Result<Vec<DataNode>, &'static str> {
        let (Some(Reference { start, steps }), Some(data)) =
            (self.reference(parent, reference)?, &self.data)
        else {
            return Ok(Vec::new());
        };
        let mut at = vec![start];
        for (step, &(name, index)) in steps.iter().enumerate() {
            let last = step.saturating_add(1) == steps.len();
            let mut next = Vec::new();
            if name == PARENT {
                for &node in &at {
                    let up = data.climb(node)?;
                    // `[*]` before the climb names siblings with one parent, named once.
                    if !next.contains(&up) {
                        next.push(up);
                    }
                }
                at = next;
                continue;
            }
            for &node in &at {
                let named = data.named(node, name, last);
                match index {
                    Index::Every => next.extend(named),
                    Index::At(index) => next.extend(named.get(index)),
                    Index::First => next.extend(named.first()),
                }
            }
            at = next;
        }
        Ok(at)
    }

    /// Makes the data node a `dataRef` that matched nothing names, with every ancestor it names
    /// that is absent (page 199), and answers it. Each step that names a node that exists is
    /// followed to it; from the first that does not, each step makes a data group, and the last
    /// makes the node the container binds — a data group for a subform or a multiple-selection
    /// list, a data value for a field or an exclusion group. A `[*]` makes one more instance of
    /// what it names, which where it names nothing is index 0, as page 199 substitutes. A node
    /// made is consumed like any other (page 200), and [`Self::resolve`] finds it, so a second
    /// reference to the same absent path binds the node the first made. A `parent` before the
    /// first node made climbs as it does in the resolution; one after it is declined.
    fn create(
        &mut self,
        parent: usize,
        reference: &str,
        want_group: bool,
    ) -> Result<Option<DataNode>, &'static str> {
        let Some(Reference { start, steps }) = self.reference(parent, reference)? else {
            return Ok(None);
        };
        let Some(data) = self.data.as_mut() else {
            return Ok(None);
        };
        let mut at = start;
        let mut making = false;
        let made_before = data.created.len();
        for (step, &(name, index)) in steps.iter().enumerate() {
            let last = step.saturating_add(1) == steps.len();
            if name == PARENT {
                if making {
                    data.forget_made(made_before);
                    return Err(CLIMBS_OUT_OF_A_MADE_NODE);
                }
                at = data.climb(at)?;
                continue;
            }
            if !making {
                let named = data.named(at, name, false);
                let existing = match index {
                    Index::First => named.first().copied(),
                    Index::At(index) => named.get(index).copied(),
                    Index::Every => None,
                };
                if let Some(existing) = existing {
                    at = existing;
                    continue;
                }
                if matches!(index, Index::At(index) if index > named.len()) {
                    return Err(PAST_THE_NEXT_INSTANCE);
                }
                if !data.is_group(at) {
                    return Err(THROUGH_A_DATA_VALUE);
                }
                making = true;
            } else if matches!(index, Index::At(index) if index > 0) {
                // A group just made holds nothing, so its next instance is index 0; the groups
                // made on the way are taken back with the reference.
                data.forget_made(made_before);
                return Err(PAST_THE_NEXT_INSTANCE);
            }
            at = data.create(at, name, !last || want_group);
        }
        Ok(making.then_some(at))
    }

    fn make(
        &mut self,
        container: usize,
        parent: Option<usize>,
        instance: u32,
        data: Option<DataNode>,
        matched: Option<Matched>,
    ) -> Result<usize, MergeError> {
        if self.made_ever >= MAX_FORM_NODES {
            return Err(MergeError::TooLarge);
        }
        self.made_ever = self.made_ever.saturating_add(1);
        let at = self.nodes.len();
        // Page 68: a container inside one whose presence restricts it takes part as the outer
        // one does, whatever its own value.
        let outer = parent
            .and_then(|p| self.nodes.get(p))
            .map_or_default(|p| p.presence);
        let presence = self
            .template
            .get(container)
            .map_or_default(|c| c.presence)
            .within(outer);
        let content = data.and_then(|node| self.data.as_ref().map(|d| d.content(node)));
        let multiple = self
            .template
            .get(container)
            .is_some_and(|c| c.class == Class::Field && binds_a_group(c));
        let value = match content {
            // Page 198: a multiple-selection choice list's value "is the concatenation of the
            // values of all of that node's children, with newlines between them".
            Some(Content::Group) if multiple => data.and_then(|node| {
                let data = self.data.as_ref()?;
                let values: Vec<String> = data
                    .children(node)
                    .into_iter()
                    .filter_map(|child| match data.content(child) {
                        Content::Text(text) => Some(text),
                        Content::Group | Content::Unfilled => None,
                    })
                    .collect();
                Some(values.join("\n"))
            }),
            // A data group's content is its children, which their own form nodes hold.
            Some(Content::Group) => None,
            Some(Content::Text(text)) => Some(text),
            // Page 182: a field the data does not fill is initialised with the template's
            // default, in an empty merge (page 172) as in one with data; a data value page 199
            // made with default properties does not fill it.
            Some(Content::Unfilled) | None => self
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
            properties: Vec::new(),
            items: None,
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

    use super::{
        DataNode, FormDom, MAX_FORM_NODES, MergeError, MergeMode, MergeOptions, NO_REFERENCE,
        OF_THE_OTHER_KIND, OUTSIDE_THE_DATA,
    };
    use crate::config::{AdjustData, RecordRule, Records};
    use crate::datasets::Datasets;
    use crate::template::Template;
    use crate::xml::parse;

    /// Merges `template` (the inside of a `template` element) with `data` (the inside of
    /// `xfa:data`), or with no `datasets` packet where `data` is `None`; answers the outline.
    fn merged(template: &str, data: Option<&str>) -> (FormDom, String) {
        merged_records(template, data, Records::default())
    }

    /// [`merged`], with the records a config packet states (pages 530–531).
    fn merged_records(template: &str, data: Option<&str>, records: Records) -> (FormDom, String) {
        // The chapter's figures of steps 1 to 3 are drawn before re-normalisation (pages 203 and
        // 206), so these merges stop where page 891's `adjustData` 0 stops; step 4's own tests
        // are in `renormalise`.
        let tree = parse(format!("<template>{template}</template>").as_bytes()).expect("XML");
        let options = MergeOptions {
            mode: MergeMode::read(&tree, 0),
            records,
            adjust_data: AdjustData::Leave,
            ..MergeOptions::default()
        };
        let template = Template::read(&tree, 0);
        let datasets = data.map(|data| {
            let text = format!(
                "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                 <xfa:data>{data}</xfa:data></xfa:datasets>"
            );
            let tree = parse(text.as_bytes()).expect("XML");
            Datasets::new(text, tree, 0)
        });
        let form = FormDom::merge(&template, datasets.as_ref(), &options).expect("merges");
        let outline = form.outline(&template);
        (form, outline)
    }

    fn rule(rule: RecordRule) -> Records {
        Records { rule, range: None }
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

    /// An empty merge is also a `datasets` packet whose `xfa:data` holds nothing (page 172: it
    /// uses no data from the Data DOM).
    #[test]
    fn data_holding_nothing_is_an_empty_merge() {
        let (form, _) = merged(MEMBERS, Some(""));
        assert!(form.is_empty_merge());
    }

    /// Page 176: global data is "any data value that is not inside any record but that is at
    /// least as high in the hierarchy as a record", so a value directly under `xfa:data` is
    /// global whether or not a record stands beside it. Data holding values and no data group
    /// is still data (page 172's empty merge uses none): the root binds nothing, there being no
    /// record (page 182), and the global field binds its value.
    #[test]
    fn global_data_without_a_record_still_binds() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"company\"><bind match=\"global\"/></field>\
             <field name=\"other\"/></subform>",
            Some("<company>X</company>"),
        );
        assert!(!form.is_empty_merge());
        assert_eq!(outline, "r[0]\n  company[0] = \"X\" (Global)\n  other[0]\n");
    }

    /// Page 182's current record is a data group; data holding none gives `$record` nothing to
    /// name, which is declined by name rather than read as the data's root.
    #[test]
    fn a_record_reference_over_data_without_a_record_is_declined() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"f\"><bind match=\"dataRef\" \
             ref=\"$record.company\"/></field></subform>",
            Some("<company>X</company>"),
        );
        assert_eq!(outline, "r[0]\n  f[0]\n");
        assert!(form.declined().iter().any(|d| d.reason == super::NO_RECORD));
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

    /// The data node each named form node binds, in Form DOM order, for a test that compares
    /// two bindings' identity rather than their values.
    fn data_of(form: &FormDom, template: &str, names: &[&str]) -> Vec<Option<DataNode>> {
        let tree = parse(format!("<template>{template}</template>").as_bytes()).expect("XML");
        let template = Template::read(&tree, 0);
        names
            .iter()
            .map(|name| {
                form.nodes()
                    .iter()
                    .find(|node| {
                        template
                            .get(node.template)
                            .is_some_and(|c| c.name.as_deref() == Some(*name))
                    })
                    .and_then(|node| node.data)
            })
            .collect()
    }

    /// Page 199: a reference matching nothing makes the node it names with default properties,
    /// and the ancestors it names that are absent, "so that the referenced data node can link
    /// into the Data DOM at the specified location": a later reference to an ancestor finds the
    /// group made for it. The value made does not fill the field, which keeps its default
    /// (page 182).
    #[test]
    fn page_199_an_absent_path_is_made_with_its_ancestors() {
        const MADE: &str = "<subform name=\"r\"><field name=\"y\">\
             <bind match=\"dataRef\" ref=\"$record.a.b.c\"/><value><text>d</text></value></field>\
             <subform name=\"s\"><bind match=\"dataRef\" ref=\"$record.a.b\"/></subform>\
             </subform>";
        let (form, outline) = merged(MADE, Some("<r><x>1</x></r>"));
        assert_eq!(
            outline,
            "r[0] (Record)\n  y[0] = \"d\" (Explicit)\n  s[0] (Explicit)\n"
        );
        // `a` is made first, then `b` under it, then the value `c` that `y` binds; `s` binds `b`.
        assert_eq!(
            data_of(&form, MADE, &["y", "s"]),
            [Some(DataNode::Created(2)), Some(DataNode::Created(1))]
        );
        assert_eq!(form.declined(), []);
    }

    /// Page 199 with page 200: a node made for a reference is found by the next reference to
    /// the same path, which binds it as well, since an explicit reference may bind a node already
    /// bound; nothing is made twice.
    #[test]
    fn page_199_a_second_reference_binds_the_node_the_first_made() {
        const TWICE: &str = "<subform name=\"r\">\
             <field name=\"y\"><bind match=\"dataRef\" ref=\"$record.g.v\"/></field>\
             <field name=\"z\"><bind match=\"dataRef\" ref=\"$record.g.v\"/></field></subform>";
        let (form, outline) = merged(TWICE, Some("<r><x>1</x></r>"));
        assert_eq!(
            outline,
            "r[0] (Record)\n  y[0] (Explicit)\n  z[0] (Explicit)\n"
        );
        assert_eq!(
            data_of(&form, TWICE, &["y", "z"]),
            [Some(DataNode::Created(1)), Some(DataNode::Created(1))]
        );
    }

    /// Page 199: a `[*]` "adds one more instance of the object matching the `*`" — here a second
    /// `item`, the one there is holding no `m` — and "if the `*` does not match any node then
    /// the value 0 is substituted": `list[*]` with no `list` makes `list[0]`, which `list[0]`
    /// then names.
    #[test]
    fn page_199_a_star_makes_the_next_instance_or_index_0() {
        const STARS: &str = "<subform name=\"r\">\
             <field name=\"y\"><bind match=\"dataRef\" ref=\"$record.item[*].m\"/></field>\
             <field name=\"y1\"><bind match=\"dataRef\" ref=\"$record.item[1].m\"/></field>\
             <field name=\"z\"><bind match=\"dataRef\" ref=\"$record.list[*].v\"/></field>\
             <field name=\"z0\"><bind match=\"dataRef\" ref=\"$record.list[0].v\"/></field>\
             </subform>";
        let (form, _) = merged(STARS, Some("<r><item><n>1</n></item></r>"));
        let [y, y1, z, z0] = data_of(&form, STARS, &["y", "y1", "z", "z0"])[..] else {
            panic!("four fields");
        };
        // `item[1]` and its `m` are the first two nodes made; `list[0]` and its `v` the next two.
        assert_eq!(
            (y, y1),
            (Some(DataNode::Created(1)), Some(DataNode::Created(1)))
        );
        assert_eq!(
            (z, z0),
            (Some(DataNode::Created(3)), Some(DataNode::Created(3)))
        );
    }

    /// Page 199 against pages 346–349: a trial instance is kept only for data the document held
    /// no other node of. A node its contents' reference made is not that, so the trial is taken
    /// back with the node it made, and the later reference to the same path makes it afresh.
    #[test]
    fn a_trial_taken_back_takes_its_made_nodes_with_it() {
        const TRIED: &str = "<subform name=\"r\">\
             <subform name=\"s\"><occur min=\"0\" max=\"3\"/>\
             <field name=\"f\"><bind match=\"dataRef\" ref=\"$record.made\"/></field></subform>\
             <field name=\"w\"><bind match=\"dataRef\" ref=\"$record.made\"/></field></subform>";
        let (form, outline) = merged(TRIED, Some("<r><x>1</x></r>"));
        assert_eq!(outline, "r[0] (Record)\n  w[0] (Explicit)\n");
        assert_eq!(data_of(&form, TRIED, &["w"]), [Some(DataNode::Created(0))]);
    }

    /// Page 349 with page 199: past the minimum, a container is dragged in only by data no other
    /// node holds. The `min` instance's reference makes `g[0]`; the next finds it bound and makes
    /// nothing, so one instance stands.
    #[test]
    fn past_the_minimum_a_reference_makes_nothing() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"s\"><occur min=\"1\" max=\"3\"/>\
             <bind match=\"dataRef\" ref=\"$record.g[*]\"/></subform></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  s[0] (Explicit)\n");
    }

    /// Page 199 makes absent ancestors, which are data groups; a path through a data value, or to
    /// an index past the next instance, names a place no node it makes can stand, and the merge
    /// says it did not follow either.
    #[test]
    fn a_path_no_made_node_can_stand_on_is_declined() {
        let (form, outline) = merged(
            "<subform name=\"r\">\
             <field name=\"y\"><bind match=\"dataRef\" ref=\"$record.x.v\"/></field>\
             <field name=\"z\"><bind match=\"dataRef\" ref=\"$record.g[2]\"/></field></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  y[0]\n  z[0]\n");
        assert_eq!(form.declined().len(), 2);
    }

    /// Page 199: a group the reference has just made holds nothing, so an `[n]` past 0 below it
    /// lies past the next instance; it is declined like any other, and the groups made on the way
    /// are taken back with it.
    #[test]
    fn past_the_next_instance_under_a_made_group_is_declined() {
        let (form, outline) = merged(
            "<subform name=\"r\">\
             <field name=\"z\"><bind match=\"dataRef\" ref=\"$record.g.h[1]\"/></field></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  z[0]\n");
        assert_eq!(form.declined().len(), 1);
        assert!(form.data_dom().made.is_empty(), "{:?}", form.data_dom());
    }

    /// Pages 114 and 125: `xfa.datasets.data.` and `!data.` are `$data.` written long, and any
    /// other qualified start names a node outside the data the merge reads, so nothing is made
    /// for it under the scope a relative reading would put it in.
    #[test]
    fn a_reference_outside_the_data_makes_nothing() {
        let (form, outline) = merged(
            "<subform name=\"r\">\
             <field name=\"a\"><bind match=\"dataRef\" ref=\"xfa.datasets.data.r.x\"/></field>\
             <field name=\"b\"><bind match=\"dataRef\" ref=\"!data.r.x\"/></field>\
             <field name=\"c\"><bind match=\"dataRef\" ref=\"xfa.datasets.LOV.v\"/></field>\
             <field name=\"d\"><bind match=\"dataRef\" ref=\"!LOV.v\"/></field></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] = \"1\" (Explicit)\n  b[0] = \"1\" (Explicit)\n  c[0]\n  d[0]\n"
        );
        assert_eq!(form.declined().len(), 2);
    }

    /// Pages 202–203, Example 4.64: no step before the third matches the `apt` field, the data
    /// holding no `apt` element; step 3 finds the `apt` attribute of the `street` data value and
    /// binds it.
    #[test]
    fn example_4_64_binds_an_attribute_of_a_data_value() {
        let (form, outline) = merged(
            "<subform name=\"registration\"><field name=\"first\"/><field name=\"last\"/>\
             <field name=\"apt\"/><field name=\"street\"/><field name=\"city\"/>\
             <field name=\"country\"/><field name=\"postalcode\"/></subform>",
            Some(
                "<registration><first>Jack</first><last>Spratt</last>\
                 <street apt=\"2\">99 Candlestick Lane</street><city>London</city>\
                 <country>UK</country><postalcode>SW1</postalcode></registration>",
            ),
        );
        assert!(outline.contains("  apt[0] = \"2\" (Attribute)\n"));
        assert!(outline.contains("  street[0] = \"99 Candlestick Lane\" (Direct)\n"));
        assert_eq!(form.bound(), 8);
    }

    /// Page 202: step 3 "ignores attributes of data groups; only attributes of data values are
    /// processed"; and page 181: every earlier step ignores attributes, so a data group's `last`
    /// attribute does not take the `last` field from the `last` element (Example 4.51).
    #[test]
    fn a_data_groups_attribute_is_never_matched() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"member\"><field name=\"last\"/>\
             <field name=\"first\"/><field name=\"apt\"/></subform></subform>",
            Some(
                "<r><member last=\"x\" apt=\"2\"><first>Jack</first><last>Spratt</last>\
                 </member></r>",
            ),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  member[0] (Direct)\n    last[0] = \"Spratt\" (Direct)\n    \
             first[0] = \"Jack\" (Direct)\n    apt[0]\n"
        );
    }

    /// Page 202: "attributes that are already bound via explicit data references are excluded".
    /// The reference's last step names the attribute, a data value of the Data DOM.
    #[test]
    fn an_attribute_an_explicit_reference_bound_is_not_matched_again() {
        let (_, outline) = merged(
            "<subform name=\"r\">\
             <field name=\"held\"><bind match=\"dataRef\" ref=\"$record.street.apt\"/></field>\
             <field name=\"apt\"/></subform>",
            Some("<r><street apt=\"2\">99</street></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  held[0] = \"2\" (Explicit)\n  apt[0]\n"
        );
    }

    /// Pages 134–135: the document range excludes the XFA data namespace's attributes, `xml:`
    /// attributes and namespace declarations, so none is a data value step 3 can match; an
    /// attribute of any other namespace is loaded, under its local name (page 202).
    #[test]
    fn only_attributes_in_the_document_range_are_matched() {
        let (_, outline) = merged(
            "<subform name=\"r\"><field name=\"dataNode\"/><field name=\"lang\"/>\
             <field name=\"q\"/><field name=\"apt\"/></subform>",
            Some(
                "<r><street xfa:dataNode=\"dataValue\" xml:lang=\"en\" xmlns:q=\"urn:q\" \
                 q:apt=\"3\">99</street></r>",
            ),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  dataNode[0]\n  lang[0]\n  q[0]\n  apt[0] = \"3\" (Attribute)\n"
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

    /// Page 349 chooses "the first matching one encountered in the Data DOM, when descending it
    /// in data order", and what matches is the binding rules' to say: page 189 has "descendants
    /// of the data group are never bound to form nodes which are not descendants of the
    /// subform". A member's group below another group, `pizza/w/olives`, is no member's match,
    /// so with nothing else to match the set copies no member.
    #[test]
    fn a_choice_member_is_not_matched_by_a_group_below_another_group() {
        let (_, outline) = merged(
            &PIZZA.replace("REL", "choice"),
            Some("<pizza><w><olives><a>1</a></olives></w></pizza>"),
        );
        assert_eq!(outline, "pizza[0] (Record)\n  topping[0]\n");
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
            "r[0] (Record)\n  a[0] (Direct) Hidden\n    x[0] = \"1\" (Direct) Hidden\n  b[0] \
             (Direct)\n    y[0] = \"2\" (Direct)\n"
        );
        assert_eq!(form.unrun_initializers(), 1);
    }

    /// Page 68: "the inner containers inherit the outer container’s restricted behavior
    /// regardless of their presence values", the table ordering `visible`, `invisible`, `hidden`
    /// and `inactive` by the phases each takes part in. A node's presence is the most
    /// restrictive of its own and every container's it is inside; a less restrictive value
    /// inside changes nothing, and a more restrictive one stands.
    #[test]
    fn presence_is_inherited_from_a_restricting_ancestor() {
        let (_, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\" presence=\"invisible\">\
             <field name=\"x\"/><subform name=\"b\" presence=\"visible\">\
             <field name=\"y\" presence=\"hidden\"/></subform></subform>\
             <subform name=\"c\" presence=\"hidden\"><field name=\"z\" \
             presence=\"invisible\"/></subform></subform>",
            None,
        );
        assert_eq!(
            outline,
            "r[0]\n  a[0] Invisible\n    x[0] Invisible\n    b[0] Invisible\n      y[0] Hidden\n  \
             c[0] Hidden\n    z[0] Hidden\n"
        );
    }

    /// Page 68: "when a container is inactive any calculations, validations, or events it would
    /// normally generate are suppressed", and its contents inherit that. Their `initialize`
    /// events would not run at any script level, so they are not among the scripts the level
    /// withheld; a visible container's is.
    #[test]
    fn an_inactive_containers_initializer_is_not_counted_as_unrun() {
        const INITIALIZE: &str =
            "<event activity=\"initialize\"><script>this.rawValue = 1;</script></event>";
        let (form, _) = merged(
            &format!(
                "<subform name=\"r\"><subform name=\"a\" presence=\"inactive\">{INITIALIZE}\
                 <field name=\"x\">{INITIALIZE}</field></subform><field name=\"y\" \
                 presence=\"inactive\">{INITIALIZE}</field><field name=\"z\">{INITIALIZE}\
                 </field></subform>"
            ),
            None,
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

    /// Example 4.63's second template (pages 200–202) under `matchTemplate`: each `section`
    /// group binds an instance of the first `section` by its explicit reference, and each
    /// `line-item` field binds by a direct match (page 175). Page 349 drags in no instance of the
    /// second for data already bound, while the example's figure drags in two; no sentence says
    /// which binding excludes it, so it is declined by name. `consumeData` stated outright is
    /// page 172's default and merges as the example's first.
    #[test]
    fn example_4_63_match_template_binds_the_first_set_and_names_the_second() {
        let section = |max: &str| {
            format!(
                "<subform name=\"section\"><occur min=\"0\" max=\"{max}\"/>\
                 <bind match=\"dataRef\" ref=\"$.section[*]\"/><field name=\"line-item\"/>\
                 </subform>"
            )
        };
        let template = format!(
            "<subform name=\"root\" mergeMode=\"matchTemplate\">{}{}</subform>",
            section("2"),
            section("-1")
        );
        let data = "<root><section><line-item>item1</line-item></section>\
                    <section><line-item>item2</line-item></section></root>";
        let (form, outline) = merged(&template, Some(data));
        assert_eq!(
            outline,
            "root[0] (Record)\n  section[0] (Explicit)\n    line-item[0] = \"item1\" (Direct)\n  \
             section[1] (Explicit)\n    line-item[0] = \"item2\" (Direct)\n"
        );
        assert!(
            form.declined()
                .iter()
                .any(|d| d.reason == super::REFERENCE_BOUND_ELSEWHERE)
        );
        let consume = template.replace("matchTemplate", "consumeData");
        let (form, _) = merged(&consume, Some(data));
        assert_eq!(form.bound(), 5);
        assert_eq!(form.declined(), []);
    }

    /// Page 175: "Using the matchTemplate algorithm the rules for automatic bindings are much
    /// tighter. Only a direct match is allowed." Example 4.52's data (page 183) holds `apt`
    /// beside `address`'s place, which `consumeData` would bind by a scope match; here page
    /// 185's "an appropriate data node is created and set to default content" binds `address`
    /// and `apt` to nodes made for them, `apt` taking the template's default, and the data's own
    /// `apt` stays unbound.
    #[test]
    fn match_template_binds_direct_matches_and_makes_the_rest() {
        let template = "<subform name=\"registration\" mergeMode=\"matchTemplate\">\
                        <field name=\"first\"/><subform name=\"address\"><field name=\"apt\">\
                        <value><text>none</text></value></field></subform></subform>";
        let data = "<registration><first>Jack</first><apt>2</apt></registration>";
        let (_, outline) = merged(template, Some(data));
        assert_eq!(
            outline,
            "registration[0] (Record)\n  first[0] = \"Jack\" (Direct)\n  address[0] (Direct)\n    \
             apt[0] = \"none\" (Direct)\n"
        );
        let (_, outline) = merged(
            &template.replace("matchTemplate", "consumeData"),
            Some(data),
        );
        assert!(outline.contains("apt[0] = \"2\" (Ancestor)"), "{outline}");
    }

    /// Page 200: under `matchTemplate`, "binding by name-matching does not exclude data nodes
    /// which are already bound, providing they are bound to fields or exclusion groups with
    /// parent subforms different from the current parent subform". The two nameless subforms
    /// are transparent (page 193), so each `a` directly matches the record's `a`, and each,
    /// under a parent of its own, binds it; the two `b` share one parent, so the second is given
    /// a node of its own.
    #[test]
    fn match_template_shares_a_value_across_parent_subforms_only() {
        let template = "<subform name=\"r\" mergeMode=\"matchTemplate\"><subform>\
                        <field name=\"a\"/></subform><subform><field name=\"a\"/></subform>\
                        <field name=\"b\"/><field name=\"b\"/></subform>";
        let (form, outline) = merged(template, Some("<r><a>1</a><b>2</b></r>"));
        assert_eq!(
            outline,
            "r[0] (Record)\n  subform[0]\n    a[0] = \"1\" (Direct)\n  subform[0]\n    \
             a[0] = \"1\" (Direct)\n  b[0] = \"2\" (Direct)\n  b[0] (Direct)\n"
        );
        assert_eq!(form.declined(), []);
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

    /// Page 531: a config `record` element nominates the data groups that are records, and the
    /// merge binds each in turn (page 243), read from the XDP's own config packet. The layout of
    /// the records after the first is named, the one thing declined.
    #[test]
    fn a_config_that_nominates_records_is_followed() {
        let form = FormDom::from_xdp(
            b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><config><present><common><data>\
              <record>section</record></data></common></present></config><template>\
              <subform name=\"root\"><field name=\"x\"/></subform></template>\
              <xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
              <doc><section><x>1</x></section><section><x>2</x></section></doc>\
              </xfa:data></xfa:datasets></xdp:xdp>",
        )
        .expect("merges");
        assert_eq!(form.roots().len(), 2);
        let [declined] = form.declined() else {
            panic!("{:?}", form.declined());
        };
        assert_eq!(declined.container, "root");
        assert!(declined.reason.contains("page 243"), "{}", declined.reason);
    }

    const ROLL: &str = "<subform name=\"r\"><field name=\"Number\"/>\
         <field name=\"Total\"><bind match=\"global\"/></field>\
         <field name=\"First\"/></subform>";

    /// Pages 243 and 246, Example 6.25: with `record` set to `Member`, each `Member` is merged
    /// in turn into a Form DOM of its own, the root subform bound to it (page 182), and the
    /// `Total` outside every record binds the global field of each. Nothing a record holds is
    /// bound by another record's Form DOM.
    #[test]
    fn example_6_25_each_record_is_merged_in_turn() {
        let (form, outline) = merged_records(
            ROLL,
            Some(
                "<Members><Total>3</Total>\
                 <Member><Number>1</Number><First>John</First></Member>\
                 <Member><Number>2</Number><First>Mary</First></Member>\
                 <Member><Number>3</Number></Member></Members>",
            ),
            rule(RecordRule::Named("Member".to_owned())),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  Number[0] = \"1\" (Direct)\n  Total[0] = \"3\" (Global)\n  \
             First[0] = \"John\" (Direct)\n\
             r[0] (Record)\n  Number[0] = \"2\" (Direct)\n  Total[0] = \"3\" (Global)\n  \
             First[0] = \"Mary\" (Direct)\n\
             r[0] (Record)\n  Number[0] = \"3\" (Direct)\n  Total[0] = \"3\" (Global)\n  \
             First[0]\n"
        );
        assert_eq!(form.roots().len(), 3);
        assert!(!form.is_empty_merge());
    }

    /// Page 244, Example 6.23: `record` set to the level 2 makes every data group two levels
    /// below the start node a record, `Member` and `Associate` alike; the `Date` data value is
    /// no record (page 244), and, no deeper than one, is global data (page 176).
    #[test]
    fn example_6_23_a_level_makes_every_group_there_a_record() {
        let data = "<Members><Date>01/01/04</Date>\
                    <Member><First>John</First></Member>\
                    <Associate><First>Mary</First></Associate>\
                    <Member><First>Betty</First></Member></Members>";
        let template = "<subform name=\"m\"><field name=\"First\"/>\
                        <field name=\"Date\"><bind match=\"global\"/></field></subform>";
        let (_, outline) = merged_records(template, Some(data), rule(RecordRule::Level(2)));
        let firsts: Vec<&str> = outline
            .lines()
            .filter(|line| line.contains("First"))
            .collect();
        assert_eq!(
            firsts,
            [
                "  First[0] = \"John\" (Direct)",
                "  First[0] = \"Mary\" (Direct)",
                "  First[0] = \"Betty\" (Direct)"
            ]
        );
        assert_eq!(
            outline.matches("Date[0] = \"01/01/04\" (Global)").count(),
            3
        );
        // Page 245: `record` set to `Member` leaves the associate member unprocessed.
        let (form, outline) = merged_records(
            template,
            Some(data),
            rule(RecordRule::Named("Member".to_owned())),
        );
        assert_eq!(form.roots().len(), 2);
        assert!(!outline.contains("Mary"), "{outline}");
    }

    /// Page 532, Example 15.30: an element type makes records of data groups that are not
    /// siblings, all at the depth of the first; one of that name at another depth is no record,
    /// and neither is a data value of that name (page 532).
    #[test]
    fn example_15_30_records_by_element_type_need_not_be_siblings() {
        let (form, outline) = merged_records(
            "<subform name=\"r\"><field name=\"ISBN\"/></subform>",
            Some(
                "<order><item><book><ISBN>1</ISBN></book></item><book>shallow</book>\
                 <item><book><ISBN>2</ISBN></book></item>\
                 <deep><er><book><ISBN>3</ISBN></book></er></deep></order>",
            ),
            rule(RecordRule::Named("book".to_owned())),
        );
        assert_eq!(form.roots().len(), 2);
        assert_eq!(
            outline,
            "r[0] (Record)\n  ISBN[0] = \"1\" (Direct)\nr[0] (Record)\n  ISBN[0] = \"2\" (Direct)\n"
        );
    }

    /// Pages 530–531: a `range` processes only the records it lists, in document order whatever
    /// order it lists them in; one listing no record of the data leaves the merge empty, said.
    #[test]
    fn page_530_a_range_processes_only_the_records_it_lists() {
        let data = "<d><s><x>0</x></s><s><x>1</x></s><s><x>2</x></s></d>";
        let template = "<subform name=\"r\"><field name=\"x\"/></subform>";
        let (_, outline) = merged_records(
            template,
            Some(data),
            Records {
                rule: RecordRule::Level(2),
                range: Some(vec![(2, 2), (0, 0)]),
            },
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  x[0] = \"0\" (Direct)\nr[0] (Record)\n  x[0] = \"2\" (Direct)\n"
        );
        let (form, _) = merged_records(
            template,
            Some(data),
            Records {
                rule: RecordRule::Level(2),
                range: Some(vec![(5, 9)]),
            },
        );
        assert!(form.is_empty_merge());
        assert!(form.declined()[0].reason.contains("page 530"));
    }

    /// Page 247: of several global data values of a field's name, the one whose index is the
    /// current record's number binds, the data read as flat whatever the values' depths, and a
    /// record past the end of the list leaves the field unbound. A value deeper than the records
    /// is no global data (page 176).
    #[test]
    fn page_247_a_global_binds_the_value_of_the_records_index() {
        let (_, outline) = merged_records(
            "<subform name=\"r\"><field name=\"g\"><bind match=\"global\"/></field>\
             <field name=\"h\"><bind match=\"global\"/></field></subform>",
            Some(
                "<d><g>first</g><t><g>second</g><u><h>deep</h></u></t>\
                 <w><s><x/></s><s><x/></s><s><x/></s></w></d>",
            ),
            rule(RecordRule::Named("s".to_owned())),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  g[0] = \"first\" (Global)\n  h[0]\n\
             r[0] (Record)\n  g[0] = \"second\" (Global)\n  h[0]\n\
             r[0] (Record)\n  g[0]\n  h[0]\n"
        );
    }

    /// Page 247: `$record` names the current record during each record's merge, `$record[-1]`
    /// the one before and `$record[+1]` the one after; a record the data does not hold is
    /// declined by name rather than made.
    #[test]
    fn page_247_record_references_follow_the_current_record() {
        let (form, outline) = merged_records(
            "<subform name=\"r\"><field name=\"a\"><bind match=\"dataRef\" ref=\"$record.x\"/>\
             </field><field name=\"b\"><bind match=\"dataRef\" ref=\"$record[-1].x\"/></field>\
             <field name=\"c\"><bind match=\"dataRef\" ref=\"$record[+1].x\"/></field>\
             </subform>",
            Some("<d><s><x>0</x></s><s><x>1</x></s></d>"),
            rule(RecordRule::Level(2)),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] = \"0\" (Explicit)\n  b[0]\n  c[0] = \"1\" (Explicit)\n\
             r[0] (Record)\n  a[0] = \"1\" (Explicit)\n  b[0] = \"0\" (Explicit)\n  c[0]\n"
        );
        let reasons: Vec<&str> = form.declined().iter().map(|d| d.reason.as_str()).collect();
        assert!(
            reasons.iter().any(|r| r.contains("$record[n]")),
            "{reasons:?}"
        );
    }

    /// How many list entries the merge of `template` with `data` inspects, with its outline.
    fn inspections(template: &str, data: &str) -> (usize, String) {
        super::INSPECTED.with(|count| count.set(0));
        let (_, outline) = merged(template, Some(data));
        (super::INSPECTED.with(std::cell::Cell::get), outline)
    }

    /// Review 2318's X01: the instances of a repeatable subform over `N` same-named data groups
    /// inspect each group a bounded number of times between them, where each instance used to
    /// skip every group the instances before it bound, `N²/2` in all; and a choice set repeated
    /// over `N` groups chooses each by the same cursors rather than rescanning the scope (pages
    /// 341–344 and 349; ADR 8840). The bound is counted, never timed (ADR 7885).
    #[test]
    fn a_long_list_of_records_merges_in_linear_work() {
        const N: usize = 1 << 13;
        let (inspected, outline) = inspections(
            "<subform name=\"a\"><subform name=\"b\"><occur max=\"-1\"/>\
             <field name=\"c\"/></subform></subform>",
            &format!("<a>{}</a>", "<b><c>1</c></b>".repeat(N)),
        );
        assert_eq!(outline.lines().filter(|l| l.starts_with("  b[")).count(), N);
        assert!(
            inspected <= 4 * N,
            "{inspected} inspections for {N} records"
        );

        let (inspected, outline) = inspections(
            "<subform name=\"a\"><subformSet name=\"t\" relation=\"choice\">\
             <occur max=\"-1\"/><subform name=\"p\"><field name=\"c\"/></subform>\
             <subform name=\"o\"><field name=\"c\"/></subform></subformSet></subform>",
            &format!("<a>{}</a>", "<p><c>1</c></p><o><c>1</c></o>".repeat(N / 2)),
        );
        assert_eq!(outline.lines().filter(|l| l.starts_with("  t[")).count(), N);
        assert!(
            inspected <= 8 * N,
            "{inspected} inspections for {N} records"
        );
    }

    /// Principle 3: records whose Form DOMs would pass [`MAX_FORM_NODES`] after the first are
    /// not merged, and named, so the first record's Form DOM — page one's — still stands.
    #[test]
    fn records_past_the_budget_are_named_and_the_first_stands() {
        let records = "<m><x>1</x></m>".repeat(200);
        let (form, _) = merged_records(
            "<subform name=\"r\"><subform name=\"s\"><occur min=\"1000\" max=\"1000\"/>\
             <field name=\"x\"/></subform></subform>",
            Some(&format!("<d>{records}</d>")),
            rule(RecordRule::Named("m".to_owned())),
        );
        assert!(
            (1..200).contains(&form.roots().len()),
            "{}",
            form.roots().len()
        );
        assert!(form.len() <= MAX_FORM_NODES);
        assert!(
            form.declined()
                .iter()
                .any(|d| d.reason.contains("are not merged")),
            "{:?}",
            form.declined()
        );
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

    /// The reasons `declined` holds, in order.
    fn reasons(form: &FormDom) -> Vec<&str> {
        form.declined().iter().map(|d| d.reason.as_str()).collect()
    }

    /// Page 199 binds a referencing node "to any data node of the appropriate type": a field to
    /// a data value, so a field whose reference names only a data group binds nothing and says
    /// why, rather than binding the group and carrying no value.
    #[test]
    fn a_field_reference_to_a_data_group_does_not_bind_it() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"f\"><bind match=\"dataRef\" ref=\"$record.addr\"/>\
             </field></subform>",
            Some("<r><addr><city>X</city></addr></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  f[0]\n");
        assert_eq!(reasons(&form), [OF_THE_OTHER_KIND]);
    }

    /// Page 200's mirror: a data reference binds "a data group to a subform", so a subform whose
    /// reference names only a data value binds nothing, and its children are not matched as
    /// though the value were a scope.
    #[test]
    fn a_subform_reference_to_a_data_value_does_not_bind_it() {
        let (form, outline) = merged(
            "<subform name=\"r\"><subform name=\"s\"><bind match=\"dataRef\" ref=\"$record.v\"/>\
             <field name=\"w\"/></subform></subform>",
            Some("<r><v>1</v><w>2</w></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  s[0]\n    w[0] = \"2\" (Ancestor)\n"
        );
        assert_eq!(reasons(&form), [OF_THE_OTHER_KIND]);
    }

    /// Where the named nodes are of both kinds, the one of the container's kind is bound: `[*]`
    /// names a value and a group, and the field takes the value.
    #[test]
    fn a_reference_of_both_kinds_binds_its_containers_kind() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"f\"><bind match=\"dataRef\" ref=\"$record.n[*]\"/>\
             </field></subform>",
            Some("<r><n><x>1</x></n><n>2</n></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  f[0] = \"2\" (Explicit)\n");
        assert_eq!(form.declined(), []);
    }

    /// Page 114: an unqualified reference searches the children of the container, then the
    /// container and its siblings, then each ancestor and its siblings. A field under the
    /// subform bound to `a` names `b`, a sibling of `a`, and binds it; `$.b`, which page 114 says
    /// "escapes scope-matching", finds no `b` under `a` and page 199 makes one there.
    #[test]
    fn an_unqualified_data_reference_searches_the_scopes_siblings() {
        const TEMPLATE: &str = "<subform name=\"r\"><subform name=\"a\">\
             <field name=\"f\"><bind match=\"dataRef\" ref=\"b\"/></field>\
             <field name=\"g\"><bind match=\"dataRef\" ref=\"$.b\"/></field></subform></subform>";
        let (form, outline) = merged(TEMPLATE, Some("<r><a><x>1</x></a><b>2</b></r>"));
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] (Direct)\n    f[0] = \"2\" (Explicit)\n    g[0] (Explicit)\n"
        );
        let [f, g] = data_of(&form, TEMPLATE, &["f", "g"])[..] else {
            panic!("two fields");
        };
        assert_ne!(f, g);
        assert_eq!(form.declined(), []);
    }

    /// Page 114: the first level that holds the first term is the one taken, and the reference
    /// goes on from there; where a later term is absent, page 199 makes it under the node the
    /// search found, where `$record.g.k` finds it again, and not under the scope.
    #[test]
    fn an_unqualified_reference_makes_its_absent_tail_where_its_head_was_found() {
        const TEMPLATE: &str = "<subform name=\"r\"><subform name=\"a\">\
             <field name=\"f\"><bind match=\"dataRef\" ref=\"g.k\"/></field></subform>\
             <field name=\"h\"><bind match=\"dataRef\" ref=\"$record.g.k\"/></field></subform>";
        let (form, _) = merged(TEMPLATE, Some("<r><a><x>1</x></a><g><y>2</y></g></r>"));
        let [f, h] = data_of(&form, TEMPLATE, &["f", "h"])[..] else {
            panic!("two fields");
        };
        assert_eq!(f, Some(DataNode::Created(0)));
        assert_eq!(f, h);
        assert_eq!(form.declined(), []);
    }

    /// Page 103: `parent` goes "back up the tree one level" in any DOM, so `$.parent.b` from the
    /// group `a` names `a`'s sibling `b`; above `xfa:data` is outside the data this merge reads.
    #[test]
    fn page_103_parent_climbs_one_level() {
        let (form, outline) = merged(
            "<subform name=\"r\"><subform name=\"a\">\
             <field name=\"f\"><bind match=\"dataRef\" ref=\"$.parent.b\"/></field>\
             <field name=\"g\"><bind match=\"dataRef\" ref=\"$data.parent.x\"/></field>\
             </subform></subform>",
            Some("<r><a><x>1</x></a><b>2</b></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  a[0] (Direct)\n    f[0] = \"2\" (Explicit)\n    g[0]\n"
        );
        assert_eq!(reasons(&form), [OUTSIDE_THE_DATA]);
    }

    /// Pages 92 and 125: `$record` and `$data` alone name the record and `xfa:data` themselves,
    /// so a subform referring to `$record` binds the record's data group.
    #[test]
    fn a_bare_record_reference_names_the_record() {
        let (form, outline) = merged(
            "<subform name=\"r\"><subform name=\"s\"><bind match=\"dataRef\" ref=\"$record\"/>\
             <field name=\"x\"/></subform></subform>",
            Some("<r><x>1</x></r>"),
        );
        assert_eq!(
            outline,
            "r[0] (Record)\n  s[0] (Explicit)\n    x[0] = \"1\" (Direct)\n"
        );
        assert_eq!(form.declined(), []);
    }

    /// Page 199: `match="dataRef"` is the template's word that a SOM expression names the data;
    /// a `bind` stating none names nothing, and the merge says so.
    #[test]
    fn a_data_reference_with_no_ref_is_declined() {
        let (form, outline) = merged(
            "<subform name=\"r\"><field name=\"f\"><bind match=\"dataRef\"/></field></subform>",
            Some("<r><f>1</f></r>"),
        );
        assert_eq!(outline, "r[0] (Record)\n  f[0]\n");
        assert_eq!(reasons(&form), [NO_REFERENCE]);
    }
}
