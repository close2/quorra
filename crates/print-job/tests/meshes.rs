//! §8.7.4.5.5 to §8.7.4.5.8's mesh shadings written as triangles filled by ECMA-388's linear
//! gradient brushes inside an aliased `VisualBrush` (ADRs 4702 to 4704), read back within `check`'s
//! one level; the meshes no such brush states within it named as regions.
//!
//! The expected values follow from the clauses: §8.7.4.5.5's linear interpolation within a
//! triangle is an affine function, a parametric one varies along one direction and so is a linear
//! brush exactly, and a colour one is a linear brush where its colours lie on one line in colour
//! space within ADR 4509's quarter level — which, with section 15.2's half level at a stop, stays
//! under ADR 4448's [`check::LEVEL_BOUND`].
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not write must fail loudly"
)]

use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, Corners, DisplayList, FillRule, PatchCorners, PatchMesh, Path, PathCommand, Point,
    Ramp, Rect, Shading, ShadingKind, Size, Stop, SurfacePatch, TargetSpec, Transform, Triangle,
};
use print_job::check::{self, ReadBack};
use print_job::ticket::Ticket;
use print_job::xps::{self, Construct, Limits, PageToWrite, PlacedPage, SheetToWrite, Written};

fn page() -> DisplayList {
    let mut list = DisplayList::new(Size::new(200.0, 100.0));
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(200.0, 100.0),
    ));
    list
}

fn target(list: &DisplayList) -> TargetSpec {
    TargetSpec::for_page(list, 150.0 / 72.0, 1 << 26).expect("a small page has a target")
}

fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(x0, y0)));
    path.push(PathCommand::LineTo(Point::new(x1, y0)));
    path.push(PathCommand::LineTo(Point::new(x1, y1)));
    path.push(PathCommand::LineTo(Point::new(x0, y1)));
    path.push(PathCommand::Close);
    path
}

fn three(alpha: f32) -> Ramp {
    Ramp {
        stops: [
            (0.0, Color::rgba(0.9, 0.1, 0.2, alpha)),
            (0.4, Color::rgba(0.2, 0.8, 0.3, alpha)),
            (1.0, Color::rgba(0.1, 0.2, 0.95, alpha)),
        ]
        .into_iter()
        .map(|(at, colour)| Stop { at, colour })
        .collect(),
    }
}

/// Two triangles splitting the rectangle `x0..x1` by `y0..y1` along its diagonal, their corners
/// the four `corners` in the order (x0, y0), (x1, y0), (x1, y1), (x0, y1).
fn split<T: Copy>(
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    corners: [T; 4],
    make: fn([T; 3]) -> Corners,
) -> [Triangle; 2] {
    let points = [
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ];
    [
        Triangle {
            points: [points[0], points[1], points[2]],
            corners: make([corners[0], corners[1], corners[2]]),
        },
        Triangle {
            points: [points[0], points[2], points[3]],
            corners: make([corners[0], corners[2], corners[3]]),
        },
    ]
}

fn mesh(triangles: &[Triangle], ramp: Option<Ramp>, placed: Transform) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(ShadingKind::Mesh {
            triangles: triangles.into(),
            patches: None,
            ramp,
        }),
        transform: placed,
        background: None,
        anti_alias: false,
    }))
}

fn fill(paint: Paint, transform: Transform) -> Command {
    Command::Fill {
        path: Arc::new(rectangle(0.0, 0.0, 200.0, 100.0)),
        transform,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

fn written(list: &DisplayList) -> Written {
    xps::write(
        &[PageToWrite {
            list,
            target: target(list),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        }],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the job writes")
}

fn round_trip(list: &DisplayList) -> (Written, ReadBack) {
    let written = written(list);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let compared = check::read_back(list, &read[0], target(list)).expect("both draw");
    (written, compared)
}

/// Written as markup, with no region, and drawn within the level.
fn exact(list: &DisplayList) -> ReadBack {
    let (written, compared) = round_trip(list);
    assert!(
        written.fallbacks.is_empty(),
        "a mesh of linear brushes needs no region: {:?}",
        written.fallbacks
    );
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
    assert!(compared.inked > 0, "the fixture drew something");
    compared
}

fn regions(list: &DisplayList) -> Vec<Construct> {
    let (written, compared) = round_trip(list);
    assert!(compared.within_bound(), "{compared:?}");
    written
        .fallbacks
        .iter()
        .map(|region| region.construct)
        .collect()
}

/// §8.7.4.5.5 with a `/Function`: the parameter is interpolated and the ramp read after, so each
/// triangle is a linear brush along the parameter's gradient whatever the ramp's shape — here
/// under a shear, where the brush's line must be measured in the list's space.
#[test]
fn a_parametric_triangle_mesh_under_a_shear_is_linear_brushes() {
    let triangles = split(
        (20.0, 10.0, 180.0, 90.0),
        [0.0_f32, 0.3, 1.0, 0.6],
        Corners::Parameters,
    );
    let shear = Transform {
        a: 1.0,
        b: 0.0,
        c: 0.4,
        d: 0.8,
        e: -10.0,
        f: 5.0,
    };
    let mut list = page();
    list.push(fill(
        mesh(&triangles, Some(three(1.0)), shear),
        Transform::IDENTITY,
    ));
    exact(&list);
}

/// §8.7.4.5.5 with colours on one line — greys — and one alpha, which crosses as the path's
/// `Opacity`; the canvas is aliased, so the shared edge has no seam.
#[test]
fn a_grey_colour_mesh_with_alpha_is_two_stop_brushes_on_an_aliased_canvas() {
    let grey = |value: f32| Color::rgba(value, value, value, 0.6);
    let triangles = split(
        (20.0, 10.0, 180.0, 90.0),
        [grey(0.1), grey(0.9), grey(0.4), grey(0.7)],
        Corners::Colours,
    );
    let mut list = page();
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    let written = written(&list);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let meshes = read[0]
        .commands()
        .iter()
        .filter(|command| {
            matches!(command, Command::Fill { paint: Paint::Shading(shading), .. }
                if matches!(shading.kind.as_ref(), ShadingKind::Mesh { .. }))
        })
        .count();
    assert_eq!(meshes, 1, "the aliased canvas reads back as one mesh");
    exact(&list);
}

/// Colours a little off one line are bands across the direction they change least in, within a
/// quarter level (ADR 4846): a small triangle whose colours differ a little needs a few.
#[test]
fn a_colour_triangle_off_a_line_is_bands_within_the_quarter_level() {
    let triangles = [Triangle {
        points: [
            Point::new(40.0, 20.0),
            Point::new(70.0, 20.0),
            Point::new(40.0, 50.0),
        ],
        corners: Corners::Colours([
            Color::rgb(0.5, 0.5, 0.5),
            Color::rgb(0.53, 0.5, 0.5),
            Color::rgb(0.5, 0.53, 0.5),
        ]),
    }];
    let mut list = page();
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    exact(&list);
}

/// The read-back drawn by the oracle's own rasteriser, and the colour of the pixel whose centre is
/// nearest `point` of the list's space, with that centre.
#[expect(
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "pixel indices of a fixture's raster, a few hundred across"
)]
fn pixel_at(list: &DisplayList, point: Point) -> ([f32; 3], Point) {
    use pdf_render::Rasterizer as _;
    let written = written(list);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let spec = target(list);
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&read[0], spec)
        .expect("the read-back draws");
    let device = spec.transform.apply(point);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a point of the fixture's page, inside the raster"
    )]
    let (column, row) = (device.x.floor() as u32, device.y.floor() as u32);
    let at = usize::try_from((row * raster.width + column) * 4).expect("inside the raster");
    let colour = [0, 1, 2].map(|k| f32::from(raster.data[at + k]));
    let centre = spec
        .transform
        .invert()
        .expect("the job's transform inverts")
        .apply(Point::new(column as f32 + 0.5, row as f32 + 0.5));
    (colour, centre)
}

/// §8.7.4.5.5's colour at `point` of the triangle `points` whose corners are `colours`: the
/// barycentric weights of the point, each corner's colour weighted by its own.
fn gouraud(points: [Point; 3], colours: [[f32; 3]; 3], point: Point) -> [f32; 3] {
    let [a, b, c] = points;
    let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    let weight =
        |p: Point, q: Point| ((q.x - p.x) * (point.y - p.y) - (point.x - p.x) * (q.y - p.y)) / area;
    let weights = [weight(b, c), weight(c, a), weight(a, b)];
    std::array::from_fn(|k| {
        (0..3)
            .map(|corner| weights[corner] * colours[corner][k])
            .sum()
    })
}

/// Red, green and blue at the corners of a page-sized triangle are as far from a line as colours
/// go: the triangle is bands across the direction its colour varies least in, and the read-back's
/// pixel at each named point is §8.7.4.5.5's interpolation there within the bound (ADR 4846).
///
/// The bound: a band is within ADR 4509's quarter level of the clause's colour, section
/// 15.2's stop at most half a level more, and the raster's rounding half a level: 1.25 levels.
#[test]
fn a_page_of_primaries_is_bands_at_the_clauses_colours() {
    let points = [
        Point::new(10.0, 10.0),
        Point::new(190.0, 10.0),
        Point::new(100.0, 90.0),
    ];
    let colours = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let triangles = [Triangle {
        points,
        corners: Corners::Colours(colours.map(|[r, g, b]| Color::rgb(r, g, b))),
    }];
    let mut list = page();
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    exact(&list);
    // The centroid, a point near each corner and one near the middle of each edge.
    for weights in [
        [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
        [0.9, 0.05, 0.05],
        [0.05, 0.9, 0.05],
        [0.05, 0.05, 0.9],
        [0.48, 0.48, 0.04],
        [0.04, 0.48, 0.48],
        [0.48, 0.04, 0.48],
    ] {
        let named = Point::new(
            weights[0] * points[0].x + weights[1] * points[1].x + weights[2] * points[2].x,
            weights[0] * points[0].y + weights[1] * points[1].y + weights[2] * points[2].y,
        );
        let (drawn, centre) = pixel_at(&list, named);
        let want = gouraud(points, colours, centre);
        for k in 0..3 {
            assert!(
                (drawn[k] - want[k] * 255.0).abs() <= 1.25,
                "at {named:?}: drew {drawn:?}, §8.7.4.5.5 gives {:?}",
                want.map(|channel| channel * 255.0)
            );
        }
    }
}

/// A mesh whose alpha varies cannot cross as one `Opacity`, as a ramp's cannot.
#[test]
fn a_mesh_whose_alpha_varies_is_a_named_region() {
    let triangles = split(
        (20.0, 10.0, 180.0, 90.0),
        [
            Color::rgba(0.2, 0.2, 0.2, 1.0),
            Color::rgba(0.2, 0.2, 0.2, 0.5),
            Color::rgba(0.2, 0.2, 0.2, 1.0),
            Color::rgba(0.2, 0.2, 0.2, 1.0),
        ],
        Corners::Colours,
    );
    let mut list = page();
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    assert_eq!(regions(&list), [Construct::Shading]);
}

/// A mesh of `columns` by `rows` cells over `(x0, x1)` by 0 to 100, each cell two triangles whose
/// corners are the primaries in turn: every triangle's colours lie on no line, so each is bands
/// (ADR 4846).
fn primaries_grid(columns: u16, rows: u16, (x0, x1): (f32, f32)) -> Vec<Triangle> {
    let primaries = [
        Color::rgb(1.0, 0.0, 0.0),
        Color::rgb(0.0, 1.0, 0.0),
        Color::rgb(0.0, 0.0, 1.0),
    ];
    let width = (x1 - x0) / f32::from(columns);
    let height = 100.0 / f32::from(rows);
    let mut triangles = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let left = f32::from(column).mul_add(width, x0);
            let bottom = f32::from(row) * height;
            let [a, b, c, d] = [
                Point::new(left, bottom),
                Point::new(left + width, bottom),
                Point::new(left + width, bottom + height),
                Point::new(left, bottom + height),
            ];
            let turn = usize::from(row.wrapping_add(column) % 3);
            let colour = |k: usize| primaries[k.wrapping_add(turn) % 3];
            triangles.push(Triangle {
                points: [a, b, c],
                corners: Corners::Colours([colour(0), colour(1), colour(2)]),
            });
            triangles.push(Triangle {
                points: [a, c, d],
                corners: Corners::Colours([colour(0), colour(2), colour(1)]),
            });
        }
    }
    triangles
}

/// ADR 4878: a mesh is markup while the page holds section 18.2's Table 18–1 "Total number of
/// elements per page", 1 000 000, and no tenth of it is asked of one mesh. Forty triangles of
/// primaries are bands of some 200 000 elements, a page of markup, and no region.
#[test]
fn a_mesh_past_a_tenth_of_the_pages_elements_is_bands_while_the_page_holds() {
    let mut list = page();
    list.push(fill(
        mesh(
            &primaries_grid(5, 4, (0.0, 200.0)),
            None,
            Transform::IDENTITY,
        ),
        Transform::IDENTITY,
    ));
    exact(&list);
}

/// ADR 4878: where the page's meshes together pass the page's 1 000 000 elements and the rest of
/// the page does not, the largest mesh is its region and the others stay bands; the page is not one
/// raster. A hundred and twenty triangles of primaries are some 770 000 elements, sixty some
/// 385 000: each holds a page alone, and the two do not.
#[test]
fn meshes_past_the_page_together_give_up_the_largest_as_its_region() {
    let mut list = page();
    // One outline drawn twice is a resource of the page, which the page written again states once.
    let shared = Arc::new(rectangle(95.0, 5.0, 100.0, 10.0));
    for _ in 0..2 {
        list.push(Command::Fill {
            path: Arc::clone(&shared),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::rgb(0.0, 0.0, 0.0)),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    for (columns, rows, (x0, x1)) in [(5, 12, (0.0, 90.0)), (5, 6, (90.0, 200.0))] {
        list.push(Command::Fill {
            path: Arc::new(rectangle(x0, 0.0, x1, 100.0)),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: mesh(
                &primaries_grid(columns, rows, (x0, x1)),
                None,
                Transform::IDENTITY,
            ),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    let (written, compared) = round_trip(&list);
    assert!(compared.within_bound(), "{compared:?}");
    let named: Vec<(Construct, bool)> = written
        .fallbacks
        .iter()
        .map(|region| (region.construct, region.whole_page))
        .collect();
    assert_eq!(
        named,
        [(Construct::Shading, false)],
        "{:?}",
        written.fallbacks
    );
    assert!(
        written.fallbacks[0].rect.max.x <= 91.0,
        "the larger mesh is the region: {:?}",
        written.fallbacks
    );
}

/// The limit is the sheet's, so each of two pages on it has half: some 640 000 elements of two meshes
/// are within a page's 1 000 000 and past the half, and the larger mesh is given up against the half
/// (ADRs 4869, 4878). The page is not one raster, which it is where the meshes are held to the whole.
#[test]
fn meshes_past_the_pages_share_of_a_sheet_give_up_the_largest() {
    let mut list = page();
    for (columns, rows, (x0, x1)) in [(5, 6, (0.0, 90.0)), (5, 4, (90.0, 200.0))] {
        list.push(Command::Fill {
            path: Arc::new(rectangle(x0, 0.0, x1, 100.0)),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: mesh(
                &primaries_grid(columns, rows, (x0, x1)),
                None,
                Transform::IDENTITY,
            ),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    let empty = page();
    let pages = [&list, &empty].map(|list| PageToWrite {
        list,
        target: target(list),
        glyphs: &[],
        tiled_fills: &[],
        images: &[],
        colours: &[],
    });
    let sheet = SheetToWrite {
        size: (400.0, 100.0),
        cells: [(0, 0.0), (1, 200.0)]
            .map(|(page, left)| PlacedPage {
                page,
                origin: (left, 0.0),
                scale: 1.0,
            })
            .to_vec(),
        media: None,
    };
    let written = xps::write_sheets(
        &pages,
        &[sheet],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the job writes");
    let named: Vec<(Construct, bool)> = written
        .fallbacks
        .iter()
        .map(|region| (region.construct, region.whole_page))
        .collect();
    assert_eq!(named, [(Construct::Shading, false)]);
}

/// §8.7.4.5.7's patch, flat and parametric: tessellated at the job's pixels as the oracle
/// tessellates it (ADR 4703), each triangle then a linear brush exactly.
#[test]
fn a_parametric_patch_is_tessellated_where_the_oracle_tessellates_it() {
    let (x0, y0, width, height) = (30.0_f32, 15.0_f32, 140.0_f32, 70.0_f32);
    #[expect(clippy::cast_precision_loss, reason = "indices below 4")]
    let net: [[Point; 4]; 4] = std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            Point::new(
                x0 + width * column as f32 / 3.0,
                y0 + height * row as f32 / 3.0,
            )
        })
    });
    let patches = PatchMesh {
        patches: [SurfacePatch {
            net,
            corners: PatchCorners::Parameters([0.0, 0.25, 1.0, 0.5]),
        }]
        .into(),
        smoothness: 0.01,
    };
    let mut list = page();
    list.push(fill(
        Paint::Shading(Arc::new(Shading {
            kind: Arc::new(ShadingKind::Mesh {
                triangles: Arc::new([]),
                patches: Some(patches),
                ramp: Some(three(1.0)),
            }),
            transform: Transform::IDENTITY,
            background: None,
            anti_alias: false,
        })),
        Transform::IDENTITY,
    ));
    exact(&list);
}

/// ADR 4967: a mesh's neighbouring triangles share their sides' cut points. Each square below is
/// two triangles of one mesh sharing a diagonal: one coloured by the primaries, so cut into bands
/// that cross the diagonal at hundreds of points (ADR 4846), and one a solid grey, whose side along
/// the diagonal is one segment. The squares' corners are job pixel centres, so the diagonal runs
/// through a pixel centre in every column it crosses. Section 18.1.7 asks for no gap only between
/// shapes "that share the same device coordinates for the end-points" [S11.5], and §8.7.4.5.5's
/// triangles cover the square without a gap, so every pixel whose centre lies inside a square is
/// one triangle's: none may be paper. The primaries' interpolation sums to 1 in every pixel and the
/// grey is a half, so a pixel whose three channels all pass 250 is paper.
#[test]
#[expect(
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    reason = "pixel indices of a fixture's raster, a few hundred across"
)]
fn neighbouring_triangles_share_the_points_their_side_is_cut_at() {
    use pdf_render::Rasterizer as _;
    let list = page();
    let spec = target(&list);
    let from_device = spec
        .transform
        .invert()
        .expect("the job's transform inverts");
    let primaries = Corners::Colours([
        Color::rgb(1.0, 0.0, 0.0),
        Color::rgb(0.0, 1.0, 0.0),
        Color::rgb(0.0, 0.0, 1.0),
    ]);
    let grey = Corners::Colours([Color::rgb(0.5, 0.5, 0.5); 3]);
    // Each square's corner pixels, its first and last column and row.
    let mut squares = Vec::new();
    let mut triangles = Vec::new();
    for row in 0..3_u32 {
        for column in 0..8_u32 {
            let side = 20 + 3 * column + row;
            let (k0, m0) = (12 + 50 * column, 12 + 64 * row);
            let (k1, m1) = (k0 + side, m0 + side);
            let centre =
                |k: u32, m: u32| from_device.apply(Point::new(k as f32 + 0.5, m as f32 + 0.5));
            let [a, b, c, d] = [
                centre(k0, m0),
                centre(k1, m0),
                centre(k1, m1),
                centre(k0, m1),
            ];
            let (banded, solid) = if (row + column) % 2 == 0 {
                ([a, b, c], [a, c, d])
            } else {
                ([b, c, d], [b, d, a])
            };
            triangles.push(Triangle {
                points: banded,
                corners: primaries,
            });
            triangles.push(Triangle {
                points: solid,
                corners: grey,
            });
            squares.push((k0, m0, k1, m1));
        }
    }
    let mut list = list;
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    let written = written(&list);
    assert!(written.fallbacks.is_empty(), "{:?}", written.fallbacks);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&read[0], spec)
        .expect("the read-back draws");
    let mut paper = Vec::new();
    for (k0, m0, k1, m1) in squares {
        for m in m0 + 1..m1 {
            for k in k0 + 1..k1 {
                let at = ((m * raster.width + k) * 4) as usize;
                if raster.data[at..at + 3].iter().all(|channel| *channel > 250) {
                    paper.push((k, m));
                }
            }
        }
    }
    assert!(paper.is_empty(), "paper inside the mesh at {paper:?}");
}

/// ADR 5047: a corner of one triangle on another's side — patches tessellated at different
/// fineness meet so — shares the points that side is cut at. Each square below is cut along its
/// diagonal; one half is one triangle and the other two, meeting at the diagonal's midpoint, a job
/// pixel centre. In half the squares the whole half is coloured by the primaries (cut into bands
/// that cross the diagonal at hundreds of points) and the two are grey; in the rest the two are
/// the primaries' and the whole half grey. §8.7.4.5.5's triangles cover the square without a gap,
/// so, as in the test above, a pixel whose centre lies inside a square may not be paper.
#[test]
#[expect(
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    reason = "pixel indices of a fixture's raster, a few hundred across"
)]
fn a_corner_on_a_neighbours_side_shares_the_points_that_side_is_cut_at() {
    use pdf_render::Rasterizer as _;
    let list = page();
    let spec = target(&list);
    let from_device = spec
        .transform
        .invert()
        .expect("the job's transform inverts");
    let primaries = Corners::Colours([
        Color::rgb(1.0, 0.0, 0.0),
        Color::rgb(0.0, 1.0, 0.0),
        Color::rgb(0.0, 0.0, 1.0),
    ]);
    let grey = Corners::Colours([Color::rgb(0.5, 0.5, 0.5); 3]);
    let mut squares = Vec::new();
    let mut triangles = Vec::new();
    for row in 0..3_u32 {
        for column in 0..8_u32 {
            // Even, so the diagonal's midpoint is a pixel centre too.
            let side = 20 + 2 * (column + row);
            let (k0, m0) = (12 + 50 * column, 12 + 64 * row);
            let (k1, m1) = (k0 + side, m0 + side);
            let centre =
                |k: u32, m: u32| from_device.apply(Point::new(k as f32 + 0.5, m as f32 + 0.5));
            let [a, b, c, d] = [
                centre(k0, m0),
                centre(k1, m0),
                centre(k1, m1),
                centre(k0, m1),
            ];
            let middle = centre(k0 + side / 2, m0 + side / 2);
            let (whole, halves) = if (row + column) % 2 == 0 {
                (primaries, grey)
            } else {
                (grey, primaries)
            };
            triangles.push(Triangle {
                points: [a, b, c],
                corners: whole,
            });
            triangles.push(Triangle {
                points: [a, middle, d],
                corners: halves,
            });
            triangles.push(Triangle {
                points: [middle, c, d],
                corners: halves,
            });
            squares.push((k0, m0, k1, m1));
        }
    }
    let mut list = list;
    list.push(fill(
        mesh(&triangles, None, Transform::IDENTITY),
        Transform::IDENTITY,
    ));
    let written = written(&list);
    assert!(written.fallbacks.is_empty(), "{:?}", written.fallbacks);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&read[0], spec)
        .expect("the read-back draws");
    let mut paper = Vec::new();
    for (k0, m0, k1, m1) in squares {
        for m in m0 + 1..m1 {
            for k in k0 + 1..k1 {
                let at = ((m * raster.width + k) * 4) as usize;
                if raster.data[at..at + 3].iter().all(|channel| *channel > 250) {
                    paper.push((k, m));
                }
            }
        }
    }
    assert!(paper.is_empty(), "paper inside the mesh at {paper:?}");
}
