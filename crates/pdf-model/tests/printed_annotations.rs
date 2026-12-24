//! What a printed page holds of its annotations, one row of Table 171 at a time (ADR 4337, review
//! 2573).
//!
//! ADR 4337 states the rule a print route owes: an annotation Table 167 prints is on the paper, or
//! it is named, and nothing leaves the page in silence. The print route is the screen's own
//! interpretation under `Purpose::Print`, so each subtype is asked here once, through that one
//! route: with a stored normal appearance (§12.5.5), which every subtype but a popup prints; and
//! without one, where `crate::appearance` constructs what its clause defines and says so where it
//! defines nothing.
//!
//! The expected outcome of each row is its clause's: a subtype whose clause states what to draw is
//! drawn; one whose clause defines no artwork is named (`Unsupported::Annotation`, which a print
//! job counts as a loss); and the three that draw nothing and owe nothing say why beside their row.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the object numbers are the \
              small integers this file wrote"
)]

use std::fmt::Write as _;

use pdf_model::optional_content::Purpose;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};

/// A one-page document of `objects`, numbered from 1: the catalog, the page tree, the page (whose
/// `/Annots` is object 5), an empty content stream, then the caller's from object 5 on.
fn document(catalog: &str, objects: &[String]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
                /Annots [5 0 R] >>";
    let fixed = [
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        page.to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
    ];
    for (index, object) in fixed.iter().chain(objects).enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
}

/// What the printed page holds of one annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Marks of it are on the page.
    Drawn,
    /// It is named as a loss.
    Named,
    /// Neither: its clause gives it nothing to draw and nothing is owed.
    Nothing,
}

/// Object 5, a `subtype` annotation stating `entries`, printed with Table 167's Print flag set.
fn printed(subtype: &str, entries: &str) -> Outcome {
    let annotation =
        format!("<< /Type /Annot /Subtype /{subtype} /Rect [10 10 60 60] /F 4 {entries} >>");
    let document = document("", &[annotation, "<< /Length 0 >>".to_owned()]);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut view = ViewState::of(&document);
    view.set_purpose(Purpose::Print);
    let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
    let named = interpretation.unsupported.iter().any(|item| {
        matches!(item, pdf_model::Unsupported::Annotation { object, .. }
            if *object == Some(ObjectId::new(5, 0)))
    });
    if named {
        Outcome::Named
    } else if interpretation.display_list.commands().is_empty() {
        Outcome::Nothing
    } else {
        Outcome::Drawn
    }
}

/// The entries each Table 171 subtype's clause needs to state a mark, beside its subtype name.
const SUBTYPES: [(&str, &str); 28] = [
    ("Text", "/Contents (A note)"),
    ("Link", "/Border [0 0 1] /C [0 0 1]"),
    ("FreeText", "/DA (/Helv 12 Tf 0 g) /Contents (A note)"),
    ("Line", "/L [10 10 60 60] /C [0 0 1]"),
    ("Square", "/C [0 0 1]"),
    ("Circle", "/C [0 0 1]"),
    ("Polygon", "/Vertices [10 10 60 10 35 60] /C [0 0 1]"),
    ("PolyLine", "/Vertices [10 10 60 10 35 60] /C [0 0 1]"),
    (
        "Highlight",
        "/QuadPoints [10 60 60 60 10 10 60 10] /C [1 1 0]",
    ),
    (
        "Underline",
        "/QuadPoints [10 60 60 60 10 10 60 10] /C [1 0 0]",
    ),
    (
        "Squiggly",
        "/QuadPoints [10 60 60 60 10 10 60 10] /C [1 0 0]",
    ),
    (
        "StrikeOut",
        "/QuadPoints [10 60 60 60 10 10 60 10] /C [1 0 0]",
    ),
    ("Caret", "/C [0 0 1]"),
    ("Stamp", "/Name /Approved"),
    ("Ink", "/InkList [[10 10 60 60]] /C [0 0 1]"),
    ("Popup", "/Open true"),
    ("FileAttachment", "/FS (a.txt) /C [0 0 1]"),
    ("Sound", "/Sound 6 0 R /C [0 0 1]"),
    ("Movie", "/Movie << /F (m.mov) >>"),
    ("Screen", ""),
    (
        "Widget",
        "/FT /Btn /Ff 65536 /MK << /CA (Press) >> /DA (/Helv 12 Tf 0 g)",
    ),
    ("PrinterMark", ""),
    ("TrapNet", ""),
    ("Watermark", ""),
    ("3D", ""),
    ("Redact", "/IC [0 0 0]"),
    ("Projection", ""),
    ("RichMedia", ""),
];

/// ISO 32000-2 §12.5.5: "the appearance stream shall be rendered" in place of the annotation's own
/// rendering, and Table 167's Print flag sends it to paper; so every subtype with a stored normal
/// appearance is drawn on the printed page. A popup alone is not: §12.5.6.14 makes it the window
/// of its parent annotation, opened on a person's word, and never part of the page.
#[test]
fn every_subtype_with_a_normal_appearance_reaches_the_paper() {
    let mut wrong = Vec::new();
    for (subtype, entries) in SUBTYPES {
        let appearance = format!("{entries} /AP << /N 7 0 R >>");
        let annotation =
            format!("<< /Type /Annot /Subtype /{subtype} /Rect [10 10 60 60] /F 4 {appearance} >>");
        let stream = "<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /Length 15 >>\nstream\n\
                      0 0 50 50 re f\n\nendstream";
        let document = document(
            "",
            &[annotation, "<< /Length 0 >>".to_owned(), stream.to_owned()],
        );
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = ViewState::of(&document);
        view.set_purpose(Purpose::Print);
        let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
        let drawn = !interpretation.display_list.commands().is_empty();
        let expected = subtype != "Popup";
        if drawn != expected {
            wrong.push((subtype, drawn, format!("{:?}", interpretation.unsupported)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each subtype with no `/AP`, on paper: drawn where its clause states the mark, named where it
/// states none (ADR 4337 point 4), and nothing only where nothing is owed.
///
/// - `Popup`: §12.5.6.14, the parent's window and never the page's.
/// - `Screen`: §12.5.6.18 and Table 190 state no artwork for a screen annotation without `/AP`,
///   and `pdf_model::annotation` cites the erratum that makes its absence no gap.
/// - `Projection`: §12.5.6.24, "a projection annotation is only valid within the context of an
///   associated run-time environment, such as an activated 3D model", which a sheet is not.
/// - `Movie`: §13.4's Table 306 `/Poster` is false by default, so a movie that states no poster
///   shows nothing until it plays, and a sheet of paper plays nothing.
#[test]
fn every_subtype_with_no_appearance_is_drawn_or_named() {
    use Outcome::{Drawn, Named, Nothing};
    let expected = [
        ("Text", Drawn),
        ("Link", Drawn),
        ("FreeText", Drawn),
        ("Line", Drawn),
        ("Square", Drawn),
        ("Circle", Drawn),
        ("Polygon", Drawn),
        ("PolyLine", Drawn),
        ("Highlight", Drawn),
        ("Underline", Drawn),
        ("Squiggly", Drawn),
        ("StrikeOut", Drawn),
        ("Caret", Named),
        ("Stamp", Named),
        ("Ink", Drawn),
        ("Popup", Nothing),
        ("FileAttachment", Drawn),
        ("Sound", Drawn),
        ("Movie", Nothing),
        ("Screen", Nothing),
        ("Widget", Drawn),
        ("PrinterMark", Named),
        ("TrapNet", Named),
        ("Watermark", Named),
        ("3D", Named),
        ("Redact", Named),
        ("Projection", Nothing),
        ("RichMedia", Named),
    ];
    let found: Vec<(&str, Outcome)> = SUBTYPES
        .iter()
        .map(|(subtype, entries)| (*subtype, printed(subtype, entries)))
        .collect();
    assert_eq!(found, expected);
}

/// ISO 32000-2 §12.6.4.11: a hide action "hides or shows one or more annotations on the screen by
/// setting or clearing their Hidden flags", and Table 167's Hidden is "do not render the
/// annotation" on paper as on the screen. So a field widget a hide action hid is not on the
/// printed page, and the print check does not ask it for a value it was never going to show
/// (ADR 4791). Its control, the same field unhidden, is asked.
#[test]
fn a_widget_a_hide_action_hid_is_not_asked_for_its_value_on_paper() {
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Jane Doe) \
                  /Rect [10 10 90 40] /F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) >>";
    let document = document(
        "/AcroForm << /Fields [5 0 R] >>",
        &[widget.to_owned(), "<< /S /Hide /T 5 0 R >>".to_owned()],
    );
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let asked = |view: &ViewState| {
        let interpretation = pdf_model::content::interpret_with(&document, &page, view);
        pdf_model::printed::check(&document, &page, view, &interpretation).len()
    };
    let mut view = ViewState::of(&document);
    view.set_purpose(Purpose::Print);
    assert_eq!(asked(&view), 1, "the field shown is asked");
    view.perform_all(
        &document,
        &pdf_model::action::read(&document, &Object::Reference(ObjectId::new(6, 0))),
    );
    assert_eq!(asked(&view), 0, "the field hidden is not");
}

/// Each kind of field widget with no `/AP`, on paper: §12.7.4.3's "the PDF processor shall
/// construct an appearance stream dynamically at rendering time" for variable text, and §12.5.5's
/// normal appearance for the rest; what the construction lays out is on the page as text where the
/// widget holds text.
///
/// - a text field's value (§12.7.5.3), a combo box's (§12.7.5.4) and a push button's `/MK` caption
///   (Table 192's `/CA`, "the widget annotation's normal caption") are text on the paper;
/// - a check box stating `/V /Yes` (§12.7.5.2.3) and its mark, `/CA` too, is drawn.
#[test]
fn every_kind_of_field_with_no_appearance_prints_what_it_holds() {
    let kinds = [
        ("/FT /Tx /T (t) /V (Jane)", Some("Jane")),
        (
            "/FT /Ch /T (c) /Ff 131072 /Opt [(Alpha) (Gamma)] /V (Gamma)",
            Some("Gamma"),
        ),
        (
            "/FT /Btn /T (p) /Ff 65536 /MK << /CA (Press) >>",
            Some("Press"),
        ),
        ("/FT /Btn /T (b) /V /Yes /AS /Yes /MK << /CA (4) >>", None),
    ];
    let mut wrong = Vec::new();
    for (entries, text) in kinds {
        let widget = format!(
            "<< /Type /Annot /Subtype /Widget {entries} /Rect [10 10 90 40] /F 4 /P 3 0 R \
             /DA (/Helv 12 Tf 0 g) >>"
        );
        let document = document("/AcroForm << /Fields [5 0 R] >>", &[widget]);
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = ViewState::of(&document);
        view.set_purpose(Purpose::Print);
        let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
        let drawn = !interpretation.display_list.commands().is_empty();
        let printed: String = interpretation
            .text
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        let right = match text {
            Some(text) => drawn && printed.contains(text),
            None => drawn,
        };
        if !right {
            wrong.push((
                entries,
                printed,
                format!("{:?}", interpretation.unsupported),
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
