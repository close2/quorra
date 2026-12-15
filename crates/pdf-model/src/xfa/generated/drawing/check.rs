//! A check box or a radio button drawn (XFA 3.3 pages 650–651): its outline by `shape` at `size`,
//! and, where its state is asserted, its `mark`.
//!
//! **Choices where the pages state nothing** (CLAUDE.md principle 5; ADR 7717 argues each). Page
//! 651 says the descriptions "are deliberately vague to allow latitude for the application":
//!
//! - **The outline** is stroked with the defaults' edge, half a point of solid black (page 687),
//!   inside the `size` square so that it fits the extent `size` names, as page 38 has a border's
//!   stroke fit its nominal extent.
//! - **The mark** lies in the outline's square inset by a fifth of `size` on each side, in the
//!   field's font colour — page 651 imagines a flat black circle "taken from a font". A filled
//!   mark fills that square's circle, square, diamond (its sides' midpoints) or five-pointed
//!   star (its circle's, inner radius the regular star's, 0.382 of the outer); a `cross` strokes
//!   its diagonals and a `check` a stroke from the left side's middle down to a fifth from the
//!   bottom-left corner and up to the top-right corner, each a tenth of `size` wide with round
//!   caps and joins.

use pdf_render::{DisplayListError, LineCap, LineJoin, Path, PathCommand};
use xfa_form::layout::{CheckBox, Rect};
use xfa_form::template::{Fill, Mark as Face, Shade, Shape, Stroke};

use super::{Ellipse, Mark, Painter, inset, point};

/// The outline's stroke: the edge's default thickness (page 687).
const OUTLINE: f64 = 0.5;
/// The mark's inset from the outline's square, as a share of `size`.
const MARK_INSET: f64 = 0.2;
/// A stroked mark's width, as a share of `size`.
const MARK_WIDTH: f64 = 0.1;
/// A regular five-pointed star's inner radius over its outer: `sin 18° / sin 54°`.
const STAR_INNER: f64 = 0.381_966_011_250_105_1;

impl Painter<'_> {
    /// Draws `check`'s outline, and its mark where it is asserted.
    pub(super) fn check_box(&mut self, check: &CheckBox) -> Result<(), DisplayListError> {
        let square = check.region;
        let outline = inset(square, OUTLINE / 2.0);
        let path = match check.shape {
            Shape::Square => rectangle(outline),
            Shape::Round => Ellipse::in_region(outline, true).path(0.0, 0.0, 360.0),
        };
        let black = Mark {
            left: 0.0,
            width: OUTLINE,
            colour: [0, 0, 0],
        };
        self.stroke(path, black, Stroke::Solid, LineCap::Butt, LineJoin::Miter);
        if !check.asserted {
            return Ok(());
        }
        let size = square.w.min(square.h);
        let inner = inset(square, size * MARK_INSET);
        let pen = Mark {
            left: 0.0,
            width: size * MARK_WIDTH,
            colour: check.colour,
        };
        let fill = Fill {
            colour: check.colour,
            shade: Shade::Solid,
            visible: true,
        };
        match check.mark.resolved(check.shape) {
            Face::Cross | Face::Default => {
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(point((inner.x, inner.y))));
                path.push(PathCommand::LineTo(point((inner.right(), inner.bottom()))));
                path.push(PathCommand::MoveTo(point((inner.right(), inner.y))));
                path.push(PathCommand::LineTo(point((inner.x, inner.bottom()))));
                self.stroke(path, pen, Stroke::Solid, LineCap::Round, LineJoin::Round);
            }
            Face::Check => {
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(point((
                    inner.x,
                    inner.y + inner.h / 2.0,
                ))));
                path.push(PathCommand::LineTo(point((
                    inner.x + inner.w * 0.4,
                    inner.bottom() - inner.h * 0.2,
                ))));
                path.push(PathCommand::LineTo(point((inner.right(), inner.y))));
                self.stroke(path, pen, Stroke::Solid, LineCap::Round, LineJoin::Round);
            }
            Face::Circle => {
                let path = Ellipse::in_region(inner, true).path(0.0, 0.0, 360.0);
                self.fill(path, inner, fill)?;
            }
            Face::Square => self.fill(rectangle(inner), inner, fill)?,
            Face::Diamond => {
                let (cx, cy) = (inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
                let path = polygon(&[
                    (cx, inner.y),
                    (inner.right(), cy),
                    (cx, inner.bottom()),
                    (inner.x, cy),
                ]);
                self.fill(path, inner, fill)?;
            }
            Face::Star => self.fill(star(inner), inner, fill)?,
        }
        Ok(())
    }
}

/// A closed rectangle, clockwise on the page from its top-left corner.
fn rectangle(region: Rect) -> Path {
    polygon(&[
        (region.x, region.y),
        (region.right(), region.y),
        (region.right(), region.bottom()),
        (region.x, region.bottom()),
    ])
}

/// A closed polygon through `vertices`.
fn polygon(vertices: &[(f64, f64)]) -> Path {
    let mut path = Path::new();
    for (index, &vertex) in vertices.iter().enumerate() {
        path.push(if index == 0 {
            PathCommand::MoveTo(point(vertex))
        } else {
            PathCommand::LineTo(point(vertex))
        });
    }
    path.push(PathCommand::Close);
    path
}

/// A regular five-pointed star in the circle `region`'s square holds, its first point up.
fn star(region: Rect) -> Path {
    let outer = region.w.min(region.h) / 2.0;
    let (cx, cy) = (region.x + region.w / 2.0, region.y + region.h / 2.0);
    let vertices: Vec<(f64, f64)> = (0..10_u8)
        .map(|index| {
            let radius = if index % 2 == 0 {
                outer
            } else {
                outer * STAR_INNER
            };
            let angle = (90.0 + 36.0 * f64::from(index)).to_radians();
            // y down: the angle's sine is subtracted.
            (cx + radius * angle.cos(), cy - radius * angle.sin())
        })
        .collect();
    polygon(&vertices)
}
