//! A page turn's key returns with the page's read out on a thread of its own, the window goes on
//! answering, and a second turn waits for the first's read (ADR 2344).
//!
//! The read is held out by the test, at `Window::holding`, for as long as the test needs it out:
//! a page of one fill can be read before the second key comes, so the read is held rather than
//! raced (ADR 2437).

use super::Window;
use std::collections::VecDeque;
use std::fmt::Write as _;
use viewer_core::{Answer, Command, PageTarget, Query};
use viewer_host::native_window::NativeWindow as _;

#[path = "../../../../tools/conformance/test-support/levelled_pictures.rs"]
mod levelled_pictures;

/// Three pages, each a filled square.
fn document(path: &std::path::Path) {
    let stream = "0 0 20 20 re f";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
    ];
    for _ in 0..3 {
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> /Contents 6 0 R >>"
                .to_owned(),
        );
    }
    objects.push(format!(
        "<< /Length {} >>\nstream\n{stream}\nendstream",
        stream.len()
    ));
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("six fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// Ticks the window until nothing beside it is running, as a caller's loop does.
fn rest(window: &mut Window) {
    for _ in 0..10_000 {
        if window.interval().is_none() {
            return;
        }
        window.tick();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the window never came to rest");
}

/// The pages the viewer holds a frame of.
fn framed(window: &Window) -> Vec<usize> {
    match window.state.viewer.query(Query::Frame) {
        Answer::Frame(frames) => frames.iter().map(|frame| frame.page).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_turn_returns_with_its_read_out_and_a_second_turn_waits_for_it() {
    let path = std::env::temp_dir().join(format!("quorra-turn-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    rest(&mut window);
    assert_eq!(framed(&window), [0], "page one is on the screen");

    window.holding = true;
    window.dispatch(Command::GoTo(PageTarget::Next));
    assert!(
        window.state.turning.is_some(),
        "the key's handler returned with page two's read out"
    );
    assert!(
        framed(&window).is_empty(),
        "and with no frame of page two yet: the window shows what it retains"
    );
    assert!(window.interval().is_some(), "the window looks for the read");

    window.dispatch(Command::GoTo(PageTarget::Next));
    assert_eq!(
        window.state.behind_the_turn.len(),
        1,
        "a second turn waits for the first's read"
    );

    window.holding = false;
    rest(&mut window);
    assert!(window.state.turning.is_none() && window.state.behind_the_turn.is_empty());
    assert_eq!(
        framed(&window),
        [2],
        "both turns were taken, in order, and page three's frame landed"
    );
    std::fs::remove_file(&path).ok();
}

/// The caller's idle notice reads the next page on a thread of its own, the tick takes it in, and
/// the turn onto it then hands no read out — the page is the one read ahead (ADR 4243). Before the
/// idle notice the same turn hands its read out, which is the control.
#[test]
fn an_idle_window_reads_the_next_page_ahead_and_the_turn_finds_it() {
    let path = std::env::temp_dir().join(format!("quorra-ahead-{}.pdf", std::process::id()));
    document(&path);
    let mut cold = Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    cold.resize(400, 400, 1.0).expect("resize");
    rest(&mut cold);
    cold.holding = true;
    cold.dispatch(Command::GoTo(PageTarget::Next));
    assert!(
        cold.state.turning.is_some(),
        "a turn with nothing read ahead reads its page off the window's thread"
    );
    cold.holding = false;
    rest(&mut cold);

    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    rest(&mut window);
    window.idle();
    assert!(
        window.state.reading_ahead.is_some(),
        "the idle window reads page two on a thread of its own"
    );
    assert!(window.interval().is_some(), "and looks for the read's end");
    rest(&mut window);
    assert!(
        window.state.reading_ahead.is_none(),
        "the tick took the read in"
    );
    window.dispatch(Command::GoTo(PageTarget::Next));
    assert!(
        window.state.turning.is_none(),
        "the turn onto the page read ahead read it again"
    );
    rest(&mut window);
    assert_eq!(framed(&window), [1], "page two's frame landed");
    std::fs::remove_file(&path).ok();
}

/// While a column is scrolled the window reads the page the scroll moves toward without its caller's
/// loop being idle, so the ticks that uncover a page find it read (`doc/questions/A2806`, ADR 10246).
/// Each tick comes once the read before it has ended, which is a scroll slower than a page is read.
#[test]
fn a_scroll_reads_the_page_it_moves_toward_without_an_idle_loop() {
    let path = std::env::temp_dir().join(format!("quorra-scrolled-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(40, 40, 1.0).expect("resize");
    window.dispatch(Command::Layout(
        pdf_model::viewer_preferences::PageLayout::OneColumn,
    ));
    rest(&mut window);
    window.idle();
    rest(&mut window);
    let mut shown = Vec::new();
    for tick in 0..12 {
        window.scroll(0.0, 10.0);
        assert!(
            window.state.turning.is_none(),
            "tick {tick} uncovered a page nobody had read"
        );
        rest(&mut window);
        shown.extend(framed(&window));
    }
    shown.sort_unstable();
    shown.dedup();
    assert_eq!(shown, [0, 1, 2], "the scroll came to every page");
    std::fs::remove_file(&path).ok();
}

/// Asks `there` of the window every millisecond until it answers yes.
fn until(window: &mut Window, what: &str, there: impl Fn(&mut Window) -> bool) {
    for _ in 0..10_000 {
        if there(window) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("{what}: it never came");
}

/// Lets in the read a turn handed out, a first look, and holds what is read after it.
fn take_the_look(window: &mut Window) {
    until(window, "the look was read", |window| {
        window
            .state
            .turning
            .as_ref()
            .is_some_and(viewer_host::loading::Turning::ended)
    });
    let mut queue = VecDeque::new();
    window.take_the_turn(&mut queue);
    window.drain(queue);
}

/// A page with a slow JPEG 2000 picture goes up at its first look, and a caller that only ticks the
/// window has the page itself after it, at the launch and at a turn alike
/// (`viewer_core::Viewer::takes_a_first_look`, ADR 10665).
///
/// The page's own read is held out by the test until the look has been seen. Unheld, a read that is
/// ready comes in within the same call as the look and the page goes up whole at once, which is what a
/// reader should have.
#[test]
fn a_first_look_is_followed_by_the_page_itself_and_no_word_of_the_caller() {
    use levelled_pictures::{RGB, file, image, slow, stream};
    super::worker_programs::require(&super::worker_programs::SANDBOX);
    let page = |picture: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Contents 5 0 R \
             /Resources << /XObject << /Im {picture} 0 R >> >> >>"
        )
        .into_bytes()
    };
    let picture = || image("/ColorSpace /DeviceRGB", &slow(RGB));
    let path =
        crate::scratch_dir::ScratchDir::until_the_test_ends("quorra-first-look").join("look.pdf");
    let bytes = file(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page(6),
        page(7),
        stream("", b"q 40 0 0 40 0 0 cm /Im Do Q"),
        picture(),
        picture(),
    ]);
    std::fs::write(&path, bytes).expect("fixture");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.holding = true;
    window.resize(400, 400, 1.0).expect("resize");
    until(&mut window, "the opening ended", |window| {
        window.tick();
        window.state.awaiting.is_none()
    });
    for page in 0..2 {
        if page > 0 {
            window.dispatch(Command::GoTo(PageTarget::Next));
            take_the_look(&mut window);
        }
        assert!(
            window.state.viewer.shows_a_first_look(),
            "page {page} was first shown coarse"
        );
        assert!(
            window.state.turning.is_some(),
            "and page {page}'s own read is out"
        );
        window.holding = false;
        rest(&mut window);
        assert!(
            !window.state.viewer.awaits_a_read() && !window.state.viewer.shows_a_first_look(),
            "page {page} stands as it is"
        );
        assert_eq!(framed(&window), [page]);
        window.holding = true;
    }
    std::fs::remove_file(&path).ok();
}
