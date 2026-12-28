//! A page with a slow JPEG 2000 picture shown coarse and then as it is, on the screen and nowhere else
//! (`doc/questions/A2842`, ADR 10665).
//!
//! The owner's four conditions are the expectations: the page that stands in the end is the page a
//! viewer without a first look shows; print keeps the whole decode; a quick picture is shown once; and
//! the change repaints nothing beside the picture. Everything else is what a page behind its read
//! already is (ADR 10181): moved over, zoomed, searched and left like any other.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: an explanatory panic is the intended failure"
)]
#![expect(
    clippy::manual_assert_eq,
    reason = "two display lists that differ would print every sample of their pictures"
)]

use pdf_model::progress::Parts;
use pdf_render::{Command as Mark, DisplayList, ImageSource, Raster, Rasterizer};
use render_cpu::CpuRasterizer;
use viewer_core::{
    Answer, Command, DocumentId, Event, PageTarget, Printing, Query, ReadOut, RenderRequest,
    Rendered, Sheet, Viewer, Zoom,
};

#[path = "../../../tools/conformance/test-support/levelled_pictures.rs"]
mod levelled_pictures;

use levelled_pictures::{
    COARSE_SIDE, GREY, RGB, SIDE, damaged_past_its_coarser_level, file, image, slow, stream,
};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// The window: a page a point to a pixel.
const WINDOW: (u32, u32) = (200, 200);

/// Two pages, each with a line of vector ink; page one also draws `picture` from (50, 50) to (150, 150).
fn two_pages(picture: Vec<u8>) -> Vec<u8> {
    let page = |contents: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {contents} 0 R \
             /Resources << /XObject << /Im 7 0 R >> >> >>"
        )
        .into_bytes()
    };
    file(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page(5),
        page(6),
        stream(
            "",
            b"1 0 0 rg 10 10 180 20 re f q 100 0 0 100 50 50 cm /Im Do Q",
        ),
        stream("", b"0 0 1 rg 10 10 180 20 re f"),
        picture,
    ])
}

/// The slow picture most of these tests draw.
fn slow_picture() -> Vec<u8> {
    image("/ColorSpace /DeviceRGB", &slow(RGB))
}

/// A window that reads beside the drawing, as [`viewer_host`]'s do.
struct Desk {
    viewer: Viewer,
    /// Every request there was, oldest first.
    asked: Vec<RenderRequest>,
    /// Every sentence said of a page.
    said: Vec<String>,
}

impl Desk {
    /// Opens `bytes`, taking first looks where `first_look` says so, and reads page one out.
    fn on(bytes: Vec<u8>, first_look: bool) -> Self {
        if let Err(error) = pdf_sandbox::Sandbox::shared().confinement() {
            panic!("the sandboxed image decoder is not available: {error}");
        }
        let mut viewer = Viewer::new(WINDOW.0, WINDOW.1, 1.0);
        viewer.takes_a_first_look(first_look);
        let mut desk = Self {
            viewer,
            asked: Vec::new(),
            said: Vec::new(),
        };
        desk.does(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
        desk
    }

    /// Carries `command` out with its read left to the host, and shows what is asked for.
    fn does(&mut self, command: Command) {
        let events: Vec<Event> = self.viewer.handle_unread(command).collect();
        self.take(events);
        self.asks();
    }

    /// Has the viewer ask for what is read, as a window does once a command or a read is taken in.
    fn asks(&mut self) {
        let events: Vec<Event> = self.viewer.ask_for_what_is_read().collect();
        self.take(events);
    }

    /// Says every frame asked for went up.
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::NeedsRender(request) => {
                    let token = request.token;
                    self.asked.push(request);
                    let answers: Vec<Event> = self
                        .viewer
                        .handle_unread(Command::RenderReady {
                            token,
                            rendered: Rendered::Presented,
                        })
                        .collect();
                    self.take(answers);
                }
                Event::Reported { notes, .. } => self.said.extend(notes),
                _ => {}
            }
        }
    }

    /// Hands out one read and takes it in; answers whether there was one.
    fn reads(&mut self) -> bool {
        let Some(read_out) = self.viewer.read_out(WINDOW, 1.0) else {
            return false;
        };
        self.lands(&read_out);
        true
    }

    /// Runs `read_out` to its end and takes it in.
    fn lands(&mut self, read_out: &ReadOut) {
        let read = read_out.read(&Parts::new());
        let events: Vec<Event> = self.viewer.anticipated(read, None).collect();
        self.take(events);
        self.asks();
    }

    /// The newest request.
    fn last(&self) -> &RenderRequest {
        self.asked.last().expect("a page was asked for")
    }

    /// The grid the newest request draws the picture from, and whether it says it is a first look.
    fn shows(&self) -> (Option<u32>, bool) {
        (picture_of(&self.last().list), self.last().first_look)
    }
}

/// The width of the grid `list` draws its picture from.
fn picture_of(list: &DisplayList) -> Option<u32> {
    list.commands().iter().find_map(|mark| match mark {
        Mark::Image {
            image: ImageSource::Decoded(image),
            ..
        } => Some(image.width),
        _ => None,
    })
}

/// The page a viewer that takes no first look shows.
fn page_itself(bytes: &[u8]) -> Desk {
    let mut desk = Desk::on(bytes.to_vec(), false);
    assert!(desk.reads(), "page one is read out");
    assert!(!desk.viewer.awaits_a_read());
    assert!(!desk.last().first_look);
    desk
}

/// `request`'s pixels.
fn pixels(request: &RenderRequest) -> Raster {
    CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the page is drawn")
}

/// Coarse, then the page itself: the same marks, the same picture bit for bit, as without a first look.
#[test]
fn a_slow_picture_stands_coarse_until_the_page_is_read() {
    let bytes = two_pages(slow_picture());
    let whole = page_itself(&bytes);
    assert_eq!(whole.shows(), (Some(SIDE), false));

    let mut desk = Desk::on(bytes, true);
    assert!(desk.reads());
    assert_eq!(desk.shows(), (Some(COARSE_SIDE), true));
    assert!(desk.viewer.shows_a_first_look() && desk.viewer.awaits_a_read());

    assert!(desk.reads(), "the page itself is read out next");
    assert_eq!(desk.shows(), (Some(SIDE), false));
    assert!(*desk.last().list == *whole.last().list);
    assert!(!desk.viewer.shows_a_first_look() && !desk.viewer.awaits_a_read());
    assert!(!desk.reads(), "and nothing after it");
    assert_eq!(desk.asked.len(), 2, "two pictures of the page, no more");
    assert_eq!(desk.said, whole.said);
}

/// The change on the screen is the picture's own area: every other pixel is the first look's.
#[test]
fn nothing_beside_the_picture_changes() {
    let mut desk = Desk::on(two_pages(slow_picture()), true);
    assert!(desk.reads() && desk.reads());
    let [coarse, whole] = &desk.asked[..] else {
        panic!("a first look and the page");
    };
    assert_eq!(coarse.target, whole.target);
    let (coarse, whole) = (pixels(coarse), pixels(whole));
    let width = usize::try_from(coarse.width).expect("a small page");
    let mut inside = 0_usize;
    for (at, (one, other)) in coarse
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(whole.data.as_chunks::<4>().0)
        .enumerate()
    {
        let (x, y) = (at % width, at / width);
        if one != other {
            assert!(
                (50..150).contains(&x) && (50..150).contains(&y),
                "({x}, {y})"
            );
            inside = inside.saturating_add(1);
        }
    }
    assert!(inside > 0, "the control: the two pictures differ");
}

/// Under a tenth of a second is not shown twice, and a host that does not ask is given no first look.
#[test]
fn a_quick_picture_and_a_host_that_does_not_ask_have_one_picture() {
    let quick = two_pages(image("/ColorSpace /DeviceRGB", RGB));
    let mut desk = Desk::on(quick, true);
    assert!(desk.reads());
    assert_eq!(desk.shows(), (Some(SIDE), false));
    assert!(!desk.reads());

    // And a read in place is of the page itself whatever the host said.
    let mut viewer = Viewer::new(WINDOW.0, WINDOW.1, 1.0);
    viewer.takes_a_first_look(true);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_pages(slow_picture()).into(),
            password: None,
            fragment: None,
        })
        .collect();
    let list = opened.iter().find_map(|event| match event {
        Event::NeedsRender(request) => Some(&request.list),
        _ => None,
    });
    assert_eq!(picture_of(list.expect("page one is asked for")), Some(SIDE));
}

/// A zoom while the page stands coarse scales what stands there and reads nothing in place, and the page
/// itself arrives at the new size.
#[test]
fn a_zoom_meanwhile_draws_what_stands_there_and_then_the_page() {
    let mut desk = Desk::on(two_pages(slow_picture()), true);
    assert!(desk.reads());
    let read_out = desk.viewer.read_out(WINDOW, 1.0).expect("the page itself");
    desk.does(Command::Zoom {
        zoom: Zoom::Scale(2.0),
        at: None,
    });
    assert_eq!(desk.shows(), (Some(COARSE_SIDE), true));
    assert_eq!(desk.last().target.width, 400);
    desk.lands(&read_out);
    assert_eq!(desk.shows(), (Some(SIDE), false));
    assert_eq!(desk.last().target.width, 400);
    assert!(!desk.viewer.awaits_a_read());
}

/// A page turned away from while it is read whole is found whole when the reader comes back, and one
/// left at its first look is never kept as the page.
#[test]
fn a_page_turned_away_from_is_never_kept_coarse() {
    let whole = page_itself(&two_pages(slow_picture()));
    for landed in [false, true] {
        let mut desk = Desk::on(two_pages(slow_picture()), true);
        assert!(desk.reads());
        let read_out = desk.viewer.read_out(WINDOW, 1.0).expect("the page itself");
        desk.does(Command::GoTo(PageTarget::Index(1)));
        if landed {
            desk.lands(&read_out);
        }
        while desk.reads() {}
        assert_eq!(desk.shows(), (None, false), "page two");
        desk.does(Command::GoTo(PageTarget::Index(0)));
        while desk.reads() {}
        assert_eq!(desk.shows(), (Some(SIDE), false), "landed: {landed}");
        assert!(*desk.last().list == *whole.last().list, "landed: {landed}");
    }
}

/// A print begun while the page stands coarse prints the page.
#[test]
fn a_print_meanwhile_is_of_the_page_itself() {
    let mut desk = Desk::on(two_pages(slow_picture()), true);
    assert!(desk.reads());
    assert_eq!(desk.shows(), (Some(COARSE_SIDE), true));
    desk.does(Command::Print(Printing::Start(Sheet {
        media: Some([0.0, 0.0, 200.0, 200.0]),
        scale: 1.0,
        page_scale: 1.0,
    })));
    let Answer::PrintPage(printed) = desk.viewer.query(Query::PrintPage(0)) else {
        panic!("a print operation is running");
    };
    assert_eq!(picture_of(&printed.list), Some(SIDE));
}

/// A damaged picture ends as it does without a first look, whether its coarser level decodes or not, and
/// what the page has to say is said once: of the page itself.
#[test]
fn a_damaged_picture_ends_as_it_does_without_a_first_look() {
    let past_the_coarser = slow(&damaged_past_its_coarser_level());
    let mut everywhere = slow(GREY);
    everywhere[0] = 0;
    for (picture, first, sentences) in [(past_the_coarser, true, 0), (everywhere, false, 1)] {
        let bytes = two_pages(image("/ColorSpace /DeviceGray", &picture));
        let whole = page_itself(&bytes);
        assert_eq!(whole.said.len(), sentences, "{:?}", whole.said);

        let mut desk = Desk::on(bytes, true);
        assert!(desk.reads());
        assert_eq!(desk.last().first_look, first);
        assert_eq!(desk.reads(), first);
        assert!(*desk.last().list == *whole.last().list);
        assert_eq!(desk.said, whole.said);
    }
}

/// What a page says of another mark waits for the page itself, and is said once.
#[test]
fn a_page_says_what_it_has_to_say_once() {
    let content = b"q 100 0 0 100 50 50 cm /Im Do Q q 20 0 0 20 0 0 cm /Broken Do Q";
    let bytes = file(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
          /Resources << /XObject << /Im 5 0 R /Broken 6 0 R >> >> >>"
            .to_vec(),
        stream("", content),
        slow_picture(),
        image("/ColorSpace /DeviceGray", b"no codestream"),
    ]);
    let whole = page_itself(&bytes);
    assert_eq!(whole.said.len(), 1, "{:?}", whole.said);
    let mut desk = Desk::on(bytes, true);
    assert!(desk.reads());
    assert!(desk.last().first_look);
    assert_eq!(desk.said, Vec::<String>::new());
    assert!(desk.reads());
    assert_eq!(desk.said, whole.said);
}

/// A picture a page turned to later draws as well is already decoded, and is shown once.
#[test]
fn a_picture_the_document_holds_is_not_made_coarse_again() {
    let page = |contents: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {contents} 0 R \
             /Resources << /XObject << /Im 6 0 R >> >> >>"
        )
        .into_bytes()
    };
    let bytes = file(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page(5),
        page(5),
        stream("", b"q 100 0 0 100 50 50 cm /Im Do Q"),
        image("/ColorSpace /DeviceGray", &slow(GREY)),
    ]);
    let mut desk = Desk::on(bytes, true);
    assert!(desk.reads() && desk.reads());
    desk.does(Command::GoTo(PageTarget::Index(1)));
    let before = desk.asked.len();
    while desk.reads() {}
    assert!(
        desk.asked[before..]
            .iter()
            .all(|request| !request.first_look)
    );
    assert_eq!(desk.shows(), (Some(SIDE), false));
}
