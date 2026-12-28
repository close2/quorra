//! How far into the file the reading of an object reaches.

use std::collections::BTreeMap;

use super::Document;
use crate::object::{Dictionary, Object};
use crate::parser::Parser;
use crate::xref::Location;

/// How many times the file the pass over its objects may read.
///
/// Objects that do not lie inside one another are read once between them, and the few that a file's
/// damage has read again, a stream whose data is searched for an `endstream` that another one
/// ends, leave room below this. It is a bound of this pass alone: where it ends, an object is read in
/// both states instead, which is what the pass saves.
const TIMES_THE_FILE: usize = 4;

/// What the pass over the objects found, and what it cost.
#[derive(Debug, Default)]
pub(super) struct Extents {
    /// The offset each object's reading stays short of, for those that rest on their own bytes.
    of: BTreeMap<u32, usize>,
    /// The bytes read to say so.
    read: usize,
}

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
    ///
    /// The pass ends where it has read `TIMES_THE_FILE` times the file, and the objects it did
    /// not come to are answered `false` (ADR 10092).
    #[must_use]
    pub fn is_read_within(&self, number: u32, end: usize) -> bool {
        self.extents
            .get_or_init(|| self.read_extents())
            .of
            .get(&number)
            .is_some_and(|&reached| reached <= end)
    }

    /// The offset each object's reading stays short of, for those that rest on their own bytes.
    fn read_extents(&self) -> Extents {
        let mut extents = Extents::default();
        if self.trailer().get("Encrypt").is_some() {
            return extents;
        }
        let most = self.bytes.len().saturating_mul(TIMES_THE_FILE);
        let mut of_streams: BTreeMap<u32, Option<usize>> = BTreeMap::new();
        for number in self.xref.object_numbers() {
            if extents.read > most {
                break;
            }
            let read = &mut extents.read;
            let reached = match self.xref.location(number) {
                Some(Location::Offset(offset)) => self.extent_at(offset, number, read, |_| true),
                Some(Location::InStream { stream, .. }) => {
                    *of_streams.entry(stream).or_insert_with(|| {
                        let Location::Offset(offset) = self.xref.location(stream)? else {
                            return None;
                        };
                        self.extent_at(offset, stream, read, refers_to_nothing_read)
                    })
                }
                // In no byte of the file, so no earlier state of it holds the object.
                Some(Location::Supplied) | None => None,
            };
            if let Some(reached) = reached {
                extents.of.insert(number, reached);
            }
        }
        extents
    }

    /// Where the parse of the object at `offset` ended or last looked, `None` where it is not
    /// object `number`, where its extent is another object's to state, and where it is a stream
    /// whose dictionary does not satisfy `stands_alone`.
    ///
    /// Nothing is recorded: an object read here is read for where it stands, and a repair it
    /// needs is [`Self::get`]'s to log when something asks for it. The bytes it took are added to
    /// `read`.
    fn extent_at(
        &self,
        offset: usize,
        number: u32,
        read: &mut usize,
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
                // White space before the object is passed over without the parser on a file on disk.
                *read = read
                    .saturating_add(at.saturating_sub(offset))
                    .saturating_add(parser.bytes_read());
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
pub(super) fn refers_to_nothing_read(dict: &Dictionary) -> bool {
    !dict
        .iter()
        .any(|(key, value)| key.as_bytes() != b"Extends" && refers(value))
}

/// Whether `object` refers to another, wherever in it the reference stands.
pub(super) fn refers(object: &Object) -> bool {
    match object {
        Object::Reference(_) => true,
        Object::Array(items) => items.iter().any(refers),
        Object::Dictionary(dict) => dict.iter().any(|(_, value)| refers(value)),
        Object::Stream(stream) => stream.dict.iter().any(|(_, value)| refers(value)),
        _ => false,
    }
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

    /// **Objects written over one another cost the file and not their number times it**: 20 000
    /// headers of a stream before the one `endstream` that ends them all (§7.3.8.2), as many
    /// strings each inside the one before (§7.3.4.2), as many that no parenthesis closes, each of
    /// which is read to the end of the file, and as many of those behind an integer, which are read
    /// to see that it begins no reference. What the pass came to is what each reads as alone,
    /// and an object it did not come to is not said to be read within anything.
    ///
    /// Under miri there are 200 of each: the interpreter is there for the pass's reading of
    /// objects over one another, which every header past the first repeats, and at 200 a pass that
    /// read each to its end would read fifty times the file, which the last assertion refuses.
    #[test]
    fn objects_that_run_to_one_end_cost_the_file_once() {
        const HEADERS: usize = if cfg!(miri) { 200 } else { 20_000 };
        const CLOSE: &str = "\nendobj\n";
        let last = u32::try_from(HEADERS + 9).expect("a number of the file");
        let closed = ")".repeat(HEADERS);
        for (head, end_of_all, is_open) in [
            ("<<>>stream\n", "\nendstream", false),
            ("(", closed.as_str(), false),
            ("(", ")", true),
            (" 0 (", ")", true),
        ] {
            let mut bytes = String::from("%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n");
            let mut table = String::from("0 2\n0000000000 65535 f \n0000000009 00000 n \n");
            let _ = writeln!(table, "10 {HEADERS}");
            for number in 10..10_usize.saturating_add(HEADERS) {
                let _ = writeln!(table, "{:010} 00000 n ", bytes.len());
                let _ = write!(bytes, "{number} 0 obj{head}");
            }
            bytes.push_str(end_of_all);
            bytes.push_str(CLOSE);
            let end = bytes.len();
            let _ = write!(
                bytes,
                "xref\n{table}trailer\n<< /Size 30000 /Root 1 0 R >>\nstartxref\n{end}\n%%EOF\n"
            );
            let length = bytes.len();
            let document = Document::open(bytes.into_bytes()).expect("a file");
            assert!(document.is_read_within(1, end), "{head}: the catalog");
            // The first of them reads to the end of them all, or to the end of the file.
            let reached = if is_open { length } else { end };
            let short_of_it = reached.saturating_sub(CLOSE.len());
            assert!(!document.is_read_within(10, short_of_it), "{head}");
            // One byte past the file is what a reader that met its end has looked at.
            assert!(
                document.is_read_within(10, reached.saturating_add(1)),
                "{head}"
            );
            assert!(
                !document.is_read_within(last, usize::MAX),
                "{head}: not come to"
            );
            let read = document.extents.get().expect("asked for").read;
            assert!(
                read <= length.saturating_mul(6),
                "{head}: {read} of {length}"
            );
        }
    }
}
