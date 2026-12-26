//! A template page's annotations carried onto the page a save appends, its widgets' fields under
//! the names ISO 32000-2 §12.7.8.3.3's Table 252 `/Rename` decides (ADR 6157).
//!
//! Table 252:
//!
//! > A flag that shall specify whether fields imported from the template shall be renamed in the
//! > event of name conflicts with existing fields. If this flag is true , fields with such
//! > conflicting names shall be renamed to guarantee their uniqueness. If false , the fields shall
//! > not be renamed; this results in multiple fields with the same name in the target document.
//!
//! The clause states when a field is renamed and what the renaming must achieve, and leaves the
//! name itself open — its NOTE: "the Rename flag does not define a renaming algorithm". The rule
//! here is therefore a **choice**, taken from the NOTE's own suggestion ("prepending a page
//! number, a template name, and an ordinal number to the field name"): a carried root field whose
//! name conflicts is given the partial name `P<page>_<template>_<ordinal>_<name>`, where `<page>`
//! is the appended page's zero-based index (Table 254's numbering, "page 0 is the first page"),
//! `<template>` is Table 253's `/Name` with every period made an underscore, and `<ordinal>` is the
//! smallest number from 0 that makes the name one no root field has. Underscores rather than
//! periods because §12.7.4.2 forbids a period inside a partial name; renaming at the root because
//! every fully qualified name below it begins with the root's, so a root name no other root has
//! makes every name below it unique.
//!
//! Every object written is a copy of the producer's: the annotation and field dictionaries as
//! the save has them, their appearance streams the same objects (Table 168's `/AP` names streams,
//! and naming them twice changes no mark). What changes is the bookkeeping the standard requires
//! of a copy on another page: Table 166's `/P`, §12.7.4.1's `/Parent` and `/Kids` between the
//! copies, the renamed root's `/T`, Table 224's `/Fields` and `/CO`.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::{Update, holder, promote_streams};
use crate::view::fields::{field_name_of, named_field, toggles};
use crate::view::{FieldValue, ServedTemplate, ViewState};

/// What carrying the annotations of every appended page adds to the interactive form.
#[derive(Default)]
pub(in crate::view) struct Carried {
    /// The root-level partial names of the form's fields, the carried ones included as each is
    /// carried; a root name no other root has is §12.7.4.2's whole-name uniqueness.
    taken: BTreeSet<String>,
    /// The copies' root fields, for Table 224's `/Fields`.
    roots: Vec<ObjectId>,
    /// Each carried field's copies, by the field it was copied from, for Table 224's `/CO`.
    copies: BTreeMap<ObjectId, Vec<ObjectId>>,
}

impl Carried {
    /// The form as the file states it: every root name §12.7.4.2's table reaches.
    pub(in crate::view) fn of(document: &Document) -> Self {
        let taken = crate::view::widgets_by_field_name(document)
            .keys()
            .filter_map(|name| name.partials().first().map(|root| (*root).to_owned()))
            .collect();
        Self {
            taken,
            ..Self::default()
        }
    }

    /// The copy of `original` on the page carried last.
    pub(super) fn latest_copy(&self, original: ObjectId) -> Option<ObjectId> {
        self.copies.get(&original)?.last().copied()
    }
}

/// The widgets of a page under each root field, each with the fields above it, nearest first.
///
/// By root, because every question asked of them is about one root, and a page may hold as many
/// roots as widgets.
#[derive(Default)]
pub(in crate::view) struct Chains(BTreeMap<ObjectId, Vec<(ObjectId, Vec<ObjectId>)>>);

impl Chains {
    /// Files `widget` under the root of `chain`, and answers the root where it is a new one.
    pub(in crate::view) fn file(
        &mut self,
        widget: ObjectId,
        chain: Vec<ObjectId>,
    ) -> Option<ObjectId> {
        // not a repair: a widget with no parent is its own root (§12.7.4.1), not a value replaced.
        let root = chain.last().copied().unwrap_or(widget);
        let under = self.0.entry(root).or_default();
        let new = under.is_empty();
        under.push((widget, chain));
        new.then_some(root)
    }

    /// The widgets under `root`.
    pub(in crate::view) fn under(&self, root: ObjectId) -> &[(ObjectId, Vec<ObjectId>)] {
        self.0.get(&root).map_or(&[], Vec::as_slice)
    }
}

/// One appended page being written: its new object, its zero-based index, the templates it is
/// made of.
pub(in crate::view) struct Placed<'a> {
    /// The page object the save allocated.
    pub(in crate::view) id: ObjectId,
    /// Its zero-based index in the written page tree.
    pub(in crate::view) index: usize,
    /// The templates of this document it is made of.
    pub(in crate::view) served: &'a [ServedTemplate],
}

/// Replaces `page`'s `/Annots` with copies of the annotations it names, and answers what was left
/// off a copy.
///
/// §12.5.2 makes the page list its annotations and Table 166's `/P` makes each name "the page
/// object with which this annotation is associated", so an annotation of the template cannot
/// serve the new page as well: it is copied, and so is every field above a widget of it, since
/// §12.7.4.1's `/Parent` and `/Kids` must agree. A kid of a carried field that is not on this
/// page is not carried: it is a widget of another page, or a field with none here.
///
/// An annotation's `/StructParent` is left off its copy and named, as the page's `/StructParents`
/// is: it indexes a structure element that names the annotation it came from (§14.7.5.4).
///
/// A copy is of the annotation as the session shows it: one a person deleted from the page of the
/// tree that the template also is has no copy, and one they moved is copied where it now is
/// (ADR 10337).
///
/// The values a renaming template's `/Fields` stated for this page are written onto the copies
/// here, once they exist ([`write_copied_values`]); a password field's goes on `withheld`.
pub(super) fn carry_annotations(
    view: &ViewState,
    document: &Document,
    update: &mut Update,
    placed: &Placed<'_>,
    (page, form): (&mut Dictionary, &mut Carried),
    withheld: &mut Vec<String>,
) -> Vec<String> {
    let mut left_out = Vec::new();
    let Some(mut annotations) = page
        .get("Annots")
        .map(|annots| document.resolve(annots))
        .and_then(|annots| annots.as_array().map(<[Object]>::to_vec))
    else {
        return left_out;
    };
    annotations.retain(|annotation| {
        annotation
            .as_reference()
            .is_none_or(|id| !view.is_removed(id))
    });
    // Every annotation of this page by reference, the fields above each widget, and which
    // template each annotation came from.
    let mut copy_of: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut on_page: BTreeSet<ObjectId> = BTreeSet::new();
    let mut roots: Vec<(ObjectId, Option<&ServedTemplate>)> = Vec::new();
    let owner = owners(document, placed.served);
    let mut chains = Chains::default();
    for annotation in &annotations {
        let Object::Reference(id) = annotation else {
            continue;
        };
        on_page.insert(*id);
        copy_of.entry(*id).or_insert_with(|| update.allocate());
        if !is_widget(document, *id) {
            continue;
        }
        let chain = chain_of(document, *id);
        for node in &chain {
            copy_of.entry(*node).or_insert_with(|| update.allocate());
        }
        if let Some(root) = chains.file(*id, chain) {
            roots.push((root, owner.get(id).copied()));
        }
    }
    let renamed = name_roots(document, placed, &roots, &chains, form);
    for (root, _) in &roots {
        if is_field(document, *root, &chains) {
            form.roots.push(copy_of[root]);
        }
    }
    for (original, copy) in &copy_of {
        let Some(dict) = update.current(document, *original) else {
            continue;
        };
        let dict = match view.placement(*original) {
            Some(_) => {
                let shown = view.as_shown(document, Some(*original), &dict);
                let mut moved = shown.map_or_else(|| dict.clone(), std::borrow::Cow::into_owned);
                update.stamp(&mut moved);
                moved
            }
            None => dict,
        };
        let mut dict = remapped(&dict, &copy_of, &|id| update.current_object(document, id));
        if on_page.contains(original) {
            dict.insert(Name::new(&b"P"[..]), Object::Reference(placed.id));
            if dict.remove("StructParent").is_some() {
                left_out.push(format!(
                    "page {}, a §12.7.8.3.3 template page, was written with object {}'s copy \
                     without its /StructParent, which names a structure element that already \
                     names the annotation it came from",
                    placed.index.saturating_add(1),
                    original.number
                ));
            }
        }
        if let Some(name) = renamed.get(original) {
            dict.insert(
                Name::new(&b"T"[..]),
                Object::String(pdf_syntax::text_string::encode_text_string(name).into()),
            );
        }
        form.copies.entry(*original).or_default().push(*copy);
        update.put(*copy, Object::Dictionary(dict));
    }
    write_copied_values(document, update, (&owner, &copy_of), withheld);
    let annotations: Vec<Object> = annotations
        .into_iter()
        .map(|annotation| match annotation {
            Object::Dictionary(dict) => {
                let mut dict = remapped(&dict, &copy_of, &|id| update.current_object(document, id));
                dict.insert(Name::new(&b"P"[..]), Object::Reference(placed.id));
                Object::Dictionary(dict)
            }
            other => remap(other, &copy_of, &|id| update.current_object(document, id)),
        })
        .collect();
    page.insert(Name::new(&b"Annots"[..]), Object::Array(annotations.into()));
    left_out
}

/// Writes what a `/Rename true` template's `/Fields` stated for this page onto the copies of its
/// widgets and of the fields above them (ADR 6205), as [`ViewState::write_imported_values`]
/// writes an import onto the document's own: `/V` and `/RV` on the copy of the dictionary
/// [`holder`] finds, `/Ff` on the copy of the field §12.7.4.2 names, `/F` on the widget's copy,
/// and the appearance — the FDF file's `/AP` where it stated one, else §12.7.4.3's built from
/// the value — on the widget's copy alone.
///
/// The appearance is built from the template's widget, whose dictionary and inheritance are the
/// copy's but for `/T`, `/P` and the references remapped, none of which §12.7.4.3 reads. A copy
/// whose holder was not carried (a parent written inside its child) gets no value rather than
/// one on the template's own field.
///
/// [`ViewState::write_imported_values`]: crate::view::ViewState
fn write_copied_values(
    document: &Document,
    update: &mut Update,
    (owner, copy_of): (
        &BTreeMap<ObjectId, &ServedTemplate>,
        &BTreeMap<ObjectId, ObjectId>,
    ),
    withheld: &mut Vec<String>,
) {
    for (widget, template) in owner {
        let Some(import) = template.values.get(widget) else {
            continue;
        };
        let (Some(copy), Some(dict)) = (
            copy_of.get(widget),
            document.get(*widget).as_dict().cloned(),
        ) else {
            continue;
        };
        let value = FieldValue::Imported {
            value: import.value.as_ref(),
            flags: import.field_flags,
            rich: import.rich_value.as_deref(),
        };
        let states_the_value = import.value.is_some();
        if states_the_value {
            if crate::appearance::field_text_value(document, &dict, value)
                .is_some_and(|shown| shown.obscured)
            {
                withheld.push(field_name_of(document, *widget));
                continue;
            }
            let (held_by, _) = holder(document, *widget, dict.clone());
            if let Some(into) = copy_of.get(&held_by) {
                ViewState::write_imported_value(document, update, *into, &dict, import);
            }
        }
        if !import.field_flags.is_unchanged()
            && let Some(named) = copy_of.get(&named_field(document, *widget))
            && let Some(mut current) = update.current(document, *named)
        {
            let stated = crate::appearance::Field::read(document, &dict, FieldValue::Stored);
            current.insert(
                Name::new(&b"Ff"[..]),
                Object::Integer(import.field_flags.applied_to(stated.flags)),
            );
            update.put(*named, Object::Dictionary(current));
        }
        if !import.annotation_flags.is_unchanged()
            && let Some(mut current) = update.current(document, *copy)
        {
            // not a repair: Table 166's `/F` defaults to 0, no flag set.
            let stated = document.integer_key(&current, "F").unwrap_or(0);
            current.insert(
                Name::new(&b"F"[..]),
                Object::Integer(import.annotation_flags.applied_to(stated)),
            );
            update.put(*copy, Object::Dictionary(current));
        }
        if let Some(appearance) = import.appearance.as_ref()
            && let Some(mut current) = update.current(document, *copy)
        {
            // §9.9.2 reaches the producer's subsets once they are in this file (ADR 2862).
            let named = update
                .subset_names
                .name_imported(document, Object::Dictionary(appearance.clone()));
            let placed = promote_streams(update, named);
            current.insert(Name::new(&b"AP"[..]), placed);
            update.put(*copy, Object::Dictionary(current));
        } else if states_the_value {
            update.write_appearance(document, *copy, &dict, value, None, &[]);
        }
        if states_the_value && toggles(document, &dict) {
            update.write_state(document, *copy, &dict, value, import.value.as_ref());
        }
        update.stamp_annotation(document, *copy);
    }
}

/// The new partial name of each carried root that Table 252 renames, by the root's original.
pub(in crate::view) fn name_roots(
    document: &Document,
    placed: &Placed<'_>,
    roots: &[(ObjectId, Option<&ServedTemplate>)],
    chains: &Chains,
    form: &mut Carried,
) -> BTreeMap<ObjectId, String> {
    let mut renamed = BTreeMap::new();
    for (root, template) in roots {
        let partial = partial_name(document, *root);
        let tops = root_names(document, *root, partial.as_ref(), chains);
        // A template the import did not record renames nothing: Table 252's flag is the
        // template's, and a page that has none is a page no template dictionary described.
        let rename = template.is_some_and(|template| template.rename);
        if rename && tops.iter().any(|top| form.taken.contains(top)) {
            let template =
                template.map_or(String::new(), |template| template.name.replace('.', "_"));
            // One more candidate than there are names taken, and the candidates are distinct, so
            // at least one of them is free and the search ends.
            let fresh = (0..=form.taken.len())
                .map(|ordinal| match &partial {
                    Some(partial) => format!("P{}_{template}_{ordinal}_{partial}", placed.index),
                    None => format!("P{}_{template}_{ordinal}", placed.index),
                })
                .find(|candidate| !form.taken.contains(candidate));
            if let Some(fresh) = fresh {
                form.taken.insert(fresh.clone());
                renamed.insert(*root, fresh);
            }
        } else {
            form.taken.extend(tops);
        }
    }
    renamed
}

/// The root-level names a copy of the hierarchy under `root` would add: the root's own `partial`
/// name, or — for a root that states none (§12.7.4.2's "simply a Widget annotation" above, or a
/// nameless ancestor) — the nearest name below it on each of its widgets' chains.
pub(in crate::view) fn root_names(
    document: &Document,
    root: ObjectId,
    partial: Option<&String>,
    chains: &Chains,
) -> BTreeSet<String> {
    if let Some(partial) = partial {
        return BTreeSet::from([partial.clone()]);
    }
    chains
        .under(root)
        .iter()
        .filter_map(|(widget, chain)| {
            chain
                .iter()
                .rev()
                .chain(std::iter::once(widget))
                .find_map(|node| partial_name(document, *node))
        })
        .collect()
}

/// Which template each annotation of the appended page belongs to, by the template's `/Annots`.
fn owners<'a>(
    document: &Document,
    served: &'a [ServedTemplate],
) -> BTreeMap<ObjectId, &'a ServedTemplate> {
    let mut owner = BTreeMap::new();
    for template in served {
        let object = document.get(template.page);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let annots = crate::annotation::page_annots(document, dict);
        for annotation in annots.as_array().into_iter().flatten() {
            if let Object::Reference(id) = annotation {
                owner.entry(*id).or_insert(template);
            }
        }
    }
    owner
}

/// The fields above `widget` by reference, nearest first; a dictionary written inside its child
/// has no object to copy, and the walk stops there. A node met twice ends it (ADR 2448).
pub(in crate::view) fn chain_of(document: &Document, widget: ObjectId) -> Vec<ObjectId> {
    let mut seen = BTreeSet::from([widget]);
    let mut chain = Vec::new();
    for (id, _) in crate::inheritance::ancestors_of(document, widget).skip(1) {
        let Some(id) = id else {
            break;
        };
        if !seen.insert(id) {
            break;
        }
        chain.push(id);
    }
    chain
}

/// Whether the hierarchy under `root` is a field — something on a widget's chain states a `/T`
/// or an `/FT` — rather than a widget no field owns, which Table 224's `/Fields` does not list.
pub(in crate::view) fn is_field(document: &Document, root: ObjectId, chains: &Chains) -> bool {
    chains
        .under(root)
        .iter()
        .flat_map(|(widget, chain)| std::iter::once(widget).chain(chain))
        .any(|node| {
            document
                .get(*node)
                .as_dict()
                .is_some_and(|dict| dict.get("T").is_some() || dict.get("FT").is_some())
        })
}

/// Table 220's `/T`, where the dictionary states one.
pub(in crate::view) fn partial_name(document: &Document, id: ObjectId) -> Option<String> {
    let object = document.get(id);
    match document.get_key(object.as_dict()?, "T") {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    }
}

/// Whether `id` is a widget annotation.
pub(in crate::view) fn is_widget(document: &Document, id: ObjectId) -> bool {
    let object = document.get(id);
    object
        .as_dict()
        .is_some_and(|dict| is_a_widget(document, dict))
}

/// Whether `dict` is a widget annotation's.
pub(in crate::view) fn is_a_widget(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
}

/// What an object says now, as the save has it.
type Current<'a> = &'a dyn Fn(ObjectId) -> Object;

/// `dict` with every reference to a carried object made a reference to its copy, and a `/Kids`
/// keeping only the kids that were carried.
///
/// The copy's `/Kids` is a direct array of its own, whichever way the original states it: §7.3.10
/// lets the value be a reference to an array, and that array is the original's, whose kids it is
/// to go on naming (ADR 9529).
fn remapped(
    dict: &Dictionary,
    copy_of: &BTreeMap<ObjectId, ObjectId>,
    current: Current<'_>,
) -> Dictionary {
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        let value = if key.as_bytes() == b"Kids" {
            let stated = match value {
                Object::Reference(id) => current(*id),
                direct => direct.clone(),
            };
            match stated {
                Object::Array(kids) => Object::Array(
                    kids.iter()
                        .filter_map(Object::as_reference)
                        .filter_map(|kid| copy_of.get(&kid))
                        .map(|copy| Object::Reference(*copy))
                        .collect(),
                ),
                // No array of kids: whatever it is, it is kept as the producer wrote it.
                _ => value.clone(),
            }
        } else {
            remap(value.clone(), copy_of, current)
        };
        out.insert(key.clone(), value);
    }
    out
}

/// `value` with every reference to a carried object, at any depth of direct objects, made a
/// reference to its copy. A reference is not followed: what it names stays the producer's object.
fn remap(value: Object, copy_of: &BTreeMap<ObjectId, ObjectId>, current: Current<'_>) -> Object {
    match value {
        // not a repair: an object not carried is named as it is, the producer's own.
        Object::Reference(id) => Object::Reference(copy_of.get(&id).copied().unwrap_or(id)),
        Object::Dictionary(dict) => Object::Dictionary(remapped(&dict, copy_of, current)),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .cloned()
                .map(|item| remap(item, copy_of, current))
                .collect(),
        ),
        other => other,
    }
}

/// Adds the carried root fields to Table 224's `/Fields`, and each carried field to `/CO` after
/// the field it was copied from where that one is there.
///
/// Table 224 makes `/CO` required where any field has an additional-actions dictionary with a `C`
/// entry, so a copy carrying its original's calculation action is listed after it; one whose
/// original the order omits is omitted with it.
///
/// Both levels are read through [`Update::current`], as `Update::owe_appearances` reads them, so
/// that what an earlier step of the save wrote is kept. A document with no form dictionary is
/// given one holding `/Fields` alone, Table 224's one required entry.
pub(super) fn join_form(document: &Document, update: &mut Update, form: &Carried) {
    if form.roots.is_empty() && form.copies.is_empty() {
        return;
    }
    let Some(root) = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
    else {
        return;
    };
    let Some(mut catalog) = update.current(document, root) else {
        return;
    };
    let (form_id, acro) = update.held(document, catalog.get("AcroForm"));
    // not a repair: a document with no form gets Table 224's dictionary, written by this save.
    let mut acro = acro.unwrap_or_default();
    let fields = appended(document, update, acro.get("Fields"), |items| {
        items.extend(form.roots.iter().copied().map(Object::Reference));
    });
    if let Some(fields) = fields {
        acro.insert(Name::new(&b"Fields"[..]), fields);
    }
    if acro.get("CO").is_some() {
        let order = appended(document, update, acro.get("CO"), |items| {
            let mut out = Vec::with_capacity(items.len());
            for item in items.drain(..) {
                // not a repair: a field with no copy adds nothing to the order.
                let copies = item
                    .as_reference()
                    .and_then(|id| form.copies.get(&id))
                    .cloned()
                    .unwrap_or_default();
                out.push(item);
                out.extend(copies.into_iter().map(Object::Reference));
            }
            *items = out;
        });
        if let Some(order) = order {
            acro.insert(Name::new(&b"CO"[..]), order);
        }
    }
    if let Some(id) = form_id {
        update.put(id, Object::Dictionary(acro));
    } else {
        catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(acro));
        update.put(root, Object::Dictionary(catalog));
    }
}

/// An array entry changed by `change`: written in place where the array is an object of its own
/// (and `None` answered, the entry unchanged), or answered as the new direct array otherwise, as
/// where the entry names an object the file does not define ([`Update::held`]).
fn appended(
    document: &Document,
    update: &mut Update,
    entry: Option<&Object>,
    change: impl FnOnce(&mut Vec<Object>),
) -> Option<Object> {
    match entry {
        Some(Object::Reference(id))
            if let Some(mut items) = update
                .current_object(document, *id)
                .as_array()
                .map(<[Object]>::to_vec) =>
        {
            change(&mut items);
            update.put(*id, Object::Array(items.into()));
            None
        }
        other => {
            let mut items = other
                .and_then(Object::as_array)
                .map_or_else(Vec::new, <[Object]>::to_vec);
            change(&mut items);
            Some(Object::Array(items.into()))
        }
    }
}
