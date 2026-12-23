//! An archival conversion of a document claiming PDF/UA: what it does to the structure tree where
//! it removes annotations, and what it says of the claim where it photographs a page (review 2505's
//! P09 and P10, `doc/todo/81`).
//!
//! Each input states ISO 14289-1's identification beside the target's own (ISO 14289-1 clause 5),
//! and `dc:title` (part 1 section 7.1). The structure is ISO 32000-2 §14.7's: elements naming
//! content by marked-content identifier and annotations by object reference (§14.7.5.3), and the
//! parent tree (§14.7.5.4) leading each back.

use super::*;
use pdf_model::pdfua::{self, Claim, Settlement, Unshown};
use pdf_syntax::object::{Dictionary, Object};

/// `identification(target)` with ISO 14289-1's identification and a `dc:title` beside it.
fn claiming_part_one(target: Target) -> String {
    identification(target).replacen(
        "xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">",
        "xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<pdfuaid:part>1</pdfuaid:part>\n\
         <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Links</rdf:li></rdf:Alt></dc:title>",
        1,
    )
}

/// One page drawing a line tagged `Figure`, with three `Link` annotations: object 9 hidden
/// (`/F 2`), object 10 printed, object 14 never viewed (`/F 32`). The hidden one is the only
/// content of the `Link` element 12; the one never viewed shares the element 13 with the printed
/// one. Each annotation's `/StructParent` keys the parent tree's entry for its element.
fn three_links(target: Target) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        target,
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en) \
                  /ViewerPreferences << /DisplayDocTitle true >>"
            .to_owned(),
        page: "/StructParents 0 /Tabs /S /Annots [9 0 R 10 0 R 14 0 R]".to_owned(),
        contents: Some((
            String::new(),
            b"/Figure << /MCID 0 >> BDC 0 G 20 20 m 180 180 l S EMC".to_vec(),
        )),
        objects: vec![
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R /ParentTreeNextKey 4 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 6 0 R /K [11 0 R 12 0 R 13 0 R] >>".to_owned(),
            "<< /Nums [0 [11 0 R] 1 12 0 R 2 13 0 R 3 13 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Link /Rect [10 10 50 50] /F 2 /StructParent 1 \
             /Contents (Hidden) /Border [0 0 0] >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Link /Rect [60 60 90 90] /F 4 /StructParent 2 \
             /Contents (Shown) /Border [0 0 0] >>"
                .to_owned(),
            "<< /Type /StructElem /S /Figure /P 7 0 R /Pg 3 0 R /Alt (A line) /K 0 >>".to_owned(),
            "<< /Type /StructElem /S /Link /P 7 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 9 0 R >> >>"
                .to_owned(),
            "<< /Type /StructElem /S /Link /P 7 0 R /Pg 3 0 R /K [<< /Type /OBJR /Obj 10 0 R >> \
             << /Type /OBJR /Obj 14 0 R >>] >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Link /Rect [100 100 120 120] /F 32 /StructParent 3 \
             /Contents (Never viewed) /Border [0 0 0] >>"
                .to_owned(),
        ],
        metadata: Packet::Stated(claiming_part_one(target)),
        ..base
    }
    .build()
}

/// The items of an element's `/K`, each resolved.
fn kids(document: &Document, element: &Dictionary) -> Vec<Object> {
    match document.get_key(element, "K") {
        Object::Array(items) => items.iter().map(|item| document.resolve(item)).collect(),
        Object::Null => Vec::new(),
        single => vec![document.resolve(&single)],
    }
}

/// The annotation an object reference names, by its `/Contents`.
fn named(document: &Document, reference: &Object) -> Option<String> {
    let reference = reference.as_dict()?;
    let annotation = document.resolve(reference.get("Obj")?);
    let contents = document.get_key(annotation.as_dict()?, "Contents");
    Some(String::from_utf8_lossy(contents.as_string()?).into_owned())
}

/// 2505-P10: ISO 32000-2 Table 358 makes an object reference's `/Obj` "\[t]he referenced object",
/// so an annotation the archive removes from its page takes its object reference out of the tree,
/// the element that held nothing else, and its parent-tree entry; ISO 14289-1 section 7.18.1 then
/// reads the tree of what the page still shows.
#[test]
fn an_annotation_the_archive_removes_leaves_the_structure_tree_with_it() {
    let target = Target::Two(Level::B);
    let source = three_links(target);
    let (report, output) = convert(
        &source,
        target,
        Authorisations {
            hidden_annotation: true,
            ..Authorisations::default()
        },
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // veraPDF reads the output as evidence outside the tree, never as the test's verdict.
    if let Some(directory) = std::env::var_os("PDF_UA_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("three-links-2b.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = held.catalog().expect("a catalog");
    let root = held.resolve(&held.get_key(&catalog, "StructTreeRoot"));
    let root = root.as_dict().expect("the structure tree is kept");
    let document_element = held.resolve(&held.get_key(root, "K"));
    let elements = kids(&held, document_element.as_dict().expect("an element"));
    let types: Vec<String> = elements
        .iter()
        .map(|element| {
            let element = element.as_dict().expect("an element");
            String::from_utf8_lossy(
                held.get_key(element, "S")
                    .as_name()
                    .expect("a type")
                    .as_bytes(),
            )
            .into_owned()
        })
        .collect();
    assert_eq!(types, ["Figure", "Link"], "the emptied Link element went");
    let link = elements[1].as_dict().expect("an element");
    let shown: Vec<Option<String>> = kids(&held, link)
        .iter()
        .map(|item| named(&held, item))
        .collect();
    assert_eq!(shown, [Some("Shown".to_owned())]);
    // The parent tree keeps the keys of what is still drawn: the page's and the shown link's.
    let parents = held.resolve(&held.get_key(root, "ParentTree"));
    let Object::Array(numbers) = held.get_key(parents.as_dict().expect("a parent tree"), "Nums")
    else {
        panic!("the parent tree is one leaf, as the source's was");
    };
    let keys: Vec<i64> = numbers
        .iter()
        .step_by(2)
        .filter_map(Object::as_integer)
        .collect();
    assert_eq!(keys, [0, 2]);
    // Every rewrite the conversion made is neutral to the part, so the claim stays and is met.
    let claim = Claim::of(&held).expect("the claim is kept");
    assert_eq!(pdfua::check(&held, &claim), Vec::new());
    assert!(matches!(
        report.report.accessibility[0].settlement,
        Settlement::Kept(_)
    ));
}

/// 2505-P09: a photographed page's text is stated nowhere in the file (the page is photographed
/// only where no reader can name it), so no alternate description of the photograph can be
/// written without inventing it, and the elements that named the page's content are gone (ISO
/// 14289-1 section 7.1, section 7.3). The claim goes, and the loss names the photograph.
#[test]
fn a_photographed_page_takes_the_claim_and_names_the_photograph() {
    let target = Target::Two(Level::B);
    let source =
        photographed::tagged_with_a_fault(target, Packet::Stated(claiming_part_one(target)));
    let (report, output) =
        convert_with_plan(&source, &photographed::printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(conversion(&report).photographed.len(), 1);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(Claim::of(&held), None, "the claim is not carried");
    let Settlement::Removed { because, .. } = &report.report.accessibility[0].settlement else {
        panic!("{:?}", report.report.accessibility);
    };
    assert!(because.contains(&Unshown::PagePhotographed), "{because:?}");
}

/// A symbolic `TrueType` font stating `/WinAnsiEncoding`, object 10 with its descriptor 11, which
/// ISO 19005-2 section 6.2.11.6 does not admit, and neither does ISO 14289-1 section 7.21.6.
/// `shown` names the codes a page shows in it; with none, only the form's `/DR` names it, as a
/// face for fields nobody has typed in. A shown font embeds a program (object 13) and states a
/// `/ToUnicode` (object 12) mapping each code it shows.
fn tagged_with_a_symbolic_font(target: Target, shown: bool) -> Vec<u8> {
    let (resources, contents, element, font, program, to_unicode) = if shown {
        let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
/CMapName /Shown def 1 begincodespacerange <00> <FF> endcodespacerange \
2 beginbfchar <41> <0041> <42> <0042> endbfchar endcmap CMapName currentdict /CMap \
defineresource pop end end";
        (
            "/Font << /F2 10 0 R >>",
            b"/P << /MCID 0 >> BDC BT /F2 12 Tf 10 100 Td (AB) Tj ET EMC".to_vec(),
            "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K 0 >>",
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
             /LastChar 66 /Widths [667 667] /FontDescriptor 11 0 R /Encoding /WinAnsiEncoding \
             /ToUnicode 12 0 R >>",
            "/FontFile2 13 0 R ",
            vec![stream(&format!("/Length {}", cmap.len()), cmap), {
                let program = truetype_cmap::liberation_without_a_unicode_subtable();
                stream(&format!("/Length {}", program.len()), &program)
            }],
        )
    } else {
        (
            "",
            b"/Figure << /MCID 0 >> BDC 0 G 20 20 m 180 180 l S EMC".to_vec(),
            "<< /Type /StructElem /S /Figure /P 7 0 R /Pg 3 0 R /Alt (A line) /K 0 >>",
            "<< /Type /Font /Subtype /TrueType /BaseFont /SymbolicStatingAnEncoding /FirstChar 32 \
             /LastChar 32 /Widths [500] /FontDescriptor 11 0 R /Encoding /WinAnsiEncoding >>",
            "",
            Vec::new(),
        )
    };
    let form = if shown {
        ""
    } else {
        "/AcroForm << /Fields [] /DR << /Font << /F2 10 0 R >> >> >>"
    };
    Conforming {
        target,
        catalog: format!(
            "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en) \
             /ViewerPreferences << /DisplayDocTitle true >> {form}"
        ),
        page: "/StructParents 0 /Tabs /S".to_owned(),
        resources: resources.to_owned(),
        contents: Some((String::new(), contents)),
        objects: vec![
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R /ParentTreeNextKey 1 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 6 0 R /K [9 0 R] >>".to_owned(),
            "<< /Nums [0 [9 0 R]] >>".to_owned(),
            element.to_owned(),
            font.to_owned(),
            format!(
                "<< /Type /FontDescriptor /FontName /SymbolicStatingAnEncoding /Flags 4 /FontBBox \
                 [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
                 /StemV 80 {program}>>"
            ),
        ],
        binary_objects: to_unicode,
        metadata: Packet::Stated(claiming_part_one(target)),
        ..Conforming::part_two()
    }
    .build()
}

/// The row the symbolic font fails.
const STATES_AN_ENCODING: &str = "fonts/symbolic-truetype-states-no-encoding";

/// ISO 14289-1 section 7.21.6 and ISO 14289-2 section 8.4.5.7 each say "Symbolic TrueType fonts
/// shall not contain an Encoding entry in the font dictionary", and `pdfua::check` reads that over
/// every font beneath a page, so a document meeting its part states such an entry only on a font
/// no page names: here the form's `/DR` face. No operator shows a code in it, and ISO 32000-2
/// §9.10.2's methods each map a character code, so the removal changes no text's Unicode value
/// and the claim crosses at each PDF/A-2 level (ADR 8966). At level U the removal also writes the
/// map the removed encoding stated (ADR 4917); the font is still one no page names.
#[test]
fn a_symbolic_font_only_the_form_names_loses_its_encoding_and_the_claim_stays() {
    for target in [
        Target::Two(Level::B),
        Target::Two(Level::U),
        Target::Two(Level::A),
    ] {
        let source = tagged_with_a_symbolic_font(target, false);
        let read = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
        let claim = Claim::of(&read).expect("the fixture claims part 1");
        assert_eq!(pdfua::check(&read, &claim), Vec::new(), "{target:?}");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, STATES_AN_ENCODING),
            Decision::Mechanical(Rewrite::SymbolicTrueTypeEncodingRemoved),
            "{target:?}"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        assert_eq!(Claim::of(&held), Some(claim), "{target:?}");
        assert!(
            matches!(
                report.report.accessibility[0].settlement,
                Settlement::Kept(_)
            ),
            "{target:?}: {:?}",
            report.report.accessibility
        );
    }
}

/// The other way: a page shows the symbolic font, and its `/ToUnicode` maps every code shown, so
/// §9.10.2's first method answers before the encoding and the removal would change no value. But
/// the source states the `/Encoding` ISO 14289-1 section 7.21.6 forbids on a font the part reads,
/// so it does not meet its part, and the claim goes over that finding; the removal is named
/// beside it, since for such a document the reading of ADR 8966 does not hold.
#[test]
fn a_shown_symbolic_font_stating_an_encoding_takes_the_claim_with_the_part_unmet() {
    let target = Target::Two(Level::B);
    let source = tagged_with_a_symbolic_font(target, true);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, STATES_AN_ENCODING),
        Decision::Mechanical(Rewrite::SymbolicTrueTypeEncodingRemoved)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(Claim::of(&held), None, "the claim is not carried");
    let Settlement::Removed { because, .. } = &report.report.accessibility[0].settlement else {
        panic!("{:?}", report.report.accessibility);
    };
    let Some(Unshown::PartNotMet(shortfall)) = because.first() else {
        panic!("{because:?}");
    };
    assert!(
        shortfall.unmet().iter().any(|unmet| matches!(
            unmet,
            pdfua::Unmet::Font {
                rule: pdfua::FontRule::SymbolicEncoding,
                ..
            }
        )),
        "{shortfall:?}"
    );
    assert!(
        because.iter().any(|reason| matches!(
            reason,
            Unshown::ArchivalRewrite {
                rewrite: "symbolic-truetype-encoding-removed",
                ..
            }
        )),
        "{because:?}"
    );
}

/// A tagged document claiming ISO 14289-1 with one `Sound` annotation, object 6, which ISO
/// 19005-2 section 6.3.1 does not admit, drawing the producer's form, object 7, and tagged as ISO
/// 14289-1 section 7.18.1 asks: an `Annot` element, object 11, names it, and it states `/Contents`.
fn tagged_with_a_sound(target: Target) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    Conforming {
        target,
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 8 0 R /Lang (en) \
                  /ViewerPreferences << /DisplayDocTitle true >>"
            .to_owned(),
        page: "/StructParents 0 /Tabs /S /Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> \
             /StructParent 1 /Contents (A sound) >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks,
            ),
            b"<< /Type /StructTreeRoot /K [9 0 R] /ParentTree 10 0 R /ParentTreeNextKey 2 >>"
                .to_vec(),
            b"<< /Type /StructElem /S /Document /P 8 0 R /K [11 0 R] >>".to_vec(),
            b"<< /Nums [0 [] 1 11 0 R] >>".to_vec(),
            b"<< /Type /StructElem /S /Annot /P 9 0 R /Pg 3 0 R /Alt (A sound) \
              /K << /Type /OBJR /Obj 6 0 R >> >>"
                .to_vec(),
        ],
        metadata: Packet::Stated(claiming_part_one(target)),
        ..Conforming::part_two()
    }
    .build()
}

/// `at-least-a-scan` keeps a forbidden annotation's marks in a tagged document on an appended page
/// that the structure tree does not describe (`doc/questions/A2596`, ADR 3509), so a reader of the
/// tree no longer meets the whole page's content (ISO 14289-1 section 7.1): the claim goes, and the
/// report names the appended page as the reason.
#[test]
fn a_tagged_documents_marks_kept_by_as_if_printed_take_the_claim() {
    let target = Target::Two(Level::B);
    let source = tagged_with_a_sound(target);
    let text = pdf_archive_convert::profiles::named("at-least-a-scan")
        .expect("shipped")
        .text;
    let mut plan = plan_from(text, target);
    plan.authorised = pdf_archive_convert::Configuration::read(text, target)
        .expect("it reads")
        .authorisations(target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(Claim::of(&held), None, "the claim is not carried");
    let Settlement::Removed { because, .. } = &report.report.accessibility[0].settlement else {
        panic!("{:?}", report.report.accessibility);
    };
    assert!(
        because.iter().any(|reason| matches!(
            reason,
            Unshown::ArchivalRewrite {
                rewrite: "preserved-as-page",
                ..
            }
        )),
        "{because:?}"
    );
}
