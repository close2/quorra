//! The list held against real documents, and what a stranger's comments may hold.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pdf_syntax::ObjectId;
use viewer_core::{Command, DocumentId, Edit, PageTarget};
use viewer_seat::Seat;

use super::{Act, Change, CommentList, FLASH, Row, RowId, State, Stepped, walk};

const DOCUMENT: DocumentId = DocumentId(1);

/// A document whose pages hold these annotations, numbered through from 1000 on.
fn document(pages: &[Vec<String>]) -> Vec<u8> {
    let mut objects: Vec<(usize, String)> = Vec::new();
    let mut kids = String::new();
    let mut annotation = 1000_usize;
    for (at, annotations) in pages.iter().enumerate() {
        let page = at.saturating_add(3);
        write!(kids, "{page} 0 R ").expect("a string takes it");
        let mut annots = String::new();
        for one in annotations {
            write!(annots, "{annotation} 0 R ").expect("a string takes it");
            objects.push((annotation, one.clone()));
            annotation = annotation.saturating_add(1);
        }
        objects.push((
            page,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{annots}] >>"),
        ));
    }
    objects.push((1, "<< /Type /Catalog /Pages 2 0 R >>".to_owned()));
    objects.push((
        2,
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
    ));
    let mut bytes = b"%PDF-2.0\n".to_vec();
    let mut table = String::new();
    for (number, object) in &objects {
        writeln!(table, "{number} 1\n{:010} 00000 n ", bytes.len()).expect("a string takes it");
        bytes.extend(format!("{number} 0 obj\n{object}\nendobj\n").bytes());
    }
    let start = bytes.len();
    bytes.extend(
        format!(
            "xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size 200000 /Root 1 0 R >>\n\
             startxref\n{start}\n%%EOF\n"
        )
        .bytes(),
    );
    bytes
}

/// A note `down` points below the top of its page.
fn note(down: usize, entries: &str) -> String {
    let top = 380_usize.saturating_sub(down);
    format!(
        "<< /Type /Annot /Subtype /Text /Rect [100 {} 120 {top}] {entries} >>",
        top.saturating_sub(20)
    )
}

fn nth(at: u32) -> ObjectId {
    ObjectId {
        number: 1000_u32.saturating_add(at),
        generation: 0,
    }
}

struct Window {
    viewer: Seat,
    list: CommentList,
    /// What a window's own list would hold, moved by the changes alone.
    mirror: usize,
}

impl Window {
    fn on(pages: &[Vec<String>]) -> Self {
        let mut viewer = crate::loading::viewer((400, 400));
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: document(pages).into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        assert!(viewer.comments().is_some(), "it opened");
        Self {
            viewer,
            list: CommentList::default(),
            mirror: 0,
        }
    }

    fn look(&mut self) {
        self.list.attend(&self.viewer, DOCUMENT);
        for Change { removed, added, .. } in self.list.take_changes() {
            self.mirror = self.mirror.saturating_sub(removed).saturating_add(added);
        }
        assert_eq!(self.mirror, self.list.rows().len());
    }

    /// Looks until nothing is read any more.
    fn read(&mut self) {
        let began = Instant::now();
        self.look();
        while self.list.walk.is_some() {
            assert!(
                began.elapsed() < Duration::from_secs(60),
                "it comes to an end"
            );
            std::thread::sleep(Duration::from_millis(1));
            self.look();
        }
    }

    fn does(&mut self, command: Command) {
        self.viewer.handle(command).into_iter().for_each(drop);
    }

    /// What the page is newly told to draw pale.
    fn pales(&mut self) -> Option<Vec<ObjectId>> {
        match self.list.paling()? {
            Command::DrawPale(pale) => Some(pale),
            other => panic!("{other:?}"),
        }
    }

    fn words(&self) -> Vec<String> {
        (0..self.list.rows().len())
            .filter_map(|at| match self.list.row(&self.viewer, at)? {
                Row::Heading(page) => Some(page),
                Row::Comment(entry) => Some(entry.words.clone()),
            })
            .collect()
    }
}

fn three_pages() -> Vec<Vec<String>> {
    vec![
        vec![
            note(0, "/T (Ada Lovelace) /Contents (first)"),
            note(50, "/T (Bob) /Contents (second)"),
        ],
        Vec::new(),
        vec![note(0, "/T (Ada Lovelace) /Contents (third)")],
    ]
}

#[test]
fn the_rows_are_by_page_and_a_page_without_comments_has_none() {
    let mut window = Window::on(&three_pages());
    window.read();
    let words = window.words();
    assert_eq!(words.len(), 5, "{words:?}");
    assert_eq!(words.first().map(String::as_str), Some("Page 1"));
    assert_eq!(
        words.get(1..3),
        Some(&["first".to_owned(), "second".to_owned()][..])
    );
    assert_eq!(words.last().map(String::as_str), Some("third"));
    assert_eq!(window.list.status(), "3 comments");
    assert_eq!(window.list.is_empty(), Some(false));
}

#[test]
fn a_document_without_comments_says_so() {
    let mut window = Window::on(&[Vec::new()]);
    assert_eq!(window.list.is_empty(), None, "nobody has looked yet");
    window.read();
    assert_eq!(window.list.is_empty(), Some(true));
    assert_eq!(window.list.status(), "No comments in this document.");
}

#[test]
fn the_page_in_view_is_read_first_and_then_what_follows_it() {
    let unread: BTreeSet<usize> = [0, 1, 5, 9].into();
    assert_eq!(walk::next(&unread, 4), Some(5));
    assert_eq!(walk::next(&unread, 10), Some(9));
    assert_eq!(walk::next(&BTreeSet::new(), 0), None);
}

#[test]
fn left_and_come_back_to_it_goes_on_and_reads_nothing_twice() {
    let pages: Vec<Vec<String>> = (0..200)
        .map(|at| vec![note(0, &format!("/Contents (page {at})"))])
        .collect();
    let mut window = Window::on(&pages);
    window.look();
    window.list.leave();
    assert!(!window.list.wants_a_look());
    window.read();
    assert_eq!(window.list.rows().len(), 400);
    assert_eq!(window.list.held, 200);
}

#[test]
fn it_follows_the_page_until_it_is_pinned() {
    let mut window = Window::on(&three_pages());
    window.read();
    assert_eq!(window.list.take_top(), Some(0));
    window.does(Command::GoTo(PageTarget::Index(2)));
    window.look();
    assert_eq!(window.list.take_top(), Some(3));
    window.list.pin(true);
    window.does(Command::GoTo(PageTarget::Index(0)));
    window.look();
    assert_eq!(window.list.take_top(), None);
    window.list.pin(false);
    assert_eq!(window.list.take_top(), Some(0));
}

#[test]
fn a_row_chosen_is_gone_to_ringed_once_and_the_list_stays() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.take_top();
    let goes = window.list.choose(&[4], Some(4)).expect("it is another");
    assert!(
        matches!(goes, Command::ShowComment { annotation, page: 2 } if annotation == nth(2)),
        "{goes:?}"
    );
    window.does(goes);
    window.look();
    assert_eq!(window.list.take_top(), None, "it does not run after itself");
    assert!(window.list.ring(&window.viewer).is_some());
    std::thread::sleep(FLASH);
    window.look();
    assert_eq!(window.list.ring(&window.viewer), None);
    assert!(!window.list.wants_a_look());
    assert!(
        window.list.choose(&[4], Some(4)).is_none(),
        "it is there already"
    );
}

#[test]
fn an_edit_reads_its_page_again_and_the_tick_is_seen() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.choose(&[1], Some(1));
    let came = window.list.act(&window.viewer, "Eve", Act::Done);
    window.does(Command::Author(Some("Eve".to_owned())));
    for command in came.send {
        window.does(command);
    }
    window.look();
    assert_eq!(
        window.list.rows().len(),
        5,
        "nothing goes while it is read again"
    );
    window.read();
    let entry = window.list.entry(1).expect("a comment");
    assert!(entry.is_done_by("Eve") && !entry.open, "{entry:?}");
    assert_eq!(window.list.chosen(), 1);
    window.list.seek("is:open");
    assert_eq!(window.words().len(), 4);
    assert_eq!(window.list.chosen(), 0, "what is not seen is not acted on");
}

#[test]
fn a_search_takes_names_kinds_and_words_together() {
    let mut window = Window::on(&three_pages());
    window.read();
    for (text, finds) in [
        ("SECOND", 1),
        ("by:ada", 2),
        ("by:\"Ada Lovelace\" third", 1),
        ("kind:note", 3),
        ("kind:highlight", 0),
        ("by:", 3),
        ("first second", 0),
    ] {
        window.list.seek(text);
        window.look();
        let found = window
            .list
            .rows()
            .iter()
            .filter(|row| matches!(row, RowId::Comment(..)))
            .count();
        assert_eq!(found, finds, "{text}");
    }
    window.list.seek("fi by:a");
    let offered = window.list.offers();
    assert_eq!(offered.len(), 1, "{offered:?}");
    let offer = offered.first().expect("one");
    assert_eq!(offer.text, "fi by:\"Ada Lovelace\" ");
    window.list.seek("");
    assert_eq!(
        window.list.offers().len(),
        5,
        "two states, two names, one kind"
    );
}

#[test]
fn what_is_left_out_is_pale_on_a_tick_and_no_longer_without_it() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.seek("by:bob");
    assert_eq!(window.pales(), None);
    window.list.pale(true);
    assert_eq!(window.pales(), Some(vec![nth(0), nth(2)]));
    assert_eq!(window.pales(), None, "said once");
    window.list.pale(false);
    assert_eq!(window.pales(), Some(Vec::new()));
}

#[test]
fn several_are_done_in_one_edit_and_one_by_its_own() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.press(1, false, false);
    window.list.press(4, true, false);
    assert_eq!(window.list.chosen(), 3);
    let came = window.list.act(&window.viewer, "Eve", Act::Done);
    assert!(
        matches!(came.send.as_slice(), [Command::Edit(Edit::Comments { annotations, .. })]
            if annotations.len() == 3),
        "{came:?}"
    );
    window.list.press(2, false, true);
    assert_eq!(window.list.chosen(), 2, "Ctrl lets one go");
    window.list.press(1, false, false);
    let came = window.list.act(&window.viewer, "Eve", Act::Delete);
    assert!(
        matches!(came.send.as_slice(), [Command::Edit(Edit::Delete { annotation })]
            if *annotation == nth(0)),
        "{came:?}"
    );
    assert_eq!(
        window.list.current(),
        Some(2),
        "the next is where one goes on"
    );
}

#[test]
fn without_a_name_the_box_asks_for_it() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.press(1, false, false);
    let came = window.list.act(&window.viewer, "", Act::Done);
    assert!(came.send.is_empty());
    assert!(
        matches!(came.for_a_name, Some((at, Edit::State { to, .. })) if at == nth(0) && to == at),
        "{came:?}"
    );
}

/// The name asked for in one box is for all that were chosen, and what waited is not done for a person who
/// gives none.
#[test]
fn what_waits_for_a_name_is_done_to_every_one_that_was_chosen() {
    let mut window = Window::on(&three_pages());
    window.read();
    window.list.press(1, false, false);
    window.list.press(4, true, false);
    for name in ["", "Eve"] {
        let came = window
            .list
            .act(&window.viewer, "", Act::Decide(State::Accept));
        let (comment, deed) = came.for_a_name.expect("it waits for a name");
        let mut preferences = crate::Preferences::default();
        let mut noting = crate::noting::Noting::default();
        for command in noting.open_on(&window.viewer, comment).send {
            window.does(command);
        }
        noting.follow(&window.viewer, &crate::popup::open(&window.viewer));
        assert!(noting.ask_for_a_name(deed).send.is_empty());
        noting.typed(name.to_owned());
        let came = noting.keep(&window.viewer, &mut preferences);
        for command in came.send {
            window.does(command);
        }
        for command in noting.leave().send {
            window.does(command);
        }
        window.look();
        window.read();
        let accepted = (0..window.list.rows().len())
            .filter_map(|at| window.list.entry(at))
            .filter(|entry| entry.states.iter().any(|state| state.contains("Accepted")))
            .count();
        assert_eq!(accepted, if name.is_empty() { 0 } else { 3 }, "{name}");
    }
}

#[test]
fn a_strangers_words_stay_in_their_row() {
    let long = "x".repeat(5000);
    let mut window = Window::on(&[vec![
        note(
            0,
            "/T <FEFF202E0041000700640061> /M (yesterday) /Contents (a\\007b\\rc)",
        ),
        note(30, &format!("/T ({long}) /Contents ({long})")),
        note(60, "/T <FEFF05D005D105D2> /Contents <FEFF05D005D1>"),
        note(90, ""),
    ]]);
    window.read();
    let entry = |at: usize| window.list.entry(at).expect("a comment");
    assert!(
        !entry(1).head.contains(['\u{202E}', '\u{7}']),
        "{:?}",
        entry(1)
    );
    assert_eq!(entry(1).words, "a\u{FFFD}b\nc");
    assert!(entry(2).head.chars().count() <= 61);
    assert!(entry(2).words.chars().count() <= 601);
    assert!(
        entry(3).head.starts_with("\u{200e}\u{2068}"),
        "a name is held apart, and the line still runs from the left"
    );
    assert_eq!(
        entry(4).head,
        "Note",
        "nobody signed it: it says what it is"
    );
    assert_eq!(entry(4).spoken, "Note");
}

#[test]
fn a_thousand_answers_and_a_ring_of_them_are_counted() {
    let mut annotations = vec![note(0, "/T (Ada) /Contents (question)")];
    annotations
        .extend((0..1000).map(|at| note(0, &format!("/IRT 1000 0 R /Contents (answer {at})"))));
    let mut window = Window::on(&[annotations]);
    window.read();
    let entry = window.list.entry(1).expect("a comment");
    assert_eq!(entry.answers.len().saturating_add(entry.more), 1000);
    assert!(entry.answers_text().ends_with("more, in its box"));
    assert!(entry.spoken.ends_with("1000 answers"), "{}", entry.spoken);
}

#[test]
fn a_step_goes_from_comment_to_comment_over_the_headings() {
    let mut window = Window::on(&three_pages());
    window.read();
    assert_eq!(
        window.list.stepped(1),
        Some(1),
        "the first of the page in view"
    );
    window.list.press(2, false, false);
    assert_eq!(window.list.stepped(1), Some(4));
    window.list.press(4, false, false);
    assert_eq!(window.list.stepped(1), Some(4), "it ends there");
    assert_eq!(window.list.stepped(-9), Some(1));
}

/// *Next Comment* goes from the page in view to the next comment and on from there, over pages without one,
/// waits for what is not read, and says where there is none (ADR 11489).
#[test]
fn the_next_comment_is_gone_to_from_where_the_person_is() {
    let page = |notes: &[String]| notes.to_vec();
    let mut window = Window::on(&[
        page(&[note(0, "/Contents (one)")]),
        page(&[]),
        page(&[note(0, "/Contents (two)")]),
    ]);
    window.list.step(true);
    assert!(
        window.list.take_step().is_none(),
        "nothing is read, so it waits"
    );
    let went = |window: &mut Window, onward: bool| {
        window.list.step(onward);
        window.read();
        match window.list.take_step() {
            Some(Stepped::To(command)) => {
                let Command::ShowComment { page, .. } = command else {
                    panic!("{command:?}");
                };
                let row = window.list.current();
                assert!(row.is_some() && window.list.take_top() == row);
                window.does(command);
                window.look();
                Ok(page)
            }
            Some(Stepped::Nowhere(said)) => Err(said),
            None => panic!("everything is read"),
        }
    };
    assert_eq!(went(&mut window, true), Ok(0));
    assert_eq!(went(&mut window, true), Ok(2));
    assert_eq!(
        went(&mut window, true),
        Err("There is no comment after this one.")
    );
    assert_eq!(went(&mut window, false), Ok(0));
    window.does(Command::GoTo(PageTarget::Index(1)));
    window.look();
    assert_eq!(went(&mut window, true), Ok(2), "from the page in view");

    let mut none = Window::on(&[page(&[])]);
    assert_eq!(went(&mut none, true), Err(crate::panel::NO_COMMENTS));
}

/// ISO 32000-2 §12.5.6.23's annotation marks content "intended to be removed", which is nothing anybody
/// answers (ADR 11413).
#[test]
fn a_place_to_be_blacked_out_is_named_as_one_and_is_no_comment() {
    let mark = "<< /Type /Annot /Subtype /Redact /Rect [10 10 60 30] /C [1 0 0] >>";
    let mut window = Window::on(&[vec![note(0, "/T (Ada) /Contents (a)"), mark.to_owned()]]);
    window
        .viewer
        .handle(Command::Edit(Edit::Redact {
            at: viewer_core::Marking::Area {
                from: (100.0, 100.0),
                to: (200.0, 200.0),
            },
            fill: pdf_model::view::MarkFill::Black,
        }))
        .into_iter()
        .for_each(drop);
    window.read();
    let entries: Vec<_> = (0..window.list.rows().len())
        .filter_map(|at| window.list.entry(at).map(|entry| (at, entry.clone())))
        .collect();
    let marks: Vec<_> = entries
        .iter()
        .filter(|(_, entry)| entry.to_black_out)
        .collect();
    let heads: BTreeSet<_> = marks.iter().map(|(_, entry)| entry.head.as_str()).collect();
    assert!(
        heads.contains("Black-out mark, in this file already"),
        "{heads:?}"
    );
    assert!(
        heads.iter().any(|head| !head.contains("already")),
        "{heads:?}"
    );
    assert!(marks.iter().all(|(_, entry)| entry.colour.is_none()));

    // Nor does *Next Comment* stop at one.
    window.list.step(true);
    window.read();
    let Some(Stepped::To(command)) = window.list.take_step() else {
        panic!("the note is gone to");
    };
    let gone_to = window.list.current().and_then(|at| window.list.entry(at));
    assert!(gone_to.is_some_and(|entry| !entry.to_black_out));
    window.does(command);
    window.look();
    window.list.step(true);
    window.read();
    assert!(matches!(
        window.list.take_step(),
        Some(Stepped::Nowhere("There is no comment after this one."))
    ));

    let found = |window: &Window| {
        (0..window.list.rows().len())
            .filter(|at| window.list.entry(*at).is_some())
            .count()
    };
    let at = marks.first().expect("a mark").0;
    window.list.press(at, false, false);
    let acts = window.list.acts(&window.viewer, "Ada");
    assert_eq!(
        acts.iter().map(|shown| shown.act).collect::<Vec<_>>(),
        [Act::Delete]
    );
    let came = window.list.act(&window.viewer, "Ada", Act::Done);
    assert!(came.send.is_empty() && came.said.is_some());

    window.list.seek("is:open");
    assert_eq!(found(&window), 1, "the note alone");
    assert_eq!(window.list.status(), "1 of 1 comment and 2 black-out marks");
    window.list.seek("kind:black");
    assert_eq!(found(&window), 2);
}
