//! A bare CFF program judged against the structure Adobe Technical Note #5176 gives it.
//!
//! ISO 32000-2 §9.9's Table 124 says a `/FontFile3` program of `/Subtype` `Type1C` or
//! `CIDFontType0C` shall conform to Technical Note #5176, and §9.9 says an embedded CFF file
//! shall consist of exactly one font or `CIDFont`; ISO 19005-2 section 6.2.11.2 and ISO 19005-4
//! section 6.2.10.2 hold a conforming file to both. The rest of this crate reads CFF to draw: it
//! takes what a glyph needs and declines the rest. This module reads the whole layout and names
//! every place the bytes depart from the note, which is the other job (ADR 6439, ADR 7173).
//!
//! # What is judged, by the note's section
//!
//! The note's own words are not quoted here: its notice grants no copying, so each rule is
//! paraphrased under its section number.
//!
//! - **Section 6, the header**: major version 1, the only one the note defines; a header size
//!   that covers its own four fields; an absolute offset size of 1 to 4.
//! - **Section 5, every INDEX**: an offset size of 1 to 4, a first offset of 1, offsets that never
//!   decrease, and object data inside the program. The INDEXes are the Name, Top DICT, String and
//!   Global Subr INDEXes in their fixed order (section 2), the `CharStrings` INDEX, a CID-keyed
//!   font's Font DICT INDEX, and every Local Subr INDEX a Private DICT locates (section 16).
//! - **Sections 7 and 8**: at least one name, and as many Top DICTs as names; and **§9.9**'s one
//!   font.
//! - **Section 4 and Appendix H, every DICT**: no reserved byte, no reserved operator, no more than
//!   48 operands before an operator, no operands left without an operator, and a real number
//!   whose nibbles hold no reserved nibble and end in the 0xf that pads it to a whole byte. That a
//!   real states a digit at all is `fonts/compact-font-reals-state-a-number`'s, and not repeated.
//! - **Sections 9, 15 and 18, each operator in its place and with its operands**: a Top DICT and
//!   a Font DICT hold only Table 9's and Table 10's operators, a Private DICT only Table 23's; a
//!   SID, boolean, number, array or delta operand is the count and kind Table 6 gives it; an
//!   offset is an integer inside the program; a SID names a standard string or one the String
//!   INDEX holds (section 10).
//! - **The entries a font cannot do without**: `CharStrings` (it has no default), `Private` for a
//!   font not CID-keyed (section 15 requires a Private DICT), and for a CID-keyed font `ROS` first
//!   in its Top DICT, `FDArray` and `FDSelect` present, each Font DICT locating a Private DICT, no
//!   `Encoding` and no predefined charset (sections 9, 13 and 18). A `SyntheticBase` comes first
//!   in its Top DICT and names another font of the set that is neither CID-keyed nor synthetic
//!   (section 17).
//! - **Sections 11 and 14**: a `CharStrings` INDEX that holds glyph 0.
//! - **Section 13, the charset**: format 0, 1 or 2, inside the program, its names unique and none
//!   of them glyph 0's; a SID that resolves; a predefined charset no shorter than the font.
//! - **Section 12, the encoding**: format 0 or 1, with or without supplements, inside the program;
//!   no more codes than the font has glyphs after glyph 0, no range past code 255, and each
//!   supplement naming a glyph the main table already encodes.
//! - **Section 15's order**: `OtherBlues` after `BlueValues`, `FamilyOtherBlues` after
//!   `FamilyBlues`.
//! - **Section 19, `FDSelect`**: format 0 or 3, inside the program, every index naming a Font DICT
//!   the Font DICT INDEX holds; format 3's first range at glyph 0, its ranges in increasing order,
//!   and its sentinel the glyph count.
//!
//! # What is not, and why
//!
//! - **The charstrings.** Section 14 hands them to their own format, Technical Note #5177 for the
//!   Type 2 charstrings `CharstringType` defaults to. Judging them is interpreting every glyph,
//!   which is ADR 6439's third binding concern (a budget) and its own reader; it stays with
//!   `fonts/font-programs-conform-to-their-own-specifications`.
//! - **The `should`s and the advice**: a name's length and characters (section 7), the formats
//!   recommended for an ordering (sections 12, 13 and 19) — the note prefers, it does not require.
//! - **The Name INDEX's sort order** (section 7) is about a set of fonts, which §9.9 forbids
//!   already; a program with two names is reported once, under §9.9.
//! - **A supplement over a predefined Expert charset**: which glyph a SID names there is Appendix
//!   C's table, which this crate does not carry; the supplement is left unjudged, not guessed at.
//!
//! # How a defect is reported once
//!
//! A structure that cannot be located stops the checks that would read through it: a `CharStrings`
//! INDEX that cannot be read leaves the charset and the `FDSelect` unread, since both are sized
//! by its count. So a single broken offset is one departure, not a cascade of them. An INDEX many
//! DICTs locate is read once, and departs once.
//!
//! # A budget
//!
//! Offsets may make any number of DICTs locate structures that overlap, so what is read counts
//! against [`BUDGET`]; a program that reaches it is said to be not judged whole
//! ([`Judged::past_budget`]), never refused, as ADR 6439 asks (ADR 9562).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use super::{DictKind, STANDARD_STRINGS, index_offset, small_operand};

/// The most departures one program records; past it they are counted.
///
/// A format-0 `FDSelect` of 65 535 glyphs pointing past the Font DICT INDEX is 65 535 departures
/// of one defect, and a report that listed them would bury every other one.
pub const MOST_DEPARTURES: usize = 64;

/// The highest SID Table 2 admits; 65 000 and above are left to implementations (section 10).
const HIGHEST_SID: i64 = 64_999;

/// The most operands an operator may follow (section 4).
const MOST_OPERANDS: usize = 48;

/// The most steps one program's layout is read with: a step for each byte of a DICT, each glyph an
/// `FDSelect` answers for and each font, and eight for each object of an INDEX and each glyph
/// a charset names.
///
/// Offsets are the file's to state, so any number of DICTs may locate structures that overlap, and
/// reading each costs the product of the two counts (ADR 9562). A font of 65 535 glyphs under 256
/// Font DICTs, each with a thousand subroutines of its own, takes some 3 200 000 steps, a
/// fifteenth of this.
pub const BUDGET: u64 = 50_000_000;

/// What an INDEX object or a charset's name costs of [`BUDGET`]: each is kept, in some sixteen
/// bytes or thirty, where a step otherwise keeps nothing.
const HELD: usize = 8;

/// What judging one program found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The departures, in the order the program's layout reaches them, at most
    /// [`MOST_DEPARTURES`].
    pub departures: Vec<Departure>,
    /// How many more departures were found past [`MOST_DEPARTURES`].
    pub beyond: usize,
    /// Whether the reading reached [`BUDGET`] before the last structure: what was found before
    /// stands, and what was not read is not judged.
    pub past_budget: bool,
    /// What is left of the budget.
    left: u64,
}

impl Default for Judged {
    /// Nothing found yet, under [`BUDGET`].
    fn default() -> Self {
        Self::within(BUDGET)
    }
}

impl Judged {
    /// Nothing found yet, under `budget`.
    const fn within(budget: u64) -> Self {
        Self {
            departures: Vec::new(),
            beyond: 0,
            past_budget: false,
            left: budget,
        }
    }

    /// Whether the whole layout was judged and departs from the note nowhere this module looks.
    #[must_use]
    pub fn conforms(&self) -> bool {
        self.departures.is_empty() && !self.past_budget
    }

    /// Takes `steps` of what is left of the budget; `None`, and nothing read or recorded from
    /// there on, where fewer are left.
    fn spend(&mut self, steps: usize) -> Option<()> {
        let left = u64::try_from(steps)
            // not a repair: a count past `u64` is past any budget, which is what is said.
            .ok()
            .and_then(|steps| self.left.checked_sub(steps));
        self.past_budget |= left.is_none();
        self.left = left.unwrap_or_default();
        left.map(|_| ())
    }

    /// Every departure found, the counted ones included.
    #[must_use]
    pub fn count(&self) -> usize {
        self.departures.len().saturating_add(self.beyond)
    }

    /// Records a departure. One met past the budget is none: a structure left unread is neither
    /// absent nor broken.
    fn record(&mut self, at: usize, fault: Fault) {
        if self.past_budget {
            return;
        }
        if self.departures.len() < MOST_DEPARTURES {
            self.departures.push(Departure { at, fault });
        } else {
            self.beyond = self.beyond.saturating_add(1);
        }
    }
}

/// One place the program departs from the note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The byte of the program where the departing structure, entry or value begins.
    pub at: usize,
    /// What departs.
    pub fault: Fault,
}

impl fmt::Display for Departure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at byte {} ({})",
            self.fault,
            self.at,
            self.fault.citation()
        )
    }
}

/// A structure of the layout section 2 gives a CFF program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Structure {
    /// The header (section 6).
    Header,
    /// The Name INDEX (section 7).
    NameIndex,
    /// The Top DICT INDEX (section 8).
    TopDictIndex,
    /// The String INDEX (section 10).
    StringIndex,
    /// The Global Subr INDEX (section 16).
    GlobalSubrIndex,
    /// A font's `CharStrings` INDEX (section 14).
    CharStringsIndex,
    /// A CID-keyed font's Font DICT INDEX (section 18).
    FontDictIndex,
    /// A Local Subr INDEX a Private DICT locates (section 16).
    LocalSubrIndex,
    /// A DICT (section 4).
    Dict(DictKind),
    /// A charset (section 13).
    Charset,
    /// An encoding (section 12).
    FontEncoding,
    /// An `FDSelect` (section 19).
    FdSelect,
}

impl Structure {
    const fn name(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::NameIndex => "Name INDEX",
            Self::TopDictIndex => "Top DICT INDEX",
            Self::StringIndex => "String INDEX",
            Self::GlobalSubrIndex => "Global Subr INDEX",
            Self::CharStringsIndex => "CharStrings INDEX",
            Self::FontDictIndex => "Font DICT INDEX",
            Self::LocalSubrIndex => "Local Subr INDEX",
            Self::Dict(DictKind::Top) => "Top DICT",
            Self::Dict(DictKind::Private) => "Private DICT",
            Self::Dict(DictKind::Font) => "Font DICT",
            Self::Charset => "charset",
            Self::FontEncoding => "encoding",
            Self::FdSelect => "FDSelect",
        }
    }

    const fn section(self) -> &'static str {
        match self {
            Self::Header => "6",
            Self::NameIndex => "7",
            Self::TopDictIndex => "8",
            Self::StringIndex => "10",
            Self::GlobalSubrIndex | Self::LocalSubrIndex => "16",
            Self::CharStringsIndex => "14",
            Self::FontDictIndex => "18",
            Self::Dict(_) => "4",
            Self::Charset => "13",
            Self::FontEncoding => "12",
            Self::FdSelect => "19",
        }
    }
}

/// What departs from the note, and where the note says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// A structure runs past the program's end, or an offset locates one outside it.
    Outside(Structure),
    /// The header's major version is not 1, the only one the note defines (section 6); nothing
    /// after the header is judged against a format the note does not describe.
    MajorVersion(u8),
    /// The header's size does not cover its own four fields (section 6).
    HeaderSize(u8),
    /// An offset size outside 1 to 4 (Table 2, section 5).
    OffSize(Structure, u8),
    /// An INDEX whose first offset is not 1 (section 5).
    FirstOffset(Structure, usize),
    /// An INDEX whose offset for this object is below the one before it (section 5).
    OffsetsDecrease(Structure, usize),
    /// The Name INDEX holds no font (section 7).
    NoFont,
    /// The program holds more than one font, which ISO 32000-2 §9.9 forbids an embedded CFF.
    NotOneFont(usize),
    /// The Top DICT INDEX does not hold one DICT per name (section 8).
    TopDictsPerName {
        /// The Name INDEX's count.
        names: usize,
        /// The Top DICT INDEX's count.
        dicts: usize,
    },
    /// A reserved byte where an operator or operand begins (section 4, Appendix H).
    ReservedByte(DictKind, u8),
    /// A two-byte operator Appendix H reserves.
    ReservedOperator(DictKind, u16),
    /// An operator of another DICT's table (Tables 9, 10 and 23).
    OutOfPlace(DictKind, u16),
    /// More than 48 operands before an operator (section 4).
    TooManyOperands(DictKind),
    /// Operands that no operator follows before the DICT ends (section 4's key and value pairs).
    OperandsWithoutOperator(DictKind),
    /// A real number with the reserved nibble (Table 5).
    ReservedNibble(DictKind),
    /// A real number with no 0xf ending it before the DICT ends, or whose ending nibble does not
    /// pad it to a whole byte (section 4).
    UnendedReal(DictKind),
    /// An operator with a number of operands other than Table 6 gives its type.
    OperandCount {
        /// The DICT.
        dict: DictKind,
        /// The operator.
        operator: u16,
        /// How many it has.
        found: usize,
    },
    /// An operand of a kind its operator's type does not admit: a real where a SID, boolean or
    /// offset stands, a boolean other than 0 or 1, a SID past 64 999 (Tables 2 and 6).
    OperandKind(DictKind, u16),
    /// A SID that names neither a standard string nor one the String INDEX holds (section 10).
    UnresolvedSid(u16),
    /// An entry the font requires is absent (sections 9, 15 and 18).
    Missing(DictKind, u16),
    /// `ROS` or `SyntheticBase` stated after another operator (sections 9, 17 and 18).
    NotFirst(u16),
    /// A CID-keyed font states `Encoding` (section 18).
    EncodingInCidFont,
    /// A CID-keyed font names a predefined charset (sections 13 and 18).
    PredefinedCharsetInCidFont(i64),
    /// A `SyntheticBase` that names no font of the set, the font itself, or a font that is
    /// CID-keyed or synthetic (section 17).
    SyntheticBase(i64),
    /// A `CharStrings` INDEX with no glyph, so no glyph 0 for `.notdef` (sections 11 and 14).
    NoGlyphs,
    /// A charset, encoding or `FDSelect` of a format the note does not define.
    Format(Structure, u8),
    /// A charset naming one glyph twice, or naming glyph 0's `.notdef` or CID 0 again
    /// (section 11).
    RepeatedName(u16),
    /// A predefined charset shorter than the font (section 13).
    PredefinedCharsetShort {
        /// The charset's identifier, 0 to 2.
        id: i64,
        /// The font's glyph count.
        glyphs: usize,
    },
    /// An encoding that encodes more glyphs than the font holds after glyph 0 (section 12).
    MoreCodesThanGlyphs {
        /// The glyphs the encoding encodes.
        encoded: usize,
        /// The glyphs after glyph 0.
        glyphs: usize,
    },
    /// An encoding range past code 255 (section 12).
    CodePast255(usize),
    /// A supplement naming a glyph the main encoding table does not encode (section 12).
    SupplementUnencoded(u16),
    /// `OtherBlues` or `FamilyOtherBlues` before the operator section 15 puts it after.
    BluesOrder(u16),
    /// A CID-keyed font whose Font DICT INDEX holds no Font DICT (section 18).
    NoFontDicts,
    /// An `FDSelect` index past the Font DICT INDEX (section 19).
    FontDictIndex {
        /// The glyph.
        glyph: usize,
        /// The index it selects.
        index: u8,
    },
    /// A format 3 `FDSelect` whose first range does not begin at glyph 0 (section 19).
    FirstRangeNotGlyphZero,
    /// A format 3 `FDSelect` range that does not begin after the one before it (section 19).
    RangesNotIncreasing(u16),
    /// A format 3 `FDSelect` sentinel other than the glyph count (section 19).
    Sentinel {
        /// The sentinel.
        found: u16,
        /// The glyph count.
        glyphs: usize,
    },
}

impl Fault {
    /// Where the rule a departure breaks is stated.
    #[must_use]
    pub fn citation(&self) -> String {
        let section = match self {
            Self::Outside(structure) | Self::OffSize(structure, _) | Self::Format(structure, _) => {
                structure.section()
            }
            Self::MajorVersion(_) | Self::HeaderSize(_) => "6",
            Self::FirstOffset(..) | Self::OffsetsDecrease(..) => "5",
            Self::NoFont => "7",
            Self::NotOneFont(_) => return "ISO 32000-2 §9.9".to_owned(),
            Self::TopDictsPerName { .. } => "8",
            Self::ReservedByte(..) | Self::ReservedOperator(..) => "4 and Appendix H",
            Self::TooManyOperands(_)
            | Self::OperandsWithoutOperator(_)
            | Self::ReservedNibble(_)
            | Self::UnendedReal(_)
            | Self::OperandCount { .. }
            | Self::OperandKind(..) => "4",
            // A Font DICT's missing Private is section 18's before it is section 15's.
            Self::Missing(DictKind::Font, _)
            | Self::Missing(_, OP_FD_ARRAY | OP_FD_SELECT)
            | Self::EncodingInCidFont
            | Self::NoFontDicts => "18",
            Self::OutOfPlace(DictKind::Private, _)
            | Self::BluesOrder(_)
            | Self::Missing(_, OP_PRIVATE) => "15",
            Self::OutOfPlace(..) | Self::Missing(..) | Self::NotFirst(_) => "9",
            Self::UnresolvedSid(_) => "10",
            Self::PredefinedCharsetInCidFont(_) | Self::PredefinedCharsetShort { .. } => "13",
            Self::SyntheticBase(_) => "17",
            Self::NoGlyphs => "14",
            Self::RepeatedName(_) => "11",
            Self::MoreCodesThanGlyphs { .. }
            | Self::CodePast255(_)
            | Self::SupplementUnencoded(_) => "12",
            Self::FontDictIndex { .. }
            | Self::FirstRangeNotGlyphZero
            | Self::RangesNotIncreasing(_)
            | Self::Sentinel { .. } => "19",
        };
        format!("Technical Note #5176 section {section}")
    }
}

impl fmt::Display for Fault {
    #[expect(
        clippy::too_many_lines,
        reason = "one sentence a fault, a table that reads best as one match"
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside(s) => write!(f, "the {} is not inside the program", s.name()),
            Self::MajorVersion(v) => write!(f, "the header states major version {v}, not 1"),
            Self::HeaderSize(v) => {
                write!(
                    f,
                    "the header states a size of {v}, short of its four fields"
                )
            }
            Self::OffSize(s, v) => write!(f, "the {} states an offset size of {v}", s.name()),
            Self::FirstOffset(s, v) => write!(f, "the {}'s first offset is {v}, not 1", s.name()),
            Self::OffsetsDecrease(s, n) => {
                write!(
                    f,
                    "the {}'s offset {n} is below the one before it",
                    s.name()
                )
            }
            Self::NoFont => f.write_str("the Name INDEX holds no font"),
            Self::NotOneFont(n) => write!(f, "the program holds {n} fonts, not one"),
            Self::TopDictsPerName { names, dicts } => {
                write!(
                    f,
                    "the program holds {names} name(s) and {dicts} Top DICT(s)"
                )
            }
            Self::ReservedByte(d, b) => {
                write!(f, "the {} holds the reserved byte {b}", dict_name(*d))
            }
            Self::ReservedOperator(d, op) => {
                write!(
                    f,
                    "the {} holds the reserved operator {}",
                    dict_name(*d),
                    spelled(*op)
                )
            }
            Self::OutOfPlace(d, op) => {
                write!(
                    f,
                    "the {} holds {}, an operator of another DICT",
                    dict_name(*d),
                    spelled(*op)
                )
            }
            Self::TooManyOperands(d) => {
                write!(
                    f,
                    "the {} puts more than 48 operands before an operator",
                    dict_name(*d)
                )
            }
            Self::OperandsWithoutOperator(d) => {
                write!(
                    f,
                    "the {} ends in operands no operator follows",
                    dict_name(*d)
                )
            }
            Self::ReservedNibble(d) => {
                write!(
                    f,
                    "a real number in the {} holds the reserved nibble",
                    dict_name(*d)
                )
            }
            Self::UnendedReal(d) => {
                write!(
                    f,
                    "a real number in the {} is not ended as the format ends one",
                    dict_name(*d)
                )
            }
            Self::OperandCount {
                dict,
                operator,
                found,
            } => write!(
                f,
                "the {}'s {} has {found} operand(s)",
                dict_name(*dict),
                spelled(*operator)
            ),
            Self::OperandKind(d, op) => write!(
                f,
                "the {}'s {} has an operand of a kind its type does not admit",
                dict_name(*d),
                spelled(*op)
            ),
            Self::UnresolvedSid(sid) => write!(f, "SID {sid} names no string the program holds"),
            Self::Missing(d, op) => {
                write!(f, "the {} does not state {}", dict_name(*d), spelled(*op))
            }
            Self::NotFirst(op) => write!(
                f,
                "the Top DICT states {} after another operator",
                spelled(*op)
            ),
            Self::EncodingInCidFont => f.write_str("a CID-keyed font states Encoding"),
            Self::PredefinedCharsetInCidFont(id) => {
                write!(f, "a CID-keyed font names predefined charset {id}")
            }
            Self::SyntheticBase(base) => {
                write!(
                    f,
                    "SyntheticBase {base} names no font a synthetic font may be built on"
                )
            }
            Self::NoGlyphs => f.write_str("the CharStrings INDEX holds no glyph 0"),
            Self::Format(s, v) => write!(f, "the {} states format {v}", s.name()),
            Self::RepeatedName(name) => write!(f, "the charset names glyph {name} more than once"),
            Self::PredefinedCharsetShort { id, glyphs } => {
                write!(
                    f,
                    "predefined charset {id} is shorter than the font's {glyphs} glyphs"
                )
            }
            Self::MoreCodesThanGlyphs { encoded, glyphs } => write!(
                f,
                "the encoding encodes {encoded} glyphs where {glyphs} follow glyph 0"
            ),
            Self::CodePast255(last) => write!(f, "an encoding range reaches code {last}"),
            Self::SupplementUnencoded(sid) => {
                write!(
                    f,
                    "a supplement encodes SID {sid}, which the main table does not encode"
                )
            }
            Self::BluesOrder(op) => write!(f, "the Private DICT states {} too early", spelled(*op)),
            Self::NoFontDicts => f.write_str("the Font DICT INDEX holds no Font DICT"),
            Self::FontDictIndex { glyph, index } => {
                write!(
                    f,
                    "FDSelect gives glyph {glyph} Font DICT {index}, past the INDEX"
                )
            }
            Self::FirstRangeNotGlyphZero => f.write_str("FDSelect's first range is not at glyph 0"),
            Self::RangesNotIncreasing(first) => {
                write!(
                    f,
                    "FDSelect's range at glyph {first} does not follow the one before"
                )
            }
            Self::Sentinel { found, glyphs } => {
                write!(
                    f,
                    "FDSelect's sentinel is {found}, not the glyph count {glyphs}"
                )
            }
        }
    }
}

const fn dict_name(dict: DictKind) -> &'static str {
    Structure::Dict(dict).name()
}

/// What Table 6 says an operator's operands are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operands {
    /// One SID.
    Sid,
    /// One integer, 0 or 1.
    Boolean,
    /// One number.
    Number,
    /// One integer, a byte offset from the program's start (the `(0)` of section 3).
    Offset,
    /// One integer, a byte offset from the Private DICT's start (`Subrs`, section 15).
    OffsetFromPrivate,
    /// One or more numbers, an array or a delta.
    Some,
    /// `ROS`: SID, SID, number.
    Ros,
    /// `Private`: a size and an offset.
    Private,
}

const ESC: u16 = super::ESCAPE;
const OP_BLUE_VALUES: u16 = 6;
const OP_OTHER_BLUES: u16 = 7;
const OP_FAMILY_BLUES: u16 = 8;
const OP_FAMILY_OTHER_BLUES: u16 = 9;
const OP_CHARSET: u16 = super::OP_CHARSET;
const OP_ENCODING: u16 = super::OP_ENCODING;
const OP_CHARSTRINGS: u16 = super::OP_CHARSTRINGS;
const OP_PRIVATE: u16 = super::OP_PRIVATE;
const OP_SUBRS: u16 = super::OP_SUBRS;
const OP_SYNTHETIC_BASE: u16 = ESC | 0x14;
const OP_ROS: u16 = ESC | 0x1e;
const OP_FD_ARRAY: u16 = super::OP_FD_ARRAY;
const OP_FD_SELECT: u16 = super::OP_FD_SELECT;
const OP_CHARSTRING_TYPE: u16 = ESC | 0x06;

/// Tables 9 and 10: the operators of a Top DICT, which a Font DICT shares (section 18 has each
/// Font DICT state `Private`, and Table 10 gives `FontName` to it).
const fn top_operands(op: u16) -> Option<Operands> {
    Some(match op {
        0..=4 | 0x0c00 | 0x0c15 | 0x0c16 | 0x0c26 => Operands::Sid,
        0x0c01 => Operands::Boolean,
        0x0c02..=0x0c06 | 13 | 0x0c08 | 0x0c14 | 0x0c1f..=0x0c23 => Operands::Number,
        0x0c07 | 5 | 14 | 0x0c17 => Operands::Some,
        15..=17 | 0x0c24 | 0x0c25 => Operands::Offset,
        18 => Operands::Private,
        0x0c1e => Operands::Ros,
        _ => return None,
    })
}

/// Table 23: the operators of a Private DICT.
const fn private_operands(op: u16) -> Option<Operands> {
    Some(match op {
        6..=9 | 0x0c0c | 0x0c0d => Operands::Some,
        0x0c09..=0x0c0b | 10 | 11 | 0x0c11..=0x0c13 | 20 | 21 => Operands::Number,
        0x0c0e => Operands::Boolean,
        19 => Operands::OffsetFromPrivate,
        _ => return None,
    })
}

/// How an operator is spelled in a message: its name where either table gives one, its bytes
/// otherwise.
fn spelled(op: u16) -> String {
    let name = match op {
        0 => "version",
        1 => "Notice",
        2 => "FullName",
        3 => "FamilyName",
        4 => "Weight",
        5 => "FontBBox",
        6 => "BlueValues",
        7 => "OtherBlues",
        8 => "FamilyBlues",
        9 => "FamilyOtherBlues",
        10 => "StdHW",
        11 => "StdVW",
        13 => "UniqueID",
        14 => "XUID",
        15 => "charset",
        16 => "Encoding",
        17 => "CharStrings",
        18 => "Private",
        19 => "Subrs",
        20 => "defaultWidthX",
        21 => "nominalWidthX",
        0x0c00 => "Copyright",
        0x0c01 => "isFixedPitch",
        0x0c02 => "ItalicAngle",
        0x0c03 => "UnderlinePosition",
        0x0c04 => "UnderlineThickness",
        0x0c05 => "PaintType",
        0x0c06 => "CharstringType",
        0x0c07 => "FontMatrix",
        0x0c08 => "StrokeWidth",
        0x0c09 => "BlueScale",
        0x0c0a => "BlueShift",
        0x0c0b => "BlueFuzz",
        0x0c0c => "StemSnapH",
        0x0c0d => "StemSnapV",
        0x0c0e => "ForceBold",
        0x0c11 => "LanguageGroup",
        0x0c12 => "ExpansionFactor",
        0x0c13 => "initialRandomSeed",
        0x0c14 => "SyntheticBase",
        0x0c15 => "PostScript",
        0x0c16 => "BaseFontName",
        0x0c17 => "BaseFontBlend",
        0x0c1e => "ROS",
        0x0c1f => "CIDFontVersion",
        0x0c20 => "CIDFontRevision",
        0x0c21 => "CIDFontType",
        0x0c22 => "CIDCount",
        0x0c23 => "UIDBase",
        0x0c24 => "FDArray",
        0x0c25 => "FDSelect",
        0x0c26 => "FontName",
        _ if op >= ESC => return format!("12 {}", op & 0xff),
        _ => return op.to_string(),
    };
    name.to_owned()
}

/// A DICT operand as section 4 encodes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operand {
    Integer(i64),
    Real,
}

/// One operator of a DICT, with its operands and where its first byte is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    operator: u16,
    operands: Vec<Operand>,
    at: usize,
}

/// A DICT read whole: its entries, and where it is.
struct Dict {
    kind: DictKind,
    entries: Vec<Entry>,
}

impl Dict {
    fn find(&self, operator: u16) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.operator == operator)
    }

    fn position(&self, operator: u16) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.operator == operator)
    }

    /// The one integer operand of `operator`, where it states one.
    fn integer(&self, operator: u16) -> Option<i64> {
        match self.find(operator)?.operands.as_slice() {
            [Operand::Integer(value)] => Some(*value),
            _ => None,
        }
    }

    /// The byte range of the Private DICT a `Private` entry locates, where both are integers.
    fn private(&self) -> Option<Range<usize>> {
        match self.find(OP_PRIVATE)?.operands.as_slice() {
            [Operand::Integer(size), Operand::Integer(offset)] => {
                // not a repair: a negative size or offset locates no Private DICT; `operands_typed`
                // reports it.
                let size = usize::try_from(*size).ok()?;
                let offset = usize::try_from(*offset).ok()?;
                Some(offset..offset.checked_add(size)?)
            }
            _ => None,
        }
    }
}

/// An INDEX's objects as byte ranges of the program, and where it ends.
struct Index {
    items: Vec<Range<usize>>,
    end: usize,
}

/// The INDEXes the program's DICTs locate, each read once however many DICTs name its offset, so
/// that a departure in one is named once and its objects are held once.
#[derive(Default)]
struct IndexesRead(HashMap<(Structure, usize), Option<Rc<Index>>>);

impl IndexesRead {
    fn at(
        &mut self,
        data: &[u8],
        at: usize,
        structure: Structure,
        judged: &mut Judged,
    ) -> Option<Rc<Index>> {
        self.0
            .entry((structure, at))
            .or_insert_with(|| index(data, at, structure, judged).map(Rc::new))
            .clone()
    }
}

/// What one reading of the program has read already.
#[derive(Default)]
struct Read {
    indexes: IndexesRead,
    /// Where each Private DICT judged begins and ends.
    privates: HashSet<(usize, usize)>,
}

/// What the whole program offers each font's checks.
struct Program<'d> {
    data: &'d [u8],
    /// How many strings the String INDEX holds, where it was read.
    strings: Option<usize>,
}

impl Program<'_> {
    fn sid_resolves(&self, sid: i64) -> bool {
        match self.strings {
            Some(strings) => {
                usize::try_from(sid).is_ok_and(|sid| sid < STANDARD_STRINGS.saturating_add(strings))
            }
            // An unread String INDEX was reported where it failed; a SID is not judged on it.
            None => true,
        }
    }

    fn reads(&self, offset: i64) -> Option<usize> {
        usize::try_from(offset)
            // not a repair: a SID past `usize` names no string the program holds, so it does not
            // resolve.
            .ok()
            .filter(|at| *at < self.data.len())
    }
}

/// Judges a bare CFF program against Technical Note #5176's structure and ISO 32000-2 §9.9's one
/// font. See the module comment for what is and is not judged.
#[must_use]
pub fn judge(data: &[u8]) -> Judged {
    judge_within(data, BUDGET)
}

/// [`judge`] under another budget, so a test can reach it.
#[must_use]
pub fn judge_within(data: &[u8], budget: u64) -> Judged {
    let mut judged = Judged::within(budget);
    let Some(after_header) = header(data, &mut judged) else {
        return judged;
    };
    let Some(names) = index(data, after_header, Structure::NameIndex, &mut judged) else {
        return judged;
    };
    match names.items.len() {
        0 => judged.record(after_header, Fault::NoFont),
        1 => {}
        n => judged.record(after_header, Fault::NotOneFont(n)),
    }
    let Some(tops) = index(data, names.end, Structure::TopDictIndex, &mut judged) else {
        return judged;
    };
    if tops.items.len() != names.items.len() {
        judged.record(
            names.end,
            Fault::TopDictsPerName {
                names: names.items.len(),
                dicts: tops.items.len(),
            },
        );
    }
    let strings = index(data, tops.end, Structure::StringIndex, &mut judged);
    if let Some(strings) = &strings {
        index(data, strings.end, Structure::GlobalSubrIndex, &mut judged);
    }
    let program = Program {
        data,
        strings: strings.map(|index| index.items.len()),
    };
    let dicts: Vec<Dict> = tops
        .items
        .iter()
        .map(|range| dict(data, range.clone(), DictKind::Top, &mut judged))
        .collect();
    let mut read = Read::default();
    for (at, (top, range)) in dicts.iter().zip(&tops.items).enumerate() {
        if judged.past_budget {
            break;
        }
        font(
            &program,
            top,
            range.start,
            (at, &dicts),
            &mut read,
            &mut judged,
        );
    }
    judged
}

/// What the charstrings of one font need from the layout, read as [`judge`] reads it.
///
/// [`charstrings`] interprets every glyph, and a glyph's charstring calls into the Global Subr
/// INDEX and into the Local Subr INDEX of the Private DICT that governs it — the font's own, or in
/// a CID-keyed font the one its Font DICT locates, which `FDSelect` names per glyph (Technical
/// Note #5176 sections 16 and 19). A `seac`-form `endchar` names its components by
/// `StandardEncoding` code, so the charset's names are kept as well.
pub(super) struct Located {
    /// The `CharStrings` INDEX, whose objects are each glyph's charstring, shared by every font
    /// whose Top DICT locates it.
    charstrings: Rc<Index>,
    /// Each Font DICT's Local Subr INDEX, one entry for a font not CID-keyed; `None` where its
    /// Private DICT locates none; shared by every Private DICT that locates it.
    local_subrs: Vec<Option<Rc<Index>>>,
    /// The Font DICT each glyph's charstring is read under, in a CID-keyed font.
    pub(super) font_dict_of: Option<Vec<u8>>,
    /// Each name's glyph, where the charset is one this module resolves.
    pub(super) names: Option<HashMap<u16, usize>>,
    /// The Top DICT's `CharstringType` (Table 9: 2 where absent).
    pub(super) charstring_type: i64,
}

impl Located {
    /// Each glyph's charstring, as a byte range of the program.
    pub(super) fn charstrings(&self) -> &[Range<usize>] {
        &self.charstrings.items
    }

    /// The local subroutines glyph `glyph` calls, as byte ranges of the program; `None` where its
    /// Font DICT is past the INDEX, or its Private DICT locates none.
    pub(super) fn local_subrs(&self, glyph: usize) -> Option<&[Range<usize>]> {
        let font_dict = match &self.font_dict_of {
            Some(of) => usize::from(*of.get(glyph)?),
            None => 0,
        };
        let index = self.local_subrs.get(font_dict)?.as_ref()?;
        Some(&index.items)
    }

    /// A font not CID-keyed, of `charstrings`, with no subroutine and no charset.
    #[cfg(test)]
    pub(super) fn of_charstrings(charstrings: Vec<Range<usize>>) -> Self {
        Self {
            charstrings: Rc::new(Index {
                items: charstrings,
                end: 0,
            }),
            local_subrs: vec![None],
            font_dict_of: None,
            names: None,
            charstring_type: 2,
        }
    }
}

/// Where a program's charstrings and their subroutines are.
pub(super) enum Fonts {
    /// The Global Subr INDEX, as object ranges, and each Top DICT's [`Located`].
    Located(Vec<Range<usize>>, Vec<Option<Located>>),
    /// The INDEXes before the fonts cannot be read.
    Unread,
    /// Finding them reached [`BUDGET`].
    PastBudget,
}

/// The Global Subr INDEX and each font's [`Located`], where the layout lets every one be found.
///
/// A font whose `CharStrings` INDEX, or
/// whose `FDSelect` or Font DICT INDEX in a CID-keyed font, cannot be read is left out: what was
/// not found is [`judge`]'s departure, and a glyph's subroutines are not guessed at. A synthetic
/// font has no charstrings of its own (section 17).
pub(super) fn locate(data: &[u8]) -> Fonts {
    // The layout's own departures are `judge`'s to report; these readers only find structures.
    let mut ignored = Judged::default();
    match located_fonts(data, &mut ignored) {
        _ if ignored.past_budget => Fonts::PastBudget,
        Some(fonts) => fonts,
        None => Fonts::Unread,
    }
}

/// [`locate`]'s reading, `None` where an INDEX before the fonts cannot be read.
fn located_fonts(data: &[u8], ignored: &mut Judged) -> Option<Fonts> {
    let after_header = header(data, ignored)?;
    let names = index(data, after_header, Structure::NameIndex, ignored)?;
    let tops = index(data, names.end, Structure::TopDictIndex, ignored)?;
    let strings = index(data, tops.end, Structure::StringIndex, ignored)?;
    let global = index(data, strings.end, Structure::GlobalSubrIndex, ignored)?;
    let program = Program {
        data,
        strings: Some(strings.items.len()),
    };
    let mut read = IndexesRead::default();
    let mut fonts = Vec::with_capacity(tops.items.len());
    for range in &tops.items {
        if ignored.past_budget {
            break;
        }
        let top = dict(data, range.clone(), DictKind::Top, ignored);
        fonts.push(located(&program, &top, &mut read, ignored));
    }
    Some(Fonts::Located(global.items, fonts))
}

/// One font's [`Located`], or `None` where its charstrings or the subroutines they are read under
/// cannot all be found.
fn located(
    program: &Program<'_>,
    top: &Dict,
    read: &mut IndexesRead,
    ignored: &mut Judged,
) -> Option<Located> {
    let data = program.data;
    if top.find(OP_SYNTHETIC_BASE).is_some() {
        return None;
    }
    let charstrings = top
        .integer(OP_CHARSTRINGS)
        .and_then(|at| program.reads(at))
        .and_then(|at| read.at(data, at, Structure::CharStringsIndex, ignored))?;
    let glyphs = charstrings.items.len();
    // Each glyph of each font is run, whoever else runs the same charstring.
    ignored.spend(glyphs.saturating_add(1))?;
    let local = |range: Range<usize>, read: &mut IndexesRead, ignored: &mut Judged| {
        let private = dict(data, range.clone(), DictKind::Private, ignored);
        let at = private
            .integer(OP_SUBRS)
            // not a repair: a negative Subrs offset locates nothing, and `judge` reports it.
            .and_then(|offset| usize::try_from(offset).ok())
            .and_then(|offset| range.start.checked_add(offset))
            .filter(|at| *at < data.len())?;
        read.at(data, at, Structure::LocalSubrIndex, ignored)
    };
    let cid_keyed = top.find(OP_ROS).is_some();
    let (local_subrs, font_dict_of) = if cid_keyed {
        let fd_array = top.integer(OP_FD_ARRAY).and_then(|at| program.reads(at))?;
        let font_dicts = read.at(data, fd_array, Structure::FontDictIndex, ignored)?;
        let mut local_subrs = Vec::with_capacity(font_dicts.items.len());
        for range in &font_dicts.items {
            let font_dict = dict(data, range.clone(), DictKind::Font, ignored);
            let private = font_dict
                .private()
                .filter(|range| range.end <= data.len())?;
            local_subrs.push(local(private, read, ignored));
        }
        let fd_select = top.integer(OP_FD_SELECT).and_then(|at| program.reads(at))?;
        let font_dict_of = font_dict_per_glyph(data, fd_select, glyphs, ignored)?;
        (local_subrs, Some(font_dict_of))
    } else {
        // not a repair: a font whose Private DICT cannot be found has no Local Subr INDEX to call,
        // so a `callsubr` in it is the departure the interpreter names.
        let private = top.private().filter(|range| range.end <= data.len());
        (
            vec![private.and_then(|range| local(range, read, ignored))],
            None,
        )
    };
    let names = (!cid_keyed)
        .then(|| charset(program, top, false, glyphs, ignored))
        .flatten();
    Some(Located {
        charstrings,
        local_subrs,
        font_dict_of,
        names,
        // not a repair: Table 9's default where the Top DICT is silent.
        charstring_type: top.integer(OP_CHARSTRING_TYPE).unwrap_or(2),
    })
}

/// Section 19: the Font DICT `FDSelect` names for each glyph, or `None` where it cannot be read
/// whole; an index past the Font DICT INDEX is left for the interpreter to find no Private DICT
/// under.
fn font_dict_per_glyph(
    data: &[u8],
    at: usize,
    glyphs: usize,
    judged: &mut Judged,
) -> Option<Vec<u8>> {
    judged.spend(glyphs)?;
    match *data.get(at)? {
        0 => Some(
            data.get(at.checked_add(1)?..at.checked_add(1)?.checked_add(glyphs)?)?
                .to_vec(),
        ),
        3 => {
            let ranges = usize::from(card16(data, at.checked_add(1)?)?);
            let mut of = vec![None; glyphs];
            let mut cursor = at.checked_add(3)?;
            for _ in 0..ranges {
                let first = usize::from(card16(data, cursor)?);
                let font_dict = *data.get(cursor.checked_add(2)?)?;
                let next = usize::from(card16(data, cursor.checked_add(3)?)?);
                // Ranges that do not increase may each span every glyph.
                judged.spend(next.min(glyphs).saturating_sub(first).saturating_add(1))?;
                for slot in of.get_mut(first..next.min(glyphs)).into_iter().flatten() {
                    *slot = Some(font_dict);
                }
                cursor = cursor.checked_add(3)?;
            }
            of.into_iter().collect()
        }
        _ => None,
    }
}

/// Section 6. Returns where the Name INDEX begins, or `None` where nothing after the header is
/// judged.
fn header(data: &[u8], judged: &mut Judged) -> Option<usize> {
    let [major, _minor, size, off_size, ..] = *data else {
        judged.record(0, Fault::Outside(Structure::Header));
        return None;
    };
    if major != 1 {
        judged.record(0, Fault::MajorVersion(major));
        return None;
    }
    if !(1..=4).contains(&off_size) {
        judged.record(3, Fault::OffSize(Structure::Header, off_size));
    }
    if size < 4 {
        judged.record(2, Fault::HeaderSize(size));
        return None;
    }
    let size = usize::from(size);
    if size > data.len() {
        judged.record(2, Fault::Outside(Structure::Header));
        return None;
    }
    Some(size)
}

/// Section 5: reads the INDEX at `at`, recording what departs, or `None` where its objects cannot
/// be located.
fn index(data: &[u8], at: usize, structure: Structure, judged: &mut Judged) -> Option<Index> {
    let outside = |judged: &mut Judged| {
        judged.record(at, Fault::Outside(structure));
        None
    };
    let Some(count) = data
        .get(at..at.saturating_add(2))
        // not a repair: a count the program's end cuts is the INDEX outside it, recorded below.
        .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
        .map(|bytes| usize::from(u16::from_be_bytes(bytes)))
    else {
        return outside(judged);
    };
    if count == 0 {
        return Some(Index {
            items: Vec::new(),
            end: at.saturating_add(2),
        });
    }
    let Some(&off_size) = data.get(at.saturating_add(2)) else {
        return outside(judged);
    };
    if !(1..=4).contains(&off_size) {
        judged.record(at.saturating_add(2), Fault::OffSize(structure, off_size));
        return None;
    }
    let off_size = usize::from(off_size);
    let offsets = at.saturating_add(3);
    let Some(base) = count
        .checked_add(1)
        .and_then(|n| n.checked_mul(off_size))
        .and_then(|bytes| offsets.checked_add(bytes))
        .and_then(|end| end.checked_sub(1))
    else {
        return outside(judged);
    };
    judged.spend(count.saturating_mul(HELD))?;
    #[cfg(test)]
    crate::cost::add("CFF INDEX objects read", count);
    let mut stated = Vec::new();
    for n in 0..=count {
        let Some(offset) = index_offset(data, offsets, off_size, n) else {
            return outside(judged);
        };
        stated.push(offset);
    }
    if let Some(&first) = stated.first()
        && first != 1
    {
        judged.record(offsets, Fault::FirstOffset(structure, first));
    }
    let mut items = Vec::new();
    let mut decreased = false;
    for (n, pair) in stated.windows(2).enumerate() {
        let [start, end] = *pair else { continue };
        if end < start {
            if !decreased {
                judged.record(at, Fault::OffsetsDecrease(structure, n.saturating_add(1)));
            }
            decreased = true;
        }
        items.push(base.saturating_add(start)..base.saturating_add(end));
    }
    if decreased {
        return None;
    }
    let end = items.last().map_or(base, |last| last.end);
    if end > data.len() {
        return outside(judged);
    }
    Some(Index { items, end })
}

/// Section 4: reads the DICT at `range`, recording every byte, operator and operand that departs.
fn dict(data: &[u8], range: Range<usize>, kind: DictKind, judged: &mut Judged) -> Dict {
    let mut entries = Vec::new();
    let mut operands = Vec::new();
    let mut overfull = false;
    let Some(bytes) = data.get(range.clone()) else {
        judged.record(range.start, Fault::Outside(Structure::Dict(kind)));
        return Dict { kind, entries };
    };
    if judged.spend(bytes.len().saturating_add(1)).is_none() {
        return Dict { kind, entries };
    }
    let table = match kind {
        DictKind::Top | DictKind::Font => top_operands,
        DictKind::Private => private_operands,
    };
    let other = match kind {
        DictKind::Top | DictKind::Font => private_operands,
        DictKind::Private => top_operands,
    };
    let mut at = 0usize;
    while let Some(&b0) = bytes.get(at) {
        let here = range.start.saturating_add(at);
        let next = at.saturating_add(1);
        let (operand, width) = match b0 {
            0..=21 => {
                let (operator, width) = if b0 == 12 {
                    let Some(&b1) = bytes.get(next) else {
                        judged.record(here, Fault::Outside(Structure::Dict(kind)));
                        break;
                    };
                    (ESC | u16::from(b1), 2)
                } else {
                    (u16::from(b0), 1)
                };
                if table(operator).is_none() {
                    let fault = if other(operator).is_some() {
                        Fault::OutOfPlace(kind, operator)
                    } else {
                        Fault::ReservedOperator(kind, operator)
                    };
                    judged.record(here, fault);
                }
                entries.push(Entry {
                    operator,
                    operands: std::mem::take(&mut operands),
                    at: here,
                });
                overfull = false;
                at = at.saturating_add(width);
                continue;
            }
            28..=30 | 32..=254 => match operand(bytes, at, range.start, kind, judged) {
                Ok(read) => read,
                Err(at_fault) => {
                    judged.record(here, at_fault);
                    break;
                }
            },
            _ => {
                // 22 to 27, 31 and 255: neither operator nor operand.
                judged.record(here, Fault::ReservedByte(kind, b0));
                at = next;
                continue;
            }
        };
        if operands.len() == MOST_OPERANDS {
            if !overfull {
                judged.record(here, Fault::TooManyOperands(kind));
            }
            overfull = true;
        }
        operands.push(operand);
        at = at.saturating_add(width);
    }
    if !operands.is_empty() {
        judged.record(range.end, Fault::OperandsWithoutOperator(kind));
    }
    Dict { kind, entries }
}

/// The operand whose first byte is at `at` (Table 3 and section 4's real number), and its width;
/// `Err` with the fault where the DICT ends inside it. `base` is where the DICT begins in the
/// program. A reserved nibble is recorded and the
/// operand read on.
fn operand(
    bytes: &[u8],
    at: usize,
    base: usize,
    kind: DictKind,
    judged: &mut Judged,
) -> Result<(Operand, usize), Fault> {
    let cut = || Fault::Outside(Structure::Dict(kind));
    let next = at.saturating_add(1);
    let b0 = bytes.get(at).copied().ok_or_else(cut)?;
    Ok(match b0 {
        28 => {
            let b = bytes
                .get(next..at.saturating_add(3))
                // not a repair: an operand the DICT's end cuts is returned as that departure.
                .and_then(|b| <[u8; 2]>::try_from(b).ok())
                .ok_or_else(cut)?;
            (Operand::Integer(i64::from(i16::from_be_bytes(b))), 3)
        }
        29 => {
            let b = bytes
                .get(next..at.saturating_add(5))
                // not a repair: as above, a cut operand is the departure returned.
                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                .ok_or_else(cut)?;
            (Operand::Integer(i64::from(i32::from_be_bytes(b))), 5)
        }
        30 => {
            let (width, reserved) =
                // not a repair: past the DICT's end a real has no nibbles, which `real` answers as
                // unended.
                real(bytes.get(next..).unwrap_or_default()).ok_or(Fault::UnendedReal(kind))?;
            if reserved {
                judged.record(base.saturating_add(at), Fault::ReservedNibble(kind));
            }
            (Operand::Real, width.saturating_add(1))
        }
        _ => {
            let b1 = bytes.get(next).copied();
            // not a repair: the 0 is never read: an operand missing its second byte is returned as
            // cut below.
            let (value, width) = small_operand(b0, b1.unwrap_or(0));
            if width == 2 && b1.is_none() {
                return Err(cut());
            }
            (Operand::Integer(value), width)
        }
    })
}

/// Section 4's real number after its leading 30: the bytes it takes and whether a reserved nibble
/// is among them, or `None` where no 0xf ends it, or the 0xf in a byte's high half is not followed
/// by a second one padding the byte.
fn real(nibbles: &[u8]) -> Option<(usize, bool)> {
    let mut reserved = false;
    for (at, &byte) in nibbles.iter().enumerate() {
        let (high, low) = (byte >> 4, byte & 0x0f);
        if high == 0x0f {
            return (low == 0x0f).then_some((at.saturating_add(1), reserved));
        }
        reserved |= high == 0x0d;
        if low == 0x0f {
            return Some((at.saturating_add(1), reserved));
        }
        reserved |= low == 0x0d;
    }
    None
}

/// Every entry of `dict` held to Table 6's count and kind for its operator's type.
fn operands_typed(program: &Program<'_>, dict: &Dict, private_at: usize, judged: &mut Judged) {
    let table = match dict.kind {
        DictKind::Top | DictKind::Font => top_operands,
        DictKind::Private => private_operands,
    };
    for entry in &dict.entries {
        let Some(wanted) = table(entry.operator) else {
            continue;
        };
        let found = entry.operands.len();
        let count_ok = match wanted {
            Operands::Some => found >= 1,
            Operands::Ros => found == 3,
            Operands::Private => found == 2,
            _ => found == 1,
        };
        if !count_ok {
            judged.record(
                entry.at,
                Fault::OperandCount {
                    dict: dict.kind,
                    operator: entry.operator,
                    found,
                },
            );
            continue;
        }
        let kind_fault = Fault::OperandKind(dict.kind, entry.operator);
        let integer = |n: usize| match entry.operands.get(n) {
            Some(Operand::Integer(value)) => Some(*value),
            _ => None,
        };
        match wanted {
            Operands::Sid => sid(program, integer(0), entry, dict.kind, judged),
            Operands::Ros => {
                sid(program, integer(0), entry, dict.kind, judged);
                sid(program, integer(1), entry, dict.kind, judged);
            }
            Operands::Boolean => {
                if !matches!(integer(0), Some(0 | 1)) {
                    judged.record(entry.at, kind_fault);
                }
            }
            Operands::Offset => match integer(0) {
                None => judged.record(entry.at, kind_fault),
                // The charset's and the encoding's predefined identifiers are not offsets.
                Some(0..=2) if matches!(entry.operator, OP_CHARSET | OP_ENCODING) => {}
                Some(offset) if program.reads(offset).is_none() => {
                    judged.record(entry.at, Fault::Outside(offset_structure(entry.operator)));
                }
                Some(_) => {}
            },
            Operands::OffsetFromPrivate => match integer(0) {
                None => judged.record(entry.at, kind_fault),
                Some(offset) => {
                    // not a repair: a Private DICT past `i64` locates no Local Subr INDEX in the
                    // program, recorded as outside.
                    let start = i64::try_from(private_at).unwrap_or(i64::MAX);
                    if program.reads(start.saturating_add(offset)).is_none() {
                        judged.record(entry.at, Fault::Outside(Structure::LocalSubrIndex));
                    }
                }
            },
            Operands::Private => match (integer(0), integer(1)) {
                (Some(size), Some(offset)) if size >= 0 && offset >= 0 => {
                    let end = offset.saturating_add(size);
                    if !usize::try_from(end).is_ok_and(|end| end <= program.data.len()) {
                        judged.record(entry.at, Fault::Outside(Structure::Dict(DictKind::Private)));
                    }
                }
                _ => judged.record(entry.at, kind_fault),
            },
            Operands::Number | Operands::Some => {}
        }
    }
}

const fn offset_structure(operator: u16) -> Structure {
    match operator {
        OP_CHARSET => Structure::Charset,
        OP_ENCODING => Structure::FontEncoding,
        OP_FD_ARRAY => Structure::FontDictIndex,
        OP_FD_SELECT => Structure::FdSelect,
        _ => Structure::CharStringsIndex,
    }
}

fn sid(
    program: &Program<'_>,
    value: Option<i64>,
    entry: &Entry,
    kind: DictKind,
    judged: &mut Judged,
) {
    match value {
        Some(value) if (0..=HIGHEST_SID).contains(&value) => {
            if !program.sid_resolves(value) {
                judged.record(
                    entry.at,
                    // not a repair: the SID is inside 0 to 64 999 on this arm, so the fallback is
                    // never taken.
                    Fault::UnresolvedSid(u16::try_from(value).unwrap_or(u16::MAX)),
                );
            }
        }
        _ => judged.record(entry.at, Fault::OperandKind(kind, entry.operator)),
    }
}

/// One font of the set: its Top DICT's entries, then every structure they locate.
fn font(
    program: &Program<'_>,
    top: &Dict,
    top_at: usize,
    (this, set): (usize, &[Dict]),
    read: &mut Read,
    judged: &mut Judged,
) {
    let data = program.data;
    operands_typed(program, top, 0, judged);
    let cid_keyed = top.find(OP_ROS).is_some();
    for first in [OP_ROS, OP_SYNTHETIC_BASE] {
        if let Some(position) = top.position(first)
            && position != 0
        {
            judged.record(
                top.entries.get(position).map_or(top_at, |e| e.at),
                Fault::NotFirst(first),
            );
        }
    }
    if let Some(entry) = top.find(OP_SYNTHETIC_BASE) {
        // Section 17: a synthetic font is built from another font of the set, and only from one
        // that is neither CID-keyed nor itself synthetic. Its own entries are that font's.
        if let [Operand::Integer(base)] = entry.operands.as_slice() {
            let usable = usize::try_from(*base)
                // not a repair: a negative base names no font, which is the departure recorded
                // below.
                .ok()
                .filter(|base| *base != this)
                .and_then(|base| set.get(base))
                .is_some_and(|base| {
                    base.find(OP_ROS).is_none() && base.find(OP_SYNTHETIC_BASE).is_none()
                });
            if !usable {
                judged.record(entry.at, Fault::SyntheticBase(*base));
            }
        }
        return;
    }
    if top.find(OP_CHARSTRINGS).is_none() {
        judged.record(top_at, Fault::Missing(DictKind::Top, OP_CHARSTRINGS));
    }
    if cid_keyed {
        if let Some(entry) = top.find(OP_ENCODING) {
            judged.record(entry.at, Fault::EncodingInCidFont);
        }
        // not a repair: Table 9: an absent charset is 0, the ISOAdobe charset.
        let charset = top.integer(OP_CHARSET).unwrap_or(0);
        if (0..=2).contains(&charset) {
            judged.record(top_at, Fault::PredefinedCharsetInCidFont(charset));
        }
        for required in [OP_FD_ARRAY, OP_FD_SELECT] {
            if top.find(required).is_none() {
                judged.record(top_at, Fault::Missing(DictKind::Top, required));
            }
        }
    } else if top.find(OP_PRIVATE).is_none() {
        judged.record(top_at, Fault::Missing(DictKind::Top, OP_PRIVATE));
    }
    let glyphs = top
        .integer(OP_CHARSTRINGS)
        .and_then(|at| program.reads(at))
        .and_then(|at| {
            let index = read
                .indexes
                .at(data, at, Structure::CharStringsIndex, judged)?;
            if index.items.is_empty() {
                judged.record(at, Fault::NoGlyphs);
                return None;
            }
            Some(index.items.len())
        });
    let charset_names = glyphs.and_then(|glyphs| charset(program, top, cid_keyed, glyphs, judged));
    if !cid_keyed && let Some(glyphs) = glyphs {
        encoding(program, top, glyphs, charset_names.as_ref(), judged);
    }
    if !cid_keyed {
        if let Some(range) = top.private() {
            private(program, range, read, judged);
        }
        return;
    }
    font_dicts(program, top, glyphs, read, judged);
}

/// Section 18: a CID-keyed font's Font DICT INDEX, each Font DICT with the Private DICT it
/// locates, and the `FDSelect` that names one for each of `glyphs`.
fn font_dicts(
    program: &Program<'_>,
    top: &Dict,
    glyphs: Option<usize>,
    read: &mut Read,
    judged: &mut Judged,
) {
    let data = program.data;
    let Some(fd_array_at) = top.integer(OP_FD_ARRAY).and_then(|at| program.reads(at)) else {
        return;
    };
    let Some(fonts) = read
        .indexes
        .at(data, fd_array_at, Structure::FontDictIndex, judged)
    else {
        return;
    };
    if fonts.items.is_empty() {
        judged.record(fd_array_at, Fault::NoFontDicts);
    }
    for range in &fonts.items {
        if judged.past_budget {
            return;
        }
        let font_dict = dict(data, range.clone(), DictKind::Font, judged);
        operands_typed(program, &font_dict, 0, judged);
        match font_dict.private() {
            Some(range) => private(program, range, read, judged),
            None if font_dict.find(OP_PRIVATE).is_none() => {
                judged.record(range.start, Fault::Missing(DictKind::Font, OP_PRIVATE));
            }
            None => {}
        }
    }
    if let (Some(glyphs), Some(at)) = (
        glyphs,
        top.integer(OP_FD_SELECT).and_then(|at| program.reads(at)),
    ) {
        fd_select(data, at, glyphs, fonts.items.len(), judged);
    }
}

/// Section 15: a Private DICT, read once however many fonts share it, and its Local Subr INDEX.
fn private(program: &Program<'_>, range: Range<usize>, read: &mut Read, judged: &mut Judged) {
    if range.end > program.data.len() || !read.privates.insert((range.start, range.end)) {
        return;
    }
    let dict = dict(program.data, range.clone(), DictKind::Private, judged);
    operands_typed(program, &dict, range.start, judged);
    for (later, earlier) in [
        (OP_OTHER_BLUES, OP_BLUE_VALUES),
        (OP_FAMILY_OTHER_BLUES, OP_FAMILY_BLUES),
    ] {
        if let (Some(later_at), Some(earlier_at)) = (dict.position(later), dict.position(earlier))
            && later_at < earlier_at
        {
            judged.record(
                dict.entries.get(later_at).map_or(range.start, |e| e.at),
                Fault::BluesOrder(later),
            );
        }
    }
    if let Some(subrs) = dict
        .integer(OP_SUBRS)
        // not a repair: a negative Subrs offset locates nothing; `operands_typed` reports it.
        .and_then(|offset| usize::try_from(offset).ok())
        .and_then(|offset| range.start.checked_add(offset))
        .filter(|at| *at < program.data.len())
    {
        read.indexes
            .at(program.data, subrs, Structure::LocalSubrIndex, judged);
    }
}

/// The glyph count each predefined charset of Appendix C covers, `.notdef` included: `ISOAdobe`'s
/// 228 names, Expert's 165 and Expert Subset's 86, each after glyph 0.
const PREDEFINED_CHARSET_GLYPHS: [usize; 3] = [229, 166, 87];

/// Section 13: the charset, returning each name's glyph where the charset is one the program
/// spells out, or `ISOAdobe`'s, whose glyph for SID `n` is glyph `n`.
fn charset(
    program: &Program<'_>,
    top: &Dict,
    cid_keyed: bool,
    glyphs: usize,
    judged: &mut Judged,
) -> Option<HashMap<u16, usize>> {
    let data = program.data;
    // not a repair: Table 9: an absent charset is 0, the ISOAdobe charset.
    let stated = top.integer(OP_CHARSET).unwrap_or(0);
    if let Some(&covers) = usize::try_from(stated)
        // not a repair: a negative operand is no predefined identifier, and `program.reads` refuses
        // it as an offset.
        .ok()
        .and_then(|id| PREDEFINED_CHARSET_GLYPHS.get(id))
    {
        if cid_keyed {
            return None;
        }
        if covers < glyphs {
            judged.record(
                top.find(OP_CHARSET).map_or(0, |e| e.at),
                Fault::PredefinedCharsetShort { id: stated, glyphs },
            );
        }
        return (stated == 0).then(|| {
            (1..glyphs.min(covers))
                // not a repair: every glyph number here is below 229, inside `u16`.
                .filter_map(|glyph| Some((u16::try_from(glyph).ok()?, glyph)))
                .collect()
        });
    }
    let at = program.reads(stated)?;
    let outside = |judged: &mut Judged| {
        judged.record(at, Fault::Outside(Structure::Charset));
        None
    };
    let format = *data.get(at)?;
    judged.spend(glyphs.saturating_mul(HELD))?;
    let mut names = HashMap::new();
    let mut repeated = false;
    let mut cursor = at.saturating_add(1);
    let mut glyph = 1usize;
    let mut name = |value: u32, glyph: usize, judged: &mut Judged| {
        let Ok(value) = u16::try_from(value) else {
            judged.record(at, Fault::UnresolvedSid(u16::MAX));
            return;
        };
        if !cid_keyed && !program.sid_resolves(i64::from(value)) {
            judged.record(at, Fault::UnresolvedSid(value));
        }
        if (value == 0 || names.insert(value, glyph).is_some()) && !repeated {
            repeated = true;
            judged.record(at, Fault::RepeatedName(value));
        }
    };
    match format {
        0 => {
            while glyph < glyphs {
                let Some(value) = card16(data, cursor) else {
                    return outside(judged);
                };
                name(u32::from(value), glyph, judged);
                cursor = cursor.saturating_add(2);
                glyph = glyph.saturating_add(1);
            }
        }
        1 | 2 => {
            while glyph < glyphs {
                let first = card16(data, cursor);
                let left = if format == 1 {
                    data.get(cursor.saturating_add(2)).map(|b| u16::from(*b))
                } else {
                    card16(data, cursor.saturating_add(2))
                };
                let (Some(first), Some(left)) = (first, left) else {
                    return outside(judged);
                };
                cursor = cursor.saturating_add(if format == 1 { 3 } else { 4 });
                for value in u32::from(first)..=u32::from(first).saturating_add(u32::from(left)) {
                    if glyph >= glyphs {
                        break;
                    }
                    name(value, glyph, judged);
                    glyph = glyph.saturating_add(1);
                }
            }
        }
        other => {
            judged.record(at, Fault::Format(Structure::Charset, other));
            return None;
        }
    }
    Some(names)
}

/// Section 12: the encoding of a font not CID-keyed.
fn encoding(
    program: &Program<'_>,
    top: &Dict,
    glyphs: usize,
    names: Option<&HashMap<u16, usize>>,
    judged: &mut Judged,
) {
    let data = program.data;
    // not a repair: Table 9: an absent Encoding is 0, the Standard Encoding.
    let stated = top.integer(OP_ENCODING).unwrap_or(0);
    if (0..=1).contains(&stated) {
        return;
    }
    let Some(at) = program.reads(stated) else {
        return;
    };
    let outside = |judged: &mut Judged| judged.record(at, Fault::Outside(Structure::FontEncoding));
    let Some(&format) = data.get(at) else {
        return;
    };
    let after_glyph_0 = glyphs.saturating_sub(1);
    let mut cursor = at.saturating_add(2);
    let encoded = match format & 0x7f {
        0 => {
            let Some(&codes) = data.get(at.saturating_add(1)) else {
                return outside(judged);
            };
            let codes = usize::from(codes);
            cursor = cursor.saturating_add(codes);
            if cursor > data.len() {
                return outside(judged);
            }
            codes
        }
        1 => {
            let Some(&ranges) = data.get(at.saturating_add(1)) else {
                return outside(judged);
            };
            let mut encoded = 0usize;
            for _ in 0..ranges {
                let (Some(&first), Some(&left)) =
                    (data.get(cursor), data.get(cursor.saturating_add(1)))
                else {
                    return outside(judged);
                };
                let last = usize::from(first).saturating_add(usize::from(left));
                if last > 255 {
                    judged.record(cursor, Fault::CodePast255(last));
                }
                encoded = encoded.saturating_add(usize::from(left)).saturating_add(1);
                cursor = cursor.saturating_add(2);
            }
            encoded
        }
        other => return judged.record(at, Fault::Format(Structure::FontEncoding, other)),
    };
    if encoded > after_glyph_0 {
        judged.record(
            at,
            Fault::MoreCodesThanGlyphs {
                encoded,
                glyphs: after_glyph_0,
            },
        );
    }
    if format & 0x80 == 0 {
        return;
    }
    let Some(&supplements) = data.get(cursor) else {
        return outside(judged);
    };
    cursor = cursor.saturating_add(1);
    for _ in 0..supplements {
        let Some(sid) = card16(data, cursor.saturating_add(1)) else {
            return outside(judged);
        };
        // A supplement adds a code to a glyph the main table encodes, glyphs 1 to `encoded`.
        if let Some(names) = names
            && names.get(&sid).is_none_or(|glyph| *glyph > encoded)
        {
            judged.record(cursor, Fault::SupplementUnencoded(sid));
        }
        cursor = cursor.saturating_add(3);
    }
}

/// Section 19: a CID-keyed font's `FDSelect`.
fn fd_select(data: &[u8], at: usize, glyphs: usize, fonts: usize, judged: &mut Judged) {
    let outside = |judged: &mut Judged| judged.record(at, Fault::Outside(Structure::FdSelect));
    let Some(&format) = data.get(at) else {
        return;
    };
    // Format 0 states a Font DICT for each glyph; format 3 at most 65 535 ranges.
    if judged.spend(glyphs).is_none() {
        return;
    }
    let past = |index: u8| usize::from(index) >= fonts;
    match format {
        0 => {
            let Some(indexes) =
                data.get(at.saturating_add(1)..at.saturating_add(1).saturating_add(glyphs))
            else {
                return outside(judged);
            };
            for (glyph, &index) in indexes.iter().enumerate() {
                if past(index) {
                    judged.record(
                        at.saturating_add(1).saturating_add(glyph),
                        Fault::FontDictIndex { glyph, index },
                    );
                }
            }
        }
        3 => {
            let Some(ranges) = card16(data, at.saturating_add(1)) else {
                return outside(judged);
            };
            if judged.spend(usize::from(ranges)).is_none() {
                return;
            }
            let mut cursor = at.saturating_add(3);
            let mut previous: Option<u16> = None;
            for _ in 0..ranges {
                let (Some(first), Some(&index)) =
                    (card16(data, cursor), data.get(cursor.saturating_add(2)))
                else {
                    return outside(judged);
                };
                match previous {
                    None if first != 0 => judged.record(cursor, Fault::FirstRangeNotGlyphZero),
                    Some(before) if first <= before => {
                        judged.record(cursor, Fault::RangesNotIncreasing(first));
                    }
                    _ => {}
                }
                if past(index) {
                    judged.record(
                        cursor,
                        Fault::FontDictIndex {
                            glyph: usize::from(first),
                            index,
                        },
                    );
                }
                previous = Some(first);
                cursor = cursor.saturating_add(3);
            }
            if ranges == 0 {
                judged.record(at, Fault::FirstRangeNotGlyphZero);
            }
            let Some(sentinel) = card16(data, cursor) else {
                return outside(judged);
            };
            if usize::from(sentinel) != glyphs {
                judged.record(
                    cursor,
                    Fault::Sentinel {
                        found: sentinel,
                        glyphs,
                    },
                );
            }
        }
        other => judged.record(at, Fault::Format(Structure::FdSelect, other)),
    }
}

fn card16(data: &[u8], at: usize) -> Option<u16> {
    data.get(at..at.checked_add(2)?)
        // not a repair: a Card16 the program's end cuts is `None`, which each caller records as
        // outside.
        .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
        .map(u16::from_be_bytes)
}

#[path = "cff_conformance/charstrings.rs"]
pub mod charstrings;

#[cfg(test)]
#[path = "cff_conformance_tests.rs"]
mod tests;
