//! What an `XObject` stands in for, and where else what a page shows can be had from: ISO 32000-2
//! §8.10.4's reference `XObject`s, §14.11.7's OPI proxies, §12.7.7's named pages and §14.10's Web
//! Capture (§12.5.6.23, ADR 10678).
//!
//! A reference `XObject` is drawn for a page of another file, and a processor that has the file draws
//! that page and not the form. An OPI proxy is drawn for an original that a server puts in its place
//! before printing. In both the marks of the stand-in are what this program sees, and an entry of its
//! dictionary leads to all the rest: `/Ref` or `/OPI`. So a stand-in whose box meets a region is
//! written again whatever its own marks are, and without the entry ([`stands_in`],
//! [`super::PROXY_ENTRIES`]).
//!
//! The other file may be in this one as an embedded file (§7.11.4). It goes where the entry was all that
//! led to it. Where something else names it, or where it is a file beside this one, the report says so
//! ([`Origins`]).

use std::collections::HashSet;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{AppliedPage, PROXY_ENTRIES, kept, named, traces};

/// Whether an `XObject` stands in for something that another file holds.
pub(super) fn stands_in(document: &Document, dict: &Dictionary) -> bool {
    PROXY_ENTRIES.iter().any(|key| {
        dict.get_by_name(&Name::new(*key))
            .is_some_and(|entry| document.resolve(entry) != Object::Null)
    })
}

/// The file specifications of what an `XObject` stands in for: Table 95's `/F`, and that of each OPI
/// dictionary (Tables 406 and 407) in Table 405's version dictionary.
fn files(document: &Document, dict: &Dictionary) -> Vec<Object> {
    let file_of = |entry: &Object| {
        let entry = document.resolve(entry);
        entry.as_dict().and_then(|entry| entry.get("F")).cloned()
    };
    let mut out: Vec<Object> = dict.get("Ref").and_then(file_of).into_iter().collect();
    let versions = document.get_key(dict, "OPI");
    let versions = versions.as_dict().into_iter().flat_map(Dictionary::iter);
    out.extend(versions.filter_map(|(_, version)| file_of(version)));
    out
}

/// The `XObject`s of `applied` that lost their entry, each once: the forms and images the removal wrote
/// again, and those the annotations it took are drawn through.
fn cut(document: &Document, applied: &[AppliedPage]) -> Vec<ObjectId> {
    let mut ids: Vec<ObjectId> = Vec::new();
    for page in applied {
        ids.extend(page.forms.iter().map(|form| form.id));
        ids.extend(page.images.iter().map(|image| image.id));
        for (_, annotation) in named::taken(document, page) {
            let Some(annotation) = annotation.as_dict() else {
                continue;
            };
            for look in ["AP", "MK"].iter().filter_map(|key| annotation.get(key)) {
                ids.extend(kept::reached_from(document, look));
            }
        }
    }
    ids.sort_by_key(|id| (id.number, id.generation));
    ids.dedup();
    ids
}

/// What the report says of the files the marked content stood in for.
#[derive(Default)]
pub(super) struct Origins {
    /// Each file still in the written one, for the sentence of what something else reaches.
    pub(super) still: Vec<String>,
    /// Each file that went.
    pub(super) went: Vec<String>,
    /// A whole sentence for each file beside this one.
    pub(super) beside: Vec<String>,
}

/// The files that the `XObject`s of `applied` stood in for, by what became of each. `written` answers
/// whether the output carries an object unchanged.
pub(super) fn origins(
    document: &Document,
    applied: &[AppliedPage],
    written: &dyn Fn(ObjectId) -> bool,
) -> Origins {
    let mut out = Origins::default();
    let mut said: HashSet<String> = HashSet::new();
    for id in cut(document, applied) {
        let object = document.get(id);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        for file in files(document, dict) {
            let name = traces::file_named(document, &file).map_or_else(
                || "a file with no name".to_owned(),
                |name| format!("the file \"{name}\""),
            );
            let stood = format!("{name}, which object {} was drawn in place of", id.number);
            if !said.insert(stood.clone()) {
                continue;
            }
            let specification = document.resolve(&file);
            let is_held = specification
                .as_dict()
                .is_some_and(|file| document.get_key(file, "EF").as_dict().is_some());
            let held: Vec<String> = traces::reached(document, vec![file])
                .into_iter()
                .filter(|id| written(*id))
                .map(|id| format!("{} {} R", id.number, id.generation))
                .collect();
            if !is_held {
                out.beside.push(format!(
                    "§12.5.6.23 and §8.10.4: what was marked may also be in {stood}. It is another \
                     file, which this redaction did not change. A reader that has it can no longer \
                     draw it here"
                ));
            } else if held.is_empty() {
                out.went.push(format!("{stood}, went with it"));
            } else {
                out.still
                    .push(format!("{stood}, is still written in {}", held.join(", ")));
            }
        }
    }
    out
}

/// A sentence for each way the document says where the content of `page`, the page `number`, was made
/// from: a named page of its own that it was copied from, and the Web.
pub(super) fn sources_of_the_page(
    document: &Document,
    catalog: &Dictionary,
    page: &Dictionary,
    number: usize,
) -> Vec<String> {
    let names = document.get_key(catalog, "Names");
    let has = |keys: [&str; 2]| {
        names
            .as_dict()
            .is_some_and(|names| keys.iter().any(|key| names.get(key).is_some()))
    };
    let mut out = Vec::new();
    // Table 31's `/TemplateInstantiated`.
    if let Some(origin) = document.get_key(page, "TemplateInstantiated").as_name()
        && has(["Templates", "Pages"])
    {
        out.push(format!(
            "§12.5.6.23 and §12.7.7: page {number} was made from the named page \"{}\", which may \
             still be in this file, out of sight, with what was marked",
            String::from_utf8_lossy(origin.as_bytes())
        ));
    }
    // §14.10.6: the page's `/ID` finds its content set, whose source has an address.
    if matches!(document.get_key(page, "ID"), Object::String(_)) && has(["IDS", "URLS"]) {
        out.push(format!(
            "§12.5.6.23 and §14.10: page {number} was captured from the Web, and this file still \
             says from which address, where what was marked may still be read"
        ));
    }
    out
}
