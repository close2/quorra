//! What a v3 queue's XGC is expected to flatten (ADR 5055): RFC 0017 section 3.5's *v3* column,
//! counted from the package read back.
//!
//! The expected values are that column's rows: an image is a bitmap of its own samples, an element
//! or canvas under an opacity below one is a bitmap of its device area at the printer's
//! resolution and its contents are inside it, an opaque solid fill is a GDI path and costs no
//! bitmap; each bitmap is 24 bits a pixel with rows padded to four bytes, as GDI spools it
//! uncompressed (KB 919543).

use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Image, ImageSource, Paint, SampleAlpha};
use pdf_render::{Command, DisplayList, FillRule, Path, PathCommand, Point, Rect, Size, Transform};
use print_job::ticket::Ticket;
use print_job::xgc::{self, Flattened};
use print_job::xps::{self, Limits};

fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(x0, y0)));
    path.push(PathCommand::LineTo(Point::new(x1, y0)));
    path.push(PathCommand::LineTo(Point::new(x1, y1)));
    path.push(PathCommand::LineTo(Point::new(x0, y1)));
    path.push(PathCommand::Close);
    path
}

fn fill(path: Path, alpha: f32) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color {
            r: 0.2,
            g: 0.4,
            b: 0.6,
            a: alpha,
        }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// A 300 × 200 point page: an opaque bar, a 10 × 20 sample image on a 50 × 50 point square, a
/// translucent 30 × 30 square, and a group at 0.5 over a 100 × 50 point area holding a
/// translucent fill of its own.
fn page() -> DisplayList {
    let mut list = DisplayList::new(Size::new(300.0, 200.0));
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(300.0, 200.0),
    ));
    list.push(fill(rectangle(0.0, 0.0, 300.0, 10.0), 1.0));
    list.push(Command::Image {
        image: ImageSource::Decoded(Image {
            width: 10,
            height: 20,
            data: vec![128_u8; 10 * 20 * 4].into(),
            interpolate: true,
            sample_alpha: SampleAlpha::Opacity,
            layout: pdf_render::SampleLayout::Rgba,
        }),
        transform: Transform::new(50.0, 0.0, 0.0, 50.0, 20.0, 20.0),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list.push(fill(rectangle(100.0, 20.0, 130.0, 50.0), 0.5));
    list.push(Command::Group {
        commands: vec![
            fill(rectangle(150.0, 100.0, 250.0, 150.0), 1.0),
            fill(rectangle(160.0, 110.0, 170.0, 120.0), 0.5),
        ],
        alpha: 0.5,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
        isolated: true,
        knockout: false,
        alpha_is_shape: false,
        blending: None,
    });
    list
}

#[test]
fn each_construct_the_v3_column_flattens_is_counted_at_its_own_cost() {
    // At 144 dpi a point is two pixels.
    let prediction = xgc::predict(&[page()], 144.0);
    let kinds: Vec<Flattened> = prediction
        .flattenings
        .iter()
        .map(|flattening| flattening.construct)
        .collect();
    assert_eq!(
        kinds,
        vec![Flattened::Image, Flattened::Opacity, Flattened::Opacity],
        "the opaque bar is a path, and the group's inner fill is inside the group's bitmap"
    );
    // The image: its own 10 × 20 samples, 30 bytes a row padded to 32.
    assert_eq!(prediction.flattenings[0].pixels, 200);
    assert_eq!(prediction.flattenings[0].bytes, 32 * 20);
    // The translucent square: 60 × 60 pixels, 180 bytes a row.
    assert_eq!(prediction.flattenings[1].pixels, 3_600);
    assert_eq!(prediction.flattenings[1].bytes, 180 * 60);
    // The group: 200 × 100 pixels, 600 bytes a row.
    assert_eq!(prediction.flattenings[2].pixels, 20_000);
    assert_eq!(prediction.flattenings[2].bytes, 600 * 100);
    assert_eq!(prediction.bytes, 32 * 20 + 180 * 60 + 600 * 100);
    let largest = prediction.largest().expect("one is largest");
    assert_eq!(largest.construct, Flattened::Opacity);
    assert_eq!(largest.bytes, 60_000);
    assert_eq!(
        prediction.by_construct(),
        vec![
            (Flattened::Opacity, 23_600, 180 * 60 + 600 * 100),
            (Flattened::Image, 200, 32 * 20)
        ]
    );
}

#[test]
fn a_doubled_resolution_quadruples_an_areas_bitmap_and_leaves_an_images_samples() {
    let at_144 = xgc::predict(&[page()], 144.0);
    let at_288 = xgc::predict(&[page()], 288.0);
    assert_eq!(at_288.flattenings[0].bytes, at_144.flattenings[0].bytes);
    assert_eq!(
        at_288.flattenings[2].pixels,
        4 * at_144.flattenings[2].pixels
    );
}

#[test]
fn the_package_read_back_keeps_what_the_prediction_counts() {
    let list = page();
    let written = xps::write(
        &[xps::PageToWrite {
            list: &list,
            target: pdf_render::TargetSpec::for_page(&list, 2.0, 1 << 26).expect("a small page"),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        }],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the package is written");
    let sheets = xps::read(&written.package, &Limits::default()).expect("the package reads");
    let prediction = xgc::predict(&sheets, 144.0);
    let kinds: Vec<Flattened> = prediction
        .flattenings
        .iter()
        .map(|flattening| flattening.construct)
        .collect();
    assert_eq!(
        kinds,
        vec![Flattened::Image, Flattened::Opacity, Flattened::Opacity]
    );
    assert_eq!(prediction.flattenings[2].bytes, 600 * 100);
}

#[test]
fn four_up_pages_are_predicted_on_one_sheet_at_their_scaled_size() {
    fn page_entry(list: &DisplayList, target: pdf_render::TargetSpec) -> xps::PageToWrite<'_> {
        xps::PageToWrite {
            list,
            target,
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        }
    }
    let mut cell = DisplayList::new(Size::new(200.0, 100.0));
    cell.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(200.0, 100.0),
    ));
    cell.push(fill(rectangle(0.0, 0.0, 200.0, 100.0), 0.5));
    let target = pdf_render::TargetSpec::for_page(&cell, 1.0, 1 << 26).expect("a small page");
    let pages = [
        page_entry(&cell, target),
        page_entry(&cell, target),
        page_entry(&cell, target),
        page_entry(&cell, target),
    ];
    let sheet = xps::SheetToWrite {
        size: (200.0, 100.0),
        cells: vec![
            xps::PlacedPage {
                page: 0,
                origin: (0.0, 50.0),
                scale: 0.5,
            },
            xps::PlacedPage {
                page: 1,
                origin: (100.0, 50.0),
                scale: 0.5,
            },
            xps::PlacedPage {
                page: 2,
                origin: (0.0, 0.0),
                scale: 0.5,
            },
            xps::PlacedPage {
                page: 3,
                origin: (100.0, 0.0),
                scale: 0.5,
            },
        ],
        media: None,
    };
    let written = xps::write_sheets(
        &pages,
        &[sheet],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the 4-up package is written");
    let read = xps::read_pages(&written.package, &Limits::default()).expect("the package reads");
    assert_eq!(read.len(), 4);
    let prediction = xgc::predict_pages(&read, 72.0);
    assert_eq!(prediction.flattenings.len(), 4);
    assert!(
        prediction.flattenings.iter().all(|item| item.sheet == 0),
        "{:?}",
        prediction.flattenings
    );
    // Four half-scale 200x100 cells cover one 200x100 sheet at 72 dpi: 20_000 px, 60_000 bytes.
    let pixels: u64 = prediction.flattenings.iter().map(|item| item.pixels).sum();
    assert_eq!(pixels, 20_000, "{:?}", prediction.flattenings);
    assert_eq!(prediction.bytes, 60_000, "{:?}", prediction.flattenings);
}
