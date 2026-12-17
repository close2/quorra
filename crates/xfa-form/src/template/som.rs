//! XFA 3.3's Scripting Object Model (chapter 3, pages 86–121) as far as the template answers it:
//! which container, draw or content area a SOM expression names.
//!
//! Three callers ask. An XFAF form's PDF field name is a SOM expression from the root (pages
//! 72–73, [`Template::resolve`]); a script's unqualified name is searched for by page 114's order
//! ([`Template::unqualified`]); and a layout target — a break's `target` (page 360), an overflow's
//! `target` (pages 366 and 791) and a leader or trailer (page 322) — names a page area, a content
//! area or a subform, "evaluated in the context of the object that is currently being laid down"
//! (page 360), which [`Template::resolve_from`] answers.
//!
//! **The tree.** A name is matched among a node's children in document order: its containers, its
//! `draw`s and a page area's `contentArea`s (the members the template keeps). A nameless node is
//! transparent, its children taken as its parent's (page 94), and an `area` always is (page 95);
//! `#class` matches a node of that class among the true children, transparent or not (page 96).
//! The template answers for the Form DOM wherever the two have the same shape: the page set, its
//! page areas and their content areas are copied once, and a subform whose `occur` is exactly one
//! has one instance. Where an index would count instances of a container that may repeat, the
//! Form DOM alone could answer, and the expression is declined by name.
//!
//! **The bound.** A template is untrusted (principle 3): an expression longer than
//! [`MAX_EXPRESSION`] bytes or of more than [`MAX_STEPS`] steps is declined, and so is a search
//! that visits more than [`MAX_VISITS`] nodes; a transparent subtree is walked with an explicit
//! stack, never the call stack.

use super::{Class, Member, Template};

/// The longest expression [`Template::resolve_from`] reads, in bytes.
pub const MAX_EXPRESSION: usize = 1024;

/// The most steps (names between `.`) [`Template::resolve_from`] follows.
pub const MAX_STEPS: usize = 64;

/// The most nodes one resolution visits, transparent subtrees and the levels of page 114's
/// search together.
pub const MAX_VISITS: usize = 1 << 18;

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
    /// `[+n]` or `[-n]`, an index relative to the container's own instance (page 120).
    RelativeIndex,
    /// An unqualified name matching several nodes, with no index stated, at a level whose index
    /// page 115 infers from instances of a container that may repeat.
    InferredIndex,
    /// An index counting instances of a container that may repeat, which only the Form DOM holds.
    RepeatingInstances,
    /// Text that is no expression of the grammar — a call such as `som(...)`, a space, a quote.
    NotSom,
    /// A step into a `proto`, whose members are reached by an XML ID alone here.
    Proto,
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
                concat!($head, "a relative index (page 120)", $tail)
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
enum Start {
    /// Unqualified: page 114's search from the container.
    Scope,
    /// `$`: the container itself (page 109), its steps counting Form DOM instances.
    Here,
    /// `$form` or `xfa.form` (`instances`, counting the Form DOM's), or `$template` or
    /// `xfa.template`: the top level.
    Top { instances: bool },
}

/// One step: a name or a `#class`, with the index it states.
#[derive(Debug, Clone, Copy)]
struct Step<'e> {
    class: bool,
    name: &'e str,
    index: Option<usize>,
}

/// The visits left to one resolution.
struct Budget(usize);

impl Budget {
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
fn parse(expression: &str) -> Result<(Start, Vec<Step<'_>>), Unresolved> {
    let declined = |construct| Err(Unresolved::Declined(construct));
    let expression = expression.trim();
    if expression.len() > MAX_EXPRESSION {
        return declined(Construct::Bound);
    }
    if expression.contains("..") {
        return declined(Construct::Descendants);
    }
    if expression.contains("[*]") || expression.contains(".[") || expression.contains(".(") {
        return declined(Construct::Several);
    }
    if expression.contains(['(', ')', ' ', '"', '\'', '\t', '\n', '\r', ',', ';']) {
        return declined(Construct::NotSom);
    }
    let mut terms: Vec<&str> = expression.split('.').collect();
    if terms.len() > MAX_STEPS {
        return declined(Construct::Bound);
    }
    if terms.iter().any(|term| term.is_empty()) {
        return declined(Construct::NotSom);
    }
    let (start, skip) = match (terms.first().copied(), terms.get(1).copied()) {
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
    let steps = terms.into_iter().map(step).collect::<Result<Vec<_>, _>>()?;
    if steps.is_empty() && start != Start::Here {
        return Err(Unresolved::Nothing);
    }
    Ok((start, steps))
}

/// One term read into a [`Step`].
fn step(term: &str) -> Result<Step<'_>, Unresolved> {
    let (name, index) = match term.split_once('[') {
        Some((name, rest)) => {
            let inside = rest
                .strip_suffix(']')
                .ok_or(Unresolved::Declined(Construct::NotSom))?
                .trim();
            if inside.starts_with(['+', '-']) {
                return Err(Unresolved::Declined(Construct::RelativeIndex));
            }
            let index = inside
                .parse()
                .map_err(|_| Unresolved::Declined(Construct::NotSom))?;
            (name, Some(index))
        }
        None => (term, None),
    };
    if name.is_empty() || name.contains([']', '[']) {
        return Err(Unresolved::Declined(Construct::NotSom));
    }
    let (class, name) = match name.strip_prefix('#') {
        Some(class) => (true, class),
        None => (false, name),
    };
    if class && name == "proto" {
        return Err(Unresolved::Declined(Construct::Proto));
    }
    Ok(Step { class, name, index })
}

impl Template {
    /// The node `expression` names, evaluated in the context of the container `here` — for a
    /// layout target, the container of the object being laid down (page 360) — by chapter 3's
    /// grammar: an unqualified expression's first step searched for by page 114's order, `$` the
    /// container itself (page 109), `$form`, `$template` and their `xfa.` forms the top level
    /// (page 91), each later step a child; a step without an index takes `[0]` (page 119).
    ///
    /// # Errors
    ///
    /// [`Unresolved::Nothing`] where the template holds no node it names, and
    /// [`Unresolved::Declined`] with the construction it uses that this resolver does not follow.
    pub fn resolve_from(&self, here: usize, expression: &str) -> Result<SomNode, Unresolved> {
        let (start, steps) = parse(expression)?;
        let mut budget = Budget(MAX_VISITS);
        match start {
            Start::Scope => {
                let Some((first, rest)) = steps.split_first() else {
                    return Err(Unresolved::Nothing);
                };
                let at = self.scope_match(here, *first, &mut budget)?;
                self.walk(Some(at), rest, true, &mut budget)
            }
            Start::Here => self.walk(Some(SomNode::Container(here)), &steps, true, &mut budget),
            Start::Top { instances } => self.walk(None, &steps, instances, &mut budget),
        }
    }

    /// `steps` followed down from `at` (the top level for `None`), each a child of the last.
    fn walk(
        &self,
        mut at: Option<SomNode>,
        steps: &[Step<'_>],
        instances: bool,
        budget: &mut Budget,
    ) -> Result<SomNode, Unresolved> {
        for &step in steps {
            let found = self.matching(at, step, budget)?;
            at = Some(self.choose(&found, step.index, instances)?);
        }
        at.ok_or(Unresolved::Nothing)
    }

    /// Page 114's search for the first step: the container's children, then the container and
    /// its siblings, then its parent and the parent's siblings, and so up to the top level; the
    /// first level that holds a match decides.
    fn scope_match(
        &self,
        here: usize,
        step: Step<'_>,
        budget: &mut Budget,
    ) -> Result<SomNode, Unresolved> {
        // Below the container an index that is not stated is [0] (page 119).
        let below = self.matching(Some(SomNode::Container(here)), step, budget)?;
        if !below.is_empty() {
            return self.choose(&below, step.index, true);
        }
        let mut level = here;
        loop {
            budget.spend()?;
            let parent = self.get(level).and_then(|container| container.parent);
            let found = self.matching(parent.map(SomNode::Container), step, budget)?;
            if !found.is_empty() {
                let index = match step.index {
                    Some(index) => Some(index),
                    None if found.len() == 1 => None,
                    // Pages 115–116: the index is the one of the node at this level among its
                    // own name's siblings, which the template knows only where none may repeat.
                    None => Some(self.inferred_index(level)?),
                };
                return self.choose(&found, index, true);
            }
            match parent {
                Some(parent) => level = parent,
                None => return Err(Unresolved::Nothing),
            }
        }
    }

    /// The index page 115 infers at the level of the container `level`: its own among the nodes
    /// of its name beside it, where neither it nor one before it may repeat.
    fn inferred_index(&self, level: usize) -> Result<usize, Unresolved> {
        let Some(name) = self.get(level).and_then(|c| c.name.as_deref()) else {
            return Ok(0);
        };
        let parent = self.get(level).and_then(|container| container.parent);
        let mut budget = Budget(MAX_VISITS);
        let step = Step {
            class: false,
            name,
            index: None,
        };
        let beside = self.matching(parent.map(SomNode::Container), step, &mut budget)?;
        let own = beside
            .iter()
            .position(|&node| node == SomNode::Container(level))
            .ok_or(Unresolved::Nothing)?;
        let fixed = beside
            .get(..=own)
            .is_some_and(|before| before.iter().all(|&node| self.single(node)));
        if fixed {
            Ok(own)
        } else {
            Err(Unresolved::Declined(Construct::InferredIndex))
        }
    }

    /// The node `found` holds at `index` (`[0]` where none is stated); where the index counts the
    /// Form DOM's `instances`, every node before it must have exactly one.
    fn choose(
        &self,
        found: &[SomNode],
        index: Option<usize>,
        instances: bool,
    ) -> Result<SomNode, Unresolved> {
        // not a repair: page 119, "when an index is needed but none is supplied and there is no
        //   way to infer an index,[0] is used".
        let index = index.unwrap_or(0);
        if instances
            && found
                .get(..index.min(found.len()))
                .is_some_and(|before| !before.iter().all(|&node| self.single(node)))
        {
            return Err(Unresolved::Declined(Construct::RepeatingInstances));
        }
        found.get(index).copied().ok_or(Unresolved::Nothing)
    }

    /// Whether the Form DOM holds exactly one instance of `node` wherever it holds its parent: a
    /// subform or subform set whose `occur` is exactly one, or any other node, which the merge
    /// copies once (pages 171 and 339).
    fn single(&self, node: SomNode) -> bool {
        let SomNode::Container(at) = node else {
            return true;
        };
        self.get(at).is_none_or(|container| {
            !matches!(container.class, Class::Subform | Class::SubformSet)
                || (container.occur.min == 1 && container.occur.max == Some(1))
        })
    }

    /// The nodes among `parent`'s children (the top level for `None`) that `step` matches, in
    /// document order: by `#class` the true children of that class, by name the named children
    /// with transparent ones looked through (pages 94–96).
    fn matching(
        &self,
        parent: Option<SomNode>,
        step: Step<'_>,
        budget: &mut Budget,
    ) -> Result<Vec<SomNode>, Unresolved> {
        let children = self.som_children(parent);
        let mut found = Vec::new();
        if step.class {
            for node in children {
                budget.spend()?;
                if self.class_of(node) == step.name {
                    found.push(node);
                }
            }
            return Ok(found);
        }
        // An explicit stack, last child on top, so that a deep run of nameless subforms costs a
        // vector and not the call stack.
        let mut pending: Vec<SomNode> = children.into_iter().rev().collect();
        while let Some(node) = pending.pop() {
            budget.spend()?;
            match self.som_name(node) {
                Some(own) => {
                    if own == step.name {
                        found.push(node);
                    }
                }
                None => pending.extend(self.som_children(Some(node)).into_iter().rev()),
            }
        }
        Ok(found)
    }

    /// The children of `parent` in document order; the top level's containers for `None`.
    fn som_children(&self, parent: Option<SomNode>) -> Vec<SomNode> {
        match parent {
            None => self.roots.iter().copied().map(SomNode::Container).collect(),
            Some(SomNode::Container(at)) => self.get(at).map_or_else(Vec::new, |container| {
                container
                    .members
                    .iter()
                    .map(|member| match *member {
                        Member::Container(at) => SomNode::Container(at),
                        Member::Draw(at) => SomNode::Draw(at),
                        Member::ContentArea(at) => SomNode::ContentArea(at),
                    })
                    .collect()
            }),
            Some(SomNode::Draw(_) | SomNode::ContentArea(_)) => Vec::new(),
        }
    }

    /// The name a SOM expression sees `node` by: `None` for a transparent one, nameless or an
    /// `area` (pages 94–95).
    fn som_name(&self, node: SomNode) -> Option<&str> {
        match node {
            SomNode::Container(at) => self
                .get(at)
                .filter(|container| container.class != Class::Area)
                .and_then(|container| container.name.as_deref()),
            SomNode::Draw(at) => self.draw(at).and_then(|draw| draw.name.as_deref()),
            SomNode::ContentArea(at) => self.content_area(at).and_then(|area| area.name.as_deref()),
        }
    }

    /// The class `#class` names `node` by (page 96).
    fn class_of(&self, node: SomNode) -> &'static str {
        match node {
            SomNode::Container(at) => self.get(at).map_or("", |container| container.class.name()),
            SomNode::Draw(_) => "draw",
            SomNode::ContentArea(_) => "contentArea",
        }
    }
}

impl Template {
    /// The container an XFAF form's PDF field name points at (chapter 2, *Field Names*).
    ///
    /// The name is a SOM expression from the top level: steps separated by `.`, each a name or a
    /// `#class`, each with an optional `[index]`, counted from 0. Page 72 writes the expression
    /// with a leading `form`; the hybrids of the corpora write it without, starting at the root
    /// subform, so a leading `form` that does not itself resolve is skipped. `None` where it
    /// names no container.
    #[must_use]
    pub fn resolve(&self, expression: &str) -> Option<usize> {
        let from_top = |expression: &str| {
            // not a repair: a name that is no expression this resolver follows names no field
            //   (`None`); nothing is substituted for it.
            let steps = expression
                .split('.')
                .map(step)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            let mut budget = Budget(MAX_VISITS);
            match self.walk(None, &steps, false, &mut budget) {
                Ok(SomNode::Container(at)) => Some(at),
                _ => None,
            }
        };
        from_top(expression).or_else(|| expression.strip_prefix("form.").and_then(from_top))
    }

    /// The containers among `siblings` named `name`, nameless ones and areas looked through,
    /// because page 94 makes them invisible to the normal syntax and page 95 areas always.
    fn som_named(&self, siblings: &[usize], name: &str, out: &mut Vec<usize>) {
        for &sibling in siblings {
            let Some(container) = self.get(sibling) else {
                continue;
            };
            match container.name.as_deref() {
                Some(own) if container.class != Class::Area => {
                    if own == name {
                        out.push(sibling);
                    }
                }
                _ => self.som_named(&container.children, name, out),
            }
        }
    }

    /// The containers named `name` among `parent`'s own, nameless ones and areas looked through
    /// (pages 94 and 95); a `None` parent is the template's top level.
    #[must_use]
    pub fn named_within(&self, parent: Option<usize>, name: &str) -> Vec<usize> {
        let mut found = Vec::new();
        match parent {
            Some(at) => {
                if let Some(container) = self.get(at) {
                    self.som_named(&container.children, name, &mut found);
                }
            }
            None => self.som_named(&self.roots, name, &mut found),
        }
        found
    }

    /// The containers an unqualified SOM name reaches from the script container `here`, by page
    /// 114's order: the container's children; the container and its siblings; its parent and the
    /// parent's siblings; and so up to the root, the first level that holds a match deciding.
    #[must_use]
    pub fn unqualified(&self, here: usize, name: &str) -> Vec<usize> {
        let below = self.named_within(Some(here), name);
        if !below.is_empty() {
            return below;
        }
        let mut level = Some(here);
        while let Some(at) = level {
            let parent = self.get(at).and_then(|container| container.parent);
            let found = self.named_within(parent, name);
            if !found.is_empty() {
                return found;
            }
            level = parent;
        }
        Vec::new()
    }

    /// The index of the container at `at` among the containers of its own name beside it, which
    /// page 115 infers for a reference that states none; 0 for a nameless one.
    #[must_use]
    pub fn own_index(&self, at: usize) -> usize {
        let Some(container) = self.get(at) else {
            return 0;
        };
        let Some(name) = container.name.as_deref() else {
            return 0;
        };
        // not a repair: the position of a node among this reader's own sibling list, not a value
        // the file states.
        self.named_within(container.parent, name)
            .iter()
            .position(|&sibling| sibling == at)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{Construct, SomNode, Template, Unresolved};
    use crate::xml::parse;

    fn template(text: &str) -> Template {
        let tree = parse(text.as_bytes()).expect("well formed");
        Template::read(&tree, 0)
    }

    /// The container at the path of names `path` from the top level, by [`Template::resolve`].
    fn at(t: &Template, path: &str) -> usize {
        t.resolve(path).expect(path)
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

    /// What the resolver does not follow is declined by name, never guessed: another DOM's
    /// shortcut (page 91), `..` (page 103), `[*]` and predicates (pages 100–101), a relative
    /// index (page 120), a call such as page 227's `som(...)`, a `proto`, and an expression past
    /// the bound on its length.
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
            ("S[-1]", Construct::RelativeIndex),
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
