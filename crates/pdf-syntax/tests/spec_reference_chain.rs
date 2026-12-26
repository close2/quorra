//! ISO 32000-2 §7.3.10 permits an ordinary indirect object to consist only of a reference.

use std::fmt::Write as _;

use pdf_syntax::{Document, Object, ObjectId};

#[test]
fn ordinary_indirect_objects_may_form_a_reference_chain() {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in [
        "<< /Type /Catalog /Pages 2 0 R >>".as_bytes(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".as_bytes(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".as_bytes(),
        b"5 0 R".as_slice(),
        b"(the terminal value)".as_slice(),
    ]
    .into_iter()
    .enumerate()
    {
        offsets.push(bytes.len());
        let _ = writeln!(
            StringWriter(&mut bytes),
            "{} 0 obj",
            number.saturating_add(1)
        );
        bytes.extend_from_slice(body);
        bytes.extend_from_slice(b"\nendobj\n");
    }

    let xref = bytes.len();
    bytes.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(StringWriter(&mut bytes), "{offset:010} 00000 n ");
    }
    let _ = write!(
        StringWriter(&mut bytes),
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );

    let document = Document::open(bytes).expect("the indirect objects and xref are valid");
    assert!(!document.was_recovered());
    assert_eq!(
        document.get(ObjectId::new(4, 0)),
        Object::Reference(ObjectId::new(5, 0)),
        "object 4 is defined solely by its reference"
    );
    assert_eq!(
        document.resolve(&Object::Reference(ObjectId::new(4, 0))),
        Object::String(b"the terminal value".to_vec().into()),
        "resolving object 4 follows its ordinary indirect-reference chain"
    );
}

/// A writer puts a changed value back at the object that holds it, so it asks for that object as
/// the reader asks for the value: the same value at every length the bound admits, and null past
/// it, in a cycle and at an object the file does not define (§7.3.10, ADR 10362).
#[test]
fn the_place_of_a_value_is_where_its_chain_ends() {
    let id = |number| ObjectId::new(number, 0);
    // Object 1 is the value, and each of the ones above names the one below it.
    let mut file = String::from("%PDF-1.7\n1 0 obj\n(held)\nendobj\n");
    for number in 2_u32..=70 {
        let below = number.saturating_sub(1);
        let _ = write!(file, "{number} 0 obj\n{below} 0 R\nendobj\n");
    }
    // Two that name each other, and one that names nothing.
    file.push_str("80 0 obj\n81 0 R\nendobj\n81 0 obj\n80 0 R\nendobj\n");
    file.push_str("82 0 obj\n99 0 R\nendobj\n");
    file.push_str("90 0 obj\n<< /Type /Catalog >>\nendobj\n");
    file.push_str("trailer\n<< /Size 91 /Root 90 0 R >>\n%%EOF\n");
    let document = Document::open(file.into_bytes()).expect("its objects are found");
    let mut held = 0;
    for number in (1..=70).chain([80, 81, 82, 99]) {
        let (place, value) = document.place_of(id(number));
        assert_eq!(value, document.value_of(id(number)), "object {number}");
        let expected = if value.is_null() { number } else { 1 };
        assert_eq!(place, id(expected), "object {number}");
        held += usize::from(!value.is_null());
    }
    assert!(
        (2..70).contains(&held),
        "the bound is inside the chain: {held}"
    );
}

/// Appends fixture text to a byte vector.
struct StringWriter<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for StringWriter<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}
