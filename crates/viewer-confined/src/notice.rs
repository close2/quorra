//! What the worker says without being asked, as the notices that carry it across the pipe.
//!
//! **How far its page has got.** A host waiting on `Command::Open` holds the reply's read and nothing
//! else, so the figure a window shows while page one is interpreted (ADR 1811) arrives *inside* that
//! exchange, as `confined_transport::frame::NOTICE` frames the transport hands to a listener: the
//! three numbers of a `pdf_model::progress::Reading`, big-endian, in its field order.
//!
//! **And which page it reads** ([`Reads`], ADR 10406), said before the read begins, so that a host
//! whose worker dies knows which page to leave out of the next one's read ahead: a byte that says how
//! it is read, and the page's index as a `u64`.
//!
//! The two are told apart by their lengths. What reads a notice is the privileged side and what wrote
//! it the untrusted one, so a payload of any other length, or of another first byte, says nothing at
//! all rather than a guess at something.

use pdf_model::progress::Reading;

/// The length of a reading's payload: three `u64`.
const LENGTH: usize = 24;

/// The length of what is said about a page: a byte and a `u64`.
const READS_LENGTH: usize = 9;

/// Which page the worker reads, and what for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    /// A page nobody has come to yet, on a thread beside the worker's answers.
    Ahead(usize),
    /// A page the view has come to, for the answer the host waits on.
    Here(usize),
    /// The page read ahead has been read, or was let go.
    NothingAhead,
    /// The view went on from the page it had come to, whose thread has not ended yet.
    Left,
    /// That thread has ended.
    NothingLeft,
}

/// What a notice says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Notice {
    /// How far the page being read has got.
    Progress(Reading),
    /// Which page is being read.
    Reads(Reads),
}

/// A reading as the worker sends it.
pub(crate) fn encode(reading: Reading) -> [u8; LENGTH] {
    let mut bytes = [0u8; LENGTH];
    for (slot, figure) in bytes.as_chunks_mut::<8>().0.iter_mut().zip([
        reading.operators,
        reading.taken,
        reading.held,
    ]) {
        slot.copy_from_slice(&figure.to_be_bytes());
    }
    bytes
}

/// Which page is read, as the worker sends it.
pub(crate) fn encode_reads(reads: Reads) -> [u8; READS_LENGTH] {
    let (how, page) = match reads {
        Reads::NothingAhead => (0, 0),
        Reads::Ahead(page) => (1, page),
        Reads::Here(page) => (2, page),
        Reads::Left => (3, 0),
        Reads::NothingLeft => (4, 0),
    };
    let mut bytes = [how; READS_LENGTH];
    // not a repair: a page index of this process's own, widened.
    let page = u64::try_from(page).unwrap_or(u64::MAX);
    bytes[1..].copy_from_slice(&page.to_be_bytes());
    bytes
}

/// A notice as the host receives it, or `None` for a payload that is not one.
pub(crate) fn decode(bytes: &[u8]) -> Option<Notice> {
    match bytes.len() {
        LENGTH => {
            let mut figures = bytes
                .as_chunks::<8>()
                .0
                .iter()
                .map(|chunk| Some(u64::from_be_bytes(*chunk)));
            Some(Notice::Progress(Reading {
                operators: figures.next()??,
                taken: figures.next()??,
                held: figures.next()??,
            }))
        }
        READS_LENGTH => {
            let (how, page) = bytes.split_first()?;
            let page = usize::try_from(u64::from_be_bytes(page.try_into().ok()?)).ok()?;
            match how {
                0 => Some(Notice::Reads(Reads::NothingAhead)),
                1 => Some(Notice::Reads(Reads::Ahead(page))),
                2 => Some(Notice::Reads(Reads::Here(page))),
                3 => Some(Notice::Reads(Reads::Left)),
                4 => Some(Notice::Reads(Reads::NothingLeft)),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_crosses_whole_and_nothing_else_is_one() {
        let reading = Reading {
            operators: 28_992_250,
            taken: 19_766_752,
            held: 39_533_504,
        };
        assert_eq!(decode(&encode(reading)), Some(Notice::Progress(reading)));
        assert_eq!(decode(&encode(reading)[..23]), None);
        assert_eq!(decode(&[0u8; 25]), None);
    }

    #[test]
    fn what_is_read_crosses_whole_and_nothing_else_is_it() {
        for reads in [
            Reads::Ahead(7),
            Reads::Here(70_000),
            Reads::NothingAhead,
            Reads::Left,
            Reads::NothingLeft,
        ] {
            assert_eq!(decode(&encode_reads(reads)), Some(Notice::Reads(reads)));
        }
        assert_eq!(decode(&[5u8; 9]), None);
        assert_eq!(decode(&encode_reads(Reads::Ahead(7))[..8]), None);
    }
}
