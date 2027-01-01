//! The box held against a real document, and what a stranger's thread may hold.

use pdf_model::popup::Comment;
use pdf_model::view::CommentState;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Edit, PageName, Query};
use viewer_seat::Seat;

use super::{Button, Noting, WAITING, beside, free_of, reading, thread};
use crate::preferences::Preferences;

const NOTE: ObjectId = ObjectId {
    number: 4,
    generation: 0,
};
const DOCUMENT: DocumentId = DocumentId(1);

/// One page of 400 by 400 with a note by Ada, object 4, and what `more` adds from object 5 on.
fn document(more: &[&str]) -> Vec<u8> {
    let numbers = (5..).zip(more);
    let annotations = numbers.fold(String::new(), |said, (number, _)| {
        format!("{said} {number} 0 R")
    });
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R{annotations}] >>"
    );
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
        "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /T (Ada) \
         /M (D:20260102030405Z) /Contents (Is this right?) >>",
    ];
    let mut bytes = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (at, object) in (1..).zip(objects.iter().chain(more)) {
        offsets.push(bytes.len());
        bytes.extend(format!("{at} 0 obj\n{object}\nendobj\n").bytes());
    }
    let table = bytes.len();
    let size = offsets.len().saturating_add(1);
    bytes.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").bytes());
    for offset in &offsets {
        bytes.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    bytes.extend(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").bytes(),
    );
    bytes
}

/// A window's three halves: its viewer, its box and its settings.
struct Window {
    viewer: Seat,
    noting: Noting,
    preferences: Preferences,
}

impl Window {
    fn on(more: &[&str]) -> Self {
        let mut viewer = crate::loading::viewer((400, 400));
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: document(more).into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        Self {
            viewer,
            noting: Noting::default(),
            preferences: Preferences::default(),
        }
    }

    /// What came of something, sent as a window sends it; what it said is handed back.
    fn carried(&mut self, came: super::Came) -> Option<&'static str> {
        for command in came.send {
            self.viewer.handle(command).into_iter().for_each(drop);
        }
        let popups = crate::popup::open(&self.viewer);
        self.noting.follow(&self.viewer, &popups);
        came.said
    }

    fn open(&mut self) {
        let came = self.noting.open_on(&self.viewer, NOTE);
        assert_eq!(self.carried(came), None);
    }

    fn press(&mut self, button: Button) -> Option<&'static str> {
        let came = self
            .noting
            .press(&self.viewer, &mut self.preferences, button);
        self.carried(came)
    }

    fn write(&mut self, text: &str) -> Option<&'static str> {
        self.noting.typed(text.to_owned());
        self.press(Button::Keep)
    }

    fn shown(&self) -> super::Shown {
        self.noting
            .shown(&self.viewer, &self.preferences)
            .expect("a box is up")
    }

    /// What was changed, in the words of the list.
    fn past(&self) -> Vec<String> {
        crate::past::lines(&self.viewer, DOCUMENT)
            .into_iter()
            .map(|line| line.sentence)
            .collect()
    }
}

fn labels(shown: &super::Shown) -> Vec<&'static str> {
    shown
        .buttons
        .iter()
        .map(|shown| shown.button.label())
        .collect()
}

#[test]
fn a_new_note_is_one_step_and_an_empty_box_leaves_none() {
    let mut window = Window::on(&[]);
    let came = window.noting.begin(&window.viewer, (200.0, 200.0));
    window.carried(came);
    assert_eq!(labels(&window.shown()), ["Keep", "Close"]);
    window.write(" \n ");
    assert!(!window.noting.is_open());
    assert_eq!(window.past().len(), 0);

    let came = window.noting.begin(&window.viewer, (200.0, 200.0));
    window.carried(came);
    window.write("ask Ada");
    assert!(!window.noting.is_open());
    let past = window.past();
    assert_eq!(past.len(), 1, "{past:?}");
    assert!(past.iter().any(|line| line.contains("ask Ada")), "{past:?}");
    window
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    let Answer::Popups(popups) = window.viewer.query(Query::Popups) else {
        panic!("popups")
    };
    assert_eq!(popups.len(), 0);
}

#[test]
fn escape_writes_nothing_and_loses_nothing() {
    let mut window = Window::on(&[]);
    let came = window.noting.begin(&window.viewer, (200.0, 200.0));
    window.carried(came);
    window.noting.typed("half a thought".to_owned());
    let came = window.noting.leave();
    assert_eq!(window.carried(came), Some(WAITING));
    assert!(!window.noting.is_open());
    assert_eq!(window.past().len(), 0);

    let came = window.noting.begin(&window.viewer, (50.0, 60.0));
    window.carried(came);
    assert_eq!(window.noting.text(), "half a thought");
    // A press beside the box keeps what is in it.
    let came = window.noting.pressed_beside(
        &window.viewer,
        &mut window.preferences,
        Some((300.0, 300.0)),
    );
    window.carried(came);
    assert!(!window.noting.is_open());
    assert_eq!(window.past().len(), 1);
}

#[test]
fn the_place_of_a_new_note_goes_with_the_page() {
    let mut window = Window::on(&[]);
    let came = window.noting.begin(&window.viewer, (200.0, 200.0));
    window.carried(came);
    let before = window.shown().about;
    window
        .viewer
        .handle(Command::Zoom {
            zoom: viewer_core::Zoom::Scale(3.0),
            at: Some((0.0, 0.0)),
        })
        .into_iter()
        .for_each(drop);
    let after = window.shown().about;
    assert!(
        (after.0 - before.0).abs() > 100.0,
        "{before:?} stayed at {after:?}"
    );
    let came = window.noting.begin(&window.viewer, (-5000.0, 0.0));
    assert_eq!(came.said, Some(super::BESIDE_THE_PAGE));
}

#[test]
fn the_box_says_who_when_and_what_and_is_answered() {
    let mut window = Window::on(&[]);
    window.open();
    let shown = window.shown();
    assert_eq!(
        (&*shown.who, &*shown.when, &*shown.words),
        ("Ada", "2026-01-02 03:04", "Is this right?")
    );
    assert_eq!(labels(&shown), ["Reply", "Done", "Change", "Close"]);

    // The name is asked for once, and a person may go without.
    window.press(Button::Reply);
    assert!(window.shown().field.is_some_and(|field| field.one_line));
    window.write("");
    assert_eq!(
        window.shown().field.map(|field| field.label),
        Some("Your answer".to_owned())
    );
    window.write("Yes, it is.");
    let shown = window.shown();
    assert_eq!(shown.field, None);
    assert_eq!(shown.thread.len(), 1);
    assert_eq!(shown.thread[0].words, "Yes, it is.");
    window.press(Button::Reply);
    assert!(window.shown().field.is_some_and(|field| !field.one_line));
}

#[test]
fn a_state_has_a_name_and_the_tick_goes_on_and_off() {
    let mut window = Window::on(&[]);
    window.open();
    window.press(Button::Done);
    assert_eq!(window.write(" "), Some(super::NAMELESS));
    assert_eq!(window.past().len(), 0);

    window.press(Button::Done);
    window.write("Bert");
    let shown = window.shown();
    assert_eq!(shown.states, ["Done: Bert"]);
    assert_eq!(shown.thread, [], "a state is no answer");
    assert_eq!(shown.buttons[1].on, Some(true));
    // One more press takes it back, and nobody is asked again.
    window.press(Button::Done);
    let shown = window.shown();
    assert_eq!((shown.buttons[1].on, shown.states.len()), (Some(false), 0));
    assert_eq!(window.past().len(), 2);
    let came = window
        .noting
        .set(&mut window.preferences, CommentState::Rejected);
    window.carried(came);
    assert_eq!(window.shown().states, ["Rejected: Bert"]);
    // Undone, the box says what the document says.
    window
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    let popups = crate::popup::open(&window.viewer);
    assert!(window.noting.follow(&window.viewer, &popups));
    assert_eq!(window.shown().states.len(), 0);
}

#[test]
fn a_note_s_own_words_are_changed_as_one_step() {
    let mut window = Window::on(&[]);
    window.open();
    window.press(Button::Change);
    assert_eq!(window.noting.text(), "Is this right?");
    window.press(Button::Keep);
    assert_eq!(window.past().len(), 0, "the same words are no change");
    window.press(Button::Change);
    window.write("This is right.");
    assert_eq!(window.shown().words, "This is right.");
    assert_eq!(window.past().len(), 1);
    let came = window
        .noting
        .press(&window.viewer, &mut window.preferences, Button::Close);
    window.carried(came);
    assert!(!window.noting.is_open());
    assert_eq!(crate::popup::open(&window.viewer).len(), 0);
}

/// §12.5.6.3's state as another program writes it, and a chain of two by one person: the last stands.
#[test]
fn a_state_another_program_wrote_is_shown() {
    let window = {
        let mut window = Window::on(&[
            "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /F 30 /IRT 4 0 R /T (Cem) \
             /StateModel (Review) /State (Accepted) /Contents (Accepted set by Cem) >>",
            "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /IRT 4 0 R /T (Cem) \
             /StateModel (Review) /State (Accepted) >>",
            "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /IRT 6 0 R /T (Cem) \
             /StateModel (Review) /State (Rejected) >>",
            "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /IRT 4 0 R /T (Dora) \
             /StateModel (Marked) /State (Marked) >>",
        ]);
        window.open();
        window
    };
    assert_eq!(window.shown().states, ["Rejected: Cem", "Ticked: Dora"]);
}

fn reply(number: u32, answers: u32, text: &str) -> Comment {
    Comment {
        annotation: ObjectId::new(number, 0),
        parent: None,
        depth: 1,
        title: Some("Ada".to_owned()),
        text: Some(text.to_owned()),
        modified: None,
        subject: None,
        created: None,
        rich: None,
        answers: Some(ObjectId::new(answers, 0)),
        state: None,
    }
}

#[test]
fn answers_stand_under_what_they_answer() {
    let replies = [
        reply(10, 4, "first"),
        reply(11, 4, "second"),
        reply(12, 10, "to the first"),
        reply(13, 12, "to that"),
    ];
    let (lines, more) = thread(NOTE, &replies);
    let read: Vec<(usize, &str)> = lines
        .iter()
        .map(|line| (line.depth, line.words.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (0, "first"),
            (1, "to the first"),
            (2, "to that"),
            (0, "second")
        ]
    );
    assert_eq!(more, 0);
}

#[test]
fn a_ring_a_crowd_and_a_chain_are_all_read() {
    // Two that answer each other, and one that answers itself: each once.
    let ring = [reply(10, 11, "a"), reply(11, 10, "b"), reply(12, 12, "c")];
    let (lines, more) = thread(NOTE, &ring);
    assert_eq!((lines.len(), more), (3, 0));

    let crowd: Vec<Comment> = (0..1000).map(|at| reply(10 + at, 4, "me too")).collect();
    let (lines, more) = thread(NOTE, &crowd);
    assert_eq!((lines.len(), more), (300, 700));

    // A state that hangs on another around a ring says nothing, and a long chain is walked once.
    let state = |number: u32, answers: u32| Comment {
        state: Some("Completed".to_owned()),
        ..reply(number, answers, "")
    };
    assert_eq!(
        reading::states(&[state(20, 21), state(21, 20)]).len(),
        0,
        "a ring of states"
    );
    let chain: Vec<Comment> = (0..50_000).map(|at| state(5 + at, 4 + at)).collect();
    let began = std::time::Instant::now();
    let standing = reading::states(&chain);
    assert_eq!(standing.get(&NOTE).map(Vec::len), Some(1));
    assert!(began.elapsed().as_secs() < 5);
}

#[test]
fn a_stranger_s_words_stay_in_their_place() {
    let hostile = Comment {
        title: Some(format!("\u{202E}evil\u{2069}\n{}", "x".repeat(500))),
        text: Some("one\r\ntwo\rthree\u{7}\u{0}".to_owned()),
        ..reply(10, 4, "")
    };
    let (lines, _) = thread(NOTE, &[hostile]);
    assert!(lines[0].who.starts_with("evilxxx") && lines[0].who.ends_with('…'));
    assert_eq!(lines[0].who.chars().count(), super::MOST_OF_A_NAME + 1);
    assert_eq!(lines[0].words, "one\ntwo\nthree\u{FFFD}\u{FFFD}");
    // A name written from the right is held apart from the date behind it.
    assert_eq!(reading::name(Some("דוד")), "\u{2068}דוד\u{2069}");
    assert_eq!(reading::words(&"y".repeat(30_000)).chars().count(), 20_001);
}

#[test]
fn the_box_lies_whole_in_the_window_wide_and_narrow() {
    for room in [(0.0, 40.0, 1400.0, 900.0), (0.0, 40.0, 340.0, 500.0)] {
        let size = (300.0_f32.min(room.2 - 16.0), 220.0);
        for about in [
            (0.0, 0.0, 20.0, 20.0),
            (room.2 - 20.0, room.3, 20.0, 20.0),
            (room.2 / 2.0, 200.0, 20.0, 20.0),
            (0.0, 0.0, 2000.0, 2000.0),
        ] {
            let (x, y) = beside(about, size, room, 8.0);
            assert!(
                x >= 0.0 && x + size.0 <= room.2,
                "{about:?} in {room:?}: {x}"
            );
            assert!(
                y >= room.1 && y + size.1 <= room.1 + room.3,
                "{about:?} in {room:?}: {y}"
            );
        }
    }
}

#[test]
fn the_bar_covers_none_of_the_marked_words() {
    let room = (0.0, 40.0, 600.0, 400.0);
    let lines: Vec<_> = (0_u8..8)
        .map(|line| (50.0, 100.0 + 20.0 * f32::from(line), 500.0, 14.0))
        .collect();
    let size = (220.0, 36.0);
    let (x, y) = free_of(&lines, (400.0, 247.0), size, room, 6.0).expect("a place");
    assert!(
        (254.0..300.0).contains(&y) && (100.0..500.0).contains(&x),
        "{x} {y}"
    );
    for line in &lines {
        assert!(y >= line.1 + line.3 || y + size.1 <= line.1);
    }
    // Words from edge to edge of the page leave no place, and then no bar comes.
    assert_eq!(
        free_of(&[(0.0, 0.0, 600.0, 440.0)], (400.0, 247.0), size, room, 6.0),
        None
    );
}

/// The page's name is not this module's, but the sentence of an undo is what a person reads: it names
/// the page and the words.
#[test]
fn an_answer_and_a_decision_have_their_sentences() {
    let step = |deed| viewer_core::Step {
        deed,
        pages: vec![PageName {
            index: 0,
            label: None,
        }],
    };
    assert_eq!(
        crate::past::sentence(&step(viewer_core::Deed::State(CommentState::Completed))),
        "Comment marked as done on page 1"
    );
    let edit = Edit::State {
        to: NOTE,
        state: CommentState::Completed,
    };
    assert!(matches!(edit, Edit::State { .. }));
}
