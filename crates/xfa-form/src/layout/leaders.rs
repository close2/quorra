//! Leaders and trailers (XFA 3.3 pages 314–326): subforms the layout lays down itself, before or
//! after a break (pages 314–316), at the start and end of a subform's content (bookends, pages
//! 317–318), and where a subform overflows one content area into the next (pages 318–325).
//!
//! A leader or trailer is a subform a `#` and an XML ID names, often inside a `proto` so that it
//! takes no part in the merge (page 322), or a SOM expression names, evaluated in the context of
//! the subform that asserts it (pages 322 and 360, ADR 8254), over the Form DOM's instances
//! where an index counts them (ADR 8261). The layout keeps its own instance of each: Form DOM
//! nodes made from the template as a merge with no data makes them — each container its
//! `initial` instances (page 339), each field its default value (page 182) — numbered after the
//! Form DOM's own, so that the layout lays one down exactly as it lays down any other subform.
//! What it places is [`Source::Laid`], since no node of the Form DOM carries it.
//!
//! An overflow leader or trailer is laid down from the innermost subform the overflow crosses:
//! its own where it asserts one, else the one it inherits through the subforms it lies in, an
//! empty assertion stopping the inheritance (pages 320 and 324–325). Each asserting subform
//! counts its own occurrences of each leader or trailer subform, leader and trailer together,
//! and passes over one whose maximum is spent to the next of its list, then to what it inherits
//! (pages 320–325).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::{Cut, LayoutError, Node, Run, Scope, Source};
use crate::merge::{FormDom, FormNode, MAX_FORM_NODES, MAX_FORM_TEXT};
use crate::som_declined;
use crate::template::{Class, Construct, SomNode, Template, Unresolved};

/// The layout's own instances of the leaders and trailers a template names: their Form DOM
/// nodes, numbered from `offset`, and each leader or trailer subform's instance root, by its
/// template index.
pub(super) struct Instances {
    pub(super) nodes: Vec<FormNode>,
    /// The bytes of the default values `nodes` hold, which the merge's [`MAX_FORM_TEXT`] bounds.
    text: usize,
    pub(super) roots: BTreeMap<usize, usize>,
    /// The leader and trailer subforms the merge's own bound left no room for, in whole or in
    /// part.
    pub(super) short: BTreeSet<usize>,
}

/// The instances of every subform a target of a leader or trailer names in `template`, their
/// nodes numbered from `offset`, the Form DOM's length: what each template container's targets
/// name in the template, and where the template declines one for an index counting instances,
/// what it names for each Form DOM node of that container (ADR 8261).
pub(super) fn instances(
    template: &Template,
    dom: &FormDom,
    offset: usize,
    searches: &Cell<usize>,
) -> Instances {
    let mut made = Instances {
        nodes: Vec::new(),
        text: 0,
        roots: BTreeMap::new(),
        short: BTreeSet::new(),
    };
    // Each template container with a target only the Form DOM's instances answer.
    let mut by_instance = BTreeSet::new();
    for at in 0..template.every_container() {
        for target in targets(template, at) {
            if searches.get() == 0 {
                return made;
            }
            let scope = Scope {
                template,
                dom,
                searches,
                form: None,
                here: at,
            };
            match named(scope, target) {
                Ok(Some(subform)) => made.add(template, subform, offset),
                Err(Named::Declined(Construct::InferredIndex | Construct::RepeatingInstances)) => {
                    by_instance.insert(at);
                }
                Ok(None) | Err(_) => {}
            }
        }
    }
    if by_instance.is_empty() {
        return made;
    }
    for form in 0..dom.len() {
        let Some(at) = dom.node(form).map(|node| node.template) else {
            continue;
        };
        if !by_instance.contains(&at) {
            continue;
        }
        for target in targets(template, at) {
            if searches.get() == 0 {
                return made;
            }
            let scope = Scope {
                template,
                dom,
                searches,
                form: Some(form),
                here: at,
            };
            if let Ok(Some(subform)) = named(scope, target) {
                made.add(template, subform, offset);
            }
        }
    }
    made
}

impl Instances {
    /// The instance of the leader or trailer subform `subform`, where it has none yet.
    fn add(&mut self, template: &Template, subform: usize, offset: usize) {
        if self.roots.contains_key(&subform) || self.short.contains(&subform) {
            return;
        }
        let first = self.nodes.len();
        if !build(template, subform, (&mut self.nodes, &mut self.text), offset) {
            self.short.insert(subform);
        }
        if self.nodes.len() > first {
            self.roots.insert(subform, offset.saturating_add(first));
        }
    }
}

/// Every target of a leader or trailer the template container `at` states: its bookends, its
/// overflow's and its breaks' leaders and trailers, each list split at its single spaces (page
/// 322).
fn targets(template: &Template, at: usize) -> impl Iterator<Item = &str> {
    let paging = template.get(at).map(|container| &container.paging);
    paging
        .into_iter()
        .flat_map(|paging| {
            [
                paging.bookend.leader.as_deref(),
                paging.bookend.trailer.as_deref(),
                paging.overflow.leader.as_deref(),
                paging.overflow.trailer.as_deref(),
            ]
            .into_iter()
            .chain(
                [&paging.before, &paging.after]
                    .into_iter()
                    .flatten()
                    .flat_map(|rule| [rule.leader.as_deref(), rule.trailer.as_deref()]),
            )
        })
        .flatten()
        .flat_map(|spec| spec.split(' '))
        .filter(|target| !target.is_empty())
}

/// The subform the leader or trailer `target` names for the object `scope` that asserts it: by `#`
/// and an XML ID, or by a SOM expression evaluated in that object's context, the object that uses
/// it (pages 322 and 360, ADRs 8254 and 8261). `Ok(None)` where it names nothing, text that is
/// no SOM expression among it (page 323).
///
/// # Errors
///
/// [`Named::Class`] where it names a container that is no subform, [`Named::Other`] another node,
/// and [`Named::Declined`] a SOM construction this layout does not follow.
fn named(scope: Scope<'_>, target: &str) -> Result<Option<usize>, Named> {
    let template = scope.template;
    if let Some(id) = target.strip_prefix('#') {
        // One look, taken from what every target's search shares: a list may name one subform any
        // number of times, for each instance of what states it.
        let Some(left) = scope.searches.get().checked_sub(1) else {
            return Err(Named::Declined(Construct::Bound));
        };
        scope.searches.set(left);
        return template.subform_by_id(id).map_err(Named::Class);
    }
    match scope.resolve(target) {
        Ok(SomNode::Container(at)) => match template.get(at).map(|c| c.class) {
            Some(Class::Subform) | None => Ok(Some(at)),
            Some(class) => Err(Named::Class(class)),
        },
        Ok(SomNode::Draw(_) | SomNode::ContentArea(_)) => Err(Named::Other),
        // Text that is no expression of chapter 3's grammar names no subform: page 323's
        // "Invalid Leader/Trailer Target", warned of and not laid down (ADR 9070).
        Err(Unresolved::Nothing | Unresolved::Declined(Construct::NotSom)) => Ok(None),
        Err(Unresolved::Declined(construct)) => Err(Named::Declined(construct)),
    }
}

/// What a leader's or trailer's target names where it is no subform.
enum Named {
    /// A container of this class.
    Class(Class),
    /// A `draw` or a content area.
    Other,
    /// A SOM construction this layout does not follow.
    Declined(Construct),
}

/// Adds the instance of the subform `subform` and what it holds to `nodes`, numbered from
/// `offset`; `false` where the merge's own bound left no room for all of it.
fn build(
    template: &Template,
    subform: usize,
    (nodes, text): (&mut Vec<FormNode>, &mut usize),
    offset: usize,
) -> bool {
    // An explicit stack of (template container, parent's index in `nodes`, instance number, the
    // instances asked for), in document order, so that a deep leader costs a vector and not the
    // call stack. One entry stands for every instance still to be made of its container: a
    // template may ask for four thousand million of them.
    let mut pending = vec![(subform, None::<usize>, 0_u32, 1_u32)];
    while let Some((at, parent, instance, initial)) = pending.pop() {
        let next = instance.saturating_add(1);
        if next < initial {
            pending.push((at, parent, next, initial));
        }
        let Some(container) = template.get(at) else {
            continue;
        };
        *text = text.saturating_add(container.default.as_ref().map_or(0, String::len));
        if nodes.len() >= MAX_FORM_NODES || *text > MAX_FORM_TEXT {
            // A resource bound (principle 3), the merge's own: what does not fit is not made,
            // and the caller says so.
            return false;
        }
        let own = nodes.len();
        nodes.push(FormNode {
            template: at,
            parent: parent.map(|p| offset.saturating_add(p)),
            children: Vec::new(),
            instance,
            data: None,
            binds_a_group: false,
            matched: None,
            presence: container.presence,
            value: container.default.clone(),
            properties: Vec::new(),
            items: None,
        });
        if let Some(holder) = parent.and_then(|p| nodes.get_mut(p)) {
            holder.children.push(offset.saturating_add(own));
        }
        for &child in container.children.iter().rev() {
            let Some(member) = template.get(child) else {
                continue;
            };
            if matches!(member.class, Class::PageSet | Class::PageArea) {
                continue;
            }
            // Page 339: an empty merge makes `initial` instances of each.
            if member.occur.initial > 0 {
                pending.push((child, Some(own), 0, member.occur.initial));
            }
        }
    }
    true
}

impl<'a> Run<'a> {
    /// The instance root of the leader or trailer `spec` names for the Form DOM node `form`, a
    /// single target; what is wrong with it is said (pages 322–323 and 625).
    pub(super) fn piece_of(&mut self, form: usize, spec: &str) -> Option<usize> {
        if spec.is_empty() {
            return None;
        }
        // not a repair: every Form DOM node the layout lays down is one of its own, and an index
        //   past the template's names no container, from which a SOM target names nothing.
        let here = self.node(form).map_or(usize::MAX, |node| node.template);
        let scope = Scope {
            template: self.template,
            dom: self.dom,
            searches: self.searches,
            form: Some(form),
            here,
        };
        match named(scope, spec) {
            Ok(Some(subform)) => {
                if self.laid_short.contains(&subform) {
                    self.decline(
                        form,
                        "names a leader or trailer whose instances (page 339) pass the merge's \
                         bound of form nodes; what is past the bound is not laid down",
                    );
                }
                self.laid_roots.get(&subform).copied()
            }
            Ok(None) => {
                self.note(
                    form,
                    "names a leader or trailer that does not exist, or by text that is no SOM \
                     expression, of which page 323 asks a warning; it is not laid down",
                    true,
                );
                None
            }
            Err(Named::Declined(construct)) => {
                self.decline(
                    form,
                    som_declined!(
                        construct,
                        "names a leader or trailer by a SOM expression using ",
                        ", which this layout does not resolve (page 322); it is not laid down"
                    ),
                );
                None
            }
            Err(Named::Class(Class::SubformSet)) => {
                self.decline(
                    form,
                    "names a subform set as a leader or trailer (page 625), which this layout \
                     does not lay down",
                );
                None
            }
            Err(Named::Class(_) | Named::Other) => {
                self.note(
                    form,
                    "names as a leader or trailer an object that is no subform, of which page \
                     323 asks a warning; it is not laid down",
                    true,
                );
                None
            }
        }
    }

    /// Lays down the bookend leader or trailer `spec` names inside the layout node `parent`,
    /// the subform `form`'s (pages 317–318), as a member of its content.
    pub(super) fn lay_bookend(
        &mut self,
        form: usize,
        spec: Option<&str>,
        parent: usize,
    ) -> Result<(), LayoutError> {
        let Some(piece) = spec.and_then(|spec| self.piece_of(form, spec)) else {
            return Ok(());
        };
        if self.laying.contains(&piece) {
            self.decline(
                form,
                "names a bookend leader or trailer that lays itself down again within itself, \
                 which page 317 gives no end to; it is not laid down",
            );
            return Ok(());
        }
        self.laying.push(piece);
        let laid = self.lay_container(piece, parent);
        self.laying.pop();
        laid
    }

    /// The leader or trailer instance `piece` laid out once, apart: its nodes with their
    /// rectangles from its own top-left corner, a root first, whose parent is `None`; empty where
    /// its presence keeps it out of layout (page 732).
    pub(super) fn lay_piece(&mut self, piece: usize) -> Result<Vec<Node>, LayoutError> {
        // The caller has taken the nodes laid so far, so the stand-in is node zero and the
        // piece's root node one.
        let stand_in = self.push(Node {
            source: Source::ContentArea(0),
            parent: None,
            extent: super::Rect::default(),
            content: super::Rect::default(),
            visible: true,
            text: Vec::new(),
            border: None,
            figure: None,
            cut: Cut::default(),
            widget: None,
            image: None,
            caption_graphic: None,
            barcode: None,
            turn: None,
        })?;
        self.laying.push(piece);
        let laid = self.lay_container(piece, stand_in);
        self.laying.pop();
        laid?;
        let mut nodes = std::mem::take(&mut self.nodes);
        self.reach.clear();
        self.flowing.clear();
        self.flows.clear();
        self.paragraphs.clear();
        super::absolute(&mut nodes);
        let (dx, dy) = nodes
            .get(1)
            .map_or((0.0, 0.0), |root| (root.extent.x, root.extent.y));
        Ok(nodes
            .into_iter()
            .skip(1)
            .map(|mut node| {
                // The stand-in is dropped, so every other index moves down by one; the root's
                // parent was the stand-in, and is none.
                node.parent = node
                    .parent
                    .filter(|&p| p != stand_in)
                    .map(|p| p.saturating_sub(1));
                node.moved_by(-dx, -dy);
                node
            })
            .collect())
    }

    /// The Form DOM node `at`, of the Form DOM or of the layout's own leaders and trailers.
    pub(super) fn node(&self, at: usize) -> Option<&'a FormNode> {
        self.form.get(at).or_else(|| {
            at.checked_sub(self.form.len())
                .and_then(|k| self.laid.get(k))
        })
    }

    /// What a node laid down from `source` is, as the layout hands it out: a container of a
    /// leader's or trailer's instance is [`Source::Laid`].
    pub(super) fn exposed(&self, source: Source) -> Source {
        match source {
            Source::Container { template, form } if form >= self.form.len() => {
                Source::Laid(template)
            }
            other => other,
        }
    }
}
