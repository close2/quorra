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
    Found(BTreeMap<u32, Vec<usize>>),
}

impl UnreadHeaders {
    /// Those of the objects `sought` that stand in `bytes` at `end` or after it.
    ///
    /// What looks like a header inside an object of these that was read is a string's or a comment's, and
    /// none. A stream is no such object: its `/Length` may reach over what stands after it.
    ///
    /// Each header is read up to the next one, and over the rest of the file only where that did
    /// not give an object, because a string may hold what looks like a header. The second reading is
    /// paid from an allowance of the file's length: `1 0 obj (` written over and over would read the
    /// file once for every header. A header the allowance no longer reaches is taken for unread, which
    /// refuses a change where it cannot be shown to be harmless.
    pub(super) fn of(bytes: &[u8], end: usize, sought: &BTreeSet<u32>, limits: Limits) -> Self {
        let headers = headers(bytes, end);
        let mut found: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        let mut allowance = bytes.len();
        let mut read_to = end;
        for (at, &(start, number)) in headers.iter().enumerate() {
            if start < read_to || !sought.contains(&number) {
                continue;
            }
            let next = headers
                .get(at.saturating_add(1))
                .map_or(bytes.len(), |&(next, _)| next);
            let reads = |until: usize| {
                let mut parser = Parser::at(bytes.get(..until).unwrap_or(bytes), start, limits);
                let read = parser.parse_indirect_object().ok().map(|(_, object)| {
                    if matches!(object, Object::Stream(_)) {
                        start
                    } else {
                        parser.position()
                    }
                });
                (read, parser.examined().saturating_sub(start))
            };
            let (mut read, _) = reads(next);
            if read.is_none() && next < bytes.len() && allowance > 0 {
                let (over_the_rest, examined) = reads(bytes.len());
                read = over_the_rest;
                allowance = allowance.saturating_sub(examined);
            }
            if let Some(past_it) = read {
                read_to = past_it;
            } else {
                found.entry(number).or_default().push(start);
            }
        }
        Self::Found(found)
    }

    /// Whether an unread writing of object `number` stands after the one found at `found`.
    pub(super) fn has_one_after(&self, number: u32, found: usize) -> bool {
        match self {
            Self::NotLookedFor => true,
            Self::Found(headers) => headers
                .get(&number)
                .is_some_and(|starts| starts.iter().any(|&at| at > found)),
        }
    }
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
