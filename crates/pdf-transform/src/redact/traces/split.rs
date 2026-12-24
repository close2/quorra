//! An element a page's copy of a shared form partly lost, split from the producer's (ISO 32000-2
//! §14.7.2, §14.7.5.4, §14.9.3, §14.9.4, §12.5.6.23; `doc/questions/A1111`, ADR 3925).
//!
//! A form two pages draw, redacted on one, is written as the producer's form for the other page
//! and a copy for the redacted one (ADR 1196), and the copy is given a parent-tree entry of its
//! own (ADR 3846). A structure element marking a sequence of the form then has content in two
//! streams: the form, which still shows the whole sequence, and the copy, which shows part of it.
//! Table 355 makes `/Alt` "\[a]n alternative description of the structure element and its
//! children" (§14.9.3) and `/ActualText` "an exact replacement for the content enclosed by the
//! structure element and its children" (§14.9.4): each describes the element's content as one, and kept on an element that
//! names the copy it states the removed words for the redacted page.
//!
//! So the element is split. The producer's element is kept as the producer wrote it, describing
//! the form the other pages draw; a new element after it in its parent's `/K`, written from it
//! without what describes the content, names the sequences the copies still hold, and each
//! copy's parent-tree entry names the new element under those sequences' `/MCID`s, as §14.7.5.4
//! asks of every sequence. A kid element of the producer's is mirrored the same way under the new
//! element where the copies hold any of its content, since a kid's sequence found under the
//! producer's element would reach its descriptions; a mirror the removal reached nothing of keeps
//! the descriptions of its own, which still describe what the copy shows. §14.7.5.4:
//!
//! > For a content stream containing marked-content sequences that are content items, the value
//! > shall be an array of indirect references to the sequences' parent structure elements.
//!
//! The split is made only where both halves hold: every content item of the element and of the
//! elements below it is a sequence of a form, and every one the removal reached is in a copy that
//! has an entry of its own, so that nothing the redacted page shows is still found under the
//! producer's elements; and the producer's form is still in the output for the pages that draw
//! it. Anywhere else — a sequence of the page's own content, an annotation, a sequence edited in
//! the producer's own stream, a copy that took the original's place (ADR 3861), a parent tree
//! too large to extend — the element is restated whole without its descriptions (ADR 3725).
//!
//! The new element's parent is the producer's element's parent, whose own description covers the
//! new element's content too, so that parent and every ancestor above it lose theirs, as for any
//! element whose content the removal reached.

use std::collections::HashSet;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{Copied, ELEMENT_DESCRIBING, Found, Item, MAX_DEPTH, Restated, kids};

/// One sequence of a page's copy of a form whose parent-tree entry names a split's new element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::redact) struct Moved {
    /// The page the copy is drawn on.
    pub(in crate::redact) page: ObjectId,
    /// The page's form edit the copy is.
    pub(in crate::redact) copy: usize,
    /// The sequence's `/MCID`.
    pub(in crate::redact) mcid: i64,
    /// The new element, by the stand-in number it has until the output is numbered.
    pub(in crate::redact) element: ObjectId,
}

/// The entries of the producer's element a new element is never given: what names the
/// producer's element alone (`/ID`, unique among the elements) and its content (`/K`, `/Pg`),
/// which the new element states as references to the copies. A new element whose content the
/// removal reached is not given what describes that content either ([`ELEMENT_DESCRIBING`], and
/// `/T`, the title that characterises it).
const NOT_CARRIED: [&[u8]; 3] = [b"ID", b"K", b"Pg"];

/// What a split reads: the document, the sequences the removal reached, the pages' copies of
/// forms, and the copies with a parent-tree entry of their own.
pub(super) struct Subject<'a> {
    pub(super) document: &'a Document,
    pub(super) items: &'a [Item],
    /// Each copy as its page, the page's form edit and the form.
    pub(super) placements: &'a [(ObjectId, usize, ObjectId)],
    pub(super) keyed: &'a HashSet<(ObjectId, usize)>,
}

/// A split's new elements: the one written after the producer's, every element below it, and the
/// copies' sequences each names.
pub(super) struct Mirror {
    pub(super) top: ObjectId,
    pub(super) restated: Vec<Restated>,
    pub(super) moved: Vec<Moved>,
}

/// The element at `at` in `found` and every element below it, by index.
pub(super) fn subtree(found: &[Found], at: usize) -> Vec<usize> {
    let mut out = vec![at];
    let mut next = 0;
    while let Some(element) = out.get(next).and_then(|index| found.get(*index)) {
        next = next.saturating_add(1);
        for kid in &element.kids {
            if !out.contains(kid) {
                out.push(*kid);
            }
        }
    }
    out
}

impl Subject<'_> {
    /// The copies the subtree `members` of `found` (its top written as `top`) is split for — every
    /// copy the removal reached any of its sequences in, as the copy's page and form edit — or
    /// `None` where it is restated instead (the module's conditions).
    pub(super) fn copies_split(
        &self,
        found: &[Found],
        members: &[usize],
        top: &Dictionary,
    ) -> Option<HashSet<(ObjectId, usize)>> {
        let mut split = HashSet::new();
        for member in members {
            let marks = &found.get(*member)?.marks;
            if marks.reached_in_place > 0 {
                return None;
            }
            for (page, copy, _) in &marks.reached_copies {
                if !self.keyed.contains(&(*page, *copy)) {
                    return None;
                }
                split.insert((*page, *copy));
            }
        }
        let forms: HashSet<ObjectId> = self
            .placements
            .iter()
            .filter(|(page, copy, _)| split.contains(&(*page, *copy)))
            .map(|(_, _, form)| *form)
            .collect();
        self.only_forms(top, &forms, (0, &mut HashSet::new()))
            .then_some(split)
    }

    /// Whether every content item of `element` and of the elements below it is a marked-content
    /// reference to a sequence of one of `forms` (§14.7.5.2's `/Stm`) — never the page's own
    /// content, an object (§14.7.5.3), or a form a redacted page may draw whole, through which
    /// the producer's descriptions would still be found from that page — and no element is
    /// reached twice.
    fn only_forms(
        &self,
        element: &Dictionary,
        forms: &HashSet<ObjectId>,
        (depth, seen): (usize, &mut HashSet<ObjectId>),
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        // An array two elements name as their `/K` holds elements reached twice, and one written
        // directly in it has no number to be known by, so the array is remembered (ADR 9622).
        if let Some(Object::Reference(id)) = element.get("K")
            && matches!(self.document.get(*id), Object::Array(_))
            && !seen.insert(*id)
        {
            return false;
        }
        kids(self.document, element).iter().all(|kid| {
            if let Some(id) = kid.as_reference()
                && !seen.insert(id)
            {
                return false;
            }
            match crate::structure::resolved_kid(self.document, kid) {
                Object::Dictionary(item) if item.get("MCID").is_some() => item
                    .get("Stm")
                    .and_then(Object::as_reference)
                    .is_some_and(|form| forms.contains(&form)),
                Object::Dictionary(item) if item.get("Obj").is_some() => false,
                Object::Dictionary(child) => {
                    self.only_forms(&child, forms, (depth.saturating_add(1), seen))
                }
                Object::Integer(_) => false,
                _ => true,
            }
        })
    }

    /// The new element made from the producer's `element` for the copies `split`, its `/P`
    /// `parent`, and the new elements below it, numbered from `next`; `None` where the copies hold
    /// none of its content.
    pub(super) fn mirror(
        &self,
        element: &Dictionary,
        parent: Object,
        split: &HashSet<(ObjectId, usize)>,
        next: &mut u32,
    ) -> Option<Mirror> {
        let mut out = Mirror {
            top: ObjectId {
                number: 0,
                generation: 0,
            },
            restated: Vec::new(),
            moved: Vec::new(),
        };
        let (top, _) = self.mirror_into(element, parent, split, next, &mut out, 0)?;
        out.top = top;
        Some(out)
    }

    /// [`Self::mirror`] for one element at `depth`, its new elements added to `out`: answers the
    /// new element's number and whether the removal reached any of its content.
    fn mirror_into(
        &self,
        element: &Dictionary,
        parent: Object,
        split: &HashSet<(ObjectId, usize)>,
        next: &mut u32,
        out: &mut Mirror,
        depth: usize,
    ) -> Option<(ObjectId, bool)> {
        if depth > MAX_DEPTH || *next == u32::MAX {
            return None;
        }
        let id = ObjectId {
            number: *next,
            generation: 0,
        };
        *next = next.saturating_add(1);
        let mut split_copies: Vec<(ObjectId, usize, ObjectId)> = self
            .placements
            .iter()
            .filter(|(page, copy, _)| split.contains(&(*page, *copy)))
            .copied()
            .collect();
        split_copies.sort_by_key(|(page, copy, _)| (page.number, *copy));
        let mut list = Vec::new();
        let mut filled = Vec::new();
        let mut touched = false;
        for kid in kids(self.document, element) {
            match self.document.resolve(&kid) {
                Object::Dictionary(item) if item.get("MCID").is_some() => {
                    let form = item.get("Stm").and_then(Object::as_reference);
                    let Some(mcid) = self.document.integer_key(&item, "MCID") else {
                        continue;
                    };
                    for (page, copy, _) in
                        split_copies.iter().filter(|(_, _, of)| Some(*of) == form)
                    {
                        let reached = self.reached(*page, *copy, form, mcid);
                        touched |= reached.is_some();
                        if reached == Some(true) {
                            continue;
                        }
                        let copied = Copied {
                            page: *page,
                            copy: *copy,
                            mcid,
                        };
                        filled.push((list.len(), copied));
                        list.push(Object::Null);
                        out.moved.push(Moved {
                            page: *page,
                            copy: *copy,
                            mcid,
                            element: id,
                        });
                    }
                }
                Object::Dictionary(child) if child.get("Obj").is_none() => {
                    let below = self.mirror_into(
                        &child,
                        Object::Reference(id),
                        split,
                        next,
                        out,
                        depth.saturating_add(1),
                    );
                    if let Some((child, reached)) = below {
                        touched |= reached;
                        list.push(Object::Reference(child));
                    }
                }
                _ => {}
            }
        }
        if list.is_empty() {
            return None;
        }
        let mut dict = Dictionary::new();
        for (key, value) in element.iter() {
            let key_bytes = key.as_bytes();
            let describes = ELEMENT_DESCRIBING.contains(&key_bytes) || key_bytes == b"T";
            if NOT_CARRIED.contains(&key_bytes) || (touched && describes) {
                continue;
            }
            dict.insert(key.clone(), value.clone());
        }
        if touched {
            super::without_describing_attributes(self.document, &mut dict);
        }
        dict.insert(Name::new(&b"P"[..]), parent);
        dict.insert(Name::new(&b"K"[..]), Object::Array(list.into()));
        let detail = if touched {
            "a new structure element without the descriptions of the content the removal reached"
        } else {
            "a new structure element for content the removal did not reach, with its descriptions"
        };
        out.restated.push(Restated {
            id,
            dict,
            detail: detail.to_owned(),
            added: Vec::new(),
            kids_added: Vec::new(),
            parent_tree_kids: Vec::new(),
            filled,
        });
        Some((id, touched))
    }

    /// Whether the removal reached the sequence `mcid` of `form` in the page's copy `copy`, and
    /// took it whole: `None` where it did not reach it.
    fn reached(
        &self,
        page: ObjectId,
        copy: usize,
        form: Option<ObjectId>,
        mcid: i64,
    ) -> Option<bool> {
        self.items
            .iter()
            .find(|item| {
                item.page == page
                    && item.reached.copy == Some(copy)
                    && item.reached.stream == form
                    && item.reached.mcid == mcid
            })
            .map(|item| item.reached.whole)
    }
}

/// Writes a reference to `id` into `container`'s `/K` after the kid at `position`, `/K` written
/// as an array where it held one kid or named an array by reference.
pub(super) fn insert_after(
    document: &Document,
    container: &mut Dictionary,
    position: usize,
    id: ObjectId,
) -> Option<()> {
    let mut list = kids(document, container);
    let at = position.checked_add(1).filter(|at| *at <= list.len())?;
    list.insert(at, Object::Reference(id));
    container.insert(Name::new(&b"K"[..]), Object::Array(list.into()));
    Some(())
}

/// Moves every place in `added` that lies past `position` of the `/K` at `container` one further,
/// past the element written there.
pub(super) fn shift(added: &mut [(Vec<usize>, Copied)], container: &[usize], position: usize) {
    for (path, _) in added.iter_mut() {
        if path.starts_with(container)
            && let Some(step) = path.get_mut(container.len())
            && *step > position
        {
            *step = step.saturating_add(1);
        }
    }
}
