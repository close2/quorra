//! A large `DCTDecode` frame the page's boundary shows a part of is decoded as that part: the whole
//! frame never reaches this process's heap (ISO 32000-2 §14.11.2.1, ADR 6941).
//!
//! `GHOSTSCRIPT-696257-0` draws one 11 342 × 9 938 photograph, clipped, with a `/Mask` stencil on
//! its grid, and its parent copied all 451 MB of the frame out of the worker's answer before the
//! window that replaced it was cut. The fixture is the same shape at a size a test affords: a
//! 4 608 × 4 096 frame, 75 497 472 bytes at four a pixel, past the 64 MiB a page's raster cache
//! keeps, placed at 1 024 points a side on a page whose crop box is 16 points square in its middle,
//! so every edge below is exact in `f32`.

#![allow(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "fixtures built by the test; one that does not build is a broken test"
)]

use std::io::Write as _;
use std::sync::Arc;
use std::time::Duration;

use crate::{counting_allocator, hostile_shapes};

use pdf_model::content::{FontCache, interpret_with_fonts};
use pdf_model::view::ViewState;
use pdf_render::{Command, DisplayList, ImageSource, Point};
use pdf_syntax::Document;

/// The frame's grid: a whole number of 8 × 8 blocks each way.
const WIDTH: usize = 4_608;
const HEIGHT: usize = 4_096;

/// The window the crop box `[512, 512]`–`[528, 528]` shows of an image on `[8, 1032]` square,
/// by §8.9.5.1's mapping of samples onto the unit square: across, `(512 − 8) ÷ 1024 = 0.4921875`
/// to `0.5078125` is columns 2 268 to 2 340; up, the same fractions are rows 2 016 to 2 080 counted
/// from the top. Two more samples a side (`image::visible`'s margin).
const LEFT: usize = 2_266;
const TOP: usize = 2_014;
const COLUMNS: usize = 76;
const ROWS: usize = 68;

/// Entropy-coded bits, written most significant first, with ISO/IEC 10918-1's zero byte after
/// every `0xFF` (B.1.1.5).
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    byte: u8,
    used: u8,
}

impl Bits {
    fn push(&mut self, value: u32, count: u8) {
        for at in (0..count).rev() {
            self.byte = (self.byte << 1) | u8::from((value >> at) & 1 == 1);
            self.used += 1;
            if self.used == 8 {
                self.out.push(self.byte);
                if self.byte == 0xFF {
                    self.out.push(0);
                }
                (self.byte, self.used) = (0, 0);
            }
        }
    }

    /// Pads the last byte with ones, as B.1.1.5 asks.
    fn finish(mut self) -> Vec<u8> {
        while self.used != 0 {
            self.push(1, 1);
        }
        self.out
    }
}

/// A baseline JPEG of three components on the fixture's grid whose blocks differ from their
/// neighbours across and down, so that a window cut a sample out of place does not compare equal.
///
/// Every component is sampled 1 × 1 and quantised by ones, and each block carries a DC coefficient
/// alone: `15 × [0, 1, 2, 3, 2, 1, 0]` cycled along the blocks in scan order, each component a
/// different phase. Consecutive values differ by 0 or ±15, which the DC table codes as category 0
/// (`00`) or category 4 (`01` and four bits); the AC table holds the end of block (`00`).
fn varied_jpeg() -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    out.extend_from_slice(&[1u8; 64]);
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 17, 0x08]);
    out.extend_from_slice(&(HEIGHT as u16).to_be_bytes());
    out.extend_from_slice(&(WIDTH as u16).to_be_bytes());
    out.push(3);
    for id in 1..=3u8 {
        out.extend_from_slice(&[id, 0x11, 0x00]);
    }
    for (class, values) in [(0x00u8, [0x00u8, 0x04]), (0x10, [0x00, 0x01])] {
        out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x15, class]);
        out.extend_from_slice(&[0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&values);
    }
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 12, 3]);
    for id in 1..=3u8 {
        out.extend_from_slice(&[id, 0x00]);
    }
    out.extend_from_slice(&[0x00, 0x3F, 0x00]);
    let level = |block: usize, component: usize| -> i32 {
        [0, 1, 2, 3, 2, 1, 0][(block + 2 * component) % 7] * 15
    };
    let mut bits = Bits::default();
    let mut predicted = [0i32; 3];
    for block in 0..(WIDTH / 8) * (HEIGHT / 8) {
        for (component, before) in predicted.iter_mut().enumerate() {
            let now = level(block, component);
            match now - *before {
                0 => bits.push(0b00, 2),
                15 => bits.push(0b01_1111, 6),
                _ => bits.push(0b01_0000, 6),
            }
            *before = now;
            bits.push(0b00, 2);
        }
    }
    out.extend_from_slice(&bits.finish());
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

/// A document drawing the frame on `[8, 1032]` square under a crop box 16 points square in its
/// middle, and on a second page under one of the same size elsewhere, with a `/Mask` stencil on the frame's grid where `stencil` asks for one.
fn page_of_a_photograph(stencil: bool) -> Document {
    let mut objects = vec![hostile_shapes::stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width {WIDTH} /Height {HEIGHT} /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 /Filter /DCTDecode{}",
            if stencil { " /Mask 2 0 R" } else { "" }
        ),
        &varied_jpeg(),
    )];
    // §8.9.6.3's stencil: rows alternate between two patterns of marks, so neither its rows nor its
    // columns are alike.
    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    for row in 0..HEIGHT {
        let byte = if row % 3 == 0 { 0xAA } else { 0x0F };
        packed
            .write_all(&vec![byte; WIDTH / 8])
            .expect("a vector takes every byte");
    }
    objects.push(hostile_shapes::stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width {WIDTH} /Height {HEIGHT} /ImageMask true \
             /BitsPerComponent 1 /Filter /FlateDecode"
        ),
        &packed.finish().expect("the encoder finishes"),
    ));
    objects.push(hostile_shapes::stream(
        "",
        b"q 1024 0 0 1024 8 8 cm /P Do Q",
    ));
    objects.push(
        b"<< /Type /Page /Parent 6 0 R /MediaBox [0 0 1100 1100] /CropBox [512 512 528 528] \
          /Resources << /XObject << /P 1 0 R >> >> /Contents 3 0 R >>"
            .to_vec(),
    );
    objects.push(b"<< /Type /Catalog /Pages 6 0 R >>".to_vec());
    objects.push(b"<< /Type /Pages /Kids [4 0 R 7 0 R] /Count 2 >>".to_vec());
    objects.push(
        b"<< /Type /Page /Parent 6 0 R /MediaBox [0 0 1100 1100] /CropBox [300 256 316 272] \
          /Resources << /XObject << /P 1 0 R >> >> /Contents 3 0 R >>"
            .to_vec(),
    );
    Document::open(hostile_shapes::file(&objects, 5, "")).expect("the fixture opens")
}

/// The page's first page's display list.
fn interpreted(document: &Document) -> pdf_model::Interpretation {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    pdf_model::interpret(document, &page)
}

/// The page's heap never holds the frame: the bound is half of it, which the window, the
/// codestream and the file fit in many times over. Copying the worker's answer whole before
/// cutting it, as before ADR 6941, holds 75 MB.
#[test]
fn a_frame_the_page_shows_a_part_of_never_reaches_the_heap_whole() {
    let frame = WIDTH * HEIGHT * 4;
    let document = page_of_a_photograph(false);
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(120), frame / 2).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    hostile_shapes::in_a_child(bounds, move || {
        let interpretation = interpreted(&document);
        assert!(
            interpretation.is_complete(),
            "{:?}",
            interpretation.unsupported
        );
        drop(interpretation);
    })
    .assert_within_bounds();
}

/// What the decode keeps is the window the crop box shows, sample for sample the same rows and
/// columns of the whole frame decoded and masked by its stencil, and it is placed where they lay.
#[test]
fn the_window_kept_is_the_whole_frames_window_where_it_lay() {
    let document = page_of_a_photograph(true);
    let interpretation = interpreted(&document);
    assert!(
        interpretation.is_complete(),
        "{:?}",
        interpretation.unsupported
    );
    let (kept, placed) = interpretation
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Image {
                image: ImageSource::Decoded(image),
                transform,
                ..
            } => Some((image.clone(), *transform)),
            _ => None,
        })
        .expect("the page draws its photograph");
    assert_eq!((kept.width as usize, kept.height as usize), (COLUMNS, ROWS));

    let object = document.get(pdf_syntax::ObjectId::new(1, 0));
    let stream = object.as_stream().expect("object 1 is the photograph");
    let parts = pdf_model::image::decode_parts(
        &document,
        stream,
        &pdf_syntax::Dictionary::new(),
        pdf_render::Color::BLACK,
        &pdf_model::colour::Conversion::device(),
        &mut pdf_model::image::MaskCache::default(),
    )
    .expect("the photograph decodes whole");
    let pdf_model::image::Picture::Complete(whole) = parts.picture else {
        panic!("a stencil on the image's grid is multiplied into its own raster");
    };
    assert_eq!(
        (whole.width as usize, whole.height as usize),
        (WIDTH, HEIGHT)
    );
    let row_bytes = WIDTH * 4;
    let expected: Vec<u8> = whole
        .data
        .chunks_exact(row_bytes)
        .skip(TOP)
        .take(ROWS)
        .flat_map(|row| &row[LEFT * 4..(LEFT + COLUMNS) * 4])
        .copied()
        .collect();
    assert!(
        *kept.data == expected,
        "the window's samples are not the whole frame's"
    );
    let distinct: std::collections::BTreeSet<&[u8]> = expected
        .as_chunks::<4>()
        .0
        .iter()
        .map(<[u8; 4]>::as_slice)
        .collect();
    assert!(distinct.len() > 4, "the fixture varies inside the window");

    // The window's corners under its placement are the corners of its samples in the whole:
    // column 2 266 of 4 608 is x = 8 + 1024 × 2266 ÷ 4608, and row 2 014 from the top is
    // y = 8 + 1024 × (1 − 2014 ÷ 4096), each less the crop box's corner at (512, 512), where the
    // page's list puts its origin.
    let near = |at: Point, x: f64, y: f64| {
        (f64::from(at.x) - x).abs() < 1e-2 && (f64::from(at.y) - y).abs() < 1e-2
    };
    let x = |column: usize| 8.0 + 1024.0 * column as f64 / WIDTH as f64 - 512.0;
    let y = |row: usize| 8.0 + 1024.0 * (1.0 - row as f64 / HEIGHT as f64) - 512.0;
    let corner = placed.apply(Point::new(0.0, 1.0));
    assert!(
        near(corner, x(LEFT), y(TOP)),
        "{corner:?} against ({}, {})",
        x(LEFT),
        y(TOP)
    );
    assert!(near(
        placed.apply(Point::new(1.0, 0.0)),
        x(LEFT + COLUMNS),
        y(TOP + ROWS)
    ));
}

/// The samples of the one picture page `index` draws, read through the document's `fonts`.
fn samples_of(document: &Document, index: usize, fonts: &FontCache) -> (Arc<Vec<u8>>, DisplayList) {
    let page = pdf_model::Pages::new(document)
        .get(index)
        .expect("the fixture has the page");
    let list = interpret_with_fonts(document, &page, &ViewState::of(document), fonts).display_list;
    let samples = list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Image {
                image: ImageSource::Decoded(image),
                ..
            } => Some(Arc::clone(&image.data)),
            _ => None,
        })
        .expect("the page draws its photograph");
    (samples, list)
}

/// A page read again while its list still draws the window is answered with that window, no frame
/// decoded; a page showing another part of the same photograph is answered with its own; and the
/// window goes when its last list does (ADR 10294).
#[test]
fn a_window_is_answered_while_a_list_draws_it_to_a_page_that_shows_the_same() {
    let document = page_of_a_photograph(false);
    let fonts = FontCache::new();
    let (shown, list) = samples_of(&document, 0, &fonts);
    let (again, second) = samples_of(&document, 0, &fonts);
    assert!(Arc::ptr_eq(&shown, &again), "the frame was decoded again");
    let (elsewhere, _) = samples_of(&document, 1, &fonts);
    assert_ne!(
        *shown, *elsewhere,
        "another part was answered with this one"
    );

    let held = Arc::downgrade(&shown);
    drop((shown, list, again, second));
    assert_eq!(held.strong_count(), 0, "the memo kept the window alive");
}
