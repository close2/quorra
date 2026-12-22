//! A layout node's border, fill and figure drawn into the display list (XFA 3.3 pages 38–39,
//! 604–605, 629–631, 663–665, 687–689, 734–735, 768–771, 806–807, 820, 824 and 839).
//!
//! Every path here is built in the layout's own coordinates, points from the page's top-left
//! corner with y down (page 267), and drawn under the one transform that flips them into user
//! space (§8.3.2.3), so a stroke's width is the template's thickness unchanged.
//!
//! **What each construction becomes**, with its page:
//!
//! - a **border** is drawn about the nominal extent inset by the border's own margin (page 38),
//!   under everything the node holds (page 38: the widget draws on top of the border and its
//!   fill); a border that states no edge is filled and not stroked (page 38);
//! - its **edges** run clockwise from the top-left corner (pages 38 and 629), each from where the
//!   corner before it ends to where the corner after it begins, trimmed back by each corner's
//!   radius whatever that corner's shape or presence (pages 664 and 687), with no cap, because a
//!   closed outline has no ends (page 687); `hand` puts the thickness outside the path for
//!   `left`, inside it for `right` and across it for `even` (page 629);
//! - its **corners** join the trimmed ends: `square` a right angle at the vertex, `round` a
//!   quarter circle tangent to both edges, and `inverted` the concave form of each — a quarter
//!   circle about the vertex, or a notch the radius deep (pages 664–665);
//! - `break="open"` leaves the side open where pagination cut the object across a content area,
//!   its edge and its two corners there not drawn (page 629);
//! - a **fill** paints the region the outline encloses, with its corners' shapes: `solid` the
//!   fill's colour, `linear` an axial transition from one side to the opposite one (pages
//!   770–771), `radial` a transition from the centre to the edges or back (page 820), `pattern`
//!   strokes over a background of the fill's colour (pages 806–807), `stipple` its colour over the
//!   fill's at its rate (page 839);
//! - a **line** runs corner to corner of the draw's nominal content region by its `slope`, its
//!   cap the edge's (pages 687 and 769);
//! - a **widget's border** is a border about the region the widget fills, drawn after the field's
//!   and before the value (pages 38 and 54); a **check box** is the `check` module's, an
//!   **image** the `picture` module's, and a **barcode**'s bars the `barcode` module's;
//! - a **rectangle** is a border's outline on the content region, with no margin and no break
//!   (page 824);
//! - an **arc** follows the ellipse the content region bounds, counterclockwise from
//!   `startAngle` through `sweepAngle` degrees (pages 37 and 604), `left`-handed inside it and
//!   `right`-handed outside (page 604); its fill is the region the arc and its chord enclose,
//!   the way §8.5.3.3 closes an open path to fill it;
//! - a **caption's image or figure** is drawn as a draw's is, in the caption's region less its
//!   margin where the draw's lies in its content region (pages 643–645), after the node's image
//!   and before its figure.
//!
//! **Choices where the reference states nothing** (CLAUDE.md principle 5; ADR 7685 argues each):
//!
//! - **Dash lengths**: pages 665 and 689 name the strokes' shapes, not their lengths. A dash is
//!   three units long, a gap two, a dot round and a unit across, a unit the thickness or one point
//!   where the thickness is less, so a hairline's dashes stay visible.
//! - **The 3-D strokes' shades**: the pages say what each appears to do and nothing of its
//!   colours. Light falls from the top left: the dark shade is the colour halved toward black,
//!   the light one halved toward white. `lowered` shades a closed outline's top and left sides
//!   dark and its bottom and right light, `raised` the other way round; `etched` draws the half of
//!   the thickness left of the path dark and the half right of it light, `embossed` the other way
//!   round. A line and an arc enclose nothing, so `lowered` is drawn as `etched` and `raised` as
//!   `embossed`. A corner takes the shade of the side drawn before it.
//! - **A pattern's interval**: page 806 leaves it to the application. Its strokes are half a point
//!   wide, the edge's default thickness, four points apart.
//! - **A stipple's arrangement**: page 839 gives the rate as the share of the stipple colour in
//!   the blend and leaves the dots unstated; the blend is drawn as the colour it averages to.
//! - **A radial fill's extent**: page 820's "outer edges" are met by the ellipse the region
//!   bounds, reaching the middle of each side; past it the end colour continues to the corners.
//! - **A circular arc's radius**: page 604 makes it "equal to the smaller dimension of the content
//!   region", which would draw a circle twice as wide as the region it is placed in; the circle
//!   is read as that dimension across, the largest the region holds.
//! - **A rectangle that states no edge** is drawn with the defaults' edge: page 38's rule that an
//!   edgeless border is not drawn is stated for a border, and page 598 gives an omitted property
//!   its defaults.

use std::sync::Arc;

use pdf_render::{
    BlendMode, Clip, Color, Command, DisplayList, DisplayListError, FillRule, ImageSource, LineCap,
    LineJoin, Paint, Path, PathCommand, Point, Ramp, Shading, ShadingKind, Stroke as Pen,
    Transform,
};
use pdf_syntax::RepairClass;
use xfa_form::layout::{CaptionGraphic, Cut, Node, PlacedImage, Rect, WidgetFrame};
use xfa_form::template::{
    Border, Cap, Corner, Edge, Figure, Fill, Hand, Hatch, Outline, Rgb, Shade, Slope, Stroke,
    Toward,
};

use super::narrow;

mod barcode;
mod check;
mod picture;

pub(super) use picture::Pictures;

/// The quarter circle's control-point distance for a cubic Bézier, as a fraction of the radius:
/// `4/3 · tan(π/8)`.
const KAPPA: f64 = 0.552_284_749_830_793_4;

/// A pattern's stroke spacing and width, in points (a choice: page 806 leaves the interval to the
/// application).
const HATCH_SPACING: f64 = 4.0;
/// A pattern's stroke width: the edge's default thickness (page 687).
const HATCH_WIDTH: f64 = 0.5;
/// The most strokes one direction of a pattern draws: a region so large that four points apart
/// would pass it is hatched at a wider interval, so a hostile `medium` cannot grow the list without
/// bound.
const MAX_HATCH_LINES: f64 = 4096.0;

/// The fill an open choice list's selected rows are highlighted in, under their text: page 483
/// says "the current selection is indicated by highlighting that item" and states no colour, so
/// this is a choice — a light grey, which leaves text of any dark colour legible (ADR 8406).
const SELECTED: Rgb = [204, 204, 204];

/// Draws `node`'s border, its widget's border and check box, an open list's selected rows, its image, its barcode and its
/// figure into `list`, on a page `height` points tall, under `place`, the node's turn in user
/// space (pages 55 and 732), and returns why its image or its barcode was not drawn where it was
/// not, and the repairs decoding its images made. `pictures` holds what the page's images decode to.
///
/// # Errors
///
/// [`DisplayListError`]: the list would hold more clips than it can number.
pub(super) fn node<'page>(
    list: &mut DisplayList,
    node: &'page Node,
    height: f64,
    place: Transform,
    pictures: &mut Pictures<'page>,
) -> Result<Painted, DisplayListError> {
    let mut painter = Painter {
        list,
        flip: Transform::new(1.0, 0.0, 0.0, -1.0, 0.0, narrow(height)).then(place),
        place,
        repaired: Vec::new(),
    };
    if let Some(border) = &node.border {
        painter.border(border, node.extent, node.cut)?;
    }
    // Pages 38 and 54: the widget's own border lies about the region it fills, inside the
    // field's, and the widget draws on top of both.
    if let Some(widget) = &node.widget {
        if let Some(border) = &widget.border {
            painter.border(border, widget.region, Cut::default())?;
        }
        if let Some(check) = &widget.check {
            painter.check_box(check)?;
        }
        painter.bars(&widget.selected, SELECTED);
        painter.tines(widget);
    }
    let mut refused = node
        .image
        .as_ref()
        .and_then(|image| painter.image(image, height, pictures).err());
    // Chapter 12: a barcode's symbol is its widget's content, drawn on top of the widget's
    // border; a symbol not drawn is said by name.
    if let Some(barcode) = &node.barcode {
        match &barcode.symbol {
            Ok(bars) => painter.bars(bars, barcode.colour),
            Err(refusal) => refused = Some(refusal.to_string()),
        }
    }
    // Pages 643–645: a caption's image or figure lies in the caption's region, beside the
    // content, drawn as a draw's is in its content region.
    match &node.caption_graphic {
        None => {}
        Some(CaptionGraphic::Image(image)) => {
            if let Err(refusal) = painter.image(image, height, pictures) {
                refused.get_or_insert(refusal);
            }
        }
        Some(CaptionGraphic::Figure { figure, region }) => painter.figure(figure, *region)?,
    }
    if let Some(figure) = &node.figure {
        painter.figure(figure, node.content)?;
    }
    Ok(Painted {
        refused,
        repaired: painter.repaired,
    })
}

/// What [`node`] did not draw, and what it repaired to draw the rest.
#[derive(Debug)]
pub(super) struct Painted {
    /// Why its image or its barcode was not drawn, where one was not.
    pub(super) refused: Option<String>,
    /// The repairs decoding its images made, each as its class.
    pub(super) repaired: Vec<&'static RepairClass>,
}

/// Where the commands go, the map from the layout's coordinates into user space they are drawn
/// under, the node's turn in user space, which that map ends with, and the repairs its images'
/// decoding made.
struct Painter<'a> {
    list: &'a mut DisplayList,
    flip: Transform,
    place: Transform,
    repaired: Vec<&'static RepairClass>,
}

/// One stroke of a pen: how far left of the path it lies, how wide it is, and its colour.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mark {
    left: f64,
    width: f64,
    colour: Rgb,
}

impl Painter<'_> {
    /// Draws `figure` in `region` (pages 604, 768 and 824).
    fn figure(&mut self, figure: &Figure, region: Rect) -> Result<(), DisplayListError> {
        match figure {
            Figure::Line { slope, hand, edge } => self.line(region, *slope, *hand, edge),
            Figure::Rectangle(outline) => self.outline(outline, region, Cut::default())?,
            Figure::EllipticArc {
                start,
                sweep,
                circular,
                hand,
                edge,
                fill,
            } => {
                let ellipse = Ellipse::in_region(region, *circular);
                if let Some(fill) = fill {
                    let path = ellipse.path(0.0, *start, *sweep);
                    self.fill(path, region, *fill)?;
                }
                self.arc(&ellipse, *start, *sweep, *hand, edge);
            }
        }
        Ok(())
    }

    /// Draws `image`, decoded once a page, where its `aspect` places it in its region (pages
    /// 750–751).
    fn image<'page>(
        &mut self,
        image: &'page PlacedImage,
        height: f64,
        pictures: &mut Pictures<'page>,
    ) -> Result<(), String> {
        let decoded = pictures.of(&image.content)?;
        self.repaired.extend(decoded.repaired);
        let at = picture::placed(image.content.aspect, decoded.actual, image.region);
        // The unit square, its top row at y = 1, onto the placed rectangle in user space.
        self.list.push(Command::Image {
            image: ImageSource::Decoded(decoded.image.clone()),
            transform: Transform::new(
                narrow(at.w),
                0.0,
                0.0,
                narrow(at.h),
                narrow(at.x),
                narrow(height - at.bottom()),
            )
            .then(self.place),
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        Ok(())
    }

    fn border(&mut self, border: &Border, extent: Rect, cut: Cut) -> Result<(), DisplayListError> {
        if !border.visible {
            return Ok(());
        }
        let margin = border.margin;
        let region = Rect {
            x: extent.x + margin.left,
            y: extent.y + margin.top,
            w: (extent.w - margin.left - margin.right).max(0.0),
            h: (extent.h - margin.top - margin.bottom).max(0.0),
        };
        let open = if border.open { cut } else { Cut::default() };
        self.outline(&border.outline, region, open)
    }

    /// A border's or a rectangle's outline on `region`, open on the sides `open` names.
    fn outline(
        &mut self,
        outline: &Outline,
        region: Rect,
        open: Cut,
    ) -> Result<(), DisplayListError> {
        if let Some(fill) = &outline.fill {
            let path = enclosed(region, outline);
            self.fill(path, region, *fill)?;
        }
        if outline.edges.is_empty() {
            return Ok(());
        }
        let drawn_side = |side: usize| match side {
            0 => !open.above,
            2 => !open.below,
            _ => true,
        };
        let drawn_vertex = |vertex: usize| match vertex {
            0 | 1 => !open.above,
            _ => !open.below,
        };
        for side in 0..4 {
            let Some(edge) = outline.edge(side) else {
                continue;
            };
            if !edge.pen.visible || !drawn_side(side) {
                continue;
            }
            // Pages 38 and 629: drawn clockwise, so the top and left sides are the first seen by
            // light from the top left.
            let dark = matches!(side, 0 | 3);
            for mark in marks(
                edge.pen.thickness,
                edge.pen.stroke,
                edge.pen.colour,
                Some(dark),
            ) {
                let rect = inset(region, along(outline.hand, edge.pen.thickness) - mark.left);
                let next = after(side);
                let direction = direction(side);
                let start = step(
                    vertex(rect, side),
                    direction,
                    radius(outline.corner(side).radius, rect),
                );
                let end = step(
                    vertex(rect, next),
                    direction,
                    -radius(outline.corner(next).radius, rect),
                );
                if (end.0 - start.0) * direction.0 + (end.1 - start.1) * direction.1 <= 0.0 {
                    continue;
                }
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(point(start)));
                path.push(PathCommand::LineTo(point(end)));
                self.stroke(path, mark, edge.pen.stroke, LineCap::Butt, LineJoin::Miter);
            }
        }
        for at in 0..4 {
            let corner = outline.corner(at);
            if !corner.pen.visible || !drawn_vertex(at) {
                continue;
            }
            // The side drawn before the corner: the left side before the top-left one.
            let dark = matches!(at, 0 | 1);
            let join = if corner.round {
                LineJoin::Round
            } else {
                LineJoin::Miter
            };
            for mark in marks(
                corner.pen.thickness,
                corner.pen.stroke,
                corner.pen.colour,
                Some(dark),
            ) {
                let rect = inset(
                    region,
                    along(outline.hand, corner.pen.thickness) - mark.left,
                );
                let path = corner_stroke(rect, at, &corner, mark.width);
                self.stroke(path, mark, corner.pen.stroke, LineCap::Butt, join);
            }
        }
        Ok(())
    }

    /// A comb's tines (XFA 3.3 page 657): "Each tine of the comb is the full height of the field.
    /// Each tine's color and width is that defined for the widget border's third (bottom) edge."
    /// Each is centred on its cell boundary and butt-ended, so that it reaches exactly the
    /// region's top and bottom (ADR 8749); a widget that draws no border draws none.
    fn tines(&mut self, widget: &WidgetFrame) {
        let Some(edge) = widget.comb.and_then(|comb| comb.tine) else {
            return;
        };
        let edge = Edge {
            cap: Cap::Butt,
            ..edge
        };
        for x in widget.tines() {
            let tine = Rect {
                x,
                y: widget.region.y,
                w: 0.0,
                h: widget.region.h,
            };
            self.line(tine, Slope::Down, Hand::Even, &edge);
        }
    }

    fn line(&mut self, region: Rect, slope: Slope, hand: Hand, edge: &Edge) {
        if !edge.pen.visible {
            return;
        }
        let (from, to) = match slope {
            Slope::Down => ((region.x, region.y), (region.right(), region.bottom())),
            Slope::Up => ((region.x, region.bottom()), (region.right(), region.y)),
        };
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        if length <= 0.0 {
            return;
        }
        // Left of the direction of travel, y down: (dx, dy) turned a quarter counterclockwise
        // as the page shows it.
        let normal = ((to.1 - from.1) / length, -(to.0 - from.0) / length);
        let cap = match edge.cap {
            Cap::Square => LineCap::Square,
            Cap::Butt => LineCap::Butt,
            Cap::Round => LineCap::Round,
        };
        for mark in marks(edge.pen.thickness, edge.pen.stroke, edge.pen.colour, None) {
            let left = handed(hand, edge.pen.thickness) + mark.left;
            let mut path = Path::new();
            path.push(PathCommand::MoveTo(point(step(from, normal, left))));
            path.push(PathCommand::LineTo(point(step(to, normal, left))));
            self.stroke(path, mark, edge.pen.stroke, cap, LineJoin::Miter);
        }
    }

    fn arc(&mut self, ellipse: &Ellipse, start: f64, sweep: f64, hand: Hand, edge: &Edge) {
        if !edge.pen.visible {
            return;
        }
        // Page 687: a whole arc is closed and has no ends; a part of one has two.
        let cap = if sweep.abs() >= 360.0 {
            LineCap::Butt
        } else {
            match edge.cap {
                Cap::Square => LineCap::Square,
                Cap::Butt => LineCap::Butt,
                Cap::Round => LineCap::Round,
            }
        };
        for mark in marks(edge.pen.thickness, edge.pen.stroke, edge.pen.colour, None) {
            // Drawn counterclockwise, the left of the path is inside the ellipse (page 604).
            let inward = handed(hand, edge.pen.thickness) + mark.left;
            let path = ellipse.path(inward, start, sweep);
            self.stroke(path, mark, edge.pen.stroke, cap, LineJoin::Round);
        }
    }

    /// Fills `path`, whose bounds are `region`, as `fill` states.
    fn fill(&mut self, path: Path, region: Rect, fill: Fill) -> Result<(), DisplayListError> {
        if !fill.visible {
            return Ok(());
        }
        let path = Arc::new(path);
        let paint = match fill.shade {
            Shade::Solid | Shade::Pattern { .. } => Paint::Solid(colour(fill.colour)),
            Shade::Stipple {
                rate,
                colour: stippled,
            } => Paint::Solid(colour(blend(fill.colour, stippled, rate))),
            Shade::Linear { toward, end } => {
                let (cx, cy) = (region.x + region.w / 2.0, region.y + region.h / 2.0);
                let (from, to) = match toward {
                    Toward::Right => ((region.x, cy), (region.right(), cy)),
                    Toward::Left => ((region.right(), cy), (region.x, cy)),
                    Toward::Bottom => ((cx, region.y), (cx, region.bottom())),
                    Toward::Top => ((cx, region.bottom()), (cx, region.y)),
                };
                shading(
                    ShadingKind::Axial {
                        start: point(from),
                        end: point(to),
                        ramp: ramp(fill.colour, end),
                        extend: (true, true),
                    },
                    Transform::IDENTITY,
                )
            }
            Shade::Radial { to_centre, end } => {
                let (centre, edge) = if to_centre {
                    (end, fill.colour)
                } else {
                    (fill.colour, end)
                };
                shading(
                    ShadingKind::Radial {
                        start: Point::new(0.0, 0.0),
                        start_radius: 0.0,
                        end: Point::new(0.0, 0.0),
                        end_radius: 1.0,
                        ramp: ramp(centre, edge),
                        extend: (true, true),
                    },
                    Transform::new(
                        narrow(region.w / 2.0),
                        0.0,
                        0.0,
                        narrow(region.h / 2.0),
                        narrow(region.x + region.w / 2.0),
                        narrow(region.y + region.h / 2.0),
                    ),
                )
            }
        };
        self.list.push(Command::Fill {
            path: Arc::clone(&path),
            transform: self.flip,
            fill_rule: FillRule::NonZero,
            paint,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        if let Shade::Pattern { hatch, foreground } = fill.shade {
            let clip = self.list.add_clip(Clip {
                path: (*path).clone(),
                transform: self.flip,
                fill_rule: FillRule::NonZero,
                parent: None,
            })?;
            self.list.push(Command::Stroke {
                path: Arc::new(hatching(region, hatch)),
                transform: self.flip,
                stroke: Pen {
                    width: narrow(HATCH_WIDTH),
                    ..Pen::default()
                },
                paint: Paint::Solid(colour(foreground)),
                clip: Some(clip),
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        Ok(())
    }

    /// Strokes `path` with one mark of a pen whose `stroke` decides its dashes.
    fn stroke(&mut self, path: Path, mark: Mark, stroke: Stroke, cap: LineCap, join: LineJoin) {
        let path = Arc::new(path);
        for (dashes, phase, dotted) in dashing(stroke, mark.width) {
            self.list.push(Command::Stroke {
                path: Arc::clone(&path),
                transform: self.flip,
                stroke: Pen {
                    width: narrow(mark.width),
                    adjust: false,
                    cap: if dotted { LineCap::Round } else { cap },
                    join,
                    miter_limit: 10.0,
                    dash_array: dashes.iter().map(|&length| narrow(length)).collect(),
                    dash_phase: narrow(phase),
                },
                paint: Paint::Solid(colour(mark.colour)),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
    }
}

/// A list's shading paint, its kind in the path's own coordinates mapped by `transform`.
fn shading(kind: ShadingKind, transform: Transform) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(kind),
        transform,
        background: None,
        anti_alias: true,
    }))
}

/// A two-colour ramp from `from` to `to`.
fn ramp(from: Rgb, to: Rgb) -> Ramp {
    let (from, to) = (colour(from), colour(to));
    Ramp::sample(|at| Color {
        r: from.r + (to.r - from.r) * at,
        g: from.g + (to.g - from.g) * at,
        b: from.b + (to.b - from.b) * at,
        a: 1.0,
    })
}

/// `over` stippled at `rate` percent onto `under` (page 839: 0 shows only the background, 100
/// only the stipple colour, 50 an equal blend).
fn blend(under: Rgb, over: Rgb, rate: u8) -> Rgb {
    let rate = u16::from(rate.min(100));
    let mix = |under: u8, over: u8| {
        let blended = u16::from(under)
            .saturating_mul(100_u16.saturating_sub(rate))
            .saturating_add(u16::from(over).saturating_mul(rate))
            .saturating_add(50)
            / 100;
        // not a repair: the weights sum to 100, so the blend lies between the two components.
        u8::try_from(blended).unwrap_or(u8::MAX)
    };
    [
        mix(under[0], over[0]),
        mix(under[1], over[1]),
        mix(under[2], over[2]),
    ]
}

/// The marks one pen draws: one at its full thickness, or for the 3-D strokes their shades. A
/// closed outline's side passes `dark`, whether the light falls on it from the top left; a line
/// and an arc pass `None` (the module's choices).
fn marks(thickness: f64, stroke: Stroke, base: Rgb, dark: Option<bool>) -> Vec<Mark> {
    let darker = base.map(|component| component / 2);
    let lighter =
        base.map(|component| component.saturating_add(u8::MAX.saturating_sub(component) / 2));
    let whole = |colour| {
        vec![Mark {
            left: 0.0,
            width: thickness,
            colour,
        }]
    };
    let halves = |left, right| {
        vec![
            Mark {
                left: thickness / 4.0,
                width: thickness / 2.0,
                colour: left,
            },
            Mark {
                left: -thickness / 4.0,
                width: thickness / 2.0,
                colour: right,
            },
        ]
    };
    match (stroke, dark) {
        (Stroke::Lowered, Some(true)) | (Stroke::Raised, Some(false)) => whole(darker),
        (Stroke::Lowered, Some(false)) | (Stroke::Raised, Some(true)) => whole(lighter),
        (Stroke::Lowered | Stroke::Etched, _) => halves(darker, lighter),
        (Stroke::Raised | Stroke::Embossed, _) => halves(lighter, darker),
        _ => whole(base),
    }
}

/// The dash passes a stroke is drawn in: each a dash array, its phase, and whether its dashes are
/// round dots (the module's choice of lengths).
fn dashing(stroke: Stroke, width: f64) -> Vec<(Vec<f64>, f64, bool)> {
    let unit = width.max(1.0);
    match stroke {
        Stroke::Dashed => vec![(vec![3.0 * unit, 2.0 * unit], 0.0, false)],
        Stroke::Dotted => vec![(vec![0.0, 2.0 * unit], 0.0, true)],
        // A dash, a gap, a dot, a gap: the dots' pass starts its period five units in.
        Stroke::DashDot => vec![
            (vec![3.0 * unit, 4.0 * unit], 0.0, false),
            (vec![0.0, 7.0 * unit], 2.0 * unit, true),
        ],
        // A dash, a gap, a dot, a gap, a dot, a gap: the dots at five and seven units.
        Stroke::DashDotDot => vec![
            (vec![3.0 * unit, 6.0 * unit], 0.0, false),
            (vec![0.0, 2.0 * unit, 0.0, 7.0 * unit], 4.0 * unit, true),
        ],
        _ => vec![(Vec::new(), 0.0, false)],
    }
}

/// How far inside a closed outline's path a pen of `thickness` is centred by `hand`: drawn
/// clockwise, `right` lies inside and `left` outside (page 629).
fn along(hand: Hand, thickness: f64) -> f64 {
    -handed(hand, thickness)
}

/// How far left of its path a pen of `thickness` is centred by `hand` (pages 605, 630 and 769).
fn handed(hand: Hand, thickness: f64) -> f64 {
    match hand {
        Hand::Even => 0.0,
        Hand::Left => thickness / 2.0,
        Hand::Right => -thickness / 2.0,
    }
}

/// `region` moved in by `by` on every side, out where `by` is negative.
fn inset(region: Rect, by: f64) -> Rect {
    Rect {
        x: region.x + by,
        y: region.y + by,
        w: (region.w - 2.0 * by).max(0.0),
        h: (region.h - 2.0 * by).max(0.0),
    }
}

/// The direction of side `side` drawn clockwise from the top-left corner, y down: 0 the top, 1
/// the right, 2 the bottom, 3 the left.
fn direction(side: usize) -> (f64, f64) {
    match side % 4 {
        0 => (1.0, 0.0),
        1 => (0.0, 1.0),
        2 => (-1.0, 0.0),
        _ => (0.0, -1.0),
    }
}

/// The side or the corner drawn after `at`, clockwise.
fn after(at: usize) -> usize {
    match at {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 0,
    }
}

/// The side or the corner drawn before `at`, clockwise: the side that ends at corner `at`.
fn before(at: usize) -> usize {
    match at {
        0 => 3,
        1 => 0,
        2 => 1,
        _ => 2,
    }
}

/// Corner `at` of `rect`: 0 top-left, 1 top-right, 2 bottom-right, 3 bottom-left.
fn vertex(rect: Rect, at: usize) -> (f64, f64) {
    match at {
        0 => (rect.x, rect.y),
        1 => (rect.right(), rect.y),
        2 => (rect.right(), rect.bottom()),
        _ => (rect.x, rect.bottom()),
    }
}

/// A corner's radius on `rect`, no more than half its shorter side, so that two corners of a
/// side never overlap.
fn radius(radius: f64, rect: Rect) -> f64 {
    radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0)
}

fn step((x, y): (f64, f64), (dx, dy): (f64, f64), by: f64) -> (f64, f64) {
    (x + dx * by, y + dy * by)
}

fn point((x, y): (f64, f64)) -> Point {
    Point::new(narrow(x), narrow(y))
}

/// The segments of corner `at` of `rect` from the end of the side before it to the start of the
/// side after it (pages 664–665), appended to `path`.
fn corner_shape(path: &mut Path, rect: Rect, at: usize, corner: &Corner) {
    let r = radius(corner.radius, rect);
    let v = vertex(rect, at);
    let incoming = direction(before(at));
    let outgoing = direction(at);
    let a = step(v, incoming, -r);
    let b = step(v, outgoing, r);
    match (corner.round, corner.inverted) {
        (false, false) => {
            path.push(PathCommand::LineTo(point(v)));
            path.push(PathCommand::LineTo(point(b)));
        }
        (false, true) => {
            path.push(PathCommand::LineTo(point(step(a, outgoing, r))));
            path.push(PathCommand::LineTo(point(b)));
        }
        (true, false) => path.push(PathCommand::CurveTo(
            point(step(a, incoming, KAPPA * r)),
            point(step(b, outgoing, -KAPPA * r)),
            point(b),
        )),
        (true, true) => path.push(PathCommand::CurveTo(
            point(step(a, outgoing, KAPPA * r)),
            point(step(b, incoming, -KAPPA * r)),
            point(b),
        )),
    }
}

/// The stroked path of corner `at`: its shape between the two trimmed ends, or where its radius
/// is zero the vertex itself, reached from half the stroke's width along each side so that the
/// join covers it.
fn corner_stroke(rect: Rect, at: usize, corner: &Corner, width: f64) -> Path {
    let mut path = Path::new();
    let r = radius(corner.radius, rect);
    let v = vertex(rect, at);
    let incoming = direction(before(at));
    let outgoing = direction(at);
    if r > 0.0 {
        path.push(PathCommand::MoveTo(point(step(v, incoming, -r))));
        corner_shape(&mut path, rect, at, corner);
    } else {
        let reach = width / 2.0;
        path.push(PathCommand::MoveTo(point(step(v, incoming, -reach))));
        path.push(PathCommand::LineTo(point(v)));
        path.push(PathCommand::LineTo(point(step(v, outgoing, reach))));
    }
    path
}

/// The region `outline` encloses on `rect`, its corners shaped as it states.
fn enclosed(rect: Rect, outline: &Outline) -> Path {
    let mut path = Path::new();
    let first = radius(outline.corner(0).radius, rect);
    path.push(PathCommand::MoveTo(point(step(
        vertex(rect, 0),
        direction(0),
        first,
    ))));
    for at in [1, 2, 3, 0] {
        let corner = outline.corner(at);
        let r = radius(corner.radius, rect);
        path.push(PathCommand::LineTo(point(step(
            vertex(rect, at),
            direction(before(at)),
            -r,
        ))));
        corner_shape(&mut path, rect, at, &corner);
    }
    path.push(PathCommand::Close);
    path
}

/// A pattern's strokes across `region` (pages 806–807), which the fill's clip then bounds.
fn hatching(region: Rect, hatch: Hatch) -> Path {
    let mut path = Path::new();
    let mut lines = |direction: (f64, f64)| {
        // The strokes run along `direction`; they are spaced along its normal, across the
        // region's whole projection onto it.
        let normal = (-direction.1, direction.0);
        let corners = [0, 1, 2, 3].map(|at| vertex(region, at));
        let across = corners.map(|(x, y)| x * normal.0 + y * normal.1);
        let along = corners.map(|(x, y)| x * direction.0 + y * direction.1);
        let (low, high) = (min(across), max(across));
        let (first, last) = (min(along), max(along));
        let spacing = HATCH_SPACING.max((high - low) / MAX_HATCH_LINES);
        let mut offset = low + spacing;
        while offset < high {
            let at = |t: f64| {
                (
                    normal.0 * offset + direction.0 * t,
                    normal.1 * offset + direction.1 * t,
                )
            };
            path.push(PathCommand::MoveTo(point(at(first))));
            path.push(PathCommand::LineTo(point(at(last))));
            offset += spacing;
        }
    };
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    match hatch {
        Hatch::Horizontal => lines((1.0, 0.0)),
        Hatch::Vertical => lines((0.0, 1.0)),
        Hatch::CrossHatch => {
            lines((1.0, 0.0));
            lines((0.0, 1.0));
        }
        // Top left to bottom right, y down.
        Hatch::DiagonalLeft => lines((diagonal, diagonal)),
        Hatch::DiagonalRight => lines((diagonal, -diagonal)),
        Hatch::CrossDiagonal => {
            lines((diagonal, diagonal));
            lines((diagonal, -diagonal));
        }
    }
    path
}

fn min(values: [f64; 4]) -> f64 {
    values.into_iter().fold(f64::INFINITY, f64::min)
}

fn max(values: [f64; 4]) -> f64 {
    values.into_iter().fold(f64::NEG_INFINITY, f64::max)
}

/// The ellipse an arc follows: its centre and its two radii.
struct Ellipse {
    centre: (f64, f64),
    radii: (f64, f64),
}

impl Ellipse {
    /// The ellipse `region` bounds, or where `circular` the largest circle it holds about the
    /// same centre (page 604, and the module's reading of its radius).
    fn in_region(region: Rect, circular: bool) -> Self {
        let (mut rx, mut ry) = (region.w / 2.0, region.h / 2.0);
        if circular {
            let r = rx.min(ry);
            (rx, ry) = (r, r);
        }
        Self {
            centre: (region.x + region.w / 2.0, region.y + region.h / 2.0),
            radii: (rx, ry),
        }
    }

    /// The arc `inward` points inside the ellipse, from `start` through `sweep` degrees
    /// counterclockwise as the page shows it (page 37), a cubic Bézier for each quarter or less.
    fn path(&self, inward: f64, start: f64, sweep: f64) -> Path {
        let (rx, ry) = (
            (self.radii.0 - inward).max(0.0),
            (self.radii.1 - inward).max(0.0),
        );
        let whole = sweep.abs() >= 360.0;
        // not a repair: page 604 states no bound; a sweep past a whole turn retraces the ellipse.
        let sweep = sweep.clamp(-360.0, 360.0).to_radians();
        let start = start.to_radians();
        // y down: counterclockwise on the page is the angle's sine subtracted.
        let at = |(u, v): (f64, f64)| point((self.centre.0 + rx * u, self.centre.1 - ry * v));
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(at((start.cos(), start.sin()))));
        let quarter = std::f64::consts::FRAC_PI_2;
        let mut from = start;
        let mut left = sweep;
        while left.abs() > 1e-9 {
            let delta = left.signum() * left.abs().min(quarter);
            let to = from + delta;
            let k = 4.0 / 3.0 * (delta / 4.0).tan();
            let (s0, c0) = from.sin_cos();
            let (s1, c1) = to.sin_cos();
            path.push(PathCommand::CurveTo(
                at((c0 - k * s0, s0 + k * c0)),
                at((c1 + k * s1, s1 - k * c1)),
                at((c1, s1)),
            ));
            from = to;
            left -= delta;
        }
        if whole {
            path.push(PathCommand::Close);
        }
        path
    }
}

/// Page 656's sRGB components as the list's opaque colour.
fn colour(rgb: Rgb) -> Color {
    super::colour(rgb)
}

#[cfg(test)]
mod tests;
