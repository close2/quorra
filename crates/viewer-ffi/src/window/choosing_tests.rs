//! Choosing pages as a caller does it. What a press and a key choose is `viewer_host::page_choice`'s and tested
//! there; here is that each reaches it, and that a command about pages is then for those.

use viewer_host::Key;
use viewer_host::page_choice::Rows;

use super::Window;
use super::choosing::CameKind;
use crate::Status;

const ROWS: Rows = Rows { across: 1, down: 3 };

/// A window over a document of four pages, the first of them on the screen.
fn four_pages() -> (tempfile::TempDir, Window) {
    let scratch = tempfile::tempdir().expect("a directory");
    let path = scratch.path().join("four.pdf");
    std::fs::write(&path, a_document_of(4)).expect("the document writes");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 400, 1.0).expect("resize");
    // A page is read beside the window, so a caller presents again with every frame until one shows it.
    let begun = std::time::Instant::now();
    while !window.state.presented {
        assert!(begun.elapsed().as_secs() < 60, "the first page is read");
        window.tick();
        window.presented();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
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

/// The list takes the document's place, its pages get larger in it, and a page pressed twice is read.
#[test]
fn the_grid_opens_is_sized_and_goes_back_to_a_page() {
    let (_scratch, mut window) = four_pages();
    window.pages_seen(true);
    let (open, in_the_list) = window.grid();
    assert!(!open);
    assert_eq!(window.press_a_page_twice(1, false, false), Ok(false));

    window.give_the_grid(true);
    let (open, side) = window.grid();
    assert!(open && side > in_the_list);
    assert_eq!(
        window.key_in_the_pages(Key::Plus, false, false, ROWS),
        CameKind::Here
    );
    assert!(window.grid().1 > side);
    window.size_the_grid(0.0);
    assert_eq!(window.grid().1.to_bits(), 96.0_f32.to_bits());
    window.size_the_grid(1.0e9);
    assert_eq!(window.grid().1.to_bits(), 640.0_f32.to_bits());

    assert_eq!(
        window.press_a_page_twice(4, false, false),
        Err(Status::OutOfRange)
    );
    assert_eq!(window.press_a_page_twice(2, false, false), Ok(true));
    assert!(!window.grid().0);
    assert_eq!(window.pages_chosen().at, Some(2));

    window.give_the_grid(true);
    assert_eq!(
        window.key_in_the_pages(Key::Escape, false, false, ROWS),
        CameKind::BackToThePage
    );
    assert!(!window.grid().0);

    window.give_the_grid(true);
    window.pages_seen(false);
    assert!(!window.grid().0, "a list nobody sees has no place");
}

/// A page in sight is drawn beside the caller and said once, and one that is not in sight is not drawn.
#[test]
fn the_pages_in_sight_get_their_pictures() {
    let (_scratch, mut window) = four_pages();
    window.pages_seen(true);
    assert!(window.page_picture(1).is_err());
    let mut came = Vec::new();
    let begun = std::time::Instant::now();
    loop {
        window.tick();
        let (pages, again) = window.pages_in_sight(1, 2, 1.0);
        came.extend(pages);
        let Some(again) = again else { break };
        assert!(begun.elapsed().as_secs() < 60, "a page is drawn: {came:?}");
        std::thread::sleep(again);
    }
    came.sort_unstable();
    assert_eq!(came, [1, 2]);
    assert!(window.page_picture(1).is_ok() && window.page_picture(2).is_ok());
    assert!(window.page_picture(0).is_err() && window.page_picture(3).is_err());
    assert_eq!(
        window.pages_in_sight(7, usize::MAX, 1.0),
        (Vec::new(), None)
    );
}

/// Pages go where they are let go, with an arrow and by the clipboard, each as one thing to take back.
#[test]
fn pages_are_moved_in_their_list() {
    let (_scratch, mut window) = four_pages();
    window.pages_seen(true);
    window.press_a_page(0, false, false).expect("a page");
    assert_eq!(window.drag_the_pages(2, true), 1);
    window.release_the_page(true);
    assert_eq!(chosen(&window), [2], "the page went behind the third");
    assert_eq!(window.alt_key_in_the_pages(Key::Left, ROWS), CameKind::Here);
    assert_eq!(chosen(&window), [1]);
    assert_eq!(
        window.alt_key_in_the_pages(Key::Home, ROWS),
        CameKind::NotHere
    );

    assert_eq!(
        window.key_in_the_pages(Key::X, false, true, ROWS),
        CameKind::Here
    );
    assert_eq!(window.page_is_cut(1), Ok(true));
    assert_eq!(window.page_is_cut(4), Err(Status::OutOfRange));
    assert_eq!(
        window.pages_say().as_deref(),
        Some("1 page cut, not pasted yet")
    );
    window.press_a_page(3, false, false).expect("a page");
    window.release_the_page(false);
    window.key_in_the_pages(Key::V, false, true, ROWS);
    assert_eq!(chosen(&window), [3]);
    assert_eq!(window.page_is_cut(3), Ok(false));

    // A second one of it.
    window.key_in_the_pages(Key::C, false, true, ROWS);
    window.key_in_the_pages(Key::V, false, true, ROWS);
    assert_eq!(window.pages_chosen().count, 1);
    assert_eq!(chosen(&window), [4]);

    // Escape while they are dragged leaves them where they are.
    window.press_a_page(4, false, false).expect("a page");
    assert_eq!(window.drag_the_pages(0, false), 1);
    window.key_in_the_pages(Key::Escape, false, false, ROWS);
    assert_eq!(window.drag_the_pages(0, false), 0);
    window.release_the_page(true);
    assert_eq!(chosen(&window), [4]);
}
