//! The list held against real documents: its number, its rows, and what it says of pages it cannot
//! search.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: the numbers of a handful of objects this file writes"
)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use viewer_core::{Command, DocumentId, Edit, Find, Matching};
use viewer_seat::Seat;

use super::{Change, FindList, NOTHING_ASKED, Row, RowId};

const DOCUMENT: DocumentId = DocumentId(1);

/// The content of a page with these lines.
fn lines(of: &[&str]) -> String {
    let mut content = String::from("BT /F 12 Tf 14 TL 40 760 Td");
    for line in of {
        write!(content, " ({line}) Tj T*").expect("a string takes it");
    }
    content + " ET"
}

/// A page that is a picture and nothing else.
const PICTURE: &str = "q 300 0 0 300 50 50 cm BI /W 1 /H 1 /BPC 8 /CS /G ID 0 EI Q";

/// A document of these contents, a page each.
fn document(contents: &[String]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut kids = String::new();
    for content in contents {
        let page = objects.len() + 1;
        write!(kids, "{page} 0 R ").expect("a string takes it");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R /Resources \
             << /Font << /F 3 0 R >> >> >>",
            page + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} >>",
        contents.len()
    );
    let mut bytes = String::from("%PDF-2.0\n");
    let mut table = String::new();
    for (at, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", bytes.len()).expect("a string takes it");
        write!(bytes, "{} 0 obj\n{object}\nendobj\n", at + 1).expect("the same");
    }
    let (start, size) = (bytes.len(), objects.len() + 1);
    write!(
        bytes,
        "xref\n0 {size}\n0000000000 65535 f \n{table}trailer\n<< /Size {size} /Root 1 0 R >>\n\
         startxref\n{start}\n%%EOF\n"
    )
    .expect("the same");
    bytes.into_bytes()
}

struct Window {
    viewer: Seat,
    list: FindList,
    words: String,
    /// What a window's own list would hold, moved by the changes alone.
    mirror: usize,
}

impl Window {
    fn on(contents: &[String], words: &str) -> Self {
        let mut viewer = crate::loading::viewer((600, 800));
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: document(contents).into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        Self {
            viewer,
            list: FindList::default(),
            words: words.to_owned(),
            mirror: 0,
        }
    }

    fn look(&mut self) {
        self.list.attend(&self.viewer, DOCUMENT, &self.words);
        for Change { at, removed, added } in self.list.take_changes() {
            assert!(at + removed <= self.mirror, "a change past the end");
            self.mirror = self.mirror - removed + added;
        }
        assert_eq!(self.mirror, self.list.rows().len());
    }

    /// Looks until every page is searched.
    fn settle(&mut self) {
        let since = Instant::now();
        self.look();
        while self.list.wants_a_look() {
            assert!(since.elapsed() < Duration::from_secs(60), "it never ends");
            std::thread::sleep(Duration::from_millis(5));
            self.look();
        }
    }

    fn does(&mut self, command: Command) {
        self.viewer.handle(command).into_iter().for_each(drop);
        self.look();
    }

    /// What the rows say, a find's own words in brackets.
    fn said(&self) -> Vec<String> {
        (0..self.list.rows().len())
            .map(|at| match self.list.row(&self.viewer, at) {
                Some(Row::Heading(page)) => page,
                Some(Row::Find(shown)) => {
                    format!("{}[{}]{}", shown.before, shown.found, shown.after)
                }
                None => panic!("row {at} is one of the list"),
            })
            .collect()
    }
}

/// The number, the rows by page, and a press on a row, which is the place a person is on from then.
#[test]
fn the_finds_stand_by_page_among_their_words() {
    let mut window = Window::on(
        &[
            lines(&["a word and", "another word"]),
            lines(&["nothing"]),
            lines(&["Words"]),
        ],
        "word",
    );
    window.settle();
    assert_eq!(
        window.said(),
        [
            "Page 1",
            "a [word] and another word",
            "a word and another [word]",
            "Page 3",
            "[Word]s"
        ]
    );
    assert_eq!(window.list.beside_the_words(), "3 found");
    assert_eq!(window.list.status(), "3 places on 2 pages");
    assert_eq!(window.list.last_line(&window.viewer), "");
    let Some(Row::Find(shown)) = window.list.row(&window.viewer, 4) else {
        panic!("a find");
    };
    assert_eq!(shown.spoken, "Page 3: Words");

    let press = window.list.choose(4).expect("a find");
    assert!(matches!(press, Command::Find(Find::Show { page: 2, .. })));
    window.does(press);
    assert_eq!(window.viewer.selected_words(DOCUMENT), Some((2, (0, 4))));
    assert_eq!(window.list.current(), Some(4));
    assert_eq!(window.list.beside_the_words(), "3 of 3");
    assert!(window.list.choose(3).is_none(), "the name of a page");

    // The arrows pass over the names of the pages, and end at the ends.
    let steps = [
        (-1, Some(2)),
        (1, Some(4)),
        (isize::MIN, Some(1)),
        (isize::MAX, Some(4)),
    ];
    assert_eq!(window.list.stepped(-1), Some(2));
    for (by, to) in steps {
        assert_eq!(window.list.stepped(by), to, "{by}");
        let press = window.list.choose(to.expect("a row")).expect("a find");
        window.does(press);
    }
}

/// The bar's *next* moves the row with it, and the row comes into sight.
#[test]
fn the_row_goes_with_the_bar() {
    let mut window = Window::on(&[lines(&["one one"]), lines(&["one"])], "one");
    window.settle();
    for (row, number) in [(1, "1 of 3"), (2, "2 of 3"), (4, "3 of 3"), (1, "1 of 3")] {
        let next = crate::finding::start("one", false).expect("words");
        window.does(next);
        // The step after the page the search began on.
        while window.list.current() != Some(row) {
            window.does(Command::Find(Find::Continue));
        }
        assert_eq!(window.list.take_top(), Some(row));
        assert_eq!(window.list.beside_the_words(), number);
    }
}

/// Another switch or another word is another list, read from the pages already read.
#[test]
fn the_switches_count_what_the_page_marks() {
    let mut window = Window::on(&[lines(&["May maybe", "may"])], "may");
    for (whole_words, same_capitals, many) in [
        (false, false, 3),
        (true, false, 2),
        (false, true, 2),
        (true, true, 1),
    ] {
        window.viewer.match_as(Matching {
            whole_words,
            same_capitals,
        });
        window.settle();
        assert_eq!(window.list.many(), many);
        let viewer_core::Answer::Found(marked) =
            window.viewer.query(viewer_core::Query::Find("may"))
        else {
            panic!("the page is read");
        };
        assert_eq!(marked.len(), many);
    }
    window.words = String::new();
    window.look();
    assert!(window.list.rows().is_empty() && !window.list.wants_a_look());
    assert_eq!(window.list.beside_the_words(), "");
    assert_eq!(window.list.status(), NOTHING_ASKED);
}

/// *Nothing found* is never said of a document with pages that are pictures without saying so.
#[test]
fn a_page_that_is_only_a_picture_is_spoken_of() {
    let mut window = Window::on(&[lines(&["a word"]), PICTURE.to_owned()], "absent");
    window.settle();
    assert_eq!(
        window.list.beside_the_words(),
        "Not found, but 1 page cannot be searched"
    );
    assert_eq!(
        window.list.last_line(&window.viewer),
        "Page 2 is only a picture: words on it cannot be found."
    );
    window.words = "word".to_owned();
    window.settle();
    assert_eq!(window.list.beside_the_words(), "1 found");
    assert_ne!(window.list.last_line(&window.viewer), "");

    let mut window = Window::on(&[lines(&["a word"])], "absent");
    window.settle();
    assert_eq!(window.list.beside_the_words(), "Not in this document");
    let pictures = [PICTURE.to_owned(), PICTURE.to_owned()];
    let mut window = Window::on(&pictures, "absent");
    window.settle();
    assert_eq!(
        window.list.last_line(&window.viewer),
        "2 pages are only pictures, the first is page 1: words on them cannot be found."
    );
}

/// Before the last page is read no number stands by itself, and which one a person is on is said only
/// where every page before it is read.
#[test]
fn a_number_not_known_is_not_said() {
    let mut list = FindList {
        words: "word".to_owned(),
        count: 9,
        ..FindList::default()
    };
    assert_eq!(list.beside_the_words(), "Looking\u{2026}");
    let held = |many| super::Held {
        many,
        ..super::Held::default()
    };
    list.pages.insert(4, held(5));
    list.current = Some((4, 1));
    assert_eq!(list.beside_the_words(), "at least 5");
    assert_eq!(
        list.status(),
        "at least 5 places on 1 page, 1 of 9 pages read"
    );
    for page in 0..4 {
        list.pages.insert(page, held(1));
    }
    assert_eq!(list.beside_the_words(), "6 of at least 9");
    list.done = true;
    assert_eq!(list.beside_the_words(), "6 of 9");
}

/// An edit has the pages looked at again; the rows of a page nothing happened to stay.
#[test]
fn an_edit_moves_only_its_page() {
    let mut window = Window::on(&[lines(&["one"]), lines(&["one two"])], "one");
    window.settle();
    window
        .viewer
        .handle(Command::Select(viewer_core::Selection::All))
        .into_iter()
        .for_each(drop);
    window
        .viewer
        .handle(Command::Edit(Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }))
        .into_iter()
        .for_each(drop);
    window.list.attend(&window.viewer, DOCUMENT, "one");
    let mut changes = window.list.take_changes();
    while window.list.wants_a_look() {
        std::thread::sleep(Duration::from_millis(5));
        window.list.attend(&window.viewer, DOCUMENT, "one");
        changes.extend(window.list.take_changes());
    }
    assert!(
        changes.iter().all(|change| *change
            == Change {
                at: 0,
                removed: 2,
                added: 2
            }),
        "{changes:?}"
    );
    assert_eq!(window.list.many(), 2);
}

/// Fifty thousand finds are listed without a row being made for any of them.
#[test]
fn fifty_thousand_finds_are_a_list_of_numbers() {
    let line = "a ".repeat(100);
    let pages: Vec<String> = (0..10).map(|_| lines(&vec![line.as_str(); 50])).collect();
    let mut window = Window::on(&pages, "a");
    window.settle();
    assert_eq!(window.list.many(), 50_000);
    assert_eq!(window.list.rows().len(), 50_010);
    assert_eq!(window.list.rows().last(), Some(&RowId::Find(9, 4_999)));
    let since = Instant::now();
    assert!(window.list.row(&window.viewer, 50_009).is_some());
    assert!(
        since.elapsed() < Duration::from_millis(200),
        "one row is one row"
    );
}
