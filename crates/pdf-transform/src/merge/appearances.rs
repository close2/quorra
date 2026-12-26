//! The appearances a source asked every reader to construct, constructed once by the merge
//! (ADR 7470).
//!
//! ISO 32000-2 §12.7.3's Table 224 makes `/NeedAppearances`
//!
//! > A flag specifying whether to construct appearance streams and appearance dictionaries for
//! > all widget annotations in the document
//!
//! and binds the writer with
//!
//! > A PDF writer shall include this key, with a value of true , if it has not provided
//! > appearance streams for all visible widget annotations present in the document.
//!
//! The flag is one entry for the whole document, so a merged document cannot state it for one
//! source's widgets and not another's. Writing it because one source did asks every reader to
//! redraw every other source's fields too, replacing the appearances their producers drew. The
//! writer obligation has a second way to be met, and it is the one this module takes: **the
//! merge provides the appearances itself**, by §12.7.4.3's construction — the variable-text
//! clause `CLAUDE.md`'s authoring line already sanctions (`pdf_model::variable_text`) — and then
//! has nothing left to ask for.
//!
//! Every text and choice widget of the asking source that crosses is given the appearance a
//! reader of that source draws, not only those without an `/AP`: under the flag a stored stream
//! beside such a field is one that source's readers redrew, keeping the stream's own marks and
//! laying the value out again inside it (`pdf_model::appearance::for_widget_in`), and a widget with
//! no stream is constructed whole. Those are the two types §12.7.4.3's construction is about, and this tree's
//! reader sets aside no other stored appearance under the flag (`pdf_model::appearance::regenerates`),
//! so a button's or a signature's stored `/AP` crosses as the producer drew it.
//!
//! **Where an appearance is still not provided, the flag stays.** A button or signature widget with
//! no normal appearance is not built here (§12.7.5.2's states are artwork, as the archive
//! conversion does not build them either), and a construction that owes part of its drawing
//! (`Written::owed`) is not frozen into a file. Either leaves the merged
//! document with a widget whose appearance is not provided, so Table 224 still requires the flag,
//! and the report names each such field by source. ADR 3972's warning then still tells the other
//! sources what the flag costs them.

use std::collections::BTreeMap;

use pdf_model::appearance::SubsetNames;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::serialize::MAX_FIELD_DEPTH;

use super::PlacedPage;
use crate::form_subset::FormSubset;

/// What one source's `/NeedAppearances` asked of the merge, and what the merge built.
#[derive(Debug, Default)]
pub(super) struct Constructed {
    /// Whether the source states `/NeedAppearances true`.
    pub(super) asks: bool,
    /// Each crossing widget of an asking source, and its constructed normal appearance in the
    /// source's numbering, font streams still direct.
    pub(super) by_widget: BTreeMap<ObjectId, Object>,
    /// The fields whose widget this merge could not construct, by fully qualified name.
    pub(super) refused: Vec<String>,
}

/// Per document, the appearances the merged pages need constructed.
///
/// One [`SubsetNames`] serves the whole merge, because §9.9.2 asks for distinct tags "in the
/// same PDF file". The record reads the names already stated from the first document a subset
/// is named against; a tag is a digest of the program and the glyphs kept, so another source's
/// subset under the same tag would be the same subset.
pub(super) fn plan(
    documents: &[Document],
    pages: &[PlacedPage],
    forms: &[FormSubset],
) -> Vec<Constructed> {
    let mut names = SubsetNames::default();
    documents
        .iter()
        .enumerate()
        .map(|(at, document)| {
            let mut constructed = Constructed {
                asks: asks(document),
                ..Constructed::default()
            };
            if !constructed.asks {
                return constructed;
            }
            for page in pages.iter().filter(|page| page.at == at) {
                let (objects, direct) = widgets(document, page.id);
                if direct > 0 {
                    constructed.refused.push(format!(
                        "{direct} widget(s) written directly into a page's /Annots"
                    ));
                }
                for widget in objects {
                    if forms.get(at).is_some_and(|form| form.prunes(widget))
                        || constructed.by_widget.contains_key(&widget)
                    {
                        continue;
                    }
                    let Some(dict) = document.value_of(widget).as_dict().cloned() else {
                        constructed.refused.push(field_named(document, widget));
                        continue;
                    };
                    if !holds_variable_text(document, &dict) {
                        // Not set aside by the flag (`pdf_model::appearance::regenerates`): a stored
                        // normal appearance is what every reader draws, and none is a widget unprovided.
                        if !states_a_normal_appearance(document, &dict) {
                            constructed.refused.push(field_named(document, widget));
                        }
                        continue;
                    }
                    let built = pdf_model::appearance::for_widget_in(document, &dict, &mut names)
                        .filter(|built| built.owed.is_none());
                    match built {
                        Some(built) => {
                            constructed.by_widget.insert(widget, built.stream);
                        }
                        None => constructed.refused.push(field_named(document, widget)),
                    }
                }
            }
            constructed.refused.sort_unstable();
            constructed.refused.dedup();
            constructed
        })
        .collect()
}

/// Whether the document's interactive form states `/NeedAppearances true`.
fn asks(document: &Document) -> bool {
    let Ok(catalog) = document.catalog() else {
        return false;
    };
    let form = document.get_key(&catalog, "AcroForm");
    form.as_dict().is_some_and(|form| {
        matches!(
            document.get_key(form, "NeedAppearances"),
            Object::Boolean(true)
        )
    })
}

/// The widget annotations a page's `/Annots` lists as objects of their own, and how many it
/// writes straight into the array.
///
/// A widget written into the array is a value the page's copy carries as it is: it has no number
/// to be rebuilt under, so it is not constructed and [`plan`] counts it refused.
fn widgets(document: &Document, page: ObjectId) -> (Vec<ObjectId>, usize) {
    let is_widget = |dict: &Dictionary| {
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Widget")
    };
    let annots = document
        .get_key_of(page, "Annots")
        .map(|value| document.resolve(&value));
    let mut objects = Vec::new();
    let mut direct = 0_usize;
    for entry in annots
        .as_ref()
        .and_then(Object::as_array)
        .unwrap_or_default()
    {
        match entry {
            Object::Reference(id) => {
                let (id, widget) = document.place_of(*id);
                if widget.as_dict().is_some_and(is_widget) {
                    objects.push(id);
                }
            }
            Object::Dictionary(dict) if is_widget(dict) => direct = direct.saturating_add(1),
            _ => {}
        }
    }
    (objects, direct)
}

/// Whether this widget's field is a text or a choice field, `/FT` read up the `/Parent` chain
/// because Table 226 makes it inheritable.
///
/// §12.7.4.3's subject is a field "that may contain text whose value is not known until viewing
/// time", and only those two types hold such text: a button's states are artwork its value selects
/// among, and a signature's appearance is the signer's. So only these have their stored appearance
/// set aside under the flag — this tree's reader's own reading (`pdf_model::appearance::regenerates`)
/// — and only these are constructed here.
fn holds_variable_text(document: &Document, widget: &Dictionary) -> bool {
    let mut node = widget.clone();
    for _ in 0..MAX_FIELD_DEPTH {
        if let Some(kind) = document.get_key(&node, "FT").as_name() {
            return matches!(kind.as_bytes(), b"Tx" | b"Ch");
        }
        let Some(parent) = node.get("Parent").and_then(Object::as_reference) else {
            return false;
        };
        let Some(next) = document.value_of(parent).as_dict().cloned() else {
            return false;
        };
        node = next;
    }
    false
}

/// Whether a widget's appearance dictionary states a normal appearance (Table 170's `/N`).
fn states_a_normal_appearance(document: &Document, widget: &Dictionary) -> bool {
    let appearance = document.get_key(widget, "AP");
    appearance
        .as_dict()
        .is_some_and(|appearance| appearance.get("N").is_some())
}

/// A widget's field, by §12.7.4.2's fully qualified name, or by object where it has none.
fn field_named(document: &Document, widget: ObjectId) -> String {
    pdf_model::view::field_of_widget(document, widget).map_or_else(
        || format!("the field of object {}", widget.number),
        |(name, _)| name.to_string(),
    )
}
