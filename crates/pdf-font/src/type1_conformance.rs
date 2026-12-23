//! A Type 1 font program judged against the format Adobe Type 1 Font Format gives it.
//!
//! ISO 32000-2 §9.9's Table 124 says the program a `/FontFile` key provides "shall conform to the
//! Adobe Type 1 Font Format and/or Adobe Technical Note #5015, Type 1 Font Format Supplement", and
//! its Table 125 divides the program into three portions — clear text, encrypted, fixed content —
//! by `/Length1`, `/Length2` and `/Length3`. ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section
//! 6.2.10.2 hold a conforming file to that. The rest of this crate reads Type 1 to draw: it takes
//! what a glyph needs and declines the rest. This module reads the program's structure and names
//! every place the bytes depart from the format, which is the other job (ADR 6439, ADR 7237).
//!
//! # What is judged, by the specification's section
//!
//! The specification's own words are not quoted here: its notice grants no copying, so each rule
//! is paraphrased under its section number (`doc/third-party-data.md`).
//!
//! - **Section 2.3, the clear-text portion**: the program opens with the `%!` comment, and the
//!   portion ends with the `eexec` operator and the white space after it. `FontType` is the
//!   integer 1.
//! - **Sections 2.3 and 7.2, the encrypted portion**: at least the four random bytes eexec
//!   encryption puts in front; the first ciphertext byte not white space; in the binary form, not
//!   all of the first four bytes hexadecimal digits (which is how eexec tells the forms apart), and
//!   in the hexadecimal form nothing but digits and white space, no white space among the first
//!   eight characters. The portion is decrypted with the key 55665 and its four random bytes
//!   discarded, and the text is read up to the `closefile` that ends eexec's operation (section
//!   2.4), which it holds.
//! - **Section 2.3, the fixed-content portion**: 512 ASCII zeros, white space allowed among them,
//!   then `cleartomark`. Where Table 125's `/Length3` is 0 the portion is not in the stream, and
//!   §9.9 has the PDF processor add it, so its absence is not judged ([`Portions::fixed_included`]).
//! - **Section 2.2, the required dictionaries**: `Private` and `CharStrings`; **section 2.4**:
//!   a `.notdef` charstring, no glyph named as the procedure that reads charstrings (`RD` or `-|`)
//!   or the one that defines them (`ND` or `|-`), and each charstring's binary bytes preceded by
//!   exactly one blank, inside the portion, and then defined.
//! - **Figure 2b, the entries' types**: every entry of the font dictionary, its `FontInfo`
//!   dictionary and its Private dictionary that the figure lists, written as a literal of another
//!   type (an integer where a boolean stands, a name where an array stands). A value written as a
//!   computation rather than a literal is not evaluated, so not judged.
//! - **Section 2.3, `Encoding`**: an array built by `N array` assigns codes inside its own length,
//!   and assigns each one a character name.
//! - **Chapter 5 and Appendix 1, the Private dictionary**: `BlueValues` (section 5.3),
//!   `MinFeature` and `password` (section 5.13) present; `Subrs` present where `OtherSubrs` is
//!   (Appendix 1); each blues array an even number of integers whose pairs are in ascending order,
//!   at most seven pairs in `BlueValues` and `FamilyBlues`, five in `OtherBlues` and
//!   `FamilyOtherBlues` (sections 5.3 to 5.5); the zones of a font, and of its family, at least
//!   2 × `BlueFuzz` + 1 units apart (sections 5.3, 5.4 and 5.8's note); `BlueScale` times the
//!   tallest zone below 1, which is section 5.6's mandatory restriction with its formula
//!   substituted for the point size; `StdHW` and `StdVW` one number each, `StemSnapH` and
//!   `StemSnapV` at most twelve, in increasing order (section 5.9); `RndStemUp` present in a
//!   font of language group 1 (section 5.11); `lenIV` not negative, since it counts bytes (sections
//!   5.12 and 7.3).
//! - **The counts agreeing**: every `Subrs` entry is put at an index inside the array the program
//!   declares, and none twice; every charstring and subroutine holds at least the `lenIV` random
//!   bytes charstring encryption puts in front (section 7.3).
//!
//! # What is not, and why
//!
//! - **The charstrings' commands.** Chapter 6's command language, and the first four `Subrs`
//!   entries chapter 8 asks of a font using Flex or hint replacement, are an interpreter's to
//!   judge — every glyph run under a budget, ADR 6439's third concern — beside Technical Note
//!   #5177's for CFF. Each charstring is located and its encryption's random bytes counted; what
//!   its commands say is left unjudged. So are the rules that need a charstring run to engage:
//!   `FontBBox` accurate where `seac` is used (section 2.3) and `BlueShift` against Flex
//!   (section 5.7).
//! - **The font dictionary's full list of required entries.** Section 2.2 gives it by reference to
//!   the PostScript Language Reference Manual, which is not on this disk; the two the
//!   specification names itself, `Private` and `CharStrings`, and `FontType`'s value, are judged.
//!   `RD`, `ND` and `NP` are required by Appendix 1 but section 2.4 lets them live in `userdict`,
//!   outside the program, so their absence is no departure a program's bytes can show.
//! - **The `should`s and the advice**: the first line's `%!FontType1-` form, `%%VMusage`, the
//!   `FontMatrix` scale, `MinFeature`'s and `password`'s values, `lenIV` 4, `RndStemUp` outside
//!   language group 1, `UniqueID`'s range and uniqueness (section 2.5, a registry rather than a
//!   byte).
//! - **A `CharStrings` dictionary holding more glyphs than it was created for.** Whether a
//!   dictionary grows past its stated size is PostScript's, not this format's, and the
//!   specification states no rule; `Subrs` is an array, whose indexes an array's own length bounds.
//! - **Technical Note #5015's additions** (multiple master and its entries): an entry Figure 2b
//!   does not list is not judged either way.
//!
//! # How a defect is reported once
//!
//! A portion that cannot be read stops the checks that read through it: an encrypted portion too
//! short to decrypt, or written in a hexadecimal form that does not decode, leaves the Private and
//! `CharStrings` dictionaries unread rather than reporting each of them missing.

use std::collections::{HashMap, HashSet};
use std::fmt;

/// The most departures one program records; past it they are counted.
///
/// A program whose 30 000 subroutines each lack their random bytes is 30 000 departures of one
/// defect, and a report that listed them would bury every other one.
pub const MOST_DEPARTURES: usize = 64;

/// eexec encryption's initial key (section 7.2).
const EEXEC_KEY: u16 = 55_665;

/// The random bytes eexec encryption puts in front of the encrypted portion (section 7.2).
const EEXEC_RANDOM_BYTES: usize = 4;

/// The two constants of the encryption method (section 7.1).
const C1: u16 = 52_845;
const C2: u16 = 22_719;

/// The random bytes a charstring opens with where `lenIV` is absent (sections 5.12 and 7.3).
const DEFAULT_LEN_IV: i64 = 4;

/// The zeros the fixed-content portion holds before `cleartomark` (section 2.3).
const FIXED_ZEROS: usize = 512;

/// `BlueScale` where the Private dictionary states none (section 5.6).
const DEFAULT_BLUE_SCALE: f64 = 0.039_625;

/// `BlueShift` where the Private dictionary states none (section 5.7).
const DEFAULT_BLUE_SHIFT: f64 = 7.0;

/// `BlueFuzz` where the Private dictionary states none (section 5.8).
const DEFAULT_BLUE_FUZZ: i64 = 1;

/// The white space section 7.2 names: blank, tab, carriage return and line feed — and the form
/// feed and null PostScript's syntax adds, which a clear-text portion may use between tokens.
const WHITE_SPACE: &[u8] = b" \t\r\n\x0c\x00";

/// Where the caller found the three portions Table 125 divides a program into.
///
/// The division is the caller's because §9.9 states it beside the program rather than in it; the
/// validator's caller reads it where the program's own structure puts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portions {
    /// The clear-text portion's length, from the first byte: `/Length1`.
    pub clear: usize,
    /// The encrypted portion's length, after the clear text: `/Length2`. The rest of the program
    /// is the fixed-content portion.
    pub encrypted: usize,
    /// Whether the fixed-content portion is to be found in the program: false where `/Length3` is
    /// 0, which §9.9 says means the PDF processor adds it.
    pub fixed_included: bool,
}

/// What judging one program found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judged {
    /// The departures, in the order the program reaches them, at most [`MOST_DEPARTURES`].
    pub departures: Vec<Departure>,
    /// How many more departures were found past [`MOST_DEPARTURES`].
    pub beyond: usize,
}

impl Judged {
    /// Whether the program departs from the format nowhere this module looks.
    #[must_use]
    pub fn conforms(&self) -> bool {
        self.departures.is_empty()
    }

    /// Every departure found, the counted ones included.
    #[must_use]
    pub fn count(&self) -> usize {
        self.departures.len().saturating_add(self.beyond)
    }

    fn record(&mut self, at: usize, fault: Fault) {
        if self.departures.len() < MOST_DEPARTURES {
            self.departures.push(Departure { at, fault });
        } else {
            self.beyond = self.beyond.saturating_add(1);
        }
    }
}

/// One place the program departs from the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The byte of the program where the departing portion, entry or value begins; inside the
    /// encrypted portion, the ciphertext byte that decrypts to it.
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

/// A dictionary of the structure Figure 2b gives a Type 1 font program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dictionary {
    /// The font dictionary.
    Font,
    /// The font dictionary's `FontInfo` dictionary.
    FontInfo,
    /// The Private dictionary (chapter 5).
    Private,
}

impl Dictionary {
    const fn name(self) -> &'static str {
        match self {
            Self::Font => "font dictionary",
            Self::FontInfo => "FontInfo dictionary",
            Self::Private => "Private dictionary",
        }
    }
}

/// A type Figure 2b gives an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An integer.
    Integer,
    /// A number, integer or real.
    Number,
    /// A boolean.
    Boolean,
    /// A name.
    Name,
    /// A string.
    String,
    /// An array, a procedure among them, since a procedure is an executable array.
    Array,
    /// A procedure.
    Procedure,
    /// A dictionary.
    Dictionary,
}

impl Kind {
    const fn name(self) -> &'static str {
        match self {
            Self::Integer => "an integer",
            Self::Number => "a number",
            Self::Boolean => "a boolean",
            Self::Name => "a name",
            Self::String => "a string",
            Self::Array => "an array",
            Self::Procedure => "a procedure",
            Self::Dictionary => "a dictionary",
        }
    }
}

/// What departs from the format, and where the specification says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// The program does not open with the `%!` comment (section 2.3).
    NoOpeningComment,
    /// The clear-text portion does not end with the `eexec` operator and the white space after it
    /// (section 2.3).
    ClearTextEnd,
    /// The encrypted portion is shorter than the four random bytes eexec encryption puts in front
    /// (section 7.2); nothing after them is read.
    EncryptedShort(usize),
    /// The first ciphertext byte is white space (section 7.2).
    WhiteSpaceFirst,
    /// A hexadecimal encrypted portion with white space among its first eight characters
    /// (section 7.2).
    WhiteSpaceEarly,
    /// A hexadecimal encrypted portion holding something other than digits and white space, or an
    /// odd number of digits (section 7.2); nothing after it is read.
    NotHexadecimal,
    /// The decrypted text holds no `closefile` ending eexec's operation (section 2.4).
    NoCloseFile,
    /// The fixed-content portion is absent where the stream says it is included (section 2.3).
    NoFixedContent,
    /// The fixed-content portion holds fewer than 512 zeros before what follows them (section 2.3).
    FewZeros(usize),
    /// The fixed-content portion's zeros are not followed by `cleartomark` (section 2.3).
    NoCleartomark,
    /// A dictionary lacks an entry the specification requires of it.
    Missing(Dictionary, &'static str),
    /// `FontType` is not 1 (section 2.3).
    FontType,
    /// An entry written as a literal of a type other than Figure 2b gives it.
    EntryKind {
        /// The dictionary.
        dictionary: Dictionary,
        /// The entry.
        key: &'static str,
        /// The type the figure gives it.
        expected: Kind,
    },
    /// The `CharStrings` dictionary holds no `.notdef` (section 2.4).
    NoNotdef,
    /// A glyph named as one of the procedures that read and define charstrings (section 2.4).
    ProcedureName(String),
    /// A glyph's charstring read and not then defined by `ND` or what stands for it (section 2.4),
    /// so the `CharStrings` dictionary does not hold it.
    NotDefined(String),
    /// A charstring's binary bytes not preceded by exactly one blank (section 2.4).
    NotOneBlank,
    /// A charstring whose stated length runs past the encrypted portion (section 2.4); nothing
    /// after it is read.
    CharstringPastEnd(usize),
    /// A charstring or subroutine shorter than the `lenIV` random bytes it opens with (section 7.3).
    CharstringShort {
        /// The glyph name, or `Subrs` and the index.
        what: String,
        /// The charstring's length.
        length: usize,
        /// The Private dictionary's `lenIV`.
        len_iv: i64,
    },
    /// A `Subrs` entry put at an index outside the array the program declares.
    SubrIndex {
        /// The index.
        index: i64,
        /// The array's declared length.
        declared: i64,
    },
    /// A `Subrs` entry put twice.
    SubrRepeated(i64),
    /// An `Encoding` assignment to a code outside the array the program builds (section 2.3).
    EncodingCode {
        /// The code.
        code: i64,
        /// The array's declared length.
        declared: i64,
    },
    /// An `Encoding` assignment of something other than a character name (section 2.3).
    EncodingNotName(i64),
    /// A blues array whose length is odd (sections 5.3 to 5.5).
    BluesOdd(&'static str),
    /// A blues array of more pairs than its section allows.
    BluesPairs {
        /// The entry.
        key: &'static str,
        /// The pairs it holds.
        pairs: usize,
    },
    /// A blues array holding something other than integers (sections 5.3 to 5.5).
    BluesNotIntegers(&'static str),
    /// A blues pair whose first integer is greater than its second (sections 5.3 to 5.5).
    BluesPairDescending {
        /// The entry.
        key: &'static str,
        /// The pair, counted from 0.
        pair: usize,
    },
    /// Two alignment zones closer than 2 × `BlueFuzz` + 1 units (sections 5.3, 5.4 and 5.8).
    ZonesTooClose {
        /// Whether the zones are the family's (`FamilyBlues`, `FamilyOtherBlues`).
        family: bool,
        /// The units between them, negative where they overlap.
        apart: i64,
        /// The least the section allows.
        least: i64,
    },
    /// `BlueScale` times the tallest alignment zone is 1 or more (section 5.6).
    BlueScaleTooLarge {
        /// The tallest zone's height.
        height: i64,
    },
    /// `StdHW` or `StdVW` holding other than one number, or `StemSnapH` or `StemSnapV` more than
    /// twelve (section 5.9).
    StemCount {
        /// The entry.
        key: &'static str,
        /// The numbers it holds.
        found: usize,
    },
    /// `StemSnapH` or `StemSnapV` not in increasing order, or holding something other than numbers
    /// (section 5.9).
    StemsUnsorted(&'static str),
    /// A negative `lenIV`, which counts bytes (sections 5.12 and 7.3).
    NegativeLenIv(i64),
}

impl Fault {
    /// Where the rule a departure breaks is stated.
    #[must_use]
    pub fn citation(&self) -> String {
        let section = match self {
            Self::NoOpeningComment
            | Self::ClearTextEnd
            | Self::FontType
            | Self::NoFixedContent
            | Self::FewZeros(_)
            | Self::NoCleartomark
            | Self::EncodingCode { .. }
            | Self::EncodingNotName(_) => "section 2.3",
            Self::EncryptedShort(_)
            | Self::WhiteSpaceFirst
            | Self::WhiteSpaceEarly
            | Self::NotHexadecimal => "section 7.2",
            Self::NoCloseFile
            | Self::NoNotdef
            | Self::ProcedureName(_)
            | Self::NotOneBlank
            | Self::NotDefined(_)
            | Self::CharstringPastEnd(_)
            | Self::SubrIndex { .. }
            | Self::SubrRepeated(_) => "section 2.4",
            Self::Missing(Dictionary::Private, key) => match *key {
                "BlueValues" => "section 5.3",
                "MinFeature" | "password" => "section 5.13",
                "RndStemUp" => "section 5.11",
                _ => "Appendix 1",
            },
            Self::Missing(..) => "section 2.2",
            Self::EntryKind { .. } => "Figure 2b",
            Self::CharstringShort { .. } => "section 7.3",
            Self::BluesOdd(key)
            | Self::BluesNotIntegers(key)
            | Self::BluesPairs { key, .. }
            | Self::BluesPairDescending { key, .. } => blues_section(key),
            Self::ZonesTooClose { .. } => "sections 5.3, 5.4 and 5.8",
            Self::BlueScaleTooLarge { .. } => "section 5.6",
            Self::StemCount { .. } | Self::StemsUnsorted(_) => "section 5.9",
            Self::NegativeLenIv(_) => "sections 5.12 and 7.3",
        };
        format!("Adobe Type 1 Font Format {section}")
    }
}

/// The section that states a blues array's rules.
fn blues_section(key: &str) -> &'static str {
    match key {
        "BlueValues" => "section 5.3",
        "OtherBlues" => "section 5.4",
        _ => "section 5.5",
    }
}

impl fmt::Display for Fault {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm a fault, each the sentence a report reads; split, the sentences would \
                  be read in two places"
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOpeningComment => f.write_str("the program does not open with %!"),
            Self::ClearTextEnd => f.write_str(
                "the clear-text portion does not end with eexec and the white space after it",
            ),
            Self::EncryptedShort(length) => write!(
                f,
                "the encrypted portion is {length} bytes, short of eexec's four random bytes"
            ),
            Self::WhiteSpaceFirst => f.write_str("the first ciphertext byte is white space"),
            Self::WhiteSpaceEarly => f.write_str(
                "the hexadecimal encrypted portion has white space among its first eight \
                 characters",
            ),
            Self::NotHexadecimal => f.write_str(
                "the hexadecimal encrypted portion holds a character that is no digit or white \
                 space, or an odd number of digits",
            ),
            Self::NoCloseFile => {
                f.write_str("the decrypted portion holds no closefile ending eexec's operation")
            }
            Self::NoFixedContent => f.write_str(
                "the fixed-content portion of 512 zeros and cleartomark is absent, though the \
                 stream does not say it was left out",
            ),
            Self::FewZeros(found) => write!(
                f,
                "the fixed-content portion holds {found} zeros, where it requires {FIXED_ZEROS}"
            ),
            Self::NoCleartomark => {
                f.write_str("the fixed-content portion's zeros are not followed by cleartomark")
            }
            Self::Missing(dictionary, key) => {
                write!(f, "the {} has no /{key} entry", dictionary.name())
            }
            Self::FontType => f.write_str("FontType is not 1"),
            Self::EntryKind {
                dictionary,
                key,
                expected,
            } => write!(
                f,
                "the {}'s /{key} is not {}",
                dictionary.name(),
                expected.name()
            ),
            Self::NoNotdef => f.write_str("the CharStrings dictionary has no .notdef"),
            Self::ProcedureName(name) => write!(
                f,
                "the glyph /{name} is named as a procedure that reads or defines charstrings"
            ),
            Self::NotDefined(name) => write!(
                f,
                "the glyph /{name}'s charstring is read and not defined in the CharStrings \
                 dictionary"
            ),
            Self::NotOneBlank => {
                f.write_str("a charstring's bytes are not preceded by exactly one blank")
            }
            Self::CharstringPastEnd(length) => write!(
                f,
                "a charstring of {length} bytes runs past the encrypted portion"
            ),
            Self::CharstringShort {
                what,
                length,
                len_iv,
            } => write!(
                f,
                "{what} is {length} bytes, short of the {len_iv} random bytes lenIV puts in front"
            ),
            Self::SubrIndex { index, declared } => write!(
                f,
                "a Subrs entry is put at {index}, outside the array of {declared}"
            ),
            Self::SubrRepeated(index) => write!(f, "Subrs entry {index} is put twice"),
            Self::EncodingCode { code, declared } => write!(
                f,
                "the Encoding assigns code {code}, outside the array of {declared}"
            ),
            Self::EncodingNotName(code) => {
                write!(
                    f,
                    "the Encoding assigns code {code} something other than a name"
                )
            }
            Self::BluesOdd(key) => write!(f, "/{key} holds an odd number of values"),
            Self::BluesPairs { key, pairs } => write!(f, "/{key} holds {pairs} pairs"),
            Self::BluesNotIntegers(key) => write!(f, "/{key} holds something other than integers"),
            Self::BluesPairDescending { key, pair } => {
                write!(f, "/{key}'s pair {pair} is in descending order")
            }
            Self::ZonesTooClose {
                family,
                apart,
                least,
            } => write!(
                f,
                "two of the {} alignment zones are {apart} units apart, where they must be {least}",
                if *family { "family's" } else { "font's" }
            ),
            Self::BlueScaleTooLarge { height } => write!(
                f,
                "BlueScale times the tallest alignment zone, {height} units, is 1 or more"
            ),
            Self::StemCount { key, found } => write!(f, "/{key} holds {found} numbers"),
            Self::StemsUnsorted(key) => {
                write!(f, "/{key} is not numbers in increasing order")
            }
            Self::NegativeLenIv(value) => write!(f, "lenIV is {value}, which counts no bytes"),
        }
    }
}

/// The entries Figure 2b lists, with the type it gives each.
const FIGURE_2B: &[(Dictionary, &str, Kind)] = &[
    (Dictionary::Font, "FontInfo", Kind::Dictionary),
    (Dictionary::Font, "FontName", Kind::Name),
    (Dictionary::Font, "Encoding", Kind::Array),
    (Dictionary::Font, "PaintType", Kind::Integer),
    (Dictionary::Font, "FontType", Kind::Integer),
    (Dictionary::Font, "FontMatrix", Kind::Array),
    (Dictionary::Font, "FontBBox", Kind::Array),
    (Dictionary::Font, "UniqueID", Kind::Integer),
    (Dictionary::Font, "Metrics", Kind::Dictionary),
    (Dictionary::Font, "StrokeWidth", Kind::Number),
    (Dictionary::Font, "Private", Kind::Dictionary),
    (Dictionary::Font, "CharStrings", Kind::Dictionary),
    (Dictionary::FontInfo, "version", Kind::String),
    (Dictionary::FontInfo, "Notice", Kind::String),
    (Dictionary::FontInfo, "FullName", Kind::String),
    (Dictionary::FontInfo, "FamilyName", Kind::String),
    (Dictionary::FontInfo, "Weight", Kind::String),
    (Dictionary::FontInfo, "ItalicAngle", Kind::Number),
    (Dictionary::FontInfo, "isFixedPitch", Kind::Boolean),
    (Dictionary::FontInfo, "UnderlinePosition", Kind::Number),
    (Dictionary::FontInfo, "UnderlineThickness", Kind::Number),
    (Dictionary::Private, "RD", Kind::Procedure),
    (Dictionary::Private, "ND", Kind::Procedure),
    (Dictionary::Private, "NP", Kind::Procedure),
    (Dictionary::Private, "Subrs", Kind::Array),
    (Dictionary::Private, "OtherSubrs", Kind::Array),
    (Dictionary::Private, "UniqueID", Kind::Integer),
    (Dictionary::Private, "BlueValues", Kind::Array),
    (Dictionary::Private, "OtherBlues", Kind::Array),
    (Dictionary::Private, "FamilyBlues", Kind::Array),
    (Dictionary::Private, "FamilyOtherBlues", Kind::Array),
    (Dictionary::Private, "BlueScale", Kind::Number),
    (Dictionary::Private, "BlueShift", Kind::Integer),
    (Dictionary::Private, "BlueFuzz", Kind::Integer),
    (Dictionary::Private, "StdHW", Kind::Array),
    (Dictionary::Private, "StdVW", Kind::Array),
    (Dictionary::Private, "StemSnapH", Kind::Array),
    (Dictionary::Private, "StemSnapV", Kind::Array),
    (Dictionary::Private, "ForceBold", Kind::Boolean),
    (Dictionary::Private, "LanguageGroup", Kind::Integer),
    (Dictionary::Private, "password", Kind::Integer),
    (Dictionary::Private, "lenIV", Kind::Integer),
    (Dictionary::Private, "MinFeature", Kind::Array),
    (Dictionary::Private, "RndStemUp", Kind::Boolean),
];

/// The blues arrays and the most pairs each holds (sections 5.3 to 5.5), the font's own zones
/// first.
const BLUES: [(&str, usize, bool); 4] = [
    ("BlueValues", 7, false),
    ("OtherBlues", 5, false),
    ("FamilyBlues", 7, true),
    ("FamilyOtherBlues", 5, true),
];

/// The names section 2.4 gives the procedures that read and define charstrings, which a glyph may
/// not take; the one that reads is also known by its body, a procedure calling `readstring`.
const PROCEDURE_NAMES: [&[u8]; 4] = [b"RD", b"-|", b"ND", b"|-"];

/// The operators that end a definition: `def`, and the abbreviations section 2.4 gives it.
const DEFINERS: [&[u8]; 3] = [b"def", b"ND", b"|-"];

/// The operators that end an array element's assignment: `put`, and its abbreviations.
const PUTTERS: [&[u8]; 3] = [b"put", b"NP", b"|"];

/// The access operators a value may pass through before it is defined.
const ACCESS: [&[u8]; 3] = [b"readonly", b"noaccess", b"executeonly"];

/// Judges a Type 1 font program, divided into Table 125's portions where `portions` says.
///
/// `program` is the stream's decoded bytes; a program framed in PFB segment headers is to be
/// unframed by the caller first, since the framing is no part of the format and its own finding.
#[must_use]
pub fn judge(program: &[u8], portions: Portions) -> Judged {
    let mut judged = Judged::default();
    let clear_end = portions.clear.min(program.len());
    let encrypted_end = clear_end
        .saturating_add(portions.encrypted)
        .min(program.len());
    // not a repair: the division is the caller's, clamped to the program: a portion it places past
    // the end is empty, and an empty portion is the departure judged below.
    let clear = program.get(..clear_end).unwrap_or_default();
    let encrypted = program.get(clear_end..encrypted_end).unwrap_or_default();
    let fixed = program.get(encrypted_end..).unwrap_or_default();

    if !program.starts_with(b"%!") {
        judged.record(0, Fault::NoOpeningComment);
    }
    if !ends_in_eexec(clear) {
        judged.record(clear_end, Fault::ClearTextEnd);
    }
    let mut reader = Reader::default();
    reader.read(Tokens(&tokens(clear, &|at| at, &mut Vec::new())));

    if let Some((text, places)) = decrypted(encrypted, clear_end, &mut judged) {
        // not a repair: a plaintext offset past the decrypted bytes is located at the portion's
        // end; a place, not a value of the file's.
        let place = |at: usize| places.get(at).copied().unwrap_or(encrypted_end);
        let mut binary_faults = Vec::new();
        let decrypted_tokens = tokens(&text, &place, &mut binary_faults);
        // A charstring that runs past the portion leaves the rest of it unread, so what the rest
        // would have defined is not reported missing as well.
        let cut = binary_faults
            .iter()
            .any(|(_, fault)| matches!(fault, Fault::CharstringPastEnd(_)));
        for (at, fault) in binary_faults {
            judged.record(at, fault);
        }
        let closed = reader.read(Tokens(&decrypted_tokens));
        if !cut {
            if !closed {
                judged.record(encrypted_end, Fault::NoCloseFile);
            }
            reader.judge_encrypted(&mut judged, encrypted_end);
        }
    }
    reader.judge_clear(&mut judged);
    fixed_content(fixed, encrypted_end, portions.fixed_included, &mut judged);
    judged
}

/// What a program's charstrings are run from: each glyph's and each `Subrs` entry's
/// charstring-encrypted bytes with where they were defined, and the Private dictionary's entries a
/// run reads. Read by [`charstrings::judge`].
#[derive(Debug, Default)]
struct Sources {
    /// Each glyph's name, its charstring's bytes and the program byte its definition begins at.
    glyphs: Vec<(String, Vec<u8>, usize)>,
    /// Each `Subrs` entry's bytes and place, by index; an index put twice keeps the later bytes,
    /// as PostScript's `put` would.
    subrs: HashMap<i64, (Vec<u8>, usize)>,
    /// The random bytes each charstring opens with (sections 5.12 and 7.3).
    len_iv: usize,
    /// `BlueShift`, or its default 7 (section 5.7).
    blue_shift: f64,
    /// Whether the Private dictionary defines `OtherSubrs`.
    other_subrs: bool,
}

/// The charstrings of a program and what a run reads beside them, read as [`judge`] reads the
/// structure; `None` where the encrypted portion cannot be read, holds no Private dictionary, or
/// states a `lenIV` no edition of the format defines — each the structure's own departure.
fn sources(program: &[u8], portions: Portions) -> Option<Sources> {
    let clear_end = portions.clear.min(program.len());
    let encrypted_end = clear_end
        .saturating_add(portions.encrypted)
        .min(program.len());
    let clear = program.get(..clear_end)?;
    let encrypted = program.get(clear_end..encrypted_end)?;
    let mut reader = Reader::default();
    reader.read(Tokens(&tokens(clear, &|at| at, &mut Vec::new())));
    // The structure's departures are `judge`'s to report; here they only decide whether the
    // charstrings can be found at all.
    let (text, places) = decrypted(encrypted, clear_end, &mut Judged::default())?;
    // not a repair: a plaintext offset past the decrypted bytes is located at the portion's end; a
    // place, not a value of the file's.
    let place = |at: usize| places.get(at).copied().unwrap_or(encrypted_end);
    reader.read(Tokens(&tokens(&text, &place, &mut Vec::new())));
    reader.entry(Dictionary::Font, "Private")?;
    let len_iv = match reader.entry(Dictionary::Private, "lenIV").map(|e| &e.value) {
        None => DEFAULT_LEN_IV,
        Some(Value::Integer(value)) if *value >= 0 => *value,
        Some(_) => return None,
    };
    let blue_shift = match reader
        .entry(Dictionary::Private, "BlueShift")
        .map(|e| &e.value)
    {
        // not a repair: an integer of a few units is exact as a double.
        #[expect(clippy::cast_precision_loss, reason = "a BlueShift is a few units")]
        Some(Value::Integer(value)) => *value as f64,
        Some(Value::Real(value)) => *value,
        _ => DEFAULT_BLUE_SHIFT,
    };
    let mut subrs = HashMap::new();
    if let Some(Entry {
        value: Value::Built { puts, .. },
        ..
    }) = reader.entry(Dictionary::Private, "Subrs")
    {
        for (index, value, at) in puts {
            if let Value::Charstring(bytes) = value {
                subrs.insert(*index, (bytes.clone(), *at));
            }
        }
    }
    let other_subrs = reader.entry(Dictionary::Private, "OtherSubrs").is_some();
    Some(Sources {
        glyphs: reader
            .glyphs
            .into_iter()
            .map(|(name, bytes, at)| (String::from_utf8_lossy(&name).into_owned(), bytes, at))
            .collect(),
        subrs,
        // not a repair: `len_iv` was held non-negative above, so this always converts.
        len_iv: usize::try_from(len_iv).ok()?,
        blue_shift,
        other_subrs,
    })
}

/// Whether the clear text ends with `eexec` and nothing after it but white space (section 2.3).
fn ends_in_eexec(clear: &[u8]) -> bool {
    let text = clear
        .iter()
        .rposition(|byte| !WHITE_SPACE.contains(byte))
        .and_then(|last| clear.get(..=last))
        // not a repair: a clear text of white space alone holds no eexec, which is the departure.
        .unwrap_or_default();
    text.ends_with(b"eexec")
        && text
            .len()
            .checked_sub(6)
            .and_then(|before| text.get(before))
            .is_none_or(|byte| WHITE_SPACE.contains(byte) || is_delimiter(*byte))
}

/// The encrypted portion decrypted (section 7.2), with the program byte each plaintext byte came
/// from; `None` where it cannot be, the departure recorded.
fn decrypted(encrypted: &[u8], start: usize, judged: &mut Judged) -> Option<(Vec<u8>, Vec<usize>)> {
    if encrypted
        .first()
        .is_some_and(|byte| WHITE_SPACE.contains(byte))
    {
        judged.record(start, Fault::WhiteSpaceFirst);
    }
    let hexadecimal = encrypted
        .get(..4)
        .is_some_and(|first| first.iter().all(u8::is_ascii_hexdigit));
    let (cipher, places) = if hexadecimal {
        if encrypted
            .iter()
            .take(8)
            .any(|byte| WHITE_SPACE.contains(byte))
        {
            judged.record(start, Fault::WhiteSpaceEarly);
        }
        let Some(decoded) = from_hexadecimal(encrypted, start) else {
            judged.record(start, Fault::NotHexadecimal);
            return None;
        };
        decoded
    } else {
        let places = (0..encrypted.len())
            .map(|at| start.saturating_add(at))
            .collect();
        (encrypted.to_vec(), places)
    };
    if cipher.len() < EEXEC_RANDOM_BYTES {
        judged.record(start, Fault::EncryptedShort(cipher.len()));
        return None;
    }
    let plain = decrypt(&cipher, EEXEC_KEY);
    Some((
        // not a repair: the four random bytes are there, checked above; what follows them is the
        // text, however short.
        plain.get(EEXEC_RANDOM_BYTES..).unwrap_or_default().to_vec(),
        places
            .get(EEXEC_RANDOM_BYTES..)
            .unwrap_or_default()
            .to_vec(),
    ))
}

/// The bytes a hexadecimal encrypted portion encodes, with the program byte of each byte's first
/// digit; `None` where it holds anything but digits and white space, or an odd number of digits.
fn from_hexadecimal(digits: &[u8], start: usize) -> Option<(Vec<u8>, Vec<usize>)> {
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    let mut places = Vec::with_capacity(digits.len() / 2);
    let mut high: Option<(u8, usize)> = None;
    for (at, byte) in digits.iter().enumerate() {
        if WHITE_SPACE.contains(byte) {
            continue;
        }
        // not a repair: a byte that is no digit makes the portion not hexadecimal, which the caller
        // records.
        let value = u8::try_from(char::from(*byte).to_digit(16)?).ok()?;
        match high.take() {
            None => high = Some((value, start.saturating_add(at))),
            Some((first, place)) => {
                bytes.push(first.wrapping_mul(16).wrapping_add(value));
                places.push(place);
            }
        }
    }
    high.is_none().then_some((bytes, places))
}

/// The encryption method's decryption (section 7.1), from the key `key`.
fn decrypt(cipher: &[u8], key: u16) -> Vec<u8> {
    let mut r = key;
    cipher
        .iter()
        .map(|&byte| {
            let plain = byte ^ r.to_be_bytes()[0];
            r = u16::from(byte)
                .wrapping_add(r)
                .wrapping_mul(C1)
                .wrapping_add(C2);
            plain
        })
        .collect()
}

/// The fixed-content portion (section 2.3): 512 zeros, white space allowed among them, then
/// `cleartomark`.
fn fixed_content(fixed: &[u8], start: usize, included: bool, judged: &mut Judged) {
    if fixed.iter().all(|byte| WHITE_SPACE.contains(byte)) {
        if included {
            judged.record(start, Fault::NoFixedContent);
        }
        return;
    }
    let mut zeros = 0_usize;
    let mut at = 0;
    while let Some(byte) = fixed.get(at) {
        if *byte == b'0' {
            zeros = zeros.saturating_add(1);
        } else if !WHITE_SPACE.contains(byte) {
            break;
        }
        at = at.saturating_add(1);
    }
    if zeros < FIXED_ZEROS {
        judged.record(start, Fault::FewZeros(zeros));
    }
    // not a repair: the bytes after the zeros, none where the portion ends with them, which is the
    // departure.
    let rest = fixed.get(at..).unwrap_or_default();
    let follows = rest.starts_with(b"cleartomark")
        && rest
            .get(11)
            .is_none_or(|byte| WHITE_SPACE.contains(byte) || is_delimiter(*byte));
    if !follows {
        judged.record(start.saturating_add(at), Fault::NoCleartomark);
    }
}

/// A token of the program's PostScript, at the program byte it begins.
#[derive(Debug, Clone, PartialEq)]
struct Token {
    at: usize,
    item: Item,
}

/// What a token is.
#[derive(Debug, Clone, PartialEq)]
enum Item {
    Integer(i64),
    Real(f64),
    /// A literal name, `/` and the name.
    Literal(Vec<u8>),
    /// An executable name: an operator or a procedure's name.
    Word(Vec<u8>),
    String,
    /// A bracket opened, and the place in the tokens of the one that closes it, where one does.
    Open {
        bracket: u8,
        close: Option<usize>,
    },
    /// A bracket closed, named by the one that opens it.
    Close(u8),
    /// The binary bytes a reading procedure takes after its count (section 2.4).
    Binary(Vec<u8>),
}

/// A portion's tokens, as the reader of its definitions asks for them: a token is looked at only
/// through these two, which a test counts, so that no search among them is unseen (ADR 9718).
#[derive(Debug, Clone, Copy)]
struct Tokens<'t>(&'t [Token]);

impl<'t> Tokens<'t> {
    /// The token at `at`, where there is one.
    fn get(self, at: usize) -> Option<&'t Token> {
        #[cfg(test)]
        crate::cost::add("type 1 tokens searched", 1);
        self.0.get(at)
    }

    /// The tokens from `from` to before `to`; none where the range is not theirs.
    fn between(self, from: usize, to: usize) -> impl Iterator<Item = &'t Token> {
        // not a repair: the one caller's range is a bracket's inside, which is always theirs.
        self.0
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .inspect(|_| {
                #[cfg(test)]
                crate::cost::add("type 1 tokens searched", 1);
            })
    }
}

/// The tokens of `text`, located by `place`; where a charstring's binary bytes are malformed, the
/// departure is pushed to `faults` and, where they run past the text, nothing after is read.
fn tokens(
    text: &[u8],
    place: &dyn Fn(usize) -> usize,
    faults: &mut Vec<(usize, Fault)>,
) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut readers: HashSet<Vec<u8>> = [b"RD".to_vec(), b"-|".to_vec()].into_iter().collect();
    let mut brackets = Brackets::default();
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        let start = at;
        at = at.saturating_add(1);
        let item = match byte {
            _ if WHITE_SPACE.contains(&byte) => continue,
            b'%' => {
                while text
                    .get(at)
                    .is_some_and(|byte| !matches!(byte, b'\r' | b'\n'))
                {
                    at = at.saturating_add(1);
                }
                continue;
            }
            b'(' => {
                at = string_end(text, at);
                Item::String
            }
            b'<' if text.get(at) == Some(&b'<') => {
                at = at.saturating_add(1);
                Item::Open {
                    bracket: b'<',
                    close: None,
                }
            }
            b'>' if text.get(at) == Some(&b'>') => {
                at = at.saturating_add(1);
                Item::Close(b'<')
            }
            b'<' => {
                while text.get(at).is_some_and(|byte| *byte != b'>') {
                    at = at.saturating_add(1);
                }
                at = at.saturating_add(1);
                Item::String
            }
            b'[' | b'{' => Item::Open {
                bracket: byte,
                close: None,
            },
            b']' | b'}' => Item::Close(if byte == b']' { b'[' } else { b'{' }),
            b'/' => {
                let end = name_end(text, at);
                // not a repair: a token's bytes are the text's own, between bounds this reader
                // found inside it.
                let name = text.get(at..end).unwrap_or_default().to_vec();
                at = end;
                Item::Literal(name)
            }
            _ => {
                let end = name_end(text, start).max(at);
                // not a repair: as above, the word's bytes are the text's own, and a word that is no
                // number is an operator or a name, read as written.
                let word = text.get(start..end).unwrap_or_default();
                at = end;
                number(word).unwrap_or_else(|| Item::Word(word.to_vec()))
            }
        };
        if let Item::Word(word) = &item
            && readers.contains(word)
            && let Some(Token {
                item: Item::Integer(count),
                ..
            }) = out.last()
        {
            let count = *count;
            if text.get(at) != Some(&b' ') {
                faults.push((place(at), Fault::NotOneBlank));
            }
            let begin = at.saturating_add(1);
            // not a repair: a negative count states no bytes; read as the largest it runs past the
            // portion, which is that departure.
            let length = usize::try_from(count).unwrap_or(usize::MAX);
            let Some(bytes) = begin
                .checked_add(length)
                .and_then(|end| text.get(begin..end))
            else {
                faults.push((place(start), Fault::CharstringPastEnd(length)));
                return out;
            };
            out.pop();
            out.push(Token {
                at: place(begin),
                item: Item::Binary(bytes.to_vec()),
            });
            at = begin.saturating_add(length);
            continue;
        }
        // A procedure defined with `readstring` in it reads charstrings, whatever it is called.
        if matches!(&item, Item::Word(word) if word == b"readstring")
            && let Some(name) = brackets.procedure_being_defined(Tokens(&out))
        {
            readers.insert(name);
        }
        brackets.note(&item, &mut out);
        out.push(Token {
            at: place(start),
            item,
        });
    }
    out
}

/// The brackets of a program's tokens still open, each kind matched among its own: a `]` between
/// a `{` and its `}` closes neither.
#[derive(Debug, Default)]
struct Brackets {
    /// The places of the openers of `[`, `{` and `<<` in the tokens, the innermost last.
    open: [Vec<usize>; 3],
    /// The place of the token the last `{` followed, until a `readstring` has asked for it.
    defining: Option<usize>,
}

impl Brackets {
    /// The openers of `bracket`'s kind.
    const fn of(&mut self, bracket: u8) -> &mut Vec<usize> {
        let [array, procedure, dictionary] = &mut self.open;
        match bracket {
            b'[' => array,
            b'{' => procedure,
            _ => dictionary,
        }
    }

    /// Notes the bracket `out` is about to gain, telling the opener a closing one matches where
    /// it closes, so that no reader of the tokens searches for it.
    fn note(&mut self, item: &Item, out: &mut [Token]) {
        #[cfg(test)]
        crate::cost::add("type 1 tokens searched", 1);
        let place = out.len();
        match *item {
            Item::Open { bracket, .. } => {
                self.of(bracket).push(place);
                if bracket == b'{' {
                    self.defining = place.checked_sub(1);
                }
            }
            Item::Close(bracket) => {
                if let Some(Token {
                    item: Item::Open { close, .. },
                    ..
                }) = self.of(bracket).pop().and_then(|open| out.get_mut(open))
                {
                    *close = Some(place);
                }
            }
            _ => {}
        }
    }

    /// The name of the procedure whose body the last tokens of `out` are, where they open with
    /// `/name {`; asked for once a procedure, since its name is then known.
    fn procedure_being_defined(&mut self, out: Tokens<'_>) -> Option<Vec<u8>> {
        match &out.get(self.defining.take()?)?.item {
            Item::Literal(name) => Some(name.clone()),
            _ => None,
        }
    }
}

/// Whether a byte is one of PostScript's delimiters.
const fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

/// Where a name or number beginning at `at` ends.
fn name_end(text: &[u8], at: usize) -> usize {
    let mut end = at;
    while text
        .get(end)
        .is_some_and(|byte| !WHITE_SPACE.contains(byte) && !is_delimiter(*byte))
    {
        end = end.saturating_add(1);
    }
    end
}

/// Where a string whose `(` precedes `at` ends, past its `)`: nested parentheses balanced, a
/// backslash escaping the byte after it.
fn string_end(text: &[u8], mut at: usize) -> usize {
    let mut depth = 1_usize;
    while let Some(byte) = text.get(at) {
        at = at.saturating_add(1);
        match byte {
            b'\\' => at = at.saturating_add(1),
            b'(' => depth = depth.saturating_add(1),
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    at
}

/// A PostScript number: an integer, a radix integer (`8#17`) or a real.
fn number(word: &[u8]) -> Option<Item> {
    // not a repair: a word PostScript's number syntax does not read is no number, and is read as a
    // word; nothing is put in its place.
    let text = std::str::from_utf8(word).ok()?;
    if let Some((radix, digits)) = text.split_once('#') {
        let radix = radix.parse::<u32>().ok().filter(|r| (2..=36).contains(r))?;
        return i64::from_str_radix(digits, radix).ok().map(Item::Integer);
    }
    if let Ok(integer) = text.parse::<i64>() {
        return Some(Item::Integer(integer));
    }
    let numeric = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'));
    if numeric && text.bytes().any(|byte| byte.is_ascii_digit()) {
        // not a repair: as above, a word that is no real is read as a word.
        return text.parse::<f64>().ok().map(Item::Real);
    }
    None
}

/// A value written as a literal, as far as this reader needs to know it.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Integer(i64),
    Real(f64),
    Boolean,
    Name,
    String,
    /// `[ … ]`, or `{ … }` when `procedure`, with its numbers where every element is one.
    Array {
        numbers: Option<Vec<Number>>,
        procedure: bool,
    },
    /// `N dict`, `<< … >>`.
    Dictionary,
    /// `N array` followed by element assignments: the declared length and each assignment's
    /// index, value and place.
    Built {
        declared: i64,
        puts: Vec<(i64, Value, usize)>,
    },
    /// A charstring's binary bytes.
    Charstring(Vec<u8>),
}

impl Value {
    /// Whether the value is of `kind`, where it is a literal this reader can tell.
    fn is(&self, kind: Kind) -> bool {
        matches!(
            (self, kind),
            (Self::Integer(_), Kind::Integer | Kind::Number)
                | (Self::Real(_), Kind::Number)
                | (Self::Boolean, Kind::Boolean)
                | (Self::Name, Kind::Name)
                | (Self::String | Self::Charstring(_), Kind::String)
                | (Self::Array { .. } | Self::Built { .. }, Kind::Array)
                | (
                    Self::Array {
                        procedure: true,
                        ..
                    },
                    Kind::Procedure
                )
                | (Self::Dictionary, Kind::Dictionary)
        )
    }
}

/// A number an array holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Number {
    Integer(i64),
    Real(f64),
}

impl Number {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an integer a font states is far inside f64's exact range, and the comparison \
                  it feeds is against 1"
    )]
    fn value(self) -> f64 {
        match self {
            Self::Integer(value) => value as f64,
            Self::Real(value) => value,
        }
    }
}

/// An entry of a dictionary, at the program byte of its key.
#[derive(Debug, Clone)]
struct Entry {
    at: usize,
    value: Value,
}

/// Which dictionary the reader is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Font,
    FontInfo,
    Private,
    CharStrings,
    Other,
}

/// What the program defines, gathered as its tokens are read.
#[derive(Debug, Default)]
struct Reader {
    stack: Vec<Context>,
    entries: HashMap<(Dictionary, Vec<u8>), Entry>,
    /// Each charstring, by name, at its bytes.
    glyphs: Vec<(Vec<u8>, Vec<u8>, usize)>,
    /// Each charstring read and then not defined, by name, at its key.
    undefined: Vec<(Vec<u8>, usize)>,
}

impl Reader {
    /// Reads the definitions among `tokens`, returning whether it met `closefile`.
    fn read(&mut self, tokens: Tokens<'_>) -> bool {
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            match &token.item {
                Item::Word(word) if word == b"closefile" => return true,
                Item::Word(word) if word == b"end" => {
                    self.stack.pop();
                    at = at.saturating_add(1);
                }
                Item::Integer(_) if opens(tokens, at.saturating_add(1)).is_some() => {
                    // `11 dict begin`: a dictionary with no key, the font dictionary first.
                    let context = if self.stack.is_empty() {
                        Context::Font
                    } else {
                        Context::Other
                    };
                    self.stack.push(context);
                    // not a repair: a dictionary that opens is entered, and otherwise reading moves
                    // to the next token; a position of this reader's.
                    at = opens(tokens, at.saturating_add(1)).unwrap_or(at.saturating_add(1));
                }
                Item::Literal(key) => {
                    at = self.define(tokens, at, key.clone(), token.at);
                }
                _ => at = at.saturating_add(1),
            }
        }
        false
    }

    /// Reads the definition `key` opens at `at`, where it is one, returning where reading goes on.
    fn define(&mut self, tokens: Tokens<'_>, at: usize, key: Vec<u8>, place: usize) -> usize {
        let next = at.saturating_add(1);
        let Some((value, after)) = value(tokens, next) else {
            return next;
        };
        let context = self.context(&key);
        if value == Value::Dictionary
            && let Some(inside) = opens_dictionary(tokens, next)
        {
            self.store(context, key.clone(), Entry { at: place, value });
            self.stack.push(match key.as_slice() {
                b"FontInfo" => Context::FontInfo,
                b"Private" => Context::Private,
                b"CharStrings" => Context::CharStrings,
                _ => Context::Other,
            });
            return inside;
        }
        let defined = defined(tokens, after).or_else(|| {
            (context == Context::Private)
                .then(|| put_into_private(tokens, after))
                .flatten()
        });
        let Some(after) = defined else {
            if context == Context::CharStrings
                && let Value::Charstring(_) = value
            {
                self.undefined.push((key, place));
            }
            return next;
        };
        if context == Context::CharStrings {
            if let Value::Charstring(bytes) = value {
                self.glyphs.push((key, bytes, place));
            }
        } else {
            self.store(context, key, Entry { at: place, value });
        }
        after
    }

    /// The dictionary a key is defined in: `Private` and `CharStrings` are the font dictionary's
    /// wherever the program writes them, since it puts them there (section 2.4's example writes
    /// `CharStrings` while the Private dictionary is current).
    fn context(&self, key: &[u8]) -> Context {
        // not a repair: section 2.4's example defines Private with the font dictionary on the
        // operand stack and no dictionary of its own current, so a definition outside every
        // dictionary entered is the font dictionary's.
        let current = self.stack.last().copied().unwrap_or(Context::Font);
        if matches!(key, b"Private" | b"CharStrings") && current != Context::FontInfo {
            Context::Font
        } else {
            current
        }
    }

    fn store(&mut self, context: Context, key: Vec<u8>, entry: Entry) {
        let dictionary = match context {
            Context::Font => Dictionary::Font,
            Context::FontInfo => Dictionary::FontInfo,
            Context::Private => Dictionary::Private,
            Context::CharStrings | Context::Other => return,
        };
        self.entries.insert((dictionary, key), entry);
    }

    fn entry(&self, dictionary: Dictionary, key: &str) -> Option<&Entry> {
        self.entries.get(&(dictionary, key.as_bytes().to_vec()))
    }

    /// The clear-text portion's rules, and the entries' types wherever they were defined.
    fn judge_clear(&self, judged: &mut Judged) {
        match self.entry(Dictionary::Font, "FontType") {
            None => judged.record(0, Fault::Missing(Dictionary::Font, "FontType")),
            Some(entry) if matches!(entry.value, Value::Integer(value) if value != 1) => {
                judged.record(entry.at, Fault::FontType);
            }
            Some(_) => {}
        }
        let mut kinds: Vec<(usize, Fault)> = FIGURE_2B
            .iter()
            .filter_map(|&(dictionary, key, expected)| {
                let entry = self.entry(dictionary, key)?;
                (!entry.value.is(expected)).then_some((
                    entry.at,
                    Fault::EntryKind {
                        dictionary,
                        key,
                        expected,
                    },
                ))
            })
            .collect();
        kinds.sort_by_key(|(at, _)| *at);
        for (at, fault) in kinds {
            judged.record(at, fault);
        }
        if let Some(Entry {
            value: Value::Built { declared, puts },
            ..
        }) = self.entry(Dictionary::Font, "Encoding")
        {
            for (code, value, at) in puts {
                if !(0..*declared).contains(code) {
                    judged.record(
                        *at,
                        Fault::EncodingCode {
                            code: *code,
                            declared: *declared,
                        },
                    );
                } else if *value != Value::Name {
                    judged.record(*at, Fault::EncodingNotName(*code));
                }
            }
        }
    }

    /// The encrypted portion's rules: the two dictionaries, the charstrings and chapter 5.
    fn judge_encrypted(&self, judged: &mut Judged, end: usize) {
        for key in ["Private", "CharStrings"] {
            if self.entry(Dictionary::Font, key).is_none() {
                judged.record(end, Fault::Missing(Dictionary::Font, key));
            }
        }
        for (name, at) in &self.undefined {
            judged.record(
                *at,
                Fault::NotDefined(String::from_utf8_lossy(name).into_owned()),
            );
        }
        // A `.notdef` read and left undefined is that departure, not a second one.
        let notdef = |name: &[u8]| name == b".notdef";
        if self.entry(Dictionary::Font, "CharStrings").is_some()
            && !self.glyphs.iter().any(|(name, ..)| notdef(name))
            && !self.undefined.iter().any(|(name, _)| notdef(name))
        {
            judged.record(end, Fault::NoNotdef);
        }
        let len_iv = match self
            .entry(Dictionary::Private, "lenIV")
            .map(|e| (&e.value, e.at))
        {
            Some((Value::Integer(value), at)) => {
                if *value < 0 {
                    judged.record(at, Fault::NegativeLenIv(*value));
                }
                Some(*value).filter(|value| *value >= 0)
            }
            Some(_) => None,
            None => Some(DEFAULT_LEN_IV),
        };
        for (name, bytes, at) in &self.glyphs {
            if PROCEDURE_NAMES.contains(&name.as_slice()) {
                judged.record(
                    *at,
                    Fault::ProcedureName(String::from_utf8_lossy(name).into_owned()),
                );
            }
            short(
                len_iv,
                bytes,
                *at,
                || String::from_utf8_lossy(name).into_owned(),
                judged,
            );
        }
        if self.entry(Dictionary::Font, "Private").is_some() {
            self.judge_private(judged, end, len_iv);
        }
    }

    /// Chapter 5's and Appendix 1's rules of the Private dictionary.
    fn judge_private(&self, judged: &mut Judged, end: usize, len_iv: Option<i64>) {
        for key in ["BlueValues", "MinFeature", "password"] {
            if self.entry(Dictionary::Private, key).is_none() {
                judged.record(end, Fault::Missing(Dictionary::Private, key));
            }
        }
        if self.entry(Dictionary::Private, "OtherSubrs").is_some()
            && self.entry(Dictionary::Private, "Subrs").is_none()
        {
            judged.record(end, Fault::Missing(Dictionary::Private, "Subrs"));
        }
        if let Some(entry) = self.entry(Dictionary::Private, "LanguageGroup")
            && entry.value == Value::Integer(1)
            && self.entry(Dictionary::Private, "RndStemUp").is_none()
        {
            judged.record(entry.at, Fault::Missing(Dictionary::Private, "RndStemUp"));
        }
        if let Some(Entry {
            value: Value::Built { declared, puts },
            ..
        }) = self.entry(Dictionary::Private, "Subrs")
        {
            let mut seen = HashSet::new();
            for (index, value, at) in puts {
                if !(0..*declared).contains(index) {
                    judged.record(
                        *at,
                        Fault::SubrIndex {
                            index: *index,
                            declared: *declared,
                        },
                    );
                } else if !seen.insert(*index) {
                    judged.record(*at, Fault::SubrRepeated(*index));
                }
                if let Value::Charstring(bytes) = value {
                    short(
                        len_iv,
                        bytes,
                        *at,
                        || format!("Subrs entry {index}"),
                        judged,
                    );
                }
            }
        }
        self.judge_blues(judged);
        for key in ["StdHW", "StdVW", "StemSnapH", "StemSnapV"] {
            let Some(Entry {
                value: Value::Array { numbers, .. },
                at,
            }) = self.entry(Dictionary::Private, key)
            else {
                continue;
            };
            let Some(numbers) = numbers else {
                judged.record(*at, Fault::StemsUnsorted(key));
                continue;
            };
            let snap = key.starts_with("StemSnap");
            if (snap && numbers.len() > 12) || (!snap && numbers.len() != 1) {
                judged.record(
                    *at,
                    Fault::StemCount {
                        key,
                        found: numbers.len(),
                    },
                );
            }
            if snap
                && numbers
                    .windows(2)
                    .any(|pair| matches!(pair, [a, b] if a.value() > b.value()))
            {
                judged.record(*at, Fault::StemsUnsorted(key));
            }
        }
    }

    /// Sections 5.3 to 5.8's rules of the four blues arrays.
    fn judge_blues(&self, judged: &mut Judged) {
        let mut zones: [Vec<(i64, i64)>; 2] = [Vec::new(), Vec::new()];
        let mut place = [0_usize; 2];
        let mut whole = [true; 2];
        for (key, most, family) in BLUES {
            let Some(Entry {
                value: Value::Array { numbers, .. },
                at,
            }) = self.entry(Dictionary::Private, key)
            else {
                continue;
            };
            let side = usize::from(family);
            if let Some(slot) = place.get_mut(side) {
                *slot = (*slot).max(*at);
            }
            let integers: Option<Vec<i64>> = numbers.as_ref().and_then(|numbers| {
                numbers
                    .iter()
                    .map(|number| match number {
                        Number::Integer(value) => Some(*value),
                        Number::Real(_) => None,
                    })
                    .collect()
            });
            let Some(integers) = integers else {
                judged.record(*at, Fault::BluesNotIntegers(key));
                if let Some(flag) = whole.get_mut(side) {
                    *flag = false;
                }
                continue;
            };
            if integers.len() % 2 == 1 {
                judged.record(*at, Fault::BluesOdd(key));
            }
            let pairs = integers.len() / 2;
            if pairs > most {
                judged.record(*at, Fault::BluesPairs { key, pairs });
            }
            for (pair, [low, high]) in integers.as_chunks::<2>().0.iter().enumerate() {
                if low > high {
                    judged.record(*at, Fault::BluesPairDescending { key, pair });
                }
                if let Some(list) = zones.get_mut(side) {
                    list.push((*low, *high));
                }
            }
        }
        let fuzz = match self
            .entry(Dictionary::Private, "BlueFuzz")
            .map(|e| &e.value)
        {
            Some(Value::Integer(value)) => Some(*value),
            None => Some(DEFAULT_BLUE_FUZZ),
            Some(_) => None,
        };
        for (side, list) in zones.iter_mut().enumerate() {
            let (Some(fuzz), Some(true)) = (fuzz, whole.get(side).copied()) else {
                continue;
            };
            list.sort_unstable();
            let least = fuzz.saturating_mul(2).saturating_add(1);
            let closest = list
                .windows(2)
                .filter_map(|pair| match pair {
                    [(_, top), (bottom, _)] => Some(bottom.saturating_sub(*top)),
                    _ => None,
                })
                .min();
            if let Some(apart) = closest.filter(|apart| *apart < least) {
                judged.record(
                    // not a repair: the place of the zones' entry, an index of this reader's.
                    place.get(side).copied().unwrap_or_default(),
                    Fault::ZonesTooClose {
                        family: side == 1,
                        apart,
                        least,
                    },
                );
            }
        }
        self.judge_blue_scale(&zones, judged);
    }

    /// Section 5.6's mandatory restriction: `BlueScale` times the tallest zone below 1.
    fn judge_blue_scale(&self, zones: &[Vec<(i64, i64)>; 2], judged: &mut Judged) {
        let scale = match self
            .entry(Dictionary::Private, "BlueScale")
            .map(|e| &e.value)
        {
            Some(Value::Integer(value)) => Some(Number::Integer(*value).value()),
            Some(Value::Real(value)) => Some(*value),
            None => Some(DEFAULT_BLUE_SCALE),
            Some(_) => None,
        };
        let tallest = zones
            .iter()
            .flatten()
            .map(|(low, high)| high.saturating_sub(*low))
            .max();
        if let (Some(scale), Some(height)) = (scale, tallest)
            && scale * Number::Integer(height).value() >= 1.0
        {
            let at = self
                .entry(Dictionary::Private, "BlueScale")
                .or_else(|| self.entry(Dictionary::Private, "BlueValues"))
                .map_or(0, |entry| entry.at);
            judged.record(at, Fault::BlueScaleTooLarge { height });
        }
    }
}

/// Records a charstring shorter than its `lenIV` random bytes (section 7.3).
fn short(
    len_iv: Option<i64>,
    bytes: &[u8],
    at: usize,
    what: impl FnOnce() -> String,
    judged: &mut Judged,
) {
    let Some(len_iv) = len_iv else {
        return;
    };
    if usize::try_from(len_iv).is_ok_and(|random| bytes.len() < random) {
        judged.record(
            at,
            Fault::CharstringShort {
                what: what(),
                length: bytes.len(),
                len_iv,
            },
        );
    }
}

/// Where the tokens after a dictionary's `N` go on, where they are `dict begin` or
/// `dict dup begin`.
fn opens(tokens: Tokens<'_>, at: usize) -> Option<usize> {
    let word = |offset: usize| match tokens.get(at.saturating_add(offset)).map(|t| &t.item) {
        Some(Item::Word(word)) => Some(word.as_slice()),
        _ => None,
    };
    match (word(0)?, word(1), word(2)) {
        (b"dict", Some(b"begin"), _) => Some(at.saturating_add(2)),
        (b"dict", Some(b"dup"), Some(b"begin")) => Some(at.saturating_add(3)),
        _ => None,
    }
}

/// Where reading goes on inside a dictionary a key's value opens: `N dict begin`.
fn opens_dictionary(tokens: Tokens<'_>, at: usize) -> Option<usize> {
    match tokens.get(at).map(|t| &t.item) {
        Some(Item::Integer(_)) => opens(tokens, at.saturating_add(1)),
        _ => None,
    }
}

/// The value of one object beginning at `at`, and where the tokens after it begin.
fn value(tokens: Tokens<'_>, at: usize) -> Option<(Value, usize)> {
    let token = tokens.get(at)?;
    let next = at.saturating_add(1);
    let word_at = |index: usize| match tokens.get(index).map(|t| &t.item) {
        Some(Item::Word(word)) => Some(word.as_slice()),
        _ => None,
    };
    Some(match &token.item {
        Item::Integer(_) if word_at(next) == Some(b"dict") => {
            (Value::Dictionary, next.saturating_add(1))
        }
        Item::Integer(count) if word_at(next) == Some(b"array") => {
            built(tokens, next.saturating_add(1), *count)
        }
        Item::Integer(value) => (Value::Integer(*value), next),
        Item::Real(value) => (Value::Real(*value), next),
        Item::Literal(_) => (Value::Name, next),
        Item::String => (Value::String, next),
        Item::Binary(bytes) => (Value::Charstring(bytes.clone()), next),
        Item::Word(word) if word == b"true" || word == b"false" => (Value::Boolean, next),
        Item::Word(word) if word == b"StandardEncoding" => (
            Value::Array {
                numbers: None,
                procedure: false,
            },
            next,
        ),
        Item::Open { bracket, close } => {
            let close = (*close)?;
            // not a repair: a bracket closes after it opens, so the range is inside the tokens; a
            // bound of this reader's.
            let inside = tokens.between(next, close);
            let value = if *bracket == b'<' {
                Value::Dictionary
            } else {
                Value::Array {
                    numbers: inside
                        .map(|token| match token.item {
                            Item::Integer(value) => Some(Number::Integer(value)),
                            Item::Real(value) => Some(Number::Real(value)),
                            _ => None,
                        })
                        .collect(),
                    procedure: *bracket == b'{',
                }
            };
            (value, close.saturating_add(1))
        }
        Item::Word(_) | Item::Close(_) => return None,
    })
}

/// An array being filled by [`built`].
struct Filling {
    declared: i64,
    puts: Vec<(i64, Value, usize)>,
    /// Where the `dup` begins that assigns this array to an element of the one outside it, and
    /// that element's index.
    element: Option<(usize, i64)>,
}

/// An `N array` and the element assignments after it: `dup i value put`, or a `for` loop filling
/// it (section 2.3's `Encoding`), each through any access operator.
///
/// An element may be an array filled in its turn, to any depth the program writes, so the arrays
/// being filled are a list and not a call each. Such an element is kept as an array of the length
/// it declares: nothing the module judges reads an element's elements.
fn built(tokens: Tokens<'_>, mut at: usize, declared: i64) -> (Value, usize) {
    let word = |index: usize| match tokens.get(index).map(|t| &t.item) {
        Some(Item::Word(word)) => Some(word.as_slice()),
        _ => None,
    };
    let integer = |index: usize| match tokens.get(index).map(|t| &t.item) {
        Some(Item::Integer(value)) => Some(*value),
        _ => None,
    };
    // Where the tokens go on after the operator putting the element whose value ends at `end`.
    let put = |mut end: usize| {
        while word(end).is_some_and(|w| ACCESS.contains(&w)) {
            end = end.saturating_add(1);
        }
        word(end)
            .is_some_and(|w| PUTTERS.contains(&w))
            .then(|| end.saturating_add(1))
    };
    let mut outside: Vec<Filling> = Vec::new();
    let mut filling = Filling {
        declared,
        puts: Vec::new(),
        element: None,
    };
    loop {
        if word(at) == Some(b"dup")
            && let Some(index) = integer(at.saturating_add(1))
        {
            let element = at.saturating_add(2);
            if let Some(declared) = integer(element)
                && word(element.saturating_add(1)) == Some(b"array")
            {
                outside.push(std::mem::replace(
                    &mut filling,
                    Filling {
                        declared,
                        puts: Vec::new(),
                        element: Some((at, index)),
                    },
                ));
                at = element.saturating_add(2);
                continue;
            }
            if let Some((value, after)) = value(tokens, element)
                && let Some(after) = put(after)
            {
                let place = tokens.get(at).map_or(0, |t| t.at);
                filling.puts.push((index, value, place));
                at = after;
                continue;
            }
        }
        // `0 1 255 { … } for`: the loop that fills an array before its assignments.
        if (0..3).all(|offset| integer(at.saturating_add(offset)).is_some())
            && let Some(Item::Open {
                bracket: b'{',
                close: Some(close),
            }) = tokens.get(at.saturating_add(3)).map(|t| &t.item)
            && word(close.saturating_add(1)) == Some(b"for")
        {
            at = close.saturating_add(2);
            continue;
        }
        // Nothing more fills this array: it is the element it was begun for where a `put`
        // follows, and otherwise the array outside it ends before that element's `dup`.
        let (Some((mut dup, index)), Some(mut around)) = (filling.element, outside.pop()) else {
            let Filling { declared, puts, .. } = filling;
            return (Value::Built { declared, puts }, at);
        };
        if let Some(after) = put(at) {
            let element = Value::Built {
                declared: filling.declared,
                puts: Vec::new(),
            };
            let place = tokens.get(dup).map_or(0, |t| t.at);
            around.puts.push((index, element, place));
            filling = around;
            at = after;
            continue;
        }
        // No array outside this one is put either, for a `dup` is no operator that puts: the
        // outermost ends before the `dup` of the element these were filled for.
        while let Some(outer) = outside.pop() {
            dup = around.element.map_or(dup, |(dup, _)| dup);
            around = outer;
        }
        let Filling { declared, puts, .. } = around;
        return (Value::Built { declared, puts }, dup);
    }
}

/// Where the tokens after a definition go on, where the value at `at` is followed by access
/// operators and an operator that defines it.
fn defined(tokens: Tokens<'_>, mut at: usize) -> Option<usize> {
    loop {
        match tokens.get(at).map(|t| &t.item) {
            Some(Item::Word(word)) if ACCESS.contains(&word.as_slice()) => {
                at = at.saturating_add(1);
            }
            Some(Item::Word(word)) if DEFINERS.contains(&word.as_slice()) => {
                return Some(at.saturating_add(1));
            }
            _ => return None,
        }
    }
}

/// Where the tokens after a Private dictionary entry go on, where the value at `at` is followed by
/// access operators and `put` (or an abbreviation of it).
///
/// Section 2.4 opens the Private dictionary with `dup /Private <size> dict dup begin`: the
/// dictionary is current and also left on the operand stack, so `/key value put` there stores
/// `value` into the Private dictionary as `def` would. A hybrid font (section 9.2,
/// `issue18548_reduced`) completes its `Subrs` arrays so; section 10.3 names the operator that
/// completes `CharStrings` and `Encoding` and none for `Subrs`.
fn put_into_private(tokens: Tokens<'_>, mut at: usize) -> Option<usize> {
    loop {
        match tokens.get(at).map(|t| &t.item) {
            Some(Item::Word(word)) if ACCESS.contains(&word.as_slice()) => {
                at = at.saturating_add(1);
            }
            Some(Item::Word(word)) if PUTTERS.contains(&word.as_slice()) => {
                return Some(at.saturating_add(1));
            }
            _ => return None,
        }
    }
}

#[path = "type1_conformance/charstrings.rs"]
pub mod charstrings;

#[cfg(test)]
#[path = "type1_conformance_tests.rs"]
mod tests;
