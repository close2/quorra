//! Optional content's configurations (ISO 14289-1 section 7.10, ISO 14289-2 section 8.7) and part
//! 2's intra-document destinations (ISO 14289-2 section 8.8), as dictionaries (ADR 4767).
//!
//! Sections 7.10 and 8.7 say the same thing in each part's words. Part 2's: "All optional content
//! configuration dictionaries in the file, including the default optional content configuration
//! dictionary, shall contain a Name entry (see ISO 32000-2:2020, Table 96) whose value is a
//! non-empty text string when: a) a file contains a Configs entry in the OCProperties entry of the
//! document catalog dictionary … and b) the Configs entry contains at least one optional content
//! configuration dictionary. The AS key shall not appear in any optional content configuration
//! dictionary."
//!
//! Section 8.8: "All destinations (see ISO 32000-2:2020, 12.3.2) whose target lies within the same
//! document shall be structure destinations (see ISO 32000-2:2020, 12.3.2.3)." §12.3.2.3 gives a
//! structure destination the syntax of a destination "except that the first entry in the array
//! shall be an indirect reference to a structure element dictionary", and Table 202 carries one in
//! a go-to action's `/SD`. So a destination of this document is one a link annotation's or an
//! outline item's `/Dest` (Tables 176 and 151) or the catalog's `/OpenAction` (Table 29) states,
//! and a go-to action's `/D` — where the action states no `/SD`, `/D` is the destination it goes
//! to. A remote or embedded go-to targets another document and is not read. The section's second
//! paragraph is about content that "actionably points to other content", which is the author's
//! intent, and is not read.
#![expect(
    clippy::doc_markdown,
    reason = "verbatim quotations: ISO 14289-2 sections 8.7 and 8.8 spells structure types, keys and attributes without \
              backticks"
)]

use std::collections::BTreeSet;

use pdf_syntax::tree::{self, TreeKey};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::Unmet;

/// More outline items, or go-to actions in one `/Next` chain, than this is a file built to make
/// the walk the cost (`CLAUDE.md` principle 3); the walk stops there.
const MAX_VISITED: usize = 1 << 16;

/// Sections 7.10 and 8.7 of the catalog's `/OCProperties`.
pub(super) fn optional_content(
    document: &Document,
    catalog: &Dictionary,
    part: u32,
    unmet: &mut Vec<Unmet>,
) {
    let properties = document.get_key(catalog, "OCProperties");
    let Some(properties) = properties.as_dict() else {
        return;
    };
    let configs = document.get_key(properties, "Configs");
    let alternatives: Vec<Dictionary> = configs.as_array().map_or_default(|entries| {
        entries
            .iter()
            .filter_map(|entry| document.resolve(entry).as_dict().cloned())
            .collect()
    });
    let default = document.get_key(properties, "D").as_dict().cloned();
    let every: Vec<&Dictionary> = default.iter().chain(&alternatives).collect();
    let unnamed = !alternatives.is_empty()
        && every.iter().any(|config| {
            document
                .get_key(config, "Name")
                .as_string()
                .is_none_or(<[u8]>::is_empty)
        });
    if unnamed {
        unmet.push(Unmet::OptionalContent {
            part,
            breach: "states no non-empty /Name beside a /Configs entry",
        });
    }
    if every.iter().any(|config| config.get("AS").is_some()) {
        unmet.push(Unmet::OptionalContent {
            part,
            breach: "states /AS",
        });
    }
}

/// Section 8.8's first sentence, each kind of destination once.
///
/// Any number of links and items may name one action, whose `/Next` may name itself, so the
/// actions found to go to no page are kept for the whole of this walk and each is read once, and a
/// place already breached is not asked again.
pub(super) fn destinations(document: &Document, catalog: &Dictionary, unmet: &mut Vec<Unmet>) {
    let mut plain: BTreeSet<ObjectId> = BTreeSet::new();
    let opening = document.get_key(catalog, "OpenAction");
    let opened = match &opening {
        Object::Dictionary(_) => catalog
            .get("OpenAction")
            .is_some_and(|action| goes_to_a_page(document, action, &mut plain)),
        Object::Array(_) => !structure_destination(document, &opening),
        _ => false,
    };
    if opened {
        unmet.push(Unmet::Destination {
            place: "the open action",
        });
    }
    if links(document, &mut plain) {
        unmet.push(Unmet::Destination {
            place: "a link annotation",
        });
    }
    if outline_items(document, catalog, &mut plain) {
        unmet.push(Unmet::Destination {
            place: "an outline item",
        });
    }
}

/// Whether a link annotation of some page goes to a destination that is not a structure
/// destination. One annotation several pages list is read once.
fn links(document: &Document, plain: &mut BTreeSet<ObjectId>) -> bool {
    let mut read: BTreeSet<ObjectId> = BTreeSet::new();
    for page in crate::Pages::new(document).every().into_iter().flatten() {
        let annots = document.get_key(&page.dict, "Annots");
        for entry in annots.as_array().into_iter().flatten() {
            if entry.as_reference().is_some_and(|id| !read.insert(id)) {
                continue;
            }
            let annot = document.resolve(entry);
            let Some(annot) = annot.as_dict() else {
                continue;
            };
            let link = document
                .get_key(annot, "Subtype")
                .as_name()
                .is_some_and(|subtype| subtype.as_bytes() == b"Link");
            if link && page_destination(document, annot, plain) {
                return true;
            }
        }
    }
    false
}

/// Whether an item of the document's outline goes to a destination that is not a structure
/// destination.
fn outline_items(
    document: &Document,
    catalog: &Dictionary,
    plain: &mut BTreeSet<ObjectId>,
) -> bool {
    let outlines = document.get_key(catalog, "Outlines");
    if let Some(outlines) = outlines.as_dict() {
        let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
        let mut next = outlines.get("First").and_then(Object::as_reference);
        let mut stack: Vec<ObjectId> = Vec::new();
        while let Some(id) = next.or_else(|| stack.pop()) {
            next = None;
            if seen.len() >= MAX_VISITED || !seen.insert(id) {
                continue;
            }
            let item = document.get(id);
            let Some(item) = item.as_dict() else {
                continue;
            };
            if page_destination(document, item, plain) {
                return true;
            }
            if let Some(sibling) = item.get("Next").and_then(Object::as_reference) {
                stack.push(sibling);
            }
            next = item.get("First").and_then(Object::as_reference);
        }
    }
    false
}

/// Whether a link annotation or outline item goes to a destination of this document that is not a
/// structure destination: its `/Dest`, or a go-to action of its `/A`.
fn page_destination(
    document: &Document,
    item: &Dictionary,
    plain: &mut BTreeSet<ObjectId>,
) -> bool {
    if item.get("Dest").is_some() {
        return !structure_destination(document, &document.get_key(item, "Dest"));
    }
    item.get("A")
        .is_some_and(|action| goes_to_a_page(document, action, plain))
}

/// Whether `action`, or an action its `/Next` chain runs (§12.6.2), is a go-to action (Table 202)
/// whose destination is not a structure destination.
///
/// `plain` holds the action objects an earlier walk read to the end of and found no such action
/// from; they are not read again, and this walk's are added where it finds none either.
fn goes_to_a_page(document: &Document, action: &Object, plain: &mut BTreeSet<ObjectId>) -> bool {
    let mut pending: Vec<Object> = vec![action.clone()];
    let mut read: BTreeSet<ObjectId> = BTreeSet::new();
    let mut visited = 0_usize;
    while let Some(object) = pending.pop() {
        // Before the object is marked read, so that a walk cut here marks none it did not read.
        if visited >= MAX_VISITED {
            break;
        }
        if let Object::Reference(id) = object
            && (plain.contains(&id) || !read.insert(id))
        {
            continue;
        }
        visited = visited.saturating_add(1);
        let object = document.resolve(&object);
        let Some(action) = object.as_dict() else {
            continue;
        };
        let go_to = document
            .get_key(action, "S")
            .as_name()
            .is_some_and(|kind| kind.as_bytes() == b"GoTo");
        if go_to {
            let structured = match action.get("SD") {
                Some(_) => structure_destination(document, &document.get_key(action, "SD")),
                None => structure_destination(document, &document.get_key(action, "D")),
            };
            if !structured {
                return true;
            }
        }
        match document.get_key(action, "Next") {
            Object::Array(next) => pending.extend(next.iter().cloned()),
            // Kept as stated: the reference is what says the action was read already.
            Object::Dictionary(_) => pending.extend(action.get("Next").cloned()),
            _ => {}
        }
    }
    plain.append(&mut read);
    false
}

/// Whether `destination` is §12.3.2.3's structure destination: an array whose first entry is a
/// structure element dictionary. A named destination (§12.3.2.4) is read as what the catalog's
/// `/Dests` or its name tree's `/Dests` maps it to, and one it maps to nothing is not read.
fn structure_destination(document: &Document, destination: &Object) -> bool {
    let explicit = match destination {
        Object::Name(name) => named(document, name.as_bytes(), false),
        Object::String(name) => named(document, name, true),
        other => Some(other.clone()),
    };
    let Some(explicit) = explicit else {
        return true;
    };
    // §12.3.2.4: a named destination's value may be a dictionary whose `/D` is the array.
    let explicit = match &explicit {
        Object::Dictionary(entry) => document.get_key(entry, "D"),
        other => other.clone(),
    };
    explicit
        .as_array()
        .and_then(<[Object]>::first)
        .is_some_and(|first| {
            document.resolve(first).as_dict().is_some_and(|element| {
                document
                    .get_key(element, "Type")
                    .as_name()
                    .is_some_and(|kind| kind.as_bytes() == b"StructElem")
                    || (element.get("S").is_some() && element.get("P").is_some())
            })
        })
}

/// The destination §12.3.2.4 files under `name`: in the catalog's `/Dests` dictionary for a name
/// object, in the name dictionary's `/Dests` tree for a string.
fn named(document: &Document, name: &[u8], string: bool) -> Option<Object> {
    // not a repair: a catalog that cannot be read files no destination under any name.
    let catalog = document.catalog().ok()?;
    if !string {
        let dests = document.get_key(&catalog, "Dests");
        return dests
            .as_dict()?
            .iter()
            .find(|(key, _)| key.as_bytes() == name)
            .map(|(_, value)| document.resolve(value));
    }
    let names = document.get_key(&catalog, "Names");
    let root = document.get_key(names.as_dict()?, "Dests");
    tree::lookup(root.as_dict()?, &TreeKey::Name(name), &|object| {
        document.resolve(object)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    use pdf_syntax::{Document, Object, ObjectId};

    use super::goes_to_a_page;

    /// `objects` numbered from 1, the first of them the catalog.
    fn document(objects: &[&str]) -> Document {
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let table_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table_at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    /// An action whose `/Next` is itself is read once, and is known to the next link that names
    /// it; an action already known is not read, whatever it says; and a walk that finds a page
    /// marks nothing it passed as going to none.
    #[test]
    fn an_action_many_links_share_is_read_once() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /S /Named /N /NextPage /Next 3 0 R >>",
            "<< /S /GoTo /D [2 0 R /Fit] >>",
            "<< /S /Named /N /NextPage /Next 4 0 R >>",
        ]);
        let id = |number| ObjectId {
            number,
            generation: 0,
        };
        let mut plain = BTreeSet::new();
        assert!(!goes_to_a_page(&doc, &Object::Reference(id(3)), &mut plain));
        assert_eq!(plain, BTreeSet::from([id(3)]));
        assert!(goes_to_a_page(&doc, &Object::Reference(id(5)), &mut plain));
        assert_eq!(plain, BTreeSet::from([id(3)]));
        plain.insert(id(4));
        assert!(!goes_to_a_page(&doc, &Object::Reference(id(5)), &mut plain));
    }
}
