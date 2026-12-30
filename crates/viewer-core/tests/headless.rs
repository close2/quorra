//! A viewer with no display: commands in, events out, pixels through a worker.
//!
//! This is consumer #2 of `viewer-core`, and it exists to prove the thing the crate's first
//! sentence claims — that the application logic runs without a windowing toolkit. `viewer-ui`
//! is consumer #1 and cannot prove it: a state machine that only ever runs inside a winit
//! event loop is toolkit-free by assertion.
//!
//! The worker here is `render-cpu`, called synchronously. That is the whole of what a host
//! owes: take a [`RenderRequest`], produce pixels, hand them back with the token. A real host
//! does it on another thread, which changes nothing in the protocol — which is the point.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_model::form::Control;
use pdf_model::view::WidgetAppearances;
use pdf_render::Rasterizer;
use render_cpu::CpuRasterizer;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Entered, Event, FocusMove, PageTarget, PointerAction, Query,
    Rendered, RestrictionLevel, Selection, Viewer, Zoom,
};

/// A document committed in `doc/`, which every checkout has.
///
/// Not a corpus file: the corpus is an optional submodule, and a test that skipped itself
/// silently would be worse than no test. The PDF Association's note on black point compensation
/// is five pages of A4 and draws text on every one of them.
fn specification_bytes() -> Vec<u8> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{} is committed: {error}", path.display()))
}

/// A corpus document's bytes, or `None` when the submodule is not checked out.
///
/// A file missing from a corpus that is checked out panics rather than skipping: a test that
/// names a file the corpus does not hold would otherwise pass without asserting anything.
fn corpus_bytes(name: &str) -> Option<Vec<u8>> {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !root.is_dir() {
        return None;
    }
    let path = root.join(name);
    Some(std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "the corpus is present but {} is missing: {error}",
            path.display()
        )
    }))
}

/// A one-page PDF with exact offsets whose page draws `content`.
fn page_with_content(content: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        write!(pdf, "{number} 0 obj\n{object}\nendobj\n").expect("String write");
    }
    let xref = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("String write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("String write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    )
    .expect("String write");
    pdf.into_bytes()
}

/// The document every test here opens, unless it says otherwise.
const DOCUMENT: DocumentId = DocumentId(1);

/// How many pages that document has.
const PAGES: usize = 5;

/// `basicapi.pdf`'s second first-page link, `[60.62, 697.08, 141.95, 709.88]` in user space.
///
/// Written as the document states it rather than as a device point, so that
/// [`device_point`] has to do the mapping and the test cannot be satisfied by a mirror of it.
const LINK_RECT: [f32; 4] = [60.62, 697.08, 141.95, 709.88];

/// The centre of a user-space rectangle, in device pixels, from the geometry the viewer reports.
///
/// This is the arithmetic a host does to draw anything over a page, so a test that does it
/// independently is a test of the whole mapping: the magnification, the centring, and the y axis
/// PDF measures up and a raster measures down.
fn device_point(viewer: &Viewer, rect: [f32; 4], page_height: f32) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let (x, y) = (
        f32::midpoint(rect[0], rect[2]),
        f32::midpoint(rect[1], rect[3]),
    );
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (page_height - y) * geometry.scale,
    )
}

/// `basicapi.pdf`'s page height, which the y flip is measured about.
const PAGE_HEIGHT: f32 = 841.89;

/// Opens the specification note into a viewport of the given size, draining the events.
fn opened(width: u32, height: u32) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(width, height, 1.0);
    let events = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: specification_bytes().into(),
            password: None,
            fragment: None,
        })
        .collect();
    (viewer, events)
}

/// The one page's structure a test about a `SinglePage` window is asking for.
///
/// `Query::AccessibilityTree` answers with one entry per page Table 29's arrangement is showing,
/// and every test below opens into the default arrangement — where "the page being shown" and
/// "the pages on the screen" are the same one page. Flattened rather than indexed at zero so that
/// a test which does put a column on the screen fails on what it asserts rather than on a panic
/// about an entry that is there.
fn on_one_page(pages: Vec<viewer_core::PageStructure>) -> Vec<viewer_core::AccessibilityNode> {
    pages.into_iter().flat_map(|page| page.nodes).collect()
}

/// The render request in these events, where there is exactly one.
fn request(events: &[Event]) -> &viewer_core::RenderRequest {
    let mut found = events.iter().filter_map(|event| match event {
        Event::NeedsRender(request) => Some(request),
        _ => None,
    });
    let request = found.next().expect("a render was asked for");
    assert!(found.next().is_none(), "one render per settled state");
    request
}

/// Plays a host: rasterises the request on the CPU and hands the pixels back.
fn serve(viewer: &mut Viewer, request: &viewer_core::RenderRequest) -> Vec<Event> {
    let raster = CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU backend draws this page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .collect()
}

#[test]
fn opening_a_document_names_its_pages_and_asks_for_the_first() {
    let (_viewer, events) = opened(800, 1000);
    let opened = events.iter().find_map(|event| match event {
        Event::Opened { document, pages } => Some((*document, *pages)),
        _ => None,
    });
    assert_eq!(opened, Some((DOCUMENT, PAGES)));

    let changed = events.iter().find_map(|event| match event {
        Event::PageChanged { index, of, .. } => Some((*index, *of)),
        _ => None,
    });
    assert_eq!(
        changed,
        Some((0, PAGES)),
        "the first page, and how many there are"
    );
    assert_eq!(request(&events).page, 0);
}

#[test]
fn a_viewport_with_no_extent_renders_nothing_until_it_has_one() {
    // A window before its first layout. Interpreting a page for a zero-pixel raster would be
    // work thrown away, and asking a host to draw into one is a request it cannot satisfy.
    let (mut viewer, events) = opened(0, 0);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "nothing to draw into"
    );

    let events: Vec<_> = viewer
        .handle(Command::Resize {
            width: 640,
            height: 480,
            scale: 1.0,
        })
        .collect();
    assert_eq!(
        request(&events).page,
        0,
        "the first layout asks for page one"
    );
}

#[test]
fn a_frame_comes_back_and_the_viewer_hands_it_out_again() {
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    let (width, height) = (request.target.width, request.target.height);
    let events = serve(&mut viewer, &request);
    assert!(
        events.iter().any(|event| matches!(event, Event::Damage(_))),
        "a frame that arrived is a viewport that changed"
    );

    let Answer::Frame(frames) = viewer.query(Query::Frame) else {
        panic!("the viewer is holding the pixels it was handed");
    };
    // One entry, because Table 29's default is `SinglePage` and this document states nothing.
    let [frame] = frames.as_slice() else {
        panic!(
            "a single-page arrangement holds one frame: {} held",
            frames.len()
        );
    };
    assert_eq!(frame.page, 0);
    assert_eq!((frame.raster.width, frame.raster.height), (width, height));
    // Centred horizontally, flush against the top: this page is taller than it is wide, so
    // fitting it leaves slack on one axis only.
    assert!(
        frame.origin.0 > 0.0 && frame.origin.1 == 0.0,
        "{:?}",
        frame.origin
    );

    // And nothing more is asked for, because what is on the screen is what should be.
    let quiet: Vec<_> = viewer
        .handle(Command::Scroll { dx: 0.0, dy: 0.0 })
        .collect();
    assert!(
        !quiet
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "a settled viewer asks for nothing"
    );
}

#[test]
fn a_tier_two_host_is_not_asked_to_draw_the_same_frame_twice() {
    // A host that draws onto its own surface hands back no pixels, so the viewer holds nothing
    // — and if that were also taken to mean "nothing is on the screen", the scheduler would ask
    // for the same frame again the moment it was told the last one was drawn, for ever. What
    // `Rendered::Presented` says is *what is on the screen*, which is a different fact from
    // *what the viewer is holding*.
    let (mut viewer, events) = opened(800, 1000);
    let token = request(&events).token;
    let after: Vec<_> = viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Presented,
        })
        .collect();
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "the page that was just drawn is the page that should be drawn: {after:?}"
    );
    assert!(
        matches!(viewer.query(Query::Frame), Answer::None),
        "and the viewer holds no pixels of its own"
    );

    // It is asked again as soon as what should be on the screen changes.
    let turned: Vec<_> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    assert_eq!(request(&turned).page, 1);
}

#[test]
fn a_render_answered_after_the_page_turned_is_dropped() {
    // The reason `RenderToken` exists. A page turned while a render was in flight must not be
    // overwritten by the frame the previous page produced.
    let (mut viewer, events) = opened(800, 1000);
    let stale = request(&events).clone();

    let turned: Vec<_> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    let fresh = request(&turned).clone();
    assert_eq!(fresh.page, 1);
    assert_ne!(fresh.token, stale.token);

    let late = serve(&mut viewer, &stale);
    assert!(
        late.is_empty(),
        "an answer about page one is not news: {late:?}"
    );
    assert!(
        matches!(viewer.query(Query::Frame), Answer::Frame(ref frames) if frames.is_empty()),
        "and it is not held either — an empty list rather than no answer, because a tier-1 host \
         waiting for its first frame is not a tier-2 host that hands none back"
    );

    serve(&mut viewer, &fresh);
    let Answer::Frame(frames) = viewer.query(Query::Frame) else {
        panic!("the answer to the outstanding request is kept");
    };
    assert_eq!(frames.first().map(|frame| frame.page), Some(1));
}

#[test]
fn zooming_rasterises_again_without_interpreting_again() {
    // The reason the protocol carries a display list and a target separately rather than a
    // finished page: `TargetSpec`'s own documentation calls this the zoom and pan case, and
    // pointer equality of the shared list is what proves the content stream was read once.
    let (mut viewer, events) = opened(800, 1000);
    let first = request(&events).clone();
    serve(&mut viewer, &first);

    let zoomed: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::In,
            at: None,
        })
        .collect();
    let second = request(&zoomed).clone();
    assert!(
        std::sync::Arc::ptr_eq(&first.list, &second.list),
        "the same display list, at a new resolution"
    );
    assert!(
        second.target.width > first.target.width,
        "{} > {}",
        second.target.width,
        first.target.width
    );

    // A page turn, on the other hand, has to read a different content stream.
    let turned: Vec<_> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    assert!(!std::sync::Arc::ptr_eq(&first.list, &request(&turned).list));
}

/// Where the reader is looking, as this crate answers it.
/// The host's word that the save among `events` is on disk.
fn written(events: &[Event]) -> Command {
    Command::Written {
        document: DOCUMENT,
        save: events
            .iter()
            .find_map(Event::save)
            .expect("a save is numbered"),
    }
}

fn viewing(viewer: &Viewer) -> viewer_core::Viewing {
    match viewer.query(Query::View) {
        Answer::View(view) => view,
        other => panic!("a focused document has a view, was {other:?}"),
    }
}

#[test]
fn a_view_answered_is_the_view_restored_exactly() {
    // The whole of ADR 0737: a host holds one of these per frame and hands it back after a
    // confined worker has died, and what it gets is the reader's own page, magnification and
    // offset rather than a document's opening view. Exact `f32` equality is the assertion on
    // purpose — the value crossed out and came back with no arithmetic done to it, which is what
    // replaying `GoTo`, `Zoom` and a `Scroll` of the difference could not have promised.
    let (mut viewer, _) = opened(800, 1000);
    viewer
        .handle(Command::GoTo(PageTarget::Index(2)))
        .for_each(drop);
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(3.5),
            at: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Scroll {
            dx: 37.0,
            dy: 411.0,
        })
        .for_each(drop);

    let was = viewing(&viewer);
    assert_eq!(was.page, 2, "the page the reader is on");
    assert_eq!(was.zoom, Zoom::Scale(3.5), "the magnification they chose");
    assert!(
        was.scroll.1 > 0.0,
        "and a page larger than the window is scrolled, was {:?}",
        was.scroll
    );

    // Everything about the view moved, in all three of the ways a host can move it.
    viewer
        .handle(Command::GoTo(PageTarget::First))
        .for_each(drop);
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::FitPage,
            at: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Scroll { dx: 9.0, dy: 13.0 })
        .for_each(drop);
    assert_ne!(viewing(&viewer), was, "the reader is somewhere else now");

    viewer.handle(Command::View(was)).for_each(drop);
    assert_eq!(viewing(&viewer), was, "and back, to the bit");
}

/// 3174-H25: a scroll that is no number places no page, and kept it would answer every later
/// question about where one is. The viewer keeps the scroll it has.
#[test]
fn a_view_whose_scroll_is_no_number_leaves_the_scroll_as_it_is() {
    let (mut viewer, _) = opened(800, 1000);
    let was = viewing(&viewer);
    for scroll in [(f32::NAN, 0.0), (0.0, f32::INFINITY)] {
        viewer
            .handle(Command::View(viewer_core::Viewing { scroll, ..was }))
            .for_each(drop);
        assert_eq!(viewing(&viewer), was);
    }
}

#[test]
fn a_restored_view_announces_the_page_it_moved_to() {
    // §12.6.3's notification does not care which command moved the reader, so a restore that
    // changes the page raises it exactly as a page turn does — and one that does not, does not.
    let (mut viewer, _) = opened(800, 1000);
    let here = viewing(&viewer);
    viewer
        .handle(Command::GoTo(PageTarget::Index(3)))
        .for_each(drop);

    let back: Vec<Event> = viewer.handle(Command::View(here)).collect();
    assert!(
        back.iter()
            .any(|event| matches!(event, Event::PageChanged { index: 0, .. })),
        "the page moved and the host is told which page it is now on: {back:?}"
    );
    let again: Vec<Event> = viewer.handle(Command::View(here)).collect();
    assert!(
        !again
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "and a restore that moves nothing announces nothing: {again:?}"
    );
}

#[test]
fn a_view_is_not_what_a_host_asked_for_and_that_is_why_it_is_a_question() {
    // ADR 0734's stated reason for the limit this question lifts: the commands that make a view
    // are relative and the viewer clamps them, so `In In In Out` and a net two steps in land in
    // different places. A host that had watched every message it sent would believe the second.
    let (mut viewer, _) = opened(800, 1000);
    let ladder = |viewer: &mut Viewer, steps: &[Zoom]| {
        for step in steps {
            viewer
                .handle(Command::Zoom {
                    zoom: *step,
                    at: None,
                })
                .for_each(drop);
        }
    };
    ladder(
        &mut viewer,
        &[Zoom::Scale(50.0), Zoom::In, Zoom::In, Zoom::In, Zoom::Out],
    );
    let clamped = viewing(&viewer).zoom;

    let (mut counted, _) = opened(800, 1000);
    ladder(&mut counted, &[Zoom::Scale(50.0), Zoom::In, Zoom::In]);
    assert_ne!(
        clamped,
        viewing(&counted).zoom,
        "a ladder that clamps is not an arithmetic on the steps a host sent"
    );

    // The same fact about the other axis, and the sharper one: a scroll is answered with where
    // the reader ended up rather than with what was asked for.
    let (mut scrolled, _) = opened(800, 1000);
    scrolled
        .handle(Command::Scroll { dx: 0.0, dy: 1.0e9 })
        .for_each(drop);
    let landed = viewing(&scrolled).scroll.1;
    assert!(
        (landed - 1.0e9).abs() > 1.0,
        "the delta was clamped to the page, was {landed}"
    );
}

#[test]
fn a_page_target_is_clamped_to_the_document() {
    let (mut viewer, _) = opened(800, 1000);
    for (target, expected) in [
        (PageTarget::Last, PAGES - 1),
        (PageTarget::Next, PAGES - 1),
        (PageTarget::Index(9999), PAGES - 1),
        (PageTarget::First, 0),
        (PageTarget::Previous, 0),
        (PageTarget::Relative(-100), 0),
        (PageTarget::Relative(3), 3),
    ] {
        viewer.handle(Command::GoTo(target)).for_each(drop);
        let Answer::Page { index, of, .. } = viewer.query(Query::CurrentPage) else {
            panic!("a document is open");
        };
        assert_eq!((index, of), (expected, PAGES), "{target:?}");
    }
}

#[test]
fn a_document_that_is_not_a_pdf_is_refused_by_name() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: b"this is not a PDF".to_vec().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::OpenFailed { .. })),
        "{events:?}"
    );
    assert!(matches!(viewer.query(Query::PageCount), Answer::None));
}

#[test]
fn an_encrypted_document_asks_for_a_password_and_opens_with_it() {
    // ISO 32000-2 §7.6.4.1: a processor tries the empty user password and then prompts. The
    // prompt is an event rather than a failure — a document that wants a password is not one we
    // cannot read.
    let Some(bytes) = corpus_bytes("issue6010_1.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PasswordRequired { .. })),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::OpenFailed { .. })),
        "a locked document is not a broken one: {events:?}"
    );

    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: Some("abc".to_owned().into()),
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "{events:?}"
    );
    let request = request(&events).clone();
    serve(&mut viewer, &request);
    assert!(matches!(viewer.query(Query::Frame), Answer::Frame(ref frames) if !frames.is_empty()));
}

#[test]
fn the_page_geometry_maps_the_page_onto_the_screen() {
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    // A4 at 72 dpi. The scale is what fits it into the viewport's height, and the raster is the
    // page's own extent at that scale.
    assert!(
        (geometry.page.width - 595.0).abs() < 1.0,
        "{:?}",
        geometry.page
    );
    assert!((geometry.scale - 1000.0 / geometry.page.height).abs() < 0.001);
    assert_eq!(geometry.height, 1000);
    assert!(geometry.origin.0 > 0.0, "centred: {:?}", geometry.origin);

    assert!(
        matches!(viewer.query(Query::PageGeometry(1)), Answer::None),
        "a page that is not on the screen has no place on it"
    );
}

/// ISO 32000-2 §7.5.7's objects, when the stream storing them decodes only in part.
///
/// The other half of ADR 0366: `pdf_syntax` refuses an object whose bytes a damaged prefix does not
/// wholly carry — a truncated token still parses, so reading one would put a value the producer
/// never wrote under a number the producer did — and a person is owed the sentence saying so.
///
/// **The file is built rather than found**, which is trap 8's case and is measured rather than
/// assumed: the two corpus documents whose object stream decodes only in part
/// (`issue19484_1.pdf`, `issue19484_2.pdf`) lose the *header* of theirs, so no object number
/// survives to be asked for and nothing on page one reaches into either. The one below puts the
/// page dictionary itself inside the stream, ahead of the object the damage takes.
///
/// **What it pins as much as the sentence is *when* it is said, and the answer is "once, in
/// whichever channel first reaches the stream".** Nothing expands an object stream until an object
/// inside it is wanted, which is `CLAUDE.md`'s startup rule; *which* moment that is depends on
/// where the file put the lost object. `viewer_core::notes::losses` says the sentence when the
/// count grows and then never again, so a test that reads one channel and discards the other is
/// asserting about the file's layout rather than about the program.
///
/// **Reading one channel would miss the moment moving** (ADR 0782). `Pages::new` asks whether the
/// page tree reaches a page at all
/// before believing Table 30's `/Count`, and this fixture's page dictionary *is* the object inside
/// the damaged stream — so the loss becomes known while the document is opening, the `Open`
/// event carries the sentence, and the page that is interpreted a moment later carries nothing,
/// because it has already been said. Nothing was made eager: the object the probe wants is page
/// one's own, which `get(0)` was about to want anyway. So the assertion is over both channels'
/// union, and the second half of it — said **exactly once** — is what `losses_said` exists for and
/// what no single-channel reading could check.
#[test]
fn objects_lost_inside_a_damaged_object_stream_are_said_out_loud() {
    let bytes = a_page_stored_beside_an_object_the_damage_takes();
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let mut said: Vec<String> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    if let Answer::Reports(all) = viewer.query(Query::Reports) {
        // One entry per page on the screen, and this document has one page — so the flattening
        // is the identity here and would name the page it came from if it were not.
        said.extend(all.iter().flat_map(|page| page.notes.iter().cloned()));
    }
    let times = said
        .iter()
        .filter(|note| note.contains("§7.5.7: the object stream decoded only as far as its damage"))
        .count();
    assert_eq!(
        times, 1,
        "the objects the prefix does not carry are named once, rather than silently missing or \
         repeated at every page that reaches the stream: {said:?}"
    );
}

/// A repair the reader made drawing the page is said, by its class's sentence, once for the
/// document (ADR 3541): ISO 32000-2 §8.4.2 makes `q` and `Q` "balanced within a given content
/// stream", and a `Q` with nothing saved is ignored where it is met — which a person looking at
/// the page is told rather than left to assume the page is as its producer wrote it.
#[test]
fn a_repair_the_reader_made_is_said_once() {
    let bytes = page_with_content("Q 0 0 m 10 10 l S Q");
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let said: Vec<String> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    let restore = |note: &String| {
        note.contains("model/restore-with-nothing-saved") && note.contains("§8.4.2")
    };
    assert_eq!(
        said.iter().filter(|note| restore(note)).count(),
        1,
        "two unmatched Qs are one class, said once: {said:?}"
    );
    // And kept with the page's notes, so a host asking again is told again.
    let Answer::Reports(all) = viewer.query(Query::Reports) else {
        panic!("the reports are answered");
    };
    assert!(all.iter().any(|page| page.notes.iter().any(restore)));
}

/// What a window counts as missing from the picture is what was left out of it (ADR 11118): the
/// clause's unmatched `Q` (§8.4.2) and a page tree stating no `/Resources` (§7.7.3.4) are both
/// said, and every mark of both pages is drawn; an operator nothing implements is counted.
#[test]
fn a_repair_is_said_and_is_not_counted_as_undrawn() {
    let undrawn = |content: &str| {
        let mut viewer = Viewer::new(800, 1000, 1.0);
        let _ = viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: page_with_content(content).into(),
                password: None,
                fragment: None,
            })
            .count();
        let Answer::Reports(all) = viewer.query(Query::Reports) else {
            panic!("the reports are answered");
        };
        let said: usize = all.iter().map(|page| page.notes.len()).sum();
        (said, viewer.undrawn())
    };
    let (said, missing) = undrawn("Q 0 0 m 10 10 l S");
    assert!(said > 0, "control: the repair is said");
    assert_eq!(missing, (0, 0), "and nothing is missing for it");
    let (said, missing) = undrawn("Q 0 0 m 10 10 l S /Nothing sh");
    assert!(said > 1, "control: the repair and the shading are said");
    assert_eq!(missing, (1, 1), "the shading alone is not on the page");
}

/// A page whose codes ISO 32000-2 §9.10.2 cannot name says how many, without reporting one.
///
/// **The counterpart of the test above, and the distinction between them is the whole decision.**
/// That one is a *refusal* — something this program could not do — and it goes into
/// `Query::Reports` where a host puts it in a status bar. This one is the clause's own answer:
/// "there is no way to determine what the character code represents", said of a page that
/// interprets whole. It may not become a report, because a page that reports leaves the oracle's
/// judged set (ADR 0152) and the font drew what it could — so it crosses as a count instead,
/// which is what `Query::Readback` is. ADR 0422.
///
/// The fixture is `french_diacritics.pdf` reduced to two codes: a `/Differences` naming `/a192`
/// and `/a224`, pdfTeX's private labels for `À` and `à`, which neither list the clause names
/// holds. `A` and `a` beside them are the control — a page where *nothing* could be named would
/// pass with a viewer that counted every code, and they are also what keeps this off
/// `Query::Reports`: the report fires on a font that drew **none** of its codes, and this one
/// draws two of four.
///
/// **This test said the substitute "drew all four" and it never did** (ADR 0520). A name no
/// encoding defines addresses nothing in the substitute face either, so the same two codes are a
/// mark lost as well as a character lost — and the count could not contradict the sentence,
/// because until that ADR it excluded any code §9.10.2 could not name. The decision the test is
/// *about* is unchanged: this crosses as a count and not as a report.
#[test]
fn a_page_whose_codes_no_method_can_name_answers_with_a_count_and_not_a_report() {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 40 >>\nstream\nBT /F1 12 Tf 20 40 Td (A\\300a\\340) Tj ET\n\
         endstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding << /Type /Encoding /Differences [192 /a192 224 /a224] >> >>\nendobj\n";
    let mut viewer = Viewer::new(400, 300, 1.0);

    // Before a page is interpreted there is no answer, which is not the same as an answer of
    // zero: a host must not be able to tell a person that nothing was lost off a page nobody
    // has read. An **empty list** says it — the same
    // distinction `Answer::Frame` draws between a host that holds no pixels and one that holds a
    // page's — and `Answer::None` is what a viewer with no document open says.
    assert!(matches!(viewer.query(Query::Readback), Answer::None));

    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: assemble(body).into(),
            password: None,
            fragment: None,
        })
        .count();

    let Answer::Reports(reports) = viewer.query(Query::Reports) else {
        panic!("a page that was interpreted answers with its reports");
    };
    assert!(
        reports.iter().all(|page| page.notes.is_empty()),
        "the clause's own 'there is no way' is not a refusal of ours: {reports:?}"
    );

    let Answer::Readback(counts) = viewer.query(Query::Readback) else {
        panic!("a page that was interpreted answers with what its codes cost");
    };
    let [counted] = counts.as_slice() else {
        panic!("one page is on the screen and it has been read: {counts:?}");
    };
    assert_eq!(counted.page, 0, "the entry says which page it counted");
    let shortfall = counted.shortfall;
    assert_eq!(shortfall.unnamed.total(), 2);
    assert_eq!(shortfall.unnamed.unlisted_name, 2, "{shortfall:?}");
    assert_eq!(
        shortfall.without_a_glyph, 2,
        "the substitute drew the two codes it could name and neither of the two it could not"
    );
    assert!(!shortfall.is_whole());
}

/// One document whose page dictionary is compressed beside an object its stream stops short of.
///
/// The stream is a single RFC 1951 stored block with BFINAL clear and no Adler-32, so every byte
/// arrives and nothing says the stream is over — which is what leaves the *last* object's end
/// unstated under §7.5.7's NOTE 7, while the page dictionary ahead of it ends where the next offset
/// says and is read as usual.
///
/// `readable_table` decides whether the file's own cross-reference stream can be decoded. With it
/// false the reader falls to `xref::rebuild`, which is the other half of §7.5.7 — see
/// [`a_rebuild_says_what_it_recovered_from_an_object_stream`].
fn a_page_stored_beside_an_object_the_damage_takes() -> Vec<u8> {
    packed_page(true)
}

/// The same document with a cross-reference stream no filter chain here can decode.
fn a_packed_page_behind_an_unreadable_table() -> Vec<u8> {
    packed_page(false)
}

/// Both of the above.
fn packed_page(readable_table: bool) -> Vec<u8> {
    let compressed = [
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\n",
        "(the object the damage takes)\n",
    ];
    let mut header = String::new();
    let mut at = 0usize;
    for (number, part) in [(5u32, compressed[0]), (6, compressed[1])] {
        let _ = write!(header, "{number} {at} ");
        at = at.saturating_add(part.len());
    }
    let first = header.len();
    let payload = format!("{header}{}{}", compressed[0], compressed[1]).into_bytes();

    // The zlib stream: a header, one stored block that does not claim to be the last, and no
    // checksum — every byte of the payload, with nothing saying the stream finished.
    let mut data = vec![0x78, 0x01, 0x00];
    let length = u16::try_from(payload.len()).expect("a few hundred bytes");
    data.extend_from_slice(&length.to_le_bytes());
    data.extend_from_slice(&(!length).to_le_bytes());
    data.extend_from_slice(&payload);

    let mut out = Vec::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for body in [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [5 0 R] >>".to_owned(),
    ] {
        offsets.push(out.len());
        let number = offsets.len();
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    offsets.push(out.len());
    out.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /ObjStm /N 2 /First {first} /Filter /FlateDecode /Length {} >>\n\
             stream\n",
            data.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&data);
    out.extend_from_slice(b"\nendstream\nendobj\n");

    // The cross-reference stream: three objects at their offsets, then the two compressed ones.
    let stream_at = out.len();
    let rows: [[u64; 3]; 7] = [
        [0, 0, 65535],
        [1, offsets[0] as u64, 0],
        [1, offsets[1] as u64, 0],
        [1, offsets[2] as u64, 0],
        [1, stream_at as u64, 0],
        [2, 3, 0],
        [2, 3, 1],
    ];
    let mut table = Vec::new();
    for row in rows {
        table.push(u8::try_from(row[0]).expect("a Table 18 type"));
        table.extend_from_slice(&u32::try_from(row[1]).expect("a small offset").to_be_bytes());
        table.extend_from_slice(&u16::try_from(row[2]).expect("a small field").to_be_bytes());
    }
    let filter = if readable_table {
        ""
    } else {
        "/Filter /XXXDecode "
    };
    out.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XRef /Size 7 /Index [0 7] /W [1 4 2] /Root 1 0 R {filter}\
             /Length {} >>\nstream\n",
            table.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&table);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
    out
}

/// A rebuilt document says how much of itself the rebuild recovered, §7.5.7 and §C.4.
///
/// The document above with its cross-reference stream made undecodable, so the reader falls to a
/// scan — which finds `N G obj` headers and therefore no compressed object at all until the
/// rebuild reads the object stream's own header (ADR 0395). What the host is told has to carry
/// both halves: **a rebuild that recovered part of a file must not read like one that recovered
/// all of it**, and the page here is drawable exactly because the recovery worked while one
/// object inside the stream is still lost to the damage.
#[test]
fn a_rebuild_says_what_it_recovered_from_an_object_stream() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let mut said: Vec<String> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: a_packed_page_behind_an_unreadable_table().into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    said.extend(said_about_the_document(&mut viewer));
    // Three channels, because they are three: what the file says about *itself* when it is asked
    // (`Command::Report`, ADR 1044), what the open already discovered about §7.5.7's storage, and
    // what a damaged object stream cost when it becomes known (`notes::losses`).
    if let Answer::Reports(all) = viewer.query(Query::Reports) {
        said.extend(all.iter().flat_map(|page| page.notes.iter().cloned()));
    }
    assert!(
        said.iter()
            .any(|note| note.contains("made again by looking through")
                && note.contains("object stream(s)")),
        "the rebuild says what it entered from the file's object streams: {said:?}"
    );
    assert!(
        said.iter().any(
            |note| note.contains("§7.5.7: the object stream decoded only as far as its damage")
        ),
        "and the object the damage takes is still named, by the account that owns it: {said:?}"
    );
}

#[test]
fn a_page_that_could_not_be_drawn_whole_says_so() {
    // Trap 5's channel, end to end. The page's content stream ends in an operator Table 50 does
    // not list, outside any `BX`/`EX` section, so this program cannot draw the page entirely,
    // and the point of the test is that the host is *told* rather than handed a page that looks
    // finished. Built here, so that it runs on every checkout.
    let bytes = page_with_content("0 0 10 10 re f 17 futureOp");
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let reported: Vec<&String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(!reported.is_empty(), "{events:?}");
    // And the same sentences are still available to a host that cleared its status bar.
    let Answer::Reports(again) = viewer.query(Query::Reports) else {
        panic!("a page that reported something remembers it");
    };
    let [again] = again.as_slice() else {
        panic!("one page is on the screen: {again:?}");
    };
    assert_eq!(again.page, 0, "and the entry says which page said it");
    assert_eq!(again.notes.len(), reported.len());
}

#[test]
fn a_host_that_draws_its_own_frames_may_zoom_past_the_raster_budget() {
    // `MAX_PIXELS` bounds a raster *this crate hands back*, and a tier-2 host is handed none:
    // it draws the page onto its own surface at window size and keeps nothing of ours. Holding
    // its render request to that budget refused pages that nothing was going to allocate, which
    // is what a person zooming in saw — the viewer said "this page cannot be drawn at this
    // size" about a size no raster of that page was ever going to have.
    //
    // A4 at 40× is 5.7 × 10⁸ pixels: well over the 2²⁸ budget, and 33 676 on its longest side,
    // well under `pdf_render::MAX_EXTENT`. So the case separates the budget on an allocation
    // from the bound on a dimension, and only the first should have moved.
    let (mut viewer, events) = opened(800, 1000);
    let token = request(&events).token;
    viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Presented,
        })
        .for_each(drop);

    let zoomed: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(40.0),
            at: None,
        })
        .collect();
    let asked = request(&zoomed);
    assert!(
        u64::from(asked.target.width) * u64::from(asked.target.height) > 1 << 28,
        "the case has to be over the budget to be the case: {} x {}",
        asked.target.width,
        asked.target.height
    );
    assert!(
        !zoomed
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "a host that allocates nothing is told nothing went wrong: {zoomed:?}"
    );

    // A host that takes the pixels is still held to it, because it is still the one allocating
    // them — and is told, rather than handed a page drawn at a scale nobody chose.
    let (mut holding, _) = opened(800, 1000);
    let refused: Vec<_> = holding
        .handle(Command::Zoom {
            zoom: Zoom::Scale(40.0),
            at: None,
        })
        .collect();
    assert!(
        refused
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "{refused:?}"
    );
    assert!(
        !refused
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and nothing is asked for that could not be handed back: {refused:?}"
    );
}

#[test]
fn a_refusal_past_the_raster_budget_is_said_once_for_the_view_it_is_about() {
    // Every command settles, and a pointer moving over a window is a command a hundred times a
    // second: the refusal was said again at each of them, which on the owner's display was a
    // status bar rewritten and a frame recopied at every move (ADR 1892). Said once for the
    // magnification it is about, and again when the magnification changes.
    let (mut viewer, _) = opened(800, 1000);
    let refusals = |events: &[Event]| {
        events
            .iter()
            .filter(|event| matches!(event, Event::Reported { .. }))
            .count()
    };
    let zoomed: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(40.0),
            at: None,
        })
        .collect();
    assert_eq!(refusals(&zoomed), 1, "{zoomed:?}");
    for step in 0..5u8 {
        let moved: Vec<_> = viewer
            .handle(Command::Pointer {
                at: (100.0 + f32::from(step), 100.0),
                action: PointerAction::Moved,
            })
            .collect();
        assert_eq!(
            refusals(&moved),
            0,
            "a pointer move asks nothing new: {moved:?}"
        );
    }
    let deeper: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(48.0),
            at: None,
        })
        .collect();
    assert_eq!(
        refusals(&deeper),
        1,
        "a new magnification is a new question: {deeper:?}"
    );
}

#[test]
fn a_host_that_draws_an_oversized_page_from_its_list_is_asked_for_it() {
    // `Oversize::Listed` (ADR 1892): the toolkit windows draw a page past `MAX_PIXELS` as the
    // window shows it, so the request goes out at the page's whole target and is answered
    // `Listed`; a page under the bound is asked for as before and answered with pixels.
    let (mut viewer, events) = opened(800, 1000);
    let first = request(&events).clone();
    viewer
        .handle(Command::Oversize(viewer_core::Oversize::Listed))
        .for_each(drop);
    serve(&mut viewer, &first);
    let zoomed: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(40.0),
            at: None,
        })
        .collect();
    let asked = request(&zoomed).clone();
    assert!(
        u64::from(asked.target.width) * u64::from(asked.target.height) > 1 << 28,
        "the case has to be over the budget to be the case"
    );
    assert!(
        !zoomed
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "{zoomed:?}"
    );
    let after: Vec<_> = viewer
        .handle(Command::RenderReady {
            token: asked.token,
            rendered: Rendered::Listed,
        })
        .collect();
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "the page holds its place, so it is not asked for again: {after:?}"
    );
    // The bound is the host's now and only past it: the fit is a raster as before.
    let back: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::FitPage,
            at: None,
        })
        .collect();
    let fit = request(&back);
    assert!(u64::from(fit.target.width) * u64::from(fit.target.height) <= 1 << 28);
}

#[test]
fn taking_one_pages_list_does_not_lift_the_raster_budget() {
    // **The discriminating half of `Rendered::Listed`.** The test above is this one with
    // `Rendered::Presented` in its place, and the two must not agree. A host that presented has
    // said it draws *every* page onto its own surface at its own size, so `MAX_PIXELS` has
    // nothing left to bound; a host that took one page's display list has said nothing at all
    // about the next page, and may hand that one back as pixels this crate has to hold.
    //
    // `viewer-confined`'s worker is that host, and it is why the distinction is worth a variant:
    // it runs under an address-space ceiling where an unbounded raster is a kill rather than a
    // refusal (ADR 0640).
    let (mut viewer, events) = opened(800, 1000);
    let token = request(&events).token;
    let after: Vec<_> = viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Listed,
        })
        .collect();
    assert!(
        after.iter().any(|event| matches!(event, Event::Damage(_))),
        "a page whose marks the host has is a page somebody still has to put on a screen: \
         {after:?}"
    );
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and it holds its place, so the scheduler does not ask for it again: {after:?}"
    );

    // The same A4-at-40× zoom the tier-2 test above sails through.
    let refused: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(40.0),
            at: None,
        })
        .collect();
    assert!(
        refused
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "the budget is still on, and a page over it is named rather than drawn at a scale \
         nobody chose: {refused:?}"
    );
    assert!(
        !refused
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "so nothing is asked for that could not be handed back: {refused:?}"
    );
}

#[test]
fn a_refusal_is_final_for_this_view_and_a_token_never_answered_is_not_re_asked() {
    // **What a host that interrupts its own draw has to know about this crate**, and the reason
    // ADR 0657's rule 3 is a rule rather than a preference. Both halves are deliberate here and
    // neither was written down anywhere a host could read it.
    //
    // `Rendered::Failed` records the request as answered — `shown` becomes the pending target and
    // revision — so the scheduler stops asking. That is right for a page that will not rasterise,
    // which would refuse again at the same size; it is wrong for a draw the *host* abandoned,
    // which says nothing about the page. A host reporting one as the other marks the page shown
    // for good, and nothing but a view change ever asks for it again.
    let (mut viewer, events) = opened(800, 1000);
    let token = request(&events).token;
    let refused: Vec<Event> = viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Failed("the processor would not draw this page".to_owned()),
        })
        .collect();
    assert!(
        refused
            .iter()
            .any(|event| matches!(event, Event::Reported { .. })),
        "a refusal is reported rather than swallowed: {refused:?}"
    );
    assert!(
        !refused
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and it is final for this view: without that the two spin — ask, refuse, ask: {refused:?}"
    );
    // The other half, and the one that makes answering *nothing* the right thing for an abandoned
    // draw rather than a leak: an outstanding token holds the page's place, so a host that stays
    // silent about one is not asked twice either. What re-asks is the question changing.
    let silent: Vec<Event> = viewer.handle(Command::Tick { millis: 16 }).collect();
    assert!(
        !silent
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "nothing about a tick changes what is being asked for: {silent:?}"
    );
    let moved: Vec<Event> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(1.5),
            at: None,
        })
        .collect();
    assert!(
        moved
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and a view change is what asks again, which is the recovery a person has: {moved:?}"
    );
}

#[test]
fn a_page_the_host_took_the_list_for_leaves_its_neighbours_answerable() {
    use pdf_model::viewer_preferences::PageLayout;

    // The other half of the same distinction, and the half `Rendered::Presented` could not
    // express at all: it sets one flag for the whole viewer, so a column showing two pages would
    // go silent about *both* the moment a host took one page's list. `Query::Frame` has to go on
    // answering for the page whose pixels this crate is actually holding.
    let mut viewer = arranged(PageLayout::OneColumn);
    // A magnification nothing has been drawn at yet, so every page on the screen is asked for
    // again and this test chooses each answer separately.
    let events: Vec<Event> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(0.51),
            at: None,
        })
        .collect();
    let asked = requests(&events);
    let ([taken], held) = asked.split_at(1) else {
        panic!("a column at half size asks for more than one page: {asked:?}");
    };
    assert!(
        !held.is_empty(),
        "the case needs a neighbour to be answerable about: {asked:?}"
    );
    viewer
        .handle(Command::RenderReady {
            token: taken.token,
            rendered: Rendered::Listed,
        })
        .for_each(drop);
    for request in held {
        serve(&mut viewer, request);
    }

    let Answer::Frame(frames) = viewer.query(Query::Frame) else {
        panic!("a host this crate is holding pixels for is one it answers for");
    };
    let answered: Vec<usize> = frames.iter().map(|frame| frame.page).collect();
    let neighbours: Vec<usize> = held.iter().map(|request| request.page).collect();
    assert_eq!(
        answered, neighbours,
        "the page whose list the host took is not in the answer, and its neighbours are"
    );
    // Both are still on the screen, which is what the frame answer is *silent* about rather than
    // ignorant of: where a page sits is a different question from what this crate holds of it.
    assert!(placed(&viewer, taken.page).is_some());
}

#[test]
fn closing_the_last_document_leaves_nothing_to_answer_with() {
    let (mut viewer, _) = opened(800, 1000);
    let events: Vec<_> = viewer.handle(Command::Close(DOCUMENT)).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Closed(DOCUMENT))),
        "{events:?}"
    );
    assert!(matches!(viewer.query(Query::PageCount), Answer::None));
    assert!(matches!(viewer.query(Query::Frame), Answer::None));
}

#[test]
fn a_request_can_be_sent_to_another_thread() {
    // Rule 4 says the core takes no threads of its own, which is only worth anything if the
    // work it hands out can be given to one. Checked by *doing* it rather than by asserting a
    // trait bound: a `Send` bound that compiles proves the type, and this proves the protocol.
    let (mut viewer, events) = opened(800, 1000);
    let sent = request(&events).clone();
    let token = sent.token;
    let raster = std::thread::spawn(move || {
        CpuRasterizer::new()
            .rasterize(&sent.list, sent.target)
            .expect("the CPU backend draws this page")
    })
    .join()
    .expect("the worker thread finished");
    viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);
    assert!(matches!(viewer.query(Query::Frame), Answer::Frame(ref frames) if !frames.is_empty()));
}

#[test]
fn a_click_on_a_link_shows_the_page_it_names() {
    // §12.5.6.5's link, §12.5.2's coordinate space and §12.3.2's destination, end to end from a
    // point in a window. `basicapi.pdf`'s first page carries a link into its third.
    let Some(bytes) = corpus_bytes("basicapi.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let on_link = device_point(&viewer, LINK_RECT, PAGE_HEIGHT);
    assert!(
        matches!(viewer.query(Query::LinkAt(on_link)), Answer::Link(true)),
        "a host asks this on every pointer move, to choose a cursor: {on_link:?}"
    );
    assert!(matches!(
        viewer.query(Query::LinkAt((5.0, 5.0))),
        Answer::Link(false)
    ));
    // The same point mirrored about the middle of the page, which is where a click would land
    // with the y axis upside down (ADR 0118). Nothing is there.
    let mirrored = (on_link.0, 1000.0 - on_link.1);
    assert!(
        matches!(viewer.query(Query::LinkAt(mirrored)), Answer::Link(false)),
        "the mirror of a link is not a link: {mirrored:?}"
    );

    viewer
        .handle(Command::Pointer {
            at: on_link,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_link,
            action: PointerAction::Released,
        })
        .collect();
    let changed = events.iter().find_map(|event| match event {
        Event::PageChanged { index, section, .. } => Some((*index, section.clone())),
        _ => None,
    });
    assert_eq!(changed, Some((2, Some("Paragraph 1.1".to_owned()))));
    assert_eq!(request(&events).page, 2, "and the page it named is drawn");
}

#[test]
fn a_press_dragged_off_a_link_does_not_activate_it() {
    // The clause states no rule for this — §12.5.5 describes appearances, not activation — so it
    // is a choice, and it is the one every pointing interface makes.
    let Some(bytes) = corpus_bytes("basicapi.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let on_link = device_point(&viewer, LINK_RECT, PAGE_HEIGHT);
    viewer
        .handle(Command::Pointer {
            at: on_link,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: (5.0, 5.0),
            action: PointerAction::Released,
        })
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "{events:?}"
    );
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        panic!("a document is open");
    };
    assert_eq!(index, 0);
}

#[test]
fn a_uri_is_handed_over_rather_than_opened() {
    // §12.6.4.8. The string is one the *document* controls, and handing it to a browser is a
    // decision about this machine — so it leaves as an event and the host decides.
    let Some(bytes) = corpus_bytes("TAMReview.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    // §12.6.4.8's link on `TAMReview.pdf`'s first page, as the document states it.
    let at = device_point(&viewer, [134.0, 331.0, 449.2, 343.0], 842.0);
    viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Released,
        })
        .collect();
    let uri = events.iter().find_map(|event| match event {
        Event::OpenUri { uri, .. } => Some(uri.clone()),
        _ => None,
    });
    assert_eq!(
        uri.as_deref(),
        Some("http://creativecommons.org/licenses/by-nc-nd/3.0/")
    );
}

/// What the focused document says about *itself*, asked for the way every host asks for it.
///
/// `Command::Report`, which is the one thing that produces `viewer_core::notes::about`'s eight
/// clauses. It is not part of opening the document: §12.8's answer reads and digests the signed
/// part of
/// the file, `CLAUDE.md` principle 2 keeps off the launch path "[a]nything not needed to show
/// page one", and `crates/viewer-ui/tests/launch_path.rs` bands what that is worth. ADR 1044.
fn said_about_the_document(viewer: &mut Viewer) -> Vec<String> {
    viewer
        .handle(Command::Report)
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn a_document_says_what_it_carries_when_it_is_asked() {
    // §12.11's requirements, §12.8's signatures and §7.11.4's embedded files are claims about the
    // *file*, and a person deciding whether to trust what they are looking at needs them before
    // any page is drawn. That is why they arrive with no page number.
    let Some(bytes) = corpus_bytes("attachment.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let opening: Vec<String> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    // **The open says none of it** (ADR 1044). Reading and digesting the signed part of the file
    // is not work page one needs; `Command::Report` is what asks. A regression that put the work
    // back on the open would pass the assertion below and fail here.
    assert!(
        !opening
            .iter()
            .any(|note| note.contains("carries an embedded file")),
        "opening the document does not say what the document holds: {opening:?}"
    );
    let about = said_about_the_document(&mut viewer);
    assert!(
        about
            .iter()
            .any(|note| note.contains("carries an embedded file")),
        "this document carries one, and says so when it is asked: {about:?}"
    );
    // And asking twice answers the same sentences, because the work is kept: a window that
    // cleared its status bar can ask again (`Open::about`'s `OnceCell`).
    assert_eq!(
        said_about_the_document(&mut viewer),
        about,
        "a second asking answers what the first one did"
    );
}

/// §12.8's sentences reach the reader, and not one of them is paid for by opening the document.
///
/// **The test the launch path is measured against, in words.** `Signature::integrity` and
/// `Signature::authenticity` each read and digest the bytes §12.8.1's `/ByteRange` names, and
/// `Signature::excluded` and `Signature::signed_end` each walk them — four passes over the signed
/// part of the file, which on a signed document of any size is the whole of it. `CLAUDE.md`
/// principle 2 says "[a]nything not needed to show page one is deferred until first use", and a
/// signature says nothing about what page one draws.
///
/// So the open says none of it and `Command::Report` says all of it. Both halves are asserted,
/// because either alone is satisfied by a defect: an open that still did the work would pass the
/// second, and a report deferred into never being produced would pass the first.
/// `crates/viewer-ui/tests/launch_path.rs` is where the same claim is a number. ADR 1044.
#[test]
fn what_a_signature_covers_is_said_when_the_document_is_asked_and_not_when_it_opens() {
    let Some(bytes) = corpus_bytes("signed_verified.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let opening: Vec<String> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        !opening.iter().any(|note| note.contains("signature")),
        "opening a signed document says nothing about its signature: {opening:?}"
    );
    let about = said_about_the_document(&mut viewer);
    assert!(
        about.iter().any(|note| note.contains("signed by")),
        "and asking says who signed it: {about:?}"
    );
    assert!(
        about
            .iter()
            .any(|note| note.contains("of the three questions a signature asks")),
        "with the sentence that says which questions this program answered: {about:?}"
    );
}

#[test]
fn a_file_the_document_associates_but_does_not_carry_is_named_when_it_opens() {
    // §14.13.2's other form. "[T]he file specification for an associated file represents either a
    // file external to the PDF file or an embedded file stream … within the PDF file", and this
    // reader reads both (ADR 0918): skipping a specification with no `/EF` would mean the
    // relationship a producer asserted about a file outside the document reached nobody.
    // Following such a file stays refused — principle 3 gives the
    // renderer no filesystem — and *naming* it never needed one.
    //
    // The witness is built because neither population holds one: `associated_file_census` counts
    // 0 external specifications over the 974 and 0 over `CC-MAIN-2021-31`'s 65 944, all 89 of the
    // specifications it found being embedded. The pair is the assertion — the same catalog with
    // the file embedded instead says the embedded-file sentence and not this one.
    let about = |specification: &str, extra: &str| -> Vec<String> {
        let bytes = format!(
            "%PDF-2.0\n\
             1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
             4 0 obj\n{specification}\nendobj\n{extra}\
             trailer\n<< /Root 1 0 R /Size 6 >>\n"
        )
        .into_bytes();
        let mut viewer = Viewer::new(800, 1000, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        // What a *document* says about itself is asked for rather than done by the open: §12.8's
        // answer digests the signed part of the file, and `CLAUDE.md` principle 2 keeps that off
        // the launch path (ADR 1044). Every host asks once the first frame is presented.
        said_about_the_document(&mut viewer)
    };

    let outside = about(
        "<< /Type /Filespec /F (../figures/chart.csv) /AFRelationship /Data >>",
        "",
    );
    assert!(
        outside.iter().any(|note| note
            .contains("belongs together with a file that is not inside it")
            && note.contains("../figures/chart.csv")
            && note.contains("Data")),
        "the file is outside the document and the note says so: {outside:?}"
    );

    let inside = about(
        "<< /Type /Filespec /F (chart.csv) /AFRelationship /Data /EF << /F 5 0 R >> >>",
        "5 0 obj\n<< /Type /EmbeddedFile /Subtype /text#2Fcsv /Length 3 >>\nstream\nabc\nendstream\nendobj\n",
    );
    assert!(
        inside
            .iter()
            .any(|note| note.contains("carries an embedded file")),
        "the same association with the bytes inside is an attachment: {inside:?}"
    );
    assert!(
        !inside
            .iter()
            .any(|note| note.contains("belongs together with a file that is not inside it")),
        "and it is not also reported as being outside: {inside:?}"
    );
}

#[test]
fn a_file_newer_than_this_program_says_so_when_it_is_asked() {
    // Annex I: "[i]f a PDF processor opens a PDF file with a version number newer than the
    // version that it supports … it should warn the user that it is unlikely to be able to read
    // the document successfully". No corpus document can reach this — the newest of the 974
    // states 2.0, which is what this program implements — so the witness is built here, and the
    // pair is the point: the same document one version lower says nothing.
    let about = |header: &str| -> Vec<String> {
        let bytes = format!(
            "{header}\n\
             1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
             trailer\n<< /Root 1 0 R /Size 4 >>\n"
        )
        .into_bytes();
        let mut viewer = Viewer::new(800, 1000, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        // What a *document* says about itself is asked for rather than done by the open: §12.8's
        // answer digests the signed part of the file, and `CLAUDE.md` principle 2 keeps that off
        // the launch path (ADR 1044). Every host asks once the first frame is presented.
        said_about_the_document(&mut viewer)
    };

    let newer = about("%PDF-2.1");
    assert!(
        newer.iter().any(|note| note.contains("newer than the 2.0")),
        "a 2.1 file is newer than what this program implements: {newer:?}"
    );
    // The same sentence's second part: "and that the user may not be able to change or save the
    // document".
    assert!(
        newer
            .iter()
            .any(|note| note.contains("newer than the 2.0") && note.contains("change or save")),
        "the warning carries both of Annex I's parts: {newer:?}"
    );
    let current = about("%PDF-2.0");
    assert!(
        !current.iter().any(|note| note.contains("newer than")),
        "2.0 is the version this program implements: {current:?}"
    );
}

#[test]
fn a_click_on_an_action_this_program_will_not_perform_says_which_and_why() {
    // The action types whose ledger rows are `reported` rather than `silent`, which is a claim
    // that the refusal reaches a person: §12.6.4.6's `Launch`, §12.6.4.9's `Sound` and §12.6.4.10's
    // `Movie` where their own tables leave nothing to hand over, and §12.6.4.7's `Thread` where
    // Table 209's `/F` names another file.
    // **Nothing in the tree reached it.** All the rows cited
    // `action.rs::a_name_the_table_does_not_hold_is_not_an_action`, which asserts that `/Teleport`
    // produces *no* action at all and therefore never touches `action::refused`; the only other
    // test that came near was `a_next_chain_is_flattened_in_execution_order`, which reaches
    // `Launch`'s refusal and splits the sentence off at the colon.
    //
    // **Every one is covered here rather than cited to a test that cannot reach it.**
    // `refused`'s arms are the population: every name it answers either has a row that owes this
    // assertion or an `out-of-scope` one that owes nothing.
    //
    // The witness is built rather than borrowed, and the population is a command rather than a
    // sentence — `cargo run --release -p pdf-model --example refused_action_census`, which walks
    // every numbered object *and every dictionary inside one* and asks `action::read` what it made
    // of each. A built witness keeps the click deterministic; the census says whether the refusal
    // is one a reader ever meets. **The comment this replaces stated the population as a bare
    // number and got it wrong**: "of the 974 corpus documents exactly one states a `/S /Launch`
    // action" missed `externalLink.pdf`, whose action dictionary is written directly inside its
    // annotation and so has no object number to be found by. `/S /Sound` and `/S /Movie` are
    // genuinely absent — `multimedia_annotations.pdf`'s `/Sound` names are §13.6.2's
    // annotation subtype and §13.3's sound object, not §12.6.4.9's action.
    //
    // What it pins is the whole path the rows claim: `action::refused`'s sentence, `Action::Refused`
    // carrying it out of `pdf-model`, `interact::perform` turning it into a note rather than
    // dropping it (trap 5), and `Event::Reported` being the channel `viewer-ui`'s `dispatch.rs`
    // prints from.
    // Each type on its own document, because a refusal names *which* action declined and a page
    // carrying three would not show that the name follows the click rather than the page.
    let said = |action: &str| -> Vec<String> {
        let bytes = format!(
            "%PDF-2.0\n\
             1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Annots [4 0 R] >>\nendobj\n\
             4 0 obj\n<< /Type /Annot /Subtype /Link /Rect [10 80 190 120] /A 5 0 R >>\nendobj\n\
             5 0 obj\n{action}\nendobj\n\
             trailer\n<< /Root 1 0 R /Size 6 >>\n"
        )
        .into_bytes();
        let mut viewer = Viewer::new(400, 400, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        let at = device_point(&viewer, [10.0, 80.0, 190.0, 120.0], 200.0);
        assert!(
            matches!(viewer.query(Query::LinkAt(at)), Answer::Link(true)),
            "the annotation is a link whatever its action turns out to be: {at:?}"
        );
        viewer
            .handle(Command::Pointer {
                at,
                action: PointerAction::Pressed,
            })
            .for_each(drop);
        viewer
            .handle(Command::Pointer {
                at,
                action: PointerAction::Released,
            })
            .filter_map(|event| match event {
                Event::Reported { notes, .. } => Some(notes),
                _ => None,
            })
            .flatten()
            .collect()
    };

    for (action, sentence) in [
        // A launch naming nothing is declined by Table 207's own "it shall do nothing"; one naming
        // a file asks for it, and `crates/viewer-host/tests/launch_documents.rs` holds that half
        // (ADRs 1368, 1358).
        (
            "<< /S /Launch >>",
            "Launch: Table 207 names no target at all, so §12.6.4.6 says to do nothing",
        ),
        // A sound and a movie are read and their files handed over since ADR 2382, so what is
        // declined here is what each table itself withholds: a `/Sound` that is no stream, and a
        // movie action naming no movie annotation.
        (
            "<< /S /Sound /Sound 9 0 R >>",
            "Table 212's required /Sound is not a stream, which §13.3 says a sound object shall be",
        ),
        (
            "<< /S /Movie /Operation /Play >>",
            "Movie: Table 213 names the movie by /Annotation or /T, and this action states neither",
        ),
        // §12.6.4.7's one refusal, and it is the *table*'s rather than this program's: Table 209
        // says of `/D`'s reference form that "the thread shall be in the current file", so an
        // action stating both that and a `/F` has said the thread is here and elsewhere at once.
        // A `/F` beside an index is performed — the file is asked of the host and the jump made
        // against what comes back — which is where §12.6.4.3's `GoToR` also went (ADRs 1227,
        // 1239).
        (
            "<< /S /Thread /F (other.pdf) /D 3 0 R >>",
            "Thread: the action names another file in /F and names its thread or bead by \
             reference, which Table 209 says shall be in the current file",
        ),
    ] {
        let notes = said(action);
        assert!(
            notes.iter().any(|note| note.contains(sentence)),
            "a click on {action} says so, by name: {notes:?}"
        );
    }

    // And the other half of the claim: an action this program *does* perform says nothing about
    // declining. `Named /NextPage` on a one-page document moves nowhere and reports nothing,
    // which is what makes the three sentences above evidence rather than noise.
    let performed = said("<< /S /Named /N /NextPage >>");
    assert!(
        !performed.iter().any(|note| note.contains("declines")),
        "an action this program performs is not a refusal: {performed:?}"
    );
}

#[test]
fn a_click_on_a_submit_button_hands_the_host_the_request_and_says_what_it_leaves_out() {
    // §12.7.6.2: "Upon invocation of a submit-form action, an interactive PDF processor shall
    // transmit the names and values of selected interactive form fields to a specified uniform
    // resource locator (URL)." Every part of that sentence except the verb is a question about
    // the document, and `pdf_model::submission` answers it; the verb needs a network, which
    // principle 3's sandbox withholds. So what this pins is the *whole path a host sees*: the
    // click, the composition, `Event::Submit` carrying the request out of the crate, and
    // `Event::Reported` carrying what the composition did not do.
    //
    // **The distinction this exists to defend is the one the refusal test above used to hold.**
    // A reader that dropped the action on the floor and one that handed the request over are
    // indistinguishable from the click; only the second lets a person see where their form was
    // going. `Submission::owed` is the same claim one level in: Table 240 bit 10 is set here, the
    // field's own script calls it a date, and its value is not one, so it is sent as it is and
    // said; a submission that had silently dropped the flag would report nothing (ADR 1796).
    //
    // The button is a `/Widget` and not a `/Link`, which is what real forms carry and what makes
    // the coordinates reachable at all: `link::links` reads `/Link` annotations, so a submit
    // button arrives through Table 197's `/U` instead.
    let bytes = "%PDF-2.0\n\
         1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R] >> \
         >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Annots [4 0 R 6 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [10 10 90 40] /F 4 /FT /Btn \
         /Ff 65536 /T (send) /A 5 0 R >>\nendobj\n\
         5 0 obj\n<< /S /SubmitForm /F << /FS /URL /F (https://example.invalid/cgi) >> \
         /Flags 516 >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [10 100 190 130] /F 4 /FT /Tx \
         /T (name) /V (Ada) /AA << /F << /S /JavaScript /JS (AFDate_FormatEx(\"yyyy\")) >> >> \
         >>\nendobj\n\
         trailer\n<< /Root 1 0 R /Size 7 >>\n"
        .to_owned()
        .into_bytes();

    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let at = device_point(&viewer, [10.0, 10.0, 90.0, 40.0], 200.0);
    viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Released,
        })
        .collect();

    // Table 240 bit 3 is set, so the body is HTML 4.01 section 17.13.4's encoding of the one field
    // with a value; bit 4 is clear, so it is a POST and the body is where the data is.
    let submitted = events
        .iter()
        .find_map(|event| match event {
            Event::Submit { submission, .. } => Some(submission),
            _ => None,
        })
        .expect("the click reaches §12.7.6.2");
    assert_eq!(submitted.url, "https://example.invalid/cgi");
    assert_eq!(
        String::from_utf8_lossy(&submitted.body),
        "name=Ada",
        "the names and values, in the format bit 3 asked for"
    );
    assert_eq!(submitted.fields, 1, "the push-button itself is not a value");

    // Table 240 bit 10's `CanonicalFormat`: which fields hold dates "is not specified explicitly
    // in the field itself but only in the ECMAScript code that processes it", and this field's
    // script says its value is a year, which "Ada" is not.
    let notes: Vec<&String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        notes.iter().any(|note| note.contains("CanonicalFormat")),
        "the flag that was not applied is said out loud: {notes:?}"
    );
}

/// §12.6.2 makes `/Next` a sequence, and every submit-form action in it may ask for the whole
/// document as its body (Table 240 bit 9). The bodies are held together until the host has been
/// asked about each, so they share one bound: past 64 MiB no further one is composed, and the
/// person is told once (review 3188's S3, ADR 10534).
#[test]
fn a_chain_of_submissions_shares_one_bound_in_bytes() {
    let padding = 33 << 20;
    let submit = "/S /SubmitForm /F << /FS /URL /F (https://example.invalid/cgi) >> /Flags 256";
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 40] /F 4 /FT /Btn /Ff 65536 /T (send) \
         /A 5 0 R >>"
            .to_owned(),
        format!("<< {submit} /Next [6 0 R 6 0 R 6 0 R 6 0 R] >>"),
        format!("<< {submit} >>"),
        format!(
            "<< /Length {padding} >>\nstream\n{}\nendstream",
            " ".repeat(padding)
        ),
    ];
    let mut file = "%PDF-2.0\n".to_owned();
    let mut table = "xref\n0 8\n0000000000 65535 f \n".to_owned();
    for (body, number) in bodies.iter().zip(1..) {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        let _ = write!(file, "{number} 0 obj\n{body}\nendobj\n");
    }
    let bytes = format!(
        "{file}{table}trailer\n<< /Root 1 0 R /Size 8 >>\nstartxref\n{}\n%%EOF\n",
        file.len()
    )
    .into_bytes();

    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let at = device_point(&viewer, [10.0, 10.0, 90.0, 40.0], 200.0);
    let mut events: Vec<Event> = Vec::new();
    for action in [PointerAction::Pressed, PointerAction::Released] {
        events.extend(viewer.handle(Command::Pointer { at, action }));
    }
    let sizes: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::Submit { submission, .. } => Some(submission.body.len()),
            _ => None,
        })
        .collect();
    assert_eq!(
        sizes.len(),
        2,
        "two bodies of 33 MiB pass 64 MiB: {sizes:?}"
    );
    let told = events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .filter(|note| note.contains("neither is every submission after it"))
        .count();
    assert_eq!(told, 1, "three were declined, and it is said once");
}

#[test]
fn a_document_whose_unmet_requirements_pass_the_clauses_threshold_says_the_total() {
    // §12.11.6 sends a processor to §12.11.3 for "the computation of the penalty value", and
    // §12.11.3's last paragraph is the only sentence in the standard that turns that number into
    // an instruction:
    //
    // > In the situation where the penalty values are being used to evaluate the presentation of
    // > the base PDF document, and there exist no other alternates, if the penalty value exceeds
    // > 100 then the PDF processor should not attempt to display or process the document.
    //
    // **0 of the 974 corpus documents state a `/Requirements` array**, so the witness is built
    // here — and the pair is the point: the same file whose unmet requirements total exactly 100
    // says nothing, because the clause's condition is "exceeds".
    let about = |requirements: &str| -> Vec<String> {
        let bytes = format!(
            "%PDF-2.0\n\
             1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Requirements [{requirements}] >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
             trailer\n<< /Root 1 0 R /Size 4 >>\n"
        )
        .into_bytes();
        let mut viewer = Viewer::new(800, 1000, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        // What a *document* says about itself is asked for rather than done by the open: §12.8's
        // answer digests the signed part of the file, and `CLAUDE.md` principle 2 keeps that off
        // the launch path (ADR 1044). Every host asks once the first frame is presented.
        said_about_the_document(&mut viewer)
    };

    // Two this program cannot meet at 60 and 55, and one it can at 100. The total is 115: the
    // sum of the *unmet* two, which is what Table 273 prices — "the penalty value to be applied
    // when this requirement cannot be met by a PDF processor".
    let over = about(
        "<< /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >> \
         << /S /Navigation /Penalty 100 >>",
    );
    assert!(
        over.iter()
            .any(|note| note.contains("total 115 penalty points (§12.11.3)")),
        "the computation §12.11.6 names is performed and said: {over:?}"
    );
    assert!(
        over.iter()
            .any(|note| note.contains("this document requires Multimedia (penalty 60)")),
        "and each requirement is still named beside the total: {over:?}"
    );
    // Annex I gives requirements a processor "is not prepared to process" the same warning as a
    // newer version, both parts of it.
    assert!(
        over.iter().any(|note| note.contains("not prepared to process")
            && note.contains("change or save")),
        "unmet requirements carry Annex I's warning: {over:?}"
    );
    // Nothing was refused, because the level for `restriction::Operation::Process` is `off` by
    // default and this viewer was told nothing else. What §12.11.6 asks a processor to do about
    // the total is the reader's to set, and the note says which way it went (ADR 1167).
    assert!(
        over.iter()
            .any(|note| note.contains("this reader's level for processing a document says so")),
        "{over:?}"
    );

    let at_the_limit = about("<< /S /Multimedia /Penalty 100 >> << /S /Navigation >>");
    assert!(
        !at_the_limit
            .iter()
            .any(|note| note.contains("penalty points (§12.11.3)")),
        "100 does not exceed 100: {at_the_limit:?}"
    );
    assert!(
        at_the_limit
            .iter()
            .any(|note| note.contains("this document requires Multimedia")),
        "though the requirement itself is still named: {at_the_limit:?}"
    );
}

#[test]
fn a_drag_across_a_line_selects_what_it_crossed() {
    // Selection is not in ISO 32000-2 — the standard says where a glyph is and what character it
    // stands for, and the rest is a choice. What can be asserted is that the choice is coherent:
    // dragging across text selects that text, the shapes come back in device pixels over it, and
    // dragging further selects more.
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    // The first line of the specification note's first page, found through the geometry the
    // viewer reports rather than by scanning for it.
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let line = |from: f32, to: f32, y: f32| {
        (
            (
                geometry.origin.0 + from * geometry.scale,
                geometry.origin.1 + y * geometry.scale,
            ),
            (
                geometry.origin.0 + to * geometry.scale,
                geometry.origin.1 + y * geometry.scale,
            ),
        )
    };
    // A band a fifth of the way down the page, from a quarter to three quarters across.
    let (start, end) = line(
        geometry.page.width * 0.25,
        geometry.page.width * 0.75,
        geometry.page.height * 0.2,
    );

    viewer
        .handle(Command::Pointer {
            at: start,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Selection), Answer::Selected(selection) if selection.text.is_empty()),
        "a press selects nothing until it is dragged"
    );

    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: end,
            action: PointerAction::Dragged,
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(event, Event::Damage(_))),
        "a selection that changed is a viewport that changed"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and *not* a page that has to be drawn again: {events:?}"
    );

    // The same point again, dragged to and then only moved over, is the same selection.
    for action in [PointerAction::Dragged, PointerAction::Moved] {
        let again: Vec<_> = viewer
            .handle(Command::Pointer { at: end, action })
            .collect();
        assert!(
            !again.iter().any(|event| matches!(event, Event::Damage(_))),
            "the same selection is the same picture: {action:?} {again:?}"
        );
    }

    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("something is selected");
    };
    assert!(
        selection.text.len() > 4,
        "half a line of text: {:?}",
        selection.text
    );
    assert_ne!(selection.quads, [] as [[f32; 8]; 0]);
    // The shapes are in device pixels, over the text they cover, between the two points.
    for quad in &selection.quads {
        for corner in quad.as_chunks::<2>().0 {
            assert!(
                (0.0..=800.0).contains(&corner[0]) && (0.0..=1000.0).contains(&corner[1]),
                "{quad:?} is off an 800x1000 viewport"
            );
        }
        assert!(quad[1] > quad[7], "y grows downward on a screen: {quad:?}");
    }
    let widest = selection
        .quads
        .iter()
        .map(|quad| quad[2] - quad[0])
        .fold(0.0_f32, f32::max);
    assert!(
        widest <= end.0 - start.0 + 1.0,
        "no wider than the drag: {widest}"
    );

    // §14.8.2.5's other order, for the same selection. `Query::Selection` answers in the order
    // the *stream* showed the glyphs, which is what the shapes above are in and the wrong answer
    // to give a person pressing copy on a page whose producer wrote its columns out of order.
    //
    // The assertion is the invariant rather than a string: what comes back is a rearrangement of
    // exactly the characters `Query::Selection` gave, apart from whitespace — the copy's breaks
    // between the structure's blocks and cells are its own, and it neither starts nor ends on the
    // readback's separators (ADR 1948) — and on this document, whose two orders coincide, which
    // §14.8.2.5.1 says they *should*, it is the same characters in the same order.
    // A page where it is not is `pdf-model`'s `the_logical_order_reorders_what_the_stream_showed`,
    // because five corpus pages disagree about order and none of them on purpose.
    //
    // Asserted rather than tolerated: this fixture *is* tagged and its tree does reach the drag,
    // so an `Answer::None` here would be §14.7 having stopped being read rather than a document
    // that states no order — and a match arm accepting both is where that regression would go to
    // be ignored.
    let Answer::LogicalSelection(logical) = viewer.query(Query::LogicalSelection) else {
        panic!("this document is tagged and the tree reaches the whole drag");
    };
    let mut ours: Vec<char> = logical.chars().filter(|c| !c.is_whitespace()).collect();
    let mut theirs: Vec<char> = selection
        .text
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    ours.sort_unstable();
    theirs.sort_unstable();
    assert_eq!(ours, theirs, "the same characters, whatever the order");
}

/// A press on text that lies over an annotation still anchors a selection.
///
/// **The defect `viewer-core/tests/selection_census.rs` found on its first run** (ADR 0421), and
/// it was in the loop no gate touches: `Command::Pointer` sets §12.5.5's appearance state before
/// it decides where the press landed, and changing that state calls `Open::stale`, which throws
/// the interpretation away. The anchor was then taken from an interpretation that no longer
/// existed, so a press over any annotation stating a down appearance produced *no* selection at
/// all and the drag from it selected nothing. 44 corpus documents, 78 of 1017 dragged words.
///
/// `annotation-tx.pdf` is the smallest witness: one text widget over the two words the page draws,
/// and the drag's endpoints are `pdftotext`'s in `selection_census.rs`. Here they are the
/// document's own — the widget's `/Rect` is `[47 704 199 726]` and the page shows "tx annotation"
/// at 718.72 in default user space, both read out of the file — which is trap 12a's rule with the
/// strongest source it admits.
#[test]
fn a_press_over_an_annotation_still_anchors_a_selection() {
    let Some(bytes) = corpus_bytes("annotation-tx.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    serve(&mut viewer, &request(&events).clone());
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    // The page's own text: "tx annotation", drawn at y 718.72 in default user space, inside the
    // widget whose `/Rect` covers 704 to 726. A point on that line, from the file rather than
    // from the viewer.
    let device = |x: f32, y: f32| {
        (
            geometry.origin.0 + x * geometry.scale,
            geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
        )
    };
    let start = device(30.0, 724.0);
    let end = device(95.0, 724.0);
    for (at, action) in [
        (start, PointerAction::Pressed),
        (end, PointerAction::Dragged),
        (end, PointerAction::Released),
    ] {
        viewer
            .handle(Command::Pointer { at, action })
            .for_each(drop);
    }
    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("the drag across the line selected nothing at all — the defect under test");
    };
    assert!(
        selection.text.contains("annotation"),
        "the drag selected {:?}",
        selection.text
    );
}

/// §12.5.1's tab key: the focus walks the page's annotations, and on past them (ADR 9440).
///
/// > Interactive PDF processors may permit the user to navigate through the annotations on a page
/// > by using the keyboard (in particular, the tab key).
///
/// The clause names a key this crate does not have, so what crosses is the *direction*; the order
/// is the document's (Table 31's `/Tabs`, `pdf_model::tab_order`) and what follows a page is this
/// crate's choice. What is asserted here is the part `pdf-model`'s own fixture cannot see: that the focus
/// is state the viewer keeps, that moving it is a change to the *viewport* and not to the page —
/// a focus ring is chrome the host draws — and that a document with no annotations is unmoved.
#[test]
fn the_tab_key_walks_the_pages_annotations() {
    let Some(bytes) = corpus_bytes("160F-2019.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    // A tab with nothing focused takes the first annotation, and it is a viewport change rather
    // than a render: nothing about the page's own marks moved.
    let events: Vec<_> = viewer.handle(Command::Focused(FocusMove::Next)).collect();
    assert!(
        events.iter().any(|event| matches!(event, Event::Damage(_))),
        "a focus ring is chrome, so the viewport changed: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "and the page did not have to be drawn again: {events:?}"
    );

    // Walking forward and back returns to where it started, whatever the order is — the property
    // that holds for all five of Table 31's values and needs none of them named.
    let steps = 5;
    for _ in 0..steps {
        viewer
            .handle(Command::Focused(FocusMove::Next))
            .for_each(drop);
    }
    for _ in 0..steps {
        viewer
            .handle(Command::Focused(FocusMove::Previous))
            .for_each(drop);
    }
    let after = viewer.handle(Command::Focused(FocusMove::Next)).count();
    assert!(
        after > 0,
        "the walk came back to a position the next tab can move off"
    );

    // And where it is on the screen, which is what a host draws a ring from. Device pixels of
    // the viewport, like every other shape this crate answers with — a host that computed them
    // from a `/Rect` itself would be re-deriving the origin, the magnification and the y flip,
    // which is the arithmetic ADR 0118 is about.
    let Answer::Focus { quad, .. } = viewer.query(Query::Focus) else {
        panic!("something is focused, and it has a /Rect");
    };
    for corner in quad.as_chunks::<2>().0 {
        assert!(
            (0.0..=800.0).contains(&corner[0]) && (0.0..=1000.0).contains(&corner[1]),
            "{quad:?} is off an 800x1000 viewport"
        );
    }
    assert!(quad[1] < quad[7], "y grows downward on a screen: {quad:?}");

    // And clearing it is a move like any other, which a press outside every annotation already
    // does — so a host binding Escape to it needs no second message.
    viewer
        .handle(Command::Focused(FocusMove::None))
        .for_each(drop);
    assert_eq!(
        viewer.handle(Command::Focused(FocusMove::None)).count(),
        0,
        "clearing a cleared focus changed nothing, so it said nothing"
    );
    assert!(
        matches!(viewer.query(Query::Focus), Answer::None),
        "and nothing focused is nothing to draw a ring round"
    );
}

/// §14.8.2.5 answers nothing when there is nothing selected, on any document.
#[test]
fn the_logical_order_of_no_selection_is_no_answer() {
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);
    assert!(matches!(
        viewer.query(Query::LogicalSelection),
        Answer::None
    ));

    // And a viewer with no document at all, which is the answer every other query gives.
    let empty = Viewer::new(800, 1000, 1.0);
    assert!(matches!(empty.query(Query::LogicalSelection), Answer::None));
}

#[test]
fn selecting_everything_is_the_readback_and_clearing_it_is_nothing() {
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("everything is selected");
    };
    let Answer::Reports(_) = viewer.query(Query::Reports) else {
        panic!("this page draws completely");
    };
    // The document's title, as this page reads back: §9.3's spacing heuristics put a space
    // inside "Black" on this page, which is the text gate's own subject and not this test's.
    assert!(
        selection.text.contains("Compensation"),
        "{:?}",
        &selection.text[..120.min(selection.text.len())]
    );
    assert!(
        selection.quads.len() > 10,
        "one shape per run of a line, not one per glyph: {}",
        selection.quads.len()
    );

    viewer
        .handle(Command::Select(Selection::None))
        .for_each(drop);
    assert!(matches!(viewer.query(Query::Selection), Answer::None));
}

/// `Query::TextAt` answers over the page's text and not beside it, which is the whole of what a
/// host's text cursor rests on (ADR 2856).
///
/// The point is taken from the document's own selection rather than from the code under test —
/// trap 12a's rule — and checked along the middle of the first run of a line, because a run is
/// merged across the gaps between words and its centre alone could be one of them. The corner of
/// the viewport is nowhere near a glyph, and neither is the point a link's mirror would be.
/// `basicapi.pdf`, as the link test beside it, because its first page draws lines of text.
#[test]
fn the_text_under_a_point_is_where_the_selection_draws_it() {
    let Some(bytes) = corpus_bytes("basicapi.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("everything is selected");
    };
    let run = *selection.quads.first().expect("the first page draws text");
    viewer
        .handle(Command::Select(Selection::None))
        .for_each(drop);

    // Halfway between the run's baseline and its top, at steps along it.
    let along = |fraction: f32| {
        let (start, end) = (
            (f32::midpoint(run[0], run[6]), f32::midpoint(run[1], run[7])),
            (f32::midpoint(run[2], run[4]), f32::midpoint(run[3], run[5])),
        );
        (
            start.0 + (end.0 - start.0) * fraction,
            start.1 + (end.1 - start.1) * fraction,
        )
    };
    let over = (1..20u8)
        .map(|step| along(f32::from(step) / 20.0))
        .filter(|&point| matches!(viewer.query(Query::TextAt(point)), Answer::OverText(true)))
        .count();
    assert!(over > 10, "most of a run of a line is glyphs: {over} of 19");
    assert!(
        matches!(
            viewer.query(Query::TextAt((1.0, 1.0))),
            Answer::OverText(false)
        ),
        "the corner of the viewport is no glyph"
    );
}

#[test]
fn turning_the_page_forgets_what_was_selected() {
    // The selection is a range of *this page's* readback, so carrying it across a page turn
    // would leave it pointing into text that is no longer there.
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);
    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    assert!(matches!(
        viewer.query(Query::Selection),
        Answer::Selected(_)
    ));
    viewer
        .handle(Command::GoTo(PageTarget::Next))
        .for_each(drop);
    assert!(matches!(viewer.query(Query::Selection), Answer::None));
}

#[test]
fn a_field_is_typed_into_undone_and_redone() {
    // §12.7.4's value, changed by a person rather than by the file or by an action. The document
    // is never touched — `CLAUDE.md`'s rule 1 — so what happens is an entry in a log beside it,
    // and undo is that log's cursor moving rather than an inverse being applied.
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));

    // A field of this form, by the fully qualified name §12.7.4.2 gives it.
    let field = "Text1";
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: field.into(),
            value: Entered::Text("Ada Lovelace".to_owned()),
        }))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{events:?}"
    );
    // The page has to be interpreted again, because a value is ink — **and asked for again**,
    // even though the page and the resolution have not changed. A scheduler that compared only
    // those two would have left the old picture on the screen; `Open::revision` is what says the
    // display list is a different one.
    let after = request(&events).clone();
    assert!(
        !std::sync::Arc::ptr_eq(&first.list, &after.list),
        "an edited value is a page that has to be drawn again"
    );
    assert_eq!((after.page, after.target), (first.page, first.target));
    assert_ne!(after.token, first.token);
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(true)));

    let events: Vec<_> = viewer.handle(Command::Undo).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: false, .. })),
        "{events:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));

    let events: Vec<_> = viewer.handle(Command::Redo).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{events:?}"
    );

    // And an undo past the beginning, or a redo past the end, changes nothing, and says so to the
    // window that keeps the edits (ADR 10167).
    viewer.handle(Command::Undo).for_each(drop);
    let quiet: Vec<_> = viewer.handle(Command::Undo).collect();
    let nothing = |said: &[Event]| matches!(said, [Event::PassedNoEdit { .. }]);
    assert!(nothing(&quiet), "{quiet:?}");
    viewer.handle(Command::Redo).for_each(drop);
    let quiet: Vec<_> = viewer.handle(Command::Redo).collect();
    assert!(nothing(&quiet), "{quiet:?}");
}

/// A save writes what the log holds, so nothing is unsaved until the next edit.
///
/// **The mark stayed on for as long as the document stayed open**, until `doc/todo/01`'s fifth
/// sweep found `ViewState::additions` — "what a host asks to know whether there is anything to
/// save" — called by nothing, and the host answering that question from its own log's length
/// instead. §7.5.6's update writes every edit before the cursor; what is unsaved is therefore
/// the *distance* between the cursor and the last save, and an undo back to it is clean again.
#[test]
fn a_save_takes_the_unsaved_mark_off_and_an_edit_puts_it_back() {
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: "Text1".into(),
            value: Entered::Text("Ada Lovelace".to_owned()),
        }))
        .for_each(drop);
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(true)));

    let events: Vec<_> = viewer.handle(Command::Save).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Saved { .. })),
        "{events:?}"
    );
    // Handed over is not on disk: the mark stays until the host says the bytes are written
    // (ADR 8415).
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Dirty { .. })),
        "{events:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(true)));
    let on_disk = written(&events);
    let events: Vec<_> = viewer.handle(on_disk).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: false, .. })),
        "the host's word says so, or a host has nothing to take its mark off with: {events:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));

    // A second save has nothing to announce, and an undo across the saved point is a change to
    // the file again — the cursor's *distance* from the save is what unsaved means.
    let mut quiet: Vec<_> = viewer.handle(Command::Save).collect();
    let on_disk = written(&quiet);
    quiet.extend(viewer.handle(on_disk));
    assert!(
        !quiet
            .iter()
            .any(|event| matches!(event, Event::Dirty { .. })),
        "{quiet:?}"
    );
    let events: Vec<_> = viewer.handle(Command::Undo).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{events:?}"
    );
}

/// Where the caret goes, in the pixels a host draws it in.
///
/// **The standard states no caret** — §12.5.6.11's caret *annotation* is a different object, and
/// nothing in ISO 32000-2 describes a text cursor at all — so what this pins is the relation that
/// makes one mean anything to a person: it stands where the next character will be drawn, which
/// §12.7.4.3's layout is what knows. The host keeps the point it clicked and an offset into the
/// value, exactly as ADR 0201 has it keep the point and not the text; everything else is derived
/// here, because a host deriving it would be re-deriving the magnification, the centring and the
/// y flip. ADR 0211.
#[test]
fn a_caret_says_where_the_next_character_goes() {
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // This form's first widget, `[48.54, 727.93, 198.54, 749.93]` in default user space — the
    // same one `a_click_finds_the_field_it_landed_on` presses, written from the document.
    let rect = [48.54_f32, 727.93, 198.54, 749.93];
    let at = (
        geometry.origin.0 + 120.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 738.0) * geometry.scale,
    );
    let caret = |viewer: &Viewer, offset: usize| match viewer.query(Query::Caret { at, offset }) {
        Answer::Caret { from, to } => Some((from, to)),
        _ => None,
    };

    // An empty field still has a caret: it is where the first character will land, and a person
    // clicking into an untouched field is shown exactly that.
    let (from, to) = caret(&viewer, 0).expect("an empty text field has somewhere to type");
    assert!(
        (from.0 - to.0).abs() < 0.001,
        "a caret is a vertical segment on an unturned page: {from:?} {to:?}"
    );
    assert!(
        from.1 > to.1,
        "the descent end is below the ascent end in a raster's downward y: {from:?} {to:?}"
    );
    // Inside the widget it belongs to, mapped through the same geometry the host draws with.
    let left = geometry.origin.0 + rect[0] * geometry.scale;
    let right = geometry.origin.0 + rect[2] * geometry.scale;
    let top = geometry.origin.1 + (geometry.page.height - rect[3]) * geometry.scale;
    let bottom = geometry.origin.1 + (geometry.page.height - rect[1]) * geometry.scale;
    assert!(
        (left..=right).contains(&from.0) && (top..=bottom).contains(&from.1),
        "the caret is inside the widget: {from:?} in {left}..{right} by {top}..{bottom}"
    );
    let empty = from;

    // Typed into, the caret after the value has moved along the line and not off it.
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: "Text1".into(),
            value: Entered::Text("Ada".to_owned()),
        }))
        .for_each(drop);
    let (start, _) = caret(&viewer, 0).expect("the field still has a caret");
    let (end, _) = caret(&viewer, 3).expect("and one at the end of what was typed");
    assert!(
        (start.0 - empty.0).abs() < 0.001 && (start.1 - empty.1).abs() < 0.001,
        "the caret before the first character has not moved: {start:?} against {empty:?}"
    );
    assert!(
        end.0 > start.0 && end.0 < right,
        "three characters along the line and still in the box: {end:?}"
    );
    assert!(
        (end.1 - start.1).abs() < 0.001,
        "and on the same line: {start:?} {end:?}"
    );

    // An offset past the end of the value is the end of the value rather than an error: a host
    // whose caret outlived §12.7.5.3's truncation of what it typed asks a question with no answer
    // otherwise.
    let (clamped, _) = caret(&viewer, 4096).expect("an offset past the end still answers");
    assert!(
        (clamped.0 - end.0).abs() < 0.001,
        "clamped to the end of the value: {clamped:?} against {end:?}"
    );

    // And a point on no field has no caret, which is the answer a host uses to decide the
    // keyboard is back on the page.
    assert!(
        matches!(
            viewer.query(Query::Caret {
                at: (2.0, 2.0),
                offset: 0
            }),
            Answer::None
        ),
        "nothing to type into at the corner of the page"
    );
}

/// A point turned into an offset, and the shapes over what lies between two of them.
///
/// **`Query::Caret`'s inverse and the third question beside it**, in the device pixels a host
/// works in. The standard states none of this — no cursor, no click that places one, no selection
/// inside a value — so what is pinned is the relation the pair has to each other: an offset gives
/// a place through `Query::Caret`, and that place gives the offset back through `Query::Offset`.
/// A host that can do that round trip can put the caret where the click was, which is the whole
/// of what a person means by clicking into a word. ADR 0225.
#[test]
fn a_point_inside_a_value_names_the_byte_it_is_nearest() {
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // The same widget the caret test presses: `[48.54, 727.93, 198.54, 749.93]`, from the file.
    let at = (
        geometry.origin.0 + 120.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 738.0) * geometry.scale,
    );
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: "Text1".into(),
            value: Entered::Text("Ada Lovelace".to_owned()),
        }))
        .for_each(drop);

    let caret = |viewer: &Viewer, offset: usize| match viewer.query(Query::Caret { at, offset }) {
        Answer::Caret { from, to } => (from, to),
        other => panic!("the field has a caret at {offset}: {other:?}"),
    };
    let offset =
        |viewer: &Viewer, point: (f32, f32)| match viewer.query(Query::Offset { at, point }) {
            Answer::Offset(offset) => offset,
            other => panic!("a point in the field names an offset: {other:?}"),
        };

    // The round trip, at every byte of the value.
    for want in 0..="Ada Lovelace".len() {
        let (from, to) = caret(&viewer, want);
        let middle = (from.0, f32::midpoint(from.1, to.1));
        assert_eq!(
            offset(&viewer, middle),
            want,
            "the caret at {want} is at {middle:?}, and that point names {want} again"
        );
    }

    // A point past the end of the value names the end rather than refusing — the choice ADR 0225
    // records, and what a host needs from a press it has already decided is a press into a field.
    let (end, _) = caret(&viewer, "Ada Lovelace".len());
    assert_eq!(offset(&viewer, (end.0 + 40.0, end.1)), "Ada Lovelace".len());
    // And the *field-naming* point is what says which field: a point outside every widget, asked
    // about with `at` naming this one, is still measured inside this value. That is what makes a
    // drag out of the widget's rectangle keep selecting inside it.
    assert_eq!(offset(&viewer, (2.0, 2.0)), 0);
    // While a point that names no widget at all has no offset, which is how a host decides the
    // keyboard belongs to the page.
    assert!(matches!(
        viewer.query(Query::Offset {
            at: (2.0, 2.0),
            point: (2.0, 2.0)
        }),
        Answer::None
    ));

    // The shapes over a range, in the same device pixels: one line, so one shape, and it runs
    // from the caret at one end to the caret at the other.
    let Answer::FieldSelection(quads) = viewer.query(Query::FieldSelection {
        at,
        from: 4,
        to: 12,
    }) else {
        panic!("a range of the value has shapes");
    };
    assert_eq!(quads.len(), 1, "one line of a single-line field: {quads:?}");
    let (start, _) = caret(&viewer, 4);
    let (finish, _) = caret(&viewer, 12);
    let (left, right) = (quads[0][0].min(quads[0][2]), quads[0][0].max(quads[0][2]));
    assert!(
        (left - start.0).abs() < 0.01 && (right - finish.0).abs() < 0.01,
        "the shape runs between the two carets: {:?} against {start:?} and {finish:?}",
        quads[0]
    );
    // Two equal offsets are a caret rather than a selection, and a caret is drawn by the host as
    // a line: no shapes come back for it.
    let Answer::FieldSelection(none) = viewer.query(Query::FieldSelection { at, from: 3, to: 3 })
    else {
        panic!("an empty range still answers");
    };
    assert!(none.is_empty(), "{none:?}");
}

/// §8.11.4.3's Table 99 `/ListMode`, which is the one entry of that table whose answer depends
/// on the window rather than on the file.
///
/// > A name specifying which optional content groups in the Order array shall be displayed to
/// > the user. Valid values shall be: AllPages Display all groups in the Order array.
/// > VisiblePages Display only those groups in the Order array that are referenced by one or
/// > more visible pages.
///
/// This window shows one page at a time, so "one or more visible pages" is the page it is
/// showing — the same derivation §12.6.3's `/PV` and `/PO` take (ADR 0164).
///
/// `visibility_expressions.pdf` is the only corpus document that states the entry, on a scan of
/// every uncompressed `/ListMode` in all 974. It states `VisiblePages`, and its one page reaches
/// all three of its groups through the `/VE` of five membership dictionaries — so what this
/// pins is the direction that costs a person something: **a filter that is applied must not
/// empty a panel the document meant to fill.**
#[test]
fn a_visible_pages_list_mode_keeps_the_groups_the_page_reaches() {
    let Some(bytes) = corpus_bytes("visibility_expressions.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        panic!("this document states an /Order");
    };
    let names: Vec<&str> = layers
        .iter()
        .filter_map(|layer| match layer {
            viewer_core::Layer::Group { name, .. } => name.as_deref(),
            viewer_core::Layer::Collection { .. } => None,
        })
        .collect();
    assert_eq!(names, vec!["A", "B", "C"]);
}

/// Table 99's `/Locked` reaches a host, and the switch it forbids does nothing.
///
/// ISO 32000-2 §8.11.4.3, of a locked group:
///
/// > The state of a locked group cannot be changed through the user interface of an interactive
/// > PDF processor.
///
/// §8.11's ledger row claims a panel "throws the switch through `Command::SetGroup` — with Table
/// 99's `/Locked` refusing the change", and **that claim was held by nothing on this side of the
/// boundary**. `pdf_model::view`'s `a_locked_group_refuses_a_panel_and_not_an_action` pins
/// `ViewState::set_group`; `viewer-ui`'s `a_layer_switch_throws_unless_the_document_locked_it`
/// hand-builds the `locked` flag of the rows it draws. So a `Layer` that dropped `/Locked` on the
/// way out of the document would have failed neither, and the calibration says so rather than the
/// reading: with `OptionalContent::is_locked` planted to answer `false`, every test in
/// `viewer-core`, `viewer-ui` and `viewer-ffi` passed.
///
/// The two halves are the two directions the claim can go wrong in — the flag a host is told, and
/// the command the core refuses — and the fixture is hand-built because the entry is rare rather
/// than absent. `examples/oc_usage_census` counts it, over every corpus this tree holds and naming
/// each: **none** of the 964 documents that open in `doc/pdf.js`, **none** of `doc/corpora`'s 273
/// and **none** of `corpus-cache/openpreserve`'s 264, against **9** of the 65 703 that open in the
/// `SafeDocs` `CC-MAIN-2021-31` crawl. In each of the five of those nine that also present an
/// `/Order`, this reader refuses the switch on exactly the groups the array names and accepts it on
/// their neighbours.
#[test]
fn a_locked_group_reaches_a_host_and_its_switch_is_refused() {
    let mut viewer = Viewer::new(200, 100, 1.0);
    // The lock is the reader's to obey at four levels and `off` by default (ADR 4008); this is
    // the level at which a host is told it and the core refuses the switch.
    let policy = viewer_core::RestrictionPolicy::default().with(
        pdf_model::restriction::Operation::SwitchLockedLayer,
        RestrictionLevel::On,
    );
    viewer
        .handle(Command::Restrict(viewer_core::RestrictionScope::Window(
            policy,
        )))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_groups_one_locked().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);

    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        panic!("the document states an /Order over both its groups");
    };
    let read = |layers: &[viewer_core::Layer]| -> Vec<(String, bool, bool)> {
        layers
            .iter()
            .map(|layer| match layer {
                viewer_core::Layer::Group {
                    name, on, locked, ..
                } => (name.clone().unwrap_or_default(), *on, *locked),
                viewer_core::Layer::Collection { .. } => panic!("neither entry is a collection"),
            })
            .collect()
    };
    assert_eq!(
        read(&layers),
        vec![
            ("bolted".to_owned(), true, true),
            ("free".to_owned(), true, false),
        ],
        "the /Locked array names the first group and only the first"
    );
    let group = |layers: &[viewer_core::Layer], index: usize| match &layers[index] {
        viewer_core::Layer::Group { group, .. } => *group,
        viewer_core::Layer::Collection { .. } => panic!("neither entry is a collection"),
    };

    viewer
        .handle(Command::SetGroup {
            group: group(&layers, 0),
            on: false,
        })
        .for_each(drop);
    viewer
        .handle(Command::SetGroup {
            group: group(&layers, 1),
            on: false,
        })
        .for_each(drop);

    let Answer::Layers(after) = viewer.query(Query::Layers) else {
        panic!("the layers are still there");
    };
    assert_eq!(
        read(&after),
        vec![
            ("bolted".to_owned(), true, true),
            ("free".to_owned(), false, false),
        ],
        "the locked group keeps the state the configuration gave it; the other one turns off"
    );
}

/// One page and two optional content groups, of which `/Locked` names the first.
///
/// Both start on — Table 99 makes `/BaseState` default to `ON` — so the only thing that can move
/// either is the switch the test throws.
fn two_groups_one_locked() -> Vec<u8> {
    let content = "/oc1 BDC 1 0 0 rg 0 0 100 100 re f EMC /oc2 BDC 0 0 1 rg 100 0 100 100 re f EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R 6 0 R] \
         /D << /Order [5 0 R 6 0 R] /Locked [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
         /Resources << /Properties << /oc1 5 0 R /oc2 6 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (bolted) >>\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (free) >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// What a drag selects over text on an optional-content layer that is off: nothing of it.
///
/// The specification says nothing about selection, so this is ADR 7125's choice, and the reason
/// for it is §8.11.3.1's — the section's marks are gone from the screen, and a highlight over
/// blank paper that copies words nobody can see would offer the reader text that is not on the
/// page. The codes stay in the text layer (ADR 5557, for the redaction), and each says it was
/// hidden. §9.3.6's rendering mode 3 is the case that must not be caught with it: invisible text
/// is shown content, the OCR layer under a scan, and it still selects. Switching the layer on
/// through `Command::SetGroup` makes the section's words selectable like any other.
#[test]
fn a_drag_selects_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on() {
    let mut viewer = Viewer::new(600, 200, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: text_beside_a_layer_that_is_off().into(),
            password: None,
            fragment: None,
        })
        .collect();
    serve(&mut viewer, &request(&events).clone());
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let device = |x: f32, y: f32| {
        (
            geometry.origin.0 + x * geometry.scale,
            geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
        )
    };
    let drag = |viewer: &mut Viewer, from: (f32, f32), to: (f32, f32)| -> String {
        for (at, action) in [
            (device(from.0, from.1), PointerAction::Pressed),
            (device(to.0, to.1), PointerAction::Dragged),
            (device(to.0, to.1), PointerAction::Released),
        ] {
            viewer
                .handle(Command::Pointer { at, action })
                .for_each(drop);
        }
        match viewer.query(Query::Selection) {
            Answer::Selected(selection) => selection.text.into_owned(),
            _ => String::new(),
        }
    };

    // The line: `Left` at x 20, the hidden `Secret` at 200, `Right` at 400, baseline 100.
    let across = drag(&mut viewer, (10.0, 108.0), (590.0, 108.0));
    assert!(
        across.contains("Left") && across.contains("Right"),
        "the text either side of the hidden section selects: {across:?}"
    );
    assert!(
        !across.contains("Secret"),
        "and nothing of the section itself: {across:?}"
    );
    let over = drag(&mut viewer, (205.0, 108.0), (270.0, 108.0));
    assert!(
        !over.contains("Sec") && !over.contains("ret"),
        "a drag over the hidden word alone selects none of it: {over:?}"
    );
    // Mode 3, baseline 40: drawn as nothing, and selected.
    let invisible = drag(&mut viewer, (10.0, 48.0), (150.0, 48.0));
    assert!(
        invisible.contains("Under"),
        "rendering mode 3's invisible text still selects: {invisible:?}"
    );

    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        panic!("the document states an /Order over its group");
    };
    let group = match layers.first() {
        Some(viewer_core::Layer::Group { group, on, .. }) => {
            assert!(!on, "the configuration starts the group off");
            *group
        }
        other => panic!("the one entry is a group: {other:?}"),
    };
    let events: Vec<Event> = viewer
        .handle(Command::SetGroup { group, on: true })
        .collect();
    if events
        .iter()
        .any(|event| matches!(event, Event::NeedsRender(_)))
    {
        serve(&mut viewer, &request(&events).clone());
    }
    let shown = drag(&mut viewer, (10.0, 108.0), (590.0, 108.0));
    assert!(
        shown.contains("Left") && shown.contains("Secret") && shown.contains("Right"),
        "with the layer on, its words select like any other: {shown:?}"
    );
}

/// What a screen reader reads of text on an optional-content layer that is off: nothing of it.
///
/// ADR 7149's choice, which §8.11.3.1 permits — "[a]n interactive PDF processor may choose whether
/// to use the document's current state of optional content groups" for its other features — and
/// which §14.9.4 points to in asking replacement text for "what a person would see when viewing
/// the content". The caret's lines of an untagged page (`PageStructure::drawn`) and an element's
/// name and lines on a tagged one leave the section out, a `/Alt` inside the section with it;
/// mode 3's invisible text stays, and turning the group on through `Command::SetGroup` reads the
/// section like any other text.
#[test]
fn a_screen_reader_reads_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on() {
    let open = open_600_by_200;
    let read = |viewer: &Viewer| -> (String, Vec<String>) {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        let mut names = String::new();
        let mut lines = Vec::new();
        for page in pages {
            for node in &page.nodes {
                names.push_str(&node.name);
                names.push('|');
                lines.extend(node.lines.iter().map(|line| line.text.clone()));
            }
            if let Some(drawn) = &page.drawn {
                lines.extend(drawn.lines.iter().map(|line| line.text.clone()));
            }
        }
        (names, lines)
    };
    let switch_on = switch_the_one_group_on;

    // Untagged: the page's drawn text is what a screen reader moves a caret through.
    let mut untagged = open(text_beside_a_layer_that_is_off());
    let (_, lines) = read(&untagged);
    let all = lines.join("\n");
    assert!(
        all.contains("Left") && all.contains("Right") && all.contains("Under"),
        "the shown text and mode 3's are read: {lines:?}"
    );
    assert!(!all.contains("Secret"), "the hidden word is not: {lines:?}");
    switch_on(&mut untagged);
    let (_, lines) = read(&untagged);
    assert!(
        lines.join("\n").contains("Secret"),
        "with the layer on, its word is read: {lines:?}"
    );

    // Tagged: one paragraph whose content holds the hidden section, and a `/Alt` inside it.
    let mut tagged = open(a_paragraph_around_a_layer_that_is_off());
    let (names, lines) = read(&tagged);
    assert!(
        names.contains("Left") && names.contains("Right"),
        "the paragraph's shown words are its name: {names:?}"
    );
    assert!(
        !names.contains("Secret") && !names.contains("hush"),
        "neither the hidden word nor the /Alt inside its section is spoken: {names:?}"
    );
    let all = lines.join("\n");
    assert!(
        all.contains("Left") && all.contains("Right") && !all.contains("Secret"),
        "the paragraph's caret lines leave the hidden word out: {lines:?}"
    );
    switch_on(&mut tagged);
    let (names, _) = read(&tagged);
    assert!(
        names.contains("hush"),
        "with the layer on, the section's /Alt is spoken: {names:?}"
    );
}

/// A 600 by 200 viewer with `bytes` open and its first page served.
fn open_600_by_200(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(600, 200, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    serve(&mut viewer, &request(&events).clone());
    viewer
}

/// Turns on, through `Command::SetGroup`, the one group a document's `/Order` lists and its
/// default configuration starts off, and serves the page it draws again.
fn switch_the_one_group_on(viewer: &mut Viewer) {
    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        panic!("the document states an /Order over its group");
    };
    let Some(viewer_core::Layer::Group {
        group, on: false, ..
    }) = layers.first()
    else {
        panic!("the one entry is a group the configuration starts off: {layers:?}");
    };
    let events: Vec<Event> = viewer
        .handle(Command::SetGroup {
            group: *group,
            on: true,
        })
        .collect();
    if events
        .iter()
        .any(|event| matches!(event, Event::NeedsRender(_)))
    {
        serve(viewer, &request(&events).clone());
    }
}

/// A structure element optional content hides entirely is not in the accessibility tree, and
/// turning its layer on brings it back (ADR 7189).
///
/// §8.11.3.1 lets an interactive processor "choose whether to use the document's current state of
/// optional content groups" for its other features, and ADR 7149 reads the current state for a
/// screen reader; an element nothing of which is shown would otherwise be announced by its `/T` or
/// `/Alt` over content a sighted reader is not given. A `Figure` with no text, a titled `Sect` and
/// the `P` inside it are withheld together; a `P` that opened shown and hides one word stays, named
/// by its shown word, as ADR 7149 already had it.
#[test]
fn a_structure_element_a_layer_hides_entirely_is_left_out_until_the_layer_is_on() {
    let nodes = |viewer: &Viewer| -> Vec<(Option<usize>, String, String)> {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        pages
            .iter()
            .flat_map(|page| page.nodes.iter())
            // Trimmed: a name read from the readback starts with the line break before its line.
            .map(|node| (node.parent, node.role.clone(), node.name.trim().to_owned()))
            .collect()
    };
    let mut viewer = open_600_by_200(a_section_whose_parts_a_layer_hides());
    let off = nodes(&viewer);
    let names: Vec<&str> = off.iter().map(|(_, _, name)| name.as_str()).collect();
    assert_eq!(
        names,
        ["Chapter", "Shown", "Half"],
        "the outer Sect, its shown P and the partly hidden P: {off:?}"
    );
    assert_eq!(
        off.iter().map(|(parent, _, _)| *parent).collect::<Vec<_>>(),
        [None, Some(0), Some(0)],
        "both kept paragraphs hang from the section: {off:?}"
    );
    switch_the_one_group_on(&mut viewer);
    let on = nodes(&viewer);
    let names: Vec<&str> = on
        .iter()
        .take(5)
        .map(|(_, _, name)| name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Chapter", "Shown", "A hidden map", "Hidden part", "Secret"],
        "with the layer on, every element is back: {on:?}"
    );
    assert!(
        on.get(5)
            .is_some_and(|(_, _, name)| name.contains("Half") && name.contains("Gone")),
        "and the partly hidden P reads whole: {on:?}"
    );
}

/// A tagged page: a `Sect` titled `Chapter` holding a `P` of `Shown`; a `Figure` with `/Alt (A
/// hidden map)` whose sequence fills a rectangle inside a section on a group the default
/// configuration turns off; a `Sect` titled `Hidden part` whose `P` of `Secret` is inside such a
/// section; and a `P` whose sequence opens shown with `Half` and holds `Gone` inside one.
fn a_section_whose_parts_a_layer_hides() -> Vec<u8> {
    let content = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (Shown) Tj ET EMC \
                   /OC /oc1 BDC /Figure <</MCID 1>> BDC 0 0 1 rg 300 120 80 60 re f EMC EMC \
                   /OC /oc1 BDC /P <</MCID 2>> BDC BT /F1 24 Tf 20 100 Td (Secret) Tj ET EMC EMC \
                   /P <</MCID 3>> BDC BT /F1 24 Tf 20 50 Td (Half) Tj ET \
                   /OC /oc1 BDC BT /F1 24 Tf 120 50 Td (Gone) Tj ET EMC EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> >> \
         /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (parts) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Sect /T (Chapter) /P 7 0 R /Pg 3 0 R \
         /K [9 0 R 10 0 R 11 0 R 13 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /Figure /Alt (A hidden map) /P 8 0 R /Pg 3 0 R \
         /K [1] >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /Sect /T (Hidden part) /P 8 0 R /Pg 3 0 R \
         /K [12 0 R] >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K [2] >>\nendobj\n\
         13 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [3] >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// What a layer hides inside a form or behind an object reference leaves the accessibility tree
/// too, and comes back with the layer (ADR 7213).
///
/// Table 93 skips a form whose `/OC` is off "as if there were no Do operator to invoke it", and
/// §8.11.3.1 skips a `Do` inside a hidden section the same way, so nothing such a form holds is
/// interpreted; §8.11.3.3 hides an annotation whose group is off. The page states each skipped
/// object, and an element whose content is a sequence there (§14.7.5.2's `/Stm`) or the object
/// itself (§14.7.5.3's `/Obj`) is withheld by ADR 7189's rule.
#[test]
fn what_a_layer_hides_in_a_form_or_behind_an_object_reference_is_left_out_until_the_layer_is_on() {
    let nodes = |viewer: &Viewer| -> Vec<(Option<usize>, String, String)> {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        pages
            .iter()
            .flat_map(|page| page.nodes.iter())
            .map(|node| (node.parent, node.role.clone(), node.name.trim().to_owned()))
            .collect()
    };
    let mut viewer = open_600_by_200(objects_a_layer_hides());
    let off = nodes(&viewer);
    let names: Vec<&str> = off.iter().map(|(_, _, name)| name.as_str()).collect();
    assert_eq!(
        names,
        ["Chapter", "Shown"],
        "the form's sequence, the hidden form and the hidden annotation are withheld: {off:?}"
    );
    switch_the_one_group_on(&mut viewer);
    let on = nodes(&viewer);
    let names: Vec<&str> = on.iter().map(|(_, _, name)| name.as_str()).collect();
    assert_eq!(
        names,
        ["Chapter", "Shown", "Inner", "An object", "A note"],
        "with the layer on, every element is back: {on:?}"
    );
}

/// What a layer hides two forms down, and a sequence in a skipped form whose `/K` states no
/// `/Stm`, leave the accessibility tree too, and come back with the layer (ADR 7286).
///
/// Table 93 skips the whole of a form drawn inside a hidden section, so what it invokes is not
/// drawn through it; its bytes still name the form it invokes (§7.8.3) and the identifiers its
/// sequences carry (§14.6.2), and §14.7.5.3 lets a structure element name a form "directly or
/// indirectly referenced by a page description". An element whose Table 357 `/Stm` names the inner
/// form, and one whose bare `/MCID` breaks §14.7.5.2's `shall` where the one stream carrying it is
/// the skipped form, are both withheld.
#[test]
fn what_a_layer_hides_two_forms_down_or_without_a_stm_is_left_out_until_the_layer_is_on() {
    let names = |viewer: &Viewer| -> Vec<String> {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        pages
            .iter()
            .flat_map(|page| page.nodes.iter())
            .map(|node| node.name.trim().to_owned())
            .collect()
    };
    let mut viewer = open_600_by_200(sequences_a_skipped_form_holds());
    assert_eq!(
        names(&viewer),
        ["Chapter", "Shown"],
        "the inner form's sequence and the bare identifier are withheld"
    );
    switch_the_one_group_on(&mut viewer);
    assert_eq!(
        names(&viewer),
        ["Chapter", "Shown", "Deep", "Bare"],
        "with the layer on, both are back"
    );
}

/// What a hidden annotation's appearance stream invokes leaves the accessibility tree too, and
/// comes back with the layer (ADR 7349).
///
/// §12.5.5 makes an appearance stream a form `XObject`, so Table 93 skips one whose own `/OC` is off
/// "as if there were no Do operator to invoke it", and §8.11.3.3 makes an annotation whose group is
/// off not visible at all; either way what the appearance invokes is not drawn through it. Its
/// bytes still name the forms it invokes (§7.8.3), and §14.7.5.3 lets a structure element name an
/// `XObject` "directly or indirectly referenced by a page description or an annotation", so an
/// element whose Table 357 `/Stm` names such a form is withheld by either route.
#[test]
fn what_a_hidden_appearance_invokes_is_left_out_until_the_layer_is_on() {
    let names = |viewer: &Viewer| -> Vec<String> {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        pages
            .iter()
            .flat_map(|page| page.nodes.iter())
            .map(|node| node.name.trim().to_owned())
            .collect()
    };
    let mut viewer = open_600_by_200(forms_a_hidden_appearance_invokes());
    assert_eq!(
        names(&viewer),
        ["Chapter", "Shown"],
        "both forms the hidden appearances invoke are withheld"
    );
    switch_the_one_group_on(&mut viewer);
    assert_eq!(
        names(&viewer),
        ["Chapter", "Shown", "Inner", "Other"],
        "with the layer on, both are back"
    );
}

/// A tagged page: a `Sect` titled `Chapter` holding a `P` of `Shown` on the page; a `Square`
/// annotation whose `/OC` names a group the default configuration turns off, its appearance
/// invoking the form `/Inner` (a sequence of `Inner`); a `Square` annotation stating no `/OC`, whose
/// appearance stream names that group and invokes the form `/Other` (a sequence of `Other`); and a
/// `P` naming each of those sequences by `/Stm`.
fn forms_a_hidden_appearance_invokes() -> Vec<u8> {
    let content = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (Shown) Tj ET EMC";
    let inner = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Inner) Tj ET EMC";
    let other = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 50 Td (Other) Tj ET EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> >> /Annots [12 0 R 14 0 R] \
         /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (parts) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Sect /T (Chapter) /P 7 0 R /Pg 3 0 R \
         /K [9 0 R 10 0 R 11 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R \
         /K << /Type /MCR /Stm 16 0 R /MCID 0 >> >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R \
         /K << /Type /MCR /Stm 17 0 R /MCID 0 >> >>\nendobj\n\
         12 0 obj\n<< /Type /Annot /Subtype /Square /Rect [0 0 600 200] /OC 5 0 R /P 3 0 R \
         /AP << /N 13 0 R >> >>\nendobj\n\
         13 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] \
         /Resources << /XObject << /Inner 16 0 R >> >> /Length 9 >>\n\
         stream\n/Inner Do\nendstream\nendobj\n\
         14 0 obj\n<< /Type /Annot /Subtype /Square /Rect [0 0 600 200] /P 3 0 R \
         /AP << /N 15 0 R >> >>\nendobj\n\
         15 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] /OC 5 0 R \
         /Resources << /XObject << /Other 17 0 R >> >> /Length 9 >>\n\
         stream\n/Other Do\nendstream\nendobj\n\
         16 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] \
         /Resources << /Font << /F1 6 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream\nendobj\n\
         17 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] \
         /Resources << /Font << /F1 6 0 R >> >> /Length {} >>\nstream\n{other}\nendstream\nendobj\n",
        content.len(),
        inner.len(),
        other.len()
    );
    assemble(&body)
}

/// A tagged page: a `Sect` titled `Chapter` holding a `P` of `Shown` on the page; the form `/Outer`
/// drawn inside a section on a group the default configuration turns off, holding a sequence of
/// `Bare` (`/MCID 5`) and invoking the form `/Inner`, which holds a sequence of `Deep`; a `P` whose
/// marked-content reference names that sequence by `/Stm` (titled `Two down`), and a `P` whose `/K`
/// is the bare `5` (titled `No Stm`).
fn sequences_a_skipped_form_holds() -> Vec<u8> {
    let content = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (Shown) Tj ET EMC \
                   /OC /oc1 BDC /Outer Do EMC";
    let outer = "/P <</MCID 5>> BDC BT /F1 24 Tf 20 50 Td (Bare) Tj ET EMC /Inner Do";
    let inner = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Deep) Tj ET EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> \
         /XObject << /Outer 12 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (parts) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Sect /T (Chapter) /P 7 0 R /Pg 3 0 R \
         /K [9 0 R 10 0 R 11 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /P /T (Two down) /P 8 0 R /Pg 3 0 R \
         /K << /Type /MCR /Stm 13 0 R /MCID 0 >> >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /P /T (No Stm) /P 8 0 R /Pg 3 0 R /K [5] >>\nendobj\n\
         12 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] \
         /Resources << /Font << /F1 6 0 R >> /XObject << /Inner 13 0 R >> >> /Length {} >>\n\
         stream\n{outer}\nendstream\nendobj\n\
         13 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] \
         /Resources << /Font << /F1 6 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream\nendobj\n",
        content.len(),
        outer.len(),
        inner.len()
    );
    assemble(&body)
}

/// A tagged page: a `Sect` titled `Chapter` holding a `P` of `Shown` on the page; a `P` titled
/// `Inside a form` whose marked-content reference names a sequence of `Inner` inside the form
/// `/Fm1`, drawn inside a section on a group the default configuration turns off; a `Figure` with
/// `/Alt (An object)` whose object reference names the form `/Fm2`, whose own `/OC` is that group;
/// and an `Annot` with `/Alt (A note)` naming a `Square` annotation whose `/OC` is that group.
fn objects_a_layer_hides() -> Vec<u8> {
    let content = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (Shown) Tj ET EMC \
                   /OC /oc1 BDC /Fm1 Do EMC q 1 0 0 1 300 100 cm /Fm2 Do Q";
    let inner = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Inner) Tj ET EMC";
    let square = "0 0 1 rg 0 0 50 50 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> \
         /XObject << /Fm1 13 0 R /Fm2 14 0 R >> >> /Annots [15 0 R] /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (parts) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Sect /T (Chapter) /P 7 0 R /Pg 3 0 R \
         /K [9 0 R 10 0 R 11 0 R 12 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /P /T (Inside a form) /P 8 0 R /Pg 3 0 R \
         /K << /Type /MCR /Stm 13 0 R /MCID 0 >> >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /Figure /Alt (An object) /P 8 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 14 0 R >> >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /Annot /Alt (A note) /P 8 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 15 0 R >> >>\nendobj\n\
         13 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] /StructParents 1 \
         /Resources << /Font << /F1 6 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream\nendobj\n\
         14 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /OC 5 0 R \
         /StructParent 2 /Length {} >>\nstream\n{square}\nendstream\nendobj\n\
         15 0 obj\n<< /Type /Annot /Subtype /Square /Rect [500 20 560 80] /OC 5 0 R \
         /StructParent 3 /P 3 0 R /AP << /N 16 0 R >> >>\nendobj\n\
         16 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 60 60] /Length {} >>\nstream\n\
         {square}\nendstream\nendobj\n",
        content.len(),
        inner.len(),
        square.len(),
        square.len()
    );
    assemble(&body)
}

/// A tagged page of one `P` whose single marked-content sequence holds `Left`, then a section on
/// a group the default configuration turns off holding `Secret` inside a `Span` with `/Alt
/// (hush)`, then `Right`.
fn a_paragraph_around_a_layer_that_is_off() -> Vec<u8> {
    let content = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Left) Tj ET \
                   /OC /oc1 BDC /Span <</Alt (hush)>> BDC \
                   BT /F1 24 Tf 70 100 Td (Secret) Tj ET EMC EMC \
                   BT /F1 24 Tf 145 100 Td (Right) Tj ET EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> >> \
         /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (secret) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K [0] >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// One line of Helvetica across a 600 by 200 page whose middle word is on a group the default
/// configuration turns off, and one line of rendering mode 3 below it.
fn text_beside_a_layer_that_is_off() -> Vec<u8> {
    let content = "BT /F1 24 Tf 20 100 Td (Left) Tj ET \
                   /OC /oc1 BDC BT /F1 24 Tf 200 100 Td (Secret) Tj ET EMC \
                   BT /F1 24 Tf 400 100 Td (Right) Tj ET \
                   BT /F1 24 Tf 3 Tr 20 40 Td (Under) Tj ET";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (secret) >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// §12.5.5's appearances belong to every annotation, not only to a link.
///
/// > An annotation may define as many as three separate appearances:
/// >
/// > - The normal appearance shall be used when the annotation is not interacting with the user.
/// >   This appearance is also used for printing the annotation.
/// > - The rollover appearance shall be used when the user moves the cursor into the annotation's
/// >   active area without pressing the mouse button.
/// > - The down appearance shall be used when the mouse button is pressed or held down within the
/// >   annotation's active area.
///
/// `pdf_model` answers that for every subtype, including §12.5.6.19's `/H` highlighting mode
/// whose default is `I` (ADR 0123) — and this crate takes the annotation under the pointer from
/// `annotation_at` rather than `link::at`, which returns a `/Subtype /Link` and nothing else, so
/// that the one entry that is a *widget's* can be reached by a host, and so can a rollover on
/// anything else (ADR 0177).
///
/// The observable is the display list: an appearance that changed is a page interpreted again.
#[test]
fn a_press_on_a_widget_draws_the_page_again() {
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // This form's first widget, `[48.54, 727.93, 198.54, 749.93]` in default user space — the
    // same one `a_click_finds_the_field_it_landed_on` addresses, and no link is anywhere near it.
    let on_widget = (
        geometry.origin.0 + 120.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 738.0) * geometry.scale,
    );
    assert!(
        matches!(viewer.query(Query::LinkAt(on_widget)), Answer::Link(false)),
        "the point is a widget and not a link, which is the whole of the case"
    );
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_widget,
            action: PointerAction::Pressed,
        })
        .collect();
    let pressed = request(&events).clone();
    assert!(
        !std::sync::Arc::ptr_eq(&first.list, &pressed.list),
        "a press inside a widget's active area shows Table 170's down appearance"
    );

    // And a release puts it back: the button is up, so §12.5.5's rollover applies, and this
    // widget states no `/R` — so the picture is the normal one again.
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_widget,
            action: PointerAction::Released,
        })
        .collect();
    let released = request(&events).clone();
    assert!(!std::sync::Arc::ptr_eq(&pressed.list, &released.list));

    // Nothing is under the corner of the page, and a pointer over nothing draws nothing again.
    let quiet: Vec<_> = viewer
        .handle(Command::Pointer {
            at: (2.0, 2.0),
            action: PointerAction::Moved,
        })
        .collect();
    assert!(
        !quiet
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "{quiet:?}"
    );
}

/// A move between a press and its release keeps §12.5.5's down appearance while the pointer is
/// still inside the annotation the press went down on.
///
/// > - The down appearance shall be used when the mouse button is pressed or held down within the
/// >   annotation's active area.
///
/// GTK's motion controller reports a `Moved` right after every press, and the down appearance
/// used to be dropped by it before the release (ADR 1370). The named wrong answer is a page drawn
/// again on that move, which is what a change of appearance costs.
#[test]
fn a_move_while_the_button_is_held_keeps_the_down_appearance() {
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // The first widget of `a_press_on_a_widget_draws_the_page_again`.
    let on_widget = (
        geometry.origin.0 + 120.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 738.0) * geometry.scale,
    );
    let redrawn = |events: &[Event]| {
        events
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_)))
    };
    let pressed: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_widget,
            action: PointerAction::Pressed,
        })
        .collect();
    assert!(redrawn(&pressed), "the press shows the down appearance");
    let moved: Vec<_> = viewer
        .handle(Command::Pointer {
            at: (on_widget.0 + 1.0, on_widget.1),
            action: PointerAction::Moved,
        })
        .collect();
    assert!(
        !redrawn(&moved),
        "a move inside the pressed widget keeps the down appearance: {moved:?}"
    );
    // Held and moved off the widget: the pointer is no longer within its active area, so the
    // down appearance ends; and it is not a rollover either, because the button is down.
    let off: Vec<_> = viewer
        .handle(Command::Pointer {
            at: (2.0, 2.0),
            action: PointerAction::Moved,
        })
        .collect();
    assert!(
        redrawn(&off),
        "leaving the widget with the button held draws the normal appearance"
    );
    let back: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_widget,
            action: PointerAction::Moved,
        })
        .collect();
    assert!(
        redrawn(&back),
        "coming back with the button still held shows it again"
    );
}

/// A push button whose down appearance carries its own caption, and whose `/A` turns the page.
///
/// The normal appearance says "Go" and the down appearance "Pressed", so the page's readback under
/// the press is not the readback the press was anchored in — which is the whole of the case.
fn a_button_with_a_captioned_down_appearance() -> Vec<u8> {
    let normal = "0 0 1 rg 0 0 120 40 re f BT /F1 14 Tf 30 14 Td (Go) Tj ET";
    let down = "1 0 0 rg 0 0 120 40 re f BT /F1 14 Tf 20 14 Td (Pressed) Tj ET";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (go) \
         /Rect [40 80 160 120] /P 3 0 R /AP << /N 6 0 R /D 7 0 R >> \
         /A << /S /GoTo /D [4 0 R /Fit] >> >>\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 120 40] \
         /Resources << /Font << /F1 8 0 R >> >> /Length {} >>\nstream\n{normal}\nendstream\nendobj\n\
         7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 120 40] \
         /Resources << /Font << /F1 8 0 R >> >> /Length {} >>\nstream\n{down}\nendstream\nendobj\n\
         8 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
        normal.len(),
        down.len()
    );
    assemble(&body)
}

/// A drag that has not left the button the press went down on is still that press, and its
/// release performs the button's `/A`.
///
/// GTK's drag gesture reports a `Dragged` at the press's own point with every press. The press
/// anchored the selection in the page drawn with the normal appearance, the drag read an offset in
/// the page drawn with the down one, and the two named different characters — so the click became
/// a selection of part of "Pressed" and §12.5.1's activation was withheld (ADR 1370).
#[test]
fn a_drag_inside_a_pressed_button_is_still_a_click() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: a_button_with_a_captioned_down_appearance().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    let on_button = (
        geometry.origin.0 + 100.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 100.0) * geometry.scale,
    );
    let mut turned = false;
    for action in [
        PointerAction::Moved,
        PointerAction::Pressed,
        PointerAction::Dragged,
        PointerAction::Moved,
        PointerAction::Released,
    ] {
        let events: Vec<_> = viewer
            .handle(Command::Pointer {
                at: on_button,
                action,
            })
            .collect();
        turned |= events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. }));
        if action == PointerAction::Dragged {
            assert!(
                !matches!(
                    viewer.query(Query::Selection),
                    Answer::Selected(ref selected) if !selected.text.is_empty()
                ),
                "a drag inside the pressed button selects nothing"
            );
        }
    }
    assert!(turned, "the release performed the button's /A");
}

/// Two push buttons side by side, each stating a rollover appearance of its own.
///
/// The left one is at `[20 80 90 120]` and the right one at `[110 80 180 120]`; each has `/N`, `/R`
/// and `/D`, so every one of §12.5.5's three appearances is a change a display list can show.
fn two_buttons_with_rollovers() -> Vec<u8> {
    let normal = "0 0 1 rg 0 0 70 40 re f";
    let rollover = "0 1 0 rg 0 0 70 40 re f";
    let down = "1 0 0 rg 0 0 70 40 re f";
    let form = |object: usize, content: &str| {
        format!(
            "{object} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 70 40] /Length {} >>\n\
             stream\n{content}\nendstream\nendobj\n",
            content.len()
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>\n\
         endobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (left) \
         /Rect [20 80 90 120] /P 3 0 R /AP << /N 6 0 R /R 7 0 R /D 8 0 R >> >>\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (right) \
         /Rect [110 80 180 120] /P 3 0 R /AP << /N 6 0 R /R 7 0 R /D 8 0 R >> >>\nendobj\n\
         {}{}{}",
        form(6, normal),
        form(7, rollover),
        form(8, down),
    );
    assemble(&body)
}

/// §12.5.5's rollover is shown only with the button **up**:
///
/// > - The rollover appearance shall be used when the user moves the cursor into the annotation's
/// >   active area without pressing the mouse button.
///
/// So a press on nothing followed by a move onto an annotation shows no rollover, and neither does
/// a press on one button held and moved onto the other; the release is what makes the cursor's
/// presence a rollover again. The observable is the display list, for
/// `a_move_while_the_button_is_held_keeps_the_down_appearance`'s reason, and the control is the
/// same move with the button up, which does draw the page again.
#[test]
fn a_move_with_the_button_down_shows_no_rollover() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_buttons_with_rollovers().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    let at = |x: f32, y: f32| {
        (
            geometry.origin.0 + x * geometry.scale,
            geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
        )
    };
    let (nothing, left, right) = (at(100.0, 20.0), at(55.0, 100.0), at(145.0, 100.0));
    let mut send = |at: (f32, f32), action: PointerAction| -> bool {
        viewer
            .handle(Command::Pointer { at, action })
            .any(|event| matches!(event, Event::NeedsRender(_)))
    };

    // The control: with the button up, entering a button shows its rollover.
    assert!(send(left, PointerAction::Moved), "the rollover, button up");
    assert!(
        send(nothing, PointerAction::Moved),
        "and leaving it, the normal"
    );

    // Pressed on nothing, moved onto a button: the button is pressed, so no rollover.
    assert!(!send(nothing, PointerAction::Pressed), "a press on nothing");
    assert!(
        !send(left, PointerAction::Moved),
        "a move onto a button with the button down shows no rollover"
    );
    // Released over it: the button is up and the cursor is inside, which is the rollover.
    assert!(
        send(left, PointerAction::Released),
        "the release over the button is its rollover"
    );

    // Pressed on the left button, held and moved onto the right: neither the left one's down
    // appearance (the pointer is not within it) nor the right one's rollover (the button is down).
    assert!(send(left, PointerAction::Pressed), "the left one's down");
    assert!(
        send(right, PointerAction::Moved),
        "leaving the left button ends its down appearance"
    );
    assert!(
        !send(at(150.0, 105.0), PointerAction::Moved),
        "moving within the right button with the button down still shows nothing of it"
    );
    assert!(
        send(right, PointerAction::Released),
        "the release over the right button is its rollover"
    );

    // The same with the host's other name for a move with the button down: a drag off the pressed
    // button ends its down appearance, and a drag over the other shows nothing of it.
    assert!(send(left, PointerAction::Pressed), "the left one's down");
    assert!(
        send(right, PointerAction::Dragged),
        "a drag off the left button ends its down appearance"
    );
    assert!(
        !send(at(150.0, 105.0), PointerAction::Dragged),
        "a drag within the right button shows nothing of it"
    );
    assert!(
        send(left, PointerAction::Dragged),
        "a drag back onto the pressed button shows its down appearance again"
    );
    assert!(
        send(left, PointerAction::Released),
        "and the release there is its rollover"
    );
}

#[test]
fn a_click_finds_the_field_it_landed_on() {
    // What a host asks before it can send an edit: §12.5.2 puts a widget's rectangle in default
    // user space and §12.7.4.2 gives its field a name, and this is the two together from a point
    // in a window.
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // This form's first widget, `[48.54, 727.93, 198.54, 749.93]` in default user space.
    let at = (
        geometry.origin.0 + 120.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 738.0) * geometry.scale,
    );
    let Answer::Field { name, value } = viewer.query(Query::FieldAt(at)) else {
        panic!("a field is there");
    };
    assert_eq!(name.qualified, "Text1");
    // An empty text field answers with an empty string rather than with nothing: `None` is
    // reserved for a field whose value is not text at all, and a host deciding where to send the
    // keyboard needs those to be two answers. 147 of the corpus's first-page widgets are this.
    assert_eq!(value.as_ref().map(|shown| shown.text.as_str()), Some(""));
    // And Table 231 bit 14 is clear on it, so the string above *is* the field's characters and a
    // host may write it back — ADR 0247's third amendment, from the answering side.
    assert_eq!(value.map(|shown| shown.obscured), Some(false));
    // This form states no `/TU`, so §14.9.3's alternative is absent and the name a user
    // interface shows is the field's own — which is the case the clause's "if present" covers.
    assert_eq!(name.alternative, None);
    assert_eq!(name.shown(), "Text1");
    // And nothing is at the very corner of the page.
    assert!(matches!(
        viewer.query(Query::FieldAt((2.0, 2.0))),
        Answer::None
    ));
}

/// §12.7's whole form on a page, as a host that draws it in native controls needs it.
///
/// **The sixth chrome population, and the one the chrome audit found missing.** Five already
/// crossed as data — §12.3.3's outline, §8.11.4.3's layers, §7.11.4's files, §12.3.5's collection,
/// §12.5.6.14's popups — and a form field did not, so a native host could draw everything else in
/// a `QTreeView` or an `NSPopover` and then had to take its fields as pixels off the raster.
/// `Query::FieldAt` answers for one *point*, which is what a click has; this answers for the page,
/// which is what a host placing controls has. ADR 0235.
///
/// `issue17492.pdf` is the fixture because its first page states one of nearly every control
/// §12.7.5 defines: two text fields with Table 232's `/MaxLen`, an editable combo box, a
/// non-editable one, a multi-select list box with Table 234's export/label pairs, four check boxes
/// and a §12.7.5.2.4 radio set of four widgets under one field.
/// Every field on a page whose form states no Table 199 `/F` displays its own characters, which is
/// what `Query::Fields` answers beside them (ADR 1604).
#[test]
fn a_field_stating_no_format_displays_its_characters() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has a form");
    };
    assert!(fields.iter().any(|field| field.value.is_some()));
    for field in &fields {
        assert_eq!(
            field.displayed.as_deref(),
            field.value.as_ref().map(|shown| shown.text.as_str()),
            "{}",
            field.name.qualified
        );
    }
}

#[test]
fn a_page_states_its_whole_form_as_controls_a_host_can_build() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has a form");
    };
    assert_eq!(fields.len(), 12, "{:?}", named(&fields));

    // §12.7.5.3, with Table 232's `/MaxLen` and §14.9.3's `/TU` beside it.
    let first = &fields[0];
    assert_eq!(first.name.qualified, "firstName");
    assert_eq!(first.partial(), "firstName");
    assert_eq!(first.name.shown(), "First name");
    let shown = first.value.as_ref().expect("a text field states a value");
    assert_eq!(shown.text, "Lucía");
    assert!(!first.read_only && !first.required);
    let Control::Text(text) = &first.control else {
        panic!("{:?}", first.control)
    };
    assert_eq!(text.max_len, Some(40));
    assert!(!text.multiline && !text.password && text.comb.is_none());

    // §12.7.5.4, both of Table 233's forms: an editable combo box and a multi-select list box
    // whose `/Opt` states export/label pairs.
    let Some(country) = find(&fields, "country") else {
        panic!("{:?}", named(&fields))
    };
    let Control::Choice(combo) = &country.control else {
        panic!("{:?}", country.control)
    };
    assert!(combo.combo && combo.editable && !combo.multi_select);
    assert_eq!(combo.options.len(), 28);
    assert_eq!(combo.options[26].label, "Spain");
    assert_eq!(
        combo.selected,
        vec![26],
        "§12.7.5.4: `/V` names the item, and it is the twenty-seventh"
    );

    let Some(databases) = find(&fields, "databases") else {
        panic!("{:?}", named(&fields))
    };
    let Control::Choice(list) = &databases.control else {
        panic!("{:?}", databases.control)
    };
    assert!(!list.combo && list.multi_select);
    assert_eq!(list.options[0].label, "Oracle");
    assert_eq!(
        list.options[0].export.as_deref(),
        Some("oracle"),
        "Table 234's pair: \"the option's export value and the text that shall be displayed\""
    );
    assert!(
        list.selected.is_empty(),
        "the field states no `/V`, and \"the default value of V is null\""
    );

    // §12.7.5.2.4: one field, four widgets, a state name apiece, and one of them on.
    let Some(education) = find(&fields, "educationLevel") else {
        panic!("{:?}", named(&fields))
    };
    assert_eq!(
        education.control,
        Control::RadioButton {
            on: true,
            no_toggle_to_off: true,
            in_unison: false,
        }
    );
    assert_eq!(education.widgets.len(), 4);
    let states: Vec<&str> = education
        .widgets
        .iter()
        .filter_map(|widget| widget.on_state.as_deref())
        .collect();
    assert_eq!(
        states,
        [
            "highSchool",
            "associateDegree",
            "bachelorDegree",
            "masterDegree"
        ]
    );
    let on: Vec<bool> = education.widgets.iter().map(|widget| widget.on).collect();
    assert_eq!(on, [false, false, true, false], "the third is checked");

    // The quadrilaterals are in the viewport's device pixels, like every other shape this crate
    // hands over — checked against the one question that already took a point: a click inside a
    // widget's quad finds that widget's field.
    let Some(java) = find(&fields, "javaScript") else {
        panic!("{:?}", named(&fields))
    };
    let quad = java.widgets[0].quad;
    let centre = (
        f32::midpoint(quad[0], quad[4]),
        f32::midpoint(quad[1], quad[5]),
    );
    let Answer::Field { name, .. } = viewer.query(Query::FieldAt(centre)) else {
        panic!("the middle of a widget's quadrilateral is that widget");
    };
    assert_eq!(name.qualified, "javaScript");
}

/// §12.7.5.3's Table 231 bit 14, from the answering side: a value that is not the value says so.
///
/// > If set, the field is intended for entering a secure password that should not be echoed
/// > visibly to the screen. Characters typed from the keyboard shall instead be echoed in some
/// > unreadable form, such as asterisks or bullet characters.
///
/// **The corpus has exactly one of these** — `issue19389.pdf`, 1 widget over 974 documents, which
/// `examples/field_flag_census` counts — so this boundary says that its value is the echo rather
/// than the characters. Without that, a host obeying ADR 0201's read-the-value-back rule sends the
/// bullets as the field's next value on every keystroke (ADR 0247). The two answers that carry a
/// value both carry the flag, and this asserts them against each other on the one document that
/// has one.
#[test]
fn a_password_fields_value_says_that_it_is_not_the_fields_characters() {
    let Some(bytes) = corpus_bytes("issue19389.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("this form has fields on page one");
    };
    let secret = fields
        .iter()
        .find(|field| matches!(&field.control, Control::Text(text) if text.password))
        .expect("issue19389.pdf states Table 231 bit 14 on one widget");
    // A person has typed into it, so the value is theirs rather than the file's — which is the
    // case that matters, because it is the one a host would write back.
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: secret.name.qualified.clone(),
            value: Entered::Text("hunter2".to_owned()),
        }))
        .for_each(drop);

    let Answer::Fields(after) = viewer.query(Query::Fields) else {
        panic!("this form has fields on page one");
    };
    let secret = after
        .iter()
        .find(|field| field.name.qualified == secret.name.qualified)
        .expect("the field is still there");
    let shown = secret.value.as_ref().expect("a text field states a value");
    assert!(shown.obscured, "the flag did not cross with the value");
    assert_ne!(shown.text, "hunter2", "the characters crossed");
    assert_eq!(shown.text.chars().count(), 7, "one echo per character");

    // And `Query::FieldAt` answers the same way, because the two must not be learnable apart: a
    // host that read the exception off one question and missed it on the other would ship the bug
    // either way round.
    let widget = secret.widgets.first().expect("the field has a widget");
    let at = (
        f32::midpoint(widget.quad[0], widget.quad[4]),
        f32::midpoint(widget.quad[1], widget.quad[5]),
    );
    let Answer::Field { value, .. } = viewer.query(Query::FieldAt(at)) else {
        panic!("the widget is at its own centre");
    };
    let point = value.expect("a text field states a value");
    assert!(point.obscured);
    assert_eq!(point.text, shown.text);
}

/// And a host can now *check a box*, which it could not before (§12.7.5.2.3).
///
/// The demonstration this round owes. [`Edit::SetField`] takes a string, and for a check box the
/// only strings that mean anything are the names Table 170's appearance dictionary is keyed by —
/// the file's own invention, `/Yes` here and `/1`, `/On` or Table 230's positional `/0` elsewhere.
/// A host had no way to learn one. `FormWidget::on_state` is that name, and the page draws the
/// state it selects: two halves of one round, because either without the other is a host that
/// knows what to send and cannot see it work, or one that could see it and cannot know.
#[test]
fn a_host_can_check_a_box_with_the_name_the_page_gave_it() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let before = request(&events).clone();

    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has a form");
    };
    let Some(field) = find(&fields, "typeScript") else {
        panic!("{:?}", named(&fields))
    };
    assert_eq!(field.control, Control::CheckBox { on: false });
    let state = field.widgets[0]
        .on_state
        .clone()
        .expect("§12.7.5.2.3 keys the appearance dictionary by state, and this box states one");
    assert_eq!(state, "Yes");

    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: field.name.qualified.clone(),
            value: Entered::Text(state),
        }))
        .collect();
    let after = request(&events).clone();
    assert!(
        !std::sync::Arc::ptr_eq(&before.list, &after.list),
        "a checked box is a page drawn again"
    );

    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page still has a form");
    };
    let Some(field) = find(&fields, "typeScript") else {
        panic!("{:?}", named(&fields))
    };
    assert_eq!(field.control, Control::CheckBox { on: true });
    assert!(field.widgets[0].on);

    // And the state's own appearance stream is what the page now draws, which is the half of
    // §12.7.5.2.3 nothing obeyed until this round: this widget's `/AP /N` states `Yes` and no
    // `Off` at all, so the on state adds a stream where the off state has none.
    //
    // **The display list and not the ink**, deliberately: the tick is `(5)` in ZapfDingbats and
    // whether this machine has a face for it is trap 8's question rather than the clause's.
    // `pdf-model`'s `checking_a_box_draws_the_state_the_new_value_names` is where the pixels are
    // asserted, on fixtures built to make the mark visible whatever is installed.
    let cleared: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: "typeScript".into(),
            // §12.7.5.2.3 names the off state and §12.7.5.2.4 gives it as the default.
            value: Entered::Text("Off".to_owned()),
        }))
        .collect();
    let off = request(&cleared);
    assert_eq!(
        after.list.commands().len(),
        before.list.commands().len() + 1,
        "the checked box draws one thing the unchecked one does not"
    );
    assert_eq!(
        off.list.commands().len(),
        before.list.commands().len(),
        "and unchecking it takes that thing away again"
    );
}

/// §12.7.5.4's list box, several items at once, saved and read back (Table 233 bit 22).
///
/// **A message shape every host's list box rests on**: [`Query::Fields`] answers a list box's
/// selection as several items and `Edit::SetField` carries several back, because the bit permits
/// several and a host given one string can only ask its toolkit for single selection:
///
/// > (PDF 1.4) If set, more than one of the field's option items may be selected simultaneously;
/// > if clear, at most one item shall be selected.
///
/// `issue17492.pdf`'s `databases` is one of the corpus's **4** widgets that set it, over 4
/// documents. Its `/Opt` is Table 234's two-element form throughout, so the export values and the
/// labels are different strings and §12.7.5.4 decides which reach `/V`: of a two-element `/Opt`
/// entry it is the second element. ADR 0248.
#[test]
fn a_host_can_select_several_items_of_a_list_box_and_save_them() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let _events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();

    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has a form");
    };
    let Some(field) = find(&fields, "databases") else {
        panic!("{:?}", named(&fields))
    };
    let Control::Choice(choice) = &field.control else {
        panic!("{:?}", field.control)
    };
    assert!(choice.multi_select, "Table 233 bit 22");
    assert!(!choice.combo, "bit 18 clear: a list box");
    let labels: Vec<&str> = choice
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(labels, ["Oracle", "SQL Server", "DB2", " PostgreSQL"]);

    let _events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: field.name.qualified.clone(),
            value: Entered::Chosen(vec![2, 0]),
        }))
        .collect();

    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page still has a form");
    };
    let Some(field) = find(&fields, "databases") else {
        panic!("{:?}", named(&fields))
    };
    let Control::Choice(choice) = &field.control else {
        panic!("{:?}", field.control)
    };
    assert_eq!(
        choice.selected,
        vec![0, 2],
        "ascending, whatever order they were clicked in"
    );

    // And §7.5.6's update says the same thing to a reader that has never seen this session.
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    let mut again = Viewer::new(800, 1000, 1.0);
    let _events: Vec<_> = again
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let Answer::Fields(fields) = again.query(Query::Fields) else {
        panic!("the saved document has a form");
    };
    let Some(field) = find(&fields, "databases") else {
        panic!("{:?}", named(&fields))
    };
    let Control::Choice(choice) = &field.control else {
        panic!("{:?}", field.control)
    };
    assert_eq!(
        choice.selected,
        vec![0, 2],
        "the selection survives the file it was written into"
    );
}

/// The field of that fully qualified name, where the page states one.
fn find<'a>(
    fields: &'a [viewer_core::FormField],
    name: &str,
) -> Option<&'a viewer_core::FormField> {
    fields.iter().find(|field| field.name.qualified == name)
}

/// Every field's qualified name, for a failure that has to say what was there instead.
fn named(fields: &[viewer_core::FormField]) -> Vec<String> {
    fields
        .iter()
        .map(|field| field.name.qualified.to_string())
        .collect()
}

/// §14.9.3's alternative field name, which a user interface is told to show in place of the real
/// one.
///
/// > An alternative name may be specified for an interactive form field (see 12.7, "Forms")
/// > which, if present, shall be used in place of the actual field name when an interactive PDF
/// > processor identifies the field in a user-interface. This alternative name, if provided,
/// > shall be specified using the TU entry of the field dictionary.
///
/// A `shall` addressed to a processor with a user interface, which this is. What makes the clause
/// reachable is the *answer*: one string cannot carry both a field's identity and its label, so a
/// host would have nothing to obey the clause with. ADR 0167.
///
/// `issue17492.pdf`'s first widget is §12.5.6.19's merged dictionary — field and annotation in
/// one — stating `/T (firstName)` and a `/TU` in UTF-16BE, which is also §7.9.2.2's other
/// encoding taken through the same path.
#[test]
fn a_field_states_the_name_a_user_interface_is_to_show() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // The middle of `/Rect [165.7 673.9 315.7 688.1]`, taken from the document rather than from
    // the code under test — trap 12a's rule.
    let at = (
        geometry.origin.0 + 240.7 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 681.0) * geometry.scale,
    );
    let Answer::Field { name, .. } = viewer.query(Query::FieldAt(at)) else {
        panic!("a field is there");
    };
    assert_eq!(
        name.qualified, "firstName",
        "the name that addresses the field is §12.7.4.2's, unchanged"
    );
    assert_eq!(
        name.shown(),
        "First name",
        "and the name shown to a person is Table 226's /TU"
    );
}

#[test]
fn a_saved_document_carries_the_edit_and_the_file_under_it() {
    // §7.5.6's incremental update, end to end from a keystroke: what a person typed comes back
    // out of the *saved* bytes, read by a viewer that has never seen the edit — and the original
    // file is still there underneath, which is the clause's whole point.
    let Some(bytes) = corpus_bytes("form_two_pages.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: "Text1".into(),
            value: Entered::Text("Ada Lovelace".to_owned()),
        }))
        .for_each(drop);

    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let saved = events
        .iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));
    assert!(
        saved.starts_with(&bytes),
        "§7.5.6 appends, leaving the original contents intact"
    );

    // §12.7.4.3's appearance stream is *written*, and this is what says so. Table 224's
    // `/NeedAppearances` is the alternative — a flag asking the next reader to do the work — and
    // a saved file that does not set it has nothing but the widget's own stream to show the
    // value with. Without this assertion the readback below passes either way, because this
    // program honours the flag it would have set.
    let written = pdf_syntax::Document::open(saved.clone()).expect("the saved file opens");
    let catalog = written.catalog().expect("a /Root");
    let form = written.get_key(&catalog, "AcroForm");
    let flag = form
        .as_dict()
        .map(|form| written.get_key(form, "NeedAppearances"));
    assert!(
        !matches!(flag, Some(pdf_syntax::Object::Boolean(true))),
        "every changed widget got its own appearance stream, so nothing is owed to the reader"
    );

    // A second viewer, which knows nothing of the edit, opens the saved bytes and draws the
    // value — which, with the flag unset above, it can only be reading out of the stream.
    let mut reader = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = reader
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: saved.into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "{events:?}"
    );
    let request = request(&events).clone();
    serve(&mut reader, &request);
    reader
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selection) = reader.query(Query::Selection) else {
        panic!("the reopened page has text on it");
    };
    assert!(
        selection.text.contains("Ada Lovelace"),
        "the saved value is drawn: {:?}",
        selection.text
    );
}

#[test]
fn a_search_finds_every_occurrence_and_hands_back_its_shapes() {
    // The text layer's third consumer, and the cheapest: selection built the geometry, and a
    // search is a range of the same readback turned into the same shapes.
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Found(found) = viewer.query(Query::Find("compensation")) else {
        panic!("a search always answers");
    };
    assert!(
        !found.is_empty(),
        "the document is a note about black point compensation"
    );
    // Case-insensitively: the page states it capitalised.
    let Answer::Found(exact) = viewer.query(Query::Find("Compensation")) else {
        panic!("a search always answers");
    };
    assert_eq!(exact.len(), found.len());

    for occurrence in &found {
        assert!(!occurrence.is_empty(), "each match has shapes");
        for quad in occurrence {
            for corner in quad.as_chunks::<2>().0 {
                assert!(
                    (0.0..=800.0).contains(&corner[0]) && (0.0..=1000.0).contains(&corner[1]),
                    "{quad:?} is off an 800x1000 viewport"
                );
            }
        }
    }

    // A string the page does not have, and the empty needle, both answer with nothing rather
    // than with everything.
    let Answer::Found(none) = viewer.query(Query::Find("zzzzz")) else {
        panic!("a search always answers");
    };
    assert_eq!(none, [] as [Vec<[f32; 8]>; 0]);
    let Answer::Found(none) = viewer.query(Query::Find("")) else {
        panic!("a search always answers");
    };
    assert_eq!(none, [] as [Vec<[f32; 8]>; 0]);
}

/// A question about the page on the screen does not walk the page tree.
///
/// `Pages::get` is a walk from the root, and on ISO 32000-2's thousandth page it is milliseconds.
/// A host asks for the geometry on every frame and hit-tests a link on every pointer move, so a
/// walk inside either is milliseconds *per mouse move* on a large document (ADR 0124).
///
/// Stated as a ratio against a walk this test performs itself, for the reason
/// `an_outline_resolves_against_the_page_tree_once` gives: the absolute number is the machine's
/// and the shape is the code's.
#[test]
fn a_query_about_the_page_on_the_screen_costs_less_than_finding_it() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/ISO_32000-2_sponsored_EC3.pdf");
    let bytes = std::fs::read(&path).expect("the specification is committed in doc/");
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let page = 900;
    viewer
        .handle(Command::GoTo(PageTarget::Index(page)))
        .for_each(drop);

    let document = pdf_syntax::Document::open(bytes).expect("it opens");
    let start = std::time::Instant::now();
    let found = pdf_model::Pages::new(&document).get(page);
    let one_walk = start.elapsed();
    assert!(found.is_some(), "the page is there to be found");

    let start = std::time::Instant::now();
    for _ in 0..10 {
        assert!(matches!(
            viewer.query(Query::PageGeometry(page)),
            Answer::Geometry(_)
        ));
        assert!(matches!(
            viewer.query(Query::LinkAt((400.0, 400.0))),
            Answer::Link(_)
        ));
    }
    let twenty_queries = start.elapsed();

    // **Twenty queries, against *one* walk.** The margin is what makes the assertion mean
    // something rather than merely hold: with the page kept, twenty queries are about an eighth
    // of a walk; with it looked up each time they are twenty walks, and the two are two orders of
    // magnitude apart. A bound anywhere between them says the same thing, and this one is the
    // easiest to state.
    assert!(
        twenty_queries < one_walk,
        "twenty queries took {twenty_queries:?} against {one_walk:?} for one walk of the tree"
    );
}

#[test]
fn a_tagged_page_answers_with_its_structure_and_an_untagged_one_says_so() {
    // §14.7's structure tree and §14.9's entries, as `pdf-model` reads them, reaching a consumer
    // (ADR 0134).
    let (mut viewer, events) = opened(800, 1000);
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    assert!(
        !nodes.is_empty(),
        "the specification's own PDF is tagged; §14.7 should have something to say about page one"
    );

    // Parent-first, which is what makes an index into this list a usable parent link: a node's
    // parent is always already there when a host reaches it.
    for (index, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent {
            assert!(parent < index, "node {index} names a later parent {parent}");
        }
    }

    // Something on the page has both a role and text, and the shapes for it are in the same
    // device pixels a selection is answered in — which is the property that lets a host draw a
    // focus ring without a second mapping.
    let named = nodes
        .iter()
        .find(|node| !node.name.trim().is_empty() && !node.quads.is_empty())
        .unwrap_or_else(|| panic!("no node carries text and a place: {nodes:?}"));
    assert!(!named.role.is_empty(), "{named:?}");
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page showing has a geometry");
    };
    for quad in &named.quads {
        for corner in quad.as_chunks::<2>().0 {
            assert!(
                corner[0] >= geometry.origin.0 - 1.0
                    && corner[0] <= geometry.origin.0 + geometry.page.width * geometry.scale + 1.0,
                "a node's quad is off the page: {quad:?} against {geometry:?}"
            );
        }
    }

    // And an untagged document answers with an empty list rather than failing. 885 of the
    // corpus's 974 are untagged, and "this page says nothing about its own structure" is an
    // answer §14.7 leaves a producer free to give.
    let Some(bytes) = corpus_bytes("basicapi.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut plain = Viewer::new(800, 1000, 1.0);
    plain
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    assert!(matches!(
        plain.query(Query::AccessibilityTree),
        Answer::Accessibility(pages) if pages.iter().all(|page| page.nodes.is_empty())
    ));
}

/// A page whose *page-tree node* has the lower object number still answers with its structure.
///
/// `pdf_model::Pages::indices` answers object → index and holds an entry for an intermediate
/// `/Pages` node as well as for each page, "answering with the first page beneath it" — so
/// inverting it by scanning for an index hands back whichever object number is lower, and where a
/// node's is lower than page one's the answer is a node rather than a page. Table 355's `/Pg`
/// comparisons then all failed and page one of ten of this project's own tagged documents — ISO
/// 14289-1 among them, which is PDF/UA — answered a screen reader with the silence an untagged
/// page gives. ADR 0342, found by `tests/accessibility_census.rs` on its first run.
///
/// The fixture is asserted to still *exhibit* the hazard before the answer is judged: a document
/// whose object numbers were renumbered would pass this test while testing nothing.
#[test]
fn page_one_answers_where_its_page_tree_node_has_the_lower_object_number() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN002-AF.pdf");
    let bytes = std::fs::read(&path).expect("the application note is in doc/");
    let document = pdf_syntax::Document::open(bytes.clone()).expect("the application note opens");
    let pages = pdf_model::Pages::new(&document);
    let page_one = pages.get(0).and_then(|page| page.id).expect("page one");
    let scanned = pages
        .indices()
        .into_iter()
        .find(|(_, index)| *index == 0)
        .map(|(object, _)| object);
    assert_ne!(
        scanned,
        Some(page_one),
        "the fixture no longer exhibits the hazard: nothing lower than page one answers for index 0"
    );

    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    assert!(
        !nodes.is_empty(),
        "page one of a tagged document answered with no structure at all"
    );
    assert!(
        nodes
            .iter()
            .any(|node| node.substituted && !node.name.trim().is_empty()),
        "the page's figure states §14.9.3's /Alt and it should be spoken: {nodes:?}"
    );
}

/// Every page of a large tagged document answers with its own elements, not the first page's.
///
/// **Two thirds of ISO 32000-2's 1023 pages answered with nothing**, and nothing said so: the
/// walk started at the structure tree root, gathered the *document's* elements until the bound on
/// one page's answer stopped it, and pruned to the page afterwards — so every page past the first
/// few pages' worth of elements got an empty list, which is the same answer an untagged page
/// gives. §14.7.5.4 states the route that has no such shape — the page's own `/StructParents` is
/// the key into the structural parent tree, and
///
/// > For a content stream containing marked-content sequences that are content items, the value
/// > shall be an array of indirect references to the sequences' parent structure elements.
///
/// so the page names its own elements and §14.7.2's Table 355 `/P` places them. ADR 0325.
///
/// The pages are sampled across the document rather than taken from the front, because the defect
/// was invisible at the front: pages 1 and 40 were right throughout. Each page's answer is also
/// required to differ from the page before's, which is what says these are *its* elements rather
/// than a tree handed out unchanged.
#[test]
fn every_page_of_a_large_tagged_document_answers_with_its_own_elements() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/ISO_32000-2_sponsored_EC3.pdf");
    let bytes = std::fs::read(&path).expect("the specification is in doc/");
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);

    let mut answers: Vec<(usize, Vec<String>)> = Vec::new();
    for page in [1_usize, 150, 400, 1022] {
        viewer
            .handle(Command::GoTo(PageTarget::Index(page)))
            .for_each(drop);
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        let nodes = on_one_page(pages);
        assert!(
            !nodes.is_empty(),
            "page {page} of a tagged document answered with no structure at all"
        );
        // Parent-first, which is what makes an index into the list a usable parent link — and
        // which a pruned walk could break where the whole-tree one did not.
        for (index, node) in nodes.iter().enumerate() {
            if let Some(parent) = node.parent {
                assert!(parent < index, "page {page}, node {index} names {parent}");
            }
        }
        assert!(
            nodes
                .iter()
                .any(|node| !node.name.trim().is_empty() && !node.quads.is_empty()),
            "page {page}: no element both speaks and has a place on the page"
        );
        answers.push((page, nodes.iter().map(|node| node.name.clone()).collect()));
    }
    for pair in answers.windows(2) {
        let ([before, after], ..) = (pair, ()) else {
            continue;
        };
        assert_ne!(
            before.1, after.1,
            "pages {} and {} answered with the same elements",
            before.0, after.0
        );
    }
}

/// §14.8.5.5's continuation crosses, and it points at the list this page's answer actually holds.
///
/// The fixture is the shape Table 382's two entries exist for — two `L` elements with other
/// content between them, the second stating `/ContinuedList true` and naming the first by Table
/// 355's `/ID` — with one element in front of them all that belongs to **page two**.
///
/// That first element is the point of the test rather than decoration. `pdf-model` resolves the
/// predecessor over the *whole* walk and `prune` then drops everything with nothing on this page,
/// so the index the resolution produced is not the index the answer uses; an answer that carried
/// the unpruned one would point a client at the paragraph instead of at the list, and every
/// assertion about §14.8.5.5 would still pass.
#[test]
fn a_continuing_list_names_the_earlier_one_by_its_place_in_this_pages_answer() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_two_lists().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    assert_eq!(
        nodes
            .iter()
            .map(|node| node.role.as_str())
            .collect::<Vec<_>>(),
        vec!["L", "P", "L"],
        "page two's element is not in page one's answer: {nodes:?}"
    );
    assert!(
        !nodes[0].continues_a_list && nodes[0].continued_from.is_none(),
        "the first list continues nothing: {:?}",
        nodes[0]
    );
    assert!(
        nodes[2].continues_a_list,
        "Table 382's /ContinuedList crosses: {:?}",
        nodes[2]
    );
    assert_eq!(
        nodes[2].continued_from,
        Some(0),
        "the list it names, at its place in *this* answer rather than in the walk: {nodes:?}"
    );
}

/// A two-page tagged document whose second `L` element carries the first on.
fn with_two_lists() -> Vec<u8> {
    use std::fmt::Write as _;
    let first = "BT /F1 12 Tf 10 60 Td\n\
         /L <</MCID 0>> BDC (one) Tj EMC\n\
         /P <</MCID 1>> BDC (and then) Tj EMC\n\
         /L <</MCID 2>> BDC (two) Tj EMC\nET\n";
    let second = "BT /F1 12 Tf 10 60 Td\n/P <</MCID 0>> BDC (elsewhere) Tj EMC\nET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R \
          /Resources << /Font << /F1 7 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 6 0 R \
          /Resources << /Font << /F1 7 0 R >> >> /StructParents 1 >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{first}endstream\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{second}endstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         8 0 obj\n<< /Type /StructTreeRoot /K [9 0 R 10 0 R 11 0 R 12 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 4 0 R /K [0] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /L /P 8 0 R /Pg 3 0 R /K [0] /ID (one) >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [1] >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /L /P 8 0 R /Pg 3 0 R /K [2] /A 13 0 R >>\nendobj\n\
         13 0 obj\n<< /O /List /ContinuedList true /ContinuedFrom (one) >>\nendobj\n",
        first.len(),
        second.len()
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A two-page tagged document whose own `/RoleMap` renames one of §14.8.4's types.
///
/// Three things in one fixture, because they are three properties of one answer: §14.7.3's role
/// map (`Chap` is this file's name for a `Sect`), an element whose own text is not its subtree's,
/// and a second page whose elements are in the same tree and not on this page.
fn with_a_role_map() -> Vec<u8> {
    use std::fmt::Write as _;
    let first = "BT /F1 12 Tf 10 60 Td\n\
         /P <</MCID 0>> BDC (Alpha) Tj EMC\n\
         /P <</MCID 1>> BDC (Beta) Tj EMC\n\
         /P <</MCID 2>> BDC (Gamma) Tj EMC\nET\n";
    let second = "BT /F1 12 Tf 10 60 Td\n/P <</MCID 0>> BDC (Delta) Tj EMC\nET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R \
          /Resources << /Font << /F1 7 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 6 0 R \
          /Resources << /Font << /F1 7 0 R >> >> /StructParents 1 >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{first}endstream\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{second}endstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         8 0 obj\n<< /Type /StructTreeRoot /K [9 0 R 12 0 R] \
          /RoleMap << /Chap /Sect >> >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /Chap /P 8 0 R /Pg 3 0 R \
          /K [0 10 0 R 11 0 R] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K [1] >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /Figure /P 9 0 R /Pg 3 0 R /K [2] \
          /Alt (a picture of a bridge) >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 4 0 R /K [0] >>\nendobj\n",
        first.len(),
        second.len()
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §14.7.3's role map is applied, an element speaks for itself, and another page is another page.
///
/// > A structure type shall always be mapped to its corresponding name in the role map, if there
/// > is one, even if the original name is one of the standard types.
///
/// **A `shall` this answer obeys**: `pdf-model` follows the role map, and this query reads the
/// mapped type rather than the raw `/S` past it. ADR 0214.
#[test]
fn a_structure_type_crosses_role_mapped_and_speaking_only_for_itself() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_role_map().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    // Three elements are on page one; the fourth is on page two and is not answered with.
    assert_eq!(nodes.len(), 3, "{nodes:?}");
    assert!(
        nodes.iter().all(|node| !node.name.contains("Delta")),
        "page two's text reached page one's tree: {nodes:?}"
    );

    // §14.7.3: the file's own `Chap` is the standard `Sect` its role map says it is.
    assert_eq!(nodes[0].role, "Sect", "{nodes:?}");
    assert_eq!(nodes[0].parent, None);
    // Its own marked-content sequence, and not its children's: a container whose name repeated
    // what is under it would be read twice by anything that walks the tree.
    assert_eq!(nodes[0].name, "Alpha", "{nodes:?}");
    assert!(!nodes[0].substituted);
    // And it still *covers* what it encloses, which is what a focus ring is drawn round.
    assert!(nodes[0].quads.len() >= 3, "{:?}", nodes[0]);

    assert_eq!(nodes[1].role, "Span");
    assert_eq!(nodes[1].parent, Some(0));
    assert_eq!(nodes[1].name, "Beta");

    // §14.9.3's `/Alt` is a substitution for the whole element, and says so.
    assert_eq!(nodes[2].role, "Figure");
    assert_eq!(nodes[2].name, "a picture of a bridge");
    assert!(nodes[2].substituted, "{:?}", nodes[2]);
}

/// A one-page tagged document whose `Sect` holds a `Private` element, with a `Span` below it, and
/// then a `P` — with §14.7.5.4's parent tree where `parent_tree` asks for it, so that both of the
/// walk's routes to the page's elements are taken.
fn with_a_private_element(parent_tree: bool) -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "BT /F1 12 Tf 10 60 Td\n\
         /P <</MCID 0>> BDC (Alpha) Tj EMC\n\
         /P <</MCID 1>> BDC (Beta) Tj EMC\n\
         /P <</MCID 2>> BDC (Gamma) Tj EMC\n\
         /P <</MCID 3>> BDC (Delta) Tj EMC\nET\n";
    let parents = if parent_tree {
        " /ParentTree << /Nums [0 [8 0 R 9 0 R 10 0 R 11 0 R]] >>"
    } else {
        ""
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\nnull\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K [8 0 R]{parents} >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Sect /P 7 0 R /Pg 3 0 R \
          /K [0 9 0 R 11 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /Private /P 8 0 R /Pg 3 0 R \
          /K [1 10 0 R] >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K [2] >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [3] >>\nendobj\n",
        content.len(),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ISO 32000-1 Table 333's `Private`, which §14.8.6.1's default namespace defines: "[n]either the
/// Private element nor any of its descendants shall be interpreted or exported to other document
/// formats". So a host is told about neither — no node, no text, and no place in the `Sect` that
/// encloses them — whichever route reaches the page's elements, and what follows it is answered
/// as before (ADR 2028).
#[test]
fn a_private_element_and_its_descendants_are_not_presented() {
    for parent_tree in [false, true] {
        let mut viewer = Viewer::new(400, 300, 1.0);
        let events: Vec<Event> = viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: with_a_private_element(parent_tree).into(),
                password: None,
                fragment: None,
            })
            .collect();
        let request = request(&events).clone();
        serve(&mut viewer, &request);
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        let nodes = on_one_page(pages);
        let roles: Vec<&str> = nodes.iter().map(|node| node.role.as_str()).collect();
        assert_eq!(roles, ["Sect", "P"], "parent tree {parent_tree}: {nodes:?}");
        assert_eq!(nodes[0].name, "Alpha");
        assert_eq!(nodes[1].name, "Delta");
        assert_eq!(nodes[1].parent, Some(0));
        assert!(
            nodes
                .iter()
                .all(|node| !node.name.contains("Beta") && !node.name.contains("Gamma")),
            "a Private element's content was presented: {nodes:?}"
        );
        // The `Sect` covers its own sequence and the `P`'s, and nothing of the `Private`'s.
        let covered = nodes[0].quads.len();
        let alone = nodes[1].quads.len();
        assert!(
            covered <= 2 * alone.max(1),
            "the Sect is placed over the Private element's marks too: {:?}",
            nodes[0]
        );
    }
}

/// One tagged table, built so that every branch of §14.8.5.7's assumption is on one page.
///
/// The corner cell spans two rows, which is what makes the second row's first *child* not its
/// first column — the difference between a reader that counts children and one that keeps a grid.
/// The last row's header states a `/Scope` the assumption would have contradicted.
///
/// The table also states Table 384's `/Summary`, one header its `/Short`, and both entries are
/// *planted* on types their own sentences exclude — a `/Short` on the table, both on a `TD` —
/// so that a reader applying the entries without their conditions is caught by the test that
/// asserts them absent.
fn with_a_table() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "BT /F1 12 Tf 10 60 Td\n\
         /TH <</MCID 0>> BDC (Region) Tj EMC\n\
         /TH <</MCID 1>> BDC (2023) Tj EMC\n\
         /TH <</MCID 2>> BDC (North) Tj EMC\n\
         /TH <</MCID 3>> BDC (South) Tj EMC\n\
         /TD <</MCID 4>> BDC (12) Tj EMC\n\
         /TH <</MCID 5>> BDC (Total) Tj EMC\nET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [7 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Table /P 6 0 R /Pg 3 0 R \
          /K [8 0 R 11 0 R 13 0 R 16 0 R] \
          /A << /O /Table /Summary (sales by region and year) /Short (not for a table) >> \
          >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /TR /P 7 0 R /Pg 3 0 R /K [9 0 R 10 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /TH /P 8 0 R /Pg 3 0 R /K [0] \
          /A << /O /Table /RowSpan 2 >> >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /TH /P 8 0 R /Pg 3 0 R /K [1] \
          /A << /O /Table /Short (Yr) >> >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /TR /P 7 0 R /Pg 3 0 R /K [12 0 R] >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /TH /P 11 0 R /Pg 3 0 R /K [2] >>\nendobj\n\
         13 0 obj\n<< /Type /StructElem /S /TR /P 7 0 R /Pg 3 0 R /K [14 0 R 15 0 R] >>\nendobj\n\
         14 0 obj\n<< /Type /StructElem /S /TH /P 13 0 R /Pg 3 0 R /K [3] >>\nendobj\n\
         15 0 obj\n<< /Type /StructElem /S /TD /P 13 0 R /Pg 3 0 R /K [4] \
          /A << /O /Table /Summary (not for a cell) /Short (not for a data cell) >> >>\nendobj\n\
         16 0 obj\n<< /Type /StructElem /S /TR /P 7 0 R /Pg 3 0 R /K [17 0 R] >>\nendobj\n\
         17 0 obj\n<< /Type /StructElem /S /TH /P 16 0 R /Pg 3 0 R /K [5] \
          /A << /O /Table /Scope /Column >> >>\nendobj\n",
        content.len()
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A document whose figures mark no text and say where they are.
///
/// Two pages holding the same figure — a filled rectangle inside a marked-content sequence, with
/// no text in it at all — and the same Table 379 `/BBox`. The second page states `/Rotate 90`,
/// which is what makes the fixture worth having: the attribute is stated in **default user
/// space**, so a reader that took its numbers straight to the raster would agree with one that
/// mapped them on the first page and disagree on the second.
///
/// The first page also carries a paragraph, so that "an element with quads" and "an element with
/// bounds" are both present and can be told apart.
fn with_a_figure() -> Vec<u8> {
    use std::fmt::Write as _;
    let first = "/Figure <</MCID 0>> BDC 20 30 60 40 re f EMC\n\
         BT /F1 12 Tf 100 20 Td /P <</MCID 1>> BDC (a caption) Tj EMC ET\n";
    let second = "/Figure <</MCID 0>> BDC 20 30 60 40 re f EMC\n\
         /Figure <</MCID 1>> BDC 0 0 10 10 re f EMC\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R \
          /Resources << /Font << /F1 7 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Rotate 90 \
          /Contents 6 0 R /Resources << >> /StructParents 1 >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{first}endstream\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{second}endstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         8 0 obj\n<< /Type /StructTreeRoot /K [9 0 R 10 0 R 11 0 R 12 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /Figure /P 8 0 R /Pg 3 0 R /K [0] /Alt (a chart) \
          /A << /O /Layout /BBox [20 30 80 70] >> >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [1] >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /Figure /P 8 0 R /Pg 4 0 R /K [0] /Alt (the same \
          chart, on a page that is turned) /A << /O /Layout /BBox [20 30 80 70] >> >>\nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /Figure /P 8 0 R /Pg 4 0 R /K [1] /Alt (a figure \
          whose producer wrote the whole plane) \
          /A << /O /Layout /BBox [-32768 -32768 32767 32767] >> >>\nendobj\n",
        first.len(),
        second.len(),
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Table 379's `/BBox` crosses for an element the text layer cannot place, in the viewport's own
/// pixels and through §7.7.3.3's rotation.
///
/// ISO 32000-2 §14.8.5.4.3 states the attribute as
///
/// > An array of four numbers in default user space units that shall give the coordinates of the
/// > left, bottom, right, and top edges, respectively, of the structure element's bounding box
/// > (the rectangle that completely encloses its visible content).
///
/// which is a rectangle a magnifier can be pointed at, for exactly the elements
/// [`viewer_core::AccessibilityNode::quads`] is empty for: this figure's content is a filled
/// rectangle and no glyph, so the text layer knows nothing about where it is.
///
/// **The expected numbers are written out from the clause's own space rather than taken from the
/// code**, which is trap 12a's rule: default user space has its y pointing up from the bottom of
/// the page, `/Rotate 90` takes `(x, y)` to `(y, W - x)` for the unrotated width `W`, and the
/// viewport's origin and scale come from [`Query::PageGeometry`] — a different answer of the
/// viewer's, not the one under test.
#[test]
fn an_element_that_marks_no_text_crosses_with_the_bounds_the_document_states() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_figure().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first_frame = request(&events).clone();
    serve(&mut viewer, &first_frame);

    let geometry = |viewer: &Viewer, page: usize| match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(geometry) => geometry,
        other => panic!("a page has a geometry: {other:?}"),
    };
    let nodes = |viewer: &Viewer| match viewer.query(Query::AccessibilityTree) {
        Answer::Accessibility(pages) => on_one_page(pages),
        other => panic!("the query always answers: {other:?}"),
    };
    let named = |nodes: &[viewer_core::AccessibilityNode], name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .clone()
    };

    let first = geometry(&viewer, 0);
    let figure = named(&nodes(&viewer), "a chart");
    assert!(
        figure.quads.is_empty(),
        "the figure marks no text, so the text layer places it nowhere: {figure:?}"
    );
    // Page height 100, y up: the top edge 70 is 30 units down from the top, the bottom edge 30
    // is 70 units down.
    assert_eq!(
        figure.bounds,
        Some([
            first.origin.0 + 20.0 * first.scale,
            first.origin.1 + 30.0 * first.scale,
            first.origin.0 + 80.0 * first.scale,
            first.origin.1 + 70.0 * first.scale,
        ]),
    );

    let caption = named(&nodes(&viewer), "a caption");
    assert!(
        !caption.quads.is_empty(),
        "the paragraph marks text and is placed by the text layer: {caption:?}"
    );
    assert_eq!(
        caption.bounds, None,
        "an element stating no /BBox has said nothing about where it is"
    );

    // The same figure on a page turned a quarter clockwise. `/Rotate 90` maps (x, y) to
    // (y, 200 - x), so the rectangle's corners become (30, 180) and (70, 120) in the page's own
    // space, and the displayed page is 200 units tall — which puts them 20 and 80 units from
    // the top.
    let turned: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(1))).collect();
    let next = request(&turned).clone();
    serve(&mut viewer, &next);
    let second = geometry(&viewer, 1);
    let rotated = named(&nodes(&viewer), "the same chart, on a page that is turned");
    assert_eq!(
        rotated.bounds,
        Some([
            second.origin.0 + 30.0 * second.scale,
            second.origin.1 + 20.0 * second.scale,
            second.origin.0 + 70.0 * second.scale,
            second.origin.1 + 80.0 * second.scale,
        ]),
        "the attribute is in default user space, and §7.7.3.3's rotation stands between it and \
         the screen",
    );

    // And `doc/PDF20_AN001-BPC.pdf`'s own idiom, which 8 of the corpus's 132 rectangles share:
    // the whole representable plane, which encloses the figure and everything else. §14.11.2.1
    // says what of a page can be seen, so what crosses is the page.
    let whole_plane = named(
        &nodes(&viewer),
        "a figure whose producer wrote the whole plane",
    );
    assert_eq!(
        whole_plane.bounds,
        Some([
            second.origin.0,
            second.origin.1,
            second.origin.0 + 100.0 * second.scale,
            second.origin.1 + 200.0 * second.scale,
        ]),
        "a rectangle beyond the page is clipped to the page, which is all of it that is visible",
    );

    // And the same figure's *own* marks, which is what §14.8.3.3 derives a content rectangle
    // from. `0 0 10 10 re` on a page `/Rotate 90` turns clockwise onto the strip along the
    // displayed page's top edge — 10 units of the 100-unit width, 10 units of the 200-unit
    // height — and the difference from the stated rectangle above is the whole point: one is
    // the page and the other is the figure.
    assert_eq!(
        whole_plane.drawn,
        Some([
            second.origin.0,
            second.origin.1,
            second.origin.0 + 10.0 * second.scale,
            second.origin.1 + 10.0 * second.scale,
        ]),
        "the marks say where the figure is, whatever its producer wrote: {whole_plane:?}",
    );
}

/// §14.8.3.3's content rectangle crosses for an element the text layer cannot place.
///
/// ISO 32000-2 §14.8.3.3, of every block- and inline-level structure element:
///
/// > The content rectangle shall be derived from the shape of the enclosed content and defines
/// > the bounds used for the layout of any included child elements.
///
/// §14.8.5.4.5 states that derivation for the cases that are marks rather than layout, and this
/// is it: the figure's content is a filled rectangle and no glyph, so
/// [`viewer_core::AccessibilityNode::quads`] is empty and only what was drawn can place it.
///
/// **Written out from the page's own space rather than from the code** (trap 12a): the fill is
/// `20 30 60 40 re`, so its box is `[20 30 80 70]` with y up from the bottom of a 100-unit page,
/// and the viewport's origin and scale come from [`Query::PageGeometry`] — a different answer of
/// the viewer's than the one under test.
///
/// It is asserted **beside** the stated `/BBox`, not instead of it: this fixture's producer wrote
/// a rectangle that agrees with its marks, which is what a conforming file does, and the two
/// still cross as two statements because a host chooses between them.
#[test]
fn an_element_that_marks_no_text_crosses_with_the_rectangle_its_content_drew() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_figure().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first_frame = request(&events).clone();
    serve(&mut viewer, &first_frame);

    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("a page has a geometry");
    };
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let named = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .clone()
    };

    let figure = named("a chart");
    assert!(
        figure.quads.is_empty(),
        "the figure marks no text, so the text layer places it nowhere: {figure:?}"
    );
    assert_eq!(
        figure.drawn,
        Some([
            geometry.origin.0 + 20.0 * geometry.scale,
            geometry.origin.1 + 30.0 * geometry.scale,
            geometry.origin.0 + 80.0 * geometry.scale,
            geometry.origin.1 + 70.0 * geometry.scale,
        ]),
        "the fill the figure encloses is where the figure is: {figure:?}",
    );

    // The caption's sequence drew glyphs, so it has a content rectangle too — coarser than its
    // quadrilaterals and answering the same question, which is why `tree::place` asks the
    // quadrilaterals first.
    let caption = named("a caption");
    assert!(
        caption.drawn.is_some(),
        "a sequence that drew glyphs marked the page: {caption:?}"
    );
    assert_eq!(
        caption.bounds, None,
        "an element stating no /BBox has said nothing about where it is"
    );
}

/// A page whose `/Contents` and whose form `XObject` both mark `/MCID 0`, and the twin that
/// does not.
///
/// ISO 32000-2 §14.7.5.2 makes the identifier unique "within its content stream", and permits the
/// form to carry sequences of its own — so both streams numbering from zero is conforming, and
/// §14.7.5.4 gives each stream its own `/StructParents` entry to tell them apart. `form_mcid`
/// chooses which of the pair this is.
///
/// The two sequences draw in different places on purpose: the page's fill is `10 10 20 20` and the
/// form's is `120 10 40 40`, so an element handed both would be four times as wide as the marks it
/// names. Neither states a `/BBox`, so what places them is the marks and nothing else.
fn with_a_form_that_marks(form_mcid: i64) -> Vec<u8> {
    use std::fmt::Write as _;
    // §14.7.5.2: "any Do operator that paints the form XObject shall not be part of a logical
    // structure content item", which is why the `Do` is outside the page's sequence.
    let page = "/P <</MCID 0>> BDC 10 10 20 20 re f EMC\n/Fm Do\n";
    let form = format!("/Figure <</MCID {form_mcid}>> BDC 120 10 40 40 re f EMC\n");
    let entry = if form_mcid == 0 {
        "[9 0 R]"
    } else {
        "[null 9 0 R]"
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Resources << /XObject << /Fm 5 0 R >> >> /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}endstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 200 100] /StructParents 1 \
          /Length {} >>\nstream\n{form}endstream\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [8 0 R 9 0 R] /ParentTree 7 0 R >>\nendobj\n\
         7 0 obj\n<< /Nums [0 [8 0 R] 1 {entry}] >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [0] \
          /Alt (the page's own) >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /Figure /P 6 0 R /Alt (the form's own) \
          /K << /Type /MCR /Pg 3 0 R /Stm 5 0 R /MCID {form_mcid} >> >>\nendobj\n",
        page.len(),
        form.len(),
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §14.8.3.3's content rectangle stops at the stream its sequence's identifier is unique within.
///
/// ISO 32000-2 §14.7.5.2 makes an `/MCID` "an integer marked-content identifier that uniquely
/// identifies the marked-content sequence within its content stream", and Errata Collection 3's
/// Issue #308 adds §14.7.5.4 the NOTE that draws the consequence: identifiers are scoped by content
/// stream and start at zero, so the same one may reappear across pages or `XObject`s.
///
/// So the paragraph and the figure below are two different sequences both called `/MCID 0`, and
/// what places each is its own marks. Written out from the page's own space rather than from the
/// code (trap 12a): the fills are `10 10 20 20` and `120 10 40 40`, so the boxes are `[10 10 30 30]`
/// and `[120 10 160 50]` with y up from the bottom of a 100-unit page.
///
/// **Asserted of the pair**, because a reader that lost the form's content altogether would pass
/// half of this: the twin numbers the form's sequence 1 instead, and every rectangle below is the
/// same.
#[test]
fn a_content_rectangle_is_not_taken_from_another_content_stream() {
    for (name, form_mcid) in [("collide", 0_i64), ("distinct", 1)] {
        let mut viewer = Viewer::new(400, 300, 1.0);
        let events: Vec<Event> = viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: with_a_form_that_marks(form_mcid).into(),
                password: None,
                fragment: None,
            })
            .collect();
        let first_frame = request(&events).clone();
        serve(&mut viewer, &first_frame);

        let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
            panic!("a page has a geometry");
        };
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        let nodes = on_one_page(pages);
        // §8.3.2.3's default user space has y up from the bottom of the page and the viewport has
        // it down from the top, so the page's 100 units become the flip: the box's *top* edge is
        // the smaller device coordinate. Written from the page's own numbers and the geometry the
        // viewer answers separately, never from the answer under test.
        let place = |box_: [f32; 4]| {
            Some([
                geometry.origin.0 + box_[0] * geometry.scale,
                geometry.origin.1 + (100.0 - box_[3]) * geometry.scale,
                geometry.origin.0 + box_[2] * geometry.scale,
                geometry.origin.1 + (100.0 - box_[1]) * geometry.scale,
            ])
        };
        let named = |want: &str| {
            nodes
                .iter()
                .find(|node| node.name == want)
                .unwrap_or_else(|| panic!("{name}: {want} is on the page: {nodes:?}"))
                .clone()
        };

        assert_eq!(
            named("the page's own").drawn,
            place([10.0, 10.0, 30.0, 30.0]),
            "{name}: the paragraph is where the page's own stream drew"
        );
        assert_eq!(
            named("the form's own").drawn,
            place([120.0, 10.0, 160.0, 50.0]),
            "{name}: the figure is where the form drew, and Table 357's /Stm is what says so"
        );
    }
}

/// Table 384's `/Scope` crosses for a `TH`, stated or assumed, and for nothing else.
///
/// §14.8.4.8.3 makes a `TH` a cell "describing one or more rows, columns or rows and columns of
/// the table", and §14.8.5.7 says which where the document does not:
///
/// > if it is in the first row and column, the Scope is assumed to be Both
///
/// > otherwise, if it is in the first row, the Scope is assumed to be Column
///
/// > otherwise, if it is in the first column, the Scope is assumed to be Row
///
/// > otherwise, the Scope is assumed to be Both
///
/// The assumption is about the cell's place in the table's *grid*, which is why the answer is
/// this crate's: a host has the elements and not the spans that placed them.
#[test]
fn a_header_cell_crosses_with_the_axis_it_describes() {
    use pdf_model::structure::HeaderScope;

    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_table().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let scope = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .header_scope
    };

    // First row and column: the corner of a table with headers on two sides.
    assert_eq!(scope("Region"), Some(HeaderScope::Both));
    // The first row, and not the first column.
    assert_eq!(scope("2023"), Some(HeaderScope::Column));
    // The second row's only child — and *not* its first column, because the corner cell above it
    // states a `/RowSpan` of 2. A reader counting children would answer `Row` here.
    assert_eq!(scope("North"), Some(HeaderScope::Both));
    // The third row's first column, where the spill has expired.
    assert_eq!(scope("South"), Some(HeaderScope::Row));
    // A data cell describes nothing: Table 384's entry "shall only have an effect for structure
    // elements of type of TH".
    assert_eq!(scope("12"), None);
    // And a stated `/Scope` beats the assumption, which would have said `Row` for this one.
    assert_eq!(scope("Total"), Some(HeaderScope::Column));

    // Nothing outside the table claims an axis.
    assert!(
        nodes
            .iter()
            .all(|node| node.role == "TH" || node.header_scope.is_none()),
        "{nodes:?}"
    );
}

/// Table 384's `/Summary` and `/Short` cross, each for the type its own sentence names.
///
/// §14.8.5.7 conditions the first — "[t]his entry shall only be used within Table structure
/// elements" — and the second: "[t]his entry shall only have an effect for structure elements of
/// type of TH". The fixture plants both entries on types those sentences exclude, a `/Short` on
/// the table and both on a data cell, so a reader that skipped the conditions fails here rather
/// than passing quietly.
#[test]
fn a_tables_summary_and_a_headers_short_form_cross_for_their_own_types() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_table().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);

    let table = nodes
        .iter()
        .find(|node| node.role == "Table")
        .unwrap_or_else(|| panic!("the table is on the page: {nodes:?}"));
    assert_eq!(table.summary.as_deref(), Some("sales by region and year"));
    assert_eq!(
        table.short, None,
        "a /Short on a table is a statement §14.8.5.7 does not define"
    );

    let named = |want: &str| {
        nodes
            .iter()
            .find(|node| node.name == want)
            .unwrap_or_else(|| panic!("{want} is on the page: {nodes:?}"))
    };
    assert_eq!(named("2023").short.as_deref(), Some("Yr"));
    assert_eq!(
        named("12").short,
        None,
        "the entry has an effect for a TH and a data cell is not one"
    );
    assert_eq!(named("12").summary, None, "nor is it a table");
    assert_eq!(
        named("Region").short,
        None,
        "a header that states none answers nothing rather than an invention"
    );
}

/// A tagged page whose structure reaches three annotations through §14.7.5.3's object references.
///
/// Two of them are widget annotations wrapped in §14.8.4.7.2's `Form` — a check box that is on and
/// a multi-line text field — and the third is a text annotation wrapped in an `Annot`. None of the
/// three marks any text, which is the whole point: before §12.5.2's rectangle was read, all three
/// crossed with no place at all, and the two `Form`s crossed as generic groups.
///
/// The page states a §14.7.5.4 parent tree keyed for all four elements, so the walk takes the
/// route ADR 0325 built rather than the fallback.
fn with_a_form() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "BT /F1 12 Tf 10 10 Td /P <</MCID 0>> BDC (a caption) Tj EMC ET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /Lang (en-US) \
          /MarkInfo << /Marked true >> /AcroForm << /Fields [12 0 R 13 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 \
          /Annots [12 0 R 13 0 R 14 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [7 0 R 8 0 R 9 0 R 10 0 R] /ParentTree 11 0 R >>\
         \nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R \
          /K [<< /Type /OBJR /Obj 12 0 R >>] /Alt (agree to the terms) >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R \
          /K [<< /Type /OBJR /Obj 13 0 R >>] /Alt (your surname) >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /Annot /P 6 0 R /Pg 3 0 R /Lang (en-GB) \
          /K [<< /Type /OBJR /Obj 14 0 R >>] /Alt (a note in the margin) >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         11 0 obj\n<< /Nums [0 [10 0 R] 1 7 0 R 2 8 0 R 3 9 0 R] >>\nendobj\n\
         12 0 obj\n<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /T (agree) /V /Yes \
          /Rect [10 60 30 80] /StructParent 1 \
          /AP << /N << /Yes 15 0 R /Off 15 0 R >> >> >>\nendobj\n\
         13 0 obj\n<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (surname) /Ff 4096 \
          /V (Ada) /DA (/F1 0 Tf 0 g) /Rect [40 20 160 40] /StructParent 2 >>\nendobj\n\
         14 0 obj\n<< /Type /Annot /Subtype /Text /F 4 /Name /Note /Contents (a note) \
          /Lang (es-MX) /Rect [170 70 190 90] /StructParent 3 >>\nendobj\n\
         15 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\
         \nstream\n\nendstream\nendobj\n",
        content.len(),
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// An element whose content item is §14.7.5.3's object reference is placed by §12.5.2's rectangle,
/// and a `Form` says which of §12.7.5's controls it is.
///
/// §14.7.5.3 makes an object reference the form a content item takes
///
/// > When a structure element's content consists of an entire PDF object, such as an XObject
/// > directly or indirectly referenced by a page description or an annotation
///
/// and for the annotation half of that sentence Table 166 states where the object is —
/// "defining the location of the annotation on the page in default user space units" — so an
/// element that marks no text and states no Table 379 `/BBox` still has a place. 333 of the 1675
/// corpus elements in that position are placed this way (`pdf-model --example
/// element_bounds_census`).
///
/// The control is §14.8.4.7.2's, whose Table 368 makes `Form` one that "[e]ncloses a PDF widget
/// annotation and associated content, if any" — Errata Collection 3's Issue #437 — one widget, and
/// therefore one control rather than a group.
///
/// **The expected rectangles are written out from the clause's own space**, which is trap 12a's
/// rule: `/Rect` is in default user space with y pointing up from the bottom of a 100-unit page,
/// and the viewport's origin and scale come from [`Query::PageGeometry`].
#[test]
fn an_element_reached_through_an_object_reference_is_placed_and_says_what_control_it_is() {
    use pdf_model::form::Control;

    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    serve(&mut viewer, &first);

    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("a page has a geometry");
    };
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let node = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .clone()
    };
    // A rectangle stated in default user space, on the screen: y up becomes y down about the
    // page's own height.
    let placed = |rect: [f32; 4]| {
        Some([
            geometry.origin.0 + rect[0] * geometry.scale,
            geometry.origin.1 + (100.0 - rect[3]) * geometry.scale,
            geometry.origin.0 + rect[2] * geometry.scale,
            geometry.origin.1 + (100.0 - rect[1]) * geometry.scale,
        ])
    };

    let check_box = node("agree to the terms");
    assert!(
        check_box.quads.is_empty(),
        "a widget annotation marks no text: {check_box:?}"
    );
    assert_eq!(check_box.bounds, placed([10.0, 60.0, 30.0, 80.0]));
    assert_eq!(
        check_box.control,
        Some(Control::CheckBox { on: true }),
        "§12.7.5.2.3's field toggles between two states and Table 226's /V says which"
    );

    let text = node("your surname");
    assert_eq!(text.bounds, placed([40.0, 20.0, 160.0, 40.0]));
    let Some(Control::Text(control)) = text.control else {
        panic!("§12.7.5.3's text field: {text:?}");
    };
    assert!(
        control.multiline,
        "Table 231 bit 13 is set, so the field 'may contain multiple lines of text'"
    );
    assert!(!control.password);

    // §14.7.5.3's other annotation: placed the same way, and no control, because it is not a
    // widget and §12.7 has nothing to say about it.
    let margin = node("a note in the margin");
    assert_eq!(margin.bounds, placed([170.0, 70.0, 190.0, 90.0]));
    assert_eq!(margin.control, None);

    // And the paragraph, which the text layer places and no annotation describes.
    let caption = node("a caption");
    assert_ne!(caption.quads, [] as [[f32; 8]; 0]);
    assert_eq!(caption.bounds, None);
    assert_eq!(caption.control, None);

    // **Which of them *is* an annotation**, which is a different question from where it is and
    // from what control it is — and the one an assistive technology asking to click needs
    // answered. §12.5.1 makes activation something a person does to an annotation, and the three
    // widget-bearing elements above each name one through §14.7.5.3 while the paragraph names
    // none. A rectangle cannot tell the two apart: the caption has quads and the `Figure` in
    // other documents has a stated `/BBox`.
    assert!(check_box.annotation.is_some());
    assert!(text.annotation.is_some());
    assert!(
        margin.annotation.is_some(),
        "Table 368's `Annot` encloses a PDF annotation as much as `Form` encloses a widget"
    );
    assert_eq!(caption.annotation, None);
    assert_ne!(
        check_box.annotation, text.annotation,
        "two elements, two widgets"
    );
}

/// §14.7.5.3's object reference reads the page as shown (ADR 8165): a note a person moved is
/// placed where it now is, and one they deleted is withheld as an object §8.11 hid is, so its
/// `Annot` element, whose only content item it was, is no longer offered.
#[test]
fn an_object_reference_follows_a_moved_annotation_and_withholds_a_deleted_one() {
    const NOTE: pdf_syntax::ObjectId = pdf_syntax::ObjectId::new(14, 0);
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    serve(&mut viewer, &first);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("a page has a geometry");
    };
    let margin = |viewer: &Viewer| {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("the query always answers");
        };
        on_one_page(pages)
            .into_iter()
            .find(|node| node.name == "a note in the margin")
    };
    let before = margin(&viewer).expect("control: the note's element is offered");

    // Ten units left in default user space, which on an unrotated page is ten units left on the
    // screen at the page's scale.
    let at = (
        geometry.origin.0 + 180.0 * geometry.scale,
        geometry.origin.1 + 20.0 * geometry.scale,
    );
    viewer
        .handle(Command::Edit(Edit::Move {
            annotation: NOTE,
            from: at,
            to: (at.0 - 10.0 * geometry.scale, at.1),
        }))
        .for_each(drop);
    let moved = margin(&viewer).expect("a moved note's element is still offered");
    let (Some(was), Some(is)) = (before.bounds, moved.bounds) else {
        panic!("both are placed: {before:?} {moved:?}");
    };
    assert!(
        (was[0] - is[0] - 10.0 * geometry.scale).abs() < 1e-2,
        "placed where the note now is: {was:?} {is:?}"
    );

    viewer
        .handle(Command::Edit(Edit::Delete { annotation: NOTE }))
        .for_each(drop);
    assert_eq!(
        margin(&viewer),
        None,
        "the element whose only content was the deleted note is withheld"
    );
}

/// Table 166's `/Lang` on an annotation is the language of the element whose content it is.
///
/// ISO 32000-2 §12.5.2, Table 166, gives the entry its own reach:
///
/// > A language identifier overriding the document's language identifier to specify the natural
/// > language for all text in the annotation except where overridden by other explicit language
/// > specifications
///
/// §14.9.2.3 orders the specifications *inside* the structure hierarchy — the catalog's default,
/// then a structure element's, then what is nested in it — and an annotation is none of those
/// three, which is why this entry decides the question rather than the ordering. The annotation is
/// the innermost thing that stated a language, and an element whose content item is §14.7.5.3's
/// object reference to it carries its text and no other's.
///
/// The fixture states all three so that nothing passes by accident: `en-US` in the catalog,
/// `en-GB` on the `Annot` element, `es-MX` on the annotation the element names. A reader that
/// skipped the annotation would answer `en-GB` here, and a reader with no hierarchy at all would
/// answer `en-US` — so the two wrong answers are both available and distinct.
#[test]
fn an_annotations_own_language_is_what_its_element_speaks() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    serve(&mut viewer, &first);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let language = |name: &str| {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .language
            .clone()
    };

    assert_eq!(
        language("a note in the margin").as_deref(),
        Some("es-MX"),
        "Table 166's /Lang is the language of the text in the annotation"
    );
    assert_eq!(
        language("your surname").as_deref(),
        Some("en-US"),
        "a widget stating no /Lang leaves §14.9.2.3's hierarchy alone"
    );
    assert_eq!(
        language("a caption").as_deref(),
        Some("en-US"),
        "and the catalog's entry is still \"the default natural language for all text in the \
         document\""
    );
}

/// A one-page tagged form whose element reaches its widget through Table 357 rather than 358.
///
/// The check box's marked sequence is inside its own appearance stream — the `/Yes` stream of
/// `/AP`'s state subdictionary — and the structure element names it with a marked-content
/// reference: `/Stm` the appearance stream, `/StmOwn` the widget that owns it, `/MCID` its
/// identifier there. No §14.7.5.3 object reference anywhere, which is the point: Table 357 is
/// the other route to the same annotation.
fn with_an_owned_appearance() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "BT /F1 12 Tf 10 10 Td /P <</MCID 0>> BDC (a caption) Tj EMC ET\n";
    let appearance = "/P << /MCID 0 >> BDC BT /F1 8 Tf 2 5 Td (yes) Tj ET EMC\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R \
          /MarkInfo << /Marked true >> /AcroForm << /Fields [12 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 \
          /Annots [12 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [7 0 R 8 0 R] /ParentTree 11 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R \
          /K << /Type /MCR /Pg 3 0 R /Stm 15 0 R /StmOwn 12 0 R /MCID 0 >> \
          /Alt (agree to the terms) >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [0] >>\nendobj\n\
         11 0 obj\n<< /Nums [0 [8 0 R] 1 [7 0 R]] >>\nendobj\n\
         12 0 obj\n<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /T (agree) /V /Yes /AS /Yes \
          /Rect [10 60 30 80] \
          /AP << /N << /Yes 15 0 R /Off 16 0 R >> >> >>\nendobj\n\
         15 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /StructParents 1 \
          /Resources << /Font << /F1 5 0 R >> >> /Length {} >>\
         \nstream\n{appearance}endstream\nendobj\n\
         16 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\
         \nstream\n\nendstream\nendobj\n",
        content.len(),
        appearance.len(),
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    let mut cursor = out.len();
    for object in body.split_inclusive("endobj\n") {
        let number: usize = object
            .split_whitespace()
            .next()
            .and_then(|word| word.parse().ok())
            .expect("every object states its number");
        offsets.insert(number, cursor);
        cursor = cursor.saturating_add(object.len());
    }
    out.push_str(&body);
    let xref_at = out.len();
    let size = offsets.keys().copied().max().unwrap_or(0).saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for number in 1..size {
        match offsets.get(&number) {
            Some(offset) => {
                let _ = writeln!(out, "{offset:010} 00000 n ");
            }
            None => {
                let _ = writeln!(out, "0000000000 65535 f ");
            }
        }
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// An element that names its widget through Table 357's `/StmOwn` is placed and says what it is.
///
/// ISO 32000-2 §14.7.5.2, Table 357's `/StmOwn` row:
///
/// > The indirect reference to the PDF object referencing the stream identified by the Stm key.
///
/// and its NOTE names the use this fixture is: "to identify the annotation dictionary owning the
/// appearance stream". So the entry is §14.7.5.3's statement — this element's content belongs to
/// that annotation — made from the marked-content side, and it reaches the same three answers an
/// object reference does: §12.5.2's rectangle places the element, §12.7 says which control it is,
/// and §12.5.1's activation names the annotation a click goes to. The sequence itself still
/// carries the quads, because `/Stm` names the appearance stream the widget's marks are in.
#[test]
fn an_element_reaching_its_widget_through_stmown_is_placed_and_says_what_control_it_is() {
    use pdf_model::form::Control;

    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_an_owned_appearance().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&events).clone();
    serve(&mut viewer, &first);

    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("a page has a geometry");
    };
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let check_box = nodes
        .iter()
        .find(|node| node.name == "agree to the terms")
        .unwrap_or_else(|| panic!("the element is on the page: {nodes:?}"))
        .clone();

    // §12.5.2's rectangle, from default user space (y up, a 100-unit page) to the viewport.
    assert_eq!(
        check_box.bounds,
        Some([
            geometry.origin.0 + 10.0 * geometry.scale,
            geometry.origin.1 + (100.0 - 80.0) * geometry.scale,
            geometry.origin.0 + 30.0 * geometry.scale,
            geometry.origin.1 + (100.0 - 60.0) * geometry.scale,
        ]),
        "Table 357's /StmOwn names the widget, and the widget's /Rect places the element"
    );
    assert_eq!(
        check_box.control,
        Some(Control::CheckBox { on: true }),
        "§12.7.5.2.3's control arrives through the same match"
    );
    assert!(
        check_box.annotation.is_some(),
        "§12.5.1's activation has an annotation to go to"
    );
    assert!(
        !check_box.quads.is_empty(),
        "/Stm names the appearance stream, so the sequence's own marks are the element's: {check_box:?}"
    );
}

/// §14.8.4.8.3's search gives each cell the header cells that describe it.
///
/// > To find headers for any data or header cell, begin from the current cell position and use
/// > the current value of WritingMode to search towards the first cell in the appropriate
/// > horizontal/vertical direction.
///
/// The same fixture as the axis test above, because the two questions are one grid: the search
/// walks out along the row and up the column, and both the `/RowSpan` and the stated `/Scope`
/// change what it finds. 17 152 of the corpus's 17 431 cells that end with a header get it this
/// way rather than from Table 384's array — `pdf-model --example cell_header_census`.
#[test]
fn a_cell_is_given_the_header_cells_that_describe_it() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_table().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let nodes = on_one_page(pages);
    let headers = |name: &str| -> Vec<&str> {
        nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"))
            .headers
            .iter()
            .map(|at| nodes.get(*at).map_or("", |header| header.name.as_str()))
            .collect()
    };

    // The corner cell is the table's edge in both directions and has no headers at all.
    assert!(headers("Region").is_empty(), "{:?}", headers("Region"));
    // Table 384's order: the row's headers, then the column's. `Region` spans two rows, so the
    // second row's cell meets it along its row even though nothing of it was written there.
    assert_eq!(headers("North"), vec!["Region", "2023"]);
    // A data cell, whose row header is the `TH` beside it and whose column headers are the two
    // above — the search collects a run of header cells and stops at the first data cell after
    // one, which is what makes this three rather than two.
    assert_eq!(headers("12"), vec!["South", "North", "2023"]);
    // And the scope filter: `South` is a header cell in this cell's own column, but §14.8.5.7
    // assumes it to be its *row*'s, so the column search steps over it to reach `Region`.
    assert_eq!(headers("Total"), vec!["Region"]);
}

/// §12.4.4.1's `/Dur` is "how to display that page in presentation mode", so a window reading the
/// document — which ticks for a script's timers (ADR 1702) — turns no page however long it ticks.
#[test]
fn a_page_stating_a_duration_does_not_advance_outside_a_presentation() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_durations().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let ticked: Vec<_> = viewer.handle(Command::Tick { millis: 60_000 }).collect();
    assert!(
        !ticked
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "{ticked:?}"
    );
}

#[test]
fn a_page_stating_a_duration_advances_when_it_is_told_the_time() {
    // §12.4.4.1's `/Dur`, and rule 3: this crate has no clock, so the only way it learns that a
    // second went by is `Command::Tick` — and since a window ticks for a script's timers as well,
    // a tick advances a page only while the window presents (ADR 1702).
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_durations().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);

    // Short of the duration, nothing happens — a maximum, not a schedule.
    // §12.4.4.1's advance timing is a presentation's, so the window says it is presenting (ADR
    // 1702).
    viewer
        .handle(Command::Present(viewer_core::PresentationMode::On))
        .for_each(drop);
    let quiet: Vec<_> = viewer.handle(Command::Tick { millis: 900 }).collect();
    assert!(
        !quiet
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "{quiet:?}"
    );

    let advanced: Vec<_> = viewer.handle(Command::Tick { millis: 200 }).collect();
    let index = advanced.iter().find_map(|event| match event {
        Event::PageChanged { index, .. } => Some(*index),
        _ => None,
    });
    assert_eq!(index, Some(1), "{advanced:?}");
    // §12.4.4.1 makes `/Trans` "the transition style that shall be used when moving to *this*
    // page from another", so what is named is the page arrived at — page two's `Wipe` and not
    // page one's `Split`. Read from the page tree rather than from `Open::current`, which is
    // filled during interpretation and so still holds the page just left.
    let named = advanced.iter().find_map(|event| match event {
        Event::Transition { transition, .. } => Some(transition.style.clone()),
        _ => None,
    });
    assert_eq!(
        named,
        Some(pdf_model::navigation::Style::Wipe),
        "{advanced:?}"
    );

    // And the clock restarted with the page: the same 900 ms that did not advance page one does
    // not advance page two either, which is the clause making the duration a property of the
    // page rather than of the presentation.
    let quiet: Vec<_> = viewer.handle(Command::Tick { millis: 900 }).collect();
    assert!(
        !quiet
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "{quiet:?}"
    );

    // The last page states a `/Dur` too and does not advance: §12.4.4 says nothing about what
    // follows the end, and looping is a decision a host can make with a `GoTo` and this crate
    // cannot unmake.
    viewer
        .handle(Command::GoTo(PageTarget::Last))
        .for_each(drop);
    let ended: Vec<_> = viewer.handle(Command::Tick { millis: 5000 }).collect();
    assert!(
        !ended
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "{ended:?}"
    );
}

/// §12.4.3's article thread, followed to a bead rather than to the page a bead is on.
///
/// Table 163's `/R` is
///
/// > A rectangle specifying the location of this bead on the page in default user space
///
/// and §12.4.3 says why a reader would want it: the beads "are connected in sequence" so that a
/// reader "can follow a thread from one bead to the next". A jump that turned to the bead's page
/// and stopped there has not followed anything — a bead is a column of a magazine layout, and the
/// page it sits on may hold four of them.
///
/// So the jump composes Table 149's `/FitR`, which states the same thing about a window:
/// "[d]isplay the page … with its contents magnified just enough to fit the rectangle specified
/// by the coordinates left, bottom, right, and top entirely within the window". Destinations
/// already take all of Table 149's forms (ADR 0162).
///
/// **No corpus document states a thread *action*** — four state a thread, all outside pdf.js, and none
/// of them states a `/Thread` action to reach it — so the fixture is built from the clause, and the
/// assertion is the magnification a 100-unit-wide bead earns in an 800-pixel window rather than a
/// page number nothing distinguishes. The count of documents stating a thread is over every
/// corpus this tree holds, not pdf.js alone (ADR 0405).
#[test]
fn a_thread_action_shows_the_bead_and_not_merely_its_page() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_thread().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Geometry(before) = viewer.query(Query::PageGeometry(0)) else {
        panic!("page one has a geometry");
    };
    // A 400 x 500 page in an 800 x 1000 window fits at 2.0, which is where a document with no
    // destination starts.
    assert!((before.scale - 2.0).abs() < 0.01, "{before:?}");

    // The link on page one, whose action is `/S /Thread`. Its `/Rect` is [10 10 90 90].
    let on_link = device_point(&viewer, [10.0, 10.0, 90.0, 90.0], 500.0);
    viewer
        .handle(Command::Pointer {
            at: on_link,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_link,
            action: PointerAction::Released,
        })
        .collect();
    let changed = events.iter().find_map(|event| match event {
        Event::PageChanged { index, .. } => Some(*index),
        _ => None,
    });
    assert_eq!(changed, Some(1), "the thread's first bead is on page two");

    // And the window is on the bead: `/R [100 100 200 300]` is 100 x 200 units, which fits an
    // 800 x 1000 window at 5.0 rather than at the page's own 2.0.
    let Answer::Geometry(after) = viewer.query(Query::PageGeometry(1)) else {
        panic!("page two has a geometry");
    };
    assert!(
        (after.scale - 5.0).abs() < 0.01,
        "the bead is magnified to fit, not the page: {after:?}"
    );
}

/// Two pages, one thread of one bead on the second, and a link on the first that jumps to it.
///
/// Built from §12.4.3 and Table 209, because no corpus document states a thread *action* — and this
/// comment used to say "the corpus states no article at all", which the four witnesses under
/// `doc/corpora/` falsify (ADR 0405). `pdf-model/tests/articles.rs` reads one of them. The thread's
/// `/F` and the bead's `/N` are the same object: "[i]n the last bead … shall refer to the first
/// bead", and a thread of one bead is its own successor.
fn with_a_thread() -> Vec<u8> {
    use std::fmt::Write as _;
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Threads [6 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Annots [5 0 R] \
         >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /B [7 0 R] >>\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Link /Rect [10 10 90 90] /F 4 \
         /A << /S /Thread /D 6 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /Thread /F 7 0 R /I << /Title (one column) >> >>\nendobj\n\
         7 0 obj\n<< /Type /Bead /T 6 0 R /N 7 0 R /V 7 0 R /P 4 0 R \
         /R [100 100 200 300] >>\nendobj\n"
        .to_owned();

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §12.4.4's transition, drawn: frame `n` is between the two pages, in pixels.
///
/// **This is the whole of what a host owes a transition** — the core shapes the frame and the
/// host owns the clock (ADR 0230) — so a tier-1 host with no display can play one by choosing a
/// fraction, which is what this does at a quarter and a half of the way through.
///
/// Table 164's `Wipe`: "[a] single line sweeps across the screen from one edge to the other in
/// the direction specified by the Di entry, revealing the new page", with `/Di 0` "[l]eft to
/// right". So at a quarter of the way through, the left quarter of the window is the page moved
/// **to** and the rest is the page being left — which is a statement about pixels and is checked
/// as one, against the two flat colours the fixture draws.
#[test]
fn a_transition_frame_is_between_the_two_pages() {
    const WINDOW: (u32, u32) = (200, 100);
    let mut viewer = Viewer::new(WINDOW.0, WINDOW.1, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_coloured_pages().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let leaving = raster(request(&events));
    assert_eq!(&leaving.data[0..3], &[255, 0, 0], "page one is red");

    // The clock, which is the only way this crate learns that a second went by (rule 3).
    // §12.4.4.1's advance timing is a presentation's, so the window says it is presenting (ADR
    // 1702).
    viewer
        .handle(Command::Present(viewer_core::PresentationMode::On))
        .for_each(drop);
    let advanced: Vec<Event> = viewer.handle(Command::Tick { millis: 1100 }).collect();
    let transition = advanced
        .iter()
        .find_map(|event| match event {
            Event::Transition { transition, .. } => Some(transition.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("page two states a /Trans: {advanced:?}"));
    let arriving = raster(request(&advanced));
    assert_eq!(&arriving.data[0..3], &[0, 0, 255], "page two is blue");

    let viewport = pdf_render::Rect::from_corners(
        pdf_render::Point::new(0.0, 0.0),
        pdf_render::Point::new(200.0, 100.0),
    );
    let faces = viewer_core::transition::Faces::new(
        &transition,
        viewer_core::transition::drawable(&leaving).expect("a page is drawable"),
        viewer_core::transition::drawable(&arriving).expect("a page is drawable"),
    );

    for (progress, revealed) in [(0.25_f32, 50_u32), (0.5, 100)] {
        let frame = viewer_core::transition::frame(&transition, viewport, progress)
            .expect("a /Wipe is shaped");
        let list = frame
            .draw(viewport, &faces)
            .expect("two images and one clip");
        let drawn = CpuRasterizer::new()
            .rasterize(
                &list,
                pdf_render::TargetSpec {
                    width: WINDOW.0,
                    height: WINDOW.1,
                    transform: pdf_render::Transform::IDENTITY,
                },
            )
            .expect("the CPU backend draws a transition frame");
        // Where the sweeping line is, to the pixel: everything left of it is the new page and
        // everything right of it is the old one.
        let at = |x: u32| {
            let index = (x as usize).saturating_mul(4).saturating_add(50 * 200 * 4);
            drawn
                .data
                .get(index..index.saturating_add(3))
                .map(<[u8]>::to_vec)
        };
        assert_eq!(
            at(revealed.saturating_sub(2)),
            Some(vec![0, 0, 255]),
            "at {progress}: the swept side is the page moved to"
        );
        assert_eq!(
            at(revealed.saturating_add(2)),
            Some(vec![255, 0, 0]),
            "at {progress}: the rest is the page being left"
        );
    }
}

/// A style Table 164 names without its quantity is drawn at this program's, and says so.
///
/// `Blinds` is "[m]ultiple lines, evenly spaced across the screen" and the clause never says how
/// many. `doc/questions/A72` rules that such a quantity is chosen, written down as this
/// program's and reported as ours (ADR 1299) — so the page moved to carries a sentence naming
/// the style and the choice, beside the transition a host draws.
#[test]
fn a_transition_drawn_at_a_chosen_quantity_says_the_quantity_is_ours() {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Trans << /S /Blinds >> >>\nendobj\n";
    let mut viewer = Viewer::new(200, 100, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: assemble(body).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    // §12.4.4.1's advance timing is a presentation's, so the window says it is presenting (ADR
    // 1702).
    viewer
        .handle(Command::Present(viewer_core::PresentationMode::On))
        .for_each(drop);
    let advanced: Vec<Event> = viewer.handle(Command::Tick { millis: 1100 }).collect();
    let said = advanced
        .iter()
        .find_map(|event| match event {
            Event::Reported { notes, page, .. } => Some((notes.join(" "), *page)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a chosen quantity is reported: {advanced:?}"));
    assert!(
        said.0.contains("/Blinds") && said.0.contains("this program's own"),
        "{said:?}"
    );
    assert_eq!(said.1, Some(1), "about the page it was moving to");
    // And the transition is raised beside it, for the host to draw.
    assert!(
        advanced
            .iter()
            .any(|event| matches!(event, Event::Transition { .. })),
        "{advanced:?}"
    );
}

/// A style this reader *does* draw, asked for in a direction Table 164 does not give it.
///
/// The same trap 5 obligation one step in from the test above: a report keyed on the style,
/// which is `Wipe` and is shaped, would say nothing while the frame is refused for the
/// direction. Table 164 gives `Wipe` the four quarter turns and reserves 315 to `Glitter`, so a
/// `Wipe` at 315 is a direction the table does not send that effect in — and `viewer_core::
/// transition` shapes no frame for it, which is what makes the sentence owed.
#[test]
fn a_direction_the_table_does_not_give_a_style_is_named_rather_than_cut() {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Trans << /S /Wipe /Di 315 >> >>\nendobj\n";
    let mut viewer = Viewer::new(200, 100, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: assemble(body).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    // §12.4.4.1's advance timing is a presentation's, so the window says it is presenting (ADR
    // 1702).
    viewer
        .handle(Command::Present(viewer_core::PresentationMode::On))
        .for_each(drop);
    let advanced: Vec<Event> = viewer.handle(Command::Tick { millis: 1100 }).collect();
    let said = advanced
        .iter()
        .find_map(|event| match event {
            Event::Reported { notes, page, .. } => Some((notes.join(" "), *page)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a direction with no frames is reported: {advanced:?}"));
    assert!(
        said.0.contains("/Wipe") && said.0.contains("315"),
        "{said:?}"
    );
    assert_eq!(said.1, Some(1), "about the page it was moving to");
    // And the transition is still raised, because a host that can draw it is not this one.
    assert!(
        advanced
            .iter()
            .any(|event| matches!(event, Event::Transition { .. })),
        "{advanced:?}"
    );
}

/// Two pages of one flat colour each, the second stating a `/Trans`, both stating a `/Dur`.
///
/// A transition is a picture *between two pages*, so the fixture's whole job is to make the two
/// distinguishable by a pixel: page one is red and page two is blue, and neither draws anything
/// else. §12.4.4.1's `/Trans` is on the page arrived at — "the transition style that shall be
/// used when moving to this page from another" — so the `Wipe` belongs to page two.
///
/// `/Di 0` is Table 164's "[l]eft to right", which is the direction the assertion reads.
fn two_coloured_pages() -> Vec<u8> {
    let red = "1 0 0 rg 0 0 200 100 re f";
    let blue = "0 0 1 rg 0 0 200 100 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 \
         /Contents 5 0 R >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 \
         /Trans << /Type /Trans /S /Wipe /D 2 /Di 0 >> /Contents 6 0 R >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{red}\nendstream\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{blue}\nendstream\nendobj\n",
        red.len(),
        blue.len()
    );
    assemble(&body)
}

/// Wraps hand-written objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A three-page document whose every page states §12.4.4.1's `/Dur 1`.
fn with_durations() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 \
         /Trans << /S /Split >> >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 \
         /Trans << /S /Wipe >> >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Dur 1 >>\nendobj\n";
    assemble(body)
}

/// §12.3.3's outline activates, and the index it lands on is the page tree's.
///
/// `Command::Activate` exists because a host cannot do this itself twice over: §12.3.2.2's
/// target is a page *object*, and turning one into an index is a walk of the page tree; and
/// Table 151's `/A` may be any of §12.6's types and a whole `/Next` chain of them. So the check
/// walks the tree **here**, by `/Kids`, rather than asking `pdf_model::Pages` — a test that
/// resolved the destination through the same function the command uses would agree with itself.
#[test]
fn an_outline_item_goes_to_the_page_its_destination_names() {
    let document = pdf_syntax::Document::open(specification_bytes()).expect("a committed PDF");
    let pages = page_objects(&document);
    assert_eq!(pages.len(), PAGES, "the tree walk found every page");

    let (mut viewer, _) = opened(800, 1000);
    let Answer::Outline(outline) = viewer.query(Query::Outline) else {
        panic!("the note has a §12.3.3 outline");
    };
    // Flattened, because what a panel shows is the whole tree and what a click sends is one
    // item's object whatever its depth.
    let mut wanted: Vec<(String, pdf_syntax::ObjectId, usize)> = Vec::new();
    let mut stack: Vec<&pdf_model::outline::Item> = outline.items.iter().rev().collect();
    while let Some(item) = stack.pop() {
        if let Some(destination) = item.destination
            && let pdf_model::destination::Target::Object(page) = destination.target
            && let Some(index) = pages.iter().position(|candidate| *candidate == page)
        {
            wanted.push((item.title.clone(), item.id, index));
        }
        stack.extend(item.children.iter().rev());
    }
    assert!(
        wanted.iter().any(|(_, _, index)| *index > 0),
        "every item points at page one, so nothing here would move"
    );

    for (title, id, index) in wanted {
        viewer
            .handle(Command::GoTo(PageTarget::First))
            .for_each(drop);
        viewer.handle(Command::Activate(id)).for_each(drop);
        let Answer::Page { index: at, .. } = viewer.query(Query::CurrentPage) else {
            panic!("a document is open");
        };
        assert_eq!(at, index, "{title:?}");
    }

    // An object that is not an outline item activates nothing and says nothing: it is the host
    // that named the wrong thing, and `Event::Reported` is for what the *document* could not do.
    viewer
        .handle(Command::GoTo(PageTarget::Last))
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(999_999, 0)))
        .collect();
    assert!(events.is_empty(), "{events:?}");
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        panic!("a document is open");
    };
    assert_eq!(index, PAGES - 1, "nothing moved");
}

/// §12.3.3's other half: an item whose `/A` is a URI hands the URI over.
///
/// The sentence is one sentence — "jump to a destination **or trigger an action** associated
/// with the item" — and the action happens, not only the jump (ADR 0144). Seven
/// corpus outline items over three documents carry a `/URI` action; this is one of them, and
/// what it proves is that the action path a *link* takes is the one an outline item takes.
#[test]
fn an_outline_item_whose_action_is_a_uri_hands_it_over() {
    let Some(bytes) = corpus_bytes("issue3214.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Outline(outline) = viewer.query(Query::Outline) else {
        panic!("the fixture has an outline");
    };
    let mut items: Vec<(String, pdf_syntax::ObjectId)> = Vec::new();
    let mut stack: Vec<&pdf_model::outline::Item> = outline.items.iter().rev().collect();
    while let Some(item) = stack.pop() {
        items.push((item.title.clone(), item.id));
        stack.extend(item.children.iter().rev());
    }
    assert!(!items.is_empty(), "the fixture states items");

    let mut opened: Vec<String> = Vec::new();
    for (_, id) in items {
        for event in viewer.handle(Command::Activate(id)) {
            if let Event::OpenUri { uri, .. } = event {
                opened.push(uri);
            }
        }
    }
    assert!(
        !opened.is_empty(),
        "no outline item in this document handed over a URI"
    );
}

/// Every page object of a document, in order, by walking `/Kids` from the catalog.
///
/// Deliberately not `pdf_model::Pages`: see the caller.
fn page_objects(document: &pdf_syntax::Document) -> Vec<pdf_syntax::ObjectId> {
    fn descend(
        document: &pdf_syntax::Document,
        node: &pdf_syntax::Dictionary,
        depth: usize,
        out: &mut Vec<pdf_syntax::ObjectId>,
    ) {
        if depth > 32 {
            return;
        }
        let kids = document.get_key(node, "Kids");
        let Some(kids) = kids.as_array() else {
            return;
        };
        for kid in kids {
            let Some(id) = kid.as_reference() else {
                continue;
            };
            let child = document.get(id);
            let Some(child) = child.as_dict() else {
                continue;
            };
            if child.get("Kids").is_some() {
                descend(document, child, depth.saturating_add(1), out);
            } else {
                out.push(id);
            }
        }
    }
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "Pages");
    let mut out = Vec::new();
    if let Some(root) = root.as_dict() {
        descend(document, root, 0, &mut out);
    }
    out
}

/// §7.11.4: an embedded file's bytes come out of the document, decoded.
///
/// The clause is the one part of §7.11 that needs no filesystem — "the bytes are inside the
/// document" — and this crate hands one over rather than only listing them (ADR 0145). What the
/// *host* does with them is rule 2's business and not this test's.
///
/// The check is against the file's own content rather than against a length: an extraction that
/// handed back the still-deflated stream would be the right number of nothing.
#[test]
fn an_embedded_file_comes_out_of_the_document() {
    let Some(bytes) = corpus_bytes("attachment.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Attachments(files) = viewer.query(Query::Attachments) else {
        panic!("the fixture embeds a file");
    };
    let [file] = files.as_slice() else {
        panic!("one embedded file, not {}", files.len());
    };
    let (key, claimed) = (file.name.clone(), file.size);

    let events: Vec<_> = viewer.handle(Command::Extract { name: key }).collect();
    let [
        Event::Extracted {
            asked, name, bytes, ..
        },
    ] = events.as_slice()
    else {
        panic!("one extraction, not {events:?}");
    };
    // A person pressed something, which is what lets a host write the file to disk without asking
    // again — Annex O's `ef` is the other provenance and `tests/fragments.rs` holds that end.
    assert_eq!(*asked, viewer_core::Extraction::Asked);
    assert_eq!(name, "foo.txt", "Table 43's own name for the file");
    assert_eq!(
        String::from_utf8_lossy(bytes),
        "bar baz \n",
        "the file itself, with §7.4's filters undone"
    );
    // Table 45's `/Size` is "the size of the uncompressed embedded file, in bytes" — the
    // document's claim, and here is the one place this tree can check one against a measurement.
    assert_eq!(
        claimed.map(usize::try_from),
        Some(Ok(bytes.len())),
        "the document's stated size and the bytes disagree"
    );

    // A name the tree does not hold is reported rather than swallowed: a click that produced
    // nothing and said nothing would be indistinguishable from one that worked.
    let events: Vec<_> = viewer
        .handle(Command::Extract {
            name: "nothing.txt".to_owned(),
        })
        .collect();
    assert!(
        matches!(events.as_slice(), [Event::Reported { .. }]),
        "{events:?}"
    );
}

/// §12.5.6.15: clicking a file attachment annotation extracts the file it attaches.
///
/// §12.5.1 says an activated annotation "exhibits its associated object, such as by opening a
/// popup window displaying a text note", and §12.5.6.15 says what a file attachment
/// annotation's associated object is and what activating one does: "activating the annotation
/// extracts the embedded file and gives the user an opportunity to view it or store it in the
/// file system". Until ADR 0295 nothing in this tree read Table 187's required `/FS` for its own
/// clause — the icon was drawn and the file behind it was unreachable, because the only list
/// this program built came from §7.7.4's `/EmbeddedFiles` tree and this document has no name
/// dictionary at all.
///
/// It is the only such document in the 974 (`pdf-model --example file_attachment_census`), and
/// ISO 32000-2's own PDF has six.
#[test]
fn a_click_on_a_file_attachment_annotation_extracts_its_file() {
    let Some(bytes) = corpus_bytes("annotation-fileattachment.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    // The annotation's own `/Rect`, on a page 841.92 units tall.
    let on_paperclip = device_point(&viewer, [70.7023, 724.338, 90.7023, 748.338], 841.92);
    viewer
        .handle(Command::Pointer {
            at: on_paperclip,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_paperclip,
            action: PointerAction::Released,
        })
        .collect();
    let extracted = events.iter().find_map(|event| match event {
        Event::Extracted { name, bytes, .. } => Some((name.clone(), bytes.clone())),
        _ => None,
    });
    let Some((name, bytes)) = extracted else {
        panic!("the click extracts the file, and produced {events:?}");
    };
    assert_eq!(name, "Test.txt", "Table 43's own name for the file");
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        "Test attachment",
        "the file itself, with §7.4's filters undone"
    );
    // And this corpus's only witness to a rule `pdf-model` had only fixtures for: Table 45's
    // `/CheckSum` is "a 16-byte string" and this file's is a UTF-16BE text string beginning with
    // a byte order mark, which is the producer having written the MD5 digest as text. A checksum
    // stated wrongly is not a checksum absent, so it is reported — and the bytes still come,
    // because the clause says the entry "is strictly a checksum, and is not used for security
    // purposes".
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. } if notes.iter().any(|note| note.contains("MD5 checksum"))
        )),
        "{events:?}"
    );

    // A click somewhere else on the page extracts nothing: the file crosses because the
    // annotation was activated, not because the document carries it.
    viewer
        .handle(Command::Pointer {
            at: (400.0, 400.0),
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: (400.0, 400.0),
            action: PointerAction::Released,
        })
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Extracted { .. })),
        "{events:?}"
    );
}

/// A one-page document whose `Square` annotation associates a file through §14.13.9's `/AF`.
///
/// Hand-built, and it says so (trap 8): `associated_file_census` counts **0** annotations stating
/// an `/AF` over the 1479 curated documents, so the world's witness is not this corpus's and a
/// fixture is the only way to exercise the clause. The annotation is deliberately *not* a
/// `FileAttachment`, because §14.13.9 puts no condition on the subtype and §12.5.6.15's own `/FS`
/// is the other route.
fn with_an_associated_file() -> Vec<u8> {
    let payload = "formula data";
    let appearance = "0 0 1 rg 0 0 60 60 re f";
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [5 0 R 9 0 R] >>".to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Square /P 3 0 R /Rect [20 20 80 80] /F 4 /AF [6 0 R] /AP << /N 8 0 R >> >>".to_owned(),
        "<< /Type /Filespec /F (formula.txt) /UF (formula.txt) /AFRelationship /Supplement /EF << /F 7 0 R >> >>".to_owned(),
        format!("<< /Type /EmbeddedFile /Subtype /text#2Fplain /Params << /ModDate (D:20260501000000Z) /Size {} >> /Length {} >>\nstream\n{payload}\nendstream", payload.len(), payload.len()),
        format!("<< /Type /XObject /Subtype /Form /BBox [0 0 60 60] /Resources << >> /Length {} >>\nstream\n{appearance}\nendstream", appearance.len()),
        "<< /Type /Annot /Subtype /Square /P 3 0 R /Rect [120 20 180 80] /F 4 /AP << /N 8 0 R >> >>".to_owned(),
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{body}\nendobj", i.saturating_add(1));
    }
    let xref = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0123456789abcdef0123456789abcdef> <fedcba9876543210fedcba9876543210>] >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §14.13.9: activating an annotation produces the files its `/AF` associates with it.
///
/// > To associate files with annotations, the annotation dictionary shall contain an AF entry
/// > which represents the associated files for that annotation.
///
/// That sentence is a writer's; what makes it a reader's is §12.5.1, which says what activating an
/// annotation does with what belongs to it — "it exhibits its associated object" — under a *such
/// as* that gives examples rather than a closed list. So `attachment::associated` is handed the
/// annotation (ADR 1065): otherwise a document whose only route to a payload is an annotation's
/// `/AF` carries a file no host can reach.
///
/// A click on a neighboring annotation without AF is the control, because a file that crossed because the
/// document carries it rather than because the annotation was activated would pass the first half
/// of this on its own.
#[test]
fn a_click_on_an_annotation_produces_the_files_it_associates() {
    let bytes = with_an_associated_file();
    let syntax = pdf_syntax::Document::open(bytes.clone()).expect("exact-xref PDF 2.0 fixture");
    assert!(!syntax.was_recovered());
    let mut viewer = Viewer::new(400, 300, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let on_square = device_point(&viewer, [20.0, 20.0, 80.0, 80.0], 100.0);
    viewer
        .handle(Command::Pointer {
            at: on_square,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: on_square,
            action: PointerAction::Released,
        })
        .collect();
    let extracted: Vec<(String, Vec<u8>)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Extracted { name, bytes, .. } => Some((name.clone(), bytes.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(extracted.len(), 1, "one /AF entry, one file: {events:?}");
    assert_eq!(extracted[0].0, "formula.txt", "§7.11.3's own name for it");
    assert_eq!(String::from_utf8_lossy(&extracted[0].1), "formula data");

    // A second real annotation has no AF, so hit testing alone cannot cause extraction.
    let elsewhere = device_point(&viewer, [120.0, 20.0, 180.0, 80.0], 100.0);
    viewer
        .handle(Command::Pointer {
            at: elsewhere,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at: elsewhere,
            action: PointerAction::Released,
        })
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Extracted { .. })),
        "the file crosses because the annotation was activated: {events:?}"
    );
}

/// Table 29's `/PageMode` reaches a host, which is what makes three of its six values mean
/// anything.
///
/// The entry names *panels* — `UseOutlines` shows the document outline, `UseOC` the optional
/// content group panel, `UseAttachments` the attachments panel (ADRs 0142 and 0143). This checks
/// the
/// answer rather than the panel, because the panel is `viewer-ui`'s and the query is the
/// boundary.
#[test]
fn the_catalog_says_which_panel_a_host_should_open() {
    use pdf_model::viewer_preferences::{PageLayout, PageMode};

    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: specification_bytes().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    // The committed note asks for both: its outline panel, and one continuous column of pages.
    // The second is a layout this window does not have and says so once — a document asking for
    // something and getting silence is trap 5 in an interface.
    let Answer::Opening(opening) = viewer.query(Query::Opening) else {
        panic!("a document is open");
    };
    assert_eq!(
        opening.mode,
        PageMode::UseOutlines,
        "this document asks for the outline panel"
    );
    assert_eq!(opening.layout, PageLayout::OneColumn);

    // A document stating neither gets Table 29's own defaults rather than an absence.
    let mut plain = Viewer::new(800, 1000, 1.0);
    plain
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_durations().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Opening(opening) = plain.query(Query::Opening) else {
        panic!("a document is open");
    };
    assert_eq!(
        (opening.mode, opening.layout),
        (PageMode::UseNone, PageLayout::SinglePage)
    );

    // The reader's own arrangement stands where the catalog states none, and gives way to one it
    // does state (§7.7.2, Table 29).
    for (bytes, laid_out) in [
        (with_durations(), PageLayout::TwoColumnRight),
        (specification_bytes(), PageLayout::OneColumn),
    ] {
        let mut kept = Viewer::new(800, 1000, 1.0);
        kept.handle(Command::LayoutWhereUnstated(PageLayout::TwoColumnRight))
            .for_each(drop);
        kept.handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
        let Answer::Opening(opening) = kept.query(Query::Opening) else {
            panic!("a document is open");
        };
        assert_eq!(opening.layout, laid_out);
    }

    // And nothing is answered for a viewer with no document, which is the same answer every
    // other query gives.
    let empty = Viewer::new(800, 1000, 1.0);
    assert!(matches!(empty.query(Query::Opening), Answer::None));
}

/// §14.3.3's `/Info` reaches a host, and so does §14.3.2's XMP (ADR 0186).
///
/// The second half is the point. Table 349's every text entry carries a NOTE naming an XMP
/// counterpart and §12.2's `/DisplayDocTitle` names `dc:title` outright, so a host titling a
/// window needs the *stream's* answer and not the dictionary's — which is what this query now
/// carries. **The variant changed shape rather than gaining a message** (`metadata_stream: bool`
/// became the packet itself), and nothing in this vocabulary being `#[non_exhaustive]` is what
/// made every consumer fail to compile until it was read. ADR 0186.
#[test]
fn a_document_hands_over_what_it_says_about_itself() {
    let (viewer, _) = opened(800, 1000);
    let Answer::Properties {
        information,
        metadata,
    } = viewer.query(Query::Properties)
    else {
        panic!("a document is open");
    };
    assert_eq!(
        information.producer.as_deref(),
        Some("Adobe PDF Library 15.0"),
        "Table 349's /Producer, as the committed note states it"
    );
    assert_eq!(
        information.created_date().map(|date| date.year),
        Some(2018),
        "§7.9.4's date parses out of what the file wrote"
    );
    let xmp = metadata
        .expect("this document carries §14.3.2's stream")
        .expect("and it is well-formed XMP");
    assert_eq!(
        xmp.producer(),
        information.producer.as_deref(),
        "Table 349's NOTE pairs /Producer with pdf:Producer, and this file states both"
    );
    assert!(
        xmp.title().is_some(),
        "and a dc:title, which is what §12.2's /DisplayDocTitle names"
    );

    // A document that states nothing says nothing, which is 454 of the 964 corpus documents that
    // open — an absent `/Info` is what §14.3.3 calls optional, not a failure.
    let mut plain = Viewer::new(800, 1000, 1.0);
    plain
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_durations().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Properties {
        information,
        metadata,
    } = plain.query(Query::Properties)
    else {
        panic!("a document is open");
    };
    assert!(information.is_empty());
    assert!(
        metadata.is_none(),
        "no /Metadata is `None`, which is not the same answer as a stream that would not read"
    );
}

/// §12.6.3: the pointer raises Table 197's events, which is the half this crate could not do.
///
/// The clause's data and its execution are the model's — `action::for_annotation` reads the
/// table and `ViewState::perform_all` performs it — and `Command::Pointer` is what raises the
/// events (ADR 0117).
///
/// The fixture is a widget whose `/AA` switches an optional content group: `/E` on, `/X` off,
/// `/D` on again. That makes the *page* the assertion — a layer's state decides what is drawn —
/// rather than anything about the event plumbing, which is what would still pass if the actions
/// were read and dropped.
#[test]
fn the_pointer_raises_table_197s_events() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_triggers().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert_eq!(
        marks(&opened),
        Some(0),
        "the layer opens off, so the page draws nothing"
    );

    // The page is 100 × 100 in a 400 × 400 viewport, and the widget is its bottom-left quarter.
    // The points are taken from the *document* through the geometry the viewer reports, which is
    // trap 12a's rule: a point taken from the code under test would follow it into its own
    // mirror.
    let inside = device_point(&viewer, [10.0, 10.0, 30.0, 30.0], 100.0);
    let outside = device_point(&viewer, [70.0, 70.0, 90.0, 90.0], 100.0);

    let moved = |viewer: &mut Viewer, at| {
        let events: Vec<Event> = viewer
            .handle(Command::Pointer {
                at,
                action: PointerAction::Moved,
            })
            .collect();
        marks(&events)
    };

    assert_eq!(
        moved(&mut viewer, inside),
        Some(1),
        "`/E` switched the layer on, so the page has a mark"
    );
    assert_eq!(
        moved(&mut viewer, inside),
        None,
        "the cursor is still inside, so nothing is entered again"
    );
    assert_eq!(
        moved(&mut viewer, outside),
        Some(0),
        "`/X` switched it off again"
    );

    let pressed: Vec<Event> = viewer
        .handle(Command::Pointer {
            at: inside,
            action: PointerAction::Pressed,
        })
        .collect();
    assert_eq!(
        marks(&pressed),
        Some(1),
        "`/D` switched it on; the press may not also enter, which §12.6.3's first constraint \
         forbids while the button is down"
    );
}

/// §12.6.3's constraints on the four mouse events, which are not in Table 197 and bind it.
///
/// The table says when each event happens; the paragraph after Table 200 says when it may not.
/// Three of the four are about this test:
///
/// > - An E (enter) event may occur only when the mouse button is up.
/// > - An X (exit) event may not occur without a preceding E event.
/// > - A U (up) event may not occur without preceding E and D events.
///
/// Both halves below go wrong when Table 197's own sentence is read as the whole condition
/// (ADR 1079): a cursor dragged into an annotation would raise `/E` with the button held down,
/// and a release inside an annotation would raise `/U` whether or not that annotation had ever
/// seen a press — a document could then act on a click it never received.
///
/// The fourth constraint needs no test of its own: `over` is the topmost annotation under the
/// cursor rather than a set, so entering one nested in another changes it, and the `/X` the
/// clause requires for the first is the one that pair already raises.
#[test]
fn a_press_may_not_enter_and_a_release_needs_its_own_press() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_mouse_triggers().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);

    // The annotation is the page's bottom-left quarter; the other point is outside it.
    let inside = device_point(&viewer, [10.0, 10.0, 30.0, 30.0], 100.0);
    let outside = device_point(&viewer, [70.0, 70.0, 90.0, 90.0], 100.0);
    let pointer = |viewer: &mut Viewer, at, action| {
        let events: Vec<Event> = viewer.handle(Command::Pointer { at, action }).collect();
        uris(&events)
    };

    // A click made of the whole gesture: the cursor arrives with the button up, presses and
    // lets go, so `/U` has the `/E` and the `/D` the clause requires before it.
    assert_eq!(
        pointer(&mut viewer, inside, PointerAction::Moved),
        ["https://example.invalid/enter"],
    );
    assert_eq!(
        pointer(&mut viewer, inside, PointerAction::Pressed),
        ["https://example.invalid/down"],
    );
    assert_eq!(
        pointer(&mut viewer, inside, PointerAction::Released),
        ["https://example.invalid/up"],
    );
    assert_eq!(
        pointer(&mut viewer, outside, PointerAction::Moved),
        ["https://example.invalid/exit"],
    );

    // And the same annotation reached the other way: the button goes down outside it and the
    // cursor is dragged in. No `/E` may occur while it is held, and the release that follows has
    // no `/D` of its own to stand on, so `/U` may not occur either — what arrives is the entry
    // the first constraint postponed until the button came up, and nothing else.
    assert_eq!(
        pointer(&mut viewer, outside, PointerAction::Pressed),
        Vec::<String>::new(),
        "nothing is under the press"
    );
    assert_eq!(
        pointer(&mut viewer, inside, PointerAction::Dragged),
        Vec::<String>::new(),
        "an E event may occur only when the mouse button is up",
    );
    assert_eq!(
        pointer(&mut viewer, inside, PointerAction::Released),
        ["https://example.invalid/enter"],
        "the entry, now that the button is up; and no U, which had no preceding D",
    );
}

/// §12.6.3's `/Fo` and `/Bl`, the last two of Table 197's ten this program did not raise.
///
/// Both entries are
///
/// > (Optional; PDF 1.2; widget annotations only)
///
/// and the standard says what happens when an annotation "receives the input focus" and nothing
/// whatever about how it comes to. So **a press inside a widget's active area gives it the
/// focus, and a press anywhere else takes it away** — a choice, and the one every pointing
/// interface makes, recorded the same way "a press dragged off a link does not activate it" is.
///
/// `doc/todo/25` recorded these two as wanting "keyboard focus, which `viewer-core` does not
/// have — there is no focus model in `Command` at all", which reads as a vocabulary problem and
/// is not one: focus arrives through the pointer this program already has, and what a keyboard
/// would add is Table 31's `/Tabs` *order*, which is a different clause.
///
/// The fixture is two annotations — a widget whose `/Fo` switches a layer on and whose `/Bl`
/// switches it off, and a link beside it that is not a widget — so the assertion is the page.
#[test]
fn a_press_gives_a_widget_the_focus_and_a_press_elsewhere_takes_it_away() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_focus_triggers().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert_eq!(marks(&opened), Some(0), "the layer opens off");

    let widget = device_point(&viewer, [10.0, 10.0, 30.0, 30.0], 100.0);
    let link = device_point(&viewer, [60.0, 60.0, 90.0, 90.0], 100.0);
    let press = |viewer: &mut Viewer, at| {
        let events: Vec<Event> = viewer
            .handle(Command::Pointer {
                at,
                action: PointerAction::Pressed,
            })
            .collect();
        marks(&events)
    };

    assert_eq!(press(&mut viewer, widget), Some(1), "`/Fo` switched it on");
    assert_eq!(
        press(&mut viewer, widget),
        None,
        "the widget already has the focus, so nothing is received again"
    );
    assert_eq!(
        press(&mut viewer, link),
        Some(0),
        "a press on something that is not a widget blurs it, and `/Bl` switched it off"
    );

    // And a page turned takes the focus with it, wherever the pointer is.
    assert_eq!(press(&mut viewer, widget), Some(1), "focused again");
    let turned: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    assert!(
        turned
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. })),
        "{turned:?}"
    );
    let back: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Previous)).collect();
    assert_eq!(
        marks(&back),
        Some(0),
        "the widget lost the focus when its page did, so `/Bl` switched the layer off"
    );
}

/// Two pages; the first holds a widget stating §12.6.3's `/Fo` and `/Bl`, and a link beside it.
fn with_focus_triggers() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "/OC /L1 BDC 20 20 10 10 re f EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R \
         /OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [5 0 R 10 0 R] /Resources << /Properties << /L1 6 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 50 50] /F 4 \
         /AA << /Fo 7 0 R /Bl 8 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (layer) >>\nendobj\n\
         7 0 obj\n<< /S /SetOCGState /State [/ON 6 0 R] >>\nendobj\n\
         8 0 obj\n<< /S /SetOCGState /State [/OFF 6 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>\nendobj\n\
         10 0 obj\n<< /Type /Annot /Subtype /Link /Rect [55 55 95 95] /F 4 >>\nendobj\n",
        content.len().saturating_add(1),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// How many commands the render these events asked for holds, if they asked for one.
///
/// The *page* is the assertion — a layer's state decides what is drawn — rather than anything
/// about the event plumbing, which is what would still pass if the actions were read and
/// dropped.
fn marks(events: &[Event]) -> Option<usize> {
    events.iter().rev().find_map(|event| match event {
        Event::NeedsRender(request) => Some(request.list.commands().len()),
        _ => None,
    })
}

/// A page whose one annotation names each of §12.6.3's four mouse events in its own URI.
///
/// A URI action rather than a layer switch because the assertion here is *which* event occurred
/// and in what order, and a layer is one bit: `with_triggers`'s fixture switches the same group
/// on for both `/E` and `/D`, so a page drawn after either is the same page. `Event::OpenUri`
/// carries the document's own string, so an enter that happened when the clause forbids one is
/// legible as itself.
///
/// The page states no text, which is what makes the second half of
/// `a_press_may_not_enter_and_a_release_needs_its_own_press` measure a clause rather than the
/// selection: a drag across a page with nothing to select leaves `clicked` true, so the `/U` that
/// does not arrive is §12.6.3's third constraint and not "a drag is not a click".
fn with_mouse_triggers() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "20 20 10 10 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [5 0 R] /Resources << >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 50 50] /F 4 \
         /AA << /E 6 0 R /X 7 0 R /D 8 0 R /U 9 0 R >> >>\nendobj\n\
         6 0 obj\n<< /S /URI /URI (https://example.invalid/enter) >>\nendobj\n\
         7 0 obj\n<< /S /URI /URI (https://example.invalid/exit) >>\nendobj\n\
         8 0 obj\n<< /S /URI /URI (https://example.invalid/down) >>\nendobj\n\
         9 0 obj\n<< /S /URI /URI (https://example.invalid/up) >>\nendobj\n",
        content.len().saturating_add(1),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A page whose one widget states §12.6.3's `/E`, `/X` and `/D`, each switching a layer.
fn with_triggers() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "/OC /L1 BDC 20 20 10 10 re f EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R \
         /OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [5 0 R] /Resources << /Properties << /L1 6 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 50 50] /F 4 \
         /AA << /E 7 0 R /X 8 0 R /D 7 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (layer) >>\nendobj\n\
         7 0 obj\n<< /S /SetOCGState /State [/ON 6 0 R] >>\nendobj\n\
         8 0 obj\n<< /S /SetOCGState /State [/OFF 6 0 R] >>\nendobj\n",
        content.len().saturating_add(1),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A one-page fixture whose catalog `/OpenAction` states the destination given.
///
/// Written out by hand so that the destination array is legible as PDF: what is under test is
/// this crate's reading of Table 149, and a fixture built by our own code would share any
/// misreading of it. The page is 600×800 with content in one corner, so a `/FitB` has something
/// smaller than the page to fit.
fn with_open_action(destination: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let content = "0 0 1 rg 100 600 200 100 re f\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OpenAction {destination} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
        content.len()
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Opens that fixture into a 300×400 viewport and answers with the page's geometry.
fn geometry_for(destination: &str) -> viewer_core::PageGeometry {
    geometry_in(destination, 300, 400)
}

/// The same, into a viewport of the given size.
fn geometry_in(destination: &str, width: u32, height: u32) -> viewer_core::PageGeometry {
    let mut viewer = Viewer::new(width, height, 1.0);
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_open_action(destination).into(),
            password: None,
            fragment: None,
        })
        .count();
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    geometry
}

/// ISO 32000-2 §12.3.2.1's other two items, which this crate answered with nothing until now.
///
/// > A destination defines a particular view of a document, consisting of the following items:
/// >
/// > - The page of the document that shall be displayed
/// > - The location of the document window on that page
/// > - The magnification (zoom) factor
///
/// The page is computed from the file. The other two need a window with scrolling and zoom,
/// which this program has. ADR 0162.
///
/// The fixture is a 600×800 page in a 300×400 viewport, so a fit is 0.5 and every number below
/// is checkable by hand.
#[test]
fn an_open_action_states_where_to_look_at_the_page_and_how_large() {
    // `/Fit`: the whole page, both directions. 300/600 and 400/800 both give 0.5.
    let fit = geometry_for("[3 0 R /Fit]");
    assert!(
        (fit.scale - 0.5).abs() < 1e-3,
        "the whole page fits at half size, got {}",
        fit.scale
    );

    // `/FitH` needs a window the page does not already fit vertically, or there is nothing to
    // scroll: 300x200, where fitting the 600-wide page gives 0.5 and a 400-tall raster.
    //
    // `/FitH 800` puts user-space y 800 — the page's top — at the window's top, which is an
    // origin of zero rather than the centring a smaller page would get.
    let fit_h = geometry_in("[3 0 R /FitH 800]", 300, 200);
    assert!((fit_h.scale - 0.5).abs() < 1e-3, "{}", fit_h.scale);
    assert!(
        fit_h.origin.1.abs() < 1.0,
        "the top of the page is at the top of the window, got {:?}",
        fit_h.origin
    );

    // `/FitH 400`: the same magnification, with the middle of the page at the window's top —
    // 400 user units down from the top, at half size, is 200 device pixels of scroll.
    let middle = geometry_in("[3 0 R /FitH 400]", 300, 200);
    assert!(
        (middle.origin.1 + 200.0).abs() < 2.0,
        "half way down the page, got {:?}",
        middle.origin
    );

    // `/XYZ` states its own magnification, and a zoom of 1 is 72 dpi — one device pixel per
    // user space unit, whatever the window is.
    let xyz = geometry_for("[3 0 R /XYZ 0 800 1]");
    assert!(
        (xyz.scale - 1.0).abs() < 1e-3,
        "a zoom of 1 is actual size, got {}",
        xyz.scale
    );
    assert_eq!(
        (xyz.width, xyz.height),
        (600, 800),
        "and the raster is the page's own size"
    );

    // `/FitR`: a 200x100 rectangle in a 300x400 window fits at 1.5 — the width decides, because
    // 400/100 would be 4. EC3 #536 makes the FitR smaller-factor/centering sentence a
    // SHOULD recommendation for interactive processors; this assertion checks that recommended
    // result. The separate FitB row retains its unamended centering instruction.
    // The 150-pixel rectangle leaves 250 pixels: 125 above it, so origin y=-150+125=-25.
    let same_aspect = geometry_in("[3 0 R /FitR 100 600 300 700]", 300, 150);
    assert!((same_aspect.scale - 1.5).abs() < 1e-3);
    assert!((same_aspect.origin.0 + 150.0).abs() < 1.0);
    assert!((same_aspect.origin.1 + 150.0).abs() < 1.0);
    let fit_r = geometry_for("[3 0 R /FitR 100 600 300 700]");
    assert!(
        (fit_r.scale - 1.5).abs() < 1e-2,
        "the narrower fit decides, got {}",
        fit_r.scale
    );
    assert!(
        (fit_r.origin.0 + 150.0).abs() < 2.0 && (fit_r.origin.1 + 25.0).abs() < 2.0,
        "the rectangle is centered vertically, got {:?}",
        fit_r.origin
    );

    // `/FitB`: the same again for "the smallest rectangle enclosing all of its contents", which
    // no page dictionary states. The fixture's one rectangle is 200x100 at (100, 600), so this
    // must land where `/FitR` over the same box did.
    let fit_b = geometry_for("[3 0 R /FitB]");
    assert!(
        (fit_b.scale - fit_r.scale).abs() < 1e-2,
        "the content box is the rectangle, got {} against {}",
        fit_b.scale,
        fit_r.scale
    );
}

/// A destination with no magnification leaves the one in force, which is Table 149's own rule.
///
/// ISO 32000-2 §12.3.2.2, Table 149:
///
/// > A null value for any of the parameters left , top , or zoom specifies that the current
/// > value of that parameter shall be retained unchanged.
///
/// So the two `null`s and the omitted zoom below must each change nothing about the scale, while
/// still moving the window — which is the distinction that makes this worth its own test: a
/// reading that treated an absent parameter as a zero would fit the page instead.
#[test]
fn a_destinations_null_parameters_leave_what_they_do_not_state() {
    let stated = geometry_for("[3 0 R /XYZ 0 800 2]");
    assert!((stated.scale - 2.0).abs() < 1e-3, "{}", stated.scale);

    let no_zoom = geometry_for("[3 0 R /XYZ 0 800 null]");
    let fitted = geometry_for("[3 0 R /Fit]");
    assert!(
        (no_zoom.scale - fitted.scale).abs() < 1e-3,
        "a null zoom keeps the one the document opened at, got {} against {}",
        no_zoom.scale,
        fitted.scale
    );

    // "A zoom value of 0 has the same meaning as a null value."
    let zero = geometry_for("[3 0 R /XYZ 0 800 0]");
    assert!((zero.scale - fitted.scale).abs() < 1e-3, "{}", zero.scale);
}

/// A three-page fixture whose annotations and pages carry §12.6.3's page-scoped triggers.
///
/// Each event performs a `/URI` action naming itself, because a URI is the one action this crate
/// hands *out* rather than acting on — so the events arrive in `Event::OpenUri` in the order they
/// were raised, which is what this test is about.
fn with_page_triggers() -> Vec<u8> {
    use std::fmt::Write as _;

    let page = |number: usize, object: usize, annot: usize| {
        format!(
            "{object} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << >> /Annots [{annot} 0 R] \
             /AA << /O << /S /URI /URI (page{number}-O) >> \
             /C << /S /URI /URI (page{number}-C) >> >> >>\nendobj\n\
             {annot} 0 obj\n<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] \
             /AA << /PO << /S /URI /URI (page{number}-PO) >> \
             /PC << /S /URI /URI (page{number}-PC) >> \
             /PV << /S /URI /URI (page{number}-PV) >> \
             /PI << /S /URI /URI (page{number}-PI) >> >> >>\nendobj\n"
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>\nendobj\n\
         {}{}{}",
        page(1, 3, 4),
        page(2, 5, 6),
        page(3, 7, 8)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The URIs these events handed out, in order.
fn uris(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::OpenUri { uri, .. } => Some(uri.clone()),
            _ => None,
        })
        .collect()
}

/// ISO 32000-2 §12.6.3's four page-scoped trigger events, and Table 198's two, in its order.
///
/// > The action shall be executed after the O action in the page's additional - actions
/// > dictionary (see "Table 198 - Entries in a page object's additional - actions dictionary")
/// > and the OpenAction entry in the document Catalog (see "Table 29 - Entries in the catalog
/// > dictionary"), if such actions are present.
///
/// and of `/PC`, that it shall be executed before the page's own `/C`. So a turn is: the
/// leaving page's annotations, then the leaving page; then the
/// arriving page, then its annotations. Four of Table 197's ten events and both of Table 198's.
/// ADR 0164.
///
/// `/PV` and `/PI` land beside `/PO` and `/PC` because §12.6.3 says what separates them —
/// "[t]he PV and PI entries allow a distinction between pages that are open and pages that are
/// visible. At any one time, while more than one page may be visible, depending on the page
/// layout" — and this viewer shows one page at a time.
#[test]
fn a_page_turn_raises_the_events_the_clause_orders() {
    let mut viewer = Viewer::new(200, 200, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_page_triggers().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert_eq!(
        uris(&opened),
        ["page1-O", "page1-PO", "page1-PV"],
        "opening a document opens its first page: the page's own action, then its annotations'"
    );

    let turned: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(1))).collect();
    assert_eq!(
        uris(&turned),
        [
            "page1-PC", "page1-PI", "page1-C", "page2-O", "page2-PO", "page2-PV"
        ],
        "the leaving page's annotations before its /C, and the arriving page's /O before its"
    );

    // A page the document does not have raises nothing, and neither does going where we are.
    let same: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(1))).collect();
    assert!(uris(&same).is_empty(), "{:?}", uris(&same));
}

/// A zoom holds the point it is given, which is what makes a wheel feel like magnification.
///
/// No clause decides this — §12.3.2.1's magnification is a *document's* opinion about where to
/// look and this is a reader's — so what is checked is the invariant the choice was made for:
/// **the page point under a viewport point is the same page point afterwards**, which is
/// `(at - origin) / scale` before and after. ADR 0166.
///
/// The fixture is the 600×800 page again, so every number below is checkable by hand: at a
/// magnification of 0.5 the raster is exactly the 300×400 viewport, and one step is 1.25.
#[test]
fn a_zoom_holds_the_point_it_is_given() {
    let held = |geometry: &viewer_core::PageGeometry, at: (f32, f32)| {
        (
            (at.0 - geometry.origin.0) / geometry.scale,
            (at.1 - geometry.origin.1) / geometry.scale,
        )
    };

    let mut viewer = Viewer::new(300, 400, 1.0);
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_open_action("[3 0 R /Fit]").into(),
            password: None,
            fragment: None,
        })
        .count();
    let geometry = |viewer: &Viewer| {
        let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
            panic!("the page on the screen has a geometry");
        };
        geometry
    };

    // Exactly fitted: a 300×400 raster in a 300×400 viewport, so nothing is centred and nothing
    // is scrolled, and a step in about (60, 100) is the plainest case there is.
    let at = (60.0, 100.0);
    let before = geometry(&viewer);
    assert!((before.scale - 0.5).abs() < 1e-3, "{}", before.scale);
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::In,
            at: Some(at),
        })
        .for_each(drop);
    let after = geometry(&viewer);
    assert!((after.scale - 0.625).abs() < 1e-3, "{}", after.scale);
    assert!(
        (after.origin.0 + 15.0).abs() < 1e-3 && (after.origin.1 + 25.0).abs() < 1e-3,
        "60 and 100 grow by a quarter, so the raster moves 15 and 25 up and left: {:?}",
        after.origin
    );
    let (bx, by) = held(&before, at);
    let (ax, ay) = held(&after, at);
    assert!(
        (ax - bx).abs() < 0.01 && (ay - by).abs() < 0.01,
        "the same page point under the pointer: {bx},{by} then {ax},{ay}"
    );

    // A page *smaller* than the viewport is centred, and the scroll cannot express an anchor at
    // all — `Open::origin` returns the slack and `clamp_scroll` puts the scroll back to zero. So
    // the requirement here is that anchoring is a no-op rather than a jitter.
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(0.25),
            at: Some((0.0, 0.0)),
        })
        .for_each(drop);
    let small = geometry(&viewer);
    assert_eq!((small.width, small.height), (150, 200));
    assert!(
        (small.origin.0 - 75.0).abs() < 1e-3 && (small.origin.1 - 100.0).abs() < 1e-3,
        "centred in the slack, not pulled to the corner it was zoomed at: {:?}",
        small.origin
    );

    // And out of that centring into a page larger than the viewport, which is the case the
    // arithmetic that reads the scroll alone gets wrong: the point under (100, 150) is 100 and
    // 200 user units in, and at a magnification of 1 that is a scroll of 0 and 50.
    let at = (100.0, 150.0);
    let (bx, by) = held(&small, at);
    assert!(
        (bx - 100.0).abs() < 0.01 && (by - 200.0).abs() < 0.01,
        "{bx},{by}"
    );
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(1.0),
            at: Some(at),
        })
        .for_each(drop);
    let large = geometry(&viewer);
    assert_eq!((large.width, large.height), (600, 800));
    let (ax, ay) = held(&large, at);
    assert!(
        (ax - bx).abs() < 0.01 && (ay - by).abs() < 0.01,
        "the same page point again, out of a centred page: {bx},{by} then {ax},{ay}"
    );

    // A step that changes nothing must move the scroll by nothing rather than by the ratio it
    // did not get, which is what `Open::stepped`'s clamp produces at either end of `ZOOM_RANGE`.
    // Asked here as a ratio of exactly one, because the top of that range — 64 — puts this page
    // past the pixel budget and there would be no geometry to compare.
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(1.0),
            at: Some((0.0, 0.0)),
        })
        .for_each(drop);
    let again = geometry(&viewer);
    assert!(
        (again.scale - large.scale).abs() < 1e-3 && again.origin == large.origin,
        "a zoom to the magnification already showing is not a scroll: {large:?} then {again:?}"
    );
}

/// A zoom gesture about the pointer holds the point it was pointed at, through steps on which the
/// page is centred and cannot hold it (ADR 2275).
///
/// The 600×800 page fitted into a 1000×400 viewport is 300 pixels wide and centred, so the
/// pointer at (400, 100) is over the page point (100, 200), and the page stays narrower than the
/// viewport for five steps of 1.25. A step that read the point afresh would read the one the
/// centring left; the gesture's point comes back under the pointer once the page can put it there,
/// and ten steps back out land on the fitted page again. A scroll in between is a new gesture.
#[test]
fn a_zoom_gesture_holds_the_point_it_was_pointed_at() {
    let geometry = |viewer: &Viewer| {
        let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
            panic!("the page on the screen has a geometry");
        };
        geometry
    };
    let under = |geometry: &viewer_core::PageGeometry, at: (f32, f32)| {
        (
            (at.0 - geometry.origin.0) / geometry.scale,
            (at.1 - geometry.origin.1) / geometry.scale,
        )
    };
    let step = |viewer: &mut Viewer, zoom: Zoom, at: (f32, f32)| {
        viewer
            .handle(Command::Zoom { zoom, at: Some(at) })
            .for_each(drop);
    };
    let mut viewer = Viewer::new(1000, 400, 1.0);
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_open_action("[3 0 R /Fit]").into(),
            password: None,
            fragment: None,
        })
        .count();
    let at = (400.0, 100.0);
    let fitted = geometry(&viewer);
    assert_eq!(under(&fitted, at), (100.0, 200.0), "{fitted:?}");

    for _ in 0..10 {
        step(&mut viewer, Zoom::In, at);
    }
    let deep = geometry(&viewer);
    let (x, y) = under(&deep, at);
    // A page stands on a whole device pixel (ADR 10141), so what the pointer is over is the point
    // to within half of one, and the steps back out below show that the halves do not add up.
    let half = |geometry: &viewer_core::PageGeometry| 0.5 / geometry.scale + 0.01;
    assert!(
        (x - 100.0).abs() < half(&deep) && (y - 200.0).abs() < half(&deep),
        "the pointed point under the pointer at {}: {x},{y}",
        deep.scale
    );
    for _ in 0..10 {
        step(&mut viewer, Zoom::Out, at);
    }
    let back = geometry(&viewer);
    assert!(
        (back.scale - fitted.scale).abs() < 1e-4 && back.origin == fitted.origin,
        "ten steps out are the fitted page: {fitted:?} then {back:?}"
    );

    // Seven steps in, then the wheel moves the page: the next step holds what is under the pointer
    // now, which is ten device pixels further down the page.
    for _ in 0..7 {
        step(&mut viewer, Zoom::In, at);
    }
    viewer
        .handle(Command::Scroll { dx: 0.0, dy: 10.0 })
        .for_each(drop);
    let scrolled = geometry(&viewer);
    let pointed = under(&scrolled, at);
    step(&mut viewer, Zoom::In, at);
    let stepped = geometry(&viewer);
    let (x, y) = under(&stepped, at);
    assert!(
        (x - pointed.0).abs() < half(&stepped)
            && (y - pointed.1).abs() < half(&stepped)
            && (pointed.1 - 200.0).abs() > 1.0,
        "a scroll starts a new gesture: {pointed:?} then {x},{y}"
    );
}

/// A page with a `NoZoom` annotation is interpreted again on a zoom, and no other page is.
///
/// §12.5.3 makes that one annotation's placement a function of the magnification, which is the
/// one thing in the standard that breaks the display list's promise — and the point of
/// `Interpretation::view_dependent` is that it breaks it *only* there.
/// `zooming_rasterises_again_without_interpreting_again` above is the other half of this pair
/// and holds for every page that has no such annotation.
#[test]
fn a_no_zoom_annotation_is_the_one_thing_a_zoom_re_interprets() {
    let mut viewer = Viewer::new(300, 400, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_no_zoom_annotation().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = request(&opened).clone();
    serve(&mut viewer, &first);

    let zoomed: Vec<_> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::In,
            at: None,
        })
        .collect();
    let second = request(&zoomed).clone();
    assert!(
        !std::sync::Arc::ptr_eq(&first.list, &second.list),
        "the annotation's size is a function of the zoom, so the page is read again"
    );
    assert!(second.target.width > first.target.width);
    // The re-interpretation is the view's, not the ink's: the same layers are on and the same
    // values are in the fields, so a host holding a picture of the old magnification may stand
    // in with it while this request renders. A superseded ink here froze every zoom of such a
    // page for the length of the real frame, because a host refuses to show a picture of other
    // ink — which is right, and why the ink must not move for a zoom.
    assert_eq!(
        first.ink, second.ink,
        "a zoom re-interprets the page without superseding its ink"
    );
}

/// The page *beside* a `NoZoom` page is not re-interpreted, and for two rounds it was.
///
/// §12.5.3 makes one annotation's placement a function of the magnification, so the page carrying
/// it has to be read again on a zoom — and the page next to it in Table 29's column has no such
/// annotation and therefore has a display list the magnification cannot change. The test above
/// says the first half on a one-page document, which is why it could not see that `reinterpret`
/// asked the question of the *arrangement*: one annotation anywhere on the screen threw away every
/// page's list. On the standard's own PDF, scrolled across a page boundary, the worst wheel notch
/// was 13.99 ms of which the neighbour was most (ADR 0775).
///
/// The discriminator is `Arc::ptr_eq` on the two requests' display lists, which is the same
/// instrument the test above uses and the only one that can tell a page that was read again from
/// a page that was drawn again.
#[test]
fn a_zoom_re_interprets_the_page_with_the_annotation_and_not_the_page_beside_it() {
    let mut viewer = Viewer::new(300, 400, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_a_view_dependent_page_above_a_plain_one().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = requests(&opened);
    assert_eq!(
        first.len(),
        2,
        "the fixture's column has to put both pages on the screen for this to test anything"
    );
    for request in &first {
        serve(&mut viewer, request);
    }

    let zoomed: Vec<Event> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::In,
            at: None,
        })
        .collect();
    let second = requests(&zoomed);
    assert_eq!(
        second.len(),
        2,
        "both pages are drawn again at the new size"
    );
    let list = |batch: &[viewer_core::RenderRequest], page: usize| {
        batch
            .iter()
            .find(|request| request.page == page)
            .map(|request| std::sync::Arc::clone(&request.list))
            .expect("a request for this page")
    };
    assert!(
        !std::sync::Arc::ptr_eq(&list(&first, 0), &list(&second, 0)),
        "§12.5.3 makes page one's list a function of the magnification, so it is read again"
    );
    assert!(
        std::sync::Arc::ptr_eq(&list(&first, 1), &list(&second, 1)),
        "page two carries no such annotation, so its list is the one it already had"
    );
}

/// Two 100×100 pages in Table 29's `OneColumn`: the first carries `/F 12`, the second `/F 4`.
///
/// The flags are the whole of the fixture's claim. Table 167 puts `NoZoom` at bit position 4, so
/// 12 is Print and `NoZoom` together and 4 is Print alone — two annotations that differ in
/// nothing else, on two pages that differ in nothing else. `/PageLayout /OneColumn` is what puts
/// both on one screen, which is the arrangement the defect lived in.
fn with_a_view_dependent_page_above_a_plain_one() -> Vec<u8> {
    let appearance = "0 0 0 rg 0 0 30 30 re f";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 30 30] /Length {} >>\n\
         stream\n{appearance}\nendstream",
        appearance.len().saturating_add(1)
    );
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLayout /OneColumn >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Square /Rect [40 40 70 70] /F 12 \
         /AP << /N 6 0 R >> >>\nendobj\n\
         6 0 obj\n{form}\nendobj\n\
         7 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << >> /Contents 8 0 R /Annots [9 0 R] >>\nendobj\n\
         8 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Square /Rect [40 40 70 70] /F 4 \
         /AP << /N 10 0 R >> >>\nendobj\n\
         10 0 obj\n{form}\nendobj\n"
    );
    assemble(&body)
}

/// The same fixture as `pdf-model`'s: a 100×100 page and one 30×30 `Square` at `/F 12`.
fn with_no_zoom_annotation() -> Vec<u8> {
    use std::fmt::Write as _;

    let appearance = "0 0 0 rg 0 0 30 30 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Square /Rect [40 40 70 70] /F 12 \
         /AP << /N 6 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 30 30] /Length {} >>\n\
         stream\n{appearance}\nendstream\nendobj\n",
        appearance.len().saturating_add(1)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A 100×100 page carrying one `Text` annotation and the popup window it opens.
///
/// §12.5.6.14's shape exactly: the markup annotation states `/Popup`, the popup states `/Parent`,
/// and the text a window would show is the parent's `/Contents` rather than the popup's.
fn with_a_popup(open: bool) -> Vec<u8> {
    use std::fmt::Write as _;

    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 80 30 100] /Popup 6 0 R \
         /T (the author) /Contents (a sticky note) /C [1 1 0] /M (D:20261117100000Z) >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Popup /Rect [30 20 90 70] /Parent 5 0 R \
         /Contents (popup decoy text) /T (popup decoy title) /C [0 0 1] \
         /M (D:20200101000000Z) /Open {open} >>\nendobj\n"
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Opens `with_a_popup` into a 200×200 viewport and settles the first frame.
fn popup_viewer(open: bool) -> Viewer {
    let bytes = with_a_popup(open);
    let parsed = pdf_syntax::Document::open(bytes.clone()).expect("complete popup fixture");
    assert!(
        !parsed.was_recovered(),
        "popup fixture has exact cross references"
    );
    assert!(!parsed.cross_reference_chain_was_cut());
    let mut viewer = Viewer::new(200, 200, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

#[test]
fn a_document_that_opens_a_popup_window_says_so_before_anybody_clicks() {
    // Table 186's `/Open`: "A flag specifying whether the popup annotation shall initially be
    // displayed open." Seven popups in the corpus state it; this is the same shape.
    let viewer = popup_viewer(true);
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    assert_eq!(windows.len(), 1);
    let window = &windows[0];
    // Table 186: the parent's `Contents`, `M`, `C` and `T` "shall override those of the popup
    // annotation itself". All four popup entries conflict, so copying whichever is
    // present first cannot masquerade as the required parent precedence.
    assert_eq!(window.modified.as_deref(), Some("D:20261117100000Z"));
    assert_eq!(window.text.as_deref(), Some("a sticky note"));
    assert_eq!(window.title.as_deref(), Some("the author"));
    assert_eq!(
        window.colour.map(|c| (c.r, c.g, c.b)),
        Some((1.0, 1.0, 0.0))
    );
    assert_eq!(window.parent, Some(pdf_syntax::ObjectId::new(5, 0)));

    // The window is 60 × 50 user units on a page drawn at some magnification, and the quad is
    // the same mapping `Query::Focus` and `Query::Selection` answer in — clockwise from the
    // top-left, y downwards.
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let width = window.quad[2] - window.quad[0];
    let height = window.quad[5] - window.quad[3];
    assert!((width - 60.0 * geometry.scale).abs() < 0.01, "{width}");
    assert!((height - 50.0 * geometry.scale).abs() < 0.01, "{height}");
}

#[test]
fn a_closed_popup_is_no_window_until_the_annotation_is_clicked() {
    // §12.5.1: "When the user activates the annotation by clicking it, it exhibits its
    // associated object, such as by opening a popup window displaying a text note."
    let mut viewer = popup_viewer(false);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.is_empty()),
        "the file says closed, so nothing is open"
    );
    // The `Text` annotation is `/Rect [10 80 30 100]`, a 20-unit square at the page's top left.
    let on_note = device_point(&viewer, [10.0, 80.0, 30.0, 100.0], 100.0);
    viewer
        .handle(Command::Pointer {
            at: on_note,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    viewer
        .handle(Command::Pointer {
            at: on_note,
            action: PointerAction::Released,
        })
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.len() == 1),
        "the click exhibited the annotation's object"
    );
    // A second click closes it, which the clause does not state and this crate chooses.
    viewer
        .handle(Command::Pointer {
            at: on_note,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    viewer
        .handle(Command::Pointer {
            at: on_note,
            action: PointerAction::Released,
        })
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.is_empty()),
        "and a second click puts it away"
    );
}

#[test]
fn a_host_may_open_a_popup_without_a_pointer() {
    // `Command::Activate` is what a panel row sends and what a keyboard would: the object, and
    // the document decides what activating it means. Here it means §12.5.1's exhibition.
    let mut viewer = popup_viewer(false);
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.len() == 1),
        "activating the parent opens its window"
    );
}

/// A 300×300 page carrying one `Text` annotation that states no `/Popup`, its icon at `left`.
fn with_a_note_alone(open: bool, left: f32) -> Vec<u8> {
    with_a_markup_alone(&format!(
        "/Subtype /Text /Rect [{left} 260 {} 280] /T (the author) \
         /Contents (a note of its own) /Open {open}",
        left + 20.0
    ))
}

/// A 300×300 page carrying one annotation of these entries, object 5.
fn with_a_markup_alone(entries: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot {entries} >>\nendobj\n"
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Opens `with_a_note_alone` into a 400×400 viewport and settles the first frame.
fn note_alone_viewer(open: bool, left: f32) -> Viewer {
    markup_alone_viewer(with_a_note_alone(open, left))
}

/// Opens one of these files as [`note_alone_viewer`] does.
fn markup_alone_viewer(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

#[test]
fn a_text_note_with_no_popup_opens_a_window_of_its_own() {
    // §12.5.6.4: "when open, it shall display a popup window containing the text of the note",
    // and Table 175's `/Open` is "[a] flag specifying whether the annotation shall initially be
    // displayed open" — so a note that states no `/Popup` and is open shows its text in a window
    // this program places: three inches by two, its top-left corner at the icon's top-right one
    // (ADR 1723).
    let viewer = note_alone_viewer(true, 10.0);
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    assert_eq!(windows.len(), 1, "{windows:?}");
    let window = &windows[0];
    assert_eq!(window.annotation, pdf_syntax::ObjectId::new(5, 0));
    assert_eq!(window.parent, None);
    assert_eq!(window.text.as_deref(), Some("a note of its own"));
    assert_eq!(window.title.as_deref(), Some("the author"));
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let width = window.quad[2] - window.quad[0];
    let height = window.quad[5] - window.quad[3];
    assert!((width - 216.0 * geometry.scale).abs() < 0.01, "{width}");
    assert!((height - 144.0 * geometry.scale).abs() < 0.01, "{height}");
    let (icon_x, icon_y) = device_point(&viewer, [10.0, 260.0, 30.0, 280.0], 300.0);
    assert!((window.quad[0] - (icon_x + 10.0 * geometry.scale)).abs() < 0.01);
    assert!((window.quad[1] - (icon_y - 10.0 * geometry.scale)).abs() < 0.01);

    // Where the window would cross the crop box's right edge it stands at the icon's left.
    let viewer = note_alone_viewer(true, 250.0);
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    let (icon_x, _) = device_point(&viewer, [250.0, 260.0, 270.0, 280.0], 300.0);
    let right = windows.first().map(|window| window.quad[2]);
    assert!(
        right.is_some_and(|right| (right - (icon_x - 10.0 * geometry.scale)).abs() < 0.01),
        "{right:?} against the icon at {icon_x}"
    );
}

/// Every subtype §12.5.6.2 lists has the window: "The annotation's Contents entry specifies the
/// text that shall be displayed when the popup window is opened."
#[test]
fn a_press_on_each_listed_markup_with_no_popup_opens_its_window() {
    let pressed = |entries: &str| {
        let mut viewer = markup_alone_viewer(with_a_markup_alone(&format!(
            "{entries} /Rect [100 100 200 200] /C [1 0 0]"
        )));
        let at = device_point(&viewer, [100.0, 100.0, 200.0, 200.0], 300.0);
        for action in [PointerAction::Pressed, PointerAction::Released] {
            viewer
                .handle(Command::Pointer { at, action })
                .for_each(drop);
        }
        let Answer::Popups(windows) = viewer.query(Query::Popups) else {
            panic!("a popup query answers with popups");
        };
        windows
            .iter()
            .map(|window| window.text.clone())
            .collect::<Vec<Option<String>>>()
    };
    let file = "/FS << /Type /Filespec /F (a.txt) >>";
    for entries in [
        "/Subtype /Polygon /Vertices [100 100 200 100 200 200 100 200]",
        "/Subtype /PolyLine /Vertices [100 100 200 100 200 200 100 200]",
        "/Subtype /Caret",
        &format!("/Subtype /FileAttachment {file}"),
        "/Subtype /Square",
    ] {
        assert_eq!(
            pressed(&format!("{entries} /Contents (read me)")),
            [Some("read me".to_owned())],
            "{entries}"
        );
    }
    // A free text annotation shows its text on the page and is not in the list, and a file with
    // nothing written of it opens no empty window.
    for entries in [
        "/Subtype /FreeText /DA (/Helv 12 Tf 0 g) /Contents (read me)".to_owned(),
        format!("/Subtype /FileAttachment {file}"),
    ] {
        assert_eq!(pressed(&entries), [] as [Option<String>; 0], "{entries}");
    }
}

#[test]
fn a_text_note_with_no_popup_is_opened_and_closed_by_its_activation() {
    // §12.5.1's exhibition, on the note itself, which is what names its own window.
    let mut viewer = note_alone_viewer(false, 10.0);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.is_empty()),
        "the file says closed, so nothing is open"
    );
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.len() == 1),
        "activating the note opens its own window"
    );
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Popups), Answer::Popups(windows) if windows.is_empty()),
        "and activating it again puts the window away"
    );
}

/// A 300×300 page carrying a text note with no `/Popup`, open; a text note replying to it that
/// states no `/Popup` either; and a square whose own popup is open. Objects 5, 6, 7 and 8.
fn with_a_note_its_reply_and_a_square() -> Vec<u8> {
    use std::fmt::Write as _;

    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] /T (the author) \
         /Contents (a note of its own) /Open true >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Text /Rect [40 260 60 280] /T (a second reader) \
         /Contents (a reply) /IRT 5 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /Contents (a square) \
         /Popup 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Popup /Rect [70 10 200 90] /Parent 7 0 R \
         /Open true >>\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Opens `bytes` into a 400×400 viewport and settles the first frame.
fn viewer_of(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// The open windows, by the annotation each is keyed by.
fn popup_windows(viewer: &Viewer) -> Vec<viewer_core::PopupWindow> {
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    windows
}

#[test]
fn a_reply_that_states_no_popup_is_a_comment_in_the_window_of_what_it_answers() {
    // Table 172's `/RT` `R`: "Interactive PDF processors shall not display replies to an
    // annotation individually but together in the form of threaded comments" — and `/Popup` is
    // optional, so a reply without one is shown in the thread of the note it answers, which is the
    // note's own window here (ADRs 1723, 1727).
    let mut viewer = viewer_of(with_a_note_its_reply_and_a_square());
    let windows = popup_windows(&viewer);
    assert_eq!(
        windows.len(),
        2,
        "the note's window and the square's: {windows:?}"
    );
    let note = &windows[0];
    assert_eq!(note.annotation, pdf_syntax::ObjectId::new(5, 0));
    assert_eq!(note.replies.len(), 1, "{:?}", note.replies);
    let reply = &note.replies[0];
    assert_eq!(reply.annotation, pdf_syntax::ObjectId::new(6, 0));
    assert_eq!(reply.depth, 1);
    assert_eq!(reply.text.as_deref(), Some("a reply"));
    assert_eq!(reply.title.as_deref(), Some("a second reader"));
    assert!(
        windows
            .iter()
            .all(|window| window.annotation != pdf_syntax::ObjectId::new(6, 0)),
        "and the reply has no window of its own"
    );
    // §12.5.1's activation of the reply exhibits the thread's window, which is the note's.
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(6, 0)))
        .for_each(drop);
    assert!(
        popup_windows(&viewer)
            .iter()
            .all(|window| window.annotation != pdf_syntax::ObjectId::new(5, 0)),
        "activating the reply put the note's window away"
    );
}

#[test]
fn a_note_is_retyped_through_its_window_and_saved_as_its_contents() {
    // §12.5.6.14's popup "shall be used for editing the parent's text": the window names the note,
    // the edit names it back, and §7.5.6's update writes Table 166's `/Contents` (ADR 1726).
    let mut viewer = viewer_of(with_a_note_its_reply_and_a_square());
    let windows = popup_windows(&viewer);
    let note = pdf_syntax::ObjectId::new(5, 0);
    assert_eq!(
        windows[0].note,
        Some(note),
        "the note's own window retypes the note"
    );
    viewer
        .handle(Command::Edit(Edit::SetNoteText {
            annotation: note,
            text: "retyped".to_owned(),
        }))
        .for_each(drop);
    assert_eq!(popup_windows(&viewer)[0].text.as_deref(), Some("retyped"));
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    let again = viewer_of(bytes.clone());
    assert_eq!(
        popup_windows(&again)[0].text.as_deref(),
        Some("retyped"),
        "a reader that never saw this session reads the retyping"
    );
    // And an undo takes it back, as every edit's.
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        popup_windows(&viewer)[0].text.as_deref(),
        Some("a note of its own")
    );
}

/// A 300×300 page carrying `head` as object 5, a text note replying to it as object 6 with a popup
/// of its own, 7, and a popup of `head`'s as object 8 whose `/F` hides it.
fn with_a_reply_to(head: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Rect [10 10 60 60] {head} >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Text /Rect [40 260 60 280] \
         /Contents (a reply) /IRT 5 0 R /RT /R /Popup 7 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Popup /Rect [70 160 200 250] /Parent 6 0 R >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Popup /Rect [70 10 200 90] /Parent 5 0 R /F 2 \
         >>\nendobj\n"
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §12.5.1: "When the user activates the annotation by clicking it, it exhibits its associated
/// object, such as by opening a popup window displaying a text note". A reply's words are in its
/// thread's window where the page shows one, and otherwise in the popup the reply states: a click
/// opens whichever it is, and a second puts it away. What it answers has no window to share where
/// it is a file with nothing written of it, an annotation that is hidden, or one whose own popup
/// is (ADR 9866).
#[test]
fn a_click_on_a_reply_opens_the_window_its_words_are_in() {
    let file = "/FS << /Type /Filespec /F (a.txt) >>";
    for (head, window, text) in [
        (format!("/Subtype /FileAttachment {file}"), 7, "a reply"),
        (
            "/Subtype /FreeText /DA (/Helv 12 Tf 0 g) /Contents (words)".to_owned(),
            7,
            "a reply",
        ),
        (
            "/Subtype /Square /F 2 /Contents (words)".to_owned(),
            7,
            "a reply",
        ),
        (
            "/Subtype /Square /Contents (words) /Popup 8 0 R".to_owned(),
            7,
            "a reply",
        ),
        (
            format!("/Subtype /FileAttachment {file} /Contents (words)"),
            5,
            "words",
        ),
        ("/Subtype /Square /Contents (words)".to_owned(), 5, "words"),
    ] {
        let mut viewer = viewer_of(with_a_reply_to(&head));
        assert_eq!(popup_windows(&viewer).len(), 0, "{head}");
        let at = device_point(&viewer, [40.0, 260.0, 60.0, 280.0], 300.0);
        let mut click = || {
            for action in [PointerAction::Pressed, PointerAction::Released] {
                viewer
                    .handle(Command::Pointer { at, action })
                    .for_each(drop);
            }
            popup_windows(&viewer)
                .iter()
                .map(|shown| (shown.annotation, shown.text.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            click(),
            [(pdf_syntax::ObjectId::new(window, 0), Some(text.to_owned()))],
            "{head}"
        );
        assert!(click().is_empty(), "{head}");
    }
}

/// §12.5.6.2 as Issue #90 corrects it, *When providing the Contents key, if separating text into
/// paragraphs, a CARRIAGE RETURN (0Dh) shall be used and not, for example, a LINE FEED character
/// (0Ah).* Whatever a window's editor hands back — a line feed, or a carriage return and line feed — the
/// note is held, shown, and written by §7.5.6's update with a carriage return between its
/// paragraphs, and a reader that never saw this session reads the same paragraphs; an undo across
/// the break takes the note back to what the producer wrote (ADR 5533).
#[test]
fn a_retyped_note_s_paragraphs_are_separated_by_carriage_returns_through_save_and_reopen() {
    let mut viewer = viewer_of(with_a_note_its_reply_and_a_square());
    let note = pdf_syntax::ObjectId::new(5, 0);
    viewer
        .handle(Command::Edit(Edit::SetNoteText {
            annotation: note,
            text: "one\ntwo\r\nthree".to_owned(),
        }))
        .for_each(drop);
    assert_eq!(
        popup_windows(&viewer)[0].text.as_deref(),
        Some("one\rtwo\rthree")
    );
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    // The text string as the file states it: §7.3.4.2 reads an unescaped end of line in a literal
    // string as a line feed, so the carriage return has to reach the reader as a carriage return.
    let again = viewer_of(bytes.clone());
    assert_eq!(
        popup_windows(&again)[0].text.as_deref(),
        Some("one\rtwo\rthree"),
        "the saved /Contents separates its paragraphs with carriage returns"
    );
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        popup_windows(&viewer)[0].text.as_deref(),
        Some("a note of its own")
    );
}

#[test]
fn a_window_whose_text_is_not_a_note_s_offers_no_retyping_and_refuses_one() {
    // The square's popup shows the square's `/Contents`, which this program does not retype
    // (ADR 1721): its window names no note, and an edit naming the square is said, not logged.
    let mut viewer = viewer_of(with_a_note_its_reply_and_a_square());
    let windows = popup_windows(&viewer);
    let square = windows
        .iter()
        .find(|window| window.annotation == pdf_syntax::ObjectId::new(8, 0))
        .expect("the square's popup is open");
    assert_eq!(square.note, None);
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetNoteText {
            annotation: pdf_syntax::ObjectId::new(7, 0),
            text: "retyped".to_owned(),
        }))
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. } if notes.iter().any(|note| note.contains("nothing was retyped"))
        )),
        "{events:?}"
    );
    let square = popup_windows(&viewer)
        .into_iter()
        .find(|window| window.annotation == pdf_syntax::ObjectId::new(8, 0))
        .and_then(|window| window.text);
    assert_eq!(square.as_deref(), Some("a square"));
}

/// §12.5.6.10: a person marks up what they selected, and undo takes it away again.
///
/// The first edit that *adds* an object to a document rather than changing one it holds, which
/// `CLAUDE.md`'s amended exclusion permits: what a user does to an open document is not
/// authoring. Three things are checked because three things could go wrong in silence — the
/// annotation is drawn at all, it is drawn in the colour asked for, and the log's replay removes
/// it rather than leaving it behind.
#[test]
fn a_markup_over_a_selection_is_drawn_and_undone() {
    let (mut viewer, events) = opened(600, 800);
    let before = yellow(&raster(request(&events)));
    assert_eq!(before, 0, "the note is black on white before anything");

    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{events:?}"
    );
    let marked = yellow(&raster(request(&events)));
    assert!(
        marked > 5000,
        "§12.5.6.10's wash is not on the page: {marked} yellow pixels"
    );

    let events: Vec<_> = viewer.handle(Command::Undo).collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: false, .. })),
        "{events:?}"
    );
    assert_eq!(
        yellow(&raster(request(&events))),
        0,
        "undo replays the log's surviving prefix, so the annotation is gone"
    );
}

/// Rasterises a render request with the CPU backend, which is what a tier-1 host does.
fn raster(request: &viewer_core::RenderRequest) -> pdf_render::Raster {
    CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU backend draws this page")
}

/// How many pixels are yellow: a full red and green with no blue, which is what a `Multiply`
/// wash of `[1 1 0]` over white leaves and what nothing else on this page draws.
fn yellow(raster: &pdf_render::Raster) -> usize {
    raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 200 && pixel[1] > 200 && pixel[2] < 60)
        .count()
}

/// A selection survives the page being drawn again, and ends when the page is turned.
///
/// The two are different events and one line treated them alike: every re-interpretation cleared
/// the selection, so a field edited, a layer switched or §12.5.6.10's markup added took a
/// person's selection away from them. A page's readback is a function of the document and the
/// view state, and after any of those three it is still *this* page's — so the range still names
/// what it named. A page **turn** is the case the line was written for.
#[test]
fn a_selection_survives_a_redraw_of_the_same_page_and_not_a_page_turn() {
    let (mut viewer, events) = opened(600, 800);
    serve(&mut viewer, &request(&events).clone());
    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("everything on the page is selected");
    };
    let before = selected.text.len();
    assert!(before > 0, "the cover page reads back as something");

    // §12.5.6.10's markup rebuilds the display list, which is the case that took the selection.
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }))
        .collect();
    serve(&mut viewer, &request(&events).clone());
    let Answer::Selected(after) = viewer.query(Query::Selection) else {
        panic!("the selection is still there after the page is drawn again");
    };
    assert_eq!(after.text.len(), before);

    // A page turn is a different page's readback, and there the range means nothing.
    viewer
        .handle(Command::GoTo(PageTarget::Next))
        .for_each(drop);
    assert!(
        matches!(viewer.query(Query::Selection), Answer::None),
        "a turned page ends the selection"
    );
}

/// A one-page form whose author certified it at §12.8.2.2's `/P` `level`.
///
/// Built rather than found: the corpus's one certification signature states `/P` 2, so the level
/// that refuses filling in a field exists nowhere in the 974 (trap 8). The catalog carries
/// §12.8.6's `/Perms /DocMDP`, which is what §12.8.2.2.1's parenthesis makes binding:
///
/// > (These changes to the document shall also be prevented if the signature dictionary is
/// > referred from the DocMDP entry in the permissions dictionary.)
///
/// It points at a signature whose `/Reference` names the `DocMDP` transform and states the level.
fn certified_form(level: i64) -> Vec<u8> {
    use std::fmt::Write as _;

    let objects = [
        "<< /Type /Catalog /Perms << /DocMDP 6 0 R >> /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R] /DR << /Font << /Helv 8 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /T (name) \
         /DA (/Helv 12 Tf 0 g) >>"
            .to_owned(),
        "<< /Type /Sig /Reference [7 0 R] >>".to_owned(),
        format!(
            "<< /Type /SigRef /TransformMethod /DocMDP /TransformParams \
             << /Type /TransformParams /P {level} /V /1.2 >> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    ];

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Opens a document under a host-chosen restriction level, draining the events.
fn opened_with(bytes: Vec<u8>, level: RestrictionLevel) -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    // The same level for every operation, which is what this command carried before the policy
    // became one level per operation; `tests/restriction_levels.rs` is where the six are told
    // apart (ADR 1144).
    viewer
        .handle(Command::Restrict(viewer_core::RestrictionScope::Window(
            viewer_core::RestrictionPolicy::uniform(level),
        )))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// An operation the document restricts is refused **with a reason**, not with a silence.
///
/// The shape `CLAUDE.md`'s "a document's restrictions are the reader's to set, and they have
/// levels" asks for. What is asserted is not that something failed — a count of nothing happening
/// is what this used to be — but that the refusal names its clause and its operation, which is
/// what an *ask* level would put in front of a person and what a host words into a sentence. The
/// level is read rather than the presence of a signature: `/P` 2 permits exactly this operation,
/// and the same fixture one number apart is not refused at all. ADR 0212.
#[test]
fn a_restricted_operation_is_refused_with_a_reason() {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::On);
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: "name".into(),
            value: Entered::Text("typed".to_owned()),
        }))
        .collect();

    let refused: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event, Event::Refused { .. }))
        .collect();
    let [
        Event::Refused {
            operation, notes, ..
        },
    ] = refused.as_slice()
    else {
        panic!("one refusal, naming what it refused: {events:?}");
    };
    assert_eq!(*operation, pdf_model::restriction::Operation::FillInForm);
    let [note] = notes.as_slice() else {
        panic!("one clause withholds it, so one sentence: {notes:?}");
    };
    assert!(
        note.contains("§12.8.2.2's /P 1") && note.contains("filling in a form field"),
        "the reason names the clause and the operation: {note}"
    );

    // Nothing was done, and the log knows it: an edit that was refused is not an edit that can
    // be undone (ADR 0196's rule — the log records what was *done*).
    assert!(
        matches!(viewer.query(Query::Dirty), Answer::Dirty(false)),
        "a refused edit leaves nothing to save"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Dirty { .. })),
        "{events:?}"
    );

    // And it is the *level* that is read: Table 257's `/P` 2 is "filling in forms, instantiating
    // page templates, and signing", so the same document one number apart refuses nothing.
    let mut permitted = opened_with(certified_form(2), RestrictionLevel::On);
    let events: Vec<_> = permitted
        .handle(Command::Edit(Edit::SetField {
            field: "name".into(),
            value: Entered::Text("typed".to_owned()),
        }))
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Refused { .. })),
        "{events:?}"
    );
}

/// The reader turns the restriction off, and the operation happens.
///
/// `CLAUDE.md`, in the project owner's own words: "**it shall always be possible to turn them
/// off**". So this is the second half of the shape and not a convenience — the policy is one
/// value, it arrives from the host, and the same document that refused above accepts the same
/// keystroke. The evidence is the *saved file*: §7.5.6's incremental update carries the value,
/// which is a stronger statement than any flag this crate could answer with.
#[test]
fn the_reader_can_turn_a_documents_restrictions_off() {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::Off);
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: "name".into(),
            value: Entered::Text("typed".to_owned()),
        }))
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Refused { .. })),
        "the reader said not to obey it: {events:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(true)));

    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("the fixture can be updated: {events:?}");
    };
    let reopened = pdf_syntax::Document::open(bytes.clone()).expect("what was written is a PDF");
    let names = pdf_model::view::ViewState::of(&reopened);
    assert_eq!(
        names.field_value(&reopened, "name").map(|shown| shown.text),
        Some("typed".to_owned()),
        "the value a person typed is in the file that came back"
    );

    // And the signature the document was certified with is still in the file, untouched: turning
    // a restriction off is the reader's, and §12.8.2.2 states no obligation to remove anything.
    // §12.8.2.3's `/UR3` is the one that would have to go, and this document states none.
    assert!(
        pdf_signature::signature::permissions(&reopened)
            .doc_mdp
            .is_some(),
        "the /DocMDP is where the producer put it"
    );
}

/// A collection whose `/D` names an entry the `/EmbeddedFiles` tree has, or does not, or cannot.
///
/// ISO 32000-2 §12.3.5.1, Table 153's `/D`, whose value is "[a] string that identifies an entry
/// in the `EmbeddedFiles` name tree, determining the document that shall be initially presented in
/// the user interface".
fn a_collection_naming(initial: &str, files: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let objects: [String; 4] = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [{files}] >> >> \
             /Collection << /Type /Collection {initial} >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Filespec /F (report.pdf) >>".to_owned(),
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let number = index.saturating_add(1);
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The collection this viewer answers with, and the document §12.3.5.1 says it opens on.
fn collection_of(bytes: Vec<u8>) -> pdf_model::collection::Initial {
    let mut viewer = Viewer::new(200, 200, 1.0);
    let opened = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .any(|event| matches!(event, Event::Opened { .. }));
    assert!(opened, "the fixture is a valid PDF");
    let Answer::Collection { initial, .. } = viewer.query(Query::Collection) else {
        panic!("a document with a /Collection answers with one");
    };
    initial
}

/// §12.3.5.1's four `/D` outcomes reach a host, which none of them could before.
///
/// Table 153's `/D` states three fallbacks as `shall`s and the entry's presence as the fourth
/// case, and every one of them is decided against the `/EmbeddedFiles` name tree rather than
/// against the collection dictionary — which is why `Collection::initial_document` takes the
/// document, and why no panel holding Table 153 could work it out (ADR 0202).
#[test]
fn a_collections_initial_document_reaches_a_host() {
    use pdf_model::collection::Initial;

    let one_file = "(<1>report.pdf) 4 0 R";

    // "If the D entry is missing or is not a valid byte string, the initial document shall be the
    // one that contains the collection dictionary."
    assert_eq!(
        collection_of(a_collection_naming("", one_file)),
        Initial::Container
    );
    assert_eq!(
        collection_of(a_collection_naming("/D /report", one_file)),
        Initial::Container,
        "a name is not a byte string"
    );

    // A `/D` that names an entry the tree holds is that entry.
    assert_eq!(
        collection_of(a_collection_naming("/D (<1>report.pdf)", one_file)),
        Initial::Embedded("<1>report.pdf".to_owned())
    );

    // "If the D entry is a valid byte string that does not match any file in the EmbeddedFiles
    // name tree, the interactive PDF processor shall select the first item from the list of files
    // to display in its user interface".
    assert_eq!(
        collection_of(a_collection_naming("/D (missing.pdf)", one_file)),
        Initial::FirstFile
    );

    // "if no files exist in the name tree, the interactive PDF processor shall display an empty
    // preview window."
    assert_eq!(
        collection_of(a_collection_naming("/D (missing.pdf)", "")),
        Initial::Empty
    );
}

/// §12.5.6.6: a person drags a box, types into it, saves, and another reader shows the words.
///
/// **The whole of what this round added, end to end**, and every step of it is something no
/// other test in this tree can see: the geometry comes from a drag rather than from a selection,
/// the annotation is found again by asking at a point inside it, the text goes in by object, the
/// caret stands inside the annotation the way it stands inside a field, and the file that comes
/// out is one a second viewer — which knows nothing of any of it — draws the words from.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one sitting from a drag to a re-opened file, which is the statement: splitting it \
              into steps would let one of them pass while the sitting does not"
)]
fn a_free_text_annotation_is_drawn_from_a_drag_typed_into_and_read_back() {
    let (mut viewer, events) = opened(600, 800);
    // This page has red in it already — the note's own headings — so every count below is read
    // against this one rather than against zero.
    let plain = red(&raster(request(&events)));
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    // The two corners a pointer would have gone down and come up at, in device pixels — a wide
    // band across the middle of the page, where nothing this document draws is red.
    let corner = |across: f32, down: f32| {
        (
            geometry.origin.0 + geometry.page.width * across * geometry.scale,
            geometry.origin.1 + geometry.page.height * down * geometry.scale,
        )
    };
    let (from, to) = (corner(0.2, 0.45), corner(0.8, 0.55));

    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: [1.0, 0.0, 0.0],
        }))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{events:?}"
    );
    assert_eq!(
        red(&raster(request(&events))),
        plain,
        "§12.5.6.6's text *is* the annotation, so an empty one draws nothing"
    );

    // Which annotation: asked at a point inside the rectangle, because the core hands back no
    // event carrying it — a host can ask, so there is no message for it.
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    let Answer::FreeText {
        annotation,
        ref text,
        ink,
    } = viewer.query(Query::FreeTextAt { at: middle })
    else {
        panic!("the drag made an annotation and it is under the point");
    };
    assert!(text.is_empty(), "nothing has been typed into it yet");
    assert!(
        ink[0] > 0.99 && ink[1] < 0.01 && ink[2] < 0.01,
        "an editor over it writes in the red it was given: {ink:?}"
    );

    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::SetFreeText {
            annotation,
            text: "Reviewed".to_owned(),
        }))
        .collect();
    let typed = red(&raster(request(&events)));
    assert!(
        typed > plain + 40,
        "the text a person typed is on the page in the colour the /DA states: {typed} pixels \
         against {plain} before it"
    );

    // And the caret stands inside it, from the same question a field answers — which is the
    // piece `doc/todo/33` said was missing, because `appearance::caret` began by reading a field.
    let Answer::Caret {
        from: low,
        to: high,
    } = viewer.query(Query::Caret {
        at: middle,
        offset: "Reviewed".len(),
    })
    else {
        panic!("the annotation lays its text out, so it has somewhere the next character goes");
    };
    assert!(
        (low.0 - high.0).abs() < 0.01 && high.1 < low.1,
        "a caret is a vertical segment with the ascent end above the descent end: {low:?} {high:?}"
    );
    assert!(
        low.0 > from.0 && low.0 < to.0,
        "and it stands inside the rectangle that was dragged: {low:?}"
    );

    // Undo is a replay of the log's surviving prefix, and there are two entries in it.
    let events: Vec<_> = viewer.handle(Command::Undo).collect();
    assert_eq!(
        red(&raster(request(&events))),
        plain,
        "the first undo takes the text back out"
    );
    let events: Vec<_> = viewer.handle(Command::Redo).collect();
    assert!(
        red(&raster(request(&events))) > plain + 40,
        "and redo puts it back, because the annotation's object is the same on every replay"
    );

    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let saved = events
        .iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));

    // A second viewer, which knows nothing of the drag or the keystrokes, opens the saved bytes.
    let mut reader = Viewer::new(600, 800, 1.0);
    let events: Vec<_> = reader
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: saved.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let reopened = red(&raster(request(&events)));
    assert!(
        reopened > plain + 40,
        "what another reader shows is what this round is judged on: {reopened} red pixels \
         against {plain} on the page the producer wrote"
    );
    let request = request(&events).clone();
    serve(&mut reader, &request);
    reader
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selection) = reader.query(Query::Selection) else {
        panic!("the reopened page has text on it");
    };
    assert!(
        selection.text.contains("Reviewed"),
        "and the words read back off the page: {:?}",
        selection.text
    );
}

/// How many pixels are red, counted against the same page before anything was added to it.
fn red(raster: &pdf_render::Raster) -> usize {
    raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 150 && pixel[1] < 100 && pixel[2] < 100)
        .count()
}

/// §6.3.2.2's "unless otherwise instructed", asked by a host that has its own controls.
///
/// The whole of what a native form host needs from this crate, in one exchange: it reads the
/// form with [`Query::Fields`], places a control per widget, and then asks for the page *without*
/// the pictures of those widgets — otherwise a person sees each field twice, which is what
/// ADR 0244 photographed. Three things are asserted and each is a way the change could be wrong.
///
/// The page is interpreted again, because §12.5.5's appearance streams are drawing commands and
/// not pixels; the form is still answered, because delegating the *appearance* must not withdraw
/// the description a host builds its controls from; and asking for them back restores the list
/// the viewer started with, which is what makes this a policy rather than a one-way door.
#[test]
fn a_host_can_ask_for_the_page_without_the_widgets_it_draws_itself() {
    let Some(bytes) = corpus_bytes("160F-2019.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let drawn = request(&events).clone();
    serve(&mut viewer, &drawn.clone());

    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("this page is a form");
    };
    let widgets: usize = fields.iter().map(|field| field.widgets.len()).sum();
    assert!(
        fields.len() > 1 && widgets >= fields.len(),
        "{} field(s), {widgets} widget(s)",
        fields.len()
    );

    let events: Vec<_> = viewer
        .handle(Command::Delegate(WidgetAppearances::Delegated))
        .collect();
    let delegated = request(&events).clone();
    assert_eq!(
        (delegated.page, delegated.target),
        (drawn.page, drawn.target),
        "the same page at the same size"
    );
    assert!(
        delegated.list.commands().len() < drawn.list.commands().len(),
        "the widgets' own drawing is gone: {} command(s) against {}",
        delegated.list.commands().len(),
        drawn.list.commands().len()
    );

    // The description survives the picture. A host that lost the form when it took over drawing
    // it would have nothing to put in its controls.
    let Answer::Fields(after) = viewer.query(Query::Fields) else {
        panic!("the page is still a form");
    };
    assert_eq!(
        after.len(),
        fields.len(),
        "delegating an appearance withdraws no field"
    );

    // And back. §6.3.2.2's default is what a processor nobody has instructed does, so a host
    // that changes its mind gets the page the standard describes.
    serve(&mut viewer, &delegated.clone());
    let events: Vec<_> = viewer
        .handle(Command::Delegate(WidgetAppearances::Drawn))
        .collect();
    let again = request(&events).clone();
    assert_eq!(
        again.list.commands().len(),
        drawn.list.commands().len(),
        "the page came back whole"
    );
    // `DisplayList`'s own equality, which `Path` defines as "the same commands" and which
    // deliberately ignores the bounds a rasterisation memoises into the path it drew — the list
    // that has been on screen carries those and the one just built does not.
    assert!(
        *again.list == *drawn.list,
        "the same page, command for command"
    );
}

/// Annex O's `search` across a whole document, one page per step, and back round to the start.
///
/// ISO 32000-2, Table Annex O.4: "Open the document and search for one or more words, selecting
/// the first matching word in the document." Every expectation here is *derived* rather than
/// written down: the page the search lands on is checked against `pdf_model`'s own readback of
/// every page, so this test would fail if the search reported a page the word is not on and would
/// equally fail if it skipped an earlier one that has it.
#[test]
fn a_search_reads_the_document_one_page_at_a_time_and_lands_on_the_first_occurrence() {
    let needle = "compensation";
    // The independent answer: which pages hold the word, from the same readback the viewer's own
    // `Query::Find` is over but reached without going through the viewer at all.
    let document = pdf_syntax::Document::open(specification_bytes()).expect("the note opens");
    let pages = pdf_model::Pages::new(&document);
    let view = pdf_model::view::ViewState::of(&document);
    let holding: Vec<usize> = (0..PAGES)
        .filter(|index| {
            pages.get(*index).is_some_and(|page| {
                pdf_model::content::interpret_with(&document, &page, &view)
                    .text
                    .to_lowercase()
                    .contains(needle)
            })
        })
        .collect();
    assert!(
        holding.len() >= 2,
        "the fixture must hold the word on more than one page: {holding:?}"
    );

    let (mut viewer, _) = opened(800, 1000);
    let mut steps = 0_usize;
    let found = run_search(&mut viewer, needle, false, &mut steps);
    let (page, range) = found.expect("the word is in this document");
    assert_eq!(page, holding[0], "the first page that holds it");
    assert_eq!(
        steps,
        holding[0].saturating_add(1),
        "one step per page read, and no page read twice"
    );

    // "[S]electing the first matching word": the occurrence *is* the selection, which is what a
    // host draws its highlight from and what makes the annex's own verb mean something here.
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("the occurrence is selected");
    };
    assert_eq!(selected.text.to_lowercase(), needle);
    assert!(
        !selected.quads.is_empty(),
        "and it has shapes to draw over it"
    );

    // Every occurrence on the page being shown, which is the other question and the cheap one.
    let Answer::Found(occurrences) = viewer.query(Query::Find(needle)) else {
        panic!("Query::Find answers for the page being shown");
    };
    assert!(
        !occurrences.is_empty(),
        "the page the search landed on holds the word"
    );

    // Next: forward from the selection, which must be a later occurrence and never this one.
    let mut steps = 0_usize;
    let (next, next_range) =
        run_search(&mut viewer, needle, false, &mut steps).expect("there is another");
    assert!(
        (next, next_range) != (page, range),
        "a second search from the selection moves off it"
    );
}

/// `ArabicCIDTrueType.pdf`: four lines of "انواع الخطوط العربية", whose `/ToUnicode` names the
/// Arabic presentation forms and whose show strings give the codes in display order — §14.8.2.5.3
/// NOTE 1's "show strings … whose character codes are given in reverse order". So the readback is
/// `ﺔﻴﺑﺮﻌﻟا طﻮﻄﳋا عاﻮﻧا`, and the words a person types are in neither its forms nor its order.
///
/// Found as typed, on every line, with the highlight over the word where the page draws it — the
/// left end of each line, since the last word read is the first one shown — and the search's
/// selection is the stored characters, untouched. The calibration is the reversal: the letters in
/// stored order, typed as though they were the reading order, are another word (ADR 1465).
#[test]
fn an_arabic_word_shown_in_display_order_is_found_as_it_is_typed() {
    let Some(bytes) = corpus_bytes("ArabicCIDTrueType.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);

    let word = "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}";
    let phrase = "\u{627}\u{646}\u{648}\u{627}\u{639} \u{627}\u{644}\u{62e}\u{637}\u{648}\u{637} \
                  \u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}";
    let Answer::Found(words) = viewer.query(Query::Find(word)) else {
        panic!("a search always answers");
    };
    let Answer::Found(lines) = viewer.query(Query::Find(phrase)) else {
        panic!("a search always answers");
    };
    assert_eq!(words.len(), 4, "once a line: {words:?}");
    assert_eq!(
        lines.len(),
        4,
        "and the whole line, ligature and all: {lines:?}"
    );
    let extent = |quads: &Vec<[f32; 8]>| {
        quads
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), quad| {
                (
                    low.min(quad[0]).min(quad[6]),
                    high.max(quad[2]).max(quad[4]),
                )
            })
    };
    for (word, line) in words.iter().zip(&lines) {
        let (word, line) = (extent(word), extent(line));
        assert!(
            (word.0 - line.0).abs() < 1.0 && word.1 < line.1 - 10.0,
            "the word is highlighted at the left end of its line: {word:?} in {line:?}"
        );
    }

    let reversed: String = word.chars().rev().collect();
    let Answer::Found(none) = viewer.query(Query::Find(&reversed)) else {
        panic!("a search always answers");
    };
    assert!(
        none.is_empty(),
        "the stored order is not the word: {none:?}"
    );

    let mut steps = 0_usize;
    let found = run_search(&mut viewer, word, false, &mut steps);
    assert!(found.is_some(), "the find bar's search finds it too");
    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("a found word is selected");
    };
    assert_eq!(
        selection.text, "\u{fe94}\u{fef4}\u{fe91}\u{feae}\u{fecc}\u{fedf}\u{627}",
        "the selection is what the page states, in the order it stored it"
    );
}

/// A hand-built page showing "عرب" three ways, each a way §14.8.2.5.3 names: its codes in
/// display order in one show string (NOTE 1's "reverse order"), each glyph placed leftwards of the
/// one before by `TJ` in reading order (NOTE 1's "positioning each glyph individually"), and in
/// display order inside `/ReversedChars`, which the readback reverses back. The word typed in
/// reading order is found on all three lines, and its reversal — another spelling, here nonsense
/// — on none, because each line's glyph positions say which order it was stored in (ADR 1465).
#[test]
fn a_right_to_left_word_is_found_however_its_line_stored_it() {
    let content = "BT /F1 20 Tf 50 150 Td <010203> Tj ET \
                   BT /F1 20 Tf 90 100 Td [<03> 1000 <02> 1000 <01>] TJ ET \
                   /ReversedChars BMC BT /F1 20 Tf 50 50 Td <010203> Tj ET EMC";
    let viewer = boxes_page(&["0628", "0631", "0639"], &[500, 500, 500], content);
    let typed = "\u{639}\u{631}\u{628}";
    assert_eq!(found(&viewer, typed), 3, "on every line");
    let reversed: String = typed.chars().rev().collect();
    assert_eq!(found(&viewer, &reversed), 0, "the reversal is on no line");
}

/// The same three lines drawn through a mirror, `-1 0 0 1 200 0 cm`: §9.4.4's text rendering
/// matrix then has a negative determinant, every glyph's box extends leftwards from its origin,
/// and a show string in display order advances leftwards across the page. The order each line
/// stored is still the producer's, so the word typed is found on all three and its reversal on
/// none; read with a fixed quarter turn, the first and third lines voted the other way.
#[test]
fn a_right_to_left_word_under_a_mirroring_text_matrix_is_found_as_typed() {
    let content = "-1 0 0 1 200 0 cm \
                   BT /F1 20 Tf 50 150 Td <010203> Tj ET \
                   BT /F1 20 Tf 90 100 Td [<03> 1000 <02> 1000 <01>] TJ ET \
                   /ReversedChars BMC BT /F1 20 Tf 50 50 Td <010203> Tj ET EMC";
    let viewer = boxes_page(&["0628", "0631", "0639"], &[500, 500, 500], content);
    let typed = "\u{639}\u{631}\u{628}";
    assert_eq!(found(&viewer, typed), 3, "on every line");
    let reversed: String = typed.chars().rev().collect();
    assert_eq!(found(&viewer, &reversed), 0, "the reversal is on no line");
}

/// The same three lines under a mirroring *text* matrix, `-1 0 0 1 200 0 Tm`, in each text object.
///
/// §9.4.4: "Both the glyph's shape and its displacement (horizontal or vertical) shall be
/// interpreted in text space." The `TJ` line places each glyph by an adjustment that moves the pen
/// back by twice a glyph's width — in text space, against the advance — and the mirror turns that
/// into a step rightwards across the page. Read along user-space x, each step was a word's gap and
/// the readback held a space between every glyph, so the word was on two lines; read in text space
/// it is a step back, and the word is on all three (ADR 1490).
#[test]
fn a_right_to_left_word_under_a_mirroring_tm_is_found_as_typed() {
    let content = "BT /F1 20 Tf -1 0 0 1 200 0 Tm 50 150 Td <010203> Tj ET \
                   BT /F1 20 Tf -1 0 0 1 200 0 Tm 90 100 Td [<03> 1000 <02> 1000 <01>] TJ ET \
                   /ReversedChars BMC BT /F1 20 Tf -1 0 0 1 200 0 Tm 50 50 Td <010203> Tj ET EMC";
    let viewer = boxes_page(&["0628", "0631", "0639"], &[500, 500, 500], content);
    let typed = "\u{639}\u{631}\u{628}";
    assert_eq!(found(&viewer, typed), 3, "on every line");
    let reversed: String = typed.chars().rev().collect();
    assert_eq!(found(&viewer, &reversed), 0, "the reversal is on no line");
}

/// "كَتَبَ" with its three fathas, each a glyph of no width, and "كتب" bare beneath it, both in
/// reading order. ADR 1477's rule from a page: the bare word typed is found on both lines, the
/// vowelled word only where its marks are printed, and a word with a damma on neither.
#[test]
fn a_word_typed_without_its_marks_finds_one_printed_with_them() {
    let content = "BT /F1 20 Tf 150 150 Td [<01> 1000 <04> <02> 1000 <04> <03> 1000 <04>] TJ ET \
                   BT /F1 20 Tf 150 100 Td [<01> 1000 <02> 1000 <03>] TJ ET";
    let viewer = boxes_page(
        &["0643", "062A", "0628", "064E"],
        &[500, 500, 500, 0],
        content,
    );
    assert_eq!(
        found(&viewer, "\u{643}\u{62a}\u{628}"),
        2,
        "the bare word, on both lines"
    );
    assert_eq!(
        found(&viewer, "\u{643}\u{64e}\u{62a}\u{64e}\u{628}\u{64e}"),
        1,
        "the vowelled word, only where it is vowelled"
    );
    assert_eq!(
        found(&viewer, "\u{643}\u{64f}\u{62a}\u{628}"),
        0,
        "a damma is on neither"
    );
}

/// How many places on the open page `needle` is found.
fn found(viewer: &Viewer, needle: &str) -> usize {
    let Answer::Found(found) = viewer.query(Query::Find(needle)) else {
        panic!("a search always answers");
    };
    found.len()
}

/// A drawn 200 by 200 page whose Type 3 font draws code `n` (from 1) as a box `widths[n - 1]`
/// thousandths wide, and whose `/ToUnicode` maps it to the code point `characters[n - 1]`.
fn boxes_page(characters: &[&str], widths: &[u32], content: &str) -> Viewer {
    let mut mappings = String::new();
    for (code, character) in (1_u8..).zip(characters) {
        let _ = write!(mappings, "<{code:02X}> <{character}> ");
    }
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
         /CMapName /Arab def /CMapType 2 def 1 begincodespacerange <00> <FF> \
         endcodespacerange {} beginbfchar {mappings}endbfchar \
         endcmap CMapName currentdict /CMap defineresource pop end end",
        characters.len()
    );
    let glyph = "500 0 d0 0 0 450 700 re f";
    let names = "/g ".repeat(characters.len());
    let widths = widths
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 500 700] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /g 6 0 R >> \
         /Encoding << /Type /Encoding /Differences [1 {names}] >> /FirstChar 1 /LastChar {} \
         /Widths [{widths}] /Resources << >> /ToUnicode 7 0 R >>\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{glyph}\nendstream\nendobj\n\
         7 0 obj\n<< /Length {} >>\nstream\n{cmap}\nendstream\nendobj\n",
        content.len(),
        characters.len(),
        glyph.len(),
        cmap.len()
    );
    let mut viewer = Viewer::new(400, 400, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: assemble(&body).into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    serve(&mut viewer, &request);
    viewer
}

/// A word that is in no page of the document is reported as absent, after every page was read.
#[test]
fn a_search_for_a_word_the_document_does_not_hold_reads_every_page_and_says_so() {
    let (mut viewer, _) = opened(800, 1000);
    let mut steps = 0_usize;
    let found = run_search(&mut viewer, "quinquagesima", false, &mut steps);
    assert_eq!(found, None, "no such word");
    // A wrapping search reads every page once and the page it began on twice — the half after the
    // starting point on the way out, the half before it on the way round.
    assert_eq!(
        steps,
        PAGES.saturating_add(1),
        "the whole plan, and no more"
    );
}

/// A search with nothing to look for answers at once rather than leaving a host pumping.
#[test]
fn an_empty_search_is_answered_rather_than_left_running() {
    let (mut viewer, _) = opened(800, 1000);
    let events: Vec<Event> = viewer
        .handle(Command::Find(viewer_core::Find::Start {
            needle: String::new(),
            direction: viewer_core::FindDirection::Forward,
        }))
        .collect();
    let searched: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event, Event::Searched { .. }))
        .collect();
    assert_eq!(searched.len(), 1, "one answer: {events:?}");
    assert!(
        matches!(
            searched[0],
            Event::Searched {
                found: None,
                remaining: 0,
                ..
            }
        ),
        "{searched:?}"
    );
    // And `Find::Continue` with nothing in progress says nothing at all, which is the right
    // answer for a host that pumped once too often.
    let after: Vec<Event> = viewer
        .handle(Command::Find(viewer_core::Find::Continue))
        .collect();
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, Event::Searched { .. })),
        "{after:?}"
    );
}

/// Drives a search to its answer the way a host does, counting the steps it took.
fn run_search(
    viewer: &mut Viewer,
    needle: &str,
    backward: bool,
    steps: &mut usize,
) -> Option<(usize, (usize, usize))> {
    let mut events: Vec<Event> = viewer
        .handle(Command::Find(viewer_core::Find::Start {
            needle: needle.to_owned(),
            direction: if backward {
                viewer_core::FindDirection::Backward
            } else {
                viewer_core::FindDirection::Forward
            },
        }))
        .collect();
    loop {
        *steps = steps.saturating_add(1);
        let mut remaining = 0;
        let mut answer = None;
        let mut asked: Vec<viewer_core::RenderRequest> = Vec::new();
        for event in &events {
            match event {
                Event::Searched {
                    found,
                    remaining: left,
                    ..
                } => {
                    remaining = *left;
                    answer = *found;
                }
                // A search that turns the page asks for the page, exactly as a page turn does —
                // and a host that did not answer would leave the occurrence unselected, because
                // the selection waits for the page it is a range of.
                Event::NeedsRender(request) => asked.push(request.clone()),
                _ => {}
            }
        }
        for request in &asked {
            let _ = serve(viewer, request);
        }
        if let Some(found) = answer {
            return Some((found.page, found.range));
        }
        if remaining == 0 {
            return None;
        }
        events = viewer
            .handle(Command::Find(viewer_core::Find::Continue))
            .collect();
    }
}

/// A second search over the same ground answers exactly what the first did, out of the cache.
///
/// This is the standing gate for every change to the search path — ADRs 0256, 0317, 0330 and 0335
/// each hold it — and it is stated the same way in all four: *a search that returns different
/// results after the change is a defect, not a speed-up*. The proof is in two halves and it needs
/// both:
///
/// - the **answers** are compared, for a needle that is in the document and for one that is not;
/// - the **counters** say the second sweep interpreted nothing, so the second answer was computed
///   from what the cache held rather than from a fresh interpretation that happened to agree.
///
/// `Command::Select(Selection::None)` between the two is what makes them the same question rather
/// than consecutive ones: a search starts after the far end of what is selected, so a second one
/// run over a match would find the one after it.
#[test]
fn a_second_search_answers_what_the_first_did_without_interpreting_a_page_again() {
    let (mut viewer, _) = opened(800, 1000);
    let mut steps = 0_usize;
    let first = run_search(&mut viewer, "compensation", false, &mut steps);
    assert!(
        first.is_some(),
        "the note is about black point compensation"
    );
    let after_first = viewer
        .readback_cache(DOCUMENT)
        .expect("the document is open");
    assert!(after_first.pages > 0, "something was kept: {after_first:?}");
    assert!(after_first.bytes <= after_first.budget, "{after_first:?}");

    viewer
        .handle(Command::Select(Selection::None))
        .for_each(drop);
    let mut again = 0_usize;
    let second = run_search(&mut viewer, "compensation", false, &mut again);
    assert_eq!(second, first, "the same page and the same range");
    assert_eq!(again, steps, "and it took the same number of steps");

    let after_second = viewer
        .readback_cache(DOCUMENT)
        .expect("the document is open");
    assert_eq!(
        after_second.misses, after_first.misses,
        "the second sweep interpreted no page at all: {after_second:?}"
    );
    assert!(after_second.hits > after_first.hits, "{after_second:?}");
    assert_eq!(after_second.evicted, 0, "five pages fit in the budget");

    // A needle that is in no page reads the whole plan, twice, and answers nothing both times.
    let (mut absent, mut absent_again) = (0_usize, 0_usize);
    assert_eq!(
        run_search(&mut viewer, "quinquagesima", false, &mut absent),
        None
    );
    assert_eq!(
        absent,
        PAGES.saturating_add(1),
        "every page and the origin twice"
    );
    let before = viewer.readback_cache(DOCUMENT).expect("open").misses;
    assert_eq!(
        run_search(&mut viewer, "quinquagesima", false, &mut absent_again),
        None
    );
    assert_eq!(absent_again, absent, "the same plan");
    assert_eq!(
        viewer.readback_cache(DOCUMENT).expect("open").misses,
        before,
        "and no page was read a second time"
    );
}

/// An edit forgets the readback of the page it changed, and of no other.
///
/// §12.5.6.10's markup is on page one alone, and what a page says is its content and the
/// annotations its own `/Annots` lists or a person put on it, so the four others are answered out
/// of the cache by the next search (ADR 11264). `settle` reads page one again for its marks, and
/// this document is tagged, so that reading leaves §14.9's structure for its readback and puts
/// nothing back: the page returns to the cache when a search first asks it (ADR 3285).
#[test]
fn an_edit_forgets_the_page_it_changed_and_no_other() {
    let (mut viewer, _) = opened(800, 1000);
    let mut steps = 0_usize;
    assert_eq!(
        run_search(&mut viewer, "quinquagesima", false, &mut steps),
        None
    );
    let filled = viewer
        .readback_cache(DOCUMENT)
        .expect("the document is open");
    assert_eq!(filled.pages, PAGES, "the sweep kept all five: {filled:?}");

    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    viewer
        .handle(Command::Edit(Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }))
        .for_each(drop);
    let emptied = viewer
        .readback_cache(DOCUMENT)
        .expect("the document is open");
    assert_eq!(
        emptied.pages,
        PAGES.saturating_sub(1),
        "the edit forgot the page it is on, which waits for its readback: {emptied:?}"
    );
    // The tally is not reset: it is what says whether the cache is working, and zeroing it on
    // every edit would hide the edit rather than report it.
    assert_eq!(emptied.misses, filled.misses);

    // And the next search takes page one's readback from the page showing, which was read under
    // the state after the edit, and reads none of the others.
    let mut after = 0_usize;
    assert_eq!(
        run_search(&mut viewer, "quinquagesima", false, &mut after),
        None
    );
    let reread = viewer
        .readback_cache(DOCUMENT)
        .expect("the document is open");
    assert_eq!(
        reread.misses, filled.misses,
        "no page interpreted again: {reread:?}"
    );
}

/// A word and its box as `pdftotext -bbox -cropbox` states it: points, origin at the crop
/// box's top-left corner, y growing down.
struct ReferenceWord {
    text: String,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

/// One `name="number"` attribute of one of `pdftotext`'s XML tags.
fn bbox_number(tag: &str, name: &str) -> Option<f32> {
    tag.split_once(&format!("{name}=\""))?
        .1
        .split('"')
        .next()?
        .parse()
        .ok()
}

/// Runs `pdftotext -bbox -cropbox` over page one of a committed document, bounded.
///
/// The reference the drag's endpoints come from — trap 12a's rule that a test needing a point
/// takes it from outside the code under test, applied to the whole drag: `pdf-model`'s
/// corpus instrument (ADR 0323) judges these boxes against our text layer at scale, and this
/// harness composes the rest of the journey — device pixels in, selected text out — from the
/// same reference's answer. `-cropbox` because §14.11.2.1's crop box is the displayed frame
/// and `pdftotext`'s default is the media box (ADR 0323 Finding 1).
fn reference_word_boxes(path: &Path) -> Option<(f32, f32, Vec<ReferenceWord>)> {
    let out = std::env::temp_dir().join(format!(
        "viewer-core-bbox-{}-{:?}.html",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut child = std::process::Command::new("pdftotext")
        .args(["-bbox", "-cropbox", "-f", "1", "-l", "1", "-q"])
        .arg(path)
        .arg(&out)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    // Bounded, as every external process in this tree is: a committed document should be
    // seconds, and a poll loop is what the standard library offers instead of a deadline.
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if started.elapsed() > std::time::Duration::from_secs(30) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            // A poll interval, kept as a timed bound: the verdict is the reference's boxes and
            // never the time; the interval is only how late an exit is seen (ADR 1800).
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    let html = std::fs::read_to_string(&out).ok()?;
    let _ = std::fs::remove_file(&out);

    let (mut width, mut height) = (0.0, 0.0);
    let mut words = Vec::new();
    for line in html.lines() {
        let line = line.trim_start();
        if line.starts_with("<page ") {
            width = bbox_number(line, "width")?;
            height = bbox_number(line, "height")?;
        } else if let Some(open) = line.strip_prefix("<word ") {
            let text = open.split_once('>')?.1.strip_suffix("</word>")?;
            words.push(ReferenceWord {
                text: text.to_owned(),
                x0: bbox_number(open, "xMin")?,
                y0: bbox_number(open, "yMin")?,
                x1: bbox_number(open, "xMax")?,
                y1: bbox_number(open, "yMax")?,
            });
        }
    }
    Some((width, height, words))
}

/// A drag across the reference's word box selects that word — ADR 0323's instrument 1, the
/// composed half.
///
/// The corpus instrument in `pdf-model`'s `text_extraction` binary judges where our text layer
/// *says* the words are against `pdftotext -bbox -cropbox`; this test drives the drag itself
/// through the real boundary — `Command::Pointer` press, drag, release, `Query::Selection` —
/// with **both endpoints taken from the reference's box and neither from this tree's own
/// geometry**. That is trap 12a's rule, and it is what makes this the check that catches
/// `user_space_at`'s mirror on its first run: a viewer that flipped the y axis the wrong way
/// would select the mirror of the reference's word, and the mirror of a word is not the word.
///
/// The viewport is resized to the page's own point size at scale 1, so the map from the
/// reference's frame (y down from the page's top) to device pixels is the identity up to the
/// reported origin — the y flip is entirely the viewer's to get right on the way back in.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one composed journey — reference box to device pixels to selection — and \
              splitting it would hide which half a failure is in"
)]
fn a_drag_across_the_references_word_box_selects_the_word() {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    let Some((ref_width, ref_height, words)) = reference_word_boxes(&path) else {
        panic!("pdftotext is required for this test; it comes with poppler");
    };

    let (mut viewer, events) = opened(800, 1000);
    let request0 = request(&events).clone();
    serve(&mut viewer, &request0);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    // The frame audit in miniature: the reference's page size and ours must be the same frame
    // before a box from one is used as a point in the other (ADR 0323 Finding 1). This
    // document states no /Rotate and no /UserUnit, so the two sizes agree directly.
    assert!(
        (geometry.page.width - ref_width).abs() < 1.0
            && (geometry.page.height - ref_height).abs() < 1.0,
        "pdftotext answers a {ref_width}x{ref_height} page where the viewer shows {:?}",
        geometry.page
    );

    // The page's own point size as the viewport, so device pixels and points coincide.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a page's extent in points is positive and far below u32's range"
    )]
    let events: Vec<Event> = viewer
        .handle(Command::Resize {
            width: ref_width.ceil() as u32,
            height: ref_height.ceil() as u32,
            scale: 1.0,
        })
        .collect();
    let resized = request(&events).clone();
    serve(&mut viewer, &resized);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the resized page still has a geometry");
    };
    assert!(
        (geometry.scale - 1.0).abs() < 0.01,
        "at the page's own size the fit is the identity: {}",
        geometry.scale
    );

    // The three longest words that occur exactly once and carry no markup escapes — unique so
    // that finding the text proves the *place*, which is the whole question.
    let mut unique: Vec<&ReferenceWord> = words
        .iter()
        .filter(|word| {
            word.text.chars().all(char::is_alphanumeric)
                && word.text.chars().count() >= 4
                && words.iter().filter(|other| other.text == word.text).count() == 1
        })
        .collect();
    unique.sort_by_key(|word| std::cmp::Reverse(word.text.len()));
    unique.truncate(3);
    assert!(
        !unique.is_empty(),
        "page one of the note has unique words to drag across"
    );

    for word in unique {
        // The reference's frame is y-down from the page's top, which is the raster's own
        // orientation: a point in it maps to the viewport through origin and scale alone,
        // and the flip back to PDF's y-up space is the viewer's job — the one under test.
        let device = |x: f32, y: f32| {
            (
                geometry.origin.0 + x * geometry.scale,
                geometry.origin.1 + y * geometry.scale,
            )
        };
        let mid = f32::midpoint(word.y0, word.y1);
        let (start, end) = (device(word.x0 - 2.0, mid), device(word.x1 + 2.0, mid));

        viewer
            .handle(Command::Pointer {
                at: start,
                action: PointerAction::Pressed,
            })
            .for_each(drop);
        viewer
            .handle(Command::Pointer {
                at: end,
                action: PointerAction::Dragged,
            })
            .for_each(drop);
        viewer
            .handle(Command::Pointer {
                at: end,
                action: PointerAction::Released,
            })
            .for_each(drop);

        let Answer::Selected(selection) = viewer.query(Query::Selection) else {
            panic!("dragging across {:?} selected nothing", word.text);
        };
        let selected: String = selection
            .text
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            selected.contains(&word.text),
            "the drag across the reference's box for {:?} selected {:?}",
            word.text,
            selection.text
        );
        // A drag two points past each edge must not have swept the line: the box the
        // reference states is the box the selection grew from.
        assert!(
            selected.chars().count() <= word.text.chars().count() + 8,
            "the drag across {:?} took half the line: {:?}",
            word.text,
            selection.text
        );
        viewer
            .handle(Command::Select(Selection::None))
            .for_each(drop);
    }
}

/// A drag across a hollow-font OCR layer selects the word under a full-height band.
///
/// The CSDK 22 shape (ADR 0350): an invisible text layer whose embedded `CIDFontType2`
/// carries real metrics and **no glyph outlines** — the shape on which a reader that derives
/// character boxes from the outlines paints no selection overlay at all, because every box
/// has zero height (old `PDFium`'s `FPDFText_GetCharBox` did). This tree's band is Table 120's
/// `/Ascent`/`/Descent` (ADR 0216), so the drag must select the word and every quad the host
/// is handed to paint must be the descriptor's 11.1 pt tall, not 0.
///
/// The drag's endpoints come from the fixture's own stated layout — trap 12a's rule that the
/// point comes from the document rather than from the code under test, available here in its
/// strongest form because this test's author *is* the document's producer.
#[test]
fn a_drag_across_a_hollow_ocr_layer_selects_under_a_full_height_band() {
    use test_scenes::{
        OCR_ASCENT, OCR_BASELINE, OCR_DESCENT, OCR_FIRST_WORD, OCR_FONT_SIZE, OCR_PAGE, OCR_TEXT_X,
        OcrFont, ocr_advance_for_gid, ocr_gid_for_cid, scanned_ocr_pdf,
    };

    let (page_width, page_height) = OCR_PAGE;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's page is 300x200 points"
    )]
    let mut viewer = Viewer::new(page_width as u32, page_height as u32, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: scanned_ocr_pdf(OcrFont::HollowEmbedded, 3).into(),
            password: None,
            fragment: None,
        })
        .collect();
    serve(&mut viewer, &request(&events).clone());
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the scanned page has a geometry");
    };
    assert!(
        (geometry.scale - 1.0).abs() < 0.01,
        "at the page's own size the fit is the identity: {}",
        geometry.scale
    );

    // The word's extent, from the fixture's own statements: /W widths for CIDs 1..=6, the
    // descriptor's ascent and descent, all at 12 pt (§9.4.4's arithmetic).
    let word_width: f32 = (1..=6)
        .map(|cid| f32::from(ocr_advance_for_gid(ocr_gid_for_cid(cid))) / 1000.0 * OCR_FONT_SIZE)
        .sum();
    let band_height = (OCR_ASCENT - OCR_DESCENT) / 1000.0 * OCR_FONT_SIZE;
    let band_middle = OCR_BASELINE + (OCR_ASCENT + OCR_DESCENT) / 2000.0 * OCR_FONT_SIZE;

    // User space to viewport: scale, origin, and the y flip about the page's height.
    let device = |x: f32, y: f32| {
        (
            geometry.origin.0 + x * geometry.scale,
            geometry.origin.1 + (page_height - y) * geometry.scale,
        )
    };
    let start = device(OCR_TEXT_X - 2.0, band_middle);
    let end = device(OCR_TEXT_X + word_width + 2.0, band_middle);
    for (at, action) in [
        (start, PointerAction::Pressed),
        (end, PointerAction::Dragged),
        (end, PointerAction::Released),
    ] {
        viewer
            .handle(Command::Pointer { at, action })
            .for_each(drop);
    }

    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("dragging across the invisible word selected nothing");
    };
    assert_eq!(
        selection.text.trim(),
        OCR_FIRST_WORD,
        "the drag selects exactly the word under it"
    );
    assert!(
        !selection.quads.is_empty(),
        "a selection the host cannot paint is the defect under test"
    );
    for quad in &selection.quads {
        let height = (quad[1] - quad[7]).abs();
        assert!(
            (height - band_height * geometry.scale).abs() < 0.1,
            "the highlight is the descriptor's {band_height} pt band, not the outlines' 0: \
             {height}"
        );
    }
}

// -------------------------------------------------------------------------------------------
// ISO 32000-2 Table 29's `/PageLayout`
// -------------------------------------------------------------------------------------------

/// The space `crate::layout` puts between two neighbouring pages, in logical pixels.
///
/// Written here as the number the tests below expect rather than read out of the crate, so that a
/// change to the gap has to be made twice — once as a choice and once as a consequence.
const GAP: f32 = 8.0;

/// The geometry of one page of the arrangement, or `None` where it is not on the screen.
fn placed(viewer: &Viewer, page: usize) -> Option<viewer_core::PageGeometry> {
    match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(geometry) => Some(geometry),
        _ => None,
    }
}

/// Opens the five-page note and draws whatever the arrangement asks for.
///
/// A layout is the one thing in this vocabulary that makes `settle` produce **several** render
/// requests, so a fixture that served only the first would leave every page but one without a
/// geometry — which is the failure this helper exists to make impossible.
fn arranged(layout: pdf_model::viewer_preferences::PageLayout) -> Viewer {
    let (mut viewer, events) = opened(800, 1000);
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    // Half size, so that more than one page fits the window. At `Zoom::FitPage` — which is what a
    // document with no `/OpenAction` opens at — a column has exactly one page on the screen, which
    // is correct and shows nothing about the arrangement.
    let events: Vec<Event> = viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(0.5),
            at: None,
        })
        .collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let events: Vec<Event> = viewer.handle(Command::Layout(layout)).collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    viewer
}

/// Every render request in a batch of events, cloned so the viewer can be borrowed again.
fn requests(events: &[Event]) -> Vec<viewer_core::RenderRequest> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .collect()
}

/// Table 29's `OneColumn` — "Display the pages in one column" — puts page two under page one.
///
/// The distance is the first page's *raster* height and the gap, and the two share an x origin:
/// that is what a column is, and it is the whole geometric claim the value makes.
#[test]
fn table_29s_one_column_puts_the_next_page_below_the_one_showing() {
    use pdf_model::viewer_preferences::PageLayout;

    let viewer = arranged(PageLayout::OneColumn);
    let first = placed(&viewer, 0).expect("page one is on the screen");
    let second = placed(&viewer, 1).expect("page two is below it, which is what a column means");
    assert!(
        (second.origin.0 - first.origin.0).abs() < 0.5,
        "one column, so one x: {:?} then {:?}",
        first.origin,
        second.origin
    );
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster height in pixels, which is thousands"
    )]
    let below = first.origin.1 + first.height as f32 + GAP;
    assert!(
        (second.origin.1 - below).abs() < 0.5,
        "page two starts a gap below page one's raster: {below} against {}",
        second.origin.1
    );
}

/// A scroll that crosses a row makes the next page current, and nothing on the screen moves.
///
/// Both halves matter. The first is what "which page am I on" has to mean once a scroll can leave
/// a page behind — and it raises §12.6.3's page events, exactly as an arrow key's turn does. The
/// second is what makes a continuous view one surface rather than a sequence: the scroll is
/// measured from the current page's row, so moving the row has to move the origin by the same
/// distance in the other direction.
#[test]
fn a_scroll_across_a_page_boundary_makes_the_next_page_current() {
    use pdf_model::viewer_preferences::PageLayout;

    let mut viewer = arranged(PageLayout::OneColumn);
    let first = placed(&viewer, 0).expect("page one is on the screen");
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster height in pixels, which is thousands"
    )]
    let step = first.height as f32 + GAP;
    // Not yet: page one's row is still on the screen, so it is still the page being read.
    let events: Vec<Event> = viewer
        .handle(Command::Scroll {
            dx: 0.0,
            dy: step - 50.0,
        })
        .collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { .. })),
        "a page still on the screen has not been turned away from: {events:?}"
    );
    assert!(
        matches!(
            viewer.query(Query::CurrentPage),
            Answer::Page { index: 0, .. }
        ),
        "the topmost page of the column is the one being read"
    );
    let second = placed(&viewer, 1).expect("page two is on the screen below it");
    assert!(
        (second.origin.1 - 50.0).abs() < 0.5,
        "fifty pixels of page two are showing: {:?}",
        second.origin
    );

    // And now: the row has gone above the window, so the page below it is the one being read —
    // and the seventy pixels past the boundary are still seventy pixels, which is what makes the
    // rebase invisible.
    let events: Vec<Event> = viewer
        .handle(Command::Scroll { dx: 0.0, dy: 70.0 })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. })),
        "a page that has scrolled off the top is a page turned: {events:?}"
    );
    assert!(
        matches!(
            viewer.query(Query::CurrentPage),
            Answer::Page { index: 1, .. }
        ),
        "the topmost page of the column is the one being read"
    );
    let second = placed(&viewer, 1).expect("page two is now the current one");
    assert!(
        (second.origin.1 + 20.0).abs() < 0.5,
        "the twenty pixels past the boundary are still twenty pixels: {:?}",
        second.origin
    );
    assert!(
        placed(&viewer, 0).is_none(),
        "and page one, which is off the top, is no longer interpreted — the eviction rule the \
         arrangement supplies"
    );
}

/// Table 29's `TwoPageLeft` shows two pages side by side and **only** two.
///
/// "Display the pages two at a time" is the phrase that separates it from `TwoColumnLeft`: what
/// is on the screen is one row, and the row below it is not reached by scrolling.
#[test]
fn table_29s_two_page_left_shows_exactly_two_pages_side_by_side() {
    use pdf_model::viewer_preferences::PageLayout;

    let viewer = arranged(PageLayout::TwoPageLeft);
    let left = placed(&viewer, 0).expect("page one is on the left");
    let right = placed(&viewer, 1).expect("page two is beside it");
    assert!(
        (left.origin.1 - right.origin.1).abs() < 0.5,
        "a spread shares a top edge: {:?} and {:?}",
        left.origin,
        right.origin
    );
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster width in pixels, which is hundreds"
    )]
    let beside = left.origin.0 + left.width as f32 + GAP;
    assert!(
        (right.origin.0 - beside).abs() < 0.5,
        "page two starts a gap to the right of page one: {beside} against {}",
        right.origin.0
    );
    assert!(
        placed(&viewer, 2).is_none(),
        "two at a time is two, and page three is on the next spread"
    );
}

/// Table 29's `TwoColumnRight` leaves page one alone, which is what "odd-numbered … on the right"
/// says once the first page is counted as page **one**.
///
/// The arrangement a bound book has: a lone cover on the right, then two-page spreads. The test
/// is that page two is *not* beside page one — it opens the next row, with page three.
#[test]
fn table_29s_two_column_right_leaves_page_one_alone_on_its_row() {
    use pdf_model::viewer_preferences::PageLayout;

    let viewer = arranged(PageLayout::TwoColumnRight);
    let first = placed(&viewer, 0).expect("page one is on the screen");
    let second = placed(&viewer, 1).expect("page two opens the row below it");
    assert!(
        second.origin.1 > first.origin.1,
        "page two is on the next row, not beside page one: {:?} and {:?}",
        first.origin,
        second.origin
    );
    let third = placed(&viewer, 2).expect("page three is beside page two");
    assert!(
        (third.origin.1 - second.origin.1).abs() < 0.5,
        "pages two and three share a row: {:?} and {:?}",
        second.origin,
        third.origin
    );
    assert!(
        second.origin.0 < third.origin.0,
        "and page three — odd-numbered — is the right-hand one: {:?} and {:?}",
        second.origin,
        third.origin
    );
}

/// A link is still a link after a continuous scroll has moved the page under the pointer.
///
/// Trap 12a's rule twice over: the point comes from the **document** — `basicapi.pdf` states the
/// rectangle — and the mapping is asked of the viewer rather than reproduced here. What it
/// catches is a hit test that kept using the placement the page had before the scroll, which is
/// the defect a continuous layout makes possible and a single-page one cannot.
#[test]
fn a_link_is_hit_where_the_column_has_moved_the_page_to() {
    use pdf_model::viewer_preferences::PageLayout;

    let Some(bytes) = corpus_bytes("basicapi.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let before = device_point(&viewer, LINK_RECT, PAGE_HEIGHT);
    assert!(matches!(
        viewer.query(Query::LinkAt(before)),
        Answer::Link(true)
    ));

    let events: Vec<Event> = viewer
        .handle(Command::Layout(PageLayout::OneColumn))
        .collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let events: Vec<Event> = viewer
        .handle(Command::Scroll { dx: 0.0, dy: 100.0 })
        .collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let after = device_point(&viewer, LINK_RECT, PAGE_HEIGHT);
    assert!(
        (before.1 - after.1 - 100.0).abs() < 0.5,
        "a hundred pixels of scroll moved the link a hundred pixels up: {before:?} then {after:?}"
    );
    assert!(
        matches!(viewer.query(Query::LinkAt(after)), Answer::Link(true)),
        "and the link is where the geometry says it is: {after:?}"
    );
    assert!(
        matches!(viewer.query(Query::LinkAt(before)), Answer::Link(false)),
        "and no longer where it was: {before:?}"
    );
}

/// **A drag that crosses a page boundary selects both pages' text**, which is what Table 29's
/// continuous arrangements made an ordinary gesture rather than an exotic one.
///
/// A range of *one* page's readback would stop a drag that reached the page below at the
/// boundary, selecting the first page's half of a paragraph and nothing after it, silently. Both
/// ends of a selection name their own page — §12.4.2 gives no document-wide offset and this does
/// not invent one — so the
/// first page contributes its tail, any page between contributes the whole of itself, and the
/// last contributes its head.
///
/// The points are taken from the geometry the viewer reports for **each** page rather than from
/// one page's and an assumption about the other, which is `doc/traps/the-interactive-loop.md`
/// trap 12a's rule: a test that computed the second point itself would agree with a mapping that
/// was wrong in both places.
#[test]
fn a_drag_across_a_page_boundary_selects_both_pages() {
    use pdf_model::viewer_preferences::PageLayout;

    let mut viewer = arranged(PageLayout::OneColumn);
    let first = placed(&viewer, 0).expect("page one is on the screen");
    let second = placed(&viewer, 1).expect("a column shows page two below page one");
    // A fraction across and down each page's own raster, through that page's own geometry.
    let on = |geometry: &viewer_core::PageGeometry, across: f32, down: f32| {
        (
            geometry.origin.0 + geometry.page.width * across * geometry.scale,
            geometry.origin.1 + geometry.page.height * down * geometry.scale,
        )
    };
    viewer
        .handle(Command::Pointer {
            at: on(&first, 0.1, 0.1),
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    viewer
        .handle(Command::Pointer {
            at: on(&second, 0.9, 0.9),
            action: PointerAction::Dragged,
        })
        .for_each(drop);
    viewer
        .handle(Command::Pointer {
            at: on(&second, 0.9, 0.9),
            action: PointerAction::Released,
        })
        .for_each(drop);
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("a drag across two pages is a selection");
    };
    let (across, quads) = (selected.text.into_owned(), selected.quads.len());
    assert!(
        across.contains('\n'),
        "two pages' readbacks are joined by a line break: {across:?}"
    );

    // What each page reads back on its own, asked of the viewer the way a person asks — which is
    // also the property `selection_census` holds `Selection::All` to.
    let whole_page = |viewer: &mut Viewer, page: usize| -> String {
        let events: Vec<Event> = viewer
            .handle(Command::GoTo(PageTarget::Index(page)))
            .collect();
        for request in requests(&events) {
            serve(viewer, &request);
        }
        viewer
            .handle(Command::Select(Selection::All))
            .for_each(drop);
        match viewer.query(Query::Selection) {
            Answer::Selected(selected) => selected.text.into_owned(),
            other => panic!("page {page} reads back as something: {other:?}"),
        }
    };
    let one = whole_page(&mut viewer, 0);
    let two = whole_page(&mut viewer, 1);
    // A word the *second* page has and the first has not, taken from the document rather than
    // chosen here: if the drag had stopped at the boundary the selection could not contain it.
    let only_on_two = two
        .split_whitespace()
        .find(|word| word.len() > 6 && !one.contains(*word))
        .expect("the second page says something the first does not");
    assert!(
        across.contains(only_on_two),
        "the drag reached the second page: {only_on_two:?} is not in {across:?}"
    );
    let only_on_one = one
        .split_whitespace()
        .find(|word| word.len() > 6 && !two.contains(*word))
        .expect("the first page says something the second does not");
    assert!(
        across.contains(only_on_one),
        "and it kept the first page's half: {only_on_one:?} is not in {across:?}"
    );
    // Both pages' shapes, so a host draws the highlight over both halves rather than over one.
    viewer
        .handle(Command::Select(Selection::None))
        .for_each(drop);
    assert!(
        quads > 0,
        "a selection over two pages has shapes over both of them"
    );
}

/// **`Selection::All` is still one page**, which is the identity two instruments rest on.
///
/// A selection that crosses pages exists now, and the command that selects "everything" is
/// deliberately not it: a range is into a page's readback, `selection_census` asserts that this
/// answer is `pdf_model::Interpretation::text` byte for byte, and `pdf-retrieve`'s default answer
/// is the same identity (ADR 0257). The page break above joins two readbacks and belongs to
/// neither, so a command that quietly selected several pages would put a character into that
/// string that no page states.
#[test]
fn selecting_everything_is_one_pages_readback_even_in_a_column() {
    use pdf_model::viewer_preferences::PageLayout;

    let mut viewer = arranged(PageLayout::OneColumn);
    assert!(
        placed(&viewer, 1).is_some(),
        "the column is showing more than one page, which is what makes this a question"
    );
    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("everything on the current page is a selection");
    };
    assert!(
        !selected.text.contains('\n') || !selected.text.is_empty(),
        "a readback may hold line breaks of its own"
    );
    assert!(
        matches!(selected.text, std::borrow::Cow::Borrowed(_)),
        "one page's selection is a slice of that page's readback and not a copy of it"
    );
}

/// The three questions about a *page* answer for every page the arrangement is showing.
///
/// **What this pins is the population rather than the contents.** `Query::Reports`,
/// `Query::Readback` and `Query::AccessibilityTree` each read one page's interpretation, and
/// under Table 29's default that page and the screen are the same thing — so a column is the only
/// arrangement in which the difference is visible at all. A host given the current page's answer
/// for a screen holding four would be silent about three of them, and silent in the direction
/// nobody checks: the pages a person can see and nothing has spoken about.
///
/// Each entry names its page, because a note that did not say which page it was about would be a
/// note about one of four.
#[test]
fn the_three_page_questions_answer_for_every_page_of_a_column() {
    use pdf_model::viewer_preferences::PageLayout;

    let viewer = arranged(PageLayout::OneColumn);
    let on_screen: Vec<usize> = (0..PAGES)
        .filter(|page| placed(&viewer, *page).is_some())
        .collect();
    assert!(
        on_screen.len() > 1,
        "the column is showing more than one page, which is what makes this a question"
    );

    let Answer::Reports(reports) = viewer.query(Query::Reports) else {
        panic!("a document with pages on the screen answers");
    };
    assert_eq!(
        reports.iter().map(|page| page.page).collect::<Vec<usize>>(),
        on_screen,
        "one entry per page the arrangement shows, in page order"
    );

    let Answer::Readback(counts) = viewer.query(Query::Readback) else {
        panic!("a document with pages on the screen answers");
    };
    assert_eq!(
        counts.iter().map(|page| page.page).collect::<Vec<usize>>(),
        on_screen,
        "the codes a page cost its reader are that page's"
    );

    let Answer::Accessibility(structure) = viewer.query(Query::AccessibilityTree) else {
        panic!("a document with pages on the screen answers");
    };
    assert_eq!(
        structure
            .iter()
            .map(|page| page.page)
            .collect::<Vec<usize>>(),
        on_screen,
        "a screen reader walking a column is told about every page in it"
    );
}

/// A page turn under `SinglePage` still answers about exactly the page being shown.
///
/// The other side of the test above, and the one that would catch an answer built out of every
/// page the *document* has rather than every page the *screen* has: under Table 29's default one
/// page is on the screen, so all three questions answer with exactly one entry and its number is
/// the page a person is looking at.
#[test]
fn a_single_page_window_answers_about_that_page_and_no_other() {
    let (mut viewer, events) = opened(800, 1000);
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let events: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(2))).collect();
    for request in requests(&events) {
        serve(&mut viewer, &request);
    }
    let Answer::Accessibility(structure) = viewer.query(Query::AccessibilityTree) else {
        panic!("a document with a page on the screen answers");
    };
    assert_eq!(
        structure
            .iter()
            .map(|page| page.page)
            .collect::<Vec<usize>>(),
        vec![2],
        "one page is on the screen and it is page three"
    );
    let Answer::Reports(reports) = viewer.query(Query::Reports) else {
        panic!("a document with a page on the screen answers");
    };
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports.first().map(|page| page.page), Some(2));
}

/// §14.7.5.3's object reference names a **widget**, so the node it makes says what that widget is.
///
/// **The defect this exists for is a sentence a screen reader said and nothing else could hear.**
/// `referenced_objects` keyed its map by the annotation and stored the *field's* control under
/// every one of them, and `pdf_model::form::Control::RadioButton`'s `on` is "[w]hether any widget
/// of the set is on" — so once one button of a set was chosen, AT-SPI reported all of them
/// `checked`. Found by driving `Action.DoAction` over a real bus on this document and reading
/// `GetState` back after each click (ADR 0630).
///
/// ISO 32000-2 §12.7.5.2.4: "Like check boxes, individual radio buttons have two states, on and
/// off", and §12.7.5.2.3 makes the exclusion a `shall` where Table 229 bit 26 is clear — "at most
/// one radio button in a field shall be set at a time".
///
/// `annotation-button-widget.pdf` is the witness `doc/verify.md` names for §14.8.4.7.2's controls:
/// its second radio field states `/V /1`, and of that field's two widgets only the one whose
/// `/AP /N` is keyed by `1` is on.
#[test]
fn each_radio_button_of_a_set_says_whether_it_is_on_rather_than_whether_the_field_is() {
    let Some(bytes) = corpus_bytes("annotation-button-widget.pdf") else {
        return;
    };
    let mut viewer = Viewer::new(900, 1200, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let radios: Vec<bool> = pages
        .iter()
        .flat_map(|page| page.nodes.iter())
        .filter_map(|node| match node.control {
            Some(Control::RadioButton { on, .. }) => Some(on),
            _ => None,
        })
        .collect();
    assert_eq!(
        radios.len(),
        6,
        "three radio button fields with two widgets apiece"
    );
    assert_eq!(
        radios.iter().filter(|on| **on).count(),
        1,
        "exactly one of the six is on, which is the one whose field states its appearance state: \
         {radios:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// §7.11.4's embedded files attached and detached, and the four levels over both homes (ADR 0814).
// ---------------------------------------------------------------------------------------------

/// The file the attach tests put in: a sentence no fixture contains, so reading it back is the
/// writer's doing and nobody else's.
const ATTACHED: &[u8] = b"the quarter's figures, attached by the reader\n";

/// A device point inside the one page of [`certified_form`], for the page home.
fn a_point_on_the_page(viewer: &Viewer) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    (
        geometry.origin.0 + geometry.page.width * 0.5 * geometry.scale,
        geometry.origin.1 + geometry.page.height * 0.5 * geometry.scale,
    )
}

/// [`Edit::Attach`] for one of the two homes, under one name.
fn attach(viewer: &Viewer, home: viewer_core::AttachHome, name: &str) -> Edit {
    let home = match home {
        viewer_core::AttachHome::Document => viewer_core::AttachHome::Document,
        viewer_core::AttachHome::Page { .. } => viewer_core::AttachHome::Page {
            at: a_point_on_the_page(viewer),
        },
    };
    Edit::Attach {
        bytes: ATTACHED.to_vec().into(),
        name: name.to_owned(),
        description: Some("figures".to_owned()),
        mime: Some("text/plain".to_owned()),
        home,
    }
}

/// The two homes, as [`attach`] takes them; the page's point is filled in per viewer.
const HOMES: [viewer_core::AttachHome; 2] = [
    viewer_core::AttachHome::Document,
    viewer_core::AttachHome::Page { at: (0.0, 0.0) },
];

/// `CLAUDE.md`'s four levels, over both of §7.11.4.1's homes, against a document whose author
/// certified it at §12.8.2.2's `/P` 1 — which withholds bit 4's modification and bit 6's
/// annotation alike, so both homes are restricted and the *level* is what varies. One function
/// per level, below, each saying what that level owes; the notes name what withheld the
/// operation and what became of it, in the tail each level owns.
#[test]
fn every_level_answers_an_attach_in_both_homes() {
    for home in HOMES {
        let operation = match home {
            viewer_core::AttachHome::Document => pdf_model::restriction::Operation::Modify,
            viewer_core::AttachHome::Page { .. } => pdf_model::restriction::Operation::Annotate,
        };
        an_attach_at_on_is_refused(home, operation);
        an_attach_at_off_is_done_in_silence(home);
        an_attach_at_ask_waits_for_the_answer(home, operation);
        an_attach_at_warn_is_done_and_said(home, operation);
    }
}

/// `On`: `Event::Refused`, nothing done, nothing dirty, and the note names the clause.
fn an_attach_at_on_is_refused(
    home: viewer_core::AttachHome,
    operation: pdf_model::restriction::Operation,
) {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::On);
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(&viewer, home, "on.txt")))
        .collect();
    let [
        Event::Refused {
            operation: refused,
            notes,
            ..
        },
    ] = events.as_slice()
    else {
        panic!("{home:?} at On: one refusal and nothing else: {events:?}");
    };
    assert_eq!(*refused, operation, "{home:?}");
    assert!(
        notes[0].contains("§12.8.2.2's /P 1") && notes[0].contains("was not done"),
        "{home:?}: {notes:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));
}

/// `Off`: done — `Event::Dirty` and `Event::AttachmentsChanged` — and nothing said about the
/// document's assertions, because turning them off is the reader's (`CLAUDE.md`).
fn an_attach_at_off_is_done_in_silence(home: viewer_core::AttachHome) {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::Off);
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(&viewer, home, "off.txt")))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{home:?} at Off: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{home:?} at Off: {events:?}"
    );
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::Refused { .. } | Event::Asking { .. } | Event::Warned { .. }
        )),
        "{home:?} at Off says nothing about the document's assertions: {events:?}"
    );
}

/// `Ask`: `Event::Asking` and nothing done; a `no` is silent and changes nothing, a `yes` does
/// the held edit exactly as `Off` would have, and an answer to nothing outstanding does nothing.
fn an_attach_at_ask_waits_for_the_answer(
    home: viewer_core::AttachHome,
    operation: pdf_model::restriction::Operation,
) {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::Ask);
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(&viewer, home, "ask.txt")))
        .collect();
    let [
        Event::Asking {
            operation: asked,
            notes,
            document,
            ..
        },
    ] = events.as_slice()
    else {
        panic!("{home:?} at Ask: one question and nothing done: {events:?}");
    };
    assert_eq!(*asked, operation);
    assert!(
        notes[0].contains("waiting on your answer"),
        "{home:?}: {notes:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));
    let document = *document;
    let declined: Vec<_> = viewer
        .handle(Command::Answer {
            document,
            proceed: false,
        })
        .collect();
    assert!(
        declined.is_empty(),
        "{home:?}: a no is silent: {declined:?}"
    );
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));
    viewer
        .handle(Command::Edit(attach(&viewer, home, "ask.txt")))
        .for_each(drop);
    let agreed: Vec<_> = viewer
        .handle(Command::Answer {
            document,
            proceed: true,
        })
        .collect();
    assert!(
        agreed
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "{home:?}: {agreed:?}"
    );
    assert!(
        agreed
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{home:?}: {agreed:?}"
    );
    let again: Vec<_> = viewer
        .handle(Command::Answer {
            document,
            proceed: true,
        })
        .collect();
    assert!(
        again.is_empty(),
        "an answer to nothing outstanding does nothing"
    );
}

/// `Warn`: done, and `Event::Warned` **after** the `Dirty` it caused — the state first, then the
/// sentence about it — with the note's tail saying it was done anyway.
fn an_attach_at_warn_is_done_and_said(
    home: viewer_core::AttachHome,
    operation: pdf_model::restriction::Operation,
) {
    let mut viewer = opened_with(certified_form(1), RestrictionLevel::Warn);
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(&viewer, home, "warn.txt")))
        .collect();
    let dirty = events
        .iter()
        .position(|event| matches!(event, Event::Dirty { dirty: true, .. }))
        .unwrap_or_else(|| panic!("{home:?} at Warn is done: {events:?}"));
    let warned = events
        .iter()
        .position(|event| matches!(event, Event::Warned { .. }))
        .unwrap_or_else(|| panic!("{home:?} at Warn says so: {events:?}"));
    assert!(
        dirty < warned,
        "the state first, then the sentence: {events:?}"
    );
    let Event::Warned {
        operation: warned_about,
        notes,
        ..
    } = &events[warned]
    else {
        unreachable!("found above");
    };
    assert_eq!(*warned_about, operation);
    assert!(notes[0].contains("was done anyway"), "{home:?}: {notes:?}");
}

/// Which of Table 22's bits a file attached on a page reads, decided from the text and pinned
/// here: §12.8.2.2's level 3 permits "annotation creation" and no level permits the residual
/// modification, so a certification at `/P` 3 admits a file on a page and refuses one in the tree.
#[test]
fn a_certification_permitting_annotations_admits_a_file_on_a_page_and_not_in_the_tree() {
    let mut viewer = opened_with(certified_form(3), RestrictionLevel::On);
    let on_page: Vec<_> = viewer
        .handle(Command::Edit(attach(
            &viewer,
            viewer_core::AttachHome::Page { at: (0.0, 0.0) },
            "page.txt",
        )))
        .collect();
    assert!(
        on_page
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "bit 6's annotation, which level 3 permits: {on_page:?}"
    );
    let in_tree: Vec<_> = viewer
        .handle(Command::Edit(attach(
            &viewer,
            viewer_core::AttachHome::Document,
            "tree.txt",
        )))
        .collect();
    assert!(
        matches!(
            in_tree.as_slice(),
            [Event::Refused {
                operation: pdf_model::restriction::Operation::Modify,
                ..
            }]
        ),
        "bit 4's residual, which no level permits: {in_tree:?}"
    );
}

/// The whole life of an attachment in the viewer: listed the moment it is attached, gone on
/// undo, back on redo, out on detach, and — after a save — in the file, read back by this tree's
/// own reader with the bytes intact and the producer's bytes under them (§7.5.6).
#[test]
fn an_attached_file_is_listed_at_once_undone_redone_detached_and_saved() {
    let mut viewer = opened_with(certified_form(2), RestrictionLevel::On);
    let names = |viewer: &Viewer| match viewer.query(Query::Attachments) {
        Answer::Attachments(files) => files.into_iter().map(|file| file.name).collect::<Vec<_>>(),
        _ => panic!("a list"),
    };
    assert_eq!(names(&viewer), [] as [String; 0]);

    // A certification at /P 2 withholds bit 4's residual; the reader turns that off.
    viewer
        .handle(Command::Restrict(viewer_core::RestrictionScope::Window(
            viewer_core::RestrictionPolicy::uniform(RestrictionLevel::Off),
        )))
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(
            &viewer,
            viewer_core::AttachHome::Document,
            "figures.txt",
        )))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{events:?}"
    );
    assert_eq!(names(&viewer), ["figures.txt"]);

    // The same name again is §7.9.6's overlap, said and not logged.
    let twice: Vec<_> = viewer
        .handle(Command::Edit(attach(
            &viewer,
            viewer_core::AttachHome::Document,
            "figures.txt",
        )))
        .collect();
    assert!(
        matches!(twice.as_slice(), [Event::Reported { notes, .. }] if notes[0].contains("§7.9.6")),
        "{twice:?}"
    );

    // Out of the list on undo, back on redo, and the list says so each time.
    let undone: Vec<_> = viewer.handle(Command::Undo).collect();
    assert!(
        undone
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{undone:?}"
    );
    assert_eq!(names(&viewer), [] as [String; 0]);
    viewer.handle(Command::Redo).for_each(drop);
    assert_eq!(names(&viewer), ["figures.txt"]);

    // Extracted before it is saved, from the list it is in.
    let out: Vec<_> = viewer
        .handle(Command::Extract {
            name: "figures.txt".to_owned(),
        })
        .collect();
    assert!(
        matches!(out.as_slice(), [Event::Extracted { bytes, .. }] if bytes == ATTACHED),
        "{out:?}"
    );

    // Saved: the file is in the tree of what was written, bytes and checksum agreeing.
    let saved: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = saved
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("the fixture can be updated: {saved:?}");
    };
    assert!(bytes.starts_with(&certified_form(2)));
    let reopened = pdf_syntax::Document::open(bytes.clone()).expect("a PDF");
    let files = pdf_model::attachment::attachments(&reopened);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "figures.txt");
    assert_eq!(
        reopened.decoded_stream_data(&files[0].stream).as_deref(),
        Some(ATTACHED)
    );
    assert_eq!(files[0].checksum_matches(ATTACHED), Some(true));
    // The host's word that the update is on disk takes the mark off (ADR 8415).
    let on_disk = written(&saved);
    viewer.handle(on_disk).for_each(drop);
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));

    // Detached: gone from the list now, dirty again, and a name nothing files is said.
    let detached: Vec<_> = viewer
        .handle(Command::Edit(Edit::Detach {
            name: "figures.txt".to_owned(),
        }))
        .collect();
    assert!(
        detached
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{detached:?}"
    );
    assert_eq!(names(&viewer), [] as [String; 0]);
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(true)));
    let nothing: Vec<_> = viewer
        .handle(Command::Edit(Edit::Detach {
            name: "figures.txt".to_owned(),
        }))
        .collect();
    assert!(
        matches!(nothing.as_slice(), [Event::Reported { .. }]),
        "{nothing:?}"
    );
}

/// A file dropped on a page draws its icon at once — §12.5.6.15's `PushPin`, synthesised by
/// this tree — and after a save the page's `/Annots` reaches it.
#[test]
fn a_file_dropped_on_a_page_draws_its_icon_at_once_and_is_on_the_page_after_a_save() {
    let mut viewer = opened_with(certified_form(3), RestrictionLevel::On);
    let before = viewer
        .handle(Command::Resize {
            width: 400,
            height: 200,
            scale: 1.0,
        })
        .collect::<Vec<_>>();
    let plain = request(&before).clone();
    let ink_before = count_ink(&raster(&plain));
    let events: Vec<_> = viewer
        .handle(Command::Edit(attach(
            &viewer,
            viewer_core::AttachHome::Page { at: (0.0, 0.0) },
            "dropped.txt",
        )))
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::AttachmentsChanged { .. })),
        "{events:?}"
    );
    let drawn = request(&events).clone();
    assert!(
        count_ink(&raster(&drawn)) > ink_before,
        "the icon is on the page before anything is saved"
    );

    let saved: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = saved
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("the fixture can be updated: {saved:?}");
    };
    let reopened = pdf_syntax::Document::open(bytes.clone()).expect("a PDF");
    let page = pdf_model::Pages::new(&reopened).get(0).expect("the page");
    let file = pdf_model::retrieval::annotations(&reopened, &page)
        .iter()
        .find_map(|annotation| pdf_model::attachment::of_annotation(&reopened, annotation))
        .expect("the page's annotation names the file");
    assert_eq!(file.name, "dropped.txt");
    assert_eq!(
        file.description.as_deref(),
        Some("figures"),
        "§12.5.6.15: the annotation's /Contents"
    );
    assert_eq!(
        reopened.decoded_stream_data(&file.stream).as_deref(),
        Some(ATTACHED)
    );
}

/// Pixels that are not white, over a raster: the crudest measure of ink, and enough to tell a
/// page with an icon from the same page without one.
fn count_ink(raster: &pdf_render::Raster) -> usize {
    raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] < 250 || pixel[1] < 250 || pixel[2] < 250)
        .count()
}

/// A page interpreted ahead of the first viewport is asked to be drawn as the page the first
/// viewport would have interpreted: the same display list into the same target, and nothing asked
/// for while there is no viewport to draw into (ADR 1531).
///
/// What `quorra` does on its document thread while the graphics device comes up. The comparison
/// is with a viewer that did not anticipate, so the test cannot be satisfied by a list that is
/// merely plausible.
#[test]
fn a_page_interpreted_ahead_is_drawn_as_the_first_resize_would_draw_it() {
    let resize = || Command::Resize {
        width: 800,
        height: 600,
        scale: 1.0,
    };
    let (mut ahead, _) = opened(0, 0);
    let anticipated: Vec<Event> = ahead.anticipate().collect();
    assert!(
        !anticipated
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_))),
        "no render is asked for before there is a viewport"
    );
    let ahead_events: Vec<Event> = ahead.handle(resize()).collect();

    let (mut plain, _) = opened(0, 0);
    let plain_events: Vec<Event> = plain.handle(resize()).collect();

    let (anticipated, interpreted) = (request(&ahead_events), request(&plain_events));
    assert_eq!(anticipated.target, interpreted.target, "the same target");
    assert!(
        anticipated.list == interpreted.list,
        "the display list interpreted ahead is the one the first resize interprets"
    );
    assert!(
        anticipated.list.command_count() > 0,
        "the page drew something, so the comparison compared something"
    );
}

/// Anticipating with nothing open is nothing: no event, and the viewer still opens and draws.
#[test]
fn anticipating_with_no_document_open_does_nothing() {
    let mut viewer = Viewer::new(0, 0, 1.0);
    assert_eq!(viewer.anticipate().count(), 0, "nothing to interpret");
}

/// A tagged page whose text Table 380 decorates and raises: an underlined paragraph with a raised
/// span and a struck-through red one inside it, and an underlined `Div` around a paragraph.
fn with_inline_attributes() -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 60 Td /P <</MCID 0>> BDC (E = mc) Tj EMC \
         /Span <</MCID 1>> BDC 4 Ts (2) Tj EMC 0 Ts /Span <</MCID 2>> BDC ( gone) Tj EMC ET\n\
         BT /F1 12 Tf 20 30 Td /P <</MCID 3>> BDC (plain) Tj EMC ET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
          /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R \
          /Resources << /Font << /F1 7 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         6 0 obj\n<< >>\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         8 0 obj\n<< /Type /StructTreeRoot /K [9 0 R 12 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0 10 0 R 11 0 R] \
          /A << /O /Layout /TextDecorationType /Underline >> >>\nendobj\n\
         10 0 obj\n<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K [1] \
          /A << /O /Layout /BaselineShift 4 >> >>\nendobj\n\
         11 0 obj\n<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K [2] \
          /A << /O /Layout /TextDecorationType /LineThrough /TextDecorationColor [1 0 0] >> >>\
          \nendobj\n\
         12 0 obj\n<< /Type /StructElem /S /Div /P 8 0 R /Pg 3 0 R /K [13 0 R] \
          /A << /O /Layout /TextDecorationType /Underline >> >>\nendobj\n\
         13 0 obj\n<< /Type /StructElem /S /P /P 12 0 R /Pg 3 0 R /K [3] >>\nendobj\n",
        content.len(),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ISO 32000-2 §14.8.5.4.4's decoration and position reach the accessibility tree by each cell's
/// own reach (ADR 2384): `/TextDecorationType` "inheritable only for directly nested ILSEs" and
/// "shall not apply to nested BLSEs", `/TextDecorationColor` beside it, and `/BaselineShift`'s
/// sign read as a superscript.
#[test]
fn table_380s_decoration_and_shift_reach_the_elements_own_text() {
    use pdf_model::structure::{TextDecoration, TextPosition};
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: with_inline_attributes().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first_frame = request(&events).clone();
    serve(&mut viewer, &first_frame);
    let nodes = match viewer.query(Query::AccessibilityTree) {
        Answer::Accessibility(pages) => on_one_page(pages),
        other => panic!("the query always answers: {other:?}"),
    };
    let drawn_as = |name: &str| {
        let node = nodes
            .iter()
            .find(|node| node.name.trim() == name)
            .unwrap_or_else(|| panic!("{name} is on the page: {nodes:?}"));
        assert!(!node.lines.is_empty(), "{name} has runs to carry it");
        (node.decoration, node.decoration_colour, node.position)
    };
    assert_eq!(
        drawn_as("E = mc"),
        (TextDecoration::Underline, None, TextPosition::Normal)
    );
    assert_eq!(
        drawn_as("2"),
        (TextDecoration::Underline, None, TextPosition::Sup),
        "a directly nested ILSE takes the paragraph's underline, and its own shift raises it"
    );
    assert_eq!(
        drawn_as("gone"),
        (
            TextDecoration::LineThrough,
            Some([1.0, 0.0, 0.0]),
            TextPosition::Normal
        )
    );
    assert_eq!(
        drawn_as("plain"),
        (TextDecoration::None, None, TextPosition::Normal),
        "a block inside the underlined Div is not underlined"
    );
}

// This fixture uses an explicit PDF 2.0
// standard structure namespace on every element, an exact classic xref table, and the ParentTree
// mapping required to associate each page MCID with its structure element.
fn with_struct_element_text_replacements(replacements: bool) -> Vec<u8> {
    let content = concat!(
        "BT /F1 12 Tf 10 80 Td ",
        "/Formula <</MCID 0>> BDC (A) Tj EMC 40 0 Td ",
        "/P <</MCID 1>> BDC (9) Tj EMC 40 0 Td ",
        "/P <</MCID 2>> BDC (plain) Tj EMC 40 0 Td ",
        "/Formula <</MCID 3>> BDC (x2) Tj EMC ET\n",
    );
    let replacement = if replacements {
        " /ActualText (fi)"
    } else {
        ""
    };
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Audit def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <41> <FB01> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end";
    let body = format!(
        concat!(
            "1 0 obj\n<< /Type /Catalog /Version /2.0 /Pages 2 0 R /StructTreeRoot 6 0 R ",
            "/MarkInfo << /Marked true >> >>\nendobj\n",
            "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R ",
            "/Resources << /Font << /F1 5 0 R >> >> /StructParents 0 >>\nendobj\n",
            "4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
            "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /fi] >> /ToUnicode 14 0 R >>\nendobj\n",
            "6 0 obj\n<< /Type /StructTreeRoot /K 13 0 R ",
            "/ParentTree 11 0 R /ParentTreeNextKey 1 /Namespaces [12 0 R] >>\nendobj\n",
            "7 0 obj\n<< /Type /StructElem /S /Formula /NS 12 0 R /P 13 0 R /Pg 3 0 R /K [0]{replacement} >>\nendobj\n",
            "8 0 obj\n<< /Type /StructElem /S /P /NS 12 0 R /P 13 0 R /Pg 3 0 R /K [1] ",
            ">>\nendobj\n",
            "9 0 obj\n<< /Type /StructElem /S /P /NS 12 0 R /P 13 0 R /Pg 3 0 R /K [2] >>\nendobj\n",
            "10 0 obj\n<< /Type /StructElem /S /Formula /NS 12 0 R /P 13 0 R /Pg 3 0 R /K [3] ",
            "/Alt (x squared) >>\nendobj\n",
            "11 0 obj\n<< /Nums [0 [7 0 R 8 0 R 9 0 R 10 0 R]] >>\nendobj\n",
            "12 0 obj\n<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>\nendobj\n",
            "13 0 obj\n<< /Type /StructElem /S /Document /NS 12 0 R /P 6 0 R /K [7 0 R 8 0 R 9 0 R 10 0 R] >>\nendobj\n",
            "14 0 obj\n<< /Length {cmap_length} >>\nstream\n{cmap}\nendstream\nendobj\n",
        ),
        content.len(),
        content = content,
        replacement = replacement,
        cmap = cmap,
        cmap_length = cmap.len()
    );

    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn open_for_actualtext_test(bytes: Vec<u8>) -> (Viewer, pdf_render::Raster) {
    let parsed = pdf_syntax::Document::open(bytes.clone()).expect("exact fixture");
    assert!(!parsed.was_recovered());
    let page = pdf_model::Pages::new(&parsed).get(0).expect("one page");
    let interpretation = pdf_model::interpret(&parsed, &page);
    assert!(
        interpretation.is_complete(),
        "{:?}",
        interpretation.unsupported
    );
    assert!(interpretation.glyphs > 0);
    let mut viewer = Viewer::new(400, 300, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = request(&events).clone();
    let raster = CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU backend draws this page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster.clone()),
        })
        .for_each(drop);
    (viewer, raster)
}

fn actualtext_words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

/// The visible ligature maps to U+FB01; `ActualText` supplies the equivalent two characters fi.
/// Formula Alt remains a separate accessibility description, not a character substitution.
fn checked_structure_actualtext_viewer() -> Viewer {
    let (mut raw, raw_raster) =
        open_for_actualtext_test(with_struct_element_text_replacements(false));
    let (mut viewer, raster) =
        open_for_actualtext_test(with_struct_element_text_replacements(true));
    assert_eq!(raster.data, raw_raster.data);
    raw.handle(Command::Select(Selection::All)).for_each(drop);
    let Answer::Selected(selected) = raw.query(Query::Selection) else {
        panic!("raw text is selectable");
    };
    assert_eq!(actualtext_words(&selected.text), ["ﬁ", "9", "plain", "x2"]);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("accessibility query");
    };
    let nodes = on_one_page(pages);
    assert!(
        nodes
            .iter()
            .any(|node| node.role == "Formula" && node.name == "x squared" && node.substituted),
        "Alt control: {nodes:?}"
    );
    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    viewer
}

#[test]
fn structure_actualtext_replaces_a_ligature_in_ordinary_selection() {
    let viewer = checked_structure_actualtext_viewer();
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("selected text");
    };
    assert_eq!(actualtext_words(&selected.text), ["fi", "9", "plain", "x2"]);
}

#[test]
fn structure_actualtext_replaces_a_ligature_in_logical_selection() {
    let viewer = checked_structure_actualtext_viewer();
    let Answer::LogicalSelection(text) = viewer.query(Query::LogicalSelection) else {
        panic!("logical selection");
    };
    assert_eq!(actualtext_words(&text), ["fi", "9", "plain", "x2"]);
}

#[test]
fn structure_actualtext_replaces_a_ligature_in_accessibility() {
    let viewer = checked_structure_actualtext_viewer();
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("accessibility query");
    };
    let nodes = on_one_page(pages);
    assert!(
        nodes
            .iter()
            .any(|node| node.role == "Formula" && node.name == "fi"),
        "{nodes:?}"
    );
}

/// One Span owns two adjacent content items, and its replacement covers their combined text.
fn with_actualtext_over_two_items(replace: bool, nested: bool) -> Vec<u8> {
    let content = "BT /F1 24 Tf 10 40 Td /Span <</MCID 0>> BDC (A) Tj EMC /Span <</MCID 1>> BDC (9) Tj EMC ET\n";
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Audit def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <41> <FB01> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end";
    let replacement = if replace { "/ActualText (fi9)" } else { "" };
    let kids = if nested { "[13 0 R 14 0 R]" } else { "[0 1]" };
    let owners = if nested {
        "[13 0 R 14 0 R]"
    } else {
        "[10 0 R 10 0 R]"
    };
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R /MarkInfo << /Marked true >> >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 160 80] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /fi] >> /ToUnicode 6 0 R >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()),
        "<< /Type /StructTreeRoot /K 8 0 R /ParentTree 11 0 R /ParentTreeNextKey 1 /Namespaces [12 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /Document /NS 12 0 R /P 7 0 R /K 9 0 R >>".to_owned(),
        "<< /Type /StructElem /S /P /NS 12 0 R /P 8 0 R /K 10 0 R >>".to_owned(),
        format!("<< /Type /StructElem /S /Span /NS 12 0 R /P 9 0 R /Pg 3 0 R /K {kids} {replacement} >>"),
        format!("<< /Nums [0 {owners}] >>"),
        "<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>".to_owned(),
    ];
    if nested {
        objects.push(
            "<< /Type /StructElem /S /Span /NS 12 0 R /P 10 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        );
        objects.push(
            "<< /Type /StructElem /S /Span /NS 12 0 R /P 10 0 R /Pg 3 0 R /K 1 >>".to_owned(),
        );
    }
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{body}\nendobj", index.saturating_add(1));
    }
    let xref = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Same pixels and visible text-equivalent replacement, with an independent no-replacement control.
fn actualtext_over_two_items_selection(nested: bool) -> String {
    let (mut raw, raw_raster) =
        open_for_actualtext_test(with_actualtext_over_two_items(false, nested));
    raw.handle(Command::Select(Selection::All)).for_each(drop);
    let Answer::Selected(raw_text) = raw.query(Query::Selection) else {
        panic!("raw ligature text");
    };
    assert_eq!(raw_text.text.trim(), "ﬁ9");
    let (mut replaced, raster) =
        open_for_actualtext_test(with_actualtext_over_two_items(true, nested));
    assert_eq!(
        raster.data, raw_raster.data,
        "replacement does not change the drawing"
    );
    replaced
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    let Answer::Selected(text) = replaced.query(Query::Selection) else {
        panic!("replaced text");
    };
    text.text.trim().to_owned()
}

/// §14.9.4 substitutes for the entire element, once, even when it owns two content items.
#[test]
fn structure_actualtext_replaces_two_owned_content_items_once() {
    assert_eq!(actualtext_over_two_items_selection(false), "fi9");
}

/// The element encloses descendant content too. This is replacement of the whole subtree,
/// not inheritance of the `ActualText` property onto each descendant element.
#[test]
fn structure_actualtext_replaces_content_enclosed_in_descendant_elements() {
    assert_eq!(actualtext_over_two_items_selection(true), "fi9");
}

/// Table 149 centers the fitted content box, not its containing page, in the unused dimension.
#[test]
fn fit_b_centers_its_content_box_in_the_unused_vertical_dimension() {
    let bytes = with_open_action("[3 0 R /FitB]");
    assert!(
        !pdf_syntax::Document::open(bytes)
            .expect("valid fixture")
            .was_recovered()
    );
    let control = geometry_in("[3 0 R /FitB]", 300, 150);
    assert!((control.scale - 1.5).abs() < 1e-3);
    assert!((control.origin.0 + 150.0).abs() < 1.0);
    assert!((control.origin.1 + 150.0).abs() < 1.0);
    let fitted = geometry_in("[3 0 R /FitB]", 300, 400);
    // Content bounds [100,600,300,700] -> 300x150 pixels. 250 spare vertical
    // pixels require 125 on each side, placing page origin at (-150,-25).
    assert!((fitted.scale - 1.5).abs() < 1e-3);
    assert!((fitted.origin.0 + 150.0).abs() < 1.0);
    assert!((fitted.origin.1 + 25.0).abs() < 1.0, "{fitted:?}");
}

#[test]
fn fit_b_centers_its_content_box_in_the_unused_horizontal_dimension() {
    let fitted = geometry_in("[3 0 R /FitB]", 600, 150);
    // The same 300x150-pixel content box leaves 300 spare horizontal pixels.
    // 150 pixels on each side cancel its 150-pixel left inset into the page.
    assert!((fitted.scale - 1.5).abs() < 1e-3);
    assert!((fitted.origin.1 + 150.0).abs() < 1.0);
    assert!(fitted.origin.0.abs() < 1.0, "{fitted:?}");
}

#[test]
fn fit_centers_the_page_in_the_unused_vertical_dimension() {
    let control = geometry_in("[3 0 R /Fit]", 300, 400);
    assert!((control.scale - 0.5).abs() < 1e-3);
    assert!(control.origin.0.abs() < 1.0 && control.origin.1.abs() < 1.0);
    let fitted = geometry_in("[3 0 R /Fit]", 300, 600);
    // The full page is 300x400 pixels; the 600-pixel-tall viewport leaves 100 per side.
    assert!((fitted.scale - 0.5).abs() < 1e-3);
    assert!(fitted.origin.0.abs() < 1.0);
    assert!((fitted.origin.1 - 100.0).abs() < 1.0, "{fitted:?}");
}

/// A tagged page whose `Link` element marks two lines of text, `First` and `Second`, and names
/// one link annotation whose §12.5.6.5 `/QuadPoints` are one quadrilateral round each line.
fn a_link_across_two_lines() -> Vec<u8> {
    let content = "/Link <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (First) Tj ET \
                   BT /F1 24 Tf 20 100 Td (Second) Tj ET EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R \
         /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> /Annots [8 0 R] /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [7 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Link /P 6 0 R /Pg 3 0 R \
         /K [0 << /Type /OBJR /Obj 8 0 R >>] >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Link /Rect [20 90 200 180] /Border [0 0 0] \
         /QuadPoints [20 145 120 145 120 175 20 175 20 95 140 95 140 125 20 125] \
         /StructParent 1 /P 3 0 R /Dest [3 0 R /Fit] >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// A tagged `Link` near the foot of a 600 by 600 first page, whose destination is the second page.
fn a_link_at_the_foot_of_a_tall_page() -> Vec<u8> {
    let content = "/Link <</MCID 0>> BDC BT /F1 24 Tf 20 30 Td (Onward) Tj ET EMC";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R \
         /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> /Annots [8 0 R] /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K [7 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Link /P 6 0 R /Pg 3 0 R \
         /K [0 << /Type /OBJR /Obj 8 0 R >>] >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Link /Rect [20 20 200 60] /Border [0 0 0] \
         /StructParent 1 /P 3 0 R /Dest [9 0 R /Fit] >>\nendobj\n\
         9 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] >>\nendobj\n",
        content.len()
    );
    assemble(&body)
}

/// An assistive technology's click on a `Link` whose annotation is below the viewport is carried
/// out: the bridge's point lies outside the viewport, and the viewer maps it through the page it
/// belongs to rather than refusing it, so §12.5.1's activation follows (ADR 8720).
#[test]
fn an_assistive_technologys_click_below_the_viewport_follows_the_link() {
    let mut viewer = open_600_by_200(a_link_at_the_foot_of_a_tall_page());
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(1.0),
            at: None,
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("a tagged page answers with its structure");
    };
    let nodes = on_one_page(pages);
    let link = nodes
        .iter()
        .find(|node| node.annotation.is_some())
        .expect("the Link element names its annotation");
    let place = link.annotation_place.expect("the annotation is placed");
    let at = (
        f32::midpoint(place[0], place[2]),
        f32::midpoint(place[1], place[3]),
    );
    assert!(
        at.1 > 200.0,
        "the click's point is below the viewport: {at:?}"
    );
    viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<_> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Released,
        })
        .collect();
    let changed = events.iter().find_map(|event| match event {
        Event::PageChanged { index, .. } => Some(*index),
        _ => None,
    });
    assert_eq!(changed, Some(1), "{events:?}");
}

/// An assistive technology's click on a `Link` element aims at the annotation it names, narrowed
/// to its first quadrilateral, rather than at the element's place (ADR 8567).
///
/// §12.5.1 makes a click the annotation's, and §12.5.6.5's `/QuadPoints` "specify the coordinates
/// of n quadrilaterals in default user space that comprise the region in which the link should be
/// activated". The element's place is the union of its two lines, whose middle lies between them
/// and inside neither quadrilateral; the first quadrilateral, `[20 145 120 175]`, is `[20 25 120
/// 55]` in the pixels of a 600 by 200 viewport showing the 600 by 200 page at scale 1.
#[test]
fn a_links_click_place_is_its_first_quadrilateral_not_the_elements_place() {
    let viewer = open_600_by_200(a_link_across_two_lines());
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("a tagged page answers with its structure");
    };
    let nodes = on_one_page(pages);
    let places = viewer_core::places(&nodes);
    let (index, link) = nodes
        .iter()
        .enumerate()
        .find(|(_, node)| node.annotation.is_some())
        .expect("the Link element names its annotation");
    let at = link.annotation_place.expect("the annotation is placed");
    for (got, want) in at.iter().zip([20.0, 25.0, 120.0, 55.0]) {
        assert!((got - want).abs() < 0.01, "{at:?}");
    }
    let place = places
        .get(index)
        .copied()
        .flatten()
        .expect("the element is placed by its marks");
    let middle = f32::midpoint(place[1], place[3]);
    assert!(
        !(25.0..=55.0).contains(&middle) && !(75.0..=105.0).contains(&middle),
        "the element's middle, {middle}, is between the lines: that is why it is not the target"
    );
}

/// An `Annot` element whose annotation displays text is named by that annotation's `/Contents`.
///
/// ISO 32000-2 §14.9.3: "For annotation types that normally display text, the Contents entry of
/// the annotation dictionary shall be used as the source for an alternate description." A `Text`
/// annotation contributes no text of its own to the page, so without the entry the element has
/// nothing to be named by; the `Square` beside it states no `/Contents` and stays unnamed.
#[test]
fn an_annotation_element_is_named_by_the_annotation_s_contents() {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R \
         /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Annots [7 0 R 8 0 R] \
         /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R 6 0 R] >>\nendobj\n\
         5 0 obj\n<< /Type /StructElem /S /Annot /P 4 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 7 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /StructElem /S /Annot /P 4 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 8 0 R >> >>\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Text /Rect [20 20 40 40] /Contents (Check the totals) \
         /StructParent 1 /P 3 0 R >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Square /Rect [100 20 140 60] /StructParent 2 \
         /P 3 0 R >>\nendobj\n";
    let viewer = open_600_by_200(assemble(body));
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("the query always answers");
    };
    let names: Vec<String> = pages
        .iter()
        .flat_map(|page| page.nodes.iter())
        .map(|node| node.name.trim().to_owned())
        .collect();
    assert_eq!(names, ["Check the totals", ""], "{names:?}");
}
