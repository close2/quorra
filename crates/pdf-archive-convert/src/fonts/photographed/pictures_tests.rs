//! The parts, the resolutions and the bounds of the pictures of [`super`].

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
};
use pdf_syntax::Document;

use super::*;

/// A page of `side` units covered in triangles of many colours, whose edges fall on no pixel.
fn busy(side: f32) -> DisplayList {
    let mut list = DisplayList::new(Size::new(side, side));
    let mut state = 7_u32;
    let mut next = move || {
        // A linear congruential step: every run draws the same page.
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f32::from(u16::try_from(state >> 16).expect("sixteen bits")) / 65_536.0
    };
    for _ in 0..600 {
        let (x, y) = (next() * side, next() * side);
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(x, y)));
        path.push(PathCommand::LineTo(Point::new(x + next() * 9.0, y)));
        path.push(PathCommand::LineTo(Point::new(x, y + next() * 9.0)));
        path.push(PathCommand::Close);
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            paint: Paint::Solid(Color::rgb(next(), next(), next())),
            fill_rule: FillRule::NonZero,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    list
}

/// The samples `picture` states for the whole page, its parts painted in their order over paper,
/// as section 8.9.5 places them where a sample is a pixel.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "indices into a picture of a few hundred pixels a side"
)]
fn painted(picture: &Picture) -> Vec<u8> {
    let reader = Document::open(
        b"%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n".to_vec(),
    )
    .expect("the reader of the samples opens");
    let at = |width: u32, x: usize, y: usize| (y * width as usize + x) * 3;
    let mut page = vec![u8::MAX; picture.width as usize * picture.height as usize * 3];
    for part in &picture.parts {
        let image = part.image(ObjectId::new(1, 0));
        let samples = reader
            .decoded_stream_data(image.as_stream().expect("an image is a stream"))
            .expect("the samples decode");
        let (width, height) = (part.size.0 as usize, part.size.1 as usize);
        assert_eq!(samples.len(), width * height * 3);
        for row in 0..height {
            let from = at(part.size.0, 0, row);
            let to = at(picture.width, part.at.0 as usize, part.at.1 as usize + row);
            page[to..to + width * 3].copy_from_slice(&samples[from..from + width * 3]);
        }
    }
    page
}

#[test]
fn the_parts_of_a_page_are_the_page() {
    // A part is the page moved by whole pixels, so the marks of two parts are the same marks on the
    // same grid and the parts together are the one picture, edges included. One level in 255 is what
    // the last bit of a coordinate held as an `f32` is worth once it is moved.
    let list = busy(100.0);
    for dots in [72.0, 100.0, 211.0] {
        let whole =
            drawn(&list, Resolution(dots), |grid| vec![((0, 0), grid)]).expect("the page is drawn");
        let divided = drawn(&list, Resolution(dots), |grid| parts(grid, 1, 37, 5))
            .expect("the parts are drawn");
        assert!(divided.parts.len() > 4, "{}", divided.parts.len());
        assert_eq!((whole.width, whole.height), (divided.width, divided.height));
        let (whole, divided) = (painted(&whole), painted(&divided));
        for (one, other) in whole.iter().zip(&divided) {
            assert!(one.abs_diff(*other) <= 1, "at {dots}: {one} and {other}");
        }
    }
}

#[test]
fn every_pixel_is_in_a_part_and_each_part_repeats_the_next() {
    let (width, height) = (9_000, 4_100);
    let divided = parts((width, height), 1, PART_SIDE, OVERLAP);
    let columns = [(0, 4_160), (4_096, 4_160), (8_192, 808)];
    let rows = [(0, 4_100), (4_096, 4)];
    let expected: Vec<_> = rows
        .iter()
        .flat_map(|&(y, high)| columns.iter().map(move |&(x, wide)| ((x, y), (wide, high))))
        .collect();
    assert_eq!(divided, expected);
    // A page one part holds is one part.
    assert_eq!(
        parts((8_192, 4_096), MOST_OF_A_PART, PART_SIDE, OVERLAP),
        [((0, 0), (8_192, 4_096))]
    );
    assert!(parts((8_193, 4_096), MOST_OF_A_PART, PART_SIDE, OVERLAP).len() > 1);
}

#[test]
fn a_part_of_paper_alone_is_left_out_and_a_page_of_paper_is_not() {
    let empty = DisplayList::new(Size::new(100.0, 100.0));
    let alone = drawn(&empty, Resolution(72.0), |grid| vec![((0, 0), grid)]).expect("drawn");
    assert_eq!(alone.parts.len(), 1);
    let divided = drawn(&empty, Resolution(72.0), |grid| parts(grid, 1, 50, 5)).expect("drawn");
    assert!(divided.parts.is_empty());
}

#[test]
fn the_largest_page_part_two_admits_is_drawn_at_full_resolution() {
    // ISO 19005-2 section 6.1.13: no side over 14 400 units.
    let page = Size::new(14_400.0, 14_400.0);
    assert_eq!(pixels_at(page, Resolution::full()), 60_000 * 60_000);
    assert_eq!(shares(&[page], MOST_OF_A_DOCUMENT), [Resolution::full()]);
}

#[test]
fn the_largest_pages_alone_are_drawn_at_less() {
    // Three pages of 300, 300 and 3 000 pixels a side in a million pixels: the small ones take
    // 90 000 each, and the large one the 820 000 left, which is 905 pixels a side.
    let (small, large) = (Size::new(72.0, 72.0), Size::new(720.0, 720.0));
    let given = shares(&[small, large, small], 1_000_000);
    assert_eq!(given[0], Resolution::full());
    assert_eq!(given[2], Resolution::full());
    assert_eq!(given[1].dots_per_inch(), 90);
    assert!(pixels_at(large, given[1]) <= 820_000);
}

#[test]
fn a_page_with_no_whole_dot_to_the_inch_has_a_resolution() {
    let page = Size::new(100_000_000.0, 100.0);
    let given = shares(&[page], MOST_OF_A_DOCUMENT);
    assert!(given[0].0 > 0.0);
    assert!(f64::from(page.width) * f64::from(given[0].scale()) <= LONGEST_SIDE);
}

#[test]
fn a_document_past_its_bytes_is_drawn_again_at_less() {
    let pages = || {
        [0_usize, 1].map(|page| Asked {
            key: (page, BTreeSet::new()),
            size: Size::new(100.0, 100.0),
            list: Box::new(|| busy(100.0)),
        })
    };
    let pixels = MOST_OF_A_DOCUMENT;
    let full = Pictures::default()
        .within(
            &pages(),
            Bounds {
                pixels,
                bytes: u64::MAX,
            },
        )
        .expect("nothing bounds it");
    let bytes: u64 = full.iter().map(|picture| picture.bytes).sum();
    let bounds = Bounds {
        pixels,
        bytes: bytes / 3,
    };
    let less = Pictures::default()
        .within(&pages(), bounds)
        .expect("it is drawn");
    assert_eq!(less.len(), 2);
    assert!(less.iter().map(|picture| picture.bytes).sum::<u64>() <= bounds.bytes);
    for (full, less) in full.iter().zip(&less) {
        assert_eq!(full.resolution, Resolution::full());
        assert!((20..300).contains(&less.resolution.dots_per_inch()));
    }
    // Bytes nothing fits in are said to be too few rather than asked for without end.
    assert!(
        Pictures::default()
            .within(&pages(), Bounds { pixels, bytes: 1 })
            .is_err()
    );
}

#[test]
fn a_page_drawn_once_is_not_drawn_again() {
    let held = Pictures::default();
    let key = (0, BTreeSet::new());
    let list = busy(50.0);
    let mut waiting = Waiting::default();
    assert!(!waiting.with(key.clone(), list));
    held.at_full(&mut waiting).expect("it is drawn");
    assert!(held.holds_at_full(&key));
    let again = held.one(&key, Resolution::full(), || panic!("it is held"));
    assert!(again.is_ok());
}
