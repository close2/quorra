//! ISO 32000-2 §12.3.5's collections: a PDF that is a folder of other files.
//!
//! > Beginning with PDF 1.7, PDF documents may specify how an interactive PDF processor's user
//! > interface presents collections of file attachments , where the attachments are related in
//! > structure or content. Such a presentation is called a portable collection.
//!
//! An email archive, a photo set, an engineering bid — the container's own pages exist to
//! explain the collection, and the documents are §7.11.4's embedded files, which
//! [`crate::attachment`] already reads. This module reads what the clause adds on top: the
//! *columns* a viewer would show, the order to sort them in, the folder tree the files hang in,
//! and the layout to present it all with.
//!
//! The one sentence that makes a collection more than a hint is in §12.3.5.1: "\[i]f this
//! dictionary is present in a PDF document, the interactive PDF processor shall present the
//! document as a portable collection". A viewer without a file browser cannot obey it, which is
//! what keeps this crate's part of the clause `partial` — the data is all here.
//!
//! # Three rules a reader has to get right rather than store
//!
//! **A file belongs to a folder by the *shape of its name*.** §12.3.5.2 gives the association no
//! entry at all: an `/EmbeddedFiles` key such as `<3>report.pdf` puts that file in folder 3, and
//! files that "do not conform to these rules shall be treated
//! as associated with the root folder". [`folder_of`] is that convention, and it is the reason
//! this module reads name-tree *keys* rather than only the files behind them.
//!
//! **A layout is chosen, not read.** §12.3.6: "\[w]hen multiple names are provided, an
//! interactive PDF processor should present the first one it is capable of displaying in the
//! order present in the array". [`Navigator::preferred`] takes the list of layouts a viewer can
//! draw and answers with the first match, which is a different function from "what does the file
//! say".
//!
//! **A name is restricted, and a processor chooses whether to care.** §12.3.5.2 puts six
//! restrictions on a folder's name and on the names of the files under it, and then hands the
//! reader a choice about a name that breaks one: "\[a]n interactive PDF processor may choose to
//! support invalid names or not. If not, an appropriate error message shall be provided." **This
//! program supports them**, deliberately and once — ADR 1050 — and [`Collection::invalid_names`]
//! is the other half of that choice: every restriction broken, named, so that a presentation can
//! say so rather than a reader having to wonder. [`file_name_defects`] is the five bullets, and
//! [`NameRestriction::Duplicate`] is the sixth rule, which is about two names rather than one.
//!
//! **`/D` names the document to open, and states its own three fallbacks.** Missing or not a
//! valid byte string: the container itself. Naming a file the tree does not hold: "the first
//! item from the list of files". No files at all: "an empty preview window".
//! [`Collection::initial_document`] returns those three cases as three values rather than as an
//! `Option`, because they are three different instructions.
//!
//! # What a navigator is, as §12.3.6 says
//!
//! A navigator is not a media format and not an exclusion. ISO 32000-2's §12.3.6 contains no
//! media format at all: a navigator dictionary holds `/Layout`,
//! one or more of seven **named layouts** — `D`, `T`, `H`, `FilmStrip`, `FreeForm`, `Linear`,
//! `Tree` — and the clause describes each in prose. The SWF navigator was an Adobe extension
//! that this standard replaced. It is a reader's question, and it is here.
//!
//! **One corpus document states a `/Collection`**, outside pdf.js's corpus:
//! `doc/corpora/format-corpus/pdfCabinetOfHorrors/digitally_signed_3D_Portfolio.pdf` states one with eight
//! schema fields and a `/Folders` tree — which is the one entry here a hand-built fixture was the only
//! witness for. ADR 0405.

use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

/// Most folders read from one document.
///
/// A folder tree is a list a person clicks through; a document with more folders than this is
/// making a reader work rather than organising anything.
const MAX_FOLDERS: usize = 1 << 14;

/// Deepest folder nesting followed.
const MAX_DEPTH: usize = 64;

/// What a collection says about itself. Table 153.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Collection {
    /// `/Schema`, the fields a viewer would show as columns.
    ///
    /// Absent is not empty: Table 153 says an absent schema lets a processor "choose useful
    /// defaults that are known to exist in a file specification dictionary, such as the file
    /// name, file size, and modified date" — a permission this reader records by leaving the map
    /// empty rather than by inventing three fields nobody wrote.
    pub schema: BTreeMap<String, Field>,
    /// `/D`, the key in the `/EmbeddedFiles` tree of the document to show first.
    pub initial: Option<String>,
    /// `/View`, the initial view. Table 153's default is [`View::Details`].
    pub view: View,
    /// `/Sort`, the order items are shown in.
    pub sort: Option<Sort>,
    /// `/Navigator`, PDF 2.0's interactive layout.
    pub navigator: Option<Navigator>,
    /// `/Colors`, Table 157's five suggested `DeviceRGB` colours for a layout.
    pub colours: Colours,
    /// `/Split`, Table 158's splitter bar.
    pub split: Option<Split>,
    /// The root of `/Folders`, where the collection has a folder tree.
    pub folders: Option<Folder>,
    /// Every name §12.3.5.2 restricts and this document breaks — read, named, and not refused.
    ///
    /// One entry per restriction per name, in the clause's own order of bullets, so a name that
    /// breaks three appears three times and each entry says which. Empty is the ordinary answer
    /// and is the *only* thing that distinguishes a conforming collection from one this reader
    /// never asked about, which is why the choice ADR 1050 records has a value attached to it.
    ///
    /// The population is one entry per folder and per `/EmbeddedFiles` key, times the six
    /// restrictions, so it is bounded by the same walk that bounds [`Self::folders`]: no separate
    /// budget is owed here because nothing here reads anything the tree does not already hold.
    pub invalid_names: Vec<NameDefect>,
    /// §7.11.6's collection item of every file in the `/EmbeddedFiles` tree, by the tree's key.
    ///
    /// Table 155 puts the data of an `S`, `D` or `N` field in "the collection item or collection
    /// subitem dictionary" on the file specification's `/CI`, and a details view of Table 153's
    /// `/View D` presents "all information in the Schema dictionary" — so a host drawing the
    /// columns needs these values beside the file-related ones an attachment carries, and holds
    /// no document to read them from. A file stating no `/CI` has an empty item, which is the
    /// file saying nothing rather than a column missing.
    ///
    /// Read by the function [`sorted_keys`] orders by, so a column and the sort cannot disagree
    /// about what a file's value is.
    pub items: BTreeMap<String, Item>,
}

/// Table 153's `/View`: how the collection is first presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// `D` — "details mode, with all information in the Schema dictionary presented in a
    /// multi-column format". Table 153's default.
    #[default]
    Details,
    /// `T` — "tile mode, with each file in the collection denoted by a small icon".
    Tile,
    /// `H` — "initially hidden", with the processor providing "means for the user to view the
    /// collection by some explicit action".
    ///
    /// §7.6.7's unencrypted wrapper document requires exactly this value, which is the one place
    /// a `/View` is load-bearing rather than a preference: the wrapper's own page says the
    /// payload is encrypted, and showing a file browser over it would hide that.
    Hidden,
    /// `C` — present the collection with `/Navigator`'s layout. PDF 2.0, and Table 153 makes it
    /// "valid only when Navigator is present".
    Navigator,
}

/// One column of a collection. Table 155.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// `/Subtype`, which decides both the type of the data and where it comes from.
    pub kind: FieldKind,
    /// `/N`, "\[t]he textual field name that shall be presented to the user".
    pub name: String,
    /// `/O`, "\[t]he relative order of the field name in the user interface".
    pub order: Option<i64>,
    /// `/V`, "\[t]he initial visibility of the field". Default `true`.
    pub visible: bool,
    /// `/E`, whether a processor "should provide support for editing the field value". Default
    /// `false`.
    pub editable: bool,
}

/// Table 155's `/Subtype`, in the clause's own two groups.
///
/// The distinction is where the value lives, and it is the reason this is one enum rather than a
/// name: the first three are "types of fields in the collection item … dictionary", so their
/// data is in §7.11.6's `/CI`; the rest are "file-related fields", whose data is already in the
/// file specification or its embedded file parameters and is *not* repeated in the item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    /// `S` — a text field, "stored as a PDF text string".
    Text,
    /// `D` — a date field, "stored as a PDF date string (see 7.9.4)".
    Date,
    /// `N` — a number field, "stored as a PDF number".
    Number,
    /// `F` — the file name, from the file specification's `/UF` "if present; otherwise by the F
    /// entry".
    FileName,
    /// `Desc` — the description, from the file specification's `/Desc`.
    Description,
    /// `ModDate` — from the embedded file parameter dictionary's `/ModDate`.
    ModificationDate,
    /// `CreationDate` — from the embedded file parameter dictionary's `/CreationDate`.
    CreationDate,
    /// `Size` — from the embedded file parameter dictionary's `/Size`.
    Size,
    /// `CompressedSize` — PDF 2.0, from the embedded file stream's `/Length`.
    CompressedSize,
    /// A subtype this standard does not define.
    Other(String),
}

impl FieldKind {
    /// Whether the field's data comes from §7.11.6's collection item rather than from the file.
    ///
    /// The clause's own division: `S`, `D` and `N` "identify the types of fields in the
    /// collection item or collection subitem dictionary", and the rest "identify the types of
    /// file-related fields". A viewer filling a column asks this to know where to look.
    #[must_use]
    pub fn is_in_the_item(&self) -> bool {
        matches!(self, Self::Text | Self::Date | Self::Number)
    }
}

/// Table 156's collection sort dictionary.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sort {
    /// `/S`, the field keys to sort by, in order — one name or an array of them.
    pub fields: Vec<String>,
    /// `/A`, ascending or not, per field: the entry at an index is the direction of the field
    /// at the same index of [`Sort::fields`].
    ///
    /// Table 156 allows a single boolean or an array, and the two say different things: the
    /// boolean is the direction of every field, and an array gives each field its own, with a
    /// missing entry ascending. So the boolean is stored once
    /// per field when it is read, and [`Sort::ascending`] applies the clause's rule for a short
    /// array.
    pub ascending: Vec<bool>,
}

impl Sort {
    /// Whether the field at `index` sorts ascending.
    ///
    /// Table 156 gives the default as `true`, and a field past the end of a shorter array takes
    /// it: "\[i]f the number of entries in the A array is less than the number of entries in the
    /// S array the missing entries in the A array shall be assumed to be true".
    #[must_use]
    pub fn ascending(&self, index: usize) -> bool {
        // not a repair: ISO 32000-2 §12.3.5.2 (Table 156) defaults an absent /A entry to true, as
        // the doc comment quotes.
        self.ascending.get(index).copied().unwrap_or(true)
    }
}

/// Table 157's five suggested colours, each `DeviceRGB`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Colours {
    /// `/Background`, "used for the background of the view".
    pub background: Option<[f32; 3]>,
    /// `/CardBackground`, "used for the background of the card".
    pub card_background: Option<[f32; 3]>,
    /// `/CardBorder`, "used for the border of the card".
    pub card_border: Option<[f32; 3]>,
    /// `/PrimaryText`, "used for the primary text in a navigator".
    pub primary_text: Option<[f32; 3]>,
    /// `/SecondaryText`, "used for other text in a navigator".
    pub secondary_text: Option<[f32; 3]>,
}

/// Table 158's splitter bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    /// `/Direction`: `H` horizontal, `V` vertical, `N` not split.
    pub direction: SplitDirection,
    /// `/Position`, "the initial position of the splitter bar, specified as a percentage of the
    /// available window area", clamped to the table's stated 0..=100.
    ///
    /// Table 158 says the entry "shall be ignored if Direction is set to N", which is a rule for
    /// whoever draws the bar rather than for whoever reads it.
    pub position: Option<f32>,
}

/// Table 158's `/Direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitDirection {
    /// `H` — "the window is split horizontally".
    #[default]
    Horizontal,
    /// `V` — "the window is split vertically".
    Vertical,
    /// `N` — not split: "\[t]he entire window region shall be dedicated to the file navigation
    /// view".
    None,
}

/// Table 160's navigator: which layout presents the collection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Navigator {
    /// `/Layout`, one name or several, in the file's own order of preference.
    pub layouts: Vec<Layout>,
}

impl Navigator {
    /// The first layout the file names that a caller can draw.
    ///
    /// §12.3.6: "\[w]hen multiple names are provided, an interactive PDF processor should present
    /// the first one it is capable of displaying in the order present in the array." So the
    /// answer depends on the *viewer* as well as the file, which is why this takes the list of
    /// layouts a caller supports rather than answering from the document alone.
    ///
    /// `None` where nothing matches — which the clause says cannot happen in a valid file, since
    /// one of the seven "shall always be present, either singly or as the final entry in the
    /// array".
    #[must_use]
    pub fn preferred(&self, supported: &[Layout]) -> Option<Layout> {
        self.layouts
            .iter()
            .find(|layout| supported.contains(layout))
            .cloned()
    }
}

/// Table 160's named layouts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layout {
    /// `D`, `T` and `H`, "\[c]orresponding to the value of" the same name in `/View`.
    View(View),
    /// `FilmStrip` — "a strip of thumbnails, providing an index to the file attachments".
    FilmStrip,
    /// `FreeForm` — thumbnails "randomly in the view".
    FreeForm,
    /// `Linear` — "a large size preview of one file attachment … alongside the preview the
    /// metadata".
    Linear,
    /// `Tree` — "a tree view, showing the folder structure and the files as leaf nodes".
    Tree,
    /// A custom layout name. §12.3.6 says the mechanism "is inherently extensible and allows
    /// inclusion of custom named layouts", so an unknown name is a document using one rather
    /// than a malformed file.
    Custom(String),
}

/// One folder of §12.3.5.2's hierarchy. Table 159.
#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    /// `/ID`, "a non-negative integer value representing the unique folder identification
    /// number", and the number a file's name-tree key refers to.
    pub id: u32,
    /// `/Name`, the folder's name.
    pub name: String,
    /// `/Desc`, "\[a] text description associated with this folder".
    pub description: Option<String>,
    /// `/CI`, §7.11.6's collection item — "user-defined metadata … just as it does for embedded
    /// files in a collection".
    pub item: Item,
    /// Whether `/Thumb` is present. §12.3.4's thumbnails, on a folder rather than a page.
    pub has_thumbnail: bool,
    /// The child folders, in the order `/Child` and `/Next` chain them.
    pub children: Vec<Folder>,
}

/// §7.11.6's collection item: the values behind a schema's columns. Table 46.
///
/// A map from the schema's own keys to values, because Table 46 has no fixed entries at all —
/// "\[o]ther keys … \[p]rovides the data corresponding to the related fields in the collection
/// dictionary", each named by the writer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    /// The values, by the schema key that names them.
    pub values: BTreeMap<String, Value>,
}

/// One value in a collection item, with Table 47's optional prefix.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    /// The data: a text string, a date string or a number, as the schema's field says.
    ///
    /// Kept as the object the file wrote. Which of the three it is, is not this dictionary's to
    /// say — "\[t]he type of each entry shall match the type of data identified by the collection
    /// field dictionary … referenced by the same key" — so interpreting it needs the schema, and
    /// a reader that guessed from the object's own type would disagree with the schema on any
    /// file where they differ.
    pub data: Object,
    /// Table 47's `/P`, "\[a] prefix string that shall be concatenated with the text string
    /// presented to the user".
    ///
    /// The clause states its own exception, which is why the prefix is kept apart from the data
    /// rather than glued to it: "\[t]his entry is ignored when an interactive PDF processor sorts
    /// the items in the collection".
    pub prefix: Option<String>,
}

/// What §12.3.5.1's `/D` entry asks a viewer to open first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Initial {
    /// The container itself: "\[i]f the D entry is missing or is not a valid byte string, the
    /// initial document shall be the one that contains the collection dictionary".
    Container,
    /// The named embedded file, which the `/EmbeddedFiles` tree holds.
    Embedded(String),
    /// "\[T]he first item from the list of files": `/D` named something the tree does not have.
    FirstFile,
    /// "\[A]n empty preview window": `/D` named nothing the tree has, and the tree is empty.
    Empty,
}

impl Collection {
    /// Reads the catalog's `/Collection`, which almost no document has.
    #[must_use]
    pub fn read(document: &Document) -> Option<Self> {
        // not a repair: an unreadable catalog declines (None), the answer for a document with no
        //   `/Collection`; nothing is read in its place, and the catalog's own failure is
        //   recorded where the catalog is read (CATALOG_UNREADABLE).
        let catalog = document.catalog().ok()?;
        let collection = document.get_key(&catalog, "Collection");
        let dict = collection.as_dict()?;
        // §12.3.5.2's names are read alongside the tree rather than after it: the first of the
        // six restrictions is about the bytes a `/Name` holds, and by the time a `Folder` exists
        // the bytes are a `String`.
        let mut invalid_names = Vec::new();
        let folders = folders(document, dict, &mut invalid_names);
        names_in_folders(
            folders.as_ref(),
            &embedded_file_keys(document),
            &mut invalid_names,
        );
        Some(Self {
            schema: schema(document, dict),
            initial: match document.get_key(dict, "D") {
                Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                _ => None,
            },
            view: view(
                document
                    .get_key(dict, "View")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec())
                    .as_deref(),
            ),
            sort: sort(document, dict),
            navigator: navigator(document, dict),
            colours: colours(document, dict),
            split: split(document, dict),
            folders,
            invalid_names,
            items: items_by_key(document),
        })
    }

    /// Which document a viewer opens first, by §12.3.5.1's three fallbacks.
    ///
    /// See [`Initial`]. The `/EmbeddedFiles` tree decides two of the three, so this takes the
    /// document rather than answering from the collection dictionary alone.
    #[must_use]
    pub fn initial_document(&self, document: &Document) -> Initial {
        let Some(name) = self.initial.as_deref() else {
            return Initial::Container;
        };
        let keys = embedded_file_keys(document);
        if keys.iter().any(|candidate| candidate == name) {
            Initial::Embedded(name.to_owned())
        } else if keys.is_empty() {
            Initial::Empty
        } else {
            Initial::FirstFile
        }
    }

    /// Every folder of the tree, breadth first, for a caller that wants them flat.
    #[must_use]
    pub fn all_folders(&self) -> Vec<&Folder> {
        let mut out = Vec::new();
        let mut queue: Vec<&Folder> = self.folders.iter().collect();
        while let Some(folder) = queue.pop() {
            out.push(folder);
            queue.extend(folder.children.iter());
        }
        out
    }
}

/// The folder ID an `/EmbeddedFiles` key names, and the file name after it.
///
/// §12.3.5.2 states the convention as four bulleted rules, and it is the only place in the
/// standard where a name tree's *key* carries structure: the key is a text string whose first
/// character — "excluding any byte order marker" — is a less-than sign, followed by one or more
/// digits and a closing greater-than sign, and "\[t]he remainder of the string is a file name".
///
/// `None` is a key that does not conform, and §12.3.5.2 says such files "shall be treated as
/// associated with the root folder" rather than rejected — so a caller reads `None` as "the root", and the file name is
/// the whole key.
#[must_use]
pub fn folder_of(key: &str) -> Option<(u32, &str)> {
    // The byte order mark is already gone: `pdf_syntax::text_string` consumed it when it decided
    // the encoding, which is what "excluding any byte order marker" asks for.
    let rest = key.strip_prefix('<')?;
    let (digits, name) = rest.split_once('>')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // not a repair: digits too many for a folder number make the key one that does not conform,
    //   which §12.3.5.2 has read as the root folder's (None); no folder number is invented.
    Some((digits.parse().ok()?, name))
}

/// One of §12.3.5.2's restrictions on a name, broken.
///
/// The clause states five of them as bullets under "\[a] valid file name conforms to the
/// following requirements", and a sixth as a sentence of its own two paragraphs later. Each
/// variant carries what a reader would need to say which name it is about and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameRestriction {
    /// §12.3.5.2's first bullet.
    ///
    /// > The string shall be a PDF text string.
    ///
    /// Decided from the bytes rather than from the decoded string, by
    /// [`pdf_syntax::is_text_string`]: §7.9.2.2's three encodings can each be contradicted by
    /// the bytes that claim them, and `pdf_syntax::text_string` answers U+FFFD for all three.
    TextString,
    /// §12.3.5.2's second bullet.
    ///
    /// > The string shall not contain any embedded NULL (U+0000) characters.
    EmbeddedNull,
    /// §12.3.5.2's third bullet.
    ///
    /// > The number of characters in the string shall be between 1 and 255 inclusive.
    Length {
        /// How many characters the name has, which is the number the sentence bounds.
        characters: usize,
    },
    /// One of the eight §12.3.5.2 names: `/`, `\`, `:`, `*`, `"`, `<`, `>` and `|`.
    ///
    /// > The string shall not contain any of the eight special characters: SOLIDUS (U+002F) (/),
    /// > REVERSE SOLIDUS (U+005C) (\), COLON (U+003A) (:), ASTERISK (U+002A) (*), QUOTATION MARK
    /// > (U+0022) ("), LESS-THAN SIGN (U+003C) (&lt;), GREATER-THAN SIGN (U+003E) (&gt;) and
    /// > VERTICAL LINE (U+007C) (|).
    ///
    /// Raised **once** per name, for the first of the eight it contains: the sentence restricts
    /// the name rather than each character of it, and one statement per name is what keeps this
    /// report proportional to the tree rather than to its content.
    Special {
        /// Which of the eight was met first.
        character: char,
    },
    /// §12.3.5.2's fifth bullet.
    ///
    /// > The last character shall not be a FULL STOP (U+002E) (.).
    TrailingFullStop,
    /// §12.3.5.2's sixth restriction, which is about two names rather than one.
    ///
    /// > In addition to the restriction on naming folders, as just described, it is further
    /// > required that two file names in the same folder do not map to the same string following
    /// > case normalization. Two file names that differ only in case are disallowed within the
    /// > same folder.
    ///
    /// **A folder's name is a file name too**, which is what puts subfolders and files in one
    /// namespace here: the clause defines the term as "\[s]trings that conform to these
    /// restrictions are known as file names" and then applies the restrictions to "\[a] folder, as
    /// well as its associated files". Table 159's `/Name` states the folder half again on its own
    /// — "Two sibling folders shall not share the same name following case normalization" — and
    /// reading the two as one rule is what makes that sentence a restatement rather than a second
    /// rule with a gap between them.
    ///
    /// Raised for **every** member of a colliding group, because the clause forbids the pair and
    /// names no first-come winner.
    Duplicate {
        /// What the colliding names both normalise to.
        normalised: String,
    },
}

/// What a restricted name belongs to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Named {
    /// A folder, by Table 159's `/ID` — the number a file's name-tree key refers to.
    Folder {
        /// The folder's identifier, or 0 where it states none.
        id: u32,
    },
    /// A file, by its `/EmbeddedFiles` key, folder tag and all.
    ///
    /// The key rather than the name, because the key is what identifies the entry in the tree
    /// and what a caller would use to reach the file; [`folder_of`] takes the name back out.
    File {
        /// The name-tree key, as the document writes it.
        key: String,
    },
}

/// One restriction of §12.3.5.2, broken by one name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameDefect {
    /// The name itself: a folder's `/Name`, or the file name part of an `/EmbeddedFiles` key.
    pub name: String,
    /// What the name belongs to.
    pub owner: Named,
    /// Which of the six it breaks.
    pub restriction: NameRestriction,
}

/// The eight characters §12.3.5.2 excludes from a name, in the clause's own order.
const SPECIAL_CHARACTERS: [char; 8] = ['/', '\\', ':', '*', '"', '<', '>', '|'];

/// Which of §12.3.5.2's five per-name requirements a string breaks.
///
/// The clause's bullets, in its own order, minus the first: "\[t]he string shall be a PDF text
/// string" is a statement about the *bytes* a document wrote, which a `&str` no longer has, and
/// [`NameRestriction::TextString`] is raised where those bytes are read instead.
///
/// The length bound is counted in **characters**, which is what the sentence says, so a text
/// string's scalar values are counted and not its UTF-8 length.
///
/// Nothing here refuses anything: a broken restriction is a value, and ADR 1050 is where this
/// program decides what to do with one. That decision is the clause's to offer — "\[a]n
/// interactive PDF processor may choose to support invalid names or not" — and taking it at the
/// point of the read would be taking it in the one place no host could reach.
#[must_use]
pub fn file_name_defects(name: &str) -> Vec<NameRestriction> {
    let mut broken = Vec::new();
    if name.contains('\0') {
        broken.push(NameRestriction::EmbeddedNull);
    }
    let characters = name.chars().count();
    if !(1..=255).contains(&characters) {
        broken.push(NameRestriction::Length { characters });
    }
    if let Some(character) = name.chars().find(|c| SPECIAL_CHARACTERS.contains(c)) {
        broken.push(NameRestriction::Special { character });
    }
    if name.ends_with('.') {
        broken.push(NameRestriction::TrailingFullStop);
    }
    broken
}

/// Whether a string is a *file name* by §12.3.5.2's five per-name requirements.
///
/// The predicate [`file_name_defects`] answers in detail. It is kept because most callers want
/// the question rather than the answer — a panel deciding whether to mark a row, a test asserting
/// that a corpus document conforms — and because a `bool` cannot be misread as a refusal.
#[must_use]
pub fn is_file_name(name: &str) -> bool {
    file_name_defects(name).is_empty()
}

/// A name "following case normalization", which §12.3.5.2 sends to Unicode Standard Annex #21.
///
/// That annex's caseless matching is the operation it calls toCasefold, and [`crate::case::fold`]
/// is that operation over the annex's own data. It is not lowercasing: U+00DF folds to `ss` and
/// lowercases to itself, so `Straße` and `STRASSE` are one name under the clause and two under
/// the function this used to call. ADR 1086 is the argument, and `case` carries the table.
fn case_normalised(name: &str) -> String {
    crate::case::fold(name)
}

/// §12.3.5.2's sixth restriction, applied to the folder tree and the `/EmbeddedFiles` keys at
/// once, and its five per-name ones applied to the keys.
///
/// One namespace per folder, because that is what "in the same folder" names. A key is in the
/// folder its own tag names — "\[t]he section of the string enclosed by LESS-THAN SIGN
/// GREATER-THAN SIGN(&lt;&gt;) is interpreted as a numeric value that specifies the ID value of
/// the folder with which the file is associated" — and a key that conforms to none of the tag's
/// rules is the root's, which is the clause's own remedy for one: such files "shall be treated as
/// associated with the root folder". A collection that states no `/Folders` at all has one
/// namespace, which is the flat list the clause asks such a document be shown as.
fn names_in_folders(folders: Option<&Folder>, keys: &[String], into: &mut Vec<NameDefect>) {
    let root = folders.map(|folder| folder.id);
    // Normalised name, name, and owner, per folder identifier. A `BTreeMap` because the report is
    // compared in tests and carried across a process boundary, and a hash order is neither.
    let mut namespaces: BTreeMap<Option<u32>, Vec<(String, String, Named)>> = BTreeMap::new();

    for key in keys {
        let (id, name) = match folder_of(key) {
            Some((id, name)) => (Some(id), name.to_owned()),
            None => (None, key.clone()),
        };
        let owner = Named::File { key: key.clone() };
        for restriction in file_name_defects(&name) {
            into.push(NameDefect {
                name: name.clone(),
                owner: owner.clone(),
                restriction,
            });
        }
        namespaces
            .entry(id.or(root))
            .or_default()
            .push((case_normalised(&name), name, owner));
    }

    let mut stack: Vec<&Folder> = folders.into_iter().collect();
    while let Some(folder) = stack.pop() {
        for child in &folder.children {
            namespaces.entry(Some(folder.id)).or_default().push((
                case_normalised(&child.name),
                child.name.clone(),
                Named::Folder { id: child.id },
            ));
            stack.push(child);
        }
    }

    for members in namespaces.values() {
        let mut occurrences: BTreeMap<&str, usize> = BTreeMap::new();
        for (normalised, _, _) in members {
            let seen = occurrences.entry(normalised.as_str()).or_default();
            *seen = seen.saturating_add(1);
        }
        for (normalised, name, owner) in members {
            if occurrences.get(normalised.as_str()).copied() > Some(1) {
                into.push(NameDefect {
                    name: name.clone(),
                    owner: owner.clone(),
                    restriction: NameRestriction::Duplicate {
                        normalised: normalised.clone(),
                    },
                });
            }
        }
    }
}

/// Table 154's schema: a field dictionary per writer-chosen key.
fn schema(document: &Document, dict: &Dictionary) -> BTreeMap<String, Field> {
    let schema = document.get_key(dict, "Schema");
    let Some(schema) = schema.as_dict() else {
        return BTreeMap::new();
    };
    schema
        .iter()
        .filter(|(key, _)| key.as_bytes() != b"Type")
        .filter_map(|(key, value)| {
            let field = document.resolve(value);
            let field = field.as_dict()?;
            Some((
                String::from_utf8_lossy(key.as_bytes()).into_owned(),
                Field {
                    kind: field_kind(document.get_key(field, "Subtype").as_name()?.as_bytes()),
                    name: match document.get_key(field, "N") {
                        Object::String(bytes) => pdf_syntax::text_string(&bytes),
                        _ => String::new(),
                    },
                    order: document.integer_key(field, "O"),
                    visible: !matches!(document.get_key(field, "V"), Object::Boolean(false)),
                    editable: matches!(document.get_key(field, "E"), Object::Boolean(true)),
                },
            ))
        })
        .collect()
}

/// Table 155's `/Subtype`.
fn field_kind(name: &[u8]) -> FieldKind {
    match name {
        b"S" => FieldKind::Text,
        b"D" => FieldKind::Date,
        b"N" => FieldKind::Number,
        b"F" => FieldKind::FileName,
        b"Desc" => FieldKind::Description,
        b"ModDate" => FieldKind::ModificationDate,
        b"CreationDate" => FieldKind::CreationDate,
        b"Size" => FieldKind::Size,
        b"CompressedSize" => FieldKind::CompressedSize,
        other => FieldKind::Other(String::from_utf8_lossy(other).into_owned()),
    }
}

/// Table 153's `/View`, whose default is `D`.
fn view(name: Option<&[u8]>) -> View {
    match name {
        Some(b"T") => View::Tile,
        Some(b"H") => View::Hidden,
        Some(b"C") => View::Navigator,
        _ => View::Details,
    }
}

/// Table 156's sort dictionary.
///
/// Table 156 pairs `/S` and `/A` by position — the `/A` entry at an index is the direction of the
/// `/S` field at the same index — so a wrong-typed element of either array keeps its slot while the
/// two are paired, and only then is the field it named dropped. Removing it first would shift
/// every later direction onto the wrong field. A wrong-typed `/A` element is read as Table 156's
/// default, ascending; each is logged as `COLLECTION_ENTRY_UNUSABLE`.
fn sort(document: &Document, dict: &Dictionary) -> Option<Sort> {
    let sort = document.get_key(dict, "Sort");
    let sort = sort.as_dict()?;
    let named: Vec<Option<String>> = match document.get_key(sort, "S") {
        Object::Name(name) => vec![Some(String::from_utf8_lossy(name.as_bytes()).into_owned())],
        Object::Array(items) => items
            .iter()
            .map(|entry| {
                let name = document
                    .resolve(entry)
                    .as_name()
                    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned());
                if name.is_none() {
                    collection_entry_unusable(document);
                }
                name
            })
            .collect(),
        _ => Vec::new(),
    };
    let directions: Vec<bool> = match document.get_key(sort, "A") {
        // "If the value is a boolean, it specifies whether the interactive PDF processor shall
        // sort the items in the collection in ascending order": every field, so once per field.
        Object::Boolean(value) => vec![value; named.len().max(1)],
        Object::Array(items) => items
            .iter()
            .map(|entry| {
                if let Object::Boolean(value) = document.resolve(entry) {
                    value
                } else {
                    collection_entry_unusable(document);
                    true
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut fields = Vec::new();
    let mut ascending = Vec::new();
    for (index, field) in named.into_iter().enumerate() {
        if let Some(field) = field {
            fields.push(field);
            // not a repair: ISO 32000-2 §12.3.5.2 (Table 156) — "the missing entries in the A
            // array shall be assumed to be true".
            ascending.push(directions.get(index).copied().unwrap_or(true));
        }
    }
    if fields.is_empty() && !directions.is_empty() {
        ascending = directions;
    }
    Some(Sort { fields, ascending })
}

/// Table 160's navigator.
fn navigator(document: &Document, dict: &Dictionary) -> Option<Navigator> {
    let navigator = document.get_key(dict, "Navigator");
    let navigator = navigator.as_dict()?;
    let layout = |name: &[u8]| match name {
        b"D" => Layout::View(View::Details),
        b"T" => Layout::View(View::Tile),
        b"H" => Layout::View(View::Hidden),
        b"FilmStrip" => Layout::FilmStrip,
        b"FreeForm" => Layout::FreeForm,
        b"Linear" => Layout::Linear,
        b"Tree" => Layout::Tree,
        other => Layout::Custom(String::from_utf8_lossy(other).into_owned()),
    };
    let layouts = match document.get_key(navigator, "Layout") {
        Object::Name(name) => vec![layout(name.as_bytes())],
        Object::Array(items) => items
            .iter()
            .filter_map(|entry| {
                document
                    .resolve(entry)
                    .as_name()
                    .map(|name| layout(name.as_bytes()))
            })
            .collect(),
        _ => Vec::new(),
    };
    Some(Navigator { layouts })
}

/// Table 157's colours.
fn colours(document: &Document, dict: &Dictionary) -> Colours {
    let colours = document.get_key(dict, "Colors");
    let Some(colours) = colours.as_dict() else {
        return Colours::default();
    };
    let rgb = |key: &str| {
        let value = document.get_key(colours, key);
        let array = value.as_array()?;
        let [r, g, b, ..] = array else {
            return None;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a colour component in f32, as every colour in this crate is"
        )]
        Some([
            document.resolve(r).as_number()? as f32,
            document.resolve(g).as_number()? as f32,
            document.resolve(b).as_number()? as f32,
        ])
    };
    Colours {
        background: rgb("Background"),
        card_background: rgb("CardBackground"),
        card_border: rgb("CardBorder"),
        primary_text: rgb("PrimaryText"),
        secondary_text: rgb("SecondaryText"),
    }
}

/// Table 158's splitter bar.
fn split(document: &Document, dict: &Dictionary) -> Option<Split> {
    let split = document.get_key(dict, "Split");
    let split = split.as_dict()?;
    Some(Split {
        direction: match document
            .get_key(split, "Direction")
            .as_name()
            .map(|name| name.as_bytes().to_vec())
            .as_deref()
        {
            Some(b"V") => SplitDirection::Vertical,
            Some(b"N") => SplitDirection::None,
            _ => SplitDirection::Horizontal,
        },
        position: position(document, split),
    })
}

/// Table 158's `/Position`: "Values shall range from 0 to 100". A value outside the range is read
/// as the nearer end, and one that is no number as absent, each logged as
/// `COLLECTION_ENTRY_UNUSABLE`.
fn position(document: &Document, split: &Dictionary) -> Option<f32> {
    let stated = document.get_key(split, "Position");
    let value = stated.as_number();
    if value.is_none_or(|value| !(0.0..=100.0).contains(&value)) && !stated.is_null() {
        collection_entry_unusable(document);
    }
    value.map(|value| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a percentage, clamped to 0..=100 on the next line"
        )]
        let value = value as f32;
        value.clamp(0.0, 100.0)
    })
}

/// Logs a collection entry this reader read past. A collection's dictionaries are read without
/// their objects, so the repair is placed at the file.
#[cold]
fn collection_entry_unusable(document: &Document) {
    document.record_repair(
        &crate::repair::COLLECTION_ENTRY_UNUSABLE,
        pdf_syntax::Site::WholeFile,
    );
}

/// Table 159's folder tree, from Table 153's `/Folders` downwards.
fn folders(document: &Document, dict: &Dictionary, names: &mut Vec<NameDefect>) -> Option<Folder> {
    let root = document.get_key(dict, "Folders");
    let root = root.as_dict()?;
    let mut visited = std::collections::BTreeSet::new();
    // The root's own identity goes into the visited set before the walk starts, because Table
    // 153 makes `/Folders` "an indirect reference" and a `/Child` pointing back at it would
    // otherwise read the whole tree a second time. §12.3.5.2 says the root is "the single common
    // ancestor of all other folders", so a folder that contains it is a file contradicting
    // itself.
    if let Some(id) = dict.get("Folders").and_then(Object::as_reference) {
        visited.insert(id);
    }
    let mut budget = MAX_FOLDERS;
    Some(folder(document, root, 0, &mut visited, &mut budget, names))
}

/// One folder and its `/Child`–`/Next` descendants.
fn folder(
    document: &Document,
    dict: &Dictionary,
    depth: usize,
    visited: &mut std::collections::BTreeSet<ObjectId>,
    budget: &mut usize,
    names: &mut Vec<NameDefect>,
) -> Folder {
    // Table 159 makes `/ID` "(Required; PDF 2.0) A non-negative integer": a folder without one
    // is read as folder 0, and logged as `COLLECTION_ENTRY_UNUSABLE`.
    let id = document
        .integer_key(dict, "ID")
        .and_then(|id| u32::try_from(id).ok())
        .unwrap_or_else(|| {
            collection_entry_unusable(document);
            0
        });
    // §12.3.5.2's first restriction is the one that needs the bytes: "[t]he string shall be a PDF
    // text string", and `text_string` answers U+FFFD for every way that can be false.
    let stated = document.get_key(dict, "Name");
    let name = match &stated {
        Object::String(bytes) => pdf_syntax::text_string(bytes),
        _ => String::new(),
    };
    let owner = Named::Folder { id };
    if !matches!(&stated, Object::String(bytes) if pdf_syntax::is_text_string(bytes)) {
        names.push(NameDefect {
            name: name.clone(),
            owner: owner.clone(),
            restriction: NameRestriction::TextString,
        });
    }
    for restriction in file_name_defects(&name) {
        names.push(NameDefect {
            name: name.clone(),
            owner: owner.clone(),
            restriction,
        });
    }

    let mut children = Vec::new();
    if depth < MAX_DEPTH {
        // `/Child` is "the first child folder" and `/Next` chains the rest at that level, which
        // is §12.3.3's outline shape again — so it gets the outline's defence: follow the two
        // forward links only, and refuse to visit an object twice.
        let mut next = dict.get("Child").and_then(Object::as_reference);
        while let Some(id) = next {
            if *budget == 0 || !visited.insert(id) {
                break;
            }
            *budget = budget.saturating_sub(1);
            let child = document.get(id);
            let Some(child) = child.as_dict() else {
                break;
            };
            children.push(folder(
                document,
                child,
                depth.saturating_add(1),
                visited,
                budget,
                names,
            ));
            next = child.get("Next").and_then(Object::as_reference);
        }
    }
    Folder {
        id,
        name,
        description: match document.get_key(dict, "Desc") {
            Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
            _ => None,
        },
        item: item(document, dict),
        has_thumbnail: document.get_key(dict, "Thumb").as_stream().is_some(),
        children,
    }
}

/// §7.11.6's collection item, from a `/CI` on a folder or on a file specification.
#[must_use]
pub fn item(document: &Document, dict: &Dictionary) -> Item {
    let item = document.get_key(dict, "CI");
    let Some(item) = item.as_dict() else {
        return Item::default();
    };
    Item {
        values: item
            .iter()
            .filter(|(key, _)| key.as_bytes() != b"Type")
            .map(|(key, value)| {
                let resolved = document.resolve(value);
                let (data, prefix) = match resolved.as_dict() {
                    // Table 47's subitem: the data and a prefix the sort ignores.
                    Some(subitem) => (
                        document.get_key(subitem, "D"),
                        match document.get_key(subitem, "P") {
                            Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                            _ => None,
                        },
                    ),
                    None => (resolved, None),
                };
                (
                    String::from_utf8_lossy(key.as_bytes()).into_owned(),
                    Value { data, prefix },
                )
            })
            .collect(),
    }
}

/// The `/EmbeddedFiles` keys, in the tree's own order.
///
/// Kept here rather than in [`crate::attachment`] because the *keys* are this clause's business:
/// §12.3.5.2 puts a folder identifier inside them, and an attachment's own name is its file
/// specification's.
#[must_use]
pub fn embedded_file_keys(document: &Document) -> Vec<String> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return Vec::new();
    };
    let files = document.get_key(names, "EmbeddedFiles");
    let Some(files) = files.as_dict() else {
        return Vec::new();
    };
    crate::attachment::pairs_of(document, files)
        .into_iter()
        .map(|(key, _)| pdf_syntax::text_string(&key))
        .collect()
}

/// The `/EmbeddedFiles` keys in the order Table 153's `/Sort` states, or `None` where the
/// collection states none.
///
/// §12.3.5.1's Table 153 states what the entry is for:
///
/// > A collection sort dictionary, which specifies the order in which items in the collection
/// > shall be sorted in the user interface
///
/// A `shall` about the *order rows stand in*, which is why this is computed here and not in a
/// panel: the values it orders by are in two places a host does not hold at once — §7.11.6's
/// collection item on each file specification's `/CI`, which only a `Document` can reach, and
/// the file-related entries [`crate::attachment::Attachment`] already carries — and three
/// windows each pairing them up would be three answers to one clause (ADR 1168).
///
/// # What Table 156 states, and what it leaves to a reader
///
/// `/S` names the fields, in precedence order: "if multiple collection item dictionaries have
/// the same value for the first field named in the array, the values for successive fields named
/// in the array shall be used for sorting, until a unique order is determined or until the named
/// fields are exhausted." `/A` says which of them ascend, and [`Sort::ascending`] applies the
/// clause's rule for a single boolean and for a short array. §12.3.5.1 fixes the three
/// comparisons by the field's *type* rather than by the object's: text "ordered lexically from
/// smaller to larger", numbers "numerically from smaller to larger", dates "from oldest to
/// newest".
///
/// Three things the clause does not state, decided here and written down as decisions:
///
/// - **Lexical order is this reader's**, and the clause says so: "NOTE 3 Lexical ordering is an
///   implementation dependency for interactive PDF processors." What this uses is the ordering
///   of the decoded text string's Unicode scalar values, which is stable, is the same on every
///   machine this program runs on, and is what `str`'s own comparison is.
/// - **A member with no value for a field sorts after every member that has one**, in both
///   directions, so that the `/A` flag reorders the values a document stated rather than
///   shuffling the ones it did not. A field the schema does not describe at all leaves every
///   member valueless, which makes it a tie and hands the ordering to the next field — the
///   clause's own tie-breaking rule doing the work.
/// - **The name-tree order breaks a tie the named fields could not.** Table 156 stops at "until
///   the named fields are exhausted" and says nothing about what is left; the tree's own order is
///   the one order the document also stated, so nothing is invented.
///
/// Table 47's prefix is not consulted, because its own entry says not to: "\[t]his entry is
/// ignored when an interactive PDF processor sorts the items in the collection."
#[must_use]
pub fn sorted_keys(
    document: &Document,
    collection: &Collection,
    attachments: &[crate::attachment::Attachment],
) -> Option<Vec<String>> {
    let sort = collection.sort.as_ref()?;
    // A `/Sort` naming no field states no order — Table 156 makes `/S` required, so this is a
    // malformed dictionary rather than an empty instruction, and the tree's order stands.
    let fields: Vec<(&String, &Field, bool)> = sort
        .fields
        .iter()
        .enumerate()
        .filter_map(|(at, name)| Some((name, collection.schema.get(name)?, sort.ascending(at))))
        .collect();
    if fields.is_empty() {
        return None;
    }
    let items = items_by_key(document);
    let mut members: Vec<(usize, &crate::attachment::Attachment, &Item)> = attachments
        .iter()
        // not a repair: a lookup in this reader's own index; an attachment with no item has no
        // fields, an empty set.
        .enumerate()
        .map(|(at, attachment)| {
            (
                at,
                attachment,
                // not a repair: a lookup in this reader's own index; an attachment with no item
                //   has no field values, which is the empty set.
                items.get(&attachment.name).unwrap_or(&EMPTY),
            )
        })
        .collect();
    members.sort_by(|left, right| {
        for (key, field, ascending) in &fields {
            let ordering = compare(
                sortable(key, field, left.1, left.2).as_ref(),
                sortable(key, field, right.1, right.2).as_ref(),
                *ascending,
            );
            if ordering != std::cmp::Ordering::Equal {
                return ordering;
            }
        }
        // The tree's own order, which is the tie Table 156 leaves standing.
        left.0.cmp(&right.0)
    });
    Some(
        members
            .into_iter()
            .map(|(_, attachment, _)| attachment.name.clone())
            .collect(),
    )
}

/// A member that states no collection item at all, which most files in most collections do.
static EMPTY: std::sync::LazyLock<Item> = std::sync::LazyLock::new(Item::default);

/// Every `/EmbeddedFiles` key with the §7.11.6 collection item its file specification states.
///
/// The tree is walked once rather than per field, and the key is the tree's rather than the
/// file's, which is what [`crate::attachment::Attachment::name`] carries for a document-level
/// embedded file.
fn items_by_key(document: &Document) -> BTreeMap<String, Item> {
    let Ok(catalog) = document.catalog() else {
        return BTreeMap::new();
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return BTreeMap::new();
    };
    let files = document.get_key(names, "EmbeddedFiles");
    let Some(files) = files.as_dict() else {
        return BTreeMap::new();
    };
    crate::attachment::pairs_of(document, files)
        .into_iter()
        .filter_map(|(key, spec)| {
            let spec = document.resolve(&spec);
            let dict = spec.as_dict()?;
            Some((pdf_syntax::text_string(&key), item(document, dict)))
        })
        .collect()
}

/// One member's value for one field, in the form §12.3.5.1 compares it in.
///
/// Three forms rather than one, because the clause states three comparisons and fixes which by
/// the *field's* type: "\[t]he type of sorting depends on the type of data".
#[derive(Debug, PartialEq)]
enum Sortable {
    /// A text field's string, compared by its Unicode scalar values.
    Text(String),
    /// A number field's value.
    Number(f64),
    /// A date field's instant, in whole minutes — `pdf_syntax::Date::instant`, which is what
    /// orders "from oldest to newest" across two time zones.
    Instant(i64),
}

/// What this member states for this field, or `None` where it states nothing.
///
/// Table 155's own division decides where to look: the first three subtypes are "types of fields
/// in the collection item or collection subitem dictionary" and the rest are "file-related
/// fields", whose data "is already in the file specification".
fn sortable(
    key: &str,
    field: &Field,
    attachment: &crate::attachment::Attachment,
    item: &Item,
) -> Option<Sortable> {
    let of_date = |written: &Option<String>| {
        written
            .as_deref()
            .and_then(pdf_syntax::Date::parse)
            .map(|date| Sortable::Instant(date.instant()))
    };
    match &field.kind {
        FieldKind::Text => match &item.values.get(key)?.data {
            Object::String(bytes) => Some(Sortable::Text(pdf_syntax::text_string(bytes))),
            _ => None,
        },
        FieldKind::Number => item.values.get(key)?.data.as_number().map(Sortable::Number),
        FieldKind::Date => match &item.values.get(key)?.data {
            Object::String(bytes) => pdf_syntax::Date::parse(&pdf_syntax::text_string(bytes))
                .map(|date| Sortable::Instant(date.instant())),
            _ => None,
        },
        FieldKind::FileName => attachment.file_name.clone().map(Sortable::Text),
        FieldKind::Description => attachment.description.clone().map(Sortable::Text),
        FieldKind::ModificationDate => of_date(&attachment.modified),
        FieldKind::CreationDate => of_date(&attachment.created),
        #[expect(
            clippy::cast_precision_loss,
            reason = "Table 45's /Size is a byte count; the comparison only has to order two of \
                      them, and no embedded file this reader can hold approaches 2^53 bytes"
        )]
        FieldKind::Size => attachment.size.map(|size| Sortable::Number(size as f64)),
        // Table 155: "the length of the embedded file stream, as identified by the Length entry
        // in the embedded file". The column shows the same figure, and in an encrypted file it is
        // not the length of the data this reader holds.
        #[expect(
            clippy::cast_precision_loss,
            reason = "a stream length, for the same reason /Size's is"
        )]
        FieldKind::CompressedSize => Some(Sortable::Number(crate::attachment::compressed_size(
            &attachment.stream,
        ) as f64)),
        // A subtype this standard does not define names data whose *type* is unknown, so there is
        // no comparison to make: every member ties and the next field decides.
        FieldKind::Other(_) => None,
    }
}

/// Two members' values for one field, with `/A`'s direction applied to the ones that exist.
///
/// A missing value sorts last whichever way the field runs — see [`sorted_keys`], where that is
/// written down as a decision.
fn compare(
    left: Option<&Sortable>,
    right: Option<&Sortable>,
    ascending: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (Some(left), Some(right)) = (left, right) else {
        return match (left.is_some(), right.is_some()) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => Ordering::Equal,
        };
    };
    let ordering = match (left, right) {
        (Sortable::Text(left), Sortable::Text(right)) => left.cmp(right),
        (Sortable::Number(left), Sortable::Number(right)) => {
            // not a repair: the order of two numbers this reader compared, not a value the file
            // states.
            left.partial_cmp(right).unwrap_or(Ordering::Equal)
        }
        (Sortable::Instant(left), Sortable::Instant(right)) => left.cmp(right),
        // The schema says what type the field is and both values were read under it, so two
        // members can only differ in form where one of them is not what the schema describes.
        // A comparison between two different things is not one, and a tie hands the ordering to
        // the next field.
        _ => Ordering::Equal,
    };
    if ascending {
        ordering
    } else {
        ordering.reverse()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Collection, FieldKind, Initial, Layout, NameDefect, NameRestriction, Named, SplitDirection,
        View, file_name_defects, folder_of, is_file_name, sorted_keys,
    };
    use pdf_syntax::{Document, Object};

    /// Builds a document from object bodies numbered from 1.
    fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }

    /// A collection with three files, sorted by Table 156's `/S` and `/A`.
    ///
    /// Placing the valueless file last in both directions is this program's choice: Table 156
    /// states no position for an item with no value (see [`sorted_keys`]).
    ///
    /// §12.3.5.1's Table 153, on the entry this is about:
    ///
    /// > A collection sort dictionary, which specifies the order in which items in the collection
    /// > shall be sorted in the user interface
    ///
    /// The field is a `/Subtype /N` number, so its values are in §7.11.6's `/CI` and nowhere else
    /// — which is what makes this a reading of the clause rather than a `sort_by` over names.
    /// Three claims: `/A true` is "ordered numerically from smaller to larger", `/A false` is that
    /// reversed, and the file whose item states no value for the field sorts after both either
    /// way, because a direction a reader chose must not shuffle what the document did not state.
    /// Table 156's two forms of `/A` say different things over two fields: the boolean is every
    /// field's direction, and a one-entry array is the first field's, the second taking the
    /// default `true` the clause assumes for a missing entry.
    #[test]
    fn a_boolean_directs_every_field_and_a_short_array_only_its_own() {
        let directions = |a: &str| {
            let document = document(&[&format!(
                "<< /Type /Catalog /Collection << /Sort << /S [/x /y] /A {a} >> >> >>"
            )]);
            let catalog = document.catalog().expect("a catalog");
            let collection = document.get_key(&catalog, "Collection");
            let sort = super::sort(&document, collection.as_dict().expect("a collection"))
                .expect("a /Sort");
            [sort.ascending(0), sort.ascending(1)]
        };
        assert_eq!(directions("false"), [false, false]);
        assert_eq!(directions("[false]"), [false, true]);
        assert_eq!(directions("[false true false]"), [false, true]);
    }

    /// Table 156 pairs `/S` and `/A` by position, so a wrong-typed element keeps its slot: under
    /// `/S [/a 5 /b] /A [true true false]` the field `/b` is the third `/S` entry and sorts by the
    /// third `/A` entry, descending, and `/S [/a /b] /A [5 false]` sorts `/b` by its own `false`,
    /// the unusable `5` read as the default, ascending.
    #[test]
    fn a_wrong_typed_entry_keeps_its_position_in_the_pairing() {
        let read = |s: &str, a: &str| {
            let document = document(&[&format!(
                "<< /Type /Catalog /Collection << /Sort << /S {s} /A {a} >> >> >>"
            )]);
            let catalog = document.catalog().expect("a catalog");
            let collection = document.get_key(&catalog, "Collection");
            super::sort(&document, collection.as_dict().expect("a collection")).expect("a /Sort")
        };
        let sort = read("[/a 5 /b]", "[true true false]");
        assert_eq!(sort.fields, ["a", "b"]);
        assert_eq!([sort.ascending(0), sort.ascending(1)], [true, false]);
        let sort = read("[/a /b]", "[5 false]");
        assert_eq!([sort.ascending(0), sort.ascending(1)], [true, false]);
    }

    #[test]
    fn a_collection_sorts_its_files_by_the_field_table_156_names() {
        let doc = |ascending: &str| {
            document(&[
                "<< /Type /Catalog /Collection 2 0 R /Names << /EmbeddedFiles << /Names \
                 [(a.txt) 3 0 R (b.txt) 4 0 R (c.txt) 5 0 R] >> >> >>",
                &format!(
                    "<< /Type /Collection /Schema << /Type /CollectionSchema \
                     /order << /Subtype /N /N (Order) >> >> /Sort << /S /order{ascending} >> >>"
                ),
                "<< /Type /Filespec /UF (a.txt) /EF << /F 6 0 R >> /CI << /order 20 >> >>",
                "<< /Type /Filespec /UF (b.txt) /EF << /F 6 0 R >> /CI << /order 10 >> >>",
                "<< /Type /Filespec /UF (c.txt) /EF << /F 6 0 R >> >>",
                "<< /Type /EmbeddedFile /Length 2 >>\nstream\nhi\nendstream",
            ])
        };

        let up = doc("");
        let files = crate::attachment::attachments(&up);
        assert_eq!(files.len(), 3, "the tree's three entries: {files:?}");
        let collection = Collection::read(&up).expect("a collection");
        assert_eq!(
            sorted_keys(&up, &collection, &files).expect("a /Sort"),
            ["b.txt", "a.txt", "c.txt"],
            "10 before 20, and the file stating no value after both"
        );

        let down = doc(" /A false");
        let files = crate::attachment::attachments(&down);
        let collection = Collection::read(&down).expect("a collection");
        assert_eq!(
            sorted_keys(&down, &collection, &files).expect("a /Sort"),
            ["a.txt", "b.txt", "c.txt"],
            "/A false reverses the values and leaves the absent one last"
        );
    }

    /// Table 156's tie-breaking, and a collection that states no `/Sort` at all.
    ///
    /// §12.3.5.1's Table 156, on the `/S` array:
    ///
    /// > if multiple collection item dictionaries have the same value for the first field named
    /// > in the array, the values for successive fields named in the array shall be used for
    /// > sorting, until a unique order is determined or until the named fields are exhausted.
    ///
    /// The second field is a `/Subtype /F` file-related one, whose value is the file
    /// specification's `/UF` rather than the item's — so this is also the assertion that both of
    /// Table 155's groups reach the comparison.
    #[test]
    fn a_second_field_breaks_a_tie_and_no_sort_states_no_order() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R /Names << /EmbeddedFiles << /Names \
             [(a.txt) 3 0 R (b.txt) 4 0 R] >> >> >>",
            "<< /Type /Collection /Schema << /Type /CollectionSchema \
             /order << /Subtype /N /N (Order) >> /file << /Subtype /F /N (Name) >> >> \
             /Sort << /S [/order /file] /A [true false] >> >>",
            "<< /Type /Filespec /UF (a.txt) /EF << /F 5 0 R >> /CI << /order 1 >> >>",
            "<< /Type /Filespec /UF (b.txt) /EF << /F 5 0 R >> /CI << /order 1 >> >>",
            "<< /Type /EmbeddedFile /Length 2 >>\nstream\nhi\nendstream",
        ]);
        let files = crate::attachment::attachments(&doc);
        let collection = Collection::read(&doc).expect("a collection");
        assert_eq!(
            sorted_keys(&doc, &collection, &files).expect("a /Sort"),
            ["b.txt", "a.txt"],
            "the first field ties, and the second runs descending by /A's second entry"
        );

        // A collection stating no `/Sort` states no order, and the `/EmbeddedFiles` tree's own
        // order — which is what a panel already shows — stands.
        let quiet = document(&[
            "<< /Type /Catalog /Collection 2 0 R >>",
            "<< /Type /Collection >>",
        ]);
        let collection = Collection::read(&quiet).expect("a collection");
        assert_eq!(sorted_keys(&quiet, &collection, &[]), None);
    }

    /// Table 155 has `CompressedSize` be "the length of the embedded file stream, as identified by the
    /// Length entry in the embedded file". The column shows that entry, so the rows stand in its order,
    /// also where the data this reader holds are of another length: here because the first stream's
    /// entry is wrong, and in any encrypted file because the entry counts the ciphertext.
    #[test]
    fn a_sort_by_compressed_size_follows_the_length_the_column_shows() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R /Names << /EmbeddedFiles << /Names \
             [(a.txt) 3 0 R (b.txt) 4 0 R] >> >> >>",
            "<< /Type /Collection /Schema << /Type /CollectionSchema \
             /packed << /Subtype /CompressedSize /N (Packed) >> >> /Sort << /S /packed >> >>",
            "<< /Type /Filespec /UF (a.txt) /EF << /F 5 0 R >> >>",
            "<< /Type /Filespec /UF (b.txt) /EF << /F 6 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 900000 >>\nstream\nhi\nendstream",
            "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream",
        ]);
        let files = crate::attachment::attachments(&doc);
        let held: Vec<usize> = files.iter().map(|file| file.stream.data.len()).collect();
        assert!(
            held[0] < held[1],
            "the data are the other way round: {held:?}"
        );
        let collection = Collection::read(&doc).expect("a collection");
        assert_eq!(
            sorted_keys(&doc, &collection, &files).expect("a /Sort"),
            ["b.txt", "a.txt"]
        );
    }

    /// §12.3.5.2's EXAMPLE 1, an email in-box, read as five columns and a sort.
    ///
    /// > /Collection << /Type /Collection /Schema << /Type /CollectionSchema
    /// > /from <</Subtype /S /N (From) /O 1 /V true /E false>> … >> /D (Doc1) /View /D
    /// > /Sort <</S /date /A false>> >>
    ///
    /// The interesting entry is `/size`, whose `/Subtype /Size` makes it a *file-related* field:
    /// its value is not in the collection item at all but in the embedded file's parameter
    /// dictionary, which is the division [`FieldKind::is_in_the_item`] answers.
    #[test]
    fn the_clauses_own_email_inbox_reads_as_five_columns() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R >>",
            "<< /Type /Collection /Schema << /Type /CollectionSchema \
             /from << /Subtype /S /N (From) /O 1 /V true /E false >> \
             /to << /Subtype /S /N (To) /O 2 /V true /E false >> \
             /date << /Subtype /D /N (Date received) /O 3 /V true /E false >> \
             /subject << /Subtype /S /N (Subject) /O 4 /V true /E false >> \
             /size << /Subtype /Size /N (Size) /O 5 /V true /E false >> >> \
             /D (Doc1) /View /D /Sort << /S /date /A false >> >>",
        ]);
        let collection = Collection::read(&doc).expect("a collection");
        assert_eq!(collection.schema.len(), 5);
        assert_eq!(
            collection.view,
            View::Details,
            "/View /D and its own default"
        );

        let from = collection.schema.get("from").expect("the from column");
        assert_eq!(from.kind, FieldKind::Text);
        assert_eq!(from.name, "From");
        assert_eq!(from.order, Some(1));
        assert!(from.visible && !from.editable);

        let date = collection.schema.get("date").expect("the date column");
        assert_eq!(date.kind, FieldKind::Date);
        assert!(date.kind.is_in_the_item());

        let size = collection.schema.get("size").expect("the size column");
        assert_eq!(size.kind, FieldKind::Size);
        assert!(
            !size.kind.is_in_the_item(),
            "a /Size field's data is the embedded file's, not the item's"
        );

        let sort = collection.sort.clone().expect("a /Sort");
        assert_eq!(sort.fields, ["date"]);
        assert!(!sort.ascending(0), "/A false is newest first for a date");
        assert_eq!(
            sort.ascending,
            [false],
            "one boolean is the direction of every field /S names"
        );

        assert_eq!(
            collection.initial_document(&doc),
            Initial::Empty,
            "/D names Doc1 and this document embeds nothing at all"
        );
    }

    /// A collection item with a subitem: §7.11.6's two dictionaries, in the EXAMPLE 2 that
    /// §12.3.5.2 gives for them.
    ///
    /// > /CI << /Type /CollectionItem /from (Tom Jones) /to (Marry Jones)
    /// > /subject << /Type /CollectionSubitem /P (Re:) /D (Let's have lunch on Friday!) >>
    /// > /date (D:20050621094703-07'00) >>
    ///
    /// The prefix is kept apart from the data because Table 47 makes them behave differently:
    /// it is shown to a person and "ignored when an interactive PDF processor sorts the items".
    #[test]
    fn a_collection_subitem_keeps_its_prefix_apart_from_its_data() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Filespec /F (mail.eml) /CI << /Type /CollectionItem \
             /from (Tom Jones) /to (Marry Jones) \
             /subject << /Type /CollectionSubitem /P (Re:) /D (Let's have lunch on Friday!) >> \
             /date (D:20050621094703-07'00) >> >>",
        ]);
        let specification = doc
            .get(pdf_syntax::ObjectId {
                number: 3,
                generation: 0,
            })
            .as_dict()
            .cloned()
            .expect("a file specification");
        let item = super::item(&doc, &specification);
        assert_eq!(item.values.len(), 4, "/Type is not a field: {item:?}");

        let from = item.values.get("from").expect("the from value");
        assert_eq!(from.data, Object::String("Tom Jones".as_bytes().into()));
        assert!(from.prefix.is_none());

        let subject = item.values.get("subject").expect("the subject value");
        assert_eq!(subject.prefix.as_deref(), Some("Re:"));
        assert_eq!(
            subject.data,
            Object::String("Let's have lunch on Friday!".as_bytes().into()),
            "the prefix is not part of the value the sort compares"
        );
    }

    /// §12.3.5.2's naming convention: a folder identifier inside a name tree key.
    ///
    /// Four rules, and the failure of any of them means the root folder rather than an error —
    /// files that "do not conform to these rules shall be treated as associated with the root
    /// folder".
    #[test]
    fn a_files_folder_is_written_into_its_name_tree_key() {
        assert_eq!(folder_of("<3>report.pdf"), Some((3, "report.pdf")));
        assert_eq!(folder_of("<0>a"), Some((0, "a")));
        assert_eq!(folder_of("<12345>x.txt"), Some((12345, "x.txt")));
        assert_eq!(folder_of("<>x"), None, "one or more digits, not none");
        assert_eq!(folder_of("<3x>y"), None, "digits only inside the brackets");
        assert_eq!(
            folder_of("report.pdf"),
            None,
            "no marker is the root folder"
        );
        assert_eq!(folder_of("<3 report.pdf"), None, "unclosed");
        assert_eq!(
            folder_of("<3>"),
            Some((3, "")),
            "a marker and an empty name is still a marker"
        );
    }

    /// §12.3.5.2's file name rules: eight characters, no NUL, a length between 1 and 255, and no
    /// trailing full stop.
    #[test]
    fn a_folder_name_is_a_file_name_by_the_clauses_five_rules() {
        assert!(is_file_name("Invoices 2024"));
        assert!(is_file_name("a.b.c"));
        for bad in ["a/b", "a\\b", "a:b", "a*b", "a\"b", "a<b", "a>b", "a|b"] {
            assert!(!is_file_name(bad), "{bad} holds one of the eight");
        }
        assert!(
            !is_file_name("trailing."),
            "the last character is a full stop"
        );
        assert!(!is_file_name("nul\0inside"));
        assert!(!is_file_name(""), "the bound's low end is 1");
        assert!(
            is_file_name(&"a".repeat(255)),
            "\"between 1 and 255 inclusive\" includes 255"
        );
        assert!(!is_file_name(&"a".repeat(256)), "and excludes 256");
        assert!(
            is_file_name(&"é".repeat(255)),
            "the bound counts characters, and 255 of these are 510 bytes"
        );

        // The predicate is the detail collapsed, and the detail is what a report says out loud.
        assert_eq!(
            file_name_defects("a/b."),
            [
                NameRestriction::Special { character: '/' },
                NameRestriction::TrailingFullStop
            ],
            "one name can break two, and each is named"
        );
        assert_eq!(
            file_name_defects("a\u{5c}b"),
            [NameRestriction::Special {
                character: '\u{5c}'
            }],
            "the first of the eight met is the one reported"
        );
    }

    /// Each of §12.3.5.2's five per-name restrictions, reported against the name that breaks it.
    ///
    /// The clause bounds a *name*, and this asserts the five outcomes one at a time so that the
    /// report cannot pass by firing on everything: the first folder here is conforming and is
    /// absent from the answer, which is the half of a sweep that says the sweep is calibrated
    /// (trap 13). Each of the other five breaks exactly one bullet, in the clause's order.
    ///
    /// **The NUL is written as UTF-16BE on purpose.** Table D.3 leaves code 0 undefined, so a
    /// `PDFDocEncoding` name holding a zero byte is caught by the *first* bullet — it is not a
    /// text string at all — and the second bullet is reachable only through an encoding that can
    /// represent U+0000, which is what §7.9.2.2's two Unicode forms do.
    #[test]
    fn each_of_the_clauses_five_restrictions_on_a_name_is_reported_by_itself() {
        let too_long = format!(
            "<< /Type /Folder /ID 3 /Name ({}) /Next 7 0 R >>",
            "a".repeat(256)
        );
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R >>",
            "<< /Type /Collection /Folders 3 0 R >>",
            "<< /Type /Folder /ID 0 /Name (Invoices 2024) /Child 4 0 R >>",
            "<< /Type /Folder /ID 1 /Name 42 /Next 5 0 R >>",
            "<< /Type /Folder /ID 2 /Name <FEFF00610000> /Next 6 0 R >>",
            &too_long,
            "<< /Type /Folder /ID 4 /Name (a:b) /Next 8 0 R >>",
            "<< /Type /Folder /ID 5 /Name (trailing.) >>",
        ]);
        let collection = Collection::read(&doc).expect("a /Collection");
        let reported: Vec<(&Named, &NameRestriction)> = collection
            .invalid_names
            .iter()
            .map(|defect| (&defect.owner, &defect.restriction))
            .collect();
        assert_eq!(
            reported,
            [
                // "The string shall be a PDF text string." — an integer is not one, and the
                // empty name it leaves behind breaks the length bound as well.
                (&Named::Folder { id: 1 }, &NameRestriction::TextString),
                (
                    &Named::Folder { id: 1 },
                    &NameRestriction::Length { characters: 0 }
                ),
                (&Named::Folder { id: 2 }, &NameRestriction::EmbeddedNull),
                (
                    &Named::Folder { id: 3 },
                    &NameRestriction::Length { characters: 256 }
                ),
                (
                    &Named::Folder { id: 4 },
                    &NameRestriction::Special { character: ':' }
                ),
                (&Named::Folder { id: 5 }, &NameRestriction::TrailingFullStop),
            ],
            "folder 0 conforms and is not in the answer: {:?}",
            collection.invalid_names
        );
        assert_eq!(
            collection.invalid_names[2].name, "a\0",
            "the name is carried as the document states it, NUL and all"
        );
    }

    /// §12.3.5.2's sixth restriction: two names in one folder that normalise alike.
    ///
    /// > it is further required that two file names in the same folder do not map to the same
    /// > string following case normalization
    ///
    /// Both members of the pair are named, because the clause forbids the pair and states no
    /// first-come winner. A subfolder and a file collide as well as two files: the clause's term
    /// covers both — "[a] folder, as well as its associated files, have naming restrictions" —
    /// and Table 159 says the folder half again on its own.
    ///
    /// The control is the second folder: `Photos` sits under a *different* parent from `photos`,
    /// so the two are not "in the same folder" and neither is reported.
    #[test]
    fn two_names_in_one_folder_that_differ_only_in_case_are_both_reported() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R /Names 3 0 R >>",
            "<< /Type /Collection /Folders 4 0 R >>",
            "<< /EmbeddedFiles << /Names [ (<1>Report.pdf) 8 0 R (<1>report.pdf) 8 0 R \
             (<2>photos) 8 0 R ] >> >>",
            "<< /Type /Folder /ID 1 /Name (root) /Child 5 0 R >>",
            "<< /Type /Folder /ID 2 /Name (Photos) /Next 6 0 R >>",
            "<< /Type /Folder /ID 3 /Name (Letters) /Next 7 0 R >>",
            "<< /Type /Folder /ID 4 /Name (letters) >>",
            "<< /Type /Filespec /F (x) >>",
        ]);
        let collection = Collection::read(&doc).expect("a /Collection");
        assert_eq!(
            collection.invalid_names,
            [
                NameDefect {
                    name: "Report.pdf".to_owned(),
                    owner: Named::File {
                        key: "<1>Report.pdf".to_owned()
                    },
                    restriction: NameRestriction::Duplicate {
                        normalised: "report.pdf".to_owned()
                    },
                },
                NameDefect {
                    name: "report.pdf".to_owned(),
                    owner: Named::File {
                        key: "<1>report.pdf".to_owned()
                    },
                    restriction: NameRestriction::Duplicate {
                        normalised: "report.pdf".to_owned()
                    },
                },
                NameDefect {
                    name: "Letters".to_owned(),
                    owner: Named::Folder { id: 3 },
                    restriction: NameRestriction::Duplicate {
                        normalised: "letters".to_owned()
                    },
                },
                NameDefect {
                    name: "letters".to_owned(),
                    owner: Named::Folder { id: 4 },
                    restriction: NameRestriction::Duplicate {
                        normalised: "letters".to_owned()
                    },
                },
            ],
            "`Photos` in folder 1 and the file `photos` in folder 2 are in different folders"
        );
    }

    /// The sixth restriction, at the character that made the old instrument answer wrong.
    ///
    /// `Stra\337e.pdf` is `Straße.pdf` in `PDFDocEncoding`, and §12.3.5.2's case normalization folds
    /// it and `STRASSE.PDF` to one string — U+00DF folds to `ss`. `char::to_lowercase`, which
    /// `case_normalised` called until ADR 1086, maps U+00DF to itself, so this pair was a
    /// collision reported as none: the failure this test is the calibration for (trap 13), taken
    /// through `Collection::read` rather than through the fold alone.
    ///
    /// The control is the third file. It is in the same folder and breaks nothing, so a report
    /// that had started naming every name would fail here.
    #[test]
    fn two_names_that_differ_only_by_a_sharp_s_are_both_reported() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R /Names 3 0 R >>",
            "<< /Type /Collection /Folders 4 0 R >>",
            "<< /EmbeddedFiles << /Names [ (<1>Stra\\337e.pdf) 5 0 R (<1>STRASSE.PDF) 5 0 R \
             (<1>notes.txt) 5 0 R ] >> >>",
            "<< /Type /Folder /ID 1 /Name (root) >>",
            "<< /Type /Filespec /F (x) >>",
        ]);
        let collection = Collection::read(&doc).expect("a /Collection");
        assert_eq!(
            collection.invalid_names,
            [
                NameDefect {
                    name: "Stra\u{df}e.pdf".to_owned(),
                    owner: Named::File {
                        key: "<1>Stra\u{df}e.pdf".to_owned()
                    },
                    restriction: NameRestriction::Duplicate {
                        normalised: "strasse.pdf".to_owned()
                    },
                },
                NameDefect {
                    name: "STRASSE.PDF".to_owned(),
                    owner: Named::File {
                        key: "<1>STRASSE.PDF".to_owned()
                    },
                    restriction: NameRestriction::Duplicate {
                        normalised: "strasse.pdf".to_owned()
                    },
                },
            ],
            "the sharp s folds to `ss`, so these two names are one: {:?}",
            collection.invalid_names
        );
    }

    /// A collection whose names all conform reports nothing, and the file names are read too.
    ///
    /// The second half is what the first cannot say: a report that never looked at the
    /// `/EmbeddedFiles` keys would also be empty here, so the same document is asserted twice —
    /// once conforming and once with one key's file name broken.
    #[test]
    fn a_conforming_collection_reports_no_name_and_a_broken_key_reports_one() {
        fn objects(key: &str) -> Vec<String> {
            vec![
                "<< /Type /Catalog /Collection 2 0 R /Names 3 0 R >>".to_owned(),
                "<< /Type /Collection /Folders 4 0 R >>".to_owned(),
                format!("<< /EmbeddedFiles << /Names [ ({key}) 5 0 R ] >> >>"),
                "<< /Type /Folder /ID 1 /Name (Invoices 2024) >>".to_owned(),
                "<< /Type /Filespec /F (x) >>".to_owned(),
            ]
        }
        fn borrow(objects: &[String]) -> Vec<&str> {
            objects.iter().map(String::as_str).collect()
        }

        let good = objects("<1>report.pdf");
        let collection = Collection::read(&document(&borrow(&good))).expect("a /Collection");
        assert!(
            collection.invalid_names.is_empty(),
            "nothing here breaks a restriction: {:?}",
            collection.invalid_names
        );

        let bad = objects("<1>report.");
        let collection = Collection::read(&document(&borrow(&bad))).expect("a /Collection");
        assert_eq!(
            collection.invalid_names,
            [NameDefect {
                name: "report.".to_owned(),
                owner: Named::File {
                    key: "<1>report.".to_owned()
                },
                restriction: NameRestriction::TrailingFullStop,
            }],
            "the restrictions reach the name inside a name-tree key, not only a folder's /Name"
        );
    }

    /// A folder tree, a navigator's layout preference, colours and a splitter bar.
    ///
    /// The layout list is the one entry whose answer depends on the *viewer*: §12.3.6 says a
    /// processor "should present the first one it is capable of displaying in the order present
    /// in the array", so a caller that draws a tree and nothing else gets `Tree` from a file
    /// asking first for something exotic.
    #[test]
    fn a_navigator_names_layouts_in_the_order_the_file_prefers_them() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R >>",
            "<< /Type /Collection /View /C /Navigator 3 0 R /Folders 4 0 R \
             /Colors << /Background [1 1 1] /PrimaryText [0 0 0] >> \
             /Split << /Direction /V /Position 250 >> >>",
            "<< /Type /Navigator /Layout [/Carousel /FreeForm /Tree] >>",
            "<< /Type /Folder /ID 0 /Name (root) /Child 5 0 R /Free [7 99] >>",
            "<< /Type /Folder /ID 1 /Name (Invoices) /Next 6 0 R /Desc (paid) >>",
            "<< /Type /Folder /ID 2 /Name (Photos) /Child 7 0 R >>",
            "<< /Type /Folder /ID 3 /Name (2024) >>",
        ]);
        let collection = Collection::read(&doc).expect("a collection");
        assert_eq!(collection.view, View::Navigator);

        let navigator = collection.navigator.clone().expect("a /Navigator");
        assert_eq!(
            navigator.layouts,
            vec![
                Layout::Custom("Carousel".to_owned()),
                Layout::FreeForm,
                Layout::Tree
            ]
        );
        assert_eq!(
            navigator.preferred(&[Layout::Tree, Layout::View(View::Details)]),
            Some(Layout::Tree),
            "the first the file names that this viewer can draw"
        );
        assert_eq!(
            navigator.preferred(&[Layout::FreeForm, Layout::Tree]),
            Some(Layout::FreeForm),
            "the file's order decides, not the viewer's"
        );
        assert_eq!(navigator.preferred(&[Layout::Linear]), None);

        let root = collection.folders.as_ref().expect("a root folder");
        assert_eq!(root.name, "root");
        assert_eq!(
            root.children.iter().map(|f| f.id).collect::<Vec<_>>(),
            vec![1, 2],
            "/Child enters the level and /Next walks it"
        );
        assert_eq!(root.children[0].description.as_deref(), Some("paid"));
        assert_eq!(root.children[1].children[0].name, "2024");
        assert_eq!(collection.all_folders().len(), 4);

        assert_eq!(collection.colours.background, Some([1.0, 1.0, 1.0]));
        assert_eq!(collection.colours.card_border, None);
        let split = collection.split.expect("a /Split");
        assert_eq!(split.direction, SplitDirection::Vertical);
        assert_eq!(
            split.position,
            Some(100.0),
            "Table 158 states 0 to 100, and 250 is a file outside it"
        );
    }

    /// A folder tree that points back into itself ends rather than looping.
    #[test]
    fn a_folder_tree_that_re_enters_itself_terminates() {
        let doc = document(&[
            "<< /Type /Catalog /Collection 2 0 R >>",
            "<< /Type /Collection /Folders 3 0 R >>",
            "<< /Type /Folder /ID 0 /Name (root) /Child 4 0 R >>",
            "<< /Type /Folder /ID 1 /Name (a) /Child 3 0 R /Next 4 0 R >>",
        ]);
        let collection = Collection::read(&doc).expect("a collection");
        assert_eq!(collection.all_folders().len(), 2, "root and a, once each");
    }
}
