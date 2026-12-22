//! A bare CFF program restated to follow the layout Adobe Technical Note #5176 gives it, where the
//! restatement changes nothing a reader draws (ADR 7277).
//!
//! [`super::conformance::judge`] names each departure of a program from the note. Two of them state
//! a value the note's own default already gives, in a form the note does not admit, and a program
//! can be made to state the same value in the admitted form:
//!
//! - **A delta array with no operand** in a Private DICT — `BlueValues`, `OtherBlues`,
//!   `FamilyBlues`, `FamilyOtherBlues`, `StemSnapH`, `StemSnapV`. Table 6 makes a delta one or more
//!   numbers, so an operator with none departs from section 4; Table 23 gives each of the six no
//!   default, so a Private DICT that omits one states no zones and no snap widths, which is what
//!   the empty array stated. The entry is dropped.
//! - **A Font DICT that locates no Private DICT.** Section 15 requires a Private DICT and allows
//!   one of no bytes, and section 18 asks one of every Font DICT. An empty Private DICT states
//!   every Table 23 default and no local subroutines, which is everything a missing one leaves a
//!   charstring with. The Font DICT is given one, its own entries kept.
//!
//! Two more state something the edition ISO 32000-2 cites gives no meaning, or one value only
//! (ADRs 7805 and 7806):
//!
//! - **`12 15` in a Private DICT.** The 16 March 2000 edition removed `ForceBoldThreshhold`, which
//!   that operator was, from Table 23 (Appendix A), and Appendix H lists it reserved; the edition
//!   ISO 32000-2 cites keeps both. Its entry states nothing a reader of that edition reads, as bytes
//!   after a charstring's `endchar` state nothing (ADR 7726), so the entry, operands and operator,
//!   is dropped and no value takes its place.
//! - **A format 3 `FDSelect` whose first range starts past glyph 0, under one Font DICT.** Section
//!   19 says the first range must have a `first` of 0. An FD index accesses one of the Font DICTs
//!   the Font DICT INDEX holds, so where it holds one, every index the format can state for the
//!   glyphs before the range is 0 — the index the first range already states. The range's `first`
//!   is written as 0, in place; with two Font DICTs or more the program is refused by that departure.
//!
//! Every other departure is the producer's statement of something the note does not let this
//! module know — an offset, a count, a number that does not end, a glyph no Font DICT is selected
//! for — and is answered [`NotFollowed`], naming it. Choosing what such a program meant would be a
//! decision this crate has no ground for.
//!
//! # How
//!
//! The shape [`super::Layout::with_font_dicts`] has (ADR 0808): the Top DICT is re-encoded with every
//! offset in the five-byte form, so its length is known before the offsets are; everything after
//! the Top DICT INDEX is copied verbatim and shifted by the difference; and the structures being
//! restated are appended past the end — a CID-keyed program's `FDArray`, then each Private DICT
//! with a copy of the Local Subr INDEX it locates directly after it, so its `Subrs` offset, which
//! is relative to the Private DICT (section 16), stays positive. The structures replaced stay
//! where they were and are no longer reached: the note locates each by an offset alone.
//!
//! The result is judged again before it is returned, so a repair that left a departure, or made
//! one, is reported rather than written.

use std::collections::BTreeMap;

use super::conformance::{Departure, Fault, judge};
use super::{
    DictKind, ESCAPE, Layout, Moved, OP_FD_SELECT, OP_PRIVATE, OP_SUBRS, PROGRAM_BYTES,
    dict_entries, dict_int, dict_restated, dict_two_ints, index_extent, index_items, int5,
    push_index, push_operator,
};

/// Why a program is not restated: the first departure this module does not restate, or the
/// first the restated program still has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotFollowed {
    /// The departure.
    #[error("{0}")]
    Departs(Departure),
    /// The program, or what was restated of it, was not judged whole within the judge's budget:
    /// what the reading did not reach may depart as well.
    #[error(
        "the program's layout could not be judged whole within the budget one program is given"
    )]
    Unjudged,
}

/// The six Private DICT operators whose operand is a delta array (Table 23), as
/// [`super::conformance`] numbers them: `BlueValues`, `OtherBlues`, `FamilyBlues`,
/// `FamilyOtherBlues`, `StemSnapH` and `StemSnapV`.
const DELTA_ARRAYS: [u16; 6] = [6, 7, 8, 9, ESCAPE | 0x0c, ESCAPE | 0x0d];

/// `12 15`, `ForceBoldThreshhold` until the 16 March 2000 edition removed it from Table 23
/// (Appendix A); Appendix H lists it reserved.
const OP_REMOVED_FORCE_BOLD_THRESHOLD: u16 = ESCAPE | 0x0f;

/// Whether this module restates `fault`: one of the two the module comment names.
fn restated_here(fault: &Fault) -> bool {
    match fault {
        Fault::OperandCount {
            dict: DictKind::Private,
            operator,
            found: 0,
        } => DELTA_ARRAYS.contains(operator),
        Fault::Missing(DictKind::Font, OP_PRIVATE)
        | Fault::ReservedOperator(DictKind::Private, OP_REMOVED_FORCE_BOLD_THRESHOLD) => true,
        _ => false,
    }
}

/// `data` restated to follow Technical Note #5176's layout as the module comment describes;
/// `Ok(None)` where it departs from it nowhere [`judge`] looks.
///
/// # Errors
///
/// [`NotFollowed`] naming the first departure the module does not restate, or, where the
/// restatement could not be built or left a departure, the first the result still has.
pub fn with_layout_followed(data: &[u8]) -> Result<Option<Vec<u8>>, NotFollowed> {
    let judged = judge(data);
    if judged.conforms() {
        return Ok(None);
    }
    if judged.past_budget {
        return Err(NotFollowed::Unjudged);
    }
    let fd_selected = judged
        .departures
        .iter()
        .find(|departure| departure.fault == Fault::FirstRangeNotGlyphZero)
        .map(|departure| {
            first_range_at_glyph_zero(data, departure.at)
                .ok_or_else(|| NotFollowed::Departs(departure.clone()))
        })
        .transpose()?;
    let Some(program) = fd_selected else {
        return restated_where_followed(data, &judged);
    };
    let judged = judge(&program);
    if judged.conforms() {
        return Ok(Some(program));
    }
    if judged.past_budget {
        return Err(NotFollowed::Unjudged);
    }
    // Whatever else departs is restated from the program with its `FDSelect` already written,
    // and a decline names the departure as that program still has it.
    restated_where_followed(&program, &judged).map(|restated| restated.or(Some(program)))
}

/// The program with its format 3 `FDSelect`'s first range, whose `first` field is at `at`, starting
/// at glyph 0, as the module comment's fourth restatement describes; `None` where the Font DICT
/// INDEX holds other than one DICT, or `at` is not the first range of an `FDSelect` naming it.
fn first_range_at_glyph_zero(data: &[u8], at: usize) -> Option<Vec<u8>> {
    let layout = Layout::read(data)?;
    if index_items(data, layout.fd_array_at?)?.len() != 1 {
        return None;
    }
    let stated = layout
        .entries
        .iter()
        .find(|(_, op)| *op == OP_FD_SELECT)
        .and_then(|(operands, _)| dict_int(operands))?;
    // not a repair: an `FDSelect` offset that does not convert locates none, and the restatement
    // declines, the departure refused by name.
    let fd_select_at = usize::try_from(stated).ok()?;
    // Format 3 (Table 28): the format byte, `nRanges`, then each range's `first` and `fd`.
    let [format, ranges_high, ranges_low] =
        *data.get(fd_select_at..fd_select_at.checked_add(3)?)?
    else {
        return None;
    };
    let first_range = fd_select_at.checked_add(3)?;
    let fd = *data.get(first_range.checked_add(2)?)?;
    if format != 3 || u16::from_be_bytes([ranges_high, ranges_low]) == 0 {
        return None;
    }
    if at != first_range || fd != 0 {
        return None;
    }
    let mut program = data.to_vec();
    program.get_mut(at..at.checked_add(2)?)?.fill(0);
    Some(program)
}

/// [`with_layout_followed`]'s restatement of the departures the module comment's first three
/// kinds name, `judged` being `data`'s verdict, which departs.
fn restated_where_followed(
    data: &[u8],
    judged: &super::conformance::Judged,
) -> Result<Option<Vec<u8>>, NotFollowed> {
    if let Some(first) = judged
        .departures
        .iter()
        .find(|departure| !restated_here(&departure.fault))
    {
        return Err(NotFollowed::Departs(first.clone()));
    }
    // The departures were all of the two kinds; one past the listed ones is unknown, and its
    // kind is the one the judge stopped listing at, so it is not assumed to be either.
    // not a repair: the departure a decline names, the judge's own; no value of the file's is replaced.
    let unbuilt = || {
        NotFollowed::Departs(judged.departures.first().cloned().unwrap_or(Departure {
            at: 0,
            fault: Fault::NoFont,
        }))
    };
    if judged.beyond > 0 {
        return Err(unbuilt());
    }
    let restated = restated(data).ok_or_else(unbuilt)?;
    let judged = judge(&restated);
    match judged.departures.into_iter().next() {
        Some(departure) => Err(NotFollowed::Departs(departure)),
        None if judged.past_budget => Err(NotFollowed::Unjudged),
        None => Ok(Some(restated)),
    }
}

/// A Private DICT as the program locates it: its size and offset, the operator stating them.
type Located = (i64, i64);

/// A DICT's entries, as (operand bytes, operator).
type Entries = Vec<(Vec<u8>, u16)>;

/// Each Private DICT the program locates, written again, and which one each DICT names.
struct Privates<'d> {
    /// Each Private DICT, read once however many DICTs name it, in the order first named; a Font
    /// DICT naming none is given the one empty DICT.
    written: Vec<Private<'d>>,
    /// The one a name-keyed program's Top DICT names, by index into `written`.
    of_top: Option<usize>,
    /// The one each Font DICT of a CID-keyed program names, by index into `written`.
    of_font_dicts: Vec<usize>,
}

impl<'d> Privates<'d> {
    /// The Private DICTs `top`, or each of `font_dicts` where the program is CID-keyed, name.
    fn read(
        data: &'d [u8],
        top: &[(Vec<u8>, u16)],
        font_dicts: Option<&[Entries]>,
    ) -> Option<Self> {
        let mut indices: BTreeMap<Located, usize> = BTreeMap::new();
        let mut written: Vec<Private<'d>> = Vec::new();
        let mut place = |located: Option<Located>| -> Option<usize> {
            // not a repair: a key of this map's, (0, -1) standing for no Private DICT located, which no
            // offset a file states can be.
            let key = located.unwrap_or((0, -1));
            if let Some(index) = indices.get(&key) {
                return Some(*index);
            }
            let private = match located {
                Some(located) => private_restated(data, located)?,
                None => Private::default(),
            };
            written.push(private);
            let index = written.len().saturating_sub(1);
            indices.insert(key, index);
            Some(index)
        };
        let located_by = |entries: &[(Vec<u8>, u16)]| {
            entries
                .iter()
                .find(|(_, op)| *op == OP_PRIVATE)
                .and_then(|(operands, _)| dict_two_ints(operands))
        };
        let (of_top, of_font_dicts) = match font_dicts {
            Some(dicts) => (
                None,
                dicts
                    .iter()
                    .map(|entries| place(located_by(entries)))
                    .collect::<Option<Vec<_>>>()?,
            ),
            None => (Some(place(Some(located_by(top)?))?), Vec::new()),
        };
        Some(Self {
            written,
            of_top,
            of_font_dicts,
        })
    }
}

/// The rebuild the module comment describes, or `None` where a structure it copies does not read.
fn restated(data: &[u8]) -> Option<Vec<u8>> {
    let layout = Layout::read(data)?;
    if layout.misstated.is_some() {
        return None;
    }
    let font_dicts: Option<Vec<Entries>> = match layout.fd_array_at {
        Some(at) => Some(
            index_items(data, at)?
                .into_iter()
                .map(dict_entries)
                .collect::<Option<Vec<_>>>()?,
        ),
        None => None,
    };
    let Privates {
        written,
        of_top,
        of_font_dicts,
    } = Privates::read(data, &layout.entries, font_dicts.as_deref())?;

    // Lengths first: every offset this writes is in the five-byte form, so none depends on a value.
    let top_len = layout
        .top_dict(Moved::by(0).fd_array_to(0).private_to(0, 0))
        .len();
    let new_index_len = 11usize.checked_add(top_len)?;
    let old_index_len = layout.top_index.end.checked_sub(layout.top_index.start)?;
    // not a repair: lengths and offsets of the program this writes; one that does not convert
    // declines the rebuild rather than stating another.
    let delta = i64::try_from(new_index_len)
        .ok()?
        .checked_sub(i64::try_from(old_index_len).ok()?)?;
    let end = i64::try_from(data.len()).ok()?.checked_add(delta)?;
    let font_dicts_restated = |at_of: &dyn Fn(usize) -> (i64, i64)| -> Vec<Vec<u8>> {
        font_dicts
            .iter()
            .flatten()
            .zip(&of_font_dicts)
            .map(|(entries, private)| {
                let mut entries = entries.clone();
                if !entries.iter().any(|(_, op)| *op == OP_PRIVATE) {
                    entries.push((Vec::new(), OP_PRIVATE));
                }
                let (size, at) = at_of(*private);
                dict_restated(&entries, Moved::by(0).private_to(size, at))
            })
            .collect()
    };
    let fd_array_len = if font_dicts.is_some() {
        let mut measured = Vec::new();
        push_index(&mut measured, &font_dicts_restated(&|_| (0, 0)));
        measured.len()
    } else {
        0
    };
    // not a repair: an offset of the program this writes, as above.
    let privates_from = end.checked_add(i64::try_from(fd_array_len).ok()?)?;
    let mut private_at = Vec::with_capacity(written.len());
    let mut at = privates_from;
    for private in &written {
        private_at.push(at);
        let len = private.dict.len().checked_add(private.subrs.len())?;
        // not a repair: as above.
        at = at.checked_add(i64::try_from(len).ok()?)?;
    }
    // not a repair: an index this function made into its own table always reaches an entry, and a
    // length that does not convert is past any program `checked_add` above admitted.
    let sized = |index: usize| -> (i64, i64) {
        let size = written.get(index).map_or(0, |private| {
            i64::try_from(private.dict.len()).unwrap_or(i64::MAX)
        });
        (size, private_at.get(index).copied().unwrap_or(0))
    };

    let mut moved = Moved::by(delta);
    if font_dicts.is_some() {
        moved = moved.fd_array_to(end);
    }
    if let Some(index) = of_top {
        let (size, at) = sized(index);
        moved = moved.private_to(size, at);
    }
    let top_dict = layout.top_dict(moved);
    // Many Private DICTs may locate one INDEX, and each is written a copy of it.
    let copies = written
        .iter()
        .try_fold(0usize, |sum, private| sum.checked_add(private.subrs.len()))?;
    if copies > PROGRAM_BYTES {
        return None;
    }
    let mut out = Vec::with_capacity(data.len().saturating_add(256));
    out.extend_from_slice(data.get(..layout.top_index.start)?);
    push_index(&mut out, std::slice::from_ref(&top_dict));
    out.extend_from_slice(data.get(layout.top_index.end..)?);
    if font_dicts.is_some() {
        push_index(&mut out, &font_dicts_restated(&sized));
    }
    for private in &written {
        out.extend_from_slice(&private.dict);
        out.extend_from_slice(private.subrs);
    }
    Some(out)
}

/// A Private DICT as it is written again, and the Local Subr INDEX copied directly after it.
#[derive(Default)]
struct Private<'a> {
    /// The DICT's bytes: what its `Private` operator's size counts.
    dict: Vec<u8>,
    /// The INDEX it locates, verbatim; empty where it locates none.
    subrs: &'a [u8],
}

/// The Private DICT at `located` written again: every entry kept but a delta array with no
/// operand and the removed `12 15`, its `Subrs` offset stated in the five-byte form as the DICT's own length, and the
/// Local Subr INDEX it located copied directly after it.
fn private_restated(data: &[u8], (size, at): Located) -> Option<Private<'_>> {
    // not a repair: an offset or size that does not convert locates no DICT, and the rebuild declines.
    let start = usize::try_from(at).ok()?;
    let bytes = data.get(start..start.checked_add(usize::try_from(size).ok()?)?)?;
    let entries = dict_entries(bytes)?;
    let mut subrs = None;
    let mut kept = Vec::new();
    for (operands, op) in entries {
        if (operands.is_empty() && DELTA_ARRAYS.contains(&op))
            || op == OP_REMOVED_FORCE_BOLD_THRESHOLD
        {
            continue;
        }
        if op == OP_SUBRS {
            // not a repair: a `Subrs` offset that does not convert locates no INDEX; the rebuild declines.
            let relative = usize::try_from(dict_int(&operands)?).ok()?;
            let extent = index_extent(data, start.checked_add(relative)?)?;
            subrs = Some(data.get(extent)?);
            continue;
        }
        kept.push((operands, op));
    }
    let mut dict = Vec::new();
    for (operands, op) in &kept {
        dict.extend_from_slice(operands);
        push_operator(&mut dict, *op);
    }
    // not a repair: a Private DICT stating no `Subrs` has no Local Subr INDEX to copy (section 16).
    let subrs = subrs.unwrap_or_default();
    if !subrs.is_empty() {
        // The offset is the DICT's own length, this entry included: five bytes and one.
        let relative = dict.len().checked_add(6)?;
        // not a repair: an offset of the program this writes, as `restated`'s are.
        dict.extend_from_slice(&int5(i64::try_from(relative).ok()?));
        push_operator(&mut dict, OP_SUBRS);
    }
    Some(Private { dict, subrs })
}
