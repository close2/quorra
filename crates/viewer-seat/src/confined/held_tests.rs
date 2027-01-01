use pdf_model::view::{Entered, QualifiedName};
use viewer_confined::Reply;
use viewer_confined::wire::Question;
use viewer_core::{Command, Edit, Holding, PointerAction, Query};

use super::super::courier::Answered;
use super::{ALWAYS, ASKED_AHEAD_FOR, Held, Lately, MOST_PARTICULAR, MOST_PICTURES};

fn answered(query: Query<'_>, count: usize, through: u64) -> Answered {
    Answered {
        question: Question::of(query),
        reply: Reply::Count(count),
        through: Some(through),
    }
}

/// An answer is the last one until there is another, and current only after the command it was given
/// after.
#[test]
fn an_answer_is_current_until_something_is_sent() {
    let mut held = Held::default();
    held.take(vec![answered(Query::PageCount, 3, 1)], false, false);
    assert!(matches!(
        held.current(Query::PageCount, 1),
        Some(Reply::Count(3))
    ));
    assert!(held.current(Query::PageCount, 2).is_none());
    assert!(matches!(held.last(Query::PageCount), Some(Reply::Count(3))));
    held.take(vec![answered(Query::PageCount, 4, 2)], false, false);
    assert!(matches!(
        held.current(Query::PageCount, 2),
        Some(Reply::Count(4))
    ));
}

/// A page that has been read since takes the currency of what was said of the page, and of nothing else.
#[test]
fn a_page_that_came_makes_what_was_said_of_it_old() {
    let mut held = Held::default();
    held.take(
        vec![
            answered(Query::PageCount, 3, 1),
            answered(Query::Focus, 0, 1),
        ],
        false,
        false,
    );
    held.take(vec![answered(Query::Fields, 0, 1)], true, false);
    assert!(held.current(Query::PageCount, 1).is_some());
    assert!(held.current(Query::Focus, 1).is_none());
    assert!(held.last(Query::Focus).is_some());
    assert!(
        held.current(Query::Fields, 1).is_some(),
        "said after it came"
    );
}

/// While a page is read the worker has nothing on its screen, and says so of every question about it: the
/// window, which still shows the page before, keeps what was said of that one. An answer that is about no
/// page is taken as it is, and so is the first to a question.
#[test]
fn a_page_being_read_says_nothing_of_the_one_still_shown() {
    let mut held = Held::default();
    let said = |count, through| {
        vec![
            answered(Query::PageCount, count, through),
            answered(Query::Fields, count, through),
        ]
    };
    held.take(said(3, 1), false, false);
    held.take(said(0, 2), false, true);
    assert!(matches!(held.last(Query::PageCount), Some(Reply::Count(0))));
    assert!(matches!(held.last(Query::Fields), Some(Reply::Count(3))));
    assert!(held.has_heard(Query::Fields, 2), "it was asked again");
    held.take(vec![answered(Query::Popups, 0, 2)], false, true);
    assert!(held.last(Query::Popups).is_some());
    held.take(said(5, 2), true, false);
    assert!(matches!(held.last(Query::Fields), Some(Reply::Count(5))));
}

/// What names a page or a place is held up to a number, pictures up to a smaller one, the oldest going
/// first and by name, so that they are asked for again.
#[test]
fn no_more_is_held_than_the_bounds() {
    let mut held = Held::default();
    held.take(vec![answered(Query::PageCount, 1, 1)], false, false);
    let dropped = held.take(
        (0..MOST_PICTURES + 2)
            .map(|page| answered(Query::Thumbnail(page), page, 1))
            .collect(),
        false,
        false,
    );
    assert_eq!(
        dropped,
        [
            Question::of(Query::Thumbnail(0)),
            Question::of(Query::Thumbnail(1))
        ]
    );
    let dropped = held.take(
        (0..MOST_PARTICULAR)
            .map(|page| answered(Query::PageLabel(page), page, 1))
            .collect(),
        false,
        false,
    );
    assert_eq!(dropped.len(), MOST_PICTURES, "the pictures were older");
    assert!(held.last(Query::PageLabel(0)).is_some());
    assert!(
        held.last(Query::PageCount).is_some(),
        "of these there is one each"
    );
}

/// What a window asked is asked ahead for it, until it has not asked for some time; what is long is not.
#[test]
fn what_was_asked_lately_is_asked_ahead() {
    let mut lately = Lately::default();
    lately.asked(Query::PageLabel(4), 1);
    lately.asked(Query::Outline, 1);
    lately.asked(Query::Text, 1);
    let behind = lately.behind(&Command::Undo, |_| None);
    assert_eq!(behind.len(), ALWAYS.len() + 1);
    assert_eq!(
        behind.last().map(Question::as_query),
        Some(Query::PageLabel(4))
    );
    lately.heard(ASKED_AHEAD_FOR);
    assert_eq!(
        lately.behind(&Command::Undo, |_| None).len(),
        ALWAYS.len() + 1
    );
    lately.heard(1 + ASKED_AHEAD_FOR);
    assert_eq!(lately.behind(&Command::Undo, |_| None).len(), ALWAYS.len());
}

/// Behind a move of the pointer, what was asked of the point it left is asked of the one it comes to.
#[test]
fn a_move_asks_of_the_new_place() {
    let (old, new) = ((1.0, 2.0), (3.0, 4.0));
    let mut lately = Lately::default();
    for query in [
        Query::LinkAt(old),
        Query::FreeTextAt { at: old },
        Query::Annotation(Holding::At(old)),
    ] {
        lately.asked(query, 1);
    }
    let behind = lately.behind(
        &Command::Pointer {
            at: new,
            action: PointerAction::Moved,
        },
        |_| None,
    );
    let asked: Vec<Query<'_>> = behind
        .iter()
        .skip(ALWAYS.len())
        .map(Question::as_query)
        .collect();
    assert_eq!(
        asked,
        [
            Query::LinkAt(new),
            Query::TextAt(new),
            Query::FieldAt(new),
            Query::FreeTextAt { at: new },
            Query::Annotation(Holding::At(new)),
        ]
    );
}

/// A key asks where the caret is as far on as the text has grown since that was last asked, however many
/// keys there were in between, and starts from what the field was heard to hold.
#[test]
fn a_typed_letter_asks_where_its_caret_is() {
    let at = (3.0, 4.0);
    let typed = |text: &str| {
        Command::Edit(Edit::SetField {
            field: QualifiedName::root("name"),
            value: Entered::Text(text.to_owned()),
        })
    };
    let holds_two = |_: &QualifiedName| Some(2);
    let asks = |questions: &[Question], offset| {
        questions
            .iter()
            .any(|question| question.as_query() == Query::Caret { at, offset })
    };
    let mut lately = Lately::default();
    lately.asked(Query::Caret { at, offset: 1 }, 0);
    assert!(asks(&lately.behind(&typed("axb"), holds_two), 2));
    assert!(asks(&lately.behind(&typed("axyb"), holds_two), 3));
    lately.asked(Query::Caret { at, offset: 3 }, 0);
    let behind = lately.behind(&typed("axb"), holds_two);
    assert!(asks(&behind, 2), "a letter behind the caret taken out");
    assert!(asks(&behind, 3), "a letter ahead of it taken out");
}
