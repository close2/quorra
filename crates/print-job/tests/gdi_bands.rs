//! RFC 0017 section 3.8's GDI raster transport (ADRs 5053 and 5054): a sheet the oracle drew, cut
//! into strips of `gdi::STRIP_ROWS` rows, white strips left out, grey strips at eight bits, and the
//! spool counted against the budget before anything is sent.
//!
//! The expected value is the oracle's own raster of the page over white: a strip is a window of the
//! sheet's own device grid (ADR 4999), so the stream read back is that raster pixel for pixel, and
//! a row no strip holds is white because the oracle drew white there. The spool's expected size is
//! \[MS-EMF\] section 2.3.1.7's `EMR_STRETCHDIBITS` record, summed.
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not write must fail loudly, and the arithmetic is on \
              pages of a few hundred pixels"
)]

use std::num::NonZeroU64;
use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, DisplayList, FillRule, Path, PathCommand, Point, Raster, Rasterizer as _, Rect, Size,
    TargetSpec, Transform,
};
use print_job::gdi::{self, Encoding, GdiError, Options, StripFormat};
use print_job::xps::{PlacedPage, SheetToWrite};

/// A page of 200 × 300 points, drawn at 72 dpi: a point a pixel.
fn page() -> DisplayList {
    let mut list = DisplayList::new(Size::new(200.0, 300.0));
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(200.0, 300.0),
    ));
    list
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

fn fill(list: &mut DisplayList, path: Path, (r, g, b): (f32, f32, f32)) {
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color { r, g, b, a: 1.0 }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
}

/// Rows 0–63 from the top hold a red bar, rows 64–127 a grey one with a slanted edge, rows 128–191
/// nothing, and the rest a black triangle: one colour strip, one grey, one white, two grey.
fn marked() -> DisplayList {
    let mut list = page();
    fill(
        &mut list,
        rectangle(20.0, 250.0, 180.0, 290.0),
        (0.9, 0.1, 0.1),
    );
    let mut slanted = Path::new();
    slanted.push(PathCommand::MoveTo(Point::new(10.0, 180.0)));
    slanted.push(PathCommand::LineTo(Point::new(190.0, 190.0)));
    slanted.push(PathCommand::LineTo(Point::new(150.0, 230.0)));
    slanted.push(PathCommand::Close);
    fill(&mut list, slanted, (0.5, 0.5, 0.5));
    let mut triangle = Path::new();
    triangle.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
    triangle.push(PathCommand::LineTo(Point::new(200.0, 0.0)));
    triangle.push(PathCommand::LineTo(Point::new(100.0, 100.0)));
    triangle.push(PathCommand::Close);
    fill(&mut list, triangle, (0.0, 0.0, 0.0));
    list
}

fn options(encoding: Encoding) -> Options {
    Options {
        dpi: 72.0,
        encoding,
        band_pixels: None,
        budget: NonZeroU64::new(u64::MAX).expect("not zero"),
    }
}

/// The oracle's raster of `list` at 72 dpi, over white.
fn oracle(list: &DisplayList) -> Raster {
    let target = TargetSpec::for_page(list, 1.0, 1 << 26).expect("a small page");
    let mut raster = render_cpu::CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the oracle draws");
    for pixel in raster.data.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in pixel.iter_mut().take(3) {
            let level = (u16::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255;
            *channel = u8::try_from(level).expect("a level");
        }
        pixel[3] = 255;
    }
    raster
}

/// The largest difference in any channel between two rasters of one size.
fn largest_difference(left: &Raster, right: &Raster) -> u8 {
    assert_eq!((left.width, left.height), (right.width, right.height));
    left.data
        .iter()
        .zip(&right.data)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

fn own(list: &DisplayList) -> Vec<SheetToWrite> {
    vec![SheetToWrite::own(0, list)]
}

#[test]
fn uncompressed_strips_read_back_as_the_oracles_page_with_white_left_out_and_grey_at_eight_bits() {
    let list = marked();
    let written = gdi::write(&[&list], &own(&list), &options(Encoding::Uncompressed))
        .expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    let [sheet] = stream.sheets.as_slice() else {
        panic!("one sheet");
    };
    assert_eq!((sheet.width, sheet.height), (200, 300));
    // 300 rows are five strips: four of 64 and one of 44. The third, rows 128–191, is white.
    let tops: Vec<u32> = sheet.strips.iter().map(|strip| strip.top).collect();
    assert_eq!(tops, vec![0, 64, 192, 256], "the white strip is left out");
    assert_eq!(written.white, 1);
    let formats: Vec<StripFormat> = sheet.strips.iter().map(|strip| strip.format).collect();
    assert_eq!(
        formats,
        vec![
            StripFormat::Rgb24,
            StripFormat::Grey8,
            StripFormat::Grey8,
            StripFormat::Grey8
        ]
    );
    assert_eq!(written.grey, 3);
    // A grey strip is a row of 200 bytes, already a multiple of four; a colour one 600.
    assert_eq!(sheet.strips[1].bits.len(), 200 * 64);
    assert_eq!(sheet.strips[0].bits.len(), 600 * 64);
    assert_eq!(sheet.strips[3].height, 44);
    let back = gdi::sheet_raster(sheet).expect("the sheet decodes");
    assert_eq!(largest_difference(&back, &oracle(&list)), 0);
}

#[test]
fn png_strips_read_back_as_the_oracles_page() {
    let list = marked();
    let written =
        gdi::write(&[&list], &own(&list), &options(Encoding::Png)).expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    let sheet = &stream.sheets[0];
    assert!(
        sheet
            .strips
            .iter()
            .all(|strip| strip.format == StripFormat::Png)
    );
    assert_eq!(sheet.strips.len(), 4, "the white strip is left out");
    let back = gdi::sheet_raster(sheet).expect("the sheet decodes");
    assert_eq!(largest_difference(&back, &oracle(&list)), 0);
}

#[test]
fn the_spool_is_the_sum_of_each_strips_stretchdibits_record() {
    let list = marked();
    let written = gdi::write(&[&list], &own(&list), &options(Encoding::Uncompressed))
        .expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    let strips = &stream.sheets[0].strips;
    // [MS-EMF] 2.3.1.7: 80 bytes of fields, the 40-byte header, the colour table, the bits.
    assert_eq!(gdi::spool_bytes(&strips[0]), 80 + 40 + 600 * 64);
    assert_eq!(gdi::spool_bytes(&strips[1]), 80 + 40 + 1024 + 200 * 64);
    let sum: u64 = strips.iter().map(gdi::spool_bytes).sum();
    assert_eq!(written.spool, sum);
    assert_eq!(written.strips, 4);
}

#[test]
fn a_spool_past_the_budget_stops_at_the_strip_that_passes_it_and_one_within_it_is_written() {
    let list = marked();
    let whole = gdi::write(&[&list], &own(&list), &options(Encoding::Uncompressed))
        .expect("the stream is written");
    let mut at_the_budget = options(Encoding::Uncompressed);
    at_the_budget.budget = NonZeroU64::new(whole.spool).expect("not zero");
    assert_eq!(
        gdi::write(&[&list], &own(&list), &at_the_budget).map(|written| written.spool),
        Ok(whole.spool),
        "a spool equal to the budget is within it"
    );
    let mut under = options(Encoding::Uncompressed);
    under.budget = NonZeroU64::new(whole.spool - 1).expect("not zero");
    match gdi::write(&[&list], &own(&list), &under) {
        Err(GdiError::PastTheBudget {
            counted,
            budget,
            sheet,
            sheets,
        }) => {
            assert_eq!(
                (counted, budget, sheet, sheets),
                (whole.spool, whole.spool - 1, 1, 1)
            );
        }
        other => panic!("{other:?}"),
    }
    // The first strip alone passes a budget of one byte: the count stops there.
    let mut tiny = options(Encoding::Uncompressed);
    tiny.budget = NonZeroU64::MIN;
    match gdi::write(&[&list], &own(&list), &tiny) {
        Err(GdiError::PastTheBudget { counted, .. }) => {
            assert_eq!(counted, 80 + 40 + 600 * 64);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sheet_drawn_in_bands_is_the_same_pixels_and_its_strips_do_not_straddle_a_band() {
    let list = marked();
    let mut banded = options(Encoding::Uncompressed);
    // 130 rows a band: aligned down to two strips, so bands of 128, 128 and 44 rows.
    banded.band_pixels = NonZeroU64::new(200 * 130);
    let written = gdi::write(&[&list], &own(&list), &banded).expect("the stream is written");
    assert_eq!(written.bands, 3);
    let whole = gdi::write(&[&list], &own(&list), &options(Encoding::Uncompressed))
        .expect("the stream is written");
    assert_eq!(whole.bands, 1);
    assert_eq!(
        written.stream, whole.stream,
        "a band is the sheet's own pixels"
    );
    // Under a band of fewer rows than a strip, a strip is a band.
    let mut thin = options(Encoding::Uncompressed);
    thin.band_pixels = NonZeroU64::new(200 * 50);
    let written = gdi::write(&[&list], &own(&list), &thin).expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    assert!(
        stream.sheets[0]
            .strips
            .iter()
            .all(|strip| strip.height <= 50)
    );
    let back = gdi::sheet_raster(&stream.sheets[0]).expect("the sheet decodes");
    assert_eq!(largest_difference(&back, &oracle(&list)), 0);
}

#[test]
fn a_page_placed_on_a_sheet_lands_in_its_cell_and_the_rest_of_the_sheet_is_white() {
    let mut list = page();
    fill(
        &mut list,
        rectangle(0.0, 0.0, 200.0, 300.0),
        (0.0, 0.0, 0.0),
    );
    // A 400 × 300 sheet, the page at half size with its lower-left corner at (200, 0).
    let sheet = SheetToWrite {
        size: (400.0, 300.0),
        cells: vec![PlacedPage {
            page: 0,
            origin: (200.0, 0.0),
            scale: 0.5,
        }],
        media: None,
    };
    let written = gdi::write(&[&list], &[sheet], &options(Encoding::Uncompressed))
        .expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    let back = gdi::sheet_raster(&stream.sheets[0]).expect("the sheet decodes");
    assert_eq!((back.width, back.height), (400, 300));
    let at = |x: u32, y: u32| back.data[((y * 400 + x) * 4) as usize];
    // The cell is x 200–300 and, from the top, y 150–300.
    assert_eq!(at(250, 225), 0, "inside the cell");
    assert_eq!(at(250, 100), 255, "above the cell");
    assert_eq!(at(150, 225), 255, "left of the cell");
    assert_eq!(at(350, 225), 255, "right of the cell");
    // The rows above the cell are white strips, left out.
    assert_eq!(stream.sheets[0].strips[0].top, 128);
}

#[test]
fn a_blank_sheet_is_a_sheet_with_no_strip() {
    let list = page();
    let written =
        gdi::write(&[&list], &own(&list), &options(Encoding::Png)).expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    assert_eq!(stream.sheets.len(), 1);
    assert_eq!(stream.sheets[0].strips, Vec::new());
    assert_eq!(written.spool, 0);
    assert_eq!(written.white, 5);
}

#[test]
fn a_stream_the_writer_did_not_write_is_refused_by_name() {
    assert!(gdi::read(b"QGDIBND0\0\0\0\0").is_err());
    let list = marked();
    let written = gdi::write(&[&list], &own(&list), &options(Encoding::Uncompressed))
        .expect("the stream is written");
    let cut = &written.stream[..written.stream.len() - 1];
    let error = gdi::read(cut).expect_err("a stream one byte short");
    assert!(error.0.contains("ends inside"), "{error}");
}

/// A sheet takes the pixels a page of its size is drawn at (`TargetSpec::for_page`, ADR 9945): Letter
/// is 8.5 by 11 inches, so 816 by 1056 at 96 dpi, whose scale is no `f32`, and the sheet has no
/// column or row past the paper's.
#[test]
fn a_letter_sheet_at_96_dpi_has_no_row_past_the_paper() {
    let list = DisplayList::new(Size::new(612.0, 792.0));
    let options = Options {
        dpi: 96.0,
        ..options(Encoding::Uncompressed)
    };
    let written = gdi::write(&[&list], &own(&list), &options).expect("the stream is written");
    let stream = gdi::read(&written.stream).expect("the stream reads");
    assert_eq!(
        (stream.sheets[0].width, stream.sheets[0].height),
        (816, 1056)
    );
}

#[test]
fn non_positive_dpi_bad_sheet_sizes_and_overflowing_strips_are_refused() {
    for bad_dpi in [0.0_f32, -72.0, f32::NAN, f32::INFINITY] {
        let mut bytes = Vec::from(*b"QGDIBND1");
        bytes.extend_from_slice(&bad_dpi.to_bits().to_le_bytes());
        assert!(gdi::read(&bytes).is_err(), "dpi {bad_dpi}");
    }

    for (width, height) in [(0_u32, 10), (10, 0), (u32::MAX, 10), (10, u32::MAX)] {
        let mut bytes = Vec::from(*b"QGDIBND1");
        bytes.extend_from_slice(&72.0_f32.to_bits().to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        assert!(gdi::read(&bytes).is_err(), "sheet {width}x{height}");
    }

    // A strip at top = u32::MAX - 5 with height = 10 overflows u32 instead of fitting in 20 rows.
    let mut bytes = Vec::from(*b"QGDIBND1");
    bytes.extend_from_slice(&72.0_f32.to_bits().to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    bytes.extend_from_slice(&4_u32.to_le_bytes());
    bytes.extend_from_slice(&20_u32.to_le_bytes());
    bytes.extend_from_slice(&2_u32.to_le_bytes());
    bytes.extend_from_slice(&(u32::MAX - 5).to_le_bytes());
    bytes.extend_from_slice(&40_u32.to_le_bytes()); // biSize
    bytes.extend_from_slice(&4_u32.to_le_bytes()); // biWidth
    bytes.extend_from_slice(&10_u32.to_le_bytes()); // biHeight
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // biPlanes
    bytes.extend_from_slice(&24_u16.to_le_bytes()); // biBitCount
    bytes.extend_from_slice(&0_u32.to_le_bytes()); // BI_RGB
    bytes.extend_from_slice(&120_u32.to_le_bytes()); // biSizeImage (12 * 10)
    bytes.extend_from_slice(&[0_u8; 8]); // biXPelsPerMeter / biYPelsPerMeter
    bytes.extend_from_slice(&0_u32.to_le_bytes()); // biClrUsed
    bytes.extend_from_slice(&0_u32.to_le_bytes()); // biClrImportant
    bytes.extend_from_slice(&[0_u8; 120]);
    assert!(gdi::read(&bytes).is_err(), "overflowing strip top+height");
}
