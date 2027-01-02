//! Where the box stands, and where a note goes that is about marked words.

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Holding, PopupWindow, Query};

use crate::answering::Answering;
use crate::geometry::bounds;

/// The room left around what lies over the page, in logical pixels.
pub const MARGIN: f32 = 8.0;

/// A rectangle, `(left, top, width, height)` in device pixels of the viewport.
type Rect = (f32, f32, f32, f32);

/// Whether two rectangles have any area in common.
fn meet(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// `at` moved as little as it takes for `size` to lie within `room`, and to its top left where it is
/// larger than the room.
fn within(at: (f32, f32), size: (f32, f32), room: Rect) -> (f32, f32) {
    (
        at.0.min(room.0 + room.2 - size.0).max(room.0),
        at.1.min(room.1 + room.3 - size.1).max(room.1),
    )
}

/// `room` less the margin on every side.
fn inside(room: Rect, margin: f32) -> Rect {
    (
        room.0 + margin,
        room.1 + margin,
        (room.2 - 2.0 * margin).max(0.0),
        (room.3 - 2.0 * margin).max(0.0),
    )
}

/// The top left corner of a box of `size` beside `about`, whole within `room`: on its right, else on
/// its left, else beneath it, else above, and over it only where there is no room at any side.
#[must_use]
pub fn beside(about: Rect, size: (f32, f32), room: Rect, margin: f32) -> (f32, f32) {
    let room = inside(room, margin);
    let (left, top, wide, tall) = about;
    [
        (left + wide + margin, top),
        (left - margin - size.0, top),
        (left, top + tall + margin),
        (left, top - margin - size.1),
    ]
    .into_iter()
    .map(|at| within(at, size, room))
    .find(|&(x, y)| !meet((x, y, size.0, size.1), about))
    // not a repair: a comment as large as the window leaves no side free, and the box lies on it.
    .unwrap_or_else(|| within((left + wide + margin, top), size, room))
}

/// The top left corner of something of `size` near `near` that covers none of `kept`, whole within
/// `room`; nothing where there is no such place.
///
/// The nearest place of those that touch what is kept, or an edge of the room: moving anywhere until
/// something stops it ends at one of these.
#[must_use]
pub fn free_of(
    kept: &[Rect],
    near: (f32, f32),
    size: (f32, f32),
    room: Rect,
    margin: f32,
) -> Option<(f32, f32)> {
    let room = inside(room, margin);
    if size.0 > room.2 || size.1 > room.3 {
        return None;
    }
    let apart: Vec<Rect> = kept
        .iter()
        .map(|&(x, y, w, h)| (x - margin, y - margin, w + 2.0 * margin, h + 2.0 * margin))
        .filter(|&kept| meet(kept, room))
        .take(MOST_KEPT)
        .collect();
    let wanted = (near.0 - size.0 / 2.0, near.1 - size.1 / 2.0);
    let mut across = vec![wanted.0, room.0, room.0 + room.2 - size.0];
    let mut down = vec![wanted.1, room.1, room.1 + room.3 - size.1];
    for &(x, y, w, h) in &apart {
        across.extend([x - size.0, x + w]);
        down.extend([y - size.1, y + h]);
    }
    let across = tidied(across, room.0, room.0 + room.2 - size.0);
    let down = tidied(down, room.1, room.1 + room.3 - size.1);
    let far = |(x, y): (f32, f32)| (x - wanted.0).hypot(y - wanted.1);
    let mut best: Option<(f32, f32)> = None;
    for &y in &down {
        for &x in &across {
            let nearer = best.is_none_or(|best| far((x, y)) < far(best));
            if nearer && !apart.iter().any(|&kept| meet(kept, (x, y, size.0, size.1))) {
                best = Some((x, y));
            }
        }
    }
    best
}

/// The most marked runs a place is looked for around. A window shows a few dozen lines; past this the
/// marking fills it, and the search would cost more than the bar is worth.
const MOST_KEPT: usize = 160;

/// The places of one direction, within its limits and each once.
fn tidied(mut places: Vec<f32>, least: f32, most: f32) -> Vec<f32> {
    for place in &mut places {
        *place = place.max(least).min(most);
    }
    places.sort_by(f32::total_cmp);
    places.dedup();
    places
}

/// A point of a page, which stays the same point of it while the page is scrolled and magnified.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OnAPage {
    page: usize,
    /// From the page's top left corner as it is drawn, in units of its magnification.
    from_its_corner: (f32, f32),
    /// Whether the page was drawn wider than tall: turned since, the point would be another.
    lies: bool,
}

/// A page as it is drawn: its top left corner, its size and its magnification.
type Drawn = ((f32, f32), (f32, f32), f32);

/// The page's top left corner, its size and its magnification.
fn drawn(viewer: &dyn Answering, page: usize) -> Option<Drawn> {
    let Answer::Geometry(page) = viewer.query(Query::PageGeometry(page)) else {
        return None;
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a page's sides in pixels, which are thousands"
    )]
    let size = (page.width as f32, page.height as f32);
    (page.scale > 0.0).then_some((page.origin, size, page.scale))
}

/// The pages that may be in sight, the current one among them.
fn near_by(viewer: &dyn Answering) -> impl Iterator<Item = usize> + use<> {
    let current = match viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => Some(index),
        _ => None,
    };
    current
        .into_iter()
        .flat_map(|index| index.saturating_sub(BESIDE_IT)..=index.saturating_add(BESIDE_IT))
}

/// How many pages before and after the current one are asked for: more than a window shows at once.
const BESIDE_IT: usize = 4;

impl OnAPage {
    /// The page under `at` and the point of it; nothing where no page is there.
    pub(super) fn of(viewer: &dyn Answering, at: (f32, f32)) -> Option<Self> {
        near_by(viewer).find_map(|page| {
            let (corner, size, scale) = drawn(viewer, page)?;
            let from = (at.0 - corner.0, at.1 - corner.1);
            ((0.0..=size.0).contains(&from.0) && (0.0..=size.1).contains(&from.1)).then_some(Self {
                page,
                from_its_corner: (from.0 / scale, from.1 / scale),
                lies: size.0 > size.1,
            })
        })
    }

    /// Whether the viewer has said where the page is.
    pub(super) fn is_known(self, viewer: &dyn Answering) -> bool {
        viewer.knows(Query::PageGeometry(self.page))
    }

    /// Where the point is now, in device pixels of the viewport; nothing where its page is out of
    /// sight or was turned.
    pub(super) fn now(self, viewer: &dyn Answering) -> Option<(f32, f32)> {
        let (corner, size, scale) = drawn(viewer, self.page)?;
        (self.lies == (size.0 > size.1)).then_some((
            self.from_its_corner.0.mul_add(scale, corner.0),
            self.from_its_corner.1.mul_add(scale, corner.1),
        ))
    }
}

/// Where the comment is that a popup belongs to: the annotation itself where the page shows it, and
/// the popup's own corner otherwise.
pub(super) fn of_the_comment(
    viewer: &dyn Answering,
    comment: ObjectId,
    popup: &PopupWindow,
) -> Rect {
    if let Answer::Annotation { quad, .. } =
        viewer.query(Query::Annotation(Holding::Object(comment)))
    {
        return bounds(quad);
    }
    let (left, top, ..) = bounds(popup.quad);
    (left, top, 0.0, 0.0)
}

/// A third of the way down the page that shows, for a box that is about no place on it.
pub(super) fn in_the_middle(viewer: &dyn Answering) -> Rect {
    let page = match viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => drawn(viewer, index),
        _ => None,
    };
    page.map_or((0.0, 0.0, 0.0, 0.0), |((x, y), (wide, tall), _)| {
        (x.max(0.0) + wide / 3.0, y.max(0.0) + tall / 5.0, 0.0, 0.0)
    })
}

/// All that is marked, with `at` beside it: what the box of a note about marked words must leave in
/// sight. `at` alone where nothing is marked any more.
pub(super) fn with_the_marking(viewer: &dyn Answering, at: (f32, f32)) -> Rect {
    let alone = (at.0, at.1, 0.0, 0.0);
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        return alone;
    };
    selected
        .quads
        .into_iter()
        .map(bounds)
        .fold(alone, |all, line| {
            let (left, top) = (all.0.min(line.0), all.1.min(line.1));
            let right = (all.0 + all.2).max(line.0 + line.2);
            let bottom = (all.1 + all.3).max(line.1 + line.3);
            (left, top, right - left, bottom - top)
        })
}

/// How wide a note's icon is on the page, in default user space, and the room beside it.
const ICON: (f32, f32) = (20.0, 6.0);

/// Where a note about the marked words goes, in device pixels of the viewport: beside the last marked
/// line, at the edge of the page that is nearer, so that its icon covers neither the words nor the
/// line above them. Nothing where nothing is marked on a page in sight.
#[must_use]
pub fn beside_the_marking(viewer: &dyn Answering) -> Option<(f32, f32)> {
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        return None;
    };
    let line = bounds(*selected.quads.last()?);
    let middle = (line.0 + line.2 / 2.0, line.1 + line.3 / 2.0);
    near_by(viewer).find_map(|page| {
        let ((left, top), (wide, tall), scale) = drawn(viewer, page)?;
        let on_it =
            (left..=left + wide).contains(&middle.0) && (top..=top + tall).contains(&middle.1);
        if !on_it {
            return None;
        }
        let (icon, apart) = (ICON.0 * scale, ICON.1 * scale);
        let x = if middle.0 < left + wide / 2.0 {
            (left + apart).min(line.0 - icon - apart).max(left)
        } else {
            (left + wide - icon - apart)
                .max(line.0 + line.2 + apart)
                .min(left + wide - icon)
        };
        Some((x, line.1))
    })
}
