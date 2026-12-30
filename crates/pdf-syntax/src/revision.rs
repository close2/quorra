//! A document as each of its revisions left it, ISO 32000-2 §7.5.6.
//!
//! An incremental update appends its changed objects, a cross-reference section and a trailer to
//! the file and leaves everything before them alone, so every earlier state of the document is
//! still in the bytes and the only thing that decides which one a reader sees is the table it
//! reads them through. [`Document::each_revision`] hands a caller each of those states as a
//! [`Document`] of its own — the walk is `xref`'s, the substitution of the table is the one
//! [`Document::version`] already makes for one entry of the catalog, and nothing here is a second
//! reader of the file's structure (ADR 5581).

use crate::Document;

impl Document {
    /// Hands `each` this document as every revision of the file left it, oldest first.
    ///
    /// Each one is these same bytes read through the cross-reference table the file had at that
    /// revision's `%%EOF`, with that revision's effective trailer — its own section's entries laid
    /// over the ones it inherited, which is what §7.5.6 makes an added trailer state. So the
    /// catalog, the `/Metadata` stream and the `/ID` array each revision stated are read through
    /// the ordinary accessors, and a validator comparing two revisions asks both the same
    /// questions it asks of one.
    ///
    /// The last revision handed over is the one this document already reads. Nothing is handed
    /// over for a file whose cross-reference chain cannot be read at all: the table
    /// `xref::rebuild` recovered by scanning states no revisions, and inventing one would report
    /// this reader's synthesis as something the file said.
    ///
    /// The cost is one walk of the `/Prev` chain, the same work opening the file did, and empty
    /// object caches for each revision; it is a question a caller asks, never one
    /// [`Document::open`] computes.
    pub fn each_revision(&self, mut each: impl FnMut(&Document)) {
        crate::xref::walk_revisions(self.bytes(), self.limits(), |table| {
            each(&self.as_of(table.clone()));
        });
    }

    /// Where each state of the file ends, oldest first: the byte past the `%%EOF` that closed it. The
    /// file up to one of them is the file as somebody saved it, which [`Self::open_revision`] opens.
    ///
    /// **An end and not a cross-reference section.** Annex F's linearised file has two sections and was
    /// written once: the `startxref` after its first is 0 and names neither. So an end is a `startxref`
    /// that names a section of the chain, whichever section it stands behind (ADR 11332).
    ///
    /// Empty for a file whose chain cannot be read. The cost is a walk of the chain and a look behind
    /// each of its sections, so a caller asks once and keeps the answer.
    #[must_use]
    pub fn ends(&self) -> Vec<usize> {
        let file = self.bytes();
        let origin = self.xref().offset_origin();
        let mut sections: Vec<usize> = crate::xref::sections(file, self.limits())
            .iter()
            .map(|section| section.offset)
            .collect();
        sections.sort_unstable();
        let mut ends: Vec<usize> = sections
            .iter()
            .enumerate()
            .filter_map(|(place, section)| {
                // not a repair: behind the last section the file goes on to its own end.
                let until = sections
                    .get(place.saturating_add(1))
                    .copied()
                    .unwrap_or(file.len());
                let (named, end) = closed_by(file, *section..until)?;
                sections
                    .binary_search(&named.saturating_add(origin))
                    .is_ok()
                    .then_some(end)
            })
            .collect();
        ends.dedup();
        ends
    }
}

/// What §7.5.5's `startxref` in `range` names, and the byte past the `%%EOF` behind it: the first
/// that has both.
fn closed_by(file: &crate::FileBytes, range: std::ops::Range<usize>) -> Option<(usize, usize)> {
    const WORD: &[u8] = b"startxref";
    const EOF: &[u8] = b"%%EOF";
    /// The offset, the marker and the white space about them stand within this.
    const TAIL: usize = 64;
    /// How much of the file is looked at in one piece.
    const PIECE: usize = 64 * 1024;
    let mut at = range.start;
    while at < range.end {
        // A piece takes in the start of the next, so that a word across their border is met.
        let piece = file.read(at..at.saturating_add(PIECE + TAIL).min(file.len()));
        let words = piece
            .windows(WORD.len())
            .enumerate()
            .filter(|(_, bytes)| *bytes == WORD);
        for (found, _) in words {
            let behind = at.saturating_add(found).saturating_add(WORD.len());
            let tail = file.read(behind..behind.saturating_add(TAIL).min(file.len()));
            let digits: Vec<u8> = tail
                .iter()
                .copied()
                .skip_while(u8::is_ascii_whitespace)
                .take_while(u8::is_ascii_digit)
                .collect();
            // not a repair: a word with no number behind it names no section, so it is no end.
            let named = std::str::from_utf8(&digits)
                .ok()
                .and_then(|digits| digits.parse().ok());
            let marker = tail.windows(EOF.len()).position(|bytes| bytes == EOF);
            if let (Some(named), Some(marker)) = (named, marker) {
                let mut end = marker.saturating_add(EOF.len());
                // The marker is a line, and its end is its own.
                end = end.saturating_add(match tail.get(end..) {
                    Some([b'\r', b'\n', ..]) => 2,
                    Some([b'\r' | b'\n', ..]) => 1,
                    _ => 0,
                });
                return Some((named, behind.saturating_add(end)));
            }
        }
        at = at.saturating_add(PIECE);
    }
    None
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use crate::Document;

    /// A file written once and updated once is handed over twice, oldest first, each revision
    /// with its own trailer's `ID` and its own copy of the object the update replaced.
    #[test]
    fn an_updated_file_is_handed_over_once_per_revision_oldest_first() {
        let mut file = String::from("%PDF-1.7\n");
        let catalog = file.len();
        file.push_str("1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Mark (first) >>\nendobj\n");
        let pages = file.len();
        file.push_str("2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
        let first = file.len();
        let _ = write!(
            file,
            "xref\n0 3\n0000000000 65535 f \n{catalog:010} 00000 n \n{pages:010} 00000 n \n\
             trailer\n<< /Size 3 /Root 1 0 R /ID [<AA> <BB>] >>\nstartxref\n{first}\n%%EOF\n"
        );
        let replaced = file.len();
        file.push_str("1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Mark (second) >>\nendobj\n");
        let second = file.len();
        let _ = write!(
            file,
            "xref\n0 1\n0000000000 65535 f \n1 1\n{replaced:010} 00000 n \n\
             trailer\n<< /Size 3 /Root 1 0 R /Prev {first} /ID [<AA> <CC>] >>\n\
             startxref\n{second}\n%%EOF\n"
        );
        let once = file.find("%%EOF").expect("an end") + "%%EOF\n".len();
        let document = Document::open(file.into_bytes()).expect("the fixture is a valid PDF");
        assert_eq!(document.ends(), [once, document.bytes().len()]);
        let earlier = document
            .open_revision(document.bytes().prefix(once).expect("in memory"))
            .expect("the first state opens");
        let mark = earlier.catalog().expect("a catalog").get("Mark").cloned();
        assert_eq!(
            mark.and_then(|mark| mark.as_string().map(<[u8]>::to_vec)),
            Some(b"first".to_vec())
        );
        let mut seen = Vec::new();
        document.each_revision(|revision| {
            let catalog = revision.catalog().expect("each revision states a catalog");
            let mark = catalog
                .get("Mark")
                .and_then(|mark| mark.as_string().map(<[u8]>::to_vec));
            let changing = revision
                .trailer()
                .get("ID")
                .and_then(|id| id.as_array()?.get(1)?.as_string().map(<[u8]>::to_vec));
            seen.push((mark, changing));
        });
        assert_eq!(
            seen,
            [
                (Some(b"first".to_vec()), Some(vec![0xBB])),
                (Some(b"second".to_vec()), Some(vec![0xCC])),
            ]
        );
    }

    /// Annex F's file has two sections and one end, however its first page's section is closed.
    #[test]
    fn a_linearised_file_has_one_end() {
        let mut file = String::from("%PDF-1.7\n");
        let first = file.len();
        let section = |prev: &str| {
            format!(
                "xref\n0 1\n0000000000 65535 f \ntrailer\n<< /Size 3 /Root 1 0 R {prev} >>\nstartxref\n"
            )
        };
        // The offset of the second section, padded so that writing it moves nothing.
        let length = section("/Prev 0000000000").len() + "0\n%%EOF\n".len();
        let objects = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                       2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
        let main = first + length + objects.len();
        let _ = write!(
            file,
            "{}0\n%%EOF\n{objects}",
            section(&format!("/Prev {main:010}"))
        );
        assert_eq!(file.len(), main);
        let catalog = first + length;
        let pages = catalog + objects.find("2 0 obj").expect("the pages");
        let _ = write!(
            file,
            "xref\n0 3\n0000000000 65535 f \n{catalog:010} 00000 n \n{pages:010} 00000 n \n\
             trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{first}\n%%EOF\n"
        );
        let document = Document::open(file.into_bytes()).expect("the fixture is a valid PDF");
        assert_eq!(document.xref().section_offsets().len(), 2);
        assert_eq!(document.ends(), [document.bytes().len()]);
    }
}
