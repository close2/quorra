//! What a list of a document's comments is given, page by page, and what is done to several at once
//! (ISO 32000-2 §12.5.6.2, §12.5.6.3, §12.5.6.10; ADRs 11378 to 11380).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_model::view::{CommentState, Markup};
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, CommentDeed, CommentOnPage, CommentsOfPage, CommentsReader, DocumentId, Edit,
    Event, MOST_COMMENTS_AT_ONCE, PageTarget, PageWork, Query, Thing, Viewer, WhichPages,
};

/// The number of the first annotation of [`file`].
const FIRST: u32 = 7;

/// The annotation `at` places after the first.
fn nth(at: u32) -> ObjectId {
    ObjectId {
        number: FIRST.saturating_add(at),
        generation: 0,
    }
}

/// Two pages that say "marked words", the annotations all on the first; `{n}` in one is the number of
/// the annotation `n` places after the first.
fn file(annotations: &[String]) -> Vec<u8> {
    let content = "BT /F1 24 Tf 100 300 Td (marked words) Tj ET";
    let mut annots = String::new();
    for at in 0..annotations.len() {
        let number = usize::try_from(FIRST).expect("small").saturating_add(at);
        write!(annots, "{number} 0 R ").expect("a string takes it");
    }
    let page = |annots: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 6 0 R /Resources << \
             /Font << /F1 5 0 R >> >> /Annots [{annots}] >>"
        )
    };
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page(&annots),
        page(""),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    objects.extend(annotations.iter().cloned());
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
    let size = objects.len().saturating_add(1);
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        },
    );
    does(&mut viewer, Command::Author(Some("a reader".to_owned())));
    viewer
}

fn reader(viewer: &Viewer) -> CommentsReader {
    viewer.comments().expect("a document is open")
}

fn first_page(viewer: &Viewer) -> CommentsOfPage {
    reader(viewer).read(0).expect("page one")
}

fn of(annotations: &[String]) -> Vec<CommentOnPage> {
    first_page(&opened(file(annotations))).comments
}

/// A text note `at` high with these further entries.
fn note(at: u32, entries: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Text /Rect [20 {at} 40 {}] {entries} >>",
        at.saturating_add(20)
    )
}

/// A highlight over "marked words".
fn highlight(entries: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Highlight /Rect [95 290 260 330] /QuadPoints [95 330 260 330 95 \
         290 260 290] {entries} >>"
    )
}

fn answer(to: u32, entries: &str) -> String {
    note(0, &format!("/IRT {} 0 R {entries}", nth(to).number))
}

fn done(viewer: &mut Viewer, annotations: Vec<ObjectId>, deed: CommentDeed) -> Vec<Event> {
    does(viewer, Command::Edit(Edit::Comments { annotations, deed }))
}

fn saved(viewer: &mut Viewer) -> Vec<u8> {
    does(viewer, Command::Save)
        .into_iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        })
        .expect("a save writes")
}

#[test]
fn a_page_is_read_from_the_top_down() {
    let read = of(&[note(20, "/Contents (low)"), note(200, "/Contents (high)")]);
    let words: Vec<_> = read.iter().map(|one| one.text.as_deref()).collect();
    assert_eq!(words, [Some("high"), Some("low")]);
}

#[test]
fn a_highlight_without_a_comment_has_the_words_it_marks() {
    let read = of(&[highlight("/C [1 0.9 0.2]")]);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].kind, Thing::Marked(Markup::Highlight));
    assert_eq!(read[0].text, None);
    assert_eq!(
        read[0].marked.as_deref().map(str::trim),
        Some("marked words")
    );
}

#[test]
fn a_shape_that_says_nothing_is_there_with_its_kind() {
    let read = of(&["<< /Type /Annot /Subtype /Square /Rect [20 20 90 90] >>".to_owned()]);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].kind, Thing::Drawing);
    assert_eq!((&read[0].text, &read[0].marked), (&None, &None));
}

/// §12.5.3, Table 167: bit 2 is `Hidden` and bit 6 `NoView`; neither is seen, so neither is listed.
#[test]
fn what_is_hidden_is_not_listed() {
    let read = of(&[
        note(300, "/F 2 /Contents (hidden)"),
        note(200, "/F 32 /Contents (not to be viewed)"),
        note(100, "/F 4 /Contents (seen)"),
    ]);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].text.as_deref(), Some("seen"));
}

/// §12.5.6.3's state is an annotation of its own, which writers hide: what it states is of the comment
/// a person sees. An answer that is hidden and says words is not seen.
#[test]
fn a_hidden_state_counts_and_a_hidden_answer_does_not() {
    let read = of(&[
        note(100, "/Contents (asked)"),
        answer(0, "/F 2 /State (Completed) /StateModel (Review) /T (them)"),
        answer(0, "/F 2 /Contents (not for you)"),
        answer(0, "/F 4 /Contents (yes)"),
    ]);
    assert_eq!(read.len(), 1);
    let states: Vec<_> = read[0]
        .replies
        .iter()
        .filter_map(|reply| reply.state.as_deref())
        .collect();
    assert_eq!(states, ["Completed"]);
    let words: Vec<_> = read[0]
        .replies
        .iter()
        .filter_map(|reply| reply.text.as_deref())
        .collect();
    assert_eq!(words, ["yes"]);
}

#[test]
fn a_thousand_answers_stand_under_what_they_answer() {
    let mut annotations = vec![note(100, "/Contents (asked)")];
    annotations.extend((0..1000).map(|_| answer(0, "/F 4 /Contents (and then)")));
    let read = of(&annotations);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].replies.len(), 1000);
}

/// Each answers the one before it: a thread is followed only so deep, and what lies deeper is listed as
/// comments of its own rather than lost.
#[test]
fn of_a_thousand_answers_in_a_row_none_is_lost() {
    let mut annotations = vec![note(100, "/Contents (asked)")];
    annotations.extend((0..1000).map(|at| answer(at, "/F 4 /Contents (and then)")));
    let read = of(&annotations);
    let answers: usize = read.iter().map(|one| one.replies.len()).sum();
    assert_ne!(read[0].replies.len(), 0);
    assert_eq!(read.len().saturating_add(answers), 1001);
}

#[test]
fn answers_in_a_ring_are_read_and_come_to_an_end() {
    let read = of(&[
        answer(1, "/F 4 /Contents (one)"),
        answer(0, "/F 4 /Contents (two)"),
        note(100, "/F 4 /Contents (beside them)"),
    ]);
    assert!(
        read.iter()
            .any(|one| one.text.as_deref() == Some("beside them"))
    );
    assert!(read.len() <= 3);
}

#[test]
fn an_answer_to_nothing_is_a_comment_itself() {
    let read = of(&[answer(900, "/F 4 /Contents (to whom)")]);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].text.as_deref(), Some("to whom"));
}

#[test]
fn a_reading_that_is_stopped_gives_nothing() {
    let viewer = opened(file(&[note(100, "/Contents (asked)")]));
    let reader = reader(&viewer);
    assert_eq!(reader.page_count(), 2);
    assert!(reader.read(1).is_some_and(|page| page.comments.is_empty()));
    assert!(reader.read(2).is_none());
    reader.stop().cancel();
    assert!(reader.read(0).is_none());
}

#[test]
fn an_edit_moves_its_own_page_alone() {
    let mut viewer = opened(file(&[note(100, "/F 4 /Contents (asked)")]));
    let before = reader(&viewer);
    let pages: Vec<_> = (0..2).filter_map(|page| before.read(page)).collect();
    let moved = |viewer: &Viewer| -> Vec<bool> {
        let now = reader(viewer);
        pages
            .iter()
            .map(|page| now.has_moved(&before, page))
            .collect()
    };
    assert_eq!(moved(&viewer), [false, false]);
    done(
        &mut viewer,
        vec![nth(0)],
        CommentDeed::State(CommentState::Completed),
    );
    assert_eq!(moved(&viewer), [true, false]);
}

/// Two pages that change places take their comments with them, though there are as many pages as before.
#[test]
fn a_page_that_moved_is_read_where_it_went() {
    let mut viewer = opened(file(&[note(100, "/F 4 /Contents (asked)")]));
    let before = reader(&viewer);
    let pages: Vec<_> = (0..2).filter_map(|page| before.read(page)).collect();
    does(
        &mut viewer,
        Command::Edit(Edit::Pages {
            which: WhichPages::These(vec![0]),
            work: PageWork::Down,
        }),
    );
    let now = reader(&viewer);
    assert!(pages.iter().all(|page| now.has_moved(&before, page)));
    let many: Vec<_> = (0..2)
        .filter_map(|page| now.read(page))
        .map(|page| page.comments.len())
        .collect();
    assert_eq!(many, [0, 1]);
}

#[test]
fn several_are_done_in_one_step_and_undone_in_one() {
    let mut viewer = opened(file(&[
        note(100, "/F 4 /Contents (one)"),
        note(200, "/F 4 /Contents (two)"),
        note(300, "/F 4 /Contents (three)"),
    ]));
    let states = |viewer: &Viewer| {
        first_page(viewer)
            .comments
            .iter()
            .filter(|one| one.replies.iter().any(|reply| reply.state.is_some()))
            .count()
    };
    done(
        &mut viewer,
        vec![nth(0), nth(2)],
        CommentDeed::State(CommentState::Completed),
    );
    assert_eq!(states(&viewer), 2);
    does(&mut viewer, Command::Undo);
    assert_eq!(states(&viewer), 0);
    done(&mut viewer, vec![nth(0), nth(1)], CommentDeed::Delete);
    assert_eq!(first_page(&viewer).comments.len(), 1);
    does(&mut viewer, Command::Undo);
    assert_eq!(first_page(&viewer).comments.len(), 3);
}

#[test]
fn a_colour_is_given_saved_and_taken_back() {
    let green = [0.0, 1.0, 0.0];
    let mut viewer = opened(file(&[highlight("/F 4 /C [1 0 0]")]));
    let colour = |viewer: &Viewer| first_page(viewer).comments[0].colour;
    done(&mut viewer, vec![nth(0)], CommentDeed::Colour(green));
    assert_eq!(colour(&viewer), Some(green));
    let bytes = saved(&mut viewer);
    assert_eq!(colour(&opened(bytes)), Some(green));
    does(&mut viewer, Command::Undo);
    assert_eq!(colour(&viewer), Some([1.0, 0.0, 0.0]));
}

#[test]
fn more_than_is_done_at_once_changes_nothing() {
    let mut viewer = opened(file(&[note(100, "/F 4 /Contents (one)")]));
    let many = (0..=MOST_COMMENTS_AT_ONCE)
        .map(|at| nth(u32::try_from(at).expect("small")))
        .collect();
    done(&mut viewer, many, CommentDeed::Delete);
    assert_eq!(first_page(&viewer).comments.len(), 1);
}

/// How a search draws the page is no change of the document.
#[test]
fn drawing_pale_leaves_nothing_to_save_and_moves_no_page() {
    let mut viewer = opened(file(&[note(100, "/F 4 /Contents (one)")]));
    let before = reader(&viewer);
    let page = before.read(0).expect("page one");
    let past = viewer.past_count(DocumentId(1));
    does(&mut viewer, Command::DrawPale(vec![nth(0)]));
    assert_eq!(viewer.past_count(DocumentId(1)), past);
    assert!(!reader(&viewer).has_moved(&before, &page));
}

#[test]
fn a_comment_is_gone_to_on_its_page() {
    let mut viewer = opened(file(&[note(100, "/F 4 /Contents (one)")]));
    does(&mut viewer, Command::GoTo(PageTarget::Index(1)));
    let there = |viewer: &Viewer| match viewer.query(Query::View) {
        Answer::View(view) => Some(view.page),
        _ => None,
    };
    assert_eq!(there(&viewer), Some(1));
    does(
        &mut viewer,
        Command::ShowComment {
            annotation: nth(0),
            page: 0,
        },
    );
    assert_eq!(there(&viewer), Some(0));
}
