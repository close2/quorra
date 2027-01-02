//! The rules of choosing, as a person has them from every list of pictures.

use viewer_core::{Command, Edit, PageWork, ViewTurn, WhichPages};

use super::{Came, DropAt, PageChoice, Rows, edge_scroll, pages_of};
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

const ALT: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: true,
};

/// Pages let go among others go there, and nowhere where they stand already.
#[test]
fn pages_are_dragged_to_a_place() {
    let mut choice = ten();
    choice.these([2, 3]);
    let _ = choice.press(3, NONE);
    let at = |page, behind| Some(DropAt { page, behind });
    assert_eq!(choice.drag(at(6, false)), 2, "both are carried");
    assert_eq!(choice.drop_at(), at(6, false));
    assert_eq!(
        choice.release(true),
        Came::Do(PageWork::Before(6)),
        "before the page the line is before"
    );
    assert_eq!((choice.carries(), choice.drop_at()), (0, None));

    for (page, behind) in [(1, true), (2, false), (2, true), (3, true), (4, false)] {
        let _ = choice.press(3, NONE);
        choice.drag(at(page, behind));
        assert_eq!(choice.release(true), Came::Here, "{page} {behind}");
    }
    // Apart from each other, they come together where one of them stands.
    choice.these([2, 5]);
    let _ = choice.press(5, NONE);
    choice.drag(at(2, true));
    assert_eq!(choice.release(true), Came::Do(PageWork::Before(3)));
    // Beside the list they go nowhere.
    let _ = choice.press(5, NONE);
    choice.drag(None);
    assert_eq!(choice.release(true), Came::Here);
    assert_eq!(chosen(&choice), [2, 5], "and stay chosen");
}

/// Escape ends the drag and not the choice; what the pointer does until the button comes up is nothing.
#[test]
fn escape_calls_a_drag_off() {
    let mut choice = ten();
    choice.these([2, 3]);
    let _ = choice.press(3, NONE);
    let there = Some(DropAt {
        page: 8,
        behind: true,
    });
    assert_eq!(choice.drag(there), 2);
    assert_eq!(choice.key(Key::Escape, NONE, GRID), Came::Here);
    assert_eq!(choice.drag(there), 0);
    assert_eq!(choice.release(true), Came::Here);
    assert_eq!(chosen(&choice), [2, 3]);
    // A page taken out of the choice by the press carries none.
    let _ = choice.press(3, CTRL);
    assert_eq!(choice.drag(there), 0);
}

/// With Alt an arrow takes the pages along: one place, or one row.
#[test]
fn the_arrows_take_pages_along() {
    let mut choice = ten();
    choice.these([4, 5]);
    for (key, came) in [
        (Key::Left, Came::Do(PageWork::Before(3))),
        (Key::Right, Came::Do(PageWork::Before(7))),
        (Key::Up, Came::Do(PageWork::Before(0))),
        (Key::Down, Came::Do(PageWork::Before(10))),
        (Key::Home, Came::NotHere),
    ] {
        assert_eq!(choice.key(key, ALT, GRID), came, "{key:?}");
    }
    choice.these([0, 1]);
    assert_eq!(choice.key(Key::Left, ALT, GRID), Came::Here, "at the top");
    choice.these([8, 9]);
    assert_eq!(choice.key(Key::Down, ALT, GRID), Came::Here, "at the end");
}

/// A letter turns, Delete deletes, and neither does anything with none chosen.
#[test]
fn a_key_turns_or_deletes() {
    let mut choice = ten();
    choice.these([1]);
    for (key, held, work) in [
        (Key::R, NONE, PageWork::Turn(ViewTurn::Quarter)),
        (Key::R, SHIFT, PageWork::Turn(ViewTurn::ThreeQuarters)),
        (Key::Delete, NONE, PageWork::Delete),
    ] {
        assert_eq!(choice.key(key, held, GRID), Came::Do(work));
    }
    assert!(matches!(
        choice.work(PageWork::Delete),
        Command::Edit(Edit::Pages {
            which: WhichPages::These(pages),
            work: PageWork::Delete
        }) if pages == [1]
    ));
    choice.none();
    assert_eq!(
        choice.key(Key::Delete, NONE, GRID),
        Came::Here,
        "it is the list's all the same"
    );
}

/// Pages that are cut stand where they stood until they are pasted; a copy can be pasted again.
#[test]
fn pages_are_cut_or_copied_and_pasted() {
    let mut choice = ten();
    choice.these([1, 2]);
    assert_eq!(choice.key(Key::V, CTRL, GRID), Came::Here, "nothing yet");
    assert_eq!(choice.key(Key::X, CTRL, GRID), Came::Here);
    assert!(choice.is_cut(1) && !choice.is_cut(3));
    assert_eq!(
        choice.says().as_deref(),
        Some("2 pages cut, not pasted yet")
    );
    choice.these([6]);
    assert_eq!(
        choice.key(Key::V, CTRL, GRID),
        Came::Do(PageWork::Before(7))
    );
    assert_eq!(chosen(&choice), [1, 2], "they are the ones it is done to");
    assert!(!choice.is_cut(1));
    assert_eq!(choice.key(Key::V, CTRL, GRID), Came::Here, "once");

    choice.these([6]);
    let _ = choice.key(Key::C, CTRL, GRID);
    assert_eq!(choice.says().as_deref(), Some("1 page copied"));
    choice.these([0]);
    for _ in 0..2 {
        let came = choice.key(Key::V, CTRL, GRID);
        assert_eq!(came, Came::Do(PageWork::CopyBefore(1)));
        assert_eq!(chosen(&choice), [6]);
        choice.these([0]);
    }

    // What is cut goes where its page goes, and Escape leaves it where it is.
    choice.these([6]);
    let _ = choice.key(Key::X, CTRL, GRID);
    let went: Vec<_> = (0..10).map(|page: usize| page.checked_sub(1)).collect();
    choice.follow(&went, 9);
    assert!(choice.is_cut(5));
    let _ = choice.key(Key::Escape, NONE, GRID);
    assert!(!choice.is_cut(5));
}

/// The place nearest to the pointer, and its line: two rows of two, 100 wide and 200 high.
#[test]
fn the_line_is_where_the_pages_land() {
    let cells = || {
        [
            (0, (0.0, 0.0, 100.0, 200.0)),
            (1, (100.0, 0.0, 100.0, 200.0)),
            (2, (0.0, 200.0, 100.0, 200.0)),
        ]
    };
    for (point, page, behind) in [
        ((20.0, 20.0), 0, false),
        ((70.0, 20.0), 0, true),
        ((110.0, 190.0), 1, false),
        ((180.0, 300.0), 2, true),
        ((20.0, 900.0), 2, false),
    ] {
        assert_eq!(
            DropAt::near(cells(), point, 2),
            Some(DropAt { page, behind }),
            "{point:?}"
        );
    }
    let one = DropAt::near([cells()[0], cells()[2]], (20.0, 190.0), 1);
    let behind_it = DropAt {
        page: 0,
        behind: true,
    };
    assert_eq!(one, Some(behind_it), "from top to bottom in a list");
    assert_eq!(DropAt::near([], (0.0, 0.0), 1), None);
    let cell = (0.0, 0.0, 100.0, 200.0);
    assert_eq!(behind_it.line(cell, 1, 4.0), (0.0, 198.0, 100.0, 4.0));
    assert_eq!(behind_it.line(cell, 2, 4.0), (98.0, 0.0, 4.0, 200.0));
}

/// The list scrolls on near its edges, faster the nearer, and not in between.
#[test]
fn an_edge_scrolls() {
    assert_eq!(edge_scroll(300.0, 600.0).to_bits(), 0.0_f32.to_bits());
    assert!(edge_scroll(-50.0, 600.0) < edge_scroll(20.0, 600.0));
    assert!(edge_scroll(20.0, 600.0) < 0.0);
    assert!(edge_scroll(599.0, 600.0) > 0.0);
}
