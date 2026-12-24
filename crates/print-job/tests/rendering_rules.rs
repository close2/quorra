//! ECMA-388 clause 18's rendering rules where they part from ISO 32000-2 §8.5.3's painting: the
//! package states figures clause 18 draws as the oracle paints them (ADRs 4781 to 4783), and still
//! reads back within check 3's level.
//!
//! Check 3 renders the read-back with the oracle, which follows ISO 32000-2, so it cannot see a
//! figure clause 18 would draw differently; each test therefore also reads the figures themselves.
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test fixtures of a known shape, and offsets inside the package this test wrote"
)]

use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, DisplayList, FillRule, LineCap, LineJoin, Path, PathCommand, Point, Rect, Size,
    Stroke, TargetSpec, Transform,
};
use print_job::check;
use print_job::ticket::Ticket;
use print_job::xps::{self, Limits, PageToWrite, Written};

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

fn path(commands: &[PathCommand]) -> Path {
    let mut path = Path::new();
    for command in commands {
        path.push(*command);
    }
    path
}

fn at(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

const INK: Paint = Paint::Solid(Color {
    r: 0.1,
    g: 0.2,
    b: 0.6,
    a: 1.0,
});

fn stroke(path: Path, cap: LineCap, join: LineJoin, width: f32) -> Command {
    Command::Stroke {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width,
            adjust: false,
            cap,
            join,
            miter_limit: 10.0,
            dash_array: vec![],
            dash_phase: 0.0,
        },
        paint: INK,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// Writes the page, reads it back, checks it within the level and keeping every mark, and returns
/// the package and the page read back.
fn written_and_read(list: &DisplayList) -> (Written, DisplayList) {
    let target = target(list);
    let written = xps::write(
        &[PageToWrite {
            list,
            target,
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        }],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the page writes");
    assert_eq!(written.fallbacks, []);
    let mut read = xps::read(&written.package, &Limits::default()).expect("the package reads");
    let page = read.pop().expect("one page");
    let compared = check::read_back(list, &page, target).expect("both draw");
    assert!(
        compared.within_bound() && compared.keeps_every_mark(),
        "{compared:?}"
    );
    (written, page)
}

/// Each subpath of `path` as its commands.
fn subpaths(path: &Path) -> Vec<Vec<PathCommand>> {
    let mut out: Vec<Vec<PathCommand>> = Vec::new();
    for command in path.commands() {
        if matches!(command, PathCommand::MoveTo(_)) || out.is_empty() {
            out.push(Vec::new());
        }
        if let Some(last) = out.last_mut() {
            last.push(*command);
        }
    }
    out
}

/// ADR 4781: `0 50 m 200 50 l 200 50 l 0 50 l h f` — a rule of no height, which §10.7.4 paints as
/// the device pixels under it and section 18.1.4 says "does not touch or cover any pixel
/// centers" — is written as those pixels, so that no figure of the package encloses no area.
#[test]
fn a_fill_of_no_area_is_written_as_the_pixels_the_oracle_paints() {
    let mut list = page();
    list.push(Command::Fill {
        path: Arc::new(path(&[
            PathCommand::MoveTo(at(10.0, 50.0)),
            PathCommand::LineTo(at(190.0, 50.0)),
            PathCommand::LineTo(at(190.0, 50.0)),
            PathCommand::LineTo(at(10.0, 50.0)),
            PathCommand::Close,
        ])),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: INK,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let (_, page) = written_and_read(&list);
    let fills: Vec<&Arc<Path>> = page
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { path, .. } => Some(path),
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 1);
    assert!(
        !fills[0].collapses(),
        "a figure enclosing no area: {:?}",
        fills[0]
    );
}

/// ISO 32000-2 §11.6.2: "\[p]ortions of an object shall not be composited with one another". A fill's
/// area and its §10.7.4 marks, and a line and a round dot on it, are two elements each, so an object
/// at an opacity of one half states it once around them; an opaque one needs no canvas. The
/// check inside [`written_and_read`] reads the crossing back at one application.
#[test]
fn a_translucent_object_of_two_portions_states_its_opacity_once() {
    let ink = |a: f32| {
        Paint::Solid(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a,
        })
    };
    let square = path(&[
        PathCommand::MoveTo(at(20.0, 20.0)),
        PathCommand::LineTo(at(80.0, 20.0)),
        PathCommand::LineTo(at(80.0, 80.0)),
        PathCommand::LineTo(at(20.0, 80.0)),
        PathCommand::Close,
        PathCommand::MoveTo(at(30.0, 50.0)),
        PathCommand::LineTo(at(70.0, 50.0)),
        PathCommand::Close,
    ]);
    let line = path(&[
        PathCommand::MoveTo(at(20.0, 50.0)),
        PathCommand::LineTo(at(180.0, 50.0)),
        PathCommand::MoveTo(at(100.0, 50.0)),
        PathCommand::Close,
    ]);
    for alpha in [0.5, 1.0] {
        let fill = Command::Fill {
            path: Arc::new(square.clone()),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: ink(alpha),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        };
        let mut dotted = stroke(line.clone(), LineCap::Round, LineJoin::Miter, 30.0);
        if let Command::Stroke { paint, .. } = &mut dotted {
            *paint = ink(alpha);
        }
        for command in [fill, dotted] {
            let mut list = page();
            list.push(command);
            let (_, page) = written_and_read(&list);
            let inside: Vec<(usize, f32)> = page
                .commands()
                .iter()
                .filter_map(|command| match command {
                    Command::Group {
                        commands, alpha, ..
                    } => Some((commands.len(), *alpha)),
                    _ => None,
                })
                .collect();
            let expected: &[(usize, f32)] = if alpha < 1.0 { &[(2, 0.5)] } else { &[] };
            assert_eq!(inside, expected, "{alpha}");
        }
    }
}

/// ADR 4782: §8.5.3.2 paints a subpath of no length as a circle under a round cap and nothing
/// under a butt or a projecting square cap; section 18.6.8 would draw a closed one as a dot and an
/// open one's square caps. No stroked figure of the package has no length, and the round cap's
/// circle is a fill.
#[test]
fn a_stroked_subpath_of_no_length_is_a_dot_under_a_round_cap_and_nothing_otherwise() {
    let line_and_points = || {
        path(&[
            PathCommand::MoveTo(at(20.0, 20.0)),
            PathCommand::LineTo(at(80.0, 20.0)),
            PathCommand::MoveTo(at(50.0, 60.0)),
            PathCommand::Close,
            PathCommand::MoveTo(at(120.0, 60.0)),
            PathCommand::LineTo(at(120.0, 60.0)),
        ])
    };
    for cap in [LineCap::Butt, LineCap::Square, LineCap::Round] {
        let mut list = page();
        list.push(stroke(line_and_points(), cap, LineJoin::Miter, 6.0));
        let (_, page) = written_and_read(&list);
        let mut fills = 0;
        for command in page.commands() {
            match command {
                Command::Stroke { path, .. } => assert_eq!(
                    subpaths(path.as_ref()),
                    [vec![
                        PathCommand::MoveTo(at(20.0, 20.0)),
                        PathCommand::LineTo(at(80.0, 20.0)),
                    ]],
                    "{cap:?}"
                ),
                Command::Fill { .. } => fills += 1,
                _ => {}
            }
        }
        assert_eq!(fills, usize::from(cap == LineCap::Round), "{cap:?}");
    }
}

/// ADR 4783: the rectangle `m l l l l h` with a repeated corner, mitred. Section 18.6.7.3 cuts a
/// mitre across a segment of no length to a limit of 1, and the `Z` after a line back to the start
/// is one; the package states neither, and the `Z` draws the line back.
#[test]
fn a_stroked_figure_states_no_segment_of_no_length() {
    let mut list = page();
    list.push(stroke(
        path(&[
            PathCommand::MoveTo(at(20.0, 20.0)),
            PathCommand::LineTo(at(120.0, 20.0)),
            PathCommand::LineTo(at(120.0, 20.0)),
            PathCommand::LineTo(at(120.0, 80.0)),
            PathCommand::LineTo(at(20.0, 80.0)),
            PathCommand::LineTo(at(20.0, 20.0)),
            PathCommand::Close,
        ]),
        LineCap::Butt,
        LineJoin::Miter,
        8.0,
    ));
    let (_, page) = written_and_read(&list);
    let strokes: Vec<Vec<Vec<PathCommand>>> = page
        .commands()
        .iter()
        .filter_map(|command| command.path().map(|path| subpaths(path)))
        .collect();
    assert_eq!(
        strokes,
        [[vec![
            PathCommand::MoveTo(at(20.0, 20.0)),
            PathCommand::LineTo(at(120.0, 20.0)),
            PathCommand::LineTo(at(120.0, 80.0)),
            PathCommand::LineTo(at(20.0, 80.0)),
            PathCommand::Close,
        ]]]
    );
}

/// The names of a package's ZIP items, in the order they are written.
fn item_names(package: &[u8]) -> Vec<String> {
    let word = |at: usize| usize::from(u16::from_le_bytes([package[at], package[at + 1]]));
    let long = |at: usize| {
        u32::from_le_bytes([
            package[at],
            package[at + 1],
            package[at + 2],
            package[at + 3],
        ])
    };
    let mut names = Vec::new();
    let mut at = 0;
    while long(at) == 0x0403_4b50 {
        let (compressed, name, extra) = (long(at + 18) as usize, word(at + 26), word(at + 28));
        names.push(String::from_utf8_lossy(&package[at + 30..at + 30 + name]).into_owned());
        at += 30 + name + extra + compressed;
    }
    names
}

/// Section 17.1 \[S10.2]: "`PrintTicket` parts SHOULD be written to the package before the part to
/// which they are attached", so that a consumer reading the package as it arrives has the job's
/// settings before its sequence.
#[test]
fn the_jobs_ticket_is_written_before_the_sequence_it_is_attached_to() {
    let mut list = page();
    list.push(stroke(
        path(&[
            PathCommand::MoveTo(at(20.0, 20.0)),
            PathCommand::LineTo(at(80.0, 20.0)),
        ]),
        LineCap::Butt,
        LineJoin::Miter,
        2.0,
    ));
    let (written, _) = written_and_read(&list);
    let names = item_names(&written.package);
    let place = |name: &str| {
        names
            .iter()
            .position(|item| item == name)
            .unwrap_or_else(|| panic!("{name} in {names:?}"))
    };
    assert!(
        place("Metadata/Job_PT.xml") < place("FixedDocumentSequence.fdseq"),
        "{names:?}"
    );
}

/// Section 18.6.4 states a dash in multiples of the stroke's thickness and Table 18–1 bounds a
/// value at ±10¹² (\[S11.8]; a consumer past its limit loses the page, \[M11.5]): a dash that,
/// divided by a thin width, passes the bound is past the limits, and the stroke is the oracle's
/// region (ADR 4805). The same stroke with a dash inside the bound is a pen.
#[test]
fn a_dash_past_table_18_1_in_thicknesses_is_the_oracles_region() {
    let dashed = |dash: f32| {
        let mut list = page();
        let mut command = stroke(
            path(&[
                PathCommand::MoveTo(at(1.0e-8, 5.0e-8)),
                PathCommand::LineTo(at(1.9e-7, 5.0e-8)),
            ]),
            LineCap::Butt,
            LineJoin::Miter,
            1.0e-9,
        );
        if let Command::Stroke {
            transform, stroke, ..
        } = &mut command
        {
            *transform = Transform::new(1.0e9, 0.0, 0.0, 1.0e9, 0.0, 0.0);
            stroke.dash_array = vec![dash, 2.0e-8];
        }
        list.push(command);
        let target = target(&list);
        let written = xps::write(
            &[PageToWrite {
                list: &list,
                target,
                glyphs: &[],
                tiled_fills: &[],
                images: &[],
                colours: &[],
            }],
            &Ticket::default(),
            &xps::Options::default(),
        )
        .expect("the page writes");
        let mut read = xps::read(&written.package, &Limits::default()).expect("the package reads");
        let page = read.pop().expect("one page");
        let compared = check::read_back(&list, &page, target).expect("both draw");
        assert!(compared.within_bound(), "{compared:?}");
        written
    };
    let past = dashed(3.0e3);
    assert_eq!(
        past.fallbacks
            .iter()
            .map(|fallback| fallback.construct)
            .collect::<Vec<_>>(),
        [xps::Construct::PastTheLimits],
        "3·10³ / 10⁻⁹ is 3·10¹² thicknesses"
    );
    assert_eq!(
        dashed(5.0e-8).fallbacks,
        [],
        "5·10⁻⁸ / 10⁻⁹ is 50 thicknesses"
    );
}

/// Each subpath's line segments that start where they end, or a line back to the start that a
/// `Z` would draw (section 11.2.2.1 \[S4.1]), in `path`.
fn zero_length_segments(path: &Path) -> usize {
    subpaths(path)
        .iter()
        .map(|subpath| {
            let start = match subpath.first() {
                Some(PathCommand::MoveTo(p)) => Some(*p),
                _ => None,
            };
            let mut current = start;
            let mut found = 0;
            for (index, command) in subpath.iter().enumerate() {
                if let PathCommand::LineTo(p) = command {
                    let closes = matches!(subpath.get(index + 1), Some(PathCommand::Close));
                    if current == Some(*p) || (closes && start == Some(*p)) {
                        found += 1;
                    }
                    current = Some(*p);
                }
            }
            found
        })
        .sum()
}

/// Section 11.2.2.1: "Line segments and curve segments SHOULD NOT be specified as zero-length"
/// \[S4.1], for a fill and a clip as for a stroke: the rectangle with a repeated corner and a line
/// back to its start, filled, and a triangle with a repeated corner as its clip, are written
/// without them, and each encloses the area it did (ADR 4809).
#[test]
fn a_fill_and_a_clip_state_no_segment_of_no_length() {
    let rectangle = path(&[
        PathCommand::MoveTo(at(20.0, 20.0)),
        PathCommand::LineTo(at(120.0, 20.0)),
        PathCommand::LineTo(at(120.0, 20.0)),
        PathCommand::LineTo(at(120.0, 80.0)),
        PathCommand::LineTo(at(20.0, 80.0)),
        PathCommand::LineTo(at(20.0, 20.0)),
        PathCommand::Close,
    ]);
    let triangle = path(&[
        PathCommand::MoveTo(at(10.0, 10.0)),
        PathCommand::LineTo(at(190.0, 10.0)),
        PathCommand::LineTo(at(190.0, 10.0)),
        PathCommand::LineTo(at(100.0, 90.0)),
        PathCommand::Close,
    ]);
    assert_eq!(zero_length_segments(&rectangle), 2);
    assert_eq!(zero_length_segments(&triangle), 1);
    let mut list = page();
    let clip = list
        .add_clip(pdf_render::Clip {
            path: triangle,
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            parent: None,
        })
        .expect("one clip");
    for (path, clip) in [
        (rectangle, None),
        (
            path(&[
                PathCommand::MoveTo(at(0.0, 0.0)),
                PathCommand::LineTo(at(200.0, 0.0)),
                PathCommand::LineTo(at(200.0, 100.0)),
                PathCommand::LineTo(at(0.0, 100.0)),
                PathCommand::Close,
            ]),
            Some(clip),
        ),
    ] {
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: INK,
            clip,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    let (_, page) = written_and_read(&list);
    let mut seen = 0;
    for command in page.commands() {
        let Command::Fill { path, clip, .. } = command else {
            continue;
        };
        seen += 1;
        assert_eq!(zero_length_segments(path), 0, "{path:?}");
        if let Some(clip) = clip.and_then(|id| page.clip(id)) {
            seen += 1;
            assert_eq!(zero_length_segments(&clip.path), 0, "{:?}", clip.path);
        }
    }
    assert_eq!(seen, 3, "two fills and the clip");
}
