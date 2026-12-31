//! A search is its document's: the loop polls for the pages of the document in front, so a count
//! left behind by another tab would keep it polling for ever, and what stands below the search in
//! that loop — script timers, the presentation's clock — would never run again (ADR 9765).

use std::fmt::Write as _;

use viewer_core::{Answer, Query};
use viewer_host::ReaderWords;
use winit::keyboard::{Key, NamedKey};

use super::{file_of, open_beside, temporary, window_on};
use crate::app::App;

/// `pages` empty pages, so that a search reads every one of them.
fn empty_pages(pages: usize) -> Vec<u8> {
    let mut kids = String::new();
    for page in 0..pages {
        let _ = write!(kids, "{} 0 R ", page.saturating_add(3));
    }
    let tree = format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>");
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>", tree.as_str()];
    objects.extend(std::iter::repeat_n(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
        pages,
    ));
    file_of(&objects)
}

/// A window on twelve empty pages, searched for a word none of them holds, with a second document
/// brought to the front while the search was reading.
fn searched_and_left(name: &str) -> App {
    let first = temporary(&format!("{name}-one.pdf"));
    let second = temporary(&format!("{name}-two.pdf"));
    std::fs::write(&first, empty_pages(12)).expect("the fixture is written");
    std::fs::write(&second, empty_pages(1)).expect("the fixture is written");
    let mut app = window_on(&first, ReaderWords::default());
    let _ = std::fs::remove_file(&first);
    app.find.toggle();
    assert!(app.find_key(&Key::Character("word")));
    assert!(app.find_key(&Key::Named(NamedKey::Enter)));
    assert!(app.search.runs(), "one step reads one page of twelve");
    open_beside(&mut app, &second, false);
    app
}

#[test]
fn a_search_left_behind_does_not_keep_the_loop_polling() {
    let mut app = searched_and_left("search-left");
    assert!(
        !app.search.runs(),
        "the document in front has no search running"
    );

    let first = app.documents.id_at(0).expect("the first tab");
    app.show_document(first);
    assert!(app.search.runs(), "the first document's goes on");
    // Twice the pages, which is more than a search that wraps back to where it began reads.
    for _ in 0..24 {
        if app.search.runs() {
            app.dispatch(viewer_core::Command::Find(viewer_core::Find::Continue));
        }
    }
    assert!(!app.search.runs(), "and ends");
    assert_eq!(app.find.note, "not in this document's text");
}

/// The bar lies over the page's top in this window, and a word it covers is a word nobody sees
/// (ADR 9770).
#[test]
fn a_word_found_under_the_bar_is_scrolled_clear_of_it() {
    let path = temporary("search-under-the-bar.pdf");
    let text = "BT /F 10 Tf 20 100 Td (needle) Tj ET";
    let stream = format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len());
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                /Resources << /Font << /F 5 0 R >> >> >>";
    let fixture = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        page,
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]);
    std::fs::write(&path, fixture).expect("the fixture is written");
    let mut app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app.dispatch(viewer_core::Command::Zoom {
        zoom: viewer_core::Zoom::Scale(12.0),
        at: None,
    });
    // The word's box begins a few pixels below the window's top.
    let top = |app: &App| {
        let Answer::Selected(selection) = app.viewer.query(Query::Selection) else {
            panic!("the word found is selected");
        };
        selection
            .quads
            .iter()
            .flat_map(|quad| quad.iter().skip(1).step_by(2))
            .copied()
            .fold(f32::INFINITY, f32::min)
    };
    app.find.toggle();
    assert!(app.find_key(&Key::Character("needle")));
    assert!(app.find_key(&Key::Named(NamedKey::Enter)));
    let by = top(&app) - 5.0;
    app.dispatch(viewer_core::Command::Scroll { dx: 0.0, dy: by });
    assert!(
        (top(&app) - 5.0).abs() < 1.0,
        "under the bar: {}",
        top(&app)
    );

    // Round the whole document and back to the one word it holds.
    assert!(app.find_key(&Key::Named(NamedKey::Enter)));
    while app.search.runs() {
        app.dispatch(viewer_core::Command::Find(viewer_core::Find::Continue));
    }
    assert_eq!(app.find.note, "page 1, wrapped");
    assert!(
        top(&app) >= app.find_covers(1.0),
        "clear of the bar: {}",
        top(&app)
    );
}

/// A word on a page's first line stays under the bar rather than carry a continuous view back into
/// the page before, where the next step would find the same word again (ADR 9770).
#[test]
fn next_goes_past_a_word_on_a_pages_first_line_in_a_continuous_view() {
    let path = temporary("search-first-lines.pdf");
    let text = "BT /F 10 Tf 20 195 Td (needle) Tj ET";
    let stream = format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len());
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R \
                /Resources << /Font << /F 7 0 R >> >> >>";
    let fixture = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /PageLayout /OneColumn >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        page,
        page,
        page,
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]);
    std::fs::write(&path, fixture).expect("the fixture is written");
    let mut app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app.dispatch(viewer_core::Command::Zoom {
        zoom: viewer_core::Zoom::Scale(12.0),
        at: None,
    });
    app.find.toggle();
    assert!(app.find_key(&Key::Character("needle")));
    let mut found = Vec::new();
    for _ in 0..3 {
        assert!(app.find_key(&Key::Named(NamedKey::Enter)));
        while app.search.runs() {
            app.dispatch(viewer_core::Command::Find(viewer_core::Find::Continue));
        }
        let Answer::View(view) = app.viewer.query(Query::View) else {
            panic!("a document is in front");
        };
        found.push((app.find.note.clone(), view.page));
    }
    let expected = [("page 1", 0), ("page 2", 1), ("page 3", 2)];
    assert_eq!(found, expected.map(|(note, page)| (note.to_owned(), page)));
}

/// Ctrl and F in an open bar asks for another word, which is not the end of the last one (ADR 11457).
#[test]
fn the_key_for_the_bar_asks_an_open_bar_for_another_word() {
    let mut app = searched_and_left("another-word");
    app.find.shown = true;
    app.find.needle = "page".to_owned();
    app.control = true;
    assert!(app.find_key(&Key::Character("f")));
    app.control = false;
    assert!(app.find_key(&Key::Character("quince")));
    assert_eq!(app.find.needle, "quince");
}

#[test]
fn escape_ends_the_search_of_every_tab() {
    let mut app = searched_and_left("search-ended");
    assert!(app.find_key(&Key::Named(NamedKey::Escape)));
    let first = app.documents.id_at(0).expect("the first tab");
    app.show_document(first);
    assert!(!app.search.runs(), "no bar is up to show what it would say");
}

/// The words of three pages: four places a careless search finds, three whole words, two of them written
/// as they are looked for.
fn a_window_with_words(name: &str) -> App {
    let path = temporary(name);
    let lines = ["(needle Needle needles)", "()", "(a needle)"]
        .map(|words| format!("BT /F 10 Tf 20 100 Td {words} Tj ET"));
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for line in lines {
        let content = objects.len().saturating_add(2);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {content} 0 R \
             /Resources << /Font << /F 3 0 R >> >> >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{line}\nendstream",
            line.len()
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    std::fs::write(&path, file_of(&objects)).expect("the fixture is written");
    let app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app
}

/// Until every page is searched.
fn counted(app: &mut App) -> String {
    let began = std::time::Instant::now();
    app.mind_the_finds();
    while !app.finds.is_done() {
        assert!(began.elapsed() < std::time::Duration::from_mins(2));
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.mind_the_finds();
    }
    app.find.count.clone()
}

/// The number, the switches and the list are of the same finds, and the keyboard alone reaches all three
/// (ADRs 11479 to 11481).
#[test]
fn the_switches_the_number_and_the_list_are_of_the_same_finds() {
    let mut app = a_window_with_words("finds.pdf");
    app.find.toggle();
    assert!(app.find_key(&Key::Character("needle")));
    assert_eq!(counted(&mut app), "4 found");
    assert!(app.find_key(&Key::Named(NamedKey::Enter)));
    assert_eq!(counted(&mut app), "1 of 4");

    // Tab goes to the first switch and then to the second, and Space turns each over.
    for expected in ["1 of 3", "1 of 2"] {
        assert!(app.find_key(&Key::Named(NamedKey::Tab)));
        assert!(app.find_key(&Key::Named(NamedKey::Space)));
        assert_eq!(counted(&mut app), expected);
    }
    let marked = |app: &App| match app.viewer.query(Query::Find(&app.find.needle)) {
        Answer::Found(marks) => marks.len(),
        _ => 0,
    };
    assert_eq!(
        marked(&app),
        1,
        "the marks on the page are of the same finds"
    );

    assert!(app.find_key(&Key::Named(NamedKey::Tab)));
    assert!(app.find_key(&Key::Named(NamedKey::Enter)));
    assert!(app.finds_are_seen() && app.panel.has_the_keyboard());
    assert!(app.finds_key(&Key::Named(NamedKey::ArrowDown)));
    assert_eq!(counted(&mut app), "2 of 2");
    let Answer::View(view) = app.viewer.query(Query::View) else {
        panic!("a document is in front");
    };
    assert_eq!(view.page, 2, "the page went with the keyboard");
    let aloud = app.panel_aloud().expect("the list is read out");
    assert!(aloud.parts.contains(&viewer_accessibility::Part::Row {
        words: "Page 3: a needle".to_owned(),
        chosen: true,
    }));

    // What is typed goes into the bar again, and Escape ends all of it.
    assert!(!app.finds_key(&Key::Character("s")));
    assert!(app.find_key(&Key::Character("s")));
    assert_eq!(app.find.needle, "needles");
    assert!(app.find_key(&Key::Named(NamedKey::Escape)));
    app.mind_the_finds();
    assert!(app.find.count.is_empty() && app.finds.rows().is_empty());
}
