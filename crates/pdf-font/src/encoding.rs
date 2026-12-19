//! The base encodings a PDF font dictionary can name.
//!
//! A simple font maps a one-byte character code to a *glyph name*, and the font program
//! maps that name to an outline. PDF supplies the first half through `/Encoding`: either a
//! base encoding named here, or a dictionary layering `/Differences` over one.
//!
//! # Where these tables come from
//!
//! Both are transcribed from Table D.2 of ISO 32000-2, which is in this repository as
//! `doc/md/ISO_32000-2_sponsored_EC3.md`, together with that table's notes — which carry
//! assignments the table body does not show, and which are the entries most easily got
//! wrong.
//!
//! They are deliberately *not* copies of the platform encodings they are named after.
//! PDF's `MacRomanEncoding` omits the mathematical and symbol glyphs of Mac OS Roman, and
//! keeps code 219 as `currency` where Apple later reassigned it to the euro. Transcribing
//! the platform tables instead would map real documents to real — but wrong — glyphs,
//! which is the silent failure this crate exists to avoid.
//!
//! `StandardEncoding` is not transcribed at all. It is the same table as the CFF
//! specification's standard encoding, which `read-fonts` already carries and which this
//! module defers to, because one table is easier to keep right than two.
//!
//! `MacExpertEncoding` is Table D.4, transcribed the same way and cross-checked twice: the
//! markdown conversion and `pdftotext -layout` over `doc/ISO_32000-2_sponsored_EC3.pdf` agree
//! on all 165 assignments and neither has a code the other lacks. That check is not a
//! formality — `doc/HANDOVER.md` records that the conversion drops content and that a *table*
//! is where to expect it — and here it came out clean.

use skrifa::raw::ps::encoding::PredefinedEncoding;

/// One of the base encodings a PDF font dictionary can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BaseEncoding {
    /// `StandardEncoding`, which is also the CFF standard encoding.
    Standard,
    /// `WinAnsiEncoding`.
    WinAnsi,
    /// `MacRomanEncoding`.
    MacRoman,
    /// `MacExpertEncoding`, Annex D.4's expert set.
    MacExpert,
}

impl BaseEncoding {
    /// Looks up a base encoding by the name `/Encoding` or `/BaseEncoding` uses.
    ///
    /// Returns `None` for a name with no table here, which since Annex D.4 arrived is every
    /// name outside the three Table 109 and Table 112 permit and the standard encoding's.
    ///
    /// The standard encoding has a table because §9.6.5.1 and §9.6.5.4 fill a font's undefined
    /// codes from it; a font may not *name* it (Table D.1), which is
    /// `glyph_names::PERMITTED_ENCODING_NAMES`'s question and not this one's (ADR 3753).
    #[must_use]
    pub fn by_name(name: &[u8]) -> Option<Self> {
        match name {
            b"StandardEncoding" => Some(Self::Standard),
            b"WinAnsiEncoding" => Some(Self::WinAnsi),
            b"MacRomanEncoding" => Some(Self::MacRoman),
            b"MacExpertEncoding" => Some(Self::MacExpert),
            _ => None,
        }
    }

    /// Returns the glyph name a character code selects.
    ///
    /// An empty name means the code is unencoded, which is not the same as selecting
    /// `.notdef`: an unencoded code has no glyph to look up, so the caller falls back to
    /// the font's own encoding rather than drawing a missing-glyph box.
    #[must_use]
    pub fn glyph_name(self, code: u8) -> &'static str {
        match self {
            // `read-fonts` spells an unencoded code `.notdef`; the tables here spell it as
            // an empty name, and the two must agree at this boundary.
            Self::Standard => match PredefinedEncoding::Standard.name(code) {
                ".notdef" => "",
                name => name,
            },
            // A `u8` cannot index outside a 256-element array.
            Self::WinAnsi => WIN_ANSI[usize::from(code)],
            Self::MacRoman => MAC_ROMAN[usize::from(code)],
            Self::MacExpert => MAC_EXPERT[usize::from(code)],
        }
    }
}

/// The `WinAnsiEncoding` base encoding.
/// 
/// Note 3 of Table D.2 assigns every otherwise unused code above 32 to `bullet`,
/// and notes 5 and 6 add `hyphen` at 173 and `space` at 160 — none of which appear
/// in the table body itself.
#[rustfmt::skip]
static WIN_ANSI: [&str; 256] = [
    "",               "",               "",               "", // 0
    "",               "",               "",               "", // 4
    "",               "",               "",               "", // 8
    "",               "",               "",               "", // 12
    "",               "",               "",               "", // 16
    "",               "",               "",               "", // 20
    "",               "",               "",               "", // 24
    "",               "",               "",               "", // 28
    "space",          "exclam",         "quotedbl",       "numbersign", // 32
    "dollar",         "percent",        "ampersand",      "quotesingle", // 36
    "parenleft",      "parenright",     "asterisk",       "plus", // 40
    "comma",          "hyphen",         "period",         "slash", // 44
    "zero",           "one",            "two",            "three", // 48
    "four",           "five",           "six",            "seven", // 52
    "eight",          "nine",           "colon",          "semicolon", // 56
    "less",           "equal",          "greater",        "question", // 60
    "at",             "A",              "B",              "C", // 64
    "D",              "E",              "F",              "G", // 68
    "H",              "I",              "J",              "K", // 72
    "L",              "M",              "N",              "O", // 76
    "P",              "Q",              "R",              "S", // 80
    "T",              "U",              "V",              "W", // 84
    "X",              "Y",              "Z",              "bracketleft", // 88
    "backslash",      "bracketright",   "asciicircum",    "underscore", // 92
    "grave",          "a",              "b",              "c", // 96
    "d",              "e",              "f",              "g", // 100
    "h",              "i",              "j",              "k", // 104
    "l",              "m",              "n",              "o", // 108
    "p",              "q",              "r",              "s", // 112
    "t",              "u",              "v",              "w", // 116
    "x",              "y",              "z",              "braceleft", // 120
    "bar",            "braceright",     "asciitilde",     "bullet", // 124
    "Euro",           "bullet",         "quotesinglbase", "florin", // 128
    "quotedblbase",   "ellipsis",       "dagger",         "daggerdbl", // 132
    "circumflex",     "perthousand",    "Scaron",         "guilsinglleft", // 136
    "OE",             "bullet",         "Zcaron",         "bullet", // 140
    "bullet",         "quoteleft",      "quoteright",     "quotedblleft", // 144
    "quotedblright",  "bullet",         "endash",         "emdash", // 148
    "tilde",          "trademark",      "scaron",         "guilsinglright", // 152
    "oe",             "bullet",         "zcaron",         "Ydieresis", // 156
    "space",          "exclamdown",     "cent",           "sterling", // 160
    "currency",       "yen",            "brokenbar",      "section", // 164
    "dieresis",       "copyright",      "ordfeminine",    "guillemotleft", // 168
    "logicalnot",     "hyphen",         "registered",     "macron", // 172
    "degree",         "plusminus",      "twosuperior",    "threesuperior", // 176
    "acute",          "mu",             "paragraph",      "periodcentered", // 180
    "cedilla",        "onesuperior",    "ordmasculine",   "guillemotright", // 184
    "onequarter",     "onehalf",        "threequarters",  "questiondown", // 188
    "Agrave",         "Aacute",         "Acircumflex",    "Atilde", // 192
    "Adieresis",      "Aring",          "AE",             "Ccedilla", // 196
    "Egrave",         "Eacute",         "Ecircumflex",    "Edieresis", // 200
    "Igrave",         "Iacute",         "Icircumflex",    "Idieresis", // 204
    "Eth",            "Ntilde",         "Ograve",         "Oacute", // 208
    "Ocircumflex",    "Otilde",         "Odieresis",      "multiply", // 212
    "Oslash",         "Ugrave",         "Uacute",         "Ucircumflex", // 216
    "Udieresis",      "Yacute",         "Thorn",          "germandbls", // 220
    "agrave",         "aacute",         "acircumflex",    "atilde", // 224
    "adieresis",      "aring",          "ae",             "ccedilla", // 228
    "egrave",         "eacute",         "ecircumflex",    "edieresis", // 232
    "igrave",         "iacute",         "icircumflex",    "idieresis", // 236
    "eth",            "ntilde",         "ograve",         "oacute", // 240
    "ocircumflex",    "otilde",         "odieresis",      "divide", // 244
    "oslash",         "ugrave",         "uacute",         "ucircumflex", // 248
    "udieresis",      "yacute",         "thorn",          "ydieresis", // 252
];

/// The `MacRomanEncoding` base encoding.
/// 
/// This is PDF's encoding, not Mac OS Roman: the mathematical and symbol glyphs
/// outside the standard Latin set are deliberately unencoded, and code 219 stays
/// `currency` where Mac OS Roman later reassigned it to the euro (note 1).
/// Note 6 adds `space` at 202.
#[rustfmt::skip]
static MAC_ROMAN: [&str; 256] = [
    "",               "",               "",               "", // 0
    "",               "",               "",               "", // 4
    "",               "",               "",               "", // 8
    "",               "",               "",               "", // 12
    "",               "",               "",               "", // 16
    "",               "",               "",               "", // 20
    "",               "",               "",               "", // 24
    "",               "",               "",               "", // 28
    "space",          "exclam",         "quotedbl",       "numbersign", // 32
    "dollar",         "percent",        "ampersand",      "quotesingle", // 36
    "parenleft",      "parenright",     "asterisk",       "plus", // 40
    "comma",          "hyphen",         "period",         "slash", // 44
    "zero",           "one",            "two",            "three", // 48
    "four",           "five",           "six",            "seven", // 52
    "eight",          "nine",           "colon",          "semicolon", // 56
    "less",           "equal",          "greater",        "question", // 60
    "at",             "A",              "B",              "C", // 64
    "D",              "E",              "F",              "G", // 68
    "H",              "I",              "J",              "K", // 72
    "L",              "M",              "N",              "O", // 76
    "P",              "Q",              "R",              "S", // 80
    "T",              "U",              "V",              "W", // 84
    "X",              "Y",              "Z",              "bracketleft", // 88
    "backslash",      "bracketright",   "asciicircum",    "underscore", // 92
    "grave",          "a",              "b",              "c", // 96
    "d",              "e",              "f",              "g", // 100
    "h",              "i",              "j",              "k", // 104
    "l",              "m",              "n",              "o", // 108
    "p",              "q",              "r",              "s", // 112
    "t",              "u",              "v",              "w", // 116
    "x",              "y",              "z",              "braceleft", // 120
    "bar",            "braceright",     "asciitilde",     "", // 124
    "Adieresis",      "Aring",          "Ccedilla",       "Eacute", // 128
    "Ntilde",         "Odieresis",      "Udieresis",      "aacute", // 132
    "agrave",         "acircumflex",    "adieresis",      "atilde", // 136
    "aring",          "ccedilla",       "eacute",         "egrave", // 140
    "ecircumflex",    "edieresis",      "iacute",         "igrave", // 144
    "icircumflex",    "idieresis",      "ntilde",         "oacute", // 148
    "ograve",         "ocircumflex",    "odieresis",      "otilde", // 152
    "uacute",         "ugrave",         "ucircumflex",    "udieresis", // 156
    "dagger",         "degree",         "cent",           "sterling", // 160
    "section",        "bullet",         "paragraph",      "germandbls", // 164
    "registered",     "copyright",      "trademark",      "acute", // 168
    "dieresis",       "",               "AE",             "Oslash", // 172
    "",               "plusminus",      "",               "", // 176
    "yen",            "mu",             "",               "", // 180
    "",               "",               "",               "ordfeminine", // 184
    "ordmasculine",   "",               "ae",             "oslash", // 188
    "questiondown",   "exclamdown",     "logicalnot",     "", // 192
    "florin",         "",               "",               "guillemotleft", // 196
    "guillemotright", "ellipsis",       "space",          "Agrave", // 200
    "Atilde",         "Otilde",         "OE",             "oe", // 204
    "endash",         "emdash",         "quotedblleft",   "quotedblright", // 208
    "quoteleft",      "quoteright",     "divide",         "", // 212
    "ydieresis",      "Ydieresis",      "fraction",       "currency", // 216
    "guilsinglleft",  "guilsinglright", "fi",             "fl", // 220
    "daggerdbl",      "periodcentered", "quotesinglbase", "quotedblbase", // 224
    "perthousand",    "Acircumflex",    "Ecircumflex",    "Aacute", // 228
    "Edieresis",      "Egrave",         "Iacute",         "Icircumflex", // 232
    "Idieresis",      "Igrave",         "Oacute",         "Ocircumflex", // 236
    "",               "Ograve",         "Uacute",         "Ucircumflex", // 240
    "Ugrave",         "dotlessi",       "circumflex",     "tilde", // 244
    "macron",         "breve",          "dotaccent",      "ring", // 248
    "cedilla",        "hungarumlaut",   "ogonek",         "caron", // 252
];

/// The glyph name a `/Differences` array would use for a character.
///
/// §9.6.5.1 makes an encoding dictionary's `/Differences` an array of "glyph names", and Annex D's
/// tables are written in the same names — so a program that wants a character a base encoding has
/// no code for has to say which glyph it means, by name. This is that step, and it is the only
/// direction §9.6.5 does not state a table for: the annexes go from code to name.
///
/// The Adobe Glyph List answers it, and it is already in this tree — `read-fonts` carries the
/// generated table and [`crate::LoadedFont::text`]'s last resort uses it in the other direction
/// (`name_to_char`, §9.10.2's third method). Nothing is vendored for this.
///
/// A `String` rather than a borrow because the AGL's own API writes into a caller's buffer: the
/// names it computes for characters outside its table are `uniXXXX` forms built on the spot.
#[must_use]
pub fn glyph_name(character: char) -> Option<String> {
    let mut buffer = [0u8; 32];
    read_fonts::ps::agl::char_to_name(character, &mut buffer).map(str::to_owned)
}

/// The character a glyph name stands for, by the Adobe Glyph List.
///
/// §9.10.2's second method in one call: "that name can be looked up in the Adobe Glyph List and
/// Adobe Glyph List for New Fonts to obtain the corresponding Unicode value". `read-fonts` holds
/// both tables and the `uniXXXX` and `uXXXX` forms with them, so nothing is vendored here.
///
/// Public because §9.6.5's simple fonts are not the only place a name is selected by a code:
/// §9.6.4's Type 3 glyph selection is a name too, and its module has no `LoadedFont` to ask.
#[must_use]
pub fn character_for(name: &str) -> Option<char> {
    read_fonts::ps::agl::name_to_char(name)
}

/// The *characters* a glyph name stands for, by the Adobe Glyph List's own algorithm.
///
/// §9.10.2's second method names two lists — "the Adobe Glyph List **and Adobe Glyph List for New
/// Fonts**" — and the second brings a convention with it that a one-character lookup cannot
/// express: a name may be *composed*, it may carry a variant suffix, and one name may stand for
/// several characters.
///
/// ```text
/// f_f_i           → "ffi"    three components, each a name the list knows
/// oacute.sc       → "ó"      the small-capital variant of a name the list knows
/// dalethatafpatah → "דֲ"     one row of the list, two Unicode scalar values
/// uni00420043     → "BC"     one `uni` component, two groups of four digits
/// ```
///
/// So the algorithm is the Adobe Glyph List Specification's (version 2.9, section 2), in four
/// steps: drop everything from the first period, split on underscores, map each component to a
/// *string*, and concatenate the strings. A component is mapped by the first of three rules that
/// holds — a row of the list, which may hold several scalar values; `uni` followed by groups of
/// four uppercase hexadecimal digits, each outside the surrogates; `u` followed by four to six,
/// one scalar value outside the surrogates — and **a component no rule maps contributes the empty
/// string**, which is the specification's own step and not a choice: `A_notaglyph` is `A`
/// (ADR 2970). The first rule of that section, the ITC Zapf Dingbats list for a font named
/// `ZapfDingbats`, needs the font; [`SymbolicEncoding::character_for`] is that rule, asked by
/// the caller that has one.
///
/// `None` where the concatenation is empty — a name of no component the rules map, `.notdef`
/// and the empty name among them — so a caller falls through to the clause's next method
/// rather than reading an empty string as the text a glyph shows.
///
/// **A suffix is dropped rather than read**, and that is the specification's own instruction:
/// the part after the period names a *variant* — `.sc` for small capitals, `.alt` for an
/// alternate — and the variant of a character is that character. It is the same reading ADR 0050
/// gave the suffix in the other direction, where a program's own name for a glyph keeps it.
///
/// `issue15516_reduced.pdf` is the corpus witness: a Minion subset whose eight codes are
/// `/f_f_i`, `/f_i`, `/f_f_l`, `/f_f`, `/f_l`, `/f_t`, `/T_h` and `/f_h`, none of which reads
/// back as anything without this.
#[must_use]
pub fn text_for(name: &str) -> Option<String> {
    // not a repair: a split always yields a first piece, so the fallback is never taken.
    let stem = name.split('.').next().unwrap_or(name);
    // The common case is one component and a name the list knows as one character, which is
    // every ordinary encoding: answered without splitting or allocating.
    if !stem.contains('_')
        && !stem.starts_with("uni")
        && let Some(character) = character_for(stem)
    {
        return Some(character.to_string());
    }
    let mut out = String::new();
    for component in stem.split('_') {
        push_component(component, &mut out);
    }
    (!out.is_empty()).then_some(out)
}

/// One component's string, by the Adobe Glyph List Specification's step 3, pushed onto `out`;
/// nothing where no rule maps it.
///
/// The `uni` rule is read here rather than by `read_fonts::ps::agl::name_to_chars`, because that
/// function stops at the first group naming a surrogate and keeps the groups before it, where the
/// specification's condition is on *every* group: "if each group of four digits represents a
/// value in the ranges 0000 through D7FF or E000 through FFFF". A `uni` component failing it is
/// not of the `u` rule's shape either (`n` is not a hexadecimal digit), so it maps to nothing.
fn push_component(component: &str, out: &mut String) {
    let uppercase_hex = |digits: &str| {
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
    };
    if let Some(digits) = component.strip_prefix("uni")
        && !digits.is_empty()
        && digits.len() % 4 == 0
        && uppercase_hex(digits)
    {
        let scalars: Option<String> = digits
            .as_bytes()
            .chunks(4)
            .map(|group| {
                std::str::from_utf8(group)
                    // not a repair: a glyph name that is not `uniXXXX` is an
                    // ordinary name, not a departure.
                    .ok()
                    .and_then(|group| u32::from_str_radix(group, 16).ok())
                    .and_then(char::from_u32)
            })
            .collect();
        if let Some(scalars) = scalars {
            out.push_str(&scalars);
        }
        return;
    }
    // A row of the list, one scalar value or several, or the `u` form: `name_to_chars` asks the
    // list's single and several-character tables and then the `u` rule, in the specification's
    // order, and yields nothing for a component none of them holds.
    out.extend(read_fonts::ps::agl::name_to_chars(component));
}

/// Whether a glyph name is a row of the Adobe Glyph List itself, the list's 2002 table.
///
/// Narrower than [`text_for`], on purpose, and for a reader that asks a different question:
/// `text_for` answers what text a name *stands for*, by the Adobe Glyph List Specification's
/// algorithm, which also derives a value for a `uniXXXX` or `uXXXX` name, for a `_` ligature and
/// for a name with a `.suffix`. ISO 19005-2 section 6.2.11.6 and section 6.2.11.7.2, and ISO
/// 19005-4 section 6.2.10.6, ask instead whether a name is *listed* in the Adobe Glyph List, a
/// document both parts reference normatively by its date, 20 September 2002 (table version 2.0).
/// Every row of that table is a name of letters and digits alone, and none has the `uni` or `u`
/// shape the algorithm derives from — so a name of any other shape is not a row, and the derived
/// shapes are set aside before the table is asked.
///
/// The table is the one `read-fonts` compiles in, and it is that list: its single-character
/// rows answer `name_to_char` and its 81 rows of several characters answer `name_to_chars`, and
/// the two together hold the 4 281 rows of the 2002 table and no other name (`doc/adr/2540`
/// records the comparison). Nothing is vendored for this.
#[must_use]
pub fn is_listed(name: &str) -> bool {
    has_the_shape_of_a_row(name) && read_fonts::ps::agl::name_to_chars(name).next().is_some()
}

/// The character a glyph name stands for when it is a single-character row of the Adobe Glyph
/// List, and `None` for every other name.
///
/// [`is_listed`] less the list's 81 rows of several characters, and answering the character
/// rather than the membership, so a reader that wants both pays for one lookup. A name of a row's
/// shape — letters and digits, neither derived form — has nothing for `name_to_char` to strip or
/// derive, so its answer can only be the single-character table's; ADR 8886 states the
/// equivalence and the reader it is for (§9.6.5.4's (3, 1) route in `truetype.rs`).
#[must_use]
pub fn listed_character(name: &str) -> Option<char> {
    has_the_shape_of_a_row(name)
        .then(|| read_fonts::ps::agl::name_to_char(name))
        .flatten()
}

/// Whether a name could be a row of the 2002 table: letters and digits alone, and not one of the
/// two shapes the specification derives a value from.
fn has_the_shape_of_a_row(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && !derived_by_the_algorithm(name)
}

/// Whether a name has one of the two shapes the Adobe Glyph List Specification derives a value
/// from rather than lists: `uni` and groups of four hexadecimal digits, or `u` and four to six.
fn derived_by_the_algorithm(name: &str) -> bool {
    let hex = |digits: &str| digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    let grouped = name
        .strip_prefix("uni")
        .is_some_and(|digits| !digits.is_empty() && digits.len() % 4 == 0 && hex(digits));
    grouped
        || name
            .strip_prefix('u')
            .is_some_and(|digits| (4..=6).contains(&digits.len()) && hex(digits))
}

/// Returns the Mac OS Roman code a glyph name occupies, if it occupies one.
///
/// This is the reverse of the encoding §9.6.5.4 calls "the standard Roman encoding that is
/// used on Mac OS", which it needs in exactly one place: a `TrueType` font with a (1, 0)
/// `cmap` subtable is addressed by *code*, so a glyph name has to be turned back into one.
///
/// It is not [`BaseEncoding::MacRoman`]. Table 113 lists the 16 codes where the two differ
/// — 15 mathematical and symbol glyphs PDF leaves unencoded, and code 219, which is
/// `currency` in PDF's table and `Euro` here. Using PDF's table instead would reach no
/// glyph for those 16 names, which is a smaller error than reaching the wrong one but is
/// still an error.
///
/// The lowest code wins where a name appears twice, which is what makes `space` resolve to
/// 32 rather than to the non-breaking space at 202.
#[must_use]
pub fn mac_os_roman_code(name: &str) -> Option<u8> {
    if let Some((code, _)) = MAC_OS_ROMAN_ADDITIONS
        .iter()
        .find(|(_, added)| *added == name)
    {
        return Some(*code);
    }
    // Code 219 is `currency` in PDF's MacRomanEncoding and `Euro` in Mac OS Roman, so the
    // name it holds in the table below no longer names this code.
    if name == "currency" {
        return None;
    }
    (0..=u8::MAX).find(|code| MAC_ROMAN[usize::from(*code)] == name)
}

/// The entries Table 113 adds to `MacRomanEncoding` to make Mac OS Roman.
///
/// Transcribed from Table 113 of ISO 32000-2. `Euro` at 219 is the one *replacement* —
/// every other entry fills a code PDF's table leaves unencoded — which is why
/// [`mac_os_roman_code`] has to refuse `currency` separately.
static MAC_OS_ROMAN_ADDITIONS: [(u8, &str); 16] = [
    (173, "notequal"),
    (176, "infinity"),
    (178, "lessequal"),
    (179, "greaterequal"),
    (182, "partialdiff"),
    (183, "summation"),
    (184, "product"),
    (185, "pi"),
    (186, "integral"),
    (189, "Omega"),
    (195, "radical"),
    (197, "approxequal"),
    (198, "Delta"),
    (215, "lozenge"),
    (219, "Euro"),
    (240, "apple"),
];

/// The built-in encoding of a standard-14 font that has no Latin character set.
///
/// `Symbol` and `ZapfDingbats` are the two symbolic fonts among the standard 14. Neither
/// can be addressed by a base encoding — their glyphs are not Latin letters and the names
/// in Table D.2 do not reach them — so each carries its own encoding, and these are it.
///
/// A `/Differences` array still applies on top, which is why this is a table rather than
/// something the substitute font resolves internally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolicEncoding {
    /// The `Symbol` font's encoding.
    Symbol,
    /// The `ZapfDingbats` font's encoding.
    ZapfDingbats,
}

impl SymbolicEncoding {
    /// Returns the glyph name a character code selects, empty when unencoded.
    #[must_use]
    pub fn glyph_name(self, code: u8) -> &'static str {
        // A `u8` cannot index outside a 256-element array.
        match self {
            Self::Symbol => SYMBOL[usize::from(code)],
            Self::ZapfDingbats => ZAPF_DINGBATS[usize::from(code)],
        }
    }

    /// Returns the character this font's own set gives a glyph name, where the annex states one.
    ///
    /// **Only `ZapfDingbats` answers**, and the asymmetry is the standard's rather than this
    /// crate's: Table D.5's names are `alpha`, `universal`, `weierstrass` — names the Adobe Glyph
    /// List holds, so §9.10.2's second method already answers for `Symbol` and this would be a
    /// second route to the same character. Table D.6's are `a1`, `a192`, which that list does not
    /// hold at all; `ZAPF_DINGBATS_CHARACTERS` is the reading of why the annex answers instead.
    ///
    /// Keyed by **name** so that a `/Differences` array rearranging this font's own glyphs is
    /// followed — §9.6.5.1 lets one override any built-in encoding — while a name that is not one
    /// of this set's answers `None`. The lookup walks the encoding beside it rather than holding a
    /// second table keyed the other way, which is what keeps the two from drifting apart.
    #[must_use]
    pub fn character_for(self, name: &str) -> Option<char> {
        if self != Self::ZapfDingbats || name.is_empty() {
            return None;
        }
        let code = ZAPF_DINGBATS.iter().position(|known| *known == name)?;
        ZAPF_DINGBATS_CHARACTERS[code]
    }
}

/// The `MacExpertEncoding` base encoding — Annex D.4's Table D.4.
///
/// **165 of the 256 codes are assigned and the rest are unencoded**, which is a much sparser
/// table than the Latin ones and is the character of the set: D.4 describes "the "expert"
/// character set, which contains additional characters useful for sophisticated typography,
/// such as small capitals, ligatures, and fractions". Nothing in it is a letter of the alphabet,
/// so a code falling back to a Latin table would draw a plausible glyph that says something
/// else — which is why this crate refused the encoding rather than substituting for it until
/// the table was transcribed.
///
/// The annex adds one sentence worth keeping beside the table, because it bounds what having
/// this table buys: "\[t]he built-in encoding in an expert font program can be different from
/// `MacExpertEncoding`", and §9.6.5.1's rules about which encoding wins are where that is
/// answered rather than here.
#[rustfmt::skip]
static MAC_EXPERT: [&str; 256] = [
    "",                     "",                     "",                     "", // 0
    "",                     "",                     "",                     "", // 4
    "",                     "",                     "",                     "", // 8
    "",                     "",                     "",                     "", // 12
    "",                     "",                     "",                     "", // 16
    "",                     "",                     "",                     "", // 20
    "",                     "",                     "",                     "", // 24
    "",                     "",                     "",                     "", // 28
    "space",                "exclamsmall",          "Hungarumlautsmall",    "centoldstyle", // 32
    "dollaroldstyle",       "dollarsuperior",       "ampersandsmall",       "Acutesmall", // 36
    "parenleftsuperior",    "parenrightsuperior",   "twodotenleader",       "onedotenleader", // 40
    "comma",                "hyphen",               "period",               "fraction", // 44
    "zerooldstyle",         "oneoldstyle",          "twooldstyle",          "threeoldstyle", // 48
    "fouroldstyle",         "fiveoldstyle",         "sixoldstyle",          "sevenoldstyle", // 52
    "eightoldstyle",        "nineoldstyle",         "colon",                "semicolon", // 56
    "",                     "threequartersemdash",  "",                     "questionsmall", // 60
    "",                     "",                     "",                     "", // 64
    "Ethsmall",             "",                     "",                     "onequarter", // 68
    "onehalf",              "threequarters",        "oneeighth",            "threeeighths", // 72
    "fiveeighths",          "seveneighths",         "onethird",             "twothirds", // 76
    "",                     "",                     "",                     "", // 80
    "",                     "",                     "ff",                   "fi", // 84
    "fl",                   "ffi",                  "ffl",                  "parenleftinferior", // 88
    "",                     "parenrightinferior",   "Circumflexsmall",      "hypheninferior", // 92
    "Gravesmall",           "Asmall",               "Bsmall",               "Csmall", // 96
    "Dsmall",               "Esmall",               "Fsmall",               "Gsmall", // 100
    "Hsmall",               "Ismall",               "Jsmall",               "Ksmall", // 104
    "Lsmall",               "Msmall",               "Nsmall",               "Osmall", // 108
    "Psmall",               "Qsmall",               "Rsmall",               "Ssmall", // 112
    "Tsmall",               "Usmall",               "Vsmall",               "Wsmall", // 116
    "Xsmall",               "Ysmall",               "Zsmall",               "colonmonetary", // 120
    "onefitted",            "rupiah",               "Tildesmall",           "", // 124
    "",                     "asuperior",            "centsuperior",         "", // 128
    "",                     "",                     "",                     "Aacutesmall", // 132
    "Agravesmall",          "Acircumflexsmall",     "Adieresissmall",       "Atildesmall", // 136
    "Aringsmall",           "Ccedillasmall",        "Eacutesmall",          "Egravesmall", // 140
    "Ecircumflexsmall",     "Edieresissmall",       "Iacutesmall",          "Igravesmall", // 144
    "Icircumflexsmall",     "Idieresissmall",       "Ntildesmall",          "Oacutesmall", // 148
    "Ogravesmall",          "Ocircumflexsmall",     "Odieresissmall",       "Otildesmall", // 152
    "Uacutesmall",          "Ugravesmall",          "Ucircumflexsmall",     "Udieresissmall", // 156
    "",                     "eightsuperior",        "fourinferior",         "threeinferior", // 160
    "sixinferior",          "eightinferior",        "seveninferior",        "Scaronsmall", // 164
    "",                     "centinferior",         "twoinferior",          "", // 168
    "Dieresissmall",        "",                     "Caronsmall",           "osuperior", // 172
    "fiveinferior",         "",                     "commainferior",        "periodinferior", // 176
    "Yacutesmall",          "",                     "dollarinferior",       "", // 180
    "",                     "Thornsmall",           "",                     "nineinferior", // 184
    "zeroinferior",         "Zcaronsmall",          "AEsmall",              "Oslashsmall", // 188
    "questiondownsmall",    "oneinferior",          "Lslashsmall",          "", // 192
    "",                     "",                     "",                     "", // 196
    "",                     "Cedillasmall",         "",                     "", // 200
    "",                     "",                     "",                     "OEsmall", // 204
    "figuredash",           "hyphensuperior",       "",                     "", // 208
    "",                     "",                     "exclamdownsmall",      "", // 212
    "Ydieresissmall",       "",                     "onesuperior",          "twosuperior", // 216
    "threesuperior",        "foursuperior",         "fivesuperior",         "sixsuperior", // 220
    "sevensuperior",        "ninesuperior",         "zerosuperior",         "", // 224
    "esuperior",            "rsuperior",            "tsuperior",            "", // 228
    "",                     "isuperior",            "ssuperior",            "dsuperior", // 232
    "",                     "",                     "",                     "", // 236
    "",                     "lsuperior",            "Ogoneksmall",          "Brevesmall", // 240
    "Macronsmall",          "bsuperior",            "nsuperior",            "msuperior", // 244
    "commasuperior",        "periodsuperior",       "Dotaccentsmall",       "Ringsmall", // 248
    "",                     "",                     "",                     "", // 252
];

/// The built-in encoding of the standard-14 `Symbol` font.
/// 
/// Transcribed from Table D.5 of ISO 32000-2. `Symbol` is symbolic: it has no
/// Latin base encoding, so this table *is* its encoding.
#[rustfmt::skip]
static SYMBOL: [&str; 256] = [
    "",               "",               "",               "", // 0
    "",               "",               "",               "", // 4
    "",               "",               "",               "", // 8
    "",               "",               "",               "", // 12
    "",               "",               "",               "", // 16
    "",               "",               "",               "", // 20
    "",               "",               "",               "", // 24
    "",               "",               "",               "", // 28
    "space",          "exclam",         "universal",      "numbersign", // 32
    "existential",    "percent",        "ampersand",      "suchthat", // 36
    "parenleft",      "parenright",     "asteriskmath",   "plus", // 40
    "comma",          "minus",          "period",         "slash", // 44
    "zero",           "one",            "two",            "three", // 48
    "four",           "five",           "six",            "seven", // 52
    "eight",          "nine",           "colon",          "semicolon", // 56
    "less",           "equal",          "greater",        "question", // 60
    "congruent",      "Alpha",          "Beta",           "Chi", // 64
    "Delta",          "Epsilon",        "Phi",            "Gamma", // 68
    "Eta",            "Iota",           "theta1",         "Kappa", // 72
    "Lambda",         "Mu",             "Nu",             "Omicron", // 76
    "Pi",             "Theta",          "Rho",            "Sigma", // 80
    "Tau",            "Upsilon",        "sigma1",         "Omega", // 84
    "Xi",             "Psi",            "Zeta",           "bracketleft", // 88
    "therefore",      "bracketright",   "perpendicular",  "underscore", // 92
    "radicalex",      "alpha",          "beta",           "chi", // 96
    "delta",          "epsilon",        "phi",            "gamma", // 100
    "eta",            "iota",           "phi1",           "kappa", // 104
    "lambda",         "mu",             "nu",             "omicron", // 108
    "pi",             "theta",          "rho",            "sigma", // 112
    "tau",            "upsilon",        "omega1",         "omega", // 116
    "xi",             "psi",            "zeta",           "braceleft", // 120
    "bar",            "braceright",     "similar",        "", // 124
    "",               "",               "",               "", // 128
    "",               "",               "",               "", // 132
    "",               "",               "",               "", // 136
    "",               "",               "",               "", // 140
    "",               "",               "",               "", // 144
    "",               "",               "",               "", // 148
    "",               "",               "",               "", // 152
    "",               "",               "",               "", // 156
    "Euro",           "Upsilon1",       "minute",         "lessequal", // 160
    "fraction",       "infinity",       "florin",         "club", // 164
    "diamond",        "heart",          "spade",          "arrowboth", // 168
    "arrowleft",      "arrowup",        "arrowright",     "arrowdown", // 172
    "degree",         "plusminus",      "second",         "greaterequal", // 176
    "multiply",       "proportional",   "partialdiff",    "bullet", // 180
    "divide",         "notequal",       "equivalence",    "approxequal", // 184
    "ellipsis",       "arrowvertex",    "arrowhorizex",   "carriagereturn", // 188
    "aleph",          "Ifraktur",       "Rfraktur",       "weierstrass", // 192
    "circlemultiply", "circleplus",     "emptyset",       "intersection", // 196
    "union",          "propersuperset", "reflexsuperset", "notsubset", // 200
    "propersubset",   "reflexsubset",   "element",        "notelement", // 204
    "angle",          "gradient",       "registerserif",  "copyrightserif", // 208
    "trademarkserif", "product",        "radical",        "dotmath", // 212
    "logicalnot",     "logicaland",     "logicalor",      "arrowdblboth", // 216
    "arrowdblleft",   "arrowdblup",     "arrowdblright",  "arrowdbldown", // 220
    "lozenge",        "angleleft",      "registersans",   "copyrightsans", // 224
    "trademarksans",  "summation",      "parenlefttp",    "parenleftex", // 228
    "parenleftbt",    "bracketlefttp",  "bracketleftex",  "bracketleftbt", // 232
    "bracelefttp",    "braceleftmid",   "braceleftbt",    "braceex", // 236
    "",               "angleright",     "integral",       "integraltp", // 240
    "integralex",     "integralbt",     "parenrighttp",   "parenrightex", // 244
    "parenrightbt",   "bracketrighttp", "bracketrightex", "bracketrightbt", // 248
    "bracerighttp",   "bracerightmid",  "bracerightbt",   "", // 252
];

/// The built-in encoding of the standard-14 `ZapfDingbats` font.
/// 
/// Transcribed from Table D.6 of ISO 32000-2. The glyph names are positional
/// (`a1`, `a2`, ...) rather than descriptive, which is why they carry no meaning
/// to read.
#[rustfmt::skip]
static ZAPF_DINGBATS: [&str; 256] = [
    "",               "",               "",               "", // 0
    "",               "",               "",               "", // 4
    "",               "",               "",               "", // 8
    "",               "",               "",               "", // 12
    "",               "",               "",               "", // 16
    "",               "",               "",               "", // 20
    "",               "",               "",               "", // 24
    "",               "",               "",               "", // 28
    "space",          "a1",             "a2",             "a202", // 32
    "a3",             "a4",             "a5",             "a119", // 36
    "a118",           "a117",           "a11",            "a12", // 40
    "a13",            "a14",            "a15",            "a16", // 44
    "a105",           "a17",            "a18",            "a19", // 48
    "a20",            "a21",            "a22",            "a23", // 52
    "a24",            "a25",            "a26",            "a27", // 56
    "a28",            "a6",             "a7",             "a8", // 60
    "a9",             "a10",            "a29",            "a30", // 64
    "a31",            "a32",            "a33",            "a34", // 68
    "a35",            "a36",            "a37",            "a38", // 72
    "a39",            "a40",            "a41",            "a42", // 76
    "a43",            "a44",            "a45",            "a46", // 80
    "a47",            "a48",            "a49",            "a50", // 84
    "a51",            "a52",            "a53",            "a54", // 88
    "a55",            "a56",            "a57",            "a58", // 92
    "a59",            "a60",            "a61",            "a62", // 96
    "a63",            "a64",            "a65",            "a66", // 100
    "a67",            "a68",            "a69",            "a70", // 104
    "a71",            "a72",            "a73",            "a74", // 108
    "a203",           "a75",            "a204",           "a76", // 112
    "a77",            "a78",            "a79",            "a81", // 116
    "a82",            "a83",            "a84",            "a97", // 120
    "a98",            "a99",            "a100",           "", // 124
    "",               "",               "",               "", // 128
    "",               "",               "",               "", // 132
    "",               "",               "",               "", // 136
    "",               "",               "",               "", // 140
    "",               "",               "",               "", // 144
    "",               "",               "",               "", // 148
    "",               "",               "",               "", // 152
    "",               "",               "",               "", // 156
    "",               "a101",           "a102",           "a103", // 160
    "a104",           "a106",           "a107",           "a108", // 164
    "a112",           "a111",           "a110",           "a109", // 168
    "a120",           "a121",           "a122",           "a123", // 172
    "a124",           "a125",           "a126",           "a127", // 176
    "a128",           "a129",           "a130",           "a131", // 180
    "a132",           "a133",           "a134",           "a135", // 184
    "a136",           "a137",           "a138",           "a139", // 188
    "a140",           "a141",           "a142",           "a143", // 192
    "a144",           "a145",           "a146",           "a147", // 196
    "a148",           "a149",           "a150",           "a151", // 200
    "a152",           "a153",           "a154",           "a155", // 204
    "a156",           "a157",           "a158",           "a159", // 208
    "a160",           "a161",           "a163",           "a164", // 212
    "a196",           "a165",           "a192",           "a166", // 216
    "a167",           "a168",           "a169",           "a170", // 220
    "a171",           "a172",           "a173",           "a162", // 224
    "a174",           "a175",           "a176",           "a177", // 228
    "a178",           "a179",           "a193",           "a180", // 232
    "a199",           "a181",           "a200",           "a182", // 236
    "",               "a201",           "a183",           "a184", // 240
    "a197",           "a185",           "a194",           "a198", // 244
    "a186",           "a195",           "a187",           "a188", // 248
    "a189",           "a190",           "a191",           "", // 252
];

/// The character each `ZapfDingbats` code stands for — the `CHAR` column of the same Table D.6.
///
/// **Why a table of characters exists here at all, when §9.10.2 sends a reader to the Adobe Glyph
/// List.** The list does not hold `a1`, and Annex D.1 says why in one sentence — "\[t]he characters
/// for `ZapfDingbats` are ordered by code instead of by name, since the names in that font are
/// meaningless" — so the name is not the route and never was. The route the standard states is
/// this table: D.1 opens "\[t]his annex lists the character sets and encodings that shall be
/// predefined in any PDF processor", §9.6.5.1 says the two symbolic standard-14 fonts are the ones
/// "whose encodings **and character sets** are documented in Annex D", and Table D.6 prints, for
/// every code, the character beside the name. A processor that predefines this set predefines what
/// each of its codes represents, which is the question §9.10.2 asks. ADR 0318 has the reading, and
/// the reason it is keyed by **code within this font's own encoding** rather than by name: a name
/// like `a192` is also what pdfTeX calls the glyph for code 192 of a completely different font, and
/// reading *that* as a dingbat is the mistake this table's key is chosen to make impossible.
///
/// Transcribed from ISO 32000-2 Table D.6, whose `CHAR` column ISO typeset in a Unicode text font
/// rather than in `ZapfDingbats` itself — checked against the file's own fonts, so the characters
/// here are the standard's own and not a rendering of a glyph.
#[rustfmt::skip]
static ZAPF_DINGBATS_CHARACTERS: [Option<char>; 256] = [
    None,            None,            None,            None, // 0
    None,            None,            None,            None, // 4
    None,            None,            None,            None, // 8
    None,            None,            None,            None, // 12
    None,            None,            None,            None, // 16
    None,            None,            None,            None, // 20
    None,            None,            None,            None, // 24
    None,            None,            None,            None, // 28
    Some(' '),       Some('✁'),       Some('✂'),       Some('✃'), // 32
    Some('✄'),       Some('☎'),       Some('✆'),       Some('✇'), // 36
    Some('✈'),       Some('✉'),       Some('☛'),       Some('☞'), // 40
    Some('✌'),       Some('✍'),       Some('✎'),       Some('✏'), // 44
    Some('✐'),       Some('✑'),       Some('✒'),       Some('✓'), // 48
    Some('✔'),       Some('✕'),       Some('✖'),       Some('✗'), // 52
    Some('✘'),       Some('✙'),       Some('✚'),       Some('✛'), // 56
    Some('✜'),       Some('✝'),       Some('✞'),       Some('✟'), // 60
    Some('✠'),       Some('✡'),       Some('✢'),       Some('✣'), // 64
    Some('✤'),       Some('✥'),       Some('✦'),       Some('✧'), // 68
    Some('★'),       Some('✩'),       Some('✪'),       Some('✫'), // 72
    Some('✬'),       Some('✭'),       Some('✮'),       Some('✯'), // 76
    Some('✰'),       Some('✱'),       Some('✲'),       Some('✳'), // 80
    Some('✴'),       Some('✵'),       Some('✶'),       Some('✷'), // 84
    Some('✸'),       Some('✹'),       Some('✺'),       Some('✻'), // 88
    Some('✼'),       Some('✽'),       Some('✾'),       Some('✿'), // 92
    Some('❀'),       Some('❁'),       Some('❂'),       Some('❃'), // 96
    Some('❄'),       Some('❅'),       Some('❆'),       Some('❇'), // 100
    Some('❈'),       Some('❉'),       Some('❊'),       Some('❋'), // 104
    Some('●'),       Some('❍'),       Some('■'),       Some('❏'), // 108
    Some('❐'),       Some('❑'),       Some('❒'),       Some('▲'), // 112
    Some('▼'),       Some('◆'),       Some('❖'),       Some('◗'), // 116
    Some('❘'),       Some('❙'),       Some('❚'),       Some('❛'), // 120
    Some('❜'),       Some('❝'),       Some('❞'),       None, // 124
    None,            None,            None,            None, // 128
    None,            None,            None,            None, // 132
    None,            None,            None,            None, // 136
    None,            None,            None,            None, // 140
    None,            None,            None,            None, // 144
    None,            None,            None,            None, // 148
    None,            None,            None,            None, // 152
    None,            None,            None,            None, // 156
    None,            Some('❡'),       Some('❢'),       Some('❣'), // 160
    Some('❤'),       Some('❥'),       Some('❦'),       Some('❧'), // 164
    Some('♣'),       Some('♦'),       Some('♥'),       Some('♠'), // 168
    Some('①'),       Some('②'),       Some('③'),       Some('④'), // 172
    Some('⑤'),       Some('⑥'),       Some('⑦'),       Some('⑧'), // 176
    Some('⑨'),       Some('⑩'),       Some('❶'),       Some('❷'), // 180
    Some('❸'),       Some('❹'),       Some('❺'),       Some('❻'), // 184
    Some('❼'),       Some('❽'),       Some('❾'),       Some('❿'), // 188
    Some('➀'),       Some('➁'),       Some('➂'),       Some('➃'), // 192
    Some('➄'),       Some('➅'),       Some('➆'),       Some('➇'), // 196
    Some('➈'),       Some('➉'),       Some('➊'),       Some('➋'), // 200
    Some('➌'),       Some('➍'),       Some('➎'),       Some('➏'), // 204
    Some('➐'),       Some('➑'),       Some('➒'),       Some('➓'), // 208
    Some('➔'),       Some('→'),       Some('↔'),       Some('↕'), // 212
    Some('➘'),       Some('➙'),       Some('➚'),       Some('➛'), // 216
    Some('➜'),       Some('➝'),       Some('➞'),       Some('➟'), // 220
    Some('➠'),       Some('➡'),       Some('➢'),       Some('➣'), // 224
    Some('➤'),       Some('➥'),       Some('➦'),       Some('➧'), // 228
    Some('➨'),       Some('➩'),       Some('➪'),       Some('➫'), // 232
    Some('➬'),       Some('➭'),       Some('➮'),       Some('➯'), // 236
    None,            Some('➱'),       Some('➲'),       Some('➳'), // 240
    Some('➴'),       Some('➵'),       Some('➶'),       Some('➷'), // 244
    Some('➸'),       Some('➹'),       Some('➺'),       Some('➻'), // 248
    Some('➼'),       Some('➽'),       Some('➾'),       None, // 252
];

#[cfg(test)]
mod tests {
    use super::{
        BaseEncoding, MAC_ROMAN, SymbolicEncoding, WIN_ANSI, ZAPF_DINGBATS,
        ZAPF_DINGBATS_CHARACTERS,
    };
    use skrifa::raw::ps::string::STANDARD_STRINGS;

    #[test]
    fn listed_character_answers_every_single_character_row_is_listed_holds_and_no_other_name() {
        // ADR 8886's equivalence, over every name the base encodings, the CFF standard strings
        // and Mac OS Roman's additions spell, with the derived, ligature and variant shapes the
        // previous test sets aside: a name `listed_character` answers is one `is_listed` holds,
        // with `name_to_char`'s character, and a name `is_listed` holds that it does not answer
        // is one of the rows of several characters.
        let names = WIN_ANSI
            .iter()
            .chain(MAC_ROMAN.iter())
            .copied()
            .chain(STANDARD_STRINGS.iter().copied())
            .chain(super::MAC_OS_ROMAN_ADDITIONS.iter().map(|(_, name)| *name))
            .chain([
                "dalethatafpatah",
                "uni0042",
                "u1F600",
                "f_f_i",
                "A.sc",
                "union",
                "notaname",
            ]);
        let mut answered = 0_usize;
        for name in names {
            let several = read_fonts::ps::agl::name_to_chars(name).nth(1).is_some();
            match super::listed_character(name) {
                Some(character) => {
                    answered += 1;
                    assert!(
                        super::is_listed(name),
                        "{name} is answered, so it is listed"
                    );
                    assert_eq!(
                        read_fonts::ps::agl::name_to_char(name),
                        Some(character),
                        "{name}"
                    );
                }
                None => assert!(
                    !super::is_listed(name) || several,
                    "{name} is listed with one character but not answered"
                ),
            }
        }
        assert!(answered > 300, "the sweep reached the list: {answered}");
        assert_eq!(super::listed_character("dalethatafpatah"), None);
        assert!(super::is_listed("dalethatafpatah"));
    }

    #[test]
    fn a_name_is_listed_only_where_the_2002_table_has_its_row() {
        // Rows of the table: a letter, `u` itself and a word that begins `uni` (`union` is U+222A), and
        // one of the 81 rows that stand for several characters, which a one-character lookup
        // alone would have called unlisted.
        for name in ["A", "u", "union", "dalethatafpatah", "afii57664"] {
            assert!(super::is_listed(name), "{name} is a row of the list");
        }
        // Names the specification's algorithm derives a value for, and the list does not hold:
        // `issue6961`'s `uni0042` among them, then a ligature and a variant. `text_for` derives each of them,
        // the two-character `uni` form too, which the list does not hold either.
        for name in [
            "uni0042",
            "uni00420043",
            "u1F600",
            "f_f_i",
            "A.sc",
            "",
            "uni",
            "notaname",
        ] {
            assert!(!super::is_listed(name), "{name} is not a row of the list");
            let derivable = super::text_for(name).is_some();
            assert_eq!(
                derivable,
                !["", "uni", "notaname"].contains(&name),
                "and text_for, the wider reading, derives {name} or not as expected"
            );
        }
    }

    /// Every glyph name in these tables must be one the CFF specification also knows.
    ///
    /// This is the check that makes the tables trustworthy. They were extracted from
    /// ISO 32000-2 Table D.2; `STANDARD_STRINGS` comes from Adobe's CFF specification by
    /// way of `read-fonts`. The two documents are independent, so a transcription slip, a
    /// stray token picked up from the table's page furniture, or a misspelling has to
    /// survive both to get through here.
    ///
    /// `Euro` is the one legitimate exception, and Table D.2 note 1 says why: it was added
    /// to the Adobe standard Latin set in PDF 1.3, long after the CFF standard strings were
    /// fixed. A font wanting it must supply it under that name in its own charset.
    #[test]
    fn every_glyph_name_is_one_the_cff_specification_knows() {
        let known: std::collections::BTreeSet<&str> = STANDARD_STRINGS.iter().copied().collect();

        for (table, label) in [
            (&WIN_ANSI, "WinAnsiEncoding"),
            (&MAC_ROMAN, "MacRomanEncoding"),
        ] {
            for (code, name) in table.iter().enumerate() {
                assert!(
                    name.is_empty() || *name == "Euro" || known.contains(name),
                    "{label} code {code} names {name:?}, which is not a CFF standard string"
                );
            }
        }
    }

    /// The counts Table D.2 yields, pinned so an accidental edit to the tables is visible.
    ///
    /// `WinAnsiEncoding` encodes 224 codes: the 216 in the table body, plus `space` at 160
    /// and `hyphen` at 173 from notes 6 and 5, plus the six otherwise unused codes above 32
    /// that note 3 sends to `bullet`. `MacRomanEncoding` encodes 208: 207 plus `space` at
    /// 202 from note 6.
    #[test]
    fn the_tables_encode_the_number_of_codes_the_specification_defines() {
        let encoded = |table: &[&str; 256]| table.iter().filter(|name| !name.is_empty()).count();
        assert_eq!(encoded(&WIN_ANSI), 224);
        assert_eq!(encoded(&MAC_ROMAN), 208);
    }

    /// The notes under Table D.2 assign codes the table body leaves blank.
    ///
    /// These are the entries a transcription from memory reliably gets wrong, so they are
    /// asserted by hand rather than left to the counts above.
    #[test]
    fn the_assignments_made_only_in_the_notes_are_present() {
        // Note 6: the code Windows and Mac OS use for a non-breaking space is `space`.
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(160), "space");
        assert_eq!(BaseEncoding::MacRoman.glyph_name(202), "space");
        // Note 5: the code Windows uses for a soft hyphen is `hyphen`.
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(173), "hyphen");
        // Note 3: unused codes above 32 fall to `bullet` — but only in WinAnsi.
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(127), "bullet");
        assert_eq!(BaseEncoding::MacRoman.glyph_name(127), "");
        // Note 1: PDF kept code 219 as `currency` where Mac OS Roman moved to the euro.
        assert_eq!(BaseEncoding::MacRoman.glyph_name(219), "currency");
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(128), "Euro");
    }

    /// The three encodings must disagree exactly where the specification says they do.
    #[test]
    fn the_encodings_differ_where_they_are_known_to_differ() {
        // Code 39 and 96 are the classic divergence: typographic quotes in
        // StandardEncoding, straight ASCII ones everywhere else.
        assert_eq!(BaseEncoding::Standard.glyph_name(39), "quoteright");
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(39), "quotesingle");
        assert_eq!(BaseEncoding::MacRoman.glyph_name(39), "quotesingle");
        assert_eq!(BaseEncoding::Standard.glyph_name(96), "quoteleft");
        assert_eq!(BaseEncoding::WinAnsi.glyph_name(96), "grave");

        // `read-fonts` must agree with this module about what "unencoded" means.
        assert_eq!(BaseEncoding::Standard.glyph_name(0), "");
        assert_eq!(BaseEncoding::Standard.glyph_name(128), "");
    }

    /// Table 113's own description of itself, checked against the table it modifies.
    ///
    /// The text says Mac OS Roman is `MacRomanEncoding` "with the addition of 15 entries
    /// and the replacement of the currency glyph with the Euro glyph". Table 113 lists 16
    /// rows, so exactly one of them must land on a code `MacRomanEncoding` already uses,
    /// and that code must be the one holding `currency`. Two independent statements in the
    /// same subclause, and a transcription slip breaks their agreement.
    #[test]
    fn table_113_adds_fifteen_codes_and_replaces_one() {
        let occupied: Vec<_> = super::MAC_OS_ROMAN_ADDITIONS
            .iter()
            .filter(|(code, _)| !MAC_ROMAN[usize::from(*code)].is_empty())
            .collect();
        assert_eq!(occupied.len(), 1, "expected exactly one replacement");
        assert_eq!(*occupied[0], (219, "Euro"));
        assert_eq!(MAC_ROMAN[219], "currency");
    }

    /// The reverse mapping §9.6.5.4 needs for a (1, 0) `cmap` subtable.
    #[test]
    fn a_glyph_name_resolves_to_its_mac_os_roman_code() {
        // The Latin range is ASCII, which is the case that matters for real documents.
        assert_eq!(super::mac_os_roman_code("H"), Some(72));
        assert_eq!(super::mac_os_roman_code("space"), Some(32));
        // Table 113's additions are reachable and PDF's `currency` is not, because the
        // code it named belongs to `Euro` in this encoding.
        assert_eq!(super::mac_os_roman_code("Euro"), Some(219));
        assert_eq!(super::mac_os_roman_code("notequal"), Some(173));
        assert_eq!(super::mac_os_roman_code("currency"), None);
        // A name no encoding lists has no code, rather than a plausible one.
        assert_eq!(super::mac_os_roman_code("gid2436"), None);
    }

    /// §9.10.2's second method names two lists, and the second brings an algorithm.
    #[test]
    fn a_composed_glyph_name_reads_back_as_its_components() {
        // `issue15516_reduced.pdf`'s eight codes.
        assert_eq!(super::text_for("f_f_i").as_deref(), Some("ffi"));
        assert_eq!(super::text_for("T_h").as_deref(), Some("Th"));
        // A variant suffix names the same character: the part after the first period is
        // dropped, which is the Adobe Glyph List Specification's own instruction.
        assert_eq!(super::text_for("oacute.sc").as_deref(), Some("\u{f3}"));
        assert_eq!(super::text_for("a.alt.two").as_deref(), Some("a"));
        // The ordinary case is unchanged, and the `uniXXXX` form the list itself defines.
        assert_eq!(super::text_for("colon").as_deref(), Some(":"));
        assert_eq!(super::text_for("uni0041").as_deref(), Some("A"));
        // A component no rule maps contributes the empty string, and the others stand: the
        // specification's step 3 maps it to "" and step 4 concatenates (ADR 2970).
        assert_eq!(super::text_for("f_f_notaglyph").as_deref(), Some("ff"));
        // A row of several scalar values keeps them all, and so does a `uni` name of several
        // groups; a `uni` name with a surrogate group maps to nothing at all, not to its prefix.
        assert_eq!(
            super::text_for("dalethatafpatah").as_deref(),
            Some("\u{5d3}\u{5b2}")
        );
        assert_eq!(super::text_for("uni00420043").as_deref(), Some("BC"));
        assert_eq!(super::text_for("uni0041D801"), None);
        assert_eq!(super::text_for("uni0041_B").as_deref(), Some("AB"));
        assert_eq!(super::text_for("uni00e9"), None);
        assert_eq!(super::text_for("a97"), None);
        assert_eq!(super::text_for(""), None);
        assert_eq!(super::text_for(".notdef"), None);
    }

    #[test]
    fn unknown_encoding_names_are_refused_and_the_four_permitted_ones_are_not() {
        assert_eq!(
            BaseEncoding::by_name(b"WinAnsiEncoding"),
            Some(BaseEncoding::WinAnsi)
        );
        assert_eq!(
            BaseEncoding::by_name(b"MacExpertEncoding"),
            Some(BaseEncoding::MacExpert)
        );
        assert_eq!(BaseEncoding::by_name(b"NotAnEncoding"), None);
    }

    /// Table D.4's own assignments, at the four places it is easiest to transcribe wrongly.
    ///
    /// The table is printed in **two column-pairs per row**, so a transcription that read it
    /// left to right would interleave two alphabets; it gives codes in **octal**, so `276` is
    /// 190 and not 276; and it assigns 165 of 256 codes, so the sparseness is the table rather
    /// than a gap in the reading. The four below are the first entry of each of those hazards:
    /// `AEsmall` at octal 276 opens the left column, `Jsmall` at octal 152 opens the right,
    /// `space` is the lowest assigned code, and 128 is one of the ninety-one that are not
    /// assigned at all.
    #[test]
    fn the_expert_set_is_annex_d4s_own_table() {
        let expert = BaseEncoding::MacExpert;
        assert_eq!(expert.glyph_name(0o276), "AEsmall");
        assert_eq!(expert.glyph_name(0o152), "Jsmall");
        assert_eq!(expert.glyph_name(0o040), "space");
        assert_eq!(
            expert.glyph_name(128),
            "",
            "an unassigned code is unencoded"
        );
        assert_eq!(
            (0..=255_u8)
                .filter(|c| !expert.glyph_name(*c).is_empty())
                .count(),
            165,
            "Table D.4 assigns 165 of the 256 codes"
        );
    }

    /// **Six codes mean the same thing in the expert set and in the Latin ones, and they are
    /// all punctuation**: space, comma, hyphen, period, colon and semicolon. Every other
    /// assignment differs.
    ///
    /// This is the measurement that says what refusing the encoding was worth before Table D.4
    /// was transcribed, and it is worse than "the tables are unrelated" rather than better. A
    /// Latin fallback would have drawn a document's punctuation *correctly* and every letter,
    /// ligature, fraction and small capital as something else — plausible output with the
    /// commas in the right places, which is the shape of failure `doc/HANDOVER.md`'s trap 1
    /// exists for. Written as a test because the count is a fact about two tables that a later
    /// edition could change.
    #[test]
    fn the_expert_set_shares_only_punctuation_with_the_latin_tables() {
        let shared: Vec<&str> = (0..=255_u8)
            .filter_map(|code| {
                let expert = BaseEncoding::MacExpert.glyph_name(code);
                (!expert.is_empty()
                    && [BaseEncoding::WinAnsi, BaseEncoding::MacRoman]
                        .iter()
                        .any(|latin| latin.glyph_name(code) == expert))
                .then_some(expert)
            })
            .collect();
        assert_eq!(
            shared,
            ["space", "comma", "hyphen", "period", "colon", "semicolon"]
        );
    }

    /// Annex D.6's two columns describe the same 188 codes, and the pair is the point.
    ///
    /// `ZAPF_DINGBATS` is the `NAME` column and `ZAPF_DINGBATS_CHARACTERS` is the `CHAR` column of
    /// one table, transcribed in two separate passes, and
    /// [`SymbolicEncoding::character_for`] walks the first to index the second — so a slip in
    /// either that left them out of step would hand a code the character of its neighbour, which
    /// is the failure a reader could not see. This is what makes them one table again.
    #[test]
    fn the_dingbats_names_and_characters_describe_the_same_codes() {
        let named: Vec<usize> = (0..256).filter(|c| !ZAPF_DINGBATS[*c].is_empty()).collect();
        let charactered: Vec<usize> = (0..256)
            .filter(|c| ZAPF_DINGBATS_CHARACTERS[*c].is_some())
            .collect();
        assert_eq!(named, charactered, "every encoded code states a character");
        assert_eq!(named.len(), 188, "Table D.6 assigns 188 of the 256 codes");
    }

    /// Table D.6's own rows, at the places the table is easiest to read wrongly.
    ///
    /// Its codes are **octal**, so `041` is 33 rather than 41; its rows run in **four
    /// column-groups**, so a reader going left to right across a printed row jumps between four
    /// disjoint ranges of the encoding; and the one row with no `CHAR` is `space`, which is a
    /// character rather than a gap. `a192` is the fourth: it is the name ADR 0311 found pdfTeX
    /// using for something else entirely, and here it is what Table D.6 says it is.
    #[test]
    fn the_dingbats_set_is_annex_d6s_own_table() {
        let dingbats = SymbolicEncoding::ZapfDingbats;
        assert_eq!(dingbats.glyph_name(0o041), "a1");
        assert_eq!(dingbats.character_for("a1"), Some('\u{2701}'));
        assert_eq!(dingbats.glyph_name(0o040), "space");
        assert_eq!(dingbats.character_for("space"), Some(' '));
        assert_eq!(dingbats.glyph_name(0o332), "a192");
        assert_eq!(dingbats.character_for("a192"), Some('\u{279A}'));
        assert_eq!(
            dingbats.character_for("agrave"),
            None,
            "a name of the Latin set is not one of this one's"
        );
        assert_eq!(
            dingbats.character_for(""),
            None,
            "an unencoded code names nothing"
        );
    }

    /// `Symbol` needs no such table, because §9.10.2's second method already answers for it.
    ///
    /// Table D.5 names its glyphs `alpha`, `universal`, `weierstrass` — names the Adobe Glyph List
    /// holds — where Table D.6 names its own `a1` and `a192`, which it does not. That asymmetry is
    /// why [`SymbolicEncoding::character_for`] answers for one of the two fonts and not the other,
    /// and it is a fact about two published lists rather than a choice, so it is asserted rather
    /// than described.
    #[test]
    fn the_symbol_sets_names_are_all_in_the_list_the_clause_names() {
        let unlisted: Vec<&str> = (0..=255_u8)
            .map(|code| SymbolicEncoding::Symbol.glyph_name(code))
            .filter(|name| !name.is_empty() && super::text_for(name).is_none())
            .collect();
        assert!(
            unlisted.is_empty(),
            "\u{a7}9.10.2 cannot name: {unlisted:?}"
        );
        let dingbats = (0..=255_u8)
            .map(|code| SymbolicEncoding::ZapfDingbats.glyph_name(code))
            .filter(|name| !name.is_empty() && super::text_for(name).is_none())
            .count();
        assert_eq!(
            dingbats, 187,
            "and every dingbat but the space is outside it"
        );
    }
}
