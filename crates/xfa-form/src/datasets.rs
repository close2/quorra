//! The `datasets` packet: the form's data, read, and written back where a host changes a field's
//! value.
//!
//! A host that holds a form's field values outside the packet — a viewer's widgets, a document
//! format's own field objects — and keeps the packet consistent with them hands each changed
//! value to [`Datasets::keep`] as a [`Change`], named by the field's SOM expression. What
//! obliges a host to keep the two consistent is its own format's rule, and it is stated where
//! that format is read (for this workspace, `pdf_model::xfa`). Here the obligation is XFA 3.3's
//! data binding run backwards: a value written to a field is written to the data value that
//! field binds (chapter 4).
//!
//! The packet is spliced, not re-serialised: the data values a person changed get new content, and
//! every other byte is the producer's but where the Data DOM the merge left differs from the
//! packet (ADR 7534). A packet that is written at all is written as that Data DOM: the nodes page
//! 199's explicit references and page 210's re-normalisation made are appended to their data
//! groups, the elements re-normalisation moved (pages 206–209) are cut from their place and
//! appended to their new group, each in the order the merge appended them, and a changed field's
//! value is written to the data node the merge bound it to. Page 205 is why: "If the
//! re-normalized Data DOM is subsequently written out in XML", the data takes the template's
//! structure. A save that changes no field writes no packet (ADR 2396), so a form nobody edits
//! keeps its producer's bytes.
//!
//! A field bound to an attribute of a data value (page 202) is written between the attribute's
//! quotes, the rest of the start tag the producer's. An empty merge's default data (page 172) is
//! written as the merge made it, into an `xfa:data` that held nothing (ADR 7542). The readers
//! ([`Bindings`]) answer what the same merge bound, so that what a save writes, what a reader
//! reads and what a redaction empties are one node (ADR 7541).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use super::canonical;
use super::config::Config;
use super::config::RecordRule;
use super::locale::{LocaleSet, Patterns};
use super::merge::{self, DataDom, DataNode, FormDom, MergeOptions};
use super::picture::{self, Category};
use super::template::{Binding, Class, Container, FormatTest, Template};
use super::xml::{self, Tree};

/// A field's new value, in the terms of the data value it binds (XFA 3.3 chapter 4).
///
/// Which of these a host's own representation of a value is — and so what a button's on value
/// is called in the host's format — is the host's to decide; this crate reads only the XFA side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Text: a text, numeric or date-and-time field's value as a person typed it, or the one
    /// value of a choice list.
    Text(String),
    /// Several values: a `choiceList` with `open="multiSelect"`, one per selected item (page 198).
    Choices(Vec<String>),
    /// A button turned on, with its on value: a `checkButton`'s first `items` value, or the on
    /// value of the exclusion group's button that is on (pages 195–197 and 759).
    On(String),
    /// A button turned off: a `checkButton`'s second `items` value, or an exclusion group with no
    /// button on.
    Off,
    /// No value: the field emptied.
    Cleared,
}

/// A `datasets` packet as read: its text, its elements, and where `xfa:data` and the record are.
#[derive(Debug, Clone)]
pub struct Datasets {
    text: String,
    tree: Tree,
    /// The `xfa:data` element.
    data: Option<usize>,
}

/// What [`Datasets::keep`] did: the packet's new text, if anything changed, and every field
/// whose value it could not keep consistent, with the reason.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// The whole packet (or the whole resource stream it is inside), spliced.
    pub text: Option<String>,
    /// The field as the change named it, and the sentence saying why its data value was not
    /// written.
    pub unkept: Vec<(String, String)>,
}

/// What a template container binds in the packet, as the merge bound it (XFA 3.3 pages 181–202).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bound {
    /// An element of the packet — a data value, or a data group — by its index in [`Datasets::tree`].
    Element(usize),
    /// An attribute of a data value, which page 202's step 3 binds a field or an exclusion group
    /// to: the element whose start tag states it, and its position among that element's
    /// attributes. [`Datasets::attribute_value`] says where its value lies in the text.
    Attribute {
        /// The element whose start tag states it.
        element: usize,
        /// Its position among the element's attributes.
        at: usize,
    },
}

/// The template merged with this packet once, asked what each container binds: what a reader
/// asking of many fields — a redaction, which asks of every field the document has — holds
/// rather than merging again for each ([`Datasets::bindings`]).
#[derive(Debug, Clone)]
pub struct Bindings<'a> {
    datasets: &'a Datasets,
    template: &'a Template,
    /// The merge, where it ran and had data; `None` for a merge this crate refuses and for an
    /// empty merge, whose made nodes the packet does not hold.
    form: Option<FormDom>,
    /// Each template container's form node in the first record's Form DOM, `None` where the
    /// merge made several, whose instance only a field's name picks.
    instances: HashMap<usize, Option<usize>>,
    /// The config packet's record rule, which the direct path reads the record by where the
    /// merge does not answer (page 531).
    rule: RecordRule,
}

/// The merge a written packet carries: its Form DOM, each container's one form node, and the
/// writer node of each node it made.
type Merged<'a> = (
    &'a FormDom,
    &'a HashMap<usize, Option<usize>>,
    &'a [Option<usize>],
);

/// Where a changed field's value is written: a writer node's content, or the value of one
/// attribute in a packet element's start tag.
enum Target {
    Node(usize),
    Attribute { node: usize, value: Range<usize> },
}

/// One node of the data as the writer sees it: an element of the packet, or one it adds.
struct Node {
    name: String,
    /// The packet's element this is; `None` for a node this writer adds.
    origin: Option<usize>,
    children: Vec<usize>,
    /// New content, already escaped markup.
    content: Option<String>,
    /// New attribute values: each the range of a value in the packet element's start tag and
    /// its replacement, already escaped.
    attributes: Vec<(Range<usize>, String)>,
    /// Whether it is a data group, which an element with nothing in it does not say by itself.
    group: bool,
}

/// What a start tag states so that an element with nothing in it is loaded as the data group it
/// is: XFA 3.3 pages 149–150, "By default empty elements are loaded as data values. To prevent
/// this, the data unloader writes out the author element with an attribute that marks it as a
/// dataGroup." The namespace is declared with it, as the page's Example 4.31 does, unless `element`
/// declares the prefix itself; empty where it states a node type already (ADR 9889).
fn group_mark(element: Option<&xml::Element>) -> String {
    const NAMESPACE: &str = "http://www.xfa.org/schema/xfa-data/1.0/";
    let declared = |prefix: &str| {
        let element = element?;
        let mut all = element.declarations.iter();
        all.find(|(own, _)| own == prefix).map(|(_, name)| name)
    };
    if element.is_some_and(|element| element.attribute("dataNode").is_some()) {
        return String::new();
    }
    match declared("xfa") {
        None => format!(" xmlns:xfa=\"{NAMESPACE}\" xfa:dataNode=\"dataGroup\""),
        Some(name) if name == NAMESPACE => " xfa:dataNode=\"dataGroup\"".to_owned(),
        // Another namespace has the usual prefix on this very element.
        Some(_) => format!(" xmlns:xfadata=\"{NAMESPACE}\" xfadata:dataNode=\"dataGroup\""),
    }
}

impl Node {
    /// Whether it is a data group and is written with nothing in it.
    fn is_an_empty_group(&self) -> bool {
        self.group && self.children.is_empty() && self.content.as_deref().is_none_or(str::is_empty)
    }
}

/// Counts one writer node looked at, in a test build.
fn look() {
    #[cfg(test)]
    LOOKED.with(|count| count.set(count.get().saturating_add(1)));
}

/// The writer node standing for the packet's element `element`. [`Datasets::overlay`] numbers the
/// packet's nodes in document order, which is the order of their elements, and every made node
/// comes after them, so the search is by halves.
fn node_of(nodes: &[Node], element: usize) -> Option<usize> {
    let at = nodes.partition_point(|node| node.origin.is_some_and(|origin| origin < element));
    (nodes.get(at)?.origin == Some(element)).then_some(at)
}

/// Each of `nodes`' children without what [`Datasets::replay`] moved away: `place` names the
/// parent each node was last put under, and of a node put twice under one parent the last place
/// stands. Done once after every move, because taking each element out of its parent's list as
/// it moves costs the list for each (ADR 9615).
fn settle(nodes: &mut [Node], place: &[Option<usize>]) {
    let mut settled = vec![false; nodes.len()];
    for (parent, node) in nodes.iter_mut().enumerate() {
        node.children.reverse();
        node.children.retain(|&child| {
            look();
            let here = place.get(child).copied().flatten() == Some(parent);
            here && settled
                .get_mut(child)
                .is_some_and(|done| !std::mem::replace(done, true))
        });
        node.children.reverse();
    }
}

/// The `datasets` packet of a form that states none: XFA 3.3 page 138's `xfa:data` with nothing
/// in it, inside the packet's element.
const EMPTY_PACKET: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                            <xfa:data/></xfa:datasets>";

/// The `xfa:data` of a packet that states none, its prefix declared on itself because the packet
/// may bind the namespace to another.
const EMPTY_DATA: &str = "<xfa:data xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"/>";

/// `text` with `inner` as the last child of `element`.
fn with_child(text: &str, element: &xml::Element, inner: &str) -> String {
    let (before, after) = match &element.content {
        Some(content) => (text.get(..content.end), text.get(content.end..)),
        None => (
            text.get(..element.start_end.start),
            text.get(element.start_end.end..),
        ),
    };
    // not a repair: the ranges are the parser's own, over the text it read.
    let (before, after) = (before.unwrap_or(text), after.unwrap_or_default());
    if element.content.is_some() {
        format!("{before}{inner}{after}")
    } else {
        format!("{before}>{inner}</{}>{after}", element.qualified)
    }
}

impl Datasets {
    /// The packet of a resource that holds none: an `xfa:data` with nothing in it, which a merge
    /// reads as page 172's empty merge and [`Self::keep`] writes the first record into (ADR
    /// 10535).
    ///
    /// # Errors
    ///
    /// None in practice: what is parsed is this module's own text.
    pub fn empty() -> Result<Self, xml::XmlError> {
        Self::within(
            EMPTY_PACKET.to_owned(),
            xml::parse(EMPTY_PACKET.as_bytes())?,
        )
    }

    /// The packet inside `text`, whose parse `tree` is: the packet alone, or a whole resource.
    ///
    /// Where the text holds no `datasets` element, or one without its `xfa:data`, it is read with
    /// the empty one put in, so that [`Self::text`] is the text a save writes the data into. A blank
    /// form is written without either, and the values a person fills in are owed a place in its data
    /// all the same (ADR 10535).
    ///
    /// # Errors
    ///
    /// [`xml::XmlError`] where the text with the empty element in it passes one of the parser's
    /// bounds.
    pub fn within(text: String, tree: Tree) -> Result<Self, xml::XmlError> {
        let (parent, missing) = match tree.first("datasets") {
            Some(datasets) if tree.child(datasets, "data").is_some() => {
                return Ok(Self::new(text, tree, datasets));
            }
            Some(datasets) => (datasets, EMPTY_DATA),
            None => (0, EMPTY_PACKET),
        };
        // A packet stands in the `xdp:xdp` root (XFA 3.3 page 1041); a text of another root is no
        // resource to put one in.
        let holds_it = |element: &&xml::Element| element.local == "xdp" || missing == EMPTY_DATA;
        let Some(parent) = tree.get(parent).filter(holds_it) else {
            return Ok(Self {
                text,
                tree,
                data: None,
            });
        };
        let text = with_child(&text, parent, missing);
        let tree = xml::parse(text.as_bytes())?;
        let data = tree
            .first("datasets")
            .and_then(|datasets| tree.child(datasets, "data"));
        Ok(Self { text, tree, data })
    }

    /// Reads the packet whose text is `text`, `datasets` being the element index of its
    /// `xfa:datasets` element in `tree`.
    #[must_use]
    pub fn new(text: String, tree: Tree, datasets: usize) -> Self {
        let data = tree.child(datasets, "data");
        Self { text, tree, data }
    }

    /// The text of the data value a field binds, as XFA 3.3 chapter 4 binds it; `None` where
    /// the packet holds none. A multiple-selection choice list's data group answers with its
    /// values joined by line feeds, which is how page 198 says the form sees them; a field bound
    /// to an attribute (page 202) answers with the attribute's value.
    ///
    /// The template is merged with the packet under the config's defaults for this one question;
    /// a reader asking of several fields, or of a form whose `config` packet states its records,
    /// asks [`Self::bindings`] once instead.
    #[must_use]
    pub fn value(&self, template: &Template, field: &str) -> Option<String> {
        self.bindings(template, &Config::default()).value(field)
    }

    /// What the template's container `target` binds in the packet, as [`Bindings::bound`] says,
    /// the template merged with the packet under the config's defaults for this one question.
    ///
    /// # Errors
    ///
    /// [`super::template::Unbindable`]: a binding this module does not follow.
    pub fn bound(
        &self,
        template: &Template,
        target: usize,
    ) -> Result<Option<Bound>, super::template::Unbindable> {
        self.bindings(template, &Config::default()).bound(target)
    }

    /// The template merged with this packet, under the form's `mergeMode` and its `config`
    /// packet's records, range and `adjustData` (pages 530–532 and 891), to be asked what each
    /// container binds.
    #[must_use]
    pub fn bindings<'a>(&'a self, template: &'a Template, config: &Config) -> Bindings<'a> {
        // What binds what does not rest on a value, so no locale is asked for.
        let mut options =
            MergeOptions::new(template.merge_mode().clone(), config, LocaleSet::default());
        options.unfollowed = None;
        // not a repair: a merge this crate refuses (a `mergeMode` page 847 does not list), and
        //   an empty merge, whose made nodes the packet does not hold, leave the template's own
        //   direct path to answer (ADR 7534); no value is replaced.
        let form = FormDom::merge(template, Some(self), &options)
            .ok()
            .filter(|form| !form.is_empty_merge());
        let instances = form.as_ref().map_or_default(instances);
        Bindings {
            datasets: self,
            template,
            form,
            instances,
            rule: config.records().rule.clone(),
        }
    }

    /// Where the value of the attribute at position `at` of the packet's element `element` lies
    /// in [`Self::text`]: the characters between its quotes, as written.
    #[must_use]
    pub fn attribute_value(&self, element: usize, at: usize) -> Option<Range<usize>> {
        self.tree.attribute_value_span(&self.text, element, at)
    }

    /// The element the template's direct path names (ADR 2396): what a binding answers where
    /// the merge does not — the reading every reader of this packet followed before the merge
    /// bound by ancestor and sibling matches, and still the one for a merge refused or empty.
    fn direct(&self, binding: Binding, rule: &RecordRule) -> Option<usize> {
        let (record, depth) = self.record(rule)?;
        match binding {
            Binding::Direct(steps) => self.walk(record, &steps),
            Binding::Global(steps, name) => steps
                .and_then(|steps| self.walk(record, &steps))
                .or_else(|| self.global(depth, &name)),
            Binding::Explicit { steps, from_data } => {
                self.walk(if from_data { self.data? } else { record }, &steps)
            }
            Binding::Nothing => None,
        }
    }

    /// The packet's text, which every element's ranges are offsets into.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The packet's elements.
    #[must_use]
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The `xfa:data` element, where the packet holds one.
    #[must_use]
    pub fn data(&self) -> Option<usize> {
        self.data
    }

    /// The record the static half writes into, and how many levels below `xfa:data` the records
    /// stand: the first record `rule` finds, which the root subform binds whatever the two are
    /// named (chapter 4 page 182). With no `record` element, page 531: "the data loader considers
    /// the document range to include one record of data represented by the first data group" —
    /// a data group, so a data value before it, an empty element among them (pages 137–138), is
    /// not the record. The merge's own reading ([`merge::find_records`]), so that a save writes
    /// where the merge binds (review 2318's X03; ADR 8841).
    fn record(&self, rule: &RecordRule) -> Option<(usize, usize)> {
        let (records, depth) = merge::find_records(&self.tree, self.data?, rule);
        Some((*records.first()?, depth))
    }

    fn walk(&self, from: usize, steps: &[(String, usize)]) -> Option<usize> {
        let mut at = from;
        for (name, index) in steps {
            at = self
                .tree
                .get(at)?
                .children
                .iter()
                .copied()
                .filter(|&child| self.tree.get(child).is_some_and(|c| &c.local == name))
                .nth(*index)?;
        }
        Some(at)
    }

    /// A global field's data: page 176's global data value of its name, in no record and no
    /// deeper than one ([`merge::global_values`], the merge's reading), the first of them,
    /// because the record is the first and page 247 picks the global whose index is the
    /// record's number.
    fn global(&self, record_depth: usize, name: &str) -> Option<usize> {
        merge::global_values(&self.tree, self.data?, record_depth)
            .get(name)?
            .first()
            .copied()
    }

    /// Writes each changed field's value into the data value it binds.
    ///
    /// `changes` name each field by a SOM expression — an XFAF form's field names are SOM
    /// expressions (XFA 3.3 chapter 2, *Field Names*, page 72) — with its new value; `locales` are the
    /// form's, which a numeric, date or time field's value is canonicalised in (ADR 2414);
    /// `config` is the form's `config` packet, whose default bind pictures a field with none of
    /// its own is written by, and whose extended mapping rules this program does not carry out
    /// leave every field named (XFA 3.3 chapter 15; ADR 2450).
    #[must_use]
    pub fn keep(
        &self,
        template: &Template,
        (locales, config): (&LocaleSet, &Config),
        changes: &[(String, Change)],
    ) -> Kept {
        let mut kept = Kept::default();
        if let Some(reason) = config.unfollowed() {
            kept.unkept = changes
                .iter()
                .map(|(name, _)| (name.clone(), reason.clone()))
                .collect();
            return kept;
        }
        let no_group = |changes: &[(String, Change)]| {
            changes
                .iter()
                .map(|(name, _)| {
                    (
                        name.clone(),
                        "the XFA datasets packet holds no data group for the form".to_owned(),
                    )
                })
                .collect()
        };
        let Some(data) = self.data else {
            kept.unkept = no_group(changes);
            return kept;
        };
        let record = self.record(&config.records().rule);
        let mut nodes = Vec::new();
        let data_node = self.overlay(data, &mut nodes);
        let record_node = record.and_then(|(element, _)| node_of(&nodes, element));
        // The merge this packet and template make, whose Data DOM a written packet carries. A
        // merge this crate refuses (a `mergeMode` page 847 does not list, ADR 7181) leaves the
        // template's own direct path.
        let options =
            MergeOptions::new(template.merge_mode().clone(), config, LocaleSet::default());
        // not a repair: a merge this crate refuses, or an empty merge that made no default data —
        //   one whose packet holds data but no record the merge recognises (page 136) — leaves no
        //   Data DOM to write, and the writer's own direct path binds instead (ADR 7534); no value
        //   of the file is replaced.
        let form = FormDom::merge(template, Some(self), &options)
            .ok()
            .filter(|form| !form.is_empty_merge() || !form.data_dom().made.is_empty());
        if form.is_none() && record_node.is_none() {
            kept.unkept = no_group(changes);
            return kept;
        }
        let made = match form
            .as_ref()
            .map(|form| self.replay(&mut nodes, form.data_dom()))
        {
            Some(Ok(made)) => made,
            Some(Err(reason)) => {
                kept.unkept = changes
                    .iter()
                    .map(|(name, _)| (name.clone(), reason.clone()))
                    .collect();
                return kept;
            }
            None => Vec::new(),
        };
        let instances = form.as_ref().map_or_default(instances);
        let merged = form
            .as_ref()
            .map(|form| (form, &instances, made.as_slice()));
        let mut any_kept = false;
        for (name, entered) in changes {
            match self.keep_one(
                (template, locales, config),
                (&mut nodes, merged),
                (data_node, record_node),
                record,
                name,
                entered,
            ) {
                Ok(()) => any_kept = true,
                Err(reason) => kept.unkept.push((name.clone(), reason)),
            }
        }
        if any_kept {
            kept.text = Some(self.spliced(&nodes, data_node));
        }
        kept
    }

    fn keep_one(
        &self,
        (template, locales, config): (&Template, &LocaleSet, &Config),
        (nodes, merged): (&mut Vec<Node>, Option<Merged<'_>>),
        (data_node, record_node): (usize, Option<usize>),
        record: Option<(usize, usize)>,
        name: &str,
        entered: &Change,
    ) -> Result<(), String> {
        let target = template
            .resolve(name)
            .ok_or("its name points at no field of the XFA template")?;
        let container = template
            .get(target)
            .ok_or("its name points at no field of the XFA template")?;
        let binding = template.binding(target).map_err(str::to_owned)?;
        let written_as = defaulted(config, container, &binding)?;
        let content = content(template, locales, target, &written_as, entered)?;
        writable(&content)?;
        if binding == Binding::Nothing {
            return Ok(());
        }
        let long_format = container.class == Class::ExclGroup
            && matches!(content, Content::Text(_))
            && merged.is_some_and(|merged| binds_a_group(merged.0, merged.1, target));
        // Before any data node is made: a value the bind picture cannot write makes none.
        let content = if long_format {
            content
        } else {
            through_picture(template, locales, target, &written_as, entered, content)?
        };
        writable(&content)?;
        let through_merge =
            merged.and_then(|merged| self.through_merge(merged, nodes, target, &binding));
        let no_record = "the XFA datasets packet holds no data group for the form";
        let node = match (through_merge, binding) {
            (Some(found), _) => found?,
            (None, Binding::Nothing) => return Ok(()),
            (None, Binding::Direct(steps)) => {
                Target::Node(descend(nodes, record_node.ok_or(no_record)?, &steps, true)?)
            }
            (None, Binding::Explicit { steps, from_data }) => Target::Node(descend(
                nodes,
                if from_data {
                    data_node
                } else {
                    record_node.ok_or(no_record)?
                },
                &steps,
                true,
            )?),
            (None, Binding::Global(steps, global)) => {
                let record_node = record_node.ok_or(no_record)?;
                // not a repair: no direct match leaves the global value, which page 176 names
                //   next; nothing is written in place of one.
                let direct =
                    steps.and_then(|steps| descend(nodes, record_node, &steps, false).ok());
                if let Some(node) = direct {
                    Target::Node(node)
                } else {
                    let element = record
                        .and_then(|(_, depth)| self.global(depth, &global))
                        .ok_or(
                            "it is bound globally, and no data value of its name is outside the record",
                        )?;
                    Target::Node(
                        node_of(nodes, element)
                            .ok_or("its global data value is not in the packet")?,
                    )
                }
            }
        };
        if long_format && let (Some(merged), Content::Text(on)) = (merged, &content) {
            let group = (template, locales, config, container);
            return self.keep_long_format(group, merged, nodes, on);
        }
        let node = match node {
            Target::Node(node) => node,
            Target::Attribute { node, value } => {
                // Page 202: an attribute is a data value holding one text, so a multiple
                // selection's several values have no spelling in it.
                let Content::Text(text) = content else {
                    return Err(
                        "its data value is an attribute of a data value (XFA 3.3 page \
                         202), which holds one text and not the several values of a multiple \
                         selection"
                            .to_owned(),
                    );
                };
                let target_node = nodes.get_mut(node).ok_or("the data node vanished")?;
                target_node.attributes.retain(|(range, _)| *range != value);
                target_node
                    .attributes
                    .push((value, xml::escape_attribute(&text)));
                return Ok(());
            }
        };
        let target_node = nodes.get_mut(node).ok_or("the data node vanished")?;
        if !target_node.children.is_empty() && !matches!(content, Content::Values(_)) {
            return Err(
                "its data value holds markup, which this program does not write".to_owned(),
            );
        }
        target_node.children.clear();
        target_node.group = matches!(content, Content::Values(_));
        target_node.content = Some(match content {
            Content::Text(text) => xml::escape(&text),
            Content::Values(values) => values.iter().fold(String::new(), |mut out, value| {
                let _ = write!(out, "<value>{}</value>", xml::escape(value));
                out
            }),
        });
        Ok(())
    }

    /// Writes the exclusion group `container`, whose data is a group holding a value for each
    /// button (page 197, Example 4.61's long exclusion format): the button whose on value is
    /// `on` is given it and every other its off value, each written by the button's own bind
    /// picture, or the config's for its data element (pages 176 and 527).
    fn keep_long_format(
        &self,
        (template, locales, config, container): (&Template, &LocaleSet, &Config, &Container),
        merged: Merged<'_>,
        nodes: &mut [Node],
        on: &str,
    ) -> Result<(), String> {
        let mut written = Vec::new();
        for &button in &container.children {
            let Some(field) = template.get(button).filter(|c| c.class == Class::Field) else {
                continue;
            };
            let bound = self
                .through_merge(merged, nodes, button, &Binding::Nothing)
                .ok_or("a button of its exclusion group is one the merge made several of")??;
            let Target::Node(node) = bound else {
                return Err("a button of its exclusion group binds an attribute".to_owned());
            };
            let value = item(field, 0);
            let value = if value == on { value } else { item(field, 1) };
            let mut written_as = field.clone();
            if written_as.pictures.bind.is_none()
                && let Some(named) = nodes.get(node)
            {
                let default = config.bind_pictures().of(&named.name)?;
                written_as.pictures.bind = default.map(str::to_owned);
            }
            let value = through_bind(template, locales, button, &written_as, &value)?;
            written.push((node, value));
        }
        for (node, value) in written {
            let node = nodes.get_mut(node).ok_or("the data node vanished")?;
            if !node.children.is_empty() {
                return Err(
                    "a button of its exclusion group binds a data value holding markup, \
                            which this program does not write"
                        .to_owned(),
                );
            }
            node.content = Some(xml::escape(&value));
        }
        Ok(())
    }

    /// The data subtree under `element` as writer nodes, numbered in document order.
    fn overlay(&self, element: usize, nodes: &mut Vec<Node>) -> usize {
        let at = nodes.len();
        let name = self
            .tree
            .get(element)
            .map_or_default(|e| e.local.to_string());
        nodes.push(Node {
            name,
            origin: Some(element),
            children: Vec::new(),
            content: None,
            attributes: Vec::new(),
            group: merge::element_is_group(&self.tree, element),
        });
        let children = self
            .tree
            .get(element)
            .map_or_default(|e| e.children.clone());
        for child in children {
            let node = self.overlay(child, nodes);
            if let Some(parent) = nodes.get_mut(at) {
                parent.children.push(node);
            }
        }
        at
    }

    /// The packet's text with every node that has new content, new children or children moved
    /// away spliced in.
    fn spliced(&self, nodes: &[Node], from: usize) -> String {
        let edits = self.edits(nodes, &self.tree.parents(), from);
        self.applied(0..self.text.len(), edits)
    }

    /// The text of `range` with `edits`, which lie inside it and do not overlap, made.
    fn applied(&self, range: Range<usize>, mut edits: Vec<(Range<usize>, String)>) -> String {
        edits.sort_by_key(|(edit, _)| edit.start);
        let mut out = String::with_capacity(range.len());
        let mut from = range.start;
        for (edit, text) in edits {
            // not a repair: a slice of this reader's own text between edit ranges it computed, not
            // a value the file states.
            out.push_str(self.text.get(from..edit.start).unwrap_or(""));
            out.push_str(&text);
            from = edit.end;
        }
        out.push_str(self.text.get(from..range.end).unwrap_or(""));
        out
    }

    /// The edits inside the packet's element that the writer node `from` stands for: new
    /// content, the children moved away cut out, and the children made or moved under it
    /// appended after its content. `parents` is each of the packet's elements' parent.
    fn edits(
        &self,
        nodes: &[Node],
        parents: &[Option<usize>],
        from: usize,
    ) -> Vec<(Range<usize>, String)> {
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut pending = vec![from];
        while let Some(at) = pending.pop() {
            let Some(node) = nodes.get(at) else {
                continue;
            };
            let Some(origin) = node.origin else {
                continue;
            };
            let Some(element) = self.tree.get(origin) else {
                continue;
            };
            edits.extend(node.attributes.iter().cloned());
            let mut added = String::new();
            if node.content.is_none() {
                let mut stays = HashSet::new();
                for &child in &node.children {
                    look();
                    match nodes.get(child).and_then(|c| c.origin) {
                        Some(own) if parents.get(own).copied().flatten() == Some(origin) => {
                            stays.insert(own);
                            pending.push(child);
                        }
                        _ => added.push_str(&self.rendered(nodes, parents, child)),
                    }
                }
                // A child of the packet no longer among the node's children was moved (pages
                // 206–209): its text is cut here and written where it went.
                for own in &element.children {
                    if !stays.contains(own)
                        && let Some(moved) = self.tree.get(*own)
                    {
                        edits.push((moved.start..moved.end, String::new()));
                    }
                }
            }
            let inner = match &node.content {
                Some(content) => Some(content.clone()),
                None if !added.is_empty() => Some(added),
                None => None,
            };
            let mark = if node.is_an_empty_group() {
                group_mark(Some(element))
            } else {
                String::new()
            };
            if element.content.is_some() && !mark.is_empty() {
                edits.push((
                    element.start_end.start..element.start_end.start,
                    mark.clone(),
                ));
            }
            if let Some(inner) = inner {
                match (&element.content, &node.content) {
                    (Some(range), Some(_)) => edits.push((range.clone(), inner)),
                    (Some(range), None) => edits.push((range.end..range.end, inner)),
                    (None, _) => edits.push((
                        element.start_end.clone(),
                        format!("{mark}>{inner}</{}>", element.qualified),
                    )),
                }
            }
        }
        edits
    }

    /// The writer node `at`, made or moved, as markup: a moved element's own text with the
    /// edits inside it, a made node's start and end tags around its content.
    fn rendered(&self, nodes: &[Node], parents: &[Option<usize>], at: usize) -> String {
        let Some(node) = nodes.get(at) else {
            return String::new();
        };
        if let Some(element) = node.origin.and_then(|origin| self.tree.get(origin)) {
            return self.applied(element.start..element.end, self.edits(nodes, parents, at));
        }
        let inner: String = match &node.content {
            Some(content) => content.clone(),
            None => node
                .children
                .iter()
                .map(|&child| self.rendered(nodes, parents, child))
                .collect(),
        };
        let mark = if node.is_an_empty_group() {
            group_mark(None)
        } else {
            String::new()
        };
        format!("<{0}{mark}>{inner}</{0}>", node.name)
    }

    /// Replays the merge's Data DOM ([`DataDom`]) onto the writer's nodes, in the order the merge
    /// appended: each made node added after its group's children so far, each moved element
    /// taken from its parent and added after its new group's. Answers each made node's writer
    /// node, by its index among the made.
    ///
    /// # Errors
    ///
    /// The sentence naming a Data DOM this writer cannot write: a move out from under a namespace
    /// declaration the element's new ancestors do not make, which its text would need and which
    /// this writer does not carry over, or a made name XML cannot spell.
    fn replay(&self, nodes: &mut Vec<Node>, dom: &DataDom) -> Result<Vec<Option<usize>>, String> {
        // The writer node each is under, and whether any of the packet's has moved.
        let mut place: Vec<Option<usize>> = vec![None; nodes.len()];
        for (at, node) in nodes.iter().enumerate() {
            for &child in &node.children {
                if let Some(slot) = place.get_mut(child) {
                    *slot = Some(at);
                }
            }
        }
        let mut any_moved = false;
        let parents = self.tree.parents();
        let mut made: Vec<Option<usize>> = vec![None; dom.made.len()];
        for &(node, parent) in &dom.appends {
            let parent_at = match parent {
                DataNode::Element(at) => node_of(nodes, at),
                DataNode::Created(at) => made.get(at).copied().flatten(),
                DataNode::Attribute { .. } => None,
            }
            .ok_or("the merge's Data DOM names a data group the packet does not hold")?;
            let node_at = match node {
                DataNode::Element(at) => {
                    let moved = node_of(nodes, at)
                        .ok_or("the merge's Data DOM moves an element the packet does not hold")?;
                    self.declarations_kept(at, parent, dom, &parents)?;
                    any_moved = true;
                    if let Some(slot) = place.get_mut(moved) {
                        *slot = Some(parent_at);
                    }
                    moved
                }
                DataNode::Created(index) => {
                    let m = dom
                        .made
                        .get(index)
                        .ok_or("the merge's Data DOM names a node it did not make")?;
                    if !xml::is_name(&m.name) {
                        return Err(format!(
                            "the merge made a data node named {:?}, which is no XML name",
                            m.name
                        ));
                    }
                    let added = nodes.len();
                    place.push(Some(parent_at));
                    nodes.push(Node {
                        name: m.name.clone(),
                        origin: None,
                        children: Vec::new(),
                        content: (!m.group).then(|| xml::escape(&m.text)),
                        attributes: Vec::new(),
                        group: m.group,
                    });
                    if let Some(slot) = made.get_mut(index) {
                        *slot = Some(added);
                    }
                    added
                }
                DataNode::Attribute { .. } => {
                    return Err("the merge's Data DOM moves an attribute".to_owned());
                }
            };
            nodes
                .get_mut(parent_at)
                .ok_or("the data node vanished")?
                .children
                .push(node_at);
        }
        if any_moved {
            settle(nodes, &place);
        }
        Ok(made)
    }

    /// Whether the element at `at`, moved under `parent`, keeps every namespace declaration its
    /// text may rely on: each element above it in the packet that its new place is not under
    /// must declare none.
    fn declarations_kept(
        &self,
        at: usize,
        parent: DataNode,
        dom: &DataDom,
        parents: &[Option<usize>],
    ) -> Result<(), String> {
        let chain = |from: Option<usize>| {
            let mut chain = Vec::new();
            let mut current = from;
            while let Some(element) = current {
                chain.push(element);
                current = parents.get(element).copied().flatten();
            }
            chain
        };
        // The packet's element the new place is under: the parent itself, or the element the
        // made groups above it were made under. A made node's parent was made before it, so
        // the walk ends within as many steps as there are made nodes.
        let mut above = parent;
        let mut steps = dom.made.len();
        let landing = loop {
            match above {
                DataNode::Element(element) => break Some(element),
                DataNode::Created(index) if steps > 0 => {
                    steps = steps.saturating_sub(1);
                    match dom.made.get(index) {
                        Some(m) => above = m.parent,
                        None => break None,
                    }
                }
                DataNode::Created(_) | DataNode::Attribute { .. } => break None,
            }
        };
        let landing = landing.and_then(|landing| self.tree.get(landing));
        let lost = chain(parents.get(at).copied().flatten())
            .into_iter()
            .any(|element| {
                self.tree.get(element).is_some_and(|above| {
                    let over =
                        landing.is_some_and(|new| above.start <= new.start && new.end <= above.end);
                    !over && !above.declarations.is_empty()
                })
            });
        if lost {
            return Err(
                "re-normalisation moves a data node out from under a namespace declaration its \
                 new place does not make, which this writer does not carry over (XFA 3.3 pages \
                 203–209)"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Where the merge bound the template container `target` once re-normalisation is done: a
    /// writer node, or an attribute's value in a packet element's start tag (page 202); `None`
    /// where the merge made no one form node of it in the first record's Form DOM — a container
    /// repeated by `occur`, whose instance the field's name picks — and the template's own direct
    /// path is followed instead.
    fn through_merge(
        &self,
        (form, instances, made): Merged<'_>,
        nodes: &[Node],
        target: usize,
        binding: &Binding,
    ) -> Option<Result<Target, String>> {
        let only = (*instances.get(&target)?)?;
        let in_packet = |element: usize| {
            node_of(nodes, element).ok_or_else(|| "its data value is not in the packet".to_owned())
        };
        Some(match form.data_of(only) {
            Some(DataNode::Element(element)) => in_packet(element).map(Target::Node),
            Some(DataNode::Created(index)) => made
                .get(index)
                .copied()
                .flatten()
                .map(Target::Node)
                .ok_or_else(|| "the data value the merge made for it was not written".to_owned()),
            Some(DataNode::Attribute { element, at }) => in_packet(element).and_then(|node| {
                let value = self.attribute_value(element, at).ok_or_else(|| {
                    "its data value is an attribute of a data value (XFA 3.3 page 202) whose \
                     value this writer does not find in the packet's start tag"
                        .to_owned()
                })?;
                Ok(Target::Attribute { node, value })
            }),
            None if matches!(binding, Binding::Global(..)) => Err(
                "it is bound globally, and no data value of its name is outside the record"
                    .to_owned(),
            ),
            None => Err(
                "the merge binds it to no data value, and with re-normalisation off (its config's \
                 adjustData, XFA 3.3 page 891) none is made for it"
                    .to_owned(),
            ),
        })
    }

    /// The packet's text with the merge's Data DOM written (pages 203–210), whatever the fields
    /// hold: what a save that changes a field writes around the change.
    #[cfg(test)]
    pub(crate) fn written(&self, form: &FormDom) -> Result<String, String> {
        let data = self.data.ok_or("no xfa:data")?;
        let mut nodes = Vec::new();
        let data_node = self.overlay(data, &mut nodes);
        self.replay(&mut nodes, form.data_dom())?;
        Ok(self.spliced(&nodes, data_node))
    }
}

impl Bindings<'_> {
    /// What the template's container `target` binds in the packet, as the merge bound it once
    /// re-normalisation is done (pages 181–210): the element of a direct, an ancestor, a sibling,
    /// a global or an explicit match, or the attribute of page 202's step 3. `Ok(None)` where it
    /// binds nothing the packet holds — no record, a binding to nothing, no data matched, or a node
    /// the merge made (pages 199 and 210), which exists only in the Data DOM until a save writes
    /// it. Where the merge does not answer — refused, empty, or a container it made several form
    /// nodes of — the template's own direct path does, as the writer's does (ADR 7534).
    ///
    /// # Errors
    ///
    /// [`super::template::Unbindable`]: a binding this module does not follow.
    pub fn bound(&self, target: usize) -> Result<Option<Bound>, super::template::Unbindable> {
        let binding = self.template.binding(target)?;
        if let Some(form) = &self.form
            && let Some(&Some(node)) = self.instances.get(&target)
        {
            return Ok(match form.data_of(node) {
                Some(DataNode::Element(element)) => Some(Bound::Element(element)),
                Some(DataNode::Attribute { element, at }) => Some(Bound::Attribute { element, at }),
                Some(DataNode::Created(_)) | None => None,
            });
        }
        Ok(self
            .datasets
            .direct(binding, &self.rule)
            .map(Bound::Element))
    }

    /// The packet's elements, which every [`Bound`] is an index into.
    #[must_use]
    pub fn tree(&self) -> &Tree {
        &self.datasets.tree
    }

    /// Every binding the merge made to a node of the packet, in whatever record and however many
    /// instances a container has: the template container and what one form node of it binds. None
    /// where the merge does not answer, whose bindings [`Self::bound`] gives container by
    /// container.
    pub fn merged(&self) -> impl Iterator<Item = (usize, Bound)> + '_ {
        self.form.iter().flat_map(|form| {
            form.nodes().iter().enumerate().filter_map(|(at, node)| {
                let bound = match form.data_of(at)? {
                    DataNode::Element(element) => Bound::Element(element),
                    DataNode::Attribute { element, at } => Bound::Attribute { element, at },
                    DataNode::Created(_) => return None,
                };
                Some((node.template, bound))
            })
        })
    }

    /// The text of the data value the field named `field` binds, as [`Datasets::value`] says. An
    /// exclusion group bound to a data group answers with the value of the button that is on:
    /// "both of the above data formats end up looking the same" (page 197).
    #[must_use]
    pub fn value(&self, field: &str) -> Option<String> {
        let target = self.template.resolve(field)?;
        if let (Some(form), Some(container)) = (&self.form, self.template.get(target))
            && container.class == Class::ExclGroup
            && binds_a_group(form, &self.instances, target)
        {
            let on = container.children.iter().find_map(|button| {
                let node = form.nodes().get((*self.instances.get(button)?)?)?;
                let field = self.template.get(*button)?;
                node.value.clone().filter(|value| *value == item(field, 0))
            });
            // not a repair: with no button on, the group is off, which its short format writes as
            //   an empty value.
            return Some(on.unwrap_or_default());
        }
        let tree = &self.datasets.tree;
        // not a repair: a binding this module does not follow declines (None): no data value is
        //   read, and nothing is put in place of one.
        match self.bound(target).ok()?? {
            Bound::Attribute { element, at } => tree
                .get(element)?
                .attributes
                .get(at)
                .map(|(_, value)| value.clone()),
            Bound::Element(found) => {
                let element = tree.get(found)?;
                if element.children.is_empty() {
                    return Some(element.text.clone());
                }
                let values: Vec<&str> = element
                    .children
                    .iter()
                    .filter_map(|&child| tree.get(child))
                    .map(|child| child.text.as_str())
                    .collect();
                Some(values.join("\n"))
            }
        }
    }
}

/// Refuses content the packet cannot hold.
///
/// XFA 3.3 page 417: a value holding a character XML 1.0 cannot carry cannot be saved to an XML
/// data document, and writing it raw would leave a packet no conforming reader opens, losing
/// every field's data with it. Replacing the character would write a value other than the one the
/// host holds, which the packet is kept to agree with; the field is named as unkept instead, as
/// every other value this writer cannot write is (ADR 7141).
fn writable(content: &Content) -> Result<(), String> {
    let written = match content {
        Content::Text(text) => xml::first_unwritable(text),
        Content::Values(values) => values.iter().find_map(|value| xml::first_unwritable(value)),
    };
    match written {
        Some(character) => Err(format!(
            "its value holds U+{:04X}, a character XML 1.0 cannot carry, so the datasets packet \
             cannot hold it (XFA 3.3 page 417)",
            u32::from(character)
        )),
        None => Ok(()),
    }
}

/// Whether the one form node of the template container `target` binds a data group: of an
/// exclusion group, page 197's long format.
fn binds_a_group(form: &FormDom, instances: &HashMap<usize, Option<usize>>, target: usize) -> bool {
    let node = instances.get(&target).copied().flatten();
    node.and_then(|node| form.nodes().get(node))
        .is_some_and(|node| node.binds_a_group)
}

/// Each template container's one form node in the first record's Form DOM, `None` for a
/// container the merge made several form nodes of there.
fn instances(form: &FormDom) -> HashMap<usize, Option<usize>> {
    let mut instances: HashMap<usize, Option<usize>> = HashMap::new();
    let Some(&root) = form.roots().first() else {
        return instances;
    };
    let mut pending = vec![root];
    while let Some(at) = pending.pop() {
        let Some(node) = form.node(at) else {
            continue;
        };
        instances
            .entry(node.template)
            .and_modify(|one| *one = None)
            .or_insert(Some(at));
        pending.extend(node.children.iter().rev());
    }
    instances
}

/// Follows `steps` from `from`, adding a node where the data lacks one and `create` allows.
///
/// Chapter 4 adds a data node for a field that matched none (page 195 under `matchTemplate`,
/// page 210's re-normalisation under `consumeData`), appended after the group's existing
/// children; this does the same, and only where the missing node is the next of its name, so an
/// index past a gap is said rather than filled with nodes nobody's template asked for. The last
/// step is the field's own data value, and the ones before it are groups.
fn descend(
    nodes: &mut Vec<Node>,
    from: usize,
    steps: &[(String, usize)],
    create: bool,
) -> Result<usize, String> {
    let mut at = from;
    for (depth, (name, index)) in steps.iter().enumerate() {
        let parent = nodes.get(at).ok_or("the data node vanished")?;
        let same: Vec<usize> = parent
            .children
            .iter()
            .copied()
            .filter(|&child| nodes.get(child).is_some_and(|c| &c.name == name))
            .collect();
        at = match same.get(*index) {
            Some(&found) => found,
            None if create && same.len() == *index && xml::is_name(name) => {
                if parent.content.is_some() {
                    return Err("its data group is a data value in the packet".to_owned());
                }
                let added = nodes.len();
                nodes.push(Node {
                    name: name.clone(),
                    origin: None,
                    children: Vec::new(),
                    content: None,
                    attributes: Vec::new(),
                    group: depth.saturating_add(1) < steps.len(),
                });
                if let Some(parent) = nodes.get_mut(at) {
                    parent.children.push(added);
                }
                added
            }
            None => {
                return Err(format!(
                    "the data holds {} node(s) named {name} where its binding needs number {}",
                    same.len(),
                    index.saturating_add(1)
                ));
            }
        };
    }
    Ok(at)
}

/// A data value's new content, before escaping.
enum Content {
    Text(String),
    Values(Vec<String>),
}

/// What a container's data value holds for a [`Change`], by the container's `ui`.
///
/// - A check button's value is the first of its `items` when on and the second when off, an
///   absent one being empty (XFA 3.3's `checkButton`, page 759).
/// - An exclusion group's value is the on value of the button that is on, and empty when none
///   is (chapter 4, pages 195–197, the group named and its buttons not).
/// - A choice list's is the export value; with `open="multiSelect"` its data is a group of
///   `value` elements, one per selection (page 198).
/// - A text, numeric or date-and-time field's is the text a person typed, canonicalised as
///   [`typed`] says.
fn content(
    template: &Template,
    locales: &LocaleSet,
    target: usize,
    container: &Container,
    entered: &Change,
) -> Result<Content, String> {
    let mismatch = || "its value is not the kind of value its XFA field holds".to_owned();
    if container.class == Class::ExclGroup {
        return match entered {
            Change::On(export) => {
                let on = container
                    .children
                    .iter()
                    .filter_map(|&child| template.get(child))
                    .filter_map(|button| button.items.first())
                    .filter_map(|(_, values)| values.first())
                    .any(|value| value == export);
                if on {
                    Ok(Content::Text(export.clone()))
                } else {
                    Err(format!(
                        "no button of its exclusion group has the on value {export:?}"
                    ))
                }
            }
            Change::Off | Change::Cleared => Ok(Content::Text(String::new())),
            Change::Text(_) | Change::Choices(_) => Err(mismatch()),
        };
    }
    if container.rich {
        return Err(
            "its XFA value is rich text, whose data is markup this program does not write"
                .to_owned(),
        );
    }
    let (ui, open) = container
        .ui
        .as_ref()
        .map(|(ui, open)| (ui.as_str(), open.as_deref()))
        .ok_or("its XFA field states no ui")?;
    match (ui, entered) {
        ("checkButton", Change::On(_)) => Ok(Content::Text(item(container, 0))),
        ("checkButton", Change::Off | Change::Cleared) => Ok(Content::Text(item(container, 1))),
        ("choiceList", Change::Choices(values)) if open == Some("multiSelect") => {
            Ok(Content::Values(values.clone()))
        }
        ("choiceList", Change::Text(value)) if open == Some("multiSelect") => {
            Ok(Content::Values(vec![value.clone()]))
        }
        ("choiceList", Change::Cleared) if open == Some("multiSelect") => {
            Ok(Content::Values(Vec::new()))
        }
        ("choiceList", Change::Choices(values)) if values.len() == 1 => {
            Ok(Content::Text(values.concat()))
        }
        ("choiceList", Change::Text(value)) => Ok(Content::Text(value.clone())),
        (
            "choiceList" | "textEdit" | "passwordEdit" | "numericEdit" | "dateTimeEdit",
            Change::Cleared,
        ) => Ok(Content::Text(String::new())),
        ("textEdit" | "passwordEdit" | "numericEdit" | "dateTimeEdit", Change::Text(value)) => {
            typed(template, locales, target, container, ui, value).map(Content::Text)
        }
        (
            "checkButton" | "choiceList" | "textEdit" | "passwordEdit" | "numericEdit"
            | "dateTimeEdit",
            _,
        ) => Err(mismatch()),
        (other, _) => Err(format!(
            "its XFA {other} holds a value no change of this crate's writes"
        )),
    }
}

/// The data value of a text, numeric or date-and-time field a person typed `value` into: XFA 3.3
/// chapter 4's input parsing (pages 162–164) turns what was typed into the canonical form the
/// Form DOM holds (page 156, chapter 24), the `validate` picture's format test decides whether the
/// data takes it (page 162), and the `bind` picture writes it in the data's own format (page 176).
///
/// - **The format test**: page 382 passes a value its `validate` picture can format, and page 162
///   updates the data only once the test succeeds. A value the test fails is named and not
///   written, at `error` (page 385's refusal) and at `warning`, page 880's default, alike: a
///   warning's override is the person's to give (page 385), and a save asks no one (ADR 2434).
///   Page 396 exempts an empty value, and `formatTest="disabled"` turns the test off.
/// - **The `bind` picture**: page 176 converts the data from canonical into its local format
///   when it is saved, so the data value is the canonical value written out by it. A value it
///   cannot write is written canonical, as page 493 has a widget show a value its picture cannot
///   format just as it is, and as Rule 2 reads such data back (ADR 2434).
fn typed(
    template: &Template,
    locales: &LocaleSet,
    target: usize,
    container: &Container,
    ui: &str,
    value: &str,
) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let canonical = canonical_text(template, locales, target, container, ui, value)
        .map_err(|cannot| cannot.reason)?;
    let pictures = &container.pictures;
    match format_test(container, locales, &canonical) {
        Formatted::Untested | Formatted::Passes => {}
        Formatted::Fails { level } => {
            // Page 383: the form designer's message for the test where the form gives one.
            let said = pictures
                .message("formatTest")
                .map_or_default(|said| format!(" — its form's message for it is {said:?}"));
            return Err(format!(
                "its value {:?} fails its validate picture's format test (XFA 3.3 \
                 page 382) at the level {level}{said}, and page 162 updates the data only \
                 once the test succeeds; a warning's override (page 385) is the person's, \
                 and this save asks no one",
                canonical.value
            ));
        }
        Formatted::Unrun(reason) => {
            return Err(format!(
                "its validate picture's format test (XFA 3.3 page 382) cannot be run: {reason}"
            ));
        }
    }
    by_bind(container, locales, &canonical)
}

/// `content` as the data of the container `target` holds it. A text a person typed is written by
/// the bind picture once its format test is passed ([`typed`]); every other content is the form's
/// canonical value still, and is written by it here.
fn through_picture(
    template: &Template,
    locales: &LocaleSet,
    target: usize,
    container: &Container,
    entered: &Change,
    content: Content,
) -> Result<Content, String> {
    let write = |value: &str| through_bind(template, locales, target, container, value);
    Ok(match content {
        Content::Text(text) if matches!(entered, Change::Text(_)) && !chosen(container) => {
            Content::Text(text)
        }
        Content::Text(text) => Content::Text(write(&text)?),
        Content::Values(values) => {
            let written: Result<_, String> = values.iter().map(|value| write(value)).collect();
            Content::Values(written?)
        }
    })
}

/// The canonical `value` of the container `target` as its data holds it: page 176, "the bind
/// picture is used in the reverse direction to convert the data from canonical format into local
/// format", whatever widget the value was chosen with (ADR 9652).
fn through_bind(
    template: &Template,
    locales: &LocaleSet,
    target: usize,
    container: &Container,
    value: &str,
) -> Result<String, String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    // not a repair: a container with no `ui` leaves the hint to its value type alone (page 1157).
    let ui = container.ui.as_ref().map_or("", |(ui, _)| ui.as_str());
    let canonical = Canonical {
        value: value.to_owned(),
        hint: value_hint(container, ui),
        locale: locales.prevailing(template.locale(target)),
    };
    by_bind(container, locales, &canonical)
}

/// `canonical` written out by `container`'s bind picture, or as it is where there is none.
fn by_bind(
    container: &Container,
    locales: &LocaleSet,
    canonical: &Canonical,
) -> Result<String, String> {
    let written = match &container.pictures.bind {
        None => None,
        Some(bind) => picture::format(
            bind,
            canonical.hint,
            &canonical.locale,
            locales,
            &canonical.value,
        )
        .map_err(|reason| format!("its bind picture cannot write its data: {reason}"))?,
    };
    // not a repair: XFA 3.3 page 527, "if the data does not match the picture clause the
    //   picture clause has no effect", so the canonical value is what is written.
    Ok(written.unwrap_or_else(|| canonical.value.clone()))
}

/// Whether `container`'s value is one its form lists rather than one a person types.
fn chosen(container: &Container) -> bool {
    container.class == Class::ExclGroup
        || matches!(
            container.ui.as_ref().map(|(ui, _)| ui.as_str()),
            Some("choiceList" | "checkButton")
        )
}

/// A typed value in the Form DOM's canonical form, with what was read to get it there.
#[derive(Debug)]
pub struct Canonical {
    /// The canonical value (chapter 24), the one page 382's validation tests are run against.
    pub value: String,
    hint: picture::Hint,
    locale: String,
}

/// Why a typed value has no canonical form this reader can name.
#[derive(Debug)]
pub struct Cannot {
    /// The sentence saying so.
    pub reason: String,
    /// Whether the reason is that a numeric field's text is no number (page 156), which is a
    /// value the field's type cannot hold and not a limit of this reader.
    pub not_a_number: bool,
}

impl From<String> for Cannot {
    fn from(reason: String) -> Self {
        Self {
            reason,
            not_a_number: false,
        }
    }
}

/// The canonical value of the non-empty `value` a person typed into the `ui` field `container`:
/// chapter 4's input parsing (pages 162–164) by the picture hint its value type gives and the
/// prevailing locale at `target`.
///
/// # Errors
///
/// [`Cannot`]: the text has no canonical form this reader can name.
pub fn canonical_text(
    template: &Template,
    locales: &LocaleSet,
    target: usize,
    container: &Container,
    ui: &str,
    value: &str,
) -> Result<Canonical, Cannot> {
    let hint = value_hint(container, ui);
    let locale = locales.prevailing(template.locale(target));
    let value = canonicalized(locales, container, ui, value, hint, &locale)?;
    Ok(Canonical {
        value,
        hint,
        locale,
    })
}

/// How a container's value type, or its `ui` where the type says nothing, breaks a tie between
/// the categories a picture's symbols allow (page 1157).
pub(crate) fn value_hint(container: &Container, ui: &str) -> picture::Hint {
    match container.value_type.as_deref() {
        Some("date") => Some(Category::Date),
        Some("time") => Some(Category::Time),
        Some("integer" | "decimal" | "float") => Some(Category::Num),
        Some("text") => Some(Category::Text),
        _ if ui == "numericEdit" => Some(Category::Num),
        _ => None,
    }
}

/// What a `validate` picture's format test made of a canonical value.
#[derive(Debug)]
pub enum Formatted {
    /// The container states no picture or turns the test off.
    Untested,
    /// The picture can format the value (page 382).
    Passes,
    /// The picture cannot, at the level `formatTest` gives (pages 384–385).
    Fails {
        /// `error` or `warning`.
        level: &'static str,
    },
    /// The picture is one this reader does not read, or XFA leaves undefined.
    Unrun(String),
}

/// Page 382's format test of `canonical` by `container`'s `validate` picture.
#[must_use]
pub fn format_test(container: &Container, locales: &LocaleSet, canonical: &Canonical) -> Formatted {
    let pictures = &container.pictures;
    let Some(validate) = &pictures.validate else {
        return Formatted::Untested;
    };
    if pictures.format_test == FormatTest::Disabled {
        return Formatted::Untested;
    }
    let level = match pictures.format_test {
        FormatTest::Error => "error",
        FormatTest::Warning | FormatTest::Disabled => "warning",
    };
    match picture::format(
        validate,
        canonical.hint,
        &canonical.locale,
        locales,
        &canonical.value,
    ) {
        Ok(Some(_)) => Formatted::Passes,
        Ok(None) => Formatted::Fails { level },
        Err(reason) => Formatted::Unrun(reason),
    }
}

/// What a person typed as the Form DOM's canonical value: chapter 4's input parsing (pages
/// 162–164).
///
/// - **Rule 2**: with an edit picture (`ui`'s), the first alternative that matches gives the
///   canonical value; where none matches, the text is taken to be canonical already and is
///   written as typed — page 163's French word for two stays as it was typed. Rule 2 names a
///   `bind` picture beside the edit picture, and page 177 treats a script assigning a value as a
///   person typing one through it, so a field with no edit picture is parsed by its `bind`.
/// - **Rule 2A**: with neither, a `date`, `time`, `float` or `decimal` value is parsed by the
///   locale's default picture — the `med` date or time pattern, the `numeric` number pattern —
///   and accepted as typed where it is already canonical. Page 166 adds that a number is
///   localised only where the `ui` is `numericEdit`, so a `float` or `decimal` elsewhere is not.
/// - **Page 156's exception**: in a `numericEdit` field, text that is not a number counts as
///   zero. Writing zero beside a host's value that says otherwise would not keep the two
///   consistent, so such a field is named and not written.
/// - A `dateTime` with no picture is written where it is already canonical and named otherwise:
///   Rule 4 (page 165) joins the default date and time pictures with a `T` and page 1156 with a
///   space, and this program does not choose between them for a person's input.
fn canonicalized(
    locales: &LocaleSet,
    container: &Container,
    ui: &str,
    value: &str,
    hint: picture::Hint,
    locale: &str,
) -> Result<String, Cannot> {
    let value_type = container.value_type.as_deref();
    let numeric = ui == "numericEdit";
    let as_typed = || -> Result<String, Cannot> {
        if numeric && !canonical::is_number(value) {
            return Err(Cannot {
                reason: format!(
                    "its value {value:?} is not a number, which XFA 3.3 page 156 evaluates as zero \
                     in a numeric field, and a zero beside that value would not be consistent \
                     with it"
                ),
                not_a_number: true,
            });
        }
        Ok(value.to_owned())
    };
    let pictures = &container.pictures;
    if let Some(edit) = pictures.edit.as_ref().or(pictures.bind.as_ref()) {
        return match picture::canonicalize(edit, hint, locale, locales, value)? {
            Some(canonical) => Ok(canonical),
            None => as_typed(),
        };
    }
    let default = match value_type {
        Some("date") => Some((Patterns::Date, "med")),
        Some("time") => Some((Patterns::Time, "med")),
        Some("decimal" | "float") if numeric => Some((Patterns::Number, "numeric")),
        Some("dateTime") if canonical::is_date_time(value) => return Ok(value.to_owned()),
        Some("dateTime") => {
            return Err(format!(
                "its value {value:?} is a date-time typed with no edit picture, which XFA 3.3 reads \
                 by a default page 165 joins with a T and page 1156 with a space"
            )
            .into());
        }
        _ => None,
    };
    let Some((which, name)) = default else {
        return as_typed();
    };
    let already = match which {
        Patterns::Date => canonical::is_date(value),
        Patterns::Time => canonical::is_time(value),
        Patterns::Number => canonical::is_number(value),
    };
    let parsed = locales
        .pattern(locale, which, name)
        .and_then(|pattern| picture::canonicalize(pattern, hint, locale, locales, value));
    match parsed {
        Ok(Some(canonical)) => Ok(canonical),
        Ok(None) => as_typed(),
        Err(_) if already => Ok(value.to_owned()),
        Err(reason) => Err(reason.into()),
    }
}

/// `container` with the default bind picture XFA 3.3 page 527 gives it where its template states
/// none: the `config` packet's `transform` naming the data element it binds, which a direct match
/// and an explicit reference name by their last step and a global binding by its name. A container
/// bound to nothing binds no data element for a `transform` to name (ADR 2450).
fn defaulted(
    config: &Config,
    container: &Container,
    binding: &Binding,
) -> Result<Container, String> {
    let mut container = container.clone();
    if container.pictures.bind.is_none() {
        let named = match binding {
            Binding::Direct(steps) | Binding::Explicit { steps, .. } => {
                steps.last().map(|(name, _)| name.as_str())
            }
            Binding::Global(_, name) => Some(name.as_str()),
            Binding::Nothing => None,
        };
        if let Some(name) = named {
            container.pictures.bind = config.bind_pictures().of(name)?.map(str::to_owned);
        }
    }
    Ok(container)
}

/// A check button's on (`0`) or off (`1`) value: the `items` element's, empty where it states none.
#[must_use]
pub fn item(container: &Container, which: usize) -> String {
    container
        .items
        .first()
        .and_then(|(_, values)| values.get(which))
        .cloned()
        // not a repair: page 759, "[w]hen the second or third value is not provided it defaults
        //   to the null string"; a field with no `items` at all is given the same for its on
        //   value, a choice, since no clause names one.
        .unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// How many writer nodes a save on this thread has looked at for the moves it writes: what
    /// the test of that work's growth counts.
    static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::{Bound, Change, Datasets};
    use crate::config::{Config, RecordRule};
    use crate::locale::LocaleSet;
    use crate::template::Template;
    use crate::xml::parse;

    fn template(text: &str) -> Template {
        Template::read(&parse(text.as_bytes()).expect("well formed"), 0)
    }

    fn datasets(text: &str) -> Datasets {
        let tree = parse(text.as_bytes()).expect("well formed");
        Datasets::new(text.to_owned(), tree, 0)
    }

    const TEMPLATE: &str = "<template><subform name=\"order\">\
        <subform name=\"customer\"><field name=\"name\"><ui><textEdit/></ui></field>\
        <field name=\"city\"><ui><textEdit/></ui></field></subform>\
        <field name=\"total\"><ui><numericEdit/></ui></field>\
        <field name=\"region\"><ui><textEdit/></ui><bind match=\"global\"/></field>\
        <field name=\"code\"><ui><textEdit/></ui><bind match=\"dataRef\" ref=\"$data.codes.code[1]\"/></field>\
        <exclGroup name=\"size\"><field><ui><checkButton/></ui><items><text>S</text></items></field>\
        <field><ui><checkButton/></ui><items><text>L</text></items></field></exclGroup>\
        </subform></template>";

    /// A resource without a packet, or a packet without its data, is read with the empty one put
    /// in, and one that states both is read as it stands (ADR 10535).
    #[test]
    fn a_resource_without_data_is_read_with_an_empty_one() {
        let within = |text: &str| {
            let tree = parse(text.as_bytes()).expect("well formed");
            Datasets::within(text.to_owned(), tree).expect("still well formed")
        };
        let whole = "<d:datasets xmlns:d=\"x\"><d:data/></d:datasets>";
        assert_eq!(within(whole).text(), whole);
        for (text, start, end) in [
            (
                "<d:datasets xmlns:d=\"x\" />",
                "<d:datasets xmlns:d=\"x\" ><xfa:data ",
                "/></d:datasets>",
            ),
            (
                "<datasets><dataDescription/></datasets>",
                "<datasets><dataDescription/><xfa:data ",
                "/></datasets>",
            ),
            (
                "<xdp:xdp xmlns:xdp=\"y\"><template/></xdp:xdp>",
                "<xdp:xdp xmlns:xdp=\"y\"><template/><xfa:datasets ",
                "</xfa:datasets></xdp:xdp>",
            ),
        ] {
            let read = within(text);
            assert!(
                read.text().starts_with(start) && read.text().ends_with(end),
                "{}",
                read.text()
            );
            assert!(read.data.is_some(), "{text}");
        }
        assert!(Datasets::empty().expect("its own text").data.is_some());
        // A text whose root holds no packets is given none.
        assert_eq!(within("<template/>").text(), "<template/>");
    }

    /// Only the changed value's content is replaced; the packet written is the merge's Data DOM,
    /// so the values re-normalisation made for `total` and `size`, which the data lacks, are
    /// appended to their group in the template's order, `total` holding its default (pages
    /// 205 and 209), and a `dataRef` whose `[1]` lies past the next instance makes nothing
    /// (page 199).
    #[test]
    fn a_splice_changes_the_values_named_and_nothing_else() {
        let t = template(TEMPLATE);
        let d = datasets(
            "<xfa:datasets xmlns:xfa=\"x\"><xfa:data>\n<order>\n <customer><name>Old &amp; gone</name></customer>\n</order>\n</xfa:data></xfa:datasets>",
        );
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[
                (
                    "order[0].customer[0].name[0]".to_owned(),
                    Change::Text("New".to_owned()),
                ),
                (
                    "order[0].customer[0].city[0]".to_owned(),
                    Change::Text("Graz".to_owned()),
                ),
                ("order[0].size[0]".to_owned(), Change::On("L".to_owned())),
            ],
        );
        assert!(kept.unkept.is_empty(), "{:?}", kept.unkept);
        assert_eq!(
            kept.text.as_deref(),
            Some(
                "<xfa:datasets xmlns:xfa=\"x\"><xfa:data>\n<order>\n <customer><name>New</name><city>Graz</city></customer>\n<total></total><size>L</size></order>\n</xfa:data></xfa:datasets>"
            )
        );
        // An empty record is marked a data group as page 150's Example 4.31 writes one: an empty
        // element alone is a null data value (page 138) and no record.
        let empty = datasets(
            "<xfa:datasets><xfa:data><order xfa:dataNode=\"dataGroup\"/></xfa:data></xfa:datasets>",
        );
        let kept = empty.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[(
                "order.customer.name".to_owned(),
                Change::Text("A".to_owned()),
            )],
        );
        assert_eq!(
            kept.text.as_deref(),
            Some(
                "<xfa:datasets><xfa:data><order xfa:dataNode=\"dataGroup\"><customer><name>A</name><city></city></customer><total></total><size></size></order></xfa:data></xfa:datasets>"
            )
        );
    }

    /// A global field binds its name outside the record when the record has none — a data value
    /// beside the record, at the record's level (page 176) — and an explicit `$data` reference
    /// is followed from `xfa:data`.
    #[test]
    fn global_and_explicit_bindings_find_their_data() {
        let t = template(TEMPLATE);
        let d = datasets(
            "<datasets><data><order><total>1</total></order><region>EU</region>\
             <codes><code>a</code><code>b</code></codes></data></datasets>",
        );
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[
                ("order.region".to_owned(), Change::Text("US".to_owned())),
                ("order.code".to_owned(), Change::Text("c".to_owned())),
            ],
        );
        assert!(kept.unkept.is_empty(), "{:?}", kept.unkept);
        let written = datasets(&kept.text.expect("changed"));
        assert_eq!(written.value(&t, "order.region").as_deref(), Some("US"));
        assert_eq!(written.value(&t, "order.code").as_deref(), Some("c"));
    }

    /// What cannot be written is said: text that is no number in a numeric field (XFA 3.3 page
    /// 156), an on value no button of the group has, a name the template does not hold. Nothing
    /// is written for them.
    #[test]
    fn what_cannot_be_kept_is_named() {
        let t = template(TEMPLATE);
        let d = datasets("<datasets><data><order><total>1</total></order></data></datasets>");
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[
                ("order.total".to_owned(), Change::Text("1,5".to_owned())),
                ("order.size".to_owned(), Change::On("M".to_owned())),
                ("order.nowhere".to_owned(), Change::Text("x".to_owned())),
            ],
        );
        assert_eq!(kept.text, None);
        assert_eq!(kept.unkept.len(), 3, "{:?}", kept.unkept);
    }

    /// A value holding a character outside XML 1.0's `Char` production is named and not written
    /// (XFA 3.3 page 417), whether it is a control character or a noncharacter, while a value
    /// beside it is written and the packet still parses; a tab, inside the production, is kept
    /// (review 2318's X07).
    #[test]
    fn a_value_xml_cannot_hold_is_named_not_written() {
        let t = template(TEMPLATE);
        let d = datasets("<datasets><data><order xfa:dataNode=\"dataGroup\"/></data></datasets>");
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[
                (
                    "order.customer.name".to_owned(),
                    Change::Text("a\u{1}b".to_owned()),
                ),
                (
                    "order.region".to_owned(),
                    Change::Text("x\u{FFFE}".to_owned()),
                ),
                (
                    "order.customer.city".to_owned(),
                    Change::Text("tab\there".to_owned()),
                ),
            ],
        );
        let reasons: Vec<(&str, &str)> = kept
            .unkept
            .iter()
            .map(|(name, why)| (name.as_str(), why.as_str()))
            .collect();
        assert_eq!(reasons.len(), 2, "{reasons:?}");
        assert!(
            reasons.first().is_some_and(|(name, why)| *name == "order.customer.name" && why.contains("U+0001")),
            "{reasons:?}"
        );
        assert!(
            reasons
                .get(1)
                .is_some_and(|(name, why)| *name == "order.region" && why.contains("U+FFFE")),
            "{reasons:?}"
        );
        let written = datasets(&kept.text.expect("the tab's value is written"));
        assert_eq!(
            written.value(&t, "order.customer.city").as_deref(),
            Some("tab\there")
        );
        // Re-normalisation makes the record's `name` value (page 209); nothing of the refused
        // value is written into it.
        assert_eq!(
            written.value(&t, "order.customer.name").as_deref(),
            Some("")
        );
    }

    /// The round trip (pages 203–210 and 205's "written out in XML"): a packet saved after a
    /// change carries the merge's Data DOM — Example 4.68's inserted group with its moved values
    /// and page 209's made value holding its default — so that read again it merges to the same
    /// values, every node bound where it is, and nothing left to move or make.
    #[test]
    fn a_written_packet_merges_to_the_same_bindings() {
        use crate::merge::{FormDom, MergeOptions};
        let t = template(
            "<template><subform name=\"A\"><field name=\"C\"><ui><textEdit/></ui></field>\
             <subform name=\"E\"><field name=\"B\"><ui><textEdit/></ui></field>\
             <field name=\"D\"><ui><textEdit/></ui></field>\
             <field name=\"F\"><ui><textEdit/></ui><value><text>dflt</text></value></field>\
             </subform></subform></template>",
        );
        let d = datasets(
            "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
             <A><B>XY</B><C>MN</C><D>PQ</D></A></xfa:data></xfa:datasets>",
        );
        let before = FormDom::merge(&t, Some(&d), &MergeOptions::default()).expect("merges");
        assert_ne!(before.data_dom().appends.len(), 0, "step 4 moves and makes");
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[("A.E.D".to_owned(), Change::Text("new".to_owned()))],
        );
        assert!(kept.unkept.is_empty(), "{:?}", kept.unkept);
        let text = kept.text.expect("a change writes the packet");
        assert!(
            text.contains("<A><C>MN</C><E><B>XY</B><D>new</D><F>dflt</F></E></A>"),
            "{text}"
        );
        let again = datasets(&text);
        let after = FormDom::merge(&t, Some(&again), &MergeOptions::default()).expect("merges");
        assert!(
            after.data_dom().appends.is_empty(),
            "nothing is left to move or make: {:?}",
            after.data_dom()
        );
        assert_eq!(before.len(), after.len());
        for at in 0..before.len() {
            let (was, is) = (
                before.node(at).expect("node"),
                after.node(at).expect("node"),
            );
            let expected = if t.get(was.template).and_then(|c| c.name.as_deref()) == Some("D") {
                Some("new")
            } else {
                was.value
            };
            assert_eq!(is.value, expected, "node {at}");
            assert!(after.data_of(at).is_some(), "node {at} is bound");
        }
        assert_eq!(again.value(&t, "A.E.D").as_deref(), Some("new"));
    }

    const XFA_DATA: &str = "http://www.xfa.org/schema/xfa-data/1.0/";

    /// A packet whose `xfa:data` holds `data`.
    fn packet(data: &str) -> Datasets {
        datasets(&format!(
            "<xfa:datasets xmlns:xfa=\"{XFA_DATA}\"><xfa:data>{data}</xfa:data></xfa:datasets>"
        ))
    }

    /// The local name of the packet element a container binds, or the attribute's.
    fn bound_name(d: &Datasets, t: &Template, field: &str) -> Option<String> {
        let target = t.resolve(field).expect("a field");
        match d.bound(t, target).expect("followed")? {
            Bound::Element(at) => d.tree().get(at).map(|e| e.local.to_string()),
            Bound::Attribute { element, at } => d
                .tree()
                .get(element)?
                .attributes
                .get(at)
                .map(|(name, _)| format!("@{name}")),
        }
    }

    /// The readers answer what the merge bound, one test a match kind: a direct match (page
    /// 181), an ancestor match where the data has no group for the subform (page 185), page
    /// 202's attribute of a data value, and a sibling match where the data encloses a portion in
    /// a group of its own (pages 186–188, Example 4.54). The template's direct path names
    /// nothing for the last three.
    #[test]
    fn the_readers_follow_the_merges_bindings_by_match_kind() {
        let t = template(
            "<template><subform name=\"registration\"><field name=\"first\"/>\
             <subform name=\"address\"><field name=\"street\"/><field name=\"city\"/>\
             <field name=\"apt\"/></subform></subform></template>",
        );
        let d = packet(
            "<registration><first>Jack</first><street apt=\"2\">99 Candlestick Lane</street>\
             <city>London</city></registration>",
        );
        let value = |field: &str| d.value(&t, field);
        assert_eq!(value("registration.first").as_deref(), Some("Jack"));
        assert_eq!(
            value("registration.address.city").as_deref(),
            Some("London")
        );
        assert_eq!(
            value("registration.address.street").as_deref(),
            Some("99 Candlestick Lane")
        );
        assert_eq!(value("registration.address.apt").as_deref(), Some("2"));
        assert_eq!(
            bound_name(&d, &t, "registration.address.apt").as_deref(),
            Some("@apt")
        );
        let direct = |field: &str| {
            let binding = t
                .binding(t.resolve(field).expect("a field"))
                .expect("followed");
            d.direct(binding, &RecordRule::First)
        };
        assert_eq!(direct("registration.address.city"), None);
        assert_eq!(direct("registration.address.apt"), None);

        let t = template(
            "<template><subform name=\"registration\"><subform name=\"address\">\
             <field name=\"first\"/><field name=\"city\"/></subform></subform></template>",
        );
        let d = packet(
            "<registration><first>Jack</first><address><city>London</city></address>\
             </registration>",
        );
        assert_eq!(
            d.value(&t, "registration.address.first").as_deref(),
            Some("Jack")
        );
        assert_eq!(
            d.value(&t, "registration.address.city").as_deref(),
            Some("London")
        );
        let binding = t
            .binding(t.resolve("registration.address.first").expect("a field"))
            .expect("followed");
        assert_eq!(d.direct(binding, &RecordRule::First), None);
    }

    /// Page 200: a node a match bound is not bound again. The ancestor match of `g.x`, merged
    /// first in document order, takes the record's first `x`, so the root's own `x` binds the
    /// second, where the template's direct path names the first.
    #[test]
    fn a_consumed_node_is_not_the_one_the_reader_names() {
        let t = template(
            "<template><subform name=\"form\"><subform name=\"g\"><field name=\"x\"/>\
             </subform><field name=\"x\"/></subform></template>",
        );
        let d = packet("<form><x>A</x><x>B</x></form>");
        assert_eq!(d.value(&t, "form.g.x").as_deref(), Some("A"));
        assert_eq!(d.value(&t, "form.x").as_deref(), Some("B"));
        let binding = t
            .binding(t.resolve("form.x").expect("a field"))
            .expect("followed");
        let named = d
            .direct(binding, &RecordRule::First)
            .and_then(|at| d.tree().get(at));
        assert_eq!(named.map(|e| e.text.as_str()), Some("A"));
    }

    /// Page 531: with no `record` element the record is "represented by the first data group",
    /// so a data value before it is not the record, and the direct path walks from the group the
    /// merge binds (review 2318's X03).
    #[test]
    fn the_record_is_the_first_data_group_not_the_first_child() {
        let t =
            template("<template><subform name=\"form1\"><field name=\"f\"/></subform></template>");
        let d = packet("<g>x</g><form1><f>1</f></form1>");
        let binding = t
            .binding(t.resolve("form1.f").expect("a field"))
            .expect("followed");
        let named = d
            .direct(binding, &RecordRule::First)
            .and_then(|at| d.tree().get(at));
        assert_eq!(named.map(|e| e.text.as_str()), Some("1"));

        // An empty element alone is a null data value (page 138), so the packet holds no record,
        // and a save says so rather than writing into the value.
        let kept = packet("<form1/>").keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[("form1.f".to_owned(), Change::Text("2".to_owned()))],
        );
        assert_eq!(kept.text, None);
        assert_eq!(kept.unkept.len(), 1, "{:?}", kept.unkept);
    }

    /// Page 176: global data is a data value "not inside any record but that is at least as high
    /// in the hierarchy as a record", so a value one level below a group beside the record is
    /// not global, and a data value beside the record is (review 2318's X03).
    #[test]
    fn a_value_below_record_level_is_not_global() {
        let t = template(TEMPLATE);
        let global = |data: &str| {
            let d = packet(data);
            let binding = t
                .binding(t.resolve("order.region").expect("a field"))
                .expect("followed");
            d.direct(binding, &RecordRule::First)
                .and_then(|at| d.tree().get(at))
                .map(|e| e.text.clone())
        };
        assert_eq!(
            global("<order><name>A</name></order><shared><region>EU</region></shared>"),
            None
        );
        assert_eq!(
            global("<order><name>A</name></order><region>EU</region>").as_deref(),
            Some("EU")
        );
    }

    /// Page 202's attribute binding written: the value goes into the attribute, escaped for an
    /// attribute value (XML 1.0 sections 2.3 and 3.3.3), every other byte of the start tag kept,
    /// and the packet read back binds the attribute again and reads the value written.
    #[test]
    fn a_field_bound_to_an_attribute_is_written_into_it() {
        let t = template(
            "<template><subform name=\"registration\"><field name=\"street\"/>\
             <field name=\"apt\"><ui><textEdit/></ui></field></subform></template>",
        );
        let d = packet("<registration><street  apt = '2' x=\"y\">99</street></registration>");
        let written = "3 \"b\"\tc";
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[(
                "registration.apt".to_owned(),
                Change::Text(written.to_owned()),
            )],
        );
        assert!(kept.unkept.is_empty(), "{:?}", kept.unkept);
        let text = kept.text.expect("a change writes the packet");
        assert!(
            text.contains("<street  apt = '3 &quot;b&quot;&#x9;c' x=\"y\">99</street>"),
            "{text}"
        );
        let again = datasets(&text);
        assert_eq!(
            again.value(&t, "registration.apt").as_deref(),
            Some(written)
        );
        assert_eq!(
            bound_name(&again, &t, "registration.apt").as_deref(),
            Some("@apt")
        );
        assert_eq!(
            again.value(&t, "registration.street").as_deref(),
            Some("99")
        );
    }

    /// Pages 149–150: a data group that comes to hold nothing is marked as one, so that it is read
    /// back as the group its field binds (page 198) and a selection made after that goes into it.
    /// Left bare it was read as a data value, and the next save wrote a second element beside it.
    #[test]
    fn a_selection_cleared_and_made_again_stays_in_one_element() {
        let t = template(
            "<template><subform name=\"r\"><field name=\"some\"><ui>\
             <choiceList open=\"multiSelect\"/></ui><items><text>a</text><text>b</text></items>\
             </field></subform></template>",
        );
        let mark = "xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\" \
                    xfa:dataNode=\"dataGroup\"";
        let first =
            datasets("<datasets><data><r><some><value>a</value></some></r></data></datasets>");
        let cleared = first.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[("r.some".to_owned(), Change::Choices(Vec::new()))],
        );
        let written = cleared.text.expect("written");
        assert!(
            written.contains(&format!("<r><some {mark}></some></r>")),
            "{written}"
        );
        let again = datasets(&written).keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[("r.some".to_owned(), Change::Choices(vec!["b".to_owned()]))],
        );
        let written = again.text.expect("written");
        assert!(
            written.contains(&format!("<r><some {mark}><value>b</value></some></r>")),
            "{written}"
        );
    }

    /// Pages 172, 182 and 213: an empty merge gives each field the template's default, and the
    /// Data DOM made for it under `adjustData` `1` carries those values — a record named as the
    /// root subform, a group for each subform, a value for each field — so a save writes them
    /// with the change around them, and the packet read back holds the defaults.
    #[test]
    fn an_empty_merge_makes_data_holding_the_template_defaults() {
        use crate::merge::{FormDom, MergeOptions};
        let t = template(
            "<template><subform name=\"order\">\
             <field name=\"name\"><ui><textEdit/></ui><value><text>anon</text></value></field>\
             <subform name=\"customer\"><field name=\"city\"><ui><textEdit/></ui></field>\
             <field name=\"zip\"><ui><textEdit/></ui><value><text>8010</text></value></field>\
             </subform></subform></template>",
        );
        let d = datasets(&format!(
            "<xfa:datasets xmlns:xfa=\"{XFA_DATA}\"><xfa:data/></xfa:datasets>"
        ));
        let form = FormDom::merge(&t, Some(&d), &MergeOptions::default()).expect("merges");
        assert!(form.is_empty_merge());
        assert_eq!(
            d.written(&form).as_deref(),
            Ok(
                "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
                 <order><name>anon</name><customer><city></city><zip>8010</zip></customer>\
                 </order></xfa:data></xfa:datasets>"
            )
        );
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[(
                "order.customer.city".to_owned(),
                Change::Text("Graz".to_owned()),
            )],
        );
        assert!(kept.unkept.is_empty(), "{:?}", kept.unkept);
        let again = datasets(&kept.text.expect("a change writes the packet"));
        assert_eq!(again.value(&t, "order.name").as_deref(), Some("anon"));
        assert_eq!(
            again.value(&t, "order.customer.city").as_deref(),
            Some("Graz")
        );
        assert_eq!(
            again.value(&t, "order.customer.zip").as_deref(),
            Some("8010")
        );
        let after = FormDom::merge(&t, Some(&again), &MergeOptions::default()).expect("merges");
        assert!(!after.is_empty_merge());
        assert!(
            after.data_dom().appends.is_empty(),
            "{:?}",
            after.data_dom()
        );
    }

    /// Page 891's `adjustData` `0` forbids altering the Data DOM, so an empty merge makes no
    /// default data and a save still says the packet holds no group for the form; a root subform
    /// with no name gives the record no name, which the merge says (page 182).
    #[test]
    fn an_empty_merge_makes_no_data_where_it_may_not_or_cannot() {
        use crate::config::AdjustData;
        use crate::merge::{FormDom, MergeOptions};
        let d = datasets(&format!(
            "<xfa:datasets xmlns:xfa=\"{XFA_DATA}\"><xfa:data/></xfa:datasets>"
        ));
        let t = template(
            "<template><subform name=\"order\"><field name=\"name\"/></subform></template>",
        );
        let options = MergeOptions {
            adjust_data: AdjustData::Leave,
            ..MergeOptions::default()
        };
        let form = FormDom::merge(&t, Some(&d), &options).expect("merges");
        assert_eq!(form.data_dom().made, []);
        let unnamed = template("<template><subform><field name=\"name\"/></subform></template>");
        let form = FormDom::merge(&unnamed, Some(&d), &MergeOptions::default()).expect("merges");
        assert_eq!(form.data_dom().made, []);
        assert!(
            form.declined()
                .iter()
                .any(|declined| declined.reason.contains("root subform has no name")),
            "{:?}",
            form.declined()
        );
        let kept = d.keep(
            &unnamed,
            (&LocaleSet::default(), &Config::default()),
            &[("name".to_owned(), Change::Text("x".to_owned()))],
        );
        assert_eq!(kept.text, None);
        assert_eq!(kept.unkept.len(), 1);
    }

    /// A save that moves `n` elements (pages 206–209) looks at each a few times and not at every
    /// node for each.
    #[test]
    fn a_saves_moves_grow_with_the_moves() {
        use crate::merge::{FormDom, MergeOptions};
        let looked = |n: usize| {
            let t = template(
                "<template><subform name=\"r\"><subform name=\"g\"><subform name=\"i\">\
                 <occur min=\"0\" max=\"-1\"/><field name=\"f\"/></subform></subform></subform>\
                 </template>",
            );
            let d = packet(&format!(
                "<r><g xfa:dataNode=\"dataGroup\"/>{}</r>",
                "<i><f>1</f></i>".repeat(n)
            ));
            let form = FormDom::merge(&t, Some(&d), &MergeOptions::default()).expect("merges");
            super::LOOKED.with(|count| count.set(0));
            let written = d.written(&form).expect("written");
            let moved = "<i><f>1</f></i>".repeat(n);
            assert!(
                written.contains(&format!("<r><g xfa:dataNode=\"dataGroup\">{moved}</g></r>")),
                "{written}"
            );
            super::LOOKED.with(std::cell::Cell::get)
        };
        let (small, large) = (looked(64), looked(256));
        assert!(large <= 5 * small, "{small} then {large}");
    }

    /// The locale `en_US` as far as a currency picture reads it.
    fn american() -> LocaleSet {
        let set = parse(
            b"<localeSet><locale name=\"en_US\"><numberSymbols>\
              <numberSymbol name=\"decimal\">.</numberSymbol>\
              <numberSymbol name=\"grouping\">,</numberSymbol></numberSymbols><currencySymbols>\
              <currencySymbol name=\"symbol\">$</currencySymbol></currencySymbols></locale>\
              </localeSet>",
        )
        .expect("well formed");
        LocaleSet::read(Some((&set, 0)), None)
    }

    /// Page 176: the bind picture writes a value into the data and reads it back, so that a packet
    /// this program saved merges to the value it was given.
    #[test]
    fn a_value_saved_through_its_bind_picture_is_read_back() {
        use crate::merge::{FormDom, MergeOptions};
        let t = template(
            "<template><subform name=\"r\"><field name=\"f\"><ui><numericEdit/></ui>\
             <bind><picture>$z,zz9.99</picture></bind></field></subform></template>",
        );
        let locales = american();
        // The field has no edit picture, so what is typed is parsed by the bind picture.
        let typed = Change::Text("$1,234.50".to_owned());
        let kept = packet("<r><f/></r>").keep(
            &t,
            (&locales, &Config::default()),
            &[("r[0].f[0]".to_owned(), typed)],
        );
        let text = kept.text.expect("kept");
        assert!(text.contains("<f>$1,234.50</f>"), "{text}");
        let options = MergeOptions {
            locales,
            ..MergeOptions::default()
        };
        let form = FormDom::merge(&t, Some(&datasets(&text)), &options).expect("merges");
        let values: Vec<_> = form
            .nodes()
            .iter()
            .filter_map(|n| n.value.as_deref())
            .collect();
        assert_eq!(values, ["1234.50"]);
    }

    /// A choice its field's bind picture cannot write is named and leaves no element behind, in a
    /// form whose fields are followed by the template's own path (a `mergeMode` page 847 does not
    /// list): the packet written for the field beside it holds nothing of it, and no data value is
    /// written as a data group.
    #[test]
    fn a_choice_its_picture_cannot_write_leaves_no_group_behind() {
        let t = template(
            "<template><subform name=\"r\" mergeMode=\"neither\"><field name=\"plain\">\
             <ui><textEdit/></ui></field><subform name=\"s\"><field name=\"f\"><ui><choiceList/></ui>\
             <bind><picture>num.nowhere{}</picture></bind></field></subform></subform></template>",
        );
        let kept = packet("<r><held>1</held></r>").keep(
            &t,
            (&american(), &Config::default()),
            &[
                ("r[0].s[0].f[0]".to_owned(), Change::Text("12".to_owned())),
                ("r[0].plain[0]".to_owned(), Change::Text("x".to_owned())),
            ],
        );
        assert_eq!(kept.unkept.len(), 1, "{:?}", kept.unkept);
        let text = kept.text.expect("the plain field is kept");
        assert!(text.contains("<plain>x</plain>"), "{text}");
        assert!(!text.contains("<f") && !text.contains("<s"), "{text}");
    }

    /// Page 176's "reverse direction", for a value the form lists as for one a person types: a
    /// choice, each choice of several, a check button's and an exclusion group's in either of its
    /// formats are written by the bind picture, their own or the config's (page 527), and the
    /// packet merges to the values the form holds.
    #[test]
    fn a_value_chosen_is_saved_through_its_bind_picture_and_read_back() {
        use crate::merge::{FormDom, MergeOptions};
        const PICTURE: &str = "<bind><picture>$z,zz9.99</picture></bind>";
        let field = |name: &str, ui: &str, bind: &str, on: &str| {
            format!(
                "<field name=\"{name}\"><ui>{ui}</ui><value><decimal/></value>{bind}\
                 <items><decimal>{on}</decimal><decimal>2.00</decimal></items></field>"
            )
        };
        let check = "<checkButton/>";
        let t = template(&format!(
            "<template><subform name=\"r\">{}{}{}{}\
             <exclGroup name=\"short\"><bind><picture>num{{$z,zz9.99}}</picture></bind>{}{}\
             </exclGroup><exclGroup name=\"long\">{}{}</exclGroup>{}</subform></template>",
            field("one", "<choiceList/>", PICTURE, "1234.50"),
            field(
                "some",
                "<choiceList open=\"multiSelect\"/>",
                PICTURE,
                "1234.50"
            ),
            field("on", check, PICTURE, "1234.50"),
            field("off", check, "", "1234.50"),
            field("", check, "", "1234.50"),
            field("", check, "", "1500.00"),
            field("a", check, PICTURE, "1234.50"),
            field("b", check, "", "1500.00"),
            field(
                "at",
                "<choiceList/>",
                "<bind match=\"dataRef\" ref=\"$record.held.at\"><picture>$z,zz9.99</picture></bind>",
                "1234.50"
            ),
        ));
        let locales = american();
        let transform = |name: &str| {
            format!("<transform ref=\"{name}\"><picture>$z,zz9.99</picture></transform>")
        };
        let config = Config::read(
            &parse(
                format!(
                    "<config><present><common><data>{}{}</data></common></present></config>",
                    transform("off"),
                    transform("b")
                )
                .as_bytes(),
            )
            .expect("well formed"),
        );
        let choices = ["1234.50", "2.00"].map(str::to_owned).to_vec();
        let kept = packet(
            "<r><one/><some><value>x</value></some><on/><off/><short/><long><a></a><b>$1,500.00</b></long>\
             <held at=\"\">x</held></r>",
        )
        .keep(
            &t,
            (&locales, &config),
            &[
                ("r[0].one[0]".to_owned(), Change::Text("1234.50".to_owned())),
                ("r[0].some[0]".to_owned(), Change::Choices(choices)),
                ("r[0].on[0]".to_owned(), Change::On("1234.50".to_owned())),
                ("r[0].off[0]".to_owned(), Change::Off),
                ("r[0].short[0]".to_owned(), Change::On("1500.00".to_owned())),
                ("r[0].long[0]".to_owned(), Change::On("1234.50".to_owned())),
                ("r[0].at[0]".to_owned(), Change::Text("1234.50".to_owned())),
            ],
        );
        assert_eq!(kept.unkept, []);
        let text = kept.text.expect("kept");
        let data = "<r><one>$1,234.50</one><some><value>$1,234.50</value><value>$2.00</value>\
                    </some><on>$1,234.50</on><off>$2.00</off><short>$1,500.00</short>\
                    <long><a>$1,234.50</a><b>$2.00</b></long><held at=\"$1,234.50\">x</held></r>";
        assert!(text.contains(data), "{text}");
        let options = MergeOptions::new(t.merge_mode().clone(), &config, locales);
        let form = FormDom::merge(&t, Some(&datasets(&text)), &options).expect("merges");
        let values: Vec<_> = form
            .nodes()
            .iter()
            .filter_map(|n| n.value.as_deref())
            .filter(|value| !value.is_empty())
            .collect();
        assert_eq!(
            values,
            [
                "1234.50",
                "1234.50\n2.00",
                "1234.50",
                "2.00",
                "1500.00",
                "1234.50",
                "2.00",
                "1234.50"
            ]
        );
    }

    /// Page 197's long exclusion format: the group's value reads as its short format's would,
    /// and turning another button on writes each button's own value.
    #[test]
    fn a_long_exclusion_group_is_read_and_written_by_its_buttons() {
        let button = |name: &str, on: &str| {
            format!(
                "<field name=\"{name}\"><ui><checkButton/></ui><items><text>{on}</text></items></field>"
            )
        };
        let t = template(&format!(
            "<template><subform name=\"main\"><exclGroup name=\"sex\">{}{}{}</exclGroup></subform>\
             </template>",
            button("male", "M"),
            button("female", "F"),
            button("NA", "NA")
        ));
        let d = packet("<main><sex><male>M</male><female></female></sex></main>");
        assert_eq!(d.value(&t, "main.sex").as_deref(), Some("M"));
        let kept = d.keep(
            &t,
            (&LocaleSet::default(), &Config::default()),
            &[("main[0].sex[0]".to_owned(), Change::On("F".to_owned()))],
        );
        assert_eq!(kept.unkept, []);
        let text = kept.text.expect("kept");
        assert!(
            text.contains("<main><sex><male></male><female>F</female><NA></NA></sex></main>"),
            "{text}"
        );
        assert_eq!(datasets(&text).value(&t, "main.sex").as_deref(), Some("F"));
    }
}
