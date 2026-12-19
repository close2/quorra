//! What the template says a box and a `draw`'s figure look like, read so that a host can draw
//! them from the layout tree: a `border` with its `edge`s, `corner`s and `fill` (XFA 3.3 pages
//! 38–39 and 629–631), and the geometric content of a `draw`'s `value` — `line`, `rectangle` and
//! `arc` (pages 604–605, 768–769 and 824). What is read, with its page:
//!
//! - an `edge`'s `thickness` (0.5pt where absent), `stroke` (solid), `cap` (square), `presence`
//!   and `color` (black) — pages 687–689;
//! - a `corner`'s `thickness`, `stroke`, `presence` and `color` as an edge's, its `join` (square),
//!   `radius` (0in) and `inverted` (0) — pages 663–665;
//! - a `border`'s or a `rectangle`'s edges in drawing order, top, right, bottom, left, and its
//!   corners top-left, top-right, bottom-right, bottom-left, fewer than four reusing the last
//!   (page 38), and its `hand` (even) — pages 38, 629 and 824; a border's `break` (closed), its
//!   own `margin` (page 38) and its `presence`;
//! - a `fill`'s `color` (white where the fill states none, page 734), its `presence`, and its
//!   one type element, `solid` where it states none (page 734): `linear`'s `type` (toRight,
//!   pages 770–771), `radial`'s `type` (toEdge, page 820), `pattern`'s `type` (crossHatch, pages
//!   806–807) and `stipple`'s `rate` (50, an integer from 0 to 100, page 839), each with its own
//!   `color`;
//! - a `line`'s `slope` (`\`) and `hand` (pages 768–769), an `arc`'s `startAngle` (0),
//!   `sweepAngle` (360) and `circular` (0), in degrees counterclockwise (page 37) — page 604.
//!
//! An omitted property takes its default (page 598), the value page 597 says the grammar
//! underlines, which each grammar read here lists first. A value the grammar does not list, or a
//! measurement that does not read, is noted and the default stands in.

use crate::xml::{Element, Tree};

mod barcode;
mod widget;
pub use barcode::{Barcode, DataPrep, TextLocation};
pub(crate) use widget::check_face;
pub use widget::{Aspect, Comb, ImageContent, Mark, Shape, Transfer, Widget};

use super::geometry::{Margin, margin_of, measurement};
use super::{Noted, Presence, note};

/// An sRGB colour, red, green and blue from 0 to 255 (page 656).
pub type Rgb = [u8; 3];

const BLACK: Rgb = [0, 0, 0];
const WHITE: Rgb = [255, 255, 255];

/// How a line is drawn: an `edge`'s or a `corner`'s `stroke` (pages 664–665 and 688–689).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stroke {
    /// `solid`, the default.
    #[default]
    Solid,
    /// `dashed`: rectangular dashes.
    Dashed,
    /// `dotted`: round dots.
    Dotted,
    /// `dashDot`: dashes and dots alternating.
    DashDot,
    /// `dashDotDot`: a dash and two dots.
    DashDotDot,
    /// `lowered`: the line appears to enclose a lowered region.
    Lowered,
    /// `raised`: the line appears to enclose a raised region.
    Raised,
    /// `etched`: a groove lowered into the surface.
    Etched,
    /// `embossed`: a ridge raised out of the surface.
    Embossed,
}

/// Where a line's thickness lies against the path it follows: `hand` (pages 605, 630, 769 and
/// 824).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hand {
    /// `even`, the default: centred on the path.
    #[default]
    Even,
    /// `left`: immediately left of the path, following it from its start to its end.
    Left,
    /// `right`: immediately right of it.
    Right,
}

/// How an open line ends: an `edge`'s `cap` (page 687). A closed path — a border's, a
/// rectangle's, a whole arc's — has no ends, and the cap does not apply to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cap {
    /// `square`, the default: squared off half the thickness beyond the end.
    #[default]
    Square,
    /// `butt`: squared off at the end.
    Butt,
    /// `round`: a semicircle of half the thickness.
    Round,
}

/// What one stroke looks like, an `edge`'s or a `corner`'s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    /// `thickness`, in points.
    pub thickness: f64,
    /// `stroke`.
    pub stroke: Stroke,
    /// `color`'s value, black where it states none (pages 663 and 687).
    pub colour: Rgb,
    /// Whether `presence` lets it be drawn: `visible`.
    pub visible: bool,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            thickness: 0.5,
            stroke: Stroke::Solid,
            colour: BLACK,
            visible: true,
        }
    }
}

/// An `edge` (pages 687–689).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edge {
    /// Its stroke.
    pub pen: Pen,
    /// `cap`.
    pub cap: Cap,
}

/// A `corner` (pages 663–665).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Corner {
    /// Its stroke.
    pub pen: Pen,
    /// Whether its `join` is `round`; `square`, the default, is a right angle.
    pub round: bool,
    /// `radius`, in points: every edge is trimmed back from its ends by the radius of the corner
    /// there, whatever the corner's shape or presence (pages 664 and 687).
    pub radius: f64,
    /// `inverted`: concave rather than convex.
    pub inverted: bool,
}

/// A `linear` fill's direction (pages 770–771).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Toward {
    /// `toRight`, the default: the start colour at the left side, the end colour at the right.
    #[default]
    Right,
    /// `toBottom`.
    Bottom,
    /// `toLeft`.
    Left,
    /// `toTop`.
    Top,
}

/// A `pattern` fill's hatching (pages 806–807).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hatch {
    /// `crossHatch`, the default: horizontal and vertical lines.
    #[default]
    CrossHatch,
    /// `crossDiagonal`: both diagonals.
    CrossDiagonal,
    /// `diagonalLeft`: lines from top left to bottom right.
    DiagonalLeft,
    /// `diagonalRight`: lines from bottom left to top right.
    DiagonalRight,
    /// `horizontal`.
    Horizontal,
    /// `vertical`.
    Vertical,
}

/// A `fill`'s type element (page 734), each with its own colour where it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shade {
    /// `solid`, and a fill that states no type (page 734): the fill's colour.
    #[default]
    Solid,
    /// `linear`: from the fill's colour to `end` (pages 770–771).
    Linear {
        /// `type`.
        toward: Toward,
        /// Its `color`, the end colour.
        end: Rgb,
    },
    /// `radial`: from the fill's colour at the centre to `end` at the edges, or the other way
    /// round where `to_centre` (page 820).
    Radial {
        /// Whether its `type` is `toCenter`; `toEdge` is the default.
        to_centre: bool,
        /// Its `color`, the end colour.
        end: Rgb,
    },
    /// `pattern`: `hatch` strokes in `foreground` over the fill's colour (pages 806–807).
    Pattern {
        /// `type`.
        hatch: Hatch,
        /// Its `color`.
        foreground: Rgb,
    },
    /// `stipple`: `colour` stippled over the fill's colour at `rate` percent (page 839).
    Stipple {
        /// `rate`, 0 to 100.
        rate: u8,
        /// Its `color`.
        colour: Rgb,
    },
}

/// A `fill` (pages 734–735).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    /// Its `color`, the background or start colour: white where it states none (page 734).
    pub colour: Rgb,
    /// Its type element.
    pub shade: Shade,
    /// Whether `presence` lets it be drawn.
    pub visible: bool,
}

/// A rectangle's outline as a `border` or a `rectangle` states it: edges and corners in drawing
/// order, clockwise from the top-left corner (page 38), its handedness and its fill.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    /// The `edge`s as stated, at most four: top, right, bottom, left.
    pub edges: Vec<Edge>,
    /// The `corner`s as stated, at most four: top-left, top-right, bottom-right, bottom-left.
    pub corners: Vec<Corner>,
    /// `hand`: drawn clockwise, `left` lies outside the rectangle and `right` inside (pages 629
    /// and 824).
    pub hand: Hand,
    /// Its `fill`, where it states one.
    pub fill: Option<Fill>,
}

impl Outline {
    /// The edge drawn as side `side` (0 top, 1 right, 2 bottom, 3 left): fewer than four reuse
    /// the last (page 38). `None` where it states no edge at all.
    #[must_use]
    pub fn edge(&self, side: usize) -> Option<Edge> {
        self.edges.get(side).or(self.edges.last()).copied()
    }

    /// The corner drawn as vertex `vertex` (0 top-left, 1 top-right, 2 bottom-right, 3
    /// bottom-left): fewer than four reuse the last, and none at all are the defaults (page 38).
    #[must_use]
    pub fn corner(&self, vertex: usize) -> Corner {
        match self.corners.get(vertex).or(self.corners.last()) {
            Some(&corner) => corner,
            // not a repair: page 38, no corner stated draws every corner with default properties.
            None => Corner::default(),
        }
    }

    /// Reads the outline's children and `hand` of the element at `at`.
    fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        let children = |name: &'static str| {
            element
                .children
                .iter()
                .filter_map(|&child| tree.get(child).map(|read| (child, read)))
                .filter(move |(_, read)| read.local == name)
        };
        Self {
            edges: children("edge")
                .take(4)
                .map(|(child, edge)| Edge::read(tree, child, edge, noted))
                .collect(),
            corners: children("corner")
                .take(4)
                .map(|(child, corner)| Corner::read(tree, child, corner, noted))
                .collect(),
            hand: hand(element, noted),
            fill: Fill::read(tree, at, noted),
        }
    }
}

/// A `border` (pages 38–39 and 629–631).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Border {
    /// Its edges, corners, hand and fill. Page 38: a border that states no `edge` at all is not
    /// drawn, and may still be filled.
    pub outline: Outline,
    /// Whether `break` is `open`: where the object is cut across a content area's boundary the
    /// border is open there (page 629). `close`, the default, closes it on each side.
    pub open: bool,
    /// Its own `margin`: page 38 gives the border margins of its own, which inset it from the
    /// nominal extent.
    pub margin: Margin,
    /// Whether `presence` lets it be drawn.
    pub visible: bool,
}

impl Border {
    /// Reads the `border` under the element at `at`, where it has one.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let index = tree.child(at, "border")?;
        let border = tree.get(index)?;
        let open = match border.attribute("break").map(str::trim) {
            Some("open") => true,
            // Page 629's grammar writes `close` and its paragraph `closed`; both are the default.
            None | Some("" | "close" | "closed") => false,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                false
            }
        };
        Some(Self {
            outline: Outline::read(tree, index, border, noted),
            open,
            margin: margin_of(tree, index, noted),
            visible: presence(border) == Presence::Visible,
        })
    }
}

/// Which way a `line` runs: its `slope` (page 769).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slope {
    /// `\`, the default: from the top-left corner to the bottom-right.
    #[default]
    Down,
    /// `/`: from the bottom-left corner to the top-right.
    Up,
}

/// A `draw`'s geometric content (page 1513), drawn in the draw's nominal content region.
#[derive(Debug, Clone, PartialEq)]
pub enum Figure {
    /// A `line` (pages 768–769).
    Line {
        /// `slope`.
        slope: Slope,
        /// `hand`.
        hand: Hand,
        /// Its `edge`, the defaults where it states none.
        edge: Edge,
    },
    /// A `rectangle` (page 824), its edges the defaults' one where it states none.
    Rectangle(Outline),
    /// An `arc` (pages 604–605): a part of the ellipse the region bounds, or the whole of it, drawn
    /// counterclockwise.
    EllipticArc {
        /// `startAngle`, degrees counterclockwise from the x axis (page 37).
        start: f64,
        /// `sweepAngle`, in degrees.
        sweep: f64,
        /// `circular`: a circle whatever the region's proportions.
        circular: bool,
        /// `hand`: drawn counterclockwise, `left` lies inside the arc and `right` outside (page
        /// 604).
        hand: Hand,
        /// Its `edge`, the defaults where it states none.
        edge: Edge,
        /// Its `fill`, where it states one.
        fill: Option<Fill>,
    },
}

impl Figure {
    /// Reads the figure the `value` under the element at `at` holds, where it holds one.
    pub(crate) fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let value = tree.child(at, "value")?;
        let index = tree
            .get(value)?
            .children
            .iter()
            .copied()
            .find(|&child| tree.get(child).is_some())?;
        let figure = tree.get(index)?;
        let edge = |noted: &mut Vec<Noted>| match tree.child(index, "edge") {
            Some(edge) => tree
                .get(edge)
                .map_or_else(Edge::default, |read| Edge::read(tree, edge, read, noted)),
            // not a repair: page 598, an omitted property takes its defaults.
            None => Edge::default(),
        };
        match figure.local.as_str() {
            "line" => Some(Self::Line {
                slope: match figure.attribute("slope").map(str::trim) {
                    Some("/") => Slope::Up,
                    None | Some("" | "\\") => Slope::Down,
                    Some(_) => {
                        note(noted, Noted::AttributeUnusable);
                        Slope::Down
                    }
                },
                hand: hand(figure, noted),
                edge: edge(noted),
            }),
            "rectangle" => {
                let mut outline = Outline::read(tree, index, figure, noted);
                if outline.edges.is_empty() {
                    outline.edges.push(edge(noted));
                }
                Some(Self::Rectangle(outline))
            }
            "arc" => Some(Self::EllipticArc {
                start: angle(figure, "startAngle", 0.0, noted),
                sweep: angle(figure, "sweepAngle", 360.0, noted),
                circular: figure.attribute("circular").map(str::trim) == Some("1"),
                hand: hand(figure, noted),
                edge: edge(noted),
                fill: Fill::read(tree, index, noted),
            }),
            _ => None,
        }
    }
}

impl Pen {
    /// Reads the stroke an `edge` or a `corner` states.
    fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        let default = Self::default();
        Self {
            thickness: length(element, "thickness", default.thickness, noted),
            stroke: keyword(
                element,
                "stroke",
                &[
                    ("solid", Stroke::Solid),
                    ("dashed", Stroke::Dashed),
                    ("dotted", Stroke::Dotted),
                    ("dashDot", Stroke::DashDot),
                    ("dashDotDot", Stroke::DashDotDot),
                    ("lowered", Stroke::Lowered),
                    ("raised", Stroke::Raised),
                    ("etched", Stroke::Etched),
                    ("embossed", Stroke::Embossed),
                ],
                noted,
            ),
            colour: colour(tree, at, BLACK, noted),
            visible: presence(element) == Presence::Visible,
        }
    }
}

impl Edge {
    fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        Self {
            pen: Pen::read(tree, at, element, noted),
            cap: keyword(
                element,
                "cap",
                &[
                    ("square", Cap::Square),
                    ("butt", Cap::Butt),
                    ("round", Cap::Round),
                ],
                noted,
            ),
        }
    }
}

impl Corner {
    fn read(tree: &Tree, at: usize, element: &Element, noted: &mut Vec<Noted>) -> Self {
        Self {
            pen: Pen::read(tree, at, element, noted),
            round: keyword(
                element,
                "join",
                &[("square", false), ("round", true)],
                noted,
            ),
            radius: length(element, "radius", 0.0, noted),
            inverted: keyword(element, "inverted", &[("0", false), ("1", true)], noted),
        }
    }
}

impl Fill {
    /// Reads the `fill` under the element at `at`, where it has one.
    fn read(tree: &Tree, at: usize, noted: &mut Vec<Noted>) -> Option<Self> {
        let index = tree.child(at, "fill")?;
        let fill = tree.get(index)?;
        let typed = fill
            .children
            .iter()
            .filter_map(|&child| tree.get(child).map(|read| (child, read)))
            .find(|(_, read)| {
                matches!(
                    read.local.as_str(),
                    "solid" | "linear" | "radial" | "pattern" | "stipple"
                )
            });
        let shade = match typed {
            // not a repair: page 734, a fill that states no type element is solid.
            None => Shade::Solid,
            Some((child, typed)) => {
                // A choice where the reference states nothing (page 656 leaves a colour's default
                // to its context, and these four contexts state none): black, the colour pages
                // 663 and 687 give an edge's and a corner's absent `color`.
                let second = colour(tree, child, BLACK, noted);
                match typed.local.as_str() {
                    "linear" => Shade::Linear {
                        toward: keyword(
                            typed,
                            "type",
                            &[
                                ("toRight", Toward::Right),
                                ("toBottom", Toward::Bottom),
                                ("toLeft", Toward::Left),
                                ("toTop", Toward::Top),
                            ],
                            noted,
                        ),
                        end: second,
                    },
                    "radial" => Shade::Radial {
                        to_centre: keyword(
                            typed,
                            "type",
                            &[("toEdge", false), ("toCenter", true)],
                            noted,
                        ),
                        end: second,
                    },
                    "pattern" => Shade::Pattern {
                        hatch: keyword(
                            typed,
                            "type",
                            &[
                                ("crossHatch", Hatch::CrossHatch),
                                ("crossDiagonal", Hatch::CrossDiagonal),
                                ("diagonalLeft", Hatch::DiagonalLeft),
                                ("diagonalRight", Hatch::DiagonalRight),
                                ("horizontal", Hatch::Horizontal),
                                ("vertical", Hatch::Vertical),
                            ],
                            noted,
                        ),
                        foreground: second,
                    },
                    "stipple" => Shade::Stipple {
                        rate: rate(typed, noted),
                        colour: second,
                    },
                    _ => Shade::Solid,
                }
            }
        };
        Some(Self {
            colour: colour(tree, index, WHITE, noted),
            shade,
            visible: presence(fill) == Presence::Visible,
        })
    }
}

/// The `presence` of `element`, `visible` where absent.
fn presence(element: &Element) -> Presence {
    Presence::of(element.attribute("presence"))
}

/// The `hand` of `element`.
fn hand(element: &Element, noted: &mut Vec<Noted>) -> Hand {
    keyword(
        element,
        "hand",
        &[
            ("even", Hand::Even),
            ("left", Hand::Left),
            ("right", Hand::Right),
        ],
        noted,
    )
}

/// The attribute `name` of `element` as one of `table`'s keywords: the first entry's value, the
/// grammar's default, where it is absent or blank, and where it names no entry, noted.
fn keyword<T: Copy + Default>(
    element: &Element,
    name: &str,
    table: &[(&str, T)],
    noted: &mut Vec<Noted>,
) -> T {
    let Some(value) = element.attribute(name).map(str::trim) else {
        return first(table);
    };
    if value.is_empty() {
        return first(table);
    }
    if let Some(&(_, chosen)) = table.iter().find(|(word, _)| *word == value) {
        chosen
    } else {
        note(noted, Noted::AttributeUnusable);
        first(table)
    }
}

/// The first entry of a keyword table, which each table lists first as its grammar does.
fn first<T: Copy + Default>(table: &[(&str, T)]) -> T {
    match table.first() {
        Some(&(_, value)) => value,
        // not a repair: every table in this module has entries; `Default` names the same value.
        None => T::default(),
    }
}

/// The non-negative measurement `name` of `element`, `default` where absent or blank, noted
/// where it does not read.
fn length(element: &Element, name: &str, default: f64, noted: &mut Vec<Noted>) -> f64 {
    match element.attribute(name).map(str::trim) {
        None | Some("") => default,
        Some(text) => {
            if let Some(value) = measurement(text).filter(|&value| value >= 0.0) {
                value
            } else {
                note(noted, Noted::AttributeUnusable);
                default
            }
        }
    }
}

/// The angle `name` of `element` in degrees (page 37), `default` where absent or blank, noted
/// where it is not a finite number.
fn angle(element: &Element, name: &str, default: f64, noted: &mut Vec<Noted>) -> f64 {
    match element.attribute(name).map(str::trim) {
        None | Some("") => default,
        Some(text) => {
            if let Some(value) = text.parse::<f64>().ok().filter(|value| value.is_finite()) {
                value
            } else {
                note(noted, Noted::AttributeUnusable);
                default
            }
        }
    }
}

/// A `stipple`'s `rate`: an integer from 0 to 100 (page 839), 50 where absent, noted where it is
/// not one.
fn rate(element: &Element, noted: &mut Vec<Noted>) -> u8 {
    const DEFAULT: u8 = 50;
    match element.attribute("rate").map(str::trim) {
        None | Some("") => DEFAULT,
        Some(text) => {
            if let Some(rate) = text.parse::<u8>().ok().filter(|&rate| rate <= 100) {
                rate
            } else {
                note(noted, Noted::AttributeUnusable);
                DEFAULT
            }
        }
    }
}

/// The value of the `color` under the element at `at`: page 656's `r,g,b`, `default` where it
/// states no `color` or its `color` no `value`, noted where the value does not read as three
/// components of 0 to 255.
fn colour(tree: &Tree, at: usize, default: Rgb, noted: &mut Vec<Noted>) -> Rgb {
    let Some(value) = tree
        .child(at, "color")
        .and_then(|color| tree.get(color))
        .and_then(|color| color.attribute("value"))
    else {
        return default;
    };
    let components: Option<Vec<u8>> = value
        .split(',')
        .map(|component| component.trim().parse::<u8>().ok())
        .collect();
    if let Some(&[red, green, blue]) = components.as_deref() {
        [red, green, blue]
    } else {
        note(noted, Noted::AttributeUnusable);
        default
    }
}

#[cfg(test)]
mod tests;
