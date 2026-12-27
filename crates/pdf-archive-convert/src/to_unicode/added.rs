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
//! what goes in ([`past_the_depth`]).

use std::collections::BTreeSet;

use pdf_font::Code;
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::by_code::spelling;
use super::said::{Said, counted_by};
use super::{BFCHAR_LIMIT, appended, said_unknown, stream_object_with, usable, utf16be};
use crate::font_maps::{based_on, map_as_read};

/// The keyword that ends the codespace of a `CMap` program (ISO 32000-2 §9.7.5.4).
const CODESPACE_ENDS: &[u8] = b"endcodespacerange";

/// How many times the chain of a map is taken up again where the depth this reader follows cut it: a
/// bound on time, past which nothing is written.
const MOST_CUTS_FOLLOWED: usize = 256;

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
    let deeper = past_the_depth(document, &stream.dict, read)?;
    let said: Vec<(Code, Said)> = said
        .iter()
        .map(|(code, said)| {
            let theirs = said
                .stated()
                .filter(|_| usable(read, *code).is_none() && said_unknown(read, *code).is_none())
                .and_then(|_| of_the_nearest(&deeper, *code));
            (*code, theirs.map_or_else(|| said.clone(), Said::Stated))
        })
        .collect();
    let program = map_as_read(&data, read).ok()?;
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

/// The maps the chain of `read`, the reading of the map whose dictionary `dict` is, goes on with past
/// the depth this reader follows, nearest first and each read with what it is based on; `None` past
/// [`MOST_CUTS_FOLLOWED`].
///
/// ISO 32000-2 §9.10.3 bounds no chain, so an entry past this reader's depth is the file's word for its
/// code, and it comes before the name an encoding gives (§9.10.2). A chain that leads back to a map
/// already read says nothing more.
fn past_the_depth(
    document: &Document,
    dict: &Dictionary,
    read: &ToUnicode,
) -> Option<Vec<ToUnicode>> {
    let mut maps = Vec::new();
    let mut entered = BTreeSet::new();
    let mut next = based_on(document, dict, read);
    while let Some(base) = next {
        if maps.len() == MOST_CUTS_FOLLOWED {
            return None;
        }
        if base.as_reference().is_some_and(|at| !entered.insert(at)) {
            break;
        }
        let Object::Stream(stream) = document.resolve(&base) else {
            break;
        };
        let mut font = Dictionary::new();
        font.insert(Name::new(b"ToUnicode".as_slice()), base);
        let map = pdf_font::to_unicode(document, &font);
        next = based_on(document, &stream.dict, &map);
        maps.push(map);
    }
    Some(maps)
}

/// The character the first of `maps` to say anything of `code` gives it.
fn of_the_nearest(maps: &[ToUnicode], code: Code) -> Option<String> {
    maps.iter()
        .find(|map| usable(map, code).is_some() || said_unknown(map, code).is_some())
        .and_then(|map| usable(map, code))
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
