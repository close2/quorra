//! One ink defined two ways, each definition kept under a name of its own (ADR 10630).
//!
//! ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4 admit one alternate space and one tint
//! transform for a colourant's name. ISO 32000-2 §8.6.6.4 paints a `Separation` through its own on a device
//! without the ink, so the colours below are the fixtures' own functions at tint 1.
use super::annotation_flags::shipped;
use super::photographed::{drawn, largest_difference};
use super::*;
use pdf_syntax::Object;

const ROW: &str = "graphics/separations-of-one-name-agree";

/// Each profile that shows what the window shows without a picture.
const PROFILES: [&str; 6] = [
    "as-shown",
    "at-least-a-scan",
    "state-every-loss",
    "no-data-loss",
    "keep-everything",
    "only-metadata-loss",
];

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A conforming shell of `target`'s part.
fn shell(target: Target) -> Conforming {
    match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    }
}

/// Two squares painted with the ink `colourant`, whose first definition is red at full tint and whose
/// second is blue; `objects` follow object 7 and `more` stands among the page's colour spaces.
fn red_and_blue(target: Target, colourant: &str, more: &str, objects: Vec<String>) -> Vec<u8> {
    let rgb = "[/CalRGB << /WhitePoint [0.9505 1.0 1.089] >>]";
    let ink = |full: &str| {
        format!(
            "[/Separation /{colourant} {rgb} << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [{full}] \
             /N 1 >>]"
        )
    };
    let mut held = vec![ink("1 0 0"), ink("0 0 1")];
    held.extend(objects);
    let content = b"/CS0 cs 1 sc 20 20 40 40 re f\n/CS1 cs 1 sc 80 20 40 40 re f\n".to_vec();
    Conforming {
        resources: format!("/ColorSpace << /CS0 6 0 R /CS1 7 0 R {more} >>"),
        objects: held,
        contents: Some((format!("/Length {}", content.len()), content)),
        ..shell(target)
    }
    .build()
}

/// The first page's colour space `name`, resolved.
fn space(document: &Document, name: &str) -> Vec<Object> {
    let page = pdf_model::Pages::new(document).get(0).expect("a page");
    let resources = document.get_key(&page.dict, "Resources");
    let spaces = document.get_key(resources.as_dict().expect("a dictionary"), "ColorSpace");
    document
        .get_key(spaces.as_dict().expect("a dictionary"), name)
        .as_array()
        .expect("a colour space")
        .iter()
        .map(|item| document.resolve(item))
        .collect()
}

fn name_of(value: &Object) -> String {
    let name = value.as_name().expect("a name");
    String::from_utf8(name.as_bytes().to_vec()).expect("UTF-8")
}

fn converted(source: &[u8], profile: &str, target: Target) -> (Converted, Document, Vec<u8>) {
    let (report, output) = convert_with_plan(source, &shipped(profile, target));
    let output = output.unwrap_or_else(|| panic!("{profile}: {}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(
        held.verdict(),
        Verdict::Conforms,
        "{profile}: {}",
        held.render()
    );
    let document = Document::open(output.clone()).expect("it opens");
    (report, document, output)
}

#[test]
fn two_definitions_of_one_ink_keep_their_colours_under_two_names() {
    for target in TARGETS {
        let source = red_and_blue(target, "Spot", "", Vec::new());
        assert!(
            holds(&source, target)
                .failures()
                .any(|judgement| judgement.id == ROW)
        );
        let before = drawn(&source);
        for profile in PROFILES {
            let (report, document, output) = converted(&source, profile, target);
            assert_eq!(name_of(&space(&document, "CS0")[1]), "Spot", "{profile}");
            assert_eq!(
                name_of(&space(&document, "CS1")[1]),
                "Spot (2)",
                "{profile}"
            );
            assert_eq!(largest_difference(&before, &drawn(&output)), 0, "{profile}");
            let report = conversion(&report);
            assert!(report.photographed.is_empty(), "{profile}");
            assert_eq!(report.inks_renamed.len(), 1, "{profile}");
            assert!(
                report.inks_renamed[0].contains("Spot (2)"),
                "{:?}",
                report.inks_renamed
            );
            let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
            assert!(
                packet.contains("Spot (2)"),
                "{profile}: the history names it"
            );
        }
    }
}

#[test]
fn a_device_n_space_follows_the_name_its_own_colorants_give_the_ink() {
    // ISO 32000-2 Table 70's `Colorants` and Table 72's hints are keyed by the names of the array, so a
    // space whose entry is the second definition is given that definition's name in all of them. The
    // resource named as the ink is stays: Table 34 makes it a name of the page's own.
    for target in TARGETS {
        let more = "/Spot 7 0 R /CS2 8 0 R";
        let rgb = "[/CalRGB << /WhitePoint [0.9505 1.0 1.089] >>]";
        let source = red_and_blue(
            target,
            "Spot",
            more,
            vec![
                format!(
                    "[/DeviceN [/Spot] {rgb} << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >> \
                     9 0 R]"
                ),
                "<< /Colorants 10 0 R /MixingHints << /Solidities << /Spot 0.5 >> /PrintingOrder [/Spot] >> >>"
                    .to_owned(),
                "<< /Spot 7 0 R >>".to_owned(),
            ],
        );
        let (_, document, output) = converted(&source, "as-shown", target);
        assert_eq!(largest_difference(&drawn(&source), &drawn(&output)), 0);
        assert_eq!(name_of(&space(&document, "Spot")[1]), "Spot (2)");
        let devicen = space(&document, "CS2");
        let names = devicen[1].as_array().expect("names");
        assert_eq!(name_of(&names[0]), "Spot (2)");
        let attributes = devicen[4].as_dict().expect("attributes");
        let colorants = document.get_key(attributes, "Colorants");
        let colorants = colorants.as_dict().expect("a dictionary");
        assert!(colorants.get("Spot").is_none());
        let entry = document.get_key(colorants, "Spot (2)");
        assert_eq!(
            name_of(&document.resolve(&entry.as_array().expect("an array")[1])),
            "Spot (2)"
        );
        let hints = document.get_key(attributes, "MixingHints");
        let hints = hints.as_dict().expect("a dictionary");
        assert_eq!(
            name_of(
                &document
                    .get_key(hints, "PrintingOrder")
                    .as_array()
                    .expect("an array")[0]
            ),
            "Spot (2)"
        );
        let solidities = document.get_key(hints, "Solidities");
        assert!(
            solidities
                .as_dict()
                .expect("a dictionary")
                .get("Spot (2)")
                .is_some()
        );
    }
}

#[test]
fn a_name_whose_definition_no_processor_reads_is_given_one_and_loses_nothing() {
    // §8.6.6.4 of `All` and `None`: a processor ignores the alternate space and the tint transform.
    for colourant in ["All", "None"] {
        for target in TARGETS {
            let source = red_and_blue(target, colourant, "", Vec::new());
            for profile in ["refuse-any-loss", "as-shown"] {
                let (report, document, output) = converted(&source, profile, target);
                assert_eq!(
                    decision(&report, ROW),
                    Decision::Mechanical(Rewrite::InkRenamed)
                );
                assert_eq!(name_of(&space(&document, "CS1")[1]), colourant);
                assert_eq!(largest_difference(&drawn(&source), &drawn(&output)), 0);
            }
        }
    }
}

#[test]
fn a_conversion_told_nothing_stops_and_names_both_answers() {
    for target in TARGETS {
        let source = red_and_blue(target, "Spot", "", Vec::new());
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none());
        let lost = Losses::one(Loss::InkRenamed);
        assert!(
            matches!(decision(&report, ROW), Decision::Unauthorised { losses, .. } if losses == lost),
            "{:?}",
            decision(&report, ROW)
        );
        let said = conversion(&report).render();
        assert!(said.contains("\"first\" or \"most-used\""), "{said}");
    }
}
