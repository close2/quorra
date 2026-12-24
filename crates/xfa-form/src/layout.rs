//! XFA 3.3's layout processor, its positioned and flowing layouts, its tables and its pagination:
//! the merged Form DOM placed on pages as a tree of nodes with absolute positions, which a host
//! converts into what it draws (A1607, ADRs 4278, 7605, 7613 and 7669).
//!
//! Page 264 says the whole of positioned layout in one sentence: each content area lies at an
//! absolute position on a page, each subform relative to a content area and each object relative
//! to its subform, so an object's place on the page is its offsets summed up the tree. Page 288
//! gives the order: the layout starts at the first `contentArea` of the first `pageSet` of the
//! root subform, places the `pageArea`'s own content first as the page's background, then the
//! content area, and in it the root subform and what it holds, in document order.
//!
//! What this module places, each rule with its page:
//!
//! - **an offset from the parent's nominal content region** — `x` to the right and `y` down from
//!   its top-left corner, after the parent's margins (pages 266 and 662), zero where absent;
//! - **the anchor** — the point of the object's nominal extent the offset places, one of nine
//!   (pages 267 and 728), so that growth goes away from it (pages 277–279);
//! - **the margins** — the nominal content region is the nominal extent less the `margin`
//!   element's insets (page 50); an `area` has none (page 264);
//! - **fixed and growable sizes** — `w` and `h` fix an axis and the minimum and maximum then do
//!   not apply; where one is absent the axis grows to its content between the two, a maximum below
//!   the minimum swapped with a warning (pages 275–277);
//! - **what an object's size grows to** — its natural size is its content, its caption and its
//!   margins (Appendix B, pages 1511–1517). A positioned container's content is the box its
//!   members' nominal extents fill (pages 264 and 277); a `draw`'s text or typed value, or a
//!   field's value as it is displayed — a choice list's display item (page 758), through the
//!   output picture where one is stated (page 164, Rule 3) — is its lines, as wide as the longest
//!   and as tall as their line heights together (pages 52, 61 and 278), measured by the host; a check
//!   box or radio button is its `checkButton`'s size and margins and a button nothing (page 1512);
//!   a `draw` of a geometric figure takes its minimum where it states no size (page 276);
//! - **the caption** — a region beside, above or below the content, as wide or as tall as its
//!   `reserve` or else its own text, cut from the nominal content region, its text set in it in
//!   its own font (pages 278 and 643–644); an `inline` caption, plain or rich, takes no region and
//!   precedes the text content on its first line and baseline, the content's first line indented
//!   by the caption's width as page 58 indents by `textIndent` (pages 643–644); a caption's image
//!   or geometric figure fills its region less its margin, as a draw's fills its content region
//!   (pages 643–645, ADR 8197);
//! - **the widget** — a field's widget fills its usable region; its own `margin` insets the value
//!   and adds to the natural size, page 54's default resolved for a text widget in a border whose
//!   margin states no inset, and its own `border` is carried to be drawn about that region (pages
//!   38 and 53–54); a check box is its `size` square, placed in the margined region by the
//!   field's `hAlign` and `vAlign` (a choice: the pages say nothing of where it lies), asserted
//!   where the value is the first `items` value (page 759), with its `shape` and `mark` (pages
//!   650–651);
//! - **images** — a `draw`'s `image` and an `imageEdit` field's value, placed in the content region
//!   less a caption and the widget's margin (page 750); an image that states no `w` or `h` takes
//!   0 there, which page 54 allows;
//! - **line breaking** — a record broken at UAX #14's opportunities into lines no wider than a
//!   fixed width, a `maxW`, a caption's `reserve` or, for a field, a `multiLine` `textEdit`'s width
//!   (pages 56, 58, 278 and 866), a word wider than the line broken between characters (page 58); the
//!   breaking itself is the `text` module's;
//! - **the paragraph** — `hAlign` `left`, `center`, `right`, `justify` and `justifyAll` (pages
//!   59–60), `vAlign` (page 60), `marginLeft`, `marginRight` and `textIndent` (page 58),
//!   `lineHeight` and the space between paragraphs (page 61), and a tab advancing to the next of
//!   `tabStops` and `tabDefault`'s stops (pages 61–64), set as rich text's are (`rich`, `tabs`);
//! - **presence** — `hidden` and `inactive` take no part in layout, and `invisible` takes space and
//!   is not drawn (pages 731–732);
//! - **turns** — an object's `rotate`, a multiple of 90 degrees counterclockwise about its anchor
//!   point (pages 55 and 732): it is placed unturned in its own coordinates and carries its
//!   [`Turn`], a positioned parent grows to the box it covers turned, a flow and a table place
//!   that box (page 286's "adjusted axes"), and pagination moves it whole by where it lies turned
//!   (page 291); the `turn` module says how;
//! - **flowing layout** — a subform's `tb`, `lr-tb` or `rl-tb` places its members one after another
//!   in its usable region, their own offsets and anchors ignored (page 280): `tb` each below the
//!   last at the left edge (page 280), `lr-tb` each right of the last or, where it will not fit,
//!   at the left edge below the line, a line as tall as its tallest member (page 281), and `rl-tb`
//!   the same from the right (page 282); a member of a `tb` parent aligned by its own `hAlign`
//!   (pages 282–284 and 845); an exclusion group taking its parent's strategy unless it states
//!   one (pages 268 and 280), and an `area` always positioned (page 268);
//! - **tables** — a `table` subform's rows one below another and each row's cells, `row` left to
//!   right or `rl-row` right to left, aligned into columns as wide as `columnWidths` states or as
//!   the widest cell, each spanning its `colSpan`, each row as tall as its tallest cell (pages
//!   327–332); the `table` module says how;
//! - **pagination** — a flowing root subform poured into its first page set's content areas in
//!   document order and onto pages by the set's strategy, split where page 291's rules and page
//!   294's consensus allow and a paragraph's `orphans` and `widows` keep, a table's row kept
//!   whole unless it says otherwise, moved whole where they do not, kept by `keep` — through a
//!   subform set, which has no box of its own (page 357) — and broken by
//!   `breakBefore`, `breakAfter` and `break` (pages 269–270 and 290–314), page sets nested in it
//!   entered by their occurrences or a break (pages 309–311); the `paginate` module says each rule
//!   with its page;
//! - **leaders and trailers** — a break's around the break, a bookend's around a subform's content
//!   and an overflow's around each split, with their occurrence counts, their inheritance and the
//!   space an overflow trailer reserves (pages 314–326); the `leaders` module says how they are
//!   made.
//!
//! **What it does not place yet is said, never guessed.** A row outside a table (page 327) is
//! declined by name and its cells placed left to right; content flowed past a container's
//! bounded height extends past it, which page 290 allows (ADR 8173); a break inside a positioned
//! or tiled container, a break target, a leader or an overflow target named
//! by a SOM expression, a subform set as a leader and a break decided by a
//! script are declined by name; a member aligned against a tiled flow's direction (pages 283–284 show it only in figures)
//! and an angle that is not a multiple of 90 (page 732), placed unturned, are declined by name; so are the contents whose size this
//! layout does not read — rich text — an inline caption before a
//! content that is not text or holding an image or a figure, `radix` alignment, a tab leader aligned to the page in text laid unturned,
//! and a broken line holding a character whose UAX #14 class page 56's breaking does
//! not read. A choice list displayed open (page 653) is placed closed and said to be; a check box with no `items` has no on value to read (page 759) and is said to be. A
//! signature widget is its frame with no content (page 1517 leaves its content to the
//! implementation) and is named in [`Layout::signatures`], because the signed state it displays
//! (pages 496 and 567) is the document's to say.
//!
//! **Text is the host's** (A1607): [`TextMetrics`] measures a run in a [`Font`] the template
//! names, and the tree carries each line as a [`TextRun`] in that font. No font program is read
//! here and none is looked up on the system.
//!
//! Every length is in points from the page's top-left corner, the `pageArea`'s origin (page 267),
//! x to the right and y down.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

pub use barcode::{BarcodeRefusal, PlacedBarcode};
use cuts::{Kept, Tag};
use page_aligned::PageLeader;
pub use turn::{Matrix, Turn};

use crate::locale::LocaleSet;
use crate::merge::{BoundItems, FormDom, FormNode, Property};
use crate::rich_text::markup::{Embed, EmbedKind};
use crate::rich_text::style::RuleStyle;
use crate::template::{
    Border, BoxModel, Caption, Class, Construct, Container, Decoration, Draw, Edge, Figure, Fixed,
    Font, HAlign, ImageContent, MAX_SEARCHED, MAX_TYPEFACE, Margin, Mark, Member, Para, Placement,
    Presence, Rgb, RichDefault, Shape, SomNode, Strategy, Template, Unresolved, VAlign, Widget,
    measurement,
};

/// How far, in points, members may reach past a tiled line's width and still be on it: far below
/// anything a page shows, and far above the rounding of a sum of widths stated in another unit —
/// 3.3mm and 40.7mm converted to points exceed 44mm by 1.4e-14, and members a template sized to
/// fill the line exactly would otherwise each take a line of their own (ADR 8374).
const FIT_TOLERANCE: f64 = 1e-6;

/// What a member of a flowing parent that aligns itself by a text-only alignment is declined
/// with: page 845 defines `justify`, `justifyAll` and `radix` for lines of text.
const FLOWED_TEXT_ALIGN: &str = "aligns itself by justify, justifyAll or radix, which page 845 \
                                 defines for lines of text and not for an object in a flowing \
                                 parent";

/// What an object turned by an angle page 732 does not allow is declined with.
const ROTATE_UNUSABLE: &str = "is rotated by an angle that is not a multiple of 90 degrees, which \
                               page 732 requires; it is placed unturned";

/// The most layout nodes one layout makes.
///
/// XFA 3.3 states no limit, so this is a resource bound rather than a reading (principle 3): a
/// repeated subform's `draw`s are placed once for each instance, so a form within the merge's own
/// bound ([`crate::merge::MAX_FORM_NODES`]) can still ask for its node count times its `draw`s.
/// Four times the merge's bound is far past every sampled form's page one.
pub const MAX_LAYOUT_NODES: usize = 1 << 20;

/// How many bytes of text one layout holds for each node of its budget: what it set, each run at
/// its own cost besides, the markup it read, and what it said of its objects.
///
/// XFA 3.3 states no limit. A `draw`'s text is the template's once and the layout's for each
/// instance of the container it lies in, a rich text may insert one field's value any number of
/// times (page 1222), and a leader's is laid down on every page, so that neither the packets'
/// bytes nor [`MAX_LAYOUT_NODES`] bounds it. A node's worth here is a few lines of print, and a
/// long paragraph takes what the boxes about it leave (principle 3, ADR 9891).
const TEXT_FOR_EACH_NODE: usize = 256;

/// The most text one layout holds, in bytes, its tables' column widths among it: twice what the
/// merge's nodes may.
pub const MAX_LAYOUT_TEXT: usize = MAX_LAYOUT_NODES * TEXT_FOR_EACH_NODE;

/// The most text one object sets, in bytes: some thousand pages of print. A line or a run may be
/// one character, so that measuring one object's text takes a hundred times the text, before the
/// layout's own bound is asked (principle 3, ADR 9891).
const MAX_OBJECT_TEXT: usize = 4 << 20;

/// What an object whose text is past [`MAX_OBJECT_TEXT`] is declined with.
const TOO_LONG: &str = "holds more than the 4 194 304 bytes of text one object sets, a resource \
                        bound XFA 3.3 states none of; its text is not laid out";

/// What a run of text, a bar of a barcode or a remark counts for beside its characters.
const RUN_COST: usize = 64;

/// How deep containers may lie in one another, those of the leaders and trailers laid down in
/// them included: as deep as a packet's elements may, since the layout goes down the call stack
/// once for each. A leader's content may name a bookend leader of its own (page 317), so that a
/// chain of them is as long as the template (principle 3, ADR 9891).
const MAX_LAID_DEPTH: usize = crate::xml::MAX_DEPTH;

/// How many looks at its nodes and lines pagination takes for each node of its budget.
///
/// A cut looks at the members it crosses, found by their heights, so an ordinary form is looked
/// at a few times a node; a form whose members all reach past every page crosses each of them
/// with every cut, the square of its size within [`MAX_LAYOUT_NODES`]. XFA 3.3 states no limit,
/// so this too is a resource bound (principle 3; ADR 9544).
const LOOKS_FOR_EACH_NODE: usize = 64;

/// The most looks one layout's pagination takes.
pub const MAX_LAYOUT_LOOKS: usize = MAX_LAYOUT_NODES * LOOKS_FOR_EACH_NODE;

/// What a broken line holding a character whose UAX #14 class the `text` module does not read
/// says (page 56; ADRs 7581 and 7925).
const UNREAD_BREAKS: &str = "breaks a line by UAX #14 (page 56), and holds a character whose \
                             line-breaking class this layout does not read";

/// A text measurement the host supplies, in the font the template names (A1607).
///
/// The layout needs two facts of a font and nothing else: how far a run of text advances, and how
/// far a line reaches above and below its baseline. Which face stands for a typeface, and where
/// its program comes from, is the host's to decide; the [`TextRun`]s it is handed back name the
/// same [`Font`], so that the face it measured with is the face it draws with.
pub trait TextMetrics {
    /// How far `text`, one line of it read left to right, advances when set in `font`, in points.
    fn advance(&self, font: &Font, text: &str) -> f64;
    /// How far `text` advances in `font` where it is one run of a line whose text on either side
    /// of it is `neighbours`: a run of rich text that begins or ends inside a word, read right to
    /// left where `right_to_left` (UAX #9's odd level, page 57; [`TextRun::right_to_left`]). A
    /// host that joins a cursive script's letters across the run's ends measures them joined, as
    /// it draws them ([`TextRun::neighbours`]), and one that kerns by the face's pairs (page 742)
    /// pairs the glyphs in the run's direction, as it draws them; one that does neither measures
    /// the run alone, which is what this default does.
    fn advance_between(
        &self,
        font: &Font,
        text: &str,
        neighbours: &Neighbours,
        right_to_left: bool,
    ) -> f64 {
        let _ = (neighbours, right_to_left);
        self.advance(font, text)
    }
    /// Why `text` set in `font`, whose [`Font::pair_kerning`] asks for its face's pairs (page
    /// 742's `kerningMode`, page 1203's `kerning-mode`), is not measured and drawn kerned by
    /// them, as the phrase the layout declines its container by; `None` where it is, a face whose
    /// program states no pairs among them (it is kerned by none). The default is a host that
    /// kerns nothing, which says so.
    fn unkerned(&self, font: &Font, text: &str) -> Option<&'static str> {
        let _ = (font, text);
        Some(UNKERNED_BY_HOST)
    }
    /// How far a line set in `font` reaches above and below its baseline, in points.
    fn line(&self, font: &Font) -> LineMetrics;
}

/// The decline of a font's pair kerning by a host that kerns nothing ([`TextMetrics::unkerned`]).
pub const UNKERNED_BY_HOST: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                                    kerning-mode, page 1203), which this host does not set";

/// A font's vertical reach, in points, each measured away from the baseline and not negative.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LineMetrics {
    /// The height above the baseline.
    pub ascent: f64,
    /// The depth below the baseline.
    pub descent: f64,
}

impl LineMetrics {
    /// One line's height: page 52 sums the lines' heights, each the reach of its characters
    /// above and below the baseline.
    #[must_use]
    pub fn height(self) -> f64 {
        self.ascent + self.descent
    }
}

/// Why a layout stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    /// The layout would make more than [`MAX_LAYOUT_NODES`] nodes.
    #[error("the layout would make more than {MAX_LAYOUT_NODES} nodes")]
    TooLarge,
    /// The layout would hold more than [`MAX_LAYOUT_TEXT`] bytes of text and column widths.
    #[error("the layout would hold more than {MAX_LAYOUT_TEXT} bytes of text and column widths")]
    TooMuchText,
    /// Cutting the form into pages would take more than [`MAX_LAYOUT_LOOKS`] looks at its nodes.
    #[error(
        "cutting the form into pages would look at its nodes more than {MAX_LAYOUT_LOOKS} times"
    )]
    TooMuchWork,
}

/// A rectangle on the page, in points: its top-left corner, its width and its height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// The left edge.
    pub x: f64,
    /// The top edge.
    pub y: f64,
    /// The width.
    pub w: f64,
    /// The height.
    pub h: f64,
}

impl Rect {
    /// The right edge.
    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    /// The bottom edge.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.h
    }
}

/// What a layout node is a copy of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The page's `pageArea`, by its template index.
    PageArea(usize),
    /// A `contentArea`, by its index in [`Template::content_area`]'s list.
    ContentArea(usize),
    /// A container of the Form DOM: its template index and its Form DOM node.
    Container {
        /// The template container.
        template: usize,
        /// The Form DOM node, which carries its data.
        form: usize,
    },
    /// A `draw`, by its index in [`Template::draw`]'s list.
    Draw(usize),
    /// A container of a leader or trailer the layout laid down itself (XFA 3.3 pages 314–326),
    /// by its template index: no node of the Form DOM carries it.
    Laid(usize),
}

/// One line of text placed on the page, or one text layout unit of a line `justify` or
/// `justifyAll` spreads (page 59).
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    /// The line's characters.
    pub text: String,
    /// The font the template names for it, which the host measured it in.
    pub font: Font,
    /// Where the line starts.
    pub x: f64,
    /// Where its baseline lies.
    pub baseline: f64,
    /// How far it advances, as the host measured it.
    pub advance: f64,
    /// The lines drawn with it: its font's, or rich text's `text-decoration` (page 1208) in their
    /// place. A run of no text that is no leader is the blank region a spread line puts in place of
    /// white space (page 59), and carries the lines that cross a word break (page 744).
    pub decoration: Decoration,
    /// The rule a tab stop's leader draws across the room before the stop (page 63), where this
    /// run is that room: its text is empty, and the rule runs from [`Self::x`] across
    /// [`Self::advance`] on [`Self::baseline`] in the font's colour.
    pub rule: Option<LeaderRule>,
    /// A tab leader aligned to the page whose room this run is, until the layout's last pass lays
    /// its cycles on the page's grid (page 65, [`page_aligned`]); `None` in every finished layout.
    pub(crate) page_leader: Option<PageLeader>,
    /// Whether its characters lie in a right-to-left segment (UAX #9's odd level, page 57): they
    /// are held in their stored order and the host draws them from the run's right end to its
    /// left, each by its mirrored glyph where UAX #9's rule L4 names one (ADR 8293).
    pub right_to_left: bool,
    /// The text of its line on either side of it, where it is one run of several: a style
    /// change inside a word leaves the word's letters in two runs, and a cursive script's letters
    /// join across that boundary as they do inside a run (ADR 8351). Empty for a run that is its
    /// line's only text.
    pub neighbours: Neighbours,
}

/// The text a run's line holds before and after it, in stored order (ADR 8351), as far as
/// [`Self::MOST`] characters each way: a line of many runs would otherwise hold itself once for
/// each of them (ADR 9891).
///
/// The layout names the text and nothing of what it means: which characters join, and across
/// which faces, is the host's to decide, as the face a run is drawn in is (A1607).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Neighbours {
    /// The line's text before the run.
    pub before: String,
    /// The line's text after the run.
    pub after: String,
}

impl Neighbours {
    /// The most characters held each way. What is asked of them is the nearest letter, past any
    /// marks between, and no letter carries this many.
    pub const MOST: usize = 64;
}

/// A tab leader's rule (XFA 3.3 pages 63–64): `rule(ruleStyle [ruleThickness])`, "drawn in the
/// current text color" across the room before the stop, the leader's text sharing "the same
/// baseline as the text that precedes and follows it". Where the rule lies against the baseline,
/// and how long a dash or a dot is, the pages do not state, and the host that draws it chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeaderRule {
    /// `ruleStyle`: `solid`, `dashed` or `dotted`, `double`, `groove` and `ridge` read as solid,
    /// which page 64 permits.
    pub style: RuleStyle,
    /// `ruleThickness` in points, where the stop states one; where it states none the host draws
    /// the rule as thick as its underline.
    pub thickness: Option<f64>,
    /// How far the room starts from the origin of the grid a dashed or dotted rule's repetitions
    /// are counted on, so that leaders on different lines line up as the text leaders' do: the
    /// margin the stops are measured from (page 65's `leaderAlignment` `none`, ADR 1722), or the
    /// page's right edge, from which a leader aligned to the page lies to the left (`page`, ADR
    /// 8013), so that this distance is then negative.
    pub from_grid: f64,
}

/// One node of the layout: an object placed on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// What it is a copy of.
    pub source: Source,
    /// The node it lies in; `None` for the page area.
    pub parent: Option<usize>,
    /// Its nominal extent (page 49).
    pub extent: Rect,
    /// Its nominal content region: the extent less its margins (page 50).
    pub content: Rect,
    /// Whether it is drawn: an `invisible` object takes space and is not (page 732).
    pub visible: bool,
    /// Its text, a line a run — a unit a run on a spread line — in reading order.
    pub text: Vec<TextRun>,
    /// Its `border`, where it states one (XFA 3.3 pages 38 and 629), drawn about its nominal
    /// extent.
    pub border: Option<Border>,
    /// A `draw`'s geometric figure, where its `value` holds one (pages 604, 768 and 824), drawn in
    /// its nominal content region.
    pub figure: Option<Figure>,
    /// Where pagination cut it across a content area's boundary (pages 290–294): a border whose
    /// `break` is `open` is left open there (page 629).
    pub cut: Cut,
    /// A field's widget, where its `ui` holds one that draws a frame (pages 53–54).
    pub widget: Option<WidgetFrame>,
    /// The image it shows, where it shows one (pages 750–751): a `draw`'s `image`, or an
    /// `imageEdit` field's value.
    pub image: Option<PlacedImage>,
    /// What its caption shows where that is an image or a geometric figure (pages 643–645), placed
    /// in the caption's region less the caption's margin; a caption's text is in `text`.
    pub caption_graphic: Option<CaptionGraphic>,
    /// The barcode it shows, where its `ui` is a `barcode` (XFA 3.3 chapter 12): its symbol's
    /// bars, or why they are not drawn.
    pub barcode: Option<PlacedBarcode>,
    /// Its own turn about its anchor point (pages 55 and 732), where it states one the layout
    /// builds; everything above lies in its own unturned coordinates, and [`Page::matrix`] maps
    /// them onto the page.
    pub turn: Option<Turn>,
}

impl Node {
    /// Moves the node, its rectangles and its text, by `dx` and `dy`.
    pub(crate) fn moved_by(&mut self, dx: f64, dy: f64) {
        let shift = |rect: &mut Rect| {
            rect.x += dx;
            rect.y += dy;
        };
        shift(&mut self.extent);
        shift(&mut self.content);
        if let Some(widget) = &mut self.widget {
            shift(&mut widget.region);
            if let Some(check) = &mut widget.check {
                shift(&mut check.region);
            }
            widget.selected.iter_mut().for_each(shift);
        }
        if let Some(image) = &mut self.image {
            shift(&mut image.region);
        }
        if let Some(graphic) = &mut self.caption_graphic {
            shift(graphic.region_mut());
        }
        if let Some(Ok(bars)) = self.barcode.as_mut().map(|barcode| barcode.symbol.as_mut()) {
            bars.iter_mut().for_each(shift);
        }
        for run in &mut self.text {
            run.x += dx;
            run.baseline += dy;
        }
        if let Some(turn) = &mut self.turn {
            turn.about.0 += dx;
            turn.about.1 += dy;
        }
    }

    /// The box the node's extent covers under its own turn, in its parent's coordinates: its
    /// extent where it is not turned. A flow and a table place a member by this box, page 286's
    /// "adjusted axes of the container".
    pub(crate) fn footprint(&self) -> Rect {
        self.turn.map_or(self.extent, |turn| {
            turn::footprint(self.extent, turn.matrix())
        })
    }
}

/// A field's widget as placed (XFA 3.3 pages 53–54): the region it fills, its own border, and
/// what it draws there besides the value's text.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetFrame {
    /// The region the widget fills: the field's nominal content region less its caption's region
    /// (pages 53 and 643). Its own margin insets the value within it (page 54).
    pub region: Rect,
    /// Its own `border`, drawn about [`Self::region`] under the value (pages 38 and 54).
    pub border: Option<Border>,
    /// A check box or a radio button, where the widget is a `checkButton` (pages 650–651).
    pub check: Option<CheckBox>,
    /// The rows of an open choice list that hold its current selection, each highlighted under
    /// its text (page 483), and cut to the widget's margined region; none for any other widget.
    pub selected: Vec<Rect>,
    /// A text widget's comb (page 657), where it states one.
    pub comb: Option<CombFrame>,
}

impl WidgetFrame {
    /// Where the tines of its comb stand, from left to right: between each two of its cells, which
    /// divide [`Self::region`] into equal widths (page 657). None where it has no comb, or one of
    /// a single cell.
    #[must_use]
    pub fn tines(&self) -> Vec<f64> {
        let Some(comb) = &self.comb else {
            return Vec::new();
        };
        let width = self.region.w / f64::from(comb.cells);
        (1..comb.cells)
            .map(|tine| self.region.x + width * f64::from(tine))
            .collect()
    }
}

/// A comb as placed (page 657): "\[a]n element that causes a field to be presented with vertical
/// lines between the character positions". Its cells divide the widget's region into equal
/// widths, one character to each; "\[e]ach tine of the comb is the full height of the field. Each
/// tine's color and width is that defined for the widget border's third (bottom) edge."
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFrame {
    /// How many cells: `numberOfCells`, else the value's `maxChars`, else one (page 657).
    pub cells: u32,
    /// The edge its tines are drawn with: the widget border's bottom edge. Page 488 says "the
    /// comb is part of this border", so where the widget draws no border — none stated, one
    /// hidden, or one that states no edge (page 38) — no tine is drawn (`None`), and the value is
    /// still placed in the cells (ADR 8749).
    pub tine: Option<Edge>,
}

/// A check box or a radio button as placed (pages 650–651).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckBox {
    /// The outline's square, `size` across, placed in the widget's margined region by the field's
    /// `para` alignment (a choice the module comment states).
    pub region: Rect,
    /// Its `shape`.
    pub shape: Shape,
    /// Its `mark`.
    pub mark: Mark,
    /// Whether its state is asserted: the field's value is its first `items` value, the on value
    /// (page 759).
    pub asserted: bool,
    /// The colour its mark is drawn in: the field's font colour (page 734).
    pub colour: Rgb,
}

/// An image as placed (pages 750–751): its content and the region its `aspect` maps it to.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedImage {
    /// The `image`, its data the field's value where an `imageEdit` field shows it.
    pub content: ImageContent,
    /// The nominal content region of its container (page 750), less a caption's region and, in a
    /// field, the widget's margin.
    pub region: Rect,
}

/// A caption's content that is not text, as placed (pages 643–645): page 645's `value` "encloses
/// a single unit of data content", and an image (page 750) and a geometric figure (page 1513) are
/// each one.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptionGraphic {
    /// An image, mapped into the caption's region by its `aspect` (pages 750–751).
    Image(PlacedImage),
    /// A geometric figure, drawn in `region` as a draw's is in its content region (pages 604, 768
    /// and 824).
    Figure {
        /// The figure.
        figure: Figure,
        /// The caption's region less the caption's margin.
        region: Rect,
    },
}

impl CaptionGraphic {
    /// The region it is placed in.
    #[must_use]
    pub fn region(&self) -> Rect {
        match self {
            Self::Image(image) => image.region,
            Self::Figure { region, .. } => *region,
        }
    }

    /// The region it is placed in, to move.
    fn region_mut(&mut self) -> &mut Rect {
        match self {
            Self::Image(image) => &mut image.region,
            Self::Figure { region, .. } => region,
        }
    }
}

/// The sides of a node a cut at a content area's boundary passed through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cut {
    /// Its top lies in an earlier content area: this piece continues it.
    pub above: bool,
    /// Its bottom lies in a later content area: the next piece continues it.
    pub below: bool,
}

/// One page: its nodes in the order page 288 adds them to the Layout DOM, which is the order they
/// are drawn in — the `pageArea` first, its background, then the content area and its content.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    /// The nodes; a node's parent comes before it.
    pub nodes: Vec<Node>,
}

/// An object the layout reached and said something of: what it is, and what was said, with its
/// page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    /// The object's name, or its class where it has none.
    pub object: String,
    /// What was said.
    pub what: &'static str,
}

/// The decline of a field whose `format` picture the picture module does not read.
const PICTURE_UNREAD: &str = "states a format picture this reader does not read, so its value is \
                              shown unformatted";

/// Whether `locale` is an English one (page 155's `language_country`).
fn english(locale: &str) -> bool {
    locale
        .trim()
        .split(['_', '-'])
        .next()
        .is_some_and(|language| language.eq_ignore_ascii_case("en"))
}

/// The decline of a prototype reference the template reading did not follow
/// ([`Template::prototypes_unfollowed`], ADR 8447): the object a remark of it names is the
/// reference as written.
const PROTOTYPE_UNFOLLOWED: &str = "is a prototype reference the template reading does not follow \
                                    (pages 226–229), so what names it is laid out with only what \
                                    it states itself";

/// Text whose paragraph enables auto-hyphenation (`hyphenation`'s `hyphenate`, page 748) and
/// that wraps, where page 56 uses it; a text that does not wrap is laid out as it is (ADR 8463).
/// Page 65 breaks a word "on an accepted hyphenation boundary" of the language the text block's
/// locale infers, "generally determined using a dictionary", and its controls only narrow
/// those points; the standard states no boundary of any language, so none is invented (ADR 8518).
const AUTO_HYPHENATION: &str = "wraps a paragraph that enables auto-hyphenation (hyphenate, pages \
                                56 and 748), whose points page 65 leaves to a language's accepted \
                                hyphenation boundaries, which this layout holds for no language";

/// An embedded object that names a container whose text is not a plain value (page 1222).
const EMBED_UNREAD: &str = "names an embedded object that is not a field of plain text (xfa:embed, \
                            page 1222), whose text this layout does not take";

/// A comb whose value is rich text or text that is not simply left to right (page 657: "Rich
/// text is not supported in comb fields").
const COMB_UNSET: &str = "presents in a comb (XFA 3.3 page 657) a value that is rich text, which \
                          page 657 does not support in a comb, or text that is not simply left to \
                          right, whose cells this layout does not order; the value is set as a line \
                          of text, and the tines are drawn";

/// A check box whose items data binds (page 212): its on and off values are the template's.
const CHECK_BOX_BOUND_ITEMS: &str = "receives its items from data by bindItems (XFA 3.3 page 212), \
                                     and a check button's on and off values are read from the \
                                     template's items";

/// A form laid out: its pages, and what the layout declined or warned of.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// The pages, in order.
    pub pages: Vec<Page>,
    /// The constructions reached that this layout does not place yet, each by name.
    pub declined: Vec<Remark>,
    /// The warnings XFA 3.3 asks a layout processor to emit (page 277).
    pub warned: Vec<Remark>,
    /// The signature widgets laid out, each by its field's name: each displays whether the
    /// document is signed (pages 496 and 567), which the document says and the form does not.
    pub signatures: Vec<String>,
}

/// Lays out the Form DOM `form`, merged from `template`, measuring text with `metrics` and
/// formatting a field's value in the locales of `locales` (page 164, Rule 3).
///
/// # Errors
///
/// [`LayoutError::TooLarge`]: the layout would pass [`MAX_LAYOUT_NODES`].
pub fn lay_out(
    template: &Template,
    form: &FormDom,
    locales: &LocaleSet,
    metrics: &dyn TextMetrics,
) -> Result<Layout, LayoutError> {
    lay_out_within(template, form, locales, metrics, MAX_LAYOUT_NODES)
}

/// [`lay_out`] under a node budget of `budget`, so that a test can reach the bound.
fn lay_out_within(
    template: &Template,
    form: &FormDom,
    locales: &LocaleSet,
    metrics: &dyn TextMetrics,
    budget: usize,
) -> Result<Layout, LayoutError> {
    lay_out_counting(template, form, locales, metrics, budget).map(|(layout, _)| layout)
}

/// [`lay_out_within`], answering as well how many nodes the layout looked at to find what it
/// places, so that a test can hold the work to the page's size (2489-Z01).
fn lay_out_counting(
    template: &Template,
    form: &FormDom,
    locales: &LocaleSet,
    metrics: &dyn TextMetrics,
    budget: usize,
) -> Result<(Layout, usize), LayoutError> {
    let searches = Cell::new(MAX_SEARCHED);
    let instances = leaders::instances(template, form, form.nodes().len(), &searches);
    let mut run = Run {
        template,
        form: form.nodes(),
        laid: &instances.nodes,
        laid_roots: instances.roots.clone(),
        laid_short: instances.short.clone(),
        laying: Vec::new(),
        breaking: false,
        dom: form,
        searches: &searches,
        locales,
        metrics,
        budget,
        placed: 0,
        text: 0,
        weighed: (0, 0),
        columns: 0,
        depth: 0,
        embedded: 0,
        first_instances: None,
        nodes: Vec::new(),
        reach: Vec::new(),
        flowing: BTreeMap::new(),
        flows: BTreeMap::new(),
        layout: Layout::default(),
        looked_at: 0,
        plans: BTreeMap::new(),
        aligning: table::Aligning::default(),
        paragraphs: BTreeMap::new(),
        leading_table: None,
    };
    // Pages 226–229: an element whose prototype reference was not followed keeps only what it
    // states itself, so its font, size and box would be the defaults rather than the form's; each
    // reference is declined by its text, once, rather than laid out silently (ADR 8447). One that
    // names no element of this template loses nothing the form states: page 229's defaults are
    // what it specifies (ADR 8462).
    let mut unfollowed_said = BTreeSet::new();
    for unfollowed in template
        .prototypes_unfollowed()
        .iter()
        .filter(|unfollowed| !unfollowed.names_nothing)
    {
        if unfollowed_said.insert(unfollowed.reference.as_str()) {
            run.layout.declined.push(Remark {
                object: unfollowed.reference.clone(),
                what: PROTOTYPE_UNFOLLOWED,
            });
        }
    }
    if let Some(root) = run.form.iter().position(|node| node.parent.is_none()) {
        run.paginate(root)?;
    }
    // Only now is every node where it stays, and so every page's edge known to its leaders.
    page_aligned::align(&mut run.layout, template, metrics);
    Ok((run.layout, run.looked_at))
}

/// What one object brings to its parent's layout: its box model, its font, its presence, its
/// content, its paragraph and caption, and whether it is a geometric figure or an image, which
/// does not grow (page 276).
struct Object<'a> {
    source: Source,
    name: String,
    box_model: &'a BoxModel,
    /// A `draw`'s figure (pages 604, 768 and 824).
    figure: Option<&'a Figure>,
    font: &'a Font,
    presence: Presence,
    content: Content,
    para: &'a Para,
    caption: Option<&'a Caption>,
    grows: bool,
    /// Whether its margins apply: an `area` has none (page 264).
    margined: bool,
    /// Whether its text wraps at its width (page 56): a field's only where its `textEdit` is
    /// `multiLine` (page 866).
    wraps: bool,
    /// A field's widget: its border, its margin as page 54 resolves it, and a check box.
    widget: Option<WidgetPlan>,
    /// The image it shows (pages 750–751).
    image: Option<ImageContent>,
    /// The locale it states or inherits from its container (page 153), which sets the direction
    /// its text flows in (page 282); `None` where none is stated, the prevailing one standing.
    locale: Option<&'a str>,
}

/// A field's widget before it is placed (pages 53–54 and 650–651).
struct WidgetPlan {
    border: Option<Border>,
    /// Its margin, page 54's default resolved.
    margin: Margin,
    /// A check box: its size, shape and mark, and whether it is asserted.
    check: Option<(f64, Shape, Mark, bool)>,
    /// An open choice list's selected rows, counted from its first (page 483).
    selected: Vec<u32>,
    /// A text widget's comb: its cells (page 657).
    comb: Option<u32>,
}

/// What an object's content is, for its natural size (Appendix B, pages 1511–1517).
enum Content {
    /// Text, set in the object's font and paragraph.
    Text(String),
    /// Rich text, each run in the font its markup computes over the object's (pages 43 and 45).
    Rich(Box<rich::Read>),
    /// A box of a fixed size and no text: a check box's or a radio button's (page 1512).
    Box(f64, f64),
    /// A barcode's symbol and legend (chapter 12), sized once its widget's region is known.
    Barcode(Box<barcode::Plan>),
    /// Nothing of its own: an empty object, a button (page 1512), or a content declined by name.
    Nothing,
}

/// One line of text measured: its characters, its advance, how far its last text layout unit
/// reaches, which is what alignment places (page 59), and whether it begins or ends a paragraph
/// (page 278: a newline ends a line, U+2029 a paragraph). A line of a record that holds a tab
/// carries its runs as its stops placed them (page 61), set from the margin.
struct Line {
    text: String,
    advance: f64,
    reach: f64,
    first: bool,
    last: bool,
    tabbed: Option<Vec<rich::TabbedRun>>,
}

/// An object's own text measured: plain, in one font and paragraph, or rich.
enum Measured {
    /// Plain text.
    Plain(Block),
    /// Rich text.
    Rich(rich::Block),
}

impl Measured {
    /// The size the text fills.
    fn size(&self) -> (f64, f64) {
        match self {
            Self::Plain(block) => (block.width, block.height),
            Self::Rich(block) => (block.width, block.height),
        }
    }
}

/// Where a caption's last line lies among the runs it was set as: how many runs end the set, and
/// the line's baseline. An inline caption moves that line onto the content's first (page 643).
#[derive(Debug, Clone, Copy, Default)]
struct LastLine {
    runs: usize,
    baseline: f64,
}

impl LastLine {
    /// The last line of plain text set as `set`: the runs on the lowest baseline, which end it,
    /// since plain text is set line by line and raises no run.
    fn of_plain(set: &[(TextRun, usize)]) -> Self {
        let baseline = set
            .iter()
            .map(|(run, _)| run.baseline)
            .fold(f64::NEG_INFINITY, f64::max);
        let runs = set
            .iter()
            .rev()
            .take_while(|(run, _)| run.baseline >= baseline)
            .count();
        Self { runs, baseline }
    }
}

/// A block of text measured in one font and paragraph: its lines, its font's reach, each line's
/// height and the space between paragraphs, and the size it fills (pages 52, 61 and 800).
struct Block {
    lines: Vec<Line>,
    metrics: LineMetrics,
    line_height: f64,
    between: f64,
    width: f64,
    height: f64,
}

/// The object a layout target is evaluated for: page 360 evaluates a SOM target "in the context
/// of the object that is currently being laid down", the Form DOM node `form` that states it,
/// an instance of the template container `here`. A node the layout made itself, a leader's or a
/// trailer's (the `leaders` module), is in no Form DOM, and neither is a template container read
/// for its targets alone (`None`): their targets are resolved in the template from `here`.
#[derive(Clone, Copy)]
struct Scope<'t> {
    template: &'t Template,
    dom: &'t FormDom,
    /// The nodes the layout's targets may still visit between them ([`MAX_SEARCHED`]).
    searches: &'t Cell<usize>,
    form: Option<usize>,
    here: usize,
}

impl Scope<'_> {
    /// The template node `target`, a SOM expression, names in this context. The template answers
    /// wherever an index counts nodes that each stand for one instance (ADR 8253); where it
    /// counts instances of a container that may repeat, the Form DOM's instances answer, each
    /// index counting them (pages 101 and 115–120, ADR 8261).
    fn resolve(self, target: &str) -> Result<SomNode, Unresolved> {
        let in_template = self
            .template
            .resolve_within(self.here, target, self.searches);
        let Some(form) = self.form.filter(|&form| self.dom.node(form).is_some()) else {
            return in_template;
        };
        if !counts_instances(in_template) {
            return in_template;
        }
        let named = self
            .dom
            .resolve_within(self.template, form, target, self.searches)?;
        // not a repair: a node the Form DOM handed out has a template node.
        self.dom.template_node(named).ok_or(Unresolved::Nothing)
    }
}

/// Whether the template declined a resolution because an index counts the instances of a
/// container that may repeat, which only the Form DOM can answer.
fn counts_instances(resolved: Result<SomNode, Unresolved>) -> bool {
    matches!(
        resolved,
        Err(Unresolved::Declined(
            Construct::InferredIndex | Construct::RepeatingInstances
        ))
    )
}

/// One layout in progress: the page being built and what has been said.
struct Run<'a> {
    template: &'a Template,
    form: &'a [FormNode],
    /// The Form DOM `form` is the nodes of, for what step 5 copied into a draw (page 211).
    dom: &'a FormDom,
    /// [`Scope::searches`], the leaders' and trailers' first look at their targets included.
    searches: &'a Cell<usize>,
    locales: &'a LocaleSet,
    metrics: &'a dyn TextMetrics,
    budget: usize,
    /// How many nodes every page so far holds, the one being built included.
    placed: usize,
    /// How much text it holds, which [`MAX_LAYOUT_TEXT`] bounds, and how many of its declines and
    /// of its warnings that counts.
    text: usize,
    weighed: (usize, usize),
    /// How many columns the tables' plans hold, which count against the same bound.
    columns: usize,
    /// How many containers the one being laid out lies in, itself included.
    depth: usize,
    /// How many bytes the embedded objects of the rich text being read inserted.
    embedded: usize,
    /// The first Form DOM node of each template container, made where an embedded object first
    /// asks for one.
    first_instances: Option<BTreeMap<usize, usize>>,
    nodes: Vec<Node>,
    /// Beside each node of `nodes`, the right and bottom edges its members' extents reach so far,
    /// in its content region: a member adds its extent as it closes, so a node's content is known
    /// when it closes without a look at any other node (2489-Z01).
    reach: Vec<(f64, f64)>,
    layout: Layout,
    /// How many Form DOM nodes were looked at to find a node's members, which a test holds to the
    /// page's size.
    looked_at: usize,
    /// Each open node that flows its content (page 279): its flow, and its members in the order
    /// they closed, which is document order — the order page 280 places them in.
    flowing: BTreeMap<usize, (Flow, Vec<usize>)>,
    /// Each node that flows its content, kept after it closes, for pagination's cuts.
    flows: BTreeMap<usize, Flow>,
    /// The layout's own instances of its leaders and trailers, numbered after `form`'s nodes
    /// (the `leaders` module).
    laid: &'a [FormNode],
    /// Each leader or trailer subform's instance root, by its template index.
    laid_roots: BTreeMap<usize, usize>,
    /// The leader and trailer subforms whose instances the merge's bound cut short.
    laid_short: BTreeSet<usize>,
    /// The leader and trailer instances being laid out, one inside another.
    laying: Vec<usize>,
    /// Each table's columns and rows by its Form DOM node, measured once at their natural sizes
    /// (page 329; the `table` module), and each row laid alone against a table's columns.
    plans: BTreeMap<usize, table::Plan>,
    /// The tables, rows and cells being laid out against a plan.
    aligning: table::Aligning,
    /// Beside each node that holds text, each of its runs' paragraph, for page 291's orphans and
    /// widows.
    paragraphs: BTreeMap<usize, Vec<Tag>>,
    /// The table, by its Form DOM node, whose overflow leaders and trailers are being laid out: a
    /// row among them takes its columns (page 332).
    leading_table: Option<usize>,
    /// Whether the root subform is being laid out into the galley pagination cuts, where breaks
    /// are taken: a tiled member that breaks before, or follows one that breaks after, then
    /// begins a new line (ADR 8934).
    breaking: bool,
}

/// A flowing layout this module places (pages 280–282).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    /// `tb`: each member below the one before, at the container's left edge (page 280).
    TopToBottom,
    /// `lr-tb`: each member right of the one before, or where it does not fit, on a new line at
    /// the left edge (page 281).
    LeftToRight,
    /// `rl-tb`: the same from the right (page 282).
    RightToLeft,
    /// `table`: its rows one below another, each cell aligned in its column (pages 327–332).
    Table,
    /// `row`: a table's row, its cells left to right in the table's columns (page 327).
    Row,
    /// `rl-row`: the same from the right (page 327).
    RightToLeftRow,
}

/// Where on a tiled line a member's `hAlign` puts it (pages 282–284, ADR 8855): at the edge the
/// flow starts from, centred, or at the edge it runs towards. Ordered as a line holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Zone {
    /// The flow's own edge: `left` in `lr-tb`, `right` in `rl-tb`, and the default of each.
    Start,
    /// `center`.
    Centre,
    /// The opposite edge.
    End,
}

impl Zone {
    /// The zone `h_align` names in a tiled `flow`. Page 282 makes the flow's own edge the default;
    /// a text-only alignment (page 845) is placed there too, declined by its caller.
    fn of(flow: Flow, h_align: Option<HAlign>) -> Self {
        match (flow, h_align) {
            (_, Some(HAlign::Center)) => Self::Centre,
            (Flow::LeftToRight, Some(HAlign::Right)) | (Flow::RightToLeft, Some(HAlign::Left)) => {
                Self::End
            }
            _ => Self::Start,
        }
    }
}

/// One tiled line's members as the flow takes them: each with its width and its zone.
type Tiled = Vec<(usize, f64, f64, Zone)>;

impl Flow {
    /// Whether the flow places its members one below another, as `tb` does and a table its rows
    /// (pages 280 and 329).
    fn downward(self) -> bool {
        matches!(self, Self::TopToBottom | Self::Table)
    }

    /// Whether the flow is a table's row (page 327).
    fn row(self) -> bool {
        matches!(self, Self::Row | Self::RightToLeftRow)
    }

    /// The flow a container's `strategy` names: `None` for positioned layout, and what a
    /// strategy this layout does not place yet is, by name.
    fn of(strategy: &Strategy) -> Result<Option<Self>, &'static str> {
        match strategy {
            Strategy::Positioned => Ok(None),
            Strategy::Flowed(value) => match value.as_str() {
                "tb" => Ok(Some(Self::TopToBottom)),
                "lr-tb" => Ok(Some(Self::LeftToRight)),
                "rl-tb" => Ok(Some(Self::RightToLeft)),
                "table" => Ok(Some(Self::Table)),
                "row" => Ok(Some(Self::Row)),
                "rl-row" => Ok(Some(Self::RightToLeftRow)),
                _ => Err("names a layout the template grammar does not list (page 846)"),
            },
        }
    }
}

/// A flowing container's members placed in its usable region: each member's place from the
/// region's top-left corner before alignment, and the width and height they fill.
struct Flowed {
    flow: Flow,
    placed: Vec<(usize, f64, f64)>,
    width: f64,
    height: f64,
}

impl<'a> Run<'a> {
    /// The value of the exclusion group the check button `form` lies in, where data gave the
    /// group its value and the button none: page 196's short exclusion format, in which "the
    /// fields rely on the value of their parent exclusion group to determine whether they are on
    /// or off". `None` for every other field, which relies on its own value (the long format).
    fn group_value(&self, form: usize, container: &Container) -> Option<&'a str> {
        let node = self.node(form)?;
        if node.data.is_some() || container.check_button.is_none() {
            return None;
        }
        let parent = node.parent?;
        let group = self.node(parent)?;
        let short = group.data.is_some() && !group.binds_a_group;
        if self.class_of(parent) != Some(Class::ExclGroup) || !short {
            return None;
        }
        // not a repair: a data value of no characters names no button, so every one is off.
        Some(group.value.as_deref().unwrap_or_default())
    }
}

impl Run<'_> {
    /// Lays out the members of the Form DOM node `form` — its containers' instances and its
    /// template container's `draw`s, in document order — inside the layout node `parent`.
    fn lay_members(&mut self, form: usize, parent: usize) -> Result<(), LayoutError> {
        let template = self.template;
        // A leader's or trailer's instance is the layout's own, numbered after the Form DOM's.
        let Some(container) = self.node(form).and_then(|node| template.get(node.template)) else {
            return Ok(());
        };
        // The Form DOM children grouped by their template container, each group in document order,
        // so that each template member finds its instances without a look at every child.
        let mut instances: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for child in self.form_children(form) {
            if let Some(node) = self.node(child) {
                instances.entry(node.template).or_default().push(child);
            }
        }
        self.looked_at = self
            .looked_at
            .saturating_add(instances.values().map(Vec::len).sum());
        for member in &container.members {
            match *member {
                Member::Container(child) => {
                    for &instance in instances.get(&child).map_or_default(Vec::as_slice) {
                        self.lay_container(instance, parent)?;
                    }
                }
                Member::Draw(index) => {
                    if let Some(draw) = self.template.draw(index) {
                        self.lay_draw(index, draw, form, parent)?;
                    }
                }
                // A page area's content areas are placed by `first_page`, not as background.
                Member::ContentArea(_) => {}
            }
        }
        Ok(())
    }

    /// Lays out the subform set `form` inside `parent`, the layout node its members lie in: its
    /// members in the Form DOM's order, which is the order the merge puts them in — data order
    /// for the matched members of an `unordered` one, "regardless of the order in which they are
    /// declared" (pages 349 and 852) — between its bookend leader and trailer (pages 314 and 625).
    /// A set holds subforms and sets alone, so no `draw`'s place among them is lost with the
    /// template's order.
    fn lay_set(
        &mut self,
        form: usize,
        container: &Container,
        parent: usize,
    ) -> Result<(), LayoutError> {
        let bookend = &container.paging.bookend;
        self.lay_bookend(form, bookend.leader.as_deref(), parent)?;
        let members: Vec<usize> = self.form_children(form).collect();
        self.looked_at = self.looked_at.saturating_add(members.len());
        for member in members {
            self.lay_container(member, parent)?;
        }
        self.lay_bookend(form, bookend.trailer.as_deref(), parent)
    }

    /// Lays out the Form DOM node `form`, a container, inside the layout node `parent`: a table,
    /// or a row laid alone against one, twice — at its natural sizes, then aligned (page 329).
    fn lay_container(&mut self, form: usize, parent: usize) -> Result<(), LayoutError> {
        if self.depth >= MAX_LAID_DEPTH {
            self.decline(
                form,
                "lies deeper in leaders and trailers that lay down one another than this layout \
                 follows; it is not laid down",
            );
            return Ok(());
        }
        self.depth = self.depth.saturating_add(1);
        let laid = match self.alignment(form, parent) {
            Some(columns) => self.lay_aligned(form, parent, columns),
            None => self.lay_container_once(form, parent),
        };
        self.depth = self.depth.saturating_sub(1);
        laid
    }

    /// Lays out the Form DOM node `form`, a container, inside the layout node `parent`, once.
    fn lay_container_once(&mut self, form: usize, parent: usize) -> Result<(), LayoutError> {
        let template = self.template;
        let Some(node) = self.node(form) else {
            return Ok(());
        };
        let Some(container) = template.get(node.template) else {
            return Ok(());
        };
        match container.class {
            // Page 264: a page set and its page areas are pages, not content; `first_page`
            // reads them.
            Class::PageSet | Class::PageArea => return Ok(()),
            // Page 851 gives a subform set no `x`, `y`, `w`, `h` or `margin`, so it has no box of its
            // own: its instances lie in its parent's.
            Class::SubformSet => {
                if container.paging.before.is_some() || container.paging.after.is_some() {
                    self.decline(
                        form,
                        "breaks before or after a subform set, which has no box of its own to \
                         break at (page 851); this layout does not place its break yet",
                    );
                }
                return self.lay_set(form, container, parent);
            }
            Class::Subform | Class::Field | Class::ExclGroup | Class::Area => {}
        }
        // Step 5's copies (XFA 3.3 pages 211–212): a field's `value` where its content is text,
        // its font's typeface and size, and its items; every other is named as not applied.
        let shows_text = container.class == Class::Field
            && !container.rich
            && matches!(
                container.ui.as_ref().map(|(ui, _)| ui.as_str()),
                None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList")
            );
        let (font, mut unapplied) = copied_font(&container.font, &node.properties);
        let value = if shows_text {
            copied_value(&node.properties).or(node.value.as_deref())
        } else {
            unapplied.extend(node.properties.iter().filter(|p| is_value(&p.target)));
            node.value.as_deref()
        };
        // Page 196: a button of a group given its data in the short format is on or off by the
        // group's value, whatever its own default is.
        let value = self.group_value(form, container).or(value);
        self.unapplied(&label(container), &unapplied);
        let content = if container.class == Class::Field {
            self.field_content(
                node.template,
                container,
                (value, &font),
                node.items.as_ref(),
            )
        } else {
            Content::Nothing
        };
        let (widget, image) = self.field_frame(container, value, &font, node.items.as_ref());
        let object = Object {
            source: Source::Container {
                template: node.template,
                form,
            },
            name: label(container),
            box_model: &container.box_model,
            figure: None,
            font: &font,
            presence: node.presence,
            content,
            para: &container.para,
            caption: container.caption.as_ref(),
            grows: true,
            margined: container.class != Class::Area,
            // Page 483: an open list's items are its rows, each one line (`OpenList`).
            wraps: container.multi_line && open_list(container, node.items.as_ref()).is_none(),
            widget,
            image,
            locale: self.template.locale(node.template),
        };
        let Some(at) = self.open(&object, parent)? else {
            return Ok(());
        };
        // Pages 317–318: a subform's bookend leader is its first content and its trailer its
        // last; the root's bracket the document.
        let bookend = (container.class == Class::Subform).then(|| container.paging.bookend.clone());
        // Page 268: an area always lays out positioned. Pages 268 and 280 make an exclusion group
        // transparent to layout strategy, taking its parent's; the grammar still lists a `layout`
        // for it (page 714), and one it states is its own (ADR 7605).
        let inherits = container.class == Class::ExclGroup && !container.box_model.layout_stated;
        let flow = match container.class {
            Class::Area => Ok(None),
            Class::ExclGroup if inherits => Ok(self.flowing.get(&parent).map(|(flow, _)| *flow)),
            _ => Flow::of(&container.box_model.strategy),
        };
        match flow {
            Ok(flow) => {
                if let Some(flow) = flow {
                    self.flow_opened(at, form, parent, (flow, !inherits));
                }
                // not a repair: page 625 gives a bookend to a subform and to a subform set, which
                //   `lay_set` lays down; any other container has none.
                let bookend = bookend.unwrap_or_default();
                self.lay_bookend(form, bookend.leader.as_deref(), at)?;
                self.lay_members(form, at)?;
                self.lay_bookend(form, bookend.trailer.as_deref(), at)?;
            }
            Err(what) => self.decline(form, what),
        }
        self.close(&object, at);
        Ok(())
    }

    /// The node `at` of the Form DOM node `form`, in `parent`, opened as a flow by `flow`, which
    /// the container states itself where `stated` and inherited from its parent otherwise (page
    /// 280): a table aligned where its plan is held, and a container that states itself a row
    /// outside a table declined (page 327).
    fn flow_opened(&mut self, at: usize, form: usize, parent: usize, (flow, stated): (Flow, bool)) {
        self.flowing.insert(at, (flow, Vec::new()));
        self.flows.insert(at, flow);
        if flow == Flow::Table {
            self.aligning.table_opened(at, form, &self.plans);
        }
        if stated && flow.row() && !self.flows_as(parent, Flow::Table) {
            self.row_outside_a_table(form, at);
        }
    }

    /// The text of the node `at`: its caption's, set in `caption_region` where it is drawn, then
    /// its own `block` set in `usable`, each run's paragraph kept for page 291's orphans and
    /// widows.
    fn set_all(
        &mut self,
        at: usize,
        (caption, caption_region): (Option<Captioned<'_>>, Rect),
        (object, block, usable): (&Object<'_>, Option<Measured>, Rect),
        (widget_region, para): (Rect, &Para),
    ) -> Vec<TextRun> {
        let mut text = Vec::new();
        let mut tags = Vec::new();
        let mut paragraph = 0;
        let below = below_caption(caption.as_ref(), usable);
        let comb = object.widget.as_ref().and_then(|widget| widget.comb);
        let mut content_kept = Vec::new();
        let content = block.map(|block| match (block, comb) {
            (Measured::Plain(block), Some(cells)) => {
                self.set_in_comb(block, (below, widget_region, cells), object.font, para)
            }
            (Measured::Plain(block), None) => self.set(block, below, object.font, para),
            (Measured::Rich(mut block), comb) => {
                content_kept = std::mem::take(&mut block.kept);
                if comb.is_some() {
                    self.layout.declined.push(Remark {
                        object: object.name.clone(),
                        what: COMB_UNSET,
                    });
                }
                block.set(below, para)
            }
        });
        if let Some(caption) = caption
            && let Some(block) = caption.block
            && caption.drawn
        {
            let inline = caption.placement == Placement::Inline;
            let region = inset(if inline { usable } else { caption_region }, caption.margin);
            let mut kept = Vec::new();
            let (mut set, last) = match block {
                Measured::Plain(block) => {
                    let set = self.set(block, region, caption.font, caption.para);
                    let last = LastLine::of_plain(&set);
                    (set, last)
                }
                Measured::Rich(mut block) => {
                    kept = std::mem::take(&mut block.kept);
                    block.set_lines(region, caption.para)
                }
            };
            // Page 643: an inline caption ends where the content's first line begins, and its
            // last line lies on that line's baseline, its earlier lines above it as set.
            if inline && let Some((first, _)) = content.as_ref().and_then(|set| set.first()) {
                let start = first.x - caption.last + caption.margin.left;
                let from = set.len().saturating_sub(last.runs);
                let left = set
                    .iter()
                    .skip(from)
                    .map(|(run, _)| run.x)
                    .fold(f64::INFINITY, f64::min);
                let drop = first.baseline - last.baseline;
                for (index, (run, _)) in set.iter_mut().enumerate() {
                    if index >= from {
                        run.x += start - left;
                    }
                    run.baseline += drop;
                }
            }
            paragraph = tag(&mut tags, &set, (&kept, caption.para), paragraph);
            text.extend(set.into_iter().map(|(run, _)| run));
        }
        if let Some(set) = content {
            tag(&mut tags, &set, (&content_kept, para), paragraph);
            text.extend(set.into_iter().map(|(run, _)| run));
        }
        if !tags.is_empty() {
            self.paragraphs.insert(at, tags);
        }
        text
    }

    /// The natural size of `object`'s own content (Appendix B, pages 1511–1517): its text's
    /// `block`, its box, or its barcode's symbol and legend.
    fn content_size(&self, object: &Object<'_>, block: Option<&Measured>) -> (f64, f64) {
        match (&object.content, block) {
            (Content::Box(w, h), _) => (*w, *h),
            (Content::Barcode(plan), _) => plan.natural(self.metrics.line(object.font)),
            (_, Some(block)) => block.size(),
            _ => (0.0, 0.0),
        }
    }

    /// `object`'s barcode placed in `inside`, the region its widget's margin leaves, its legend
    /// added to `text`; `None` where its content is not a barcode.
    fn barcode(
        &self,
        object: &Object<'_>,
        inside: Rect,
        text: &mut Vec<TextRun>,
    ) -> Option<PlacedBarcode> {
        let Content::Barcode(plan) = &object.content else {
            return None;
        };
        let line = self.metrics.line(object.font);
        let advance = |legend: &str| self.metrics.advance(object.font, legend);
        let (placed, legend) = plan.place(inside, object.font, line, advance);
        text.extend(legend);
        Some(placed)
    }

    /// A field's widget and the image it shows; neither for any other container.
    fn field_frame(
        &mut self,
        container: &Container,
        value: Option<&str>,
        font: &Font,
        items: Option<&BoundItems>,
    ) -> (Option<WidgetPlan>, Option<ImageContent>) {
        if container.class != Class::Field {
            return (None, None);
        }
        (
            self.widget_plan(container, (value, items), font),
            shown_image(container, value),
        )
    }

    /// A field's widget (pages 53–54 and 650–651): its own border, its margin with page 54's
    /// default resolved, and for a `checkButton` its size, shape and mark and whether `value` is
    /// its on value. `None` where its `ui` holds no widget, or a `button`, which page 54 gives no
    /// margins or borders of its own.
    fn widget_plan(
        &mut self,
        container: &Container,
        (value, items): (Option<&str>, Option<&BoundItems>),
        font: &Font,
    ) -> Option<WidgetPlan> {
        let ui = container.ui.as_ref().map(|(ui, _)| ui.as_str());
        if ui == Some("button") {
            return None;
        }
        let widget = container.widget.clone()?;
        let comb = comb_cells(&widget, ui);
        let (border, margin) = self.framing(widget, ui, font);
        let check = match (ui, container.check_button) {
            (Some("checkButton"), Some(button)) => {
                // Page 759: the first `items` value is the on value, the state asserted.
                let on = container
                    .items
                    .first()
                    .and_then(|(_, values)| values.first());
                if on.is_none() && value.is_some_and(|value| !value.is_empty()) {
                    self.layout.declined.push(Remark {
                        object: label(container),
                        what: "is a check box with no items, so page 759 states no on value to \
                               read its state by; it is drawn unasserted",
                    });
                }
                let asserted = on.is_some_and(|on| value == Some(on.as_str()));
                Some((button.size, button.shape, button.mark, asserted))
            }
            _ => None,
        };
        // Page 483: an open list shows its current selection by highlighting each item it
        // holds; rich text is not set as a list's rows (`field_content`).
        let selected = if container.rich {
            if open_list(container, items).is_some() {
                self.layout.declined.push(Remark {
                    object: label(container),
                    what: "is a choice list displayed open whenever the field is visible (page \
                           653) whose value is rich text, which is drawn closed, its value alone",
                });
            }
            Vec::new()
        } else {
            open_list(container, items).map_or_default(|list| list.selected(value))
        };
        Some(WidgetPlan {
            border,
            margin,
            check,
            selected,
            comb,
        })
    }

    /// A widget's border, where it shows one, and its margin with page 54's default resolved for
    /// the widget `ui` names.
    fn framing(&self, widget: Widget, ui: Option<&str>, font: &Font) -> (Option<Border>, Margin) {
        let border = widget.border.filter(|border| border.visible);
        // Page 54: a text widget whose `margin` states no inset, inside a border, takes twice the
        // border's thickness on each side, and the font's descent besides on top; every other
        // widget, and a text widget without a border, takes zero.
        let text_widget = matches!(
            ui,
            Some(
                "textEdit"
                    | "numericEdit"
                    | "dateTimeEdit"
                    | "choiceList"
                    | "passwordEdit"
                    | "signature"
            )
        );
        let margin = match &border {
            Some(border)
                if widget.margin_unstated && text_widget && !border.outline.edges.is_empty() =>
            {
                let twice = |side: usize| {
                    border
                        .outline
                        .edge(side)
                        .filter(|edge| edge.pen.visible)
                        .map_or(0.0, |edge| 2.0 * edge.pen.thickness)
                };
                Margin {
                    top: twice(0) + self.metrics.line(font).descent,
                    right: twice(1),
                    bottom: twice(2),
                    left: twice(3),
                }
            }
            _ => widget.margin,
        };
        (border, margin)
    }

    /// A `draw`'s `ui` (page 877), which only controls how its fixed content is presented, as
    /// a field's does when the field takes no input: a text widget frames it, a `barcode` draws it
    /// as a symbol and an `imageEdit` shows its image, each in the widget's own border and margin
    /// (page 54); a `defaultUi` presents it through the widget [`default_widget`] chooses. A
    /// widget this layout does not draw for a draw is declined by name and its content set as
    /// text.
    fn draw_ui(
        &mut self,
        draw: &Draw,
        name: &str,
        font: &Font,
        content: Content,
    ) -> (Content, Option<WidgetPlan>) {
        let ui = match draw.ui.as_deref() {
            None => return (content, None),
            Some("defaultUi") => match default_widget(&draw.content, &content) {
                Ok(Some(widget)) => widget,
                Ok(None) => return (content, None),
                Err(what) => {
                    self.layout.declined.push(Remark {
                        object: name.to_owned(),
                        what,
                    });
                    return (content, None);
                }
            },
            Some(ui) => ui,
        };
        let content = match (ui, content) {
            ("textEdit" | "numericEdit" | "dateTimeEdit" | "barcode", Content::Nothing) => {
                Content::Nothing
            }
            ("textEdit" | "numericEdit" | "dateTimeEdit", content) => content,
            ("barcode", Content::Text(value)) => match &draw.barcode {
                Some(barcode) => Content::Barcode(Box::new(barcode::Plan::new(barcode, &value))),
                None => Content::Text(value),
            },
            // Page 491: an image edit widget that is not selected presents the image that is its
            // container's value, which a draw's `image` is; an empty value is a null image.
            ("imageEdit", Content::Nothing)
                if matches!(draw.content, Fixed::Image | Fixed::Empty) =>
            {
                Content::Nothing
            }
            ("imageEdit", content) => {
                self.layout.declined.push(Remark {
                    object: name.to_owned(),
                    what: "is a draw whose image edit widget presents a value that is not an \
                           image, where page 491 says only that the widget presents the image \
                           specified as its value; the value is presented without the widget",
                });
                return (content, None);
            }
            (_, content) => {
                self.layout.declined.push(Remark {
                    object: name.to_owned(),
                    what: "is a draw whose ui is neither a text widget, a barcode nor an image \
                           edit widget (page 877), whose widget this layout does not draw for a \
                           draw; its value is set as text",
                });
                return (content, None);
            }
        };
        let plan = draw.widget.clone().map(|widget| {
            let comb = comb_cells(&widget, Some(ui));
            let (border, margin) = self.framing(widget, Some(ui), font);
            WidgetPlan {
                border,
                margin,
                check: None,
                selected: Vec::new(),
                comb,
            }
        });
        (content, plan)
    }

    /// What a field's content is by its `ui` (Appendix B, pages 1512–1517): the button's size
    /// for a check box or radio button, nothing for a button, and otherwise its value displayed
    /// as text — the display item of a choice list, through the output picture where it states
    /// one (page 164, Rule 3). A content this layout does not measure is declined by name.
    fn field_content(
        &mut self,
        at: usize,
        container: &Container,
        (value, font): (Option<&str>, &Font),
        items: Option<&BoundItems>,
    ) -> Content {
        let ui = container.ui.as_ref().map(|(ui, _)| ui.as_str());
        if items.is_some() && ui == Some("checkButton") {
            self.layout.declined.push(Remark {
                object: label(container),
                what: CHECK_BOX_BOUND_ITEMS,
            });
        }
        let declined = |what: &'static str| (label(container), what);
        let decline = match ui {
            Some("checkButton") => {
                // not a repair: `checkButton` without a `checkButton` property cannot be, since
                //   the ui names the element it read it from; page 650's default size stands.
                //   Its margins are the widget's, which `close` adds to every widget's content.
                let size = container.check_button.map_or(10.0, |button| button.size);
                return Content::Box(size, size);
            }
            // A button has no content of its own (page 1512). Page 54: an image states its `w`
            // and `h`, and where it states neither the processor may default them to 0, which
            // this layout does — the image keeps no size of its own here, and `aspect` maps it to
            // whatever region the field has.
            Some("button" | "imageEdit") => return Content::Nothing,
            Some("barcode") => {
                // Page 182: a field with no value shows nothing; a symbol of no data is not drawn.
                return match (&container.barcode, value.filter(|value| !value.is_empty())) {
                    (Some(barcode), Some(value)) => {
                        Content::Barcode(Box::new(barcode::Plan::new(barcode, value)))
                    }
                    _ => Content::Nothing,
                };
            }
            // Page 1517 leaves a signature's content to the implementation, and page 567 says
            // the field never holds user data: this layout gives it none, so it is its caption
            // and its widget's margins, and the widget draws its frame (page 54; ADR 7781). Its
            // name is kept, because the state it displays is the document's (pages 496, 567).
            Some("signature") => {
                let name = label(container);
                self.hold(name.len());
                self.layout.signatures.push(name);
                return Content::Nothing;
            }
            // Page 805: a password is shown as its `passwordChar`, once for each character of its
            // value, which is never shown itself.
            Some("passwordEdit") => {
                // not a repair: the template read a `passwordEdit`, whose character it stated or
                //   page 805 defaults.
                let echo = container.password_char.unwrap_or('*');
                return value
                    .filter(|value| !value.is_empty())
                    .map_or(Content::Nothing, |value| {
                        Content::Text(value.chars().map(|_| echo).collect())
                    });
            }
            None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList")
                if container.rich =>
            {
                match (
                    value.filter(|value| !value.is_empty()),
                    &container.rich_default,
                ) {
                    // Page 182: the template's default where the data does not fill the field.
                    (None, RichDefault::Markup(written)) => {
                        return match self.rich(&label(container), written, font) {
                            Ok(content) => content,
                            Err(what) => {
                                self.layout.declined.push(Remark {
                                    object: label(container),
                                    what,
                                });
                                Content::Nothing
                            }
                        };
                    }
                    // Page 708: an `exData` with no content may stand for a null value.
                    (None, RichDefault::Null) => return Content::Nothing,
                    (None, RichDefault::Unread) => declined(
                        "holds an exData value whose content type is neither text/plain nor \
                         text/html, or one of text/html that is not markup (page 708 leaves other \
                         text types implementation-defined); this layout does not read it",
                    ),
                    // Pages 218–219: the data's rich text is read from the XML Data DOM, which
                    // the merge does not keep; its plain characters are not drawn in its place.
                    (Some(_), _) => declined(
                        "holds rich text whose value comes from its data (pages 218–219), whose \
                         markup this layout does not read yet",
                    ),
                }
            }
            Some("choiceList") if let Some(list) = open_list(container, items) => {
                return list.content();
            }
            None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList") => {
                return match value.filter(|value| !value.is_empty()) {
                    Some(value) => Content::Text(self.displayed(at, container, items, ui, value)),
                    None => self
                        .null_displayed(at, container)
                        .map_or(Content::Nothing, Content::Text),
                };
            }
            Some(_) => declined("holds a ui element this layout does not lay out"),
        };
        self.layout.declined.push(Remark {
            object: decline.0,
            what: decline.1,
        });
        Content::Nothing
    }

    /// A field's `value` as it is displayed: a choice list's display item for the saved one
    /// (page 758), from the items step 5's `bindItems` made where it made some (page 212), then
    /// the output picture's formatting where the field states one (page 164, Rule 3), and its
    /// value type's default where it states none (page 165, Rule 4) or its picture cannot write
    /// the value (page 157).
    fn displayed(
        &mut self,
        at: usize,
        container: &Container,
        items: Option<&BoundItems>,
        ui: Option<&str>,
        value: &str,
    ) -> String {
        let shown = (ui == Some("choiceList"))
            .then(|| match items {
                Some(items) => bound_item(items, value),
                None => display_item(container, value),
            })
            .flatten()
            // not a repair: page 758 maps only a value the saved items hold; any
            //   other is shown as it is.
            .unwrap_or(value);
        let Some(picture) = container.pictures.format.as_deref() else {
            return self.displayed_by_default(at, container, ui, shown);
        };
        // not a repair: a field with no `ui` leaves the hint to its value type alone (page 1157).
        let hint = crate::datasets::value_hint(container, ui.unwrap_or_default());
        let locale = self.locales.prevailing(self.template.locale(at));
        match crate::picture::format(picture, hint, &locale, self.locales, shown) {
            Ok(Some(formatted)) => formatted,
            Ok(None) => self.displayed_by_default(at, container, ui, shown),
            Err(_) => {
                self.layout.declined.push(Remark {
                    object: label(container),
                    what: PICTURE_UNREAD,
                });
                shown.to_owned()
            }
        }
    }

    /// `value` as page 165's Rule 4 displays it where no picture of the field's formats it, by
    /// the content element of its `value`: a date or a time by the locale's default picture, a
    /// date-time by both joined by a `T`, a decimal or a float with the locale's radix and no
    /// separators. Page 493 would expand the locale's numeric pattern, separators and all; the
    /// two pages part, and Rule 4 is the rule for every container (ADR 9547). A value of another
    /// type, and one that is not of its type, is shown as it is.
    fn displayed_by_default(
        &mut self,
        at: usize,
        container: &Container,
        ui: Option<&str>,
        value: &str,
    ) -> String {
        if ui == Some("choiceList") {
            // Page 758: what is shown is the item's own text, not a value of the type.
            return value.to_owned();
        }
        let locale = self.locales.prevailing(self.template.locale(at));
        let picture = match container.value_type.as_deref() {
            Some("date") => "date.default{}",
            Some("time") => "time.default{}",
            Some("dateTime") => "date.default{}'T'time.default{}",
            Some("decimal" | "float") => {
                if crate::canonical::decimal(value).is_none() || !value.contains('.') {
                    return value.to_owned();
                }
                return match self.locales.symbol(&locale, false, "decimal") {
                    Ok(radix) => value.replacen('.', radix, 1),
                    // Page 158: a locale inherits what it leaves out "from corresponding but
                    // progressively more generic" ones, the last of them "essentially US
                    // English", whose radix is the canonical one.
                    Err(_) if english(&locale) => value.to_owned(),
                    Err(_) => {
                        self.default_unread(container);
                        value.to_owned()
                    }
                };
            }
            _ => return value.to_owned(),
        };
        // A value that is not of its type has no picture to be asked for.
        if crate::picture::is_of_type(container.value_type.as_deref(), value) {
            match crate::picture::format(picture, None, &locale, self.locales, value) {
                Ok(Some(formatted)) => return formatted,
                // not a repair: page 493, "[i]f all of the above fail it displays the data exactly
                //   as it is in the Data DOM".
                Ok(None) => {}
                Err(_) => self.default_unread(container),
            }
        }
        value.to_owned()
    }

    /// Declines a value whose default picture the form's locales do not state.
    fn default_unread(&mut self, container: &Container) {
        self.layout.declined.push(Remark {
            object: label(container),
            what: "holds a date, a time or a number no picture of its own formats, which page 165 \
                   displays by its locale's default, and the form's localeSet does not state that \
                   default (page 158); its value is shown in canonical form",
        });
    }

    /// What a field with no value shows: the output of its format picture's null clause (page
    /// 1184, `null{'n/a'}`), and nothing where the picture holds none.
    fn null_displayed(&mut self, at: usize, container: &Container) -> Option<String> {
        let picture = container.pictures.format.as_deref()?;
        let locale = self.locales.prevailing(self.template.locale(at));
        if let Ok(shown) = crate::picture::format_null(picture, &locale, self.locales) {
            shown.filter(|shown| !shown.is_empty())
        } else {
            self.layout.declined.push(Remark {
                object: label(container),
                what: PICTURE_UNREAD,
            });
            None
        }
    }

    /// Lays out the `draw` at `index` inside the layout node `parent`.
    fn lay_draw(
        &mut self,
        index: usize,
        draw: &Draw,
        form: usize,
        parent: usize,
    ) -> Result<(), LayoutError> {
        // not a repair: a remark's label for a nameless draw is its class; no value is read.
        let name = draw.name.clone().unwrap_or_else(|| "draw".to_owned());
        // Step 5's copies (page 211): a draw's `value` is its proper target, which replaces a
        // content of text; its font's typeface and size; every other is named as not applied.
        let properties = self.dom.draw_properties(form, index);
        let (font, mut unapplied) = copied_font(&draw.font, properties);
        let copied = copied_value(properties);
        let text_content = matches!(
            draw.content,
            Fixed::Text(_) | Fixed::Typed(..) | Fixed::Empty
        );
        if !text_content {
            unapplied.extend(properties.iter().filter(|p| is_value(&p.target)));
        }
        self.unapplied(&name, &unapplied);
        let (content, grows, declined) = match &draw.content {
            Fixed::Text(_) | Fixed::Typed(..) | Fixed::Empty if copied.is_some() => (
                // not a repair: the guard holds a copied value.
                Content::Text(copied.unwrap_or_default().to_owned()),
                true,
                None,
            ),
            // Appendix B (page 1514): text, and a typed value displayed as text, grow.
            Fixed::Text(text) | Fixed::Typed(_, text) => (Content::Text(text.clone()), true, None),
            Fixed::Empty => (Content::Nothing, true, None),
            Fixed::Rich(written) => match self.rich(&name, written, &font) {
                Ok(content) => (content, true, None),
                Err(what) => (Content::Nothing, false, Some(what)),
            },
            // Page 276: a figure does not grow; its minimum stands for an absent size. Page 54: an
            // image's `w` and `h` are mandatory, and where one is absent the processor may
            // default it to 0, which this layout does — the minimum stands, and `aspect` maps the
            // image to the region that leaves (page 750).
            Fixed::Image | Fixed::Figure(_) => (Content::Nothing, false, None),
            Fixed::Unknown(_) => (
                Content::Nothing,
                false,
                Some("holds a value element the template grammar does not list"),
            ),
        };
        if let Some(what) = declined {
            self.layout.declined.push(Remark {
                object: name.clone(),
                what,
            });
        }
        let (content, widget) = self.draw_ui(draw, &name, &font, content);
        let object = Object {
            source: Source::Draw(index),
            name,
            box_model: &draw.box_model,
            figure: draw.figure.as_ref(),
            font: &font,
            presence: draw.presence,
            content,
            para: &draw.para,
            caption: draw.caption.as_ref(),
            grows,
            margined: true,
            wraps: true,
            widget,
            image: matches!(draw.content, Fixed::Image)
                .then(|| draw.image.clone())
                .flatten(),
            // Page 153: a draw that states no locale inherits its container's.
            locale: draw.locale.as_deref().or_else(|| {
                let template = self.template;
                self.node(form)
                    .and_then(|node| template.locale(node.template))
            }),
        };
        if let Some(at) = self.open(&object, parent)? {
            self.close(&object, at);
        }
        Ok(())
    }

    /// Names each of step 5's copies `object` received that this layout does not apply (XFA 3.3
    /// page 211), by the object's name and the copy's target.
    fn unapplied(&mut self, object: &str, unapplied: &[&Property]) {
        for property in unapplied {
            self.layout.declined.push(Remark {
                object: format!("{object}.{}", property.target),
                what: "receives this property from its data by setProperty (XFA 3.3 page 211), \
                       which this layout does not apply yet",
            });
        }
    }

    /// Adds `object`'s node under `parent`, its size and position not yet known; `None` where its
    /// presence keeps it out of layout (page 732).
    fn open(&mut self, object: &Object<'_>, parent: usize) -> Result<Option<usize>, LayoutError> {
        if matches!(object.presence, Presence::Hidden | Presence::Inactive) {
            // It makes no node, and its text was read all the same.
            if let Content::Text(text) = &object.content {
                self.hold(text.len());
                self.within_text()?;
            }
            return Ok(None);
        }
        // Page 330: a cell after one that spans every remaining column is not displayed.
        let cell = self.aligning.next_cell(parent, &self.plans);
        if cell == table::Next::Hidden {
            return Ok(None);
        }
        let at = self.push(Node {
            source: object.source,
            parent: Some(parent),
            extent: Rect::default(),
            content: Rect::default(),
            // Page 68: inner containers "inherit the outer container's restricted behavior
            // regardless of their presence values", so what an invisible container holds takes
            // its space and is not drawn either.
            visible: object.presence == Presence::Visible
                && self.nodes.get(parent).is_some_and(|outer| outer.visible),
            text: Vec::new(),
            border: object.box_model.border.clone(),
            figure: object.figure.cloned(),
            cut: Cut::default(),
            widget: None,
            image: None,
            caption_graphic: None,
            barcode: None,
            turn: None,
        })?;
        if let table::Next::Allotted(cell) = cell {
            self.aligning.cells.insert(at, cell);
        }
        if matches!(Flow::of(&object.box_model.strategy), Ok(Some(flow)) if flow.row()) {
            self.aligning.row_opened(at, parent, &self.plans);
        }
        Ok(Some(at))
    }

    /// Sizes and places the node `at` of `object` once its members are laid out: its content's
    /// natural size, its fixed or growable extent, its anchor, its margins and its text, every
    /// rectangle relative to its parent's nominal content region until `finish_page`.
    fn close(&mut self, object: &Object<'_>, at: usize) {
        // Page 329: a cell aligned in its table is allotted its columns' width and its row's
        // height, which it takes as a fixed `w` and `h` (pages 275 and 329).
        let allotted;
        let box_model = match self.aligning.cells.get(&at) {
            Some(cell) => {
                allotted = cell.allotted(object.box_model);
                &allotted
            }
            None => object.box_model,
        };
        self.aligning.closed(at);
        let margin = if object.margined {
            box_model.margin
        } else {
            Margin::default()
        };
        // Pages 56 and 278: text wraps at the width the object may not pass — its fixed `w`, or
        // the `maxW` growth stops at (page 277, never below its minimum) — less its margins and a
        // caption beside it; a width that grows without limit holds each record on one line.
        let widest = box_model
            .w
            .or_else(|| box_model.max_w.map(|max| max.max(box_model.min_w)))
            .map(|w| w - margin.left - margin.right);
        let caption = self.caption(object, widest);
        // Page 54: a widget's own margins lie inside the region it fills, around its content.
        let inner = object
            .widget
            .as_ref()
            .map_or_default(|widget| widget.margin);
        let limit = widest
            .filter(|_| object.wraps)
            .map(|w| beside(w - inner.left - inner.right, caption.as_ref()));
        let para = &first_line(object.para, caption.as_ref());
        let block = match &object.content {
            Content::Text(text) => self.measure(object, text, object.font, para, limit),
            Content::Rich(read) => Some(self.measure_rich(object, read, object.font, para, limit)),
            Content::Box(..) | Content::Barcode(_) | Content::Nothing => None,
        };
        // Pages 53–54: a widget's natural size is its content's and its own margins.
        let (content_w, content_h) = margined(self.content_size(object, block.as_ref()), inner);
        // Page 279: a flowing container's members lie in its usable region, its content region
        // less a caption beside it.
        let beside = caption
            .as_ref()
            .filter(|caption| caption.across)
            .map_or(0.0, |caption| caption.size);
        let (flowed, (members_w, members_h)) = self.members_fill(at, widest.map(|w| w - beside));
        let (content_w, content_h) = (content_w.max(members_w), content_h.max(members_h));
        // Appendix B (pages 1513–1517): the natural size is the content, the caption and the
        // margins; page 643 puts a caption beside the content or above or below it.
        let (natural_w, natural_h) = captioned((content_w, content_h), caption.as_ref());
        let natural_w = natural_w + margin.left + margin.right;
        let natural_h = natural_h + margin.top + margin.bottom;
        let w = self.axis(
            object,
            box_model.w,
            (box_model.min_w, box_model.max_w),
            natural_w,
        );
        let h = self.axis(
            object,
            box_model.h,
            (box_model.min_h, box_model.max_h),
            natural_h,
        );
        // Pages 267 and 277: the offset places the anchor, so the extent lies back from it by
        // the anchor's share of each size, and growth goes away from it.
        let (across, down) = box_model.anchor.fractions();
        let extent = Rect {
            x: box_model.x - across * w,
            y: box_model.y - down * h,
            w,
            h,
        };
        let content = Rect {
            x: extent.x + margin.left,
            y: extent.y + margin.top,
            w: (w - margin.left - margin.right).max(0.0),
            h: (h - margin.top - margin.bottom).max(0.0),
        };
        // Page 643: the caption's region is cut from the margined extent, and page 279's usable
        // region is what is left.
        let (usable, caption_region) = match &caption {
            Some(caption) => caption.split(content),
            None => (content, content),
        };
        let inside = inset(usable, inner);
        let rows = selected_rows(object, block.as_ref(), caption.as_ref(), (inside, para));
        let (widget, image) = framed(object, (usable, inside), para, rows);
        let caption_graphic = caption
            .as_ref()
            .and_then(|caption| caption.placed_graphic(caption_region));
        let own = (object, block, inside);
        let mut text = self.set_all(at, (caption, caption_region), own, (usable, para));
        let barcode = self.barcode(object, inside, &mut text);
        self.hold_drawn(&text, barcode.as_ref());
        let (turn, filled) = self.turn(object, box_model, extent);
        // Members were placed relative to this node's content region; they move with it in
        // `finish_page`, which adds each parent's content origin to its children.
        let parent = self.nodes.get_mut(at).and_then(|node| {
            node.extent = extent;
            node.content = content;
            node.text = text;
            node.widget = widget;
            node.image = image;
            node.caption_graphic = caption_graphic;
            node.barcode = barcode;
            node.turn = turn;
            node.parent
        });
        self.fill(parent, filled);
        if let Some((_, members)) = parent.and_then(|parent| self.flowing.get_mut(&parent)) {
            members.push(at);
        }
        if let Some(flowed) = flowed {
            // Page 290: an object too tall for what is left of its region may be placed there
            // "even though it does not fit, either clipping it or allowing it to extend past the
            // limits of the region", deferred, or split into the next region. A container whose
            // height is bounded has no next region of its own, so its members are placed past its
            // extent, and pagination cuts them where the container's own container splits (page
            // 290's "Splitting the container may split the contents"). Of clipping and extending,
            // page 54 forbids clipping a field's content when it is printed, so extending is the
            // one this layout takes everywhere (ADR 8173).
            self.place_flowed(flowed, usable, content);
        }
    }

    /// Widens the box the members of `parent` fill to take in `filled` (pages 264 and 277).
    fn fill(&mut self, parent: Option<usize>, filled: Rect) {
        if let Some((right, bottom)) = parent.and_then(|parent| self.reach.get_mut(parent)) {
            *right = right.max(filled.right());
            *bottom = bottom.max(filled.bottom());
        }
    }

    /// The turn page 732's `rotate` gives `object` about its anchor point, the offset
    /// `box_model` places (pages 55 and 267), and the box its `extent` fills in its parent turned
    /// (pages 55 and 264: a positioned parent's content is the box its members' nominal extents
    /// fill). A member of a flow turns about the same point: the flow then places the turned box
    /// (page 286), wherever that point left it. An angle that is not a multiple of 90, which page
    /// 732 does not allow, is declined by name and the object placed unturned.
    fn turn(
        &mut self,
        object: &Object<'_>,
        box_model: &BoxModel,
        extent: Rect,
    ) -> (Option<Turn>, Rect) {
        let Ok(turn) = Turn::of(box_model.rotate, (box_model.x, box_model.y)) else {
            self.declined(object, ROTATE_UNUSABLE);
            return (None, extent);
        };
        let filled = turn.map_or(extent, |turn| turn::footprint(extent, turn.matrix()));
        (turn, filled)
    }

    /// What the members of the node `at` fill (pages 264, 277 and 280): a flowing container's
    /// members placed one after another in a usable region `room` wide where its width is
    /// bounded, their own offsets and anchors ignored, or a positioned container's members'
    /// nominal extents from its content region's top-left corner.
    fn members_fill(&mut self, at: usize, room: Option<f64>) -> (Option<Flowed>, (f64, f64)) {
        match self.flowing.remove(&at) {
            Some((flow, members)) => {
                let flowed = if flow.row() {
                    self.row(at, flow, &members)
                } else {
                    self.flow(flow, &members, room)
                };
                let fill = (flowed.width, flowed.height);
                (Some(flowed), fill)
            }
            // not a repair: `push` gave the node `at` its reach as it opened it, so the default
            //   is never taken.
            None => (None, self.reach.get(at).copied().unwrap_or_default()),
        }
    }

    /// `members`, the members of a container that flows by `flow`, placed one after another
    /// (pages 280–282) in a usable region `room` wide where its width is bounded: by `tb` each
    /// below the last; by `lr-tb` and `rl-tb` each beside the last, or on a new line where it
    /// will not fit the line's remaining width, a line as tall as its tallest member. A member
    /// wider than a line has a line of its own and extends past it (page 280's Example 8.7: no
    /// split is made across); where the width grows without a bound every member shares one line.
    ///
    /// On a tiled line each member lies in the zone its `hAlign` names ([`Zone`]), and a member
    /// whose zone comes before the zone of the member before it on the line starts a new line
    /// ([`Self::aligned`] says where each lies; ADR 8855).
    fn flow(&self, flow: Flow, members: &[usize], room: Option<f64>) -> Flowed {
        let mut placed = Vec::with_capacity(members.len());
        let (mut x, mut y, mut line, mut width) = (0.0, 0.0, 0.0_f64, 0.0_f64);
        let mut open: Tiled = Vec::new();
        // Whether the member before broke after itself, in a layout that takes breaks.
        let mut broke = false;
        for &member in members {
            let Some(extent) = self.nodes.get(member).map(Node::footprint) else {
                continue;
            };
            if flow.downward() {
                placed.push((member, 0.0, y));
                y += extent.h;
                width = width.max(extent.w);
                continue;
            }
            let zone = Zone::of(flow, self.h_align(member));
            let behind = open.last().is_some_and(|&(.., last)| zone < last);
            let overfull = room.is_some_and(|room| x + extent.w > room + FIT_TOLERANCE);
            let (before, after) = self.breaks_of(member);
            let breaks = std::mem::replace(&mut broke, after) || before;
            if !open.is_empty() && (behind || overfull || breaks) {
                width = width.max(Self::aligned(&mut placed, &open, room, y));
                open.clear();
                y += line;
                (x, line) = (0.0, 0.0);
            }
            open.push((member, extent.w, extent.h, zone));
            x += extent.w;
            line = line.max(extent.h);
        }
        if !open.is_empty() {
            width = width.max(Self::aligned(&mut placed, &open, room, y));
        }
        Flowed {
            flow,
            placed,
            width,
            height: y + line,
        }
    }

    /// Places one tiled line's members at `down`, each its distance along the flow from the
    /// flow's own edge, and answers how far along the line reaches. Pages 283–284 show this only
    /// in figures, and the rule is this layout's reading of both (ADR 8855): the start zone's
    /// members are packed from the flow's own edge, the end zone's against the opposite edge of a
    /// line `room` wide, in flow order, and the centre zone's as one run centred on the line,
    /// moved off either packed run where it would overlap. A line whose width has no bound is as
    /// wide as its members, so they lie one after another as they were taken.
    fn aligned(
        placed: &mut Vec<(usize, f64, f64)>,
        line: &Tiled,
        room: Option<f64>,
        down: f64,
    ) -> f64 {
        let sum = |zone: Zone| -> f64 {
            line.iter()
                .filter(|&&(.., z)| z == zone)
                .map(|&(_, w, ..)| w)
                .sum()
        };
        let (start, centre, end) = (sum(Zone::Start), sum(Zone::Centre), sum(Zone::End));
        // not a repair: a line whose width has no bound is as wide as its members (page 280).
        let total = room.unwrap_or(start + centre + end);
        let centred = ((total - centre) / 2.0)
            .min(total - end - centre)
            .max(start);
        let mut along = [0.0, centred, (total - end).max(centred + centre)];
        let mut reach = 0.0_f64;
        for &(member, w, _, zone) in line {
            let at = match zone {
                Zone::Start => 0,
                Zone::Centre => 1,
                Zone::End => 2,
            };
            let Some(x) = along.get_mut(at) else {
                continue;
            };
            placed.push((member, *x, down));
            *x += w;
            reach = reach.max(*x);
        }
        reach
    }

    /// The `hAlign` the member `member` states, from its template container's or draw's box.
    fn h_align(&self, member: usize) -> Option<HAlign> {
        let template = self.template;
        let model = match self.nodes.get(member)?.source {
            Source::Container { template: at, .. } | Source::Laid(at) => {
                template.get(at).map(|c| &c.box_model)
            }
            Source::Draw(at) => template.draw(at).map(|draw| &draw.box_model),
            Source::PageArea(_) | Source::ContentArea(_) => None,
        };
        model.and_then(|model| model.h_align)
    }

    /// Whether the member `member` breaks before itself and after itself, in a layout that
    /// takes breaks: a subform's `breakBefore` or `breakAfter` that forces a transition (page
    /// 269), as pagination's events read them.
    fn breaks_of(&self, member: usize) -> (bool, bool) {
        if !self.breaking {
            return (false, false);
        }
        let paging = match self.nodes.get(member).map(|node| node.source) {
            Some(Source::Container { template: at, .. }) => self
                .template
                .get(at)
                .filter(|container| container.class == Class::Subform)
                .map(|container| &container.paging),
            _ => None,
        };
        paging.map_or((false, false), |paging| {
            (paging.before.is_some(), paging.after.is_some())
        })
    }

    /// Moves each member `flowed` placed to its place in `usable`, the flowing container's usable
    /// region, by the member's `hAlign` (pages 282–284 and 845): in `tb`, `left`, `center` or
    /// `right` across the region, `left` where it states none; in `lr-tb` lines run from the
    /// left and in `rl-tb` they are mirrored to run from the right, the default page 282 names
    /// for each, each member where [`Self::flow`] aligned it on its line. Every rectangle is
    /// relative to the container's content region `content`.
    fn place_flowed(&mut self, flowed: Flowed, usable: Rect, content: Rect) {
        let (left, top) = (usable.x - content.x, usable.y - content.y);
        for (member, along, down) in flowed.placed {
            // Page 286: a member is placed by the box it covers turned, its "adjusted axes".
            let Some((extent, source)) = self.nodes.get(member).map(|n| (n.footprint(), n.source))
            else {
                continue;
            };
            let h_align = self.h_align(member);
            let text_only = h_align.is_some_and(|h_align| {
                !matches!(h_align, HAlign::Left | HAlign::Center | HAlign::Right)
            });
            let x = match (flowed.flow, h_align) {
                // Page 329: a cell lies in its columns, whatever it aligns itself by.
                (Flow::Row, _) => along,
                (Flow::RightToLeftRow, _) => usable.w - along - extent.w,
                (Flow::TopToBottom | Flow::Table, None | Some(HAlign::Left)) => 0.0,
                (Flow::TopToBottom | Flow::Table, Some(HAlign::Center)) => {
                    (usable.w - extent.w) / 2.0
                }
                (Flow::TopToBottom | Flow::Table, Some(HAlign::Right)) => usable.w - extent.w,
                (Flow::TopToBottom | Flow::Table, Some(_)) => {
                    self.remark_on(source, FLOWED_TEXT_ALIGN);
                    0.0
                }
                (Flow::LeftToRight, _) => {
                    if text_only {
                        self.remark_on(source, FLOWED_TEXT_ALIGN);
                    }
                    along
                }
                (Flow::RightToLeft, _) => {
                    if text_only {
                        self.remark_on(source, FLOWED_TEXT_ALIGN);
                    }
                    usable.w - along - extent.w
                }
            };
            self.shift(member, left + x - extent.x, top + down - extent.y);
        }
    }

    /// Moves the node `at`, its rectangles and its text, by `dx` and `dy`; its members lie in its
    /// content region and move with it.
    fn shift(&mut self, at: usize, dx: f64, dy: f64) {
        if let Some(node) = self.nodes.get_mut(at) {
            node.moved_by(dx, dy);
        }
    }

    /// Declines `what` of the node copied from `source`, by its name.
    fn remark_on(&mut self, source: Source, what: &'static str) {
        let object = named(self.template, source);
        self.layout.declined.push(Remark { object, what });
    }

    /// What of `font` and `para` the plain text measure does not set, declined by `object`'s
    /// name: the radix alignment, and the font's pair kerning where the host does not kern `text`
    /// by the face's pairs ([`TextMetrics::unkerned`], ADR 8445).
    fn decline_unset(&mut self, object: &Object<'_>, text: &str, font: &Font, para: &Para) {
        if para.h_align == HAlign::Radix {
            self.declined(
                object,
                "aligns its text on the radix (page 60), which this layout does not set yet",
            );
        }
        if font.pair_kerning
            && let Some(why) = self.metrics.unkerned(font, text)
        {
            self.declined(object, why);
        }
    }

    /// Plain `text` that is not simply left to right, measured as rich text of one span is
    /// ([`Self::measure`]).
    fn measure_reordered(
        &mut self,
        object: &Object<'_>,
        text: &str,
        font: &Font,
        para: &Para,
        limit: Option<f64>,
        right_to_left: bool,
    ) -> Measured {
        let localised = rich::Localised {
            radix: self.radix(object),
            right_to_left,
        };
        let mut unread_breaks = false;
        let block = rich::measure_plain(
            text,
            self.metrics,
            font,
            para,
            limit,
            localised,
            &mut unread_breaks,
        );
        self.measured_rich(object, block, unread_breaks)
    }

    /// `text` measured in `font` and set by `para` (pages 52, 56–61, 278 and 800): its records
    /// broken into lines no wider than `limit` less the paragraph's indents where it has one
    /// (page 56), each line as wide as the host measures it, as tall as the font or the
    /// `lineHeight`, whichever is greater (page 61), the paragraphs apart by the greater of
    /// `spaceAbove` and `spaceBelow` (page 61), and a paragraph's first line indented by
    /// `textIndent` (page 58). `None` for no text, so that no font is asked for (ADR 4294). What
    /// of the paragraph this layout does not set is declined by `object`'s name.
    fn measure(
        &mut self,
        object: &Object<'_>,
        text: &str,
        font: &Font,
        para: &Para,
        limit: Option<f64>,
    ) -> Option<Measured> {
        if text.is_empty() {
            return None;
        }
        if text.len() > MAX_OBJECT_TEXT {
            self.declined(object, TOO_LONG);
            return None;
        }
        self.decline_unset(object, text, font, para);
        // Pages 57 and 282: the direction is the locale's; text that is not simply left to right
        // is measured as rich text of one span is, by one UAX #9 resolution (ADR 8317).
        let right_to_left = direction::right_to_left(&self.locales.prevailing(object.locale));
        if direction::reordered(text, right_to_left) {
            return Some(self.measure_reordered(object, text, font, para, limit, right_to_left));
        }
        let room = limit.map(|limit| limit - para.margin_left - para.margin_right);
        let repeats = Cell::new(tabs::MOST_REPEATED);
        let stops = rich::para_stops(para, font, &repeats);
        let mut lines = Vec::new();
        let mut paragraphs = 0.0;
        let (mut unread_breaks, mut wrapped) = (false, false);
        for paragraph in text.split('\u{2029}') {
            paragraphs += 1.0;
            let start = lines.len();
            for record in paragraph
                .split('\n')
                .map(|record| record.trim_end_matches('\r'))
            {
                // Page 58: the first line of a paragraph starts `textIndent` in from the margin,
                // so it has that much less room.
                let first = lines.len() == start;
                if record.contains('\t') {
                    let laid =
                        self.tabbed_record(object, record, (font, para), &stops, room, first);
                    unread_breaks |= laid.len() > 1
                        && text::unread_break_class(&record.replace('\t', "")).is_some();
                    wrapped |= laid.len() > 1;
                    lines.extend(laid);
                    continue;
                }
                let broken = match room {
                    Some(room) => {
                        let first_room = if first { room - para.text_indent } else { room };
                        text::break_record(self.metrics, font, record, first_room, room)
                    }
                    None => vec![text::shown(record, false)],
                };
                unread_breaks |= broken.len() > 1 && text::unread_break_class(record).is_some();
                wrapped |= broken.len() > 1;
                for line in broken {
                    let advance = self.metrics.advance(font, &line);
                    let units = line.trim_end_matches(text::breaks_after);
                    let reach = if units.len() == line.len() {
                        advance
                    } else {
                        self.metrics.advance(font, units)
                    };
                    lines.push(Line {
                        text: line.into_owned(),
                        advance,
                        reach,
                        first: lines.len() == start,
                        last: false,
                        tabbed: None,
                    });
                }
            }
            if let Some(line) = lines.last_mut() {
                line.last = true;
            }
        }
        if unread_breaks {
            self.declined(object, UNREAD_BREAKS);
        }
        if repeats.get() == 0 {
            self.declined(object, rich::LEADERS_PAST_BOUND);
        }
        if para.hyphenate && wrapped {
            self.declined(object, AUTO_HYPHENATION);
        }
        let metrics = self.metrics.line(font);
        // Page 61: the greater of the font's line height and the stated `lineHeight`.
        let line_height = para
            .line_height
            .map_or(metrics.height(), |stated| stated.max(metrics.height()));
        // Page 61: plain text adds the greater of `spaceAbove` and `spaceBelow` between adjacent
        // lines of different paragraphs, and its note says which of the two supplied it makes no
        // difference — so neither is added above the first paragraph or below the last.
        let between = para.space_above.max(para.space_below);
        let widest = lines
            .iter()
            .map(|line| {
                let indent = if line.first { para.text_indent } else { 0.0 };
                line.advance + indent
            })
            .fold(0.0, f64::max);
        let count = lines.iter().fold(0.0, |n, _| n + 1.0);
        Some(Measured::Plain(Block {
            width: widest + para.margin_left + para.margin_right,
            height: count * line_height + (paragraphs - 1.0) * between,
            lines,
            metrics,
            line_height,
            between,
        }))
    }

    /// A plain-text `record` that holds a tab laid out at `para`'s stops (page 61), as rich text's
    /// tabs are (ADR 7869): each line's runs placed from where it starts, the first `textIndent`
    /// in where it is the `first` of its paragraph, in `room` where there is a limit (ADR 7926).
    fn tabbed_record(
        &self,
        object: &Object<'_>,
        record: &str,
        (font, para): (&Font, &Para),
        stops: &tabs::Stops<'_>,
        room: Option<f64>,
        first: bool,
    ) -> Vec<Line> {
        let indent = if first { para.text_indent } else { 0.0 };
        let laid = rich::plain_tabbed(
            record,
            font,
            self.metrics,
            stops,
            room,
            indent,
            self.radix(object),
        );
        laid.into_iter()
            .enumerate()
            .map(|(at, line)| Line {
                text: line.runs.iter().map(|run| run.text.as_str()).collect(),
                advance: line.advance,
                reach: line.reach,
                first: first && at == 0,
                last: false,
                tabbed: Some(line.runs),
            })
            .collect()
    }

    /// `block` set in `region` by `para` (pages 58–61): `vAlign` places the block in the
    /// region's height; each line lies between the paragraph's indents, a paragraph's first
    /// line `textIndent` further in, and `hAlign` places it there by its units — `left`,
    /// `right` and `center` (page 59), `justifyAll` spread to fill it (page 59) and `justify`
    /// the same but for a paragraph's last line, which sets left (page 60). A line's baseline
    /// lies its font's descent above the bottom of its line height, so that a `lineHeight`
    /// greater than the font's adds its space above the glyphs (ADR 7581).
    fn set(&self, block: Block, region: Rect, font: &Font, para: &Para) -> Vec<(TextRun, usize)> {
        let mut y = match para.v_align {
            VAlign::Top => region.y,
            VAlign::Middle => region.y + (region.h - block.height) / 2.0,
            VAlign::Bottom => region.bottom() - block.height,
        };
        let mut runs = Vec::with_capacity(block.lines.len());
        let mut paragraph = 0_usize;
        for (at, line) in block.lines.into_iter().enumerate() {
            if line.first && at > 0 {
                y += block.between;
                paragraph = paragraph.saturating_add(1);
            }
            let indent = if line.first { para.text_indent } else { 0.0 };
            let left = region.x + para.margin_left + indent;
            let right = region.right() - para.margin_right;
            let baseline = y + block.line_height - block.metrics.descent;
            y += block.line_height;
            // A line that holds a tab is set from its margin, its stops being distances from it
            // (ADR 7869).
            if let Some(tabbed) = line.tabbed {
                runs.extend(tabbed.into_iter().map(|placed| {
                    let run = TextRun {
                        text: placed.text,
                        font: font.clone(),
                        x: left + placed.x,
                        baseline,
                        advance: placed.advance,
                        decoration: placed.decoration,
                        rule: placed.rule,
                        page_leader: placed.page_leader,
                        right_to_left: false,
                        neighbours: Neighbours::default(),
                    };
                    (run, paragraph)
                }));
                continue;
            }
            let spread = match para.h_align {
                HAlign::JustifyAll => true,
                HAlign::Justify => !line.last,
                HAlign::Left | HAlign::Center | HAlign::Right | HAlign::Radix => false,
            };
            if spread && let Some(spread) = self.spread(&line.text, font, left, right, baseline) {
                runs.extend(spread.into_iter().map(|run| (run, paragraph)));
                continue;
            }
            let x = match para.h_align {
                HAlign::Right => right - line.reach,
                HAlign::Center => left + (right - left - line.reach) / 2.0,
                HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => left,
            };
            runs.push((
                TextRun {
                    text: line.text,
                    font: font.clone(),
                    x,
                    baseline,
                    advance: line.advance,
                    decoration: font.decoration,
                    rule: None,
                    page_leader: None,
                    right_to_left: false,
                    neighbours: Neighbours::default(),
                },
                paragraph,
            ));
        }
        runs
    }

    /// `block`, a comb's value, set one character to each of `cells` equal cells across
    /// `widget_region` (page 657), on the baseline its first line takes in `region` as [`Self::set`]
    /// places it: page 657 makes a comb single-line, so its value is one line of cells.
    ///
    /// Page 657: "Number of cells and number of characters are not the same thing. In languages
    /// using accents or other combining characters the combining characters count as characters
    /// but do not contribute to the cell count." A combining character is set in its base
    /// character's cell, as `LB9` keeps it with that character ([`text::combines`]).
    ///
    /// Page 657 says nothing of where fewer characters than cells lie, and nothing of the
    /// paragraph's alignment under a comb; this layout lets `hAlign` place the run of filled
    /// cells among the cells — `right` against the last, `center` in the middle (the odd spare cell
    /// to the right), any other at the first — and centres each
    /// character in its cell (ADR 8749). A value with more characters than cells takes further
    /// cells of the same width past the widget's right edge: "the data is preserved at the cost
    /// of a less than optimal appearance. For example if the form is being printed the excess
    /// data may overprint other text in the direction of text flow."
    fn set_in_comb(
        &self,
        block: Block,
        (region, widget_region, cells): (Rect, Rect, u32),
        font: &Font,
        para: &Para,
    ) -> Vec<(TextRun, usize)> {
        let value: String = block.lines.iter().map(|line| line.text.as_str()).collect();
        let Some(baseline) = self
            .set(block, region, font, para)
            .first()
            .map(|(run, _)| run.baseline)
        else {
            return Vec::new();
        };
        let mut characters: Vec<String> = Vec::new();
        for c in value.chars() {
            match characters.last_mut() {
                Some(base) if text::combines(c) => base.push(c),
                _ => characters.push(c.to_string()),
            }
        }
        // not a repair: more characters than `u32::MAX` all lie past the last cell either way, so
        //   the count saturates where every cell is already filled.
        let filled = u32::try_from(characters.len()).unwrap_or(u32::MAX);
        let room = cells.saturating_sub(filled);
        let first = match para.h_align {
            HAlign::Right => room,
            HAlign::Center => room / 2,
            HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => 0,
        };
        let width = widget_region.w / f64::from(cells);
        (first..)
            .zip(characters)
            .map(|(cell, character)| {
                let advance = self.metrics.advance(font, &character);
                let run = TextRun {
                    x: widget_region.x + width * f64::from(cell) + (width - advance) / 2.0,
                    text: character,
                    font: font.clone(),
                    baseline,
                    advance,
                    decoration: font.decoration,
                    rule: None,
                    page_leader: None,
                    right_to_left: false,
                    neighbours: Neighbours::default(),
                };
                (run, 0)
            })
            .collect()
    }

    /// `line` spread between `left` and `right` as page 59's `justifyAll` spreads it: its text
    /// layout units, each a run, with a blank region in place of each breaking white-space
    /// character between them, all of one size, so that the last unit ends at `right`. `None`
    /// where the line has no space between units to spread, or its units alone are wider than
    /// the region, which leaves it set at the left.
    fn spread(
        &self,
        line: &str,
        font: &Font,
        left: f64,
        right: f64,
        baseline: f64,
    ) -> Option<Vec<TextRun>> {
        let units = text::units(line);
        // White space after the last unit lies between no units, so it is no blank region.
        let blanks: f64 = units
            .split_last()
            .map(|(_, before)| before.iter().map(|(_, spaces)| spaces).sum())
            .filter(|&blanks| blanks > 0.0)?;
        let measured: Vec<(&str, f64, f64)> = units
            .into_iter()
            .map(|(word, spaces)| (word, spaces, self.metrics.advance(font, word)))
            .collect();
        let filled: f64 = measured.iter().map(|(_, _, advance)| advance).sum();
        let blank = (right - left - filled) / blanks;
        if blank < 0.0 {
            return None;
        }
        let mut x = left;
        let run = |text: &str, x: f64, advance: f64, decoration: Decoration| TextRun {
            text: text.to_owned(),
            font: font.clone(),
            x,
            baseline,
            advance,
            decoration,
            rule: None,
            page_leader: None,
            right_to_left: false,
            neighbours: Neighbours::default(),
        };
        let crossing = font.decoration.unbroken();
        let last = measured.len().saturating_sub(1);
        let mut runs = Vec::with_capacity(measured.len());
        for (at, (word, spaces, advance)) in measured.into_iter().enumerate() {
            runs.push(run(word, x, advance, font.decoration));
            x += advance;
            let blank = spaces * blank;
            if at < last && blank > 0.0 && !crossing.is_none() {
                runs.push(run("", x, blank, crossing));
            }
            x += blank;
        }
        Some(runs)
    }

    /// The rich text `written` as `object`'s content over its `font` (pages 43 and 45), each
    /// construction it states and this layout does not set declined by name; `Err` names why none
    /// of it is laid out. Markup that holds nothing is no content.
    fn rich(&mut self, object: &str, written: &str, font: &Font) -> Result<Content, &'static str> {
        if written.trim().is_empty() {
            return Ok(Content::Nothing);
        }
        self.hold(written.len());
        self.embedded = 0;
        let read = rich::read(written, font, self.metrics, &mut |embed| {
            self.embedded(embed)
        })?;
        for &what in &read.declined {
            self.layout.declined.push(Remark {
                object: object.to_owned(),
                what,
            });
        }
        Ok(Content::Rich(Box::new(read)))
    }

    /// The text an embedded object inserts (page 1222), or why none is inserted.
    ///
    /// Page 1222 names two kinds of reference and defines neither further. A URI that is only a
    /// fragment, `#ID`, is a same-document reference (RFC 3986 section 4.4), and the template's
    /// own `#ID` form — `usehref`'s, page 228: "When a URI is not supplied the prototype is in the
    /// referencing document" — names the element whose `id` is `ID`; it is read so here, the
    /// field with that `id` inserting its value as it is displayed: page 221 has the data
    /// "formatted according to any relevant format picture clauses". The value is plain text,
    /// which states no styling for `embedMode` to keep or ignore. Any other URI is outside the
    /// document, which the renderer never fetches (pages 549–550 make it an automatic external
    /// reference, resolved only where trusted), and a SOM expression is declined by name, as
    /// every other this layout meets.
    fn embedded(&mut self, embed: &Embed) -> Result<String, &'static str> {
        let id = match (embed.kind, embed.reference.strip_prefix('#')) {
            (Some(EmbedKind::Uri), Some(id)) => id,
            (Some(EmbedKind::Uri), None) => {
                return Err(
                    "names an embedded object by a URI outside the document (xfa:embed, page \
                     1222), which is never fetched: the renderer opens no path and no connection",
                );
            }
            (Some(EmbedKind::Som), _) => {
                return Err(
                    "names an embedded object by a SOM expression (xfa:embed, page 1222), which \
                     this layout does not evaluate",
                );
            }
            (None, _) => {
                return Err(
                    "names an embedded object without an xfa:embedType of som or uri (page \
                     1222), so its reference is not read",
                );
            }
        };
        let Some(index) = self
            .template
            .container_by_id(id)
            .filter(|&index| index < self.template.container_count())
        else {
            return Err(
                "names an embedded object by an id no container of the template states (xfa:embed, \
                 page 1222), so nothing is inserted",
            );
        };
        let Some(container) = self.template.get(index) else {
            return Err(EMBED_UNREAD);
        };
        if container.class != Class::Field {
            return Err(EMBED_UNREAD);
        }
        if container.rich {
            return Err(
                "names an embedded field of rich text (xfa:embed, page 1222), whose markup this \
                 layout does not insert yet",
            );
        }
        let form = self.form;
        let instances = self.first_instances.get_or_insert_with(|| {
            let mut first = BTreeMap::new();
            for (at, node) in form.iter().enumerate() {
                first.entry(node.template).or_insert(at);
            }
            first
        });
        let Some(node) = instances.get(&index).and_then(|&at| form.get(at)) else {
            return Err(
                "names an embedded field the merge made no instance of (xfa:embed, page 1222), so \
                 nothing is inserted",
            );
        };
        let ui = container.ui.as_ref().map(|(ui, _)| ui.as_str());
        if !matches!(
            ui,
            None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList")
        ) {
            return Err(EMBED_UNREAD);
        }
        // Page 182: a field with no value shows nothing, and inserts nothing.
        let Some(value) = copied_value(&node.properties)
            .or(node.value.as_deref())
            .filter(|value| !value.is_empty())
        else {
            return Ok(String::new());
        };
        // Each insertion is a copy of the value, and one markup may ask for thousands.
        self.hold(value.len());
        self.embedded = self.embedded.saturating_add(value.len());
        if self.within_text().is_err() || self.embedded > MAX_OBJECT_TEXT {
            return Err(
                "names an embedded field (xfa:embed, page 1222) past the text one object sets or one \
                 layout holds, so nothing is inserted",
            );
        }
        let value = value.to_owned();
        let items = node.items.clone();
        Ok(self.displayed(index, container, items.as_ref(), ui, &value))
    }

    /// Rich text measured for `object` over `font` — its own, or its caption's — its lines broken
    /// in `limit` as plain text's are (pages 56 and 58).
    fn measure_rich(
        &mut self,
        object: &Object<'_>,
        read: &rich::Read,
        font: &Font,
        para: &Para,
        limit: Option<f64>,
    ) -> Measured {
        let radix = self.radix(object);
        // Pages 282 and 1219: the direction is the locale's, the prevailing one where the object
        // and its containers state none.
        let localised = rich::Localised {
            radix,
            right_to_left: direction::right_to_left(&self.locales.prevailing(object.locale)),
        };
        let mut unread_breaks = false;
        let block = rich::measure(
            read,
            self.metrics,
            font,
            para,
            limit,
            localised,
            &mut unread_breaks,
        );
        self.measured_rich(object, block, unread_breaks)
    }

    /// `block`, measured as rich text is for `object`, with what its measure declined said by
    /// name: each construction it did not set, and a broken record's unread break class where
    /// `unread_breaks`.
    fn measured_rich(
        &mut self,
        object: &Object<'_>,
        block: rich::Block,
        unread_breaks: bool,
    ) -> Measured {
        if unread_breaks {
            self.declined(object, UNREAD_BREAKS);
        }
        for &what in &block.declined {
            self.declined(object, what);
        }
        Measured::Rich(block)
    }

    /// The radix character a decimal tab stop aligns in `object`'s text: the decimal symbol of the
    /// locale its nearest container states, or of the prevailing one (page 62: "“.” or “,”
    /// depending upon the locale"). Chapter 27 leaves the choice to the implementation for rich
    /// text (page 1207: "The determination of the appropriate radix character for the locale is
    /// implementation-defined"), and a `draw`, which names no container here, takes the
    /// prevailing locale's (ADR 7869).
    fn radix(&self, object: &Object<'_>) -> char {
        let stated = match object.source {
            Source::Container { template, .. } | Source::Laid(template) => {
                self.template.locale(template)
            }
            Source::PageArea(_) | Source::ContentArea(_) | Source::Draw(_) => None,
        };
        let locale = self.locales.prevailing(stated);
        // not a repair: page 1207 leaves the radix to the implementation, and where the
        //   `localeSet` states no decimal symbol the one page 62 names first stands for it.
        self.locales
            .symbol(&locale, false, "decimal")
            .ok()
            .and_then(|symbol| symbol.chars().next())
            .unwrap_or('.')
    }

    /// Records that `object` holds `what`, which this layout does not place.
    fn declined(&mut self, object: &Object<'_>, what: &'static str) {
        self.layout.declined.push(Remark {
            object: object.name.clone(),
            what,
        });
    }

    /// `object`'s caption as page 643 places it, where it has one that takes part in layout
    /// (page 732): its region's size, its natural size and its text, wrapped where the object
    /// may be no wider than `widest` across its content region, its text plain or rich, or the
    /// image or figure it holds. An `inline` caption before a content that is not text, an
    /// `inline` caption that is not text, and a caption content the `value` grammar does not list
    /// are declined by name.
    fn caption<'o>(&mut self, object: &Object<'o>, widest: Option<f64>) -> Option<Captioned<'o>> {
        let caption = object.caption?;
        if matches!(caption.presence, Presence::Hidden | Presence::Inactive) {
            return None;
        }
        let inline = caption.placement == Placement::Inline;
        let graphic = Graphic::of(caption);
        if let Some(what) = inline
            .then(|| unplaced_inline(object, graphic.is_some()))
            .flatten()
        {
            self.declined(object, what);
            return None;
        }
        // Page 644: a caption beside the content is as wide as its `reserve`, and one above or
        // below it as wide as the content region; page 56 wraps its text there. Page 644: an
        // inline caption's `reserve` is ignored; it is set on one line.
        let region = match caption.placement {
            Placement::Left | Placement::Right => caption.reserve,
            Placement::Inline => None,
            Placement::Top | Placement::Bottom => widest,
        };
        let limit = region.map(|w| w - caption.margin.left - caption.margin.right);
        let block = match &caption.content {
            Fixed::Text(text) | Fixed::Typed(_, text) => {
                self.measure(object, text, &caption.font, &caption.para, limit)
            }
            // Page 54: an image's `w` and `h` are mandatory, and a caption states neither, so its
            // image takes the 0 page 54 allows; page 1513: a figure's size is the `w` and `h`
            // stated, which a caption cannot state. Each fills the region `reserve` and the
            // object's extent give the caption (page 644), as a draw's fills its content region.
            Fixed::Empty | Fixed::Image | Fixed::Figure(_) => None,
            // Page 643's `value` "encloses a single unit of data content", and page 708's
            // `exData` of `text/html` is rich text: set as a draw's is, over the caption's own
            // `font` and `para` (pages 43 and 45, ADR 8134).
            Fixed::Rich(written) => match self.rich(&object.name, written, &caption.font) {
                Ok(Content::Rich(read)) => {
                    Some(self.measure_rich(object, &read, &caption.font, &caption.para, limit))
                }
                Ok(_) => None,
                Err(what) => {
                    self.declined(object, what);
                    None
                }
            },
            Fixed::Unknown(_) => {
                self.declined(
                    object,
                    "holds a caption whose value holds an element the value grammar does not \
                     list (page 645), which this layout does not set",
                );
                None
            }
        };
        let margin = caption.margin;
        let (text_w, text_h) = block.as_ref().map_or((0.0, 0.0), Measured::size);
        let natural = (
            text_w + margin.left + margin.right,
            text_h + margin.top + margin.bottom,
        );
        // Page 643: an inline caption comes before the text content, so a caption of more than one
        // line ends on the content's first line: its earlier lines stand above that line, `lead`
        // tall, and the content's first line begins where its last line ends, `last` in.
        let (lead, last) = match &block {
            Some(Measured::Rich(block)) if inline => {
                block.last_line().map_or((0.0, natural.0), |(lead, width)| {
                    (lead, width + margin.left + margin.right)
                })
            }
            Some(Measured::Plain(block)) if inline => (
                block.height - block.line_height,
                block.lines.last().map_or(0.0, |line| line.advance)
                    + caption.para.margin_left
                    + caption.para.margin_right
                    + margin.left
                    + margin.right,
            ),
            _ => (0.0, natural.0),
        };
        let across = matches!(caption.placement, Placement::Left | Placement::Right);
        // Page 644: `reserve` is the region's width beside the content or its height above or
        // below it; where it is absent the region is just large enough for the caption.
        let size = if inline {
            // Page 644: an inline caption's `reserve` is ignored, and it takes no region of its
            // own; the content's first line makes room for it.
            0.0
        } else {
            caption
                .reserve
                // not a repair: page 644, an absent reserve makes the region just large
                //   enough for the caption.
                .unwrap_or(if across { natural.0 } else { natural.1 })
        };
        Some(Captioned {
            placement: caption.placement,
            across,
            size,
            natural,
            lead,
            last,
            block,
            graphic,
            font: &caption.font,
            para: &caption.para,
            margin,
            drawn: caption.presence == Presence::Visible,
        })
    }

    /// One axis's size (pages 275–277): the fixed size where one is stated; otherwise the natural
    /// size held between the minimum and the maximum, a maximum below the minimum swapped with a
    /// warning; and for an object that does not grow, its minimum.
    fn axis(
        &mut self,
        object: &Object<'_>,
        fixed: Option<f64>,
        (min, max): (f64, Option<f64>),
        natural: f64,
    ) -> f64 {
        if let Some(fixed) = fixed {
            return fixed;
        }
        if !object.grows {
            return min;
        }
        let (min, max) = match max {
            Some(max) if max < min => {
                self.layout.warned.push(Remark {
                    object: object.name.clone(),
                    what: "states a maximum below its minimum, which page 277 swaps with a warning",
                });
                (max, Some(min))
            }
            _ => (min, max),
        };
        let size = natural.max(min);
        max.map_or(size, |max| size.min(max))
    }

    /// Adds `node` to the page being built, within the budget.
    fn push(&mut self, node: Node) -> Result<usize, LayoutError> {
        self.charge()?;
        let at = self.nodes.len();
        self.nodes.push(node);
        self.reach.push((0.0, 0.0));
        Ok(at)
    }

    /// Counts one more node placed, within the budget.
    fn charge(&mut self) -> Result<(), LayoutError> {
        if self.placed >= self.budget {
            return Err(LayoutError::TooLarge);
        }
        // Below the budget, so it cannot overflow.
        self.placed = self.placed.saturating_add(1);
        // A remark carries its object's name, which a template states once and each instance is
        // said by.
        let (declined, warned) = (&self.layout.declined, &self.layout.warned);
        let said = declined
            .iter()
            .skip(self.weighed.0)
            .chain(warned.iter().skip(self.weighed.1))
            .map(|remark| remark.object.len().saturating_add(RUN_COST))
            .sum();
        self.weighed = (declined.len(), warned.len());
        self.hold(said);
        self.within_text()
    }

    /// Counts `bytes` more of text held.
    fn hold(&mut self, bytes: usize) {
        self.text = self.text.saturating_add(bytes);
    }

    /// Counts the runs `text` as held.
    fn hold_runs(&mut self, text: &[TextRun]) {
        let bytes = text
            .iter()
            .map(|run| {
                let own = run.text.len().saturating_add(run.font.typeface.len());
                let own = own.saturating_add(RUN_COST);
                own.saturating_mul(run.page_leader.as_ref().map_or(1, |leader| {
                    // It becomes a run for each repetition once its page is laid out.
                    leader.repetitions(run.advance)
                }))
            })
            .fold(0, usize::saturating_add);
        self.hold(bytes);
    }

    /// Counts one node's runs `text` and its `barcode` as held.
    fn hold_drawn(&mut self, text: &[TextRun], barcode: Option<&PlacedBarcode>) {
        self.hold_runs(text);
        match barcode.map(|barcode| &barcode.symbol) {
            Some(Ok(bars)) => self.hold(bars.len().saturating_mul(RUN_COST)),
            // A refusal names what the template wrote, for each instance.
            Some(Err(refusal)) => self.hold(refusal.to_string().len()),
            None => {}
        }
    }

    /// Holds the text to its bound, [`TEXT_FOR_EACH_NODE`].
    fn within_text(&self) -> Result<(), LayoutError> {
        let columns = self.columns.saturating_mul(size_of::<f64>());
        if self.text.saturating_add(columns) > self.budget.saturating_mul(TEXT_FOR_EACH_NODE) {
            return Err(LayoutError::TooMuchText);
        }
        Ok(())
    }

    /// The Form DOM children of `form`, in order.
    fn form_children(&self, form: usize) -> impl Iterator<Item = usize> + '_ {
        self.node(form)
            .map_or_default(|node| node.children.as_slice())
            .iter()
            .copied()
    }

    /// The template class of the Form DOM node `form`.
    fn class_of(&self, form: usize) -> Option<Class> {
        let node = self.node(form)?;
        self.template.get(node.template).map(|c| c.class)
    }

    /// Declines the Form DOM node `form`'s construction `what`.
    fn decline(&mut self, form: usize, what: &'static str) {
        let object = self
            .form
            .get(form)
            .and_then(|node| self.template.get(node.template))
            .map_or_else(|| "?".to_owned(), label);
        self.layout.declined.push(Remark { object, what });
    }
}

/// Adds to `tags` a tag for each run of `set`, its paragraph counted on from `first` and kept
/// together as `kept` says beside it, or as `para` does where the text is plain; answers the first
/// paragraph after them.
fn tag(
    tags: &mut Vec<Tag>,
    set: &[(TextRun, usize)],
    (kept, para): (&[Kept], &Para),
    first: usize,
) -> usize {
    let mut next = first;
    for &(_, paragraph) in set {
        // not a repair: plain text states nothing of its own, so the `para`'s is all there is.
        let kept = kept
            .get(paragraph)
            .copied()
            .unwrap_or_else(|| Kept::of(para));
        let paragraph = first.saturating_add(paragraph);
        tags.push(Tag { paragraph, kept });
        next = paragraph.saturating_add(1);
    }
    next
}

/// Moves every node's rectangles and text from its parent's content region to the page, parents
/// first.
fn absolute(nodes: &mut [Node]) {
    for at in 0..nodes.len() {
        let Some(origin) = nodes
            .get(at)
            .and_then(|node| node.parent)
            .and_then(|parent| nodes.get(parent))
            .map(|parent| (parent.content.x, parent.content.y))
        else {
            continue;
        };
        let Some(node) = nodes.get_mut(at) else {
            continue;
        };
        node.moved_by(origin.0, origin.1);
    }
}

/// A caption laid out against its object (page 643).
struct Captioned<'a> {
    placement: Placement,
    /// Whether it lies beside the content, left or right, and so takes width.
    across: bool,
    /// Its region's width beside the content, or its height above or below it.
    size: f64,
    /// Its own natural width and height, its margins included.
    natural: (f64, f64),
    /// Inline: the height of its lines before its last, which stand above the content's first
    /// line; zero for every other placement.
    lead: f64,
    /// Inline: the width of its last line, its margins included, by which the content's first
    /// line is indented; its natural width for every other placement.
    last: f64,
    block: Option<Measured>,
    /// The image or figure it holds in place of text.
    graphic: Option<Graphic<'a>>,
    font: &'a Font,
    para: &'a Para,
    margin: Margin,
    /// Whether it is drawn: an `invisible` caption takes its region and is not (page 732).
    drawn: bool,
}

/// Why `object`'s inline caption is not placed, where it is not: page 643's inline caption
/// "appears inline with, and prior to, the text content", which places text before text, so
/// neither a content that is not text after it nor an image or a figure (`graphic`) in it.
fn unplaced_inline(object: &Object<'_>, graphic: bool) -> Option<&'static str> {
    if !matches!(
        object.content,
        Content::Text(_) | Content::Rich(_) | Content::Nothing
    ) || object.image.is_some()
    {
        Some(
            "places its caption inline (page 643) before a content that is not text, which this \
             layout does not set",
        )
    } else if graphic {
        Some(
            "places a caption holding an image or a figure inline (page 643), which places only \
             text in a line",
        )
    } else {
        None
    }
}

/// The image or figure a caption holds, before it is placed.
#[derive(Clone, Copy)]
enum Graphic<'a> {
    Image(&'a ImageContent),
    Figure(&'a Figure),
}

impl<'a> Graphic<'a> {
    /// What `caption` holds in place of text, where it holds an image or a figure: page 645's
    /// `value` "encloses a single unit of data content", and each is one. Page 643's inline
    /// caption "appears inline with, and prior to, the text content", which places text before
    /// text and states no place in a line for either.
    fn of(caption: &'a Caption) -> Option<Self> {
        match (&caption.content, &caption.image, &caption.figure) {
            (Fixed::Image, Some(image), _) => Some(Self::Image(image)),
            (Fixed::Figure(_), _, Some(figure)) => Some(Self::Figure(figure)),
            _ => None,
        }
    }
}

impl Captioned<'_> {
    /// Its image or figure placed in `region`, the caption's region, less its margin, where it
    /// holds one and is drawn (page 732).
    fn placed_graphic(&self, region: Rect) -> Option<CaptionGraphic> {
        let region = inset(region, self.margin);
        match self.graphic.filter(|_| self.drawn)? {
            Graphic::Image(content) => Some(CaptionGraphic::Image(PlacedImage {
                content: content.clone(),
                region,
            })),
            Graphic::Figure(figure) => Some(CaptionGraphic::Figure {
                figure: figure.clone(),
                region,
            }),
        }
    }

    /// `content`, an object's nominal content region, split into what page 279 calls the usable
    /// region and the caption's region (page 643).
    fn split(&self, content: Rect) -> (Rect, Rect) {
        let size = self.size;
        let narrower = Rect {
            w: (content.w - size).max(0.0),
            ..content
        };
        let shorter = Rect {
            h: (content.h - size).max(0.0),
            ..content
        };
        match self.placement {
            Placement::Left | Placement::Inline => (
                Rect {
                    x: content.x + size,
                    ..narrower
                },
                Rect { w: size, ..content },
            ),
            Placement::Right => (
                narrower,
                Rect {
                    x: content.right() - size,
                    w: size,
                    ..content
                },
            ),
            Placement::Top => (
                Rect {
                    y: content.y + size,
                    ..shorter
                },
                Rect { h: size, ..content },
            ),
            Placement::Bottom => (
                shorter,
                Rect {
                    y: content.bottom() - size,
                    h: size,
                    ..content
                },
            ),
        }
    }
}

/// A width `w` less a caption beside it (page 643).
fn beside(w: f64, caption: Option<&Captioned<'_>>) -> f64 {
    match caption {
        Some(caption) if caption.across => w - caption.size,
        _ => w,
    }
}

/// A size `w` by `h` with `margin`'s insets about it.
fn margined((w, h): (f64, f64), margin: Margin) -> (f64, f64) {
    (
        w + margin.left + margin.right,
        h + margin.top + margin.bottom,
    )
}

/// A content `content_w` by `content_h` with its caption (page 643): beside it, above or below
/// it, or inline before its first line, which page 644 gives no region of its own.
fn captioned((content_w, content_h): (f64, f64), caption: Option<&Captioned<'_>>) -> (f64, f64) {
    match caption {
        Some(caption) if caption.placement == Placement::Inline => (
            content_w.max(caption.natural.0),
            (content_h + caption.lead).max(caption.natural.1),
        ),
        Some(caption) if caption.across => {
            (content_w + caption.size, content_h.max(caption.natural.1))
        }
        Some(caption) => (content_w.max(caption.natural.0), content_h + caption.size),
        None => (content_w, content_h),
    }
}

/// The image an `imageEdit` field shows (page 750): its value, read as the template's `image`
/// describes; an empty value is a null image and shows nothing.
fn shown_image(container: &Container, value: Option<&str>) -> Option<ImageContent> {
    if container.ui.as_ref().map(|(ui, _)| ui.as_str()) != Some("imageEdit") {
        return None;
    }
    let data = value.filter(|data| !data.trim().is_empty())?;
    Some(ImageContent {
        data: data.into(),
        // not a repair: page 598, an `image` the template states no attribute of takes page
        //   750's defaults.
        ..container.image.clone().unwrap_or_default()
    })
}

/// The widget a `draw`'s `defaultUi` presents its value through, `None` where no widget
/// presents it and it is drawn as itself. Pages 877 and 673 delegate the choice to the
/// application, which examines the content's type, and pages 490–491 name the associations
/// "\[a]s a minimum the XFA processor should make": `text` a `textEdit`, `integer`, `decimal` and
/// `float` a `numericEdit`, `date`, `time` and `dateTime` a `dateTimeEdit`, `image` an `imageEdit`
/// and `boolean` a `checkButton`. Rich text is text: page 865's `allowRichText` "\[s]pecifies
/// whether the text may include styling (also known as rich text)" in a `textEdit`, and page 220
/// has a `textEdit` supply it, so rich text is presented through a `textEdit`. A geometric figure
/// is no content type the table lists and no widget page 877 names presents one; this program
/// draws it as itself, as a draw with no `ui` is drawn — a choice, stated as one (ADR 8349). A
/// `defaultUi` holds no border or margin of its own (page 673), so the widget chosen frames
/// nothing. `content` is the draw's content as the layout reads it, a value copied into it
/// included. `Err` names what is not presented through a widget: a value the `value` grammar does
/// not list, and a `boolean`, whose check box states no on value in a draw (page 759). ADR 8229 has the reading.
fn default_widget(value: &Fixed, content: &Content) -> Result<Option<&'static str>, &'static str> {
    match (value, content) {
        (Fixed::Typed(kind, _), _) if kind == "boolean" => Err(
            "is a draw whose defaultUi presents a boolean through a check box (page 491), whose \
             on value a draw holds no items to state (page 759); its value is set as text",
        ),
        (Fixed::Typed(kind, _), _) if kind == "date" || kind == "time" || kind == "dateTime" => {
            Ok(Some("dateTimeEdit"))
        }
        (Fixed::Typed(..), _) => Ok(Some("numericEdit")),
        (Fixed::Image, _) => Ok(Some("imageEdit")),
        // An empty value has no type to examine; whichever widget presents it frames nothing,
        // the `defaultUi` holding no border or margin, so a `textEdit` stands for it.
        (_, Content::Text(_) | Content::Rich(_))
        | (Fixed::Empty | Fixed::Text(_) | Fixed::Rich(_), _) => Ok(Some("textEdit")),
        (Fixed::Figure(_), _) => Ok(None),
        (Fixed::Unknown(_), _) => Err(
            "is a draw whose defaultUi leaves its widget to the application (page 877), and pages \
             490–491 pair its value, an element the value grammar does not list, with none; it \
             is drawn as itself, through no widget",
        ),
    }
}

/// The paragraph `para` sets an object's content in: where an inline caption comes before the
/// text content (page 643), the content's first line begins where the caption ends — the
/// first-line indent page 58 gives `textIndent`.
fn first_line(para: &Para, caption: Option<&Captioned<'_>>) -> Para {
    match caption {
        Some(caption) if caption.placement == Placement::Inline => Para {
            text_indent: para.text_indent + caption.last,
            ..para.clone()
        },
        _ => para.clone(),
    }
}

/// The cells of the comb `widget` states, where its `ui` is one page 657 lets hold a comb: a
/// `textEdit`, a `numericEdit` or a `dateTimeEdit`.
fn comb_cells(widget: &Widget, ui: Option<&str>) -> Option<u32> {
    widget
        .comb
        .filter(|_| matches!(ui, Some("textEdit" | "numericEdit" | "dateTimeEdit")))
        .map(|comb| comb.cells)
}

/// `object`'s widget frame and image, placed: the widget fills `usable`, and its check box and
/// its image lie `inside` its margin (pages 53–54, 650 and 750).
fn framed(
    object: &Object<'_>,
    (usable, inside): (Rect, Rect),
    para: &Para,
    selected: Vec<Rect>,
) -> (Option<WidgetFrame>, Option<PlacedImage>) {
    let widget = object.widget.as_ref().map(|plan| WidgetFrame {
        region: usable,
        border: plan.border.clone(),
        selected,
        comb: plan.comb.map(|cells| CombFrame {
            cells,
            tine: plan
                .border
                .as_ref()
                .and_then(|border| border.outline.edge(2)),
        }),
        check: plan.check.map(|(size, shape, mark, asserted)| CheckBox {
            region: aligned(inside, size, para),
            shape,
            mark,
            asserted,
            colour: object.font.colour,
        }),
    });
    let image = object.image.clone().map(|content| PlacedImage {
        content,
        region: inside,
    });
    (widget, image)
}

/// Where an object's content is set in `usable`: page 643 stands an inline caption's lines before
/// its last above the content.
fn below_caption(caption: Option<&Captioned<'_>>, usable: Rect) -> Rect {
    let lead = caption
        .filter(|caption| caption.placement == Placement::Inline)
        .map_or(0.0, |caption| caption.lead);
    Rect {
        y: usable.y + lead,
        h: (usable.h - lead).max(0.0),
        ..usable
    }
}

/// The rows of an open choice list its widget plan selects, as `set` places its text in `inside`
/// below an inline caption's leading lines:
/// each row one line of `block` (`OpenList`), as wide as the region and as tall as the line, cut
/// to the region (ADR 8406).
fn selected_rows(
    object: &Object<'_>,
    block: Option<&Measured>,
    caption: Option<&Captioned<'_>>,
    (inside, para): (Rect, &Para),
) -> Vec<Rect> {
    let (Some(plan), Some(Measured::Plain(block))) = (object.widget.as_ref(), block) else {
        return Vec::new();
    };
    let below = below_caption(caption, inside);
    let top = match para.v_align {
        VAlign::Top => below.y,
        VAlign::Middle => below.y + (below.h - block.height) / 2.0,
        VAlign::Bottom => below.bottom() - block.height,
    };
    plan.selected
        .iter()
        .filter_map(|&row| {
            let y = f64::from(row).mul_add(block.line_height, top);
            let (from, to) = (y.max(below.y), (y + block.line_height).min(below.bottom()));
            (to > from).then_some(Rect {
                x: below.x,
                y: from,
                w: below.w,
                h: to - from,
            })
        })
        .collect()
}

/// A square `size` across, placed in `region` by `para`'s `hAlign` and `vAlign` (pages 59–60): where
/// a check box lies in its widget, which the pages leave unstated, a choice ADR 7717 states.
fn aligned(region: Rect, size: f64, para: &Para) -> Rect {
    let x = match para.h_align {
        HAlign::Center => region.x + (region.w - size) / 2.0,
        HAlign::Right => region.right() - size,
        HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => region.x,
    };
    let y = match para.v_align {
        VAlign::Top => region.y,
        VAlign::Middle => region.y + (region.h - size) / 2.0,
        VAlign::Bottom => region.bottom() - size,
    };
    Rect {
        x,
        y,
        w: size,
        h: size,
    }
}

/// `region` less `margin`'s insets.
fn inset(region: Rect, margin: Margin) -> Rect {
    Rect {
        x: region.x + margin.left,
        y: region.y + margin.top,
        w: (region.w - margin.left - margin.right).max(0.0),
        h: (region.h - margin.top - margin.bottom).max(0.0),
    }
}

/// A choice list's display item for the saved `value` (page 758): where a field holds two `items`,
/// the one flagged `save` holds the values saved and the other the objects displayed, each the
/// other's counterpart by position.
fn display_item<'c>(container: &'c Container, value: &str) -> Option<&'c str> {
    let [first, second] = container.items.as_slice() else {
        return None;
    };
    let (saved, shown) = match (first.0, second.0) {
        (true, false) => (first, second),
        (false, true) => (second, first),
        _ => return None,
    };
    let at = saved.1.iter().position(|item| item == value)?;
    shown.1.get(at).map(String::as_str)
}

/// Whether a `setProperty` target names the `value` property or its content element (page 211).
fn is_value(target: &str) -> bool {
    target == "value"
        || target
            .strip_prefix("value.")
            .is_some_and(|kind| !kind.contains('.'))
}

/// The value the last of step 5's copies into `value` holds (page 211), where one did.
fn copied_value(properties: &[Property]) -> Option<&str> {
    properties
        .iter()
        .rev()
        .find(|p| is_value(&p.target))
        .map(|p| p.value.as_str())
}

/// `font` with step 5's copies into `font.typeface` and `font.size` (page 211) applied, in
/// document order, and the copies not applied: every other target but `value`, a size that is not a
/// positive measurement (page 743), and a typeface longer than a `font` may state.
fn copied_font<'p>(font: &Font, properties: &'p [Property]) -> (Font, Vec<&'p Property>) {
    let mut font = font.clone();
    let mut unapplied = Vec::new();
    for property in properties {
        match property.target.as_str() {
            "font.typeface" if (1..=MAX_TYPEFACE).contains(&property.value.trim().len()) => {
                property.value.trim().clone_into(&mut font.typeface);
            }
            "font.size" => match measurement(property.value.trim()).filter(|&size| size > 0.0) {
                Some(size) => font.size = size,
                None => unapplied.push(property),
            },
            target if is_value(target) => {}
            _ => unapplied.push(property),
        }
    }
    (font, unapplied)
}

/// A choice list's display item for the saved `value` among the items step 5's `bindItems` made
/// (page 212): the label beside the value string.
fn bound_item<'i>(items: &'i BoundItems, value: &str) -> Option<&'i str> {
    let at = items.values.iter().position(|item| item == value)?;
    items.labels.get(at).map(String::as_str)
}

/// A choice list displayed "whenever the field is visible" (page 653: `open` of `always` or
/// `multiSelect`): the items it displays, and the values each saves.
///
/// **Choices**, the pages stating that the list is displayed and the selection highlighted (page
/// 483) and nothing of how (ADR 8406): the list is the field's text, each displayed item one row
/// set in the field's font and paragraph, its first row where the field's first line would be;
/// a row does not wrap, and a line break inside an item is a space, so that each item is one row;
/// rows past the widget's region are cut as its text is, the list shown scrolled to its top.
struct OpenList<'i> {
    shown: Vec<&'i str>,
    saved: Vec<&'i str>,
}

impl OpenList<'_> {
    /// The rows as the field's text, one line each; nothing where the list holds no item.
    fn content(&self) -> Content {
        if self.shown.is_empty() {
            return Content::Nothing;
        }
        let rows: Vec<String> = self
            .shown
            .iter()
            .map(|item| item.replace(['\r', '\n', '\u{2028}', '\u{2029}'], " "))
            .collect();
        Content::Text(rows.join("\n"))
    }

    /// The rows the field's `value` selects: page 198 makes a multiple selection's value its
    /// values with newlines between them, and a value no item saves is not displayed; a single
    /// selection is the one line. Where two items save one value, each is highlighted.
    fn selected(&self, value: Option<&str>) -> Vec<u32> {
        let Some(value) = value.filter(|value| !value.is_empty()) else {
            return Vec::new();
        };
        let chosen: Vec<&str> = value.split('\n').collect();
        self.saved
            .iter()
            .enumerate()
            .filter(|(_, saved)| chosen.contains(saved))
            .map(|(row, _)| row)
            .filter(|&row| row < self.shown.len())
            // not a repair: a template's item lists are far shorter than `u32::MAX`, so no row
            //   is lost.
            .filter_map(|row| u32::try_from(row).ok())
            .collect()
    }
}

/// `container`'s list where its `choiceList` is open (page 653), from the items step 5's
/// `bindItems` made where it made some (page 212), else its `items`: where it holds two, the one
/// flagged `save` holds the values and the other the items displayed (page 758), and where it holds
/// one, each item is displayed and saved alike.
fn open_list<'i>(container: &'i Container, items: Option<&'i BoundItems>) -> Option<OpenList<'i>> {
    let (ui, open) = container.ui.as_ref()?;
    if ui != "choiceList" || !matches!(open.as_deref(), Some("always" | "multiSelect")) {
        return None;
    }
    let strs = |list: &'i [String]| list.iter().map(String::as_str).collect::<Vec<_>>();
    if let Some(items) = items {
        return Some(OpenList {
            shown: strs(&items.labels),
            saved: strs(&items.values),
        });
    }
    Some(match container.items.as_slice() {
        [] => OpenList {
            shown: Vec::new(),
            saved: Vec::new(),
        },
        [first, second] if first.0 != second.0 => {
            let (saved, shown) = if first.0 {
                (first, second)
            } else {
                (second, first)
            };
            OpenList {
                shown: strs(&shown.1),
                saved: strs(&saved.1),
            }
        }
        [first, ..] => OpenList {
            shown: strs(&first.1),
            saved: strs(&first.1),
        },
    })
}

/// The name a remark gives the object `source` is a copy of: its container's or draw's name, or
/// its class where it has none.
fn named(template: &Template, source: Source) -> String {
    let object = match source {
        Source::Container { template: at, .. } | Source::Laid(at) => template.get(at).map(label),
        Source::Draw(at) => template.draw(at).map(|draw| {
            // not a repair: a remark's label for a nameless draw is its class.
            draw.name.clone().unwrap_or_else(|| "draw".to_owned())
        }),
        Source::PageArea(_) | Source::ContentArea(_) => None,
    };
    // not a repair: a remark is made of containers and draws, each named; `?` stands for none.
    object.unwrap_or_else(|| "?".to_owned())
}

/// A container's name, or its class where it has none (page 96's `#class`).
fn label(container: &Container) -> String {
    // not a repair: a remark's label for a nameless container is its class, as page 96's `#class`
    //   names it; no value is read.
    container
        .name
        .clone()
        .unwrap_or_else(|| container.class.name().to_owned())
}

mod barcode;
mod cuts;
mod direction;
mod leaders;
mod page_aligned;
mod paginate;
mod rich;
mod table;
mod tabs;
mod turn;

#[cfg(test)]
mod tests;

mod text;
