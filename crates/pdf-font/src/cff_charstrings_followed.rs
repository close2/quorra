//! A bare CFF program's Type 2 charstrings restated to follow Adobe Technical Note #5177, where
//! the restatement changes nothing a reader draws (ADR 7726).
//!
//! [`super::conformance::charstrings::judge`] runs every glyph and names each place it departs
//! from the note. Five of those departures are a form the note does not admit around a statement
//! the program makes completely, and the restatement keeps the statement and drops the form, or
//! writes it in the one form the note gives it:
//!
//! - **A charstring of no bytes** (sections 3.1 and 4.2): the note has every charstring end with
//!   `endchar`, and its section 4.2 calls a lone `endchar` the smallest charstring it admits — a
//!   glyph with no path whose width is the Private DICT's `defaultWidthX`. A charstring of no bytes
//!   states no width and no path either, so it is written as that lone `endchar` (ADR 7757). A
//!   CID-keyed subset leaves every glyph it drops this way, tens of thousands in one program, so
//!   these are written in one sweep before the judge runs rather than as the departures it lists.
//! - **A path construction operator with no argument** (section 4.1): each of `rlineto`,
//!   `hlineto`, `vlineto` and the curve operators defines its segments by its arguments, one or
//!   more sets of them, so with none it states no segment. The operator is removed; every segment
//!   the glyph states is kept, byte for byte. A moveto with none is not taken: it would begin a
//!   contour, and a contour's beginning is a mark.
//! - **Bytes after the `endchar` that ends a glyph** (sections 3.1 and 4.2): the note ends a
//!   charstring's run at `endchar`, so nothing past it is read. Those bytes are removed.
//! - **A `hintmask` or `cntrmask` with no stem hint declared** (section 3.1): a mask holds one bit
//!   per declared stem (section 4.3), so with none it is no bytes long and selects nothing. The
//!   operator is removed, and the width a stack may hold before it passes to the next operator
//!   that clears the stack, which the note lets take it (section 3.1's optional width).
//! - **A horizontal stem hint after a vertical one** (section 3.1 orders `hstem` ahead of
//!   `vstem`): where a glyph declares every stem at its start, in its own charstring, and holds no
//!   mask and no subroutine call, the stems are written horizontal first, each with the bytes the
//!   producer gave it, and the width at the front. Without a mask nothing numbers the stems by
//!   their order (section 4.3), so the same stems are declared and the outline is not touched.
//!
//! Every other departure — a call into a subroutine the program does not hold, an operator whose
//! arguments are some but not as many as it takes, a departure inside a subroutine that other
//! glyphs share — is the producer's statement of something the note does not let this module
//! know, and is answered [`CharstringsNotFollowed`], naming it.
//!
//! # How
//!
//! The departures the judge lists are answered glyph by glyph in the charstrings' own bytes, the
//! glyphs written as a fresh `CharStrings` INDEX by [`Layout::with_charstrings`], and the result
//! judged again; the judge lists at most 64 departures a program, so the pass
//! repeats on what is left until none is, or one is not of the four, every pass judged within
//! what is left of the judge's one budget. The result is then drawn
//! glyph by glyph beside the source: every segment and every advance the same, or
//! [`CharstringsNotFollowed::DrawsOtherwise`].

use std::ops::Range;

use skrifa::outline::OutlinePen;

use super::conformance::charstrings::{self, Departure, Fault, Reach};
use super::{Drawer, Layout, OP_CHARSTRINGS, dict_int, index_ranges};

/// Why a program's charstrings are not restated: the first departure this module does not
/// restate, or the first the restated program still has, or a glyph that would draw otherwise.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CharstringsNotFollowed {
    /// The departure.
    #[error("{0}")]
    Runs(Departure),
    /// The restated program was not judged whole within the judge's budget, which every pass of
    /// the restatement shares.
    #[error("the restated program's charstrings could not be judged whole within the budget")]
    Unjudged,
    /// A glyph of the restated program draws a segment or takes an advance its source did not.
    #[error("a glyph of the restated program would draw otherwise than its source")]
    DrawsOtherwise,
}

/// How many times the departures are listed and answered before what is left is refused: the
/// judge lists 64 a pass, and each pass answers every one it lists or refuses.
const MOST_PASSES: usize = 64;

/// The path construction operators that define their segments by their arguments alone (section
/// 4.1): `rlineto`, `hlineto`, `vlineto`, `rrcurveto`, `rcurveline`, `rlinecurve`, `vvcurveto`,
/// `hhcurveto`, `vhcurveto` and `hvcurveto`.
const SEGMENT_OPERATORS: [u16; 10] = [5, 6, 7, 8, 24, 25, 26, 27, 30, 31];

const HSTEM: u16 = 1;
const VSTEM: u16 = 3;
const CALLSUBR: u8 = 10;
const HSTEMHM: u16 = 18;
const HINTMASK: u16 = 19;
const CNTRMASK: u16 = 20;
const VSTEMHM: u16 = 23;
const CALLGSUBR: u8 = 29;
const ESCAPE: u8 = 12;
const ENDCHAR: u8 = 14;

/// `data` with its charstrings restated as the module comment describes; `Ok(None)` where the
/// judge finds no departure.
///
/// # Errors
///
/// [`CharstringsNotFollowed::Runs`] naming the first departure the module does not restate, or
/// the first the restated program still has; [`CharstringsNotFollowed::DrawsOtherwise`] where a
/// glyph of the restatement draws otherwise.
pub fn with_charstrings_followed(data: &[u8]) -> Result<Option<Vec<u8>>, CharstringsNotFollowed> {
    let mut written = with_empty_charstrings_ended(data);
    // not a repair: a program with no charstring of no bytes is judged as it is.
    let mut judged = charstrings::judge(written.as_deref().unwrap_or(data));
    if judged.departures.is_empty() && written.is_none() {
        return Ok(None);
    }
    // Every pass is judged again, and all of them together within the judge's one budget, so a
    // program built to need many passes costs no more than one built to need a long judgement.
    let mut left = charstrings::BUDGET.saturating_sub(judged.work);
    for _ in 0..MOST_PASSES {
        let Some(first) = judged.departures.first().cloned() else {
            break;
        };
        // A program the judge stopped short of is not restated: what it did not run is unknown.
        if !matches!(judged.reach, Reach::Whole { .. }) {
            return Err(CharstringsNotFollowed::Runs(first));
        }
        // not a repair: before the first pass the program being restated is the source itself.
        let current = written.as_deref().unwrap_or(data);
        let next =
            restated(current, &judged.departures)?.ok_or(CharstringsNotFollowed::Runs(first))?;
        judged = charstrings::judge_within(&next, left);
        left = left.saturating_sub(judged.work);
        written = Some(next);
    }
    let written = written.ok_or(CharstringsNotFollowed::DrawsOtherwise)?;
    if let Some(departure) = judged.departures.into_iter().next() {
        return Err(CharstringsNotFollowed::Runs(departure));
    }
    // A restatement the budget left unjudged is not written: it is not known to conform.
    if !matches!(judged.reach, Reach::Whole { .. }) {
        return Err(CharstringsNotFollowed::Unjudged);
    }
    if !draws_alike(data, &written) {
        return Err(CharstringsNotFollowed::DrawsOtherwise);
    }
    Ok(Some(written))
}

/// What one glyph's charstring is given.
#[derive(Default)]
struct Edits {
    /// The bytes removed, each an operator of one byte, by its offset in the charstring.
    removed: Vec<usize>,
    /// Where the charstring is cut: the first byte after its `endchar`.
    cut: Option<usize>,
    /// The departure asking for the stems to be written horizontal first, where one does.
    reordered: Option<Departure>,
}

/// The program's layout and where each glyph's charstring lies in `data`; `None` where the layout
/// does not let the charstrings be written again.
fn charstrings_of(data: &[u8]) -> Option<(Layout, Vec<Range<usize>>)> {
    let layout = Layout::read(data)?;
    if layout.misstated.is_some() {
        return None;
    }
    let at = layout
        .entries
        .iter()
        .find(|(_, op)| *op == OP_CHARSTRINGS)
        .and_then(|(operands, _)| dict_int(operands))
        // not a repair: an offset that does not convert locates no INDEX, and nothing is restated.
        .and_then(|at| usize::try_from(at).ok())?;
    let glyphs = index_ranges(data, at)?;
    Some((layout, glyphs))
}

/// `data` with every charstring of no bytes written as a lone `endchar`, the smallest charstring
/// sections 3.1 and 4.2 admit (ADR 7757); `None` where no charstring is empty, or the layout does
/// not let the charstrings be written again — the judge then names each empty one.
fn with_empty_charstrings_ended(data: &[u8]) -> Option<Vec<u8>> {
    let (layout, glyphs) = charstrings_of(data)?;
    if !glyphs.iter().any(Range::is_empty) {
        return None;
    }
    let charstrings = glyphs
        .iter()
        .map(|range| {
            if range.is_empty() {
                Some(vec![ENDCHAR])
            } else {
                data.get(range.clone()).map(<[u8]>::to_vec)
            }
        })
        .collect::<Option<Vec<Vec<u8>>>>()?;
    Some(layout.with_charstrings(data, &charstrings))
}

/// `data` with each departure of `found` answered in the glyph whose charstring holds it; `None`
/// where the layout does not let the charstrings be written again.
fn restated(data: &[u8], found: &[Departure]) -> Result<Option<Vec<u8>>, CharstringsNotFollowed> {
    let Some((layout, glyphs)) = charstrings_of(data) else {
        return Ok(None);
    };
    let mut edits: Vec<Edits> = glyphs.iter().map(|_| Edits::default()).collect();
    for departure in found {
        let refused = || CharstringsNotFollowed::Runs(departure.clone());
        // A departure inside a subroutine is not in any glyph's own bytes, and a subroutine
        // other glyphs share is not restated here.
        let (glyph, range) = glyphs
            .iter()
            .enumerate()
            .find(|(_, range)| range.contains(&departure.at))
            .ok_or_else(refused)?;
        let edit = edits.get_mut(glyph).ok_or_else(refused)?;
        let offset = departure.at.checked_sub(range.start).ok_or_else(refused)?;
        let byte = data.get(departure.at).copied().map(u16::from);
        match departure.fault {
            Fault::Arguments { operator, found: 0 }
                if SEGMENT_OPERATORS.contains(&operator) && byte == Some(operator) =>
            {
                edit.removed.push(offset);
            }
            Fault::MaskWithoutStems(operator) if byte == Some(operator) => {
                edit.removed.push(offset);
            }
            Fault::AfterEndchar => edit.cut = Some(offset),
            Fault::HintOrder(HSTEM | HSTEMHM) => {
                edit.reordered.get_or_insert_with(|| departure.clone());
            }
            _ => return Err(refused()),
        }
    }
    let mut charstrings = Vec::with_capacity(glyphs.len());
    for (range, edit) in glyphs.iter().zip(edits) {
        let Some(source) = data.get(range.clone()) else {
            return Ok(None);
        };
        let mut charstring: Vec<u8> = source
            .iter()
            .enumerate()
            // not a repair: a glyph with nothing after its `endchar` is kept to its end.
            .take(edit.cut.unwrap_or(source.len()))
            .filter(|(offset, _)| !edit.removed.contains(offset))
            .map(|(_, byte)| *byte)
            .collect();
        if let Some(departure) = edit.reordered {
            charstring =
                stems_reordered(&charstring).ok_or(CharstringsNotFollowed::Runs(departure))?;
        }
        charstrings.push(charstring);
    }
    Ok(Some(layout.with_charstrings(data, &charstrings)))
}

/// A token of a charstring: a number or an operator, by its bytes.
#[derive(Clone, Copy)]
enum Token {
    /// A number, the bytes encoding it (section 3.2).
    Number(usize),
    /// An operator, its code with [`ESCAPE`]'s second byte at `0x0c00`, and its length.
    Operator(u16, usize),
}

/// The token beginning at `bytes[0]`, as section 3.2 encodes numbers and section 3.3 operators;
/// `None` where the charstring ends inside it.
fn token(bytes: &[u8]) -> Option<Token> {
    let first = *bytes.first()?;
    let (token, len) = match first {
        28 => (Token::Number(3), 3),
        32..=246 => (Token::Number(1), 1),
        247..=254 => (Token::Number(2), 2),
        255 => (Token::Number(5), 5),
        ESCAPE => (Token::Operator(0x0c00 | u16::from(*bytes.get(1)?), 2), 2),
        _ => (Token::Operator(u16::from(first), 1), 1),
    };
    (bytes.len() >= len).then_some(token)
}

/// `charstring` with its stems declared horizontal first, as the module comment describes;
/// `None` where it is not a charstring that declares every stem at its start, holds no mask and
/// calls no subroutine.
fn stems_reordered(charstring: &[u8]) -> Option<Vec<u8>> {
    // Each stem operator with the numbers before it: (range, operator, how many numbers).
    let mut stems: Vec<(Range<usize>, u16, usize)> = Vec::new();
    let mut at = 0usize;
    let mut segment_start = 0usize;
    let mut numbers = 0usize;
    let path_from = loop {
        let rest = charstring.get(at..)?;
        match token(rest)? {
            Token::Number(len) => {
                numbers = numbers.checked_add(1)?;
                at = at.checked_add(len)?;
            }
            Token::Operator(op @ (HSTEM | VSTEM | HSTEMHM | VSTEMHM), len) => {
                at = at.checked_add(len)?;
                stems.push((segment_start..at, op, numbers));
                segment_start = at;
                numbers = 0;
            }
            Token::Operator(..) => break segment_start,
        }
    };
    // The rest declares no stem, holds no mask and calls nothing that could.
    let mut scan = path_from;
    while scan < charstring.len() {
        match token(charstring.get(scan..)?)? {
            Token::Number(len) => scan = scan.checked_add(len)?,
            Token::Operator(op, len) => {
                if matches!(op, HSTEM | VSTEM | HSTEMHM | VSTEMHM | HINTMASK | CNTRMASK)
                    || matches!(u8::try_from(op), Ok(CALLSUBR | CALLGSUBR))
                {
                    return None;
                }
                scan = scan.checked_add(len)?;
            }
        }
    }
    let (first, _, first_numbers) = stems.first()?;
    // Section 3.1: a stem operator takes pairs, so an odd count holds the width first.
    let width_len = if first_numbers % 2 == 1 {
        match token(charstring.get(first.start..)?)? {
            Token::Number(len) => len,
            Token::Operator(..) => return None,
        }
    } else {
        0
    };
    let width_end = first.start.checked_add(width_len)?;
    let mut out = Vec::with_capacity(charstring.len());
    out.extend_from_slice(charstring.get(..width_end)?);
    for horizontal in [true, false] {
        for (index, (range, op, _)) in stems.iter().enumerate() {
            if matches!(*op, HSTEM | HSTEMHM) != horizontal {
                continue;
            }
            let start = if index == 0 { width_end } else { range.start };
            out.extend_from_slice(charstring.get(start..range.end)?);
        }
    }
    out.extend_from_slice(charstring.get(path_from..)?);
    (out.len() == charstring.len()).then_some(out)
}

/// Whether every glyph of `restated` draws the segments and takes the advance it did in
/// `source`.
fn draws_alike(source: &[u8], restated: &[u8]) -> bool {
    let (Ok(count), Ok(restated_count)) =
        (super::glyph_count(source), super::glyph_count(restated))
    else {
        return false;
    };
    if count != restated_count {
        return false;
    }
    let Ok(glyphs) = (0..count)
        .map(u16::try_from)
        .collect::<Result<Vec<u16>, _>>()
    else {
        return false;
    };
    // not a repair: two programs whose advances neither reads are compared as both unread.
    if super::advances(source, &glyphs).ok() != super::advances(restated, &glyphs).ok() {
        return false;
    }
    let (Ok(mut source), Ok(mut restated)) = (Drawer::open(source), Drawer::open(restated)) else {
        return false;
    };
    glyphs.iter().all(|glyph| {
        let mut before = Segments::default();
        let mut after = Segments::default();
        let drew_before = source.draw(*glyph, &mut before).is_ok();
        let drew_after = restated.draw(*glyph, &mut after).is_ok();
        drew_before == drew_after && before.0 == after.0
    })
}

/// An outline as the segments a pen was given, each coordinate by its bits.
#[derive(Default)]
struct Segments(Vec<(u8, [u32; 6])>);

impl OutlinePen for Segments {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((0, [x.to_bits(), y.to_bits(), 0, 0, 0, 0]));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((1, [x.to_bits(), y.to_bits(), 0, 0, 0, 0]));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.push((
            2,
            [cx0.to_bits(), cy0.to_bits(), x.to_bits(), y.to_bits(), 0, 0],
        ));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push((
            3,
            [
                cx0.to_bits(),
                cy0.to_bits(),
                cx1.to_bits(),
                cy1.to_bits(),
                x.to_bits(),
                y.to_bits(),
            ],
        ));
    }
    fn close(&mut self) {
        self.0.push((4, [0; 6]));
    }
}
