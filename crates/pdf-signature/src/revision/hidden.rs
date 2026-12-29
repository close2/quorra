//! Which bytes of the updates stand in a string, a comment or a stream's data, read as the syntax has them
//! and never as this reader repairs them.
//!
//! ISO 32000-2 §7.3.4.2, §7.2.4 and §7.3.8.1 make whatever one of those holds a part of it, so what looks
//! like an object's header there begins no object. That is a sentence about a file whose syntax holds.
//! Every repair moves the end of something: a byte that is no digit passed over in a hexadecimal string,
//! a number taken from the next header, a stream read where none may stand. So this scan repairs
//! nothing. **Where the bytes are not what the syntax has there, it stops, and nothing from that object on
//! is said to be hidden**, which refuses a change that could not be shown to be harmless (ADR 10499).

use std::ops::Range;

use pdf_syntax::{Limits, Object, Parser};

/// Where each of them stands, earliest first.
#[derive(Debug, Default)]
pub(super) struct HiddenBytes(Vec<Range<usize>>);

impl HiddenBytes {
    /// Whether the byte at `at` is in one.
    pub(super) fn holds(&self, at: usize) -> bool {
        let after = self.0.partition_point(|hidden| hidden.start <= at);
        after
            .checked_sub(1)
            .and_then(|before| self.0.get(before))
            .is_some_and(|hidden| at < hidden.end)
    }

    /// Those of `bytes` from `end`, where the signed bytes stop, `headers` being where each `N G obj`
    /// from there on begins, ascending.
    ///
    /// Reads every byte once.
    pub(super) fn of(bytes: &[u8], end: usize, headers: &[usize], limits: Limits) -> Self {
        let mut scan = Scan {
            bytes,
            headers,
            limits,
            at: end,
            open: Vec::new(),
            object: None,
            is_a_trailer_due: false,
            hidden: Vec::new(),
            settled: 0,
        };
        // A signed range ends in §7.5.5's `%%EOF`, a comment that goes on to the end of its line
        // whoever writes the rest of it.
        let line = bytes.get(..end).unwrap_or_default();
        let line = line
            .iter()
            .rposition(|&byte| is_an_end_of_line(byte))
            .map_or(line, |last| {
                line.get(last.saturating_add(1)..).unwrap_or_default()
            });
        if line.contains(&b'%') {
            scan.comment();
        }
        while scan.step().is_some() {}
        // An object that did not end hides nothing.
        scan.hidden.truncate(scan.settled);
        Self(scan.hidden)
    }
}

/// An object being read.
#[derive(Debug, Clone, Copy)]
struct Reading {
    /// Where its header stands.
    header: usize,
    /// How many values stand in it, an array or a dictionary counting as one and a number that may yet
    /// be a reference's as one too.
    values: usize,
    /// How many of [`Self::values`] are such numbers.
    numbers: usize,
    /// How many times its own dictionary names `/Length`.
    lengths: usize,
}

struct Scan<'a> {
    bytes: &'a [u8],
    headers: &'a [usize],
    limits: Limits,
    at: usize,
    /// The bracket each open array or dictionary closes with.
    open: Vec<u8>,
    object: Option<Reading>,
    /// Whether the keyword `trailer` was read and its dictionary was not (§7.5.5).
    is_a_trailer_due: bool,
    hidden: Vec<Range<usize>>,
    /// How many of [`Self::hidden`] are in objects read to their end, or between objects.
    settled: usize,
}

impl<'a> Scan<'a> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.at.saturating_add(ahead)).copied()
    }

    /// Passes over `count` bytes.
    fn pass(&mut self, count: usize) {
        self.at = self.at.saturating_add(count);
    }

    /// Passes over one token; `None` at the end of the bytes, and where they are not what the syntax
    /// has there.
    fn step(&mut self) -> Option<()> {
        let byte = self.peek(0)?;
        if is_white_space(byte) {
            self.pass(1);
            return Some(());
        }
        if byte == b'%' {
            self.comment();
            return Some(());
        }
        if self.headers.binary_search(&self.at).is_ok() {
            return self.header();
        }
        match (byte, self.peek(1)) {
            (b'(', _) => self.literal_string(),
            (b'<', Some(b'<')) => {
                self.pass(2);
                if self.object.is_none() && self.open.is_empty() && self.is_a_trailer_due {
                    self.is_a_trailer_due = false;
                    self.open.push(b'>');
                    return Some(());
                }
                self.opened(b'>')
            }
            (b'<', _) => self.hexadecimal_string(),
            (b'[', _) => {
                self.pass(1);
                self.opened(b']')
            }
            (b'>', Some(b'>')) => {
                self.pass(2);
                (self.open.pop()? == b'>').then_some(())
            }
            (b']', _) => {
                self.pass(1);
                (self.open.pop()? == b']').then_some(())
            }
            (b'/', _) => self.name(),
            _ if is_a_delimiter(byte) => None,
            _ => self.word(),
        }
    }

    fn opened(&mut self, closes_with: u8) -> Option<()> {
        self.counted()?;
        self.open.push(closes_with);
        Some(())
    }

    /// Counts what begins here as the object's value; `None` where none may stand. ISO 32000-2 §7.3.10
    /// has an object be one value, and §7.5.3 the body be objects, so that nothing but a trailer's
    /// dictionary is a value outside one.
    fn counted(&mut self) -> Option<()> {
        if self.open.is_empty() {
            let object = self.object.as_mut().filter(|object| object.values == 0)?;
            object.values = 1;
        }
        Some(())
    }

    /// Counts a number: the object's value, the second of the two a reference begins with, or, between
    /// the objects, one of a table's (§7.5.4) or the place `startxref` states.
    fn number(&mut self) -> Option<()> {
        if self.open.is_empty()
            && let Some(object) = &mut self.object
        {
            if object.values != object.numbers || object.values > 1 {
                return None;
            }
            object.values = object.values.saturating_add(1);
            object.numbers = object.values;
        }
        Some(())
    }

    /// Makes one value of the two numbers before an `R` (§7.3.10).
    fn reference(&mut self) -> Option<()> {
        if self.open.is_empty() {
            let object = self.object.as_mut().filter(|object| object.numbers == 2)?;
            (object.values, object.numbers) = (1, 0);
        }
        Some(())
    }

    /// Keeps the string, comment or data from `start` to here.
    fn hide(&mut self, start: usize) {
        self.hidden.push(start..self.at);
        if self.object.is_none() && self.open.is_empty() {
            self.settled = self.hidden.len();
        }
    }

    /// ISO 32000-2 §7.2.4: "all characters after the PERCENT SIGN and up to but not including the
    /// end-of-the-line marker".
    fn comment(&mut self) {
        let start = self.at;
        while self.peek(0).is_some_and(|byte| !is_an_end_of_line(byte)) {
            self.pass(1);
        }
        self.hide(start);
    }

    /// §7.3.4.2's literal string, whose brackets balance but for those a REVERSE SOLIDUS stands before.
    fn literal_string(&mut self) -> Option<()> {
        self.counted()?;
        let start = self.at;
        let mut depth = 0_usize;
        loop {
            match self.peek(0)? {
                b'\\' => self.pass(1),
                b'(' => depth = depth.saturating_add(1),
                b')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.pass(1);
            if depth == 0 {
                break;
            }
        }
        self.hide(start);
        Some(())
    }

    /// §7.3.4.3's hexadecimal string: digits, and the white-space it has a reader ignore.
    fn hexadecimal_string(&mut self) -> Option<()> {
        self.counted()?;
        let start = self.at;
        self.pass(1);
        while self.peek(0)? != b'>' {
            let byte = self.peek(0)?;
            if !byte.is_ascii_hexdigit() && !is_white_space(byte) {
                return None;
            }
            self.pass(1);
        }
        self.pass(1);
        self.hide(start);
        Some(())
    }

    /// The bytes from here to the next white-space or delimiter.
    fn regular(&mut self) -> &'a [u8] {
        let (bytes, start) = (self.bytes, self.at);
        while self
            .peek(0)
            .is_some_and(|byte| !is_white_space(byte) && !is_a_delimiter(byte))
        {
            self.pass(1);
        }
        bytes.get(start..self.at).unwrap_or_default()
    }

    fn name(&mut self) -> Option<()> {
        self.counted()?;
        self.pass(1);
        let is_own = self.open.len() == 1;
        let name = self.regular();
        // `/L#65ngth` is `/Length` (§7.3.5), and one spelling is enough to ask after.
        let (is_a_length, is_spelled) = (name == b"Length", name.contains(&b'#'));
        if let Some(object) = &mut self.object
            && is_own
            && (is_a_length || is_spelled)
        {
            object.lengths = object.lengths.saturating_add(1);
        }
        Some(())
    }

    /// A header: the object before it ends here at the latest, and has to have its one value.
    ///
    /// §7.3.10 has `endobj` stand before it. An object that lacks the word is left at the header that
    /// follows: its strings are strings all the same.
    fn header(&mut self) -> Option<()> {
        if !self.open.is_empty() || self.object.is_some_and(|object| object.values != 1) {
            return None;
        }
        self.settled = self.hidden.len();
        self.object = Some(Reading {
            header: self.at,
            values: 0,
            numbers: 0,
            lengths: 0,
        });
        for _ in 0..2 {
            let number = self.regular();
            if number.is_empty() || !number.iter().all(u8::is_ascii_digit) {
                return None;
            }
            while self.peek(0).is_some_and(is_white_space) {
                self.pass(1);
            }
        }
        (self.regular() == b"obj").then_some(())
    }

    /// A number or a keyword.
    fn word(&mut self) -> Option<()> {
        let is_outermost = self.open.is_empty();
        let object = self.object;
        match self.regular() {
            b"endobj" if is_outermost && object.is_some_and(|object| object.values == 1) => {
                self.object = None;
                self.settled = self.hidden.len();
            }
            b"stream" if is_outermost => return self.data(object?),
            // What a table and a trailer have between the objects (§7.5.4, §7.5.5).
            b"trailer" if is_outermost && object.is_none() => self.is_a_trailer_due = true,
            b"xref" | b"startxref" | b"f" | b"n" if is_outermost && object.is_none() => {}
            b"true" | b"false" | b"null" => self.counted()?,
            b"R" => self.reference()?,
            word if is_a_number(word) => self.number()?,
            _ => return None,
        }
        Some(())
    }

    /// The data of the stream `object`, the keyword before it read. It ends where the one `/Length` of its
    /// dictionary says and `endstream` stands (§7.3.8.1, Table 5). Where the length is another object's, or
    /// is said twice, two readers may take it to end in two places.
    fn data(&mut self, object: Reading) -> Option<()> {
        if object.values != 1 || object.lengths != 1 {
            return None;
        }
        // "The keyword stream … shall be followed by an end-of-line marker consisting of either a CARRIAGE
        // RETURN and a LINE FEED or just a LINE FEED, and not by a CARRIAGE RETURN alone."
        match (self.peek(0)?, self.peek(1)) {
            (b'\n', _) => self.pass(1),
            (b'\r', Some(b'\n')) => self.pass(2),
            _ => return None,
        }
        let mut parser = Parser::at(self.bytes, object.header, self.limits);
        // not a repair: what the parser does not take ends the scan, and nothing is hidden from there on.
        let (_, Object::Stream(stream)) = parser.parse_indirect_object().ok()? else {
            return None;
        };
        let length = stream.dict.get("Length")?.as_integer()?;
        let start = self.at;
        // not a repair: likewise, for a length that is no length.
        self.pass(usize::try_from(length).ok()?);
        let end = self.at;
        // "There should be an end-of-line marker after the data and before endstream; this marker shall
        // not be included in the stream length."
        match (self.peek(0)?, self.peek(1)) {
            (b'\r', Some(b'\n')) => self.pass(2),
            (b'\r' | b'\n', _) => self.pass(1),
            _ => {}
        }
        if self.regular() != b"endstream" {
            return None;
        }
        self.hidden.push(start..end);
        Some(())
    }
}

/// ISO 32000-2 §7.2.3's Table 1.
const fn is_white_space(byte: u8) -> bool {
    matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)
}

/// §7.2.3's Table 2.
const fn is_a_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

/// §7.2.3's two end-of-line characters.
const fn is_an_end_of_line(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// §7.3.3's numbers: digits with one sign before them and one PERIOD among them at the most.
fn is_a_number(word: &[u8]) -> bool {
    let digits = match word {
        [b'+' | b'-', rest @ ..] => rest,
        _ => word,
    };
    let is_a_period = |byte: &u8| *byte == b'.';
    digits.iter().any(u8::is_ascii_digit)
        && digits.split(is_a_period).count() <= 2
        && digits
            .split(is_a_period)
            .all(|part| part.iter().all(u8::is_ascii_digit))
}

#[cfg(test)]
mod tests {
    use super::{HiddenBytes, Limits};

    /// Whether the last `7 0 obj` of `text`, every `N 0 obj` in it given as a header, is hidden.
    fn hides_the_last(text: &str) -> bool {
        let headers: Vec<usize> = text
            .match_indices(" 0 obj")
            .map(|(at, _)| {
                let digits = text.as_bytes()[..at].iter().rev();
                at.saturating_sub(digits.take_while(|byte| byte.is_ascii_digit()).count())
            })
            .collect();
        let last = text.rfind("7 0 obj").expect("a header");
        HiddenBytes::of(text.as_bytes(), 0, &headers, Limits::default()).holds(last)
    }

    /// What the scan passes over, and each thing that ends it (ISO 32000-2 §7.3.4, §7.3.5, §7.3.8.1).
    #[test]
    fn the_scan_passes_over_what_the_syntax_has_and_stops_at_the_rest() {
        let object = "61 0 obj (7 0 obj) endobj";
        for (before, is_passed) in [
            ("", true),
            (
                "60 0 obj << /A [1 -2.5 true null /B 6 0 R <4 1>] >> endobj ",
                true,
            ),
            (
                "60 0 obj << /Length 3 >>\nstream\nabc\nendstream endobj ",
                true,
            ),
            (
                "60 0 obj << /Length 3 >>\r\nstream\r\nabcendstream endobj ",
                true,
            ),
            // One spelling of the length and a second that a reader may miss.
            (
                "60 0 obj << /L#65ngth 3 /Length 3 >>\nstream\nabc\nendstream endobj ",
                false,
            ),
            // The keyword is not to be followed by a CARRIAGE RETURN alone.
            (
                "60 0 obj << /Length 3 >>\nstream\rabc\nendstream endobj ",
                false,
            ),
            (
                "60 0 obj << /Length 2 >>\nstream\nabc\nendstream endobj ",
                false,
            ),
            // A bracket that another one closes.
            ("60 0 obj [ 1 >> endobj ", false),
            ("60 0 obj << /A 1 ] endobj ", false),
            // What is no header.
            ("60 0 objx ", false),
            (
                "60 0 obj true endobj xref 0 1 0000000000 65535 f trailer << >> startxref 9 ",
                true,
            ),
        ] {
            assert_eq!(
                hides_the_last(&format!("{before}{object}")),
                is_passed,
                "{before}"
            );
        }
        let data = "60 0 obj << /Length 7 >>\nstream\n7 0 obj\nendstream endobj";
        assert!(hides_the_last(data));
        assert!(!hides_the_last("61 0 objx (7 0 obj)"));
        assert!(!hides_the_last("60 0 obj 7 0 obj"));
    }
}
