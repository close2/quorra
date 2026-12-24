//! What a field's `ui` says its widget looks like (XFA 3.3 pages 53–54 and 877–878): the widget's
//! own `border` and `margin`, which every widget but `button` may state (page 54), a check box's
//! or a radio button's `shape`, `size` and `mark` (pages 650–651), and the image a `value` holds
//! (pages 750–751). What is read, with its page:
//!
//! - a widget's `border`, read as a container's is (pages 38 and 629), and its `margin` (page 54),
//!   with whether that `margin` element states no inset at all, which page 54 gives a default of
//!   its own for a text widget with a border;
//! - a text widget's `comb`, which presents its value one character to a cell, and its
//!   `numberOfCells` (0), with the `maxChars` (0) of the container's `text` value it falls back on
//!   (pages 657 and 863);
//! - a `checkButton`'s `shape` (square), `size` (10pt) and `mark` (default) — pages 650–651;
//! - an `image`'s `aspect` (fit), `contentType`, `href` and `transferEncoding` (base64), and its
//!   content, the image data — pages 750–751.
//!
//! An omitted property takes its default (page 598), the value page 597 says the grammar
//! underlines, which each grammar read here lists first.

use std::sync::Arc;

use crate::xml::{Element, Tree};

use super::super::Noted;
use super::super::geometry::{Margin, margin_of};
use super::super::note;
use super::{Border, keyword};

/// A widget's own frame: what its `ui`'s one-of element states about its box (page 54).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Widget {
    /// Its `border`, where it states one.
    pub border: Option<Border>,
    /// Its `margin`'s insets, zero where it states none.
    pub margin: Margin,
    /// Whether it has a `margin` element that states no inset: page 54 then gives a text widget
    /// with a border a margin of its own.
    pub margin_unstated: bool,
    /// Its `comb`, where it states one: "vertical lines between the character positions", each
    /// character in a cell of its own (page 657).
    pub comb: Option<Comb>,
}

/// A text widget's `comb` (page 657): how many cells it divides the widget into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comb {
    /// The cells: page 657's `numberOfCells` "\[s]pecifies the number of character positions
    /// available for input or display", and "\[w]hen the value is 0 the XFA processor falls back
    /// upon the maxChars property of the associated text element. If that is also 0 or
    /// unspecified then the XFA processor draws one cell." Never zero.
    pub cells: u32,
}

impl Widget {
    /// Reads the widget the `ui` at `ui` holds: its one-of property (page 877), where it has one.
    /// `properties` are the container's own, among which a comb finds the `value` whose `text`'s
    /// `maxChars` it falls back on.
    pub(crate) fn of_ui(
        tree: &Tree,
        ui: usize,
        properties: &[usize],
        noted: &mut Vec<Noted>,
    ) -> Option<Self> {
        let kind = tree.get(ui)?.children.iter().copied().find(|&kind| {
            tree.get(kind)
                .is_some_and(|kind| kind.local != "extras" && kind.local != "picture")
        })?;
        Some(Self::read(tree, kind, properties, noted))
    }

    /// Reads the widget element at `at`: the `ui`'s one-of property, of the container whose own
    /// properties are `properties`.
    pub(crate) fn read(
        tree: &Tree,
        at: usize,
        properties: &[usize],
        noted: &mut Vec<Noted>,
    ) -> Self {
        let margin_unstated = tree
            .child(at, "margin")
            .and_then(|margin| tree.get(margin))
            .is_some_and(|margin| {
                ["topInset", "leftInset", "bottomInset", "rightInset"]
                    .iter()
                    .all(|inset| {
                        margin
                            .attribute(inset)
                            .is_none_or(|value| value.trim().is_empty())
                    })
            });
        Self {
            border: Border::read(tree, at, noted),
            margin: margin_of(tree, at, noted),
            margin_unstated,
            comb: tree
                .child(at, "comb")
                .and_then(|comb| tree.get(comb))
                .map(|comb| {
                    let stated = count(comb.attribute("numberOfCells"), noted);
                    let cells = if stated > 0 {
                        stated
                    } else {
                        max_chars(tree, properties, noted).max(1)
                    };
                    Comb { cells }
                }),
        }
    }
}

/// The `maxChars` of the `text` the `value` among `properties` holds (page 863: "0 | integer",
/// 0 where it is unstated, which states no maximum), which a comb falls back on (page 657).
fn max_chars(tree: &Tree, properties: &[usize], noted: &mut Vec<Noted>) -> u32 {
    let text = properties
        .iter()
        .copied()
        .find(|&property| {
            tree.get(property)
                .is_some_and(|property| property.local == "value")
        })
        .and_then(|value| tree.child(value, "text"))
        .and_then(|text| tree.get(text));
    count(text.and_then(|text| text.attribute("maxChars")), noted)
}

/// An attribute of the form "0 | integer", 0 where it is unstated; an unusable value is noted and
/// read as its default, 0.
fn count(value: Option<&str>, noted: &mut Vec<Noted>) -> u32 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return 0;
    };
    value.parse().unwrap_or_else(|_| {
        note(noted, Noted::AttributeUnusable);
        0
    })
}

/// A check box's or a radio button's outline: its `shape` (page 651).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// `square`, the default: a square outline.
    #[default]
    Square,
    /// `round`: a circular outline.
    Round,
}

/// How a check box or a radio button appears when its state is asserted: its `mark` (pages
/// 650–651).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    /// `default`: a corner-to-corner X in a square outline, a filled circle in a round one.
    #[default]
    Default,
    /// `check`: a check mark.
    Check,
    /// `circle`: a filled circle.
    Circle,
    /// `cross`: a corner-to-corner X.
    Cross,
    /// `diamond`: a filled diamond.
    Diamond,
    /// `square`: a filled square.
    Square,
    /// `star`: a filled star.
    Star,
}

impl Mark {
    /// The mark itself: `default` resolved by `shape` as page 650 resolves it.
    #[must_use]
    pub fn resolved(self, shape: Shape) -> Self {
        match (self, shape) {
            (Self::Default, Shape::Square) => Self::Cross,
            (Self::Default, Shape::Round) => Self::Circle,
            (mark, _) => mark,
        }
    }
}

/// A `checkButton`'s `shape` and `mark` (pages 650–651).
pub(crate) fn check_face(element: &Element, noted: &mut Vec<Noted>) -> (Shape, Mark) {
    let shape = keyword(
        element,
        "shape",
        &[("square", Shape::Square), ("round", Shape::Round)],
        noted,
    );
    let mark = keyword(
        element,
        "mark",
        &[
            ("default", Mark::Default),
            ("check", Mark::Check),
            ("circle", Mark::Circle),
            ("cross", Mark::Cross),
            ("diamond", Mark::Diamond),
            ("square", Mark::Square),
            ("star", Mark::Star),
        ],
        noted,
    );
    (shape, mark)
}

/// How an image maps to its container's nominal content region: its `aspect` (pages 750–751).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Aspect {
    /// `fit`, the default: scaled proportionally to the largest size that fits the region.
    #[default]
    Fit,
    /// `actual`: the dimensions stored in the image content, whatever the region's.
    Actual,
    /// `width`: scaled proportionally so that its width is the region's.
    Width,
    /// `height`: scaled proportionally so that its height is the region's.
    Height,
    /// `none`: scaled to the whole region, each axis by its own scale.
    Stretched,
}

/// How an image's content is encoded: its `transferEncoding` (page 751).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Transfer {
    /// `base64`, the default: RFC 2045's base64.
    #[default]
    Base64,
    /// `none`: the content is the image's bytes as they stand.
    Unencoded,
    /// `package`.
    Package,
}

/// An `image` content element (pages 750–751).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImageContent {
    /// `aspect`.
    pub aspect: Aspect,
    /// `contentType`, as written: the MIME type of the image data, which page 751 lets the
    /// application override on examining the data.
    pub content_type: Option<Arc<str>>,
    /// `href`: a reference to an external image, which takes priority over the content (page 750).
    pub href: Option<Arc<str>>,
    /// `transferEncoding`.
    pub transfer: Transfer,
    /// The content: the image data, encoded by [`Self::transfer`]; empty where it holds none. It
    /// and the two strings above are shared, since every instance of the object shows the same
    /// image (ADR 9891).
    pub data: Arc<str>,
}

impl ImageContent {
    /// Reads the `image` the `value` under the element at `at` holds, where it holds one.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let value = tree.child(at, "value")?;
        let index = tree.child(value, "image")?;
        let image = tree.get(index)?;
        Some(Self::of(image, noted))
    }

    /// Reads the `image` element `image`.
    pub(crate) fn of(image: &Element, noted: &mut Vec<Noted>) -> Self {
        let stated = |name: &str| {
            image
                .attribute(name)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(Arc::from)
        };
        Self {
            aspect: keyword(
                image,
                "aspect",
                &[
                    ("fit", Aspect::Fit),
                    ("actual", Aspect::Actual),
                    ("height", Aspect::Height),
                    ("none", Aspect::Stretched),
                    ("width", Aspect::Width),
                ],
                noted,
            ),
            content_type: stated("contentType"),
            href: stated("href"),
            transfer: keyword(
                image,
                "transferEncoding",
                &[
                    ("base64", Transfer::Base64),
                    ("none", Transfer::Unencoded),
                    ("package", Transfer::Package),
                ],
                noted,
            ),
            data: image.text.as_str().into(),
        }
    }
}
