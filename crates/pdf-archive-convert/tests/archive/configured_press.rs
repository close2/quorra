//! The operator's CMYK press, named once in a configuration's `[profile] press` and used by every
//! conversion that reads it (`doc/questions/A784`, `doc/adr/2704`, `doc/adr/2705`).
//!
//! The expected values come from the rules those records state, not from any renderer: the press
//! stands in for the CMYK profile this program ships and for nothing else, so it is written only
//! where `press-assumed` is taken (ADRs 2518, 2701); `--output-intent-profile` outranks it as it
//! outranks the shipped press (ADR 2130); and it is held to what ISO 19005-2 and ISO 19005-4
//! section 6.2.3 ask of a destination profile and section 6.2.4.2 asks of an `ICCBased` stream's
//! profile, narrowed to an output profile over CMYK. The press the tests configure is the profile
//! of this renderer's assumed inks, the one licence-clean CMYK profile the tree holds besides the
//! shipped one, so the two can be told apart byte for byte.

use super::*;
use pdf_archive_convert::Configuration;

#[path = "configured_press/shared.rs"]
mod shared;
use shared::{INKS, SRGB, cmyk_without_an_intent, destination_profile};

/// The row part 4 fails for a `DeviceCMYK` use beside the file's own RGB intent.
const PART_FOUR_ROW: &str =
    "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// What a configuration based on `at-least-a-scan` that names `inks.icc` says.
const BASED_ON_A_SHIPPED_PROFILE: &str =
    "[profile]\nbase = \"at-least-a-scan\"\npress = \"inks.icc\"\n";

/// The loss the configured press stands behind, and nothing else.
fn press_assumed() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PressAssumed);
    authorised
}

/// A part 4 file with its own RGB intent that paints one black in `DeviceCMYK`.
fn cmyk_beside_an_rgb_intent() -> Vec<u8> {
    with_its_own_rgb_intent(Conforming::default(), "", "0 0 0 1 k 0 0 10 10 re f")
}

/// Converts `source` to `target` with `authorised`, the flag's profile and the configured press.
fn converted(
    source: &[u8],
    target: Target,
    authorised: Authorisations,
    profile: Option<&[u8]>,
    press: Option<&[u8]>,
) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let mut plan = plan_from("", target);
    plan.authorised = authorised;
    plan.profile = profile.map(std::sync::Arc::from);
    plan.press = press.map(std::sync::Arc::from);
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    (report, sinks.into_outputs().pop().map(|(_, bytes)| bytes))
}

#[test]
fn as_if_printed_states_the_configured_press_as_the_intent_and_the_shipped_one_without_it() {
    let target = Target::Two(Level::B);
    let row = "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent";
    // Without the setting: the shipped press, as ADR 2701 has it.
    let (report, output) = converted(
        &cmyk_without_an_intent(),
        target,
        press_assumed(),
        None,
        None,
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(destination_profile(&output), PRESS);
    let named = conversion(&report).profile.as_ref().expect("a profile");
    assert_eq!(named.source, pdf_archive_convert::ProfileSource::Shipped);
    // With it: the operator's press, byte for byte, named as theirs with its own copyright.
    let (report, output) = converted(
        &cmyk_without_an_intent(),
        target,
        press_assumed(),
        None,
        Some(INKS),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(destination_profile(&output), INKS);
    let named = conversion(&report).profile.as_ref().expect("a profile");
    assert_eq!(named.source, pdf_archive_convert::ProfileSource::Configured);
    assert_eq!(named.describes.as_deref(), Some(ASSUMED_INKS_PROFILE));
    let text = conversion(&report).render();
    assert!(
        text.contains("the press your configuration names") && text.contains("copyright tag"),
        "{text}"
    );
    assert!(
        conversion(&report)
            .to_json()
            .render()
            .contains("\"configured\""),
        "the report's machine-readable form names the source"
    );
    let Decision::Stated { reinterprets, .. } = decision(&report, row) else {
        panic!("the intent, stated: {:?}", decision(&report, row));
    };
    assert!(
        reinterprets.contains("your configuration names") && !reinterprets.contains("ships"),
        "{reinterprets}"
    );
}

#[test]
fn as_if_printed_writes_the_configured_press_as_part_fours_default_cmyk_and_names_it() {
    let target = Target::Four(Flavour::Plain);
    let (report, output) = converted(
        &cmyk_beside_an_rgb_intent(),
        target,
        press_assumed(),
        None,
        Some(INKS),
    );
    let Decision::Authorised { losses, rewrite } = decision(&report, PART_FOUR_ROW) else {
        panic!(
            "the loss, authorised: {:?}",
            decision(&report, PART_FOUR_ROW)
        );
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert!(losses.iter().eq([Loss::PressAssumed]));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
    let space = default_cmyk(&document);
    let stream = document.resolve(space.get(1).expect("a profile stream"));
    let stream = stream.as_stream().expect("a stream");
    assert_eq!(document.decoded_stream_data(stream).as_deref(), Some(INKS));
    let named = conversion(&report)
        .press_assumed
        .as_ref()
        .expect("the report names the press");
    assert_eq!(named.source, pdf_archive_convert::ProfileSource::Configured);
    assert!(named.copyright.is_some(), "its own cprt is carried");
    let text = conversion(&report).render();
    assert!(
        text.contains("the press your configuration names") && text.contains("its copyright tag"),
        "{text}"
    );
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("names in their configuration") && packet.contains("press-assumed"),
        "{packet}"
    );
    assert!(!packet.contains("GRACoL"), "{packet}");
}

#[test]
fn the_flag_outranks_a_configured_press_on_both_routes() {
    let (report, output) = converted(
        &cmyk_without_an_intent(),
        Target::Two(Level::B),
        press_assumed(),
        Some(PRESS),
        Some(INKS),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(destination_profile(&output), PRESS);
    let named = conversion(&report).profile.as_ref().expect("a profile");
    assert_eq!(named.source, pdf_archive_convert::ProfileSource::Supplied);

    let (report, _) = converted(
        &cmyk_beside_an_rgb_intent(),
        Target::Four(Flavour::Plain),
        press_assumed(),
        Some(PRESS),
        Some(INKS),
    );
    let Decision::Stated { reinterprets, .. } = decision(&report, PART_FOUR_ROW) else {
        panic!(
            "the operator's statement: {:?}",
            decision(&report, PART_FOUR_ROW)
        );
    };
    assert!(reinterprets.contains("you supplied"), "{reinterprets}");
    assert!(conversion(&report).press_assumed.is_none());
}

#[test]
fn a_configured_press_does_not_replace_the_assumed_inks() {
    // A profile that takes no assumed press states the inks this renderer drew the source through
    // (ADR 2701), whatever press is configured: the press stands in for the shipped one only.
    let (report, output) = converted(
        &cmyk_without_an_intent(),
        Target::Two(Level::B),
        Authorisations::default(),
        None,
        Some(PRESS),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(destination_profile(&output), INKS);
    let named = conversion(&report).profile.as_ref().expect("a profile");
    assert_eq!(named.source, pdf_archive_convert::ProfileSource::Shipped);
    assert_eq!(named.describes.as_deref(), Some(ASSUMED_INKS_PROFILE));
}

#[test]
fn a_configuration_names_its_press_once_for_every_target() {
    for target in Target::ALL {
        let read =
            pdf_archive_convert::profiles::Contribution::read(BASED_ON_A_SHIPPED_PROFILE, target)
                .expect("it reads");
        assert_eq!(read.press.as_deref(), Some("inks.icc"), "at {target}");
        assert!(read.authorised.grants(Loss::PressAssumed), "at {target}");
    }
    // No shipped profile names a press: one compiled in has no directory to name it from.
    for shipped in pdf_archive_convert::profiles::SHIPPED {
        for target in Target::ALL {
            let read = pdf_archive_convert::profiles::Contribution::read(shipped.text, target)
                .expect("a shipped profile reads");
            assert!(read.press.is_none(), "{} at {target}", shipped.name);
        }
    }
}

#[test]
fn naming_a_press_takes_the_loss_it_stands_behind_over_every_shipped_profile() {
    // No shipped profile takes `press-assumed`: what an archive shows is what the screen shows
    // (`doc/profiles/README.md`). An operator who names their press has asked for the press, and the
    // loss is theirs by that one line, whichever profile the file is based on (`doc/adr/9846`).
    for shipped in pdf_archive_convert::profiles::SHIPPED {
        let based = format!(
            "[profile]\nbase = \"{}\"\npress = \"inks.icc\"\n",
            shipped.name
        );
        for target in Target::ALL {
            let alone = pdf_archive_convert::profiles::Contribution::read(shipped.text, target)
                .expect("a shipped profile reads");
            assert!(
                !alone.authorised.grants(Loss::PressAssumed),
                "{} at {target}",
                shipped.name
            );
            let named = pdf_archive_convert::profiles::Contribution::read(&based, target)
                .unwrap_or_else(|error| panic!("{} at {target}: {error}", shipped.name));
            assert!(
                named.authorised.grants(Loss::PressAssumed),
                "{} at {target}",
                shipped.name
            );
        }
    }
}

#[test]
fn a_press_key_the_configuration_cannot_use_is_refused_by_its_sentence() {
    let target = Target::Four(Flavour::Plain);
    let refused = |text: &str| {
        pdf_archive_convert::profiles::Contribution::read(text, target)
            .expect_err("refused")
            .to_string()
    };
    let never = refused(&format!(
        "[profile]\nbase = \"as-shown\"\npress = \"inks.icc\"\n\n\
         [site.\"{PART_FOUR_ROW}\"]\nremedy = \"stop\"\n"
    ));
    assert!(
        never.contains(PART_FOUR_ROW) && never.contains("no conversion would use it"),
        "{never}"
    );
    let empty = refused("[profile]\nbase = \"at-least-a-scan\"\npress = \"\"\n");
    assert!(
        empty.contains("press") && empty.contains("an empty string"),
        "{empty}"
    );
    let number = refused("[profile]\nbase = \"at-least-a-scan\"\npress = true\n");
    assert!(
        number.contains("the path of a CMYK output ICC profile"),
        "{number}"
    );
}

/// `bytes` with the header's device class or version overwritten (ICC.1:1998-09 section 6.1).
fn restated(bytes: &[u8], at: usize, with: &[u8]) -> Vec<u8> {
    let mut changed = bytes.to_vec();
    for (offset, byte) in with.iter().enumerate() {
        // The offsets are a header's (ICC.1:1998-09 section 6.1), inside any profile's 128 bytes.
        changed[at.checked_add(offset).expect("inside the header")] = *byte;
    }
    changed
}

#[test]
fn a_file_that_is_no_press_the_target_admits_is_refused_by_its_sentence() {
    use pdf_archive_convert::configured_press;
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    let sentence = |bytes: &[u8], target| {
        configured_press(bytes, target)
            .expect_err("refused")
            .to_string()
    };
    assert_eq!(
        sentence(b"not a profile", two),
        "this file is not an ICC profile"
    );
    assert_eq!(
        sentence(SRGB, two),
        "a press is an output (prtr) profile over CMYK, and this one is a mntr profile over RGB"
    );
    assert_eq!(
        sentence(&restated(INKS, 12, b"mntr"), four),
        "a press is an output (prtr) profile over CMYK, and this one is a mntr profile over CMYK"
    );
    // Version 4.2.0 is not among part 2's four texts and is before ICC.1:2010 for part 4.
    let four_two = restated(INKS, 8, &[4, 0x20]);
    assert!(
        sentence(&four_two, two).starts_with("ISO 19005-2 section 6.2.4.2 admits"),
        "{}",
        sentence(&four_two, two)
    );
    assert!(sentence(&four_two, two).ends_with("states version 4.2.0"));
    assert!(configured_press(&four_two, four).is_ok());
    let iccmax = restated(INKS, 8, &[5, 0]);
    assert!(
        sentence(&iccmax, four).contains("ICC.1:2010")
            && sentence(&iccmax, four).ends_with("states version 5.0.0"),
        "{}",
        sentence(&iccmax, four)
    );
}

#[test]
fn a_press_named_over_state_every_loss_is_stated_on_the_page_with_its_profile() {
    // Naming the press takes the loss `press-assumed` (ADR 9846), and the profile's promise is that
    // every loss it takes is on the appended page (ADR 9873). The profile's description is the ICC
    // file's own.
    let target = Target::Four(Flavour::Plain);
    let config = Configuration::read(
        "[profile]\nbase = \"state-every-loss\"\npress = \"inks.icc\"\n",
        target,
    )
    .expect("it reads");
    let text = pdf_archive_convert::profiles::named("state-every-loss")
        .expect("a shipped profile")
        .text;
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        press: Some(std::sync::Arc::from(INKS)),
        ..plan_from(text, target)
    };
    let source = with_its_own_rgb_intent(Conforming::default(), "", "1 0 0 0 k 0 0 10 10 re f");
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let statement = conversion(&report)
        .statement
        .clone()
        .unwrap_or_else(|| panic!("no page: {}", conversion(&report).render()));
    let page = statement::stated(&output, &statement);
    for fact in [
        format!("Requirement: {PART_FOUR_ROW}"),
        "Loss: press-assumed,".to_owned(),
        "named in the operator's configuration".to_owned(),
    ] {
        assert!(statement::holds_fact(&page, &fact), "{fact}: {page}");
    }
}
