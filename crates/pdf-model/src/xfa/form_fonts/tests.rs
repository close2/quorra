//! The host's fonts, each expected value derived from the font dictionary the test writes: a width
//! is §9.2.4's glyph width over 1000 at the font's size, read from `/Widths` (Table 109), and a
//! line's reach is Table 120's `/Ascent` and `/Descent` the same way.

use super::{FaceSource, FormFonts};
use crate::xfa::tests_support::document;
use xfa_form::layout::{Neighbours, TextMetrics};
use xfa_form::template::{Font, LetterSpacing};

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

/// A character no face draws measures nothing and is recorded, once. U+FDD0 is a noncharacter
/// (the Unicode Standard, section 23.7), which no face carried or installed maps, so the
/// expectation does not depend on this machine's fonts (ADR 8477).
#[test]
fn a_character_the_face_cannot_set_is_recorded() {
    let document = with_fonts(
        "/Helv 3 0 R",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
    );
    let fonts = FormFonts::new(&document);
    let helvetica = font("Helvetica", false, false);
    // §9.6.2.2's Helvetica metrics: `H` is 722 wide; U+FDD0 has no WinAnsiEncoding code.
    assert!((fonts.advance(&helvetica, "H\u{fdd0}\u{fdd0}") - 7.22).abs() < 1e-4);
    let unset = fonts.unset();
    assert_eq!(unset.len(), 1);
    assert_eq!(unset[0].character, '\u{fdd0}');
}

/// A no-break space the face has no code for is set with its space (ADR 8350): `WinAnsiEncoding`'s
/// code 160 is `space` (Table D.2, note 6), so the face's codes mean U+0020 and not U+00A0, and
/// §9.6.2.2's Helvetica gives `space` 278 and `H` 722.
#[test]
fn a_no_break_space_the_face_has_no_code_for_is_set_with_its_space() {
    let document = with_fonts(
        "/Helv 3 0 R",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
    );
    let fonts = FormFonts::new(&document);
    let helvetica = font("Helvetica", false, false);
    let face = fonts.face(&helvetica).expect("a face");
    assert!((fonts.advance(&helvetica, "H\u{a0}H") - 17.22).abs() < 1e-4);
    let glyphs: Vec<_> = fonts
        .glyphs(&helvetica, &face, "\u{a0}", false, &Neighbours::default())
        .into_iter()
        .map(|glyph| (glyph.code, glyph.character))
        .collect();
    assert_eq!(
        glyphs,
        fonts
            .glyphs(&helvetica, &face, " ", false, &Neighbours::default())
            .into_iter()
            .map(|glyph| (glyph.code, '\u{a0}'))
            .collect::<Vec<_>>()
    );
    assert_eq!(fonts.unset(), Vec::new());
}

/// A stand-in for one of §9.6.2.2's Latin faces reaches every character of Annex D's standard
/// Latin character set (ADR 8350): `é`, `ñ` and `Ó` through `WinAnsiEncoding`, and `ł`, which no
/// base encoding gives a code, through the stand-in's `/Differences`; each is 600 wide in
/// Courier's §9.6.2.2 metrics, 6 points at 10.
#[test]
fn a_latin_stand_in_sets_every_accented_letter_of_the_standard_latin_set() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let courier = font("Courier", false, false);
    assert_eq!(
        fonts.face(&courier).expect("a stand-in").source,
        FaceSource::NotSupplied {
            stand_in: "Courier".to_owned()
        }
    );
    assert!((fonts.advance(&courier, "éñÓł") - 24.0).abs() < 1e-4);
    assert_eq!(fonts.unset(), Vec::new());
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
        .glyphs(&naskh, &face, beh, true, &Neighbours::default())
        .into_iter()
        .map(|glyph| glyph.character)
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

/// A word whose letters a style change puts in two runs joins across the boundary (ADR 8351): a
/// beh with a beh before and after it in its line is medial (U+FE92, 200 wide), and with one
/// before it alone final (U+FE90, 400 wide); the neighbours' own letters are not drawn here.
#[test]
fn a_letter_joins_across_its_run_s_ends() {
    let document = naskh(
        &["/uniFE91", "/uniFE92", "/uniFE90", "/uniFE8F", "/uni0628"],
        &["300", "200", "400", "500", "600"],
    );
    let fonts = FormFonts::new(&document);
    let naskh = font("Naskh", false, false);
    let face = fonts.face(&naskh).expect("a face");
    let beh = "\u{628}";
    let between = Neighbours {
        before: "x\u{628}".to_owned(),
        after: "\u{628} ".to_owned(),
    };
    let medial = fonts.glyphs(&naskh, &face, beh, true, &between);
    assert_eq!(medial.len(), 1);
    assert_eq!(medial[0].character, '\u{628}');
    assert!((fonts.advance_between(&naskh, beh, &between, true) - 2.0).abs() < 1e-4);
    let after = Neighbours {
        before: "\u{628}\u{64E}".to_owned(),
        after: String::new(),
    };
    // A fatha after the beh before it is transparent (rule R1), so the beh still joins.
    assert!((fonts.advance_between(&naskh, beh, &after, true) - 4.0).abs() < 1e-4);
    assert!((fonts.advance(&naskh, beh) - 6.0).abs() < 1e-4);
    assert_eq!(fonts.unset(), Vec::new());
}

/// A lam and an alef in two runs form no ligature, which would be one glyph drawn for both runs:
/// the lam is drawn initial (U+FEDF) and the alef final (U+FE8E), the two joined letters a style
/// without the ligature draws (ADR 8351).
#[test]
fn a_lam_and_an_alef_in_two_runs_are_drawn_as_two_joined_letters() {
    let document = naskh(
        &["/uniFEDF", "/uniFE8E", "/uniFEFB", "/uni0644", "/uni0627"],
        &["300", "200", "700", "500", "600"],
    );
    let fonts = FormFonts::new(&document);
    let naskh = font("Naskh", false, false);
    let lam = Neighbours {
        before: String::new(),
        after: "\u{627}".to_owned(),
    };
    let alef = Neighbours {
        before: "\u{644}".to_owned(),
        after: String::new(),
    };
    assert!((fonts.advance_between(&naskh, "\u{644}", &lam, true) - 3.0).abs() < 1e-4);
    assert!((fonts.advance_between(&naskh, "\u{627}", &alef, true) - 2.0).abs() < 1e-4);
    // In one run the pair is the ligature, U+FEFB.
    assert!((fonts.advance(&naskh, "\u{644}\u{627}") - 7.0).abs() < 1e-4);
    assert_eq!(fonts.unset(), Vec::new());
}

/// A character a `/DR` subset has no glyph for is lent by the typeface's stand-in (ADR 8373): the
/// subset here is 700 wide at `A` (65) and encoded by `WinAnsiEncoding`, which gives `ł` no code
/// (Table D.2), and `ł` is set in the stand-in for Helvetica,
/// whose §9.6.2.2 metrics give `lslash` 222, 2.22 points at 10. The font is then named among the
/// faces `/DR` did not wholly supply, and nothing is unset.
#[test]
fn a_character_a_subset_lacks_is_lent_by_the_stand_in() {
    let document = with_fonts(
        "/Helv 3 0 R",
        &[
            "<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Helvetica /FirstChar 65 /LastChar 65 \
           /Widths [700] /Encoding /WinAnsiEncoding >>",
        ],
    );
    let fonts = FormFonts::new(&document);
    let helvetica = font("Helvetica", false, false);
    assert!((fonts.advance(&helvetica, "A\u{142}") - 9.22).abs() < 1e-4);
    assert_eq!(fonts.unset(), Vec::new());
    let supplemented: Vec<FaceSource> = fonts
        .supplemented()
        .into_iter()
        .map(|lent| lent.source)
        .collect();
    assert_eq!(
        supplemented,
        vec![FaceSource::Supplemented {
            resource: "Helv".to_owned(),
            stand_in: "Helvetica".to_owned(),
        }]
    );
}

/// A font's horizontal scale widens each glyph and its letter spacing follows each grapheme
/// cluster (pages 1202 and 1204, ADR 8375): Helvetica's `H` is 722 (§9.6.2.2), 7.22 points at 10,
/// 3.61 at half width, and a point after each makes `HH` 9.22; a combining acute accent (U+0301)
/// extends the cluster before it and is followed by no room.
#[test]
fn a_horizontal_scale_and_letter_spacing_widen_the_measure() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let narrow = Font {
        letter_spacing: LetterSpacing::Points(1.0),
        horizontal_scale: 0.5,
        ..font("Helvetica", false, false)
    };
    assert!((fonts.advance(&narrow, "HH") - 9.22).abs() < 1e-4);
    assert!(super::spacing(1.0, '\u{301}').abs() < f64::EPSILON);
    assert!((super::spacing(1.0, 'H') - 1.0).abs() < f64::EPSILON);
}

/// Page 742's `kerningMode="pair"` in §9.6.2.2's Helvetica, by the pairs Adobe published for it
/// (ADR 1916): `L` 556, `T` 611, `A` and `V` 667 wide, and the pairs `L T` −110, `A V` −70 and
/// `V A` −80, with no `T L`. Read left to right `LT` is 11.67 − 1.10 and `AV` 13.34 − 0.70 at ten
/// points; read right to left the left-hand glyph of the logical pair is its second, so `LT`
/// pairs as `T L`, which kerns nothing, and `AV` as `V A` (ADR 8445). Without the property
/// nothing is kerned.
#[test]
fn a_pair_kerned_font_is_measured_by_its_faces_pairs_in_the_runs_direction() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let kerned = Font {
        pair_kerning: true,
        ..font("Helvetica", false, false)
    };
    let plain = font("Helvetica", false, false);
    let measure = |font: &Font, text: &str, right_to_left: bool| {
        fonts.advance_between(font, text, &Neighbours::default(), right_to_left)
    };
    assert!((measure(&kerned, "LT", false) - 10.57).abs() < 1e-4);
    assert!((measure(&kerned, "LT", true) - 11.67).abs() < 1e-4);
    assert!((measure(&kerned, "AV", false) - 12.64).abs() < 1e-4);
    assert!((measure(&kerned, "AV", true) - 12.54).abs() < 1e-4);
    assert!((measure(&plain, "AV", false) - 13.34).abs() < 1e-4);
    assert_eq!(fonts.unkerned(&kerned, "AV"), None);
}

/// A typeface the document does not supply, and not one of the fourteen, is set in the face page
/// 58 lets this program choose, measured by the published widths of the standard face its name
/// resembles — Helvetica's for `Myriad Pro` — and kerned by the pairs the same AFM file states:
/// `A V` is 667 + 667 less `KPX A V`'s 70 thousandths, 12.64 points at 10 (ADR 8550).
#[test]
fn a_stand_in_the_template_asks_to_kern_is_kerned() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let kerned = Font {
        pair_kerning: true,
        ..font("Myriad Pro", false, false)
    };
    let plain = font("Myriad Pro", false, false);
    assert!((fonts.advance(&plain, "AV") - 13.34).abs() < 1e-4);
    assert!((fonts.advance(&kerned, "AV") - 12.64).abs() < 1e-4);
    assert_eq!(fonts.unkerned(&kerned, "AV"), None);
}

/// A `/DR` font with no program whose `/Widths` the document states is set with those widths in
/// a face this program chose; where they depart from the published widths of the face whose pairs
/// it would be kerned by — `A` 600 here, where `Helvetica.afm` states 667 and `KPX A V` stands
/// beside it — those pairs were not stated against the advances the run has: it is not kerned,
/// and the host says why (ADRs 1916, 8445, 8550 and 8597).
#[test]
fn a_stand_in_beside_the_documents_widths_is_not_kerned_and_is_said() {
    let document = with_fonts(
        "/Myriad 3 0 R",
        &[
            "<< /Type /Font /Subtype /Type1 /BaseFont /MyriadPro-Regular /FirstChar 65 \
             /LastChar 86 /Widths [600 500 500 500 500 500 500 500 500 500 500 500 500 500 500 \
             500 500 500 500 500 500 600] /Encoding /WinAnsiEncoding /FontDescriptor 4 0 R >>",
            "<< /Type /FontDescriptor /FontName /MyriadPro-Regular /FontFamily (Myriad Pro) \
             /FontWeight 400 /Flags 32 /ItalicAngle 0 /Ascent 952 /Descent -250 \
             /FontBBox [0 -250 1000 952] /CapHeight 674 /StemV 88 >>",
        ],
    );
    let fonts = FormFonts::new(&document);
    let kerned = Font {
        pair_kerning: true,
        ..font("Myriad Pro", false, false)
    };
    let plain = font("Myriad Pro", false, false);
    assert!((fonts.advance(&plain, "AV") - 12.0).abs() < 1e-4);
    assert!((fonts.advance(&kerned, "AV") - 12.0).abs() < 1e-4);
    assert_eq!(
        fonts.unkerned(&kerned, "AV"),
        Some(super::UNKERNED_STAND_IN)
    );
    assert_eq!(fonts.unkerned(&plain, "AV"), None);
}

/// A `/DR` font with no program whose stated `/Widths` are, code for code, the published widths of
/// the standard face its name resembles — `ArialMT` stating Helvetica's, as `xfa_dhl_shipment`'s
/// does for every glyph a pair names — is set with the very advances `Helvetica.afm` states its
/// `KPX` pairs against (§9.2.4: the widths "shall be consistent with the actual widths given in
/// the font program"), and is kerned by them: `A V` is 667 + 667 less 70 thousandths, 12.64 points
/// at 10 (ADR 8597).
#[test]
fn a_stand_in_stating_the_published_widths_is_kerned_by_their_pairs() {
    let helvetica = pdf_font::LoadedFont::standard("Helvetica").expect("one of the fourteen loads");
    let widths: Vec<String> = (0..=u8::MAX)
        .map(|code| {
            let width = helvetica.advance(pdf_font::Code::single_byte(code)) * 1000.0;
            format!("{width}")
        })
        .collect();
    let arial = format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /ArialMT /FirstChar 0 /LastChar 255 \
         /Widths [{}] /FontDescriptor 4 0 R >>",
        widths.join(" ")
    );
    let document = with_fonts(
        "/Arial 3 0 R",
        &[
            arial.as_str(),
            "<< /Type /FontDescriptor /FontName /ArialMT /FontFamily (Arial) /FontWeight 400 \
             /Flags 32 /ItalicAngle 0 /Ascent 905 /Descent -212 /FontBBox [-665 -325 2000 1040] \
             /CapHeight 716 /StemV 88 >>",
        ],
    );
    let fonts = FormFonts::new(&document);
    let kerned = Font {
        pair_kerning: true,
        ..font("Arial", false, false)
    };
    let plain = font("Arial", false, false);
    assert!((fonts.advance(&plain, "AV") - 13.34).abs() < 1e-4);
    assert!((fonts.advance(&kerned, "AV") - 12.64).abs() < 1e-4);
    assert_eq!(fonts.unkerned(&kerned, "AV"), None);
}

/// A letter spacing of `50%` is half "the width of a space (U+0020) in the current font" (page
/// 37): Helvetica's space is 278 (§9.6.2.2), 1.39 points at 10 and half width, so half of it,
/// 0.695, follows each of `HH`'s two 3.61-point glyphs, 8.61 in all (ADR 8405).
#[test]
fn a_letter_spacing_by_a_share_of_a_space_is_the_faces_space() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let spaced = Font {
        letter_spacing: LetterSpacing::OfSpace(0.5),
        horizontal_scale: 0.5,
        ..font("Helvetica", false, false)
    };
    assert!((fonts.advance(&spaced, "HH") - 8.61).abs() < 1e-4);
}

/// A vertical scale heightens the line with its glyphs, and a baseline shift moves neither the
/// line nor the advance (pages 741–742, ADR 8405): the line at twice the height is twice the
/// unscaled one, both reaches.
#[test]
fn a_vertical_scale_heightens_the_line_and_a_shift_does_not() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let plain = font("Helvetica", false, false);
    let tall = Font {
        vertical_scale: 2.0,
        baseline_shift: 3.0,
        ..plain.clone()
    };
    let (line, tall_line) = (fonts.line(&plain), fonts.line(&tall));
    assert!((tall_line.ascent - 2.0 * line.ascent).abs() < 1e-9);
    assert!((tall_line.descent - 2.0 * line.descent).abs() < 1e-9);
    assert!((fonts.advance(&tall, "HH") - fonts.advance(&plain, "HH")).abs() < 1e-9);
}

/// A character neither the typeface's face nor its stand-in draws is lent by the first face this
/// program carries for the fourteen that does (ADR 8446): `ć` is outside the standard Latin set
/// the bundled Courier draws, and the bundled Helvetica draws it, so it is set and measured in
/// Helvetica's metrics and the lender is said.
#[test]
fn a_character_no_stand_in_draws_is_lent_by_another_carried_face() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let courier = font("Courier", false, false);
    let face = fonts.face(&courier).expect("the Courier stand-in");
    let glyph = fonts
        .code(&courier, &face, '\u{107}')
        .expect("a lent glyph");
    assert!(!std::sync::Arc::ptr_eq(&glyph.face, &face.font));
    assert!(fonts.unset().is_empty(), "{:?}", fonts.unset());
    assert_eq!(
        fonts.supplemented(),
        [super::Unsupplied {
            font: courier.clone(),
            source: FaceSource::Lent {
                stand_in: "Courier".to_owned(),
                lender: "Helvetica".to_owned(),
            },
        }]
    );
    let lent = f64::from(glyph.face.advance(glyph.code)) * 10.0;
    assert!((fonts.advance(&courier, "\u{107}") - lent).abs() < 1e-9);
}

/// The installed face this machine offers for `character` in the style `stand_in` names, of
/// those this program may write: the question [`FormFonts::code`] asks after the carried faces.
fn installed_for(stand_in: &str, character: char) -> Option<String> {
    let stood_in = crate::variable_text::substituted_font(&pdf_syntax::Name::new(
        stand_in.as_bytes().to_vec(),
    ));
    let mut asked =
        pdf_font::substitute::Request::derive(&pdf_syntax::Document::empty(), &stood_in, None);
    asked.standard = false;
    pdf_font::substitute::installed_covering_embeddable(asked, &[character])
        .map(|program| pdf_font::embed::postscript_name(&program))
}

/// A character no face this program carries draws is lent by a face installed on this machine
/// where one draws it and may be written (ADR 8477), measured in that face's metrics and said
/// with its name; on a machine offering none it stays unset, by name. U+2012 (figure dash) and
/// U+25B6 (black right-pointing triangle) are in none of the carried faces. Which branch runs is
/// the machine's, so the expectation is computed from the machine's own answer.
#[test]
fn a_character_no_carried_face_draws_is_lent_by_an_installed_face() {
    let document = with_fonts("", &[]);
    let fonts = FormFonts::new(&document);
    let arial = font("Arial", false, false);
    let face = fonts.face(&arial).expect("the Arial stand-in");
    for character in ['\u{2012}', '\u{25B6}'] {
        let glyph = fonts.code(&arial, &face, character);
        if let Some(name) = installed_for("Arial", character) {
            let glyph = glyph.expect("a glyph the installed face lends");
            assert!(!std::sync::Arc::ptr_eq(&glyph.face, &face.font));
            assert!(glyph.face.outline(glyph.code).is_some());
            let lent = f64::from(glyph.face.advance(glyph.code)) * 10.0;
            assert!(lent > 0.0);
            assert!((fonts.advance(&arial, &character.to_string()) - lent).abs() < 1e-9);
            assert!(
                fonts.supplemented().contains(&super::Unsupplied {
                    font: arial.clone(),
                    source: FaceSource::Installed {
                        stand_in: "Arial".to_owned(),
                        face: name,
                    },
                }),
                "{:?}",
                fonts.supplemented()
            );
        } else {
            assert!(glyph.is_none());
            assert!(
                fonts
                    .unset()
                    .iter()
                    .any(|unset| unset.character == character)
            );
        }
    }
}
