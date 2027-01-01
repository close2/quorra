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
    // and part 4 (`doc/adr/2576`). Both profiles name `picture:page` last at the font site; in
    // `state-every-loss` the first step is `append-statement`, which is admitted at this site and
    // states each page kept as its picture (`doc/adr/2600`).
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

/// Every table of a profile file with the lines that explain it: its header's site, the comment
/// block above it, and the lines below it down to the next blank one.
fn explained(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut tables = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(site) = line
            .strip_prefix("[site.\"")
            .and_then(|rest| rest.split('"').next())
        else {
            continue;
        };
        let above = lines[..at]
            .iter()
            .rev()
            .take_while(|line| line.starts_with('#'))
            .count();
        let below = lines[at..]
            .iter()
            .take_while(|line| !line.is_empty())
            .count();
        tables.push((
            site.to_owned(),
            lines[at.saturating_sub(above)..at.saturating_add(below)].join("\n"),
        ));
    }
    tables
}

/// Whether a paragraph stands between the table before `site`'s and its own, though a blank line
/// parts it from the table: the head of a run of tables.
fn under_a_paragraph(text: &str, site: &str) -> bool {
    let header = format!("[site.\"{site}\"]");
    let before = text.split(&header).next().unwrap_or_default();
    let since_the_last = before.rsplit("\n[").next().unwrap_or_default();
    since_the_last
        .lines()
        .any(|line| line.starts_with("# ") && !line.starts_with("# ---"))
}

/// `text` with its comment lines joined, so that a sentence is found wherever it is broken.
fn joined(text: &str) -> String {
    text.replace("\n# ", " ").replace('\n', " ")
}

#[test]
fn the_profiles_say_which_level_keeps_the_refusal_of_marks_outside_the_structure() {
    // `tagged::marks_may_stand_outside`: Level U asks nothing of the structure (A1023), Level A does.
    for name in PROFILES {
        let text = joined(&profile(name));
        assert!(
            !text.contains("Level A and Level U keep the refusal"),
            "{name}"
        );
    }
    for name in ["as-shown", "at-least-a-scan", "state-every-loss"] {
        let text = joined(&profile(name));
        assert!(text.contains("Level A alone keeps the refusal"), "{name}");
    }
}

#[test]
fn the_profiles_say_every_page_an_object_is_on_becomes_a_picture_and_is_listed() {
    let lowest = joined(&profile("at-least-a-scan"));
    assert!(lowest.contains("in an object more pages use makes every one of them a picture"));
    assert!(!lowest.contains("no other page needs"));
    let stated = joined(&profile("state-every-loss"));
    assert!(stated.contains("lists the pages kept as pictures, whichever site took them"));
}

/// `doc/pdfa-remedies.md` prints each profile's answer beside each row; one that ends in the picture
/// is printed as the profile states it.
#[test]
fn the_table_of_remedies_names_the_picture_where_a_profile_answers_with_it() {
    let table = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdfa-remedies.md"),
    )
    .expect("the table is in the tree");
    let mut family = String::new();
    let mut held = 0_usize;
    let answers: std::collections::BTreeMap<String, String> =
        explained(&profile("at-least-a-scan"))
            .into_iter()
            .filter_map(|(site, block)| {
                let steps = block
                    .lines()
                    .find_map(|line| line.strip_prefix("try = ["))?;
                let steps = steps
                    .split(']')
                    .next()?
                    .replace('"', "")
                    .replace(", ", " \u{2192} ");
                steps.contains("picture:page").then_some((site, steps))
            })
            .collect();
    for line in table.lines() {
        if let Some(named) = line.strip_prefix("### ") {
            named
                .split(' ')
                .next()
                .unwrap_or_default()
                .clone_into(&mut family);
        }
        let Some(row) = line
            .strip_prefix("| `")
            .and_then(|rest| rest.split('`').next())
        else {
            continue;
        };
        if let Some(steps) = answers.get(&format!("{family}/{row}")) {
            held += 1;
            assert!(
                line.contains(&format!("P {steps}")),
                "{family}/{row}: P {steps}"
            );
        }
    }
    assert!(held > 0, "the table and the profile share rows");
}

/// `preserve` under `placement = "append"` is `preserve:append` (RFC 0014), so the picture may
/// follow either at the rows of a forbidden annotation (ADR 9871).
#[test]
fn a_placement_beside_the_list_is_the_placement_of_its_step() {
    let read = |steps: &str, placement: &str| {
        let text = format!(
            "[profile]\nname = \"x\"\n[site.\"annotations/subtype-defined-in-iso-32000-1\"]\n\
             try = [\"{steps}\", \"picture:page\", \"discard\"]\n{placement}\n"
        );
        Configuration::read(&text, Target::Two(Level::B))
            .map(|config| {
                (
                    format!("{:?}", config.authorisations(Target::Two(Level::B))),
                    format!("{:?}", config.stopped(Target::Two(Level::B))),
                )
            })
            .map_err(|error| error.to_string())
    };
    let named = read("preserve:append", "");
    assert!(named.is_ok(), "{named:?}");
    assert_eq!(read("preserve", "placement = \"append\""), named);
    assert!(read("preserve", "placement = \"attach\"").is_err());
}

/// The four rows that take an annotation ISO 19005 does not admit off its page.
const MARK_SITES: [&str; 4] = [
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
    "annotations/three-dimensional-only-in-engineering-files",
    "annotations/file-attachment-only-in-embedded-file-files",
];

#[test]
fn every_site_that_names_the_picture_says_what_it_answers_and_names_it_last() {
    // The owner's words of 2026-12-22: every problem, mitigation and choice is documented where an
    // operator reads it. The picture's own losses are said once, at the head of the file, and a
    // table written under one shared paragraph is explained by the first table of the run.
    // At the four rows of a forbidden annotation, whose outcome is one per annotation, the step after
    // it takes the marks no picture holds (ADR 9871).
    let last_steps = [", \"discard\"", ", \"append-statement\""];
    let mut naming = std::collections::BTreeSet::new();
    for name in PROFILES {
        let text = profile(name);
        let mut explained_run = false;
        let mut answered_before = None;
        let tables = explained(&text);
        for (site, block) in &tables {
            let answer = block.lines().find(|line| line.starts_with("try = "));
            // What one target is answered instead belongs to its site's table: it is explained by it
            // and ends no run. A run ends at a table with another answer, which the paragraph at its
            // head says nothing of.
            if !block.contains("\".target.\"") {
                let commented = block.contains("# ") || under_a_paragraph(&text, site);
                explained_run = commented || (explained_run && answer == answered_before);
                answered_before = answer.filter(|_| explained_run);
            }
            let Some(steps) = answer else {
                continue;
            };
            if !steps.contains("\"picture:page\"") {
                continue;
            }
            naming.insert(name);
            assert!(
                steps
                    .split(']')
                    .next()
                    .map(|list| last_steps
                        .iter()
                        .find_map(|last| list.strip_suffix(last))
                        .filter(|_| MARK_SITES.contains(&site.as_str()))
                        .unwrap_or(list))
                    .is_some_and(|list| list.ends_with("\"picture:page\"")),
                "{name}.toml, {site}: {steps}"
            );
            assert!(explained_run, "{name}.toml, {site}: no comment explains it");
        }
        if naming.contains(name) {
            for said in [
                "the last resort",
                "invisible",
                "Unicode value",
                "picture-incomplete",
                "512 MiB",
                "text-as-image",
                "page-as-image",
                "every target but 2a",
            ] {
                assert!(text.contains(said), "{name}.toml does not say {said:?}");
            }
        }
    }
    assert_eq!(
        naming.into_iter().collect::<Vec<_>>(),
        ["as-shown", "at-least-a-scan", "state-every-loss"],
        "the profiles that take the last resort"
    );
}

#[test]
fn no_shipped_profile_accepts_at_one_site_what_another_site_takes() {
    // ADR 9869: an answer holds at the site it is written at. A shipped profile whose loss is
    // admitted only elsewhere would refuse a document by an oversight, so each names its own.
    for name in PROFILES {
        for target in TARGETS {
            let config = Configuration::read(&profile(name), target).expect("it loads");
            let elsewhere: Vec<_> = config
                .admitted_only_elsewhere(target)
                .into_iter()
                .filter(|told| !told.stops)
                .collect();
            assert!(elsewhere.is_empty(), "{name} at {target}: {elsewhere:#?}");
        }
    }
}

/// Every answer `at-least-a-scan` and `as-shown` give differently, each with its reason
/// (`doc/adr/9851`): the table's header, the key, what each states, and why.
///
/// The two keep what the window showed, and the second takes no answer that shows something else, so
/// the owner's words for the distance between them are that it is very little. An absent key is `-`.
const DIFFERENCES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "profile",
        "document-as-images",
        "discard",
        "-",
        "a link followed, a field filled and an outline opened are on the screen and not on paper, so \
         as-shown refuses the document that at-least-a-scan writes as one picture a page (ADR 11577)",
    ),
    (
        "site.\"forms/no-xfa-key\"",
        "dynamic",
        "preserve",
        "stop",
        "a form whose pages are laid out as it opens was never shown by the window, so as-shown has nothing of it to \
         archive, and at-least-a-scan keeps what people wrote into it (ADR 11619)",
    ),
    (
        "site.\"annotations/file-attachment-only-in-embedded-file-files\".target.\"2a\"",
        "try",
        "-",
        "preserve:append",
        MARK_AT_A,
    ),
    (
        "site.\"annotations/file-attachment-only-in-embedded-file-files\".target.\"2a\"",
        "keep-attachment",
        "-",
        "true",
        MARK_AT_A,
    ),
    (
        "site.\"annotations/subtype-defined-in-iso-32000-1\".target.\"2a\"",
        "try",
        "-",
        "preserve:append",
        MARK_AT_A,
    ),
    (
        "site.\"annotations/subtype-defined-in-iso-32000-2\".target.\"2a\"",
        "try",
        "-",
        "preserve:append",
        MARK_AT_A,
    ),
    (
        "site.\"annotations/three-dimensional-only-in-engineering-files\".target.\"2a\"",
        "try",
        "-",
        "preserve:append",
        MARK_AT_A,
    ),
    (
        "site.\"annotations/appearance-dictionary-present\"",
        "remedy",
        "discard",
        "-",
        STAND_IN,
    ),
    (
        "site.\"annotations/appearance-dictionary-present\"",
        "try",
        "-",
        "discard:field-appearances, discard:undrawn-annotation",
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
        "site.\"annotations/appearance-dictionary-present-from-base-standard\"",
        "try",
        "-",
        "discard:field-appearances, discard:undrawn-annotation",
        STAND_IN,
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
        "-",
        FACES,
    ),
    (
        "site.\"fonts/font-programs-embedded\"",
        "try",
        "-",
        "discard:text-as-image, discard:glyphs-from-to-unicode, discard:unreadable-program, \
         discard:layout-from-this-viewer, discard:refused-map-as-drawn, discard:stand-in-outlines, \
         discard:counted-character, discard:unknown-character",
        FACES,
    ),
    (
        "site.\"fonts/descendant-fonts-holds-one-cidfont\"",
        "remedy",
        "discard",
        "-",
        FACES,
    ),
    (
        "site.\"fonts/descendant-fonts-holds-one-cidfont\"",
        "try",
        "-",
        "discard:glyphs-from-to-unicode, discard:unreadable-program, \
         discard:layout-from-this-viewer, discard:refused-map-as-drawn",
        FACES,
    ),
    (
        "site.\"graphics/no-transfer-function-in-a-graphics-state\"",
        "remedy",
        "-",
        "stop",
        PICTURES,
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
];

/// Why `as-shown` keeps the refusal of a mark no step keeps at 2a (ADR 9871).
const MARK_AT_A: &str = "a tagged document at 2a can keep a forbidden annotation's marks neither \
     outside its structure tree (A1011) nor in a picture without text; as-shown promises what the \
     window showed and refuses, at-least-a-scan converts and names the annotation";

/// Why `as-shown` does not take the loss `stand-in-face`.
const STAND_IN: &str = "the drawing written for a font the form does not define is made in this \
     viewer's stand-in, and some outputs carrying it did not pass the font rows (ADR 2858)";

/// Why `as-shown` answers the font row key by key.
const FACES: &str = "the site-wide answer embeds a machine's face or a stretched one, which may draw \
     another shape than the window did; the losses as-shown names draw the window's own (ADR 2162)";

/// Why `as-shown` answers no site with `picture:page`, and so stops at a transfer function. Every
/// table of `at-least-a-scan` whose list ends in that step differs by it, for this one reason, so
/// [`stated_answers`] reads the list without it.
const PICTURES: &str = "a page kept as a picture loses the text a reader could select in the \
     window, which as-shown keeps or refuses over (ADR 2394, ADR 9870)";

/// Why `as-shown` does not take the loss `grey-as-the-press-black`.
const GREY: &str = "a grey composited in four components moves to the press's black ink, a colour the \
     window did not show (ADR 4146, ADR 9846)";

/// Every `key = value` of a profile file under its table's header, comments and the two keys that
/// say who the profile is left out.
///
/// A `try` list is read without its `picture:page` step ([`PICTURES`]).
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
            let (mut key, value) = (key.trim(), value.trim().trim_matches('"'));
            let mut value = value.to_owned();
            if key == "try" {
                let steps: Vec<&str> = value
                    .trim_matches(['[', ']'])
                    .split(',')
                    .map(|step| step.trim().trim_matches('"'))
                    .filter(|step| *step != "picture:page")
                    .collect();
                // One step alone is what `remedy` states, and no step at all is a table that names
                // the picture and nothing else.
                match steps.as_slice() {
                    [] => continue,
                    [only] if !only.contains(':') => {
                        key = "remedy";
                        let only = (*only).to_owned();
                        value = only;
                    }
                    steps => value = steps.join(", "),
                }
            }
            if table != "profile" || !["name", "sentence"].contains(&key) {
                answers.insert((table.clone(), key.to_owned()), value);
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

#[test]
fn no_shipped_profile_says_a_page_is_not_composed_where_one_is() {
    // Every loss a site's `append-statement` names is on the appended page where this document's
    // decision took it (ADR 6973), so a comment saying otherwise tells an operator wrong.
    for name in PROFILES {
        let words = profile(name)
            .replace("\n#", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(!words.contains("composes no page at this site"), "{name}");
    }
}
