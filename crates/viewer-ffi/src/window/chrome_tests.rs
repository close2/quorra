//! Presentation follows the active document without replaying its opening commands.

use super::Window;
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};
use viewer_core::{Answer, Command, Query};
use viewer_host::PresentationPump as _;
use viewer_host::native_window::NativeWindow as _;

fn document(path: &Path) {
    document_lasting(path, "0.01");
}

/// Two pages, the first displayed for `dur` seconds in a presentation (§12.4.4.1).
fn document_lasting(path: &Path, dur: &str) {
    document_stating(path, "", dur);
}

/// The same, with `catalog` in its catalog besides.
pub(super) fn document_stating(path: &Path, catalog: &str, dur: &str) {
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>");
    let first = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> /Dur {dur} >>"
    );
    let objects = [
        catalog.as_str(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        first.as_str(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("four fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

fn no_panel_command(window: &mut Window) {
    let owed = window.take_owed();
    assert!(!(0..owed.len()).any(|index| owed.chrome_panel(index).is_ok()));
}

#[test]
fn background_open_preserves_clock_and_face_replacement_clears_old_mode() {
    let path = std::env::temp_dir().join(format!("quorra-presentation-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(80, 80, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("bounded deadline");
    while window.state.anticipated.is_some() && Instant::now() < until {
        window.tick();
    }
    await_face(&mut window, until);
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    assert!(window.state.presenting.full_screen());
    let anchor = Instant::now()
        .checked_sub(Duration::from_secs(100))
        .expect("clock anchor");
    window.state.clock = Some(viewer_host::Clock::started(anchor));
    let face = window
        .state
        .shown
        .as_ref()
        .expect("incoming face survived mode synchronization")
        .clone();
    drop(window.take_owed());
    window.owing.owe(super::owed::Owed::Chrome(Some(0)));
    window.choose_document(0).expect("same tab is a no-op");
    window
        .state
        .arrivals
        .wait(viewer_host::Named::file(path.clone()), true);
    window.open_the_next();
    window.settle();
    assert_eq!(window.document_count(), 2);
    assert!(window.state.presenting.full_screen());
    assert_eq!(
        window.state.clock.as_mut().expect("front clock").tick(
            anchor
                .checked_add(Duration::from_secs(1))
                .expect("bounded tick")
        ),
        Some(1000)
    );
    assert!(std::sync::Arc::ptr_eq(
        &face.0,
        &window.state.shown.as_ref().expect("front face").0
    ));
    let owed = window.take_owed();
    assert_eq!(
        (0..owed.len())
            .filter(|index| owed.chrome_panel(*index) == Ok(0))
            .count(),
        1
    );
    window.press(viewer_host::Key::Escape, viewer_host::Modifiers::NONE);
    drop(window.take_owed());
    window.choose_document(1).expect("background tab");
    drop(window.take_owed());
    // An undelivered command from the tab being left cannot become a command for this one.
    window.owing.owe(super::owed::Owed::Chrome(Some(1)));
    window.choose_document(0).expect("escaped original tab");
    assert!(!window.state.presenting.full_screen());
    assert!(window.state.clock.is_none());
    no_panel_command(&mut window);
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    let bytes = std::fs::read(&path).expect("replacement bytes");
    let id = window.state.documents.focused();
    window.state.arrivals.offer(
        &mut window.state.documents,
        path.clone(),
        &bytes,
        (id, viewer_core::Purpose::RemoteDocument),
    );
    window.dispatch(Command::Open {
        id,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    });
    assert!(!window.state.presenting.full_screen());
    assert!(window.state.clock.is_none());
    assert!(window.state.arming.is_none());
    // Open may finish before its worker. The unchanged test deadline bounds real completion;
    // the direct synchronization control below separately protects an already-arrived face.
    await_face(&mut window, until);
    // Direct core ticks distinguish an actual Off synchronization from merely changing chrome.
    window.dispatch(Command::Tick { millis: 1000 });
    assert!(matches!(
        window.state.viewer.query(Query::CurrentPage),
        Answer::Page { index: 0, .. }
    ));
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    window.dispatch(Command::Tick { millis: 1000 });
    assert!(matches!(
        window.state.viewer.query(Query::CurrentPage),
        Answer::Page { index: 1, .. }
    ));
    window.press(viewer_host::Key::Escape, viewer_host::Modifiers::NONE);
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

fn await_face(window: &mut Window, until: Instant) {
    let ready = |window: &Window| {
        window.state.shown.is_some()
            && matches!(window.state.viewer.query(Query::Frame), Answer::Frame(frames) if !frames.is_empty())
    };
    while !ready(window) && Instant::now() < until {
        window.tick();
    }
    assert!(
        ready(window),
        "drawing must supply an accepted frame and face before the deadline"
    );
}

#[test]
fn synchronization_preserves_an_already_arrived_face_and_action_clock() {
    let path = std::env::temp_dir().join(format!(
        "quorra-presentation-sync-{}.pdf",
        std::process::id()
    ));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    // Seed a completed incoming face independently of the worker's completion order.
    let face = std::sync::Arc::new(pdf_render::DisplayList::new(pdf_render::Size::new(
        40.0, 40.0,
    )));
    let target = pdf_render::TargetSpec::for_page(&face, 1.0, 1 << 20).expect("small face");
    window.state.shown = Some((std::sync::Arc::clone(&face), target, (0.0, 0.0)));
    // An incoming transition action may arm this after the outgoing activation state was cleared.
    window.state.clock = Some(viewer_host::Clock::for_one_transition(Instant::now()));
    let mut queue = std::collections::VecDeque::new();
    window.state.pump.owe_synchronizing();
    window.synchronize_if_owed(&mut queue);
    assert!(window.state.clock.is_some());
    assert!(std::sync::Arc::ptr_eq(
        &face,
        &window
            .state
            .shown
            .as_ref()
            .expect("synchronization must preserve the incoming face")
            .0
    ));
    assert!(matches!(
        queue.pop_front(),
        Some(Command::Present(viewer_core::PresentationMode::Off))
    ));
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// The page a window shows, zero-based.
fn page(window: &Window) -> usize {
    match window.state.viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => index,
        _ => usize::MAX,
    }
}

/// §12.4.4.1's `/Dur` advances a presenting C window through the pump its own tick turns, and the
/// time a hidden window is not shown is not time the page was displayed (ADR 2300): hidden for a
/// second, a page displayed for half of one is still the page a tenth of a second after the window
/// comes back, and advances once its half second has been displayed.
#[test]
fn the_pump_advances_a_presentation_and_parks_it_while_the_window_is_hidden() {
    let path = std::env::temp_dir().join(format!(
        "quorra-presentation-pump-{}.pdf",
        std::process::id()
    ));
    document_lasting(&path, "0.5");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(80, 80, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("bounded deadline");
    while window.state.anticipated.is_some() && Instant::now() < until {
        window.tick();
    }
    await_face(&mut window, until);
    assert_eq!(
        window.presentation_wait(Instant::now()),
        None,
        "a still window arms nothing"
    );
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    let start = Instant::now();
    let at = |millis| {
        start
            .checked_add(Duration::from_millis(millis))
            .expect("bounded instant")
    };
    assert_eq!(
        window.presentation_wait(start),
        Some(viewer_host::Clock::RESTING),
        "presenting, the pump is armed"
    );
    assert!(window.window_shown(false, start));
    assert!(!window.window_shown(false, start), "hidden once");
    assert_eq!(
        window.presentation_wait(at(500)),
        None,
        "parked: nothing armed"
    );
    assert!(matches!(
        window.turn_the_presentation(at(1000)),
        viewer_host::Turned::Still
    ));
    assert_eq!(page(&window), 0, "hidden, the page is not displayed");
    assert!(window.window_shown(true, at(1000)));
    assert!(matches!(
        window.turn_the_presentation(at(1100)),
        viewer_host::Turned::Still
    ));
    assert_eq!(
        page(&window),
        0,
        "a tenth of a second displayed, of half a second"
    );
    assert!(matches!(
        window.turn_the_presentation(at(1600)),
        viewer_host::Turned::Advanced
    ));
    assert_eq!(
        page(&window),
        1,
        "half a second displayed: the presentation advances"
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// **A document's hidden status line does not hide a warning** (review 2342 finding H02, ADR 3981):
/// in the Windows host's window, as in the other two, Table 29's full screen hides the status line, and a
/// restriction's warning said then puts it back — a `Chrome` record owed before the sentence, so
/// that the host shows the line the sentence lands on — until the reader leaves full screen.
#[test]
fn a_warning_said_in_full_screen_brings_the_status_line_back() {
    let path = std::env::temp_dir().join(format!("quorra-heard-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    assert!(window.state.presenting.full_screen());
    assert!(
        !window.state.presenting.chrome().window_ui,
        "full screen hides it"
    );
    drop(window.take_owed());
    window.warned(&["the edit went ahead (ISO 32000-2 §12.8.2.2's /DocMDP)".to_owned()]);
    assert!(
        window.state.presenting.chrome().window_ui,
        "the line is back"
    );
    let owed = window.take_owed();
    let kinds: Vec<_> = (0..owed.len())
        .filter_map(|index| owed.kind(index))
        .collect();
    let chrome = kinds
        .iter()
        .position(|kind| *kind == super::owed::OwedKind::Chrome)
        .expect("a chrome record is owed");
    let said = (0..owed.len())
        .position(|index| {
            owed.kind(index) == Some(super::owed::OwedKind::Said)
                && owed.text(index).is_ok_and(|text| {
                    text.contains("the edit went ahead") && !text.contains("DocMDP")
                })
        })
        .expect("the warning is said");
    assert!(
        chrome < said,
        "the line is shown before the sentence lands on it"
    );
    // A second warning has nothing to bring back.
    window.warned(&["again".to_owned()]);
    let owed = window.take_owed();
    assert!(!(0..owed.len()).any(|index| owed.kind(index) == Some(super::owed::OwedKind::Chrome)));
    window.press(viewer_host::Key::Escape, viewer_host::Modifiers::NONE);
    assert!(!window.state.presenting.full_screen());
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// **A window with no device lane says that it draws on the processor** (review 2342 finding H01,
/// ADR 1831): `Quorra.App` installs none, so every page is the processor's, and the title owed after
/// the first frame names it; a window given a lane says only what the lane says.
#[test]
fn a_window_without_a_device_lane_says_it_draws_on_the_processor() {
    let path = std::env::temp_dir().join(format!("quorra-laneless-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(80, 80, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("bounded deadline");
    while window.state.anticipated.is_some() && Instant::now() < until {
        window.tick();
    }
    await_face(&mut window, until);
    window.retitle();
    let owed = window.take_owed();
    let title = (0..owed.len())
        .filter(|index| owed.kind(*index) == Some(super::owed::OwedKind::Title))
        .find_map(|index| owed.text(index).ok().map(str::to_owned))
        .expect("a title is owed");
    assert!(
        title.contains(viewer_host::native_window::NO_DEVICE_TITLE),
        "{title}"
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// **One printed job is one state of the document** (review 2473-W01 in this window, ADR 4363):
/// the caller prints what the screen shows, so while a print stands nothing may change the
/// document in front. §12.4.4.1's `/Dur` does not turn the page on a tick the pump sends anyway,
/// a file chosen beside it waits, and the tab is not closed; the job's end lets each go.
#[test]
fn a_standing_print_holds_the_clock_and_the_tabs_until_it_ends() {
    let path = std::env::temp_dir().join(format!("quorra-print-hold-{}.pdf", std::process::id()));
    document_lasting(&path, "0.5");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(80, 80, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("bounded deadline");
    while window.state.anticipated.is_some() && Instant::now() < until {
        window.tick();
    }
    await_face(&mut window, until);
    window.press(viewer_host::Key::P, viewer_host::Modifiers::NONE);
    let start = Instant::now();
    let at = |millis| {
        start
            .checked_add(Duration::from_millis(millis))
            .expect("bounded instant")
    };
    assert!(window.presentation_wait(start).is_some(), "presenting");
    let print = |window: &mut Window| {
        window.dispatch(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: None,
                scale: 1.0,
                page_scale: 1.0,
            },
        )));
        assert!(window.state.printing.is_some(), "the print stands");
    };
    print(&mut window);
    drop(window.turn_the_presentation(at(1000)));
    assert_eq!(page(&window), 0, "no page turns while the job prints");
    assert!(!window.close_document(), "the printed tab is not closed");
    assert_eq!(window.state.documents.len(), 1, "the printed tab stays");
    window.print_finish().expect("the print stood");
    assert!(window.state.printing.is_none());
    drop(window.turn_the_presentation(at(1600)));
    assert_eq!(page(&window), 1, "the job over, the presentation advances");

    print(&mut window);
    window.open_beside(&path);
    assert_eq!(
        window.state.documents.len(),
        1,
        "a file chosen mid-job waits"
    );
    window.print_finish().expect("the print stood");
    while window.state.documents.len() < 2 && Instant::now() < until {
        window.tick();
    }
    assert_eq!(window.state.documents.len(), 2, "the waiting file opens");
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// A caller is asked for the panel the other windows open on: Table 29's, or the files of a
/// §12.3.5 collection whose `/View` does not hide them (`viewer_host::Tab::at_opening`, ADR 9772).
#[test]
fn a_collection_asks_for_its_files_as_it_opens() {
    let files =
        i32::try_from(crate::tabs::number(viewer_host::Tab::Files).expect("the header names it"))
            .expect("a small number");
    for (name, catalog, asked) in [
        ("none", "", -1),
        ("outline", "/PageMode /UseOutlines", 0),
        ("files", "/Collection << /Type /Collection >>", files),
        ("hidden", "/Collection << /Type /Collection /View /H >>", -1),
    ] {
        let path = std::env::temp_dir().join(format!(
            "quorra-opening-panel-{}-{name}.pdf",
            std::process::id()
        ));
        document_stating(&path, catalog, "1");
        let mut window =
            Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
        window.resize(200, 200, 1.0).expect("resize");
        window.settle();
        let _ = std::fs::remove_file(&path);
        let owed = window.take_owed();
        let panels: Vec<i32> = (0..owed.len())
            .filter_map(|index| owed.chrome_panel(index).ok())
            .collect();
        assert_eq!(panels, [asked], "{name}");
    }
}
