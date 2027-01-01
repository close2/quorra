//! Overprint mode 1 over a `DeviceCMYK` mark, where a part 4 file beside an RGB intent is given a
//! `/DefaultCMYK`, is written 0 as the named loss `overprint-mode` under a profile that accepts it
//! (`doc/adr/2749`).
//!
//! The expected values come from three clauses. ISO 32000-2 §8.6.5.6 makes a `DeviceCMYK` mark an
//! `ICCBased` one wherever a `DefaultCMYK` over an ICC profile is in force; ISO 19005-4 section
//! 6.2.4.2 forbids overprint mode 1 for an `ICCBased` CMYK mark painted with overprinting on; and
//! ISO 19005-4 section 6.2.4.3 leaves that default as the one licence for `DeviceCMYK` beside an
//! RGB destination profile. So the default is written only with the state's mode at 0, and §8.6.7,
//! which applies the mode to `DeviceCMYK` marks, makes that a press's change and the loss
//! `doc/adr/1978` names. §11.7.4.3's special blend mode is the one place this reader composites by
//! the mode, so a mark blended in four components keeps the refusal under every profile but
//! `at-least-a-scan`, which photographs its page at 2b and part 4 alike (`doc/adr/3358`, ADR 6821).

use super::{
    ArchivePlan, Authorisations, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, SRGB,
    Target, Verdict, conversion, convert_with_plan, decision, document_packet, holds,
    not_built_sentence, outside_the_packet, plan_from,
};
use std::fmt::Write as _;

const AS_IF_PRINTED: &str = include_str!("../../../../doc/profiles/at-least-a-scan.toml");
const AS_SHOWN: &str = include_str!("../../../../doc/profiles/as-shown.toml");
const STATE_EVERY_LOSS: &str = include_str!("../../../../doc/profiles/state-every-loss.toml");
const KEEP_EVERYTHING: &str = include_str!("../../../../doc/profiles/keep-everything.toml");

/// ISO 19005-4 section 6.2.4.3's `DeviceCMYK` row.
const ROW: &str = "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// ISO 19005-2 section 6.2.4.3's `DeviceCMYK` row.
const ROW_PART_TWO: &str = "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent";

/// The history entry's sentence for the one state of [`source`], object 8.
const HISTORY: &str = "ISO 19005-4 section 6.2.4.2: 1 graphics state(s) had /OPM 1 written 0, and \
     the DeviceCMYK marks they governed with overprinting on paint their zero components; loss \
     overprint-mode: graphics state 8 0 R; on page(s) 1";

/// A plan converting to `target` under what the profile `text` states.
fn planned(text: &str, target: Target) -> ArchivePlan {
    let config = pdf_archive_convert::Configuration::read(text, target).expect("the profile reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// A file with its own sRGB intent (objects 6 and 7) whose page paints a black `DeviceCMYK`
/// rectangle with overprinting on under mode 1, set by the graphics state object 8; `page` is
/// added to the page dictionary. The file of `doc/adr/2749`'s nine, in one mark.
fn source(base: Conforming, page: &str) -> Vec<u8> {
    source_before(base, page, Vec::new())
}

/// The objects 9 to 11 of a second page, the last of them, which paints in `CalRGB` through a
/// transfer function that inverts.
fn an_inverting_page() -> Vec<String> {
    let content = "/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f";
    vec![
        "<< /Type /ExtGState /TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >> stream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
         /ExtGState << /G1 9 0 R >> >> /Contents 10 0 R >>"
            .to_owned(),
    ]
}

/// [`source`] followed by the page `second` ends with, whose objects are 9 and on.
fn source_before(base: Conforming, page: &str, second: Vec<String>) -> Vec<u8> {
    let mut hex = String::new();
    for byte in SRGB {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let more = if second.is_empty() { vec![] } else { vec![11] };
    Conforming {
        catalog: "/OutputIntents [7 0 R]".to_owned(),
        page: page.to_owned(),
        resources: "/ExtGState << /G0 8 0 R >>".to_owned(),
        objects: vec![
            format!(
                "<< /N 3 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
                hex.len()
            ),
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) \
             /DestOutputProfile 6 0 R >>"
                .to_owned(),
            "<< /Type /ExtGState /OP true /op true /OPM 1 >>".to_owned(),
        ]
        .into_iter()
        .chain(second)
        .collect(),
        more_pages: more,
        contents: Some((String::new(), b"/G0 gs 0 0 0 1 k 10 10 50 50 re f".to_vec())),
        ..base
    }
    .build()
}

#[test]
fn the_default_is_written_with_the_mode_zeroed_as_the_named_loss_under_both_shipped_profiles() {
    // Section 6.2.4.3's default makes the mark ICCBased (§8.6.5.6), so section 6.2.4.2 holds only
    // with the state at mode 0. Both shipped profiles accept `overprint-mode`, and both write the
    // inks as the default, which lose nothing else (ADR 2747, ADR 9846).
    let target = Target::Four(Flavour::Plain);
    let losses = Losses::one(Loss::OverprintMode);
    for text in [AS_IF_PRINTED, AS_SHOWN] {
        let (report, output) =
            convert_with_plan(&source(Conforming::default(), ""), &planned(text, target));
        assert_eq!(
            decision(&report, ROW),
            Decision::Authorised {
                losses,
                rewrite: Rewrite::SuppliedDefaultCmyk,
            }
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let written = outside_the_packet(&output);
        assert!(
            written.contains("/OPM 0") && !written.contains("/OPM 1"),
            "{written}"
        );
        let json = conversion(&report).to_json().render();
        assert!(json.contains("overprint-mode"), "{json}");
        let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
        assert!(packet.contains(HISTORY), "{packet}");
    }
}

#[test]
fn a_profile_that_does_not_accept_the_loss_leaves_it_unauthorised() {
    // `keep-everything` authorises no `overprint-mode`, so the mode stays and nothing is written. The
    // one state can be written 0, so what stands in the way is the loss and not the state: the row
    // is that loss unauthorised, which the report gives with its flag (ADR 6774).
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert_with_plan(
        &source(Conforming::default(), ""),
        &planned(KEEP_EVERYTHING, target),
    );
    assert!(output.is_none(), "nothing is written");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::OverprintMode),
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains("--authorise overprint-mode"),
        "the report names the flag: {rendered}"
    );
}

#[test]
fn with_no_profile_the_loss_is_unauthorised_and_the_loss_alone_writes_the_file() {
    // The default run authorises nothing, and the one graphics state is an object stating /OPM
    // outside any group, so writing it 0 is possible and only the loss stands in the way: the row
    // is that loss unauthorised, and authorising `overprint-mode` alone writes a file that
    // conforms, under the assumed inks' default, which costs nothing (ADRs 2747, 6741, 6774).
    let target = Target::Four(Flavour::Plain);
    let source = source(Conforming::default(), "");
    let (report, output) = convert_with_plan(&source, &plan_from("", target));
    assert!(output.is_none(), "nothing is written by default");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::OverprintMode),
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::OverprintMode);
    let plan = ArchivePlan {
        authorised,
        ..plan_from("", target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, ROW),
        Decision::Authorised {
            losses: Losses::one(Loss::OverprintMode),
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_mark_blended_in_four_components_has_its_page_photographed_under_as_if_printed() {
    // §11.7.4.3: in a page group blending in DeviceCMYK this reader composites the DeviceCMYK mark
    // by the mode, so writing it 0 would move the window (`doc/adr/1978`). `at-least-a-scan` keeps
    // that page as a print scanned back in would: photographed as drawn, the composite by the mode
    // included, its content stream and group gone with the mark (`doc/adr/3358`).
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert_with_plan(
        &source(
            Conforming::default(),
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
        &planned(AS_IF_PRINTED, target),
    );
    let decided = decision(&report, ROW);
    let Decision::Authorised { losses, rewrite } = decided else {
        panic!("{decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert!(losses.contains(Loss::PageAsImage), "{losses:?}");
    assert!(
        !losses.contains(Loss::OverprintMode),
        "no state is written 0: {losses:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = outside_the_packet(&output);
    assert!(
        !written.contains("/OPM 1"),
        "the state went with the content: {written}"
    );
    assert!(
        !written.contains("/CS /DeviceCMYK"),
        "the page group goes: {written}"
    );
}

#[test]
fn a_mark_blended_in_four_components_keeps_the_refusal_under_as_shown() {
    // `as-shown` does not photograph a page (A694 item 1), so ADR 1978's refusal stands.
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert_with_plan(
        &source(
            Conforming::default(),
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
        &planned(AS_SHOWN, target),
    );
    assert!(output.is_none(), "nothing is written");
    let sentence = not_built_sentence(&report, ROW);
    assert!(sentence.contains("overprint mode 1"), "{sentence}");
    assert!(
        sentence.contains("not possible") && !sentence.contains("--authorise overprint-mode"),
        "the profile accepts the loss, so what stops the file is the window: {sentence}"
    );
}

#[test]
fn part_two_writes_a_supplied_press_and_the_mode_zero_where_the_mode_is_authorised() {
    // ISO 19005-2 section 6.2.4.3 admits a DeviceN-based DefaultCMYK, which draws the mark through
    // §10.4.2.5's formula rather than through the press the operator stated and loses the mode as
    // well (ADR 6798), so the supplied press is the default at part 2 as at part 4,
    // and the mode 1 its ICCBased marks may not keep (section 6.2.4.2) is written 0 as the loss
    // `overprint-mode` the profile authorised (ADRs 2749, 4065).
    let target = Target::Two(Level::B);
    let mut plan = planned(AS_IF_PRINTED, target);
    plan.profile = Some(std::sync::Arc::from(super::PRESS));
    let (report, output) = convert_with_plan(&source(Conforming::part_two(), ""), &plan);
    let decided = decision(&report, ROW_PART_TWO);
    let Decision::Authorised { losses, rewrite } = decided else {
        panic!("a loss the profile authorised: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert_eq!(losses, Losses::one(Loss::OverprintMode));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(!outside_the_packet(&output).contains("/OPM 1"));
    // The history cites the part the file was written to: section 6.2.4.2 of ISO 19005-2.
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains(&HISTORY.replace("ISO 19005-4", "ISO 19005-2")),
        "{packet}"
    );
}

#[test]
fn an_assumed_press_is_named_beside_the_unauthorised_mode() {
    // With `press-assumed` authorised and nothing supplied, the default is the shipped press, a
    // loss of its own (ADR 2518); the decision is authorised whole or not at all (ADR 2262), so the
    // unauthorised row names both losses, and authorising the mode as well writes the file.
    let target = Target::Four(Flavour::Plain);
    let source = source(Conforming::default(), "");
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PressAssumed);
    let plan = ArchivePlan {
        authorised,
        ..plan_from("", target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing is written");
    let both = Losses::one(Loss::OverprintMode).with(Loss::PressAssumed);
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: both,
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    authorised.authorise(Loss::OverprintMode);
    let plan = ArchivePlan {
        authorised,
        ..plan_from("", target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, ROW),
        Decision::Authorised {
            losses: both,
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
}

#[test]
fn part_two_names_both_losses_where_the_device_n_default_answers_a_mark_under_mode_one() {
    // With nothing authorised the ICCBased default is refused for the loss `overprint-mode`, and
    // the DeviceN default answers instead. §8.6.5.6 makes that DeviceN the space the mark is
    // painted in and §8.6.7 applies non-zero overprint mode only where the current space is
    // DeviceCMYK, so the DeviceN default loses the mode too: the decision names both losses, and
    // `overprint-mode` alone, which lets the ICCBased default be written, writes the file
    // (ADR 6798).
    let target = Target::Two(Level::B);
    let source = source(Conforming::part_two(), "");
    let (report, output) = convert_with_plan(&source, &plan_from("", target));
    assert!(output.is_none(), "nothing is written by default");
    assert_eq!(
        decision(&report, ROW_PART_TWO),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CmykByFormula).with(Loss::OverprintMode),
            rewrite: Rewrite::DefaultCmyk,
        }
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains("--authorise overprint-mode")
            && rendered.contains("--authorise cmyk-by-formula"),
        "the report names both flags: {rendered}"
    );
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::CmykByFormula);
    let plan = ArchivePlan {
        authorised,
        ..plan_from("", target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        output.is_none(),
        "the formula alone is not the whole decision"
    );
    assert!(matches!(
        decision(&report, ROW_PART_TWO),
        Decision::Unauthorised { .. }
    ));
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::OverprintMode);
    let plan = ArchivePlan {
        authorised,
        ..plan_from("", target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, ROW_PART_TWO),
        Decision::Authorised {
            losses: Losses::one(Loss::OverprintMode),
            rewrite: Rewrite::SuppliedDefaultCmyk,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn part_two_refuses_the_device_n_default_over_a_mark_blended_in_four_components() {
    // §11.7.4.3: in a page group blending in DeviceCMYK this reader composites a DeviceCMYK mark
    // by the mode, and a DeviceN mark with every component it names, so the DeviceN default would
    // move the window as writing the mode 0 would (ADR 6798).
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(
        &source(
            Conforming::part_two(),
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
        &plan_from("", target),
    );
    assert!(output.is_none(), "nothing is written");
    let sentence = not_built_sentence(&report, ROW_PART_TWO);
    assert!(
        sentence.contains("DeviceN DefaultCMYK makes the current colour space DeviceN"),
        "{sentence}"
    );
}

#[test]
fn part_two_photographs_a_page_whose_mark_is_blended_in_four_components_under_as_if_printed() {
    // ISO 19005-2 section 6.2.4.2 forbids mode 1 for an ICCBased CMYK mark painted with
    // overprinting on as part 4's does, and §11.7.4.3 composites the DeviceCMYK mark by the mode in
    // a group blending in DeviceCMYK, so neither the mode written 0 nor the DeviceN default leaves
    // the window where it was. A694 item 1 grants the photograph at 2b as at part 4: the page is
    // photographed as drawn, and the ICCBased default answers the rest (ADRs 3358, 6821). The page
    // is photographed for part 2's own row.
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(
        &source(
            Conforming::part_two(),
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
        &planned(AS_IF_PRINTED, target),
    );
    let decided = decision(&report, ROW_PART_TWO);
    let Decision::Authorised { losses, rewrite } = decided else {
        panic!("{decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert!(losses.contains(Loss::PageAsImage), "{losses:?}");
    assert!(
        !losses.contains(Loss::OverprintMode) && !losses.contains(Loss::CmykByFormula),
        "no state is written 0 and no mark drawn by the formula: {losses:?}"
    );
    let photographed: Vec<(usize, Vec<String>)> = conversion(&report)
        .photographed
        .iter()
        .map(|page| (page.page, page.requirements.clone()))
        .collect();
    assert_eq!(photographed, vec![(1, vec![ROW_PART_TWO.to_owned()])]);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = outside_the_packet(&output);
    assert!(
        !written.contains("/OPM 1"),
        "the state went with the content: {written}"
    );
    assert!(
        !written.contains("/CS /DeviceCMYK"),
        "the page group goes: {written}"
    );
}

#[test]
fn part_two_keeps_the_refusal_of_a_mark_blended_in_four_components_under_as_shown() {
    // `as-shown` grants no photograph (A694 item 1), so at 2b neither default is written.
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(
        &source(
            Conforming::part_two(),
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
        &planned(AS_SHOWN, target),
    );
    assert!(output.is_none(), "nothing is written");
    assert!(
        conversion(&report).photographed.is_empty(),
        "no page is photographed"
    );
    let sentence = not_built_sentence(&report, ROW_PART_TWO);
    assert!(sentence.contains("overprint mode 1"), "{sentence}");
}

#[test]
fn the_mode_written_zero_beside_a_default_is_stated_on_the_page_of_each_stating_profile() {
    // The profile asks for `overprint-mode` on the appended page, and beside a DefaultCMYK the loss
    // is taken at section 6.2.4.3's DeviceCMYK row rather than at section 6.2.4.2's: the page names
    // the row that took it, with the loss.
    for name in ["state-every-loss", "no-data-loss"] {
        let target = Target::Four(Flavour::Plain);
        let text = pdf_archive_convert::profiles::named(name)
            .expect("a shipped profile")
            .text;
        let (report, output) =
            convert_with_plan(&source(Conforming::default(), ""), &planned(text, target));
        let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{name}"
        );
        assert!(
            matches!(
                decision(&report, ROW),
                Decision::Authorised { losses, .. } if losses == Losses::one(Loss::OverprintMode)
            ),
            "{name}: {}",
            conversion(&report).render()
        );
        let statement = conversion(&report)
            .statement
            .clone()
            .unwrap_or_else(|| panic!("{name}: no statement: {}", conversion(&report).render()));
        assert!(
            statement.sites.contains(&ROW),
            "{name}: {:?}",
            statement.sites
        );
        let page = super::statement::stated(&output, &statement);
        for fact in [format!("Requirement: {ROW}"), "overprint-mode".to_owned()] {
            assert!(
                super::statement::holds_fact(&page, &fact),
                "{name}: {fact}: {page}"
            );
        }
    }
}

#[test]
fn a_mark_blended_in_four_components_and_another_pages_fault_are_both_pictured() {
    // Each page converts alone under `at-least-a-scan`, the first at the `DeviceCMYK` row and the
    // second at the transfer function's, and both rows name the picture (ADR 9870).
    for (target, row) in [
        (Target::Four(Flavour::Plain), ROW),
        (Target::Two(Level::B), ROW_PART_TWO),
    ] {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let source = source_before(
            base,
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
            an_inverting_page(),
        );
        let (report, output) = convert_with_plan(&source, &planned(AS_IF_PRINTED, target));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{target}: {text}"));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let pictured: Vec<usize> = conversion(&report)
            .photographed
            .iter()
            .map(|page| page.page)
            .collect();
        assert_eq!(pictured, [1, 2], "{target}: {text}");
        let Decision::Authorised { losses, .. } = decision(&report, row) else {
            panic!("{target}: {:?}", decision(&report, row));
        };
        assert!(losses.contains(Loss::PageAsImage), "{losses:?}");
    }
}

/// The objects 9 to 11 of a second page, the last of them, which paints one rectangle through the
/// colour space `space`, the first of them, by the operand `value`; `page` is added to its dictionary.
fn a_page_painting_through(space: &str, value: &str, page: &str) -> Vec<String> {
    let content = format!("/CS0 cs {value} scn 10 10 50 50 re f");
    vec![
        space.to_owned(),
        format!(
            "<< /Length {} >> stream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {page} /Resources << /ColorSpace \
             << /CS0 9 0 R >> >> /Contents 10 0 R >>"
        ),
    ]
}

/// A page whose mark is blended in four components under mode 1, then the page `second` ends with,
/// which fails `part_two` or its twin of part 4 and holds no mark the mode reaches. The profile that
/// states every loss converts it, the first page alone kept as a picture.
///
/// The one `/DefaultCMYK` answers the second page's row with section 6.2.4.3's own, and it is written
/// only beside the first page's picture, so the row takes the picture's losses and has to name the
/// step (ADR 10017).
fn assert_the_default_beside_a_picture_answers(part_two: &str, second: &[String]) {
    for (target, base, row) in [
        (
            Target::Two(Level::B),
            Conforming::part_two(),
            part_two.to_owned(),
        ),
        (
            Target::Four(Flavour::Plain),
            Conforming::default(),
            format!("{part_two}-of-part-four"),
        ),
    ] {
        let source = source_before(
            base,
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
            second.to_vec(),
        );
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == row),
            "{target}: the fixture fails {row}"
        );
        let (report, output) = convert_with_plan(&source, &planned(STATE_EVERY_LOSS, target));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{target}: {row}: {text}"));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let Decision::Authorised { losses, .. } = decision(&report, &row) else {
            panic!("{target}: {row}: {:?}", decision(&report, &row));
        };
        assert!(losses.contains(Loss::PageAsImage), "{target}: {losses:?}");
        let pictured: Vec<usize> = conversion(&report)
            .photographed
            .iter()
            .map(|page| page.page)
            .collect();
        assert_eq!(pictured, [1], "{target}: {row}: {text}");
    }
}

#[test]
fn an_ink_shown_through_device_cmyk_converts_beside_a_picture_where_every_loss_is_stated() {
    // ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4 hold an ink's alternate to the
    // rule for `DeviceCMYK`.
    assert_the_default_beside_a_picture_answers(
        "graphics/separation-alternate-spaces-obey-the-colour-rules",
        &a_page_painting_through(
            "[/Separation /Orange /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] \
             /C1 [0 0.5 1 0] /N 1 >>]",
            "1",
            "",
        ),
    );
}

#[test]
fn a_palette_over_device_cmyk_converts_beside_a_picture_where_every_loss_is_stated() {
    // ISO 19005-2 section 6.2.4.5 and ISO 19005-4 section 6.2.4.5 hold a palette's base to it.
    assert_the_default_beside_a_picture_answers(
        "graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules",
        &a_page_painting_through("[/Indexed /DeviceCMYK 0 <00800000>]", "0", ""),
    );
}

#[test]
fn a_group_blending_in_device_cmyk_converts_beside_a_picture_where_every_loss_is_stated() {
    // ISO 19005-2 section 6.2.10 and ISO 19005-4 section 6.2.9 hold a group's own space to it.
    assert_the_default_beside_a_picture_answers(
        "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
        &a_page_painting_through(
            "[/CalGray << /WhitePoint [0.9505 1 1.089] >>]",
            "0",
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
        ),
    );
}
