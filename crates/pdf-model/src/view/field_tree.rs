//! §12.7.4.1's field tree walked from a name to its widgets, and from a widget to its name.
//!
//! Every walk here goes to the end of the tree, which §12.7.4.1 asks — "\[a]n interactive PDF
//! processor shall not limit the range of inheritance for field dictionaries" — and stops where
//! the document makes the tree come back on itself: a `/Parent` chain is followed by
//! [`crate::inheritance::Ancestors`], which finds a cycle without a set, and a walk down `/Kids`
//! keeps the set of fields it has entered, since a field reached twice is reached by more than
//! one path and not only round a loop (ADR 2448).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::field_name::{FieldTable, QualifiedName};
use crate::inheritance::{Ending, ancestors, ancestors_of};

/// Every widget annotation in the document, keyed by its field's fully qualified name.
///
/// §12.7.4.1 defines the tree and §12.7.4.2 the name built over it:
///
/// > For a field with no parent, the partial and fully qualified names are the same. For a
/// > field that is the child of another field, the fully qualified name shall be formed by
/// > appending the child field's partial name to the parent's fully qualified name, separated
/// > by a PERIOD (2Eh)
///
/// The two subtleties are both in the clause. A field's widget annotation may be the field
/// dictionary *itself* — §12.5.6.19 says the two "may be merged into a single dictionary" —
/// so a leaf with no `/Kids` is its own widget. And a kid with no `/T` "shall not be
/// considered a field but simply a Widget annotation", so it belongs to its parent's name
/// rather than starting a new one.
///
/// **That second sentence is unconditional, and applies to more than a kid.** A dictionary reached
/// from `/Fields` with no `/T` of its own and no ancestor stating one has no fully qualified name
/// at all, so it is not a field — keying it under the *empty* name would make one field out of
/// annotations sharing nothing. Table 226 printed `/T` as `(Required)`, so the case read as a
/// malformed file; Errata Collection 3's Issue #28 strikes the requirement level and writes
/// *Optional*, which is the cell catching up with §12.7.4.2's own paragraph. What decides the case
/// is therefore the paragraph, and the paragraph says such a dictionary is a widget. It is left out
/// of this table, drawn by `crate::annotation` as before, and handed to no host as a control —
/// which is the path [`crate::form::fields`] already documents for a widget the field tree does not
/// reach.
///
/// **And the ancestry a name is built from is the `/Parent` chain, which is why a root entry is
/// asked for one.** §12.7.3 makes `/Fields` "an array of references to the document's root
/// fields (those with no ancestors in the field hierarchy)", so an entry stating a `/Parent` has
/// contradicted that — and Table 226's `/Parent` is the file's own statement of which field it
/// belongs to. Taking it is a **recovery**, argued in §12.7.4.2's row: the alternative is to read
/// a document's radio group as nameless when the producer listed the buttons in `/Fields` instead
/// of their parent. `examples/unnamed_field_census` counts the population.
///
/// **A root `/Fields` omits is recovered from the pages, which is the other recovery and ADR 1653's
/// choice.** A widget a page's `/Annots` lists, reached from no `/Fields` entry, whose `/Parent`
/// chain climbs to a dictionary — itself stating a `/T` or with one on the way — is a field the
/// file states twice, by the widget's `/Parent` and by the root's `/T`, and omits once, from the
/// array; the root is walked as an entry of `/Fields` would be, after the entries the array lists,
/// in page order. `examples/orphan_field_census` counts the population: 79 documents of the census
/// population, 4 482 roots. A dictionary no page lists and no entry reaches stays unread, so a
/// signature field on no page still needs `/Fields` (§12.8.1).
///
/// **This walks every page, so it is for what a person asked of the whole document** — a value
/// typed by name, a reset, an import, a save, a submission. What runs while a document opens, a
/// page is drawn or the pointer moves asks `field_table` with a narrower `Omitted`: one page's
/// widgets, or the calculation order's own entries (ADR 1653 section 4).
///
/// **Each name is a link to its parent's** ([`QualifiedName`], ADR 4657), so the table costs one
/// link per field however deep the tree and however long its partial names: §12.7.4.1 bounds
/// neither.
pub fn widgets_by_field_name(document: &Document) -> FieldTable {
    field_table(document, Omitted::EveryPage)
}

/// [`widgets_by_field_name`], with the roots `/Fields` omits recovered from one page's `/Annots`
/// alone (ADR 1653): what a reader drawing or laying controls over one page asks, so that the
/// recovery adds no walk of the page tree to the path that shows page one. Every field the array
/// lists is here whatever page it is on; an omitted root is here where this page holds one of its
/// widgets, under the name [`widgets_by_field_name`] gives it, with every widget its walk reaches.
#[must_use]
pub fn widgets_on_page_by_field_name(document: &Document, page: &Dictionary) -> FieldTable {
    field_table(document, Omitted::OnPage(page))
}

/// Where [`field_table`] looks for a root `/Fields` omits (ADR 1653).
#[derive(Clone, Copy)]
pub(crate) enum Omitted<'a> {
    /// Every page's `/Annots`, in page order.
    EveryPage,
    /// One page's.
    OnPage(&'a Dictionary),
    /// Table 224's `/CO`: the root above each field the calculation order names, which asks no
    /// page at all.
    Calculation,
    /// Nowhere: the fields `/Fields` lists.
    Listed,
}

/// The field table for `page` of what is open, as [`super::ViewState::pages_of`] answers it:
/// [`Omitted::OnPage`] for that page, and [`Omitted::Listed`] where there is no such page.
pub(crate) fn field_table_on_page(
    document: &Document,
    page: Option<&crate::page::Page>,
) -> FieldTable {
    match page {
        Some(page) => field_table(document, Omitted::OnPage(&page.dict)),
        None => field_table(document, Omitted::Listed),
    }
}

/// The field table: `/Fields` walked, then the roots it omits recovered where `omitted` says.
///
/// **The walks are kept beside the document, not repeated per question** (review 2496, B09;
/// review 2498, R07). The table is a function of the bytes alone, and it was rebuilt from nothing
/// on every frame, every pointer event and every focus change — `Omitted::EveryPage` walking every
/// page's `/Annots` each time. So `/Fields`' own walk and the every-page table are each made once,
/// in [`Document::derived`] as `Lineages` is (ADR 2448), and a page's recovery goes on from the
/// first without a copy of it: where the page omits no root there is no more to make than the
/// answer. ADRs 4458, 11265.
pub(crate) fn field_table(document: &Document, omitted: Omitted<'_>) -> FieldTable {
    let tables = document.derived::<FieldTables>();
    let listed = tables.listed.get_or_init(|| listed_table(document));
    let Some(listed) = listed.as_ref() else {
        return FieldTable::default();
    };
    let mut walked = listed.walked.going_on();
    match omitted {
        Omitted::Listed => {}
        Omitted::OnPage(page) => recover_omitted(document, page, &mut walked),
        Omitted::Calculation => {
            let order = document.get_key(&listed.form, "CO");
            for entry in order.as_array().into_iter().flatten() {
                let Some(field) = entry.as_reference() else {
                    continue;
                };
                if walked.entered(field) {
                    continue;
                }
                if let Some(root) = named_root(document, field)
                    && !walked.entered(root)
                {
                    walked.walk(document, &Object::Reference(root), None);
                }
            }
        }
        Omitted::EveryPage => {
            return tables
                .every_page
                .get_or_init(|| {
                    let pages = crate::page::Pages::new(document);
                    for (_, id) in crate::page::once_each(document, &pages.indices()) {
                        let object = document.value_of(id);
                        if let Some(page) = object.as_dict() {
                            recover_omitted(document, page, &mut walked);
                        }
                    }
                    listed.with(walked)
                })
                .clone();
        }
    }
    listed.with(walked)
}

/// The last of `widgets` that a field names, and the field's name: what a pointer over `page` at
/// which those widgets are drawn is on. The answer [`Omitted::OnPage`]'s table holds.
///
/// Asked wherever the pointer moves, so it makes no table: a widget `/Fields` reaches is looked up
/// in an index made once, and only where one is reached by nothing listed are this page's omitted
/// roots walked, by themselves. A widget has one name in either, since no walk enters a node twice.
/// ADR 11265.
pub(super) fn last_named(
    document: &Document,
    page: &Dictionary,
    widgets: &[ObjectId],
) -> Option<(QualifiedName, ObjectId)> {
    if widgets.is_empty() {
        return None;
    }
    let tables = document.derived::<FieldTables>();
    let listed = tables
        .listed
        .get_or_init(|| listed_table(document))
        .as_ref()?;
    let mut recovered: Option<Walk<'_>> = None;
    for &widget in widgets.iter().rev() {
        if let Some(name) = listed.name_of(widget) {
            return Some((name.clone(), widget));
        }
        if listed.walked.entered(widget) {
            continue;
        }
        let omitted = recovered.get_or_insert_with(|| {
            let mut walked = listed.walked.going_on();
            recover_omitted(document, page, &mut walked);
            walked
        });
        if let Some((name, _)) = omitted.leaves.iter().find(|(_, leaf)| *leaf == widget) {
            return Some((name.clone(), widget));
        }
    }
    None
}

/// The field whose widgets include `widget`, under [`widgets_by_field_name`]'s name, with every
/// widget of it; `None` for a widget no field reaches.
///
/// An index from widget to name made once beside the every-page table, so that a focus change
/// costs a lookup rather than a scan of every field (review 2496, B09). Where two names reach one
/// widget the first in name order answers, as a scan of the table in its order would.
#[must_use]
pub fn field_of_widget(
    document: &Document,
    widget: ObjectId,
) -> Option<(QualifiedName, Vec<ObjectId>)> {
    let tables = document.derived::<FieldTables>();
    if tables.every_page.get().is_none() {
        // Made by the table's own route, which a reentrant `get_or_init` here could not call.
        let _ = field_table(document, Omitted::EveryPage);
    }
    let table = tables.every_page.get()?;
    let index = tables.by_widget.get_or_init(|| {
        let mut index = BTreeMap::new();
        for (position, (_, widgets)) in table.iter().enumerate() {
            for widget in widgets {
                index.entry(*widget).or_insert(position);
            }
        }
        index
    });
    table.entry(*index.get(&widget)?).cloned()
}

/// Asks `question` of [`widgets_by_field_name`]'s table as it is kept beside the document: lent, for
/// a caller that asks once an edit and would otherwise copy every field's entry each time.
pub(crate) fn of_every_field<R>(document: &Document, question: impl FnOnce(&FieldTable) -> R) -> R {
    let tables = document.derived::<FieldTables>();
    if tables.every_page.get().is_none() {
        let _ = field_table(document, Omitted::EveryPage);
    }
    match tables.every_page.get() {
        Some(table) => question(table),
        // The document has no `/Fields` array.
        None => question(&FieldTable::default()),
    }
}

/// The field tables kept beside one document: a function of its bytes alone (ADR 2448, 4458).
#[derive(Default)]
pub(crate) struct FieldTables {
    /// `/Fields` walked: the interactive form dictionary, the table and the fields entered;
    /// `None` for a document with no `/Fields` array.
    listed: OnceLock<Option<Listed>>,
    /// [`Omitted::EveryPage`]'s table.
    every_page: OnceLock<FieldTable>,
    /// Each widget's position in `every_page`, for [`field_of_widget`].
    by_widget: OnceLock<BTreeMap<ObjectId, usize>>,
}

/// `/Fields` walked once.
struct Listed {
    /// The interactive form dictionary.
    form: Dictionary,
    /// The walk, which a recovery goes on from.
    walked: Walk<'static>,
    /// The walk's table.
    table: FieldTable,
    /// Each widget's position in `table`, for [`last_named`].
    by_widget: OnceLock<BTreeMap<ObjectId, usize>>,
}

impl Listed {
    /// The table of this walk and what `more`, going on from it, reached.
    fn with(&self, more: Walk<'_>) -> FieldTable {
        // A recovery that found nothing leaves `/Fields`' own table, made once.
        if more.leaves.is_empty() {
            return self.table.clone();
        }
        let mut leaves = self.walked.leaves.clone();
        leaves.extend(more.leaves);
        FieldTable::from_leaves(leaves)
    }

    /// The name of the field `/Fields` reaches `widget` under.
    fn name_of(&self, widget: ObjectId) -> Option<&QualifiedName> {
        let index = self.by_widget.get_or_init(|| {
            let entries = self.table.iter().enumerate();
            entries
                .flat_map(|(position, (_, widgets))| {
                    widgets.iter().map(move |widget| (*widget, position))
                })
                .collect()
        });
        let (name, _) = self.table.entry(*index.get(&widget)?)?;
        Some(name)
    }
}

/// A walk of the field tree so far: each widget reached under its field's name in the order
/// reached, the fields entered, and each `/T` string's text decoded once.
#[derive(Default)]
struct Walk<'before> {
    /// The fields the walk this one goes on from entered.
    before: Option<&'before BTreeSet<ObjectId>>,
    /// Each widget and its field's name, in the order the walk reached them.
    leaves: Vec<(QualifiedName, ObjectId)>,
    /// The fields this walk entered.
    seen: BTreeSet<ObjectId>,
    /// Each `/T` string's text, keyed by where the document holds the string's bytes — held here,
    /// so the place is not reused — so that one indirect string named by every level of a chain is
    /// decoded once and its text shared (review 2496, B01).
    partials: HashMap<usize, (Arc<[u8]>, Arc<str>)>,
}

/// `/Fields` walked once: the form dictionary, the walk and its table.
fn listed_table(document: &Document) -> Option<Listed> {
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    //   `/AcroForm`; the catalog's own failure is recorded where the page tree reads it
    //   (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict()?.clone();
    let fields = document.get_key(&form, "Fields");
    let fields = fields.as_array().map(<[Object]>::to_vec)?;
    let mut walked = Walk::default();
    for field in &fields {
        let inherited = walked.ancestry(document, field);
        walked.walk(document, field, inherited);
    }
    let table = FieldTable::from_leaves(walked.leaves.clone());
    Some(Listed {
        form,
        walked,
        table,
        by_widget: OnceLock::new(),
    })
}

/// Walks every root `/Fields` omits that one page's widgets climb to (ADR 1653).
fn recover_omitted(document: &Document, page: &Dictionary, walked: &mut Walk<'_>) {
    let annotations = crate::annotation::page_annots(document, page);
    for entry in annotations.as_array().into_iter().flatten() {
        let Some(widget) = entry.as_reference() else {
            continue;
        };
        if walked.entered(widget) {
            continue;
        }
        let Some(root) = omitted_root(document, widget) else {
            continue;
        };
        // A root already walked whose walk did not reach this widget — a `/Parent` the root's
        // `/Kids` does not answer — leaves the widget out, as the `/Fields` walk would.
        if !walked.entered(root) {
            walked.walk(document, &Object::Reference(root), None);
        }
    }
}

/// The top of a widget annotation's `/Parent` chain, where something on the chain states a `/T`;
/// `None` for an annotation that is not a widget, and for a chain no `/T` names — §12.7.4.2's
/// "simply a Widget annotation".
fn omitted_root(document: &Document, widget: ObjectId) -> Option<ObjectId> {
    let object = document.value_of(widget);
    let dict = object.as_dict()?;
    if document
        .get_key(dict, "Subtype")
        .as_name()
        .map(Name::as_bytes)
        != Some(b"Widget")
    {
        return None;
    }
    named_root(document, widget)
}

/// The top of a dictionary's `/Parent` chain, where the dictionary or something above it states a
/// `/T`; `None` where nothing on the chain does.
///
/// The chain is followed by reference only, since a dictionary written inside its child has no
/// identity to be a root.
fn named_root(document: &Document, node: ObjectId) -> Option<ObjectId> {
    let mut named = false;
    let mut top = None;
    for (id, dict) in ancestors_of(document, node) {
        let Some(id) = id else {
            break;
        };
        named |= matches!(document.get_key(&dict, "T"), Object::String(_));
        top = Some(id);
    }
    top.filter(|_| named)
}

impl Walk<'_> {
    /// A walk that enters nothing this one entered, and holds only what it reaches itself.
    fn going_on(&self) -> Walk<'_> {
        Walk {
            before: Some(&self.seen),
            ..Walk::default()
        }
    }

    /// Whether this walk, or the one it goes on from, entered `field`.
    fn entered(&self, field: ObjectId) -> bool {
        self.seen.contains(&field) || self.before.is_some_and(|before| before.contains(&field))
    }

    /// The qualified name a `/Fields` entry's `/Parent` chain gives it, if any.
    ///
    /// `None` where the entry states no `/Parent`, or where nothing above it states a `/T` — the
    /// two cases in which the ancestry contributes no name — and a third, a chain that returns to a
    /// field it has passed, which is no hierarchy for §12.7.4.2 to name a field in.
    fn ancestry(&mut self, document: &Document, node: &Object) -> Option<QualifiedName> {
        let id = node.as_reference()?;
        let object = document.value_of(id);
        let parent = document
            .get_key(object.as_dict()?, "Parent")
            .as_dict()?
            .clone();
        // Nearest ancestor first, so the name is assembled by walking back down at the end.
        let mut partials: Vec<Arc<str>> = Vec::new();
        let mut walk = ancestors(document, parent);
        for (_, current) in walk.by_ref() {
            if let Object::String(bytes) = document.get_key(&current, "T") {
                partials.push(self.partial(&bytes));
            }
        }
        if walk.ending() == Some(Ending::Cycle) {
            return None;
        }
        // §12.7.4.2's separator, applied between the ancestors exactly as it is between a parent
        // and a child: this is the parent's own fully qualified name.
        let mut partials = partials.into_iter().rev();
        let top = QualifiedName::root(partials.next()?);
        Some(partials.fold(top, |name, partial| name.child(partial)))
    }

    /// Walks one node of the field tree, extending the qualified name as §12.7.4.2 states.
    ///
    /// `prefix` is the fully qualified name of this node's ancestors, or `None` where no ancestor
    /// states a `/T` — which is the state in which a node stating none itself is not a field.
    ///
    /// Taken with a stack of its own rather than by recursion, so that a tree as deep as a document
    /// makes it costs memory and never the thread's stack; children are pushed last first, so the
    /// fields are entered in the order recursion would enter them.
    fn walk(&mut self, document: &Document, node: &Object, prefix: Option<QualifiedName>) {
        let mut pending = vec![(node.clone(), prefix)];
        while let Some((node, prefix)) = pending.pop() {
            let Some(id) = node.as_reference() else {
                // A field has to be an indirect object for anything to name it; a direct
                // dictionary in `/Kids` has no identity a hide action could reach.
                continue;
            };
            if self.entered(id) {
                continue;
            }
            self.seen.insert(id);
            let resolved = document.value_of(id);
            let Some(dict) = resolved.as_dict() else {
                continue;
            };

            let name = self.qualified_name(document, dict, prefix);
            let kids = document.get_key(dict, "Kids");
            match kids.as_array() {
                Some(kids) if !kids.is_empty() => {
                    pending.extend(kids.iter().rev().map(|kid| (kid.clone(), name.clone())));
                }
                // A leaf: the field dictionary and its widget annotation merged into one —
                // unless §12.7.4.2 leaves it nameless, in which case it is "simply a Widget
                // annotation".
                _ => {
                    if let Some(name) = name {
                        self.leaves.push((name, id));
                    }
                }
            }
        }
    }

    /// This node's fully qualified name: the prefix, and its own `/T` if it has one.
    ///
    /// `None` where neither this dictionary nor any ancestor states a `/T`, which §12.7.4.2 makes
    /// the test for a dictionary that is "simply a Widget annotation" rather than a field. The
    /// *entry* is what the clause conditions on and not the string it holds, so a `/T` of zero
    /// length still names a field — a degenerate name is a name, and two fields sharing one are
    /// the case the same clause makes the writer answer for.
    fn qualified_name(
        &mut self,
        document: &Document,
        dict: &Dictionary,
        prefix: Option<QualifiedName>,
    ) -> Option<QualifiedName> {
        let Object::String(bytes) = document.get_key(dict, "T") else {
            return prefix;
        };
        let partial = self.partial(&bytes);
        Some(match prefix {
            // §12.7.4.2: "appending the child field's partial name to the parent's fully
            // qualified name, separated by a PERIOD" — a parent named by the empty string still
            // has a name, so the PERIOD is kept and its child `a` is `.a`, not the top-level `a`
            // beside it.
            Some(prefix) => prefix.child(partial),
            None => QualifiedName::root(partial),
        })
    }

    /// A `/T` string's text, decoded the first time these bytes are met.
    fn partial(&mut self, bytes: &Arc<[u8]>) -> Arc<str> {
        // The address names the bytes only while they are held, which the entry does.
        let address = bytes.as_ptr().addr();
        let (_, text) = self
            .partials
            .entry(address)
            .or_insert_with(|| (Arc::clone(bytes), Arc::from(pdf_syntax::text_string(bytes))));
        Arc::clone(text)
    }
}

/// Every widget in one field's subtree, which is what Table 241's *reference* form names.
///
/// ISO 32000-2 §12.7.6.3's Table 241 gives a `/Fields` element two spellings — "an indirect
/// reference to a field dictionary or (PDF 1.3) a text string representing the fully qualified
/// name of a field" — and Table 242 makes either of them reach further than the field itself:
///
/// > All descendants of the specified fields in the field hierarchy are reset as well.
///
/// **A field dictionary is not in general a widget annotation**, which is the whole reason this
/// exists. §12.7.4.1 merges the two into one dictionary only where a field has a single widget,
/// so a reference to a field with `/Kids` names an object no page draws — and a reader that took
/// the reference for a widget identity reset *nothing* for such a field and none of the
/// descendants of a non-terminal one. That is the shape §12.6.4.11's hide action does not have:
/// Table 214's `/T` names an annotation, and there the object identity in the file is the thing
/// to be hidden.
///
/// A leaf is kept whether or not §12.7.4.2 gives it a name, because the caller wants the
/// annotations to reset rather than the fields to list, and a `/Kids` entry with no `/T` of its
/// own is exactly the widget of the field that was named.
///
/// Guarded against a cycle for [`Walk::walk`]'s reason, and walked with a stack of its own for the
/// same reason: `/Kids` is the document's to write and §12.7.4.1 states no acyclicity rule.
///
/// Several fields are one walk, so that a widget two of them reach — one field named twice, or a
/// field and its ancestor — is reached once and the walk costs the hierarchy, not the list times
/// the hierarchy.
pub(crate) fn widgets_under(
    document: &Document,
    fields: impl IntoIterator<Item = ObjectId>,
) -> Vec<ObjectId> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<ObjectId> = fields.into_iter().collect();
    while let Some(node) = pending.pop() {
        if !seen.insert(node) {
            continue;
        }
        let object = document.value_of(node);
        let kids = object
            .as_dict()
            .map_or(Object::Null, |dict| document.get_key(dict, "Kids"));
        match kids.as_array() {
            Some(kids) if !kids.is_empty() => {
                pending.extend(kids.iter().rev().filter_map(Object::as_reference));
            }
            // A leaf: the field dictionary and its widget annotation merged into one, or a kid of
            // the referenced field that is simply a widget.
            _ => out.push(node),
        }
    }
    out
}
