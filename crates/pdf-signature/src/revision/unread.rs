//! The object headers the updates wrote that this reader could read no object from.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Lexer, Limits, Object, Parser, Token};

/// Where the updates state an object that does not parse, by its number.
///
/// Where the object an entry leads to does not parse, `Document::get` answers with the last object
/// of that number that does (ISO 32000-2 §7.3.10 begins every object with its own number). Nothing in that
/// answer says that a newer writing was passed over, whatever kind of object it is: a page's content
/// written again as an array with a stray `>>` in it reads as the signed array.
#[derive(Debug)]
pub(super) enum UnreadHeaders {
    /// The file could not be held whole, so nobody looked.
    NotLookedFor,
    /// Every one of them, earliest first.
    Found(BTreeMap<u32, Vec<Unread>>),
}

/// Bytes that look like an object's header and that no object was read from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unread {
    at: usize,
    stands: Stands,
}

/// What the syntax makes of the place such bytes stand in.
#[derive(Debug, Clone, Copy)]
enum Stands {
    /// Between the objects, or in the data of a stream: they are a header.
    Alone,
    /// In a string or a comment of the object whose header stands here.
    InTheObjectAt(usize),
    /// In a comment after an object.
    InAComment,
}

/// What a header was followed by.
enum Read {
    /// No object.
    Nothing,
    /// A stream, which hides nothing: its `/Length` may reach over what stands after it.
    Stream,
    /// A value the end of the bytes read may have cut, as it ends a string that nothing closes. It hides
    /// nothing either.
    Cut,
    /// An object read to its end, here.
    Whole(usize),
}

impl UnreadHeaders {
    /// Those of the objects `sought` that stand in `bytes` at `end` or after it.
    ///
    /// Every object is read, sought or not, because what looks like a header inside one is a string's or
    /// a comment's (ISO 32000-2 §7.3.4.2, §7.2.4), and only the reader of that object can say so.
    ///
    /// Each is read up to the next header, and over the rest of the file only where that did not give
    /// it to its end, because a string may hold what looks like a header. The second reading is
    /// paid from an allowance of the file's length: `1 0 obj (` written over and over would read the
    /// file once for every header. A header the allowance no longer reaches is taken for unread, which
    /// refuses a change where it cannot be shown to be harmless.
    pub(super) fn of(bytes: &[u8], end: usize, sought: &BTreeSet<u32>, limits: Limits) -> Self {
        let headers = headers(bytes, end);
        let mut found: BTreeMap<u32, Vec<Unread>> = BTreeMap::new();
        let mut allowance = bytes.len();
        // The object last read to its end: its header, its end, and the end of the comments after it.
        let (mut object, mut object_end, mut comments_end) = (end, end, end);
        for (at, &(start, number)) in headers.iter().enumerate() {
            let mut unread = |stands| {
                if sought.contains(&number) {
                    let place = Unread { at: start, stands };
                    found.entry(number).or_default().push(place);
                }
            };
            if start < object_end {
                unread(Stands::InTheObjectAt(object));
                continue;
            }
            if start < comments_end {
                unread(Stands::InAComment);
                continue;
            }
            let next = headers
                .get(at.saturating_add(1))
                .map_or(bytes.len(), |&(next, _)| next);
            let (mut read, _) = read_from(bytes, start, next, limits);
            if matches!(read, Read::Nothing | Read::Cut) && next < bytes.len() && allowance > 0 {
                let (over_the_rest, examined) = read_from(bytes, start, bytes.len(), limits);
                allowance = allowance.saturating_sub(examined);
                if !matches!(over_the_rest, Read::Nothing) {
                    read = over_the_rest;
                }
            }
            match read {
                Read::Nothing => unread(Stands::Alone),
                Read::Stream | Read::Cut => {}
                Read::Whole(end) => {
                    let mut after = Lexer::at(bytes, end);
                    after.skip_whitespace();
                    (object, object_end, comments_end) = (start, end, after.position());
                }
            }
        }
        Self::Found(found)
    }

    /// Whether an unread writing of object `number`, whose entry names the place `entry`, stands after
    /// the one found at `found`.
    ///
    /// Bytes in a string or a comment are no writing where the entry is only off its own object. Where
    /// it leads nearer to them than to the object found, a program that looks for the header about the
    /// entry finds them, and shows what they say. In the object found itself they are part of what was
    /// compared.
    pub(super) fn has_one_after(&self, number: u32, found: usize, entry: usize) -> bool {
        let Self::Found(headers) = self else {
            return true;
        };
        headers.get(&number).is_some_and(|unread| {
            unread.iter().any(|&Unread { at, stands }| {
                at > found
                    && match stands {
                        Stands::Alone => true,
                        Stands::InTheObjectAt(object) if object == found => false,
                        Stands::InTheObjectAt(_) | Stands::InAComment => {
                            entry.abs_diff(at) <= entry.abs_diff(found)
                        }
                    }
            })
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
        Ok((_, Object::Stream(_))) => Read::Stream,
        Ok(_) if parser.position() >= until => Read::Cut,
        Ok(_) => Read::Whole(parser.position()),
    };
    (read, parser.examined().saturating_sub(start))
}

/// Whether the header at `at` is object `number`'s, read as any reader reads one: comments between
/// its tokens and all.
pub(super) fn is_headed(bytes: &[u8], at: usize, number: u32) -> bool {
    let mut lexer = Lexer::at(bytes, at);
    lexer.next_token() == Some(Token::Integer(i64::from(number)))
        && matches!(lexer.next_token(), Some(Token::Integer(_)))
        && lexer.next_token() == Some(Token::Keyword(b"obj"))
}

/// Every `N G obj` that begins at `end` or after it, with its number, earliest first.
///
/// > The definition of an indirect object in a PDF file shall consist of its object number and
/// > generation number (separated by white-space), followed by the value of the object bracketed
/// > between the keywords obj and endobj
///
/// (ISO 32000-2 §7.3.10.)
fn headers(bytes: &[u8], end: usize) -> Vec<(usize, u32)> {
    // not a repair: an update begins where the signed bytes end, which is inside the file.
    let tail = bytes.get(end..).unwrap_or_default();
    tail.windows(3)
        .enumerate()
        .filter(|(_, window)| *window == b"obj")
        .filter_map(|(at, _)| {
            let before = trimmed(tail.get(..at)?);
            let (before, _) = number_at_the_end(before)?;
            let spaced = trimmed(before);
            if spaced.len() == before.len() {
                return None;
            }
            let (before, number) = number_at_the_end(spaced)?;
            Some((end.saturating_add(before.len()), number))
        })
        .collect()
}

/// `bytes` without the white-space at its end (ISO 32000-2 §7.2.3, Table 1).
fn trimmed(bytes: &[u8]) -> &[u8] {
    let kept = bytes
        .iter()
        .rposition(|byte| !matches!(byte, 0 | 9 | 10 | 12 | 13 | 32))
        .map_or(0, |last| last.saturating_add(1));
    bytes.get(..kept).unwrap_or(bytes)
}

/// The number `bytes` ends in, and what stands before it; `None` where it ends in none that an
/// object can have.
fn number_at_the_end(bytes: &[u8]) -> Option<(&[u8], u32)> {
    let start = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_digit())
        .map_or(0, |last| last.saturating_add(1));
    let digits = std::str::from_utf8(bytes.get(start..)?).ok()?;
    Some((bytes.get(..start)?, digits.parse().ok()?))
}
