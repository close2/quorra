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
//! Every other departure states something the specification does not let this module know — a
//! `BlueScale` past its restriction, zones closer than `BlueFuzz` allows, a real where an integer
//! stands with a fraction, a `lenIV` no edition defines, a charstring never defined — and is answered
//! [`NotFollowed::Departs`], naming it. Choosing what such a program meant would be a decision
//! this crate has no ground for.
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
use super::glyphs_given::{decrypt, encrypt, is_delimiter, is_white, outline};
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
    let (written, written_portions) = match &structure {
        Some(followed) => (followed.program.as_slice(), followed.portions()),
        None => (program, portions),
    };
    let runs = charstrings::judge(written, written_portions);
    let Some(first) = runs.departures.first().cloned() else {
        return Ok(structure);
    };
    let wanted = wanted(&runs.departures)?;
    let restated = with_hints_restated(written, written_portions, wanted)
        .ok_or_else(|| NotFollowed::Runs(first.clone()))?;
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
    let given = restated(
        written,
        written_portions,
        (&[OTHER_SUBRS_DECLINING], &[]),
        false,
    )
    .ok_or_else(|| NotFollowed::Runs(absent.clone()))?;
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
/// first two items restate, `Ok(None)` where its structure departs nowhere.
fn with_structure_followed(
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
            && !of_fixed_content(&departure.fault)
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
    let restated = restated(program, portions, (&entries, &blues), fixed_too)
        .ok_or_else(|| NotFollowed::Departs(first.clone()))?;
    if let Some(departure) = judge(&restated.program, restated.portions())
        .departures
        .into_iter()
        .next()
    {
        return Err(NotFollowed::Departs(departure));
    }
    if !draws_as_it_did(program, &restated.program) {
        return Err(NotFollowed::DrawsOtherwise);
    }
    Ok(Some(restated))
}

/// The program written again: the clear text as it was, the encrypted portion with `entries`
/// added to its Private dictionary and the `blues` arrays' elements written as integers, and the
/// fixed content as section 2.3 gives it where `fixed_too`, or as it was. `None` where the
/// encrypted portion is not binary, its Private dictionary does not open as
/// `/Private <size> dict dup begin`, or a blues array holds an element that is no integer.
fn restated(
    program: &[u8],
    portions: Portions,
    (entries, blues): (&[(&str, &str)], &[&str]),
    fixed_too: bool,
) -> Option<FormatFollowed> {
    let clear_end = portions.clear;
    let encrypted_end = clear_end.checked_add(portions.encrypted)?;
    let clear = program.get(..clear_end)?;
    let cipher = program.get(clear_end..encrypted_end)?;
    let fixed = program.get(encrypted_end..)?;
    let encrypted = if entries.is_empty() && blues.is_empty() {
        cipher.to_vec()
    } else {
        // Section 7.2 tells the forms apart by the first four bytes: a hexadecimal portion is
        // another row's to restate in binary first.
        if cipher.get(..4)?.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let mut plain = decrypt(cipher, EEXEC_KEY);
        for key in blues {
            plain = with_integer_blues(&plain, key)?;
        }
        if !entries.is_empty() {
            plain = with_entries(&plain, entries)?;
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
    let after_name = begun.checked_add(named)?.checked_add(name.len())?;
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
