//! A Type 1 program's charstrings judged against the Adobe Type 1 Font Format's chapters 6 and 8.
//!
//! ISO 32000-2 §9.9's Table 124 says the program a `/FontFile` key provides "shall conform to the
//! Adobe Type 1 Font Format and/or Adobe Technical Note #5015, Type 1 Font Format Supplement";
//! ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a conforming file to that.
//! The structure is [`super::judge`]'s (ADR 7237). This module decrypts every glyph's charstring
//! and runs it to its end, through every `Subrs` entry it calls, and names each place the commands
//! depart from the format (ADR 6439, ADR 7373). The drawing reader runs a glyph to draw it and
//! declines what it cannot use; that tolerance is a drawing choice and nothing is shared with it.
//!
//! # What is judged, by the book's section and page
//!
//! The book's own words are not quoted here: its notice grants no copying, so each rule is
//! paraphrased under its section and the page of the 1990 edition it is printed on
//! (`doc/third-party-data.md`).
//!
//! - **Section 7.3, the encryption**: each charstring is decrypted with the key 4330 and its
//!   `lenIV` random bytes discarded; a charstring shorter than them is the structure's departure.
//! - **Sections 6.2 and 6.3, the encoding (pages 48 and 49)**: a number or an escaped command the
//!   charstring's end cuts; a command value Appendix 2 (page 89) does not list, which section 6.3
//!   calls special purpose or reserved; a number whose magnitude passes 32 000 used by anything
//!   but a `div` that brings the quotient below 32 000 (section 6.2's note).
//! - **Section 6.1, the stack (page 47)**: a 25th number pushed onto a stack that holds 24.
//! - **Section 6.4, each command's operands (pages 50 to 56)**: a command that clears the stack
//!   run with other than the operands its definition states — section 6.4 says operands may be
//!   supplied only for the next command, subroutine calls and `div` excepted — and `div`,
//!   `callsubr` and `callothersubr` with fewer than they take; `div` by zero, which PostScript's
//!   `div` the book refers to does not define a quotient for.
//! - **Section 6.4, the order (pages 50 and 51)**: `hsbw` or `sbw` is the first command of the
//!   outline and is run once; `endchar` is the last, or `seac` for an accented character; a
//!   charstring that ends without either, or holds bytes after it. Subroutine calls and returns
//!   are how a charstring reaches its commands, not commands of the outline, so they may come
//!   first.
//! - **Section 6.4's `hstem3` and `vstem3` (pages 53 and 54)**: the outer two zones equal in
//!   width and the middle zone's centre halfway between theirs, and a charstring that runs one of
//!   them runs no `hstem` (or `vstem`) of the same direction.
//! - **Section 6.4's `setcurrentpoint` (page 56)**: run only with the results of an `OtherSubrs`
//!   procedure, so straight after a `pop`.
//! - **Section 6.4 and chapter 8, the subroutines (pages 55, 67 and 68)**: `callsubr` names an
//!   integer index the `Subrs` array holds an entry at; calls nest at most 10 deep; a subroutine
//!   ends with `return` (one that runs out, or finishes the glyph with `endchar`, departs);
//!   `return` outside a subroutine.
//! - **Chapter 8, `callothersubr` and `pop` (page 68)**: the entry number and the argument count
//!   are integers, the count not negative and not more than the stack holds; `pop`s follow the
//!   call straight away and are no more than its arguments; a font whose charstrings call entries
//!   0 to 3 includes an `OtherSubrs` array implementing them.
//! - **Section 8.3, Flex (pages 72 to 77)**: entry 1 opens the sequence with no arguments, then
//!   seven `rmoveto`s, each followed by a call of entry 2 with none, nothing else between, and
//!   entry 0 closes it with three; the curve the seven points describe has its outer ends level
//!   (or plumb), its joining point and the two control points beside it at the extreme, a height
//!   of 20 units or less, and a height below the Private dictionary's `BlueShift` (page 74).
//! - **Section 8.1, hint replacement (page 69)**: entry 3 with one argument, and the subroutine
//!   its result is called as sits at an index other than 0 to 3 and holds stem hints only.
//! - **Section 8.2, dot sections (page 71)**: `dotsection` comes in pairs.
//! - **Section 8.4, the first four `Subrs` entries (page 78)**: a font that uses Flex or hint
//!   replacement holds, at `Subrs` 0 to 3, exactly the four sequences the section gives.
//! - **`seac` (pages 50 and 51)**: five operands; `bchar` and `achar` codes at which
//!   `StandardEncoding` names a character; the font holding a glyph of each name; `asb` equal to
//!   the accent's own sidebearing; and the accented glyph's `hsbw` or `sbw` the base glyph's.
//! - **Technical Note #5015 section 2.2, Counter Control (pages 9 and 10)**: entries 12 and 13
//!   take at most 22 arguments, are called straight after `hsbw` or `sbw` and before any other
//!   command, and a run of calls to 12 ends in exactly one call to 13.
//!
//! # What is not, and why
//!
//! - **The hints' geometry beyond `hstem3` and Flex**: stems of one direction that overlap (section
//!   6.4, page 53), a ghost stem's 20 or 21 units and an `hstem` spanning a top and a bottom zone
//!   (section 6.5, page 57). They are rules about where a stem sits against the outline and the
//!   zones, which a rasterizer's hinting reads; this reader judges the program's form.
//! - **`FontBBox` large enough for `seac`'s two parts (page 51)**: the outline's extent needs the
//!   curves' extrema, which is an outline reader's work, not the command language's.
//! - **`seac`'s components at their `StandardEncoding` codes in the font's own `Encoding`
//!   (page 50)**: the structure's reader keeps where an `Encoding` array puts a name, not which
//!   name, so the comparison cannot be made from what it reads.
//! - **The `should`s**: `closepath` ending every subpath, `sbw` replaced by `hsbw` where both
//!   y components are 0, a non-marking glyph's sidebearing at the origin, the `dotsection`s'
//!   places, Flex's control parameter of 50.
//! - **The values of `OtherSubrs` entries other than 0 to 3**: section 8 has an interpreter that
//!   does not know an entry hand its arguments back to the `pop`s in order, so that is what a run
//!   here does, for Technical Note #5015's multiple master entries 14 to 18 too; what they compute
//!   is the PostScript procedure's, which a program states and this reader does not run.
//!
//! # A budget
//!
//! A subroutine may call others ten deep, so a glyph of a few bytes can run for a very long time.
//! Every number and command run counts against [`BUDGET`]; a program that reaches it is named as
//! not judged ([`Reach::PastBudget`]), never refused, as ADR 6439 asks (ADR 7373 measures the
//! number).

use std::collections::HashMap;
use std::fmt;

use crate::encoding::BaseEncoding;

use super::{MOST_DEPARTURES, Portions, decrypt, sources};

/// The numbers and commands one program may run before it is named as not judged.
///
/// The census over this disk's corpora (ADR 7373) found its most demanding Type 1 program, of 848
/// glyphs, at 100 293 numbers and commands in 8 ms. The budget is the 50 000 000 a bare CFF
/// program's Type 2 charstrings are run under (ADR 7317), five hundred times that program's work,
/// so no font a producer wrote is expected to stop short, while a crafted program whose
/// subroutines call each other ten deep stops within a second of work.
pub const BUDGET: u64 = 50_000_000;

/// charstring encryption's initial key (section 7.3).
const CHARSTRING_KEY: u16 = 4330;
/// The numbers the stack holds at most (section 6.1).
const MOST_ARGUMENTS: usize = 24;
/// How deep subroutine calls nest at most (section 6.4's `callsubr`, chapter 8).
const MOST_NESTING: usize = 10;
/// The magnitude past which a number is to be divided down (section 6.2's note).
const LARGEST_PLAIN: f64 = 32_000.0;
/// The arguments a Counter Control call takes at most (Technical Note #5015 section 2.2).
const MOST_COUNTER_ARGUMENTS: usize = 22;
/// The `rmoveto`s a Flex sequence states (section 8.3's algorithm, steps 5 and 6).
const FLEX_POINTS: usize = 7;
/// The tallest Flex feature (section 8.3).
const TALLEST_FLEX: f64 = 20.0;
/// How far two coordinates may differ and be the same: a coordinate reached through `div` is
/// a double, and the book's equalities are of integers.
const SAME: f64 = 1e-6;

const HSTEM: u16 = 1;
const VSTEM: u16 = 3;
const VMOVETO: u16 = 4;
const RLINETO: u16 = 5;
const HLINETO: u16 = 6;
const VLINETO: u16 = 7;
const RRCURVETO: u16 = 8;
const CLOSEPATH: u16 = 9;
const CALLSUBR: u16 = 10;
const RETURN: u16 = 11;
const HSBW: u16 = 13;
const ENDCHAR: u16 = 14;
const RMOVETO: u16 = 21;
const HMOVETO: u16 = 22;
const VHCURVETO: u16 = 30;
const HVCURVETO: u16 = 31;
const DOTSECTION: u16 = 0x0c00;
const VSTEM3: u16 = 0x0c01;
const HSTEM3: u16 = 0x0c02;
const SEAC: u16 = 0x0c06;
const SBW: u16 = 0x0c07;
const DIV: u16 = 0x0c0c;
const CALLOTHERSUBR: u16 = 0x0c10;
const POP: u16 = 0x0c11;
const SETCURRENTPOINT: u16 = 0x0c21;

/// What judging one program's charstrings found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The departures, glyph by glyph, at most [`MOST_DEPARTURES`].
    pub departures: Vec<Departure>,
    /// How many more departures were found past [`MOST_DEPARTURES`].
    pub beyond: usize,
    /// How far the judgement reached.
    pub reach: Reach,
    /// How many numbers and commands were run, which [`BUDGET`] bounds.
    pub work: u64,
    /// Whether a run called `OtherSubrs` entry 0, 1 or 2, the entries section 8.3's Flex uses.
    pub flex: bool,
}

impl Judged {
    /// Whether every charstring was judged and none departs.
    #[must_use]
    pub fn conforms(&self) -> bool {
        self.departures.is_empty() && matches!(self.reach, Reach::Whole { .. })
    }

    /// Every departure found, the counted ones included.
    #[must_use]
    pub fn count(&self) -> usize {
        self.departures.len().saturating_add(self.beyond)
    }

    /// Counts a departure, and keeps it where there is room; `departure` is asked for only then,
    /// since it copies a name whose length is the program's to choose.
    fn record(&mut self, departure: impl FnOnce() -> Departure) {
        if self.departures.len() < MOST_DEPARTURES {
            self.departures.push(departure());
        } else {
            self.beyond = self.beyond.saturating_add(1);
        }
    }
}

/// How far a program's charstrings were judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Every glyph was run to its end.
    Whole {
        /// How many glyphs were run.
        glyphs: usize,
    },
    /// The work reached [`BUDGET`] before the last glyph: the glyphs from `judged` on are not
    /// judged, and what was found before them stands.
    PastBudget {
        /// How many glyphs were run to their end.
        judged: usize,
        /// How many glyphs the program holds.
        glyphs: usize,
    },
    /// The structure does not let the charstrings be found: the encrypted portion does not
    /// decrypt, the program holds no Private dictionary, or its `lenIV` is no count of bytes.
    /// Each is the structure's departure, named by [`super::judge`].
    NotLocated,
}

/// One place a charstring departs from the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The glyph whose run reached it.
    pub glyph: String,
    /// The `Subrs` entry the departing command is in, where it is in one.
    pub subr: Option<i64>,
    /// The program byte where that charstring's or entry's definition begins.
    pub at: usize,
    /// The byte of the decrypted charstring, its random bytes counted, where the departing
    /// number or command is.
    pub offset: usize,
    /// What departs.
    pub fault: Fault,
}

impl fmt::Display for Departure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "glyph /{}'s charstring {}", self.glyph, self.fault)?;
        if let Some(subr) = self.subr {
            write!(f, ", in Subrs entry {subr}")?;
        }
        write!(
            f,
            " at its byte {} (defined at program byte {}; {})",
            self.offset,
            self.at,
            self.fault.citation()
        )
    }
}

/// What about a Flex sequence's curve departs (section 8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexShape {
    /// The outer end points are neither level nor plumb.
    OuterNotAligned,
    /// The joining point and its two control points are not all at the extreme.
    JoinNotAtExtreme,
    /// The feature is taller than 20 units; the height in units, rounded.
    Tall(i64),
    /// The feature is as tall as `BlueShift` or taller; the height in units, rounded.
    BlueShift(i64),
}

/// What about Counter Control's calls departs (Technical Note #5015 section 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterOrder {
    /// A call made after a command other than `hsbw` or `sbw`.
    Late,
    /// A call of entry 13 after one already made, or of entry 12 after it.
    Again,
    /// Calls of entry 12 that no call of entry 13 ends.
    Unended,
}

/// What departs from the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A number or an escaped command the end of the charstring cuts (sections 6.2 and 6.3).
    Cut,
    /// A command value Appendix 2 does not list (section 6.3).
    UnknownCommand(u16),
    /// A number pushed onto a stack that already holds 24 (section 6.1).
    StackOverflow,
    /// A number of magnitude past 32 000 used other than by a `div` bringing it below (section
    /// 6.2's note).
    LargeNumber,
    /// `div` by zero (section 6.4).
    DivideByZero,
    /// A command run with an operand count its definition does not take (section 6.4).
    Arguments {
        /// The command, an escaped one as `0x0c00` plus its second byte.
        command: u16,
        /// How many numbers the stack held.
        found: usize,
    },
    /// The outline's first command is not `hsbw` or `sbw` (section 6.4).
    SidebearingNotFirst(u16),
    /// `hsbw` or `sbw` run a second time (section 6.4).
    SidebearingTwice,
    /// A charstring that ends without `endchar` or `seac` (section 6.4).
    NoEndchar,
    /// Bytes after the `endchar` or `seac` that ends the outline (section 6.4).
    AfterEndchar,
    /// A subroutine that does not end with `return` (chapter 8).
    SubroutineWithoutReturn,
    /// `return` run outside any subroutine (section 6.4).
    ReturnOutsideSubroutine,
    /// Subroutine calls nested deeper than 10 (section 6.4, chapter 8).
    NestedTooDeep,
    /// A `callsubr` index, or a `callothersubr` entry number or count, that is no integer (section
    /// 6.4, chapter 8).
    NotInteger(u16),
    /// A `callsubr` index at which `Subrs` holds no entry.
    SubroutineOutside(i64),
    /// A `callothersubr` count that is negative or more than the stack holds (chapter 8).
    OtherSubrCount(i64),
    /// A `pop` that does not follow `callothersubr` or another `pop` (chapter 8).
    PopAlone,
    /// More `pop`s than the call's arguments (chapter 8).
    TooManyPops,
    /// Entries 0 to 3 called in a font whose Private dictionary defines no `OtherSubrs` (chapter 8).
    OtherSubrsAbsent,
    /// An entry Flex, hint replacement or Counter Control uses called with another argument count.
    EntryArguments {
        /// The `OtherSubrs` entry.
        entry: i64,
        /// The count stated.
        found: i64,
    },
    /// Flex's entry 0 or 2 called outside a Flex sequence, or entry 1 inside one (section 8.3).
    FlexOutOfOrder(i64),
    /// A command other than `rmoveto` inside a Flex sequence (section 8.3).
    FlexCommand(u16),
    /// A Flex sequence whose `rmoveto`s and calls of entry 2 do not pair into seven (section 8.3).
    FlexPoints {
        /// The `rmoveto`s run.
        moves: usize,
        /// The calls of entry 2.
        calls: usize,
    },
    /// A Flex sequence whose curve is not one Flex may express (section 8.3).
    Flex(FlexShape),
    /// Hint replacement's subroutine at an index of 0 to 3 (section 8.1).
    HintSubrIndex(i64),
    /// Hint replacement's subroutine running a command other than a stem hint (section 8.1).
    HintSubrCommand(u16),
    /// A font using Flex or hint replacement whose `Subrs` entry, 0 to 3, is not the sequence
    /// section 8.4 gives it.
    FirstSubrs(i64),
    /// `setcurrentpoint` run other than straight after a `pop` (section 6.4).
    SetCurrentPointAlone,
    /// `hstem3` with `hstem`, or `vstem3` with `vstem`, in one charstring (section 6.4).
    StemFormsMixed(u16),
    /// `hstem3` or `vstem3` whose zones break the restrictions the command states (section 6.4).
    StemThreeUneven(u16),
    /// An odd number of `dotsection`s (section 8.2).
    DotsectionUnpaired,
    /// A `seac` code at which `StandardEncoding` names no character.
    SeacCode(i64),
    /// A `seac` component, by its code, the font has no glyph of that name for.
    SeacComponentMissing(u8),
    /// `seac`'s `asb` other than the accent's own sidebearing.
    SeacSidebearing,
    /// The accented glyph's `hsbw` or `sbw` other than its base glyph's.
    SeacWidth,
    /// Counter Control's calls out of their order (Technical Note #5015 section 2.2).
    CounterControl(CounterOrder),
}

impl Fault {
    /// Where the rule a departure breaks is stated.
    #[must_use]
    pub fn citation(&self) -> String {
        let place = match self {
            Self::Cut | Self::LargeNumber => "sections 6.2 and 6.3, pages 48 and 49",
            Self::UnknownCommand(_) => "section 6.3 and Appendix 2, pages 49 and 89",
            Self::StackOverflow => "section 6.1, page 47",
            Self::DivideByZero => "section 6.4, page 54",
            Self::Arguments { command, .. } => page_of(*command),
            Self::SidebearingNotFirst(_)
            | Self::SidebearingTwice
            | Self::NoEndchar
            | Self::AfterEndchar
            | Self::SeacCode(_)
            | Self::SeacComponentMissing(_)
            | Self::SeacSidebearing
            | Self::SeacWidth => "section 6.4, pages 50 and 51",
            Self::SubroutineWithoutReturn => "chapter 8, page 67",
            Self::ReturnOutsideSubroutine | Self::SetCurrentPointAlone => "section 6.4, page 56",
            Self::NestedTooDeep | Self::NotInteger(_) | Self::SubroutineOutside(_) => {
                "section 6.4 and chapter 8, pages 55 and 68"
            }
            Self::OtherSubrCount(_)
            | Self::PopAlone
            | Self::TooManyPops
            | Self::OtherSubrsAbsent => "chapter 8, page 68",
            Self::EntryArguments { entry, .. } => match entry {
                3 => "section 8.1, page 69",
                12 | 13 => return "Technical Note #5015 section 2.2, page 9".to_owned(),
                _ => "section 8.3, pages 75 to 77",
            },
            Self::FlexOutOfOrder(_) | Self::FlexCommand(_) | Self::FlexPoints { .. } => {
                "section 8.3, pages 75 to 77"
            }
            Self::Flex(FlexShape::BlueShift(_)) => "section 8.3, page 74",
            Self::Flex(_) => "section 8.3, page 72",
            Self::HintSubrIndex(_) | Self::HintSubrCommand(_) => "section 8.1, page 69",
            Self::FirstSubrs(_) => "section 8.4, page 78",
            Self::StemFormsMixed(_) | Self::StemThreeUneven(_) => "section 6.4, pages 53 and 54",
            Self::DotsectionUnpaired => "section 8.2, page 71",
            Self::CounterControl(_) => {
                return "Technical Note #5015 section 2.2, pages 9 and 10".to_owned();
            }
        };
        format!("Adobe Type 1 Font Format {place}")
    }
}

/// Where section 6.4 defines `command`.
const fn page_of(command: u16) -> &'static str {
    match command {
        ENDCHAR | HSBW | SEAC => "section 6.4, page 50",
        SBW | CLOSEPATH => "section 6.4, page 51",
        HLINETO | HMOVETO | HVCURVETO | RLINETO => "section 6.4, page 52",
        RMOVETO | RRCURVETO | VHCURVETO | VLINETO | VMOVETO | DOTSECTION | HSTEM | HSTEM3 => {
            "section 6.4, pages 52 and 53"
        }
        VSTEM | VSTEM3 | DIV => "section 6.4, pages 53 and 54",
        CALLOTHERSUBR | CALLSUBR | POP | RETURN => "section 6.4, page 55",
        _ => "section 6.4, page 56",
    }
}

/// The command's name as Appendix 2 spells it.
fn spelled(command: u16) -> String {
    let name = match command {
        HSTEM => "hstem",
        VSTEM => "vstem",
        VMOVETO => "vmoveto",
        RLINETO => "rlineto",
        HLINETO => "hlineto",
        VLINETO => "vlineto",
        RRCURVETO => "rrcurveto",
        CLOSEPATH => "closepath",
        CALLSUBR => "callsubr",
        RETURN => "return",
        HSBW => "hsbw",
        ENDCHAR => "endchar",
        RMOVETO => "rmoveto",
        HMOVETO => "hmoveto",
        VHCURVETO => "vhcurveto",
        HVCURVETO => "hvcurveto",
        DOTSECTION => "dotsection",
        VSTEM3 => "vstem3",
        HSTEM3 => "hstem3",
        SEAC => "seac",
        SBW => "sbw",
        DIV => "div",
        CALLOTHERSUBR => "callothersubr",
        POP => "pop",
        SETCURRENTPOINT => "setcurrentpoint",
        _ if command >= 0x0c00 => return format!("12 {}", command & 0xff),
        _ => return command.to_string(),
    };
    name.to_owned()
}

impl fmt::Display for Fault {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm a fault, each its own sentence; splitting them would hide the list"
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cut => write!(f, "ends inside a number or a command"),
            Self::UnknownCommand(c) => {
                write!(f, "runs {}, no command the format lists", spelled(*c))
            }
            Self::StackOverflow => write!(f, "pushes a 25th number"),
            Self::LargeNumber => write!(f, "uses a number past 32 000 without dividing it below"),
            Self::DivideByZero => write!(f, "divides by zero"),
            Self::Arguments { command, found } => {
                write!(f, "runs {} with {found} operand(s)", spelled(*command))
            }
            Self::SidebearingNotFirst(c) => {
                write!(
                    f,
                    "begins its outline with {}, not hsbw or sbw",
                    spelled(*c)
                )
            }
            Self::SidebearingTwice => write!(f, "runs hsbw or sbw a second time"),
            Self::NoEndchar => write!(f, "ends without endchar or seac"),
            Self::AfterEndchar => write!(f, "holds bytes after the endchar or seac that ends it"),
            Self::SubroutineWithoutReturn => {
                write!(f, "calls a subroutine that does not end with return")
            }
            Self::ReturnOutsideSubroutine => write!(f, "runs return outside any subroutine"),
            Self::NestedTooDeep => write!(f, "nests subroutine calls deeper than 10"),
            Self::NotInteger(c) => {
                write!(f, "runs {} with an operand that is no integer", spelled(*c))
            }
            Self::SubroutineOutside(n) => {
                write!(f, "calls Subrs entry {n}, which the font does not hold")
            }
            Self::OtherSubrCount(n) => {
                write!(
                    f,
                    "calls an OtherSubrs entry with {n} arguments, which the stack does not hold"
                )
            }
            Self::PopAlone => write!(f, "runs pop other than straight after callothersubr"),
            Self::TooManyPops => write!(f, "runs more pops than the call had arguments"),
            Self::OtherSubrsAbsent => write!(
                f,
                "calls OtherSubrs entries 0 to 3 in a font whose Private dictionary defines no OtherSubrs"
            ),
            Self::EntryArguments { entry, found } => {
                write!(f, "calls OtherSubrs entry {entry} with {found} argument(s)")
            }
            Self::FlexOutOfOrder(entry) => {
                write!(
                    f,
                    "calls OtherSubrs entry {entry} out of a Flex sequence's order"
                )
            }
            Self::FlexCommand(c) => write!(f, "runs {} inside a Flex sequence", spelled(*c)),
            Self::FlexPoints { moves, calls } => write!(
                f,
                "states a Flex sequence of {moves} rmoveto(s) and {calls} call(s) of OtherSubrs entry 2, not seven of each in pairs"
            ),
            Self::Flex(FlexShape::OuterNotAligned) => {
                write!(
                    f,
                    "states a Flex curve whose outer ends are neither level nor plumb"
                )
            }
            Self::Flex(FlexShape::JoinNotAtExtreme) => write!(
                f,
                "states a Flex curve whose joining point and its control points are not at the extreme"
            ),
            Self::Flex(FlexShape::Tall(h)) => {
                write!(f, "states a Flex feature {h} units tall, more than 20")
            }
            Self::Flex(FlexShape::BlueShift(h)) => {
                write!(
                    f,
                    "states a Flex feature {h} units tall, not below BlueShift"
                )
            }
            Self::HintSubrIndex(n) => {
                write!(f, "replaces its hints from Subrs entry {n}, one of 0 to 3")
            }
            Self::HintSubrCommand(c) => {
                write!(
                    f,
                    "replaces its hints from a subroutine that runs {}",
                    spelled(*c)
                )
            }
            Self::FirstSubrs(n) => write!(
                f,
                "uses Flex or hint replacement, and Subrs entry {n} is not the sequence the format gives it"
            ),
            Self::SetCurrentPointAlone => write!(f, "runs setcurrentpoint other than after a pop"),
            Self::StemFormsMixed(c) => write!(
                f,
                "runs {} beside the one-stem form of the same direction",
                spelled(*c)
            ),
            Self::StemThreeUneven(c) => write!(
                f,
                "runs {} over zones of uneven widths or spacing",
                spelled(*c)
            ),
            Self::DotsectionUnpaired => write!(f, "runs an odd number of dotsections"),
            Self::SeacCode(code) => write!(
                f,
                "runs seac with code {code}, at which StandardEncoding names no character"
            ),
            Self::SeacComponentMissing(code) => write!(
                f,
                "runs seac with code {code}, whose StandardEncoding name the font has no glyph for"
            ),
            Self::SeacSidebearing => write!(
                f,
                "runs seac with an asb other than the accent's sidebearing"
            ),
            Self::SeacWidth => write!(
                f,
                "runs seac after an hsbw or sbw other than its base glyph's"
            ),
            Self::CounterControl(CounterOrder::Late) => {
                write!(
                    f,
                    "calls Counter Control after a command other than hsbw or sbw"
                )
            }
            Self::CounterControl(CounterOrder::Again) => {
                write!(f, "calls Counter Control again after OtherSubrs entry 13")
            }
            Self::CounterControl(CounterOrder::Unended) => {
                write!(
                    f,
                    "calls OtherSubrs entry 12 with no call of entry 13 to end the data"
                )
            }
        }
    }
}

/// Judges every charstring of a Type 1 program against the Adobe Type 1 Font Format, within
/// [`BUDGET`]; `program` and `portions` are as [`super::judge`] takes them. See the module comment
/// for what is and is not judged.
#[must_use]
pub fn judge(program: &[u8], portions: Portions) -> Judged {
    judge_within(program, portions, BUDGET)
}

/// [`judge`] under another budget, so a test can reach it.
#[must_use]
pub fn judge_within(program: &[u8], portions: Portions, budget: u64) -> Judged {
    let mut judged = Judged {
        departures: Vec::new(),
        beyond: 0,
        reach: Reach::NotLocated,
        work: 0,
        flex: false,
    };
    let Some(sources) = sources(program, portions) else {
        return judged;
    };
    let plain = |bytes: &[u8]| {
        decrypt(bytes, CHARSTRING_KEY)
            .get(sources.len_iv..)
            // not a repair: a charstring shorter than its random bytes holds no commands, and the
            // structure names its shortness (section 7.3).
            .unwrap_or_default()
            .to_vec()
    };
    let subrs: HashMap<i64, (Vec<u8>, usize)> = sources
        .subrs
        .iter()
        .map(|(index, (bytes, at))| (*index, (plain(bytes), *at)))
        .collect();
    let mut shared = Shared {
        subrs: &subrs,
        len_iv: sources.len_iv,
        blue_shift: sources.blue_shift,
        other_subrs: sources.other_subrs,
        left: budget,
        judged: &mut judged,
        first_use: None,
        absent_named: false,
    };
    let glyphs = sources.glyphs.len();
    let mut ran = Vec::new();
    for (done, (name, bytes, at)) in sources.glyphs.iter().enumerate() {
        let body = plain(bytes);
        let mut run = Run::new(&mut shared, name, *at);
        match run.glyph(&body) {
            Err(Stop::Budget) => {
                judged.reach = Reach::PastBudget {
                    judged: done,
                    glyphs,
                };
                judged.work = budget;
                return judged;
            }
            Err(Stop::Glyph) | Ok(()) => {}
        }
        ran.push((name.as_str(), run.sidebearing, run.seac));
    }
    shared.first_subrs();
    let left = shared.left;
    seac_components(&ran, &mut judged);
    judged.reach = Reach::Whole { glyphs };
    judged.work = budget.saturating_sub(left);
    judged
}

/// `seac`'s components, known only once every glyph has run (section 6.4, pages 50 and 51).
fn seac_components(ran: &[Ran<'_>], judged: &mut Judged) {
    let by_name: HashMap<&str, Option<[f64; 4]>> =
        ran.iter().map(|(name, sb, _)| (*name, *sb)).collect();
    for (name, sidebearing, seac) in ran {
        let Some(seac) = seac else {
            continue;
        };
        let mut fault = |fault| {
            judged.record(|| Departure {
                glyph: (*name).to_owned(),
                subr: seac.subr,
                at: seac.at,
                offset: seac.offset,
                fault,
            });
        };
        let mut component = |code: f64| -> Option<Option<[f64; 4]>> {
            // not a repair: a code past a byte names nothing in StandardEncoding, which is the
            // departure below.
            let Some(code) = integer(code)
                .and_then(|c| u8::try_from(c).ok())
                .filter(|c| !BaseEncoding::Standard.glyph_name(*c).is_empty())
            else {
                fault(Fault::SeacCode(saturated(code)));
                return None;
            };
            let found = by_name
                .get(BaseEncoding::Standard.glyph_name(code))
                .copied();
            if found.is_none() {
                fault(Fault::SeacComponentMissing(code));
            }
            found
        };
        let base = component(seac.bchar);
        let accent = component(seac.achar);
        if let Some(Some(accent)) = accent
            && !same(accent[0], seac.asb)
        {
            fault(Fault::SeacSidebearing);
        }
        if let (Some(Some(base)), Some(own)) = (base, sidebearing)
            && base.iter().zip(own).any(|(a, b)| !same(*a, *b))
        {
            fault(Fault::SeacWidth);
        }
    }
}

/// One glyph's run as `seac` reads it: its name, its `hsbw` or `sbw`, and its own `seac`.
type Ran<'n> = (&'n str, Option<[f64; 4]>, Option<Seac>);

/// A `seac` run, and where.
#[derive(Debug, Clone, Copy)]
struct Seac {
    subr: Option<i64>,
    at: usize,
    offset: usize,
    asb: f64,
    bchar: f64,
    achar: f64,
}

/// What the runs of one program share: its subroutines, the budget, the verdict.
struct Shared<'s> {
    /// Each `Subrs` entry decrypted, its random bytes dropped, and where it is defined.
    subrs: &'s HashMap<i64, (Vec<u8>, usize)>,
    len_iv: usize,
    blue_shift: f64,
    other_subrs: bool,
    left: u64,
    judged: &'s mut Judged,
    /// The first glyph that uses Flex or hint replacement, which section 8.4 engages.
    first_use: Option<(String, usize)>,
    /// Whether [`Fault::OtherSubrsAbsent`] has been named, which is once a program.
    absent_named: bool,
}

impl Shared<'_> {
    /// Section 8.4: where Flex or hint replacement is used, `Subrs` 0 to 3 hold exactly the
    /// four sequences the section gives.
    fn first_subrs(&mut self) {
        let Some((glyph, at)) = self.first_use.clone() else {
            return;
        };
        let call = Token::Command(CALLOTHERSUBR);
        let pop = Token::Command(POP);
        let ret = Token::Command(RETURN);
        let wanted: [&[Token]; 4] = [
            &[
                Token::Number(3),
                Token::Number(0),
                call,
                pop,
                pop,
                Token::Command(SETCURRENTPOINT),
                ret,
            ],
            &[Token::Number(0), Token::Number(1), call, ret],
            &[Token::Number(0), Token::Number(2), call, ret],
            &[ret],
        ];
        for (index, wanted) in (0_i64..).zip(wanted) {
            let held = self.subrs.get(&index).and_then(|(bytes, _)| tokens(bytes));
            if held.as_deref() != Some(wanted) {
                self.judged.record(|| Departure {
                    glyph: glyph.clone(),
                    subr: Some(index),
                    at: self.subrs.get(&index).map_or(at, |(_, at)| *at),
                    offset: self.len_iv,
                    fault: Fault::FirstSubrs(index),
                });
            }
        }
    }
}

/// A number or a command, as section 8.4's sequences are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Number(i64),
    Command(u16),
}

/// A charstring's numbers and commands, without running it; `None` where its end cuts one.
fn tokens(bytes: &[u8]) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let (item, next) = decode(bytes, pos)?;
        out.push(match item {
            Item::Number(value) => Token::Number(i64::from(value)),
            Item::Command(command) => Token::Command(command),
        });
        pos = next;
    }
    Some(out)
}

/// A number or a command decoded.
enum Item {
    Number(i32),
    Command(u16),
}

/// The number or command at `pos` and where the next begins (sections 6.2 and 6.3); `None` where
/// the bytes end inside it.
fn decode(bytes: &[u8], pos: usize) -> Option<(Item, usize)> {
    let byte = *bytes.get(pos)?;
    let next = |n: usize| bytes.get(pos.saturating_add(n)).copied().map(i32::from);
    Some(match byte {
        // Each byte's range keeps its value small, so the formulas cannot overflow; saturating
        // arithmetic says so without a proof at every line.
        32..=246 => (
            Item::Number(i32::from(byte).saturating_sub(139)),
            pos.saturating_add(1),
        ),
        247..=250 => (
            Item::Number(
                i32::from(byte)
                    .saturating_sub(247)
                    .saturating_mul(256)
                    .saturating_add(next(1)?)
                    .saturating_add(108),
            ),
            pos.saturating_add(2),
        ),
        251..=254 => (
            Item::Number(
                251_i32
                    .saturating_sub(i32::from(byte))
                    .saturating_mul(256)
                    .saturating_sub(next(1)?)
                    .saturating_sub(108),
            ),
            pos.saturating_add(2),
        ),
        255 => {
            let four = bytes.get(pos.saturating_add(1)..pos.saturating_add(5))?;
            let mut word = [0_u8; 4];
            word.copy_from_slice(four);
            (
                Item::Number(i32::from_be_bytes(word)),
                pos.saturating_add(5),
            )
        }
        12 => (
            Item::Command(0x0c00 | u16::from(*bytes.get(pos.saturating_add(1))?)),
            pos.saturating_add(2),
        ),
        _ => (Item::Command(u16::from(byte)), pos.saturating_add(1)),
    })
}

/// Why a run stopped before its end.
enum Stop {
    /// The budget is spent: no more of the program is judged.
    Budget,
    /// The glyph cannot be run further — its stack or its bytes mean nothing past the departure
    /// just recorded — and the next glyph is judged.
    Glyph,
}

/// How a piece of charstring code ended.
enum Ended {
    /// At `endchar` or `seac`.
    Finished,
    /// At `return`.
    Return,
    /// At the end of its bytes.
    RanOut,
}

/// What a command leaves the run to do.
enum Flow {
    Next,
    Return,
    Finished,
}

/// Where hint replacement's sequence has reached (section 8.1): `subr# 1 3 callothersubr pop
/// callsubr`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HintCall {
    None,
    Called,
    Popped,
}

/// A Flex sequence under way (section 8.3).
struct Flex {
    start: (f64, f64),
    points: Vec<(f64, f64)>,
    calls: usize,
}

/// The name of the glyph being run, copied only by [`GlyphName::copied`], which a test counts.
#[derive(Debug, Clone, Copy)]
struct GlyphName<'r>(&'r str);

impl GlyphName<'_> {
    fn copied(self) -> String {
        #[cfg(test)]
        crate::cost::add("glyph names copied", 1);
        self.0.to_owned()
    }
}

/// One glyph's run: the interpreter's state, which section 6.4's order and chapter 8's
/// sequences read.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact a rule of section 6.4 or chapter 8 asks about the run so far; \
              a state enum would have to name their combinations, which the rules do not"
)]
struct Run<'r, 's> {
    shared: &'r mut Shared<'s>,
    glyph: GlyphName<'r>,
    glyph_at: usize,
    /// The numbers, each with whether its magnitude passes 32 000.
    stack: Vec<(f64, bool)>,
    /// The results `pop` takes next, the next one last.
    results: Vec<f64>,
    /// How many more `pop`s the last call allows, while they follow it.
    pops_left: Option<usize>,
    /// The last command was `pop`.
    after_pop: bool,
    /// `hsbw`'s or `sbw`'s four values, `sbx sby wx wy`.
    sidebearing: Option<[f64; 4]>,
    /// A command of the outline other than `hsbw` and `sbw` has run.
    outline_begun: bool,
    /// The first command's order has been judged.
    first_judged: bool,
    point: (f64, f64),
    flex: Option<Flex>,
    hint_call: HintCall,
    /// The nesting depth of the hint replacement subroutine being run.
    hint_depth: Option<usize>,
    /// `hstem`, `hstem3`, `vstem`, `vstem3` have run.
    stems: [bool; 4],
    /// [`Fault::StemFormsMixed`] named, horizontal and vertical.
    mixed_named: [bool; 2],
    dotsections: usize,
    /// Entry 12 called and no entry 13 yet.
    counter_open: bool,
    /// Entry 13 called.
    counter_ended: bool,
    seac: Option<Seac>,
}

impl<'r, 's> Run<'r, 's> {
    fn new(shared: &'r mut Shared<'s>, glyph: &'r str, glyph_at: usize) -> Self {
        Self {
            shared,
            glyph: GlyphName(glyph),
            glyph_at,
            stack: Vec::with_capacity(MOST_ARGUMENTS),
            results: Vec::new(),
            pops_left: None,
            after_pop: false,
            sidebearing: None,
            outline_begun: false,
            first_judged: false,
            point: (0.0, 0.0),
            flex: None,
            hint_call: HintCall::None,
            hint_depth: None,
            stems: [false; 4],
            mixed_named: [false; 2],
            dotsections: 0,
            counter_open: false,
            counter_ended: false,
            seac: None,
        }
    }

    fn fault(&mut self, place: Place, fault: Fault) {
        let (subr, at) = match place.subr {
            Some(index) => (
                Some(index),
                self.shared
                    .subrs
                    .get(&index)
                    .map_or(self.glyph_at, |(_, at)| *at),
            ),
            None => (None, self.glyph_at),
        };
        let offset = place.offset.saturating_add(self.shared.len_iv);
        self.shared.judged.record(|| Departure {
            glyph: self.glyph.copied(),
            subr,
            at,
            offset,
            fault,
        });
    }

    /// Runs the glyph's charstring and judges how it ends.
    fn glyph(&mut self, body: &[u8]) -> Result<(), Stop> {
        let end = Place {
            subr: None,
            offset: body.len(),
        };
        match self.code(body, None, 0)? {
            (Ended::Finished, at) if at < body.len() => self.fault(
                Place {
                    subr: None,
                    offset: at,
                },
                Fault::AfterEndchar,
            ),
            (Ended::Finished | Ended::Return, _) => {}
            (Ended::RanOut, _) => self.fault(end, Fault::NoEndchar),
        }
        if self.dotsections % 2 == 1 {
            self.fault(end, Fault::DotsectionUnpaired);
        }
        if self.counter_open {
            self.fault(end, Fault::CounterControl(CounterOrder::Unended));
        }
        Ok(())
    }

    /// Runs one charstring or subroutine, returning how it ended and the byte after the command
    /// that ended it.
    fn code(
        &mut self,
        bytes: &[u8],
        subr: Option<i64>,
        depth: usize,
    ) -> Result<(Ended, usize), Stop> {
        let mut pos = 0;
        while pos < bytes.len() {
            if self.shared.left == 0 {
                return Err(Stop::Budget);
            }
            self.shared.left = self.shared.left.saturating_sub(1);
            let place = Place { subr, offset: pos };
            let Some((item, next)) = decode(bytes, pos) else {
                self.fault(place, Fault::Cut);
                return Err(Stop::Glyph);
            };
            pos = next;
            match item {
                Item::Number(value) => {
                    if self.stack.len() >= MOST_ARGUMENTS {
                        self.fault(place, Fault::StackOverflow);
                        return Err(Stop::Glyph);
                    }
                    let value = f64::from(value);
                    self.stack.push((value, value.abs() > LARGEST_PLAIN));
                }
                Item::Command(command) => match self.command(command, place, depth)? {
                    Flow::Next => {}
                    Flow::Return => return Ok((Ended::Return, pos)),
                    Flow::Finished => return Ok((Ended::Finished, pos)),
                },
            }
        }
        Ok((Ended::RanOut, pos))
    }

    /// Takes `n` numbers off the top of the stack, naming a large one used.
    fn take(&mut self, n: usize, place: Place) -> Vec<f64> {
        let from = self.stack.len().saturating_sub(n);
        let taken: Vec<(f64, bool)> = self.stack.drain(from..).collect();
        if taken.iter().any(|(_, large)| *large) {
            self.fault(place, Fault::LargeNumber);
        }
        taken.into_iter().map(|(value, _)| value).collect()
    }

    fn command(&mut self, command: u16, place: Place, depth: usize) -> Result<Flow, Stop> {
        let was_pop = std::mem::replace(&mut self.after_pop, command == POP);
        if command != POP {
            self.pops_left = None;
        }
        let hint_call = std::mem::replace(&mut self.hint_call, HintCall::None);
        match command {
            CALLSUBR => self.callsubr(place, depth, hint_call == HintCall::Popped),
            RETURN => {
                if depth == 0 {
                    self.fault(place, Fault::ReturnOutsideSubroutine);
                    return Ok(Flow::Next);
                }
                Ok(Flow::Return)
            }
            DIV => {
                if self.stack.len() < 2 {
                    self.fault(
                        place,
                        Fault::Arguments {
                            command,
                            found: self.stack.len(),
                        },
                    );
                    return Err(Stop::Glyph);
                }
                let from = self.stack.len().saturating_sub(2);
                let taken: Vec<(f64, bool)> = self.stack.drain(from..).collect();
                let [(dividend, a), (divisor, b)] = taken[..] else {
                    return Err(Stop::Glyph);
                };
                let quotient = if divisor == 0.0 {
                    self.fault(place, Fault::DivideByZero);
                    0.0
                } else {
                    dividend / divisor
                };
                if (a || b) && quotient.abs() >= LARGEST_PLAIN {
                    self.fault(place, Fault::LargeNumber);
                }
                self.stack.push((quotient, false));
                Ok(Flow::Next)
            }
            CALLOTHERSUBR => self.callothersubr(place),
            POP => {
                match self.pops_left {
                    None => self.fault(place, Fault::PopAlone),
                    Some(0) => self.fault(place, Fault::TooManyPops),
                    Some(left) => self.pops_left = Some(left.saturating_sub(1)),
                }
                if self.stack.len() >= MOST_ARGUMENTS {
                    self.fault(place, Fault::StackOverflow);
                    return Err(Stop::Glyph);
                }
                // not a repair: a pop past the results takes the value PostScript's stack would
                // not hold, which is the departure just named; 0 keeps the run going.
                let value = self.results.pop().unwrap_or(0.0);
                self.stack.push((value, false));
                if hint_call == HintCall::Called {
                    self.hint_call = HintCall::Popped;
                }
                Ok(Flow::Next)
            }
            _ => Ok(self.outline(command, place, depth, was_pop)),
        }
    }

    fn callsubr(&mut self, place: Place, depth: usize, hint: bool) -> Result<Flow, Stop> {
        let Some((number, _)) = self.stack.last().copied() else {
            self.fault(
                place,
                Fault::Arguments {
                    command: CALLSUBR,
                    found: 0,
                },
            );
            return Err(Stop::Glyph);
        };
        self.take(1, place);
        let Some(index) = integer(number) else {
            self.fault(place, Fault::NotInteger(CALLSUBR));
            return Err(Stop::Glyph);
        };
        if hint && (0..=3).contains(&index) {
            self.fault(place, Fault::HintSubrIndex(index));
        }
        let subrs = self.shared.subrs;
        let Some((bytes, _)) = subrs.get(&index) else {
            self.fault(place, Fault::SubroutineOutside(index));
            return Err(Stop::Glyph);
        };
        if depth >= MOST_NESTING {
            self.fault(place, Fault::NestedTooDeep);
            return Err(Stop::Glyph);
        }
        let inner = depth.saturating_add(1);
        let hint_before = self.hint_depth;
        if hint {
            self.hint_depth = Some(inner);
        }
        let ended = self.code(bytes, Some(index), inner);
        self.hint_depth = hint_before;
        let (ended, at) = ended?;
        let end = Place {
            subr: Some(index),
            offset: at,
        };
        Ok(match ended {
            Ended::Return => Flow::Next,
            Ended::Finished => {
                self.fault(end, Fault::SubroutineWithoutReturn);
                Flow::Finished
            }
            Ended::RanOut => {
                self.fault(end, Fault::SubroutineWithoutReturn);
                Flow::Next
            }
        })
    }

    fn callothersubr(&mut self, place: Place) -> Result<Flow, Stop> {
        if self.stack.len() < 2 {
            self.fault(
                place,
                Fault::Arguments {
                    command: CALLOTHERSUBR,
                    found: self.stack.len(),
                },
            );
            return Err(Stop::Glyph);
        }
        let numbers = self.take(2, place);
        let (Some(n), Some(entry)) = (
            numbers.first().copied().and_then(integer),
            numbers.get(1).copied().and_then(integer),
        ) else {
            self.fault(place, Fault::NotInteger(CALLOTHERSUBR));
            return Err(Stop::Glyph);
        };
        // not a repair: a negative count is chapter 8's departure, named below.
        let Some(count) = usize::try_from(n)
            .ok()
            .filter(|count| *count <= self.stack.len())
        else {
            self.fault(place, Fault::OtherSubrCount(n));
            return Err(Stop::Glyph);
        };
        let arguments = self.take(count, place);
        let mut results = arguments.clone();
        let wanted = match entry {
            0 => Some(3),
            1 | 2 => Some(0),
            3 => Some(1),
            _ => None,
        };
        if wanted.is_some() {
            if !self.shared.other_subrs && !self.shared.absent_named {
                self.shared.absent_named = true;
                self.fault(place, Fault::OtherSubrsAbsent);
            }
            if self.shared.first_use.is_none() {
                self.shared.first_use = Some((self.glyph.copied(), self.glyph_at));
            }
        }
        if matches!(entry, 0..=2) {
            self.shared.judged.flex = true;
        }
        if let Some(wanted) = wanted
            && wanted != count
        {
            self.fault(place, Fault::EntryArguments { entry, found: n });
        }
        match entry {
            0 => {
                match self.flex.take() {
                    None => self.fault(place, Fault::FlexOutOfOrder(0)),
                    Some(flex) => self.flex_ends(&flex, place),
                }
                // Entry 0 hands back the end point, `x y`, for `setcurrentpoint` (section 8.4).
                if let [_, x, y] = arguments[..] {
                    results = vec![x, y];
                }
            }
            1 => {
                if self.flex.is_some() {
                    self.fault(place, Fault::FlexOutOfOrder(1));
                }
                self.flex = Some(Flex {
                    start: self.point,
                    points: Vec::with_capacity(FLEX_POINTS),
                    calls: 0,
                });
            }
            2 => match &mut self.flex {
                None => self.fault(place, Fault::FlexOutOfOrder(2)),
                Some(flex) => flex.calls = flex.calls.saturating_add(1),
            },
            3 => self.hint_call = HintCall::Called,
            12 | 13 => self.counter(entry, count, n, place),
            _ => {}
        }
        // `pop` takes arg1 first (chapter 8, page 68), so the first result sits last.
        results.reverse();
        self.results = results;
        self.pops_left = Some(count);
        Ok(Flow::Next)
    }

    /// Technical Note #5015 section 2.2's Counter Control calls.
    fn counter(&mut self, entry: i64, count: usize, n: i64, place: Place) {
        if count > MOST_COUNTER_ARGUMENTS {
            self.fault(place, Fault::EntryArguments { entry, found: n });
        }
        if self.outline_begun {
            self.fault(place, Fault::CounterControl(CounterOrder::Late));
        }
        if self.counter_ended {
            self.fault(place, Fault::CounterControl(CounterOrder::Again));
        }
        if entry == 12 {
            self.counter_open = true;
        } else {
            self.counter_open = false;
            self.counter_ended = true;
        }
    }

    /// Section 8.3: the seven points' curve, judged where entry 0 closes the sequence.
    fn flex_ends(&mut self, flex: &Flex, place: Place) {
        let moves = flex.points.len();
        if moves != FLEX_POINTS || flex.calls != FLEX_POINTS {
            self.fault(
                place,
                Fault::FlexPoints {
                    moves,
                    calls: flex.calls,
                },
            );
            return;
        }
        let [_, _, c2, join, c3, _, end] = flex.points[..] else {
            return;
        };
        let start = flex.start;
        // Level outer ends make a horizontal feature, measured in y; plumb ones a vertical one.
        let shape = |axis: fn((f64, f64)) -> f64| -> Result<f64, FlexShape> {
            if !same(axis(start), axis(end)) {
                return Err(FlexShape::OuterNotAligned);
            }
            if !same(axis(c2), axis(join)) || !same(axis(c3), axis(join)) {
                return Err(FlexShape::JoinNotAtExtreme);
            }
            Ok((axis(join) - axis(start)).abs())
        };
        let height = match shape(|p| p.1) {
            Ok(height) => Ok(height),
            Err(horizontal) => shape(|p| p.0).map_err(|vertical| {
                if horizontal == FlexShape::OuterNotAligned {
                    vertical
                } else {
                    horizontal
                }
            }),
        };
        match height {
            Err(shape) => self.fault(place, Fault::Flex(shape)),
            Ok(height) if height > TALLEST_FLEX => {
                self.fault(place, Fault::Flex(FlexShape::Tall(saturated(height))));
            }
            Ok(height) if height >= self.shared.blue_shift => {
                self.fault(place, Fault::Flex(FlexShape::BlueShift(saturated(height))));
            }
            Ok(_) => {}
        }
    }

    /// A command of the outline: one that takes its operands from the bottom and clears the stack.
    fn outline(&mut self, command: u16, place: Place, depth: usize, was_pop: bool) -> Flow {
        let Some(takes) = takes(command) else {
            self.fault(place, Fault::UnknownCommand(command));
            self.stack.clear();
            return Flow::Next;
        };
        let found = self.stack.len();
        if found != takes {
            self.fault(place, Fault::Arguments { command, found });
        }
        let operands = self.take(found, place);
        // not a repair: an operand the stack did not hold is the count's departure, named above;
        // 0 keeps the run going so what follows is judged.
        let operand = |i: usize| operands.get(i).copied().unwrap_or(0.0);
        let sidebearing = matches!(command, HSBW | SBW);
        if !self.first_judged {
            self.first_judged = true;
            if !sidebearing {
                self.fault(place, Fault::SidebearingNotFirst(command));
            }
        } else if sidebearing {
            self.fault(place, Fault::SidebearingTwice);
        }
        if !sidebearing {
            self.outline_begun = true;
        }
        if self.flex.is_some() && command != RMOVETO {
            self.fault(place, Fault::FlexCommand(command));
        }
        if let Some(hint_depth) = self.hint_depth
            && depth >= hint_depth
            && !matches!(command, HSTEM | VSTEM | HSTEM3 | VSTEM3)
        {
            self.fault(place, Fault::HintSubrCommand(command));
        }
        let (dx, dy) = match command {
            HSBW => {
                self.sidebearing = Some([operand(0), 0.0, operand(1), 0.0]);
                self.point = (operand(0), 0.0);
                (0.0, 0.0)
            }
            SBW => {
                self.sidebearing = Some([operand(0), operand(1), operand(2), operand(3)]);
                self.point = (operand(0), operand(1));
                (0.0, 0.0)
            }
            SETCURRENTPOINT => {
                if !was_pop {
                    self.fault(place, Fault::SetCurrentPointAlone);
                }
                self.point = (operand(0), operand(1));
                (0.0, 0.0)
            }
            RMOVETO | RLINETO => (operand(0), operand(1)),
            HMOVETO | HLINETO => (operand(0), 0.0),
            VMOVETO | VLINETO => (0.0, operand(0)),
            RRCURVETO => (
                operand(0) + operand(2) + operand(4),
                operand(1) + operand(3) + operand(5),
            ),
            VHCURVETO => (operand(1) + operand(3), operand(0) + operand(2)),
            HVCURVETO => (operand(0) + operand(1), operand(2) + operand(3)),
            HSTEM | VSTEM | HSTEM3 | VSTEM3 => {
                self.stem(command, &operands, place);
                (0.0, 0.0)
            }
            DOTSECTION => {
                self.dotsections = self.dotsections.saturating_add(1);
                (0.0, 0.0)
            }
            SEAC => {
                self.seac = Some(Seac {
                    subr: place.subr,
                    at: place
                        .subr
                        .and_then(|i| self.shared.subrs.get(&i))
                        .map_or(self.glyph_at, |(_, at)| *at),
                    offset: place.offset.saturating_add(self.shared.len_iv),
                    asb: operand(0),
                    bchar: operand(3),
                    achar: operand(4),
                });
                return Flow::Finished;
            }
            ENDCHAR => return Flow::Finished,
            _ => (0.0, 0.0),
        };
        self.point = (self.point.0 + dx, self.point.1 + dy);
        // A one-axis moveto inside the sequence is named above as no `rmoveto`, and still states
        // its point, so the sequence's count and curve are judged as written.
        if matches!(command, RMOVETO | HMOVETO | VMOVETO)
            && let Some(flex) = &mut self.flex
        {
            let paired = flex.points.len() == flex.calls;
            flex.points.push(self.point);
            if !paired {
                let (moves, calls) = (flex.points.len(), flex.calls);
                self.fault(place, Fault::FlexPoints { moves, calls });
            }
        }
        Flow::Next
    }

    /// The stem hints' forms: `hstem3` and `vstem3`'s zones, and the two forms of one direction
    /// not mixed (section 6.4, pages 53 and 54).
    fn stem(&mut self, command: u16, operands: &[f64], place: Place) {
        let (slot, direction): (usize, usize) = match command {
            HSTEM => (0, 0),
            HSTEM3 => (1, 0),
            VSTEM => (2, 1),
            _ => (3, 1),
        };
        if let Some(seen) = self.stems.get_mut(slot) {
            *seen = true;
        }
        let pair = direction.saturating_mul(2);
        let mixed = self
            .stems
            .get(pair..pair.saturating_add(2))
            .is_some_and(|both| both.iter().all(|s| *s));
        // not a repair: a direction is 0 or 1, both slots the array holds.
        if mixed && !self.mixed_named.get(direction).copied().unwrap_or(true) {
            if let Some(named) = self.mixed_named.get_mut(direction) {
                *named = true;
            }
            self.fault(place, Fault::StemFormsMixed(command));
        }
        if let [a, da, b, db, c, dc] = *operands
            && matches!(command, HSTEM3 | VSTEM3)
        {
            let mut zones = [(a, da), (b, db), (c, dc)];
            zones.sort_by(|x, y| x.0.total_cmp(&y.0));
            let [low, mid, high] = zones;
            let centre = |(at, width): (f64, f64)| at + width / 2.0;
            let even =
                same(low.1, high.1) && same(centre(mid) - centre(low), centre(high) - centre(mid));
            if !even {
                self.fault(place, Fault::StemThreeUneven(command));
            }
        }
    }
}

/// Where a number or command is: the `Subrs` entry, or the glyph's own charstring, and the byte
/// of its decrypted bytes past the random ones.
#[derive(Clone, Copy)]
struct Place {
    subr: Option<i64>,
    offset: usize,
}

/// How many operands a command of the outline takes (section 6.4), or `None` where Appendix 2
/// does not list the value.
const fn takes(command: u16) -> Option<usize> {
    Some(match command {
        ENDCHAR | CLOSEPATH | DOTSECTION => 0,
        HLINETO | HMOVETO | VLINETO | VMOVETO => 1,
        HSBW | HSTEM | VSTEM | RLINETO | RMOVETO | SETCURRENTPOINT => 2,
        HVCURVETO | VHCURVETO | SBW => 4,
        SEAC => 5,
        RRCURVETO | HSTEM3 | VSTEM3 => 6,
        _ => return None,
    })
}

/// `value` as an integer, where it is one.
fn integer(value: f64) -> Option<i64> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is integral and inside i32's range, which every charstring number is"
    )]
    (value.fract() == 0.0 && value.abs() <= f64::from(i32::MAX)).then_some(value as i64)
}

/// `value` rounded to an integer for a message, saturating.
fn saturated(value: f64) -> i64 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a message's number; `as` saturates outside i64's range"
    )]
    let rounded = value.round() as i64;
    rounded
}

/// Whether two coordinates are the same (see [`SAME`]).
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME
}

#[cfg(test)]
#[path = "charstrings_tests.rs"]
mod tests;
