//! Bare Type 1 font programs — ISO 32000-2 §9.9's `/FontFile`.
//!
//! A Type 1 font program is, in §9.6.2.1's words, "a stylised PostScript language program
//! that describes glyph shapes": a cleartext header holding the font's dictionaries and its
//! built-in `/Encoding` array, then an `eexec`-encrypted section holding the charstrings,
//! each of which is encrypted again under its own key. §9.9.1's Table 125 wraps that in
//! three lengths, `/Length1`, `/Length2` and `/Length3`, one per section.
//!
//! # Why this module is thin, and why it exists at all
//!
//! Every byte-level structure — the PFB segment headers, the `eexec` decryption, the
//! charstring index, the Type 1 charstring interpreter with its `seac` and `hsbw` operators
//! — is parsed by `read_fonts::ps::type1`, on the same argument ADR 0006 makes for CFF: this
//! is exactly the untrusted-input byte handling the project chose `skrifa` to avoid writing.
//! What is left here is the PDF-specific part, and it is the same part `cff.rs` supplies,
//! because §9.6.5.2's encoding algorithm does not distinguish the two formats — §9.6.2.1's
//! NOTE 1 calls a CFF "an alternative, more compact but functionally equivalent
//! representation of a Type 1 font program". So both readers produce a
//! [`crate::name_keyed::NameKeyed`] and nothing downstream asks which one it came from.
//!
//! It exists because the format is not historical: the corpus embeds `/FontFile` on pages
//! that a substitute could not draw at all, and §9.9's Table 124 lists it as the way a
//! `Type1` or `MMType1` font's program is embedded.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use skrifa::GlyphId;
use skrifa::outline::OutlinePen;
use skrifa::raw::ps::cs::{CommandSink, NopFilterSink};
use skrifa::raw::ps::transform::FontMatrix;
use skrifa::raw::ps::type1::Type1Font;
use skrifa::raw::types::Fixed;

use crate::charstring_points::StatedPoints;
use crate::name_keyed::NameKeyed;

/// Why a bare Type 1 font program could not be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Type1Error {
    /// The program could not be parsed.
    #[error("the Type 1 font program could not be read: {detail}")]
    Malformed {
        /// What `read-fonts` reported.
        detail: String,
    },
    /// The program parsed and names none of its glyphs.
    ///
    /// A Type 1 font keys its charstrings by name, so a program with no names has nothing
    /// an encoding can address. Refusing beats the only alternative, which is assuming the
    /// character code is a glyph index — the silent-wrong-glyph failure `cff.rs` refuses
    /// for the same reason.
    #[error("the Type 1 font program names none of its glyphs")]
    NoNames,
    /// The program's `/FontMatrix` has no inverse, so it collapses every glyph onto a line or a
    /// point; refused by name rather than read (ADR 7662).
    #[error("the Type 1 font program's FontMatrix {matrix} has no inverse")]
    SingularMatrix {
        /// The array as the program writes it.
        matrix: String,
    },
    /// The program read, and could not be rewritten as asked ([`with_glyphs_given`]).
    #[error("the Type 1 font program could not be rewritten: {detail}")]
    NotWritten {
        /// What stopped the rewrite.
        detail: String,
    },
}

#[path = "type1_glyphs_given.rs"]
mod glyphs_given;
pub use glyphs_given::{
    AdvancesRestated, GlyphsGiven, MOST_BYTES_WRITTEN, MOST_CHARSTRING_BYTES, seac_bases,
    with_advances, with_glyphs_given,
};
#[path = "type1_conformance.rs"]
pub mod conformance;
#[path = "type1_followed.rs"]
mod followed;
pub use followed::{FormatFollowed, NotFollowed, with_format_followed};
#[path = "type1_hints_restated.rs"]
mod hints_restated;
pub use hints_restated::HintsRestated;
#[cfg(test)]
#[path = "type1_followed_tests.rs"]
mod followed_tests;
#[path = "type1_matrix.rs"]
mod matrix;
#[path = "type1_to_cff.rs"]
mod to_cff;
pub(crate) use to_cff::written as cid_keyed_layout;
pub use to_cff::{MOST_GLYPHS, as_cid_keyed_cff};

/// A parsed Type 1 font program.
///
/// Kept rather than re-derived, which is the one place this module *differs* from `cff.rs`
/// and it is a measured difference. A `CffFontRef` borrows its bytes and costs nothing to
/// make; a `Type1Font` decrypts the whole `eexec` section and indexes every charstring, and
/// on `tracemonkey.pdf`'s twelve embedded programs that is 10 to 86 µs each. `build_outline`
/// runs once per *distinct* glyph on a page, so re-parsing per glyph put about 6 ms on that
/// page's interpretation — against 7.7 ms for the whole of it before this landed.
pub struct Program {
    /// What `read-fonts` parsed out of the program.
    font: Type1Font,
    /// Which of the 256 codes the program's own `/Encoding` array assigns a name to.
    ///
    /// # Why this is read here rather than asked of `read-fonts`
    ///
    /// `read_fonts::ps::type1` builds a custom encoding as a 256-entry vector **pre-filled with
    /// `GlyphId::NOTDEF`** and fills in the entries the array names, so `Encoding::map` answers
    /// `Some(0)` for a code the array never mentions — indistinguishable, through that API, from
    /// a code the array deliberately points at `.notdef`. `Encoding::glyph_name` resolves the
    /// same slot and so cannot tell them apart either. The CFF reader beside this one produces
    /// `None` for an unencoded code, and the two producers of [`NameKeyed`] are kept to one
    /// shape: a code the program assigns reaches its glyph in the code table, and a code it
    /// leaves to the fill reaches none there.
    ///
    /// The fill is still the code's name. The Adobe Type 1 Font Format builds a custom array as
    /// `0 1 255 {1 index exch /.notdef put } for` before the assignments, so such a code draws
    /// `.notdef` (ADR 2956) — but at the drawing step, `LoadedFont::outline`, and not in the
    /// table, because the table is what the instruments read: the count of codes a page showed
    /// that reached no glyph of their own (ADR 0152), the refusal of a font none of whose codes
    /// reaches a glyph, and the whitespace departure that keeps a box off a code meaning a space.
    /// A resolved map with the fill in it would tell all three that the program had assigned
    /// every code.
    ///
    /// The distinction is not recoverable from the resolved map, so it is taken from the place
    /// the program states it: the `/Encoding` array in the **cleartext** header, before `eexec`.
    /// [`assigned_codes`] reads only which codes the array mentions, never what they mean; the
    /// name and the glyph stay `read-fonts`' answer.
    ///
    /// **A code the array assigns to a name the program does not contain stays assigned**, and
    /// draws `.notdef` by ISO 32000-2 §9.6.5.2's own instruction:
    ///
    /// > If an encoding maps to a character name that does not exist in the Type 1 font program,
    /// > the .notdef glyph shall be substituted.
    assigned: Box<[bool; 256]>,
    /// Every glyph's charstring as the program stores it, read on the first glyph drawn, for the
    /// walk that finds the interpreter's defects first (ADR 4027); `None` inside where the section
    /// does not read as `read-fonts` reads it.
    stored: OnceLock<Option<glyphs_given::Stored>>,
    /// The stated matrix the tree carries every outline through itself, where `read-fonts` read the
    /// program at a plain scale because the stated matrix is any other (`type1_matrix.rs`).
    composed: Option<matrix::Composed>,
    /// The `/FontMatrix`'s scale as the cleartext states it, read once at parse (`stated_scale`
    /// in `type1_matrix.rs`); what [`Self::units_per_em`] carries where the dependency's integer
    /// is that scale rounded.
    stated_scale: Option<f64>,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program")
            .field("name", &self.font.name())
            .field("glyphs", &self.font.num_glyphs())
            .field(
                "codes the built-in encoding assigns",
                &self.assigned.iter().filter(|slot| **slot).count(),
            )
            .field(
                "charstrings read for the defect walk",
                &self.stored.get().is_some_and(Option::is_some),
            )
            .field("composed matrix", &self.composed)
            .field("stated scale", &self.stated_scale)
            .finish()
    }
}

impl Program {
    /// Parses a bare Type 1 font program.
    ///
    /// # Errors
    ///
    /// See [`Type1Error`].
    pub fn parse(data: &[u8]) -> Result<Self, Type1Error> {
        let (font, composed) = match matrix::recompose(data) {
            matrix::Reading::Composed { restated, composed } => {
                let font = Type1Font::new(&restated).map_err(|e| malformed(&e))?;
                if font.matrix() == FontMatrix::IDENTITY {
                    (font, Some(composed))
                } else {
                    // not a repair: the dependency read another `/FontMatrix` than the array
                    // restated, so the program is read as it reads it.
                    (Type1Font::new(data).map_err(|e| malformed(&e))?, None)
                }
            }
            matrix::Reading::Singular(matrix) => {
                return Err(Type1Error::SingularMatrix { matrix });
            }
            matrix::Reading::Plain | matrix::Reading::Unread => {
                (Type1Font::new(data).map_err(|e| malformed(&e))?, None)
            }
        };
        Ok(Self {
            font,
            assigned: assigned_codes(data),
            stored: OnceLock::new(),
            composed,
            stated_scale: matrix::stated_scale(data),
        })
    }

    /// Reads the program's units per em, which every outline is scaled by.
    ///
    /// A Type 1 font states its scale in its `/FontMatrix`, as a CFF does; the conventional
    /// value is one thousandth, meaning 1000 units per em. ISO 32000-2 §9.6.2.1 NOTE 1 leaves the
    /// program to the Type 1 format, whose matrix element is any number, so a matrix of
    /// `[0.0015 0 0 0.0015 0 0]` states 666⅔ units per em; `read-fonts` rounds that to 667, and an
    /// outline divided by the integer would be drawn a twentieth of a percent small. So the scale
    /// the cleartext states is carried, `1 / s`, wherever the dependency's integer is that scale
    /// rounded (`agrees`): the two then read one matrix, and only the rounding differs (ADR 7710).
    ///
    /// # Errors
    ///
    /// See [`Type1Error`].
    pub fn units_per_em(&self) -> Result<f32, Type1Error> {
        let upem = self.font.upem();
        if upem <= 0 {
            return Err(Type1Error::Malformed {
                detail: format!("units per em is {upem}"),
            });
        }
        let rounded = f64::from(upem);
        let stated = self
            .stated_scale
            .map(f64::recip)
            .filter(|units| agrees(*units, rounded));
        // not a repair: where the cleartext states no matrix this file reads, or one the dependency
        // did not read, the dependency's own reading of the program's `/FontMatrix` is the scale.
        Ok(crate::metrics::narrow(stated.unwrap_or(rounded)))
    }

    /// Reads the code and name mapping out of the program.
    ///
    /// # Errors
    ///
    /// See [`Type1Error`].
    pub fn code_to_glyph(&self) -> Result<NameKeyed, Type1Error> {
        let mut by_glyph = BTreeMap::new();
        for (glyph, name) in self.font.glyph_names() {
            let Ok(glyph) = u16::try_from(glyph.to_u32()) else {
                continue;
            };
            by_glyph
                .entry(glyph)
                .or_insert_with(|| std::sync::Arc::from(name));
        }
        if by_glyph.is_empty() {
            return Err(Type1Error::NoNames);
        }

        // §9.6.5.2: "A Type 1 font's built -in encoding shall be defined by an 'encoding'
        // array that is part of the font program, not to be confused with the Encoding entry
        // in the PDF font dictionary." A program stating none leaves every code to the PDF
        // encoding, which is what an empty table means here.
        let mut builtin = Box::new([None; 256]);
        if let Some(encoding) = self.font.encoding() {
            // A predefined encoding resolves each code through the charstring names, so an
            // unmapped code already comes back as `None` and the array below has nothing to say
            // about it. Only the custom form is pre-filled with `.notdef`; see `Self::assigned`.
            let custom = encoding.predefined().is_none();
            // An array written in neither form the scan reads: the resolved map is all there is, and
            // a code it sends to a glyph other than the fill's is one the program assigned.
            let unread = custom && !self.assigned.contains(&true);
            for (code, slot) in builtin.iter_mut().enumerate() {
                let Ok(code) = u8::try_from(code) else {
                    continue;
                };
                let glyph = encoding.map(code);
                let assigned = if unread {
                    glyph.is_some_and(|glyph| glyph != GlyphId::NOTDEF)
                } else {
                    self.assigned.get(usize::from(code)) == Some(&true)
                };
                if custom && !assigned {
                    continue;
                }
                // not a repair: a width conversion that declines where the value does not fit;
                // nothing is substituted.
                *slot = glyph.and_then(|glyph| u16::try_from(glyph.to_u32()).ok());
            }
        }

        let mut keyed = NameKeyed::new(&by_glyph, builtin);
        // The code table stays as it is, a code left to the fill reaching no glyph there, but the
        // fill is still the name the program gives the code, and §9.6.5.2 makes that the name
        // the code selects: the Adobe Type 1 Font Format's `0 1 255 {1 index exch /.notdef put}
        // for` puts `.notdef` in every slot no assignment replaces, and a predefined encoding
        // names its codes whether or not the charset holds the glyph. `Encoding::glyph_name`
        // states both, so a code the program leaves unset selects `.notdef` by name, which is
        // what ISO 19005-2 section 6.2.11.8 calls a reference to it (ADR 6645).
        if let Some(encoding) = self.font.encoding() {
            for (code, slot) in keyed.builtin_names.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                let Ok(code) = u8::try_from(code) else {
                    continue;
                };
                *slot = encoding.glyph_name(code).map(std::sync::Arc::from);
            }
        }
        Ok(keyed)
    }

    /// How many glyphs the program's `CharStrings` dictionary holds.
    pub(crate) fn glyph_count(&self) -> u32 {
        self.font.num_glyphs()
    }

    /// Every glyph's name, by glyph index, as `read-fonts` orders them.
    pub(crate) fn glyph_names(&self) -> Vec<String> {
        self.font
            .glyph_names()
            .map(|(_, name)| name.to_owned())
            .collect()
    }

    /// Draws one glyph.
    ///
    /// # Errors
    ///
    /// See [`Type1Error`].
    pub fn draw(&self, glyph: u16, pen: &mut impl OutlinePen) -> Result<(), Type1Error> {
        // No size in pixels per em: the outline stays in font units and the caller
        // normalises it, because a PDF text matrix scales it afterwards anyway. The points are
        // carried through the program's matrix as stated, fractions kept (ADR 7837).
        let glyph = GlyphId::from(glyph);
        let transform = self.font.transform(None);
        match self.composed {
            None => {
                let mut filter = NopFilterSink::new(pen);
                let mut stated = StatedPoints::new(&mut filter, transform);
                self.font.evaluate_charstring(glyph, &mut stated)
            }
            Some(composed) => {
                let mut pen = matrix::ComposedPen { pen, composed };
                let mut filter = NopFilterSink::new(&mut pen);
                let mut stated = StatedPoints::new(&mut filter, transform);
                self.font.evaluate_charstring(glyph, &mut stated)
            }
        }
        .map_err(|e| malformed(&e))?;
        Ok(())
    }

    /// The construction in glyph `glyph`'s charstring that the dependency's interpreter evaluates
    /// against the Adobe Type 1 Font Format, where it reaches one (`crate::upstream_defect`,
    /// ADR 4027). `data` is the program this was parsed from.
    ///
    /// `None` also where the glyph cannot be walked: a section that does not read as `read-fonts`
    /// reads it, or a walk that stops before it can tell. Such a glyph is drawn as before.
    pub(crate) fn upstream_defect(
        &self,
        data: &[u8],
        glyph: u16,
    ) -> Option<crate::upstream_defect::Defect> {
        let stored = self
            .stored
            .get_or_init(|| glyphs_given::Stored::of(data, self))
            .as_ref()?;
        crate::upstream_defect::type1::defect(
            &stored.charstring(glyph)?,
            &self.font,
            &mut crate::cff::ProgramBudget::new(),
        )
    }

    /// [`Self::upstream_defect`], its walk within what `program` has left of a writer's budget
    /// and charged to it (review 2492's U10, ADR 5878).
    pub(crate) fn upstream_defect_within(
        &self,
        data: &[u8],
        glyph: u16,
        program: &mut crate::cff::ProgramBudget,
    ) -> Option<crate::upstream_defect::Defect> {
        let stored = self
            .stored
            .get_or_init(|| glyphs_given::Stored::of(data, self))
            .as_ref()?;
        crate::upstream_defect::type1::defect(&stored.charstring(glyph)?, &self.font, program)
    }

    /// The advance width one glyph's charstring states, in the program's own units.
    ///
    /// A Type 1 program has no metrics table: each charstring states its glyph's width itself,
    /// as the second operand of `hsbw` or the third of `sbw` (Adobe Type 1 Font Format, sections
    /// 6.4 and 6.5), which is the "actual widths given in the font program" ISO 32000-2
    /// §9.6.2.1's Table 109 holds a `/Widths` entry to. `read_fonts::ps::type1` reads the
    /// operator while it evaluates the charstring and returns the width beside the outline, so
    /// this evaluates it into a sink that keeps nothing; a `seac` glyph's width is its own, since
    /// the evaluator restores the accented glyph's width after drawing the two components.
    ///
    /// No caller that draws asks this: a page is laid out by the *document's* widths (§9.7.4),
    /// and the program's are wanted only where the two are compared.
    ///
    /// # Errors
    ///
    /// See [`Type1Error`]: a glyph index past the program's charstrings, or a charstring the
    /// evaluator refuses. `Ok(None)` is a charstring that ends without stating a width.
    pub fn advance(&self, glyph: u16) -> Result<Option<f32>, Type1Error> {
        /// Keeps nothing: only the width the evaluator returns is wanted.
        struct NoCommands;
        impl CommandSink for NoCommands {
            fn move_to(&mut self, _x: Fixed, _y: Fixed) {}
            fn line_to(&mut self, _x: Fixed, _y: Fixed) {}
            fn curve_to(
                &mut self,
                _cx0: Fixed,
                _cy0: Fixed,
                _cx1: Fixed,
                _cy1: Fixed,
                _x: Fixed,
                _y: Fixed,
            ) {
            }
            fn close(&mut self) {}
        }
        let width = self
            .font
            .evaluate_charstring(GlyphId::from(glyph), &mut NoCommands)
            .map_err(|e| malformed(&e))?;
        Ok(width.map(Fixed::to_f32))
    }

    /// How far one unit of a charstring's width moves the next glyph across the page, in the
    /// units [`Self::units_per_em`] counts: the `/FontMatrix`'s horizontal scale over its
    /// vertical one, `None` where the matrix has no horizontal scale at all.
    ///
    /// Adobe Type 1 Font Format section 6.4 states a width as the vector (`wx`, 0) in character
    /// space, and the `/FontMatrix` carries character space into text space, so the advance a
    /// reader moves by is that vector times the matrix: `wx` times its first element across and
    /// times its second down. [`Self::units_per_em`] is the vertical scale's, which is how
    /// `read-fonts` scales an outline; a matrix whose horizontal scale differs — a face extended
    /// or condensed by its matrix, as `[0.0005 0 0 0.001 0 0]` extends one to twice its width —
    /// moves the next glyph by `wx` times the ratio. A matrix whose second element is not zero
    /// moves it down the page as well; that component is not a width, since ISO 32000-2 §9.2.4
    /// calls a glyph's width "formally, its horizontal displacement", so only the horizontal
    /// component is compared and restated.
    #[must_use]
    pub fn horizontal_scale(&self) -> Option<f32> {
        if let Some(composed) = self.composed {
            let scale = composed.horizontal();
            return (scale != 0.0).then_some(scale);
        }
        let matrix = self.font.matrix();
        (matrix.xx != Fixed::ZERO).then(|| matrix.xx.to_f32())
    }

    /// Whether the program's `/FontMatrix` is the 1000-unit one, `[0.001 0 0 0.001 0 0]`, the
    /// default a CFF Top DICT takes where it states none.
    pub(crate) fn has_default_matrix(&self) -> bool {
        self.composed.is_none()
            && self
                .units_per_em()
                .is_ok_and(|units| units.to_bits() == 1000.0_f32.to_bits())
            && self.font.matrix() == FontMatrix::IDENTITY
    }

    /// One glyph's advance across the page, in the units [`Self::units_per_em`] counts: the
    /// width [`Self::advance`] reads, carried through [`Self::horizontal_scale`].
    ///
    /// # Errors
    ///
    /// As [`Self::advance`]. `Ok(None)` also where the matrix has no horizontal scale.
    pub fn horizontal_advance(&self, glyph: u16) -> Result<Option<f32>, Type1Error> {
        let Some(scale) = self.horizontal_scale() else {
            return Ok(None);
        };
        Ok(self.advance(glyph)?.map(|width| width * scale))
    }
}

/// Whether `rounded`, the dependency's integer units per em, is `exact`, the stated scale's
/// reciprocal, as the dependency rounds it.
///
/// `read-fonts` reads the element as a thousand times its value in 16.16 fixed point, which is off
/// by at most 2⁻¹⁷, and rounds `1000` over that to an integer. The integer is then within a half of
/// `exact`, plus `exact²` times 2⁻¹⁷ over 1000 for the fixed point, which this bounds twice over.
/// Further apart, the two read different arrays (a `/FontMatrix` this file's cleartext scan finds
/// where the dependency's parser does not), and the dependency's integer stands.
fn agrees(exact: f64, rounded: f64) -> bool {
    (exact - rounded).abs() <= 1.0 + exact * exact / (1000.0 * 65_536.0)
}

/// Which of the 256 codes a program's own `/Encoding` array assigns a name to.
///
/// ISO 32000-2 §9.6.2.1 calls a Type 1 program "a stylised PostScript language program", and the
/// `/Encoding` array is in the **cleartext** part of it, before `eexec` — which is why this can
/// be read without decrypting anything. The array is written in one of two shapes. The Adobe
/// Type 1 Font Format's own is a fill of `.notdef` and one assignment per code after it:
///
/// ```text
/// dup 32 /space put
/// ```
///
/// so the codes it mentions are the codes it assigns. The other is PostScript's literal array,
/// which `read-fonts` resolves as well:
///
/// ```text
/// /Encoding [ /.notdef /.notdef … /space … ] def
/// ```
///
/// whose elements are the names of codes 0, 1, 2 and on. An element there that is `/.notdef` is
/// what the fill is in the first shape, a code left without a glyph of its own, so it assigns
/// nothing (ADR 9711). A program that names a predefined encoding
/// instead — `/Encoding StandardEncoding def` — mentions no code here, and its caller does not
/// ask: [`Program::assigned`] says why.
///
/// # What this deliberately does not do
///
/// It does not parse PostScript. It reads those two shapes and nothing else, because
/// the only question it answers is *which codes are mentioned* — the name, the glyph and every
/// other property stay `read-fonts`' answer. A program that builds its encoding by some other
/// PostScript construction is read as mentioning no codes, and [`Program::code_to_glyph`] then
/// takes the codes `read-fonts`' resolved map sends to a glyph other than `.notdef`.
///
/// The scan stops at `eexec` because everything after it is encrypted and cannot contain the
/// array. On the load path this is one pass over a header that is a few kilobytes in a real
/// font, against a parse of the whole program that has already happened.
fn assigned_codes(data: &[u8]) -> Box<[bool; 256]> {
    let mut assigned = Box::new([false; 256]);
    let cleartext = match find(data, b"eexec") {
        // not a repair: an index computation guarded against overflow, this reader's arithmetic.
        Some(at) => data.get(..at).unwrap_or(data),
        None => data,
    };
    let tokens = PostScriptTokens { rest: cleartext };
    // An assignment is four tokens in a row — `dup`, an integer, a name, `put` — and anything else
    // is passed over. `dup` appears in a Type 1 program for things other than an encoding
    // assignment — a `Subrs` entry is `dup <index> <length> RD <binary> NP` — and requiring the
    // `/name put` shape is what makes this one an assignment rather than a guess.
    let mut window: [&[u8]; 4] = [b"", b"", b"", b""];
    // Inside a literal array, the code the next name is the element for. It ends at the first
    // token that is no name, which is where `read-fonts` ends it.
    let mut element: Option<usize> = None;
    for token in tokens {
        element = match element {
            Some(code) if token.starts_with(b"/") => {
                if token != b"/.notdef"
                    && let Some(slot) = assigned.get_mut(code)
                {
                    *slot = true;
                }
                code.checked_add(1)
            }
            None if token == b"[" && window[3] == b"/Encoding" => Some(0),
            _ => None,
        };
        window.rotate_left(1);
        window[3] = token;
        let [keyword, code, name, put] = window;
        if keyword != b"dup" || !name.starts_with(b"/") || put != b"put" {
            continue;
        }
        // not a repair: a token that is no integer is no code, and the entry is passed over like
        //   any `dup` that is not an assignment.
        let Some(code) = postscript_integer(code) else {
            continue;
        };
        if let Some(slot) = assigned.get_mut(code) {
            *slot = true;
        }
    }
    assigned
}

/// A code written as a PostScript integer: decimal, or in another base as `base#number`.
///
/// The cleartext is PostScript (ISO 32000-2 §9.9.1's NOTE 2), and the PostScript Language
/// Reference (third edition, section 3.2.2) admits a radix number beside the decimal one: `base`
/// a decimal integer from 2 to 36, and `number` written in that base, its digits above 9 the
/// letters A to Z in either case. A program of the late 1980s writes its whole array in octal,
/// `dup 8#40 /space put`, and `read-fonts` resolves that array by the same rule; a scan that read
/// only decimals found no code in it and the font was refused as reaching no glyph (ADR 5173).
/// `None` for any other text, a base out of range, or a digit the base does not have.
fn postscript_integer(token: &[u8]) -> Option<usize> {
    // not a repair: a token that is no number is not an assignment, and the scan passes it over.
    let text = std::str::from_utf8(token).ok()?;
    let Some((base, digits)) = text.split_once('#') else {
        // not a repair: section 3.2.2's decimal form, or no number.
        return text.parse().ok();
    };
    // not a repair: a base out of section 3.2.2's 2 to 36 makes the token no number.
    let base = base
        .parse::<u32>()
        .ok()
        .filter(|base| (2..=36).contains(base))?;
    // `from_str_radix` also takes a leading sign, which section 3.2.2's form does not have.
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    // not a repair: a digit the base does not have makes the token no number.
    usize::from_str_radix(digits, base).ok()
}

/// The tokens of a stretch of PostScript, as far as [`assigned_codes`] needs them.
///
/// The cleartext portion of a Type 1 program is "written using PostScript syntax" (ISO 32000-2
/// §9.9.1's NOTE 2), where white space separates tokens and a delimiter ends the token before it
/// and starts its own — the rule §7.2.3 states for PDF in the same characters:
///
/// > Any of these delimiters terminates the entity preceding it and is not included in the
/// > entity.
///
/// So `dup 32/space put` is four tokens as `dup 32 /space put` is, and font editors write both.
/// A name keeps its leading `/`, and every other delimiter is a token of one byte: an encoding
/// assignment contains none of them, so nothing finer is needed to pass over the rest (ADR 5133).
/// The one exception is `%`: the PostScript Language Reference's section 3.2.2 makes everything
/// from it to the end of its line a comment, so an assignment written there is text and is
/// skipped with it, the line ending at a line feed or a carriage return (ADR 5173).
struct PostScriptTokens<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for PostScriptTokens<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        // §7.2.3's Table 1 white-space characters, which PostScript shares.
        let white = |byte: &u8| matches!(byte, b'\0' | b'\t' | b'\n' | b'\x0c' | b'\r' | b' ');
        let delimiter = |byte: &u8| b"()<>[]{}/%".contains(byte);
        let mut from = self.rest;
        let (first, after) = loop {
            let start = from.iter().position(|byte| !white(byte))?;
            from = from.get(start..)?;
            let (&first, after) = from.split_first()?;
            if first != b'%' {
                break (first, after);
            }
            // not a repair: a comment that no line ends runs to the end of the cleartext.
            let line_end = after
                .iter()
                .position(|byte| matches!(byte, b'\n' | b'\r'))
                .unwrap_or(after.len());
            from = after.get(line_end..)?;
        };
        // not a repair: a token that nothing ends runs to the end of the cleartext, which is where
        //   the scanned text ends; nothing is substituted.
        let regular = after
            .iter()
            .position(|byte| white(byte) || delimiter(byte))
            .unwrap_or(after.len());
        let length = if first == b'/' || !delimiter(&first) {
            regular.saturating_add(1)
        } else {
            1
        };
        let (token, rest) = from.split_at_checked(length)?;
        self.rest = rest;
        Some(token)
    }
}

/// The first offset at which `needle` occurs in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn malformed(error: &skrifa::raw::ps::error::Error) -> Type1Error {
    Type1Error::Malformed {
        detail: format!("{error:?}"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Program, assigned_codes};

    /// Adobe Type 1 Font Format section 7.1's encryption, with its key `r` and its constants.
    fn encrypt(plain: &[u8], mut r: u16) -> Vec<u8> {
        plain
            .iter()
            .map(|&byte| {
                let cipher = byte ^ u8::try_from(r >> 8).expect("a u16 shifted by 8 fits a u8");
                r = u16::from(cipher)
                    .wrapping_add(r)
                    .wrapping_mul(52845)
                    .wrapping_add(22719);
                cipher
            })
            .collect()
    }

    /// One charstring number, in section 6.2's encoding.
    pub(crate) fn number(value: i32) -> Vec<u8> {
        match value {
            -107..=107 => vec![u8::try_from(value.saturating_add(139)).expect("in range")],
            108..=1131 => {
                let v = value.saturating_sub(108);
                vec![
                    u8::try_from((v / 256).saturating_add(247)).expect("in range"),
                    u8::try_from(v % 256).expect("in range"),
                ]
            }
            _ => {
                let mut out = vec![255];
                out.extend_from_slice(&value.to_be_bytes());
                out
            }
        }
    }

    /// A charstring of `body`, encrypted under section 7.2's key with four leading bytes.
    fn charstring(body: &[u8]) -> Vec<u8> {
        let mut plain = vec![0u8; 4];
        plain.extend_from_slice(body);
        encrypt(&plain, 4330)
    }

    /// A bare Type 1 program holding `.notdef` and `A`, each charstring given whole, with the
    /// subroutines given, in the PFA shape: a cleartext header and a binary `eexec` section.
    pub(crate) fn program(notdef: &[u8], a: &[u8], subrs: &[Vec<u8>]) -> Vec<u8> {
        program_with(&[(".notdef", notdef), ("A", a)], subrs)
    }

    /// A bare Type 1 program holding `glyphs` in their order, each a name and its charstring
    /// given whole, with the subroutines given, in [`program`]'s shape.
    pub(crate) fn program_with(glyphs: &[(&str, &[u8])], subrs: &[Vec<u8>]) -> Vec<u8> {
        let mut private = b"dup /Private 8 dict dup begin\n\
            /RD{string currentfile exch readstring pop}executeonly def\n\
            /ND{noaccess def}executeonly def\n\
            /NP{noaccess put}executeonly def\n\
            /lenIV 4 def\n"
            .to_vec();
        private.extend_from_slice(format!("/Subrs {} array\n", subrs.len()).as_bytes());
        for (index, subr) in subrs.iter().enumerate() {
            let subr = charstring(subr);
            private.extend_from_slice(format!("dup {index} {} RD ", subr.len()).as_bytes());
            private.extend_from_slice(&subr);
            private.extend_from_slice(b" NP\n");
        }
        private.extend_from_slice(
            format!("2 index /CharStrings {} dict dup begin\n", glyphs.len()).as_bytes(),
        );
        for &(name, body) in glyphs {
            let body = charstring(body);
            private.extend_from_slice(format!("/{name} {} RD ", body.len()).as_bytes());
            private.extend_from_slice(&body);
            private.extend_from_slice(b" ND\n");
        }
        private.extend_from_slice(b"end\nend\nmark currentfile closefile\n");
        // Four leading bytes the reader discards; ones whose ciphertext is not hexadecimal, so
        // the section is read as binary rather than hex.
        let mut plain = b"\xff\xff\xff\xff".to_vec();
        plain.extend_from_slice(&private);
        let mut data = b"%!PS-AdobeFont-1.0: Fixture 001\n\
            /FontName /Fixture def\n\
            /FontMatrix [0.001 0 0 0.001 0 0] readonly def\n\
            /Encoding 256 array\n\
            0 1 255 {1 index exch /.notdef put} for\n\
            dup 65 /A put\n\
            readonly def\n\
            currentfile eexec\n"
            .to_vec();
        data.extend_from_slice(&encrypt(&plain, 55665));
        data
    }

    /// The glyph index the program gives a name, which is what a loaded font selects by.
    fn glyph_named(program: &Program, name: &str) -> u16 {
        program
            .font
            .glyph_names()
            .find(|(_, named)| *named == name)
            .and_then(|(glyph, _)| u16::try_from(glyph.to_u32()).ok())
            .expect("the program holds the glyph")
    }

    pub(crate) const HSBW: u8 = 13;
    pub(crate) const ENDCHAR: u8 = 14;
    pub(crate) const CALLSUBR: u8 = 10;
    pub(crate) const RETURN: u8 = 11;

    /// `0 <width> hsbw endchar`.
    pub(crate) fn plain_glyph(width: i32) -> Vec<u8> {
        let mut body = number(0);
        body.extend(number(width));
        body.extend([HSBW, ENDCHAR]);
        body
    }

    /// A chain of `levels` subroutines, each calling the next, under a glyph that states 500.
    fn nested(levels: i32) -> Vec<u8> {
        let subrs: Vec<Vec<u8>> = (0..levels)
            .map(|level| {
                let mut body = Vec::new();
                if level.saturating_add(1) < levels {
                    body.extend(number(level.saturating_add(1)));
                    body.push(CALLSUBR);
                }
                body.push(RETURN);
                body
            })
            .collect();
        let mut a = number(0);
        a.extend(number(500));
        a.push(HSBW);
        a.extend(number(0));
        a.push(CALLSUBR);
        a.push(ENDCHAR);
        program(&plain_glyph(250), &a, &subrs)
    }

    /// `levels` subroutines, each calling the next `k` times, under a glyph that calls the first.
    fn fan_out(k: usize, levels: i32) -> Vec<u8> {
        let subrs: Vec<Vec<u8>> = (0..levels)
            .map(|level| {
                let mut body = Vec::new();
                if level.saturating_add(1) < levels {
                    for _ in 0..k {
                        body.extend(number(level.saturating_add(1)));
                        body.push(CALLSUBR);
                    }
                }
                body.push(RETURN);
                body
            })
            .collect();
        let mut a = number(0);
        a.extend(number(500));
        a.push(HSBW);
        a.extend(number(0));
        a.push(CALLSUBR);
        a.push(ENDCHAR);
        program(&plain_glyph(250), &a, &subrs)
    }

    #[test]
    fn a_fan_out_of_five_at_ten_levels_is_refused_and_one_of_three_is_read() {
        /// Keeps nothing: the question is whether the glyph evaluates.
        struct Nothing;
        impl skrifa::outline::OutlinePen for Nothing {
            fn move_to(&mut self, _: f32, _: f32) {}
            fn line_to(&mut self, _: f32, _: f32) {}
            fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
            fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
            fn close(&mut self) {}
        }
        // Ten levels of five calls each enter the last subroutine about 5^9 times, past the
        // evaluator's operation budget (ADR 2572); three a level is about 3^9 and is read.
        let hostile = Program::parse(&fan_out(5, 10)).expect("the fixture parses");
        let glyph = glyph_named(&hostile, "A");
        assert!(hostile.advance(glyph).is_err());
        assert!(hostile.draw(glyph, &mut Nothing).is_err());
        let modest = Program::parse(&fan_out(3, 10)).expect("the fixture parses");
        assert_eq!(
            modest
                .advance(glyph_named(&modest, "A"))
                .expect("three calls a level evaluate"),
            Some(500.0)
        );
    }

    #[test]
    fn a_width_is_read_through_subroutines_up_to_the_evaluators_depth_and_refused_past_it() {
        // `read_fonts::ps::cs` refuses a call nested deeper than its limit of ten before it
        // evaluates it, and stops a glyph whose calls read more than its operation budget
        // (ADR 2572): a chain at the depth limit states its width, one past it is an error and
        // no width.
        let at = Program::parse(&nested(10)).expect("the fixture parses");
        assert_eq!(
            at.advance(glyph_named(&at, "A"))
                .expect("ten levels evaluate"),
            Some(500.0)
        );
        let past = Program::parse(&nested(11)).expect("the fixture parses");
        assert!(past.advance(glyph_named(&past, "A")).is_err());
    }

    #[test]
    fn a_charstring_states_its_width_with_hsbw() {
        // `0004-637X_751_2_90`'s CMR10 states glyph widths as fractions, which a charstring can
        // only write with `div` (Adobe Type 1 Font Format section 6.6): 77689 100 div is 776.89,
        // a width ISO 19005-2 section 6.2.11.5 tells apart from a dictionary's 778.
        let mut fractional = number(0);
        fractional.extend(number(77689));
        fractional.extend(number(100));
        fractional.extend([12, 12, HSBW, ENDCHAR]);
        let data = program(&plain_glyph(250), &fractional, &[]);
        let program = Program::parse(&data).expect("the fixture parses");
        let width = program
            .advance(glyph_named(&program, "A"))
            .expect("the charstring evaluates")
            .expect("and states a width");
        assert!((width - 776.89).abs() < 1e-3, "{width}");
    }

    /// The shape a Type 1 program writes an encoding assignment in.
    ///
    /// One `dup <code> /<name> put` per code, in the cleartext header. The array is normally
    /// preceded by `/Encoding 256 array` and `0 1 255 {1 index exch /.notdef put} for`, and the
    /// second of those is why the resolved map is full of `.notdef` — it is the program filling
    /// the array before assigning the codes it actually uses.
    const SPARSE: &[u8] = b"/Encoding 256 array\n\
        0 1 255 {1 index exch /.notdef put} for\n\
        dup 32 /space put\n\
        dup 65 /A put\n\
        readonly def\n\
        currentfile eexec\n\
        dup 99 /neverreached put\n";

    #[test]
    fn only_the_codes_the_array_mentions_are_assigned() {
        let assigned = assigned_codes(SPARSE);
        assert!(assigned[32], "the array assigns code 32");
        assert!(assigned[65], "and code 65");
        assert!(
            !assigned[33],
            "and mentions no other, whatever the map resolves to"
        );
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 2);
    }

    #[test]
    fn an_assignment_whose_name_follows_its_code_without_a_space_is_read() {
        // `/` is a delimiter in the PostScript syntax the cleartext portion is written in, as it
        // is in ISO 32000-2 §7.2.3's Table 2, so `32/space` is two tokens. FontForge writes the
        // array this way, and LibreOffice embeds such programs whole.
        let tight = b"/Encoding 256 array\n\
            0 1 255 {1 index exch /.notdef put} for\n\
            dup 32/space put\n\
            dup\t65\t/A\tput\n\
            dup 66/B put readonly def\n\
            dup 67/C putinterval\n\
            currentfile eexec\n";
        let assigned = assigned_codes(tight);
        assert!(assigned[32], "`dup 32/space put` assigns code 32");
        assert!(assigned[65], "tabs separate tokens as spaces do");
        assert!(
            assigned[66],
            "an assignment before `readonly def` on one line"
        );
        assert!(!assigned[67], "`putinterval` is not `put`");
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 3);
    }

    #[test]
    fn an_assignment_whose_code_is_a_radix_number_is_read() {
        // The PostScript Language Reference's section 3.2.2 writes an integer in another base as
        // `base#number`, and an Adobe-era program writes its whole array in octal this way, one
        // assignment to a line with a `%` comment after it and carriage returns between lines.
        // `8#40` is 32 and `16#41` is 65; a base outside 2 to 36 or a digit the base does not
        // have makes no number, so `9#9` and `37#1` assign nothing.
        let octal = b"/Encoding 256 array\r\
            0 1 255 {1 index exch /.notdef put } for\r\
            dup 8#40   /space   put %032 space\r\
            dup 16#41 /A put\r\
            dup 2#1000010 /B put\r\
            dup 9#9 /C put\r\
            dup 37#1 /D put\r\
            readonly def\r\
            currentfile eexec\r";
        let assigned = assigned_codes(octal);
        assert!(assigned[32], "`dup 8#40 /space put` assigns code 32");
        assert!(assigned[65], "`16#41` is 65");
        assert!(assigned[66], "`2#1000010` is 66");
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 3);
    }

    #[test]
    fn an_assignment_inside_a_comment_assigns_nothing() {
        // Section 3.2.2's comment runs from `%` to the end of its line, so an assignment written
        // after one is text and not code.
        let commented = b"dup 32 /space put % dup 65 /A put\rdup 66 /B put\n%dup 67 /C put\n";
        let assigned = assigned_codes(commented);
        assert!(assigned[32] && assigned[66]);
        assert!(
            !assigned[65],
            "the comment ends at a carriage return, not before"
        );
        assert!(!assigned[67]);
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 2);
    }

    #[test]
    fn nothing_after_eexec_is_read() {
        // Everything past `eexec` is encrypted, so a byte sequence there that happens to spell an
        // assignment is a coincidence rather than one. Scanning it would let ciphertext decide
        // which codes a font encodes.
        assert!(!assigned_codes(SPARSE)[99]);
    }

    #[test]
    fn a_subrs_entry_is_not_an_assignment() {
        // `dup <index> <length> RD <binary> NP` is how a Type 1 program writes a subroutine, and
        // it opens with the same keyword. The `/name put` shape is what tells the two apart.
        let subrs = b"/Subrs 2 array\ndup 0 15 RD ................ NP\ndup 1 9 RD ......... NP\n";
        assert_eq!(
            assigned_codes(subrs).iter().filter(|slot| **slot).count(),
            0
        );
    }

    /// ISO 32000-2 §9.6.5.2: "A Type 1 font's built -in encoding shall be defined by an 'encoding'
    /// array that is part of the font program". This one is PostScript's literal array: its
    /// elements are the codes' names in order, so the 66th names code 65.
    #[test]
    fn a_literal_encoding_array_assigns_the_codes_it_names() {
        let mut data = Vec::new();
        let sparse = b"/Encoding 256 array\n\
            0 1 255 {1 index exch /.notdef put} for\n\
            dup 65 /A put\n\
            readonly def\n";
        let written = program(&plain_glyph(250), &plain_glyph(500), &[]);
        let at = written
            .windows(sparse.len())
            .position(|window| window == sparse)
            .expect("the fixture writes the sparse form");
        let mut literal = String::from("/Encoding [");
        for code in 0..256 {
            literal.push_str(if code == 65 { "/A " } else { "/.notdef " });
        }
        literal.push_str("] readonly def\n");
        data.extend_from_slice(&written[..at]);
        data.extend_from_slice(literal.as_bytes());
        data.extend_from_slice(&written[at + sparse.len()..]);

        let assigned = assigned_codes(&data);
        assert!(assigned[65]);
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 1);
        let program = Program::parse(&data).expect("the fixture parses");
        let keyed = program.code_to_glyph().expect("it names its glyphs");
        assert_eq!(keyed.builtin[65], Some(glyph_named(&program, "A")));
        assert_eq!(keyed.builtin[66], None, "`.notdef` assigns no code");
        assert_eq!(keyed.builtin_names[66].as_deref(), Some(".notdef"));
    }

    /// An array in neither form the scan reads: `read-fonts` takes a code and a name whatever
    /// surrounds them, and its resolved map is what the font is read by.
    #[test]
    fn an_encoding_array_of_another_form_keeps_the_resolved_map() {
        let written = program(&plain_glyph(250), &plain_glyph(500), &[]);
        let (from, to): (&[u8], &[u8]) = (b"dup 65 /A put\n", b"dup 65 /A PUT\n");
        let at = written
            .windows(from.len())
            .position(|window| window == from)
            .expect("the fixture assigns code 65");
        let mut data = written;
        data[at..at + to.len()].copy_from_slice(to);
        let program = Program::parse(&data).expect("the fixture parses");
        let keyed = program.code_to_glyph().expect("it names its glyphs");
        assert_eq!(keyed.builtin[65], Some(glyph_named(&program, "A")));
        assert_eq!(keyed.builtin[66], None);
    }

    #[test]
    fn a_code_outside_the_array_is_ignored_rather_than_wrapping() {
        // A program may write a code no 256-entry array can hold. It names no code this reader
        // reports, and it must not fold onto one that it does.
        let wide = b"dup 300 /A put\ndup 65 /B put\n";
        let assigned = assigned_codes(wide);
        assert!(assigned[65]);
        assert_eq!(assigned.iter().filter(|slot| **slot).count(), 1);
    }

    #[test]
    fn a_program_that_names_a_predefined_encoding_mentions_no_code() {
        // `Program::assigned`'s caller does not consult this table for a predefined encoding,
        // because that form resolves through the charstring names and already answers `None`
        // for a code it does not map. The table is empty either way.
        let standard = b"/Encoding StandardEncoding def\ncurrentfile eexec\n";
        assert_eq!(
            assigned_codes(standard)
                .iter()
                .filter(|slot| **slot)
                .count(),
            0
        );
    }
}
