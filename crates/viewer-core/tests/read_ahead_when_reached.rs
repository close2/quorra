//! A page read ahead is used when it is reached: the read is made for the size the page will be
//! drawn at then, whatever the size of the page in front (review 3367's C08 and C09,
//! `doc/questions/A2806`, ADRs 10404 and 10405).
//!
//! Every expectation is the owner's, that a page reached during or after its read ahead is not read
//! again; no clause decides any of them, because none changes a mark. Whether a command read a page
//! is taken off `pdf_model::progress::Progress`, which counts the operators of a page's own stream:
//! each page here states thousands, and `a_page_nobody_read_ahead_is_read_when_it_is_reached` is the
//! control in which something is counted.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::fmt::Write as _;

use pdf_model::progress::Progress;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{
    Command, DocumentId, Event, PageTarget, PresentationMode, Rendered, Viewer, Zoom,
};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// The window, in device pixels.
const WINDOW: (u32, u32) = (600, 800);

/// Fills on each page: far past the interpreter's publishing interval.
const FILLS: usize = 3_000;

/// What a page carries that decides whether its list depends on the size it is drawn at.
#[derive(Clone, Copy)]
enum Mark {
    /// Nothing that does.
    Plain,
    /// A `Text` annotation with Table 167's `NoZoom` and `NoRotate`, placed again without the page
    /// being read.
    KeepsItsSize,
    /// A fill with a pattern of Table 74's tiling type 1, whose spacing is adjusted to the device
    /// pixel while the page is read.
    Tiled,
}

/// One page: its width and height, its `/Rotate`, and what it carries.
#[derive(Clone, Copy)]
struct Sheet(u32, u32, u32, Mark);

/// A portrait page the window's size.
const PORTRAIT: Sheet = Sheet(600, 800, 0, Mark::Plain);

/// `sheets`, each with [`FILLS`] fills; the objects of page `n` are `4n + 5` to `4n + 8`. `layered`
/// states a layer Table 100's `/Zoom` shows from 0.9 up, and has the usage applied (§8.11.4.5).
fn document(sheets: &[Sheet], layered: bool) -> Vec<u8> {
    let layers = if layered {
        "/OCProperties << /OCGs [4 0 R] /D << /AS [<< /Event /View /Category [/Zoom] \
         /OCGs [4 0 R] >>] >> >>"
    } else {
        ""
    };
    let page_object = |page: usize| page.saturating_mul(4).saturating_add(5);
    let kids: Vec<String> = (0..sheets.len())
        .map(|page| format!("{} 0 R", page_object(page)))
        .collect();
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {layers} >>"),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            sheets.len()
        ),
        // Steps no size used here makes a whole number of device pixels.
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 7 7] /XStep 7.3 \
         /YStep 7.3 /Resources << >> /Length 14 >>\nstream\n0 0 3 3 re f  \nendstream"
            .to_owned(),
        "<< /Type /OCG /Name (Near) /Usage << /Zoom << /min 0.9 >> >> >>".to_owned(),
    ];
    for (page, Sheet(width, height, rotate, mark)) in sheets.iter().enumerate() {
        let first = page_object(page);
        let (contents, note) = (first.saturating_add(1), first.saturating_add(2));
        let mut content = format!("0.{} g", page % 10);
        for at in 0..FILLS {
            let _ = write!(content, " {} {} 2 2 re f", at % 590, at / 590);
        }
        if matches!(mark, Mark::Tiled) {
            content.push_str(" /Pattern cs /P scn 20 20 200 200 re f");
        }
        let annots = if matches!(mark, Mark::KeepsItsSize) {
            format!("/Annots [{note} 0 R]")
        } else {
            String::new()
        };
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Rotate {rotate} \
             /Contents {contents} 0 R /Resources << /Pattern << /P 3 0 R >> >> {annots} >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
        objects.push(
            "<< /Type /Annot /Subtype /Text /Rect [100 100 120 120] /F 28 /Name /Note \
             /Contents (note) >>"
                .to_owned(),
        );
        objects.push("null".to_owned());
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

/// `sheets` open in `layout` at `zoom`, its first pages presented.
fn showing(sheets: &[Sheet], layout: PageLayout, zoom: Zoom) -> Viewer {
    showing_the(document(sheets, false), layout, zoom)
}

/// The document of `bytes` open in `layout` at `zoom`, its first pages presented.
fn showing_the(bytes: Vec<u8>, layout: PageLayout, zoom: Zoom) -> Viewer {
    let mut viewer = Viewer::new(WINDOW.0, WINDOW.1, 1.0);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        },
        Command::Layout(layout),
        Command::Zoom { zoom, at: None },
    ] {
        does(&mut viewer, command);
    }
    viewer
}

/// Carries `command` out whole and presents what it asks for, and says how many operators of a
/// page's own stream it read.
fn does(viewer: &mut Viewer, command: Command) -> u64 {
    let progress = Progress::new();
    let events = progress.watch(|| viewer.handle(command).collect());
    present(viewer, events);
    progress.read().operators
}

/// Says every frame `events` asked for went up, and every frame those answers asked for.
fn present(viewer: &mut Viewer, events: Vec<Event>) {
    let mut owed = events;
    while let Some(event) = owed.pop() {
        if let Event::NeedsRender(request) = event {
            owed.extend(viewer.handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Presented,
            }));
        }
    }
}

/// Reads ahead until nothing is left to read, and answers the pages in order.
fn rest(viewer: &mut Viewer) -> Vec<usize> {
    let mut pages = Vec::new();
    while let Some(ahead) = viewer.read_ahead() {
        pages.push(ahead.page());
        assert!(
            pages.len() < 20,
            "read for nothing, again and again: {pages:?}"
        );
        viewer.read_ahead_done(ahead.read());
    }
    pages
}

/// The next page is read out, `command` comes to it before the read has ended, and the read is
/// taken over: nothing of the page is read a second time.
fn reached_during_its_read(viewer: &mut Viewer, command: Command, said: &str) {
    let ahead = viewer.read_ahead().expect("the next page");
    let turned: Vec<Event> = viewer.handle_unread(command).collect();
    let arrived = viewer.read_ahead_arrived(WINDOW, 1.0);
    assert!(!ahead.cancelled(), "{said}: the read was thrown away");
    let arrived = arrived.unwrap_or_else(|| panic!("{said}: the read was not taken over"));
    assert_eq!(arrived.page, ahead.page(), "{said}");
    present(viewer, turned);
    let read = ahead.read().arrived();
    let progress = Progress::new();
    let events = progress.watch(|| {
        let mut events: Vec<Event> = viewer.anticipated(read, Some(&arrived.parts)).collect();
        events.extend(viewer.read_the_rest());
        events
    });
    present(viewer, events);
    assert_eq!(progress.read().operators, 0, "{said}: read a second time");
    assert!(!viewer.awaits_a_read(), "{said}: waits for a second read");
}

/// The arrangements and sizes a turn changes the magnification in: what the window fits, the sheets,
/// the arrangement, and the page the turn is to.
fn turns_that_change_the_size(
    mark: Mark,
) -> [(&'static str, Zoom, [Sheet; 4], PageLayout, usize); 4] {
    let next = |width, height, rotate| Sheet(width, height, rotate, mark);
    let single = PageLayout::SinglePage;
    let landscape = next(800, 600, 0);
    [
        (
            "a landscape page after a portrait one",
            Zoom::FitPage,
            [PORTRAIT, landscape, PORTRAIT, PORTRAIT],
            single,
            1,
        ),
        (
            "a page turned by its /Rotate",
            Zoom::FitPage,
            [PORTRAIT, next(600, 800, 90), PORTRAIT, PORTRAIT],
            single,
            1,
        ),
        (
            "a wider page fitted to the width",
            Zoom::FitWidth,
            [PORTRAIT, next(1200, 800, 0), PORTRAIT, PORTRAIT],
            single,
            1,
        ),
        (
            "a spread of wider pages",
            Zoom::FitPage,
            [PORTRAIT, PORTRAIT, landscape, next(500, 600, 0)],
            PageLayout::TwoPageLeft,
            2,
        ),
    ]
}

/// The control: with nothing read ahead, a turn onto any of these pages reads it.
#[test]
fn a_page_nobody_read_ahead_is_read_when_it_is_reached() {
    for (said, zoom, sheets, layout, to) in turns_that_change_the_size(Mark::Plain) {
        let mut viewer = showing(&sheets, layout, zoom);
        let read = does(&mut viewer, Command::GoTo(PageTarget::Index(to)));
        assert!(read > 0, "{said}");
    }
}

/// A turn onto a page of another size, while that page is read ahead: the read goes on. With a
/// mark that depends on the size it was read for the size it now has, so it is not read again.
#[test]
fn a_page_of_another_size_reached_during_its_read_is_not_read_again() {
    for mark in [Mark::Plain, Mark::KeepsItsSize, Mark::Tiled] {
        for (said, zoom, sheets, layout, to) in turns_that_change_the_size(mark) {
            let mut viewer = showing(&sheets, layout, zoom);
            if layout == PageLayout::TwoPageLeft {
                // The spread's other page first, so that the read taken over is the last it needs.
                let first = viewer.read_ahead().expect("the next spread");
                assert!(viewer.read_ahead_done(first.read()), "{said}");
            }
            reached_during_its_read(&mut viewer, Command::GoTo(PageTarget::Index(to)), said);
        }
    }
}

/// The same turns once the read has ended: the page is kept, and is what is put up.
#[test]
fn a_page_of_another_size_reached_after_its_read_is_not_read_again() {
    for mark in [Mark::Plain, Mark::KeepsItsSize, Mark::Tiled] {
        for (said, zoom, sheets, layout, to) in turns_that_change_the_size(mark) {
            let mut viewer = showing(&sheets, layout, zoom);
            assert!(!rest(&mut viewer).is_empty(), "{said}");
            let read = does(&mut viewer, Command::GoTo(PageTarget::Index(to)));
            assert_eq!(read, 0, "{said}: read a second time");
        }
    }
}

/// The same in a presentation, which shows one page at a time.
#[test]
fn a_presented_page_of_another_size_is_not_read_again() {
    let sheets = [PORTRAIT, Sheet(800, 600, 0, Mark::Tiled), PORTRAIT];
    let mut viewer = showing(&sheets, PageLayout::SinglePage, Zoom::FitPage);
    does(&mut viewer, Command::Present(PresentationMode::On));
    let turn = Command::GoTo(PageTarget::Next);
    reached_during_its_read(&mut viewer, turn, "a presentation");
}

/// A scroll down a column crosses into a page of another size while the page after it is read: the
/// size every page is drawn at changes there, and the read goes on and is used.
#[test]
fn a_scroll_into_a_page_of_another_size_lets_the_read_run() {
    let sheets = [
        PORTRAIT,
        Sheet(1000, 900, 0, Mark::Plain),
        Sheet(700, 800, 0, Mark::Tiled),
        PORTRAIT,
    ];
    let mut viewer = showing(&sheets, PageLayout::OneColumn, Zoom::FitWidth);
    rest(&mut viewer);
    let tick = || Command::Scroll { dx: 0.0, dy: 20.0 };
    // Down until page three is the one to read, which is before page two is the current one.
    let ahead = (0..200)
        .find_map(|_| {
            does(&mut viewer, tick());
            viewer.read_ahead().filter(|ahead| ahead.page() == 2)
        })
        .expect("page three is read ahead");
    let mut crossed = false;
    let arrived = (0..200)
        .find_map(|_| {
            let events: Vec<Event> = viewer.handle_unread(tick()).collect();
            crossed |= events
                .iter()
                .any(|event| matches!(event, Event::PageChanged { index: 1, .. }));
            assert!(!ahead.cancelled(), "crossed: {crossed}");
            let arrived = viewer.read_ahead_arrived(WINDOW, 1.0);
            present(&mut viewer, events);
            if arrived.is_none() {
                let events = viewer.read_the_rest().collect();
                present(&mut viewer, events);
            }
            arrived
        })
        .expect("the scroll comes to page three");
    assert!(crossed, "page two became the current page during the read");
    let read = ahead.read().arrived();
    let progress = Progress::new();
    let events = progress.watch(|| {
        let mut events: Vec<Event> = viewer.anticipated(read, Some(&arrived.parts)).collect();
        events.extend(viewer.read_the_rest());
        events
    });
    present(&mut viewer, events);
    assert_eq!(progress.read().operators, 0, "read for another size");
}

/// Pages left, then another zoom, then back up. A page whose note keeps its size is placed again
/// from what was kept of it, so nothing is read; a tiled one is read ahead once more, and that read
/// is kept and put up (review 3367's C09).
#[test]
fn a_page_left_before_a_zoom_is_read_once_at_most_on_the_way_back() {
    for (mark, reads) in [(Mark::Plain, 0), (Mark::KeepsItsSize, 0), (Mark::Tiled, 1)] {
        let sheets = [
            PORTRAIT,
            Sheet(600, 800, 0, mark),
            PORTRAIT,
            PORTRAIT,
            PORTRAIT,
        ];
        let mut viewer = showing(&sheets, PageLayout::OneColumn, Zoom::Scale(1.0));
        let scroll = |dy| Command::Scroll { dx: 0.0, dy };
        for _ in 0..17 {
            does(&mut viewer, scroll(100.0));
        }
        let zoom = Zoom::Scale(1.25);
        does(&mut viewer, Command::Zoom { zoom, at: None });
        rest(&mut viewer);
        let mut ahead = 0;
        for _ in 0..12 {
            let in_place = does(&mut viewer, scroll(-100.0));
            assert_eq!(in_place, 0, "a page read ahead was read in place");
            let read = rest(&mut viewer);
            ahead += read.iter().filter(|&&page| page == 1).count();
        }
        assert_eq!(ahead, reads);
    }
}

/// The page left last of all, then a zoom, then a scroll back towards it: the tiled page is read ahead
/// for the new size, and that reading takes the place of the one kept from before (ADR 10405).
#[test]
fn a_page_just_left_and_read_ahead_for_another_size_is_kept() {
    let tiled = Sheet(600, 800, 0, Mark::Tiled);
    let sheets = [PORTRAIT, tiled, PORTRAIT, PORTRAIT];
    let mut viewer = showing(&sheets, PageLayout::OneColumn, Zoom::Scale(1.0));
    for page in [1, 2] {
        does(&mut viewer, Command::GoTo(PageTarget::Index(page)));
    }
    let zoom = Zoom::Scale(1.25);
    does(&mut viewer, Command::Zoom { zoom, at: None });
    // Down and most of the way back, so that the scroll goes up and page two is not there yet.
    for dy in [60.0, -50.0] {
        does(&mut viewer, Command::Scroll { dx: 0.0, dy });
    }
    assert_eq!(rest(&mut viewer), [1], "page two is read for the new size");
    let up = Command::Scroll {
        dx: 0.0,
        dy: -100.0,
    };
    assert_eq!(does(&mut viewer, up), 0, "read, and then thrown away");
}

/// A page the host says is not to be read ahead is not, whichever way it is come to; the other pages
/// are; and it is read when the person goes to it.
#[test]
fn a_page_left_out_is_read_only_when_it_is_gone_to() {
    let mut viewer = showing(&[PORTRAIT; 4], PageLayout::SinglePage, Zoom::FitPage);
    viewer.read_nothing_ahead_of(&[1]);
    assert_eq!(rest(&mut viewer), [0_usize; 0], "page two was read ahead");
    let read = does(&mut viewer, Command::GoTo(PageTarget::Next));
    assert!(read > 0, "page two is read when it is gone to");
    assert_eq!(rest(&mut viewer), [2]);

    let mut viewer = showing(&[PORTRAIT; 6], PageLayout::OneColumn, Zoom::FitPage);
    does(&mut viewer, Command::GoTo(PageTarget::Index(3)));
    viewer.read_nothing_ahead_of(&[2]);
    does(&mut viewer, Command::Scroll { dx: 0.0, dy: 60.0 });
    does(&mut viewer, Command::Scroll { dx: 0.0, dy: -50.0 });
    assert_eq!(rest(&mut viewer), [5], "the page below in its place");

    let mut viewer = showing(&[PORTRAIT; 4], PageLayout::TwoPageLeft, Zoom::FitPage);
    viewer.read_nothing_ahead_of(&[2]);
    assert_eq!(rest(&mut viewer), [3], "the spread's other page");
}

/// A page drawn at a size at which §8.11.4.5 switches a layer is not read ahead: the switch supersedes
/// what was read before it, so the read would be thrown away when the page is reached. One drawn at a
/// size that leaves the layer as it is is read ahead and used.
#[test]
fn a_page_whose_size_switches_a_layer_is_not_read_for_nothing() {
    let (single, fit) = (PageLayout::SinglePage, Zoom::FitPage);
    let switching = document(&[PORTRAIT, Sheet(800, 600, 0, Mark::Plain)], true);
    let mut viewer = showing_the(switching, single, fit);
    assert_eq!(
        rest(&mut viewer),
        [0_usize; 0],
        "read, and then thrown away"
    );
    assert!(does(&mut viewer, Command::GoTo(PageTarget::Next)) > 0);

    let leaving = document(&[PORTRAIT, Sheet(620, 820, 0, Mark::Plain)], true);
    let mut viewer = showing_the(leaving, single, fit);
    assert_eq!(rest(&mut viewer), [1]);
    assert_eq!(does(&mut viewer, Command::GoTo(PageTarget::Next)), 0);
}
