//! Text under a redaction region: the font a `Tf` selected, the codes of a string, and the
//! rewrite of a showing operator that deletes the codes meeting the region, ISO 32000-2 §9.4.3,
//! §9.7.6.2 and §12.5.6.23.
//!
//! The code is the unit of removal. This module splits a string into codes by the font's
//! own rule, tests each code's placed quadrilateral against the region, deletes those that meet
//! it and restores their advance as a `TJ` adjustment so the surviving text does not slide. The
//! walk is held to the interpreter by a count of placed codes ([`super::Walk::quad_at`]).

use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::ObjectId;
use pdf_syntax::object::{Dictionary, Name, Object};
use std::sync::Arc;

use super::{
    ArrayElement, Codes, CompositeCodes, Operand, Type3Marks, Walk, bbox_of_points, linear,
    mapping, narrow, overlaps, plain_numbers, split_codes, write_number, write_pdf_string,
};

/// Which font a `Tf` selected, for [`Walk::fonts_read`]: its object where `/Resources /Font`
/// names one, otherwise the resource scope it was written in; each with the name the content
/// used.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum FontKey {
    /// A font named by reference.
    Object(ObjectId, Vec<u8>),
    /// A font written directly in the resource dictionary of [`Walk::scope`]'s number.
    Direct(u64, Vec<u8>),
}

/// §9.3.6 Table 104's modes that fill the glyphs, and those that stroke them.
const FILLING_MODES: [f64; 4] = [0.0, 2.0, 4.0, 6.0];
const STROKING_MODES: [f64; 4] = [1.0, 2.0, 5.0, 6.0];
/// §9.3.6's modes in which a Type 3 font's glyph descriptions are not rendered.
const UNSEEN_MODES: [f64; 2] = [3.0, 7.0];
/// §9.3.6 Table 104's modes that add the glyphs to the path for clipping.
const CLIPPING_MODES: [f64; 4] = [4.0, 5.0, 6.0, 7.0];

impl Walk<'_> {
    /// `Tf`: reads the font and settles how many bytes one of its codes is (§9.6, §9.7.5).
    pub(super) fn select_font(&mut self, operands: &[(Operand, usize)]) -> Result<(), String> {
        let name = operands.iter().find_map(|(operand, _)| match operand {
            Operand::Name(bytes) => Some(bytes.clone()),
            _ => None,
        });
        let size = plain_numbers(operands).last().copied();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "§9.3.1 text font size is a coordinate, far inside f32"
        )]
        {
            self.font_size = size.unwrap_or(0.0) as f32;
        }
        self.codes = match &name {
            Some(name) => Some(self.remembered_font_codes(name)?),
            None => None,
        };
        self.font = name.and_then(|name| {
            self.document
                .get_key(&self.resources, "Font")
                .as_dict()
                .and_then(|fonts| fonts.get_by_name(&Name::new(name.as_slice())))
                .and_then(Object::as_reference)
        });
        Ok(())
    }

    /// Whether the glyphs of the current font show the fill colour, and whether the stroking one.
    ///
    /// Table 104's mode says so of an outline. §9.3.6 has a Type 3 font's text "rendered using the
    /// glyph descriptions in the Type 3 font" in every mode but 3 and 7, and a description fills
    /// and strokes as its own operators say, so there both are shown (ADR 9960).
    fn glyphs_show(&self) -> (bool, bool) {
        if matches!(self.codes, Some(Codes::Type3(_))) {
            let is_seen = !UNSEEN_MODES.contains(&self.text_mode);
            return (is_seen, is_seen);
        }
        (
            FILLING_MODES.contains(&self.text_mode),
            STROKING_MODES.contains(&self.text_mode),
        )
    }

    /// Removed glyphs drawn in a pattern colour showed the pattern's marks under the region, so
    /// the pattern is answered as a painted path's is (ADR 3963): a tiling pattern's cell is
    /// entered at the tiles the glyphs meet, or the page refused by name (ADR 3946), and a
    /// shading pattern's located data is destroyed (ADR 1363). `marks` is the removed glyphs'
    /// box in the display list's space, widened by the line's reach where §9.3.6's mode strokes; no
    /// rectangle of it is certain to be painted, since a glyph is not one.
    fn removed_glyphs_painted(&mut self, marks: [f32; 4]) -> Result<(), String> {
        let (fills, strokes) = self.glyphs_show();
        if fills && let Some(selected) = self.graphics.fill_pattern.clone() {
            self.pattern_admits_a_cut(&selected, marks, &[])?;
        }
        if strokes && let Some(selected) = self.graphics.stroke_pattern.clone() {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a line width carried into device space is a page coordinate, inside f32"
            )]
            let reach = (self.graphics.stroke_reach() * mapping(self.ctm).norm()) as f32;
            let widened = [
                marks[0] - reach,
                marks[1] - reach,
                marks[2] + reach,
                marks[3] + reach,
            ];
            self.pattern_admits_a_cut(&selected, widened, &[])?;
        }
        Ok(())
    }

    /// Records that a code was shown in the current font, inside a region or outside every one,
    /// so that a font only the region used is known (2324-D11, ADR 3962). `marks` is the code's box.
    fn shown_in_font(&mut self, inside: bool, marks: [f32; 4]) {
        // A code kept outside every region shows the pattern its glyphs are painted in as the
        // producer wrote it (2391-Y05).
        if !inside {
            let (fills, strokes) = self.glyphs_show();
            if fills && let Some(selected) = self.graphics.fill_pattern.clone() {
                self.pattern_drawn_unasked(&selected, marks);
            }
            if strokes && let Some(selected) = self.graphics.stroke_pattern.clone() {
                self.pattern_drawn_unasked(&selected, marks);
            }
        }
        if let Some(font) = self.font {
            if inside {
                self.fonts_inside.insert(font);
            } else if self.fonts_outside.insert(font) && matches!(self.codes, Some(Codes::Type3(_)))
            {
                // Its descriptions are streams of their own, and draw what its resources hold.
                self.drawn_unread(&Object::Reference(font));
            }
        }
    }

    /// [`Self::font_codes`], read once per font per walk (ADR 8830).
    ///
    /// A font written as a reference is the same font wherever its object is named, so its key is
    /// the object; one written directly in a resource dictionary is the same font only while that
    /// dictionary is in force, so its key is the scope ([`Walk::scope`]). The name is in both keys
    /// because the refusals and the Type 3 reading say the name the content used. A refusal is
    /// not remembered: it refuses the page, so it is read once either way.
    fn remembered_font_codes(&mut self, name: &[u8]) -> Result<Codes, String> {
        let entry = self
            .document
            .get_key(&self.resources, "Font")
            .as_dict()
            .and_then(|fonts| fonts.get_by_name(&Name::new(name)))
            .and_then(Object::as_reference);
        let key = match entry {
            Some(id) => FontKey::Object(id, name.to_vec()),
            None => FontKey::Direct(self.scope, name.to_vec()),
        };
        if let Some(codes) = self.fonts_read.get(&key) {
            return Ok(codes.clone());
        }
        self.font_readings = self.font_readings.saturating_add(1);
        let codes = self.named_font_codes(name)?;
        // One written in the resources has no object to be known by where a code is shown.
        if entry.is_none()
            && matches!(codes, Codes::Type3(_))
            && let Some(font) = self.named_entry("Font", name)
        {
            self.drawn_unread(&font);
        }
        self.fonts_read.insert(key, codes.clone());
        Ok(codes)
    }

    /// §8.4.5's Table 57 `/Font` in a graphics state dictionary, `[font size]`: "These two objects
    /// correspond to the operands of the Tf operator", so it selects a font as [`Self::select_font`]
    /// does, by its object rather than a name. An entry that is not that array leaves the font in
    /// force, as the interpreter leaves it.
    pub(super) fn select_state_font(&mut self, state: &Dictionary) -> Result<(), String> {
        let entry = self.document.get_key(state, "Font");
        let Some([Object::Reference(id), size, ..]) = entry.as_array() else {
            return Ok(());
        };
        let Some(size) = self.document.resolve(size).as_number() else {
            return Ok(());
        };
        self.font_size = narrow(size);
        self.font = Some(*id);
        let shown = format!("object {}", id.number).into_bytes();
        let key = FontKey::Object(*id, shown.clone());
        self.codes = if let Some(codes) = self.fonts_read.get(&key) {
            Some(codes.clone())
        } else {
            self.font_readings = self.font_readings.saturating_add(1);
            // Text shown in an object that is no font is refused where it is shown.
            let codes = match self.document.get(*id).as_dict() {
                Some(font) => Some(self.font_codes(font, &shown)?),
                None => None,
            };
            if let Some(codes) = &codes {
                self.fonts_read.insert(key, codes.clone());
            }
            codes
        };
        Ok(())
    }

    /// [`Self::font_codes`] of the font the stream's resources name `name`.
    fn named_font_codes(&self, name: &[u8]) -> Result<Codes, String> {
        let fonts = self.document.get_key(&self.resources, "Font");
        let font = fonts
            .as_dict()
            .and_then(|fonts| fonts.get_by_name(&Name::new(name)))
            .map(|entry| self.document.resolve(entry));
        let Some(font) = font.as_ref().and_then(Object::as_dict) else {
            return Err(format!(
                "the content shows /{} which /Resources /Font does not define; the page is \
                 refused rather than guess a code width",
                String::from_utf8_lossy(name)
            ));
        };
        self.font_codes(font, name)
    }

    /// How a font's codes are read, or a refusal for a font the walk will not cut; `name` is how
    /// the content selected it.
    fn font_codes(&self, font: &Dictionary, name: &[u8]) -> Result<Codes, String> {
        let subtype = self
            .document
            .get_key(font, "Subtype")
            .as_name()
            .map_or_default(|name| name.as_bytes().to_vec());
        match subtype.as_slice() {
            b"Type1" | b"TrueType" | b"MMType1" => Ok(Codes::Simple),
            b"Type3" => self.type3_codes(font, name),
            b"Type0" => self.composite_codes(font, name),
            other => Err(format!(
                "the content shows a /{} font, whose code width this walk does not settle; the \
                 page is refused",
                String::from_utf8_lossy(other)
            )),
        }
    }

    /// A Type 3 font's codes (§9.6.4), with what locates each glyph's marks.
    fn type3_codes(&self, font: &Dictionary, name: &[u8]) -> Result<Codes, String> {
        let shown = String::from_utf8_lossy(name);
        let read =
            pdf_model::type3::Type3Font::read(self.document, font, &shown).map_err(|error| {
                format!(
                    "§9.6.4: the Type 3 font /{shown} cannot be read ({error}); the page is refused"
                )
            })?;
        let font_box = super::stated::leading_box(self.document, font, "FontBBox")
            .map(|values| values.map(f64::from))
            .filter(|values| values.iter().any(|value| *value != 0.0))
            .map(|[llx, lly, urx, ury]| [llx.min(urx), lly.min(ury), llx.max(urx), lly.max(ury)]);
        Ok(Codes::Type3(Arc::new(Type3Marks {
            font: read,
            font_box,
            known: std::sync::Mutex::default(),
        })))
    }

    /// A Type 0 font's codes, as its `CMap`'s codespace ranges delimit them (§9.7.6.2).
    ///
    /// The `CMap` is resolved by the same function the font loader uses, so a predefined name, an
    /// embedded stream and its `/UseCMap` chain are all read one way. A vertical `CMap` carries the
    /// descendant's §9.7.4.3 displacements with it, because in writing mode 1 the gap a removal
    /// leaves is §9.4.4's `ty` ([`CompositeCodes::vertical`]).
    fn composite_codes(&self, font: &Dictionary, name: &[u8]) -> Result<Codes, String> {
        let shown = String::from_utf8_lossy(name);
        let cmap = pdf_font::composite_cmap(self.document, font, &shown).map_err(|error| {
            format!(
                "§9.7.6.2: the composite font /{shown}'s CMap cannot be resolved ({error}), so \
                 how many bytes each of its codes takes is unknown; the page is refused"
            )
        })?;
        let vertical = if cmap.wmode() == 0 {
            None
        } else {
            Some(
                pdf_font::VerticalDisplacements::of_composite(self.document, font).ok_or_else(
                    || {
                        format!(
                            "§9.7.4.3: the composite font /{shown} writes vertically and names no \
                             descendant CIDFont to state its vertical displacements; the page is \
                             refused"
                        )
                    },
                )?,
            )
        };
        Ok(Codes::Composite(Arc::new(CompositeCodes {
            cmap,
            vertical,
        })))
    }

    /// `Tj`/`'`: one string. `'` (§9.4.3) is `T*` then a show, which does not move the text
    /// matrix's linear part, so its rewriting is the same as `Tj`'s but keeps the line advance.
    pub(super) fn show_one(
        &mut self,
        operands: &[(Operand, usize)],
        keyword: &[u8],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some((bytes, start)) = operands.iter().find_map(|(operand, start)| match operand {
            Operand::Str(bytes) => Some((bytes.clone(), *start)),
            _ => None,
        }) else {
            return Ok(());
        };
        let elements = [ArrayElement::Str(bytes)];
        if let Some(inner) = self.rewrite_show(&elements)? {
            let prefix = if keyword == b"'" { "T* " } else { "" };
            let replacement = format!("{prefix}{inner} TJ").into_bytes();
            let end = keyword_start.saturating_add(keyword.len());
            self.edits.push((start, end, replacement));
        }
        Ok(())
    }

    /// `"` (§9.4.3): `aw ac string "`, which Table 107 makes the same as `aw Tw`, `ac Tc` and
    /// `string '`. With a code removed it is written out as those, `'` itself as `T*` and a `TJ`.
    pub(super) fn show_quote(
        &mut self,
        operands: &[(Operand, usize)],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some((bytes, string_start)) =
            operands.iter().find_map(|(operand, start)| match operand {
                Operand::Str(bytes) => Some((bytes.clone(), *start)),
                _ => None,
            })
        else {
            return Ok(());
        };
        // The two spacings are `Tw`'s and `Tc`'s and outlast the string (Table 107).
        let numbers = plain_numbers(operands);
        let spacings = match numbers.as_slice() {
            [word, character, ..] => Some((*word, *character)),
            _ => None,
        };
        if let Some((word, character)) = spacings {
            self.word_spacing = narrow(word);
            self.char_spacing = narrow(character);
        }
        let elements = [ArrayElement::Str(bytes)];
        let Some(inner) = self.rewrite_show(&elements)? else {
            return Ok(());
        };
        let mut replacement = String::new();
        let mut start = string_start;
        if let Some((word, character)) = spacings {
            start = operands.first().map_or(start, |(_, first)| *first);
            write_number(&mut replacement, word);
            replacement.push_str(" Tw");
            write_number(&mut replacement, character);
            replacement.push_str(" Tc ");
        }
        replacement.push_str("T* ");
        replacement.push_str(&inner);
        replacement.push_str(" TJ");
        let end = keyword_start.saturating_add(1);
        self.edits.push((start, end, replacement.into_bytes()));
        Ok(())
    }

    /// `TJ` (§9.4.3): an array of strings and adjustments, the last before the operator (§7.8.2).
    pub(super) fn show_array(
        &mut self,
        operands: &[(Operand, usize)],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some((elements, start)) =
            operands
                .iter()
                .rev()
                .find_map(|(operand, start)| match operand {
                    Operand::Array(elements) => Some((elements, *start)),
                    _ => None,
                })
        else {
            return Ok(());
        };
        if let Some(inner) = self.rewrite_show(elements)? {
            let replacement = format!("{inner} TJ").into_bytes();
            let end = keyword_start.saturating_add(2);
            self.edits.push((start, end, replacement));
        }
        Ok(())
    }

    /// Whether text shown now joins the clipping path its `ET` sets.
    ///
    /// §9.3.6 of a Type 3 font: "If text rendering mode is set to a value of 4, 5, 6 or 7, nothing
    /// shall be added to the clipping path."
    pub(super) fn adds_to_the_clip(&self) -> bool {
        CLIPPING_MODES.contains(&self.text_mode) && !matches!(self.codes, Some(Codes::Type3(_)))
    }

    /// Rewrites a show operator's elements, deleting the codes that meet the region and
    /// restoring their advance as adjustments. `None` means nothing was removed, so the source
    /// bytes are left untouched (the "outside byte-identical" guarantee).
    fn rewrite_show(&mut self, elements: &[ArrayElement]) -> Result<Option<String>, String> {
        let codes = self.require_codes()?;
        let scale = self.advance_scale();
        let refusal = if self.font_size == 0.0 || self.horizontal == 0.0 {
            Some(
                "§9.4.4: text drawn at a zero size or horizontal scale meets the region; the \
                 page is refused rather than adjust an advance that cannot be expressed"
                    .to_owned(),
            )
        } else if !(scale.is_finite() && scale > 0.0) {
            Some(
                "§9.4.4: the text-rendering matrix is degenerate where a glyph is removed; the \
                 page is refused"
                    .to_owned(),
            )
        } else if self.adds_to_the_clip() {
            // A removed code takes its outline out of the clipping path ET sets, and with every
            // one gone "no clipping shall occur": what the glyphs clipped away would be drawn.
            // Restating the clip without the glyphs would be a clip this program composes, so the
            // page is refused by name (2324-D17, ADR 9424).
            Some(
                "§9.3.6: text shown in a clipping mode (Tr 4 to 7) meets the region, and removing \
                 it would change the clipping path its ET sets; the page is refused rather than \
                 draw what that clip hid"
                    .to_owned(),
            )
        } else {
            None
        };

        if let Some(reason) = refusal {
            // Still count the codes so the interpreter's total is met, and refuse only where the
            // region is actually touched — a page whose problematic text is nowhere near a
            // redaction is redacted fine.
            return if self.count_only(elements, &codes)? {
                Err(reason)
            } else {
                Ok(None)
            };
        }

        let mut out = String::from("[");
        let mut any = false;
        for element in elements {
            match element {
                ArrayElement::Number(value) => write_number(&mut out, *value),
                ArrayElement::Str(bytes) => {
                    any |= self.rewrite_string(bytes, &codes, &mut out)?;
                }
                ArrayElement::Null | ArrayElement::Other => {}
            }
        }
        out.push(']');
        Ok(any.then_some(out))
    }

    /// Splits one string into runs of kept and removed codes, emitting kept runs as literals and
    /// removed runs as a single `TJ` adjustment; returns whether anything was removed.
    fn rewrite_string(
        &mut self,
        bytes: &[u8],
        codes: &Codes,
        out: &mut String,
    ) -> Result<bool, String> {
        let mut kept: Vec<u8> = Vec::new();
        let mut removed_first: Option<[f32; 8]> = None;
        let mut removed_last: [f32; 8] = [0.0; 8];
        // The removed run's §9.7.4.3 vertical displacement, in thousandths, in writing mode 1.
        let mut removed_w1y = 0.0f32;
        // What `Tc` and `Tw` moved the pen by after the removed run's codes, and after the last.
        let (mut removed_spacing, mut last_spacing) = (0.0f32, 0.0f32);
        let vertical = match codes {
            Codes::Composite(composite) => composite.vertical.as_ref().map(|_| composite),
            Codes::Simple | Codes::Type3(_) => None,
        };
        let mut any = false;
        let mut removed_marks: Option<[f32; 4]> = None;
        for (start, len) in split_codes(bytes, codes) {
            let quad = self.quad_at(self.code_index)?;
            let code = bytes
                .get(start..start.saturating_add(len))
                .unwrap_or_default();
            let marks = self.code_box(&quad, codes, code)?;
            let meets = self.regions.iter().any(|region| overlaps(*region, marks));
            let placed = self.code_index;
            self.code_index = self.code_index.saturating_add(1);
            self.shown_in_font(meets, marks);
            if meets {
                self.glyph_taken(codes, code);
            }
            if meets {
                removed_marks = Some(removed_marks.map_or(marks, |union| {
                    [
                        union[0].min(marks[0]),
                        union[1].min(marks[1]),
                        union[2].max(marks[2]),
                        union[3].max(marks[3]),
                    ]
                }));
                self.removed_codes.push(placed);
                if removed_first.is_none() {
                    if !kept.is_empty() {
                        write_pdf_string(out, &kept);
                        kept.clear();
                    }
                    removed_first = Some(quad);
                }
                removed_last = quad;
                last_spacing = self.spacing_after(codes, code);
                removed_spacing += last_spacing;
                if let Some(composite) = vertical
                    && let Some(displacements) = composite.vertical.as_ref()
                {
                    removed_w1y += displacements.w1y(composite.cid(code));
                }
                self.removed = self.removed.saturating_add(1);
                any = true;
            } else {
                if let Some(first) = removed_first.take() {
                    self.write_run_gap(
                        out,
                        (first, removed_last),
                        vertical.map_or(last_spacing, |_| removed_spacing),
                        vertical.map(|_| removed_w1y),
                    );
                    (removed_w1y, removed_spacing) = (0.0, 0.0);
                }
                kept.extend_from_slice(&bytes[start..start.saturating_add(len)]);
            }
        }
        if let Some(first) = removed_first.take() {
            self.write_run_gap(
                out,
                (first, removed_last),
                vertical.map_or(last_spacing, |_| removed_spacing),
                vertical.map(|_| removed_w1y),
            );
        }
        if let Some(marks) = removed_marks {
            self.removed_glyphs_painted(marks)?;
        }
        if !kept.is_empty() {
            write_pdf_string(out, &kept);
        }
        Ok(any)
    }

    /// What §9.4.4 adds to the displacement of a code for the spacing in force: `Tc` after every
    /// code, and `Tw` after a code 32 of one byte (§9.3.3).
    fn spacing_after(&self, codes: &Codes, code: &[u8]) -> f32 {
        let is_a_space = match codes {
            Codes::Simple | Codes::Type3(_) => code == b" ",
            Codes::Composite(composite) => composite.cmap.next_code(code).takes_word_spacing(),
        };
        self.char_spacing + if is_a_space { self.word_spacing } else { 0.0 }
    }

    /// The `TJ` adjustment restoring a removed run's advance, in the writing mode the font writes
    /// in: `vertical_w1y` is the run's summed §9.7.4.3 vertical displacement in writing mode 1,
    /// `None` in writing mode 0, and `spacing` is what `Tc` and `Tw` add that the two do not hold.
    ///
    /// §9.4.4 computes `ty = (w1 − Tj/1000) × Tfs + Tc + Tw` in vertical writing, and the `TJ`
    /// number is "subtracted from the current horizontal or vertical coordinate, depending on the
    /// writing mode" (§9.4.3). No spacing follows the number itself, so the spacing that followed
    /// the removed codes goes into it, divided by `Tfs`; `Th` takes no part, for it scales `tx`
    /// alone (ADR 1363, ADR 11740).
    fn write_run_gap(
        &self,
        out: &mut String,
        run: ([f32; 8], [f32; 8]),
        spacing: f32,
        vertical_w1y: Option<f32>,
    ) {
        let spacing = f64::from(-1000.0 * spacing / self.font_size);
        match vertical_w1y {
            Some(w1y) => write_number(out, f64::from(-w1y) + spacing),
            None => {
                if let Some(gap) = self.gap(run.0, run.1) {
                    write_number(out, gap + spacing);
                }
            }
        }
    }

    /// The `TJ` number of a removed run's advance without the spacing after its last code: §9.4.4's
    /// `w0` read back from the placed quadrilaterals rather than the font. The run's advance vector
    /// in the display list's space is the last removed glyph's far corner minus the first's near
    /// corner; that, projected onto the text-rendering x-axis and turned into thousandths of text
    /// space, is the number `TJ` subtracts to move the pen the same distance.
    fn gap(&self, first: [f32; 8], last: [f32; 8]) -> Option<f64> {
        let axis = self.text_linear.then(self.ctm);
        let length_squared = axis.a * axis.a + axis.b * axis.b;
        if !(length_squared.is_finite() && length_squared > 0.0) {
            return None;
        }
        let advance = (last[2] - first[0], last[3] - first[1]);
        let text_advance = (advance.0 * axis.a + advance.1 * axis.b) / length_squared;
        let denominator = self.font_size * self.horizontal;
        (denominator != 0.0).then(|| f64::from(-1000.0 * text_advance / denominator))
    }

    /// Counts a show operator's codes and whether any meets the region, without editing.
    fn count_only(&mut self, elements: &[ArrayElement], codes: &Codes) -> Result<bool, String> {
        let mut met = false;
        for element in elements {
            if let ArrayElement::Str(bytes) = element {
                met |= self.codes_meet_region(bytes, codes)?;
            }
        }
        Ok(met)
    }

    /// Consumes each code of a string, advancing the index, and answers whether any meets the
    /// region.
    fn codes_meet_region(&mut self, bytes: &[u8], codes: &Codes) -> Result<bool, String> {
        let mut met = false;
        for (start, len) in split_codes(bytes, codes) {
            let quad = self.quad_at(self.code_index)?;
            self.code_index = self.code_index.saturating_add(1);
            let code = bytes
                .get(start..start.saturating_add(len))
                .unwrap_or_default();
            let marks = self.code_box(&quad, codes, code)?;
            let meets = self.regions.iter().any(|region| overlaps(*region, marks));
            self.shown_in_font(meets, marks);
            if meets {
                self.glyph_taken(codes, code);
            }
            met |= meets;
        }
        Ok(met)
    }

    /// The box in the display list's space a code is tested against: the quadrilateral the
    /// interpreter placed it in, widened for a Type 3 glyph to the box its description declares.
    ///
    /// A Type 3 glyph's description is a content stream that may mark anywhere the font's glyph
    /// space reaches, so the advance box alone would miss a glyph whose marks fall in the region
    /// while its advance does not. The declared box is carried by §9.6.4's own matrices: glyph
    /// space to text space by `/FontMatrix`, then §9.4.4's text rendering matrix — whose
    /// translation is the placed quadrilateral's first corner, glyph space's origin, because a
    /// Type 3 box's descent is zero — and whose linear part the walk tracks (ADR 1351).
    fn code_box(
        &mut self,
        quad: &[f32; 8],
        codes: &Codes,
        code: &[u8],
    ) -> Result<[f32; 4], String> {
        let placed = bbox_of_points(quad);
        let Codes::Type3(marks) = codes else {
            return Ok(placed);
        };
        let Some(&byte) = code.first() else {
            return Ok(placed);
        };
        let stroke = (self.graphics.width, self.graphics.miter_limit);
        let (answer, work) =
            marks.glyph_box(self.document, self.page, (stroke, self.form_entries), byte)?;
        self.charge_work(work)?;
        let Some([llx, lly, urx, ury]) = answer else {
            return Ok(placed);
        };
        let text = Transform::new(
            self.font_size * self.horizontal,
            0.0,
            0.0,
            self.font_size,
            0.0,
            0.0,
        )
        .then(self.text_linear)
        .then(linear(self.ctm));
        let glyph_to_display = marks.font.font_matrix().then(text);
        let mut points: Vec<f32> = placed.to_vec();
        for (x, y) in [(llx, lly), (urx, lly), (urx, ury), (llx, ury)] {
            let point = glyph_to_display.apply(Point::new(narrow(x), narrow(y)));
            points.push(point.x + quad[0]);
            points.push(point.y + quad[1]);
        }
        Ok(bbox_of_points(&points))
    }

    /// The placed quadrilateral for a code index, or a refusal where the walk has outrun the
    /// interpreter (the code-count check, met early).
    fn quad_at(&self, index: usize) -> Result<[f32; 8], String> {
        self.quads.get(index).copied().ok_or_else(|| {
            "the content walk showed more codes than the interpreter placed; the page is refused"
                .to_owned()
        })
    }

    fn require_codes(&self) -> Result<Codes, String> {
        self.codes.clone().ok_or_else(|| {
            "the content shows text before any /Tf selects a font; the page is refused".to_owned()
        })
    }

    /// The length of the text-rendering matrix's x-axis in the display list's units, which the
    /// gap adjustment divides a display advance by.
    fn advance_scale(&self) -> f32 {
        let axis = self.text_linear.then(self.ctm);
        (axis.a * axis.a + axis.b * axis.b).sqrt()
    }
}
