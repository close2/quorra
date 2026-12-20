//! A bound that cuts a page's accessibility answer is part of the answer (ADR 8974).
//!
//! ISO 32000-2 §14.7.2 sets no limit on a structure tree's depth or an element's fan-out, so each
//! bound the walk applies is this reader's own, and a page read up to one is a prefix of what the
//! author stated. Each fixture below meets one bound, and `PageStructure::cut` names it.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "small fixed fixtures whose failure must be loud, and exact xref offsets"
)]
use std::fmt::Write as _;

use pdf_render::Rasterizer;
use viewer_core::{
    Answer, Command, DocumentId, Event, PageStructure, Query, Rendered, StructureCut, Tagging,
    Viewer,
};

/// A one-page tagged document: the page's content stream, whether the page states
/// `/StructParents 0`, the structure tree root's `/K`, and the objects from number 7 on.
///
/// Objects 1 to 6 are the catalog, the page tree, the page, its content, its font and the
/// structure tree root; a fixture's own elements start at 7.
fn tagged(content: &str, keyed: bool, root_kids: &str, objects: &[String]) -> Vec<u8> {
    let key = if keyed { "/StructParents 0" } else { "" };
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] \
             /Resources << /Font << /F1 5 0 R >> >> {key} /Contents 4 0 R >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Type /StructTreeRoot /K {root_kids} /ParentTree 100 0 R >>"),
    ];
    bodies.extend(objects.iter().cloned());
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(bytes.len());
        let _ = write!(bytes, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = bytes.len();
    let size = offsets.len() + 1;
    let _ = writeln!(bytes, "xref\n0 {size}");
    bytes.push_str("0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    bytes.into_bytes()
}

/// `count` marked-content sequences numbered from 0, each drawing one character.
fn sequences(count: usize) -> String {
    let mut content = String::from("BT /F1 12 Tf 10 50 Td ");
    for mcid in 0..count {
        let _ = write!(content, "/P << /MCID {mcid} >> BDC (x) Tj EMC ");
    }
    content.push_str("ET");
    content
}

/// The document opened, its page drawn on the processor, and the page's structure answer.
fn answered(bytes: Vec<u8>) -> PageStructure {
    let mut viewer = Viewer::new(800, 600, 1.0);
    let events: Vec<Event> = viewer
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
        .expect("the page asks to be drawn");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU draws the page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the accessibility tree");
    };
    pages.into_iter().next().expect("one page is shown")
}

/// A `Sect` holding 9000 paragraphs, each with a sequence on the page: the walk stops at
/// `StructureCut::NODES` elements and says so, so the prefix it answers is not taken for the page.
#[test]
fn a_page_past_the_node_bound_says_it_was_read_in_part() {
    let paragraphs: Vec<String> = (0..9000)
        .map(|mcid| format!("<< /Type /StructElem /S /P /Pg 3 0 R /K {mcid} >>"))
        .collect();
    let sect = format!(
        "<< /Type /StructElem /S /Sect /P 6 0 R /Pg 3 0 R /K [{}] >>",
        paragraphs.join(" ")
    );
    let page = answered(tagged(&sequences(9000), false, "[7 0 R]", &[sect]));
    assert_eq!(page.tagging, Tagging::Reached);
    assert!(
        page.nodes.len() <= StructureCut::NODES,
        "{}",
        page.nodes.len()
    );
    assert_eq!(
        page.cut,
        StructureCut {
            nodes: true,
            ..StructureCut::default()
        }
    );
}

/// A chain of 70 `Div`s with a paragraph at the bottom: the elements below
/// `StructureCut::DEPTH` are not read, and the answer says so.
#[test]
fn a_tree_deeper_than_the_bound_says_so() {
    let mut nested = "<< /Type /StructElem /S /P /Pg 3 0 R /K 0 >>".to_owned();
    for _ in 0..70 {
        nested = format!("<< /Type /StructElem /S /Div /Pg 3 0 R /K [{nested}] >>");
    }
    let top = format!("<< /Type /StructElem /S /Sect /P 6 0 R /Pg 3 0 R /K [{nested}] >>");
    let page = answered(tagged(&sequences(1), false, "[7 0 R]", &[top]));
    assert!(
        page.nodes.iter().all(|node| node.role != "P"),
        "the paragraph is below the bound"
    );
    assert_eq!(
        page.cut,
        StructureCut {
            depth: true,
            ..StructureCut::default()
        }
    );
}

/// A paragraph whose `/K` names 65 537 sequences: `pdf_model` reads 65 536 children of one array,
/// and the cut it answers reaches the page's answer.
#[test]
fn an_element_wider_than_the_reader_says_so() {
    let wide = format!(
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [{}] >>",
        vec!["0"; 65_537].join(" ")
    );
    let page = answered(tagged(&sequences(1), false, "[7 0 R]", &[wide]));
    assert!(page.nodes.iter().any(|node| node.role == "P"));
    assert_eq!(
        page.cut,
        StructureCut {
            children: true,
            ..StructureCut::default()
        }
    );
}

/// The parent tree names a paragraph the root's `/K` does not lead to, so the document's two
/// statements about its tree disagree: the page is read from the whole tree, and the answer says it
/// was recovered rather than read from the page's own subtree.
#[test]
fn a_disagreement_between_the_two_chains_is_said_as_a_recovery() {
    let objects = [
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 1 >>".to_owned(),
    ];
    let mut bytes_objects = objects.to_vec();
    // Object 100 is the parent tree the root names; the objects between are padding nothing reads.
    for _ in 9..100 {
        bytes_objects.push("null".to_owned());
    }
    bytes_objects.push("<< /Nums [0 [8 0 R 8 0 R]] >>".to_owned());
    let page = answered(tagged(&sequences(2), true, "[7 0 R]", &bytes_objects));
    assert!(page.nodes.iter().any(|node| node.role == "P"));
    assert_eq!(
        page.cut,
        StructureCut {
            recovered: true,
            ..StructureCut::default()
        }
    );
}

/// The positive control: a page whose parent tree and `/K` agree, inside every bound, is read
/// whole and says nothing.
#[test]
fn a_page_inside_every_bound_is_read_whole() {
    let mut objects = vec!["<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned()];
    for _ in 8..100 {
        objects.push("null".to_owned());
    }
    objects.push("<< /Nums [0 [7 0 R]] >>".to_owned());
    let page = answered(tagged(&sequences(1), true, "[7 0 R]", &objects));
    assert!(page.nodes.iter().any(|node| node.role == "P"));
    assert!(page.cut.is_whole(), "{:?}", page.cut);
}
