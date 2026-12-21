//! Table 383's flattened-field semantics must survive the public accessibility answer.
//! These are information-loss regressions, not a prescribed platform role or interaction API.
//! Each test pins the Table 383 value the answer's `print_field` carries, beside the comparison.
#![expect(
    clippy::panic,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "bounded exact-xref test fixtures and loud fixture failures"
)]

use pdf_model::structure::{Checked, FieldRole, PrintField};
use pdf_render::Rasterizer;
use render_cpu::CpuRasterizer;
use std::fmt::Write as _;
use viewer_core::{AccessibilityNode, Answer, Command, DocumentId, Event, Query, Rendered, Viewer};

fn fixture(role: &str, checked: &str, description: &str, title: &str) -> Vec<u8> {
    let marks = if checked == "on" {
        "10 10 20 20 re S 15 15 10 10 re f"
    } else {
        "10 10 20 20 re S"
    };
    let content = format!("/Form << /MCID 0 >> BDC {marks} EMC");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> /Contents 4 0 R /StructParents 0 >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /StructTreeRoot /K [6 0 R] /ParentTree 8 0 R /ParentTreeNextKey 1 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [7 0 R] >>".to_owned(),
        format!("<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R /K 0 /T ({title}) /A << /O /PrintField /Role /{role} /Checked /{checked} /Desc ({description}) >> >>"),
        "<< /Nums [0 [7 0 R]] >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 9\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 9 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

fn answer(role: &str, checked: &str, description: &str, title: &str) -> Vec<AccessibilityNode> {
    let bytes = fixture(role, checked, description, title);
    let parsed = pdf_syntax::Document::open(bytes.clone()).expect("exact fixture");
    assert!(!parsed.was_recovered());
    let page = pdf_model::Pages::new(&parsed).get(0).expect("page");
    assert!(pdf_model::interpret(&parsed, &page).is_complete());
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("render request");
    let raster = CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("CPU render");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("accessibility answer")
    };
    assert_eq!(pages.len(), 1);
    let nodes: Vec<_> = pages.into_iter().flat_map(|page| page.nodes).collect();
    assert_eq!(nodes.len(), 2, "Document and Form are both reached");
    assert_eq!(nodes[1].role, "Form");
    nodes
}

/// The Form node's Table 383 attributes as the public answer carries them.
fn print_field(nodes: &[AccessibilityNode]) -> PrintField {
    nodes[1]
        .print_field
        .clone()
        .expect("the Form element states PrintField attributes")
}

/// Table 383 as the fixture states it: `/Role`, `/Checked` and `/Desc` read by their names.
fn stated(role: FieldRole, checked: Checked, description: &str) -> PrintField {
    PrintField {
        role: Some(role),
        checked,
        description: Some(description.to_owned()),
    }
}

#[test]
fn flattened_field_title_control_reaches_the_public_answer() {
    let first = answer("cb", "off", "Agree", "first");
    assert_ne!(first, answer("cb", "off", "Agree", "second"));
    // Table 355's `/T` is "The title of the structure element", and an element whose content
    // is only paths has no text of its own for the name to be.
    assert_eq!(
        (first[1].name.as_str(), first[1].titled),
        ("first", true),
        "the element's /T is the name the public answer gives it"
    );
}

#[test]
fn flattened_field_role_is_not_lost_before_the_accessibility_consumer() {
    let check_box = answer("cb", "off", "Agree", "");
    let radio_button = answer("rb", "off", "Agree", "");
    assert_ne!(
        check_box, radio_button,
        "a check box and radio button are distinct Table 383 field identities"
    );
    assert_eq!(
        print_field(&check_box),
        stated(FieldRole::CheckBox, Checked::Off, "Agree"),
        "Table 383's `cb` is a check box"
    );
    assert_eq!(
        print_field(&radio_button),
        stated(FieldRole::RadioButton, Checked::Off, "Agree"),
        "Table 383's `rb` is a radio button"
    );
}

#[test]
fn flattened_field_checked_state_is_not_lost_before_the_accessibility_consumer() {
    let off = answer("cb", "off", "Agree", "");
    let on = answer("cb", "on", "Agree", "");
    assert_ne!(
        off, on,
        "the public answer must distinguish a checked field from an unchecked field"
    );
    assert_eq!(print_field(&off).checked, Checked::Off, "Table 383's `off`");
    assert_eq!(print_field(&on).checked, Checked::On, "Table 383's `on`");
}

#[test]
fn flattened_field_description_is_not_lost_before_the_accessibility_consumer() {
    let agree = answer("cb", "off", "Agree", "");
    let decline = answer("cb", "off", "Decline", "");
    assert_ne!(
        agree, decline,
        "the field's alternate name must reach a nonvisual consumer"
    );
    assert_eq!(
        (
            print_field(&agree).description.as_deref(),
            print_field(&decline).description.as_deref()
        ),
        (Some("Agree"), Some("Decline")),
        "Table 383's `/Desc` is the field's alternate name, carried as written"
    );
}
