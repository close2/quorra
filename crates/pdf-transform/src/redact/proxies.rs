//! What an `XObject` stands in for, and where else what a page shows can be had from: ISO 32000-2
//! §8.10.4's reference `XObject`s, §14.11.7's OPI proxies, §12.7.7's named pages, §14.10's Web
//! Capture and §14.11.4's separations (§12.5.6.23, ADRs 10678 and 10702).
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

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use pdf_model::Pages;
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
/// again, those the annotations it took are drawn through, and those the characters it took are drawn
/// with (§9.6.4).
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
        // The description of a character taken is not written again, and what it draws stays whole.
        ids.extend(page.names.left.drawn_by_glyphs(document));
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
                let here = if written(id) {
                    "may still draw it where that object is used"
                } else {
                    "can no longer draw it here"
                };
                out.beside.push(format!(
                    "§12.5.6.23 and §8.10.4: what was marked may also be in {stood}. It is another \
                     file, which this redaction did not change. A reader that has it {here}"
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

/// Where the document says that the content of redacted pages was made from, with the pages of which it
/// says so.
#[derive(Default)]
pub(super) struct Sources {
    /// By the name of the named page they were copied from (§12.7.7).
    templates: BTreeMap<Vec<u8>, BTreeSet<usize>>,
    /// Those captured from the Web (§14.10).
    captured: BTreeSet<usize>,
    /// Those that are one separation of a page, with every separation of it (§14.11.4).
    separated: BTreeMap<usize, Vec<ObjectId>>,
}

impl Sources {
    /// Adds what the document says of `page`, the page `number`.
    pub(super) fn add(
        &mut self,
        document: &Document,
        catalog: &Dictionary,
        (page, number): (&Dictionary, usize),
    ) {
        let names = document.get_key(catalog, "Names");
        let has = |keys: [&str; 2]| {
            names
                .as_dict()
                .is_some_and(|names| keys.iter().any(|key| names.get(key).is_some()))
        };
        // Table 31's `/TemplateInstantiated`.
        if let Some(origin) = document.get_key(page, "TemplateInstantiated").as_name()
            && has(["Templates", "Pages"])
        {
            let pages = self.templates.entry(origin.as_bytes().to_vec());
            pages.or_default().insert(number);
        }
        // §14.10.6: the page's `/ID` finds its content set, whose source has an address.
        if matches!(document.get_key(page, "ID"), Object::String(_)) && has(["IDS", "URLS"]) {
            self.captured.insert(number);
        }
        let separation = document.get_key(page, "SeparationInfo");
        let plates = separation
            .as_dict()
            .map(|separation| document.get_key(separation, "Pages"));
        if let Some(plates) = plates.as_ref().and_then(Object::as_array) {
            let plates = plates.iter().filter_map(Object::as_reference);
            let plates = plates.map(|id| document.place_of(id).0).collect();
            self.separated.insert(number, plates);
        }
    }

    /// One sentence for all the pages of which the same is said, and the page where it is one. `is_redacted`
    /// answers whether a page lost what was marked on it.
    pub(super) fn said(
        &self,
        document: &Document,
        is_redacted: &dyn Fn(usize) -> bool,
    ) -> Vec<(Option<usize>, String)> {
        let one = |pages: &BTreeSet<usize>| pages.first().filter(|_| pages.len() == 1).copied();
        let of = |pages: &BTreeSet<usize>| {
            let verb = if pages.len() == 1 { "was" } else { "were" };
            (kept::pages(pages), verb)
        };
        let mut out = Vec::new();
        for (origin, pages) in &self.templates {
            let (on, verb) = of(pages);
            let line = format!(
                "§12.5.6.23 and §12.7.7: {on} {verb} made from the named page \"{}\", which may still \
                 be in this file, out of sight, with what was marked",
                String::from_utf8_lossy(origin)
            );
            out.push((one(pages), line));
        }
        if !self.captured.is_empty() {
            let (on, verb) = of(&self.captured);
            let line = format!(
                "§12.5.6.23 and §14.10: {on} {verb} captured from the Web, and this file still says \
                 from which address, where what was marked may still be read"
            );
            out.push((one(&self.captured), line));
        }
        out.extend(self.separations_said(document, is_redacted));
        out
    }

    /// The sentence that names the other separations of redacted pages, where no region is on them.
    fn separations_said(
        &self,
        document: &Document,
        is_redacted: &dyn Fn(usize) -> bool,
    ) -> Option<(Option<usize>, String)> {
        if self.separated.is_empty() {
            return None;
        }
        let pages = Pages::new(document);
        let numbers: HashMap<ObjectId, usize> = (0..pages.len())
            .filter_map(|index| {
                let id = pages.get(index)?.id?;
                Some((document.place_of(id).0, index.saturating_add(1)))
            })
            .collect();
        let mut marked = BTreeSet::new();
        let mut unmarked = BTreeSet::new();
        for (number, plates) in &self.separated {
            let plates = plates.iter().filter_map(|id| numbers.get(id).copied());
            let others: Vec<usize> = plates.filter(|plate| !is_redacted(*plate)).collect();
            if !others.is_empty() {
                marked.insert(*number);
                unmarked.extend(others);
            }
        }
        (!unmarked.is_empty()).then(|| {
            let print = if unmarked.len() == 1 {
                "which prints the same page in another ink and was"
            } else {
                "which print the same page in other inks and were"
            };
            let line = format!(
                "§12.5.6.23 and §14.11.4: this file has a page for each ink of a printed page. What was \
                 marked on {} may also be on {}, {print} not marked. Mark the same place there",
                kept::pages(&marked),
                kept::pages(&unmarked)
            );
            (marked.first().filter(|_| marked.len() == 1).copied(), line)
        })
    }
}
