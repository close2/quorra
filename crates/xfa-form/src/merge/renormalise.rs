//! XFA 3.3's merge step 4, re-normalisation (pages 203–210), and the Data DOM it leaves.
//!
//! In `consumeData` mode an ancestor or a sibling match can bind a data node to a form node
//! whose nearest bound ancestor is not bound to the data node's parent, and a container the data
//! holds nothing for is left unbound. Page 203 has the processor reconcile the two by adjusting
//! the Data DOM to mirror the Form DOM, under the config's `adjustData` (page 891, `1` by
//! default). Page 203 states the measure: "Re-normalization always does the least moving it
//! can, so the data structure is kept as close to original structure as possible."
//!
//! Pages 206–210 show every way it alters the Data DOM, and each is a rule here:
//!
//! - **a data node moves to the data group of its form node's parent** where a sibling match
//!   (Example 4.66, page 206) or an ancestor match (Examples 4.65 and 4.68, pages 203–209) bound
//!   it elsewhere, appended after that group's children — which is how page 208's Example 4.67
//!   reverses two like-named values, and why it may;
//! - **a data group is inserted** for a subform the data held none for (Example 4.68, page 209:
//!   "data group E is inserted"), so that the nodes its contents bound can move under it;
//! - **a data value is created** for a field the data held none for (Example 4.69, page 209:
//!   "When a required data value is missing from the data, re-normalization creates a new data
//!   value holding default data.").
//!
//! A made node, like a moved one, is appended after the group's other children: Example 4.68
//! writes the inserted `E` after `C`, the data's last unmoved child, and Example 4.69 the made
//! `B` after `C`.
//!
//! **Where it does not apply.** Page 203: "Re-normalization is not done in matchTemplate mode
//! because it is not necessary"; this merge refuses `matchTemplate` (ADR 7181), so every merge
//! here is `consumeData`. With `adjustData` `0` the
//! Data DOM is altered only by the nodes the template explicitly references (page 891), which
//! page 199's step already makes. Among the bound nodes, re-normalisation moves only what a
//! match by name bound (pages 181–187): an explicit reference's node is where the reference names
//! it (page 199), a global value is shared outside the record (page 176), the record is the
//! root's whatever its place (page 182), and an attribute is its element's (page 202) — none of
//! those is a node page 203's contradiction is about, and the examples move none (ADR 7533).
//! Each record is re-normalised in its own pass, after page 202's step 3, as page 243's cycle
//! orders it, and a move never takes a node out of its record or under itself: such a move is
//! declined by name.
//!
//! **An empty merge** (page 172) has no data to adjust, and page 172 lets the processor insert
//! "default data matching the Form DOM" into the Data DOM; the glossary's entry for it (page
//! 1569's *empty merge*) says "default data, if defined by the template, is inserted", and page
//! 213 has the template supply default values to an empty merge. Under `adjustData` `1` the Data
//! DOM is made to match the Form DOM as step 4 would make it for data holding nothing: a record
//! named as the root subform under `xfa:data`, a data group for each subform and a data value for
//! each field and exclusion group that binds by name, each value holding the default its form
//! node took (page 182). It is made only where the packet's `xfa:data` holds no element at all,
//! so that no data the packet holds is set beside a record of this merge's making; under
//! `adjustData` `0` nothing is made, page 891's "does not alter the XML Data DOM".

use std::collections::HashMap;

use super::{
    AdjustData, Bind, Class, Container, Data, DataNode, FormNode, Matched, Merge, binds_a_group,
};

/// A move that would take a data node out of the record being merged.
const OUT_OF_THE_RECORD: &str = "re-normalisation would move a data node bound by name from \
     outside the record being merged, or into a data group outside it, and page 243 merges each \
     record alone (XFA 3.3 pages 203 and 243)";

/// A move that would put a data node under itself.
const UNDER_ITSELF: &str = "re-normalisation would move a data group under its own descendant \
     (XFA 3.3 page 203)";

/// An empty merge's root subform with no name, which the record its default data would go under
/// takes its name from.
const UNNAMED_ROOT: &str = "the root subform has no name, so an empty merge has none for the \
     record its default data would be inserted under, and no default data is inserted (XFA 3.3 \
     pages 172 and 182)";

/// A container an empty merge's default data leaves out.
const NOT_BY_NAME: &str = "an empty merge inserts default data here only where a match by name \
     would bind it, and this container is bound globally or by a data reference, whose data \
     node lies outside the record's structure (XFA 3.3 pages 172, 176 and 199)";

/// A node the merge made: page 199's for an explicit reference, page 210's for a container the
/// data held none for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MadeNode {
    /// The data group it was made under.
    pub(crate) parent: DataNode,
    /// Its name.
    pub(crate) name: String,
    /// Whether it is a data group rather than a data value.
    pub(crate) group: bool,
    /// A data value's text: the default of the field it binds (page 209's "default data"; page
    /// 199's "default properties"), empty where it binds none or the field has no default.
    pub(crate) text: String,
}

/// The Data DOM as the merge left it, as changes to the packet the merge read: what a writer
/// replays so that a saved packet agrees with it (ADR 7534).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DataDom {
    /// The nodes made, a [`DataNode::Created`] indexing this.
    pub(crate) made: Vec<MadeNode>,
    /// Each node appended to a data group's children — made there, or one of the packet's
    /// elements moved there — with the group, in the order appended. Replayed in order, each
    /// after the group's children so far, they give the Data DOM's order.
    pub(crate) appends: Vec<(DataNode, DataNode)>,
    /// The node re-normalisation made for each form node the binding steps left unbound, by the
    /// form node's index.
    pub(crate) renormalised: HashMap<usize, DataNode>,
}

impl DataDom {
    /// What `data` holds once the last pass is done; `renormalised` is taken.
    pub(super) fn new(
        data: &Data<'_>,
        nodes: &[FormNode],
        renormalised: &mut HashMap<usize, DataNode>,
    ) -> Self {
        let mut made: Vec<MadeNode> = data
            .created
            .iter()
            .map(|c| MadeNode {
                parent: c.parent,
                name: c.name.clone(),
                group: c.group,
                text: String::new(),
            })
            .collect();
        let renormalised = std::mem::take(renormalised);
        // A made value holds the default of the first field bound to it: the form node's own
        // value, which page 182 initialises from the template where the data does not fill it.
        let mut filled = vec![false; made.len()];
        for (at, node) in nodes.iter().enumerate() {
            let bound = renormalised.get(&at).copied().or(node.data);
            let (Some(DataNode::Created(index)), Some(value)) = (bound, node.value.as_ref()) else {
                continue;
            };
            if let (Some(m), Some(done)) = (made.get_mut(index), filled.get_mut(index))
                && !m.group
                && !*done
            {
                m.text.clone_from(value);
                *done = true;
            }
        }
        Self {
            made,
            appends: data.appends.clone(),
            renormalised,
        }
    }
}

impl Merge<'_, '_> {
    /// Page 203's step 4 over the Form DOM rooted at `root`, the record's, in document order:
    /// each container takes part where it binds by name (`bind` `once`, named, not transparent,
    /// outside the master pages and not a button of a named exclusion group).
    pub(super) fn renormalise(&mut self, root: usize) {
        // Step 4 rearranges a record's data (pages 203 and 243); data holding no record has
        // none to rearrange, and its root subform binds nothing.
        let Some(record) = self.data.as_ref().and_then(|data| data.record) else {
            return;
        };
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if let Some(n) = self.nodes.get(node) {
                pending.extend(n.children.iter().rev());
            }
            if node != root {
                self.adjust(node, record);
            }
        }
    }

    /// Where the form node at `node` takes part in step 4: the name it binds by, its parent, and
    /// whether its data is a group. A container takes part where it binds by name (`bind`
    /// `once`, named, not transparent), outside the master pages, and not as a button of an
    /// exclusion group that took its data in the short format.
    fn by_name(&self, node: usize) -> Option<(String, usize, bool)> {
        let n = self.nodes.get(node)?;
        let c = self.template.get(n.template)?;
        let by_name = matches!(c.class, Class::Subform | Class::Field | Class::ExclGroup)
            && c.bind == Bind::Once
            && !c.transparent_to_binding();
        let name = c.name.clone().filter(|_| by_name)?;
        let parent = n.parent?;
        if self.in_page_set(parent) || self.in_short_format_group(parent) {
            return None;
        }
        Some((name, parent, c.class == Class::Subform || binds_a_group(c)))
    }

    /// Step 4 for one form node: its data node made, moved, or left.
    fn adjust(&mut self, node: usize, record: usize) {
        let Some((name, parent, group)) = self.by_name(node) else {
            return;
        };
        let Some(n) = self.nodes.get(node) else {
            return;
        };
        let (bound, matched, container) = (n.data, n.matched, n.template);
        let Some(scope) = self.adjusted_scope(parent) else {
            return;
        };
        let Some(data) = self.data.as_mut() else {
            return;
        };
        match (bound, matched) {
            // Page 209: a container the data held none for is given one, under its parent's.
            (None, _) => {
                let made = data.create(scope, &name, group);
                self.renormalised.insert(node, made);
            }
            // Pages 206–209: a node a match by name bound under another group moves.
            (
                Some(DataNode::Element(at)),
                Some(Matched::Ancestor | Matched::Sibling | Matched::Direct),
            ) if data.parent_of(DataNode::Element(at)) != Some(scope) => {
                let record = DataNode::Element(record);
                if !data.descends_from(DataNode::Element(at), record)
                    || !data.descends_from(scope, record)
                {
                    self.decline(container, OUT_OF_THE_RECORD);
                } else if data.descends_from(scope, DataNode::Element(at)) {
                    self.decline(container, UNDER_ITSELF);
                } else {
                    data.relocate(at, scope);
                }
            }
            _ => {}
        }
    }

    /// The Data DOM of an empty merge (page 172) whose Form DOM is rooted at `root`, made under
    /// the packet's `xfa:data` element `data_root`: the default data matching the Form DOM, in
    /// Form DOM order, each node appended after its group's children as step 4 appends (pages
    /// 209–210). Nothing under `adjustData` other than `1`.
    pub(super) fn default_data(&mut self, root: usize, data_root: usize) -> DataDom {
        let mut dom = DataDom::default();
        if self.adjust_data != AdjustData::Renormalise {
            return dom;
        }
        let Some(n) = self.nodes.get(root) else {
            return dom;
        };
        let container = n.template;
        let Some(name) = self.template.get(container).and_then(|c| c.name.clone()) else {
            self.decline(container, UNNAMED_ROOT);
            return dom;
        };
        let record = DataNode::Element(data_root);
        dom.made.push(MadeNode {
            parent: record,
            name,
            group: true,
            text: String::new(),
        });
        dom.appends.push((DataNode::Created(0), record));
        dom.renormalised.insert(root, DataNode::Created(0));
        let mut pending: Vec<usize> = n.children.iter().rev().copied().collect();
        let mut left_out = Vec::new();
        while let Some(node) = pending.pop() {
            let Some(n) = self.nodes.get(node) else {
                continue;
            };
            pending.extend(n.children.iter().rev());
            let Some((name, parent, group)) = self.by_name(node) else {
                if self.template.get(n.template).is_some_and(|c| {
                    matches!(c.bind, Bind::Global | Bind::DataRef(_))
                        && matches!(c.class, Class::Subform | Class::Field | Class::ExclGroup)
                }) && !self.in_page_set(node)
                {
                    left_out.push(n.template);
                }
                continue;
            };
            let Some(scope) = self.default_scope(&dom, parent) else {
                continue;
            };
            let text = if group {
                String::new()
            } else {
                // not a repair: a field whose template states no default is given an empty value,
                //   as page 209's made value is; nothing of the file is replaced.
                n.value.clone().unwrap_or_default()
            };
            let made = DataNode::Created(dom.made.len());
            dom.made.push(MadeNode {
                parent: scope,
                name,
                group,
                text,
            });
            dom.appends.push((made, scope));
            dom.renormalised.insert(node, made);
        }
        for container in left_out {
            self.decline(container, NOT_BY_NAME);
        }
        dom
    }

    /// The made data group the nearest ancestor of `node` (itself included) that is not
    /// transparent to binding is given in an empty merge's default data, where it is given one.
    fn default_scope(&self, dom: &DataDom, node: usize) -> Option<DataNode> {
        let mut at = Some(node);
        while let Some(index) = at {
            let n = self.nodes.get(index)?;
            let transparent = self
                .template
                .get(n.template)
                .is_some_and(Container::transparent_to_binding);
            if !transparent {
                let data = dom.renormalised.get(&index).copied()?;
                let DataNode::Created(made) = data else {
                    return None;
                };
                return dom.made.get(made)?.group.then_some(data);
            }
            at = n.parent;
        }
        None
    }

    /// The data group the nearest ancestor of `node` (itself included) that takes part in
    /// binding is bound to once step 4 has reached it — transparent containers looked through
    /// (page 193) — where it is bound to a group.
    fn adjusted_scope(&self, node: usize) -> Option<DataNode> {
        let mut at = Some(node);
        while let Some(index) = at {
            let n = self.nodes.get(index)?;
            let transparent = self
                .template
                .get(n.template)
                .is_some_and(Container::transparent_to_binding);
            if !transparent {
                let data = self.renormalised.get(&index).copied().or(n.data)?;
                return self
                    .data
                    .as_ref()
                    .is_some_and(|d| d.is_group(data))
                    .then_some(data);
            }
            at = n.parent;
        }
        None
    }
}

impl Data<'_> {
    /// Whether `node` is `ancestor` or lies under it in the Data DOM as it now stands.
    fn descends_from(&self, node: DataNode, ancestor: DataNode) -> bool {
        let mut at = Some(node);
        // The Data DOM's depth is bounded by the packet's and by the made nodes, and a move never
        // puts a node under itself, so the walk ends; the count guards the reasoning.
        let mut steps = 0usize;
        while let Some(current) = at {
            if current == ancestor {
                return true;
            }
            steps = steps.saturating_add(1);
            if steps > self.parents.len().saturating_add(self.created.len()) {
                return false;
            }
            at = self.parent_of(current);
        }
        false
    }
}

#[cfg(test)]
mod tests;
