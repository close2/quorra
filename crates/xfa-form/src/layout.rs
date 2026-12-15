//! XFA 3.3's layout processor, its positioned half: the merged Form DOM placed on pages as a tree
//! of nodes with absolute positions, which a host converts into what it draws (A1607, ADR 4278).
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
//!   its own font (pages 278 and 643–644);
//! - **line breaking** — a record broken at white space into lines no wider than a fixed width,
//!   a `maxW`, a caption's `reserve` or, for a field, a `multiLine` `textEdit`'s width (pages 56,
//!   58, 278 and 866), a word wider than the line broken between characters (page 58); the
//!   breaking itself is the `text` module's;
//! - **the paragraph** — `hAlign` `left`, `center`, `right`, `justify` and `justifyAll` (pages
//!   59–60), `vAlign` (page 60), `marginLeft`, `marginRight` and `textIndent` (page 58),
//!   `lineHeight` and the space between paragraphs (page 61);
//! - **presence** — `hidden` and `inactive` take no part in layout, and `invisible` takes space and
//!   is not drawn (pages 731–732).
//!
//! **What it does not place yet is said, never guessed.** A container whose `layout` flows its
//! content (page 279), and so a dynamic form's root subform, has its members declined by name; so
//! are the contents whose size this layout does not read — an image, a barcode, a signature, a
//! password, rich text — an inline caption, `radix` alignment, a tab's stops, and a broken line
//! holding a character whose own UAX #14 break opportunities page 56's white-space breaking does
//! not take. Pagination — breaks, overflow,
//! `pagePosition`, later pages — and the drawing of borders, fills and widgets are later slices
//! (`doc/todo/78` section 4).
//!
//! **Text is the host's** (A1607): [`TextMetrics`] measures a run in a [`Font`] the template
//! names, and the tree carries each line as a [`TextRun`] in that font. No font program is read
//! here and none is looked up on the system.
//!
//! Every length is in points from the page's top-left corner, the `pageArea`'s origin (page 267),
//! x to the right and y down.

use std::collections::BTreeMap;

use crate::locale::LocaleSet;
use crate::merge::{BoundItems, FormDom, FormNode, Property};
use crate::template::{
    BoxModel, Caption, Class, Container, Draw, Fixed, Font, HAlign, Margin, Member, Para,
    Placement, Presence, Strategy, Template, VAlign, measurement,
};

/// The most layout nodes one layout makes.
///
/// XFA 3.3 states no limit, so this is a resource bound rather than a reading (principle 3): a
/// repeated subform's `draw`s are placed once for each instance, so a form within the merge's own
/// bound ([`crate::merge::MAX_FORM_NODES`]) can still ask for its node count times its `draw`s.
/// Four times the merge's bound is far past every sampled form's page one.
pub const MAX_LAYOUT_NODES: usize = 1 << 20;

/// A text measurement the host supplies, in the font the template names (A1607).
///
/// The layout needs two facts of a font and nothing else: how far a run of text advances, and how
/// far a line reaches above and below its baseline. Which face stands for a typeface, and where
/// its program comes from, is the host's to decide; the [`TextRun`]s it is handed back name the
/// same [`Font`], so that the face it measured with is the face it draws with.
pub trait TextMetrics {
    /// How far `text`, one line of it, advances when set in `font`, in points.
    fn advance(&self, font: &Font, text: &str) -> f64;
    /// How far a line set in `font` reaches above and below its baseline, in points.
    fn line(&self, font: &Font) -> LineMetrics;
}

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

/// A form laid out: its pages, and what the layout declined or warned of.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// The pages, in order.
    pub pages: Vec<Page>,
    /// The constructions reached that this layout does not place yet, each by name.
    pub declined: Vec<Remark>,
    /// The warnings XFA 3.3 asks a layout processor to emit (page 277).
    pub warned: Vec<Remark>,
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
    let mut run = Run {
        template,
        form: form.nodes(),
        dom: form,
        locales,
        metrics,
        budget,
        placed: 0,
        nodes: Vec::new(),
        reach: Vec::new(),
        layout: Layout::default(),
        looked_at: 0,
    };
    run.first_page()?;
    Ok((run.layout, run.looked_at))
}

/// What one object brings to its parent's layout: its box model, its font, its presence, its
/// content, its paragraph and caption, and whether it is a geometric figure or an image, which
/// does not grow (page 276).
struct Object<'a> {
    source: Source,
    name: String,
    box_model: &'a BoxModel,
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
}

/// What an object's content is, for its natural size (Appendix B, pages 1511–1517).
enum Content {
    /// Text, set in the object's font and paragraph.
    Text(String),
    /// A box of a fixed size and no text: a check box's or a radio button's (page 1512).
    Box(f64, f64),
    /// Nothing of its own: an empty object, a button (page 1512), or a content declined by name.
    Nothing,
}

/// One line of text measured: its characters, its advance, how far its last text layout unit
/// reaches, which is what alignment places (page 59), and whether it begins or ends a paragraph
/// (page 278: a newline ends a line, U+2029 a paragraph).
struct Line {
    text: String,
    advance: f64,
    reach: f64,
    first: bool,
    last: bool,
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

/// One layout in progress: the page being built and what has been said.
struct Run<'a> {
    template: &'a Template,
    form: &'a [FormNode],
    /// The Form DOM `form` is the nodes of, for what step 5 copied into a draw (page 211).
    dom: &'a FormDom,
    locales: &'a LocaleSet,
    metrics: &'a dyn TextMetrics,
    budget: usize,
    /// How many nodes every page so far holds, the one being built included.
    placed: usize,
    nodes: Vec<Node>,
    /// Beside each node of `nodes`, the right and bottom edges its members' extents reach so far,
    /// in its content region: a member adds its extent as it closes, so a node's content is known
    /// when it closes without a look at any other node (2489-Z01).
    reach: Vec<(f64, f64)>,
    layout: Layout,
    /// How many Form DOM nodes were looked at to find a node's members, which a test holds to the
    /// page's size.
    looked_at: usize,
}

impl Run<'_> {
    /// Page 288's start: the first `contentArea` of the first `pageArea` of the first `pageSet`
    /// that is a child of the root subform, the page area's background before it.
    fn first_page(&mut self) -> Result<(), LayoutError> {
        let Some(root) = self.form.iter().position(|node| node.parent.is_none()) else {
            return Ok(());
        };
        let page_area = self
            .form_children(root)
            .find(|&child| self.class_of(child) == Some(Class::PageSet))
            .and_then(|set| {
                self.form_children(set)
                    .find(|&child| self.class_of(child) == Some(Class::PageArea))
            });
        let Some(page_area) = page_area else {
            self.decline(
                root,
                "holds no pageSet with a pageArea, where page 288 starts the layout",
            );
            return Ok(());
        };
        let Some(area_template) = self.form.get(page_area).map(|node| node.template) else {
            return Ok(());
        };
        // Pages 780–781: the page is the size of the page area's `medium`. A medium that states
        // no size names its stock only as a key into an XDC file, which no resource carries, so
        // the page keeps no size and says so rather than taking one from a file it does not hold.
        let medium = self
            .template
            .get(area_template)
            .and_then(|area| area.medium);
        if medium.is_none() {
            self.decline(
                page_area,
                "states no medium size; page 781 keys its stock to an XDC file",
            );
        }
        let sheet = medium.map_or_default(|medium| Rect {
            x: 0.0,
            y: 0.0,
            w: medium.width,
            h: medium.height,
        });
        let page = self.push(Node {
            source: Source::PageArea(area_template),
            parent: None,
            extent: sheet,
            content: sheet,
            visible: true,
            text: Vec::new(),
        })?;
        // Page 288: the page area's own content is the page's background, placed ahead of every
        // other content of the page; its content areas are where the foreground goes.
        self.lay_members(page_area, page)?;
        let first_area = self.template.get(area_template).and_then(|area| {
            area.members.iter().find_map(|member| match member {
                Member::ContentArea(index) => Some(*index),
                _ => None,
            })
        });
        let Some(first_area) = first_area else {
            self.decline(
                page_area,
                "holds no contentArea, where page 288 places content",
            );
            self.finish_page();
            return Ok(());
        };
        let content_area = self
            .template
            .content_area(first_area)
            .map_or_default(|area| area.box_model.clone());
        // not a repair: `ContentArea::read` has put page 265's inferred size in every absent one,
        //   so these defaults are never taken.
        let (w, h) = (
            content_area.w.unwrap_or_default(),
            content_area.h.unwrap_or_default(),
        );
        let extent = Rect {
            x: content_area.x,
            y: content_area.y,
            w,
            h,
        };
        let area = self.push(Node {
            source: Source::ContentArea(first_area),
            parent: Some(page),
            extent,
            content: extent,
            visible: true,
            text: Vec::new(),
        })?;
        self.lay_container(root, area)?;
        self.finish_page();
        Ok(())
    }

    /// Lays out the members of the Form DOM node `form` — its containers' instances and its
    /// template container's `draw`s, in document order — inside the layout node `parent`.
    fn lay_members(&mut self, form: usize, parent: usize) -> Result<(), LayoutError> {
        let template = self.template;
        let Some(container) = self
            .form
            .get(form)
            .and_then(|node| template.get(node.template))
        else {
            return Ok(());
        };
        // The Form DOM children grouped by their template container, each group in document order,
        // so that each template member finds its instances without a look at every child.
        let mut instances: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for child in self.form_children(form) {
            if let Some(node) = self.form.get(child) {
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

    /// Lays out the Form DOM node `form`, a container, inside the layout node `parent`.
    fn lay_container(&mut self, form: usize, parent: usize) -> Result<(), LayoutError> {
        let template = self.template;
        let Some(node) = self.form.get(form) else {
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
            Class::SubformSet => return self.lay_members(form, parent),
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
        self.unapplied(&label(container), &unapplied);
        if node.items.is_some()
            && container.ui.as_ref().map(|(ui, _)| ui.as_str()) == Some("checkButton")
        {
            self.layout.declined.push(Remark {
                object: label(container),
                what: "receives its items from data by bindItems (XFA 3.3 page 212), and a check                        button's on and off values are read from the template's items",
            });
        }
        let content = if container.class == Class::Field {
            self.field_content(node.template, container, value, node.items.as_ref())
        } else {
            Content::Nothing
        };
        let object = Object {
            source: Source::Container {
                template: node.template,
                form,
            },
            name: label(container),
            box_model: &container.box_model,
            font: &font,
            presence: node.presence,
            content,
            para: &container.para,
            caption: container.caption.as_ref(),
            grows: true,
            margined: container.class != Class::Area,
            wraps: container.multi_line,
        };
        let Some(at) = self.open(&object, parent)? else {
            return Ok(());
        };
        // Page 268: an area always lays out positioned; an exclusion group takes its parent's
        // strategy, and its parent is positioned, or this container would not be being placed.
        let strategy = match container.class {
            Class::Area | Class::ExclGroup => &Strategy::Positioned,
            _ => &container.box_model.strategy,
        };
        match strategy {
            Strategy::Positioned => self.lay_members(form, at)?,
            Strategy::Flowed(_) => self.decline(
                form,
                "lays its content out flowed (page 279), which this layout does not place yet",
            ),
        }
        self.close(&object, at);
        Ok(())
    }

    /// What a field's content is by its `ui` (Appendix B, pages 1512–1517): the button's size
    /// for a check box or radio button, nothing for a button, and otherwise its value displayed
    /// as text — the display item of a choice list, through the output picture where it states
    /// one (page 164, Rule 3). A content this layout does not measure is declined by name.
    fn field_content(
        &mut self,
        at: usize,
        container: &Container,
        value: Option<&str>,
        items: Option<&BoundItems>,
    ) -> Content {
        let ui = container.ui.as_ref().map(|(ui, _)| ui.as_str());
        let declined = |what: &'static str| (label(container), what);
        let decline = match ui {
            Some("checkButton") => {
                // not a repair: `checkButton` without a `checkButton` property cannot be, since
                //   the ui names the element it read it from; page 650's default size stands.
                let button = container
                    .check_button
                    .unwrap_or(crate::template::CheckButton {
                        size: 10.0,
                        margin: Margin::default(),
                    });
                let margin = button.margin;
                return Content::Box(
                    button.size + margin.left + margin.right,
                    button.size + margin.top + margin.bottom,
                );
            }
            Some("button") => return Content::Nothing,
            Some("imageEdit") => declined(
                "holds an image, whose size Appendix B (page 1516) makes its content and this \
                 layout does not read yet",
            ),
            Some("barcode") => declined(
                "holds a barcode, whose size page 1512 sets by its symbology, which this layout \
                 does not read yet",
            ),
            Some("signature") => declined(
                "holds a signature, whose content page 1517 leaves to the implementation and this \
                 layout does not lay out",
            ),
            Some("passwordEdit") => declined(
                "holds a password, whose size page 1516 leaves to the implementation and whose \
                 value is never shown, so it is not laid out",
            ),
            None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList")
                if container.rich =>
            {
                declined(
                    "holds rich text (exData, page 708), whose markup this layout does not read \
                     yet",
                )
            }
            None | Some("textEdit" | "numericEdit" | "dateTimeEdit" | "choiceList") => {
                return value
                    .filter(|value| !value.is_empty())
                    .map_or(Content::Nothing, |value| {
                        Content::Text(self.displayed(at, container, items, ui, value))
                    });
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
    /// (page 758), from the items step 5's `bindItems` made where it made some (page 212), then the output picture's formatting where the field states one (page 164,
    /// Rule 3). Page 527: a value the picture cannot write is shown as it is.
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
            return shown.to_owned();
        };
        // not a repair: a field with no `ui` leaves the hint to its value type alone (page 1157).
        let hint = crate::datasets::value_hint(container, ui.unwrap_or_default());
        let locale = self.locales.prevailing(self.template.locale(at));
        match crate::picture::format(picture, hint, &locale, self.locales, shown) {
            Ok(Some(formatted)) => formatted,
            // not a repair: page 527, a value the picture clause does not match is shown as it is.
            Ok(None) => shown.to_owned(),
            Err(_) => {
                self.layout.declined.push(Remark {
                    object: label(container),
                    what: "states a format picture this reader does not read, so its value is \
                           shown unformatted",
                });
                shown.to_owned()
            }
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
        let sized = draw.box_model.w.is_some() && draw.box_model.h.is_some();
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
            Fixed::Rich => (
                Content::Nothing,
                false,
                Some(
                    "holds rich text (exData, page 708), whose markup this layout does not read \
                     yet",
                ),
            ),
            // Page 1513: an image grows to its content, whose size this layout does not read; a
            // draw that fixes both its sizes is placed at them.
            Fixed::Image => (
                Content::Nothing,
                false,
                (!sized).then_some(
                    "holds an image and states no size, and page 1513 sizes it to the image, \
                     which this layout does not read yet",
                ),
            ),
            // Page 276: a figure does not grow; its minimum stands for an absent size.
            Fixed::Figure(_) => (Content::Nothing, false, None),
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
        let object = Object {
            source: Source::Draw(index),
            name,
            box_model: &draw.box_model,
            font: &font,
            presence: draw.presence,
            content,
            para: &draw.para,
            caption: draw.caption.as_ref(),
            grows,
            margined: true,
            wraps: true,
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
                what: "receives this property from its data by setProperty (XFA 3.3 page 211),                        which this layout does not apply yet",
            });
        }
    }

    /// Adds `object`'s node under `parent`, its size and position not yet known; `None` where its
    /// presence keeps it out of layout (page 732).
    fn open(&mut self, object: &Object<'_>, parent: usize) -> Result<Option<usize>, LayoutError> {
        if matches!(object.presence, Presence::Hidden | Presence::Inactive) {
            return Ok(None);
        }
        self.push(Node {
            source: object.source,
            parent: Some(parent),
            extent: Rect::default(),
            content: Rect::default(),
            visible: object.presence == Presence::Visible,
            text: Vec::new(),
        })
        .map(Some)
    }

    /// Sizes and places the node `at` of `object` once its members are laid out: its content's
    /// natural size, its fixed or growable extent, its anchor, its margins and its text, every
    /// rectangle relative to its parent's nominal content region until `finish_page`.
    fn close(&mut self, object: &Object<'_>, at: usize) {
        let box_model = object.box_model;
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
        let limit = widest.filter(|_| object.wraps).map(|w| match &caption {
            Some(caption) if caption.across => w - caption.size,
            _ => w,
        });
        let block = match &object.content {
            Content::Text(text) => self.measure(object, text, object.font, object.para, limit),
            Content::Box(..) | Content::Nothing => None,
        };
        let (content_w, content_h) = match (&object.content, &block) {
            (Content::Box(w, h), _) => (*w, *h),
            (_, Some(block)) => (block.width, block.height),
            _ => (0.0, 0.0),
        };
        // Pages 264 and 277: a positioned container's content is what its members' nominal
        // extents fill, from its content region's top-left corner.
        // not a repair: `push` gave the node `at` its reach as it opened it, so the default is
        //   never taken.
        let (members_w, members_h) = self.reach.get(at).copied().unwrap_or_default();
        let (content_w, content_h) = (content_w.max(members_w), content_h.max(members_h));
        // Appendix B (pages 1513–1517): the natural size is the content, the caption and the
        // margins; page 643 puts a caption beside the content or above or below it.
        let (natural_w, natural_h) = match &caption {
            Some(caption) if caption.across => {
                (content_w + caption.size, content_h.max(caption.natural.1))
            }
            Some(caption) => (content_w.max(caption.natural.0), content_h + caption.size),
            None => (content_w, content_h),
        };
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
        let mut text = Vec::new();
        if let Some(caption) = caption
            && let Some(block) = caption.block
            && caption.drawn
        {
            let region = inset(caption_region, caption.margin);
            text.extend(self.set(block, region, caption.font, caption.para));
        }
        if let Some(block) = block {
            text.extend(self.set(block, usable, object.font, object.para));
        }
        // Members were placed relative to this node's content region; they move with it in
        // `finish_page`, which adds each parent's content origin to its children.
        let parent = self.nodes.get_mut(at).and_then(|node| {
            node.extent = extent;
            node.content = content;
            node.text = text;
            node.parent
        });
        if let Some((right, bottom)) = parent.and_then(|parent| self.reach.get_mut(parent)) {
            *right = right.max(extent.right());
            *bottom = bottom.max(extent.bottom());
        }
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
    ) -> Option<Block> {
        if text.is_empty() {
            return None;
        }
        let unset = [
            (para.h_align == HAlign::Radix).then_some(
                "aligns its text on the radix (page 60), which this layout does not set yet",
            ),
            text.contains('\t')
                .then_some("holds a tab, whose stops (page 61) this layout does not set yet"),
        ];
        for what in unset.into_iter().flatten() {
            self.declined(object, what);
        }
        let room = limit.map(|limit| limit - para.margin_left - para.margin_right);
        let mut lines = Vec::new();
        let mut paragraphs = 0.0;
        let mut unread_breaks = false;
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
                let broken = match room {
                    Some(room) => {
                        let first_room = if first { room - para.text_indent } else { room };
                        text::break_record(self.metrics, font, record, first_room, room)
                    }
                    None => vec![record],
                };
                unread_breaks |= broken.len() > 1 && text::unread_break_class(record).is_some();
                for line in broken {
                    let advance = self.metrics.advance(font, line);
                    let units = line.trim_end_matches(text::breaks_after);
                    let reach = if units.len() == line.len() {
                        advance
                    } else {
                        self.metrics.advance(font, units)
                    };
                    lines.push(Line {
                        text: line.to_owned(),
                        advance,
                        reach,
                        first: lines.len() == start,
                        last: false,
                    });
                }
            }
            if let Some(line) = lines.last_mut() {
                line.last = true;
            }
        }
        if unread_breaks {
            self.declined(
                object,
                "breaks a line only after white space (page 56), and holds a character whose \
                 own UAX #14 break opportunities this layout does not take",
            );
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
        Some(Block {
            width: widest + para.margin_left + para.margin_right,
            height: count * line_height + (paragraphs - 1.0) * between,
            lines,
            metrics,
            line_height,
            between,
        })
    }

    /// `block` set in `region` by `para` (pages 58–61): `vAlign` places the block in the
    /// region's height; each line lies between the paragraph's indents, a paragraph's first
    /// line `textIndent` further in, and `hAlign` places it there by its units — `left`,
    /// `right` and `center` (page 59), `justifyAll` spread to fill it (page 59) and `justify`
    /// the same but for a paragraph's last line, which sets left (page 60). A line's baseline
    /// lies its font's descent above the bottom of its line height, so that a `lineHeight`
    /// greater than the font's adds its space above the glyphs (ADR 7581).
    fn set(&self, block: Block, region: Rect, font: &Font, para: &Para) -> Vec<TextRun> {
        let mut y = match para.v_align {
            VAlign::Top => region.y,
            VAlign::Middle => region.y + (region.h - block.height) / 2.0,
            VAlign::Bottom => region.bottom() - block.height,
        };
        let mut runs = Vec::with_capacity(block.lines.len());
        for (at, line) in block.lines.into_iter().enumerate() {
            if line.first && at > 0 {
                y += block.between;
            }
            let indent = if line.first { para.text_indent } else { 0.0 };
            let left = region.x + para.margin_left + indent;
            let right = region.right() - para.margin_right;
            let baseline = y + block.line_height - block.metrics.descent;
            y += block.line_height;
            let spread = match para.h_align {
                HAlign::JustifyAll => true,
                HAlign::Justify => !line.last,
                HAlign::Left | HAlign::Center | HAlign::Right | HAlign::Radix => false,
            };
            if spread && let Some(spread) = self.spread(&line.text, font, left, right, baseline) {
                runs.extend(spread);
                continue;
            }
            let x = match para.h_align {
                HAlign::Right => right - line.reach,
                HAlign::Center => left + (right - left - line.reach) / 2.0,
                HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => left,
            };
            runs.push(TextRun {
                text: line.text,
                font: font.clone(),
                x,
                baseline,
                advance: line.advance,
            });
        }
        runs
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
        let mut runs = Vec::with_capacity(measured.len());
        for (word, spaces, advance) in measured {
            runs.push(TextRun {
                text: word.to_owned(),
                font: font.clone(),
                x,
                baseline,
                advance,
            });
            x += advance + spaces * blank;
        }
        Some(runs)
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
    /// may be no wider than `widest` across its content region. An `inline` caption, and a
    /// caption content this layout does not set, are declined by name.
    fn caption<'o>(&mut self, object: &Object<'o>, widest: Option<f64>) -> Option<Captioned<'o>> {
        let caption = object.caption?;
        if matches!(caption.presence, Presence::Hidden | Presence::Inactive) {
            return None;
        }
        if caption.placement == Placement::Inline {
            self.layout.declined.push(Remark {
                object: object.name.clone(),
                what: "places its caption inline (page 643), which this layout does not set yet",
            });
            return None;
        }
        let block = match &caption.content {
            Fixed::Text(text) | Fixed::Typed(_, text) => {
                // Page 644: a caption beside the content is as wide as its `reserve`, and one
                // above or below it as wide as the content region; page 56 wraps its text there.
                let region = if matches!(caption.placement, Placement::Left | Placement::Right) {
                    caption.reserve
                } else {
                    widest
                };
                let limit = region.map(|w| w - caption.margin.left - caption.margin.right);
                self.measure(object, text, &caption.font, &caption.para, limit)
            }
            Fixed::Empty => None,
            Fixed::Rich | Fixed::Image | Fixed::Figure(_) | Fixed::Unknown(_) => {
                self.layout.declined.push(Remark {
                    object: object.name.clone(),
                    what: "holds a caption whose content is not text, which this layout does not \
                           set yet",
                });
                None
            }
        };
        let margin = caption.margin;
        let (text_w, text_h) = block.as_ref().map_or((0.0, 0.0), |b| (b.width, b.height));
        let natural = (
            text_w + margin.left + margin.right,
            text_h + margin.top + margin.bottom,
        );
        let across = matches!(caption.placement, Placement::Left | Placement::Right);
        // Page 644: `reserve` is the region's width beside the content or its height above or
        // below it; where it is absent the region is just large enough for the caption.
        let size = caption
            .reserve
            // not a repair: page 644, an absent reserve makes the region just large
            //   enough for the caption.
            .unwrap_or(if across { natural.0 } else { natural.1 });
        Some(Captioned {
            placement: caption.placement,
            across,
            size,
            natural,
            block,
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

    /// Ends the page: every node's rectangles and text moved from its parent's content region
    /// to the page, parents first, and the page added to the layout.
    fn finish_page(&mut self) {
        let mut nodes = std::mem::take(&mut self.nodes);
        self.reach.clear();
        for at in 0..nodes.len() {
            let Some(origin) = nodes[at]
                .parent
                .and_then(|parent| nodes.get(parent))
                .map(|parent| (parent.content.x, parent.content.y))
            else {
                continue;
            };
            let node = &mut nodes[at];
            node.extent.x += origin.0;
            node.extent.y += origin.1;
            node.content.x += origin.0;
            node.content.y += origin.1;
            for run in &mut node.text {
                run.x += origin.0;
                run.baseline += origin.1;
            }
        }
        self.layout.pages.push(Page { nodes });
    }

    /// Adds `node` to the page being built, within the budget.
    fn push(&mut self, node: Node) -> Result<usize, LayoutError> {
        if self.placed >= self.budget {
            return Err(LayoutError::TooLarge);
        }
        // Below the budget, so it cannot overflow.
        self.placed = self.placed.saturating_add(1);
        let at = self.nodes.len();
        self.nodes.push(node);
        self.reach.push((0.0, 0.0));
        Ok(at)
    }

    /// The Form DOM children of `form`, in order.
    fn form_children(&self, form: usize) -> impl Iterator<Item = usize> + '_ {
        self.form
            .get(form)
            .map_or_default(|node| node.children.as_slice())
            .iter()
            .copied()
    }

    /// The template class of the Form DOM node `form`.
    fn class_of(&self, form: usize) -> Option<Class> {
        let node = self.form.get(form)?;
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

/// A caption laid out against its object (page 643).
struct Captioned<'a> {
    placement: Placement,
    /// Whether it lies beside the content, left or right, and so takes width.
    across: bool,
    /// Its region's width beside the content, or its height above or below it.
    size: f64,
    /// Its own natural width and height, its margins included.
    natural: (f64, f64),
    block: Option<Block>,
    font: &'a Font,
    para: &'a Para,
    margin: Margin,
    /// Whether it is drawn: an `invisible` caption takes its region and is not (page 732).
    drawn: bool,
}

impl Captioned<'_> {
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
/// document order, and the copies not applied: every other target but `value`, and a size that is
/// not a positive measurement (page 743).
fn copied_font<'p>(font: &Font, properties: &'p [Property]) -> (Font, Vec<&'p Property>) {
    let mut font = font.clone();
    let mut unapplied = Vec::new();
    for property in properties {
        match property.target.as_str() {
            "font.typeface" if !property.value.trim().is_empty() => {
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

/// A container's name, or its class where it has none (page 96's `#class`).
fn label(container: &Container) -> String {
    // not a repair: a remark's label for a nameless container is its class, as page 96's `#class`
    //   names it; no value is read.
    container
        .name
        .clone()
        .unwrap_or_else(|| container.class.name().to_owned())
}

#[cfg(test)]
mod tests;

mod text;
