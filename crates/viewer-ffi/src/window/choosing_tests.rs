//! Choosing pages as a caller does it. What a press and a key choose is `viewer_host::page_choice`'s and tested
//! there; here is that each reaches it, and that a command about pages is then for those.

use viewer_host::Key;
use viewer_host::page_choice::Rows;

use super::Window;
use super::choosing::CameKind;
use crate::Status;

const ROWS: Rows = Rows { across: 1, down: 3 };

/// A window over a document of four pages.
fn four_pages() -> (tempfile::TempDir, Window) {
    let scratch = tempfile::tempdir().expect("a directory");
    let path = scratch.path().join("four.pdf");
    std::fs::write(&path, a_document_of(4)).expect("the document writes");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 400, 1.0).expect("resize");
    window.presented();
    (scratch, window)
}

/// §7.7.3: `count` empty pages under one node.
fn a_document_of(count: usize) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut places = Vec::new();
    let kids: Vec<_> = (0..count)
        .map(|page| format!("{} 0 R", page.saturating_add(3)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {count} /Kids [{}] >>",
            kids.join(" ")
        ),
    ];
    objects.extend((0..count).map(|_| {
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>".to_owned()
    }));
    for (at, object) in objects.iter().enumerate() {
        places.push(bytes.len());
        bytes.extend(format!("{} 0 obj\n{object}\nendobj\n", at.saturating_add(1)).bytes());
    }
    let table = bytes.len();
    bytes.extend(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            places.len().saturating_add(1)
        )
        .bytes(),
    );
    for place in &places {
        bytes.extend(format!("{place:010} 00000 n \n").bytes());
    }
    bytes.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            places.len().saturating_add(1)
        )
        .bytes(),
    );
    bytes
}

fn chosen(window: &Window) -> Vec<usize> {
    (0..)
        .map_while(|page| window.page_is_chosen(page).ok().map(|is| (page, is)))
        .filter_map(|(page, is)| is.then_some(page))
        .collect()
}

#[test]
fn a_press_a_key_and_a_rectangle_choose_pages() {
    let (_scratch, mut window) = four_pages();
    window.pages_seen(true);
    assert_eq!(window.pages_chosen().at, Some(0), "the page in front");
    window.press_a_page(1, false, false).expect("a page");
    window.release_the_page(false);
    window.press_a_page(3, true, false).expect("a page");
    window.release_the_page(false);
    assert_eq!(chosen(&window), [1, 2, 3]);
    assert_eq!(window.pages_say().as_deref(), Some("3 of 4 pages chosen"));

    let before = window.pages_chosen().times;
    assert_eq!(
        window.key_in_the_pages(Key::A, false, true, ROWS),
        CameKind::Here
    );
    assert_eq!(window.pages_chosen().count, 4);
    assert_ne!(window.pages_chosen().times, before);
    assert_eq!(
        window.key_in_the_pages(Key::O, false, false, ROWS),
        CameKind::NotHere
    );
    assert_eq!(
        window.key_in_the_pages(Key::Enter, false, false, ROWS),
        CameKind::BackToThePage
    );

    window
        .round_the_pages(&[0, 2], false, false, true)
        .expect("pages");
    assert_eq!(chosen(&window), [0, 2]);
    assert_eq!(
        window.round_the_pages(&[1, 4], false, false, true),
        Err(Status::OutOfRange)
    );
    assert_eq!(
        window.press_a_page(4, false, false),
        Err(Status::OutOfRange)
    );
    assert_eq!(chosen(&window), [0, 2]);
}
