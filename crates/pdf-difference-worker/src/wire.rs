//! What crosses between the window's process and the worker: the document once, then one question for
//! each page. What is found crosses as [`pdf_difference::wire`] writes it.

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

/// The most bytes of an answer that are read.
///
/// A place quotes at most 64 words in either version and a page has at most 256 places against each
/// version; a file of a million objects that all changed is said in fewer. An answer past this is not
/// believed.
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

#[cfg(test)]
mod tests {
    use super::{Held, Opening, decode_look, decode_open, encode_look, encode_open};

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
