//! What crosses between the window's process and the worker: the document once, then one question for
//! each page. What is found crosses as [`pdf_difference::wire`] writes it.

use pdf_difference::Expected;

/// Host to worker: the document to compare, as [`encode_open`] writes it.
pub const FRAME_OPEN: u8 = 1;
/// Worker to host: what the objects say, a [`pdf_difference::Survey`].
pub const FRAME_SURVEY: u8 = 2;
/// Host to worker: the page to look at, as [`encode_look`] writes it.
pub const FRAME_LOOK: u8 = 3;
/// Worker to host: what the page shows, a [`pdf_difference::Seen`].
pub const FRAME_SEEN: u8 = 4;
/// Worker to host: a sentence that says why there is no answer.
pub const FRAME_REFUSED: u8 = 5;

/// Host to worker: two documents to hold against each other, as [`encode_two`] writes them.
pub const FRAME_OPEN_TWO: u8 = 6;
/// Worker to host: how many pages the two have, as [`encode_pages`] writes it.
pub const FRAME_PAGES: u8 = 7;
/// Host to worker: the page to hold against its other, as [`encode_look`] writes it.
pub const FRAME_BESIDE: u8 = 8;
/// Worker to host: where the two look different, a [`pdf_difference::Beside`] or that it could not be drawn.
pub const FRAME_FOUND: u8 = 9;
/// Host to worker: the page to draw twice for a person, as [`encode_look`] writes it.
pub const FRAME_DRAW: u8 = 10;
/// Worker to host: the two drawings, a [`pdf_difference::Drawn`]; empty where it could not be drawn.
pub const FRAME_DRAWN: u8 = 11;

/// The most bytes of an answer that are read.
///
/// A place quotes at most 64 words in either version and a page has at most 256 places against each
/// version; a file of a million objects that all changed is said in fewer, and two drawings of a page are
/// at most half of it. An answer past this is not believed.
pub const MOST_ANSWERED: usize = 64 << 20;

/// The most bytes of a password. ISO 32000-2 §7.6.4.3.3 uses the first 127 of one.
const LONGEST_PASSWORD: usize = 1 << 16;

/// Where the document is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held<'a> {
    /// In the frame itself.
    Bytes(&'a [u8]),
    /// In the open file whose descriptor came beside the frame, this many bytes long.
    OnDisk(u64),
}

/// The document and the password it opens with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Opening<'a> {
    /// The document.
    pub document: Held<'a>,
    /// The password; empty where it needs none.
    pub password: &'a str,
}

impl std::fmt::Debug for Opening<'_> {
    /// Everything but the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opening")
            .field("document", &self.document)
            .finish_non_exhaustive()
    }
}

/// The payload of a [`FRAME_OPEN`]: the password behind its length, whether the document is on disk,
/// and then its length or itself.
#[must_use]
pub fn encode_open(opening: Opening<'_>) -> Vec<u8> {
    let password = opening.password.as_bytes();
    let length = u32::try_from(password.len()).unwrap_or(u32::MAX);
    let mut out = length.to_be_bytes().to_vec();
    out.extend_from_slice(password);
    match opening.document {
        Held::Bytes(bytes) => {
            out.push(0);
            out.extend_from_slice(bytes);
        }
        Held::OnDisk(length) => {
            out.push(1);
            out.extend_from_slice(&length.to_be_bytes());
        }
    }
    out
}

/// Reads what [`encode_open`] wrote; `None` where it is nothing it writes.
#[must_use]
pub fn decode_open(payload: &[u8]) -> Option<Opening<'_>> {
    let (length, rest) = payload.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    if length > LONGEST_PASSWORD {
        return None;
    }
    let (password, rest) = rest.split_at_checked(length)?;
    let password = std::str::from_utf8(password).ok()?;
    let document = match rest.split_first()? {
        (0, bytes) => Held::Bytes(bytes),
        (1, length) => Held::OnDisk(u64::from_be_bytes(length.try_into().ok()?)),
        _ => return None,
    };
    Some(Opening { document, password })
}

/// The payload of a [`FRAME_OPEN_TWO`]: the earlier document behind its length, and then the later one, each
/// as [`encode_open`] writes it. Only the earlier one may be on disk, for one descriptor goes with a frame.
#[must_use]
pub fn encode_two(was: Opening<'_>, is: Opening<'_>) -> Vec<u8> {
    let (was, is) = (encode_open(was), encode_open(is));
    let length = u64::try_from(was.len()).unwrap_or(u64::MAX);
    let mut out = length.to_be_bytes().to_vec();
    out.extend_from_slice(&was);
    out.extend_from_slice(&is);
    out
}

/// Reads what [`encode_two`] wrote; `None` where it is nothing it writes.
#[must_use]
pub fn decode_two(payload: &[u8]) -> Option<(Opening<'_>, Opening<'_>)> {
    let (length, rest) = payload.split_first_chunk::<8>()?;
    let length = usize::try_from(u64::from_be_bytes(*length)).ok()?;
    let (was, is) = rest.split_at_checked(length)?;
    let is = decode_open(is).filter(|is| matches!(is.document, Held::Bytes(_)))?;
    Some((decode_open(was)?, is))
}

/// The payload of a [`FRAME_PAGES`]: how many pages the earlier document has, and the later one.
#[must_use]
pub fn encode_pages((was, is): (usize, usize)) -> Vec<u8> {
    [encode_look(was), encode_look(is)].concat()
}

/// Reads what [`encode_pages`] wrote; `None` where it is nothing it writes.
#[must_use]
pub fn decode_pages(payload: &[u8]) -> Option<(usize, usize)> {
    let (was, is) = payload.split_at_checked(8)?;
    Some((decode_look(was)?, decode_look(is)?))
}

/// The payload of a [`FRAME_LOOK`]: the page, counted from nought.
#[must_use]
pub fn encode_look(page: usize) -> [u8; 8] {
    u64::try_from(page).unwrap_or(u64::MAX).to_be_bytes()
}

/// Reads what [`encode_look`] wrote; `None` where it is nothing it writes.
#[must_use]
pub fn decode_look(payload: &[u8]) -> Option<usize> {
    usize::try_from(u64::from_be_bytes(payload.try_into().ok()?)).ok()
}

/// The question how different `page` looks in two documents, and where more than `expected`.
#[must_use]
pub fn encode_beside(page: usize, expected: Expected) -> Vec<u8> {
    let mut out = encode_look(page).to_vec();
    out.extend(pdf_difference::wire::expected(&expected));
    out
}

/// What [`encode_beside`] wrote, or `None`.
#[must_use]
pub fn decode_beside(payload: &[u8]) -> Option<(usize, Expected)> {
    let (page, expected) = payload.split_at_checked(8)?;
    let expected = pdf_difference::wire::read_expected(expected).ok()?;
    Some((decode_look(page)?, expected))
}

#[cfg(test)]
mod tests {
    use super::{
        Expected, Held, Opening, decode_beside, decode_look, decode_open, decode_pages, decode_two,
        encode_beside, encode_look, encode_open, encode_pages, encode_two,
    };

    #[test]
    fn a_question_is_read_as_it_was_written() {
        for (document, password) in [
            (Held::Bytes(b"%PDF-1.7"), ""),
            (Held::Bytes(b""), "clé"),
            (Held::OnDisk(1 << 40), "secret"),
        ] {
            let opening = Opening { document, password };
            assert_eq!(decode_open(&encode_open(opening)), Some(opening));
            assert!(!format!("{opening:?}").contains("secret"));
        }
        assert_eq!(decode_look(&encode_look(733)), Some(733));
    }

    #[test]
    fn two_documents_are_read_as_they_were_written() {
        let is = Opening {
            document: Held::Bytes(b"%PDF-1.7 is"),
            password: "",
        };
        for document in [Held::Bytes(b"%PDF-1.4 was"), Held::OnDisk(1 << 40)] {
            let was = Opening {
                document,
                password: "secret",
            };
            let written = encode_two(was, is);
            assert_eq!(decode_two(&written), Some((was, is)));
            assert_eq!(decode_two(&written[1..]), None);
            // One descriptor goes with a frame, and it is the earlier document's.
            assert_eq!(
                decode_two(&encode_two(is, was)).is_some(),
                document != Held::OnDisk(1 << 40)
            );
        }
        assert_eq!(decode_two(b""), None);
        assert_eq!(decode_pages(&encode_pages((72, 73))), Some((72, 73)));
        assert_eq!(decode_pages(&encode_look(72)), None);
        let fewer = Expected::FewerDots {
            everything: true,
            grey: false,
        };
        for expected in [Expected::Nothing, fewer] {
            let written = encode_beside(72, expected);
            assert_eq!(decode_beside(&written), Some((72, expected)));
            assert_eq!(decode_beside(&written[1..]), None);
        }
    }

    #[test]
    fn what_nobody_writes_is_refused() {
        assert_eq!(decode_open(b""), None);
        assert_eq!(decode_open(&[0, 0, 0, 0]), None);
        assert_eq!(decode_open(&[0, 0, 0, 9, 1]), None);
        assert_eq!(decode_open(&[0, 0, 0, 0, 2]), None);
        assert_eq!(decode_open(&[0, 0, 0, 0, 1, 7]), None);
        assert_eq!(decode_open(&[0xFF, 0xFF, 0xFF, 0xFF, 0]), None);
        assert_eq!(decode_look(&[1]), None);
    }
}
