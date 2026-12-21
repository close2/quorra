//! Fuzzes drawing a document's own font program: `LoadedFont::load` over arbitrary bytes embedded
//! as each of Table 124's three program keys, and an outline asked for every one-byte code (review
//! 2492, U16).
//!
//! A font program is a stream in the document, as untrusted as any other, and the outlines a page
//! shows come from it through the loader's choice of reader (§9.9: `/FontFile` is a Type 1 program,
//! `/FontFile2` TrueType, `/FontFile3` the format its `/Subtype` names), its repairs and the
//! code-to-glyph mapping §9.6.5 gives a simple font. The targets beside this one fuzz those parts
//! alone — `sfnt` the glyph-table repairs, `cff_write` and `type1_write` the writers — and none drew
//! a glyph from a loaded font, which is where a seac that names itself, a Private DICT shared by
//! every Font DICT or a glyph name of a mebibyte would do their work.
//!
//! The first byte chooses the key, and with it the font's `/Subtype` and the stream's: 0 a Type 1
//! program under `/FontFile`, 1 a TrueType one under `/FontFile2`, 2 a bare CFF under `/FontFile3`
//! stating `/Type1C`, 3 an OpenType one under `/FontFile3` stating `/OpenType`. The rest is the
//! program. Two properties:
//!
//! - **Loading terminates and never panics**, whatever the program, and a refusal is an error the
//!   loader names.
//! - **Every outline asked for returns**, with its refusal where it has one, for each of the 256
//!   codes a simple font's string can hold, and the outlines kept stay within
//!   `MAX_OUTLINE_BYTES` for the font as a whole.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::{LoadedFont, MAX_OUTLINE_BYTES};
use pdf_syntax::{Document, Limits, ObjectId};

/// The font's `/Subtype`, the descriptor's key and the program stream's `/Subtype`, by selector.
const KINDS: [(&str, &str, &str); 4] = [
    ("Type1", "FontFile", ""),
    ("TrueType", "FontFile2", ""),
    ("Type1", "FontFile3", "/Subtype /Type1C "),
    ("TrueType", "FontFile3", "/Subtype /OpenType "),
];

/// A file of three objects — the font, its descriptor and the program — read by the
/// cross-reference scan, as `rich_text`'s and `variable_text`'s are.
fn document_around(program: &[u8], (subtype, key, stream): (&str, &str, &str)) -> Vec<u8> {
    let mut pdf = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Font /Subtype /{subtype} /BaseFont /F /FirstChar 0 \
         /LastChar 255 /FontDescriptor 2 0 R >>\nendobj\n2 0 obj\n<< /Type /FontDescriptor \
         /FontName /F /Flags 32 /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 \
         /Descent -200 /CapHeight 700 /StemV 80 /{key} 3 0 R >>\nendobj\n3 0 obj\n<< {stream}\
         /Length {length} /Length1 {length} /Length2 0 /Length3 0 >>\nstream\n",
        length = program.len()
    )
    .into_bytes();
    pdf.extend_from_slice(program);
    pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF\n");
    pdf
}

fuzz_target!(|data: &[u8]| {
    let Some((&selector, program)) = data.split_first() else {
        return;
    };
    let Some(&kind) = KINDS.get(usize::from(selector) % KINDS.len()) else {
        return;
    };
    let Ok(document) = Document::open_with_limits(document_around(program, kind), Limits::DEFAULT)
    else {
        return;
    };
    let Some(dict) = document.get(ObjectId::new(1, 0)).as_dict().cloned() else {
        return;
    };
    let Ok(font) = LoadedFont::load(&document, &dict, "F") else {
        return;
    };
    for byte in 0..=u8::MAX {
        for code in font.decode(&[byte]) {
            // A glyph refused and drawn as `.notdef` answers both (ADR 4027), so the two are asked
            // for what they cost, not compared.
            let _ = font.outline(code);
            let _ = font.outline_refusal(code);
            let _ = font.advance(code);
        }
    }
    assert!(
        font.outline_bytes() <= MAX_OUTLINE_BYTES,
        "the outlines held {} bytes, past the bound of {MAX_OUTLINE_BYTES}",
        font.outline_bytes()
    );
});
