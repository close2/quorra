//! ISO 32000-2 §12.7.8's Forms Data Format: a second file that says what this form holds.
//!
//! §12.7.8.1 states what FDF is for, and the last of its three uses is the one that reaches a
//! screen:
//!
//! > FDF can be used when submitting form data to a server, receiving the response, and
//! > incorporating it into the interactive form. It can also be used to export form data to
//! > stand-alone files that can be stored, transmitted electronically, and imported back into
//! > the corresponding PDF interactive form.
//!
//! *Incorporating it into the interactive form* is a display change and nothing else: §12.7.4.3
//! lays a field's value out from its `/DA` string, and importing replaces the value it lays out.
//! That is the whole reason this module exists in a renderer — the same argument §12.7.6.3's
//! reset-form action was implemented under (ADR 0087), one step further along. A reset makes a
//! field's value its own `/DV`; an import makes it a value from *another file*.
//!
//! # An FDF file is read by the machinery already here
//!
//! §12.7.8.1: "FDF is based on PDF; it uses the same syntax and has essentially the same file
//! structure". So [`pdf_syntax::Document`] opens one — its lexer, its parser, its object model
//! and its recovery-by-scanning all apply unchanged — and the four differences the clause lists
//! are all *relaxations*: no cross-reference table is required, there are no incremental
//! updates, the body is one required object, and a stream length is direct. A reader that
//! survives a damaged PDF survives all four.
//!
//! Two things are genuinely FDF's own and are handled here. The header is `%FDF-1.n` rather
//! than `%PDF-n.m` (§12.7.8.2.2), which `pdf_syntax::xref` now recognises so that §7.5.2's
//! "byte offsets shall be calculated from the PERCENT SIGN" measures from the right sign; and
//! the object hierarchy's root is Table 245's `/FDF` dictionary rather than §7.7.2's catalog.
//!
//! # What importing *is*, in one sentence the clause writes down
//!
//! §12.7.8.3.2:
//!
//! > Unless otherwise indicated in the table, importing a field causes the values of the entries
//! > in the FDF field dictionary to replace those of the corresponding entries in the field with
//! > the same fully qualified name in the target document.
//!
//! Two halves, and both are load-bearing. *Replace* is why [`Import`] is a set of overrides
//! rather than a patch applied to the file: nothing here writes to the target document, exactly
//! as nothing writes a reset. *The same fully qualified name* is why [`FdfField::name`] is built
//! by concatenating `/T` down the `/Kids` chain with §12.7.4.2's full stop — an FDF file states
//! its fields as a tree and a target document matches them by the flattened name.
//!
//! The words "unless otherwise indicated" are the flag entries, and Table 249 indicates
//! precisely: `/Ff` replaces, `/SetFf` and `/ClrFf` modify, and "\[t]his entry shall be ignored
//! if an `Ff` entry is present". [`FlagChange`] is that arithmetic, once, for both the field
//! flags and the widget's annotation flags.
//!
//! Table 246's `/Pages` is *not* on that list: §12.7.8.3.3's templates name pages this document
//! already holds, under §12.7.7's `/Templates` name tree, so adding one costs a name lookup and
//! no page content at all. [`crate::view::ViewState`] holds the result and a viewer shows them
//! after the document's own pages.
//!
//! # An FDF file may carry FDF files, and each of them is a file
//!
//! Table 246's `/EmbeddedFDFs` is "\[a]n array of file specifications … representing other FDF
//! files embedded within this one", an ordinary PDF 1.4 entry with no deprecation marker of any
//! kind. Each element is §7.11's specification over §7.11.4's embedded file stream, and what
//! comes out of the stream is an FDF file — so it is decoded and read by [`FormsData::read`],
//! whole, with its own `/Encoding` and its own `/Status`. [`FormsData::files`] is the nesting in
//! the order an import applies it and [`match_to_document`] is where that order becomes the
//! import.
//!
//! What ISO 32000-2 deprecates is the *encrypted* form — Table 247's `/EncryptionRevision`, whose
//! revision 1 is a 40-bit RC4 key derived from a padded user-supplied password — and an embedded
//! FDF stating that entry is refused by name on [`FormsData::owed`]. The prose above Table 247
//! is ambiguous about which of the two the deprecation governs; Errata Collection 3 Issue #173
//! settles it as the encryption's, and `doc/errata-read.md` records the strike. ADR 1185.
//!
//! # What is read and not applied, and why each
//!
//! Every one of these is *named* on [`FormsData::owed`] rather than skipped, which is principle
//! 3's requirement:
//!
//! - **Table 252's `/Rename`** decides which fully qualified name a template's fields answer to
//!   afterwards, and the clause says outright that the flag "does not define a renaming
//!   algorithm". It is read here; the save renames the fields it carries onto a template page
//!   by a rule of this program's (ADR 6157), and the values a `true` states are applied to those
//!   copies, on the screen and in the save (ADR 6205).
//! - **`/JavaScript`** (Table 248) is read into [`FormsData::scripts`] and is not on this list:
//!   its scripts reach this document's fields and this viewer's state, which is the side of
//!   `CLAUDE.md`'s script exclusion that is in scope, so `crate::view::ViewState::import` runs
//!   them in Table 248's order where a host supplied a runner (ADRs 1904, 2816). Only a script it
//!   cannot read is named here.
//! - **`/Differences`** is the target document's own incremental updates, carried for a server:
//!   Table 246 gives the stream to a submission, so that a signature reaches the
//!   server with it, and Table 240's bit 7 is the one flag that asks for it. No
//!   clause tells a reader importing the FDF to append those bytes to the file it has open, so
//!   the import says they are there and does nothing with them.
//! - **`/APRef` naming another file**: Table 253's `/F` makes the page a *document* named, which
//!   is §12.7.6.4's hazard — the bytes may come only from a directory a person supplied
//!   (ADR 1155) — and this crate has no filesystem and must not acquire one. A reference stating
//!   **no** `/F` is a different entry: Table 253 says "\[i]f this entry is absent, it shall be
//!   assumed that the page resides in the associated PDF file", so the page is one *this*
//!   document holds under §12.7.7, and `crate::view::ViewState::import` makes the widget's
//!   appearance out of it (ADR 1235).
//!
//! Table 249's `/RV`, `/IF`, `/AP`, `/A` and `/AA` are **not** among them. A rich text string is a
//! text string and an icon fit dictionary states names, numbers and a boolean and nothing else, so
//! each crosses whole: the first replaces Table 228's `/RV` on the field ([`Import::rich_value`],
//! ADR 1648), the second Table 192's `/IF` on the widget (ADR 1186). The other three cross by
//! `carry`, which is the rule below (ADR 1223).
//!
//! # How an entry whose value lives in the other file crosses
//!
//! Table 249's `/AP` streams, its `/A` and `/AA` action dictionaries and Table 254's whole
//! annotation dictionaries all name objects of the **FDF** file, and §12.7.8.3.2 says their
//! values replace the target document's. A value that is an indirect reference into another file
//! is not a value this document can hold, so `carry` resolves every reference and copies what
//! it finds in its place: what crosses is a tree of direct objects that names nothing of the
//! other file. `pdf_syntax::Document` therefore stays immutable and singular — the interpreter
//! never holds two documents — and the copy lives in the log beside it
//! (`crate::view::ViewState`). ADR 1223.
//!
//! # No corpus document exercises any of this
//!
//! Not one of the 974 pdf.js documents carries an import-data action and none is accompanied by
//! an FDF file, which trap 8 says is the ordinary case for a clause rather than a reason to
//! skip it: a corpus finds what documents contain, not what the specification says. The tests
//! below are therefore synthetic and state one rule apiece.

use pdf_syntax::{Allowance, Depth, Dictionary, Document, Mode, Object, ObjectId, Site, Walk};

use crate::repair;

/// Most fields flattened out of one FDF file — its `/Fields` tree, its templates' trees and its
/// embedded files' together, since templates and embedded files may name one `/Fields` array by
/// reference and a bound per tree would multiply by how often they do (review 2496, B03).
///
/// A form a person fills in has tens of fields and a generated one has thousands; a file
/// claiming more than this is making a reader work rather than describing a form.
pub(crate) const MAX_FIELDS: usize = 65536;

/// How deep the `/Kids` chain is followed.
///
/// §12.7.4.2's fully qualified name is built by concatenation, so a chain this long describes a
/// name no interface could show. The bound is also what makes a `/Kids` cycle terminate — Table
/// 249 permits a *direct* child, so a cycle needs an indirect one, and a file may write one.
pub(crate) const MAX_FIELD_DEPTH: usize = 64;

/// Field dictionaries entered walking one FDF file's `/Fields` trees, named or not (ADR 4396),
/// over the same whole file [`MAX_FIELDS`] is counted over.
///
/// [`MAX_FIELDS`] counts the fields the trees yield; this counts the work of finding them, which a
/// tree of nameless intermediate nodes makes without yielding any. It is the walks' figure, far
/// past any form's tree and far short of a hang in the window's own process, where an import
/// runs (`doc/questions/A1743`).
const MAX_FIELD_TREE_ENTRIES: u64 = pdf_syntax::walk::WALK_ENTRIES;

/// Most annotations listed from one FDF file's `/Annots`.
pub(crate) const MAX_ANNOTATIONS: usize = 4096;

/// Most Table 251 pages read out of one FDF file, its embedded files' included.
///
/// A file adding more pages than this to a document is not composing a form.
const MAX_PAGES: u64 = 4096;

/// Most Table 252 templates read out of one FDF file, its embedded files' included.
///
/// Sixteen to a page at [`MAX_PAGES`]: a page is one template's page and the rest overlay it,
/// and a figure per page would let a file name one `/Templates` array from every page and be read
/// `MAX_PAGES` times over (review 2496, B03).
const MAX_TEMPLATES: u64 = 16 * MAX_PAGES;

/// Most bytes of field names, template page names and `/Opt` text decoded out of one FDF file
/// (review 2496, B04).
///
/// Each partial name and each option is a text string the file states once and may name from
/// any number of places by reference, so what this counts is what the reader *decodes*, and it
/// is charged before the decode. A qualified name is charged as well, twice, since it is kept
/// on the field and carried down to its children. Sixteen mebibytes is [`MAX_EMBEDDED_BYTES`]'s
/// figure and its reasoning: far past any form's names and choices, far short of what exhausts a
/// reader.
const MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;

/// Bytes the field values of one import may hold once matched, each field's held once per widget
/// of its name ([`match_to_document`]; review 2496's B13, ADR 6119).
///
/// `MAX_FIELDS` bounds the fields and `MAX_TEXT_BYTES` their text, both per file, and
/// neither bounds the product with the document's widgets: one name stated 2^16 times, each
/// with a long `/Opt`, met by a field of a thousand widgets, is 6.5×10^7 copies. A valid import
/// states each name once and holds each field's text once per widget, so four times the most
/// text one file decodes admits every such import a form could be the target of. A choice of
/// this program's, not a figure the standard states.
pub const MAX_MATCHED_BYTES: u64 = 4 * MAX_TEXT_BYTES;

/// Most bytes held by the values copied out of one FDF file (ADR 9862).
///
/// What crosses is copied ([`carry`]), and any number of fields may name one object by reference,
/// each with a copy of its own; so the file's length bounds nothing here and each element of a
/// copy is charged before it is made. [`MAX_MATCHED_BYTES`]'s figure, for the same kind of
/// product: past two and a half million elements, where an artwork's resources or an ink stroke
/// states thousands. A choice of this program's, not a figure the standard states.
///
/// It is also what a save may write for those copies beyond the length of the file they came out of
/// ([`Copied`]).
const MAX_COPIED_BYTES: u64 = MAX_MATCHED_BYTES;

/// Most FDF files read out of Table 246's `/EmbeddedFDFs`, counted over the whole nesting.
///
/// The standard states no number here and nothing it requires a reader to carry states one
/// either (trap 38), so this is a bound on *work* and says so: an FDF file that carries more
/// than this many other FDF files inside it has stopped describing one form's data.
const MAX_EMBEDDED_FILES: u64 = 64;

/// How deep `/EmbeddedFDFs` is followed.
///
/// An embedded FDF is §7.11.4's stream *inside* the file that names it, so each level is strictly
/// contained in the one above and a cycle cannot be written the way a `/Kids` cycle can. What a
/// file can still write is a nesting whose decoded size grows at every level, which is why the
/// depth is bounded as well as the bytes.
const MAX_EMBEDDED_DEPTH: usize = 8;

/// Most bytes decoded out of embedded FDF streams, counted over the whole nesting.
///
/// The budget is shared across the nesting rather than applied per stream, because what a
/// decompression bomb costs is the total and not any one of its parts (`CLAUDE.md` principle 3).
/// Sixteen mebibytes is far past any form's field data and far short of what exhausts a reader.
const MAX_EMBEDDED_BYTES: u64 = 16 * 1024 * 1024;

/// How many indirect references one carried entry may follow (ADR 1223).
///
/// Every reference [`carry`] follows costs one of these, so this is the total work a single
/// `/AP`, `/A`, `/AA` or annotation dictionary can ask of the copy — which is what makes a
/// `/Next` chain that loops, or a resource graph that fans out, terminate. The standard states no
/// number here and nothing it requires a reader to carry states one either (trap 38), so this is
/// a bound on *work* and says so.
const MAX_CARRIED_REFERENCES: usize = 4096;

/// How many bytes of stream data one carried entry may bring across.
///
/// A push-button's appearance is artwork; the images and fonts its `/Resources` name are the rest
/// of it. Sixteen mebibytes is far past any button and far short of what exhausts a reader —
/// [`MAX_EMBEDDED_BYTES`]'s reasoning, one clause along.
const MAX_CARRIED_BYTES: usize = 16 * 1024 * 1024;

/// How deep a carried object's own structure is followed.
///
/// The reference budget above bounds the *number* of objects; this bounds a single direct
/// structure, which an FDF file may nest as deeply as its parser allowed.
pub(crate) const MAX_CARRY_DEPTH: usize = 32;

/// Why an FDF file could not be read at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormsDataError {
    /// The trailer's `/Root` names no dictionary (§12.7.8.2.4, Table 244).
    #[error("the FDF trailer's /Root does not resolve to a dictionary")]
    NoCatalog,
    /// The catalog states no `/FDF` dictionary, which Table 245 makes its one required entry.
    #[error("the FDF catalog has no /FDF dictionary, which Table 245 requires")]
    NotFormsData,
}

/// One FDF file, read.
#[derive(Debug, Clone, PartialEq)]
pub struct FormsData {
    /// Table 245's `/Version`, "\[t]he version of the FDF specification to which this FDF file
    /// conforms … if later than the version specified in the file's header".
    ///
    /// A name in the file rather than a number, which the table says in as many words: "\[t]he
    /// value of this entry is a name object, not a number".
    pub version: Option<String>,
    /// The version this file **conforms to**, which is the ranking §12.7.8.3.1's Table 245 states
    /// and not the entry alone.
    ///
    /// > If the header specifies a later version, or if this entry is absent, the document
    /// > conforms to the version specified in the header.
    ///
    /// So the answer is the later of the two, and [`Self::version`] alone is the entry rather
    /// than the meaning — a distinction that carries no modal verb and that a sweep reading verbs
    /// cannot see (ADR 0919). §7.7.2's `/Version` against §7.5.2's header is the identical
    /// construction one clause family over, so this **is** [`pdf_syntax::Document::version`]
    /// rather than a second copy of its arithmetic: one rule, one place, and an FDF written as
    /// §7.5.6's chain of updates reaches the version the last revision reached (ADR 1171).
    ///
    /// `None` where the file states neither, which is a file that never said.
    pub conforms_to: Option<pdf_syntax::Version>,
    /// Table 246's `/F`: "\[t]he source file or target file", as the file spells it.
    ///
    /// A name for a person, not a path this program will open — the same position `/UF` and
    /// `/F` take in [`crate::attachment`]. A caller deciding whether this FDF belongs with the
    /// document it has open compares it, and [`Self::identifier`] is the stronger comparison.
    ///
    /// Read through [`crate::file_spec::FileSpec`], so §7.11.1's two forms both arrive and Table
    /// 43's `/UF` outranks its `/F` the way that table says. `None` for a specification that
    /// names no file at all, which Table 240 bit 14's embedded form is: there the file is the
    /// `/EF` stream, and [`Self::owed`] is where that is said.
    pub source: Option<String>,
    /// Table 246's `/ID`, "an array of two byte strings constituting a file identifier … taken
    /// from the ID entry in the file's trailer dictionary".
    ///
    /// §14.4 makes the first element permanent and the second a version, so a caller checking
    /// that an FDF belongs to a document compares the first and learns from the second whether
    /// the document has been revised since the data was exported.
    pub identifier: Option<[Vec<u8>; 2]>,
    /// Table 246's `/Fields`, flattened to §12.7.4.2's fully qualified names.
    pub fields: Vec<FdfField>,
    /// Table 246's `/Status`: "\[a] status string that shall be displayed indicating the result
    /// of an action, typically a submit-form action".
    ///
    /// *Shall be displayed* — so this is not diagnostics, it is a message the server sent to the
    /// person at the screen, and a caller that drops it has lost the file's whole answer.
    pub status: Option<String>,
    /// Table 246's `/Encoding`, which decides how a value's bytes become characters.
    pub encoding: Encoding,
    /// Table 254's annotations, read and drawn by nothing.
    pub annotations: Vec<FdfAnnotation>,
    /// Table 246's `/Pages`: the template pages this file adds to the target document.
    pub pages: Vec<FdfPage>,
    /// Table 246's `/Target`, "\[t]he name of a browser frame in which the underlying PDF
    /// document shall be opened".
    pub target: Option<String>,
    /// Table 246's `/EmbeddedFDFs`, each read as the FDF file it is, in the array's order.
    ///
    /// §12.7.8.3.1's Table 246 states the entry:
    ///
    /// > ( Optional; PDF 1.4 ) An array of file specifications (see 7.11, "File specifications")
    /// > representing other FDF files embedded within this one (7.11.4, "Embedded file streams").
    ///
    /// An FDF file rather than a payload, so it is read by [`FormsData::read`] like any other and
    /// arrives here whole — its own `/Encoding`, its own `/Status`, its own fields. That matters
    /// for more than tidiness: `/Encoding` is stated per file and decides how *that* file's field
    /// names and values become characters, so an embedded FDF decoded under the outer file's
    /// entry would be read in the wrong character set.
    ///
    /// [`Self::files`] is this file and everything under it in the order an import applies them,
    /// and [`match_to_document`] is where that order becomes the import. ADR 1185.
    pub embedded: Vec<FormsData>,
    /// Table 246's `/JavaScript`, Table 248's ECMAScript dictionary: scripts "defined globally at
    /// the document level", run around the import by `crate::view::ViewState::import` where a
    /// host has supplied a runner (ADR 2816).
    pub scripts: FdfScripts,
    /// What this file states and this program does not act on, each by name.
    ///
    /// Not errors and not silences: a file may carry all of them and still import its values
    /// correctly. The module comment argues each one.
    pub owed: Vec<&'static str>,
}

/// ISO 32000-2 §12.7.8.3.1, Table 248: the ECMAScript dictionary of an FDF file.
///
/// > The dictionary may contain scripts defining ECMAScript functions for use by other scripts in
/// > the document, as well as scripts that shall be executed immediately before and after the FDF
/// > file is imported.
///
/// Each script is §7.9.2.2's text string, read from a text string or a text stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FdfScripts {
    /// `/Doc`'s name and script pairs, in the array's order: scripts that "shall be added to those
    /// already defined in the name dictionary and shall then be executed before the script defined
    /// in the Before entry is executed".
    pub doc: Vec<(String, String)>,
    /// `/Before`: "executed just before the FDF file is imported".
    pub before: Option<String>,
    /// `/After`: "executed just after the FDF file is imported".
    pub after: Option<String>,
    /// `/AfterPermsReady`: "executed after the FDF file is imported and the usage rights in the
    /// PDF document have been determined".
    pub after_perms_ready: Option<String>,
}

impl FdfScripts {
    /// How many scripts the dictionary holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.doc
            .len()
            .saturating_add(usize::from(self.before.is_some()))
            .saturating_add(usize::from(self.after.is_some()))
            .saturating_add(usize::from(self.after_perms_ready.is_some()))
    }

    /// Whether the dictionary holds no script.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Table 248's dictionary read; a script that is neither a text string nor a text stream this
/// program can decode within [`crate::view::MAX_SCRIPT_BYTES`] is named in `owed` rather than run
/// half-read.
fn read_scripts(document: &Document, entry: &Object, owed: &mut Vec<&'static str>) -> FdfScripts {
    let resolved = document.resolve(entry);
    let Some(dictionary) = resolved.as_dict() else {
        if !resolved.is_null() {
            owed.push("/JavaScript: not a Table 248 ECMAScript dictionary");
        }
        return FdfScripts::default();
    };
    let mut unread = false;
    let mut script = |object: &Object| -> Option<String> {
        let bytes = match document.resolve(object) {
            Object::String(bytes) => Some(bytes.to_vec()),
            // Decoded no further than a script may be long, whatever the stream holds.
            Object::Stream(stream) => document
                .decoded_within(&stream, crate::view::MAX_SCRIPT_BYTES)
                // not a repair: a script this reader does not read is named in `owed`.
                .ok()
                .map(|decoded| decoded.data.to_vec()),
            _ => None,
        };
        let read = bytes
            .filter(|bytes| bytes.len() <= crate::view::MAX_SCRIPT_BYTES)
            .map(|bytes| pdf_syntax::text_string(&bytes));
        unread |= read.is_none();
        read
    };
    let mut entry = |key: &str| dictionary.get(key).and_then(&mut script);
    let before = entry("Before");
    let after = entry("After");
    let after_perms_ready = entry("AfterPermsReady");
    let mut doc = Vec::new();
    let mut unpaired = false;
    if let Some(pairs) = document.get_key(dictionary, "Doc").as_array() {
        for pair in pairs.chunks(2) {
            let [name, text] = pair else {
                unpaired = true;
                break;
            };
            let Object::Name(name) = document.resolve(name) else {
                unpaired = true;
                continue;
            };
            if let Some(text) = script(text) {
                doc.push((String::from_utf8_lossy(name.as_bytes()).into_owned(), text));
            }
        }
    }
    if unread || unpaired {
        owed.push(
            "/JavaScript: a Table 248 script that is not a text string or text stream this \
             program reads within its bound",
        );
    }
    FdfScripts {
        doc,
        before,
        after,
        after_perms_ready,
    }
}

/// Table 246's `/Encoding`: how an FDF field's value, option or name is encoded.
///
/// The entry's condition is as important as its value. It applies to a string "that does not
/// begin with the Unicode prefix ZERO WIDTH NO-BREAK SPACE (U+FEFF)" — and §7.9.2.2.1 spells
/// that prefix two ways, the UTF-16BE marker 254 255 and the UTF-8 marker 239 187 191, of which
/// it says "\[t]hese three bytes represent the Unicode byte order marker". A string carrying either
/// is decoded as a text string whatever this says (ADR 7695).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Encoding {
    /// The table's default, and §7.9.2.2's own answer for a string with no marker.
    #[default]
    PdfDocEncoding,
    /// `utf_8`: a string with no U+FEFF prefix is UTF-8 without one (ADR 2983).
    Utf8,
    /// `utf_16`: a string with no U+FEFF prefix is UTF-16 without a byte order mark, which is
    /// read big-endian — the order §7.9.2.2.1 gives every UTF-16 text string, and the only one
    /// a string carrying no mark can state (ADR 2983).
    Utf16,
    /// Strings already in §7.9.2.2's text-string form, as XFDF's reader builds them from its
    /// UTF-8 file (XFDF section 5.5.2); no FDF file names this.
    TextStrings,
    /// One of the table's four registered character sets — `Shift_JIS`, `BigFive`, `GBK`,
    /// `UHC` — named and not decoded.
    ///
    /// Each is a character set standard published elsewhere, and carrying its table here is the
    /// same decision Table 116's predefined `CMap`s are refused under: guessing produces
    /// plausible text that says something else. A value in one of these is reported rather than
    /// mojibake.
    Registered(String),
}

impl Encoding {
    /// Table 246's four named values, plus the two the clause says are Unicode.
    fn read(name: Option<&[u8]>) -> Self {
        match name {
            None | Some(b"PDFDocEncoding") => Self::PdfDocEncoding,
            Some(b"utf_8") => Self::Utf8,
            Some(b"utf_16") => Self::Utf16,
            Some(other) => Self::Registered(String::from_utf8_lossy(other).into_owned()),
        }
    }

    /// Decodes one of this file's strings, or says which character set it would take.
    ///
    /// The marker test is the clause's: a string beginning U+FEFF, in UTF-16BE's two bytes or
    /// UTF-8's three, is a text string by §7.9.2.2.1 and this entry does not reach it. Everything else takes `/Encoding`, which
    /// applies to it "any FDF field value or option \[...] or field name that is a string and
    /// does not begin with the Unicode prefix ZERO WIDTH NO-BREAK SPACE (U+FEFF)": its default
    /// is [`pdf_syntax::text_string()`]'s own reading, and `utf_8` and `utf_16` read the bytes
    /// as those forms.
    fn decode(&self, bytes: &[u8]) -> Result<String, Refusal> {
        const UTF16BE_MARKER: [u8; 2] = [254, 255];
        const UTF8_MARKER: [u8; 3] = [239, 187, 191];
        if bytes.starts_with(&UTF16BE_MARKER) || bytes.starts_with(&UTF8_MARKER) {
            return Ok(pdf_syntax::text_string(bytes));
        }
        match self {
            Self::PdfDocEncoding | Self::TextStrings => Ok(pdf_syntax::text_string(bytes)),
            Self::Utf8 => std::str::from_utf8(bytes)
                .map(str::to_owned)
                .map_err(|_| Refusal::Malformed),
            Self::Utf16 => {
                let (units, odd) = bytes.as_chunks::<2>();
                if !odd.is_empty() {
                    return Err(Refusal::Malformed);
                }
                char::decode_utf16(units.iter().map(|unit| u16::from_be_bytes(*unit)))
                    .collect::<Result<String, _>>()
                    .map_err(|_| Refusal::Malformed)
            }
            Self::Registered(_) => Err(Refusal::NoTable),
        }
    }

    /// Whether a string this encoding decodes must be rewritten before anything else reads it.
    ///
    /// The value and the options travel on as the file's own objects, and everything downstream
    /// reads a string through §7.9.2.2's text-string rule; under `utf_8` or `utf_16` the same
    /// bytes mean something else, so the decoded text is carried as a text string instead.
    fn transcodes(&self) -> bool {
        matches!(self, Self::Utf8 | Self::Utf16)
    }

    /// One of this file's strings as a §7.9.2.2 text string — the string itself, shared, where the
    /// encoding is that rule already.
    fn as_text_string(&self, stated: &std::sync::Arc<[u8]>) -> Result<Object, Refusal> {
        if matches!(self, Self::PdfDocEncoding | Self::TextStrings) {
            return Ok(Object::String(stated.clone()));
        }
        let text = self.decode(stated)?;
        if self.transcodes() {
            Ok(Object::String(
                pdf_syntax::text_string::encode_text_string(&text).into(),
            ))
        } else {
            Ok(Object::String(stated.clone()))
        }
    }
}

/// Why a string of an FDF file could not be read under its `/Encoding`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// One of Table 246's registered character sets, which this program carries no table for.
    NoTable,
    /// Bytes that are not the `utf_8` or `utf_16` form the file says they are.
    Malformed,
    /// A copy past what one FDF file's values may hold ([`MAX_COPIED_BYTES`]) or one entry may
    /// carry ([`Carried`]).
    PastTheCopies,
}

/// The entries of Table 249 a [`Refusal`] is named on: the two Table 246's `/Encoding` governs.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// `/T`.
    Name,
    /// `/V`.
    Value,
}

impl Refusal {
    /// The sentence [`FdfField::owed`] carries for this refusal on `entry`.
    fn sentence(self, entry: Entry) -> &'static str {
        match (self, entry) {
            (Self::NoTable, Entry::Name) => "/T in a character set this program has no table for",
            (Self::NoTable, Entry::Value) => "/V in a character set this program has no table for",
            (Self::Malformed, Entry::Name) => "/T: bytes that are not the file's /Encoding",
            (Self::Malformed, Entry::Value) => "/V: bytes that are not the file's /Encoding",
            (Self::PastTheCopies, Entry::Name) => {
                "/T: a name larger than this reader copies out of an FDF file"
            }
            (Self::PastTheCopies, Entry::Value) => {
                "/V: a value larger than this reader copies out of an FDF file"
            }
        }
    }
}

/// Table 249's `/V` as the field's value: copied so that it names nothing of the FDF file, its
/// strings read under the file's `/Encoding`.
///
/// A multiple-selection choice's value is an array of its options' strings, and each is one "FDF
/// field value" the entry governs. A string the encoding rewrites is a new one in every field that
/// names it, so its rewriting is charged as a copy, before it is made.
fn field_value(
    reading: &mut Reading<'_>,
    stated: &Object,
    at: Site,
) -> Result<Option<Object>, Refusal> {
    let own = own_value(reading, stated, at).ok_or(Refusal::PastTheCopies)?;
    let encoding = reading.encoding;
    let mut in_text_strings = |item: &Object| match item {
        Object::String(bytes) => {
            // UTF-16 takes at most two bytes for one of UTF-8.
            if encoding.transcodes() && !charge_copy(reading, bytes.len().saturating_mul(2), at) {
                return Err(Refusal::PastTheCopies);
            }
            encoding.as_text_string(bytes)
        }
        other => Ok(other.clone()),
    };
    match &own {
        Object::Null => Ok(None),
        Object::Array(items) if encoding.transcodes() => items
            .iter()
            .map(in_text_strings)
            .collect::<Result<Vec<Object>, Refusal>>()
            .map(|items| Some(Object::Array(items.into()))),
        other => in_text_strings(other).map(Some),
    }
}

/// One field of an FDF file. Table 249.
#[derive(Debug, Clone, PartialEq)]
pub struct FdfField {
    /// §12.7.4.2's fully qualified name, built from every `/T` on the path to this field.
    ///
    /// Table 249 makes `/T` required, and a field without one has no name to match against the
    /// target document — so such a node contributes its `/Kids` and nothing of its own.
    pub name: String,
    /// Table 249's `/V`, "\[t]he field's value, whose format varies depending on the field type".
    ///
    /// Held as the object the file states rather than a string, because the format is the field
    /// type's: a text field's value is a string, a check box's is a name, a list box's is an
    /// array. §12.7.4.3 already knows how to lay out each of them, which is the point.
    pub value: Option<Object>,
    /// `/Ff`, `/SetFf` and `/ClrFf` as the one arithmetic they describe.
    pub flags: FlagChange,
    /// `/F`, `/SetF` and `/ClrF`: the same arithmetic over §12.5.3's annotation flags.
    pub annotation_flags: FlagChange,
    /// Table 249's `/Opt`, "\[r]equired; choice fields only", as the strings it presents.
    ///
    /// Each element is "\[a] text string representing one of the available options" or "\[a]
    /// two-element array consisting of a text string … and a default appearance string"; the
    /// first element of the pair is the option either way, which is what this holds.
    pub options: Option<Vec<String>>,
    /// Table 249's `/IF`, "\[a]n icon fit dictionary … specifying how to display a button field's
    /// icon within the annotation rectangle of its widget annotation".
    ///
    /// Held as the dictionary the file states, because Table 250's four entries are names,
    /// numbers and a boolean — nothing in it reaches an object of the FDF file, so the dictionary
    /// carries across to the target document whole. That is what separates this entry from the
    /// other four Table 249 states beside it, and [`FdfField::owed`] names those. ADR 1186.
    pub icon_fit: Option<Dictionary>,
    /// Table 249's `/AP`, "\[a]n appearance dictionary specifying the appearance of a push-button
    /// field", carried into this document's own space by `carry`.
    ///
    /// The table's own exception is what makes this entry different from every other appearance
    /// dictionary a reader meets: its `/N`, `/R` and `/D` entries "shall all be streams", and
    /// those streams are objects of the **FDF** file. So the value that replaces the widget's
    /// `/AP` is a *copy*, whose `/Resources` and everything under them came across with it —
    /// after which nothing in it names the other file and the interpreter holds one document, as
    /// it always did. ADR 1223.
    ///
    /// `None` where the field states no `/AP`, and also where the copy exceeded its budget, which
    /// [`FdfField::owed`] names.
    pub appearance: Option<Dictionary>,
    /// Table 249's `/APRef`, as the Table 253 named page references its `/N`, `/R` and `/D` hold.
    ///
    /// The entry is "\[a] dictionary holding references to external PDF files containing the pages
    /// to use for the appearances of a push-button field", "similar to an appearance dictionary …
    /// except that the values of the N, R , and D entries shall all be named page reference
    /// dictionaries". So what is read here is a name per appearance state, and resolving it is
    /// `crate::view::ViewState::import`'s — the name is looked up in the **target** document's
    /// §12.7.7 trees, which this reader of the FDF file has not got.
    ///
    /// Empty where the field states no `/APRef`, and **also where it states an `/AP`**: Table 249
    /// says "\[t]his entry shall be ignored if an AP entry is present." ADR 1235.
    pub appearance_reference: Vec<(&'static str, crate::named_page::Reference)>,
    /// Table 249's `/A` and `/AA`, carried by `carry` and held under those two key names.
    ///
    /// A dictionary rather than two fields because that is exactly what §12.6.3 and Table 197
    /// read: `crate::action::for_annotation` takes an *annotation dictionary* and applies the one
    /// precedence rule between the two entries, so what an import has to supply is a dictionary
    /// stating whichever of them the FDF file stated. §12.7.8.3.2's replacing sentence does the
    /// rest — an imported `/A` replaces the widget's `/A`, an imported `/AA` replaces its `/AA`,
    /// and an entry the file does not state leaves the widget's standing. ADR 1223.
    ///
    /// `None` where the field states neither, and where the copy exceeded its budget.
    pub actions: Option<Dictionary>,
    /// Table 249's `/RV`, "\[a] rich text string, as in Adobe XML Architecture, XML Forms
    /// Architecture (XFA) Specification, version 3.3", decoded as §7.9.2.2's text string.
    ///
    /// A text string names nothing in the FDF file, so it crosses whole, and Table 228's `/RV` on
    /// the target field is the corresponding entry it replaces. `None` where the field states
    /// none, which leaves the target's own `/RV` standing — the replacing sentence is about the
    /// entries the FDF field states. ADR 1648.
    pub rich_value: Option<String>,
    /// What this field states and this program does not apply, by entry name.
    pub owed: Vec<&'static str>,
}

impl FdfField {
    /// Whether the field states an entry Table 226 lets the fields below it inherit: `/V`, or a
    /// change of `/Ff`.
    fn states_what_children_inherit(&self) -> bool {
        self.value.is_some() || self.flags != FlagChange::Unchanged
    }

    /// The entries stated here that belong to one field's widget or to one field's own text, and
    /// that no field below inherits (§12.7.4.1 has the inheritable ones "designated as such").
    fn entries_of_a_widget(&self) -> impl Iterator<Item = &'static str> {
        [
            (self.annotation_flags != FlagChange::Unchanged, "/F"),
            (self.options.is_some(), "/Opt"),
            (self.icon_fit.is_some(), "/IF"),
            (self.appearance.is_some(), "/AP"),
            (!self.appearance_reference.is_empty(), "/APRef"),
            (self.actions.is_some(), "/A or /AA"),
            (self.rich_value.is_some(), "/RV"),
        ]
        .into_iter()
        .filter_map(|(stated, entry)| stated.then_some(entry))
    }
}

/// Table 249's three-entry pattern for a flag word, which appears twice in that table.
///
/// The table states the precedence itself, for both triples: `/SetFf` and `/ClrFf` "shall be
/// ignored if an `Ff` entry is present", and `/SetF` and `/ClrF` likewise. So the three entries
/// are one decision with three shapes rather than three independent overrides — which is why
/// this is an enum and why [`Self::applied_to`] is the only place the arithmetic is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlagChange {
    /// None of the three entries is present: the target document's own flags stand.
    #[default]
    Unchanged,
    /// `/Ff` or `/F`, which "shall replace that of the … entry in the form's corresponding"
    /// dictionary.
    Replace(i64),
    /// `/SetFf` then `/ClrFf`, in that order — "\[i]f a `SetFf` entry is also present … it shall
    /// be applied before this entry".
    Modify {
        /// Bits to turn on: "\[b]its equal to 1 in `SetFf` shall cause the corresponding bits in
        /// `Ff` to be set to 1".
        set: i64,
        /// Bits to turn off, applied second.
        clear: i64,
    },
}

/// Said where a flag entry of Table 249 is present and is not an integer.
const NOT_AN_INTEGER_FLAG: &str =
    "/Ff, /SetFf, /ClrFf, /F, /SetF or /ClrF: not the integer Table 249 requires, read as absent";

impl FlagChange {
    /// Table 249's `/Ff`, `/SetFf` and `/ClrFf` for one field, with the table's own precedence.
    ///
    /// An entry present and not an integer is read as absent, and `owed` says so: the FDF
    /// reader's repairs are said to the person importing it, whose report `owed` is (ADR 3621).
    fn read(
        document: &Document,
        field: &Dictionary,
        [replace, set, clear]: [&str; 3],
        owed: &mut Vec<&'static str>,
    ) -> Self {
        let mut integer = |key: &str| {
            let stated = document.get_key(field, key);
            let flags = document.integer(&stated, Site::WholeFile);
            if flags.is_none() && !stated.is_null() {
                push_once(owed, NOT_AN_INTEGER_FLAG);
            }
            flags
        };
        if let Some(flags) = integer(replace) {
            return Self::Replace(flags);
        }
        let set_bits = integer(set);
        let clear_bits = integer(clear);
        match (set_bits, clear_bits) {
            (None, None) => Self::Unchanged,
            // not a repair: Table 249 makes each of the pair optional, and an absent one sets or
            // clears no bit; one of another type was said in `owed` above.
            _ => Self::Modify {
                set: set_bits.unwrap_or_default(),
                clear: clear_bits.unwrap_or_default(),
            },
        }
    }

    /// This change applied to the flag word a target document states.
    #[must_use]
    pub fn applied_to(self, existing: i64) -> i64 {
        match self {
            Self::Unchanged => existing,
            Self::Replace(flags) => flags,
            Self::Modify { set, clear } => (existing | set) & !clear,
        }
    }

    /// This change, then `later` over what it left: the one change the two make together.
    ///
    /// Two imports are two statements about the same flag word, and the later one replaces only
    /// what it states (ADR 3965) — so a later `/SetFf` keeps an earlier one's bits, and a later
    /// `/Ff` replaces them all. For two modifications the clear mask drops the bits the later one
    /// sets, which is what makes `(((e | s1) & !c1) | s) & !c` the single `(e | S) & !C`.
    #[must_use]
    pub fn then(self, later: Self) -> Self {
        match (self, later) {
            (earlier, Self::Unchanged) => earlier,
            (_, Self::Replace(flags)) => Self::Replace(flags),
            (Self::Unchanged, modify @ Self::Modify { .. }) => modify,
            (Self::Replace(flags), Self::Modify { set, clear }) => {
                Self::Replace((flags | set) & !clear)
            }
            (
                Self::Modify {
                    set: earlier_set,
                    clear: earlier_clear,
                },
                Self::Modify { set, clear },
            ) => Self::Modify {
                set: (earlier_set & !earlier_clear) | set,
                clear: (earlier_clear & !set) | clear,
            },
        }
    }

    /// Whether this change leaves every flag word it is applied to alone.
    #[must_use]
    pub fn is_unchanged(self) -> bool {
        self == Self::Unchanged
    }
}

/// One page an FDF file adds to the target document. Table 251.
///
/// §12.7.8.3.3 makes this a *composition*: a page is made of one or more templates, each of
/// which is a page the target document already holds under a name (§12.7.7). So an FDF file
/// carrying pages does not carry any page content — it names pages that are already there.
#[derive(Debug, Clone, PartialEq)]
pub struct FdfPage {
    /// Table 251's `/Templates`, "\[r]equired", the named pages that serve as templates on it.
    pub templates: Vec<FdfTemplate>,
    /// Whether Table 251's optional `/Info` page information dictionary is present.
    ///
    /// The table says only that it "shall contain additional information about the page" and
    /// names not one entry, so there is nothing to read and something to say.
    pub has_info: bool,
}

/// One template on an FDF page. Table 252.
#[derive(Debug, Clone, PartialEq)]
pub struct FdfTemplate {
    /// Table 252's `/TRef`, "\[r]equired", the named page reference specifying its location.
    pub reference: crate::named_page::Reference,
    /// Table 252's `/Fields`, "\[a]n array of references to FDF field dictionaries … describing
    /// the root fields that shall be imported (those with no ancestors in the field hierarchy)".
    ///
    /// *Imported*, which is into the target document — the same act §12.7.8.3.2 defines and the
    /// same §12.7.4.2 names it matches on. Which fields they land on is Table 252's `/Rename` to
    /// decide, not this entry.
    pub fields: Vec<FdfField>,
    /// Table 252's `/Rename`, **default `true`**.
    ///
    /// The flag decides what happens to a template field whose name a field of the target
    /// document already has, and a template added by reference to a page this document already
    /// holds makes that every one of them. §12.7.8.3.3's Table 252 states both branches:
    ///
    /// > If this flag is true , fields with such conflicting names shall be renamed to guarantee
    /// > their uniqueness. If false , the fields shall not be renamed; this results in multiple
    /// > fields with the same name in the target document. Each time the FDF file provides
    /// > attributes for a given field name, all fields with that name shall be updated.
    ///
    /// The `false` branch is exactly what [`crate::view::ViewState::import`] does — one value per
    /// name, applied to every widget of that name — and is applied. The `true` branch asks for
    /// *new fields* under names this document does not have: the save writes them as copies of
    /// the template's fields on the page it appends (ADR 6157), and the values `/Fields` states
    /// are those copies' — held per appended page beside the document's own, drawn on that page
    /// and written onto the copies (ADR 6205) — never the document's fields of the same name,
    /// which the flag exists to leave alone.
    pub rename: bool,
}

/// One annotation carried by an FDF file. Table 254 over §12.5.6's own dictionaries.
///
/// §12.7.8.1: FDF "can be used to define a container for annotations that are separate from the
/// PDF document to which they apply", which is why a page number is part of the annotation
/// rather than of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct FdfAnnotation {
    /// Table 254's `/Page`: "the page of the source document to which the annotation is
    /// attached", zero-based as every page index in this tree is.
    pub page: Option<usize>,
    /// §12.5.2's `/Subtype`, as the file spells it.
    ///
    /// Table 246 excludes six of Table 171's types from an FDF file — `Link`, `Movie`,
    /// `Widget`, `PrinterMark`, `Screen` and `TrapNet` — and this keeps whatever the file wrote,
    /// because a reader that silently drops an excluded subtype has hidden a malformed file.
    pub subtype: Option<String>,
    /// The annotation dictionary, **carried** into this document's own space by `carry`.
    ///
    /// §12.7.8.3.4 states one entry of its own and everything else in the dictionary is §12.5's,
    /// read by the clauses that read any annotation — so what stops one being drawn is only that
    /// its `/AP` and its resources are objects of the FDF file. `carry` is that answer: the
    /// copy names nothing of the other file, and `crate::view::ViewState::import` puts it on the
    /// page Table 254's `/Page` states. ADR 1223.
    ///
    /// `None` where the copy exceeded its budget, which [`FormsData::owed`] names.
    ///
    /// Two entries are never in it: Table 172's `/Popup` and Table 186's `/Parent`. Each is "an
    /// indirect reference" to another annotation, which a copy cannot be, so they cross as
    /// [`Self::popup`] and [`Self::parent`] and the import writes them as references to the
    /// objects it gives the two annotations (ADR 1297).
    pub dictionary: Option<Dictionary>,
    /// Table 172's `/Popup`: where in the same file's annotations the popup annotation this one
    /// opens is.
    pub popup: Option<usize>,
    /// Table 186's `/Parent`: where in the same file's annotations the annotation this popup
    /// belongs to is.
    pub parent: Option<usize>,
}

impl FormsData {
    /// Reads an FDF file's catalog and everything under it.
    ///
    /// `document` is an FDF file opened by [`pdf_syntax::Document`], which §12.7.8.1 makes the
    /// right reader for one.
    ///
    /// # Errors
    ///
    /// [`FormsDataError::NoCatalog`] where the trailer's `/Root` resolves to no dictionary, and
    /// [`FormsDataError::NotFormsData`] where that dictionary has no `/FDF` — which is how a PDF
    /// handed to this function identifies itself as one.
    pub fn read(document: &Document) -> Result<Self, FormsDataError> {
        Self::read_within(document, &mut Budget::of(document), 0)
    }

    /// The same, under the budget Table 246's `/EmbeddedFDFs` nesting is read within.
    ///
    /// `depth` is how many `/EmbeddedFDFs` arrays were followed to reach this file, so the
    /// outermost is 0. The budget is one object for the whole nesting — see [`Budget`].
    fn read_within(
        document: &Document,
        budget: &mut Budget,
        depth: usize,
    ) -> Result<Self, FormsDataError> {
        let catalog = document.catalog().map_err(|_| FormsDataError::NoCatalog)?;
        let Some(fdf) = document.get_key(&catalog, "FDF").as_dict().cloned() else {
            return Err(FormsDataError::NotFormsData);
        };

        let encoding = Encoding::read(
            document
                .get_key(&fdf, "Encoding")
                .as_name()
                .map(|name| name.as_bytes().to_vec())
                .as_deref(),
        );

        let mut owed = Vec::new();
        let mut reading = Reading {
            document,
            encoding: &encoding,
            budget,
            owed: &mut owed,
            fields: Vec::new(),
        };
        let fields = read_field_tree(&mut reading, &document.get_key(&fdf, "Fields"));
        let pages = read_pages(&mut reading, &document.get_key(&fdf, "Pages"));
        if pages
            .iter()
            .flat_map(|page| &page.templates)
            .any(|template| !template.fields.is_empty())
        {
            owed.push("/Fields on a template: fields of the template's own field hierarchy");
        }
        if pages.iter().any(|page| page.has_info) {
            owed.push("/Info on a page: a dictionary Table 251 names no entry of");
        }
        // Table 246 states two exclusions between these three entries, and both are rules about
        // a *writer*: "[t]his entry and the Pages entry shall not both be present" of `/Fields`
        // and of `/Status`. A reader meeting a file that breaks them has data it can use and no
        // clause telling it which to prefer, so both are read and the contradiction is named.
        if !pages.is_empty() && !fields.is_empty() {
            owed.push("/Fields and /Pages are both present, which Table 246 forbids");
        }
        if !pages.is_empty() && !document.get_key(&fdf, "Status").is_null() {
            owed.push("/Status and /Pages are both present, which Table 246 forbids");
        }

        // Table 246 types `/F` as a "file specification", and §7.11.1 gives that two forms:
        // "either a string or a dictionary". Read through [`crate::file_spec::FileSpec`] so that
        // both arrive, which matters because this program writes the second one itself — Table
        // 240 bit 14's `EmbedForm` makes `/F` "a file specification containing an embedded file
        // stream representing the PDF file from which the FDF is being submitted", and a reader
        // that saw only the string form would read that file as naming no source at all.
        let source = crate::file_spec::FileSpec::parse(document, &document.get_key(&fdf, "F"));

        let annotations = read_annotations(
            document,
            &document.get_key(&fdf, "Annots"),
            &mut budget.copies,
            &mut owed,
        );
        let embedded = read_embedded(document, &fdf, budget, depth, &mut owed);
        let scripts = read_scripts(document, &document.get_key(&fdf, "JavaScript"), &mut owed);
        if !document.get_key(&fdf, "Differences").is_null() {
            owed.push("/Differences: the target document's own incremental updates");
        }
        // §12.7.8.3.4's own requirement is Table 254's `/Page`, "[t]he ordinal page number on
        // which this annotation shall appear", and an annotation stating none names no page to
        // appear on. One whose dictionary the copy budget stopped states nothing to draw. Both
        // are named; the rest are placed by `crate::view::ViewState::import` (ADR 1223).
        if annotations
            .iter()
            .any(|annotation| annotation.page.is_none())
        {
            owed.push("/Annots: an annotation with no Table 254 /Page, which names no page");
        }
        if annotations
            .iter()
            .any(|annotation| annotation.dictionary.is_none())
        {
            owed.push("/Annots: an annotation larger than this reader copies out of an FDF file");
        }
        // §7.11.4's embedded file, which for an FDF is the whole source document: read as a
        // statement that it is there rather than extracted, because nothing here opens a second
        // document out of the first.
        if source.as_ref().is_some_and(|spec| spec.embedded) {
            owed.push("/F: a file specification carrying the source document as an embedded file");
        }

        let stated = document.get_key(&catalog, "Version");
        let stated = stated.as_name();
        Ok(Self {
            version: stated.map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
            conforms_to: document.version(),
            source: source
                .as_ref()
                .and_then(crate::file_spec::FileSpec::display_name),
            identifier: fdf
                .get("ID")
                .and_then(|entry| pdf_syntax::serialize::stated_identifier(document, entry)),
            fields,
            // Table 246 types `/Status` a PDFDocEncoded string, §7.9.2.3, so a leading
            // 254 255 is two characters of that encoding and selects no Unicode form.
            status: document
                .get_key(&fdf, "Status")
                .as_string()
                .map(pdf_syntax::pdf_doc_encoded_string),
            encoding,
            annotations,
            pages,
            target: document
                .get_key(&fdf, "Target")
                .as_string()
                .map(pdf_syntax::text_string),
            embedded,
            scripts,
            owed,
        })
    }

    /// This file and every file embedded in it, in the order an import applies them.
    ///
    /// Outermost first, then each of Table 246's `/EmbeddedFDFs` in the array's own order and
    /// everything under it — which is what "in turn" means for a nesting, and what
    /// [`match_to_document`] walks. A later file's statement about a widget is the later
    /// statement, exactly as a second import of a second file would be.
    #[must_use]
    pub fn files(&self) -> Vec<&Self> {
        let mut out = Vec::new();
        self.collect_files(&mut out);
        out
    }

    /// [`Self::files`]'s walk, which is pre-order and nothing else.
    fn collect_files<'a>(&'a self, into: &mut Vec<&'a Self>) {
        into.push(self);
        for embedded in &self.embedded {
            embedded.collect_files(into);
        }
    }

    /// Every `/Status` this file and its embedded files state, in [`Self::files`]'s order.
    ///
    /// Table 246 makes the entry "\[a] status string that shall be displayed", and an embedded FDF
    /// is an FDF — so a status inside one is a message to the person at the screen on the same
    /// sentence's authority, and a caller that displayed only the outermost would have dropped it.
    #[must_use]
    pub fn statuses(&self) -> Vec<&str> {
        self.files()
            .into_iter()
            .filter_map(|file| file.status.as_deref())
            .collect()
    }

    /// Whether this file names the document it belongs to, and agrees with it.
    ///
    /// §14.4's file identifier is two byte strings, of which the first "shall be a permanent
    /// identifier based on the contents of the file at the time it was originally created" — so
    /// comparing the first elements answers "is this the same document", and the second answers
    /// "is it the same revision", which this deliberately does not ask: a form filled in against
    /// one revision is still that form's data.
    ///
    /// `None` where either file states no `/ID`, which is a question that cannot be asked rather
    /// than an answer of no.
    #[must_use]
    pub fn belongs_to(&self, target: &Document) -> Option<bool> {
        let mine = self.identifier.as_ref()?;
        let theirs = pdf_syntax::serialize::permanent_identifier(target)?;
        Some(mine[0] == theirs)
    }
}

/// What one outermost FDF file is allowed to cost, its whole `/EmbeddedFDFs` nesting included:
/// files and bytes embedded, and the fields, templates, pages and text read out of all of them.
///
/// One object for the whole nesting rather than one per level: a file that embeds two FDFs each
/// embedding two more has written four decodes, and a per-level bound would let it write as many
/// as it liked. `CLAUDE.md` principle 3 — "\[m]emory safety is not enough" — is why the bytes are
/// counted at all, since every one of them is a decode this reader performs on the file's say-so.
///
/// Instances of the one allowance type (ADR 4394), scoped to the outermost FDF file: a file
/// is charged when it is reached, whether or not it opens, and its bytes when they are decoded.
/// The rest are the same reasoning one level in (review 2496, B03): a template or an embedded file
/// may name a `/Fields` array another already named, so an allowance per tree is multiplied by
/// however often the file repeats the name, and only one per file bounds what the file can ask.
struct Budget {
    /// FDF files read out of embedded streams.
    files: Allowance,
    /// Bytes decoded out of embedded streams.
    bytes: Allowance,
    /// Fields listed.
    fields: Counted,
    /// Field dictionaries entered by the `/Fields` walks, handed from walk to walk.
    entries: Counted,
    /// Bytes of names and options decoded.
    text: Counted,
    /// What the values copied out of the files hold, and what a save writes for them.
    copies: Copied,
    /// Table 251 pages read.
    pages: Counted,
    /// Table 252 templates read.
    templates: Counted,
}

impl Budget {
    /// The allowance of `document` and its whole nesting, as the `MAX_` figures above state it.
    fn of(document: &Document) -> Self {
        Self {
            files: Allowance::new(&repair::FDF_EMBEDDED_FILES, MAX_EMBEDDED_FILES),
            bytes: Allowance::new(&repair::FDF_EMBEDDED_BYTES, MAX_EMBEDDED_BYTES),
            // not a repair: usize is at most 64 bits on every target this builds for, and the
            // figure is 2^16 whatever it is.
            fields: Counted::new(&repair::FDF_FIELDS, MAX_FIELDS as u64),
            entries: Counted::new(&repair::FDF_FIELD_TREE_ENTRIES, MAX_FIELD_TREE_ENTRIES),
            text: Counted::new(&repair::FDF_TEXT_BYTES, MAX_TEXT_BYTES),
            copies: Copied::of(document),
            pages: Counted::new(&repair::FDF_PAGES, MAX_PAGES),
            templates: Counted::new(&repair::FDF_TEMPLATES, MAX_TEMPLATES),
        }
    }
}

/// What decoding a stream into what is left of an allowance came to
/// ([`decoded_within_what_is_left`]).
enum Within {
    /// Every byte of it, which is to be charged.
    Decoded(std::sync::Arc<[u8]>),
    /// More than was left: a charge of this many bytes is refused.
    Past(usize),
    /// The stream does not decode, whatever the allowance.
    Undecodable,
}

/// Decodes `stream` no further than `left` has room for.
///
/// **The charge is for the work, so the work is bounded by it**: a stream decoded whole and then
/// charged costs up to the document's own limit, a gibibyte, for each time a file names it past
/// the allowance, and one whose text comes to nothing would be charged nothing (ADR 9928).
fn decoded_within_what_is_left(
    document: &Document,
    stream: &pdf_syntax::Stream,
    left: &Allowance,
) -> Within {
    // not a repair: a figure past what this machine can address bounds nothing it could hold.
    let most = usize::try_from(left.remaining()).unwrap_or(usize::MAX);
    match document.decoded_within(stream, most) {
        Ok(decoded) => Within::Decoded(decoded.data),
        Err(pdf_syntax::StreamRefusal::Filter {
            why: pdf_syntax::filter::FilterRefusal::TooLarge { limit },
            ..
        }) if limit == most => Within::Past(most.saturating_add(1)),
        Err(_) => Within::Undecodable,
    }
}

/// One of a [`Budget`]'s allowances that a reading stops at: its first refusal is recorded on the
/// file's channel and named on `owed` (trap 5), and every charge after it is refused, so a cut is
/// said once and what follows it is not read piecemeal.
#[derive(Debug)]
struct Counted {
    /// What is left.
    allowance: Allowance,
    /// Whether a charge has been refused.
    cut: bool,
}

impl Counted {
    /// A fresh allowance of `limit` units of `bound`.
    const fn new(bound: &'static pdf_syntax::BoundClass, limit: u64) -> Self {
        Self {
            allowance: Allowance::new(bound, limit),
            cut: false,
        }
    }

    /// Charges `units` at `at`, and says whether they were admitted.
    fn charge(
        &mut self,
        units: u64,
        at: Site,
        document: &Document,
        owed: &mut Vec<&'static str>,
    ) -> bool {
        if self.cut {
            return false;
        }
        match self.allowance.charge(units, at) {
            Ok(()) => true,
            Err(cut) => {
                self.cut = true;
                push_once(owed, cut.bound.not_read);
                document.record_cut(cut);
                false
            }
        }
    }
}

/// What the values copied out of one file may come to, in the two places they come to anything: in
/// memory, and in the file a save writes.
///
/// **They are two counts because what is shared in memory is not shared in a file** (ADR 10226). A
/// string, a name and a stream's data are held once however many copies there are, and are written
/// out in each; so an array naming one string of a mebibyte ten thousand times holds the places
/// and is written as twenty gigabytes. The first count is charged before an element is copied, the
/// second when the copy is whole and before anything takes it, so a save is never asked to write
/// what the import did not admit: past it the import refuses the entry by name, and nobody's work
/// is in a file that cannot be written.
///
/// What may be written is the length of the file and [`MAX_COPIED_BYTES`] beside it. A file whose
/// values are each used once therefore always fits, whatever its images weigh, and what is left is
/// for what it uses more often.
///
/// One cut stops both: what follows it is refused without being read.
#[derive(Debug)]
struct Copied {
    /// What the copies hold.
    held: Counted,
    /// What a save writes for them.
    written: Counted,
}

impl Copied {
    /// What may be copied out of `document`.
    fn of(document: &Document) -> Self {
        // not a repair: a length past `u64` does not exist on any target this builds for.
        let length = u64::try_from(document.bytes().len()).unwrap_or(u64::MAX);
        Self {
            held: Counted::new(&repair::FDF_COPIED_BYTES, MAX_COPIED_BYTES),
            written: Counted::new(
                &repair::FDF_COPIED_BYTES,
                MAX_COPIED_BYTES.saturating_add(length),
            ),
        }
    }

    /// Whether a charge of either count has been refused.
    const fn is_cut(&self) -> bool {
        self.held.cut || self.written.cut
    }

    /// Charges `bytes` about to be held.
    fn hold(
        &mut self,
        bytes: u64,
        at: Site,
        document: &Document,
        owed: &mut Vec<&'static str>,
    ) -> bool {
        !self.is_cut() && self.held.charge(bytes, at, document, owed)
    }

    /// The most a value may take in the saved file and still be admitted.
    fn left_to_write(&self) -> usize {
        // not a repair: a figure past what this machine can address bounds nothing it could hold.
        usize::try_from(self.written.allowance.remaining()).unwrap_or(usize::MAX)
    }

    /// Charges `bytes` a save will write.
    fn write(
        &mut self,
        bytes: usize,
        at: Site,
        document: &Document,
        owed: &mut Vec<&'static str>,
    ) -> bool {
        // not a repair: a length past `u64` is priced at the most a price can be, and refused.
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        !self.is_cut() && self.written.charge(bytes, at, document, owed)
    }
}

/// Table 246's `/EmbeddedFDFs`, read as the FDF files the entry says they are.
///
/// §12.7.8.3.1's Table 246:
///
/// > ( Optional; PDF 1.4 ) An array of file specifications (see 7.11, "File specifications")
/// > representing other FDF files embedded within this one (7.11.4, "Embedded file streams").
///
/// Three readings are stacked and each is the cell's own: §7.11's file specification, §7.11.4's
/// embedded file stream under its `/EF`, and §12.7.8's FDF file in the bytes that come out. So
/// each element is decoded and then handed to [`FormsData::read_within`], which is the same
/// function that read the file naming it — an embedded FDF is a file, not a fragment.
///
/// **The entry is not deprecated and this reader owes it.** Table 246's cell carries no
/// deprecation marker; what ISO 32000-2 deprecates is the *encrypted* form, which Table 247
/// states as "(Required if the FDF file is encrypted; deprecated in PDF 2.0)" and which the
/// paragraph above that table leaves ambiguous. Errata Collection 3 Issue #173 rewrites that
/// opening so the participle governs FDF file encryption, and `doc/errata-read.md` records it.
/// ADR 1185.
///
/// **An encrypted embedded FDF is refused by name**, which is the whole of what stays unbuilt
/// here: Table 247's revision 1 is a 40-bit RC4 key derived from a padded user-supplied password,
/// and this program has neither the password nor a reason to carry a deprecated key derivation.
/// The refusal is on `owed`, so a person is told which file went unread rather than shown a form
/// silently missing its values (trap 5).
fn read_embedded(
    document: &Document,
    fdf: &Dictionary,
    budget: &mut Budget,
    depth: usize,
    owed: &mut Vec<&'static str>,
) -> Vec<FormsData> {
    let entry = document.get_key(fdf, "EmbeddedFDFs");
    let Some(items) = entry.as_array() else {
        return Vec::new();
    };
    if depth >= MAX_EMBEDDED_DEPTH {
        push_once(
            owed,
            "/EmbeddedFDFs: a nesting deeper than this reader follows",
        );
        return Vec::new();
    }
    let mut out = Vec::new();
    for item in items {
        let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
        if let Err(cut) = budget.files.charge(1, at) {
            document.record_cut(cut);
            push_once(
                owed,
                "/EmbeddedFDFs: more embedded files than this reader reads",
            );
            break;
        }
        let resolved = document.resolve(item);
        let Some(specification) = resolved.as_dict() else {
            continue;
        };
        // §7.11.4.2's `/EF`, whose keys are the same five §7.11.4.1 gives a file specification and
        // which `crate::attachment::read` takes in the same order: the Unicode name first,
        // because Table 43 ranks `/UF` above `/F`.
        let files = document.get_key(specification, "EF");
        let Some(files) = files.as_dict() else {
            push_once(
                owed,
                "/EmbeddedFDFs: a file specification naming a file outside this one",
            );
            continue;
        };
        let Some(stream) = ["UF", "F", "DOS", "Mac", "Unix"]
            .into_iter()
            .find_map(|key| document.get_key(files, key).as_stream().cloned())
        else {
            push_once(
                owed,
                "/EmbeddedFDFs: an /EF dictionary carrying no embedded file stream",
            );
            continue;
        };
        if !document
            .get_key(&stream.dict, "EncryptionRevision")
            .is_null()
        {
            push_once(
                owed,
                "/EmbeddedFDFs: an encrypted FDF, whose Table 247 key derivation is deprecated",
            );
            continue;
        }
        // Charged at what was decoded, which is no more than is left and the byte that passes it.
        let (length, bytes) = match decoded_within_what_is_left(document, &stream, &budget.bytes) {
            Within::Decoded(bytes) => (bytes.len(), Some(bytes)),
            Within::Past(length) => (length, None),
            Within::Undecodable => {
                push_once(
                    owed,
                    "/EmbeddedFDFs: an embedded file stream this reader could not decode",
                );
                continue;
            }
        };
        // not a repair: a widening of the decoded length this reader holds, not a value the file
        // states.
        let length = u64::try_from(length).unwrap_or(u64::MAX);
        if let Err(cut) = budget.bytes.charge(length, at) {
            document.record_cut(cut);
            push_once(
                owed,
                "/EmbeddedFDFs: more embedded bytes than this reader decodes",
            );
            break;
        }
        // Bytes past what was left were refused by the charge above.
        let Some(bytes) = bytes else {
            break;
        };
        let Ok(inner) = Document::open(bytes.to_vec()) else {
            push_once(
                owed,
                "/EmbeddedFDFs: an embedded file this reader could not open",
            );
            continue;
        };
        match FormsData::read_within(&inner, budget, depth.saturating_add(1)) {
            Ok(data) => {
                // The embedded file's own refusals are the outer file's to report, because the
                // one list a caller prints is this one — `viewer_core` puts every entry of it in
                // front of a person, and a refusal held one level down would be a silence.
                for why in &data.owed {
                    push_once(owed, why);
                }
                out.push(data);
            }
            Err(_) => push_once(
                owed,
                "/EmbeddedFDFs: an embedded file that is not forms data",
            ),
        }
    }
    out
}

/// Adds a reason to `owed` unless it is already there.
///
/// A nesting can reach the same refusal at every level, and a person reading a status line is
/// owed the sentence once rather than once per file.
fn push_once(owed: &mut Vec<&'static str>, why: &'static str) {
    if !owed.contains(&why) {
        owed.push(why);
    }
}

/// What one carried entry is allowed to cost, in references followed and in stream bytes.
///
/// One object per entry that crosses, so an FDF file carrying a hundred push-button appearances
/// pays [`MAX_CARRIED_REFERENCES`] for each rather than a hundredth of it — the unit is what a
/// reader would have to refuse, and refusing one button's artwork while drawing the next is the
/// honest answer. See [`carry`].
struct Carried<'a> {
    /// How many more indirect references may be followed.
    references: usize,
    /// How many more bytes of stream data may be brought across.
    bytes: usize,
    /// What the copies of the whole file may come to, which every element of this one is charged to.
    held: &'a mut Copied,
    /// Where a cut of that allowance is named.
    owed: &'a mut Vec<&'static str>,
    /// What states the entry.
    at: Site,
}

impl<'a> Carried<'a> {
    /// One entry's allowance, as [`MAX_CARRIED_REFERENCES`] and [`MAX_CARRIED_BYTES`] state it,
    /// over what is left of `held`.
    const fn new(held: &'a mut Copied, owed: &'a mut Vec<&'static str>, at: Site) -> Self {
        Self {
            references: MAX_CARRIED_REFERENCES,
            bytes: MAX_CARRIED_BYTES,
            held,
            owed,
            at,
        }
    }

    /// One entry of the FDF file being read.
    fn of(reading: &'a mut Reading<'_>, at: Site) -> Self {
        Self::new(&mut reading.budget.copies, reading.owed, at)
    }

    /// Charges `count` elements of `each` bytes about to be copied; `None` where the file's
    /// copies may not hold them.
    fn hold(&mut self, document: &Document, count: usize, each: usize) -> Option<()> {
        // not a repair: a size past u64 is priced at the most a price can be, which the allowance
        // refuses; no value of the file is substituted.
        let bytes = u64::try_from(count.saturating_mul(each)).unwrap_or(u64::MAX);
        self.held
            .hold(bytes, self.at, document, self.owed)
            .then_some(())
    }

    /// Charges what a save writes for `copy`, whole, before anything takes it; `None` where the
    /// file's copies may not come to that much.
    fn write(&mut self, document: &Document, copy: &Object) -> Option<()> {
        let bytes = pdf_syntax::write::written_length(copy, self.held.left_to_write());
        self.held
            .write(bytes, self.at, document, self.owed)
            .then_some(())
    }
}

/// What the pages of one supplied file (Table 253's `/F`) may come to once copied: the allowance
/// [`carried`] charges, over every page one supply brings across (ADRs 9862 and 10226).
///
/// The pages an import makes of this document's own templates are charged to one as well, for what
/// a save writes of them again.
#[derive(Debug)]
pub(crate) struct Copies {
    /// What is left of it.
    copied: Copied,
    /// The cut's own sentence, once. Each refused page is named by the caller, which knows it.
    owed: Vec<&'static str>,
}

impl Copies {
    /// The whole allowance of a supply out of `source`.
    pub(crate) fn of(source: &Document) -> Self {
        Self {
            copied: Copied::of(source),
            owed: Vec::new(),
        }
    }

    /// Charges `bytes` a caller holds beside its copies, decoded page content; `None` where they
    /// are past the allowance.
    pub(crate) fn hold(&mut self, document: &Document, bytes: usize) -> Option<()> {
        Carried::new(&mut self.copied, &mut self.owed, Site::WholeFile).hold(document, bytes, 1)
    }

    /// Charges what a save writes for `object` where the caller puts it, once for each place;
    /// `None` where it is past the allowance, and then nothing may take the object.
    pub(crate) fn write(&mut self, document: &Document, object: &Object) -> Option<()> {
        Carried::new(&mut self.copied, &mut self.owed, Site::WholeFile).write(document, object)
    }

    /// Charges `bytes` a save writes, which the caller has counted.
    pub(crate) fn write_bytes(&mut self, document: &Document, bytes: usize) -> Option<()> {
        self.copied
            .write(bytes, Site::WholeFile, document, &mut self.owed)
            .then_some(())
    }
}

/// Copies one object of an FDF file into an object that names nothing of that file.
///
/// **This is the rule the four Table 249 entries that live in the other file cross by**, and it
/// is what §12.7.8.3.2's own sentence asks for once the entry's value is not a name or a number:
///
/// > Unless otherwise indicated in the table, importing a field causes the values of the entries
/// > in the FDF field dictionary to replace those of the corresponding entries in the field with
/// > the same fully qualified name in the target document.
///
/// *Replace those of the corresponding entries* is a statement about **values**, and a value that
/// is an indirect reference into the FDF file is not a value the target document can hold. So
/// every reference is resolved and its value copied in its place: what comes back is a tree of
/// direct objects, self-contained, which the interpreter reads with no knowledge that a second
/// file ever existed. That is the whole of the design — `pdf_syntax::Document` stays immutable
/// and singular, and the copy lives in the log beside it (`crate::view::ViewState`). ADR 1223.
///
/// **Every element is charged before it is copied**, to one allowance of the whole file: an object
/// two fields name is copied twice, so what a file may ask for is a product of its fields and its
/// values, and no bound on one entry bounds it (ADR 9862). A string's, a name's and a stream's own
/// bytes are shared and cost no memory, but a save writes them in every place, so who takes the
/// whole copy charges that first ([`Carried::write`], ADR 10226).
///
/// `None` where the copy would exceed [`Carried::new`]'s allowance or [`MAX_CARRY_DEPTH`], which
/// is a refusal of the **whole** entry rather than half of it: half an appearance is a button
/// drawn wrong, and a caller that gets `None` names the entry on `owed` instead (trap 5). A
/// `/Next` chain that loops and a resource graph that fans out both end here, because each hop
/// spends one of the references.
///
/// **A stream whose bytes could not be decrypted is refused rather than carried empty**, for the
/// same reason [`pdf_syntax::Document::decoded_stream_data`] refuses one: a stream that silently
/// became empty draws nothing and reports nothing.
fn carry(
    document: &Document,
    value: &Object,
    budget: &mut Carried<'_>,
    depth: usize,
) -> Option<Object> {
    if depth >= MAX_CARRY_DEPTH {
        return None;
    }
    match value {
        Object::Reference(_) => {
            budget.references = budget.references.checked_sub(1)?;
            // §7.3.10: "An indirect reference to an undefined object shall not be considered an
            // error by a PDF processor; it shall be treated as a reference to the null object."
            // `Document::resolve` is that sentence, so a dangling reference crosses as null.
            let resolved = document.resolve(value);
            carry(document, &resolved, budget, depth.saturating_add(1))
        }
        Object::Array(items) => {
            budget.hold(document, items.len(), size_of::<Object>())?;
            items
                .iter()
                .map(|item| carry(document, item, budget, depth.saturating_add(1)))
                .collect::<Option<std::sync::Arc<[Object]>>>()
                .map(Object::Array)
        }
        Object::Dictionary(dict) => {
            carry_dictionary(document, dict, &[], budget, depth).map(Object::Dictionary)
        }
        Object::Stream(stream) => {
            if stream.decryption_failed {
                return None;
            }
            budget.bytes = budget.bytes.checked_sub(stream.data.len())?;
            let dict = carry_dictionary(document, &stream.dict, &[], budget, depth)?;
            Some(Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: false,
            })))
        }
        other => Some(other.clone()),
    }
}

/// One value of a **second file**, copied into a value this document can hold.
///
/// The seam [`crate::view::ViewState::supply_named_pages`] crosses at: §12.7.8's Table 253 `/F`
/// puts a named page in another PDF, a host supplies that file's bytes, and what comes back over
/// this function names nothing of it. The references and stream bytes are [`Carried::new`]'s whole
/// allowance, because the unit that doc comment names is *one entry that crosses* — one
/// push-button's artwork, or one template page — and refusing one while carrying the next is the
/// honest answer (ADR 1239). What the copies hold is the supply's, `copies`; what a save writes for
/// them is charged by the caller, who knows how often the value is put somewhere
/// ([`Copies::write`]).
pub(crate) fn carried(document: &Document, value: &Object, copies: &mut Copies) -> Option<Object> {
    let mut budget = Carried::new(&mut copies.copied, &mut copies.owed, Site::WholeFile);
    carry(document, value, &mut budget, 0)
}

/// [`carry`] over a dictionary's values, keys unchanged, without the entries `left_out` names.
///
/// A stream's `/Length` is the entry this matters most for: §7.3.8.2 lets a writer state it as an
/// indirect reference, and a carried stream whose length still named an object of the FDF file
/// would decode to nothing in the document it crossed into.
fn carry_dictionary(
    document: &Document,
    dict: &Dictionary,
    left_out: &[&str],
    budget: &mut Carried<'_>,
    depth: usize,
) -> Option<Dictionary> {
    let entry = size_of::<pdf_syntax::Name>().saturating_add(size_of::<Object>());
    budget.hold(document, dict.len(), entry)?;
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        if left_out
            .iter()
            .any(|name| name.as_bytes() == key.as_bytes())
        {
            continue;
        }
        out.insert(
            key.clone(),
            carry(document, value, budget, depth.saturating_add(1))?,
        );
    }
    Some(out)
}

/// Walks one level of Table 249's `/Kids` tree, appending every named field it reaches.
///
/// `prefix` is §12.7.4.2's fully qualified name of the parent:
///
/// > For a field with no parent, the partial and fully qualified names are the same. For a field
/// > that is the child of another field, the fully qualified name shall be formed by appending
/// > the child field's partial name to the parent's fully qualified name, separated by a PERIOD
/// > (2Eh)
///
/// `None` where no node above states a `/T`. A node with no `/T` contributes no separator,
/// because there is no partial name to separate. One whose `/T` is the empty string has a partial
/// name, and is a level of the name: the target document's names are read so
/// (`crate::view::FieldTable`), and the two have to agree for an import to match (ADR 9799).
///
/// The tree is walked by one [`Walk`] in [`Mode::Once`]: a field dictionary two `/Kids` arrays
/// name is one field, and entering it again would list it twice. Each entry is charged before
/// the field is resolved, a node with no `/T` included — review 2496's B02 was a tree of
/// nameless nodes, free under a bound that counted only named fields, making 2^64 calls.
fn read_fields(reading: &mut Reading<'_>, entry: &Object, prefix: Option<&str>, walk: &mut Walk) {
    let resolved = reading.document.resolve(entry);
    let Some(items) = resolved.as_array() else {
        return;
    };
    for item in items {
        if walk.is_cut() || reading.budget.fields.cut || reading.budget.text.cut {
            return;
        }
        let _ = walk.enter(item.as_reference(), |walk| {
            read_one_field(reading, item, prefix, walk);
        });
    }
}

/// What one FDF file's `/Fields` trees are read with: the file, its encoding, the outermost
/// file's [`Budget`], and the file's own report, where a cut of the budget is named.
///
/// The fields, the walks' entries and the decoded names are charged to the budget of the whole
/// file rather than to one tree, because templates and embedded files may name one `/Fields`
/// array by reference as often as they like (review 2496, B03 and B04).
struct Reading<'a> {
    /// The FDF file.
    document: &'a Document,
    /// Its `/Encoding`, which §12.7.8.3.1 applies to names as to values.
    encoding: &'a Encoding,
    /// The outermost file's allowances.
    budget: &'a mut Budget,
    /// The file's own report.
    owed: &'a mut Vec<&'static str>,
    /// The fields of the tree being read, flattened.
    fields: Vec<FdfField>,
}

/// One element of a `/Fields` or `/Kids` array, entered: its field, if it names one, and the
/// fields beneath it.
///
/// A partial name is charged to the text allowance before it is decoded, and a qualified name
/// twice before it is formed — once for the field that keeps it, once for the prefix its children
/// are named under (review 2496, B04: each level's name copies its parent's). A node with no `/T`
/// hands its parent's prefix down as it is, so a chain of them copies nothing.
fn read_one_field(reading: &mut Reading<'_>, item: &Object, prefix: Option<&str>, walk: &mut Walk) {
    let document = reading.document;
    let resolved = document.resolve(item);
    let Some(field) = resolved.as_dict() else {
        return;
    };
    let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
    let qualified;
    let name = match document.get_key(field, "T").as_string() {
        None => prefix,
        Some(bytes) => {
            if !charge_text(reading, bytes.len(), at) {
                return;
            }
            // §12.7.8.3.1 applies `/Encoding` to a "field name that is a string" exactly as it
            // does to a value, so a name in a character set this program has no table for cannot
            // be turned into the string a target document would be matched against. Such a field
            // is still listed, under the bytes read as though they were `PDFDocEncoding` — it
            // will match nothing, and saying *why* it matched nothing is what `owed` is for.
            let (partial, name_owed) = match reading.encoding.decode(bytes) {
                Ok(text) => (text, None),
                Err(refusal) => (pdf_syntax::text_string(bytes), Some(refusal)),
            };
            let length = prefix
                .map_or(0, |prefix| prefix.len().saturating_add(1))
                .saturating_add(partial.len());
            if !charge_text(reading, length.saturating_mul(2), at)
                || !reading.budget.fields.charge(1, at, document, reading.owed)
            {
                return;
            }
            qualified = match prefix {
                None => partial,
                Some(prefix) => format!("{prefix}.{partial}"),
            };
            let read = read_field(reading, field, qualified.clone(), name_owed, at);
            reading.fields.push(read);
            Some(qualified.as_str())
        }
    };
    read_fields(reading, &document.get_key(field, "Kids"), name, walk);
}

/// Charges `bytes` of text about to be decoded to the file's text allowance.
fn charge_text(reading: &mut Reading<'_>, bytes: usize, at: Site) -> bool {
    // not a repair: a usize past u64 does not exist on any target this builds for, and one that
    // did would be refused by the allowance as the cut it is.
    let units = u64::try_from(bytes).unwrap_or(u64::MAX);
    reading
        .budget
        .text
        .charge(units, at, reading.document, reading.owed)
}

/// Charges `bytes` one field is about to hold beside what the FDF file does: a string rewritten or
/// decoded out of an object any number of fields may name.
fn charge_copy(reading: &mut Reading<'_>, bytes: usize, at: Site) -> bool {
    let document = reading.document;
    Carried::of(reading, at).hold(document, bytes, 1).is_some()
}

/// Every field of one `/Fields` tree, flattened, under one walk handed the file's entry
/// allowance: its cut, where it ran out, is recorded on the document and named on `owed`.
fn read_field_tree(reading: &mut Reading<'_>, entry: &Object) -> Vec<FdfField> {
    if reading.budget.entries.cut {
        return Vec::new();
    }
    let mut walk = Walk::new(
        Mode::Once,
        reading.budget.entries.allowance,
        Depth {
            bound: &repair::FDF_FIELD_TREE_DEPTH,
            limit: MAX_FIELD_DEPTH,
        },
    );
    let outer = std::mem::take(&mut reading.fields);
    read_fields(reading, entry, None, &mut walk);
    let fields = std::mem::replace(&mut reading.fields, outer);
    reading.budget.entries.allowance = walk.allowance();
    if let Some(cut) = walk.end(reading.document) {
        if cut.bound.name == repair::FDF_FIELD_TREE_ENTRIES.name {
            reading.budget.entries.cut = true;
        }
        push_once(reading.owed, cut.bound.not_read);
    }
    fields
}

/// Table 249's entries for one field, with the flag arithmetic and the refusals.
fn read_field(
    reading: &mut Reading<'_>,
    field: &Dictionary,
    name: String,
    name_owed: Option<Refusal>,
    at: Site,
) -> FdfField {
    let document = reading.document;
    let mut owed = Vec::new();
    if let Some(refusal) = name_owed {
        owed.push(refusal.sentence(Entry::Name));
    }
    let stated = document.get_key(field, "V");
    // The value is kept as the file's own object rather than as a decoded string, because
    // §12.7.4.3 already knows how to lay each of Table 226's value types out and takes a string
    // through the same §7.9.2.2 route `Encoding::decode` takes it through here. Only the one
    // case where those two answers *differ* is acted on: a registered character set, refused at
    // the value rather than at the file, because an FDF file may name `Shift_JIS` and carry a
    // check box whose value is a *name*, which no character set reaches.
    // not a repair: a value refused is said in `owed` here and the field keeps its own.
    let value = field_value(reading, &stated, at).unwrap_or_else(|refusal| {
        owed.push(refusal.sentence(Entry::Value));
        None
    });
    // Table 249's `/AP`: "[a]n appearance dictionary specifying the appearance of a push-button
    // field", whose `/N`, `/R` and `/D` "shall all be streams" — streams that are objects of the
    // FDF file. [`carry`] is how they cross, so the entry is applied rather than named; what is
    // named is a copy the budget stopped. ADR 1223.
    let stated_appearance = document.get_key(field, "AP");
    let mut appearance = None;
    if !stated_appearance.is_null() {
        appearance = own_value(reading, &stated_appearance, at)
            .and_then(|carried| carried.as_dict().cloned());
        if appearance.is_none() {
            owed.push("/AP: an appearance larger than this reader copies out of an FDF file");
        }
    }
    // `/A` and `/AA` cross by the same rule and into one dictionary, because §12.6.3's Table 197
    // states a precedence *between* them that only a reader holding both can apply.
    let mut actions = Dictionary::new();
    for key in ["A", "AA"] {
        let stated = document.get_key(field, key);
        if stated.is_null() {
            continue;
        }
        match own_value(reading, &stated, at) {
            Some(carried) => {
                actions.insert(pdf_syntax::Name::new(key.as_bytes()), carried);
            }
            None if key == "A" => {
                owed.push("/A: an action chain longer than this reader copies out of an FDF file");
            }
            None => {
                owed.push("/AA: a trigger event this reader could not copy out of an FDF file");
            }
        }
    }
    // Table 249's `/APRef`, read only where the table lets it be reached: "[t]his entry shall be
    // ignored if an AP entry is present." Its `/N`, `/R` and `/D` are Table 253 named page
    // references, whose names belong to the *target* document's §12.7.7 trees — so what is read
    // here is the reference and the resolving is `crate::view::ViewState::import`'s. ADR 1235.
    let mut appearance_reference = Vec::new();
    if stated_appearance.is_null() {
        let references = document.get_key(field, "APRef");
        if let Some(references) = references.as_dict() {
            for key in APPEARANCE_STATES {
                let state = document.get_key(references, key);
                let Some(state) = state.as_dict() else {
                    continue;
                };
                if let Some(reference) = page_reference(reading, state, at) {
                    appearance_reference.push((key, reference));
                }
            }
        }
        if !references.is_null() && reading.budget.copies.is_cut() {
            push_once(
                &mut owed,
                "/APRef: a page's name past what this reader copies out of an FDF file",
            );
        } else if !references.is_null() && appearance_reference.is_empty() {
            owed.push(
                "/APRef: no /N, /R or /D holding a Table 253 named page reference with a /Name",
            );
        }
    }
    // `/RV` is the rich text string of the value beside it, which a field's appearance is laid
    // out in (ADR 1634); it is read through §7.9.2.2's text string or §7.9.3's text stream.
    // Table 246's `/Encoding` does not reach it: that entry governs "any FDF field value or
    // option", which it glosses as `/V` or `/Opt`, and the field's name, and `/RV` is none of
    // the three (ADR 7695).
    let rich_value = rich_value(reading, field, at, &mut owed);
    FdfField {
        name,
        value,
        flags: FlagChange::read(document, field, ["Ff", "SetFf", "ClrFf"], &mut owed),
        annotation_flags: FlagChange::read(document, field, ["F", "SetF", "ClrF"], &mut owed),
        options: options(reading, field, at, &mut owed),
        icon_fit: icon_fit(reading, field, at, &mut owed),
        appearance,
        appearance_reference,
        actions: (!actions.is_empty()).then_some(actions),
        rich_value,
        owed,
    }
}

/// Table 249's `/RV` as text. The text is decoded for each field that names it, so it is charged as
/// a copy ([`copied_text`]); once the file's copies are cut, no further one is decoded.
fn rich_value(
    reading: &mut Reading<'_>,
    field: &Dictionary,
    at: Site,
    owed: &mut Vec<&'static str>,
) -> Option<String> {
    const PAST: &str = "/RV: a text larger than this reader copies out of an FDF file";
    let document = reading.document;
    let stated = document.get_key(field, "RV");
    if stated.is_null() {
        return None;
    }
    if reading.budget.copies.is_cut() {
        owed.push(PAST);
        return None;
    }
    let text = match &stated {
        Object::String(bytes) => copied_text(reading, bytes, at),
        Object::Stream(stream) => {
            match decoded_within_what_is_left(
                document,
                stream,
                &reading.budget.copies.held.allowance,
            ) {
                Within::Decoded(bytes) => copied_text(reading, &bytes, at),
                Within::Past(length) => {
                    // Refused, and the cut recorded with the figure that passed.
                    let _ = charge_copy(reading, length, at);
                    None
                }
                Within::Undecodable => {
                    owed.push(NO_RICH_TEXT);
                    return None;
                }
            }
        }
        _ => {
            owed.push(NO_RICH_TEXT);
            return None;
        }
    };
    if text.is_none() {
        owed.push(PAST);
    }
    text
}

/// Said where a field's `/RV` is of neither of Table 249's two types, or does not decode.
const NO_RICH_TEXT: &str = "/RV: neither the text string nor the text stream Table 249 requires";

/// A text string any number of fields may name, decoded for the one that names it here; `None`
/// where the file's copies have no room for it.
///
/// Charged at the bytes it is decoded *from*, before it is decoded, and at what the text comes to
/// beyond them. Neither alone will do: §7.9.2.2.2's language escape sequences are read out of the
/// text and leave nothing of themselves in it, so the text may be empty after a megabyte of
/// work, and one byte of `PDFDocEncoding` may be three of the text (ADR 9928).
fn copied_text(reading: &mut Reading<'_>, bytes: &[u8], at: Site) -> Option<String> {
    if !charge_copy(reading, bytes.len(), at) {
        return None;
    }
    let text = pdf_syntax::text_string(bytes);
    charge_copy(reading, text.len().saturating_sub(bytes.len()), at).then_some(text)
}

/// One Table 253 named page reference of an `/APRef`, whose names are decoded for each field that
/// names it, as [`copied_text`] decodes them. `None` where it names no page, or is past the file's
/// copies.
fn page_reference(
    reading: &mut Reading<'_>,
    state: &Dictionary,
    at: Site,
) -> Option<crate::named_page::Reference> {
    crate::named_page::Reference::read_through(reading.document, state, &mut |bytes| {
        copied_text(reading, bytes, at)
    })
}

/// A value of the FDF file as one that names no object of it, which is what §12.7.8.3.2 replaces
/// an entry of the target document with. A reference left in an array would name whatever object
/// has that number there.
///
/// `None` where the copy is past what [`carry`] admits, or what a save may write for it.
fn own_value(reading: &mut Reading<'_>, stated: &Object, at: Site) -> Option<Object> {
    let document = reading.document;
    let mut budget = Carried::of(reading, at);
    let own = carry(document, stated, &mut budget, 0)?;
    budget.write(document, &own)?;
    Some(own)
}

/// Table 249's `/IF`, holding Table 250's four entries as values of their own ([`own_value`]).
fn icon_fit(
    reading: &mut Reading<'_>,
    field: &Dictionary,
    at: Site,
    owed: &mut Vec<&'static str>,
) -> Option<Dictionary> {
    let document = reading.document;
    let stated = document.get_key(field, "IF");
    let stated = stated.as_dict()?;
    let mut fit = Dictionary::new();
    for key in ["SW", "S", "A", "FB"] {
        let entry = document.get_key(stated, key);
        if entry.is_null() {
            continue;
        }
        match own_value(reading, &entry, at) {
            Some(own) => {
                fit.insert(pdf_syntax::Name::new(key.as_bytes()), own);
            }
            None => push_once(
                owed,
                "/IF: an entry larger than this reader copies out of an FDF file",
            ),
        }
    }
    Some(fit)
}

/// Table 170's three appearance states, which Table 249's `/AP` and `/APRef` both key on.
///
/// In §12.5.5's own order of preference — the normal appearance first, which is the one a widget
/// that is neither under the pointer nor pressed is drawn from.
const APPEARANCE_STATES: [&str; 3] = ["N", "R", "D"];

/// Said where an `/Opt` element is neither of Table 249's two forms, or does not decode.
const UNREADABLE_OPTION: &str =
    "/Opt: an element that is neither a text string nor the pair Table 249 gives, read as empty";

/// Table 249's `/Opt`, in both the forms the table gives an element.
///
/// An element that is neither form, or whose text does not decode, is read as the empty option
/// so the others keep their places, and `owed` says so (ADR 3621).
///
/// Each element's text is charged to the file's text allowance before it is decoded: an element
/// may be a reference, so one string can stand for every element of every field's `/Opt`
/// (review 2496, B04). An element past the allowance is read as the empty option too, so the
/// places still hold, and the cut is named on the file's report.
fn options(
    reading: &mut Reading<'_>,
    field: &Dictionary,
    at: Site,
    owed: &mut Vec<&'static str>,
) -> Option<Vec<String>> {
    let document = reading.document;
    let stated = document.get_key(field, "Opt");
    let items = stated.as_array()?;
    let mut options = Vec::with_capacity(items.len());
    for item in items {
        let resolved = document.resolve(item);
        // "A two-element array consisting of a text string representing one of the available
        // options and a default appearance string" — the option is the first element, and a
        // `/DA` for an item this program does not present is not read.
        let option = match &resolved {
            // not a repair: an empty pair states no option, which is said in `owed` below.
            Object::Array(pair) => pair
                .first()
                .map_or(Object::Null, |option| document.resolve(option)),
            other => other.clone(),
        };
        let decoded = match option.as_string() {
            Some(bytes) if !charge_text(reading, bytes.len(), at) => Some(String::new()),
            // not a repair: an element that does not decode is said in `owed` just below.
            Some(bytes) => reading.encoding.decode(bytes).ok(),
            None => None,
        };
        if decoded.is_none() {
            push_once(owed, UNREADABLE_OPTION);
        }
        // not a repair: an element that does not read is said in `owed` just above.
        options.push(decoded.unwrap_or_default());
    }
    Some(options)
}

/// Said where a page's `/Templates` is not the array Table 251 requires.
const TEMPLATES_NOT_AN_ARRAY: &str =
    "/Templates: absent, or not the array Table 251 requires, read as none";

/// Table 246's `/Pages`, and Tables 251, 252 and 253 under it.
///
/// A `/Templates` absent or not an array is read as none, and `owed` says so (ADR 3621).
///
/// Pages and templates are each charged to the outermost file's [`Budget`]: every page may name
/// one `/Templates` array by reference, so a figure per page multiplies (review 2496, B03).
fn read_pages(reading: &mut Reading<'_>, entry: &Object) -> Vec<FdfPage> {
    let document = reading.document;
    let resolved = document.resolve(entry);
    let Some(items) = resolved.as_array() else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    for item in items {
        let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
        if !reading.budget.pages.charge(1, at, document, reading.owed) {
            break;
        }
        let resolved = document.resolve(item);
        let Some(page) = resolved.as_dict() else {
            continue;
        };
        let stated = document.get_key(page, "Templates");
        if stated.as_array().is_none() {
            push_once(reading.owed, TEMPLATES_NOT_AN_ARRAY);
        }
        // not a repair: Table 251 requires `/Templates`, and one absent or of another type was
        // said in `owed` just above.
        let stated = stated.as_array().unwrap_or_default();
        let mut templates = Vec::new();
        for item in stated {
            let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
            if !reading
                .budget
                .templates
                .charge(1, at, document, reading.owed)
            {
                break;
            }
            if let Some(template) = read_template(reading, item) {
                templates.push(template);
            }
        }
        pages.push(FdfPage {
            templates,
            has_info: !document.get_key(page, "Info").is_null(),
        });
    }
    pages
}

/// One Table 252 template, where it names the page Table 253's `/TRef` requires.
fn read_template(reading: &mut Reading<'_>, item: &Object) -> Option<FdfTemplate> {
    let document = reading.document;
    let resolved = document.resolve(item);
    let template = resolved.as_dict()?;
    let target = document.get_key(template, "TRef");
    // Any number of templates may name one string, so its bytes are charged as a field's name is.
    let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
    let reference =
        crate::named_page::Reference::read_through(document, target.as_dict()?, &mut |bytes| {
            charge_text(reading, bytes.len(), at).then(|| pdf_syntax::text_string(bytes))
        })?;
    let fields = read_field_tree(reading, &document.get_key(template, "Fields"));
    Some(FdfTemplate {
        reference,
        fields,
        // Table 252 states the default and it is `true`, which is the shape this project's
        // habits warn about: a parameter whose default is the behaviour nobody implemented.
        rename: !matches!(document.get_key(template, "Rename"), Object::Boolean(false)),
    })
}

/// Table 254's annotations, each with the page it says it belongs to and its dictionary carried.
///
/// The `/Page` and `/Subtype` are read from the FDF file's own dictionary — both are an integer
/// and a name, so neither can be a reference into anything — and the dictionary that crosses is
/// [`carry`]'s copy. An annotation whose copy the budget stopped keeps its page and its subtype
/// and states no dictionary, which is what `FormsData::owed` then names. ADR 1223.
///
/// **Two entries are links between annotations rather than values, and they are read as links.**
/// Table 172's `/Popup` is "\[a]n indirect reference to a popup annotation" and Table 186's
/// `/Parent` names the annotation a popup belongs to, so a popup and its parent name each other —
/// and a copy that followed either would follow the pair round until its depth bound refused the
/// whole annotation. They cross as positions in the list instead ([`FdfAnnotation::popup`],
/// [`FdfAnnotation::parent`]), both halves made to agree, and a popup the array does not list
/// itself is carried beside the annotation that opens it, on that annotation's page where it
/// states none of its own. ADR 1297.
///
/// **Table 172's `/IRT` is the third**, and the table settles its type for this file format: "\[i]f
/// this entry is present in an FDF file (see 12.7.8, "Forms data format"), its type shall not be a
/// dictionary but a text string containing the contents of the NM entry of the annotation being
/// replied to". A string crosses as it is and the import resolves it; anything else has broken
/// that sentence and is named rather than copied, since copying a reference would carry the whole
/// replied-to annotation into this one.
fn read_annotations(
    document: &Document,
    entry: &Object,
    copies: &mut Copied,
    owed: &mut Vec<&'static str>,
) -> Vec<FdfAnnotation> {
    let resolved = document.resolve(entry);
    let Some(items) = resolved.as_array() else {
        return Vec::new();
    };
    let items: Vec<&Object> = items.iter().take(MAX_ANNOTATIONS).collect();
    let ids: Vec<Option<ObjectId>> = items.iter().map(|item| item.as_reference()).collect();
    let mut out: Vec<FdfAnnotation> = Vec::new();
    // Where each array element landed in `out`, which differs once an element is not a dictionary.
    let mut slot: Vec<Option<usize>> = vec![None; items.len()];
    let mut links: Vec<(Object, Object)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let resolved = document.resolve(item);
        let Some(stated) = resolved.as_dict() else {
            continue;
        };
        slot[index] = Some(out.len());
        links.push((
            // not a repair: an absent /Popup or /Parent is carried as null, no value is
            //   substituted.
            stated.get("Popup").cloned().unwrap_or(Object::Null),
            stated.get("Parent").cloned().unwrap_or(Object::Null),
        ));
        let at = item.as_reference().map_or(Site::WholeFile, Site::Object);
        out.push(read_annotation(document, stated, at, copies, owed));
    }
    let listed = |value: &Object| {
        value
            .as_reference()
            .and_then(|id| ids.iter().position(|stated| *stated == Some(id)))
            .and_then(|at| slot[at])
    };
    for (index, (popup, parent)) in links.iter().enumerate() {
        if let Some(parent) = listed(parent) {
            out[index].parent = Some(parent);
        }
        if let Some(popup) = listed(popup) {
            out[index].popup = Some(popup);
            continue;
        }
        let resolved = document.resolve(popup);
        if let Some(stated) = resolved.as_dict()
            && out.len() < MAX_ANNOTATIONS
        {
            let at = popup.as_reference().map_or(Site::WholeFile, Site::Object);
            let mut beside = read_annotation(document, stated, at, copies, owed);
            beside.page = beside.page.or(out[index].page);
            beside.parent = Some(index);
            out[index].popup = Some(out.len());
            out.push(beside);
        }
    }
    // Either half of the pair is the file's statement that the two belong together, so each is
    // made to say what the other says.
    for index in 0..out.len() {
        if let Some(popup) = out[index].popup
            && out[popup].parent.is_none()
        {
            out[popup].parent = Some(index);
        }
        if let Some(parent) = out[index].parent
            && out[parent].popup.is_none()
        {
            out[parent].popup = Some(index);
        }
    }
    out
}

/// One FDF annotation dictionary, carried without the two entries [`read_annotations`] reads as
/// links, without `/StructParent`, which ISO 32000-2 §14.7.5.4's Table 359 makes "The integer key
/// of this object's entry in the structural parent tree." — a tree of the file the annotation came
/// from, where in the target the same key is another object's (ADR 10366) — and without an `/IRT`
/// that is not the text string Table 172 requires in an FDF file.
fn read_annotation(
    document: &Document,
    stated: &Dictionary,
    at: Site,
    copies: &mut Copied,
    owed: &mut Vec<&'static str>,
) -> FdfAnnotation {
    let mut left_out = vec!["Popup", "Parent", "StructParent"];
    if stated
        .get("IRT")
        .is_some_and(|reply| !matches!(document.resolve(reply), Object::String(_)))
    {
        left_out.push("IRT");
        let why = "/Annots: an /IRT that is not the text string Table 172 requires in an FDF file";
        if !owed.contains(&why) {
            owed.push(why);
        }
    }
    let mut budget = Carried::new(copies, owed, at);
    let dictionary = carry_dictionary(document, stated, &left_out, &mut budget, 0).filter(|copy| {
        budget
            .write(document, &Object::Dictionary(copy.clone()))
            .is_some()
    });
    FdfAnnotation {
        // not a repair: a `/Page` absent, of another type or negative names no page, and
        // `FormsData::read` names every such annotation in `owed` (Table 254).
        page: document
            .integer_key(stated, "Page")
            .and_then(|page| usize::try_from(page).ok()),
        subtype: document
            .get_key(stated, "Subtype")
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
        dictionary,
        popup: None,
        parent: None,
    }
}

/// What one FDF field says about one widget of the target document.
///
/// The unit is a widget rather than a field for [`crate::view::ViewState`]'s reason: §12.7.4.1's
/// field tree ends in the annotations that show a field, one field may have several, and what
/// this program draws is annotations.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// Table 249's `/V`, which replaces the target field's own.
    ///
    /// `None` where the FDF field states no value, which replaces none: §12.7.8.3.2's "the
    /// values of the entries in the FDF field dictionary" replace "those of the corresponding
    /// entries", and Table 249 makes `/V` optional, so the target's value — the file's, a
    /// person's, an earlier import's or a reset's — stands (ADR 3965). A `/V` of `null` is the
    /// same as none (§7.3.9); a field is emptied by stating the empty value.
    pub value: Option<Object>,
    /// `/F`, `/SetF` and `/ClrF` over §12.5.3's annotation flags.
    pub annotation_flags: FlagChange,
    /// `/Ff`, `/SetFf` and `/ClrFf` over Table 227's field flags.
    pub field_flags: FlagChange,
    /// Table 249's `/IF`, which replaces Table 192's `/IF` in the widget's `/MK`.
    ///
    /// Both entries name the same Table 250 icon fit dictionary — the table is printed under
    /// §12.7.8.3.2 and §12.5.6.19's Table 192 points at it — so importing one is §12.7.8.3.2's
    /// replacing sentence applied to "the corresponding entrie\[s] in the field with the same
    /// fully qualified name in the target document", and the icon it fits is the widget's own
    /// `/MK /I`. ADR 1186.
    pub icon_fit: Option<Dictionary>,
    /// Table 249's `/AP`, carried, which replaces the widget's own appearance dictionary.
    ///
    /// §12.7.8.3.2's replacing sentence over Table 170's entry: an FDF field's `/AP` and a widget
    /// annotation's `/AP` are the same appearance dictionary — the table says so, "as shown in
    /// "Table 170 - Entries in an appearance dictionary"" — so this is the corresponding entry
    /// and it replaces. The streams in it are the FDF producer's own marks, copied rather than
    /// referenced. ADR 1223.
    pub appearance: Option<Dictionary>,
    /// Table 249's `/APRef`, as the named pages it holds per appearance state.
    ///
    /// Read from the FDF file and resolved against the **target** document, which is where
    /// §12.7.7's name trees are: [`crate::view::ViewState::import`] turns each name that resolves
    /// into a form `XObject` made from that page ([`crate::named_page::page_as_form`]) and writes
    /// the result into [`Self::appearance`], so that a resolved `/APRef` and a stated `/AP` reach
    /// the widget by one route. What is left here afterwards is what did not resolve, which the
    /// import names. ADR 1235.
    pub appearance_reference: Vec<(&'static str, crate::named_page::Reference)>,
    /// Table 249's `/A` and `/AA`, carried, under those two key names.
    ///
    /// Read by `crate::action::for_annotation` as though it were the widget's own dictionary,
    /// which is what lets Table 197's precedence between the two apply unchanged. ADR 1223.
    pub actions: Option<Dictionary>,
    /// Table 249's `/RV`, which replaces Table 228's `/RV` on the target field.
    ///
    /// Read beside the imported value by the field's layout, which draws it where it states the
    /// value's characters — the rule a stored `/RV` is drawn by (ADR 1635) — so an import of a
    /// rich value shows its formatting. `None` leaves the target's own `/RV` standing. ADR 1648.
    pub rich_value: Option<String>,
    /// Table 249's `/Opt`, "\[a]n array of options that shall be presented to the user", which
    /// replaces Table 234's `/Opt` of a choice field under §12.7.8.3.2's replacing sentence.
    ///
    /// `crate::view::ViewState::import` states it as the same rewrite of the field's `/Opt` a
    /// script's `setItems` makes, so the host's control lists it, the appearance draws it and a
    /// save writes it by one route (ADR 2816). `None` leaves the target's own options standing.
    pub options: Option<Vec<String>>,
    /// How far above the widget's own field `/V` and `/Ff` were stated.
    pub(crate) above: Above,
}

/// How many partial names above a widget's own field the two entries Table 226 lets a field
/// inherit were stated for it: 0 where they are the field's own (ADR 9861).
///
/// Kept with the import because the next one is judged by it. A field takes an entry from its
/// parent only while it states none of its own (§12.7.4.1), and what an import said of the field
/// itself, or of one between, is such a statement as much as the document's dictionary is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Above {
    /// Of `/V`.
    pub(crate) value: usize,
    /// Of `/Ff`.
    pub(crate) flags: usize,
}

/// `value` as a save writes it where it stands: a stream in it is an object of its own
/// (§7.3.8.1), which its place names.
fn beside_its_streams(value: &Object) -> Object {
    match value {
        Object::Stream(_) => Object::Reference(ObjectId::new(u32::MAX, 0)),
        Object::Array(items) => Object::Array(items.iter().map(beside_its_streams).collect()),
        Object::Dictionary(dict) => {
            let mut out = Dictionary::new();
            for (key, value) in dict.iter() {
                out.insert(key.clone(), beside_its_streams(value));
            }
            Object::Dictionary(out)
        }
        other => other.clone(),
    }
}

/// How many bytes a save writes for `value` where it stands, its streams apart.
pub(crate) fn written_beside_its_streams(value: &Object) -> usize {
    pdf_syntax::write::written_length(&beside_its_streams(value), usize::MAX)
}

impl Import {
    /// How many bytes a save writes for this import in **each** widget that takes it: the value,
    /// which the widget's appearance shows even where one field keeps it for all of them, the
    /// options, and the appearance dictionary. The streams of the appearance are written once,
    /// however many widgets show them, and were counted as they were read.
    pub(crate) fn written_length(&self) -> usize {
        let text = |text: &String| {
            written_beside_its_streams(&Object::String(
                pdf_syntax::text_string::encode_text_string(text).into(),
            ))
        };
        let value = self.value.as_ref().map_or(0, written_beside_its_streams);
        let rich = self.rich_value.as_ref().map_or(0, text);
        let options = self.options.iter().flatten().map(text);
        let appearance = self.appearance.as_ref().map_or(0, |appearance| {
            written_beside_its_streams(&Object::Dictionary(appearance.clone()))
        });
        options.fold(
            value.saturating_add(rich).saturating_add(appearance),
            usize::saturating_add,
        )
    }

    /// What `field` states, for a widget of the field it names.
    fn of(field: &FdfField) -> Self {
        Self {
            value: field.value.clone(),
            annotation_flags: field.annotation_flags,
            field_flags: field.flags,
            icon_fit: field.icon_fit.clone(),
            appearance: field.appearance.clone(),
            appearance_reference: field.appearance_reference.clone(),
            actions: field.actions.clone(),
            rich_value: field.rich_value.clone(),
            options: field.options.clone(),
            above: Above::default(),
        }
    }

    /// This statement about a widget over an `earlier` one: §12.7.8.3.2 replaces the entries the
    /// FDF field states, so every entry this one does not state is the earlier one's (ADR 3965).
    /// An `/RV` describes the value it was stated with and does not outlive it.
    pub(crate) fn over(mut self, earlier: &Self) -> Self {
        if self.field_flags.is_unchanged() {
            self.above.flags = earlier.above.flags;
        }
        self.field_flags = earlier.field_flags.then(self.field_flags);
        self.annotation_flags = earlier.annotation_flags.then(self.annotation_flags);
        self.icon_fit = self.icon_fit.or_else(|| earlier.icon_fit.clone());
        self.appearance = self.appearance.or_else(|| earlier.appearance.clone());
        self.actions = self.actions.or_else(|| earlier.actions.clone());
        if self.value.is_none() {
            self.value.clone_from(&earlier.value);
            self.above.value = earlier.above.value;
            self.rich_value = self.rich_value.or_else(|| earlier.rich_value.clone());
        }
        self
    }

    /// Whether a save writes the same of two states of one widget's imports, `None` being no
    /// import: every entry but where the value was stated, which no file says, and the value
    /// itself where one is `written_over` it (ADR 9861).
    pub(crate) fn written_alike(
        one: Option<&Self>,
        other: Option<&Self>,
        written_over: bool,
    ) -> bool {
        static NOTHING: Import = Import {
            value: None,
            annotation_flags: FlagChange::Unchanged,
            field_flags: FlagChange::Unchanged,
            icon_fit: None,
            appearance: None,
            appearance_reference: Vec::new(),
            actions: None,
            rich_value: None,
            options: None,
            above: Above { value: 0, flags: 0 },
        };
        // not a repair: a widget with no import is written nothing by one, and no value of a file
        //   is read here.
        let (one, other) = (one.unwrap_or(&NOTHING), other.unwrap_or(&NOTHING));
        let Self {
            value,
            annotation_flags,
            field_flags,
            icon_fit,
            appearance,
            appearance_reference,
            actions,
            rich_value,
            options,
            above: _,
        } = one;
        (written_over || (*value == other.value && *rich_value == other.rich_value))
            && *annotation_flags == other.annotation_flags
            && *field_flags == other.field_flags
            && *icon_fit == other.icon_fit
            && *appearance == other.appearance
            && *appearance_reference == other.appearance_reference
            && *actions == other.actions
            && *options == other.options
    }

    /// What `field`, `levels` partial names above a widget's own field, offers that widget: Table
    /// 226's `/V` and `/Ff`, the two entries a field below it may inherit.
    ///
    /// Offered and not imported: whether the widget takes either is asked where the import is
    /// applied, of the document and of what the view already holds for the widget
    /// (`crate::view::ViewState::import`, ADR 9861).
    fn offered(field: &FdfField, levels: usize) -> Self {
        Self {
            value: field.value.clone(),
            annotation_flags: FlagChange::Unchanged,
            field_flags: field.flags,
            icon_fit: None,
            appearance: None,
            appearance_reference: Vec::new(),
            actions: None,
            rich_value: None,
            options: None,
            above: Above {
                value: levels,
                flags: levels,
            },
        }
    }
}

/// What the field values of one import may hold once matched to a document's widgets: one
/// [`MAX_MATCHED_BYTES`] for the catalog's `/Fields` and every template's together, charged where
/// the pairs are built (ADR 9863).
#[derive(Debug)]
pub struct Matching {
    /// What is left.
    held: Allowance,
    /// Whether a list has been refused. No list after it is matched: pricing one costs a step for
    /// each widget it reaches, and an import that lost some of its fields has said so.
    cut: bool,
    /// What a save may write for the import: its values in every widget and every copy of one, and
    /// the pages it adds (ADR 10226).
    copies: Copies,
}

impl Matching {
    /// The whole allowance of an import into `target`.
    #[must_use]
    pub fn of(target: &Document) -> Self {
        Self {
            held: Allowance::new(&repair::FDF_MATCHED_BYTES, MAX_MATCHED_BYTES),
            cut: false,
            copies: Copies::of(target),
        }
    }

    /// What a save may still write for the import.
    pub(crate) const fn copies(&mut self) -> &mut Copies {
        &mut self.copies
    }

    /// Whether a list of fields has been refused, so that none after it is matched.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.cut
    }

    /// Charges what the imports of `fields` would hold: the widgets each is matched to times what
    /// its import holds, summed without building one pair.
    fn charge<'f>(
        &mut self,
        fields: impl Iterator<Item = &'f FdfField>,
        widgets: &crate::view::FieldTable,
    ) -> Result<(), pdf_syntax::Cut> {
        let left = self.held.remaining();
        let mut price = 0_u64;
        'priced: for field in fields {
            let own = widgets.get(&field.name).map_or(0, Vec::len);
            price = price.saturating_add(priced(own, held_bytes(field)));
            if field.states_what_children_inherit() {
                // Stopped at the bound rather than summed to the end: a file states as many fields
                // above others as it likes, and each has the whole form below it to count.
                for (_, below) in widgets.below(&field.name) {
                    price = price.saturating_add(priced(below.len(), INHERITED_BYTES));
                    if price > left {
                        break 'priced;
                    }
                }
            }
        }
        let charged = self.held.charge(price, Site::WholeFile);
        self.cut |= charged.is_err();
        charged
    }
}

/// Pairs an FDF file's fields with a target document's widgets, by fully qualified name.
///
/// The names on both sides are §12.7.4.2's, which is the whole of §12.7.8.3.2's matching rule.
/// A field the target document does not have is *not* an error and not silently dropped: it is
/// returned as its own list, because a file naming fields a form has not got is either the wrong
/// FDF for this document or a form that has changed, and a caller should be able to say which.
///
/// **Table 246's `/EmbeddedFDFs` are matched here too**, in [`FormsData::files`]'s order: this
/// file's fields first, then each embedded file's, and the pairs come back in that order so that
/// a caller applying them in turn leaves the later file's statement about a widget standing.
/// That is what importing a nesting *is* — each embedded file is an FDF, and the clause's
/// replacing sentence is about a field rather than about a file. ADR 1185.
///
/// **The values are refused whole where their pairs would hold more than
/// [`MAX_MATCHED_BYTES`]**, priced before one is built: an import of half a form's values is no
/// statement the file made (ADR 6119).
#[must_use]
pub fn match_to_document(
    data: &FormsData,
    widgets: &crate::view::FieldTable,
    held: &mut Matching,
) -> Matched {
    let files = data.files();
    if held.is_cut() {
        return Matched::default();
    }
    if let Err(cut) = held.charge(files.iter().flat_map(|file| &file.fields), widgets) {
        return Matched {
            cut: Some(cut),
            ..Matched::default()
        };
    }
    let mut matched = Matched::default();
    for file in files {
        let found = pairs(&file.fields, widgets);
        matched.pairs.extend(found.pairs);
        matched.unmatched.extend(found.unmatched);
        matched.refused.extend(found.refused);
    }
    matched
}

/// What one [`Import`] of an inherited value or flags holds: itself, its value being shared.
const INHERITED_BYTES: u64 = size_of::<Import>() as u64;

/// The price of `widgets` imports holding `each` bytes.
fn priced(widgets: usize, each: u64) -> u64 {
    // not a repair: a count past `u64` is priced at the most a price can be, which the allowance
    // refuses; no value of the file is substituted.
    u64::try_from(widgets)
        .unwrap_or(u64::MAX)
        .saturating_mul(each)
}

/// What one field's [`Import`] holds beyond what it shares: the import itself, and the `/Opt`
/// strings and `/RV` text it copies, which are owned where the field's `/V`, `/AP`, `/MK` and
/// actions are shared values.
fn held_bytes(field: &FdfField) -> u64 {
    // not a repair: a size past `u64` is priced at the most a price can be, which the allowance
    // refuses; no value of the file is substituted.
    let width = |bytes: usize| u64::try_from(bytes).unwrap_or(u64::MAX);
    let options = field.options.iter().flatten().fold(0_u64, |sum, option| {
        sum.saturating_add(width(size_of::<String>().saturating_add(option.len())))
    });
    width(size_of::<Import>())
        .saturating_add(options)
        .saturating_add(width(field.rich_value.as_ref().map_or(0, String::len)))
}

/// [`match_to_document`]'s answer: each widget paired with the import it takes, in the order an
/// import applies them, and the names that matched nothing — or, where the pairs would hold more
/// than [`MAX_MATCHED_BYTES`], neither, and the cut that says so (ADR 6119).
#[derive(Debug, Default)]
pub struct Matched {
    /// Each widget and what it imports, in order; for one below a field the file states a `/V` or
    /// `/Ff` of, what it would inherit if it states none of its own.
    pub pairs: Vec<(ObjectId, Import)>,
    /// Fully qualified names the file states that the document has no field for.
    pub unmatched: Vec<String>,
    /// What the file states of a field above others that no field of the document can take, each
    /// with its reason.
    pub refused: Vec<String>,
    /// The bound that refused the field values whole, where one did.
    pub cut: Option<pdf_syntax::Cut>,
}

/// The same pairing over one list of fields, which §12.7.8 states in two places.
///
/// Table 246's `/Fields` is a file's; Table 252's is a template's, "the root fields that shall be
/// imported". Both are Table 249's dictionaries matched by §12.7.4.2's name, so both go through
/// this rather than through two readings that could disagree. Each list is priced against what is
/// left of `held`, the import's one allowance, before a pair of it is built; a list past it is
/// refused whole with [`Matched::cut`], and a list after a refused one is not matched and says
/// nothing, because that sentence speaks for it.
///
/// **A name may be a field's above others**, which has no widget of its own. The document has
/// that field, so the name is not an unmatched one, and what it states of the two entries Table
/// 226 makes inheritable is offered to the fields below it (`Import::offered`, ADR 9799).
#[must_use]
pub fn match_fields(
    fields: &[FdfField],
    widgets: &crate::view::FieldTable,
    held: &mut Matching,
) -> Matched {
    if held.is_cut() {
        return Matched::default();
    }
    if let Err(cut) = held.charge(fields.iter(), widgets) {
        return Matched {
            cut: Some(cut),
            ..Matched::default()
        };
    }
    pairs(fields, widgets)
}

/// [`match_fields`]'s pairs, for fields already charged.
fn pairs(fields: &[FdfField], widgets: &crate::view::FieldTable) -> Matched {
    let mut matched = Matched::default();
    for field in fields {
        let own = widgets.get(&field.name);
        for id in own.into_iter().flatten() {
            matched.pairs.push((*id, Import::of(field)));
        }
        if widgets.below(&field.name).next().is_none() {
            if own.is_none() {
                matched.unmatched.push(field.name.clone());
            }
            continue;
        }
        if field.states_what_children_inherit() {
            for (name, below) in widgets.below(&field.name) {
                let Some(levels) = levels_below(name, &field.name) else {
                    continue;
                };
                for id in below {
                    matched.pairs.push((*id, Import::offered(field, levels)));
                }
            }
        }
        if own.is_none() {
            matched
                .refused
                .extend(field.entries_of_a_widget().map(|entry| {
                    format!(
                        "{entry} of the field {}: that field is above others and has no \
                             widget the entry could belong to, and no field inherits it",
                        field.name
                    )
                }));
        }
    }
    matched
}

/// How many partial names `name` states beyond those of the field above it named `above`; `None`
/// where a partial name of its own holds the PERIOD that makes the text look like one (§12.7.4.2
/// forbids it).
fn levels_below(name: &crate::view::QualifiedName, above: &str) -> Option<usize> {
    let partials = name.partials();
    let mut length = 0_usize;
    for (index, partial) in partials.iter().enumerate() {
        length = length
            .saturating_add(usize::from(index > 0))
            .saturating_add(partial.len());
        if length == above.len() {
            return Some(partials.len().saturating_sub(index.saturating_add(1)));
        }
    }
    None
}

/// Whether the widget `widget` takes the inheritable entry `key` from the field `levels` partial
/// names above it: whether neither it nor anything between them states one (§12.7.4.1).
pub(crate) fn inherits(document: &Document, widget: ObjectId, key: &str, levels: usize) -> bool {
    let mut left = levels;
    let mut entered = std::collections::BTreeSet::new();
    let mut at = Object::Reference(widget);
    // Ends at the field above, at the top of the tree, or where a `/Parent` leads back to a field
    // already passed.
    while at.as_reference().is_none_or(|id| entered.insert(id)) {
        let resolved = document.resolve(&at);
        let Some(dict) = resolved.as_dict() else {
            return false;
        };
        let named = document.get_key(dict, "T").as_string().is_some();
        if named && left == 0 {
            return true;
        }
        if !document.get_key(dict, key).is_null() {
            return false;
        }
        left = left.saturating_sub(usize::from(named));
        // not a repair: a field with no `/Parent` has none above it, and the next turn says so.
        at = dict.get("Parent").cloned().unwrap_or(Object::Null);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`FlagChange::then`] is the two changes applied one after the other, for every pair of
    /// shapes and every flag word over three bits.
    #[test]
    fn two_flag_changes_compose_into_one() {
        let mut shapes = vec![FlagChange::Unchanged];
        for bits in 0..8 {
            shapes.push(FlagChange::Replace(bits));
            for clear in 0..8 {
                shapes.push(FlagChange::Modify { set: bits, clear });
            }
        }
        for earlier in &shapes {
            for later in &shapes {
                for word in 0..8 {
                    assert_eq!(
                        earlier.then(*later).applied_to(word),
                        later.applied_to(earlier.applied_to(word)),
                        "{earlier:?} then {later:?} over {word}"
                    );
                }
            }
        }
    }

    /// Builds an FDF file from a body, with the header §12.7.8.2.2 states and the trailer
    /// §12.7.8.2.4 does — and deliberately without a cross-reference table, which §12.7.8.1
    /// makes optional and which is how most real FDF files are written.
    fn fdf(body: &str) -> Document {
        let bytes = format!("%FDF-1.2\n{body}\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
        Document::open(bytes.into_bytes()).expect("an FDF file is opened by the PDF reader")
    }

    /// §12.7.8.2.1: an FDF file "shall be structured in essentially the same way as a PDF file",
    /// and §12.7.8.1 lists the differences as relaxations — so the reader that opens a PDF opens
    /// this, with no cross-reference table at all.
    #[test]
    fn an_fdf_file_is_read_by_the_pdf_reader() {
        let document =
            fdf("1 0 obj\n<< /FDF << /Fields [ << /T (name) /V (Ada) >> ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.fields.len(), 1);
        assert_eq!(data.fields[0].name, "name");
        assert_eq!(
            data.fields[0].value.as_ref().and_then(Object::as_string),
            Some(b"Ada".as_slice())
        );
    }

    /// §12.7.8.3.1's Table 245 makes `/Version` a *ranking* against the header, and the sentence
    /// that says so carries no modal verb.
    ///
    /// > If the header specifies a later version, or if this entry is absent, the document
    /// > conforms to the version specified in the header.
    ///
    /// Three cases, because the rule has three answers and reading the entry alone gets two of
    /// them wrong: an entry later than the header wins, an entry *earlier* than the header loses
    /// to it, and a file stating no entry conforms to its header. The entry is still reported as
    /// the file spells it — the ranking is a second answer, not a replacement (ADR 0919).
    #[test]
    fn the_version_an_fdf_conforms_to_is_the_later_of_its_header_and_its_entry() {
        let read = |catalog: &str| -> FormsData {
            let document = Document::open(
                format!("%FDF-1.2\n1 0 obj\n<< /FDF << >> {catalog} >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n")
                    .into_bytes(),
            )
            .expect("an FDF file");
            FormsData::read(&document).expect("an FDF catalog")
        };

        let later = read("/Version /1.4");
        assert_eq!(later.version.as_deref(), Some("1.4"));
        assert_eq!(
            later.conforms_to,
            Some(pdf_syntax::Version { major: 1, minor: 4 }),
            "the entry is later than the %FDF-1.2 header, so it is what the file conforms to"
        );

        let earlier = read("/Version /1.1");
        assert_eq!(
            earlier.conforms_to,
            Some(pdf_syntax::Version { major: 1, minor: 2 }),
            "the header is later, and the clause gives it to the header"
        );

        let absent = read("");
        assert_eq!(absent.version, None);
        assert_eq!(
            absent.conforms_to,
            Some(pdf_syntax::Version { major: 1, minor: 2 }),
            "\"or if this entry is absent, the document conforms to the version specified in the \
             header\""
        );
    }

    /// A PDF is not an FDF file, and Table 245's one required entry is what says so.
    /// Table 246's `utf_16` names a form without its byte order mark, and the only order a
    /// string without one can state is §7.9.2.2.1's big-endian one (ADR 2983); `utf_8` reads the
    /// bytes as UTF-8. A string that is not the form named is named, never read as another.
    #[test]
    fn utf_16_and_utf_8_read_unmarked_strings_in_their_own_forms() {
        let document = fdf("1 0 obj\n<< /FDF << /Encoding /utf_16 /Fields [\n\
             << /T <006E00E4006D0065> /V <0076006100E4> >>\n\
             << /T <006F00640064> /V <00> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.encoding, Encoding::Utf16);
        assert_eq!(data.fields[0].name, "n\u{e4}me");
        let value = data.fields[0].value.as_ref().expect("a value");
        assert_eq!(
            pdf_syntax::text_string(value.as_string().expect("a string")),
            "va\u{e4}"
        );
        assert_eq!(data.fields[1].value, None);
        assert_eq!(
            data.fields[1].owed,
            ["/V: bytes that are not the file's /Encoding"]
        );

        let document = fdf("1 0 obj\n<< /FDF << /Encoding /utf_8 /Fields [\n\
             << /T <6EC3A46D65> /V <FF> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.fields[0].name, "n\u{e4}me");
        assert_eq!(data.fields[0].value, None);
        assert_eq!(
            data.fields[0].owed,
            ["/V: bytes that are not the file's /Encoding"]
        );
    }

    /// §7.9.2.2.1's UTF-8 marker, 239 187 191, is the same U+FEFF the UTF-16BE one is — "\[t]hese
    /// three bytes represent the Unicode byte order marker" — so Table 246's `/Encoding` does not
    /// reach a string that begins with it, and the marker is never part of the text. `/RV` is not
    /// among the entries `/Encoding` names at all: it is read as a text string under any of them.
    #[test]
    fn a_utf_8_marker_is_the_unicode_prefix_and_rv_is_a_text_string() {
        let document = fdf("1 0 obj\n<< /FDF << /Encoding /utf_8 /Fields [\n\
             << /T <EFBBBF6E616D65> /V <EFBBBF78> >>\n\
             << /T (rich) /V (x) /RV <A9> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.fields[0].name, "name", "no U+FEFF in the name");
        let value = data.fields[0].value.as_ref().and_then(Object::as_string);
        assert_eq!(value, Some(b"x".as_slice()), "no U+FEFF in the value");
        assert!(data.fields[0].owed.is_empty(), "{:?}", data.fields[0].owed);
        // A9 is not UTF-8, and is PDFDocEncoding's copyright sign: §7.9.2.2's text string.
        assert_eq!(data.fields[1].rich_value.as_deref(), Some("\u{a9}"));
        assert!(data.fields[1].owed.is_empty(), "{:?}", data.fields[1].owed);

        let document = fdf("1 0 obj\n<< /FDF << /Encoding /Shift_JIS /Fields [\n\
             << /T <EFBBBF61> /V <EFBBBF41> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.fields[0].name, "a");
        let value = data.fields[0].value.as_ref().and_then(Object::as_string);
        assert_eq!(
            value.map(pdf_syntax::text_string).as_deref(),
            Some("A"),
            "a UTF-8 marker is a text string whatever /Encoding says"
        );
        assert!(data.fields[0].owed.is_empty(), "{:?}", data.fields[0].owed);
    }

    /// Table 246's second exclusion: `/Status` "and the Pages entry shall not both be present".
    /// Like the first, it is a writer's rule, so both are read and the contradiction is named.
    #[test]
    fn status_beside_pages_is_named() {
        let document =
            fdf("1 0 obj\n<< /FDF << /Status (done) /Pages [ << /Templates [] >> ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.pages.len(), 1);
        assert_eq!(
            data.owed,
            ["/Status and /Pages are both present, which Table 246 forbids"]
        );
    }

    #[test]
    fn a_file_with_no_fdf_dictionary_is_not_forms_data() {
        let document = fdf("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj");
        assert_eq!(
            FormsData::read(&document),
            Err(FormsDataError::NotFormsData)
        );
    }

    /// §12.7.4.2's fully qualified name over Table 249's `/Kids`: the partial names of every
    /// ancestor, concatenated and separated by full stops. A node with no `/T` of its own adds
    /// no separator and is not itself a field.
    #[test]
    fn a_kids_tree_flattens_to_fully_qualified_names() {
        let document = fdf("1 0 obj\n<< /FDF << /Fields [\n\
             << /T (address) /Kids [ << /T (city) /V (Lovelace) >> << /T (zip) /V (12345) >> ] >>\n\
             << /Kids [ << /T (loose) /V (x) >> ] >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        let names: Vec<&str> = data.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["address", "address.city", "address.zip", "loose"]);
    }

    /// Table 249 states the precedence twice and this is it: `/Ff` replaces, and `/SetFf` and
    /// `/ClrFf` "shall be ignored if an `Ff` entry is present".
    #[test]
    fn ff_replaces_and_setff_modifies() {
        let document = fdf("1 0 obj\n<< /FDF << /Fields [\n\
             << /T (a) /Ff 4 /SetFf 8 /ClrFf 1 >>\n\
             << /T (b) /SetFf 8 /ClrFf 1 >>\n\
             << /T (c) >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.fields[0].flags, FlagChange::Replace(4));
        assert_eq!(data.fields[0].flags.applied_to(3), 4, "/Ff replaces");
        assert_eq!(
            data.fields[1].flags,
            FlagChange::Modify { set: 8, clear: 1 }
        );
        assert_eq!(
            data.fields[1].flags.applied_to(3),
            10,
            "set before clear: (3 | 8) & !1"
        );
        assert_eq!(data.fields[2].flags, FlagChange::Unchanged);
        assert_eq!(data.fields[2].flags.applied_to(3), 3);
        assert!(data.fields.iter().all(|field| field.owed.is_empty()));
    }

    /// Table 249 gives the flag entries an integer and `/Opt`'s elements a text string or a pair:
    /// an entry of another type is read as absent and an element as empty, and each is said to the
    /// person importing the file in its field's `owed` (ADR 3621).
    #[test]
    fn a_flag_or_an_option_of_another_type_is_said() {
        let document = fdf("1 0 obj\n<< /FDF << /Fields [\n\
             << /T (a) /Ff /Four /SetFf 8 /ClrFf (one) /Opt [(x) 7 [(y) (DA)]] >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        let field = &data.fields[0];
        assert_eq!(field.flags, FlagChange::Modify { set: 8, clear: 0 });
        assert_eq!(
            field.options.as_deref(),
            Some(&["x".to_owned(), String::new(), "y".to_owned()][..])
        );
        assert!(
            field.owed.contains(&NOT_AN_INTEGER_FLAG),
            "{:?}",
            field.owed
        );
        assert!(field.owed.contains(&UNREADABLE_OPTION), "{:?}", field.owed);
    }

    /// Table 246's `/Encoding` names four registered character sets this program carries no
    /// table for. The refusal is per *value*, so the rest of the file still imports — and a
    /// string carrying §7.9.2.2.1's U+FEFF marker is a text string the entry does not reach.
    #[test]
    fn a_registered_character_set_is_refused_by_name_and_a_marked_string_is_not() {
        let document = fdf("1 0 obj\n<< /FDF << /Encoding /Shift_JIS /Fields [\n\
             << /T (a) /V (bytes) >>\n\
             << /T (b) /V <FEFF0041> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.encoding, Encoding::Registered("Shift_JIS".to_owned()));
        assert_eq!(data.fields[0].value, None);
        assert_eq!(
            data.fields[0].owed,
            [
                "/T in a character set this program has no table for",
                "/V in a character set this program has no table for"
            ],
            "the name is encoded by the same entry the value is"
        );
        assert_eq!(
            data.fields[1].value.as_ref().and_then(Object::as_string),
            Some([254, 255, 0, 65].as_slice()),
            "a UTF-16BE marker is a text string whatever /Encoding says"
        );
        assert_eq!(
            data.fields[1].owed,
            ["/T in a character set this program has no table for"],
            "this field's value is decodable and its own name is not"
        );
    }

    /// Table 249's `/A` and `/AA` cross as *values*, which is what §12.7.8.3.2's replacing
    /// sentence asks for: an action dictionary whose own `/Next` chain is indirect in the FDF
    /// file arrives here with every hop copied in place, so nothing in it names an object of
    /// that file and `crate::action::read` walks it without ever resolving a reference. ADR 1223.
    #[test]
    fn an_action_chain_crosses_with_every_hop_copied_in_place() {
        let document = fdf("1 0 obj\n<< /FDF << /Fields [ << /T (a) /A 2 0 R \
             /AA << /Fo 4 0 R >> >> ] >> >>\nendobj\n\
             2 0 obj\n<< /S /ResetForm /Next 3 0 R >>\nendobj\n\
             3 0 obj\n<< /S /Named /N /NextPage >>\nendobj\n\
             4 0 obj\n<< /S /Named /N /FirstPage >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        let actions = data.fields[0]
            .actions
            .as_ref()
            .expect("both entries crossed");
        assert!(data.fields[0].owed.is_empty(), "{:?}", data.fields[0].owed);
        assert!(
            !names_an_object(&Object::Dictionary(actions.clone())),
            "the copy names nothing of the FDF file: {actions:?}"
        );
        // The chain is what a `/Next` is *for*, so the copy has to have followed it: reading the
        // outermost action alone would pass a test that only checked for no references.
        let chain = crate::action::read(&document, actions.get("A").expect("/A crossed"));
        assert_eq!(chain.len(), 2, "{chain:?}");
        let triggered = crate::action::read(&document, actions.get("AA").expect("/AA crossed"));
        assert!(triggered.is_empty(), "an /AA is a dictionary of triggers");
    }

    /// A `/Next` chain that loops ends at the budget rather than running forever, and the whole
    /// entry is refused by name rather than half-copied (trap 5).
    #[test]
    fn an_action_chain_that_loops_is_refused_by_name() {
        let document = fdf(
            "1 0 obj\n<< /FDF << /Fields [ << /T (a) /A 2 0 R >> ] >> >>\nendobj\n\
             2 0 obj\n<< /S /Named /N /NextPage /Next 3 0 R >>\nendobj\n\
             3 0 obj\n<< /S /Named /N /FirstPage /Next 2 0 R >>\nendobj",
        );
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert!(data.fields[0].actions.is_none());
        assert_eq!(
            data.fields[0].owed,
            ["/A: an action chain longer than this reader copies out of an FDF file"]
        );
    }

    /// Whether any part of a carried value still refers to an object of the file it came from.
    ///
    /// The property [`carry`] exists for, asserted directly rather than through what happens to
    /// be drawn: a copy that left one reference behind would resolve against the *target*
    /// document's object of that number and draw whatever happened to be there.
    fn names_an_object(value: &Object) -> bool {
        match value {
            Object::Reference(_) => true,
            Object::Array(items) => items.iter().any(names_an_object),
            Object::Dictionary(dict) => dict.iter().any(|(_, entry)| names_an_object(entry)),
            Object::Stream(stream) => stream.dict.iter().any(|(_, entry)| names_an_object(entry)),
            _ => false,
        }
    }

    /// Everything Table 246 states that this program does not act on is named rather than
    /// dropped, and a file carrying all of them still imports its fields.
    #[test]
    fn what_is_not_applied_is_named() {
        let document = fdf(
            "1 0 obj\n<< /FDF << /Fields [ << /T (a) /V (x) /RV (rich) >> ]\n\
             /Pages [ << /Templates [] >> ]\n\
             /JavaScript << /Before (app.alert\\(1\\)) >>\n\
             /Differences 2 0 R\n\
             /EmbeddedFDFs [ << /Type /Filespec /F (more.fdf) >> ]\n\
             /Annots [ << /Subtype /Text /Page 3 >> ]\n\
             >> >>\nendobj\n\
             2 0 obj\n<< /Length 3 >>\nstream\nabc\nendstream\nendobj",
        );
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.pages.len(), 1);
        assert_eq!(data.annotations.len(), 1);
        assert_eq!(data.annotations[0].page, Some(3));
        assert_eq!(data.annotations[0].subtype.as_deref(), Some("Text"));
        // Table 249's `/RV` is carried rather than named: a text string crosses whole (ADR 1648).
        assert_eq!(data.fields[0].owed, [] as [&str; 0]);
        assert_eq!(data.fields[0].rich_value.as_deref(), Some("rich"));
        // Named one by one rather than counted: an assertion on a length would accept any five
        // sentences, including five of the wrong ones (trap 27).
        assert_eq!(
            data.owed,
            [
                "/Fields and /Pages are both present, which Table 246 forbids",
                "/EmbeddedFDFs: a file specification naming a file outside this one",
                "/Differences: the target document's own incremental updates",
            ]
        );
    }

    /// Tables 251, 252 and 253, and the one entry of the three the clause says nobody can
    /// implement: Table 252's `/Rename` "does not define a renaming algorithm", and its default
    /// is `true`.
    #[test]
    fn a_template_page_names_a_page_this_document_already_holds() {
        let document = fdf("1 0 obj\n<< /FDF << /Pages [\n\
             << /Templates [ << /TRef << /Name (blank) >> >> \
             << /TRef << /Name (letterhead) /F (library.pdf) >> /Rename false >> ] /Info << >> >>\n\
             ] >> >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.pages.len(), 1);
        assert!(data.pages[0].has_info);
        let templates = &data.pages[0].templates;
        assert_eq!(templates.len(), 2);
        assert_eq!(templates[0].reference.name, "blank");
        assert_eq!(templates[0].reference.file, None, "this document");
        assert!(templates[0].rename, "Table 252's default is true");
        assert_eq!(templates[1].reference.file.as_deref(), Some("library.pdf"));
        assert!(!templates[1].rename);
        assert_eq!(
            data.owed,
            ["/Info on a page: a dictionary Table 251 names no entry of"]
        );
    }

    /// Table 246's `/Status` is a message from a server "that shall be displayed", and Table
    /// 246's `/ID` is what says whether this data belongs to the document in hand.
    #[test]
    fn the_file_says_which_document_it_is_for_and_what_the_server_said() {
        let document = fdf(
            "1 0 obj\n<< /FDF << /F (form.pdf) /ID [ <0102> <0304> ] /Status (Thank you) >> >>\nendobj",
        );
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.source.as_deref(), Some("form.pdf"));
        assert_eq!(data.status.as_deref(), Some("Thank you"));
        assert_eq!(
            data.identifier,
            Some([vec![1, 2], vec![3, 4]]),
            "two byte strings, §14.4's permanent identifier first"
        );
    }

    /// Table 246's `/ID` is read as every other file identifier is: the two strings it opens with,
    /// each through its reference, and an array of one string identifies nothing (ADR 10531).
    #[test]
    fn an_identifier_is_the_two_strings_its_array_opens_with() {
        let read = |stated: &str| {
            let document = fdf(&format!(
                "1 0 obj\n<< /FDF << /ID {stated} >> >>\nendobj\n2 0 obj\n(b)\nendobj"
            ));
            FormsData::read(&document)
                .expect("an FDF catalog")
                .identifier
        };
        let both = Some([b"a".to_vec(), b"b".to_vec()]);
        assert_eq!(read("[(a) (b)]"), both);
        assert_eq!(read("[(a) (b) (c)]"), both);
        assert_eq!(read("[(a) 2 0 R]"), both);
        assert_eq!(read("[(a)]"), None);
    }

    /// A `/Kids` cycle is a file a reader must survive, and Table 249's permission for an
    /// *indirect* child is what makes one writable. The walk meets the field beneath itself and
    /// does not enter it again (ADR 4395), so the one field the file states is listed once, where
    /// a depth bound alone listed `a`, `a.a`, … to the bound.
    #[test]
    fn a_kids_cycle_terminates() {
        let document = fdf("1 0 obj\n<< /FDF << /Fields [ 2 0 R ] >>\n>>\nendobj\n\
             2 0 obj\n<< /T (a) /Kids [ 2 0 R ] >>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        let names: Vec<&str> = data
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(names, ["a"]);
    }

    /// The same, from object bodies numbered from 1, **with** the cross-reference table §12.7.8.1
    /// makes optional.
    ///
    /// The table is here rather than in [`fdf`] because an embedded FDF is a stream whose bytes
    /// are themselves a file: they contain `obj` and `endobj`, so a document recovered by
    /// scanning would find the inner file's objects inside the outer file's stream. A real file
    /// carrying one states a table for the same reason.
    fn fdf_objects(bodies: &[String]) -> Document {
        Document::open(fdf_bytes(bodies).into_bytes())
            .expect("an FDF file is opened by the PDF reader")
    }

    /// The bytes [`fdf_objects`] opens, which an embedded file stream carries verbatim.
    fn fdf_bytes(bodies: &[String]) -> String {
        use std::fmt::Write as _;

        let mut out = String::from("%FDF-1.2\n");
        let mut offsets = Vec::new();
        for (index, body) in bodies.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let section_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            bodies.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{section_at}\n%%EOF\n",
            bodies.len().saturating_add(1)
        );
        out
    }

    /// One whole FDF file, as the body of the embedded file stream that carries it.
    ///
    /// §7.11.4's stream is written uncompressed with a direct `/Length`, which §12.7.8.1 requires
    /// an FDF to do everywhere: "the length of a stream shall be specified by a direct object".
    fn embedded_body(file: &str) -> String {
        format!(
            "<< /Type /EmbeddedFile /Length {} >>\nstream\n{file}\nendstream",
            file.len()
        )
    }

    /// Table 246's `/EmbeddedFDFs` is "[a]n array of file specifications … representing other FDF
    /// files embedded within this one", with no deprecation marker on the cell — so each element
    /// is §7.11.4's embedded file stream carrying an FDF this reader reads like any other.
    ///
    /// Two of them, because one would not show the order: [`FormsData::files`] is the outer file
    /// and then the array's elements in the array's own order, which is what
    /// [`match_to_document`] applies "in turn".
    #[test]
    fn two_embedded_fdfs_are_read_as_the_files_they_are() {
        let document = fdf_objects(&[
            "<< /FDF << /Fields [ << /T (outer) /V (from the outer file) >> ]\n\
                /EmbeddedFDFs [ << /Type /Filespec /F (first.fdf) /EF << /F 2 0 R >> >>\n\
                                << /Type /Filespec /F (second.fdf) /EF << /F 3 0 R >> >> ] >>\n>>"
                .to_owned(),
            embedded_body(&fdf_bytes(&[
                "<< /FDF << /Fields [ << /T (inner) /V (first) >> ] /Status (one) >>\n>>"
                    .to_owned(),
            ])),
            embedded_body(&fdf_bytes(&[
                "<< /FDF << /Fields [ << /T (inner) /V (second) >> ] >>\n>>".to_owned(),
            ])),
        ]);
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.embedded.len(), 2, "both elements of the array");
        assert_eq!(
            data.files().len(),
            3,
            "this file and the two inside it, outermost first"
        );
        assert_eq!(
            data.embedded[0]
                .fields
                .first()
                .and_then(|field| field.value.as_ref())
                .and_then(Object::as_string),
            Some(b"first".as_slice())
        );
        assert_eq!(
            data.statuses(),
            ["one"],
            "Table 246 makes a /Status one that \"shall be displayed\", in whichever file states it"
        );
        assert!(
            data.owed.is_empty(),
            "nothing about an ordinary embedded FDF goes unapplied: {:?}",
            data.owed
        );

        // The order the pairs come back in is the order an import applies them, so the *second*
        // embedded file is the later statement about a widget both of them name.
        let widgets: crate::view::FieldTable = [
            ("outer".to_owned(), vec![ObjectId::new(10, 0)]),
            ("inner".to_owned(), vec![ObjectId::new(11, 0)]),
        ]
        .into_iter()
        .collect();
        let Matched {
            pairs: matched,
            unmatched,
            refused,
            cut,
        } = match_to_document(&data, &widgets, &mut Matching::of(&document));
        assert!(unmatched.is_empty(), "{unmatched:?}");
        assert!(refused.is_empty(), "{refused:?}");
        assert!(cut.is_none(), "{cut:?}");
        let values: Vec<_> = matched
            .iter()
            .map(|(id, import)| {
                (
                    id.number,
                    import
                        .value
                        .as_ref()
                        .and_then(Object::as_string)
                        .map(<[u8]>::to_vec),
                )
            })
            .collect();
        assert_eq!(
            values,
            [
                (10, Some(b"from the outer file".to_vec())),
                (11, Some(b"first".to_vec())),
                (11, Some(b"second".to_vec())),
            ]
        );
    }

    /// Table 247's `/EncryptionRevision` is "(Required if the FDF file is encrypted; deprecated in
    /// PDF 2.0)", and revision 1's 40-bit RC4 key is derived from a password this program has not
    /// got — so such a file is refused **by name** rather than read as plaintext (trap 5).
    #[test]
    fn an_encrypted_embedded_fdf_is_refused_by_name() {
        let document = fdf_objects(&[
            "<< /FDF << /EmbeddedFDFs [ << /Type /Filespec /F (secret.fdf) \
                /EF << /F 2 0 R >> >> ] >>\n>>"
                .to_owned(),
            "<< /Type /EmbeddedFile /EncryptionRevision 1 /Length 13 >>\nstream\nnot plaintext\nendstream"
                .to_owned(),
        ]);
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.embedded, [] as [FormsData; 0]);
        assert_eq!(
            data.owed,
            ["/EmbeddedFDFs: an encrypted FDF, whose Table 247 key derivation is deprecated"]
        );
    }

    /// A specification naming a file *outside* this one states no bytes to read, and an `/EF`
    /// with no stream states none either. Both are named rather than dropped.
    #[test]
    fn an_embedded_fdf_this_reader_cannot_reach_is_named() {
        let document = fdf("1 0 obj\n<< /FDF << /EmbeddedFDFs [ (elsewhere.fdf) \
             << /Type /Filespec /F (outside.fdf) >> ] >>\n>>\nendobj");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.embedded, [] as [FormsData; 0]);
        assert_eq!(
            data.owed,
            ["/EmbeddedFDFs: a file specification naming a file outside this one"],
            "the string form of §7.11.1's specification carries no /EF either, and is not a \
             second sentence"
        );
    }

    /// `CLAUDE.md` principle 3: the bound is on the nesting as a whole, and reaching it is
    /// reported rather than fatal.
    #[test]
    fn the_nesting_is_bounded_and_says_so() {
        // Each level embeds the one below it, so the nesting is built inside out.
        let mut inner =
            fdf_bytes(&["<< /FDF << /Fields [ << /T (deepest) /V (bottom) >> ] >>\n>>".to_owned()]);
        for _ in 0..=MAX_EMBEDDED_DEPTH {
            inner = fdf_bytes(&[
                "<< /FDF << /EmbeddedFDFs [ << /Type /Filespec /EF << /F 2 0 R >> >> ] >>\n>>"
                    .to_owned(),
                embedded_body(&inner),
            ]);
        }
        let document = Document::open(inner.into_bytes()).expect("an FDF file");
        let data = FormsData::read(&document).expect("an FDF catalog");
        let deep = data.files().len();
        assert_eq!(
            deep,
            MAX_EMBEDDED_DEPTH + 1,
            "the outermost file and one per level followed"
        );
        assert!(
            data.owed
                .contains(&"/EmbeddedFDFs: a nesting deeper than this reader follows"),
            "{:?}",
            data.owed
        );
    }

    /// Table 249's `/IF` names the same Table 250 dictionary Table 192's `/IF` does, so importing
    /// one replaces the widget's under §12.7.8.3.2's replacing sentence.
    #[test]
    fn an_imported_icon_fit_is_carried_to_the_widget() {
        let document = fdf(
            "1 0 obj\n<< /FDF << /Fields [ << /T (logo) /IF << /SW /N /S /A >> >> ] >>\n>>\nendobj",
        );
        let data = FormsData::read(&document).expect("an FDF catalog");
        let fit = data.fields[0]
            .icon_fit
            .as_ref()
            .expect("Table 249's /IF is read");
        assert_eq!(
            fit.get("SW")
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            Some(b"N".to_vec())
        );
        assert!(
            !data.fields[0].owed.iter().any(|why| why.starts_with("/IF")),
            "the entry is applied, so it is not owed: {:?}",
            data.fields[0].owed
        );

        let widgets: crate::view::FieldTable = [("logo".to_owned(), vec![ObjectId::new(7, 0)])]
            .into_iter()
            .collect();
        let matched = match_to_document(&data, &widgets, &mut Matching::of(&document)).pairs;
        assert_eq!(
            matched[0]
                .1
                .icon_fit
                .as_ref()
                .and_then(|fit| fit.get("S"))
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            Some(b"A".to_vec())
        );
    }

    /// Table 245's `/Version` is ranked against the header by one rule, and that rule is
    /// [`pdf_syntax::Document::version`] — so an FDF written as §7.5.6's chain of updates reports
    /// the version the *last* revision reached rather than the newest catalog's entry (ADR 1171).
    #[test]
    fn a_multiply_updated_file_conforms_to_the_version_the_chain_reached() {
        use std::fmt::Write as _;

        let mut out = String::from("%FDF-1.2\n");
        let mut previous: Option<usize> = None;
        // Two revisions: the first states /Version 1.6, the second rewrites the catalog and
        // leaves the entry out. Reading the newest catalog alone would answer 1.2.
        for catalog in ["/Version /1.6 ", ""] {
            let catalog_at = out.len();
            let _ = write!(out, "1 0 obj\n<< /FDF << >> {catalog}>>\nendobj\n");
            let section_at = out.len();
            let _ = write!(
                out,
                "xref\n1 1\n{catalog_at:010} 00000 n \ntrailer\n<< /Root 1 0 R /Size 2"
            );
            if let Some(previous) = previous {
                let _ = write!(out, " /Prev {previous}");
            }
            let _ = write!(out, " >>\nstartxref\n{section_at}\n%%EOF\n");
            previous = Some(section_at);
        }
        let document = Document::open(out.into_bytes()).expect("an FDF file");
        let data = FormsData::read(&document).expect("an FDF catalog");
        assert_eq!(data.version, None, "the newest catalog states no entry");
        assert_eq!(
            data.conforms_to,
            Some(pdf_syntax::Version { major: 1, minor: 6 }),
            "the version a revision reached is not reduced by a later revision's silence"
        );
    }
}
