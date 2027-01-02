//! What still names a page an update takes out, counted, and the one referrer the standard says
//! how to change back (ADR 7469).
//!
//! ISO 32000-2 §12.3.2.2 makes a destination's page "an indirect reference to a page object", and
//! an update frees the page object it deletes (§7.5.6). From then on every destination that named
//! it names nothing, and §7.3.10 says what a reader makes of that:
//!
//! > An indirect reference to an undefined object shall not be considered an error by a PDF
//! > processor; it shall be treated as a reference to the null object.
//!
//! So the referrers are **kept and counted**, not removed and not pointed somewhere else. An
//! outline item is Table 151's `/Title` as well as its destination, and taking it out would
//! rebuild a chain of `/Prev`, `/Next` and `/Count` the producer wrote, to lose a heading a person
//! may still want to read; pointing a destination at a neighbouring page would state a view no
//! producer specified, which is an invented mark in everything but name. A destination left
//! naming nothing is what §7.3.10 tells every reader how to read, and it is what `pages --delete`
//! writes for the same page by the same clause. What is owed is that it is said: RFC 0002
//! section 6.1 has a destination that points out of the output "dropped with a warning ... not
//! silently", so every referrer is counted by kind.
//!
//! **One referrer the standard tells a processor how to change back.** §12.5.6.5's Table 176 gives
//! `/PA` as
//!
//! > A URI action (see 12.6.4.8, "URI actions") formerly associated with this annotation. When a
//! > PDF processor changes an annotation from a URI (12.6.4.8, "URI actions") to a go-to action
//! > (12.6.4.2, "Go-To actions"), it may use this entry to save the data from the original URI
//! > action so that it can be changed back in case the target page for the go-to action is
//! > subsequently deleted.
//!
//! which is this case named outright. A link annotation whose destination named the deleted page
//! and which keeps such an action is given it back as its `/A`, and its `/Dest` goes, since
//! Table 176 does not permit `/Dest` beside `/A`. The action is the producer's own, so nothing is
//! invented. An annotation written directly into its page's `/Annots` is not an object an update
//! can replace by itself, so it is counted with the nulls and the warning says so.
//!
//! **And the fields whose every widget was on the page.** §12.7.4.1's tree is the document's, so
//! a field whose widgets all sat on the deleted page stays in `/AcroForm /Fields`, value and all,
//! with nothing on any page to show or fill it. `doc/questions/A1227`'s rule — a field crosses
//! where one of its widgets sits on a page the output holds — is what a rewrite applies; an
//! update replaces no field (it would rewrite `/Fields` and every ancestor's `/Kids`), so each
//! such field is named instead, through the same walk the rewrite prunes with.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use crate::Warning;
use crate::form_subset::{FormFields, FormSubset};
use crate::merge::{catalog_dests, printable, tree_entries};

/// How deep an outline is walked: the parser's own nesting bound, `MAX_DEPTH`'s reason.
const MAX_DEPTH: usize = 257;

/// Every referrer to one page an update takes out.
#[derive(Debug, Default)]
pub(super) struct Referrers {
    /// Annotations on the pages that stay whose destination named the page, left naming null.
    annotations: usize,
    /// Of those, the ones written directly into `/Annots`, whose `/PA` could not be restored.
    direct_with_pa: usize,
    /// Outline items whose destination named the page.
    outline: usize,
    /// §12.3.2.4's named destinations whose destination named the page, by name.
    named: Vec<Vec<u8>>,
    /// Whether the catalog's `/OpenAction` named the page.
    open_action: bool,
    /// Link annotations given back the URI action their `/PA` kept: the replacement objects.
    restored: BTreeMap<ObjectId, Object>,
    /// The fully qualified names of the fields whose every widget was on the page.
    fields: Vec<String>,
}

impl Referrers {
    /// Everything in `document` that names `victim`, read before the update frees it.
    pub(super) fn of(document: &Document, victim: ObjectId) -> Self {
        let mut found = Self::default();
        let Ok(catalog) = document.catalog() else {
            return found;
        };
        let named = named_for(document, victim, &mut found.named);
        let points_here = |value: &Object| names_the_page(document, value, victim, &named, 0);

        let pages = Pages::new(document);
        let mut every = BTreeSet::new();
        for index in 0..pages.len() {
            if let Some(id) = pages.get(index).and_then(|page| page.id) {
                every.insert(id);
            }
        }
        for page in every.iter().filter(|page| **page != victim) {
            let annots = document.get_key_of(*page, "Annots");
            let annots = annots.map(|value| document.resolve(&value));
            for entry in annots
                .as_ref()
                .and_then(Object::as_array)
                .unwrap_or_default()
            {
                let annotation = document.resolve(entry);
                let Some(dict) = annotation.as_dict() else {
                    continue;
                };
                if !destination_of(document, dict).is_some_and(|value| points_here(&value)) {
                    continue;
                }
                match (entry.as_reference(), uri_kept(document, dict)) {
                    (Some(id), Some(action)) => {
                        let mut back = dict.clone();
                        back.remove("Dest");
                        back.insert(Name::new(&b"A"[..]), action);
                        let place = document.place_of(id).0;
                        found.restored.insert(place, Object::Dictionary(back));
                    }
                    (None, Some(_)) => {
                        found.annotations = found.annotations.saturating_add(1);
                        found.direct_with_pa = found.direct_with_pa.saturating_add(1);
                    }
                    _ => found.annotations = found.annotations.saturating_add(1),
                }
            }
        }

        let outlines = document.get_key(&catalog, "Outlines");
        if let Some(root) = outlines.as_dict() {
            let mut seen = BTreeSet::new();
            found.outline = outline_items(document, root, &mut seen, 0, &points_here);
        }
        found.open_action = catalog.get("OpenAction").is_some_and(|value| {
            let value = document.resolve(value);
            points_here(&value)
                || action_target(document, &value).is_some_and(|target| points_here(&target))
        });

        let survivors: BTreeSet<ObjectId> =
            every.iter().copied().filter(|id| *id != victim).collect();
        let alone: BTreeSet<ObjectId> = std::iter::once(victim).collect();
        let fields = Arc::new(FormFields::read(document));
        let subset = |carried: &BTreeSet<ObjectId>| {
            if every.is_subset(carried) {
                FormSubset::default()
            } else {
                FormSubset::holding(document, &fields, carried)
            }
        };
        let without = subset(&survivors);
        let only_it = subset(&alone);
        // A field left behind by the pages that stay and kept by the deleted page alone is one
        // whose widgets were all on the deleted page; a field with no widget anywhere is left
        // behind by both, and it lost nothing.
        let elsewhere: BTreeSet<&String> = only_it.names().collect();
        found.fields = without
            .names()
            .filter(|name| !elsewhere.contains(name))
            .cloned()
            .collect();
        found
    }

    /// The link annotations this update replaces, each with the URI action its `/PA` kept.
    pub(super) fn restored(&self) -> &BTreeMap<ObjectId, Object> {
        &self.restored
    }

    /// The report's lines for what named the page: one for the destinations, one for the fields.
    pub(super) fn warnings(&self, at: usize, page: usize) -> Vec<Warning> {
        let mut warnings = Vec::new();
        let mut kinds = Vec::new();
        if self.annotations > 0 {
            kinds.push(format!(
                "{} annotation(s) on the pages that stay",
                self.annotations
            ));
        }
        if self.outline > 0 {
            kinds.push(format!("{} outline item(s)", self.outline));
        }
        if !self.named.is_empty() {
            let names = self
                .named
                .iter()
                .map(|name| format!("\"{}\"", printable(name)))
                .collect::<Vec<_>>()
                .join(", ");
            kinds.push(format!(
                "{} named destination(s) ({names})",
                self.named.len()
            ));
        }
        if self.open_action {
            kinds.push("the catalog's /OpenAction".to_owned());
        }
        if !kinds.is_empty() {
            let mut detail = format!(
                "§12.3.2.2 makes a destination's page \"an indirect reference to a page object\", \
                 and page {page} is no longer one: {} named it, and each now resolves to §7.3.10's \
                 null, which a reader treats as a destination that goes nowhere",
                kinds.join(", ")
            );
            if self.direct_with_pa > 0 {
                let _ = write!(
                    detail,
                    "; {} of the annotations keep a URI action in Table 176's /PA but are written \
                     directly into /Annots, so an update cannot give it back to them",
                    self.direct_with_pa
                );
            }
            warnings.push(Warning {
                source: at,
                page: Some(page),
                detail,
            });
        }
        if !self.restored.is_empty() {
            warnings.push(Warning {
                source: at,
                page: Some(page),
                detail: format!(
                    "Table 176's /PA keeps a link's URI action \"so that it can be changed back in \
                     case the target page for the go-to action is subsequently deleted\": {} \
                     link(s) to page {page} now perform that action again",
                    self.restored.len()
                ),
            });
        }
        if !self.fields.is_empty() {
            let names = self
                .fields
                .iter()
                .map(|name| format!("\"{}\"", printable(name.as_bytes())))
                .collect::<Vec<_>>()
                .join(", ");
            warnings.push(Warning {
                source: at,
                page: Some(page),
                detail: format!(
                    "§12.7.4.1: {} form field(s) had every widget on page {page} and stay in the \
                     form with their values and no widget on any page; a field Table 227 marks \
                     Required then blocks a submission no reader can fill: {names}",
                    self.fields.len()
                ),
            });
        }
        warnings
    }
}

/// The destination an annotation or outline item states: its `/Dest`, or its `/A` go-to's `/D`.
fn destination_of(document: &Document, dict: &Dictionary) -> Option<Object> {
    if let Some(dest) = dict.get("Dest") {
        return Some(document.resolve(dest));
    }
    let action = document.get_key(dict, "A");
    action_target(document, &action)
}

/// §12.6.4.2's `/D` of a go-to action; anything else names no page of this document.
fn action_target(document: &Document, action: &Object) -> Option<Object> {
    let action = action.as_dict()?;
    let kind = document.get_key(action, "S");
    (kind.as_name()?.as_bytes() == b"GoTo").then(|| document.get_key(action, "D"))
}

/// Table 176's `/PA`, where it is a URI action.
fn uri_kept(document: &Document, annotation: &Dictionary) -> Option<Object> {
    let stated = annotation.get("PA")?;
    let action = document.resolve(stated);
    let kind = document.get_key(action.as_dict()?, "S");
    (kind.as_name()?.as_bytes() == b"URI").then(|| stated.clone())
}

/// Whether a destination value names `victim`: an explicit array whose first element is it,
/// §12.3.2.4's dictionary whose `/D` is one, or a name or string among `named`.
fn names_the_page(
    document: &Document,
    value: &Object,
    victim: ObjectId,
    named: &BTreeSet<Vec<u8>>,
    depth: usize,
) -> bool {
    if depth > 2 {
        return false;
    }
    match value {
        Object::Array(items) => items
            .first()
            .and_then(Object::as_reference)
            .is_some_and(|page| document.same_object(page, victim)),
        Object::Dictionary(dict) => {
            let inner = document.get_key(dict, "D");
            names_the_page(document, &inner, victim, named, depth.saturating_add(1))
        }
        Object::Reference(_) => {
            let resolved = document.resolve(value);
            names_the_page(document, &resolved, victim, named, depth.saturating_add(1))
        }
        other => other
            .as_name()
            .map(Name::as_bytes)
            .or_else(|| other.as_string())
            .is_some_and(|key| named.contains(key)),
    }
}

/// The names under which §12.3.2.4's two homes state a destination to `victim`, pushed onto
/// `report` in order and returned as a set.
fn named_for(
    document: &Document,
    victim: ObjectId,
    report: &mut Vec<Vec<u8>>,
) -> BTreeSet<Vec<u8>> {
    let none = BTreeSet::new();
    let mut named = BTreeSet::new();
    let entries = catalog_dests(document)
        .into_iter()
        .chain(tree_entries(document, "Dests").pairs);
    for (key, value) in entries {
        let value = document.resolve(&value);
        if names_the_page(document, &value, victim, &none, 0) && named.insert(key.clone()) {
            report.push(key);
        }
    }
    named
}

/// How many items under one outline node state a destination `names` accepts.
///
/// `seen` stops a `/Next` or `/First` cycle, and `depth` a nesting past the parser's own.
fn outline_items(
    document: &Document,
    node: &Dictionary,
    seen: &mut BTreeSet<ObjectId>,
    depth: usize,
    names: &impl Fn(&Object) -> bool,
) -> usize {
    if depth >= MAX_DEPTH {
        return 0;
    }
    let mut count = 0_usize;
    let mut next = node.get("First").and_then(Object::as_reference);
    while let Some(id) = next {
        if !seen.insert(id) {
            break;
        }
        let item = document.value_of(id);
        let Some(item) = item.as_dict() else {
            break;
        };
        if destination_of(document, item).is_some_and(|value| names(&value)) {
            count = count.saturating_add(1);
        }
        count = count.saturating_add(outline_items(
            document,
            item,
            seen,
            depth.saturating_add(1),
            names,
        ));
        next = item.get("Next").and_then(Object::as_reference);
    }
    count
}
