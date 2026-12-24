//! A profile's answer about one site holds at that site, and a shipped profile keeps its promise.
//!
//! `doc/rfc/0007` section 1 makes `stop` the operator's answer: the conversion writes nothing
//! rather than take what that site costs. `doc/rfc/0014` section 7 makes *no-data-loss* keep
//! information or stop, and `doc/profiles/as-shown.toml` names itself for what the window showed.

use super::statement::{holds_fact, stated};
use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;

const SEPARATIONS: &str = "graphics/separations-of-one-name-agree";

/// The plan the shipped `profile` makes at `target`, with the losses it grants.
fn shipped(profile: &str, target: Target) -> ArchivePlan {
    let text = named(profile).expect("a shipped profile").text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

#[test]
fn a_stop_at_one_site_outlasts_the_loss_another_site_accepts() {
    // Both rows of ISO 19005-2 section 6.7.4 cost the loss `language-identifier`; the profile
    // accepts it for the catalog and stops at an element's own statement (ADR 2066, ADR 9554).
    let target = Target::Two(Level::A);
    let source = three_malformed_languages();
    let plan = shipped("only-metadata-loss", target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, CATALOG_LANG),
        Decision::Authorised {
            losses: Losses::one(Loss::LanguageIdentifier),
            rewrite: Rewrite::CatalogLanguageRestated,
        }
    );
    assert_eq!(
        decision(&report, MARKED_LANG),
        Decision::Unauthorised {
            losses: Losses::one(Loss::LanguageIdentifier),
            rewrite: Rewrite::MarkedLanguagesRestated,
        }
    );
    assert!(output.is_none(), "a stop writes no file");

    // The same file with nothing at the stopped site converts: the stop is about that site alone.
    let catalog_only = Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en_GB)".to_owned(),
        objects: vec!["<< /Type /StructTreeRoot >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&catalog_only, &plan);
    assert!(output.is_some(), "{}", conversion(&report).render());
}

#[test]
fn a_profile_that_keeps_the_windows_colours_stops_at_one_ink_defined_two_ways() {
    // ISO 32000-2 §8.6.6.4: "For an additive device such as a computer display, a Separation colour
    // space never applies a process colourant directly; it always reverts to the alternate colour
    // space", so each definition paints its own colour and settling on one repaints the other's.
    for (target, base) in [
        (Target::Two(Level::B), Conforming::part_two as fn() -> _),
        (
            Target::Four(Flavour::Plain),
            Conforming::default as fn() -> _,
        ),
    ] {
        let source = a_colourant_defined_twice_in(base(), 1);
        for profile in ["as-shown", "no-data-loss"] {
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            assert!(
                matches!(decision(&report, SEPARATIONS), Decision::Refused(_)),
                "{profile}, {target}\n{}",
                conversion(&report).render()
            );
            assert!(output.is_none(), "{profile}, {target}");
        }
        // The one that converts whatever the window shows keeps the page as its picture, in which
        // each definition's marks have the colour they were drawn in (ADR 9984).
        let (report, output) = convert_with_plan(&source, &shipped("state-every-loss", target));
        let output = written(&report, output);
        assert_eq!(conversion(&report).photographed.len(), 1);
        assert!(
            photographed::largest_difference(
                &photographed::drawn(&source),
                &photographed::drawn(&output)
            ) <= 1
        );
        // The lowest bar converts it: one definition wins, what a screen shows of the other's marks
        // changes, and the report says so.
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        assert!(output.is_some(), "{}", conversion(&report).render());
        let Decision::Configured { warns, .. } = decision(&report, SEPARATIONS) else {
            panic!("the profile's supply answers the row");
        };
        assert!(warns.contains("changes colour"), "{warns}");
    }
}

#[test]
fn a_profile_that_loses_no_information_keeps_a_hidden_notes_words() {
    // `Hidden`, then no F at all: ISO 19005-2 section 6.3.2 fails both, and removing either note
    // would take its /Contents out of the file.
    for flags in ["/F 2", ""] {
        for (target, base) in [
            (Target::Two(Level::B), Conforming::part_two as fn() -> _),
            (
                Target::Four(Flavour::Plain),
                Conforming::default as fn() -> _,
            ),
        ] {
            let source = Conforming {
                page: "/Annots [6 0 R]".to_owned(),
                objects: vec![format!(
                    "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] {flags} \
                         /Contents (the only copy) /AP << /N 7 0 R >> >>"
                )],
                binary_objects: vec![stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources << >> /Length 15",
                    b"0 0 20 20 re f ",
                )],
                ..base()
            }
            .build();
            let (report, output) = convert_with_plan(&source, &shipped("no-data-loss", target));
            let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let page = pdf_model::Pages::new(&document).get(0).expect("the page");
            let annots = document.get_key(&page.dict, "Annots");
            let said: Vec<Vec<u8>> = annots
                .as_array()
                .expect("the page's annotations")
                .iter()
                .filter_map(|entry| {
                    let annotation = document.resolve(entry);
                    let words = document.get_key(annotation.as_dict()?, "Contents");
                    words.as_string().map(<[u8]>::to_vec)
                })
                .collect();
            assert_eq!(said, vec![b"the only copy".to_vec()], "{flags:?}, {target}");
        }
    }
}

#[test]
fn a_profile_that_states_a_removal_makes_it() {
    // `append-statement` is `discard` with the loss written on an appended page (`doc/rfc/0014`
    // section 4), so the hidden note goes, and what the page says of it is true.
    let target = Target::Two(Level::B);
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /F 2 /Contents (a draft) \
             /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources << >> /Length 15",
            b"0 0 20 20 re f ",
        )],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&source, &shipped("state-every-loss", target));
    assert_eq!(
        decision(&report, "annotations/printable-and-visible"),
        Decision::Authorised {
            losses: Losses::one(Loss::HiddenAnnotation),
            rewrite: Rewrite::HiddenAnnotationRemoved,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("the page");
    let annots = document.get_key(&page.dict, "Annots");
    assert!(annots.as_array().is_none_or(<[_]>::is_empty), "{annots:?}");
    assert!(pages.get(1).is_some(), "the page that states it");
}

#[test]
fn a_transfer_functions_page_is_pictured_by_its_own_site_and_the_function_is_not_dropped() {
    // The site's answer is `picture:page` and nothing else: the picture holds the function applied,
    // as ISO 32000-2 §10.5 has a screen show it (ADR 2889, ADR 9870), and the loss that would drop
    // the function is not taken.
    let target = Target::Four(Flavour::Plain);
    let source = finer_remedies::an_inverting_transfer_function();
    let plan = shipped("at-least-a-scan", target);
    let site = "graphics/no-transfer-function-in-a-graphics-state";
    assert!(plan.stopped.at(site).contains(Loss::PageAsImage));
    assert!(!plan.stopped.at(site).contains(Loss::TransferFunction));
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Authorised { losses, .. } = decision(&report, site) else {
        panic!("{:?}", decision(&report, site));
    };
    assert!(!losses.contains(Loss::TransferFunction));
    assert!(output.is_some(), "{}", conversion(&report).render());
}

#[test]
fn an_automatic_layer_switch_goes_and_is_stated_under_the_profile_that_states_every_loss() {
    // ISO 19005-2 section 6.9 forbids a configuration's /AS; the window drew the state /D gives, so
    // no mark moves and what goes is the switching, which the appended page says (ADR 9849).
    let target = Target::Two(Level::B);
    let row = "optional-content/no-automatic-states";
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R] /D << /Name (Default) /Order [6 0 R] \
                  /AS [ << /Event /View /Category [/View] /OCGs [6 0 R] >> ] >> >>"
            .to_owned(),
        objects: vec!["<< /Type /OCG /Name (Layer) >>".to_owned()],
        contents: Some((
            String::new(),
            every_loss_stated::PAINTS_IN_DEVICE_RGB.to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let (report, output, statement) = every_loss_stated::converted_with_statement(&source, target);
    assert!(
        matches!(decision(&report, row), Decision::Authorised { .. }),
        "{}",
        conversion(&report).render()
    );
    let page = stated(&output, &statement);
    assert!(
        holds_fact(&page, &format!("Requirement: {row}")),
        "the appended page names the row: {page}"
    );
}

#[test]
fn a_boundary_no_window_draws_by_costs_no_document_its_conversion() {
    // ISO 19005-2 section 6.1.13 bounds each page boundary from below by 3 units, and ISO 32000-2
    // section 14.11.2.1 gives a trim box to production, never to what a window shows.
    let target = Target::Two(Level::B);
    let source = Conforming {
        page: "/TrimBox [0 0 1 1]".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    for profile in ["as-shown", "at-least-a-scan"] {
        let (report, output) = convert_with_plan(&source, &shipped(profile, target));
        let output =
            output.unwrap_or_else(|| panic!("{profile}: {}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{profile}"
        );
        assert!(
            !String::from_utf8_lossy(&output).contains("/TrimBox"),
            "{profile}"
        );
    }
}

/// The first page's crop box in `bytes` as this reader shows the page.
fn shown_crop(bytes: &[u8]) -> [f32; 4] {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    pdf_model::Pages::new(&document)
        .get(0)
        .expect("the page")
        .crop_box
}

#[test]
fn a_crop_box_past_the_limit_is_written_as_what_the_window_shows() {
    // ISO 32000-2 section 14.11.2.1: a crop box past the media box is "its intersection with the
    // media box", so a page 200 units wide cropped to [0 0 20000 90] is shown to [0 0 200 90], and
    // the archive shows no more. A box under ISO 19005-2 section 6.1.13's 3 units has no such
    // legal spelling: the archive holds the least one around it, and not the page.
    let target = Target::Two(Level::B);
    for (stated, written, costs) in [
        ("[0 0 20000 90]", [0.0, 0.0, 200.0, 90.0], false),
        ("[10 20 12 150]", [10.0, 20.0, 13.0, 150.0], true),
        ("[199 199 200 200]", [197.0, 197.0, 200.0, 200.0], true),
        ("[0.5 0.5 1.5 100]", [0.0, 0.5, 3.0, 100.0], true),
        ("[0 0 20000 20000]", [0.0, 0.0, 200.0, 200.0], false),
    ] {
        let source = Conforming {
            page: format!("/CropBox {stated}"),
            ..Conforming::part_two()
        }
        .build();
        for profile in ["as-shown", "at-least-a-scan"] {
            let at = format!("{profile} {stated}");
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let output = output.unwrap_or_else(|| panic!("{at}: {}", conversion(&report).render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert_eq!(shown_crop(&output), written, "{at}");
            if !costs {
                assert_eq!(shown_crop(&output), shown_crop(&source), "{at}");
            }
            assert_eq!(
                conversion(&report)
                    .removed_boundaries
                    .iter()
                    .all(pdf_archive_convert::RemovedBoundary::costs_nothing),
                !costs,
                "{at}"
            );
        }
        // What moves nothing is asked of nobody.
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(output.is_some(), !costs, "{}", conversion(&report).render());
    }
}

#[test]
fn a_crop_box_two_pages_inherit_is_written_as_each_of_them_shows_it() {
    // ISO 32000-2 section 7.7.3.4: both pages take the node's /CropBox. One is narrowed by it and
    // the other, on a smaller media box, is not, so no one entry on the node answers both.
    let target = Target::Two(Level::B);
    let page = |media: &str| {
        format!(
            "<< /Type /Page /Parent 6 0 R /MediaBox {media} /Resources << >> /Contents 4 0 R >>"
        )
    };
    let source = Conforming {
        objects: vec![
            "<< /Type /Pages /Parent 2 0 R /Kids [7 0 R 8 0 R] /Count 2 /CropBox [0 0 20000 90] >>"
                .to_owned(),
            page("[0 0 200 200]"),
            page("[0 0 80 80]"),
        ],
        more_pages: vec![6],
        ..Conforming::part_two()
    }
    .build();
    let source = replacing(&source, b"0 R] /Count 2 >>", b"0 R] /Count 3 >>");
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let shown: Vec<_> = pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .map(|page| page.expect("a page").crop_box)
        .collect();
    assert_eq!(
        shown,
        [
            [0.0, 0.0, 200.0, 200.0],
            [0.0, 0.0, 200.0, 90.0],
            [0.0, 0.0, 80.0, 80.0]
        ]
    );
}

#[test]
fn a_press_screen_no_window_draws_costs_no_document_its_conversion() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5 admit halftone types 1 and 5 alone, and ISO 32000-2
    // section 10.6 gives a halftone to devices that cannot reproduce continuous tones.
    for (target, base) in [
        (Target::Two(Level::B), Conforming::part_two as fn() -> _),
        (
            Target::Four(Flavour::Plain),
            Conforming::default as fn() -> _,
        ),
    ] {
        let source = Conforming {
            resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
            objects: vec![
                "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
                THRESHOLD_HALFTONE.to_owned(),
            ],
            contents: Some((String::new(), b"/G0 gs 1 0 0 rg 10 10 50 50 re f".to_vec())),
            ..base()
        }
        .build();
        for profile in ["as-shown", "at-least-a-scan"] {
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let output = output
                .unwrap_or_else(|| panic!("{profile} {target}: {}", conversion(&report).render()));
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} {target}"
            );
        }
    }
}
