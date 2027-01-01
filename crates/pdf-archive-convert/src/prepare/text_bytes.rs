//! The bytes of a string that its text string encoding defines no character for, apart from the
//! rest (ISO 32000-2 §7.9.2.2, ADR 9857).
//!
//! A string that holds such a byte is not a text string, and a packet stating a replacement
//! character would hold one the file does not. The rest of its bytes are defined, so a value is not
//! lost for one byte: what is defined moves, and what is not is named.
//!
//! **Zero bytes at the end are apart from the others.** A program that writes its own string
//! terminator leaves one, `PDFDocEncoding` defines no character for it, and nothing follows it: no
//! character is lost with it.

use std::fmt::Write as _;

use pdf_syntax::text_string::{is_text_string, text_string};

/// The prefix §7.9.2.2.1 marks a UTF-16BE string with.
const UTF16BE: [u8; 2] = [0xFE, 0xFF];
/// The prefix §7.9.2.2.1 marks a UTF-8 string with.
const UTF8: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// The most undefined bytes written out one by one; the rest are counted.
const MOST_WRITTEN: usize = 64;

/// What was not carried of a string the rest of which was.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOff {
    /// How many zero bytes stood at the end.
    pub zeros: usize,
    /// The other bytes no packet can hold a character for, each with its offset in the string.
    pub undefined: Vec<(usize, u8)>,
}

impl LeftOff {
    /// Whether every byte was carried.
    pub(super) const fn is_empty(&self) -> bool {
        self.zeros == 0 && self.undefined.is_empty()
    }

    /// The undefined bytes in hexadecimal digits, each after the offset it stood at.
    pub(super) fn hexadecimal(&self) -> String {
        let mut out = String::new();
        for (index, (at, byte)) in self.undefined.iter().take(MOST_WRITTEN).enumerate() {
            let lead = if index == 0 { "" } else { ", " };
            // Writing into a `String` cannot fail.
            let _ = write!(out, "{lead}{byte:02X} at {at}");
        }
        if let Some(more) = self
            .undefined
            .len()
            .checked_sub(MOST_WRITTEN)
            .filter(|more| *more > 0)
        {
            let _ = write!(out, ", and {more} more");
        }
        out
    }

    /// The report's words for the entry whose value this is of.
    #[must_use]
    pub fn sentence(&self, key: &str) -> String {
        let mut parts = Vec::new();
        if self.zeros > 0 {
            parts.push(format!(
                "{} zero byte(s) at its end were left off, which hold no character",
                self.zeros
            ));
        }
        if !self.undefined.is_empty() {
            parts.push(format!(
                "{} byte(s) no packet can hold a character for were left out",
                self.undefined.len()
            ));
        }
        format!("{key}: {}", parts.join("; "))
    }
}

/// How many zero bytes stand at the end of a string in `PDFDocEncoding`, which defines no
/// character for the byte 0 (Table D.2, `doc/questions/A2691`).
///
/// None of a string under another encoding's prefix: U+0000 is a character there, which a packet
/// cannot hold, and [`defined`] leaves it out as one of the bytes the row is asked about.
pub(in super::super) fn zeros_at_the_end(bytes: &[u8]) -> usize {
    if bytes.starts_with(&UTF16BE) || bytes.starts_with(&UTF8) {
        return 0;
    }
    bytes.iter().rev().take_while(|byte| **byte == 0).count()
}

/// How many bytes the U+0000 characters at the end of a string under a Unicode prefix take: the
/// same terminator, written in that encoding's units, so U+0100's second byte is not one.
fn terminator_under_a_prefix(bytes: &[u8]) -> usize {
    if let Some(body) = bytes.strip_prefix(&UTF16BE) {
        let (units, rest) = body.as_chunks::<2>();
        if rest.iter().any(|byte| *byte != 0) {
            return 0;
        }
        let pairs = units
            .iter()
            .rev()
            .take_while(|unit| **unit == [0, 0])
            .count();
        return pairs.saturating_mul(2).saturating_add(rest.len());
    }
    bytes.strip_prefix(&UTF8).map_or(0, |body| {
        body.iter().rev().take_while(|byte| **byte == 0).count()
    })
}

/// The text of `bytes` without the bytes no packet can hold a character for, and those bytes: the
/// ones the encoding defines none for, and the U+0000 a string under a Unicode prefix ends in.
///
/// The text is [`text_string`]'s of the bytes kept, under the prefix they stood under, so a string
/// all of whose bytes are defined reads as every other caller reads it.
pub(in super::super) fn defined(bytes: &[u8]) -> (String, Vec<(usize, u8)>) {
    let (bytes, terminator) =
        bytes.split_at(bytes.len().saturating_sub(terminator_under_a_prefix(bytes)));
    let (text, mut undefined) = defined_before_a_terminator(bytes);
    undefined.extend((bytes.len()..).zip(terminator.iter().copied()));
    (text, undefined)
}

/// [`defined`], of a string no terminator ends.
fn defined_before_a_terminator(bytes: &[u8]) -> (String, Vec<(usize, u8)>) {
    if is_text_string(bytes) {
        return (text_string(bytes), Vec::new());
    }
    let mut kept = Vec::with_capacity(bytes.len());
    let mut undefined = Vec::new();
    let mut leave_out = |at: usize, bytes: &[u8]| {
        for (offset, byte) in bytes.iter().enumerate() {
            undefined.push((at.saturating_add(offset), *byte));
        }
    };
    if let Some(body) = bytes.strip_prefix(&UTF16BE) {
        kept.extend_from_slice(&UTF16BE);
        let (units, rest) = body.as_chunks::<2>();
        let unit = |index: usize| units.get(index).map(|unit| u16::from_be_bytes(*unit));
        let offset = |index: usize| index.saturating_mul(2).saturating_add(UTF16BE.len());
        let mut index = 0;
        while let Some(first) = unit(index) {
            let next = index.saturating_add(1);
            let width = match first {
                0xD800..=0xDBFF
                    if unit(next).is_some_and(|low| (0xDC00..=0xDFFF).contains(&low)) =>
                {
                    2
                }
                0xD800..=0xDFFF => 0,
                _ => 1,
            };
            if width == 0 {
                leave_out(offset(index), &first.to_be_bytes());
                index = next;
                continue;
            }
            let end = index.saturating_add(width);
            for unit in units.get(index..end).unwrap_or_default() {
                kept.extend_from_slice(unit);
            }
            index = end;
        }
        leave_out(offset(units.len()), rest);
    } else if let Some(body) = bytes.strip_prefix(&UTF8) {
        kept.extend_from_slice(&UTF8);
        let mut at = UTF8.len();
        for chunk in body.utf8_chunks() {
            kept.extend_from_slice(chunk.valid().as_bytes());
            at = at.saturating_add(chunk.valid().len());
            leave_out(at, chunk.invalid());
            at = at.saturating_add(chunk.invalid().len());
        }
    } else {
        for (at, byte) in bytes.iter().enumerate() {
            if is_text_string(std::slice::from_ref(byte)) {
                kept.push(*byte);
            } else {
                leave_out(at, std::slice::from_ref(byte));
            }
        }
        // What is left may begin with the bytes that mark another encoding only because a byte
        // before them went, and would then be read as that encoding: nothing of it is taken.
        if kept.starts_with(&UTF16BE) || kept.starts_with(&UTF8) {
            return (String::new(), bytes.iter().copied().enumerate().collect());
        }
    }
    (text_string(&kept), undefined)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PDFDocEncoding` defines no character for a zero byte, and the two Unicode encodings do.
    #[test]
    fn zeros_at_the_end_are_the_ones_pdfdocencoding_defines_nothing_for() {
        assert_eq!(zeros_at_the_end(b"Report\0"), 1);
        assert_eq!(zeros_at_the_end(b"Re\0port"), 0);
        assert_eq!(zeros_at_the_end(b"\0\0"), 2);
        assert_eq!(zeros_at_the_end(b"\xEF\xBB\xBFab\0\0"), 0);
        assert_eq!(zeros_at_the_end(b"\xFE\xFF\x00A\x00\x00"), 0);
    }

    /// U+0100 ends in a zero byte in UTF-16BE that is half of a character.
    #[test]
    fn a_terminator_under_a_prefix_is_counted_in_the_encodings_units() {
        assert_eq!(terminator_under_a_prefix(b"\xEF\xBB\xBFab\0\0"), 2);
        assert_eq!(terminator_under_a_prefix(b"\xFE\xFF\x00A\x00\x00"), 2);
        assert_eq!(terminator_under_a_prefix(b"\xFE\xFF\x00A\x00"), 1);
        assert_eq!(terminator_under_a_prefix(b"\xFE\xFF\x01\x00"), 0);
        assert_eq!(terminator_under_a_prefix(b"\xFE\xFF\x01\x00\x00"), 1);
        assert_eq!(terminator_under_a_prefix(b"\xFE\xFF\x00A\x07"), 0);
        assert_eq!(
            defined(b"\xFE\xFF\x00A\x00\x00"),
            ("A".to_owned(), vec![(4, 0), (5, 0)])
        );
    }

    #[test]
    fn the_defined_bytes_are_kept_and_the_others_named_with_their_place() {
        assert_eq!(defined(b"plain"), ("plain".to_owned(), Vec::new()));
        assert_eq!(defined(b"Re\x01port"), ("Report".to_owned(), vec![(2, 1)]));
        assert_eq!(
            defined(b"\xFE\xFF\xD8\x00\x00A"),
            ("A".to_owned(), vec![(2, 0xD8), (3, 0)])
        );
        assert_eq!(
            defined(b"\xFE\xFF\xD8\x3D\xDE\x00\x07"),
            ("\u{1F600}".to_owned(), vec![(6, 7)])
        );
        assert_eq!(
            defined(b"\xEF\xBB\xBFa\xFFb"),
            ("ab".to_owned(), vec![(4, 0xFF)])
        );
        assert_eq!(
            defined(b"\x01\xFE\xFF\x00").0,
            "",
            "no other encoding is entered"
        );
    }

    #[test]
    fn the_bytes_are_written_in_hexadecimal_up_to_a_bound() {
        let left = LeftOff {
            zeros: 0,
            undefined: (0..70).map(|at| (at, 0x7F)).collect(),
        };
        let text = left.hexadecimal();
        assert!(text.starts_with("7F at 0, 7F at 1, "), "{text}");
        assert!(text.ends_with(", and 6 more"), "{text}");
    }
}
