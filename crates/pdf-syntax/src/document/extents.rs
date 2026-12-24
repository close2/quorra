//! How far into the file the reading of an object reaches.

use std::collections::BTreeMap;

use super::Document;
use crate::object::{Dictionary, Object};
use crate::parser::Parser;
use crate::xref::Location;

impl Document {
    /// Whether what [`Self::get`] answers for object `number` rests on nothing but the first `end`
    /// bytes of the file and on the entry that places the object.
    ///
    /// Where it does, every state of the file that holds those bytes and that entry answers the
    /// same, which is how an incremental update (ISO 32000-2 §7.5.6) is known to have left an
    /// object alone without the object being read in each state (ADR 9958). `false` says only
    /// that this cannot tell: the object is found by its header because its entry is wrong, its
    /// `/Length` is an object of its own (§7.3.10, EXAMPLE 3), its object stream's dictionary
    /// refers to one, or the document is encrypted.
    ///
    /// Every object is parsed once, the first time this is asked, and none is kept: what is kept
    /// is one number for each. So a comparison with each of many earlier states costs one reading
    /// of the file and not one for each state.
    #[must_use]
    pub fn is_read_within(&self, number: u32, end: usize) -> bool {
        self.extents
            .get_or_init(|| self.read_extents())
            .get(&number)
            .is_some_and(|&reached| reached <= end)
    }

    /// The offset each object's reading stays short of, for those that rest on their own bytes.
    fn read_extents(&self) -> BTreeMap<u32, usize> {
        if self.trailer().get("Encrypt").is_some() {
            return BTreeMap::new();
        }
        let mut of_streams: BTreeMap<u32, Option<usize>> = BTreeMap::new();
        self.xref
            .object_numbers()
            .filter_map(|number| {
                let reached = match self.xref.location(number)? {
                    Location::Offset(offset) => self.extent_at(offset, number, |_| true),
                    Location::InStream { stream, .. } => {
                        *of_streams.entry(stream).or_insert_with(|| {
                            let Location::Offset(offset) = self.xref.location(stream)? else {
                                return None;
                            };
                            self.extent_at(offset, stream, refers_to_nothing_read)
                        })
                    }
                }?;
                Some((number, reached))
            })
            .collect()
    }

    /// Where the parse of the object at `offset` ended or last looked, `None` where it is not
    /// object `number`, where its extent is another object's to state, and where it is a stream
    /// whose dictionary does not satisfy `stands_alone`.
    ///
    /// Nothing is recorded: an object read here is read for where it stands, and a repair it
    /// needs is [`Self::get`]'s to log when something asks for it.
    fn extent_at(
        &self,
        offset: usize,
        number: u32,
        stands_alone: impl Fn(&Dictionary) -> bool,
    ) -> Option<usize> {
        let buffer = self.bytes.shared_from(offset);
        self.bytes
            .parse_from(offset, crate::file::FIRST_WINDOW, |input, at, _| {
                let mut parser = Parser::at(input, 0, self.limits);
                if let Some(buffer) = &buffer {
                    parser = parser.sharing(buffer.clone());
                }
                // not a repair: an object that does not parse has no extent of its own, and the
                //   caller reads it as `get` does, which records why.
                let parsed = parser.parse_indirect_object().ok();
                let examined = parser.examined();
                let is_its_own = parsed.is_some_and(|(found, object)| {
                    found.number == number
                        && object.as_stream().is_none_or(|stream| {
                            !matches!(stream.dict.get("Length"), Some(Object::Reference(_)))
                                && stands_alone(&stream.dict)
                        })
                });
                (is_its_own.then(|| at.saturating_add(examined)), examined)
            })
    }
}

/// Whether an object stream's dictionary refers to no object its members are read with. Its
/// `/Extends` (ISO 32000-2 §7.5.7, Table 16) names another object stream, and no member is looked
/// for there.
fn refers_to_nothing_read(dict: &Dictionary) -> bool {
    fn refers(object: &Object) -> bool {
        match object {
            Object::Reference(_) => true,
            Object::Array(items) => items.iter().any(refers),
            Object::Dictionary(dict) => dict.iter().any(|(_, value)| refers(value)),
            Object::Stream(stream) => stream.dict.iter().any(|(_, value)| refers(value)),
            _ => false,
        }
    }
    !dict
        .iter()
        .any(|(key, value)| key.as_bytes() != b"Extends" && refers(value))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use crate::Document;

    /// `objects` in a file with a table, each at its own offset, and where each ends.
    fn file(objects: &[(u32, &str)]) -> (Document, Vec<usize>) {
        let mut bytes = String::from("%PDF-1.7\n");
        let (mut table, mut ends) = (String::from("0 1\n0000000000 65535 f \n"), Vec::new());
        for (number, body) in objects {
            let _ = write!(table, "{number} 1\n{:010} 00000 n \n", bytes.len());
            let _ = write!(bytes, "{number} 0 obj\n{body}\nendobj\n");
            ends.push(bytes.len());
        }
        let at = bytes.len();
        let _ = write!(
            bytes,
            "xref\n{table}trailer\n<< /Size 9 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        (Document::open(bytes.into_bytes()).expect("a file"), ends)
    }

    /// An object is read within the bytes up to its end, a stream whose length is an object of its
    /// own never, and what an object stream holds within the end of that stream.
    #[test]
    fn an_object_is_read_within_its_own_bytes() {
        let (document, ends) = file(&[
            (1, "<< /Type /Catalog >>"),
            (2, "<< /Length 2 >>\nstream\n[]\nendstream"),
            (3, "<< /Length 4 0 R >>\nstream\n[]\nendstream"),
            (4, "2"),
            // A stated length the data does not bear out is searched for past the object.
            (5, "<< /Length 900 >>\nstream\n[]\nendstream"),
        ]);
        for (number, end) in [(1, ends[0]), (2, ends[1]), (4, ends[3])] {
            assert!(document.is_read_within(number, end), "{number}");
            assert!(!document.is_read_within(number, end - 9), "{number}");
        }
        assert!(!document.is_read_within(3, usize::MAX));
        assert!(!document.is_read_within(9, usize::MAX));
        assert!(!document.is_read_within(5, ends[4]));
    }
}
