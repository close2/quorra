//! §9.4.3's showing operators: one string's codes placed, drawn and read back in a single pass.

use super::glyph_painting::{GlyphPainting, Parts};
use super::readback::{Readback, TextOf, baseline_share, glyph_quad};
use super::{Coverage, TextObject};
use pdf_font::{Code, LoadedFont};
use pdf_render::{ClipId, Transform};

use crate::content::clipped::leaves_nothing_of;
use crate::content::font::Font;
use crate::content::ledger::ShownFont;
use crate::content::overprint::FirstBullet;
use crate::content::report::{Placed, Presence, Unsupported};
use crate::content::{GraphicsState, Interpreter, TextState};

impl Interpreter<'_> {
    /// Adds one show string's worth of coverage to the tally of the font it was shown through.
    ///
    /// Per *string* rather than per glyph, which is not a style choice: a lookup per glyph costs
    /// **2%** of interpretation on the specification's own page, measured by
    /// `callgrind_interpret`. The font cannot change inside a show string — only `Tf` changes
    /// it — so the counts are accumulated in integers and applied once.
    fn tally_glyphs(&mut self, text: &TextState, counted: Coverage) {
        self.glyph_coverage
            .of(&text.font_origin, &text.font_name)
            .add(counted);
    }

    /// Files `bytes` under the font the text state's survey names, where a survey is being made
    /// (ADR 4685).
    fn survey_shown(&self, bytes: &[u8], state: &GraphicsState) {
        if let Some(surveyed) = &state.text.surveyed_font
            && let Some(ledger) = self.ledger
            && let Some((_, survey)) = ledger.borrow_mut().surveyed()
        {
            // §9.3.6: mode 3 neither fills, strokes nor clips, and is the one that renders
            // nothing.
            survey.shown(surveyed, bytes, state.text.render_mode != 3);
        }
    }

    /// Draws a string, advancing the text matrix.
    ///
    /// # The positioning arithmetic
    ///
    /// Each glyph is placed by the text rendering matrix, which is the font size and
    /// horizontal scaling, times the text matrix, times the current transform. The advance
    /// after each glyph is `(w0 * size + char_spacing + word_spacing) * horizontal_scale`,
    /// where `w0` is the glyph's width in em units and word spacing applies only to a
    /// single-byte code 32.
    ///
    /// Getting the order wrong produces text that is present but misplaced, which looks
    /// like a font bug and is really an arithmetic one.
    ///
    /// # The rendering mode
    ///
    /// §9.3.6 Table 104's eight modes are three independent operations — fill, stroke, add
    /// to the clipping path — rather than eight cases, and [`Self::painting_of_show`] reads them
    /// that way.
    /// The clause makes each behave as it would for a path: "Stroking, filling, and clipping
    /// shall have the same effects for a text object as they do for a path object … although
    /// they are specified in an entirely different way."
    ///
    /// The pass is one method per step of §9.4.4's algorithm, each taking the string's
    /// constants and tallies as one [`ShowString`] (ADR 2320): [`Self::read_code`] reads a
    /// code back, [`Self::place_in_text_layer`] builds the text rendering matrix and the text
    /// layer's quadrilateral, [`Self::draw_code`] paints the glyph or accounts for the mark
    /// that was not made, and [`Self::advance_past`] moves the text matrix. Before the pass is
    /// what one show-text operator decides once for all its codes: [`Self::font_to_show`],
    /// [`Self::painting_of_show`] and [`ShowString::begin`] (ADR 8645).
    pub(in crate::content) fn show_text(
        &mut self,
        bytes: &[u8],
        state: &GraphicsState,
        text: &mut TextObject,
    ) {
        self.survey_shown(bytes, state);
        let Some(font) = self.font_to_show(state) else {
            if !bytes.is_empty() {
                self.note_unread_text();
                self.show_draws_nothing(state);
            }
            return;
        };

        if font.is_metrics_only() {
            self.advance_through_a_refused_font(&font, bytes, state, text);
            return;
        }

        let (painting, first_bullet) = self.painting_of_show(state);
        // Inside §11.7.4.4's first-bullet group "the fill and stroke shall be performed with an
        // alpha value of 1.0", so the two constants are lifted off the parts and on to the group
        // `show_program_glyph` wraps them in. Once per show-text operator rather than once per
        // glyph, because it is a function of the graphics state and no glyph of one operator
        // changes that; only the *paint* is built from it, since §11.7.5.2's opacity conditions
        // are about the object as it composites and `state` is what says that.
        let lifted = (first_bullet == FirstBullet::Group).then(|| state.with_opaque_constants());
        // not a repair: a graphics state this reader derived, not a value the file states.
        let paints = lifted.as_ref().unwrap_or(state);
        let size = state.text.size;
        let scale = state.text.horizontal_scale;

        let space = Self::space(&font, size);
        let mut show = ShowString::begin(&font, state, paints, painting, self.text_of_a_show());

        // One separation decision per show string, taken before its first glyph, because
        // §9.4.4 leaves nothing inside one to infer from. The clause's combined displacement
        // is `tx = ((w0 − Tj/1000) × Tfs + Tc + Tw) × Th`, and between two codes of one
        // string the `Tj` term is absent: what separates them is the first glyph's own width
        // plus `Tc`, which applies to every pair alike and is tracking rather than a word
        // break, plus `Tw`, which §9.3.3 applies to the single-byte code 32 alone. So the only
        // word gap a show string can state is that code, and `Font::text` reads it as the
        // character §9.3.3 names rather than as a distance. The separation *between* show
        // operations still has a position to read, which is where `Tj`'s adjustment and every
        // `Td`, `T*` and `Tm` land.
        let codes = font.decode(bytes);
        let placed = self.text_layer.len();
        if !codes.is_empty() {
            let to_page = text.matrix.then(state.transform);
            let run = super::readback::ShowRun {
                codes: &codes,
                char_spacing: state.text.char_spacing,
                word_spacing: state.text.word_spacing,
            };
            self.separate_text(&font, to_page, size, scale, space, &run);
        }

        for &code in &codes {
            if self.glyph_spent_the_list(text) {
                break;
            }
            let advance_em = font.advance(code);
            // §9.7.4.3's second set of metrics, which decide where the glyph is drawn
            // relative to the current text position and where that position goes next.
            let program_metrics = match &font {
                Font::Program(program) => program.vertical_metrics(code),
                Font::Type3(_) => ([0.0, 0.0], [0.0, 0.0]),
            };

            let (start, read) = self.read_code(&mut show, code);
            let (transform, glyph_to_user) =
                self.place_in_text_layer(&mut show, text, advance_em, program_metrics.1, start);
            let at = CodeAt {
                code,
                start,
                read,
                transform,
                glyph_to_user,
            };
            self.draw_code(&mut show, text, &at);
            self.advance_past(&show, text, code, advance_em, program_metrics.0[1]);
        }

        if show.coverage.drawn > 0 || show.coverage.empty > 0 {
            self.tally_glyphs(&state.text, show.coverage);
        }
        // Cold: only a font that has drawn `.notdef` for a refused glyph is asked (ADR 4027).
        if let Font::Program(program) = &font
            && program.has_drawn_a_stand_in()
        {
            self.count_stand_ins(&state.text, program, &codes);
        }
        self.append_reversed(
            &show.pieces,
            show.reversed_quads,
            (show.vertical, show.baseline, state.text.paints_nothing()),
        );
        if self.ledger.is_some() {
            self.note_assumed_text(&font, &state.text, &codes, placed);
            self.note_clipped_text(state.clip, placed);
        }
    }

    /// Records, where the caller keeps a ledger, which of the codes just placed from `placed` on
    /// were read as characters this reader chose and the file does not state (ADR 10001), and which
    /// read back as a placeholder where the file states a character elsewhere (ADR 10098).
    ///
    /// Asked once for a show string, after it, so that a page nobody writes down pays one test.
    #[cold]
    fn note_assumed_text(&self, font: &Font, text: &TextState, codes: &[Code], placed: usize) {
        let Some(ledger) = self.ledger else {
            return;
        };
        let entries = placed..self.text_layer.len();
        // §14.8.2.5.3's reversed string is placed last code first.
        let reversed = self.text_of_a_show() == TextOf::Reversed;
        let (mut stated, mut read) = (String::new(), String::new());
        let mut assumed = Vec::new();
        let mut counted = Vec::new();
        for (nth, at) in entries.clone().enumerate() {
            let nth = if reversed {
                entries.len().saturating_sub(nth.saturating_add(1))
            } else {
                nth
            };
            let Some(&code) = codes.get(nth) else {
                continue;
            };
            stated.clear();
            let read_from_the_file = match font {
                Font::Program(program) => program.stated_text(code, &mut stated),
                Font::Type3(type3) => type3.stated_text(code.value(), &mut stated),
            };
            if !read_from_the_file {
                // §9.3.3 has word spacing apply to a one-byte code 32 of any simple font, so the file
                // treats it as a space whatever a glyph is named for it (ADR 10152).
                if !code.takes_word_spacing() {
                    assumed.push(at);
                    read.clear();
                    if match font {
                        Font::Program(program) => program.counted_text(code, &mut read),
                        Font::Type3(type3) => type3.counts_on_to(code.value()),
                    } {
                        counted.push(at);
                    }
                    continue;
                }
                stated.push(' ');
            }
            read.clear();
            font.text(code, &mut read);
            if stated != read {
                ledger.borrow_mut().stated(at, stated.clone());
            }
        }
        if !assumed.is_empty() {
            let shown_in = ShownFont {
                font: text.font_origin.object(),
                name: text.font_name.clone(),
            };
            let mut ledger = ledger.borrow_mut();
            ledger.assumed(assumed, shown_in);
            ledger.counted(counted);
        }
    }

    /// Records, where the caller keeps a ledger, which of the codes just placed from `placed` on
    /// have a box wholly outside `clip`, by its path and not by the rectangle around it (ADR 10061,
    /// ADR 10067).
    ///
    /// Of text in a tiling cell the clips the cell made are asked alone, as `Self::is_clipped_away` asks
    /// them: the cell is read at one site of its lattice, and what the painted area leaves of that one
    /// says nothing of the others (§8.7.3.1, ADR 11187).
    ///
    /// Asked once for a show string, after it, as [`Self::note_assumed_text`] is. Both are cold, and
    /// asked only where there is a ledger, because a page may show each of its glyphs by a string of
    /// its own: asking inside them cost ISO 32000-2's page 101, drawn for a window, 169 thousand
    /// instructions, a hundredth of its interpretation.
    #[cold]
    fn note_clipped_text(&mut self, clip: Option<ClipId>, placed: usize) {
        let (Some(ledger), Some(clip)) = (self.ledger, clip) else {
            return;
        };
        let is_a_cells = self.tiling_cells_running > 0;
        let around = self.cell_region.filter(|_| is_a_cells);
        let region = self.clip_extent(clip);
        for (at, one) in self.text_layer.iter().enumerate().skip(placed) {
            let within = region.is_some_and(|region| {
                let box_of = |along: usize| {
                    let sides = one.quad.iter().skip(along).step_by(2).copied();
                    (
                        sides.clone().fold(f32::INFINITY, f32::min),
                        sides.fold(f32::NEG_INFINITY, f32::max),
                    )
                };
                let ((left, right), (low, high)) = (box_of(0), box_of(1));
                left < region.max.x
                    && right > region.min.x
                    && low < region.max.y
                    && high > region.min.y
            });
            // The rectangle first, since it settles all but the text near an edge that is not one.
            if (!within && !is_a_cells)
                || ledger.borrow_mut().with_clip_steps(|steps| {
                    leaves_nothing_of(&self.list, (clip, around), &one.quad, steps)
                })
            {
                ledger.borrow_mut().clipped(at);
            }
        }
    }

    /// Records, where the caller keeps a ledger, a shown string whose codes were not read, unless
    /// section 8.11 hides it.
    #[cold]
    fn note_unread_text(&self) {
        if let Some(ledger) = self.ledger
            && !self.is_hidden()
        {
            ledger.borrow_mut().left_text_unread();
        }
    }

    /// The font a show draws in, with the sentence the page owes about it said, or `None` where
    /// the text state holds no font and the show draws nothing.
    ///
    /// ISO 32000-2 §9.3.1 Table 103: "There is no initial value for either font or size; they
    /// shall be specified explicitly by using Tf before any text is shown". A show before any
    /// `Tf`, or after one whose name reached nothing, has no font to draw in.
    fn font_to_show(&mut self, state: &GraphicsState) -> Option<Font> {
        let Some(font) = state.text.font.clone() else {
            // Text we cannot draw is counted so the page says it is incomplete — unless the
            // layer it belongs to is off, in which case not drawing it is correct. A font name
            // that reached no dictionary is said here, by the mark it cost (`doc/adr/2550`).
            if !self.is_hidden() {
                self.text_operations = self.text_operations.saturating_add(1);
                if let Some(detail) = state.text.owed_font_report.clone() {
                    self.note(Unsupported::Font { detail });
                }
            }
            return None;
        };
        // A font drawn where the entry reached no dictionary is the reader's substitute (ADR
        // 2612), and the page owes the same sentence as when it drew nothing, said by the same
        // show, so a guess is never mistaken for the producer's face.
        if let Some(detail) = &state.text.owed_font_report
            && !self.is_hidden()
        {
            self.note(Unsupported::Font {
                detail: detail.clone(),
            });
        }
        Some(font)
    }

    /// What a show's glyphs have done to them, by ISO 32000-2 §9.3.6 Table 104's rendering mode
    /// and §11.7.4's overprinting, and whether they are painted inside §11.7.4.4's first-bullet
    /// group.
    ///
    /// The group's graphics state is built by the caller: returned from here it was a move of a
    /// whole `GraphicsState` per show-text operator, 0.6% of interpretation by `callgrind` on
    /// ISO 32000-2's pages 101 to 110 (ADR 8645).
    fn painting_of_show(&mut self, state: &GraphicsState) -> (GlyphPainting, FirstBullet) {
        // The three operations of Table 104, and the two clauses that ask about the paint
        // behind them; see `GlyphPainting::read`. Mode 3 does none of the three and mode 7
        // only the last, which is what an OCR layer under a scanned image uses; either way
        // the text matrix still advances and the extracted text still accumulates, because
        // §9.3.6 requires it — "The e and f components of Tm shall be updated for each glyph
        // drawn when using text rendering mode 3 or 7 in exactly the same way as would be
        // done for other text rendering modes."
        // ISO 32000-2 §11.7.4.3's special overprinting blend mode, once per show-text operator
        // rather than once per glyph: it is a function of the graphics state, which no glyph of
        // one operator changes. `state.blend` on every page that does not overprint inside a
        // four-component blending colour space.
        let mut parts = Parts {
            fill: self.overprint_blend(state, false),
            stroke: self.overprint_blend(state, true),
            first_bullet: FirstBullet::No,
        };
        if matches!(state.text.render_mode, 2 | 6) && !self.is_hidden() {
            parts.first_bullet = Interpreter::combined_overprint(state, [parts.fill, parts.stroke]);
        }
        let painting = GlyphPainting::read(state.text.render_mode, self.is_hidden(), state, parts);
        // Once per show-text operator, for the parts its glyphs paint (ADR 1311).
        if painting.fills {
            self.note_colourants_without_a_plane(&state.fill_space, state.fill_pattern.as_ref());
        }
        if painting.strokes {
            self.note_colourants_without_a_plane(
                &state.stroke_space,
                state.stroke_pattern.as_ref(),
            );
        }
        (painting, parts.first_bullet)
    }

    /// Counts one glyph about to be shown, and every few dozen asks the list's bound and the
    /// person's stop, answering whether the show is to stop here. One operator can show any number
    /// of glyphs, so the bound is asked inside it as the loop asks it every few dozen operators
    /// (review 2491's Q01, ADR 5607), with the text clip under construction as bytes it holds —
    /// and asked sooner where that clip grows by whole outlines faster than glyphs pass (ADR 8784).
    ///
    /// A show after the bound was spent inside an earlier string of the same `TJ` draws nothing:
    /// no operator after the one that spent it is to run.
    fn glyph_spent_the_list(&mut self, text: &TextObject) -> bool {
        if self.list_budget.reached() {
            return true;
        }
        if !self.list_budget.glyph_due(text.clip.commands().len()) {
            return false;
        }
        let held = crate::content::list_budget::held_bytes(
            0,
            text.clip.commands().len(),
            text.composited.len(),
        );
        self.list_spent(held) || self.abandoned()
    }

    /// Counts into the page-wide tally of the font `text` selects the codes of one show string that
    /// drew `.notdef` in place of a glyph refused for a defect of the charstring evaluator (A1264, ADR 4027).
    ///
    /// Out of the glyph loop and behind [`LoadedFont::has_drawn_a_stand_in`], so that a font that
    /// never refused such a glyph costs the show string one load and its glyphs nothing.
    #[cold]
    fn count_stand_ins(&mut self, text: &TextState, program: &LoadedFont, codes: &[Code]) {
        for &code in codes {
            let Some(refused) = program.notdef_stand_in(code) else {
                continue;
            };
            let entry = self.glyph_coverage.of(&text.font_origin, &text.font_name);
            let stand_in = entry.stand_in.get_or_insert_with(|| {
                Box::new(super::StandIn {
                    codes: 0,
                    first: refused,
                })
            });
            stand_in.codes = stand_in.codes.saturating_add(1);
        }
    }

    /// Step one of a code: its §9.10.2 readback, and the count of a code the page showed that
    /// no clause could name. Returns where the readback began in the text and what it read.
    fn read_code(&mut self, show: &mut ShowString<'_>, code: Code) -> (usize, Option<Readback>) {
        let font = show.font;
        let state = show.state;

        let start = self.text.len();
        let read = self.read_back(font, code, show.text_of, &mut show.pieces);
        if read == Some(Readback::Nothing)
            && let Some(gap) = font.naming_gap(code)
        {
            // §9.10.2 exhausted on a code the page *showed*. Counted rather than reported,
            // for ADR 0152's reason one column over — a report would cost the oracle a
            // judged page (trap 11) for a shortfall in the readback and not in the picture
            // — but counted rather than nothing at all, because a refusal that says nothing
            // is indistinguishable from a page with no text on it.
            //
            // Counted *by cause*, because the total cannot say whether the clause has no
            // answer or this program did not take one it states; `UnnamedCodes` has the
            // argument. `PDFVIEWER_TRACE_UNNAMED_CODE=1` names each one on stderr, the same
            // idiom the missing-glyph trace below uses, and it is what shows the glyph name
            // behind an `UnlistedName` — the one variant where what the name *is* decides
            // whose gap it is.
            if std::env::var_os("PDFVIEWER_TRACE_UNNAMED_CODE").is_some() {
                eprintln!(
                    "UNNAMED font=/{} code={} gap={gap:?}",
                    state.text.font_name,
                    code.value()
                );
            }
            self.codes_without_a_character.count(&gap);
        }
        (start, read)
    }

    /// Step two: the text rendering matrix of a code and its quadrilateral in the text layer.
    ///
    /// Returns the glyph-to-device and the glyph-to-user transforms the painting step places
    /// the glyph by; `position` is §9.7.4.3's position vector `v`.
    ///
    /// **Inlined on request, and a measurement is why** (ADR 9246). `show_text` and the refused
    /// font's readback both call it, and the second caller made it an out-of-line call where
    /// `show_text` had been its only caller and the compiler folded it in. Out of line, it and the
    /// four helpers in `readback.rs` marked the same way cost the launch rows' first frames 33 to
    /// 40 thousand instructions more under callgrind, 1.2 % on `xfa_filled_imm1344e`.
    #[expect(
        clippy::inline_always,
        reason = "measured: out of line, the launch rows' first frames cost up to 1.2% more"
    )]
    #[inline(always)]
    fn place_in_text_layer(
        &mut self,
        show: &mut ShowString<'_>,
        text: &TextObject,
        advance_em: f32,
        position: [f32; 2],
        start: usize,
    ) -> (Transform, Transform) {
        let state = show.state;
        let (size, scale, extent) = (show.size, show.scale, show.extent);

        // Glyph space to text space: scale by the font size, apply horizontal scaling and
        // rise, then the text matrix and the current transform. §9.4.4 calls this the text
        // rendering matrix, and both kinds of glyph are placed by it — the difference is
        // only what is placed.
        //
        // Computed here rather than inside the branch below because the *text layer* wants
        // it for every code, including the ones rendering modes 3 and 7 draw nothing for:
        // an OCR layer under a scanned page is invisible text that a person still selects.
        let glyph_to_text = Self::glyph_to_text(size, scale, state.text.rise, position);
        let glyph_to_user = glyph_to_text.then(text.matrix);
        let transform = glyph_to_user.then(state.transform);
        let quad = glyph_quad(advance_em, extent, transform);
        if show.text_of == TextOf::Page {
            let span = start..self.text.len();
            let presence = Presence::of(self.is_hidden());
            self.text_layer.push(Placed {
                span,
                quad,
                presence,
                vertical: show.vertical,
                baseline: show.baseline,
                unpainted: state.text.paints_nothing(),
            });
        } else {
            show.keep_off_the_page(quad);
        }
        (transform, glyph_to_user)
    }

    /// Step three: paints the code's glyph under the rendering mode, or accounts for the mark
    /// that was not made.
    fn draw_code(&mut self, show: &mut ShowString<'_>, text: &mut TextObject, at: &CodeAt) {
        let (state, painting) = (show.state, show.painting);
        let GlyphPainting {
            fills,
            strokes,
            clipping,
            ..
        } = painting;
        let (code, transform) = (at.code, at.transform);
        if (fills || strokes || clipping) && show.size != 0.0 {
            let glyph_fill_clip = self.paint_clip(state, true);
            match show.font {
                Font::Program(program) => {
                    self.draw_program_code(show, text, program, at, glyph_fill_clip);
                }

                Font::Type3(type3) => {
                    // §9.3.6 on a Type 3 font: the glyph description is run for every
                    // mode but 3 and 7 — which is exactly `fills || strokes`, since the
                    // description does its own painting and the mode's choice between
                    // filling and stroking has nothing to apply to — and "If text
                    // rendering mode is set to a value of 4, 5, 6 or 7, nothing shall be
                    // added to the clipping path."
                    if fills || strokes {
                        self.glyphs = self.glyphs.saturating_add(1);
                        if self.view.purpose() == crate::optional_content::Purpose::Print {
                            let before = self.list.commands().len();
                            self.draw_type3_glyph(type3, code.value(), state, transform);
                            if !self.note_type3_mark(show, type3, at, before) {
                                self.unmarked_glyphs.type3 =
                                    self.unmarked_glyphs.type3.saturating_add(1);
                            }
                        } else {
                            self.draw_type3_glyph(type3, code.value(), state, transform);
                        }
                        if painting.knockout_can_show {
                            // A Type 3 glyph's ink is whatever its description painted,
                            // which is not knowable without running it again.
                            text.note_knockout(None);
                        }
                    } else {
                        // ADR 4341: mode 7 clips and paints nothing.
                        self.note_unpainted_code();
                    }
                }
            }
        } else {
            // ADR 4341: §9.3.6's mode 3, or a size of zero, placed a code and no ink. An `else`
            // the painting path never takes, so a page not being printed pays nothing for it.
            self.note_unpainted_code();
        }
    }

    /// ADR 4422 point 2: the glyph just filled or stroked, its font and its readback, for a print
    /// job to write as text, with the path its stroke stroked where §9.3.6's mode strokes it (ADR
    /// 5061: a glyph only stroked is text as much as one filled). Under `Purpose::Print` alone, so
    /// a page drawn for the screen pays one comparison a glyph for it.
    #[cold]
    fn note_glyph_mark(
        &mut self,
        show: &ShowString<'_>,
        program: &LoadedFont,
        at: &CodeAt,
        (outline, stroke): (
            &std::sync::Arc<pdf_render::Path>,
            Option<std::sync::Arc<pdf_render::Path>>,
        ),
    ) {
        let text = Self::readback_of(&self.text, show, at);
        self.glyph_marks.push(pdf_render::GlyphMark {
            outline: std::sync::Arc::clone(outline),
            transform: at.transform,
            font: std::ptr::from_ref(program) as usize as u64,
            code: at.code.value(),
            advance: show.font.advance(at.code),
            text,
            tiling: self.recorded_tiling.take().map(std::sync::Arc::new),
            filled: stroke.is_none() || show.painting.fills,
            stroke,
        });
    }

    /// The code's readback (§9.10.2) as a mark states it: what this reader appended for the code,
    /// empty where nothing names it.
    fn readback_of(text: &str, show: &ShowString<'_>, at: &CodeAt) -> String {
        match at.read {
            None => String::new(),
            // not a repair: the piece this reader pushed for the code a moment ago, not a value
            // the file states.
            Some(_) if show.text_of == TextOf::Reversed => {
                show.pieces.last().cloned().unwrap_or_default()
            }
            // not a repair: a slice of the text this reader accumulated, not a value the file
            // states.
            Some(_) => text.get(at.start..).unwrap_or_default().to_owned(),
        }
    }

    /// ADR 4570: a Type 3 glyph whose description painted exactly one fill, marked as a glyph of
    /// its font so that a print job can write it as text; `false` where it painted anything else.
    ///
    /// The one fill's outline is the description's path (§9.6.4) and its transform is the fill's
    /// own, so the mark names glyph space as the path's coordinates — Table 110's `FontMatrix`
    /// and any `cm` of the description lie in the transform, and the mark changes nothing the
    /// list draws. Whether that fill is one a font can hold (a solid colour, the nonzero rule, no
    /// soft mask) is the print job's question, asked of every mark alike.
    ///
    /// Only at the outermost description: a glyph shown inside another's is part of the outer
    /// glyph's marks, and a fill the side table already names — a glyph of an outline font that
    /// the description showed — is not named twice.
    #[cold]
    fn note_type3_mark(
        &mut self,
        show: &ShowString<'_>,
        font: &crate::type3::Type3Font,
        at: &CodeAt,
        before: usize,
    ) -> bool {
        if self.glyph_depth != 0 {
            return false;
        }
        // not a repair: the list only grows while a description runs, so `before` lies within
        // it, and an empty slice is a description that painted nothing, which marks nothing.
        let painted = self.list.commands().get(before..).unwrap_or_default();
        let [
            pdf_render::Command::Fill {
                path, transform, ..
            },
        ] = painted
        else {
            return false;
        };
        if self.glyph_marks.last().is_some_and(|mark| {
            std::sync::Arc::ptr_eq(&mark.outline, path) && mark.transform == *transform
        }) {
            return false;
        }
        let (outline, transform) = (std::sync::Arc::clone(path), *transform);
        // §9.6.5's width is a text-space displacement per unit of font size; the mark states it in
        // the path's units along their x axis, which is what a rebuilt font's `hmtx` holds.
        let per_text = (at.transform.a.hypot(at.transform.b)) / transform.a.hypot(transform.b);
        let advance = show.font.advance(at.code) * per_text;
        let text = Self::readback_of(&self.text, show, at);
        self.glyph_marks.push(pdf_render::GlyphMark {
            outline,
            transform,
            font: std::ptr::from_ref(font) as usize as u64,
            code: at.code.value(),
            advance: if advance.is_finite() { advance } else { 0.0 },
            text,
            tiling: None,
            stroke: None,
            filled: true,
        });
        true
    }

    /// ADR 4495: a glyph of an outline font neither filled nor stroked, which the side table does
    /// not carry, counted under `Purpose::Print` alone like [`Self::note_glyph_mark`]: mode 7's,
    /// which only clips.
    fn note_unmarked_glyph(&mut self, painting: GlyphPainting) {
        if painting.clipping {
            let unmarked = &mut self.unmarked_glyphs;
            unmarked.clip_only = unmarked.clip_only.saturating_add(1);
        }
    }

    /// Step three for a code of an outline font: its outline, or one of the four reasons it
    /// has none.
    fn draw_program_code(
        &mut self,
        show: &mut ShowString<'_>,
        text: &mut TextObject,
        program: &std::sync::Arc<LoadedFont>,
        at: &CodeAt,
        glyph_fill_clip: Option<ClipId>,
    ) {
        let (state, paints, painting) = (show.state, show.paints, show.painting);
        let (code, transform, glyph_to_user) = (at.code, at.transform, at.glyph_to_user);

        if let Some(outline) = self.outline_of(program, code) {
            let stroked = self.show_program_glyph(
                &outline,
                [transform, glyph_to_user],
                (state, paints, glyph_fill_clip),
                text,
                painting,
            );
            if self.view.purpose() == crate::optional_content::Purpose::Print {
                if painting.fills || stroked.is_some() {
                    self.note_glyph_mark(show, program, at, (&outline, stroked));
                } else {
                    self.note_unmarked_glyph(painting);
                }
            }
            let coverage = &mut show.coverage;
            coverage.drawn = coverage.drawn.saturating_add(1);
            // The mark may be `.notdef` standing in for a glyph the evaluator would draw wrong,
            // which the page says at its end like any refusal (ADR 4027).
            // A mark was made, and the question this asks is whether it is the
            // *shape* the producer chose. §9.7.5.1's NOTE: "the horizontal and
            // vertical variants of a CMap specify different CIDs for a given
            // character code", so a vertical CID names a form — and a
            // substituted face, reached by character alone (§9.7.4.2), draws
            // whatever it has unless it states that form. Counted where it does
            // not, and counted here rather than beside the two arms below
            // because this is the arm where something was drawn: the other two
            // are a mark missed and a mark the font meant not to make, and this
            // is a mark made in the wrong shape. A report would cost the oracle
            // a judged page for a statement about a face (ADRs 0152, 0763), so
            // this is a number and `Shortfall` is where it goes (ADR 0764).
            if let Some(character) = program.unsupplied_vertical_form(code) {
                self.codes_without_a_vertical_form =
                    self.codes_without_a_vertical_form.saturating_add(1);
                // The same idiom as the two traces below, and it prints the
                // character because that is what says which form was wanted.
                if std::env::var_os("PDFVIEWER_TRACE_VERTICAL_FORM").is_some() {
                    eprintln!(
                        "UPRIGHT font=/{} code={} char={character:?}",
                        state.text.font_name,
                        code.value()
                    );
                }
            }
        } else {
            self.account_for_no_outline(show, program, at);
        }
    }

    /// [`Self::draw_program_code`] for a code its program has no outline for: why, counted.
    fn account_for_no_outline(
        &mut self,
        show: &mut ShowString<'_>,
        program: &LoadedFont,
        at: &CodeAt,
    ) {
        let (code, read) = (at.code, at.read);
        let coverage = &mut show.coverage;
        // ADR 4341: no outline is no mark. Noted in the three arms where a mark was owed, and not
        // in the last, a space or a Type 3 description's inner code, which a printed field's check
        // sets aside anyway: a line of text pays nothing for its spaces.
        if program.uncovered_character(code).is_some() {
            self.note_unpainted_code();
            // §9.10.2 gave this code a character and the substitute face has
            // no glyph for it, so a mark the document states is not made.
            // Tallied rather than reported here: see `glyph_coverage`.
            coverage.empty = coverage.empty.saturating_add(1);
            coverage.uncovered = coverage.uncovered.saturating_add(1);
        } else if read.is_some_and(Readback::names_a_mark)
            && let Some(unreached) = program.unreached_in_substitute(code)
        {
            self.note_unpainted_code();
            // §9.10.2 names a mark this code owed, and the file states nothing a substitute
            // could be asked for it by, so the mark is lost on every machine: said per code,
            // whatever else the font drew, because the font's report says it was drawn from a
            // substitute and this code was not (ADR 2880). A code §9.10.2 names nothing owes no
            // mark anyone can name, and keeps the account below.
            coverage.empty = coverage.empty.saturating_add(1);
            coverage.unreached = coverage.unreached.saturating_add(1);
            if coverage.first_unreached.is_none() {
                coverage.first_unreached = Some(unreached);
            }
            // Still a route that ended without a glyph, as the page's statistic counts one.
            self.codes_without_a_glyph = self.codes_without_a_glyph.saturating_add(1);
        } else if read.is_some_and(|read| read != Readback::Whitespace) {
            self.note_unpainted_code();
            self.account_for_a_missing_mark(show, program, at);
        } else if program.glyph_lost_to_repair(code) {
            // The program describes this glyph and its repair could not supply it, which the
            // readback says nothing of, as in the arm below. Asked first, as in
            // `account_for_a_missing_mark`: the repair's reason is the narrower (ADR 10281).
            if read.is_some() {
                self.note_unpainted_code();
            }
            coverage.lose(program);
        } else if program.has_refused_an_outline()
            && let Some(refusal) = program.outline_refusal(code)
        {
            // The program holds a description of this glyph and nothing reads it, so a mark may be
            // missing whatever the file says the code stands for: a `ToUnicode` map that answers
            // every code with a space is a fault real files have, and a code inside a Type 3 glyph
            // description reads back as nothing at all (ADR 10223).
            if read.is_some() {
                self.note_unpainted_code();
            }
            coverage.refuse(refusal);
        } else {
            // Neither a mark made nor a mark missed, for one of two reasons,
            // which [`Readback`] tells apart (ADR 0311).
            //
            // A code that reads back as a **space** is *meant* to have no
            // outline, and the arm above says what that cost when it was
            // measured.
            //
            // `None` — a code inside a Type 3 glyph description — is here for a
            // second reason: what such a code is, and whether it drew, are
            // §9.6.4's questions about the glyph rather than this page's. The
            // test is the readback, not `self.text[start..]` all whitespace:
            // an empty slice satisfies that vacuously, so a code with no
            // readback at all would sit here too *and be blind inside
            // §14.8.2.5.3's reversal*, where a code's readback never lands in
            // that slice at all.
        }
    }

    /// Step three for a code whose program made no mark and which did not read back as a
    /// space: the program's own answer, counted by cause.
    fn account_for_a_missing_mark(
        &mut self,
        show: &mut ShowString<'_>,
        program: &LoadedFont,
        at: &CodeAt,
    ) {
        let state = show.state;
        let (code, start, read) = (at.code, at.start, at.read);
        let coverage = &mut show.coverage;

        // The program made no mark, and the code did not read back as a
        // **space** — which is the one readback that answers this by
        // itself, because a space is *meant* to have no outline. Measured
        // rather than assumed: counting one took the corpus's incomplete
        // documents from 79 to 109, and twenty-two of the thirty new
        // reports named a single code (trap 11 — print what a condition
        // matched before trusting it).
        //
        // Everything else divides on the *glyph* rather than on the
        // reading (ADR 0520). §9.6.5.4 and §9.7.4.2 state the routes
        // from a code to a glyph, and this asks which of two things
        // happened at the end of one. A code that reached a glyph the
        // program contains has been answered: what that glyph draws is the
        // program's own statement, and a glyph with no contours states a
        // mark of nothing — which is how every sfnt in existence stores a
        // space. A code that reached no glyph, or reached `.notdef`, was
        // not answered: §9.6.5.2 makes `.notdef` what is shown when "an
        // encoding maps to a character name that does not exist in the
        // Type 1 font program", and §9.7.6.3 makes CID 0 what is
        // substituted when "no glyph exists for that CID", so glyph 0 is
        // the program saying it has none.
        let blank = program
            .glyph_index(code)
            .is_some_and(|glyph| glyph != pdf_font::NOTDEF_GLYPH);
        // What the report at the end of the page says about *why* nothing
        // was drawn, asked here where the code and the program are both at
        // hand, and each asked once per font (ADR 1411).
        coverage.both_flags |= program.states_both_symbolic_flags();
        if coverage.outline_free.is_none() {
            coverage.outline_free = Some(program.holds_no_outline());
        }
        // Asked before the two arms below, because a glyph the program's
        // repair could not supply has an index and no contours *drawn* —
        // which the first arm would read as the program describing it
        // empty. It is the one empty outline here with a known reason, and
        // the page says it at the end (`Interpreter::glyph_coverage`);
        // a well-formed program never reaches this.
        if program.glyph_lost_to_repair(code) {
            coverage.lose(program);
        } else if let Some(refusal) = program.outline_refusal(code) {
            // Asked before the program's own empty answer for the same reason: the glyph has an
            // index and no contours drawn because the evaluator stopped, not because the program
            // describes it empty (ADR 2586). After the repair arm, whose reason is the narrower.
            coverage.refuse(refusal);
        } else if blank {
            // A glyph the program contains and describes as empty is the
            // program answering, so nothing was missed here. What a
            // *reader* lost is the readback's question, and §9.10.2's own
            // answer for a code it cannot name is "there is no way to
            // determine what the character code represents" — not evidence
            // in either direction. So this half stays gated on a named
            // character; the rest is in `codes_without_a_character`.
            if read.is_some_and(Readback::names_a_mark) {
                coverage.empty = coverage.empty.saturating_add(1);
                coverage.described_empty = coverage.described_empty.saturating_add(1);
                self.codes_reaching_a_blank_glyph =
                    self.codes_reaching_a_blank_glyph.saturating_add(1);
            }
        } else {
            // The route ended without an answer, which is a fact about the
            // *program* and needs no character to establish. Gating it on
            // the readback made `issue17333.pdf` — one `Tj`, one code, an
            // embedded subset, and §9.6.5.4's algorithm terminating with
            // nothing — draw an entirely blank page while every counter
            // that measures the picture read zero and the report below
            // could not fire, because its `coverage.empty` was never
            // raised. One of these is still not news on its own — a
            // producer's deliberate `.notdef` is one — but a font every
            // one of whose codes comes back empty has drawn nothing the
            // document asked for, which is exactly what that report says.
            coverage.empty = coverage.empty.saturating_add(1);
            self.codes_without_a_glyph = self.codes_without_a_glyph.saturating_add(1);
        }
        // `PDFVIEWER_TRACE_MISSING_GLYPH=1` names each one on stderr, the
        // same idiom `tests/corpus.rs` uses for a document that never
        // returns. It fires for the whole arm rather than for what was
        // counted, because the codes the two branches divide are what a
        // person reading it is trying to tell apart. The readback is there
        // because the count alone cannot tell a mark that is missing from
        // a *space* whose font reads it back as something else, and the
        // glyph index because that is what the two arms above are decided
        // by.
        if std::env::var_os("PDFVIEWER_TRACE_MISSING_GLYPH").is_some() {
            eprintln!(
                "MISSING {} font=/{} code={} glyph={:?} read={:?}",
                if blank { "blank" } else { "absent" },
                state.text.font_name,
                code.value(),
                program.glyph_index(code),
                self.text.get(start..)
            );
        }
    }

    /// Step four: moves the text matrix by the code's displacement and the spacing parameters.
    fn advance_past(
        &mut self,
        show: &ShowString<'_>,
        text: &mut TextObject,
        code: Code,
        advance_em: f32,
        vertical_advance: f32,
    ) {
        let (state, size, scale, vertical) = (show.state, show.size, show.scale, show.vertical);

        // Word spacing applies only to the single-byte code 32 (§9.3.3), which is a rule
        // about the code's encoded length rather than its value — see
        // `pdf_font::Code::takes_word_spacing`. A Type 3 font's codes are all one byte,
        // Table 110 giving it `/FirstChar` and `/LastChar`, so the same test serves both
        // kinds of font.
        let word = if code.takes_word_spacing() {
            state.text.word_spacing
        } else {
            0.0
        };
        let displacement = if vertical {
            vertical_advance
        } else {
            advance_em
        };
        text.matrix = Self::advance_step(
            displacement,
            size,
            state.text.char_spacing + word,
            scale,
            vertical,
        )
        .then(text.matrix);
        self.move_text_cursor(text.matrix.then(state.transform));
    }

    /// Moves the pen across a string whose font has no program, reading back what the font's
    /// dictionary says of its codes and drawing nothing.
    ///
    /// ISO 32000-2 §9.4.4 makes the update owed by every code a show string states, whatever
    /// became of the glyph — "\[a]fter the glyph is painted, the text matrix shall be updated
    /// according to the glyph displacement and any spacing parameters that apply" — and §9.2.4
    /// puts the displacement in the *font dictionary* as well as in the program, so a font
    /// `pdf-font` refused still states it. What the refusal costs is the mark; what it does not
    /// cost is the position of everything after it, which on a line that continues in a second
    /// font is that font's glyphs. `issue6127.pdf` page 1 is the witness and ADR 1094 the
    /// argument: `/C2_14 1 Tf 5.737 0 Td <0003>Tj /C2_2 1 Tf [<0003>187<000b>…]TJ`, where
    /// `/C2_14` is an `/Identity-H` over a `CIDFont` with no program (§9.7.5.2 forbids the
    /// combination outright) whose descendant's `/W` states 250 for CID 3, and `/C2_2` is a font
    /// this tree loads — so the `TJ` began 3.0158 pt short of where both references put it.
    ///
    /// **Nor does the refusal cost the text.** §9.10.1 gives extraction its own purpose, apart
    /// from rendering — a need that "arises during operations such as searching, indexing, and
    /// exporting of text to other file formats" — and §9.10.2's `/ToUnicode` and
    /// registered collection are statements of the dictionary about a *code*, which the refusal
    /// of a *program* leaves standing. So each code is read back as the ordinary path reads it,
    /// through whatever of those the font kept (`pdf_font::LoadedFont::metrics_only`), and placed
    /// in the text layer where `/W` or `/Widths` put it, as text in §9.3.6's rendering mode 3 is:
    /// a search finds it where its producer set it, over paper this reader left blank, while the
    /// page's own `Unsupported::Font` says why the paper is blank (ADR 8709). The code is not
    /// counted among those no clause could name, for the same reason: the page already reports
    /// the whole font. The string is still counted as text the page could not draw.
    fn advance_through_a_refused_font(
        &mut self,
        font: &Font,
        bytes: &[u8],
        state: &GraphicsState,
        text: &mut TextObject,
    ) {
        if !self.is_hidden() {
            self.text_operations = self.text_operations.saturating_add(1);
        }
        let codes = font.decode(bytes);
        // A string whose codes cannot be told apart is not read, and owes the marks it has not.
        let unread = codes.is_empty() && !bytes.is_empty();
        if unread {
            self.note_unread_text();
        }
        let (size, scale) = (state.text.size, state.text.horizontal_scale);
        if !codes.is_empty() {
            let to_page = text.matrix.then(state.transform);
            let run = super::readback::ShowRun {
                codes: &codes,
                char_spacing: state.text.char_spacing,
                word_spacing: state.text.word_spacing,
            };
            self.separate_text(font, to_page, size, scale, Self::space(font, size), &run);
        }
        // Mode 3's painting — no fill, no stroke, no clip — which is what a font with no glyphs
        // does to the page whatever mode the state names; only the text layer reads it.
        let blank = Parts {
            fill: state.blend,
            stroke: state.blend,
            first_bullet: FirstBullet::No,
        };
        let painting = GlyphPainting::read(3, self.is_hidden(), state, blank);
        let mut show = ShowString::begin(font, state, state, painting, self.text_of_a_show());
        let placed = self.text_layer.len();
        let mut owes_marks = unread;
        for &code in &codes {
            let start = self.text.len();
            let read = self.read_back(font, code, show.text_of, &mut show.pieces);
            owes_marks |= read != Some(Readback::Whitespace);
            let advance_em = font.advance(code);
            // §9.7.4.3's `w1` and position vector, read from `/W2` and `/DW2` like every other
            // metric here.
            let program_metrics = match font {
                Font::Program(program) => program.vertical_metrics(code),
                Font::Type3(_) => ([0.0, 0.0], [0.0, 0.0]),
            };
            self.place_in_text_layer(&mut show, text, advance_em, program_metrics.1, start);
            self.advance_past(&show, text, code, advance_em, program_metrics.0[1]);
        }
        self.append_reversed(
            &show.pieces,
            show.reversed_quads,
            (show.vertical, show.baseline, state.text.paints_nothing()),
        );
        if self.ledger.is_some() {
            self.note_assumed_text(font, &state.text, &codes, placed);
            self.note_clipped_text(state.clip, placed);
        }
        if owes_marks {
            self.show_draws_nothing(state);
        }
    }

    /// Tells the ledger that a show string which owed marks made none, because the font of the text
    /// state is one this reader refused or no font at all (ADR 10058).
    ///
    /// Nothing is owed by text section 8.11 hides, by §9.3.6's modes 3 and 7, which paint nothing
    /// whatever the font is, nor at a size of zero.
    #[cold]
    fn show_draws_nothing(&self, state: &GraphicsState) {
        let text = &state.text;
        if self.is_hidden() || text.paints_nothing() || text.size == 0.0 {
            return;
        }
        self.note_undrawn(&text.font_origin, &text.font_name, || {
            let name = &text.font_name;
            format!(
                "text shown through font /{name}, which this reader could not load, is not drawn"
            )
        });
    }
}
/// A show string's constants and tallies: what §9.4.4's glyph loop carries from one code to the
/// next (ADR 2320).
struct ShowString<'a> {
    /// The font the string is shown in.
    font: &'a Font,
    /// The graphics state the string is shown under.
    state: &'a GraphicsState,
    /// The state the glyphs' *colours* are built from; differs from `state` only inside
    /// §11.7.4.4's first-bullet group.
    paints: &'a GraphicsState,
    /// What each glyph is to have done to it, decided once per string.
    painting: GlyphPainting,
    /// The font size, `Tfs`.
    size: f32,
    /// The horizontal scaling, `Th`.
    scale: f32,
    /// Whether the font is shown in §9.2.4's writing mode 1.
    vertical: bool,
    /// Table 120's `/Ascent` and `/Descent`.
    extent: (f32, f32),
    /// `Placed::baseline` of every code of the string, which the font's extent decides.
    baseline: f32,
    /// Whose text the string's codes are, decided once per string.
    text_of: TextOf,
    /// The readback of each code of a [`TextOf::Reversed`] string.
    pieces: Vec<String>,
    /// The quadrilaterals of a reversed string, in the order the glyphs were placed.
    reversed_quads: Vec<[f32; 8]>,
    /// The string's glyph coverage, applied to the font's tally once at the end.
    coverage: Coverage,
}

impl<'a> ShowString<'a> {
    /// A string's constants and empty tallies, before its first code is read.
    fn begin(
        font: &'a Font,
        state: &'a GraphicsState,
        paints: &'a GraphicsState,
        painting: GlyphPainting,
        text_of: TextOf,
    ) -> Self {
        // §14.8.2.5.3: inside a `ReversedChars` sequence, "the sequence of the characters as
        // found in the show string operator shall be reversed before using them. If the
        // sequence encompasses multiple show strings, only the individual characters within
        // each string shall be reversed." So the readback of *this* string is collected per
        // code and appended backwards, and the reversal is per code rather than per `char`:
        // what the clause reverses are the characters the show string states, and one code
        // may map to several — a ligature's `/ToUnicode` says `fi`, which reversing by `char`
        // would spell `if`.
        //
        // The inferred word breaks `separate_text` adds are suppressed inside the string for
        // the same clause: such a block "may have a SPACE (U+0020) character or other
        // whitespace characters at the beginning or end to indicate a word break … but shall
        // not contain interior SPACE characters", so a break is something the file states
        // rather than something a gap implies — and the glyphs of a reversed string run
        // against the writing direction, where a gap means nothing.
        let pieces: Vec<String> = Vec::new();
        // The quadrilaterals of a reversed string, in the order the glyphs were *placed*, so
        // that they can be paired with their pieces when those are appended backwards.
        let reversed_quads: Vec<[f32; 8]> = Vec::new();
        // One show string's worth of glyph coverage, applied to the font's tally once at the
        // end: see `tally_glyphs` for why it is not applied per code.
        let coverage = Coverage::default();

        // How far the font's glyphs reach above and below the baseline: Table 120's `/Ascent`
        // and `/Descent` for a font program, and for a Type 3 font, of which Table 120 requires
        // neither, Table 110's `/FontBBox` through its `/FontMatrix` (`Type3Font::extent`). Read
        // once per show operation: it is a property of the font.
        let extent = match font {
            Font::Program(program) => program.extent(),
            Font::Type3(type3) => type3.extent(),
        };
        Self {
            font,
            state,
            paints,
            painting,
            size: state.text.size,
            scale: state.text.horizontal_scale,
            vertical: font.is_vertical(),
            extent,
            baseline: baseline_share(extent),
            text_of,
            pieces,
            reversed_quads,
            coverage,
        }
    }

    /// What becomes of a code's quadrilateral where the page's text layer does not take it now:
    /// a reversed string's waits for the string's end, and a Type 3 glyph description's is
    /// nobody's.
    ///
    /// A code a description shows is how the outer glyph is painted (Table 110: the description
    /// "constructs and paints the glyph for that character"), and the page's text layer holds
    /// the codes the page shows (ADR 3356, ADR 9322).
    ///
    /// Cold for [`TextOf`]'s measured reason: the page's own codes are asked about first.
    #[cold]
    fn keep_off_the_page(&mut self, quad: [f32; 8]) {
        if self.text_of == TextOf::Reversed {
            self.reversed_quads.push(quad);
        }
    }
}

/// One code of a show string, after it was read back and placed.
struct CodeAt {
    /// The code.
    code: Code,
    /// Where its readback began in the text.
    start: usize,
    /// What the readback was.
    read: Option<Readback>,
    /// Glyph space to device space.
    transform: Transform,
    /// Glyph space to user space.
    glyph_to_user: Transform,
}
