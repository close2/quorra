//! A zoom of page one before it has been drawn: what the window shows of the page is where its
//! controls are. Built on a display, under `Xvfb` in the gates.

use std::fmt::Write as _;

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query, Zoom};

use super::Host;
use super::chrome_tests::a_window_on;
use super::print_losses_tests::written;

/// A page slow enough to draw that no frame of it is up when the window has taken it in.
fn a_heavy_page() -> Vec<u8> {
    let mut marks = String::new();
    for at in 0..400_000_u32 {
        let _ = write!(marks, "{} {} 90 90 re f ", at % 300, at % 311);
    }
    let contents = format!("<< /Length {} >>\nstream\n{marks}\nendstream", marks.len());
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R >>",
        &contents,
    ])
}

/// Every picture of page one that is up is at the page's place and of its size.
fn pictures_are_where_the_page_is(host: &mut Host) {
    let Answer::Geometry(page) = host.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is placed");
    };
    let shown = host.placements(0).placements;
    for picture in &shown {
        assert_eq!(picture.origin, page.origin);
        assert_eq!(picture.extent, (page.width, page.height));
    }
    let up = host.ui.pictures.iter().filter(|slot| slot.is_visible());
    assert_eq!(
        up.count(),
        shown.len(),
        "a picture of another size is still up"
    );
}

/// The look a window puts up while page one is read moves with the page, and with no picture of the
/// page at its new size none is left at the old one (ADR 10231).
#[gtk4::test]
fn a_zoom_before_the_first_frame_moves_what_is_shown_of_the_page() {
    let path =
        std::env::temp_dir().join(format!("quorra-gtk-early-zoom-{}.pdf", std::process::id()));
    std::fs::write(&path, a_heavy_page()).expect("the fixture is written");
    let host = a_window_on(&path);
    let mut host = host.borrow_mut();
    assert!(!host.state.presented, "the page is too light for this test");
    let Answer::Geometry(page) = host.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is placed");
    };
    let pixels = [page.width, page.height, 4]
        .into_iter()
        .filter_map(|side| usize::try_from(side).ok())
        .fold(1, usize::saturating_mul);
    let raster = pdf_render::Raster {
        width: page.width,
        height: page.height,
        format: pdf_render::RasterFormat::Rgba8,
        data: vec![255; pixels],
    };
    host.state.read_look = Some(viewer_host::loading::Look {
        serial: 1,
        raster: std::sync::Arc::new(viewer_core::PagePixels::new(raster)),
        target: pdf_render::TargetSpec {
            width: page.width,
            height: page.height,
            transform: pdf_render::Transform::IDENTITY,
        },
        commands: 1,
        page: 0,
        origin: page.origin,
        row: 0,
    });
    host.refresh();
    assert_eq!(host.placements(0).placements.len(), 1, "the look is up");
    pictures_are_where_the_page_is(&mut host);
    host.dispatch(Command::Zoom {
        zoom: Zoom::In,
        at: None,
    });
    host.refresh();
    assert_eq!(
        host.placements(0).placements.len(),
        1,
        "the look is still up"
    );
    pictures_are_where_the_page_is(&mut host);
    host.state.read_look = None;
    host.dispatch(Command::Zoom {
        zoom: Zoom::In,
        at: None,
    });
    host.refresh();
    assert!(!host.state.presented, "no frame has been up");
    pictures_are_where_the_page_is(&mut host);
    let _ = std::fs::remove_file(&path);
}
