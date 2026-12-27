//! The object headers the updates wrote, and which of them this reader could read no object from.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Lexer, Limits, Parser, Token};

use super::hidden::HiddenBytes;

/// Where the updates state an object, by its number.
///
/// Where the object an entry leads to does not parse, `Document::get` answers with the last object
/// of that number that does (ISO 32000-2 §7.3.10 begins every object with its own number). Nothing in that
/// answer says that another writing was passed over, whatever kind of object it is: a page's content
/// written again as an array with a stray `>>` in it reads as the signed array.
#[derive(Debug)]
pub(super) enum WrittenHeaders {
    /// The file could not be held whole, so nobody looked.
    NotLookedFor,
    Found {
        /// Every one of them, earliest first.
        by_number: BTreeMap<u32, Vec<Header>>,
        /// Where an `obj` stands whose numbers a comment may be written between. The syntax allows that
        /// (§7.2.4), and which number is meant is not looked into: each may be any object's. Earliest first.
        behind_a_comment: Vec<usize>,
    },
}

/// Bytes that look like an object's header.
#[derive(Debug, Clone, Copy)]
pub(super) struct Header {
    at: usize,
    stands: Stands,
}

/// What the syntax makes of the place such bytes stand in.
#[derive(Debug, Clone, Copy)]
enum Stands {
    /// Between the objects, in the data of a stream, or where the file's syntax does not hold and nothing
    /// says otherwise: they are taken for a header, and no object was read from it.
    Unread,
    /// Likewise, and an object was read.
    Read,
    /// In a string or a comment of the object whose header stands here.
    InTheObjectAt(usize),
    /// In a comment between the objects, or in a trailer's string.
    BetweenTheObjects,
}

/// What a header was followed by.
enum Read {
    /// No object.
    Nothing,
    /// A value that the end of the bytes read may have cut, as it ends a string that nothing closes.
    Cut,
    /// An object.
    Whole,
}

impl WrittenHeaders {
    /// Those of the objects `sought` that stand in `bytes` at `end` or after it.
    ///
    /// What looks like a header in a string or a comment begins no object, and where those stand is asked of
    /// the bytes from `end` on as the syntax has them ([`HiddenBytes`]). The objects themselves are
    /// read as this reader reads them, repairs and all, because the question there is what it answered.
    ///
    /// Each is read up to the next header, and over the rest of the file only where that did not give
    /// it to its end, because a string may hold what looks like a header. The second reading is
    /// paid from an allowance of the file's length: `1 0 obj (` written over and over would read the
    /// file once for every header. A header the allowance no longer reaches is taken for unread, which
    /// refuses a change where it cannot be shown to be harmless.
    pub(super) fn of(bytes: &[u8], end: usize, sought: &BTreeSet<u32>, limits: Limits) -> Self {
        let (headers, mut behind_a_comment) = headers(bytes, end);
        let starts: Vec<usize> = headers.iter().map(|&(start, _)| start).collect();
        let hidden = HiddenBytes::of(bytes, end, &starts, limits);
        let mut found: BTreeMap<u32, Vec<Header>> = BTreeMap::new();
        let mut allowance = bytes.len();
        for (at, &(start, number)) in headers.iter().enumerate() {
            if !sought.contains(&number) {
                continue;
            }
            let mut keep = |stands| {
                let header = Header { at: start, stands };
                found.entry(number).or_default().push(header);
            };
            if let Some(around) = hidden.around(start) {
                keep(
                    around
                        .object
                        .map_or(Stands::BetweenTheObjects, Stands::InTheObjectAt),
                );
                continue;
            }
            let next = starts
                .get(at.saturating_add(1))
                .copied()
                .unwrap_or(bytes.len());
            let (mut read, _) = read_from(bytes, start, next, limits);
            if matches!(read, Read::Nothing | Read::Cut) && next < bytes.len() && allowance > 0 {
                let (over_the_rest, examined) = read_from(bytes, start, bytes.len(), limits);
                allowance = allowance.saturating_sub(examined);
                if !matches!(over_the_rest, Read::Nothing) {
                    read = over_the_rest;
                }
            }
            keep(match read {
                Read::Nothing => Stands::Unread,
                Read::Cut | Read::Whole => Stands::Read,
            });
        }
        behind_a_comment.retain(|&at| hidden.around(at).is_none());
        Self::Found {
            by_number: found,
            behind_a_comment,
        }
    }

    /// Whether a header of object `number` that no object was read from stands after `found`, where one was.
    pub(super) fn has_an_unread_one_after(&self, number: u32, found: usize) -> bool {
        match self {
            Self::NotLookedFor => true,
            Self::Found {
                by_number,
                behind_a_comment,
            } => {
                behind_a_comment.last().is_some_and(|&last| last > found)
                    || headed(by_number, number)
                        .any(|header| header.at > found && matches!(header.stands, Stands::Unread))
            }
        }
    }

    /// Whether `entry`, which has no header of object `number`, leads at least as near to another one
    /// as to the one found at `found`.
    ///
    /// A program that looks for the header about the entry finds that one, and shows what it says: a
    /// writing this reader could read and passed over for a later one, a damaged one, or bytes in a
    /// string or a comment, which by the syntax are no writing and are no matter where the entry is only
    /// off its own object. In the object found itself they are part of what was compared.
    pub(super) fn has_one_nearer(&self, number: u32, found: usize, entry: usize) -> bool {
        let is_near = |at: usize| entry.abs_diff(at) <= entry.abs_diff(found);
        match self {
            Self::NotLookedFor => true,
            Self::Found {
                by_number,
                behind_a_comment,
            } => {
                // Those that may be any object's are asked of for each object, so not one by one: the
                // nearest on either side answers for its side.
                let after = behind_a_comment.partition_point(|&at| at < entry);
                [after.checked_sub(1), Some(after)]
                    .into_iter()
                    .flatten()
                    .filter_map(|side| behind_a_comment.get(side))
                    .any(|&at| is_near(at))
                    || headed(by_number, number).any(|header| {
                        header.at != found
                            && !matches!(header.stands, Stands::InTheObjectAt(object) if object == found)
                            && is_near(header.at)
                    })
            }
        }
    }
}

/// The headers of object `number`, each counted as an entry read.
fn headed(by_number: &BTreeMap<u32, Vec<Header>>, number: u32) -> impl Iterator<Item = &Header> {
    let headers = by_number.get(&number).into_iter().flatten();
    headers.inspect(|_| super::steps::step())
}

/// What the header at `start` is followed by in `bytes` up to `until`, and how many bytes of them were
/// looked at.
fn read_from(bytes: &[u8], start: usize, until: usize, limits: Limits) -> (Read, usize) {
    // not a repair: `until` is a place in `bytes`, so the default is never taken.
    let mut parser = Parser::at(bytes.get(..until).unwrap_or(bytes), start, limits);
    let read = match parser.parse_indirect_object() {
        Err(_) => Read::Nothing,
        Ok(_) if parser.position() >= until => Read::Cut,
        Ok(_) => Read::Whole,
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

/// Every `N G obj` that begins at `end` or after it, with its number, and where every `obj` stands that a
/// comment may part from its numbers, earliest first. ISO 32000-2 §7.3.10:
///
/// > The definition of an indirect object in a PDF file shall consist of its object number and
/// > generation number (separated by white-space), followed by the value of the object bracketed
/// > between the keywords obj and endobj
fn headers(bytes: &[u8], end: usize) -> (Vec<(usize, u32)>, Vec<usize>) {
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

/// Where the two numbers of a header that `before` ends in begin, and the first of them.
fn header_at_the_end(before: &[u8]) -> Option<(usize, u32)> {
    let (before, _) = number_at_the_end(trimmed(before))?;
    let spaced = trimmed(before);
    if spaced.len() == before.len() {
        return None;
    }
    let (before, number) = number_at_the_end(spaced)?;
    Some((before.len(), number))
}

/// Whether a line that ends between the `obj` after `before` and the two numbers it would be headed by
/// has a PERCENT SIGN, so that what stands before the word may be a comment and the numbers before that.
fn may_be_behind_a_comment(before: &[u8]) -> bool {
    let is_an_end = |byte: &u8| matches!(byte, b'\r' | b'\n');
    let mut before = before;
    for _ in 0..2 {
        let kept = trimmed(before);
        let spaces = before.get(kept.len()..).unwrap_or_default();
        if spaces.iter().any(is_an_end)
            && kept
                .rsplit(is_an_end)
                .next()
                .is_some_and(|line| line.contains(&b'%'))
        {
            return true;
        }
        let digits = kept.iter().rev().take_while(|byte| byte.is_ascii_digit());
        let digits = digits.count();
        if digits == 0 {
            return false;
        }
        before = kept
            .get(..kept.len().saturating_sub(digits))
            .unwrap_or_default();
    }
    false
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
