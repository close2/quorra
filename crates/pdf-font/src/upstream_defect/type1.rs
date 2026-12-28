//! A walk of one Type 1 charstring, through its `Subrs` calls and a `seac`'s two components, far
//! enough to tell whether it reaches 2345-T01, T04, T08 or T09 (ADR 4027, ADR 10425).
//!
//! The walk reads the plain charstring (Adobe Type 1 Font Format chapter 6's encoding, after
//! chapter 7's decryption) and asks the dependency's parsed program for the subroutines and the
//! `seac` components, which [`CharstringContext`] hands out as the interpreter itself receives
//! them. It keeps an operand stack only as far as a subroutine number, a `seac`'s operands and
//! the stack depth below an `OtherSubrs` call need it, and it clears the stack wherever the
//! interpreter does. Whatever it cannot follow — a subroutine the program does not hold, a
//! multiple master blend, ten levels of calls, the operation budget, a stack the evaluator would
//! refuse, a `seac` inside a `seac`'s component — ends the walk with the defects found so far, and
//! the interpreter is asked as before.

use skrifa::raw::ps::cs::CharstringContext;
use skrifa::raw::ps::type1::Type1Font;

use super::{Defect, curves_of_four};
use crate::cff::{EVALUATOR_STACK, ProgramBudget, small_operand};

/// How deep `callsubr` nests before the walk stops following: the Type 1 Font Format's limit of
/// ten levels for subroutine calls.
const MAX_DEPTH: usize = 10;

/// What the interpreter's stack holds at the end of a flex: the moves' seven coordinate pairs,
/// the control height and the end point (chapter 8).
const FLEX_OPERANDS: usize = 17;

/// Why a run of bytes ended.
enum Flow {
    /// `return`, or the end of the bytes.
    Returned,
    /// `endchar` or `seac`: the glyph is finished, whatever called this.
    Ended,
}

/// The walk cannot go on, and what it found so far is its answer.
struct Stop;

/// An `OtherSubrs` call whose results the dependency's interpreter does not hand back, and the
/// `pop`s read after it so far.
struct Pending {
    /// How many arguments the call took.
    arguments: usize,
    /// How many operands stood below them on the stack.
    below: usize,
    /// How many `pop`s have followed it.
    pops: usize,
}

/// The walk's state, carried through calls and components.
struct Walk<'f> {
    /// The parsed program, for `Subrs`, the `seac` components and the weight vector.
    font: &'f Type1Font,
    /// The `BuildChar` operand stack.
    stack: Vec<f64>,
    /// The PostScript operand stack an `OtherSubrs` procedure leaves its results on, which `pop`
    /// moves to [`Self::stack`] (chapter 8).
    results: Vec<f64>,
    /// The last `OtherSubrs` call the interpreter drops the results of, until the operator after
    /// its `pop`s.
    pending: Option<Pending>,
    /// The operands the interpreter's stack holds beneath [`Self::stack`] while a flex is open, its
    /// moves adding theirs instead of moving (chapter 8); `None` outside one.
    flex: Option<usize>,
    /// The side bearing the glyph's `hsbw` or `sbw` stated, which a `seac`'s placement uses.
    sbx: f64,
    /// Whether the run is a `seac` accent placed away from the base's origin.
    offset_accent: bool,
    /// Whether `setcurrentpoint` has run in such an accent.
    point_set: bool,
    /// Whether the run is one of a `seac`'s two components.
    ///
    /// The Type 1 Font Format's `seac` composes two characters of the font, a base and an accent,
    /// each by its code in Adobe `StandardEncoding`; it is the accented character, and nothing in
    /// the format makes a component one too. `read-fonts`' evaluator refuses a `seac` inside a
    /// component (its own `in_seac`), and a walk that followed one would follow `0 0 0 65 65 seac`
    /// in glyph `A` into itself until the stack was gone (review 2492, U01), so the walk stops
    /// there and the evaluator's refusal is the answer.
    in_seac: bool,
    /// The first defect met.
    defect: Option<Defect>,
    /// What is left for the glyph and every call it makes of what the walk was given: a glyph's
    /// [`crate::cff::CHARSTRING_OPERATIONS`], or less where its program has less left.
    operations: u32,
}

/// The defect `charstring`, a plain Type 1 charstring of `font`, reaches, where it reaches one.
///
/// The walk is given what `program` has left of its glyph's share and charged what it read; a
/// reader's caller hands it a budget of its own, a writer the one it walks the program with
/// (ADR 5878).
pub(crate) fn defect(
    charstring: &[u8],
    font: &Type1Font,
    program: &mut ProgramBudget,
) -> Option<Defect> {
    let allowance = program.allowance();
    let mut walk = Walk::new(font, allowance);
    // Whatever the walk ends in, the defect it met on the way is the answer.
    let _ = walk.run(charstring, 0);
    walk.settle(false);
    program.charge(allowance, walk.operations);
    walk.defect
}

impl<'f> Walk<'f> {
    /// A walk of `font`'s glyphs from an empty stack, given `operations`.
    fn new(font: &'f Type1Font, operations: u32) -> Self {
        Self {
            font,
            stack: Vec::new(),
            results: Vec::new(),
            pending: None,
            flex: None,
            sbx: 0.0,
            offset_accent: false,
            point_set: false,
            in_seac: false,
            defect: None,
            operations,
        }
    }

    /// Notes `defect` unless an earlier one was met.
    fn found(&mut self, defect: Defect) {
        self.defect.get_or_insert(defect);
    }

    /// Decides the pending `OtherSubrs` call once the token after its `pop`s is read.
    ///
    /// The interpreter drops the call's arguments and its `pop` does nothing, so the operator
    /// after the `pop`s reads the operands below the arguments instead of the results. One shape
    /// comes out right by accident and is every hinted font's hint replacement,
    /// `subr# 1 3 callothersubr pop callsubr` on an otherwise empty stack: the interpreter's
    /// empty stack answers `callsubr` from its first slot, which still holds `subr#`.
    fn settle(&mut self, next_is_callsubr: bool) {
        if let Some(pending) = self.pending.take() {
            let by_accident = pending.pops == 1
                && pending.arguments == 1
                && pending.below == 0
                && next_is_callsubr;
            if pending.pops > 0 && !by_accident {
                self.found(Defect::OtherSubrResults);
            }
        }
    }

    /// Pops one operand, or `Stop` where the stack is empty.
    fn pop(&mut self) -> Result<f64, Stop> {
        self.stack.pop().ok_or(Stop)
    }

    /// Clears the operand stack, as most operators do, and with it whatever an open flex had
    /// gathered there.
    fn clear(&mut self) {
        self.stack.clear();
        if let Some(gathered) = &mut self.flex {
            *gathered = 0;
        }
    }

    /// Notes `operator` where the stack holds fewer operands than it takes and the interpreter
    /// would draw from numbers left over from before ([`Defect::Operands`]).
    ///
    /// `hsbw` and `sbw` are not asked: each is a glyph's first command, before which the
    /// interpreter's stack holds only the zeros it began with. A move inside a flex adds what it
    /// has to the flex's count, which the flex's end is asked of.
    fn ask_operands(&mut self, operator: u16) {
        let held = self.stack.len();
        let (name, drawn) = match operator {
            VMOVETO => ("vmoveto", self.flex.is_some() || held >= 1),
            HMOVETO => ("hmoveto", self.flex.is_some() || held >= 1),
            RMOVETO => ("rmoveto", self.flex.is_some() || held >= 2),
            RLINETO => ("rlineto", held.is_multiple_of(2)),
            VHCURVETO => ("vhcurveto", curves_of_four(held)),
            HVCURVETO => ("hvcurveto", curves_of_four(held)),
            CALLSUBR => ("callsubr", held >= 1),
            DIV => ("div", held >= 2),
            CALLOTHERSUBR => ("callothersubr", held >= 2),
            SEAC => ("seac", held >= 5),
            SETCURRENTPOINT => ("setcurrentpoint", held >= 2),
            _ => return,
        };
        if !drawn {
            self.found(Defect::Operands(name));
        }
    }

    /// Runs `code` from its first byte, following calls.
    fn run(&mut self, code: &[u8], depth: usize) -> Result<Flow, Stop> {
        let mut at = 0usize;
        while let Some(&b0) = code.get(at) {
            self.operations = self.operations.checked_sub(1).ok_or(Stop)?;
            at = at.saturating_add(1);
            // Chapter 6.2's number encoding, which Type 2 kept for these bytes.
            let number = match b0 {
                32..=254 => {
                    // not a repair: a second byte past the end reads as the interpreter reads it,
                    // and the walk ends at the next byte either way.
                    let (value, width) = small_operand(b0, code.get(at).copied().unwrap_or(0));
                    at = at.saturating_add(width.saturating_sub(1));
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a two-byte operand is at most 1131 in magnitude"
                    )]
                    Some(value as f64)
                }
                255 => {
                    let bytes = code.get(at..at.saturating_add(4)).ok_or(Stop)?;
                    at = at.saturating_add(4);
                    Some(f64::from(i32::from_be_bytes([
                        bytes[0], bytes[1], bytes[2], bytes[3],
                    ])))
                }
                _ => None,
            };
            if let Some(value) = number {
                self.settle(false);
                // An operand the evaluator's stack would refuse ends the walk where the operation
                // budget does (`EVALUATOR_STACK`, review 2492's U12).
                if self.stack.len() >= EVALUATOR_STACK {
                    return Err(Stop);
                }
                self.stack.push(value);
                continue;
            }
            let operator = if b0 == 12 {
                let b1 = *code.get(at).ok_or(Stop)?;
                at = at.saturating_add(1);
                0x0c00 | u16::from(b1)
            } else {
                u16::from(b0)
            };
            // `pop` is the one operator read as part of the call it follows.
            if operator != POP {
                self.settle(operator == CALLSUBR);
            }
            self.ask_operands(operator);
            match operator {
                CALLSUBR => {
                    if depth >= MAX_DEPTH {
                        return Err(Stop);
                    }
                    let index = self.pop()?;
                    // not a repair: a subroutine the program does not hold ends the walk (`Stop`).
                    let subr = integral(index).and_then(|index| self.font.subr(index).ok());
                    let subr = subr.ok_or(Stop)?;
                    if let Flow::Ended = self.run(subr, depth.saturating_add(1))? {
                        // The format ends the glyph at `endchar` wherever it runs; the interpreter
                        // returns to this caller and runs what follows the call (2345-T04). A
                        // tail that opens with `return` or `endchar` stops this run before it
                        // draws, and a caller above is asked of its own tail the same way
                        // (2471-M03).
                        // not a repair: `at` is never past the end, so the slice always exists.
                        let rest = code.get(at..).unwrap_or_default();
                        let tail = rest.first().copied().map(u16::from);
                        if !matches!(tail, None | Some(RETURN | ENDCHAR)) {
                            self.found(Defect::EndcharInsideCall);
                        }
                        return Ok(Flow::Ended);
                    }
                }
                RETURN => return Ok(Flow::Returned),
                ENDCHAR => return Ok(Flow::Ended),
                HSBW | SBW => {
                    // not a repair: `hsbw` with no operands moves nothing in the interpreter either.
                    self.sbx = self.stack.first().copied().unwrap_or(0.0);
                    self.clear();
                }
                SEAC => {
                    self.seac(depth)?;
                    return Ok(Flow::Ended);
                }
                DIV => {
                    let divisor = self.pop()?;
                    let dividend = self.pop()?;
                    self.stack.push(dividend / divisor);
                }
                CALLOTHERSUBR => self.call_other_subr()?,
                POP => {
                    let result = self.results.pop().ok_or(Stop)?;
                    self.stack.push(result);
                    if let Some(pending) = &mut self.pending {
                        pending.pops = pending.pops.saturating_add(1);
                    }
                }
                SETCURRENTPOINT => {
                    self.point_set |= self.offset_accent;
                    self.clear();
                }
                RMOVETO | HMOVETO | VMOVETO | RLINETO | HLINETO | VLINETO | RRCURVETO
                | VHCURVETO | HVCURVETO => {
                    if self.point_set {
                        self.found(Defect::AccentPointWithoutOffset);
                    }
                    self.path(operator);
                }
                // The hints, `closepath`, `dotsection` and every reserved operator: each clears
                // the interpreter's stack, and none moves a point.
                _ => self.clear(),
            }
        }
        Ok(Flow::Returned)
    }

    /// Empties the stack after a path operator; a move inside a flex leaves its operands to the
    /// flex, two of them whichever move it is, since the interpreter adds the 0 of a horizontal
    /// or vertical one.
    fn path(&mut self, operator: u16) {
        let held = self.stack.len();
        if let (Some(gathered), RMOVETO | HMOVETO | VMOVETO) = (&mut self.flex, operator) {
            let zero = usize::from(operator != RMOVETO);
            *gathered = gathered.saturating_add(held).saturating_add(zero);
            self.stack.clear();
        } else {
            self.clear();
        }
    }

    /// `callothersubr`: `arg1 … argn n othersubr# callothersubr` (chapter 8), the calls the
    /// interpreter models told apart from those whose results it drops.
    fn call_other_subr(&mut self) -> Result<(), Stop> {
        let which = self.pop()?;
        // not a repair: a count that is no index ends the walk (`Stop`).
        let count = integral(self.pop()?).and_then(|n| usize::try_from(n).ok());
        let count = count.ok_or(Stop)?;
        let entry = integral(which);
        if (entry, count) == (Some(0), 3) {
            // Chapter 8: seven coordinate pairs, then the control height and the end point.
            // not a repair: with no flex open, the interpreter's stack holds this walk's alone.
            let gathered = self.flex.take().unwrap_or(0);
            if gathered.saturating_add(self.stack.len()) < FLEX_OPERANDS {
                self.found(Defect::Operands("callothersubr"));
            }
        }
        let from = self.stack.len().checked_sub(count).ok_or(Stop)?;
        let arguments = self.stack.split_off(from);
        self.results.clear();
        match (entry, count) {
            // The end of a flex: the interpreter draws the two curves and leaves the end point
            // for the two `pop`s and `setcurrentpoint`, as entry 0 does.
            (Some(0), 3) => {
                let (x, y) = (arguments[1], arguments[2]);
                self.results.extend([y, x]);
            }
            // The start of a flex, which returns nothing.
            (Some(1), 0) => self.flex = Some(0),
            // Counter control: the interpreter clears the stack.
            (Some(12 | 13), _) => self.clear(),
            // A multiple master blend, which the interpreter computes; the walk does not.
            (Some(14..=18), _) if self.font.weight_vector().len() > 1 => return Err(Stop),
            // Every other entry, hint replacement's 3 among them: the interpreter drops the
            // arguments, where the procedure leaves its results for the `pop`s. Entry 3 returns
            // its argument; an entry the program defines for itself is read, as the interpreter
            // reads it, as one that returns its arguments.
            _ => {
                self.results.extend(arguments.iter().rev());
                self.pending = Some(Pending {
                    arguments: count,
                    below: self.stack.len(),
                    pops: 0,
                });
            }
        }
        Ok(())
    }

    /// `asb adx ady bchar achar seac`: the base and then the accent, each run from an empty
    /// stack, the accent placed at `adx − asb` plus the glyph's own side bearing across and `ady`
    /// up, as the interpreter places it.
    ///
    /// That is the format's reading, corrected: Adobe Technical Note #5015's errata (section 6)
    /// make `adx` and `ady` the offset between the two characters' left sidebearing points, where
    /// the book wrote their origins. The base's sidebearing is the accented character's own, which
    /// the book requires to be the same, and the accent's is `asb` (ADR 10425).
    fn seac(&mut self, depth: usize) -> Result<(), Stop> {
        if self.in_seac {
            return Err(Stop);
        }
        let achar = self.pop()?;
        let bchar = self.pop()?;
        let ady = self.pop()?;
        let adx = self.pop()?;
        let asb = self.pop()?;
        let codes = integral(bchar).zip(integral(achar)).ok_or(Stop)?;
        let [base, accent] = self
            .font
            .seac_components(codes.0, codes.1)
            // `Stop` carries no cause by design: the walk's answer is what it found so far, and the
            // interpreter is asked as before.
            .map_err(|_| Stop)?;
        let placed = adx - asb + self.sbx != 0.0 || ady != 0.0;
        self.in_seac = true;
        for (component, offset) in [(base, false), (accent, placed)] {
            self.stack.clear();
            self.flex = None;
            self.results.clear();
            self.offset_accent = offset;
            self.point_set = false;
            self.run(component, depth.saturating_add(1))?;
            self.settle(false);
        }
        self.in_seac = false;
        self.offset_accent = false;
        self.point_set = false;
        Ok(())
    }
}

/// `value` as the integer an operator takes, where it is one.
fn integral(value: f64) -> Option<i32> {
    // A charstring number is an integer, and `div`'s quotient is not one where the walk declines.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked integral and inside i32's range first"
    )]
    (value.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value))
        .then_some(value as i32)
}

// Chapter 6.4's operators, an escaped one as 0x0c00 and its second byte.
const VMOVETO: u16 = 4;
const RLINETO: u16 = 5;
const HLINETO: u16 = 6;
const VLINETO: u16 = 7;
const RRCURVETO: u16 = 8;
const CALLSUBR: u16 = 10;
const RETURN: u16 = 11;
const HSBW: u16 = 13;
const ENDCHAR: u16 = 14;
const RMOVETO: u16 = 21;
const HMOVETO: u16 = 22;
const VHCURVETO: u16 = 30;
const HVCURVETO: u16 = 31;
const SEAC: u16 = 0x0c06;
const SBW: u16 = 0x0c07;
const DIV: u16 = 0x0c0c;
const CALLOTHERSUBR: u16 = 0x0c10;
const POP: u16 = 0x0c11;
const SETCURRENTPOINT: u16 = 0x0c21;

#[cfg(test)]
mod tests {
    use skrifa::raw::ps::type1::Type1Font;

    use super::{EVALUATOR_STACK, Walk, defect};
    use crate::cff::ProgramBudget;
    use crate::upstream_defect::Defect;

    /// Review 2471-M03: `Subrs 0` is `closepath endchar`; after it the interpreter runs the
    /// caller's tail, so a tail that draws is T04's defect and one that opens with `endchar` or
    /// `return` is none.
    #[test]
    fn a_tail_after_an_ending_subroutine_is_a_defect_only_where_it_draws() {
        let data =
            crate::type1::tests::program_with(&[(".notdef", &[139, 139, 13, 14])], &[vec![9, 14]]);
        let font = Type1Font::new(&data).expect("the fixture parses");
        // `0 600 hsbw 0 0 rmoveto 100 0 rlineto 0 callsubr`, then the tail.
        let glyph = |tail: &[u8]| {
            let mut charstring = vec![139, 248, 236, 13, 139, 139, 21, 239, 139, 5, 139, 10];
            charstring.extend_from_slice(tail);
            defect(&charstring, &font, &mut ProgramBudget::new())
        };
        assert_eq!(glyph(&[]), None, "no tail");
        assert_eq!(glyph(&[11]), None, "a lone return");
        assert_eq!(glyph(&[14]), None, "a tail of endchar alone");
        // `0 100 rlineto closepath endchar`, the reproducer's drawn tail.
        assert_eq!(
            glyph(&[139, 239, 5, 9, 14]),
            Some(Defect::EndcharInsideCall)
        );
    }

    /// Review 2492's U12: a charstring of a hundred thousand operands and a `callsubr` is held
    /// only as far as the evaluator's stack, where the walk stops as the evaluator does, rather
    /// than holding every operand the operation budget allows.
    #[test]
    fn operands_past_the_evaluator_stack_end_the_walk() {
        // `.notdef` as `0 0 hsbw endchar`, which is all the program needs to parse.
        let data = crate::type1::tests::program_with(&[(".notdef", &[139, 139, 13, 14])], &[]);
        let font = Type1Font::new(&data).expect("the fixture parses");
        let mut walk = Walk::new(&font, crate::cff::CHARSTRING_OPERATIONS);
        let mut charstring = vec![139_u8; 100_000];
        charstring.push(10);
        assert!(walk.run(&charstring, 0).is_err(), "the walk stops");
        assert!(
            walk.stack.len() <= EVALUATOR_STACK,
            "the walk held {} operands",
            walk.stack.len()
        );
    }
}
