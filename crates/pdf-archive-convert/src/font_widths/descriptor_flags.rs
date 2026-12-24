//! The `/Flags` of a font descriptor that states none, where the descriptor's font program and the
//! font's own encoding decide them (`doc/adr/9644`).
//!
//! ISO 32000-2 §9.8.1's Table 120 requires the entry of every descriptor, and §9.8.2's Table 121
//! gives each bit its meaning. **What decides each bit, and what none does:**
//!
//! | bit | name | decided by |
//! |---|---|---|
//! | 1 | `FixedPitch` | the program: `post`'s `isFixedPitch`, or a Type 1 or CFF program's |
//! | 2 | `Serif` | an sfnt's `OS/2` classification, where it states one |
//! | 3, 6 | `Symbolic`, `Nonsymbolic` | the names the font's encoding gives its codes |
//! | 4 | `Script` | an sfnt's `OS/2` classification, where it states one |
//! | 7 | `Italic` | the program's italic angle |
//! | 17, 18 | `AllCap`, `SmallCap` | nothing: no program states the shapes of its lowercase |
//! | 19 | `ForceBold` | nothing: how a processor is to paint bold glyphs at small sizes |
//!
//! A bit nothing decides is written clear. No glyph moves by it: the last five of the table are
//! read by a processor choosing a substitute, and every descriptor written here holds a program.
//!
//! **The third and sixth bits do move glyphs**, since they choose a font's default base encoding
//! and the route §9.6.5.4 takes into a `TrueType` program. So the pair is chosen by the clause's
//! own condition, and then the font is read with it and without it and must select the same glyph
//! by the same name for each of its 256 codes; where it does not, nothing is written.

use pdf_font::encoding::BaseEncoding;
use pdf_font::panose::{FamilyType, Panose};
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};
use skrifa::raw::TableProvider as _;
use skrifa::raw::ps::{cff::CffFontRef, type1::Type1Font};

/// Table 121's bit position 1.
const FIXED_PITCH: i64 = 1;
/// Table 121's bit position 2.
const SERIF: i64 = 1 << 1;
/// Table 121's bit position 3.
const SYMBOLIC: i64 = 1 << 2;
/// Table 121's bit position 4.
const SCRIPT: i64 = 1 << 3;
/// Table 121's bit position 6.
const NONSYMBOLIC: i64 = 1 << 5;
/// Table 121's bit position 7.
const ITALIC: i64 = 1 << 6;

/// `flags` without the two bits that say whether the font is symbolic.
pub(super) fn of_the_program(flags: i64) -> i64 {
    flags & !(SYMBOLIC | NONSYMBOLIC)
}

/// The `/Flags` of `descriptor` for the simple font `font` whose program is `program` under the
/// descriptor's key `key`; `None` where the program does not read, or where stating the flags
/// would change what a code selects.
///
/// A descriptor the embedding route wrote may state whether its font is symbolic already, proved
/// there against the font the file has, and that pair is kept.
pub(super) fn decided(
    document: &Document,
    (font, name): (&Dictionary, &str),
    descriptor: &Dictionary,
    (key, program): (&str, &std::sync::Arc<Stream>),
) -> Option<i64> {
    let bytes = document.decoded_stream_data(program)?;
    let mut flags = stated_by(&bytes)?;
    let stated = document.get_key(descriptor, "Flags").as_integral();
    if let Some(pair) = stated.map(|stated| stated & (SYMBOLIC | NONSYMBOLIC))
        && pair != 0
    {
        return Some(flags | pair);
    }
    let read_with = |flags: Option<i64>| {
        let mut descriptor = descriptor.clone();
        descriptor.insert(
            Name::new(key.as_bytes()),
            Object::Stream(std::sync::Arc::clone(program)),
        );
        if let Some(flags) = flags {
            descriptor.insert(Name::new(&b"Flags"[..]), Object::Integer(flags));
        }
        let mut font = font.clone();
        font.insert(
            Name::new(&b"FontDescriptor"[..]),
            Object::Dictionary(descriptor),
        );
        LoadedFont::load(document, &font, name)
            .ok()
            .filter(|font| !font.is_substituted())
    };
    let before = read_with(None)?;
    flags |= if names_the_standard_latin_set(&before) {
        NONSYMBOLIC
    } else {
        SYMBOLIC
    };
    let after = read_with(Some(flags))?;
    (0..=u8::MAX)
        .map(Code::single_byte)
        .all(|code| {
            before.glyph_index(code) == after.glyph_index(code)
                && before.selected_glyph_name(code) == after.selected_glyph_name(code)
        })
        .then_some(flags)
}

/// The bits a font program states of itself: its pitch and slope, and for an sfnt its class.
fn stated_by(program: &[u8]) -> Option<i64> {
    let (fixed, italic, class) = if let Ok(face) = skrifa::FontRef::new(program) {
        let post = face.post().ok();
        (
            post.as_ref().is_some_and(|post| post.is_fixed_pitch() != 0),
            post.is_some_and(|post| post.italic_angle().to_f32() != 0.0),
            class_of(&face),
        )
    } else if let Ok(face) = CffFontRef::new_cff(program, 0, None) {
        let stated = face.metadata()?;
        (
            stated.is_fixed_pitch(),
            stated.italic_angle().to_f32() != 0.0,
            0,
        )
    } else {
        let face = Type1Font::new(program).ok()?;
        (face.is_fixed_pitch(), face.italic_angle() != 0, 0)
    };
    let bit = |set: bool, bit: i64| if set { bit } else { 0 };
    Some(bit(fixed, FIXED_PITCH) | bit(italic, ITALIC) | class)
}

/// `Serif` or `Script` where an sfnt's `OS/2` table states a classification that says so.
///
/// The table states it twice, as the family class whose values the OpenType specification lists —
/// 1 to 5 and 7 serif families, 10 scripts — and as the PANOSE digits; the first is read, and the
/// digits where it is 0, "no classification". Neither bit is set where neither speaks.
fn class_of(face: &skrifa::FontRef<'_>) -> i64 {
    let Ok(os2) = face.os2() else {
        return 0;
    };
    let class = os2.s_family_class().to_be_bytes();
    match class[0] {
        1..=5 | 7 => SERIF,
        10 => SCRIPT,
        0 => Panose::read(&[&class[..], os2.panose_10()].concat()).map_or(0, |panose| {
            if panose.is_serif() == Some(true) {
                SERIF
            } else if panose.family_type() == FamilyType::LatinHandWritten {
                SCRIPT
            } else {
                0
            }
        }),
        _ => 0,
    }
}

/// Whether the font's encoding names glyphs, and only glyphs of Annex D.2's Standard Latin
/// character set, which are the names its three columns `StandardEncoding`, `MacRomanEncoding`
/// and `WinAnsiEncoding` give.
///
/// §9.8.2 states the condition of the `Nonsymbolic` flag as the font *using* that set or a subset
/// of it by its standard names, so the question is asked of the names the font's codes have and
/// not of glyphs in the program that no code reaches.
fn names_the_standard_latin_set(font: &LoadedFont) -> bool {
    let codes = || (0..=u8::MAX).map(Code::single_byte);
    let latin = |name: &str| {
        [
            BaseEncoding::Standard,
            BaseEncoding::MacRoman,
            BaseEncoding::WinAnsi,
        ]
        .into_iter()
        .any(|encoding| (0..=u8::MAX).any(|code| encoding.glyph_name(code) == name))
    };
    let mut named = codes()
        .filter_map(|code| font.selected_glyph_name(code))
        .filter(|name| *name != ".notdef")
        .peekable();
    named.peek().is_some() && named.all(latin)
}

#[cfg(test)]
mod tests {
    use super::{FIXED_PITCH, ITALIC, SCRIPT, SERIF, stated_by};

    /// Liberation Sans, upright, proportional, and of `OS/2` family class 8, sans serif.
    const LIBERATION_SANS: &[u8] =
        include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");

    /// The face with `bytes` written at `at` in its table `tag`.
    fn with(tag: [u8; 4], at: usize, bytes: &[u8]) -> Vec<u8> {
        let offset = LIBERATION_SANS
            .get(12..)
            .expect("the table directory")
            .as_chunks::<16>()
            .0
            .iter()
            .find(|record| record.starts_with(&tag))
            .and_then(|record| record.get(8..12)?.try_into().ok())
            .map(u32::from_be_bytes)
            .expect("the table");
        let at = usize::try_from(offset).expect("it fits").saturating_add(at);
        let mut face = LIBERATION_SANS.to_vec();
        face.get_mut(at..)
            .and_then(|rest| rest.get_mut(..bytes.len()))
            .expect("the field")
            .copy_from_slice(bytes);
        face
    }

    // §9.8.2's Table 121 gives the bits, and the OpenType specification the fields: `post` states
    // `italicAngle` at byte 4 and `isFixedPitch` at 12, `OS/2` states `sFamilyClass` at 30 and the
    // PANOSE digits at 32, whose first two are 2 and 2 for a Latin text face with cove serifs and
    // 3 for a Latin hand-written one.
    #[test]
    fn a_program_states_its_pitch_its_slope_and_its_class() {
        assert_eq!(stated_by(LIBERATION_SANS), Some(0));
        assert_eq!(
            stated_by(&with(*b"post", 12, &[0, 0, 0, 1])),
            Some(FIXED_PITCH)
        );
        assert_eq!(
            stated_by(&with(*b"post", 4, &(-12_i32 << 16).to_be_bytes())),
            Some(ITALIC)
        );
        assert_eq!(stated_by(&with(*b"OS/2", 30, &[1, 0])), Some(SERIF));
        assert_eq!(stated_by(&with(*b"OS/2", 30, &[10, 0])), Some(SCRIPT));
        assert_eq!(stated_by(&with(*b"OS/2", 30, &[0, 0, 2, 2])), Some(SERIF));
        assert_eq!(stated_by(&with(*b"OS/2", 30, &[0, 0, 3, 2])), Some(SCRIPT));
        assert_eq!(stated_by(b"no program"), None);
    }
}
