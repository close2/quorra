//! The pattern a colour operator selected, and the stream it selected it in, ISO 32000-2 §8.7.2
//! and §8.10.1.
//!
//! `scn` and `SCN` name a pattern in the resources of the stream they stand in, and the pattern's
//! matrix places it against that stream (§8.7.3.1's "the default coordinate space of the
//! pattern's parent content stream"). A form inherits the graphics state (§8.10.1), so a mark
//! inside one may be painted in a pattern the page selected: another name table, another
//! placement. Both are therefore settled at the operator and carried in the graphics state, and
//! what a mark asks of a pattern selected in an enclosing stream is answered in that stream, once
//! the walk is back in it (ADR 9974).

use pdf_render::Transform;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::located::Category;
use super::painting::named_operator;
use super::{Operand, Walk, overlaps, pattern_name};

/// A pattern in force as a colour.
#[derive(Clone, Debug)]
pub(super) struct Selected {
    /// The name the operator gave.
    pub(super) name: Vec<u8>,
    /// What the selecting stream's `/Resources /Pattern` holds under it, unresolved.
    pub(super) entry: Option<Object>,
    /// The space the selecting stream began in, which the pattern's `/Matrix` maps to.
    pub(super) base: Transform,
    /// The selecting stream's resource scope ([`Walk::scope`]).
    pub(super) scope: u64,
}

/// What a mark in a stream asked of a pattern an enclosing one selected.
pub(super) struct Deferred {
    /// The pattern.
    selected: Selected,
    /// Whether the mark met a region, so that the pattern's located data is to be destroyed.
    asked: bool,
}

/// The name in `/ColorSpace` that a stroking colour operator reads: the one `CS` gives, and for a
/// device space, which `G`, `RG` and `K` name too, the default space that stands in for it where
/// "the current resource dictionary" has one (§8.6.5.6).
pub(super) fn space_asked(keyword: &[u8], operands: &[(Operand, usize)]) -> Option<Vec<u8>> {
    let named = pattern_name(operands);
    let space = match keyword {
        b"G" => b"DeviceGray",
        b"RG" => &b"DeviceRGB"[..],
        b"K" => b"DeviceCMYK",
        _ => named.as_deref()?,
    };
    Some(match space {
        b"DeviceGray" => b"DefaultGray".to_vec(),
        b"DeviceRGB" => b"DefaultRGB".to_vec(),
        b"DeviceCMYK" => b"DefaultCMYK".to_vec(),
        other => other.to_vec(),
    })
}

impl Walk<'_> {
    /// `scn` or `SCN`, the `keyword` at `at`, selects the pattern `operands` name, or none.
    pub(super) fn select_pattern(
        &mut self,
        (keyword, at): (&[u8], usize),
        operands: &[(Operand, usize)],
    ) {
        if keyword == b"SCN" {
            self.graphics.stroke_pattern = self.selected("SCN", at, operands);
        } else {
            self.graphics.fill_pattern = self.selected("scn", at, operands);
        }
    }

    /// What the operator `keyword` at `at` selects with `operands`. Where this stream draws a copy
    /// of the pattern, the operator is written back with the copy's name.
    fn selected(
        &mut self,
        keyword: &str,
        at: usize,
        operands: &[(Operand, usize)],
    ) -> Option<Selected> {
        let name = pattern_name(operands)?;
        let entry = self.named_entry("Pattern", &name);
        let start = operands
            .iter()
            .rev()
            .find_map(|(operand, start)| matches!(operand, Operand::Name(_)).then_some(*start));
        if let Some(entry) = &entry
            && let Some(start) = start
            && let Some(copy) = self.pattern_copy(&name, entry)
        {
            if keyword == "SCN" {
                self.graphics.rename_stroke_pattern(&copy);
            }
            let end = at.saturating_add(keyword.len());
            self.edits
                .push((start, end, named_operator(&copy, keyword)));
        }
        Some(Selected {
            entry,
            name,
            base: self.stream_base,
            scope: self.scope,
        })
    }

    /// The entry `name` of this stream's resources of `category`, unresolved.
    pub(super) fn named_entry(&self, category: &str, name: &[u8]) -> Option<Object> {
        self.document
            .get_key(&self.resources, category)
            .as_dict()?
            .get_by_name(&Name::new(name))
            .cloned()
    }

    /// A mark clear of every region was painted in `selected`: the pattern is drawn as the
    /// producer wrote it, at the tiles the mark's box `painted` meets.
    pub(super) fn pattern_drawn_unasked(&mut self, selected: &Selected, painted: [f32; 4]) {
        if selected.scope == self.scope {
            self.drawn_unasked(Category::Pattern, &selected.name);
        } else {
            self.deferred.push(Deferred {
                selected: selected.clone(),
                asked: false,
            });
        }
        self.tiles_shown_clear(selected, painted);
    }

    /// A mark in a region was painted in the shading pattern `selected`: its located data is to be
    /// destroyed, by the stream whose resources name it.
    pub(super) fn ask_of_pattern(&mut self, selected: &Selected, entry: &Object) {
        if selected.scope == self.scope {
            self.request_pattern(&selected.name, entry);
        } else {
            self.deferred.push(Deferred {
                selected: selected.clone(),
                asked: true,
            });
        }
    }

    /// Answers, in the stream the walk has come back to, what the streams it drew asked of the
    /// patterns selected here.
    pub(super) fn answer_deferred(&mut self) {
        let waiting = std::mem::take(&mut self.deferred);
        for deferred in waiting {
            if deferred.selected.scope != self.scope {
                self.deferred.push(deferred);
            } else if !deferred.asked {
                self.drawn_unasked(Category::Pattern, &deferred.selected.name);
            } else if let Some(entry) = &deferred.selected.entry {
                self.request_pattern(&deferred.selected.name, entry);
            }
        }
    }

    /// Drops what a pattern cell's walk asked of patterns selected outside the cell, from the
    /// `before`th on, and says whether there was any: a cell is not rewritten, so its asking is
    /// itself the answer ([`super::tiling`]).
    pub(super) fn forget_asked(&mut self, before: usize) -> bool {
        let mut waiting = std::mem::take(&mut self.deferred);
        let after = waiting.split_off(before.min(waiting.len()));
        let any = after.iter().any(|deferred| deferred.asked);
        waiting.extend(after.into_iter().filter(|deferred| !deferred.asked));
        self.deferred = waiting;
        any
    }

    /// A stencil mask is painted in the current colour (§8.9.6.2), so where that is a pattern the
    /// mark shows the pattern as a path does, over the box `placed` at most. Which of its samples
    /// mark is not read, so no rectangle of it is certain to be painted.
    pub(super) fn stencil_painted(
        &mut self,
        image: &Dictionary,
        placed: [f32; 4],
    ) -> Result<(), String> {
        let stencil = matches!(
            self.document.get_key(image, "ImageMask"),
            Object::Boolean(true)
        );
        let Some(selected) = self.graphics.fill_pattern.clone().filter(|_| stencil) else {
            return Ok(());
        };
        if self.regions.iter().any(|region| overlaps(*region, placed)) {
            self.pattern_admits_a_cut(&selected, placed, &[])
        } else {
            self.pattern_drawn_unasked(&selected, placed);
            Ok(())
        }
    }

    /// Whether the stroking colour in force can be restated by this stream's own names: a pattern
    /// selected here, and a colour space that is here what it was where `CS` named it.
    pub(super) fn stroking_colour_is_nameable(&self) -> bool {
        let pattern = self.graphics.stroke_pattern.as_ref();
        let space = self.graphics.stroke_space.as_ref();
        pattern.is_none_or(|selected| selected.scope == self.scope)
            && space.is_none_or(|(name, entry)| self.named_entry("ColorSpace", name) == *entry)
    }
}
