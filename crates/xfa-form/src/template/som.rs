//! XFA 3.3's Scripting Object Model (chapter 3, pages 86–121) over the template and over the Form
//! DOM's instances: which container, draw or content area a SOM expression names.
//!
//! Three callers ask. An XFAF form's PDF field name is a SOM expression from the root (pages
//! 72–73, [`Names::resolve`]); a script's unqualified name is searched for by page 114's order
//! ([`Names::scope`]); and a layout target — a break's `target` (page 360), an overflow's
//! `target` (pages 366 and 791) and a leader or trailer (page 322) — names a page area, a content
//! area or a subform, "evaluated in the context of the object that is currently being laid down"
//! (page 360), which [`Template::resolve_from`] and [`FormDom::resolve_from`] answer.
//!
//! **One grammar, two trees.** An expression is read once and resolved over a `Tree`: the
//! template's containers, or the Form DOM's instances (ADR 8261). A name is matched among a node's
//! children in document order: its containers (in the Form DOM, their instances), its `draw`s and
//! a page area's `contentArea`s. A nameless node is transparent, its children taken as its
//! parent's (page 94), and an `area` always is (page 95); `#class` matches a node of that class
//! among the true children, transparent or not (page 96). An unqualified reference's unstated
//! index is inferred, level by level, from the container's own full name (pages 115–119), and a
//! relative index moves it (page 120).
//!
//! **Properties as steps.** A node's properties are reached "using the same syntax as elements"
//! (page 97), an explicitly named child winning a clash (page 98). `parent` climbs one level
//! (pages 103 and 114, `$.parent.parent`), to the template or form object above a top-level
//! subform; after a climb an unstated index is `[0]`, the line page 119 infers along being
//! broken. Any other property — an attribute such as `x`, or an element such as `border` — names
//! a value or a node no layout places, where page 360 asks for "an object", and is declined by
//! name; so is an expression that ends on the template or form object (ADR 8277). A property is
//! itself an object with a `parent` (page 103), so `$.border.parent` is the node holding the
//! border; a step to anything else under a property stays declined (ADR 8294).
//!
//! **What the template answers.** The template answers for the Form DOM wherever an index counts
//! nodes that each stand for one instance: the page set, its page areas and their content areas
//! are copied once, and a subform whose `occur` is exactly one has one instance. Where an index
//! would count instances of a container that may repeat, the template declines by name, and the
//! Form DOM answers.
//!
//! **The bound.** A template is untrusted (principle 3): an expression longer than
//! [`MAX_EXPRESSION`] bytes or of more than [`MAX_STEPS`] steps is declined, and so is a search
//! that visits more than [`MAX_VISITS`] nodes; a transparent subtree is walked with an explicit
//! stack, never the call stack. A template may state any number of expressions, so each caller
//! that resolves many holds them to one bound between them: a layout to [`MAX_SEARCHED`], the
//! names of a form's fields and its scripts' paths to [`MAX_LISTED`], and a packet's prototype
//! references to `MAX_REFERENCED` of the `prototype` module (ADR 9649).

mod names;
mod properties;
mod terms;

pub use names::{Located, MAX_LISTED, Names};
pub use terms::{StrayEscape, terms};

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;

use super::{Class, Member, Template};
use crate::merge::{FormDom, FormNode};

/// The longest expression [`Template::resolve_from`] reads, in bytes.
pub const MAX_EXPRESSION: usize = 1024;

/// The most steps (names between `.`) [`Template::resolve_from`] follows.
pub const MAX_STEPS: usize = 64;

/// The most nodes one resolution visits, transparent subtrees and the levels of page 114's
/// search together.
pub const MAX_VISITS: usize = 1 << 18;

/// The most nodes the targets of one layout visit between them. A target a row states is resolved
/// for each instance of the row, among all of them where only the Form DOM can count them, so a
/// table of ten thousand rows asks for a hundred million.
pub const MAX_SEARCHED: usize = 1 << 28;

/// A node a SOM expression names in the template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SomNode {
    /// A container, by its index in the template.
    Container(usize),
    /// A `draw`, by its index in [`Template::draw`]'s list.
    Draw(usize),
    /// A page area's `contentArea`, by its index in [`Template::content_area`]'s list.
    ContentArea(usize),
}

/// Why a SOM expression names no node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unresolved {
    /// It is an expression this resolver follows, and the template holds nothing it names: page
    /// 114's failure, where the search reaches the root, or a later step matches nothing.
    Nothing,
    /// It uses a construction this resolver does not follow; [`Construct`] names it.
    Declined(Construct),
}

/// A construction of the SOM grammar that [`Template::resolve_from`] does not follow, each for a
/// reason of its own: [`som_declined!`](crate::som_declined) makes it a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Construct {
    /// A shortcut or a root that names another DOM than the template and the form: `$data`,
    /// `$record`, `!`, `$layout`, `$host` and the rest of page 91's table.
    AnotherDom,
    /// `..`, a descendant at any level (page 103), which may name several.
    Descendants,
    /// `[*]` or a predicate (pages 100–101), which select several or evaluate a script.
    Several,
    /// `[+n]` or `[-n]` in a qualified expression, where page 120 says relative indexing "cannot
    /// be used".
    RelativeIndex,
    /// An unqualified name matching several nodes, with no index stated, at a level whose index
    /// pages 115–119 infer from instances of a container that may repeat: the template alone
    /// cannot count them ([`FormDom::resolve_from`] can).
    InferredIndex,
    /// An index counting instances of a container that may repeat, which only the Form DOM holds
    /// ([`FormDom::resolve_from`] counts them).
    RepeatingInstances,
    /// Text that is no expression of the grammar — a call such as `som(...)`, a space, a quote.
    NotSom,
    /// A step into a `proto`, whose members play no part in the form (page 225) and are reached by
    /// a prototype reference alone.
    Proto,
    /// A property rather than a node a layout places: an attribute or a property element of a
    /// container, draw or content area (pages 97–99), or the template or form object itself,
    /// which `parent` climbs to from a top-level subform (page 103). Page 360 asks for "an
    /// object" to lay out to, and a property is none.
    Property,
    /// An expression or a search past the resolver's bounds.
    Bound,
}

/// The sentence a remark gives for a [`Construct`]: `$head`, the construction and its page, then
/// `$tail`. A layout remark is a `&'static str`, so the sentence is put together at compile time.
#[macro_export]
#[doc(hidden)]
macro_rules! som_declined {
    ($construct:expr, $head:literal, $tail:literal) => {
        match $construct {
            $crate::template::Construct::AnotherDom => concat!(
                $head,
                "a shortcut to another DOM than the template and the form (page 91)",
                $tail
            ),
            $crate::template::Construct::Descendants => {
                concat!($head, "`..`, which selects at any level (page 103)", $tail)
            }
            $crate::template::Construct::Several => concat!(
                $head,
                "`[*]` or a predicate, which selects several nodes (pages 100–101)",
                $tail
            ),
            $crate::template::Construct::RelativeIndex => {
                concat!(
                    $head,
                    "a relative index in a qualified expression, which page 120 does not allow",
                    $tail
                )
            }
            $crate::template::Construct::InferredIndex => concat!(
                $head,
                "a name matching several, whose index page 115 infers from the instances of a \
                 container that may repeat",
                $tail
            ),
            $crate::template::Construct::RepeatingInstances => concat!(
                $head,
                "an index counting the instances of a container that may repeat (page 115)",
                $tail
            ),
            $crate::template::Construct::NotSom => concat!(
                $head,
                "text that is no expression of chapter 3's grammar, such as page 227's \
                 `som(...)`",
                $tail
            ),
            $crate::template::Construct::Proto => {
                concat!($head, "a step into a `proto` (page 225)", $tail)
            }
            $crate::template::Construct::Property => concat!(
                $head,
                "a property, an attribute or property element (pages 97–99) or the root \
                 `parent` climbs to (page 103), which is no object to lay out to (page 360)",
                $tail
            ),
            $crate::template::Construct::Bound => concat!(
                $head,
                "more than the resolver's bound on length, steps or search allows",
                $tail
            ),
        }
    };
}

/// Where an expression starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    /// Unqualified: page 114's search from the container, its indexes inferred (pages 115–119).
    Scope,
    /// `$`: the container itself (page 109).
    Here,
    /// `$form` or `xfa.form` (`instances`, the Form DOM's), or `$template` or `xfa.template`: the
    /// top level.
    Top { instances: bool },
}

/// The index a step states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Index {
    /// None: inferred where the reference is unqualified (pages 115–119), else `[0]` (page 119).
    Unstated,
    /// `[n]`.
    At(usize),
    /// `[-n]` (`back`) or `[+n]`: page 120's "nnn less than what it would have been if \[-nnn]
    /// had not been specified", or more.
    Relative { back: bool, by: usize },
}

/// One step: a name or a `#class`, with the index it states.
#[derive(Debug, Clone)]
pub(super) struct Step<'e> {
    /// Whether the step is `#class` (page 96).
    pub(super) class: bool,
    /// The name or the class, without its `#` or index.
    pub(super) name: Cow<'e, str>,
    /// The index it states.
    pub(super) index: Index,
}

/// The visits left to one resolution.
struct Budget(usize);

impl Budget {
    /// One resolution's visits, [`MAX_VISITS`] or what is `left` of its caller's where that is
    /// fewer.
    fn of(left: &Cell<usize>) -> Self {
        Self(left.get().min(MAX_VISITS))
    }

    /// Takes what a resolution handed [`Self::of`] `left` visited out of it.
    fn spent(&self, left: &Cell<usize>) {
        let handed = left.get().min(MAX_VISITS);
        // not a repair: a budget only falls, so what is left of the hand-out is never past it.
        left.set(left.get().saturating_sub(handed.saturating_sub(self.0)));
    }

    fn spend(&mut self) -> Result<(), Unresolved> {
        self.0 = self
            .0
            .checked_sub(1)
            .ok_or(Unresolved::Declined(Construct::Bound))?;
        Ok(())
    }
}

/// Page 91's shortcuts and `xfa`'s children that name a DOM other than the template and the form.
const OTHER_DOMS: [&str; 13] = [
    "$data",
    "$record",
    "$connectionSet",
    "$layout",
    "$host",
    "$dataWindow",
    "$event",
    "$config",
    "$xfa",
    "!",
    "xfa",
    "$signature",
    "$sourceSet",
];

/// `expression` read into where it starts and its steps.
pub(super) fn parse(expression: &str) -> Result<(Start, Vec<Step<'_>>), Unresolved> {
    let declined = |construct| Err(Unresolved::Declined(construct));
    let expression = expression.trim();
    if expression.len() > MAX_EXPRESSION {
        return declined(Construct::Bound);
    }
    let Ok(mut terms) = terms(expression) else {
        return declined(Construct::NotSom);
    };
    // not a repair: the terms between the first and the last, none where there are fewer than
    //   three; an empty one is `..`.
    let between = terms
        .get(1..terms.len().saturating_sub(1))
        .unwrap_or_default();
    if between.iter().any(|term| term.is_empty()) {
        return declined(Construct::Descendants);
    }
    if expression.contains("[*]") || expression.contains(".[") || expression.contains(".(") {
        return declined(Construct::Several);
    }
    if expression.contains(['(', ')', ' ', '"', '\'', '\t', '\n', '\r', ',', ';']) {
        return declined(Construct::NotSom);
    }
    if terms.len() > MAX_STEPS {
        return declined(Construct::Bound);
    }
    if terms.iter().any(|term| term.is_empty()) {
        return declined(Construct::NotSom);
    }
    let (start, skip) = match (
        terms.first().map(AsRef::as_ref),
        terms.get(1).map(AsRef::as_ref),
    ) {
        (Some("$"), _) => (Start::Here, 1),
        (Some("$form"), _) => (Start::Top { instances: true }, 1),
        (Some("$template"), _) => (Start::Top { instances: false }, 1),
        (Some("xfa"), Some("form")) => (Start::Top { instances: true }, 2),
        (Some("xfa"), Some("template")) => (Start::Top { instances: false }, 2),
        (Some(head), _) if OTHER_DOMS.contains(&head) || head.starts_with(['$', '!']) => {
            return declined(Construct::AnotherDom);
        }
        _ => (Start::Scope, 0),
    };
    terms.drain(..skip);
    let steps = terms.iter().map(step).collect::<Result<Vec<_>, _>>()?;
    if steps.is_empty() && start != Start::Here {
        return Err(Unresolved::Nothing);
    }
    // Page 120: "Relative indexing cannot be used in fully-qualified SOM expressions".
    if start != Start::Scope
        && steps
            .iter()
            .any(|step| matches!(step.index, Index::Relative { .. }))
    {
        return declined(Construct::RelativeIndex);
    }
    Ok((start, steps))
}

/// One term read into a [`Step`].
fn step<'e>(term: &Cow<'e, str>) -> Result<Step<'e>, Unresolved> {
    let not_som = Unresolved::Declined(Construct::NotSom);
    let (name, index) = match term.split_once('[') {
        Some((name, rest)) => {
            let inside = rest.strip_suffix(']').ok_or(not_som)?.trim();
            let index = match inside.split_at_checked(1) {
                Some(("+", by)) => Index::Relative {
                    back: false,
                    by: by.parse().map_err(|_| not_som)?,
                },
                Some(("-", by)) => Index::Relative {
                    back: true,
                    by: by.parse().map_err(|_| not_som)?,
                },
                _ => Index::At(inside.parse().map_err(|_| not_som)?),
            };
            (name, index)
        }
        None => (term.as_ref(), Index::Unstated),
    };
    if name.is_empty() || name.contains([']', '[']) {
        return Err(not_som);
    }
    let class = name.starts_with('#');
    let within = usize::from(class)..name.len();
    let name = match term {
        // not a repair: `within` is a range of the term, from a byte that is `#` or its start.
        Cow::Borrowed(term) => Cow::Borrowed(term.get(within).unwrap_or_default()),
        Cow::Owned(term) => Cow::Owned(term.get(within).unwrap_or_default().to_owned()),
    };
    Ok(Step { class, name, index })
}

/// A tree a SOM expression is resolved over: the template, or the Form DOM's instances. Both are
/// read by one grammar, [`Resolution`].
trait Tree {
    /// A node of the tree: a container or an instance of one, a `draw` or a content area.
    type Node: Copy + PartialEq;

    /// The children of `parent` in document order; the top level's for `None`.
    fn children(&self, parent: Option<Self::Node>) -> Vec<Self::Node>;

    /// The node holding `node`; `None` at the top level.
    fn parent(&self, node: Self::Node) -> Option<Self::Node>;

    /// The name a SOM expression sees `node` by: `None` for a transparent one, nameless or an
    /// `area` (pages 94–95).
    fn name(&self, node: Self::Node) -> Option<&str>;

    /// The class `#class` names `node` by (page 96).
    fn class(&self, node: Self::Node) -> &'static str;

    /// Whether the Form DOM holds exactly one instance of `node` wherever it holds its parent, so
    /// that an index counting it counts instances.
    fn single(&self, node: Self::Node) -> bool;
}

/// The template as a [`Tree`]: its containers, draws and content areas.
struct InTemplate<'t>(&'t Template);

impl Tree for InTemplate<'_> {
    type Node = SomNode;

    fn children(&self, parent: Option<SomNode>) -> Vec<SomNode> {
        let template = self.0;
        match parent {
            None => template
                .roots
                .iter()
                .copied()
                .map(SomNode::Container)
                .collect(),
            Some(SomNode::Container(at)) => template.get(at).map_or_else(Vec::new, |container| {
                container
                    .members
                    .iter()
                    .map(|&member| node_of(member))
                    .collect()
            }),
            Some(SomNode::Draw(_) | SomNode::ContentArea(_)) => Vec::new(),
        }
    }

    fn parent(&self, node: SomNode) -> Option<SomNode> {
        match node {
            SomNode::Container(at) => self
                .0
                .get(at)
                .and_then(|container| container.parent)
                .map(SomNode::Container),
            // The container whose members hold it, which a `parent` step after it climbs to
            // (page 103); a template states few, and one is looked for only on such a step.
            SomNode::Draw(_) | SomNode::ContentArea(_) => (0..)
                .map_while(|at| self.0.get(at).map(|container| (at, container)))
                .find(|(_, container)| {
                    container
                        .members
                        .iter()
                        .any(|&member| node_of(member) == node)
                })
                .map(|(at, _)| SomNode::Container(at)),
        }
    }

    fn name(&self, node: SomNode) -> Option<&str> {
        name_in(self.0, node)
    }

    fn class(&self, node: SomNode) -> &'static str {
        class_in(self.0, node)
    }

    /// A subform or subform set whose `occur` is exactly one, or any other node, which the merge
    /// copies once (pages 171 and 339).
    fn single(&self, node: SomNode) -> bool {
        names::single(self.0, node)
    }
}

/// The name a SOM expression sees the template node `node` by: `None` for a transparent one,
/// nameless or an `area` (pages 94–95).
fn name_in(template: &Template, node: SomNode) -> Option<&str> {
    match node {
        SomNode::Container(at) => template
            .get(at)
            .filter(|container| container.class != Class::Area)
            .and_then(|container| container.name.as_deref()),
        SomNode::Draw(at) => template.draw(at).and_then(|draw| draw.name.as_deref()),
        SomNode::ContentArea(at) => template
            .content_area(at)
            .and_then(|area| area.name.as_deref()),
    }
}

/// The class `#class` names the template node `node` by (page 96).
fn class_in(template: &Template, node: SomNode) -> &'static str {
    match node {
        SomNode::Container(at) => template
            .get(at)
            .map_or("", |container| container.class.name()),
        SomNode::Draw(_) => "draw",
        SomNode::ContentArea(_) => "contentArea",
    }
}

/// The node a template member is.
fn node_of(member: Member) -> SomNode {
    match member {
        Member::Container(at) => SomNode::Container(at),
        Member::Draw(at) => SomNode::Draw(at),
        Member::ContentArea(at) => SomNode::ContentArea(at),
    }
}

/// The Form DOM's instances as a [`Tree`]: its nodes, and beside each the draws and content areas
/// its container holds, which the merge does not copy but which page 90 makes nodes of the form
/// all the same.
struct InForm<'f> {
    template: &'f Template,
    nodes: &'f [FormNode],
    roots: &'f [usize],
}

impl Tree for InForm<'_> {
    type Node = FormSomNode;

    /// A node's children are its container's members in document order, each container member
    /// standing for its instances among the node's own, in the Form DOM's order.
    fn children(&self, parent: Option<FormSomNode>) -> Vec<FormSomNode> {
        let holder = match parent {
            None => {
                return self
                    .roots
                    .iter()
                    .copied()
                    .map(FormSomNode::Instance)
                    .collect();
            }
            Some(FormSomNode::Instance(holder)) => holder,
            Some(_) => return Vec::new(),
        };
        let Some(node) = self.nodes.get(holder) else {
            return Vec::new();
        };
        let members = self
            .template
            .get(node.template)
            .map_or(&[][..], |container| container.members.as_slice());
        let position: BTreeMap<usize, usize> = members
            .iter()
            .enumerate()
            .filter_map(|(k, member)| match *member {
                Member::Container(at) => Some((at, k)),
                Member::Draw(_) | Member::ContentArea(_) => None,
            })
            .collect();
        let mut out = Vec::with_capacity(node.children.len().saturating_add(members.len()));
        // How far into `members` the draws and content areas have been given.
        let mut next = 0;
        for &child in &node.children {
            let at = self
                .nodes
                .get(child)
                .and_then(|child| position.get(&child.template).copied())
                // not a repair: the merge makes every child an instance of a member of its
                //   holder's container; one that were not is given where the walk has reached.
                .unwrap_or(next);
            others(holder, members, &mut next, at, &mut out);
            out.push(FormSomNode::Instance(child));
        }
        others(holder, members, &mut next, members.len(), &mut out);
        out
    }

    fn parent(&self, node: FormSomNode) -> Option<FormSomNode> {
        match node {
            FormSomNode::Instance(at) => self
                .nodes
                .get(at)
                .and_then(|node| node.parent)
                .map(FormSomNode::Instance),
            FormSomNode::Draw { holder, .. } | FormSomNode::ContentArea { holder, .. } => {
                Some(FormSomNode::Instance(holder))
            }
            FormSomNode::Template(_) => None,
        }
    }

    fn name(&self, node: FormSomNode) -> Option<&str> {
        name_in(self.template, self.template_node(node)?)
    }

    fn class(&self, node: FormSomNode) -> &'static str {
        self.template_node(node)
            .map_or("", |node| class_in(self.template, node))
    }

    /// Every node of the Form DOM is one instance.
    fn single(&self, _: FormSomNode) -> bool {
        true
    }
}

/// The draws and content areas among `members` from `next` up to `upto`, given in `out` as nodes
/// of the Form DOM node `holder`.
fn others(
    holder: usize,
    members: &[Member],
    next: &mut usize,
    upto: usize,
    out: &mut Vec<FormSomNode>,
) {
    // not a repair: a range already given (`next` past `upto`) holds no member to give.
    for member in members.get(*next..upto).unwrap_or_default() {
        match *member {
            Member::Container(_) => {}
            Member::Draw(draw) => out.push(FormSomNode::Draw { holder, draw }),
            Member::ContentArea(area) => out.push(FormSomNode::ContentArea { holder, area }),
        }
    }
    *next = (*next).max(upto);
}

impl InForm<'_> {
    /// The template node `node` is an instance of.
    fn template_node(&self, node: FormSomNode) -> Option<SomNode> {
        match node {
            FormSomNode::Instance(at) => self
                .nodes
                .get(at)
                .map(|node| SomNode::Container(node.template)),
            FormSomNode::Draw { draw, .. } => Some(SomNode::Draw(draw)),
            FormSomNode::ContentArea { area, .. } => Some(SomNode::ContentArea(area)),
            FormSomNode::Template(node) => Some(node),
        }
    }
}

/// The property every object but `xfa` has that "points to the object's parent node": a step
/// naming it goes "back up the tree one level" (page 103).
const PARENT: &str = "parent";

/// The node a `parent` step climbs to — `None` for the top level, the template or form object —
/// and how many steps the climb took: one for `parent`, two for a property and its `parent`.
struct Up<N>(Option<N>, usize);

/// One resolution over a [`Tree`]: chapter 3's grammar, bounded by [`MAX_VISITS`].
struct Resolution<'r, T> {
    tree: &'r T,
    /// Whether an index counts the Form DOM's instances, which a template node stands for only
    /// where [`Tree::single`] says so; `false` for `$template`, whose indexes count the template's
    /// own nodes.
    counts: bool,
    budget: Budget,
}

impl<T: Tree> Resolution<'_, T> {
    /// The node `steps` name from `start`, for the container `here`.
    fn run(
        &mut self,
        start: Start,
        here: T::Node,
        steps: &[Step<'_>],
    ) -> Result<T::Node, Unresolved> {
        // A `proto`'s members play no part in the form (page 225): a prototype reference reaches
        // them (`prototype::by_som`), a layout target does not.
        if steps.iter().any(|step| step.class && step.name == "proto") {
            return Err(Unresolved::Declined(Construct::Proto));
        }
        match start {
            Start::Scope => self.scope(here, steps),
            Start::Here => self.walk(Some(here), steps),
            Start::Top { .. } => self.walk(None, steps),
        }
    }

    /// A qualified expression's `steps` followed down from `at` (the top level for `None`), each
    /// a child of the last, an unstated index `[0]` (page 119).
    fn walk(&mut self, mut at: Option<T::Node>, steps: &[Step<'_>]) -> Result<T::Node, Unresolved> {
        let mut k = 0;
        while let Some(step) = steps.get(k) {
            k = k.saturating_add(1);
            let found = self.matching(at, step)?;
            if found.is_empty()
                // not a repair: `k` is at most `steps.len()`, so the steps from the one before it
                //   are a range of them.
                && let Some(Up(up, taken)) =
                    self.property(at, steps.get(k.saturating_sub(1)..).unwrap_or_default())?
            {
                at = up;
                k = k.saturating_add(taken).saturating_sub(1);
                continue;
            }
            let index = match step.index {
                Index::Unstated => 0,
                Index::At(index) => index,
                Index::Relative { .. } => {
                    return Err(Unresolved::Declined(Construct::RelativeIndex));
                }
            };
            at = Some(self.choose(&found, index)?);
        }
        // Only a `parent` step leaves `at` at the top level: the expression names the template or
        // form object.
        at.ok_or(Unresolved::Declined(Construct::Property))
    }

    /// An unqualified expression: page 114's search for the first step — the container's
    /// children, then the container and its siblings, then its parent and the parent's
    /// siblings, and so up to the top level, the first level that holds a match deciding — and
    /// each step's index inferred from the node at the same level of the container's own name
    /// (pages 115–119).
    fn scope(&mut self, here: T::Node, steps: &[Step<'_>]) -> Result<T::Node, Unresolved> {
        let Some(first) = steps.first() else {
            return Err(Unresolved::Nothing);
        };
        // Page 119: below the container "there is no way to infer an index".
        let below = self.matching(Some(here), first)?;
        if !below.is_empty() {
            return self.follow(below, steps, &[]);
        }
        // The container's own properties come next among its children (page 98), `parent`
        // among them (page 103), and no index is inferred below a climb (page 119).
        if let Some(Up(up, taken)) = self.property(Some(here), steps)? {
            // not a repair: `taken` counts steps of `steps`, so the steps after them are a range.
            return self.follow_from(up, steps.get(taken..).unwrap_or_default());
        }
        let mut level = here;
        loop {
            self.budget.spend()?;
            let parent = self.tree.parent(level);
            let found = self.matching(parent, first)?;
            if !found.is_empty() {
                let beside = self.levels(here, level)?;
                return self.follow(found, steps, &beside);
            }
            // A level's properties are among its children as its named nodes are (page 97).
            if let Some(Up(up, taken)) = self.property(parent, steps)? {
                // not a repair: `taken` counts steps of `steps`, so the steps after them are a
                //   range.
                return self.follow_from(up, steps.get(taken..).unwrap_or_default());
            }
            match parent {
                Some(parent) => level = parent,
                None => return Err(Unresolved::Nothing),
            }
        }
    }

    /// The nodes of the container's own full name from `level` down to `here`, the top first:
    /// what page 118 calls "the corresponding node on the way up the tree" of each step. A
    /// transparent node is no level of a name (page 94).
    fn levels(&mut self, here: T::Node, level: T::Node) -> Result<Vec<T::Node>, Unresolved> {
        let mut levels = Vec::new();
        let mut at = Some(here);
        while let Some(node) = at {
            self.budget.spend()?;
            if self.tree.name(node).is_some() {
                levels.push(node);
            }
            if node == level {
                break;
            }
            at = self.tree.parent(node);
        }
        levels.reverse();
        Ok(levels)
    }

    /// The steps followed from the first's matches `found`, the `k`th step's index inferred from
    /// `beside[k]` where it states none.
    fn follow(
        &mut self,
        mut found: Vec<T::Node>,
        steps: &[Step<'_>],
        beside: &[T::Node],
    ) -> Result<T::Node, Unresolved> {
        let mut at = None;
        for (k, step) in steps.iter().enumerate() {
            if k > 0 {
                found = self.matching(at, step)?;
                // not a repair: `k` indexes `steps`, so the steps from it are a range of them.
                let from = steps.get(k..).unwrap_or_default();
                if found.is_empty()
                    && let Some(Up(up, taken)) = self.property(at, from)?
                {
                    // not a repair: `taken` counts steps of `from`, so the rest are a range.
                    return self.follow_from(up, from.get(taken..).unwrap_or_default());
                }
            }
            let index = self.index(&found, step, beside.get(k).copied())?;
            at = Some(self.choose(&found, index)?);
        }
        at.ok_or(Unresolved::Nothing)
    }

    /// The steps of an unqualified expression that follow a `parent` step, from the node it
    /// climbed to (the top level for `None`). Page 119's inference lines a step up with the
    /// container's own name level by level, and a climb breaks that line, so an unstated index
    /// is `[0]` here and a relative one moves from `[0]`.
    fn follow_from(
        &mut self,
        mut at: Option<T::Node>,
        steps: &[Step<'_>],
    ) -> Result<T::Node, Unresolved> {
        let mut k = 0;
        while let Some(step) = steps.get(k) {
            let found = self.matching(at, step)?;
            // not a repair: `k` indexes `steps`, so the steps from it are a range of them.
            let from = steps.get(k..).unwrap_or_default();
            k = k.saturating_add(1);
            if found.is_empty()
                && let Some(Up(up, taken)) = self.property(at, from)?
            {
                at = up;
                k = k.saturating_add(taken).saturating_sub(1);
                continue;
            }
            let index = self.index(&found, step, None)?;
            at = Some(self.choose(&found, index)?);
        }
        at.ok_or(Unresolved::Declined(Construct::Property))
    }

    /// What a step that matches no node among `at`'s children names among its properties (pages
    /// 97–99): `parent`, the node above (page 103), as [`Up`]; a property chapter 17 gives `at`'s
    /// class, declined as [`Construct::Property`]; and otherwise nothing, `None`. A property is
    /// one node, so an index other than `[0]` on it names nothing (page 97: "it is never
    /// necessary to use array-subscripting when referring to attributes"). `xfa`, above the top
    /// level, is another DOM (page 91).
    ///
    /// `steps` starts at the step read, and the answer counts the steps it took. A property is an
    /// object, and page 103 gives every object but `xfa` a `parent`: a property step followed by
    /// `parent` is the node that holds the property, two steps taken (ADR 8294). Any other step
    /// after a property names one of its properties or values, no object to lay out to (page
    /// 360), and the property is declined as before.
    fn property(
        &mut self,
        at: Option<T::Node>,
        steps: &[Step<'_>],
    ) -> Result<Option<Up<T::Node>>, Unresolved> {
        let Some(step) = steps.first() else {
            return Ok(None);
        };
        self.budget.spend()?;
        let one = |step: &Step<'_>| matches!(step.index, Index::Unstated | Index::At(0));
        if step.name == PARENT {
            let node = at.ok_or(Unresolved::Declined(Construct::AnotherDom))?;
            return if one(step) {
                Ok(Some(Up(self.tree.parent(node), 1)))
            } else {
                Err(Unresolved::Nothing)
            };
        }
        match at {
            Some(node) if properties::is_property(self.tree.class(node), &step.name) => {
                if !one(step) {
                    return Err(Unresolved::Nothing);
                }
                match steps.get(1) {
                    Some(next) if next.name == PARENT && one(next) => Ok(Some(Up(Some(node), 2))),
                    _ => Err(Unresolved::Declined(Construct::Property)),
                }
            }
            _ => Ok(None),
        }
    }

    /// The index of `step` among its matches `found`, `level` the node at its level of the
    /// container's full name where it has one.
    fn index(
        &mut self,
        found: &[T::Node],
        step: &Step<'_>,
        level: Option<T::Node>,
    ) -> Result<usize, Unresolved> {
        let inferred = |this: &mut Self| level.map_or(Ok(0), |level| this.inferred(level, step));
        match step.index {
            Index::At(index) => Ok(index),
            // Page 116: "that single occurrence is always found" — one node that stands for one
            // instance, where the index counts instances.
            Index::Unstated
                if found.len() == 1
                    && (!self.counts || found.iter().all(|&node| self.tree.single(node))) =>
            {
                Ok(0)
            }
            Index::Unstated => inferred(self),
            Index::Relative { back, by } => {
                let unadorned = inferred(self)?;
                let index = if back {
                    unadorned.checked_sub(by)
                } else {
                    unadorned.checked_add(by)
                };
                index.ok_or(Unresolved::Nothing)
            }
        }
    }

    /// The index page 115 infers from `level`: its own among the nodes beside it of its own name,
    /// or of its own class for a step by class (page 120's Example 3.42) — "it makes no
    /// difference whether or not a particular node on the way up has the same name as the
    /// corresponding node on the way down" (page 119). Where an index counts instances, every
    /// node up to it must stand for one.
    fn inferred(&mut self, level: T::Node, step: &Step<'_>) -> Result<usize, Unresolved> {
        let tree = self.tree;
        let (beside, own) = if step.class {
            let own = Step {
                class: true,
                name: Cow::Borrowed(tree.class(level)),
                index: Index::Unstated,
            };
            (tree.parent(level), own)
        } else {
            let Some(name) = tree.name(level) else {
                return Ok(0);
            };
            let own = Step {
                class: false,
                name: Cow::Borrowed(name),
                index: Index::Unstated,
            };
            (self.visible_parent(level)?, own)
        };
        let beside = self.matching(beside, &own)?;
        let position = beside
            .iter()
            .position(|&node| node == level)
            .ok_or(Unresolved::Nothing)?;
        if self.counts
            && beside
                .get(..=position)
                .is_some_and(|before| !before.iter().all(|&node| tree.single(node)))
        {
            return Err(Unresolved::Declined(Construct::InferredIndex));
        }
        Ok(position)
    }

    /// The nearest node above `node` that has a name, among whose children (transparent ones
    /// looked through) `node`'s name is matched; `None` for the top level.
    fn visible_parent(&mut self, node: T::Node) -> Result<Option<T::Node>, Unresolved> {
        let mut at = self.tree.parent(node);
        while let Some(parent) = at {
            self.budget.spend()?;
            if self.tree.name(parent).is_some() {
                break;
            }
            at = self.tree.parent(parent);
        }
        Ok(at)
    }

    /// The node `found` holds at `index`; where the index counts instances, every node before it
    /// must stand for one.
    fn choose(&self, found: &[T::Node], index: usize) -> Result<T::Node, Unresolved> {
        if self.counts
            && found
                .get(..index.min(found.len()))
                .is_some_and(|before| !before.iter().all(|&node| self.tree.single(node)))
        {
            return Err(Unresolved::Declined(Construct::RepeatingInstances));
        }
        found.get(index).copied().ok_or(Unresolved::Nothing)
    }

    /// The nodes among `parent`'s children (the top level for `None`) that `step` matches, in
    /// document order: by `#class` the true children of that class, by name the named children
    /// with transparent ones looked through (pages 94–96).
    fn matching(
        &mut self,
        parent: Option<T::Node>,
        step: &Step<'_>,
    ) -> Result<Vec<T::Node>, Unresolved> {
        let children = self.tree.children(parent);
        let mut found = Vec::new();
        if step.class {
            for node in children {
                self.budget.spend()?;
                if self.tree.class(node) == step.name {
                    found.push(node);
                }
            }
            return Ok(found);
        }
        // An explicit stack, last child on top, so that a deep run of nameless subforms costs a
        // vector and not the call stack.
        let mut pending: Vec<T::Node> = children.into_iter().rev().collect();
        while let Some(node) = pending.pop() {
            self.budget.spend()?;
            match self.tree.name(node) {
                Some(own) => {
                    if own == step.name.as_ref() {
                        found.push(node);
                    }
                }
                None => pending.extend(self.tree.children(Some(node)).into_iter().rev()),
            }
        }
        Ok(found)
    }
}

impl Template {
    /// The node `expression` names, evaluated in the context of the container `here` — for a
    /// layout target, the container of the object being laid down (page 360) — by chapter 3's
    /// grammar: an unqualified expression's first step searched for by page 114's order and each
    /// step's unstated index inferred (pages 115–119) or moved by a relative index (page 120), `$`
    /// the container itself (page 109), `$form`, `$template` and their `xfa.` forms the top level
    /// (page 91), each later step a child; an index that cannot be inferred is `[0]` (page 119).
    ///
    /// The template answers for the Form DOM where an index counts nodes that each stand for one
    /// instance; [`FormDom::resolve_from`] answers over the instances themselves.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Nothing`] where the template holds no node it names, and
    /// [`Unresolved::Declined`] with the construction it uses that this resolver does not follow.
    pub fn resolve_from(&self, here: usize, expression: &str) -> Result<SomNode, Unresolved> {
        self.resolve_within(here, expression, &Cell::new(MAX_VISITS))
    }

    /// [`Self::resolve_from`] for a caller of many expressions, the nodes it visits taken out of
    /// `left`.
    ///
    /// # Errors
    ///
    /// [`Self::resolve_from`]'s, [`Construct::Bound`] once `left` is spent.
    pub fn resolve_within(
        &self,
        here: usize,
        expression: &str,
        left: &Cell<usize>,
    ) -> Result<SomNode, Unresolved> {
        let (start, steps) = parse(expression)?;
        let mut resolution = Resolution {
            tree: &InTemplate(self),
            counts: start != Start::Top { instances: false },
            budget: Budget::of(left),
        };
        let found = resolution.run(start, SomNode::Container(here), &steps);
        resolution.budget.spent(left);
        found
    }
}

/// A node a SOM expression names in the Form DOM ([`FormDom::resolve_from`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormSomNode {
    /// A node of the Form DOM, an index for [`FormDom::node`].
    Instance(usize),
    /// A `draw` of the Form DOM node `holder`'s container, by its index in [`Template::draw`]'s
    /// list.
    Draw {
        /// The Form DOM node it is placed in.
        holder: usize,
        /// Its index in [`Template::draw`]'s list.
        draw: usize,
    },
    /// A page area's `contentArea` in the Form DOM node `holder`, by its index in
    /// [`Template::content_area`]'s list.
    ContentArea {
        /// The Form DOM node of the page area.
        holder: usize,
        /// Its index in [`Template::content_area`]'s list.
        area: usize,
    },
    /// A node of the template, which an expression starting at `$template` names (page 91).
    Template(SomNode),
}

impl FormDom {
    /// The node `expression` names, evaluated in the context of the Form DOM node `here` by the
    /// grammar [`Template::resolve_from`] follows, each index counting the Form DOM's instances:
    /// `[n]` the `n`th of the same-named siblings (page 101), and an unqualified reference's
    /// unstated index that of the node at the same level of `here`'s own name (pages 115–119).
    /// An expression starting at `$template` is resolved in the template.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Nothing`] where nothing is named, and [`Unresolved::Declined`] with the
    /// construction used that this resolver does not follow.
    pub fn resolve_from(
        &self,
        template: &Template,
        here: usize,
        expression: &str,
    ) -> Result<FormSomNode, Unresolved> {
        self.resolve_within(template, here, expression, &Cell::new(MAX_VISITS))
    }

    /// [`Self::resolve_from`] for a caller of many expressions, the nodes it visits taken out of
    /// `left`.
    ///
    /// # Errors
    ///
    /// [`Self::resolve_from`]'s, [`Construct::Bound`] once `left` is spent.
    pub fn resolve_within(
        &self,
        template: &Template,
        here: usize,
        expression: &str,
        left: &Cell<usize>,
    ) -> Result<FormSomNode, Unresolved> {
        let (start, steps) = parse(expression)?;
        if start == (Start::Top { instances: false }) {
            let mut resolution = Resolution {
                tree: &InTemplate(template),
                counts: false,
                budget: Budget::of(left),
            };
            let node = resolution.run(start, SomNode::Container(0), &steps);
            resolution.budget.spent(left);
            return node.map(FormSomNode::Template);
        }
        if here >= self.nodes().len() {
            return Err(Unresolved::Nothing);
        }
        let mut resolution = Resolution {
            tree: &InForm {
                template,
                nodes: self.nodes(),
                roots: self.roots(),
            },
            counts: false,
            budget: Budget::of(left),
        };
        let found = resolution.run(start, FormSomNode::Instance(here), &steps);
        resolution.budget.spent(left);
        found
    }

    /// The template node the Form DOM node `node` is an instance of, or `node`'s own where it
    /// is one; `None` for an index this Form DOM did not hand out.
    #[must_use]
    pub fn template_node(&self, node: FormSomNode) -> Option<SomNode> {
        match node {
            FormSomNode::Instance(at) => {
                self.node(at).map(|node| SomNode::Container(node.template))
            }
            FormSomNode::Draw { draw, .. } => Some(SomNode::Draw(draw)),
            FormSomNode::ContentArea { area, .. } => Some(SomNode::ContentArea(area)),
            FormSomNode::Template(node) => Some(node),
        }
    }
}

impl Template {
    /// The container an XFAF form's PDF field name points at, as [`Names::resolve`] finds it for
    /// this one name; `None` where it names no container. A caller with many names asks
    /// [`Self::names`] once.
    #[must_use]
    pub fn resolve(&self, expression: &str) -> Option<usize> {
        // not a repair: a name that is no expression this resolver follows names no field
        //   (`None`); nothing is substituted for it.
        self.names().resolve(expression).ok()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{Construct, FormSomNode, SomNode, Template, Unresolved};
    use crate::merge::{FormDom, MergeOptions};
    use crate::xml::parse;

    fn template(text: &str) -> Template {
        let tree = parse(text.as_bytes()).expect("well formed");
        Template::read(&tree, 0)
    }

    /// The container at the path of names `path` from the top level, by [`Template::resolve`].
    fn at(t: &Template, path: &str) -> usize {
        t.resolve(path).expect(path)
    }

    /// Principle 3: the expressions a caller resolves together take their visits from one count,
    /// in the template and in the Form DOM alike, and none is followed once it is spent.
    #[test]
    fn a_callers_expressions_are_bounded_together() {
        let t = template(&format!(
            "<template><subform name=\"r\"><field name=\"f\"/>{}</subform></template>",
            "<field/>".repeat(1_000)
        ));
        let form = FormDom::merge(&t, None, &MergeOptions::default()).expect("merges");
        let bound = Unresolved::Declined(Construct::Bound);
        let f = at(&t, "r.f");
        let left = Cell::new(10_000);
        let answers: Vec<_> = (0..20)
            .map(|_| t.resolve_within(f, "absent", &left))
            .collect();
        assert_eq!(answers.first(), Some(&Err(Unresolved::Nothing)));
        assert_eq!(answers.last(), Some(&Err(bound)));
        assert_eq!(left.get(), 0);
        let left = Cell::new(10_000);
        let answers: Vec<_> = (0..20)
            .map(|_| form.resolve_within(&t, 1, "absent", &left))
            .collect();
        assert_eq!(answers.first(), Some(&Err(Unresolved::Nothing)));
        assert_eq!(answers.last(), Some(&Err(bound)));
    }

    /// Pages 112–113, Examples 3.33 and 3.35: an unqualified name is searched for among the
    /// container's children, then the container and its siblings, then up through its
    /// ancestors' siblings (page 114), so `Units` reaches Detail's field from inside
    /// `New_Subform`; Example 3.36: a descendant below the children is not searched, so with
    /// `Units` wrapped in `New_Subform` `Units` names nothing and `New_Subform.Units` the field.
    #[test]
    fn examples_3_35_and_3_36_page_114_s_search_order() {
        let t = template(
            "<template><subform name=\"Receipt\"><subform name=\"Detail\"><field \
             name=\"Units\"/><subform name=\"New_Subform\"><field name=\"Sub_Total\"/></subform>\
             </subform></subform></template>",
        );
        let sub_total = at(&t, "Receipt.Detail.New_Subform.Sub_Total");
        let units = at(&t, "Receipt.Detail.Units");
        assert_eq!(
            t.resolve_from(sub_total, "Units"),
            Ok(SomNode::Container(units))
        );
        let t = template(
            "<template><subform name=\"Receipt\"><subform name=\"Detail\"><subform \
             name=\"New_Subform\"><field name=\"Units\"/></subform><field name=\"Sub_Total\"/>\
             </subform></subform></template>",
        );
        let sub_total = at(&t, "Receipt.Detail.Sub_Total");
        let units = at(&t, "Receipt.Detail.New_Subform.Units");
        assert_eq!(t.resolve_from(sub_total, "Units"), Err(Unresolved::Nothing));
        assert_eq!(
            t.resolve_from(sub_total, "New_Subform.Units"),
            Ok(SomNode::Container(units))
        );
        // Page 114: a first term that matches and a later one that does not fail the expression;
        // the search does not go on upward.
        assert_eq!(
            t.resolve_from(sub_total, "Detail.Nothing"),
            Err(Unresolved::Nothing)
        );
    }

    /// Pages 94–96: a nameless page set and page area are transparent, so a content area is a
    /// sibling of the root subform's children; `#class` reaches a node by class among the true
    /// children, transparent or not, its index counting those of that class; `$` is the container (page 109) and
    /// `$template` the top level (page 91).
    #[test]
    fn content_areas_through_transparent_nodes_and_by_class() {
        let t = template(
            "<template><subform name=\"W\"><pageSet><pageArea><contentArea name=\"A\"/>\
             <contentArea name=\"B\"/></pageArea><pageArea name=\"P\"><contentArea \
             name=\"A\"/></pageArea></pageSet><subform name=\"E\"/></subform></template>",
        );
        let e = at(&t, "W.E");
        let p = at(&t, "W.#pageSet.P");
        let b = t.resolve_from(e, "B").expect("B");
        assert!(matches!(b, SomNode::ContentArea(_)));
        assert_eq!(t.resolve_from(e, "$template.W.#pageSet.#pageArea.B"), Ok(b));
        assert_eq!(t.resolve_from(e, "xfa.template.W.B"), Ok(b));
        assert_eq!(t.resolve_from(e, "P"), Ok(SomNode::Container(p)));
        assert_eq!(
            t.resolve_from(e, "#pageSet.#pageArea[1]").ok(),
            Some(SomNode::Container(p))
        );
        let second_a = t.resolve_from(e, "P.A").expect("P.A");
        assert_ne!(t.resolve_from(e, "A"), Ok(second_a));
        assert_eq!(t.resolve_from(e, "$"), Ok(SomNode::Container(e)));
        assert_eq!(t.resolve_from(e, "$form.W.E"), Ok(SomNode::Container(e)));
    }

    /// Pages 115–117, Example 3.39: in a spreadsheet-like static template an unqualified name
    /// with no index takes the index of the container's own name — `Total_Price[1]`'s `Units` is
    /// Units[1]. Where the container may repeat, only the Form DOM knows its index, and the
    /// expression is declined by name; an index counting instances past a repeating subform is
    /// too.
    #[test]
    fn an_inferred_index_and_one_only_the_form_dom_knows() {
        let t = template(
            "<template><subform name=\"Receipt\"><field name=\"Units\"/><field \
             name=\"Total_Price\"/><field name=\"Units\"/><field name=\"Total_Price\"/>\
             </subform></template>",
        );
        let total = at(&t, "Receipt.Total_Price[1]");
        let units = at(&t, "Receipt.Units[1]");
        assert_eq!(
            t.resolve_from(total, "Units"),
            Ok(SomNode::Container(units))
        );
        let t = template(
            "<template><subform name=\"R\"><subform name=\"Row\"><occur max=\"-1\"/>\
             <field name=\"X\"/></subform><subform name=\"Row\"/><field name=\"Y\"/>\
             </subform></template>",
        );
        let x = at(&t, "R.Row.X");
        assert_eq!(
            t.resolve_from(x, "Row"),
            Err(Unresolved::Declined(Construct::InferredIndex))
        );
        let y = at(&t, "R.Y");
        assert_eq!(
            t.resolve_from(y, "Row[1]"),
            Err(Unresolved::Declined(Construct::RepeatingInstances))
        );
        assert_eq!(
            t.resolve_from(y, "$template.R.Row[1]").ok(),
            t.resolve("R.Row[1]").map(SomNode::Container)
        );
    }

    /// Pages 116–119, Examples 3.40 and 3.41: a singly-occurring node is always found, and an
    /// unqualified reference's later steps borrow their indexes from the nodes at the same levels
    /// of the container's own name — `Distance.Distances.Cell` from `Times[1].Cell[2]` is
    /// `Distance.Distances[1].Cell[2]`, the names of the levels making no difference (page 119).
    #[test]
    fn examples_3_40_and_3_41_indexes_borrowed_level_by_level() {
        let cells = "<field name=\"Cell\"/>".repeat(3);
        let rows = |name: &str| format!("<subform name=\"{name}\">{cells}</subform>").repeat(2);
        let t = template(&format!(
            "<template><subform name=\"Trip\"><field name=\"Speed\"/><subform \
             name=\"Distance\">{}</subform><subform name=\"Time\">{}</subform></subform>\
             </template>",
            rows("Distances"),
            rows("Times")
        ));
        let here = at(&t, "Trip.Time.Times[1].Cell[2]");
        assert_eq!(
            t.resolve_from(here, "Distance.Distances.Cell"),
            Ok(SomNode::Container(at(
                &t,
                "Trip.Distance.Distances[1].Cell[2]"
            )))
        );
        assert_eq!(
            t.resolve_from(here, "Speed"),
            Ok(SomNode::Container(at(&t, "Trip.Speed")))
        );
        // Page 119: below the container no index can be inferred, and `[0]` is used.
        let time = at(&t, "Trip.Time");
        assert_eq!(
            t.resolve_from(time, "Times.Cell"),
            Ok(SomNode::Container(at(&t, "Trip.Time.Times[0].Cell[0]")))
        );
    }

    /// Page 120, Example 3.42: by class the index is copied from the corresponding level, whose
    /// node is the second subform of `A` — `B.#subform.Y` names the `Y` of `B`'s second subform;
    /// Example 3.43: `Item_No[-1]` is the `Item_No` before the container's own, and one before the
    /// first names nothing.
    #[test]
    fn examples_3_42_and_3_43_by_class_and_relative() {
        let t = template(
            "<template><subform name=\"root\"><subform name=\"A\"><subform/><subform \
             name=\"P\"><field name=\"X\"/></subform></subform><subform name=\"B\"><subform/>\
             <subform name=\"Q\"><field name=\"Y\"/></subform></subform></subform></template>",
        );
        let x = at(&t, "root.A.P.X");
        assert_eq!(
            t.resolve_from(x, "B.#subform.Y"),
            Ok(SomNode::Container(at(&t, "root.B.Q.Y")))
        );
        let t = template(
            "<template><subform name=\"Receipt\"><field name=\"Item_No\"/><field \
             name=\"Units\"/><field name=\"Item_No\"/><field name=\"Units\"/><field \
             name=\"Item_No\"/></subform></template>",
        );
        let second = at(&t, "Receipt.Item_No[1]");
        assert_eq!(
            t.resolve_from(second, "Item_No[-1]"),
            Ok(SomNode::Container(at(&t, "Receipt.Item_No[0]")))
        );
        assert_eq!(
            t.resolve_from(second, "Item_No[+1]"),
            Ok(SomNode::Container(at(&t, "Receipt.Item_No[2]")))
        );
        let first = at(&t, "Receipt.Item_No[0]");
        assert_eq!(
            t.resolve_from(first, "Item_No[-1]"),
            Err(Unresolved::Nothing)
        );
        // Relative to the unadorned reference, itself inferred: `Units[+1]` from the second
        // `Item_No` is the third `Units`, which does not exist.
        assert_eq!(
            t.resolve_from(second, "Units[+1]"),
            Err(Unresolved::Nothing)
        );
        assert_eq!(
            t.resolve_from(second, "Units[-1]"),
            Ok(SomNode::Container(at(&t, "Receipt.Units[0]")))
        );
    }

    /// Over the Form DOM an index counts instances (pages 101 and 115): with three instances of
    /// a repeating `Row` (page 339's `initial`), `Row[2]` is the third, which the template
    /// declines; an unqualified `Row` from inside the second instance is that instance, `Row[-1]`
    /// the first; a step into an instance reaches its draw; and `$template` names the template.
    #[test]
    fn indexes_count_the_form_dom_s_instances() {
        let t = template(
            "<template><subform name=\"R\"><subform name=\"Row\"><occur initial=\"3\" \
             max=\"-1\"/><field name=\"X\"/><draw name=\"D\"/></subform><subform \
             name=\"Col\"><occur initial=\"3\" max=\"-1\"/><field name=\"C\"/></subform>\
             <field name=\"Y\"/></subform></template>",
        );
        let form = FormDom::merge(&t, None, &MergeOptions::default()).expect("merges");
        let root = *form.roots().first().expect("a root");
        let instance = |path: &str| match form.resolve_from(&t, root, path) {
            Ok(FormSomNode::Instance(at)) => at,
            other => panic!("{path}: {other:?}"),
        };
        let y = instance("$form.R.Y");
        let t_y = at(&t, "R.Y");
        assert_eq!(
            t.resolve_from(t_y, "Row[2]"),
            Err(Unresolved::Declined(Construct::RepeatingInstances))
        );
        let third = form.resolve_from(&t, y, "Row[2]");
        assert_eq!(third, Ok(FormSomNode::Instance(instance("$form.R.Row[2]"))));
        let third = form.node(instance("$form.R.Row[2]")).expect("a node");
        assert_eq!((third.template, third.instance), (at(&t, "R.Row"), 2));
        assert_eq!(form.resolve_from(&t, y, "Row[3]"), Err(Unresolved::Nothing));

        let x = instance("$form.R.Row[1].X");
        let row = |k: usize| FormSomNode::Instance(instance(&format!("$form.R.Row[{k}]")));
        assert_eq!(form.resolve_from(&t, x, "Row"), Ok(row(1)));
        assert_eq!(form.resolve_from(&t, x, "Row[-1]"), Ok(row(0)));
        assert_eq!(
            form.resolve_from(&t, x, "Col.C"),
            Ok(FormSomNode::Instance(instance("$form.R.Col[1].C")))
        );
        assert_eq!(
            t.resolve_from(at(&t, "R.Row.X"), "Col.C"),
            Err(Unresolved::Declined(Construct::InferredIndex))
        );
        assert!(matches!(
            form.resolve_from(&t, x, "Row.D"),
            Ok(FormSomNode::Draw { holder, .. }) if FormSomNode::Instance(holder) == row(1)
        ));
        assert_eq!(
            form.resolve_from(&t, x, "$template.R.Row"),
            Ok(FormSomNode::Template(SomNode::Container(at(&t, "R.Row"))))
        );
    }

    /// What the resolver does not follow is declined by name, never guessed: another DOM's
    /// shortcut (page 91), `..` (page 103), `[*]` and predicates (pages 100–101), a relative
    /// index in a qualified expression (page 120), a call such as page 227's `som(...)`, a `proto`, and an expression past
    /// the bound on its length.
    /// Page 114, Example 3.37: `$.Total_Price` from Detail is Detail's own field, and "$.parent",
    /// "$.parent.parent" climb levels "all the way to the root" — the template object above the
    /// top-level subform, which no layout targets (page 360), and `xfa` above it another DOM.
    /// Unqualified, `parent` is the container's own property (page 103); an explicitly named
    /// child called `parent` wins (page 98); a property is one node, so `[1]` names nothing.
    #[test]
    fn example_3_37_and_page_103_parent_climbs() {
        let t = template(
            "<template><subform name=\"Receipt\"><subform name=\"Detail\"><field \
             name=\"Total_Price\"/><draw name=\"D\"/></subform><field name=\"Total_Price\"/>\
             <subform name=\"Odd\"><field name=\"parent\"/></subform></subform></template>",
        );
        let detail = at(&t, "Receipt.Detail");
        let field = |path: &str| Ok(SomNode::Container(at(&t, path)));
        assert_eq!(
            t.resolve_from(detail, "$.Total_Price"),
            field("Receipt.Detail.Total_Price")
        );
        for expression in [
            "$.parent.Total_Price",
            "parent.Total_Price",
            "$.D.parent.parent.Total_Price",
            "$template.Receipt.Detail.parent.Total_Price",
            "$.parent.parent.Receipt.Total_Price",
            "$.#parent.Total_Price",
        ] {
            assert_eq!(
                t.resolve_from(detail, expression),
                field("Receipt.Total_Price"),
                "{expression}"
            );
        }
        assert_eq!(
            t.resolve_from(detail, "$.parent.parent"),
            Err(Unresolved::Declined(Construct::Property))
        );
        assert_eq!(
            t.resolve_from(detail, "$.parent.parent.parent"),
            Err(Unresolved::Declined(Construct::AnotherDom))
        );
        assert_eq!(
            t.resolve_from(detail, "$.parent[1]"),
            Err(Unresolved::Nothing)
        );
        let odd = at(&t, "Receipt.Odd");
        assert_eq!(t.resolve_from(odd, "$.parent"), field("Receipt.Odd.parent"));
        assert_eq!(t.resolve_from(odd, "$.#parent"), field("Receipt"));
    }

    /// Page 103: `$data.Receipt.Detail[1].parent.Tax` "is equivalent to" `$data.Receipt.Tax`,
    /// and the facility "works in any DOM": over the Form DOM's instances, as unqualified.
    #[test]
    fn page_103_parent_over_the_form_dom() {
        let t = template(
            "<template><subform name=\"Receipt\"><subform name=\"Detail\"><occur \
             initial=\"2\" max=\"-1\"/><field name=\"Units\"/></subform><field \
             name=\"Tax\"/></subform></template>",
        );
        let form = FormDom::merge(&t, None, &MergeOptions::default()).expect("merges");
        let root = *form.roots().first().expect("a root");
        let instance = |path: &str| match form.resolve_from(&t, root, path) {
            Ok(FormSomNode::Instance(at)) => at,
            other => panic!("{path}: {other:?}"),
        };
        let tax = Ok(FormSomNode::Instance(instance("$form.Receipt.Tax")));
        let units = instance("$form.Receipt.Detail[1].Units");
        for expression in [
            "$form.Receipt.Detail[1].parent.Tax",
            "Detail[1].parent.Tax",
            "$.parent.parent.Tax",
        ] {
            assert_eq!(
                form.resolve_from(&t, units, expression),
                tax,
                "{expression}"
            );
        }
        assert_eq!(
            form.resolve_from(&t, units, "parent"),
            Ok(FormSomNode::Instance(instance("$form.Receipt.Detail[1]")))
        );
        assert_eq!(
            form.resolve_from(&t, units, "$.parent.parent.parent"),
            Err(Unresolved::Declined(Construct::Property))
        );
    }

    /// Pages 98–99, Examples 3.18 and 3.19: `$template.Detail.x` is the field named `x`, while
    /// `$template.Detail.#x` is the attribute, and `$template.Detail.#name` the property `name`
    /// beside a field named `name` — values, not objects to lay out to (page 360). A property the
    /// template does not state is one all the same (chapter 17's syntax summary), and a scripting
    /// property chapter 17 does not list is none the template holds.
    #[test]
    fn examples_3_18_and_3_19_properties_and_name_clashes() {
        let t = template(
            "<template><subform name=\"Detail\" x=\"7.76mm\" y=\"6.17mm\"><field \
             name=\"x\"/><field name=\"y\"/><field name=\"name\"/></subform></template>",
        );
        let detail = at(&t, "Detail");
        let x = at(&t, "Detail.x");
        assert_eq!(
            t.resolve_from(detail, "$template.Detail.x"),
            Ok(SomNode::Container(x))
        );
        assert_eq!(
            t.resolve_from(detail, "$template.Detail.name"),
            Ok(SomNode::Container(at(&t, "Detail.name")))
        );
        for expression in [
            "$template.Detail.#x",
            "$template.Detail.#name",
            "$.w",
            "$.border",
            "$.occur.max",
            "occur",
            "#x",
        ] {
            assert_eq!(
                t.resolve_from(detail, expression),
                Err(Unresolved::Declined(Construct::Property)),
                "{expression}"
            );
        }
        // From the field `x`, page 114 reaches `occur` at Detail's level, among its properties.
        assert_eq!(
            t.resolve_from(x, "occur"),
            Err(Unresolved::Declined(Construct::Property))
        );
        assert_eq!(
            t.resolve_from(detail, "$.rawValue"),
            Err(Unresolved::Nothing)
        );
        // Page 103: a property is an object, and its `parent` the node that holds it.
        for (expression, node) in [
            ("$.border.parent", detail),
            ("$.occur.#parent", detail),
            ("occur.parent", detail),
            ("$template.Detail.#x.parent", detail),
            ("$.occur.parent.x", x),
        ] {
            assert_eq!(
                t.resolve_from(detail, expression).ok(),
                Some(SomNode::Container(node)),
                "{expression}"
            );
        }
        // Anything else under a property is one of its properties or values, and a property
        // is one node (page 97).
        for (expression, failure) in [
            ("$.border.edge", Unresolved::Declined(Construct::Property)),
            // The template object, above the top-level subform (page 103).
            (
                "$.border.parent.parent",
                Unresolved::Declined(Construct::Property),
            ),
            (
                "$.occur.parent[1]",
                Unresolved::Declined(Construct::Property),
            ),
            ("$.occur[1].parent", Unresolved::Nothing),
        ] {
            assert_eq!(
                t.resolve_from(detail, expression),
                Err(failure),
                "{expression}"
            );
        }
        assert_eq!(
            t.resolve_from(detail, "$.border[1]"),
            Err(Unresolved::Nothing)
        );
    }

    #[test]
    fn what_is_not_followed_is_declined_by_name() {
        let t =
            template("<template><subform name=\"R\"><subform name=\"S\"/></subform></template>");
        let s = at(&t, "R.S");
        for (expression, construct) in [
            ("$data.R", Construct::AnotherDom),
            ("!R", Construct::AnotherDom),
            ("xfa.datasets.data", Construct::AnotherDom),
            ("R..S", Construct::Descendants),
            ("S[*]", Construct::Several),
            ("R.[S==1]", Construct::Several),
            ("$template.R.S[-1]", Construct::RelativeIndex),
            ("$.S[+1]", Construct::RelativeIndex),
            ("som(#pageArea)", Construct::NotSom),
            ("S T", Construct::NotSom),
            ("R.#proto.S", Construct::Proto),
        ] {
            assert_eq!(
                t.resolve_from(s, expression),
                Err(Unresolved::Declined(construct)),
                "{expression}"
            );
        }
        let long = "S.".repeat(super::MAX_STEPS) + "S";
        assert_eq!(
            t.resolve_from(s, &long),
            Err(Unresolved::Declined(Construct::Bound))
        );
    }
}
