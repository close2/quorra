//! What is kept of an XFA form's data when the form goes (ADR 11619).

use pdf_syntax::object::Object;

use super::a_folder_of_files::{shipped, sized, the_text_from};
use super::*;

const ROW: &str = "forms/no-xfa-key";

/// The data as its producer wrote it, a prefix declared on its own element.
const DATA: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
     <order><name>Ms Green</name><total>7</total></order></xfa:data></xfa:datasets>";

/// How the `/XFA` entry holds the form.
#[derive(Clone, Copy)]
enum Held {
    /// An array of packets, the data one of them (ISO 32000-2 §K.2).
    Packets,
    /// One stream, the data's prefix declared on the element around it.
    Whole,
    /// Packets without the data.
    Without,
}

/// A form of one field; `more` stands in its catalog.
fn form(target: Target, held: Held, more: &str) -> Vec<u8> {
    let base = if target == Target::Two(Level::B) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let template =
        "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"><subform/></template>";
    let (entry, streams) = match held {
        Held::Packets => (
            "[(template) 7 0 R (datasets) 8 0 R]",
            vec![template.to_owned(), DATA.to_owned()],
        ),
        Held::Without => ("[(template) 7 0 R]", vec![template.to_owned()]),
        Held::Whole => (
            "7 0 R",
            vec![format!(
                "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\" \
                 xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">{template}{}</xdp:xdp>",
                DATA.replace(" xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"", "")
            )],
        ),
    };
    Conforming {
        catalog: format!("/AcroForm << /Fields [6 0 R] /XFA {entry} >> {more}"),
        objects: vec!["<< /FT /Tx /T (Total) /V (7) >>".to_owned()],
        binary_objects: streams
            .iter()
            .map(|text| sized("", text.as_bytes()))
            .collect(),
        ..base
    }
    .build()
}

/// What ISO 19005-2 Annex D's tree holds under `datasets`.
fn filed(output: &[u8]) -> Option<String> {
    let document = Document::open(output.to_vec()).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let tree = document.get_key(names.as_dict()?, "XFAResources");
    let pairs = document.get_key(tree.as_dict()?, "Names");
    let [name, data] = pairs.as_array()? else {
        return None;
    };
    assert!(matches!(name, Object::String(name) if &name[..] == b"datasets"));
    let data = document.resolve(data);
    let data = document.decoded_stream_data(data.as_stream()?)?;
    Some(String::from_utf8_lossy(&data).into_owned())
}

fn pages(output: &[u8]) -> usize {
    pdf_model::Pages::new(&Document::open(output.to_vec()).expect("it opens")).len()
}

fn converted(name: &str, source: &[u8], plan: &ArchivePlan) -> (Vec<u8>, String) {
    let (report, output) = convert_with_plan(source, plan);
    let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(&report).render()));
    let held = holds(&output, plan.target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for_verapdf(&format!("xfa-{name}.pdf"), &output);
    (output, conversion(&report).render())
}

#[test]
fn the_data_of_a_form_that_goes_is_filed_where_annex_d_puts_it_at_part_two() {
    let discard = "[site.\"forms/no-xfa-key\"]\nremedy = \"discard\"\n";
    let two = plan_from(discard, Target::Two(Level::B));
    for (name, held) in [("packets", Held::Packets), ("whole", Held::Whole)] {
        let source = form(two.target, held, "");
        let (output, report) = converted(name, &source, &two);
        let data = filed(&output).expect("the data is filed");
        assert!(
            data.starts_with("<xfa:datasets")
                && data.contains("xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"")
                && data.contains("<name>Ms Green</name>"),
            "{data}"
        );
        assert!(report.contains("XFAResources"), "{report}");
        assert!(
            the_packet_of(&Document::open(output.clone()).expect("it opens"))
                .contains("XFAResources")
        );
        assert_eq!(pages(&output), 1);
    }
    // The other names of the document stay beside it.
    let source = form(
        two.target,
        Held::Packets,
        "/Names << /Dests << /Names [] >> >>",
    );
    let (output, _) = converted("beside", &source, &two);
    assert_eq!(filed(&output).as_deref(), Some(DATA));
    // Part 4 states no such place, and a form with no data has nothing to file.
    let four = plan_from(discard, Target::Four(Flavour::Plain));
    let (output, report) = converted("four", &form(four.target, Held::Packets, ""), &four);
    assert!(filed(&output).is_none() && !report.contains("XFAResources"));
    let (output, _) = converted("none", &form(two.target, Held::Without, ""), &two);
    assert!(filed(&output).is_none());
}

#[test]
fn the_data_of_a_form_nobody_here_lays_out_is_set_on_a_page() {
    let rendering = "/NeedsRendering true";
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for (profile, count) in [("at-least-a-scan", 2), ("state-every-loss", 3)] {
            let plan = shipped(profile, target);
            let source = form(target, Held::Packets, rendering);
            let name = format!("dynamic-{profile}-{}", target.to_string().replace('/', "-"));
            let (output, report) = converted(&name, &source, &plan);
            assert!(pages(&output) >= count, "{report}");
            assert!(
                report.contains("the data of this document's XFA form"),
                "{report}"
            );
            let text = the_text_from(&output, 1);
            assert!(text.contains("Ms Green"), "{text}");
            assert_eq!(filed(&output).is_some(), target == Target::Two(Level::B));
        }
        // The other three go on stopping: the form itself would be lost.
        for profile in ["as-shown", "no-data-loss", "keep-everything"] {
            let source = form(target, Held::Packets, rendering);
            assert!(
                convert_with_plan(&source, &shipped(profile, target))
                    .1
                    .is_none()
            );
        }
    }
}

#[test]
fn a_form_nobody_here_lays_out_stays_where_no_page_can_hold_its_data() {
    let target = Target::Two(Level::B);
    let source = form(target, Held::Without, "/NeedsRendering true");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
    assert!(output.is_none());
    assert!(
        matches!(decision(&report, ROW), Decision::Refused(Because::NotBuiltYet(why)) if why.contains("datasets"))
    );
}
