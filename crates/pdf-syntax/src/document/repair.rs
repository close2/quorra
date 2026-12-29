//! The repair of a cross-reference entry the file disproves: an object found by its own header.

use std::sync::Arc;

use super::objects::{ParseAt, Placed};
use super::{Document, read, write};
use crate::file::NoRoom;
use crate::object::ObjectId;
use crate::xref::{Location, XrefTable};

/// Where an object stands in the file ([`Document::found_at`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundAt {
    /// At this offset, where the first digit of its header is. An entry may lead to white-space or a
    /// comment before it, and another reader that looks for a header there may find one that this one
    /// passed over.
    Offset(usize),
    /// In the object stream its entry names (ISO 32000-2 §7.5.7).
    AMember,
}

impl Document {
    /// Finds an object by its own header, where the table's entry for it was disproved.
    ///
    /// # Why this is a repair and not a guess
    ///
    /// §7.5.4 says a cross-reference entry's offset gives "the number of bytes from the
    /// beginning of the PDF file to the beginning of the object", and §7.3.10 makes an
    /// indirect object begin with its own number:
    ///
    /// > The definition of an indirect object in a PDF file shall consist of its object number
    /// > and generation number (separated by white-space), followed by the value of the object
    /// > bracketed between the keywords obj and endobj
    ///
    /// So the file states where object 3 is twice, and where the two statements disagree the
    /// object's own header is the one written next to the bytes it describes. Taking it is
    /// the same move [`crate::xref::rebuild`] makes for a whole table and
    /// `pdf_model::Pages::new` makes for a page tree that walks to nothing: a recovery from
    /// the file's own declarations, never from another reader's behaviour.
    ///
    /// # What it deliberately does not do
    ///
    /// It runs where an entry *exists* and is disproved, and — since ADR 0789 — where the
    /// section's own header declared an entry this reader never read
    /// ([`crate::xref::XrefTable::declared_and_unread`]). It does **not** run for a number the
    /// file did not mention at all, or mentioned as **free**: that names nothing, because
    /// §7.5.6 makes a deletion the most recent statement about an object, and this reader does
    /// not resurrect objects its own file deleted (ADR 0100).
    /// Scanning for a header there would undo exactly that. The caller's two questions —
    /// [`crate::xref::XrefTable::location`] first, then `declared_and_unread` — are what keep
    /// the three cases apart.
    ///
    /// # Cost
    ///
    /// One linear scan of the file, memoised, and only for a document that has already been
    /// found to be wrong about one of its objects. Two of the 974 corpus documents reach it.
    pub(super) fn load_by_header(&self, id: ObjectId, parse_at: ParseAt) -> Option<Placed> {
        let headers = self.object_headers();
        let Location::Offset(offset) = headers.location(id.number)? else {
            return None;
        };
        let found = parse_at(self, offset)?;
        if found.id.number != id.number {
            return None;
        }
        write(&self.misfiled).insert(id.number);
        self.record_repair(
            &crate::repair::XREF_OFFSET_SEARCHED,
            crate::repair::Site::Object(found.id),
        );
        Some(found)
    }

    /// Where object `number` stands that [`Self::get`] answers for, `None` where it could read none.
    ///
    /// A null is two things in a file: a value it writes (ISO 32000-2 §7.3.9), and what is answered
    /// for an object that did not parse. And an object may have been found by its own header, away from
    /// where its entry has it. A caller that compares two states of a file asks which of these it was
    /// given. The object is parsed again, as it is read.
    #[must_use]
    pub fn found_at(&self, number: u32) -> Option<FoundAt> {
        let is_there = |offset: usize| {
            self.parse_at(offset)
                .is_some_and(|found| found.is_defined && found.id.number == number)
        };
        let at_its_header = |offset: usize| FoundAt::Offset(self.header_from(offset));
        match self.xref.location(number) {
            Some(Location::InStream { stream, .. }) => self
                .expand_object_stream(stream)?
                .contains_key(&number)
                .then_some(FoundAt::AMember),
            Some(Location::Supplied) => None,
            Some(Location::Offset(offset)) if is_there(offset) => Some(at_its_header(offset)),
            None if !self.xref.declared_and_unread(number) => None,
            Some(Location::Offset(_)) | None => {
                let Location::Offset(offset) = self.object_headers().location(number)? else {
                    return None;
                };
                is_there(offset).then(|| at_its_header(offset))
            }
        }
    }

    /// Where the first digit of the header stands that the parser reads from `offset` on, past the
    /// white-space, comments and sign it passes over (ISO 32000-2 §7.2.3, §7.2.4).
    fn header_from(&self, offset: usize) -> usize {
        self.bytes
            .parse_from(offset, crate::file::FIRST_WINDOW, |input, at, _| {
                let mut lexer = crate::Lexer::at(input, 0);
                lexer.skip_whitespace();
                let start = lexer.position();
                let is_signed = input
                    .get(start)
                    .is_some_and(|byte| matches!(byte, b'+' | b'-'));
                let start = start.saturating_add(usize::from(is_signed));
                // One byte past what was looked at, so that a window it ends in is read again larger.
                (at.saturating_add(start), start.saturating_add(1))
            })
    }

    /// The object numbers this reader finds by the file's own headers because the table declared an
    /// entry for them that was not read ([`XrefTable::declared_and_unread`]).
    ///
    /// No entry places them, so [`XrefTable::object_numbers`] does not yield them, and
    /// [`Self::get`] answers them all the same. The file is scanned only where its table left an
    /// entry unread.
    #[must_use]
    pub fn objects_without_an_entry(&self) -> Vec<u32> {
        if !self.xref.left_entries_unread() {
            return Vec::new();
        }
        self.object_headers()
            .object_numbers()
            .filter(|&number| self.xref.declared_and_unread(number))
            .collect()
    }

    /// The file's own object headers, scanned once and remembered.
    pub(super) fn object_headers(&self) -> Arc<XrefTable> {
        if let Some(headers) = read(&self.headers).as_ref() {
            return Arc::clone(headers);
        }
        let scanned = Arc::new(self.whole_for_a_scan().map_or_default(|input| {
            crate::xref::scan_for_objects_in(
                input,
                self.limits,
                self.bytes.shared_from(0),
                self.xref.section_offsets(),
            )
        }));
        *write(&self.headers) = Some(Arc::clone(&scanned));
        scanned
    }

    /// The whole file for a scan, or `None` where the file is on disk and the process cannot
    /// hold it — recorded once, for [`Self::scan_refused`].
    ///
    /// Every scan in this type goes through here, so that "this reader could not scan the file"
    /// is one fact in one place rather than a silence in three. In memory the answer is always
    /// the bytes.
    pub(super) fn whole_for_a_scan(&self) -> Option<&[u8]> {
        match self.bytes.whole() {
            Ok(input) => Some(input),
            Err(no_room) => {
                // Two threads refusing at once record one refusal, which is the same refusal.
                let _ = self.scan_refused.set(no_room);
                self.record_cut(crate::repair::Cut {
                    bound: &crate::repair::WHOLE_FILE_SCAN_BYTES,
                    at: crate::repair::Site::WholeFile,
                    spent: no_room.length,
                    limit: 0,
                });
                None
            }
        }
    }

    /// Whether a scan of the file was refused because the process could not hold it whole.
    ///
    /// `None` for every document held in memory and for every document on disk whose
    /// cross-reference table was right about each object it was asked for: a scan is what runs
    /// when the table is disproved — by an offset that names no object, by a `/Root` that leads
    /// nowhere, by a page tree that reaches no page — and reading the file whole is what a scan
    /// is. A document this answers `Some` for has been read as far as its table was right, and
    /// no further: an object the scan would have found is [`crate::Object::Null`] here, and a host
    /// that wants to say why asks this (ADR 0809).
    #[must_use]
    pub fn scan_refused(&self) -> Option<NoRoom> {
        self.scan_refused.get().copied()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::FoundAt;
    use crate::{Document, Object, ObjectId};

    /// A null that is written is told from one that stands for an object nobody could read, and an
    /// object at its entry from one whose own header led to it.
    #[test]
    fn where_an_object_was_found_is_answered() {
        let mut bytes = String::from("%PDF-1.7\n");
        let mut table = String::from("0 1\n0000000000 65535 f \n");
        let mut at = Vec::new();
        for (number, body, off) in [
            (1, "<< /Type /Catalog >>", 0),
            (2, "null", 0),
            (3, "<< /A (b) /Bad ] >>", 0),
            (4, "(four)", 5),
        ] {
            at.push(bytes.len());
            let _ = write!(table, "{number} 1\n{:010} 00000 n \n", bytes.len() + off);
            let _ = write!(bytes, "{number} 0 obj\n{body}\nendobj\n");
        }
        let start = bytes.len();
        let _ = write!(
            bytes,
            "xref\n{table}trailer\n<< /Size 9 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        let document = Document::open(bytes.into_bytes()).expect("a file");
        for number in [2, 3, 8] {
            assert_eq!(document.get(ObjectId::new(number, 0)), Object::Null);
        }
        assert_eq!(document.found_at(1), Some(FoundAt::Offset(at[0])));
        assert_eq!(document.found_at(2), Some(FoundAt::Offset(at[1])));
        assert_eq!(document.found_at(3), None);
        assert_eq!(document.found_at(4), Some(FoundAt::Offset(at[3])));
        assert_eq!(document.found_at(8), None, "a number nothing defines");
    }
}
