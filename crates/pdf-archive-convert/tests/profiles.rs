//! The shipped profiles, held to the configuration format they are written in.
//!
//! `doc/profiles/*.toml` are `doc/rfc/0007` section 5a's profiles — a configuration is a list of
//! refusal sites with an answer beside each, and a profile is one this project ships. They were
//! written before the reader existed; this test is what keeps them from drifting from it again.
//! Every profile loads for every one of the six targets — `doc/rfc/0007` section 5a.2's property,
//! that a profile answers refusals and every answer leaves the file conforming, so no profile is
//! incoherent with any target — and a site or remedy a profile names wrongly fails the build here
//! rather than in an operator's pipeline.

use std::path::Path;

use pdf_archive::{Flavour, Level, Target};
use pdf_archive_convert::Configuration;

#[path = "profiles/shared.rs"]
mod shared;
use shared::{FAILS_AT_TWO_U, PROFILES, TARGETS, profile};

#[test]
fn every_shipped_profile_loads_for_every_target() {
    for name in PROFILES {
        let text = profile(name);
        for target in TARGETS {
            let config = Configuration::read(&text, target)
                .unwrap_or_else(|error| panic!("{name}.toml at {target}: {error}"));
            assert_eq!(
                config.name.as_deref(),
                Some(name),
                "{name}.toml states its own name so a profile copied between teams is identifiable"
            );
        }
    }
}

#[test]
fn refuse_any_loss_authorises_nothing() {
    // `doc/rfc/0007` section 5b.5's ninth finding: `refuse-any-loss` is today's behaviour stated
    // deliberately. It names no site, so it authorises no loss and departs from nothing — installing
    // it changes no pipeline, which is `doc/adr/0954`'s requirement.
    let text = profile("refuse-any-loss");
    let config = Configuration::read(&text, Target::Two(Level::B)).expect("it loads");
    assert_eq!(
        config.authorisations(Target::Two(Level::B)),
        pdf_archive_convert::Authorisations::default()
    );
    assert_eq!(config.departures, [] as [pdf_archive_convert::Departure; 0]);
}

#[test]
fn no_shipped_profile_authorises_removing_a_transfer_function() {
    // `doc/adr/1964`: a graphics state's `/TR` replaces the device's initial transfer (ISO 32000-2
    // §8.4.1's Table 52) on a printer as on a screen, so both yardsticks say printing and the
    // window carried it, and the one corpus witness turns to a negative without it. The loss is
    // the operator's to authorise, by name. Both parts state the requirement, so the answer is the
    // same at every target.
    let loss = pdf_archive_convert::Loss::TransferFunction;
    for name in PROFILES {
        for target in TARGETS {
            let config = Configuration::read(&profile(name), target).expect("it loads");
            assert!(
                !config.authorisations(target).grants(loss),
                "{name} at {target}"
            );
        }
    }
    let mut authorised = pdf_archive_convert::Authorisations::default();
    authorised.authorise(loss);
    assert!(
        authorised.grants(loss),
        "and an operator's --authorise reaches it"
    );
}

#[test]
fn every_profile_declaring_a_tool_carries_the_warning_the_owner_asked_for() {
    // **`doc/questions/A56`, as a property of the shipped files rather than as a habit.** Of the
    // options put, the owner chose *no offer in the first version, warn at the configuration
    // site* — so the sentence lives where an operator declares a program, and a profile that grew
    // a `[tool.…]` block without it would be one whose reader is never told. The other place the
    // warning is printed is `archive --remedy-sites`, for a site that takes one.
    for name in PROFILES {
        let text = profile(name);
        if !text.contains("[tool.") {
            continue;
        }
        assert!(
            text.contains(pdf_archive_convert::UNTRUSTED_INPUT_WARNING),
            "{name}.toml declares a tool and does not say: {}",
            pdf_archive_convert::UNTRUSTED_INPUT_WARNING
        );
    }
}

#[test]
fn the_derive_profile_names_a_site_and_a_tool_together() {
    // `doc/questions/A55`'s guardrail, read off a file an operator would install: a `derive` row
    // that named only the site would not load at all — `ConfigError::DeriveWithoutTool` — so the
    // shipped example cannot drift into being one.
    let text = profile("derive-attachments");
    let target = Target::Four(Flavour::Plain);
    let config = Configuration::read(&text, target).expect("it loads");
    let derivations = config.derivations(target);
    assert_eq!(
        derivations.len(),
        1,
        "one of the two spellings binds part 4"
    );
    assert_eq!(derivations[0].tool.name, "to-pdf");
    assert_eq!(derivations[0].tool.expects, "application/pdf");
    // And the `supply` it ships is built too, so the file promises nothing it cannot keep.
    assert_eq!(config.supplies(Target::Four(Flavour::F)).len(), 1);
}

#[test]
fn keep_everything_offers_an_attachment_only_where_the_target_holds_one() {
    // ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 admit an embedded file only where it is
    // itself PDF/A, and Annexes A and B of ISO 19005-4 lift that for 4f and 4e. So at the four
    // other targets this profile's order — keep it, else stop — has nothing to keep these in, and
    // the rows say `stop` rather than naming an attachment nothing can carry out.
    const ATTACH_ONLY: [&str; 6] = [
        "annotations/appearance-dictionary-holds-only-normal",
        "forms/no-action-on-widget-or-field",
        "forms/no-xfa-key",
        "graphics/no-transfer-function-in-a-graphics-state",
        "graphics/second-transfer-function-is-default",
        "graphics/halftone-transfer-function-only-where-required",
    ];
    let text = profile("keep-everything");
    for target in [
        Target::Two(Level::B),
        Target::Two(Level::U),
        Target::Two(Level::A),
        Target::Four(Flavour::Plain),
    ] {
        let config = Configuration::read(&text, target).expect("it loads");
        let unbuilt = config.unbuilt(target);
        for site in ATTACH_ONLY {
            assert!(
                !unbuilt.iter().any(|row| row.site == site),
                "{site} at {target} names an attachment the target cannot hold"
            );
        }
    }
    // At 4f the row asks for the attachment and the comparison, and both are carried out.
    let four_f = Target::Four(Flavour::F);
    let config = Configuration::read(&text, four_f).expect("it loads");
    let site = "graphics/no-transfer-function-in-a-graphics-state";
    assert!(!config.unbuilt(four_f).iter().any(|row| row.site == site));
    assert!(
        config
            .preservations(four_f)
            .iter()
            .any(|row| row.site == site && row.transfer_evidence.is_some()),
        "the 4f row still asks for the comparison"
    );
}

#[test]
fn keep_everything_stops_on_the_rollover_and_down_appearances_at_every_target() {
    // The owner's A2608: `stop` at 4f and 4e as at the other four targets, and nothing built for
    // an attachment. A `stop` row is neither a preservation nor an unbuilt intent.
    let site = "annotations/appearance-dictionary-holds-only-normal";
    let text = profile("keep-everything");
    for target in [
        Target::Two(Level::B),
        Target::Two(Level::U),
        Target::Two(Level::A),
        Target::Four(Flavour::Plain),
        Target::Four(Flavour::F),
        Target::Four(Flavour::E),
    ] {
        let config = Configuration::read(&text, target).expect("it loads");
        assert!(
            !config.unbuilt(target).iter().any(|row| row.site == site),
            "{site} at {target} names no remedy left unbuilt"
        );
        assert!(
            !config
                .preservations(target)
                .iter()
                .any(|preservation| preservation.site == site),
            "{site} at {target} preserves nothing"
        );
    }
}

#[test]
fn the_profiles_xfdf_answer_at_four_f_is_carried_out() {
    // ISO 19005-4 section 6.4.1's route, as three shipped profiles ask for it at 4f (ADR 9407):
    // the row is built, and it keeps a file rather than a page.
    let site = "forms/no-action-on-widget-or-field";
    let target = Target::Four(Flavour::F);
    for name in ["keep-everything", "no-data-loss", "state-every-loss"] {
        let config = Configuration::read(&profile(name), target).expect("it loads");
        assert!(
            !config.unbuilt(target).iter().any(|row| row.site == site),
            "{name}: the XFDF preserve is built"
        );
        let preservation = config
            .preservations(target)
            .into_iter()
            .find(|preservation| preservation.site == site)
            .unwrap_or_else(|| panic!("{name}: the row is a preservation"));
        assert!(
            preservation.by_attachment && !preservation.by_page,
            "{name}: kept as a file"
        );
    }
}

#[test]
fn a_discarded_signature_row_authorises_the_signature_loss_at_every_target() {
    // `doc/adr/2542`: the conversion asks about a signature at every target, and ISO 19005-4 has
    // no requirement a part 4 profile could answer it at; the loss (the output carries no
    // signature) is one loss at both parts, so the 2b row's `discard` answers it wherever it is
    // asked — and a target-qualified `stop` at the same row is how a profile keeps it at part 4.
    // A `preserve` there takes the same loss and keeps what each signature stated where its
    // `record` names (ADR 9134), so the three profiles stating one authorise it too.
    let loss = pdf_archive_convert::Loss::SignatureAssertion;
    for name in [
        "at-least-a-scan",
        "as-shown",
        "keep-everything",
        "no-data-loss",
        "state-every-loss",
    ] {
        for target in TARGETS {
            let config = Configuration::read(&profile(name), target).expect("it loads");
            assert!(
                config.authorisations(target).grants(loss),
                "{name} at {target}"
            );
        }
    }
    for target in TARGETS {
        let config = Configuration::read(&profile("refuse-any-loss"), target).expect("it loads");
        assert!(
            !config.authorisations(target).grants(loss),
            "refuse-any-loss at {target}"
        );
    }
    let kept_at_four = format!(
        "{}\n[site.\"file-structure/document-signature-states-no-digest\".target.\"4\"]\nremedy = \
         \"stop\"\n",
        profile("at-least-a-scan")
    );
    let four = Target::Four(Flavour::Plain);
    let config = Configuration::read(&kept_at_four, four).expect("it loads");
    assert!(!config.authorisations(four).grants(loss));
    let two = Target::Two(Level::B);
    let config = Configuration::read(&kept_at_four, two).expect("it loads");
    assert!(
        config.authorisations(two).grants(loss),
        "the qualifier decides part 4 alone"
    );
}

/// `doc/rfc/0014` section 6: a window offers the operator's own profiles from a directory the
/// host names, each held to the check a shipped one is held to — every target — and a file that
/// fails it, names a shipped profile or repeats an earlier file's name is not offered, with why.
#[test]
fn an_operators_directory_offers_the_files_that_read_at_every_target_and_names_the_rest() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("operators-profiles");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let write = |name: &str, text: &str| {
        std::fs::write(directory.join(name), text).expect("written");
    };
    write(
        "a-mine.toml",
        "[profile]\nname = \"mine\"\nsentence = \"as shown, from my own file\"\nbase = \"as-shown\"\n",
    );
    write("b-fails.toml", FAILS_AT_TWO_U);
    write(
        "c-shipped.toml",
        "[profile]\nname = \"as-shown\"\nbase = \"as-shown\"\n",
    );
    write("d-again.toml", "[profile]\nname = \"mine\"\n");
    write("e-nameless.toml", "[profile]\nsentence = \"no name\"\n");
    write("f-not-a-profile.txt", "ignored: not a .toml file");
    write(
        "g-long.toml",
        &" ".repeat(
            usize::try_from(pdf_archive_convert::profiles::MOST_OPERATOR_PROFILE_BYTES + 1)
                .expect("fits"),
        ),
    );
    let (offered, refused) = pdf_archive_convert::profiles::operators_profiles(&directory);
    assert_eq!(
        offered
            .iter()
            .map(|profile| profile.name.as_str())
            .collect::<Vec<_>>(),
        ["mine"]
    );
    assert_eq!(
        offered[0].sentence.as_deref(),
        Some("as shown, from my own file")
    );
    let why = |file: &str| {
        refused
            .iter()
            .find(|refused| refused.path.ends_with(file))
            .map_or_else(
                || panic!("{file} is named: {refused:?}"),
                |refused| refused.why.clone(),
            )
    };
    assert!(why("b-fails.toml").contains("does not read at PDF/A-2u"));
    assert!(why("c-shipped.toml").contains("shipped profile's name"));
    assert!(why("d-again.toml").contains("an earlier file"));
    assert!(why("e-nameless.toml").contains("states no [profile] name"));
    assert!(why("g-long.toml").contains("MOST_OPERATOR_PROFILE_BYTES"));
    assert_eq!(
        refused.len(),
        5,
        "the .txt file is not a profile: {refused:?}"
    );
}

#[test]
fn state_every_loss_photographs_a_page_of_a_layered_document_where_as_if_printed_does() {
    // `doc/questions/A717` names both profiles: a page no font route carries is photographed in
    // the configuration this viewer shows, under `optional-content-of-photographed-pages`, at 2b
    // and part 4 (`doc/adr/2576`). The font site's `discard` carries the loss in both; in
    // `state-every-loss` it is reached through `try = ["append-statement", "discard"]`, whose
    // first step is admitted at this site and states each photographed page (`doc/adr/2600`).
    let losses = [
        pdf_archive_convert::Loss::PageAsImage,
        pdf_archive_convert::Loss::OptionalContentOfPhotographedPages,
    ];
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for name in ["at-least-a-scan", "state-every-loss"] {
            let config = Configuration::read(&profile(name), target).expect("it loads");
            for loss in losses {
                assert!(
                    config.authorisations(target).grants(loss),
                    "{name} at {target}: {loss:?}"
                );
            }
        }
        let config = Configuration::read(&profile("state-every-loss"), target).expect("it loads");
        let passed_over: Vec<_> = config
            .skipped()
            .into_iter()
            .filter(|skipped| skipped.site == "fonts/font-programs-embedded")
            .collect();
        assert!(passed_over.is_empty(), "at {target}: {passed_over:?}");
    }
    for name in ["no-data-loss", "refuse-any-loss"] {
        let target = Target::Two(Level::B);
        let config = Configuration::read(&profile(name), target).expect("it loads");
        assert!(
            !config
                .authorisations(target)
                .grants(pdf_archive_convert::Loss::OptionalContentOfPhotographedPages),
            "{name} keeps the refusal"
        );
    }
}

#[test]
fn state_every_loss_says_why_it_stops_at_a_cmap_chain() {
    // The profile's sentence is to keep what can be kept and state every loss; a row of it that
    // stops says why, beside the row (review 2388 finding Y07, ADR 9513).
    let text = profile("state-every-loss");
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|line| *line == "[site.\"fonts/cmap-uses-only-predefined-cmaps\"]")
        .expect("the profile answers the chain row");
    assert_eq!(lines.get(at + 1).copied(), Some("remedy = \"stop\""));
    let reason: Vec<&str> = lines
        .get(..at)
        .unwrap_or_default()
        .iter()
        .rev()
        .take_while(|line| line.starts_with('#'))
        .copied()
        .collect();
    let reason = reason.join(" ");
    assert!(
        reason.contains("ADR 1286") && reason.contains("fence") && reason.contains("ADR 9513"),
        "the stop states its reason above the row: {reason:?}"
    );
}

/// Every answer `at-least-a-scan` and `as-shown` give differently, each with its reason
/// (`doc/adr/9851`): the table's header, the key, what each states, and why.
///
/// The two keep what the window showed, and the second takes no answer that shows something else, so
/// the owner's words for the distance between them are that it is very little. An absent key is `-`.
const DIFFERENCES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "site.\"annotations/appearance-dictionary-present\"",
        "remedy",
        "discard",
        "-",
        STAND_IN,
    ),
    (
        "site.\"annotations/appearance-dictionary-present-from-base-standard\"",
        "remedy",
        "discard",
        "-",
        STAND_IN,
    ),
    (
        "site.\"annotations/file-attachment-only-in-embedded-file-files\"",
        "on-failure",
        "discard",
        "stop",
        UNCARRIED_MARKS,
    ),
    (
        "site.\"annotations/subtype-defined-in-iso-32000-1\"",
        "on-failure",
        "discard",
        "stop",
        UNCARRIED_MARKS,
    ),
    (
        "site.\"annotations/subtype-defined-in-iso-32000-2\"",
        "on-failure",
        "discard",
        "stop",
        UNCARRIED_MARKS,
    ),
    (
        "site.\"annotations/three-dimensional-only-in-engineering-files\"",
        "on-failure",
        "discard",
        "stop",
        UNCARRIED_MARKS,
    ),
    (
        "site.\"annotations/printable-and-visible\"",
        "remedy",
        "discard",
        "stop",
        "flags no shape names, on an annotation the window may have drawn: removed by name for the \
         lowest bar, refused where what the window showed is the promise",
    ),
    (
        "site.\"fonts/font-programs-embedded\"",
        "remedy",
        "discard",
        "stop",
        FACES,
    ),
    (
        "site.\"fonts/font-programs-embedded\"",
        "glyphs-from-to-unicode",
        "-",
        "discard",
        FACES,
    ),
    (
        "site.\"fonts/font-programs-embedded\"",
        "text-as-image",
        "-",
        "discard",
        FACES,
    ),
    (
        "site.\"fonts/font-programs-embedded\"",
        "unreadable-program",
        "-",
        "discard",
        FACES,
    ),
    (
        "site.\"graphics/device-gray-needs-a-default-or-a-current-output-intent\"",
        "remedy",
        "discard",
        "-",
        GREY,
    ),
    (
        "site.\"graphics/device-gray-needs-a-default-or-an-output-intent\"",
        "remedy",
        "discard",
        "-",
        GREY,
    ),
    (
        "site.\"graphics/separations-of-one-name-agree\"",
        "remedy",
        "supply",
        "stop",
        ONE_INK,
    ),
    (
        "site.\"graphics/separations-of-one-name-agree\"",
        "winner",
        "first",
        "-",
        ONE_INK,
    ),
];

/// Why `as-shown` does not take the loss `stand-in-face`.
const STAND_IN: &str = "the drawing written for a font the form does not define is made in this \
     viewer's stand-in, and some outputs carrying it did not pass the font rows (ADR 2858)";

/// Why an annotation whose marks no page can carry stops `as-shown`.
const UNCARRIED_MARKS: &str = "an annotation whose marks no page can carry goes with marks the \
     window drew (ADR 8942)";

/// Why `as-shown` answers the font row key by key.
const FACES: &str = "the site-wide answer embeds a machine's face or a stretched one, which may draw \
     another shape than the window did; the keys as-shown names draw the window's own (ADR 2162)";

/// Why `as-shown` does not take the loss `grey-as-the-press-black`.
const GREY: &str = "a grey composited in four components moves to the press's black ink, a colour the \
     window did not show (ADR 4146, ADR 9846)";

/// Why `as-shown` does not settle one ink's two definitions.
const ONE_INK: &str = "settling on one definition repaints the marks of the other in a colour the \
     window did not show (ADR 9555)";

/// Every `key = value` of a profile file under its table's header, comments and the two keys that
/// say who the profile is left out.
///
/// Read from the text rather than from a [`Configuration`], so that a key of any kind is compared,
/// one the reader gains later included. The shipped profiles state each value on one line.
fn stated_answers(text: &str) -> std::collections::BTreeMap<(String, String), String> {
    let mut answers = std::collections::BTreeMap::new();
    let mut table = String::new();
    for line in text.lines() {
        let mut quoted = false;
        let end = line
            .char_indices()
            .find(|&(_, character)| {
                quoted ^= character == '"';
                character == '#' && !quoted
            })
            .map_or(line.len(), |(at, _)| at);
        let line = line[..end].trim();
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            header.clone_into(&mut table);
        } else if let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            if table != "profile" || !["name", "sentence"].contains(&key) {
                answers.insert((table.clone(), key.to_owned()), value.to_owned());
            }
        }
    }
    answers
}

#[test]
fn every_difference_between_the_two_profiles_for_the_screen_is_listed_with_its_reason() {
    let scan = stated_answers(&profile("at-least-a-scan"));
    let shown = stated_answers(&profile("as-shown"));
    assert!(scan.len() > 50 && shown.len() > 50, "both files were read");
    let answer = |answers: &std::collections::BTreeMap<(String, String), String>,
                  at: &(String, String)| {
        answers.get(at).cloned().unwrap_or_else(|| "-".to_owned())
    };
    let keys: std::collections::BTreeSet<_> = scan.keys().chain(shown.keys()).collect();
    let found: std::collections::BTreeSet<[String; 4]> = keys
        .into_iter()
        .map(|at| {
            [
                at.0.clone(),
                at.1.clone(),
                answer(&scan, at),
                answer(&shown, at),
            ]
        })
        .filter(|[_, _, scan, shown]| scan != shown)
        .collect();
    let listed: std::collections::BTreeSet<[String; 4]> = DIFFERENCES
        .iter()
        .map(|&(table, key, scan, shown, _)| [table, key, scan, shown].map(str::to_owned))
        .collect();
    let unlisted: Vec<_> = found.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && gone.is_empty(),
        "at-least-a-scan and as-shown differ without a reason at {unlisted:#?}, and no longer \
         differ at {gone:#?}: list the first in DIFFERENCES with why, and delete the second"
    );
    assert!(DIFFERENCES.iter().all(|(.., reason)| !reason.is_empty()));
}
