//! What the template says about where its objects go: each container's box model, its font, and
//! the objects the layout places that are not containers of the merge — the `draw`s and the
//! `contentArea`s — read so that the layout processor ([`crate::layout`]) can run without the
//! packet's tree, which the template's reading drops (ADR 4107).
//!
//! Every length is held in points, one seventy-second of an inch (XFA 3.3 page 37), from the top
//! left, x to the right and y down (page 266). What is read, with its page:
//!
//! - a measurement: an optional sign, a number and an optional unit of `in`, `cm`, `mm` or `pt`,
//!   inches where none is written (pages 36–37);
//! - `x` and `y`, zero where absent (page 266), and `anchorType`, the point of the nominal extent
//!   they place, top left where absent (pages 267 and 728);
//! - `w` and `h`, which fix a size, and `minW`, `maxW`, `minH` and `maxH`, which bound a growable
//!   one: an absent or empty `w` or `h` leaves the axis growable (page 730), a `max` of zero is no
//!   limit (pages 277 and 731), and `-1` for any of them is undefined (page 276), so it and any
//!   other negative size is read as absent and noted;
//! - the `margin` element's four insets, zero where absent (page 776), which make the nominal
//!   content region (page 50);
//! - a subform's `layout`, `position` where absent (page 268);
//! - the `font` element's `typeface`, `size`, `weight` and `posture`, Courier at ten points where
//!   absent (page 743).

use crate::xml::{Element, Tree};

use super::{Noted, Presence, note};
use crate::rich_text::style::{Linear, TabStop, tab_stops};

/// Points in an inch (XFA 3.3 page 37: a point is exactly 1/72 inch).
const POINTS_PER_INCH: f64 = 72.0;
/// Points in a centimetre (page 37: an inch is exactly 2.54 centimetres).
const POINTS_PER_CM: f64 = POINTS_PER_INCH / 2.54;

/// The point of an object's nominal extent that its `x` and `y` place (pages 267 and 728).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// `topLeft`, the default.
    #[default]
    TopLeft,
    /// `topCenter`: the middle of the top edge.
    TopCenter,
    /// `topRight`.
    TopRight,
    /// `middleLeft`: the middle of the left edge.
    MiddleLeft,
    /// `middleCenter`: the centre.
    MiddleCenter,
    /// `middleRight`: the middle of the right edge.
    MiddleRight,
    /// `bottomLeft`.
    BottomLeft,
    /// `bottomCenter`: the middle of the bottom edge.
    BottomCenter,
    /// `bottomRight`.
    BottomRight,
}

impl Anchor {
    /// Reads `anchorType`; a value page 728 does not list is the default, and noted.
    fn of(value: Option<&str>, noted: &mut Vec<Noted>) -> Self {
        let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
            return Self::TopLeft;
        };
        match value {
            "topLeft" => Self::TopLeft,
            "topCenter" => Self::TopCenter,
            "topRight" => Self::TopRight,
            "middleLeft" => Self::MiddleLeft,
            "middleCenter" => Self::MiddleCenter,
            "middleRight" => Self::MiddleRight,
            "bottomLeft" => Self::BottomLeft,
            "bottomCenter" => Self::BottomCenter,
            "bottomRight" => Self::BottomRight,
            _ => {
                note(noted, Noted::AttributeUnusable);
                Self::TopLeft
            }
        }
    }

    /// How far the anchor lies across the extent from its left edge and down from its top, each
    /// as a fraction of the width and of the height.
    #[must_use]
    pub fn fractions(self) -> (f64, f64) {
        let across = match self {
            Self::TopLeft | Self::MiddleLeft | Self::BottomLeft => 0.0,
            Self::TopCenter | Self::MiddleCenter | Self::BottomCenter => 0.5,
            Self::TopRight | Self::MiddleRight | Self::BottomRight => 1.0,
        };
        let down = match self {
            Self::TopLeft | Self::TopCenter | Self::TopRight => 0.0,
            Self::MiddleLeft | Self::MiddleCenter | Self::MiddleRight => 0.5,
            Self::BottomLeft | Self::BottomCenter | Self::BottomRight => 1.0,
        };
        (across, down)
    }
}

/// The insets of a `margin` element (page 776), in points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Margin {
    /// `topInset`.
    pub top: f64,
    /// `leftInset`.
    pub left: f64,
    /// `bottomInset`.
    pub bottom: f64,
    /// `rightInset`.
    pub right: f64,
}

/// How a container lays out what it holds: a subform's `layout` (page 268).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Strategy {
    /// `position`, the default: each object placed by its own `x`, `y` and anchor.
    #[default]
    Positioned,
    /// A flowing strategy — `tb`, `lr-tb`, `rl-tb`, `table`, `row` or `rl-row` — by its value.
    Flowed(String),
}

/// A container's box model as the template states it (pages 49–51 and 264–268), in points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoxModel {
    /// `x`: the anchor's distance right of the parent's nominal content region's left edge.
    pub x: f64,
    /// `y`: the anchor's distance below the parent's nominal content region's top edge.
    pub y: f64,
    /// `w`, where it fixes the width.
    pub w: Option<f64>,
    /// `h`, where it fixes the height.
    pub h: Option<f64>,
    /// `minW`, zero where absent.
    pub min_w: f64,
    /// `maxW`, where it limits the width; zero and absence are no limit.
    pub max_w: Option<f64>,
    /// `minH`, zero where absent.
    pub min_h: f64,
    /// `maxH`, where it limits the height.
    pub max_h: Option<f64>,
    /// `anchorType`.
    pub anchor: Anchor,
    /// The `margin` element's insets.
    pub margin: Margin,
    /// The `layout` attribute.
    pub strategy: Strategy,
    /// Whether the element states a `layout` attribute at all: an exclusion group that states
    /// none takes its parent's strategy (pages 268 and 280).
    pub layout_stated: bool,
    /// The element's own `hAlign` attribute, where it states one: how it is aligned within a
    /// flowed parent (page 845), the default depending on the parent's direction (page 282).
    pub h_align: Option<HAlign>,
    /// `rotate`, in degrees counterclockwise, zero where absent (page 732).
    pub rotate: f64,
    /// `colSpan`, where it states one: how many columns of a table the object spans as a cell of
    /// a row, `-1` every column that remains (pages 330, 606, 681, 729 and 844); page 330 makes an
    /// absent one one.
    pub col_span: Option<i64>,
    /// `columnWidths`: a table's column widths in order, `None` for a `-1`, which fits the column
    /// to its widest cell (pages 327 and 844); empty where absent.
    pub column_widths: Vec<Option<f64>>,
    /// Its `border`, where it states one (pages 38 and 629).
    pub border: Option<super::Border>,
}

impl BoxModel {
    /// Reads the box model of the element at `at`.
    pub(crate) fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        // `sized` is false for `x` and `y`, which page 268 lets be negative (a forbidden condition
        // with an unspecified result, read as written), and true for the sizes, which no negative
        // value means anything for: page 276 makes -1 undefined, and a smaller one is no length.
        let mut length = |name: &str, sized: bool| -> Option<f64> {
            let value = element.attribute(name)?.trim();
            if value.is_empty() {
                // not a repair: page 730 reads an empty `w` or `h` as an absent one.
                return None;
            }
            let read = measurement(value).filter(|&points| !sized || points >= 0.0);
            if read.is_none() {
                note(noted, Noted::AttributeUnusable);
            }
            read
        };
        // not a repair: pages 266 and 733 give an absent `x` or `y` the value zero, page 731 an
        //   absent minimum zero; an unusable value is noted in `length`.
        let x = length("x", false).unwrap_or_default();
        let y = length("y", false).unwrap_or_default();
        let w = length("w", true);
        let h = length("h", true);
        // not a repair: as above, an absent minimum is zero (page 731).
        let min_w = length("minW", true).unwrap_or_default();
        // Pages 277 and 731: a maximum of zero states no limit, like an absent one.
        let max_w = length("maxW", true).filter(|&max| max != 0.0);
        // not a repair: as above.
        let min_h = length("minH", true).unwrap_or_default();
        let max_h = length("maxH", true).filter(|&max| max != 0.0);
        let anchor = Anchor::of(element.attribute("anchorType"), noted);
        let margin = margin_of(tree, at, noted);
        let stated = element.attribute("layout").map(str::trim);
        let strategy = match stated {
            None | Some("" | "position") => Strategy::Positioned,
            Some(flowed) => Strategy::Flowed(flowed.to_owned()),
        };
        let h_align = match element.attribute("hAlign").map(str::trim) {
            None | Some("") => None,
            Some("left") => Some(HAlign::Left),
            Some("center") => Some(HAlign::Center),
            Some("right") => Some(HAlign::Right),
            Some("justify") => Some(HAlign::Justify),
            Some("justifyAll") => Some(HAlign::JustifyAll),
            Some("radix") => Some(HAlign::Radix),
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                None
            }
        };
        // not a repair: page 732 gives an absent `rotate` zero; an unusable one is noted.
        let rotate = match element.attribute("rotate").map(str::trim) {
            None | Some("") => 0.0,
            Some(value) => value.parse::<f64>().unwrap_or_else(|_| {
                note(noted, Noted::AttributeUnusable);
                0.0
            }),
        };
        // Page 330: `colSpan` is a positive integer or `-1`; zero, which page 330 forbids, and
        // anything else unusable is noted and read as absent.
        let col_span = match element.attribute("colSpan").map(str::trim) {
            None | Some("") => None,
            Some(value) => match value.parse::<i64>() {
                Ok(span) if span > 0 || span == -1 => Some(span),
                _ => {
                    note(noted, Noted::AttributeUnusable);
                    None
                }
            },
        };
        // Page 844: space-separated tokens, each a measurement or `-1`; one that is neither is
        // noted and read as `-1`, the width page 327 gives a column the list does not state.
        let column_widths = element.attribute("columnWidths").map_or_default(|list| {
            list.split_whitespace()
                .map(|token| {
                    if token == "-1" {
                        return None;
                    }
                    let width = measurement(token).filter(|&points| points >= 0.0);
                    if width.is_none() {
                        note(noted, Noted::AttributeUnusable);
                    }
                    width
                })
                .collect()
        });
        Self {
            x,
            y,
            w,
            h,
            min_w,
            max_w,
            min_h,
            max_h,
            anchor,
            margin,
            strategy,
            layout_stated: stated.is_some_and(|value| !value.is_empty()),
            h_align,
            rotate,
            col_span,
            column_widths,
            border: super::Border::read(tree, at, noted),
        }
    }
}

/// The longest `typeface` kept, in bytes. XFA 3.3 states no limit; a face's own name tables hold
/// far shorter ones, and every run of the text carries its font to the host, so that a name is held
/// once for each line it sets (principle 3, ADR 9891).
pub(crate) const MAX_TYPEFACE: usize = 256;

/// The font a `draw` or a `field` sets its text in (pages 741–743), as the template names it:
/// which face that is, and its metrics, are the host's (A1607).
///
/// Every property page 741 lists is read. What the host does with each: `typeface`, `size`,
/// `weight`, `posture` and `fill` choose and colour the face; `fontHorizontalScale`,
/// `fontVerticalScale`, `letterSpacing` and `baselineShift` are applied to the glyphs as the host
/// measures and draws them (ADR 8405), and `kerningMode` kerns them by the face's pairs, the host
/// saying why where it does not (`layout::TextMetrics::unkerned`, ADR 8445). The `underline`,
/// `lineThrough` and `overline` lines go with each run the font sets
/// ([`crate::layout::TextRun::decoration`]), and the host draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// `typeface`: Courier where absent (page 743).
    pub typeface: String,
    /// `size` in points: ten where absent (page 743), "before any horizontal or vertical scaling"
    /// (page 57).
    pub size: f64,
    /// Whether `weight` is `bold`.
    pub bold: bool,
    /// Whether `posture` is `italic`.
    pub italic: bool,
    /// The colour of its `fill`, red, green and blue from 0 to 255: solid black where the font
    /// states no `fill` (page 734).
    pub colour: [u8; 3],
    /// The room added after each grapheme cluster: `letterSpacing` (page 742), or rich text's
    /// `letter-spacing` (page 1204); no room where nothing states one.
    pub letter_spacing: LetterSpacing,
    /// The factor glyphs are widened by: `fontHorizontalScale` (page 741), or rich text's
    /// `xfa-font-horizontal-scale` (page 1202); one where nothing states one.
    pub horizontal_scale: f64,
    /// The factor glyphs are heightened by: `fontVerticalScale` (page 742), or rich text's
    /// `xfa-font-vertical-scale` (page 1202); one where nothing states one.
    pub vertical_scale: f64,
    /// How far, in points, the glyphs are raised above the baseline, negative to lower them:
    /// `baselineShift` (page 741), or rich text's `vertical-align`; nought where nothing states
    /// one.
    pub baseline_shift: f64,
    /// Whether `kerningMode` is `pair` (page 742), or rich text's `kerning-mode` (page 1203): the
    /// glyphs are kerned by the pairs their face states, or the layout declines the text by the
    /// reason the host gives for not kerning it.
    pub pair_kerning: bool,
    /// The lines drawn with the text: `underline`, `lineThrough` and `overline`, each with its
    /// period (pages 742 to 744).
    pub decoration: Decoration,
}

/// The lines drawn with a run of text: a `font`'s (pages 57 and 58), or chapter 27's
/// `text-decoration` (page 1208: "Underlining is rendered on the baseline in the same color as the
/// associated text."). Neither states a line's offset or thickness, and the host that draws the run
/// chooses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Decoration {
    /// The line under the text.
    pub underline: Line,
    /// The line through it.
    pub line_through: Line,
    /// The line over it.
    pub overline: Line,
}

impl Decoration {
    /// Whether nothing is drawn.
    #[must_use]
    pub fn is_none(&self) -> bool {
        [self.underline, self.line_through, self.overline]
            .iter()
            .all(|line| line.count == 0)
    }

    /// Those of its lines that are `all`'s rather than `word`'s: what crosses a word break.
    #[must_use]
    pub fn unbroken(self) -> Self {
        let unbroken = |line: Line| if line.by_word { Line::default() } else { line };
        Self {
            underline: unbroken(self.underline),
            line_through: unbroken(self.line_through),
            overline: unbroken(self.overline),
        }
    }
}

/// One of a font's decorations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Line {
    /// How many lines: none, one or two.
    pub count: u8,
    /// Whether its period is `word`, "interrupted at word breaks", rather than `all`, which "extends
    /// across" them (page 744).
    pub by_word: bool,
}

/// `letterSpacing`'s relative measurement (pages 37 and 742), resolved as far as the template can:
/// a length, an `em` already multiplied by the font's size, or a share of a space's width, which
/// only the host that holds the face knows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LetterSpacing {
    /// A length in points.
    Points(f64),
    /// A share of "the width of a space (U+0020) in the current font" (page 37): `0.5` for `50%`.
    OfSpace(f64),
}

impl Default for Font {
    fn default() -> Self {
        Self {
            typeface: "Courier".to_owned(),
            size: 10.0,
            bold: false,
            italic: false,
            colour: [0, 0, 0],
            letter_spacing: LetterSpacing::Points(0.0),
            horizontal_scale: 1.0,
            vertical_scale: 1.0,
            baseline_shift: 0.0,
            pair_kerning: false,
            decoration: Decoration::default(),
        }
    }
}

impl Font {
    /// Reads the `font` element under `at`, or the defaults where it has none.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Self {
        let Some(font) = tree.child(at, "font").and_then(|font| tree.get(font)) else {
            return Self::default();
        };
        let default = Self::default();
        let size = match font.attribute("size").map(str::trim) {
            None | Some("") => default.size,
            Some(size) => measurement(size)
                .filter(|&size| size > 0.0)
                .unwrap_or_else(|| {
                    note(noted, Noted::AttributeUnusable);
                    default.size
                }),
        };
        let mut stated = |name: &str, read: &dyn Fn(&str) -> Option<f64>, absent: f64| match font
            .attribute(name)
            .map(str::trim)
        {
            None | Some("") => absent,
            Some(value) => read(value).unwrap_or_else(|| {
                note(noted, Noted::AttributeUnusable);
                absent
            }),
        };
        let horizontal_scale = stated("fontHorizontalScale", &scale, 1.0);
        let vertical_scale = stated("fontVerticalScale", &scale, 1.0);
        let baseline_shift = stated("baselineShift", &measurement, 0.0);
        let letter_spacing = match font.attribute("letterSpacing").map(str::trim) {
            None | Some("") => default.letter_spacing,
            Some(value) => relative_measurement(value, size).unwrap_or_else(|| {
                note(noted, Noted::AttributeUnusable);
                default.letter_spacing
            }),
        };
        let pair_kerning = match font.attribute("kerningMode").map(str::trim) {
            None | Some("" | "none") => false,
            Some("pair") => true,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                false
            }
        };
        let mut line = |name: &str, period: &str| {
            let count = match font.attribute(name).map(str::trim) {
                None | Some("" | "0") => 0,
                Some("1") => 1,
                Some("2") => 2,
                Some(_) => {
                    note(noted, Noted::AttributeUnusable);
                    0
                }
            };
            let by_word = match font.attribute(period).map(str::trim) {
                None | Some("" | "all") => false,
                Some("word") => true,
                Some(_) => {
                    note(noted, Noted::AttributeUnusable);
                    false
                }
            };
            Line { count, by_word }
        };
        let decoration = Decoration {
            underline: line("underline", "underlinePeriod"),
            line_through: line("lineThrough", "lineThroughPeriod"),
            overline: line("overline", "overlinePeriod"),
        };
        let typeface = match font.attribute("typeface").map(str::trim) {
            None | Some("") => default.typeface,
            Some(typeface) if typeface.len() > MAX_TYPEFACE => {
                note(noted, Noted::AttributeUnusable);
                default.typeface
            }
            Some(typeface) => typeface.to_owned(),
        };
        Self {
            typeface,
            size,
            bold: font.attribute("weight").map(str::trim) == Some("bold"),
            italic: font.attribute("posture").map(str::trim) == Some("italic"),
            colour: Self::colour(tree, tree.child(at, "font"), noted),
            letter_spacing,
            horizontal_scale,
            vertical_scale,
            baseline_shift,
            pair_kerning,
            decoration,
        }
    }

    /// The colour of the `fill` under the `font` at `font`. Page 734: "In the absence of a fill
    /// element the object is drawn without any fill, except for text which is drawn with a solid
    /// black fill", and "If a fill element is provided but it has no child color element the
    /// color defaults to white". The `color`'s `value` is page 656's comma separated components,
    /// `r,g,b` in sRGB, the only colour space page 655 allows.
    ///
    /// **A choice where the reference states nothing**: a `color` whose `value` is absent or does
    /// not read as three integers of 0 to 255 is noted, and the text keeps the black page 734
    /// gives text with no `fill`. The fill's type (`solid`, `linear`, …) is the drawing slice's
    /// (`doc/todo/78` section 4b); its first colour is the one read here.
    fn colour(tree: &Tree, font: Option<usize>, noted: &mut Vec<Noted>) -> [u8; 3] {
        const BLACK: [u8; 3] = [0, 0, 0];
        let Some(fill) = font.and_then(|font| tree.child(font, "fill")) else {
            return BLACK;
        };
        let Some(color) = tree.child(fill, "color").and_then(|color| tree.get(color)) else {
            return [255, 255, 255];
        };
        let components: Option<Vec<u8>> = color.attribute("value").and_then(|value| {
            value
                .split(',')
                .map(|component| component.trim().parse::<u8>().ok())
                .collect()
        });
        if let Some(&[red, green, blue]) = components.as_deref() {
            [red, green, blue]
        } else {
            note(noted, Noted::AttributeUnusable);
            BLACK
        }
    }
}

/// A `pageArea`'s `medium`: the size of the page it describes (pages 780–781), in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Medium {
    /// The page's width: its `short` edge in `portrait`, its `long` edge in `landscape`.
    pub width: f64,
    /// The page's height: the other edge.
    pub height: f64,
}

impl Medium {
    /// Reads the `medium` under the `pageArea` at `at`, where it states a size.
    ///
    /// Page 780: `long` and `short` are the medium's two edges, each `0in` by default, and
    /// `orientation` "portrait" places "the short edge at the top" and "landscape" "the long
    /// edge at the top". A medium whose edges are both zero states no size: `stock` names "a
    /// standard paper size", but only as "the key used to find the appropriate section in the
    /// XDC file" (page 781), a file the resource does not carry, so no size is read from it and
    /// the layout says so by name.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let medium = tree
            .child(at, "medium")
            .and_then(|medium| tree.get(medium))?;
        let mut edge = |name: &str| match medium.attribute(name).map(str::trim) {
            // not a repair: page 780 gives each absent edge `0in`.
            None | Some("") => 0.0,
            Some(value) => measurement(value)
                .filter(|&points| points >= 0.0)
                .unwrap_or_else(|| {
                    note(noted, Noted::AttributeUnusable);
                    0.0
                }),
        };
        let (short, long) = (edge("short"), edge("long"));
        if short == 0.0 && long == 0.0 {
            return None;
        }
        let landscape = medium.attribute("orientation").map(str::trim) == Some("landscape");
        Some(if landscape {
            Self {
                width: long,
                height: short,
            }
        } else {
            Self {
                width: short,
                height: long,
            }
        })
    }
}

/// What a `draw`'s `value` holds (page 29's fixed content), by the content elements the `value`
/// element's grammar lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fixed {
    /// No `value`, or one holding nothing.
    Empty,
    /// A `text` element's content, or an `exData` whose `contentType` is `text/plain` (page 708).
    Text(String),
    /// A typed value — `integer`, `decimal`, `float`, `date`, `time`, `dateTime` or `boolean` —
    /// by its element's name and its content, displayed as text like a `text` (Appendix B page
    /// 1514's draw containing text).
    Typed(String, String),
    /// An `exData` of markup (page 708): rich text, as its packet writes it (pages 217 and 220),
    /// empty where the `exData` holds nothing.
    Rich(String),
    /// An `image` (pages 750 and 1513).
    Image,
    /// A geometric figure — `arc`, `line` or `rectangle` (page 1513) — by its name.
    Figure(String),
    /// An element the `value` grammar does not list, by its name.
    Unknown(String),
}

impl Fixed {
    /// Reads the content element `content` of a `value`, the element at `at` of `tree`.
    fn of(tree: &Tree, at: usize, content: &Element) -> Self {
        match content.local.as_str() {
            "text" => Self::Text(content.text.clone()),
            "integer" | "decimal" | "float" | "date" | "time" | "dateTime" | "boolean" => {
                Self::Typed(content.local.to_string(), content.text.clone())
            }
            "exData" if content.attribute("contentType").map(str::trim) == Some("text/plain") => {
                Self::Text(content.text.clone())
            }
            // not a repair: an `exData` with no content holds no markup, which is no text.
            "exData" => Self::Rich(tree.markup(at).unwrap_or_default().to_owned()),
            "image" => Self::Image,
            "arc" | "line" | "rectangle" => Self::Figure(content.local.to_string()),
            other => Self::Unknown(other.to_owned()),
        }
    }
}

/// Where a caption lies against its object's content (page 643).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    /// `left`, the default: a region spanning the height of the margined nominal extent.
    #[default]
    Left,
    /// `right`.
    Right,
    /// `top`: a region spanning the width of the margined nominal extent.
    Top,
    /// `bottom`.
    Bottom,
    /// `inline`: with the text content, before it.
    Inline,
}

/// A `para`'s horizontal alignment (page 800).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HAlign {
    /// `left`, the default.
    #[default]
    Left,
    /// `center`.
    Center,
    /// `right`.
    Right,
    /// `justify`: every line but a paragraph's last spread to fill the region (page 60).
    Justify,
    /// `justifyAll`: every line spread to fill the region (page 59).
    JustifyAll,
    /// `radix`: each line's radix character at `radixOffset` from the right (page 60), which
    /// the layout does not set yet.
    Radix,
}

/// A `para`'s vertical alignment (page 800).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// `top`, the default.
    #[default]
    Top,
    /// `middle`.
    Middle,
    /// `bottom`.
    Bottom,
}

/// A `para` element (page 800): how an object's text is set in its region, in points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Para {
    /// `hAlign`.
    pub h_align: HAlign,
    /// Whether the `para` states `hAlign`. Where it does not, text that flows right to left is
    /// aligned at the right: page 282 makes the unstated default "left for Left-To-Right layout
    /// and right for Right-To-Left layout" (ADR 8293).
    pub h_align_stated: bool,
    /// `vAlign`.
    pub v_align: VAlign,
    /// `marginLeft`: the paragraph's left indentation.
    pub margin_left: f64,
    /// `marginRight`: its right indentation.
    pub margin_right: f64,
    /// `spaceAbove`: the space before a paragraph.
    pub space_above: f64,
    /// `spaceBelow`: the space after one.
    pub space_below: f64,
    /// `lineHeight`, where it states one; the font decides the line height where it does not.
    pub line_height: Option<f64>,
    /// `textIndent`: the first line's position against the others.
    pub text_indent: f64,
    /// `orphans`: the fewest lines of a paragraph a split leaves above itself (pages 291 and
    /// 801); zero, its default, means one.
    pub orphans: u32,
    /// `widows`: the fewest lines of a paragraph a split carries below itself (pages 291 and
    /// 803); zero, its default, means one.
    pub widows: u32,
    /// `tabDefault`: the distance between default tab stops, where it states one (page 802:
    /// "The default is not to set default tab stops").
    pub tab_default: Option<Linear>,
    /// `tabStops`: the stops at stated distances from the left margin, each with its alignment
    /// and leader, in chapter 2's grammar (pages 61–64), which chapter 27's `xfa-tab-stops`
    /// shares (page 1208).
    pub tab_stops: Vec<TabStop>,
    /// `hyphenation`'s `hyphenate` (page 748): whether auto-hyphenation is enabled, which page 56
    /// uses "when wrapping text from one line to the next"; an absent `hyphenation` or attribute
    /// is page 748's default, disabled. The layout does not hyphenate, and declines by this name a
    /// text that asks for it and wraps (ADR 8463).
    pub hyphenate: bool,
}

impl Para {
    /// Reads the `para` under `at`, or the defaults where it has none.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Self {
        let Some((at, para)) = tree
            .child(at, "para")
            .and_then(|at| tree.get(at).map(|para| (at, para)))
        else {
            return Self::default();
        };
        let mut length = |name: &str| match para.attribute(name).map(str::trim) {
            // not a repair: page 800 gives each absent length zero.
            None | Some("") => 0.0,
            Some(value) => measurement(value).unwrap_or_else(|| {
                note(noted, Noted::AttributeUnusable);
                0.0
            }),
        };
        let (margin_left, margin_right) = (length("marginLeft"), length("marginRight"));
        let (space_above, space_below) = (length("spaceAbove"), length("spaceBelow"));
        let text_indent = length("textIndent");
        // Page 800: an absent or empty `lineHeight` leaves the line height to the font, and its
        // default `0pt` is that same absence.
        let line_height = Some(length("lineHeight")).filter(|&height| height > 0.0);
        let h_align = match para.attribute("hAlign").map(str::trim) {
            None | Some("" | "left") => HAlign::Left,
            Some("center") => HAlign::Center,
            Some("right") => HAlign::Right,
            Some("justify") => HAlign::Justify,
            Some("justifyAll") => HAlign::JustifyAll,
            Some("radix") => HAlign::Radix,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                HAlign::Left
            }
        };
        let v_align = match para.attribute("vAlign").map(str::trim) {
            None | Some("" | "top") => VAlign::Top,
            Some("middle") => VAlign::Middle,
            Some("bottom") => VAlign::Bottom,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                VAlign::Top
            }
        };
        let mut lines = |name: &str| match para.attribute(name).map(str::trim) {
            // not a repair: pages 801 and 803 give an absent `orphans` or `widows` zero.
            None | Some("") => 0,
            Some(value) => value.parse::<u32>().unwrap_or_else(|_| {
                note(noted, Noted::AttributeUnusable);
                0
            }),
        };
        let (orphans, widows) = (lines("orphans"), lines("widows"));
        // Page 802: an absent or empty `tabDefault` sets no default stops.
        let tab_default = match para.attribute("tabDefault").map(str::trim) {
            None | Some("") => None,
            Some(value) => match measurement(value) {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a tab interval in points is far inside f32's range and precision"
                )]
                Some(points) if points > 0.0 => Some(Linear::points(points as f32)),
                // not a repair: a zero interval states no stops, which is the default's meaning.
                Some(_) => None,
                None => {
                    note(noted, Noted::AttributeUnusable);
                    None
                }
            },
        };
        // A stop's relative lengths are the container's font's ems, taken when it is laid out;
        // each leader carries its own alignment (`Leader::to_page`), which the layout places.
        let (tab_stops, _) = para
            .attribute("tabStops")
            .map_or_else(Default::default, |value| tab_stops(value, Linear::ROOT));
        Self {
            h_align,
            h_align_stated: para
                .attribute("hAlign")
                .is_some_and(|stated| !stated.trim().is_empty()),
            v_align,
            margin_left,
            margin_right,
            space_above,
            space_below,
            line_height,
            text_indent,
            orphans,
            widows,
            tab_default,
            tab_stops,
            hyphenate: hyphenate(tree, at, noted),
        }
    }
}

/// The `hyphenate` of the `hyphenation` under the `para` at `at` (page 748: `0`, the default,
/// or `1`).
fn hyphenate(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> bool {
    let stated = tree
        .child(at, "hyphenation")
        .and_then(|at| tree.get(at))
        .and_then(|hyphenation| hyphenation.attribute("hyphenate"))
        .map(str::trim);
    match stated {
        // not a repair: page 748 makes an absent `hyphenate` 0, auto-hyphenation disabled.
        None | Some("" | "0") => false,
        Some("1") => true,
        Some(_) => {
            note(noted, Noted::AttributeUnusable);
            false
        }
    }
}

/// A `caption` (pages 643–645): an object's label, in a region of its own beside the content.
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    /// `placement`.
    pub placement: Placement,
    /// `reserve`: the region's width (left or right) or height (top or bottom), where it states
    /// one; where it does not, or states zero or `-1`, the region is just large enough for the
    /// caption's content (page 644).
    pub reserve: Option<f64>,
    /// `presence`.
    pub presence: Presence,
    /// Its `value`'s content.
    pub content: Fixed,
    /// Its `value`'s geometric figure, where it holds one: page 645's `value` "encloses a single
    /// unit of data content", and a figure is one (page 1513).
    pub figure: Option<super::Figure>,
    /// Its `value`'s `image`, where it holds one (pages 645 and 750–751).
    pub image: Option<super::ImageContent>,
    /// Its font.
    pub font: Font,
    /// Its `margin`'s insets.
    pub margin: Margin,
    /// Its `para`.
    pub para: Para,
}

impl Caption {
    /// Reads the `caption` under `at`, where there is one.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let index = tree.child(at, "caption")?;
        let caption = tree.get(index)?;
        let placement = match caption.attribute("placement").map(str::trim) {
            None | Some("" | "left") => Placement::Left,
            Some("right") => Placement::Right,
            Some("top") => Placement::Top,
            Some("bottom") => Placement::Bottom,
            Some("inline") => Placement::Inline,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                Placement::Left
            }
        };
        let reserve = match caption.attribute("reserve").map(str::trim) {
            None | Some("") => None,
            Some(value) => match measurement(value) {
                // Page 644: zero sizes the region to the content, and so does page 643's `-1`.
                Some(points) if points > 0.0 => Some(points),
                Some(points) if points == 0.0 || (points + 1.0).abs() < f64::EPSILON => None,
                _ => {
                    note(noted, Noted::AttributeUnusable);
                    None
                }
            },
        };
        Some(Self {
            placement,
            reserve,
            presence: Presence::of(caption.attribute("presence")),
            content: value_of(tree, index),
            figure: super::Figure::read(tree, index, noted),
            image: super::ImageContent::read(tree, index, noted),
            font: Font::read(tree, index, noted),
            margin: margin_of(tree, index, noted),
            para: Para::read(tree, index, noted),
        })
    }
}

/// A `checkButton`'s size and margins (page 650): what Appendix B (page 1512) makes a check box's
/// or a radio button's natural size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckButton {
    /// `size`: the outline's width and height, or its diameter; 10pt where absent.
    pub size: f64,
    /// Its `margin`'s insets.
    pub margin: Margin,
    /// `shape`: its outline when unasserted (page 651).
    pub shape: super::Shape,
    /// `mark`: its appearance when asserted (pages 650–651).
    pub mark: super::Mark,
}

impl CheckButton {
    /// Reads the `checkButton` element at `at`.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Self {
        const DEFAULT: f64 = 10.0;
        let size = match tree
            .get(at)
            .and_then(|button| button.attribute("size"))
            .map(str::trim)
        {
            None | Some("") => DEFAULT,
            Some(value) => measurement(value)
                .filter(|&size| size >= 0.0)
                .unwrap_or_else(|| {
                    note(noted, Noted::AttributeUnusable);
                    DEFAULT
                }),
        };
        // not a repair: `at` is the `checkButton` this reads, so the element is found; page 650's
        //   defaults stand only where it states no `shape` or `mark`.
        let (shape, mark) = tree.get(at).map_or_else(Default::default, |button| {
            super::drawing::check_face(button, noted)
        });
        Self {
            size,
            margin: margin_of(tree, at, noted),
            shape,
            mark,
        }
    }
}

/// The content of the `value` under `at`.
fn value_of(tree: &Tree, at: usize) -> Fixed {
    tree.child(at, "value")
        .and_then(|value| tree.get(value))
        .and_then(|value| {
            value
                .children
                .iter()
                .find_map(|&child| Some((child, tree.get(child)?)))
        })
        .map_or(Fixed::Empty, |(at, content)| Fixed::of(tree, at, content))
}

/// The insets of the `margin` under `at`, zero where it has none (page 776).
pub(super) fn margin_of(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Margin {
    tree.child(at, "margin")
        .and_then(|margin| tree.get(margin))
        .map_or_default(|margin| {
            let mut inset = |name: &str| {
                let value = margin.attribute(name)?.trim();
                let read = measurement(value);
                if read.is_none() {
                    note(noted, Noted::AttributeUnusable);
                }
                read
            };
            // not a repair: page 776 gives each absent inset `0in`; an unusable one is noted
            //   in `inset`.
            Margin {
                top: inset("topInset").unwrap_or_default(),
                left: inset("leftInset").unwrap_or_default(),
                bottom: inset("bottomInset").unwrap_or_default(),
                right: inset("rightInset").unwrap_or_default(),
            }
        })
}

/// A `draw`: an object of fixed content, placed by the layout and bound to no data.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// Its `name`, where it states one.
    pub name: Option<String>,
    /// Its box model.
    pub box_model: BoxModel,
    /// Its font.
    pub font: Font,
    /// Its `para`.
    pub para: Para,
    /// Its `caption`, where it has one.
    pub caption: Option<Caption>,
    /// Its `presence`.
    pub presence: Presence,
    /// Its `value`'s content.
    pub content: Fixed,
    /// Its `value`'s geometric figure, where it holds one (pages 604, 768 and 824).
    pub figure: Option<super::Figure>,
    /// Its `value`'s `image`, where it holds one (pages 750–751).
    pub image: Option<super::ImageContent>,
    /// Its `keep` (pages 291–292 and 311–312).
    pub keep: super::Keep,
    /// The element its `ui` holds, where it has one: page 877 lets a `draw` hold a `ui`, which
    /// then only controls how its content is presented.
    pub ui: Option<String>,
    /// Its `ui`'s widget's own border and margin (page 54), where its `ui` holds a widget.
    pub widget: Option<super::Widget>,
    /// Its `ui`'s `barcode`, where it holds one (pages 611–622).
    pub barcode: Option<super::Barcode>,
    /// Its `locale`, where it states one: page 282 sets its text right to left where it "names a
    /// locale in which text normally flows right-to-left"; where it states none it inherits its
    /// container's (page 153).
    pub locale: Option<String>,
    /// Its `setProperty` children, in document order (XFA 3.3 page 211), which the merge's step
    /// 5 reads for each Form DOM node the draw is placed in.
    pub(crate) set_properties: Vec<super::SetProperty>,
}

impl Draw {
    /// Reads the `draw` element at `at`.
    pub(crate) fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        let ui = tree.child(at, "ui");
        let kind = ui.and_then(|ui| tree.get(ui)).and_then(|ui| {
            ui.children
                .iter()
                .filter_map(|&kind| tree.get(kind))
                .find(|kind| kind.local != "extras" && kind.local != "picture")
        });
        Self {
            locale: element
                .attribute("locale")
                .filter(|locale| !locale.trim().is_empty())
                .map(str::to_owned),
            ui: kind.map(|kind| kind.local.to_string()),
            widget: ui.and_then(|ui| super::Widget::of_ui(tree, ui, &element.children, noted)),
            barcode: ui
                .and_then(|ui| tree.child(ui, "barcode"))
                .and_then(|barcode| tree.get(barcode))
                .map(|barcode| super::Barcode::of(barcode, noted)),
            name: element
                .attribute("name")
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            box_model: BoxModel::read(tree, at, element, noted),
            font: Font::read(tree, at, noted),
            para: Para::read(tree, at, noted),
            caption: Caption::read(tree, at, noted),
            presence: Presence::of(element.attribute("presence")),
            content: value_of(tree, at),
            figure: super::Figure::read(tree, at, noted),
            image: super::ImageContent::read(tree, at, noted),
            keep: super::Keep::read(tree, at),
            set_properties: element
                .children
                .iter()
                .filter_map(|&child| tree.get(child))
                .filter(|child| child.local == "setProperty")
                .map(super::SetProperty::read)
                .collect(),
        }
    }
}

/// A `contentArea`: a region of a page area that receives content (pages 264 and 661).
#[derive(Debug, Clone, PartialEq)]
pub struct ContentArea {
    /// Its `name`, where it states one.
    pub name: Option<String>,
    /// Its `id`, which a break's `#` target names (page 360).
    pub id: Option<String>,
    /// Its position and size; `w` and `h` are mandatory (page 264), and where one is absent its
    /// minimum stands in for it, then zero, the inference page 265 allows, and it is noted as
    /// [`Noted::ContentAreaSizeAbsent`].
    pub box_model: BoxModel,
}

impl ContentArea {
    /// Reads the `contentArea` element at `at`.
    pub(crate) fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        let mut box_model = BoxModel::read(tree, at, element, noted);
        // Page 265: an absent mandatory size is inferred from context or taken as zero, so that
        // processing continues; the minimum is the context the element itself states. It is a
        // recovery from a template that breaks page 264's "mandatory", so it is noted.
        if box_model.w.is_none() || box_model.h.is_none() {
            note(noted, Noted::ContentAreaSizeAbsent);
        }
        box_model.w = Some(box_model.w.unwrap_or(box_model.min_w));
        box_model.h = Some(box_model.h.unwrap_or(box_model.min_h));
        Self {
            name: element
                .attribute("name")
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            id: element
                .attribute("id")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
            box_model,
        }
    }
}

/// One object a container holds, in document order, which is the order the layout places them
/// in and the appearance order of page 70.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    /// A container, by its index in the template.
    Container(usize),
    /// A `draw`, by its index in [`super::Template::draw`]'s list.
    Draw(usize),
    /// A `contentArea`, by its index in [`super::Template::content_area`]'s list.
    ContentArea(usize),
}

/// A measurement (pages 36–37) in points: an optional sign, a number with optional fractional
/// digits, and an optional unit of `in`, `cm`, `mm` or `pt`, inches where none is written. The
/// relative units `em` and `%` are refused, since page 37 allows them only where an element says
/// so; the one length this module reads that does is [`Font::letter_spacing`]'s.
#[must_use]
pub fn measurement(text: &str) -> Option<f64> {
    let (value, unit) = number_and_unit(text)?;
    let per_unit = match unit {
        "" | "in" => POINTS_PER_INCH,
        "cm" => POINTS_PER_CM,
        "mm" => POINTS_PER_CM / 10.0,
        "pt" => 1.0,
        _ => return None,
    };
    Some(value * per_unit)
}

/// A relative measurement (page 37): any measurement, or a number of `em`, "em width in the
/// current font", or of `%`, "percentage of the width of a space (U+0020) in the current font".
/// `em` is the font's `size`, page 57's size "before any horizontal or vertical scaling".
fn relative_measurement(text: &str, em: f64) -> Option<LetterSpacing> {
    match number_and_unit(text)? {
        (ems, "em") => Some(LetterSpacing::Points(ems * em)),
        (percent, "%") => Some(LetterSpacing::OfSpace(percent / 100.0)),
        _ => measurement(text).map(LetterSpacing::Points),
    }
}

/// `fontHorizontalScale` or `fontVerticalScale` (pages 741–742) as a factor: "a positive number
/// representing a percentage", `100` the original size. **A choice**: the number may be written
/// with its percent sign, `95%`, as chapter 27's own two scales must be (page 1202) — the sign
/// names the unit the page already gives the number, and changes nothing about its value.
fn scale(text: &str) -> Option<f64> {
    let (percent, unit) = number_and_unit(text)?;
    (matches!(unit, "" | "%") && percent > 0.0).then_some(percent / 100.0)
}

/// Page 36's number and the unit written after it, trimmed.
fn number_and_unit(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    // not a repair: the three defaults below split the text where page 36's grammar splits it —
    //   a number with no unit runs to the end, and an unsigned one has no sign to strip — and a
    //   number that does not parse is refused (`None`), which the caller notes.
    let split = text
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number = number.trim();
    // not a repair: an unsigned number has no sign to strip (page 36's optional sign).
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    // `f64::from_str` also reads `inf`, `NaN` and exponents, none of which page 36 allows.
    if unsigned.is_empty() || !unsigned.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    // not a repair: a number that does not parse is refused (`None`), which the caller notes.
    let value: f64 = number.parse().ok()?;
    Some((value, unit.trim()))
}

#[cfg(test)]
mod tests {
    use super::{
        Anchor, Font, LetterSpacing, MAX_TYPEFACE, Medium, POINTS_PER_INCH, Strategy, measurement,
    };
    use crate::template::{Member, Noted, Template};
    use crate::xml::parse;

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    /// Pages 36–37: `1in`, `-5.5cm`, `30pt` and a bare `0`; a bare number is inches; an inch is
    /// 2.54 cm and 72 points; `em` and `%` are relative, and no absolute measurement.
    #[test]
    fn a_measurement_is_read_in_page_37_s_units() {
        assert!(close(measurement("1in"), 72.0));
        assert!(close(measurement("-5.5cm"), -5.5 * 72.0 / 2.54));
        assert!(close(measurement("30pt"), 30.0));
        assert!(close(measurement("0"), 0.0));
        assert!(close(measurement("3.5"), 3.5 * POINTS_PER_INCH));
        assert!(close(measurement("25.4mm"), 72.0));
        assert!(close(measurement("+2cm"), 2.0 * 72.0 / 2.54));
        for refused in ["2em", "50%", "1ft", "in", "", "NaN", "1e3in", "inf"] {
            assert_eq!(measurement(refused), None, "{refused:?}");
        }
    }

    /// Page 728's nine anchor points, as fractions of the extent across and down.
    #[test]
    fn an_anchor_is_a_point_of_the_nominal_extent() {
        assert_eq!(Anchor::TopLeft.fractions(), (0.0, 0.0));
        assert_eq!(Anchor::MiddleCenter.fractions(), (0.5, 0.5));
        assert_eq!(Anchor::BottomRight.fractions(), (1.0, 1.0));
        assert_eq!(Anchor::TopCenter.fractions(), (0.5, 0.0));
        assert_eq!(Anchor::MiddleLeft.fractions(), (0.0, 0.5));
    }

    /// Page 730: an empty `w` is an absent one, and the axis grows; page 276: `-1` is undefined,
    /// so it is read as absent and noted; pages 277 and 731: a `maxW` of zero is no limit; page
    /// 776: the insets; page 268: `layout`; page 743: Courier at ten points where no `font` is.
    #[test]
    fn a_container_s_box_model_and_font_are_read_as_the_reference_gives_them() {
        let tree = parse(
            "<template><subform name=\"s\" w=\"\" h=\"-1\" maxW=\"0\" minH=\"2cm\" \
             layout=\"tb\"><margin topInset=\"1pt\" rightInset=\"2pt\"/><draw name=\"d\">\
             <font typeface=\"Myriad Pro\" size=\"9pt\" weight=\"bold\"/></draw>\
             </subform></template>"
                .as_bytes(),
        )
        .expect("well formed");
        let (template, noted) = Template::read_noting(&tree, 0);
        assert_eq!(noted, [Noted::AttributeUnusable]);
        let subform = template.get(0).expect("the subform is read");
        let model = &subform.box_model;
        assert_eq!((model.w, model.h, model.max_w), (None, None, None));
        assert!((model.min_h - 72.0 * 2.0 / 2.54).abs() < 1e-9);
        assert_eq!((model.margin.top, model.margin.right), (1.0, 2.0));
        assert_eq!(model.strategy, Strategy::Flowed("tb".to_owned()));
        assert_eq!(subform.font, Font::default());
        assert_eq!(subform.members, [Member::Draw(0)]);
        let draw = template.draw(0).expect("the draw is read");
        assert_eq!(
            (draw.font.typeface.as_str(), draw.font.size, draw.font.bold),
            ("Myriad Pro", 9.0, true)
        );
    }

    /// A `typeface` past the bytes this reader keeps names no face: it is noted, and page 743's
    /// Courier stands, since every run of the text carries the name (ADR 9891).
    #[test]
    fn a_typeface_past_the_bound_is_noted_and_courier_stands() {
        for (length, notes) in [(MAX_TYPEFACE, 0), (MAX_TYPEFACE + 1, 1)] {
            let name = "A".repeat(length);
            let written = format!(
                "<template><subform><draw><font typeface=\"{name}\"/></draw></subform></template>"
            );
            let tree = parse(written.as_bytes()).expect("well formed");
            let (template, noted) = Template::read_noting(&tree, 0);
            let expected = if notes == 0 { name.as_str() } else { "Courier" };
            assert_eq!(template.draw(0).expect("a draw").font.typeface, expected);
            assert_eq!(noted.len(), notes, "{noted:?}");
        }
    }

    /// Page 734: text with no `fill` is drawn in solid black, a `fill` with no `color` is white,
    /// and page 656's `value` is the colour's three components, red, green and blue.
    #[test]
    fn a_font_s_colour_is_its_fill_s_and_black_where_it_states_none() {
        let tree = parse(
            "<template><subform><draw name=\"a\"><font typeface=\"Arial\"/></draw>\
             <draw name=\"b\"><font><fill><color value=\"255,0,128\"/></fill></font></draw>\
             <draw name=\"c\"><font><fill/></font></draw>\
             <draw name=\"d\"><font><fill><color value=\"red\"/></fill></font></draw>\
             </subform></template>"
                .as_bytes(),
        )
        .expect("well formed");
        let (template, noted) = Template::read_noting(&tree, 0);
        let colour = |at: usize| template.draw(at).expect("a draw").font.colour;
        assert_eq!(colour(0), [0, 0, 0]);
        assert_eq!(colour(1), [255, 0, 128]);
        assert_eq!(colour(2), [255, 255, 255]);
        assert_eq!(colour(3), [0, 0, 0]);
        assert_eq!(noted, [Noted::AttributeUnusable]);
    }

    /// Pages 741–742 and 37: `letterSpacing` is a relative measurement — `em` of the font's size,
    /// `%` of a space, or a length — the two scales are percentages, written with or without their
    /// sign, `baselineShift` is a signed measurement, and `kerningMode` is `none` or `pair`; a
    /// value outside each grammar is noted and read as the default (ADR 8405).
    #[test]
    fn a_font_s_spacing_scales_shift_and_kerning_are_read() {
        let tree = parse(
            "<template><subform>\
             <draw name=\"a\"><font size=\"12pt\" letterSpacing=\"-0.25em\" \
             fontHorizontalScale=\"95%\" fontVerticalScale=\"110\" baselineShift=\"-2pt\" \
             kerningMode=\"pair\"/></draw>\
             <draw name=\"b\"><font letterSpacing=\"50%\"/></draw>\
             <draw name=\"c\"><font letterSpacing=\"1pt\" kerningMode=\"none\"/></draw>\
             <draw name=\"d\"><font letterSpacing=\"wide\" fontHorizontalScale=\"0\" \
             fontVerticalScale=\"-5%\" baselineShift=\"2em\" kerningMode=\"all\"/></draw>\
             </subform></template>"
                .as_bytes(),
        )
        .expect("well formed");
        let (template, noted) = Template::read_noting(&tree, 0);
        let font = |at: usize| template.draw(at).expect("a draw").font.clone();
        let a = font(0);
        assert_eq!(a.letter_spacing, LetterSpacing::Points(-3.0));
        assert!((a.horizontal_scale - 0.95).abs() < 1e-9);
        assert!((a.vertical_scale - 1.1).abs() < 1e-9);
        assert!((a.baseline_shift + 2.0).abs() < 1e-9);
        assert!(a.pair_kerning);
        assert_eq!(font(1).letter_spacing, LetterSpacing::OfSpace(0.5));
        let c = font(2);
        assert_eq!(c.letter_spacing, LetterSpacing::Points(1.0));
        assert!(!c.pair_kerning);
        let defaulted = Font {
            typeface: font(3).typeface,
            ..Font::default()
        };
        assert_eq!(font(3), defaulted);
        assert!(noted.contains(&Noted::AttributeUnusable));
    }

    /// Pages 780–781: a `medium`'s `short` and `long` edges, the short edge at the top in
    /// `portrait` (the default) and the long edge in `landscape`; neither stated is no size, which
    /// `stock` names only by a key into an XDC file.
    #[test]
    fn a_page_area_s_medium_is_its_size_turned_by_its_orientation() {
        let tree = parse(
            "<template><subform><pageSet>\
             <pageArea name=\"p\"><medium stock=\"letter\" short=\"8.5in\" long=\"11in\"/></pageArea>\
             <pageArea name=\"l\"><medium short=\"210mm\" long=\"297mm\" orientation=\"landscape\"/></pageArea>\
             <pageArea name=\"s\"><medium stock=\"letter\"/></pageArea>\
             <pageArea name=\"n\"/>\
             </pageSet></subform></template>"
                .as_bytes(),
        )
        .expect("well formed");
        let template = Template::read(&tree, 0);
        let medium = |name: &str| {
            (0..template.container_count())
                .filter_map(|at| template.get(at))
                .find(|c| c.name.as_deref() == Some(name))
                .expect("the page area is read")
                .medium
        };
        assert_eq!(
            medium("p"),
            Some(Medium {
                width: 612.0,
                height: 792.0
            })
        );
        let landscape = medium("l").expect("a size");
        assert!((landscape.width - 297.0 * 72.0 / 25.4).abs() < 1e-9);
        assert!((landscape.height - 210.0 * 72.0 / 25.4).abs() < 1e-9);
        assert_eq!(medium("s"), None);
        assert_eq!(medium("n"), None);
    }

    /// Pages 264 and 265: a `contentArea`'s `w` and `h` are mandatory, and one that states no
    /// `h` is given its minimum in its place and noted, while one stating both is not.
    #[test]
    fn a_content_area_without_a_size_is_noted() {
        let read = |area: &str| {
            let xdp = format!(
                "<template><subform name=\"A\"><pageSet><pageArea>{area}</pageArea></pageSet>\
                 </subform></template>"
            );
            let tree = parse(xdp.as_bytes()).expect("well formed");
            Template::read_noting(&tree, 0)
        };
        let (template, noted) = read("<contentArea w=\"1in\" minH=\"2in\"/>");
        assert_eq!(noted, [Noted::ContentAreaSizeAbsent]);
        let area = template.content_area(0).expect("the content area is read");
        assert_eq!(area.box_model.h, Some(2.0 * POINTS_PER_INCH));
        let (_, noted) = read("<contentArea w=\"1in\" h=\"1in\"/>");
        assert!(noted.is_empty(), "{noted:?}");
    }
}
