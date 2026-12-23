//! What a file states for a printer and no window shows: a PostScript `XObject`, a form's
//! PostScript, and the `/OPI` of a form or an image, each removed at the loss
//! `postscript-for-print` (ISO 19005-2 sections 6.2.8.1, 6.2.9.1 and 6.2.9.3; ADR 9858).
use super::{
    ArchivePlan, Conforming, Decision, Flavour, Level, Loss, Losses, Target, Verdict, conversion,
    convert_with_plan, decision, holds, plan_from, stream,
};

const STATE_EVERY_LOSS: &str = include_str!("../../../../doc/profiles/state-every-loss.toml");
const NO_DATA_LOSS: &str = include_str!("../../../../doc/profiles/no-data-loss.toml");
const AS_SHOWN: &str = include_str!("../../../../doc/profiles/as-shown.toml");
const AT_LEAST_A_SCAN: &str = include_str!("../../../../doc/profiles/at-least-a-scan.toml");
const KEEP_EVERYTHING: &str = include_str!("../../../../doc/profiles/keep-everything.toml");
const DERIVE_ATTACHMENTS: &str = include_str!("../../../../doc/profiles/derive-attachments.toml");
const FACTUR_X: &str = include_str!("../../../../doc/profiles/factur-x.toml");
const ONLY_METADATA_LOSS: &str = include_str!("../../../../doc/profiles/only-metadata-loss.toml");
const REFUSE_ANY_LOSS: &str = include_str!("../../../../doc/profiles/refuse-any-loss.toml");

fn planned(profile: &str, target: Target) -> ArchivePlan {
    let config =
        pdf_archive_convert::Configuration::read(profile, target).expect("the profile reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(profile, target)
    }
}

/// A page whose content draws one `XObject` stating `entries`.
fn a_page_drawing(entries: &str, data: &[u8], base: Conforming) -> Vec<u8> {
    let object = stream(
        &format!("/Type /XObject {entries} /Length {}", data.len()),
        data,
    );
    Conforming {
        objects: vec![String::from_utf8_lossy(&object).into_owned()],
        resources: "/XObject << /X0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"/X0 Do".to_vec())),
        ..base
    }
    .build()
}

/// Each kind of statement, the row it fails and the target it fails it at.
fn cases() -> [(&'static str, Target, Vec<u8>); 5] {
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    let form = "/Subtype /Form /BBox [0 0 1 1] /Resources << >>";
    let image = "/Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8";
    [
        (
            "graphics/no-postscript-xobjects",
            two,
            a_page_drawing("/Subtype /PS", b"showpage", Conforming::part_two()),
        ),
        (
            "graphics/no-postscript-passthrough-in-a-form-xobject",
            two,
            a_page_drawing(
                &format!("{form} /Subtype2 /PS"),
                b"",
                Conforming::part_two(),
            ),
        ),
        (
            "graphics/no-form-xobject-opi",
            two,
            a_page_drawing(&format!("{form} /OPI << >>"), b"", Conforming::part_two()),
        ),
        (
            "graphics/no-form-xobject-opi",
            four,
            a_page_drawing(&format!("{form} /OPI << >>"), b"", Conforming::default()),
        ),
        (
            "graphics/no-image-alternates-or-opi",
            four,
            a_page_drawing(
                &format!("{image} /OPI << >>"),
                b"\x00",
                Conforming::default(),
            ),
        ),
    ]
}

#[test]
fn what_a_file_states_for_a_printer_goes_at_a_named_loss_under_the_profiles_that_take_it() {
    for (row, target, source) in cases() {
        for (name, profile) in [
            ("state-every-loss", STATE_EVERY_LOSS),
            ("no-data-loss", NO_DATA_LOSS),
            ("as-shown", AS_SHOWN),
            ("at-least-a-scan", AT_LEAST_A_SCAN),
            ("keep-everything", KEEP_EVERYTHING),
            ("derive-attachments", DERIVE_ATTACHMENTS),
            ("factur-x", FACTUR_X),
        ] {
            let (report, output) = convert_with_plan(&source, &planned(profile, target));
            assert!(
                matches!(
                    decision(&report, row),
                    Decision::Authorised { losses, .. }
                        if losses == Losses::one(Loss::PostscriptForPrint)
                ),
                "{name}, {row} at {target}: {:?}",
                decision(&report, row)
            );
            let text = conversion(&report).render();
            assert!(
                text.contains("PostScript this file kept for a PostScript printer"),
                "{name}, {row} at {target}: the report names the loss: {text}"
            );
            let output = output.unwrap_or_else(|| panic!("{name}, {row} at {target}: {text}"));
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{name}, {row} at {target}"
            );
        }
    }
}

#[test]
fn the_profiles_that_promise_no_such_loss_refuse() {
    for (row, target, source) in cases() {
        for (name, profile) in [
            ("refuse-any-loss", REFUSE_ANY_LOSS),
            ("only-metadata-loss", ONLY_METADATA_LOSS),
        ] {
            let (report, output) = convert_with_plan(&source, &planned(profile, target));
            assert!(output.is_none(), "{name}, {row} at {target}");
            assert!(
                matches!(
                    decision(&report, row),
                    Decision::Unauthorised { losses, .. }
                        if losses == Losses::one(Loss::PostscriptForPrint)
                ),
                "{name}, {row} at {target}: {:?}",
                decision(&report, row)
            );
        }
    }
}
