//! The panels are the front document's and the page's in view: they are asked for once the core has
//! the window's document in front, however long the command that brings it there waits behind a
//! page being read (ADR 9767), and the files list again when a page turn moves it (ADR 9766).

use std::fmt::Write as _;
use std::path::PathBuf;

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, PageTarget, Query};
use viewer_host::Tab;
use viewer_host::native_window::NativeWindow as _;

use super::{OwedKind, Window};

/// `objects`, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn file_of(objects: &[String]) -> String {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    let size = objects.len().checked_add(1).expect("a few objects");
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// Four pages, the second of which carries `notes.txt` on a file attachment annotation (ISO
/// 32000-2 §12.5.6.15).
fn four_pages() -> String {
    let page = |rest: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> \
             /Contents 7 0 R {rest} >>"
        )
    };
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>".to_owned(),
        page(""),
        page("/Annots [8 0 R]"),
        page(""),
        page(""),
        "<< /Length 14 >>\nstream\n0 0 20 20 re f\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /FileAttachment /Rect [20 20 30 30] /F 4 /FS 9 0 R >>".to_owned(),
        "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 10 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream".to_owned(),
    ])
}

/// One page, in a document whose catalog states Table 29's `/PageLayout /TwoColumnLeft`.
fn one_page() -> String {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /PageLayout /TwoColumnLeft >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>".to_owned(),
    ])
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

/// Whether the window owes its caller the panels, everything else it owed taken with it.
fn panels_owed(window: &mut Window) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| owed.kind(index) == Some(OwedKind::Panels))
}

/// The panels the window's record names, everything else it owed taken with it.
fn panels_named(window: &mut Window) -> Vec<Tab> {
    let owed = window.take_owed();
    let Some(record) = (0..owed.len()).find(|index| owed.kind(*index) == Some(OwedKind::Panels))
    else {
        return Vec::new();
    };
    assert_eq!(
        owed.panel_remade(record, crate::TABS.len()),
        Err(crate::Status::OutOfRange)
    );
    crate::TABS
        .iter()
        .copied()
        .filter(|tab| {
            owed.panel_remade(
                record,
                crate::tabs::number(*tab).expect("the header names it"),
            ) == Ok(true)
        })
        .collect()
}

/// How many pages the document the core has in front holds: what the panels would be built from.
fn pages(window: &Window) -> usize {
    match window.state.viewer.query(Query::PageCount) {
        Answer::Count(count) => count,
        _ => 0,
    }
}

/// A window with [`four_pages`] in front and [`one_page`] opened behind it, at rest and owing
/// nothing, and the directory both files are in.
fn two_tabs(name: &str) -> (PathBuf, Window) {
    let directory =
        std::env::temp_dir().join(format!("quorra-ffi-panels-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    std::fs::write(&first, four_pages()).expect("the first file is written");
    std::fs::write(&second, one_page()).expect("the second file is written");
    let mut window =
        Window::open(&first, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window
        .state
        .arrivals
        .wait(viewer_host::Named::file(second), true);
    window.open_the_next();
    window.settle();
    rest(&mut window);
    assert_eq!(window.state.documents.len(), 2, "the second file has a tab");
    assert_eq!(window.focused_document(), 0, "behind the first");
    let _ = window.take_owed();
    (directory, window)
}

/// Has page two's read out and a second turn waiting behind it, which every later command then
/// waits behind too.
fn hold_a_read(window: &mut Window) {
    window.holding = true;
    window.dispatch(Command::GoTo(PageTarget::Next));
    window.dispatch(Command::GoTo(PageTarget::Next));
    assert!(window.state.turning.is_some(), "page two's read is out");
    assert_eq!(window.state.behind_the_turn.len(), 1, "a turn waits");
    let _ = window.take_owed();
}

#[test]
fn the_files_list_is_owed_when_the_page_turned_to_carries_one() {
    let (directory, mut window) = two_tabs("files");
    window.dispatch(Command::GoTo(PageTarget::Next));
    rest(&mut window);
    assert_eq!(
        panels_named(&mut window),
        [Tab::Files],
        "page two carries a file, and the outline is left as it is (ADR 9827)"
    );
    let Answer::Attachments(files) = window.state.viewer.query(Query::Attachments) else {
        panic!("the window answers its files");
    };
    assert_eq!(
        files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        ["notes.txt"]
    );
    window.dispatch(Command::GoTo(PageTarget::Next));
    rest(&mut window);
    assert!(panels_owed(&mut window), "and page three does not");
    window.dispatch(Command::GoTo(PageTarget::Next));
    rest(&mut window);
    assert!(!panels_owed(&mut window), "nor does page four: no change");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_tab_chosen_while_a_page_is_read_owes_its_panels_once_the_core_has_it() {
    let (directory, mut window) = two_tabs("chosen");
    hold_a_read(&mut window);
    window.choose_document(1).expect("the second tab");
    assert_eq!(pages(&window), 4, "the core still has the first in front");
    assert!(
        !panels_owed(&mut window),
        "panels built now would be the first document's"
    );
    assert!(
        window.state.showing.catalog_due,
        "nor is the first's /PageLayout obeyed for the second"
    );
    let waiting = window.state.behind_the_turn.len();
    window.extract("notes.txt".to_owned());
    assert_eq!(
        window.state.behind_the_turn.len(),
        waiting,
        "a row of the first document's panel is not sent to the second"
    );
    assert!(
        window.status().starts_with("the panels still show"),
        "and the window says why: {}",
        window.status()
    );

    window.holding = false;
    rest(&mut window);
    assert_eq!(pages(&window), 1, "the core has the second in front");
    assert!(panels_owed(&mut window));
    assert!(!window.state.showing.catalog_due);
    assert_eq!(window.state.showing.layout, PageLayout::TwoColumnLeft);
    window.choose_document(0).expect("the first tab");
    rest(&mut window);
    assert_eq!(panels_named(&mut window), crate::TABS, "another document's");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_tab_closed_while_a_page_is_read_owes_the_panels_of_the_one_left() {
    let (directory, mut window) = two_tabs("closed");
    hold_a_read(&mut window);
    assert!(!window.close_document(), "a document is left");
    assert!(!panels_owed(&mut window), "the core has not closed it yet");
    window.holding = false;
    rest(&mut window);
    assert_eq!(pages(&window), 1);
    assert!(panels_owed(&mut window));
    let _ = std::fs::remove_dir_all(&directory);
}

/// ISO 32000-2 §8.11.4.3's `/RBGroups` turns one group off as another is turned on, and Table 99's
/// `/Locked` may have the reader's level refuse a switch the caller's control already shows. Either
/// way the caller's list is no longer the document's (ADR 9769).
#[test]
fn a_layer_switched_owes_the_panels_whatever_came_of_it() {
    let path = std::env::temp_dir().join(format!("quorra-ffi-layers-{}.pdf", std::process::id()));
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] \
             /D << /OFF [5 0 R] /Order [4 0 R 5 0 R] /RBGroups [[4 0 R 5 0 R]] >> >> >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>".to_owned(),
            "<< /Type /OCG /Name (First) >>".to_owned(),
            "<< /Type /OCG /Name (Second) >>".to_owned(),
        ]),
    )
    .expect("the file is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    let _ = std::fs::remove_file(&path);
    window.resize(400, 400, 1.0).expect("resize");
    rest(&mut window);
    let _ = window.take_owed();

    window.set_group(5, 0, true);
    assert!(panels_owed(&mut window), "the first group is off now");
    window.set_group(5, 0, true);
    assert!(
        panels_owed(&mut window),
        "nothing moved, and the caller's control may stand elsewhere"
    );
    window.dispatch(Command::Report);
    assert!(!panels_owed(&mut window), "nothing asked for them");
}
