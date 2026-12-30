//! What a screen reader is told, counted over every document this project holds (ADR 0342).
//!
//! ADR 0323's third instrument, and the one whose shape is a **ratchet** rather than a verdict:
//! no other implementation puts a comparable tree on AT-SPI, so there is nobody to disagree with
//! us and this design does not pretend otherwise. A count that cannot fall is weaker than a judge;
//! saying so plainly is the design, and what makes the counts worth having is that each names a
//! defect *class* rather than decorating a total.
//!
//! # The first count, and why it is first
//!
//! **Pages that answer at all.** A page of a tagged document answering
//! [`Query::AccessibilityTree`] with an empty list gives exactly the answer an *untagged* page
//! gives — so a screen reader would be told a thousand-page tagged document says nothing about
//! itself, and no other count, report or gate can see it (ADR 0325). Two residues of that defect
//! are recorded in `doc/todo/31` without a number beside either. This is the number.
//!
//! An empty answer is therefore classified rather than counted, and §14.7.5.4's structural parent
//! tree is what classifies it:
//!
//! - **the file names elements for the page and the answer is empty** — a page that should answer
//!   and does not, which is the defect class this census exists to make visible;
//! - **§14.7.5.4 named no elements for the page**, so the walk falls back to the whole document's
//!   tree — ADR 0325's first recorded residue, where an empty answer on a *large* document is the
//!   bound running out and on a small one is the tree naming nothing. Two files reach it: one
//!   states no `/StructParents` at all, and one states it and has no array under that key in the
//!   parent tree. The witness says which;
//! - **the file names no elements for the page**, which is the honest case and needs no fix.
//!
//! **The predicate is not independent of the answer, and that is stated rather than hidden**
//! (trap 8). Both sides read the same file with the same crate. What makes the comparison worth
//! making is that they read *two different statements the document makes about itself*: the
//! expectation comes from §14.7.5.4's parent tree, keyed by the page's own `/StructParents`, and
//! the answer comes from walking §14.7.2's `/K` down from the root. A file whose two chains
//! disagree is precisely what ADR 0325 was about, and a census that asked one of them twice would
//! have seen nothing.
//!
//! # The other counts
//!
//! Documents with structure, by two predicates the standard keeps apart: a `/StructTreeRoot`
//! (§14.7.2), and §14.8.1's "[a] tagged PDF document shall contain a mark information dictionary
//! … with a value of true for the Marked entry". A document may have the first without claiming
//! the second, so the two counts differ and the difference is a list rather than an error.
//! ADR 0323 measured poppler's reading of the second at 78 of the pdf.js corpus with `pdfinfo`;
//! this census computes it from the file, so the run needs no subprocess and the reference reading
//! stays one command away (`pdfinfo | grep Tagged`) rather than a dependency of the ratchet.
//!
//! Then what the tree actually carries, each a census `doc/todo/31` already names as an example
//! and this promotes to a printed count: elements reached, §14.9.3's `/Alt` (and §14.9.5's `/E`)
//! carried, elements placed by Table 379's `/BBox` or §12.5.2's `/Rect`, §14.8.4.8.3's resolved
//! header cells, §12.7.5's controls behind §14.7.5.3's object references, and the elements a
//! **caret** can move through rather than only listen to (ADR 0394). And last, the count that
//! guards a *decision* rather than a capability: an untagged page answers with the honest empty
//! tree and is never given an invented reading order (ADR 0214).
//! Beside it, what such a page *is* given: its widget annotations as controls a client can press
//! (ADR 1369); and on a tagged page, the widgets its structure left out, never one an element
//! already offers (ADR 1381).
//!
//! # The census counts reports as well as elements (ADR 0573)
//!
//! A census that counts only *elements* and not what this program **refused** leaves a refused
//! image loud in [`pdf_model::Unsupported`] and silent in this output. That is not a cosmetic
//! gap: §14.8.3.3 derives an element's rectangle from what its marked content drew, so a refused
//! image draws nothing and the elements it holds lose the only place they have — nine of
//! `issue5481.pdf`'s, deterministically, whenever `pdf-sandbox-worker` is absent, with the loss
//! counted and no cause named (ADR 0557, `doc/traps/instruments-and-reports.md` trap 16).
//!
//! So `placeless` is now printed beside two things: how many elements enclose content this
//! program refused, and — per page, with the page's own report sentence — how many elements have
//! **both** no place and a refusal inside them. `Census::placeless_and_refused` carries the
//! argument for that condition, and trap 11 is why it is the element's enclosure rather than the
//! page's report list.
//!
//! # The denominator
//!
//! Page one of every document in `doc/pdf.js/test/pdfs` and in `doc/`, and **every** page of every
//! document that states a structure tree. The specifications in `doc/` are in the population
//! deliberately: the pdf.js corpus's tagged documents are 17 pages at their largest, and the
//! defect this instrument's first count is about only appears on a document big enough for a
//! bound to run out.
//!
//! # What is asserted
//!
//! ADR 0323's rule is that an instrument's numbers enter a gate only after they have held across
//! rounds. **They have, and this is a gate** (ADR 0425): every count held across the rounds that
//! added a caret to every one of them without moving a single count (ADR 0394), so [`ratchet`]
//! puts a floor under each capability and a ceiling over each defect class. Three things were
//! asserted before it and are decisions rather than counts: no input panics (principle 1), no
//! untagged page is answered with structure it does not state (ADR 0214), and no line's characters
//! disagree with its own text.
//!
//! ```text
//! cargo test --profile gates -p viewer-core --test accessibility_census -- --ignored --nocapture
//! ```

#![expect(
    clippy::print_stdout,
    reason = "a census whose whole output is what it counted"
)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use pdf_model::Pages;
use pdf_model::structure::{Child, MarkInfo, Nonstandard, StandardNamespace, StandardType, Tree};
use pdf_syntax::{Document, Limits, SyntaxError};
use viewer_core::{
    AccessibilityNode, Answer, Command, DocumentId, PageTarget, Query, Tagging, Viewer,
};

/// The document handle every open uses; one viewer per document, so one identity suffices.
const DOCUMENT: DocumentId = DocumentId(1);

/// The viewport every answer is mapped into, in logical pixels.
///
/// It decides only where an element's quadrilaterals land, never whether there are any — but a
/// census that changed it between rounds would move the placed count with it, so it is fixed here
/// beside the counts it affects.
const VIEWPORT: (u32, u32) = (800, 1000);

/// `viewer_core::accessibility::MAX_NODES`, which is private to the crate.
///
/// Restated rather than exposed: what the census does with it is print how many answers reach it,
/// and a value that drifted below the real bound would only *over*-report, never hide one. A
/// non-zero count here is the other half of `doc/todo/31`'s truncation entry — an answer cut at
/// the bound, with nothing in [`Answer::Accessibility`] able to say it was.
const ANSWER_BOUND: usize = 8192;

/// The published passwords of the corpus's encrypted documents, read from the one table
/// (`crates/pdf-model/tests/support/corpus_passwords.rs`, ADR 1377) rather than from a list of
/// this census's own, so the denominator is ADR 0323's "what opens without a password or with the
/// corpus's known ones" and a password added there reaches this census at once.
#[path = "../../pdf-model/tests/support/corpus_passwords.rs"]
#[expect(
    dead_code,
    reason = "the references' spelling of a password is `pdf-model`'s oracle's; this census \
              hands a password to this tree alone"
)]
mod corpus_passwords;

/// How many witnesses of one class are printed before the rest are summarised.
const WITNESSES: usize = 30;

/// One census, whether of one document or of the whole population.
#[derive(Clone, Default)]
struct Census {
    /// Documents examined, and those no password on record opens.
    documents: usize,
    refused_open: Vec<(String, String)>,
    /// §14.7.2's `/StructTreeRoot`, and §14.8.1's `/MarkInfo` `/Marked`.
    with_structure: usize,
    marked: usize,
    /// Documents stating one predicate and not the other, with which way round.
    predicates_differ: Vec<(String, String)>,
    /// Pages of documents that state a structure tree, and how many answer with at least one node.
    structured_pages: usize,
    answered_pages: usize,
    /// An empty answer where §14.7.5.4's parent tree names elements for the page: the defect class.
    named_but_silent: Vec<(String, String)>,
    /// An empty answer where §14.7.5.4 named no elements for the page — ADR 0325's first residue.
    ///
    /// **Two files answer this way and the witness says which**, because
    /// [`Tree::elements_on_page`] has one `None` for both and they are different findings. Either
    /// the page states no `/StructParents`, which is Table 359's required entry missing and the
    /// residue as ADR 0325 recorded it; or the page states one and the parent tree holds no array
    /// under it, which is a file whose two halves of §14.7.5.4 do not meet. The constant that
    /// names this population keeps the first case's name because ADRs 0970, 0979 and 1005 cite it
    /// (ADR 0232 section 2), and the `why` beside each page is what tells the two apart.
    no_parent_key_silent: Vec<(String, String)>,
    /// How many of those state the key and find no array under it, which is the second of the two.
    ///
    /// A count beside the witnesses because [`WITNESSES`] caps the list: a class that holds two
    /// findings and prints thirty of them can say which each of the thirty is and still leave the
    /// split unreadable.
    parent_key_without_array: usize,
    /// An empty answer where the file names no elements for the page: the honest case.
    nothing_named: usize,
    /// Answers that reach [`ANSWER_BOUND`], which may have been cut with nothing saying so.
    at_bound: Vec<(String, String)>,
    /// What the answers carry.
    nodes: usize,
    substituted: usize,
    placed: usize,
    /// Elements placed by §14.8.3.3's content rectangle — what their own marks drew.
    ///
    /// A different route from [`Self::placed`] and counted apart from it, because the two are
    /// different kinds of fact: that one is what a *producer* wrote about an element and this is
    /// what the page turned out to draw. Their sum is not a total — an element may have both, and
    /// most of the ones that have this have neither `/BBox` nor an annotation (ADR 0486).
    derived: usize,
    /// Elements placed by **what they enclose**, and by nothing of their own.
    ///
    /// §14.8.5.4.5's third derivation (ADR 0768): a container's content rectangle comes from the
    /// elements inside it — "the sum of the
    /// heights of all BLSEs it contains" for a block-level element — so a `TD` whose only content
    /// is a widget annotation, or a `Div` around a `Figure` that states a `/BBox`, has a place
    /// although nothing it holds directly marked the page. Counted apart from the two above for
    /// their reason: it is a third kind of fact, and it is the only one of the three whose operand
    /// is another element's answer.
    ///
    /// **Printed and not ratcheted**, on `doc/todo/05`'s rule that a count enters a gate once it
    /// has held across rounds.
    contained: usize,
    /// Elements whose §14.8.5.4.5 allocation rectangle is **larger** than their content one.
    ///
    /// Table 379's `/SpaceBefore` and `/SpaceAfter` in the population that also states a `/BBox`,
    /// which is the population the derivation can reach: the clause derives this rectangle from
    /// the content rectangle, and the spacing is "measured in default user space units" where the
    /// measured content rectangle is in the viewport's pixels. So this is how many elements in the
    /// world reserved room around themselves that a container's extent now includes.
    ///
    /// **Printed and not ratcheted**, on `doc/todo/05`'s rule.
    reserving: usize,
    /// §14.8.4.8.3's table cells this page placed in a grid, and how many §14.8.5.4.5 moved.
    ///
    /// The clause makes a cell's height its row's and its width its column's, so a cell's
    /// rectangle is not a fact about that cell alone. The second number is how many cells in the
    /// world that changed the answer for, measured by asking `viewer_core::places` the same
    /// question twice — once with [`AccessibilityNode::cell`] as it is, and once with the grid
    /// withheld. A second copy of the arithmetic here would be pricing a program the hosts do not
    /// run, which is the rule the three counts above it already follow.
    ///
    /// **Printed and not ratcheted**, on `doc/todo/05`'s rule that a count enters a gate once it
    /// has held across rounds.
    cells: usize,
    equalised: usize,
    /// Cells the row and the column place and that had no place at all without them.
    ///
    /// The empty cell of a table: nothing in it marked the page, its producer stated no `/BBox`
    /// and it encloses nothing placed — and it still has a rectangle, because §14.8.5.4.5 derives
    /// one from its row's band and its column's. A subset of [`Self::equalised`].
    cells_placed: usize,
    /// §14.8.4.8.7's `Artifact` elements, and how many state Table 385's `/Type` or `/Subtype`.
    ///
    /// The denominator and the numerator of the same question, for the reason [`Self::refused`]
    /// is printed beside its share: §14.8.2.2.2 gives an artifact a form in the structure tree,
    /// and §14.8.5.8's two entries are the only thing that says *which kind* it is — an artifact
    /// has no name by design, so an element in the first count and not the second reaches a
    /// person as a container with nothing to say about itself.
    artifact_elements: usize,
    artifacts_typed: usize,
    /// Elements with no place by any of the routes, which is what a client cannot point at.
    placeless: usize,
    /// Elements enclosing content this program refused to draw (`AccessibilityNode::
    /// enclosed_a_refusal`).
    ///
    /// The denominator for the line below it, and printed for the same reason a report prints
    /// what it matched: a share is not a count and the two answer different questions.
    refused: usize,
    /// Pages carrying an element that has **no place and encloses a refusal**, with how many.
    ///
    /// # The condition, and why it is this one
    ///
    /// §14.8.3.3 derives an element's content rectangle "from the shape of the enclosed content",
    /// so an element whose enclosed content was refused has lost the one place it had — and the
    /// census could not say so, which is what let nine of `issue5481.pdf`'s elements move a
    /// ratchet while four rounds diagnosed the movement as a build directory, as staleness and as
    /// Cargo feature unification (ADR 0557, trap 16). The point of the class is that a refused
    /// image is loud in [`pdf_model::Unsupported`] and was silent here.
    ///
    /// **Trap 11 is why the condition is the element's and not the page's.** The reflex condition
    /// is *placeless on a page that reported something*, and it fires on every placeless element
    /// of a page whose report is about a font, a transparency group or an annotation somewhere
    /// else entirely — a condition the clause does not state. What §14.8.3.3 states is
    /// *enclosure*, so the refusal is attributed to the marked-content sequences the element
    /// encloses, which is what `MarkedSpan::enclosed_a_refusal` carries.
    ///
    /// **And it claims enclosure rather than cause.** An element may enclose a refusal and be
    /// placeless for an unrelated reason; what the class says is that this program refused part
    /// of what the element holds, which is the fact nobody could read off the old output.
    placeless_and_refused: Vec<(String, String)>,
    header_cells: usize,
    header_associations: usize,
    controls: usize,
    /// Elements whose content *is* an annotation, which is what a client may ask to click.
    ///
    /// §12.5.1 makes activation something a person does to an annotation, and Table 368 gives
    /// three structure types — `Link`, `Annot` and `Form` — whose content is one. This counts the
    /// elements that name one through §14.7.5.3, which is the population `viewer-accessibility`
    /// declares [`accesskit::Action::Click`] on. It is a superset of [`Self::controls`]: every
    /// widget is an annotation and most annotations are not widgets.
    annotations: usize,
    /// §14.8.5.5's continuing lists, and how many of them this answer can point at a predecessor
    /// for.
    ///
    /// **Printed and not ratcheted**, on `doc/todo/05`'s rule that a number enters a gate once it
    /// has held across rounds; it is here from the round that read Table 382's two entries, and a
    /// floor is the next round's to add if there is one to add. What makes it worth printing while
    /// the population is empty is the shape it would take if it were not: the entries are PDF 2.0's
    /// and this is the only instrument that would say so.
    continued_lists: usize,
    continuations_resolved: usize,
    /// Elements a caret can move through, the lines they cross, and the characters on them.
    ///
    /// The class this is about is an element that is *read* and cannot be *moved through*: until
    /// a text run existed, a paragraph crossed as one string and an assistive technology could
    /// speak it whole or not at all. So the count worth watching is the third one against
    /// [`Self::nodes`] — how much of what a page says has a place a caret can stand in.
    with_lines: usize,
    lines: usize,
    characters: usize,
    /// Elements whose own text crosses underlined, overlined and struck through, by Table 380's
    /// `/TextDecorationType` as `viewer_core` resolved it (ADR 2384).
    ///
    /// Counted only where the element has [`Self::with_lines`]'s runs, because the runs are where
    /// a host sets the attribute. **Printed and not ratcheted**, on `doc/todo/05`'s rule.
    decorated: [usize; 3],
    /// Elements whose own text crosses raised and lowered — Table 380's `/TextPosition`, or the
    /// sign of `/BaselineShift` summed along the inline chain (ADR 2384). Printed, not ratcheted.
    positioned: [usize; 2],
    /// The documents in which either count found an element, one entry each with that document's
    /// own counts, so that the totals are a list a reader can open.
    drawn_as: Vec<(String, String)>,
    /// Where one document's first such element is, until the document is named.
    first_drawn_as: Option<String>,
    /// An element whose own text a caret reaches and whose own text is empty, which cannot happen.
    ///
    /// Not a count but an assertion in the shape of one: [`viewer_core::TextLine`] states that its
    /// text is exactly the readback of its characters, and every consumer of the type indexes one
    /// by the other. A line breaking it would put a platform's caret arithmetic out of step with
    /// its own strings, which is the kind of defect that shows up as a screen reader reading the
    /// wrong word rather than as a crash.
    inconsistent_lines: Vec<(String, String)>,
    /// Page one of every document with no structure tree, and how many answer the honest nothing.
    untagged_pages: usize,
    untagged_honest: usize,
    /// An untagged page answered with structure — ADR 0214's decision, broken.
    invented: Vec<(String, String)>,
    /// Untagged pages whose text is published in the order the page draws it
    /// (`doc/questions/A1193`, ADR 3993), how many of those in §12.4.3's article order, and how
    /// many characters a caret can stand on across them.
    untagged_drawn: usize,
    untagged_threaded: usize,
    untagged_drawn_characters: usize,
    /// Pages of tagged documents that no structure reaches whose text is published the same way
    /// (`doc/questions/A1675`, ADR 4464).
    unreached_drawn: usize,
    /// Untagged pages publishing at least one widget annotation, and how many widgets in all.
    ///
    /// ADR 1369's capability: a field on an untagged page is a control a client can press, named
    /// by Table 226's `/TU` or its §12.7.4.2 name, in §12.5.1's tab order.
    untagged_with_widgets: usize,
    untagged_widgets: usize,
    /// ADR 10055's capability: the links and notes an untagged page publishes beside its widgets,
    /// and those a tagged page publishes because no element names them.
    untagged_others: usize,
    tagged_unreached_others: usize,
    /// Tagged pages publishing at least one widget no element names, and how many in all.
    ///
    /// ADR 1381's capability: Table 368's `Form` element per widget binds the producer, and a
    /// widget a producer left out of the structure is still §12.5.1's to click.
    tagged_with_unreached: usize,
    tagged_unreached_widgets: usize,
    /// Which pages those are, so the count is a list a reader can open.
    tagged_unreached: Vec<(String, String)>,
    /// A widget published beside the elements that an element also names, which would state a
    /// field twice — once as §14.7.5.3's `Form` and once in the list.
    widgets_twice: Vec<(String, String)>,
    /// Tagged pages whose structure reaches none of their content, and how many of those are in
    /// documents whose `/MarkInfo` claims §14.8.1's tagged PDF.
    ///
    /// ADR 1393's capability: such a page says that the document states a structure and this page
    /// is not in it, rather than ADR 0214's sentence about a document that states none.
    unreached_pages: usize,
    unreached_marked: usize,
    /// A page answered as the wrong one of `viewer_core::Tagging`'s four: an untagged document's
    /// page as anything but untagged, a tagged document's as untagged, or a list that disagrees
    /// with the answer beside it (ADR 1393's decision, broken).
    mistagged: Vec<(String, String)>,
    /// A page the page tree counts and the file does not have.
    no_page: Vec<String>,
    /// Pages of a tagged document answered before they were read, which the sweep turns to and
    /// so should not see: printed, because the class would mean the census measured nothing there.
    unread: Vec<(String, String)>,
    /// `Form` elements naming a widget, and those of them crossing with no name at all.
    ///
    /// ADR 1394's capability: Table 355's `/T`, then §14.9.3's `/TU`, then §12.7.4.2's name name
    /// an element whose content is a widget alone. An empty one is a control announced as nothing.
    forms: usize,
    forms_unnamed: Vec<(String, String)>,
    /// Fields published with §12.7.4.3's value — a `Form` element's or an unreached widget's —
    /// and how many of those hold any characters.
    ///
    /// ADR 1489's capability: a text field or a combo box crosses with what it shows, which a
    /// host puts where AT-SPI's `Text` interface reads it. Every one of these crossed with no
    /// value before it.
    valued: usize,
    valued_filled: usize,
    /// Characters of those values with a place, and the filled fields none of whose characters has
    /// one.
    ///
    /// ADR 1501's capability: §12.7.4.3's layout places every glyph it writes, and the place crosses
    /// with the value, so AT-SPI's `GetCharacterExtents` answers on a field. Every one of these
    /// crossed with no place before it. A filled field with none is a value the layout could not
    /// carry out — the condition that makes the page report the field — or one whose every glyph
    /// lies off the page.
    field_characters: usize,
    filled_unplaced: Vec<(String, String)>,
    /// Elements named by their Table 355 `/T` for want of text of their own, by structure type.
    ///
    /// ADR 1405's capability: the title names every element with no text of its own, not a `Form`
    /// alone. Every one of these that is not a `Form` crossed with an empty name before it, and a
    /// `Sect` among them is published as a region a person can be taken to by that name.
    titled: usize,
    titled_roles: std::collections::BTreeMap<String, usize>,
    /// Elements a host is told no standard structure namespace defines, by the name that reaches
    /// it and the reason [`AccessibilityNode::standard`] gives, and the tagged pages that carry at
    /// least one.
    ///
    /// `viewer-accessibility` maps what [`AccessibilityNode::standard`] resolved, and a node it
    /// resolved to no standard type crosses as a group described by its name and that reason —
    /// §14.8.4.1's defect in the document, a foreign namespace's word, or a circular role map,
    /// said rather than guessed at (ADRs 2014, 2028). Counted by name, so that a change to either
    /// namespace's vocabulary shows which names it moved. **Printed and not ratcheted**: a fall
    /// here is a capability and a rise is a defect class, and which one a change is depends on
    /// the names, which a floor or a ceiling cannot see.
    undefined_roles: std::collections::BTreeMap<String, usize>,
    pages_with_undefined_roles: usize,
    /// Elements the namespace they end in does not define, by the name they end at, over each
    /// tagged document's whole tree once.
    ///
    /// `Tree::standard_role`'s `None` where `Tree::role` answers. §14.8.6.1 places an element
    /// stating no namespace in the PDF 1.7 one, so a PDF 1.7 type written without `/NS` is not
    /// counted here (ADR 2014).
    outside_their_namespace: std::collections::BTreeMap<String, usize>,
    /// PDF 2.0 types stating no namespace, by name: elements whose file breaks Errata Collection
    /// 3's sentence for §14.8.6.1 and which `Tree::standard_role` reads as PDF 2.0's by choice (ADR
    /// 2014). Counted so that the choice is a number someone can see move.
    read_as_pdf_2_0: std::collections::BTreeMap<String, usize>,
    /// Elements whose role map returned to a type it had reached before reaching a standard one,
    /// by the name the walk answered with, over each tagged document's tree once — §14.7.3 NOTE
    /// 2's second stop with nothing its first recognised (ADR 2028).
    circular_roles: std::collections::BTreeMap<String, usize>,
    /// ISO 32000-1 Table 333's `Private` elements, over each tagged document's tree once.
    ///
    /// "Neither the Private element nor any of its descendants shall be interpreted or exported to
    /// other document formats", so `viewer-core` gathers neither, and what that silences is
    /// [`Self::withheld_elements`] and [`Self::withheld_items`] (ADR 2028).
    private_elements: usize,
    /// Structure elements below a `Private` one, which a host is no longer told about.
    withheld_elements: usize,
    /// Content items — §14.7.5.2's marked-content sequences and §14.7.5.3's object references —
    /// below a `Private` element, whose text and place are no longer spoken.
    withheld_items: usize,
    /// The documents stating a `Private` element, with what is withheld in each.
    private_documents: Vec<(String, String)>,
    /// A document whose examination panicked, which principle 1 forbids.
    panicked: Vec<(String, String)>,
}

impl Census {
    /// [`Self::absorb`]'s share for the untagged pages' drawn text (ADR 3993).
    fn absorb_drawn(&mut self, from: &Self) {
        self.untagged_drawn = self.untagged_drawn.saturating_add(from.untagged_drawn);
        self.untagged_threaded = self
            .untagged_threaded
            .saturating_add(from.untagged_threaded);
        self.untagged_drawn_characters = self
            .untagged_drawn_characters
            .saturating_add(from.untagged_drawn_characters);
        self.unreached_drawn = self.unreached_drawn.saturating_add(from.unreached_drawn);
    }

    /// [`Self::absorb`]'s share for the links and notes no element names (ADR 10055).
    fn absorb_others(&mut self, from: &Self) {
        self.untagged_others = self.untagged_others.saturating_add(from.untagged_others);
        self.tagged_unreached_others = self
            .tagged_unreached_others
            .saturating_add(from.tagged_unreached_others);
    }

    /// A page's text in drawing order, counted, and checked for the two ways it could be wrong:
    /// text on a page the document's structure reaches, which would put a second order beside the
    /// author's, and a line whose characters and text disagree (ADRs 3993 and 4464).
    fn drawn(
        &mut self,
        drawn: &[viewer_core::DrawnText],
        tagged: bool,
        reached: bool,
        where_: &str,
    ) {
        let Some(text) = drawn.first() else {
            return;
        };
        if tagged && reached {
            self.invented.push((
                where_.to_owned(),
                "a page a document's structure reaches answered with drawing-order text".to_owned(),
            ));
            return;
        }
        if tagged {
            self.unreached_drawn = self.unreached_drawn.saturating_add(1);
        } else {
            self.untagged_drawn = self.untagged_drawn.saturating_add(1);
            if text.order == viewer_core::DrawnOrder::ArticleThreads {
                self.untagged_threaded = self.untagged_threaded.saturating_add(1);
            }
        }
        for line in &text.lines {
            if !tagged {
                self.untagged_drawn_characters = self
                    .untagged_drawn_characters
                    .saturating_add(line.characters.len());
            }
            let stated: usize = line
                .characters
                .iter()
                .map(|character| character.bytes)
                .sum();
            if stated != line.text.len() {
                self.inconsistent_lines.push((
                    where_.to_owned(),
                    format!(
                        "a drawn page's line's characters state {stated} byte(s) and its \
                         text is {}",
                        line.text.len()
                    ),
                ));
            }
        }
    }

    /// Folds one document's census into the population's.
    fn absorb(&mut self, from: Self) {
        self.absorb_drawn(&from);
        self.absorb_others(&from);
        self.documents = self.documents.saturating_add(from.documents);
        self.refused_open.extend(from.refused_open);
        self.with_structure = self.with_structure.saturating_add(from.with_structure);
        self.marked = self.marked.saturating_add(from.marked);
        self.predicates_differ.extend(from.predicates_differ);
        self.structured_pages = self.structured_pages.saturating_add(from.structured_pages);
        self.answered_pages = self.answered_pages.saturating_add(from.answered_pages);
        self.named_but_silent.extend(from.named_but_silent);
        self.no_parent_key_silent.extend(from.no_parent_key_silent);
        self.parent_key_without_array = self
            .parent_key_without_array
            .saturating_add(from.parent_key_without_array);
        self.nothing_named = self.nothing_named.saturating_add(from.nothing_named);
        self.at_bound.extend(from.at_bound);
        self.nodes = self.nodes.saturating_add(from.nodes);
        self.substituted = self.substituted.saturating_add(from.substituted);
        self.placed = self.placed.saturating_add(from.placed);
        self.derived = self.derived.saturating_add(from.derived);
        self.contained = self.contained.saturating_add(from.contained);
        self.reserving = self.reserving.saturating_add(from.reserving);
        self.cells = self.cells.saturating_add(from.cells);
        self.equalised = self.equalised.saturating_add(from.equalised);
        self.cells_placed = self.cells_placed.saturating_add(from.cells_placed);
        self.artifact_elements = self
            .artifact_elements
            .saturating_add(from.artifact_elements);
        self.artifacts_typed = self.artifacts_typed.saturating_add(from.artifacts_typed);
        self.placeless = self.placeless.saturating_add(from.placeless);
        self.refused = self.refused.saturating_add(from.refused);
        self.placeless_and_refused
            .extend(from.placeless_and_refused);
        self.header_cells = self.header_cells.saturating_add(from.header_cells);
        self.header_associations = self
            .header_associations
            .saturating_add(from.header_associations);
        self.controls = self.controls.saturating_add(from.controls);
        self.annotations = self.annotations.saturating_add(from.annotations);
        self.continued_lists = self.continued_lists.saturating_add(from.continued_lists);
        self.continuations_resolved = self
            .continuations_resolved
            .saturating_add(from.continuations_resolved);
        self.with_lines = self.with_lines.saturating_add(from.with_lines);
        self.lines = self.lines.saturating_add(from.lines);
        self.characters = self.characters.saturating_add(from.characters);
        for (into, from) in self.decorated.iter_mut().zip(from.decorated) {
            *into = into.saturating_add(from);
        }
        for (into, from) in self.positioned.iter_mut().zip(from.positioned) {
            *into = into.saturating_add(from);
        }
        self.drawn_as.extend(from.drawn_as);
        self.inconsistent_lines.extend(from.inconsistent_lines);
        self.untagged_pages = self.untagged_pages.saturating_add(from.untagged_pages);
        self.untagged_honest = self.untagged_honest.saturating_add(from.untagged_honest);
        self.invented.extend(from.invented);
        self.untagged_with_widgets = self
            .untagged_with_widgets
            .saturating_add(from.untagged_with_widgets);
        self.untagged_widgets = self.untagged_widgets.saturating_add(from.untagged_widgets);
        self.tagged_with_unreached = self
            .tagged_with_unreached
            .saturating_add(from.tagged_with_unreached);
        self.tagged_unreached_widgets = self
            .tagged_unreached_widgets
            .saturating_add(from.tagged_unreached_widgets);
        self.widgets_twice.extend(from.widgets_twice);
        self.tagged_unreached.extend(from.tagged_unreached);
        self.unreached_pages = self.unreached_pages.saturating_add(from.unreached_pages);
        self.unreached_marked = self.unreached_marked.saturating_add(from.unreached_marked);
        self.mistagged.extend(from.mistagged);
        self.no_page.extend(from.no_page);
        self.unread.extend(from.unread);
        self.forms = self.forms.saturating_add(from.forms);
        self.forms_unnamed.extend(from.forms_unnamed);
        self.valued = self.valued.saturating_add(from.valued);
        self.valued_filled = self.valued_filled.saturating_add(from.valued_filled);
        self.field_characters = self.field_characters.saturating_add(from.field_characters);
        self.filled_unplaced.extend(from.filled_unplaced);
        self.titled = self.titled.saturating_add(from.titled);
        add_counts(&mut self.titled_roles, from.titled_roles);
        add_counts(&mut self.undefined_roles, from.undefined_roles);
        self.pages_with_undefined_roles = self
            .pages_with_undefined_roles
            .saturating_add(from.pages_with_undefined_roles);
        add_counts(
            &mut self.outside_their_namespace,
            from.outside_their_namespace,
        );
        add_counts(&mut self.read_as_pdf_2_0, from.read_as_pdf_2_0);
        add_counts(&mut self.circular_roles, from.circular_roles);
        self.private_elements = self.private_elements.saturating_add(from.private_elements);
        self.withheld_elements = self
            .withheld_elements
            .saturating_add(from.withheld_elements);
        self.withheld_items = self.withheld_items.saturating_add(from.withheld_items);
        self.private_documents.extend(from.private_documents);
        self.panicked.extend(from.panicked);
    }

    /// Classifies one page's `viewer_core::Tagging` against the file and the list beside it.
    ///
    /// `exists` is whether the file has the page at all, read beside the boundary: a page the file
    /// does not have is answered with no entry, which is the one answer that claims nothing of it.
    fn tagging(
        &mut self,
        taggings: &[Tagging],
        (exists, structured): (bool, bool),
        empty: bool,
        where_: &str,
    ) {
        if !exists {
            self.no_page.push(where_.to_owned());
            if taggings.is_empty() {
                return;
            }
        }
        let [tagging] = taggings else {
            self.mistagged.push((
                where_.to_owned(),
                format!("{} entries for one page", taggings.len()),
            ));
            return;
        };
        let agrees = match tagging {
            Tagging::Untagged => !structured,
            Tagging::Reached => structured && !empty,
            Tagging::Unreached { .. } | Tagging::Unread => structured && empty,
        };
        if !agrees {
            self.mistagged.push((
                where_.to_owned(),
                format!(
                    "{tagging:?} on a document {} a /StructTreeRoot, with {} list",
                    if structured { "stating" } else { "without" },
                    if empty { "an empty" } else { "a non-empty" }
                ),
            ));
        }
        match tagging {
            Tagging::Unreached { marked } => {
                self.unreached_pages = self.unreached_pages.saturating_add(1);
                if *marked {
                    self.unreached_marked = self.unreached_marked.saturating_add(1);
                }
            }
            Tagging::Unread => self
                .unread
                .push((where_.to_owned(), "answered before it was read".to_owned())),
            Tagging::Untagged | Tagging::Reached => {}
        }
    }

    /// Counts the page's elements named by their `/T`, by structure type.
    fn titles(&mut self, nodes: &[AccessibilityNode]) {
        for node in nodes.iter().filter(|node| node.titled) {
            self.titled = self.titled.saturating_add(1);
            let entry = self.titled_roles.entry(node.role.clone()).or_default();
            *entry = entry.saturating_add(1);
        }
    }

    /// Counts the page's elements that crossed as no standard type, by name and reason.
    ///
    /// An element stating no `/S` crosses with an empty name and is not counted: Table 355 makes
    /// the entry required, and an absent type is a different defect from an undefined one. A
    /// `MathML` element is not counted either: §14.8.6.3 lets it stand unmapped (ADR 8926).
    fn undefined(&mut self, nodes: &[AccessibilityNode]) {
        let mut any = false;
        for (node, reason) in nodes.iter().filter_map(|node| match node.standard {
            Err(Nonstandard::Unstated | Nonstandard::MathMl) | Ok(_) => None,
            Err(reason) => Some((node, reason)),
        }) {
            any = true;
            let entry = self
                .undefined_roles
                .entry(format!("{} ({reason:?})", node.role))
                .or_default();
            *entry = entry.saturating_add(1);
        }
        if any {
            self.pages_with_undefined_roles = self.pages_with_undefined_roles.saturating_add(1);
        }
    }

    /// Counts the document's `Private` elements and what is below them, which ISO 32000-1 Table
    /// 333 says shall not be interpreted, and its circular role maps.
    ///
    /// Read off the tree's own walk rather than off what crossed, because what is counted is what
    /// no longer crosses — the instrument cannot be the answer it is measuring the absence from.
    fn withheld(&mut self, document: &Document, tree: &Tree, name: &str) {
        let mut inside: Option<usize> = None;
        let (mut private, mut elements, mut items) = (0usize, 0usize, 0usize);
        for (depth, child) in tree.walk(document).items {
            if inside.is_some_and(|at| depth <= at) {
                inside = None;
            }
            let Child::Element(element) = child else {
                if inside.is_some() {
                    items = items.saturating_add(1);
                }
                continue;
            };
            let mapped = tree.mapped_role(document, &element);
            if mapped.standard == Err(Nonstandard::Circular) {
                let entry = self.circular_roles.entry(mapped.name).or_default();
                *entry = entry.saturating_add(1);
            }
            if inside.is_some() {
                elements = elements.saturating_add(1);
            } else if mapped.standard == Ok(StandardType::Private) {
                private = private.saturating_add(1);
                inside = Some(depth);
            }
        }
        if private > 0 {
            self.private_elements = self.private_elements.saturating_add(private);
            self.withheld_elements = self.withheld_elements.saturating_add(elements);
            self.withheld_items = self.withheld_items.saturating_add(items);
            self.private_documents.push((
                name.to_owned(),
                format!("{private} Private, {elements} elements and {items} content items below"),
            ));
        }
    }

    /// Counts the document's elements whose mapped type the namespace they end in does not define.
    fn outside_namespace(&mut self, document: &Document, tree: &Tree) {
        for (_, child) in tree.walk(document).items {
            let Child::Element(element) = child else {
                continue;
            };
            let Some(role) = tree.role(document, &element) else {
                continue;
            };
            let counted = match tree.standard_role(document, &element) {
                None => &mut self.outside_their_namespace,
                Some(kind)
                    if !kind.defined_in(StandardNamespace::Pdf1_7)
                        && !tree.in_pdf_2_0_namespace(document, &element) =>
                {
                    &mut self.read_as_pdf_2_0
                }
                Some(_) => continue,
            };
            let entry = counted.entry(role).or_default();
            *entry = entry.saturating_add(1);
        }
    }

    /// Counts the page's `Form` elements naming a widget, and records any crossing unnamed; and
    /// counts the fields among the elements and the unreached `widgets` that cross with a value.
    fn named_forms(
        &mut self,
        nodes: &[AccessibilityNode],
        widgets: &[AccessibilityNode],
        where_: &str,
    ) {
        self.values(nodes.iter().chain(widgets), where_);
        for node in nodes
            .iter()
            .filter(|node| node.role == "Form" && node.control.is_some())
        {
            self.forms = self.forms.saturating_add(1);
            if node.name.trim().is_empty() {
                self.forms_unnamed.push((
                    where_.to_owned(),
                    format!("a Form element for {:?} with no name", node.annotation),
                ));
            }
        }
    }

    /// Counts the fields among `nodes` that cross with §12.7.4.3's value (ADR 1489).
    fn values<'a>(&mut self, nodes: impl Iterator<Item = &'a AccessibilityNode>, where_: &str) {
        for node in nodes {
            let Some(value) = node.value.as_ref() else {
                continue;
            };
            self.valued = self.valued.saturating_add(1);
            let placed: usize = node
                .value_lines
                .iter()
                .map(|line| line.characters.len())
                .sum();
            self.field_characters = self.field_characters.saturating_add(placed);
            if !value.text.is_empty() {
                self.valued_filled = self.valued_filled.saturating_add(1);
                if placed == 0 {
                    self.filled_unplaced.push((
                        where_.to_owned(),
                        format!("the field {:?} holding {:?}", node.name, value.text),
                    ));
                }
            }
        }
    }

    /// Adds one table cell, and what §14.8.5.4.5's row and column adjustment did to its place.
    ///
    /// `without` is the answer with the grid withheld and `with` is the answer as a host gets it.
    /// An element that is not a cell adds nothing, which is most of them.
    fn cell(
        &mut self,
        node: &AccessibilityNode,
        without: Option<[f32; 4]>,
        with: Option<[f32; 4]>,
    ) {
        if node.cell.is_none() {
            return;
        }
        self.cells = self.cells.saturating_add(1);
        // A difference rather than an inequality, for the reason the allocation rectangle's own
        // count gives: the two rectangles are the same numbers plus a derivation.
        let moved = match (without, with) {
            (Some(without), Some(with)) => without
                .iter()
                .zip(with)
                .any(|(before, after)| (before - after).abs() > 0.0),
            (without, with) => without.is_some() != with.is_some(),
        };
        if moved {
            self.equalised = self.equalised.saturating_add(1);
        }
        if without.is_none() && with.is_some() {
            self.cells_placed = self.cells_placed.saturating_add(1);
        }
    }

    /// Adds what one page's answer carries.
    ///
    /// `reports` is what the same page answered [`Query::Reports`] with, and it is here rather
    /// than counted elsewhere because the witness this census owes names both halves: how many
    /// elements lost their §14.8.3.3 place, and the page's own sentence saying what was refused.
    /// A count with no sentence beside it is the silence this class was added to break.
    fn carried(&mut self, nodes: &[AccessibilityNode], where_: &str, reports: &[String]) {
        self.nodes = self.nodes.saturating_add(nodes.len());
        self.undefined(nodes);
        // Where each element is, asked of `viewer_core::places` rather than composed here: this
        // census exists to say what a screen reader is told, and a second copy of the precedence
        // would be pricing a program the hosts do not run.
        let places = viewer_core::places(nodes);
        let unequalised = places_without_the_grid(nodes);
        let mut placeless_and_refused = 0usize;
        for (index, node) in nodes.iter().enumerate() {
            // As a host gets it, and with §14.8.5.4.5's grid withheld.
            let place = places.get(index).copied().flatten();
            let ungridded = unequalised.get(index).copied().flatten();
            if node.substituted {
                self.substituted = self.substituted.saturating_add(1);
            }
            if node.bounds.is_some() {
                self.placed = self.placed.saturating_add(1);
            }
            if node.drawn.is_some() {
                self.derived = self.derived.saturating_add(1);
            }
            if node.enclosed_a_refusal {
                self.refused = self.refused.saturating_add(1);
            }
            let placed_by_enclosure =
                node.bounds.is_none() && node.drawn.is_none() && node.quads.is_empty();
            // The withheld answer: a cell its row and column place is `Self::cells_placed`.
            if placed_by_enclosure && ungridded.is_some() {
                self.contained = self.contained.saturating_add(1);
            }
            // A difference rather than an inequality: the two rectangles are the same numbers
            // plus a spacing, so any edge that moved at all moved by the attribute's value.
            if let (Some(allocation), Some(content)) = (node.allocation, node.bounds)
                && allocation
                    .iter()
                    .zip(content)
                    .any(|(moved, stated)| (moved - stated).abs() > 0.0)
            {
                self.reserving = self.reserving.saturating_add(1);
            }
            self.cell(node, ungridded, place);
            if let Some(artifact) = node.artifact.as_ref() {
                self.artifact_elements = self.artifact_elements.saturating_add(1);
                if artifact.kind.is_some() || artifact.subtype.is_some() {
                    self.artifacts_typed = self.artifacts_typed.saturating_add(1);
                }
            }
            // A node `viewer_core::places` cannot place implements no `Component` interface on
            // AT-SPI at all, so this is the count of what a magnifier cannot be pointed at.
            if place.is_none() {
                self.placeless = self.placeless.saturating_add(1);
                if node.enclosed_a_refusal {
                    placeless_and_refused = placeless_and_refused.saturating_add(1);
                }
            }
            if !node.headers.is_empty() {
                self.header_cells = self.header_cells.saturating_add(1);
                self.header_associations =
                    self.header_associations.saturating_add(node.headers.len());
            }
            if node.control.is_some() {
                self.controls = self.controls.saturating_add(1);
            }
            if node.annotation.is_some() {
                self.annotations = self.annotations.saturating_add(1);
            }
            if node.continues_a_list {
                self.continued_lists = self.continued_lists.saturating_add(1);
                if node.continued_from.is_some() {
                    self.continuations_resolved = self.continuations_resolved.saturating_add(1);
                }
            }
            if !node.lines.is_empty() {
                self.own_text(node, where_);
            }
            self.lines = self.lines.saturating_add(node.lines.len());
            for line in &node.lines {
                self.characters = self.characters.saturating_add(line.characters.len());
                let stated: usize = line
                    .characters
                    .iter()
                    .map(|character| character.bytes)
                    .sum();
                if stated != line.text.len() {
                    self.inconsistent_lines.push((
                        where_.to_owned(),
                        format!(
                            "a {} line's characters state {stated} byte(s) and its text is {}",
                            node.role,
                            line.text.len()
                        ),
                    ));
                }
            }
        }
        if placeless_and_refused > 0 {
            self.placeless_and_refused.push((
                where_.to_owned(),
                format!(
                    "{placeless_and_refused} element(s) with no place enclose content the page \
                     could not draw: {}",
                    if reports.is_empty() {
                        // Reachable, and worth saying rather than asserting away: an element's
                        // sequences may enclose a refusal raised while a *form XObject* of
                        // another page's tree was running, and a page whose reports the boundary
                        // has not been asked for answers none.
                        "the page reports nothing, which is itself the thing to look at".to_owned()
                    } else {
                        reports.join("; ")
                    }
                ),
            ));
        }
    }
}

impl Census {
    /// One element whose own text crosses as runs, and Table 380's decoration and position on it.
    fn own_text(&mut self, node: &AccessibilityNode, where_: &str) {
        use pdf_model::structure::{TextDecoration, TextPosition};
        self.with_lines = self.with_lines.saturating_add(1);
        let decorated = match node.decoration {
            TextDecoration::None => None,
            TextDecoration::Underline => Some(0),
            TextDecoration::Overline => Some(1),
            TextDecoration::LineThrough => Some(2),
        };
        let positioned = match node.position {
            TextPosition::Normal => None,
            TextPosition::Sup => Some(0),
            TextPosition::Sub => Some(1),
        };
        if let Some(count) = decorated.and_then(|index| self.decorated.get_mut(index)) {
            *count = count.saturating_add(1);
        }
        if let Some(count) = positioned.and_then(|index| self.positioned.get_mut(index)) {
            *count = count.saturating_add(1);
        }
        if (decorated.is_some() || positioned.is_some()) && self.first_drawn_as.is_none() {
            self.first_drawn_as = Some(format!("first on {where_}, a {}", node.role));
        }
    }

    /// One document's Table 380 counts as one witness line, where it has any.
    fn name_drawn_as(&mut self, name: String) {
        let Some(first) = self.first_drawn_as.take() else {
            return;
        };
        let [underlined, overlined, struck] = self.decorated;
        let [raised, lowered] = self.positioned;
        self.drawn_as.push((
            name,
            format!(
                "{underlined} underlined, {overlined} overlined, {struck} struck through, \
                 {raised} raised, {lowered} lowered; {first}"
            ),
        ));
    }
}

/// What `viewer_core::places` answers when §14.8.5.4.5's grid is withheld from it.
///
/// The measure of what the row and column adjustment added, taken from the same function rather
/// than recomposed here: a second copy of the precedence would price a program the hosts do not
/// run, which is why `Census::carried` asks `places` for the first answer too.
fn places_without_the_grid(nodes: &[AccessibilityNode]) -> Vec<Option<[f32; 4]>> {
    let withheld: Vec<AccessibilityNode> = nodes
        .iter()
        .map(|node| AccessibilityNode {
            cell: None,
            ..node.clone()
        })
        .collect();
    viewer_core::places(&withheld)
}

/// Every document this instrument counts: the pdf.js corpus, and the specifications in `doc/`.
///
/// `None` when neither is on disk, which is a fresh clone that has run neither
/// `git submodule update --init` nor its `--checkout doc/specs`.
fn population() -> Option<Vec<PathBuf>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let mut files: Vec<PathBuf> = Vec::new();
    for directory in [root.join("pdf.js/test/pdfs"), root] {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        files.extend(
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().is_some_and(|extension| extension == "pdf")),
        );
    }
    if files.is_empty() {
        return None;
    }
    files.sort();
    Some(files)
}

/// Whether a document of the population is one a fresh clone also has.
///
/// `doc/pdf.js` is a submodule, pinned by commit: every clone that runs
/// `git submodule update --init` gets exactly these documents. The specifications sitting directly
/// in `doc/` are **gitignored** — bought, licensed to a single reader, and present or absent by
/// machine. A count that mixes the two is reproducible nowhere (ADR 0970, and this file's
/// `ratchet`).
fn tracked(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == "pdf.js")
}

/// The password on record for one file, or the empty default §7.6.4.1 starts with.
fn password_for(name: &str) -> &'static str {
    corpus_passwords::corpus_password(name).map_or("", |known| known.password)
}

/// How many elements the whole document's tree holds, and whether the read was itself bounded.
///
/// The diagnosis for an empty answer on a page that states no `/StructParents`: the fallback is a
/// walk of the *document's* tree, so a tree larger than [`ANSWER_BOUND`] cannot be walked to this
/// page's part of it and the silence is ADR 0325's residue rather than a document that says
/// nothing. Computed only for a document that produced such a page, because it is a walk.
fn tree_size(document: &Document, tree: &Tree) -> (usize, bool) {
    let walk = tree.walk(document);
    let elements = walk
        .items
        .iter()
        .filter(|(_, child)| matches!(child, Child::Element(_)))
        .count();
    (elements, walk.truncated)
}

/// One document: opened at the boundary and read beside it, page by page.
fn examine(path: &Path) -> Census {
    let mut census = Census::default();
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let Ok(bytes) = std::fs::read(path) else {
        return census;
    };
    census.documents = 1;
    let password = password_for(&name);

    // The document, read beside the boundary: this is where the *expectation* comes from —
    // §14.7.2's tree, §14.8.1's claim and §14.7.5.4's parent tree — while every answer counted
    // below comes through `Query`. See the module comment on what that does and does not buy.
    let document = match Document::open_with_password(bytes.clone(), Limits::DEFAULT, password) {
        Ok(document) => document,
        Err(SyntaxError::PasswordRequired) => {
            census
                .refused_open
                .push((name, "needs a password nobody has recorded".to_owned()));
            return census;
        }
        Err(error) => {
            census.refused_open.push((name, error.to_string()));
            return census;
        }
    };
    let tree = Tree::of(&document);
    if let Some(tree) = &tree {
        census.with_structure = 1;
        census.outside_namespace(&document, tree);
        census.withheld(&document, tree, &name);
    }
    let marked = MarkInfo::read(&document).marked;
    if marked {
        census.marked = 1;
    }
    match (tree.is_some(), marked) {
        (true, false) => census.predicates_differ.push((
            name.clone(),
            "a /StructTreeRoot without §14.8.1's /MarkInfo /Marked".to_owned(),
        )),
        (false, true) => census.predicates_differ.push((
            name.clone(),
            "§14.8.1's /MarkInfo /Marked without a /StructTreeRoot".to_owned(),
        )),
        _ => {}
    }

    let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    let opened = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: (!password.is_empty()).then(|| password.to_owned().into()),
            fragment: None,
        })
        .any(|event| matches!(event, viewer_core::Event::Opened { .. }));
    if !opened {
        census.refused_open.push((
            name,
            "the boundary did not open what pdf-syntax did".to_owned(),
        ));
        return census;
    }

    let Answer::Count(count) = viewer.query(Query::PageCount) else {
        census
            .refused_open
            .push((name, "the boundary answered no page count".to_owned()));
        return census;
    };
    sweep(
        &mut census,
        &document,
        tree.as_ref(),
        &mut viewer,
        &name,
        count,
    );
    census.name_drawn_as(name);
    census
}

/// Every page of one document, asked at the boundary and classified beside it.
///
/// Every page where the document states a structure tree; page one otherwise — the untagged
/// population's whole question is answered by any one of its pages, and asking a thousand of them
/// would buy the same answer a thousand times.
#[expect(
    clippy::too_many_lines,
    reason = "one page's answer counted into every population in one pass, which is what keeps \
              the populations over the same pages"
)]
fn sweep(
    census: &mut Census,
    document: &Document,
    tree: Option<&Tree>,
    viewer: &mut Viewer,
    name: &str,
    count: usize,
) {
    let pages = Pages::new(document);
    let mut sized: Option<(usize, bool)> = None;
    for index in 0..if tree.is_some() { count } else { count.min(1) } {
        viewer
            .handle(Command::GoTo(PageTarget::Index(index)))
            .for_each(drop);
        let Answer::Accessibility(shown) = viewer.query(Query::AccessibilityTree) else {
            continue;
        };
        // **The entry for the page asked for, by its own number.** The arrangement here is Table
        // 29's default, so there is one entry and it is this page — and taking it by *name*
        // rather than by position is what makes a page answered under another page's number read
        // as the silence it would be, instead of passing as this page's tree.
        let mut taggings: Vec<Tagging> = Vec::new();
        let mut drawn: Vec<viewer_core::DrawnText> = Vec::new();
        let (nodes, published): (Vec<AccessibilityNode>, Vec<AccessibilityNode>) = shown
            .into_iter()
            .filter(|structure| structure.page == index)
            .fold(
                (Vec::new(), Vec::new()),
                |(mut nodes, mut widgets), structure| {
                    taggings.push(structure.tagging);
                    drawn.extend(structure.drawn);
                    nodes.extend(structure.nodes);
                    widgets.extend(structure.widgets);
                    (nodes, widgets)
                },
            );
        let widgets = published.iter().filter(|node| node.role == "Form").count();
        let others = published.len().saturating_sub(widgets);
        let beside = if tree.is_some() {
            &mut census.tagged_unreached_others
        } else {
            &mut census.untagged_others
        };
        *beside = beside.saturating_add(others);
        let where_ = format!("{name} p{}", index.saturating_add(1));
        census.tagging(
            &taggings,
            (pages.get(index).is_some(), tree.is_some()),
            nodes.is_empty(),
            &where_,
        );
        census.named_forms(&nodes, &published, &where_);
        census.titles(&nodes);
        census.drawn(&drawn, tree.is_some(), !nodes.is_empty(), &where_);
        let Some(tree) = tree else {
            census.untagged_pages = census.untagged_pages.saturating_add(1);
            if widgets > 0 {
                census.untagged_with_widgets = census.untagged_with_widgets.saturating_add(1);
                census.untagged_widgets = census.untagged_widgets.saturating_add(widgets);
            }
            if nodes.is_empty() {
                census.untagged_honest = census.untagged_honest.saturating_add(1);
            } else {
                census.invented.push((
                    where_,
                    format!(
                        "{} node(s) on a document with no /StructTreeRoot",
                        nodes.len()
                    ),
                ));
            }
            continue;
        };
        census.structured_pages = census.structured_pages.saturating_add(1);
        if widgets > 0 {
            census.tagged_with_unreached = census.tagged_with_unreached.saturating_add(1);
            census.tagged_unreached_widgets =
                census.tagged_unreached_widgets.saturating_add(widgets);
            census.tagged_unreached.push((
                where_.clone(),
                format!("{widgets} widget(s) no element names"),
            ));
        }
        let twice = published
            .iter()
            .filter(|widget| {
                widget.annotation.is_some()
                    && nodes
                        .iter()
                        .any(|node| node.annotation == widget.annotation)
            })
            .count();
        if twice > 0 {
            census.widgets_twice.push((
                where_.clone(),
                format!("{twice} widget(s) both an element and in the list"),
            ));
        }
        // The same page's own refusals, taken through the boundary the nodes came through and by
        // the page's own number for the same reason: under Table 29's default there is one entry,
        // and taking it by name is what keeps another page's sentence from being read as this
        // one's.
        let reports: Vec<String> = match viewer.query(Query::Reports) {
            Answer::Reports(pages) => pages
                .into_iter()
                .filter(|page| page.page == index)
                .flat_map(|page| page.notes.into_owned())
                .collect(),
            _ => Vec::new(),
        };
        census.carried(&nodes, &where_, &reports);
        if nodes.len() >= ANSWER_BOUND {
            census.at_bound.push((
                where_.clone(),
                format!("{} nodes, at viewer-core's own bound", nodes.len()),
            ));
        }
        if nodes.is_empty() {
            let page = pages.get(index);
            classify_silence(
                census,
                document,
                tree,
                page.as_ref().map(|page| &page.dict),
                where_,
                &mut sized,
            );
        } else {
            census.answered_pages = census.answered_pages.saturating_add(1);
        }
    }
}

/// Which kind of silence one empty answer is, by §14.7.5.4 — see the module comment.
///
/// `sized` is the document's tree size, computed at most once and only where a page needs the
/// diagnosis: the fallback route walks the *document's* tree, so how big that tree is decides
/// whether an empty answer is the file saying nothing or the walk's bound running out.
fn classify_silence(
    census: &mut Census,
    document: &Document,
    tree: &Tree,
    page: Option<&pdf_syntax::Dictionary>,
    where_: String,
    sized: &mut Option<(usize, bool)>,
) {
    let named = page.and_then(|page| tree.elements_on_page(document, page));
    match named {
        // **The bound first, because it is a different silence and the answer cannot say so.**
        // `viewer-core` gathers before it prunes, so a page whose subtree is larger than
        // [`ANSWER_BOUND`] fills the bound with elements and then keeps whichever of them are on
        // the page — and where none is, the empty list it answers with is indistinguishable from
        // a page with no structure. The file says which: a parent tree naming at least as many
        // elements as the answer may hold has already exceeded it, so this page is *at the bound*
        // rather than one the walk failed on. See `Census::at_bound`, which names it.
        Some(elements) if elements.len() >= ANSWER_BOUND => census.at_bound.push((
            where_,
            format!(
                "§14.7.5.4's parent tree names {} element(s) for the page, which is past \
                 viewer-core's bound of {ANSWER_BOUND}",
                elements.len()
            ),
        )),
        Some(elements) if !elements.is_empty() => census.named_but_silent.push((
            where_,
            format!(
                "§14.7.5.4's parent tree names {} element(s) for the page and the answer is empty",
                elements.len()
            ),
        )),
        Some(_) => census.nothing_named = census.nothing_named.saturating_add(1),
        None => {
            let (elements, truncated) = *sized.get_or_insert_with(|| tree_size(document, tree));
            // **Which of the two silences this is**, asked of the page rather than assumed. Table
            // 359 makes `/StructParents` "[r]equired for all content streams containing
            // marked-content sequences that are structural content items", and a page that states
            // one has said its half; the tree answering nothing under that key is the other half
            // missing, which is a different file and a different fix. See `Census::
            // no_parent_key_silent`.
            let said = match page
                .and_then(|page| document.get_key(page, "StructParents").as_integer())
            {
                None => "no /StructParents".to_owned(),
                Some(key) => {
                    census.parent_key_without_array =
                        census.parent_key_without_array.saturating_add(1);
                    format!(
                        "/StructParents {key}, under which §14.7.5.4's parent tree holds no array"
                    )
                }
            };
            census.no_parent_key_silent.push((
                where_,
                format!(
                    "{said}, so the fallback walks the document's tree of {elements} element(s), \
                     {}",
                    if elements > ANSWER_BOUND || truncated {
                        "which is larger than the walk's bound — ADR 0325's residue"
                    } else {
                        "all of them, and none is on this page"
                    }
                ),
            ));
        }
    }
}

/// Prints the four classes an empty answer falls into — see this module's own documentation.
///
/// Separated from [`report`] because the classification is the census's first count and has its
/// own argument; keeping it here also keeps `report` a list of the counts in the order they were
/// argued for rather than a mixture of the two.
fn report_silence(census: &Census) {
    print_witnesses(
        "the file names elements for the page and the answer is empty",
        &census.named_but_silent,
    );
    print_witnesses(
        "§14.7.5.4 named no elements for the page, and the whole-tree fallback answered nothing",
        &census.no_parent_key_silent,
    );
    println!(
        "    of those, {} state Table 359's /StructParents and the parent tree holds no array \
         under it",
        census.parent_key_without_array
    );
    println!(
        "  the file names no elements for the page, which is the honest case: {}",
        census.nothing_named
    );
    print_witnesses(
        "answers reaching viewer-core's node bound, which nothing says out loud",
        &census.at_bound,
    );
}

/// Prints one class of witness, capped, with its length.
fn print_witnesses(what: &str, entries: &[(String, String)]) {
    println!("  {what}: {}", entries.len());
    for (name, why) in entries.iter().take(WITNESSES) {
        println!("    {name}: {why}");
    }
    if entries.len() > WITNESSES {
        println!("    … and {} more", entries.len().saturating_sub(WITNESSES));
    }
}

/// Table 380's two counts and the documents that hold them (ADR 2384).
fn report_drawn_as(census: &Census) {
    let [underlined, overlined, struck] = census.decorated;
    let [raised, lowered] = census.positioned;
    println!(
        "  Table 380's text drawn as: {underlined} underlined, {overlined} overlined, {struck} \
         struck through, {raised} raised, {lowered} lowered"
    );
    print_witnesses(
        "documents whose text crosses decorated or off its line",
        &census.drawn_as,
    );
}

/// The untagged pages that publish their text in drawing order (ADR 3993).
fn report_drawing_order(census: &Census) {
    println!(
        "untagged pages publishing their text in drawing order: {} of {} ({} in article order, \
         {} character(s))",
        census.untagged_drawn,
        census.untagged_pages,
        census.untagged_threaded,
        census.untagged_drawn_characters
    );
    println!(
        "pages of tagged documents no structure reaches publishing their text in drawing order: \
         {}",
        census.unreached_drawn
    );
}

/// Prints the whole census, in the order the counts were argued for.
fn report(census: &Census, files: usize, seconds: f64) {
    println!(
        "{files} documents in {seconds:.1}s: page one of each, and every page of every document \
         with structure"
    );
    print_witnesses("refused open", &census.refused_open);
    println!(
        "structure (§14.7.2's /StructTreeRoot): {} documents",
        census.with_structure
    );
    println!(
        "  tagged (§14.8.1's /MarkInfo /Marked): {} documents",
        census.marked
    );
    print_witnesses("one predicate and not the other", &census.predicates_differ);
    println!(
        "pages that answer at all: {} of {} pages of documents with structure",
        census.answered_pages, census.structured_pages
    );
    report_silence(census);
    println!("elements reached: {}", census.nodes);
    println!(
        "  §14.9.3's /Alt or §14.9.5's /E carried: {}",
        census.substituted
    );
    println!(
        "  placed by Table 379's /BBox or §12.5.2's /Rect: {}",
        census.placed
    );
    println!(
        "  placed by §14.8.3.3's content rectangle, which is what they drew: {}",
        census.derived
    );
    println!(
        "  placed by §14.8.5.4.5's derivation from what they enclose, and by nothing else: {}",
        census.contained
    );
    println!(
        "  reserving room around themselves with §14.8.5.4.5's allocation rectangle: {}\n  §14.8.4.8.7 Artifact elements: {} ({} saying which kind, by Table 385)",
        census.reserving, census.artifact_elements, census.artifacts_typed
    );
    println!(
        "  §14.8.4.8.3 cells placed in a grid: {} ({} moved by §14.8.5.4.5's row and column, {} \
         of them placed by nothing else)\n  with no place by any of the routes: {}\n  enclosing \
         content this program refused to draw: {}",
        census.cells, census.equalised, census.cells_placed, census.placeless, census.refused
    );
    print_witnesses(
        "with no place, and enclosing content this program refused to draw",
        &census.placeless_and_refused,
    );
    println!(
        "  cells with §14.8.4.8.3's headers resolved: {} ({} associations)",
        census.header_cells, census.header_associations
    );
    println!(
        "  §12.7.5's controls behind §14.7.5.3's object references: {}",
        census.controls
    );
    println!(
        "  elements whose content is §12.5's annotation, which a client may click: {}",
        census.annotations
    );
    println!(
        "  §14.8.5.5's lists that continue an earlier one: {} ({} with the predecessor on the \
         same page)",
        census.continued_lists, census.continuations_resolved
    );
    println!(
        "  elements a caret can move through: {} ({} lines, {} characters)",
        census.with_lines, census.lines, census.characters
    );
    print_witnesses(
        "a line whose characters and text disagree, which no consumer could index",
        &census.inconsistent_lines,
    );
    report_drawn_as(census);
    report_drawing_order(census);
    println!(
        "untagged pages answering the honest empty tree: {} of {}",
        census.untagged_honest, census.untagged_pages
    );
    print_witnesses(
        "an untagged page answered with structure it does not state",
        &census.invented,
    );
    println!(
        "untagged pages whose fields are published as controls: {} ({} widget(s))",
        census.untagged_with_widgets, census.untagged_widgets
    );
    println!(
        "tagged pages publishing widgets their structure left out: {} ({} widget(s))",
        census.tagged_with_unreached, census.tagged_unreached_widgets
    );
    print_witnesses(
        "a tagged page publishing widgets its structure left out",
        &census.tagged_unreached,
    );
    report_tagging(census);
    print_witnesses("panicked", &census.panicked);
}

/// The last lines of [`report`]: ADR 1381's widgets published twice, which of ADR 1393's four
/// answers the empty pages were, and whether every `Form` element naming a widget crossed with a
/// name (ADR 1394).
fn report_tagging(census: &Census) {
    print_witnesses(
        "a widget published both as an element and in the list",
        &census.widgets_twice,
    );
    println!(
        "tagged pages whose structure reaches none of their content: {} ({} in documents \
         claiming /MarkInfo /Marked true)",
        census.unreached_pages, census.unreached_marked
    );
    print_witnesses(
        "a page answered as the wrong one of Tagging's four",
        &census.mistagged,
    );
    print_witnesses("a tagged page answered before it was read", &census.unread);
    println!(
        "Form elements naming a widget: {} ({} with no name)",
        census.forms,
        census.forms_unnamed.len()
    );
    print_witnesses(
        "a Form element naming a widget crossing with no name",
        &census.forms_unnamed,
    );
    println!(
        "fields published with a value: {} ({} holding characters)",
        census.valued, census.valued_filled
    );
    println!(
        "field characters with extents: {} ({} filled fields with none)",
        census.field_characters,
        census.filled_unplaced.len()
    );
    print_witnesses(
        "a filled field whose characters have no place",
        &census.filled_unplaced,
    );
    println!(
        "elements named by their /T: {} ({:?})",
        census.titled, census.titled_roles
    );
    println!(
        "elements a host is told no standard namespace defines: {} on {} tagged pages",
        census.undefined_roles.values().sum::<usize>(),
        census.pages_with_undefined_roles
    );
    print_names(&census.undefined_roles);
    println!(
        "elements their namespace does not define, over each tagged document's tree: {}",
        census.outside_their_namespace.values().sum::<usize>()
    );
    print_names(&census.outside_their_namespace);
    println!(
        "PDF 2.0 types stating no namespace, read as PDF 2.0's: {}",
        census.read_as_pdf_2_0.values().sum::<usize>()
    );
    print_names(&census.read_as_pdf_2_0);
    println!(
        "elements whose role map returned before a standard type, over each tagged document's \
         tree: {}",
        census.circular_roles.values().sum::<usize>()
    );
    print_names(&census.circular_roles);
    println!(
        "Private elements withheld, over each tagged document's tree: {} ({} elements and {} \
         content items below them)",
        census.private_elements, census.withheld_elements, census.withheld_items
    );
    print_witnesses(
        "a document stating a Private element",
        &census.private_documents,
    );
}

/// Folds one document's counts by name into the population's.
fn add_counts(
    into: &mut std::collections::BTreeMap<String, usize>,
    from: std::collections::BTreeMap<String, usize>,
) {
    for (name, count) in from {
        let entry = into.entry(name).or_default();
        *entry = entry.saturating_add(count);
    }
}

/// Prints a count by name, the commonest first, [`WITNESSES`] of them.
fn print_names(counts: &std::collections::BTreeMap<String, usize>) {
    let mut ranked: Vec<(&String, &usize)> = counts.iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(left.1).then_with(|| left.0.cmp(right.0)));
    for (name, count) in ranked.iter().take(WITNESSES) {
        println!("    {name}: {count}");
    }
    if ranked.len() > WITNESSES {
        println!(
            "    … and {} more names",
            ranked.len().saturating_sub(WITNESSES)
        );
    }
}

/// Fails the gate if this build cannot reach the sandboxed image decoder.
///
/// `CCITTFaxDecode`, `JBIG2Decode` and `JPXDecode` are decoded by a separate program, and Cargo
/// does not build another package's binaries when it tests this one (trap 10). A build without
/// it draws every other image and none of those three, so what follows would be a measurement of
/// the build rather than of the tree — which is exactly what moved the accessibility census's
/// ratchet by nine elements while four rounds read the difference as something else
/// (ADR 0557, trap 16).
#[expect(
    clippy::panic,
    reason = "a gate that cannot decode the images it is measuring must stop rather than \
              print a number about a different program"
)]
fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!(
            "the sandboxed image decoder is not available, so the counts below would be \
             wrong: {error}"
        );
    }
}
/// Every document in the corpus this program refuses to open, and why.
///
/// Named rather than counted: a ceiling of one could not tell a document that started refusing
/// from one that stopped, and both are findings. `encrypted-attachment.pdf` states no §7.6.6
/// `/AuthEvent`, so Table 25's default `DocOpen` requires the key before the document opens (ADR
/// 1040), and it is not here because the key is published and `corpus_passwords.rs` holds it
/// (ADR 1534).
const REFUSED_OPEN: [&str; 1] = [
    // `/Encrypt` does not resolve to a dictionary, so §7.6.1's handler cannot be chosen.
    "PDFBOX-4352-0.pdf",
];

/// Every document whose first page the standard defines to be missing, so that nothing of it is on
/// the screen and a screen reader is answered no page.
///
/// `issue15716.pdf` states `/Size 8` and its one page is object 10. ISO 32000-2 §7.5.5, Table 15:
///
/// > Any object in a cross-reference section whose number is greater than this value shall be
/// > ignored and defined to be missing by a PDF reader.
///
/// The root's `/Kids` therefore names §7.3.10's null object, and `pdf-model`'s corpus gate names the
/// document for the same reason (ADR 5933, `doc/questions/A2196`). Held in both directions: a page
/// that goes missing from another document, and an answer for this one, each fail by name.
const NO_PAGE: [&str; 1] = ["issue15716.pdf p1"];

/// The instrument. Ignored: minutes over every document this project holds, every page of the
/// tagged ones — run it deliberately, under the gates profile or in release.
#[test]
#[ignore = "corpus-scale; every page of every tagged document — run explicitly, in release"]
fn what_a_screen_reader_is_told_about_every_document() {
    require_the_sandbox();
    let Some(files) = population() else {
        panic!(
            "neither doc/pdf.js nor doc/'s specifications are on disk: run `git submodule \
             update --init doc/pdf.js`"
        );
    };
    let census = Mutex::new(Census::default());
    // The floors are folded a second time over the *tracked* documents alone. See `ratchet`: the
    // specifications under `doc/` are gitignored, so a sum that includes them is a sum only this
    // machine can reproduce.
    let tracked_census = Mutex::new(Census::default());
    let started = Instant::now();
    // Each document on a thread of its own rather than as an item of the pool's `par_iter`: a pool
    // thread waiting on a document's nested work (a JPEG decode, a render's strips) would run the
    // next document on top of it, and the interpreter's depth bound counts one per stack (ADR 3941,
    // ADR 4251).
    pdf_model::own_threads::map(
        &files,
        rayon::current_num_threads(),
        || (),
        |(), _, path| {
            let name = path.display().to_string();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| examine(path)));
            let mut one = match outcome {
                Ok(one) => one,
                Err(payload) => {
                    let what = payload
                        .downcast_ref::<&str>()
                        .map(ToString::to_string)
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "non-string panic payload".to_owned());
                    let mut one = Census::default();
                    one.panicked.push((name, what));
                    one
                }
            };
            if tracked(path)
                && let Ok(mut tracked_census) = tracked_census.lock()
            {
                tracked_census.absorb(one.clone());
            }
            if let Ok(mut census) = census.lock() {
                census.absorb(std::mem::take(&mut one));
            }
        },
    )
    .expect("the walk's threads start");
    let elapsed = started.elapsed();
    let census = census.into_inner().expect("reported through the census");
    let tracked_census = tracked_census
        .into_inner()
        .expect("reported through the census");
    report(&census, files.len(), elapsed.as_secs_f64());
    refuse_a_run_the_machine_decided();

    assert!(
        census.panicked.is_empty(),
        "principle 1: no panic on any input"
    );
    // ADR 0214's decision, asserted rather than counted: reading order is what §14.7 exists to
    // state, and a page whose document states none must say so instead of being given a guess.
    assert!(
        census.invented.is_empty(),
        "an untagged page was answered with structure: {:?}",
        census.invented
    );
    // ADR 1381's other half: a widget an element names is that element, and the list beside the
    // elements holds only the ones none names, so no field is announced twice.
    assert!(
        census.widgets_twice.is_empty(),
        "a widget was published both as an element and in the list: {:?}",
        census.widgets_twice
    );
    assert_eq!(
        census.no_page, NO_PAGE,
        "the pages the page tree counts and Table 15's /Size defines to be missing (ADR 5933)"
    );
    // ADR 1393's decision, asserted rather than counted: an empty list is three sentences, and a
    // tagged document's page answered as untagged would say the false one.
    assert!(
        census.mistagged.is_empty(),
        "a page was answered as the wrong one of Tagging's four: {:?}",
        census.mistagged
    );
    // ADR 1394's decision: a `Form` element whose content is a widget is a control, and a control
    // announced by no name is one a person cannot tell from its neighbours.
    assert!(
        census.forms_unnamed.is_empty(),
        "a Form element naming a widget crossed with no name: {:?}",
        census.forms_unnamed
    );
    // `TextLine`'s own invariant, over the whole population rather than over an example: the
    // characters' byte counts sum to the line's text. Every platform text interface indexes one
    // by the other, so a line that broke it would misplace a caret rather than fail.
    assert!(
        census.inconsistent_lines.is_empty(),
        "a line's characters and its text disagree: {:?}",
        census.inconsistent_lines
    );
    // ADR 1501's capability, held at zero once ADR 3097 laid out the last witness: a filled field
    // with no place for any character is a layout this program refused, which the witness names.
    assert!(
        census.filled_unplaced.is_empty(),
        "a filled field whose characters have no place: {:?}",
        census.filled_unplaced
    );
    let specifications: Vec<String> = files
        .iter()
        .filter(|path| !tracked(path))
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect();
    ratchet(
        &census,
        &tracked_census,
        files.iter().filter(|path| tracked(path)).count(),
        &specifications,
    );
}

/// The floors under the links and notes published beside a page's widgets, over the pages
/// `population` names.
fn links_and_notes_floors(census: &Census, population: &str, untagged: usize, tagged: usize) {
    gate_ratchet::floor(
        &format!("links and notes published on untagged pages{population}"),
        census.untagged_others,
        untagged,
    );
    gate_ratchet::floor(
        &format!("links and notes no element names, published on tagged pages{population}"),
        census.tagged_unreached_others,
        tagged,
    );
}

/// The second tier of `ratchet`'s floors, over the whole population.
///
/// # Why there are two tiers
///
/// The tracked floors above are honest and portable and **weak** — `doc/pdf.js`'s documents
/// contribute about 4,000 of the elements this census reaches and the specifications under
/// `doc/` contribute the other 212,000. That is not a flaw in the corpus; pdf.js's suite
/// collects rendering bugs, and tagged structure at this scale lives in documents somebody
/// published for accessibility. Restricting the ratchet to what every clone has would throw
/// away 97% of its reach, so the strong floors stay — gated on the documents they were measured
/// over actually being here, **by name**, which is the only guard that cannot be satisfied by a
/// coincidence of arithmetic.
///
/// Extra specifications are welcome and change nothing: a floor is a lower bound, and a
/// document that was not here when these were measured can only add. A *missing* one skips this
/// tier, loudly, naming what is absent — which is the behaviour the old `files < 988` guard was
/// reaching for and got wrong by counting instead of naming.
fn whole_population_floors(census: &Census, specifications: &[String]) {
    let absent: Vec<&&str> = RATCHETED_SPECIFICATIONS
        .iter()
        .filter(|name| !specifications.iter().any(|present| present == *name))
        .collect();
    if absent.is_empty() {
        // Every floor below counts the whole population, `RATCHETED_SPECIFICATIONS` included, so
        // a tagged text that joins `doc/` raises it the way every `doc/*.pdf` does (ADR 1075: the
        // bound sits beside the population it admits; trap 43). Each is the population the run
        // read with `ITU-T-H.264-202606.pdf` — tagged, 854 pages, every one answering — and the
        // untagged `ISO-IEC-14496-12-2012.pdf` among the specifications (ADR 3634). The two
        // header floors count a cell once rather than once per page it is reached from (ADR 1151).
        // Every floor below that rose with ADR 4265 was measured in one run of the
        // tree that also carries ADR 4263's text: `IOGP-373-07-02-2026-07-v74.pdf`'s 211 answering
        // pages, their elements, cells, lines and characters, and two of its pages that reach none
        // of their content.
        // 115 → 116 with ADR 4265: `IOGP-373-07-02-2026-07-v74.pdf` joined `doc/` on 2026-11-28
        // carrying a `/StructTreeRoot`, and is named below so that a disk without it skips the tier.
        gate_ratchet::floor(
            "documents with structure, whole population",
            census.with_structure,
            116,
        );
        gate_ratchet::floor(
            "pages that answer at all, whole population",
            census.answered_pages,
            3724,
        );
        gate_ratchet::floor("elements reached, whole population", census.nodes, 383_002);
        gate_ratchet::floor(
            "§14.9.3's /Alt carried, whole population",
            census.substituted,
            688,
        );
        gate_ratchet::floor("elements placed, whole population", census.placed, 19_533);
        // ADR 2334: the same two elements of `issue17147.pdf`, counted here in the whole population.
        gate_ratchet::floor(
            "elements placed by their own marks, whole population",
            census.derived,
            330_274,
        );
        // ADR 2977: a header scoped to the other axis is stepped over by §14.8.4.8.3's search
        // (Errata Collection 3 Issue #200) rather than ending it, so the eligible headers beyond
        // it are found — 107 more cells with headers and 107 more associations, the tracked ones
        // unchanged, between 7471eeff and 0ebbf41b, whose one change to the search is that ADR's.
        gate_ratchet::floor(
            "cells with headers, whole population",
            census.header_cells,
            28_320,
        );
        gate_ratchet::floor(
            "header associations, whole population",
            census.header_associations,
            41_254,
        );
        gate_ratchet::floor("§12.7.5's controls, whole population", census.controls, 281);
        gate_ratchet::floor(
            "elements that are annotations, whole population",
            census.annotations,
            18_520,
        );
        // ADR 1490: the readback's word gaps measured in text space, A/B on one build, gave 269
        // more elements a line of their own text, 260 more lines and 5 more characters. ADR 1515:
        // a code inside §14.9.4's replacement reads back as the whole replacement rather than
        // whatever bytes of it its cut readback had covered, A/B'd on one build — 13 965 more
        // elements, 13 417 more lines, 14 081 more characters, the word gaps' own rule moving none.
        gate_ratchet::floor(
            "elements a caret reaches, whole population",
            census.with_lines,
            207_695,
        );
        // ADR 3013's lines in `/K` order: 138 more over the population, the same characters; and
        // ADR 2976's structure element `/ActualText` placed once, at its first content item:
        // `Well-Tagged-PDF-WTPDF-1.0.pdf`, which states the entry 1 101 times, most of them a single
        // space, reads 56 fewer lines and 92 fewer characters. A/B'd per document against 7471eeff;
        // no other document's characters moved.
        // 348 214 → 343 504 with ADR 9764, the same characters: 3 335 of them are the turned table
        // headings of `ITU-T-H.264-202606.pdf`, which were a line a letter.
        // ADR 11418: a line stands on its baseline whatever its fonts reach below it, and a smaller
        // mark raised or lowered beside a word is in the word's line, so words in another font and
        // formulas with their indices are no longer cut. Half of what came together is the formulas
        // of `IOGP-373-07-02-2026-07-v74.pdf`.
        gate_ratchet::floor("lines, whole population", census.lines, 321_969);
        // ADR 2086: a code whose span is the span of the line's last character is that character,
        // so §14.9.4's replacement is spoken once rather than once per code it covers — 126 fewer
        // characters over the population, the same lines and elements. ADR 2976, above: 92 fewer.
        // ADR 11418: a replacement whose codes are no longer cut into lines is spoken once for them:
        // eight in the contents of ISO/TS 32001 and 32002, and the four the tracked floor names.
        gate_ratchet::floor("characters, whole population", census.characters, 9_193_384);
        // `issue21579.pdf` and `encrypted-attachment.pdf` open with the passwords
        // `corpus_passwords.rs` publishes (ADRs 1377 and 1534), so each one's untagged page is in
        // this population as it is in the tracked one.
        // 891 → 892 with ADR 1723: a text note with no `/Popup` now has a window of its own, so a page
        // whose only annotation is such a note answers where it answered nothing. 892 → 893 when
        // `doc/pima7667-2001.pdf`, an untagged document, joined the population (ADR 1942's round).
        // 893 → 894 when `doc/XFA-3_3.pdf`, the untagged XFA 3.3 specification, joined it (A633;
        // with the file set aside the census reads 893 again). 894 → 900 when the six ETSI texts
        // A713 placed in `doc/` joined it — TR 102 272, TS 119 172-1 to -4 and TS 119 172-4 v1.2.1,
        // each untagged; they are licensed and kept outside the tree like the other specifications
        // here, so a clone without them reads 894 and this floor is skipped by name. 900 → 901 when
        // `doc/ETSI_TS_119_312_v2.1.1.pdf`, which A856 placed and which is untagged, joined it.
        gate_ratchet::floor(
            "untagged pages answering honestly, whole population",
            census.untagged_honest,
            902,
        );
        // ADR 3993's count, new with it: the untagged pages whose text crosses in drawing order.
        // The rest of the 902 draw no text a caret could stand on.
        // 598 → 597 with ADR 7149: all the text of `issue11144_reduced.pdf` stands on a layer that is off.
        gate_ratchet::floor(
            "untagged pages publishing their text in drawing order, whole population",
            census.untagged_drawn,
            597,
        );
        // ADR 1369's two counts, new with it, over the whole population.
        gate_ratchet::floor(
            "untagged pages whose fields are controls, whole population",
            census.untagged_with_widgets,
            87,
        );
        gate_ratchet::floor(
            "an untagged page's widgets published, whole population",
            census.untagged_widgets,
            386,
        );
        // ADR 1381's two counts, new with it: a tagged page's widgets its structure left out.
        gate_ratchet::floor(
            "tagged pages publishing widgets their structure left out, whole population",
            census.tagged_with_unreached,
            44,
        );
        // 120 → 123 with ADR 1653: a root `/AcroForm /Fields` omits is recovered, its widgets published.
        gate_ratchet::floor(
            "a tagged page's unreached widgets published, whole population",
            census.tagged_unreached_widgets,
            123,
        );
        // ADR 10055's two counts, over the whole population.
        links_and_notes_floors(census, ", whole population", 402, 6400);
        // ADR 1393's two counts, new with it, over the whole population.
        gate_ratchet::floor(
            "tagged pages whose structure reaches none of their content, whole population",
            census.unreached_pages,
            65,
        );
        gate_ratchet::floor(
            "of those, in documents claiming /Marked true, whole population",
            census.unreached_marked,
            15,
        );
    } else {
        println!(
            "the whole-population floors are skipped: {} of the specifications they were measured \
         over are not on this disk ({absent:?}) — `doc/environment.md` says where they come \
         from, and they are gitignored on purpose",
            absent.len()
        );
    }
}

/// The specifications the whole-population floors in `ratchet` were measured over.
///
/// `.gitignore` excludes every one of these — licensed to a single reader, or (ETSI's) carrying a
/// notice that forbids reproducing them (ADR 1085) — so a clone has none of them and the second
/// tier of floors is skipped there, by name and out loud. Adding a specification to `doc/` needs no
/// change here: a floor is a lower bound and a new document can only raise it. Removing one does
/// need a change, which is the point.
const RATCHETED_SPECIFICATIONS: &[&str] = &[
    "ETSI_TR_102_272_v1.1.1.pdf",
    "ETSI_TS_119_172-1_v1.1.1.pdf",
    "ETSI_TS_119_172-2_v1.1.1.pdf",
    "ETSI_TS_119_172-3_v1.1.1.pdf",
    "ETSI_TS_119_172-4_v1.1.1.pdf",
    "ETSI_TS_119_172-4_v1.2.1.pdf",
    "ETSI_TS_119_312_v2.1.1.pdf",
    "ICC-1_1998-09.pdf",
    "ICC.1-2022-05.pdf",
    "ICC.2-2023.pdf",
    "IOGP-373-07-02-2026-07-v74.pdf",
    "ISO-14289-1-2014-sponsored.pdf",
    "ISO-14289-2-2024-sponsored.pdf",
    "ISO-15076-1-2010.pdf",
    "ISO-16684-1-2012.pdf",
    "ISO-IEC-14496-12-2012.pdf",
    "ISO-IEC-15444-1-2016.pdf",
    "ISO-IEC-15444-1-2019.pdf",
    "ISO-TS-32004-2024_sponsored.pdf",
    "ISO-TS-32005-2023-sponsored.pdf",
    "ISO_32000-2_sponsored_EC3.pdf",
    "ISO_IEC 15444.pdf",
    "ISO_TS_32001-2022_sponsored_EC3.pdf",
    "ISO_TS_32002-2022_sponsored_EC3.pdf",
    "ISO_TS_32003-2023_sponsored.pdf",
    "ITU-T-H.264-202606.pdf",
    "PDF-Declarations.pdf",
    "PDF20_AN001-BPC.pdf",
    "PDF20_AN002-AF.pdf",
    "PDF20_AN003-ObjectMetadataLocations.pdf",
    "PDF32000_2008.pdf",
    "Tagged-PDF-Best-Practice-Guide.pdf",
    "TechNote0010.pdf",
    "Well-Tagged-PDF-WTPDF-1.0.pdf",
    "icc_1_2001-12.pdf",
];

/// Every page whose file names elements for it and whose answer is empty, by name.
///
/// One page, and the file is why. `bug1365930.pdf`'s structure tree root names one child, a
/// `Document` element, and that element states no `/K` at all — where Table 355 makes `/K` "[t]he
/// children of this structure element". So the two chains the document states about itself
/// disagree: §14.7.5.4's parent tree names two elements for page 1 and §14.7.2's `/K` reaches
/// neither, because the only element it reaches is childless. ADR 0325's second case runs the whole-tree walk for exactly this disagreement
/// and it answers nothing, because the root names nothing. Held here rather than counted for
/// `NO_PARENT_KEY_SILENT`'s reason, and it is here rather than in *that* list because the census
/// reads the parent tree's array and can say which of the two silences it is (ADR 1151).
const NAMED_BUT_SILENT: &[&str] = &["bug1365930.pdf p1"];

/// Every page whose answer is cut at [`ANSWER_BOUND`], by name.
///
/// One page, and the file is why. §14.7.5.3 requires an object content item to be "identified in
/// the structure element's K entry by an object reference dictionary" and this document states no
/// `/K` on any of the 32 768 `Link` elements its annotations' `/StructParent` entries name — so
/// every one of them is an element with nothing under it, the page's subtree is four times what
/// `viewer_core::accessibility::MAX_NODES` admits, and the walk fills the bound before it can
/// prune. Naming it here is the whole of what this gate asks: the answer is cut, and it is cut
/// *out loud* rather than passing as a page with no structure (ADR 1151).
const AT_BOUND: &[&str] = &["bug1978317.pdf p1"];

/// Every page the whole-tree fallback answers nothing for, by name.
///
/// Held as names rather than as a count because the population is not fixed: see `ratchet`. A name
/// absent from a run is not a failure — the specifications under `doc/` are gitignored and a fresh
/// clone has none of them. A page *not* in this list is, and has to be argued for.
const NO_PARENT_KEY_SILENT: &[&str] = &[
    // `T-REC-X.690-202102.pdf` page 8 (a fetched specification under `doc/`, so a corpus
    // document, trap 43): a tagged document whose page 8 states no /StructParents
    // and none of whose 3115 elements is on that page — the honest empty answer, the ICC.1 shape.
    "T-REC-X.690-202102.pdf p8",
    // `ISO-CD-18619-2013.pdf` page 7 (a fetched draft under `doc/`, ADR 1253, so a corpus
    // document): the same shape — a tagged document whose page 7
    // states no /StructParents and none of whose 461 elements is on that page (trap 43).
    "ISO-CD-18619-2013.pdf p7",
    "bug1755507.pdf p1",
    "bug816075.pdf p1",
    "comments.pdf p1",
    "comments.pdf p10",
    "comments.pdf p11",
    "comments.pdf p12",
    "comments.pdf p13",
    "comments.pdf p14",
    "comments.pdf p2",
    "comments.pdf p3",
    "comments.pdf p4",
    "comments.pdf p5",
    "comments.pdf p7",
    "comments.pdf p8",
    "comments.pdf p9",
    "issue17671.pdf p1",
    "tracemonkey_with_annotations.pdf p10",
    "tracemonkey_with_annotations.pdf p11",
    "tracemonkey_with_annotations.pdf p12",
    "tracemonkey_with_annotations.pdf p13",
    "tracemonkey_with_annotations.pdf p14",
    "tracemonkey_with_annotations.pdf p2",
    "tracemonkey_with_annotations.pdf p3",
    "tracemonkey_with_annotations.pdf p4",
    "tracemonkey_with_annotations.pdf p5",
    "tracemonkey_with_annotations.pdf p6",
    "tracemonkey_with_annotations.pdf p7",
    "tracemonkey_with_annotations.pdf p8",
    "tracemonkey_with_annotations.pdf p9",
    "tracemonkey_with_editable_annotations.pdf p1",
    "tracemonkey_with_editable_annotations.pdf p10",
    "tracemonkey_with_editable_annotations.pdf p11",
    "tracemonkey_with_editable_annotations.pdf p12",
    "tracemonkey_with_editable_annotations.pdf p14",
    "tracemonkey_with_editable_annotations.pdf p2",
    "tracemonkey_with_editable_annotations.pdf p3",
    "tracemonkey_with_editable_annotations.pdf p4",
    "tracemonkey_with_editable_annotations.pdf p5",
    "tracemonkey_with_editable_annotations.pdf p6",
    "tracemonkey_with_editable_annotations.pdf p7",
    "tracemonkey_with_editable_annotations.pdf p8",
    "tracemonkey_with_editable_annotations.pdf p9",
    // The specifications under `doc/`, which `.gitignore` excludes: present on this
    // machine, absent in a fresh clone, and named here for the same reason (ADR 0962).
    "ISO-14289-2-2024-sponsored.pdf p50",
    // `IOGP-373-07-02-2026-07-v74.pdf`'s first and last pages (ADR 4265): neither states
    // /StructParents, and the fallback's tree of 33 992 elements is past the walk's bound, ADR
    // 0325's residue, as `ISO_32000-2_sponsored_EC3.pdf`'s are.
    "IOGP-373-07-02-2026-07-v74.pdf p1",
    "IOGP-373-07-02-2026-07-v74.pdf p213",
    "ISO-TS-32004-2024_sponsored.pdf p24",
    "ISO-TS-32004-2024_sponsored.pdf p7",
    "ISO-TS-32005-2023-sponsored.pdf p48",
    "ISO-TS-32005-2023-sponsored.pdf p7",
    "ISO_32000-2_sponsored_EC3.pdf p1002",
    "ISO_32000-2_sponsored_EC3.pdf p1020",
    "ISO_TS_32001-2022_sponsored_EC3.pdf p13",
    "ISO_TS_32001-2022_sponsored_EC3.pdf p8",
    "ISO_TS_32002-2022_sponsored_EC3.pdf p13",
    "ISO_TS_32002-2022_sponsored_EC3.pdf p8",
    "ISO_TS_32003-2023_sponsored.pdf p7",
    "icc_1_2001-12.pdf p4",
    "icc_1_2001-12.pdf p5",
    "icc_1_2001-12.pdf p6",
    "icc_1_2001-12.pdf p7",
];

/// The tracked population's widget floors: ADR 1369's untagged pages and ADR 1381's tagged ones.
fn widget_floors(tracked_census: &Census) {
    // ADR 1369: an untagged page's fields published as controls, beside the untagged sentence rather
    // than instead of it. Both counts are new with that decision; the honest count did not move.
    gate_ratchet::floor(
        "untagged pages whose fields are controls",
        tracked_census.untagged_with_widgets,
        87,
    );
    gate_ratchet::floor(
        "an untagged page's widgets published",
        tracked_census.untagged_widgets,
        386,
    );
    // ADR 1381: a tagged page's widgets no element names, published after its elements. Both
    // counts are new with that decision, and no existing floor moved: a widget an element names
    // is still that element and nothing else.
    gate_ratchet::floor(
        "tagged pages publishing widgets their structure left out",
        tracked_census.tagged_with_unreached,
        7,
    );
    // 82 → 85 with ADR 1653: a root field `/AcroForm /Fields` omits is recovered from the pages its
    // widgets are on, so three widgets of such roots on tagged pages are published where they were
    // nobody's.
    gate_ratchet::floor(
        "a tagged page's unreached widgets published",
        tracked_census.tagged_unreached_widgets,
        85,
    );
    // ADR 10055's two counts, over the same pages.
    links_and_notes_floors(tracked_census, "", 401, 4160);
    // ADR 1393's two counts, new with it: a tagged document's page its structure reaches nothing
    // on says so instead of calling the document untagged. No existing floor moved: the honest
    // untagged count reads documents with no `/StructTreeRoot`, which this does not touch.
    gate_ratchet::floor(
        "tagged pages whose structure reaches none of their content",
        tracked_census.unreached_pages,
        44,
    );
    gate_ratchet::floor(
        "of those, in documents claiming /Marked true",
        tracked_census.unreached_marked,
        3,
    );
    // ADR 1394's population: every one of these is named now, and every one crossed with an empty
    // name before it (272 of 272), which `forms_unnamed` holds at zero.
    gate_ratchet::floor("Form elements naming a widget", tracked_census.forms, 281);
    // ADR 1405's population, new with that decision: every one of these crossed with an empty name
    // before it, because `/T` was read for a `Form` alone. Measured as 5 `Part`, 10 `TOCI`, 2 `TOC`
    // and 3 `Formula`; no corpus `Sect` states a title over no text of its own, so the region it
    // becomes is held by `viewer-core`'s fixture rather than by this floor (trap 8).
    gate_ratchet::floor("elements named by their /T", tracked_census.titled, 20);
    // ADR 1489's population, new with that decision: a text field or a combo box published with
    // what it shows, whether an element names its widget or the page's list carries it. Every one
    // crossed with no value before it, so a screen reader was told the field was empty.
    // Measured at 545, 80 of them holding characters: most fields of the population are empty.
    // 545 → 548 with ADR 1653: the fields of a root `/AcroForm /Fields` omits are published too.
    gate_ratchet::floor("fields with a value published", tracked_census.valued, 557);
    // ADR 1501's population, new with that decision: a character of a field's value with the box
    // §12.7.4.3's layout gave its glyph, which is what AT-SPI's `GetCharacterExtents` answers with.
    // Every one crossed with no place before it. Measured at 1571. The node carries the value as
    // the field displays it (ADR 1617), so a formatted field has the characters its format adds.
    // 1571 → 1588 with ADR 1653: the characters of a recovered root's fields are published too.
    // 1588 → 1592 with ADR 3097: `PDFBOX-3148-2-fuzzed.pdf`'s four digits, whose `/DA` font's
    // program will not read, are laid out in its substitute, so every filled field has places.
    // 1592 → 1614 with ADR 4263: a symbolic `TrueType` font's codes read back as the names its
    // ignored `/Encoding` writes, where they read as (3, 0) keys in the Private Use Area before.
    gate_ratchet::floor(
        "field characters with extents",
        tracked_census.field_characters,
        1614,
    );
}

/// The ratchet, which is what ADR 0323 called this instrument's verdict shape.
///
/// # Why the numbers may be written down here and nowhere else
///
/// `CLAUDE.md`'s rule is that a fact a command can print is not written down — and a ratchet is
/// the exception it names, because a floor is not a *report* of a count but the previous run's
/// count used as a *bound*. The same shape `pdf-model`'s text-extraction gate has carried since
/// ADR 0333. What must not appear is these numbers in an instruction file, and they do not.
///
/// # Why now, and not in the round that built the census
///
/// ADR 0323's rule: an instrument's counts enter a gate only once they have held across rounds.
/// They have — every one of them held across the rounds that added the caret without moving
/// anything else (ADR 0425) — and this is `doc/todo/05`'s third instrument being closed rather
/// than a new promise.
///
/// # Which way each number moves
///
/// A **capability** count may only rise: elements reached, elements placed, cells given headers,
/// somewhere a caret can stand. A **defect** count may only fall: a page whose file names elements
/// for it and that answers nothing, an answer cut at the bound, a document that will not open.
/// Trap 5's amendment applies to the first kind and not to the second — a rise in a capability
/// count is always welcome, and a *fall* is what this catches.
///
/// # The population is checked before the counts are, and the floors' is the tracked one
///
/// Every floor here is a sum over documents, so it means something only against the population it
/// was measured over — comparing a smaller one would fail for the one reason that is not a
/// regression. That guard has been here since ADR 0421 put the same one under the selection
/// verdict's judged set — **and its threshold used to be a
/// count of the whole population, which was wrong in a way that disabled the floors everywhere but
/// one machine.**
///
/// `population()` walks two directories: the `doc/pdf.js` submodule, pinned by commit and identical
/// in every clone, and `doc/` itself, which holds the specifications this project has bought and
/// which `.gitignore` excludes. The threshold was 988 — the submodule's documents *plus fourteen
/// bought specifications that happened to be on this disk the day it was measured*. The submodule
/// alone is fewer than that. So on any clone without those files — which is every other clone, and
/// CI — the guard fired, the floors were skipped, and the gate printed one line and exited 0. **A
/// capability floor that runs on one machine is not a gate**, and this one has never run anywhere
/// else.
///
/// So the floors are folded over the **tracked** documents alone and compared against a threshold
/// counting only those. The specifications are still walked, still reported, and still bound by
/// every check below that is population-independent; they are simply not summed into a number that
/// has to mean the same thing tomorrow. This is ADR 0970's rule reaching the other half of the same
/// instrument: a count over a population somebody else can change is not a ratchet.
fn ratchet(
    census: &Census,
    tracked_census: &Census,
    tracked_files: usize,
    specifications: &[String],
) {
    /// How many **tracked** documents the floors below were measured over — `doc/pdf.js`'s, and
    /// nothing `.gitignore` excludes.
    const TRACKED_POPULATION: usize = 974;

    if tracked_files < TRACKED_POPULATION {
        println!(
            "not ratcheted: {tracked_files} tracked documents against the {TRACKED_POPULATION} \
             the floors were taken over — `git submodule update --init doc/pdf.js`"
        );
        return;
    }
    // A capability may only rise. Each is one line of `report` above.
    gate_ratchet::floor(
        "documents with structure",
        tracked_census.with_structure,
        90,
    );
    gate_ratchet::floor(
        "pages that answer at all",
        tracked_census.answered_pages,
        132,
    );
    // `pr20043.pdf`'s `Annot`, whose `/K` is an object reference to an annotation the page's own
    // `/Annots` does not list, is not counted: it is placeless because `annotation_rectangles`
    // holds the page's annotations and not that one, and outside the page's subtree because
    // §14.7.5.4's parent tree is read (ADR 1151).
    gate_ratchet::floor("elements reached", tracked_census.nodes, 4068);
    gate_ratchet::floor("§14.9.3's /Alt carried", tracked_census.substituted, 21);
    gate_ratchet::floor("elements placed", tracked_census.placed, 446);
    // ADR 2334: two elements whose only marks were glyph contours at a single point, which draw
    // nothing on any rasteriser, stopped being placed by them when ADR 2330 made such a glyph the
    // blank glyph; a mark that draws nothing is not a content rectangle (§14.8.3.3).
    gate_ratchet::floor(
        "elements placed by their own marks",
        tracked_census.derived,
        2639,
    );
    gate_ratchet::floor("cells with headers", tracked_census.header_cells, 58);
    gate_ratchet::floor(
        "header associations",
        tracked_census.header_associations,
        72,
    );
    gate_ratchet::floor("§12.7.5's controls", tracked_census.controls, 281);
    gate_ratchet::floor(
        "elements that are annotations",
        tracked_census.annotations,
        424,
    );
    // ADR 1515: a code inside §14.9.4's replacement reads back as the whole replacement, A/B'd on
    // one build — two more elements a line of their own text, one more line, three characters.
    gate_ratchet::floor("elements a caret reaches", tracked_census.with_lines, 1384);
    // ADR 3013: an element's own lines and its children stand in `/K` order, so a line of the page
    // holding content from both sides of a child is two lines in the tree — 19 more lines, the
    // same characters, A/B'd per document against 7471eeff (`bug1997343.pdf` 15, `bug2009627.pdf`,
    // `bug1937438_from_word.pdf` 1 each, `bug1937438_af_from_latex.pdf` 2).
    // 2502 → 2326 with ADR 9764: a line runs in any direction, so text turned on the page is a line
    // and no longer one line a character: 112 of the 176 are `issue14497.pdf`'s and 53
    // `pr20043.pdf`'s. The same characters and the same elements.
    // ADR 11418: a line stands on its baseline, with the smaller marks raised or lowered beside it:
    // words in another font, footnote numbers and exponents are in their lines. The four characters
    // are `bug1997343.pdf`'s logotypes, whose one §14.9.4 replacement was spoken once for each line
    // the letters of the logotype were cut into.
    gate_ratchet::floor("lines", tracked_census.lines, 2241);
    gate_ratchet::floor("characters", tracked_census.characters, 31_432);
    // §7.6.6's `/AuthEvent` is read against Table 25, whose next sentence is "if authorization
    // fails, the event shall fail". `encrypted-attachment.pdf` states no `/AuthEvent`, so Table
    // 25's default `DocOpen` requires the key before the document opens (ADR 1040); the key is
    // published, `corpus_passwords.rs` holds it, and its one untagged page is counted here like
    // `issue21579.pdf`'s (ADRs 1377 and 1534, trap 43's bound beside the population it admits).
    gate_ratchet::floor(
        "untagged pages answering honestly",
        tracked_census.untagged_honest,
        878,
    );
    widget_floors(tracked_census);

    whole_population_floors(census, specifications);

    // A defect class may only fall. The first two are already empty and stay so; the other two are
    // populations with a number, and each has its own entry in `doc/todo/31`. `report` above names
    // every page in either list, so the count here is the whole of what a failure needs to add.
    // **Held by name, and it has one member.** A count of zero was what this class carried while
    // §14.7.5.4's array went unread on most of the tagged corpus — the page below was in
    // `NO_PARENT_KEY_SILENT` instead, because nothing could say what the parent tree named for it.
    // Naming it is the stronger gate of the two: a page that joins the class has to be argued for,
    // and a page that *leaves* it is as much a finding as one that joins.
    let contradicted: Vec<_> = census
        .named_but_silent
        .iter()
        .filter(|(where_, _)| !NAMED_BUT_SILENT.contains(&where_.as_str()))
        .collect();
    assert!(
        contradicted.is_empty(),
        "pages whose file names elements for them and whose answer is empty, and which are not in \
         `NAMED_BUT_SILENT`: {contradicted:?}"
    );
    // **Held by name rather than by count, because one page is in it on purpose.** A page whose
    // own subtree is larger than `ANSWER_BOUND` cannot be answered completely, and answering it
    // with what fits is the decision ADR 0325 took — so what this gate owes is that the page is
    // *named* instead of the truncation passing as a page with nothing to say. A page that joins
    // this class has to be argued for; a name absent from a run proves nothing, for
    // `NO_PARENT_KEY_SILENT`'s reason.
    let unbounded: Vec<_> = census
        .at_bound
        .iter()
        .filter(|(where_, _)| !AT_BOUND.contains(&where_.as_str()))
        .collect();
    assert!(
        unbounded.is_empty(),
        "answers cut at viewer-core's node bound which are not in `AT_BOUND`: {unbounded:?}"
    );
    // **This one is held by name rather than by count, and the count is why.** Its population is
    // `population()`'s `read_dir` of `doc/`, which holds the specifications this project has
    // bought — and those are gitignored, so a neighbouring round that downloads one changes this
    // number without touching a line of code. Sixteen of the entries below are such files. The
    // literal here was 56 and had been moved by downloads more than once before anybody noticed;
    // what failed the run that found it was four pages of a profile specification fetched the day
    // before, which is ADR 0962's subject arriving at a *ceiling* instead of at a floor.
    //
    // A count over a population two things can change is not a ratchet. A **set of names** is:
    // a page that joins the class has to be argued for, and a name that is simply *absent* — the
    // fresh clone, which has none of `doc/`'s specifications — proves nothing and fails nothing.
    // That is the shape the oracle's contradicted pages already use.
    let unnamed: Vec<_> = census
        .no_parent_key_silent
        .iter()
        .filter(|(where_, _)| !NO_PARENT_KEY_SILENT.contains(&where_.as_str()))
        .collect();
    assert!(
        unnamed.is_empty(),
        "pages with no /StructParents whose fallback answered nothing, and which are not in \
         `NO_PARENT_KEY_SILENT`: {unnamed:?}"
    );
    // A count could not tell a document that started refusing from one that stopped, so the
    // population is named. Each entry is a document this program cannot open at all, with the
    // reason it gives — a document leaving this list is as much a finding as one joining it.
    let refused: std::collections::BTreeSet<&str> = census
        .refused_open
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    let expected: std::collections::BTreeSet<&str> = REFUSED_OPEN.iter().copied().collect();
    assert_eq!(
        refused, expected,
        "the documents this program will not open have changed; `REFUSED_OPEN` names what is \
         expected and why, and {:?} is what the census found",
        census.refused_open
    );
}

/// One tagged document through the whole census, un-ignored, so the classification cannot rot
/// between explicit runs.
///
/// `structure_simple.pdf` is the smallest corpus document that states a structure tree, and what
/// it pins is the shape of the answer rather than a count: the document is counted as structured,
/// its page answers, and no class of silence is entered.
#[test]
fn the_census_reads_a_tagged_document_as_structured_and_answering() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/structure_simple.pdf");
    assert!(
        path.exists(),
        "doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`"
    );
    let census = examine(&path);
    assert_eq!(census.with_structure, 1, "the document states a tree");
    assert_eq!(census.structured_pages, 1, "one page, and it was visited");
    assert_eq!(census.answered_pages, 1, "and it answered");
    assert!(census.nodes > 0, "with elements");
    assert_eq!(census.named_but_silent, [] as [(String, String); 0]);
    assert_eq!(census.no_parent_key_silent, [] as [(String, String); 0]);
    assert_eq!(census.untagged_pages, 0, "it is not in that population");
    // And a caret reaches its words. The count is not pinned — that is the ratchet's business —
    // but "some element of a document that draws text has a line" is the shape of the answer,
    // and a page that lost every line would still pass every assertion above it.
    assert!(
        census.with_lines > 0 && census.characters > 0,
        "a tagged page that draws text answers with somewhere for a caret to stand"
    );
}

/// An untagged document through the whole census, un-ignored: its page publishes its text in the
/// order the page draws it, and nothing else (`doc/questions/A1193`, ADR 3993).
///
/// `tracemonkey.pdf` states no `/StructTreeRoot` and no `/Threads`, so its first page is in
/// §14.8.2.5.1's page content order. What is pinned is the shape: the page is counted untagged,
/// still answers no element, and carries text a caret can stand on.
#[test]
fn the_census_reads_an_untagged_document_in_drawing_order() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/tracemonkey.pdf");
    assert!(
        path.exists(),
        "doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`"
    );
    let census = examine(&path);
    assert_eq!(census.with_structure, 0, "the document states no tree");
    assert!(
        census.untagged_pages > 0,
        "its pages are in the untagged population"
    );
    assert_eq!(
        census.untagged_honest, census.untagged_pages,
        "and each still answers no element"
    );
    assert_eq!(census.invented, [] as [(String, String); 0]);
    assert_eq!(
        census.untagged_drawn, census.untagged_pages,
        "every untagged page that draws text publishes it"
    );
    assert_eq!(
        census.untagged_threaded, 0,
        "the document states no article thread"
    );
    assert!(
        census.untagged_drawn_characters > 0,
        "and a caret has somewhere to stand"
    );
    assert_eq!(census.inconsistent_lines, [] as [(String, String); 0]);
}

/// And a tagged document whose page encloses something this program refused, un-ignored.
///
/// The class the ignored census above prints per page, pinned on the one corpus document that
/// exercises it **without** depending on `pdf-sandbox-worker`: `issue8702.pdf` names an
/// `/XObject` its own resource dictionary does not define — §7.8.3 obliges it to — so
/// `Unsupported::MissingResource` is raised inside two of the page's marked-content sequences,
/// whatever else the build can decode.
///
/// Two assertions, and the second is the one trap 11 asks for. The count of elements enclosing a
/// refusal is not zero, which is the whole chain — the interpreter's note counter, `MarkedSpan::
/// enclosed_a_refusal`, `AccessibilityNode::enclosed_a_refusal`, this census — working end to
/// end. And **no** element of this page is both placeless and enclosing a refusal, because both
/// of these drew text as well: the class claims enclosure rather than cause, and a condition that
/// fired on "the page reported something" would have named them here.
#[test]
fn the_census_names_an_element_that_encloses_something_the_page_refused() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/issue8702.pdf");
    assert!(
        path.exists(),
        "doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`"
    );
    let census = examine(&path);
    assert!(
        census.refused > 0,
        "§7.8.3's undefined /XObject is refused inside this page's sequences, and the tree says so"
    );
    assert!(
        census.placeless_and_refused.is_empty(),
        "these elements drew text of their own, so they have a place: {:?}",
        census.placeless_and_refused
    );
}

/// And the file whose widgets state none of Table 359's keys, un-ignored.
///
/// `prefilled_f1040.pdf` states 242 widget annotations and 242 `Form` elements whose `/K` is an
/// object reference naming one of them, and not one of those annotations carries the
/// `/StructParent` that table requires "for all objects that are structural content items". So
/// §14.7.5.4 cannot name their elements for the page, and what reaches them is §14.7.5.3's
/// direction — Table 368's "[i]n a tagged PDF, Form shall be used for each PDF widget annotation
/// that belongs to the real content of the document" is why this file gets a search and a page of
/// silent links does not (ADR 1151).
///
/// The three numbers are this document's own, through the same boundary every count above comes
/// through: what a screen reader is told about it, and what the fix to §14.7.5.4's array would
/// have cost if the route this pins had not been built with it.
#[test]
fn the_census_keeps_the_widgets_of_a_file_that_omits_their_parent_key() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/prefilled_f1040.pdf");
    assert!(
        path.exists(),
        "doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`"
    );
    let census = examine(&path);
    assert_eq!(census.nodes, 1248, "elements reached over its two pages");
    assert_eq!(census.controls, 242, "§12.7.5's controls, one per widget");
    assert_eq!(
        census.annotations, 242,
        "elements whose content is an annotation"
    );
    assert!(census.at_bound.is_empty(), "its tree is 1922 elements");
}

/// And an untagged one, which is 885 of the corpus's 974: the honest empty answer, counted as
/// honest rather than as a defect.
#[test]
fn the_census_reads_an_untagged_document_as_honestly_silent() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/basicapi.pdf");
    assert!(
        path.exists(),
        "doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`"
    );
    let census = examine(&path);
    assert_eq!(census.with_structure, 0);
    assert_eq!(census.untagged_pages, 1, "page one alone answers for it");
    assert_eq!(census.untagged_honest, 1);
    assert_eq!(census.invented, [] as [(String, String); 0]);
}

/// Refuses to judge a run in which the wall clock refused an image decode, after its figures are
/// printed and before anything is asserted of them.
///
/// A decode the machine stalled past `pdf-sandbox`'s wall-clock ceiling leaves its image undrawn
/// for a reason the load decided, so the pages that held it measure the machine and not the tree,
/// and a verdict on them would report a change no commit made (ADR 3133, ADR 3149).
fn refuse_a_run_the_machine_decided() {
    let refused = pdf_model::image::wall_clock_refusals();
    assert!(
        refused == 0,
        "{refused} image decodes in this run were refused by the wall clock, not by their \
         processor budget: the machine stalled the decoder, so the figures above measure the load \
         and are not judged; run it again on a quieter machine (ADR 3149)"
    );
}
