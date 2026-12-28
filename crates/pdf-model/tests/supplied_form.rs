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
        .pages_of(document)
        .get(pdf_model::Pages::new(document).len())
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
        .pages_of(&standing)
        .get(pdf_model::Pages::new(&standing).len())
        .expect("the page");
    assert_eq!(pdf_model::form::fields(&standing, &page, &view).len(), 3);
    // The file is what it was.
    assert_eq!(field(&document, "both"), []);
    // What did not come is said: the link to that file's other page, the structure's place.
    assert_eq!(outcome.refused.len(), 2, "{:?}", outcome.refused);
}

/// The page's form joins this document's wherever §7.3.10 lets the trailer lead to the catalog:
/// here `/Root` names an object that is itself a reference to it, and the form is direct in it.
#[test]
fn a_catalog_reached_through_a_reference_takes_the_brought_form() {
    let document = file(&[
        "7 0 R",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [5 0 R] >>",
        "null",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [10 10 90 30] /FT /Tx /T (name) \
         /V (stored) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
         /DR << /Font << /F 6 0 R >> >> /DA (/F 10 Tf 0 g) >> >>",
    ]);
    let (view, _) = supplied(&document, &library(), "");
    let standing = standing(&document, &view);
    assert_eq!(value(&standing, &view, "both").as_deref(), Some("twice"));
    assert_eq!(value(&standing, &view, "name").as_deref(), Some("stored"));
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

/// How many places name [`LONG`] bytes in the fixtures below: two hundred megabytes of saved file,
/// a string being written in hexadecimal, from a file of a hundred and fifty kilobytes.
const PLACES: usize = 1000;
/// The length of the string they name.
const LONG: usize = 100 * 1024;

/// `places` references to object `number`, in an array.
fn array_naming(number: usize, places: usize) -> String {
    format!("[{}]", format!("{number} 0 R ").repeat(places))
}

/// A second file whose template `order` holds one widget, its `/MK` naming one long string in
/// `places` places.
fn library_naming_one_string(places: usize) -> Document {
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /FT /Tx /T (kept) \
         /DA (/F 12 Tf 0 g) /V (8) /MK << /X {} >> >>",
        array_naming(6, places)
    );
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> /Names << /Templates << \
         /Names [(order) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        "<< /Type /Template /MediaBox [0 0 300 150] /Annots [5 0 R] >>",
        &widget,
        &format!("({})", "a".repeat(LONG)),
    ])
}

/// The page `order` of another file, asked for by an FDF file.
fn asks_for_the_page() -> FormsData {
    let bytes = "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ << /TRef << /Name (order) \
                 /F (lib.pdf) >> >> ] >> ] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    let file = Document::open(bytes.as_bytes().to_vec()).expect("an FDF file");
    FormsData::read(&file).expect("an FDF catalog")
}

fn cuts(document: &Document) -> Vec<&'static str> {
    document.cuts().iter().map(|cut| cut.bound.name).collect()
}

/// **What a brought page makes a save write is counted when it is brought** (ADR 10226). One
/// string is shared by the places that name it here and written out in each of them, so the page
/// is refused by the allowance's name while nothing of it is in the document, and a person's work
/// is saved as if it had not been asked for.
#[test]
fn a_page_past_what_a_save_may_write_is_refused_at_the_import() {
    let (document, library) = (target(), library_naming_one_string(PLACES));
    let mut view = ViewState::of(&document);
    assert_eq!(view.set_field(&document, "name", &typed("mine")), 1);
    view.import(&document, &asks_for_the_page());
    let outcome = view.supply_named_pages(&document, "lib.pdf", &library);
    assert_eq!(
        (outcome.pages, outcome.refused.len()),
        (0, 1),
        "{outcome:?}"
    );
    assert!(outcome.refused[0].contains("allowance"), "{outcome:?}");
    assert_eq!(cuts(&library), ["model/fdf-copied-bytes"]);
    assert!(view.supplement().is_none() && view.appended_pages().is_empty());
    let written = view.save(&document).expect("the save");
    assert!(
        written.bytes.len() < 1 << 20,
        "{} bytes",
        written.bytes.len()
    );
    let reread = Document::open(written.bytes).expect("the saved file opens");
    let fresh = ViewState::of(&reread);
    assert_eq!(value(&reread, &fresh, "name").as_deref(), Some("mine"));
}

/// The same string named in a few places is a page like any other.
#[test]
fn a_page_within_what_a_save_may_write_is_added() {
    let (document, library) = (target(), library_naming_one_string(3));
    let (view, outcome) = supplied(&document, &library, "");
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    let standing = standing(&document, &view);
    let written = view.save(&standing).expect("the save").bytes.len();
    assert!(written > 6 * LONG, "each place is written: {written}");
}

/// A value of an FDF file is copied by the same rule, so a field's action naming one string in a
/// thousand places is refused for that field, and the value beside it still arrives.
#[test]
fn a_value_past_what_a_save_may_write_is_not_imported() {
    let document = target();
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (name) /V (21) /A << /S /URI /URI (u) /X {} \
         >> >> ] >> >>\nendobj\n2 0 obj\n({})\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n",
        array_naming(2, PLACES),
        "a".repeat(LONG)
    );
    let file = Document::open(bytes.into_bytes()).expect("an FDF file");
    let data = FormsData::read(&file).expect("an FDF catalog");
    assert_eq!(cuts(&file), ["model/fdf-copied-bytes"]);
    assert!(data.fields[0].actions.is_none());
    let mut view = ViewState::of(&document);
    view.import(&document, &data);
    assert_eq!(value(&document, &view, "name").as_deref(), Some("21"));
    let written = view.save(&document).expect("the save").bytes.len();
    assert!(written < 1 << 20, "{written} bytes");
}

/// A template of this document is written again for each page it is added as (ADR 6157), so an FDF
/// file that asks for one a thousand times over is held to the same figure.
#[test]
fn the_pages_of_this_documents_own_templates_are_counted_too() {
    const PAGES: usize = 1000;
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /FT /Tx /T (kept) /V ({}) >>",
        "a".repeat(LONG)
    );
    let document = file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> /Names << /Templates << \
         /Names [(own) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        "<< /Type /Template /MediaBox [0 0 300 150] /Annots [5 0 R] >>",
        &widget,
    ]);
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [{}] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n\
         %%EOF\n",
        "<< /Templates [ << /TRef << /Name (own) >> >> ] >> ".repeat(PAGES)
    );
    let fdf = Document::open(bytes.into_bytes()).expect("an FDF file");
    let mut view = ViewState::of(&document);
    let outcome = view.import(&document, &FormsData::read(&fdf).expect("an FDF catalog"));
    let added = view.appended_pages().len();
    assert!(added > 100 && added < PAGES, "{added} pages");
    let refused = outcome.refused.iter();
    let refused = refused.filter(|line| line.contains("own is not added"));
    assert_eq!(refused.count(), PAGES.saturating_sub(added));
    assert_eq!(cuts(&document), ["model/fdf-copied-bytes"]);
}

/// A document whose one named page `own` is `template`, with `node` in its page tree's root, and
/// `rest` after them from object 5 on.
fn with_a_template(node: &str, template: &str, rest: &[&str]) -> Document {
    let tree = format!("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 {node} >>");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> \
         /Names << /Pages << /Names [(own) 4 0 R] >> >> >>",
        &tree,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        template,
    ];
    objects.extend(rest);
    file(&objects)
}

/// An FDF file whose catalog holds `entries`, and `objects` from object 2 on.
fn forms_data(entries: &str, objects: &str) -> FormsData {
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << {entries} >> >>\nendobj\n{objects}\
         trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    let file = Document::open(bytes.into_bytes()).expect("an FDF file");
    FormsData::read(&file).expect("an FDF catalog")
}

/// `pages` pages, each made of `templates`.
fn pages_of(templates: &str, pages: usize) -> String {
    format!(
        "/Pages [{}]",
        format!("<< /Templates [{templates}] >> ").repeat(pages)
    )
}

/// The template `own`, with `entries` beside its name.
fn own(entries: &str) -> String {
    format!("<< /TRef << /Name (own) >> {entries} >>")
}

/// Imports `data` and answers how many pages came, what was refused, and how long the save is.
fn weighed(document: &Document, data: &FormsData) -> (usize, Vec<String>, usize) {
    let mut view = ViewState::of(document);
    let outcome = view.import(document, data);
    let written = view.save(document).expect("the save").bytes.len();
    (view.appended_pages().len(), outcome.refused, written)
}

/// What an import may add to a saved file beside the file's own length (ADR 10226), and what the
/// objects of a page cost round their contents.
const MAY_WRITE: usize = 65 << 20;

/// A page written again states what it inherited where it stood (§7.7.3.4), since it stands under
/// another node: a resource dictionary the tree's root states directly is in every one of them.
#[test]
fn what_an_added_page_inherits_is_counted_with_it() {
    let node = format!("/Resources << /X ({}) >>", "a".repeat(LONG));
    let document = with_a_template(
        &node,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 150] /Annots [5 0 R] >>",
        &["<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /FT /Tx /T (kept) >>"],
    );
    let (pages, refused, written) =
        weighed(&document, &forms_data(&pages_of(&own(""), PLACES), ""));
    assert!((100..PLACES).contains(&pages), "{pages} pages");
    assert_eq!(refused.len(), PLACES.saturating_sub(pages));
    assert!(written < MAY_WRITE, "{written} bytes");
}

/// A save copies a widget with the value the import gave it, whichever of the two the file states
/// first, so the value is counted for every page that holds a copy.
#[test]
fn an_imported_value_is_counted_for_every_copy_of_its_widget() {
    let document = || {
        with_a_template(
            "",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 150] /Annots [5 0 R] >>",
            &["<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /FT /Tx /T (kept) >>"],
        )
    };
    let long = "a".repeat(LONG);
    let value = format!("/Fields [<< /T (kept) /V ({long}) >>]");

    let before = forms_data(&format!("{value} {}", pages_of(&own(""), PLACES)), "");
    let (pages, refused, written) = weighed(&document(), &before);
    assert!((100..PLACES).contains(&pages), "{pages} pages");
    assert_eq!(refused.len(), PLACES.saturating_sub(pages));
    assert!(written < MAY_WRITE, "{written} bytes");

    // The last page's template states the value: every page before it has a copy of the widget.
    let after = pages_of(&own(""), PLACES);
    let after = format!(
        "{} << /Templates [{}] >> ]",
        after.strip_suffix(']').expect("an array"),
        own(&format!("{value} /Rename false"))
    );
    let (pages, refused, written) = weighed(&document(), &forms_data(&after, ""));
    assert_eq!(pages, PLACES.saturating_add(1), "the pages are small");
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("allowance"), "{refused:?}");
    assert!(written < MAY_WRITE, "{written} bytes");
}

/// A document of one field with `widgets` widgets on its page, and a named page `art` with a
/// hundred kilobytes of content.
fn many_widgets(widgets: usize) -> Document {
    let kids: String = (7..widgets.saturating_add(7)).fold(String::new(), |mut kids, id| {
        let _ = write!(kids, "{id} 0 R ");
        kids
    });
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [{kids}] >>");
    let field = format!("<< /FT /Btn /Ff 65536 /T (logo) /Kids [{kids}] >>");
    let content = format!(
        "<< /Length {LONG} >>\nstream\n{}\nendstream",
        " ".repeat(LONG)
    );
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> \
         /Names << /Templates << /Names [(art) 4 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
        "<< /Type /Template /MediaBox [0 0 20 20] /Contents 6 0 R >>",
        &field,
        &content,
    ];
    objects.extend(std::iter::repeat_n(
        "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [0 0 9 9] >>",
        widgets,
    ));
    file(&objects)
}

/// One appearance a thousand widgets show is one stream of the saved file, stated or made of a page
/// of this document: what an import adds is what it stated, whatever the number of widgets.
#[test]
fn an_imported_appearance_is_written_once_for_all_its_widgets() {
    let document = many_widgets(PLACES);
    let carried = forms_data(
        "/Fields [<< /T (logo) /AP << /N 2 0 R >> >>]",
        &format!(
            "2 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length {LONG} >>\n\
             stream\n{}\nendstream\nendobj\n",
            " ".repeat(LONG)
        ),
    );
    let by_name = forms_data(
        "/Fields [<< /T (logo) /APRef << /N << /Name (art) >> >> >>]",
        "",
    );
    for data in [&carried, &by_name] {
        let mut view = ViewState::of(&document);
        let outcome = view.import(&document, data);
        assert_eq!(outcome.widgets, PLACES, "{:?}", outcome.refused);
        let written = view.save(&document).expect("the save").bytes;
        assert!(
            written.len() < document.bytes().len().saturating_add(4 * LONG),
            "{} bytes",
            written.len()
        );
        let reread = Document::open(written).expect("the saved file opens");
        let shown: std::collections::BTreeSet<ObjectId> = (7..PLACES.saturating_add(7))
            .map(|id| {
                let id = ObjectId::new(u32::try_from(id).expect("a small number"), 0);
                let widget = reread.get(id);
                let entry = reread.get_key(widget.as_dict().expect("a widget"), "AP");
                let entry = entry.as_dict().expect("an appearance").get("N").cloned();
                entry
                    .and_then(|normal| normal.as_reference())
                    .expect("a stream")
            })
            .collect();
        assert_eq!(shown.len(), 1, "one stream for all of them");
        let stream = reread.get(*shown.first().expect("one"));
        let length = stream.as_stream().expect("a stream").data.len();
        assert!((LONG..=LONG + 1).contains(&length), "{length} bytes");
    }
}

/// A document of `templates` named pages, each of whose content is one shared stream of a mebibyte
/// that a run-length filter holds in a few kilobytes.
fn layers(templates: usize) -> Document {
    const PLAIN: usize = 1 << 20;
    // §7.4.5: a length byte of 129 to 255 stands for 257 less that many copies of the next one.
    let mut runs = String::new();
    for _ in 0..PLAIN / 128 {
        runs.push_str("8120");
    }
    runs.push_str("80>");
    let content = format!(
        "<< /Length {} /Filter [/ASCIIHexDecode /RunLengthDecode] >>\nstream\n{runs}\nendstream",
        runs.len()
    );
    let names: String = (0..templates).fold(String::new(), |mut names, index| {
        let _ = write!(names, "(t{index:03}) {} 0 R ", index.saturating_add(5));
        names
    });
    let catalog =
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [{names}] >> >> >>");
    let mut objects = vec![
        catalog.as_str(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
        &content,
    ];
    objects.extend(std::iter::repeat_n(
        "<< /Type /Template /MediaBox [0 0 20 20] /Contents 4 0 R >>",
        templates,
    ));
    file(&objects)
}

/// A page of several templates holds the content of each decoded, so each is counted as it is
/// decoded and the page refused at the allowance, not after the last of them.
#[test]
fn the_layers_of_one_page_are_counted_as_they_are_decoded() {
    let named = |index: usize| format!("<< /TRef << /Name (t{index:03}) >> >> ");
    let every: String = (0..200).map(named).collect();
    let document = layers(200);
    let (pages, refused, _) = weighed(&document, &forms_data(&pages_of(&every, 1), ""));
    assert_eq!(pages, 0);
    assert!(
        refused[0].contains("could not be read as one page"),
        "{refused:?}"
    );
    assert_eq!(cuts(&document), ["model/fdf-copied-bytes"]);
}

/// One template drawn two hundred times, on one page and on the next, is one layer: it is decoded,
/// held and written once.
#[test]
fn a_template_drawn_again_is_the_layer_it_was() {
    let again = "<< /TRef << /Name (t000) >> >> ".repeat(200);
    let document = layers(1);
    let (pages, refused, written) = weighed(&document, &forms_data(&pages_of(&again, 2), ""));
    assert_eq!((pages, refused), (2, Vec::new()));
    assert_eq!(cuts(&document), [""; 0]);
    assert!((1 << 20..3 << 20).contains(&written), "{written} bytes");
}

/// What a runner was told at one event: the fields with their values, and the names of all there
/// are where it was told those.
type Told = (Vec<(String, String)>, Option<Vec<String>>);

/// A runner that keeps what each event told it.
#[derive(Debug, Default)]
struct Listening(std::sync::Mutex<Vec<Told>>);

impl pdf_model::view::ScriptRunner for Listening {
    fn run(&self, event: &pdf_model::view::ScriptEvent<'_>) -> pdf_model::view::ScriptResult {
        let fields = event
            .fields
            .iter()
            .map(|field| (field.name.clone(), field.value.clone()))
            .collect();
        let names = event.document.and_then(|document| document.fields.clone());
        self.0.lock().expect("one thread").push((fields, names));
        pdf_model::view::ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// A realm keeps the fields it is told of for as long as the document is open, so it is told of
/// one that is gone, and of one that came in its place under its name (ADR 10229).
#[test]
fn scripts_are_told_of_a_field_that_went_with_its_page() {
    let document = file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R \
         /OpenAction << /S /JavaScript /JS (listen) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [5 0 R] >>",
        "<< /Fields [5 0 R] /DR << /Font << /F 6 0 R >> >> /DA (/F 10 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [10 10 90 30] /FT /Tx /T (own) \
         /V (stored) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]);
    let bringing = |value: &str| {
        file(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> \
             /Names << /Templates << /Names [(order) 4 0 R] >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>",
            "<< /Type /Template /MediaBox [0 0 300 150] /Annots [5 0 R] >>",
            &format!(
                "<< /Type /Annot /Subtype /Widget /P 4 0 R /Rect [10 10 90 30] /FT /Tx \
                 /T (order) /V ({value}) >>"
            ),
        ])
    };
    let listening = std::sync::Arc::new(Listening::default());
    let mut view = ViewState::of(&document);
    view.run_scripts_with(Some(listening.clone()));
    let told = |view: &mut ViewState, document: &Document| {
        view.run_open_scripts(document, 0);
        listening.0.lock().expect("one thread").pop()
    };
    let own = ("own".to_owned(), "stored".to_owned());
    let both = Some(vec!["order".to_owned(), "own".to_owned()]);

    // Nothing has gone yet, and nothing is said of it.
    assert_eq!(told(&mut view, &document), Some((vec![own.clone()], None)));
    for value in ["5", "7"] {
        view.import(&document, &asks_for_the_page());
        let supplied = view.supply_named_pages(&document, "lib.pdf", &bringing(value));
        assert_eq!(supplied.pages, 1, "{:?}", supplied.refused);
        let standing = standing(&document, &view);
        assert_eq!(
            told(&mut view, &standing),
            Some((
                vec![("order".to_owned(), value.to_owned()), own.clone()],
                both.clone()
            ))
        );
        // What an undo does.
        view.clear_added_pages();
        assert_eq!(
            told(&mut view, &document),
            Some((vec![own.clone()], Some(vec!["own".to_owned()])))
        );
    }
}
