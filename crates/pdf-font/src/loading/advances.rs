//! Widths, vertical displacements and pair kerning: what a code advances the pen by, in the
//! document's terms (§9.7.4) and in the program's.

use super::{CodeMapping, LoadedFont, NOTDEF_GLYPH};
use crate::cmap::Code;
use crate::metrics;
use crate::program::Program;
use std::sync::Arc;

impl LoadedFont {
    /// Returns a code's advance width in text-space units, where one em is 1.0.
    ///
    /// A simple font's `/Widths` is indexed by character code; a composite font's `/W` is
    /// indexed by CID (§9.7.4.3), so the code goes through the `CMap` first. A code the `CMap`
    /// does not define takes CID 0's width, because CID 0's glyph is what §9.7.6.3 says is
    /// drawn.
    #[must_use]
    pub fn advance(&self, code: Code) -> f32 {
        // not a repair: ISO 32000-2 Table 120 (/MissingWidth) and Table 115 (/DW) give a code or
        // CID outside the width array the default width.
        self.widths
            .get(self.selector(code))
            .unwrap_or(self.default_width)
            / 1000.0
    }

    /// Whether [`Self::advance`] for `code` is the drawn program's `.notdef` advance: the font is
    /// one of ISO 32000-2 §9.6.2.2's fourteen stated by name alone, and `code` names a glyph
    /// neither the published metrics nor that program hold, so §9.6.5.2 substitutes `.notdef`
    /// for it and the width is that glyph's (ADR 2942), or the encoding assigns `code` no
    /// character and its slot names `.notdef` (ADR 2948).
    ///
    /// A converter that draws such a code from a face holding the glyph by name is the caller:
    /// that face's own glyph is what its file shows, and §9.2.4 makes the glyph shown the one
    /// whose width positions the next.
    #[must_use]
    pub fn advanced_by_notdef(&self, code: Code) -> bool {
        self.notdef_advanced.contains(code.value())
    }

    /// The advance the *embedded font program* states for a code, in the units
    /// [`Self::advance`] answers in: one em is 1.0.
    ///
    /// The two are the two halves of ISO 32000-2 §9.6.2.1's Table 109 —
    ///
    /// > These widths shall be consistent with the actual widths given in the font program.
    ///
    /// — and [`Self::advance`] is the *document's* half: it resolves `/Widths` or `/W`, because
    /// that is what a page is laid out by and what a renderer must obey. This is the other
    /// half, read out of the program's `hmtx` record, a Type 2 charstring's leading width
    /// operand or a Type 1 charstring's `hsbw` or `sbw`, so that a caller comparing the two is comparing two statements rather than one with
    /// itself.
    ///
    /// It exists for the callers that have to make exactly that comparison: ISO 19005-2 section
    /// 6.2.11.5 and ISO 19005-4 section 6.2.10.5 require the two to agree to within a thousandth of
    /// a text-space unit, and `pdf-model/tests/composite_fonts.rs` asks the same question of the
    /// corpus by reading `hmtx` by hand. A conformance check reading it a second time would have
    /// been a second font reader in a crate whose whole design says it has none.
    ///
    /// # `None` is an answer about this reader, never about the file
    ///
    /// Every refusal below exists so that a caller reporting a disagreement is reporting the
    /// producer's, and each one is a way this could otherwise accuse a sound file:
    ///
    /// - **A substituted font.** The advances would be the stand-in face's, which is a fact
    ///   about this machine ([`Self::is_substituted`]).
    /// - **A repaired CID-keyed CFF.** [`Self::repair_shortfall`] says what was done: the Font
    ///   DICTs that could not be read were replaced by empty ones, and a Type 2 charstring's
    ///   advance is decided by its Private DICT's `defaultWidthX` and `nominalWidthX` — so the
    ///   number that came back would be this crate's rather than the program's.
    /// - **A Type 1 charstring that states no width, or that the evaluator refuses.** The error
    ///   is a fact about this reader's evaluation of one glyph, so it declines that glyph rather
    ///   than naming the file; the font's drawing meets the same charstring and says so there.
    /// - **A code that reaches no glyph, or reaches `.notdef`.** §9.7.6.3's CID-0 fallback and
    ///   §9.6.5.2's `.notdef` substitution are what happens when the font is *drawn*; here they
    ///   are not applied, and a code the tables send to glyph 0 outright is declined for the
    ///   same reason `crate::metrics`'s substitute scale declines it — that glyph is what a
    ///   character the program does not have resolves to, so its advance is a statement about
    ///   absence rather than about this code. **Except a code whose encoding selects `.notdef`
    ///   by name** — a Type 1 program's own fill among them, and in a bare CFF a `/Differences`
    ///   entry naming it: that glyph is the one the encoding names, and its width is answered
    ///   (`Self::named_notdef`, ADRs 6678 and 7109).
    ///
    /// A Type 3 font never reaches this method at all — [`Self::load`] refuses one with
    /// [`FontError::Type3`], its glyphs being content streams rather than a program.
    ///
    /// [`FontError::Type3`]: crate::FontError::Type3
    #[must_use]
    pub fn program_advance(&self, code: Code) -> Option<f32> {
        let glyph = self
            .program_glyph(code)
            .or_else(|| self.named_notdef(code))?;
        // The kept parse rather than a second one per code: `type1::Program` says why a Type 1
        // program is parsed once, and `metrics` has only the bytes.
        let advance = match &self.type1 {
            // not a repair: a decline — this method's `None`, documented above; the drawing
            //   route meets the same program and says what it could not read.
            Some(program) => program.horizontal_advance(glyph).ok().flatten()?,
            None => metrics::program_advance(self.program, &self.data, glyph)?,
        };
        self.in_ems(advance)
    }

    /// The advance an `OpenType` program's `CFF ` table states for a code, in the units
    /// [`Self::advance`] answers in: one em is 1.0.
    ///
    /// **The program's second statement of the same advance.** An `OpenType` program with
    /// PostScript outlines states each glyph's advance in `hmtx`, which [`Self::program_advance`]
    /// reads, and again as the width of the glyph's Type 2 charstring in the `CFF ` table. ISO
    /// 19005-2 section 6.2.11.5 and ISO 19005-4 section 6.2.10.5 ask the font program to agree with
    /// the dictionary without saying which statement is the program's, so a caller holding a
    /// file to them asks both.
    ///
    /// `None` for a program with no `CFF ` table — a `glyf` sfnt, whose `hmtx` is its only
    /// statement, and a bare CFF or Type 1 program, whose charstrings [`Self::program_advance`]
    /// already reads — and for every refusal [`Self::program_advance`] lists, for the same
    /// reasons.
    #[must_use]
    pub fn program_charstring_advance(&self, code: Code) -> Option<f32> {
        if self.type1.is_some() {
            return None;
        }
        let glyph = self.program_glyph(code)?;
        metrics::program_charstring_advance(self.program, &self.data, glyph)
    }

    /// The vertical displacement the *embedded font program* states for a code, in the units
    /// [`Self::vertical_metrics`] answers in and with its sign convention: downward is negative.
    ///
    /// The program-side counterpart of the first number [`Self::vertical_metrics`] returns. That
    /// method resolves §9.7.4.3's `/DW2` and `/W2`, which are the *`CIDFont` dictionary's*
    /// statement of `w1`; this reads OpenType's `vmtx`, which is the program's. ISO 19005-4 section
    /// 6.2.10.5 requires the two to agree where the program states them at all, and there is no way
    /// to ask that question of one number.
    ///
    /// `None` where the program states nothing — which is the common case, since a face never
    /// meant to be set vertically carries no `vmtx` — and for every refusal
    /// [`Self::program_advance`] lists, for the same reasons. It is deliberately *not* gated on
    /// [`Self::is_vertical`]: whether the file shows the font in writing mode 1 is the caller's
    /// question, and this answers only what the program says.
    #[must_use]
    pub fn program_vertical_advance(&self, code: Code) -> Option<f32> {
        let glyph = self.program_glyph(code)?;
        let height = metrics::program_advance_height(self.program, &self.data, glyph)?;
        // `vmtx` states a distance and §9.7.4.3 states a displacement, which for writing mode 1
        // runs down the page; the sign is PDF's convention rather than the table's.
        self.in_ems(-height)
    }

    /// One of the program's own units as a fraction of the em, for the two advance methods above.
    ///
    /// `None` for a program stating no em square, which no reader here produces and which would
    /// otherwise divide by zero.
    fn in_ems(&self, units: f32) -> Option<f32> {
        (self.units_per_em > 0.0).then(|| units / self.units_per_em)
    }

    /// Whether this font is shown in §9.2.4's writing mode 1, one glyph below the next.
    ///
    /// Set by the `CMap`'s `/WMode` (§9.7.5.1) and available only to a composite font, which
    /// is the clause's own restriction: "this feature is available only for composite fonts".
    #[must_use]
    pub fn is_vertical(&self) -> bool {
        self.vertical.is_some()
    }

    /// §9.7.4.3's vertical displacement `w1` and position vector `v`, in text-space units.
    ///
    /// `w1`'s horizontal component is 0 and `v` is the offset from the horizontal origin to
    /// the vertical one — so a glyph drawn in writing mode 1 is placed at `-v` from the
    /// current text position, and the position then moves by `w1`.
    ///
    /// Returns the horizontal metrics' degenerate form — no displacement, no offset — for a
    /// font in writing mode 0, so a caller that asks without checking gets a glyph that does
    /// not move rather than one that moves wrongly.
    #[must_use]
    pub fn vertical_metrics(&self, code: Code) -> ([f32; 2], [f32; 2]) {
        let Some(vertical) = self.vertical.as_ref() else {
            return ([0.0, 0.0], [0.0, 0.0]);
        };
        let cid = self.selector(code);
        // not a repair: ISO 32000-2 Table 115 (/DW) defaults a CID without a /W entry to the
        // default width.
        let width = self.widths.get(cid).unwrap_or(self.default_width);
        let (displacement, position) = vertical.metrics(cid, width);
        (
            [displacement[0] / 1000.0, displacement[1] / 1000.0],
            [position[0] / 1000.0, position[1] / 1000.0],
        )
    }

    /// The pair kerning the document's own program states, for XFA 3.3 chapter 27's
    /// `kerning-mode:pair` (ADR 1682): `GPOS`'s `kern` feature, or the legacy `kern` table.
    ///
    /// Read on request rather than at load, because only a run asking for pair kerning needs it.
    ///
    /// # Errors
    ///
    /// [`crate::pairs::NoPairs::NotTheDocuments`] for a substituted font, whose pairs would be
    /// the stand-in's, unless it is one of §9.6.2.2's fourteen by name, which is kerned by the
    /// pairs Adobe published for the face (ADR 1916); [`crate::pairs::NoPairs::NoPairData`] for a
    /// bare CFF or Type 1 program, which carries neither table; and the reader's own refusals
    /// otherwise.
    pub fn pairs(&self) -> Result<crate::pairs::Pairs, crate::pairs::NoPairs> {
        if self.substituted {
            return self
                .resemblance
                .as_ref()
                .and_then(|resemblance| resemblance.published_pairs.clone())
                .ok_or(crate::pairs::NoPairs::NotTheDocuments);
        }
        if self.program != Program::Sfnt {
            return Err(crate::pairs::NoPairs::NoPairData);
        }
        crate::pairs::Pairs::read(Arc::clone(&self.data), self.units_per_em)
    }

    /// The pairs Adobe published for the standard face a substituted font's request resembles
    /// ([`crate::SuppliedWidths::standard`]), where every advance a pair of them would stand
    /// beside is that face's AFM file's own, so that the file's `KPX` pairs complete the metrics
    /// the run already has rather than put another typeface's numbers beside the document's.
    ///
    /// - **A substitute stating no `/Widths`** and not one of §9.6.2.2's fourteen by name is set
    ///   with that file's widths or the drawn glyph's (ADR 2898), and answers (ADR 8550).
    /// - **A simple substitute whose `/Widths` the document states** answers where each code
    ///   selecting a glyph a pair of the face names is set at the face's published width for it,
    ///   to the thousandth of an em the file states it in (`set_at_published_widths`, ADR
    ///   8597). §9.2.4 makes those widths the document typeface's ("These widths shall be
    ///   consistent with the actual widths given in the font program"), and a pair is stated
    ///   against its own file's advances: where they are the same numbers the run is the one
    ///   ADR 8550 kerns, and where one differs the pair would stand beside an advance it was not
    ///   stated for.
    ///
    /// `None` for every other font: one the document embeds, a composite one, one of the fourteen
    /// by name, which [`Self::pairs`] answers, a face whose file states no pairs, and a stated
    /// substitute whose widths depart from the face's. Whether a caller may kern a stand-in at
    /// all is its own question: XFA 3.3's page 58 makes the substitute the font a template's text
    /// is set in (ADR 8550), and an annotation's rich text keeps ADR 1916's narrower reading.
    #[must_use]
    pub fn stand_in_pairs(&self) -> Option<crate::pairs::Pairs> {
        let resemblance = self.resemblance.as_ref()?;
        if !self.substituted || resemblance.published_pairs.is_some() {
            return None;
        }
        let standard = resemblance.face;
        let pairs = crate::pairs::Pairs::published(standard.name())?;
        if self.supplied_widths.is_some() || self.set_at_published_widths(standard, &pairs) {
            Some(pairs)
        } else {
            None
        }
    }

    /// Whether every code this simple font selects a glyph by, where a pair of `pairs` names that
    /// glyph and `standard` publishes its width, advances by that width (ADR 8597).
    ///
    /// The comparison is to the thousandth of an em, a choice: it is the unit every AFM metric is
    /// stated in, and §9.2.4's note 3 says a `/Widths` array converted from a TrueType program's
    /// units may differ from the program by its rounding, so a stated width that rounds to the
    /// published one states the same advance at the precision the published file has. A code
    /// selecting a glyph no pair names is not asked: no pair stands beside its advance.
    fn set_at_published_widths(
        &self,
        standard: crate::standard_metrics::StandardFont,
        pairs: &crate::pairs::Pairs,
    ) -> bool {
        // A composite font selects by CID (§9.7.4.2), and a published pair reaches none of its
        // glyphs: it is not set at published widths, and is not kerned by them.
        let Some(selected) = self.glyph_names.as_ref() else {
            return false;
        };
        selected
            .names
            .iter()
            .zip(0_u8..=u8::MAX)
            .all(|(name, code)| {
                if !pairs.names_published_glyph(name) {
                    return true;
                }
                standard.width(name).is_none_or(|published| {
                    (self.advance(Code::single_byte(code)) * 1000.0 - published).abs() < 0.5
                })
            })
    }

    /// The adjustments [`Self::pairs`] gives a run of this font's codes, in logical order;
    /// `scripts` gives, per code, the script its character resolves to
    /// ([`crate::pairs::scripts`]), which selects the program's script table, `language` the
    /// run's natural language, which selects the table's language system
    /// ([`crate::pairs::Language`]), and `right_to_left` whether each code reads right to left. A
    /// code reaching no glyph of the program, or its `.notdef`, pairs with nothing; for one of
    /// the fourteen, a code is asked about by the glyph name it selects (§9.6.5), which is what a
    /// published pair names.
    #[must_use]
    pub fn pair_adjustments(
        &self,
        pairs: &crate::pairs::Pairs,
        codes: &[Code],
        scripts: &[crate::pairs::Script],
        language: crate::pairs::Language,
        right_to_left: &[bool],
    ) -> crate::pairs::Adjusted {
        let glyphs: Vec<Option<u16>> = if pairs.by_glyph_name() {
            codes
                .iter()
                .map(|code| {
                    self.selected_glyph_name(*code)
                        .and_then(crate::pairs::Pairs::published_glyph)
                })
                .collect()
        } else {
            codes.iter().map(|code| self.pair_glyph(*code)).collect()
        };
        pairs.adjust(&glyphs, scripts, language, right_to_left)
    }

    /// The program glyph a code reaches for pair kerning: [`Self::program_glyph`]'s mapping,
    /// without its refusal of a repaired CID-keyed CFF, whose glyph indices the repair leaves as
    /// they were.
    fn pair_glyph(&self, code: Code) -> Option<u16> {
        let glyph = match &self.mapping {
            // not a repair: a width conversion that declines where the value does not fit; nothing
            // is substituted.
            CodeMapping::Named(table) => *table.get(usize::try_from(code.value()).ok()?)?,
            CodeMapping::Composite { cmap, glyphs } => {
                cmap.cid(code).and_then(|cid| glyphs.glyph(cid))
            }
            CodeMapping::Substituted { .. } | CodeMapping::MetricsOnly { .. } => None,
        }?;
        (glyph != NOTDEF_GLYPH).then_some(glyph)
    }
}
