//! Borders, fills and figures drawn as XFA 3.3's pages place them, each expected coordinate
//! derived from the page named and turned from the layout's y-down page into user space's y-up
//! on a page 100 points tall (page 267, §8.3.2.3). Where the pages state nothing, the test names
//! the module's choice it checks.

use pdf_render::ImageSource;
use pdf_render::{
    Color, Command, DisplayList, LineCap, Paint, PathCommand, Point, ShadingKind, Size, Transform,
};
use xfa_form::layout::{
    BarcodeRefusal, CaptionGraphic, CheckBox, CombFrame, Cut, Node, PlacedBarcode, PlacedImage,
    Rect, Source, WidgetFrame,
};
use xfa_form::template::{
    Aspect, Border, Corner, Edge, Figure, Fill, Hand, Hatch, ImageContent, Mark, Outline, Pen,
    Shade, Shape, Slope, Stroke, Toward,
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
        widget: None,
        image: None,
        caption_graphic: None,
        barcode: None,
        turn: None,
    };
    super::node(
        &mut list,
        &node,
        HEIGHT,
        Transform::IDENTITY,
        &mut super::Pictures::new(),
    )
    .expect("drawn");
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

/// Pages 643–645: a caption's figure is drawn in the caption's region, which the layout gives,
/// and not in the node's content region: a line runs corner to corner of it by its slope (page
/// 769), and the node's own content region holds nothing drawn.
#[test]
fn a_caption_s_line_runs_across_the_caption_s_region() {
    let caption = Rect {
        x: 50.0,
        y: 5.0,
        w: 20.0,
        h: 10.0,
    };
    let mut list = DisplayList::new(Size::new(100.0, 100.0));
    let node = Node {
        source: Source::Draw(0),
        parent: Some(0),
        extent: region(),
        content: region(),
        visible: true,
        text: Vec::new(),
        border: None,
        figure: None,
        cut: Cut::default(),
        widget: None,
        image: None,
        caption_graphic: Some(CaptionGraphic::Figure {
            figure: Figure::Line {
                slope: Slope::Down,
                hand: Hand::Even,
                edge: edge(2.0),
            },
            region: caption,
        }),
        barcode: None,
        turn: None,
    };
    super::node(
        &mut list,
        &node,
        HEIGHT,
        Transform::IDENTITY,
        &mut super::Pictures::new(),
    )
    .expect("drawn");
    let drawn = strokes(&list);
    assert_eq!(drawn.len(), 1);
    let line = drawn.first().expect("one stroke");
    assert!(
        near(line.from, at(caption.x, caption.y))
            && near(line.to, at(caption.right(), caption.bottom())),
        "{line:?}"
    );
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

/// A field node holding `widget` and `image` in [`region`].
fn field(widget: Option<WidgetFrame>, image: Option<PlacedImage>) -> (DisplayList, Option<String>) {
    let mut list = DisplayList::new(Size::new(100.0, 100.0));
    let node = Node {
        source: Source::Draw(0),
        parent: Some(0),
        extent: region(),
        content: region(),
        visible: true,
        text: Vec::new(),
        border: None,
        figure: None,
        cut: Cut::default(),
        widget,
        image,
        caption_graphic: None,
        barcode: None,
        turn: None,
    };
    let refused = super::node(
        &mut list,
        &node,
        HEIGHT,
        Transform::IDENTITY,
        &mut super::Pictures::new(),
    )
    .expect("drawn")
    .refused;
    (list, refused)
}

fn check_box(shape: Shape, mark: Mark, asserted: bool) -> WidgetFrame {
    WidgetFrame {
        region: region(),
        border: None,
        check: Some(CheckBox {
            region: Rect {
                x: 10.0,
                y: 20.0,
                w: 10.0,
                h: 10.0,
            },
            shape,
            mark,
            asserted,
            colour: [0, 0, 255],
        }),
        selected: Vec::new(),
        comb: None,
    }
}

/// Page 483: an open list's selected row is highlighted, filled in the light grey ADR 8406 chose.
#[test]
fn an_open_list_s_selected_row_is_filled() {
    let (list, _) = field(
        Some(WidgetFrame {
            region: region(),
            border: None,
            check: None,
            selected: vec![Rect {
                x: 10.0,
                y: 30.0,
                w: 60.0,
                h: 12.0,
            }],
            comb: None,
        }),
        None,
    );
    assert_eq!(fills(&list), [&Paint::Solid(grey(204.0 / 255.0))]);
}

/// Pages 38 and 54: a widget's own border lies about the region it fills.
#[test]
fn a_widget_s_border_frames_its_region() {
    let (list, _) = field(
        Some(WidgetFrame {
            region: region(),
            border: Some(border(Outline {
                edges: vec![edge(1.0)],
                ..Outline::default()
            })),
            check: None,
            selected: Vec::new(),
            comb: None,
        }),
        None,
    );
    // Four sides and their four default corners (page 38), the top from (10, 80) to (70, 80) in
    // user space.
    let drawn = strokes(&list);
    assert_eq!(drawn.len(), 8);
    assert!(
        drawn
            .iter()
            .any(|stroke| (stroke.from.y - 80.0).abs() < 1e-6 && (stroke.to.y - 80.0).abs() < 1e-6)
    );
}

/// XFA 3.3 page 657: "Each tine of the comb is the full height of the field. Each tine's color and
/// width is that defined for the widget border's third (bottom) edge." Three cells across the
/// 60-point region stand two tines, 20 points apart, butt-ended at its top and bottom (ADR 8749);
/// a comb whose widget draws no border draws no tine.
#[test]
fn a_comb_s_tines_are_its_border_s_bottom_edge_across_the_full_height() {
    let comb = |tine| WidgetFrame {
        region: region(),
        border: None,
        check: None,
        selected: Vec::new(),
        comb: Some(CombFrame { cells: 3, tine }),
    };
    let (list, _) = field(Some(comb(Some(edge(2.0)))), None);
    let drawn = strokes(&list);
    assert_eq!(drawn.len(), 2, "{drawn:?}");
    for (stroke, x) in drawn.iter().zip([30.0, 50.0]) {
        assert!((stroke.from.x - x).abs() < 1e-4 && (stroke.to.x - x).abs() < 1e-4);
        assert!((stroke.from.y - 80.0).abs() < 1e-4 && (stroke.to.y - 40.0).abs() < 1e-4);
        assert_eq!(stroke.width, 2.0);
        assert_eq!(stroke.cap, LineCap::Butt);
    }
    let (bare, _) = field(Some(comb(None)), None);
    assert!(strokes(&bare).is_empty());
}

/// Page 651 and the module's choices: an unasserted box is its outline alone, half a point of
/// black inside its square; asserted, a square's default mark is a cross in the font's colour.
#[test]
fn a_check_box_draws_its_outline_and_its_mark_when_asserted() {
    let (off, _) = field(Some(check_box(Shape::Square, Mark::Default, false)), None);
    let outline = strokes(&off);
    assert_eq!(outline.len(), 1);
    assert_eq!(outline[0].width, 0.5);
    let (on, _) = field(Some(check_box(Shape::Square, Mark::Default, true)), None);
    let marked = strokes(&on);
    assert_eq!(marked.len(), 2);
    assert_eq!(marked[1].width, 1.0);
    assert_eq!(marked[1].colour.b, 1.0);
}

/// Page 651: the filled marks — circle, square, diamond and star — are one fill each, the outline
/// still stroked.
#[test]
fn a_filled_mark_is_one_fill_over_its_outline() {
    for mark in [Mark::Circle, Mark::Square, Mark::Diamond, Mark::Star] {
        let (list, _) = field(Some(check_box(Shape::Round, mark, true)), None);
        let fills = list
            .commands()
            .iter()
            .filter(|command| matches!(command, Command::Fill { .. }))
            .count();
        assert_eq!((mark, fills, strokes(&list).len()), (mark, 1, 1));
    }
}

/// A 2 by 1 PNG, red then green, at 72 samples an inch.
fn png() -> String {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("a header");
        writer
            .write_image_data(&[255, 0, 0, 0, 255, 0])
            .expect("written");
    }
    encoded(&bytes)
}

/// RFC 2045's base64 of `bytes`, padded.
fn encoded(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut word = [0_u8; 3];
        word[..chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes([0, word[0], word[1], word[2]]);
        for (at, shift) in [18_u32, 12, 6, 0].into_iter().enumerate() {
            if at <= chunk.len() {
                out.push(char::from(ALPHABET[((bits >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn image(aspect: Aspect, data: String) -> PlacedImage {
    PlacedImage {
        content: ImageContent {
            aspect,
            content_type: Some("image/png".to_owned()),
            data,
            ..ImageContent::default()
        },
        region: region(),
    }
}

/// Page 750: `fit` scales an image proportionally to the largest size inside the region — a 2 by 1
/// image in a 60 by 40 region is 60 by 30 — placed at the region's top-left corner (the module's
/// choice), its unit square mapped there in user space.
#[test]
fn a_fitted_png_is_drawn_at_the_largest_size_the_region_holds() {
    let (list, refused) = field(None, Some(image(Aspect::Fit, png())));
    assert_eq!(refused, None);
    let placed = list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Image {
                image, transform, ..
            } => Some((image.clone(), *transform)),
            _ => None,
        })
        .expect("the image is drawn");
    let ImageSource::Decoded(raster) = placed.0 else {
        panic!("a decoded raster");
    };
    assert_eq!((raster.width, raster.height), (2, 1));
    assert_eq!(&raster.data[..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
    let t = placed.1;
    assert_eq!((t.a, t.d, t.e, t.f), (60.0, 30.0, 10.0, 50.0));
}

/// Page 750's five aspects, for a 2 by 1 point image in a 60 by 40 region.
#[test]
fn each_aspect_maps_the_image_as_page_750_says() {
    let placed = |aspect| super::picture::placed(aspect, (2.0, 1.0), region());
    let size = |rect: Rect| (rect.w, rect.h);
    assert_eq!(size(placed(Aspect::Fit)), (60.0, 30.0));
    assert_eq!(size(placed(Aspect::Actual)), (2.0, 1.0));
    assert_eq!(size(placed(Aspect::Width)), (60.0, 30.0));
    assert_eq!(size(placed(Aspect::Height)), (80.0, 40.0));
    assert_eq!(size(placed(Aspect::Stretched)), (60.0, 40.0));
}

/// Page 751 and the sandbox: an external `href` is never fetched, a kind not decoded is refused
/// by its content type, and neither is drawn.
#[test]
fn an_external_or_undecoded_image_is_refused_by_name() {
    let mut external = image(Aspect::Fit, png());
    external.content.href = Some("http://example.com/a.png".to_owned());
    let (list, refused) = field(None, Some(external));
    assert!(refused.is_some_and(|why| why.contains("never fetched")));
    assert_eq!(list.commands().len(), 0);
    let mut unknown = image(Aspect::Fit, encoded(b"\0\0\0\x0cjP  "));
    unknown.content.content_type = Some("image/jp2".to_owned());
    let (_, refused) = field(None, Some(unknown));
    assert!(refused.is_some_and(|why| why.contains("image/jp2")));
    // A GIF cut inside its screen descriptor is refused in the decoder's words.
    let mut cut = image(Aspect::Fit, "R0lGODlhAQABAAAAACw=".to_owned());
    cut.content.content_type = Some("image/gif".to_owned());
    let (_, refused) = field(None, Some(cut));
    assert!(refused.is_some_and(|why| why.contains("a GIF that ends inside a block")));
}

fn barcode(symbol: Result<Vec<Rect>, BarcodeRefusal>) -> (DisplayList, Option<String>) {
    let mut list = DisplayList::new(Size::new(100.0, 100.0));
    let node = Node {
        source: Source::Draw(0),
        parent: Some(0),
        extent: region(),
        content: region(),
        visible: true,
        text: Vec::new(),
        border: None,
        figure: None,
        cut: Cut::default(),
        widget: None,
        image: None,
        caption_graphic: None,
        barcode: Some(PlacedBarcode {
            symbol,
            colour: [0, 0, 255],
        }),
        turn: None,
    };
    let refused = super::node(
        &mut list,
        &node,
        HEIGHT,
        Transform::IDENTITY,
        &mut super::Pictures::new(),
    )
    .expect("drawn")
    .refused;
    (list, refused)
}

/// XFA 3.3 chapter 12: a barcode's bars, placed by the layout, are filled in one path of one
/// closed rectangle each, in the colour the layout gave them; turned into user space on a page
/// 100 points tall.
#[test]
fn a_barcode_s_bars_are_filled_where_the_layout_placed_them() {
    let bars = vec![
        Rect {
            x: 10.0,
            y: 20.0,
            w: 1.0,
            h: 30.0,
        },
        Rect {
            x: 13.0,
            y: 20.0,
            w: 3.0,
            h: 30.0,
        },
    ];
    let (list, refused) = barcode(Ok(bars));
    assert_eq!(refused, None);
    let fills: Vec<_> = list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                path,
                transform,
                paint,
                ..
            } => Some((path, transform, paint)),
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 1);
    let (path, transform, paint) = fills[0];
    assert!(matches!(paint, Paint::Solid(colour) if *colour == super::colour([0, 0, 255])));
    let closes = path
        .commands()
        .iter()
        .filter(|command| matches!(command, PathCommand::Close))
        .count();
    assert_eq!(closes, 2);
    let first = path.commands().iter().find_map(|command| match command {
        PathCommand::MoveTo(at) => Some(transform.apply(*at)),
        _ => None,
    });
    assert_eq!(first, Some(Point::new(10.0, 80.0)));
}

/// Page 419 leaves an unsupported type to the application; this one draws nothing and says
/// why by name.
#[test]
fn a_refused_barcode_draws_nothing_and_says_why() {
    let refusal = BarcodeRefusal::Undefined("ourOwn".to_owned());
    let (list, refused) = barcode(Err(refusal.clone()));
    assert_eq!(list.commands().len(), 0);
    assert_eq!(refused, Some(refusal.to_string()));
}

/// A 2 by 1 BMP (`BITMAPINFOHEADER`, 24 bits a pixel), red then green, stating no resolution,
/// whose file header states `bfOffBits` as `offset`.
fn bmp(offset: u32) -> String {
    let mut bytes = b"BM".to_vec();
    for word in [62_u32, 0, offset, 40, 2, 1] {
        bytes.extend(word.to_le_bytes());
    }
    // biPlanes 1, biBitCount 24, then BI_RGB, biSizeImage, both resolutions and both counts 0.
    bytes.extend([1, 0, 24, 0]);
    bytes.extend([0; 24]);
    // Blue, green and red of each pixel, and two bytes of padding to the row's four-byte end.
    bytes.extend([0, 0, 255, 0, 255, 0, 0, 0]);
    encoded(&bytes)
}

/// A BMP is decoded as its structures say, its size at `actual` the module's 72 samples an inch
/// where it states no resolution, and a stated `bfOffBits` of 0 is read as a packed bitmap and
/// named as the repair it is (ADRs 8637, 8638).
#[test]
fn a_bmp_is_drawn_and_an_offset_of_zero_is_a_repair_said() {
    for (offset, repaired) in [(54, None), (0, Some("model/xfa-bmp-offset-zero"))] {
        let mut content = image(Aspect::Actual, bmp(offset)).content;
        content.content_type = Some("image/bmp".to_owned());
        let decoded = super::picture::decoded(&content, 1 << 28, &mut 0).expect("decoded");
        assert_eq!(decoded.actual, (2.0, 1.0));
        assert_eq!(
            *decoded.image.data,
            [255, 0, 0, 255, 0, 255, 0, 255],
            "red then green, opaque"
        );
        assert_eq!(decoded.repaired.map(|class| class.name), repaired);
    }
}

/// A TIFF 6.0 file two pixels across: little-endian, eight-bit `BlackIsZero`, one uncompressed
/// strip, no resolution stated.
fn tiff() -> String {
    let mut bytes = b"II".to_vec();
    bytes.extend(42_u16.to_le_bytes());
    bytes.extend(8_u32.to_le_bytes());
    bytes.extend(6_u16.to_le_bytes());
    // ImageWidth, ImageLength, BitsPerSample, PhotometricInterpretation (SHORTs), then
    // StripOffsets and StripByteCounts (LONGs); the strip follows the 78-byte directory.
    for (tag, field_type, value) in [
        (256_u16, 3_u16, 2_u32),
        (257, 3, 1),
        (258, 3, 8),
        (262, 3, 1),
        (273, 4, 86),
        (279, 4, 2),
    ] {
        bytes.extend(tag.to_le_bytes());
        bytes.extend(field_type.to_le_bytes());
        bytes.extend(1_u32.to_le_bytes());
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(0_u32.to_le_bytes());
    bytes.extend([0, 255]);
    encoded(&bytes)
}

/// A GIF 89a stream two pixels across: a two-entry global table, red and green, and one image
/// whose three-bit codes are clear (4), 0, 1 and end (5), packed from each byte's low bit.
fn gif() -> String {
    let mut bytes = b"GIF89a".to_vec();
    bytes.extend([2, 0, 1, 0, 0x80, 0, 0]);
    bytes.extend([255, 0, 0, 0, 255, 0]);
    bytes.extend([0x2C, 0, 0, 0, 0, 2, 0, 1, 0, 0]);
    bytes.extend([2, 2, 0x44, 0x0A, 0, 0x3B]);
    encoded(&bytes)
}

/// XFA 3.3 page 1234 names TIFF and GIF among the formats "in all image contexts": each is drawn
/// through the layout, `actual` reading one sample a point where the image states no
/// resolution, as for every other kind.
#[test]
fn a_tiff_and_a_gif_are_drawn_through_the_layout() {
    for (data, content_type, expected) in [
        (tiff(), "image/tiff", [0, 0, 0, 255, 255, 255, 255, 255]),
        (gif(), "image/gif", [255, 0, 0, 255, 0, 255, 0, 255]),
    ] {
        let mut placed = image(Aspect::Actual, data);
        placed.content.content_type = Some(content_type.to_owned());
        let decoded = super::picture::decoded(&placed.content, 1 << 28, &mut 0).expect("decoded");
        assert_eq!(decoded.actual, (2.0, 1.0), "{content_type}");
        assert_eq!(*decoded.image.data, expected, "{content_type}");
        let (list, refused) = field(None, Some(placed));
        assert_eq!(refused, None, "{content_type}");
        assert!(
            list.commands()
                .iter()
                .any(|command| matches!(command, Command::Image { .. })),
            "{content_type} is drawn"
        );
    }
}

/// A page's images take one budget together (ADR 9619): a picture placed a hundred times is
/// decoded once and its raster shared, and one past what the others left is refused by name before
/// it is decoded.
#[test]
fn a_page_decodes_a_picture_once_and_holds_all_of_them_to_one_budget() {
    let page: Vec<PlacedImage> = (0..100).map(|_| image(Aspect::Fit, gif())).collect();
    let other = image(Aspect::Fit, tiff());
    let mut pictures = super::Pictures::within(3);
    let rasters: Vec<_> = page
        .iter()
        .map(|placed| {
            let decoded = pictures.of(&placed.content).expect("decoded");
            std::sync::Arc::clone(&decoded.image.data)
        })
        .collect();
    for raster in &rasters {
        assert!(std::sync::Arc::ptr_eq(raster, &rasters[0]), "one raster");
    }
    let refusal = pictures.of(&other.content).expect_err("one sample is left");
    assert!(
        refusal.contains("2 by 1 samples") && refusal.contains("leave 1 of"),
        "{refusal}"
    );
}

/// A picture whose data ends early is charged like one that decodes, in every format: its decoder
/// made room for its samples before it found the end. One its header refuses is charged nothing.
#[test]
fn a_picture_that_does_not_decode_is_charged_to_its_pages_budget() {
    let unbase64 = |content: &str| super::picture::base64(content).expect("base64");
    let short = |bytes: Vec<u8>, lost: usize| {
        let kept = bytes.len() - lost;
        encoded(&bytes[..kept])
    };
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_chunk(png::chunk::IDAT, &[0x78])
        .expect("a chunk");
    drop(writer);
    // The TIFF of `tiff` packs its strip by its compression; the GIF loses its trailer and the
    // end of its image data.
    for (kind, data) in [("PNG", encoded(&png)), ("GIF", short(unbase64(&gif()), 3))] {
        let broken = image(Aspect::Fit, data);
        let whole = image(Aspect::Fit, tiff());
        let mut pictures = super::Pictures::within(3);
        let refusal = pictures.of(&broken.content).expect_err(kind).to_owned();
        assert!(!refusal.contains("samples"), "{kind}: {refusal}");
        let refusal = pictures.of(&whole.content).expect_err("one sample is left");
        assert!(refusal.contains("leave 1 of"), "{kind}: {refusal}");
    }
    let past = image(Aspect::Fit, tiff());
    let mut pictures = super::Pictures::within(1);
    let refusal = pictures.of(&past.content).expect_err("two samples");
    assert!(refusal.contains("leave 1 of"), "{refusal}");
    let one = image(Aspect::Fit, encoded(&png));
    let refusal = pictures.of(&one.content).expect_err("two samples");
    assert!(refusal.contains("leave 1 of"), "{refusal}");
}

/// A grey PNG is held to the samples every image is held to by its header's grid, though each of
/// its pixels is one byte where it is decoded: 16385 by 16385 is past 2^28.
#[test]
fn a_grey_png_past_the_bound_is_refused_by_its_header() {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 16385, 16385);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    // One byte of image data: the reader reaches it after the header, and nothing more is needed.
    writer
        .write_chunk(png::chunk::IDAT, &[0x78])
        .expect("a chunk");
    drop(writer);
    let refusal = super::picture::decoded(
        &image(Aspect::Fit, encoded(&bytes)).content,
        1 << 28,
        &mut 0,
    )
    .expect_err("past the bound");
    assert!(
        refusal.contains("16385 by 16385 samples, past the bound"),
        "{refusal}"
    );
}
