//! [`Edit::Pages`] on the wire: which pages, and what is done to them (ADR 11675).

use viewer_core::{Edit, PageWork, ViewTurn, WhichPages};

use super::super::error::ProtocolError;
use super::super::wire::{Reader, Writer};

/// Writes them behind the edit's tag.
pub(super) fn encode(writer: &mut Writer, which: &WhichPages, work: PageWork) {
    match which {
        WhichPages::InFront => {
            writer.u8(0);
        }
        WhichPages::These(pages) => {
            writer.u8(1).usize(pages.len());
            for page in pages {
                writer.usize(*page);
            }
        }
    }
    match work {
        PageWork::Delete => writer.u8(0),
        PageWork::Turn(turn) => writer.u8(1).u8(match turn {
            ViewTurn::None => 0,
            ViewTurn::Quarter => 1,
            ViewTurn::Half => 2,
            ViewTurn::ThreeQuarters => 3,
        }),
        PageWork::Duplicate => writer.u8(2),
        PageWork::Up => writer.u8(3),
        PageWork::Down => writer.u8(4),
        PageWork::Before(place) => writer.u8(5).usize(place),
        PageWork::CopyBefore(place) => writer.u8(6).usize(place),
    };
}

/// [`encode`] read back.
pub(super) fn decode(reader: &mut Reader<'_>) -> Result<Edit, ProtocolError> {
    let unrecognised = |what, value: u8| ProtocolError::Unrecognised {
        what,
        value: u32::from(value),
    };
    let what = "which pages something is done to";
    let which = match reader.u8(what)? {
        0 => WhichPages::InFront,
        1 => WhichPages::These(reader.list(what, |reader| reader.usize(what))?),
        value => return Err(unrecognised(what, value)),
    };
    let what = "what is done to pages";
    let work = match reader.u8(what)? {
        0 => PageWork::Delete,
        1 => PageWork::Turn(match reader.u8("how far pages are turned")? {
            0 => ViewTurn::None,
            1 => ViewTurn::Quarter,
            2 => ViewTurn::Half,
            3 => ViewTurn::ThreeQuarters,
            value => return Err(unrecognised("how far pages are turned", value)),
        }),
        2 => PageWork::Duplicate,
        3 => PageWork::Up,
        4 => PageWork::Down,
        5 => PageWork::Before(reader.usize("where pages go")?),
        6 => PageWork::CopyBefore(reader.usize("where copies of pages go")?),
        value => return Err(unrecognised(what, value)),
    };
    Ok(Edit::Pages { which, work })
}
