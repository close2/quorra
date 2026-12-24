//! The embedded `CMap` a composite font's encoding is restated as, and the character collection
//! it states.
//!
//! ISO 32000-2 §9.7.5.3 has a `CMap` that is not predefined embedded as a stream whose data
//! follows Adobe Technical Note #5014 and whose dictionary carries Table 118's entries, the
//! `/CMapName`, `/CIDSystemInfo` and `/WMode` each the same as the file states. Two constructions
//! write one: a `CIDFontType2` over a CFF-flavoured program re-keyed to its glyph indices
//! (`doc/adr/2342`), and a `Type0` font whose shown CID 0 is sent to a fresh CID
//! (`doc/adr/2622`). Both restate an identity encoding, so the one codespace written is the
//! two-byte range `Identity-H` and `Identity-V` state (Table 116), except where a string's last
//! code was cut short, whose first byte is taken out of it as a range of its own
//! (`doc/adr/7381`).

use std::fmt::Write as _;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};
use pdf_syntax::serialize::flate_encode;

use super::super::COMPRESSION_LEVEL;

/// Adobe Technical Note #5014 caps one `begincidrange` block at a hundred entries.
pub(crate) const RANGES_PER_BLOCK: usize = 100;

/// A character collection's `Registry`, `Ordering` and `Supplement` (§9.7.3).
pub(crate) type SystemInfo = (Vec<u8>, Vec<u8>, i64);

/// The descendant's `/CIDSystemInfo`, which the `CMap` states as its own: ISO 19005-2 section
/// 6.2.11.3.1 holds a `CMap` that is no identity to its font's `Registry` and `Ordering`.
///
/// Each string is taken where it is printable ASCII with no parenthesis or backslash, so that the
/// `CMap` file can write it as a PostScript string unchanged.
pub(crate) fn system_info(document: &Document, descendant: &Dictionary) -> Option<SystemInfo> {
    let info = document.get_key(descendant, "CIDSystemInfo");
    let info = info.as_dict()?;
    let text = |key: &str| {
        document
            .get_key(info, key)
            .as_string()
            .filter(|text| {
                text.iter()
                    .all(|byte| byte.is_ascii_graphic() && !b"()\\".contains(byte))
            })
            .map(<[u8]>::to_vec)
    };
    Some((
        text("Registry")?,
        text("Ordering")?,
        document.get_key(info, "Supplement").as_integral()?,
    ))
}

/// The embedded `CMap` §9.7.5.3 asks for, over the one two-byte codespace `<0000>` to `<FFFF>`,
/// sending each code of a `ranges` entry `(low, high, first)` to `first` plus its distance from
/// `low`, and every other code to CID 0 by the notdef mapping §9.7.5.4 item d asks for, under the
/// character collection `info` and the writing mode `mode`, which Table 118 has the stream's
/// dictionary state as the file does.
///
/// The entries are written in `begincidrange` blocks of at most [`RANGES_PER_BLOCK`].
///
/// **A codespace split around cut-short bytes.** Each `(byte, cid)` of `cut` takes its first byte
/// out of the two-byte codespace and is a one-byte codespace range of its own, with a `cidchar`
/// sending it to `cid` (`doc/adr/7381`). §9.7.6.2 matches a one-byte range on the first byte
/// read, so that byte is a whole code from now on, every two-byte code it began reads differently,
/// and every other two-byte code is split as before. The caller leaves those first bytes out of
/// `ranges`. With `cut` empty the codespace is the one range `<0000>` to `<FFFF>`.
///
/// `None` where `cut` names a byte twice or the codespace ranges pass [`RANGES_PER_BLOCK`].
pub(crate) fn cid_cmap_stream(
    name: &str,
    info: &SystemInfo,
    mode: i64,
    ranges: &[(u16, u16, u16)],
    cut: &[(u8, u16)],
) -> Option<Object> {
    let (registry, ordering, supplement) = info;
    let runs = two_byte_runs(cut)?;
    let registry_text = String::from_utf8_lossy(registry);
    let ordering_text = String::from_utf8_lossy(ordering);
    let mut program = String::new();
    let _ = write!(
        program,
        "%!PS-Adobe-3.0 Resource-CMap\n%%DocumentNeededResources: ProcSet (CIDInit)\n\
         %%IncludeResource: ProcSet (CIDInit)\n%%BeginResource: CMap ({name})\n%%EndComments\n\
         /CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo 3 dict dup begin\n/Registry ({registry_text}) def\n\
         /Ordering ({ordering_text}) def\n/Supplement {supplement} def\nend def\n\
         /CMapName /{name} def\n/CMapVersion 1.000 def\n/CMapType 1 def\n/WMode {mode} def\n\
         {} begincodespacerange\n",
        runs.len().checked_add(cut.len())?
    );
    let mut spaces: Vec<(u8, String)> = runs
        .iter()
        .map(|(low, high)| (*low, format!("<{low:02X}00> <{high:02X}FF>")))
        .chain(
            cut.iter()
                .map(|(byte, _)| (*byte, format!("<{byte:02X}> <{byte:02X}>"))),
        )
        .collect();
    spaces.sort_unstable();
    for (_, space) in &spaces {
        let _ = writeln!(program, "{space}");
    }
    program.push_str("endcodespacerange\n");
    for block in ranges.chunks(RANGES_PER_BLOCK) {
        let _ = writeln!(program, "{} begincidrange", block.len());
        for (low, high, glyph) in block {
            let _ = writeln!(program, "<{low:04X}> <{high:04X}> {glyph}");
        }
        program.push_str("endcidrange\n");
    }
    if !cut.is_empty() {
        let _ = writeln!(program, "{} begincidchar", cut.len());
        for (byte, cid) in cut {
            let _ = writeln!(program, "<{byte:02X}> {cid}");
        }
        program.push_str("endcidchar\n");
    }
    let _ = writeln!(program, "{} beginnotdefrange", runs.len());
    for (low, high) in &runs {
        let _ = writeln!(program, "<{low:02X}00> <{high:02X}FF> 0");
    }
    program.push_str(
        "endnotdefrange\nendcmap\n\
         CMapName currentdict /CMap defineresource pop\nend\nend\n%%EndResource\n%%EOF\n",
    );

    stream_stating(name, info, mode, &program)
}

/// The `CMap` file `program` as the embedded stream §9.7.5.3 asks for: compressed, its dictionary
/// stating Table 118's `/CMapName`, `/CIDSystemInfo` and `/WMode` as the file does.
pub(crate) fn stream_stating(
    name: &str,
    (registry, ordering, supplement): &SystemInfo,
    mode: i64,
    program: &str,
) -> Option<Object> {
    let mut info = Dictionary::new();
    info.insert(
        Name::new(&b"Registry"[..]),
        Object::String(registry.clone().into()),
    );
    info.insert(
        Name::new(&b"Ordering"[..]),
        Object::String(ordering.clone().into()),
    );
    info.insert(Name::new(&b"Supplement"[..]), Object::Integer(*supplement));
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"CMap"[..])),
    );
    dict.insert(
        Name::new(&b"CMapName"[..]),
        Object::Name(Name::new(name.as_bytes())),
    );
    dict.insert(Name::new(&b"CIDSystemInfo"[..]), Object::Dictionary(info));
    dict.insert(Name::new(&b"WMode"[..]), Object::Integer(mode));
    let encoded = flate_encode(program.as_bytes(), COMPRESSION_LEVEL)?;
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// The runs of first bytes, lowest and highest, that the two-byte codespace keeps once each byte
/// of `cut` is taken out of it: `[(0x00, 0xFF)]` where `cut` is empty.
///
/// `None` where `cut` names a byte twice or the runs and `cut` together pass
/// [`RANGES_PER_BLOCK`], the most one `begincodespacerange` block holds.
fn two_byte_runs(cut: &[(u8, u16)]) -> Option<Vec<(u8, u8)>> {
    let taken: std::collections::BTreeSet<u8> = cut.iter().map(|(byte, _)| *byte).collect();
    if taken.len() != cut.len() {
        return None;
    }
    let mut runs: Vec<(u8, u8)> = Vec::new();
    for byte in (0..=u8::MAX).filter(|byte| !taken.contains(byte)) {
        match runs.last_mut() {
            Some((_, high)) if high.checked_add(1) == Some(byte) => *high = byte,
            _ => runs.push((byte, byte)),
        }
    }
    (runs.len().checked_add(cut.len())? <= RANGES_PER_BLOCK).then_some(runs)
}
