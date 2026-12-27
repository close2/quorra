//! Whether what was appended to a source reads back as it was meant, compared by value.
//!
//! One value has more than one spelling, and the writer and the file need not choose the same: a
//! real of whole value is written as an integer (ISO 32000-2 §7.3.3 lets one stand for the other), a
//! stream's `/Length` is written as the count itself where the file may name an object for it, and an
//! entry whose value is null is no entry (§7.3.9). So neither the bytes nor the parsed objects are
//! held equal, and each of these is asked for by name.

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::serialize::Edits;

/// Whether `read` holds each object of `edits` as it is there, and each other one of `objects` as
/// `source` does.
///
/// An object that is not written again can change all the same: one inside an object stream is lost
/// where an entry of that stream no longer reaches its value, and a stream is read as its cipher
/// left it where the encryption dictionary no longer reaches the name of the filter.
pub(super) fn holds(
    read: &Document,
    source: &Document,
    mut objects: impl Iterator<Item = ObjectId>,
    edits: &Edits,
) -> bool {
    edits
        .iter()
        .all(|(id, value)| same_value(&read.get(*id), value))
        && objects.all(|id| edits.contains_key(&id) || same_value(&read.get(id), &source.get(id)))
}

/// Whether two objects state one value.
fn same_value(one: &Object, other: &Object) -> bool {
    match (one, other) {
        (Object::Real(_), Object::Integer(_)) | (Object::Integer(_), Object::Real(_)) => {
            one.as_number() == other.as_number()
        }
        (Object::Array(one), Object::Array(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .zip(other.iter())
                    .all(|(one, other)| same_value(one, other))
        }
        (Object::Dictionary(one), Object::Dictionary(other)) => same_entries(one, other, None),
        (Object::Stream(one), Object::Stream(other)) => {
            one.decryption_failed == other.decryption_failed
                && one.data == other.data
                && same_entries(&one.dict, &other.dict, Some("Length"))
        }
        (one, other) => one == other,
    }
}

/// Whether two dictionaries hold the same entries, `aside` passed over: a stream's `/Length`, which
/// the bytes compared beside it state.
fn same_entries(one: &Dictionary, other: &Dictionary, aside: Option<&str>) -> bool {
    let stated = |dict: &Dictionary| {
        dict.iter()
            .filter(|(key, value)| {
                !matches!(value, Object::Null) && aside.is_none_or(|aside| **key != aside)
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Vec<_>>()
    };
    let (one, other) = (stated(one), stated(other));
    one.len() == other.len()
        && one
            .iter()
            .zip(&other)
            .all(|((key, one), (named, other))| key == named && same_value(one, other))
}

#[cfg(test)]
mod tests {
    use super::same_value;
    use pdf_syntax::object::Object;

    fn parsed(text: &str) -> Object {
        pdf_syntax::Document::open(
            format!("%PDF-1.7\n1 0 obj\n{text}\nendobj\ntrailer\n<< /Root 1 0 R >>\n").into_bytes(),
        )
        .expect("the file opens")
        .get(pdf_syntax::object::ObjectId::new(1, 0))
    }

    /// ISO 32000-2 §7.3.3, §7.3.8.2 and §7.3.9: the spellings that are one value, and beside each one
    /// that is another.
    #[test]
    fn one_value_is_one_whatever_it_is_spelled_as() {
        for (one, other, same) in [
            ("<< /A [0.0 612.0] >>", "<< /A [0 612] >>", true),
            ("<< /A [0.0 612.5] >>", "<< /A [0 612] >>", false),
            ("<< /A 1 /B null >>", "<< /A 1 >>", true),
            ("<< /A 1 /B false >>", "<< /A 1 >>", false),
            (
                "<< /Length 4 0 R >>\nstream\nabc\nendstream",
                "<< /Length 3 >>\nstream\nabc\nendstream",
                true,
            ),
            (
                "<< /Length 3 >>\nstream\nabd\nendstream",
                "<< /Length 3 >>\nstream\nabc\nendstream",
                false,
            ),
            ("<< /Length 3 >>", "<< /Length 4 >>", false),
            ("<< /A /B >>", "<< /A (B) >>", false),
        ] {
            assert_eq!(
                same_value(&parsed(one), &parsed(other)),
                same,
                "{one} {other}"
            );
        }
    }
}
