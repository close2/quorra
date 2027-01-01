//! What a configuration accepts at a site it accepts at that site and nowhere else (ADR 9869), and
//! `picture:page` is the last step of the site that names it (ADR 9870).
//!
//! Each configuration here is an operator's own file rather than a shipped profile, so that a test
//! says what the format means and not what one profile chose.

use super::*;
use pdf_archive_convert::Configuration;

const BLEND: &str = "graphics/graphics-state-blend-modes-are-defined";
const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";
const TRANSFER: &str = "graphics/no-transfer-function-in-a-graphics-state";
const NESTING: &str = "implementation-limits/graphics-state-nesting";
const TWO_B: Target = Target::Two(Level::B);

/// The plan an operator's configuration `text` makes at `target`, each answer at its own site.
fn plan(text: &str, target: Target) -> ArchivePlan {
    let config = Configuration::read(text, target).expect("the configuration reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// A part 2 page whose one fault is a graphics state naming a blend mode no standard defines
/// (ISO 19005-2 section 6.2.10, ISO 32000-2 §11.3.5).
fn an_unknown_blend_mode() -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /GS0 << /Type /ExtGState /BM /Unknown >> >>".to_owned(),
        contents: Some((String::new(), b"/GS0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// A part 2 page drawing through a transfer function that inverts every colour (ISO 32000-2 §10.5).
fn an_inverting_page() -> Vec<u8> {
    Conforming {
        resources: "/ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
             /ExtGState << /G1 6 0 R >>"
            .to_owned(),
        objects: vec![
            "<< /Type /ExtGState /TR 7 0 R >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
        ],
        contents: Some((
            String::new(),
            b"/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build()
}

/// The conversion wrote no file, and its report's refusal is at `site`.
fn wrote_nothing_and_names(report: &Converted, output: Option<&Vec<u8>>, site: &str) {
    assert!(output.is_none(), "{}", conversion(report).render());
    assert!(
        conversion(report)
            .decided
            .iter()
            .any(|row| row.requirement == site && !row.decision.proceeds()),
        "the refusal names {site}: {}",
        conversion(report).render()
    );
}

#[test]
fn a_loss_accepted_at_one_site_is_not_taken_at_another() {
    let source = an_unknown_blend_mode();
    let elsewhere = format!("[site.\"{OPERATORS}\"]\nremedy = \"discard\"\n");
    let (report, output) = convert_with_plan(&source, &plan(&elsewhere, TWO_B));
    wrote_nothing_and_names(&report, output.as_ref(), BLEND);
    assert_eq!(
        decision(&report, BLEND),
        Decision::Unauthorised {
            losses: Losses::one(Loss::ContentAsDrawn),
            rewrite: Rewrite::BlendModeNormal,
        }
    );

    let here = format!("[site.\"{BLEND}\"]\nremedy = \"discard\"\n");
    let (report, output) = convert_with_plan(&source, &plan(&here, TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
}

#[test]
fn a_loss_the_command_line_accepts_is_accepted_at_every_site() {
    // `--authorise content-as-drawn` is the operator's answer for the document, so it names no site.
    let mut plan = plan("", TWO_B);
    plan.authorised.authorise(Loss::ContentAsDrawn);
    let (report, output) = convert_with_plan(&an_unknown_blend_mode(), &plan);
    assert!(output.is_some(), "{}", conversion(&report).render());
}

#[test]
fn an_older_file_is_told_which_site_to_name() {
    let text = format!("[site.\"{OPERATORS}\"]\nremedy = \"discard\"\n");
    let told = Configuration::read(&text, TWO_B)
        .expect("a file written before the change still reads")
        .admitted_only_elsewhere(TWO_B);
    let blend = told
        .iter()
        .find(|told| told.site == BLEND)
        .expect("the site that takes nothing now");
    let sentence = blend.sentence();
    assert!(sentence.contains(OPERATORS), "{sentence}");
    assert!(
        sentence.contains(&format!(
            "[site.\"{BLEND}\"] try = [\"discard:content-as-drawn\"]"
        )),
        "the line to write: {sentence}"
    );
    // The line it says to write is one the reader accepts, and it converts the document.
    let followed = format!("{text}[site.\"{BLEND}\"]\ntry = [\"discard:content-as-drawn\"]\n");
    let (report, output) = convert_with_plan(&an_unknown_blend_mode(), &plan(&followed, TWO_B));
    assert!(output.is_some(), "{}", conversion(&report).render());
}

#[test]
fn a_stop_at_a_site_takes_no_picture_whatever_the_font_row_says() {
    let shipped = pdf_archive_convert::profiles::named("at-least-a-scan")
        .expect("a shipped profile")
        .text
        .replace(
            &format!("[site.\"{TRANSFER}\"]\ntry = [\"picture:page\"]"),
            &format!("[site.\"{TRANSFER}\"]\nremedy = \"stop\""),
        );
    assert!(shipped.contains(&format!("[site.\"{TRANSFER}\"]\nremedy = \"stop\"")));
    let source = an_inverting_page();
    let (report, output) = convert_with_plan(&source, &plan(&shipped, TWO_B));
    wrote_nothing_and_names(&report, output.as_ref(), TRANSFER);
    assert_eq!(conversion(&report).photographed, []);
}

#[test]
fn a_picture_is_taken_only_at_the_site_that_names_it() {
    let source = an_inverting_page();
    // The older spelling at the font row answers the font row's own pages and no other site.
    let fonts = "[site.\"fonts/font-programs-embedded\"]\nremedy = \"discard\"\n";
    let (report, output) = convert_with_plan(&source, &plan(fonts, TWO_B));
    wrote_nothing_and_names(&report, output.as_ref(), TRANSFER);

    let here = format!("[site.\"{TRANSFER}\"]\ntry = [\"picture:page\"]\n");
    let (report, output) = convert_with_plan(&source, &plan(&here, TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);

    // ISO 19005-2 section 6.2.11.7.2 asks a Unicode value of every character shown at level U, and
    // the page shows none; section 6.7 asks a structure tree at level A, which a picture has none of.
    let two_u = Target::Two(Level::U);
    let (report, output) = convert_with_plan(&source, &plan(&here, two_u));
    written(&report, output);
    let two_a = Target::Two(Level::A);
    let (report, output) = convert_with_plan(&source, &plan(&here, two_a));
    wrote_nothing_and_names(&report, output.as_ref(), TRANSFER);
}

#[test]
fn a_step_before_the_picture_keeps_the_page_and_a_failed_one_is_named() {
    // The first step answers: the blend mode is written, and no picture is taken.
    let both = format!("[site.\"{BLEND}\"]\ntry = [\"discard\", \"picture:page\"]\n");
    let (report, output) = convert_with_plan(&an_unknown_blend_mode(), &plan(&both, TWO_B));
    assert!(output.is_some(), "{}", conversion(&report).render());
    assert_eq!(conversion(&report).photographed, []);
    assert_eq!(conversion(&report).tried, []);

    // Nothing before the picture answers: graphics states nested thirty deep, past the 28 ISO
    // 19005-2 section 6.1.13 admits, with a marked sequence that ends inside them, which no form can
    // hold half of (ADR 10629).
    let (deep, back) = ("q ".repeat(30), "Q ".repeat(30));
    let source = Conforming {
        contents: Some((
            String::new(),
            format!("/Artifact BMC {deep}0 0 1 rg 10 10 50 50 re f EMC {back}").into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build();
    assert!(
        holds(&source, TWO_B)
            .failures()
            .any(|judgement| judgement.id == NESTING),
        "the fixture fails the row"
    );
    let here = format!("[site.\"{NESTING}\"]\ntry = [\"picture:page\"]\n");
    let (report, output) = convert_with_plan(&source, &plan(&here, TWO_B));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    let tried = &conversion(&report).tried;
    assert!(
        tried
            .iter()
            .any(|tried| tried.site == NESTING && !tried.because.is_empty()),
        "the report says why nothing before the picture did: {tried:?}"
    );
    assert!(
        conversion(&report).render().contains("tried first:"),
        "{}",
        conversion(&report).render()
    );
}

#[test]
fn a_picture_takes_the_fault_an_annotations_appearance_holds_with_it() {
    // The state with the function is drawn with by an annotation's appearance too, which a picture of
    // the page's content would leave: its marks go into the picture, and it keeps an appearance that
    // draws nothing (ADR 9980).
    let source = Conforming {
        resources: "/ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
             /ExtGState << /G1 6 0 R >>"
            .to_owned(),
        page: "/Annots [8 0 R]".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /TR 7 0 R >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
            "<< /Type /Annot /Subtype /Square /Rect [70 70 90 90] /F 4 /AP << /N 9 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 20 20] \
             /Resources << /ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
             /ExtGState << /G1 6 0 R >> >> /Length 42",
            b"/G1 gs /Cal cs 0 0 1 sc 0 0 20 20 re f    ",
        )],
        contents: Some((
            String::new(),
            b"/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let here = format!("[site.\"{TRANSFER}\"]\ntry = [\"picture:page\"]\n");
    let (report, output) = convert_with_plan(&source, &plan(&here, TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed[0].annotations_drawn, 1);
}
