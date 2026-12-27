//! Which bytes of the updates stand in a string or a comment, read as the syntax has them and never as
//! this reader repairs them.
//!
//! ISO 32000-2 §7.3.4.2 and §7.2.4 make whatever a string or a comment holds a part of it, so what looks
//! like an object's header there begins no object. That is a sentence about a file whose syntax holds.
//! Every repair moves the end of something: a byte that is no digit passed over in a hexadecimal string,
//! a number taken from the next header, a stream read where none may stand. So this scan repairs
//! nothing. **Where the bytes are not what the syntax has there, it stops, and nothing from that object on
//! is said to be hidden**, which refuses a change that could not be shown to be harmless (ADR 10499).

use pdf_syntax::{Limits, Object, Parser};

/// A string or a comment, and where it stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hidden {
    start: usize,
    end: usize,
    /// The header of the object it is in; `None` for a comment between the objects.
    pub(super) object: Option<usize>,
}

/// Every one of them, earliest first.
#[derive(Debug, Default)]
pub(super) struct HiddenBytes(Vec<Hidden>);

impl HiddenBytes {
    /// The string or comment that the byte at `at` is in.
    pub(super) fn around(&self, at: usize) -> Option<Hidden> {
        let after = self.0.partition_point(|hidden| hidden.start <= at);
        let hidden = self.0.get(after.checked_sub(1)?)?;
        (at < hidden.end).then_some(*hidden)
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
    /// How many tokens stand in it outside every array and dictionary, each of those counting as one.
    values: usize,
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
    hidden: Vec<Hidden>,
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
                self.opened(b'>');
                Some(())
            }
            (b'<', _) => self.hexadecimal_string(),
            (b'[', _) => {
                self.pass(1);
                self.opened(b']');
                Some(())
            }
            (b'>', Some(b'>')) => {
                self.pass(2);
                (self.open.pop()? == b'>').then_some(())
            }
            (b']', _) => {
                self.pass(1);
                (self.open.pop()? == b']').then_some(())
            }
            (b'/', _) => {
                self.name();
                Some(())
            }
            _ if is_a_delimiter(byte) => None,
            _ => self.word(),
        }
    }

    fn opened(&mut self, closes_with: u8) {
        self.counted();
        self.open.push(closes_with);
    }

    /// Counts what begins here as one of the object's own values.
    fn counted(&mut self) {
        if self.open.is_empty()
            && let Some(object) = &mut self.object
        {
            object.values = object.values.saturating_add(1);
        }
    }

    /// Keeps the string or comment from `start` to here.
    fn hide(&mut self, start: usize) {
        self.hidden.push(Hidden {
            start,
            end: self.at,
            object: self.object.map(|object| object.header),
        });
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
        self.counted();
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
        self.counted();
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

    fn name(&mut self) {
        self.counted();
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
    }

    /// A header: the object before it ends here at the latest, and has to have a value.
    ///
    /// §7.3.10 has `endobj` stand before it. An object that lacks the word is left at the header that
    /// follows: its strings are strings all the same.
    fn header(&mut self) -> Option<()> {
        if !self.open.is_empty() || self.object.is_some_and(|object| object.values == 0) {
            return None;
        }
        self.settled = self.hidden.len();
        self.object = Some(Reading {
            header: self.at,
            values: 0,
            lengths: 0,
        });
        // The two numbers and the word, which `headers` found with white-space alone between them.
        for _ in 0..3 {
            self.regular();
            while self.peek(0).is_some_and(is_white_space) {
                self.pass(1);
            }
        }
        Some(())
    }

    /// A number or a keyword.
    fn word(&mut self) -> Option<()> {
        let is_outermost = self.open.is_empty();
        let object = self.object;
        match self.regular() {
            b"endobj" if is_outermost && object.is_some_and(|object| object.values > 0) => {
                self.object = None;
                self.settled = self.hidden.len();
            }
            b"stream" if is_outermost => return self.data(object?),
            // What a table and a trailer have between the objects (§7.5.4, §7.5.5).
            b"xref" | b"trailer" | b"startxref" | b"f" | b"n"
                if is_outermost && object.is_none() => {}
            b"true" | b"false" | b"null" | b"R" => self.counted(),
            word if is_a_number(word) => self.counted(),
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
        // not a repair: likewise, for a length that is no length.
        self.pass(usize::try_from(length).ok()?);
        // "There should be an end-of-line marker after the data and before endstream; this marker shall
        // not be included in the stream length."
        match (self.peek(0)?, self.peek(1)) {
            (b'\r', Some(b'\n')) => self.pass(2),
            (b'\r' | b'\n', _) => self.pass(1),
            _ => {}
        }
        (self.regular() == b"endstream").then_some(())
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
