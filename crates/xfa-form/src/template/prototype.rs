//! XFA 3.3's prototypes (chapter 6, *Prototypes*, pages 225–232): an element of the template that
//! takes its attributes, its content and its children from another element of the same type.
//!
//! Page 225 resolves every prototype reference while the Template DOM loads, before anything
//! reads it, and no later change reaches it. This module is that step: it answers the template
//! packet's tree with each reference followed, so that every reader after it — the containers,
//! their box model and font, `occur`, the field's default value — sees the element the template
//! means without knowing that prototypes exist.
//!
//! What is followed, each rule with its page:
//!
//! - **the reference** — `usehref` where it is non-empty, else `use` (page 226: one prototype an
//!   element, `usehref` preferred); a `use` of `#` and an XML ID or of a SOM expression, a
//!   `usehref` of `#` and an ID or `#som(expression)` with no URI before it or `.` (page 227: no URI
//!   is the referencing document, and `.` is how versions before 2.6 wrote it), resolved among the
//!   template packet's elements to exactly one element of the referencing element's own type (page
//!   226), an expression by chapter 3's grammar ([`by_som`], ADR 8461);
//! - **what is inherited** (page 229) — every attribute of the prototype but `id`, `name`, `use`
//!   and `usehref` that the referencing element does not state itself, the prototype's data
//!   content where the referencing element holds none (page 230: empty content does not override),
//!   and every child the referencing element does not override;
//! - **overriding children** (pages 230–231) — children are matched by type and then by ordinal
//!   within that type, and a matched pair is resolved again, the prototype's child the prototype of
//!   the referencing element's child (Example 6.11); a `traverse` is matched by its `operation`
//!   as well, which page 232 makes its name (Example 6.13);
//! - **chains** — a prototype may itself use one, and its descendants may (page 228), so a
//!   prototype is resolved before anything inherits from it.
//!
//! **What is not followed is said, never guessed.** A URI names an external document this reader
//! does not fetch; an ID or expression that names no element, more than one, or one of another
//! type is no successful reference (page 226), and so is an expression whose construction
//! [`by_som`] declines, a `proto` passed through where nothing is named as written (ADR 8693); a
//! loop (page 229, Example 6.8, which leaves it to the form's creator) and a chain past
//! [`MAX_CHAIN`] stop where they are found. Each is an [`Unfollowed`] for the template's reader to answer, and the
//! element keeps what it states itself.
//!
//! **Two choices where the chapter states nothing.** An element whose own reference is not
//! followed still inherits from the prototype its parent's prototype supplies by the matching of
//! page 230, where there is one: that is the prototype it would have had with no reference of its
//! own. And the children of a resolved element are its own, in their order, followed by those it
//! inherits, in the prototype's order: Example 6.13's resolved Template DOM lists the referencing
//! element's `traverse` before the prototype's, and the prototype's `field` after both.
//!
//! An element made by inheritance is a copy appended past the packet's own elements, so that every
//! element the packet holds keeps its index — a writer that splices the packet's text at a
//! container's element ([`super::Container::element`]) still finds it — and a copy carries the
//! byte ranges of the element it was copied from.

mod by_som;

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use crate::xml::{Element, Name, Tree};
use by_som::{Context, Packet};

/// The longest chain of prototypes resolved one inside another.
///
/// XFA 3.3 states no limit; Example 6.5's chain is two long. Each step of a chain is a nested
/// resolution, so this bounds the call depth a hostile template can ask for, and is not a reading
/// (principle 3).
pub(crate) const MAX_CHAIN: usize = 64;

/// The most elements inheritance may copy into one template.
///
/// XFA 3.3 states no limit. Each copy is an element a later reader walks, and a template's
/// prototypes can multiply one another, so this bounds what a few references can make; it is the
/// merge's own node bound ([`crate::merge::MAX_FORM_NODES`]), which a form made of so many
/// containers would pass anyway (principle 3).
pub(crate) const MAX_COPIED: usize = crate::merge::MAX_FORM_NODES;

/// The most bytes inheritance may add to one template: the text, the attributes and the markup
/// elements take from their prototypes, and what an element made by copying is itself.
///
/// XFA 3.3 states no limit. [`MAX_COPIED`] bounds how many elements are made and not what each
/// holds: one text of a megabyte that every element of a packet names is a terabyte asked for by
/// a few kilobytes of references. Four times the largest packet read holds every copy a template
/// that is one makes of ordinary elements, and is memory a machine has (principle 3, ADR 9614).
pub(crate) const MAX_INHERITED_BYTES: usize = 4 * crate::packet::MAX_PACKET_BYTES;

/// The most elements and bytes of white space looked at to make prototypes ready.
///
/// XFA 3.3 states no limit. A prototype is walked once where it resolves; one that every child of
/// its own names is a loop (page 229), found by a walk that does not finish, and is walked again
/// for each of them. A form's prototypes are walked once or twice, so that sixty-four times the
/// largest packet's elements is past any form's (principle 3, ADR 9891).
pub(crate) const MAX_WALKED: usize = 64 * crate::xml::MAX_ELEMENTS;

/// A prototype reference the template's reading did not follow, and why (pages 226–229).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfollowed {
    /// The referencing element's type: its element name.
    pub element: String,
    /// The reference as it is written.
    pub reference: String,
    /// Why it was not followed, with its page.
    pub reason: &'static str,
    /// Whether the reference names this document and no element of its template packet, read
    /// as written and with every `proto` passed through: the template states nothing the
    /// element could inherit, so page 229's application defaults are what the form specifies
    /// (ADR 8462).
    pub names_nothing: bool,
}

/// The reason a reference into this document that names no element is not followed.
const NAMES_NOTHING: &str = "the reference names no element of the template packet (pages 114 and \
                             226)";

/// The template packet with its prototypes resolved, and what was not followed.
pub(crate) struct Resolved<'t> {
    /// The packet's tree, the tree itself where nothing refers to a prototype.
    pub(crate) tree: Cow<'t, Tree>,
    /// The references not followed.
    pub(crate) unfollowed: Vec<Unfollowed>,
    /// Whether a reference that was not followed is a container's or an `occur`'s: what page 333's
    /// test of a dynamic template reads might then be the prototype's, unread.
    pub(crate) unfollowed_shape: bool,
    /// Whether any reference was followed.
    pub(crate) followed: bool,
}

/// The element names whose unfollowed reference may hide what page 333 reads: the containers and
/// `occur`.
const SHAPING: [&str; 8] = [
    "subform",
    "subformSet",
    "field",
    "exclGroup",
    "area",
    "pageSet",
    "pageArea",
    "occur",
];

/// Resolves the prototype references of the template packet under `root`.
pub(crate) fn resolve(tree: &Tree, root: usize) -> Resolved<'_> {
    let subtree = subtree(tree, root);
    let referring = subtree.iter().any(|&at| {
        tree.get(at)
            .is_some_and(|element| reference(element).is_some())
    });
    if !referring {
        return Resolved {
            tree: Cow::Borrowed(tree),
            unfollowed: Vec::new(),
            unfollowed_shape: false,
            followed: false,
        };
    }
    let mut ids: HashMap<&str, Option<usize>> = HashMap::new();
    for &at in &subtree {
        if let Some(id) = tree
            .get(at)
            .and_then(|element| element.attribute("id"))
            .filter(|id| !id.is_empty())
        {
            ids.entry(id)
                .and_modify(|found| *found = None)
                .or_insert(Some(at));
        }
    }
    let original = tree.elements.len();
    let mut run = Run {
        ids,
        packet: Packet::new(tree, root),
        out: tree.clone(),
        state: vec![State::Fresh; original],
        subtree_done: vec![false; original],
        implicit: HashMap::new(),
        unfollowed: Vec::new(),
        unfollowed_shape: false,
        followed: false,
        copied: 0,
        inherited: 0,
        exhausted: None,
        walked: 0,
        depth: 0,
    };
    // The template outside its `proto` elements: what a `proto` holds plays no part in the form
    // except where it is referenced (page 225), so it is resolved only on demand.
    if let Err(stop) = run.walk(root) {
        // The walk from the root meets an element being resolved only inside a nested walk,
        // which answers its own loop; this records the impossible case rather than drop it.
        run.unfollowed.push(Unfollowed {
            element: "template".to_owned(),
            reference: String::new(),
            reason: stop.reason(),
            names_nothing: false,
        });
    }
    Resolved {
        tree: Cow::Owned(run.out),
        unfollowed: run.unfollowed,
        unfollowed_shape: run.unfollowed_shape,
        followed: run.followed,
    }
}

/// The elements of the subtree under `root`, `root` first, in document order.
fn subtree(tree: &Tree, root: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(at) = pending.pop() {
        let Some(element) = tree.get(at) else {
            continue;
        };
        out.push(at);
        pending.extend(element.children.iter().rev());
    }
    out
}

/// The reference an element makes, where it makes one: `usehref` where it is non-empty, else
/// `use` (page 226).
fn reference(element: &Element) -> Option<(&'static str, &str)> {
    let stated = |name: &'static str| {
        element
            .attribute(name)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| (name, value))
    };
    stated("usehref").or_else(|| stated("use"))
}

/// Where an element stands in the resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Not yet resolved.
    Fresh,
    /// Being resolved: its prototype is being looked for, so meeting it again is a loop.
    Busy,
    /// Resolved: its attributes, content and child list are final.
    Done,
}

/// Why a prototype could not be made ready.
#[derive(Debug, Clone, Copy)]
enum Stop {
    Loop,
    Deep,
    Copies,
    Bytes,
    Walked,
}

impl Stop {
    fn reason(self) -> &'static str {
        match self {
            Self::Loop => {
                "the prototype refers back to the element, a loop page 229 leaves to the form's \
                 creator to avoid"
            }
            Self::Deep => "the chain of prototypes is longer than this reader follows",
            Self::Copies => "inheriting it would copy more elements than this reader makes",
            Self::Bytes => {
                "inheriting it would add more bytes to the template than this reader holds"
            }
            Self::Walked => {
                "the template's prototypes ask for more looks at its elements than this reader takes"
            }
        }
    }
}

struct Run<'t> {
    /// Each XML ID of the template packet, `None` where more than one element states it.
    ids: HashMap<&'t str, Option<usize>>,
    /// The packet as written, which a SOM expression is resolved over (ADR 8461).
    packet: Packet<'t>,
    /// The tree being resolved: the packet's elements at their own indices, copies after them.
    out: Tree,
    /// Each of the packet's own elements' state.
    state: Vec<State>,
    /// Whether each of the packet's own elements' whole subtree is resolved.
    subtree_done: Vec<bool>,
    /// The prototype a parent's prototype supplies an element by page 230's matching.
    implicit: HashMap<usize, usize>,
    unfollowed: Vec<Unfollowed>,
    unfollowed_shape: bool,
    followed: bool,
    /// How many elements inheritance has copied.
    copied: usize,
    /// How many bytes inheritance has added.
    inherited: usize,
    /// The bound a copy did not fit, once one did not: nothing is inherited from there on, so
    /// that a prototype past the bound is measured once and not once for each element naming it.
    exhausted: Option<Stop>,
    /// What of [`MAX_WALKED`] is spent.
    walked: usize,
    /// How many resolutions are nested inside one another.
    depth: usize,
}

impl Run<'_> {
    /// Resolves every element of the packet's own subtree under `top`, parents before their
    /// children, past every `proto`; `Err` where it meets an element being resolved, which is a
    /// loop through `top`, or where the walks have met [`MAX_WALKED`]. The template's own walk
    /// goes to each element once and counts toward nothing.
    fn walk(&mut self, top: usize) -> Result<(), Stop> {
        let mut pending = vec![top];
        while let Some(at) = pending.pop() {
            // not a repair: an index past the packet's own elements is a copy, made of a
            //   resolved element, so there is nothing of it to resolve.
            if self.subtree_done.get(at).copied().unwrap_or(true) {
                continue;
            }
            match self.state.get(at) {
                Some(State::Busy) => return Err(Stop::Loop),
                Some(State::Fresh) => self.element(at),
                _ => {}
            }
            // The packet's own children: copies are made of resolved elements and need nothing.
            let own: Vec<usize> = self
                .out
                .get(at)
                .map_or_default(|element| element.children.clone());
            if self.depth > 0 {
                self.look(own.len().saturating_add(1))?;
            }
            pending.extend(
                own.into_iter()
                    .rev()
                    .filter(|&child| child < self.state.len() && !self.is_proto(child)),
            );
        }
        if let Some(done) = self.subtree_done.get_mut(top) {
            *done = true;
        }
        Ok(())
    }

    /// Counts `more` elements or bytes looked at.
    fn look(&mut self, more: usize) -> Result<(), Stop> {
        self.walked = self.walked.saturating_add(more);
        if self.walked > MAX_WALKED {
            return Err(Stop::Walked);
        }
        Ok(())
    }

    fn is_proto(&self, at: usize) -> bool {
        self.out
            .get(at)
            .is_some_and(|element| element.local == "proto")
    }

    /// Resolves the packet's own element `at`: its prototype found and made ready, then inherited.
    fn element(&mut self, at: usize) {
        let Some(state) = self.state.get_mut(at) else {
            return;
        };
        *state = State::Busy;
        let explicit = self.explicit(at);
        let prototype = explicit.or_else(|| self.implicit.get(&at).copied());
        if let Some(prototype) = prototype {
            self.inherit(at, prototype);
        }
        if let Some(state) = self.state.get_mut(at) {
            *state = State::Done;
        }
    }

    /// The prototype `at`'s own reference names, made ready to inherit from; `None` where it makes
    /// none or it is not followed, which is recorded.
    fn explicit(&mut self, at: usize) -> Option<usize> {
        let element = self.out.get(at)?;
        let (attribute, written) = reference(element)?;
        let local = element.local.clone();
        let written = written.to_owned();
        let found = self.find(at, attribute, &written).and_then(|prototype| {
            let same_type = self
                .out
                .get(prototype)
                .is_some_and(|candidate| candidate.local == local);
            if !same_type {
                return Err(
                    "the reference names an element of another type, which page 226 refuses",
                );
            }
            self.ready(prototype)
                .map(|()| prototype)
                .map_err(Stop::reason)
        });
        match found {
            Ok(prototype) => {
                self.followed = true;
                Some(prototype)
            }
            Err(reason) => {
                self.unfollowed_shape |= SHAPING.contains(&local.as_str());
                self.unfollowed.push(Unfollowed {
                    element: local.to_string(),
                    reference: written,
                    names_nothing: reason == NAMES_NOTHING,
                    reason,
                });
                None
            }
        }
    }

    /// The element the reference `written` in `attribute` of the element `at` names: by its XML ID
    /// or by a SOM expression, in this document (pages 226–227).
    fn find(&self, at: usize, attribute: &str, written: &str) -> Result<usize, &'static str> {
        let id = if attribute == "usehref" {
            let external = "the usehref names an external document (page 227), which this reader \
                            does not fetch";
            let Some((uri, fragment)) = written.split_once('#') else {
                return Err(external);
            };
            // Page 227: "When a URI is not supplied the prototype is in the referencing
            // document", and versions before 2.6 wrote that document as `.`.
            if !matches!(uri.trim(), "" | ".") {
                return Err(external);
            }
            if let Some(expression) = fragment.strip_prefix("som(") {
                let expression = expression
                    .strip_suffix(')')
                    .ok_or("the usehref's som( is not closed, which page 227 does not write")?;
                return self
                    .packet
                    .resolve(Context::Xfa, expression)
                    // not a repair: `None` is the resolver's answer that the expression names
                    //   no element, which this reason states (pages 114 and 226).
                    .map_err(|why| why.unwrap_or(NAMES_NOTHING));
            }
            fragment
        } else {
            let Some(id) = written.strip_prefix('#') else {
                return self
                    .packet
                    .resolve(Context::Using(at), written)
                    // not a repair: `None` is the resolver's answer that the expression names
                    //   no element, which this reason states (pages 114 and 226).
                    .map_err(|why| why.unwrap_or(NAMES_NOTHING));
            };
            id
        };
        match self.ids.get(id) {
            Some(Some(at)) => Ok(*at),
            Some(None) => Err("the ID names more than one element, where page 226 asks for one"),
            None => Err(NAMES_NOTHING),
        }
    }

    /// Makes the prototype `at` ready to inherit from: its whole subtree resolved.
    fn ready(&mut self, at: usize) -> Result<(), Stop> {
        // not a repair: an index past the packet's own elements is a copy, made of a
        //   resolved element, so there is nothing of it to resolve.
        if self.subtree_done.get(at).copied().unwrap_or(true) {
            return Ok(());
        }
        if self.state.get(at) == Some(&State::Busy) {
            return Err(Stop::Loop);
        }
        if self.depth >= MAX_CHAIN {
            return Err(Stop::Deep);
        }
        self.depth = self.depth.saturating_add(1);
        let walked = self.walk(at);
        self.depth = self.depth.saturating_sub(1);
        walked
    }

    /// Page 229's inheritance: `at` takes from the ready `prototype` what it does not state. Past
    /// a bound it takes no more, which is recorded.
    fn inherit(&mut self, at: usize, prototype: usize) {
        let taken = match self.exhausted {
            Some(stop) => Err(stop),
            None => self
                .take_content(at, prototype)
                .and_then(|()| self.take_children(at, prototype)),
        };
        if let Err(stop) = taken {
            self.exhausted = Some(stop);
            let element = self
                .out
                .get(at)
                .map_or_else(String::new, |element| element.local.to_string());
            self.unfollowed_shape |= SHAPING.contains(&element.as_str());
            self.unfollowed.push(Unfollowed {
                element,
                reference: String::new(),
                reason: stop.reason(),
                names_nothing: false,
            });
        }
    }

    /// The attributes of `prototype` that `at` does not state, and its content where `at` holds
    /// none (pages 229–230).
    fn take_content(&mut self, at: usize, prototype: usize) -> Result<(), Stop> {
        // White space is not taken and so not counted below, and is gone through to see that.
        let gone_through = self
            .out
            .get(prototype)
            .map(|source| &source.text)
            .filter(|text| text.starts_with(char::is_whitespace))
            .map_or(0, String::len);
        self.look(gone_through)?;
        let (Some(source), Some(element)) = (self.out.get(prototype), self.out.get(at)) else {
            return Ok(());
        };
        let attributes: Vec<_> = source
            .attributes
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "id" | "name" | "use" | "usehref"))
            .filter(|(name, _)| element.attribute(name).is_none())
            .collect();
        // Page 230: content overrides, and empty content does not. An `exData`'s content is its
        // markup where it holds elements.
        let empty = element.text.trim().is_empty() && !self.out.markup.contains_key(&at);
        let text = Some(&source.text).filter(|text| empty && !text.trim().is_empty());
        let markup = self
            .out
            .markup
            .get(&prototype)
            .filter(|_| empty && element.local == "exData");
        let bytes = attributes
            .iter()
            .map(|(_, value)| attribute_bytes(value))
            .chain(text.map(String::len))
            .chain(markup.map(Range::len))
            .fold(0, usize::saturating_add);
        self.inherited = within(self.inherited, bytes)?;
        let attributes: Vec<_> = attributes.into_iter().cloned().collect();
        let (text, markup) = (text.cloned(), markup.cloned());
        if let Some(element) = self.out.elements.get_mut(at) {
            element.attributes.extend(attributes);
            if let Some(text) = text {
                element.text = text;
            }
        }
        if let Some(markup) = markup {
            self.out.markup.insert(at, markup);
        }
        Ok(())
    }

    /// The children of `prototype` that `at` does not override (pages 230–231), copied after its
    /// own.
    fn take_children(&mut self, at: usize, prototype: usize) -> Result<(), Stop> {
        let children = |at: usize| {
            self.out
                .get(at)
                .map_or_default(|element| element.children.clone())
        };
        let mut children_of_both = (children(at), children(prototype));
        let own_keys: HashMap<_, _> = self.keys(&children_of_both.0).into_iter().collect();
        let mut taken = Ok(());
        for (key, prototype_child) in self.keys(&children_of_both.1) {
            if let Some(&own_child) = own_keys.get(&key) {
                self.implicit.insert(own_child, prototype_child);
                continue;
            }
            match self.copy(prototype_child) {
                Ok(copy) => children_of_both.0.push(copy),
                Err(stop) => {
                    taken = Err(stop);
                    break;
                }
            }
        }
        if let Some(element) = self.out.elements.get_mut(at) {
            element.children = children_of_both.0;
        }
        taken
    }

    /// Page 230's key of each of `children`: its type, its `operation` for a `traverse` (page
    /// 232), and its ordinal among its siblings of that key.
    fn keys(&self, children: &[usize]) -> Vec<((String, String, usize), usize)> {
        let mut seen: HashMap<(String, String), usize> = HashMap::new();
        children
            .iter()
            .filter_map(|&child| {
                let element = self.out.get(child)?;
                let operation = if element.local == "traverse" {
                    // not a repair: page 232 names a `traverse` by its `operation`; one stating
                    //   none is keyed by the empty name, matched only with another stating none.
                    element.attribute("operation").unwrap_or("").to_owned()
                } else {
                    String::new()
                };
                let kind = (element.local.to_string(), operation);
                let ordinal = seen.entry(kind.clone()).or_insert(0);
                let key = (kind.0, kind.1, *ordinal);
                *ordinal = ordinal.saturating_add(1);
                Some((key, child))
            })
            .collect()
    }

    /// Copies the resolved subtree under `at` past the tree's elements; the copy's root.
    fn copy(&mut self, at: usize) -> Result<usize, Stop> {
        let sources = subtree(&self.out, at);
        let copied = self.copied.saturating_add(sources.len());
        if copied > MAX_COPIED {
            return Err(Stop::Copies);
        }
        let bytes = sources
            .iter()
            .map(|&source| self.element_bytes(source))
            .fold(0, usize::saturating_add);
        self.inherited = within(self.inherited, bytes)?;
        self.copied = copied;
        let root = self.out.elements.len();
        // Each element is pushed with its source's children; a second pass points them at the
        // copies, which are pushed in the same order the first pass visits them.
        let mut map: HashMap<usize, usize> = HashMap::new();
        for source in sources {
            let Some(element) = self.out.get(source).cloned() else {
                continue;
            };
            let copy = self.out.elements.len();
            map.insert(source, copy);
            if let Some(markup) = self.out.markup.get(&source).cloned() {
                self.out.markup.insert(copy, markup);
            }
            self.out.elements.push(element);
        }
        for copy in self.out.elements.get_mut(root..).into_iter().flatten() {
            for child in &mut copy.children {
                // Every child of a copied element was copied in the same pass.
                if let Some(&copied) = map.get(child) {
                    *child = copied;
                }
            }
        }
        Ok(root)
    }

    /// What a copy of the element at `at` adds, its children apart: its own size, its strings,
    /// and the markup of an `exData`, which a copy shares and each reader of one takes whole.
    fn element_bytes(&self, at: usize) -> usize {
        let Some(element) = self.out.get(at) else {
            return 0;
        };
        let pairs = |pairs: &[(String, String)]| {
            pairs
                .iter()
                .map(|(name, value)| attribute_bytes(value).saturating_add(name.len()))
                .fold(0, usize::saturating_add)
        };
        element
            .attributes
            .iter()
            .map(|(_, value)| attribute_bytes(value))
            .chain([
                size_of::<Element>(),
                element.text.len(),
                pairs(&element.declarations),
                pairs(&element.instructions),
                element.children.len().saturating_mul(size_of::<usize>()),
                self.out.markup.get(&at).map_or(0, Range::len),
            ])
            .fold(0, usize::saturating_add)
    }
}

/// What an attribute of `value` holds besides its name, which every element shares.
fn attribute_bytes(value: &str) -> usize {
    size_of::<(Name, String)>().saturating_add(value.len())
}

/// `held` with `added` more, where that is within [`MAX_INHERITED_BYTES`].
fn within(held: usize, added: usize) -> Result<usize, Stop> {
    let held = held.saturating_add(added);
    if held > MAX_INHERITED_BYTES {
        return Err(Stop::Bytes);
    }
    Ok(held)
}

#[cfg(test)]
mod tests {
    //! Each expected template is XFA 3.3's own: a worked example of chapter 6 or a rule's
    //! sentence applied to the smallest template that exercises it, each under its page.

    use std::fmt::Write as _;

    use super::{MAX_CHAIN, resolve};
    use crate::xml::{Tree, parse};

    fn resolved(text: &str) -> (Tree, Vec<super::Unfollowed>) {
        let tree = parse(text.as_bytes()).expect("well formed");
        let out = resolve(&tree, 0);
        (out.tree.into_owned(), out.unfollowed)
    }

    /// The first element named `local` with this `name`.
    fn named<'a>(tree: &'a Tree, local: &str, name: &str) -> &'a crate::xml::Element {
        tree.elements
            .iter()
            .find(|element| element.local == local && element.attribute("name") == Some(name))
            .unwrap_or_else(|| panic!("{local} {name}"))
    }

    fn child<'a>(tree: &'a Tree, parent: &crate::xml::Element, local: &str) -> Vec<&'a str> {
        parent
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .filter(|element| element.local == local)
            .map(|element| element.text.as_str())
            .collect()
    }

    /// Pages 230–231, Example 6.11: the field inherits the prototype's `value` whole, keeps its own
    /// `border`, and its `font` inherits the prototype's `font`'s bold weight and red fill while
    /// keeping its own typeface and size; the prototype's `id` is not inherited (page 229).
    #[test]
    fn example_6_11_children_are_matched_by_type() {
        let (tree, unfollowed) = resolved(
            "<template><subform name=\"r\"><proto><field id=\"DEFAULT-FIELD\"><font \
             typeface=\"Helvetica\" size=\"10pt\" weight=\"bold\"><fill><color value=\"255,0,0\"/>\
             </fill></font><value><text>xxx</text></value></field></proto><field \
             use=\"#DEFAULT-FIELD\" name=\"num\" x=\"1in\" y=\"1in\" w=\"1in\" h=\"14pt\"><border>\
             <edge thickness=\"1pt\"/></border><font typeface=\"Times\" size=\"12pt\"/></field>\
             </subform></template>",
        );
        assert_eq!(unfollowed, []);
        let field = named(&tree, "field", "num");
        assert_eq!(field.attribute("id"), None);
        let font = field
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .find(|element| element.local == "font")
            .expect("a font");
        assert_eq!(font.attribute("typeface"), Some("Times"));
        assert_eq!(font.attribute("size"), Some("12pt"));
        assert_eq!(font.attribute("weight"), Some("bold"));
        let fill = font
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .find(|element| element.local == "fill");
        assert!(
            fill.is_some(),
            "the font inherits the prototype font's fill"
        );
        assert_eq!(child(&tree, field, "border").len(), 1);
        let value = field
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .find(|element| element.local == "value")
            .expect("the value is inherited");
        assert_eq!(child(&tree, value, "text"), ["xxx"]);
    }

    /// Page 230, Example 6.10: content overrides the prototype's; Example 6.12 (pages 231–232):
    /// repeated children are matched by ordinal, so the first `edge` is overridden and the second
    /// inherited.
    #[test]
    fn content_and_ordinals_override() {
        let (tree, _) = resolved(
            "<template><subform name=\"r\"><proto><text id=\"TEXT\">default TEXT</text>\
             <border id=\"B\"><edge thickness=\"2pt\"/><edge thickness=\"1pt\"/></border></proto>\
             <field name=\"f\"><border use=\"#B\"><edge thickness=\"3pt\"/></border><value>\
             <text use=\"#TEXT\">Overriding text</text></value></field><field name=\"g\"><value>\
             <text use=\"#TEXT\"/></value></field></subform></template>",
        );
        let text = |name: &str| {
            let field = named(&tree, "field", name);
            let value = field
                .children
                .iter()
                .filter_map(|&at| tree.get(at))
                .find(|element| element.local == "value")
                .expect("a value");
            child(&tree, value, "text")[0].to_owned()
        };
        assert_eq!(text("f"), "Overriding text");
        assert_eq!(text("g"), "default TEXT");
        let field = named(&tree, "field", "f");
        let border = field
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .find(|element| element.local == "border")
            .expect("a border");
        let edges: Vec<_> = border
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .map(|edge| edge.attribute("thickness"))
            .collect();
        assert_eq!(edges, [Some("3pt"), Some("1pt")]);
    }

    /// Page 228, Example 6.5 written with `#` IDs: a chain of prototypes, each resolved before it
    /// is inherited from, with a descendant's own reference followed too.
    #[test]
    fn a_chain_of_prototypes_is_followed() {
        let (tree, unfollowed) = resolved(
            "<template><subform name=\"r\"><proto><color id=\"RED\" value=\"255,0,0\"/><font \
             id=\"HELV\" typeface=\"helvetica\" size=\"10pt\"/><font id=\"HELV-RED\" \
             use=\"#HELV\"><fill><color use=\"#RED\"/></fill></font></proto><field name=\"f\">\
             <font use=\"#HELV-RED\"/></field></subform></template>",
        );
        assert_eq!(unfollowed, []);
        let field = named(&tree, "field", "f");
        let font = tree.get(field.children[0]).expect("a font");
        assert_eq!(font.attribute("typeface"), Some("helvetica"));
        let fill = tree.get(font.children[0]).expect("a fill");
        let color = tree.get(fill.children[0]).expect("a color");
        assert_eq!(color.attribute("value"), Some("255,0,0"));
    }

    /// Pages 226–229: what is not followed is said — a SOM expression, an external document, an
    /// ID of another type or of none, and Example 6.8's loop — and the element keeps its own.
    #[test]
    fn what_is_not_followed_is_said() {
        let (_, unfollowed) = resolved(
            "<template><subform name=\"r\"><proto><font id=\"F\"/><subform name=\"Client\" \
             id=\"ClientSubform\"><subform name=\"ClientName\" use=\"#ClientSubform\"/></subform>\
             </proto><field name=\"a\"><font use=\"$template.r.F\"/></field><field name=\"b\">\
             <font usehref=\"myprot.xdp#F\"/></field><field name=\"c\" use=\"#F\"/><field \
             name=\"d\" use=\"#nothing\"/><subform name=\"e\" use=\"#ClientSubform\"/></subform>\
             </template>",
        );
        let reasons: Vec<_> = unfollowed.iter().map(|u| u.reference.as_str()).collect();
        assert_eq!(
            reasons,
            [
                "$template.r.F",
                "myprot.xdp#F",
                "#F",
                "#nothing",
                "#ClientSubform"
            ]
        );
    }

    /// A chain past [`MAX_CHAIN`] stops where it is found and is said (principle 3).
    #[test]
    fn a_chain_past_the_bound_stops() {
        let mut text = String::from("<template><subform name=\"r\"><proto>");
        for at in 0..=MAX_CHAIN + 1 {
            let _ = write!(text, "<font id=\"F{at}\" use=\"#F{}\"/>", at + 1);
        }
        let _ = write!(text, "<font id=\"F{}\" size=\"9pt\"/>", MAX_CHAIN + 2);
        text.push_str("</proto><field name=\"f\"><font use=\"#F0\"/></field></subform></template>");
        let (_, unfollowed) = resolved(&text);
        assert!(
            unfollowed.iter().any(|u| u.reason.contains("chain")),
            "{unfollowed:?}"
        );
    }

    /// Page 229's loop, asked for by every child of the prototype: each walk of it ends where it
    /// meets the child asking, and the walks together end at their bound; so do the looks at a
    /// prototype's white space, which overrides nothing (page 230). ADR 9891.
    #[test]
    fn prototypes_walked_for_every_reference_are_bounded() {
        let stopped = |text: &str| {
            let (_, unfollowed) = resolved(text);
            unfollowed.iter().any(|u| u.reason.contains("looks"))
        };
        let children = |count: usize| "<subform use=\"#P\"/>".repeat(count);
        let looped = |count: usize| {
            format!(
                "<template><subform name=\"r\"><proto><subform id=\"P\">{}</subform></proto>\
                 <subform use=\"#P\"/></subform></template>",
                children(count)
            )
        };
        assert!(!stopped(&looped(100)));
        assert!(stopped(&looped(20_000)));
        let blank = format!(
            "<template><subform name=\"r\"><proto><text id=\"T\">{}</text></proto>{}</subform>\
             </template>",
            " ".repeat(1 << 20),
            "<draw><value><text use=\"#T\"/></value></draw>".repeat(100)
        );
        assert!(stopped(&blank));
    }

    /// A template that refers to no prototype is the packet's own tree, not a copy of it.
    #[test]
    fn a_template_without_references_is_not_copied() {
        let tree = parse(b"<template><subform name=\"r\"/></template>").expect("well formed");
        assert!(matches!(
            resolve(&tree, 0).tree,
            std::borrow::Cow::Borrowed(_)
        ));
    }

    /// Inherited text and attributes are bytes the template did not write, and they are charged:
    /// past the bound an element inherits nothing and says so (principle 3).
    #[test]
    fn what_is_inherited_is_bounded_in_bytes() {
        let long = "x".repeat(1 << 20);
        for prototype in [
            format!("<text id=\"T\">{long}</text>"),
            format!("<text id=\"T\" rid=\"{long}\"/>"),
            // The bytes of a copied subtree, and of the markup an `exData` holds, count alike.
            format!("<value id=\"T\"><text>{long}</text></value>"),
            format!("<value id=\"T\"><exData><b>{long}</b></exData></value>"),
        ] {
            let local = &prototype[1..prototype.find(' ').expect("a name")];
            let uses = format!("<{local} use=\"#T\"/>").repeat(150);
            let (tree, unfollowed) = resolved(&format!(
                "<template><subform name=\"r\"><proto>{prototype}</proto><draw>{uses}</draw>\
                 </subform></template>"
            ));
            let held: usize = tree
                .elements
                .iter()
                .enumerate()
                .map(|(at, e)| {
                    let attributes: usize = e.attributes.iter().map(|(_, v)| v.len()).sum();
                    let markup = tree.markup(at).map_or(0, str::len);
                    attributes + e.text.len().max(markup)
                })
                .sum();
            assert!(
                held <= super::MAX_INHERITED_BYTES + (2 << 20),
                "{local}: {held} bytes held"
            );
            assert!(
                unfollowed.iter().any(|u| u.reason.contains("bytes")),
                "{local}: {:?}",
                unfollowed.first()
            );
        }
    }

    /// Page 229: a copied `exData` holds its prototype's content, markup and all, and page 230:
    /// one with no content of its own inherits its prototype's.
    #[test]
    fn an_inherited_ex_data_keeps_its_markup() {
        let (tree, unfollowed) = resolved(
            "<template><subform name=\"r\"><proto>\
             <value id=\"V\"><exData contentType=\"text/html\"><p>one <b>two</b></p></exData></value>\
             <exData id=\"E\"><p>three</p></exData></proto>\
             <draw name=\"a\"><value use=\"#V\"/></draw>\
             <draw name=\"b\"><value><exData use=\"#E\"/></value></draw>\
             </subform></template>",
        );
        assert!(unfollowed.is_empty(), "{unfollowed:?}");
        let markup = |name: &str| {
            let draw = named(&tree, "draw", name);
            let value = draw.children.first().copied().expect("a value");
            let data = tree.child(value, "exData").expect("an exData");
            tree.markup(data).map(str::to_owned)
        };
        assert_eq!(markup("a").as_deref(), Some("<p>one <b>two</b></p>"));
        assert_eq!(markup("b").as_deref(), Some("<p>three</p>"));
    }
}
