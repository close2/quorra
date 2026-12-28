//! §8.7.4.5.3's axial and §8.7.4.5.4's radial shadings written as ECMA-388's gradient brushes
//! (sections 13.5, 13.6, 18.3; ADR 4509), read back within `check`'s one level; the shadings no
//! brush states named as regions; and the package's bytes a function of the job (ADR 4510) with
//! each distinct image written once (ADR 4511).
//!
//! The expected values follow from the clauses and from ADR 4509's derivation that a gradient's
//! two errors — section 15.2's half level at each stop, and a quarter level of re-stopping — stay
//! under one level, so ADR 4448's [`check::LEVEL_BOUND`] holds for it unchanged.
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not write must fail loudly"
)]

use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Image, ImageSource, Paint, SampleAlpha};
use pdf_render::{
    Command, DisplayList, FillRule, Path, PathCommand, Point, Ramp, Rect, Shading, ShadingKind,
    Size, Stop, TargetSpec, Transform,
};
use print_job::check::{self, ReadBack};
use print_job::ticket::Ticket;
use print_job::xps::{self, Construct, Limits, PageToWrite, Written};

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

fn ramp(stops: &[(f32, Color)]) -> Ramp {
    Ramp {
        stops: stops
            .iter()
            .map(|&(at, colour)| Stop { at, colour })
            .collect(),
    }
}

fn three(alpha: f32) -> Ramp {
    ramp(&[
        (0.0, Color::rgba(0.9, 0.1, 0.2, alpha)),
        (0.4, Color::rgba(0.2, 0.8, 0.3, alpha)),
        (1.0, Color::rgba(0.1, 0.2, 0.95, alpha)),
    ])
}

fn shaded(kind: ShadingKind, placed: Transform) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(kind),
        transform: placed,
        background: None,
        anti_alias: false,
    }))
}

fn fill_under(path: Path, transform: Transform, paint: Paint) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

fn written(pages: &[&DisplayList]) -> Written {
    let to_write: Vec<PageToWrite<'_>> = pages
        .iter()
        .map(|list| PageToWrite {
            list,
            target: target(list),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        })
        .collect();
    xps::write(&to_write, &Ticket::default(), &xps::Options::default()).expect("the job writes")
}

fn round_trip(list: &DisplayList) -> (Written, ReadBack) {
    let written = written(&[list]);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let compared = check::read_back(list, &read[0], target(list)).expect("both draw");
    (written, compared)
}

/// Written as markup, with no region, and drawn within the level.
fn exact(list: &DisplayList) -> ReadBack {
    let (written, compared) = round_trip(list);
    assert!(
        written.fallbacks.is_empty(),
        "a gradient brush needs no region: {:?}",
        written.fallbacks
    );
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
    assert!(compared.inked > 0, "the fixture drew something");
    compared
}

/// The one construct each region names.
fn regions(list: &DisplayList) -> Vec<Construct> {
    let (written, compared) = round_trip(list);
    assert!(compared.within_bound(), "{compared:?}");
    written
        .fallbacks
        .iter()
        .map(|region| region.construct)
        .collect()
}

/// §8.7.4.5.3 under a transform that does not keep right angles: the shading's perpendiculars are
/// not section 18.3.2 step 8's, so the brush's points are chosen where they are.
#[test]
fn an_axial_shading_under_a_shear_is_a_linear_gradient() {
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 100.0, 60.0),
        Transform::new(1.6, 0.3, 0.7, 1.1, 10.0, 5.0),
        shaded(
            ShadingKind::Axial {
                start: Point::new(10.0, 10.0),
                end: Point::new(80.0, 40.0),
                ramp: three(1.0),
                extend: (true, true),
            },
            Transform::new(0.9, -0.2, 0.1, 1.3, 2.0, 3.0),
        ),
    ));
    exact(&list);
}

/// §8.7.4.5.3's `/Extend [false false]` paints nothing past either end, and a shading's one alpha
/// is the path's `Opacity`.
#[test]
fn an_unextended_axial_shading_with_alpha_paints_only_between_its_ends() {
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Axial {
                start: Point::new(50.0, 0.0),
                end: Point::new(150.0, 0.0),
                ramp: three(0.6),
                extend: (false, false),
            },
            Transform::IDENTITY,
        ),
    ));
    exact(&list);
}

/// §8.7.4.5.4 with a first radius of 0 is section 18.3.3's ellipse family as it stands.
#[test]
fn a_radial_shading_from_a_point_is_a_radial_gradient() {
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Radial {
                start: Point::new(90.0, 45.0),
                start_radius: 0.0,
                end: Point::new(100.0, 50.0),
                end_radius: 45.0,
                ramp: three(1.0),
                extend: (true, true),
            },
            Transform::new(1.2, 0.0, 0.3, 0.8, 0.0, 0.0),
        ),
    ));
    exact(&list);
}

/// ADR 4424 point 3: a first radius above 0 is the family extended back to its apex, the ramp on
/// the rest, and an unextended start transparent inside its circle.
#[test]
fn a_radial_shading_from_a_circle_is_extended_back_to_its_apex() {
    for extend in [(false, true), (true, false), (false, false), (true, true)] {
        let mut list = page();
        list.push(fill_under(
            rectangle(0.0, 0.0, 200.0, 100.0),
            Transform::IDENTITY,
            shaded(
                ShadingKind::Radial {
                    start: Point::new(95.0, 50.0),
                    start_radius: 12.0,
                    end: Point::new(100.0, 50.0),
                    end_radius: 40.0,
                    ramp: three(1.0),
                    extend,
                },
                Transform::IDENTITY,
            ),
        ));
        exact(&list);
    }
}

/// A family shrinking along `t` is the growing one read backwards. Its unextended end is a step
/// from colour to nothing, which both rasters place at the circle by their own arithmetic, so the
/// circle is kept off the pixel centres: one at (114, 58) on a circle of radius 5 about (110, 55)
/// fell on either side.
#[test]
fn a_shrinking_radial_shading_is_read_backwards() {
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Radial {
                start: Point::new(100.0, 50.0),
                start_radius: 45.0,
                end: Point::new(110.3, 55.2),
                end_radius: 5.1,
                ramp: three(1.0),
                extend: (true, false),
            },
            Transform::IDENTITY,
        ),
    ));
    exact(&list);
}

/// §8.7.4.5.4's circles forming a cone have no ECMA-388 ellipse family (section 18.3.1.2 calls
/// that outside "rendered inconsistently"), so they are the oracle's region, named.
#[test]
fn a_radial_cone_is_a_named_region() {
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Radial {
                start: Point::new(40.0, 50.0),
                start_radius: 5.0,
                end: Point::new(150.0, 50.0),
                end_radius: 20.0,
                ramp: three(1.0),
                extend: (true, true),
            },
            Transform::IDENTITY,
        ),
    ));
    assert_eq!(regions(&list), [Construct::Shading]);
}

/// Review 3174's H15: circles that touch from inside put the brush's origin on its ellipse, where
/// section 18.3.1.2 calls the outside "rendered inconsistently"; §8.7.4.5.4 paints nothing past
/// their common tangent, so the family is the region. Circles a little apart keep the brush.
#[test]
fn circles_that_touch_from_inside_are_a_named_region() {
    let family = |start: Point| {
        let mut list = page();
        list.push(fill_under(
            rectangle(0.0, 0.0, 200.0, 100.0),
            Transform::IDENTITY,
            shaded(
                ShadingKind::Radial {
                    start,
                    start_radius: 0.0,
                    end: Point::new(80.3, 50.0),
                    end_radius: 10.1,
                    ramp: three(1.0),
                    extend: (true, true),
                },
                Transform::IDENTITY,
            ),
        ));
        regions(&list)
    };
    assert_eq!(family(Point::new(70.2, 50.0)), [Construct::Shading]);
    assert_eq!(family(Point::new(90.4, 50.0)), [Construct::Shading]);
    assert_eq!(family(Point::new(71.2, 50.0)), []);
}

/// A ramp of 256 stops along a curve is re-stopped under 100 within a quarter level, and so
/// reads back within one.
#[test]
fn a_dense_smooth_ramp_is_re_stopped_and_reads_back_within_a_level() {
    #[expect(clippy::cast_precision_loss, reason = "i < 256")]
    let dense: Vec<(f32, Color)> = (0..256)
        .map(|i| {
            let t = i as f32 / 255.0;
            (t, Color::rgb(t * t, 1.0 - t, (t * 3.0).sin().abs()))
        })
        .collect();
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Axial {
                start: Point::new(0.0, 0.0),
                end: Point::new(200.0, 0.0),
                ramp: ramp(&dense),
                extend: (true, true),
            },
            Transform::IDENTITY,
        ),
    ));
    exact(&list);
}

/// A ramp no 100 stops follow within a quarter level stays the oracle's region, named.
#[test]
fn a_ramp_past_a_hundred_stops_is_a_named_region() {
    #[expect(clippy::cast_precision_loss, reason = "i < 200")]
    let saw: Vec<(f32, Color)> = (0..200)
        .map(|i| {
            (
                i as f32 / 199.0,
                Color::grey(if i % 2 == 0 { 0.0 } else { 1.0 }),
            )
        })
        .collect();
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Transform::IDENTITY,
        shaded(
            ShadingKind::Axial {
                start: Point::new(0.0, 0.0),
                end: Point::new(200.0, 0.0),
                ramp: ramp(&saw),
                extend: (true, true),
            },
            Transform::IDENTITY,
        ),
    ));
    assert_eq!(regions(&list), [Construct::GradientStops]);
}

/// A page of shared outlines of one length, two gradients and an image, for the two tests below.
fn busy_page(image: &Image) -> DisplayList {
    let mut list = page();
    for x in [0.0_f32, 40.0, 80.0, 120.0] {
        for (width, y, green) in [
            (10.0_f32, 0.0_f32, 0.0_f32),
            (12.0, 20.0, 0.2),
            (14.0, 40.0, 0.4),
            (16.0, 60.0, 0.6),
        ] {
            list.push(fill_under(
                rectangle(0.0, 0.0, width, 8.0),
                Transform::translate(x, y),
                Paint::Solid(Color::rgb(0.1, green, 0.5)),
            ));
        }
    }
    list.push(Command::Image {
        image: ImageSource::Decoded(image.clone()),
        transform: Transform::new(30.0, 0.0, 0.0, 30.0, 160.0, 60.0),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

fn an_image() -> Image {
    let data: Vec<u8> = (0..=255_u8)
        .step_by(17)
        .flat_map(|level| [level, !level, 128, 255])
        .take(64)
        .collect();
    Image {
        width: 4,
        height: 4,
        data: data.into(),
        interpolate: true,
        sample_alpha: SampleAlpha::Shape,
        layout: pdf_render::SampleLayout::Rgba,
    }
}

/// ADR 4510: the same job writes the same bytes. Each write's maps are seeded afresh, so writing
/// twice in one process is the test of an order taken from one.
#[test]
fn the_same_job_writes_the_same_bytes() {
    let image = an_image();
    let list = busy_page(&image);
    let first = written(&[&list, &list]).package;
    for _ in 0..8 {
        assert!(
            written(&[&list, &list]).package == first,
            "a write differed"
        );
    }
}

/// ADR 4511: an image painted on two pages is one part, which both pages' relationships name.
#[test]
fn an_image_on_two_pages_is_one_part() {
    let image = an_image();
    let list = busy_page(&image);
    let once = written(&[&list]).package;
    let twice = written(&[&list, &list]).package;
    let parts = |package: &[u8]| {
        package
            .windows(4)
            .filter(|window| *window == b".png")
            .count()
    };
    // A part's name stands in its local header and in the central directory.
    assert_eq!(parts(&once), 2);
    assert_eq!(parts(&twice), 2);
    let read = xps::read(&twice, &Limits::default()).expect("the package reads back");
    for back in &read {
        let compared = check::read_back(&list, back, target(&list)).expect("both draw");
        assert!(compared.within_bound(), "{compared:?}");
    }
}

/// ADR 4571: an image's samples are keyed before they are encoded — by the `Arc` the list shares
/// them through, and then by their content — so an image painted on two pages, and the same
/// samples decoded again into another `Arc`, take one PNG encoding and are one part.
#[test]
fn a_repeated_image_is_encoded_once() {
    let image = an_image();
    let list = busy_page(&image);
    let again = Image {
        data: image.data.to_vec().into(),
        ..image.clone()
    };
    assert!(!Arc::ptr_eq(&image.data, &again.data));
    let other = busy_page(&again);
    let written = written(&[&list, &list, &other]);
    assert_eq!(written.samples_encoded, 1);
    let parts = written
        .package
        .windows(4)
        .filter(|window| *window == b".png")
        .count();
    assert_eq!(parts, 2, "one part, named in its header and the directory");
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    for back in &read {
        let compared = check::read_back(&list, back, target(&list)).expect("both draw");
        assert!(compared.within_bound(), "{compared:?}");
    }
}

/// A line of glyphs filled with a shading pattern (§8.7.2: the pattern's space is fixed to the
/// page, so every glyph's shading is the one field, placed in the list's space; ADR 4840),
/// written as paths with the gradient brush a `<Path>` takes, beside glyph runs that state the text
/// and paint nothing (ADR 4877). Every glyph goes into a run, the runs carry the line's text, and
/// the page reads back within the level, for an axial and a radial shading alike.
#[test]
fn glyphs_filled_with_a_shading_pattern_are_runs_that_keep_their_text() {
    let mut outline = Path::new();
    for (x0, y0, x1, y1) in [(0.05, 0.0, 0.6, 0.7), (0.15, 0.1, 0.5, 0.6)] {
        outline.push(PathCommand::MoveTo(Point::new(x0, y0)));
        outline.push(PathCommand::LineTo(Point::new(x1, y0)));
        outline.push(PathCommand::LineTo(Point::new(x1, y1)));
        outline.push(PathCommand::LineTo(Point::new(x0, y1)));
        outline.push(PathCommand::Close);
    }
    let outline = Arc::new(outline);
    let axial = ShadingKind::Axial {
        start: Point::new(20.0, 0.0),
        end: Point::new(70.0, 0.0),
        ramp: three(1.0),
        extend: (true, true),
    };
    let radial = ShadingKind::Radial {
        start: Point::new(40.0, 70.0),
        start_radius: 0.0,
        end: Point::new(45.0, 70.0),
        end_radius: 40.0,
        ramp: three(0.8),
        extend: (true, true),
    };
    for kind in [axial, radial] {
        let kind = Arc::new(kind);
        let mut list = page();
        let mut glyphs = Vec::new();
        for ((code, x), text) in (0_u32..).zip([20.0, 36.0, 52.0]).zip(["Q", "u", "o"]) {
            let transform = Transform::new(24.0, 0.0, 0.0, 24.0, x, 60.0);
            list.push(fill_under(
                outline.as_ref().clone(),
                transform,
                Paint::Shading(Arc::new(Shading {
                    kind: Arc::clone(&kind),
                    transform: Transform::IDENTITY,
                    background: None,
                    anti_alias: false,
                })),
            ));
            let Some(Command::Fill { path, .. }) = list.commands().last() else {
                unreachable!("the fill was just pushed");
            };
            glyphs.push(pdf_render::GlyphMark {
                outline: Arc::clone(path),
                transform,
                font: 7,
                code,
                advance: 0.66,
                text: text.to_owned(),
                tiling: None,
                stroke: None,
                filled: true,
            });
        }
        let page_to_write = PageToWrite {
            list: &list,
            target: target(&list),
            glyphs: &glyphs,
            tiled_fills: &[],
            images: &[],
            colours: &[],
        };
        let written = xps::write(
            &[page_to_write],
            &Ticket::default(),
            &xps::Options::default(),
        )
        .expect("the job writes");
        assert!(written.fallbacks.is_empty(), "{:?}", written.fallbacks);
        assert_eq!(written.glyphs.in_runs, 3, "{:?}", written.glyphs);
        assert!(written.glyphs.as_paths.is_empty(), "{:?}", written.glyphs);
        let pages =
            xps::read_pages(&written.package, &Limits::default()).expect("the package reads back");
        let text: String = pages[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect();
        assert_eq!(text, "Quo", "the runs carry the line's text");
        let read = xps::read(&written.package, &Limits::default()).expect("the package reads");
        let compared = check::read_back(&list, &read[0], target(&list)).expect("both draw");
        assert!(compared.within_bound(), "{compared:?}");
        assert!(compared.keeps_every_mark(), "{compared:?}");
        assert!(compared.inked > 0, "the fixture drew something");
    }
}

/// A line of `n` glyphs at an unrounded size and unrounded origins, every glyph filled with the
/// one shading pattern `placed` puts on the page, in the list's space as the interpretation states
/// it (§8.7.2: the pattern matrix maps pattern space to the page's default space, whatever the
/// text matrix is when a glyph is shown). `moved` names a glyph whose pattern is placed `by` page
/// units to the right instead.
fn pattern_line(
    n: usize,
    placed: Transform,
    moved: Option<(usize, f32)>,
) -> (DisplayList, Vec<pdf_render::GlyphMark>, String) {
    let outline = Arc::new(rectangle(0.05, 0.0, 0.6, 0.7));
    let kind = Arc::new(ShadingKind::Axial {
        start: Point::new(10.0, 0.0),
        end: Point::new(90.0, 0.0),
        ramp: three(1.0),
        extend: (true, true),
    });
    let letters = "Patterned line of text";
    let mut list = page();
    let mut glyphs = Vec::new();
    let mut text = String::new();
    let mut x = 12.3_f32;
    for (code, letter) in (0_u32..).zip(letters.chars().take(n)) {
        let transform = Transform::new(7.3, 0.0, 0.0, 7.3, x, 60.37);
        let pattern = match moved {
            Some((at, by)) if at == code as usize => placed.then(Transform::translate(by, 0.0)),
            _ => placed,
        };
        list.push(fill_under(
            outline.as_ref().clone(),
            transform,
            Paint::Shading(Arc::new(Shading {
                kind: Arc::clone(&kind),
                transform: pattern,
                background: None,
                anti_alias: false,
            })),
        ));
        let Some(Command::Fill { path, .. }) = list.commands().last() else {
            unreachable!("the fill was just pushed");
        };
        glyphs.push(pdf_render::GlyphMark {
            outline: Arc::clone(path),
            transform,
            font: 7,
            code,
            advance: 0.66,
            text: letter.to_string(),
            tiling: None,
            stroke: None,
            filled: true,
        });
        text.push(letter);
        x += 0.66 * 7.3;
    }
    (list, glyphs, text)
}

/// The markup of every fixed page in `package`, inflated: the local headers APPNOTE section 4.3.7
/// lays out, each followed by its name and its deflated (method 8) or stored body.
#[expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "offsets inside the package this test wrote, each header read whole"
)]
fn page_markup(package: &[u8]) -> String {
    use std::io::Read as _;
    let word = |at: usize| u16::from_le_bytes([package[at], package[at + 1]]);
    let long = |at: usize| u32::from_le_bytes(package[at..at + 4].try_into().expect("four bytes"));
    let mut out = String::new();
    let mut at = 0;
    while at + 30 <= package.len() && long(at) == 0x0403_4b50 {
        let method = word(at + 8);
        let compressed = long(at + 18) as usize;
        let name_length = usize::from(word(at + 26));
        let name = String::from_utf8_lossy(&package[at + 30..at + 30 + name_length]).into_owned();
        let body = &package[at + 30 + name_length..at + 30 + name_length + compressed];
        if std::path::Path::new(&name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("fpage"))
        {
            if method == 8 {
                flate2::read::DeflateDecoder::new(body)
                    .read_to_string(&mut out)
                    .expect("a page part inflates");
            } else {
                out.push_str(&String::from_utf8_lossy(body));
            }
        }
        at += 30 + name_length + compressed;
    }
    out
}

fn written_with_glyphs(list: &DisplayList, glyphs: &[pdf_render::GlyphMark]) -> Written {
    let page_to_write = PageToWrite {
        list,
        target: target(list),
        glyphs,
        tiled_fills: &[],
        images: &[],
        colours: &[],
    };
    xps::write(
        &[page_to_write],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the job writes")
}

/// ADR 4838: the glyphs of a line filled with one shading pattern state one brush (§8.7.2 fixes the
/// pattern to the page, whatever each glyph's text rendering matrix of §9.4.4 is), and stated in
/// the run's space from the list's (ADR 4840) every glyph's brush is the run's to the byte, so the
/// line at an unrounded size and unrounded origins is one run that keeps its text, within the
/// level, with no tolerance to derive.
#[test]
fn a_line_under_one_shading_pattern_is_one_run() {
    let placed = Transform::new(1.3, 0.2, -0.1, 1.1, 3.7, 5.1);
    let (list, glyphs, text) = pattern_line(22, placed, None);
    let written = written_with_glyphs(&list, &glyphs);
    assert!(written.fallbacks.is_empty(), "{:?}", written.fallbacks);
    assert_eq!(written.glyphs.in_runs, 22, "{:?}", written.glyphs);
    let package = page_markup(&written.package);
    assert_eq!(
        package.matches("<Glyphs ").count(),
        1,
        "one run for the line"
    );
    let pages =
        xps::read_pages(&written.package, &Limits::default()).expect("the package reads back");
    let read_text: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(read_text, text);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads");
    let compared = check::read_back(&list, &read[0], target(&list)).expect("both draw");
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
}

/// ADR 4877: Windows' XPS print path keeps a run's text and drops a gradient brush in its
/// `<Glyphs.Fill>` (CI run 47771875350 printed none of `pattern-text.pdf`'s 1 389 inked pixels), so
/// a shaded glyph is painted by the `<Path>` a shaded fill is written as. Its run, which "supports
/// search and selection features in viewing consumers" (ECMA-388 section 12.1), is a trace no
/// eight-bit pixel shows (ADR 4898), since the same path dropped a run with no `Fill`. The line
/// keeps its text, every glyph is a path with its brush, and the page reads back within the level.
#[test]
fn a_shaded_glyph_is_painted_by_its_path_and_its_run_states_the_text_as_a_trace() {
    let placed = Transform::new(1.3, 0.2, -0.1, 1.1, 3.7, 5.1);
    let (list, glyphs, text) = pattern_line(6, placed, None);
    let written = written_with_glyphs(&list, &glyphs);
    assert!(written.fallbacks.is_empty(), "{:?}", written.fallbacks);
    assert_eq!(written.glyphs.in_runs, 6, "{:?}", written.glyphs);
    let markup = page_markup(&written.package);
    assert!(
        !markup.contains("<Glyphs.Fill>"),
        "no run is filled with a brush"
    );
    let runs: Vec<&str> = markup
        .split("<Glyphs ")
        .skip(1)
        .map(|rest| rest.split_once("/>").map_or(rest, |(run, _)| run))
        .collect();
    assert_eq!(runs.len(), 1, "one run for the line");
    // ADR 4898: Microsoft Print to PDF drops a run with no `Fill` (CI run 47801010719), so the
    // run is filled black at an opacity whose largest change to any pixel, the opacity itself
    // (section 18.5's painter's model: (1 − o·coverage)·below + o·coverage·black), is under half
    // of one level of 255.
    for run in &runs {
        assert!(
            run.contains("Fill=\"#FF000000\""),
            "the run is filled: {run}"
        );
        let opacity: f64 = run
            .split_once("Opacity=\"")
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(value, _)| value.parse().expect("a number"))
            .expect("the run states an opacity");
        assert!(opacity > 0.0, "{run}");
        assert!(opacity * 255.0 < 0.5, "{run}");
    }
    assert_eq!(
        markup.matches("<Path.Fill><LinearGradientBrush").count(),
        6,
        "each glyph is a path filled with its brush"
    );
    let pages =
        xps::read_pages(&written.package, &Limits::default()).expect("the package reads back");
    let read_text: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(read_text, text);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads");
    let compared = check::read_back(&list, &read[0], target(&list)).expect("both draw");
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
    assert!(compared.inked > 0, "the line drew something");
}

/// A glyph whose pattern sits a hundredth of a unit away — a field moved by about 0.02 device pixels
/// at the fixture's 150 dpi — states another brush on its own path, and stays a glyph of the line's
/// one run, a black trace that carries no brush to differ by (ADRs 4877, 4898).
#[test]
fn a_glyph_under_a_moved_pattern_stays_in_the_lines_run() {
    let placed = Transform::new(1.3, 0.2, -0.1, 1.1, 3.7, 5.1);
    let (list, glyphs, _) = pattern_line(6, placed, Some((3, 0.01)));
    let written = written_with_glyphs(&list, &glyphs);
    assert_eq!(written.glyphs.in_runs, 6, "{:?}", written.glyphs);
    let package = page_markup(&written.package);
    assert_eq!(package.matches("<Glyphs ").count(), 1, "one run");
    assert_eq!(
        package.matches("<Path.Fill><LinearGradientBrush").count(),
        6,
        "each glyph's path states its brush"
    );
}

/// The `StartPoint` of the first gradient brush in `markup`.
fn start_point(markup: &str) -> (f32, f32) {
    let (_, rest) = markup
        .split_once("StartPoint=\"")
        .expect("a linear gradient brush");
    let (value, _) = rest.split_once('"').expect("the value closes");
    let (x, y) = value.split_once(',').expect("two numbers");
    (x.parse().expect("a number"), y.parse().expect("a number"))
}

fn assert_at(stated: (f32, f32), expected: (f32, f32)) {
    assert!(
        (stated.0 - expected.0).abs() < 1e-3 && (stated.1 - expected.1).abs() < 1e-3,
        "the brush starts at {stated:?}, not {expected:?}"
    );
}

/// ADR 4840: `pdf_render::Shading::transform` maps the shading into the list's space — the oracle
/// places it with the page's transform alone, and §8.7.2 fixes a pattern to the page's default space
/// whatever transform is in force where it paints — while ECMA-388 section 13 defines a brush
/// "relative to a coordinate space", the element's own, its `RenderTransform` included. So a path
/// drawn under `T` states its brush at `T⁻¹` of the list's points, a shaded glyph's path among them.
/// Check 3's read-back cannot see a brush moved by the
/// command's transform, because the reader undid what the writer did; the markup's numbers can.
#[test]
fn a_brush_is_stated_in_its_elements_space_from_the_lists_shading() {
    let axial = || ShadingKind::Axial {
        start: Point::new(30.0, 50.0),
        end: Point::new(170.0, 50.0),
        ramp: three(1.0),
        extend: (true, true),
    };
    // A path of 50 by 25 under a scale of 2 at (10, 20): the list's (30, 50) is the path's (10, 15).
    let mut list = page();
    list.push(fill_under(
        rectangle(0.0, 0.0, 50.0, 25.0),
        Transform::new(2.0, 0.0, 0.0, 2.0, 10.0, 20.0),
        shaded(axial(), Transform::IDENTITY),
    ));
    let written = written(&[&list]);
    assert_at(start_point(&page_markup(&written.package)), (10.0, 15.0));

    // A glyph of 24 at (40, 60) is painted by its path under that transform (ADR 4877), so the
    // list's (30, 50) is the path's (-10/24, -10/24).
    let (mut list, glyphs, _) = pattern_line(1, Transform::IDENTITY, None);
    let Some(Command::Fill { path, paint, .. }) = list.commands().first().cloned() else {
        unreachable!("the line's one glyph");
    };
    let Paint::Shading(shading) = paint else {
        unreachable!("the line is shaded");
    };
    let transform = Transform::new(24.0, 0.0, 0.0, 24.0, 40.0, 60.0);
    list = page();
    list.push(Command::Fill {
        path: Arc::clone(&path),
        transform,
        fill_rule: FillRule::NonZero,
        paint: Paint::Shading(Arc::new(Shading {
            kind: Arc::new(axial()),
            ..shading.as_ref().clone()
        })),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let glyph = pdf_render::GlyphMark {
        outline: path,
        transform,
        ..glyphs[0].clone()
    };
    let written = written_with_glyphs(&list, &[glyph]);
    assert_eq!(written.glyphs.in_runs, 1, "{:?}", written.glyphs);
    assert_at(
        start_point(&page_markup(&written.package)),
        (-10.0 / 24.0, -10.0 / 24.0),
    );
}
