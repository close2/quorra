//! A bare CFF program's Type 2 charstrings judged against Adobe Technical Note #5177.
//!
//! Technical Note #5176 section 14 hands a `CharStrings` INDEX's objects to the charstring format
//! `CharstringType` names, Type 2 by default, which Technical Note #5177 defines. ISO 32000-2
//! §9.9's Table 124 holds a `Type1C` or `CIDFontType0C` program to the first note and so, through
//! it, to the second; ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a
//! conforming file to both (ADR 6439, ADR 7317). The drawing readers run a glyph to draw it and
//! decline what they cannot use; this module runs every glyph of the program to its end and names
//! each place it departs from the note.
//!
//! # What is judged, by the note's section
//!
//! The note's own words are not quoted here: its notice grants no copying, so each rule is
//! paraphrased under its section number.
//!
//! - **Sections 3.2 and 3.3, the encoding**: a number or an operator the charstring's end cuts,
//!   and an operator Appendix A lists as reserved. `dotsection` (12 0) is Appendix C's deprecated
//!   form and is accepted, as a no-op that clears the stack.
//! - **Appendix B, the limits**: more than 48 arguments on the stack, more than 96 stem hints, a
//!   subroutine call nested deeper than 10, a charstring longer than 65 535 bytes, and a
//!   transient-array index outside its 32 elements.
//! - **Section 4, each operator's arguments**: a path, hint or finishing operator stated with a
//!   count its definition does not take (`rrcurveto` takes sets of six, `rcurveline` sets of six
//!   and two more, `flex` exactly 13, and so on); an arithmetic, storage, conditional or
//!   subroutine operator with fewer arguments than it takes; `roll`'s count not a non-negative
//!   integer that the stack holds (section 4.4).
//! - **Section 3.1, the optional width**: one more argument than an operator takes is the width
//!   only at the first of the operators that clear the stack — a stem hint, a mask, a moveto or
//!   `endchar` — and a departure at any other.
//! - **Section 3.1, the order**: hints come first, horizontal stems, then vertical, then
//!   `cntrmask`, then `hintmask`; a stem hint or `cntrmask` after the path has begun departs
//!   (section 4.3 says the same of every hint); a mask with no stem hint declared departs; the
//!   first path construction operator is a moveto; the charstring ends with `endchar`, and nothing
//!   follows it (section 4.2).
//! - **Sections 2.1 and 4.3, the masks**: a `hintmask` or `cntrmask` is followed by exactly the
//!   bytes one bit per declared stem needs, and the bits past the stems are zero; a stem list
//!   that a `hintmask` follows is declared with `hstemhm` and `vstemhm`, never `hstem` or `vstem`.
//!   Arguments before the first mask are its implied `vstem`s.
//! - **Sections 2.3 and 4.7, the subroutines**: the number a `callsubr` or `callgsubr` pops,
//!   biased by section 4.7's rule on the INDEX's count, names an object the Local or Global Subr
//!   INDEX holds; it is an integer; a subroutine ends with `return` or `endchar`; `return` is not
//!   run outside a subroutine.
//! - **Appendix C, `endchar`'s `seac` form**: its four further arguments' `bchar` and `achar` are
//!   codes `StandardEncoding` names a glyph at, the font has a glyph of that name, and a component
//!   is not itself built by the `seac` form.
//!
//! # What is not, and why
//!
//! - **The hints' geometry**: stems in ascending order, stems that do not overlap without a
//!   `hintmask` to separate them (section 4.3), and flex's conditions on the two curves (section
//!   2.2) are rules about where the edges and curves are, which a rasterizer's hinting reads; this
//!   reader judges the program's form and leaves them for a reader of the outline.
//! - **What the note leaves undefined rather than forbids**: an edge hint's other negative widths
//!   (section 2.1), `get` before `put`, `index` past the stack's depth beyond what it holds,
//!   division by zero and the square root of a negative number (section 4.4). Each takes a value
//!   here (0) and the run goes on, so that what follows is judged.
//! - **A `seac` component in a CID-keyed font** and in a font whose charset is a predefined Expert
//!   one: the components are named by glyph name, which a CID-keyed font does not carry and whose
//!   Expert names are Appendix C of #5176's table, which this crate does not hold.
//! - **A program whose `CharstringType` is 1**: its charstrings are Type 1's (#5176 section 14),
//!   which the Type 1 format's chapter 6 defines, not this note.
//! - **The `should`s**: a width equal to `defaultWidthX` stated anyway (section 4.2's Note 7).
//!
//! # A budget, and what `random` returns
//!
//! A subroutine may call others ten deep, so a glyph of a few bytes can run for a very long time,
//! and a CID-keyed program holds tens of thousands of glyphs. Every number and operator run
//! counts against [`BUDGET`]; a program that reaches it is named as not judged
//! ([`Reach::PastBudget`]), never refused, as ADR 6439 asks (ADR 7317 measures the number).
//! `random` (section 4.4) returns 1, a value in its range, so the verdict is a function of the
//! bytes; a program whose path turns on it is judged along that path.

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

use skrifa::raw::ps::encoding::PredefinedEncoding;

use super::{Fonts, Located, MOST_DEPARTURES, locate};

/// The numbers and operators one program may run before it is named as not judged.
///
/// The census over this disk's corpora (ADR 7317) found its most demanding program in a CID-keyed
/// font of 19 916 glyphs that ran 4 680 605 numbers and operators, in 0.07 s; every other program
/// ran fewer than 2 700 000. The budget is that program's work ten times over and more, so no
/// font a producer wrote is expected to stop short, while a crafted program whose subroutines
/// call each other ten deep stops within a second of work (about 15 ns a number or operator).
pub const BUDGET: u64 = 50_000_000;

/// The arguments the stack holds at most (Appendix B).
const MOST_ARGUMENTS: usize = 48;
/// The stem hints a charstring declares at most (Appendix B).
const MOST_STEMS: usize = 96;
/// How deep subroutine calls nest at most (Appendix B).
const MOST_NESTING: usize = 10;
/// The longest charstring (Appendix B).
const LONGEST_CHARSTRING: usize = 65_535;
/// The transient array's elements (Appendix B).
const TRANSIENT_ELEMENTS: usize = 32;

/// What judging one program's charstrings found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The departures, glyph by glyph, at most [`MOST_DEPARTURES`].
    pub departures: Vec<Departure>,
    /// How many more departures were found past [`MOST_DEPARTURES`].
    pub beyond: usize,
    /// How far the judgement reached.
    pub reach: Reach,
    /// How many numbers and operators were run, which [`BUDGET`] bounds.
    pub work: u64,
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

    fn record(&mut self, glyph: usize, at: usize, fault: Fault) {
        if self.departures.len() < MOST_DEPARTURES {
            self.departures.push(Departure { glyph, at, fault });
        } else {
            self.beyond = self.beyond.saturating_add(1);
        }
    }
}

/// How far a program's charstrings were judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Every glyph of every font was run to its end.
    Whole {
        /// How many glyphs were run.
        glyphs: usize,
    },
    /// The work reached [`BUDGET`] before the last glyph: the glyphs from `judged` on are not
    /// judged, and what was found before them stands. Where finding the charstrings reached the
    /// layout's own budget ([`super::BUDGET`]), both counts are 0: none was run, and how many the
    /// program holds is not known.
    PastBudget {
        /// How many glyphs were run to their end.
        judged: usize,
        /// How many glyphs the program holds.
        glyphs: usize,
    },
    /// The layout does not let the charstrings, or the subroutines they are read under, be
    /// found; the layout's departure is Technical Note #5176's, and named there.
    NotLocated,
    /// The Top DICT's `CharstringType` is not 2, so the charstrings are not this note's.
    NotType2(i64),
}

/// One place a charstring departs from the note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The glyph whose run reached it.
    pub glyph: usize,
    /// The byte of the program where the departing number, operator or subroutine is.
    pub at: usize,
    /// What departs.
    pub fault: Fault,
}

impl fmt::Display for Departure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "glyph {}'s charstring {} at byte {} ({})",
            self.glyph,
            self.fault,
            self.at,
            self.fault.citation()
        )
    }
}

/// What departs from the note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A number or a two-byte operator the end of the charstring or subroutine cuts.
    Cut,
    /// An operator Appendix A lists as reserved.
    ReservedOperator(u16),
    /// A number pushed onto a stack that already holds 48.
    StackOverflow,
    /// More than 96 stem hints declared.
    TooManyStems(usize),
    /// A subroutine call nested deeper than 10.
    NestedTooDeep,
    /// A charstring longer than 65 535 bytes.
    TooLong(usize),
    /// `put` or `get` with an index outside the transient array.
    TransientIndex,
    /// An operator stated with an argument count its definition does not take.
    Arguments {
        /// The operator, an escaped one as `0x0c00` plus its second byte.
        operator: u16,
        /// How many arguments the stack held.
        found: usize,
    },
    /// `roll`'s count is not a non-negative integer.
    RollCount,
    /// A stem hint or `cntrmask` after the path has begun.
    HintAfterPath(u16),
    /// A hint operator before one that section 3.1 orders ahead of it.
    HintOrder(u16),
    /// `hintmask` or `cntrmask` with no stem hint declared.
    MaskWithoutStems(u16),
    /// A mask whose bits past the declared stems are not zero.
    MaskUnusedBits(u16),
    /// Stems declared with `hstem` or `vstem` in a charstring a `hintmask` follows.
    StemsWithoutHintmaskForm(u16),
    /// A path construction operator before any moveto.
    PathBeforeMoveto(u16),
    /// A charstring that ends without `endchar`.
    NoEndchar,
    /// Bytes after the `endchar` that ends the charstring.
    AfterEndchar,
    /// A subroutine that runs out without `return` or `endchar`.
    SubroutineUnended,
    /// `return` run outside any subroutine.
    ReturnOutsideSubroutine,
    /// A subroutine number that is not an integer.
    SubroutineNumber,
    /// A biased subroutine number outside the INDEX, which holds `count` objects.
    SubroutineOutside {
        /// Whether `callgsubr` named it.
        global: bool,
        /// The biased number.
        number: i64,
        /// How many subroutines the INDEX holds.
        count: usize,
    },
    /// A `seac`-form `endchar` code `StandardEncoding` names no glyph at.
    SeacCode(i64),
    /// A `seac`-form `endchar` component the font has no glyph for.
    SeacComponentMissing(u8),
    /// A `seac`-form `endchar` whose component is itself built by the `seac` form.
    SeacNested(usize),
}

const ENDCHAR: u16 = 14;
const HSTEM: u16 = 1;
const VSTEM: u16 = 3;
const HSTEMHM: u16 = 18;
const VSTEMHM: u16 = 23;
const HINTMASK: u16 = 19;
const CNTRMASK: u16 = 20;
const ESCAPE: u16 = 0x0c00;

impl Fault {
    /// Where the rule a departure breaks is stated.
    #[must_use]
    pub fn citation(&self) -> String {
        let section = match self {
            Self::Cut => "sections 3.2 and 3.3",
            Self::ReservedOperator(_) => "section 3.3 and Appendix A",
            Self::StackOverflow
            | Self::TooManyStems(_)
            | Self::NestedTooDeep
            | Self::TooLong(_)
            | Self::TransientIndex => "Appendix B",
            Self::Arguments { operator, .. } => section_of(*operator),
            Self::RollCount => "section 4.4",
            Self::HintAfterPath(_) => "sections 3.1 and 4.3",
            Self::HintOrder(_) | Self::MaskWithoutStems(_) | Self::PathBeforeMoveto(_) => {
                "section 3.1"
            }
            Self::MaskUnusedBits(_) | Self::StemsWithoutHintmaskForm(_) => "section 4.3",
            Self::NoEndchar | Self::AfterEndchar => "sections 3.1 and 4.2",
            Self::SubroutineUnended => "section 2.3",
            Self::ReturnOutsideSubroutine
            | Self::SubroutineNumber
            | Self::SubroutineOutside { .. } => "section 4.7",
            Self::SeacCode(_) | Self::SeacComponentMissing(_) | Self::SeacNested(_) => "Appendix C",
        };
        format!("Technical Note #5177 {section}")
    }
}

/// The section of section 4 that defines `operator`.
const fn section_of(operator: u16) -> &'static str {
    match operator {
        ENDCHAR => "section 4.2",
        HSTEM | VSTEM | HSTEMHM | VSTEMHM | HINTMASK | CNTRMASK => "section 4.3",
        // abs, add, sub, div, neg, random, mul, sqrt, drop, exch, index, roll, dup
        0x0c09..=0x0c0c | 0x0c0e | 0x0c12 | 0x0c17 | 0x0c18 | 0x0c1a..=0x0c1e => "section 4.4",
        0x0c14 | 0x0c15 => "section 4.5",
        0x0c03..=0x0c05 | 0x0c0f | 0x0c16 => "section 4.6",
        10 | 29 => "section 4.7",
        _ => "section 4.1",
    }
}

/// The operator's name as Appendix A spells it.
fn spelled(operator: u16) -> String {
    let name = match operator {
        1 => "hstem",
        3 => "vstem",
        4 => "vmoveto",
        5 => "rlineto",
        6 => "hlineto",
        7 => "vlineto",
        8 => "rrcurveto",
        10 => "callsubr",
        11 => "return",
        14 => "endchar",
        18 => "hstemhm",
        19 => "hintmask",
        20 => "cntrmask",
        21 => "rmoveto",
        22 => "hmoveto",
        23 => "vstemhm",
        24 => "rcurveline",
        25 => "rlinecurve",
        26 => "vvcurveto",
        27 => "hhcurveto",
        29 => "callgsubr",
        30 => "vhcurveto",
        31 => "hvcurveto",
        0x0c00 => "dotsection",
        0x0c03 => "and",
        0x0c04 => "or",
        0x0c05 => "not",
        0x0c09 => "abs",
        0x0c0a => "add",
        0x0c0b => "sub",
        0x0c0c => "div",
        0x0c0e => "neg",
        0x0c0f => "eq",
        0x0c12 => "drop",
        0x0c14 => "put",
        0x0c15 => "get",
        0x0c16 => "ifelse",
        0x0c17 => "random",
        0x0c18 => "mul",
        0x0c1a => "sqrt",
        0x0c1b => "dup",
        0x0c1c => "exch",
        0x0c1d => "index",
        0x0c1e => "roll",
        0x0c22 => "hflex",
        0x0c23 => "flex",
        0x0c24 => "hflex1",
        0x0c25 => "flex1",
        _ if operator >= ESCAPE => return format!("12 {}", operator & 0xff),
        _ => return operator.to_string(),
    };
    name.to_owned()
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cut => write!(f, "ends inside a number or an operator"),
            Self::ReservedOperator(op) => write!(f, "runs the reserved operator {}", spelled(*op)),
            Self::StackOverflow => write!(f, "pushes a 49th argument"),
            Self::TooManyStems(n) => write!(f, "declares {n} stem hints, more than 96"),
            Self::NestedTooDeep => write!(f, "nests subroutine calls deeper than 10"),
            Self::TooLong(n) => write!(f, "is {n} bytes long, more than 65 535"),
            Self::TransientIndex => write!(f, "indexes the transient array outside its 32"),
            Self::Arguments { operator, found } => {
                write!(f, "states {} with {found} argument(s)", spelled(*operator))
            }
            Self::RollCount => write!(f, "rolls by a count that is not a non-negative integer"),
            Self::HintAfterPath(op) => write!(f, "states {} after the path began", spelled(*op)),
            Self::HintOrder(op) => write!(f, "states {} out of the hints' order", spelled(*op)),
            Self::MaskWithoutStems(op) => {
                write!(f, "states {} with no stem hint declared", spelled(*op))
            }
            Self::MaskUnusedBits(op) => {
                write!(f, "sets {}'s bits past the declared stems", spelled(*op))
            }
            Self::StemsWithoutHintmaskForm(op) => write!(
                f,
                "declares stems with {} and then runs hintmask",
                spelled(*op)
            ),
            Self::PathBeforeMoveto(op) => {
                write!(f, "begins its path with {}, not a moveto", spelled(*op))
            }
            Self::NoEndchar => write!(f, "ends without endchar"),
            Self::AfterEndchar => write!(f, "holds bytes after its endchar"),
            Self::SubroutineUnended => {
                write!(f, "calls a subroutine that ends without return or endchar")
            }
            Self::ReturnOutsideSubroutine => write!(f, "runs return outside any subroutine"),
            Self::SubroutineNumber => write!(f, "calls a subroutine number that is no integer"),
            Self::SubroutineOutside {
                global,
                number,
                count,
            } => write!(
                f,
                "calls {} subroutine {number} of {count}",
                if *global { "global" } else { "local" }
            ),
            Self::SeacCode(code) => write!(
                f,
                "names component code {code}, at which StandardEncoding names no glyph"
            ),
            Self::SeacComponentMissing(code) => write!(
                f,
                "names component code {code}, whose StandardEncoding name the font has no glyph for"
            ),
            Self::SeacNested(component) => write!(
                f,
                "names component glyph {component}, itself built by endchar's seac form"
            ),
        }
    }
}

/// Judges every Type 2 charstring of a bare CFF program against Technical Note #5177, within
/// [`BUDGET`]. See the module comment for what is and is not judged.
#[must_use]
pub fn judge(data: &[u8]) -> Judged {
    judge_within(data, BUDGET)
}

/// [`judge`] under another budget, so a test can reach it.
#[must_use]
pub fn judge_within(data: &[u8], budget: u64) -> Judged {
    let mut judged = Judged {
        departures: Vec::new(),
        beyond: 0,
        reach: Reach::NotLocated,
        work: 0,
    };
    let (global, fonts) = match locate(data) {
        Fonts::Located(global, fonts) => (global, fonts),
        Fonts::Unread => return judged,
        Fonts::PastBudget => {
            judged.reach = Reach::PastBudget {
                judged: 0,
                glyphs: 0,
            };
            return judged;
        }
    };
    let mut fonts_located = Vec::with_capacity(fonts.len());
    for font in fonts {
        let Some(font) = font else {
            return judged;
        };
        if font.charstring_type != 2 {
            judged.reach = Reach::NotType2(font.charstring_type);
            return judged;
        }
        fonts_located.push(font);
    }
    let glyphs = fonts_located
        .iter()
        .map(|font| font.charstrings().len())
        .sum::<usize>();
    let mut left = budget;
    let mut run = 0usize;
    for font in &fonts_located {
        match judge_font(data, &global, font, &mut left, &mut judged) {
            Ok(()) => run = run.saturating_add(font.charstrings().len()),
            Err(done) => {
                judged.reach = Reach::PastBudget {
                    judged: run.saturating_add(done),
                    glyphs,
                };
                judged.work = budget;
                return judged;
            }
        }
    }
    judged.reach = Reach::Whole { glyphs };
    judged.work = budget.saturating_sub(left);
    judged
}

/// Runs every glyph of one font; `Err` carries how many glyphs ran to their end before the
/// budget was spent.
fn judge_font(
    data: &[u8],
    global: &[Range<usize>],
    font: &Located,
    left: &mut u64,
    judged: &mut Judged,
) -> Result<(), usize> {
    let glyphs = font.charstrings();
    let mut seac = Vec::with_capacity(glyphs.len());
    for (glyph, range) in glyphs.iter().enumerate() {
        let local = font
            .local_subrs(glyph)
        // not a repair: a glyph whose Font DICT is past the INDEX, or whose Private DICT locates
        // no Local Subr INDEX, has none to call, so a `callsubr` in it names a subroutine outside.
        .unwrap_or(&[]);
        if range.len() > LONGEST_CHARSTRING {
            judged.record(glyph, range.start, Fault::TooLong(range.len()));
        }
        let mut run = Run {
            data,
            global,
            local,
            names: font.names.as_ref(),
            glyph,
            left,
            judged,
            stack: Vec::with_capacity(MOST_ARGUMENTS),
            transient: [0.0; TRANSIENT_ELEMENTS],
            stems: 0,
            width_open: true,
            hint_rank: 0,
            path_begun: false,
            moved: false,
            plain_stems: None,
            hintmask: false,
            seac: None,
        };
        match run.charstring(range.clone()) {
            Err(Stop::Budget) => return Err(glyph),
            Err(Stop::Glyph) | Ok(()) => {}
        }
        if let (Some(at), true) = (run.plain_stems, run.hintmask) {
            let (operator, at) = at;
            run.judged
                .record(glyph, at, Fault::StemsWithoutHintmaskForm(operator));
        }
        seac.push(run.seac);
    }
    // A component built by the seac form is known only once every glyph has run.
    for (glyph, components) in seac.iter().enumerate() {
        let Some((at, components)) = components else {
            continue;
        };
        for component in components {
            if seac.get(*component).is_some_and(Option::is_some) {
                judged.record(glyph, *at, Fault::SeacNested(*component));
            }
        }
    }
    Ok(())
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
    /// At `endchar`.
    Endchar,
    /// At `return`.
    Return,
    /// At the end of its bytes.
    RanOut,
}

/// One glyph's run: the interpreter's state, which Technical Note #5177 section 3.1's order and
/// section 4's operators read.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact section 3.1's order asks about the run so far; a state enum \
              would have to name their combinations, which the order does not"
)]
struct Run<'r> {
    data: &'r [u8],
    global: &'r [Range<usize>],
    local: &'r [Range<usize>],
    /// Each name's glyph, where a `seac` component can be looked up by name.
    names: Option<&'r HashMap<u16, usize>>,
    glyph: usize,
    left: &'r mut u64,
    judged: &'r mut Judged,
    stack: Vec<f64>,
    transient: [f64; TRANSIENT_ELEMENTS],
    /// The stem hints declared so far.
    stems: usize,
    /// No operator that clears the stack has run, so one more argument is the width.
    width_open: bool,
    /// The last hint class run: 1 horizontal stems, 2 vertical, 3 `cntrmask`, 4 `hintmask`.
    hint_rank: u8,
    /// A path construction operator or a moveto has run.
    path_begun: bool,
    /// A moveto has run.
    moved: bool,
    /// The first `hstem` or `vstem`, and where.
    plain_stems: Option<(u16, usize)>,
    /// A `hintmask` has run.
    hintmask: bool,
    /// The `seac` form's components, and where.
    seac: Option<(usize, Vec<usize>)>,
}

/// Which counts a path, hint or finishing operator takes, without the width.
fn takes(operator: u16, n: usize, in_hints: bool) -> bool {
    match operator {
        HSTEM | VSTEM | HSTEMHM | VSTEMHM | 5 => n >= 2 && n.is_multiple_of(2),
        // Section 4.3: arguments before a mask in the hints are its implied vstems.
        HINTMASK | CNTRMASK => n == 0 || (in_hints && n.is_multiple_of(2)),
        21 => n == 2,
        4 | 22 | 0x0c00 => n == usize::from(operator != 0x0c00),
        ENDCHAR => n == 0 || n == 4,
        6 | 7 => n >= 1,
        8 => n >= 6 && n.is_multiple_of(6),
        26 | 27 | 30 | 31 => n >= 4 && n % 4 <= 1,
        24 => n >= 8 && n.saturating_sub(2).is_multiple_of(6),
        25 => n >= 8 && n.is_multiple_of(2),
        0x0c22 => n == 7,
        0x0c23 => n == 13,
        0x0c24 => n == 9,
        0x0c25 => n == 11,
        _ => false,
    }
}

/// Whether the width may precede `operator`: section 3.1 puts it before the first stem hint,
/// mask, moveto or `endchar`.
const fn may_carry_width(operator: u16) -> bool {
    matches!(
        operator,
        HSTEM | VSTEM | HSTEMHM | VSTEMHM | HINTMASK | CNTRMASK | 4 | 21 | 22 | ENDCHAR
    )
}

/// How many arguments an arithmetic, storage or conditional operator takes off the stack.
const fn arity(operator: u16) -> Option<usize> {
    Some(match operator {
        0x0c17 => 0,
        0x0c05 | 0x0c09 | 0x0c0e | 0x0c12 | 0x0c15 | 0x0c1a | 0x0c1b | 0x0c1d => 1,
        0x0c03 | 0x0c04 | 0x0c0a..=0x0c0c | 0x0c0f | 0x0c14 | 0x0c18 | 0x0c1c | 0x0c1e => 2,
        0x0c16 => 4,
        _ => return None,
    })
}

/// Whether Appendix A lists `operator` as reserved.
const fn reserved(operator: u16) -> bool {
    match operator {
        0
        | 2
        | 9
        | 13
        | 15..=17
        | 0x0c01
        | 0x0c02
        | 0x0c06..=0x0c08
        | 0x0c0d
        | 0x0c10
        | 0x0c11
        | 0x0c13
        | 0x0c19
        | 0x0c1f..=0x0c21 => true,
        _ => operator >= 0x0c26,
    }
}

impl Run<'_> {
    /// Runs a glyph's own charstring.
    fn charstring(&mut self, range: Range<usize>) -> Result<(), Stop> {
        let end = range.end;
        // `code` records a `return` at depth 0 and stops there, so only running out departs here.
        if let Ended::RanOut = self.code(range, 0)? {
            self.fault(end, Fault::NoEndchar);
        }
        Ok(())
    }

    fn fault(&mut self, at: usize, fault: Fault) {
        self.judged.record(self.glyph, at, fault);
    }

    fn stop(&mut self, at: usize, fault: Fault) -> Result<Ended, Stop> {
        self.fault(at, fault);
        Err(Stop::Glyph)
    }

    fn push(&mut self, at: usize, value: f64) -> Result<(), Stop> {
        if self.stack.len() >= MOST_ARGUMENTS {
            self.fault(at, Fault::StackOverflow);
            return Err(Stop::Glyph);
        }
        self.stack.push(value);
        Ok(())
    }

    fn spend(&mut self) -> Result<(), Stop> {
        *self.left = self.left.checked_sub(1).ok_or(Stop::Budget)?;
        Ok(())
    }

    /// Runs one piece of code — a charstring at depth 0, a subroutine deeper — to its end.
    fn code(&mut self, range: Range<usize>, depth: usize) -> Result<Ended, Stop> {
        let mut cursor = range.start;
        while cursor < range.end {
            self.spend()?;
            let at = cursor;
            let Some(&b0) = self.data.get(at) else {
                return self.stop(at, Fault::Cut);
            };
            let byte = |offset: usize| {
                at.checked_add(offset)
                    .filter(|i| *i < range.end)
                    .and_then(|i| self.data.get(i))
                    .copied()
            };
            // Section 3.2's number forms.
            let number = match b0 {
                32..=246 => Some((f64::from(b0) - 139.0, 1)),
                247..=250 => byte(1).map(|w| {
                    (
                        f64::from(b0.saturating_sub(247)) * 256.0 + f64::from(w) + 108.0,
                        2,
                    )
                }),
                251..=254 => byte(1).map(|w| {
                    (
                        -(f64::from(b0.saturating_sub(251)) * 256.0) - f64::from(w) - 108.0,
                        2,
                    )
                }),
                28 => byte(1)
                    .zip(byte(2))
                    .map(|(hi, lo)| (f64::from(i16::from_be_bytes([hi, lo])), 3)),
                255 => (|| {
                    let bytes = [byte(1)?, byte(2)?, byte(3)?, byte(4)?];
                    Some((f64::from(i32::from_be_bytes(bytes)) / 65_536.0, 5))
                })(),
                _ => {
                    let (operator, width) = if b0 == 12 {
                        match byte(1) {
                            Some(b1) => (ESCAPE | u16::from(b1), 2),
                            None => return self.stop(at, Fault::Cut),
                        }
                    } else {
                        (u16::from(b0), 1)
                    };
                    cursor = at.saturating_add(width);
                    match self.operator(operator, at, &mut cursor, range.end, depth)? {
                        Some(ended) => {
                            if matches!(ended, Ended::Endchar) && depth == 0 && cursor < range.end {
                                self.fault(cursor, Fault::AfterEndchar);
                            }
                            return Ok(ended);
                        }
                        None => continue,
                    }
                }
            };
            let Some((value, width)) = number else {
                return self.stop(at, Fault::Cut);
            };
            self.push(at, value)?;
            cursor = at.saturating_add(width);
        }
        Ok(Ended::RanOut)
    }

    /// Runs one operator; `Some` where it ends the code it is in.
    fn operator(
        &mut self,
        operator: u16,
        at: usize,
        cursor: &mut usize,
        end: usize,
        depth: usize,
    ) -> Result<Option<Ended>, Stop> {
        if reserved(operator) {
            return self.stop(at, Fault::ReservedOperator(operator)).map(Some);
        }
        match operator {
            10 | 29 => return self.call(operator == 29, at, depth),
            11 => {
                if depth == 0 {
                    return self.stop(at, Fault::ReturnOutsideSubroutine).map(Some);
                }
                return Ok(Some(Ended::Return));
            }
            _ => {}
        }
        if let Some(arity) = arity(operator) {
            self.arithmetic(operator, arity, at)?;
            return Ok(None);
        }
        self.clearing(operator, at);
        if matches!(operator, HINTMASK | CNTRMASK) {
            self.mask(operator, at, cursor, end)?;
        }
        Ok((operator == ENDCHAR).then_some(Ended::Endchar))
    }

    /// An operator that clears the stack: a path, hint or finishing operator, judged for its
    /// argument count, its place in section 3.1's order and, for `endchar`, its `seac` form.
    fn clearing(&mut self, operator: u16, at: usize) {
        let n = self.stack.len();
        let in_hints = !self.path_begun;
        let width = if takes(operator, n, in_hints) {
            false
        } else if self.width_open
            && may_carry_width(operator)
            && n >= 1
            && takes(operator, n.saturating_sub(1), in_hints)
        {
            true
        } else {
            self.fault(at, Fault::Arguments { operator, found: n });
            false
        };
        let arguments = n.saturating_sub(usize::from(width));
        if may_carry_width(operator) {
            self.width_open = false;
        }
        match operator {
            HSTEM | VSTEM | HSTEMHM | VSTEMHM => {
                let rank = if matches!(operator, HSTEM | HSTEMHM) {
                    1
                } else {
                    2
                };
                self.hint(operator, at, rank);
                if matches!(operator, HSTEM | VSTEM) && self.plain_stems.is_none() {
                    self.plain_stems = Some((operator, at));
                }
                self.declare(at, arguments / 2);
            }
            HINTMASK | CNTRMASK => {
                if arguments > 0 && in_hints {
                    self.hint(VSTEMHM, at, 2);
                    self.declare(at, arguments / 2);
                }
                if operator == CNTRMASK {
                    self.hint(operator, at, 3);
                } else {
                    self.hintmask = true;
                    if in_hints {
                        self.hint_rank = self.hint_rank.max(4);
                    }
                }
            }
            4 | 21 | 22 => {
                self.path_begun = true;
                self.moved = true;
            }
            ENDCHAR => {
                if arguments == 4 {
                    self.seac(at);
                }
            }
            0x0c00 => {}
            _ => {
                if !self.moved {
                    self.moved = true;
                    self.fault(at, Fault::PathBeforeMoveto(operator));
                }
                self.path_begun = true;
            }
        }
        self.stack.clear();
    }

    /// A hint of section 3.1's `rank`, which may not follow a higher rank or the path.
    fn hint(&mut self, operator: u16, at: usize, rank: u8) {
        if self.path_begun {
            self.fault(at, Fault::HintAfterPath(operator));
        } else if rank < self.hint_rank {
            self.fault(at, Fault::HintOrder(operator));
        }
        self.hint_rank = self.hint_rank.max(rank);
    }

    fn declare(&mut self, at: usize, stems: usize) {
        let before = self.stems;
        self.stems = self.stems.saturating_add(stems);
        if before <= MOST_STEMS && self.stems > MOST_STEMS {
            self.fault(at, Fault::TooManyStems(self.stems));
        }
    }

    /// Section 4.3: the mask's bytes, one bit a declared stem, the bits past them zero.
    fn mask(
        &mut self,
        operator: u16,
        at: usize,
        cursor: &mut usize,
        end: usize,
    ) -> Result<(), Stop> {
        if self.stems == 0 {
            // The mask's length is a count of stems, and there are none: what follows is not
            // known to be the mask or the next operator.
            self.fault(at, Fault::MaskWithoutStems(operator));
            return Err(Stop::Glyph);
        }
        let bytes = self.stems.div_ceil(8);
        let mask_end = cursor.saturating_add(bytes);
        let Some(last) = mask_end
            .checked_sub(1)
            .filter(|_| mask_end <= end)
            .and_then(|last| self.data.get(last))
        else {
            self.fault(at, Fault::Cut);
            return Err(Stop::Glyph);
        };
        let spare = bytes.saturating_mul(8).saturating_sub(self.stems);
        // not a repair: a spare count of at most 7 always fits a byte; the arm is the type's, not
        // the file's.
        let unused = u8::try_from((1u16 << spare).saturating_sub(1)).unwrap_or(u8::MAX);
        if last & unused != 0 {
            self.fault(at, Fault::MaskUnusedBits(operator));
        }
        *cursor = mask_end;
        Ok(())
    }

    /// Appendix C: `endchar`'s four further arguments, `adx ady bchar achar`. A code names a
    /// glyph through `StandardEncoding`, and the component is the font's glyph of that name.
    fn seac(&mut self, at: usize) {
        let n = self.stack.len();
        let mut components = Vec::with_capacity(2);
        for slot in [n.saturating_sub(2), n.saturating_sub(1)] {
            let Some(&value) = self.stack.get(slot) else {
                continue;
            };
            let Some((code, sid)) = integer(value)
                // not a repair: a code past a byte names nothing in StandardEncoding, which is the
                // departure below.
                .and_then(|code| u8::try_from(code).ok())
                .and_then(|code| {
                    let sid = PredefinedEncoding::Standard.sid(code)?.to_u16();
                    (sid != 0).then_some((code, sid))
                })
            else {
                self.fault(at, Fault::SeacCode(saturated(value)));
                continue;
            };
            // A CID-keyed font names no glyph, and an Expert charset's names are a table this crate
            // does not hold: there the component is not judged (module comment).
            let Some(names) = self.names else {
                continue;
            };
            match names.get(&sid) {
                Some(&glyph) => components.push(glyph),
                None => self.fault(at, Fault::SeacComponentMissing(code)),
            }
        }
        self.seac = Some((at, components));
    }

    /// Sections 4.4 to 4.6: an operator that takes its arguments off the top of the stack and
    /// pushes its result. A stack too shallow for it stops the glyph: what it would have pushed is
    /// unknown, and so is every count after it.
    #[expect(
        clippy::float_cmp,
        reason = "section 4.6's `eq`, `and`, `or` and `not` compare the values exactly, and so does \
                  this"
    )]
    fn arithmetic(&mut self, operator: u16, arity: usize, at: usize) -> Result<(), Stop> {
        let n = self.stack.len();
        if n < arity {
            self.fault(at, Fault::Arguments { operator, found: n });
            return Err(Stop::Glyph);
        }
        let mut taken = self.stack.split_off(n.saturating_sub(arity));
        // not a repair: `arity` arguments were checked present above; 0 is never read for them.
        let a = taken.first().copied().unwrap_or(0.0);
        // not a repair: `arity` arguments were checked present above; 0 is never read for them.
        let b = taken.get(1).copied().unwrap_or(0.0);
        let truth = |value: bool| if value { 1.0 } else { 0.0 };
        let result = match operator {
            0x0c03 => truth(a != 0.0 && b != 0.0),
            0x0c04 => truth(a != 0.0 || b != 0.0),
            0x0c05 => truth(a == 0.0),
            0x0c09 => a.abs(),
            0x0c0a => a + b,
            0x0c0b => a - b,
            // Undefined on overflow: a quotient by zero takes 0 (module comment).
            0x0c0c => {
                if b == 0.0 {
                    0.0
                } else {
                    a / b
                }
            }
            0x0c0e => -a,
            0x0c0f => truth(a == b),
            0x0c14 => {
                let slot = self.transient_slot(b, at)?;
                if let Some(cell) = self.transient.get_mut(slot) {
                    *cell = a;
                }
                return Ok(());
            }
            0x0c15 => {
                let slot = self.transient_slot(a, at)?;
                // not a repair: `transient_slot` answered a slot inside the array; `get` before
                // `put` is the note's undefined value, 0 (module comment).
                self.transient.get(slot).copied().unwrap_or(0.0)
            }
            0x0c16 => {
                let (s1, s2, v1, v2) = (a, b, taken.get(2), taken.get(3));
                if v1 <= v2 { s1 } else { s2 }
            }
            0x0c17 => 1.0,
            0x0c18 => a * b,
            // Undefined for a negative number: 0 (module comment).
            0x0c1a => a.max(0.0).sqrt(),
            0x0c1b => {
                self.push(at, a)?;
                a
            }
            0x0c1c => {
                taken.swap(0, 1);
                for value in taken {
                    self.push(at, value)?;
                }
                return Ok(());
            }
            0x0c1d => {
                // Element i from the top, the top itself where i is negative; past the stack's
                // depth the note leaves it undefined, and it is taken as the deepest element.
                // not a repair: a negative i copies the top (section 4.4); a fraction is undefined
                // there and taken as 0 (module comment).
                let i = integer(a).unwrap_or(0).max(0);
                let depth = self.stack.len();
                // not a repair: an i past the stack's depth is the departure recorded in the
                // `else`.
                let Some(from_top) = usize::try_from(i).ok().filter(|i| *i < depth) else {
                    self.fault(at, Fault::Arguments { operator, found: n });
                    return Err(Stop::Glyph);
                };
                self.stack
                    .get(depth.saturating_sub(from_top.saturating_add(1)))
                    .copied()
                    // not a repair: the index was checked inside the stack above.
                    .unwrap_or(0.0)
            }
            0x0c1e => {
                let (Some(count), Some(shift)) = (integer(a), integer(b)) else {
                    self.fault(at, Fault::RollCount);
                    return Err(Stop::Glyph);
                };
                let Some(count) = usize::try_from(count)
                    // not a repair: a negative count is the `RollCount` departure in the `else`.
                    .ok()
                    .filter(|c| *c <= self.stack.len())
                else {
                    self.fault(at, Fault::RollCount);
                    return Err(Stop::Glyph);
                };
                let depth = self.stack.len();
                if let Some(rolled) = self.stack.get_mut(depth.saturating_sub(count)..)
                    && count > 0
                {
                    // not a repair: a count inside the 48-element stack always fits `i64` and a
                    // remainder below it `usize`.
                    let by = usize::try_from(shift.rem_euclid(i64::try_from(count).unwrap_or(1)))
                        .unwrap_or(0);
                    rolled.rotate_right(by);
                }
                return Ok(());
            }
            // `drop` pushes nothing.
            _ => return Ok(()),
        };
        self.push(at, result)
    }

    /// Appendix B: the transient array's 32 elements, indexed by an integer.
    fn transient_slot(&mut self, index: f64, at: usize) -> Result<usize, Stop> {
        let slot = integer(index)
            // not a repair: an index outside the 32 elements is the `TransientIndex` departure
            // below.
            .and_then(|i| usize::try_from(i).ok())
            .filter(|i| *i < TRANSIENT_ELEMENTS);
        slot.ok_or_else(|| {
            self.fault(at, Fault::TransientIndex);
            Stop::Glyph
        })
    }

    /// Section 4.7: `callsubr` or `callgsubr`, the number on top of the stack biased by the
    /// INDEX's count.
    fn call(&mut self, global: bool, at: usize, depth: usize) -> Result<Option<Ended>, Stop> {
        let operator = if global { 29 } else { 10 };
        let Some(number) = self.stack.pop() else {
            return self
                .stop(at, Fault::Arguments { operator, found: 0 })
                .map(Some);
        };
        let Some(number) = integer(number) else {
            return self.stop(at, Fault::SubroutineNumber).map(Some);
        };
        let subrs = if global { self.global } else { self.local };
        let count = subrs.len();
        let biased = number.saturating_add(super::super::bias(count));
        let Some(range) = usize::try_from(biased)
            // not a repair: a negative biased number names no subroutine, the `SubroutineOutside`
            // departure below.
            .ok()
            .and_then(|index| subrs.get(index))
            .cloned()
        else {
            return self
                .stop(
                    at,
                    Fault::SubroutineOutside {
                        global,
                        number: biased,
                        count,
                    },
                )
                .map(Some);
        };
        if depth >= MOST_NESTING {
            return self.stop(at, Fault::NestedTooDeep).map(Some);
        }
        let end = range.end;
        match self.code(range, depth.saturating_add(1))? {
            Ended::Return => Ok(None),
            Ended::Endchar => Ok(Some(Ended::Endchar)),
            Ended::RanOut => self.stop(end, Fault::SubroutineUnended).map(Some),
        }
    }
}

/// `value` as an integer, where it is one.
fn integer(value: f64) -> Option<i64> {
    // not a repair: a value with a fraction, or past what an i64 holds, is no integer.
    (value.fract() == 0.0 && value.abs() < 9.0e15).then(|| saturated(value))
}

/// `value` truncated toward zero into an `i64`, for a message.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a charstring's numbers are at most 32 767 and a quotient of them; `as` saturates \
              what is past `i64`, which only a message reads"
)]
fn saturated(value: f64) -> i64 {
    value as i64
}

#[cfg(test)]
#[path = "charstrings_tests.rs"]
mod tests;
