//! What each repair the reader makes breaches, and the rows that read the reader's log (ADR 3477,
//! ADR 3506).
//!
//! # Why the validator reads the reader's repairs
//!
//! This crate judges a document through `pdf-syntax`, which reads a malformed file as far as it
//! can — a table rebuilt by scanning, a stream read to its `endstream`, a 34-digit integer read as
//! a real. A requirement that looks only at what was read judges the repair rather than the
//! bytes, and certifies a file the reader had to mend. So every repair is recorded on the
//! document's one channel ([`pdf_syntax::Document::repairs`]), and [`MAPPING`] says, for every
//! class the reader crates declare, which requirements of this crate's table it breaches.
//!
//! **Every class breaches section 5.1** unless it is mapped to [`Breaches::NoRow`] by name: a
//! file the reader had to repair does not adhere to ISO 32000-2, which is section 5.1's whole
//! requirement. Where a repair also touches a rule this part states itself — section 6.1.13's
//! integer bound, section 6.1.9's `endobj` — that row reads the log too. A class mapped to no row
//! is a repair of something that is not the file's departure: a bound of this reader's, which a
//! conforming file can reach.
//!
//! The closing gate of ADR 3477 (`tools/conformance/tests/repair_classes.rs`) holds this
//! table to the reader crates' `CLASSES` slices: no class unmapped, no mapping naming no class,
//! no row that [`crate::table::requirements`] does not hold.

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::{Cut, Document, Object, ObjectId, Repair, Site, Stream};

use crate::examination::Examination;
use crate::finding::{Findings, Where};

/// Section 5.1's row, which every class but a [`Breaches::NoRow`] one breaches.
pub const BASE_STANDARD: &str = "conformance/adheres-to-the-base-standard";

/// What a class of repair breaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breaches {
    /// Section 5.1's row and these rows besides, which may be none.
    Rows(&'static [&'static str]),
    /// No requirement, for the reason given: the repair is not the file's departure.
    NoRow(&'static str),
}

/// One class of repair, by its stable name, and what it breaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapped {
    /// [`pdf_syntax::RepairClass::name`].
    pub class: &'static str,
    /// What it breaches.
    pub breaches: Breaches,
}

/// Section 5.1 alone.
const ONLY_THE_BASE_STANDARD: Breaches = Breaches::Rows(&[]);

/// Every class of repair the reader crates declare, and what it breaches (ADR 3506).
pub static MAPPING: &[Mapped] = &[
    // The lexer.
    base("syntax/delimiter-unmatched"),
    base("syntax/name-escape-incomplete"),
    base("syntax/name-holds-null"),
    base("syntax/string-unterminated"),
    base("syntax/hexadecimal-string-unterminated"),
    // Section 6.1.6's row re-lexes every hexadecimal string from the bytes and reports a stray
    // byte on its own, so the log adds only section 5.1.
    base("syntax/hexadecimal-string-stray-byte"),
    rows(
        "syntax/integer-past-i64",
        &["implementation-limits/integer-values"],
    ),
    base("syntax/number-with-an-exponent"),
    base("syntax/number-salvaged"),
    // The object parser. Section 6.1.7.1's two rows read the stream keywords and the stated
    // length from the bytes themselves and find these three on their own, so the log adds only
    // section 5.1 for them.
    base("syntax/reference-out-of-range"),
    base("syntax/object-number-spelling"),
    base("syntax/duplicate-key"),
    base("syntax/key-not-a-name"),
    base("syntax/stream-keyword-line-ending"),
    base("syntax/stream-extent-from-endstream"),
    base("syntax/stream-not-indirect"),
    base("syntax/endstream-missing"),
    rows(
        "syntax/endobj-missing",
        &["file-structure/indirect-object-syntax"],
    ),
    base("syntax/generation-out-of-range"),
    // Objects. Section 6.1.7.2's filter row reads the bytes of an object that does not parse on
    // its own, for the filter its stream dictionary names (`doc/adr/6871`), so the log adds only
    // section 5.1.
    base("syntax/object-unparsable"),
    base("syntax/reference-cycle"),
    // A file with no header is section 6.1.2's departure too, which that row reads from the
    // bytes on its own; the rewrite writes a header (ADR 3621).
    rows("syntax/header-missing", &["file-structure/file-header"]),
    base("syntax/xref-offset-searched"),
    base("syntax/compressed-object-absent"),
    // The cross-reference information. Section 6.1.4 states only the line ending after `xref`,
    // which its own row reads from the bytes; the rest of the table's correctness is ISO 32000-2's.
    base("syntax/xref-rebuilt"),
    base("syntax/xref-chain-cut"),
    base("syntax/xref-entries-lost"),
    base("syntax/xref-subsection-realigned"),
    base("syntax/xref-entry-duplicated"),
    base("syntax/trailer-entry-inherited"),
    base("syntax/xref-stream-hybrid-pointer"),
    base("syntax/trailer-found-by-scan"),
    base("syntax/trailer-unreadable"),
    base("syntax/catalog-found-by-scan"),
    base("syntax/xref-stream-fields"),
    base("syntax/xref-stream-record"),
    base("syntax/startxref-searched"),
    // Object streams.
    base("syntax/object-stream-header"),
    base("syntax/object-stream-member-lost"),
    base("syntax/object-stream-unreadable"),
    base("syntax/object-stream-member-a-reference"),
    base("syntax/object-stream-members-enumerated"),
    // A real where an integer is typed (ADR 9716).
    base("syntax/integer-written-as-a-real"),
    // Stream data.
    // A text string read with U+FFFD for bytes its encoding does not give (ADR 3621).
    base("syntax/text-string-undecodable"),
    base("syntax/stream-data-damaged"),
    base("syntax/stream-data-undecodable"),
    base("syntax/decode-parms-mismatched"),
    // Encryption, which section 6.1.3 forbids outright.
    rows(
        "syntax/encryption-id-missing",
        &["file-structure/no-encryption"],
    ),
    rows(
        "syntax/decryption-failed",
        &["file-structure/no-encryption"],
    ),
    rows("syntax/encryption-entry", &["file-structure/no-encryption"]),
    rows(
        "syntax/encryption-version-revision",
        &["file-structure/no-encryption"],
    ),
    // The page tree (ADR 3541). `/Count`, `/Kids` and the scan replace what the tree states, and
    // section 6.1.4's rows are about the cross-reference table's bytes, so section 5.1 alone.
    base("model/catalog-unreadable"),
    base("model/page-count-unusable"),
    base("model/page-tree-found-by-scanning"),
    base("model/page-dictionary-damaged"),
    base("model/kids-entry-not-a-node"),
    base("model/page-tree-cycle"),
    base("model/resources-not-a-dictionary"),
    base("model/resources-absent"),
    // Section 6.1.13's boundary row measures the rectangles a page states and passes over one it
    // does not, since §14.11.2.1 defaults it to another the row measures. A box that is no
    // rectangle with an area has no size the limit can be applied to and no default standing
    // behind it — the reader drew on its own box or read the entry as absent — so the row fails
    // where the log says so, beside section 5.1.
    rows(
        "model/media-box-substituted",
        &["implementation-limits/page-boundary-sizes"],
    ),
    rows(
        "model/page-boundary-unusable",
        &["implementation-limits/page-boundary-sizes"],
    ),
    // The row measures the four numbers the reader read, so only section 5.1 is breached.
    base("model/page-boundary-past-four"),
    base("model/rotate-not-an-integer"),
    base("model/rotate-not-a-multiple-of-ninety"),
    base("model/user-unit-unusable"),
    // A content stream's parts, its inline objects and its operators' operands (ADR 3541).
    base("model/contents-entry-not-a-stream"),
    base("model/inline-object-malformed"),
    base("model/inline-image-key-twice"),
    base("model/inline-image-colour-space-unresolved"),
    base("model/inline-image-data-extent"),
    // An image's depth read at 8 and a soft mask not applied: recorded where an image is decoded,
    // so a conversion meets them only where it draws a page (ADR 3691).
    base("model/image-depth-absent"),
    base("model/image-depth-contradicts-codec"),
    base("model/soft-mask-undecodable"),
    // An `/SMaskInData` that is no integer, read as 0 where the image is decoded: the whole-file
    // rewrite carries the entry as stated, and the output's own check refuses by the class's name
    // (ADR 3757).
    base("model/soft-mask-in-data-unusable"),
    base("model/operand-of-the-wrong-type"),
    base("model/operator-short-of-operands"),
    base("model/restore-with-nothing-saved"),
    base("model/save-left-open"),
    base("model/text-operator-outside-a-text-object"),
    // Section 5.1 alone, and section 6.2.4.3's device-space rows by name not: those rows judge
    // the space the stream *selected*, which is what the file says, and the device space the
    // reader painted three operands in under `DeviceGray` is this reader's reading of the
    // producer's intent rather than a space the file uses.
    base("model/colour-operands-do-not-fit-the-space"),
    // The interpreter's own tolerances (ADR 3575). Each is a departure from ISO 32000-2 that no
    // section of this part states a rule for, so section 5.1 alone. The interpreter records them
    // where it makes them, for the viewer; the survey does not run the interpreter (ADR 3542), so
    // a check finds them in the log only where the page was drawn from the same document first.
    base("model/operands-left-over"),
    base("model/compatibility-sections-unbalanced"),
    base("model/marked-content-unbalanced"),
    base("model/property-list-unresolved"),
    base("model/graphics-state-entry-of-the-wrong-type"),
    base("model/xobject-type-wrong"),
    base("model/transfer-function-unreadable"),
    base("model/form-matrix-malformed"),
    base("model/form-bbox-unusable"),
    base("model/form-resources-not-a-dictionary"),
    base("model/group-attributes-unusable"),
    base("model/catalog-display-entry-unusable"),
    base("model/viewer-preference-unusable"),
    base("model/action-entry-unusable"),
    // A page's `/Annots` that is no array: a page entry, left as ADR 3543 leaves the others to the
    // rewrites that restate a page and to the output's own check (ADR 3750).
    base("model/page-annots-not-an-array"),
    base("model/annotation-entry-unusable"),
    base("model/free-text-default-appearance-from-form"),
    base("model/field-entry-unusable"),
    // A group's required `/Name` absent, outside content: the whole-file rewrite carries the group
    // as the file states it, and the output's own check refuses by the class's name (ADR 3669).
    base("model/optional-content-group-name-unusable"),
    // A configuration or usage dictionary of the wrong type, outside content: answered as the
    // group's `/Name` is, the rewrite carrying the entry as stated and the output's own check
    // refusing by the class's name (ADR 3749).
    base("model/optional-content-entry-unusable"),
    base("model/file-specification-entry-unusable"),
    base("model/tiling-pattern-entry-unusable"),
    base("model/pattern-matrix-malformed"),
    base("model/alpha-constant-out-of-range"),
    base("model/halftone-unreadable"),
    // A `/BM` name outside Tables 134 and 135, logged at the content site as the alpha constants
    // are. Sections 6.2.10 and 6.2.9 hold a graphics state's and an annotation's `/BM` to the
    // defined modes in two rows that read the dictionaries on their own, and the log cannot tell
    // which dictionary set the mode, so it adds section 5.1 alone (ADR 3621).
    base("model/blend-mode-unknown"),
    // A resource category of another type, outside content: the whole-file rewrite carries it as
    // the file states it, and the output's own check refuses by the class's name (ADR 3621).
    base("model/resource-category-not-a-dictionary"),
    base("model/halftone-transfer-function-unreadable"),
    // A Type 3 font's entries of a shape Table 110 does not give them, read as §9.6.4 reads an
    // absent one or from the six numbers the entry states: section 5.1 alone.
    base("model/type3-font-matrix-long"),
    base("model/type3-resources-not-a-dictionary"),
    base("model/type3-glyph-not-a-stream"),
    // A rich text string's and a coordinate system's string, read where a field's or a free text
    // note's appearance is built and where a measure dictionary is read: outside content, so the
    // whole-file rewrite carries each string as the file states it, and the output's own check
    // refuses by the class's name where it reads the entry again (ADR 3709).
    base("model/rich-text-malformed"),
    base("model/rich-text-attribute-unusable"),
    base("model/xfa-template-attribute-unusable"),
    base("model/xfa-content-area-size-absent"),
    // A packet's undefined reference: the conversion keeps a producer's packet but for the
    // schemas it rewrites, so a reference elsewhere crosses as written and the output's own check
    // refuses by the class's name (ADR 3752).
    base("model/xmp-reference-undefined"),
    // An XFA packet's undefined reference: the packet crosses as written, as an XMP packet's
    // does, and the output's own check refuses by the class's name (ADR 3795).
    base("model/xfa-reference-undefined"),
    // An XFA `config` packet that did not read: the packet crosses as written, and the output's
    // own check refuses by the class's name, as for the reference above (ADR 4384).
    base("model/xfa-config-unreadable"),
    // A template's or data's BMP whose bits were read as a packed bitmap's: the packet crosses as
    // written, as the two above do, and the output's own check refuses by the class's name
    // (ADR 8638).
    base("model/xfa-bmp-offset-zero"),
    base("model/measurement-entry-unusable"),
    // A localeSet's unnamed locale, a collection's split or folder entry, a structure element's
    // span or writing mode, a page's `/BoxColorInfo`: each outside content, so the whole-file
    // rewrite carries the entry as the file states it, and the output's own check refuses by the
    // class's name (ADR 3757).
    base("model/xfa-locale-name-absent"),
    base("model/collection-entry-unusable"),
    base("model/structure-attribute-unusable"),
    base("model/box-colour-info-unusable"),
    // An outline item's `/F` or `/C`, a page label range's `/St`, a luminosity soft mask's `/BC`:
    // each a dictionary's entry outside content, so the whole-file rewrite carries it as the
    // file states it, and the output's own check refuses by the class's name (ADR 3765).
    base("model/outline-entry-unusable"),
    base("model/page-label-entry-unusable"),
    no_row(
        "model/page-label-past-a-bound",
        "a label past the length this reader writes, which a conforming file can ask for: nothing \
         of the file is unread, and no requirement reads a label",
    ),
    base("model/soft-mask-backdrop-unusable"),
    // A requirement's `/Penalty` and a media criterion's `/L`: dictionaries outside content, so
    // the whole-file rewrite carries the entry as the file states it, and the output's own check
    // refuses by the class's name (ADR 3777).
    base("model/requirement-entry-unusable"),
    base("model/media-criterion-unusable"),
    base("model/wkt-name-absent"),
    base("model/wkt-identifier-unusable"),
    base("model/wkt-auxiliary-sphere-type-absent"),
    base("model/wkt-false-origin-absent"),
    // The embedded program (ADR 3565, ADR 3569). Section 5.1, and section 6.2.11.4.1's row for a
    // font a content stream renders: the program the file embeds is not the one the window drew,
    // and the converter answers the row by writing the program as this reader read it
    // (`pdf_font::as_read`), so the row's failure no longer reads as a font with no program.
    // Section 6.2.11.2's own row stays unchecked: the log is what the reader repaired, not a
    // validator of sfnt, CFF and Type 1.
    rows("font/sfnt-loca-extent", &[EMBEDDED]),
    rows("font/sfnt-loca-format", &[EMBEDDED]),
    rows("font/sfnt-loca-floor", &[EMBEDDED]),
    rows("font/sfnt-loca-past-glyf", &[EMBEDDED]),
    rows("font/sfnt-loca-order", &[EMBEDDED]),
    rows("font/sfnt-cmap-order", &[EMBEDDED]),
    rows("font/sfnt-cmap-search", &[EMBEDDED]),
    rows("font/sfnt-table-past-the-program", &[EMBEDDED]),
    rows("font/collection-cut-to-one-face", &[EMBEDDED]),
    rows("font/cff-font-dicts-rewritten", &[EMBEDDED]),
    // A program the loader refused is one `fonts/font-programs-embedded` refuses on its own
    // reading of the same stream, so the log adds only section 5.1 for it.
    base("font/program-unreadable"),
    // `fonts/font-programs-filed-by-their-format` reads the key and a `/Subtype` against the
    // program's bytes on its own, so the log adds only section 5.1.
    base("font/font-file-subtype-disagrees"),
    // An OpenType Type 1 program's `CFF ` table that did not read, so its codes were mapped through
    // its `cmap`: the program crosses as the file embeds it, and the converter has no charset to
    // restate, so the log adds only section 5.1 (ADR 3777).
    base("font/opentype-cff-unreadable"),
    // A hint-reliant TrueType program whose instructions do not run, drawn from its outlines: the
    // program crosses as the file embeds it, and no restatement of it is proved to draw what this
    // reader drew, so the log adds only section 5.1 (ADR 3796).
    base("font/truetype-instructions-unstarted"),
    // The same program with its instructions started and one glyph's own failing, that glyph drawn
    // from its outline: the program crosses as embedded, so the log adds only section 5.1 (ADR
    // 3894).
    base("font/truetype-glyph-instructions-failed"),
    // The maps. Section 6.2.11.7.2's rows judge a `/ToUnicode` as read and exempt whole classes
    // of font from it, which a repair's place cannot tell, so a map this reader read past is
    // section 5.1's. Those the converter restates as read (ADR 3570) are also the row of section
    // 5.1 that names them, `fonts/font-maps-read-as-written`; a damaged `/ToUnicode` is among
    // them, written again from the mappings that read (ADR 3781). So is a damaged encoding
    // `CMap`, written again from its reading and proved to cut and select alike (ADR 3804).
    rows("font/to-unicode-not-a-stream", &[MAPS_READ]),
    rows("font/to-unicode-damaged", &[MAPS_READ]),
    rows("font/cmap-damaged", &[MAPS_READ]),
    rows("font/differences-malformed", &[MAPS_READ]),
    rows("font/encoding-name-unknown", &[MAPS_READ]),
    // Table D.1's name (ADR 3753), read as no base encoding as an unknown name is. On a
    // nonsymbolic TrueType font it is the name section 6.2.11.6 asks to be MacRomanEncoding or
    // WinAnsiEncoding, which that row reports on its own and the converter's TrueType rewrite
    // restates; on every other font it is a map restated as read. The class cannot say which
    // font it was made on, so `fonts/font-maps-read-as-written` reads that from the file.
    rows(
        "font/encoding-name-standard",
        &[MAPS_READ, TRUETYPE_ENCODING],
    ),
    // The widths. Section 6.2.11.5's row compares the widths the dictionary states with the
    // program's, and a malformed entry the reader read as the missing width is one the row
    // compared without the file stating it; it reads these at the fonts a content stream renders.
    rows("font/widths-malformed", &[WIDTHS_AGREE]),
    rows("font/cid-widths-malformed", &[WIDTHS_AGREE]),
    // A CMap stream's `/WMode` read as the nearer mode: the file's departure, and no row of this
    // part states a rule for it.
    base("font/wmode-unusable"),
    base("font/descriptor-style-unusable"),
    // A descriptor's `/Flags` absent or no unsigned 32-bit integer, read as every flag clear, and a
    // vertical CIDFont's `/DW2` of another shape than two numbers: the file's departures, and no
    // row of this part states a rule for either (ADR 6445).
    base("font/flags-unusable"),
    base("font/dw2-malformed"),
    // A stated `/Ascent` and `/Descent` read as the em box where a line's height is asked: the band
    // that judges the pair is the reader's, not a number the base standard prints, and the extent
    // places no mark (ADR 6445).
    no_row(
        "font/descriptor-extent-implausible",
        "a band this reader judges a stated extent by, which a measured face may fall outside, \
         and the extent it replaces places no mark",
    ),
    // A descriptor stating no `/Ascent` or `/Descent` of a font Table 120 requires both of, or a
    // `/Descent` above the zero Issue #190 makes its ceiling: the file's departures from the base
    // standard, which no measured face reaches, and no row of this part states a rule for either
    // (ADR 6493).
    base("font/descriptor-extent-unstated"),
    base("font/descent-positive"),
    // A /UseCMap chain that names a map already in it describes no map §9.10.3 can build.
    base("font/to-unicode-use-cmap-cycle"),
    // A /ToUnicode stream whose filter refuses its bytes, and a /UseCMap naming none of Adobe's
    // published maps, describe no map §9.10.3 can read.
    base("font/to-unicode-not-decoded"),
    base("font/to-unicode-use-cmap-unknown"),
    // `pdf_colour`'s readers (ADR 6397). A shading is built where a page is drawn, so this class
    // reaches a check on the terms of the interpreter's own tolerances above.
    base("colour/shading-matrix-malformed"),
    // A colour space's own entries and its profile, each replaced or used as written and said on the
    // page (ADRs 10418 to 10424): the file's departures from the base standard's clause 8.6.
    base("colour/icc-profile-unusable"),
    base("colour/icc-components-mismatched"),
    base("colour/icc-table-passed-over"),
    base("colour/icc-device-class"),
    base("colour/white-point-unusable"),
    base("colour/white-point-not-unit"),
    base("colour/indexed-table-short"),
    base("colour/indexed-hival-past-255"),
    // The same of a profile stream's /N, its alternate, an output intent's profile and a JPEG 2000
    // image's own (ADRs 10477 and 10478).
    base("colour/icc-components-unusable"),
    base("colour/icc-alternate-mismatched"),
    base("model/output-intent-profile-unusable"),
    base("model/output-intent-profile-doubted"),
    base("colour/family-named-in-short"),
    base("model/jpx-profile-unusable"),
];

/// Section 6.2.11.4.1's row: every font a content stream renders embeds its program.
pub(crate) const EMBEDDED: &str = "fonts/font-programs-embedded";

/// Section 5.1's row for the font maps this reader read past: a `/ToUnicode` that is no stream
/// or holds entries that do not read, an `/Encoding` or `/BaseEncoding` name the base standard
/// does not predefine, a malformed `/Differences`, an encoding `CMap` with entries that do not
/// read (ADR 3570, ADR 3781, ADR 3804).
pub(crate) const MAPS_READ: &str = "fonts/font-maps-read-as-written";

/// Section 6.2.11.6's row: a nonsymbolic `TrueType` font names one of the two encodings ISO 19005
/// admits for it.
pub(crate) const TRUETYPE_ENCODING: &str = "fonts/non-symbolic-truetype-uses-a-standard-encoding";

/// Section 6.2.11.5's row: the widths the dictionary states agree with the program's.
pub(crate) const WIDTHS_AGREE: &str = "fonts/widths-agree-with-the-program";

/// Every bound the reader crates keep, by its stable name ([`pdf_syntax::BoundClass::name`]):
/// a cut of any of them reads as [`NOT_FULLY_READ`] (ADR 4397).
///
/// A list rather than a table of rows, because the owner's answer to Q1746 fixes the reading of
/// every cut — "not fully read", never a breach of the base standard — and a column of rows would
/// admit the reading it forbids. The closing gate of ADR 3477 holds this list to every crate's
/// `bound_classes!` declarations.
pub static CUTS: &[&str] = &[
    "archive/embedded-document-depth",
    "archive/field-parent-chain",
    "archive/optional-content-order-depth",
    "archive/optional-content-order-entries",
    "archive/page-tree-depth",
    "archive/page-tree-nodes",
    "archive/separation-comparison-depth",
    "archive/separation-comparison-pairs",
    "archive/survey-actual-text-bytes",
    "archive/survey-identifiers",
    "archive/survey-inline-depth",
    "archive/survey-mark-depth",
    "archive/survey-observations",
    "archive/survey-saved-states",
    "archive/survey-shown-bytes",
    "archive/survey-space-depth",
    "archive/survey-stream-depth",
    "archive/survey-streams",
    "archive/survey-tokens",
    "colour/function-program-bytes",
    "colour/function-program-instructions",
    "colour/function-tree-functions",
    "colour/function-tree-values",
    "colour/icc-clut-entries",
    "colour/icc-curve-points",
    "colour/icc-profile-bytes",
    "colour/icc-tags",
    "font/cff-private-dict-bytes",
    "font/cmap-array-steps",
    "font/cmap-chain-depth",
    "font/cmap-chain-entries",
    "font/cmap-codespace-ranges",
    "font/cmap-operands",
    "font/cmap-ranges",
    "font/cmap-singles",
    "font/sfnt-table-bytes",
    "font/to-unicode-operands",
    "font/to-unicode-ranges",
    "font/to-unicode-singles",
    "model/action-array-entries",
    "model/action-name-bytes",
    "model/content-array-elements",
    "model/content-object-depth",
    "model/content-stream-bytes",
    "model/content-token-bytes",
    "model/displayed-text-bytes",
    "model/document-scripts",
    "model/fdf-copied-bytes",
    "model/fdf-embedded-bytes",
    "model/fdf-embedded-files",
    "model/fdf-field-tree-depth",
    "model/fdf-field-tree-entries",
    "model/fdf-fields",
    "model/fdf-matched-bytes",
    "model/fdf-pages",
    "model/fdf-templates",
    "model/fdf-text-bytes",
    "model/inline-image-lookahead",
    "model/inline-image-value",
    "model/listed-files",
    "model/moved-coordinates",
    "model/optional-content-order-depth",
    "model/optional-content-order-entries",
    "model/outline-depth",
    "model/outline-items",
    "model/page-tree-depth",
    "model/page-tree-nodes",
    "model/related-name-bytes",
    "model/resident-bytes",
    "model/structure-children",
    "model/structure-depth",
    "model/structure-destination-depth",
    "model/structure-destination-entries",
    "model/structure-items",
    "model/visibility-expression-depth",
    "model/visibility-expression-entries",
    "model/window-words",
    "syntax/filter-chain-stages",
    "syntax/reference-chain-depth",
    "syntax/refused-decode-bytes",
    "syntax/revision-table-entries",
    "syntax/tree-depth",
    "syntax/tree-key-bytes",
    "syntax/tree-objects",
    "syntax/tree-pairs",
    "syntax/whole-file-scan-bytes",
];

// The bounds this crate's own walks keep against a hostile file, each a cut on the document's
// channel when a walk runs out of it, and so read by [`CUTS`] as "not fully read" like every other
// crate's (ADR 4393, `doc/questions/A1746`). The figures are argued beside each walk (ADR 5613).
pdf_syntax::bound_classes! {
    /// Embedded documents nested that ISO 19005-2 section 6.8's row, and ISO 19005-4 section
    /// 6.9's, judge one inside another (ADR 9657).
    EMBEDDED_DOCUMENT_DEPTH = "archive/embedded-document-depth",
        "embedded documents nested, per document judged",
        "the document nested deeper than the bound is held to its declaration of a part alone, \
         and what it embeds is not read";
    /// Links of a field's `/Parent` chain climbed for an entry ISO 32000-2 §12.7.4.1 makes
    /// inheritable (ADR 9558).
    FIELD_PARENT_CHAIN = "archive/field-parent-chain",
        "links of the /Parent chain climbed, per field and inheritable entry",
        "the entry is not looked for past the bound, and the field is taken as inheriting none";
    /// Pairs of indirect objects entered comparing two `Separation` parameters (ISO 19005-2
    /// section 6.2.4.4; review 2500, W09).
    SEPARATION_COMPARISON_PAIRS = "archive/separation-comparison-pairs",
        "pairs of indirect objects entered, per comparison of two Separation parameters",
        "the pairs past the allowance are not compared, and the two parameters are taken as the \
         same";
    /// How deep one comparison of two `Separation` parameters nests.
    SEPARATION_COMPARISON_DEPTH = "archive/separation-comparison-depth",
        "levels of arrays, dictionaries and streams nested, per comparison of two Separation \
         parameters",
        "the values nested deeper than the bound are not compared, and are taken as the same";
    /// Nested arrays entered collecting the groups one `/Order` references (ISO 19005-2 section
    /// 6.9; review 2500, W09).
    OPTIONAL_CONTENT_ORDER_ENTRIES = "archive/optional-content-order-entries",
        "nested arrays entered, per reading of one configuration's /Order",
        "the /Order arrays past the allowance are not read, and the groups only they reference \
         are not reported missing";
    /// How deep one `/Order` nests, as this crate reads it.
    OPTIONAL_CONTENT_ORDER_DEPTH = "archive/optional-content-order-depth",
        "levels of nested arrays, per reading of one configuration's /Order",
        "the /Order arrays nested deeper than the bound are not read, and the groups only they \
         reference are not reported missing";
    /// Levels of ISO 32000-2 §7.7.3.2's page tree the page tree rows walk (ADR 9631).
    PAGE_TREE_DEPTH = "archive/page-tree-depth",
        "levels of the page tree, per walk of it",
        "the nodes past the bound are judged by no page tree row, and no node above them is held \
         to the leaves it counts";
    /// Nodes of the page tree the page tree rows visit (ADR 9631).
    PAGE_TREE_NODES = "archive/page-tree-nodes",
        "nodes of the page tree visited, per walk of it",
        "the nodes past the allowance are judged by no page tree row, and no node above them is \
         held to the leaves it counts";
    /// Content-stream tokens read surveying one document ([`crate::survey`]). ISO 19005-2 section
    /// 6.2.2 and ISO 19005-4 section 6.2.2 bind every content stream, so a survey this or any
    /// other bound stopped has not judged the file whole (ADR 9583).
    SURVEY_TOKENS = "archive/survey-tokens",
        "content-stream tokens, per survey of one document's pages",
        "the content past the allowance is not read, and no requirement judges what it does";
    /// How deep the survey follows a stream one content stream invokes.
    SURVEY_STREAM_DEPTH = "archive/survey-stream-depth",
        "levels of forms, patterns and glyph procedures nested, per page",
        "the streams nested deeper than the bound are not read, and no requirement judges what \
         they do";
    /// Nested content streams the survey opens.
    SURVEY_STREAMS = "archive/survey-streams",
        "nested content streams opened, per survey of one document's pages",
        "the nested streams past the allowance are not read, and no requirement judges what they \
         do";
    /// Distinct observations the survey keeps.
    SURVEY_OBSERVATIONS = "archive/survey-observations",
        "distinct observations kept, per survey of one document's pages",
        "the observations past the allowance are dropped, and no requirement reads them";
    /// Graphics states the survey saves in one stream.
    SURVEY_SAVED_STATES = "archive/survey-saved-states",
        "graphics states saved by q, per content stream",
        "the states past the bound are not saved, and what the operators after the q that saved \
         them do is read in another state than theirs";
    /// Marked-content sequences the survey keeps open.
    SURVEY_MARK_DEPTH = "archive/survey-mark-depth",
        "marked-content sequences open at once, per survey of one document's pages",
        "the sequences nested deeper than the bound are not followed, and the text they enclose \
         is taken as covered by replacement text";
    /// Bytes of distinct shown strings the survey keeps.
    SURVEY_SHOWN_BYTES = "archive/survey-shown-bytes",
        "bytes of distinct shown strings kept, per survey of one document's pages",
        "the strings past the allowance are not kept, and no requirement judges the codes only \
         they show";
    /// Bytes of distinct `/ActualText` strings the survey keeps.
    SURVEY_ACTUAL_TEXT_BYTES = "archive/survey-actual-text-bytes",
        "bytes of distinct ActualText strings kept, per survey of one document's pages",
        "the entries past the allowance are not kept, and no requirement judges their characters";
    /// How deep the survey reads a dictionary written into a content stream's operands.
    SURVEY_INLINE_DEPTH = "archive/survey-inline-depth",
        "levels of arrays and dictionaries nested, per dictionary written inline",
        "the values nested deeper than the bound are not read";
    /// How deep the survey reads a colour space.
    SURVEY_SPACE_DEPTH = "archive/survey-space-depth",
        "levels of colour spaces nested, per colour space",
        "the spaces nested deeper than the bound are not read, and no requirement judges their \
         use";
    /// Marked-content identifiers kept for one shown string, where a requirement asks for them.
    SURVEY_IDENTIFIERS = "archive/survey-identifiers",
        "marked-content identifiers kept, per shown string holding a private-use character",
        "the showings past the bound are not asked for replacement text";
}

/// What a cut means to a verdict: the requirements were judged over a reading that stopped at one
/// of the reader's own bounds, and the file past it was not read.
pub const NOT_FULLY_READ: &str = "not fully read: the reader stopped at a bound of its own, and \
                                  what lies past it was judged by no requirement";

/// Whether a cut of the bound named `bound` is one this crate reads, as [`NOT_FULLY_READ`].
#[must_use]
pub fn reads_cut(bound: &str) -> bool {
    CUTS.contains(&bound)
}

/// A class that breaches section 5.1 alone.
const fn base(class: &'static str) -> Mapped {
    Mapped {
        class,
        breaches: ONLY_THE_BASE_STANDARD,
    }
}

/// A class that breaches section 5.1 and `more`.
const fn rows(class: &'static str, more: &'static [&'static str]) -> Mapped {
    Mapped {
        class,
        breaches: Breaches::Rows(more),
    }
}

/// A class that breaches nothing, for `why`.
const fn no_row(class: &'static str, why: &'static str) -> Mapped {
    Mapped {
        class,
        breaches: Breaches::NoRow(why),
    }
}

/// What the class named `class` breaches; `None` for a class the table does not name, which the
/// closing gate forbids and which is read as section 5.1 alone meanwhile — a repair this crate
/// has not classified is still a repair.
#[must_use]
pub fn breaches(class: &str) -> Option<Breaches> {
    MAPPING
        .iter()
        .find(|mapped| mapped.class == class)
        .map(|mapped| mapped.breaches)
}

/// Whether a repair of the class named `class` breaches the requirement `row`.
#[must_use]
pub fn breaches_row(class: &str, row: &str) -> bool {
    match breaches(class) {
        Some(Breaches::NoRow(_)) => false,
        Some(Breaches::Rows(more)) => row == BASE_STANDARD || more.contains(&row),
        None => row == BASE_STANDARD,
    }
}

/// Every row any class names besides section 5.1, once each.
#[must_use]
pub fn rows_named() -> BTreeSet<&'static str> {
    MAPPING
        .iter()
        .filter_map(|mapped| match mapped.breaches {
            Breaches::Rows(more) => Some(more.iter().copied()),
            Breaches::NoRow(_) => None,
        })
        .flatten()
        .collect()
}

/// The classes of repair that are about an indirect object's own definition and name that object: where
/// its entry places it, and a value in an object stream that is a reference alone (ISO 32000-2 §7.5.4,
/// §7.5.7). What is wrong inside a definition's bytes, its header or its `endobj`, is placed by its
/// offset in the file.
const OF_A_DEFINITION: &[&str] = &[
    "syntax/xref-offset-searched",
    "syntax/object-stream-member-a-reference",
];

/// The document's log with each repair placed at the object that holds the value (ADR 10388).
///
/// The reader records a repair of a value under the number it was asked for, which may be a link to
/// the object the repair was made in (ISO 32000-2 §7.3.10). A repair of the link's own definition stays
/// at the link ([`OF_A_DEFINITION`]).
pub(crate) fn placed_at_the_value(document: &Document) -> Vec<Repair> {
    let mut told = BTreeSet::new();
    document
        .repairs()
        .into_iter()
        .map(|repair| {
            if OF_A_DEFINITION.contains(&repair.class.name) {
                repair
            } else {
                Repair::new(repair.class, at_the_value(document, repair.at))
            }
        })
        // The log holds one entry for a class at a place, and two links may lead to one.
        .filter(|repair| told.insert((repair.class.name, repair.at)))
        .collect()
}

/// Where the document's readings stopped at a bound, each placed at the object that holds the value,
/// as [`placed_at_the_value`] places a repair.
pub(crate) fn cuts_at_the_value(document: &Document) -> Vec<Cut> {
    let mut told: Vec<Cut> = Vec::new();
    for mut cut in document.cuts() {
        cut.at = at_the_value(document, cut.at);
        if !told.contains(&cut) {
            told.push(cut);
        }
    }
    told
}

/// `site` with the object it names, if any, the one that holds the value.
fn at_the_value(document: &Document, site: Site) -> Site {
    let place = |named| document.place_of(named).0;
    match site {
        Site::Object(id) => Site::Object(place(id)),
        Site::Within(id, offset) => Site::Within(place(id), offset),
        Site::Content(Some(id)) => Site::Content(Some(place(id))),
        Site::WholeFile | Site::Offset(_) | Site::Content(None) => site,
    }
}

/// Records, against the requirement `row`, every repair in the document's log that breaches it.
///
/// The document is read whole first ([`Examination::read_whole`]), because the reader records a
/// repair when it makes it and makes it when an object is asked for: a log read before the whole
/// file was would be the log of whatever earlier rows happened to look at.
pub(crate) fn record_logged(exam: &Examination<'_>, row: &str, findings: &mut Findings) {
    exam.read_whole();
    for repair in placed_at_the_value(exam.document) {
        record_repair(&repair, row, findings);
    }
}

/// Records `repair` against the requirement `row` where its class breaches it: one entry of
/// [`record_logged`], for a row that passes over some repairs of a class by what it reads from
/// the file.
pub(crate) fn record_repair(repair: &Repair, row: &str, findings: &mut Findings) {
    if breaches_row(repair.class.name, row) {
        findings.record(place(repair), what(repair));
    }
}

/// [`record_logged`] narrowed to repairs placed at one of `objects`: a row whose population is a
/// subset of the file — the fonts a content stream renders — fails only for a repair made in an
/// object of that subset, where section 5.1 fails for every one (ADR 3565).
pub(crate) fn record_logged_at(
    exam: &Examination<'_>,
    row: &str,
    objects: &BTreeSet<ObjectId>,
    findings: &mut Findings,
) {
    exam.read_whole();
    for repair in placed_at_the_value(exam.document) {
        let placed = match repair.at {
            Site::Object(id) | Site::Within(id, _) | Site::Content(Some(id)) => Some(id),
            Site::Offset(_) | Site::WholeFile | Site::Content(None) => None,
        };
        if placed.is_some_and(|id| objects.contains(&id)) && breaches_row(repair.class.name, row) {
            findings.record(place(&repair), what(&repair));
        }
    }
}

/// ISO 19005-2 section 5.1 and ISO 19005-4 section 5.1: the base standard, over the log.
pub(crate) fn adheres_to_the_base_standard(exam: &Examination<'_>, findings: &mut Findings) {
    record_logged(exam, BASE_STANDARD, findings);
}

/// Where a finding about `repair` is placed.
fn place(repair: &Repair) -> Where {
    match repair.at {
        Site::Object(id) | Site::Within(id, _) | Site::Content(Some(id)) => Where::object(id),
        Site::Offset(offset) => Where::file().named(format!("byte {offset}")),
        Site::WholeFile | Site::Content(None) => Where::file(),
    }
}

/// What a finding about `repair` says: the class's name and what was read instead.
fn what(repair: &Repair) -> String {
    format!(
        "{} ({}): {}",
        repair.class.name, repair.class.clause, repair.class.read_instead
    )
}

/// Decodes every stream of `objects`, the codec of an image excepted, so that a stream whose
/// filters stop short is in the log whether or not a row asked for its data.
///
/// `keep` is handed each stream this decodes whole with the data it decoded to, so that a reader
/// wanting the same data later can be given it rather than decode it a second time (ADR 6085). An
/// image codec's stream is not handed over: what its codec produces is samples, which no reader
/// of this crate lexes.
pub(crate) fn decode_every_stream<'o>(
    document: &Document,
    objects: impl IntoIterator<Item = &'o (ObjectId, Object)>,
    mut keep: impl FnMut(ObjectId, &Stream, &Arc<[u8]>),
) {
    for (id, object) in objects {
        let Object::Stream(stream) = object else {
            continue;
        };
        if document.image_codec(stream).is_some() {
            let _ = document.image_stream_reported(stream);
        } else if let Ok(decoded) = document.decoded_stream_data_reported(stream) {
            keep(*id, stream, &decoded.data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Breaches, MAPPING, breaches, rows_named};

    /// Every class `pdf_font` declares is mapped, and every row a font class names is one this
    /// crate's table holds (ADR 3565): the font half of ADR 3477's closing gate.
    #[test]
    fn every_font_class_is_mapped_to_rows_the_table_holds() {
        for class in pdf_font::repair::CLASSES {
            assert!(breaches(class.name).is_some(), "{} is unmapped", class.name);
        }
        let held: std::collections::BTreeSet<_> =
            crate::table::requirements().map(|row| row.id).collect();
        for row in rows_named() {
            assert!(held.contains(row), "{row} is no row of the table");
        }
        for mapped in MAPPING {
            if mapped.class.starts_with("font/") {
                assert!(
                    pdf_font::repair::CLASSES
                        .iter()
                        .any(|class| class.name == mapped.class),
                    "{} is no class pdf_font declares",
                    mapped.class
                );
                if let Breaches::NoRow(why) = mapped.breaches {
                    assert!(
                        why.len() > 1,
                        "{} is mapped to no row without a reason",
                        mapped.class
                    );
                }
            }
        }
    }
}
