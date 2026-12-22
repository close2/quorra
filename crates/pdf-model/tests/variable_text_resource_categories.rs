//! A form field's resources where a category of them is an indirect reference.
//!
//! ISO 32000-2 §7.3.10 lets any value of a dictionary be a reference to it, a resource category
//! among them, and §12.7.4.3 merges `/DR` into the stream's `/Resources` by the *resource's*
//! name: "the one already in the Resources dictionary shall be left intact, not replaced with the
//! corresponding value from the DR dictionary". So a font the stream names through a referenced
//! category is the stream's, and one `/DR` names through one is there to be added.

#![expect(
    clippy::expect_used,
    reason = "complete fixture construction and direct assertions on saved PDF objects"
)]

use std::fmt::Write as _;

use pdf_model::view::{Entered, ViewState};
use pdf_syntax::{Dictionary, Document, ObjectId};

/// A one-field form whose stored appearance shows `kept` outside its `/Tx` region.
///
/// `own` is the `/Font` entry of the stream's `/Resources` and `defaults` that of `/DR`'s. Object 7
/// is Helvetica and 8 is Courier; object 9 is `category`, for either entry to refer to.
fn form(own: &str, defaults: &str, category: &str) -> Vec<u8> {
    let appearance = "/Tx BMC BT /Old 12 Tf 0 g 1 0 0 1 2 12 Tm (old) Tj ET EMC \
                      BT /Old 12 Tf 0 g 1 0 0 1 100 12 Tm (kept) Tj ET";
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font {defaults} >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /P 3 0 R /F 4 \
         /FT /Tx /T (field) /V (old) /DA (/Helv 12 Tf 0 g) /AP << /N 6 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] \
             /Resources << /Font {own} >> /Length {} >>\nstream\n{appearance}\nendstream",
            appearance.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        category.to_owned(),
    ];

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let xref = out.len();
    let _ = writeln!(out, "xref\n0 10\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// What page one shows under `view`, which must draw whole.
fn shown(document: &Document, view: &ViewState) -> String {
    let page = pdf_model::Pages::new(document).get(0).expect("page one");
    let drawn = pdf_model::content::interpret_with(document, &page, view);
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    drawn.text
}

/// The dictionary `key` of `dict` stands for.
fn entry(document: &Document, dict: &Dictionary, key: &str) -> Dictionary {
    document
        .get_key(dict, key)
        .as_dict()
        .cloned()
        .expect("the entry stands for a dictionary")
}

/// The `/BaseFont` of each named font of the field's appearance, after a new value is set, shown
/// on the screen and saved.
fn base_fonts(bytes: Vec<u8>, names: &[&str]) -> Vec<String> {
    let document = Document::open(bytes).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's xref is exact");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "field", &Entered::Text("new value".to_owned())),
        1,
        "the form has one widget"
    );
    let on_screen = shown(&document, &view);
    assert!(
        on_screen.contains("new value") && on_screen.contains("kept"),
        "both texts are drawn on the screen: {on_screen:?}"
    );

    let written = view.save(&document).expect("the edit can be written");
    let saved = Document::open(written.bytes).expect("the saved update reopens");
    let in_the_file = shown(&saved, &ViewState::of(&saved));
    assert!(
        in_the_file.contains("new value") && in_the_file.contains("kept"),
        "and in the saved file: {in_the_file:?}"
    );
    let widget = saved
        .get(ObjectId::new(5, 0))
        .as_dict()
        .cloned()
        .expect("the widget is a dictionary");
    let appearances = entry(&saved, &widget, "AP");
    let normal = saved
        .get_key(&appearances, "N")
        .as_stream()
        .cloned()
        .expect("the normal appearance is a stream");
    let resources = entry(&saved, &normal.dict, "Resources");
    let fonts = entry(&saved, &resources, "Font");
    names
        .iter()
        .map(|name| {
            let font = entry(&saved, &fonts, name);
            let base = saved.get_key(&font, "BaseFont");
            let base = base.as_name().expect("the font states a BaseFont");
            String::from_utf8_lossy(base.as_bytes()).into_owned()
        })
        .collect()
}

/// The stream's own fonts, named through a reference, stay beside the one `/DR` adds.
#[test]
fn a_streams_referenced_font_category_keeps_its_fonts() {
    assert_eq!(
        base_fonts(
            form("9 0 R", "<< /Helv 7 0 R >>", "<< /Old 8 0 R >>"),
            &["Old", "Helv"]
        ),
        ["Courier", "Helvetica"]
    );
}

/// …and a name both dictionaries give stays the stream's.
#[test]
fn a_streams_referenced_font_category_wins_a_shared_name() {
    assert_eq!(
        base_fonts(
            form("9 0 R", "<< /Helv 7 0 R >>", "<< /Old 8 0 R /Helv 8 0 R >>"),
            &["Old", "Helv"]
        ),
        ["Courier", "Courier"]
    );
}

/// `/DR`'s fonts, named through a reference, are added to a stream that has fonts of its own: the
/// `/Helv` saved is the Courier `/DR` states, and not the Helvetica stood in for a name nothing
/// defines.
#[test]
fn the_default_resources_referenced_font_category_is_added() {
    assert_eq!(
        base_fonts(
            form("<< /Old 7 0 R >>", "9 0 R", "<< /Helv 8 0 R >>"),
            &["Old", "Helv"]
        ),
        ["Helvetica", "Courier"]
    );
}
