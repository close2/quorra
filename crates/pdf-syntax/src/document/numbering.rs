//! The number a writer gives a new object: one the file neither states nor names.
//!
//! ISO 32000-2 §7.3.10 makes a reference to an undefined object no error:
//!
//! > An indirect reference to an undefined object shall not be considered an error by a PDF
//! > processor; it shall be treated as a reference to the null object.
//!
//! So a number the file defines no object under may still be one it names, and an object given that
//! number would be what every such reference means from then on: a lost page becomes an annotation,
//! a lost part of a page's content becomes that annotation's appearance. A file cut short is full
//! of these, and the first object it lost has the number after the last one it kept (ADR 10334).
//!
//! What the sections state is [`XrefTable::past_every_stated_number`]. This adds what the objects
//! name, which takes one pass over the file, made once and at the first ask.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{Document, RECOVERY_DECODE_BUDGET};
use crate::lexer::{Lexer, Token};
use crate::object::{Dictionary, Object};
use crate::xref::{Location, MAX_XREF_ENTRIES, XrefTable};

/// How many numbers in a row have to be free of names for a writer to begin at the first of them.
///
/// It is what one writer may add before it could meet a name again, and what a single reference
/// far out, `8388607 0 R`, does not move the numbers past: a million, which is ten times the objects
/// of ISO 32000-2's own file.
const ROOM: u32 = 1 << 20;

/// The length up to which a file is searched whatever its table says.
///
/// A sound table's `/Size` is past every object the file defines, and Table 15 makes no statement
/// about what it names: a page taken out of a longer document by hand, or by a tool that left its
/// links in, names objects past it. **The search costs time in proportion to the file and its
/// objects**: 154 ms on ISO 32000-2's own file, 19 MB and 101 318 objects, and at most 42 ms on a
/// file of this length, once for each document and at the first thing a person adds
/// (`examples/named_number_cost`). A longer file is trusted at its `/Size`: of 170 such none names
/// a number past it (ADR 10334).
const SEARCHED_WHATEVER_THE_TABLE: usize = 1024 * 1024;

/// Every object number the file names, whether or not it defines an object under it.
#[derive(Debug, Default)]
pub(super) struct Named {
    /// The numbers, ascending, each once.
    numbers: Vec<u32>,
    /// Whether some part of the file could not be looked at.
    is_short: bool,
}

impl Document {
    /// The object number a writer gives the first object it adds to this file, and counts on from.
    ///
    /// No object, free entry or `/Size` of the file states it or a number after it, and no
    /// reference in the file names it or one of the million after it (§7.3.10, ADR 10334). Every
    /// writer in this tree that numbers a new object asks this or
    /// [`Self::next_object_number_searched`].
    ///
    /// **A long file with a sound table is trusted at its `/Size`**, which Table 15 makes "1 greater
    /// than the highest object number defined in the PDF file", so that adding a note to it does
    /// not read it from end to end. A writer that reads the whole file anyway asks
    /// [`Self::next_object_number_searched`].
    ///
    /// Where the file states or names numbers so high that none is left after them for an object a
    /// reader may be expected to hold ([`MAX_XREF_ENTRIES`]), the number is the first of a row that is
    /// free further down.
    #[must_use]
    pub fn next_object_number(&self) -> u32 {
        if self.bytes.len() > SEARCHED_WHATEVER_THE_TABLE
            && self.table_of_the_file().size_is_past_what_is_stated()
        {
            return self.xref.past_every_stated_number();
        }
        self.next_object_number_searched()
    }

    /// [`Self::next_object_number`], from a search of the file whatever its table says.
    #[must_use]
    pub fn next_object_number_searched(&self) -> u32 {
        let named = self.named.get_or_init(|| Arc::new(self.named_numbers()));
        unused_number(&self.xref, named)
    }

    /// Reads every reference the file holds: in each object found by its own header, whole or
    /// damaged, in each object stream, and in the trailer.
    ///
    /// Tokens are read and no object is built, so nothing is cached: a part that does not parse is
    /// one some other reading reports.
    fn named_numbers(&self) -> Named {
        let mut named = Named::default();
        named.of_dictionary(self.trailer(), 0);
        match self.whole_for_a_scan() {
            Some(input) => {
                let starts = crate::xref::object_header_offsets(input);
                let ends = starts.iter().skip(1).copied().chain([input.len()]);
                for (&start, end) in starts.iter().zip(ends) {
                    // not a repair: a header's stretch ends at the next header or with the input.
                    named.of_tokens(input.get(start..end).unwrap_or_default(), true);
                }
            }
            None => named.is_short = true,
        }
        let mut streams: BTreeSet<u32> = self.xref.object_streams().iter().copied().collect();
        streams.extend(self.xref.object_numbers().filter_map(|number| {
            match self.xref.location(number)? {
                Location::InStream { stream, .. } => Some(stream),
                Location::Offset(_) | Location::Supplied => None,
            }
        }));
        let mut decoded = 0_usize;
        for stream in streams {
            if decoded >= RECOVERY_DECODE_BUDGET {
                named.is_short = true;
                break;
            }
            // A stream that does not decode defines no object, and what it would have named is not
            // carried into any file a writer makes of this one.
            if let Some(data) = self.object_stream_data(stream) {
                decoded = decoded.saturating_add(data.len());
                named.of_tokens(&data, false);
            }
        }
        named.numbers.sort_unstable();
        named.numbers.dedup();
        named
    }
}

impl Named {
    /// Takes the references among the tokens of `bytes`, up to the first `stream` or `endobj` where
    /// they are `one_object`, and the number that object's header states.
    ///
    /// Read as tokens and not as an object, so that a value that does not parse ends nothing: the
    /// page of a file cut short is shown as the entries before the cut, and those name objects.
    fn of_tokens(&mut self, bytes: &[u8], one_object: bool) {
        let mut lexer = Lexer::new(bytes);
        let mut before: [Option<i64>; 2] = [None, None];
        while let Some(token) = lexer.next_token() {
            match token {
                Token::Integer(value) => {
                    before = [before[1], Some(value)];
                    continue;
                }
                Token::Keyword(b"R" | b"obj") => {
                    if let [Some(number), Some(_)] = before {
                        self.take(number);
                    }
                }
                Token::Keyword(b"stream" | b"endobj") if one_object => return,
                _ => {}
            }
            before = [None, None];
        }
    }

    /// Takes the references `dict` holds, as deep as a value nests before a parser gives it up.
    fn of_dictionary(&mut self, dict: &Dictionary, depth: usize) {
        for (_, value) in dict.iter() {
            self.of_value(value, depth);
        }
    }

    /// [`Self::of_dictionary`], of one value.
    fn of_value(&mut self, value: &Object, depth: usize) {
        if depth > crate::Limits::DEFAULT.max_depth {
            return;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Reference(id) => self.numbers.push(id.number),
            Object::Array(items) => {
                for item in items.iter() {
                    self.of_value(item, deeper);
                }
            }
            Object::Dictionary(dict) => self.of_dictionary(dict, deeper),
            Object::Stream(stream) => self.of_dictionary(&stream.dict, deeper),
            _ => {}
        }
    }

    /// Takes one number, where it is one an object may have.
    fn take(&mut self, number: i64) {
        if let Ok(number) = u32::try_from(number)
            // An object's neighbours name each other, so this keeps most repeats out of the list.
            && self.numbers.last() != Some(&number)
        {
            self.numbers.push(number);
        }
    }
}

/// The first number for a new object beside what `stated` states and `named` names.
fn unused_number(stated: &XrefTable, named: &Named) -> u32 {
    let mut next = stated.past_every_stated_number();
    if named.is_short {
        // What could not be read is not known to name nothing just past the last object.
        next = next.saturating_add(ROOM);
    }
    let after = named.numbers.partition_point(|&number| number < next);
    for &number in named.numbers.get(after..).unwrap_or_default() {
        if number.saturating_sub(next) >= ROOM {
            break;
        }
        next = number.saturating_add(1);
    }
    let most = u32::try_from(MAX_XREF_ENTRIES).unwrap_or(u32::MAX);
    if next <= most.saturating_sub(ROOM) {
        return next;
    }
    free_row(stated, named)
}

/// The first number of the first row of [`ROOM`] that nothing states and nothing names, or of the
/// longest row where a file leaves none that long.
fn free_row(stated: &XrefTable, named: &Named) -> u32 {
    let mut taken = stated.stated_spans();
    taken.extend(
        named
            .numbers
            .iter()
            .map(|&number| (number, u64::from(number).saturating_add(1))),
    );
    taken.sort_unstable();
    // Object 0 heads §7.5.4's free list and is no object's number.
    let mut at = 1_u64;
    let mut longest = (0_u64, 1_u64);
    let past_the_last = u64::from(u32::MAX).saturating_add(1);
    for (first, end) in taken.into_iter().chain([(u32::MAX, past_the_last)]) {
        let row = u64::from(first).saturating_sub(at);
        if row > longest.0 {
            longest = (row, at);
        }
        if row >= u64::from(ROOM) {
            break;
        }
        at = at.max(end);
    }
    u32::try_from(longest.1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `objects` one after another, and `end` after them.
    fn file(objects: &str, end: &str) -> Document {
        Document::open(format!("%PDF-1.7\n{objects}{end}").into_bytes()).expect("it opens")
    }

    const CATALOG: &str = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";

    /// `objects` with §7.5.4's table and a trailer stating `size`.
    fn tabled(objects: &[(u32, &str)], size: u32) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut table = String::from("xref\n0 1\n0000000000 65535 f \n");
        for (number, body) in objects {
            let _ = write!(table, "{number} 1\n{:010} 00000 n \n", out.len());
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        let at = out.len();
        let _ = write!(
            out,
            "{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        let document = Document::open(out.into_bytes()).expect("it opens");
        assert!(!document.xref().recovered_by_scan(), "its table is read");
        document
    }

    /// §7.3.10: each lost object a file cut short names stays undefined, wherever it is named: in
    /// an object that reads, in one that stops part-way, across a comment and in the trailer.
    #[test]
    fn a_number_a_file_cut_short_names_is_not_given_to_a_new_object() {
        let kids = "2 0 obj\n<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>\nendobj\n";
        assert_eq!(
            file(&format!("{CATALOG}{kids}"), "").next_object_number(),
            8
        );
        let cut = "3 0 obj\n<< /Type /Page /Annots 9 0 R /Contents [4 0 R";
        assert_eq!(
            file(&format!("{CATALOG}{kids}"), cut).next_object_number(),
            10
        );
        let split = "3 0 obj\n<< /Annots 11 % 40 0 R\n 0 R /T (50 0 R) >>\nendobj\n";
        assert_eq!(
            file(&format!("{CATALOG}{kids}"), split).next_object_number(),
            12
        );
        let trailer = "trailer\n<< /Root 1 0 R /Info 14 0 R >>\n";
        assert_eq!(
            file(&format!("{CATALOG}{kids}"), trailer).next_object_number(),
            15
        );
    }

    /// The header of an object that does not read states a number as a reference does.
    #[test]
    fn the_number_of_an_object_that_does_not_read_is_not_given_away() {
        let damaged = "6 0 obj\n<< /Type /Page /MediaBox [0 0 9 9";
        assert_eq!(file(CATALOG, damaged).next_object_number(), 7);
    }

    /// §7.5.7's objects have no header in the file, and what they name is found in their stream.
    #[test]
    fn a_number_named_in_an_object_stream_is_not_given_to_a_new_object() {
        let body = "2 0 << /Type /Pages /Kids [3 0 R 21 0 R] /Count 2 >>";
        let stream = format!(
            "4 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Length {} >>\nstream\n{body}\nendstream\nendobj\n",
            body.len()
        );
        assert_eq!(file(CATALOG, &stream).next_object_number(), 22);
    }

    /// A file with a sound table may name objects past its `/Size` too, and a short one is searched.
    #[test]
    fn a_short_file_with_a_sound_table_is_searched_as_well() {
        let pages = "<< /Type /Pages /Kids [] /Count 0 /Lost 3 0 R >>";
        let document = tabled(&[(1, "<< /Type /Catalog /Pages 2 0 R >>"), (2, pages)], 3);
        assert_eq!(document.xref().past_every_stated_number(), 3);
        assert_eq!(document.next_object_number(), 4);
    }

    /// One reference far out does not take the numbers there, and is never met: Table C.1 of ISO
    /// 32000-1 had 8,388,607 as the most objects a reader is expected to hold.
    #[test]
    fn a_name_far_out_is_left_where_it_is() {
        for far in ["8388607", "4294967295", "99999999999"] {
            let object = format!("2 0 obj\n<< /Lost [3 0 R {far} 0 R] >>\nendobj\n");
            assert_eq!(file(CATALOG, &object).next_object_number(), 4, "{far}");
        }
    }

    /// An object stated at the last number there is leaves none after it, so new ones go in the
    /// first row that is free, and no two of them share a number.
    #[test]
    fn a_file_that_states_the_last_number_there_is_still_takes_new_objects() {
        let last = tabled(
            &[
                (1, "<< /Type /Catalog /Pages 2 0 R >>"),
                (2, "<< /Type /Pages /Kids [] /Count 0 /Lost 3 0 R >>"),
                (u32::MAX, "null"),
            ],
            u32::MAX,
        );
        assert_eq!(last.xref().past_every_stated_number(), u32::MAX);
        assert_eq!(last.next_object_number(), 4);
    }

    /// Rows are weighed as the longest where a file leaves none of the length wanted.
    #[test]
    fn the_longest_row_is_taken_where_none_is_long_enough() {
        let step = usize::try_from(ROOM / 2).expect("it fits");
        let named = Named {
            numbers: (0..=u32::MAX)
                .step_by(step)
                .filter(|&number| number != ROOM)
                .chain([ROOM - 9])
                .collect::<BTreeSet<u32>>()
                .into_iter()
                .collect(),
            is_short: false,
        };
        let row = free_row(&XrefTable::default(), &named);
        assert_eq!(row, ROOM - 8, "the row without the name taken out");
    }

    /// What is asked of the document a supplement stands with is past the supplement as well.
    #[test]
    fn a_document_with_a_supplement_numbers_past_it() {
        let document = file(CATALOG, "2 0 obj\n<< /Lost 5 0 R >>\nendobj\n");
        let next = document.next_object_number();
        assert_eq!(next, 6);
        let held = super::super::Supplement::over(
            None,
            [(crate::object::ObjectId::new(next, 0), Object::Integer(1))].into(),
        );
        let standing = document.supplemented(Some(Arc::new(held)));
        assert_eq!(standing.next_object_number(), 7);
    }
}
