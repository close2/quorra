//! Why a packet a form needs could not be had, and the bound on one packet's size.

use crate::xml::XmlError;

/// The largest XFA packet a host hands this crate.
///
/// XFA 3.3 states no limit, and a packet is commonly a compressed stream's decoded bytes, so this
/// is a decompression-bomb bound rather than a reading (principle 3), for the host to hold while
/// it decodes. The largest packet of RFC 0011 section 4's census is a government form's template
/// of 1.6 MB, so 32 MiB is twenty times past it.
pub const MAX_PACKET_BYTES: usize = 32 << 20;

/// Why the packets of an XFA form could not be read into its template and its data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PacketError {
    /// The form lacks a packet a reader needs.
    #[error("the XFA resource has no {0} packet")]
    Missing(&'static str),
    /// The host could not have a packet's bytes out of what holds them: in a PDF, a stream whose
    /// filter the host refuses or whose dictionary lacks a key.
    #[error("the XFA {0} packet would not decode")]
    Undecodable(&'static str),
    /// A packet's bytes run past [`MAX_PACKET_BYTES`].
    #[error(
        "the XFA {packet} packet is {bytes} bytes, past this reader's {MAX_PACKET_BYTES}-byte bound"
    )]
    TooLarge {
        /// Which packet.
        packet: &'static str,
        /// Its length.
        bytes: usize,
    },
    /// A packet's decode would run past [`MAX_PACKET_BYTES`], and the host stopped it there.
    ///
    /// The bound is held while the packet decodes, not after: a stream of a few kilobytes can
    /// inflate to the host's own stream bound, and the packet's whole length is therefore never
    /// known, which is why this is not [`Self::TooLarge`].
    #[error(
        "the XFA {packet} packet decodes past this reader's {MAX_PACKET_BYTES}-byte bound, and its decode stopped there"
    )]
    DecodesPastBound {
        /// Which packet.
        packet: &'static str,
    },
    /// A packet is not XML this crate reads.
    #[error("the XFA {packet} packet: {error}")]
    Xml {
        /// Which packet.
        packet: &'static str,
        /// What the reader said.
        error: XmlError,
    },
}
