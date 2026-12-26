//! What an import of form data does to a document that claims PDF/UA: the page it adds is outside
//! the structure tree, so the claim goes, and the annotation it places joins the tree of the
//! document it is placed in (ADR 10366).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that is not what it states stops the test"
)]

use std::fmt::Write as _;

use pdf_model::forms_data::FormsData;
use pdf_model::pdfua::{Settlement, Unshown};
use pdf_model::view::ViewState;
use pdf_syntax::{Dictionary, Document, Object};

/// ISO 14289-1 section 7.21.1's identification of part 1, with the title section 7.1 asks for.
const PART_1: &str = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">A title</rdf:li></rdf:Alt></dc:title></rdf:Description>\
<rdf:Description rdf:about=\"\" xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\
<pdfuaid:part>1</pdfuaid:part></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";

/// One tagged page of a document claiming part 1, whose one paragraph has parent tree key 0, and a
/// template beside it whose content is in no element.
fn claiming() -> Document {
    let content = "/P << /MCID 0 >> BDC 10 10 20 20 re f EMC";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) \
         /Names << /Templates << /Names [(stamp) 9 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Tabs /S \
         /StructParents 0 /Contents 8 0 R >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree << /Nums [0 [7 0 R]] >> \
         /ParentTreeNextKey 1 >>"
            .to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [7 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Template /MediaBox [0 0 200 200] /Resources << >> /Contents 8 0 R \
         /StructParents 0 >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::new();
    for (object, number) in objects.iter().zip(1_u32..) {
        let _ = writeln!(table, "{:010} 00000 n ", out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let at = out.len();
    let _ = write!(
        out,
        "xref\n0 10\n0000000000 65535 f \n{table}trailer\n<< /Size 10 /Root 1 0 R >>\n\
         startxref\n{at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// The claim's fate and the file, after an import of an `/FDF` dictionary stating `entries`.
fn saved_with(entries: &str) -> (Settlement, Document) {
    let document = claiming();
    let fdf = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << {entries} >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    let fdf = Document::open(fdf.into_bytes()).expect("an FDF file");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    let mut view = ViewState::of(&document);
    view.import(&document, &data);
    let written = view.save(&document).expect("it is saved");
    let saved = Document::open(written.bytes).expect("what was saved opens");
    (written.accessibility, saved)
}

/// The structure element §14.7.5.4's parent tree states under `key`, for a tree of one node or two.
#[expect(
    clippy::panic,
    reason = "a key nothing is filed under is the failure the test is for"
)]
fn owner_of(saved: &Document, key: i64) -> Dictionary {
    let catalog = saved.catalog().expect("a catalog");
    let root = saved.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree");
    let top = saved.get_key(root, "ParentTree");
    let top = top.as_dict().expect("a parent tree").clone();
    let mut nodes = vec![top.clone()];
    let kids = saved.get_key(&top, "Kids");
    nodes.extend(
        kids.as_array()
            .into_iter()
            .flatten()
            .filter_map(|kid| saved.resolve(kid).as_dict().cloned()),
    );
    nodes
        .iter()
        .find_map(|node| {
            let nums = saved.get_key(node, "Nums");
            let pairs = nums.as_array().unwrap_or_default().as_chunks::<2>().0;
            let pair = pairs
                .iter()
                .find(|pair| saved.resolve(&pair[0]).as_integer() == Some(key))?;
            saved.resolve(&pair[1]).as_dict().cloned()
        })
        .expect("an element is filed under the key")
}

/// ISO 14289-1 section 7.1 asks that a file's content be marked, as an artifact or in the
/// structure tree. A page made of a template joins this document outside its tree, so the claim is
/// taken out and the person told why, as an insertion of the same page has it.
#[test]
fn a_page_an_import_adds_outside_the_structure_tree_takes_the_claim_with_it() {
    let (settlement, saved) =
        saved_with("/Pages [ << /Templates [ << /TRef << /Name (stamp) >> >> ] >> ]");
    assert_eq!(pdf_model::Pages::new(&saved).len(), 2, "the page is added");
    let Settlement::Removed { because, .. } = &settlement else {
        panic!("the claim is kept: {settlement:?}");
    };
    assert!(
        because.contains(&Unshown::PagesCarriedUntagged),
        "{because:?}"
    );
    assert_eq!(pdf_model::pdfua::Claim::of(&saved), None);
}

/// §14.7.5.4's Table 359 makes `/StructParent` "The integer key of this object's entry in the
/// structural parent tree." of the file the annotation is in. The form data states its producer's
/// key, 0, which here is the paragraph's: the annotation gets a key and an element of its own.
#[test]
fn an_imported_annotation_does_not_keep_the_key_of_the_tree_it_came_from() {
    let (_, saved) = saved_with(
        "/Annots [ << /Type /Annot /Subtype /Square /Page 0 /Rect [50 50 90 90] /StructParent 0 \
         /Contents (a square) >> ]",
    );
    let pages = pdf_model::Pages::new(&saved);
    let page = pages.get(0).expect("the page");
    let listed = saved.get_key(&page.dict, "Annots");
    let named = listed.as_array().expect("it is on the page")[0].clone();
    let square = saved.resolve(&named);
    let square = square.as_dict().expect("the square");
    let key = saved.get_key(square, "StructParent").as_integer();
    assert!(key.is_some_and(|key| key != 0), "{key:?}");
    let element = owner_of(&saved, key.expect("a key"));
    let kid = match saved.get_key(&element, "K") {
        Object::Array(kids) => saved.resolve(&kids[0]),
        kid => kid,
    };
    assert_eq!(
        kid.as_dict().and_then(|kid| kid.get("Obj")),
        Some(&named),
        "§14.7.5.3: the element's object reference names the annotation"
    );
}
