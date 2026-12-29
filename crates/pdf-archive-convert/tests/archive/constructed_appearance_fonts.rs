//! The fonts a constructed appearance shows, part of the population the font embedding reads
//! (ADR 6629, review 2380 finding V04).
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 bind every glyph a font
//! renders, and §12.7.4.3 lays a field's value out in the `/DA` font its `/DR` names, so a field
//! appearance this conversion constructs renders that font in the written file. The embedding
//! decides which glyphs a subset keeps from what is shown, and before ADR 6629 it saw only the
//! pages: a glyph only the field showed was cut, and the second conversion (ADR 2534) could then
//! only give it `.notdef`.
use std::fmt::Write as _;
use std::sync::Arc;

use super::{
    Conforming, Converted, Decision, Level, Target, a_supplied_font, conversion, convert,
    convert_with_plan, holds,
};
use pdf_archive::{Flavour, Verdict};
use pdf_archive_convert::{Authorisations, LgcPack, Loss, PackFiles, Rewrite};

/// The requirement a glyph cut from a subset fails, and the rewrite that answered it by
/// `.notdef` before ADR 6629.
const EVERY_GLYPH_DEFINED: &str = "fonts/embedded-programs-define-every-glyph-shown";

/// A form asking for its field's appearance, whose `/DA` font is `font` under `/F1`, with the page
/// showing `page` in it — or nothing at all, where `page` is `None` — and the field's value
/// `value`, a §7.9.2.2 text string written as it goes in the file.
fn a_form_in(base: Conforming, font: &[&str], page: Option<&str>, value: &str) -> Vec<u8> {
    a_field_in(base, font, page, &format!("/FT /Tx /V {value}"))
}

/// [`a_form_in`] with the field's own entries `field`: its type, its flags, and its value.
fn a_field_in(base: Conforming, font: &[&str], page: Option<&str>, field: &str) -> Vec<u8> {
    let (resources, contents) = page.map_or_else(
        || (String::new(), b"0 g 10 100 20 20 re f".to_vec()),
        |shown| {
            (
                "/Font << /F1 6 0 R >>".to_owned(),
                format!("0 g BT /F1 12 Tf 10 100 Td ({shown}) Tj ET").into_bytes(),
            )
        },
    );
    let mut objects: Vec<String> = font.iter().map(|object| (*object).to_owned()).collect();
    let widget = 6_usize.saturating_add(objects.len());
    objects.push(format!(
        "<< /Type /Annot /Subtype /Widget /F 4 /Rect [10 10 190 40] /T (Total) {field} \
         /DA (/F1 12 Tf 0 g) >>"
    ));
    Conforming {
        catalog: format!(
            "/AcroForm << /Fields [{widget} 0 R] /NeedAppearances true /DA (/F1 12 Tf 0 g) \
             /DR << /Font << /F1 6 0 R >> >> >>"
        ),
        page: format!("/Annots [{widget} 0 R]"),
        resources,
        contents: Some((String::new(), contents)),
        objects,
        ..base
    }
    .build()
}

/// Helvetica, one of the standard 14, named and never carried.
const HELVETICA: &[&str] =
    &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"];

/// `Times-Roman` with no program, its codes 65 to 67 naming Greek small beta, Latin small a with
/// ogonek and Cyrillic capital Zhe by the Adobe Glyph List's names, which the shipped serif face
/// does not hold and the Latin-Greek-Cyrillic pack's does (ADR 2934).
const TIMES_SHOWING_GREEK_POLISH_AND_CYRILLIC: &[&str] = &[
    "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /FirstChar 65 /LastChar 67 \
     /Widths [500 444 900] /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding \
     /Differences [65 /beta /aogonek /afii10024] >> /FontDescriptor 7 0 R >>",
    "<< /Type /FontDescriptor /FontName /Times-Roman /Flags 34 /FontBBox [-168 -218 1000 898] \
     /ItalicAngle 0 /Ascent 683 /Descent -217 /CapHeight 662 /StemV 84 >>",
];

/// Both parts, each with the fixture built for it.
fn both_parts() -> [(Target, Conforming); 2] {
    [
        (Target::Two(Level::B), Conforming::part_two()),
        (Target::Four(Flavour::Plain), Conforming::default()),
    ]
}

#[test]
fn a_font_only_a_field_shows_is_embedded_by_the_conversion_of_the_first_output() {
    // The case the finding planted: no page shows Helvetica, so no survey of the source sees it,
    // and the source fails no font requirement. The first output's constructed appearance
    // renders it unembedded, and ADR 2534's second conversion embeds it as the content it is.
    for (target, base) in both_parts() {
        let source = a_form_in(base, HELVETICA, None, "(abc)");
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.expect("the constructed appearance's font is embedded");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert!(
            conversion(&report)
                .settled
                .contains(&"fonts/font-programs-embedded"),
            "the second conversion embedded it: {:?}",
            conversion(&report).settled
        );
    }
}

#[test]
fn a_whole_face_embedded_for_a_page_draws_what_only_the_field_shows() {
    // The shipped face is embedded whole, so the field's own letters are in the program whatever
    // the survey saw, and the first output stands.
    for (target, base) in both_parts() {
        let source = a_form_in(base, HELVETICA, Some("a"), "(xyz)");
        let (report, output) = convert(&source, target, Authorisations::default());
        let held = holds(&output.expect("it converts"), target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(conversion(&report).settled, [] as [&str; 0]);
    }
}

/// A reader of the pack directory `QUORRA_LGC_PACK` names.
#[derive(Debug)]
struct Directory(std::path::PathBuf);

impl PackFiles for Directory {
    fn read(&self, file: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(file)).ok()
    }
}

#[test]
#[ignore = "needs the Latin-Greek-Cyrillic pack, a download that is not part of a checkout: \
            QUORRA_LGC_PACK=<dir> names it (doc/lgc-pack.md)"]
fn a_glyph_only_a_field_shows_is_kept_in_the_subset_the_pages_ask_for() {
    // The page shows beta, which only the pack's serif face draws, so the embedding cuts that
    // face to a subset; the field shows a with ogonek and Zhe in the same font. Before ADR 6629
    // the subset held beta alone, the first output failed the glyph requirement at the field's
    // two codes, and the second conversion answered it with `NotdefGlyphGiven`: two boxes where
    // the value is, in a file both validators pass.
    let directory = std::env::var_os("QUORRA_LGC_PACK")
        .expect("QUORRA_LGC_PACK names the directory the pack was unpacked into");
    for (target, base) in both_parts() {
        let source = a_form_in(
            base,
            TIMES_SHOWING_GREEK_POLISH_AND_CYRILLIC,
            Some("A"),
            "<FEFF01050416>",
        );
        let mut plan = a_supplied_font(target, "NotThisFont", &[]);
        plan.lgc_pack = Some(LgcPack::new(Arc::new(Directory(directory.clone().into()))));
        let mut authorised = Authorisations::default();
        authorised.authorise(Loss::MachineFace);
        plan.authorised = authorised;
        let (report, output) = convert_with_plan(&source, &plan);
        let held = holds(&output.expect("it converts"), target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let conversion = conversion(&report);
        assert!(
            conversion.settled.is_empty(),
            "the first output stands, its subset holding the field's glyphs: {:?}",
            conversion.settled
        );
        assert!(
            !conversion.decided.iter().any(|decided| {
                decided.requirement == EVERY_GLYPH_DEFINED
                    || matches!(
                        decided.decision,
                        Decision::Stated {
                            rewrite: Rewrite::NotdefGlyphGiven,
                            ..
                        }
                    )
            }),
            "no glyph the field shows is answered by .notdef"
        );
    }
}

/// `text` as a §7.9.2.2 text string in UTF-16BE, written as the hexadecimal string it goes in the
/// file as.
fn utf16(text: &str) -> String {
    let mut hex = String::from("<FEFF");
    for unit in text.encode_utf16() {
        let _ = write!(hex, "{unit:04X}");
    }
    hex.push('>');
    hex
}

#[test]
#[ignore = "needs the Latin-Greek-Cyrillic pack, a download that is not part of a checkout: \
            QUORRA_LGC_PACK=<dir> names it (doc/lgc-pack.md)"]
fn a_glyph_a_field_shows_beside_a_machine_face_is_kept_in_the_subset_the_pages_ask_for() {
    // The page shows beta in the `/DR` font, which only the pack's serif face draws, so the
    // embedding cuts that face to a subset. The field is rich text (§12.7.4.3, Table 228's
    // `RichText` flag): a with ogonek in the `/DA` font, and an ideograph in a span set in
    // Helvetica, which no compiled-in face draws, so the construction sets it in a face of this
    // machine's (ADR 1660). The stream names the document's font beside one the construction
    // writes itself, and before ADR 6686 it was left out of the fonts' survey whole: the subset
    // held beta alone and the second conversion gave a with ogonek `.notdef`.
    let directory = std::env::var_os("QUORRA_LGC_PACK")
        .expect("QUORRA_LGC_PACK names the directory the pack was unpacked into");
    let markup =
        utf16("<body><p>\u{105}<span style=\"font-family:Helvetica\">\u{4E2D}</span></p></body>");
    let field = format!(
        "/FT /Tx /Ff 33554432 /V {} /RV {markup}",
        utf16("\u{105}\u{4E2D}")
    );
    for (target, base) in both_parts() {
        let source = a_field_in(
            base,
            TIMES_SHOWING_GREEK_POLISH_AND_CYRILLIC,
            Some("A"),
            &field,
        );
        let mut plan = a_supplied_font(target, "NotThisFont", &[]);
        plan.lgc_pack = Some(LgcPack::new(Arc::new(Directory(directory.clone().into()))));
        let mut authorised = Authorisations::default();
        authorised.authorise(Loss::MachineFace);
        plan.authorised = authorised;
        let (report, output) = convert_with_plan(&source, &plan);
        let held = holds(&output.expect("it converts"), target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let conversion = conversion(&report);
        assert!(
            !conversion.decided.iter().any(|decided| {
                decided.requirement == EVERY_GLYPH_DEFINED
                    || matches!(
                        decided.decision,
                        Decision::Stated {
                            rewrite: Rewrite::NotdefGlyphGiven,
                            ..
                        }
                    )
            }),
            "no glyph the field shows is answered by .notdef: {:?}",
            conversion.settled
        );
    }
}

#[test]
#[ignore = "needs the Latin-Greek-Cyrillic pack, a download that is not part of a checkout: \
            QUORRA_LGC_PACK=<dir> names it (doc/lgc-pack.md)"]
fn a_field_no_face_of_this_machine_draws_is_laid_out_in_the_packs() {
    // §12.7.4.3 lays the value out in the `/DA`'s font. On a machine with no fonts of its own the
    // document's Times-Roman, which embeds nothing, has the shipped face's Latin letters, and the
    // pack is asked last (ADR 10605): for the plain value, for each font of a rich one, and for a
    // `/DA` naming a font the form does not define, whose stand-in this program chose. The shipped sans has
    // Greek and Cyrillic letters, so it is Times the last form asks for.
    if super::judged_without_machine_faces(
        a_field_no_face_of_this_machine_draws_is_laid_out_in_the_packs,
    ) {
        return;
    }
    let directory = std::env::var_os("QUORRA_LGC_PACK")
        .expect("QUORRA_LGC_PACK names the directory the pack was unpacked into");
    let value = utf16("\u{105}\u{416}");
    let rich = utf16(
        "<body><p>\u{105}<span style=\"font-family:Helvetica\">\u{416}\u{3B2}</span></p></body>",
    );
    let greek_and_russian = utf16("\u{39A}\u{3B1}\u{3BB}\u{3AE} \u{41C}\u{438}\u{440}");
    for (fonts, field) in [
        (
            TIMES_SHOWING_GREEK_POLISH_AND_CYRILLIC,
            format!("/FT /Tx /V {value}"),
        ),
        (
            TIMES_SHOWING_GREEK_POLISH_AND_CYRILLIC,
            format!(
                "/FT /Tx /Ff 33554432 /V {} /RV {rich}",
                utf16("\u{105}\u{416}\u{3B2}")
            ),
        ),
        (HELVETICA, format!("/FT /Tx /V {greek_and_russian}")),
    ] {
        for (target, base) in both_parts() {
            // The last form's `/DA` names Times by an abbreviation its `/DR` does not define.
            let mut source = a_field_in(base, fonts, None, &field);
            if fonts == HELVETICA {
                let (stated, abbreviated) = (b"(/F1 12 Tf 0 g)", b"(/TiRo 9 Tf   )");
                for at in 0..source.len() {
                    if source[at..].starts_with(stated) {
                        source[at..at + stated.len()].copy_from_slice(abbreviated);
                    }
                }
            }
            let mut plan = a_supplied_font(target, "NotThisFont", &[]);
            plan.authorised.authorise(Loss::MachineFace);
            plan.authorised.authorise(Loss::StandInFace);
            let (report, output) = convert_with_plan(&source, &plan);
            assert!(output.is_none(), "without the pack it is refused: {field}");
            let said = conversion(&report).render();
            assert!(said.contains("holds a form field"), "{said}");
            plan.lgc_pack = Some(LgcPack::new(Arc::new(Directory(directory.clone().into()))));
            let (report, output) = convert_with_plan(&source, &plan);
            let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            assert!(
                !conversion(&report)
                    .decided
                    .iter()
                    .any(|decided| decided.requirement == EVERY_GLYPH_DEFINED),
                "every character has its glyph"
            );
        }
    }
}

/// Times-Roman as a form usually names it: a Latin encoding, and no program.
const TIMES: &[&str] =
    &["<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>"];

/// A field whose `/DA` names `fonts`, converted on a machine with no fonts,
/// with the pack `pack` names where it names one.
fn converted_under(
    target: Target,
    base: Conforming,
    (fonts, field): (&[&str], &str),
    pack: Option<&std::ffi::OsStr>,
) -> (Converted, Option<Vec<u8>>) {
    let mut plan = a_supplied_font(target, "NotThisFont", &[]);
    plan.authorised.authorise(Loss::MachineFace);
    plan.authorised.authorise(Loss::StandInFace);
    plan.lgc_pack = pack.map(|at| LgcPack::new(Arc::new(Directory(at.into()))));
    convert_with_plan(&a_field_in(base, fonts, None, field), &plan)
}

/// The converted file holds the value whole, conforms, and its report names the font set aside.
fn holds_the_value_whole(target: Target, report: &Converted, output: Option<Vec<u8>>) {
    let said = conversion(report).render();
    let output = output.unwrap_or_else(|| panic!("{said}"));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        said.contains("this viewer's stand-in for /F1"),
        "the report names the font set aside: {said}"
    );
    assert!(
        !conversion(report)
            .decided
            .iter()
            .any(|decided| decided.requirement == EVERY_GLYPH_DEFINED),
        "every character has its glyph"
    );
}

/// **A value the document's font has no codes for is set whole in another face** (ISO 32000-2 §12.7.4.3
/// names the font and says nothing of a value it cannot show; ADR 11156, review 3445 C02). The letters
/// `WinAnsiEncoding` has no code for are in the face compiled in for Helvetica, so no pack is needed, for a plain value and for a
/// rich one.
#[test]
fn a_value_the_documents_font_has_no_codes_for_is_set_in_another() {
    if super::judged_without_machine_faces(
        a_value_the_documents_font_has_no_codes_for_is_set_in_another,
    ) {
        return;
    }
    for value in [
        "Za\u{142}\u{105}cznik",
        "\u{39A}\u{3B1}\u{3BB}\u{3AE} \u{41C}\u{438}\u{440}",
    ] {
        let rich = utf16(&format!("<body><p>{value}</p></body>"));
        let value = utf16(value);
        for field in [
            format!("/FT /Tx /V {value}"),
            format!("/FT /Tx /Ff 33554432 /V {value} /RV {rich}"),
        ] {
            for (target, base) in both_parts() {
                let (report, output) = converted_under(target, base, (HELVETICA, &field), None);
                holds_the_value_whole(target, &report, output);
            }
        }
    }
}

/// The same for Greek and Russian letters asked for in Times, plain and rich, which only the pack has,
/// and without it the refusal.
#[test]
#[ignore = "needs the Latin-Greek-Cyrillic pack, a download that is not part of a checkout: \
            QUORRA_LGC_PACK=<dir> names it (doc/lgc-pack.md)"]
fn a_value_the_documents_font_has_no_codes_for_is_set_in_the_packs() {
    if super::judged_without_machine_faces(
        a_value_the_documents_font_has_no_codes_for_is_set_in_the_packs,
    ) {
        return;
    }
    let directory = std::env::var_os("QUORRA_LGC_PACK")
        .expect("QUORRA_LGC_PACK names the directory the pack was unpacked into");
    let value = "\u{39A}\u{3B1}\u{3BB}\u{3AE} \u{41C}\u{438}\u{440}";
    let rich = utf16(&format!("<body><p>{value}</p></body>"));
    let value = utf16(value);
    for (fonts, field) in [
        (TIMES, format!("/FT /Tx /V {value}")),
        (TIMES, format!("/FT /Tx /Ff 33554432 /V {value} /RV {rich}")),
    ] {
        for (target, base) in both_parts() {
            let (report, output) = converted_under(target, base, (fonts, &field), Some(&directory));
            holds_the_value_whole(target, &report, output);
        }
        for (target, base) in both_parts() {
            let (_, output) = converted_under(target, base, (fonts, &field), None);
            assert!(output.is_none(), "without the pack it is refused: {field}");
        }
    }
}
