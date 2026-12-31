//! What a window remembers of the marks, against a document of three pages.

use std::fmt::Write as _;
use std::time::Duration;

use pdf_model::view::MarkFill;
use viewer_core::{Command, DocumentId, Edit, Event, Marking, Matching, Viewer};

use super::{BlackOut, Here, the_word};
use crate::clean::CopyTo;
use crate::message_line::{Messages, Subject, about};

const ONE: DocumentId = DocumentId(1);

/// The place of a copy somebody asked for.
fn place() -> CopyTo {
    CopyTo {
        document: ONE,
        place: "/a/copy.pdf".into(),
        copying: None,
    }
}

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

/// A viewer with the document open, and what a window keeps beside it.
fn opened() -> (Viewer, Messages, BlackOut) {
    let mut viewer = crate::loading::viewer((400, 400));
    does(
        &mut viewer,
        Command::Open {
            id: ONE,
            bytes: file().into(),
            password: None,
            fragment: None,
        },
    );
    let mut messages = Messages::default();
    messages.page_seen(ONE);
    (viewer, messages, BlackOut::default())
}

fn here<'a>(viewer: &'a mut Viewer, messages: &'a mut Messages) -> Here<'a> {
    Here {
        viewer,
        messages,
        document: ONE,
        name: "letter.pdf",
    }
}

/// An area of page one marked.
fn an_area(left: f32) -> Command {
    Command::Edit(Edit::Redact {
        at: Marking::Area {
            from: (left, 100.0),
            to: (left + 40.0, 140.0),
        },
        fill: MarkFill::Black,
    })
}

/// What the lines say, newest first.
fn said(messages: &Messages) -> Vec<String> {
    messages
        .all(ONE)
        .iter()
        .map(|message| message.saying.sentence.clone())
        .collect()
}

/// The search looked at until it is through.
fn looked(black_out: &mut BlackOut, viewer: &mut Viewer, messages: &mut Messages) {
    for _ in 0..500 {
        if !black_out.is_looking() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
        black_out.look(&mut here(viewer, messages));
    }
    panic!("three pages are read in five seconds");
}

#[test]
fn the_line_stands_while_there_are_marks_and_counts_them() {
    let (mut viewer, mut messages, mut black_out) = opened();
    does(&mut viewer, Command::GoTo(viewer_core::PageTarget::Last));
    black_out.attend(&mut here(&mut viewer, &mut messages));
    let in_the_file = said(&messages);
    assert!(
        in_the_file
            .iter()
            .any(|line| line.contains("This file has places")),
        "the file's own mark is told apart: {in_the_file:?}"
    );

    does(&mut viewer, an_area(100.0));
    does(&mut viewer, an_area(200.0));
    black_out.attend(&mut here(&mut viewer, &mut messages));
    assert_eq!(black_out.marks().mine, 2);
    let lines = said(&messages);
    assert_eq!(lines.len(), 1, "one line, brought up to date: {lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("2 places") && line.contains("Nothing is removed yet")),
        "{lines:?}"
    );

    does(&mut viewer, Command::Edit(Edit::DiscardRedactions));
    black_out.attend(&mut here(&mut viewer, &mut messages));
    assert_eq!(black_out.marks().mine, 0);
}

#[test]
fn a_save_asks_once_for_the_marks_there_are() {
    let (mut viewer, mut messages, mut black_out) = opened();
    does(&mut viewer, an_area(100.0));
    let mut copy = Some(place());
    assert!(black_out.holds_a_save(&mut here(&mut viewer, &mut messages), &mut copy));
    assert_eq!(copy, None, "the copy's place waits with the question");
    assert!(!black_out.save_answered(&mut here(&mut viewer, &mut messages), &mut copy, false));
    assert_eq!(copy, None);

    copy = Some(place());
    assert!(black_out.holds_a_save(&mut here(&mut viewer, &mut messages), &mut copy));
    assert!(black_out.save_answered(&mut here(&mut viewer, &mut messages), &mut copy, true));
    assert_eq!(copy, Some(place()));
    assert!(!black_out.holds_a_save(&mut here(&mut viewer, &mut messages), &mut copy));

    does(&mut viewer, an_area(200.0));
    assert!(
        black_out.holds_a_save(&mut here(&mut viewer, &mut messages), &mut copy),
        "other marks are another question"
    );
}

#[test]
fn every_place_is_a_number_first_and_one_step_after() {
    let (mut viewer, mut messages, mut black_out) = opened();
    let before = viewer.marks(ONE).mine;
    black_out.look_for(&mut here(&mut viewer, &mut messages), "Miller");
    looked(&mut black_out, &mut viewer, &mut messages);
    let lines = said(&messages);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("6 places") && line.contains("3 pages")),
        "{lines:?}"
    );
    assert_eq!(
        viewer.marks(ONE).mine,
        before,
        "nothing is marked by looking"
    );

    let marks = black_out
        .found_answered(&mut here(&mut viewer, &mut messages), MarkFill::Black, true)
        .expect("the marks");
    does(&mut viewer, marks);
    assert_eq!(viewer.marks(ONE).mine, 6);
    does(&mut viewer, Command::Undo);
    assert_eq!(viewer.marks(ONE).mine, 0);
}

/// The find bar's switches count for the marking too, and the line says that they did.
#[test]
fn the_switches_of_the_find_bar_count_here_too() {
    let (mut viewer, mut messages, mut black_out) = opened();
    let whole = Matching {
        whole_words: true,
        same_capitals: false,
    };
    viewer.match_as(whole);
    let mut look = |word: &str, line: &str| {
        black_out.look_for(&mut here(&mut viewer, &mut messages), word);
        looked(&mut black_out, &mut viewer, &mut messages);
        let lines = said(&messages);
        assert!(lines.iter().any(|said| said.contains(line)), "{lines:?}");
    };
    look("Mill", "\"Mill\" as a whole word stands nowhere");
    look("miller", "\"miller\" as a whole word stands in 6 places");
    // What was counted is what is looked for again, whatever the switches are by then.
    does(&mut viewer, an_area(100.0));
    viewer.match_as(Matching::default());
    let marks =
        black_out.found_answered(&mut here(&mut viewer, &mut messages), MarkFill::Black, true);
    assert!(marks.is_none());
    looked(&mut black_out, &mut viewer, &mut messages);
    let lines = said(&messages);
    assert!(
        lines
            .iter()
            .any(|said| said.contains("as a whole word stands in 6")),
        "{lines:?}"
    );
}

#[test]
fn what_was_found_before_an_edit_is_looked_for_again() {
    let (mut viewer, mut messages, mut black_out) = opened();
    black_out.look_for(&mut here(&mut viewer, &mut messages), "Miller");
    looked(&mut black_out, &mut viewer, &mut messages);
    does(&mut viewer, an_area(100.0));
    let marks =
        black_out.found_answered(&mut here(&mut viewer, &mut messages), MarkFill::Black, true);
    assert!(marks.is_none());
    assert!(black_out.is_looking());
}

#[test]
fn a_word_that_stands_nowhere_is_said_and_marks_nothing() {
    let (mut viewer, mut messages, mut black_out) = opened();
    black_out.look_for(&mut here(&mut viewer, &mut messages), "Nobody");
    looked(&mut black_out, &mut viewer, &mut messages);
    assert_eq!(messages.all(ONE).len(), 1);
    let marks =
        black_out.found_answered(&mut here(&mut viewer, &mut messages), MarkFill::Black, true);
    assert!(marks.is_none());
}

#[test]
fn the_word_is_what_find_was_last_given_where_nothing_is_marked() {
    let (viewer, _, _) = opened();
    assert_eq!(
        the_word(&viewer, " Ada \n Miller ").as_deref(),
        Some("Ada Miller")
    );
    assert_eq!(the_word(&viewer, "  "), None);
}

#[test]
fn a_button_that_can_do_nothing_has_its_reason_in_a_line() {
    let saying = about::why_not(super::NOTHING_MARKED);
    assert_eq!(saying.sentence, super::NOTHING_MARKED);
}

/// The reason is in front, whatever stands, and goes by itself; what stood is in front again.
#[test]
fn the_reason_comes_in_front_and_goes() {
    let (mut viewer, mut messages, mut black_out) = opened();
    does(&mut viewer, an_area(100.0));
    black_out.attend(&mut here(&mut viewer, &mut messages));
    messages.raise(
        Some(ONE),
        "letter.pdf",
        about::why_not(super::NOTHING_MARKED),
    );
    let front = |messages: &Messages| {
        messages
            .front(ONE)
            .map(|front| front.message.saying.subject)
    };
    assert_eq!(front(&messages), Some(Subject::NotYet));
    let now = std::time::Instant::now();
    let _ = messages.look(ONE, now);
    let _ = messages.look(ONE, now + Duration::from_secs(600));
    assert_eq!(front(&messages), Some(Subject::Marks));
}

/// Why nothing could be taken out stands before the line that says that places are marked: it answers what
/// the person has just asked for.
#[test]
fn what_could_not_be_taken_out_stands_first() {
    let (mut viewer, mut messages, mut black_out) = opened();
    does(&mut viewer, an_area(100.0));
    black_out.attend(&mut here(&mut viewer, &mut messages));
    let account = pdf_transform::redact::Account {
        kept: vec![(1, pdf_transform::redact::Obstacle::Letters)],
        ..Default::default()
    };
    let saying = crate::message_line::taken_out::not_done(&account);
    messages.raise(Some(ONE), "letter.pdf", saying);
    let front = messages
        .front(ONE)
        .map(|front| front.message.saying.subject);
    assert_eq!(front, Some(Subject::CleanCopy));
}
