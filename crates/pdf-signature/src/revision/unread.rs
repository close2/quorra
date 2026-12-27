//! Whether an object read away from its entry is what the updates say of it.
//!
//! Where the object an entry leads to does not parse, `Document::get` answers with the last object of that
//! number that does (ISO 32000-2 §7.3.10 begins every object with its own number), or with null. Nothing in
//! that answer says that another writing was passed over, and another program may show that one.
//!
//! **One list, and one rule for leaving it** (ADR 10499). On the list is every place in the updates' bytes
//! that this project's own readers could take for a writing of an object: the parser, the scan for headers,
//! and the rebuild of a table with its object streams. A place that stands after the object found is a change
//! nobody can rank, unless the syntax has it inside a string, a comment or a stream's data ([`HiddenBytes`]).
//! One before it, or inside one of those, matters where the entry leads at least as near to it.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::xref::Location;
use pdf_syntax::{Document, FoundAt, Lexer, Limits, Object, Packed, Parser, Token};

use super::hidden::HiddenBytes;
use super::{placement, steps};

/// Most bytes read of object streams, beside as many as the file has, to say which objects are in them. Past it
/// each may hold any, which refuses a change that could not be shown to be harmless.
const DECODED: usize = 16 << 20;

/// What the updates wrote of the objects this reader finds away from their entries.
#[derive(Debug)]
pub(super) struct Written<'a> {
    signed: &'a Document,
    current: &'a Document,
    /// Read once, and only where an object was found away from its entry.
    places: OnceCell<Places>,
    /// Where each object stream asked after was found: each of its members asks.
    streams: RefCell<BTreeMap<u32, Option<FoundAt>>>,
    /// What was answered of each object.
    answered: RefCell<BTreeMap<u32, bool>>,
}

impl<'a> Written<'a> {
    pub(super) fn of(signed: &'a Document, current: &'a Document) -> Self {
        Self {
            signed,
            current,
            places: OnceCell::new(),
            streams: RefCell::default(),
            answered: RefCell::default(),
        }
    }

    /// Whether what this reader finds for object `number`, away from its entry or not at all, may not be what
    /// the updates say of it. An object found at its entry is what every program finds.
    ///
    /// An object of an object stream is written where its stream is (§7.5.7), so where the stream was found
    /// away from its entry the question is asked of both.
    pub(super) fn is_an_older_writing(&self, number: u32) -> bool {
        let known = self.answered.borrow().get(&number).copied();
        known.unwrap_or_else(|| {
            let is_older = self.with_its_stream(number);
            self.answered.borrow_mut().insert(number, is_older);
            is_older
        })
    }

    fn with_its_stream(&self, number: u32) -> bool {
        let entry = placement(self.current.xref(), number).map(|(offset, _)| offset);
        if let Some(Location::InStream { stream, .. }) = self.current.xref().location(number)
            && let Some(FoundAt::Offset(found)) = self.stream_found_at(stream)
            && entry != Some(found)
            && (self.is_an_older_writing(stream) || self.is_passed_over(number, found, entry))
        {
            return true;
        }
        match self.current.found_at(number) {
            None => {
                entry.is_some_and(|entry| self.is_of_the_updates(entry))
                    || !matches!(
                        self.signed.get(self.signed.defined_id(number)),
                        Object::Null
                    )
                    || self.is_passed_over(number, 0, None)
            }
            Some(FoundAt::Offset(found)) => {
                entry != Some(found) && self.is_passed_over(number, found, entry)
            }
            Some(FoundAt::AMember) => false,
        }
    }

    /// Whether the updates may have written object `number` elsewhere than at `found`, where this reader
    /// found it (or nowhere, at zero), its entry being for `entry`.
    fn is_passed_over(&self, number: u32, found: usize, entry: Option<usize>) -> bool {
        let entry = entry.filter(|&entry| self.is_of_the_updates(entry));
        entry.is_some_and(|entry| {
            found < self.signed.bytes().len() || self.leads_to_it(number, entry)
        }) || self.places().hold_another(number, found, entry)
    }

    fn is_of_the_updates(&self, at: usize) -> bool {
        at >= self.signed.bytes().len()
    }

    /// Whether `entry`, where object `number` was not read, has that object's header all the same: read as
    /// any reader reads one, comments between its tokens and all.
    fn leads_to_it(&self, number: u32, entry: usize) -> bool {
        self.current.bytes().whole().is_ok_and(|bytes| {
            let mut lexer = Lexer::at(bytes, entry);
            lexer.next_token() == Some(Token::Integer(i64::from(number)))
                && matches!(lexer.next_token(), Some(Token::Integer(_)))
                && lexer.next_token() == Some(Token::Keyword(b"obj"))
        })
    }

    fn stream_found_at(&self, stream: u32) -> Option<FoundAt> {
        let known = self.streams.borrow().get(&stream).copied();
        known.unwrap_or_else(|| {
            let found = self.current.found_at(stream);
            self.streams.borrow_mut().insert(stream, found);
            found
        })
    }

    fn places(&self) -> &Places {
        self.places.get_or_init(|| {
            let bytes = self.current.bytes().whole();
            bytes.map_or(Places::NotLookedFor, |bytes| {
                Places::of(bytes, self.signed.bytes().len(), self.current)
            })
        })
    }
}

/// Where in the updates' bytes an object may be written.
#[derive(Debug)]
enum Places {
    /// The file could not be held whole, so nobody looked.
    NotLookedFor,
    Found {
        /// Those that are one object's, by its number.
        by_number: BTreeMap<u32, Vec<usize>>,
        /// Those that may be any object's.
        of_any: BTreeSet<usize>,
        /// What the syntax has inside something else.
        hidden: HiddenBytes,
        /// The last of [`Self::Found::of_any`] that is not.
        last_of_any: Option<usize>,
    },
}

/// What a header is followed by.
enum Read {
    /// No object.
    Nothing,
    /// A value that the end of the bytes read may have cut, as it ends a string that nothing closes.
    Cut(Object),
    /// An object.
    Whole(Object),
}

impl Places {
    /// Those in `bytes` from `end` on, the bytes of `document`.
    ///
    /// * A header is its number's ([`headers`]), whatever follows it.
    /// * An object stream is each of its members' (§7.5.7), whether or not a table names it.
    /// * What does not parse and has a `stream` in it may be an object stream that holds any object, and so
    ///   may one whose members were not read.
    /// * An `obj` that a comment may part from its numbers may be any object's.
    ///
    /// Each object is read up to the next header, and over the rest of the file only where that did not give
    /// it to its end, because a string may hold what looks like a header. The second reading is
    /// paid from an allowance of the file's length: `1 0 obj (` written over and over would read the
    /// file once for every header. An object the allowance no longer reaches is one that does not parse.
    fn of(bytes: &[u8], end: usize, document: &Document) -> Self {
        let limits = document.limits();
        let (headers, behind_a_comment) = headers(bytes, end);
        let starts: Vec<usize> = headers.iter().map(|&(start, _)| start).collect();
        let hidden = HiddenBytes::of(bytes, end, &starts, limits);
        let mut of_any: BTreeSet<usize> = behind_a_comment.into_iter().collect();
        let mut by_number: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for &(start, number) in &headers {
            match number {
                Some(number) => by_number.entry(number).or_default().push(start),
                None => {
                    of_any.insert(start);
                }
            }
        }
        // What stands inside something else is no object, so it is not read for one.
        let written: Vec<usize> = starts
            .iter()
            .copied()
            .filter(|&start| !hidden.holds(start))
            .collect();
        let mut allowance = bytes.len();
        let mut left = bytes.len().saturating_add(DECODED);
        let follows = |from: &[usize], start: usize| {
            let next = from.partition_point(|&other| other <= start);
            // not a repair: what follows the last header is the rest of the file.
            from.get(next).copied().unwrap_or(bytes.len())
        };
        for &start in &written {
            let next = follows(&starts, start);
            let (mut read, _) = read_from(bytes, start, next, limits);
            if !matches!(read, Read::Whole(_)) && next < bytes.len() && allowance > 0 {
                let (over_the_rest, examined) = read_from(bytes, start, bytes.len(), limits);
                allowance = allowance.saturating_sub(examined);
                if !matches!(over_the_rest, Read::Nothing) {
                    read = over_the_rest;
                }
            }
            let may_hold_any = match read {
                // Read once more, by the document, which has the key of an encrypted file. Many may state one
                // long stretch of the file as their data, so what each takes is counted, and where one of
                // them was not read no other is.
                Read::Whole(Object::Stream(stream))
                    if left > 0 && Packed::may_be_in(&stream.dict) =>
                {
                    if let Packed::Holding { numbers, read } = document.packed_at(start, left) {
                        left = left.saturating_sub(read);
                        for number in numbers {
                            by_number.entry(number).or_default().push(start);
                        }
                        false
                    } else {
                        left = 0;
                        true
                    }
                }
                Read::Whole(Object::Stream(stream)) | Read::Cut(Object::Stream(stream)) => {
                    Packed::may_be_in(&stream.dict)
                }
                Read::Whole(_) | Read::Cut(_) => false,
                Read::Nothing => {
                    let own = bytes.get(start..follows(&written, start));
                    // not a repair: a place in `bytes`, so the default is never taken.
                    let mut words = own.unwrap_or_default().windows(6);
                    words.any(|word| word == b"stream")
                }
            };
            if may_hold_any {
                of_any.insert(start);
            }
        }
        let last_of_any = of_any.iter().rev().find(|&&at| !hidden.holds(at)).copied();
        Self::Found {
            by_number,
            of_any,
            hidden,
            last_of_any,
        }
    }

    /// Whether one that is not `found` may be a writing of object `number`: it stands after `found` and not
    /// inside something else, or `entry` leads at least as near to it as to `found`.
    ///
    /// A program that looks for the header about the entry finds the nearest one, whatever it stands in and
    /// whether or not a later one can be read. In a comment of the object found it was never compared, and
    /// in a string of it the entry leads elsewhere all the same.
    fn hold_another(&self, number: u32, found: usize, entry: Option<usize>) -> bool {
        let Self::Found {
            by_number,
            of_any,
            hidden,
            last_of_any,
        } = self
        else {
            return true;
        };
        // What this reader took for the object is itself inside something else.
        if hidden.holds(found) || last_of_any.is_some_and(|last| last > found) {
            return true;
        }
        let is_near = |at: usize| {
            entry.is_some_and(|entry| entry.abs_diff(at) <= entry.abs_diff(found)) && at != found
        };
        // Each object asks after those that may be any's, so not one by one: the nearest on either side of
        // the entry answers for its side.
        let is_led_to_one = entry.is_some_and(|entry| {
            let before = of_any.range(..entry).next_back();
            let after = of_any.range(entry..).next();
            before.into_iter().chain(after).any(|&at| is_near(at))
        });
        is_led_to_one
            || by_number.get(&number).into_iter().flatten().any(|&at| {
                steps::step();
                at > found && !hidden.holds(at) || is_near(at)
            })
    }
}

/// What the header at `start` is followed by in `bytes` up to `until`, and how many bytes of them were
/// looked at.
fn read_from(bytes: &[u8], start: usize, until: usize, limits: Limits) -> (Read, usize) {
    // not a repair: `until` is a place in `bytes`, so the default is never taken.
    let mut parser = Parser::at(bytes.get(..until).unwrap_or(bytes), start, limits);
    let read = match parser.parse_indirect_object() {
        Err(_) => Read::Nothing,
        Ok((_, object)) if parser.position() >= until => Read::Cut(object),
        Ok((_, object)) => Read::Whole(object),
    };
    (read, parser.examined().saturating_sub(start))
}

/// Every header that begins at `end` or after it, with its number where it is one an object can have, and
/// where every `obj` stands that a comment may part from its numbers, earliest first. ISO 32000-2 §7.3.10:
///
/// > The definition of an indirect object in a PDF file shall consist of its object number and
/// > generation number (separated by white-space), followed by the value of the object bracketed
/// > between the keywords obj and endobj
///
/// What is taken for one is more than the clause has: this reader takes a generation past any an object
/// can have, or one with a sign, for zero, and finds a header whose first digit follows a letter.
fn headers(bytes: &[u8], end: usize) -> (Vec<(usize, Option<u32>)>, Vec<usize>) {
    // not a repair: an update begins where the signed bytes end, which is inside the file.
    let tail = bytes.get(end..).unwrap_or_default();
    let (mut found, mut behind_a_comment) = (Vec::new(), Vec::new());
    for (at, _) in tail
        .windows(3)
        .enumerate()
        .filter(|(_, window)| *window == b"obj")
    {
        // not a repair: a place in `tail`.
        let before = tail.get(..at).unwrap_or_default();
        if let Some((start, number)) = header_at_the_end(before) {
            found.push((end.saturating_add(start), number));
        }
        if may_be_behind_a_comment(before) {
            behind_a_comment.push(end.saturating_add(at));
        }
    }
    (found, behind_a_comment)
}

/// Where the two numbers of a header that `before` ends in begin, and the first of them; `None` for that
/// one where it is past any an object can have, which another program may cut to one that is not.
fn header_at_the_end(before: &[u8]) -> Option<(usize, Option<u32>)> {
    let (before, generation) = split_at_the_end(trimmed(before), is_of_a_number);
    let spaced = trimmed(before);
    if !generation.iter().any(u8::is_ascii_digit) || spaced.len() == before.len() {
        return None;
    }
    let (before, number) = split_at_the_end(spaced, |byte| byte.is_ascii_digit());
    if number.is_empty() {
        return None;
    }
    // Nothing but digits, so what does not parse is past the type.
    let number = std::str::from_utf8(number).ok()?.parse().ok();
    Some((before.len(), number))
}

/// Whether a number may be written with `byte` (§7.3.3).
fn is_of_a_number(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.')
}

/// `bytes` before the bytes `is_one` holds of at its end, and those.
fn split_at_the_end(bytes: &[u8], is_one: impl Fn(u8) -> bool) -> (&[u8], &[u8]) {
    let last = bytes.iter().rposition(|&byte| !is_one(byte));
    bytes.split_at(last.map_or(0, |last| last.saturating_add(1)))
}

/// Whether a line that ends between the `obj` after `before` and the two numbers it would be headed by
/// has a PERCENT SIGN, so that what stands before the word may be a comment and the numbers before that:
/// the syntax allows it (§7.2.4), and which number is meant is not looked into.
fn may_be_behind_a_comment(before: &[u8]) -> bool {
    let is_an_end = |byte: &u8| matches!(byte, b'\r' | b'\n');
    let mut before = before;
    for _ in 0..2 {
        let kept = trimmed(before);
        let (_, spaces) = before.split_at(kept.len());
        if spaces.iter().any(is_an_end)
            && kept
                .rsplit(is_an_end)
                .next()
                .is_some_and(|line| line.contains(&b'%'))
        {
            return true;
        }
        let (rest, number) = split_at_the_end(kept, is_of_a_number);
        if number.is_empty() {
            return false;
        }
        before = rest;
    }
    false
}

/// `bytes` without the white-space at its end (ISO 32000-2 §7.2.3, Table 1).
fn trimmed(bytes: &[u8]) -> &[u8] {
    split_at_the_end(bytes, |byte| matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)).0
}
