//! Fuzzes rich text — Table 228's `/RV` and `/DS` and Table 177's `/RC`, which ISO 32000-2 hands to
//! XFA 3.3 — through the XHTML reader, the CSS declaration reader and the layout they drive, over the
//! entries a file states them in (review 2366, Z02).
//!
//! The module is private to `pdf_model`, and deliberately reached here the way a document reaches
//! it rather than through a seam opened for the fuzzer: the fuzzer's bytes are written into a page
//! that carries the two annotations whose appearances are laid out from rich text, and the page is
//! interpreted.
//!
//! - **A multi-line rich text field** (Table 231 bits 13 and 26) with no appearance stream, its
//!   `/V` the markup — a value that is itself markup is drawn as the rich text string it is — and
//!   Table 228's `/DS` the style.
//! - **A free text annotation** with Table 177's `/RC` the markup and its `/DS` the style.
//!
//! The input is split at its first NUL byte: markup before it, style after, so that one input
//! varies both and the seeds can state each. Properties: no panic, no unbounded loop and no
//! unbounded allocation, as `variable_text`'s, whose layout this one's falls back to.
//!
//! **The reader invents no text** (review 2366, Z02's second property). Where the markup and the
//! style are UTF-8 they are also read through [`pdf_model::span::spans`] — the public reading of
//! the same XHTML and CSS readers into the runs a script holds — and every character of every run
//! that is not white space is asserted to be a subsequence of the markup's characters as
//! [`readable`] states them. White space is left out of the comparison because the reader is
//! entitled to change it: XFA 3.3's white space compression turns a line end into a space,
//! `xfa-spacerun` a no-break space into a space, and a `br`, a paragraph end and a tab count each
//! write a `\r` or a `\t` no character of the markup spells. The layout's own lines are not
//! public, and the runs they are cut from are these (ADR 7966).

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_syntax::{Document, Limits};

/// The markup's characters as a reader may meet them: each one as written, and before each `&`
/// the one character its reference names, where it names one — XML 1.0's five, its numeric
/// references, and XHTML's `&nbsp;` (`xfa_form::rich_text::markup`'s `unescaped`). Both readings of
/// every reference are kept, so the property holds whichever one the reader takes; the tags'
/// characters are kept as well, which can only make the property weaker, never false.
fn readable(markup: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(markup.len());
    for (at, letter) in markup.char_indices() {
        if letter == '&'
            && let Some(rest) = markup.get(at.saturating_add(1)..)
            && let Some(end) = rest.find(';')
            && let Some(named) = referenced(rest.get(..end).unwrap_or_default())
        {
            out.push(named);
        }
        out.push(letter);
    }
    out
}

/// The character a reference's name stands for, where it stands for one.
fn referenced(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        _ => {
            let written = name.strip_prefix('#')?;
            let (digits, radix) = written
                .strip_prefix('x')
                .map_or((written, 10), |hex| (hex, 16));
            char::from_u32(u32::from_str_radix(digits, radix).ok()?)
        }
    }
}

/// Whether every character of `needle` occurs in `haystack`, in order.
fn is_subsequence(needle: impl Iterator<Item = char>, haystack: &[char]) -> bool {
    let mut rest = haystack.iter();
    needle
        .into_iter()
        .all(|wanted| rest.any(|letter| *letter == wanted))
}

/// Writes bytes as a §7.3.4.3 hexadecimal string's digits, so that the fuzzer's bytes cannot
/// close the string or the dictionary around it.
fn hex(out: &mut Vec<u8>, bytes: &[u8]) {
    for byte in bytes {
        out.push(b"0123456789ABCDEF"[usize::from(byte >> 4)]);
        out.push(b"0123456789ABCDEF"[usize::from(byte & 0x0f)]);
    }
}

/// A one-page document whose rich text field and free text annotation state `markup` and `style`.
fn document_around(markup: &[u8], style: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        markup
            .len()
            .saturating_add(style.len())
            .saturating_mul(4)
            .saturating_add(1024),
    );
    out.extend_from_slice(b"%PDF-1.7\n");
    out.extend_from_slice(
        b"1 0 obj <</Type /Catalog /Pages 2 0 R /AcroForm \
          <</Fields [5 0 R] /DA (/Helv 12 Tf 0 g) /DR <</Font <</Helv 6 0 R>>>>>>>> endobj\n",
    );
    out.extend_from_slice(b"2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj\n");
    out.extend_from_slice(
        b"3 0 obj <</Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
          /Contents 4 0 R /Annots [5 0 R 7 0 R]>> endobj\n",
    );
    out.extend_from_slice(b"4 0 obj <</Length 0>> stream\n\nendstream endobj\n");
    out.extend_from_slice(
        b"5 0 obj <</Type /Annot /Subtype /Widget /Rect [10 160 290 290] /F 4 /FT /Tx \
          /T (rich) /Ff 33558528 /DA (/Helv 12 Tf 0 g) /V <",
    );
    hex(&mut out, markup);
    out.extend_from_slice(b"> /DS <");
    hex(&mut out, style);
    out.extend_from_slice(b">>> endobj\n");
    out.extend_from_slice(
        b"6 0 obj <</Type /Font /Subtype /Type1 /BaseFont /Helvetica \
          /Encoding /WinAnsiEncoding>> endobj\n",
    );
    out.extend_from_slice(
        b"7 0 obj <</Type /Annot /Subtype /FreeText /Rect [10 10 290 150] /F 4 \
          /DA (/Helv 12 Tf 0 g) /RC <",
    );
    hex(&mut out, markup);
    out.extend_from_slice(b"> /DS <");
    hex(&mut out, style);
    out.extend_from_slice(b">>> endobj\n");
    // No cross-reference table: `Document::open` recovers by scanning, as `variable_text`'s does.
    out.extend_from_slice(b"trailer <</Size 8 /Root 1 0 R>>\n%%EOF\n");
    out
}

fuzz_target!(|bytes: &[u8]| {
    // Markup longer than this says nothing new about the grammar and turns every input into a
    // memory test of the layout.
    if bytes.len() > 8192 {
        return;
    }
    let (markup, style) = match bytes.iter().position(|&byte| byte == 0) {
        Some(at) => (
            bytes.get(..at).unwrap_or_default(),
            bytes.get(at.saturating_add(1)..).unwrap_or_default(),
        ),
        None => (bytes, &[][..]),
    };
    if let Ok(text) = std::str::from_utf8(markup) {
        let default_style = std::str::from_utf8(style)
            .ok()
            .filter(|style| !style.is_empty());
        if let Some(runs) = pdf_model::span::spans(text, default_style, 12.0) {
            let haystack = readable(text);
            let read = runs
                .iter()
                .flat_map(|run| run.text.chars())
                .filter(|letter| !letter.is_whitespace());
            assert!(
                is_subsequence(read, &haystack),
                "the runs read out of {text:?} state a character its markup does not"
            );
        }
    }
    let Ok(document) = Document::open_with_limits(document_around(markup, style), Limits::DEFAULT)
    else {
        return;
    };
    let Some(page) = pdf_model::Pages::new(&document).get(0) else {
        return;
    };
    let _ = pdf_model::interpret(&document, &page);
});
