//! The walk that decides which structure elements reach a carried page, and the slots it gives
//! them (ISO 32000-2 §14.7.2).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::{Carry, Child, Element, Host, MAX_DEPTH, Outcome, children_of};
use crate::Refusal;

/// What [`Carry::keep`] found one element to reach.
#[derive(Debug, PartialEq)]
enum Reach {
    /// A page the output holds, through the element's own content or a descendant's.
    Page,
    /// Nothing, because the element states no children at all; it carries its `/ID`, if any,
    /// for the parent that keeps it.
    Contentless(Option<Object>),
    /// No page the output holds.
    Nothing,
}

/// The object that holds what `value` leads to, where `value` is a reference: what every element
/// and page of the source is known by here, whatever chain names it ([`pdf_syntax::Document::place_of`], ADR
/// 10362).
pub(super) fn element_named(host: &dyn Host, at: usize, value: &Object) -> Option<ObjectId> {
    let named = value.as_reference()?;
    Some(
        host.source(at)
            .map_or(named, |document| document.place_of(named).0),
    )
}

impl Carry {
    /// Walks one source's hierarchy from the structure tree root, keeping what reaches a page.
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    pub(super) fn decide(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        root: &Dictionary,
        carried: &BTreeMap<ObjectId, ObjectId>,
    ) -> Result<(), Refusal> {
        let children = {
            let Some(document) = host.source(at) else {
                return Ok(());
            };
            children_of(document, root)
        };
        let mut seen = BTreeSet::new();
        for child in &children {
            let Some(id) = element_named(host, at, child) else {
                // Table 355 makes `/P` "( Required; shall be an indirect reference )", so an
                // element written directly into its parent cannot be named by its own children,
                // and a hierarchy this module rebuilds by reference cannot hold it: counted apart
                // from the elements that reach no page, and reported for what it is (ADR 9439).
                self.inline_elements = self.inline_elements.saturating_add(1);
                continue;
            };
            if self.keep(host, at, id, None, carried, &mut seen, 0)? == Reach::Page {
                self.tops.push((at, id));
            }
        }
        Ok(())
    }

    /// One element: kept where it reaches a carried page, dropped otherwise.
    ///
    /// Depth-first and bottom-up, because an element is kept for its descendants as much as for
    /// its own content: §14.7.2 makes `/K` "\[t]he children of this structure element", and an
    /// ancestor of a kept child is what holds it in the hierarchy.
    ///
    /// **An element with no children at all goes where its parent goes.** Table 355 makes `/K`
    /// optional, so an element may state no content and be on no page, and the hierarchy around
    /// it can still require it: Table 369 has a `Warichu` hold `WP`, `WT`, `WP` in that order,
    /// where a `WP` holding no punctuation is still the boundary the sequence names. Such an
    /// element is [`Reach::Contentless`], and its parent keeps it, in its place among the kept
    /// children, whenever something else keeps the parent (ADR 2999).
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    #[expect(
        clippy::too_many_arguments,
        reason = "the walk's state, threaded rather than held in a struct that would outlive \
                  the one element it is about"
    )]
    fn keep(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        id: ObjectId,
        parent: Option<ObjectId>,
        carried: &BTreeMap<ObjectId, ObjectId>,
        seen: &mut BTreeSet<ObjectId>,
        depth: usize,
    ) -> Result<Reach, Refusal> {
        if depth >= MAX_DEPTH {
            self.too_deep = self.too_deep.saturating_add(1);
            return Ok(Reach::Nothing);
        }
        if !seen.insert(id) {
            return Ok(Reach::Nothing);
        }
        let (children, own_page, stated_page, identifier) = {
            let Some(document) = host.source(at) else {
                return Ok(Reach::Nothing);
            };
            let Object::Dictionary(element) = document.value_of(id) else {
                return Ok(Reach::Nothing);
            };
            // Table 355's `/Pg`: "( Optional; required if K is an integer object or an array
            // containing integer objects; shall be an indirect reference ) A page object
            // representing a page on which some or all of the content items designated by the K
            // entry shall be rendered."
            let stated = element
                .get("Pg")
                .and_then(Object::as_reference)
                .map(|page| document.place_of(page).0);
            let own = stated.filter(|page| carried.contains_key(page));
            let children = children_of(document, &element);
            let identifier = match document.get_key(&element, "ID") {
                Object::String(bytes) => Some(Object::String(bytes)),
                _ => None,
            };
            (children, own, stated, identifier)
        };
        if children.is_empty() && parent.is_some() {
            return Ok(Reach::Contentless(identifier));
        }

        let mut kept: Vec<Child> = Vec::new();
        // The contentless children, by their position in `kept`, decided once the rest is.
        let mut contentless: Vec<(usize, ObjectId, Option<Object>)> = Vec::new();
        for child in &children {
            match self.child(
                host,
                at,
                child,
                id,
                own_page,
                stated_page,
                carried,
                seen,
                depth,
            )? {
                Outcome::Kept(child) => kept.push(child),
                Outcome::Contentless(element, identifier) => {
                    contentless.push((kept.len(), element, identifier));
                }
                Outcome::DroppedItem => {
                    self.dropped_items = self.dropped_items.saturating_add(1);
                }
                Outcome::Unplaceable => {
                    self.unplaceable = self.unplaceable.saturating_add(1);
                }
                Outcome::Dropped => {}
            }
        }

        if kept.is_empty() {
            // The element reaches no page the output holds. It is *blocked* rather than merely
            // skipped, so that a `/Ref` or an attribute naming it cannot drag its subtree in.
            for (_, element, _) in &contentless {
                host.block_object(at, *element);
                self.dropped = self.dropped.saturating_add(1);
            }
            host.block_object(at, id);
            self.dropped = self.dropped.saturating_add(1);
            return Ok(Reach::Nothing);
        }
        // Inserted from the last, so that each position still counts the children before it.
        for (position, element, identifier) in contentless.into_iter().rev() {
            if let Some(Object::String(bytes)) = identifier {
                self.ids.entry(bytes.to_vec()).or_insert((at, element));
            }
            self.elements.push(Element {
                at,
                source: element,
                parent: Some(id),
                children: Vec::new(),
                page: None,
            });
            kept.insert(position, Child::Element(element));
        }
        // Table 355's `/ID`: "The string shall be unique among all elements in the document's
        // structure hierarchy." Recorded here, checked once the whole hierarchy is decided, so
        // that a collision names both sources rather than whichever was walked second.
        if let Some(Object::String(bytes)) = identifier {
            self.ids.entry(bytes.to_vec()).or_insert((at, id));
        }
        self.elements.push(Element {
            at,
            source: id,
            parent,
            children: kept,
            page: own_page.and_then(|page| carried.get(&page).copied()),
        });
        Ok(Reach::Page)
    }

    /// What one child of an element turned out to be.
    #[expect(
        clippy::too_many_arguments,
        reason = "the walk's state, threaded rather than held in a struct that would outlive \
                  the one element it is about"
    )]
    fn child(
        &mut self,
        host: &mut dyn Host,
        at: usize,
        child: &Object,
        parent: ObjectId,
        own_page: Option<ObjectId>,
        stated_page: Option<ObjectId>,
        carried: &BTreeMap<ObjectId, ObjectId>,
        seen: &mut BTreeSet<ObjectId>,
        depth: usize,
    ) -> Result<Outcome, Refusal> {
        let resolved = {
            let Some(document) = host.source(at) else {
                return Ok(Outcome::Dropped);
            };
            super::resolved_kid(document, child)
        };
        match &resolved {
            // §14.7.5.2's second form: "[a]n integer that specifies the marked-content
            // identifier", read against Table 355's `/Pg` on this element.
            Object::Integer(_) => Ok(match (own_page, stated_page) {
                (Some(_), _) => Outcome::Kept(Child::Item(resolved.clone())),
                (None, Some(_)) => Outcome::DroppedItem,
                (None, None) => Outcome::Unplaceable,
            }),
            Object::Dictionary(dict) => {
                let kind = dict
                    .get("Type")
                    .and_then(Object::as_name)
                    .map(|name| name.as_bytes().to_vec());
                // Table 357's marked-content reference and Table 358's object reference are the
                // two content items that are dictionaries. Each may state a `/Pg` of its own,
                // which *takes precedence over any Pg entry in the structure element containing*
                // it, as Issue #431 (published on pdf-issues.pdfa.org) words the cell. Anything
                // else is Table 355's own default: "[i]f the value of K is a dictionary
                // containing no Type entry, it shall be assumed to be a structure element
                // dictionary."
                if let Some(b"MCR" | b"OBJR") = kind.as_deref() {
                    {
                        let here = dict
                            .get("Pg")
                            .and_then(|page| element_named(host, at, page));
                        let Some(page) = here.or(stated_page) else {
                            return Ok(Outcome::Unplaceable);
                        };
                        let Some(placed) = carried.get(&page).copied() else {
                            return Ok(Outcome::DroppedItem);
                        };
                        Ok(Outcome::Kept(Child::Reference {
                            dictionary: dict.clone(),
                            page: placed,
                        }))
                    }
                } else {
                    {
                        // An element written directly into this one's `/K`, as at the root.
                        let Some(id) = element_named(host, at, child) else {
                            self.inline_elements = self.inline_elements.saturating_add(1);
                            return Ok(Outcome::Dropped);
                        };
                        Ok(
                            match self.keep(
                                host,
                                at,
                                id,
                                Some(parent),
                                carried,
                                seen,
                                depth.saturating_add(1),
                            )? {
                                Reach::Page => Outcome::Kept(Child::Element(id)),
                                Reach::Contentless(identifier) => {
                                    Outcome::Contentless(id, identifier)
                                }
                                Reach::Nothing => Outcome::Dropped,
                            },
                        )
                    }
                }
            }
            _ => Ok(Outcome::Dropped),
        }
    }

    /// Gives every kept element the slot that stands in for it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Assembly`] where the numbering is spent.
    pub(super) fn number(&mut self, host: &mut dyn Host) -> Result<(), Refusal> {
        for element in &self.elements {
            let placed = host
                .replace_object(element.at, element.source)
                .map_err(|why| {
                    Refusal::Assembly(format!(
                        "§14.7's structure element {}: {why}",
                        element.source.number
                    ))
                })?;
            self.placed.insert((element.at, element.source), placed);
        }
        Ok(())
    }
}
