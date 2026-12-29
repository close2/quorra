//! Which subroutines a kept charstring reaches, so that a `CFF ` subset keeps them (ADR 1449).
//!
//! A Type 2 charstring calls a subroutine by pushing its number and then `callsubr` (local) or
//! `callgsubr` (global); the operand is the subroutine's index less a bias that Adobe Technical
//! Note #5177 section 4.7 derives from how many subroutines the INDEX holds, and a subroutine may
//! call further ones up to ten deep. So the closure is found by running each kept charstring the
//! way an interpreter does — one operand stack shared across the calls, the stem hints counted so
//! that a `hintmask`'s data bytes are stepped over rather than read as operators — and noting
//! every subroutine entered.
//!
//! The walk follows only what it can know exactly. The arithmetic and storage operators of the
//! note's section 4.5 can compute a subroutine number rather than push it, and a reserved
//! operator has no meaning at all, so either answers [`Walk::Unfollowable`] and the writer keeps
//! every subroutine: a larger subset, never a glyph that draws wrong. An `endchar` with the
//! accented-character arguments of the note's Appendix C names two more glyphs by standard
//! code, which a CID-keyed program — what the subset is written as — cannot carry, so it answers
//! [`Walk::Seac`] with those arguments and the charstring's width, and the writer composes the
//! glyph's outline in their place (ADR 1486).

use std::collections::BTreeSet;

use crate::cff::{CHARSTRING_OPERATIONS, EVALUATOR_STACK, ProgramBudget, bias, small_operand};
use crate::upstream_defect::{Defect, type2_operands_missing, unimplemented_type2};

/// How deep subroutine calls nest before the walk stops following: Adobe Technical Note #5177's
/// Appendix B limit.
const MAX_DEPTH: usize = 10;

/// What walking one charstring found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Walk {
    /// Every subroutine the charstring reaches was noted.
    Followed,
    /// The charstring does something whose subroutine numbers the walk cannot know, or reads
    /// more than [`CHARSTRING_OPERATIONS`] operands and operators through its calls, or holds more
    /// than [`EVALUATOR_STACK`] operands at once.
    Unfollowable,
    /// The charstring ends in the accented-character form of `endchar`.
    Seac(Accented),
}

/// The accented-character form of `endchar`, `adx ady bchar achar endchar` (Adobe Technical Note
/// #5177, Appendix C), with what else the charstring stated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Accented {
    /// The width operand, the difference from the Private DICT's `nominalWidthX`, where the
    /// charstring states one (the note's section 4.1, Note 4).
    pub(super) width: Option<f64>,
    /// The accent's origin relative to the base's.
    pub(super) adx: f64,
    /// See [`Self::adx`].
    pub(super) ady: f64,
    /// The base glyph's code in `StandardEncoding`.
    pub(super) bchar: f64,
    /// The accent glyph's code in `StandardEncoding`.
    pub(super) achar: f64,
    /// Whether a path operator ran before the `endchar`: the note gives such a charstring no
    /// meaning beside its two components.
    pub(super) drew: bool,
}

/// A subroutine INDEX as the walk reads it: how many items it holds, which fixes the bias, and
/// each item's bytes.
///
/// A trait rather than a slice because two callers hold the INDEX two ways: the subsetter has
/// every item taken apart already, and the drawing path (`cff::upstream_defect`) reads one glyph
/// and so asks the dependency's own INDEX for the few items a charstring calls.
pub(crate) trait SubrIndex {
    /// How many items the INDEX holds.
    fn count(&self) -> usize;
    /// The item at `index`, where there is one.
    fn item(&self, index: usize) -> Option<&[u8]>;
}

impl SubrIndex for Vec<&[u8]> {
    fn count(&self) -> usize {
        self.len()
    }
    fn item(&self, index: usize) -> Option<&[u8]> {
        self.get(index).copied()
    }
}

impl SubrIndex for std::rc::Rc<[&[u8]]> {
    fn count(&self) -> usize {
        self.len()
    }
    fn item(&self, index: usize) -> Option<&[u8]> {
        self.get(index).copied()
    }
}

impl SubrIndex for skrifa::raw::ps::cff::index::Index<'_> {
    fn count(&self) -> usize {
        // not a repair: a count past the address space names no item either way.
        usize::try_from(Self::count(self)).unwrap_or(usize::MAX)
    }
    fn item(&self, index: usize) -> Option<&[u8]> {
        self.get(index)
    }
}

/// The subroutines of one program already proven to need no walk for the drawing path, kept per
/// font so that a subroutine many glyphs share is walked once rather than once per glyph (ADR
/// 4027).
///
/// A subroutine is kept here only when it is *clean*: it calls nothing, declares no stem, holds no hint mask, no `endchar` and none of section 4.4 to 4.6's operators, ends at `return`
/// or its last byte, and leaves the operand stack empty after a stack-clearing operator of its
/// own, having been entered with an empty one. Entered so again it finds no defect, and its whole
/// effect on the walk is an emptied stack — stems and the bytes a later mask holds are untouched —
/// so such a call is answered by emptying the stack. One entered with operands its caller left is
/// walked, since how many operands its first operator holds is then the caller's doing.
#[derive(Debug, Default)]
pub(crate) struct CleanSubrs {
    /// The Global Subr INDEX's clean leaves, by index.
    global: Vec<bool>,
    /// Each Local Subr INDEX's clean leaves, by the INDEX's offset in the program and index.
    local: std::collections::BTreeMap<usize, Vec<bool>>,
}

impl CleanSubrs {
    /// The two tables a walk over the global INDEX and the local one at `local_at` reads.
    pub(crate) fn tables(&mut self, local_at: usize) -> (&mut Vec<bool>, &mut Vec<bool>) {
        (&mut self.global, self.local.entry(local_at).or_default())
    }
}

/// The subroutines one Font DICT's charstrings may call, and those reached so far.
pub(crate) struct Reached<'a> {
    /// The Global Subr INDEX.
    pub(crate) global: &'a dyn SubrIndex,
    /// The Local Subr INDEX of the Font DICT the charstring is read against.
    pub(crate) local: &'a dyn SubrIndex,
    /// The global subroutines entered, by index.
    pub(crate) global_entered: BTreeSet<usize>,
    /// The local subroutines entered, by index.
    pub(crate) local_entered: BTreeSet<usize>,
    /// The first construction the walk met that the dependency's interpreter evaluates wrong
    /// (`crate::upstream_defect`, ADR 4027). The subsetter does not read it: a subset keeps the
    /// charstring as it stands, and the reader that draws the subset refuses the same glyph.
    pub(crate) defect: Option<Defect>,
    /// Whether the subroutines entered are noted: the subsetter's question, and not the drawing
    /// path's, whose walk runs once per glyph drawn and would pay a set insertion per call.
    notes: bool,
    /// The program's clean leaves, global then local, where the drawing path keeps them.
    clean: Option<(&'a mut Vec<bool>, &'a mut Vec<bool>)>,
}

/// Why a subroutine's run ended.
enum Flow {
    /// `return`, or the end of its bytes.
    Returned,
    /// `endchar`: the glyph is finished, whatever called this.
    Ended,
}

/// The interpreter state one charstring's walk carries through its calls.
struct Machine {
    /// The operand stack, whose values are shared between a caller and the subroutines it calls.
    stack: Vec<f64>,
    /// Stem hints declared so far, which fix how many data bytes a `hintmask` has.
    stems: usize,
    /// Whether a stack-clearing operator has run: only the first may carry the width.
    cleared: bool,
    /// The width operand the first stack-clearing operator carried, if it carried one.
    width: Option<f64>,
    /// Whether a path construction operator has run.
    drew: bool,
    /// What is left of [`CHARSTRING_OPERATIONS`] for this charstring and every call it makes.
    operations: u32,
}

impl Machine {
    /// Notes the width before the stack-clearing operator that `expected` operands belong to
    /// clears it: under Adobe Technical Note #5177 section 4.1, Note 4, the first such operator
    /// takes the width as one operand more than its own. `expected` is `None` for the stem
    /// operators, whose operands come in pairs, so the width is the odd one out.
    fn clearing(&mut self, expected: Option<usize>) {
        if !self.cleared {
            self.cleared = true;
            let extra = match expected {
                Some(count) => self.stack.len() > count,
                None => self.stack.len() % 2 == 1,
            };
            if extra {
                self.width = self.stack.first().copied();
            }
        }
    }

    /// A path construction operator, `operator`, which clears the stack; the three movetos may be
    /// the first stack-clearing operator and carry the width.
    fn path(&mut self, operator: u8) {
        match operator {
            21 => self.clearing(Some(2)),
            4 | 22 => self.clearing(Some(1)),
            _ => {}
        }
        self.drew = true;
        self.stack.clear();
    }

    /// `endchar`: four operands beyond a width are Appendix C's accented character.
    fn ended(&mut self) -> Result<Flow, Walk> {
        let accented = self.stack.len() >= 4;
        self.clearing(Some(if accented { 4 } else { 0 }));
        match self.stack.as_slice() {
            [.., adx, ady, bchar, achar] if accented => Err(Walk::Seac(Accented {
                width: self.width,
                adx: *adx,
                ady: *ady,
                bchar: *bchar,
                achar: *achar,
                drew: self.drew,
            })),
            _ => Ok(Flow::Ended),
        }
    }
}

impl<'a> Reached<'a> {
    /// A walk over the two INDEXes, nothing reached yet.
    pub(crate) fn new(global: &'a dyn SubrIndex, local: &'a dyn SubrIndex) -> Self {
        Self {
            global,
            local,
            global_entered: BTreeSet::new(),
            local_entered: BTreeSet::new(),
            defect: None,
            notes: true,
            clean: None,
        }
    }

    /// This walk, reading and filling the font's table of clean leaves.
    pub(crate) fn with_clean(
        mut self,
        global: &'a mut Vec<bool>,
        local: &'a mut Vec<bool>,
    ) -> Self {
        self.clean = Some((global, local));
        self
    }

    /// Whether subroutine `index` of the global or the local INDEX is a known clean subroutine.
    fn is_clean(&self, global: bool, index: usize) -> bool {
        self.clean.as_ref().is_some_and(|(g, l)| {
            let table: &Vec<bool> = if global { g } else { l };
            table.get(index).copied().unwrap_or(false)
        })
    }

    /// Notes subroutine `index` as a clean subroutine.
    fn mark_clean(&mut self, global: bool, index: usize) {
        if let Some((g, l)) = self.clean.as_mut() {
            let table: &mut Vec<bool> = if global { g } else { l };
            if table.len() <= index {
                table.resize(index.saturating_add(1), false);
            }
            table[index] = true;
        }
    }

    /// A walk that asks only for [`Self::defect`], noting no subroutine entered.
    pub(crate) fn for_defects(global: &'a dyn SubrIndex, local: &'a dyn SubrIndex) -> Self {
        Self {
            notes: false,
            ..Self::new(global, local)
        }
    }

    /// Walks one charstring, noting what it reaches.
    pub(crate) fn walk(&mut self, charstring: &[u8]) -> Walk {
        self.walk_given(charstring, CHARSTRING_OPERATIONS).0
    }

    /// [`Self::walk`] within what `program` has left of a writer's budget, and charged to it
    /// (review 2492's U10, ADR 5878).
    pub(crate) fn walk_within(&mut self, charstring: &[u8], program: &mut ProgramBudget) -> Walk {
        let allowance = program.allowance();
        let (walk, unspent) = self.walk_given(charstring, allowance);
        program.charge(allowance, unspent);
        walk
    }

    /// [`Self::walk`] given `operations`, and what it left of them.
    fn walk_given(&mut self, charstring: &[u8], operations: u32) -> (Walk, u32) {
        let mut machine = Machine {
            // Appendix B's 48 operands, and the one allocation the walk makes.
            stack: Vec::with_capacity(48),
            stems: 0,
            cleared: false,
            width: None,
            drew: false,
            operations,
        };
        let walk = match self.run(&mut machine, charstring, 0, None) {
            // The bytes end, or `return`, without the `endchar` section 3.1 has a glyph end with:
            // the interpreter runs one of its own over what is still held (ADR 11158).
            Ok(Flow::Returned) => {
                if let Some(name) = type2_operands_missing(14, machine.stack.len()) {
                    self.defect.get_or_insert(Defect::Operands(name));
                }
                Walk::Followed
            }
            Ok(Flow::Ended) => Walk::Followed,
            Err(stop) => stop,
        };
        (walk, machine.operations)
    }

    /// Runs `code` from its first byte, following calls.
    ///
    /// `this` is the subroutine `code` is, by INDEX and position, where it is one: a run that
    /// proves it a clean subroutine notes it so ([`CleanSubrs`]).
    fn run(
        &mut self,
        machine: &mut Machine,
        code: &[u8],
        depth: usize,
        this: Option<(bool, usize)>,
    ) -> Result<Flow, Walk> {
        let mut at = 0usize;
        // Whether this run is still a clean subroutine, and whether an operator of its own emptied the
        // stack.
        let mut leaf = this.is_some() && self.clean.is_some() && machine.stack.is_empty();
        let mut cleared_here = false;
        while let Some(&b0) = code.get(at) {
            machine.operations = machine
                .operations
                .checked_sub(1)
                .ok_or(Walk::Unfollowable)?;
            at = at.saturating_add(1);
            if let Some((value, next)) = operand(code, at, b0)? {
                // An operand the evaluator's stack would refuse ends the walk where the
                // operation budget does (`EVALUATOR_STACK`, review 2492's U12).
                if machine.stack.len() >= EVALUATOR_STACK {
                    return Err(Walk::Unfollowable);
                }
                machine.stack.push(value);
                at = next;
                continue;
            }
            if let Some(name) = type2_operands_missing(
                match b0 {
                    // not a repair: an escape the bytes end after is refused just below.
                    12 => 0x0c00 | u16::from(code.get(at).copied().unwrap_or(0)),
                    _ => u16::from(b0),
                },
                machine.stack.len(),
            ) {
                self.defect.get_or_insert(Defect::Operands(name));
                leaf = false;
            }
            match b0 {
                // callsubr, callgsubr.
                10 | 29 => {
                    leaf = false;
                    let (flow, _) = self.call(machine, b0 == 29, depth)?;
                    if let Flow::Ended = flow {
                        // Section 4.7 ends the glyph here; the dependency's interpreter returns to
                        // this caller and runs what follows the call, so bytes there are drawn by
                        // it and by no reading of the note (2345-T04). A tail that opens with
                        // `return` or `endchar` stops this run before it draws, and a caller above
                        // is asked of its own tail the same way (2471-M03).
                        let rest = code.get(at..).unwrap_or_default();
                        if !matches!(rest.first(), None | Some(11 | 14)) {
                            self.defect.get_or_insert(Defect::EndcharInsideCall);
                        }
                        return Ok(Flow::Ended);
                    }
                }
                // return.
                11 => {
                    if leaf
                        && cleared_here
                        && machine.stack.is_empty()
                        && let Some((global, index)) = this
                    {
                        self.mark_clean(global, index);
                    }
                    return Ok(Flow::Returned);
                }
                // endchar, in either of its forms.
                14 => return machine.ended(),
                // hstem, vstem, hstemhm, vstemhm: pairs of operands, each a stem; an odd one out
                // is the width.
                1 | 3 | 18 | 23 => {
                    leaf = false;
                    machine.clearing(None);
                    machine.stems = machine.stems.saturating_add(machine.stack.len() / 2);
                    machine.stack.clear();
                }
                // hintmask, cntrmask: operands still on the stack are an implied vstem, and a
                // bit per stem follows the operator, rounded up to whole bytes.
                19 | 20 => {
                    leaf = false;
                    machine.clearing(None);
                    machine.stems = machine.stems.saturating_add(machine.stack.len() / 2);
                    machine.stack.clear();
                    at = at.saturating_add(machine.stems.saturating_add(7) / 8);
                }
                // The two-byte operators: the four flex forms and the deprecated dotsection
                // clear the stack; every other one is arithmetic, storage or reserved.
                12 => {
                    let b1 = code.get(at).copied().ok_or(Walk::Unfollowable)?;
                    at = at.saturating_add(1);
                    if matches!(b1, 0 | 34..=37) {
                        machine.drew |= b1 != 0;
                        machine.stack.clear();
                        cleared_here = true;
                    } else {
                        // Sections 4.4 to 4.6's operators the dependency's interpreter answers by
                        // clearing the stack (2345-T02), named for the drawing path.
                        if let Some(name) = unimplemented_type2(b1) {
                            self.defect.get_or_insert(Defect::Type2Operator(name));
                        }
                        return Err(Walk::Unfollowable);
                    }
                }
                // The path construction operators, each of which clears the stack.
                4..=8 | 21 | 22 | 24..=27 | 30 | 31 => {
                    machine.path(b0);
                    cleared_here = true;
                }
                // Reserved: 0, 2, 9, 13, 15, 16, 17.
                _ => return Err(Walk::Unfollowable),
            }
        }
        if leaf
            && cleared_here
            && machine.stack.is_empty()
            && let Some((global, index)) = this
        {
            self.mark_clean(global, index);
        }
        Ok(Flow::Returned)
    }

    /// `callsubr` or `callgsubr`: the subroutine the operand on the stack names, run, or
    /// answered from [`CleanSubrs`] by emptying the stack where it is a known clean subroutine.
    ///
    /// Returns how the subroutine's run ended and which subroutine it was.
    fn call(
        &mut self,
        machine: &mut Machine,
        global: bool,
        depth: usize,
    ) -> Result<(Flow, Option<(bool, usize)>), Walk> {
        let operand = machine.stack.pop().ok_or(Walk::Unfollowable)?;
        let index = self.index(operand, global).ok_or(Walk::Unfollowable)?;
        if machine.stack.is_empty() && self.is_clean(global, index) {
            machine.stack.clear();
            machine.cleared = true;
            machine.drew = true;
            return Ok((Flow::Returned, Some((global, index))));
        }
        if depth >= MAX_DEPTH {
            return Err(Walk::Unfollowable);
        }
        let subr = if global {
            if self.notes {
                self.global_entered.insert(index);
            }
            self.global.item(index)
        } else {
            if self.notes {
                self.local_entered.insert(index);
            }
            self.local.item(index)
        }
        .ok_or(Walk::Unfollowable)?;
        self.run(
            machine,
            subr,
            depth.saturating_add(1),
            Some((global, index)),
        )
        .map(|flow| (flow, Some((global, index))))
    }

    /// The INDEX position a call's operand names, the bias added back.
    fn index(&self, operand: f64, global: bool) -> Option<usize> {
        if operand.fract() != 0.0 {
            return None;
        }
        let count = if global {
            self.global.count()
        } else {
            self.local.count()
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an integral operand, which a charstring states in at most 32 bits"
        )]
        let operand = operand as i64;
        usize::try_from(operand.checked_add(bias(count))?).ok()
    }
}

/// How many bytes the operand that begins with a byte takes, that byte among them; 0 where the
/// byte is an operator (Adobe Technical Note #5177, section 3.2, Table 1).
static OPERAND_BYTES: [u8; 256] = {
    let mut bytes = [0; 256];
    let mut b0 = 0;
    while b0 < bytes.len() {
        bytes[b0] = match b0 {
            28 => 3,
            32..=246 => 1,
            247..=254 => 2,
            255 => 5,
            _ => 0,
        };
        b0 += 1;
    }
    bytes
};

/// Whether one loop over `code`'s bytes is enough to say that the walk finds no [`Defect`] in it.
///
/// Most glyphs of an embedded subset call nothing and use no escaped operator, and such a
/// charstring needs no operand's value: what [`type2_operands_missing`] is asked is how many
/// operands are held, and a mask's length follows from how many the stem hints took. So this
/// counts where [`Reached::walk`] keeps a stack. `false` says nothing about the glyph: the walk is
/// then asked, for a call, an escape, a reserved operator, and an operator without its operands,
/// which the walk names.
///
/// `true` is the walk's own answer because the count here is the depth of the walk's stack at
/// every operator both reach, and the walk only ever stops sooner: past [`EVALUATOR_STACK`]
/// operands, or inside an operand the bytes end in, after which there is no operator to ask about.
/// Its operation budget never tells the two apart: an operation is a byte at least, and a `code` of
/// more bytes than [`CHARSTRING_OPERATIONS`] is left to the walk, which stops there. Without that
/// a glyph would cost its length, and an INDEX may give thousands of glyphs the same long bytes.
///
/// Every glyph drawn is asked, so this is on the path to page one: over the 130 glyphs of a
/// first page's four fonts the walk executed 369 thousand instructions, and this executes 126
/// thousand (ADR 10578). [`OPERAND_BYTES`] is a fifth of what is left: in a program of this loop
/// alone, matching each byte's range instead took 126 thousand where the table takes 101. What it
/// costs a reader is a second loop that knows Type 2's tokens; the tests below hold the two to one
/// answer.
pub(crate) fn plainly_sound(code: &[u8]) -> bool {
    if !u32::try_from(code.len()).is_ok_and(|bytes| bytes <= CHARSTRING_OPERATIONS) {
        return false;
    }
    // None of the three passes a few times the length of `code`, so none can wrap: the plain
    // addition is what keeps an operand to a handful of instructions.
    let mut at = 0usize;
    let mut held = 0usize;
    let mut stems = 0usize;
    while let Some(&b0) = code.get(at) {
        let operand = OPERAND_BYTES[usize::from(b0)];
        if operand > 0 {
            held = held.wrapping_add(1);
            at = at.wrapping_add(usize::from(operand));
            continue;
        }
        at = at.wrapping_add(1);
        match b0 {
            // hstem, vstem, hstemhm, vstemhm.
            1 | 3 | 18 | 23 => stems = stems.wrapping_add(held / 2),
            // hintmask, cntrmask: an implied vstem, then a bit for each stem.
            19 | 20 => {
                stems = stems.wrapping_add(held / 2);
                at = at.wrapping_add(stems.div_ceil(8));
            }
            // The path construction operators.
            4..=8 | 21 | 22 | 24..=27 | 30 | 31 => {
                if type2_operands_missing(u16::from(b0), held).is_some() {
                    return false;
                }
            }
            // endchar and return end the walk, whatever follows them.
            14 | 11 => break,
            _ => return false,
        }
        held = 0;
    }
    // Where no `endchar` is written the interpreter runs one of its own.
    type2_operands_missing(14, held).is_none()
}

/// The operand whose first byte `b0` is, read from `code` where its further bytes begin at `at`
/// (Adobe Technical Note #5177, section 3.2), with where the next token begins; `None` where `b0`
/// is an operator.
fn operand(code: &[u8], at: usize, b0: u8) -> Result<Option<(f64, usize)>, Walk> {
    Ok(Some(match b0 {
        32..=254 => {
            let b1 = code.get(at).copied().unwrap_or(0);
            let (value, width) = small_operand(b0, b1);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a two-byte operand is at most 1131 in magnitude"
            )]
            (value as f64, at.saturating_add(width.saturating_sub(1)))
        }
        28 => {
            let bytes = code
                .get(at..at.saturating_add(2))
                .ok_or(Walk::Unfollowable)?;
            (
                f64::from(i16::from_be_bytes([bytes[0], bytes[1]])),
                at.saturating_add(2),
            )
        }
        255 => {
            let bytes = code
                .get(at..at.saturating_add(4))
                .ok_or(Walk::Unfollowable)?;
            let fixed = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            (f64::from(fixed) / 65536.0, at.saturating_add(4))
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::{CHARSTRING_OPERATIONS, EVALUATOR_STACK, Reached, Walk, plainly_sound};
    use crate::upstream_defect::Defect;

    /// Ten global subroutines, each calling the next `k` times by its biased number.
    fn fan_out(k: usize) -> Vec<Vec<u8>> {
        (0u8..10)
            .map(|level| {
                let mut subr = Vec::new();
                if level < 9 {
                    for _ in 0..k {
                        // Subroutine `i` under section 4.7's bias of 107 is the one-byte `i + 32`.
                        subr.extend([level.saturating_add(33), 29]);
                    }
                }
                subr.push(11);
                subr
            })
            .collect()
    }

    fn walk(global: &[Vec<u8>]) -> Walk {
        let global: Vec<&[u8]> = global.iter().map(Vec::as_slice).collect();
        let local: Vec<&[u8]> = Vec::new();
        Reached::new(&global, &local).walk(&[32, 29, 14])
    }

    /// Review 2471-M03: after a subroutine's `endchar` the dependency's interpreter runs the
    /// caller's tail, so a tail that draws is T04's defect; one that opens with `endchar` or
    /// `return` stops before it draws and is none. Global subroutine 0 is `endchar`, called by
    /// its biased number `-107` (byte 32).
    #[test]
    fn a_tail_after_an_ending_subroutine_is_a_defect_only_where_it_draws() {
        use crate::upstream_defect::Defect;
        let ending: &[u8] = &[14];
        let global: Vec<&[u8]> = vec![ending];
        let local: Vec<&[u8]> = Vec::new();
        let defect = |charstring: &[u8]| {
            let mut reached = Reached::for_defects(&global, &local);
            reached.walk(charstring);
            reached.defect
        };
        assert_eq!(defect(&[32, 29]), None, "no tail");
        assert_eq!(defect(&[32, 29, 11]), None, "a lone return");
        assert_eq!(defect(&[32, 29, 14]), None, "a tail of endchar alone");
        // `100 100 rmoveto 50 hlineto endchar`, the reproducer's drawn tail.
        assert_eq!(
            defect(&[32, 29, 239, 239, 21, 189, 6, 14]),
            Some(Defect::EndcharInsideCall)
        );
    }

    #[test]
    fn a_fan_out_past_the_operation_budget_keeps_every_subroutine() {
        // Five calls a level enter the last subroutine about 5^9 times, each call two operations:
        // past `CHARSTRING_OPERATIONS`, so the walk gives up and the writer keeps everything.
        assert!(
            5usize.pow(9).saturating_mul(2) > usize::try_from(CHARSTRING_OPERATIONS).unwrap_or(0)
        );
        assert_eq!(walk(&fan_out(5)), Walk::Unfollowable);
        assert_eq!(walk(&fan_out(3)), Walk::Followed);
    }

    /// Review 2492's U12: operands past the evaluator's stack end the walk as they end the
    /// evaluator, rather than being held as far as the operation budget allows; the control holds
    /// one pair fewer than the stack and is followed.
    #[test]
    fn operands_past_the_evaluator_stack_end_the_walk() {
        // `hstem` takes its operands in pairs, then `endchar`.
        let charstring = |operands: usize| {
            let mut charstring = vec![139_u8; operands];
            charstring.extend([1, 14]);
            charstring
        };
        let none: Vec<&[u8]> = Vec::new();
        let reached = |charstring: &[u8]| Reached::new(&none, &none).walk(charstring);
        assert_eq!(reached(&charstring(100_000)), Walk::Unfollowable);
        assert_eq!(reached(&charstring(EVALUATOR_STACK - 1)), Walk::Followed);
    }

    /// What the walk finds in `charstring`, over a program with one global subroutine that ends
    /// the glyph and one local one that draws a line.
    fn walked(charstring: &[u8]) -> Option<Defect> {
        let global: Vec<&[u8]> = vec![&[14]];
        let local: Vec<&[u8]> = vec![&[149, 5, 11]];
        let mut reached = Reached::for_defects(&global, &local);
        reached.walk(charstring);
        reached.defect
    }

    /// A xorshift generator from a fixed seed, so that a failure is the same on every machine.
    struct Numbers(u64);

    impl Numbers {
        fn below(&mut self, end: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            let end = u64::try_from(end).expect("small");
            usize::try_from(self.0.checked_rem(end).expect("a range of one or more"))
                .expect("small")
        }

        fn byte(&mut self) -> u8 {
            u8::try_from(self.below(256)).expect("below 256")
        }
    }

    /// Up to thirty operators of Technical Note #5177 that the one loop knows, each after up to
    /// fourteen operands in any of section 3.2's encodings, so that sound and missing operands
    /// both occur; a mask is followed by the bytes its stems ask for.
    fn whole_tokens(numbers: &mut Numbers) -> Vec<u8> {
        const OPERATORS: [u8; 20] = [
            1, 3, 18, 23, 19, 20, 4, 5, 6, 7, 8, 21, 22, 24, 25, 26, 27, 30, 31, 14,
        ];
        let mut charstring = Vec::new();
        let mut stems = 0usize;
        for _ in 0..=numbers.below(30) {
            let operands = numbers.below(15);
            for _ in 0..operands {
                match numbers.below(6) {
                    0 => charstring.extend([28, numbers.byte(), numbers.byte()]),
                    1 => charstring.extend([
                        255,
                        numbers.byte(),
                        numbers.byte(),
                        numbers.byte(),
                        numbers.byte(),
                    ]),
                    2 => charstring
                        .extend([247u8.saturating_add(numbers.byte() % 8), numbers.byte()]),
                    _ => charstring.push(32u8.saturating_add(numbers.byte() % 215)),
                }
            }
            let operator = OPERATORS[numbers.below(OPERATORS.len())];
            charstring.push(operator);
            if matches!(operator, 1 | 3 | 18 | 23 | 19 | 20) {
                stems = stems.saturating_add(operands / 2);
            }
            if matches!(operator, 19 | 20) {
                charstring.extend((0..stems.div_ceil(8)).map(|_| numbers.byte()));
            }
        }
        charstring
    }

    /// Over charstrings whose every token the one loop knows, it and the walk give one answer,
    /// both ways round: nothing the loop knows is left to the walk without cause.
    #[test]
    fn one_loop_and_the_walk_agree_on_every_charstring_of_plain_tokens() {
        let mut numbers = Numbers(0x3407);
        let mut sound = 0usize;
        for _ in 0..50_000 {
            let charstring = whole_tokens(&mut numbers);
            let defect = walked(&charstring);
            assert_eq!(
                plainly_sound(&charstring),
                defect.is_none(),
                "{defect:?} in {charstring:?}"
            );
            sound += usize::from(defect.is_none());
        }
        assert!((5_000..45_000).contains(&sound), "{sound} were sound");
    }

    /// Over the same charstrings with a byte lost, changed or added, and over bytes of no pattern —
    /// where a mask, an escape, a call or a cut token may be anything — the loop never answers for
    /// a glyph the walk refuses.
    #[test]
    fn one_loop_never_answers_for_a_glyph_the_walk_refuses() {
        let mut numbers = Numbers(0x2345);
        let mut answered = 0usize;
        let mut refused = 0usize;
        for round in 0..100_000 {
            let mut charstring = if round % 4 == 0 {
                (0..numbers.below(40)).map(|_| numbers.byte()).collect()
            } else {
                whole_tokens(&mut numbers)
            };
            if !charstring.is_empty() {
                let at = numbers.below(charstring.len());
                match round % 3 {
                    0 => drop(charstring.remove(at)),
                    1 => charstring[at] = numbers.byte(),
                    _ => charstring.insert(at, numbers.byte() % 32),
                }
            }
            let defect = walked(&charstring);
            let plain = plainly_sound(&charstring);
            assert!(
                !plain || defect.is_none(),
                "{defect:?} in {charstring:?}, answered for without a walk"
            );
            answered += usize::from(plain);
            refused += usize::from(defect.is_some());
        }
        assert!(answered > 5_000 && refused > 5_000, "{answered}, {refused}");
    }

    /// The forms the loop has to leave to the walk, and the edges it answers for itself.
    #[test]
    fn one_loop_leaves_a_call_an_escape_and_a_missing_operand_to_the_walk() {
        let left: [(&str, &[u8]); 6] = [
            ("callsubr", &[139, 22, 32, 10, 14]),
            ("callgsubr", &[139, 22, 32, 29, 14]),
            ("flex", &[139, 22, 149, 12, 35, 14]),
            ("reserved", &[139, 22, 2, 14]),
            ("hmoveto of nothing", &[22, 14]),
            ("endchar of two", &[139, 139, 14]),
        ];
        for (what, charstring) in left {
            assert!(!plainly_sound(charstring), "{what}");
        }
        let answered: [(&str, &[u8]); 9] = [
            ("nothing", &[]),
            ("a short number cut", &[139, 22, 28, 0]),
            ("a two-byte number cut", &[139, 22, 247]),
            ("a fixed number cut", &[139, 22, 255, 0, 0, 0]),
            ("a mask cut", &[139, 139, 1, 19]),
            ("a mask of no stem", &[19, 139, 22, 14]),
            // Nine stems take two bytes, here the bytes of an `hmoveto` with nothing under it.
            (
                "a mask of nine stems",
                &[
                    139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139, 139,
                    139, 139, 18, 19, 22, 22, 139, 22, 14,
                ],
            ),
            ("bytes after endchar", &[14, 22]),
            ("endchar's accented form", &[139, 139, 139, 139, 14]),
        ];
        for (what, charstring) in answered {
            assert!(plainly_sound(charstring), "{what}");
            assert_eq!(walked(charstring), None, "{what}");
        }
    }

    /// A charstring of more bytes than a glyph may spend operations is the walk's, which stops at
    /// that many; the loop would read it to its end (review 3426, C01).
    #[test]
    fn a_charstring_longer_than_the_operation_budget_is_left_to_the_walk() {
        let most = usize::try_from(CHARSTRING_OPERATIONS).expect("a million fits");
        let repeated = |times: usize| [139, 22].repeat(times);
        assert!(plainly_sound(&repeated(most / 2)));
        let longer = repeated(most / 2 + 1);
        assert!(!plainly_sound(&longer));
        assert_eq!(walked(&longer), None);
    }
}
