//! The confined window, through GTK under `Xvfb`: pages from the worker on both payload arms, a
//! turn, the reader's abort of the worker and of the drawing thread, and a worker killed mid-page
//! answered by another at the reader's view (ADR 5005); and page one's marks drawn on the graphics
//! device (ADR 5023).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use viewer_host::trace::Trace;

use super::{ConfinedDevice, ConfinedWindow, Confining, Content};

/// A sentence with the worker's words in it as this window shows it: escaped, and in plain words.
fn shown_of_the_worker(said: String) -> String {
    viewer_host::plain::plain(&super::of_the_worker(said)).into_owned()
}

/// The hostile fan-out `viewer-confined`'s own cancel test draws (ADR 0241), one file for both.
#[path = "../../../viewer-confined/tests/support/amplification.rs"]
mod amplification;
#[path = "../../../viewer-confined/tests/support/three_pages.rs"]
mod three_pages;

/// The shared adapter's lock, held by the device test's device for its life (ADR 2675).
#[path = "../../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

/// The pointer, against the in-process viewer (ADR 5101).
mod pointer;

/// The password and the fragment the window opens with (ADR 5103).
mod opening;

/// Which file a tab says it has open, after a link offered it another (ADR 9567).
mod identity;

/// The opening scripts and the report a first frame asks for (ADRs 9939, 9942).
mod opening_scripts;

/// What a tab says and ends as its work or its worker goes (ADR 9568).
mod losing;

/// `e`'s mode through the worker: an annotation held, moved, resized and deleted, beside the
/// in-process viewer (ADR 8397).
mod arranging;

/// `t`'s free text drawn and typed into, and a file carried to a page, through the worker, beside
/// the in-process viewer (ADR 8429).
mod annotating;

/// Fields filled and popups opened, against the in-process viewer (ADRs 5141, 5142).
mod filling;

/// A press on a control and a note's text typed, against the in-process viewer (ADR 5165).
mod pressing;

/// A second document in a worker and a tab of its own (ADR 5166).
mod tabs;

/// A save written by this side from the worker's bytes, with the language question (ADR 5167).
mod saving;

/// ISO 19005's conversion and the copy encrypted afresh, from the worker's grant and bytes (ADRs
/// 5413, 5414).
mod archiving;

/// A restriction's *ask* and a script's beep and console, as the in-process window's (ADRs 5445,
/// 5446).
mod asking;

/// An XFA form's scripts, run by this side's runner against the worker's form (ADR 5501).
mod form_scripts;

/// The panels of one answer each, beside the in-process viewer's (ADR 5189).
mod panels;

/// A file the document names, opened by this side and supplied to the worker (ADR 5190).
mod files;

/// Printing through the worker, driven at the job's signals (ADR 5261).
mod printing;

/// Clause 13's sound through the worker, played by this side's player (ADR 5334).
mod media;
/// A clip's pictures and §13.4's poster through the worker (ADR 5357).
mod pictures;

/// §14.7's reading through the worker, and a client's click, beside the in-process viewer (ADR
/// 5214).
mod speaking;

/// The last picture kept while a page is drawn again, and a still page that does not cross again
/// (ADRs 10210, 10211).
mod standing;

/// The window's loop, turned until `done` holds or two minutes pass.
fn turn_until(
    window: &Rc<RefCell<ConfinedWindow>>,
    what: &str,
    done: impl Fn(&ConfinedWindow) -> bool,
) {
    let began = Instant::now();
    let context = glib::MainContext::default();
    while !done(&window.borrow()) {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the confined window never {what}"
        );
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// `bytes` written to a file of this test's own — the tests of a module run as threads of one
/// process, so a shared name would be two tests' document.
fn written(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "viewer-gtk-confined-{}-{name}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("the temporary directory takes a test's document");
    path
}

/// A confined window on `path`, with nothing restricted, drawing marks on the processor.
fn a_window(path: &std::path::Path) -> Rc<RefCell<ConfinedWindow>> {
    a_window_on(path, None)
}

/// A confined window on `path`, with nothing restricted, offering marks to `device` first.
fn a_window_on(
    path: &std::path::Path,
    device: Option<ConfinedDevice>,
) -> Rc<RefCell<ConfinedWindow>> {
    a_window_confined(path, device, nothing_restricted())
}

/// A confined window on `path` under `confining`, offering marks to `device` first.
fn a_window_confined(
    path: &std::path::Path,
    device: Option<ConfinedDevice>,
    confining: Confining,
) -> Rc<RefCell<ConfinedWindow>> {
    crate::host::require_the_view_worker();
    let app = crate::host::test_application_registered();
    let window = ConfinedWindow::open(&app, path, confining, device, Trace::off(Instant::now()));
    // Somebody who has said where saves go: the question is the tests' that are about it.
    let beside = viewer_host::saving::SaveTo::Beside;
    window.borrow().strip.save.set(beside);
    window
}

/// The levels the tests open a window at: nothing a document restricts, and nothing it names
/// handed over or opened.
fn nothing_restricted() -> Confining {
    Confining {
        reader: viewer_host::ReaderWords::default(),
        restrictions: viewer_core::RestrictionPolicy::uniform(viewer_core::RestrictionLevel::Off),
        links: viewer_host::Links::Refuse,
        remote_documents: viewer_host::RemoteDocuments::Refuse,
        import_data: viewer_host::ImportedData::Refuse,
        launched_documents: viewer_host::LaunchedDocuments::Refuse,
        embedded_documents: viewer_host::EmbeddedDocuments::Refuse,
        submissions: viewer_host::Submissions::Refuse,
        print_losses: viewer_host::printing::PrintLosses::Print,
        media_files: viewer_host::MediaFiles::Refuse,
        fragment: None,
    }
}

/// A two-page document: page one empty, which crosses as its marks, and page two ninety thousand
/// small fills, whose marks outweigh the window's pixels, so it crosses as the raster the worker
/// drew — ADR 0607's two arms, one per page.
fn a_page_of_each_arm() -> Vec<u8> {
    use std::fmt::Write as _;

    let mut marks = String::new();
    for y in 0..300_u32 {
        for x in 0..300_u32 {
            // Writing to a `String` cannot fail.
            let _ = writeln!(
                marks,
                "{} {} 0.4 0.4 re f",
                x.saturating_mul(2) / 3,
                y.saturating_mul(2) / 3
            );
        }
    }
    let page_two = format!("<< /Length {} >>\nstream\n{marks}endstream", marks.len());
    let objects: [&[u8]; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R >>",
        page_two.as_bytes(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// Whether `page` is on the screen as pixels.
fn shown(window: &ConfinedWindow, page: usize) -> bool {
    window
        .slots
        .iter()
        .any(|slot| slot.page == page && matches!(slot.content, Content::Pixels(..)))
        && window
            .pictures
            .iter()
            .any(gtk4::prelude::WidgetExt::is_visible)
}

/// The process id of the worker the window holds now.
fn the_workers_process(window: &ConfinedWindow) -> Option<u32> {
    window
        .worker
        .as_ref()
        .and_then(|worker| worker.canceller.process_id())
}

/// Whether the process `pid` has ended and been reaped.
fn gone(pid: u32) -> bool {
    !std::path::Path::new(&format!("/proc/{pid}")).exists()
}

/// **Page one and page two come out of the worker, one on each payload arm**, and a key turns
/// from one to the other: page one's marks drawn by this side, page two's pixels as the worker
/// drew them (ADR 0607).
#[gtk4::test]
fn both_payload_arms_reach_the_screen_and_a_key_turns_the_page() {
    let path = written("arms", &a_page_of_each_arm());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    let crossed = window.borrow().crossed;
    assert!(
        crossed[0] == 0 && crossed[1] > 0,
        "page one crosses as its marks: {crossed:?}"
    );
    assert!(window.borrow().stopped.is_none());
    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Page_Down, gtk4::gdk::ModifierType::empty());
    turn_until(&window, "turned to page two", |window| {
        shown(window, 1) && window.at.as_ref().is_some_and(|at| at.0 == 1)
    });
    let crossed = window.borrow().crossed;
    assert!(
        crossed[0] > 0,
        "page two crosses as the worker's pixels: {crossed:?}"
    );
    assert_eq!(window.borrow().workers, 1);
    let _ = std::fs::remove_file(&path);
}

/// **A page that is still being read holds nothing up** (ADR 10620): the turn onto it is answered at once,
/// the page before leaves the screen because what stands over it is the new one's, the title says the
/// wait as it says any long one, and a second turn leaves for page three without waiting for a page two
/// that never ends. The same worker answers all of it.
#[gtk4::test]
fn a_page_still_being_read_is_left_by_the_next_key() {
    let path = written("unread", &three_pages::three_pages(true));
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    let next = || {
        window
            .borrow_mut()
            .pressed(gtk4::gdk::Key::Page_Down, gtk4::gdk::ModifierType::empty());
    };
    next();
    turn_until(&window, "answered the turn beside page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| !worker.busy && worker.reading_since.is_some())
    });
    assert!(
        !window.borrow().slots.iter().any(|slot| slot.page == 0),
        "page one stands under page two's title"
    );
    until_the_wait_is_said(&window);
    next();
    turn_until(&window, "showed page three", |window| shown(window, 2));
    assert_eq!(window.borrow().workers, 1);
    turn_until(&window, "waits for nothing", |window| {
        window.waiting() == viewer_host::Waiting::Nothing
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
    });
    let _ = std::fs::remove_file(&path);
}

/// **The wait is counted from when the page was asked for, not from the first of several** (review
/// 3453's C06): the second turn's page takes as long as the first's, and Escape is not the abort at once.
#[gtk4::test]
fn a_second_page_still_being_read_is_waited_for_from_its_own_turn() {
    use three_pages::{Takes, pages_taking};

    let path = written(
        "unread-twice",
        &pages_taking(Takes::ForEver, Takes::ForEver),
    );
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    let since = |window: &ConfinedWindow| {
        window
            .worker
            .as_ref()
            .and_then(|worker| worker.reading_since)
    };
    let mut before = None;
    for page in [1, 2] {
        window
            .borrow_mut()
            .pressed(gtk4::gdk::Key::Page_Down, gtk4::gdk::ModifierType::empty());
        turn_until(&window, "answered the turn", |window| {
            window.at.as_ref().is_some_and(|at| at.0 == page) && since(window).is_some()
        });
        let now = since(&window.borrow());
        assert_ne!(now, before, "page {page} is waited for from its own turn");
        before = now;
        if page == 1 {
            until_the_wait_is_said(&window);
        }
    }
    let _ = std::fs::remove_file(&path);
}

/// The loop turned until the title says that the wait is long, which is what makes Escape end it
/// (ADR 9747).
fn until_the_wait_is_said(window: &Rc<RefCell<ConfinedWindow>>) {
    turn_until(window, "said that the wait is long", |window| {
        window.waiting() == viewer_host::Waiting::Warned
    });
}

/// **Escape ends a worker busy drawing a page that will not finish, without waiting for it**: the
/// key returns at once, the window takes no more commands and says why, and the worker is killed
/// and reaped behind it (ADRs 0241, 0729). The page is the fan-out that never finishes, so no
/// size GTK gives has it refused at once and the worker idle before the key (ADR 5981).
#[gtk4::test]
fn escape_ends_a_busy_worker_without_blocking() {
    let path = written("busy", &amplification::document_with_leaf(40, 2, "f"));
    let window = a_window(&path);
    turn_until(&window, "sent the page to a worker", |window| {
        window.viewport.is_some()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_some())
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.canceller.process_id().is_some())
    });
    let pid = the_workers_process(&window.borrow()).expect("the worker is running");
    until_the_wait_is_said(&window);
    let pressed = Instant::now();
    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty());
    let took = pressed.elapsed();
    // Time is the claim here (ADR 5070): the key returns without waiting for a worker that would
    // not finish for minutes, which is a latency the reader feels.
    assert!(
        took < Duration::from_millis(250),
        "the abort waited {took:?} for a worker it was ending"
    );
    assert!(window.borrow().stopped.is_some());
    assert!(window.borrow().worker.is_none());
    turn_until(&window, "let the killed worker be reaped", |_| gone(pid));
    assert_eq!(
        window.borrow().workers,
        1,
        "a worker the reader ended is not restarted"
    );
    let _ = std::fs::remove_file(&path);
}

/// **Escape takes the drawing thread back from a page whose marks crossed and will not finish
/// drawing here**: the draw this side does for the marks arm is the host's, outside the
/// confinement, and the interrupt is what reaches it (ADR 0650).
#[gtk4::test]
fn escape_takes_the_drawing_thread_back() {
    let path = written(
        "drawing",
        &amplification::document(
            amplification::LEVELS.saturating_sub(1),
            amplification::BRANCH,
        ),
    );
    let window = a_window(&path);
    turn_until(&window, "began drawing the page's marks", |window| {
        window.drawing.inside().is_some()
    });
    until_the_wait_is_said(&window);
    let pressed = Instant::now();
    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty());
    // Time is the claim of this one, as in the test above (ADR 5070).
    assert!(pressed.elapsed() < Duration::from_millis(250));
    turn_until(&window, "took the drawing thread back", |window| {
        window.drawing.inside().is_none()
    });
    // The claim is the draw's verdict, not its time: it came back by its interrupt, which a draw
    // left to finish never does — so a loaded machine that slows the hand-back cannot fail it, and
    // `turn_until`'s two minutes are the hang guard (ADR 5070).
    assert_eq!(
        window.borrow().interrupted,
        1,
        "the draw came back by its interrupt rather than with a picture"
    );
    assert!(window.borrow().stopped.is_some());
    let _ = std::fs::remove_file(&path);
}

/// **A worker killed mid-page is a breach of one page, not the end of the reading** (ADR 0734):
/// the worker is killed with `SIGKILL` while it is drawing the hostile fan-out at the size GTK
/// gave the page area, and the window starts another worker, opens the file again at the reader's
/// view and asks for the page there, without a word from the reader. The reader's Escape then
/// ends the second worker, which is not restarted.
///
/// **The worker killed is the one reading GTK's size, and no other size is asked for first**
/// (ADR 5213). The window opens before GTK has sized it, so the opening answers at once and GTK's
/// size is the next exchange. A second size asked for here is held behind that whole page, so
/// waiting for it made the page's length the test's, which is a wall clock on a claim that is a
/// count of workers and a page.
///
/// **The page never finishes, rather than taking long** (ADR 5981): the fan-out whose leaf is `f`
/// with no path is 2^40 readings that keep nothing and composite nothing, so neither a memory
/// bound nor the backend's composited-pixel bound answers it early at any size GTK gives. A page
/// of page-covering fills is refused before it draws wherever that size makes it composite past
/// the bound, and the worker killed is then an idle one, which nothing notices until the next
/// batch.
#[gtk4::test]
fn a_worker_killed_mid_page_is_replaced_at_the_readers_view() {
    let path = written("breach", &amplification::document_with_leaf(40, 2, "f"));
    let window = a_window(&path);
    turn_until(
        &window,
        "opened the document and sent the page at GTK's size",
        |window| {
            window.viewport.is_some()
                && window.at.is_some()
                && window.held.is_empty()
                && window
                    .worker
                    .as_ref()
                    .is_some_and(|worker| worker.waits_since().is_some())
        },
    );
    assert!(
        window
            .borrow()
            .worker
            .as_ref()
            .is_some_and(|worker| worker.waits_since().is_some()),
        "the premise: the worker is still reading the page"
    );
    let pid = the_workers_process(&window.borrow()).expect("the worker is running");
    let killed = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
    turn_until(&window, "started a second worker on the page", |window| {
        window.workers == 2 && the_workers_process(window).is_some_and(|second| second != pid)
    });
    assert!(
        window.borrow().stopped.is_none(),
        "{:?}",
        window.borrow().stopped
    );
    assert_eq!(
        window.borrow().at.as_ref().map(|at| at.0),
        Some(0),
        "the restart goes back to the reader's page"
    );
    turn_until(&window, "let the killed worker be reaped", |_| gone(pid));
    let second = the_workers_process(&window.borrow()).expect("the second worker is running");
    until_the_wait_is_said(&window);
    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty());
    assert!(window.borrow().stopped.is_some());
    turn_until(&window, "let the second worker be reaped", |_| gone(second));
    assert_eq!(
        window.borrow().workers,
        2,
        "a worker the reader ended is not restarted"
    );
    let _ = std::fs::remove_file(&path);
}

/// **Page one's marks are drawn on the graphics device** (`CLAUDE.md` principle 2, ADR 5023): the
/// confined window offers the marks that crossed to the device's read-back lane before its drawing
/// thread, as the in-process window offers the viewer's requests, and the page is put up from what
/// the device read back. Page one is empty, so nothing the device was priced at sends it to the
/// processor; where no device comes up the lane hands every page back, and the page is still shown.
///
/// Run on the adapter the environment selects — the software one with `WGPU_BACKEND=vulkan` and
/// `lvp_icd.json`, the hardware one otherwise — and printed, because the adapter is the record of
/// which device it drew on (ADR 2663). A hardware device holds the shared lock for its life.
#[gtk4::test]
fn page_one_s_marks_are_drawn_on_the_graphics_device() {
    gpu_lock_hook::install();
    let path = written("device", &a_page_of_each_arm());
    let window = a_window_on(&path, Some(ConfinedDevice::bring_up()));
    turn_until(&window, "showed page one", |window| shown(window, 0));
    let crossed = window.borrow().crossed;
    assert!(
        crossed[0] == 0 && crossed[1] > 0,
        "page one crosses as its marks: {crossed:?}"
    );
    let adapter = window
        .borrow()
        .lane
        .as_ref()
        .and_then(|lane| lane.adapter().map(str::to_owned));
    println!("the confined window's device: {adapter:?}");
    if adapter.is_some() {
        assert!(
            window.borrow().on_the_device > 0,
            "page one's marks were drawn on the device that came up"
        );
    }
    assert!(window.borrow().stopped.is_none());
    // Closed as the reader closes it, which lets the device go before this process leaves `main`:
    // a device still compiling its compute lane at exit died of `SIGSEGV` in Mesa's exit handlers
    // in 21 of 300 runs (ADR 5245).
    // Not borrowed across the close, whose handler takes the lane from the document.
    let toplevel = window.borrow().window.clone();
    gtk4::prelude::GtkWindowExt::close(&toplevel);
    assert!(
        window.borrow().lane.is_none(),
        "the closed window let its device go"
    );
    let _ = std::fs::remove_file(&path);
}

/// A document of one page per entry of `lines`, each showing its line in Helvetica — §9.6.2.2's
/// standard fonts, so nothing is embedded and the text reads back as it was written.
fn a_text_document(lines: &[&str]) -> Vec<u8> {
    let count = lines.len();
    let kids: Vec<String> = (0..count)
        .map(|page| format!("{} 0 R", page.saturating_add(4)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {count} /Kids [{}] >>",
            kids.join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for page in 0..count {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            page.saturating_add(count).saturating_add(4)
        ));
    }
    for line in lines {
        let stream = format!("BT /F1 24 Tf 20 100 Td ({line}) Tj ET");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len().saturating_add(1)
        ));
    }
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// Ctrl and `key`, as the reader presses it.
fn with_control(window: &Rc<RefCell<ConfinedWindow>>, key: gtk4::gdk::Key) {
    window
        .borrow_mut()
        .pressed(key, gtk4::gdk::ModifierType::CONTROL_MASK);
}

/// Whether the last thing the window said is `said`.
fn said(window: &ConfinedWindow, said: &str) -> bool {
    window.said.as_deref() == Some(said)
}

/// **A selection is made, drawn and copied through the confined worker** (ADR 5069): Ctrl+A
/// selects the page in the worker's viewer, the selection's shapes cross with the next exchange
/// and are drawn as chrome, and Ctrl+C asks the held answer whether anything is selected — the
/// same guard as the in-process window's — before the worker hands the text back on
/// `Event::Copied` and it lands on the clipboard. Before anything is selected, the copy says so
/// and sends nothing.
#[gtk4::test]
fn a_selection_is_drawn_and_copied_from_the_worker_s_answers() {
    let path = written("copy", &a_text_document(&["Hello confined"]));
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    with_control(&window, gtk4::gdk::Key::c);
    assert!(
        said(&window.borrow(), "nothing on the page is selected to copy"),
        "{:?}",
        window.borrow().said
    );
    with_control(&window, gtk4::gdk::Key::a);
    turn_until(&window, "heard the selection", |window| {
        window.heard.selected_text() == Some("Hello confined")
    });
    assert!(
        !window.borrow().chrome.borrow().selection().is_empty(),
        "the selection's shapes are drawn"
    );
    with_control(&window, gtk4::gdk::Key::c);
    turn_until(&window, "copied the selection", |window| {
        said(window, "copied 14 characters in page content order")
    });
    let clipboard = gtk4::prelude::WidgetExt::clipboard(&window.borrow().window);
    let copied = glib::MainContext::default()
        .block_on(clipboard.read_text_future())
        .expect("the clipboard reads back")
        .map(|text| text.to_string());
    assert_eq!(copied.as_deref(), Some("Hello confined"));
    assert_eq!(window.borrow().workers, 1);
    let _ = std::fs::remove_file(&path);
}

/// **Find reads the document through the confined worker** (ADR 5069): Ctrl+F opens the bar, the
/// needle typed into it is asked about with every exchange, Enter starts `viewer-core`'s search,
/// whose steps the window asks for one after another until it is found on page two — turning the
/// worker's viewer there — and the places on the page shown cross back and are drawn. Closing the
/// bar forgets the search.
#[gtk4::test]
fn find_reads_the_document_through_the_worker() {
    use gtk4::prelude::*;

    let path = written(
        "find",
        &a_text_document(&["Hello confined", "A needle here"]),
    );
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    with_control(&window, gtk4::gdk::Key::f);
    let (bar, entry) = window.borrow().find.clone();
    assert!(bar.is_search_mode(), "Ctrl+F opens the find bar");
    entry.set_text("needle");
    turn_until(&window, "took the needle", |window| {
        window.needle == "needle"
    });
    entry.emit_activate();
    turn_until(&window, "found the needle", |window| {
        said(window, "found \"needle\" on page 2")
    });
    turn_until(
        &window,
        "turned to page two and drew the needle's place",
        |window| {
            window.at.as_ref().is_some_and(|at| at.0 == 1)
                && !window.chrome.borrow().matches().is_empty()
        },
    );
    bar.set_search_mode(false);
    assert!(window.borrow().needle.is_empty() && !window.borrow().steps.runs());
    turn_until(&window, "stopped drawing the needle's place", |window| {
        window.chrome.borrow().matches().is_empty()
    });
    let _ = std::fs::remove_file(&path);
}
