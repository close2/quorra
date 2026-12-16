//! A container turned about its anchor point (XFA 3.3 pages 55 and 732, ADR 8053).
//!
//! Page 732 states the property: it "\[c]auses the object to be rotated about its anchor point by
//! the specified angle", measured "in degrees counter-clockwise with respect to the default
//! position", and "\[t]he value must be a positive or negative multiple of 90". Page 55 says the
//! object's contents turn with it ("A field rotated 90 degrees rotates its contents", Example
//! 2.15), and page 56 that each container positions its content "using its own coordinate space".
//!
//! So the layout places a turned object as though it were not turned — its extent, its content
//! and everything it holds in its own unturned coordinate space — and the node carries its
//! [`Turn`]. What it holds draws under the turns of the node and of every node it lies in, which
//! [`Page::matrix`] composes; where the object's place enters its parent's layout, the parent sees
//! the box its turned extent covers ([`footprint`]).
//!
//! The direction is the page's own: counterclockwise as the page is read (page 732: "the same as
//! for positive angles in PostScript, PDF, and PCL"), in coordinates whose y runs down (page 267),
//! so a quarter turn takes a point right of the anchor to one above it.

use super::{Page, Rect};

/// A node's turn: page 732's `rotate`, a whole number of quarter turns counterclockwise about the
/// object's anchor point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// Quarter turns counterclockwise, one to three: page 732's angle over 90, modulo four.
    pub quarters: u8,
    /// The anchor point turned about (pages 267 and 732), in the coordinates of the node's
    /// extent.
    pub about: (f64, f64),
}

impl Turn {
    /// The turn `rotate` degrees states about `about`: `Ok(None)` for a multiple of 360, which
    /// leaves the object as it is, and `Err(())` for an angle page 732 does not allow, one that is
    /// not a multiple of 90.
    pub(crate) fn of(rotate: f64, about: (f64, f64)) -> Result<Option<Self>, ()> {
        let quarters = rotate / 90.0;
        if !quarters.is_finite() || (quarters - quarters.round()).abs() > 1e-9 {
            return Err(());
        }
        // `rem_euclid(4.0)` of a whole number lies in 0..4, so the cast neither truncates nor
        // wraps.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number from 0 to 3, as the line above says"
        )]
        let quarters = quarters.round().rem_euclid(4.0) as u8;
        Ok((quarters != 0).then_some(Self { quarters, about }))
    }

    /// The turn as a matrix on the page's coordinates.
    #[must_use]
    pub fn matrix(self) -> Matrix {
        let (cos, sin) = match self.quarters % 4 {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
        let (px, py) = self.about;
        // Counterclockwise as the page is seen, with y down: x' = px + cos·dx + sin·dy and
        // y' = py − sin·dx + cos·dy, for dx and dy measured from the anchor point.
        Matrix {
            a: cos,
            b: -sin,
            c: sin,
            d: cos,
            e: px - cos * px - sin * py,
            f: py + sin * px - cos * py,
        }
    }
}

/// An affine map of the page's coordinates, x to the right and y down from its top-left corner,
/// as six numbers in PostScript's order: a point (x, y) goes to (a·x + c·y + e, b·x + d·y + f).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    /// The x coordinate's share of the new x.
    pub a: f64,
    /// The x coordinate's share of the new y.
    pub b: f64,
    /// The y coordinate's share of the new x.
    pub c: f64,
    /// The y coordinate's share of the new y.
    pub d: f64,
    /// What is added to the new x.
    pub e: f64,
    /// What is added to the new y.
    pub f: f64,
}

impl Matrix {
    /// The map that moves nothing.
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// `self` applied first, then `next`.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self {
            a: self.a * next.a + self.b * next.c,
            b: self.a * next.b + self.b * next.d,
            c: self.c * next.a + self.d * next.c,
            d: self.c * next.b + self.d * next.d,
            e: self.e * next.a + self.f * next.c + next.e,
            f: self.e * next.b + self.f * next.d + next.f,
        }
    }

    /// Where the point `(x, y)` goes.
    #[must_use]
    pub fn apply(self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

impl Page {
    /// The map from the node `at`'s own coordinates — where its extent, its content and its text
    /// lie — to the page's: its own turn, then the turn of each node it lies in, outward (pages 56
    /// and 732). `None` where neither it nor any node it lies in is turned, and for an index past
    /// the page's nodes.
    #[must_use]
    pub fn matrix(&self, at: usize) -> Option<Matrix> {
        let mut matrix: Option<Matrix> = None;
        let mut next = Some(at);
        // A node's parent comes before it, so the walk ends within the page's node count.
        for _ in 0..self.nodes.len() {
            let Some(node) = next.and_then(|at| self.nodes.get(at)) else {
                break;
            };
            if let Some(turn) = node.turn {
                // not a repair: before the first turn met, nothing has been turned.
                matrix = Some(matrix.unwrap_or(Matrix::IDENTITY).then(turn.matrix()));
            }
            next = node.parent;
        }
        matrix
    }
}

/// The box `rect` covers once `matrix` maps it: for a quarter turn, the turned rectangle itself.
pub(crate) fn footprint(rect: Rect, matrix: Matrix) -> Rect {
    let corners = [
        (rect.x, rect.y),
        (rect.right(), rect.y),
        (rect.x, rect.bottom()),
        (rect.right(), rect.bottom()),
    ]
    .map(|corner| matrix.apply(corner));
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (x, y) in corners {
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
    }
    Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

/// Each node of `nodes` (each node's parent before it) mapped into the coordinates of the tree's
/// top: `Some` composed turn for a node that is turned or lies in one that is, `None` otherwise.
pub(crate) fn composed(nodes: &[super::Node]) -> Vec<Option<Matrix>> {
    let mut composed: Vec<Option<Matrix>> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let outer = node
            .parent
            .and_then(|parent| composed.get(parent).copied().flatten());
        let own = node.turn.map(Turn::matrix);
        composed.push(match (own, outer) {
            (Some(own), Some(outer)) => Some(own.then(outer)),
            (own, outer) => own.or(outer),
        });
    }
    composed
}
