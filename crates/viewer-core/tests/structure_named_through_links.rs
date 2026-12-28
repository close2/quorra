//! A structure tree whose references lead through an object that is itself only a reference is the
//! tree it is without them (review 3364's N02, ADR 10663).
//!
//! ISO 32000-2 §7.3.10: "Any object in a PDF file may be labelled as an indirect object", and an
//! indirect reference is an object. So `108 0 R`, where object 108 is `8 0 R`, names object 8 in
//! every entry that names it, and a screen reader is told the same of both files.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::panic,
    reason = "exact-xref fixture and accessibility assertions"
)]

use std::fmt::Write as _;

use pdf_render::Rasterizer;
use viewer_core::{Answer, Command, DocumentId, Query, Viewer};

/// How many objects the fixture holds; the object that leads to object `n` is `n + 100`.
const OBJECTS: usize = 14;

/// The kinds of entry the fixture states a reference in, each written `@<kind><object>@` below.
const KINDS: [&str; 9] = [
    "K",   // Table 355's kids, and the root's
    "P",   // Table 355's parent
    "Pg",  // Tables 355, 357 and 358's page
    "Obj", // Table 358's object
    "Stm", // Table 357's stream
    "T",   // §14.7.5.4's parent tree
    "A",   // Table 31's annotations
    "X",   // Table 34's external objects
    "Own", // Table 357's stream owner
];

/// A tagged page of a paragraph on the page, one that is a whole form, one inside a form, and a
/// link; every reference of the kinds in `linked` leads through a second object.
fn document(linked: &[&str]) -> Vec<u8> {
    let form = |entries: &str, drawn: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 300 100] {entries} \
             /Resources << /Font << /F1 5 0 R >> >> /Length {} >>\nstream\n{drawn}\nendstream",
            drawn.len() + 1
        )
    };
    let content = "/P <</MCID 0>> BDC BT /F1 12 Tf 10 80 Td (Page) Tj ET EMC /Fm1 Do /Fm2 Do";
    let objects: [String; OBJECTS] = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] /Annots [@A14@] /Tabs /S \
         /Resources << /Font << /F1 5 0 R >> /XObject << /Fm1 @X12@ /Fm2 @X13@ >> >> \
         /Contents 4 0 R /StructParents 0 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /StructTreeRoot /K @K7@ /ParentTreeNextKey 4 /ParentTree << /Nums \
         [0 [@T8@] 1 @T9@ 2 [@T10@] 3 @T11@] >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Sect /P 6 0 R /Lang (de) /K [@K8@ @K9@ @K10@ @K11@] >>"
            .to_owned(),
        "<< /Type /StructElem /S /P /P @P7@ /Pg @Pg3@ /K 0 >>".to_owned(),
        "<< /Type /StructElem /S /P /P @P7@ /K << /Type /OBJR /Obj @Obj12@ /Pg @Pg3@ >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /P /P @P7@ \
         /K << /Type /MCR /MCID 0 /Pg @Pg3@ /Stm @Stm13@ /StmOwn @Own13@ >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Link /P @P7@ /K << /Type /OBJR /Obj @Obj14@ /Pg @Pg3@ >> >>"
            .to_owned(),
        form("/StructParent 1", "BT /F1 12 Tf 10 50 Td (Whole) Tj ET"),
        form(
            "/StructParents 2",
            "/P <</MCID 0>> BDC BT /F1 12 Tf 10 20 Td (Within) Tj ET EMC",
        ),
        "<< /Type /Annot /Subtype /Link /Rect [100 10 200 30] /Border [0 0 0] /Contents (Out) \
         /StructParent 3 /A << /S /URI /URI (https://example.org/) >> >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = std::collections::BTreeMap::new();
    for (index, body) in objects.iter().enumerate() {
        let mut body = body.clone();
        for kind in KINDS {
            for object in 1..=OBJECTS {
                let names = object + if linked.contains(&kind) { 100 } else { 0 };
                body = body.replace(&format!("@{kind}{object}@"), &format!("{names} 0 R"));
            }
        }
        assert!(!body.contains('@'), "every reference is written: {body}");
        offsets.insert(index + 1, out.len());
        let _ = writeln!(out, "{} 0 obj\n{body}\nendobj", index + 1);
    }
    for object in 1..=OBJECTS {
        offsets.insert(object + 100, out.len());
        let _ = writeln!(out, "{} 0 obj\n{object} 0 R\nendobj", object + 100);
    }
    let xref_at = out.len();
    let size = 101 + OBJECTS;
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for number in 1..size {
        let _ = match offsets.get(&number) {
            Some(offset) => writeln!(out, "{offset:010} 00000 n "),
            None => writeln!(out, "0000000000 65535 f "),
        };
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Everything the page's accessibility nodes state, an annotation named by its own object.
fn told(bytes: Vec<u8>) -> Vec<String> {
    let mut viewer = Viewer::new(800, 600, 1.0);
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
            viewer_core::Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("opening the document requests a render");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("CPU render");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: viewer_core::Rendered::Raster(raster),
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers with an accessibility tree");
    };
    pages
        .iter()
        .flat_map(|page| page.nodes.iter())
        .map(|node| format!("{node:?}").replace("number: 114", "number: 14"))
        .collect()
}

#[test]
fn a_reference_that_leads_through_another_names_the_same_element_page_and_object() {
    let stated = told(document(&[]));
    for spoken in ["Page", "Whole", "Within", "Out", "number: 14"] {
        assert!(
            stated.iter().any(|node| node.contains(spoken)),
            "the control speaks {spoken}: {stated:#?}"
        );
    }
    let mut each: Vec<Vec<&str>> = KINDS.iter().map(|kind| vec![*kind]).collect();
    each.push(KINDS.to_vec());
    let differ: Vec<_> = each
        .into_iter()
        .map(|linked| (told(document(&linked)), linked))
        .filter(|(told, _)| *told != stated)
        .collect();
    assert!(
        differ.is_empty(),
        "read otherwise through a link: {differ:#?}, and not {stated:#?}"
    );
}

/// The tab order of `/Tabs /S`, the reading order and the elements the page's own route names.
#[test]
fn the_page_s_own_answers_are_the_same_through_a_link() {
    let answers = |linked: &[&str]| {
        let document = pdf_syntax::Document::open(document(linked)).expect("the fixture opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("one page");
        let id = page.id.expect("the page is an object");
        let tree = pdf_model::structure::Tree::of(&document).expect("a structure tree");
        let read = pdf_model::interpret(&document, &page);
        let view = pdf_model::view::ViewState::of(&document);
        (
            tree.elements_on_page(&document, &page.dict),
            tree.logical_text(&document, id, &read),
            pdf_model::tab_order::order(&document, &view, &page, page.id)
                .into_iter()
                .map(|id| document.place_of(id).0)
                .collect::<Vec<_>>(),
        )
    };
    let stated = answers(&[]);
    let text = stated.1.clone().expect("the whole tree is walked");
    assert!(
        text.contains("Whole") && text.contains("Within"),
        "{text:?}"
    );
    for kind in KINDS {
        assert_eq!(answers(&[kind]), stated, "/{kind} through a link");
    }
    assert_eq!(answers(&KINDS), stated, "every entry through a link");
}
