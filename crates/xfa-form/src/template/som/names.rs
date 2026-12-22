//! Names looked up many times over one template: every field of a form by its PDF name, and every
//! path its scripts ask for.
//!
//! What a node holds under each name is listed once, the first time a step asks it, so a form of
//! `n` fields beside one another is resolved in the order of `n` and not of its square. The bound
//! is on the whole of the looking up rather than on each name (principle 3): [`MAX_LISTED`] nodes
//! listed and answers given, past which every question is declined by name.

use std::collections::HashMap;
use std::sync::Arc;

use super::{Construct, Index, SomNode, Step, Unresolved};
use super::{class_in, name_in, node_of, step, terms};
use crate::template::{Class, Template};

/// The most nodes one [`Names`] lists and answers with, over everything it is asked.
pub const MAX_LISTED: usize = 1 << 23;

/// The nodes one step matches among a node's children, in document order.
#[derive(Debug, Clone, Default)]
struct Listed {
    nodes: Arc<[SomNode]>,
    /// The containers among them, which are what a script's path names.
    containers: Arc<[usize]>,
    /// Whether each of them, and each transparent node they are seen through, stands for exactly
    /// one instance, so that an index among them counts instances as well as nodes.
    once: bool,
}

/// What a node holds, by each name and by each class.
#[derive(Debug, Clone, Default)]
struct Held<'t> {
    names: HashMap<&'t str, Listed>,
    classes: HashMap<&'static str, Listed>,
    /// The index of each named container among the containers of its own name.
    indexes: HashMap<usize, usize>,
}

/// A container a PDF field name reaches, and what each step of the name was counted among.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The container's index in the template.
    pub at: usize,
    /// Whether every index of the name counts nodes that each stand for one instance (page 115);
    /// where one does not, the name's instance may be one the template does not hold.
    pub once: bool,
    /// For each step, the class of the node it chose and how many nodes it matched. Two readings
    /// of one form in which a name leaves the same trail count the same nodes under it.
    pub trail: Vec<(&'static str, usize)>,
}

/// The containers of a template by their names ([`Template::names`]).
#[derive(Debug, Clone)]
pub struct Names<'t> {
    template: &'t Template,
    held: HashMap<Option<usize>, Held<'t>>,
    /// What is left of [`MAX_LISTED`].
    left: usize,
}

impl Template {
    /// The lookup of this template's containers by name, for a caller that asks for many.
    #[must_use]
    pub fn names(&self) -> Names<'_> {
        Names {
            template: self,
            held: HashMap::new(),
            left: MAX_LISTED,
        }
    }
}

impl<'t> Names<'t> {
    /// The same lookup with room for `left` nodes.
    #[must_use]
    pub fn bounded(mut self, left: usize) -> Self {
        self.left = left;
        self
    }

    /// Charges `nodes` to this lookup's bound: what a caller gives out of an answer it holds
    /// shared.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Declined`] once the bound is spent.
    pub fn spend(&mut self, nodes: usize) -> Result<(), Unresolved> {
        let left = self.left.checked_sub(nodes);
        // Spent whole, so that every later question is declined too and the answer does not rest
        // on which was asked first.
        // not a repair: a budget passed is a budget spent, and the question is declined.
        self.left = left.unwrap_or(0);
        left.map(|_| ())
            .ok_or(Unresolved::Declined(Construct::Bound))
    }

    /// The container an XFAF form's PDF field name points at (chapter 2, *Field Names*).
    ///
    /// The name is a SOM expression from the top level: steps separated by `.`, each a name or a
    /// `#class`, each with an optional `[index]`, counted from 0. Page 72 writes the expression
    /// with a leading `form`; the hybrids of the corpora write it without, starting at the root
    /// subform, so a leading `form` that does not itself resolve is skipped.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Nothing`] where it names no container, and [`Unresolved::Declined`] for a
    /// name that is no such expression and once this lookup's bound is spent.
    pub fn resolve(&mut self, name: &str) -> Result<usize, Unresolved> {
        self.locate(name).map(|located| located.at)
    }

    /// [`Self::resolve`] with what the name was counted among.
    ///
    /// # Errors
    ///
    /// [`Self::resolve`]'s.
    pub fn locate(&mut self, name: &str) -> Result<Located, Unresolved> {
        match self.field_at(name) {
            Err(Unresolved::Nothing) => match name.strip_prefix("form.") {
                Some(rest) => self.field_at(rest),
                None => Err(Unresolved::Nothing),
            },
            answer => answer,
        }
    }

    fn field_at(&mut self, name: &str) -> Result<Located, Unresolved> {
        // A field's name has a step for each level it lies at, as many as the document nests, so it
        // is held to no length of its own: each step is charged as it is looked up.
        let terms = terms(name).map_err(|_| Unresolved::Declined(Construct::NotSom))?;
        let mut at = None;
        let mut once = true;
        let mut trail = Vec::with_capacity(terms.len());
        for term in terms {
            let step = step(&term)?;
            let index = match step.index {
                Index::Unstated => 0,
                Index::At(index) => index,
                Index::Relative { .. } => {
                    return Err(Unresolved::Declined(Construct::RelativeIndex));
                }
            };
            let listed = match at {
                // A draw and a content area hold nothing.
                Some(SomNode::Draw(_) | SomNode::ContentArea(_)) => {
                    return Err(Unresolved::Nothing);
                }
                Some(SomNode::Container(holder)) => self.listed(Some(holder), &step)?,
                None => self.listed(None, &step)?,
            };
            let chosen = *listed.nodes.get(index).ok_or(Unresolved::Nothing)?;
            once &= listed.once;
            trail.push((class_in(self.template, chosen), listed.nodes.len()));
            at = Some(chosen);
        }
        match at {
            Some(SomNode::Container(at)) => Ok(Located { at, once, trail }),
            _ => Err(Unresolved::Nothing),
        }
    }

    /// The containers named `name` among `holder`'s own, nameless ones and areas looked through
    /// (pages 94 and 95); a `None` holder is the template's top level.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Declined`] once this lookup's bound is spent.
    pub fn named(&mut self, holder: Option<usize>, name: &str) -> Result<Arc<[usize]>, Unresolved> {
        let held = self.under(holder)?;
        Ok(held
            .and_then(|held| held.names.get(name))
            .map_or_default(|listed| Arc::clone(&listed.containers)))
    }

    /// The containers an unqualified SOM name reaches from the script container `here`, by page
    /// 114's order — the container's children; the container and its siblings; its parent and the
    /// parent's siblings; and so up to the root, the first level that holds a match deciding —
    /// and the nodes of the container's own full name from that level down to it, which lend the
    /// steps of the reference their indexes (pages 117–118). A name found below the container has
    /// none beside it, and page 119 takes `[0]` there.
    ///
    /// The levels are those of the names: what a nameless container holds is among its parent's
    /// children (page 95), so a search passes it by.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Declined`] once this lookup's bound is spent.
    pub fn scope(
        &mut self,
        here: usize,
        name: &str,
    ) -> Result<(Arc<[usize]>, Vec<usize>), Unresolved> {
        let below = self.named(Some(here), name)?;
        if !below.is_empty() {
            return Ok((below, Vec::new()));
        }
        let mut beside = Vec::new();
        let mut level = here;
        loop {
            if name_in(self.template, SomNode::Container(level)).is_some() {
                beside.push(level);
            }
            let parent = self.visible_parent(level)?;
            let found = self.named(parent, name)?;
            if !found.is_empty() {
                beside.reverse();
                return Ok((found, beside));
            }
            match parent {
                Some(parent) => level = parent,
                None => return Ok((found, Vec::new())),
            }
        }
    }

    /// The index of the container `at` among the containers of its own name beside it, which page
    /// 115 infers for a reference that states none; 0 for one that has no name.
    ///
    /// # Errors
    ///
    /// [`Unresolved::Declined`] once this lookup's bound is spent.
    pub fn own_index(&mut self, at: usize) -> Result<usize, Unresolved> {
        let parent = self.visible_parent(at)?;
        let held = self.under(parent)?;
        // not a repair: a container with no name is no level of one, and page 119 takes `[0]`
        //   where there is no index to infer.
        Ok(held
            .and_then(|held| held.indexes.get(&at).copied())
            .unwrap_or(0))
    }

    /// The nearest container above `at` that has a name, among whose children `at` is seen (page
    /// 95); `None` for the top level.
    fn visible_parent(&mut self, at: usize) -> Result<Option<usize>, Unresolved> {
        let template = self.template;
        let mut above = template.get(at).and_then(|container| container.parent);
        while let Some(parent) = above {
            self.spend(1)?;
            if name_in(template, SomNode::Container(parent)).is_some() {
                break;
            }
            above = template.get(parent).and_then(|container| container.parent);
        }
        Ok(above)
    }

    /// What `holder` holds, listed where it was not before; the top level for `None`.
    fn under(&mut self, holder: Option<usize>) -> Result<Option<&Held<'t>>, Unresolved> {
        self.spend(1)?;
        if !self.held.contains_key(&holder) {
            let held = self.held(holder)?;
            self.held.insert(holder, held);
        }
        Ok(self.held.get(&holder))
    }

    /// The nodes `step` matches among `holder`'s children, the top level's for `None`.
    fn listed(&mut self, holder: Option<usize>, step: &Step<'_>) -> Result<Listed, Unresolved> {
        let held = self.under(holder)?;
        let listed = held.and_then(|held| {
            if step.class {
                held.classes.get(step.name.as_ref())
            } else {
                held.names.get(step.name.as_ref())
            }
        });
        // not a repair: a step that matches nothing answers with no node.
        Ok(listed.cloned().unwrap_or_default())
    }

    /// What `holder` holds: by `#class` its true children, by name the named ones with transparent
    /// ones looked through (pages 94–96).
    fn held(&mut self, holder: Option<usize>) -> Result<Held<'t>, Unresolved> {
        let template = self.template;
        let children = |holder: Option<usize>| -> Vec<SomNode> {
            match holder {
                None => template
                    .roots()
                    .iter()
                    .map(|&at| SomNode::Container(at))
                    .collect(),
                Some(at) => template.get(at).map_or_else(Vec::new, |container| {
                    container
                        .members
                        .iter()
                        .map(|&member| node_of(member))
                        .collect()
                }),
            }
        };
        let mut names: HashMap<&'t str, (Vec<SomNode>, bool)> = HashMap::new();
        let mut classes: HashMap<&'static str, (Vec<SomNode>, bool)> = HashMap::new();
        let direct = children(holder);
        self.spend(direct.len())?;
        for &node in &direct {
            let (nodes, once) = classes
                .entry(class_in(template, node))
                .or_insert_with(|| (Vec::new(), true));
            nodes.push(node);
            *once &= single(template, node);
        }
        // An explicit stack, last child on top, so that a deep run of nameless subforms costs a
        // vector and not the call stack.
        let mut pending: Vec<(SomNode, bool)> =
            direct.into_iter().rev().map(|node| (node, true)).collect();
        while let Some((child, above)) = pending.pop() {
            let alone = above && single(template, child);
            if let Some(name) = name_in(template, child) {
                let (list, once) = names.entry(name).or_insert_with(|| (Vec::new(), true));
                list.push(child);
                *once &= alone;
            } else if let SomNode::Container(at) = child {
                let within = children(Some(at));
                self.spend(within.len())?;
                pending.extend(within.into_iter().rev().map(|node| (node, alone)));
            }
        }
        let listed = |(nodes, once): (Vec<SomNode>, bool)| Listed {
            containers: nodes
                .iter()
                .filter_map(|&node| match node {
                    SomNode::Container(at) => Some(at),
                    SomNode::Draw(_) | SomNode::ContentArea(_) => None,
                })
                .collect(),
            nodes: nodes.into(),
            once,
        };
        let names: HashMap<&'t str, Listed> = names
            .into_iter()
            .map(|(name, found)| (name, listed(found)))
            .collect();
        let indexes = names
            .values()
            .flat_map(|listed| listed.containers.iter().enumerate())
            .map(|(index, &at)| (at, index))
            .collect();
        Ok(Held {
            names,
            classes: classes
                .into_iter()
                .map(|(class, found)| (class, listed(found)))
                .collect(),
            indexes,
        })
    }
}

/// Whether the form holds exactly one instance of `node` wherever it holds its parent: a subform
/// whose `occur` is exactly one, or any node the merge copies once (pages 171 and 339).
pub(super) fn single(template: &Template, node: SomNode) -> bool {
    let SomNode::Container(at) = node else {
        return true;
    };
    template.get(at).is_none_or(|container| {
        !matches!(container.class, Class::Subform | Class::SubformSet)
            || (container.occur.min == 1 && container.occur.max == Some(1))
    })
}
