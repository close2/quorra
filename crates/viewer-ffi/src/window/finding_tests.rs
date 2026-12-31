//! The finds in a `quorra_window`, driven as a caller drives them: words typed, the number read when the
//! window owes it, the list told that it is in sight and read a row at a time (ADR 11513). What is found
//! and said is `viewer_host::find_list`'s and tested there.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use viewer_core::Matching;

use super::{FindTextKind, FindsTextKind, OwedKind, Window};
use crate::{Status, TABS};
use viewer_host::Tab;

/// Longer than any of this takes on a busy machine.
const LONG: Duration = Duration::from_secs(30);

/// A window on a document whose pages say these words.
fn opened(name: &str, pages: &[&str]) -> Window {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut kids = String::new();
    for words in pages {
        let page = objects.len().saturating_add(1);
        write!(kids, "{page} 0 R ").expect("a string takes it");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents {} 0 R \
             /Resources << /Font << /F0 3 0 R >> >> >>",
            page.saturating_add(1)
        ));
        let content = format!("BT /F0 12 Tf 20 300 Td ({words}) Tj ET");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len());
    let mut pdf = String::from("%PDF-1.7\n");
    let size = objects.len().saturating_add(1);
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (number, object) in (1..).zip(&objects) {
        writeln!(table, "{:010} 00000 n ", pdf.len()).expect("a string takes it");
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    let start = pdf.len();
    write!(
        pdf,
        "{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("a string takes it");
    let path = std::env::temp_dir().join(format!(
        "quorra-ffi-finds-{}-{name}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, pdf).expect("the document is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let begun = Instant::now();
    while window.interval().is_some() && begun.elapsed() < LONG {
        window.tick();
    }
    window.presented();
    std::fs::remove_file(path).expect("the document is removed");
    let _ = window.take_owed();
    window
}

/// Ticks until the window asks for no other look. Whether it owed the finds on the way.
fn looks(window: &mut Window) -> bool {
    let begun = Instant::now();
    let mut told = false;
    loop {
        let owed = window.take_owed();
        told |= (0..owed.len()).any(|index| owed.kind(index) == Some(OwedKind::Finds));
        if window.interval().is_none() || begun.elapsed() > LONG {
            return told;
        }
        std::thread::yield_now();
        window.tick();
    }
}

const PAGES: [&str; 3] = [
    "The harbour and the Harbours",
    "Nothing of it",
    "To the harbour",
];

/// The number beside the words is the document's, and comes when it is owed.
#[test]
fn the_number_beside_the_words_is_the_documents() {
    let mut window = opened("number", &PAGES);
    assert!(!looks(&mut window), "nothing typed, nothing looked for");
    assert_eq!(window.find_standing(), "");
    window.find_words("harbour");
    assert!(looks(&mut window));
    assert_eq!(window.find_standing(), "3 found");
    window.find("harbour", false);
    looks(&mut window);
    assert_eq!(window.find_standing(), "1 of 3");
    window.find_switch(Matching {
        whole_words: true,
        same_capitals: true,
    });
    assert!(looks(&mut window));
    assert!(window.find_switches().whole_words && window.find_switches().same_capitals);
    window.find("harbour", false);
    looks(&mut window);
    assert_eq!(window.find_standing(), "2 of 2");
    window.find_words("lighthouse");
    looks(&mut window);
    assert_eq!(window.find_standing(), "Not in this document");
    window.find_stop();
    assert!(looks(&mut window), "the bar closed is told too");
    assert_eq!(window.find_standing(), "");
}

/// The rows as the caller has them follow what moved, and a row chosen or stepped to takes the page there.
#[test]
fn a_find_in_the_list_leads_to_its_page() {
    let mut window = opened("list", &PAGES);
    let tab = TABS
        .iter()
        .position(|tab| *tab == Tab::Finds)
        .expect("the header names it");
    assert_eq!(
        window.why_empty(tab).as_deref(),
        Ok(viewer_host::find_list::NOTHING_ASKED)
    );
    window.finds_in_sight(true);
    assert!(looks(&mut window), "a list that comes into sight is told");
    let first = window.finds(false);
    assert!(first.anew && first.rows == 0);
    assert_eq!(window.finds_step(1), None);

    window.find_words("harbour");
    assert!(looks(&mut window));
    let list = window.finds(false);
    assert!(!list.anew);
    let has = list.changes.iter().fold(0_usize, |has, change| {
        has.saturating_sub(change.removed)
            .saturating_add(change.added)
    });
    assert_eq!((has, list.rows), (5, 5), "two pages' names and three finds");
    assert_eq!(list.text(FindsTextKind::Status), "3 places on 2 pages");
    assert_eq!(list.text(FindsTextKind::LastLine), "");
    assert_eq!(list.current, None);
    assert_eq!(window.why_empty(tab), Err(Status::NoAnswer));

    let heading = window.found_row(0).expect("a row");
    assert!(heading.is_heading());
    assert_eq!(heading.text(FindTextKind::Before), "Page 1");
    let row = window.found_row(2).expect("a row");
    assert!(!row.is_heading());
    assert_eq!(row.text(FindTextKind::Found), "Harbour");
    assert!(row.text(FindTextKind::Before).ends_with("and the "));
    assert_eq!(row.text(FindTextKind::After), "s");
    assert!(window.found_row(5).is_err());

    window.finds_choose(4);
    assert!(looks(&mut window));
    assert_eq!(window.finds(false).current, Some(4));
    assert_eq!(window.find_standing(), "3 of 3");
    // Over the page's name.
    assert_eq!(window.finds_step(-1), Some(2));
    looks(&mut window);
    assert_eq!(window.finds(false).current, Some(2));
    assert_eq!(window.finds_step(i32::MAX), Some(4));
}
