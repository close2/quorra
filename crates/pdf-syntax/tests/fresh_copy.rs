//! A whole copy of a signed document (`pdf_syntax::write::fresh_copy`, ADRs 4219 and 4236).
//!
//! ISO 32000-2 §12.8.1 makes a signature's byte range cover the bytes it was computed over, and a
//! copy written whole holds none of them where they were. The copy states no signature: every
//! signed field crosses without its `/V`, the catalog without `/Perms`, and Table 225's bit 2 is
//! cleared where no signature is left — what every whole-file verb of `pdf-transform` does.

use std::collections::BTreeMap;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{SignedField, Unsigning};

/// Assembles numbered objects into a file with a §7.5.4 cross-reference table.
fn assemble(objects: &[&[u8]], trailer_entries: &str) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} {trailer_entries} >>\nstartxref\n{table_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A one-page document certified by one signature field, `Approval`, whose signature dictionary
/// the catalog's `/Perms` names as its §12.8.2.2 `/DocMDP`.
fn signed_document() -> Vec<u8> {
    assemble(
        &[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /Perms << /DocMDP 7 0 R >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R] >>",
            b"<< /Title (Signed) >>",
            b"<< /Fields [6 0 R] /SigFlags 3 >>",
            b"<< /FT /Sig /T (Approval) /V 7 0 R /Type /Annot /Subtype /Widget \
              /Rect [0 0 0 0] /P 3 0 R >>",
            b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
              /ByteRange [0 10 20 30] /Contents <00000000> \
              /Reference [<< /Type /SigRef /TransformMethod /DocMDP >>] >>",
        ],
        "/Root 1 0 R /Info 4 0 R",
    )
}

/// Sixteen bytes counted up, for the copy's identifier: nothing here depends on their value.
struct Counting(u8);

impl pdf_syntax::Entropy for Counting {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        for byte in out {
            self.0 = self.0.wrapping_add(1);
            *byte = self.0;
        }
        true
    }
}

const fn id(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

/// ADR 4236: the copy of a signed document states no signature that no longer covers it. The
/// field crosses without its `/V`, the signature dictionary with nothing to reach it, the catalog
/// without `/Perms` and with the reader's own edit to it kept, and `/SigFlags` 3 becomes 1:
/// Table 225's bit 2 says "the document contains signatures", and none is left. The copy says
/// which field it unsigned and that it removed `/Perms`.
#[test]
fn a_fresh_copy_of_a_signed_document_states_no_signature() {
    let bytes = signed_document();
    let document = Document::open(bytes.clone()).expect("the signed document opens");
    let mut catalog = document.get(id(1)).as_dict().cloned().expect("a catalogue");
    catalog.insert(
        Name::new(&b"PageMode"[..]),
        Object::Name(Name::new(&b"UseOutlines"[..])),
    );
    let edits = BTreeMap::from([(id(1), Object::Dictionary(catalog))]);
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &edits,
        &[],
        &[],
        &Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");

    let reopened = Document::open(copy.bytes.clone()).expect("the copy opens");
    let catalog = reopened.catalog().expect("a catalogue");
    assert_eq!(
        reopened
            .get_key(&catalog, "PageMode")
            .as_name()
            .map(Name::as_bytes),
        Some(&b"UseOutlines"[..]),
        "the reader's edit to the catalog crosses"
    );
    assert!(
        reopened.get_key(&catalog, "Perms").is_null(),
        "no /Perms names a signature computed over the source's bytes"
    );
    let form = reopened.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form crosses");
    assert_eq!(
        reopened.get_key(form, "SigFlags").as_integer(),
        Some(1),
        "bit 1 stays, as the field does; bit 2 goes with the last signature"
    );
    let fields = reopened.get_key(form, "Fields");
    let field = reopened.resolve(
        fields
            .as_array()
            .and_then(<[Object]>::first)
            .expect("the field crosses"),
    );
    let field = field.as_dict().expect("a field dictionary");
    assert_eq!(
        reopened.get_key(field, "T").as_string(),
        Some(&b"Approval"[..])
    );
    assert!(
        reopened.get_key(field, "V").is_null(),
        "the field is unsigned"
    );
    assert!(
        !copy
            .bytes
            .windows(b"adbe.pkcs7.detached".len())
            .any(|window| window == b"adbe.pkcs7.detached"),
        "no signature dictionary is written"
    );
    assert_eq!(
        copy.unsigning.signed(),
        [SignedField {
            name: "Approval".to_owned(),
            removed: true,
        }],
        "the copy says which field it unsigned"
    );
    assert!(copy.unsigning.removes_permissions(), "and that /Perms went");
    assert!(!copy.unsigning.leaves_signatures());
}

/// ISO 32000-2 §7.3.10: "[a]ny object in a PDF file may be labelled as an indirect object", and
/// Table 226 asks a direct `/T` or `/FT` of nobody. A signed field whose name or type is one is
/// the same field, so its signature is found and removed as any other's.
#[test]
fn a_signed_field_whose_name_or_type_is_indirect_is_unsigned() {
    for (field, indirect) in [
        (&b"<< /FT /Sig /T 6 0 R /V 5 0 R >>"[..], &b"(Sig1)"[..]),
        (b"<< /FT 6 0 R /T (Sig1) /V 5 0 R >>", b"/Sig"),
    ] {
        let bytes = assemble(
            &[
                b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
                field,
                b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                  /ByteRange [0 10 20 30] /Contents <00000000> >>",
                indirect,
            ],
            "/Root 1 0 R",
        );
        let document = Document::open(bytes).expect("the signed document opens");
        let unsigning = Unsigning::of(&document);
        assert_eq!(
            unsigning.signed(),
            [SignedField {
                name: "Sig1".to_owned(),
                removed: true,
            }],
            "{}",
            String::from_utf8_lossy(field)
        );
        assert!(unsigning.fields().contains(&id(4)));
    }
}

/// §7.3.10 permits an object that is only a reference, so the form may name its signed field, and
/// the trailer the catalog, through one. The copy is unsigned all the same, and says so truly; an
/// edit to the signature or the permissions, which leave with them, is not one it would lack.
#[test]
fn a_signature_named_through_a_chain_of_references_is_removed() {
    let signature = b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
          /ByteRange [0 10 20 30] /Contents <00000000> >>";
    let bytes = assemble(
        &[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm 10 0 R /Perms 11 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [8 0 R] >>",
            b"1 0 R",
            b"<< /Fields [8 0 R] /SigFlags 3 >>",
            b"<< /FT /Sig /T (Approval) /V 9 0 R /Type /Annot /Subtype /Widget \
              /Rect [0 0 0 0] /P 3 0 R >>",
            signature,
            b"6 0 R",
            b"7 0 R",
            b"5 0 R",
            b"12 0 R",
            b"<< /DocMDP 9 0 R >>",
        ],
        "/Root 4 0 R",
    );
    let document = Document::open(bytes).expect("the signed document opens");
    let edits = BTreeMap::from([(id(7), document.get(id(7))), (id(12), document.get(id(12)))]);
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &edits,
        &[],
        &[],
        &Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    assert!(copy.unsigning.every_signature_removed());

    let copy = Document::open(copy.bytes).expect("the copy opens");
    let catalog = copy.catalog().expect("a catalogue");
    assert!(copy.get_key(&catalog, "Perms").is_null());
    let form = copy.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form crosses");
    assert_eq!(copy.get_key(form, "SigFlags").as_integer(), Some(1));
    let fields = copy.get_key(form, "Fields");
    let field = copy.resolve(&fields.as_array().expect("an array")[0]);
    let field = field.as_dict().expect("the field crosses");
    assert_eq!(copy.get_key(field, "T").as_string(), Some(&b"Approval"[..]));
    assert!(copy.get_key(field, "V").is_null(), "the field is unsigned");
}

/// An unsigned document's copy says it removed nothing.
#[test]
fn a_fresh_copy_of_an_unsigned_document_removes_nothing() {
    let bytes = assemble(
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ],
        "/Root 1 0 R",
    );
    let document = Document::open(bytes).expect("the document opens");
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &BTreeMap::new(),
        &[],
        &[],
        &Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    assert_eq!(copy.unsigning, Unsigning::default());
}

/// ISO 32000-2 §7.5.4 for a file written whole: "[t]he first entry in the table (object number 0)
/// shall always be free and shall have a generation number of 65,535; this entry shall be the head
/// of the linked list of free objects. The last free entry (the tail of the linked list) links back
/// to object number 0." A copy writes no freed object and numbers what it writes without a gap,
/// so the source's free list — object 4, freed by an update, in it — is not carried: object 0 is
/// the copy's one free entry and the list's whole, linking to itself.
#[test]
fn a_fresh_copy_states_object_zero_as_the_whole_free_list() {
    let bytes = assemble(
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            b"(left behind)",
        ],
        "/Root 1 0 R",
    );
    let document = Document::open(bytes).expect("the document opens");
    let updated =
        pdf_syntax::write::incremental_update_freeing(&document, &BTreeMap::new(), &[id(4)])
            .expect("the update is written");
    assert!(
        String::from_utf8_lossy(&updated).contains("0000000004 65535 f \n"),
        "the source's list holds object 4"
    );
    let source = Document::open(updated).expect("the update opens");
    let copy = pdf_syntax::write::fresh_copy(
        &source,
        &BTreeMap::new(),
        &[],
        &[],
        &Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    let text = String::from_utf8_lossy(&copy.bytes);
    let free: Vec<&str> = text.lines().filter(|line| line.ends_with(" f ")).collect();
    assert_eq!(free, ["0000000000 65535 f "], "{text}");
}

/// A copy holds what its catalog leads to, where an update holds every object it is given. So an
/// edit of an object the catalog does not lead to, and an object the caller says the copy is to
/// hold, are refused by number and not left out in silence (ADR 10327). A freed object is asked to
/// be gone, and a new object nothing refers to was given up by a later edit: neither is refused.
#[test]
fn a_fresh_copy_that_would_lack_an_edit_is_refused_and_names_the_object() {
    let bytes = assemble(
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            b"<< /Type /Page /MediaBox [0 0 200 200] >>",
            b"(left behind)",
        ],
        "/Root 1 0 R",
    );
    let document = Document::open(bytes).expect("the document opens");
    let copy = |edits: &[(u32, Object)], freed: &[ObjectId], held: &[ObjectId]| {
        pdf_syntax::write::fresh_copy(
            &document,
            &edits
                .iter()
                .map(|(number, object)| (id(*number), object.clone()))
                .collect(),
            freed,
            held,
            &Dictionary::new(),
            pdf_syntax::write::CopyEncryption::Carried,
            &mut Counting(0),
        )
    };
    let lacking = |refused: Result<pdf_syntax::write::FreshCopy, _>| match refused {
        Err(pdf_syntax::write::FreshCopyError::Unreached { objects }) => objects,
        other => panic!("refused for what it lacks: {other:?}"),
    };
    let edited = [
        (4, Object::Dictionary(Dictionary::new())),
        (5, Object::Null),
    ];
    assert_eq!(lacking(copy(&edited, &[], &[])), [id(4)]);
    assert_eq!(lacking(copy(&[], &[], &[id(3), id(4)])), [id(4)]);
    let refused = copy(&edited, &[], &[])
        .expect_err("it is refused")
        .to_string();
    assert!(refused.contains("object 4 0"), "{refused}");
    assert!(copy(&[(9, Object::Integer(1))], &[id(5)], &[id(3)]).is_ok());
}

/// A `/Root` among the additions is the copy's catalog, for a caller whose document names none.
#[test]
fn a_fresh_copy_names_the_catalog_it_is_given() {
    let bytes = assemble(
        &[
            b"<< /Creator (somebody) >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ],
        "/Root 1 0 R",
    );
    let document = Document::open(bytes).expect("the document opens");
    let mut catalog = Dictionary::new();
    catalog.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    catalog.insert(Name::new(&b"Pages"[..]), Object::Reference(id(2)));
    let mut additions = Dictionary::new();
    additions.insert(Name::new(&b"Root"[..]), Object::Reference(id(4)));
    let copy = pdf_syntax::write::fresh_copy(
        &document,
        &BTreeMap::from([(id(4), Object::Dictionary(catalog))]),
        &[],
        &[id(3)],
        &additions,
        pdf_syntax::write::CopyEncryption::Carried,
        &mut Counting(0),
    )
    .expect("a whole copy is written");
    let copy = Document::open(copy.bytes).expect("the copy opens");
    let catalog = copy.catalog().expect("a catalog");
    let pages = copy.get_key(&catalog, "Pages");
    let kids = copy.get_key(pages.as_dict().expect("a node"), "Kids");
    assert_eq!(kids.as_array().map(<[Object]>::len), Some(1));
}
