//! Part 2's annotations: what each type is, where the structure tree may hold it, and what it
//! states of itself (ISO 14289-2 sections 8.9.1, 8.9.2 and 8.9.4; ADR 4753).
//!
//! Part 2 has no counterpart of part 1 section 7.18.1's first sentence, which exempts hidden
//! annotations, those outside the crop box and popups; every annotation of a part 2 file is read.
//! Each sentence read is one of these, stated without a "should":
//!
//! - section 8.9.1, "Annotation types deprecated in ISO 32000-2 shall not be present": Table 171
//!   deprecates `Sound`, `Movie` and `TrapNet`, as sections 8.9.2.4.11 and 8.9.2.4.15 repeat;
//! - section 8.9.2.1, "Files in conformity with this document shall not use marked content
//!   references to substructure annotation appearance streams": a marked-content reference whose
//!   Table 357 `/Stm` is an appearance stream of the annotation;
//! - section 8.9.2.2, "Annotations that are artifacts shall either not be present in the structure
//!   tree or shall be enclosed within Artifact structure elements", and an annotation whose
//!   `Invisible` flag is set, or whose `NoView` flag is set and `ToggleNoView` flag is not, "shall
//!   be" one; section 8.9.2.4.13's widget "of zero height and width" and section 8.9.2.4.14's
//!   printer's mark are artifacts too;
//! - section 8.9.2.3, "markup annotations shall be enclosed within Annot structure elements", for
//!   Table 171's markup types and section 8.9.2.4.18's projection, and section 8.9.2.4.16's
//!   watermark "\[w]hen used as real content": one in the tree and not an artifact is real content;
//! - section 8.9.2.4.9, "Popup annotations shall not be present in the structure tree";
//! - section 8.9.2.4.8's ink annotation, "A Contents entry describing the author’s intent shall be
//!   provided", section 8.9.2.4.12's "Screen annotations shall include a Contents entry", and
//!   section 8.9.2.4.19 asks 3D and `RichMedia` annotations for alternate descriptions in their
//!   `/Contents`. Where the sentence asks for a description an empty string is none, and where it asks for the entry the entry is what is asked (ADR 4733's reading);
//! - section 8.9.4.2, "Where an annotation has a Contents entry providing an alternative description
//!   and the directly enclosing structure element has an Alt entry, the values of Alt and Contents
//!   shall be identical". A free text annotation's `/Contents` is the text it displays (§12.5.6.6,
//!   and section 8.9.2.3's NOTE 2), not an alternative description, so it is not read here.
//!
//! **An annotation filed under an element is "in the structure tree", and "enclosed within" an
//! `Artifact` element where that element or one of its ancestors is one after role mapping.** Not
//! read, each for its reason: section 8.9.2.3's "textually equivalent" `/RC` and `/Contents` (the
//! comparison of rich text with plain text is one the part does not define), section
//! 8.9.2.4.2's contiguous link content and section 8.9.2.4.17's "single logical redaction" (each a
//! judgement of the content's meaning), and section 8.9.2.4.7's stamp, whose `/Contents` is asked
//! only where the `/Name` "is insufficient" — a judgement too, and an absent `/Name` is Table 184's
//! `Draft`, which names an intent.

use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::structure::{Child, StandardType, Tree};

use super::{Found, Unmet, stated};

/// Table 167's `Invisible` flag, bit 1.
const INVISIBLE: i64 = 1;
/// Table 167's `NoView` flag, bit 6.
const NO_VIEW: i64 = 1 << 5;
/// Table 167's `ToggleNoView` flag, bit 9.
const TOGGLE_NO_VIEW: i64 = 1 << 8;

/// More ancestors than this above one element is a file built to make the walk the cost
/// (`CLAUDE.md` principle 3); a chain that long is read as reaching no `Artifact`.
const MAX_ANCESTORS: usize = 256;

/// Table 171's markup annotation types that ISO 32000-2 does not deprecate, with section
/// 8.9.2.4.18's `Projection`, which Table 171 marks as markup too.
const MARKUP: &[&str] = &[
    "Text",
    "FreeText",
    "Line",
    "Square",
    "Circle",
    "Polygon",
    "PolyLine",
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Caret",
    "Stamp",
    "Ink",
    "FileAttachment",
    "Redact",
    "Projection",
];

/// Whether `subtype` is one of [`MARKUP`]'s types, which part 2 section 8.9.2.3 lists.
pub(crate) fn is_markup(subtype: &str) -> bool {
    MARKUP.contains(&subtype)
}

/// One part 2 annotation as [`section_8_9`] reads it.
pub(super) struct Placed<'a> {
    /// The annotation dictionary.
    pub(super) annot: &'a Dictionary,
    /// Its `/Subtype`.
    pub(super) subtype: &'a str,
    /// The element its `/StructParent` files it under, where one does.
    pub(super) element: Option<&'a Dictionary>,
    /// The page, counted from 1.
    pub(super) page: usize,
}

/// Each `/Stm` a marked-content reference of the structure tree names: the streams other than a
/// page's own whose marked content the tree holds (Table 357).
pub(super) fn referenced_streams(document: &Document, tree: Option<&Tree>) -> BTreeSet<ObjectId> {
    let Some(tree) = tree else {
        return BTreeSet::new();
    };
    tree.walk(document)
        .items
        .into_iter()
        .filter_map(|(_, child)| match child {
            Child::MarkedContent { stream, .. } => stream,
            _ => None,
        })
        .collect()
}

/// Part 2 sections 8.9.1, 8.9.2 and 8.9.4.2 of one annotation (ADR 4753).
pub(super) fn section_8_9(
    document: &Document,
    tree: Option<&Tree>,
    referenced: &BTreeSet<ObjectId>,
    placed: &Placed<'_>,
    found: &mut Found,
) {
    let mut breach = |breached: bool, section: &'static str, breach: &'static str| {
        found.once(
            breached,
            Unmet::AnnotationRule {
                page: placed.page,
                subtype: placed.subtype.to_owned(),
                section,
                breach,
            },
        );
    };
    let subtype = placed.subtype;
    breach(
        matches!(subtype, "Sound" | "Movie" | "TrapNet"),
        "8.9.1",
        "is of a type ISO 32000-2 deprecates",
    );
    breach(
        appearance_streams(document, placed.annot)
            .iter()
            .any(|stream| referenced.contains(stream)),
        "8.9.2.1",
        "has an appearance stream that marked-content references substructure",
    );
    let in_tree = placed.element.is_some();
    let artifact = match (placed.element, tree) {
        (Some(element), Some(tree)) => in_artifact(document, tree, element),
        _ => false,
    };
    // not a repair: Table 166 makes `/F` optional with a default value of 0, every flag clear.
    let flags = document
        .get_key(placed.annot, "F")
        .as_integer()
        .unwrap_or(0);
    let hidden_for_good =
        flags & INVISIBLE != 0 || (flags & NO_VIEW != 0 && flags & TOGGLE_NO_VIEW == 0);
    let unplaced = in_tree && !artifact;
    breach(
        unplaced && hidden_for_good,
        "8.9.2.2",
        "whose flags make it an artifact is in the structure tree outside an Artifact element",
    );
    breach(
        unplaced && subtype == "PrinterMark",
        "8.9.2.4.14",
        "is in the structure tree outside an Artifact element",
    );
    breach(
        unplaced && subtype == "Widget" && zero_sized(document, placed.annot),
        "8.9.2.4.13",
        "of zero height and width is in the structure tree outside an Artifact element",
    );
    breach(
        in_tree && subtype == "Popup",
        "8.9.2.4.9",
        "is in the structure tree",
    );
    let annot_element = || {
        placed.element.zip(tree).is_some_and(|(element, tree)| {
            tree.standard_role(document, element) == Some(StandardType::Annotation)
        })
    };
    if unplaced && (MARKUP.contains(&subtype) || subtype == "Watermark") && !annot_element() {
        let section = if subtype == "Watermark" {
            "8.9.2.4.16"
        } else {
            "8.9.2.3"
        };
        breach(
            true,
            section,
            "is real content filed under an element that is not Annot",
        );
    }
    descriptions(document, placed, &mut breach);
}

/// Sections 8.9.2.4.8, 8.9.2.4.12, 8.9.2.4.19 and 8.9.4.2: what an annotation's `/Contents` states,
/// each breach given to `breach` with its section.
fn descriptions(
    document: &Document,
    placed: &Placed<'_>,
    breach: &mut impl FnMut(bool, &'static str, &'static str),
) {
    let subtype = placed.subtype;
    let contents = document.get_key(placed.annot, "Contents");
    if let Some((section, breached)) =
        contents_unmet(subtype, placed.annot.get("Contents").map(|_| &contents))
    {
        breach(true, section, breached);
    }
    let alt = placed
        .element
        .map(|element| document.get_key(element, "Alt"));
    let differs = match (
        contents.as_string(),
        alt.as_ref().and_then(Object::as_string),
    ) {
        // Both are text strings, so what the two state is their characters: §7.9.2.2 lets one text
        // be written in any of three encodings (ADR 10038).
        (Some(contents), Some(alt)) => {
            contents != alt && pdf_syntax::text_string(contents) != pdf_syntax::text_string(alt)
        }
        _ => false,
    };
    breach(
        subtype != "FreeText" && differs,
        "8.9.4.2",
        "states a /Contents that its element's /Alt does not repeat",
    );
    breach(
        is_markup(subtype) && rich_text_differs(document, placed.annot),
        "8.9.2.3",
        "states an /RC whose text is not its /Contents",
    );
}

/// Whether a markup annotation's `/RC` and `/Contents` both stand and state different text (part
/// 2 section 8.9.2.3, "When both RC and Contents entries are present, they shall be textually
/// equivalent"; ADR 4824).
///
/// `/RC` is Table 172's "text string or text stream" holding rich text, which Table 172 reads as
/// XFA 3.3 describes it, so its text is its characters as that specification's chapter 27 lays them
/// out, which [`crate::rich_text::well_formed_characters`] reads; the two are equivalent where
/// [`crate::rich_text::same_characters`] finds the same words in the same order, because the rich
/// string's paragraphs and compressed spaces are what the plain text states as line ends and runs
/// of spaces. A rich text string that is not well formed, or past the popup's
/// [`crate::popup::MAX_RICH_TEXT`], has no text this reading can name, and is not compared: what it
/// says is undecided rather than different.
///
/// One reading for the check and for the viewer's save, which asks it of what it adds
/// ([`crate::pdfua::Unshown::RichTextNotContents`]).
pub(crate) fn rich_text_differs(document: &Document, annot: &Dictionary) -> bool {
    let Some(contents) = document
        .get_key(annot, "Contents")
        .as_string()
        .map(<[u8]>::to_vec)
    else {
        return false;
    };
    let bytes = match document.get_key(annot, "RC") {
        Object::String(bytes) => bytes.to_vec(),
        Object::Stream(stream) => match document.decoded_stream_data(&stream) {
            Some(bytes) => bytes.to_vec(),
            None => return false,
        },
        _ => return false,
    };
    if bytes.len() > crate::popup::MAX_RICH_TEXT {
        return false;
    }
    let Some(rich) = crate::rich_text::well_formed_characters(&pdf_syntax::text_string(&bytes))
    else {
        return false;
    };
    !crate::rich_text::same_characters(&rich, &pdf_syntax::text_string(&contents))
}

/// The section of 8.9.2.4.8, 8.9.2.4.12 and 8.9.2.4.19 that an annotation of `subtype` whose
/// `/Contents` is `contents` (resolved, `None` where the key is absent) breaks, and how.
///
/// One reading for the check and for every writer that adds an annotation to a part 2 file
/// ([`crate::pdfua::Unshown::AnnotationUndescribed`], ADR 4346): where the sentence asks for a
/// description an empty string is none, and where it asks for the entry the entry is what is asked
/// (ADR 4733).
pub(crate) fn contents_unmet(
    subtype: &str,
    contents: Option<&Object>,
) -> Option<(&'static str, &'static str)> {
    let described = contents.is_some_and(stated);
    match subtype {
        "Ink" if !described => Some(("8.9.2.4.8", "states no /Contents describing it")),
        "Screen" if contents.is_none() => Some(("8.9.2.4.12", "states no /Contents")),
        "3D" | "RichMedia" if !described => {
            Some(("8.9.2.4.19", "states no /Contents describing it"))
        }
        _ => None,
    }
}

/// Whether a writer adding an annotation of `subtype` to a file claiming part 2 (`part_2`), or
/// part 1, files it outside the structure tree, which is where the part puts it.
///
/// - A popup, in either part: part 2 section 8.9.2.4.9, "Popup annotations shall not be present in
///   the structure tree", and part 1 section 7.18.1 exempts a popup from every rule of 7.18.
/// - A printer's mark, in either part: part 1 section 7.18.8 makes it an incidental artifact, and
///   part 2 section 8.9.2.4.14 says it "shall be an artifact".
/// - In part 2, an annotation whose flags make it an artifact (section 8.9.2.2) and a widget of
///   zero height and width (section 8.9.2.4.13).
///
/// Section 8.9.2.2 lets an artifact "not be present in the structure tree", which is the
/// construction that adds nothing (ADR 4765).
pub(crate) fn kept_out_of_tree(
    document: &Document,
    annot: &Dictionary,
    subtype: &str,
    part_2: bool,
) -> bool {
    // not a repair: Table 166 makes `/F` optional with a default value of 0, every flag clear.
    let flags = document.get_key(annot, "F").as_integer().unwrap_or(0);
    let hidden_for_good =
        flags & INVISIBLE != 0 || (flags & NO_VIEW != 0 && flags & TOGGLE_NO_VIEW == 0);
    matches!(subtype, "Popup" | "PrinterMark")
        || (part_2 && (hidden_for_good || (subtype == "Widget" && zero_sized(document, annot))))
}

/// Whether the claimed part refuses an annotation of `subtype` outright, whatever a writer does
/// with it: part 1 section 7.18.2 does not permit `TrapNet`, and part 2 section 8.9.1 does not
/// permit the types ISO 32000-2 deprecates.
pub(crate) fn refused_type(subtype: &str, part_2: bool) -> bool {
    subtype == "TrapNet" || (part_2 && matches!(subtype, "Sound" | "Movie"))
}

/// Whether `element`, or an element above it, is an `Artifact` after role mapping.
fn in_artifact(document: &Document, tree: &Tree, element: &Dictionary) -> bool {
    let mut current = element.clone();
    for _ in 0..MAX_ANCESTORS {
        if tree.standard_role(document, &current) == Some(StandardType::Artifact) {
            return true;
        }
        let parent = document.get_key(&current, "P");
        let Some(parent) = parent.as_dict() else {
            return false;
        };
        // The structure tree root has no `/S`, so the walk ends there.
        if parent.get("S").is_none() {
            return false;
        }
        current = parent.clone();
    }
    false
}

/// Whether the annotation's `/Rect` has zero height and zero width (section 8.9.2.4.13).
fn zero_sized(document: &Document, annot: &Dictionary) -> bool {
    crate::annotation::rectangle(document, annot, "Rect").is_some_and(|[x0, y0, x1, y1]| {
        (x1 - x0).abs() <= f32::EPSILON && (y1 - y0).abs() <= f32::EPSILON
    })
}

/// The appearance streams §12.5.5's `/AP` names: each of `/N`, `/R` and `/D`, a stream or a
/// dictionary of streams by appearance state.
fn appearance_streams(document: &Document, annot: &Dictionary) -> Vec<ObjectId> {
    let appearance = document.get_key(annot, "AP");
    let Some(appearance) = appearance.as_dict() else {
        return Vec::new();
    };
    let mut streams = Vec::new();
    for key in ["N", "R", "D"] {
        match appearance.get(key) {
            Some(Object::Reference(id)) => match document.resolve(&Object::Reference(*id)) {
                Object::Dictionary(states) => {
                    streams.extend(states.iter().filter_map(|(_, state)| state.as_reference()));
                }
                _ => streams.push(*id),
            },
            Some(Object::Dictionary(states)) => {
                streams.extend(states.iter().filter_map(|(_, state)| state.as_reference()));
            }
            _ => {}
        }
    }
    streams
}
