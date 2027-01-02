//! A link to another file on the wire, which one document's worker says and another's is told
//! (ISO 32000-2 §12.6.4.3 and §12.6.4.6, ADR 11718).

use pdf_model::action::{RemoteAct, RemoteGoTo, TargetRoot};
use pdf_syntax::Object;

use super::error::{ProtocolError, Uncarried};
use super::panels::{
    decode_collection_data, decode_view, encode_collection_data, encode_view, unrecognised,
};
use super::wire::{Reader, Writer};

/// The most entries of a destination array that cross: a page, a name, and the four numbers of `/FitR`
/// (ISO 32000-2 §12.3.2.2, Table 149).
const MOST_ENTRIES: usize = 6;

/// Writes `link`.
///
/// Table 203's `/D` is a name, a byte string, or an array of a page number, a name and numbers. Anything
/// else names no place in another document, and crosses as null, which names none either.
pub(super) fn write_link(writer: &mut Writer, link: &RemoteGoTo) -> Result<(), Uncarried> {
    match &link.file {
        TargetRoot::File(name) => writer.u8(0).str(name),
        TargetRoot::Url { url, relative } => writer.u8(1).str(url).bool(*relative),
        TargetRoot::ForbiddenUrl(url) => writer.u8(2).str(url),
    };
    if let Object::Array(entries) = &link.destination {
        let entries = entries.get(..MOST_ENTRIES).unwrap_or(entries);
        writer.bool(true).usize(entries.len());
        for entry in entries {
            write_entry(writer, entry)?;
        }
    } else {
        writer.bool(false);
        write_entry(writer, &link.destination)?;
    }
    writer.option_bytes(link.structure_destination.as_deref());
    writer.bool(link.structure_view.is_some());
    if let Some(view) = link.structure_view {
        encode_view(writer, view);
    }
    writer.option_bool(link.new_window).u8(match link.act {
        RemoteAct::GoTo => 0,
        RemoteAct::Launch => 1,
    });
    Ok(())
}

/// One entry, or null where it is not one a destination in another file may hold.
fn write_entry(writer: &mut Writer, entry: &Object) -> Result<(), Uncarried> {
    let entry = match entry {
        Object::Array(_) | Object::Dictionary(_) | Object::Stream(_) | Object::Reference(_) => {
            &Object::Null
        }
        entry => entry,
    };
    encode_collection_data(writer, entry)
}

/// [`write_link`]'s inverse.
pub(super) fn read_link(reader: &mut Reader<'_>) -> Result<RemoteGoTo, ProtocolError> {
    let what = "the file a link names";
    let file = match reader.u8(what)? {
        0 => TargetRoot::File(reader.string(what)?),
        1 => TargetRoot::Url {
            url: reader.string(what)?,
            relative: reader.bool(what)?,
        },
        2 => TargetRoot::ForbiddenUrl(reader.string(what)?),
        value => return Err(unrecognised(what, value)),
    };
    let what = "the place a link names";
    let destination = if reader.bool(what)? {
        Object::Array(
            reader
                .list_of_at_most(what, MOST_ENTRIES, decode_collection_data)?
                .into(),
        )
    } else {
        decode_collection_data(reader)?
    };
    let structure_destination = reader.option_bytes(what)?;
    let structure_view = if reader.bool(what)? {
        Some(decode_view(reader)?)
    } else {
        None
    };
    Ok(RemoteGoTo {
        file,
        destination,
        structure_destination,
        structure_view,
        new_window: reader.option_bool(what)?,
        act: match reader.u8(what)? {
            0 => RemoteAct::GoTo,
            1 => RemoteAct::Launch,
            value => return Err(unrecognised(what, value)),
        },
    })
}
