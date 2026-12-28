//! ISO 32000-2 §14.7's logical structure and §14.9's accessibility entries, as a tree a host can
//! hand to a platform accessibility API.
//!
//! # Why this is a `Query` and not an `Event`
//!
//! A screen reader asks for the tree when it attaches, and again when the page changes. It is a
//! question with an answer the viewer already holds, which is exactly what the second channel is
//! for — the same argument [`crate::Query::Selection`] makes.
//!
//! # What this is, and who reads it
//!
//! `pdf-model` reads §14.7's structure tree and §14.9's `/Alt`, `/E`, `/Lang` and
//! `/ActualText`, and this file is where either reaches a host. What crosses is toolkit-free by
//! construction — a role name, a string to
//! speak, a language tag and the quadrilaterals the element covers, in the same device pixels
//! [`crate::Query::Selection`] answers in — so a host builds `AccessKit`'s nodes, AT-SPI's, or
//! `NSAccessibility`'s from it without this crate naming any of them.
//!
//! **`viewer-accessibility` is that host.** Two things this answer owes it are stated below: the
//! role is mapped through §14.7.3's `/RoleMap`, and an element's name is its own text rather than
//! its subtree's. ADR 0214.
//!
//! # The order the nodes are in
//!
//! §14.8.2.5's *logical* order, which is the structure tree's own order and not the content
//! stream's. That is the whole reason a tagged document is worth reading: a page whose producer
//! wrote its columns out of order gives its text in that order to a selection and in the right
//! order here.
//!
//! # What is on this page, and what is merely in the file
//!
//! A structure tree spans the whole document; this answers for one page. An element is kept when
//! it, or something below it, names a content item on the page being asked about — Table 355's
//! `/Pg` and Table 358's, through §14.7.5.2's marked-content sequences and §14.7.5.3's object
//! references. Everything else belongs to another page and is not answered with (ADRs 0134 and
//! 0214): otherwise a thousand-page document hands a screen reader every element in the file,
//! with text and quadrilaterals on none but one page's.
//!
//! # How the page's elements are *found*, which is not the same question
//!
//! Keeping the right elements is one thing; reaching them is another, and this walked the whole
//! document's tree to do it. [`MAX_NODES`] then stopped the walk after the first few pages' worth
//! of elements, so every page past those answered with **nothing** — ISO 32000-2's page 400 and
//! two thirds of its 1023 pages, and nothing said so. A screen reader heard silence and could not
//! tell it from an untagged page.
//!
//! §14.7.5.4 states the route that does not have this shape: the structural parent tree, keyed by
//! the page's own `/StructParents`, names the elements this page's content items belong to
//! directly. [`pdf_model::structure::Tree::elements_on_page`] asks it and
//! [`pdf_model::structure::Tree::ancestry`] follows Table 355's `/P` up from each answer, so the
//! walk below descends from the root **only into the subtree the page occupies** — the ancestors
//! it must pass through and nothing beside them. What was a walk of the document is a walk of the
//! page. ADR 0325.
//!
//! # What an object reference is worth, which is two answers rather than none
//!
//! §14.7.5.3's `/OBJR` makes an element's content "an entire PDF object", and for a long time this
//! walk took one fact from it: that the element is on this page. Everything else about such an
//! element was empty — no shapes, because it marked no text, and a generic group on the far side
//! whatever the object was.
//!
//! Two clauses answer for the annotation half of that sentence, and both do it in the space Table
//! 379's rectangle is already mapped from. §12.5.2 states where the annotation is; §12.7 states
//! what control a widget annotation belongs to. So an element whose content *is* an annotation
//! gets [`AccessibilityNode::bounds`], and one whose content is a widget gets
//! [`AccessibilityNode::control`] — which is what turns §14.8.4.7.2's `Form` from a group into a
//! check box. ADR 0338.

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use pdf_model::accessibility::Described;
use pdf_model::content::{MarkedSpan, ObjectItem, Presence};
use pdf_model::structure::{
    Artifact, BlockProgression, Category, CellPlacement, Child, HeaderScope, InlineStatements,
    ListEntry, Nonstandard, StandardType, TableStack, TextAlign, TextDecoration, TextPosition,
    Tree, WritingMode, list_predecessors, table_cell_rectangles,
};
use pdf_syntax::{Dictionary, Document, ObjectId};

use crate::page_index::PageIndex;
use crate::viewer::page_fields::PageFields;

/// How deep a structure tree is walked before the walk is abandoned.
///
/// A tree deeper than this is hostile rather than merely complex — §14.7.2 puts no bound on
/// nesting and a file can state a cycle through `/K` that no `/Type` distinguishes from a deep
/// tree. The same reasoning and the same order of magnitude as `pdf-model`'s own bounds.
pub(crate) const MAX_DEPTH: usize = 64;

/// How many nodes one page's tree may hold.
///
/// A bound on the *answer* rather than on the document: a host asks this question when a screen
/// reader attaches, and a page that produced a million nodes would stall it.
pub(crate) const MAX_NODES: usize = 8192;

/// How many options one page's choice fields publish between them.
///
/// ISO 32000-2 sets no bound on a field's `/Opt`, and every widget of one field shows the same
/// options, so what a page would publish is their product: 4096 widgets of one list of 32 768
/// options is a hundred million, from a file of a megabyte. Two whole lists of that length fit
/// (ADR 9762).
pub(crate) const MAX_OPTIONS: usize = 1 << 16;

/// How many bytes of its fields' values one page publishes between them.
///
/// ISO 32000-2 bounds neither a value's length nor the widgets of one field, and every widget's
/// node states the whole value and the place of each of its characters: 4096 widgets of a value of
/// a megabyte are four gigabytes of text, from a file of two. A page of printed text is a few
/// thousand bytes, so this is some hundreds of pages of it (ADR 9934).
pub(crate) const MAX_FIELD_TEXT: usize = 1 << 20;

/// How many bytes of what its elements and annotations state one page publishes between them: the
/// substituted phrases, titles, summaries, short names, languages and descriptions.
///
/// ISO 32000-2 bounds none of these strings, and many elements may state one of them through one
/// reference, so what a page would publish is their product: 8192 elements of an `/Alt` of a
/// megabyte are eight gigabytes, from a file of two. This is a kilobyte for each of
/// [`MAX_NODES`] (ADR 10487).
pub(crate) const MAX_STATED_TEXT: usize = MAX_NODES << 10;

/// How long a structure type's name one element publishes may be: with [`MAX_NODES`] elements,
/// [`MAX_STATED_TEXT`] once more.
const MAX_ROLE: usize = 1 << 10;

/// What is left of [`MAX_STATED_TEXT`] on one page, and whether anything did not fit.
#[derive(Debug)]
pub(crate) struct StatedText {
    left: Cell<usize>,
    cut: Cell<bool>,
}

impl StatedText {
    pub(crate) fn new() -> Self {
        Self {
            left: Cell::new(MAX_STATED_TEXT),
            cut: Cell::new(false),
        }
    }

    /// `text`, or as much of its beginning as there is room for: words are worth having in part.
    pub(crate) fn words(&self, mut text: String) -> Option<String> {
        let room = self.left.get();
        if text.len() > room {
            self.cut.set(true);
            text.truncate(text.floor_char_boundary(room));
            // What was cut from a megabyte is not to be kept in a megabyte.
            text.shrink_to_fit();
            self.left.set(0);
            return (!text.is_empty()).then_some(text);
        }
        self.left.set(room.saturating_sub(text.len()));
        Some(text)
    }

    /// `name`, or nothing where there is no room for the whole of it: a part of a language tag is
    /// another one.
    pub(crate) fn name(&self, name: String) -> Option<String> {
        if let Some(left) = self.left.get().checked_sub(name.len()) {
            self.left.set(left);
            Some(name)
        } else {
            self.cut.set(true);
            None
        }
    }

    /// `target`, or nothing where there is no room for the whole of it: a part of an address is
    /// another address.
    pub(crate) fn target(&self, target: LinkTarget) -> Option<LinkTarget> {
        let maybe = |file: Option<String>| match file {
            Some(file) => self.name(file).map(Some),
            None => Some(None),
        };
        Some(match target {
            LinkTarget::Uri(uri) => LinkTarget::Uri(self.name(uri)?),
            LinkTarget::File(file) => LinkTarget::File(self.name(file)?),
            LinkTarget::Submission(url) => LinkTarget::Submission(self.name(url)?),
            LinkTarget::Import(file) => LinkTarget::Import(self.name(file)?),
            LinkTarget::Embedded(file) => LinkTarget::Embedded(maybe(file)?),
            LinkTarget::Article(file) => LinkTarget::Article(maybe(file)?),
            // Those there is room for, and then that there are more.
            LinkTarget::InTurn(acts) => {
                let count = acts.len();
                let mut told: Vec<LinkTarget> = (acts.into_iter())
                    .map_while(|act| self.target(act))
                    .collect();
                if told.is_empty() {
                    return None;
                }
                if told.len() < count {
                    told.push(LinkTarget::More);
                }
                LinkTarget::InTurn(told)
            }
            stated @ (LinkTarget::Page(_)
            | LinkTarget::Script
            | LinkTarget::Here
            | LinkTarget::More) => stated,
        })
    }

    /// `role`, or an empty one where it is longer than [`MAX_ROLE`]: counted apart from the rest,
    /// so that an element after a long description is still called what it is.
    pub(crate) fn role(&self, role: String) -> String {
        if role.len() > MAX_ROLE {
            self.cut.set(true);
            return String::new();
        }
        role
    }

    /// Notes that something was left out before it was asked for here.
    pub(crate) fn was_cut(&self) {
        self.cut.set(true);
    }

    /// Whether anything was left out.
    pub(crate) fn cut(&self) -> bool {
        self.cut.get()
    }
}

/// How many elements off the page are looked at to place the cells of tables the page continues.
///
/// Each is read and none is kept, so this bounds time rather than the answer. Reading one is about
/// sixteen thousand instructions, most of them the parsing of its dictionary, and a page turn waits
/// for all of them: at this bound a turn costs no more than it did when 8192 of them were kept as
/// nodes (ADR 9761).
pub(crate) const MAX_COUNTED: usize = 1 << 16;

/// Where a `TH` or `TD` sits in its table, which is what §14.8.5.4.5 adjusts its rectangle by.
///
/// # A host cannot work any of the three out
///
/// `doc/ui-boundary.md`'s test for a field, and this one passes it three times over. The column is
/// not the cell's position among its row's children — Table 384's `/RowSpan` lets a cell from an
/// earlier row occupy one — so it is a fact about the whole grid, which
/// [`pdf_model::structure::TableStack`] fills as the tree is walked on this side. The spans
/// themselves live in §14.7.6's attribute objects and class map, which only this side reads. And
/// the writing mode that says which pair of edges a *height* is measured between is inherited down
/// the structure tree, which only this side walks.
///
/// `None` for every element that is not a table cell, and for a cell a document wrote outside any
/// `TR` — which has no place in a grid, and for which nothing is invented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableCell {
    /// Which of the page's tables this cell is in, counting them in the order the walk entered
    /// them.
    ///
    /// §14.8.4.8.3 puts no bar on a `Table` inside a `TD`, so a row and a column mean nothing
    /// without it: two cells of one page may both be at row 0, column 0.
    pub table: usize,
    /// The row, the column and Table 384's two spans.
    pub place: CellPlacement,
    /// §14.8.3.3's block progression for this cell, from Table 378's inheritable `/WritingMode`.
    ///
    /// Which axis a row is equalised along: Table 379 measures a height "in the
    /// block-progression direction", so a `TbRl` table's rows run down the page and stack across
    /// it.
    pub progression: BlockProgression,
}

/// ISO 32000-2 Table 227's two field flags that an assistive technology announces with the control.
///
/// Bit 1, `ReadOnly`: "If set, an interactive PDF processor shall not allow a user to change the
/// value of the field". Bit 2, `Required`: "If set, the field shall have a value at the time it
/// is exported by a submit-form action". The first is what makes a control a person cannot type
/// into say so *before* the refusal rather than after it, and the second is what a form's user
/// interface marks; AT-SPI carries both as the `read-only` and `required` states (ADR 7407).
///
/// Both are read as this view holds them, so a value a document's script set
/// (`pdf_model::form::FormField`) is the one published — and `read_only` is the flag that still
/// binds, which is `false` where the reader's level for
/// `pdf_model::restriction::Operation::ChangeReadOnly` lifted it: a field the reader may fill is
/// not announced as one they may not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FieldFlags {
    /// Table 227 bit 1, where it still binds this reader.
    pub read_only: bool,
    /// Table 227 bit 2.
    pub required: bool,
}

/// One element of §14.7's structure tree, as an accessibility API would take it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four facts a host reads one at a time: a substitution, a title, a list continued \
              from elsewhere and a refused draw inside. The first two could be one enum of where \
              the name came from, at the cost of changing a field every host and the confined \
              wire already read, for a lint rather than for a reader"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct AccessibilityNode {
    /// Which node encloses this one, as an index into the answer, or `None` for a root.
    ///
    /// An index rather than a nesting of children, because that is the shape both `AccessKit` and
    /// AT-SPI want and because a flat list has no recursion for a host to bound.
    pub parent: Option<usize>,
    /// §14.7.4's `/S`, **after §14.7.3's and §14.8.6.2's role mapping**.
    ///
    /// ISO 32000-2 §14.7.3:
    ///
    /// > A structure type shall always be mapped to its corresponding name in the role map, if
    /// > there is one, even if the original name is one of the standard types.
    ///
    /// so a document's own `Chap` crosses as the `Sect` its own `/RoleMap` says it is.
    /// [`pdf_model::structure::Tree::role`] is where that is done, transitively and bounded.
    ///
    /// **This used to be the raw `/S`**, on the argument that "a host that knows the platform's
    /// own vocabulary is better placed to map `H1` or `TD` onto it than this crate is" — which is
    /// true and is about a *different* mapping. §14.7.3's role map is the file's own statement
    /// about its own names and is a `shall`; §14.8.4's standard set onto a platform's roles is the
    /// host's. Two mappings wearing one coat, and only the second was ever the host's (ADR 0214).
    ///
    /// The name crosses beside [`Self::standard`] rather than in its place: §14.8.4.1 requires a
    /// tagged document's types to be standard or mapped to standard ones, so a name that is
    /// neither is a fact about the document a host may want to say.
    pub role: String,
    /// What [`Self::role`] means in the namespace §14.8.6.2's walk ended in: §14.8.4's standard
    /// type, or which of [`Nonstandard`]'s reasons there is none.
    ///
    /// **Carried rather than left to the host to read from the name**, because the name alone
    /// cannot answer it: a foreign namespace's `Table` is a homonym and not §14.8.4's table, and
    /// only [`pdf_model::structure::Tree::mapped_role`], which holds the namespace, can tell the
    /// two apart. A host speaks what this says and never reads the name again (ADR 2028).
    pub standard: Result<StandardType, Nonstandard>,
    /// What a text-to-speech engine would say for **this element and no other**.
    ///
    /// §14.9.3's `/Alt` where the element states one — "human-readable text that could, for
    /// example, be vocalised by a text-to-speech engine" — else §14.9.5's `/E`, else the text the
    /// element's *own* marked-content sequences produced. The precedence is
    /// [`pdf_model::accessibility::Described`]'s, stated once there and followed here.
    ///
    /// **The element's own text, not its subtree's**, which is the shape every platform
    /// accessibility tree takes: text belongs to the node that carries it, and a container whose
    /// name repeated its children's would be read twice. Where the element states a substitution
    /// there is nothing to repeat, and [`Self::substituted`] says which of the two this is.
    ///
    /// **An element with no text of its own is named by its title rather than left empty**: Table
    /// 355's `/T`, which the table defines for every structure element — "a text string
    /// representing it in human-readable form" — and which a grouping element such as a `Sect`
    /// states as the title a person navigating by section would be told (ADR 1405). **A `Form`
    /// element with neither** is named by the field its widget annotation belongs to — Table 226's
    /// `/TU`, else §12.7.4.2's fully qualified name, which is
    /// [`pdf_model::view::FieldName::shown`]'s order and §14.9.3's `shall` (ADR 1394). **An
    /// element with none of those** that references an annotation is named by the annotation's
    /// `/Contents`, which §14.9.3 makes "the source for an alternate description" of an annotation
    /// that displays text.
    pub name: String,
    /// Whether [`Self::name`] is the element's Table 355 `/T` — the producer's title for it —
    /// rather than its own text, a substitution or its field's name.
    ///
    /// Crosses because the platform's vocabulary cares: a `Sect` with a title is a section a person
    /// can be taken to by name, which is a different role from one that merely encloses content
    /// (ADR 1405), and a host cannot tell a title from a line of the section's own text by reading
    /// the string.
    pub titled: bool,
    /// Whether [`Self::name`] **replaces** what is below this element, or merely names it.
    ///
    /// ISO 32000-2 §14.9.3 makes `/Alt` "a complete (or whole) word or phrase substitution for the
    /// current element", and §14.9.5 says the same of `/E` for what it expands — so an element
    /// stating one has said what to speak *instead of* its content, and a host handing this to a
    /// platform API stops there rather than descending. `false` is the ordinary case: the name is
    /// this element's own text and its children carry theirs.
    pub substituted: bool,
    /// §14.9.2's language, where the element or an enclosing one states one.
    pub language: Option<String>,
    /// The languages inside [`Self::name`] where they are not all [`Self::language`]: each a byte
    /// offset into the name and the BCP 47 tag that governs from there to the next, the first at
    /// offset 0. Empty — the ordinary case — where the whole name is in [`Self::language`].
    ///
    /// ISO 32000-2 §14.9.2.3 lets a marked-content sequence inside the element state a language of
    /// its own, and the innermost statement wins:
    ///
    /// > A language identifier attached to a marked-content sequence with the Span tag specifies
    /// > the language for all text in the sequence except for nested marked-content that is
    /// > contained in the structure hierarchy (in which case the structure element's language
    /// > applies) and except where overridden by language specifications for other nested
    /// > marked-content.
    ///
    /// so a `P` in English holding `/Span <</Lang (fr-FR)>> BDC (bonjour) Tj EMC` is spoken in two
    /// languages, and a name carrying only the element's would have a voice pronounce the French as
    /// English. The empty tag is §14.9.2.2's "empty text string, to indicate that the language is
    /// unknown": a run that follows a stated one where no enclosing language is known. The shape is
    /// the one outline titles carry their §7.9.2.2.2 escapes in (ADR 8950).
    pub name_languages: Vec<(usize, String)>,
    /// Where the element is, in device pixels of the viewport, as quadrilaterals.
    ///
    /// The same shapes and the same space [`crate::Query::Selection`] answers in, so a host that
    /// draws a selection can draw a focus ring with no second mapping. Empty for an element whose
    /// content drew no text — a figure, a table cell holding an image — which is a statement
    /// about this program's text layer rather than about the element.
    pub quads: Vec<[f32; 8]>,
    /// Which of a table's axes this element describes, for a `TH` and nothing else.
    ///
    /// §14.8.4.8.3 makes a table header cell one "describing one or more rows, columns or rows and
    /// columns of the table", and Table 384's `/Scope` is which. It crosses because a host cannot
    /// work it out: where the document states no `/Scope`, §14.8.5.7's answer is an assumption
    /// about the cell's place in its table's *grid*, and the grid is a fact about the structure
    /// tree — spans and all — that this side has and the other side does not.
    ///
    /// `None` for every element that is not a `TH`, and for a `TH` this reader could place in no
    /// grid, which is one a document put outside a `TR`. The second of those is not the same as a
    /// column header and is deliberately not reported as one: a host says it does not know.
    pub header_scope: Option<HeaderScope>,
    /// Where the element sits in its table's grid, for a `TH` or `TD` and nothing else.
    ///
    /// [`places`] is what reads it: §14.8.5.4.5 makes a cell's height its row's and its width its
    /// column's, so a cell's rectangle is not a fact about that cell alone. A host is given the
    /// grid rather than the finished rectangle for the reason [`Self::bounds`] and [`Self::drawn`]
    /// are carried apart — this is what the *document* says about the cell, and where the cell
    /// ends up is a composition of it with everything else.
    pub cell: Option<TableCell>,
    /// Table 384's `/Summary`, for an element whose mapped type is `Table` and nothing else.
    ///
    /// §14.8.5.7 makes it "\[a] summary of the table's purpose and structure", with the entry's
    /// own NOTE naming the consumer: "\[f]or use in non-visual rendering such as speech or
    /// braille." It crosses as its own field rather than riding [`Self::name`], because that
    /// field is deliberately the element's own text — what the table's content items marked —
    /// and this is a statement *about* the table that no descent would ever say.
    ///
    /// `None` for an element that states none — every element of doc/pdf.js, while the `SafeDocs`
    /// crawl carries a real witness population, counted and *named* by
    /// `pdf-model --example cell_header_census` — and for one whose mapped type is not `Table`:
    /// "\[t]his entry shall only be used within Table structure elements", and a summary on a
    /// paragraph is a statement §14.8.5.7 does not define.
    pub summary: Option<String>,
    /// Table 384's `/Short`, for an element whose mapped type is `TH` and nothing else.
    ///
    /// §14.8.5.7: "\[c]ontains a short form of the content of a TH structure element's content",
    /// stated for the moment the entry's EXAMPLE describes — when "for each table cell the
    /// applicable header cells are read to the user", the full contents become cumbersome to
    /// repeat. So it is the *repetition* this abbreviates: a host saying a cell's headers says
    /// this where it is stated, and the header cell itself keeps its own name.
    ///
    /// A separate field from [`Self::name`] for the same reason [`Self::summary`] is: the name
    /// is what the element's own sequences marked, and this is the author's substitute for a
    /// specific reading of it.
    ///
    /// `None` for an element stating none and for one that is not a `TH` — "\[t]his entry shall
    /// only have an effect for structure elements of type of TH".
    pub short: Option<String>,
    /// Where the **document says** the element is, in the same device pixels [`Self::quads`] are
    /// in.
    ///
    /// A different kind of statement from [`Self::quads`]: those are the shapes *this program*
    /// found by drawing the element's text, and this is what the producer wrote down. The two are
    /// carried side by side rather than merged, because an element whose content is a picture or a
    /// form control has the second and not the first, and a host that wants somewhere to point a
    /// magnifier can take whichever it has.
    ///
    /// # Two clauses answer, in this order
    ///
    /// **Table 379's `/BBox` first**, which §14.8.5.4.3 makes "the rectangle that completely
    /// encloses its visible content" — the element's own statement about itself.
    ///
    /// **Then §12.5.2's annotation rectangle**, for an element whose own content item is
    /// §14.7.5.3's object reference to an annotation this page lists. Table 166 makes `/Rect`
    /// required and "defining the location of the annotation on the page in default user space
    /// units", so where the element's content *is* an annotation the document has said where the
    /// element is without using a layout attribute at all — the union of the rectangles where the
    /// element names more than one, which Table 368's `Annot` permits. The `/BBox` wins because it
    /// is a statement about the *element* and this one is a statement about its content.
    ///
    /// `pdf-model --example element_bounds_census`, over 1245 documents: 2079 elements produced no
    /// text, 404 of them state a `/BBox`, and **333 of the remainder are placed by an annotation
    /// rectangle** — among them every one of the 272 `Form` elements, which mark no text by nature.
    ///
    /// `[x0, y0, x1, y1]` with y increasing downwards, because the mapping from those clauses'
    /// default user space runs through the same flip [`Self::quads`] take: §7.7.3.3's `/Rotate`
    /// and the crop box's origin first, then the viewport's magnification and centring.
    ///
    /// `None` for an element neither clause answers for, which is most of them, and that is not a
    /// failure.
    pub bounds: Option<[f32; 4]>,
    /// §14.8.5.4.5's **allocation rectangle** for this element, in the same device pixels
    /// [`Self::bounds`] is in.
    ///
    /// # The second of the two rectangles the standard gives every element
    ///
    /// ISO 32000-2 §14.8.3.3: "\[t]wo enclosing rectangles shall be associated with each BLSE and
    /// ILSE (including direct content items that are treated implicitly as ILSEs)". The first is
    /// the content rectangle, which is [`Self::bounds`] where the producer stated one and
    /// [`Self::drawn`] where this program measured it; this is the second, and the clause says
    /// what it is for:
    ///
    /// > The allocation rectangle includes any additional borders or spacing surrounding the
    /// > element, affecting how it shall be positioned with respect to adjacent elements and the
    /// > enclosing content rectangle or reference area.
    ///
    /// §14.8.5.4.5 derives it from Table 379's `/SpaceBefore` and `/SpaceAfter`, and §14.8.3.3 is
    /// what decides which two edges those move: a `TbRl` document's before edge is on the right,
    /// so the same two numbers widen a Japanese page's paragraph where they heighten a Western
    /// one's.
    ///
    /// # Why a host is given it rather than left to add the spacing itself
    ///
    /// It could not. The attributes live in §14.7.6's attribute objects and class map, which only
    /// this side reads, and the writing mode that turns them into edges is inherited down the
    /// structure tree, which only this side walks. What a host does with it is [`places`]'s first
    /// use: a container's own extent includes "the sum of the heights of all BLSEs it contains,
    /// plus any additional spacing adjustments between these elements", and the spacing in that
    /// sentence is exactly this.
    ///
    /// `None` for every element whose producer stated no Table 379 `/BBox`, because §14.8.5.4.5
    /// derives this *from the content rectangle* and the one stated in the same space as the
    /// spacing is that one. An element that states a rectangle and no spacing has an allocation
    /// rectangle equal to its content rectangle, which is the clause's answer rather than a
    /// missing one.
    pub allocation: Option<[f32; 4]>,
    /// Table 385's artifact attributes, for an element whose type is §14.8.4.8.7's `Artifact`.
    ///
    /// # What it says that the role does not
    ///
    /// The role already says the element is an artifact, and
    /// `viewer_accessibility::role`'s mapping already withholds its text on the strength of it.
    /// This says **which kind**, which is the distinction §14.8.2.2.1 draws the whole vocabulary
    /// for: "\[a] text-to-speech engine, for instance, may decide not to speak running heads or
    /// page numbers when the page is turned", and a running head, a footnote rule and a cut mark
    /// are three different things to decide about. A person moving through a page's structure
    /// meets these nodes with no name — an artifact has none by design — and the kind is the only
    /// thing there is to tell them what they have reached.
    ///
    /// # Why it is the same type the content stream's artifacts arrive in
    ///
    /// §14.8.2.2.2 gives an artifact two forms, a marked-content sequence and this element, and
    /// [`pdf_model::structure::Artifact`] is what both read into. A consumer deciding what to do
    /// with a running head should not have to ask which form its producer chose.
    /// [`pdf_model::structure::Artifact::attached`] is four falses here, because Table 385 has no
    /// such entry — the property list form's alone.
    ///
    /// `None` for every element that is not an `Artifact`. `Some` with every entry empty for one
    /// that states no attributes, which §14.8.2.2.2 calls a generic artifact and is not the same
    /// statement as `None`.
    pub artifact: Option<Artifact>,
    /// §14.8.5.6's `PrintField` attributes, Table 383, for a `Form` element that states them:
    /// what a non-interactive form field *was* — its role, whether it was checked, and its
    /// alternate name.
    ///
    /// Carried as the attributes rather than as a [`Self::control`], because the clause is about
    /// fields that "were then converted into non-interactive PDF files, or … designed to be
    /// printed out and filled in manually": there is no widget to act on, and a host offering
    /// one would invent an action the document does not have. A host maps them to its
    /// platform's read-only form roles (ADR 2978). `None` for every other element.
    pub print_field: Option<pdf_model::structure::PrintField>,
    /// Where the element's content **turned out to be**, in the same device pixels
    /// [`Self::quads`] are in: `[x0, y0, x1, y1]`.
    ///
    /// The third of the three statements about an element's place, and the one that answers where
    /// the other two do not — an element that marks no text, so [`Self::quads`] is empty, and
    /// whose producer wrote no Table 379 `/BBox` and named no annotation, so [`Self::bounds`] is
    /// `None`. A `Figure` holding an image, a `Div` around a rule, a `TD` holding a logo.
    ///
    /// # It is the standard's own construction, and it is derived rather than stated
    ///
    /// ISO 32000-2 §14.8.3.3 gives every block- and inline-level structure element two rectangles
    /// and says where the first comes from:
    ///
    /// > The content rectangle shall be derived from the shape of the enclosed content and defines
    /// > the bounds used for the layout of any included child elements.
    ///
    /// §14.8.5.4.5 states that derivation for the two cases that are marks rather than layout — a
    /// table cell's rectangle is "determined from the bounding box of all graphics objects in the
    /// cell's content", and an inline element holding "an illustration or table" the same — so a
    /// union of what the element's marked-content sequences drew is what the clause asks for and
    /// not a convention this program invented.
    ///
    /// It is nevertheless a **derived** answer and is carried apart from [`Self::bounds`] for
    /// exactly that reason: Table 379's rectangle is what a *producer* wrote down, this is what
    /// this program found on the page, and a host that wants to know which it has can tell. That
    /// is the same division [`Self::quads`] and [`Self::bounds`] already make, one kind of mark
    /// further along.
    ///
    /// # What it is not
    ///
    /// It is a **bound**: a curve counts by its control points and a stroke by its mitre's reach,
    /// so the rectangle is never smaller than the ink. And it is not the *allocation* rectangle
    /// §14.8.5.4.5 derives beside it, which adds `SpaceBefore` and `SpaceAfter` — those describe
    /// how the element was placed among its neighbours rather than where its content is.
    ///
    /// `None` for an element whose content items marked nothing at all, and for every element of
    /// an untagged page, where there are no elements: a page that says nothing about its own
    /// structure keeps saying so, and no rectangle is invented for it.
    pub drawn: Option<[f32; 4]>,
    /// Whether this program **refused** any of the content this element encloses.
    ///
    /// # What it is for
    ///
    /// The three place fields above answer *where* an element is, and each of them can be empty.
    /// This says whether one of the reasons they are empty is that the drawing did not happen:
    /// §14.8.3.3 derives [`Self::drawn`] "from the shape of the enclosed content", so an element
    /// whose image, shading or font this program declined arrives with no content rectangle, and
    /// looks exactly like an element whose producer opened a sequence around nothing.
    ///
    /// **A host cannot work this out**, which is `doc/ui-boundary.md`'s test for a field. It has
    /// [`crate::Query::Reports`], which says what a *page* could not draw, and it has this tree,
    /// which says what each element is; nothing on the far side joins the two, because the join
    /// runs through §14.7.5.2's marked-content identifiers and those do not cross. What a host can
    /// do with it is the thing a person needs — say that an element it cannot point at is one
    /// whose picture is missing, rather than presenting an unplaceable element with no
    /// explanation.
    ///
    /// # What it does not claim
    ///
    /// That the refusal is *why* this element has no place. It says a refusal happened inside the
    /// element's content, and an element that also drew text carries both a rectangle and this
    /// flag. The two together are the statement worth making, and they are two fields rather than
    /// one for the reason [`Self::bounds`] and [`Self::drawn`] are: a consumer that merged them
    /// could no longer tell which it had.
    ///
    /// `false` for every element of an untagged page, where there are no elements, and for the
    /// great majority of tagged ones. ADR 0573.
    pub enclosed_a_refusal: bool,
    /// Which of §12.7.5's controls the widget annotation behind this element is, where it names
    /// one.
    ///
    /// §14.8.4.7.2's `Form` is the structure type this exists for. Table 368 makes it one that
    /// "\[e]ncloses a PDF widget annotation and associated content, if any" — Errata Collection 3's
    /// Issue #437, which strikes the *association* wording (ADR 0425) — and requires one per
    /// widget: "\[i]n a tagged PDF, Form
    /// shall be used for each PDF widget annotation that belongs to the real content of the
    /// document". So a `Form` is a *control*, and a host that announced it as a group would tell a
    /// person there is a box on the page without saying it is a check box, what it is called, or
    /// whether it is ticked.
    ///
    /// The route is §14.7.5.3's object reference, which is the only thing that names the widget,
    /// and the answer is `pdf_model::form`'s — the same [`pdf_model::form::Control`] a host
    /// already builds a native control from in [`crate::FormField`], with the same view state
    /// behind it, so a check box a person has just ticked answers `on`.
    ///
    /// Carried for **any** element whose own object reference names a widget of a field on this
    /// page, rather than only for a `Form`: which type *should* name one is §14.8.4.7.2's
    /// question and a host's to apply, and a file that puts the reference on some other element
    /// has stated a fact this crate has no reason to withhold.
    ///
    /// `None` for every element that names no widget, which is all but 272 of the corpus's 166 115
    /// (`pdf-model --example element_bounds_census`) — and for a widget the field tree does not
    /// reach, which §12.7.4.2 makes "simply a Widget annotation" belonging to no field.
    pub control: Option<pdf_model::form::Control>,
    /// Table 227's `ReadOnly` and `Required` for the field behind [`Self::control`], as this view
    /// holds them: what a person may not change, and what a submission will ask of them.
    ///
    /// Default — neither — for every element that names no widget of a field.
    pub field_flags: FieldFlags,
    /// What the field behind [`Self::control`] says now, for a text field and a combo box: §12.7.4.3's
    /// variable text as the widget lays it out.
    ///
    /// **What the field displays**, Table 199's `/F` applied — `$12.50` where the field holds
    /// `12.5` — because that is the text the page draws and [`Self::value_lines`] places; while a
    /// person is typing into it, what they typed (ADR 1617). Otherwise the same
    /// [`pdf_model::view::ShownValue`] [`crate::FormField::value`] carries, read with the same
    /// view state, and Table 231 bit 14's password field answers with its echo and says so in
    /// [`pdf_model::view::ShownValue::obscured`] rather than with its characters.
    ///
    /// **Only the one fact a host could not otherwise have.** §12.7.5.2's toggling buttons state
    /// their value as an appearance state, which [`Self::control`] already carries as `on`, and a
    /// list box's value is its selected options, which [`pdf_model::form::ChoiceControl`] carries
    /// as `selected`. What a text field holds is a string neither of those says, and a host that
    /// publishes a text field with no contents has told a screen reader the field is empty (ADR
    /// 1489).
    ///
    /// `None` for every element that names no such field, and for a button, a list box, a
    /// signature and a field stating no type, whose values are not text.
    pub value: Option<pdf_model::view::ShownValue>,
    /// Where each character of [`Self::value`] is drawn, one line of the field at a time.
    ///
    /// §12.7.4.3 constructs the field's appearance from `/DA` and `/V`, and the layout that writes
    /// it places every glyph — so the positions are this program's own facts rather than a reading
    /// of a stream somebody else wrote, and a platform's text interface can be told where one
    /// character of a field is exactly as it is told where one character of a paragraph is
    /// (ADR 1501). The boxes are in the device pixels [`Self::quads`] are in.
    ///
    /// **Each line is in the order it is displayed**, left to right, which is the order a page's
    /// own readback holds a right-to-left run in when its producer stored it so (ADR 1465): a
    /// field whose value reads right to left has lines whose text is its characters reversed by
    /// UAX #9's rule L2, and [`Self::value`] keeps the logical order. A line break draws nothing
    /// and is in no line.
    ///
    /// Empty where [`Self::value`] is `None`, where the value is empty, and where the layout could
    /// not be carried out — the case that makes the page report the field.
    pub value_lines: Vec<TextLine>,
    /// §12.5's annotation this element's **own** §14.7.5.3 object reference names, where the page
    /// lists one.
    ///
    /// # What it is for, and why a host cannot work it out
    ///
    /// [`Self::bounds`] says where such an element is and [`Self::control`] says what control it
    /// is; neither says *that the element is an annotation*, and after Errata Collection 3's Issue
    /// #437 that is what Table 368's three annotation types state outright — `Annot` "\[e]ncloses
    /// one or more PDF annotations and associated content, if any", `Form` "\[e]ncloses a PDF widget
    /// annotation and associated content, if any", and §14.8.4.7.2 gives a `Link` element "\[o]ne
    /// object reference (see 14.7.5.3, "PDF objects as content items") to one link annotation
    /// associated with the content".
    ///
    /// §12.5.1 is what makes the distinction worth a field: "\[w]hen the user activates the
    /// annotation by clicking it, it exhibits its associated object". An assistive technology
    /// asking to *act* on an element is asking about that sentence, and a host with only a
    /// rectangle cannot tell an element that would answer a click from a paragraph that would not.
    ///
    /// **The union is deliberately not taken.** [`Self::bounds`] unions the rectangles where an
    /// element names several, because a magnifier wants one place; an *action* needs one object, so
    /// this is the widget [`Self::control`] is, and else the first annotation of this page the
    /// element's own references name — for `Annot`, one of a set Table 368 requires to "be of the
    /// same annotation type". An element that names several widgets has a `Form` child for each
    /// after the first, so every one of them has an action (ADR 9759).
    ///
    /// `None` for every element whose own content items name no annotation of this page, which is
    /// all but a few hundred of the corpus's — and for an `XObject` object reference, which is the
    /// clause's other case and is not an annotation at all.
    pub annotation: Option<ObjectId>,
    /// Where [`Self::annotation`] itself is, in the device pixels [`Self::bounds`] is in: §12.5.2's
    /// `/Rect` as the page shows it, narrowed to the first of a link's §12.5.6.5 `/QuadPoints`
    /// where the file states them and they stand inside the rectangle.
    ///
    /// **What an assistive technology's click aims at**, apart from the element's place. The place
    /// is the union a magnifier wants and is taken from the element's own marks first, so the
    /// middle of a wrapped link's place lies between its lines, and a `Form` whose caption is
    /// marked content is placed on the caption rather than on the widget beside it. §12.5.1's
    /// click is on the annotation (ADR 8567).
    ///
    /// `None` wherever [`Self::annotation`] is, and where the page as shown places that annotation
    /// nowhere.
    pub annotation_place: Option<[f32; 4]>,
    /// What activating [`Self::annotation`] does, where it is §12.5.6.5's link: every act of it, in the
    /// order it is performed in (ADR 10718).
    ///
    /// **Said before it is followed**: a link's words are the producer's and may name another place
    /// than the action does, and the question a host asks before it opens an address comes after
    /// the click. The document's own string, control characters included, which a host escapes as it
    /// does every word it shows (ADR 10606).
    ///
    /// `None` for an annotation that is no link, for a link that does nothing here, and where the page's
    /// room for stated text is used up, which [`crate::StructureCut`] says.
    pub link_target: Option<LinkTarget>,
    /// The header cells that describe this one, as indices into the answer.
    ///
    /// §14.8.4.8.3 gives a table cell its headers twice over — Table 384's `/Headers`, an array of
    /// the `/ID`s the producer wrote, and an algorithm for every cell that states none — and both
    /// are read. The order is the clause's: the row's headers, then the column's, each from most
    /// specific to most general.
    ///
    /// **Indices rather than names**, because a header is a *node* and the host already has its
    /// text, its role and its bounds; a copied string would be a second statement of the same
    /// thing that could disagree with the first.
    ///
    /// **An index may be higher than this node's own.** §14.8.4.8.3's search walks *out* from a cell
    /// towards its table's first, so what it finds is earlier in the tree; but Table 384 asks no
    /// order of the cells a `/Headers` array names, and one that stands later is here too (ADR
    /// 9759).
    ///
    /// Empty for every element that is not a table cell, and for a cell no header describes —
    /// 4452 of the corpus's 21 883 cells, against 17 431 that end with at least one and 17 152 of
    /// those answered by the search rather than by an array, measured by
    /// `pdf-model --example cell_header_census`.
    ///
    /// **A header on another page is not here**, and that is a real loss rather than a decision:
    /// this answer is one page's, so a table whose header row is on the page before has its data
    /// cells' headers pruned away with it. Nothing in §14.8 makes a table stay on one page.
    pub headers: Vec<usize>,
    /// Whether the document says this `L` element **carries on** an earlier list.
    ///
    /// Table 382's `/ContinuedList`, or a `/ContinuedFrom` naming the list it continues — the two
    /// entries §14.8.5.5 addresses to a reader rather than to a layout process, and which
    /// [`pdf_model::structure::Tree::list_continuation`] reads.
    ///
    /// # Why it crosses, and why it is not [`Self::continued_from`]'s presence
    ///
    /// A host cannot work this out. The attributes live in §14.7.6's attribute objects and class
    /// map, which only this side reads, and nothing on the page says a list carries on: the
    /// numbering restarting at 1 is exactly what a producer states this to contradict. A listener
    /// told a fresh list where the file said *continuation* has been given the document's own
    /// statement backwards.
    ///
    /// It is a flag of its own because the predecessor is often not in this answer — the two lists
    /// may be pages apart — and WTPDF's NOTE on the pair says the flag is worth having anyway:
    /// "\[t]here is value to the ContinuedList attribute even when the previous list is not present,
    /// since it would help to explain the partial nature of the content, for example, partial
    /// numbering."
    ///
    /// `false` for every element that is not an `L`, and for a list that says nothing — which is
    /// every list of every document this project holds, measured by
    /// `pdf-model --example list_continuation_census`.
    #[expect(
        clippy::doc_markdown,
        reason = "a verbatim quotation: WTPDF spells the attribute without backticks, and \
                  adding them inside the quotation marks would make the conformance gate's \
                  quotation check fail"
    )]
    pub continues_a_list: bool,
    /// Which earlier list this one continues, as an index into the answer.
    ///
    /// Table 382's `/ContinuedFrom` where the element names one — "\[t]he ID … of the list for
    /// which this list is a continuation" — and otherwise the list §14.8.5.5's own fallback names:
    /// "\[i]f the ContinuedFrom attribute is not present, the continuation is from the preceding
    /// list at the same level in the structure hierarchy."
    ///
    /// **An index rather than an identifier**, for the reason [`Self::headers`] gives: the host
    /// already has that node, and a copied string would be a second statement that could disagree
    /// with the first. **Always lower than this node's own**, for the reason
    /// [`pdf_model::structure::list_predecessors`] gives — a continuation carries on from
    /// something earlier — which is what lets a host walk to it without a search.
    ///
    /// `None` where the predecessor is not in this answer, which is the ordinary case for a list
    /// split across a page boundary, and where the document named one this reader could not find.
    /// [`Self::continues_a_list`] is still `true` for both, and that is the distinction the two
    /// fields exist to keep.
    #[expect(
        clippy::doc_markdown,
        reason = "a verbatim quotation: Table 382 spells its own entry without backticks, \
                  and adding them inside the quotation marks would make the conformance \
                  gate's quotation check fail"
    )]
    pub continued_from: Option<usize>,
    /// The element's own text again, one line at a time, with each character's place.
    ///
    /// [`Self::name`] is what the element is *called* and this is what it *says*, and the two are
    /// different questions with different answers. A name is one string for a whole paragraph, so
    /// an assistive technology reads the paragraph or does not; moving through it by character, by
    /// word or by line, and reporting where the caret is, needs to know where each character
    /// begins and which characters share a line. That is what a platform text interface asks for —
    /// AT-SPI's `org.a11y.atspi.Text`, `NSAccessibility`'s marked ranges, UIA's `TextPattern` —
    /// and none of them can be built from a string.
    ///
    /// # Why this is the readback and not the speech
    ///
    /// Both carry §14.9.4's `/ActualText`, which replaces the content it encloses: the lines hold
    /// it as one [`Character`] for the whole section, whose box covers every glyph it stands for
    /// (ADR 2086), so a caret reads the replacement once and not once per code the section
    /// showed. What the lines leave out is a substitution that stands for a whole element —
    /// §14.9.3's `/Alt` and §14.9.5's `/E` — because it has no glyphs of its own:
    /// `GetCharacterExtents` asks where the *glyph* is, and a run built out of such a phrase would
    /// report positions for characters nobody drew. [`Self::name`] speaks the phrase; the two
    /// answers are carried side by side for the same reason [`Self::quads`] and [`Self::bounds`]
    /// are.
    ///
    /// Empty for an element that states `/Alt` or `/E` of its own — the phrase substitutes for the
    /// whole element, which is why [`Self::substituted`] also stops a host descending — and for
    /// one whose own content items drew no text, which is most of them.
    ///
    /// The lines are the element's **own** content items, as [`Self::name`] is, in the order its
    /// `/K` names them, which is §14.8.2.5's, and the characters of one item in the order the page
    /// drew them (ADR 9764).
    pub lines: Vec<TextLine>,
    /// Where this element's child elements stand among [`Self::lines`]: for each child, in the
    /// order the children stand in the answer, how many of the lines come before it.
    ///
    /// §14.8.2.5's logical order is the depth-first traversal of the structure tree, and a `/K`
    /// that names a content item, then a child element, then another content item puts the child
    /// *between* the two — so a host reading the element's lines and its children has to know
    /// where each child goes, and the lines alone cannot say. A child with no entry here follows
    /// every line, which is also where an element whose `/K` names its content items first puts
    /// it.
    pub interleaving: Vec<usize>,
    /// Table 380's `/TextDecorationType` as it reaches this element's own text: a line under it,
    /// over it or through it.
    ///
    /// Resolved by the cell's own reach — "inheritable only for directly nested ILSEs", and "shall
    /// not apply to nested BLSEs or to content items other than text" — so a host sets it on
    /// [`Self::lines`] and nowhere else: a platform that inherits text attributes down its own
    /// tree would otherwise carry a paragraph's underline into the block nested inside it (ADR
    /// 2384).
    pub decoration: TextDecoration,
    /// Table 380's `/TextDecorationColor` for [`Self::decoration`], where the element or an
    /// ancestor states one.
    ///
    /// `None` is the entry's default, "the current fill colour in effect at the start of its
    /// associated content", which the readback does not carry; a host that must name a colour
    /// says which it named (ADR 2384).
    pub decoration_colour: Option<[f32; 3]>,
    /// Whether this element's own text sits raised or lowered off its line, as Table 380 states
    /// it: `/TextPosition` where the element or an ancestor names one, and otherwise the sign of
    /// `/BaselineShift` summed up the chain of inline-level elements it is in.
    ///
    /// **The second is a reading this program chooses**, because the clause states a distance and
    /// not a meaning: "\[t]he shifted element may be a superscript, a subscript, or an inline
    /// graphic". A positive shift is "toward the before edge", which a platform's superscript is,
    /// and a negative one a subscript; the nearest statement wins, so an element's own shift
    /// outranks an inherited `/TextPosition` and its own `/TextPosition` outranks both (ADR 2384).
    pub position: TextPosition,
    /// Table 379's `/TextAlign` for the block this element's own text is laid in, as a side of
    /// the page: where the element or an ancestor states one.
    ///
    /// `None` where nothing on the way up states it, **although the cell's default is `Start`**:
    /// the default parameterises a layout process this program does not run, and a heading
    /// centred on the page whose producer stated no alignment is not left-aligned text. What is
    /// carried is what the document says, as [`Self::decoration_colour`] carries no default
    /// colour. `None` too for `Start` and `End` under a vertical writing mode, whose start edge is
    /// the top or the bottom of the page, which no platform's alignment names (ADR 3191).
    pub alignment: Option<LineAlignment>,
    /// Table 378's `/BackgroundColor` behind this element's own text: the element's own
    /// statement, or else its nearest ancestor's.
    ///
    /// The entry is "not inheritable", and an element stating none "shall be treated as if its
    /// background were transparent". **Taking the nearest statement above is a reading this
    /// program chooses, of that sentence and not of inheritance**: a transparent element shows
    /// what is drawn behind it, and §14.8.3's block layout lays a child inside its parent's
    /// content rectangle, so a paragraph in a coloured `TD` — the Tagged PDF guide's own example
    /// of the entry — is read on that cell's colour. `None` where nothing on the way up states
    /// one: the page shows through, and the page's colour is no attribute's (ADR 3278).
    pub background: Option<[f32; 3]>,
}

/// Which side of the page a block's lines are aligned to: Table 379's `/TextAlign` with its
/// start and end edges turned into page edges by Table 378's `/WritingMode`.
///
/// The turning is §14.8.3.3's: "Block layout proceeds from before to after, inline from start to
/// end", and the writing mode's first half names the inline progression — so `Start` is the left
/// edge under `LrTb` and the right edge under `RlTb`. The four values are the ones every platform
/// text interface offers, which is why this enum and not [`TextAlign`] is what a host is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineAlignment {
    /// The page's left edge.
    Left,
    /// The page's right edge.
    Right,
    /// Centred between the start and end edges.
    Center,
    /// Aligned with both edges.
    Justify,
}

impl LineAlignment {
    /// `stated` under `mode`, or `None` where the mode's inline progression is vertical and the
    /// statement names an edge.
    #[must_use]
    pub fn of(stated: TextAlign, mode: WritingMode) -> Option<Self> {
        let start_is_left = match mode {
            WritingMode::LrTb | WritingMode::LrBt => Some(true),
            WritingMode::RlTb | WritingMode::RlBt => Some(false),
            WritingMode::TbRl | WritingMode::TbLr | WritingMode::BtRl | WritingMode::BtLr => None,
        };
        match stated {
            TextAlign::Center => Some(Self::Center),
            TextAlign::Justify => Some(Self::Justify),
            TextAlign::Start => {
                start_is_left.map(|left| if left { Self::Left } else { Self::Right })
            }
            TextAlign::End => start_is_left.map(|left| if left { Self::Right } else { Self::Left }),
        }
    }
}

/// What activating a link does, in the terms the document states it (ISO 32000-2 §12.5.6.5).
///
/// Table 201's action types by what a person has to know before the click: where it goes, what it sends
/// and what it opens or runs. The strings are the document's own (ADR 10718).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// §12.6.4.8's URI, resolved against the document's `/Base` where it states one.
    Uri(String),
    /// A page of this document, zero-based: §12.6.4.2's go-to action, §12.6.4.5's to a document part,
    /// §12.6.4.12's to the page before or after, or Table 176's `/Dest`.
    Page(usize),
    /// Another file: §12.6.4.3's remote go-to action or §12.6.4.6's launch action, by the file
    /// specification it states.
    File(String),
    /// §12.7.6.2's submit-form action, which sends "the names and values of selected interactive form
    /// fields" to this address.
    Submission(String),
    /// §12.7.6.4's import-data action, which takes the values of fields from this file.
    Import(String),
    /// §12.6.4.4's embedded go-to action: a file embedded with this one, or with the file it names.
    Embedded(Option<String>),
    /// §12.6.4.7's thread action: an article of this document, or of the file it names.
    Article(Option<String>),
    /// §12.6.4.17's ECMAScript action, or the script of §12.6.4.14's rendition action. Whether it is run
    /// is the reader's to set.
    Script,
    /// An action that stays in this document and leads nowhere in it: a layer or an annotation shown or
    /// hidden, a form reset, a sound or a film played.
    Here,
    /// More acts than are told here, or one whose words the page has no room for.
    More,
    /// Several of the others, in the order §12.6.2 has a chain of actions performed in.
    InTurn(Vec<Self>),
}

impl LinkTarget {
    /// The most acts of one link that are told; [`Self::More`] stands for the rest. A choice: a chain is
    /// for a person to hear, and one longer than this has told what kind of link it is.
    pub const MOST_TOLD: usize = 8;

    /// The acts of a link in their order, one that only repeats what stands before it once.
    #[must_use]
    pub fn in_turn(acts: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut told: Vec<Self> = Vec::new();
        for act in acts {
            if told.last() == Some(&act) {
                continue;
            }
            if told.len() >= Self::MOST_TOLD {
                told.push(Self::More);
                break;
            }
            told.push(act);
        }
        match told.len() {
            0 | 1 => told.pop(),
            _ => Some(Self::InTurn(told)),
        }
    }

    /// The acts one by one: itself, or those of [`Self::InTurn`].
    #[must_use]
    pub fn acts(&self) -> &[Self] {
        match self {
            Self::InTurn(acts) => acts,
            one => std::slice::from_ref(one),
        }
    }
}

impl AccessibilityNode {
    /// A root node stating nothing, for a caller to fill in the fields it has an answer for.
    ///
    /// The one caller is an annotation no element names (ADRs 1369, 10055), which has a role, a
    /// name, a place and what it is, and none of the structure tree's other facts.
    pub(crate) fn blank() -> Self {
        Self {
            parent: None,
            role: String::new(),
            standard: Err(Nonstandard::Unstated),
            name: String::new(),
            titled: false,
            substituted: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            drawn: None,
            enclosed_a_refusal: false,
            control: None,
            field_flags: FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            lines: Vec::new(),
            interleaving: Vec::new(),
            decoration: TextDecoration::None,
            decoration_colour: None,
            position: TextPosition::Normal,
            alignment: None,
            background: None,
        }
    }
}

/// The text of a page no logical structure reaches, as [`crate::PageStructure::drawn`] carries it
/// (`doc/questions/A1193` and A1675, ADRs 3993 and 4464).
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnText {
    /// Which of the two orders the standard defines the lines are in.
    pub order: DrawnOrder,
    /// The lines, in that order, each a [`TextLine`] in the device pixels every
    /// [`AccessibilityNode::quads`] is in. §14.8.2.2's declared artifacts are left out, for the
    /// reason a tagged page's are: §14.8.2.2.1 sets them apart from the author's real content, and
    /// a marked artifact says so of itself whether or not the document is tagged. An artifact only
    /// by absence from the structure is not: on a page no structure reaches that is every glyph,
    /// and the sentence before the text names it as content the producer left out (ADR 4464).
    ///
    /// With no element around them, each line's [`TextLine::languages`] is told against the
    /// catalog's `/Lang`, which §14.9.2.3 makes "the default natural language for all text in the
    /// document" (ADR 8950).
    pub lines: Vec<TextLine>,
    /// The catalog's `/Lang`, which those languages were told against, or `None` where the catalog
    /// states none.
    ///
    /// §14.9.2.3 makes it "the default natural language for all text in the document", and a
    /// line whose [`TextLine::languages`] is empty is in it; with no element around the text, the
    /// page is the node that carries it, so a platform reads the page's text in its language
    /// rather than in a screen reader's default (ADR 9192).
    pub language: Option<String>,
}

/// Which order a page's [`DrawnText`] is in.
///
/// **Closed**, for `doc/ui-boundary.md`'s reason, and each variant is a clause rather than a
/// heuristic: nothing here sorts by position, so a producer that drew its columns out of order is
/// read out of order, and the sentence a consumer says beside the text says which order it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawnOrder {
    /// §14.8.2.5.1's page content order: "the sequencing of graphics objects within a page's
    /// content stream".
    PageContent,
    /// §12.4.3's article threads, which have beads on this page: the text inside each bead, bead
    /// by bead along each thread in the order the catalog's `/Threads` states the threads, and
    /// then whatever the beads do not cover in page content order.
    ArticleThreads,
}

/// One line of an element's text, and where each of its characters is.
///
/// A *line* here is what [`crate::Query::Selection`]'s merge already means by one: a run of
/// character codes sharing both baseline corners' y, each beginning no further along than the last
/// one ended. It is the page's own geometry rather than a paragraph's logical line, which is the
/// only definition available to a reader — a PDF states no line breaks, and §9.4.2's `TJ` and `T*`
/// leave the line to be recovered from where the glyphs landed.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    /// Exactly the readback of [`Self::characters`], concatenated.
    ///
    /// The invariant a text interface needs and the reason the two are one type: the sum of the
    /// characters' [`Character::bytes`] is this string's length, so an offset into the string and
    /// an index into the characters convert into each other without either side guessing.
    pub text: String,
    /// One entry per character code, in the order they are read — and one for a
    /// §14.9.4 `/ActualText` section, whose replacement stands for all of its codes (ADR 2086).
    pub characters: Vec<Character>,
    /// The languages of [`Self::text`] where they are not all its node's
    /// [`AccessibilityNode::language`], in [`AccessibilityNode::name_languages`]' shape: a byte
    /// offset into the text and the tag that governs from there, the first at offset 0, `""` for
    /// §14.9.2.2's unknown language. Empty where the whole line is in its node's language.
    ///
    /// Beside the characters rather than on each one because a change of language is rare and a
    /// line is usually one run; the offsets fall on character boundaries because each run starts
    /// where a character code's bytes start (ADR 8950).
    pub languages: Vec<(usize, String)>,
}

/// One character code's share of a line: how much of the text it produced, and where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Character {
    /// How many bytes of [`TextLine::text`] this code produced.
    ///
    /// Usually one character's worth and not always: a code mapped through `/ToUnicode` to a
    /// several-character string — a ligature read back as `ffi` — produced one glyph in one place,
    /// and splitting its box into thirds would invent positions the file does not state. So the
    /// unit a caret moves by is the *code*, which is the unit the page actually drew.
    pub bytes: usize,
    /// Where the glyph is, in device pixels of the viewport: `[x0, y0, x1, y1]`.
    ///
    /// The same space [`AccessibilityNode::quads`] and [`AccessibilityNode::bounds`] are in. A
    /// rectangle rather than the quadrilateral, because a platform asks a character's extent as
    /// one; the quadrilateral is still what `quads` carries.
    pub bounds: [f32; 4],
}

/// One marked-content sequence as a structure element names it, in both halves of its key.
///
/// ISO 32000-2 §14.7.5.2 makes a `/MCID` "an integer marked-content identifier that uniquely
/// identifies the marked-content sequence within its content stream" — within it and no further —
/// so an identifier on its own does not name a sequence. Table 357's `/Stm` is the other half, and
/// its absence is a statement rather than a silence: the sequence is then in the page's own
/// `/Contents`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sequence {
    /// §14.7.5.2's identifier, unique only within [`Self::stream`].
    pub(crate) mcid: i64,
    /// Table 357's `/Stm`, or `None` for the page's own content stream.
    pub(crate) stream: Option<ObjectId>,
}

impl Sequence {
    /// The interpreted spans this content item names, by §14.7.5.2's rule and its one recovery,
    /// with the forms §8.11 skipped counted among that recovery's candidates (ADR 7286).
    ///
    /// [`pdf_model::content::named_sequences`] answers a `/K` that states no `/Stm` for a sequence
    /// outside the page's own stream only where one stream carries the identifier. A skipped form
    /// whose `BDC`s carry it is a stream that does, though nothing of it was interpreted, so where
    /// the recovery found one interpreted stream and a skipped form carries the identifier too,
    /// there are two candidates and the answer is none, as it is for two interpreted ones.
    fn of<'a>(self, page: &'a PageIndex<'_>) -> &'a [&'a MarkedSpan] {
        let spans = page.content.named(self.mcid, self.stream);
        let recovered = self.stream.is_none()
            && spans
                .first()
                .is_some_and(|span| !span.stream.named_by(None));
        if recovered && page.skipped_forms_carrying(self.mcid) > 0 {
            return &[];
        }
        spans
    }

    /// Whether the one stream §14.7.5.2's recovery could mean is a form §8.11 skipped: the `/K`
    /// states no `/Stm`, no interpreted stream carries the identifier, and exactly one skipped
    /// form does (ADR 7286).
    fn only_in_a_skipped_form(self, page: &PageIndex<'_>) -> bool {
        self.stream.is_none()
            && !page.content.carries(self.mcid)
            && page.skipped_forms_carrying(self.mcid) == 1
    }
}

/// One of an element's content items on this page: §14.7.5.2's marked-content sequence, or
/// §14.7.5.3's whole object, named by an object reference.
///
/// An object item speaks and has a place only where it is a form or image `XObject` the page
/// drew by `Do`: its readback is page content in stream order, as a sequence's is. An annotation
/// an object reference names answers through [`Gathered::objects`] instead — §12.5.2's rectangle,
/// §12.7's control — and contributes no text here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentItem {
    /// A marked-content sequence, in both halves of its key.
    Sequence(Sequence),
    /// Table 358's `/Obj`.
    Object(ObjectId),
}

/// What one content item drew on the page: its text, beside the extent of its marks and whether
/// this program declined any of them.
struct Drawn {
    range: std::ops::Range<usize>,
    extent: Option<[f32; 4]>,
    refused: bool,
}

impl ContentItem {
    /// Whether this page stated that §8.11 hid the whole of this item (ADR 7189, ADR 7213).
    ///
    /// - A sequence the page interpreted is hidden where every recording of it is
    ///   [`Presence::HiddenByOptionalContent`]: it opened inside, or was, a section whose `/OC`
    ///   is off.
    /// - A sequence whose Table 357 `/Stm` names a form or an appearance stream §8.11 skipped
    ///   every time the page met it is hidden though never interpreted: Table 93 skips such a
    ///   form "as if there were no Do operator to invoke it", so nothing it holds was shown.
    ///   A form nested inside a skipped one is among them: the page reads the skipped form's bytes
    ///   for what its `Do`s name, and Table 93 hid all of it (ADR 7286).
    /// - A sequence whose `/K` states no `/Stm`, breaking §14.7.5.2's `shall`, is hidden where the
    ///   one stream that carries its identifier is a skipped form: the same one-stream condition
    ///   [`pdf_model::content::named_sequences`] recovers by, over the skipped forms as well.
    /// - An object reference (§14.7.5.3) is hidden where its annotation or `XObject` is one of
    ///   those skipped objects.
    ///
    /// An item the page did not meet is not hidden, because absence is not evidence: its content
    /// may be on another page.
    fn hidden_on(self, page: &PageIndex<'_>) -> bool {
        match self {
            Self::Sequence(sequence) => {
                if sequence
                    .stream
                    .is_some_and(|stream| page.withheld.contains(&stream))
                    || sequence.only_in_a_skipped_form(page)
                {
                    return true;
                }
                let spans = sequence.of(page);
                !spans.is_empty()
                    && spans
                        .iter()
                        .all(|span| span.presence == Presence::HiddenByOptionalContent)
            }
            Self::Object(object) => page.withheld.contains(&object),
        }
    }

    /// What the page's interpretation recorded for this item.
    ///
    /// An object's text is only the part no marked-content sequence covers, because §14.7.5.3's
    /// NOTE 1 sends a part of an object's stream to §14.7.5.2 — the same division
    /// [`pdf_model::structure::Tree::logical_range`] makes.
    fn drawn(self, page: &PageIndex<'_>) -> Vec<Drawn> {
        match self {
            Self::Sequence(sequence) => sequence
                .of(page)
                .iter()
                .map(|span| Drawn {
                    range: span.range.clone(),
                    extent: span.drawn,
                    refused: span.enclosed_a_refusal,
                })
                .collect(),
            Self::Object(object) => page
                .content
                .object(object)
                .iter()
                .filter_map(|span| match span.item {
                    ObjectItem::XObject {
                        drawn,
                        enclosed_a_refusal,
                    } => Some((span, drawn, enclosed_a_refusal)),
                    ObjectItem::Annotation => None,
                })
                .flat_map(|(span, extent, refused)| {
                    let mut parts: Vec<Drawn> = page
                        .content
                        .outside(span.range.clone())
                        .into_iter()
                        .map(|range| Drawn {
                            range,
                            extent: None,
                            refused: false,
                        })
                        .collect();
                    // The extent and the refusal are the object's whole, carried once.
                    parts.push(Drawn {
                        range: span.range.start..span.range.start,
                        extent,
                        refused,
                    });
                    parts
                })
                .collect(),
        }
    }
}

/// What one element contributes before its quads are mapped into the viewport.
pub(crate) struct Gathered {
    /// The element's `/S`, role mapped.
    pub(crate) role: String,
    /// What that name means in the namespace it ends in, as [`AccessibilityNode::standard`] states.
    pub(crate) standard: Result<StandardType, Nonstandard>,
    /// The content items below it — marked-content sequences and object references — including
    /// those of its descendants.
    ///
    /// Descendants' too, because the *place* an element occupies is everything it encloses: a
    /// focus ring round a table cell is drawn round what the cell contains. What it is *spoken*
    /// as is [`Self::own`], for the reason [`AccessibilityNode::name`] gives.
    pub(crate) items: Vec<ContentItem>,
    /// The element's own content items, without its descendants'.
    pub(crate) own: Vec<ContentItem>,
    /// Whether this element, or one below it, names a content item on the page being asked about.
    ///
    /// The one thing an `/OBJR` contributes: §14.7.5.3's object reference is an annotation or an
    /// `XObject` rather than text, so it produces no `/MCID` and no quadrilateral — but Table 358
    /// gives it a `/Pg`, and an element whose only content item is an annotation on this page is
    /// on this page. Without it, such an element would be pruned as belonging elsewhere.
    pub(crate) on_page: bool,
    /// The objects the element's **own** §14.7.5.3 object references name, on this page.
    ///
    /// Its own rather than its descendants', which is the same division [`Self::own`] makes and
    /// for a sharper reason: what these answer is where the element is and what control it is, and
    /// both are statements about the object that *is* this element's content item. An ancestor's
    /// extent is a different question, and the standard states no union for it.
    pub(crate) objects: Vec<ObjectId>,
    /// §14.9.3's `/Alt` or §14.9.5's `/E`, where the element itself states one.
    pub(crate) phrase: Option<String>,
    /// Table 355's `/T`, where the element states one — a name for an element with no text of its
    /// own to be named by: a `Form` whose content is a widget (ADR 1394), a `Sect` whose content is
    /// its children's (ADR 1405).
    pub(crate) title: Option<String>,
    /// §14.9.2's `/Lang`, where the element itself states one.
    pub(crate) language: Option<String>,
    /// Table 384's `/Scope` for a `TH`, stated or assumed.
    pub(crate) header_scope: Option<HeaderScope>,
    /// Where a `TH` or `TD` sits in its table's grid, as [`AccessibilityNode::cell`] states.
    pub(crate) cell: Option<TableCell>,
    /// Table 384's `/Summary` for a `Table`, where the element states one.
    pub(crate) summary: Option<String>,
    /// Table 384's `/Short` for a `TH`, where the element states one.
    pub(crate) short: Option<String>,
    /// Table 379's `/BBox`, in **default user space** — the space the clause states it in.
    ///
    /// Mapped to the viewport by [`finish`], for the reason [`AccessibilityNode::bounds`] gives:
    /// this side of the walk has no magnification and no origin, and the flip between the page's
    /// y axis and the raster's belongs to whoever holds them.
    pub(crate) bounds: Option<[f32; 4]>,
    /// §14.8.5.4.5's allocation rectangle, in **default user space**, mapped by [`finish`].
    ///
    /// [`pdf_model::structure::Tree::allocation`]'s answer, which is [`Self::bounds`] with the
    /// before and after edges moved by Table 379's two spacing attributes, in the direction
    /// §14.8.3.3's writing mode calls block progression.
    pub(crate) allocation: Option<[f32; 4]>,
    /// Table 385's artifact attributes for an `Artifact` element, where the element is one.
    pub(crate) artifact: Option<Artifact>,
    /// Table 383's attributes for a `Form` element, where it states them.
    pub(crate) print_field: Option<pdf_model::structure::PrintField>,
    /// §14.8.4.8.3's header cells, as indices into this list — **before** [`prune`] moves them.
    ///
    /// Filled after the walk rather than during it, because Table 384's `/Headers` names cells by
    /// an identifier and nothing in the standard makes the cell it names one the walk has already
    /// reached. `pdf_model::structure::TableStack::headers` is what answers, in the tokens this
    /// walk gave it, which are exactly these indices.
    pub(crate) headers: Vec<usize>,
    /// Table 382's `/ContinuedList` for an `L`, as [`AccessibilityNode::continues_a_list`] states.
    pub(crate) continues_a_list: bool,
    /// §14.8.5.5's predecessor, as an index into this list — **before** [`prune`] moves it.
    ///
    /// Filled after the walk for the same reason [`Self::headers`] is: `pdf-model` resolves it
    /// over the whole walk, in the positions this one gave it, which are exactly these indices.
    pub(crate) continued_from: Option<usize>,
    /// Table 380's reach at this element, as [`Inline::enter`] resolved it.
    pub(crate) inline: Inline,
    /// How many of its parent's [`Self::own`] sequences the parent's `/K` names before this
    /// element: where it stands among its parent's own content items in §14.8.2.5's order, which
    /// is what [`finish`] reads to place the parent's lines around it.
    pub(crate) after_own: usize,
    /// Each child's [`Self::after_own`], in the order the children stand in the answer: filled
    /// once the walk is over, because a child is gathered after its parent.
    pub(crate) children_after: Vec<usize>,
}

impl Gathered {
    /// The element a further widget of this one is, standing after `place` of its own items
    /// ([`one_widget_each`]).
    fn widget_below(&self, widget: ObjectId, place: usize) -> Self {
        Self {
            role: "Form".to_owned(),
            standard: Ok(StandardType::Form),
            items: vec![ContentItem::Object(widget)],
            own: vec![ContentItem::Object(widget)],
            on_page: true,
            objects: vec![widget],
            phrase: None,
            title: None,
            language: self.language.clone(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            inline: self.inline,
            after_own: place,
            children_after: Vec::new(),
        }
    }
}

/// Reads the page's part of §14.7's structure tree.
///
/// `page` is the page object, which is what Table 355's `/Pg` names; an element belonging to
/// another page is skipped rather than answered with, because a screen reader is being told what
/// is on the screen.
///
/// Returns an empty list for an untagged document, which is 885 of the corpus's 974 — and that is
/// an answer rather than a failure: a host asking this of an untagged page learns that the page
/// says nothing about its own structure, which is exactly what §14.7 leaves it to say.
pub(crate) fn nodes(
    document: &Document,
    page: ObjectId,
    default_language: Option<&str>,
) -> (
    Vec<(Option<usize>, Gathered)>,
    crate::StructureCut,
    StatedText,
) {
    let Some(tree) = Tree::of(document) else {
        return (
            Vec::new(),
            crate::StructureCut::default(),
            StatedText::new(),
        );
    };
    // §14.7.5.4's parent tree: which elements this page's content items name, and what is above
    // them. `None` where the page has not said — Table 359 requires `/StructParents` of "all
    // content streams containing marked-content sequences that are structural content items", so
    // a page lacking one has left the question unanswered and the whole tree is what is left.
    let found = document
        .get(page)
        .as_dict()
        .and_then(|dict| tree.page_elements(document, dict));
    let route_cut = found.as_ref().is_some_and(|found| found.truncated);
    let mut owners = found.map(|found| found.elements);
    let within = owners
        .as_ref()
        .map(|owners| tree.ancestry(document, owners));
    let mut gathering = gather(document, &tree, page, default_language, within.as_ref());
    // An element of a table this page continues that holds content of this page and that the
    // parent tree does not name for it: the page's route left it out, so the page is read again
    // with it among the page's own (ADR 9761). It is one of them from here on, so that one whose
    // `/P` does not lead back to where it was found is the disagreement below (ADR 9839).
    if let Some(owners) = &mut owners
        && !gathering.missed.is_empty()
    {
        owners.extend(gathering.missed.iter().copied());
        let within = tree.ancestry(document, owners);
        gathering = gather(document, &tree, page, default_language, Some(&within));
    }
    let route = crate::StructureCut {
        page_route: route_cut,
        ..crate::StructureCut::default()
    };
    // The two chains a document states are `/K` downwards and `/P` upwards, and nothing checks
    // that they agree. Where they do not, an element the parent tree named is not where its own
    // ancestry says it is, and the walk above stepped over it — so the walk that needs no
    // agreement is run instead. It is what this function did for every page until ADR 0325, and
    // it is the right answer to a file whose two statements about itself differ.
    //
    // Asked of the walk that was actually made: a walk the bound stopped reached less than the
    // page's subtree for a reason of its own, and answering it with the walk that has the same
    // bound would be the same shortfall twice.
    let agreed = owners
        .as_ref()
        .is_none_or(|owners| owners.iter().all(|id| gathering.reached.contains(id)));
    if !agreed && !gathering.cut.nodes {
        // The recovery is said as one, beside whatever bounds the whole-tree walk met in turn
        // (ADR 8974): a person told only the answer could not know it came from the other chain.
        let whole = gather(document, &tree, page, default_language, None);
        let recovered = crate::StructureCut {
            recovered: true,
            ..crate::StructureCut::default()
        };
        return (
            whole.nodes,
            whole.cut.with(route).with(recovered),
            whole.stated,
        );
    }
    (gathering.nodes, gathering.cut.with(route), gathering.stated)
}

/// One walk's result: what it gathered, which elements it reached, and which bounds cut it.
struct Gathering {
    /// The page's elements, pruned and parent-first.
    nodes: Vec<(Option<usize>, Gathered)>,
    /// Every element the walk entered, by identity, **before** the pruning.
    ///
    /// What [`nodes`] checks §14.7.5.4's answer against: an element the parent tree named and this
    /// set does not hold is one the walk did not reach.
    reached: BTreeSet<ObjectId>,
    /// Which bounds stopped the walk before the tree ran out, as [`crate::PageStructure::cut`]
    /// tells them.
    ///
    /// Not derivable from [`Self::nodes`], which is what makes it a field: pruning happens after
    /// the bounds, so a walk that gathered 8192 elements of another page's and kept none of them
    /// answers with an empty list that looks exactly like a page with no structure.
    cut: crate::StructureCut,
    /// The elements counted as off the page that hold a content item on it.
    missed: Vec<ObjectId>,
    /// What the elements left of the page's room for what it states.
    stated: StatedText,
}

/// Which of the tree's elements [`walk`] keeps, where it is.
#[derive(Clone, Copy)]
struct Reach<'a> {
    /// §14.7.5.4's answer to "which elements does this page occupy", or `None` where the page has
    /// not said and every element is kept.
    within: Option<&'a BTreeSet<ObjectId>>,
    /// Whether the walk is inside a table, whose elements off the page are counted rather than
    /// passed over: §14.8.5.7 assumes a header cell's axis from its place in the table's grid,
    /// and a table continued from the page before has that place only if the rows before it were
    /// counted.
    in_table: bool,
}

impl Reach<'_> {
    /// Whether an element of this identity is off the page, and the page says so.
    fn excludes(self, id: Option<ObjectId>) -> bool {
        self.within
            .is_some_and(|within| id.is_none_or(|id| !within.contains(&id)))
    }
}

/// What [`count`] has seen of the elements off the page.
struct Counting {
    /// How many more may be looked at, of [`MAX_COUNTED`].
    left: usize,
    /// How many more may be looked at below the cells off the page, of [`MAX_COUNTED`] again: kept
    /// apart, because what a cell holds moves no other and may not cost the table its numbers.
    sought: usize,
    /// The tables one was not counted in, by [`TableStack::innermost_table`], so that every place
    /// after it in that grid is unknown.
    spent: BTreeSet<usize>,
    /// Whether a cell of the page's own was met after that, and so states no place.
    unplaced: bool,
    /// The ones that hold content of the page after all.
    missed: Vec<ObjectId>,
}

/// One walk of the tree, pruned to `within` where the page's own subtree is known.
///
/// Answers a [`Gathering`], whose other two fields are what [`nodes`] checks the pruning against.
fn gather(
    document: &Document,
    tree: &Tree,
    page: ObjectId,
    default_language: Option<&str>,
    within: Option<&BTreeSet<ObjectId>>,
) -> Gathering {
    let mut out: Vec<(Option<usize>, Gathered)> = Vec::new();
    let mut reached: BTreeSet<ObjectId> = BTreeSet::new();
    // §14.8.4.8.3's tables, kept as the walk descends: a cell's place in its grid is what
    // §14.8.5.7 assumes a header's axis from, and it is not knowable from the cell alone.
    let mut tables = TableStack::new();
    // §14.8.5.5's lists, for the same reason the tables are kept: which list a continuing one
    // continues is a fact about the walk rather than about the element.
    let mut lists: Vec<ListEntry> = Vec::new();
    let mut cut = crate::StructureCut::default();
    let stated = StatedText::new();
    let mut counting = Counting {
        left: MAX_COUNTED,
        sought: MAX_COUNTED,
        spent: BTreeSet::new(),
        unplaced: false,
        missed: Vec::new(),
    };
    walk(
        document,
        tree,
        None,
        None,
        page,
        default_language,
        Inline::default(),
        0,
        Reach {
            within,
            in_table: false,
        },
        &mut tables,
        &mut counting,
        &mut lists,
        &mut reached,
        &stated,
        &mut cut,
        &mut out,
    );
    cut.stated_text |= stated.cut();
    cut.table_rows |= counting.unplaced;
    // §14.8.4.8.3's headers, once the whole tree has been seen — see `Gathered::headers`.
    let headers = tables.headers();
    cut.cell_headers |= headers.cut || tables.truncated();
    for (token, headers) in headers.cells {
        if let Some((_, entry)) = out.get_mut(token) {
            entry.headers = headers;
        }
    }
    // §14.8.5.5's predecessors, for the same reason and in the same positions.
    for (position, predecessor) in list_predecessors(&lists) {
        if let Some((_, entry)) = out.get_mut(position) {
            entry.continued_from = Some(predecessor);
        }
    }
    as_the_page_lists_them(document, page, &mut out);
    Gathering {
        nodes: prune(out, |entry| !entry.items.is_empty() || entry.on_page),
        reached,
        cut,
        missed: counting.missed,
        stated,
    }
}

/// Gives each annotation the elements name the reference the page's `/Annots` lists it under,
/// which is how [`Readback`]'s maps, a click and an edit know it.
fn as_the_page_lists_them(
    document: &Document,
    page: ObjectId,
    out: &mut [(Option<usize>, Gathered)],
) {
    let listed = pdf_model::structure::ListedAnnotations::of(document, page);
    if listed.is_empty() {
        return;
    }
    for (_, entry) in out {
        for object in &mut entry.objects {
            *object = listed.name(*object);
        }
        for item in entry.items.iter_mut().chain(&mut entry.own) {
            if let ContentItem::Object(object) = item {
                *object = listed.name(*object);
            }
        }
    }
}

/// Drops the elements `keep` refuses, and repairs the parent links.
///
/// The walk keeps an element that names a content item on this page or has something below it
/// that does — which is what `items` and `on_page` already record, because both are pushed up the
/// chain to every ancestor as the walk meets them — and [`withhold_hidden`] keeps one whose
/// content optional content has not wholly hidden. Both answers hold of an element's ancestors
/// whenever they hold of it, so an ancestor of a kept element is kept. Order is preserved, so
/// the answer stays parent-first and a parent index stays lower than its child's.
fn prune(
    gathered: Vec<(Option<usize>, Gathered)>,
    keep: impl Fn(&Gathered) -> bool,
) -> Vec<(Option<usize>, Gathered)> {
    let mut moved: Vec<Option<usize>> = vec![None; gathered.len()];
    let mut out: Vec<(Option<usize>, Gathered)> = Vec::new();
    for (index, (parent, entry)) in gathered.into_iter().enumerate() {
        if !keep(&entry) {
            continue;
        }
        // A kept element's nearest kept ancestor. The walk pushed every content item to every
        // ancestor, so an ancestor of a kept element is itself kept and this is always the
        // parent — but reading it out of the map rather than assuming it is what makes the
        // answer well formed whatever the bounds did.
        let above = parent.and_then(|above| moved.get(above).copied().flatten());
        if let Some(slot) = moved.get_mut(index) {
            *slot = Some(out.len());
        }
        out.push((above, entry));
    }
    // Two kinds of cross-reference are dropped here rather than pointed at nothing, and both are
    // stated on `AccessibilityNode`: a header and a list on another page, which this answer is not
    // about. `AccessibilityNode::continues_a_list` still says such a list is a continuation.
    renumber(&mut out, |at| moved.get(at).copied().flatten());
    out
}

/// Points each element's headers (§14.8.4.8.3) and the list it continues (§14.8.5.5) at where
/// `now` says those elements stand, and drops the ones it has no place for.
///
/// Asked once every element has its place, because a `/Headers` array may name a cell that stands
/// after the one that states it.
fn renumber(gathered: &mut [(Option<usize>, Gathered)], now: impl Fn(usize) -> Option<usize>) {
    for (_, element) in gathered {
        element.headers = element
            .headers
            .iter()
            .filter_map(|header| now(*header))
            .collect();
        element.continued_from = element.continued_from.and_then(&now);
    }
}

/// Leaves out the elements whose content ISO 32000-2 §8.11 hides entirely (ADR 7189).
///
/// A screen reader reads what optional content shows (ADR 7149), and an element nothing of which
/// is shown has nothing for it to read: its `/T` or `/Alt` would name content a sighted reader of
/// the same window is not given. §8.11.3.1 lets an interactive processor "choose whether to use
/// the document's current state of optional content groups" for its features, and §14.8.2.4's
/// `shall` is about what tagged PDF's *content* is, which the readback still holds.
///
/// **Wholly hidden is stated, never inferred.** An element is withheld when it encloses at least
/// one content item, its descendants' included, and the page stated every one hidden
/// ([`ContentItem::hidden_on`]). Anything the page did not state keeps it: an element with no
/// content item, a sequence or an object this page did not meet. A sequence that opened shown and
/// hides part of itself is shown, and `spoken` already leaves its hidden bytes out.
///
/// **An element kept for what else it holds keeps nothing of a hidden object** (ADR 9757): the
/// annotation its object reference names would otherwise answer for it with a control, a value, a
/// place and a click, and the click would reach nothing.
pub(crate) fn withhold_hidden(
    gathered: Vec<(Option<usize>, Gathered)>,
    page: &PageIndex<'_>,
) -> Vec<(Option<usize>, Gathered)> {
    let mut kept = prune(gathered, |entry| {
        entry.items.is_empty() || !entry.items.iter().all(|item| item.hidden_on(page))
    });
    for (_, entry) in &mut kept {
        entry
            .objects
            .retain(|object| !page.withheld.contains(object));
    }
    kept
}

/// Gives each widget an element of its own to be, where one element names several.
///
/// ISO 32000-2 Table 368 has `Form` "used for each PDF widget annotation that belongs to the real
/// content of the document", and a file that puts a set of radio buttons under one element breaks
/// it. A node is one control with one value and one place to press, so the element keeps the first
/// widget it names and every further one is a `Form` element below it, in the element's language
/// and where the element's `/K` has it: read, and reached, in the order the producer gave (ADR
/// 9759). `is_widget` answers whether an object is a widget of a field of the page.
///
/// A widget an earlier element already is is not made a second time, and one past
/// [`MAX_NODES`] is left for the page's list of widgets no element names.
pub(crate) fn one_widget_each(
    mut gathered: Vec<(Option<usize>, Gathered)>,
    is_widget: impl Fn(ObjectId) -> bool,
) -> Vec<(Option<usize>, Gathered)> {
    let mut claimed: BTreeSet<ObjectId> = gathered
        .iter()
        .filter_map(|(_, element)| {
            let mut objects = element.objects.iter().copied();
            objects.find(|object| is_widget(*object))
        })
        .collect();
    // Each further widget, with the element it stands below and its place among that element's own.
    let mut further: Vec<(usize, usize, Gathered)> = Vec::new();
    for (at, (_, element)) in gathered.iter_mut().enumerate() {
        let widgets: BTreeSet<ObjectId> = element
            .objects
            .iter()
            .copied()
            .filter(|object| is_widget(*object))
            .collect();
        if widgets.len() < 2 {
            continue;
        }
        let first = element
            .objects
            .iter()
            .copied()
            .find(|object| widgets.contains(object));
        let mut stands: BTreeMap<ObjectId, usize> = BTreeMap::new();
        for (place, item) in element.own.iter().enumerate() {
            if let ContentItem::Object(object) = item {
                stands.entry(*object).or_insert(place);
            }
        }
        for object in &element.objects {
            if widgets.contains(object) && claimed.insert(*object) {
                // A widget only Table 357's `/StmOwn` names has no place of its own in `/K`.
                let place = stands.get(object).copied().unwrap_or(element.own.len());
                further.push((at, place, element.widget_below(*object, place)));
            }
        }
        element
            .objects
            .retain(|object| Some(*object) == first || !widgets.contains(object));
    }
    if further.is_empty() {
        return gathered;
    }
    further.truncate(MAX_NODES.saturating_sub(gathered.len()));
    inserted(gathered, further)
}

/// `gathered` with each of `further` put below the element it names, before that element's first
/// child that stands later in its `/K`, or after everything below it.
fn inserted(
    gathered: Vec<(Option<usize>, Gathered)>,
    further: Vec<(usize, usize, Gathered)>,
) -> Vec<(Option<usize>, Gathered)> {
    // One past the last element below each, and the children of the elements asked about.
    let mut ends: Vec<usize> = (1..=gathered.len()).collect();
    for (at, (parent, _)) in gathered.iter().enumerate().rev() {
        let end = ends.get(at).copied();
        if let (Some(end), Some(above)) = (end, parent.and_then(|parent| ends.get_mut(parent))) {
            *above = (*above).max(end);
        }
    }
    let parents: BTreeSet<usize> = further.iter().map(|(at, _, _)| *at).collect();
    let mut children: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (at, (parent, element)) in gathered.iter().enumerate() {
        if let Some(parent) = parent.filter(|parent| parents.contains(parent)) {
            children
                .entry(parent)
                .or_default()
                .push((element.after_own, at));
        }
    }
    let mut before: Vec<(usize, Reverse<usize>, Gathered)> = further
        .into_iter()
        .map(|(parent, place, widget)| {
            let next = children.get(&parent).and_then(|children| {
                let earlier = children.partition_point(|(after_own, _)| *after_own <= place);
                children.get(earlier).map(|(_, at)| *at)
            });
            let at = next
                .or_else(|| ends.get(parent).copied())
                .unwrap_or(gathered.len());
            (at, Reverse(parent), widget)
        })
        .collect();
    // Of two that go in at one place, the one below the deeper element first: it is inside.
    before.sort_by_key(|(at, parent, _)| (*at, *parent));
    let mut before = before.into_iter().peekable();
    let mut moved: Vec<usize> = Vec::with_capacity(gathered.len());
    let mut out = Vec::with_capacity(gathered.len().saturating_add(before.len()));
    for (at, (parent, element)) in gathered.into_iter().enumerate() {
        while let Some((_, Reverse(above), widget)) = before.next_if(|(next, _, _)| *next <= at) {
            out.push((moved.get(above).copied(), widget));
        }
        moved.push(out.len());
        out.push((
            parent.and_then(|parent| moved.get(parent).copied()),
            element,
        ));
    }
    out.extend(before.map(|(_, Reverse(above), widget)| (moved.get(above).copied(), widget)));
    renumber(&mut out, |at| moved.get(at).copied());
    out
}

/// What §14.9 says one element's span of the readback should be spoken as.
///
/// The element's own `/Alt` or `/E` wins where it states one, because that is a substitution for
/// the whole element. Where it does not, the text is taken through
/// [`pdf_model::accessibility::speech`] — the *sequence*-level `/Alt`, `/E` and `/ActualText` the
/// interpreter recorded — rather than raw, because a `/Alt` on a `BDC` inside the element is as
/// much a substitution as one on the element, and reading the raw text would speak the letters an
/// abbreviation is written with.
///
/// The `Described` spans are rebased onto the slice, so a span that straddles the element's edge
/// is clipped to it rather than dropped: half a substitution is still what the clause says about
/// the half that is here.
///
/// **What ISO 32000-2 §8.11 hid is not spoken** (ADR 7149): the slice is the span less its hidden
/// bytes, and each substitution is rebased onto what is left. One lying wholly inside a hidden
/// section is left with nothing and is dropped; one enclosing a hidden section keeps the shown
/// text on either side, and is still spoken once.
///
/// **Each run keeps its language** (ISO 32000-2 §14.9.2.3, ADR 8950): `language` is the element's
/// own, which [`pdf_model::accessibility::speech`] takes as the language around the slice, and the
/// second half of the answer is where the spoken text leaves it, in
/// [`AccessibilityNode::name_languages`]' shape.
///
/// **The items are spoken in the order `spans` gives them**, the order the element's `/K` names
/// them in, and a page that drew them in another order read back each separator against its
/// neighbour there. So where an item stands on the page before the one it follows here, and neither
/// brings whitespace of its own, one space is written between them: two items a page drew apart
/// are not one word (ADR 9764).
fn spoken(
    page: &PageIndex<'_>,
    spans: &[(usize, usize)],
    language: Option<&str>,
) -> (String, Vec<(usize, String)>) {
    let (text, hidden) = (page.text, &page.hidden);
    let mut out = String::new();
    let mut starts: Vec<(usize, Option<String>)> = Vec::new();
    // Where the item spoken last ends in the page's own text.
    let mut reached: Option<usize> = None;
    for (start, end) in spans {
        if text.get(*start..*end).is_none() {
            continue;
        }
        let slice = hidden.text(text, *start..*end);
        let rebased = |at: usize| hidden.shown_before(*start..*end, at);
        let within: Vec<Described> = page
            .described(*start, *end)
            .filter(|item| {
                if item.range.is_empty() {
                    !hidden.hides(item.range.start)
                } else {
                    !hidden
                        .shown(item.range.start.max(*start)..item.range.end.min(*end))
                        .is_empty()
                }
            })
            .map(|item| Described {
                range: rebased(item.range.start)..rebased(item.range.end),
                alt: item.alt.clone(),
                expansion: item.expansion.clone(),
                language: item.language.clone(),
                phrase_languages: item.phrase_languages.clone(),
            })
            .collect();
        let mut apart = reached
            .replace(*end)
            .is_some_and(|reached| *start < reached);
        for run in pdf_model::accessibility::speech(&slice, &within, language) {
            if apart && !run.text.is_empty() {
                apart = false;
                let spaced = out.is_empty()
                    || out.ends_with(char::is_whitespace)
                    || run.text.starts_with(char::is_whitespace);
                if !spaced {
                    out.push(' ');
                }
            }
            starts.push((out.len(), run.language));
            out.push_str(&run.text);
        }
    }
    let changes = language_changes(
        starts.iter().map(|(offset, tag)| (*offset, tag.as_deref())),
        language,
    );
    (out, changes)
}

/// The language ISO 32000-2 §14.9.2.3 puts each byte of a page's text in, as far as the page's
/// marked-content sequences state one.
///
/// §14.9.2.3 puts a nested sequence's statement over everything around it, and
/// [`Described::language`] has already resolved each sequence's own; the sequences nest as their
/// `BDC` and `EMC` do, so what governs a byte is the innermost sequence around it that states a
/// language. The answer is worked out once for the page, in order, because a page's tree asks it
/// of every character it draws: asked of the list instead, a page of n characters in n sequences
/// would be n times n questions (ADR 9760).
#[derive(Debug, Default)]
pub(crate) struct Languages {
    /// Where the governing statement changes, in order, and to what: `None` where no sequence
    /// states a language, and the empty tag is §14.9.2.2's unknown language, as stated.
    changes: Vec<(usize, Option<String>)>,
}

impl Languages {
    /// The languages `described` states, which is the interpreter's own list in its own order.
    pub(crate) fn of(described: &[Described]) -> Self {
        let mut changes: Vec<(usize, Option<String>)> = Vec::new();
        // The sequences around the place being read, the innermost last: where each ends and
        // what it states.
        let mut around: Vec<(usize, &str)> = Vec::new();
        let close = |around: &mut Vec<(usize, &str)>, changes: &mut Vec<_>, at: usize| {
            while let Some((end, _)) = around.pop_if(|(end, _)| *end <= at) {
                changes.push((end, around.last().map(|(_, tag)| (*tag).to_owned())));
            }
        };
        for item in pdf_model::accessibility::outermost_first(described) {
            let Some(tag) = item.language.as_deref() else {
                continue;
            };
            if item.range.is_empty() {
                continue;
            }
            close(&mut around, &mut changes, item.range.start);
            // A sequence ends inside the one around it, as its `EMC` does; one that says
            // otherwise is held to it, so the changes stay in order.
            let end = around
                .last()
                .map_or(item.range.end, |(outer, _)| item.range.end.min(*outer));
            changes.push((item.range.start, Some(tag.to_owned())));
            around.push((end, tag));
        }
        close(&mut around, &mut changes, usize::MAX);
        Self { changes }
    }

    /// The language of the page text's byte `at`, or `own`, the element's, where no sequence
    /// around it states one.
    ///
    /// `None` is §14.9.2.2's unknown language: a sequence stating the empty identifier shadows the
    /// element's as any other statement would.
    pub(crate) fn at<'a>(&'a self, at: usize, own: Option<&'a str>) -> Option<&'a str> {
        let after = self.changes.partition_point(|(from, _)| *from <= at);
        after
            .checked_sub(1)
            .and_then(|index| self.changes.get(index))
            .and_then(|(_, tag)| tag.as_deref())
            .map_or(own, |tag| Some(tag).filter(|tag| !tag.is_empty()))
    }
}

/// Where a text's languages leave `own`, as `(offset, tag)` runs.
///
/// `starts` is each run's first byte and its language, in order, `None` for §14.9.2.2's unknown
/// language. The answer merges neighbours in one language, writes the unknown language as the
/// empty tag §14.9.2.2 gives it, and is **empty where every run is in `own`**, so the ordinary
/// text in one language costs nothing to carry; otherwise it starts at offset 0 (ADR 8950).
///
/// Two spellings of one tag are one language, and the first met is the one kept: ISO 32000-2
/// §14.9.2.2 has it that
///
/// > all language tags shall be treated as case-insensitive.
pub(crate) fn language_changes<'a>(
    starts: impl IntoIterator<Item = (usize, Option<&'a str>)>,
    own: Option<&str>,
) -> Vec<(usize, String)> {
    let mut runs: Vec<(usize, String)> = Vec::new();
    let mut departs = false;
    for (offset, tag) in starts {
        let tag = tag.unwrap_or_default();
        departs |= !tag.eq_ignore_ascii_case(own.unwrap_or_default());
        if runs
            .last()
            .is_some_and(|(_, last)| last.eq_ignore_ascii_case(tag))
        {
            continue;
        }
        let offset = if runs.is_empty() { 0 } else { offset };
        runs.push((offset, tag.to_owned()));
    }
    if departs { runs } else { Vec::new() }
}

/// One element and everything below it, appended to `out` parent-first.
///
/// `reach` is what the page said of itself, and a child outside it is stepped over rather than
/// descended into — the page's subtree instead of the document's — or, inside a **table**, counted
/// into the table's grid by [`count`] and not kept (ADR 9761).
#[expect(
    clippy::too_many_arguments,
    reason = "a walk of a tree carries what it is walking, where it is, and what it inherits; \
              grouping them would build a struct that exists once per call"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one match over the three kinds of content item §14.7.5 defines, and each arm is the \
              whole of what that kind contributes; splitting it would separate three cases the \
              clause states together and hide that they are exhaustive"
)]
fn walk(
    document: &Document,
    tree: &Tree,
    element: Option<&Dictionary>,
    parent: Option<usize>,
    page: ObjectId,
    language: Option<&str>,
    inline: Inline,
    depth: usize,
    reach: Reach<'_>,
    tables: &mut TableStack,
    counting: &mut Counting,
    lists: &mut Vec<ListEntry>,
    reached: &mut BTreeSet<ObjectId>,
    words: &StatedText,
    cut: &mut crate::StructureCut,
    out: &mut Vec<(Option<usize>, Gathered)>,
) {
    let children = tree.identified_children_reading(document, element);
    // Each bound is said where it bites, and only there (ADR 8974): the depth where an element
    // past it still has children, the node count where an element of the page's subtree is
    // still ahead, and `pdf-model`'s fan-out where an element's `/K` held more than it read.
    if depth >= MAX_DEPTH {
        cut.depth |= !children.items.is_empty();
        return;
    }
    cut.children |= children.truncated;
    for (child, id) in children.items {
        match child {
            Child::Element(dict) => {
                // Table 355 makes `/P` an indirect reference, so every element the parent tree
                // can name is one this walk reaches through a reference too: an element with no
                // identity is inside its parent's `/K` and is neither named by §14.7.5.4 nor an
                // ancestor of anything that is.
                if reach.excludes(id) {
                    if !reach.in_table {
                        continue;
                    }
                    // Inside a table an element with no identity is its parent's, whose place on
                    // the page is known, so it is read with it.
                    if let Some(id) = id {
                        count(
                            document, tree, page, &dict, id, depth, reach, tables, counting,
                            reached, cut,
                        );
                        continue;
                    }
                }
                // An element reached a second time is not entered again: §14.7.2 makes the
                // hierarchy a tree, and a file that names one element from many parents would
                // otherwise have it expanded once per path (review 2497, D02; ADR 4461).
                if out.len() >= MAX_NODES {
                    cut.nodes = true;
                    return;
                }
                if let Some(id) = id
                    && !reached.insert(id)
                {
                    continue;
                }
                // §14.9.2.3's hierarchy: the innermost stated `/Lang` wins, and an element that
                // states none inherits what encloses it. §14.9.2.2's empty identifier is a
                // statement — the language is unknown — so it is kept, as `Some("")`, and
                // shadows the enclosing language for this element and its descendants
                // (ADR 2976); a node reports it as no language.
                let language =
                    language_entry(document, &dict).or_else(|| language.map(str::to_owned));
                // §14.7.3's role map, which is a `shall` on whoever reads a structure type and
                // not a courtesy: "[a] structure type shall always be mapped to its corresponding
                // name in the role map, if there is one, even if the original name is one of the
                // standard types." `Tree::mapped_role` follows it transitively and through
                // §14.8.6.2's namespace maps, and stops at a circle where §14.7.3's NOTE 2 does;
                // an element with no `/S` at all keeps the empty name, because
                // Table 355 requires the entry and inventing one would be a guess.
                //
                // **One walk answers the name and its meaning**, and the meaning is
                // `Tree::mapped_role`'s rather than `StandardType::read` of the name: §14.8.4's
                // vocabulary is defined *by* the standard structure namespaces, so a foreign
                // namespace's `Table` is a homonym, and reading Table 384's `/Summary` off it — or
                // telling a host it is a table — would answer one vocabulary's question with
                // another's (ADRs 0785, 2028). No corpus document is a witness — `examples/
                // absence_audit` finds none in 65 944 crawled files.
                let pdf_model::structure::MappedRole {
                    name: role,
                    standard,
                } = tree.mapped_role(document, &dict);
                let kind = standard.clone().ok();
                // Table 380's decoration, colour and position, carried down by the reach each
                // cell states — which for two of them is §14.8.4.1's category, settled here
                // where the parent's is in hand (ADR 2384).
                let inline = inline
                    .enter(kind.as_ref(), tree.inline_statements(document, &dict))
                    .aligned(tree.text_align(document, &dict), || {
                        tree.writing_mode(document, &dict)
                    })
                    .backed(tree.background_colour(document, &dict));
                // ISO 32000-1 Table 333's `Private`, which only the PDF 1.7 namespace defines:
                // "[n]either the Private element nor any of its descendants shall be interpreted or
                // exported to other document formats". So neither is gathered — no node, no text,
                // no place pushed to an ancestor — and the subtree is still *reached*, because
                // §14.7.5.4 names its elements for this page and a walk that had not reached them
                // would be one whose two chains disagree. A widget its object references name is
                // then named by no element and is offered as §12.5.1's interactive content, which
                // is ADR 1381's rule for a widget the structure leaves out (ADR 2028).
                if kind == Some(StandardType::Private) {
                    withhold(
                        document,
                        tree,
                        &dict,
                        depth.saturating_add(1),
                        reach.within.filter(|_| !reach.in_table),
                        reached,
                    );
                    continue;
                }
                // §7.9.2.2.2: an escape at the start of the phrase states its language,
                // "overriding the prevailing Lang entry", so a substituted node is in that
                // language; the element's descendants still inherit the element's own
                // (ADR 2976).
                let (phrase, phrase_language) = match phrase_entry(document, &dict, "Alt")
                    .or_else(|| phrase_entry(document, &dict, "E"))
                {
                    Some((text, languages)) => (
                        Some(text),
                        languages
                            .into_iter()
                            .find(|(offset, _)| *offset == 0)
                            .map(|(_, tag)| tag),
                    ),
                    None => (None, None),
                };
                let index = out.len();
                // The walk reaches `/K` in its own order, so the parent's own sequences gathered so
                // far are exactly the ones its `/K` names before this element.
                let after_own = match parent.and_then(|above| out.get(above)) {
                    Some((_, above)) => above.own.len(),
                    None => 0,
                };
                // Table 384's two spoken entries, each behind the standard type its own sentence
                // conditions it on — "[t]his entry shall only be used within Table structure
                // elements" for `/Summary`, "shall only have an effect for structure elements of
                // type of TH" for `/Short` — and the type those sentences are about is §14.7.3's
                // mapped one, which is why the condition is applied here where the role is in
                // hand rather than inside the reader.
                let (cell, header_scope) = header_scope(
                    document,
                    tree,
                    &dict,
                    kind.as_ref(),
                    depth,
                    index,
                    counting,
                    tables,
                );
                let bounds = tree.bounds(document, &dict);
                // §14.8.5.4.5's second rectangle, beside the first: the spacing it adds is
                // "measured in default user space units", which is the space `bounds` is in and
                // not the viewport's, so it is derived here and mapped where `bounds` is.
                let allocation = tree.allocation(document, &dict);
                // §14.8.5.8's attributes describe §14.8.4.8.7's `Artifact`, and that type is
                // §14.7.3's mapped one — the same condition Table 384's two spoken entries are
                // asked under, applied here where the role is in hand rather than in the reader.
                let artifact =
                    (kind == Some(StandardType::Artifact)).then(|| tree.artifact(document, &dict));
                // §14.8.5.6: the attributes govern "Form structure elements for non-interactive
                // form fields", so they are read on a `Form` and nowhere else.
                let print_field = if kind == Some(StandardType::Form) {
                    tree.print_field(document, &dict)
                } else {
                    None
                };
                let summary = (kind == Some(StandardType::Table))
                    .then(|| tree.table_summary(document, &dict))
                    .flatten();
                let short = (kind == Some(StandardType::TableHeader))
                    .then(|| tree.header_short(document, &dict))
                    .flatten();
                // Table 355's `/T`, which the table states for every structure element and which is
                // spoken only where the element has no text of its own (ADR 1405, ADR 1394).
                let title = text_entry(document, &dict, "T");
                let continues_a_list =
                    list_entry(document, tree, &dict, kind.as_ref(), depth, index, lists);
                let below = Reach {
                    in_table: reach.in_table || kind == Some(StandardType::Table),
                    ..reach
                };
                out.push((
                    parent,
                    Gathered {
                        role: words.role(role),
                        standard,
                        items: Vec::new(),
                        own: Vec::new(),
                        on_page: false,
                        objects: Vec::new(),
                        phrase: phrase.and_then(|phrase| words.words(phrase)),
                        title: title.and_then(|title| words.words(title)),
                        language: phrase_language
                            .or_else(|| language.clone())
                            .and_then(|tag| words.name(tag)),
                        header_scope,
                        cell,
                        summary: summary.and_then(|summary| words.words(summary)),
                        short: short.and_then(|short| words.words(short)),
                        bounds,
                        allocation,
                        artifact: artifact.map(|artifact| Artifact {
                            subtype: artifact.subtype.and_then(|name| words.name(name)),
                            ..artifact
                        }),
                        print_field: print_field.map(|field| pdf_model::structure::PrintField {
                            description: field.description.and_then(|text| words.words(text)),
                            ..field
                        }),
                        headers: Vec::new(),
                        continues_a_list,
                        continued_from: None,
                        inline,
                        after_own,
                        children_after: Vec::new(),
                    },
                ));
                walk(
                    document,
                    tree,
                    Some(&dict),
                    Some(index),
                    page,
                    language.as_deref(),
                    inline,
                    depth.saturating_add(1),
                    below,
                    tables,
                    counting,
                    lists,
                    reached,
                    words,
                    cut,
                    out,
                );
            }
            Child::MarkedContent {
                mcid,
                page: on,
                stream,
                owner,
            } => {
                // Table 355 makes `/Pg` the page a bare integer belongs to; an element with no
                // `/Pg` anywhere up the chain is taken to be on the page being asked about,
                // which is what a single-page structure tree means by stating nothing.
                if on.is_some_and(|object| !document.same_object(object, page)) {
                    continue;
                }
                attribute(
                    ContentItem::Sequence(Sequence { mcid, stream }),
                    parent,
                    out,
                );
                // Table 357's `/StmOwn` — "[t]he indirect reference to the PDF object
                // referencing the stream identified by the Stm key", whose NOTE names "the
                // annotation dictionary owning the appearance stream" as the common use. Where
                // it names one of this page's annotations that is §14.7.5.3's statement made
                // from the marked-content side, so it goes into the same channel as an object
                // reference's `/Obj`: matched against the page's annotations for §12.5.2's
                // rectangle and §12.7's control, and contributing nothing where it names
                // anything else — a resource dictionary, say — because `Readback::places` and
                // `Readback::controls` only hold the page's annotations. The quads and the
                // element's presence on the page still come from the sequence itself.
                if let Some(owner) = owner {
                    names_object(owner, parent, out);
                }
            }
            // §14.7.5.3's object reference names an annotation or an `XObject`. A form or image
            // the page drew is the element's content as a sequence would be — its text spoken,
            // its marks its place — and is attributed like one, [`ContentItem::drawn`] reading
            // what the page recorded for it. An annotation contributes no text that way: §12.5.2
            // states where it is and §12.7 what control it is, and both reach
            // [`AccessibilityNode`] through `objects`. Table 358's `/Pg` is what keeps such an
            // element from being pruned as belonging to another page.
            Child::Object { object, page: on } => {
                if on.is_some_and(|object| !document.same_object(object, page)) {
                    continue;
                }
                names_object(object, parent, out);
                attribute(ContentItem::Object(object), parent, out);
                let mut at = parent;
                while let Some(index) = at {
                    let Some((above, entry)) =
                        out.get_mut(index).map(|(above, entry)| (*above, entry))
                    else {
                        break;
                    };
                    entry.on_page = true;
                    at = above;
                }
            }
        }
    }
}

/// One element of a table that is off the page, and the elements below it that place the table's
/// cells: given their places in the grid and not kept (ADR 9761).
///
/// Nothing inside a cell moves a cell of the table it is in, and a table inside it has a grid of its
/// own, so what is below a cell is only searched for content of this page ([`seek`]).
///
/// An element that names a content item of this page after all is [`Counting::missed`], as the
/// page's own route did not name it. One the page's route did name, met below an element that is
/// not above it by Table 355's `/P`, is left unreached, which is the disagreement [`nodes`]
/// recovers from.
#[expect(
    clippy::too_many_arguments,
    reason = "[`walk`]'s own, less what only a kept element needs"
)]
fn count(
    document: &Document,
    tree: &Tree,
    page: ObjectId,
    dict: &Dictionary,
    id: ObjectId,
    depth: usize,
    reach: Reach<'_>,
    tables: &mut TableStack,
    counting: &mut Counting,
    reached: &mut BTreeSet<ObjectId>,
    cut: &mut crate::StructureCut,
) {
    if !reached.insert(id) {
        return;
    }
    let Some(left) = counting.left.checked_sub(1) else {
        // An element of no kind places nothing and closes the tables the walk has left, one inside
        // an earlier cell among them, so the innermost is the one this element is a part of.
        tables.pass(depth, None, || tree.cell_facts(document, dict));
        counting.spent.extend(tables.innermost_table());
        return;
    };
    counting.left = left;
    let kind = tree.mapped_role(document, dict).standard.ok();
    if kind == Some(StandardType::Private) {
        return;
    }
    tables.pass(depth, kind.as_ref(), || tree.cell_facts(document, dict));
    let is_cell = matches!(
        kind,
        Some(StandardType::TableHeader | StandardType::TableData)
    );
    let children = tree.identified_children_reading(document, Some(dict));
    let below = depth.saturating_add(1);
    if below >= MAX_DEPTH {
        cut.depth |= !children.items.is_empty();
        return;
    }
    cut.children |= children.truncated;
    let mut here = false;
    for (child, child_id) in children.items {
        match child {
            Child::Element(dict) => match child_id {
                Some(child_id) if !reach.excludes(Some(child_id)) => {}
                Some(child_id) if !is_cell => count(
                    document, tree, page, &dict, child_id, below, reach, tables, counting, reached,
                    cut,
                ),
                child_id => seek(
                    document,
                    tree,
                    page,
                    &dict,
                    child_id,
                    child_id.unwrap_or(id),
                    below,
                    reach,
                    counting,
                    reached,
                    cut,
                ),
            },
            Child::MarkedContent { page: on, .. } | Child::Object { page: on, .. } => {
                here |= on.is_none_or(|on| document.same_object(on, page));
            }
        }
    }
    if here {
        counting.missed.push(id);
    }
}

/// The elements below a cell off the page, looked at for a content item of this page and for nothing
/// else: ISO 32000-2 §14.8.4.8.3 lets a cell hold paragraphs, lists and tables, and the content is
/// then theirs (ADR 9839).
///
/// `holder` is the element [`Counting::missed`] names where the item is found: the element itself,
/// or the nearest above it that has an identity. One the page's route did name is left unreached,
/// as in [`count`]. Past the bound the page says that some of its content may not have been looked
/// for, which is [`crate::StructureCut::page_route`].
#[expect(
    clippy::too_many_arguments,
    reason = "[`count`]'s own, less the grid it places nothing in"
)]
fn seek(
    document: &Document,
    tree: &Tree,
    page: ObjectId,
    dict: &Dictionary,
    id: Option<ObjectId>,
    holder: ObjectId,
    depth: usize,
    reach: Reach<'_>,
    counting: &mut Counting,
    reached: &mut BTreeSet<ObjectId>,
    cut: &mut crate::StructureCut,
) {
    if id.is_some_and(|id| !reached.insert(id)) {
        return;
    }
    let Some(left) = counting.sought.checked_sub(1) else {
        cut.page_route = true;
        return;
    };
    counting.sought = left;
    let children = tree.identified_children_reading(document, Some(dict));
    let below = depth.saturating_add(1);
    if below >= MAX_DEPTH {
        cut.depth |= !children.items.is_empty();
        return;
    }
    cut.children |= children.truncated;
    let mut here = false;
    for (child, child_id) in children.items {
        match child {
            Child::Element(dict) => {
                if child_id.is_none_or(|child_id| reach.excludes(Some(child_id))) {
                    seek(
                        document,
                        tree,
                        page,
                        &dict,
                        child_id,
                        child_id.unwrap_or(holder),
                        below,
                        reach,
                        counting,
                        reached,
                        cut,
                    );
                }
            }
            Child::MarkedContent { page: on, .. } | Child::Object { page: on, .. } => {
                here |= on.is_none_or(|on| document.same_object(on, page));
            }
        }
    }
    if here {
        counting.missed.push(holder);
    }
}

/// The elements below a `Private` one, reached and not gathered: [`walk`]'s `reached` without
/// its `out`.
///
/// Pruned to `within` exactly as [`walk`] is, so what it enters is the page's subtree; and an
/// element already reached is not entered again, which is the bound [`MAX_NODES`] is for in
/// [`walk`] — nothing is gathered here for that bound to count.
fn withhold(
    document: &Document,
    tree: &Tree,
    element: &Dictionary,
    depth: usize,
    within: Option<&BTreeSet<ObjectId>>,
    reached: &mut BTreeSet<ObjectId>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    for (child, id) in tree.identified_children(document, Some(element)) {
        let Child::Element(dict) = child else {
            continue;
        };
        if let Some(within) = within
            && id.is_none_or(|id| !within.contains(&id))
        {
            continue;
        }
        if let Some(id) = id
            && !reached.insert(id)
        {
            continue;
        }
        withhold(
            document,
            tree,
            &dict,
            depth.saturating_add(1),
            within,
            reached,
        );
    }
}

/// §14.8.5.5's continuation for one element, recorded against the walk where the element is an `L`.
///
/// Answers whether the element says it carries an earlier list on — which is
/// [`AccessibilityNode::continues_a_list`] — and pushes the element onto `lists` so that
/// [`list_predecessors`] can say *which* list once the whole walk is known.
///
/// **The entry is recorded whether or not it states a continuation**, because a list that continues
/// nothing is still what the *next* list's fallback means by the preceding list at the same level.
///
/// `false` for every element that is not an `L`, and nothing is recorded for one: Table 382's
/// attributes "shall appear in an L (List) element" and its last two "control the interpretation of
/// the L element", and the type those sentences are about is §14.7.3's mapped one — which is the
/// same condition [`pdf_model::structure::Tree::table_summary`] leaves to its caller.
fn list_entry(
    document: &Document,
    tree: &Tree,
    dict: &Dictionary,
    kind: Option<&StandardType>,
    depth: usize,
    index: usize,
    lists: &mut Vec<ListEntry>,
) -> bool {
    if kind != Some(&StandardType::List) {
        return false;
    }
    let continuation = tree.list_continuation(document, dict);
    let continues = continuation.is_some();
    lists.push(ListEntry {
        position: index,
        depth,
        // Table 355's `/ID` is on the element rather than in an attribute object: "[t]he element
        // identifier, a byte string designating this structure element."
        id: document
            .get_key(dict, "ID")
            .as_string()
            .map(<[u8]>::to_vec)
            .filter(|id| !id.is_empty()),
        continuation,
    });
    continues
}

/// Which of a table's axes one element describes, where the element is a `TH`.
///
/// The stack is told about **every** element rather than only the table ones, because it is what
/// closes a table the walk has left: a walk that named only tables would keep one open under
/// everything that came after it, and a paragraph three sections later would be placed in a grid.
///
/// `index` is the element's place in the answer being built, which the stack keeps so that
/// [`nodes`] can ask it for §14.8.4.8.3's headers once the whole tree has been walked.
///
/// Where rows of its table before this one went uncounted ([`Counting::spent`]) the cell's place in
/// the grid is unknown, and is not stated: a row number that is wrong is worse to be told than none.
#[expect(
    clippy::too_many_arguments,
    reason = "what the walk holds of one element, each read here once"
)]
fn header_scope(
    document: &Document,
    tree: &Tree,
    dict: &Dictionary,
    kind: Option<&StandardType>,
    depth: usize,
    index: usize,
    counting: &mut Counting,
    tables: &mut TableStack,
) -> (Option<TableCell>, Option<HeaderScope>) {
    let mut placement = tables.enter(depth, kind, index, || tree.cell_facts(document, dict));
    let uncounted = tables
        .innermost_table()
        .is_some_and(|table| counting.spent.contains(&table));
    if uncounted && placement.take().is_some() {
        counting.unplaced = true;
    }
    // §14.8.5.4.5's operand, for every cell and not only a header's: the table it is in, the place
    // the grid gave it, and the writing mode that says which pair of its edges a row equalises.
    let cell = placement
        .zip(tables.innermost_table())
        .map(|(place, table)| TableCell {
            table,
            place,
            progression: tree.writing_mode(document, dict).block_progression(),
        });
    if kind != Some(&StandardType::TableHeader) {
        return (cell, None);
    }
    // Table 384's own value where the document states one, and §14.8.5.7's assumption where it
    // does not — which needs the cell's place in the grid and answers nothing without it.
    let scope = tree
        .header_scope(document, dict)
        .or_else(|| placement.map(|cell| HeaderScope::assumed(cell.row, cell.column)));
    (cell, scope)
}

/// An element's `/Lang`, with §14.9.2.2's empty identifier kept as the statement it is.
fn language_entry(document: &Document, dict: &Dictionary) -> Option<String> {
    let value = document.get_key(dict, "Lang");
    Some(pdf_syntax::text_string::text_string(value.as_string()?))
}

/// A non-empty `/Alt` or `/E`, decoded, with the languages its §7.9.2.2.2 escapes state.
fn phrase_entry(
    document: &Document,
    dict: &Dictionary,
    key: &str,
) -> Option<(String, Vec<(usize, String)>)> {
    let value = document.get_key(dict, key);
    let bytes = value.as_string()?;
    let text = pdf_syntax::text_string::text_string(bytes);
    (!text.is_empty()).then(|| (text, pdf_syntax::text_string_languages(bytes)))
}

/// A text-string entry, decoded through §7.9.2.2's rules.
fn text_entry(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    let value = document.get_key(dict, key);
    let bytes = value.as_string()?;
    let text = pdf_syntax::text_string::text_string(bytes);
    (!text.is_empty()).then_some(text)
}

/// Records that an element's own content item names `object`.
///
/// On the element that *contains* the item, for the reason `Gathered::objects` gives: this is a
/// statement about its own content item and not its ancestors'. Two kinds of item make one —
/// §14.7.5.3's `/Obj`, and Table 357's `/StmOwn` — and both are matched against the page's own
/// annotations afterwards, so a reference to anything else contributes nothing.
fn names_object(object: ObjectId, parent: Option<usize>, out: &mut [(Option<usize>, Gathered)]) {
    if let Some(index) = parent
        && let Some((_, entry)) = out.get_mut(index)
    {
        entry.objects.push(object);
    }
}

/// Table 380's four text attributes, and Table 379's `/TextAlign`, as they stand at one element,
/// which is what its children inherit from.
///
/// ISO 32000-2 §14.8.5.4.4 gives the four entries three different reaches, and each field is the
/// one its cell states:
///
/// - `/TextDecorationType` is "inheritable only for directly nested ILSEs", and "shall apply to
///   all text content items that are children of this element or of its nested ILSEs, if any";
/// - `/TextDecorationColor` and `/TextPosition` are "inheritable", the plain §14.8.5.3 kind;
/// - `/BaselineShift` is "not inheritable", and still "\[t]he shift shall apply to the element,
///   its content, and all of its descendants. Any further baseline shift applied to a child of
///   this element shall be measured relative to the shifted baseline" of the parent — so a
///   child's height off the line is the sum of the shifts above it.
///
/// What is summed is the chain of **inline-level** elements, reset at every other kind. The reset
/// is this reader's mapping and not the clause's applicability: Table 377 lets `/BaselineShift`
/// stand on a block-level element too, where it moves the block's lines with it. What a host is
/// told is [`TextPosition`]'s `Sup` and `Sub`, and a paragraph moved as a whole is not
/// superscript text, so a block's shift is not passed on as one, and the inline elements inside
/// it are measured from where it put them (ADR 2384). **A `Figure`, `Form` or
/// `Formula` resets it too**, because §14.8.5.4.6 gives their shift another meaning: "the value of
/// its `BaselineShift` attribute shall be used to determine the position of its after edge relative
/// to the text baseline" — where an inline illustration's bottom sits, which is not a subscript
/// of any text drawn inside it (ADR 2384).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Inline {
    /// This element's §14.8.4.1 category, which settles a contextual child's; `None` for an
    /// element of no standard type, which is therefore never inline.
    category: Option<Category>,
    decoration: TextDecoration,
    colour: Option<[f32; 3]>,
    /// `/TextPosition` as stated here or above, before `/BaselineShift` is consulted.
    named: Option<TextPosition>,
    /// The summed `/BaselineShift` of the inline chain this element ends, in default user space.
    shift: f32,
    position: TextPosition,
    /// §14.8.5.4.3's `/TextAlign` as stated here or above: "inheritable" in the plain §14.8.5.3
    /// sense, carried in the clause's own terms so a descendant in another writing mode turns it
    /// into its own edge.
    align: Option<TextAlign>,
    /// [`Self::align`] under this element's writing mode.
    alignment: Option<LineAlignment>,
    /// Table 378's `/BackgroundColor` stated here or by the nearest element above that states
    /// one: [`AccessibilityNode::background`]'s reading.
    background: Option<[f32; 3]>,
}

impl Inline {
    /// The reach at a child of `self`'s element, of standard type `kind`, stating `stated`.
    fn enter(self, kind: Option<&StandardType>, stated: InlineStatements) -> Self {
        let category = kind.map(|kind| kind.category().of(self.category));
        let inline = category == Some(Category::Inline);
        let illustration = matches!(
            kind,
            Some(StandardType::Figure | StandardType::Form | StandardType::Formula)
        );
        let chained = inline && !illustration;
        let named = stated.position.or(self.named);
        let decoration = stated
            .decoration
            .or(inline.then_some(self.decoration))
            .unwrap_or_default();
        let colour = stated.decoration_colour.or(self.colour);
        let own_shift = if chained {
            stated.baseline_shift.unwrap_or(0.0)
        } else {
            0.0
        };
        let shift = if chained { self.shift + own_shift } else { 0.0 };
        let position = match stated.position {
            Some(position) => position,
            None if own_shift != 0.0 => raised_by(shift),
            None if chained => self.position,
            None => named.unwrap_or_default(),
        };
        Self {
            category,
            decoration,
            colour,
            named,
            shift,
            position,
            align: self.align,
            alignment: self.alignment,
            background: self.background,
        }
    }

    /// The reach of §14.8.5.4.3's `/TextAlign` at the element [`Self::enter`] entered, which
    /// states `stated` and is laid in `mode`.
    ///
    /// Table 379's cell says the entry "applies only to BLSEs containing text", so an inline element's
    /// statement is passed over and its block's alignment still reaches its text; every other
    /// element's statement is taken, because a grouping element's value is what its blocks
    /// inherit. `mode` is asked only where there is an alignment to turn (ADR 3191).
    fn aligned(self, stated: Option<TextAlign>, mode: impl FnOnce() -> WritingMode) -> Self {
        let own = stated.filter(|_| self.category != Some(Category::Inline));
        let align = own.or(self.align);
        Self {
            align,
            alignment: align.and_then(|align| LineAlignment::of(align, mode())),
            ..self
        }
    }

    /// The colour behind the text of the element [`Self::enter`] entered, which states `stated`:
    /// its own, or what shows through it from above (ADR 3278).
    fn backed(self, stated: Option<[f32; 3]>) -> Self {
        Self {
            background: stated.or(self.background),
            ..self
        }
    }
}

/// A summed baseline shift read as a position: Table 380's "positive values shall shift the
/// baseline toward the before edge and negative values toward the after edge of the reference
/// area", which a platform calls superscript and subscript — the choice ADR 2384 records.
fn raised_by(shift: f32) -> TextPosition {
    if shift > 0.0 {
        TextPosition::Sup
    } else if shift < 0.0 {
        TextPosition::Sub
    } else {
        TextPosition::Normal
    }
}

/// Records one content item against the element holding it and against every element above it.
///
/// The sequence belongs to the element that contains it *and* to every element above it, because
/// an ancestor's *extent* is everything it encloses. What it is *spoken* as is only the first of
/// those, which is what [`Gathered::own`] records and [`AccessibilityNode::name`] explains.
fn attribute(item: ContentItem, parent: Option<usize>, out: &mut [(Option<usize>, Gathered)]) {
    if let Some(index) = parent
        && let Some((_, entry)) = out.get_mut(index)
    {
        entry.own.push(item);
    }
    let mut at = parent;
    while let Some(index) = at {
        let Some((above, entry)) = out.get_mut(index).map(|(above, entry)| (*above, entry)) else {
            break;
        };
        entry.items.push(item);
        at = above;
    }
}

/// The byte ranges of the readback that a set of content items covers, **in the items' order**,
/// each once.
///
/// An element's own items stand in the order its `/K` names them, and that is the order they are
/// read in: ISO 32000-2 §14.8.2.5.1 has logical content order "defined by a depth-first traversal
/// of the document's logical structure", whatever order the page drew them in (ADR 9764).
fn ranges(page: &Readback<'_>, items: &[ContentItem]) -> Vec<(usize, usize)> {
    let mut seen = BTreeSet::new();
    items
        .iter()
        .flat_map(|item| item.drawn(page.indexed))
        .filter(|span| span.range.start < span.range.end)
        .map(|span| (span.range.start, span.range.end))
        .filter(|range| seen.insert(*range))
        .collect()
}

/// What one page says, beside each element: the readback, and what its object references name.
///
/// One value rather than five arguments because it is the *page's* half of the answer and every
/// element of the page is finished against the same one.
pub(crate) struct Readback<'a> {
    /// The page's text and what its interpretation recorded over it, looked up by what an
    /// element's content items name (ADR 9760).
    pub(crate) indexed: &'a PageIndex<'a>,
    /// §12.5.2's `/Rect` for each annotation this page lists, in **default user space**.
    ///
    /// [`pdf_model::structure::annotation_rectangles`] is what reads it, and the mapping into the
    /// viewport is [`finish`]'s `place` — the same one Table 379's rectangle takes, because both
    /// clauses state their rectangle in the same space.
    pub(crate) places: &'a BTreeMap<ObjectId, [f32; 4]>,
    /// The first of §12.5.6.5's `/QuadPoints` of each link annotation whose shown rectangle is
    /// the one it states, as the rectangle that bounds it, in default user space: the part of
    /// [`Self::places`] a click on the link is sure to land in (ADR 8567).
    pub(crate) narrowed: &'a BTreeMap<ObjectId, [f32; 4]>,
    /// Where each link annotation of the page leads.
    pub(crate) leads: &'a BTreeMap<ObjectId, LinkTarget>,
    /// Table 166's `/Lang` for each annotation of this page that states one.
    ///
    /// [`pdf_model::structure::annotation_languages`] is what reads it, and
    /// [`referenced_language`] is where it wins over §14.9.2.3's hierarchy.
    pub(crate) languages: &'a BTreeMap<ObjectId, String>,
    /// §12.7's fields with a widget on this page, by widget: each one's control, Table 227's flags
    /// (ADR 7407), §12.7.4.3's text, and the name §14.9.3 says a user interface shows — Table
    /// 226's `/TU`, else §12.7.4.2's fully qualified name.
    pub(crate) fields: &'a PageFields,
    /// Table 166's `/Contents` for each annotation of this page that states a non-empty one, or
    /// the text a person retyped into it: §14.9.3's source of the annotation's alternate
    /// description.
    pub(crate) contents: &'a BTreeMap<ObjectId, String>,
    /// The page's room for the names taken from the two above.
    pub(crate) stated: &'a StatedText,
    /// Where §12.7.4.3's layout placed each glyph of a widget's value, in default user space.
    ///
    /// Asked for one widget at a time and only where some of its value is published, because every
    /// widget of a field is laid out with the whole value (ADR 9934).
    pub(crate) glyphs: &'a dyn Fn(ObjectId) -> Option<Vec<pdf_model::view::FieldGlyph>>,
}

/// The name of an element with no text and no title of its own: the field of a widget it
/// references, else the `/Contents` of an annotation it references (ADR 1394, ADR 8911).
fn named_by_what_it_references(objects: &[ObjectId], page: &Readback<'_>) -> Option<String> {
    objects
        .iter()
        .find_map(|object| page.fields.widget(*object))
        .map(|(field, _)| field.name.shown().into_owned())
        .or_else(|| {
            objects
                .iter()
                .find_map(|object| page.contents.get(object).cloned())
        })
}

/// The element's name, the languages inside it, and whether it is the element's `/T`.
///
/// The element's own `/Alt` or `/E` where it states one; else its own content items, not its
/// descendants', as [`spoken`] says them (see `AccessibilityNode::name`).
///
/// **An element with no text of its own is called by its title**, and a `Form` element with
/// none by its field (ADR 1405, ADR 1394). The element's `/T` first, because Table 355 makes it
/// "a text string representing it in human-readable form" and it is stated on the element
/// itself; then the field, because §14.9.3 makes `/TU` the name "used in place of the actual
/// field name when an interactive PDF processor identifies the field in a user-interface", and
/// a node on this bus is such a place. Then the annotation's `/Contents`, because §14.9.3
/// makes it the annotation's description: "For annotation types that normally display text,
/// the Contents entry of the annotation dictionary shall be used as the source for an
/// alternate description. For annotation types that do not display text, a Contents entry may
/// be included to specify an alternate description." It comes after the field, whose name
/// §14.9.3 makes what an interface identifies a field by, and is read for every subtype
/// because the second sentence lets any annotation state one. None of these replaces
/// anything below the element: a title names a section and its children still say what is in
/// it.
///
/// A name taken from elsewhere is in the element's language: the runs were the spoken text's.
fn named(
    phrase: Option<String>,
    title: Option<String>,
    objects: &[ObjectId],
    own: &[(usize, usize)],
    page: &Readback<'_>,
    language: Option<&str>,
) -> (String, Vec<(usize, String)>, bool) {
    let substituted = phrase.is_some();
    let (name, languages) = match phrase {
        Some(phrase) => (phrase, Vec::new()),
        None => spoken(page.indexed, own, language),
    };
    let unnamed = name.trim().is_empty() && !substituted;
    let titled = unnamed && title.is_some();
    // The title is counted already, where the element was gathered.
    if titled {
        return (title.unwrap_or_default(), Vec::new(), true);
    }
    if unnamed
        && let Some(other) =
            named_by_what_it_references(objects, page).and_then(|other| page.stated.words(other))
    {
        return (other, Vec::new(), false);
    }
    (name, languages, titled)
}

/// Turns a gathered element into what crosses the boundary.
pub(crate) fn finish(
    gathered: Gathered,
    parent: Option<usize>,
    page: &Readback<'_>,
    quads: impl Fn(usize, usize) -> Vec<[f32; 8]>,
    lines: impl Fn(&[(usize, usize)], Option<&str>) -> Vec<TextLine>,
    place: impl Fn([f32; 4]) -> Option<[f32; 4]>,
    mark: impl Fn([f32; 4]) -> Option<[f32; 4]>,
) -> AccessibilityNode {
    let substituted = gathered.phrase.is_some();
    let own = ranges(page, &gathered.own);
    let language = referenced_language(&gathered.objects, page.languages)
        .and_then(|tag| page.stated.name(tag))
        .or(gathered.language)
        .filter(|tag| !tag.is_empty());
    let (name, name_languages, titled) = named(
        gathered.phrase,
        gathered.title,
        &gathered.objects,
        &own,
        page,
        language.as_deref(),
    );
    // Nothing to move a caret through where the element has said what to say instead of its
    // content: see `AccessibilityNode::lines`.
    let (caret, interleaving) = if substituted {
        (Vec::new(), Vec::new())
    } else {
        interleaved_lines(page, &gathered.own, &gathered.children_after, &|ranges| {
            lines(ranges, language.as_deref())
        })
    };
    let mut all = Vec::new();
    // A place has no reading order, so the shapes stand in the order the page drew them.
    let mut covered = ranges(page, &gathered.items);
    covered.sort_unstable();
    for (start, end) in covered {
        all.extend(quads(start, end));
    }
    // Table 379's rectangle first, then §12.5.2's: see `AccessibilityNode::bounds` for why that
    // order and not the other.
    let stated = gathered
        .bounds
        .or_else(|| referenced_rectangle(&gathered.objects, page.places));
    // The one widget this element is ([`one_widget_each`]), whose control, flags, value and
    // action the node states: four facts of one field.
    let widget = gathered
        .objects
        .iter()
        .copied()
        .find(|object| page.fields.holds(*object));
    let field = widget
        .and_then(|widget| page.fields.widget(widget))
        .map(|(field, _)| field);
    let value = field.and_then(|field| page.fields.value(field));
    // That widget, else the first of this element's own references that names an annotation this
    // page lists: see `AccessibilityNode::annotation` for why one rather than the union `bounds`
    // takes.
    let annotation = widget.or_else(|| {
        gathered
            .objects
            .iter()
            .find(|object| page.places.contains_key(*object))
            .copied()
    });
    AccessibilityNode {
        parent,
        role: gathered.role,
        standard: gathered.standard,
        name,
        titled,
        substituted,
        language,
        name_languages,
        quads: all,
        header_scope: gathered.header_scope,
        cell: gathered.cell,
        summary: gathered.summary,
        short: gathered.short,
        bounds: stated.and_then(&place),
        // The same mapping the content rectangle takes, because §14.8.5.4.5 derives this one from
        // that one and both are stated in default user space.
        allocation: gathered.allocation.and_then(&place),
        artifact: gathered.artifact,
        print_field: gathered.print_field,
        control: widget.and_then(|widget| page.fields.control(widget)),
        field_flags: field.map_or_default(|field| page.fields.flags(field)),
        // Where its layout placed any (ADR 1501).
        value_lines: value
            .as_ref()
            .filter(|value| !value.text.is_empty())
            .zip(widget)
            .and_then(|(value, widget)| {
                Some(value_lines(&value.text, &(page.glyphs)(widget)?, &place))
            })
            .unwrap_or_default(),
        value,
        annotation,
        annotation_place: annotation
            .and_then(|object| {
                page.narrowed
                    .get(&object)
                    .or_else(|| page.places.get(&object))
            })
            .copied()
            .and_then(&place),
        link_target: annotation
            .and_then(|object| page.leads.get(&object).cloned())
            .and_then(|target| page.stated.target(target)),
        headers: gathered.headers,
        continues_a_list: gathered.continues_a_list,
        continued_from: gathered.continued_from,
        lines: caret,
        interleaving,
        drawn: marked_extent(page, &gathered.items).and_then(mark),
        enclosed_a_refusal: enclosed_a_refusal(page, &gathered.items),
        decoration: gathered.inline.decoration,
        decoration_colour: gathered.inline.colour,
        position: gathered.inline.position,
        alignment: gathered.inline.alignment,
        background: gathered.inline.background,
    }
}

/// An element's own lines, and how many of them precede each of its child elements.
///
/// §14.8.2.5 makes logical order the depth-first traversal of the structure tree, and an
/// element's `/K` may name its own content items and child elements in any mix — so the own
/// sequences are cut where each child stands ([`Gathered::children_after`]) and each stretch is laid into lines of its
/// own. A line of the page that holds content from both sides of a child is therefore two lines
/// here, which is the price of a caret reading in the order the file states.
///
/// Where no child stands inside the own sequences — the ordinary case, a `P` of text or a `Sect`
/// of elements — this is one stretch and the lines are exactly the element's own.
fn interleaved_lines(
    page: &Readback<'_>,
    own: &[ContentItem],
    children_after: &[usize],
    lines: &impl Fn(&[(usize, usize)]) -> Vec<TextLine>,
) -> (Vec<TextLine>, Vec<usize>) {
    let mut out = Vec::new();
    let mut interleaving = Vec::with_capacity(children_after.len());
    let mut from = 0;
    for &cut in children_after {
        // The walk visits `/K` in order, so the cuts never go backwards; the clamp keeps a
        // stretch well formed whatever a later change to the walk does.
        let cut = cut.clamp(from, own.len());
        if cut > from
            && let Some(stretch) = own.get(from..cut)
        {
            out.extend(lines(&ranges(page, stretch)));
        }
        from = cut;
        interleaving.push(out.len());
    }
    if let Some(rest) = own.get(from..)
        && !rest.is_empty()
    {
        out.extend(lines(&ranges(page, rest)));
    }
    (out, interleaving)
}

/// A field's value as [`AccessibilityNode::value_lines`] states it: one [`TextLine`] per line of
/// the layout, each character the glyph §12.7.4.3 placed and the bytes of `text` it shows.
///
/// `place` takes a rectangle in default user space to the device pixels the rest of the node is
/// in. A glyph is left out, with its text, where it shows no whole characters of `text` or has no
/// place on the page, so every line keeps [`TextLine`]'s invariant: its text is exactly its
/// characters' bytes, in order.
pub(crate) fn value_lines(
    text: &str,
    glyphs: &[pdf_model::view::FieldGlyph],
    place: impl Fn([f32; 4]) -> Option<[f32; 4]>,
) -> Vec<TextLine> {
    let mut lines: Vec<(usize, TextLine)> = Vec::new();
    for glyph in glyphs {
        let Some(shown) = text
            .get(glyph.bytes.clone())
            .filter(|shown| !shown.is_empty())
        else {
            continue;
        };
        let Some(bounds) = quad_bounds(&[glyph.quad]).and_then(&place) else {
            continue;
        };
        let character = Character {
            bytes: shown.len(),
            bounds,
        };
        match lines.last_mut() {
            Some((line, so_far)) if *line == glyph.line => {
                so_far.text.push_str(shown);
                so_far.characters.push(character);
            }
            _ => lines.push((
                glyph.line,
                TextLine {
                    text: shown.to_owned(),
                    characters: vec![character],
                    // A field's value is one text string, in the language of its element or
                    // widget: nothing in §12.7.4.3's layout states a change inside it.
                    languages: Vec::new(),
                },
            )),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

/// Where each element of one page's answer is, in the device pixels [`AccessibilityNode::quads`]
/// are in — §14.8.3.3's content rectangle, assembled from the four things that can state it.
///
/// # Why this is one function and not each consumer's own arithmetic
///
/// [`AccessibilityNode`] carries the *facts* apart — the glyphs, the marks, the producer's
/// rectangle — because they are different kinds of fact and a consumer that merged them could no
/// longer tell which it had. But "where is this element" has one answer, and it was being composed
/// twice: once in `viewer_accessibility::tree`, which is what a screen reader is told, and once in
/// `viewer-core`'s own accessibility census, which is what says whether that is any good. Two
/// copies of a precedence is how an instrument comes to price a program it is not measuring.
///
/// # The order, and which clause each step is
///
/// 1. **What the page drew inside the element**, which is §14.8.3.3's own definition: the content
///    rectangle "shall be derived from the shape of the enclosed content". §14.8.5.4.5 divides that
///    derivation by structure type, and two of its five cases are the two halves this program
///    measures — an inline element containing text has a rectangle set by the line height and "the
///    widths of the contained characters", which is what [`AccessibilityNode::quads`] are, and one
///    containing an illustration or a table has "the bounding box of all graphics objects in the
///    content", which is [`AccessibilityNode::drawn`]. **The union where an element has both**,
///    because the clause's fifth case is exactly that element: "\[f]or an ILSE that contains a
///    mixture of elements, the height of the content rectangle shall be determined by … finding the
///    extreme top and bottom for all elements". A `Figure` holding a caption *and* a picture has
///    text quadrilaterals covering the caption alone, and answering with those would point a
///    magnifier at half the figure.
/// 2. **What the document says**, which is [`AccessibilityNode::bounds`]: Table 379's `/BBox`, then
///    §12.5.2's annotation rectangle. Measured before stated, which is ADR 0301's argument as ADR
///    0486 amended it — a rectangle a producer wrote is a claim about a layout this program has
///    already carried out, and `doc/PDF20_AN001-BPC.pdf` states `[-32768 -32768 32767 32767]` for a
///    badge the page draws five pixels square.
/// 3. **What the element encloses.** §14.8.5.4.5 derives a container's own rectangle from the
///    elements inside it — "the height of the content rectangle shall be the sum of the heights of
///    all BLSEs it contains, plus any additional spacing adjustments between these elements" for a
///    block-level element, and the extremes of the child objects for an
///    inline one — so a `TD` whose only content is a widget annotation, or a `Div` around a `Figure`
///    that states a `/BBox`, has a place even though nothing it holds directly marked the page.
///    The spacing adjustments in that sentence are [`AccessibilityNode::allocation`], which is why
///    a child contributes both of its rectangles to the element above it.
///    Asked last, so that an element's own content and its own producer's statement both outrank a
///    derivation from below.
///
/// `None` where none of the three answers: an element enclosing nothing that was drawn, stated or
/// placed. No clause derives a rectangle from nothing, and inventing one would turn "this element's
/// content marked nothing" into a place.
///
/// # The shape of the walk
///
/// One reverse pass. [`AccessibilityNode::parent`] is an index into this same slice and the answer
/// is built by a walk that pushes an element before its descendants, so a single sweep from the end
/// finishes every child before the element enclosing it. An answer whose order did not have that
/// property would lose a contribution rather than mis-place one, which is the direction to fail in.
#[must_use]
pub fn places(nodes: &[AccessibilityNode]) -> Vec<Option<[f32; 4]>> {
    let mut enclosed: Vec<Option<[f32; 4]>> = vec![None; nodes.len()];
    let mut answer: Vec<Option<[f32; 4]>> = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate().rev() {
        let mut own = quad_bounds(&node.quads);
        union_into(&mut own, node.drawn);
        let place = own
            .or(node.bounds)
            .or_else(|| enclosed.get(index).copied().flatten());
        if let Some(slot) = answer.get_mut(index) {
            *slot = place;
        }
        if let Some(above) = node.parent.and_then(|parent| enclosed.get_mut(parent)) {
            union_into(above, place);
            // §14.8.5.4.5 gives a block-level container "the sum of the heights of all BLSEs it
            // contains, plus any additional spacing adjustments between these elements", and the
            // spacing in that sentence is the child's allocation rectangle. Unioned *beside* the
            // child's place rather than instead of it: the allocation is derived from the stated
            // content rectangle and the place may have been measured, and this rectangle is a
            // bound in the direction the rest of it errs in.
            union_into(above, node.allocation);
        }
    }
    // §14.8.5.4.5's fourth step, after the three above rather than among them: a cell's rectangle
    // is its row's and its column's, and neither is knowable until every cell of the table has
    // one. **It moves nothing above it.** Each adjusted rectangle is built out of intervals the
    // cells themselves contributed, so it lies inside the bounding rectangle of the cells the
    // enclosing `TR` and `Table` have already been given, and re-running the pass above would
    // union the same numbers a second time.
    equalise_table_cells(nodes, &mut answer);
    answer
}

/// §14.8.5.4.5's row and column adjustment, applied to each table of one page in turn.
///
/// > The cell's height shall be adjusted to equal the maximum height of any cell in its row; its
/// > width shall be adjusted to the maximum width of any cell in its column.
///
/// The arithmetic is [`pdf_model::structure::table_cell_rectangles`], where the clause's
/// derivation and this program's one departure from its wording are written down; this is the
/// grouping it needs, which is [`AccessibilityNode::cell`]'s table.
///
/// The writing mode is the table's first cell's. Table 378 makes `/WritingMode` inheritable and a
/// table's cells take it from the table, so the eight names are one answer per table in every
/// document that states one at all; a file that gave two cells of one table different modes has
/// said something the layout model has no meaning for, and asking each cell separately would
/// equalise two rows along two different axes.
fn equalise_table_cells(nodes: &[AccessibilityNode], answer: &mut [Option<[f32; 4]>]) {
    let mut tables: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        if let Some(cell) = node.cell {
            tables.entry(cell.table).or_default().push(index);
        }
    }
    for members in tables.into_values() {
        let cells: Vec<(CellPlacement, Option<[f32; 4]>)> = members
            .iter()
            .filter_map(|index| {
                let place = nodes.get(*index)?.cell?.place;
                Some((place, answer.get(*index).copied().flatten()))
            })
            .collect();
        let Some(progression) = members
            .first()
            .and_then(|first| nodes.get(*first))
            .and_then(|node| node.cell)
            .map(|cell| cell.progression)
        else {
            continue;
        };
        for (index, rect) in members
            .iter()
            .zip(table_cell_rectangles(&cells, progression))
        {
            if let Some(slot) = answer.get_mut(*index) {
                *slot = rect;
            }
        }
    }
}

/// The smallest axis-aligned rectangle covering an element's quadrilaterals.
///
/// A quadrilateral rather than a rectangle is what [`AccessibilityNode::quads`] carries, because a
/// page's own space may be rotated or sheared; a place is one rectangle, so this is the loss taken
/// to get there. `None` where the element drew no text.
fn quad_bounds(quads: &[[f32; 8]]) -> Option<[f32; 4]> {
    let mut union: Option<[f32; 4]> = None;
    for quad in quads {
        for corner in quad.as_chunks::<2>().0 {
            let (Some(&x), Some(&y)) = (corner.first(), corner.get(1)) else {
                continue;
            };
            union_into(&mut union, Some([x, y, x, y]));
        }
    }
    union
}

/// Unions `rect` into `into`, which is the whole of the arithmetic above.
fn union_into(into: &mut Option<[f32; 4]>, rect: Option<[f32; 4]>) {
    let Some(rect) = rect else {
        return;
    };
    *into = Some(match *into {
        None => rect,
        Some(so_far) => [
            so_far[0].min(rect[0]),
            so_far[1].min(rect[1]),
            so_far[2].max(rect[2]),
            so_far[3].max(rect[3]),
        ],
    });
}

/// Whether any of an element's sequences enclosed content this program refused to draw.
///
/// The element's own identifiers **and its descendants'**, which is [`Gathered::items`] and is
/// the same enclosure [`marked_extent`] takes: an element's content is everything it encloses,
/// so a refusal below it is a refusal inside it.
fn enclosed_a_refusal(page: &Readback<'_>, items: &[ContentItem]) -> bool {
    items
        .iter()
        .flat_map(|item| item.drawn(page.indexed))
        .any(|drawn| drawn.refused)
}

/// §14.8.3.3's content rectangle for one element: the union of what its sequences drew.
///
/// The element's own identifiers **and its descendants'**, which is what `Gathered::items` holds
/// and for the reason stated there: an element's place is everything it encloses.
///
/// `None` where none of them marked the page. That is the honest answer and not a gap — a sequence
/// a producer opened around no operator, or one whose every command a clip excluded, has drawn
/// nothing anywhere, and a rectangle standing in for it would be this program inventing a place.
fn marked_extent(page: &Readback<'_>, items: &[ContentItem]) -> Option<[f32; 4]> {
    let mut union: Option<[f32; 4]> = None;
    for rect in items
        .iter()
        .flat_map(|item| item.drawn(page.indexed))
        .filter_map(|drawn| drawn.extent)
    {
        union = Some(match union {
            None => rect,
            Some(so_far) => [
                so_far[0].min(rect[0]),
                so_far[1].min(rect[1]),
                so_far[2].max(rect[2]),
                so_far[3].max(rect[3]),
            ],
        });
    }
    union
}

/// Table 166's `/Lang` on the annotation an element's own object reference names.
///
/// §14.9.2.3 orders the language specifications *within* the structure hierarchy, and an annotation
/// is not one of the three carriers it orders. ISO 32000-2 §12.5.2, Table 166, states the entry's
/// own reach instead:
///
/// > A language identifier overriding the document's language identifier to specify the natural
/// > language for all text in the annotation except where overridden by other explicit language
/// > specifications
///
/// An element whose content item is §14.7.5.3's object reference to an annotation carries that
/// annotation's text and no other, so "all text in the annotation" is all the text this node has —
/// and the annotation is the innermost thing that stated a language, which is the ordering
/// §14.9.2.3 gives every specification it *does* name. So this wins over the element's own `/Lang`
/// and over the ancestor it inherited, and an annotation stating none leaves that hierarchy alone.
///
/// **The honest limit, named rather than left to be discovered**: Table 368's `Annot` "\[e]ncloses
/// one or more PDF annotations and associated content, if any", so an element may carry page text
/// beside the annotation — and a node has one language while the clause states no split. The
/// annotation's is taken, because the element that names an annotation at all is describing that
/// annotation.
///
/// `None` where the element names no object, and where none of the objects it names is an
/// annotation of this page that states a `/Lang` — which is nearly every element.
fn referenced_language(
    objects: &[ObjectId],
    languages: &BTreeMap<ObjectId, String>,
) -> Option<String> {
    objects
        .iter()
        .find_map(|object| languages.get(object))
        .cloned()
}

/// The rectangle §12.5.2 gives the annotations an element's own object references name.
///
/// The union where there is more than one, because Table 368 permits it — an `Annot` element
/// referencing several requires only that "they shall be of the same annotation type" — and a
/// magnifier pointed at one of several would be pointed at the wrong one as often as not.
///
/// `None` where the element names no object, and where none of the objects it names is an
/// annotation of this page: an `XObject` reference is the clause's other case and has no rectangle
/// of its own, which [`pdf_model::structure::annotation_rectangles`] states.
fn referenced_rectangle(
    objects: &[ObjectId],
    places: &BTreeMap<ObjectId, [f32; 4]>,
) -> Option<[f32; 4]> {
    let mut union: Option<[f32; 4]> = None;
    for rect in objects.iter().filter_map(|object| places.get(object)) {
        union = Some(match union {
            None => *rect,
            Some(so_far) => [
                so_far[0].min(rect[0]),
                so_far[1].min(rect[1]),
                so_far[2].max(rect[2]),
                so_far[3].max(rect[3]),
            ],
        });
    }
    union
}

#[cfg(test)]
mod tests {
    use super::{AccessibilityNode, BlockProgression, CellPlacement, TableCell, places};

    /// One element with nothing on it, to be given the one fact each case is about.
    fn element(parent: Option<usize>) -> AccessibilityNode {
        AccessibilityNode {
            parent,
            role: "P".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Paragraph),
            name: String::new(),
            titled: false,
            substituted: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: crate::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            lines: Vec::new(),
            interleaving: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        }
    }

    /// The reach Table 380 gives an element of standard type `kind` stating `stated`, below `at`.
    fn entered(
        at: super::Inline,
        kind: &pdf_model::structure::StandardType,
        stated: super::InlineStatements,
    ) -> super::Inline {
        at.enter(Some(kind), stated)
    }

    /// §14.8.5.4.3's `/TextAlign`: "inheritable", and it "applies only to BLSEs containing text" —
    /// so a paragraph takes its section's alignment, a span's own statement is passed over while
    /// its paragraph's reaches its text, and the start edge is the side the writing mode names
    /// (ADR 3191).
    #[test]
    fn an_alignment_reaches_the_text_of_the_blocks_below_and_a_span_cannot_state_one() {
        use super::LineAlignment;
        use pdf_model::structure::{StandardType, TextAlign, WritingMode};
        let horizontal = || WritingMode::LrTb;
        let section = entered(
            super::Inline::default(),
            &StandardType::Section,
            super::InlineStatements::default(),
        )
        .aligned(Some(TextAlign::Center), horizontal);
        let paragraph = entered(
            section,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        )
        .aligned(None, horizontal);
        assert_eq!(paragraph.alignment, Some(LineAlignment::Center));
        let span = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements::default(),
        )
        .aligned(Some(TextAlign::End), horizontal);
        assert_eq!(
            span.alignment,
            Some(LineAlignment::Center),
            "an inline element's statement applies to nothing"
        );
        let control = entered(
            paragraph,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        )
        .aligned(Some(TextAlign::End), horizontal);
        assert_eq!(
            control.alignment,
            Some(LineAlignment::Right),
            "the control: a block's own statement is taken"
        );
        assert_eq!(
            LineAlignment::of(TextAlign::Start, WritingMode::RlTb),
            Some(LineAlignment::Right)
        );
        assert_eq!(LineAlignment::of(TextAlign::Start, WritingMode::TbRl), None);
        assert_eq!(
            LineAlignment::of(TextAlign::Justify, WritingMode::TbRl),
            Some(LineAlignment::Justify)
        );
        assert_eq!(
            super::Inline::default().alignment,
            None,
            "nothing stated is not the cell's Start"
        );
    }

    /// Table 378's `/BackgroundColor` is "not inheritable", and an element stating none "shall be
    /// treated as if its background were transparent": a paragraph in a coloured cell is read on
    /// the cell's colour, an element's own statement replaces it, and nothing stated is no colour
    /// (ADR 3278).
    #[test]
    fn a_background_shows_through_the_elements_inside_until_one_states_its_own() {
        use pdf_model::structure::StandardType;
        let cell = entered(
            super::Inline::default(),
            &StandardType::TableData,
            super::InlineStatements::default(),
        )
        .backed(Some([1.0, 1.0, 0.0]));
        let paragraph = entered(
            cell,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        )
        .backed(None);
        assert_eq!(paragraph.background, Some([1.0, 1.0, 0.0]));
        let marked = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements::default(),
        )
        .backed(Some([0.0, 0.0, 1.0]));
        assert_eq!(
            marked.background,
            Some([0.0, 0.0, 1.0]),
            "the control: an element's own fill is what lies behind its text"
        );
        assert_eq!(
            super::Inline::default().backed(None).background,
            None,
            "nothing stated is no colour"
        );
    }

    /// Table 380's `/TextDecorationType`: "inheritable only for directly nested ILSEs", and it
    /// "shall not apply to nested BLSEs" — so a span inside an underlined paragraph is underlined
    /// and a paragraph inside an underlined one is not.
    #[test]
    fn a_decoration_reaches_the_inline_elements_inside_and_stops_at_a_block() {
        use pdf_model::structure::{StandardType, TextDecoration};
        let paragraph = entered(
            super::Inline::default(),
            &StandardType::Paragraph,
            super::InlineStatements {
                decoration: Some(TextDecoration::Underline),
                ..Default::default()
            },
        );
        assert_eq!(paragraph.decoration, TextDecoration::Underline);
        let span = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements::default(),
        );
        assert_eq!(span.decoration, TextDecoration::Underline);
        let inner = entered(
            span,
            &StandardType::Emphasis,
            super::InlineStatements::default(),
        );
        assert_eq!(
            inner.decoration,
            TextDecoration::Underline,
            "nested ILSEs, if any"
        );
        let block = entered(
            paragraph,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        );
        assert_eq!(block.decoration, TextDecoration::None);
        let cancelled = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements {
                decoration: Some(TextDecoration::None),
                ..Default::default()
            },
        );
        assert_eq!(cancelled.decoration, TextDecoration::None);
    }

    /// `/BaselineShift`: "\[t]he shift shall apply to the element, its content, and all of its
    /// descendants", and a child's is "measured relative to the shifted baseline" of its parent —
    /// so a raised span's child is raised too, a child that shifts back down is on the line
    /// again, and a block's own shift raises nothing above its line (ADR 2384).
    #[test]
    fn a_baseline_shift_is_summed_along_the_inline_chain_and_read_by_its_sign() {
        use pdf_model::structure::{StandardType, TextPosition};
        let shifted = |by: f32| super::InlineStatements {
            baseline_shift: Some(by),
            ..Default::default()
        };
        let paragraph = entered(
            super::Inline::default(),
            &StandardType::Paragraph,
            shifted(4.0),
        );
        assert_eq!(
            paragraph.position,
            TextPosition::Normal,
            "a block's own shift"
        );
        let raised = entered(paragraph, &StandardType::Span, shifted(3.0));
        assert_eq!(raised.position, TextPosition::Sup);
        let carried = entered(
            raised,
            &StandardType::Span,
            super::InlineStatements::default(),
        );
        assert_eq!(carried.position, TextPosition::Sup);
        let returned = entered(raised, &StandardType::Span, shifted(-3.0));
        assert_eq!(returned.position, TextPosition::Normal);
        let lowered = entered(paragraph, &StandardType::Span, shifted(-2.0));
        assert_eq!(lowered.position, TextPosition::Sub);
        let reset = entered(
            raised,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        );
        assert_eq!(
            reset.position,
            TextPosition::Normal,
            "a nested block starts a line"
        );
        // §14.8.5.4.6: an inline figure's shift is where its after edge sits, and the text drawn
        // inside it — an inline formula's, say — is no subscript.
        let figure = entered(paragraph, &StandardType::Figure, shifted(-8.0));
        assert_eq!(figure.position, TextPosition::Normal);
        let inside = entered(
            figure,
            &StandardType::Span,
            super::InlineStatements::default(),
        );
        assert_eq!(inside.position, TextPosition::Normal);
    }

    /// `/TextPosition` names the position a shift only measures, so the element's own name
    /// outranks its own shift; and the nearest statement wins, so an element's own shift
    /// outranks a name it inherited (ADR 2384).
    #[test]
    fn the_nearest_statement_of_a_position_wins() {
        use pdf_model::structure::{StandardType, TextPosition};
        let paragraph = entered(
            super::Inline::default(),
            &StandardType::Paragraph,
            super::InlineStatements {
                position: Some(TextPosition::Sub),
                ..Default::default()
            },
        );
        assert_eq!(paragraph.position, TextPosition::Sub);
        let named = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements {
                position: Some(TextPosition::Normal),
                baseline_shift: Some(5.0),
                ..Default::default()
            },
        );
        assert_eq!(named.position, TextPosition::Normal);
        let shifted = entered(
            paragraph,
            &StandardType::Span,
            super::InlineStatements {
                baseline_shift: Some(5.0),
                ..Default::default()
            },
        );
        assert_eq!(shifted.position, TextPosition::Sup);
        let inherited = entered(
            paragraph,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        );
        assert_eq!(
            inherited.position,
            TextPosition::Sub,
            "TextPosition is inheritable"
        );
    }

    /// `/TextDecorationColor` is "(Optional; inheritable)" with no narrowing, so it reaches a
    /// nested block that the decoration itself does not.
    #[test]
    fn a_decoration_colour_is_inherited_by_every_descendant() {
        use pdf_model::structure::StandardType;
        let division = entered(
            super::Inline::default(),
            &StandardType::Division,
            super::InlineStatements {
                decoration_colour: Some([1.0, 0.0, 0.0]),
                ..Default::default()
            },
        );
        let paragraph = entered(
            division,
            &StandardType::Paragraph,
            super::InlineStatements::default(),
        );
        assert_eq!(paragraph.colour, Some([1.0, 0.0, 0.0]));
    }

    /// §14.8.5.4.5's mixed element: the marks reach past the text and both are the content.
    ///
    /// "[F]or an ILSE that contains a mixture of elements, the height of the content rectangle
    /// shall be determined by … finding the extreme top and bottom for all elements" — so a
    /// `Figure` whose caption is the only text does not have the caption for a place.
    #[test]
    fn an_element_with_text_and_a_picture_is_placed_over_both() {
        let mut caption = element(None);
        caption.quads = vec![[10.0, 90.0, 50.0, 90.0, 50.0, 100.0, 10.0, 100.0]];
        caption.drawn = Some([10.0, 10.0, 60.0, 100.0]);
        assert_eq!(places(&[caption]), vec![Some([10.0, 10.0, 60.0, 100.0])]);
    }

    /// And the union is a union rather than a preference: a glyph box outside the marks stays in.
    #[test]
    fn the_text_is_not_lost_where_the_marks_are_narrower() {
        let mut line = element(None);
        line.quads = vec![[0.0, 0.0, 40.0, 0.0, 40.0, 12.0, 0.0, 12.0]];
        // Ink inside the advance box, which is where a line of text without ascenders sits.
        line.drawn = Some([1.0, 3.0, 38.0, 9.0]);
        assert_eq!(places(&[line]), vec![Some([0.0, 0.0, 40.0, 12.0])]);
    }

    /// §14.8.5.4.5's derivation of a container's rectangle from the elements it contains.
    ///
    /// The `TD` and the `TR` above it mark nothing; the `Form` inside them is placed by §12.5.2's
    /// annotation rectangle, and that is what a magnifier is pointed at for all three.
    #[test]
    fn a_container_that_marked_nothing_is_placed_by_what_it_encloses() {
        let row = element(None);
        let cell = element(Some(0));
        let mut widget = element(Some(1));
        widget.role = "Form".to_owned();
        widget.standard = Ok(pdf_model::structure::StandardType::Form);
        widget.bounds = Some([20.0, 30.0, 120.0, 50.0]);
        assert_eq!(
            places(&[row, cell, widget]),
            vec![
                Some([20.0, 30.0, 120.0, 50.0]),
                Some([20.0, 30.0, 120.0, 50.0]),
                Some([20.0, 30.0, 120.0, 50.0]),
            ]
        );
    }

    /// An element's own content outranks what it encloses, which is the order the routes are in.
    #[test]
    fn an_element_with_its_own_marks_keeps_them() {
        let mut section = element(None);
        section.drawn = Some([0.0, 0.0, 10.0, 10.0]);
        let mut figure = element(Some(0));
        figure.bounds = Some([-100.0, -100.0, 500.0, 500.0]);
        let answered = places(&[section, figure]);
        assert_eq!(
            answered.first().copied().flatten(),
            Some([0.0, 0.0, 10.0, 10.0])
        );
    }

    /// And an element enclosing nothing that was placed has no place, which is an answer.
    #[test]
    fn an_element_that_encloses_nothing_placed_has_no_place() {
        let outer = element(None);
        let inner = element(Some(0));
        assert_eq!(places(&[outer, inner]), vec![None, None]);
    }

    /// §14.8.5.4.5's container takes its children's *allocation* rectangles, spacing and all.
    ///
    /// "[T]he height of the content rectangle shall be the sum of the heights of all BLSEs it
    /// contains, plus any additional spacing adjustments between these elements" — so a `Div`
    /// around two paragraphs that each leave room above themselves is taller than the two
    /// paragraphs are. The container states nothing of its own, which is the population this
    /// route exists for.
    ///
    /// The child's own place is unioned beside its allocation rather than replaced by it: the
    /// allocation is derived from the stated rectangle and the place may have been measured, and
    /// this rectangle is a bound in the direction the rest of it errs in. The second paragraph is
    /// what shows it — its marks reach below the rectangle its producer stated.
    #[test]
    fn a_container_takes_the_spacing_its_children_reserved() {
        let container = element(None);
        let mut first = element(Some(0));
        first.bounds = Some([20.0, 40.0, 80.0, 60.0]);
        first.allocation = Some([20.0, 34.0, 80.0, 66.0]);
        let mut second = element(Some(0));
        second.bounds = Some([20.0, 10.0, 80.0, 30.0]);
        second.allocation = Some([20.0, 4.0, 80.0, 30.0]);
        second.drawn = Some([20.0, 0.0, 80.0, 30.0]);
        let answered = places(&[container, first, second]);
        assert_eq!(
            answered.first().copied().flatten(),
            Some([20.0, 0.0, 80.0, 66.0]),
            "the first child's reserved space above it, and the second's marks below its own"
        );
    }

    /// §14.8.5.4.5's row and column adjustment, reaching a cell that marked nothing.
    ///
    /// Three cells of one table drew something and the fourth drew nothing at all. The clause
    /// makes the fourth's height its row's and its width its column's, so it has a place although
    /// none of its own three routes answered — and the two that did draw grow to the bands their
    /// neighbours set. **The control is the same page with the grid withheld**: a host given no
    /// [`AccessibilityNode::cell`] gets each cell's own marks back, which is what says the grid
    /// and not the arithmetic is doing this (trap 13).
    #[test]
    fn a_table_cell_takes_its_rows_height_and_its_columns_width() {
        let mut nodes = Vec::new();
        for (row, column, drawn) in [
            (0, 0, Some([0.0, 0.0, 40.0, 10.0])),
            (0, 1, Some([50.0, 0.0, 90.0, 30.0])),
            (1, 0, Some([0.0, 40.0, 30.0, 60.0])),
            (1, 1, None),
        ] {
            let mut cell = element(None);
            cell.role = "TD".to_owned();
            cell.standard = Ok(pdf_model::structure::StandardType::TableData);
            cell.drawn = drawn;
            cell.cell = Some(TableCell {
                table: 0,
                place: CellPlacement {
                    row,
                    column,
                    row_span: 1,
                    column_span: 1,
                },
                progression: BlockProgression::TopToBottom,
            });
            nodes.push(cell);
        }

        assert_eq!(
            places(&nodes),
            vec![
                Some([0.0, 0.0, 40.0, 30.0]),
                Some([50.0, 0.0, 90.0, 30.0]),
                Some([0.0, 40.0, 40.0, 60.0]),
                Some([50.0, 40.0, 90.0, 60.0]),
            ],
            "each cell is its row's band by its column's, the empty one included"
        );

        let withheld: Vec<AccessibilityNode> = nodes
            .iter()
            .map(|node| AccessibilityNode {
                cell: None,
                ..node.clone()
            })
            .collect();
        assert_eq!(
            places(&withheld),
            vec![
                Some([0.0, 0.0, 40.0, 10.0]),
                Some([50.0, 0.0, 90.0, 30.0]),
                Some([0.0, 40.0, 30.0, 60.0]),
                None,
            ],
            "with no grid there is nothing to equalise, and the empty cell has no place at all"
        );
    }
}
