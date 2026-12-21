//! A Type 1 program restated to follow the structure Adobe Type 1 Font Format gives it, where the
//! restatement changes nothing a reader draws (ADR 7325).
//!
//! [`super::conformance::judge`] names each departure of a program from the specification. Three
//! kinds of them leave out something whose content the specification fixes itself, so a program
//! can be made to state it without any value of the producer's being chosen:
//!
//! - **A Private dictionary entry the specification requires and gives the value of.** Section 5.3
//!   requires `BlueValues` and says that a font wanting no alignment zones states it as the empty
//!   array; a program that states no `BlueValues` states no zones, which is what the empty array
//!   states. Section 5.13 requires `MinFeature` and `password` and gives each its one value,
//!   `{16 16}` and 5839. The entry is written directly after the `begin` that opens the Private
//!   dictionary, and the dictionary's stated size raised by as many, so a dictionary made for its
//!   entries has room for them.
//! - **A fixed-content portion that is not the 512 zeros and `cleartomark` section 2.3 gives it.**
//!   The portion's content is the specification's, not the producer's, and section 2.4's
//!   `closefile` has ended the encrypted text before it: nothing in it defines the font. It is
//!   written as the section gives it.
//! - **An `OtherSubrs` array where the charstrings call hint replacement and the Private dictionary
//!   defines none** (chapter 8, page 68; ADR 7973). The array's procedures serve a PostScript
//!   interpreter's `BuildChar` alone: chapter 8 has every interpreter handle entries 0 to 3 by their
//!   defined meaning whatever they hold, so no charstring reads them. Where no run calls Flex's
//!   entries 0 to 2, the array is `[{} {} {} {pop 3}]`: Appendix 3's null procedures, which it
//!   allows where Flex is not used, and at entry 3 section 8.1's answer for an interpreter that
//!   does not discard hints mid-outline. It is written as the entries above are. A program calling
//!   Flex with no array keeps its departure: Flex's procedures compute the curve, and the only
//!   ones the specification prints are Adobe's own, licensed on a condition about the outlines that
//!   this module cannot know.
//! - **A blues array whose numbers are integers written as reals** (section 5.3 has `BlueValues`
//!   hold integers, sections 5.4 and 5.5 the other three arrays likewise; ADR 8021). `-10.000` and
//!   `-10` are one number: written without the fraction, each element states the value it stated,
//!   so the zones and everything a rasterizer computes from them are the producer's. An element
//!   with a fraction other than zeros is another zone, and keeps its departure.
//!
//!
//! One departure is restated at a cost, which the result names so that a caller can decline it:
//!
//! - **A `BlueScale` past section 5.6's restriction** (ADR 8805). Section 5.6 has `BlueScale` times
//!   the tallest alignment zone stay below 1, and the value is the producer's: it decides the point
//!   size below which a hinting rasterizer suppresses overshoot. This crate draws a Type 1 program
//!   without its hints (only TrueType's interpreter-bound family is hinted, ADR 0727), so no
//!   outline it draws reads `BlueScale`. The entry is written as the largest six-place decimal whose
//!   product with the tallest zone is below 1, or added with that value where the dictionary states
//!   none and section 5.6's default is past the restriction; [`FormatFollowed::blue_scale_restated`]
//!   says so. A rasterizer that hints would suppress overshoot up to another size, which is the
//!   loss the caller names.
//!
//! Two more are written where nothing a reader draws can change: a negative `lenIV`, written as
//! section 5.12's 4 over the same commands ([`with_len_iv_given`], ADR 9182), and an alignment zone
//! inside another of its side with the same flat edge, taken out ([`with_nested_zones_removed`],
//! ADR 9184).
//!
//! Every other departure states something the specification does not let this module know —
//! zones closer than `BlueFuzz` allows where neither is redundant, a real where an integer stands
//! with a fraction, a charstring never defined — and is answered [`NotFollowed::Departs`], naming
//! it. Choosing what such a program meant would be a decision this crate has no ground for.
//!
//! # How, and what is proved
//!
//! An entry is added by decrypting the encrypted portion under section 7.2's key, inserting the
//! entries as clear text, and encrypting it again under the same key. The four random bytes eexec
//! puts in front are the plaintext's own and are kept, so the first ciphertext bytes, which section
//! 7.2's rules about the two forms read, do not change; each charstring is kept byte for byte under
//! its own encryption (section 7.3). The program is written unframed with a binary encrypted
//! portion, and the three lengths §9.9's Table 125 asks for are returned beside it.
//!
//! The result is judged again, and every glyph is drawn from both programs through `read-fonts`
//! ([`super::Program`]): a restatement that left a departure, made one, or moved one segment of
//! one outline is refused rather than written.

use super::Program;
use super::conformance::charstrings::{self, Fault as RunFault, Reach};
use super::conformance::{Departure, Dictionary, Fault, Portions, judge};
use super::glyphs_given::{
    Blob, blobs, charstring_closed, decrypt, encrypt, is_delimiter, is_white, outline,
};
use super::hints_restated::{self, HintsRestated, Wanted};

/// Section 7.2: the encrypted portion's initial key.
const EEXEC_KEY: u16 = 55_665;

/// The entries this module writes into a Private dictionary that lacks them, each with the value
/// the specification gives it: section 5.3's empty `BlueValues` for a font stating no zones, and
/// section 5.13's `MinFeature` and `password`.
const GIVEN_ENTRIES: [(&str, &str); 3] = [
    ("BlueValues", "[ ]"),
    ("MinFeature", "{16 16}"),
    ("password", "5839"),
];

/// The `OtherSubrs` array written into a program that calls hint replacement and defines none
/// (chapter 8, page 68): Appendix 3's null procedures at entries 0 to 2, which it allows where Flex
/// is not used, and at entry 3 the procedure section 8.1 describes for an interpreter that does
/// not discard hints mid-outline, which leaves 3 in place of the subroutine's index so that
/// `callsubr` runs `Subrs` 3, which does nothing (ADR 7973).
const OTHER_SUBRS_DECLINING: (&str, &str) = ("OtherSubrs", "[{} {} {} {pop 3}]");

/// The fixed-content portion section 2.3 gives a program: 512 ASCII zeros, written as eight lines
/// of 64, and `cleartomark`.
fn fixed_content() -> Vec<u8> {
    let mut portion = Vec::with_capacity(532);
    for _ in 0..8 {
        portion.extend_from_slice(&[b'0'; 64]);
        portion.push(b'\n');
    }
    portion.extend_from_slice(b"cleartomark\n");
    portion
}

/// Why a program is not restated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotFollowed {
    /// The first departure this module does not restate, or the first the restated program still
    /// has.
    #[error("{0}")]
    Departs(Departure),
    /// The first charstring departure the charstrings' restatement does not restate, or the first the
    /// restated program still has.
    #[error("{0}")]
    Runs(charstrings::Departure),
    /// The restatement does not draw every glyph's outline as the program as read drew it, or one
    /// of the two does not read.
    #[error(
        "the program restated to follow Adobe Type 1 Font Format does not draw every glyph as \
         the program as read did"
    )]
    DrawsOtherwise,
}

/// A program [`with_format_followed`] restated, with the three lengths §9.9's Table 125 states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatFollowed {
    /// The restated program: the clear text, the binary encrypted portion and the fixed content.
    pub program: Vec<u8>,
    /// `/Length1`, `/Length2` and `/Length3` of [`Self::program`].
    pub lengths: [usize; 3],
    /// What the charstrings' restatement changed, which a caller states where it drops a hint.
    pub hints: HintsRestated,
    /// Whether `BlueScale` was written within section 5.6's restriction, a value of this crate's
    /// in place of the producer's that changes only what a hinting rasterizer draws (ADR 8805).
    pub blue_scale_restated: bool,
}

/// The Private dictionary entry `fault` names as missing, where this module gives it.
fn given_entry(fault: &Fault) -> Option<(&'static str, &'static str)> {
    match fault {
        Fault::Missing(Dictionary::Private, key) => GIVEN_ENTRIES
            .iter()
            .find(|(given, _)| given == key)
            .copied(),
        _ => None,
    }
}

/// The blues array `fault` names as holding something other than integers, which this module
/// writes as integers where each element is one (sections 5.3 to 5.5).
fn blues_key(fault: &Fault) -> Option<&'static str> {
    match fault {
        Fault::BluesNotIntegers(key) => Some(key),
        _ => None,
    }
}

/// The tallest alignment zone's height where `fault` is a `BlueScale` past section 5.6's
/// restriction and the zone is a height this module restates against: one unit or more.
fn blue_scale_height(fault: &Fault) -> Option<i64> {
    match fault {
        Fault::BlueScaleTooLarge { height } if *height > 0 => Some(*height),
        _ => None,
    }
}

/// The largest decimal of six places whose product with `height` is below 1, as `BlueScale` is
/// written (section 5.6): `k` millionths, with `k` the largest whole number for which `k` ×
/// `height` is below a million. Six places is the precision of section 5.6's own default, 0.039625.
fn blue_scale_within(height: i64) -> String {
    // not a repair: `blue_scale_height` gives a height of one unit or more, so the division is
    // defined; a height past a million leaves no millionth below the restriction, and 0 is written.
    let millionths = 999_999_i64.checked_div(height).unwrap_or_default();
    format!("0.{millionths:06}")
}

/// Whether `fault` is two of the font's own alignment zones closer than section 5.8 allows, which
/// this module answers where one of them is redundant (ADR 9184).
const fn zones_too_close(fault: &Fault) -> bool {
    matches!(fault, Fault::ZonesTooClose { family: false, .. })
}

/// Whether `fault` is a negative `lenIV`, which this module restates as section 5.12's 4.
const fn negative_len_iv(fault: &Fault) -> bool {
    matches!(fault, Fault::NegativeLenIv(_))
}

/// Whether `fault` is of the fixed-content portion (section 2.3).
fn of_fixed_content(fault: &Fault) -> bool {
    matches!(
        fault,
        Fault::NoFixedContent | Fault::FewZeros(_) | Fault::NoCleartomark
    )
}

/// `program`, divided as `portions` says, restated to follow Adobe Type 1 Font Format as the
/// module comment describes; `Ok(None)` where it departs from it nowhere [`judge`] looks.
///
/// # Errors
///
/// [`NotFollowed::Departs`] naming the first departure the module does not restate, or, where
/// the restatement could not be built or left a departure, the first the result still has;
/// [`NotFollowed::DrawsOtherwise`] where a glyph of the restatement draws otherwise.
pub fn with_format_followed(
    program: &[u8],
    portions: Portions,
) -> Result<Option<FormatFollowed>, NotFollowed> {
    let structure = with_structure_followed(program, portions)?;
    let structure = with_other_subrs_given(program, portions, structure)?;
    let blue_scale_restated = structure
        .as_ref()
        .is_some_and(|followed| followed.blue_scale_restated);
    let (written, written_portions) = match &structure {
        Some(followed) => (followed.program.as_slice(), followed.portions()),
        None => (program, portions),
    };
    let runs = charstrings::judge(written, written_portions);
    let Some(first) = runs.departures.first().cloned() else {
        return Ok(structure);
    };
    let wanted = wanted(&runs.departures)?;
    let mut restated = with_hints_restated(written, written_portions, wanted)
        .ok_or_else(|| NotFollowed::Runs(first.clone()))?;
    restated.blue_scale_restated = blue_scale_restated;
    if let Some(departure) = judge(&restated.program, restated.portions())
        .departures
        .into_iter()
        .next()
    {
        return Err(NotFollowed::Departs(departure));
    }
    if let Some(departure) = charstrings::judge(&restated.program, restated.portions())
        .departures
        .into_iter()
        .next()
    {
        return Err(NotFollowed::Runs(departure));
    }
    if !draws_as_it_did(program, &restated.program) {
        return Err(NotFollowed::DrawsOtherwise);
    }
    Ok(Some(restated))
}

/// The restatements [`hints_restated`] gives the departures `found`, or the first it gives none.
///
/// A departure past the listed ones is not assumed to be of these kinds: the restated program is
/// judged again whole, and anything left is refused then.
fn wanted(found: &[charstrings::Departure]) -> Result<Wanted, NotFollowed> {
    let mut wanted = Wanted::default();
    for departure in found {
        match departure.fault {
            RunFault::StemThreeUneven(command) | RunFault::StemFormsMixed(command) => {
                // Section 6.4's codes: `hstem` 1 and `hstem3` 12 2 are horizontal; `vstem` 3
                // and `vstem3` 12 1 vertical.
                if matches!(command, 1 | 0x0c02) {
                    wanted.horizontal = true;
                } else {
                    wanted.vertical = true;
                }
            }
            RunFault::AfterEndchar if departure.subr.is_none() => wanted.endings.trailing = true,
            RunFault::SubroutineWithoutReturn => wanted.endings.returning = true,
            // Section 6.4's `vmoveto` 4 and `hmoveto` 22, in a glyph's own charstring.
            RunFault::FlexCommand(4 | 22) if departure.subr.is_none() => wanted.flex_moves = true,
            RunFault::SeacWidth if departure.subr.is_none() => wanted.seac_sidebearings = true,
            _ => return Err(NotFollowed::Runs(departure.clone())),
        }
    }
    Ok(wanted)
}

/// `program` with its charstrings restated as `wanted` says, written as [`restated`] writes a
/// program; `None` where the encrypted portion is not binary, a charstring to restate cannot be,
/// or nothing was.
fn with_hints_restated(
    program: &[u8],
    portions: Portions,
    wanted: Wanted,
) -> Option<FormatFollowed> {
    let clear_end = portions.clear;
    let encrypted_end = clear_end.checked_add(portions.encrypted)?;
    let clear = program.get(..clear_end)?;
    let cipher = program.get(clear_end..encrypted_end)?;
    let fixed = program.get(encrypted_end..)?;
    // Section 7.2 tells the forms apart by the first four bytes, as `restated` does.
    if cipher.get(..4)?.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let plain = decrypt(cipher, EEXEC_KEY);
    // Section 7.2's four random bytes open the plaintext and are kept.
    let (random, text) = plain.split_at_checked(4)?;
    let (text, hints) = hints_restated::restated(text, wanted)?;
    if hints.is_empty() {
        return None;
    }
    let mut new_plain = random.to_vec();
    new_plain.extend_from_slice(&text);
    let encrypted = encrypt(&new_plain, EEXEC_KEY);
    let mut written = header_written(clear);
    written.extend_from_slice(&encrypted);
    written.extend_from_slice(fixed);
    Some(FormatFollowed {
        lengths: [clear.len(), encrypted.len(), fixed.len()],
        program: written,
        hints,
        blue_scale_restated: false,
    })
}

impl FormatFollowed {
    /// How the written program divides, from its lengths.
    fn portions(&self) -> Portions {
        let [clear, encrypted, fixed] = self.lengths;
        Portions {
            clear,
            encrypted,
            fixed_included: fixed > 0,
        }
    }
}

/// `followed` (or `program`, where nothing was restated before) with an `OtherSubrs` array written
/// where its charstrings call hint replacement's entry and the Private dictionary defines none,
/// as the module comment's third item says; `followed` as it was everywhere else.
///
/// The array is written only where every glyph was judged and no run calls entry 0, 1 or 2: a
/// program using Flex keeps its departure, which the charstrings' judgement then names.
fn with_other_subrs_given(
    program: &[u8],
    portions: Portions,
    followed: Option<FormatFollowed>,
) -> Result<Option<FormatFollowed>, NotFollowed> {
    let (written, written_portions) = match &followed {
        Some(followed) => (followed.program.as_slice(), followed.portions()),
        None => (program, portions),
    };
    let runs = charstrings::judge(written, written_portions);
    let Some(absent) = runs
        .departures
        .iter()
        .find(|departure| departure.fault == RunFault::OtherSubrsAbsent)
    else {
        return Ok(followed);
    };
    if runs.flex || !matches!(runs.reach, Reach::Whole { .. }) {
        return Ok(followed);
    }
    let mut given = restated(
        written,
        written_portions,
        Restatement {
            entries: &[OTHER_SUBRS_DECLINING],
            blues: &[],
            blue_scale: None,
            len_iv_given: false,
            nested_zones: false,
        },
        false,
    )
    .ok_or_else(|| NotFollowed::Runs(absent.clone()))?;
    given.blue_scale_restated = followed
        .as_ref()
        .is_some_and(|followed| followed.blue_scale_restated);
    if let Some(departure) = judge(&given.program, given.portions())
        .departures
        .into_iter()
        .next()
    {
        return Err(NotFollowed::Departs(departure));
    }
    if !draws_as_it_did(program, &given.program) {
        return Err(NotFollowed::DrawsOtherwise);
    }
    Ok(Some(given))
}

/// The structure half of [`with_format_followed`]: the program with what the module comment's
/// first two items and its `BlueScale` restate, `Ok(None)` where its structure departs nowhere.
///
/// Section 5.6's restriction is judged only over zones of integers, so a blues array written as
/// integers can bring a `BlueScale` past it into view: a second pass over the restated program
/// restates it, and the result is judged and drawn against the source.
fn with_structure_followed(
    program: &[u8],
    portions: Portions,
) -> Result<Option<FormatFollowed>, NotFollowed> {
    let Some(mut followed) = structure_pass(program, portions)? else {
        return Ok(None);
    };
    if let Some(again) = structure_pass(&followed.program, followed.portions())? {
        let blue_scale_restated = followed.blue_scale_restated || again.blue_scale_restated;
        followed = FormatFollowed {
            blue_scale_restated,
            ..again
        };
    }
    if let Some(departure) = judge(&followed.program, followed.portions())
        .departures
        .into_iter()
        .next()
    {
        return Err(NotFollowed::Departs(departure));
    }
    if !draws_as_it_did(program, &followed.program) {
        return Err(NotFollowed::DrawsOtherwise);
    }
    Ok(Some(followed))
}

/// One pass of [`with_structure_followed`]: the program restated for every departure its judgement
/// names, unjudged; `Ok(None)` where it departs nowhere.
fn structure_pass(
    program: &[u8],
    portions: Portions,
) -> Result<Option<FormatFollowed>, NotFollowed> {
    let judged = judge(program, portions);
    let Some(first) = judged.departures.first().cloned() else {
        return Ok(None);
    };
    if let Some(other) = judged.departures.iter().find(|departure| {
        given_entry(&departure.fault).is_none()
            && blues_key(&departure.fault).is_none()
            && blue_scale_height(&departure.fault).is_none()
            && !of_fixed_content(&departure.fault)
            && !negative_len_iv(&departure.fault)
            && !zones_too_close(&departure.fault)
    }) {
        return Err(NotFollowed::Departs(other.clone()));
    }
    // A departure past the listed ones is of a kind the judge stopped naming, so it is not assumed
    // to be one restated here.
    if judged.beyond > 0 {
        return Err(NotFollowed::Departs(first));
    }
    let entries: Vec<(&str, &str)> = judged
        .departures
        .iter()
        .filter_map(|departure| given_entry(&departure.fault))
        .collect();
    let blues: Vec<&str> = judged
        .departures
        .iter()
        .filter_map(|departure| blues_key(&departure.fault))
        .collect();
    let fixed_too = judged
        .departures
        .iter()
        .any(|departure| of_fixed_content(&departure.fault));
    let blue_scale = judged
        .departures
        .iter()
        .find_map(|departure| blue_scale_height(&departure.fault))
        .map(blue_scale_within);
    let len_iv_given = judged
        .departures
        .iter()
        .any(|departure| negative_len_iv(&departure.fault));
    let nested_zones = judged
        .departures
        .iter()
        .any(|departure| zones_too_close(&departure.fault));
    let restatement = Restatement {
        entries: &entries,
        blues: &blues,
        blue_scale: blue_scale.as_deref(),
        len_iv_given,
        nested_zones,
    };
    restated(program, portions, restatement, fixed_too)
        .map(Some)
        .ok_or(NotFollowed::Departs(first))
}

/// What [`restated`] writes into the encrypted portion.
#[derive(Clone, Copy)]
struct Restatement<'r> {
    /// Entries added to the Private dictionary, each with its value.
    entries: &'r [(&'r str, &'r str)],
    /// The blues arrays whose elements are written as integers.
    blues: &'r [&'r str],
    /// The value `BlueScale` is written with, stated or added (ADR 8805).
    blue_scale: Option<&'r str>,
    /// Whether a negative `lenIV` is written as 4, every charstring given four leading bytes
    /// and charstring encryption (ADR 9182).
    len_iv_given: bool,
    /// Whether an alignment zone lying inside another of its side with the same flat edge is
    /// removed (ADR 9184).
    nested_zones: bool,
}

/// The program written again: the clear text as it was, the encrypted portion with the
/// restatement's entries added to its Private dictionary, its blues arrays' elements written as
/// integers and its `BlueScale` written with the value given, and the fixed content as section 2.3
/// gives it where `fixed_too`, or as it was. `None` where the encrypted portion is not binary, its
/// Private dictionary does not open as `/Private <size> dict dup begin`, a blues array holds an
/// element that is no integer, or a stated `BlueScale` is not one number.
fn restated(
    program: &[u8],
    portions: Portions,
    restatement: Restatement<'_>,
    fixed_too: bool,
) -> Option<FormatFollowed> {
    let Restatement {
        entries,
        blues,
        blue_scale,
        len_iv_given,
        nested_zones,
    } = restatement;
    let clear_end = portions.clear;
    let encrypted_end = clear_end.checked_add(portions.encrypted)?;
    let clear = program.get(..clear_end)?;
    let cipher = program.get(clear_end..encrypted_end)?;
    let fixed = program.get(encrypted_end..)?;
    let encrypted = if entries.is_empty()
        && blues.is_empty()
        && blue_scale.is_none()
        && !len_iv_given
        && !nested_zones
    {
        cipher.to_vec()
    } else {
        // Section 7.2 tells the forms apart by the first four bytes: a hexadecimal portion is
        // another row's to restate in binary first.
        if cipher.get(..4)?.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let mut plain = decrypt(cipher, EEXEC_KEY);
        if len_iv_given {
            plain = with_len_iv_given(&plain)?;
        }
        for key in blues {
            plain = with_integer_blues(&plain, key)?;
        }
        if nested_zones {
            plain = with_nested_zones_removed(&plain)?;
        }
        let mut entries = entries.to_vec();
        if let Some(value) = blue_scale {
            match with_number_replaced(&plain, "BlueScale", value) {
                Some(replaced) => plain = replaced,
                None if private_entry(&plain, "BlueScale").is_none() => {
                    // Section 5.6's default stands where the dictionary states none, and it is the
                    // value past the restriction: the entry is added.
                    entries.push(("BlueScale", value));
                }
                None => return None,
            }
        }
        if !entries.is_empty() {
            plain = with_entries(&plain, &entries)?;
        }
        encrypt(&plain, EEXEC_KEY)
    };
    let fixed: Vec<u8> = if fixed_too {
        fixed_content()
    } else {
        fixed.to_vec()
    };
    let mut written = Vec::with_capacity(
        clear
            .len()
            .saturating_add(encrypted.len())
            .saturating_add(fixed.len()),
    );
    written.extend_from_slice(&header_written(clear));
    written.extend_from_slice(&encrypted);
    written.extend_from_slice(&fixed);
    Some(FormatFollowed {
        lengths: [clear.len(), encrypted.len(), fixed.len()],
        program: written,
        hints: HintsRestated::default(),
        blue_scale_restated: blue_scale.is_some(),
    })
}

/// The clear text with a carriage return in the white space after `eexec` written as a line feed,
/// for the reason `super::glyphs_given`'s `Sections::header_written` gives: `read-fonts` skips a
/// carriage return there only where a line feed follows somewhere in the data, and the
/// re-encrypted bytes decide that. Section 7.2 reads either as white space, and the length is
/// kept.
fn header_written(clear: &[u8]) -> Vec<u8> {
    let stated = clear
        .iter()
        .rposition(|byte| !is_white(*byte))
        .map_or(0, |last| last.saturating_add(1));
    clear
        .iter()
        .enumerate()
        .map(|(at, &byte)| {
            if at >= stated && byte == b'\r' {
                b'\n'
            } else {
                byte
            }
        })
        .collect()
}

/// The decrypted portion, `plain`, with its negative `lenIV` written as 4 and every charstring
/// stored behind four leading bytes under charstring encryption; `None` where a charstring is read
/// under a `lenIV` that is not negative, or the entry's value is not one number token.
///
/// Sections 5.12 and 7.3 count with `lenIV` the bytes each charstring opens with before its
/// commands, and no edition gives a negative count a meaning. `read-fonts`, like `FreeType`, reads
/// one as charstrings stored unencrypted with no leading bytes, which is how this crate draws the
/// program (ADR 9182). Section 5.12 has `lenIV` set to 4, and section 7.3 places "no restrictions
/// on the values of the initial ciphertext bytes", so each charstring's commands are kept byte for
/// byte behind four zero bytes and encrypted under section 7.3's key: the commands a reader runs
/// are the ones it ran.
fn with_len_iv_given(plain: &[u8]) -> Option<Vec<u8>> {
    // Section 7.2's four random bytes open the plaintext and are kept.
    let (random, text) = plain.split_at_checked(4)?;
    let mut written = random.to_vec();
    let mut from = 0;
    for Blob {
        count,
        data,
        len_iv,
        ..
    } in blobs(text)
    {
        if len_iv >= 0 {
            return None;
        }
        let mut opened = vec![0; 4];
        opened.extend_from_slice(text.get(data.clone())?);
        let stored = charstring_closed(&opened, 4);
        written.extend_from_slice(text.get(from..count.start)?);
        written.extend_from_slice(stored.len().to_string().as_bytes());
        written.extend_from_slice(text.get(count.end..data.start)?);
        written.extend_from_slice(&stored);
        from = data.end;
    }
    written.extend_from_slice(text.get(from..)?);
    with_number_replaced(&written, "lenIV", "4")
}

/// The decrypted text with `entries` defined directly after the `begin` that opens its Private
/// dictionary, and that dictionary's stated size raised by as many.
fn with_entries(plain: &[u8], entries: &[(&str, &str)]) -> Option<Vec<u8>> {
    let opened = private_opened(plain)?;
    // not a repair: a size that does not read as an integer is a dictionary this module does not
    // restate, and the departure is reported as found.
    let size: u64 = std::str::from_utf8(plain.get(opened.size.clone())?)
        .ok()?
        .parse()
        .ok()?;
    let raised = size.checked_add(u64::try_from(entries.len()).ok()?)?;
    let mut written = Vec::with_capacity(plain.len().saturating_add(64));
    written.extend_from_slice(plain.get(..opened.size.start)?);
    written.extend_from_slice(raised.to_string().as_bytes());
    written.extend_from_slice(plain.get(opened.size.end..opened.begun)?);
    for (key, value) in entries {
        written.extend_from_slice(format!("\n/{key} {value} def").as_bytes());
    }
    written.extend_from_slice(plain.get(opened.begun..)?);
    Some(written)
}

/// The decrypted text with the elements of the Private dictionary's array `key` written as
/// integers; `None` where the array is not found before the first charstring is defined, is not
/// bracketed, or holds an element that is neither an integer nor one written with a fraction of
/// zeros.
fn with_integer_blues(plain: &[u8], key: &str) -> Option<Vec<u8>> {
    let after_name = private_entry(plain, key)?;
    let opening = after_name.checked_add(
        plain
            .get(after_name..)?
            .iter()
            .position(|byte| !is_white(*byte))?,
    )?;
    let close = match plain.get(opening)? {
        b'[' => b']',
        b'{' => b'}',
        _ => return None,
    };
    let inside = opening.checked_add(1)?;
    let closing = inside.checked_add(
        plain
            .get(inside..)?
            .iter()
            .position(|byte| *byte == close)?,
    )?;
    let mut written = plain.get(..inside)?.to_vec();
    for token in plain
        .get(inside..closing)?
        .split(|byte| is_white(*byte))
        .filter(|token| !token.is_empty())
    {
        written.push(b' ');
        written.extend_from_slice(integer_written(token)?);
    }
    written.push(b' ');
    written.extend_from_slice(plain.get(closing..)?);
    Some(written)
}

/// The decrypted text with every alignment zone of `BlueValues` and `OtherBlues` that lies inside
/// another zone of its side with the same flat edge taken out of its array; `None` where either
/// array is not one of integers, a family array is stated, or no zone is redundant.
///
/// Section 5.3 makes `BlueValues`' first pair the baseline's bottom zone and the rest top zones;
/// section 5.4 makes every `OtherBlues` pair a bottom zone. A bottom zone aligns a feature's
/// bottom edge to its top value, a top zone a feature's top edge to its bottom value: the flat
/// edge. A zone inside another of its side whose flat edge is the same aligns no feature anywhere
/// but where the outer zone aligns it, so taking it out leaves every alignment the producer stated
/// (`issue1905`: `/BlueValues [0 0]` inside `/OtherBlues [-216 0]`, 0 units apart where section
/// 5.8 asks for 3). Of two equal zones the later goes. `BlueValues`' baseline pair goes only where
/// it is the array's one pair, since section 5.3 has the baseline pair first. Section 5.5's family
/// arrays decide which of the font's zones a rasterizer uses at small sizes by comparing them, so
/// a font stating one keeps its zones and the departure (ADR 9184).
fn with_nested_zones_removed(plain: &[u8]) -> Option<Vec<u8>> {
    if private_entry(plain, "FamilyBlues").is_some()
        || private_entry(plain, "FamilyOtherBlues").is_some()
    {
        return None;
    }
    let blue_values = blues_read(plain, "BlueValues")?;
    // not a repair: section 5.4 makes `OtherBlues` optional, and a font stating none states no
    // other bottom zones.
    let other_blues = blues_read(plain, "OtherBlues").unwrap_or_default();
    let zones: Vec<Zone> = blue_values
        .iter()
        .enumerate()
        .map(|(pair, &(low, high))| {
            let top = pair > 0;
            Zone {
                top,
                flat: if top { low } else { high },
                edges: (low, high),
                held: (true, pair),
            }
        })
        .chain(
            other_blues
                .iter()
                .enumerate()
                .map(|(pair, &(low, high))| Zone {
                    top: false,
                    flat: high,
                    edges: (low, high),
                    held: (false, pair),
                }),
        )
        .collect();
    let redundant = |at: usize| {
        let Some(zone) = zones.get(at) else {
            return false;
        };
        let (low, high) = zone.edges;
        zones.iter().enumerate().any(|(other, outer)| {
            let (o_low, o_high) = outer.edges;
            other != at
                && outer.top == zone.top
                && outer.flat == zone.flat
                && o_low <= low
                && high <= o_high
                && (outer.edges != zone.edges || other < at)
        }) && (zone.held != (true, 0) || blue_values.len() == 1)
    };
    let kept = |in_blue_values: bool, list: &[(i64, i64)]| -> Vec<(i64, i64)> {
        list.iter()
            .enumerate()
            .filter(|(pair, _)| {
                zones
                    .iter()
                    .position(|zone| zone.held == (in_blue_values, *pair))
                    .is_none_or(|at| !redundant(at))
            })
            .map(|(_, zone)| *zone)
            .collect()
    };
    let new_blue_values = kept(true, &blue_values);
    let new_other_blues = kept(false, &other_blues);
    if new_blue_values.len() == blue_values.len() && new_other_blues.len() == other_blues.len() {
        return None;
    }
    let written = blues_written(plain, "BlueValues", &new_blue_values)?;
    if new_other_blues.len() == other_blues.len() {
        return Some(written);
    }
    blues_written(&written, "OtherBlues", &new_other_blues)
}

/// One alignment zone of `BlueValues` or `OtherBlues` (sections 5.3 and 5.4).
struct Zone {
    /// Whether it is a top zone.
    top: bool,
    /// The edge it aligns features to: a bottom zone's top value, a top zone's bottom value.
    flat: i64,
    /// Its two values.
    edges: (i64, i64),
    /// Whether `BlueValues` holds it, and at which pair.
    held: (bool, usize),
}

/// The byte range inside the brackets of the Private dictionary's array `key`; `None` where it is
/// not defined before the first charstring or is not bracketed.
fn blues_inside(plain: &[u8], key: &str) -> Option<std::ops::Range<usize>> {
    let after_name = private_entry(plain, key)?;
    let opening = after_name.checked_add(
        plain
            .get(after_name..)?
            .iter()
            .position(|byte| !is_white(*byte))?,
    )?;
    let close = match plain.get(opening)? {
        b'[' => b']',
        b'{' => b'}',
        _ => return None,
    };
    let inside = opening.checked_add(1)?;
    let closing = inside.checked_add(
        plain
            .get(inside..)?
            .iter()
            .position(|byte| *byte == close)?,
    )?;
    Some(inside..closing)
}

/// The pairs of the Private dictionary's array `key`; `None` where it is not found, holds an
/// element that is no integer, or an odd number of them.
fn blues_read(plain: &[u8], key: &str) -> Option<Vec<(i64, i64)>> {
    // not a repair: an element that does not read as an integer is an array this module does not
    // restate, and the departure is reported as found.
    let numbers: Vec<i64> = plain
        .get(blues_inside(plain, key)?)?
        .split(|byte| is_white(*byte))
        .filter(|token| !token.is_empty())
        .map(|token| std::str::from_utf8(token).ok()?.parse().ok())
        .collect::<Option<_>>()?;
    let (pairs, rest) = numbers.as_chunks::<2>();
    rest.is_empty()
        .then(|| pairs.iter().map(|[low, high]| (*low, *high)).collect())
}

/// The decrypted text with the Private dictionary's array `key` holding `pairs`.
fn blues_written(plain: &[u8], key: &str, pairs: &[(i64, i64)]) -> Option<Vec<u8>> {
    let inside = blues_inside(plain, key)?;
    let mut written = plain.get(..inside.start)?.to_vec();
    for (low, high) in pairs {
        written.extend_from_slice(format!(" {low} {high}").as_bytes());
    }
    written.push(b' ');
    written.extend_from_slice(plain.get(inside.end..)?);
    Some(written)
}

/// The byte after the name `/key` where the Private dictionary defines it before its first
/// charstring; `None` where it does not.
fn private_entry(plain: &[u8], key: &str) -> Option<usize> {
    let begun = private_opened(plain)?.begun;
    // Section 2.4 defines the charstrings after the Private dictionary's other entries; the text
    // before the first of them holds no binary bytes a key could be mistaken in.
    let tail = plain.get(begun..)?;
    let entries_end = [&b"/Subrs"[..], b"/CharStrings"]
        .iter()
        .filter_map(|name| tail.windows(name.len()).position(|window| window == *name))
        .min()
        .map_or(plain.len(), |at| begun.saturating_add(at));
    let entries = plain.get(begun..entries_end)?;
    let name = format!("/{key}");
    let named = entries
        .windows(name.len())
        .enumerate()
        .find_map(|(at, window)| {
            let follows = entries.get(at.checked_add(name.len())?).copied()?;
            (window == name.as_bytes() && (is_white(follows) || is_delimiter(follows)))
                .then_some(at)
        })?;
    begun.checked_add(named)?.checked_add(name.len())
}

/// The decrypted text with the number the Private dictionary's entry `key` states written as
/// `value`; `None` where the entry is not defined there or its value is not one number token.
fn with_number_replaced(plain: &[u8], key: &str, value: &str) -> Option<Vec<u8>> {
    let mut tokens = Tokens {
        plain,
        at: private_entry(plain, key)?,
    };
    let number = tokens.next()?;
    let text = plain.get(number.clone())?;
    let numeric = !text.is_empty()
        && text
            .iter()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E'))
        && text.iter().any(u8::is_ascii_digit);
    if !numeric {
        return None;
    }
    let mut written = plain.get(..number.start)?.to_vec();
    written.extend_from_slice(value.as_bytes());
    written.extend_from_slice(plain.get(number.end..)?);
    Some(written)
}

/// `token` as an integer: itself where it is one, its digits before the point where everything
/// after the point is a zero, `None` otherwise: a real whose fraction is zeros states the
/// integer's value, the number the producer wrote.
fn integer_written(token: &[u8]) -> Option<&[u8]> {
    // not a repair: a token with no minus sign is its own unsigned digits.
    let unsigned = token.strip_prefix(b"-").unwrap_or(token);
    let (whole, fraction) = match unsigned.iter().position(|byte| *byte == b'.') {
        Some(point) => (
            unsigned.get(..point)?,
            unsigned.get(point.checked_add(1)?..)?,
        ),
        None => (unsigned, &b""[..]),
    };
    let digits = !whole.is_empty() && whole.iter().all(u8::is_ascii_digit);
    if !digits || fraction.iter().any(|byte| *byte != b'0') {
        return None;
    }
    token.get(
        ..token
            .len()
            .checked_sub(unsigned.len().checked_sub(whole.len())?)?,
    )
}

/// Where the Private dictionary opens in the decrypted text.
struct Opened {
    /// The integer `dict` is given, by byte range.
    size: std::ops::Range<usize>,
    /// The byte after `begin`.
    begun: usize,
}

/// The first `/Private` token of the decrypted text, read as `/Private <size> dict dup begin`.
///
/// The Private dictionary is opened before any charstring is read (section 2.4 puts `RD` and its
/// kin inside it), so the text up to it holds no binary bytes a token could be mistaken in.
fn private_opened(plain: &[u8]) -> Option<Opened> {
    let key = b"/Private";
    let at = plain
        .windows(key.len())
        .enumerate()
        .find_map(|(at, window)| {
            let follows = plain.get(at.checked_add(key.len())?).copied();
            (window == key && follows.is_some_and(|byte| is_white(byte) || is_delimiter(byte)))
                .then_some(at)
        })?;
    let mut tokens = Tokens {
        plain,
        at: at.checked_add(key.len())?,
    };
    let size = tokens.next()?;
    let size_text = plain.get(size.clone())?;
    if size_text.is_empty() || !size_text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    for expected in [&b"dict"[..], b"dup", b"begin"] {
        let token = tokens.next()?;
        if plain.get(token)? != expected {
            return None;
        }
    }
    Some(Opened {
        size,
        begun: tokens.at,
    })
}

/// The white-space-separated tokens of clear PostScript text from a byte on.
struct Tokens<'p> {
    plain: &'p [u8],
    at: usize,
}

impl Tokens<'_> {
    /// The next token's byte range.
    fn next(&mut self) -> Option<std::ops::Range<usize>> {
        let rest = self.plain.get(self.at..)?;
        let start = self
            .at
            .checked_add(rest.iter().position(|byte| !is_white(*byte))?)?;
        let rest = self.plain.get(start..)?;
        // not a repair: a token running to the end of the text ends there.
        let length = rest
            .iter()
            .position(|byte| is_white(*byte))
            .unwrap_or(rest.len());
        self.at = start.checked_add(length)?;
        Some(start..self.at)
    }
}

/// Whether every glyph of `restated` has the name, advance and outline it has in `original`, as
/// `read-fonts` reads both.
fn draws_as_it_did(original: &[u8], restated: &[u8]) -> bool {
    let (Ok(original), Ok(restated)) = (Program::parse(original), Program::parse(restated)) else {
        return false;
    };
    let names = original.glyph_names();
    if names != restated.glyph_names() {
        return false;
    }
    (0..names.len()).all(|glyph| {
        let Ok(glyph) = u16::try_from(glyph) else {
            return false;
        };
        let advances = (original.advance(glyph), restated.advance(glyph));
        let outlines = (outline(&original, glyph), outline(&restated, glyph));
        matches!(advances, (Ok(a), Ok(b)) if a.map(f32::to_bits) == b.map(f32::to_bits))
            && matches!(outlines, (Ok(a), Ok(b)) if a == b)
    })
}
