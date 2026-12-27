//! Whether what was appended to a source reads back as it was meant, compared by value.
//!
//! One value has more than one spelling, and the writer and the file need not choose the same: a
//! real of whole value is written as an integer (ISO 32000-2 §7.3.3 lets one stand for the other), a
//! stream's `/Length` is written as the count itself where the file may name an object for it, and an
//! entry whose value is null is no entry (§7.3.9). So neither the bytes nor the parsed objects are
//! held equal, and each of these is asked for by name.
//!
//! A source written whole has other numbers besides, so there the two are walked together from the
//! catalog and the information dictionary, each reference of the one beside the reference of the
//! other ([`copied`]). That walk is what says which number an object of the source has in the copy.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Edits, carried_stream_dictionary};

/// The number each object of a source has in a copy of it written whole. An object that neither the
/// catalog nor the information dictionary leads to is in no such copy.
#[derive(Debug)]
pub(super) struct Numbers(BTreeMap<ObjectId, ObjectId>);

impl Numbers {
    /// What the source's object `id` is numbered in the copy.
    pub(super) fn of(&self, id: ObjectId) -> Option<ObjectId> {
        self.0.get(&id).copied()
    }
}

/// The numbers of `copy`, where it holds what `source` with `edits` does: the same catalog, the same
/// information dictionary, and the same of every object either leads to. `None` where one of them
/// is another value, or one object of the source is two of the copy.
///
/// Each object is read once in each document, and an object that is null in the source is not paired
/// with one: a reference to it is null in the copy too (§7.3.10).
pub(super) fn copied(copy: &Document, source: &Document, edits: &Edits) -> Option<Numbers> {
    let mut pairs = Pairs {
        copy,
        source,
        edits,
        numbers: BTreeMap::new(),
        unread: Vec::new(),
    };
    let named = |document: &Document, key: &str| {
        // not a repair: a trailer without the entry states null for it.
        document.trailer().get(key).cloned().unwrap_or(Object::Null)
    };
    if !alike(&named(copy, "Root"), &named(source, "Root"), &mut pairs) {
        return None;
    }
    // A dictionary the source wrote in the trailer itself is an object of the copy, and what is no
    // dictionary states no information.
    let stated =
        pdf_transform::information::stated(source).map_or(Object::Null, |_| named(source, "Info"));
    let written = named(copy, "Info");
    let is_alike = match &stated {
        Object::Dictionary(_) => alike(&copy.resolve(&written), &stated, &mut pairs),
        _ => alike(&written, &stated, &mut pairs),
    };
    if !is_alike {
        return None;
    }
    while let Some((written, id)) = pairs.unread.pop() {
        let (written, stated) = (copy.get(written), pairs.stated(id));
        if !alike(&written, &stated, &mut pairs) {
            return None;
        }
    }
    Some(Numbers(pairs.numbers))
}

/// A copy and its source, walked together.
struct Pairs<'a> {
    copy: &'a Document,
    source: &'a Document,
    edits: &'a Edits,
    /// The copy's number of each of the source's met so far.
    numbers: BTreeMap<ObjectId, ObjectId>,
    /// The pairs met and not compared yet.
    unread: Vec<(ObjectId, ObjectId)>,
}

impl Pairs<'_> {
    /// Object `id` of the source, as the copy is to hold it: what replaces it, or what it is without
    /// the stage that says how its data was decrypted (ISO 32000-2 §7.4.10).
    fn stated(&self, id: ObjectId) -> Object {
        if let Some(edited) = self.edits.get(&id) {
            return edited.clone();
        }
        match self.source.get(id) {
            Object::Stream(stream) if self.source.is_encrypted() => {
                Object::Stream(Arc::new(Stream {
                    dict: carried_stream_dictionary(self.source, &stream.dict),
                    ..Stream::clone(&stream)
                }))
            }
            other => other,
        }
    }
}

impl References for Pairs<'_> {
    fn name_one(&mut self, one: ObjectId, other: ObjectId) -> bool {
        if let Some(known) = self.numbers.get(&other) {
            return *known == one;
        }
        self.numbers.insert(other, one);
        self.unread.push((one, other));
        true
    }

    fn is_null(&self, value: &Object, is_the_copys: bool) -> bool {
        match value {
            Object::Null => true,
            Object::Reference(id) if is_the_copys => self.copy.get(*id).is_null(),
            Object::Reference(id) => self.stated(*id).is_null(),
            _ => false,
        }
    }
}

/// What two references are to each other in the two files compared.
trait References {
    /// Whether reference `one` names the object that `other` does.
    fn name_one(&mut self, one: ObjectId, other: ObjectId) -> bool;

    /// Whether `value` is null, or a reference that the comparison takes for one.
    fn is_null(&self, value: &Object, is_the_copys: bool) -> bool;
}

/// Two files with one numbering.
struct OneNumbering;

impl References for OneNumbering {
    fn name_one(&mut self, one: ObjectId, other: ObjectId) -> bool {
        one == other
    }

    fn is_null(&self, value: &Object, _is_the_copys: bool) -> bool {
        value.is_null()
    }
}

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

/// Whether two objects of files with one numbering state one value.
fn same_value(one: &Object, other: &Object) -> bool {
    alike(one, other, &mut OneNumbering)
}

/// Whether `one` and `other` state one value, their references compared by `references`.
fn alike(one: &Object, other: &Object, references: &mut impl References) -> bool {
    if references.is_null(one, true) || references.is_null(other, false) {
        return references.is_null(one, true) && references.is_null(other, false);
    }
    match (one, other) {
        (Object::Reference(one), Object::Reference(other)) => references.name_one(*one, *other),
        (Object::Real(_), Object::Integer(_)) | (Object::Integer(_), Object::Real(_)) => {
            one.as_number() == other.as_number()
        }
        (Object::Array(one), Object::Array(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .zip(other.iter())
                    .all(|(one, other)| alike(one, other, references))
        }
        (Object::Dictionary(one), Object::Dictionary(other)) => {
            same_entries(one, other, None, references)
        }
        (Object::Stream(one), Object::Stream(other)) => {
            one.decryption_failed == other.decryption_failed
                && one.data == other.data
                && same_entries(&one.dict, &other.dict, Some("Length"), references)
        }
        (one, other) => one == other,
    }
}

/// Whether two dictionaries hold the same entries, `aside` passed over: a stream's `/Length`, which
/// the bytes compared beside it state.
fn same_entries(
    one: &Dictionary,
    other: &Dictionary,
    aside: Option<&str>,
    references: &mut impl References,
) -> bool {
    let stated = |dict: &Dictionary, is_the_copys: bool| {
        dict.iter()
            .filter(|(key, value)| {
                !references.is_null(value, is_the_copys) && aside.is_none_or(|aside| **key != aside)
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Vec<_>>()
    };
    let (one, other) = (stated(one, true), stated(other, false));
    one.len() == other.len()
        && one
            .iter()
            .zip(&other)
            .all(|((key, one), (named, other))| key == named && alike(one, other, references))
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
