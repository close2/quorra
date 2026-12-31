//! What a PDF 2.0 source holds past ISO 32000-1, at PDF/A-2, where no older answer reaches it: a
//! key is kept at the loss `later-construct` (ADR 11581), and a destination naming a structure
//! element is written as the one on its page (ADR 11583).

use super::*;

const HEADER: &str = "file-structure/file-header";
const TARGET: Target = Target::Two(Level::B);

/// A PDF 2.0 source that meets PDF/A-2b but for what `page` and `objects` add.
fn source(page: &str, catalog: &str, objects: &[&str]) -> Vec<u8> {
    Conforming {
        header: Some("%PDF-2.0"),
        page: page.to_owned(),
        catalog: catalog.to_owned(),
        objects: objects.iter().map(|&object| object.to_owned()).collect(),
        ..Conforming::part_two()
    }
    .build()
}

fn granted() -> Authorisations {
    Authorisations {
        later_construct: true,
        ..Authorisations::default()
    }
}

#[test]
fn a_key_no_other_answer_reaches_is_kept_where_the_loss_is_granted() {
    // ISO 32000-2 Table 166: /BM and /Lang of an annotation are PDF 2.0's.
    let source = source(
        "/Annots [6 0 R]",
        "",
        &[
            "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 4 /BM /Multiply /Lang (en) \
             /AP << /N 7 0 R >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream",
        ],
    );
    let (report, output) = convert(&source, TARGET, Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, HEADER),
        Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::LaterConstruct)
    ));
    let (report, output) = convert(&source, TARGET, granted());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(output.windows(13).any(|window| window == b"/BM /Multiply"));
    for_verapdf("later-key-kept.pdf", &output);
    let document = Document::open(output).expect("it opens");
    assert!(the_packet_of(&document).contains("later-construct"));
}

#[test]
fn a_destination_naming_a_structure_element_names_its_page() {
    // ISO 32000-2 §12.3.2.3: the element identifies the page, and the view is the array's own. The
    // element that says no page is on the document's first.
    let source = source(
        "/Annots [6 0 R 9 0 R]",
        "/StructTreeRoot 7 0 R /MarkInfo << /Marked true >>",
        &[
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /F 4 /Dest [8 0 R /XYZ 1 2 0] >>",
            "<< /Type /StructTreeRoot /K [8 0 R 10 0 R] >>",
            "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R >>",
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /F 4 \
             /A << /S /GoTo /D [10 0 R /Fit] >> >>",
            "<< /Type /StructElem /S /P /P 7 0 R >>",
        ],
    );
    let (report, output) = convert(&source, TARGET, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for_verapdf("structure-destination.pdf", &output);
    let document = Document::open(output).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("a page");
    let annotations = pdf_model::page_annots(&document, &page.dict);
    let annotations = annotations.as_array().expect("both links");
    let named: Vec<pdf_syntax::Object> = annotations
        .iter()
        .map(|link| {
            let link = document.resolve(link);
            let link = link.as_dict().expect("a link");
            let action = document.get_key(link, "A");
            let stated = action.as_dict().map_or_else(
                || document.get_key(link, "Dest"),
                |action| document.get_key(action, "D"),
            );
            stated.as_array().expect("an array")[0].clone()
        })
        .collect();
    let id = pdf_syntax::Object::Reference(page.id.expect("an object"));
    assert_eq!(named, [id.clone(), id]);
}
