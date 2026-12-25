//! ISO 32000-2 §12.7.8.3.3, Table 253's `/F`: a template page of a second file added with its
//! widgets and their fields, which are from then on fields of this document (ADR 10082).
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "test code: a missing value is a failure"
)]

use std::fmt::Write as _;

use pdf_model::forms_data::FormsData;
use pdf_model::view::{Entered, Imported, ViewState};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

/// A file of `objects`, numbered from 1, the first its catalog.
fn file(objects: &[&str]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let table = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// The document imported into: one page, one field `name` with a value, its font `/F` Helvetica.
fn target() -> Document {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [5 0 R] >>",
        "<< /Fields [5 0 R] /DR << /Font << /F 6 0 R >> >> /DA (/F 10 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [10 10 90 30] /FT /Tx /T (name) \
         /V (stored) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
}

/// The second file. Its template `order` holds the field `name`, whose font `/F` is Courier in
/// this file; `both`, a field of two widgets there and one on another page; and `sum`, which
/// calculates `name` twice over.
fn library() -> Document {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /Names << /Templates << /Names \
         [(order) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [11 0 R] >>",
        "<< /Type /Template /MediaBox [0 0 300 150] /Annots [7 0 R 9 0 R 10 0 R 12 0 R 13 0 R] >>",
        "<< /Fields [7 0 R 8 0 R 12 0 R] /CO [12 0 R] /DR << /Font << /F 6 0 R >> >> \
         /DA (/F 12 Tf 0 g) /Q 2 >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
        "<< /Type /Annot /Subtype /Widget /P 4 0 R /Rect [10 10 90 30] /FT /Tx /T (name) \
         /V (8) /StructParent 3 >>",
        "<< /FT /Tx /T (both) /V (twice) /Kids [9 0 R 10 0 R 11 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 4 0 R /Parent 8 0 R /Rect [10 40 90 60] >>",
        "<< /Type /Annot /Subtype /Widget /P 4 0 R /Parent 8 0 R /Rect [10 70 90 90] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /Parent 8 0 R /Rect [10 70 90 90] >>",
        "<< /Type /Annot /Subtype /Widget /P 4 0 R /Rect [100 10 180 30] /FT /Tx /T (sum) \
         /AA << /C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", [\"name\", \"name\"]\\)) \
         >> >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoTo /D [3 0 R /Fit] >> >>",
    ])
}

/// `document`'s state once a template dictionary with `entries` beside its `/TRef` was imported
/// and the second file handed over, and what the supply said.
fn supplied(document: &Document, library: &Document, entries: &str) -> (ViewState, Imported) {
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ << /TRef << /Name (order) \
         /F (lib.pdf) >> {entries} >> ] >> ] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    let file = Document::open(bytes.into_bytes()).expect("an FDF file");
    let mut view = ViewState::of(document);
    view.import(document, &FormsData::read(&file).expect("an FDF catalog"));
    let outcome = view.supply_named_pages(document, "lib.pdf", library);
    assert_eq!(outcome.pages, 1, "{:?}", outcome.refused);
    (view, outcome)
}

fn standing(document: &Document, view: &ViewState) -> Document {
    view.document_with_supplement(document)
        .expect("a page was supplied")
}

fn value(document: &Document, view: &ViewState, name: &str) -> Option<String> {
    view.field_value(document, name).map(|shown| shown.text)
}

/// The text the added page draws.
fn added_text(document: &Document, view: &ViewState) -> String {
    let page = view
        .appended_page(document, &pdf_model::Pages::new(document), 0)
        .expect("the added page");
    let drawn = pdf_model::content::interpret_with(document, &page, view);
    assert!(drawn.unsupported.is_empty(), "{:?}", drawn.unsupported);
    drawn.text
}

/// The saved file, opened again.
fn saved(document: &Document, view: &ViewState) -> Document {
    let written = view.save(document).expect("the save");
    assert_eq!(written.unwritten_pages, 0);
    Document::open(written.bytes).expect("the saved file opens")
}

fn typed(text: &str) -> Entered {
    Entered::Text(text.to_owned())
}

fn form(document: &Document) -> Dictionary {
    let catalog = document.catalog().expect("a catalog");
    document
        .get_key(&catalog, "AcroForm")
        .as_dict()
        .cloned()
        .expect("a form")
}

fn field(document: &Document, name: &str) -> Vec<ObjectId> {
    pdf_model::view::widgets_by_field_name(document)
        .widgets_of(&pdf_model::view::FieldAddress::addressed(name))
        .cloned()
        .unwrap_or_default()
}

/// The finding: the page came and its form did not. Table 252's `/Rename` "[d]efault value:
/// true", so the field whose name is taken is renamed (ADR 6157's rule) and the others are not.
#[test]
fn a_template_of_another_file_comes_with_its_form() {
    let (document, library) = (target(), library());
    let (view, outcome) = supplied(&document, &library, "");
    let standing = standing(&document, &view);
    let text = added_text(&standing, &view);
    assert!(text.contains('8') && text.contains("twice"), "{text:?}");
    assert_eq!(
        value(&standing, &view, "P1_order_0_name").as_deref(),
        Some("8")
    );
    assert_eq!(value(&standing, &view, "both").as_deref(), Some("twice"));
    assert_eq!(value(&standing, &view, "name").as_deref(), Some("stored"));
    let page = view
        .appended_page(&standing, &pdf_model::Pages::new(&standing), 0)
        .expect("the page");
    assert_eq!(pdf_model::form::fields(&standing, &page, &view).len(), 3);
    // The file is what it was.
    assert_eq!(field(&document, "both"), []);
    // What did not come is said: the link to that file's other page, the structure's place.
    assert_eq!(outcome.refused.len(), 2, "{:?}", outcome.refused);
}

/// Table 252: under `true` "fields with such conflicting names shall be renamed", so the values
/// the FDF file states are the brought field's and this document's own is left alone.
#[test]
fn a_renamed_field_takes_the_values_of_its_template() {
    let (document, library) = (target(), library());
    let (view, outcome) = supplied(
        &document,
        &library,
        "/Rename true /Fields [<< /T (name) /V (21) >>]",
    );
    let standing = standing(&document, &view);
    assert_eq!(outcome.widgets, 1, "{:?}", outcome.refused);
    assert_eq!(
        value(&standing, &view, "P1_order_0_name").as_deref(),
        Some("21")
    );
    assert_eq!(value(&standing, &view, "name").as_deref(), Some("stored"));
    assert!(added_text(&standing, &view).contains("21"));
}

/// Under `false` the fields "shall not be renamed; this results in multiple fields with the same
/// name in the target document", and one value is every one's.
#[test]
fn a_field_not_renamed_is_one_with_the_documents_own() {
    let (document, library) = (target(), library());
    let (mut view, outcome) = supplied(
        &document,
        &library,
        "/Rename false /Fields [<< /T (name) /V (21) >>]",
    );
    let standing = standing(&document, &view);
    assert_eq!(outcome.widgets, 2, "{:?}", outcome.refused);
    assert_eq!(field(&standing, "name").len(), 2);
    assert!(added_text(&standing, &view).contains("21"));
    assert_eq!(view.set_field(&standing, "name", &typed("33")), 2);
    let reread = saved(&standing, &view);
    for widget in field(&reread, "name") {
        let object = reread.get(widget);
        let stated = reread.get_key(object.as_dict().expect("a widget"), "V");
        assert!(matches!(stated, Object::String(text) if &*text == b"33"));
    }
}

/// Table 224's `/CO`: "the calculation order in which their values will be recalculated when the
/// value of any field changes", which the brought calculation is now part of. Its script names
/// `name`, which is not renamed here.
#[test]
fn a_brought_calculation_runs_when_a_person_types() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "/Rename false");
    let standing = standing(&document, &view);
    view.set_field(&standing, "name", &typed("5"));
    view.commit_field(&standing, "name");
    assert_eq!(value(&standing, &view, "sum").as_deref(), Some("10"));
}

/// §12.7.4.1: a field's `/Kids` are its widgets, and the one on a page that did not come is not
/// among them; a value typed is both of the others'.
#[test]
fn a_field_of_several_widgets_keeps_those_on_the_page() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "");
    let standing = standing(&document, &view);
    let widgets = field(&standing, "both");
    assert_eq!(widgets.len(), 2);
    assert_eq!(view.set_field(&standing, "both", &typed("again")), 2);
    let reread = saved(&standing, &view);
    assert_eq!(
        field(&reread, "both"),
        widgets,
        "the numbers are the save's"
    );
    let page = pdf_model::Pages::new(&reread).get(1).expect("the page");
    assert_eq!(page.id, view_page(&view));
    for widget in widgets {
        let object = reread.get(widget);
        let dict = object.as_dict().expect("a widget");
        assert_eq!(dict.get("P").and_then(Object::as_reference), page.id);
        let parent = reread.get_key(dict, "Parent");
        let parent = parent.as_dict().expect("the field");
        let kids = reread.get_key(parent, "Kids");
        assert_eq!(kids.as_array().map(<[Object]>::len), Some(2));
    }
}

fn view_page(view: &ViewState) -> Option<ObjectId> {
    match view.appended_pages() {
        [pdf_model::view::AppendedPage::Named(id)] => Some(*id),
        _ => None,
    }
}

/// §12.7.4.3: a `/DA`'s font is a name in the form's `/DR`. Two files give `/F` two fonts, and
/// each field keeps its own; and §12.7.3's `/Q`, which the brought fields inherited from a form
/// that is not here, is theirs still.
#[test]
fn two_fonts_of_one_name_stay_two() {
    let (document, library) = (target(), library());
    let (view, _) = supplied(&document, &library, "");
    let standing = standing(&document, &view);
    for document in [&standing, &saved(&standing, &view)] {
        let form = form(document);
        let defaults = document.get_key(&form, "DR");
        let fonts = document.get_key(defaults.as_dict().expect("/DR"), "Font");
        let fonts = fonts.as_dict().expect("/Font");
        let base = |name: &str| {
            let font = document.get_key(fonts, name);
            let font = font.as_dict().cloned().expect("a font");
            document.get_key(&font, "BaseFont")
        };
        assert!(matches!(base("F"), Object::Name(name) if name.as_bytes() == b"Helvetica"));
        assert!(matches!(base("F_1"), Object::Name(name) if name.as_bytes() == b"Courier"));
        let widget = document.get(field(document, "P1_order_0_name")[0]);
        let widget = widget.as_dict().expect("the widget");
        assert!(
            matches!(widget.get("DA"), Some(Object::String(stated)) if &**stated == b"/F_1 12 Tf 0 g"),
            "{widget:?}"
        );
        assert_eq!(widget.get("Q"), Some(&Object::Integer(2)));
        assert!(widget.get("StructParent").is_none());
    }
}

/// The saved file holds what was on the screen: the same fields with the same values, one typed
/// over, drawn alike, and nothing in it names an object it does not define.
#[test]
fn the_saved_file_opens_to_the_same_form() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "/Fields [<< /T (both) /V (fdf) >>]");
    let standing = standing(&document, &view);
    view.set_field(&standing, "P1_order_0_name", &typed("77"));
    let shown = added_text(&standing, &view);
    // Whether or not the caller holds the document the state stands with.
    for opened in [&document, &standing] {
        let reread = saved(opened, &view);
        let fresh = ViewState::of(&reread);
        let page = pdf_model::Pages::new(&reread).get(1).expect("the page");
        let drawn = pdf_model::content::interpret_with(&reread, &page, &fresh);
        assert_eq!(drawn.text, shown);
        for (name, expected) in [
            ("P1_order_0_name", "77"),
            ("both", "fdf"),
            ("name", "stored"),
        ] {
            assert_eq!(value(&reread, &fresh, name).as_deref(), Some(expected));
        }
        let names = |document: &Document| {
            pdf_model::view::widgets_by_field_name(document)
                .keys()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&reread), names(&standing));
        for id in view.supplement().expect("it stands").objects().keys() {
            assert_references_defined(&reread, &reread.get(*id));
        }
    }
}

fn assert_references_defined(document: &Document, object: &Object) {
    match object {
        Object::Reference(id) => assert!(!document.get(*id).is_null(), "{id:?}"),
        Object::Array(items) => items
            .iter()
            .for_each(|item| assert_references_defined(document, item)),
        Object::Dictionary(dict) => dict
            .iter()
            .for_each(|(_, value)| assert_references_defined(document, value)),
        Object::Stream(stream) => stream
            .dict
            .iter()
            .for_each(|(_, value)| assert_references_defined(document, value)),
        _ => {}
    }
}

/// An undo takes back the page and everything that came with it, and the save is the file's own.
#[test]
fn an_undo_takes_the_form_back_with_the_page() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "");
    let standing = standing(&document, &view);
    view.clear_added_pages();
    assert_eq!(view.appended_pages(), []);
    let back = view
        .document_with_supplement(&standing)
        .expect("the document is another one again");
    assert!(back.supplement().is_none());
    assert_eq!(field(&back, "both"), []);
    assert_eq!(value(&back, &view, "name").as_deref(), Some("stored"));
    assert!(view.save(&back).expect("a save").unchanged);
}

/// A second supply stands on the first: both pages' fields are there, under names of their own.
#[test]
fn a_second_file_is_added_to_the_first() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "");
    let once = standing(&document, &view);
    let bytes = "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ << /TRef << /Name (order) \
                 /F (lib.pdf) >> >> ] >> ] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    let file = Document::open(bytes.as_bytes().to_vec()).expect("an FDF file");
    view.import(&once, &FormsData::read(&file).expect("an FDF catalog"));
    let outcome = view.supply_named_pages(&once, "lib.pdf", &library);
    assert_eq!(outcome.pages, 1, "{:?}", outcome.refused);
    let twice = standing(&once, &view);
    for name in [
        "P1_order_0_name",
        "both",
        "P2_order_0_name",
        "P2_order_0_both",
    ] {
        assert!(!field(&twice, name).is_empty(), "{name}");
    }
    let reread = saved(&twice, &view);
    assert_eq!(pdf_model::Pages::new(&reread).len(), 3);
    assert_eq!(field(&reread, "P2_order_0_both").len(), 2);
}

/// A person's own note on the added page is on it in the file, beside the annotations it came
/// with: the page is one object, and both name it.
#[test]
fn a_note_on_the_added_page_is_saved_with_it() {
    let (document, library) = (target(), library());
    let (mut view, _) = supplied(&document, &library, "");
    let standing = standing(&document, &view);
    let page = view_page(&view).expect("the page");
    view.add_note(&standing, page, [50.0, 100.0], "mine");
    let reread = saved(&standing, &view);
    let object = reread.get(page);
    let annotations = reread.get_key(object.as_dict().expect("the page"), "Annots");
    assert_eq!(
        annotations.as_array().map(<[Object]>::len),
        Some(7),
        "five, a note, its popup"
    );
    let on_page = pdf_model::Pages::new(&reread).get(1).expect("the page");
    assert_eq!(on_page.id, Some(page));
    assert_eq!(field(&reread, "both").len(), 2);
}

/// A template that cannot come whole leaves nothing of itself: the one after it is supplied as
/// though it had been alone, and nothing in the file names what was taken back.
#[test]
fn a_template_refused_takes_back_what_it_had_added() {
    let document = target();
    let nested = format!("{}{}", "[".repeat(40), "]".repeat(40));
    let deep = format!(
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /FT /Tx /T (deep) /DA (/F 9 Tf) \
         /X {nested} >>"
    );
    let library = file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /Names << /Templates << /Names \
         [(deep) 7 0 R (order) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        "<< /Type /Template /MediaBox [0 0 300 150] /Annots [6 0 R] >>",
        "<< /Fields [6 0 R 8 0 R] /DR << /Font << /F 9 0 R >> >> >>",
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /FT /Tx /T (kept) \
         /DA (/F 12 Tf 0 g) /V (8) >>",
        "<< /Type /Template /MediaBox [0 0 300 150] /Annots [8 0 R] >>",
        &deep,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
    ]);
    let bytes = "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ << /TRef << /Name (deep) \
                 /F (lib.pdf) >> >> << /TRef << /Name (order) /F (lib.pdf) >> >> ] >> ] >> >>\n\
                 endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    let file = Document::open(bytes.as_bytes().to_vec()).expect("an FDF file");
    let mut view = ViewState::of(&document);
    view.import(&document, &FormsData::read(&file).expect("an FDF catalog"));
    let outcome = view.supply_named_pages(&document, "lib.pdf", &library);
    assert_eq!(
        (outcome.pages, outcome.refused.len()),
        (1, 1),
        "{outcome:?}"
    );
    let standing = standing(&document, &view);
    assert_eq!(field(&standing, "deep"), []);
    assert!(added_text(&standing, &view).contains('8'));
    let reread = saved(&standing, &view);
    for id in view.supplement().expect("it stands").objects().keys() {
        assert_references_defined(&reread, &reread.get(*id));
    }
}
