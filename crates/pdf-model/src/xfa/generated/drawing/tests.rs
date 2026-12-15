//! Borders, fills and figures drawn as XFA 3.3's pages place them, each expected coordinate
//! derived from the page named and turned from the layout's y-down page into user space's y-up
//! on a page 100 points tall (page 267, §8.3.2.3). Where the pages state nothing, the test names
//! the module's choice it checks.

use pdf_render::{
    Color, Command, DisplayList, LineCap, Paint, PathCommand, Point, ShadingKind, Size,
};
use xfa_form::layout::{Cut, Node, Rect, Source};
use xfa_form::template::{
    Border, Corner, Edge, Figure, Fill, Hand, Hatch, Outline, Pen, Shade, Slope, Stroke, Toward,
};

const HEIGHT: f64 = 100.0;

fn region() -> Rect {
    Rect {
        x: 10.0,
        y: 20.0,
        w: 60.0,
        h: 40.0,
    }
}

fn drawn(border: Option<Border>, figure: Option<Figure>, cut: Cut) -> DisplayList {
    let mut list = DisplayList::new(Size::new(100.0, 100.0));
    let node = Node {
        source: Source::Draw(0),
        parent: Some(0),
        extent: region(),
        content: region(),
        visible: true,
        text: Vec::new(),
        border,
        figure,
        cut,
    };
    super::node(&mut list, &node, HEIGHT).expect("drawn");
    list
}

fn edge(thickness: f64) -> Edge {
    Edge {
        pen: Pen {
            thickness,
            ..Pen::default()
        },
        ..Edge::default()
    }
}

fn border(outline: Outline) -> Border {
    Border {
        outline,
        open: false,
        margin: xfa_form::template::Margin::default(),
        visible: true,
    }
}

/// A stroke's ends in user space, its width, colour, dashes and cap.
#[derive(Debug)]
struct Drawn {
    from: Point,
    to: Point,
    width: f32,
    colour: Color,
    dashes: Vec<f32>,
    cap: LineCap,
    curved: bool,
}

fn strokes(list: &DisplayList) -> Vec<Drawn> {
    list.commands()
        .iter()
        .filter_map(|command| match command {
            Command::Stroke {
                path,
                transform,
                stroke,
                paint: Paint::Solid(colour),
                ..
            } => {
                let ends: Vec<Point> = path
                    .commands()
                    .iter()
                    .filter_map(|step| match *step {
                        PathCommand::MoveTo(at)
                        | PathCommand::LineTo(at)
                        | PathCommand::CurveTo(_, _, at) => Some(at),
                        PathCommand::Close => None,
                    })
                    .map(|at| transform.apply(at))
                    .collect();
                Some(Drawn {
                    from: *ends.first()?,
                    to: *ends.last()?,
                    width: stroke.width,
                    colour: *colour,
                    dashes: stroke.dash_array.clone(),
                    cap: stroke.cap,
                    curved: path
                        .commands()
                        .iter()
                        .any(|step| matches!(step, PathCommand::CurveTo(..))),
                })
            }
            _ => None,
        })
        .collect()
}

fn fills(list: &DisplayList) -> Vec<&Paint> {
    list.commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { paint, .. } => Some(paint),
            _ => None,
        })
        .collect()
}

fn at(x: f64, y: f64) -> Point {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "test coordinates are small"
    )]
    Point::new(x as f32, (HEIGHT - y) as f32)
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
}

fn grey(level: f32) -> Color {
    Color {
        r: level,
        g: level,
        b: level,
        a: 1.0,
    }
}

/// Pages 38 and 629: the edges run clockwise from the top-left corner, top, right, bottom, left;
/// `even` centres the thickness on the outline, `right` puts it inside and `left` outside.
#[test]
fn a_border_s_edges_run_clockwise_and_hand_places_their_thickness() {
    let r = region();
    for (hand, shift) in [(Hand::Even, 0.0), (Hand::Right, 1.0), (Hand::Left, -1.0)] {
        let list = drawn(
            Some(border(Outline {
                edges: vec![edge(2.0)],
                hand,
                ..Outline::default()
            })),
            None,
            Cut::default(),
        );
        let edges: Vec<_> = strokes(&list)
            .into_iter()
            .filter(|s| !s.curved)
            .take(4)
            .collect();
        let top = edges.first().expect("a top edge");
        assert!(
            near(top.from, at(r.x + shift, r.y + shift)),
            "{hand:?} {top:?}"
        );
        assert!(
            near(top.to, at(r.right() - shift, r.y + shift)),
            "{hand:?} {top:?}"
        );
        let left = edges.get(3).expect("a left edge");
        assert!(
            near(left.from, at(r.x + shift, r.bottom() - shift)),
            "{hand:?} {left:?}"
        );
        assert!(
            near(left.to, at(r.x + shift, r.y + shift)),
            "{hand:?} {left:?}"
        );
        assert!(
            edges
                .iter()
                .all(|s| (s.width - 2.0).abs() < 1e-6 && s.cap == LineCap::Butt)
        );
    }
}

/// Page 38: fewer than four edges reuse the last; page 688: an invisible edge is not drawn;
/// page 38: with no corner stated every corner takes the defaults, half a point (page 665).
#[test]
fn a_border_reuses_its_last_edge_and_skips_an_invisible_one() {
    let mut hidden = edge(1.0);
    hidden.pen.visible = false;
    let list = drawn(
        Some(border(Outline {
            edges: vec![edge(3.0), hidden],
            ..Outline::default()
        })),
        None,
        Cut::default(),
    );
    let widths: Vec<f32> = strokes(&list).iter().map(|s| s.width).collect();
    assert_eq!(widths, [3.0, 0.5, 0.5, 0.5, 0.5]);
}

/// Pages 664 and 687: each edge is trimmed back by the radius of the corner at each end, and a
/// round corner is a curve from one trimmed end to the other.
#[test]
fn a_corner_s_radius_trims_the_edges_and_a_round_corner_curves() {
    let r = region();
    let list = drawn(
        Some(border(Outline {
            edges: vec![edge(1.0)],
            corners: vec![Corner {
                round: true,
                radius: 5.0,
                ..Corner::default()
            }],
            ..Outline::default()
        })),
        None,
        Cut::default(),
    );
    let drawn = strokes(&list);
    let top = drawn.first().expect("a top edge");
    assert!(near(top.from, at(r.x + 5.0, r.y)) && near(top.to, at(r.right() - 5.0, r.y)));
    let corners: Vec<_> = drawn.iter().filter(|s| s.curved).collect();
    assert_eq!(corners.len(), 4);
    let top_right = corners.get(1).expect("the top-right corner");
    assert!(
        near(top_right.from, at(r.right() - 5.0, r.y)),
        "{top_right:?}"
    );
    assert!(
        near(top_right.to, at(r.right(), r.y + 5.0)),
        "{top_right:?}"
    );
}

/// Page 629: `break="open"` leaves the border open where a cut passed through the object — the
/// top edge and its two corners of a piece that continues an earlier one — and `close` keeps it.
#[test]
fn an_open_border_is_open_where_the_object_was_cut() {
    let outline = Outline {
        edges: vec![edge(1.0)],
        ..Outline::default()
    };
    let cut = Cut {
        above: true,
        below: false,
    };
    let mut open = border(outline.clone());
    open.open = true;
    let r = region();
    let list = drawn(Some(open), None, cut);
    let drawn = strokes(&list);
    assert_eq!(drawn.len(), 3 + 2, "three edges and the two bottom corners");
    assert!(
        drawn
            .iter()
            .all(|s| !near(s.from, at(r.x, r.y)) || !near(s.to, at(r.right(), r.y)))
    );
    let list = drawn_closed(outline, cut);
    assert_eq!(strokes(&list).len(), 4 + 4);
}

fn drawn_closed(outline: Outline, cut: Cut) -> DisplayList {
    drawn(Some(border(outline)), None, cut)
}

/// Page 38: a border that states no edge is not stroked and is still filled; page 734: a fill's
/// colour, a solid fill its colour alone.
#[test]
fn a_border_without_edges_is_only_filled() {
    let list = drawn_closed(
        Outline {
            fill: Some(Fill {
                colour: [255, 0, 0],
                shade: Shade::Solid,
                visible: true,
            }),
            ..Outline::default()
        },
        Cut::default(),
    );
    assert!(strokes(&list).is_empty());
    assert_eq!(
        fills(&list),
        [&Paint::Solid(Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0
        })]
    );
}

fn filled(shade: Shade) -> DisplayList {
    drawn_closed(
        Outline {
            fill: Some(Fill {
                colour: [255, 255, 255],
                shade,
                visible: true,
            }),
            ..Outline::default()
        },
        Cut::default(),
    )
}

/// Pages 770–771: `toRight` starts at the left side and ends at the right, the fill's colour
/// first and the linear's last.
#[test]
fn a_linear_fill_runs_from_side_to_side() {
    let r = region();
    let list = filled(Shade::Linear {
        toward: Toward::Right,
        end: [0, 0, 0],
    });
    let [Paint::Shading(shading)] = fills(&list)[..] else {
        panic!("one shaded fill");
    };
    let ShadingKind::Axial {
        start, end, ramp, ..
    } = &*shading.kind
    else {
        panic!("axial");
    };
    let mid = r.y + r.h / 2.0;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "test coordinates are small"
    )]
    let expected = (
        Point::new(r.x as f32, mid as f32),
        Point::new(r.right() as f32, mid as f32),
    );
    assert_eq!((*start, *end), expected);
    assert_eq!(ramp.colour_at(0.0), grey(1.0));
    assert_eq!(ramp.colour_at(1.0), grey(0.0));
}

/// Page 820: `toCenter` puts the radial's colour at the centre and the fill's at the edges; the
/// ellipse the region bounds meets its sides (the module's choice).
#[test]
fn a_radial_fill_runs_between_the_centre_and_the_edges() {
    let r = region();
    let list = filled(Shade::Radial {
        to_centre: true,
        end: [0, 0, 0],
    });
    let [Paint::Shading(shading)] = fills(&list)[..] else {
        panic!("one shaded fill");
    };
    let ShadingKind::Radial { ramp, .. } = &*shading.kind else {
        panic!("radial");
    };
    assert_eq!(ramp.colour_at(0.0), grey(0.0));
    assert_eq!(ramp.colour_at(1.0), grey(1.0));
    let t = shading.transform;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "test coordinates are small"
    )]
    let expected = (
        (r.w / 2.0) as f32,
        (r.h / 2.0) as f32,
        (r.x + r.w / 2.0) as f32,
    );
    assert_eq!((t.a, t.d, t.e), expected);
}

/// Pages 806–807: a pattern is its strokes in the foreground colour over the fill's colour,
/// bounded by the fill's region; page 839: a stipple at rate 50 is an equal blend.
#[test]
fn a_pattern_strokes_over_its_background_and_a_stipple_blends() {
    let list = filled(Shade::Pattern {
        hatch: Hatch::Horizontal,
        foreground: [0, 0, 0],
    });
    assert_eq!(fills(&list), [&Paint::Solid(grey(1.0))]);
    let hatch: Vec<_> = list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Stroke { clip, path, .. } => Some((clip.is_some(), path.commands().len())),
            _ => None,
        })
        .collect();
    // Forty points tall, a stroke every four points: nine strokes, each a move and a line.
    assert_eq!(hatch, [(true, 18)]);
    let list = filled(Shade::Stipple {
        rate: 50,
        colour: [0, 0, 0],
    });
    assert_eq!(fills(&list), [&Paint::Solid(grey(128.0 / 255.0))]);
}

/// The module's choices for the 3-D strokes: `lowered` shades the top side dark and the bottom
/// light; and for the dashes: three units on, two off.
#[test]
fn a_lowered_border_is_shaded_and_a_dashed_edge_is_dashed() {
    let mut lowered = edge(2.0);
    lowered.pen.stroke = Stroke::Lowered;
    lowered.pen.colour = [200, 200, 200];
    let list = drawn_closed(
        Outline {
            edges: vec![lowered],
            ..Outline::default()
        },
        Cut::default(),
    );
    let drawn = strokes(&list);
    assert_eq!(drawn.first().map(|s| s.colour), Some(grey(100.0 / 255.0)));
    assert_eq!(drawn.get(2).map(|s| s.colour), Some(grey(227.0 / 255.0)));
    let mut dashed = edge(2.0);
    dashed.pen.stroke = Stroke::Dashed;
    let list = drawn_closed(
        Outline {
            edges: vec![dashed],
            ..Outline::default()
        },
        Cut::default(),
    );
    assert_eq!(
        strokes(&list).first().map(|s| s.dashes.clone()),
        Some(vec![6.0, 4.0])
    );
}

/// Page 769: `\` runs from the top-left corner to the bottom-right and `/` from the bottom-left
/// to the top-right; page 687: the cap is square where none is stated; pages 769 and 605: `left`
/// puts the thickness left of the direction of travel.
#[test]
fn a_line_runs_by_its_slope_and_hand() {
    let r = region();
    let line = |slope, hand| {
        let list = drawn(
            None,
            Some(Figure::Line {
                slope,
                hand,
                edge: edge(2.0),
            }),
            Cut::default(),
        );
        let mut drawn = strokes(&list);
        assert_eq!(drawn.len(), 1);
        drawn.remove(0)
    };
    let down = line(Slope::Down, Hand::Even);
    assert!(near(down.from, at(r.x, r.y)) && near(down.to, at(r.right(), r.bottom())));
    assert_eq!(down.cap, LineCap::Square);
    let up = line(Slope::Up, Hand::Even);
    assert!(near(up.from, at(r.x, r.bottom())) && near(up.to, at(r.right(), r.y)));
    // A horizontal-free check: left of a line running down and right is up and right on the
    // page, one point (half the thickness) along the normal.
    let left = line(Slope::Down, Hand::Left);
    let length = r.w.hypot(r.h);
    let (nx, ny) = (r.h / length, -r.w / length);
    assert!(near(left.from, at(r.x + nx, r.y + ny)), "{left:?}");
}

/// Pages 37 and 604: an arc starts at `startAngle`, counterclockwise from the x axis, and sweeps
/// `sweepAngle`; a whole one is closed; `circular` makes it a circle the region's smaller
/// dimension across (the module's reading); its fill is drawn under it.
#[test]
fn an_arc_sweeps_counterclockwise_from_its_start() {
    let r = region();
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let arc = |start, sweep, circular, fill| {
        drawn(
            None,
            Some(Figure::EllipticArc {
                start,
                sweep,
                circular,
                hand: Hand::Even,
                edge: edge(1.0),
                fill,
            }),
            Cut::default(),
        )
    };
    let list = arc(0.0, 90.0, false, None);
    let quarter = strokes(&list);
    let quarter = quarter.first().expect("a stroke");
    assert!(near(quarter.from, at(cx + r.w / 2.0, cy)), "{quarter:?}");
    assert!(near(quarter.to, at(cx, cy - r.h / 2.0)), "{quarter:?}");
    assert_eq!(quarter.cap, LineCap::Square);
    let list = arc(
        90.0,
        360.0,
        true,
        Some(Fill {
            colour: [0, 0, 0],
            shade: Shade::Solid,
            visible: true,
        }),
    );
    assert_eq!(fills(&list).len(), 1);
    let whole = strokes(&list);
    let whole = whole.first().expect("a stroke");
    assert!(near(whole.from, at(cx, cy - r.h / 2.0)), "{whole:?}");
    assert_eq!(whole.cap, LineCap::Butt);
}

/// Page 824: a rectangle is drawn as a border's outline on the content region; one with no edge
/// takes the defaults' (the module's choice, page 598).
#[test]
fn a_rectangle_is_an_outline_on_the_content_region() {
    let list = drawn(
        None,
        Some(Figure::Rectangle(Outline {
            edges: vec![Edge::default()],
            ..Outline::default()
        })),
        Cut::default(),
    );
    assert_eq!(strokes(&list).len(), 8);
}
