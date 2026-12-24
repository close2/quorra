//! A font program written from outlines and from nothing else: the glyphs a reader drew, set down
//! again as the CID-keyed CFF ISO 32000-2 §9.9's Table 124 files under a `CIDFontType0`.
//!
//! A producer's program can be drawn and still not be one ISO 19005 admits, and no rewrite of its
//! own bytes need exist: one glyph asked for at two widths, a table no reader agrees about, a
//! charstring its format forbids. What the window drew of it is known all the same — one outline
//! and one width for each code — and that is what this writes (ADR 9901).
//!
//! Glyph 0 is an empty `.notdef`, as Adobe Technical Note #5176 section 12 reserves it, and the
//! glyph at *n* is the *n*th given, at CID *n*. Each is a Type 2 charstring (Technical Note #5177)
//! of its width, `rmoveto`, `rlineto` and `rrcurveto`, each operand a 16.16 number of thousandths
//! of the em, so a point stands within 2⁻¹⁷ of a thousandth of the em of where it was drawn. **No
//! glyph carries hints**: an outline states none, and none are invented.
//!
//! The program is read back before it is returned, by the readers the window draws a
//! `CIDFontType0C` with ([`crate::cff`]).

use std::sync::Arc;

use pdf_render::{Path, PathCommand, Point};
use skrifa::raw::ps::cs::CommandSink as _;
use skrifa::raw::types::Fixed;

use crate::cff::PROGRAM_BYTES;
use crate::embed::SystemInfo;
use crate::embed::accented::{Path as Charstring, push_operand};

/// The most glyphs one program holds beside `.notdef`: a CFF numbers its glyphs in 16 bits
/// (Technical Note #5176, section 5), and glyph 0 is `.notdef`.
pub const MOST_DRAWN_GLYPHS: usize = 65_534;

/// `endchar` (Technical Note #5177, Appendix A).
const ENDCHAR: u8 = 14;

/// The em of the program written, in glyph space units: §9.2.4's thousandths, the default
/// `FontMatrix` of a CFF.
const UNITS: f64 = 1000.0;

/// One glyph as it was drawn.
#[derive(Debug, Clone)]
pub struct DrawnGlyph {
    /// Its outline, one em as one unit, or `None` where nothing was drawn for it.
    pub outline: Option<Arc<Path>>,
    /// Its horizontal advance in ems.
    pub width: f32,
}

/// Why no program was written from the outlines given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotDrawn {
    /// More glyphs than [`MOST_DRAWN_GLYPHS`].
    #[error("{0} glyphs were drawn, more than the {MOST_DRAWN_GLYPHS} one program numbers")]
    TooManyGlyphs(usize),
    /// The charstrings pass the bytes one program is allowed.
    #[error("the outlines pass the {PROGRAM_BYTES} bytes one program is allowed")]
    TooLarge,
    /// A point or a width a charstring's 16.16 operand does not state.
    #[error("glyph {0} states a point or a width no charstring operand holds")]
    OutOfRange(usize),
    /// The CFF could not be laid out, or did not read back as it was written.
    #[error("the program could not be written: {0}")]
    NotWritten(String),
}

/// The program holding `glyphs`, the *n*th at CID *n* counting from 1, stating `name` as its
/// `CIDFontName` and `system` as its character collection.
///
/// # Errors
///
/// See [`NotDrawn`].
pub fn cid_keyed_program(
    name: &[u8],
    system: &SystemInfo,
    glyphs: &[DrawnGlyph],
) -> Result<Vec<u8>, NotDrawn> {
    if glyphs.len() > MOST_DRAWN_GLYPHS {
        return Err(NotDrawn::TooManyGlyphs(glyphs.len()));
    }
    let mut charstrings = vec![vec![ENDCHAR]];
    let mut bytes = 0usize;
    for (position, glyph) in glyphs.iter().enumerate() {
        let number = position.saturating_add(1);
        let charstring = charstring(glyph, PROGRAM_BYTES.saturating_sub(bytes))
            .map_err(|refused| refused.at(number))?;
        bytes = bytes.saturating_add(charstring.len());
        charstrings.push(charstring);
    }
    let program = crate::type1::cid_keyed_layout(name, system, &charstrings)
        .map_err(|error| NotDrawn::NotWritten(error.to_string()))?;
    read_back(&program, charstrings.len())?;
    Ok(program)
}

/// What stopped one charstring, before the glyph it is of is known.
enum Stopped {
    /// See [`NotDrawn::OutOfRange`].
    OutOfRange,
    /// See [`NotDrawn::TooLarge`].
    TooLarge,
}

impl Stopped {
    /// The refusal, for the glyph numbered `glyph`.
    fn at(self, glyph: usize) -> NotDrawn {
        match self {
            Self::OutOfRange => NotDrawn::OutOfRange(glyph),
            Self::TooLarge => NotDrawn::TooLarge,
        }
    }
}

/// The charstring that draws `glyph` at its width, in at most `room` bytes.
fn charstring(glyph: &DrawnGlyph, room: usize) -> Result<Vec<u8>, Stopped> {
    let mut path = Charstring::default();
    // Where a segment that follows a close begins: PDF's and a font's closed subpath both leave
    // the current point at its start, and a Type 2 charstring needs an `rmoveto` to begin another.
    let mut start = (Fixed::ZERO, Fixed::ZERO);
    let mut open = false;
    for command in glyph.outline.iter().flat_map(|outline| outline.commands()) {
        let begin = |path: &mut Charstring, open: &mut bool| {
            if !*open {
                path.move_to(start.0, start.1);
                *open = true;
            }
        };
        match *command {
            PathCommand::MoveTo(to) => {
                start = fixed(to)?;
                path.move_to(start.0, start.1);
                open = true;
            }
            PathCommand::LineTo(to) => {
                let to = fixed(to)?;
                begin(&mut path, &mut open);
                path.line_to(to.0, to.1);
            }
            PathCommand::CurveTo(first, second, to) => {
                let (first, second, to) = (fixed(first)?, fixed(second)?, fixed(to)?);
                begin(&mut path, &mut open);
                path.curve_to(first.0, first.1, second.0, second.1, to.0, to.1);
            }
            PathCommand::Close => open = false,
        }
        if path.overflowed {
            return Err(Stopped::OutOfRange);
        }
        if path.code.len() > room {
            return Err(Stopped::TooLarge);
        }
    }
    let mut out = Vec::new();
    push_operand(&mut out, thousandths(glyph.width)?);
    out.append(&mut path.code);
    out.push(ENDCHAR);
    if out.len() > room {
        return Err(Stopped::TooLarge);
    }
    Ok(out)
}

/// A drawn point as a charstring's operands state it.
fn fixed(point: Point) -> Result<(Fixed, Fixed), Stopped> {
    Ok((
        Fixed::from_bits(thousandths(point.x)?),
        Fixed::from_bits(thousandths(point.y)?),
    ))
}

/// `ems` in thousandths of the em, as the bits of a 16.16 number.
fn thousandths(ems: f32) -> Result<i32, Stopped> {
    let bits = (f64::from(ems) * UNITS * 65_536.0).round();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked finite and within i32 first"
    )]
    if bits.is_finite() && bits.abs() <= f64::from(i32::MAX) {
        Ok(bits as i32)
    } else {
        Err(Stopped::OutOfRange)
    }
}

/// Whether the program just written is read as CID-keyed, every CID at the glyph of its number.
fn read_back(program: &[u8], glyphs: usize) -> Result<(), NotDrawn> {
    match crate::cff::CodeToGlyph::read(program) {
        Ok(crate::cff::CodeToGlyph::Keyed { by_cid })
            if by_cid.len() == glyphs && by_cid.iter().all(|(cid, glyph)| cid == glyph) =>
        {
            Ok(())
        }
        Ok(_) => Err(NotDrawn::NotWritten(
            "its charset does not send each CID to its glyph".to_owned(),
        )),
        Err(error) => Err(NotDrawn::NotWritten(error.to_string())),
    }
}

#[cfg(test)]
#[path = "drawn_program_tests.rs"]
mod tests;
