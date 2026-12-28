//! The boxes [`super`] gives the pieces of a page's text.

use std::cell::Cell;

use super::*;

thread_local! {
    /// How often a glyph or a replacement was looked at.
    static LOOKED: Cell<usize> = const { Cell::new(0) };
}

/// One glyph or one replacement is looked at.
pub(super) fn look() {
    LOOKED.with(|looked| looked.set(looked.get().saturating_add(1)));
}

/// An upright box from (`x`, `y`), `width` wide and `height` high.
fn upright(x: f32, y: f32, width: f32, height: f32) -> Quad {
    [x, y, x + width, y, x + width, y + height, x, y + height]
}

/// A piece of `text` with an upright box.
fn piece(text: &str, quad: Quad, span: Range<usize>, stands: Stands) -> Piece<'_> {
    Piece {
        text: text.into(),
        quad,
        assumed: None,
        counted: false,
        span,
        stands,
    }
}

#[test]
fn a_replacement_of_many_characters_is_cut_after_a_space() {
    let words = "word ".repeat(100);
    let whole = piece(&words, upright(0.0, 0.0, 30.0, 10.0), 0..500, Stands::Along);
    let parts = in_codes(&whole);
    // 256 units hold fifty-one words of five.
    assert_eq!(
        parts.iter().map(|part| part.0.len()).collect::<Vec<_>>(),
        [255, 245]
    );
    assert_eq!(parts.iter().map(|part| part.0).collect::<String>(), words);
    assert_eq!(parts[0].1, upright(0.0, 0.0, 15.0, 10.0));
    assert_eq!(parts[1].1, upright(15.0, 0.0, 15.0, 10.0));
    // A character of two units is in one part, and a text without a space is cut all the same.
    let wide = "a".to_owned() + &"\u{1F600}".repeat(200);
    let whole = piece(&wide, upright(0.0, 0.0, 30.0, 10.0), 0..801, Stands::Along);
    let parts = in_codes(&whole);
    assert_eq!(parts.iter().map(|part| part.0).collect::<String>(), wide);
    assert!(
        parts
            .iter()
            .all(|part| part.0.encode_utf16().count() <= MOST_OF_ONE_CODE)
    );
}

#[test]
fn a_column_of_vertical_writing_is_text_that_runs_down_the_page() {
    // Two glyphs of a column, the second two units further down than the em is.
    let mut pieces = [
        piece(
            "a",
            upright(50.0, 100.0, 10.0, 10.0),
            0..1,
            Stands::Down { em: 10.0 },
        ),
        piece(
            "b",
            upright(50.0, 88.0, 10.0, 10.0),
            1..2,
            Stands::Down { em: 10.0 },
        ),
    ];
    joined("ab", &mut pieces);
    // From the upper edge down, the left side the lower one, and the first reaches the second.
    assert_eq!(
        pieces[0].quad,
        [50.0, 110.0, 50.0, 98.0, 60.0, 98.0, 60.0, 110.0]
    );
    assert_eq!(
        pieces[1].quad,
        [50.0, 98.0, 50.0, 88.0, 60.0, 88.0, 60.0, 98.0]
    );
    // Where the text has a character between them, the gap is left to say so.
    let mut apart = [
        piece(
            "a",
            upright(50.0, 100.0, 10.0, 10.0),
            0..1,
            Stands::Down { em: 10.0 },
        ),
        piece(
            "b",
            upright(50.0, 88.0, 10.0, 10.0),
            2..3,
            Stands::Down { em: 10.0 },
        ),
    ];
    joined("a b", &mut apart);
    assert_eq!(
        apart[0].quad,
        [50.0, 110.0, 50.0, 100.0, 60.0, 100.0, 60.0, 110.0]
    );
}

#[test]
fn a_drawing_inside_a_word_stands_on_the_line_of_the_word() {
    let glyph = |x: f32, span| piece("o", upright(x, 0.0, 6.0, 10.0), span, Stands::Along);
    let drawn = |span| piece("ffi", upright(20.0, -4.0, 9.0, 16.0), span, Stands::Drawn);
    let mut word = [glyph(12.0, 0..1), drawn(1..4), glyph(30.0, 4..5)];
    joined("offio", &mut word);
    assert_eq!(word[1].quad, upright(18.0, 0.0, 12.0, 10.0));
    // Beside text it is parted from by a space it keeps the box of its marks.
    let mut alone = [glyph(12.0, 0..1), drawn(2..5), glyph(30.0, 6..7)];
    joined("o ffi o", &mut alone);
    assert_eq!(alone[1].quad, upright(20.0, -4.0, 9.0, 16.0));
}

#[test]
fn a_replacement_over_a_run_of_vertical_writing_is_as_large_as_one_of_its_glyphs() {
    // §9.7.4.3: the displacement of a vertical glyph runs down the column, so three of them make a
    // box three ems long, and their text is an em high.
    let glyphs = [100.0, 90.0, 80.0].map(|y| upright(50.0, y, 10.0, 10.0));
    let (quad, stands) = down_one_column(glyphs[0], glyphs.into_iter());
    let mut run = [piece("abc", quad, 0..3, stands)];
    joined("abc", &mut run);
    assert_eq!(
        run[0].quad,
        [50.0, 110.0, 50.0, 80.0, 60.0, 80.0, 60.0, 110.0]
    );
    // What follows a little further down is reached from the end of the run.
    let mut two = [
        piece("abc", quad, 0..3, stands),
        piece(
            "d",
            upright(50.0, 68.0, 10.0, 10.0),
            3..4,
            Stands::Down { em: 10.0 },
        ),
    ];
    joined("abcd", &mut two);
    assert_eq!(
        two[0].quad,
        [50.0, 110.0, 50.0, 78.0, 60.0, 78.0, 60.0, 110.0]
    );
}

#[test]
fn a_drawn_initial_stands_on_the_line_of_its_word_and_not_on_the_heading() {
    let glyph = |text, x, y, span| piece(text, upright(x, y, 6.0, 10.0), span, Stands::Along);
    let drawn = |span| piece("W", upright(10.0, 0.0, 20.0, 30.0), span, Stands::Drawn);
    // The heading at 100, the letter from 0 to 30, and its word on the line at 20.
    let mut page = [
        glyph("e", 10.0, 100.0, 0..1),
        drawn(1..2),
        glyph("o", 33.0, 20.0, 2..3),
    ];
    joined("eWo", &mut page);
    assert_eq!(page[1].quad, upright(10.0, 20.0, 23.0, 10.0));
    // As the page is read: the break is measured from the heading, and stands after the letter.
    let mut broken = [
        glyph("e", 10.0, 100.0, 0..1),
        drawn(1..2),
        glyph("o", 33.0, 20.0, 3..4),
    ];
    joined("eW\no", &mut broken);
    assert_eq!(broken[1].quad, upright(10.0, 20.0, 23.0, 10.0));
    // The letter reaches a little into the line above it, which is not its line for that.
    let mut close = [
        glyph("e", 10.0, 28.0, 0..1),
        drawn(1..2),
        glyph("o", 33.0, 20.0, 3..4),
    ];
    joined("eW\no", &mut close);
    assert_eq!(close[1].quad, upright(10.0, 20.0, 23.0, 10.0));
    // Too far from what follows to be the same word's: on the line, and no wider than it is.
    let mut far = [
        glyph("e", 10.0, 100.0, 0..1),
        drawn(1..2),
        glyph("o", 60.0, 20.0, 3..4),
    ];
    joined("eW\no", &mut far);
    assert_eq!(far[1].quad, upright(10.0, 20.0, 20.0, 10.0));
    // A drawing for a word of its own is no initial, and keeps the box of its marks.
    let mut word = [
        glyph("e", 10.0, 100.0, 0..1),
        piece("Seal", upright(10.0, 0.0, 20.0, 30.0), 1..5, Stands::Drawn),
        glyph("o", 33.0, 20.0, 6..7),
    ];
    joined("eSeal\no", &mut word);
    assert_eq!(word[1].quad, upright(10.0, 0.0, 20.0, 30.0));
}

#[test]
fn a_page_of_replacements_is_looked_through_once() {
    // Both counts are the file's to choose. What compared each replacement with each piece took their
    // product: 9 000 000 looks at these three thousand, and forty thousand million at 200 000.
    const SECTIONS: usize = 3_000;
    let glyph = "/Span<</ActualText(a)>>BDC(x)Tj EMC ";
    let content = format!("BT /F1 1 Tf 10 100 Td {}ET", glyph.repeat(SECTIONS));
    let source = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9000 200] /Contents 5 0 R \
         /Resources << /Font << /F1 4 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         trailer\n<< /Size 6 /Root 1 0 R >>\n",
        content.len()
    );
    let document = pdf_syntax::Document::open(source.into_bytes()).expect("a document");
    let page = pdf_model::Pages::new(&document).get(0).expect("its page");
    let (read, ledger) = pdf_model::content::interpret_ledgered(&document, &page);
    assert_eq!(ledger.replaced().len(), SECTIONS);
    LOOKED.with(|looked| looked.set(0));
    let pieces = of_page(&read, &ledger);
    assert_eq!((pieces.shown.len(), pieces.unseen), (SECTIONS, 0));
    assert_eq!(LOOKED.with(Cell::get), SECTIONS + SECTIONS);
}
