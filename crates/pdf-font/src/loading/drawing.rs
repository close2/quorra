//! A glyph's outline: the cache both routes share, the extraction and normalisation, the
//! hinting instance a hint-reliant program needs, and the questions asked of the program's `glyf`
//! and outline tables.

use super::{Face, LoadedFont, PathPen, Placed, outlines};
use crate::cff;
use crate::cmap::Code;
use crate::program::Program;
use crate::substituted::wound_counter_clockwise;
use crate::upstream_defect::Defect;
use pdf_render::Path;
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlineGlyphCollection, Target,
};
use skrifa::prelude::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// A glyph whose outline the evaluator refused, and its reason in the evaluator's own words.
///
/// Principle 1's "no silent error swallowing" at the one place a glyph's program is run: a
/// refused glyph is drawn as nothing, exactly as an empty one is, and this is what lets the page
/// that showed it say so instead of counting it with the glyphs the program describes empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineRefused {
    /// The glyph index in the face that was asked.
    pub glyph: u16,
    /// The evaluator's error, as its `Display` states it, or the defect of the evaluator the
    /// glyph's charstring reaches (ADR 4027).
    pub reason: String,
    /// Whether `.notdef` is drawn in the glyph's place: true for a glyph refused before the
    /// evaluator ran, because its charstring reaches a construction the evaluator is known to
    /// draw wrong (`crate::upstream_defect`, A1264), where the program has a `.notdef` of its own
    /// to draw. A glyph the evaluator itself refused is drawn as nothing.
    pub drawn_as_notdef: bool,
    /// Whether the program states no outline for this glyph, rather than one this evaluator does
    /// not read: a composite that reaches itself through its components, which is no shape for any
    /// reader ([`crate::sfnt::composite_cycle`], ADR 1411). A caller that replaces the program
    /// loses nothing of such a glyph (ADR 10222).
    pub states_no_outline: bool,
}

/// A glyph whose own instructions failed in the interpreter of a hint-reliant program, and which
/// was drawn from its stated outline unhinted, with the interpreter's reason in its own words
/// (`doc/adr/3894`).
///
/// Principle 1's "no silent error swallowing" for the one fallback the outline path makes: the
/// glyph is drawn — the picture every glyph of the family drew before ADR 0727 — and this is what
/// lets the page that showed it say which glyph and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionsFailed {
    /// The glyph index in the program's own face.
    pub glyph: u16,
    /// The interpreter's error, as its `Display` states it.
    pub reason: String,
}

/// The interpreter of a hint-reliant program, and the glyphs whose own instructions it could not
/// run, each with the reason (`doc/adr/3894`).
pub(super) struct Hinting {
    /// The instance `fpgm` and `prep` were run into.
    instance: HintingInstance,
    /// The glyphs drawn unhinted because their instructions failed. Bounded by the glyphs the
    /// program holds, as the outline cache beside it is.
    failed: std::sync::Mutex<Failures>,
    /// Where the program is in the file, set at load where the document is in hand, so that a
    /// glyph's failure met later is logged at the program as the font's own failure is.
    site: std::sync::OnceLock<pdf_syntax::Site>,
}

/// The glyphs a hint-reliant program's interpreter failed on, and how many of them were handed
/// over already ([`LoadedFont::take_instructions_failed`]).
#[derive(Default)]
struct Failures {
    /// Each glyph once, in the order its outline was built.
    glyphs: Vec<InstructionsFailed>,
    /// How many of `glyphs` were handed over.
    told: usize,
}

impl LoadedFont {
    /// Returns the outline for a character code, with one em as one unit.
    ///
    /// That is the space PDF's text matrix expects, so the caller multiplies by the font
    /// size and nothing else.
    ///
    /// Returns `None` when the code has no glyph, which includes the ordinary case of a
    /// space in a font with no space outline, and `None` for a glyph whose program the evaluator
    /// refused: nothing is drawn for it either way, and [`Self::outline_refusal`] is the question
    /// that tells the second from the first, answered from the same cache entry.
    ///
    /// # §9.6.5.2's `.notdef`, and why it is applied here rather than in the code table
    ///
    /// > If an encoding maps to a character name that does not exist in the Type 1 font program,
    /// > the .notdef glyph shall be substituted.
    ///
    /// The condition is what it says: the *encoding named a glyph* and the program does not have
    /// it. A code whose slot no encoding assigned is drawn by the same step, because in a
    /// name-keyed program that slot names `.notdef` (ADR 2956); `substitutes_notdef` has both
    /// readings and the one departure from them.
    ///
    /// It is applied at the drawing step and deliberately not written into the code table,
    /// because the table is what [`Self::glyph_index`] answers with and three of this project's
    /// instruments read that answer: `codes_without_a_glyph` counts the codes a page showed that
    /// reached none (ADR 0152), `simple_code_table` refuses a font whose every code resolved to
    /// nothing, and the whitespace check tells a blank glyph from an absent one. Substituting in
    /// the table would tell all three that every unresolved code had been drawn — a `shall`
    /// obeyed by blinding the gates that watch it.
    ///
    /// # A glyph the evaluator would draw wrong
    ///
    /// A glyph whose charstring reaches one of the evaluator's known defects is refused before it
    /// runs and `.notdef` is drawn in its place, by the owner's A1264 (ADR 4027);
    /// [`Self::notdef_stand_in`] says which glyph that was and why.
    #[must_use]
    pub fn outline(&self, code: Code) -> Option<Arc<Path>> {
        self.outline_by(code, |placed| self.drawing(placed))
    }

    /// [`Self::outline`] for a page, which keeps in `past` each outline this font has no room for
    /// ([`super::MAX_OUTLINE_BYTES`]).
    ///
    /// So a page draws one glyph of one font from one outline however often it shows it, and what
    /// the page holds of outlines does not depend on which pages this font drew before (ADR 10662).
    #[must_use]
    pub fn outline_on_a_page(
        self: &Arc<Self>,
        code: Code,
        past: &mut OutlinesPast,
    ) -> Option<Arc<Path>> {
        self.outline_by(code, |placed| self.drawing_or_past(placed, past))
    }

    /// The outline `code` draws, each glyph drawn by `drawing`.
    fn outline_by(
        &self,
        code: Code,
        mut drawing: impl FnMut(Placed) -> Result<Option<Arc<Path>>, OutlineRefused>,
    ) -> Option<Arc<Path>> {
        // A refusal is kept in the cache rather than dropped here, and `outline_refusal` reads it.
        // not a repair: a refusal is kept in the cache and read through `outline_refusal`; nothing
        // is substituted but the `.notdef` A1264 orders drawn, which `notdef_stand_in` reports.
        match drawing(self.drawn_glyph(code)?) {
            Ok(path) => path,
            // not a repair: the stand-in A1264 orders is `.notdef`, which `notdef_stand_in` reports;
            // a `.notdef` that itself does not draw is drawn as nothing.
            Err(refused) if refused.drawn_as_notdef => drawing(Placed {
                face: Face::Own,
                glyph: self.stand_in_glyph()?,
            })
            // not a repair: a `.notdef` the evaluator refuses is drawn as nothing.
            .unwrap_or(None),
            Err(_) => None,
        }
    }

    /// The glyph `code` draws where `.notdef` was drawn in its place, and why: a charstring that
    /// reaches one of the evaluator's known defects (ADR 4027). `None` for every other code, and
    /// answered without a lookup until the font has refused such a glyph.
    #[must_use]
    pub fn notdef_stand_in(&self, code: Code) -> Option<OutlineRefused> {
        if !self.stood_in.load(Ordering::Relaxed) {
            return None;
        }
        self.outline_refusal(code)
            .filter(|refused| refused.drawn_as_notdef)
    }

    /// Whether this font has drawn `.notdef` in place of any glyph refused for a defect of the
    /// charstring evaluator, on any page: the one question a caller asks of every show string,
    /// so that only a font that has asks [`Self::notdef_stand_in`] of each code (ADR 4027).
    #[must_use]
    #[inline]
    pub fn has_drawn_a_stand_in(&self) -> bool {
        self.stood_in.load(Ordering::Relaxed)
    }

    /// Whether any glyph of this font has been refused, on any page: one load, so that a page asks
    /// [`Self::outline_refusal`], a cache lookup, of its spaces only in a font that has refused.
    #[must_use]
    #[inline]
    pub fn has_refused_an_outline(&self) -> bool {
        self.refused_one.load(Ordering::Relaxed)
    }

    /// The program's own `.notdef`, which a glyph refused for an evaluator defect is drawn as.
    ///
    /// A Type 1 program names it, and this crate keeps the name's glyph; a CFF or `sfnt` program
    /// holds it at glyph 0 (Adobe Technical Note #5176's charset, which begins with `.notdef`).
    fn stand_in_glyph(&self) -> Option<u16> {
        match self.program {
            Program::Type1 => self.notdef,
            // not a repair: Technical Note #5176's charset begins with `.notdef`, so glyph 0 is it.
            Program::BareCff | Program::Sfnt => Some(self.notdef.unwrap_or(crate::NOTDEF_GLYPH)),
        }
    }

    /// Why the evaluator refused the outline of the glyph `code` draws, where it did.
    ///
    /// `None` for a code that reaches no glyph, for a glyph drawn, and for a glyph its program
    /// describes as empty — the three answers [`Self::outline`] gives with a mark or without one
    /// that the program itself stated. `Some` is the fourth: the program was asked and its
    /// charstring or outline could not be evaluated, so nothing is drawn for a glyph the file
    /// may well describe, and the caller reports it with the evaluator's own reason. Read from
    /// the cache [`Self::outline`] fills, so asking after drawing costs a lookup.
    #[must_use]
    pub fn outline_refusal(&self, code: Code) -> Option<OutlineRefused> {
        self.drawing(self.drawn_glyph(code)?).err()
    }

    /// Whether `code` reaches no glyph of the program's own and is drawn with the program's
    /// `.notdef` in its place: ISO 32000-2 §9.6.5.2's rule for a name the program lacks,
    ///
    /// > If an encoding maps to a character name that does not exist in the Type 1 font program,
    /// > the .notdef glyph shall be substituted.
    ///
    /// as [`Self::outline`] applies it. A caller that gives such a code a glyph of its own copies
    /// `.notdef`'s outline into it, since that is what the code drew (`doc/adr/2620`).
    #[must_use]
    pub fn draws_notdef_in_place(&self, code: Code) -> bool {
        self.placed_glyph(code).is_none() && self.notdef.is_some() && self.substitutes_notdef(code)
    }

    /// The glyph [`Self::outline`] draws for `code`: the one its route reaches, or §9.6.5.2's
    /// `.notdef` where that sentence applies.
    fn drawn_glyph(&self, code: Code) -> Option<Placed> {
        match self.placed_glyph(code) {
            Some(placed) => Some(placed),
            None => Some(Placed {
                face: Face::Own,
                glyph: self.notdef.filter(|_| self.substitutes_notdef(code))?,
            }),
        }
    }

    /// One glyph's outline, through the cache both routes into this font share.
    ///
    /// Separated from [`Self::outline`] because [`Self::character_glyph`] arrives at a glyph
    /// without a code and must not build a second cache to do it: a face drawing an interface's
    /// own text reuses the same few dozen glyphs exactly as a page does.
    pub(super) fn cached_outline(&self, placed: Placed) -> Option<Arc<Path>> {
        // not a repair: a refusal is kept in the cache and read through `outline_refusal`; nothing
        // is substituted.
        self.drawing(placed).unwrap_or(None)
    }

    /// One glyph's outline or the evaluator's refusal of it, through the cache.
    ///
    /// The refusal is cached beside the outlines because it is the same answer to the same
    /// question: a program evaluated once per distinct glyph, whatever it said.
    fn drawing(&self, placed: Placed) -> Result<Option<Arc<Path>>, OutlineRefused> {
        self.drawn_and_kept(placed).0
    }

    /// [`Self::drawing`], with whether this font keeps what it answered.
    fn drawn_and_kept(&self, placed: Placed) -> (Result<Option<Arc<Path>>, OutlineRefused>, bool) {
        if let Some(cached) = outlines(&self.outlines).glyphs.get(&placed) {
            return (cached.clone(), true);
        }
        let built = self.build_outline(placed);
        if built.is_err() {
            self.refused_one.store(true, Ordering::Relaxed);
        }
        let mut cache = outlines(&self.outlines);
        keep_outline(&mut cache, placed, built, super::MAX_OUTLINE_BYTES)
    }

    /// [`Self::drawing`], with an outline this font does not keep taken from `past`, or left there.
    fn drawing_or_past(
        self: &Arc<Self>,
        placed: Placed,
        past: &mut OutlinesPast,
    ) -> Result<Option<Arc<Path>>, OutlineRefused> {
        if let Some(path) = past.of(self, placed) {
            return Ok(Some(path));
        }
        let (built, kept) = self.drawn_and_kept(placed);
        if !kept && let Ok(Some(path)) = &built {
            past.keep(self, placed, path);
        }
        built
    }

    /// How many bytes of outlines this font keeps, counted as each was kept (review 2492, U05).
    #[must_use]
    pub fn outline_bytes(&self) -> usize {
        outlines(&self.outlines).bytes
    }

    /// The refusal of glyph `glyph`, whose charstring reaches `defect`, with `.notdef` to be drawn
    /// in its place; noted in [`LoadedFont::stood_in`] so that callers start asking.
    ///
    /// **The reason says what the page shows.** Where the program has no `.notdef` to draw, or
    /// the glyph refused is `.notdef` itself — a code §9.6.5.2 sends to `.notdef` whose own
    /// charstring reaches a defect — nothing stands in and the page shows a blank, so the sentence
    /// says that rather than that `.notdef` was drawn (review 2471's M05, ADR 9203).
    fn stood_in_for(&self, defect: Defect, glyph: u16) -> OutlineRefused {
        self.stood_in.store(true, Ordering::Relaxed);
        let stand_in = self.stand_in_glyph();
        let drawn_as_notdef = stand_in.is_some_and(|notdef| notdef != glyph);
        let reason = if drawn_as_notdef {
            format!("{defect}; .notdef is drawn in its place")
        } else if stand_in.is_some() {
            format!("{defect}; the refused glyph is .notdef itself, so nothing is drawn")
        } else {
            format!(
                "{defect}; the program has no .notdef to draw in its place, so nothing is drawn"
            )
        };
        OutlineRefused {
            glyph,
            reason,
            drawn_as_notdef,
            states_no_outline: false,
        }
    }

    /// The defect of the charstring interpreter glyph `glyph` of the document's own program
    /// reaches, where it reaches one: a Type 1 program's, a bare CFF's, or an OpenType program's
    /// `CFF ` table's (`crate::upstream_defect`).
    ///
    /// Asked of the document's own program and not of a face this machine substituted for one: the
    /// refusal is about what the producer's program draws, a substituted face draws a stand-in
    /// already and says so, and walking it cost a page of the fourteen standard fonts a first
    /// frame's instructions in the launch gate (ADR 4027).
    fn upstream_defect(&self, program: Program, glyph: u16) -> Option<Defect> {
        match program {
            Program::BareCff => cff::upstream_defect(
                &self.data,
                glyph,
                Some(&self.clean_subrs),
                Some(&self.subfonts),
            ),
            Program::Type1 => self.type1.as_ref()?.upstream_defect(&self.data, glyph),
            Program::Sfnt => {
                // not a repair: an `sfnt` that does not read is refused by the drawing below, by
                // the reader's own error; without a `CFF ` table there is nothing to walk.
                let font = FontRef::new(&self.data).ok()?;
                let table = font.table_data(skrifa::Tag::new(b"CFF "))?;
                cff::upstream_defect(
                    table.as_bytes(),
                    glyph,
                    Some(&self.clean_subrs),
                    Some(&self.subfonts),
                )
            }
        }
    }

    /// Draws glyph `glyph` of a bare CFF into `pen`, walked for the interpreter's defects first
    /// unless the face is one this program substituted (ADR 4027).
    fn draw_bare_cff(
        &self,
        data: &[u8],
        glyph: u16,
        pen: &mut PathPen,
    ) -> Result<(), OutlineRefused> {
        let walked = (!self.substituted).then_some(&self.clean_subrs);
        match cff::draw_unless_defect(data, glyph, pen, walked, &self.subfonts) {
            Ok(None) => Ok(()),
            Ok(Some(defect)) => Err(self.stood_in_for(defect, glyph)),
            Err(error) => Err(OutlineRefused {
                glyph,
                reason: error.to_string(),
                drawn_as_notdef: false,
                states_no_outline: false,
            }),
        }
    }

    /// Extracts and normalises one glyph outline.
    ///
    /// `Ok(None)` is a glyph that is not there to draw — a class face or a glyph the program
    /// does not hold — or one whose contours are empty; `Err` is a program the evaluator could
    /// not run for this glyph, which includes a charstring past `cff::CHARSTRING_OPERATIONS`
    /// (ADR 2572).
    fn build_outline(&self, placed: Placed) -> Result<Option<Arc<Path>>, OutlineRefused> {
        let Placed { face, glyph } = placed;
        // §9.8.3.3's class face is a second face with its own em square, and it is always an
        // `sfnt`: `substitute::installed_covering` is the only thing that chose it and this
        // machine's catalogue admits no other container.
        let borrowed;
        let class = match face {
            Face::Own => None,
            Face::Class(index) => match self.classes.get(index) {
                Some(Some(class)) => Some(class),
                _ => return Ok(None),
            },
            // A face borrowed for a character the chosen one does not draw is an `sfnt` for the
            // same reason (ADR 3067).
            Face::Borrowed(index) => {
                borrowed = self.borrowed_face(index);
                match &borrowed {
                    Some(face) => Some(face.as_ref()),
                    None => return Ok(None),
                }
            }
        };
        let data = class.map_or(&self.data, |class| &class.data);
        let units_per_em = class.map_or(self.units_per_em, |class| class.units_per_em);
        let program = class.map_or(self.program, |_| Program::Sfnt);
        let mut pen = PathPen {
            path: Path::new(),
            scale: 1.0 / units_per_em,
            stretch: self.stretch,
            last: None,
        };

        let refused = |reason: String| OutlineRefused {
            glyph,
            reason,
            drawn_as_notdef: false,
            states_no_outline: false,
        };
        // The evaluator's known defects, found before it runs, for the document's own program
        // (A1264, ADR 4027).
        // A bare CFF is walked inside its drawing, which opens the program once for both.
        if class.is_none()
            && !self.substituted
            && program != Program::BareCff
            && let Some(defect) = self.upstream_defect(program, glyph)
        {
            return Err(self.stood_in_for(defect, glyph));
        }
        match program {
            Program::BareCff => self.draw_bare_cff(data, glyph, &mut pen)?,
            Program::Type1 => {
                // `parsed_type1` parses every `Program::Type1` or refuses the font, so the field
                // is never empty here; an empty one would answer as a glyph not there.
                let Some(type1) = self.type1.as_ref() else {
                    return Ok(None);
                };
                type1
                    .draw(glyph, &mut pen)
                    .map_err(|error| refused(error.to_string()))?;
            }
            Program::Sfnt => {
                let font = FontRef::new(data)
                    .map_err(|error| refused(format!("the sfnt could not be read: {error}")))?;
                // A class face is another program, whose Private DICTs are not this font's.
                let kept = class.is_none().then_some(&self.subfonts);
                if let Some(drawn) = opentype_cff(&font, glyph, &mut pen, kept) {
                    if !drawn.map_err(|error| refused(error.to_string()))? {
                        return Ok(None);
                    }
                    return Ok(finished(pen.path, self.substituted));
                }
                let glyphs = font.outline_glyphs();
                let Some(outline) = glyphs.get(GlyphId::from(glyph)) else {
                    // An empty description is an outline without contours, so what is missing here
                    // is a glyph the program counts and does not describe readably, a composite
                    // that contains itself for one: said, as a charstring's refusal is.
                    return if holds_a_place_for(&font, glyph) {
                        Err(not_read(data, glyph))
                    } else {
                        Ok(None)
                    };
                };
                // Unhinted and unscaled by default: hinting is a device-resolution decision,
                // and this outline is resolution-independent because the text matrix scales
                // it later. The exception is the hint-reliant family — see [`Self::hinting`]
                // — whose instructions *construct* the contours rather than grid-fit them;
                // those draw through the interpreter, and a bytecode failure falls back to
                // the unhinted skeleton, which is the picture every glyph of the family drew
                // before ADR 0727 rather than no glyph at all.
                let unhinted = || DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
                // A class face draws unhinted: [`Self::hinting`] is memoised against the *own*
                // face's em square and glyph set, and handing another face's outline to it would
                // grid-fit with the wrong instance. No class face is in the hint-reliant family
                // anyway — that family is a document's own embedded program (ADR 0727).
                match class.is_none().then(|| self.hinting(&glyphs)).flatten() {
                    Some(hinting) => {
                        // Pedantic, so that an instruction that fails is an error here: drawn
                        // leniently, the interpreter stops at it and hands back the points as far
                        // as the program had moved them, which are neither the outline `glyf`
                        // states nor the one the program constructs, and nothing says it stopped
                        // (`doc/adr/3894`).
                        if let Err(error) =
                            outline.draw(DrawSettings::hinted(&hinting.instance, true), &mut pen)
                        {
                            pen.path = Path::new();
                            pen.last = None;
                            outline
                                .draw(unhinted(), &mut pen)
                                .map_err(|error| refused(error.to_string()))?;
                            // Drawn, and said: [`Self::take_instructions_failed`] hands it over.
                            if matches!(error, skrifa::outline::DrawError::HintingFailed(_)) {
                                let mut failures = failed(&hinting.failed);
                                // Two threads may build one glyph's outline at once.
                                if !failures.glyphs.iter().any(|met| met.glyph == glyph) {
                                    failures.glyphs.push(InstructionsFailed {
                                        glyph,
                                        reason: error.to_string(),
                                    });
                                }
                            }
                        }
                    }
                    None => {
                        outline
                            .draw(unhinted(), &mut pen)
                            .map_err(|error| refused(error.to_string()))?;
                    }
                }
            }
        }

        Ok(finished(pen.path, self.substituted))
    }

    /// Starts the interpreter of a hint-reliant program while the document is in hand, and logs
    /// one whose instructions do not start as `font/truetype-instructions-unstarted` at `site`
    /// (ADR 3796).
    ///
    /// The outline path holds no document, so a failure first met there could only be drawn
    /// unhinted in silence; asked here, at load, the same cell [`Self::hinting`] reads is filled
    /// once, and the drawing that follows is unchanged. For every font outside the family this
    /// costs the `sfnt` header, the outline tables' headers and the name records
    /// `require_interpreter` reads — work the font's first outline does anyway — and nothing is
    /// cached for it, so [`Self::hinting`] still answers `None` there on first use.
    pub(super) fn start_interpreter(
        &self,
        document: &pdf_syntax::Document,
        site: impl FnOnce() -> pdf_syntax::Site,
    ) {
        if self.substituted || self.program != Program::Sfnt {
            return;
        }
        let Ok(font) = FontRef::new(&self.data) else {
            return;
        };
        let glyphs = font.outline_glyphs();
        if !glyphs.require_interpreter() {
            return;
        }
        match self.hinting(&glyphs) {
            Some(hinting) => {
                // not a repair: this runs once, at the font's load, so the cell is empty and the
                // set cannot fail.
                let _ = hinting.site.set(site());
            }
            None => crate::repair::noted(
                document,
                &crate::repair::TRUETYPE_INSTRUCTIONS_UNSTARTED,
                site(),
            ),
        }
    }

    /// The glyphs whose own instructions failed since this was last asked, each drawn from its
    /// stated outline unhinted, in the order they were met; and, where there are any, the program
    /// logged once as `font/truetype-glyph-instructions-failed` at the site its load recorded,
    /// since the outline path that met them holds no document (`doc/adr/3894`).
    ///
    /// Asked once per font at the end of a page rather than once per glyph shown, so a page pays
    /// nothing per glyph for it: a glyph's outline is built once per font, so each failure is
    /// handed over once, on the page that first drew it. Empty, without a lock, for every font
    /// outside the hint-reliant family.
    pub fn take_instructions_failed(
        &self,
        document: &pdf_syntax::Document,
    ) -> Vec<InstructionsFailed> {
        let Some(hinting) = self.hinting.get().and_then(Option::as_ref) else {
            return Vec::new();
        };
        let new = {
            let mut failures = failed(&hinting.failed);
            let told = failures.told;
            failures.told = failures.glyphs.len();
            failures
                .glyphs
                .get(told..)
                .map_or_else(Vec::new, <[_]>::to_vec)
        };
        if !new.is_empty()
            && let Some(site) = hinting.site.get()
        {
            crate::repair::noted(
                document,
                &crate::repair::TRUETYPE_GLYPH_INSTRUCTIONS_FAILED,
                *site,
            );
        }
        new
    }

    /// The interpreter instance for a hint-reliant font program, built on first use.
    ///
    /// `None` for every font the library does not place in that family, and for a family
    /// member whose `fpgm`/`prep` programs fail — both of which draw unhinted (ADR 0727).
    ///
    /// The size is one pixel per design unit, and that is the decision this method exists to
    /// hold: an instruction that rounds to the pixel grid then rounds to the grid the outline
    /// was designed on — a near no-op — while the constructive moves this family's programs
    /// exist for are carried out in full. So the outline stays resolution-independent, which
    /// is what [`Self::outlines`]' cache and every caller rely on, and the grid-fitting half
    /// of hinting stays declined, which is this tree's standing scan-conversion position
    /// (`doc/todo/_scan-conversion.md`). [`Target::Mono`] and [`Engine::Interpreter`] are the
    /// combination [`OutlineGlyphCollection::require_interpreter`]'s own documentation
    /// prescribes for this family.
    ///
    /// **The bound the programs run under is the dependency's, and it is stated here because no
    /// argument passes one** (principle 3; ADR 8800). Any document reaches this interpreter, since
    /// the family is decided by the face's name. `skrifa` 0.47 ends every run of `fpgm`, `prep`
    /// or a glyph's program at 1 000 000 instructions, at 32 nested calls, and — for `fpgm` and
    /// `prep` — at `300 + 22 × (cvt entries)` backward jumps or loop-call iterations (a glyph's
    /// run takes its count from its points instead), and refuses a jump that would loop in place; each is
    /// a typed error, so a hostile program is refused by name and drawn from its stated outline.
    /// Its memory is sized by `maxp`'s sixteen-bit counts and the `cvt` table's length, both
    /// bounded by the program's own bytes. The bound is per run, not per page: a page that shows
    /// many glyphs, each with a long program, spends time once per glyph, because an outline is
    /// built once per font and kept — and a page's time is spent rather than refused, stopping it
    /// being the person's (ADR 0657), the position `pdf-model`'s list budget states. The tests
    /// beside `instructed_sfnt` plant a program at each edge, so a bump that moves one fails
    /// there, as `cff`'s operation budget is held for `read-fonts` (ADR 2572).
    fn hinting(&self, glyphs: &OutlineGlyphCollection) -> Option<&Hinting> {
        self.hinting
            .get_or_init(|| {
                if !glyphs.require_interpreter() {
                    return None;
                }
                HintingInstance::new(
                    glyphs,
                    Size::new(self.units_per_em),
                    LocationRef::default(),
                    HintingOptions {
                        engine: Engine::Interpreter,
                        target: Target::Mono,
                    },
                )
                // A program whose instructions do not start is drawn from its outlines unhinted,
                // logged by `start_interpreter` at load (TRUETYPE_INSTRUCTIONS_UNSTARTED).
                .ok()
                .map(|instance| Hinting {
                    instance,
                    failed: std::sync::Mutex::new(Failures::default()),
                    site: std::sync::OnceLock::new(),
                })
            })
            .as_ref()
    }

    /// Whether the producer's own program describes no outline for any glyph it holds.
    ///
    /// The case §9.7.6.3 settles by construction: a code whose CID the program lacks is given "the
    /// glyph for CID 0 (which shall be present)", and a program whose every glyph — CID 0
    /// included — is empty therefore draws nothing for any code by the clause's own route. That
    /// is the font the file states, not a mark this reader lost, and an OCR layer's invisible font
    /// is its ordinary shape. A program with even one outline is answered `false`, so a subset
    /// short of the glyphs its page shows is still what a page reports (ADR 1411).
    ///
    /// Walks glyph indices in order and stops at the first outline, so it costs one glyph for
    /// any ordinary font; the whole walk is bounded by the program's own glyph count, 65 535 at
    /// most, and happens only where a code already reached no outline. `false` for a substitute,
    /// which is this machine's face, and for a Type 1 program, whose glyphs are read by name.
    #[must_use]
    pub fn holds_no_outline(&self) -> bool {
        if self.substituted {
            return false;
        }
        // A glyph that could not be read is not one the program states empty, so an error
        // answers `false` as an outline does: a damaged program is not silenced by this.
        let states_empty = |glyph: u16| {
            let mut pen = PathPen {
                path: Path::new(),
                scale: 1.0,
                stretch: 1.0,
                last: None,
            };
            let drawn = match self.program {
                Program::Sfnt => FontRef::new(&self.data).is_ok_and(|font| {
                    font.outline_glyphs()
                        .get(GlyphId::from(glyph))
                        .is_some_and(|outline| {
                            outline
                                .draw(
                                    DrawSettings::unhinted(
                                        Size::unscaled(),
                                        LocationRef::default(),
                                    ),
                                    &mut pen,
                                )
                                .is_ok()
                        })
                }),
                Program::BareCff => cff::draw(&self.data, glyph, &mut pen).is_ok(),
                Program::Type1 => false,
            };
            drawn && pen.path.is_empty()
        };
        // not a repair: a decline; a count that does not read answers `false`, as an unreadable
        // glyph does, so a damaged program is not silenced.
        let count = match self.program {
            Program::Sfnt => FontRef::new(&self.data)
                .ok()
                .and_then(|font| font.maxp().ok())
                .map(|maxp| u32::from(maxp.num_glyphs())),
            // not a repair: the same decline for a bare CFF program's count.
            Program::BareCff => cff::glyph_count(&self.data).ok(),
            Program::Type1 => None,
        };
        // not a repair: a glyph count narrowed to the 16-bit index width; a larger count declines.
        let Some(count) = count.and_then(|count| u16::try_from(count).ok()) else {
            return false;
        };
        count > 0 && (0..count).all(states_empty)
    }
}

/// A glyph outline less its contours at one point — ISO 32000-2 §10.7.4's last paragraph.
///
/// > Scan conversion of character glyphs may be performed by a different algorithm from the
/// > preceding one.
///
/// A font program's contour whose every point, control points included, is one point — a
/// TrueType contour of a single point, or a move and a closepath with nothing drawn between them,
/// or a curve of no length — states no edge, and a font's own rasteriser fills by edges, so it
/// marks nothing. §8.5.3.3.1's degenerate subpath, which paints the pixel under its point (ADR
/// 2330), is a rule about a path a content stream constructs, and the permission above keeps it off
/// a glyph's contours: dozens of corpus fonts carry such a contour inside ordinary letters, where
/// painting it would put a speck beside the glyph. A contour with an extent keeps §10.7.4's marks.
fn without_point_contours(path: Path) -> Path {
    use pdf_render::PathCommand;
    let commands = path.commands();
    let mut kept = Path::new();
    let mut start = 0usize;
    let mut dropped = false;
    while start < commands.len() {
        let mut end = start;
        let mut first: Option<pdf_render::Point> = None;
        let mut one_point = true;
        let mut opened = false;
        while end < commands.len() {
            let points: &[pdf_render::Point] = match &commands[end] {
                PathCommand::MoveTo(p) => {
                    if opened {
                        break;
                    }
                    std::slice::from_ref(p)
                }
                PathCommand::LineTo(p) => std::slice::from_ref(p),
                PathCommand::CurveTo(a, b, c) => &[*a, *b, *c],
                PathCommand::Close => {
                    end = end.saturating_add(1);
                    break;
                }
            };
            opened = true;
            for point in points {
                match first {
                    None => first = Some(*point),
                    Some(at) => one_point &= at == *point,
                }
            }
            end = end.saturating_add(1);
        }
        // not a repair: an index computation guarded against overflow, this reader's arithmetic.
        let contour = commands.get(start..end).unwrap_or_default();
        // A run of `h` alone names no point and is kept as the program stated it.
        if first.is_some() && one_point {
            dropped = true;
        } else {
            kept.extend(contour);
        }
        start = end.max(start.saturating_add(1));
    }
    if dropped { kept } else { path }
}

/// The glyphs a hint-reliant program's interpreter failed on, locked.
///
/// A poisoned lock is recovered rather than propagated: the record is only appended to and its
/// count of glyphs handed over only moved forward, so a
/// panic elsewhere leaves it as consistent as before, and [`outlines`] recovers the cache so too.
fn failed(lock: &std::sync::Mutex<Failures>) -> std::sync::MutexGuard<'_, Failures> {
    // not a repair: a poisoned lock is recovered, not a value of the file.
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Glyph `glyph` of an OpenType font's `CFF ` table, read as a bare program is, its points as the
/// Type 2 charstrings state them (ADR 7837): `skrifa`'s outline reader keeps them only in whole
/// units. `None` for a face with no such table; never hinted, the hint-reliant family being TrueType.
fn opentype_cff(
    font: &FontRef<'_>,
    glyph: u16,
    pen: &mut PathPen,
    kept: Option<&std::sync::Mutex<cff::Subfonts>>,
) -> Option<Result<bool, cff::CffError>> {
    // not a repair: a face with no `CFF ` table is a TrueType one, which `skrifa` draws.
    let table = font.cff().ok()?;
    // not a repair: with no `head`, the units per em are the ones the CFF program's own
    // `FontMatrix` states, which is what a bare program is read at.
    let units_per_em = font.head().ok().map(|head| head.units_per_em());
    Some(cff::draw_opentype(
        table.offset_data().as_bytes(),
        units_per_em,
        glyph,
        pen,
        kept,
    ))
}

/// A drawn glyph's path as [`LoadedFont::build_outline`] answers it.
///
/// A contour at one point states no edge, and a glyph's scan conversion is the font's own
/// (ADR 2330): see [`without_point_contours`]. A glyph left with no contour is the blank glyph
/// that method answers `None` for. §9.3.6 NOTE 2 makes a glyph's contour direction visible where
/// two glyphs overlap inside one clipping path, and a face this program chose has no direction the
/// document stated — so every `substituted` outline is wound the same way, and an embedded
/// program's is left exactly as its producer drew it.
fn finished(path: Path, substituted: bool) -> Option<Arc<Path>> {
    let path = without_point_contours(path);
    if path.is_empty() {
        return None;
    }
    if substituted {
        return Some(Arc::new(wound_counter_clockwise(path)));
    }
    Some(Arc::new(path))
}

#[cfg(test)]
mod tests {
    use super::without_point_contours;
    use pdf_render::{Path, PathCommand, Point};

    fn path(commands: &[PathCommand]) -> Path {
        let mut path = Path::new();
        for command in commands {
            path.push(*command);
        }
        path
    }

    fn square() -> [PathCommand; 5] {
        [
            PathCommand::MoveTo(Point::new(0.1, 0.1)),
            PathCommand::LineTo(Point::new(0.5, 0.1)),
            PathCommand::LineTo(Point::new(0.5, 0.5)),
            PathCommand::LineTo(Point::new(0.1, 0.5)),
            PathCommand::Close,
        ]
    }

    /// The shape corpus fonts carry inside ordinary letters: a move and a closepath after the
    /// last contour. It goes, and the letter's own contour stays exactly as drawn.
    #[test]
    fn a_contour_at_one_point_is_dropped_and_the_letter_kept() {
        let mut commands = square().to_vec();
        commands.push(PathCommand::MoveTo(Point::new(0.27, 0.53)));
        commands.push(PathCommand::Close);
        assert_eq!(without_point_contours(path(&commands)).commands(), square());
    }

    /// A curve of no length is a contour at one point too, and a glyph that is nothing else is
    /// left with no contour — the blank glyph `build_outline` answers `None` for.
    #[test]
    fn a_curve_of_no_length_is_a_point_and_a_glyph_of_only_that_is_blank() {
        let origin = Point::new(0.0, 0.0);
        let dot = path(&[
            PathCommand::MoveTo(origin),
            PathCommand::CurveTo(origin, origin, origin),
            PathCommand::Close,
        ]);
        assert!(without_point_contours(dot).is_empty());
    }

    /// A contour with an extent is not this rule's, even one with no area: it keeps §10.7.4's
    /// mark. And an outline with no contour at one point is returned as it was.
    #[test]
    fn a_contour_with_an_extent_is_kept() {
        let mut commands = square().to_vec();
        commands.push(PathCommand::MoveTo(Point::new(0.2, 0.7)));
        commands.push(PathCommand::LineTo(Point::new(0.6, 0.9)));
        commands.push(PathCommand::Close);
        assert_eq!(
            without_point_contours(path(&commands)).commands(),
            commands.as_slice()
        );
    }
}

/// Keeps one glyph's outline in `cache` unless that would take what it holds past `bound`, in
/// which case the outline is the caller's to draw and drop ([`super::MAX_OUTLINE_BYTES`], ADR
/// 4487). Answers the outline to draw and whether the cache holds it: where a second thread built
/// the same glyph meanwhile, that is the one it kept, so that a kept glyph is one allocation.
fn keep_outline(
    cache: &mut super::OutlineCache,
    placed: Placed,
    built: Result<Option<Arc<Path>>, OutlineRefused>,
    bound: usize,
) -> (Result<Option<Arc<Path>>, OutlineRefused>, bool) {
    if let Some(kept) = cache.glyphs.get(&placed) {
        return (kept.clone(), true);
    }
    let bytes = super::outline_entry_bytes(&built);
    let held = cache.bytes.saturating_add(bytes);
    if held > bound {
        return (built, false);
    }
    cache.bytes = held;
    cache.glyphs.insert(placed, built.clone());
    (built, true)
}

/// The outlines one page draws that their fonts had no room for, each once.
///
/// A font keeps [`super::MAX_OUTLINE_BYTES`] of outlines, and builds a glyph past that afresh each
/// time it is asked. A page's display list holds every outline it is given, so without this a glyph
/// shown a thousand times would be a thousand copies in the list. What this holds is what the list
/// holds, and the page that keeps it charges each outline to its own bound (ADR 10662).
#[derive(Debug, Clone, Default)]
pub struct OutlinesPast {
    /// By the font's address, with the font held so that no other can take that address.
    fonts: BTreeMap<usize, (Arc<LoadedFont>, KeptOutlines)>,
}

/// One font's outlines of [`OutlinesPast`].
type KeptOutlines = BTreeMap<Placed, Arc<Path>>;

impl OutlinesPast {
    /// The outline kept here for `placed` of `font`. Empty for nearly every page, which is the one
    /// comparison such a page pays.
    #[inline]
    fn of(&self, font: &Arc<LoadedFont>, placed: Placed) -> Option<Arc<Path>> {
        if self.fonts.is_empty() {
            return None;
        }
        let (_, glyphs) = self.fonts.get(&Arc::as_ptr(font).addr())?;
        glyphs.get(&placed).cloned()
    }

    /// Keeps `path` for `placed` of `font`.
    fn keep(&mut self, font: &Arc<LoadedFont>, placed: Placed, path: &Arc<Path>) {
        self.fonts
            .entry(Arc::as_ptr(font).addr())
            .or_insert_with(|| (Arc::clone(font), BTreeMap::new()))
            .1
            .insert(placed, Arc::clone(path));
    }

    /// Takes in what another part of the page kept; an outline both kept stays the one here.
    pub fn absorb(&mut self, other: Self) {
        for (address, (font, glyphs)) in other.fonts {
            let (_, own) = self
                .fonts
                .entry(address)
                .or_insert_with(|| (font, BTreeMap::new()));
            for (placed, path) in glyphs {
                own.entry(placed).or_insert(path);
            }
        }
    }
}

/// Why a TrueType glyph is not drawn whose description the program holds and nothing reads.
const GLYF_NOT_READ: &str = "the glyph's description in the glyf table could not be read";

/// The refusal of a glyph [`GLYF_NOT_READ`] is said of, narrower where the program states one: a
/// composite that includes itself describes no outline under Table 124's TrueType Reference Manual
/// (ADR 1411).
fn not_read(data: &[u8], glyph: u16) -> OutlineRefused {
    let closing = crate::sfnt::composite_cycle(data, glyph);
    OutlineRefused {
        glyph,
        reason: closing.map_or_else(
            || GLYF_NOT_READ.to_owned(),
            |closing| {
                format!(
                    "glyph {closing} is a composite glyph whose components include itself, which \
                     describes no outline (Table 124)"
                )
            },
        ),
        drawn_as_notdef: false,
        states_no_outline: closing.is_some(),
    }
}

/// Whether `font` holds TrueType outlines and counts `glyph` among its glyphs.
fn holds_a_place_for(font: &FontRef<'_>, glyph: u16) -> bool {
    use skrifa::raw::TableProvider as _;
    font.glyf().is_ok()
        && font.loca(None).is_ok()
        && font.maxp().is_ok_and(|maxp| glyph < maxp.num_glyphs())
}

#[cfg(test)]
mod outline_bound_tests {
    use super::{Face, LoadedFont, Path, Placed, keep_outline};
    use crate::cmap::Code;
    use crate::fixture::font_dictionary;
    use pdf_render::{PathCommand, Point};
    use std::sync::Arc;

    /// Review 2492's U05: a font keeps outlines up to its byte bound and no further, and the
    /// count is the bytes of what it kept. A glyph past the bound is the caller's to draw.
    #[test]
    fn outlines_past_the_per_font_bound_are_drawn_and_not_kept() {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        for step in 0..1000_u16 {
            path.push(PathCommand::LineTo(Point::new(f32::from(step), 1.0)));
        }
        let built = Ok(Some(Arc::new(path)));
        let each = super::super::outline_entry_bytes(&built);
        let mut cache = super::super::OutlineCache::default();
        for glyph in 0..10_u16 {
            let placed = Placed {
                face: Face::Own,
                glyph,
            };
            let (_, kept) = keep_outline(&mut cache, placed, built.clone(), each * 3);
            assert_eq!(kept, glyph < 3, "glyph {glyph}");
        }
        assert_eq!(cache.glyphs.len(), 3, "three fit under the bound");
        assert_eq!(cache.bytes, each * 3, "and the count is theirs");
    }

    /// 3423-C04: a glyph its font has no room for is one outline for the page that shows it, and
    /// what a page hands back is the glyph's own whichever page asks.
    #[test]
    fn a_page_keeps_one_outline_of_a_glyph_its_font_has_no_room_for() {
        let (document, dict) = font_dictionary("/BaseFont /Helvetica");
        let font =
            Arc::new(LoadedFont::load(&document, &dict, "F1").expect("a standard font loads"));
        let [a, b] = b"AB".map(Code::single_byte);
        let kept = font.outline(a).expect("an A");
        super::outlines(&font.outlines).bytes = super::super::MAX_OUTLINE_BYTES;

        let mut past = super::OutlinesPast::default();
        let first = font.outline_on_a_page(b, &mut past).expect("a B");
        let again = font.outline_on_a_page(b, &mut past).expect("a B again");
        assert!(Arc::ptr_eq(&first, &again), "one outline for the page");
        let other = font
            .outline_on_a_page(b, &mut super::OutlinesPast::default())
            .expect("another page's B");
        assert!(
            !Arc::ptr_eq(&first, &other),
            "the control: the font kept none"
        );
        assert_eq!(first, other);
        let of_the_font = font.outline_on_a_page(a, &mut past).expect("an A");
        assert!(
            Arc::ptr_eq(&kept, &of_the_font),
            "what the font keeps is its own"
        );
    }

    /// The control, on a real font: drawing glyphs grows what the font reports it holds by what it
    /// kept, and the resident figure carries the program and the outlines both (ADR 4487).
    #[test]
    fn drawn_outlines_are_counted_in_what_a_font_holds() {
        let (document, dict) = font_dictionary("/BaseFont /Helvetica");
        let font = LoadedFont::load(&document, &dict, "F1").expect("a standard font loads");
        let before = font.resident_bytes();
        assert_eq!(font.outline_bytes(), 0, "nothing drawn, nothing kept");
        assert!(before >= font.program_bytes(), "the program is held");
        for code in b'A'..=b'Z' {
            let _ = font.outline(Code::single_byte(code));
        }
        let kept = font.outline_bytes();
        assert!(kept > 0, "twenty-six outlines are kept");
        assert_eq!(font.resident_bytes(), before + kept);
    }
}
