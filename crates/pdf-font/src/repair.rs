//! The classes of repair this crate's readers make, on `pdf_syntax`'s one channel (ADR 3477,
//! ADR 3565).
//!
//! # Why this crate declares its own, and records them itself
//!
//! `pdf_syntax::repair` holds the channel — [`pdf_syntax::RepairClass`], [`pdf_syntax::Site`] and
//! the log on the [`pdf_syntax::Document`]. A font is read at a level that layer cannot name: a
//! `loca` table whose offsets do not ascend, a `/ToUnicode` map that stops in the middle of a
//! section, a `/W` array of the wrong shape. Their classes are declared here and listed in
//! [`CLASSES`], so a validator maps every class by its stable name.
//!
//! Every reader in this crate that can repair is handed the document it reads from — that is how
//! [`crate::LoadedFont::load`] resolves a reference — so the reader records the repair where it
//! makes it, through `noted`, rather than handing it to every caller to record: the viewer's
//! font cache, the validator and the converter all load fonts, and a class only some of them
//! recorded would be a repair the log hears of by accident. The byte-level parsers below the
//! loader (`sfnt`, `cmap`, `tounicode`) are pure functions of a program's or a map's bytes and
//! say what they repaired in their return value, as `pdf_syntax`'s lexer does; the loader that
//! knows which stream the bytes came from records it.
//!
//! Where a repair is recorded: at [`pdf_syntax::Site::Object`] of the stream or entry that holds
//! the departure when the file writes it as an indirect object, else at the font's descriptor —
//! which Table 109 and Table 117 require to be an indirect reference — and only where neither is
//! one at [`pdf_syntax::Site::WholeFile`] (`site`).
//!
//! What is **not** a class is said beside the code, with a `// not a repair:` comment naming the
//! clause that makes the reading the specification's own.

use pdf_syntax::{Dictionary, Document, RepairClass, Site};

macro_rules! classes {
    ($($(#[$doc:meta])* $item:ident = $name:literal, $clause:literal, $instead:literal;)*) => {
        $(
            $(#[$doc])*
            pub static $item: RepairClass = RepairClass {
                name: $name,
                clause: $clause,
                read_instead: $instead,
            };
        )*
        /// Every class this crate records, in declaration order (ADR 3477).
        pub static CLASSES: &[&RepairClass] = &[$(&$item),*];
    };
}

classes! {
    // ---- the embedded program, §9.9 ---------------------------------------------------------

    /// A `loca` table whose directory record is shorter than `maxp`'s glyph count needs.
    SFNT_LOCA_EXTENT = "font/sfnt-loca-extent", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose loca table is shorter than its glyph count needs was \
         read with the table's length raised to that extent";
    /// A `head.indexToLocFormat` that is neither 0 nor 1, or that `loca`'s own length contradicts.
    SFNT_LOCA_FORMAT = "font/sfnt-loca-format", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose head table states an indexToLocFormat its loca table \
         contradicts was read in the format the loca and glyf tables agree on, or as written";
    /// A short `loca` whose halved offsets rounded odd glyph starts down.
    SFNT_LOCA_FLOOR = "font/sfnt-loca-floor", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose short loca table halved odd glyph offsets was read \
         with each glyph starting where the glyph before it ends, every start agreeing with the \
         stated table";
    /// A `loca` whose offsets do not ascend.
    SFNT_LOCA_ORDER = "font/sfnt-loca-order", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose loca offsets do not ascend was read with glyf and loca \
         rebuilt in ascending order";
    /// A `loca` whose last entry reaches past `glyf`'s length into the zeros that pad it (ADR 8109).
    SFNT_LOCA_PAST_GLYF = "font/sfnt-loca-past-glyf", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose last loca entry reached past the glyf table's stated \
         length into the zero padding after it was read with that entry as the table's length, \
         the last glyph's own data ending inside the table";
    /// A format 4 `cmap` subtable whose segments are not in increasing `endCode` order.
    SFNT_CMAP_ORDER = "font/sfnt-cmap-order", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose format 4 cmap subtable lists its segments out of \
         endCode order was read with the segments in that order, each mapping as stated";
    /// A format 4 `cmap` subtable whose segments overlap or share an `endCode` (ADR 8158).
    SFNT_CMAP_SEARCH = "font/sfnt-cmap-search", "ISO 32000-2 §9.9",
        "an embedded TrueType program whose format 4 cmap subtable has segments that overlap or \
         share an endCode was read by the OpenType cmap page's search, each code taking the first \
         segment whose endCode reaches it";
    /// An `sfnt` whose table directory names a table that runs past the program's end.
    SFNT_TABLE_PAST_THE_PROGRAM = "font/sfnt-table-past-the-program", "ISO 32000-2 §9.9",
        "an embedded TrueType or OpenType program whose table directory names a table past the \
         program's last byte was read as far as its bytes go, each glyph past the cut drawn as \
         nothing";
    /// A hint-reliant TrueType program whose `fpgm` or `prep` instructions do not run.
    TRUETYPE_INSTRUCTIONS_UNSTARTED = "font/truetype-instructions-unstarted", "ISO 32000-2 §9.9",
        "an embedded TrueType program of the family whose glyphs its instructions construct, whose \
         font or control value program does not run, was drawn from its outlines unhinted";
    /// A glyph of a hint-reliant TrueType program whose own instructions do not run.
    TRUETYPE_GLYPH_INSTRUCTIONS_FAILED = "font/truetype-glyph-instructions-failed",
        "ISO 32000-2 §9.9",
        "an embedded TrueType program of the family whose glyphs its instructions construct, one \
         of whose glyphs' own instructions do not run, was drawn with that glyph from its \
         outline unhinted";
    /// A `/FontFile2` or `/FontFile3` holding a TrueType collection rather than one font.
    COLLECTION_CUT_TO_ONE_FACE = "font/collection-cut-to-one-face", "ISO 32000-2 §9.9",
        "an embedded program that is a TrueType collection was read as the one face its \
         descriptor's /FontName names, or as its first face where no face is so named";
    /// A program stream whose key, or whose `/Subtype` under `/FontFile3`, names a format other than
    /// the one its bytes are.
    FONT_FILE_SUBTYPE_DISAGREES = "font/font-file-subtype-disagrees", "ISO 32000-2 §9.9",
        "an embedded program whose own leading bytes disagree with the format its descriptor key, \
         or its /Subtype under /FontFile3, names was read as the format the bytes are";
    /// A CID-keyed CFF program whose Font DICTs cannot be read as the program states them.
    CFF_FONT_DICTS_REWRITTEN = "font/cff-font-dicts-rewritten", "ISO 32000-2 §9.9",
        "a CID-keyed CFF program whose FDArray or Font DICTs could not be read was read with \
         rewritten Font DICTs, each unreadable one given an empty Private DICT";
    /// A `Type1` font's OpenType program whose `CFF ` table does not read.
    OPENTYPE_CFF_UNREADABLE = "font/opentype-cff-unreadable", "ISO 32000-2 §9.9.1",
        "a Type 1 font's OpenType program whose CFF table could not be read for its glyph names \
         was mapped through the program's cmap table, as a TrueType font's is, in place of the \
         route of 9.6.5.2 that 9.9.1 gives it";
    /// An embedded program that does not read at all, drawn with a substitute face.
    PROGRAM_UNREADABLE = "font/program-unreadable", "ISO 32000-2 §9.9",
        "an embedded font program that could not be read was set aside and the font drawn with a \
         substitute face";

    // ---- the maps and the metrics the font dictionary states ---------------------------------

    /// A `/ToUnicode` entry that is present and is not a stream.
    TO_UNICODE_NOT_A_STREAM = "font/to-unicode-not-a-stream", "ISO 32000-2 §9.10.3",
        "a /ToUnicode entry that is not a stream was read as no map";
    /// A `/ToUnicode` `CMap` whose sections stop part way or whose entries do not read.
    TO_UNICODE_DAMAGED = "font/to-unicode-damaged", "ISO 32000-2 §9.10.3",
        "a /ToUnicode CMap with a section left open or an entry that does not read was read as \
         the mappings that did";
    /// An embedded `CMap` whose sections stop part way or whose entries do not read.
    CMAP_DAMAGED = "font/cmap-damaged", "ISO 32000-2 §9.7.5.3",
        "an embedded CMap with a section left open or an entry that does not read was read as \
         the mappings that did";
    /// A `/Widths` array whose elements are not all numbers.
    WIDTHS_MALFORMED = "font/widths-malformed", "ISO 32000-2 §9.6.2.1",
        "a /Widths array with an element that is not a number was read with that code given the \
         font's missing width";
    /// A `/W` or `/W2` array that is not of the shape §9.7.4.3 states.
    CID_WIDTHS_MALFORMED = "font/cid-widths-malformed", "ISO 32000-2 §9.7.4.3",
        "a /W or /W2 array not of the shape the clause states was read as far as its first \
         malformed entry, every CID after it given the default metrics";
    /// A `/Differences` array with an element that is neither a code nor a glyph name in place.
    DIFFERENCES_MALFORMED = "font/differences-malformed", "ISO 32000-2 §9.6.5.1",
        "a /Differences array with an element that is neither an integer nor a name, or a name \
         before any code, was read with that element skipped";
    /// An `/Encoding` or `/BaseEncoding` name outside the three the clause permits, other than
    /// the standard encoding's, which is [`ENCODING_NAME_STANDARD`].
    ENCODING_NAME_UNKNOWN = "font/encoding-name-unknown", "ISO 32000-2 §9.6.5.1",
        "an /Encoding or /BaseEncoding naming none of the predefined encodings was read as no \
         base encoding, the program's own standing in its place";
    /// An `/Encoding` or `/BaseEncoding` naming the standard encoding, which Table D.1 says no
    /// processor has a predefined encoding under (ADR 3753). A class of its own because what it
    /// breaches depends on the font: a nonsymbolic `TrueType` font's name is the one ISO 19005
    /// asks it to restate as a predefined one.
    ENCODING_NAME_STANDARD = "font/encoding-name-standard", "ISO 32000-2 §D.1",
        "an /Encoding or /BaseEncoding naming StandardEncoding was read as no base encoding, \
         the program's own standing in its place";
    /// A font descriptor's `/FontWeight`, `/FontStretch` or `/Style` stated as no value Table 120
    /// and Table 122 admit.
    DESCRIPTOR_STYLE_UNUSABLE = "font/descriptor-style-unusable", "ISO 32000-2 §9.8.1",
        "a /FontWeight outside 1 to 1000, a /FontStretch Table 120 does not name, or a /Style \
         that is no dictionary or whose /Panose is no string of twelve bytes, was read as absent \
         where a substitute face was chosen";
    /// A font descriptor's `/Flags` that is absent, which Table 120 does not permit, or that is
    /// not the unsigned 32-bit integer §9.8.2 states.
    FLAGS_UNUSABLE = "font/flags-unusable", "ISO 32000-2 §9.8.2",
        "a font descriptor's /Flags that is absent or is not an unsigned 32-bit integer was read \
         as a word with every flag clear";
    /// A font descriptor's `/Ascent` and `/Descent` that state no line a face could measure
    /// (`crate::measured_extent`), where a line's height is asked of them.
    DESCRIPTOR_EXTENT_IMPLAUSIBLE = "font/descriptor-extent-implausible", "ISO 32000-2 §9.8.1",
        "a font descriptor's /Ascent and /Descent stating no line a face could measure were read \
         as the em box, 1 above the baseline and 0 below";
    /// A font descriptor of a font other than Type 3 that states no `/Ascent` or no `/Descent`,
    /// or either as no number: Table 120 requires both of every font but a Type 3 one, and types
    /// both as numbers.
    DESCRIPTOR_EXTENT_UNSTATED = "font/descriptor-extent-unstated", "ISO 32000-2 §9.8.1",
        "a font descriptor of a font other than Type 3 stating no /Ascent or no /Descent, or \
         either as no number, was read as the em box, 1 above the baseline and 0 below";
    /// A font descriptor's `/Descent` above zero, where Table 120, as Issue #190 corrects it, has
    /// the value be a number less than or equal to zero.
    DESCENT_POSITIVE = "font/descent-positive", "ISO 32000-2 §9.8.1",
        "a font descriptor's /Descent above zero was read as the depth of the same size below \
         the baseline, the sign Table 120 states put back";
    /// A `CIDFont`'s `/DW2` that is not the array of two numbers Table 115 states.
    DW2_MALFORMED = "font/dw2-malformed", "ISO 32000-2 §9.7.4.1",
        "a /DW2 that is not an array of two numbers was read as its first two elements where both \
         are numbers, and otherwise as Table 115's default [880 -1000]";
    /// An embedded `CMap`'s `/WMode` of another type, or neither 0 nor 1: the stream
    /// dictionary's entry, or the `/WMode` the `CMap` file itself defines. And the dictionary's
    /// entry left out where the file defines 1 (ADR 9802).
    WMODE_UNUSABLE = "font/wmode-unusable", "ISO 32000-2 §9.7.5.3",
        "a CMap stream's /WMode, or the one its file defines, that is not the integer 0 or 1 was \
         read as the nearer of the two, or as 0, or the entry left out of the dictionary was read \
         from the file that defines 1";

    // ---- what a /ToUnicode builds on -----------------------------------------------------------

    /// A `/ToUnicode` whose `/UseCMap` chain names a map already in it (review 2492, U14).
    TO_UNICODE_USE_CMAP_CYCLE = "font/to-unicode-use-cmap-cycle", "ISO 32000-2 §9.10.3",
        "a /ToUnicode CMap whose /UseCMap chain names a CMap already in the chain was read \
         without building on it again";
    /// A `/ToUnicode` stream, or one its `/UseCMap` names, whose data does not decode (review
    /// 2492, U13).
    TO_UNICODE_NOT_DECODED = "font/to-unicode-not-decoded", "ISO 32000-2 §9.10.3",
        "a /ToUnicode CMap stream whose data does not decode was read as no map, and a chain \
         reaching one as building on nothing";
    /// A `/ToUnicode` whose `/UseCMap`, or whose `usecmap` where the entry is silent, names no
    /// `CMap` this binary carries (review 2492, U13).
    TO_UNICODE_USE_CMAP_UNKNOWN = "font/to-unicode-use-cmap-unknown", "ISO 32000-2 §9.10.3",
        "a /ToUnicode CMap whose /UseCMap names no CMap this reader carries was read without \
         building on it";
}

// The bounds this crate's readers keep, each a cut on the document's channel when a reading runs
// out of it (ADR 4393).
pdf_syntax::bound_classes! {
    /// Steps over the arrays of an embedded program's `cmap`, putting its format 4 segments in
    /// order and proving a restated subtable code by code (§9.9; ADR 9559).
    CMAP_ARRAY_STEPS = "font/cmap-array-steps",
        "segments read and codes asked repairing one embedded program's cmap table",
        "the cmap's segments are read as the program states them past the bound, neither put in \
         order nor restated where they overlap";
    /// Bytes an embedded sfnt's table records claim between them (§9.9; ADR 9718). Its figure is
    /// a multiple of the program's own length.
    SFNT_TABLE_BYTES = "font/sfnt-table-bytes",
        "bytes the table records of one embedded font program claim between them",
        "the program is drawn from as it stands, and what its tables misstate is not looked for \
         or repaired";
    /// Bytes of the Private DICTs the Font DICTs of an embedded CFF program locate (§9.9;
    /// ADR 9718).
    CFF_PRIVATE_DICT_BYTES = "font/cff-private-dict-bytes",
        "bytes of the Private DICTs the Font DICTs of one embedded CFF program locate",
        "the Font DICTs that cannot be read are not replaced, and the glyphs that select one are \
         not drawn";
    /// `CMap`s read down one `/UseCMap` chain, an `/Encoding`'s (§9.7.5.3) or a `/ToUnicode`'s
    /// (§9.10.3): the walk's stack guard.
    CMAP_CHAIN_DEPTH = "font/cmap-chain-depth",
        "CMaps read down one /UseCMap chain, per /Encoding or /ToUnicode read",
        "the CMaps deeper in the chain are not read, and a map built on them is refused or \
         read without them";
    /// `CMap`s entered reading one `/UseCMap` chain: the walk's node allowance.
    CMAP_CHAIN_ENTRIES = "font/cmap-chain-entries",
        "CMaps entered, per /Encoding or /ToUnicode read",
        "the CMaps past the allowance are not read";
    /// Codespace ranges of one `CMap` (§9.7.6.2; ADR 9630).
    CMAP_CODESPACE_RANGES = "font/cmap-codespace-ranges",
        "codespace ranges kept, per CMap an /Encoding is",
        "the ranges past the bound are not kept, and a code only they hold is not taken as one";
    /// Single mappings of one `CMap`, per code length (§9.7.5.4; ADR 9630).
    CMAP_SINGLES = "font/cmap-singles",
        "single mappings kept, per code length of a CMap an /Encoding is",
        "the mappings past the bound are not kept, and their codes select no CID of their own";
    /// Range mappings of one `CMap`, per code length (§9.7.5.4; ADR 9630).
    CMAP_RANGES = "font/cmap-ranges",
        "range mappings kept, per code length of a CMap an /Encoding is",
        "the ranges past the bound are not kept, and their codes select no CID of their own";
    /// Operands of one section of a `CMap` (§9.7.5.4; ADR 9630).
    CMAP_OPERANDS = "font/cmap-operands",
        "operands read, per section of a CMap an /Encoding is",
        "the section's operands past the bound are not read, nor the mappings they state";
    /// Single mappings of one `/ToUnicode` `CMap`, per code length (§9.10.3; ADR 9630).
    TO_UNICODE_SINGLES = "font/to-unicode-singles",
        "bfchar mappings kept, per /ToUnicode read",
        "the mappings past the bound are not kept, and their codes have no Unicode value here";
    /// Range mappings of one `/ToUnicode` `CMap` (§9.10.3; ADR 9630).
    TO_UNICODE_RANGES = "font/to-unicode-ranges",
        "bfrange mappings kept, per /ToUnicode read",
        "the ranges past the bound are not kept, and their codes have no Unicode value here";
    /// Operands of one section of a `/ToUnicode` `CMap` (§9.10.3; ADR 9630).
    TO_UNICODE_OPERANDS = "font/to-unicode-operands",
        "operands read, per section of a /ToUnicode CMap",
        "the section's operands past the bound are not read, nor the mappings they state";
}

/// The cut of a map one of whose bounds, of figure `limit`, was met at `at` by an entry it then
/// did not keep: the entry is the one more that was asked for.
pub(crate) fn one_past(
    bound: &'static pdf_syntax::BoundClass,
    limit: usize,
    at: Site,
) -> pdf_syntax::Cut {
    // not a repair: this reader's own bound, widened to be reported.
    let limit = u64::try_from(limit).unwrap_or(u64::MAX);
    pdf_syntax::Cut {
        bound,
        at,
        spent: limit.saturating_add(1),
        limit,
    }
}

/// Records a repair of `class` at `at` on the document read from (ADR 3565).
///
/// Cold: every caller is on a path a well-formed font never takes, so the common path costs the
/// test that led here and nothing else.
///
/// The class is also kept for the font being loaded, where one is ([`logged_by`]).
#[cold]
pub(crate) fn noted(document: &Document, class: &'static RepairClass, at: Site) {
    document.record_repair(class, at);
    LOADING.with_borrow_mut(|loading| {
        if let Some(classes) = loading {
            classes.insert(class);
        }
    });
}

std::thread_local! {
    /// The classes [`noted`] has logged on this thread since the innermost [`logged_by`] began,
    /// or `None` outside one.
    ///
    /// **Why a thread-local rather than a parameter.** A font is loaded once and drawn by many
    /// pages, so the page that draws it learns of its repairs only if the loaded font carries
    /// them (review 2194's T04, ADR 6261). Every reader that repairs already holds the document
    /// and logs there; handing each of them a second sink as well would thread one more argument
    /// through every reader between the loader and the site that repairs, each using it only to
    /// pass it on. A load runs on one thread
    /// from its start to its end, so the thread is exactly the extent of the load, and the
    /// document's own log — shared by every thread drawing a page — is not: a diff of it would
    /// take in another page's fonts, and would hear nothing from a second load of the same font,
    /// since the log keeps one entry per class and site.
    static LOADING: std::cell::RefCell<Option<std::collections::BTreeSet<&'static RepairClass>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `load` and hands back, beside its result, every class [`noted`] logged while it ran, each
/// once, in [`RepairClass`]'s order (ADR 6261).
///
/// Nested: a load inside a load hands its classes to its own caller and to the outer one as
/// well, since the outer font is built from what the inner one read.
pub(crate) fn logged_by<T>(load: impl FnOnce() -> T) -> (T, Box<[&'static RepairClass]>) {
    let outer =
        LOADING.with_borrow_mut(|loading| loading.replace(std::collections::BTreeSet::new()));
    let result = load();
    // not a repair: no value of the file's — the set this function opened, which is always there.
    let inner = LOADING
        .with_borrow_mut(|loading| std::mem::replace(loading, outer))
        .unwrap_or_default();
    LOADING.with_borrow_mut(|loading| {
        if let Some(outer) = loading {
            outer.extend(inner.iter().copied());
        }
    });
    (result, inner.into_iter().collect())
}

/// Where a repair of the entry `key` of `dict` is placed: the entry itself where the file writes
/// it as an indirect object, else the font's descriptor, else the whole file.
///
/// Table 109 and Table 117 require `/FontDescriptor` to be an indirect reference, so a conforming
/// font always has an object to name; a font that writes neither is placed at the file, which is
/// still a finding a validator places and reads.
pub(crate) fn site(dict: &Dictionary, key: &str) -> Site {
    dict.get(key)
        .and_then(pdf_syntax::Object::as_reference)
        .or_else(|| {
            dict.get("FontDescriptor")
                .and_then(pdf_syntax::Object::as_reference)
        })
        .map_or(Site::WholeFile, Site::Object)
}

#[cfg(test)]
mod tests {
    use super::{CLASSES, logged_by, noted};

    /// A load inside a load hands its classes to both, and a class logged outside every load is
    /// kept by none (ADR 6261).
    #[test]
    fn a_nested_load_hands_its_classes_to_the_load_around_it() {
        let document = pdf_syntax::Document::empty();
        let at = pdf_syntax::Site::WholeFile;
        noted(&document, &super::CMAP_DAMAGED, at);
        let ((), outer) = logged_by(|| {
            noted(&document, &super::WIDTHS_MALFORMED, at);
            let ((), inner) = logged_by(|| noted(&document, &super::DIFFERENCES_MALFORMED, at));
            assert_eq!(&*inner, [&super::DIFFERENCES_MALFORMED]);
        });
        let mut expected = [&super::WIDTHS_MALFORMED, &super::DIFFERENCES_MALFORMED];
        expected.sort();
        assert_eq!(&*outer, expected);
    }

    /// Every name is this crate's, unique, and every clause is ISO 32000-2's.
    #[test]
    fn every_class_is_named_once_under_this_crate() {
        let mut names = std::collections::BTreeSet::new();
        for class in CLASSES {
            assert!(class.name.starts_with("font/"), "{}", class.name);
            assert!(
                class.clause.starts_with("ISO 32000-2 \u{a7}"),
                "{}",
                class.name
            );
            assert!(names.insert(class.name), "{} twice", class.name);
        }
    }
}
