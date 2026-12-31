//! ISO 32000-2 §12.5.6.23's first step as a window asks for it: places marked over selected words, over
//! an area and over every find of a word, in the log beside the document (ADR 11410).

#![expect(clippy::expect_used, reason = "test code")]

use std::fmt::Write as _;

use pdf_model::view::MarkFill;
use viewer_core::{
    Answer, Command, Deed, DocumentId, Edit, Event, MOST_PLACES_AT_ONCE, Marking, Marks, Matching,
    PageTarget, Place, Query, Selection, Viewer,
};

const ONE: DocumentId = DocumentId(1);

/// Three pages of 400 by 400 that say "Ada Miller, Miller", the second on its side; the first has a mark
/// of the file's own.
fn file() -> Vec<u8> {
    let content = "BT /F1 24 Tf 100 300 Td (Ada Miller, Miller) Tj ET";
    let page = |more: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 7 0 R /Resources << \
             /Font << /F1 6 0 R >> >> {more} >>"
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page(""),
        page("/Rotate 90"),
        page("/Annots [8 0 R]"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /F 4 >>".to_owned(),
    ];
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        )
        .expect("a string takes it");
    }
    let table = file.len();
    write!(file, "xref\n0 9\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size 9 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened() -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: ONE,
            bytes: file().into(),
            password: None,
            fragment: None,
        },
    );
    viewer
}

fn mark(at: Marking) -> Command {
    Command::Edit(Edit::Redact {
        at,
        fill: MarkFill::Black,
    })
}

fn newest(viewer: &Viewer) -> Deed {
    viewer
        .past(ONE)
        .first()
        .expect("something")
        .step
        .deed
        .clone()
}

fn mine(viewer: &mut Viewer) -> usize {
    viewer.marks(ONE).mine
}

/// Every place `word` stands, as a host finds them.
fn places(viewer: &Viewer, word: &str) -> Vec<Place> {
    let reader = viewer.words().expect("a document");
    (0..reader.page_count())
        .flat_map(|page| {
            reader
                .places(page, word, Matching::default())
                .expect("a page")
        })
        .collect()
}

/// What a person reads at the page's text while the marks stand: all of it.
fn words(viewer: &mut Viewer) -> String {
    does(viewer, Command::Select(Selection::All));
    let said = match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.text.to_string(),
        _ => String::new(),
    };
    does(viewer, Command::Select(Selection::None));
    said
}

#[test]
fn selected_words_become_one_mark_and_the_words_stay() {
    let mut viewer = opened();
    does(&mut viewer, Command::Select(Selection::All));
    does(&mut viewer, mark(Marking::Selected));
    assert_eq!(
        viewer.marks(ONE),
        Marks {
            mine: 1,
            in_file: false
        }
    );
    assert_eq!(
        newest(&viewer),
        Deed::MarkedOut {
            words: "Ada Miller, Miller".to_owned(),
            count: 1
        }
    );
    // The same words once more are marked already, and nothing is logged for them.
    let said = does(&mut viewer, mark(Marking::Selected));
    assert!(
        matches!(said.as_slice(), [Event::Reported { .. }]),
        "{said:?}"
    );
    assert_eq!(viewer.past(ONE).len(), 1);
    assert_eq!(words(&mut viewer).trim(), "Ada Miller, Miller");
    does(&mut viewer, Command::Undo);
    assert_eq!(mine(&mut viewer), 0);
    does(&mut viewer, Command::Redo);
    assert_eq!(mine(&mut viewer), 1);
}

#[test]
fn an_area_is_a_mark_and_an_area_without_a_height_is_none() {
    let mut viewer = opened();
    let area = |to| Marking::Area {
        from: (50.0, 50.0),
        to,
    };
    does(&mut viewer, mark(area((90.0, 50.0))));
    assert_eq!(mine(&mut viewer), 0);
    does(&mut viewer, mark(area((90.0, 80.0))));
    assert_eq!(mine(&mut viewer), 1);
}

#[test]
fn every_place_of_a_word_is_one_step_and_a_turned_page_s_are_where_they_stand() {
    let mut viewer = opened();
    let found = places(&viewer, "miller");
    assert_eq!(found.len(), 6);
    // Default user space knows no /Rotate, so the word is at the same place on each page.
    for (first, turned) in found[0].quads[0].iter().zip(found[2].quads[0]) {
        assert!((first - turned).abs() < 0.01, "{found:?}");
    }
    does(
        &mut viewer,
        mark(Marking::Places {
            words: "miller".to_owned(),
            places: found.into(),
        }),
    );
    assert_eq!(mine(&mut viewer), 6);
    assert_eq!(
        newest(&viewer),
        Deed::MarkedOut {
            words: "miller".to_owned(),
            count: 6
        }
    );
    does(&mut viewer, Command::Undo);
    assert_eq!(mine(&mut viewer), 0);
}

/// What is listed is what is marked, however the switches stand (ADR 11511).
#[test]
fn a_place_to_mark_is_a_find_of_the_list() {
    let viewer = opened();
    let reader = viewer.words().expect("a document");
    for (word, whole_words, same_capitals, expected) in [
        ("miller", false, false, 6),
        ("miller", false, true, 0),
        ("mill", false, false, 6),
        ("mill", true, false, 0),
        ("Miller", true, true, 6),
    ] {
        let matching = Matching {
            whole_words,
            same_capitals,
        };
        let count = |of: &dyn Fn(usize) -> usize| (0..reader.page_count()).map(of).sum::<usize>();
        let listed = count(&|page| {
            let words = reader.read(page).expect("a page");
            words.find(word, matching).len()
        });
        let marked = count(&|page| {
            let places = reader.places(page, word, matching);
            places.expect("a page").len()
        });
        assert_eq!(
            (listed, marked),
            (expected, expected),
            "{word} {matching:?}"
        );
    }
}

#[test]
fn more_places_than_are_marked_at_once_are_refused_in_words() {
    let mut viewer = opened();
    let place = places(&viewer, "Ada").remove(0);
    let many = vec![place; MOST_PLACES_AT_ONCE.saturating_add(1)];
    let said = does(
        &mut viewer,
        mark(Marking::Places {
            words: "Ada".to_owned(),
            places: many.into(),
        }),
    );
    assert!(
        matches!(said.as_slice(), [Event::Reported { .. }]),
        "{said:?}"
    );
    assert_eq!(mine(&mut viewer), 0);
}

#[test]
fn discarding_is_one_step_and_leaves_the_file_s_own() {
    let mut viewer = opened();
    for to in [80.0, 120.0] {
        does(
            &mut viewer,
            mark(Marking::Area {
                from: (50.0, 50.0),
                to: (90.0, to),
            }),
        );
    }
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    assert_eq!(
        viewer.marks(ONE),
        Marks {
            mine: 2,
            in_file: true
        }
    );
    does(&mut viewer, Command::Edit(Edit::DiscardRedactions));
    assert_eq!(
        viewer.marks(ONE),
        Marks {
            mine: 0,
            in_file: true
        }
    );
    assert_eq!(newest(&viewer), Deed::MarksDiscarded { count: 2 });
    let said = does(&mut viewer, Command::Edit(Edit::DiscardRedactions));
    assert!(
        matches!(said.as_slice(), [Event::Reported { .. }]),
        "{said:?}"
    );
    does(&mut viewer, Command::Undo);
    assert_eq!(mine(&mut viewer), 2);
}

#[test]
fn words_between_two_points_are_marked_as_a_drag_marks_them() {
    let mut viewer = opened();
    does(
        &mut viewer,
        Command::Select(Selection::Between {
            from: (0.0, 95.0),
            to: (399.0, 95.0),
        }),
    );
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("words are marked");
    };
    assert_eq!(selected.text.trim(), "Ada Miller, Miller");
}
