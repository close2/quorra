//! A Type 3 font or a tiling pattern that states no `/Resources` is given one holding the default
//! colour space of the space it paints in (ADR 11610).
//!
//! ISO 32000-2 §9.6.4's Table 110 has a glyph procedure of a font stating none read its resources
//! from the page the font is used on. ISO 19005-2 section 6.2.4.3 and ISO 19005-4 section 6.2.4.3
//! admit a device colour where a default space is set for it, and the PDF Association's `TechNote 0010`,
//! note A028, counts only the dictionary explicitly associated with the stream. So the page's
//! default decides what the glyph shows and does not answer for it until the font states it.

use super::annotation_flags::shipped;
use super::*;

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A page painting in `DeviceRGB`, which the output intent takes, and in `DeviceCMYK`, and drawing with a Type 3 font and a tiling pattern, neither of
/// which states a resource dictionary; `glyph` is what the glyph paints.
fn lent(target: Target, glyph: &[u8]) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F 6 0 R >> /Pattern << /P 8 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"1 0 0 rg 0 0 9 9 re f 0 1 0 0 k 20 20 60 60 re f BT /F 40 Tf 100 20 Td (a) Tj ET \
              /Pattern cs /P scn 100 100 50 50 re f"
                .to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 7 0 R >> \
             /Encoding << /Type /Encoding /Differences [97 /a] >> /FirstChar 97 /LastChar 97 \
             /Widths [1000] >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream("", glyph),
            stream(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 9 9] /XStep 9 \
                 /YStep 9",
                b"0 0 1 0 k 0 0 5 5 re f",
            ),
        ],
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

#[test]
fn a_font_and_a_pattern_stating_no_resources_are_given_the_default_they_paint_in() {
    for target in TARGETS {
        for profile in ["as-shown", "at-least-a-scan"] {
            let source = lent(target, b"1000 0 d0 0 1 1 0 k 0 0 900 900 re f");
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let output = written(&report, output);
            let text = conversion(&report).render();
            assert!(conversion(&report).photographed.is_empty(), "{text}");
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            let document = Document::open(&output[..]).expect("it opens");
            let page = pdf_model::Pages::new(&document).get(0).expect("a page");
            let of_page = document.get_key(&page.resources, "ColorSpace");
            let of_page = of_page.as_dict().expect("the page's spaces");
            for (category, name) in [("Font", "F"), ("Pattern", "P")] {
                let named = document.get_key(&page.resources, category);
                let named = document.get_key(named.as_dict().expect("the category"), name);
                let stated = named
                    .as_dict()
                    .or_else(|| named.as_stream().map(|stream| &stream.dict))
                    .expect("a font or a pattern");
                let own = document.get_key(stated, "Resources");
                let spaces = document.get_key(own.as_dict().expect("its own"), "ColorSpace");
                assert_eq!(
                    spaces
                        .as_dict()
                        .and_then(|spaces| spaces.get("DefaultCMYK")),
                    of_page.get("DefaultCMYK"),
                    "{category}: the page's own default, so that no mark changes"
                );
                assert!(
                    spaces
                        .as_dict()
                        .is_some_and(|it| it.get("DefaultCMYK").is_some())
                );
            }
            for_verapdf(
                &format!("lent-resources-{profile}-{target}.pdf").replace('/', "-"),
                &output,
            );
        }
    }
}
