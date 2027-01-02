//! What each kind of thing is offered, held against the table the lines come from.

use viewer_core::{Answer, Query};

use super::*;
use crate::answering::NotYet;
use crate::menu::Heading;

/// A viewer with two words marked on one line and nothing else on its page.
struct Marked;

/// 40 wide and 10 high, at (100, 50).
const QUAD: [f32; 8] = [100.0, 50.0, 140.0, 50.0, 140.0, 60.0, 100.0, 60.0];

impl Answering for Marked {
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Ok(match query {
            Query::Selection => Answer::Selected(viewer_core::Selected {
                text: "\n  two \t words\nand a line".into(),
                quads: vec![QUAD],
            }),
            _ => Answer::None,
        })
    }
}

/// A viewer that refuses every operation the reader's levels can.
struct Refusing;

impl Answering for Refusing {
    fn ask(&self, _: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Ok(Answer::None)
    }

    fn refuses(&self, _: Operation, _: Option<ObjectId>) -> bool {
        true
    }
}

const COMMENT: ObjectId = ObjectId {
    number: 7,
    generation: 0,
};

const THINGS: [Thing; 7] = [
    Thing::Page,
    Thing::MarkedWords,
    Thing::Comment(COMMENT),
    Thing::Link(Link {
        at: Some((1.0, 2.0)),
        annotation: Some(COMMENT),
    }),
    Thing::Field,
    Thing::Pages,
    Thing::Tab(0),
];

/// Every line of every menu also stands under a heading of the menus (ADR 10755 point 3), and a name
/// that left the table would be missing here.
#[test]
fn every_line_also_stands_in_a_menu() {
    for thing in THINGS {
        let (wanted, _) = wanted(thing);
        let offered = offer(&Marked, thing, &|_| true).groups.concat();
        assert_eq!(offered.len(), wanted.concat().len(), "{thing:?}");
        for line in offered {
            assert!(
                Heading::shown().any(|heading| heading.entries().any(|(at, _)| at == line)),
                "{} stands in no menu",
                ENTRIES[line].label
            );
        }
    }
}

/// ADR 10755 point 2.
#[test]
fn no_menu_is_long() {
    for thing in THINGS {
        let offer = offer(&Marked, thing, &|_| true);
        assert!(offer.groups.len() <= MOST_GROUPS, "{thing:?}");
        assert!(offer.groups.concat().len() <= MOST_LINES, "{thing:?}");
        assert!(offer.groups.iter().all(|group| !group.is_empty()));
    }
}

/// The marking is meant on it, beside it on its line and nowhere else.
#[test]
fn a_click_beside_the_marking_means_the_marking() {
    for at in [(120.0, 55.0), (145.0, 55.0), (60.0, 51.0), (200.0, 59.0)] {
        assert_eq!(under(&Marked, at), Thing::MarkedWords, "{at:?}");
    }
    for at in [(120.0, 45.0), (120.0, 65.0), (30.0, 55.0), (220.0, 55.0)] {
        assert_eq!(under(&Marked, at), Thing::Page, "{at:?}");
    }
}

/// On a page turned a quarter the line runs down the screen, and beside it is above and below.
#[test]
fn beside_goes_along_a_turned_line() {
    let turned = [60.0, 100.0, 60.0, 140.0, 50.0, 140.0, 50.0, 100.0];
    assert!(beside(turned, (55.0, 150.0)));
    assert!(beside(turned, (55.0, 60.0)));
    assert!(!beside(turned, (70.0, 120.0)));
    assert!(!beside([5.0; 8], (5.0, 5.0)));
}

/// The first line of the marked words, with single spaces, goes into the search.
#[test]
fn the_search_opens_with_the_marked_words() {
    let find = named("Find…").expect("the table has it");
    assert!(matches!(
        carry_out(&Marked, Thing::MarkedWords, find),
        Some(CarriedOut::Find(words)) if words == "two words"
    ));
    assert!(carry_out(&Marked, Thing::Page, ENTRIES.len()).is_none());
}

/// The small pictures are the first groups and hold what ADR 10755 point 6 names of what there is.
#[test]
fn the_marked_words_have_a_row_of_pictures() {
    let offer = offer(&Marked, Thing::MarkedWords, &|_| true);
    let labels: Vec<_> = offer
        .pictures()
        .iter()
        .map(|&at| ENTRIES[at].label)
        .collect();
    assert_eq!(
        labels,
        [
            "Copy",
            "Highlight",
            "Underline",
            "Wavy Underline",
            "Strike Out",
            "Note"
        ]
    );
    assert!(
        offer
            .pictures()
            .iter()
            .all(|&at| crate::picture::picture(ENTRIES[at].label).is_some())
    );
    assert_eq!(offer.beneath().len(), 1);
}

/// What the reader's levels refuse is left out, and so is what the window has not; where nothing is left
/// of the thing itself, the page answers.
#[test]
fn what_cannot_be_done_is_left_out() {
    let left = |thing| {
        let lines = offer(&Refusing, thing, &|_| true).groups.concat();
        lines
            .iter()
            .map(|&at| ENTRIES[at].label)
            .collect::<Vec<_>>()
    };
    assert_eq!(left(Thing::MarkedWords), ["Find…"]);
    assert_eq!(left(Thing::Comment(COMMENT)), [""; 0]);
    assert!(!left(Thing::Page).contains(&"Text Box"));
    let without = |entry: &Entry| entry.label != "Fit Fields";
    assert_eq!(
        offer_or_the_page(&Marked, Thing::Field, &without).thing,
        Thing::Page
    );
}

/// A tab's menu names what can be opened again beside what closes it; the window leaves out what it has
/// not to hand.
#[test]
fn a_tab_s_menu_has_what_was_closed() {
    let named = |closed: bool| -> Vec<&str> {
        offer(&Marked, Thing::Tab(0), &|entry| {
            closed || entry.needs != Needs::ClosedTab
        })
        .groups
        .concat()
        .into_iter()
        .map(|line| ENTRIES[line].label)
        .collect()
    };
    assert_eq!(
        named(true),
        ["Close Tab", "Reopen Closed Tab", "Open Recent…"]
    );
    assert_eq!(named(false), ["Close Tab", "Open Recent…"]);
}
