//! A soft mask ECMA-388 cannot state — a luminosity mask, or one with a transfer function — as
//! the `ImageBrush` `OpacityMask` of the oracle's mask values at the job's pixels (ADR 4927).
//!
//! ISO 32000-2 §11.6.5.1 derives a luminosity mask's values from the colour of its group, and
//! ECMA-388 section 13.8 reads only an opacity mask's alpha, so the writer states the mask as the
//! values the oracle computed. Each test reads the markup's own numbers — where the brush is placed
//! — and holds the package to check 3's derived bound of one level a channel against the oracle.
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not write must fail loudly"
)]

use std::num::NonZeroU64;
use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, DisplayList, FillRule, Luminance, Path, PathCommand, Point, Rect, Size, SoftMask,
    SoftMaskKind, TargetSpec, Transfer, Transform,
};
use print_job::check::{self, ReadBack};
use print_job::ticket::Ticket;
use print_job::xps::{self, Limits, PageToWrite, Written};

/// A page of 200 × 100 points.
fn page() -> DisplayList {
    let mut list = DisplayList::new(Size::new(200.0, 100.0));
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(200.0, 100.0),
    ));
    list
}

/// The page at 150 dots per inch, upright.
fn upright(list: &DisplayList) -> TargetSpec {
    TargetSpec::for_page(list, 150.0 / 72.0, 1 << 26).expect("a small page has a target")
}

/// The page at 150 dots per inch, turned a quarter clockwise: a landscape page on portrait paper.
fn turned(list: &DisplayList) -> TargetSpec {
    let upright = upright(list);
    let rows = f32::from(u16::try_from(upright.height).expect("a small page"));
    TargetSpec {
        width: upright.height,
        height: upright.width,
        // The upright raster's pixel (u, v) at (rows − v, u): its top row down the right edge.
        transform: upright
            .transform
            .then(Transform::new(0.0, 1.0, -1.0, 0.0, rows, 0.0)),
    }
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

fn fill(path: Path, colour: Color) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// The masked content: a red rectangle over (20, 10)–(180, 90) on a pale page.
const CONTENT: [f32; 4] = [20.0, 10.0, 180.0, 90.0];

/// A page with `mask` over [`CONTENT`].
fn masked(mut list: DisplayList, mask: SoftMask) -> DisplayList {
    list.push(fill(
        rectangle(0.0, 0.0, 200.0, 100.0),
        Color::rgb(0.9, 0.95, 1.0),
    ));
    let id = list.add_soft_mask(mask).expect("room for a mask");
    let [x0, y0, x1, y1] = CONTENT;
    let Command::Fill {
        path,
        transform,
        fill_rule,
        paint,
        clip,
        blend,
        ..
    } = fill(rectangle(x0, y0, x1, y1), Color::rgb(0.8, 0.1, 0.1))
    else {
        unreachable!("`fill` makes a fill")
    };
    list.push(Command::Fill {
        path,
        transform,
        fill_rule,
        paint,
        clip,
        mask: Some(id),
        blend,
    });
    list
}

/// ADR 4896's example: an opaque grey 0.75 over a grey 0.25, on a black `/BC`. §11.5.3 makes the
/// mask the luminosity of the composite — 0.25 left of x = 80, 0.75 from it to 180, and the
/// backdrop's 0 elsewhere — where restating the greys as alphas would give 0.8125 where they meet.
fn luminosity() -> SoftMask {
    SoftMask {
        commands: vec![
            fill(
                rectangle(10.0, 0.0, 120.0, 100.0),
                Color::rgb(0.25, 0.25, 0.25),
            ),
            fill(
                rectangle(80.0, 0.0, 180.0, 100.0),
                Color::rgb(0.75, 0.75, 0.75),
            ),
        ],
        kind: SoftMaskKind::Luminosity {
            backdrop: Color::rgb(0.0, 0.0, 0.0),
        },
        transfer: None,
        luminance: Some(Luminance::device_rgb()),
        black: None,
    }
}

/// An alpha mask with Table 144's `/TR`: the inverse, so that the shape's alpha of 0.3 is 0.7 and
/// where nothing is drawn the mask is 1.
fn inverted_alpha() -> SoftMask {
    let mut table = [0_u8; 256];
    for (at, value) in table.iter_mut().enumerate() {
        *value = u8::MAX.saturating_sub(u8::try_from(at).expect("an eight-bit input"));
    }
    SoftMask {
        commands: vec![fill(
            rectangle(60.0, 20.0, 140.0, 80.0),
            Color {
                a: 0.3,
                ..Color::rgb(0.0, 0.0, 0.0)
            },
        )],
        kind: SoftMaskKind::Alpha,
        transfer: Some(Transfer::from_samples(table)),
        luminance: None,
        black: None,
    }
}

/// Writes the page at `target`, reads it back and compares.
fn round_trip(list: &DisplayList, target: TargetSpec) -> (Written, ReadBack) {
    round_trip_within(list, target, None)
}

/// The same under a budget of `band_pixels` a raster.
fn round_trip_within(
    list: &DisplayList,
    target: TargetSpec,
    band_pixels: Option<NonZeroU64>,
) -> (Written, ReadBack) {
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
        &xps::Options {
            band_pixels,
            ..xps::Options::default()
        },
    )
    .expect("the page writes");
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let compared = check::read_back(list, &read[0], target).expect("both draw");
    (written, compared)
}

/// The mask brush's `Transform` and `Viewbox` as the markup states them.
fn brush_numbers(markup: &str) -> (Transform, [f32; 4]) {
    let brush = markup
        .split("<Canvas.OpacityMask><ImageBrush ")
        .nth(1)
        .expect("the mask is an image brush");
    let attribute = |name: &str| -> Vec<f32> {
        let value = brush
            .split(&format!(" {name}=\""))
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the brush states it");
        value
            .split(',')
            .map(|number| number.parse().expect("a number"))
            .collect()
    };
    let m = attribute("Transform");
    let viewbox = attribute("Viewbox");
    (
        Transform::new(m[0], m[1], m[2], m[3], m[4], m[5]),
        [viewbox[0], viewbox[1], viewbox[2], viewbox[3]],
    )
}

/// The page writes with no fallback, its mask an image brush whose unit square covers
/// [`CONTENT`] and reaches past it by at most two job pixels and a half each side (the content's
/// extent, a pixel for anti-aliasing, and the rounding out to whole pixels), one image pixel a
/// job pixel; and the package draws within check 3's bound of the oracle.
fn holds(list: &DisplayList, target: TargetSpec) {
    let (written, compared) = round_trip(list, target);
    assert_eq!(written.fallbacks, [], "the mask is stated, not a region");
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
    let markup = page_markup(&written.package);
    let (placement, [_, _, width, height]) = brush_numbers(&markup);
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .map(|(x, y)| placement.apply(Point::new(x, y)));
    let covered = corners.iter().skip(1).fold(
        Rect::from_corners(corners[0], corners[0]),
        |rect, corner| rect.union(Rect::from_corners(*corner, *corner)),
    );
    let pixel = 72.0 / 150.0;
    let [x0, y0, x1, y1] = CONTENT;
    let reach = [
        x0 - covered.min.x,
        y0 - covered.min.y,
        covered.max.x - x1,
        covered.max.y - y1,
    ];
    println!(
        "{width} × {height} mask pixels, {} differing, at most {} levels; past the content {reach:?}",
        compared.differing, compared.max_difference
    );
    assert!(
        reach
            .iter()
            .all(|reach| (0.0..=2.5 * pixel).contains(reach)),
        "the brush covers {covered:?}: {reach:?} past the content"
    );
    // One image pixel a job pixel: the brush's device extent is its image's.
    let device = covered.mapped(target.transform);
    assert!(
        (device.width() - width).abs() < 0.01 && (device.height() - height).abs() < 0.01,
        "{width} × {height} image pixels over {device:?}"
    );
}

#[test]
fn a_luminosity_mask_is_an_image_brush_of_the_oracles_values() {
    holds(&masked(page(), luminosity()), upright(&page()));
}

#[test]
fn a_mask_with_a_transfer_function_is_an_image_brush_of_the_oracles_values() {
    holds(&masked(page(), inverted_alpha()), upright(&page()));
}

#[test]
fn a_mask_brush_is_placed_on_its_pixels_under_a_turned_job() {
    let target = turned(&page());
    assert_eq!(
        (target.width, target.height),
        (upright(&page()).height, upright(&page()).width)
    );
    holds(&masked(page(), luminosity()), target);
}

/// A mask past the job's budget is drawn in bands within it (ADRs 4999, 10047), each one image of the
/// mask's brush, and the read-back holds over their joins, upright and turned. The content is 160 by
/// 80 points, 333 by 167 pixels and the widening each side: in 4096 pixels go 12 rows of it upright,
/// at least 13 bands, and 24 turned, at least 13 again.
#[test]
fn a_mask_past_the_budget_is_drawn_in_bands_with_no_seam() {
    let list = masked(page(), luminosity());
    for target in [upright(&page()), turned(&page())] {
        let (written, compared) = round_trip_within(&list, target, NonZeroU64::new(4096));
        assert_eq!(written.fallbacks, [], "the mask is stated, not a region");
        assert!(compared.within_bound(), "{compared:?}");
        assert!(compared.keeps_every_mark(), "{compared:?}");
        let markup = page_markup(&written.package);
        let mask = markup
            .split("<Canvas.OpacityMask>")
            .nth(1)
            .and_then(|rest| rest.split("</Canvas.OpacityMask>").next())
            .expect("the content has an opacity mask");
        let bands: Vec<f32> = mask
            .split(" Viewbox=\"0,0,")
            .skip(1)
            .filter_map(|rest| {
                let mut numbers = rest.split('"').next()?.split(',');
                Some(numbers.next()?.parse::<f32>().ok()? * numbers.next()?.parse::<f32>().ok()?)
            })
            // The first is the visual brush's own, the page.
            .skip(1)
            .collect();
        assert!(bands.len() >= 13, "{} bands", bands.len());
        assert!(bands.iter().all(|pixels| *pixels <= 4096.0), "{bands:?}");
    }
}

/// The markup of every fixed page in `package`, inflated: the local headers APPNOTE section 4.3.7
/// lays out, each followed by its name and its deflated (method 8) or stored body. The same
/// reading as `gradients.rs`'s.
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
