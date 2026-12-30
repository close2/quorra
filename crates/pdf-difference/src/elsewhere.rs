//! What changed that no page shows: scripts, attachments, titles, the values of fields, and
//! whatever else the objects say without a rule here naming it.
//!
//! **Every changed object is accounted for.** It is seen on a page, or it is part of something named
//! below, or it is counted in [`Elsewhere::Unnamed`]. The [`Ledger`] holds which, so that a change
//! nobody thought of is said to be there rather than passed over (ADR 11103, point 5).

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Page;
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, text_string};

use crate::budget::Budget;
use crate::pages::Matched;
use crate::plan::met_from;
use crate::reach::Reach;

/// Most of a kind that is named one by one. A strangers' file decides how many there are.
const MOST_NAMED: usize = 256;

/// Most characters of a value or a name that are quoted.
const MOST_QUOTED: usize = 512;

/// How deep a tree of names or of fields is followed.
const DEEPEST_TREE: usize = 64;

/// What became of something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhatHappened {
    /// The later version has it and the earlier has not.
    Added,
    /// The earlier version has it and the later has not.
    Removed,
    /// Both have it, and it is another.
    Changed,
}

impl WhatHappened {
    fn of(was: bool, is: bool) -> Self {
        match (was, is) {
            (false, _) => Self::Added,
            (true, false) => Self::Removed,
            (true, true) => Self::Changed,
        }
    }
}

/// An entry of the document's own description (ISO 32000-2 §14.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Property {
    /// Table 349's `/Title`.
    Title,
    /// Table 349's `/Author`.
    Author,
    /// Table 349's `/Subject`.
    Subject,
    /// Table 349's `/Keywords`.
    Keywords,
    /// §14.3.2's metadata stream, in something besides the date it was written.
    Metadata,
    /// Another entry of the document information dictionary, by its key.
    Other(String),
}

/// Something that changed and has no place on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Elsewhere {
    /// A script: what runs when the document opens, a page is turned or a field is touched.
    Script(WhatHappened),
    /// Another act the document asks for by itself or on a click: a page to open on, an address.
    Action(WhatHappened),
    /// A file inside the document, by its name.
    Attachment {
        /// The name it is filed under.
        name: String,
        /// What became of it.
        happened: WhatHappened,
    },
    /// An entry of the document's description.
    Property {
        /// Which.
        which: Property,
        /// What it said, where it stood there as text.
        was: Option<String>,
        /// What it says.
        is: Option<String>,
    },
    /// The value of a form's field. Whether its box shows it is another question: where no
    /// [`crate::Place`] lies on [`Self::FieldValue::boxes`], the field says one thing and shows
    /// another.
    FieldValue {
        /// The field's full name (§12.7.4.2).
        name: String,
        /// The value it had.
        was: Option<String>,
        /// The value it has.
        is: Option<String>,
        /// The boxes that show it, each with the later version's page it is on.
        boxes: Vec<(ObjectId, Option<usize>)>,
    },
    /// A signature field that held a signature and holds none, or is gone.
    SignatureTakenOut {
        /// The field's full name.
        name: String,
    },
    /// An annotation that was put on a page, taken off or changed, whether or not it can be seen.
    ///
    /// A [`crate::Place`] that names the same object is this one, seen.
    Annotation {
        /// The annotation.
        object: ObjectId,
        /// Its `/Subtype`.
        subtype: String,
        /// Its page, in the later version, or in the earlier one where it was taken off.
        page: Option<usize>,
        /// What became of it.
        happened: WhatHappened,
    },
    /// Which layers are shown changed, and no page shows a layer.
    Layers,
    /// Something changed that no rule names. It is not said to be harmless.
    Unnamed {
        /// How many objects changed that nothing else here accounts for.
        objects: usize,
        /// The entries of the document that lead to a change, by key: `Catalog/PageMode`.
        entries: Vec<String>,
    },
}

/// The two versions.
#[derive(Clone, Copy)]
pub(crate) struct Versions<'a> {
    pub(crate) was: &'a Document,
    pub(crate) is: &'a Document,
}

/// What of the changed objects is accounted for, and by what.
pub(crate) struct Ledger<'a> {
    versions: Versions<'a>,
    changed: &'a BTreeSet<u32>,
    pages: BTreeSet<ObjectId>,
    budget: &'a Budget,
    claimed: BTreeSet<u32>,
    found: Vec<Elsewhere>,
    entries: BTreeSet<String>,
    objects: usize,
}

/// The pages of both versions and what is drawn on them.
pub(crate) struct Pages<'a> {
    pub(crate) was: &'a [Option<Page>],
    pub(crate) is: &'a [Option<Page>],
    pub(crate) before: &'a Reach,
    pub(crate) after: &'a Reach,
    pub(crate) matched: &'a Matched,
}

impl<'a> Ledger<'a> {
    pub(crate) fn new(
        versions: Versions<'a>,
        changed: &'a BTreeSet<u32>,
        pages: BTreeSet<ObjectId>,
        budget: &'a Budget,
    ) -> Self {
        Self {
            versions,
            changed,
            pages,
            budget,
            claimed: BTreeSet::new(),
            found: Vec::new(),
            entries: BTreeSet::new(),
            objects: 0,
        }
    }

    pub(crate) fn into_found(mut self) -> Vec<Elsewhere> {
        if self.objects > 0 || !self.entries.is_empty() {
            self.found.push(Elsewhere::Unnamed {
                objects: self.objects,
                entries: self.entries.into_iter().take(MOST_NAMED).collect(),
            });
        }
        self.found
    }

    /// Whether what `value` leads to in either version is not the same, and the changed objects
    /// met on the way. `each` sees every dictionary there, of the version it changed to.
    fn follow(
        &self,
        was: Option<&Object>,
        is: Option<&Object>,
        each: &mut dyn FnMut(&Object),
    ) -> Option<BTreeSet<u32>> {
        let null = Object::Null;
        let mut met = met_from(
            self.versions.is,
            is.unwrap_or(&null),
            self.changed,
            &self.pages,
            self.budget,
            each,
        );
        met.extend(met_from(
            self.versions.was,
            was.unwrap_or(&null),
            self.changed,
            &self.pages,
            self.budget,
            each,
        ));
        (was != is || !met.is_empty()).then_some(met)
    }

    /// Accounts for what two values lead to, and says whether they differ.
    fn claim(&mut self, was: Option<&Object>, is: Option<&Object>) -> bool {
        let met = self.follow(was, is, &mut |_| {});
        let differ = met.is_some();
        self.claimed.extend(met.unwrap_or_default());
        differ
    }

    fn claim_object(&mut self, value: Option<&Object>) {
        self.claimed
            .extend(value.and_then(Object::as_reference).map(|id| id.number));
    }

    fn push(&mut self, found: Elsewhere) {
        if self.found.len() < MOST_NAMED.saturating_mul(4) {
            self.found.push(found);
        } else {
            self.entries.insert("More".to_owned());
        }
    }

    fn catalogs(&self) -> (Dictionary, Dictionary) {
        (
            self.versions.was.catalog().unwrap_or_default(),
            self.versions.is.catalog().unwrap_or_default(),
        )
    }

    /// Whether another set of layers may be shown (ISO 32000-2 §8.11.4.2).
    pub(crate) fn layers_changed(&mut self) -> bool {
        let (was, is) = self.catalogs();
        self.claim(was.get("OCProperties"), is.get("OCProperties"))
    }

    /// Whether what a form's fields are drawn from where they state none of their own is another
    /// (§12.7.3, Table 224).
    pub(crate) fn form_defaults_changed(&mut self) -> bool {
        let (was, is) = self.forms();
        let mut changed = false;
        for key in ["DR", "DA", "Q", "NeedAppearances"] {
            changed |= self.claim(was.get(key), is.get(key));
        }
        changed
    }

    fn forms(&self) -> (Dictionary, Dictionary) {
        let form = |document: &Document| {
            document
                .catalog()
                .ok()
                .and_then(|catalog| document.get_key(&catalog, "AcroForm").as_dict().cloned())
                .unwrap_or_default()
        };
        (form(self.versions.was), form(self.versions.is))
    }

    /// An act, or a script, that `was` and `is` lead to.
    fn act(&mut self, was: Option<&Object>, is: Option<&Object>) {
        let mut runs = false;
        let Some(met) = self.follow(was, is, &mut |value| {
            runs |= value.as_dict().is_some_and(|dict| {
                dict.get("JS").is_some()
                    || dict
                        .get("S")
                        .and_then(Object::as_name)
                        .is_some_and(|name| name.as_bytes() == b"JavaScript")
            });
        }) else {
            return;
        };
        self.claimed.extend(met);
        let happened = WhatHappened::of(was.is_some(), is.is_some());
        self.push(if runs {
            Elsewhere::Script(happened)
        } else {
            Elsewhere::Action(happened)
        });
    }
}

/// Accounts for every changed object that no page shows, and leaves the rest as unnamed.
pub(crate) fn collect(ledger: &mut Ledger<'_>, pages: &Pages<'_>, quiet: &BTreeSet<u32>) {
    of_the_trailer(ledger);
    of_the_catalog(ledger, pages, quiet);
    of_the_form(ledger, pages);
    of_the_page_tree(ledger, pages);
    of_the_pages(ledger, pages);
    of_the_annotations(ledger, pages, quiet);
    ledger.objects = ledger
        .changed
        .iter()
        .filter(|number| {
            !(quiet.contains(number)
                || ledger.claimed.contains(number)
                || pages.before.seen.contains(number)
                || pages.after.seen.contains(number))
        })
        .count();
}

/// The keys of two dictionaries, as they stand: two that no text can hold are still two.
fn keys(was: &Dictionary, is: &Dictionary) -> BTreeSet<Name> {
    was.iter()
        .chain(is.iter())
        .map(|(key, _)| key.clone())
        .collect()
}

/// The keys whose values two dictionaries do not state alike.
fn keys_that_differ(was: &Dictionary, is: &Dictionary) -> Vec<Name> {
    keys(was, is)
        .into_iter()
        .filter(|key| was.get_by_name(key) != is.get_by_name(key))
        .collect()
}

/// A name as it is said to a person.
fn said(name: &Name) -> String {
    cut(&String::from_utf8_lossy(name.as_bytes()))
}

fn of_the_trailer(ledger: &mut Ledger<'_>) {
    let Versions { was, is } = ledger.versions;
    let (before, after) = (was.trailer(), is.trailer());
    ledger.claim_object(before.get("Root"));
    ledger.claim_object(after.get("Root"));
    if before.get("Encrypt") != after.get("Encrypt") {
        ledger.entries.insert("Trailer/Encrypt".to_owned());
    }
    ledger.claim_object(before.get("Info"));
    ledger.claim_object(after.get("Info"));
    let info = |document: &Document| {
        document
            .get_key(document.trailer(), "Info")
            .as_dict()
            .cloned()
            .unwrap_or_default()
    };
    let (before, after) = (info(was), info(is));
    for name in keys(&before, &after) {
        let key = said(&name);
        // When it was changed, and with what, says nothing of what was changed.
        if matches!(key.as_str(), "ModDate" | "Producer") {
            continue;
        }
        let (old, new) = (
            before
                .get_by_name(&name)
                .map_or(Object::Null, |value| was.resolve(value)),
            after
                .get_by_name(&name)
                .map_or(Object::Null, |value| is.resolve(value)),
        );
        if old == new {
            continue;
        }
        ledger.push(Elsewhere::Property {
            was: quoted(was, &old),
            is: quoted(is, &new),
            which: match key.as_str() {
                "Title" => Property::Title,
                "Author" => Property::Author,
                "Subject" => Property::Subject,
                "Keywords" => Property::Keywords,
                _ => Property::Other(key),
            },
        });
    }
}

fn of_the_catalog(ledger: &mut Ledger<'_>, pages: &Pages<'_>, quiet: &BTreeSet<u32>) {
    let (was, is) = ledger.catalogs();
    for name in keys(&was, &is) {
        let key = said(&name);
        let (before, after) = (was.get_by_name(&name), is.get_by_name(&name));
        match key.as_str() {
            // Looked at by themselves, or how the file is written, or part of what a later signer
            // adds (ISO 32000-2 §12.8.4.3's store, and §7.12's note of who extended the format).
            "Pages" | "AcroForm" | "Version" | "Type" => {}
            "DSS" | "Extensions" | "Perms" => {
                ledger.claim(before, after);
            }
            "OCProperties" => {
                let on_a_page = pages.before.has_layers || pages.after.has_layers;
                if ledger.claim(before, after) && !on_a_page {
                    ledger.push(Elsewhere::Layers);
                }
            }
            "OpenAction" | "AA" => ledger.act(before, after),
            "Names" => of_the_names(ledger, before, after),
            "Metadata" => {
                let number = |value: Option<&Object>| value.and_then(Object::as_reference);
                let is_only_a_date = number(after).is_some_and(|id| quiet.contains(&id.number));
                if ledger.claim(before, after) && !is_only_a_date {
                    ledger.push(Elsewhere::Property {
                        which: Property::Metadata,
                        was: None,
                        is: None,
                    });
                }
            }
            _ => {
                if ledger.claim(before, after) {
                    ledger.entries.insert(format!("Catalog/{key}"));
                }
            }
        }
    }
}

/// The catalog's `/Names` (§7.7.4), each of whose trees is a population of its own.
fn of_the_names(ledger: &mut Ledger<'_>, was: Option<&Object>, is: Option<&Object>) {
    ledger.claim_object(was);
    ledger.claim_object(is);
    let dict = |document: &Document, value: Option<&Object>| {
        value
            .and_then(|value| document.resolve(value).as_dict().cloned())
            .unwrap_or_default()
    };
    let (was, is) = (dict(ledger.versions.was, was), dict(ledger.versions.is, is));
    for name in keys(&was, &is) {
        let key = said(&name);
        let (before, after) = (was.get_by_name(&name), is.get_by_name(&name));
        match key.as_str() {
            "JavaScript" => ledger.act(before, after),
            "EmbeddedFiles" => {
                let filed = |document: &Document, value: Option<&Object>, budget: &Budget| {
                    let mut found = BTreeMap::new();
                    if let Some(value) = value {
                        leaves(document, value, DEEPEST_TREE, budget, &mut found);
                    }
                    found
                };
                let old = filed(ledger.versions.was, before, ledger.budget);
                let new = filed(ledger.versions.is, after, ledger.budget);
                let names: BTreeSet<&Vec<u8>> = old.keys().chain(new.keys()).collect();
                let mut found = false;
                for name in names {
                    let (before, after) = (old.get(name), new.get(name));
                    if ledger.claim(before, after) {
                        found = true;
                        ledger.push(Elsewhere::Attachment {
                            name: cut(&text_string(name)),
                            happened: WhatHappened::of(before.is_some(), after.is_some()),
                        });
                    }
                }
                // The tree's own nodes, once its leaves are told. A tree that changed in no leaf
                // is not a file put in or taken out.
                if ledger.claim(before, after) && !found {
                    ledger.entries.insert("Names/EmbeddedFiles".to_owned());
                }
            }
            _ => {
                if ledger.claim(before, after) {
                    ledger.entries.insert(format!("Names/{key}"));
                }
            }
        }
    }
}

/// The leaves of a name tree (§7.9.6): each key with the value it is filed with.
fn leaves(
    document: &Document,
    node: &Object,
    depth: usize,
    budget: &Budget,
    into: &mut BTreeMap<Vec<u8>, Object>,
) {
    let node = document.resolve(node);
    let Some(dict) = node.as_dict().filter(|_| depth > 0 && budget.step()) else {
        return;
    };
    if let Some(names) = document.get_key(dict, "Names").as_array() {
        for pair in names.as_chunks::<2>().0 {
            let [key, value] = pair;
            if let Some(key) = document.resolve(key).as_string()
                && budget.step()
            {
                into.insert(key.to_vec(), value.clone());
            }
        }
    }
    if let Some(kids) = document.get_key(dict, "Kids").as_array() {
        for kid in kids {
            leaves(document, kid, depth.saturating_sub(1), budget, into);
        }
    }
}

/// One field that can hold a value.
struct Field {
    value: Object,
    is_a_signature: bool,
    boxes: Vec<ObjectId>,
}

fn of_the_form(ledger: &mut Ledger<'_>, pages: &Pages<'_>) {
    let Versions { was, is } = ledger.versions;
    let (form_was, form_is) = ledger.forms();
    let (before, after) = ledger.catalogs();
    ledger.claim_object(before.get("AcroForm"));
    ledger.claim_object(after.get("AcroForm"));
    for name in keys_that_differ(&form_was, &form_is) {
        let key = said(&name);
        if !matches!(
            key.as_str(),
            "Fields" | "SigFlags" | "DR" | "DA" | "Q" | "NeedAppearances"
        ) {
            ledger.claim(form_was.get_by_name(&name), form_is.get_by_name(&name));
            ledger.entries.insert(format!("AcroForm/{key}"));
        }
    }
    let old = fields(was, &form_was, ledger.budget);
    let new = fields(is, &form_is, ledger.budget);
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        let (before, after) = (old.get(name), new.get(name));
        if before.or(after).is_some_and(|field| field.is_a_signature) {
            let holds = |field: Option<&Field>| field.is_some_and(|field| !field.value.is_null());
            if holds(before) && !holds(after) {
                ledger.push(Elsewhere::SignatureTakenOut { name: cut(name) });
            }
            continue;
        }
        let null = Object::Null;
        let value =
            |field: Option<&'_ Field>| field.map_or(null.clone(), |field| field.value.clone());
        let (then, now) = (value(before), value(after));
        if was.resolve(&then) == is.resolve(&now) {
            continue;
        }
        ledger.claim(Some(&then), Some(&now));
        ledger.push(Elsewhere::FieldValue {
            name: cut(name),
            was: quoted(was, &was.resolve(&then)),
            is: quoted(is, &is.resolve(&now)),
            boxes: after
                .or(before)
                .into_iter()
                .flat_map(|field| &field.boxes)
                .map(|id| (*id, pages.after.annotations.get(&id.number).copied()))
                .collect(),
        });
    }
}

/// The fields of a form by their full names, each with the value it has or inherits (§12.7.4.1).
fn fields(document: &Document, form: &Dictionary, budget: &Budget) -> BTreeMap<String, Field> {
    struct Above {
        name: String,
        value: Object,
        is_a_signature: bool,
        depth: usize,
    }
    let mut fields: BTreeMap<String, Field> = BTreeMap::new();
    let mut waiting: Vec<(Object, Above)> = Vec::new();
    let roots = document.get_key(form, "Fields");
    for root in roots.as_array().unwrap_or_default() {
        waiting.push((
            root.clone(),
            Above {
                name: String::new(),
                value: Object::Null,
                is_a_signature: false,
                depth: DEEPEST_TREE,
            },
        ));
    }
    while let Some((node, above)) = waiting.pop() {
        if above.depth == 0 || !budget.step() {
            continue;
        }
        let Some(dict) = document.resolve(&node).as_dict().cloned() else {
            continue;
        };
        let own = document.get_key(&dict, "T").as_string().map(text_string);
        let name = match (above.name.as_str(), own.as_deref()) {
            (above, None) => above.to_owned(),
            ("", Some(own)) => own.to_owned(),
            (above, Some(own)) => format!("{above}.{own}"),
        };
        let value = dict.get("V").cloned().unwrap_or(above.value);
        let is_a_signature = document
            .get_key(&dict, "FT")
            .as_name()
            .map_or(above.is_a_signature, |name| name.as_bytes() == b"Sig");
        let kids = document.get_key(&dict, "Kids");
        let kids = kids.as_array().unwrap_or_default();
        let id = node.as_reference();
        if own.is_some() || kids.is_empty() {
            let field = fields.entry(name.clone()).or_insert(Field {
                value: value.clone(),
                is_a_signature,
                boxes: Vec::new(),
            });
            if kids.is_empty() {
                field.boxes.extend(id);
            }
        }
        for kid in kids {
            waiting.push((
                kid.clone(),
                Above {
                    name: name.clone(),
                    value: value.clone(),
                    is_a_signature,
                    depth: above.depth.saturating_sub(1),
                },
            ));
        }
    }
    fields
}

/// The nodes above the pages (§7.7.3.2). What they state for a page is compared with the page.
fn of_the_page_tree(ledger: &mut Ledger<'_>, pages: &Pages<'_>) {
    let mut nodes: [BTreeMap<u32, Dictionary>; 2] = [BTreeMap::new(), BTreeMap::new()];
    let Versions { was, is } = ledger.versions;
    for (nodes, (document, pages)) in nodes.iter_mut().zip([(was, pages.was), (is, pages.is)]) {
        for page in pages.iter().flatten() {
            let mut above = page.dict.get("Parent").and_then(Object::as_reference);
            for _ in 0..DEEPEST_TREE {
                let Some(id) = above.filter(|id| !nodes.contains_key(&id.number)) else {
                    break;
                };
                if !ledger.budget.step() {
                    break;
                }
                let Some(dict) = document.get(id).as_dict().cloned() else {
                    break;
                };
                above = dict.get("Parent").and_then(Object::as_reference);
                nodes.insert(id.number, dict);
            }
        }
    }
    let [before, after] = nodes;
    ledger.claimed.extend(before.keys().chain(after.keys()));
    for (number, dict) in &after {
        let Some(old) = before
            .get(number)
            .filter(|_| ledger.changed.contains(number))
        else {
            continue;
        };
        for name in keys_that_differ(old, dict) {
            let key = said(&name);
            if !matches!(
                key.as_str(),
                "Kids" | "Count" | "Parent" | "Resources" | "MediaBox" | "CropBox" | "Rotate"
            ) {
                ledger.claim(old.get_by_name(&name), dict.get_by_name(&name));
                ledger.entries.insert(format!("Pages/{key}"));
            }
        }
    }
}

/// What a page's own object states that its picture does not show.
fn of_the_pages(ledger: &mut Ledger<'_>, pages: &Pages<'_>) {
    ledger.claimed.extend(
        pages
            .was
            .iter()
            .chain(pages.is)
            .flatten()
            .filter_map(|page| page.id)
            .map(|id| id.number),
    );
    for pair in &pages.matched.both {
        let (Some(Some(old)), Some(Some(new))) = (pages.was.get(pair.was), pages.is.get(pair.is))
        else {
            continue;
        };
        for name in keys_that_differ(&old.dict, &new.dict) {
            let key = said(&name);
            match key.as_str() {
                // Compared as they are drawn, or where the page hangs, or about its making.
                "Annots" | "Contents" | "Group" | "OutputIntents" | "Resources" | "MediaBox"
                | "CropBox" | "BleedBox" | "TrimBox" | "ArtBox" | "Rotate" | "UserUnit"
                | "Parent" | "Type" | "LastModified" | "StructParents" | "Tabs" => {}
                "AA" => ledger.act(old.dict.get("AA"), new.dict.get("AA")),
                _ => {
                    ledger.claim(old.dict.get_by_name(&name), new.dict.get_by_name(&name));
                    ledger.entries.insert(format!("Page/{key}"));
                }
            }
        }
    }
}

/// The annotations put on, taken off and changed.
fn of_the_annotations(ledger: &mut Ledger<'_>, pages: &Pages<'_>, quiet: &BTreeSet<u32>) {
    let Versions { was, is } = ledger.versions;
    let numbers: BTreeSet<u32> = pages
        .before
        .annotations
        .keys()
        .chain(pages.after.annotations.keys())
        .copied()
        .collect();
    for number in numbers {
        if !ledger.budget.step() {
            return;
        }
        let on = |reach: &Reach| reach.annotations.get(&number).copied();
        let (before, after) = (on(pages.before), on(pages.after));
        // One untouched may still lead to what was touched, but its own entries stand.
        let dict = |document: &Document| {
            document
                .get(document.defined_id(number))
                .as_dict()
                .cloned()
                .unwrap_or_default()
        };
        let old = before.map_or_else(Default::default, |_| dict(was));
        let new = after.map_or_else(Default::default, |_| dict(is));
        for key in ["A", "AA", "PA", "Dest"] {
            if old.get(key).is_some() || new.get(key).is_some() {
                ledger.act(old.get(key), new.get(key));
            }
        }
        let holds_a_file = old.get("FS").is_some() || new.get("FS").is_some();
        let other_file = holds_a_file && ledger.claim(old.get("FS"), new.get("FS"));
        let moved_on_or_off = before.is_some() != after.is_some();
        let another = ledger.changed.contains(&number)
            && keys_that_differ(&old, &new)
                .iter()
                .any(|key| !is_told_otherwise(&said(key)));
        let is_a_later_signers = quiet.contains(&number);
        if (moved_on_or_off || another || other_file) && !is_a_later_signers {
            let shown = if after.is_some() { &new } else { &old };
            ledger.push(Elsewhere::Annotation {
                object: if after.is_some() { is } else { was }.defined_id(number),
                subtype: shown
                    .get("Subtype")
                    .and_then(Object::as_name)
                    .map_or_else(String::new, said),
                page: after.or(before),
                happened: WhatHappened::of(before.is_some(), after.is_some()),
            });
        }
    }
}

/// Whether an entry of an annotation that changed is told by the page's picture, by the field's
/// value or by an act, or says only where the annotation hangs and when it was written.
fn is_told_otherwise(key: &str) -> bool {
    matches!(
        key,
        "AP" | "AS"
            | "Rect"
            | "V"
            | "A"
            | "AA"
            | "PA"
            | "Dest"
            | "M"
            | "P"
            | "Parent"
            | "NM"
            | "StructParent"
            | "Kids"
    )
}

/// A value as a person may be shown it, where it is text, a name or a list of them.
fn quoted(document: &Document, value: &Object) -> Option<String> {
    match value {
        Object::Null => None,
        Object::Array(values) => Some(cut(&values
            .iter()
            .take(MOST_NAMED)
            .filter_map(|value| single(&document.resolve(value)))
            .collect::<Vec<_>>()
            .join(", "))),
        value => single(value),
    }
}

fn single(value: &Object) -> Option<String> {
    if let Some(bytes) = value.as_string() {
        return Some(cut(&text_string(bytes)));
    }
    if let Some(name) = value.as_name() {
        return Some(said(name));
    }
    value.as_number().map(|number| number.to_string())
}

fn cut(text: &str) -> String {
    text.chars().take(MOST_QUOTED).collect()
}
