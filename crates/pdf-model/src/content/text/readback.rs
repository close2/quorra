//! The page's readback: what each code reads back as, the glyph boxes, and where word gaps fall
//! (ADR 1502, 1515).

use pdf_font::Code;
use pdf_render::{Point, Transform};

use super::word_gaps::{
    HYPHENS, LEAST_WORD_GAP_SHARE, NOMINAL_SPACE_EM, Provisional, Step, WORD_GAP_SHARE, WordGaps,
};
use crate::content::Interpreter;
use crate::content::font::Font;
use crate::content::report::{Placed, Presence};

/// How much of a line's end [`ends_right_to_left`] reads: the last word or two.
const LETTERS_READ: usize = 32;

/// Whether the line `text` ends with is one of right-to-left letters where it ends: whether its last
/// characters hold one, of the blocks whose letters the Unicode Character Database gives the
/// bidirectional class `R` or `AL`.
fn ends_right_to_left(text: &str) -> bool {
    text.chars()
        .rev()
        .take_while(|&character| character != '\n')
        .take(LETTERS_READ)
        .any(|character| {
            character.is_alphabetic()
                && matches!(
                    character,
                    '\u{0590}'..='\u{08FF}'
                        | '\u{FB1D}'..='\u{FDFF}'
                        | '\u{FE70}'..='\u{FEFF}'
                        | '\u{10800}'..='\u{10FFF}'
                        | '\u{1E800}'..='\u{1EFFF}'
                )
        })
}

/// What one code contributed to the page's readback.
///
/// Three states rather than a string, because the difference between the last two decides
/// whether a code that reached no outline is a mark the reader lost. A code that reads back as
/// a space is *meant* to have no outline; a code §9.10.2 could not name says nothing either
/// way, and taking the second for the first is a wrong answer that reports nothing.
///
/// **They are separate states because a test on the buffer cannot tell them apart** (ADR
/// 0311): `self.text[start..].chars().all(char::is_whitespace)` is satisfied vacuously by an
/// empty slice, so a font that named none of its codes would read as a page of spaces, and
/// inside §14.8.2.5.3's reversal the readback is collected per code and appended after the
/// string, so *every* code's slice is empty there. Asking the font what it said, rather than
/// asking the buffer what arrived, answers both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Readback {
    /// Text, at least one character of which is not whitespace.
    Characters,
    /// Text, all of it whitespace.
    Whitespace,
    /// Nothing at all: every one of §9.10.2's methods, its closing permission and §9.3.3's
    /// naming of code 32 declined, or the producer's own mapping is the empty string.
    Nothing,
}

impl Readback {
    /// Classifies what [`Font::text`] appended for one code.
    fn of(named: bool, text: &str) -> Self {
        if !named || text.is_empty() {
            Self::Nothing
        } else if text.chars().all(char::is_whitespace) {
            Self::Whitespace
        } else {
            Self::Characters
        }
    }

    /// Whether this readback says a mark was owed.
    ///
    /// Only characters do. A space is *meant* to have no outline, and a code §9.10.2 could not
    /// name says nothing about what the page owed — the clause's own words are "there is no way
    /// to determine what the character code represents", which is not evidence in either
    /// direction and must not be read as either.
    ///
    /// **It is a question about the reader and not about the picture** (ADR 0520).
    /// Whether the *program* answered a code is decided by the glyph the code reached, and
    /// needs no character: a route that ends at no glyph at all ended without an answer
    /// whatever §9.10.2 could or could not say about the code. So this decides which readback
    /// lost something and never whether a mark did.
    pub(super) fn names_a_mark(self) -> bool {
        self == Self::Characters
    }
}

/// Whose text a show string's codes are, which decides where each code's readback and
/// quadrilateral go.
///
/// **Decided once per string, and a measurement is why** (ADR 9591): nothing inside one string
/// changes it, and asking `glyph_depth` and the reversal of every code cost `show_text` fourteen
/// instructions a glyph more, 9.5 thousand on the first frame of `xfa_filled_imm1344e`. The page's
/// own text is asked about first and the rest is cold: seven instructions a glyph of those fourteen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextOf {
    /// The page's, in the order it is shown.
    Page,
    /// The page's, inside a `ReversedChars` sequence: §14.8.2.5.3 has the string's characters
    /// reversed before they are used, so [`Interpreter::append_reversed`] places them at its end.
    Reversed,
    /// Nobody's: a Type 3 glyph description shows it, and what it paints is the outer glyph
    /// (§9.6.4, ADR 3356, ADR 9322).
    Description,
}

/// A glyph's box, mapped by §9.4.4's text rendering matrix.
///
/// The corners in glyph space are (0, descent), (advance, descent), (advance, ascent) and
/// (0, ascent) — the advance along the baseline and the font's own reach above and below it —
/// and they go round the quadrilateral in that order so that a consumer can draw it as a
/// polygon without sorting.
pub(super) fn glyph_quad(advance: f32, extent: (f32, f32), transform: Transform) -> [f32; 8] {
    let (ascent, descent) = extent;
    let corner = |x: f32, y: f32| {
        let point = transform.apply(Point::new(x, y));
        (point.x, point.y)
    };
    let (a, b, c, d) = (
        corner(0.0, descent),
        corner(advance, descent),
        corner(advance, ascent),
        corner(0.0, ascent),
    );
    [a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1]
}

/// `Placed::baseline` of a glyph in a font that reaches `extent` from the baseline: glyph space's
/// height 0 as a share of the way from the descent to the ascent, which §9.4.4's matrix keeps.
///
/// A font that reaches no distance has a box of no height, and its foot is its baseline.
pub(super) fn baseline_share((ascent, descent): (f32, f32)) -> f32 {
    let height = ascent - descent;
    if height.abs() > f32::EPSILON {
        -descent / height
    } else {
        0.0
    }
}

impl Interpreter<'_> {
    /// Whose text the show string about to be drawn is.
    pub(super) fn text_of_a_show(&self) -> TextOf {
        if self.glyph_depth > 0 {
            TextOf::Description
        } else if self.reversed_chars > 0 {
            TextOf::Reversed
        } else {
            TextOf::Page
        }
    }

    /// §14.8.2.5.3's reversal: one show string's readback, appended backwards.
    ///
    /// Nothing about the *drawing* changed — the glyphs were placed where their positions put
    /// them, and what the clause reverses is what a reader extracts or hears — so each piece
    /// keeps the quadrilateral of the glyph that produced it and only their order changes.
    ///
    /// One show string lies wholly inside or wholly outside a hidden section, since no
    /// marked-content operator can open or close inside it, so the presence asked here is every
    /// piece's.
    ///
    /// Inlined on request for [`Self::place_in_text_layer`]'s measured reason (ADR 9246).
    #[expect(
        clippy::inline_always,
        reason = "measured: out of line, the launch rows' first frames cost up to 1.2% more"
    )]
    #[inline(always)]
    pub(super) fn append_reversed(
        &mut self,
        pieces: &[String],
        quads: Vec<[f32; 8]>,
        (vertical, baseline, unpainted): (bool, f32, bool),
    ) {
        let presence = Presence::of(self.is_hidden());
        for (piece, quad) in pieces.iter().zip(quads).rev() {
            let start = self.text.len();
            self.text.push_str(piece);
            self.text_layer.push(Placed {
                span: start..self.text.len(),
                quad,
                presence,
                vertical,
                baseline,
                unpainted,
            });
        }
    }

    /// Appends one code's text to the readback, or to the string being reversed.
    ///
    /// The two destinations are §14.8.2.5.3's whole difference, and the reversal is per *code*
    /// rather than per `char` because what the clause reverses are the characters "as found in
    /// the show string operator" — one code may map to several, and a ligature's `/ToUnicode`
    /// saying `fi` would come back as `if` from a reversal that worked on characters.
    ///
    /// Returns what the code contributed, or `None` where it contributed nothing *because it is
    /// not the page's text* — a code inside a Type 3 glyph description, [`TextOf::Description`]. That is a
    /// different thing from [`Readback::Nothing`], which is a code the page showed and §9.10.2
    /// could not name, and the caller counts only the second.
    ///
    /// Inlined on request for [`Self::place_in_text_layer`]'s measured reason (ADR 9246).
    #[expect(
        clippy::inline_always,
        reason = "measured: out of line, the launch rows' first frames cost up to 1.2% more"
    )]
    #[inline(always)]
    pub(super) fn read_back(
        &mut self,
        font: &Font,
        code: Code,
        text_of: TextOf,
        pieces: &mut Vec<String>,
    ) -> Option<Readback> {
        if text_of != TextOf::Page {
            return Self::read_back_off_the_page(font, code, text_of, pieces);
        }
        let start = self.text.len();
        let named = font.text(code, &mut self.text);
        // not a repair: a slice of the text this reader accumulated, not a value the file
        // states.
        Some(Readback::of(
            named,
            self.text.get(start..).unwrap_or_default(),
        ))
    }

    /// The half of [`Self::read_back`] whose text the page's readback does not take now: a
    /// reversed string's piece, kept for the string's end, and a glyph description's nothing.
    ///
    /// Cold for [`TextOf`]'s measured reason: the page's own codes are asked about first.
    #[cold]
    fn read_back_off_the_page(
        font: &Font,
        code: Code,
        text_of: TextOf,
        pieces: &mut Vec<String>,
    ) -> Option<Readback> {
        // **Not from inside a Type 3 glyph description.** §9.6.4 makes a glyph description a
        // way of *painting* one glyph — "a glyph in a Type 3 font shall be defined by a
        // content stream that contains the operators that paint the glyph" — so the text
        // operators inside it are the glyph's implementation and not text of the page. What
        // the page showed is the code that invoked it, and §9.10.2 is what says what *that*
        // means.
        //
        // `pr4922.pdf` is the case, and it is why this is here: its Type 3 glyphs are drawn
        // by showing a character of another font, so without this the page reads back
        // "pp2200--4400::" — every character twice, once from the outer code and once from
        // the description that draws it.
        if text_of == TextOf::Description {
            return None;
        }
        let mut piece = String::new();
        let named = font.text(code, &mut piece);
        let read = Readback::of(named, &piece);
        pieces.push(piece);
        Some(read)
    }

    /// The space a gap is measured against before it means a word break rather than kerning.
    ///
    /// The font's own space, because that is what a word break is made of.
    /// A fixed fraction of the font size cannot work: a title set with loose tracking moves
    /// each glyph further than a body-text space, and judging it by size alone spells
    /// "Clarification" as "Clar if ic at ion".
    ///
    /// Taken from the magnitude of the size because §9.3.1's NOTE says "Negative text font
    /// size is permitted", and a negative threshold is below every gap there is — which would
    /// have put a space between every pair of glyphs in the extracted text.
    ///
    /// **Both numbers are choices** (ADRs 1502, 1515): §9.3 and §9.4.4 state no quantity that
    /// separates words, and §14.8.2.6.2 calls any such reading a heuristic. [`NOMINAL_SPACE_EM`] is
    /// the space a font stating none is read with, and the share of it a gap has to exceed is the
    /// font's own, decided by [`Self::settle_word_gaps`].
    ///
    /// **The font's own space is its single-byte code 32, and only a font that has one states
    /// one** (ADR 7822). ISO 32000-2 §9.3.3 is the one clause that names a code the space, and it
    /// names it for exactly these fonts:
    ///
    /// > Word spacing shall be applied to every occurrence of the single-byte character code
    /// > 32 in a string when using a simple font (including Type 3) or a composite font that
    /// > defines code 32 as a single-byte code.
    ///
    /// So the byte 32 is decoded through the font's own code map, and a composite font whose
    /// codespace has no one-byte range — Identity-H, and every `CMap` like it — states no space
    /// and is read with [`NOMINAL_SPACE_EM`]. Asked of such a font as a one-byte code, the advance
    /// would be whatever CID the partial code fell to, usually CID 0's `/DW` of a whole em, and
    /// every word gap under half an em would have read as kerning.
    ///
    /// Inlined on request for [`Self::place_in_text_layer`]'s measured reason (ADR 9246).
    #[expect(
        clippy::inline_always,
        reason = "measured: out of line, the launch rows' first frames cost up to 1.2% more"
    )]
    #[inline(always)]
    pub(super) fn space(font: &Font, size: f32) -> f32 {
        // One decode of one byte per show operator: the font's code map is what knows whether
        // the byte is a whole code, and the show already decodes its own string the same way.
        // A byte that only begins a longer code comes back one byte long and outside every
        // codespace range (§9.7.6.3), which is not a code the font defines.
        let stated = font
            .decode(&[32])
            .first()
            .copied()
            .filter(|code| code.in_codespace() && code.takes_word_spacing())
            .map_or(0.0, |code| font.advance(code));
        let space_em = if stated > 0.0 {
            stated
        } else {
            NOMINAL_SPACE_EM
        };
        space_em * size.abs()
    }

    /// Adds a space or a newline to the readback where the glyphs' positions imply one.
    ///
    /// A content stream has no notion of words or lines; it has positions. A glyph placed
    /// against the writing direction, or well off the line, began a new line, and one placed
    /// a noticeable gap along it began a new word. These are the only two separators
    /// reconstructed, because anything more is layout analysis and belongs to a consumer of
    /// this text rather than to the drawing pass. `pdftotext` does do that analysis, which is
    /// why the comparison normalises whitespace away.
    ///
    /// The two axes swap in writing mode 1, where a column advances downward and a new column
    /// is a new line.
    ///
    /// **A heuristic the standard names as one.** §14.8.2.6.2 requires a *tagged* producer to
    /// state its word breaks — "any white-space characters that would be present to separate
    /// words in a pure text representation shall be present in the tagged PDF representation
    /// of the text" — and says what that spares a reader: "the PDF processor can determine
    /// word breaks without having to rely on heuristics based on information such as glyph
    /// positioning on the page, font changes, or glyph sizes". An untagged page leaves exactly
    /// that reliance, so what is below is a **choice** rather than a clause obeyed, and the
    /// standard's own sentence is what says which kind of thing it is.
    ///
    /// **It is called once per show operation and not once per code**, because §9.4.4 leaves
    /// nothing inside one show string to read: see the comment at the call site for the
    /// decomposition, and `Font::text` for the one gap a show string *can* state.
    ///
    /// **The gap is read in text space, where the advance is stated** (ADR 1490). ISO 32000-2
    /// §9.4.4:
    ///
    /// > Both the glyph's shape and its displacement (horizontal or vertical) shall be
    /// > interpreted in text space.
    ///
    /// so the distance a show string moved from where the last glyph left the pen is compared
    /// with `space` — a displacement — in the space that displacement is in:
    /// [`Self::text_space_step`] takes it back through the text matrix's linear part and out of
    /// `Th`, and the direction a glyph advances there is the sign of `Tfs`. Read along user-space
    /// x instead, a mirroring `Tm` turns every `TJ` adjustment that closes a gap into one that
    /// opens it, and a `Tm` that scales measures a gap in different units from the threshold.
    ///
    /// **A gap along the line is decided when the page is finished** (ADR 1515). Its threshold is
    /// a share of `space` that the font's own steps on the page choose, so here every gap wider
    /// than [`LEAST_WORD_GAP_SHARE`] of a space — the least that share can be — leaves a
    /// provisional space, and every gap is recorded in [`Self::word_gaps`] for
    /// [`Self::settle_word_gaps`] to keep or take back.
    ///
    /// **The pen is followed through the current transform as well as the text matrix** (ADR
    /// 5558). `to_page` is §9.4.4's `Tm × CTM`, the map from text space to the page, and the
    /// cursor is where the last glyph left the pen on the page; the step is taken there and
    /// brought back to text space through `to_page`'s linear part. Where the CTM is the one the
    /// last show ran under that is the step `Tm` alone states, and where a `cm`, a form
    /// `XObject`'s `/Matrix` or an annotation's placement changed it the step is still between two
    /// points of one space — two runs that each start their own `BT` at `Tm`'s identity, side by
    /// side on the page, are side by side here too.
    ///
    /// **A step backward along the line is a word gap where the two runs do not touch** (ADR
    /// 7823). Right-to-left text stored in reading order places each word to the left of the
    /// one before it, and a line drawn out of order steps back to its start; the pen then lands
    /// behind where the last run *began*, and what lies between the two is the distance from the
    /// end of this run to the start of that one — measured along the line, in the same text
    /// space as a forward step, from where [`WordGaps::run_start`] says the last run began and
    /// how far [`ShowRun::advance`] says this one reaches. Where the two overlap — a run
    /// overprinted on itself, or a glyph struck twice to look bold — nothing is written. The
    /// standard states no word break for either case (§14.8.2.6.2 calls any such reading a
    /// heuristic), so this is a choice, and the forward rule's threshold decides it.
    /// Vertical writing keeps the forward rule alone: no script in it runs backward. A run of no
    /// width, a mark on its neighbour, states no gap; and inside a `/ReversedChars` sequence a
    /// break is stated by the producer (§14.8.2.5.3's example writes it into the strings), so
    /// none is inferred.
    ///
    /// Inlined on request for [`Self::place_in_text_layer`]'s measured reason (ADR 9246).
    #[expect(
        clippy::inline_always,
        reason = "measured: out of line, the launch rows' first frames cost up to 1.2% more"
    )]
    #[inline(always)]
    pub(super) fn separate_text(
        &mut self,
        font: &Font,
        to_page: Transform,
        size: f32,
        scale: f32,
        space: f32,
        run: &ShowRun<'_>,
    ) {
        // Not from inside a Type 3 glyph description, for `read_back`'s reason: its text is the
        // glyph's implementation, and a gap from the page's last glyph to a position inside the
        // glyph's own text space is no gap of the page's (ADR 3356).
        if self.glyph_depth > 0 {
            return;
        }
        let vertical = font.is_vertical();
        // Taken whatever this step turns out to be: the replacement that asked for it ended a
        // line only if the very next show operation starts another.
        let joins_line = std::mem::take(&mut self.word_gaps.joins_next_line);
        // The text-space origin under the map is simply its translation.
        let here = (to_page.e, to_page.f);
        let previous_start = self.word_gaps.run_start.replace(here);
        // How far one unit of text space across the line reaches on the page: the size is
        // carried on the page so that two shows under different text matrices compare it.
        let across_unit = if vertical {
            to_page.a.hypot(to_page.b)
        } else {
            to_page.c.hypot(to_page.d)
        };
        let previous_height = self.word_gaps.run_height.replace(size.abs() * across_unit);
        let Some((last_x, last_y)) = self.text_cursor else {
            return;
        };
        let (x, y) = Self::text_space_step(to_page, scale, (here.0 - last_x, here.1 - last_y));
        // §9.4.4's `tx` and `ty` both carry `Tfs` as a factor, so a negative size — which §9.3.1's
        // NOTE permits — advances the other way, and "along" is measured in that direction. In
        // vertical writing §9.7.4.3's `w1` is negative for a column running down the page, which
        // is the direction the reading already takes as forward.
        let forward = if size < 0.0 { -1.0 } else { 1.0 };
        let (along, across) = if vertical {
            (-y * forward, x)
        } else {
            (x * forward, y)
        };
        // **Half the larger of the two sizes either side of the step** (ADR 9482): a superscript
        // or a footnote mark set smaller and raised by moving the pen, not by `Ts`, rises by more
        // than half its own size and less than half its line's, and the return to the body does
        // the same. The larger size is the line's, and a step under half of it stays on it —
        // where the pen goes on along the line. A step that also goes back, to where the last run
        // began or before it, is a line of its own, however large the one above it: it is held to
        // half its own size (ADR 9608). Unless it is raised and ends where the last run began, on a
        // line with right-to-left letters in it: that is where such a line's footnote mark stands,
        // while a small line close under a title may end there too (ADR 10603).
        let height = previous_height
            .filter(|_| across_unit > 0.0)
            .map_or(size.abs(), |previous| {
                (previous / across_unit).max(size.abs())
            });
        let goes_back = || {
            previous_start.is_some_and(|start| {
                let (back_x, back_y) =
                    Self::text_space_step(to_page, scale, (start.0 - here.0, start.1 - here.1));
                if vertical {
                    return -back_y * forward >= 0.0;
                }
                let back = back_x * forward;
                let gap = back - run.advance(font, size);
                let beside = back > 0.0 && gap >= size.abs() * -0.1 && gap <= height * 0.5;
                back >= 0.0 && !(beside && across * forward > 0.0 && ends_right_to_left(&self.text))
            })
        };
        let step = across.abs();
        if step > height * 0.5 || (step > size.abs() * 0.5 && goes_back()) {
            if joins_line {
                return;
            }
            self.word_gaps.last_separator = Some(self.text.len());
            self.text.push('\n');
            self.inferred_separators = self.inferred_separators.saturating_add(1);
        } else if along > 0.0 {
            self.measured_gap(font, along, space, run.codes.len());
        } else if !vertical
            && self.reversed_chars == 0
            && let Some(start) = previous_start
        {
            let (back_x, _) =
                Self::text_space_step(to_page, scale, (start.0 - here.0, start.1 - here.1));
            let reach = run.advance(font, size);
            // A run that reaches nowhere — a combining mark of no width — has no end to measure
            // from: it sits on its neighbour and states no gap.
            let gap = back_x.mul_add(forward, -reach);
            if reach > 0.0 && gap > 0.0 {
                self.measured_gap(font, gap, space, run.codes.len());
            }
        }
    }

    /// Records a gap of `along` before a run of `codes` codes, with a provisional space where it
    /// passes the least share of `space` any threshold can be.
    fn measured_gap(&mut self, font: &Font, along: f32, space: f32, codes: usize) {
        let provisional = if along > space * LEAST_WORD_GAP_SHARE {
            let at = self.text.len();
            self.word_gaps.last_separator = Some(at);
            self.text.push(' ');
            self.inferred_separators = self.inferred_separators.saturating_add(1);
            Provisional::At(at)
        } else {
            Provisional::None
        };
        let font = self.word_gaps.font_index(font);
        self.word_gaps.steps.push(Step {
            font,
            along,
            space,
            run: codes,
            provisional,
        });
    }

    /// Cuts the readback to `len` bytes, and forgets the provisional spaces cut with it.
    ///
    /// The one way the readback is shortened, so that no provisional space of [`WordGaps`] can
    /// name a byte that something else has since been written to.
    pub(in crate::content) fn truncate_readback(&mut self, len: usize) {
        self.text.truncate(len);
        self.word_gaps.discard_from(len);
    }

    /// Cuts away what a section with §14.9.4's `/ActualText` read back, before its replacement is
    /// written.
    ///
    /// > The ActualText value shall be used as a replacement, not a description, for the content,
    /// > providing text that is equivalent to what a person would see when viewing the content.
    ///
    /// What is replaced is **the content**, and two things this reader writes beside the content are
    /// not part of it (ADR 1948):
    ///
    /// - **The separator inferred before the section's first glyph stays.** It stands for the gap
    ///   between what came before and the section — [`Self::separate_text`] writes it when that
    ///   glyph is shown, so it lands inside the section's range — and cutting it with the glyphs
    ///   ran `the` into a replaced `first` and a page's last line into its replaced folio. Where
    ///   the section follows another replacement, §14.9.4's "treated as if no word break is present
    ///   between them" still removes it, because that rule is applied to the readback as it stands
    ///   after this cut.
    /// - **A replacement that takes away the hyphen its content ended on joins its line to the
    ///   next.** The clause's own EXAMPLE is that case — `(Dru) Tj /Span <</ActualText (c)>> BDC
    ///   (k-) Tj EMC (ker) '` shows "the correct character content in a case where hyphenation
    ///   changes the spelling of a word", and the word is "Drucker". The line break before `ker` is
    ///   this reader's inference from position, and the producer's replacement of the line-end
    ///   hyphen is the statement that the word goes on; so the next line break inferred is
    ///   withheld. A replacement that keeps a hyphen keeps the break, as a hard hyphen at a line's
    ///   end does everywhere else in the readback.
    fn cut_replaced(&mut self, starts_at: usize, replacement: &str) {
        // not a repair: a slice of the text this reader accumulated, not a value the file states.
        let cut = self.text.get(starts_at..).unwrap_or_default();
        let separator =
            self.word_gaps.last_separator == Some(starts_at) && cut.starts_with([' ', '\n']);
        let hyphen = |text: &str| text.trim_end().ends_with(HYPHENS);
        self.word_gaps.joins_next_line = hyphen(cut) && !hyphen(replacement);
        self.truncate_readback(starts_at.saturating_add(usize::from(separator)));
    }

    /// Where every record that lies over the readback stands.
    pub(in crate::content) fn records_mark(&self) -> RecordsMark {
        RecordsMark {
            text_layer: self.text_layer.len(),
            described: self.described.len(),
            artifacts: self.artifacts.len(),
            marked: self.marked.len(),
            associated: self.associated.len(),
            object_items: self.object_items.len(),
            replaced_elements: self.replaced_elements.len(),
            described_elements: self.described_elements.len(),
        }
    }

    /// Takes back the substitutions made inside a section whose own replacement now stands for
    /// them: an element's second content item, outside the section, then carries what its first
    /// one no longer does.
    pub(in crate::content) fn forget_replaced_elements(&mut self, since: RecordsMark) {
        self.replaced_elements.truncate(since.replaced_elements);
        self.described_elements.truncate(since.described_elements);
    }

    /// Writes §14.9.4's replacement in place of what a section read back, restates every record
    /// made since the section opened, and answers where the replacement begins.
    ///
    /// The one place a replacement is written, so that no record can be left over bytes that now
    /// say something else (ADR 9713).
    pub(in crate::content) fn replace_content(&mut self, replacement: &Replacement<'_>) -> usize {
        self.cut_replaced(replacement.starts_at, replacement.text);
        if let Some(end) = replacement.follows
            && self.text.get(end..).is_some_and(|between| {
                !between.is_empty() && between.chars().all(char::is_whitespace)
            })
        {
            self.truncate_readback(end);
            if end < replacement.starts_at {
                self.clamp_ranges(end);
            }
        }
        let from = self.text.len();
        self.text.push_str(replacement.text);
        self.restate_replaced(replacement, from..self.text.len());
        from
    }

    /// Restates what was recorded inside a section over `range`, the replacement written for it.
    ///
    /// ISO 32000-2 §14.9.4 makes `/ActualText` "a replacement, not a description, for the
    /// content", so what the records were over is gone, and each kind keeps what is still true of
    /// it:
    ///
    /// - **A glyph reads back as the whole replacement** and nothing narrower: any other span would
    ///   make what a selection or a caret finds there depend on how many characters the cut text
    ///   happened to hold (ADR 1515). An associated file stays with its graphics objects, and so
    ///   with the same bytes.
    /// - **A description goes.** The language, the alternate description or the expansion of a part
    ///   of the content says nothing of the text that replaces the content, which states its own.
    ///   That its element was described is forgotten with it ([`Self::forget_replaced_elements`]).
    /// - **An artifact covers nothing**: the text is the section's, and §14.8.2.2's artifact was the
    ///   marks inside it.
    /// - **The first content item that read back anything carries the replacement and the others
    ///   nothing**, as ADR 2976 has it where one element's replacement covers several items — unless
    ///   the section is a content item itself or lies in one, whose text it then is. A form's
    ///   section lies in the item the page drew the form in, which encloses what the form shows.
    fn restate_replaced(&mut self, replacement: &Replacement<'_>, range: std::ops::Range<usize>) {
        let since = replacement.records;
        let nothing = range.start..range.start;
        let has_item = self.marking.iter().any(|open| open.item);
        for placed in self.text_layer.iter_mut().skip(since.text_layer) {
            #[cfg(test)]
            super::super::marked::tests::look_at(1);
            placed.span = range.clone();
        }
        if let Some(ledger) = self.ledger {
            ledger.borrow_mut().stated_from(since.text_layer);
        }
        for (associated, _) in self.associated.iter_mut().skip(since.associated) {
            *associated = range.clone();
        }
        self.described.truncate(since.described);
        for artifact in self.artifacts.iter_mut().skip(since.artifacts) {
            #[cfg(test)]
            super::super::marked::tests::look_at(1);
            artifact.range = nothing.clone();
        }
        let marked = self.marked.iter_mut().skip(since.marked);
        let objects = self.object_items.iter_mut().skip(since.object_items);
        let mut items: Vec<&mut std::ops::Range<usize>> = marked
            .map(|marked| &mut marked.range)
            .chain(objects.map(|object| &mut object.range))
            .collect();
        // not a repair: which of this reader's own records carries the replacement; where none of
        // them read anything back, the first does.
        let carrier = items
            .iter()
            .position(|item| item.start < item.end)
            .unwrap_or(0);
        for (at, item) in items.iter_mut().enumerate() {
            **item = if at == carrier && !has_item {
                range.clone()
            } else {
                nothing.clone()
            };
        }
    }

    /// Ends at `end` every range recorded over a readback just cut to it.
    ///
    /// Only what was recorded since the last replacement ended can reach past `end`, and that is
    /// each list's tail, so the ranges before it are not looked at: a page may cut its readback
    /// once for every section (ADR 9841).
    fn clamp_ranges(&mut self, end: usize) {
        fn cut<'r>(ranges: impl Iterator<Item = &'r mut std::ops::Range<usize>>, end: usize) {
            for range in ranges.take_while(|range| range.end > end) {
                #[cfg(test)]
                super::super::marked::tests::look_at(1);
                *range = range.start.min(end)..end;
            }
        }
        cut(self.text_layer.iter_mut().rev().map(|p| &mut p.span), end);
        cut(self.described.iter_mut().rev().map(|d| &mut d.range), end);
        cut(self.artifacts.iter_mut().rev().map(|a| &mut a.range), end);
        cut(self.marked.iter_mut().rev().map(|m| &mut m.range), end);
        cut(self.associated.iter_mut().rev().map(|(r, _)| r), end);
        cut(
            self.object_items.iter_mut().rev().map(|o| &mut o.range),
            end,
        );
    }

    /// Applies `restate` to every range this page has recorded over the readback.
    fn each_range(&mut self, restate: impl Fn(&mut std::ops::Range<usize>)) {
        for placed in &mut self.text_layer {
            restate(&mut placed.span);
        }
        for described in &mut self.described {
            restate(&mut described.range);
        }
        for artifact in &mut self.artifacts {
            restate(&mut artifact.range);
        }
        for marked in &mut self.marked {
            restate(&mut marked.range);
        }
        for (range, _) in &mut self.associated {
            restate(range);
        }
        for object in &mut self.object_items {
            restate(&mut object.range);
        }
        if let Some(ledger) = self.ledger {
            ledger.borrow_mut().each_range(restate);
        }
    }

    /// Keeps or takes back each provisional space by its font's own threshold (ADR 1515).
    ///
    /// Run once, when the page's content and its annotations have all been walked, so that each
    /// font's threshold is read off every step it showed. A space taken back is removed from the
    /// readback and every range over it — the text layer's spans, §14.9's and §14.8.2.2's, the
    /// marked-content sequences, the associated files and the structural annotations — is moved to
    /// match; where every provisional space is kept, nothing is touched.
    pub(in crate::content) fn settle_word_gaps(&mut self) {
        let thresholds = self.word_gaps.thresholds();
        let mut removed: Vec<usize> = Vec::new();
        for step in &self.word_gaps.steps {
            // not a repair: this reader's own word-gap threshold, not a value the file states.
            let share = thresholds.get(step.font).copied().unwrap_or(WORD_GAP_SHARE);
            if step.along > step.space * share {
                continue;
            }
            match step.provisional {
                Provisional::None => {}
                Provisional::At(at) => {
                    removed.push(at);
                    self.inferred_separators = self.inferred_separators.saturating_sub(1);
                }
                Provisional::Discarded => {
                    self.inferred_separators = self.inferred_separators.saturating_sub(1);
                }
            }
        }
        self.word_gaps = WordGaps::default();
        if removed.is_empty() {
            return;
        }
        // The provisional spaces' bytes rise strictly through the walk — a cut forgets every one
        // after it — so a position moves back by the number of removed bytes before it.
        let mut kept = String::with_capacity(self.text.len().saturating_sub(removed.len()));
        let mut from = 0;
        for &at in &removed {
            // not a repair: a slice of the text this reader accumulated, not a value the file
            // states.
            kept.push_str(self.text.get(from..at).unwrap_or_default());
            from = at.saturating_add(1);
        }
        kept.push_str(self.text.get(from..).unwrap_or_default());
        self.text = kept;
        let moved =
            |position: usize| position.saturating_sub(removed.partition_point(|&at| at < position));
        self.each_range(|range| *range = moved(range.start)..moved(range.end));
    }

    /// Leaves the readback's cursor where a glyph of the page's left the pen, which is where
    /// [`Self::separate_text`] measures the next show's gap from: `to_page` is `Tm × CTM`, so
    /// the cursor is on the page rather than in a text space the next show may not share.
    ///
    /// Not from inside a Type 3 glyph description: §9.4.4 advances the page's `Tm` by the glyph's
    /// width alone, and a pen the description's own text object moved is in the glyph's space
    /// rather than the page's — read as the page's, it put a word break between two glyphs the
    /// page set side by side (ADR 3356).
    pub(super) fn move_text_cursor(&mut self, to_page: Transform) {
        if self.glyph_depth == 0 {
            self.text_cursor = Some((to_page.e, to_page.f));
        }
    }
}

/// Where every record that lies over the readback stood at one moment: how many of each there were.
#[derive(Debug, Clone, Copy)]
pub(in crate::content) struct RecordsMark {
    text_layer: usize,
    described: usize,
    artifacts: usize,
    marked: usize,
    associated: usize,
    object_items: usize,
    replaced_elements: usize,
    described_elements: usize,
}

/// One section's §14.9.4 replacement, for [`Interpreter::replace_content`].
pub(in crate::content) struct Replacement<'r> {
    /// The text the section states.
    pub(in crate::content) text: &'r str,
    /// Where in the readback the section began.
    pub(in crate::content) starts_at: usize,
    /// Where the page's records stood when it did.
    pub(in crate::content) records: RecordsMark,
    /// Where the last section's replacement ended, where only whitespace can have followed it.
    pub(in crate::content) follows: Option<usize>,
}

/// The codes one show operator draws, and the spacing §9.4.4 adds after each: what
/// [`Interpreter::separate_text`] needs to know how far the run reaches before it is drawn.
pub(super) struct ShowRun<'c> {
    /// The run's codes, as the font decoded them.
    pub(super) codes: &'c [Code],
    /// `Tc`, added after every glyph.
    pub(super) char_spacing: f32,
    /// `Tw`, added after a single-byte code 32 alone (§9.3.3).
    pub(super) word_spacing: f32,
}

impl ShowRun<'_> {
    /// How far the run moves the pen in writing mode 0, in text space with `Th` taken out and
    /// along the direction the line reads: §9.4.4's `tx = (w0 × Tfs + Tc + Tw) × Th` summed over
    /// the codes, without the `Th`, signed as [`Interpreter::separate_text`]'s `along` is.
    ///
    /// Asked only on a backward step, so the codes are walked a second time only there.
    fn advance(&self, font: &Font, size: f32) -> f32 {
        let forward = if size < 0.0 { -1.0 } else { 1.0 };
        let tx: f32 = self
            .codes
            .iter()
            .map(|&code| {
                let word = if code.takes_word_spacing() {
                    self.word_spacing
                } else {
                    0.0
                };
                font.advance(code).mul_add(size, self.char_spacing + word)
            })
            .sum();
        tx * forward
    }
}
