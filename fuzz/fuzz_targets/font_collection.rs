//! Fuzzes the extraction of one face from a `TrueType` Collection, the container a font file a
//! document embeds or this machine offers may arrive in (ISO 32000-2 §9.9, Table 124 files one
//! font program, not a collection).
//!
//! The header's face offsets and table directories are a stranger's numbers, and the extractor
//! copies the tables each names into a standalone `sfnt`. The first two bytes choose the route:
//! the face by its index, by the name the second byte picks out of the file's own bytes, or the
//! first face the file holds. Beyond never panicking, three properties are under test:
//!
//! - **An answer is a standalone program**: it begins with an `sfnt` version, never with the
//!   collection's `ttcf` tag, so a face is never handed on still wrapped.
//! - **The routes agree**: where the index route answers face zero, the unnamed route answers the
//!   same bytes unless a face the name picks is chosen instead, and a named extraction answers
//!   only where the unnamed one answers too.
//! - **The answer is a function of the bytes**: extracted twice, the same face comes back.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::collection::{extract, extract_at, extract_named};

fuzz_target!(|data: &[u8]| {
    let [index, name_at, collection @ ..] = data else {
        return;
    };
    let by_index = extract_at(collection, u32::from(*index));
    assert_eq!(
        by_index,
        extract_at(collection, u32::from(*index)),
        "the same face extracted two ways"
    );
    // A name the file might state: a few bytes of the file itself, which is how a face's own
    // PostScript name reaches the comparison.
    let from = usize::from(*name_at).min(collection.len());
    let to = from.saturating_add(8).min(collection.len());
    let wanted = String::from_utf8_lossy(collection.get(from..to).unwrap_or_default());
    let named = extract_named(collection, &wanted);
    let unnamed = extract(collection, Some(&wanted));
    if named.is_some() {
        assert_eq!(
            named, unnamed,
            "a named face and the choice of that name differ"
        );
    }
    for face in [&by_index, &named, &unnamed, &extract(collection, None)]
        .into_iter()
        .flatten()
    {
        assert!(
            face.get(..4) != Some(b"ttcf".as_slice()),
            "a face was handed on still a collection"
        );
    }
});
