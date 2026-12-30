//! Where a client of the accessibility bus is told that a thing of the page is, in the window that draws its
//! own line and panel: in the window, on the screen, and back in the page's viewport when it asks for a click.

use viewer_core::Command;
use viewer_host::Tab;

use super::{file_of, temporary, window_on};
use crate::access::extents;
use crate::app::App;

/// The window's extent and scale.
const WINDOW: (u32, u32, f32) = (800, 1000, 1.0);

/// A line's row above the page, in device pixels.
const ROW: u32 = 40;

/// A window over a page with one check box.
fn window(name: &str) -> App {
    let path = temporary(name);
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 900] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [100 600 140 640] /P 3 0 R \
         /AS /Off /AP << /N << /Yes 5 0 R /Off 5 0 R >> >> >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream",
    ]);
    std::fs::write(&path, bytes).expect("write the document");
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    given_its_area(&mut app);
    app
}

/// Tells the core the page's area, as every change of the line's row and of the panel does.
fn given_its_area(app: &mut App) {
    let (_, (width, height)) = app.viewport_in(WINDOW);
    app.dispatch(Command::Resize {
        width,
        height,
        scale: WINDOW.2,
    });
}

/// The check box's bounds as they are published, and as a client reads them in the window: AccessKit applies
/// the transform of the node and of each node above it.
fn told(app: &App) -> ([f64; 4], [f64; 4]) {
    let reading = app.reading(WINDOW);
    let update =
        reading.with_view(|view| viewer_accessibility::tree::build_noted(view, &reading.notes()));
    let (found, node) = update
        .nodes
        .iter()
        .find(|(_, node)| format!("{:?}", node.role()) == "CheckBox")
        .expect("the check box is published");
    let bounds = node.bounds().expect("it has a place");
    let own = [bounds.x0, bounds.y0, bounds.x1, bounds.y1];
    let mut placed = own;
    let mut id = *found;
    loop {
        let (_, node) = update
            .nodes
            .iter()
            .find(|(at, _)| *at == id)
            .expect("a node of the tree");
        if let Some(transform) = node.transform() {
            let [a, b, c, d, right, down] = transform.as_coeffs();
            assert_eq!([a, b, c, d], [1.0, 0.0, 0.0, 1.0], "it only moves");
            for (at, by) in placed.iter_mut().zip([right, down, right, down]) {
                *at += by;
            }
        }
        match update
            .nodes
            .iter()
            .find(|(_, node)| node.children().contains(&id))
        {
            Some((above, _)) => id = *above,
            None => return (own, placed),
        }
    }
}

/// The check box is where the page is drawn: the page's own place in its viewport, further by the corner the
/// frame is drawn from.
#[track_caller]
fn stands_at(app: &App, corner: (f64, f64)) {
    let (own, placed) = told(app);
    let expected = [
        own[0] + corner.0,
        own[1] + corner.1,
        own[2] + corner.0,
        own[3] + corner.1,
    ];
    assert_eq!(placed, expected, "in the window");
    // AT-SPI's screen coordinates are the contents' corner on the screen and the place in the window.
    let contents = extents((100, 50), (WINDOW.0, WINDOW.1));
    let on_the_screen = (
        f64::from(contents.0) + placed[0],
        f64::from(contents.1) + placed[1],
    );
    assert_eq!(
        on_the_screen,
        (100.0 + corner.0 + own[0], 50.0 + corner.1 + own[1]),
        "on the screen the corner is counted once"
    );
}

/// The line above the page and the panel beside it move what a client is told, each by its own size and both
/// together, and back when they go. Each change is a page to be said again.
#[test]
fn a_place_is_counted_from_the_windows_corner() {
    let mut app = window("places-told.pdf");
    let panel = {
        app.panel.show(Tab::Document);
        let wide = app.panel.inset(WINDOW.2);
        app.panel.toggle();
        assert_eq!(app.panel.inset(WINDOW.2), 0, "the panel is closed");
        f64::from(wide)
    };
    assert!(panel > 0.0);
    let row = f64::from(ROW);
    let mut before = app.to_be_spoken(WINDOW);
    assert!(before.is_some(), "a document is open");
    stands_at(&app, (0.0, 0.0));
    for (line, open, corner) in [
        (ROW, false, (0.0, row)),
        (ROW, true, (panel, row)),
        (0, true, (panel, 0.0)),
        (0, false, (0.0, 0.0)),
    ] {
        let _ = app.room.settle(line);
        if (app.panel.inset(WINDOW.2) > 0) != open {
            app.panel.toggle();
        }
        given_its_area(&mut app);
        stands_at(&app, corner);
        let now = app.to_be_spoken(WINDOW);
        assert_ne!(now, before, "the tree is published again");
        before = now;
    }
}

/// The corner alone is enough: a page that keeps its place in its viewport while the viewport moves in the
/// window is said again.
#[test]
fn a_page_whose_viewport_moved_is_said_again() {
    let mut app = window("places-moved.pdf");
    let before = app.to_be_spoken(WINDOW);
    assert_eq!(app.to_be_spoken(WINDOW), before, "nothing moved");
    let _ = app.room.settle(ROW);
    // A window taller by the row leaves the viewport and the page in it as they were.
    let taller = (WINDOW.0, WINDOW.1 + ROW, WINDOW.2);
    assert_eq!(app.viewport_in(taller).1, (WINDOW.0, WINDOW.1));
    assert_ne!(app.to_be_spoken(taller), before);
}

/// What a client asks for comes back in the viewport, where the page is asked: the published bounds stay the
/// viewport's, whatever stands above and beside the page.
#[test]
fn a_click_comes_back_to_the_pages_own_viewport() {
    let mut app = window("places-back.pdf");
    let _ = app.room.settle(ROW);
    app.panel.show(Tab::Document);
    given_its_area(&mut app);
    let ([left, top, right, bottom], _) = told(&app);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the bounds were `f32` before AccessKit widened them"
    )]
    let middle = (
        f64::midpoint(left, right) as f32,
        f64::midpoint(top, bottom) as f32,
    );
    // The box has two states and is off: the click that lands on it is what edits the document.
    assert!(!app.dirty);
    app.click_for_a_client(middle);
    assert!(app.dirty, "the click landed on the check box");
}
