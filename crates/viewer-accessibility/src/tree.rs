//! The structure of every page on the screen, as an [`accesskit::TreeUpdate`].
//!
//! # The shape
//!
//! ```text
//! Window          the window, named as its title bar is
//!  └ PdfRoot      the document
//!     ├ Document  a page: §12.4.2's label where it has one, its number where it has not
//!     │  └ …      §14.7's elements, parent-first, in §14.8.2.5's logical order
//!     │     └ …   each element's own text as [`Role::TextRun`], one per line — see below
//!     ├ Status    what this reader could not draw on that page — only when something was
//!     ├ Document  the next page Table 29's arrangement is showing, if it shows one
//!     └ …
//! ```
//!
//! # A column is several page nodes, not one longer page
//!
//! Table 29's five continuous arrangements put several pages in one window, and each of them
//! crosses as a page node of its own with a band of identifiers of its own (`Band`). Two
//! reasons, and neither is convenience. **§14.7's tree does not compose**: a page's elements are
//! reached through §14.7.5.4's structural parent tree keyed by that page's own `/StructParents`,
//! two pages that share an ancestor each answer with it, and §14.8.2.5 states an order *within* a
//! structure tree and none between two pages — so a merged list would say a section twice and
//! could not say which came first. **And a page is what a person navigates**: §12.4.2 makes a
//! page something a document *names*, so a client that has just read the end of one page is
//! entitled to be told that what follows is page 4 rather than more of page 3.
//!
//! The root has to be [`accesskit::Role::Window`]: `accesskit_atspi_common` treats the root
//! specially and only for that role, and a tree whose root is anything else appears on the bus
//! without the frame an assistive technology looks for.
//!
//! # A caret, and the one node that may carry it
//!
//! A structure element crossed as a node with a name, so an assistive technology could read a
//! paragraph and could not move through it. Moving by character, by word or by line, and saying
//! where the caret is, is `org.a11y.atspi.Text`, and AccessKit builds that interface out of
//! [`Role::TextRun`] children carrying each character's length, position and width — which this
//! program has, one per character code, since ADR 0118's text layer.
//!
//! **Which node gets the interface is AccessKit's decision and not this crate's, and it is the
//! whole reason the page is a [`Role::Document`].** `accesskit_consumer::Node::supports_text_ranges`
//! is
//!
//! ```text
//! (self.is_text_input() || matches!(self.role(), Role::Label | Role::Document | Role::Terminal))
//!     && self.text_runs().next().is_some()
//! ```
//!
//! so **no role any §14.8.4 type maps to can carry it**: not `Paragraph`, not `Heading`, not
//! `Cell`. Putting the interface on the paragraphs would mean mapping `P` to `Label`, which trades
//! the vocabulary §14.8.4 spends five tables defining for a platform interface — the opposite of
//! the trade ADR 0338 made when it refused to call a signature field a button. So the interface
//! goes on the **page**, which is this program's own node rather than a structure element's: it
//! was an unnamed group standing between the document and its elements, and AT-SPI's
//! `DocumentFrame` is what a text-bearing document container is there. Every element keeps the
//! role §14.8.4 gives it, and the caret crosses the page in §14.8.2.5's logical order because
//! that is the order the runs are in.
//!
//! `common_filter` answers `ExcludeNode` for a [`Role::TextRun`], so **not one of the runs appears
//! on the bus**: the tree an assistive technology walks is the same tree it walked before, with an
//! interface on it that was not there. What this does not do is give each *element* its own text
//! interface — a client asking a paragraph for `org.a11y.atspi.Text` still gets nothing, and that
//! is the platform's answer rather than this one's. `doc/todo/31` records it as owed upstream,
//! beside `Table`, `TableCell` and the relation set.
//!
//! # What a client may ask a node to do
//!
//! A tree that only *says* things invites nothing (ADR 0425). Three [`Action`]s are declared, each
//! on the condition that makes it answerable rather than on the role that suggests it:
//!
//! | action | on | because |
//! |---|---|---|
//! | [`Action::ScrollIntoView`] | an element with a place | a scroll takes a rectangle, and an element with no place names none |
//! | [`Action::Click`] | an element whose content is an annotation | §12.5.1: "\[w]hen the user activates the annotation by clicking it, it exhibits its associated object" |
//! | [`Action::SetTextSelection`] | the page, where it has runs | the interface a caret moves through is on this node and nowhere else, for the reason above |
//!
//! **Two of the three would arrive whether or not they were declared**, which is why declaring
//! them is about honesty rather than about capability: `accesskit_atspi_common` offers
//! `Component.ScrollTo` to any node with bounds and `Text.SetCaretOffset` to whatever supports
//! text ranges, both without consulting the action set. Only [`Action::Click`] is gated on the
//! declaration — it is what puts `org.a11y.atspi.Action` on the node at all. So the tree now
//! invites exactly what it answers, and [`crate::Bridge::requested`] turns each into a place.
//!
//! # What a page that is not tagged says
//!
//! Most of this project's corpus documents state no structure tree at all
//! (`tools/state.sh accessibility` counts them), and §14.7 leaves a producer free to say
//! nothing. What crosses then is a sentence saying so, in this program's own
//! words, and **the page's text in an order the standard itself defines** rather than one this
//! reader guesses (`doc/questions/A1193`, ADR 3993): §14.8.2.5.1's page content order, the
//! sequence the content stream draws in, or §12.4.3's article order where a thread has beads on
//! the page. The text is runs directly under the page node, so the caret interface reaches it,
//! and the sentence says which order it is in and that the author did not state it as a reading
//! order. **No structure is invented over it**: no paragraph, no heading and no role, because
//! logical order is precisely what §14.7 exists to state, and a guessed one would be presented in
//! the place a person is entitled to expect the author's answer. The same text in the same order is
//! what a sighted reader selects and copies.
//!
//! **A tagged document's page with no elements says something else** (ADR 1393): the document
//! states a structure (§14.7.2) and none of it reaches this page, and where its `/MarkInfo` claims
//! a tagged PDF (§14.8.1) the sentence says the producer left the page's content out. The untagged
//! sentence is kept for the document that states none, because only of that one is it true. **The
//! page's text follows that sentence all the same**, in the order an untagged page's does and with
//! the same disclaimer (`doc/questions/A1675`, ADR 4464): the structure states nothing of this
//! page, so the drawing order stands beside no order the author gave, and the sentence before it
//! still says what the document left out.
//!
//! **Its fields are published all the same** (ADR 1369), after that sentence and as siblings of
//! it: each widget annotation as the control its §12.7.5 field type is, named by Table 226's
//! `/TU` or its §12.7.4.2 name, declaring the click a tagged page's `Form` declares. A field is
//! content a person acts on rather than text to be read in order, and the order they arrive in is
//! §12.5.1's tab order — the one the page states for its annotations — so nothing is invented.
//!
//! # What this program refused
//!
//! A page with an unreported gap is one thing; a page whose text is not drawn at all is another,
//! and a reader that says nothing about it to the one person who cannot see the page is lying by
//! omission. `viewer_core::Query::Reports` already answers with what the current page could not
//! draw, in the words `viewer_core::report` chose for a person — the same sentences the title bar
//! counts and the terminal prints. They go into the tree as a [`accesskit::Role::Status`] group,
//! which is AT-SPI's `StatusBar`: advisory, findable, and not an alert that interrupts.
//!
//! **A page whose structure was read in part says so in the same group** (ADR 8974). Each bound
//! the walk applies is this reader's and not §14.7.2's, so a page read up to one is a prefix of
//! what its author stated, and a screen reader handed the prefix alone would present it as the
//! page. `viewer_core::PageStructure::cut` names the bound, and the group says what it cost; a
//! disagreement between the parent tree and the `/K` chain is said as the recovery it is.

use std::collections::BTreeSet;

use accesskit::{
    Action, Affine, Color, Node, NodeId, Rect, Role, TextAlign, TextDecorationStyle, TextDirection,
    Toggled, Tree, TreeId, TreeUpdate, VerticalOffset,
};
use pdf_model::quoting::{ADDRESS, quoted_within};
use pdf_model::structure::{ArtifactKind, Nonstandard, StandardType, TextDecoration, TextPosition};
use viewer_core::{AccessibilityNode, LineAlignment, LinkTarget};
use viewer_host::plain::plain;
use viewer_host::untrusted;

/// The window, and the root of the tree.
const ROOT: NodeId = NodeId(0);
/// The document inside it.
const DOCUMENT: NodeId = NodeId(1);
/// The page node of the first page on the screen.
const PAGE: u64 = 2;
/// The group holding what that page could not draw.
const STATUS: u64 = 3;
/// The first identifier a structure element may take, within one page's band.
///
/// Above the four fixed ones with room to spare, so that adding a fixed node later does not
/// renumber every element in a tree an assistive technology is already holding.
const ELEMENT_BASE: u64 = 16;
/// The first identifier a report may take, within one page's band.
///
/// Above `viewer_core`'s own bound on how many structure elements one page answers with
/// ([`viewer_core::StructureCut::NODES`]), so the two ranges cannot meet however many elements a
/// page has. A confined worker's answer past that bound is refused where it is decoded.
const REPORT_BASE: u64 = 1_000_000;
/// The first identifier a line of text may take, within one page's band.
///
/// A range of its own above the reports', for the reason [`ELEMENT_BASE`] has one: a page's lines
/// are counted in thousands where its elements are counted in tens, and a scheme that derived a
/// line's identifier from its element's would have to bound the lines per element to stay
/// injective.
const RUN_BASE: u64 = 2_000_000;
/// How many of a page's reports are items of their own. The rest are counted in one more.
///
/// A choice: nobody listens to a thousand sentences, and the reports' range must end below
/// [`RUN_BASE`].
const MOST_REPORTS: usize = 1000;
/// How far a page's unreached widgets are moved inside its band, past every element's identifier.
///
/// Above [`ELEMENT_BASE`] plus `viewer_core`'s bound on a page's elements, and that bound again
/// below [`REPORT_BASE`], so a
/// widget's identifier meets neither an element's nor a report's (ADR 1369).
const WIDGETS: u64 = 100_000;
/// How far apart two pages' identifier bands are.
///
/// **Table 29's continuous arrangements are what made this necessary**: a column publishes one
/// page node per page on the screen and every identifier under it has to be distinct from every
/// other page's, so each page is given a band of its own and the four ranges above are offsets
/// inside it. The first page's band starts at zero, so a `SinglePage` tree carries exactly the
/// identifiers it carried before — a client holding one across a layout change sees the page it
/// was reading keep its nodes.
///
/// Wide enough that no page can reach the next band: a page's elements are bounded by
/// `viewer_core`, its reports by [`MOST_REPORTS`] and its runs by the characters it drew, and 2^32 is four billion of them
/// on a page whose text is measured in thousands. [`ceiling`] is where that is enforced rather
/// than asserted.
const BAND: u64 = 1 << 32;

/// One page's identifier band: the four ranges above, offset by which page on the screen it is.
#[derive(Debug, Clone, Copy)]
struct Band(u64);

impl Band {
    /// The band of the `slot`th page on the screen, counting from zero.
    fn of(slot: usize) -> Self {
        Self(u64::try_from(slot).unwrap_or(u64::MAX).saturating_mul(BAND))
    }

    /// The page node itself.
    fn page(self) -> NodeId {
        NodeId(self.0.saturating_add(PAGE))
    }

    /// The group holding what the page could not draw.
    fn status(self) -> NodeId {
        NodeId(self.0.saturating_add(STATUS))
    }

    /// The identifier one of the answer's elements takes.
    fn element(self, index: usize) -> NodeId {
        NodeId(
            self.0
                .saturating_add(ELEMENT_BASE)
                .saturating_add(ceiling(index)),
        )
    }

    /// The band a page's unreached widgets are built in: this one, moved past every element.
    ///
    /// [`elements`] builds a widget exactly as it builds a `Form` element, and takes its
    /// identifiers from [`Self::element`]; moving the band by [`WIDGETS`] is what keeps the two
    /// ranges apart without a second copy of that walk. The moved band's reports are never taken,
    /// and its runs — what a text field holds (ADR 1489) — continue the page's count rather than
    /// restarting it, so they take no identifier the page's own runs took.
    fn widgets(self) -> Self {
        Self(self.0.saturating_add(WIDGETS))
    }

    /// The identifier one of the status group's items takes.
    fn report(self, index: usize) -> NodeId {
        NodeId(
            self.0
                .saturating_add(REPORT_BASE)
                .saturating_add(ceiling(index)),
        )
    }

    /// The identifier one node below an element takes: a line's run, or what a control holds
    /// ([`held`]).
    fn run(self, allocated: u64) -> NodeId {
        NodeId(
            self.0
                .saturating_add(RUN_BASE)
                .saturating_add(allocated.min(BAND - RUN_BASE - 1)),
        )
    }
}

/// An offset held inside a band, so that a page can never reach the next page's identifiers.
///
/// A clamp rather than an `assert`: this is a tree handed to an assistive technology and a panic
/// there would take the window with it, while two nodes sharing an identifier would put a page's
/// text under another page in silence. The bound is unreachable by any document — it is four
/// billion elements or runs on one page — and it is here because "unreachable" is a claim about
/// documents that exist rather than about documents that can be written.
fn ceiling(index: usize) -> u64 {
    u64::try_from(index)
        .unwrap_or(u64::MAX)
        .min(BAND - RUN_BASE - 1)
}
/// How many characters one [`Role::TextRun`] may hold.
///
/// AccessKit's word starts are indices into the run's characters, held in a `u8`, so a run of more
/// than this could not state where its later words begin. See [`runs`].
const MAX_RUN: usize = u8::MAX as usize;

/// What the host knows about the window and the pages in it, which is everything this crate needs.
///
/// Borrowed throughout: the caller has all of it already, and a tree is built on a page change
/// rather than on a frame.
#[derive(Debug, Clone, Copy)]
pub struct DocumentView<'a> {
    /// What the window is called — §12.2's `/DisplayDocTitle` having already been obeyed.
    pub window: &'a str,
    /// What the document is called.
    pub document: &'a str,
    /// How many pages the document has.
    pub pages: usize,
    /// The viewport, in device pixels — which is the space every `quads` is in.
    pub viewport: (f32, f32),
    /// Where the viewport's top-left corner sits in the window, in device pixels: the document
    /// node's transform, so that a client is told every node's place in the window (ADR 1516).
    pub origin: (f32, f32),
    /// The pages Table 29's arrangement is showing, in page order.
    ///
    /// **One entry, and only one, under `SinglePage`** — and several under the five continuous
    /// arrangements, which is what this type exists for: a screen reader handed the current page's
    /// tree while the window shows four is being told the document is one page long, and it is the
    /// person who cannot see the other three who would never find out.
    pub shown: &'a [PageView<'a>],
}

/// What the host knows about one page on the screen.
#[derive(Debug, Clone, Copy)]
pub struct PageView<'a> {
    /// Which page this is, counting from zero.
    pub page: usize,
    /// §12.4.2's page label, where the document states one.
    pub label: Option<&'a str>,
    /// Where this page sits in the viewport, `[x0, y0, x1, y1]` in device pixels.
    ///
    /// What `viewer_core::Query::PageGeometry` answers, mapped to two corners. A page rather than
    /// the whole window, because under a column two page nodes with the window's extents would be
    /// two nodes claiming the same place and a client asking where it is reading would be told
    /// "everywhere".
    pub bounds: [f32; 4],
    /// §14.7's elements for this page, parent-first, as `viewer_core::Query::AccessibilityTree`
    /// answers for it.
    pub nodes: &'a [AccessibilityNode],
    /// The page's annotations no element of [`Self::nodes`] reaches, as
    /// `viewer_core::PageStructure::widgets` answers them (ADRs 1369, 1381, 10055).
    ///
    /// Published after the sentence saying the page is untagged, and on a tagged page after the
    /// structure's own elements, which already carry every annotation they name.
    pub widgets: &'a [AccessibilityNode],
    /// Which of four answers [`Self::nodes`] is, as `viewer_core::PageStructure::tagging` states
    /// it: an empty list is a different sentence on a document that states no structure, on one
    /// whose structure reaches nothing here, and on a page not read yet (ADR 1393).
    pub tagging: viewer_core::Tagging,
    /// What this page could not draw, as `viewer_core::Query::Reports` answers.
    pub reports: &'a [String],
    /// What this page could not be *read* as, as `viewer_core::Query::Readback` answers.
    ///
    /// **The half of the same omission that had no channel.** The reports above are what the
    /// interpreter could not draw; this is the text a person who cannot see the page is being
    /// spoken *short* of, on a page that drew perfectly — ISO 32000-2 §9.10.2's own "there is no
    /// way to determine what the character code represents", counted. It is not a report and must
    /// not become one (ADR 0422), and it belongs here for the reason the reports do: the person
    /// for whom the picture is no answer is the one entitled to know the words are missing.
    ///
    /// [`std::default::Default::default`] is a page whose every code was named and drawn, which is most of them.
    pub readback: pdf_model::content::Shortfall,
}

/// What a page's structure answer says beside its nodes, indexed as [`DocumentView::shown`] is.
///
/// Kept beside [`PageView`] rather than in it, for the reason [`build_drawn`] gives: a caller with
/// nothing of the kind to give — a test of the structure, a host drawing the tree before the page
/// is read — states nothing, and [`Self::default`] is that nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct PageNotes<'a> {
    /// An untagged page's text in the order the page draws it, as
    /// `viewer_core::PageStructure::drawn` answers it (ADR 3993).
    pub drawn: Option<&'a viewer_core::DrawnText>,
    /// Which bounds cut the page's structure, as `viewer_core::PageStructure::cut` answers it, said
    /// in the page's status group (ADR 8974).
    pub cut: viewer_core::StructureCut,
    /// The annotation §12.5.1's input focus is on, as `viewer_core::Query::Focus` answers it,
    /// where this tree is what says so: the page's node that is that annotation takes the tree's
    /// focus, and where no page has one the window does (ADR 10055).
    pub focused: Option<pdf_syntax::ObjectId>,
}

/// Builds the whole tree, which is what an assistive technology is handed when it attaches.
///
/// A full tree every time rather than a difference: `accesskit::ActivationHandler` requires one
/// on activation, a page turn replaces every node anyway, and the alternative — remembering which
/// nodes changed — would be a second model of the page kept beside the first one.
#[must_use]
pub fn build(view: &DocumentView) -> TreeUpdate {
    build_drawn(view, &[])
}

/// Where an assistive technology's click on each element that is an annotation lands: the
/// element's node in [`build`]'s update, and [`AccessibilityNode::annotation_place`], the
/// annotation's own place rather than the element's (ADR 8567).
///
/// §12.5.1: "\[w]hen the user activates the annotation by clicking it, it exhibits its associated
/// object". The node's bounds are the element's place, the union of its marks a magnifier wants,
/// and its middle can lie between a wrapped link's two lines or on a `Form`'s caption rather than
/// its widget. Kept beside the update rather than in it, because AccessKit's node has a place and
/// no second one.
#[must_use]
pub fn click_places(view: &DocumentView) -> Vec<(NodeId, [f32; 4])> {
    let mut places = Vec::new();
    for (slot, shown) in view.shown.iter().enumerate() {
        for (id, node) in annotations(Band::of(slot), shown) {
            if let Some(place) = node.annotation_place {
                places.push((id, place));
            }
        }
    }
    places
}

/// The annotation each published element is, for a host that presses it by name rather than by place.
pub(crate) fn annotations_shown(
    view: &DocumentView,
) -> std::collections::HashMap<NodeId, pdf_syntax::ObjectId> {
    view.shown
        .iter()
        .enumerate()
        .flat_map(|(slot, shown)| annotations(Band::of(slot), shown))
        .filter_map(|(id, node)| Some((id, node.annotation?)))
        .collect()
}

/// The table and the place in it of each published cell (§14.8.4.8.3), which the update does not carry
/// because the bus it was made for has nowhere to put them (`doc/todo/31`).
pub(crate) fn cells_shown(
    view: &DocumentView,
) -> std::collections::HashMap<NodeId, (NodeId, viewer_core::TableCell)> {
    view.shown
        .iter()
        .enumerate()
        .flat_map(|(slot, shown)| {
            let band = Band::of(slot);
            shown
                .nodes
                .iter()
                .enumerate()
                .filter_map(move |(index, node)| {
                    let cell = node.cell?;
                    Some((band.element(index), (band.element(cell.table), cell)))
                })
        })
        .collect()
}

/// Each node of a page that is an annotation, with the identifier it is published under: the
/// elements', then those no element reaches, whose band [`widget_nodes`] builds them in.
fn annotations<'a>(
    band: Band,
    shown: &PageView<'a>,
) -> impl Iterator<Item = (NodeId, &'a AccessibilityNode)> {
    let numbered = |band: Band, nodes: &'a [AccessibilityNode]| {
        nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.annotation.is_some())
            .map(move |(index, node)| (band.element(index), node))
    };
    numbered(band, shown.nodes).chain(numbered(band.widgets(), shown.widgets))
}

/// The published node that is the annotation §12.5.1's focus is on, or the root: `TreeUpdate`
/// must name a node it holds, and an element spoken for by a substitution above it, or an
/// annotation of a page not on the screen, is none.
fn focus(view: &DocumentView, noted: &[PageNotes<'_>], published: &[(NodeId, Node)]) -> NodeId {
    view.shown
        .iter()
        .zip(noted)
        .enumerate()
        .filter_map(|(slot, (shown, note))| Some((slot, shown, note.focused?)))
        .flat_map(|(slot, shown, focused)| {
            annotations(Band::of(slot), shown)
                .filter(move |(_, node)| node.annotation == Some(focused))
        })
        .map(|(id, _)| id)
        .find(|id| published.iter().any(|(held, _)| held == id))
        .unwrap_or(ROOT)
}

/// [`build`], with each untagged page's text in the order the page draws it
/// (`doc/questions/A1193`, ADR 3993).
///
/// `drawn` is indexed as [`DocumentView::shown`] is, and an entry that is missing or `None`
/// publishes what [`build`] publishes. Separate from [`PageView`] so that a caller with no text to
/// give — a test of the structure, a host drawing the tree before the page is read — states nothing
/// about it, and `viewer_core::PageStructure::drawn` says when there is text.
#[must_use]
pub fn build_drawn(view: &DocumentView, drawn: &[Option<&viewer_core::DrawnText>]) -> TreeUpdate {
    let notes: Vec<PageNotes<'_>> = drawn
        .iter()
        .map(|drawn| PageNotes {
            drawn: *drawn,
            ..PageNotes::default()
        })
        .collect();
    build_noted(view, &notes)
}

/// What one page's nodes have taken so far, for the ones below its elements.
#[derive(Default)]
struct Allocated {
    /// How many nodes were built below the elements, which is what numbers the next.
    nodes: u64,
    /// How many of them are a choice field's options.
    options: usize,
    /// Whether an option was left out because the page had
    /// [`viewer_core::StructureCut::OPTIONS`] of them already.
    options_cut: bool,
}

impl Allocated {
    /// The number of the next node.
    fn next(&mut self) -> u64 {
        let next = self.nodes;
        self.nodes = next.saturating_add(1);
        next
    }

    /// Whether the page may hold one more option. `viewer_core` answers with no more than the
    /// page's bound of them, and the tree is held to it here too: every widget of a field shows
    /// all of its options, so what an answer says of a page is not what bounds its nodes (ADR
    /// 9762).
    fn option(&mut self) -> bool {
        if self.options >= viewer_core::StructureCut::OPTIONS {
            self.options_cut = true;
            return false;
        }
        self.options = self.options.saturating_add(1);
        true
    }
}

/// [`build`], with what each page's structure answer said beside its nodes: an untagged page's
/// text (ADR 3993), the bounds that cut a tagged one's (ADR 8974), and the annotation the
/// keyboard's focus is on (ADR 10055).
///
/// `noted` is indexed as [`DocumentView::shown`] is, and a missing entry is [`PageNotes::default`].
#[must_use]
pub fn build_noted(view: &DocumentView, noted: &[PageNotes<'_>]) -> TreeUpdate {
    let mut nodes: Vec<(NodeId, Node)> = Vec::new();
    let mut children: Vec<NodeId> = Vec::new();

    // One page node per page the arrangement is showing, in page order, each with a band of
    // identifiers of its own. They are siblings under the document rather than one merged tree:
    // §14.7's structure is the document's, but the route to a page's elements is §14.7.5.4's
    // structural parent tree keyed by *that page's* `/StructParents`, and two pages' answers
    // share their ancestors — so a merge would state a section twice and §14.8.2.5 gives no
    // order between two pages to merge them in.
    for (slot, shown) in view.shown.iter().enumerate() {
        let band = Band::of(slot);
        let mut page = Node::new(Role::Document);
        page.set_label(page_name(shown, view.pages));
        page.set_bounds(Rect {
            x0: f64::from(shown.bounds[0]),
            y0: f64::from(shown.bounds[1]),
            x1: f64::from(shown.bounds[2]),
            y1: f64::from(shown.bounds[3]),
        });
        let before = nodes.len();
        let mut allocated = Allocated::default();
        let note = noted.get(slot).copied().unwrap_or_default();
        let text = note.drawn;
        // §14.9.2.3's default language, on the node an untagged page's runs and widgets stand
        // directly under, so that they inherit it as an element's runs inherit the element's
        // (ADR 9192). A tagged page's elements state their own, seeded from the same `/Lang`.
        if let Some(language) = text.and_then(|text| text.language.as_deref()) {
            page.set_language(language);
        }
        let roots = elements(shown, text, band, &mut nodes, &mut allocated);
        // §14.8.2.5's order as somewhere a caret may be *put*, which is the other half of the
        // interface ADR 0394 gave this node: `accesskit_atspi_common`'s `set_caret_offset` and
        // `set_selection` both raise [`Action::SetTextSelection`] on whatever carries the text,
        // and that is this node for the reason the module comment gives. Declared only where
        // there is something to put a caret in — an empty claim would be a client offered a caret
        // it cannot place. Asked of this page's own nodes, because a column's other pages have
        // theirs in the same list.
        if nodes
            .iter()
            .skip(before)
            .any(|(_, node)| node.role() == Role::TextRun)
        {
            page.add_action(Action::SetTextSelection);
        }
        page.set_children(roots);
        let cut = note.cut.with(viewer_core::StructureCut {
            options: allocated.options_cut,
            ..viewer_core::StructureCut::default()
        });
        // Every string this page's nodes carry is made one the bus can carry, and what that
        // replaced is said in the page's status group (ADR 4353).
        let mut replaced: usize = nodes
            .iter_mut()
            .skip(before)
            .map(|(_, node)| bus_safe(node))
            .sum();
        replaced = replaced.saturating_add(bus_safe(&mut page));
        replaced = shown
            .reports
            .iter()
            .map(|note| note.matches('\0').count())
            .fold(replaced, usize::saturating_add);
        nodes.push((band.page(), page));
        children.push(band.page());
        if !shown.reports.is_empty()
            || !shown.readback.is_whole()
            || replaced > 0
            || !cut.is_whole()
        {
            children.push(band.status());
            let said = nodes.len();
            let mut status = reports(shown, band, &mut nodes, replaced, cut);
            for (_, item) in nodes.iter_mut().skip(said) {
                bus_safe(item);
            }
            bus_safe(&mut status);
            nodes.push((band.status(), status));
        }
    }

    let mut document = Node::new(Role::PdfRoot);
    document.set_label(view.document);
    document.set_bounds(Rect {
        x0: 0.0,
        y0: 0.0,
        x1: f64::from(view.viewport.0),
        y1: f64::from(view.viewport.1),
    });
    if view.origin != (0.0, 0.0) {
        document.set_transform(Affine::translate((
            f64::from(view.origin.0),
            f64::from(view.origin.1),
        )));
    }
    document.set_children(children);
    // The two names are the host's, whatever page is shown, so what they lose is seen as the
    // replacement character itself rather than said on a page.
    bus_safe(&mut document);
    nodes.push((DOCUMENT, document));

    let mut root = Node::new(Role::Window);
    root.set_label(view.window);
    root.set_children(vec![DOCUMENT]);
    bus_safe(&mut root);
    nodes.push((ROOT, root));

    TreeUpdate {
        focus: focus(view, noted, &nodes),
        nodes,
        tree: Some(Tree::new(ROOT)),
        tree_id: TreeId::ROOT,
    }
}

/// What the page node is called.
///
/// §12.4.2's label where the document states one, because "\[e]ach page in a PDF document shall be
/// identified by an integer page index … \[i]t may also be identified by a page label" and a
/// document that numbers its front matter in roman numerals has said its third page is called
/// `iii`. The index is given beside it either way, because a person navigating needs to know how
/// far through the document they are and a label does not say.
fn page_name(view: &PageView, of: usize) -> String {
    let number = view.page.saturating_add(1);
    match view.label {
        Some(label) if !label.is_empty() => {
            format!("page {label} ({number} of {of})")
        }
        _ => format!("page {number} of {of}"),
    }
}

/// Appends §14.7's elements and answers with the ones the page node holds directly.
///
/// Two things happen here that the flat list does not state. **A substitution ends the walk**:
/// §14.9.3 makes `/Alt` "a complete (or whole) word or phrase substitution for the current
/// element", so an element stating one is published with that text and its descendants' text is
/// not — speaking both would speak the thing twice, once in the author's words and once in the
/// file's. What a person acts on below it is still published, after it ([`is_interactive`]). And **an element with nothing on this page never reaches here**, because
/// `viewer_core` prunes it.
///
/// `allocated` counts the nodes built *below* the elements — their text runs and what a control
/// holds — for the whole page, the unreached widgets included: a widget is built in a band moved
/// past the elements' identifiers, and continuing the page's count is what keeps that band's
/// runs off the identifiers the elements' runs already took.
fn elements(
    view: &PageView,
    drawn: Option<&viewer_core::DrawnText>,
    band: Band,
    out: &mut Vec<(NodeId, Node)>,
    allocated: &mut Allocated,
) -> Vec<NodeId> {
    // What each cell named as a header would be said as, built once for the whole page.
    let spoken = spoken_headers(view);
    // §14.8.5.5's continuation, turned round: the answer says which list each one continues, and
    // the relation this platform has runs the other way. See [`continued_by`].
    let continued_by = continued_by(view);
    let Publication {
        mut roots,
        children,
        published,
        released,
    } = publication(view, band);

    // The nodes themselves, in the same order, once every child list is complete.
    // Where each of them is, once for the page rather than once per node: the third of
    // `viewer_core::places`' three routes is a walk of the whole answer, so asking it per node
    // would be asking it n times over.
    let places = viewer_core::places(view.nodes);
    for (index, node) in view.nodes.iter().enumerate() {
        if !published.get(index).copied().unwrap_or(false) {
            continue;
        }
        let mapping = crate::role::map(
            node.standard.as_ref().map_err(|reason| *reason),
            &node.role,
            !node.name.trim().is_empty(),
            node.titled,
            node.header_scope,
            node.control.as_ref(),
        );
        let printed = printed(node);
        let mut built = Node::new(printed.map_or(mapping.role, |printed| printed.role));
        let named = printed_name(node, printed);
        if let Some(name) = named {
            say(&mut built, name);
            if !node.name.trim().is_empty() {
                built.set_value(node.name.as_str());
            }
        } else if mapping.speaks && !node.name.is_empty() {
            say(&mut built, &node.name);
        }
        // §14.8.4.5's `H` states no level of its own; the nesting the clause derives it from is
        // this page's answer, which carries every ancestor of an element it holds.
        let level = mapping.level.or_else(|| {
            matches!(node.standard, Ok(StandardType::UnnumberedHeading))
                .then(|| crate::role::unnumbered_heading_level(enclosing(view.nodes, index)))
        });
        if let Some(level) = level {
            built.set_level(usize::try_from(level).unwrap_or(usize::MAX));
        }
        // §12.7.5.2's two toggling buttons, whose state is half of what the control means. AT-SPI
        // reads this as the `checked` state, which is what a screen reader announces after the
        // control's name.
        if let Some(on) = mapping.toggled {
            built.set_toggled(if on { Toggled::True } else { Toggled::False });
        }
        if let Some(printed) = printed {
            built.set_read_only();
            if let Some(toggled) = printed.toggled {
                built.set_toggled(toggled);
            }
        }
        // Table 227's bits 1 and 2, which AT-SPI carries as the `read-only` and `required` states: a
        // field a person cannot change says so before they try, and one a submission will ask
        // for says so before it is sent (ADR 7407).
        if node.field_flags.read_only {
            built.set_read_only();
        }
        if node.field_flags.required {
            built.set_required();
        }
        let mut description: Vec<String> = Vec::new();
        if let Some((name, reason)) = mapping.unmapped {
            description.push(plain(&unmapped(&name, reason)).into_owned());
        } else if let Some(note) = mapping.note.filter(|_| printed.is_none()) {
            // What the platform's vocabulary could not carry, in the description rather than in
            // the name: it is about the *reading* of the cell and not what the cell says.
            description.push(plain(note).into_owned());
        }
        // §14.8.5.7's `/Summary` — "[a] summary of the table's purpose and structure", written
        // "[f]or use in non-visual rendering such as speech or braille" — on the same channel
        // as the headers below and for the same reason: the description is the one channel of
        // this platform that reaches a person, and the summary is *about* the table, so putting
        // it in the name would speak it as if the table's content said it. The word in front
        // says which kind of sentence is coming, exactly as the headers' prefix does.
        if let Some(summary) = node.summary.as_deref() {
            description.push(format!("summary: {summary}"));
        }
        description.extend(printed_note(node, named));
        description.extend(artifact(node));
        description.extend(continuation(node));
        description.extend(headers(node, &spoken));
        description.extend(leads_to(node, &mut built));
        if !description.is_empty() {
            built.set_description(description.join("; "));
        }
        if let Some(language) = node.language.as_deref() {
            built.set_language(language);
        }
        if let Some(bounds) = place(&places, index) {
            built.set_bounds(bounds);
            // **An element that has a place can be brought into view**, and that is the whole
            // condition: `Command::Scroll` takes a rectangle of the viewport and an element with no
            // place names none. AT-SPI reaches this through `Component.ScrollTo`, which the adapter
            // offers for any node with bounds whether or not the action is declared — so declaring
            // it is what stops the tree inviting a request it means to decline (trap 5), rather
            // than what makes the request possible.
            built.add_action(Action::ScrollIntoView);
        }
        // **And an element that *is* an annotation can be clicked.** §12.5.1: "[w]hen the user
        // activates the annotation by clicking it, it exhibits its associated object, such as by
        // opening a popup window displaying a text note." Table 368 gives three structure types
        // whose content is an annotation — `Link`, `Annot` and `Form` — and §14.7.5.3's object
        // reference is how each names one, which is exactly what
        // [`AccessibilityNode::annotation`] carries. A paragraph declares no click, because
        // clicking a paragraph does nothing and a declared action that does nothing is worse than
        // an absent one.
        if node.annotation.is_some() {
            built.add_action(Action::Click);
        }
        flows_to(&mut built, band, continued_by.get(index), &published);
        let kids: &[NodeId] = match children.get(index) {
            Some(list) => list,
            None => &[],
        };
        let mut below = in_k_order(node, kids, &mut built, band, mapping.speaks, allocated, out);
        // What a substitution kept of what it spoke for comes after what it says, in the order the
        // structure states it: §14.7's tree gives it no place among the substituted element's
        // content, because that content is not published.
        below.extend(released.get(index).into_iter().flatten().copied());
        if !below.is_empty() {
            built.set_children(below);
        }
        out.push((band.element(index), built));
    }

    if view.nodes.is_empty() {
        unstructured(view, drawn, band, out, &mut roots, allocated);
    } else if !view.widgets.is_empty() {
        // **A tagged page's widgets that no element names come after its elements** (ADR 1381).
        // Table 368 asks the producer for a `Form` element per widget of the real content; where
        // the structure left one out, the field is still §12.5.1's to click, and the place given
        // it is after everything the structure states, in §12.5.1's tab order — the one order the
        // page does state for it — rather than a place in a reading order the page never gave.
        roots.extend(widget_nodes(view, band, out, allocated));
    }
    roots
}

/// What ISO 32000-2 §14.8.5.6's attributes say a `Form` with no widget was, before its form was
/// flattened or printed. A widget says what it is itself. What was a field and is none now cannot
/// be changed, so the caller makes such a node read-only (ADR 9763).
fn printed(node: &AccessibilityNode) -> Option<crate::role::Printed> {
    let field = node.print_field.as_ref()?;
    if node.control.is_some() {
        return None;
    }
    crate::role::printed(field)
}

/// Says what a link does before a person follows it (ADRs 10606, 10718).
///
/// An address goes in the node's own property for one, which this platform offers as
/// `org.a11y.atspi.Hyperlink`'s `GetURI` and a screen reader speaks when it is asked for it. That
/// property is an address and nothing else, so a link that does anything besides leading to one says all it
/// does in one sentence of the description, in its order, which is what is answered here.
///
/// The address is the document's, so what reorders or hides the text around it is written as its
/// escape and its length is bounded, as in the question a host asks before opening one.
fn leads_to(node: &AccessibilityNode, built: &mut Node) -> Option<String> {
    let acts = node.link_target.as_ref()?.acts();
    let address = acts.iter().find_map(|act| match act {
        LinkTarget::Uri(uri) => Some(uri),
        _ => None,
    });
    if let Some(address) = address {
        built.set_url(untrusted::said(address, untrusted::SENTENCE_BYTES));
        // The property is a link's alone on this bus.
        if acts.len() == 1 && built.role() == Role::Link {
            return None;
        }
    }
    let said: Vec<String> = acts.iter().filter_map(does).collect();
    (!said.is_empty()).then(|| said.join(", then "))
}

/// One thing a link does, as the description says it.
fn does(act: &LinkTarget) -> Option<String> {
    Some(match act {
        LinkTarget::Uri(uri) => format!("leads to {}", quoted_within(uri, ADDRESS)),
        LinkTarget::Page(page) => format!("leads to page {}", page.saturating_add(1)),
        LinkTarget::File(file) => format!("leads to the file {}", quoted_within(file, ADDRESS)),
        LinkTarget::Submission(url) => {
            format!(
                "sends what is filled in here to {}",
                quoted_within(url, ADDRESS)
            )
        }
        LinkTarget::Import(file) => format!(
            "fills this form in from the file {}",
            quoted_within(file, ADDRESS)
        ),
        LinkTarget::Embedded(None) => "leads to a file embedded with this document".to_owned(),
        LinkTarget::Embedded(Some(file)) => {
            format!(
                "leads to a file embedded in the file {}",
                quoted_within(file, ADDRESS)
            )
        }
        LinkTarget::Article(None) => "leads to an article of this document".to_owned(),
        LinkTarget::Article(Some(file)) => {
            format!(
                "leads to an article in the file {}",
                quoted_within(file, ADDRESS)
            )
        }
        LinkTarget::Script => "runs a script of this document where that is allowed".to_owned(),
        LinkTarget::Here => "does something in this document".to_owned(),
        LinkTarget::More => "does more than is told here".to_owned(),
        // The core states no list inside a list.
        LinkTarget::InTurn(_) => return None,
    })
}

/// The name Table 383's `/Desc`, "\[t]he alternate name of the field", gives such an element.
///
/// §14.8.5.6 has the text that is the value of a text field be the content of the element, so where
/// the element holds that text the name is the attribute's and the text is the node's value. An
/// element that states a phrase of its own keeps it, and a button with text of its own keeps that.
fn printed_name(node: &AccessibilityNode, printed: Option<crate::role::Printed>) -> Option<&str> {
    let printed = printed?;
    let name = field_name(node)?;
    let free = printed.holds_text || node.name.trim().is_empty();
    (free && !node.substituted).then_some(name)
}

/// Table 383's `/Desc` for the node's description, where it is not the node's name.
fn printed_note(node: &AccessibilityNode, named: Option<&str>) -> Option<String> {
    if named.is_some() || node.control.is_some() {
        return None;
    }
    field_name(node).map(|name| format!("field: {name}"))
}

/// Table 383's `/Desc`, where an element states one that says something.
fn field_name(node: &AccessibilityNode) -> Option<&str> {
    let name = node.print_field.as_ref()?.description.as_deref()?;
    (!name.trim().is_empty()).then_some(name)
}

/// The page's annotations no element reaches, built by the same walk as a `Form` element in their
/// own band, and the identifiers of the ones at the top.
fn widget_nodes(
    view: &PageView,
    band: Band,
    out: &mut Vec<(NodeId, Node)>,
    allocated: &mut Allocated,
) -> Vec<NodeId> {
    let widgets = PageView {
        nodes: view.widgets,
        widgets: &[],
        ..*view
    };
    elements(&widgets, None, band.widgets(), out, allocated)
}

/// What a page with no elements publishes in place of §14.7's: one sentence saying why, the
/// page's text where no structure reaches it (ADRs 3993 and 4464), and its widget annotations
/// (ADR 1369).
fn unstructured(
    view: &PageView,
    drawn: Option<&viewer_core::DrawnText>,
    band: Band,
    out: &mut Vec<(NodeId, Node)>,
    roots: &mut Vec<NodeId>,
    allocated: &mut Allocated,
) {
    let id = band.element(0);
    let mut sentence = Node::new(Role::Label);
    // An untagged page and a tagged document's page its structure does not reach both publish
    // their text (`doc/questions/A1193` and A1675, ADRs 3993 and 4464); a page not read yet has
    // none to give, and `Reached` arrives here only with an empty list.
    let drawn = drawn.filter(|_| {
        matches!(
            view.tagging,
            viewer_core::Tagging::Untagged | viewer_core::Tagging::Unreached { .. }
        )
    });
    let said = match drawn {
        None => silence(view.tagging).to_owned(),
        Some(text) if view.tagging == viewer_core::Tagging::Untagged => {
            format!("{NO_STRUCTURE}; {}", in_drawing_order(text.order))
        }
        // ADR 1393's sentence first, unchanged, because it is about the document and stays true;
        // the order the text follows in is said after it, with the same disclaimer.
        Some(text) => format!(
            "{}; {}",
            silence(view.tagging),
            in_drawing_order(text.order)
        ),
    };
    say(&mut sentence, &plain(&said));
    out.push((id, sentence));
    roots.push(id);
    // **The page's text, as runs directly under the page node** (`doc/questions/A1193`, ADR
    // 3993): the same runs a tagged element's text is, so the caret interface reaches them, and no
    // node between them and the page, because a node there would be a paragraph or a heading
    // this page never stated. The sentence above says which order they are in.
    if let Some(text) = drawn {
        roots.extend(line_runs(&text.lines, band, allocated, out));
    }
    // **Its fields are not text, and they are published** (ADR 1369). A widget is content a
    // person acts on, and §12.5.1's click is one definition for the mouse and for this bus
    // (ADR 0425); what the page lacks is a reading order, and the order these arrive in is
    // §12.5.1's tab order, which the page states for its annotations. They are built by the
    // same walk as a `Form` element, in a band of their own so that no identifier meets the
    // sentence above or a tagged page's elements.
    if !view.widgets.is_empty() {
        roots.extend(widget_nodes(view, band, out, allocated));
    }
}

/// Why a page publishes no element, in this program's words — a statement about the *document*.
///
/// **Three different silences, and saying the first for all of them was a false sentence about a
/// tagged file** (ADR 1393). §14.7 leaves a producer free to state no structure, and that is the
/// first. A document whose catalog states a `/StructTreeRoot` has stated one (§14.7.2), and where
/// none of it reaches this page the person is owed that instead; where the catalog's `/MarkInfo`
/// also claims a tagged PDF (§14.8.1), §14.8.2.2.1 makes its structure encompass all real content,
/// so what this page holds beyond decoration is content the producer left out — a defect of the
/// file a person should hear as one. The third is this reader's own: a page not interpreted yet.
fn silence(tagging: viewer_core::Tagging) -> &'static str {
    match tagging {
        viewer_core::Tagging::Unreached { marked: true } => {
            "this document declares itself tagged (ISO 32000-2 §14.8.1), yet its logical \
             structure reaches none of this page's content, so this reader can offer no reading \
             order for the page's text; whatever on this page is not decoration, the document's \
             producer left out of its structure"
        }
        // `Reached` publishes its elements rather than a sentence, so it arrives here only with an
        // empty list, which `viewer_core` does not answer; what is true of it is that the document
        // states a structure.
        viewer_core::Tagging::Unreached { marked: false } | viewer_core::Tagging::Reached => {
            "this document states a logical structure (ISO 32000-2 §14.7), and none of it \
             reaches this page's content, so this reader can offer no reading order for the \
             page's text"
        }
        viewer_core::Tagging::Unread => {
            "this page has not been read yet, so what the document's logical structure says of \
             it is not known yet"
        }
        viewer_core::Tagging::Untagged => {
            "this document states no logical structure (ISO 32000-2 §14.7), so this reader can \
             offer no reading order for the page's text"
        }
    }
}

/// What an untagged document says of itself before its page's text: that it states no logical
/// structure (ADR 3993).
const NO_STRUCTURE: &str = "this document states no logical structure (ISO 32000-2 §14.7)";

/// Which order a page's published text is in, and that the author did not state it as a reading
/// order, in this program's words — said after the sentence about the document, of an untagged
/// page (`doc/questions/A1193`, ADR 3993) and of a tagged document's page its structure does not
/// reach (`doc/questions/A1675`, ADR 4464) alike.
const fn in_drawing_order(order: viewer_core::DrawnOrder) -> &'static str {
    match order {
        viewer_core::DrawnOrder::PageContent => {
            "the page's text follows in the order it was drawn on the page, which its author did \
             not state as an order for reading (ISO 32000-2 §14.8.2.5.1's page content order)"
        }
        viewer_core::DrawnOrder::ArticleThreads => {
            "the page's text follows in the order of the document's article threads (§12.4.3), \
             bead by bead, and then what no bead covers in the order the page draws it; neither \
             is a reading order the author stated for the page"
        }
    }
}

/// One [`Role::TextRun`] per line of some of the element's own text, appended, and their identifiers.
///
/// # What this is for, and why the nodes are invisible
///
/// A structure element crosses as one node with one name, so an assistive technology reads the
/// paragraph or it does not. Moving through it — by character, by word, by line — and saying where
/// the caret is, is `org.a11y.atspi.Text`, and AccessKit builds that interface out of nodes of
/// this one role: `accesskit_consumer`'s `supports_text_ranges` asks for text runs below the node
/// and `character_index_at_point` reads their arrays. The runs themselves are `ExcludeNode` in
/// `common_filter`, which every platform adapter applies, so **none of them appears on the bus**:
/// what the change adds is an interface on the nodes that were already there, not nodes.
///
/// # An artifact has no run, for the reason it has no name
///
/// §14.8.2.2.1 divides a page into the author's content and everything "generated by the PDF
/// writer in the course of pagination, layout, or other mechanical processes or introduced by the
/// document author for decoration", and a caret that walked through a running head would be
/// walking through what tagging exists to keep out of the reading. The same `speaks` that
/// withholds the label withholds these.
///
/// # What the platform is told about direction, and where that comes from
///
/// AccessKit states a run's character positions "in the direction given by `text_direction`", so
/// the direction is not decoration — it is the axis the numbers are measured along. Nothing in the
/// document states it: §9.4.4's text matrix says where each glyph landed and a reader has to look.
/// So it is read off the glyphs, first to last, and a run of one character is left-to-right
/// because there is nothing to read. A `/Rotate 90` page comes out top-to-bottom, which is the
/// truth about the screen rather than about the text.
/// # A line may be more than one run, and the two are not the same thing
///
/// AccessKit's word starts are indices into a run's characters held in a `u8`, so a run of more
/// than [`MAX_RUN`] characters could not say where its later words begin. A line longer than that
/// is therefore published as several runs joined by `previous_on_line` and `next_on_line`, which
/// is the pair `accesskit_consumer::is_line_start` and `is_line_end` read: the line stays one line
/// to a caret moving by line, and the arrays stay addressable. It is not hypothetical — a
/// two-column page of ISO 32000-2 has lines of about ninety characters and a full-width table row
/// has more.
///
/// # A run says how its text is drawn, and only a run does
///
/// Table 380's decoration and position reach the platform as each run's own text attributes —
/// [`Node::set_underline`], [`Node::set_overline`], [`Node::set_strikethrough`] and
/// [`Node::set_vertical_offset`] — and never on the element's node. `accesskit_consumer` inherits
/// all four down its tree, and §14.8.5.4.4 says `/TextDecorationType` "shall not apply to nested
/// BLSEs", so an underline set on a paragraph would reach the block inside it; on the runs, an
/// element's attributes are exactly the ones `viewer_core` resolved for its own text (ADR 2384).
/// Table 379's `/TextAlign` goes the same way, as [`Node::set_text_align`], because the platform
/// inherits it too and `viewer_core` has already resolved which block's statement reaches which
/// text (ADR 3191).
fn runs(
    node: &AccessibilityNode,
    lines: &[viewer_core::TextLine],
    band: Band,
    speaks: bool,
    allocated: &mut Allocated,
    out: &mut Vec<(NodeId, Node)>,
) -> Vec<NodeId> {
    if !speaks {
        return Vec::new();
    }
    let first = out.len();
    let ids = line_runs(lines, band, allocated, out);
    if let Some(added) = out.get_mut(first..) {
        for (_, run) in added {
            drawn_as(run, node);
        }
    }
    ids
}

/// Table 380's decoration and position, Table 379's alignment and Table 378's background, as
/// `viewer_core` resolved them for this element's text, on one of its runs.
///
/// The background goes where `accesskit_atspi_common` reads it, the run, which publishes it as
/// AT-SPI's `bg-color` text attribute; `None` sets nothing, because a page showing through is no
/// colour any attribute states (ADR 3278).
fn drawn_as(run: &mut Node, node: &AccessibilityNode) {
    let line = accesskit::TextDecoration {
        style: TextDecorationStyle::Solid,
        color: decoration_colour(node.decoration_colour),
    };
    match node.decoration {
        TextDecoration::None => {}
        TextDecoration::Underline => run.set_underline(line),
        TextDecoration::Overline => run.set_overline(line),
        TextDecoration::LineThrough => run.set_strikethrough(line),
    }
    match node.position {
        TextPosition::Sup => run.set_vertical_offset(VerticalOffset::Superscript),
        TextPosition::Sub => run.set_vertical_offset(VerticalOffset::Subscript),
        TextPosition::Normal => {}
    }
    if let Some(alignment) = node.alignment {
        run.set_text_align(match alignment {
            LineAlignment::Left => TextAlign::Left,
            LineAlignment::Right => TextAlign::Right,
            LineAlignment::Center => TextAlign::Center,
            LineAlignment::Justify => TextAlign::Justify,
        });
    }
    if let Some(background) = node.background {
        run.set_background_color(opaque(background));
    }
}

/// Table 380's `/TextDecorationColor` as the platform's colour, or opaque black where the element
/// states none.
///
/// **The black is a choice and not the entry's default**: the default is "the current fill colour
/// in effect at the start of its associated content", which the readback does not carry, and
/// `accesskit::TextDecoration` cannot be built without a colour. It is the colour §8.4's graphics
/// state starts a page with, and no bridge this tree links reads it — `accesskit_atspi_common`
/// publishes an underline as `single` and a line-through as `true` (ADR 2384).
fn decoration_colour(stated: Option<[f32; 3]>) -> Color {
    opaque(stated.unwrap_or([0.0; 3]))
}

/// A structure attribute's RGB colour, three components in `0.0..=1.0`, as an opaque platform
/// colour.
fn opaque(components: [f32; 3]) -> Color {
    let [red, green, blue] = components.map(|component| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pdf-model admits only components in 0.0 to 1.0, so the product is in 0 to                       255 before it is rounded"
        )]
        {
            (component.clamp(0.0, 1.0) * 255.0).round() as u8
        }
    });
    Color {
        red,
        green,
        blue,
        alpha: u8::MAX,
    }
}

/// An element's runs, what a control holds, and its child elements, in §14.8.2.5's order.
///
/// The order within one element is the file's `/K` order, which may put a child element between
/// two of the element's own content items: `viewer_core` states where each child stands among the
/// element's lines ([`AccessibilityNode::interleaving`]), so a caret crosses a `P`'s words, then
/// its `Span`'s, then the `P`'s again exactly as the `/K` names them (ADR 3013). What a control
/// holds follows the text its `/K` names before any child, because it is the control's own (ADR
/// 1489), and a child the answer states no place for follows every line.
fn in_k_order(
    node: &AccessibilityNode,
    kids: &[NodeId],
    built: &mut Node,
    band: Band,
    speaks: bool,
    allocated: &mut Allocated,
    out: &mut Vec<(NodeId, Node)>,
) -> Vec<NodeId> {
    let (placed, unplaced) = kids.split_at(kids.len().min(node.interleaving.len()));
    let mut below: Vec<NodeId> = Vec::new();
    let mut from = 0;
    for (at, (kid, &before)) in placed.iter().zip(&node.interleaving).enumerate() {
        let to = before.clamp(from, node.lines.len());
        let stretch = node.lines.get(from..to).unwrap_or_default();
        below.extend(runs(node, stretch, band, speaks, allocated, out));
        if at == 0 {
            below.extend(held(node, built, band, allocated, out));
        }
        below.push(*kid);
        from = to;
    }
    let rest = node.lines.get(from..).unwrap_or_default();
    below.extend(runs(node, rest, band, speaks, allocated, out));
    if placed.is_empty() {
        below.extend(held(node, built, band, allocated, out));
    }
    below.extend(unplaced.iter().copied());
    below
}

/// The runs of some lines of text, each line one run or more joined along it — [`runs`]'s body,
/// which a field's characters take as well (ADR 1501).
fn line_runs(
    lines: &[viewer_core::TextLine],
    band: Band,
    allocated: &mut Allocated,
    out: &mut Vec<(NodeId, Node)>,
) -> Vec<NodeId> {
    let mut ids = Vec::new();
    for line in lines {
        let direction = direction(line);
        let languages = line
            .languages
            .iter()
            .map(|(start, tag)| (*start, tag.as_str()));
        let mut previous: Option<NodeId> = None;
        for (language, characters) in chunked(line, languages) {
            let Some(bounds) = surrounding(&characters) else {
                continue;
            };
            let mut run = Node::new(Role::TextRun);
            // §14.9.2.3's language where the line leaves its element's: `accesskit_atspi_common`
            // publishes a run's as AT-SPI's `language` text attribute, which is what a speech
            // synthesiser reads, and a run that states none inherits the element's (ADR 8950).
            if let Some(language) = language {
                run.set_language(language);
            }
            let mut value = String::new();
            let mut lengths: Vec<u8> = Vec::with_capacity(characters.len());
            let mut positions: Vec<f32> = Vec::with_capacity(characters.len());
            let mut widths: Vec<f32> = Vec::with_capacity(characters.len());
            for (text, length, place) in &characters {
                let (position, width) = along(*place, bounds, direction);
                value.push_str(text);
                lengths.push(*length);
                positions.push(position);
                widths.push(width);
            }
            run.set_value(value);
            run.set_bounds(bounds);
            run.set_text_direction(direction);
            run.set_word_starts(word_starts(&characters));
            run.set_character_lengths(lengths);
            run.set_character_positions(positions);
            run.set_character_widths(widths);
            let id = band.run(allocated.next());
            // The runs of one line are joined both ways, so that a caret moving by line crosses
            // all of them. The one before is the node pushed last, so it is not looked for: a line
            // whose language changes at every character has a run for each (ADR 10415).
            if let Some(before) = previous
                && let Some((_, node)) = out.last_mut()
            {
                node.set_next_on_line(id);
                run.set_previous_on_line(before);
            }
            out.push((id, run));
            previous = Some(id);
            ids.push(id);
        }
    }
    ids
}

/// One character of a run: its text, that text's length in bytes, and its box.
type Placed<'a> = (&'a str, u8, [f32; 4]);

/// A line's characters as text and place, in runs of at most [`MAX_RUN`], each in one language.
///
/// A run is cut where `languages`, which is [`viewer_core::TextLine::languages`] in its own order,
/// says the language changes, because a platform states a language per run and not per character;
/// the language crosses beside the run, `None` where the line is wholly in its element's language
/// (ADR 8950). The characters come in the same order, so both are read once, side by side: a line
/// may state a language for each of its characters (ADR 10415).
///
/// A character whose readback does not fit a `u8` is split into consecutive characters that do,
/// by [`split_long`]: AccessKit's character lengths are bytes in a `u8` and their sum must equal
/// the run's value. The ordinary case is a §14.9.4 `/ActualText`, which is one character of its
/// line (ADR 2086) and is longer than 255 bytes over a paragraph, a formula or a caption.
fn chunked<'a>(
    line: &'a viewer_core::TextLine,
    languages: impl Iterator<Item = (usize, &'a str)>,
) -> Vec<(Option<&'a str>, Vec<Placed<'a>>)> {
    let mut chunks: Vec<(Option<&str>, Vec<Placed<'_>>)> = Vec::new();
    let mut at = 0usize;
    let reading = direction(line);
    let mut languages = languages.peekable();
    let mut language: Option<&str> = None;
    for character in &line.characters {
        while let Some((_, tag)) = languages.next_if(|(start, _)| *start <= at) {
            language = Some(tag);
        }
        let text = line.text.get(at..at.saturating_add(character.bytes));
        at = at.saturating_add(character.bytes);
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            continue;
        };
        for placed in split_long(text, character.bounds, reading) {
            match chunks.last_mut() {
                Some((said, chunk)) if chunk.len() < MAX_RUN && *said == language => {
                    chunk.push(placed);
                }
                _ => chunks.push((language, vec![placed])),
            }
        }
    }
    chunks
}

/// One character's text as characters of at most 255 bytes each, cut at `char` boundaries, its
/// box shared between them along the reading direction in proportion to their bytes.
///
/// A text of 255 bytes or fewer is the one character it was. Every `char` is at most four bytes,
/// so each piece holds at least one and the pieces' lengths sum to the text's, which is the
/// invariant AccessKit indexes the run by.
fn split_long(text: &str, bounds: [f32; 4], reading: TextDirection) -> Vec<Placed<'_>> {
    if let Ok(length) = u8::try_from(text.len()) {
        return vec![(text, length, bounds)];
    }
    let mut pieces: Vec<&str> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut cut = rest.len().min(usize::from(u8::MAX));
        while !rest.is_char_boundary(cut) {
            cut = cut.saturating_sub(1);
        }
        let (piece, after) = rest.split_at(cut);
        pieces.push(piece);
        rest = after;
    }
    let [x0, y0, x1, y1] = bounds;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a byte offset into one character's text, far below f32's exact range, used only                   to share out a box on the screen"
    )]
    let share = |from: usize| from as f32 / text.len() as f32;
    let mut placed = Vec::with_capacity(pieces.len());
    let mut from = 0usize;
    for piece in pieces {
        let to = from.saturating_add(piece.len());
        let (start, end) = (share(from), share(to));
        let place = match reading {
            TextDirection::LeftToRight => [x0 + (x1 - x0) * start, y0, x0 + (x1 - x0) * end, y1],
            TextDirection::RightToLeft => [x1 - (x1 - x0) * end, y0, x1 - (x1 - x0) * start, y1],
            TextDirection::TopToBottom => [x0, y0 + (y1 - y0) * start, x1, y0 + (y1 - y0) * end],
            TextDirection::BottomToTop => [x0, y1 - (y1 - y0) * end, x1, y1 - (y1 - y0) * start],
        };
        // The piece is at most 255 bytes by the cut above.
        placed.push((piece, u8::try_from(piece.len()).unwrap_or(u8::MAX), place));
        from = to;
    }
    placed
}

/// The rectangle a run's characters cover, or `None` for a run with none.
fn surrounding(characters: &[(&str, u8, [f32; 4])]) -> Option<Rect> {
    let mut bounds: Option<Rect> = None;
    for (_, _, place) in characters {
        let rect = Rect {
            x0: f64::from(place[0]),
            y0: f64::from(place[1]),
            x1: f64::from(place[2]),
            y1: f64::from(place[3]),
        };
        bounds = Some(match bounds {
            None => rect,
            Some(so_far) => Rect {
                x0: so_far.x0.min(rect.x0),
                y0: so_far.y0.min(rect.y0),
                x1: so_far.x1.max(rect.x1),
                y1: so_far.y1.max(rect.y1),
            },
        });
    }
    bounds
}

/// Which way a line runs, read off where its first and last glyphs are.
///
/// The larger of the two displacements decides the axis and its sign decides the way round. A line
/// of one character has no displacement and is called left to right, which is a default and is
/// marked as one: a single glyph is the same rectangle whichever direction is claimed for it, so
/// the choice can only be wrong about a run that has nothing to be wrong about.
fn direction(line: &viewer_core::TextLine) -> TextDirection {
    let (Some(first), Some(last)) = (line.characters.first(), line.characters.last()) else {
        return TextDirection::LeftToRight;
    };
    let across = (last.bounds[0] + last.bounds[2]) - (first.bounds[0] + first.bounds[2]);
    let down = (last.bounds[1] + last.bounds[3]) - (first.bounds[1] + first.bounds[3]);
    if across.abs() >= down.abs() {
        if across < 0.0 {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        }
    } else if down < 0.0 {
        TextDirection::BottomToTop
    } else {
        TextDirection::TopToBottom
    }
}

/// Where one character begins along the run, and how far it reaches — the two arrays' entries.
///
/// Measured from the run's own edge, which edge depending on the direction, because that is what
/// `accesskit_consumer::character_index_at_point` subtracts: `point.x - rect.x0` going one way and
/// `rect.x1 - point.x` going the other. A width is the extent along the same axis and is never
/// negative, so it is the same number whichever way the run reads.
fn along(character: [f32; 4], run: Rect, direction: TextDirection) -> (f32, f32) {
    let (x0, y0, x1, y1) = (character[0], character[1], character[2], character[3]);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the run's rectangle came from these same `f32` corners one function up; the \
                  widening to `f64` is AccessKit's rectangle type and the narrowing back is exact"
    )]
    match direction {
        TextDirection::LeftToRight => (x0 - run.x0 as f32, x1 - x0),
        TextDirection::RightToLeft => (run.x1 as f32 - x1, x1 - x0),
        TextDirection::TopToBottom => (y0 - run.y0 as f32, y1 - y0),
        TextDirection::BottomToTop => (run.y1 as f32 - y1, y1 - y0),
    }
}

/// Which characters begin a word, as indices into the line's own characters.
///
/// AccessKit asks for this and says why it will not compute it: "not all assistive technologies
/// require information about word boundaries … users will get unpredictable results if the word
/// boundaries exposed by the accessibility tree don't match the editor's behavior". There is no
/// editor here and no clause either — a PDF states glyphs and positions, and §9.4 has no word — so
/// this is a choice, and the plainest one: a word begins where a run of whitespace ends. The
/// leading whitespace of a line belongs to the word that follows it rather than being a word of
/// its own, which is the one place this differs from AccessKit's own description of the common
/// case; the difference is a caret step at the very start of an indented line.
fn word_starts(characters: &[(&str, u8, [f32; 4])]) -> Vec<u8> {
    let mut starts = Vec::new();
    let mut previous_was_space = true;
    for (index, (text, _, _)) in characters.iter().enumerate() {
        let space = text.chars().all(char::is_whitespace);
        // The index fits by construction — `chunked` stops a run at `MAX_RUN` characters — and a
        // run that somehow held more would rather lose a word boundary than an assertion.
        if previous_was_space
            && !space
            && let Ok(index) = u8::try_from(index)
        {
            starts.push(index);
        }
        previous_was_space = space;
    }
    starts
}

/// What a table cell's header cells are, in words a person is meant to hear.
///
/// §14.8.4.8.3's whole purpose is what a reader does with the answer, and Table 384's `/Short`
/// says so outright: "\[w]hen accessed by means of a screen reader, for each table cell the
/// applicable header cells are read to the user in order to allow that user to understand the
/// content of the table cell." So the headers have to reach a person, and on this platform the
/// **description** is the only channel that does — which is a choice about a platform rather than
/// a reading of the standard, and the two alternatives are why:
///
/// - **`accesskit::Node::set_labelled_by` is the relation this is**, and it reaches nobody:
///   `accesskit_atspi_common`'s `relation_set` builds exactly one relation, `ControllerFor`, out of
///   `Node::controls`, so a `LabelledBy` set here would stop at the crate. Worse than inert,
///   because `accesskit_consumer::Node::label` *falls back* to the labelled-by nodes' text where a
///   node has no label of its own — so an empty table cell would be announced as its own headers.
/// - **AT-SPI's `Table` and `TableCell` interfaces** are where a client would ordinarily ask, and
///   that adapter implements neither. `doc/todo/31` records it as owed to the platform.
///
/// The order is the standard's, and it is stated rather than assumed by the listener: the row's
/// headers first, then the column's, each from most specific to most general.
///
/// `None` where the cell has no headers, and where none of them has anything to say — a header
/// cell whose content drew no text has no name, and naming it with an empty string would put a
/// stray comma in the middle of a sentence somebody is listening to.
///
/// **The sentence has a ceiling, [`HEADERS_BYTES`]**: how many headers a cell has and how long each
/// is are the file's to say, and their product over a page of cells is more than a window has
/// memory for. The order puts the most general last, so those are what is left out, and how many is
/// said (ADR 10415).
fn headers(node: &AccessibilityNode, spoken: &[String]) -> Option<String> {
    let mut named = node
        .headers
        .iter()
        .filter_map(|at| spoken.get(*at))
        .map(String::as_str)
        .filter(|name| !name.is_empty())
        .peekable();
    // `spoken_headers` holds each to `HEADER_BYTES`, so the first always fits.
    let mut said = format!("headers, most specific first: {}", named.next()?);
    while let Some(name) =
        named.next_if(|name| said.len().saturating_add(name.len()) < HEADERS_BYTES)
    {
        said.push_str(", ");
        said.push_str(name);
    }
    let left = named.count();
    if left > 0 {
        said.push_str(", and ");
        said.push_str(&left.to_string());
        said.push_str(" more");
    }
    Some(said)
}

/// The most bytes one header is said as in front of a cell. A choice (ADR 10415): some two hundred
/// words, where Table 384's `/Short` exists because a sentence is already long to hear repeated.
const HEADER_BYTES: usize = 1 << 10;

/// The most bytes a cell's headers are said as together, before how many are left out. A choice
/// (ADR 10415): with as many cells as a structure is read to have on a page, tens of megabytes.
const HEADERS_BYTES: usize = 4 << 10;

/// `text` cut to `most` bytes at a character's end, the cut shown as `…` within them.
fn cut_to(text: &mut String, most: usize) {
    const CUT: char = '…';
    if text.len() > most {
        let mut end = most.saturating_sub(CUT.len_utf8());
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.truncate(end);
        text.push(CUT);
    }
}

/// Publishes §14.8.5.5's continuation as a *relation*, on the element the reading leaves.
///
/// `FlowTo` runs from the earlier list to the one that carries it on, which is what a client
/// follows to read the whole list in order — so it is published on the predecessor, and
/// [`continued_by`] is what turns the answer's own direction round. A successor that was not
/// published is dropped rather than pointed at: `accesskit::TreeUpdate` makes it "an error for any
/// node in this list to not be either the root or a child of another node", and a relation to a
/// node that is in neither is a tree naming something it does not carry.
fn flows_to(built: &mut Node, band: Band, next: Option<&Vec<usize>>, published: &[bool]) {
    for at in next.into_iter().flatten() {
        if published.get(*at).copied().unwrap_or(false) {
            built.push_flow_to(band.element(*at));
        }
    }
}

/// What the description says of a structure type that is not one of §14.8.4's, with the reason
/// the reading side gave.
///
/// The reasons are four different statements about the document and a person is told which one
/// it made: a name its namespace does not define is §14.8.4.1's requirement unmet, a foreign
/// namespace's name is that vocabulary's word whatever §14.8.4 calls the same string, a role map
/// that came back on itself stopped where §14.7.3's NOTE 2 stops, and an element with no type
/// broke Table 355 (ADR 2028). The fifth is no defect: a `MathML` element is in the one
/// namespace §14.8.6.3 lets an element end in unmapped, and is named as `MathML`'s (ADR 8926).
fn unmapped(name: &str, reason: Nonstandard) -> String {
    match reason {
        Nonstandard::Undefined => format!(
            "a kind of its own called {name}, which this document does not explain (ISO 32000-2 \
             §14.8.4 does not define it and the role map does not map it)"
        ),
        Nonstandard::MathMl => format!(
            "MathML element {name} (ISO 32000-2 §14.8.6.3, a namespace that needs no role map)"
        ),
        Nonstandard::Foreign => format!(
            "structure type {name} in a namespace that is not a standard structure namespace \
             (ISO 32000-2 §14.8.6.1), which this document's role map does not map into one"
        ),
        Nonstandard::Circular => format!(
            "structure type {name}, whose role map returns to a type it has already reached \
             before it reaches a standard one (ISO 32000-2 §14.7.3)"
        ),
        Nonstandard::Unstated => "a structure element stating no structure type (ISO 32000-2 \
                                  Table 355 makes S required)"
            .to_owned(),
    }
}

/// The standard types of the elements enclosing `nodes[index]`, nearest first, `None` for one
/// whose type is not standard — the nesting [`crate::role::unnumbered_heading_level`] counts.
///
/// The walk takes at most one step per node of the answer, so a parent index that came back on
/// itself ends it rather than looping: the answer is parent-first, but this does not rest on it.
fn enclosing(
    nodes: &[AccessibilityNode],
    index: usize,
) -> impl Iterator<Item = Option<&StandardType>> {
    let mut at = nodes.get(index).and_then(|node| node.parent);
    std::iter::from_fn(move || {
        let node = nodes.get(at?)?;
        at = node.parent;
        Some(node.standard.as_ref().ok())
    })
    .take(nodes.len())
}

/// Whether `node` is an `Artifact` element, whose descendants are published and spoken as
/// nothing.
///
/// ISO 32000-2 §14.8.4.8.7, Table 375, `Artifact`:
///
/// > A processor of tagged PDF should normally ignore any content items and structure elements
/// > that are direct or indirect descendants of an Artifact structure element.
///
/// and §14.8.2.2.1 says artifacts included in the structure tree "shall not be considered real
/// content". So the element itself is published, with Table 385's sentence in its description
/// ([`artifact`]), and nothing below it is: a paragraph of line numbers tagged into an `Artifact`
/// is not read in the flow of the text it was tagged to stay out of. Here rather than in
/// `viewer_core`'s walk, which still answers with the subtree, because the walk's answer is the
/// structure as the document states it and its places are what the `Artifact`'s own bounds are
/// made of; what is *spoken* is this tree's to decide (ADR 4352).
fn silences_below(node: &AccessibilityNode) -> bool {
    matches!(node.standard, Ok(StandardType::Artifact))
}

/// Which of a page's elements are published, and under which node each one hangs.
struct Publication {
    /// The elements the page node holds directly.
    roots: Vec<NodeId>,
    /// For each element of the answer, its published children in structure order.
    children: Vec<Vec<NodeId>>,
    /// Whether each element of the answer is published at all.
    published: Vec<bool>,
    /// For each substituted element, what it keeps of what it spoke for: only what a person acts
    /// on (ADR 7406).
    released: Vec<Vec<NodeId>>,
}

/// Decides [`Publication`] for one page, parent-first, which is the order the answer is in: a
/// node's parent is always decided before it.
fn publication(view: &PageView, band: Band) -> Publication {
    let mut roots: Vec<NodeId> = Vec::new();
    // One entry per element of the answer: the children collected for it so far, and whether it
    // is published at all. Parent-first ordering means a node's parent is always already here.
    let mut children: Vec<Vec<NodeId>> = vec![Vec::new(); view.nodes.len()];
    let mut published: Vec<bool> = vec![false; view.nodes.len()];
    // For an element a substitution spoke for, the substituted element it is under; and what each
    // substituted element carries of what it spoke for, which is only what a person acts on.
    let mut spoken_for: Vec<Option<usize>> = vec![None; view.nodes.len()];
    let mut released: Vec<Vec<NodeId>> = vec![Vec::new(); view.nodes.len()];

    for (index, node) in view.nodes.iter().enumerate() {
        let parent = node.parent.and_then(|at| Some((at, view.nodes.get(at)?)));
        let publish = match parent {
            None => true,
            // Published only under a published parent that has not already spoken for it, and
            // that is not an `Artifact`: see [`silences_below`].
            Some((at, parent)) => {
                published.get(at).copied().unwrap_or(false)
                    && !(parent.substituted || silences_below(parent))
            }
        };
        if publish {
            if let Some(slot) = published.get_mut(index) {
                *slot = true;
            }
            let id = band.element(index);
            match node.parent.and_then(|parent| children.get_mut(parent)) {
                Some(list) => list.push(id),
                None => roots.push(id),
            }
            continue;
        }
        // **A substitution speaks for content, not for what the content lets a person do**
        // (ADR 7406). Below a substituted element whose chain to it no `Artifact` cut, see
        // [`is_interactive`].
        let Some((at, parent)) = parent else { continue };
        let under = if silences_below(parent) {
            None
        } else if parent.substituted && published.get(at).copied().unwrap_or(false) {
            Some(at)
        } else {
            spoken_for.get(at).copied().flatten()
        };
        if let Some(slot) = spoken_for.get_mut(index) {
            *slot = under;
        }
        if let Some(substituted) = under
            && is_interactive(node)
        {
            if let Some(slot) = published.get_mut(index) {
                *slot = true;
            }
            if let Some(list) = released.get_mut(substituted) {
                list.push(band.element(index));
            }
        }
    }

    Publication {
        roots,
        children,
        published,
        released,
    }
}

/// Whether a person can act on this element: it is an annotation or it is a field's control.
///
/// # Why a substitution does not speak for it
///
/// ISO 32000-2 §14.9.3:
///
/// > When applied to structure elements, the alternate description text (see 7.9.2.2, "Text
/// > string type") is a complete (or whole) word or phrase substitution for the current element.
///
/// and Table 355's `/Alt` is "\[a]n alternative description of the structure element and its
/// children in human-readable form". A *description* replaces what the content says; it cannot
/// replace a check box a person ticks or a link they follow, and nothing in §14.7 lets a reader
/// withhold what the page lets a person do (ADR 1381). §14.9.5's `/E` is the same substitution
/// for an abbreviation. So [`elements`] speaks a substituted element's text once, in the author's
/// words, and still publishes the `Form`, `Link` or `Annot` elements below it — after it, as
/// its children — rather than leaving a field reachable by no route on the bus (ADR 7406).
fn is_interactive(node: &AccessibilityNode) -> bool {
    node.annotation.is_some() || node.control.is_some()
}

/// What Table 385's artifact attributes are *said* as, for §14.8.4.8.7's `Artifact` element.
///
/// # Why there is anything to say
///
/// An artifact has no name — §14.8.2.2.1 makes its text what is not the document's content, and
/// [`crate::role`] withholds it on that strength — so a consumer of this tree meets the node as a
/// container with nothing in it. §14.8.2.2.1 is also what says the kind matters: "\[a]
/// text-to-speech engine, for instance, may decide not to speak running heads or page numbers when
/// the page is turned", and a running head, a footnote rule and a cut mark are three different
/// things to decide about. This is the sentence that lets a consumer make that decision instead of
/// a container telling it nothing.
///
/// # How far it reaches
///
/// As far as the [`accesskit::TreeUpdate`] this module builds, and no further by itself: an
/// `Artifact` is a [`Role::GenericContainer`], and `accesskit_consumer`'s `common_filter`, which
/// the AT-SPI adapter applies, removes such a node — description and all — from the tree an
/// assistive technology is shown. So on that bus no person is told this sentence; a consumer reading
/// the unfiltered update is. Whether an artifact should be presented on the bus at all is a choice
/// the standard does not make for a reader — §14.8.2.2.1's "may decide not to speak" is the
/// consumer's — and the tests of this function pin the update, not a bus.
///
/// On the description channel for the reason [`continuation`] and a table's `/Summary` are: it is
/// a statement *about* the element rather than something its content says.
///
/// The subtype is said as the document wrote it, because Table 385 leaves the entry open —
/// "\[a]dditional values may be specified for this entry, provided they comply with the naming
/// conventions described in Annex E" — so translating the seven the table lists and dropping the
/// rest would lose exactly the names a producer went to the trouble of registering.
///
/// `None` for every element that is not an `Artifact`, and for one whose producer stated neither
/// entry: §14.8.2.2.2 calls that a generic artifact, the role has already said so, and a
/// description repeating the role would be noise.
fn artifact(node: &AccessibilityNode) -> Option<String> {
    let artifact = node.artifact.as_ref()?;
    let kind = artifact.kind.map(|kind| match kind {
        ArtifactKind::Pagination => "pagination",
        ArtifactKind::Layout => "layout",
        ArtifactKind::Page => "page production",
        ArtifactKind::Background => "background",
        ArtifactKind::Inline => "inline",
    });
    match (kind, artifact.subtype.as_deref()) {
        (None, None) => None,
        (Some(kind), None) => Some(format!("{kind} artifact")),
        (None, Some(subtype)) => Some(format!("artifact of subtype {subtype}")),
        (Some(kind), Some(subtype)) => Some(format!("{kind} artifact of subtype {subtype}")),
    }
}

/// What §14.8.5.5's continuation is *said* as, where the element states one.
///
/// On the description channel and for the reason [`headers`] and a table's `/Summary` are: it is a
/// statement *about* the list rather than something the list's content says, and nothing else on
/// the page carries it — the numbering starting again at one is exactly what the producer wrote the
/// entry to contradict. The `FlowTo` relation is the machine half of the same fact; this is the
/// half a person hears, and the two sentences differ because a client that cannot follow the
/// relation should still be told the list is not a fresh one.
fn continuation(node: &AccessibilityNode) -> Option<String> {
    node.continues_a_list.then(|| {
        match node.continued_from {
            Some(_) => "a continuation of an earlier list on this page",
            None => "a continuation of an earlier list",
        }
        .to_owned()
    })
}

/// Which elements continue which, indexed as the answer is: entry `n` holds the lists that carry
/// element `n` on.
///
/// §14.8.5.5's two attributes point from a list to the one it continues, and
/// [`AccessibilityNode::continued_from`] keeps that direction because it is the document's. The
/// relation this platform has runs the other way — `FlowTo` is "read on at", published on the
/// element the reading *leaves* — so the inversion happens once, here, rather than in a search per
/// element.
///
/// A list may be continued by more than one, which is a document stating two continuations of one
/// list; nothing in §14.8.5.5 forbids it, so all of them are published rather than the first.
fn continued_by(view: &PageView) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); view.nodes.len()];
    for (index, node) in view.nodes.iter().enumerate() {
        if let Some(from) = node.continued_from
            && let Some(slot) = out.get_mut(from)
        {
            slot.push(index);
        }
    }
    out
}

/// What each element named as a header cell would be *said* as, indexed as the answer is.
///
/// **A header cell's text is usually not its own**, and that is what reading this back off a bus
/// found: `bug2014080.pdf` puts each cell's words in a `P` inside the cell, so every `TH` in it has
/// an empty [`AccessibilityNode::name`] — which is correct, because that field is deliberately the
/// element's own text and not its subtree's, and a container repeating its children's would be
/// read twice. A header *named by another cell* is the one place where the subtree is what is
/// wanted: nothing is descending into it, so nothing would say the words at all.
///
/// The subtree is a contiguous run, because the answer is `viewer_core`'s depth-first walk with
/// elements removed rather than reordered — so this stops at the first node that is not below the
/// one it started at. An element stating §14.9.3's `/Alt` ends the descent for the reason
/// [`elements`] gives: the substitution is what to say instead of what is under it.
///
/// Only the elements some cell names are computed, and each of them once: a header row is named by
/// every cell in its column, and building its text per cell would be the same string over again.
/// Each is held to [`HEADER_BYTES`], and a subtree is read no further than fills them: headers may
/// stand inside headers, each then holding all the text below it (ADR 10415).
fn spoken_headers(view: &PageView) -> Vec<String> {
    let mut out = vec![String::new(); view.nodes.len()];
    let mut wanted: Vec<usize> = view
        .nodes
        .iter()
        .flat_map(|node| node.headers.iter().copied())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    for at in wanted {
        let Some(header) = view.nodes.get(at) else {
            continue;
        };
        // Table 384's `/Short` is written for exactly this repetition — "[i]t can become
        // cumbersome for a user to repeatedly have to listen to the full contents of a TH
        // structure element" — so where the author stated one it is what the header is said
        // as *here*, in front of each cell it describes, and only here: the header cell's own
        // node keeps its full content, because the abbreviation substitutes for the
        // repetition and not for the cell.
        if let Some(short) = header.short.as_deref() {
            if let Some(slot) = out.get_mut(at) {
                push_words(slot, short.trim());
                cut_to(slot, HEADER_BYTES);
            }
            continue;
        }
        let mut text = String::new();
        push_words(&mut text, header.name.trim());
        // Whether each element of the subtree says nothing of what is below it, by its place after
        // `at`. The subtree is a run, so an element is in it where its parent is at `at` or after.
        let mut silenced = vec![header.substituted || silences_below(header)];
        for node in view.nodes.iter().skip(at.saturating_add(1)) {
            if text.len() > HEADER_BYTES {
                break;
            }
            let Some(under) = node
                .parent
                .and_then(|parent| parent.checked_sub(at))
                .and_then(|parent| silenced.get(parent).copied())
            else {
                break;
            };
            let silent = under || silences_below(node);
            if !silent {
                push_words(&mut text, node.name.trim());
            }
            silenced.push(silent || node.substituted);
        }
        if let Some(slot) = out.get_mut(at) {
            cut_to(&mut text, HEADER_BYTES);
            *slot = text;
        }
    }
    out
}

/// `words` after what `text` holds, with a space between, and no more of them than show that they
/// are past [`HEADER_BYTES`]: one string of the file's may be megabytes long and named by every
/// header of a page.
fn push_words(text: &mut String, words: &str) {
    if words.is_empty() {
        return;
    }
    if !text.is_empty() {
        text.push(' ');
    }
    let mut end = words.len().min(HEADER_BYTES.saturating_add(1));
    while !words.is_char_boundary(end) {
        end = end.saturating_add(1);
    }
    text.push_str(words.get(..end).unwrap_or(words));
}

/// What a form control holds, put where AT-SPI reads it, and the identifiers of any nodes that
/// takes (ADR 1489).
///
/// # Three values, three interfaces
///
/// §12.7.4.1 makes a field's value its `/V`, and the platform reads each kind of value through a
/// different door. `accesskit_atspi_common` 0.19 offers `org.a11y.atspi.Value` only for a
/// *numeric* value and `org.a11y.atspi.Text` only to a text input that has [`Role::TextRun`]
/// children (`accesskit_consumer::Node::supports_text_ranges`); a `value` string on the control
/// node alone reaches no AT-SPI interface at all. So:
///
/// - **A text field and an editable combo box** — §12.7.5.3's text, which is
///   [`AccessibilityNode::value`] — get one run carrying it, which is what puts `Text` on the
///   control, and the same string as the node's own `value` for the platforms that read it there.
///   A run of no characters for an empty field, because "this field is empty" is a statement and an
///   absent interface is not one. Table 231 bit 14's field holds its echo, never its characters.
/// - **A choice field** — §12.7.5.4's options, each a [`Role::ListBoxOption`] marked selected where
///   [`pdf_model::form::ChoiceControl::selected`] says it is, which is what AT-SPI's `Selection`
///   reads off a combo box or a list box. A non-editable combo box's shown text is also its `value`.
/// - **A check box and a radio button** state their value as an appearance state, and the role's
///   `toggled` already carries it as AT-SPI's `checked`.
///
/// # Where each character is
///
/// §12.7.4.3's layout places every glyph of the appearance it writes, so the positions are this
/// program's own (ADR 1501): [`AccessibilityNode::value_lines`] carries them, and the field's runs
/// are built from those lines exactly as a paragraph's are from its own — one run per line, each
/// character's length, position and width — so `GetCharacterExtents` and `GetOffsetAtPoint`
/// answer on a field as they do on a page. A line is in the order it is displayed, so a
/// right-to-left value's run reads left to right, as a page's stored run does (ADR 1465).
///
/// Where the layout placed nothing — an empty field, or a value it could not lay out — the run
/// carries the value and the widget's rectangle and no character positions, and a client asking
/// for one character's extents is told nothing rather than told a guess.
///
/// The run is under the control, so the page's own text — which `accesskit_consumer` gathers from
/// every run below the page — includes the field's contents where the control sits, exactly as a
/// sighted reader sees them drawn there.
fn held(
    node: &AccessibilityNode,
    built: &mut Node,
    band: Band,
    allocated: &mut Allocated,
    out: &mut Vec<(NodeId, Node)>,
) -> Vec<NodeId> {
    let mut ids = Vec::new();
    if let Some(value) = &node.value {
        built.set_value(value.text.as_str());
        let typed = matches!(
            built.role(),
            Role::TextInput
                | Role::MultilineTextInput
                | Role::PasswordInput
                | Role::EditableComboBox
        );
        if typed && !node.value_lines.is_empty() {
            ids.extend(line_runs(&node.value_lines, band, allocated, out));
        } else if typed {
            let mut run = Node::new(Role::TextRun);
            run.set_value(value.text.as_str());
            run.set_character_lengths(
                value
                    .text
                    .chars()
                    .map(|character| {
                        // `char::len_utf8` is at most four.
                        u8::try_from(character.len_utf8()).unwrap_or(u8::MAX)
                    })
                    .collect::<Vec<u8>>(),
            );
            if let Some(bounds) = built.bounds() {
                run.set_bounds(bounds);
            }
            let id = band.run(allocated.next());
            out.push((id, run));
            ids.push(id);
        }
    }
    if let Some(pdf_model::form::Control::Choice(choice)) = &node.control {
        if choice.multi_select {
            built.set_multiselectable();
        }
        // Table 233 bit 22 lets a field select many of many, so the selected are looked up.
        let selected: BTreeSet<usize> = choice.selected.iter().copied().collect();
        for (index, option) in choice.options.iter().enumerate() {
            if !allocated.option() {
                break;
            }
            let mut item = Node::new(Role::ListBoxOption);
            item.set_label(option.label.as_str());
            item.set_selected(selected.contains(&index));
            let id = band.run(allocated.next());
            out.push((id, item));
            ids.push(id);
        }
    }
    ids
}

/// Puts a node's text where the platform will read it from.
///
/// **[`Role::Label`] is the one role whose accessible name comes from its `value` rather than its
/// `label`.** `accesskit_consumer::Node::label_comes_from_value` is `self.role() == Role::Label`
/// and nothing else, and the AT-SPI adapter's `name` follows it — so a static-text node with its
/// text set as a label reaches an assistive technology with an empty name and nothing says so.
///
/// Found by reading the tree back off the bus rather than by reading the code: the first
/// end-to-end run of ADR 0214 showed every `Label` node named `''` beside paragraphs that were
/// named correctly. It is exactly the defect a test that stops at `TreeUpdate` cannot see.
fn say(node: &mut Node, text: &str) {
    if node.role() == Role::Label {
        node.set_value(text);
    } else {
        node.set_label(text);
    }
}

/// The group holding what the page could not draw and what it could not be read as.
///
/// **Two kinds of item under one group, and they are worded apart.** A report is a refusal of
/// this program's; a code §9.10.2 could not name is the standard's own answer about a page that
/// drew correctly, and calling the second "not drawn as the document specifies" would tell a
/// person the picture is wrong when it is not. The sentence for the second says what a reader
/// loses instead: characters missing from what this page can be read as.
///
/// `replaced` is how many NULs [`bus_safe`] took out of what the page's nodes carry, said as one
/// more item where there were any; `cut` is each bound that cut the page's structure, one item per
/// bound, in [`cut_notes`]'s words.
fn reports(
    view: &PageView,
    band: Band,
    out: &mut Vec<(NodeId, Node)>,
    replaced: usize,
    cut: viewer_core::StructureCut,
) -> Node {
    let mut children = Vec::new();
    let mut said = 0_usize;
    for note in view.reports.iter().take(MOST_REPORTS) {
        let mut item = Node::new(Role::Label);
        say(&mut item, &plain(note));
        children.push(push_report(out, band, &mut said, item));
    }
    let more = view.reports.len().saturating_sub(MOST_REPORTS);
    if more > 0 {
        let mut item = Node::new(Role::Label);
        say(&mut item, &format!("and {more} more like these"));
        children.push(push_report(out, band, &mut said, item));
    }
    if !view.readback.is_whole() {
        let mut item = Node::new(Role::Label);
        say(&mut item, &readback_note(view.readback));
        children.push(push_report(out, band, &mut said, item));
    }
    if replaced > 0 {
        let mut item = Node::new(Role::Label);
        say(
            &mut item,
            &format!(
                "{replaced} character(s) of this page cannot be handed to a screen reader, and a \
                 mark stands in their place"
            ),
        );
        children.push(push_report(out, band, &mut said, item));
    }
    for note in cut_notes(cut) {
        let mut item = Node::new(Role::Label);
        say(&mut item, &note);
        children.push(push_report(out, band, &mut said, item));
    }
    let mut group = Node::new(Role::Status);
    group.set_label(format!(
        "{said} thing(s) on this page were not drawn or could not be read as the document \
         specifies"
    ));
    group.set_children(children);
    group
}

/// One sentence per bound that cut a page's structure, in the program's words (ADR 8974).
///
/// Each says what the person is missing and why, because "the structure was truncated" tells a
/// listener nothing they can act on: that the page holds more than they will hear, and where the
/// reading stopped. The recovery is worded as one — the page *was* read, from the whole tree, and
/// the sentence says the document disagreed with itself rather than that something was refused.
fn cut_notes(cut: viewer_core::StructureCut) -> Vec<String> {
    let mut notes = Vec::new();
    if cut.depth {
        notes.push(format!(
            "this page's structure is nested more than {} levels deep, and what lies below that \
             depth was not read",
            viewer_core::StructureCut::DEPTH
        ));
    }
    if cut.nodes {
        notes.push(format!(
            "this page's structure holds more than {} elements, and only the first {} in reading \
             order were read",
            viewer_core::StructureCut::NODES,
            viewer_core::StructureCut::NODES
        ));
    }
    if cut.children {
        notes.push(
            "an element on this page holds more children than this reader reads from one \
             element, and the ones after them were not read"
                .to_owned(),
        );
    }
    if cut.page_route {
        notes.push(
            "the document lists more of this page's content than this reader looks up, so some \
             of the page's structure may not have been found"
                .to_owned(),
        );
    }
    if cut.recovered {
        notes.push(
            "this page's structure was read from the whole structure tree: the document's parent \
             tree and its tree of elements disagree about where this page's elements are"
                .to_owned(),
        );
    }
    if cut.options {
        notes.push(format!(
            "the lists and menus on this page hold more than {} choices between them, and the \
             ones after them are not listed",
            viewer_core::StructureCut::OPTIONS
        ));
    }
    if cut.table_rows {
        notes.push(format!(
            "a table on this page began more than {} parts earlier in the document, so its row \
             and column numbers are not given",
            viewer_core::StructureCut::COUNTED
        ));
    }
    if cut.field_text {
        notes.push(format!(
            "the form fields on this page hold more than {} bytes of text between them, and what \
             comes after that is not read out",
            viewer_core::StructureCut::FIELD_TEXT
        ));
    }
    if cut.cell_headers {
        notes.push(format!(
            "the table cells on this page have more than {} headers between them, and the cells \
             after that are read without theirs",
            viewer_core::StructureCut::CELL_HEADERS
        ));
    }
    if cut.stated_text {
        notes.push(format!(
            "the descriptions, titles and languages stated on this page are more than {} bytes \
             between them, and what comes after that is not read out",
            viewer_core::StructureCut::STATED_TEXT
        ));
    }
    notes
}

/// Makes every string `node` carries one the accessibility bus can carry, and answers how many
/// characters it replaced (ADR 4353).
///
/// The D-Bus specification's `STRING` may not contain a nul byte, and a document's text strings
/// keep U+0000 wherever ISO 32000-2 §7.9.2.2's UTF-16BE and UTF-8 forms or a `/ToUnicode` map put
/// one; AT-SPI's adapter writes a string as it is, so a single NUL in a name would make the
/// message it rides one the bus may reject. Each is replaced by U+FFFD, the character Unicode
/// keeps for one that cannot be shown. The four properties are every string this module sets:
/// label, description, value and language.
///
/// A run's `character_lengths` count UTF-8 bytes per character, and U+FFFD is three where U+0000
/// is one, so each character's length is counted again with the value; a character whose length
/// would pass the 255 a length holds takes U+0020 instead, which is one byte, so that the lengths
/// still sum to the value.
fn bus_safe(node: &mut Node) -> usize {
    let mut replaced = 0_usize;
    if let Some((text, count)) = node.label().and_then(without_nul) {
        node.set_label(text);
        replaced = replaced.saturating_add(count);
    }
    if let Some((text, count)) = node.description().and_then(without_nul) {
        node.set_description(text);
        replaced = replaced.saturating_add(count);
    }
    if let Some((text, count)) = node.language().and_then(without_nul) {
        node.set_language(text);
        replaced = replaced.saturating_add(count);
    }
    let Some(value) = node.value().filter(|value| value.contains('\0')) else {
        return replaced;
    };
    let value = value.to_owned();
    replaced = replaced.saturating_add(value.matches('\0').count());
    if node.character_lengths().is_empty() {
        node.set_value(value.replace('\0', "\u{FFFD}"));
        return replaced;
    }
    let mut text = String::with_capacity(value.len());
    let mut lengths = Vec::with_capacity(node.character_lengths().len());
    let mut at = 0_usize;
    for &length in node.character_lengths() {
        let end = at.saturating_add(usize::from(length));
        let character = value.get(at..end).unwrap_or_default();
        at = end;
        let wide = character.replace('\0', "\u{FFFD}");
        if let Ok(wide_length) = u8::try_from(wide.len()) {
            text.push_str(&wide);
            lengths.push(wide_length);
        } else {
            text.push_str(&character.replace('\0', " "));
            lengths.push(length);
        }
    }
    // Bytes past the last length, which a run's builder never leaves, kept as they are.
    if let Some(rest) = value.get(at..) {
        text.push_str(&rest.replace('\0', "\u{FFFD}"));
    }
    node.set_value(text);
    node.set_character_lengths(lengths);
    replaced
}

/// `text` with each U+0000 replaced by U+FFFD, and how many there were; `None` where there were
/// none.
fn without_nul(text: &str) -> Option<(String, usize)> {
    let count = text.matches('\0').count();
    (count > 0).then(|| (text.replace('\0', "\u{FFFD}"), count))
}

/// Files one item of the status group under the next identifier in the reports' own range.
fn push_report(out: &mut Vec<(NodeId, Node)>, band: Band, said: &mut usize, item: Node) -> NodeId {
    let id = band.report(*said);
    *said = said.saturating_add(1);
    out.push((id, item));
    id
}

/// One sentence for what a page's codes cost its reading.
///
/// Two numbers at most, because they are two different losses and a person hearing one number
/// could not tell them apart: a code no method of §9.10.2 could name is text that is on the page
/// and not in what can be read off it, and a code that reached no glyph is a mark that was never
/// drawn. A blank glyph is neither and is deliberately not said — the font describing a glyph as
/// empty is how every one of them stores a space (ADR 0270).
fn readback_note(shortfall: pdf_model::content::Shortfall) -> String {
    let named = shortfall.unnamed.total();
    let drawn = shortfall.without_a_glyph;
    match (named, drawn) {
        (0, missing) => format!(
            "{missing} character(s) shown on this page have no glyph in the font that shows them, so they were not drawn"
        ),
        (unnamed, 0) => format!(
            "{unnamed} character(s) shown on this page cannot be read: nothing in the document says which characters their codes stand for"
        ),
        (unnamed, missing) => format!(
            "{unnamed} character(s) shown on this page cannot be read, and {missing} more have no glyph in the font that shows them"
        ),
    }
}

/// Where a magnifier is pointed at this element.
///
/// **The decision is `viewer_core::places`' and not this crate's** (ADR 0768): the order — what the
/// page drew inside the element, then what the document says about it, then what it encloses — is
/// §14.8.3.3's content rectangle assembled out of the clauses that state it, and one copy serves
/// this crate and the census that prices it. What is left in this file is the loss AccessKit's own
/// type asks for, which is this function.
///
/// `None` where the element has no place at all: an untagged region, an element whose sequences
/// marked nothing and that encloses nothing placed, or one reached only through §14.7.5.3's object
/// reference and stating no bounds.
fn place(places: &[Option<[f32; 4]>], index: usize) -> Option<Rect> {
    places.get(index).copied().flatten().map(rectangle)
}

/// One of `viewer_core`'s rectangles as AccessKit's.
fn rectangle(rect: [f32; 4]) -> Rect {
    Rect {
        x0: f64::from(rect[0]),
        y0: f64::from(rect[1]),
        x1: f64::from(rect[2]),
        y1: f64::from(rect[3]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 3174's H19: a line whose language changes at each character. Its languages are read
    /// once each, and its runs are joined each to the next and to the one before.
    #[test]
    fn a_line_of_many_languages_is_read_once() {
        const CHARACTERS: u16 = 2000;
        let line = viewer_core::TextLine {
            text: "a".repeat(usize::from(CHARACTERS)),
            characters: (0..CHARACTERS)
                .map(|at| viewer_core::Character {
                    bytes: 1,
                    bounds: [f32::from(at), 0.0, f32::from(at) + 1.0, 1.0],
                })
                .collect(),
            languages: (0..usize::from(CHARACTERS))
                .map(|at| (at, if at % 2 == 0 { "de" } else { "fr" }.to_owned()))
                .collect(),
        };
        let mut read = 0_usize;
        let chunks = chunked(
            &line,
            line.languages
                .iter()
                .map(|(start, tag)| (*start, tag.as_str()))
                .inspect(|_| read += 1),
        );
        assert_eq!(chunks.len(), usize::from(CHARACTERS));
        assert!(
            chunks
                .iter()
                .enumerate()
                .all(|(at, (tag, _))| *tag == Some(if at % 2 == 0 { "de" } else { "fr" }))
        );
        assert_eq!(read, usize::from(CHARACTERS), "each language is read once");

        // Another line's run stands before these, and is joined to none of them.
        let mut out = Vec::new();
        let mut allocated = Allocated::default();
        let lines = [line.clone(), line];
        let ids = line_runs(&lines, Band::of(0), &mut allocated, &mut out);
        assert_eq!(ids.len(), 2 * usize::from(CHARACTERS));
        for (at, (id, node)) in out.iter().enumerate() {
            assert_eq!(*id, ids[at]);
            let within = at % usize::from(CHARACTERS);
            let before = (within > 0).then(|| ids[at - 1]);
            let after = (within + 1 < usize::from(CHARACTERS)).then(|| ids[at + 1]);
            assert_eq!(node.previous_on_line(), before, "run {at}");
            assert_eq!(node.next_on_line(), after, "run {at}");
        }
    }
}
