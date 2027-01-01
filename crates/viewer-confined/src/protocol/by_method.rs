//! What `viewer_core::Viewer` answers by a method and a window decides on: whether an operation is allowed
//! and which pages have marks for removal (ADR 11597). What an undo would do is `steps`.
//!
//! **Bounded where it is read.** A worker that a document has taken over chooses what stands here, so the
//! sentences of a refusal are held to a number and a length, and a page is named once.

use pdf_model::restriction::Operation;
use viewer_core::{Allowed, DocumentId, MarkedPage};

use super::edit::{operation_code, operation_of};
use super::error::ProtocolError;
use super::wire::{Reader, Writer};

/// The most sentences a refusal has: a document states a handful of grounds, one for each clause that
/// withholds the operation.
const MOST_REASONS: usize = 64;

/// The most characters of one of them, which is a line a person reads.
const MOST_CHARACTERS: usize = 4096;

/// The discriminants of [`Allowed`].
mod allowed_kind {
    pub(super) const FREELY: u8 = 0;
    pub(super) const WARNED: u8 = 1;
    pub(super) const ASKED: u8 = 2;
    pub(super) const REFUSED: u8 = 3;
}

/// Writes which operation is asked about.
pub(crate) fn encode_allowed_of(operation: Operation) -> Vec<u8> {
    vec![operation_code(operation)]
}

/// [`encode_allowed_of`] read back.
pub(crate) fn decode_allowed_of(bytes: &[u8]) -> Result<Operation, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let operation = operation_of(&mut reader)?;
    reader.end("a question of what is allowed")?;
    Ok(operation)
}

/// Writes what is made of the operation.
pub(crate) fn encode_allowed(allowed: &Allowed) -> Vec<u8> {
    use allowed_kind as k;
    let mut writer = Writer::of_a_few_bytes();
    match allowed {
        Allowed::Freely => writer.u8(k::FREELY),
        Allowed::Warned => writer.u8(k::WARNED),
        Allowed::Asked => writer.u8(k::ASKED),
        Allowed::Refused(reasons) => writer.u8(k::REFUSED).strings(reasons),
    };
    writer.finish()
}

/// [`encode_allowed`] read back.
pub(crate) fn decode_allowed(bytes: &[u8]) -> Result<Allowed, ProtocolError> {
    use allowed_kind as k;
    let what = "whether an operation is allowed";
    let mut reader = Reader::new(bytes);
    let allowed = match reader.u8(what)? {
        k::FREELY => Allowed::Freely,
        k::WARNED => Allowed::Warned,
        k::ASKED => Allowed::Asked,
        k::REFUSED => {
            let what = "a reason an operation is refused for";
            Allowed::Refused(reader.list_of_at_most(what, MOST_REASONS, |reader| {
                let reason = reader.string(what)?;
                let claimed = reason.chars().count();
                if claimed > MOST_CHARACTERS {
                    return Err(ProtocolError::Impossible {
                        what,
                        claimed,
                        most: MOST_CHARACTERS,
                    });
                }
                Ok(reason)
            })?)
        }
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: value.into(),
            });
        }
    };
    reader.end(what)?;
    Ok(allowed)
}

/// Writes which document's marks are asked for.
pub(crate) fn encode_marked_pages_of(document: DocumentId) -> Vec<u8> {
    let mut writer = Writer::of_a_few_bytes();
    writer.document(document);
    writer.finish()
}

/// [`encode_marked_pages_of`] read back.
pub(crate) fn decode_marked_pages_of(bytes: &[u8]) -> Result<DocumentId, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let document = reader.document("a document")?;
    reader.end("a question of which pages are marked")?;
    Ok(document)
}

/// Writes the pages with marks on them.
pub(crate) fn encode_marked_pages(pages: &[MarkedPage]) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.usize(pages.len());
    for MarkedPage {
        page,
        mine,
        in_file,
    } in pages
    {
        writer.usize(*page).usize(*mine).usize(*in_file);
    }
    writer.finish()
}

/// [`encode_marked_pages`] read back, each page once and in order, as the viewer lists them.
pub(crate) fn decode_marked_pages(bytes: &[u8]) -> Result<Vec<MarkedPage>, ProtocolError> {
    let what = "a page with marks on it";
    let mut reader = Reader::new(bytes);
    let mut last = None;
    let pages = reader.list(what, |reader| {
        let page = reader.usize(what)?;
        if last.replace(page).is_some_and(|last| page <= last) {
            return Err(ProtocolError::Unbuildable {
                what,
                why: "the pages are not in order, each once",
            });
        }
        Ok(MarkedPage {
            page,
            mine: reader.usize(what)?,
            in_file: reader.usize(what)?,
        })
    })?;
    reader.end(what)?;
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_allowed_crosses_and_is_bounded() {
        for allowed in [
            Allowed::Freely,
            Allowed::Warned,
            Allowed::Asked,
            Allowed::Refused(vec!["the document withholds it".to_owned()]),
            Allowed::Refused(Vec::new()),
        ] {
            let bytes = encode_allowed(&allowed);
            assert_eq!(decode_allowed(&bytes), Ok(allowed));
            for cut in 0..bytes.len() {
                assert!(decode_allowed(&bytes[..cut]).is_err());
            }
        }
        for impossible in [
            Allowed::Refused(vec![String::new(); MOST_REASONS + 1]),
            Allowed::Refused(vec!["é".repeat(MOST_CHARACTERS + 1)]),
        ] {
            assert!(matches!(
                decode_allowed(&encode_allowed(&impossible)),
                Err(ProtocolError::Impossible { .. })
            ));
        }
        assert!(decode_allowed(&[9]).is_err());
        assert!(decode_allowed(&[0, 0]).is_err());
        assert_eq!(
            decode_allowed_of(&encode_allowed_of(Operation::Extract)),
            Ok(Operation::Extract)
        );
        assert!(decode_allowed_of(&[200]).is_err());
    }

    #[test]
    fn marked_pages_cross_in_order_and_once() {
        let marked = |page| MarkedPage {
            page,
            mine: 1,
            in_file: 2,
        };
        let pages = vec![marked(0), marked(7)];
        assert_eq!(decode_marked_pages(&encode_marked_pages(&pages)), Ok(pages));
        for wrong in [vec![marked(3), marked(3)], vec![marked(3), marked(1)]] {
            assert!(decode_marked_pages(&encode_marked_pages(&wrong)).is_err());
        }
        let document = DocumentId(5);
        assert_eq!(
            decode_marked_pages_of(&encode_marked_pages_of(document)),
            Ok(document)
        );
    }
}
