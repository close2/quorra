//! A profile's answer about one site holds at that site, and a shipped profile keeps its promise.
//!
//! `doc/rfc/0007` section 1 makes `stop` the operator's answer: the conversion writes nothing
//! rather than take what that site costs. `doc/rfc/0014` section 7 makes *no-data-loss* keep
//! information or stop, and `doc/profiles/as-shown.toml` names itself for what the window showed.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;

const SEPARATIONS: &str = "graphics/separations-of-one-name-agree";

/// The plan the shipped `profile` makes at `target`, with the losses it grants.
fn shipped(profile: &str, target: Target) -> ArchivePlan {
    let text = named(profile).expect("a shipped profile").text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.authorisations(target),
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
        for profile in ["as-shown", "no-data-loss", "state-every-loss"] {
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            assert!(
                matches!(decision(&report, SEPARATIONS), Decision::Refused(_)),
                "{profile}, {target}\n{}",
                conversion(&report).render()
            );
            assert!(output.is_none(), "{profile}, {target}");
        }
        // A press having the ink ignores both definitions, and this profile is named for a print;
        // what a screen shows changes, and the report says so.
        let (report, output) = convert_with_plan(&source, &shipped("as-if-printed", target));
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
fn a_stop_leaves_the_photograph_another_row_grants() {
    // `as-if-printed` stops where a transfer function would be dropped, and its answer at
    // `fonts/font-programs-embedded` photographs the page with the function applied, as ISO
    // 32000-2 §10.5 has a print show it (ADR 2889): the stop's own loss is not taken.
    let target = Target::Four(Flavour::Plain);
    let source = finer_remedies::an_inverting_transfer_function();
    let plan = shipped("as-if-printed", target);
    let site = "graphics/no-transfer-function-in-a-graphics-state";
    assert!(plan.stopped.contains(site));
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Authorised { losses, .. } = decision(&report, site) else {
        panic!("{:?}", decision(&report, site));
    };
    assert!(!losses.contains(Loss::TransferFunction));
    assert!(output.is_some(), "{}", conversion(&report).render());
}
