//! Where a place of the document's file is on the window, for what was found in the file rather than on
//! the screen: what was changed after somebody signed it (ADRs 11102 and 11463).
//!
//! A comparison names a place by its page's number and by points of the page as the file shows it. The
//! window may have the view turned (ADR 11248), and pages put in by an import. Both are answered here, so
//! that no window has a mapping of its own.

use pdf_render::Rect;
use pdf_syntax::ObjectId;

use crate::ViewTurn;

/// A place of the document's file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceInTheFile {
    /// This area of a page, counted from nought: points from the lower left corner of what is shown of
    /// it, turned as the file turns it and with its `/UserUnit`, which is the display list's space.
    Area(usize, Rect),
    /// The whole of a page.
    Page(usize),
    /// The box of an annotation (ISO 32000-2 §12.5.2, Table 166's `/Rect`).
    Box(ObjectId),
}

/// `(x, y)` of a page as the file turns it, on the page as the view is `turned`, whose extent is then
/// `wide` by `high`.
fn turned((x, y): (f32, f32), turned: ViewTurn, (wide, high): (f32, f32)) -> (f32, f32) {
    match turned {
        ViewTurn::None => (x, y),
        ViewTurn::Quarter => (y, high - x),
        ViewTurn::Half => (wide - x, high - y),
        ViewTurn::ThreeQuarters => (wide - y, x),
    }
}

impl crate::Viewer {
    /// The corners of `place` in the document in front, in device pixels of the viewport; `None` where
    /// its page is not on the screen. They may lie outside the viewport.
    #[must_use]
    pub fn shown_at(&self, place: PlaceInTheFile) -> Option<[f32; 8]> {
        let open = self.focused()?;
        let (page, area) = match place {
            PlaceInTheFile::Box(object) => return self.box_quad(open, object),
            PlaceInTheFile::Area(page, area) => (page, Some(area)),
            PlaceInTheFile::Page(page) => (page, None),
        };
        open.on(page)?;
        let size = open.page_size(page)?;
        let corners = area.map_or(
            [
                (0.0, size.height),
                (size.width, size.height),
                (size.width, 0.0),
                (0.0, 0.0),
            ],
            |area| {
                [
                    (area.min.x, area.max.y),
                    (area.max.x, area.max.y),
                    (area.max.x, area.min.y),
                    (area.min.x, area.min.y),
                ]
                .map(|corner| turned(corner, open.turned, (size.width, size.height)))
            },
        );
        let [a, b, c, d] = corners;
        self.device_shapes(open, page, vec![[a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1]])
            .first()
            .copied()
    }

    /// The pages of the document in front that are on the screen, counted from nought.
    #[must_use]
    pub fn pages_in_sight(&self) -> Vec<usize> {
        self.focused().map_or_else(Default::default, |open| {
            open.on_screen
                .iter()
                .map(|on_screen| on_screen.page)
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ViewTurn, turned};

    /// ISO 32000-2 Table 31's `/Rotate` turns clockwise: the upper left corner of a page of 200 by 100
    /// goes to the upper right one with a quarter.
    #[test]
    fn the_upper_left_corner_goes_round_with_the_clock() {
        let corner = (0.0, 100.0);
        assert_eq!(turned(corner, ViewTurn::None, (200.0, 100.0)), (0.0, 100.0));
        assert_eq!(
            turned(corner, ViewTurn::Quarter, (100.0, 200.0)),
            (100.0, 200.0)
        );
        assert_eq!(turned(corner, ViewTurn::Half, (200.0, 100.0)), (200.0, 0.0));
        assert_eq!(
            turned(corner, ViewTurn::ThreeQuarters, (100.0, 200.0)),
            (0.0, 0.0)
        );
    }
}
