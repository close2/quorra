//! The charstrings the interpreter this crate draws with (`read_fonts::ps::cs`) evaluates against
//! the Adobe Type 1 Font Format or Adobe Technical Note #5177, found before it is asked to.
//!
//! Review 2345 found five such defects (2345-T01, T02, T04, T08 and T09), and the owner's A1264 settles
//! what the tree does about them: each is drafted for upstream under `doc/upstream/`, and until a
//! release of the dependency carries the fix, a glyph whose charstring reaches one is refused by
//! name and drawn as `.notdef` — said, rather than drawn wrong (ADR 4027). None of the five can be
//! seen from what the interpreter hands its sink, so each is found by a walk of the tree's own
//! over the charstring's bytes before the interpreter runs: the subsetter's Type 2 walk
//! (`embed::reach`) for a CFF program, and [`type1`]'s walk for a Type 1 one.
//!
//! Each detector names exactly the construction its draft reproduces, and where the interpreter
//! happens to reach the right outline through the defect — the hint replacement of `OtherSubrs`
//! 3 on an otherwise empty stack is every hinted Type 1 font's — the glyph is drawn as before.

pub(crate) mod type1;

#[cfg(test)]
mod tests;

use std::fmt;

/// One of the five constructions, as found in a glyph's charstring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Defect {
    /// 2345-T01: a `setcurrentpoint` inside a `seac` accent placed away from the base's origin,
    /// followed by a segment drawn from the point it set. The Type 1 Font Format makes the point
    /// absolute in the accent's own character space, and the interpreter assigns it without the
    /// accent's offset, so every later segment of the accent is displaced by that offset.
    AccentPointWithoutOffset,
    /// 2345-T02: one of Technical Note #5177 sections 4.4 to 4.6's arithmetic, storage or
    /// conditional operators, which the interpreter does not implement and answers by clearing
    /// the operand stack. The operator's name, as the note spells it.
    Type2Operator(&'static str),
    /// 2345-T04: an `endchar` inside a subroutine whose caller has bytes after the call. The note's
    /// section 4.7 lets a subroutine end with `endchar`, which ends the glyph; the interpreter
    /// returns to the caller and runs those bytes.
    EndcharInsideCall,
    /// 2345-T08: a `callothersubr` whose results the following `pop`s take, where the interpreter
    /// does not hand them back. It drops the arguments and treats `pop` as doing nothing, so the
    /// next operator reads whatever the stack held below them.
    OtherSubrResults,
    /// 2345-T09: an operator stated with fewer operands than it takes, or a curve operator with a
    /// count neither of its forms has. The interpreter does not refuse one: an empty stack answers
    /// the number its bottom slot last held, a read past the top answers that or 0, and a curve
    /// operator passes over the first two operands, so the glyph would be drawn through points its
    /// charstring does not state (ADR 10425). The operator's name.
    Operands(&'static str),
}

impl Defect {
    /// The draft of the upstream issue that reproduces the defect, from the repository's root.
    pub(crate) const fn draft(self) -> &'static str {
        match self {
            Self::AccentPointWithoutOffset => {
                "doc/upstream/read-fonts-seac-accent-setcurrentpoint.md"
            }
            Self::Type2Operator(_) => "doc/upstream/read-fonts-type2-arithmetic-operators.md",
            Self::EndcharInsideCall => "doc/upstream/read-fonts-endchar-in-subroutine.md",
            Self::OtherSubrResults => "doc/upstream/read-fonts-othersubrs-pop.md",
            Self::Operands(_) => "doc/upstream/read-fonts-missing-operands.md",
        }
    }
}

impl fmt::Display for Defect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self {
            Self::AccentPointWithoutOffset => {
                "the charstring interpreter would draw this seac accent displaced: it sets the \
                 current point after a flex without the accent's offset"
                    .to_owned()
            }
            Self::Type2Operator(name) => format!(
                "the charstring interpreter does not implement the Type 2 operator {name}, and \
                 would draw this glyph from a cleared stack"
            ),
            Self::EndcharInsideCall => "the charstring interpreter would go on drawing after an \
                                        endchar inside a subroutine"
                .to_owned(),
            Self::OtherSubrResults => {
                "the charstring interpreter does not return an OtherSubrs call's results to pop, \
                 and would draw this glyph from the wrong operands"
                    .to_owned()
            }
            Self::Operands(name) => format!(
                "this glyph's charstring states {name} without the operands it takes, and the \
                 charstring interpreter would draw it from numbers left over from before"
            ),
        };
        write!(f, "{what} ({})", self.draft())
    }
}

/// Whether `held` operands make one of a curve operator's two forms — `hhcurveto`, `vvcurveto`,
/// `hvcurveto` and `vhcurveto` take four to a curve, and one more for the odd tangent — or none
/// at all, which draws nothing.
const fn curves_of_four(held: usize) -> bool {
    held == 0 || (held >= 4 && held % 4 <= 1)
}

/// The Type 2 operator `operator`, by the name Technical Note #5177 gives it, where `held`
/// operands on the stack are fewer than it takes or of a count it has no form for, and the
/// interpreter would draw from numbers the charstring does not state ([`Defect::Operands`]).
///
/// An escaped operator is 12 × 256 and its second byte. Only what moves a point or names a
/// subroutine is asked: an operand *more* than an operator takes is one the interpreter ignores
/// and draws nothing from, a repeating operator with no operand draws nothing, and a stem hint
/// moves no point. `rlinecurve` alone loses by one more: the interpreter takes pairs for lines while
/// more than the curve's six are left, and is left with five (ADR 11158).
pub(crate) const fn type2_operands_missing(operator: u16, held: usize) -> Option<&'static str> {
    let (name, drawn) = match operator {
        4 => ("vmoveto", held >= 1),
        5 => ("rlineto", held.is_multiple_of(2)),
        // `{dxa dya dxb dyb dxc dyc}+`.
        8 => ("rrcurveto", held == 0 || held >= 6),
        10 => ("callsubr", held >= 1),
        // Two or three operands are neither a width nor Appendix C's accented character, which
        // takes four; the interpreter reads the accented form from any count past one.
        14 => ("endchar", held != 2 && held != 3),
        21 => ("rmoveto", held >= 2),
        22 => ("hmoveto", held >= 1),
        // `{dxa dya dxb dyb dxc dyc}+ dxd dyd`: the line takes what the curves leave.
        24 => ("rcurveline", held % 6 >= 2),
        // `{dxa dya}+ dxb dyb dxc dyc dxd dyd`: the curve takes the last six.
        25 => (
            "rlinecurve",
            held == 0 || (held >= 6 && held.is_multiple_of(2)),
        ),
        26 => ("vvcurveto", curves_of_four(held)),
        27 => ("hhcurveto", curves_of_four(held)),
        29 => ("callgsubr", held >= 1),
        30 => ("vhcurveto", curves_of_four(held)),
        31 => ("hvcurveto", curves_of_four(held)),
        0x0c22 => ("hflex", held >= 7),
        0x0c23 => ("flex", held >= 13),
        0x0c24 => ("hflex1", held >= 9),
        0x0c25 => ("flex1", held >= 11),
        _ => return None,
    };
    if drawn { None } else { Some(name) }
}

/// The Type 2 operator 12 `second` of Technical Note #5177 sections 4.4 to 4.6, by the name the
/// note gives it, where the interpreter does not implement it; `div` (12 12) it does.
pub(crate) const fn unimplemented_type2(second: u8) -> Option<&'static str> {
    Some(match second {
        3 => "and",
        4 => "or",
        5 => "not",
        9 => "abs",
        10 => "add",
        11 => "sub",
        14 => "neg",
        15 => "eq",
        18 => "drop",
        20 => "put",
        21 => "get",
        22 => "ifelse",
        23 => "random",
        24 => "mul",
        26 => "sqrt",
        27 => "dup",
        28 => "exch",
        29 => "index",
        30 => "roll",
        _ => return None,
    })
}
