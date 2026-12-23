//! A remedy answers every place its requirement failed at, and reads what it judges.
//!
//! A verdict prints thirty-two places and names thousands; a remedy that worked from the printed
//! ones repaired a prefix and left the file failing the requirement it answered (ADR 9597).

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;

/// How many places each fixture fails at, past what two passes over the printed ones would reach.
const PLACES: usize = 70;

#[test]
fn seventy_devicen_spaces_without_their_colorants_all_gain_them() {
    let tint = "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 /Length 2";
    let gray = "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]";
    let function = 6 + PLACES * 2;
    let mut objects = Vec::new();
    let mut spaces = String::new();
    let mut content = String::new();
    for at in 0..PLACES {
        let space = 6 + at * 2;
        objects.push(format!(
            "[/DeviceN [/Spot{at} /Black] {gray} {function} 0 R]"
        ));
        objects.push(format!("[/Separation /Spot{at} {gray} {function} 0 R]"));
        let _ = write!(spaces, "/N{at} {space} 0 R /S{at} {} 0 R ", space + 1);
        let _ = writeln!(content, "/N{at} cs 0 0 sc");
    }
    let source = Conforming {
        resources: format!("/ColorSpace << {spaces} >>"),
        contents: Some((String::new(), content.into_bytes())),
        objects,
        binary_objects: vec![stream(tint, &[0x00, 0xff])],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert!(
        conversion(&report).settled.is_empty(),
        "one conversion answers them all"
    );
}

#[test]
fn seventy_streams_under_a_filter_nobody_decodes_are_all_written_absent() {
    let mut objects = Vec::new();
    let mut names = String::new();
    let mut content = String::new();
    for at in 0..PLACES {
        objects.push(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Filter /XXXDecode /Length 3 >>\n\
             stream\nxyz\nendstream"
                .to_owned(),
        );
        let _ = write!(names, "/X{at} {} 0 R ", at.saturating_add(6));
        let _ = writeln!(content, "/X{at} Do");
    }
    let target = Target::Two(Level::B);
    let source = Conforming {
        resources: format!("/XObject << {names} >>"),
        contents: Some((String::new(), content.into_bytes())),
        objects,
        ..Conforming::part_two()
    }
    .build();
    let text = named("as-shown").expect("a shipped profile").text;
    let authorised = Configuration::read(text, target)
        .expect("it reads")
        .authorisations(target);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).undecodable_streams.len(), PLACES);
    assert!(
        conversion(&report).settled.is_empty(),
        "one conversion answers them all"
    );
}

/// An action's `/S` read through the reference that states it (ISO 32000-2 §7.3.10), so a `Hide`
/// action that can show an annotation keeps it from being removed as one nothing can show.
#[test]
fn a_hide_action_whose_type_is_another_object_can_still_show_the_annotation() {
    let hidden = |action: &str| {
        Conforming {
            catalog: format!("/OpenAction << /S {action} /T 6 0 R /H false >>"),
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /F 6 /AP << /N 7 0 R >> >>"
                    .to_owned(),
                "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\n\
                 endstream"
                    .to_owned(),
                "/Hide".to_owned(),
            ],
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);
    let row = "annotations/printable-and-visible";
    let answered = |action: &str| {
        let (report, _) = convert(&hidden(action), target, Authorisations::default());
        decision(&report, row)
    };
    let direct = answered("/Hide");
    assert!(
        matches!(direct, Decision::Unauthorised { .. }),
        "{direct:?}"
    );
    assert_eq!(answered("8 0 R"), direct);
}

/// Seventy graphics states or halftones each stating `entries`, all selected by the page.
fn seventy_states(entries: &str) -> Vec<u8> {
    states(PLACES, entries)
}

/// `count` graphics states each stating `entries`, all selected by the page.
fn states(count: usize, entries: &str) -> Vec<u8> {
    let mut names = String::new();
    let mut content = String::new();
    for at in 0..count {
        let _ = write!(names, "/G{at} {} 0 R ", at.saturating_add(6));
        let _ = writeln!(content, "/G{at} gs");
    }
    Conforming {
        resources: format!("/ExtGState << {names} >>"),
        contents: Some((String::new(), content.into_bytes())),
        objects: vec![format!("<< /Type /ExtGState {entries} >>"); count],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn seventy_graphics_states_stating_an_identity_transfer_function_all_lose_it() {
    let target = Target::Two(Level::B);
    for entries in ["/TR /Identity", "/TR2 /Identity"] {
        let (report, output) = convert(&seventy_states(entries), target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let text = conversion(&report).render();
        assert!(
            text.contains("and 38 more, which the JSON report names"),
            "{text}"
        );
    }
}

/// One check lists 4096 places of a requirement (`pdf_archive::MAX_NAMED`), so a source failing at
/// more is answered in rounds, each over the output of the one before (ADR 9856). ISO 32000-2
/// §11.6.3 has a reader take `Normal` where no name of the array is one it knows, so the rewrite
/// costs nothing and every state gains it.
#[test]
fn more_places_than_one_check_lists_are_answered_in_rounds() {
    const ROW: &str = "graphics/graphics-state-blend-modes-are-defined";
    let target = Target::Two(Level::B);
    let count = pdf_archive::MAX_NAMED.saturating_add(PLACES);
    let source = states(count, "/BM [/Sepia]");
    let (report, output) = convert(&source, target, Authorisations::default());
    let converted = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(converted.settled.contains(&ROW), "{:?}", converted.settled);
    let row = converted
        .decided
        .iter()
        .find(|decided| decided.requirement == ROW)
        .expect("the row is decided");
    assert_eq!(
        row.changed, count,
        "4096 in the first round and the rest in the second"
    );
}

/// A source whose every place is listed is converted once, at the bound itself.
#[test]
fn as_many_places_as_one_check_lists_are_answered_in_one_conversion() {
    let target = Target::Two(Level::B);
    let source = states(pdf_archive::MAX_NAMED, "/BM [/Sepia]");
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_some(), "{:?}", report.report.refused);
    assert_eq!(conversion(&report).settled, [] as [&str; 0]);
}

/// What the first of three rounds removed is stated once: the later ones read an output that ends in
/// the page stating it, and neither state it again nor write the page again (ADR 9856). A source
/// place met by several rounds is one place in the report.
#[test]
fn three_rounds_state_a_loss_on_one_page() {
    const BLENDS: &str = "graphics/graphics-state-blend-modes-are-defined";
    let target = Target::Two(Level::B);
    let count = pdf_archive::MAX_NAMED
        .saturating_mul(2)
        .saturating_add(PLACES);
    let mut names = String::new();
    let mut content = String::new();
    for at in 0..=count {
        let _ = write!(names, "/G{at} {} 0 R ", at.saturating_add(6));
        let _ = writeln!(content, "/G{at} gs");
    }
    content.push_str("1 0 0 rg 10 10 50 50 re f");
    let mut objects = vec!["<< /Type /ExtGState /BM [/Sepia] >>".to_owned(); count];
    objects.push(
        "<< /Type /ExtGState /HT << /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 0 \
         /SpotFunction /Round /HalftoneName (screen) >> >>"
            .to_owned(),
    );
    let source = Conforming {
        resources: format!("/ExtGState << {names} >>"),
        contents: Some((String::new(), content.into_bytes())),
        objects,
        ..Conforming::part_two()
    }
    .build();
    let plan = every_loss_stated::state_every_loss(target);
    let (report, output) = convert_with_plan(&source, &plan);
    let converted = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let statement = converted.statement.as_ref().expect("the loss is stated");
    assert_eq!(statement.listed.halftone_entries, 1, "{statement:?}");
    assert_eq!(
        attachments_as_pages::pages_of(&output),
        statement.pages.len().saturating_add(1),
        "the source's page and the statement's"
    );
    let text = statement::stated(&output, statement);
    assert_eq!(text.matches("screen").count(), 1, "{text}");
    let row = converted
        .decided
        .iter()
        .find(|decided| decided.requirement == BLENDS)
        .expect("the row is decided");
    assert_eq!((row.places, row.changed), (count, count));
}
