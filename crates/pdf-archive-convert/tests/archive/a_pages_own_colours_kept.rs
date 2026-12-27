//! The colours a page states for itself, kept where the page's own dictionaries hold them: its
//! default colour spaces beneath a form that names no resources, and the destination profile of
//! its own output intent.
//!
//! ISO 32000-2 §7.8.3 has such a form read against the resource dictionary of the page it is used
//! on, and §8.6.5.6 finds `DefaultRGB` in that dictionary, so a form dictionary the conversion
//! writes has to carry the default the form was drawn through. ISO 19005-4 section 6.2.3 defines a
//! PDF/A output intent once and lets it sit on a page, so the page's profile answers the rules the
//! catalog's does.

use super::*;

/// The row a page's own `OutputIntents` array is judged by.
const PAGE_ROW: &str = "graphics/page-output-intents-have-the-same-shape";

/// A colour space whose primaries are far from any the conversion ships: red and blue exchanged.
const EXCHANGED: &str = "[/CalRGB << /WhitePoint [0.9505 1 1.089] \
                         /Matrix [0.1805 0.0722 0.9505 0.3576 0.7152 0.1192 0.4124 0.2126 0.0193] >>]";

/// A form painting in `DeviceRGB` that states no resource dictionary.
const UNRESOURCED: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length 28 >>\n\
                           stream\n1 0.25 0 rg 0 0 100 100 re f\nendstream";

/// The commands every page of `bytes` draws.
fn every_page_drawn(bytes: &[u8]) -> Vec<String> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            format!(
                "{:?}",
                pdf_model::interpret(&document, &page)
                    .display_list
                    .commands()
            )
        })
        .collect()
}

#[test]
fn a_form_without_resources_keeps_the_default_rgb_of_its_page() {
    let source = a_duplicated_profile(
        true,
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
        "",
        "/F Do",
        &[UNRESOURCED],
    );
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(every_page_drawn(&source), every_page_drawn(&output));
}

#[test]
fn a_form_two_pages_colour_differently_is_written_once_for_each() {
    // Object 9 is a second page whose resources state no default, so one dictionary on the form
    // would recolour it on one of the two pages: each page is given its own copy.
    let mut fixture = Conforming {
        catalog: "/OutputIntents [7 0 R]".to_owned(),
        resources: format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
        contents: Some((String::new(), b"/F Do".to_vec())),
        ..Conforming::default()
    };
    let icc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/GRACoL2006_Coated1v2.icc"
    ))
    .expect("the shipped profile is in the tree");
    let mut hex = String::new();
    for byte in &icc {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    fixture.objects = vec![
        format!(
            "<< /N 4 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
            hex.len()
        ),
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
         /DestOutputProfile 6 0 R >>"
            .to_owned(),
        UNRESOURCED.to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /XObject << /F 8 0 R >> >> >>"
            .to_owned(),
    ];
    fixture.more_pages = vec![9];
    let source = fixture.build();
    let [first, second] = every_page_drawn(&source)
        .try_into()
        .expect("the fixture has two pages");
    assert_ne!(first, second, "the two pages colour the form differently");
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let [first_after, second_after] = every_page_drawn(&output)
        .try_into()
        .expect("the output has two pages");
    assert_drawn_within(&first, &first_after, 1.0 / 255.0);
    assert_drawn_within(&second, &second_after, 1.0 / 255.0);
}

/// A part 4 page whose own output intent, and not the catalog's, names `profile`.
fn a_page_intent_over(profile: &[u8]) -> Vec<u8> {
    Conforming {
        page: "/OutputIntents [6 0 R]".to_owned(),
        contents: Some((String::new(), b"1 0.25 0 rg 10 10 50 50 re f".to_vec())),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(&format!("/N 3 /Length {}", profile.len()), profile)],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_page_profile_whose_header_misstates_it_is_restated_and_draws_the_same() {
    // The page's half of `a_version_five_header_on_a_1998_destination_profile_...`: a version 2
    // matrix-and-curve profile whose header names ICC.2:2023, which builds no profile that way.
    let mut profile = SRGB.to_vec();
    profile[8..12].copy_from_slice(&[5, 0, 0, 0]);
    let source = a_page_intent_over(&profile);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, PAGE_ROW),
            Decision::Mechanical(Rewrite::PageSharedDestinationProfile)
        ),
        "{:?}",
        decision(&report, PAGE_ROW)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_page_profile_short_of_a_tag_under_its_own_edition_stays_refused() {
    let mut profile = SRGB.to_vec();
    profile[8..12].copy_from_slice(&[4, 0x40, 0, 0]);
    rename_tag(&mut profile, *b"rXYZ", *b"zzzz");
    let (report, output) = to_part_four(&a_page_intent_over(&profile));
    assert!(
        matches!(decision(&report, PAGE_ROW), Decision::Refused(_)),
        "{:?}",
        decision(&report, PAGE_ROW)
    );
    assert!(output.is_none());
}
