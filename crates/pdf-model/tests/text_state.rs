//! The text state parameters of ISO 32000-2 §9.3, one clause at a time.
//!
//! # Why this file exists
//!
//! §9.3.6, the rendering mode, has `tests/text_render_modes.rs` to itself. This covers the
//! rest of the family, whose arithmetic otherwise reaches the page only through
//! `tests/type3.rs` and the corpus, neither of which isolates one parameter.
//!
//! Reading it produced one defect, and it is the shape this project keeps finding: a rule
//! stated about *how a code is encoded* implemented as a rule about the code's value.
//! §9.3.3 applies word spacing to "the single-byte character code 32" and says in the next
//! sentence that it "shall not apply to occurrences of the byte value 32 in multiple-byte
//! codes" — so an `Identity-H` string containing `00 20` selects code 32 and takes no word
//! spacing. We applied it, which pushes the rest of the line right by `Tw` per space-valued
//! code. Nothing reported, and no page of Latin text could show it.
//!
//! These assert against the display list, because every parameter here is a number that
//! decides where a glyph goes.
//!
//! Like `tests/text_render_modes.rs`, the outlines have to come from somewhere, so a fixture
//! that draws nothing would pass every assertion vacuously; see that file's module comment for
//! why [`placements`] panics rather than skipping. The simple fonts here are answered from the
//! compiled-in fourteen and depend on no machine at all — but §9.7.4.2 leaves `/F0`, `/F4` and
//! `/F5`, which embed no program, reachable only through an `sfnt` face the machine offers, so the
//! tests that use them ask [`machine_offers_a_face_for`] first and skip with a sentence where
//! the answer is no (ADR 1154).

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and these pages are 100 \
              units square where no index can overflow"
)]

use std::fmt::Write as _;

use pdf_model::content::StreamSyntaxFault;
use pdf_render::{BlendMode, Command};
use pdf_syntax::Document;

/// A `/ToUnicode` `CMap` for the composite font below, mapping two codes to themselves.
///
/// A composite font with no embedded program reaches a substitute only through what its
/// codes *mean*, which is what `/ToUnicode` records — so without this the font would draw
/// nothing and the word-spacing tests would measure an empty display list.
const TO_UNICODE: &str = "/CIDInit /ProcSet findresource begin\n\
     12 dict begin\nbegincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
     2 beginbfchar\n<0020> <0020>\n<0041> <0041>\nendbfchar\nendcmap\n\
     CMapName currentdict /CMap defineresource pop\nend\nend";

/// The same, mapping two codes that are *not* code 32.
///
/// A composite font needs one to reach a substitute at all, and this one leaves `<0020>`
/// unanswered so that a two-byte code 32 arrives at the readback with every §9.10.2 method
/// having declined — which is the case `a_two_byte_code_32_is_not_read_back_as_a_space`
/// needs and which the `CMap` above would hide.
const TO_UNICODE_WITHOUT_SPACE: &str = "/CIDInit /ProcSet findresource begin\n\
     12 dict begin\nbegincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
     2 beginbfchar\n<0041> <0041>\n<0042> <0042>\nendbfchar\nendcmap\n\
     CMapName currentdict /CMap defineresource pop\nend\nend";

/// `/F6`'s encoding: a `CMap` whose one-byte range stops below 0x20, so a byte 0x20 matches no
/// codespace range and §9.7.6.3's recovery returns it as an invalid one-byte code.
const GAP_AT_SPACE: &str = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
     2 begincodespacerange\n<00> <1F>\n<8000> <FFFF>\nendcodespacerange\n\
     1 begincidrange\n<8000> <FFFF> 0\nendcidrange\nendcmap\n\
     CMapName currentdict /CMap defineresource pop\nend\nend";

/// `/F6`'s `/ToUnicode`: the one two-byte code its `CMap` defines that the test shows, read as
/// "A", which is what lets a machine's `sfnt` face stand in for the unembedded font.
const GAP_TO_UNICODE: &str = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
     1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
     1 beginbfchar\n<8041> <0041>\nendbfchar\nendcmap\n\
     CMapName currentdict /CMap defineresource pop\nend\nend";

/// A one-page fixture with a simple font `/F1` and an `Identity-H` composite font `/F0`.
///
/// Both are substituted rather than embedded, which is what makes the pair comparable: the
/// same installed face draws both, so a difference between them is a difference in the
/// rules being tested rather than in the glyphs.
///
/// Three more fonts exist for §9.3.3's readback, and each differs from `/F1` in one thing:
/// `/F2` names code 32 `/.notdef`, which no method of §9.10.2 can turn into a character —
/// `issue4304.pdf`'s shape, in 895 bytes of corpus; `/F3` names it `/bullet`, which the
/// Adobe Glyph List answers, so §9.10.2 has spoken and §9.3.3 must not; and `/F4` is a
/// composite font whose codes are two bytes, which §9.3.3 excludes by name. `/F6` is a composite
/// font whose embedded `CMap` defines no code 32 ([`GAP_AT_SPACE`]).
fn fixture(content: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Font << /F1 5 0 R /F0 6 0 R /F2 10 0 R /F3 11 0 R /F4 12 0 R /F5 14 0 R /F6 15 0 R >> \
         /ExtGState << /Half << /ca 0.5 /CA 0.5 >> /Knock << /TK true >> \
         /NoKnock << /TK false >> /Mult << /ca 0.5 /BM /Multiply >> \
         /Dark << /ca 0.5 /BM /Darken >> >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /TestCID /Encoding /Identity-H \
         /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /TestCID \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /DW 1000 /FontDescriptor 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Type /FontDescriptor /FontName /TestCID /Flags 4 \
         /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 \
         /CapHeight 700 /StemV 80 >>\nendobj\n\
         9 0 obj\n<< /Length {} >>\nstream\n{TO_UNICODE}\nendstream\nendobj\n\
         10 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding << /Type /Encoding /Differences [32 /.notdef] >> >>\nendobj\n\
         11 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding << /Type /Encoding /Differences [32 /bullet] >> >>\nendobj\n\
         12 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /TestCID /Encoding /Identity-H \
         /DescendantFonts [7 0 R] /ToUnicode 13 0 R >>\nendobj\n\
         13 0 obj\n<< /Length {} >>\nstream\n{TO_UNICODE_WITHOUT_SPACE}\nendstream\nendobj\n\
         14 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /TestCID /Encoding /Identity-V \
         /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>\nendobj\n\
         15 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /TestCID /Encoding 16 0 R \
         /DescendantFonts [7 0 R] /ToUnicode 17 0 R >>\nendobj\n\
         16 0 obj\n<< /Type /CMap /CMapName /GapAtSpace \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /Length {} >>\nstream\n{GAP_AT_SPACE}\nendstream\nendobj\n\
         17 0 obj\n<< /Length {} >>\nstream\n{GAP_TO_UNICODE}\nendstream\nendobj\n",
        content.len() + 1,
        TO_UNICODE.len() + 1,
        TO_UNICODE_WITHOUT_SPACE.len() + 1,
        GAP_AT_SPACE.len() + 1,
        GAP_TO_UNICODE.len() + 1,
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Interprets a content stream against the fixture above.
fn interpret(content: &str) -> pdf_model::Interpretation {
    let document = Document::open(fixture(content)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
}

/// Whether this machine can stand in for one of the fixture's composite fonts.
///
/// `/F0`, `/F4`, `/F5` and `/F6` embed no program, and §9.7.4.2 leaves such a font reachable only by character
/// — so `pdf-font` draws it from an `sfnt` face the machine offers and never from the compiled-in
/// faces, which are name-keyed CFF. A machine with none refuses all three and every assertion
/// about them would be a sentence about this machine's font collection. The simple fonts below
/// are unaffected: §9.6.2.2's fourteen are compiled in.
///
/// `object` is the fixture's own object number for the font — 6 for `/F0`, 12 for `/F4`, 14 for `/F5`, 15 for `/F6` — and the
/// question goes to `pdf-font`'s own search rather than to the shape of a refusal, so a load that
/// started failing for some other reason fails here rather than skipping (ADR 1154).
fn machine_offers_a_face_for(object: u32) -> bool {
    let document = Document::open(fixture("")).expect("the fixture is a valid PDF");
    let font = document.get(pdf_syntax::ObjectId {
        number: object,
        generation: 0,
    });
    let Some(font) = font.as_dict() else {
        return true;
    };
    pdf_font::LoadedFont::machine_offers_a_substitute(&document, font)
}

/// The sentence a test prints where this machine cannot stand in for a composite font.
const NO_FACE: &str = "skipped: no sfnt face on this machine can stand in for the fixture's \
                       composite font";

/// Where each glyph a content stream draws was placed, in page units.
///
/// Panics if nothing was drawn, because an empty list would satisfy every assertion below
/// about *where* something is. See the module comment.
fn placements(content: &str) -> Vec<(f32, f32)> {
    let placed: Vec<(f32, f32)> = interpret(content)
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { transform, .. } | Command::Stroke { transform, .. } => {
                Some((transform.e, transform.f))
            }
            _ => None,
        })
        .collect();
    assert!(
        !placed.is_empty(),
        "no glyph was drawn for {content:?}: either the fixture is wrong or no font on this \
         machine substitutes for it, and in the second case every test here is vacuous"
    );
    placed
}

/// §9.3.3: word spacing applies to a single-byte code 32.
#[test]
fn word_spacing_moves_the_glyph_after_a_simple_fonts_space() {
    // Helvetica's space is 278/1000 em, so at size 10 the `A` sits at 2.78 without word
    // spacing. Asking for 50 units of it must put the `A` beyond 50.
    let without = placements("BT /F1 10 Tf 0 Tw 0 0 Td ( A) Tj ET");
    let with = placements("BT /F1 10 Tf 50 Tw 0 0 Td ( A) Tj ET");

    let moved = with[0].0 - without[0].0;
    assert!(
        (moved - 50.0).abs() < 0.01,
        "one space, one word spacing: the glyph moved by {moved}"
    );
}

/// §9.3.3: and *not* to the byte value 32 inside a two-byte code.
///
/// This is the defect the family review found. The clause is explicit — word spacing "shall
/// not apply to occurrences of the byte value 32 in multiple-byte codes" — and we applied it
/// to any code equal to 32 whatever its encoded length, so an `Identity-H` line containing
/// `<0020>` was pushed right by `Tw` for every one of them. A page of Latin text cannot show
/// this, because a composite font's space is usually some other CID entirely.
#[test]
fn word_spacing_does_not_reach_a_two_byte_code_32() {
    if !machine_offers_a_face_for(6) {
        println!("{NO_FACE}");
        return;
    }
    let without = placements("BT /F0 10 Tf 0 Tw 0 0 Td <00200041> Tj ET");
    let with = placements("BT /F0 10 Tf 50 Tw 0 0 Td <00200041> Tj ET");

    assert_eq!(
        with, without,
        "a two-byte code 32 takes no word spacing, so `Tw` must change nothing"
    );
}

/// §9.3.3: nor to a one-byte 0x20 that the font's `CMap` does not define.
///
/// The clause's composite case is "a composite font that defines code 32 as a single-byte code".
/// `/F6`'s codespace has no range holding 0x20, so §9.7.6.3 calls the byte an invalid code and
/// recovers it as one byte; it is a single byte of value 32 that the `CMap` never defined, and
/// `Tw` must leave the glyph after it where it was.
#[test]
fn word_spacing_does_not_reach_a_recovered_one_byte_code_32() {
    if !machine_offers_a_face_for(15) {
        println!("{NO_FACE}");
        return;
    }
    let without = placements("BT /F6 10 Tf 0 Tw 0 0 Td <208041> Tj ET");
    let with = placements("BT /F6 10 Tf 50 Tw 0 0 Td <208041> Tj ET");

    assert_eq!(
        with, without,
        "an invalid one-byte code 32 takes no word spacing, so `Tw` must change nothing"
    );
}

/// §9.3.3: a single-byte code 32 is the ASCII SPACE character, whatever the font names it.
///
/// The clause identifies the two in order to say which glyph `Tw` applies to — "Word spacing
/// works the same way as character spacing but shall apply only to the ASCII SPACE character
/// (20h)", of "every occurrence of the single-byte character code 32 in a string" — and that
/// identification is a statement about the code. A font that names code 32 `/.notdef` has not
/// contradicted it; it has said nothing, and §9.10.2's three methods and its closing
/// permission all decline in turn.
///
/// `issue4304.pdf` is the corpus witness and is named after the defect: 895 bytes of
/// `/Times-Roman` with `/Differences [32 /.notdef …]`, drawing *Words that should have spaces
/// between them.* — in its advances — and reading back `Wordsthatshouldhavespacesbetweenthem.`
/// without this rule. **Neither text gate can see it**:
/// both strip whitespace from the comparison, deliberately, so the readback itself is the only
/// instrument there is.
#[test]
fn a_space_no_method_can_name_still_reads_back_as_one() {
    assert_eq!(interpret("BT /F2 10 Tf 0 0 Td (A B) Tj ET").text, "A B");
}

/// §9.10.2 first: a font that *does* say what code 32 means is believed.
///
/// The rule above is a last resort behind the clause's own methods, not a rule about the byte.
/// A `/Differences` naming code 32 `/bullet` is the producer's own statement, the Adobe Glyph
/// List answers it, and a space would be text the page does not show.
#[test]
fn a_code_32_the_encoding_names_is_read_as_what_it_names() {
    assert_eq!(
        interpret("BT /F3 10 Tf 0 0 Td (A B) Tj ET").text,
        "A\u{2022}B"
    );
}

/// §9.3.3: and the rule is about the code's *encoding*, exactly as the spacing rule is.
///
/// "It shall not apply to occurrences of the byte value 32 in multiple-byte codes" — so a
/// two-byte `<0020>` is not the ASCII SPACE character and gets no space, for the same reason
/// `word_spacing_does_not_reach_a_two_byte_code_32` gets no `Tw`. `/F4`'s `/ToUnicode` covers
/// `A` and `B` and leaves `<0020>` for the readback to decline.
#[test]
fn a_two_byte_code_32_is_not_read_back_as_a_space() {
    if !machine_offers_a_face_for(12) {
        println!("{NO_FACE}");
        return;
    }
    assert_eq!(
        interpret("BT /F4 10 Tf 0 0 Td <004100200042> Tj ET").text,
        "AB"
    );
}

/// §9.3.2 and §9.3.4: character spacing is added per glyph, and horizontal scaling scales it.
///
/// §9.3.4 is the half worth pinning: "If the writing mode is horizontal, it shall also
/// affect the spacing parameters Tc and Tw, as well as any positioning adjustments performed
/// by the TJ operator." Applying `Tz` to the glyph and not to the spacing is the plausible
/// wrong reading, and it drifts a line further out of place the longer it is.
#[test]
fn horizontal_scaling_reaches_the_character_spacing_too() {
    let plain = placements("BT /F1 10 Tf 5 Tc 0 0 Td (AAA) Tj ET");
    let halved = placements("BT /F1 10 Tf 5 Tc 50 Tz 0 0 Td (AAA) Tj ET");

    // Three glyphs, so two advances, each of them (width * size + Tc) * Th.
    let plain_step = plain[1].0 - plain[0].0;
    let halved_step = halved[1].0 - halved[0].0;
    assert!(
        (halved_step - plain_step / 2.0).abs() < 0.01,
        "halving Th must halve the whole advance including Tc: {plain_step} then {halved_step}"
    );
    assert!(
        plain_step > 10.0,
        "the character spacing has to be in there at all: {plain_step}"
    );
}

/// §9.3.4 and §9.4.3: a `TJ` adjustment is scaled horizontally as well.
///
/// Comparing with an otherwise identical string without the numeric adjustment isolates
/// the required +10 and +5 point deltas from the font's own advance.
#[test]
fn horizontal_scaling_reaches_a_tj_adjustment() {
    let plain = placements("BT /F1 10 Tf 0 0 Td [(A) -1000 (A)] TJ ET");
    let halved = placements("BT /F1 10 Tf 50 Tz 0 0 Td [(A) -1000 (A)] TJ ET");

    let plain_control = placements("BT /F1 10 Tf 0 0 Td (AA) Tj ET");
    let halved_control = placements("BT /F1 10 Tf 50 Tz 0 0 Td (AA) Tj ET");
    for positions in [&plain, &halved, &plain_control, &halved_control] {
        assert_eq!(positions.len(), 2, "each string must place both glyphs");
    }

    let plain_step = plain[1].0 - plain[0].0;
    let halved_step = halved[1].0 - halved[0].0;
    assert!(
        (halved_step - plain_step / 2.0).abs() < 0.01,
        "the TJ adjustment scales with Th: {plain_step} then {halved_step}"
    );
    let plain_delta = plain[1].0 - plain_control[1].0;
    let halved_delta = halved[1].0 - halved_control[1].0;
    assert!(
        (plain_delta - 10.0).abs() < 0.01,
        "-1000 at 10 pt moves the next origin by +10 points: {plain_delta}"
    );
    assert!(
        (halved_delta - 5.0).abs() < 0.01,
        "50% Tz scales the numeric adjustment to +5 points: {halved_delta}"
    );
}

/// §9.3.7: text rise moves the baseline, in *unscaled* text space units.
///
/// "Unscaled" is the rule that is easy to lose: a rise of 5 lifts the baseline by 5 user
/// units whatever the font size, so multiplying it by the size — which the surrounding
/// glyph-space-to-text-space matrix does to everything else — would make a superscript on a
/// 24-point heading five times higher than on a 5-point footnote.
#[test]
fn text_rise_is_not_scaled_by_the_font_size() {
    let small = placements("BT /F1 5 Tf 5 Ts 0 0 Td (A) Tj ET");
    let large = placements("BT /F1 25 Tf 5 Ts 0 0 Td (A) Tj ET");

    assert!(
        (small[0].1 - 5.0).abs() < 0.01 && (large[0].1 - 5.0).abs() < 0.01,
        "the rise is the same 5 units at either size: {} and {}",
        small[0].1,
        large[0].1
    );
}

/// §9.4.2, as Errata Collection 3 amends it: `q` and `Q` save and restore `Tm` and `Tlm`.
///
/// The requirement is an **addition** — issue #368, `/State` `Review` `Completed` — so it is in
/// no blockquote here: the conformance checker verifies a blockquote against `doc/md/`, which is
/// a conversion of the base text, and a sentence the errata add is not in it (ADRs 0252, 0253).
/// In the collection's own words the clause now says that within a text object the graphics
/// state stack operators q and Q "shall additionally push and pop Tm and Tlm as part of the
/// graphics state stack", and §7.8.2 gained the pointer to it in the same collection: "[s]ee
/// 9.4.1, 'General' for additional information that must be managed as part of the graphics
/// state stack when q and Q operators occur within text objects". Found by running
/// `spec-errata emit` over clause 9 before writing, which is what `doc/todo/02` §4 asks for.
/// ADR 0421.
///
/// **A pair differing only in the rule**, which is trap 8's construction and is what this needs.
/// 13 of the 974 corpus documents put a `q` or a `Q` inside a text object, and
/// `examples/operator_shape_census` finds documents that move `Tm` inside such a pair —
/// `NegativeFontSize.pdf` four times over on its first page — and one
/// crawled first page even shows a glyph from the restored matrix. What no *well-formed* file
/// does is the last of those: every page whose restore reaches a mark is a damaged content
/// stream, because a producer that closes a save inside a text object positions afresh
/// immediately afterwards, and Table 106 makes a `Tm` replace what the `Q` put back. So a
/// synthetic pair is what discriminates. ADR 0548. Both streams below show three glyphs; they
/// differ by one `q` … `Q`.
/// The same addition read for its words "within a text object": a `Q` puts back the matrices only
/// of the text object its `q` ran in. A `Q` that pops a state saved outside any text object leaves
/// the object in progress where its `Td` put it, and one that pops a state saved in an earlier
/// text object does not carry that object's matrices into this one, which §9.4.1 forbids: "they
/// shall not persist from one text object to the next". Both streams break §8.4.2's nesting, so
/// which matrices survive is the repair's choice, and the one taken keeps the object in progress
/// (ADR 9378).
#[test]
fn a_q_restores_the_text_matrices_only_of_the_text_object_that_saved_them() {
    let near = |placed: &[(f32, f32)], at: (f32, f32)| {
        placed.len() == 1 && (placed[0].0 - at.0).abs() < 0.01 && (placed[0].1 - at.1).abs() < 0.01
    };
    let saved_outside = placements("/F1 10 Tf q BT 50 50 Td Q (A) Tj ET");
    assert!(near(&saved_outside, (50.0, 50.0)), "{saved_outside:?}");
    let saved_earlier = placements("BT /F1 10 Tf 50 50 Td q ET BT Q (A) Tj ET");
    assert!(near(&saved_earlier, (0.0, 0.0)), "{saved_earlier:?}");
}

#[test]
fn q_and_q_save_the_text_matrices_inside_a_text_object() {
    // Without the save: the `Td` inside moves the line, and the third glyph follows the second
    // on that line — 100 across and 100 up from where the first was.
    let plain = placements("BT /F1 10 Tf 0 50 Td (A) Tj 100 100 Td (A) Tj (A) Tj ET");
    assert_eq!(plain.len(), 3, "three glyphs: {plain:?}");
    assert!(
        (plain[2].1 - 150.0).abs() < 0.01 && plain[2].0 > 100.0,
        "the third glyph stays on the line the Td moved to: {plain:?}"
    );

    // With it: `Q` puts `Tm` and `Tlm` back where the `q` found them, so the third glyph is
    // exactly where the second would have been — one advance along the first line. Helvetica's
    // `A` is 667/1000 em, which is 6.67 at size 10.
    let saved = placements("BT /F1 10 Tf 0 50 Td (A) Tj q 100 100 Td (A) Tj Q (A) Tj ET");
    assert_eq!(saved.len(), 3, "three glyphs: {saved:?}");
    assert!(
        (saved[2].1 - 50.0).abs() < 0.01 && (saved[2].0 - 6.67).abs() < 0.01,
        "the third glyph is back on the first line, one advance along: {saved:?}"
    );
    assert!(
        (saved[1].0 - plain[1].0).abs() < 0.01 && (saved[1].1 - plain[1].1).abs() < 0.01,
        "and the glyph *inside* the q is unmoved by any of this: {saved:?} against {plain:?}"
    );
}

/// §9.3.5: leading is used by `T*`, `'` and `"`, and `TD` sets it.
///
/// Table 103 names exactly four operators, and Table 106 gives `T*` as `0 -Tl Td` — the
/// negation being the part a reader gets backwards, since leading is "expressed as a
/// positive number" and going to the next line decreases y.
///
/// **The base text writes that code with a `TD` and Errata Collection 3 strikes it for a `Td`**
/// — issue #373, `/State` `Review` `Completed`, whose strikeout covers the `TD` on the `T*` row
/// and whose caret says `Td`. It costs no arithmetic, which is why nothing here changes: `TD`
/// sets the leading to the negation of its own `ty`, and with `ty` already `-Tl` that leaves the
/// leading where it was. What it costs is a reader, and this tree had implemented the amended
/// form. Found by `spec-errata emit` (ADR 0548); `spec-errata check` cannot see it, because a
/// one-word strike is below the four
/// that sweep compares.
#[test]
fn leading_moves_the_next_line_downwards() {
    let lines = placements("BT /F1 10 Tf 12 TL 0 50 Td (A) Tj T* (A) Tj (A) ' ET");
    assert_eq!(lines.len(), 3, "three lines, three glyphs");
    assert!(
        (lines[0].1 - 50.0).abs() < 0.01
            && (lines[1].1 - 38.0).abs() < 0.01
            && (lines[2].1 - 26.0).abs() < 0.01,
        "each line sits one leading below the last: {lines:?}"
    );
}

/// ISO 32000-2 §9.3.5: the leading is a distance in text space that neither the font size nor
/// the horizontal scaling reaches.
///
/// > The leading parameter, T l, shall be specified in unscaled text space units.
///
/// `T*` moves the line matrix by `(0, −Tl)` before any of §9.4.4's `Tfs` and `Th` are applied,
/// so at 20 points and 50 per cent scaling a leading of 12 is still 12 — and the text matrix
/// itself is text space, so under a `Tm` that doubles it the same leading moves the line by 24 on
/// the page.
#[test]
fn leading_is_in_unscaled_text_space_units() {
    let scaled = placements("BT /F1 20 Tf 50 Tz 12 TL 0 50 Td (A) Tj T* (A) Tj ET");
    assert_eq!(scaled.len(), 2, "two lines, two glyphs: {scaled:?}");
    assert!(
        (scaled[0].1 - scaled[1].1 - 12.0).abs() < 0.01,
        "neither Tfs nor Th scales the leading: {scaled:?}"
    );

    let doubled = placements("BT /F1 10 Tf 12 TL 2 0 0 2 0 80 Tm (A) Tj T* (A) Tj ET");
    assert_eq!(doubled.len(), 2, "two lines, two glyphs: {doubled:?}");
    assert!(
        (doubled[0].1 - doubled[1].1 - 24.0).abs() < 0.01,
        "the text matrix does, because the leading is in text space: {doubled:?}"
    );
}

/// ISO 32000-2 §9.3.5: the leading moves the vertical coordinate in vertical writing too.
///
/// > This parameter shall apply to the vertical coordinate in text space, independently of the
/// > writing mode.
///
/// `/F5` is the fixture's composite font under `Identity-V` (writing mode 1, §9.7.4.3), where
/// showing a glyph advances the text matrix downwards rather than across. `T*` starts the next
/// line from the line matrix, so the second line's first glyph sits exactly one leading below
/// the first line's and not one leading to the side of it.
#[test]
fn leading_moves_the_vertical_coordinate_in_vertical_writing() {
    if !machine_offers_a_face_for(14) {
        println!("{NO_FACE}");
        return;
    }
    let lines = placements("BT /F5 10 Tf 12 TL 50 90 Td <00410041> Tj T* <0041> Tj ET");
    assert_eq!(lines.len(), 3, "three glyphs over two lines: {lines:?}");
    let (first, next) = (lines[0], lines[2]);
    assert!(
        (first.0 - next.0).abs() < 0.01 && (first.1 - next.1 - 12.0).abs() < 0.01,
        "the next line starts one leading below the last, in vertical writing too: {lines:?}"
    );
}

/// ISO 32000-2 §9.3.1: a text state operator outside a text object, and what it survives.
///
/// > The text state operators may appear outside text objects, and the values they set are
/// > retained across text objects in a single content stream.
///
/// The clause's next sentence is the other half — "[l]ike other graphics state parameters,
/// these parameters shall be initialised to their default values at the beginning of each
/// page" — and both fall out of the same construction, which is that the text state lives in
/// the graphics state rather than in the text object. So `Q` restores it, which is the part a
/// text object of its own could not show: the `TL` set before the first `BT` is still in force
/// inside the *second* one, and the `TL` set inside a `q` is not.
///
/// **This is the sentence §9.3's row rests its `implemented` on**, and the family's other tests
/// each set a parameter inside the text object that uses it, so none of them asserts it.
#[test]
fn a_text_state_operator_outside_a_text_object_is_retained_and_saved() {
    let across =
        placements("12 TL BT /F1 10 Tf 0 50 Td (A) Tj ET BT /F1 10 Tf 0 30 Td (A) Tj T* (A) Tj ET");
    assert_eq!(across.len(), 3, "three glyphs: {across:?}");
    assert!(
        (across[2].1 - 18.0).abs() < 0.01,
        "the leading set before the first BT still moves the line inside the second: {across:?}"
    );

    let saved = placements("12 TL q 40 TL Q BT /F1 10 Tf 0 50 Td (A) Tj T* (A) Tj ET");
    assert_eq!(saved.len(), 2, "two glyphs: {saved:?}");
    assert!(
        (saved[1].1 - 38.0).abs() < 0.01,
        "and `Q` restores it, because the text state is part of the graphics state: {saved:?}"
    );
}

/// §9.3.1: "Zero sized text shall not mark or clip any pixels (depending on text render
/// mode)."
///
/// The clipping half is the one worth a test, and it is worth it because the safe-looking
/// implementation is wrong in the dangerous direction: a zero-sized glyph collapses to a
/// point, and clipping to a degenerate path hides everything painted afterwards.
#[test]
fn zero_sized_text_neither_marks_nor_clips() {
    let marked = interpret("BT /F1 0 Tf 0 0 Td (A) Tj ET");
    assert!(
        marked.display_list.commands().is_empty(),
        "zero-sized text marks nothing: {:?}",
        marked.display_list.commands().len()
    );

    let clipped = interpret("BT /F1 0 Tf 7 Tr 0 0 Td (A) Tj ET 0 0 100 100 re f");
    let rectangle = clipped
        .display_list
        .commands()
        .last()
        .expect("the rectangle is drawn");
    assert!(
        rectangle.clip().is_none(),
        "zero-sized text clips nothing either"
    );
}

/// The first glyph's transform for a content stream: where it is put and how large it is.
fn first_glyph(content: &str) -> pdf_render::Transform {
    interpret(content)
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Fill { transform, .. } | Command::Stroke { transform, .. } => Some(*transform),
            _ => None,
        })
        .expect("the fixture's Helvetica is compiled in, so a glyph is drawn")
}

/// §9.2.2: "When executed for the first time after BT, Td shall establish the text position in
/// the current user coordinate system", and what a `Tf` of 12 produces "is not a 12-point glyph,
/// but rather a 12-unit glyph, where the unit size shall be that of the text space at the time
/// the glyphs are rendered on the page" — its EXAMPLE 3 scales the text space and the glyph
/// with it.
#[test]
fn the_first_td_places_the_text_and_the_size_is_in_text_space_units() {
    let twelve = first_glyph("BT /F1 12 Tf 30 40 Td (A) Tj ET");
    assert_eq!(
        (twelve.e, twelve.f),
        (30.0, 40.0),
        "the first Td is the position"
    );

    let twenty_four = first_glyph("BT /F1 24 Tf 30 40 Td (A) Tj ET");
    assert!(
        (twenty_four.a - 2.0 * twelve.a).abs() < 1e-6
            && (twenty_four.d - 2.0 * twelve.d).abs() < 1e-6,
        "the size is the scale factor: {twelve:?} at 12, {twenty_four:?} at 24"
    );

    let scaled_space = first_glyph("2 0 0 2 0 0 cm BT /F1 12 Tf 15 20 Td (A) Tj ET");
    assert_eq!(
        (scaled_space.e, scaled_space.f),
        (30.0, 40.0),
        "Td's operands are in the current user space"
    );
    assert!(
        (scaled_space.a - twenty_four.a).abs() < 1e-6
            && (scaled_space.d - twenty_four.d).abs() < 1e-6,
        "a 12-unit glyph in a text space twice the size is the 24-unit glyph: {scaled_space:?}"
    );
}

/// §9.3.1 NOTE: "Negative text font size is permitted."
///
/// It draws the glyph upside down and advances leftwards, both of which fall out of the
/// arithmetic. What does not fall out is the extracted text: the word-break threshold is a
/// fraction of the font size, and a negative threshold is below every gap there is, so every
/// glyph would look like the start of a new word; the threshold takes the size's magnitude.
#[test]
fn a_negative_font_size_draws_and_reads_normally() {
    let document = Document::open(fixture("BT /F1 -10 Tf 0 50 Td (AB) Tj ET")).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);

    assert_eq!(
        interpretation.text.trim(),
        "AB",
        "no word break belongs between the two: {:?}",
        interpretation.text
    );
    let Some(Command::Fill { transform, .. }) = interpretation.display_list.commands().first()
    else {
        panic!("a negative size still draws");
    };
    assert!(
        transform.d < 0.0,
        "and the glyph is flipped rather than skipped: {transform:?}"
    );
}

/// Whether a content stream reported §9.3.8's text knockout.
fn reports_knockout(content: &str) -> bool {
    interpret(content)
        .unsupported
        .iter()
        .any(|item| matches!(item, pdf_model::Unsupported::TextKnockout { .. }))
}

/// Whether a content stream's text object became §9.3.8's knockout group.
/// The blend mode and isolation of the text object's knockout group, where one is drawn.
fn knockout_group(content: &str) -> Option<(BlendMode, bool)> {
    interpret(content)
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Group {
                knockout: true,
                blend,
                isolated,
                ..
            } => Some((*blend, *isolated)),
            _ => None,
        })
}

fn draws_knockout(content: &str) -> bool {
    interpret(content)
        .display_list
        .commands()
        .iter()
        .any(|command| matches!(command, Command::Group { knockout: true, .. }))
}

/// §9.3.8 makes a text object a knockout group where it could change the page.
///
/// `Tk`'s initial value is true, and the clause defines that as treating the text object "as
/// if it were a non-isolated knockout transparency group", so that "later glyphs shall
/// overwrite ('knock out') earlier ones in the area of overlap". The display list can say
/// exactly that (§11.4.6), so the object becomes one
/// `Command::Group` — but only where the two models differ, which needs *both* of the
/// clause's conditions: the paint composites, and two glyphs overlap.
///
/// The test drives all four combinations from one fixture, because the value of the
/// condition is entirely in its precision — wrapping every page of text under a constant
/// alpha would build a group for a difference that cannot be on almost any of them, and cost
/// every one of those pages a buffer. Two glyphs are overlapped by moving the text matrix
/// back by less than an advance.
#[test]
fn text_knockout_becomes_a_group_only_where_the_two_models_differ() {
    let overlapping = "BT /F1 24 Tf 10 50 Td (A) Tj -8 0 Td (A) Tj ET";
    let apart = "BT /F1 24 Tf 10 50 Td (A) Tj 40 0 Td (A) Tj ET";

    assert!(
        draws_knockout(&format!("/Half gs {overlapping}")),
        "two overlapping glyphs at half alpha are where knockout shows"
    );
    assert!(
        !draws_knockout(&format!("/Half gs {apart}")),
        "glyphs that do not overlap composite the same either way"
    );
    assert!(
        !draws_knockout(overlapping),
        "opaque glyphs under the Normal blend mode overwrite what they cover either way"
    );
    assert!(
        !draws_knockout(&format!("/Half gs /NoKnock gs {overlapping}")),
        "/TK false asks for exactly the model this renderer has"
    );
    assert!(
        !reports_knockout(&format!("/Half gs {overlapping}")),
        "and what is drawn is not also reported"
    );
}

/// A text object whose glyphs *blend* is still drawn as §9.3.8's group, by one of two routes.
///
/// The clause makes the implicit group **non-isolated**, and this renderer composites a group's
/// elements onto transparency; §11.4.4's NOTE 3 makes those the same computation only where every
/// element blends Normal. ADR 1000 builds the two constructions the clause admits:
/// where the mode is affine in the source — `Multiply` is — it moves from the glyphs to the
/// group's `Do` and the glyphs are drawn Normal on transparency, which is equal pixel for pixel
/// (`blend_at_the_do`'s derivation); otherwise the group is built on §11.4.6's own backdrop,
/// `isolated: false` beside `knockout: true`, which the oracle's backend draws. Neither is a
/// report, and the flat drawing this test used to pin was the double border NOTE 2 exists to
/// prevent.
#[test]
fn text_knockout_with_a_blending_glyph_takes_one_of_the_two_constructions() {
    let overlapping = "BT /F1 24 Tf 10 50 Td (A) Tj -8 0 Td (A) Tj ET";
    let (blend, isolated) = knockout_group(&format!("/Mult gs {overlapping}"))
        .expect("Multiply commutes with the weighted average, so the group is drawn");
    assert_eq!(
        (blend, isolated),
        (BlendMode::Multiply, true),
        "the affine mode moves to the group's Do and the glyphs draw on transparency"
    );
    assert!(
        !reports_knockout(&format!("/Mult gs {overlapping}")),
        "and what is drawn is not also reported"
    );
    // `Darken` does not commute with the weighted average — but two glyphs of one colour
    // average to that colour whatever the weights, so the mode still moves to the `Do`.
    let (blend, isolated) = knockout_group(&format!("/Dark gs {overlapping}"))
        .expect("glyphs of one colour let any separable mode move to the Do");
    assert_eq!(
        (blend, isolated),
        (BlendMode::Darken, true),
        "one colour is the other condition under which the mode moves"
    );
    // Two colours under `Darken` is the case neither shortcut covers: §11.4.6's own backdrop.
    let two_colours = "BT /F1 24 Tf 10 50 Td 0 g (A) Tj -8 0 Td 0.5 g (A) Tj ET";
    let (blend, isolated) = knockout_group(&format!("/Dark gs {two_colours}"))
        .expect("a mode that does not commute takes §11.4.6's own backdrop");
    assert_eq!(
        (blend, isolated),
        (BlendMode::Normal, false),
        "the glyphs keep their mode and the group seeds from the immediate backdrop"
    );
    assert!(
        !reports_knockout(&format!("/Dark gs {two_colours}")),
        "drawn on the backdrop is drawn, not reported"
    );
}

/// §9.3.8: a `/TK` set inside a text object is ignored.
///
/// > Any TK value in a graphics state parameter dictionary installed using the gs operator
/// > shall be ignored between the BT and ET operators delimiting a text object.
///
/// So the `/NoKnock gs` below changes nothing, and the object still reports — where the same
/// operator one line earlier, outside the `BT`, silences it. This is the only text state
/// parameter with a rule of that kind, and the natural implementation reads the key wherever
/// it appears.
#[test]
fn a_text_knockout_set_inside_a_text_object_is_ignored() {
    assert!(
        draws_knockout("/Half gs BT /NoKnock gs /F1 24 Tf 10 50 Td (A) Tj -8 0 Td (A) Tj ET"),
        "a /TK between BT and ET does not take effect"
    );
    assert!(
        !draws_knockout("/Half gs /NoKnock gs BT /F1 24 Tf 10 50 Td (A) Tj -8 0 Td (A) Tj ET"),
        "the same dictionary outside the text object does"
    );
}

/// ISO 32000-2 Table 106: `TD` "shall have the same effect as this code: - t y TL t x t y Td".
///
/// A `tx` that is not a number leaves the `Td` with no position to move to, and the `TL` before it
/// with the `ty` it needs: the leading is set and the line is not moved, and the page says the
/// operand was not a number (ADR 3379). `T*` then moves one leading down from where the line
/// still is.
#[test]
fn a_td_with_a_wrong_tx_still_sets_the_leading_from_its_ty() {
    let content = "BT /F1 10 Tf 0 50 Td (A) Tj (x) -12 TD (A) Tj T* (A) Tj ET";
    let lines = placements(content);
    assert_eq!(lines.len(), 3, "three glyphs: {lines:?}");
    assert!(
        (lines[1].1 - 50.0).abs() < 0.01 && (lines[2].1 - 38.0).abs() < 0.01,
        "the TD moved nothing and set a leading of 12: {lines:?}"
    );
    let reported = interpret(content).unsupported.iter().any(|report| {
        report.stream_syntax_fault() == Some(StreamSyntaxFault::TextOperandNotANumber)
    });
    assert!(reported, "the operand that is not a number is said");
}

/// ISO 32000-2 Table 107: `"` "shall have the same effect as this code: a w Tw a c Tc string '",
/// and `aw` and `ac` "shall be numbers". An `aw` of another type is a `Tw` given one, which keeps
/// the word spacing in force (ADR 3355); the `ac` beside it still sets the character spacing, and
/// the string is shown (ADR 3379).
#[test]
fn a_quote_with_a_wrong_aw_keeps_the_word_spacing_and_sets_the_character_spacing() {
    let wrong = "BT /F1 10 Tf 7 Tw 12 TL 0 62 Td (x) 5 ( A) \" ET";
    let stated = "BT /F1 10 Tf 7 Tw 12 TL 0 62 Td 7 5 ( A) \" ET";
    assert_eq!(placements(wrong), placements(stated));
    let changed = placements("BT /F1 10 Tf 7 Tw 12 TL 0 62 Td 0 5 ( A) \" ET");
    assert_ne!(
        placements(stated),
        changed,
        "control: the word spacing reaches the glyph after the space"
    );
    let faults: Vec<_> = interpret(wrong)
        .unsupported
        .iter()
        .filter_map(pdf_model::Unsupported::stream_syntax_fault)
        .collect();
    assert_eq!(faults, vec![StreamSyntaxFault::TextOperandNotANumber]);
}

/// ISO 32000-2 Table 107 gives `Tj`, `'` and `"` a `string` operand. One of another type shows
/// nothing and is said; `'` "shall have the same effect as this code: T* string Tj", so its move
/// to the next line is still made, and the glyph after it stands where it would have (ADR 3419).
#[test]
fn a_shown_operand_that_is_not_a_string_shows_nothing_and_is_said() {
    let wrong = "BT /F1 10 Tf 12 TL 0 62 Td /A Tj 65 ' (A) Tj ET";
    let stated = "BT /F1 10 Tf 12 TL 0 62 Td T* (A) Tj ET";
    assert_eq!(placements(wrong), placements(stated));
    assert_eq!(placements(stated).len(), 1, "control: one glyph is shown");
    let faults: Vec<_> = interpret(wrong)
        .unsupported
        .iter()
        .filter_map(pdf_model::Unsupported::stream_syntax_fault)
        .collect();
    assert_eq!(
        faults,
        vec![
            StreamSyntaxFault::TextOperandNotAString,
            StreamSyntaxFault::TextOperandNotAString
        ]
    );
    let shown: Vec<_> = interpret("BT /F1 10 Tf 0 62 Td (A) Tj ET")
        .unsupported
        .iter()
        .filter_map(pdf_model::Unsupported::stream_syntax_fault)
        .collect();
    assert!(shown.is_empty(), "control: a string is not said: {shown:?}");
}

/// ISO 32000-2 §7.3.6 sets an array no length and Annex C's "Size of arrays" names no figure, so
/// a valid `TJ` array of ten thousand elements draws every string in it and reaches no bound
/// (ADR 3380). Each adjustment takes back the advance of the `A` before it — Helvetica's 667 —
/// so every glyph stays on the page.
#[test]
fn a_tj_of_ten_thousand_elements_draws_whole() {
    let mut array = String::new();
    for _ in 0..5_000 {
        array.push_str("(A) 667 ");
    }
    let content = format!("BT /F1 10 Tf 10 50 Td [{array}] TJ ET");
    assert_eq!(placements(&content).len(), 5_000, "one glyph per string");
    let limits: Vec<_> = interpret(&content)
        .unsupported
        .into_iter()
        .filter(|report| matches!(report, pdf_model::Unsupported::LimitReached { .. }))
        .collect();
    assert_eq!(limits, vec![], "no bound is reached");
}
