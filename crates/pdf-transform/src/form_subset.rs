//! Which of a source's form fields cross into an output that holds only some of its pages.
//!
//! ISO 32000-2 §12.7.4.1 builds a form as a tree: Table 224's `/Fields` names the root fields,
//! a field's `/Kids` names its children, and a terminal field's children are its widget
//! annotations — or the field and its one widget are a single dictionary, as §12.7.2 permits.
//! The tree is the document's, not a page's, so copying a page's widgets drags every field of
//! the form into the output through `/Parent`, `/Kids` and `/Fields`, values included.
//!
//! The standard does not say which fields an output of some pages holds: Table 224 makes
//! `/Fields` "the document's root fields", and a field with no widget is still a field. The rule
//! here is the owner's, `doc/questions/A1227`: **a field crosses where at least one of its
//! widgets sits on a page the output holds**, and its non-terminal ancestors cross with it, so
//! that its fully qualified name (§12.7.4.2) is the one the source gave it. A kept field's
//! `/Kids` lose the widgets on pages left behind and the kids that did not cross; `/CO` keeps
//! the fields that crossed; and every field that did not is named in the report (ADR 4023).
//!
//! A widget sits on a page where that page's `/Annots` lists it: Table 30 makes `/Annots` "an
//! array of annotation dictionaries that shall contain indirect references to all annotations
//! associated with the page", and Table 166's `/P` is optional, so the page's array is the
//! statement that binds.
//!
//! **An output that holds every page of its source prunes nothing.** The question was whether a
//! piece carries the fields of pages it does not hold, and such an output holds them all; a
//! field with no widget at all — a hidden value a calculation reads — belongs to no page, so a
//! rotation or a reordering keeps it where a split of some pages does not.
//!
//! **And the form's default resources cross as far as something in the output asks for them**
//! (ADR 11059). Table 224's `/DR` is one dictionary for the whole document, so an output of one
//! page that carried it whole would carry every font of the form for a page that shows none of it.
//! [`Asked`] is what the output's widgets and its notes of text name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Site};

use pdf_syntax::serialize::MAX_FIELD_DEPTH;

use crate::merge::printable;
use crate::page_resources::names_stated;

/// A document's field tree, read once for every output that takes some of its pages (ADR 11745).
///
/// **The count that justifies it**: a tagged form of 400 pages with ten fields and fifty structure
/// elements on each, split into its pages on one thread, took 13.35 G instructions with the tree
/// read for every piece and takes 7.54 G with this, for the same bytes. Most of what is left is the
/// report's line of every field a piece leaves behind. It costs a list beside the document and a
/// subset that is read through it ([`FormSubset::prunes`]).
#[derive(Debug, Default)]
pub(crate) struct FormFields {
    /// Table 224's dictionary; `None` where the catalog states none, and nothing is pruned then.
    form: Option<Dictionary>,
    /// Its fields and widgets, each after everything under it, which is the order their verdicts
    /// depend on one another in.
    nodes: Vec<FieldNode>,
    /// The place in `nodes` of each object that holds one, and of each object that only names one
    /// (§7.3.10). `None` for what always crosses: what the walk could not read as a field, or
    /// stopped before.
    places: BTreeMap<ObjectId, Option<usize>>,
}

/// One field or widget of the tree.
#[derive(Debug)]
struct FieldNode {
    /// The object that holds it.
    id: ObjectId,
    /// The field's fully qualified name (§12.7.4.2), decoded as
    /// [`pdf_syntax::serialize::FormField::name`] is, and `None` for a widget that is no field.
    name: Option<String>,
    /// Its `/Kids` as stated, each with its place in the tree's nodes where a page decides whether it
    /// crosses. Empty for what crosses where a page shows it itself.
    kids: Vec<(Object, Option<usize>)>,
}

/// What crosses of one source's interactive form.
#[derive(Debug, Default)]
pub(crate) struct FormSubset {
    /// The source's fields.
    fields: Arc<FormFields>,
    /// For each of the tree's nodes, whether it crosses; a reference to one that does not is written as
    /// §7.3.10's null. Empty where everything crosses.
    crosses: Vec<bool>,
    /// The fields that cross with fewer `/Kids` than the source states, and the kids that stay.
    kids: BTreeMap<ObjectId, Vec<Object>>,
    /// How many references outside the field tree named a field or widget that did not cross.
    nulls: u64,
    /// What the output asks of Table 224's `/DR`; `None` where every page crosses, and the whole
    /// of it with them.
    asked: Option<Asked>,
}

impl FormSubset {
    /// The subset of `document`'s form that an output holding the pages `carried`, of the
    /// document's `all_pages`, keeps.
    pub(crate) fn of(
        document: &Document,
        all_pages: &BTreeSet<ObjectId>,
        carried: &BTreeSet<ObjectId>,
    ) -> Self {
        if all_pages.is_subset(carried) {
            return Self::default();
        }
        Self::holding(document, &Arc::new(FormFields::read(document)), carried)
    }

    /// The subset an output holding the pages `carried`, and not all of them, keeps of `fields`,
    /// which are `document`'s.
    pub(crate) fn holding(
        document: &Document,
        fields: &Arc<FormFields>,
        carried: &BTreeSet<ObjectId>,
    ) -> Self {
        let Some(form) = &fields.form else {
            return Self::default();
        };
        let shown = shown_annotations(document, carried);
        let mut crosses: Vec<bool> = Vec::with_capacity(fields.nodes.len());
        let mut kids = BTreeMap::new();
        for node in &fields.nodes {
            let stays = |place: &Option<usize>| {
                place.is_none_or(|place| crosses.get(place).copied().unwrap_or(true))
            };
            let staying = node.kids.iter().filter(|(_, place)| stays(place)).count();
            let node_crosses = if node.kids.is_empty() {
                // A widget, a terminal field merged with its one widget (§12.7.2), or a field with
                // no widget.
                shown.contains(&node.id)
            } else {
                staying > 0
            };
            if staying > 0 && staying < node.kids.len() {
                let left = (node.kids.iter().filter(|(_, place)| stays(place)))
                    .map(|(entry, _)| entry.clone())
                    .collect();
                kids.insert(node.id, left);
            }
            crosses.push(node_crosses);
        }
        Self {
            fields: Arc::clone(fields),
            crosses,
            kids,
            nulls: 0,
            asked: Some(Asked::of(document, form, carried)),
        }
    }

    /// The fully qualified name of every field that does not cross, in walk order.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        (self.fields.nodes.iter().zip(&self.crosses))
            .filter_map(|(node, crosses)| node.name.as_ref().filter(|_| !crosses))
    }

    /// Whether this object is a field or widget that does not cross.
    pub(crate) fn prunes(&self, id: ObjectId) -> bool {
        let place = self.fields.places.get(&id).copied().flatten();
        place.is_some_and(|place| self.crosses.get(place) == Some(&false))
    }

    /// Counts one reference written as null because it named an object that did not cross.
    pub(crate) fn count_null(&mut self) {
        self.nulls = self.nulls.saturating_add(1);
    }

    /// The `/Kids` a kept field crosses with, where it loses some.
    pub(crate) fn kids_of(&self, id: ObjectId) -> Option<&[Object]> {
        self.kids.get(&id).map(Vec::as_slice)
    }

    /// Table 224's `/Fields` or `/CO`, less the entries that do not cross.
    ///
    /// An entry written direct is kept as stated: both arrays are "of references" in Table 224,
    /// and a field no widget's `/Parent` can name is not one this rule can place on a page.
    pub(crate) fn filter(&self, entries: &[Object]) -> Vec<Object> {
        entries
            .iter()
            .filter(|entry| !entry.as_reference().is_some_and(|id| self.prunes(id)))
            .cloned()
            .collect()
    }

    /// Whether an output with these pages has a use for a form dictionary that names no field:
    /// it shows a widget all the same, or a note of text whose appearance is made from `/DR`
    /// (§12.5.6.6 gives the note a default appearance string, and §12.7.4.3 resolves its font).
    pub(crate) fn asks_for_the_form(&self) -> bool {
        self.asked
            .as_ref()
            .is_none_or(|asked| asked.widgets || asked.notes)
    }

    /// Whether a widget is among what the output shows.
    pub(crate) fn shows_a_widget(&self) -> bool {
        self.asked.as_ref().is_none_or(|asked| asked.widgets)
    }

    /// Table 224's `/DR` as far as the output asks for it, or `None` where it crosses as stated.
    pub(crate) fn default_resources(
        &self,
        document: &Document,
        stated: &Dictionary,
    ) -> Option<Dictionary> {
        let names = self.asked.as_ref()?.names.as_ref()?;
        let mut out = Dictionary::new();
        for (category, entries) in stated.iter() {
            let resolved = document.resolve(entries);
            // Only §7.8.3's categories are keyed by the names an operator states. Anything else —
            // the `/Encoding` some producers write here — is kept as it is.
            let Some(entries_of) = resolved
                .as_dict()
                .filter(|_| NAMED_BY_OPERATORS.contains(&category.as_bytes()))
            else {
                out.insert(category.clone(), entries.clone());
                continue;
            };
            let mut kept = Dictionary::new();
            for (name, value) in entries_of.iter() {
                if names.contains(name.as_bytes()) {
                    kept.insert(name.clone(), value.clone());
                }
            }
            if !kept.is_empty() {
                out.insert(category.clone(), Object::Dictionary(kept));
            }
        }
        Some(out)
    }

    /// The report's line naming every field that did not cross, where any did not.
    pub(crate) fn warning(&self, output: &str) -> Option<String> {
        let left: Vec<String> = self
            .names()
            .map(|name| format!("\"{}\"", printable(name.as_bytes())))
            .collect();
        if left.is_empty() {
            return None;
        }
        let named = left.join(", ");
        let mut line = format!(
            "§12.7.4.1: {} form field(s) have no widget on a page {output} holds and were not \
             carried (doc/questions/A1227): {named}",
            left.len()
        );
        if self.nulls > 0 {
            let _ = write!(
                line,
                "; {} reference(s) elsewhere named one of them or its widgets and were written as \
                 §7.3.10's null",
                self.nulls
            );
        }
        Some(line)
    }
}

/// §7.8.3's Table 34 categories, each a dictionary keyed by the names a content stream's
/// operators state.
const NAMED_BY_OPERATORS: [&[u8]; 7] = [
    b"ExtGState",
    b"ColorSpace",
    b"Pattern",
    b"Shading",
    b"XObject",
    b"Font",
    b"Properties",
];

/// What the annotations of an output's pages ask of Table 224's `/DR`.
#[derive(Debug, Default)]
struct Asked {
    /// Whether any of them is a widget, in the field tree or outside it.
    widgets: bool,
    /// Whether any is a note of text with no appearance stream.
    notes: bool,
    /// Every name their default appearance strings and appearance streams state; `None` where
    /// something among them can name a default resource by a way this module does not follow, and
    /// then the whole of `/DR` crosses.
    names: Option<BTreeSet<Vec<u8>>>,
}

impl Asked {
    /// What the annotations of the pages `carried` ask of `form`'s `/DR`.
    fn of(document: &Document, form: &Dictionary, carried: &BTreeSet<ObjectId>) -> Self {
        let mut asked = Self {
            names: Some(BTreeSet::new()),
            ..Self::default()
        };
        for page in carried {
            let annotations = document.get_key_of(*page, "Annots").unwrap_or(Object::Null);
            let annotations = document.resolve(&annotations);
            for annotation in annotations.as_array().unwrap_or_default() {
                let annotation = document.resolve(annotation);
                if let Some(annotation) = annotation.as_dict() {
                    asked.annotation(document, annotation);
                }
            }
        }
        // Table 224's `/DA` is the default for a field that states none of its own.
        if asked.widgets || asked.notes {
            asked.default_appearance(document, form);
        }
        asked
    }

    /// Adds what one annotation asks for.
    fn annotation(&mut self, document: &Document, annotation: &Dictionary) {
        let subtype = document.get_key(annotation, "Subtype");
        match subtype.as_name().map(Name::as_bytes) {
            Some(b"Widget") => {
                self.widgets = true;
                self.stream_names(document, annotation);
                // §12.7.4.1's inheritable entries: the widget's own, and each ancestor's.
                let mut field = annotation.clone();
                for _ in 0..MAX_FIELD_DEPTH {
                    self.default_appearance(document, &field);
                    let parent = document.get_key(&field, "Parent");
                    let Some(parent) = parent.as_dict() else {
                        return;
                    };
                    field = parent.clone();
                }
                self.names = None;
            }
            // A note with an appearance stream is drawn from that stream's own resources.
            Some(b"FreeText") if document.get_key(annotation, "AP").as_dict().is_none() => {
                self.notes = true;
                self.default_appearance(document, annotation);
            }
            _ => {}
        }
    }

    /// Adds the names in one dictionary's `/DA`.
    ///
    /// Rich text (§12.7.4.3 Table 228 `/RV`) names a face by its family, and a script may set a
    /// field in any font of the form, so a dictionary that states either asks for the whole of `/DR`.
    fn default_appearance(&mut self, document: &Document, dict: &Dictionary) {
        let rich = ["RV", "RC", "DS"].iter().any(|key| dict.get(key).is_some());
        let scripted = ["A", "AA"]
            .iter()
            .any(|key| sets_a_font(document, &document.get_key(dict, key), 0));
        if rich || scripted {
            self.names = None;
        }
        if let Some(appearance) = document.get_key(dict, "DA").as_string() {
            self.names_in(appearance);
        }
    }

    /// Adds the names in a widget's normal, rollover and down appearances: §12.7.4.3 has a
    /// processor add `/DR`'s resources to a stream it lays a value out in again, so one of its
    /// names may be found only there.
    fn stream_names(&mut self, document: &Document, widget: &Dictionary) {
        let appearances = document.get_key(widget, "AP");
        let Some(appearances) = appearances.as_dict() else {
            return;
        };
        for (_, appearance) in appearances.iter() {
            match document.resolve(appearance) {
                Object::Stream(stream) => self.stream(document, &stream),
                Object::Dictionary(states) => {
                    for (_, state) in states.iter() {
                        if let Object::Stream(stream) = document.resolve(state) {
                            self.stream(document, &stream);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Adds the names in one appearance stream.
    fn stream(&mut self, document: &Document, stream: &pdf_syntax::Stream) {
        match document.decoded_stream_data(stream) {
            Some(content) => self.names_in(&content),
            None => self.names = None,
        }
    }

    /// Adds every name `content` states, whatever operator it is an operand of
    /// ([`names_stated`]).
    fn names_in(&mut self, content: &[u8]) {
        let Some(names) = self.names.as_mut() else {
            return;
        };
        match names_stated(content) {
            Some(stated) => names.extend(stated),
            None => self.names = None,
        }
    }
}

/// Whether a script under an `/A` or `/AA` entry writes the property that chooses a field's font
/// by the name it has in the form. Past the depth, the answer is that it may.
fn sets_a_font(document: &Document, action: &Object, depth: usize) -> bool {
    /// An `/AA`'s action, its `/JS`, and a few steps of a `/Next` chain.
    const DEPTH: usize = 8;
    let written = |script: &[u8]| {
        // A text string may be UTF-16 (§7.9.2.2), whose ASCII is the same with zeros between.
        let plain: Vec<u8> = script.iter().copied().filter(|byte| *byte != 0).collect();
        plain.windows(8).any(|window| window == b"textFont")
    };
    if depth > DEPTH {
        return true;
    }
    match action {
        Object::String(script) => written(script),
        Object::Stream(script) => document
            .decoded_stream_data(script)
            .is_none_or(|script| written(&script)),
        Object::Array(actions) => actions.iter().any(|action| {
            sets_a_font(document, &document.resolve(action), depth.saturating_add(1))
        }),
        // An action's other entries name fields and annotations rather than scripts.
        Object::Dictionary(dict) => dict.iter().any(|(key, value)| {
            !matches!(key.as_bytes(), b"T" | b"Fields" | b"D" | b"AN" | b"TA")
                && sets_a_font(document, &document.resolve(value), depth.saturating_add(1))
        }),
        _ => false,
    }
}

/// Every annotation the pages `carried` list in their `/Annots`, by the object that holds it.
fn shown_annotations(document: &Document, carried: &BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
    let mut shown = BTreeSet::new();
    for page in carried {
        let annotations = document.get_key_of(*page, "Annots");
        let Some(annotations) = annotations.as_ref().map(|value| document.resolve(value)) else {
            continue;
        };
        for annotation in annotations.as_array().unwrap_or_default() {
            if let Some(id) = annotation.as_reference() {
                shown.insert(document.place_of(id).0);
            }
        }
    }
    shown
}

#[cfg(test)]
thread_local! {
    /// How often this thread read a document's fields: the instrument of
    /// `split::tests::the_fields_of_a_form_are_read_once_per_split`.
    pub(crate) static READINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl FormFields {
    /// `document`'s form, each of its objects read once.
    pub(crate) fn read(document: &Document) -> Self {
        #[cfg(test)]
        READINGS.with(|count| count.set(count.get().saturating_add(1)));
        let mut fields = Self::default();
        let Ok(catalog) = document.catalog() else {
            return fields;
        };
        let form = document.get_key(&catalog, "AcroForm");
        let Some(form) = form.as_dict() else {
            return fields;
        };
        let roots = document.get_key(form, "Fields");
        for root in roots.as_array().unwrap_or_default() {
            fields.place(document, root, "", 0);
        }
        fields.form = Some(form.clone());
        fields
    }

    /// The place of one entry of a `/Fields` or `/Kids` array, read with its descendants; `None`
    /// where it always crosses.
    fn place(
        &mut self,
        document: &Document,
        entry: &Object,
        prefix: &str,
        depth: usize,
    ) -> Option<usize> {
        // A direct entry is carried as stated (`FormSubset::filter`), and so is anything this
        // walk cannot read as a field or a widget.
        let named = entry.as_reference()?;
        let (id, object) = document.place_of(named);
        let place = if let Some(met) = self.places.get(&id) {
            *met
        } else {
            // Always crossing while its descendants are read, so that a `/Kids` cycle back to it
            // never prunes it: a cycle is a malformation this walk stops, not a reason to drop data.
            self.places.insert(id, None);
            let node = self.node(document, (id, &object), prefix, depth);
            let place = node.map(|node| {
                self.nodes.push(node);
                self.nodes.len().saturating_sub(1)
            });
            self.places.insert(id, place);
            place
        };
        if id != named {
            self.places.insert(named, place);
        }
        place
    }

    /// The field or widget `object` is, or `None` where it always crosses.
    fn node(
        &mut self,
        document: &Document,
        (id, object): (ObjectId, &Object),
        prefix: &str,
        depth: usize,
    ) -> Option<FieldNode> {
        let dict = object.as_dict()?;
        let stated_name = document.get_key(dict, "T");
        let Some(partial) = stated_name.as_string() else {
            // §12.7.4.2: "[a] field dictionary that does not have a partial field name ( T
            // entry) of its own shall not be considered a field but simply a Widget annotation."
            return Some(FieldNode {
                id,
                name: None,
                kids: Vec::new(),
            });
        };
        // Past the bound `merge` reports as cut, a field crosses as it did before this rule.
        if depth >= MAX_FIELD_DEPTH {
            return None;
        }
        // Decoded by §7.9.2.2, as the merge's collision test decodes it (ADR 9496).
        let mut name = prefix.to_owned();
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&document.text_string(partial, Site::Object(id)));
        let kids = document.get_key(dict, "Kids");
        let kids = (kids.as_array().unwrap_or_default().iter())
            .map(|kid| {
                let place = self.place(document, kid, &name, depth.saturating_add(1));
                (kid.clone(), place)
            })
            .collect();
        Some(FieldNode {
            id,
            name: Some(name),
            kids,
        })
    }
}
