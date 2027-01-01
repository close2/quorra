//! The data of an XFA form, kept when the form itself goes (ADR 11619).
//!
//! ISO 19005-2 section 6.4.2 and ISO 19005-4 section 6.4.2 forbid the `/XFA` entry, which holds two things:
//! the template a form is laid out from, and the values people wrote into it. ISO 19005-2's Annex D says where
//! the second may stay: the `datasets` element is conserved as a stream in a name tree, the value of the key
//! `XFAResources` of the catalog's `Names` dictionary.
//!
//! So at part 2 the element is filed there wherever the form goes, and nothing is asked: the file keeps more
//! and shows the same. ISO 19005-4 has no such annex, and its catalog gets none.
//!
//! The same annex bars a reader from drawing what is filed there, so for a form whose pages a reader was to
//! lay out (`/NeedsRendering`, ISO 32000-2 §7.7.2's Table 29) the data would be in the file and seen by
//! nobody. [`for_a_page`] is that element for a page of its own, where the configuration asks for one.

use std::collections::BTreeMap;

use pdf_archive::Part;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::prepare::Spare;
use super::{ArchivePlan, hexadecimal, sites};

/// The row this answers.
pub(super) const ROW: &str = "forms/no-xfa-key";

/// The key Annex D names.
const RESOURCES: &str = "XFAResources";

/// The name the data is filed under: the element's own, which ISO 32000-2 §K.2 gives its packet.
const FILED_AS: &[u8] = b"datasets";

/// What the report and the file's history say of the page holding the data of a form nobody here lays out.
pub(super) const PAGE_SUBJECT: &str = "the data of this document's XFA form, as its datasets element \
     writes it (the form's own pages were to be laid out from its template, which this file no longer \
     holds; the other pages are the ones its producer wrote for a reader that does not lay the form out)";

/// Why a form nobody here lays out stays where its data cannot be read.
pub(super) const NO_DATA: &str = "this document states NeedsRendering true, so its pages are to be laid \
     out from its XFA template, and this configuration takes the template out only with the form's data set \
     on a page. The XFA resource holds no datasets element this reader can read, so nothing of the form \
     would be left to show";

/// The file with the form's data filed as Annex D says.
pub(super) struct Filed {
    /// The file converted in the source's place.
    pub(super) document: Document,
    /// How long the data is.
    bytes: usize,
}

impl Filed {
    /// What was done, for the report and the file's history.
    pub(super) fn sentence(&self) -> String {
        format!(
            "the data of the XFA form, its datasets element of {} bytes, is kept in the XFAResources name \
             tree of the document catalog's Names dictionary, where ISO 19005-2 Annex D puts it; no reader \
             draws it from there",
            self.bytes
        )
    }
}

/// Whether `plan` takes the form out of `document`.
fn goes(document: &Document, plan: &ArchivePlan) -> bool {
    !plan.stopped.stops_at(ROW)
        && plan.authorised_at(ROW).xfa_form
        && (plan.forms.remove_dynamic_xfa || !sites::xfa_form_is_dynamic(document))
}

/// `document` with the data of its form in the place Annex D gives it. `None` at part 4, where the form stays,
/// where it holds no data, and where the catalog files something under that key already.
pub(super) fn filed(document: &Document, plan: &ArchivePlan) -> Option<Filed> {
    if plan.target.part() != Part::Two || !goes(document, plan) {
        return None;
    }
    let data = pdf_model::xfa::datasets_element(document)?;
    let catalog_at = document.trailer().get("Root")?.as_reference()?;
    let mut catalog = document.get(catalog_at).as_dict()?.clone();
    let stated = catalog.get("Names").cloned();
    let held = stated.as_ref().map(|names| document.resolve(names));
    let mut names = match held {
        None | Some(Object::Null) => Dictionary::new(),
        Some(Object::Dictionary(names)) => names,
        Some(_) => return None,
    };
    if !document.get_key(&names, RESOURCES).is_null() {
        return None;
    }
    let at = Spare::of(document).take(document)?;
    let mut tree = Dictionary::new();
    tree.insert(
        Name::new(&b"Names"[..]),
        Object::Array(vec![Object::String(FILED_AS.into()), Object::Reference(at)].into()),
    );
    names.insert(Name::new(RESOURCES.as_bytes()), Object::Dictionary(tree));
    let stream = hexadecimal::repaired(&super::nesting::plain(Dictionary::new()), &data)?;
    let mut written = BTreeMap::from([(at, stream)]);
    if let Some(shared) = stated.as_ref().and_then(Object::as_reference) {
        written.insert(shared, Object::Dictionary(names));
    } else {
        catalog.insert(Name::new(&b"Names"[..]), Object::Dictionary(names));
        written.insert(catalog_at, Object::Dictionary(catalog));
    }
    Some(Filed {
        document: super::as_drawn::second_file(document, &written)?,
        bytes: data.len(),
    })
}

/// Whether the configuration asks for the data of `document`'s form on a page.
pub(super) fn asks_for_a_page(document: &Document, plan: &ArchivePlan) -> bool {
    plan.forms.dynamic_data_as_pages && goes(document, plan) && sites::xfa_form_is_dynamic(document)
}

/// The data of a form nobody here lays out, where the configuration asks for it on a page.
pub(super) fn for_a_page(document: &Document, plan: &ArchivePlan) -> Option<Vec<u8>> {
    asks_for_a_page(document, plan)
        .then(|| pdf_model::xfa::datasets_element(document))
        .flatten()
}
