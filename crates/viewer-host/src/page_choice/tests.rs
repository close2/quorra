//! The rules of choosing, as a person has them from every list of pictures.

use viewer_core::{Command, Edit, PageWork, WhichPages};

use super::{Came, PageChoice, Rows, pages_of};
use crate::keys::{Key, Modifiers};

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const LIST: Rows = Rows { across: 1, down: 4 };
const GRID: Rows = Rows { across: 4, down: 3 };

/// Ten pages with the third in front, and the list in sight.
fn ten() -> PageChoice {
    let mut choice = PageChoice::default();
    choice.seen(true);
    choice.of(10, 2);
    choice
}

fn chosen(choice: &PageChoice) -> Vec<usize> {
    choice.chosen().collect()
}

#[test]
fn a_press_shows_the_page_and_chooses_it_alone() {
    let mut choice = ten();
    assert_eq!(chosen(&choice), [2], "the page in front is the one chosen");
    assert_eq!(choice.press(5, NONE), Came::Show(5));
    assert_eq!(chosen(&choice), [5]);
}

#[test]
fn shift_chooses_up_to_there_and_ctrl_one_more_or_one_less() {
    let mut choice = ten();
    choice.press(3, NONE);
    assert_eq!(choice.press(6, SHIFT), Came::Here);
    assert_eq!(chosen(&choice), [3, 4, 5, 6]);
    choice.press(1, SHIFT);
    assert_eq!(
        chosen(&choice),
        [1, 2, 3],
        "from where it began, and not from the last press"
    );
    choice.press(8, CTRL);
    choice.press(2, CTRL);
    assert_eq!(chosen(&choice), [1, 3, 8]);
    choice.press(
        4,
        Modifiers {
            shift: true,
            ..CTRL
        },
    );
    assert_eq!(chosen(&choice), [1, 2, 3, 4, 8], "what was chosen stays");
}

/// A press on one of several may begin a drag of them all, so it chooses nothing before it is let go.
#[test]
fn a_press_on_one_of_several_waits_for_what_it_is() {
    let mut choice = ten();
    choice.these([1, 2, 3]);
    assert_eq!(choice.press(2, NONE), Came::Here);
    assert_eq!(chosen(&choice), [1, 2, 3]);
    assert_eq!(choice.release(true), Came::Here);
    assert_eq!(chosen(&choice), [1, 2, 3], "they were dragged");
    choice.press(2, NONE);
    assert_eq!(choice.release(false), Came::Show(2));
    assert_eq!(chosen(&choice), [2]);
    assert_eq!(
        choice.release(false),
        Came::Here,
        "one press is let go once"
    );
}

#[test]
fn the_keys_go_among_the_pages() {
    let mut choice = ten();
    choice.press(0, NONE);
    choice.key(Key::Down, NONE, GRID);
    assert_eq!(chosen(&choice), [4], "one row down");
    choice.key(Key::Right, SHIFT, GRID);
    choice.key(Key::Down, SHIFT, GRID);
    assert_eq!(chosen(&choice), [4, 5, 6, 7, 8, 9]);
    choice.key(Key::Up, SHIFT, GRID);
    assert_eq!(
        chosen(&choice),
        [4, 5],
        "a choice made with Shift becomes smaller too"
    );
    choice.key(Key::End, CTRL, GRID);
    assert_eq!((choice.at(), chosen(&choice)), (Some(9), vec![4, 5]));
    choice.key(Key::Space, CTRL, GRID);
    assert_eq!(chosen(&choice), [4, 5, 9]);
    choice.key(Key::Home, NONE, GRID);
    assert_eq!(chosen(&choice), [0]);
    choice.key(Key::PageDown, NONE, LIST);
    assert_eq!(chosen(&choice), [4]);
    assert_eq!(
        choice.key(Key::Right, NONE, LIST),
        Came::NotHere,
        "a list has nothing beside a page"
    );
    assert_eq!(choice.key(Key::Enter, NONE, LIST), Came::Read(4));
}

/// From the last whole row down there is still the row that is not whole.
#[test]
fn down_reaches_the_last_row() {
    let mut choice = ten();
    choice.press(7, NONE);
    choice.key(Key::Down, NONE, GRID);
    assert_eq!(choice.at(), Some(9));
    choice.key(Key::Down, NONE, GRID);
    assert_eq!(choice.at(), Some(9));
    choice.key(Key::PageUp, NONE, GRID);
    assert_eq!(choice.at(), Some(1), "the same column of the first row");
}

#[test]
fn all_and_then_one_and_then_out() {
    let mut choice = ten();
    choice.key(Key::A, CTRL, LIST);
    assert_eq!(choice.len(), 10);
    assert_eq!(choice.says().as_deref(), Some("10 of 10 pages chosen"));
    assert_eq!(choice.key(Key::Escape, NONE, LIST), Came::Here);
    assert_eq!(choice.len(), 1);
    assert_eq!(choice.says(), None);
    assert_eq!(choice.key(Key::Escape, NONE, LIST), Came::Leave);
}

#[test]
fn a_drag_round_pages_chooses_what_it_touches() {
    let mut choice = ten();
    choice.round([4, 5, 8], NONE);
    choice.round([4, 5], NONE);
    assert_eq!(chosen(&choice), [4, 5], "what it left again is not chosen");
    choice.round_ends();
    choice.round([1], CTRL);
    choice.round([1, 2, 77], CTRL);
    choice.round_ends();
    assert_eq!(chosen(&choice), [1, 2, 4, 5]);
}

/// What is done to *the page* is done to the one a person sees.
#[test]
fn the_page_in_front_takes_a_lone_choice_with_it_and_no_other() {
    let mut choice = ten();
    choice.press(5, NONE);
    choice.turned_to(7);
    assert_eq!(chosen(&choice), [7]);
    assert_eq!(choice.which(), WhichPages::InFront);
    choice.press(2, CTRL);
    choice.turned_to(9);
    assert_eq!(chosen(&choice), [2, 7]);
    assert_eq!(choice.which(), WhichPages::These(vec![2, 7]));
    assert_eq!(choice.for_how_many(), 2);
}

#[test]
fn a_choice_nobody_sees_does_nothing() {
    let mut choice = ten();
    choice.these([1, 2]);
    let delete = || {
        Command::Edit(Edit::Pages {
            which: WhichPages::InFront,
            work: PageWork::Delete,
        })
    };
    let for_which = |command| match command {
        Command::Edit(Edit::Pages { which, .. }) => which,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        for_which(choice.aimed(delete())),
        WhichPages::These(vec![1, 2])
    );
    choice.seen(false);
    assert_eq!(for_which(choice.aimed(delete())), WhichPages::InFront);
    assert_eq!(choice.for_how_many(), 1);
}

/// The choice follows its pages through a move, a deletion and its undo.
#[test]
fn the_choice_follows_its_pages() {
    let mut choice = ten();
    choice.these([1, 2, 8]);
    // Page 2 and page 9 went, and the first page to the end.
    let went = [
        Some(7),
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        None,
        Some(6),
    ];
    choice.follow(&went, 8);
    assert_eq!((chosen(&choice), choice.pages()), (vec![0], 8));
    assert_eq!(
        choice.at(),
        Some(0),
        "the next page stands where the keyboard was"
    );

    let mut last = ten();
    last.press(9, NONE);
    let mut went: Vec<_> = (0..9).map(Some).collect();
    went.push(None);
    last.follow(&went, 9);
    assert_eq!(chosen(&last), [8], "behind the last one there is none");
    assert_eq!(last.which(), WhichPages::InFront);
}

/// Away from the page in front, a deletion leaves the page at its place chosen, and its undo what came back.
#[test]
fn a_deletion_and_its_undo_keep_the_place_in_the_list() {
    let mut choice = ten();
    choice.these([5, 6]);
    let went: Vec<_> = (0..10)
        .map(|page| match page {
            5 | 6 => None,
            after if after > 6 => Some(after - 2),
            before => Some(before),
        })
        .collect();
    choice.follow(&went, 8);
    choice.turned_to(0);
    assert_eq!(chosen(&choice), [5], "not the page in front");
    assert_eq!(choice.which(), WhichPages::These(vec![5]));

    let back: Vec<_> = (0..8_usize)
        .map(|page| Some(if page >= 5 { page + 2 } else { page }))
        .collect();
    choice.follow(&back, 10);
    choice.turned_to(0);
    assert_eq!(chosen(&choice), [5, 6]);

    // Where nobody sees the list, what came back is not chosen.
    choice.these([0]);
    choice.seen(false);
    choice.follow(&back, 10);
    assert_eq!(chosen(&choice), [0]);
}

#[test]
fn a_range_is_typed_as_the_pages_are_called() {
    let labels: Vec<String> = ["i", "ii", "iii", "1", "2", "3", "A-1", "A-2"]
        .map(str::to_owned)
        .into();
    let pages = |typed: &str| {
        pages_of(typed, &labels, 8)
            .map(|pages| pages.into_iter().collect::<Vec<_>>())
            .map_err(|why| why.to_string())
    };
    assert_eq!(pages("ii-1"), Ok(vec![1, 2, 3]));
    assert_eq!(pages("2, 8"), Ok(vec![4, 7]), "a name before a number");
    assert_eq!(pages("A-1"), Ok(vec![6]));
    assert_eq!(pages("3-A-2"), Ok(vec![5, 6, 7]));
    assert_eq!(pages("3 – A-1; i"), Ok(vec![0, 5, 6]));
    assert_eq!(pages("-ii"), Ok(vec![0, 1]));
    assert_eq!(pages("A-1-"), Ok(vec![6, 7]));
    assert_eq!(pages(""), Ok(vec![]));
    for (typed, word) in [
        ("iv", "iv"),
        ("i, 9", "9"),
        ("0", "0"),
        ("-", "-"),
        ("2-99", "2-99"),
    ] {
        assert_eq!(pages(typed), Err(format!("There is no page “{word}”.")));
    }
    assert!(pages_of("1", &[], 0).is_err());
}
