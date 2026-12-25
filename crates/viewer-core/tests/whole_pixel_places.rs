//! A page stands on a whole device pixel wherever it is scrolled, centred or arranged (ADR 10141).
//!
//! The standard says nothing about how a page meets a window's pixels. The expectation is the
//! project's choice and what it is for: a view scrolled to is the view it was scrolled from moved
//! by whole pixels, which it is only where every page of the two moved by the same whole number.

use std::fmt::Write as _;

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, DocumentId, Query, Viewer};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// How many pages it has.
const PAGES: usize = 6;

/// Six empty pages of 200 by 301 units.
fn pages() -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {PAGES} >>",
            (0..PAGES)
                .map(|page| format!("{} 0 R", page.saturating_add(3)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    for _ in 0..PAGES {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 301] >>".to_owned());
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The document in a window of `width` on a display of 1.1 device pixels to the unit, where the
/// gap between two pages is a fraction.
fn open(layout: PageLayout, width: u32) -> Viewer {
    let mut viewer = Viewer::new(width, 777, 1.1);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: pages().into(),
            password: None,
            fragment: None,
        },
        Command::Layout(layout),
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
}

/// Where each page on the screen stands, by its number.
fn places(viewer: &Viewer) -> Vec<(usize, (f32, f32))> {
    (0..PAGES)
        .filter_map(|page| match viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some((page, geometry.origin)),
            _ => None,
        })
        .collect()
}

/// Whether both numbers are whole.
fn whole(origin: (f32, f32)) -> bool {
    origin.0.fract() == 0.0 && origin.1.fract() == 0.0
}

/// Every page of a column stands on a whole pixel at every step of a scroll by fractions, and the
/// pages two steps share moved by one number between them.
#[test]
fn every_step_of_a_scroll_moves_every_page_by_the_same_whole_pixels() {
    for layout in [PageLayout::OneColumn, PageLayout::TwoColumnRight] {
        let mut viewer = open(layout, 601);
        let mut before = places(&viewer);
        let mut moves = 0_usize;
        for tick in 0..60_u8 {
            // Down for two thirds of the way and then back up, by a fraction each time.
            let dy = if tick < 40 { 13.3 } else { -17.7 };
            viewer
                .handle(Command::Scroll { dx: 0.0, dy })
                .for_each(drop);
            let after = places(&viewer);
            assert!(
                after.iter().all(|(_, origin)| whole(*origin)),
                "{layout:?}, step {tick}: {after:?}"
            );
            let shared: Vec<f32> = after
                .iter()
                .filter_map(|(page, at)| {
                    let (_, was) = before.iter().find(|(kept, _)| kept == page)?;
                    Some(at.1 - was.1)
                })
                .collect();
            assert!(
                shared.windows(2).all(|pair| pair
                    .first()
                    .zip(pair.get(1))
                    .is_none_or(|(a, b)| a.to_bits() == b.to_bits())),
                "{layout:?}, step {tick}: the pages moved apart, {shared:?}"
            );
            moves = moves.saturating_add(usize::from(shared.len() > 1));
            before = after;
        }
        assert!(moves > 20, "{layout:?}: steps with two pages on the screen");
    }
}

/// A scroll by quarters of a pixel moves the page by what the quarters come to: the snap is of
/// where the page is put and not of how far the person has scrolled.
#[test]
fn quarters_of_a_pixel_add_up() {
    let mut viewer = open(PageLayout::OneColumn, 601);
    viewer
        .handle(Command::Scroll { dx: 0.0, dy: 40.0 })
        .for_each(drop);
    let top = |viewer: &Viewer| places(viewer).first().expect("a page").1.1;
    let from = top(&viewer);
    for _ in 0..8 {
        viewer
            .handle(Command::Scroll { dx: 0.0, dy: 0.25 })
            .for_each(drop);
    }
    assert!((from - top(&viewer) - 2.0).abs() < f32::EPSILON);
}

/// A page narrower than the window is centred on the nearest whole pixel: in two windows a pixel
/// apart, one of which leaves an odd number of pixels beside it.
#[test]
fn a_centred_page_stands_on_a_whole_pixel() {
    for width in [600, 601] {
        let viewer = open(PageLayout::SinglePage, width);
        let places = places(&viewer);
        assert!(!places.is_empty(), "the page is on the screen");
        assert!(
            places.iter().all(|(_, origin)| whole(*origin)),
            "a window of {width}: {places:?}"
        );
    }
}
