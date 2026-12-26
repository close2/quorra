//! `pdf_syntax::write::written_length`: what a value costs in a file, known before it is written
//! (ADR 10226).

use std::sync::Arc;

use pdf_syntax::write::{object, written_length};
use pdf_syntax::{Dictionary, Name, Object, ObjectId, Stream};

fn dictionary(entries: Vec<(&str, Object)>) -> Dictionary {
    let mut out = Dictionary::new();
    for (key, value) in entries {
        out.insert(Name::new(key.as_bytes()), value);
    }
    out
}

/// Every type of ISO 32000-2 §7.3 in one value, and the writer's own bytes beside it: never more
/// than was counted, and the count no more than a cipher's block and vector over them for each of
/// the three strings and the stream.
#[test]
fn the_count_covers_what_the_writer_writes() {
    let string = Object::String(Arc::from(&b"(three)"[..]));
    let stream = Object::Stream(Arc::new(Stream {
        dict: dictionary(vec![("Length", Object::Integer(5)), ("S", string.clone())]),
        data: b"bytes".into(),
        decryption_failed: false,
    }));
    let value = Object::Dictionary(dictionary(vec![
        (
            "All",
            Object::Array(
                vec![
                    Object::Null,
                    Object::Boolean(true),
                    Object::Boolean(false),
                    Object::Integer(-1234),
                    Object::Real(1e30),
                    Object::Real(-0.25),
                    string.clone(),
                    Object::Name(Name::new(&b"a name#"[..])),
                    Object::Reference(ObjectId::new(12, 3)),
                    Object::Array(Vec::new().into()),
                ]
                .into(),
            ),
        ),
        ("key with spaces", string),
        ("Stream", stream),
    ]));
    let mut written = Vec::new();
    object(&value, &mut written).expect("every number is finite");
    let counted = written_length(&value, usize::MAX);
    assert!(counted >= written.len(), "{counted} of {}", written.len());
    assert!(
        counted <= written.len() + 3 * 64 + 32 + 32,
        "{counted} of {}",
        written.len()
    );
}

/// One string is written in every place that holds it, in hexadecimal, though the places share its
/// bytes in memory; and counting stops where it is known to be past what was asked about.
#[test]
fn a_shared_string_is_counted_in_every_place() {
    let string = Object::String(vec![0; 1000].into());
    let places = Object::Array(vec![string; 1000].into());
    assert!(written_length(&places, usize::MAX) > 2_000_000);
    let stopped = written_length(&places, 10_000);
    assert!(stopped > 10_000 && stopped < 20_000, "{stopped}");
}
