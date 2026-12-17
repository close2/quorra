//! The host's fonts, each expected value derived from the font dictionary the test writes: a width
//! is §9.2.4's glyph width over 1000 at the font's size, read from `/Widths` (Table 109), and a
//! line's reach is Table 120's `/Ascent` and `/Descent` the same way.

use super::{FaceSource, FormFonts};
use crate::xfa::tests_support::document;
use xfa_form::layout::TextMetrics;
use xfa_form::template::Font;

/// A catalog whose `/AcroForm /DR /Font` is `fonts`, followed by the objects `rest` numbers from 3.
fn with_fonts(fonts: &str, rest: &[&str]) -> pdf_syntax::Document {
    let catalog = format!(
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /DR << /Font << {fonts} >> >> >> >>"
    );
    let mut objects = vec![catalog.as_str(), "<< /Type /Pages /Kids [] /Count 0 >>"];
    objects.extend_from_slice(rest);
    document(&objects)
}

/// `H` (72) 722 and `i` (105) 278 wide, every other code between 500 wide.
fn widths() -> String {
    let mut widths = vec!["500"; 105 - 72 + 1];
    widths[0] = "722";
    widths[105 - 72] = "278";
    format!("/FirstChar 72 /LastChar 105 /Widths [{}]", widths.join(" "))
}

fn font(typeface: &str, bold: bool, italic: bool) -> Font {
    Font {
        typeface: typeface.to_owned(),
        size: 10.0,
        bold,
        italic,
        ..Font::default()
    }
}

/// Page 21 puts a shell PDF's fonts in `/DR`; Table 120's `/FontFamily` and `/FontWeight` say
/// which typeface and weight each is, so a bold Arial is the font whose family is Arial and
/// whose weight is 700, found under whatever key it is filed by, and the family is matched
/// without its spaces or its case.
#[test]
fn a_typeface_is_the_dr_font_whose_descriptor_names_its_family_and_weight() {
    let document = with_fonts(
        "/ArialBold 3 0 R /Myriad 5 0 R",
        &[
            &format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Arial-BoldMT {} \
                 /Encoding /WinAnsiEncoding /FontDescriptor 4 0 R >>",
                widths()
            ),
            "<< /Type /FontDescriptor /FontName /Arial-BoldMT /FontFamily (Arial) \
             /FontWeight 700 /Flags 32 /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /FontBBox [0 -212 1000 905] /CapHeight 716 /StemV 136 >>",
            &format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /MyriadPro-Regular {} \
                 /Encoding /WinAnsiEncoding /FontDescriptor 6 0 R >>",
                widths()
            ),
            "<< /Type /FontDescriptor /FontName /MyriadPro-Regular /FontFamily (Myriad Pro) \
             /FontWeight 400 /Flags 32 /ItalicAngle 0 /Ascent 952 /Descent -250 \
             /FontBBox [0 -250 1000 952] /CapHeight 674 /StemV 88 >>",
        ],
    );
    let fonts = FormFonts::new(&document);
    let bold = font("Arial", true, false);
    let face = fonts.face(&bold).expect("a face");
    assert_eq!(
        face.source,
        FaceSource::Supplied {
            resource: "ArialBold".to_owned()
        }
    );
    // (722 + 278) / 1000 em at 10 points.
    assert!((fonts.advance(&bold, "Hi") - 10.0).abs() < 1e-4);
    let line = fonts.line(&bold);
    assert!((line.ascent - 9.05).abs() < 1e-4 && (line.descent - 2.12).abs() < 1e-4);

    let myriad = fonts
        .face(&font("myriad pro", false, false))
        .expect("a face");
    assert_eq!(
        myriad.source,
        FaceSource::Supplied {
            resource: "Myriad".to_owned()
        }
    );
}

/// Page 58 permits a substitute where the requested font cannot be supplied; the substitute is
/// named, with the font it stood in for, and a weight `/DR` lacks is not taken from another.
#[test]
fn a_typeface_dr_does_not_hold_is_said_by_name_with_its_stand_in() {
    let document = with_fonts(
        "/Helv 3 0 R",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"],
    );
    let fonts = FormFonts::new(&document);
    let regular = fonts
        .face(&font("Helvetica", false, false))
        .expect("a face");
    assert_eq!(
        regular.source,
        FaceSource::Supplied {
            resource: "Helv".to_owned()
        }
    );
    let bold = font("Helvetica", true, false);
    assert_eq!(
        fonts.face(&bold).expect("a stand-in").source,
        FaceSource::NotSupplied {
            stand_in: "Helvetica-Bold".to_owned()
        }
    );
    let tahoma = font("Tahoma", false, true);
    assert_eq!(
        fonts.face(&tahoma).expect("a stand-in").source,
        FaceSource::NotSupplied {
            stand_in: "Tahoma,Italic".to_owned()
        }
    );
}

/// A character the face has no code for measures nothing and is recorded, once.
#[test]
fn a_character_the_face_cannot_set_is_recorded() {
    let document = with_fonts(
        "/Helv 3 0 R",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
    );
    let fonts = FormFonts::new(&document);
    let helvetica = font("Helvetica", false, false);
    // §9.6.2.2's Helvetica metrics: `H` is 722 wide; U+4E00 has no WinAnsiEncoding code.
    assert!((fonts.advance(&helvetica, "H\u{4e00}\u{4e00}") - 7.22).abs() < 1e-4);
    let unset = fonts.unset();
    assert_eq!(unset.len(), 1);
    assert_eq!(unset[0].character, '\u{4e00}');
}

/// A `/DR` font named `Naskh` whose codes 65 on are `names`, glyph names of the Adobe Glyph List's
/// `uniXXXX` form, each `widths` wide in order.
fn naskh(names: &[&str], widths: &[&str]) -> pdf_syntax::Document {
    let last = names.len().saturating_add(64);
    with_fonts(
        "/Naskh 3 0 R",
        &[&format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Naskh /FirstChar 65 /LastChar {last} \
             /Widths [{}] /Encoding << /Differences [65 {}] >> >>",
            widths.join(" "),
            names.join(" ")
        )],
    )
}

/// The Unicode Standard's cursive joining (section 9.2, ADR 8318): three beh in a row are drawn
/// initial, medial and final, each reached as the presentation form `UnicodeData.txt` gives it
/// (U+FE91, U+FE92, U+FE90), and measured by those forms' widths, 300, 200 and 400.
#[test]
fn arabic_letters_are_measured_and_drawn_in_their_joined_forms() {
    let document = naskh(
        &["/uniFE91", "/uniFE92", "/uniFE90", "/uniFE8F", "/uni0628"],
        &["300", "200", "400", "500", "600"],
    );
    let fonts = FormFonts::new(&document);
    let naskh = font("Naskh", false, false);
    let face = fonts.face(&naskh).expect("a face");
    let beh = "\u{628}\u{628}\u{628}";
    assert!((fonts.advance(&naskh, beh) - 9.0).abs() < 1e-4);
    let codes: Vec<char> = fonts
        .glyphs(&naskh, &face, beh, true)
        .into_iter()
        .map(|(_, stored)| stored)
        .collect();
    assert_eq!(codes, vec!['\u{628}'; 3]);
    // A beh standing alone is its nominal character, the isolated form (rule R7's `Xn`).
    assert!((fonts.advance(&naskh, "\u{628}") - 6.0).abs() < 1e-4);
    assert_eq!(fonts.unset(), Vec::new());
}

/// A face that has the letter and not its joined forms draws it unjoined, and the forms it lacks
/// are recorded, so the page is not shown as complete.
#[test]
fn a_joined_form_the_face_lacks_is_drawn_nominal_and_recorded() {
    let document = naskh(&["/uni0628"], &["600"]);
    let fonts = FormFonts::new(&document);
    let naskh = font("Naskh", false, false);
    assert!((fonts.advance(&naskh, "\u{628}\u{628}") - 12.0).abs() < 1e-4);
    let unset: Vec<char> = fonts
        .unset()
        .into_iter()
        .map(|unset| unset.character)
        .collect();
    assert_eq!(unset, vec!['\u{FE91}', '\u{FE90}']);
}
