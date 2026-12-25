//! Which characters of a page's text this reader chose, where the file states none (ADR 10001).

use pdf_syntax::Document;

/// A Type 3 font states a character by its map and its glyphs' names (ISO 32000-2 §9.10.2). A code
/// neither names is read as `StandardEncoding` has it, which is this reader's choice and is noted as
/// that; a one-byte code 32 is a space by §9.3.3 (ADR 10152).
#[test]
fn a_type_three_fonts_guessed_character_is_noted_as_assumed() {
    let map = "1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <61> <0416> \
               endbfchar";
    let glyph = "500 0 0 0 500 500 d1 0 0 500 500 re f";
    let content = "BT /F1 12 Tf 10 100 Td (abc d) Tj ET";
    let stream = |body: &str| format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len());
    let file = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 \
         200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n4 0 obj\n{}\n\
         endobj\n5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] /FontMatrix \
         [0.001 0 0 0.001 0 0] /CharProcs << /g1 6 0 R /B 6 0 R /g2 6 0 R >> /Encoding << \
         /Differences [97 /g1 /B /g2 /g1] >> /FirstChar 97 /LastChar 100 /Widths [500 500 500 500] \
         /ToUnicode 7 0 R >>\nendobj\n6 0 obj\n{}\nendobj\n7 0 obj\n{}\nendobj\ntrailer\n<< /Root \
         1 0 R /Size 8 >>\n%%EOF\n",
        stream(content),
        stream(glyph),
        stream(map)
    );
    let document = Document::open(file.into_bytes()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("its page");
    let (read, ledger) = pdf_model::content::interpret_ledgered(&document, &page);
    let text: Vec<(&str, bool)> = read
        .text_layer
        .iter()
        .enumerate()
        .map(|(at, one)| {
            let text = read.text.get(one.span.clone()).unwrap_or_default();
            (text, ledger.assumed_text().contains_key(&at))
        })
        .collect();
    assert_eq!(
        text,
        [
            ("\u{416}", false),
            ("B", false),
            ("c", true),
            (" ", false),
            ("d", true),
        ]
    );
}

/// §9.3.3 speaks of "the single-byte character code 32" of "a simple font (including Type 3)", so a
/// font with a program or with none says of that code what a Type 3 font does, whatever its
/// `/Differences` call it (ADR 10152).
#[test]
fn a_simple_fonts_one_byte_code_32_is_no_assumed_character() {
    let content = "BT /F1 12 Tf 10 100 Td (a b) Tj ET";
    let file = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 \
         200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n4 0 obj\n<< \
         /Length {} >>\nstream\n{content}\nendstream\nendobj\n5 0 obj\n<< /Type /Font /Subtype \
         /Type1 /BaseFont /Helvetica /Encoding << /Differences [32 /.notdef] >> >>\nendobj\n\
         trailer\n<< /Root 1 0 R /Size 6 >>\n%%EOF\n",
        content.len()
    );
    let document = Document::open(file.into_bytes()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("its page");
    let (read, ledger) = pdf_model::content::interpret_ledgered(&document, &page);
    assert_eq!(read.text, "a b");
    assert!(
        ledger.assumed_text().is_empty(),
        "{:?}",
        ledger.assumed_text()
    );
}
