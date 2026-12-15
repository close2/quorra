//! XFA 3.3's merge step 5, bind to properties (pages 210–213): properties other than `value`
//! updated from data values, under two properties, `setProperty` and `bindItems`.
//!
//! **`setProperty`** (pages 210–212). A field, a draw, an exclusion group or a subform may hold
//! any number, each affecting one property of its parent, its `target`; its `ref` names the data
//! value copied. Page 212: "setProperty processing is a templating process, not a binding
//! process" — a snapshot of the data is copied when the merge runs, the data node is not bound,
//! and nothing the merge binds changes. The rules, each a test in `tests` naming its page:
//!
//! - the `target` is mandatory and is a property or subproperty of the parent itself, never of
//!   an object the parent contains (page 211's `#field.rotate`); a target that names a contained
//!   object, a class, an index or a SOM root is declined by name;
//! - a target of `setProperty` or `bindItems`, or below either, is not legal (page 211), and is
//!   declined by name;
//! - `relevant`, `use` and `usehref` are legal targets that are processed early, so changing
//!   them afterwards has no effect (page 211); `name`, `bind` and `occur` are bind-related, whose
//!   change has no effect on the current merge and may affect a later incremental merge (page
//!   211), which this program does not carry out. Nothing is copied into either kind;
//! - `value` is a legal target, and a draw's proper one (page 211): it is kept among the node's
//!   copied properties, beside the value the binding gave it, so that step 4's default data and
//!   the writer read the bound value as before;
//! - the `ref` may not use `..` (page 211), and is declined by name where it does;
//! - with no `connection` the `ref` is evaluated in the context of its container (page 211), a
//!   Form DOM node. This merge resolves a SOM expression only in the Data DOM, so a `ref` that is
//!   qualified — `$data`, `xfa.datasets.data`, `!data`, `$record` — is resolved, from that node,
//!   and any other is declined by name rather than read against the data;
//! - a `connection` names a web service's data (page 211), which this reader never accesses: the
//!   copy is declined by name.
//!
//! What is copied is "a particular data value node" (page 210): a `ref` naming a data group, or
//! several nodes, is declined by name; one naming nothing leaves the property the template's copy,
//! there being nothing to snapshot (a reading, ADR 7549). Several copies into one target are kept
//! in document order, and whoever applies them takes the last.
//!
//! **`bindItems`** (pages 212–213). A field's `items` are made from a set of data nodes: its `ref`
//! names the set, evaluated in the context of the data node bound to the field; each member makes
//! one item, whose value is the data value the mandatory `valueRef` names in the member and whose
//! label the optional `labelRef` names, the value standing for the label where there is none. The
//! old contents of `items` are lost. The property is ignored unless the field's `ui` is suitable:
//! a choice list or a check button (page 212). `valueRef` and `labelRef` may contain `..`, which
//! this merge's resolver does not follow, and such a binding is declined by name. Page 212 makes
//! it a true binding, so that a later change to the data propagates into the items: nothing in
//! this program changes those data nodes after the merge, so the snapshot made here and the
//! binding page 212 asks for hold the same items (ADR 7549).
//!
//! **Order and context.** Step 5 follows step 4 in each record's pass (pages 203, 210 and 243), so
//! it reads the Data DOM as re-normalisation left it: a node moved is found under its new parent,
//! a made node holds the default its field took. `$record` is the record being merged.
//!
//! **Budget** (principle 3). Each copy and each item is counted against [`MAX_PROPERTY_COPIES`]:
//! a container's `setProperty` children are multiplied by its instances, and a `bindItems` set by
//! the fields that hold it.

use std::collections::HashMap;

use super::{Class, Content, Data, DataNode, Declined, Index, Merge, Reference, steps};
use crate::template::{BindItems, Member, SetProperty};

/// The most copies and items one merge's step 5 makes.
///
/// XFA 3.3 states no limit, so this is a resource bound rather than a reading (principle 3): a
/// form's copies are its `setProperty` children times their instances, which on the forms
/// `doc/todo/78` section 1 sampled are tens, and a million is still a few tens of megabytes.
pub(crate) const MAX_PROPERTY_COPIES: usize = 1 << 20;

/// A property of a form node, or of a draw placed in one, that step 5's `setProperty` copied a
/// data value into (XFA 3.3 page 211): a snapshot, which later changes to the data do not reach
/// (page 212).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// The `target` as the template states it: `font.typeface`, `assist.toolTip`, `value`, …
    pub target: String,
    /// The data value's content.
    pub value: String,
}

/// A field's `items` made by step 5's `bindItems` from data (XFA 3.3 page 212): one item for each
/// member of the set its `ref` names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoundItems {
    /// Each item's value string, from its member's `valueRef`: what the field saves.
    pub values: Vec<String>,
    /// Each item's label, from its member's `labelRef`, or its value where there is none: what
    /// the field displays.
    pub labels: Vec<String>,
}

const NO_TARGET: &str = "a setProperty states no target, which XFA 3.3 page 211 makes \
     mandatory, so nothing is copied";

const ILLEGAL_TARGET: &str = "a setProperty targets setProperty or bindItems, or a property \
     below either, which XFA 3.3 page 211 says is not legal, so nothing is copied";

const NOT_ITS_OWN: &str = "a setProperty's target is not a property of its own object — it \
     names a contained object, a class, an index or a SOM root — and XFA 3.3 page 211 allows \
     only the parent's own properties, so nothing is copied";

const BY_CONNECTION: &str = "a setProperty or bindItems names a connection, a web service's data \
     (XFA 3.3 pages 211–212), which this reader never accesses, so nothing is copied";

const DOT_DOT: &str = "a setProperty's or bindItems's ref uses `..`, which XFA 3.3 pages 211 \
     and 212 do not allow, so nothing is copied";

const IN_THE_FORM: &str = "a setProperty's ref is not qualified by `$data`, \
     `xfa.datasets.data`, `!data` or `$record`, and XFA 3.3 page 211 evaluates it in the context \
     of its container, a Form DOM node, where this merge resolves a reference only in the Data \
     DOM, so nothing is copied";

const NOT_ONE_VALUE: &str = "a setProperty's ref names a data group or several data nodes, and \
     XFA 3.3 page 210 copies one data value node, so nothing is copied";

const NO_VALUE_REF: &str = "a bindItems states no valueRef, which XFA 3.3 page 212 makes \
     mandatory, so the field keeps its template's items";

const ITEMS_GRAMMAR: &str = "a bindItems's ref, valueRef or labelRef is in SOM grammar this \
     merge does not follow — `..`, a class, a root other than `$data` or `$record` — (XFA 3.3 \
     page 212), so the field keeps its template's items";

const MEMBER_WITHOUT_VALUE: &str = "a member of a bindItems set holds no data value its valueRef \
     names, so it makes no item (XFA 3.3 page 212 takes each item's value from it)";

const PAST_THE_BUDGET: &str = "step 5's copies pass the bound of MAX_PROPERTY_COPIES, so the \
     setProperty and bindItems from here on copy nothing (XFA 3.3 pages 210–212)";

/// The prefixes that qualify a SOM expression as naming the data (pages 114, 125 and 247).
const QUALIFIED: [&str; 5] = [
    "$data.",
    "xfa.datasets.data.",
    "!data.",
    "$record.",
    "$record[",
];

/// The targets page 211 says copying into has no effect on: processed early, or bind-related.
const WITHOUT_EFFECT: [&str; 6] = ["relevant", "use", "usehref", "name", "bind", "occur"];

/// What step 5 found for one `setProperty` or `bindItems`, made while the data is read and
/// applied after.
enum Outcome {
    /// A copy into the form node.
    Copied(usize, Property),
    /// A copy into a draw placed in the form node.
    Drawn(usize, usize, Property),
    /// A field's items.
    Items(usize, BoundItems),
    /// A construction declined, with the object's name.
    Declined(String, &'static str),
}

/// The Data DOM's children by parent after re-normalisation, in the order appended: what a
/// lookup reads where the packet's own order no longer holds (pages 207–210).
struct Appended(HashMap<DataNode, Vec<DataNode>>);

impl Appended {
    fn new(data: &Data<'_>) -> Self {
        let mut by_parent: HashMap<DataNode, Vec<DataNode>> = HashMap::new();
        for &(child, parent) in &data.appends {
            let here = match child {
                DataNode::Element(at) => data.moved.get(&at) == Some(&parent),
                DataNode::Created(_) | DataNode::Attribute { .. } => true,
            };
            let list = by_parent.entry(parent).or_default();
            if here && !list.contains(&child) {
                list.push(child);
            }
        }
        Self(by_parent)
    }
}

impl Data<'_> {
    /// The nodes named `name` under `node` in the Data DOM as it now stands: its loaded attributes
    /// where `with_attributes`, then the packet's children re-normalisation did not move away,
    /// then the nodes made or moved under it, in the order appended.
    fn named_now(
        &self,
        appended: &Appended,
        node: DataNode,
        name: &str,
        with_attributes: bool,
    ) -> Vec<DataNode> {
        let mut named: Vec<DataNode> = Vec::new();
        if let DataNode::Element(element) = node {
            if with_attributes {
                named.extend(
                    self.attributes(element)
                        .filter(|&attribute| self.name(attribute) == Some(name)),
                );
            }
            let children = self
                .tree
                .get(element)
                .map_or(&[][..], |e| e.children.as_slice());
            named.extend(
                children
                    .iter()
                    .copied()
                    .filter(|child| !self.moved.contains_key(child))
                    .filter(|&child| self.tree.get(child).is_some_and(|c| c.local == name))
                    .map(DataNode::Element),
            );
        }
        if let Some(added) = appended.0.get(&node) {
            named.extend(
                added
                    .iter()
                    .copied()
                    .filter(|&child| self.name(child) == Some(name)),
            );
        }
        named
    }

    /// The nodes `steps` name from `start`, the last step naming an attribute as well (page
    /// 181), as the merge's [`Merge::resolve`] reads them.
    fn follow(
        &self,
        appended: &Appended,
        start: DataNode,
        steps: &[(&str, Index)],
    ) -> Vec<DataNode> {
        let mut at = vec![start];
        for (step, &(name, index)) in steps.iter().enumerate() {
            let last = step.saturating_add(1) == steps.len();
            let mut next = Vec::new();
            for &node in &at {
                let named = self.named_now(appended, node, name, last);
                match index {
                    Index::Every => next.extend(named),
                    Index::At(index) => next.extend(named.get(index)),
                    Index::First => next.extend(named.first()),
                }
            }
            at = next;
        }
        at
    }
}

/// The steps of a `valueRef` or `labelRef`, which page 212 evaluates in the context of each
/// member of the set: followed as relative names, and `..`, which they may contain, not followed.
fn relative(text: &str) -> Result<Vec<(&str, Index)>, &'static str> {
    if text.starts_with(['$', '!']) || text.starts_with("xfa.") {
        return Err(ITEMS_GRAMMAR);
    }
    steps(text).map_err(|_| ITEMS_GRAMMAR)
}

/// Whether `target` names a property of its own object: dotted XML names, the first naming none
/// of the object's contained objects (page 211).
fn own_property(target: &str, contained: &[&str]) -> bool {
    let named = target.split('.').all(|step| {
        step.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && step
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
    });
    let first = target.split_once('.').map_or(target, |(first, _)| first);
    named && !contained.contains(&first)
}

impl Merge<'_, '_> {
    /// Step 5 (pages 210–213) over the form nodes this pass made, from `first`: each one's
    /// `setProperty` children, a field's `bindItems`, and the `setProperty` children of each draw
    /// placed in it.
    pub(super) fn bind_properties(&mut self, first: usize) {
        // A made value holds the default of the first form node bound to it that has one, as
        // step 4's Data DOM writes it ([`super::DataDom::new`]); kept as each pass ends, so that
        // every node is looked at once.
        for at in first..self.nodes.len() {
            let Some(node) = self.nodes.get(at) else {
                continue;
            };
            let bound = self.renormalised.get(&at).copied().or(node.data);
            if let (Some(made @ DataNode::Created(_)), Some(value)) = (bound, &node.value) {
                self.made_text.entry(made).or_insert_with(|| value.clone());
            }
        }
        let (outcomes, spent) = self.outcomes(first);
        self.copies = self.copies.saturating_add(spent);
        for outcome in outcomes {
            match outcome {
                Outcome::Copied(at, property) => {
                    if let Some(node) = self.nodes.get_mut(at) {
                        node.properties.push(property);
                    }
                }
                Outcome::Drawn(at, draw, property) => self
                    .draw_properties
                    .entry((at, draw))
                    .or_default()
                    .push(property),
                Outcome::Items(at, items) => {
                    if let Some(node) = self.nodes.get_mut(at) {
                        node.items = Some(items);
                    }
                }
                Outcome::Declined(object, reason) => self.declined_by_name(object, reason),
            }
        }
    }

    /// What step 5 finds for the form nodes from `first`, in Form DOM order, read before any is
    /// applied: the node's own `setProperty` children, a field's `bindItems`, then the draws'.
    /// Answers as well how much of [`MAX_PROPERTY_COPIES`] it spent: one for each `setProperty`
    /// and `bindItems` read, and one for each item made. Where the bound is reached it stops,
    /// said by name.
    fn outcomes(&self, first: usize) -> (Vec<Outcome>, usize) {
        let Some(data) = self.data.as_ref() else {
            return (Vec::new(), 0);
        };
        let appended = Appended::new(data);
        let mut outcomes = Vec::new();
        let mut spent = 0_usize;
        let budget = MAX_PROPERTY_COPIES.saturating_sub(self.copies);
        for at in first..self.nodes.len() {
            let Some(node) = self.nodes.get(at) else {
                continue;
            };
            let Some(container) = self.template.get(node.template) else {
                continue;
            };
            let draws = container
                .members
                .iter()
                .filter_map(|member| match *member {
                    Member::Draw(index) => self.template.draw(index),
                    _ => None,
                })
                .map(|draw| draw.set_properties.len());
            spent = spent
                .saturating_add(container.set_properties.len())
                .saturating_add(usize::from(container.bind_items.is_some()))
                .saturating_add(draws.sum());
            if spent > budget {
                outcomes.push(Outcome::Declined("form".to_owned(), PAST_THE_BUDGET));
                return (outcomes, spent);
            }
            // not a repair: a nameless container is reported by its class.
            let label = container
                .name
                .clone()
                .unwrap_or_else(|| container.class.name().to_owned());
            let inside: Vec<&str> = container
                .members
                .iter()
                .filter_map(|member| match *member {
                    Member::Container(child) => self.template.get(child)?.name.as_deref(),
                    Member::Draw(draw) => self.template.draw(draw)?.name.as_deref(),
                    Member::ContentArea(_) => None,
                })
                .collect();
            for set in &container.set_properties {
                outcomes.push(match self.copy(data, &appended, set, &inside) {
                    Ok(Some(property)) => Outcome::Copied(at, property),
                    Ok(None) => continue,
                    Err(reason) => Outcome::Declined(label.clone(), reason),
                });
            }
            if let Some(bind) = &container.bind_items
                && container.class == Class::Field
                && matches!(
                    container.ui.as_ref().map(|(ui, _)| ui.as_str()),
                    Some("choiceList" | "checkButton")
                )
            {
                let bound = self
                    .renormalised
                    .get(&at)
                    .copied()
                    .or_else(|| self.nodes.get(at).and_then(|n| n.data));
                match self.items(data, &appended, bind, bound) {
                    Ok((items, short)) => {
                        spent = spent.saturating_add(items.values.len());
                        if short {
                            outcomes.push(Outcome::Declined(label.clone(), MEMBER_WITHOUT_VALUE));
                        }
                        outcomes.push(Outcome::Items(at, items));
                    }
                    Err(reason) => outcomes.push(Outcome::Declined(label.clone(), reason)),
                }
            }
            for member in &container.members {
                let Member::Draw(index) = *member else {
                    continue;
                };
                let Some(draw) = self.template.draw(index) else {
                    continue;
                };
                for set in &draw.set_properties {
                    outcomes.push(match self.copy(data, &appended, set, &[]) {
                        Ok(Some(property)) => Outcome::Drawn(at, index, property),
                        Ok(None) => continue,
                        // not a repair: a nameless draw is reported by its class.
                        Err(reason) => Outcome::Declined(
                            draw.name.clone().unwrap_or_else(|| "draw".to_owned()),
                            reason,
                        ),
                    });
                }
            }
        }
        (outcomes, spent)
    }

    /// Records `reason` against `object`, once.
    fn declined_by_name(&mut self, object: String, reason: &str) {
        let declined = Declined {
            container: object,
            reason: reason.to_owned(),
        };
        if !self.declined.contains(&declined) {
            self.declined.push(declined);
        }
    }

    /// The copy one `setProperty` makes (page 211): `None` where it has no effect or its `ref`
    /// names nothing, a reason where it is declined.
    fn copy(
        &self,
        data: &Data<'_>,
        appended: &Appended,
        set: &SetProperty,
        contained: &[&str],
    ) -> Result<Option<Property>, &'static str> {
        let target = set.target.as_deref().ok_or(NO_TARGET)?;
        let first = target.split_once('.').map_or(target, |(first, _)| first);
        if matches!(first, "setProperty" | "bindItems") {
            return Err(ILLEGAL_TARGET);
        }
        if !own_property(target, contained) {
            return Err(NOT_ITS_OWN);
        }
        if set.connection.is_some() {
            return Err(BY_CONNECTION);
        }
        if set.reference.contains("..") {
            return Err(DOT_DOT);
        }
        if WITHOUT_EFFECT.contains(&first) {
            return Ok(None);
        }
        if !QUALIFIED.iter().any(|q| set.reference.starts_with(q)) {
            return Err(IN_THE_FORM);
        }
        // A qualified reference does not read the node it is evaluated from, so any stands.
        let Some(Reference { start, steps }) = self.reference(0, &set.reference)? else {
            return Ok(None);
        };
        let found = data.follow(appended, start, &steps);
        let node = match found.as_slice() {
            [] => return Ok(None),
            [node] => *node,
            _ => return Err(NOT_ONE_VALUE),
        };
        let value = self.text_now(data, node).ok_or(NOT_ONE_VALUE)?;
        Ok(Some(Property {
            target: target.to_owned(),
            value,
        }))
    }

    /// The items one `bindItems` makes (page 212) for a field bound to `bound`, with whether a
    /// member gave no value; a reason where it is declined.
    fn items(
        &self,
        data: &Data<'_>,
        appended: &Appended,
        bind: &BindItems,
        bound: Option<DataNode>,
    ) -> Result<(BoundItems, bool), &'static str> {
        let value_ref = bind.value_ref.as_deref().ok_or(NO_VALUE_REF)?;
        if bind.connection.is_some() {
            return Err(BY_CONNECTION);
        }
        if bind.reference.contains("..") {
            return Err(DOT_DOT);
        }
        let reference = bind.reference.as_str();
        let members = if QUALIFIED.iter().any(|q| reference.starts_with(q)) {
            match self.reference(0, reference).map_err(|_| ITEMS_GRAMMAR)? {
                Some(Reference { start, steps }) => data.follow(appended, start, &steps),
                None => Vec::new(),
            }
        } else if reference.starts_with(['$', '!']) || reference.starts_with("xfa.") {
            return Err(ITEMS_GRAMMAR);
        } else {
            // Page 212: with no connection the ref is evaluated in the context of the data
            // node bound to the field; an unbound field has no context to evaluate it in.
            let steps = steps(reference).map_err(|_| ITEMS_GRAMMAR)?;
            bound.map_or_else(Vec::new, |start| data.follow(appended, start, &steps))
        };
        let value_steps = relative(value_ref)?;
        let label_steps = bind.label_ref.as_deref().map(relative).transpose()?;
        let mut items = BoundItems::default();
        let mut short = false;
        for member in members {
            let text_at = |steps: &[(&str, Index)]| {
                data.follow(appended, member, steps)
                    .first()
                    .and_then(|&node| self.text_now(data, node))
            };
            let Some(value) = text_at(&value_steps) else {
                short = true;
                continue;
            };
            // Page 212 has the value stand for the label where there is no labelRef; where one
            // is stated and names nothing in this member, the value stands for it too (ADR 7549).
            // not a repair: a choice, recorded in ADR 7549; the member's value is still read.
            let label = label_steps
                .as_deref()
                .and_then(text_at)
                .unwrap_or_else(|| value.clone());
            items.values.push(value);
            items.labels.push(label);
        }
        Ok((items, short))
    }

    /// The content of the data value `node` in the Data DOM as it now stands; `None` for a data
    /// group. A made value holds the default of the first form node bound to it, as step 4 makes
    /// it (page 209).
    fn text_now(&self, data: &Data<'_>, node: DataNode) -> Option<String> {
        if data.is_group(node) {
            return None;
        }
        match data.content(node) {
            Content::Group => None,
            Content::Text(text) => Some(text),
            // not a repair: a made value no field fills holds no text (page 199's default
            //   properties).
            Content::Unfilled => Some(self.made_text.get(&node).cloned().unwrap_or_default()),
        }
    }
}

#[cfg(test)]
mod tests;
