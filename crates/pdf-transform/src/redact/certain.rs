//! What a painted path, a clip and a page are certain to show, for the marks this removal keeps
//! because they are shown elsewhere (ISO 32000-2 §8.7.3.1, §12.5.6.23, ADR 9964).
//!
//! Everywhere else in the walk a box *encloses* what is painted, so that a region is never missed.
//! A mark kept in the file needs the opposite: a box every point of which is painted, because a
//! path that is no rectangle, or a tile only touched, shows less than its box says. So nothing here
//! is estimated. What is not a rectangle in the display list's space is not certain, and neither is
//! what a soft mask or a clip that is no rectangle narrows.

use pdf_model::content::base_transform;
use pdf_render::Transform;
use pdf_render::geom::Point;

use super::{BuiltSubPath, GraphicsState, PathObject, Walk, bbox_of_points, overlaps};

/// The most rectangles of one path that are kept as certain, the largest first: a tile that shows a
/// cell's marks is more likely in one of those, and a path past this only loses some.
const MAX_CERTAIN: usize = 64;

/// How far a mark may pass a certain box and count as inside it: the rounding of a tile's corners,
/// a two-hundredth of a unit of the page.
const ROUNDING: f32 = 0.005;

/// A box with no extent, which holds nothing.
const NOTHING: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// Whether `inner` lies inside `outer`, but for [`ROUNDING`].
pub(super) fn shows(outer: [f32; 4], inner: [f32; 4]) -> bool {
    outer[0] < outer[2]
        && outer[1] < outer[3]
        && inner[0] >= outer[0] - ROUNDING
        && inner[1] >= outer[1] - ROUNDING
        && inner[2] <= outer[2] + ROUNDING
        && inner[3] <= outer[3] + ROUNDING
}

/// What two boxes share, [`NOTHING`] where that is no area.
pub(super) fn shared(one: [f32; 4], other: [f32; 4]) -> [f32; 4] {
    let both = [
        one[0].max(other[0]),
        one[1].max(other[1]),
        one[2].min(other[2]),
        one[3].min(other[3]),
    ];
    if both[0] < both[2] && both[1] < both[3] {
        both
    } else {
        NOTHING
    }
}

/// The box `corners` under `transform`, where that is a rectangle with its sides along the axes.
fn upright(corners: &[Point], transform: Transform) -> Option<[f32; 4]> {
    let placed: Vec<Point> = corners
        .iter()
        .map(|corner| transform.apply(*corner))
        .collect();
    let [a, b, c, d] = placed.as_slice() else {
        return None;
    };
    #[expect(
        clippy::float_cmp,
        reason = "a side lies along an axis where both its ends have one coordinate, and a margin \
                  would call a slanted side one"
    )]
    let along = (a.y == b.y && b.x == c.x && c.y == d.y && d.x == a.x)
        || (a.x == b.x && b.y == c.y && c.x == d.x && d.y == a.y);
    along.then(|| bbox_of_points(&placed.iter().flat_map(|p| [p.x, p.y]).collect::<Vec<f32>>()))
}

/// The box `bounds`, stated in a space `transform` maps to the display list's.
fn placed(bounds: [f32; 4], transform: Transform) -> Option<[f32; 4]> {
    let [x0, y0, x1, y1] = bounds;
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point::new(x, y));
    upright(&corners, transform)
}

/// The corners of a subpath of straight segments, without the one that repeats the first.
fn corners(path: &BuiltSubPath) -> Option<Vec<Point>> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a content-stream path coordinate is far inside f32"
    )]
    let narrow = |point: kurbo::Point| Point::new(point.x as f32, point.y as f32);
    let mut corners = Vec::new();
    for element in path.path.elements() {
        match element {
            kurbo::PathEl::MoveTo(point) | kurbo::PathEl::LineTo(point) => {
                corners.push(narrow(*point));
            }
            kurbo::PathEl::ClosePath => {}
            _ => return None,
        }
    }
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    Some(corners)
}

impl PathObject {
    /// The rectangles a fill of the path is certain to cover: each subpath that is one and that no
    /// other subpath comes near, since two that overlap may take each other's area away under
    /// either rule of §8.5.3.3.
    fn filled(&self) -> Vec<[f32; 4]> {
        let boxes: Vec<Option<[f32; 4]>> = self
            .subpaths
            .iter()
            .map(|subpath| {
                let bounds = kurbo::Shape::bounding_box(&subpath.path);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a content-stream path coordinate is far inside f32"
                )]
                let bounds = [
                    bounds.x0 as f32,
                    bounds.y0 as f32,
                    bounds.x1 as f32,
                    bounds.y1 as f32,
                ];
                placed(bounds, self.ctm)
            })
            .collect();
        let mut whole: Vec<(usize, [f32; 4])> = self
            .subpaths
            .iter()
            .enumerate()
            .filter_map(|(at, subpath)| Some((at, upright(&corners(subpath)?, self.ctm)?)))
            .collect();
        largest_first(&mut whole, |(_, area)| *area);
        whole
            .into_iter()
            .filter(|(at, area)| {
                boxes.iter().enumerate().all(|(other, near)| {
                    other == *at || near.is_some_and(|near| !overlaps(near, *area))
                })
            })
            .map(|(_, area)| area)
            .collect()
    }

    /// The bands an undashed stroke of the path is certain to cover: half the line width on either
    /// side of each straight segment that lies along an axis (§8.5.3.2).
    fn stroked(&self, graphics: &GraphicsState) -> Vec<[f32; 4]> {
        if !graphics.dashes.is_empty() {
            return Vec::new();
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a line width is a page coordinate, inside f32"
        )]
        let reach = (graphics.width / 2.0) as f32;
        let mut bands: Vec<[f32; 4]> = self
            .subpaths
            .iter()
            .filter_map(|subpath| {
                let mut points = corners(subpath)?;
                if subpath.closed {
                    points.extend(points.first().copied());
                }
                Some(points)
            })
            .flat_map(|points| {
                points
                    .windows(2)
                    .filter_map(|ends| {
                        let [from, to] = ends else { return None };
                        #[expect(
                            clippy::float_cmp,
                            reason = "a segment lies along an axis or it does not"
                        )]
                        let sideways = match (from.x == to.x, from.y == to.y) {
                            (false, true) => [0.0, reach],
                            (true, false) => [reach, 0.0],
                            _ => return None,
                        };
                        let band = [
                            from.x.min(to.x) - sideways[0],
                            from.y.min(to.y) - sideways[1],
                            from.x.max(to.x) + sideways[0],
                            from.y.max(to.y) + sideways[1],
                        ];
                        placed(band, self.ctm)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        largest_first(&mut bands, |band| *band);
        bands
    }
}

/// Sorts `items` by the area of the box `of` gives each and keeps the [`MAX_CERTAIN`] largest.
fn largest_first<T>(items: &mut Vec<T>, of: impl Fn(&T) -> [f32; 4]) {
    let area = |item: &T| {
        let [x0, y0, x1, y1] = of(item);
        (x1 - x0) * (y1 - y0)
    };
    items.sort_by(|one, other| area(other).total_cmp(&area(one)));
    items.truncate(MAX_CERTAIN);
}

impl GraphicsState {
    /// Narrows what the clip is certain to let through to `path`, where that is one rectangle.
    pub(super) fn narrow_certain_clip(&mut self, path: &PathObject) {
        let one = match path.subpaths.as_slice() {
            [only] => corners(only).and_then(|corners| upright(&corners, path.ctm)),
            _ => None,
        };
        self.certain_clip_to(one);
    }

    /// Narrows what the clip is certain to let through to `area`, or to nothing where the clip is
    /// not one this module can say.
    pub(super) fn certain_clip_to(&mut self, area: Option<[f32; 4]>) {
        let area = area.unwrap_or(NOTHING);
        self.certain_clip = Some(self.certain_clip.map_or(area, |clip| shared(clip, area)));
    }
}

impl Walk<'_> {
    /// Narrows what is certain to be shown in the stream now entered to its `/BBox`, `bounds` in
    /// the space `transform` maps to the display list's (§8.10.1, §8.7.3.1).
    pub(super) fn enter_bounds(&mut self, bounds: Option<[f32; 4]>, transform: Transform) {
        let area = bounds.and_then(|bounds| placed(bounds, transform));
        self.graphics.certain_clip_to(area);
        self.stream_graphics.certain_clip = self.graphics.certain_clip;
    }

    /// Whether all of a form, `bounds` being its `/BBox` in the space `transform` maps to the display
    /// list's, is certain to be shown where the state in force places it. Nothing in optional
    /// content is: whether its group is on is the reader's to set (§8.11).
    pub(super) fn is_shown_whole(&self, bounds: Option<[f32; 4]>, transform: Transform) -> bool {
        if self.optional_forms > 0 || self.sequences.iter().any(|open| open.is_optional) {
            return false;
        }
        let Some(area) = bounds.and_then(|bounds| placed(bounds, transform)) else {
            return false;
        };
        self.on_the_page(vec![area], 1.0)
            .iter()
            .any(|seen| shows(*seen, area))
    }

    /// Those of `areas` that are certain to be shown on the page: each narrowed to the clip and to
    /// the page's own box, and none where a soft mask or an alpha of 0 may hide them.
    fn on_the_page(&self, areas: Vec<[f32; 4]>, alpha: f64) -> Vec<[f32; 4]> {
        if self.graphics.soft_masked || alpha <= 0.0 {
            return Vec::new();
        }
        let Some(page) = placed(self.page.display_box, base_transform(self.page)) else {
            return Vec::new();
        };
        let clip = self
            .graphics
            .certain_clip
            .map_or(page, |clip| shared(clip, page));
        areas.into_iter().map(|area| shared(area, clip)).collect()
    }

    /// The rectangles of the page a fill of `path` is certain to show its colour in, `outline`
    /// being how far a stroke painted over it reaches in from its edges.
    pub(super) fn certainly_filled(&self, path: &PathObject, outline: f32) -> Vec<[f32; 4]> {
        let within =
            |[x0, y0, x1, y1]: [f32; 4]| [x0 + outline, y0 + outline, x1 - outline, y1 - outline];
        let areas = path.filled().into_iter().map(within).collect();
        self.on_the_page(areas, self.graphics.fill_alpha)
    }

    /// The rectangles of the page a stroke of `path` is certain to show its colour in.
    pub(super) fn certainly_stroked(&self, path: &PathObject) -> Vec<[f32; 4]> {
        self.on_the_page(path.stroked(&self.graphics), self.graphics.stroking_alpha)
    }
}
