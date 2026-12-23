//! A search is its document's: a tab that goes behind takes its search with it, the tab in front
//! is not asked for steps it has no plan for, and the search goes on when its tab comes back
//! (ADR 9765).
//!
//! `viewer_host::native_window` holds the rule for the GTK, Qt and C ABI windows alike; this is the
//! one of the three that runs without a toolkit.

use std::fmt::Write as _;
use std::path::PathBuf;

use viewer_core::{Command, PageTarget};
use viewer_host::native_window::NativeWindow as _;

use super::Window;

/// How many pages the searched document has: more than one step reads.
const PAGES: usize = 12;

/// `pages` pages, each a filled square and no text, so a search reads every one of them.
fn document(pages: usize) -> String {
    let stream = "0 0 20 20 re f";
    let mut kids = String::new();
    for page in 0..pages {
        write!(kids, "{} 0 R ", page.checked_add(4).expect("a few pages")).expect("write");
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
        format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ),
    ];
    for _ in 0..pages {
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> /Contents 3 0 R >>"
                .to_owned(),
        );
    }
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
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

/// A directory of this test's own holding a document of [`PAGES`] pages and one of a single page.
fn two_files(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let directory =
        std::env::temp_dir().join(format!("quorra-ffi-search-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    std::fs::write(&first, document(PAGES)).expect("the first file is written");
    std::fs::write(&second, document(1)).expect("the second file is written");
    (directory, first, second)
}

/// A window at rest on the document at `path`.
fn window_on(path: &std::path::Path) -> Window {
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    rest(&mut window);
    window
}

#[test]
fn a_search_waits_with_its_tab_and_goes_on_when_the_tab_comes_back() {
    let (directory, first, second) = two_files("tabs");
    let mut window = window_on(&first);
    window.find("word", false);
    assert!(
        window.state.showing.search.runs(),
        "one step reads one page, and the others are left"
    );

    window.open_beside(&second);
    assert_eq!(window.state.documents.len(), 2, "the second file has a tab");
    assert!(
        !window.state.showing.search.runs(),
        "the document in front has no search running"
    );
    rest(&mut window);

    window.choose_document(0).expect("the first tab");
    assert!(
        window.state.showing.search.runs(),
        "the first document's search is where it was"
    );
    rest(&mut window);
    assert!(!window.state.showing.search.runs(), "and it ends");
    assert!(
        window.status().contains("\"word\" is not in this document"),
        "the window says how it ended: {}",
        window.status()
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn closing_the_find_bar_ends_the_search_of_every_tab() {
    let (directory, first, second) = two_files("stop");
    let mut window = window_on(&first);
    window.find("word", false);
    window.open_beside(&second);
    window.find_stop();
    window.choose_document(0).expect("the first tab");
    assert!(
        !window.state.showing.search.runs(),
        "no bar is up to show what this search would say"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// Each tick of a window whose page is being read would otherwise leave a step behind the read,
/// and the read's end would run them all at once.
#[test]
fn a_search_asks_for_no_step_while_a_turns_read_is_out() {
    let (directory, first, _) = two_files("turn");
    let mut window = window_on(&first);
    window.find("word", false);
    window.holding = true;
    window.dispatch(Command::GoTo(PageTarget::Next));
    assert!(window.state.turning.is_some(), "page two's read is out");
    for _ in 0..5 {
        window.tick();
    }
    assert!(
        window.state.behind_the_turn.is_empty(),
        "no step waits behind the read"
    );
    window.holding = false;
    rest(&mut window);
    assert!(
        !window.state.showing.search.runs(),
        "the search ends once the read is in"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The tab closed between two steps, with its search still reading: the step the caller's timer was
/// to take finds the other document in front, which has none.
#[test]
fn a_tab_closed_under_its_search_leaves_no_step_behind() {
    let (directory, first, second) = two_files("closed");
    let mut window = window_on(&first);
    window.open_beside(&second);
    rest(&mut window);
    window.choose_document(0).expect("the first tab");
    rest(&mut window);
    window.find("word", false);
    assert!(window.interval().is_some(), "a step is due");
    assert!(!window.close_document(), "a document is left");
    assert!(!window.state.showing.search.runs());
    window.tick();
    rest(&mut window);
    assert!(
        !window.status().contains("word"),
        "nothing more is said of it: {}",
        window.status()
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// Another file put in the tab takes the search away with the file it was reading, in the front
/// and behind it.
#[test]
fn a_file_replaced_in_its_tab_ends_the_search_of_the_one_before() {
    let (directory, first, second) = two_files("replaced");
    for behind in [false, true] {
        let mut window = window_on(&first);
        let searched = window.state.documents.focused();
        window.find("word", false);
        if behind {
            window.open_beside(&second);
            rest(&mut window);
        }
        window.dispatch(Command::Open {
            id: searched,
            bytes: document(PAGES).into_bytes().into(),
            password: None,
            fragment: None,
        });
        rest(&mut window);
        window.choose_document(0).expect("the first tab");
        assert!(
            !window.state.showing.search.runs(),
            "the new file has no search running (behind: {behind})"
        );
        rest(&mut window);
    }
    let _ = std::fs::remove_dir_all(&directory);
}
