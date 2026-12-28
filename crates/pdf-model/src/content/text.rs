//! Showing text: §9.4's positioning, Table 104's rendering modes, and the readback.
//!
//! One pass places the glyphs and extracts the page's text from the same code-to-glyph
//! decisions, which is what makes the readback evidence about the rendering. §9.3.8's text
//! knockout and §11.7.4.4's implicit per-glyph group are judged at `ET`, where the finished
//! object can be seen whole.

use pdf_render::{Path, Rect, Transform};

use super::overlap::PaintedBoxes;
use super::transparency::AlphaSourcesSeen;

mod accounts;
mod end_object;
mod glyph_painting;
mod paint;
mod placement;
mod readback;
mod show;
mod type3;
mod word_gaps;

pub(super) use accounts::FontAccounts;
#[cfg(test)]
pub(super) use accounts::tests::read_stated_font;
pub(super) use readback::{RecordsMark, Replacement};
pub(super) use word_gaps::WordGaps;

/// What a text object owns, as against what the graphics state does.
///
/// ISO 32000-2 §9.4.1 draws the line:
///
/// > In addition, three parameters may be specified only within a text object and shall not
/// > persist from one text object to the next
///
/// Two of the three are fields here. The third, `Trm`, "is actually just an intermediate
/// result" and is recomputed for each glyph in [`Interpreter::show_text`](crate::content::Interpreter::show_text) rather than
/// stored. The accumulated clipping path joins them because it has exactly the same scope —
/// §9.3.6 starts it at `BT` and consumes it at `ET` — and because keeping it out of
/// [`GraphicsState`](super::GraphicsState) is what stops `q`/`Q` from saving and restoring something the
/// specification never puts in the graphics state.
///
/// A `BT` resets the whole struct, which is Table 105's requirement for the two matrices
/// and §9.3.6's for the third field, in one line that cannot get one of them wrong.
#[derive(Debug, Default)]
pub(super) struct TextObject {
    /// `Tm`, the text matrix.
    pub(super) matrix: Transform,
    /// `Tlm`, the text line matrix: `Tm` as it was at the start of the current line.
    pub(super) line: Transform,
    /// Glyph outlines accumulated by rendering modes 4 to 7, already in page space.
    ///
    /// Empty means no clipping mode has shown a glyph with an outline, which §9.3.6 makes a
    /// meaningful state of its own rather than an empty clip — see
    /// [`Interpreter::end_text_object`](crate::content::Interpreter::end_text_object).
    pub(super) clip: Path,
    /// Where this object's glyphs have marked the page under a paint that composites.
    ///
    /// `None` for a Type 3 glyph, whose ink is a content stream this does not run twice to
    /// find out. Accumulated rather than reported per glyph because knockout is a property
    /// of the *text object*: one glyph cannot overlap itself, so the difference §9.3.8
    /// describes needs two — see [`Interpreter::end_text_object`](crate::content::Interpreter::end_text_object).
    pub(super) composited: PaintedBoxes,
    /// Whether two of those glyphs were found to overlap, which is what `Tk` would change.
    pub(super) knockout_owed: bool,
    /// Command ranges holding one glyph's fill and stroke, for §11.7.4.4's implicit group.
    ///
    /// A glyph shown in rendering mode 2 or 6 is filled *and* stroked, and the clause makes
    /// that pair one object rather than two — the same requirement §11.6.2 places on `B`. The
    /// ranges are collected rather than wrapped as they are drawn because §9.3.8's own group
    /// may turn out to enclose the whole object, and a knockout group inside a knockout group
    /// is not something either backend can state; which of the two is built is therefore one
    /// decision, taken at `ET` in [`Interpreter::end_text_object`](crate::content::Interpreter::end_text_object).
    ///
    /// Each range carries the readings of §11.6.4.3's `/AIS` its two parts were painted under:
    /// the one in force at the showing operator, and whatever a tiling cell among them ran
    /// under — the pair's own, as a `B`'s is (ADR 1306).
    pub(super) combined: Vec<(usize, usize, AlphaSourcesSeen)>,
    /// How many commands the display list held at this object's `BT`.
    ///
    /// §9.3.8 makes a text object with `Tk` true "equivalent to treating the entire text
    /// object as if it were a non-isolated knockout transparency group", so what the group
    /// contains is everything drawn between `BT` and `ET` — which is this mark to the end.
    pub(super) start: usize,
    /// The enclosing content's record of §11.6.4.3's readings, held while this object keeps
    /// its own: §9.3.8's group is the object's glyphs, so the readings it asks about are the
    /// ones they were shown under, from the reading in force at `BT` on
    /// (`Interpreter::open_reading_scope`, ADR 1306). `None` outside a text object.
    pub(super) enclosing_reading: Option<super::transparency::Readings>,
}

impl TextObject {
    /// Records where a glyph marked the page, and whether §9.3.8 could show on this object.
    ///
    /// `bounds` is `None` where the ink is not known — a Type 3 glyph — and an unknown box is
    /// taken to overlap everything, which is the safe direction for a *report*: it may say a
    /// text object could differ where it does not, and never the reverse.
    fn note_knockout(&mut self, bounds: Option<Rect>) {
        self.knockout_owed = self.knockout_owed || self.composited.meets(bounds);
        self.composited.push(bounds);
    }
}

/// How many codes drew `.notdef` for a glyph refused for an evaluator defect, and the first.
#[derive(Debug, Clone)]
pub(super) struct StandIn {
    /// How many of the font's drawn codes it was.
    pub(super) codes: u32,
    /// The first such glyph, with the defect, for the page's report.
    pub(super) first: pdf_font::OutlineRefused,
}

/// What a page's codes got out of one font, tallied while they are shown.
#[derive(Debug, Clone, Default)]
pub(super) struct Coverage {
    /// Codes that reached an outline.
    pub(super) drawn: u32,
    /// Codes that did not.
    pub(super) empty: u32,
    /// How many of `empty` were §9.10.2's uncovered characters, which decides which of the
    /// two reports a silent font gets.
    pub(super) uncovered: u32,
    /// How many of `empty` were codes of a substituted font whose route to a glyph ends at what
    /// the file states — a glyph name no route reaches, no glyph name, or no character — which
    /// no face on any machine would draw (`LoadedFont::unreached_in_substitute`, ADR 2880).
    pub(super) unreached: u32,
    /// The first of them, for the page's report to name.
    pub(super) first_unreached: Option<pdf_font::UnreachedCode>,
    /// How many of `empty` reached a glyph the program holds and describes as empty, though the file
    /// names a character for the code: a mark no reader makes, and none this one failed to.
    pub(super) described_empty: u32,
    /// How many of `empty` reached a glyph the program's repair could not draw — a CID-keyed
    /// CFF read against an empty Private DICT, whose glyph calls a local subroutine (ADR 0808).
    pub(super) lost: u32,
    /// The repair's own sentence, taken from the font the first time `lost` is raised, so that
    /// the page's report can say what was done to the program and not only what it cost.
    pub(super) shortfall: Option<String>,
    /// How many of `empty` reached a glyph whose program the evaluator refused — a charstring
    /// past the operation budget (ADR 2572) or any other error running it — which is a mark the
    /// file may describe and this page did not draw (ADR 2586).
    pub(super) refused: u32,
    /// The first such refusal, with the glyph and the evaluator's reason, for the page's report.
    pub(super) refusal: Option<pdf_font::OutlineRefused>,
    /// The codes that drew `.notdef` in place of a glyph whose charstring reaches a defect of the
    /// charstring evaluator, refused before it ran (A1264, ADR 4027). Written only into a font's
    /// page-wide tally, on the cold path `Interpreter::count_stand_ins` takes once the font has
    /// drawn one; a show string's own `Coverage` leaves it `None`, so a page that never meets
    /// such a glyph pays one pointer and no work per string or glyph.
    pub(super) stand_in: Option<Box<StandIn>>,
    /// Whether the font's descriptor sets both Table 121's Symbolic and Nonsymbolic flags, which
    /// §9.8.2 says "shall not both be set": the reading that chose the empty glyphs is the one the
    /// clause's "should always check the Symbolic flag" gives such a file (ADR 1411).
    pub(super) both_flags: bool,
    /// Whether the program describes no outline for any glyph it holds, asked once at the first
    /// empty code. Such a font draws nothing by §9.7.6.3's own route, and the page does not report
    /// it (ADR 1411).
    pub(super) outline_free: Option<bool>,
}

#[cfg(test)]
mod tests {
    //! `separate_text`'s gap, read in §9.4.4's text space (ADR 1490).
    //!
    //! Each page is one `TJ` in Helvetica at 20 units, whose `a` and `b` are 556 thousandths wide
    //! and whose space is 278, so — with fewer steps than a font's own threshold is read off (ADR
    //! 1515) — the threshold is 278 × 20 / 1000 × 0.5 = 2.78 text-space units at `20 Tf` and 0.139
    //! at `1 Tf`. The steps each readback is measured in follow from §9.4.4's `tx` and the `Tm`
    //! written beside it; the threshold they are compared with does not. Half a space, an eighth
    //! of an em for a font that states none, and the lower per-font threshold are choices — the
    //! standard leaves word boundaries to a heuristic — argued in ADRs 1502 and 1515, and the
    //! tests below pin those choices.

    #![expect(
        clippy::arithmetic_side_effects,
        reason = "test code: the fixture's offsets are computed from strings this module wrote"
    )]

    use std::fmt::Write as _;

    use pdf_render::Transform;

    use super::super::Interpreter;

    /// The readback of a one-page document whose content stream is `content`, in Helvetica.
    fn readback(content: &str) -> String {
        readback_in(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            content,
        )
    }

    /// The readback of a one-page document whose content stream is `content`, in `font`.
    fn readback_in(font: &str, content: &str) -> String {
        interpretation_in(font, content).text
    }

    /// The interpretation of a one-page document whose content stream is `content`, in `font`.
    fn interpretation_in(font: &str, content: &str) -> crate::Interpretation {
        interpretation_of("<< /Font << /F1 5 0 R >> >>", &[font.to_owned()], content)
    }

    /// A stream object's text: `dictionary`'s entries with `/Length` added, then `data`.
    fn stream(dictionary: &str, data: &str) -> String {
        format!(
            "<< {dictionary} /Length {} >>\nstream\n{data}\nendstream",
            data.len() + 1
        )
    }

    /// The interpretation of a one-page document whose content stream is `content`, whose page
    /// states `resources`, and whose objects from 5 on are `objects`, in order.
    fn interpretation_of(
        resources: &str,
        objects: &[String],
        content: &str,
    ) -> crate::Interpretation {
        let mut body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources {resources} /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n{}\nendobj\n",
            stream("", content),
        );
        for (number, object) in (5..).zip(objects) {
            let _ = write!(body, "{number} 0 obj\n{object}\nendobj\n");
        }
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        let mut cursor = out.len();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(cursor);
            cursor += object.len();
        }
        out.push_str(&body);
        let xref_at = out.len();
        let size = offsets.len() + 1;
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let document =
            pdf_syntax::Document::open(out.into_bytes()).expect("the fixture is a valid file");
        let pages = crate::Pages::new(&document);
        let page = pages.get(0).expect("one page");
        crate::interpret(&document, &page)
    }

    /// ISO 32000-2 §14.9.4: "The `ActualText` value shall be used as a replacement, not a
    /// description, for the content". A section inside the replaced one recorded a range over text
    /// that is gone, so its range may not reach `world`, which is read back after it (ADR 9713).
    #[test]
    fn a_record_made_inside_a_replaced_section_stays_inside_its_replacement() {
        let page = |inner: &str| {
            interpretation_in(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
                &format!(
                    "BT /F1 20 Tf 10 100 Td /Span <</ActualText (x)>> BDC {inner} (hello) Tj EMC \
                     EMC (world) Tj ET"
                ),
            )
        };

        // The artifact was the marks the replacement stands for, and the replacement is not one.
        let artifact = page("/Artifact BMC");
        assert_eq!(artifact.text, "xworld");
        let ranges: Vec<_> = artifact
            .artifacts
            .iter()
            .map(|a| (a.range.start, a.range.end))
            .collect();
        assert_eq!(ranges, [(0, 0)]);

        // A language stated for part of the content is not one for the text in its place.
        let language = page("/Span <</Lang (de)>> BDC");
        assert_eq!(language.text, "xworld");
        assert!(language.described.is_empty(), "{:?}", language.described);

        // A content item inside is what the replacement is the text of.
        let item = page("/P <</MCID 0>> BDC");
        assert_eq!(item.text, "xworld");
        let ranges: Vec<_> = item
            .marked
            .iter()
            .map(|m| (m.range.start, m.range.end))
            .collect();
        assert_eq!(ranges, [(0, 1)]);
    }

    /// Two content items inside one replaced section share its text as ADR 2976 has two items of
    /// one element share theirs: the first carries it and the second nothing. A section that is an
    /// item itself keeps it from both.
    #[test]
    fn a_replacement_is_the_text_of_one_content_item() {
        let page = |outer: &str| {
            let read = interpretation_in(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
                &format!(
                    "BT /F1 20 Tf 10 100 Td /Span <<{outer} /ActualText (x)>> BDC \
                     /P <</MCID 0>> BDC (he) Tj EMC /P <</MCID 1>> BDC (llo) Tj EMC EMC \
                     (world) Tj ET"
                ),
            );
            assert_eq!(read.text, "xworld");
            read.marked
                .iter()
                .map(|m| (m.mcid, m.range.start, m.range.end))
                .collect::<Vec<_>>()
        };
        assert_eq!(page(""), [(0, 0, 1), (1, 0, 0)]);
        assert_eq!(page("/MCID 2"), [(0, 0, 0), (1, 0, 0), (2, 0, 1)]);
    }

    /// A glyph is given the replacement of the section that showed it and of no other: the hyphen's
    /// section reads back as nothing, at the byte where the next one's text begins.
    #[test]
    fn a_glyph_replaced_by_nothing_is_not_given_the_next_sections_text() {
        let read = interpretation_in(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "BT /F1 20 Tf 10 100 Td /Span <</ActualText ()>> BDC (-) Tj EMC \
             /Span <</ActualText (x)>> BDC (k) Tj EMC ET",
        );
        assert_eq!(read.text, "x");
        let spans: Vec<_> = read
            .text_layer
            .iter()
            .map(|g| (g.span.start, g.span.end))
            .collect();
        assert_eq!(spans, [(0, 0), (0, 1)]);
    }

    /// ISO 32000-2 §14.9.4 takes the word break between two consecutive replaced sections away. A
    /// space shown between them goes with it, and a section opened after that space begins where
    /// the space was, not past the text its content becomes.
    #[test]
    fn a_space_taken_away_between_two_replacements_leaves_no_range_past_the_text() {
        let read = interpretation_in(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "BT /F1 20 Tf 10 100 Td /Span <</ActualText (a)>> BDC (k) Tj EMC ( ) Tj \
             /Artifact BMC /Span <</ActualText (b)>> BDC (k) Tj EMC EMC ET",
        );
        assert_eq!(read.text, "ab");
        let spans: Vec<_> = read
            .text_layer
            .iter()
            .map(|g| (g.span.start, g.span.end))
            .collect();
        assert_eq!(spans, [(0, 1), (1, 1), (1, 2)]);
        let ranges: Vec<_> = read
            .artifacts
            .iter()
            .map(|a| (a.range.start, a.range.end))
            .collect();
        assert_eq!(ranges, [(1, 2)]);
    }

    /// ISO 32000-2 §7.8.3 scopes a resource name to the dictionary that defines it, so the `/F1` of
    /// a form and the `/F1` of the page that draws it are two fonts, and the form's font drawing
    /// nothing is said although the page's drew (ADR 9712). The form's font reaches its program's
    /// space for a code its `/ToUnicode` calls `A`: a mark the file names and the program lacks.
    #[test]
    fn a_forms_font_that_drew_nothing_is_said_beside_the_pages_font_of_its_name() {
        let mut program = String::new();
        for byte in include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf") {
            let _ = write!(program, "{byte:02X}");
        }
        program.push('>');
        let blank = [
            "<< /Type /Font /Subtype /TrueType /BaseFont /Blank /FirstChar 65 /LastChar 65 \
             /Widths [500] /FontDescriptor 8 0 R /ToUnicode 10 0 R \
             /Encoding << /Type /Encoding /Differences [65 /space] >> >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Blank /Flags 32 /FontBBox [0 0 1000 1000] \
             /ItalicAngle 0 /Ascent 900 /Descent -200 /CapHeight 700 /StemV 80 \
             /FontFile2 9 0 R >>"
                .to_owned(),
            stream("/Filter /ASCIIHexDecode", &program),
            stream(
                "",
                "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
                 1 begincodespacerange <00> <FF> endcodespacerange\n\
                 1 beginbfchar <41> <0041> endbfchar\nendcmap end end",
            ),
        ];
        let page = |helvetica: &str| {
            let mut objects = vec![
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
                stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
                     /Resources << /Font << /F1 7 0 R >> >>",
                    "BT /F1 20 Tf 10 50 Td (A) Tj ET",
                ),
            ];
            objects.extend(blank.iter().cloned());
            let interpretation = interpretation_of(
                "<< /Font << /F1 5 0 R >> /XObject << /Fm 6 0 R >> >>",
                &objects,
                &format!("{helvetica} /Fm Do"),
            );
            format!("{:?}", interpretation.unsupported)
        };
        let said = "font /F1's program has no outline for any of the 1 code(s)";

        // The form alone: the font that draws nothing is said.
        let alone = page("");
        assert!(alone.contains(said), "{alone}");
        // And beside a page's `/F1` that drew its own string.
        let beside = page("BT /F1 20 Tf 10 100 Td (A) Tj ET");
        assert!(beside.contains(said), "{beside}");
    }

    /// A `TJ` of `words` words, each `(ab) -10 (ab)` and then `gap` before the next.
    fn words_set_apart(gap: i32, words: usize) -> String {
        let mut array = String::new();
        for _ in 0..words {
            let _ = write!(array, "(ab) -10 (ab) {gap} ");
        }
        format!("BT /F1 20 Tf 10 100 Td [{array}] TJ ET")
    }

    /// A `TJ` written in reading order under a mirroring `Tm`: each adjustment of 1000 moves the
    /// pen back by 20 in text space, twice the 11.12 the glyph advanced, so there is no gap to
    /// read — and along user-space x the mirror made each one a step of 8.88 rightwards, over the
    /// 2.78 threshold.
    #[test]
    fn a_tj_under_a_mirroring_tm_reads_back_with_no_gaps() {
        let mirrored =
            readback("BT /F1 20 Tf -1 0 0 1 200 0 Tm 90 100 Td [(b) 1000 (a) 1000 (b)] TJ ET");
        assert_eq!(mirrored, "bab");
        // And without the mirror, the same string is the same word.
        let upright = readback("BT /F1 20 Tf 90 100 Td [(b) 1000 (a) 1000 (b)] TJ ET");
        assert_eq!(upright, "bab");
    }

    /// The sign is the advance's, not the page's: a gap that opens in text space is a word gap
    /// whichever way the mirror turns it. `-300` adds 6 to the pen, over 2.78.
    #[test]
    fn a_gap_opened_under_a_mirroring_tm_is_still_a_word_gap() {
        assert_eq!(
            readback("BT /F1 20 Tf -1 0 0 1 200 0 Tm 50 100 Td [(a) -300 (b)] TJ ET"),
            "a b"
        );
        assert_eq!(
            readback("BT /F1 20 Tf 50 100 Td [(a) -300 (b)] TJ ET"),
            "a b"
        );
        // A negative horizontal scaling mirrors the line as `Tm` does, and is undone with it.
        assert_eq!(
            readback("BT /F1 20 Tf -100 Tz 150 100 Td [(a) -300 (b) 1000 (a)] TJ ET"),
            "a ba"
        );
    }

    /// A `Tm` that scales: `1 Tf` under `20 0 0 20 Tm` is the same line as `20 Tf` under the
    /// identity, and its gaps are measured in the units its threshold is. `-100` is 0.1 of a text
    /// unit, under 0.139, so it is tracking; `-300` is 0.3, over it, so it is a word gap.
    #[test]
    fn a_scaling_tm_measures_its_gap_in_text_space() {
        assert_eq!(
            readback("BT /F1 1 Tf 20 0 0 20 50 100 Tm [(a) -100 (b) -300 (a)] TJ ET"),
            "ab a"
        );
        assert_eq!(
            readback("BT /F1 20 Tf 50 100 Td [(a) -100 (b) -300 (a)] TJ ET"),
            "ab a"
        );
    }

    /// The step undone: through the linear part and out of `Th`, and read as it stands where
    /// either collapses text space.
    #[test]
    fn a_step_is_taken_back_into_text_space() {
        let mirror = Transform::new(-1.0, 0.0, 0.0, 1.0, 200.0, 0.0);
        assert_eq!(
            Interpreter::text_space_step(mirror, 1.0, (8.0, 2.0)),
            (-8.0, 2.0)
        );
        let scaled = Transform::new(20.0, 0.0, 0.0, 20.0, 50.0, 100.0);
        assert_eq!(
            Interpreter::text_space_step(scaled, 0.5, (4.0, 10.0)),
            (0.4, 0.5)
        );
        let collapsed = Transform::new(0.0, 0.0, 0.0, 0.0, 50.0, 100.0);
        assert_eq!(
            Interpreter::text_space_step(collapsed, 1.0, (4.0, 10.0)),
            (4.0, 10.0)
        );
    }

    /// ISO 32000-2 §9.3.7: the rise is in unscaled text space units and moves the glyph's
    /// vertical coordinate whichever writing mode is in force.
    ///
    /// In writing mode 1 the glyph matrix also carries §9.2.4's position vector, which *is*
    /// scaled by the size; the rise is added to it unscaled, and the vertical-mode origin shift
    /// is the one term that differs between the two modes.
    #[test]
    fn the_rise_is_unscaled_in_both_writing_modes() {
        let close = |got: f32, want: f32| (got - want).abs() < 1e-5;
        for (size, rise) in [(10.0, 3.0), (40.0, 3.0)] {
            let horizontal = Interpreter::glyph_to_text(size, 0.5, rise, [0.0, 0.0]);
            assert!(
                close(horizontal.f, rise),
                "mode 0 at {size}: {horizontal:?}"
            );
            let vertical = Interpreter::glyph_to_text(size, 0.5, rise, [0.25, 0.88]);
            assert!(
                close(vertical.f, (-0.88_f32).mul_add(size, rise)),
                "mode 1 at {size}: the origin moves by v scaled, the rise by itself: {vertical:?}"
            );
            assert!(close(vertical.e, -0.25 * size * 0.5), "{vertical:?}");
            assert!(close(vertical.d, size) && close(vertical.a, size * 0.5));
        }
    }

    /// A font stating no space is given a quarter em for one, and the same half of it: a `TJ`
    /// adjustment of `-250` — a quarter em, the word gap a producer writes for such a subset —
    /// is a word gap, where a threshold of the whole quarter em read it as none.
    #[test]
    fn a_font_with_no_space_still_has_a_word_gap() {
        let boxes = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 500 700] \
                     /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 97 /LastChar 98 \
                     /Widths [500 500] /Encoding << /Differences [97 /a /b] >> \
                     /CharProcs << /a 6 0 R /b 6 0 R >> /Resources << >> >>\nendobj\n\
                     6 0 obj\n<< /Length 25 >>\nstream\n500 0 d0 0 0 450 700 re f\nendstream";
        assert_eq!(
            readback_in(boxes, "BT /F1 20 Tf 50 100 Td [(a) -250 (b) -50 (a)] TJ ET"),
            "a ba"
        );
    }

    /// `issue1453.pdf`'s title in miniature: a display face stating no space whose producer set
    /// its word gaps at `-169` and `-140` and kerned one pair at `-31`. At `20 Tf` the threshold
    /// is half a quarter em, 2.5 units; `-140` moves the pen 2.8 and is a word gap, `-31` moves it
    /// 0.62 and is not (ADR 1502).
    #[test]
    fn a_display_face_with_no_space_breaks_at_an_eighth_of_an_em() {
        let boxes = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 500 700] \
                     /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 97 /LastChar 98 \
                     /Widths [500 500] /Encoding << /Differences [97 /a /b] >> \
                     /CharProcs << /a 6 0 R /b 6 0 R >> /Resources << >> >>\nendobj\n\
                     6 0 obj\n<< /Length 25 >>\nstream\n500 0 d0 0 0 450 700 re f\nendstream";
        assert_eq!(
            readback_in(
                boxes,
                "BT /F1 20 Tf 50 100 Td [(a) -169 (b) -140 (a) -31 (b)] TJ ET"
            ),
            "a b ab"
        );
    }

    /// A font whose producer set its word gaps nearer its kerning than its own space: Helvetica,
    /// kerned at 0.01 em (0.036 of its space) and its words set 0.09 em apart (0.32 of it), over
    /// forty steps. Under the constant half a space every gap is kerning and the line reads as one
    /// word; the font's own steps put the empty interval between 0.036 and 0.32, and a threshold
    /// inside it reads each pair of strings as a word (ADR 1515).
    #[test]
    fn a_font_whose_word_gaps_sit_below_half_its_space_breaks_at_its_own_gap() {
        assert_eq!(readback(&words_set_apart(-90, 21)), ["abab"; 21].join(" "));
    }

    /// The same steps with every string a single code are a letter-spaced line rather than words,
    /// and the font's own gap does not decide: the constant reads it as one word (ADR 1515).
    #[test]
    fn letter_spaced_single_codes_keep_the_constant() {
        let mut array = String::new();
        for _ in 0..21 {
            array.push_str("(a) -10 (b) -90 ");
        }
        let content = format!("BT /F1 20 Tf 10 100 Td [{array}] TJ ET");
        assert_eq!(readback(&content), "ab".repeat(21));
    }

    /// A provisional space the constant takes back leaves every range over the readback where its
    /// characters are: 0.1 em in Helvetica is 0.36 of its space, so `[(ab) -100 (cd)]` reads "abcd",
    /// each code's span is its own character, and the `/MCID` sequence around it covers all four.
    #[test]
    fn a_space_taken_back_moves_the_ranges_over_the_text() {
        let read = interpretation_in(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "/P << /MCID 0 >> BDC BT /F1 20 Tf 10 100 Td [(ab) -100 (cd)] TJ ET EMC",
        );
        assert_eq!(read.text, "abcd");
        let spans: Vec<_> = read
            .text_layer
            .iter()
            .map(|placed| placed.span.clone())
            .collect();
        assert_eq!(spans, [0..1, 1..2, 2..3, 3..4]);
        assert_eq!(read.inferred_separators, 0);
        let marked: Vec<(usize, usize)> = read
            .marked
            .iter()
            .map(|span| (span.range.start, span.range.end))
            .collect();
        assert_eq!(marked, [(0, 4)]);
    }

    /// §14.9.4's replacement stands for every code it encloses: each of the four codes shown
    /// inside the sequence reads back as "xy", whatever space the cut readback held between them.
    #[test]
    fn a_code_inside_a_replacement_reads_back_as_all_of_it() {
        let read = interpretation_in(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "/Span << /ActualText (xy) >> BDC BT /F1 20 Tf 10 100 Td [(ab) -300 (cd)] TJ ET EMC",
        );
        assert_eq!(read.text, "xy");
        let spans: Vec<_> = read
            .text_layer
            .iter()
            .map(|placed| placed.span.clone())
            .collect();
        assert_eq!(spans, [0..2, 0..2, 0..2, 0..2]);
    }

    /// A gap of 0.15 em in Helvetica is 0.54 of its 278-thousandth space: nearer a space than no
    /// gap, so a word break; 0.12 em is 0.43 of one, and is not.
    #[test]
    fn a_gap_nearer_a_space_than_none_is_a_word_break() {
        assert_eq!(
            readback("BT /F1 20 Tf 50 100 Td [(a) -150 (b) -120 (a)] TJ ET"),
            "a ba"
        );
    }

    /// Helvetica, the font every fixture below that does not name its own is shown in.
    const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

    /// ISO 32000-2 §11.6.5.1: a soft mask's group gives "mask values" and nothing else, so the
    /// word a luminosity mask is made of shapes the fill under it and is not text of the page —
    /// neither in the readback nor in the layer a person selects from (ADR 7821).
    #[test]
    fn text_inside_a_soft_mask_group_is_not_read_back() {
        let group = stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
             /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Font << /F1 5 0 R >> >>",
            "1 g BT /F1 24 Tf 20 100 Td (MASK) Tj ET",
        );
        let read = interpretation_of(
            "<< /Font << /F1 5 0 R >> /ExtGState << /GS1 << /SMask << /Type /Mask \
             /S /Luminosity /G 6 0 R >> >> >> >>",
            &[HELVETICA.to_owned(), group],
            "q /GS1 gs 0 0 200 200 re f Q BT /F1 20 Tf 20 40 Td (page) Tj ET",
        );
        assert_eq!(read.text, "page");
        assert_eq!(
            read.text_layer.len(),
            4,
            "one quadrilateral per code of the page's"
        );
    }

    /// §9.3.3 names the single-byte code 32 the space "when using a simple font … or a composite
    /// font that defines code 32 as a single-byte code", and Identity-H defines none: its font
    /// states no space, so a gap is measured against the quarter em a font stating none is read
    /// with, not against CID 0's `/DW` of a whole em. `-333` is a third of an em, a word gap;
    /// `-100` is a tenth, under half the quarter em, and is not (ADR 7822).
    #[test]
    fn an_identity_h_font_measures_its_word_gaps_against_no_space() {
        let to_unicode = stream(
            "",
            "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def \
             /CMapName /Adobe-Identity-UCS def /CMapType 2 def \
             1 begincodespacerange <0000> <FFFF> endcodespacerange \
             6 beginbfchar <0001> <0077> <0002> <006F> <0003> <0072> <0004> <0064> \
             <0005> <0075> <0006> <0070> endbfchar \
             endcmap CMapName currentdict /CMap defineresource pop end end",
        );
        let objects = [
            "<< /Type /Font /Subtype /Type0 /BaseFont /Subset /Encoding /Identity-H \
             /DescendantFonts [6 0 R] /ToUnicode 7 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Subset \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor 8 0 R /DW 1000 /W [1 [500 500 500 500 500 500]] >>"
                .to_owned(),
            to_unicode,
            "<< /Type /FontDescriptor /FontName /Subset /Flags 4 /FontBBox [0 -200 1000 800] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
                .to_owned(),
        ];
        let read = interpretation_of(
            "<< /Font << /F1 5 0 R >> >>",
            &objects,
            "BT /F1 20 Tf 10 100 Td [<0001000200030004> -333 <00050006> -100 <0005>] TJ ET",
        );
        assert_eq!(read.text, "word upu");
    }

    /// Right-to-left words stored in reading order: each run is placed to the left of the one
    /// before it. `(cd)` is 12.672 wide at `12 Tf` and starts 30 left of `(ab)`, so 17.3 lies
    /// between its end and the start of `(ab)` — a word gap. Moved back 5 instead, it overlaps
    /// `(ab)`, which is text struck twice rather than two words, and nothing is written
    /// (ADR 7823).
    #[test]
    fn a_backward_step_clear_of_the_last_run_is_a_word_gap() {
        assert_eq!(
            readback("BT /F1 12 Tf 150 100 Td (ab) Tj -30 0 Td (cd) Tj ET"),
            "ab cd"
        );
        assert_eq!(
            readback("BT /F1 12 Tf 150 100 Td (ab) Tj -5 0 Td (ab) Tj ET"),
            "abab"
        );
    }

    /// A superscript set by moving the pen rather than by `Ts`, in a smaller size, stays on its
    /// line: the step across is compared with half the larger of the two sizes either side of
    /// it, so a rise of 4 under a 10-unit body and a 6-unit mark is no line, nor is the return
    /// (ADR 9482). A step of a whole line still is one.
    #[test]
    fn a_superscript_set_smaller_is_no_line_break() {
        let marked = readback(
            "BT /F1 10 Tf 1 0 0 1 20 100 Tm (Smith) Tj /F1 6 Tf 1 0 0 1 47 104 Tm (1) Tj \
             /F1 10 Tf 1 0 0 1 51 100 Tm ( and) Tj ET",
        );
        assert_eq!(marked, "Smith 1 and");
        let lines = readback(
            "BT /F1 10 Tf 1 0 0 1 20 100 Tm (Smith) Tj /F1 6 Tf 1 0 0 1 20 88 Tm (1) Tj ET",
        );
        assert_eq!(lines, "Smith\n1");
    }

    /// A small line close under a large title is a line: the pen goes back to where the title
    /// began, which no superscript does, so the step across is held to half the small line's own
    /// size and not to half the title's (ADR 9608).
    #[test]
    fn a_small_line_under_a_large_title_is_a_line_of_its_own() {
        assert_eq!(
            readback(
                "BT /F1 48 Tf 1 0 0 1 20 100 Tm (Title) Tj /F1 12 Tf 1 0 0 1 20 80 Tm (by) Tj ET",
            ),
            "Title\nby"
        );
    }

    /// A line read from right to left goes back at every run, so beside its letters a small raised run
    /// that ends where the last one began is a mark of that line: a footnote mark after a word, and the
    /// next word on the baseline again. A small run that goes back further, or stands under the last
    /// one, is a line of its own still, and so is one beside letters read from the left (ADR 10603).
    /// The font's `a` and `b` are the letters alef and bet.
    #[test]
    fn a_raised_mark_at_the_far_side_of_a_word_is_on_its_line() {
        let hebrew = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding \
                      << /Type /Encoding /Differences [97 /afii57664 /afii57665] >> >>";
        let read = |content: &str| {
            let resources = "<< /Font << /F1 5 0 R /F2 6 0 R >> >>";
            let fonts = [HELVETICA.to_owned(), hebrew.to_owned()];
            interpretation_of(resources, &fonts, content).text
        };
        let line = read(
            "BT /F2 12 Tf 1 0 0 1 200 100 Tm (abba) Tj /F1 7 Tf 1 0 0 1 195 104.5 Tm (1) Tj \
             /F2 12 Tf 1 0 0 1 160 100 Tm (ab) Tj ET",
        );
        assert!(line.contains('\u{5D0}') && !line.contains('\n'), "{line:?}");
        for (x, y) in [("120", "104.5"), ("200", "95.5"), ("195", "95.5")] {
            let page = read(&format!(
                "BT /F2 12 Tf 1 0 0 1 200 100 Tm (ab) Tj /F1 7 Tf 1 0 0 1 {x} {y} Tm (1) Tj ET"
            ));
            assert_eq!(page, "\u{5D0}\u{5D1}\n1", "at {x} {y}");
        }
        let from_the_left = read(
            "BT /F1 12 Tf 1 0 0 1 200 100 Tm (word) Tj /F1 7 Tf 1 0 0 1 195 104.5 Tm (1) Tj ET",
        );
        assert_eq!(from_the_left, "word\n1");
    }

    /// A small line close under a title may end where the title's last run began, and is a line of its
    /// own there too (ADRs 9608, 10603).
    #[test]
    fn a_small_line_that_ends_under_a_titles_start_is_a_line_of_its_own() {
        assert_eq!(
            readback(
                "BT /F1 20 Tf 1 0 0 1 200 100 Tm (Title) Tj /F1 8 Tf 1 0 0 1 195 90.5 Tm (1) Tj ET",
            ),
            "Title\n1"
        );
    }
}
