//! Characters added to a font's own `/ToUnicode`, everything it states left in it.
//!
//! A map gathered again ([`super::by_code::gathered`]) holds what this reader read. Where the
//! producer's map states more than that, past this reader's bound or in a map past the depth it
//! follows, or where a count of it can be written no other way, the map stays the producer's and the
//! characters it lacks go in as entries of their own (ADR 10390).
//!
//! They stand directly after the codespace, before every entry of the producer's: where one of the same
//! map this reader did not come to names the same code, a reader that takes the last entry has the
//! producer's. That order holds within one map only. An entry of the map in hand answers before every
//! entry of the maps it is based on, so what a map past the depth says of a code is read first and is
//! what goes in ([`super::chain`]).

use pdf_font::Code;
use pdf_font::stated::unusable_values;
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::by_code::spelling;
use super::chain::Stated;
use super::said::{Said, counted_by};
use super::{
    BFCHAR_LIMIT, appended, placeholders, said_unknown, stream_object_with, usable, utf16be,
};
use crate::font_maps::{based_on, map_as_read};

/// The keyword that ends the codespace of a `CMap` program (ISO 32000-2 §9.7.5.4).
const CODESPACE_ENDS: &[u8] = b"endcodespacerange";

/// Whether the producer's map `stated` holds more than its reading does, and can stay in the archive
/// with it: entries past a bound of this reader's, or a map past the depth it follows.
///
/// An entry that could not be read is not one of these. It costs the loss its own row asks for
/// (`fonts/font-maps-read-as-written`), and no map written holds it.
pub(super) fn holds_more(stated: &Stated) -> bool {
    let read = stated.read();
    read.truncated().is_some() || read.unread_map() == Some(MapUnread::PastTheDepth)
}

/// The `/ToUnicode` of `font`, read as `read`, with an entry for each code of `said` the file states a
/// character for and that map does not; `None` where the font states no map whose program can take
/// them, and where what is written does not read as `said` has it.
pub(super) fn beside_the_producers(
    document: &Document,
    font: &Dictionary,
    read: &ToUnicode,
    said: &[(Code, Said)],
) -> Option<Object> {
    let stated = document.get_key(font, "ToUnicode");
    let stream = stated.as_stream()?;
    let data = document.decoded_stream_data(stream)?;
    let base = if read.damaged() {
        based_on(document, &stream.dict, read)
    } else {
        // Such a base goes from the archive, and with it what this reader read of its chain.
        if matches!(
            read.unread_map(),
            Some(MapUnread::NotDecoded | MapUnread::NotCarried)
        ) {
            return None;
        }
        stream.dict.get("UseCMap").cloned()
    };
    let mut program = map_as_read(&data, read).ok()?;
    // A placeholder of the producer's is no character, and a map written again holds none.
    if !unusable_values(read).is_empty()
        && let Ok(without) = placeholders::restate(&program)
    {
        program = without.data;
    }
    let missing: Vec<(Code, &str)> = said
        .iter()
        .filter_map(|(code, said)| Some((*code, said.stated()?)))
        .filter(|(code, _)| {
            usable(read, *code)
                .or_else(|| said_unknown(read, *code))
                .is_none()
        })
        .collect();
    let mut dict = stream.dict.clone();
    // What describes the old bytes.
    for entry in ["Filter", "DecodeParms", "Length", "DL", "UseCMap"] {
        dict.remove(entry);
    }
    if let Some(base) = base {
        dict.insert(Name::new(b"UseCMap".as_slice()), base);
    }
    let written = stream_object_with(dict, with_entries(&program, &missing)?);
    let mut candidate = font.clone();
    candidate.insert(Name::new(b"ToUnicode".as_slice()), written.clone());
    let now = pdf_font::to_unicode(document, &candidate);
    said.iter()
        .all(|(code, said)| match said {
            Said::Stated(text) => {
                let mut is = String::new();
                now.append(*code, &mut is) && is == *text
            }
            Said::Counted(_) | Said::Unknown => counted_by(&now, *code) == counted_by(read, *code),
        })
        .then_some(written)
}

/// `written`, a map this conversion writes that reads as `read`, with an entry for each of `counted`, the
/// codes it leaves out though this reader counted on to a character for them (ADR 10626); `None` where its
/// program cannot take them, and where what is written does not say each of them.
pub(super) fn with_counted(
    document: &Document,
    written: &Object,
    read: &ToUnicode,
    counted: &[(Code, String)],
) -> Option<Object> {
    let stream = written.as_stream()?;
    let data = document.decoded_stream_data(stream)?;
    let entries: Vec<(Code, &str)> = counted
        .iter()
        .map(|(code, text)| (*code, text.as_str()))
        .collect();
    let program = with_entries(&data, &entries)?;
    let now = ToUnicode::parse_on(&program, read.base().cloned());
    let says_each = counted.iter().all(|(code, text)| {
        let mut is = String::new();
        now.append(*code, &mut is) && is == *text
    });
    let mut dict = stream.dict.clone();
    for entry in ["Filter", "DecodeParms", "Length", "DL"] {
        dict.remove(entry);
    }
    says_each.then(|| stream_object_with(dict, program))
}

/// `program` with `entries` after its codespace; `None` where it states none.
fn with_entries(program: &[u8], entries: &[(Code, &str)]) -> Option<Vec<u8>> {
    let at = program
        .windows(CODESPACE_ENDS.len())
        .position(|window| window == CODESPACE_ENDS)?
        .checked_add(CODESPACE_ENDS.len())?;
    let (before, after) = program.split_at_checked(at)?;
    let mut table = String::from("\n");
    for block in entries.chunks(BFCHAR_LIMIT) {
        appended(&mut table, format_args!("{} beginbfchar\n", block.len()));
        for (code, text) in block {
            appended(
                &mut table,
                format_args!("{} <{}>\n", spelling(*code), utf16be(text)),
            );
        }
        table.push_str("endbfchar");
    }
    Some([before, table.as_bytes(), after].concat())
}
