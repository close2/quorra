//! What ISO 32000-2 §7.2 and §7.3 say of small malformations and of forms that are easily misread,
//! one test each, with the repair that is recorded where one is made.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open should fail loudly"
)]

use std::fmt::Write as _;

use pdf_syntax::{Dictionary, Document, Lexer, Object, ObjectId, Token};

/// A document whose object 1 is written as `first`, from its header to its end, and object 2 as a
/// catalog.
fn document(first: &str) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let one = out.len();
    out.push_str(first);
    let two = out.len();
    out.push_str("2 0 obj\n<< /Type /Catalog >>\nendobj\n");
    let xref = out.len();
    let _ = write!(
        out,
        "xref\n0 3\n0000000000 65535 f \n{one:010} 00000 n \n{two:010} 00000 n \n\
         trailer\n<< /Size 3 /Root 2 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    let document = Document::open(out.into_bytes()).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's table is right");
    document
}

/// Object 1 of [`document`], as a dictionary, and the repairs reading it took.
fn dictionary(first: &str) -> (Option<Dictionary>, Vec<&'static str>) {
    let document = document(first);
    let dict = document.get(ObjectId::new(1, 0)).as_dict().cloned();
    let repairs = document.repairs().iter().map(|r| r.class.name).collect();
    (dict, repairs)
}

/// §7.2.3: "A sequence of consecutive regular characters comprises a single token." So two
/// keywords run together are neither of them.
#[test]
fn keywords_run_together_are_no_object() {
    for run in ["truefalse", "nulltrue"] {
        let mut lexer = Lexer::new(run.as_bytes());
        assert_eq!(lexer.next_token(), Some(Token::Keyword(run.as_bytes())));
        let document = document(&format!("1 0 obj\n{run}\nendobj\n"));
        assert_eq!(document.get(ObjectId::new(1, 0)), Object::Null, "{run}");
    }
}

/// §7.3.10 brackets an object's value "between the keywords obj and endobj". One whose `endobj`
/// is missing is complete all the same, and what was read past is said.
#[test]
fn a_missing_endobj_is_read_and_said() {
    let (dict, repairs) = dictionary("1 0 obj\n<< /A 1 >>\n");
    let value = dict.and_then(|dict| dict.get("A").and_then(Object::as_integer));
    assert_eq!(value, Some(1));
    assert!(repairs.contains(&"syntax/endobj-missing"), "{repairs:?}");
}

/// §7.2.4: "PDF processors shall treat comments as single white-space characters". So one between
/// a value and the next key separates them and is no departure.
#[test]
fn a_comment_inside_a_dictionary_separates_its_entries() {
    let (dict, repairs) = dictionary("1 0 obj\n<< /A 1% /C 3 >>\n/B 2 >>\nendobj\n");
    let dict = dict.expect("a dictionary");
    assert_eq!(dict.get("A").and_then(Object::as_integer), Some(1));
    assert_eq!(dict.get("B").and_then(Object::as_integer), Some(2));
    assert_eq!(dict.get("C"), None);
    assert!(repairs.is_empty(), "{repairs:?}");
}

/// §7.3.8.1 ends the `stream` keyword's line "not by a CARRIAGE RETURN alone"; a file that does is
/// read with the CARRIAGE RETURN as the marker, and that is said.
#[test]
fn a_carriage_return_alone_after_the_stream_keyword_is_the_marker() {
    let document = document("1 0 obj\n<< /Length 3 >>\nstream\rabc\nendstream\nendobj\n");
    let object = document.get(ObjectId::new(1, 0));
    assert!(matches!(&object, Object::Stream(stream) if &stream.data[..] == b"abc"));
    let repairs: Vec<_> = document.repairs().iter().map(|r| r.class.name).collect();
    assert!(
        repairs.contains(&"syntax/stream-keyword-line-ending"),
        "{repairs:?}"
    );
}

/// §7.3.3: a real is digits "with an optional sign and a leading, trailing, or embedded PERIOD".
#[test]
fn a_signed_real_may_lead_with_its_period() {
    assert_eq!(Lexer::new(b"+.5").next_token(), Some(Token::Real(0.5)));
}

/// §7.3.3 states no bound on an integer, and Annex C's are advice; an integer past 32 bits is an
/// integer here.
#[test]
fn an_integer_past_thirty_two_bits_is_an_integer() {
    for value in [2_147_483_648_i64, i64::MAX, -2_147_483_649] {
        assert_eq!(
            Lexer::new(value.to_string().as_bytes()).next_token(),
            Some(Token::Integer(value))
        );
    }
}

/// §7.3.7 makes a dictionary's entry a key and a value, the key a name. A value where a
/// key belongs is read past whole, and that is said.
#[test]
fn a_value_where_a_key_belongs_is_read_past_and_said() {
    let (dict, repairs) = dictionary("1 0 obj\n<< /A 1 (stray) /B 2 >>\nendobj\n");
    let dict = dict.expect("a dictionary");
    assert_eq!(dict.get("B").and_then(Object::as_integer), Some(2));
    assert!(repairs.contains(&"syntax/key-not-a-name"), "{repairs:?}");
}

/// ISO 32000-2 §7.3.10 identifies an object by its number and its generation together, and §7.5.4
/// says "[t]he maximum generation number is 65,535". What stands under `1 70000 obj` or `1 -1 obj` is
/// therefore no `1 0 R`, which names an undefined object: null.
#[test]
fn an_object_under_a_generation_no_object_has_is_not_generation_zero_s() {
    for header in ["1 70000 obj", "1 65536 obj", "1 -1 obj"] {
        let document = document(&format!("{header}\n(x)\nendobj\n"));
        assert_eq!(
            document.get(ObjectId::new(1, 0)),
            Object::Null,
            "{header}: 1 0 R names no object of this file"
        );
        assert!(
            document
                .repairs()
                .iter()
                .any(|repair| repair.class.name == "syntax/generation-out-of-range"),
            "{header}: and that is said"
        );
    }
    let kept = document("1 0 obj\n(x)\nendobj\n");
    assert_eq!(
        kept.get(ObjectId::new(1, 0)),
        Object::String(b"x"[..].into())
    );
}

/// The same where the table is rebuilt from the headers (§C.4): a later header that defines no
/// object is no later copy of the one before it, and the stream data under it is still no place to
/// look for one.
#[test]
fn a_rebuilt_table_passes_over_a_header_that_defines_no_object() {
    let source = "%PDF-1.7\n1 0 obj\n(kept)\nendobj\n2 0 obj\n<< /Type /Catalog >>\nendobj\n\
                  1 70000 obj\n(x)\nendobj\n\
                  3 70001 obj\n<< /Length 26 >>\nstream\n1 0 obj\n(inside)\nendobj\n \nendstream\nendobj\n\
                  trailer\n<< /Root 2 0 R >>\n";
    let document = Document::open(source.as_bytes().to_vec()).expect("the headers are enough");
    assert!(document.was_recovered());
    assert_eq!(
        document.get(ObjectId::new(1, 0)),
        Object::String(b"kept"[..].into())
    );
    assert_eq!(document.get(ObjectId::new(3, 0)), Object::Null);
}
