//! Leaders and trailers (XFA 3.3 pages 314–326): subforms the layout lays down itself, before or
//! after a break (pages 314–316), at the start and end of a subform's content (bookends, pages
//! 317–318), and where a subform overflows one content area into the next (pages 318–325).
//!
//! A leader or trailer is a subform a `#` and an XML ID names, often inside a `proto` so that it
//! takes no part in the merge (page 322), or a SOM expression names, evaluated in the context of
//! the subform that asserts it (pages 322 and 360, ADR 8254). The layout keeps its own instance of each: Form DOM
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

use std::collections::BTreeMap;

use super::{Cut, LayoutError, Node, Run, Source};
use crate::merge::{FormNode, MAX_FORM_NODES};
use crate::som_declined;
use crate::template::{Class, Construct, SomNode, Template, Unresolved};

/// The layout's own instances of the leaders and trailers a template names: their Form DOM
/// nodes, numbered from `offset`, and each leader or trailer subform's instance root, by its
/// template index.
pub(super) struct Instances {
    pub(super) nodes: Vec<FormNode>,
    pub(super) roots: BTreeMap<usize, usize>,
}

/// The instances of every subform a target of a leader or trailer names in `template`,
/// their nodes numbered from `offset`, the Form DOM's length.
pub(super) fn instances(template: &Template, offset: usize) -> Instances {
    let mut made = Instances {
        nodes: Vec::new(),
        roots: BTreeMap::new(),
    };
    for at in 0..template.every_container() {
        let Some(container) = template.get(at) else {
            continue;
        };
        let paging = &container.paging;
        let specs = [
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
        .flatten();
        for spec in specs {
            for target in spec.split(' ').filter(|target| !target.is_empty()) {
                if let Ok(Some(subform)) = named(template, at, target)
                    && !made.roots.contains_key(&subform)
                {
                    let root = offset.saturating_add(made.nodes.len());
                    if build(template, subform, &mut made.nodes, offset) {
                        made.roots.insert(subform, root);
                    }
                }
            }
        }
    }
    made
}

/// The subform the leader or trailer `target` names for the template container `here` that
/// asserts it: by `#` and an XML ID, or by a SOM expression evaluated in `here`'s context, the
/// object that uses it (pages 322 and 360, ADR 8254). `Ok(None)` where it names nothing.
///
/// # Errors
///
/// [`Named::Class`] where it names a container that is no subform, [`Named::Other`] another node,
/// and [`Named::Declined`] a SOM construction this layout does not follow.
fn named(template: &Template, here: usize, target: &str) -> Result<Option<usize>, Named> {
    if let Some(id) = target.strip_prefix('#') {
        return template.subform_by_id(id).map_err(Named::Class);
    }
    match template.resolve_from(here, target) {
        Ok(SomNode::Container(at)) => match template.get(at).map(|c| c.class) {
            Some(Class::Subform) | None => Ok(Some(at)),
            Some(class) => Err(Named::Class(class)),
        },
        Ok(SomNode::Draw(_) | SomNode::ContentArea(_)) => Err(Named::Other),
        Err(Unresolved::Nothing) => Ok(None),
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
/// `offset`; `false` where the merge's own bound leaves no room for it.
fn build(template: &Template, subform: usize, nodes: &mut Vec<FormNode>, offset: usize) -> bool {
    if nodes.len() >= MAX_FORM_NODES {
        return false;
    }
    // An explicit stack of (template container, parent's index in `nodes`, instance number), in
    // document order, so that a deep leader costs a vector and not the call stack.
    let mut pending = vec![(subform, None::<usize>, 0_u32)];
    while let Some((at, parent, instance)) = pending.pop() {
        let Some(container) = template.get(at) else {
            continue;
        };
        if nodes.len() >= MAX_FORM_NODES {
            // A resource bound (principle 3), the merge's own: what does not fit is not made.
            break;
        }
        let own = nodes.len();
        nodes.push(FormNode {
            template: at,
            parent: parent.map(|p| offset.saturating_add(p)),
            children: Vec::new(),
            instance,
            data: None,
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
            for k in (0..member.occur.initial).rev() {
                pending.push((child, Some(own), k));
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
        match named(self.template, here, spec) {
            Ok(Some(subform)) => self.laid_roots.get(&subform).copied(),
            Ok(None) => {
                self.note(
                    form,
                    "names a leader or trailer that does not exist, of which page 323 asks a \
                     warning; it is not laid down",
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
