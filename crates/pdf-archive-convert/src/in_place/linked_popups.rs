//! Proof that unlinking a hidden popup pair removes only independently authorised annotations.
//!
//! ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require every annotation but a `Popup`
//! to set the Print flag and clear Hidden, Invisible, `ToggleNoView` and `NoView`, so a hidden
//! markup annotation is discarded when its shape's remedy says so. Its popup is tied to it both
//! ways: ISO 32000-2 §12.5.6.2's Table 172 gives the markup annotation `/Popup`, "\[a]n indirect
//! reference to a popup annotation for entering or editing the text associated with this
//! annotation", and §12.5.6.14's Table 186 gives the popup `/Parent`. Removing one member leaves
//! the other naming an object no page holds, so the pair leaves together or not at all.
//!
//! **A closed popup whose flags conform leaves with its hidden parent** (ADR 2851). Section 6.3.2
//! names no popup whose `/F` it admits, so the popup is in no row and has no answer of its own to
//! give; Table 186's `/Open`, false or absent, means it is not displayed, and Table 167's `Hidden`
//! on its parent says "do not render the annotation or allow it to interact with the user" (its
//! `NoView`, the same of the screen), so nothing a reader does opens it. What the window shows of the pair is nothing either
//! way, and leaving the popup naming an annotation no page holds is the one thing the removal
//! may not do. A popup no page holds at all loses no `/Annots` entry: its parent leaves alone, held
//! to having no other incoming link.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::super::decision::Because;
use super::super::prepare::RemovedAnnotation;

const REFUSED: Because = Because::NotBuiltYet(
    "the linked annotation removal needs one closed reciprocal markup/Popup pair on one page, with both members independently hidden and discarded; malformed, shared, visible or interactive relationships are not inferred",
);

/// The page occurrence and every page annotation naming an object through Popup, Parent or IRT:
/// ISO 32000-2 Table 172's `/Popup` and `/IRT` (§12.5.6.2) and Table 186's `/Parent`
/// (§12.5.6.14), the three entries by which one annotation names another.
#[derive(Default)]
struct Graph {
    pages: BTreeMap<ObjectId, Vec<usize>>,
    incoming: BTreeMap<ObjectId, Vec<(Option<ObjectId>, &'static str)>>,
}

impl Graph {
    fn read(document: &Document) -> Result<Self, Because> {
        let mut graph = Self::default();
        for (page, value) in pdf_model::Pages::new(document)
            .every()
            .into_iter()
            .enumerate()
        {
            let value = value.ok_or(REFUSED)?;
            let annotations = document.get_key(&value.dict, "Annots");
            if annotations == Object::Null {
                continue;
            }
            for entry in annotations.as_array().ok_or(REFUSED)? {
                let id = entry.as_reference();
                if let Some(id) = id {
                    graph.pages.entry(id).or_default().push(page);
                }
                let value = document.resolve(entry);
                let dict = value.as_dict().ok_or(REFUSED)?;
                for key in ["Popup", "Parent", "IRT"] {
                    if let Some(target) = dict.get(key).and_then(Object::as_reference) {
                        graph.incoming.entry(target).or_default().push((id, key));
                    }
                }
            }
        }
        Ok(graph)
    }

    fn sole_link(&self, to: ObjectId, from: ObjectId, key: &'static str) -> bool {
        self.incoming
            .get(&to)
            .is_some_and(|links| links.as_slice() == [(Some(from), key)])
    }
}

/// Checks only where a discarded annotation has a relationship; unlinked policy is unchanged.
///
/// Returns the popups that leave with their parents without being rows of their own: `failing` is
/// every annotation the flag rows name, discarded or kept, and a popup outside it conforms.
pub(super) fn prove(
    document: &Document,
    removed: &[RemovedAnnotation],
    failing: &BTreeSet<ObjectId>,
) -> Result<Vec<RemovedAnnotation>, Because> {
    let linked: Vec<_> = removed
        .iter()
        // A widget's `/Parent` is "[a]n indirect reference to the widget annotation's parent
        // field" (§12.5.6.19's Table 191), not Table 186's popup link: a hidden widget leaving its
        // page takes nothing of its field with it (ADR 2851).
        .filter(|row| {
            document.get(row.at).as_dict().is_some_and(|dict| {
                dict.get("Popup").is_some()
                    || (dict.get("Parent").is_some() && !named(document, dict, "Widget"))
            })
        })
        .collect();
    if linked.is_empty() {
        return Ok(Vec::new());
    }
    let graph = Graph::read(document)?;
    let hidden: BTreeSet<_> = removed
        .iter()
        // ISO 32000-2 §12.5.3's Table 167 bit positions: Invisible (bit 1, value 1) clear, and
        // either Hidden (bit 2, value 2) set, or NoView (bit 6, value 32) set with ToggleNoView
        // (bit 9, value 256) clear. ToggleNoView inverts NoView alone, so the annotation is not
        // drawn on screen whatever a pointer does.
        .filter(|row| {
            super::shape_flags(row).is_some_and(|flags| {
                flags >= 0 && flags & 1 == 0 && (flags & 2 != 0 || flags & (32 | 256) == 32)
            })
        })
        .map(|row| row.at)
        .collect();
    let mut companions = Vec::new();
    let mut taken = BTreeSet::new();
    for row in linked {
        let object = document.get(row.at);
        let dict = object.as_dict().ok_or(REFUSED)?;
        let (parent, popup) = if named(document, dict, "Popup") {
            (reference(dict, "Parent")?, row.at)
        } else {
            (row.at, reference(dict, "Popup")?)
        };
        let carried = !failing.contains(&popup);
        pair(document, &graph, (&hidden, carried), parent, popup)?;
        if carried && taken.insert(popup) {
            // A popup no page holds leaves nothing to take out of an `/Annots` array.
            let Some(page) = graph
                .pages
                .get(&popup)
                .and_then(|pages| pages.first())
                .copied()
            else {
                continue;
            };
            companions.push(RemovedAnnotation {
                at: popup,
                page,
                subtype: "Popup".to_owned(),
                appearance: None,
                marks_not_kept: None,
                flags: document.get(popup).as_dict().and_then(|dict| {
                    match document.get_key(dict, "F") {
                        Object::Integer(flags) => Some(flags),
                        _ => None,
                    }
                }),
            });
        }
    }
    Ok(companions)
}

fn reference(dict: &Dictionary, key: &str) -> Result<ObjectId, Because> {
    dict.get(key).and_then(Object::as_reference).ok_or(REFUSED)
}

fn named(document: &Document, dict: &Dictionary, name: &str) -> bool {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|value| value.as_bytes() == name.as_bytes())
}

/// Whether the pair may leave: `hidden` is every discarded annotation the flags hide, and `carried`
/// says the popup is in no row and leaves because its parent does.
fn pair(
    document: &Document,
    graph: &Graph,
    (hidden, carried): (&BTreeSet<ObjectId>, bool),
    parent: ObjectId,
    popup: ObjectId,
) -> Result<(), Because> {
    let parent_object = document.get(parent);
    let popup_object = document.get(popup);
    let parent_dict = parent_object.as_dict().ok_or(REFUSED)?;
    let popup_dict = popup_object.as_dict().ok_or(REFUSED)?;
    let parent_pages = graph.pages.get(&parent).ok_or(REFUSED)?;
    // A carried popup no page holds has no `/Annots` entry to lose, and its `/Parent` is no page
    // annotation's link, so the parent is held to having no incoming link at all.
    let popup_pages = graph.pages.get(&popup);
    let on_no_page = carried && popup_pages.is_none();
    let popup_pages = match popup_pages {
        Some(pages) => pages,
        None if on_no_page => parent_pages,
        None => return Err(REFUSED),
    };
    // A popup's parent is any subtype Table 171's Markup column says `Yes` of: §12.5.6.14's popup
    // "is associated with a markup annotation", and §12.5.6.2 says Table 172, which holds
    // `/Popup`, lists entries "that apply to all markup annotations". §12.5.6.2's groups are not
    // the list (`Redact` is in none of them); the one exclusion is Sound, of which §12.5.6.2 says
    // "Sound annotations do not have a popup window" (ADR 2284).
    let subtype = document.get_key(parent_dict, "Subtype");
    let markup = subtype.as_name().is_some_and(|name| {
        matches!(
            name.as_bytes(),
            b"Text"
                | b"FreeText"
                | b"Line"
                | b"Square"
                | b"Circle"
                | b"Polygon"
                | b"PolyLine"
                | b"Highlight"
                | b"Underline"
                | b"Squiggly"
                | b"StrikeOut"
                | b"Stamp"
                | b"Caret"
                | b"Ink"
                | b"FileAttachment"
                | b"Redact"
                | b"Projection"
        )
    });
    if parent == popup
        || !markup
        || !named(document, popup_dict, "Popup")
        || !hidden.contains(&parent)
        || !(carried || hidden.contains(&popup))
        || parent_pages.len() != 1
        || parent_pages != popup_pages
        || reference(parent_dict, "Popup")? != popup
        || reference(popup_dict, "Parent")? != parent
        || !graph.sole_link(popup, parent, "Popup")
        || !(graph.sole_link(parent, popup, "Parent")
            || (on_no_page && !graph.incoming.contains_key(&parent)))
        || parent_dict.get("Parent").is_some()
        || popup_dict.get("Popup").is_some()
        || ["A", "AA", "IRT", "StructParent"]
            .iter()
            .any(|key| parent_dict.get(key).is_some() || popup_dict.get(key).is_some())
        || popup_dict.get("AP").is_some()
        // Table 186's popup `/Open` and Table 175's text annotation `/Open` both default to
        // false (closed); a pair a reader would display open is not a hidden pair.
        || [parent_dict, popup_dict].iter().any(|dict| {
            !matches!(
                document.get_key(dict, "Open"),
                Object::Null | Object::Boolean(false)
            )
        })
    {
        return Err(REFUSED);
    }
    Ok(())
}
