use pdf_model::view::{CommentState, Markup};
use viewer_core::{Deed, HeldBy, Moment, PageName, PagesDone, PastEntry, Step, Thing};

use super::{Stands, Steps, WORDS, copied, held, quoted, rows, sentence, worded};
use crate::command_search::{Recent, found};
use crate::keys::System;
use crate::menu::{ENTRIES, Entry, Needs};

fn on(index: usize, label: Option<&str>) -> PageName {
    PageName {
        index,
        label: label.map(str::to_owned),
    }
}

fn step(deed: Deed) -> Step {
    Step {
        deed,
        pages: vec![on(3, None)],
    }
}

fn filled(from: &str, to: &str) -> Step {
    step(Deed::Filled {
        field: "Date".to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
    })
}

fn needing(needs: Needs) -> &'static Entry {
    ENTRIES
        .iter()
        .find(|entry| entry.needs == needs)
        .expect("the table has it")
}

/// One of each kind, on page 4, with its sentence.
#[expect(
    clippy::too_many_lines,
    reason = "a table: one row for each kind, and split it would hide one that is missing"
)]
fn every_kind() -> Vec<(Step, &'static str)> {
    let field = || "Agree".to_owned();
    let text = || "ask Ada".to_owned();
    let file = || "sum.csv".to_owned();
    vec![
        (
            filled("30 May", "3 June"),
            "\"30 May\" to \"3 June\" on page 4",
        ),
        (filled("", "3 June"), "\"3 June\" in \"Date\" on page 4"),
        (
            filled("30 May", ""),
            "\"30 May\" taken out of \"Date\" on page 4",
        ),
        (filled("x", "x"), "\"Date\" filled in on page 4"),
        (
            step(Deed::Secret { field: field() }),
            "\"Agree\" filled in on page 4",
        ),
        (
            step(Deed::Ticked {
                field: field(),
                on: true,
            }),
            "\"Agree\" ticked on page 4",
        ),
        (
            step(Deed::Ticked {
                field: field(),
                on: false,
            }),
            "Tick taken out of \"Agree\" on page 4",
        ),
        (
            step(Deed::Picked {
                field: String::new(),
            }),
            "Choice in a field without a name on page 4",
        ),
        (
            step(Deed::FileChosen {
                field: field(),
                file: file(),
            }),
            "File \"sum.csv\" chosen for \"Agree\" on page 4",
        ),
        (
            step(Deed::GivenUp { field: field() }),
            "Typing in \"Agree\" given up on page 4",
        ),
        (
            step(Deed::Marked {
                markup: Markup::StrikeOut,
                words: text(),
            }),
            "\"ask Ada\" struck through on page 4",
        ),
        (
            step(Deed::Marked {
                markup: Markup::Highlight,
                words: String::new(),
            }),
            "Words highlighted on page 4",
        ),
        (
            step(Deed::TextBox { text: text() }),
            "Text box \"ask Ada\" on page 4",
        ),
        (
            step(Deed::TextBoxText { text: text() }),
            "Text box changed to \"ask Ada\" on page 4",
        ),
        (
            step(Deed::TextBoxText {
                text: String::new(),
            }),
            "Text box emptied on page 4",
        ),
        (
            step(Deed::Note {
                text: String::new(),
            }),
            "Note on page 4",
        ),
        (
            step(Deed::NoteText { text: text() }),
            "Note changed to \"ask Ada\" on page 4",
        ),
        (
            step(Deed::Reply { text: text() }),
            "Reply \"ask Ada\" on page 4",
        ),
        (
            step(Deed::State(CommentState::Accepted)),
            "Comment accepted on page 4",
        ),
        (step(Deed::Deleted(Thing::Stamp)), "Stamp on page 4 deleted"),
        (step(Deed::Moved(Thing::Note)), "Note on page 4 moved"),
        (
            step(Deed::Resized(Thing::TextBox)),
            "Text box on page 4 made another size",
        ),
        (
            step(Deed::Attached { file: file() }),
            "File \"sum.csv\" attached on page 4",
        ),
        (
            step(Deed::Detached { file: file() }),
            "File \"sum.csv\" taken out of the document",
        ),
        (
            step(Deed::Pages {
                count: 1,
                done: PagesDone::Turned,
            }),
            "Page 4 turned",
        ),
        (
            Step {
                deed: Deed::Pages {
                    count: 3,
                    done: PagesDone::Deleted,
                },
                pages: vec![on(1, None), on(4, None), on(8, Some("v"))],
            },
            "3 pages deleted, from page 2 to page v",
        ),
        (step(Deed::Imported), "Form data taken in from a file"),
        (
            step(Deed::ByTheDocument),
            "Fields changed by the document itself",
        ),
        (
            step(Deed::TakenOut {
                deed: Box::new(Deed::Moved(Thing::Note)),
                at: Moment::default(),
            }),
            "Taken out: note on page 4 moved",
        ),
        (step(Deed::Saved), "Saved"),
    ]
}

#[test]
fn every_kind_has_its_sentence() {
    for (step, wanted) in every_kind() {
        assert_eq!(sentence(&step), wanted);
    }
}

/// ISO 32000-2 §12.4.2's label is what the page is called, and the number stands where a document
/// gives none or an empty one.
#[test]
fn a_page_has_the_name_the_document_gives_it() {
    let at = |pages| {
        sentence(&Step {
            deed: Deed::Note {
                text: String::new(),
            },
            pages,
        })
    };
    assert_eq!(at(vec![on(3, Some("iv"))]), "Note on page iv");
    assert_eq!(at(vec![on(3, Some(" "))]), "Note on page 4");
    assert_eq!(
        at(vec![on(3, Some("iv")), on(4, None)]),
        "Note on pages iv to 5"
    );
    assert_eq!(at(Vec::new()), "Note");
}

#[test]
fn long_words_are_cut_at_a_word() {
    assert_eq!(quoted("short enough", WORDS), "\"short enough\"");
    assert_eq!(
        quoted("the invoice was sent to the wrong address", WORDS),
        "\"the invoice was sent to the…\""
    );
    assert_eq!(
        quoted("Donaudampfschifffahrtsgesellschaftskapitän", WORDS),
        "\"Donaudampfschifffahrtsgesell…\"",
        "one long word is cut where the room ends"
    );
}

#[test]
fn undo_says_what_and_its_neighbour_only_its_name() {
    let steps = Steps {
        pages: 1,
        undo: Some(sentence(&step(Deed::Deleted(Thing::Note)))),
        redo: None,
    };
    let (undo, redo) = (needing(Needs::ToUndo), needing(Needs::ToRedo));
    assert_eq!(undo.label_with(&steps), "Undo: note on page 4 deleted");
    assert_eq!(undo.tip_with(&steps), "Takes back: note on page 4 deleted.");
    assert_eq!(redo.label_with(&steps), redo.label);
    assert_eq!(redo.tip_with(&steps), redo.tip);
    let other = needing(Needs::Nothing);
    assert_eq!(other.label_with(&steps), other.label);
    // What is somebody's keeps its letters.
    let steps = Steps {
        pages: 1,
        undo: None,
        redo: Some(sentence(&filled("", "Ada"))),
    };
    assert_eq!(
        redo.label_with(&steps),
        "Redo: \"Ada\" in \"Date\" on page 4"
    );
    assert_eq!(
        redo.tip_with(&steps),
        "Does again: \"Ada\" in \"Date\" on page 4."
    );
}

#[test]
fn the_list_of_commands_says_it_beneath_the_name() {
    let steps = Steps {
        pages: 1,
        undo: Some("Note on page 2".to_owned()),
        redo: None,
    };
    let mut lines = found(System::Plain, "undo", &Recent::default(), &|_| None);
    steps.beneath(&mut lines);
    let undo = lines
        .iter()
        .find(|line| line.name == "Undo")
        .expect("it is found by its name");
    assert!(
        undo.beneath().ends_with("  ·  note on page 2"),
        "{}",
        undo.beneath()
    );
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.beneath().contains("note on page 2"))
            .count(),
        1
    );
}

#[test]
fn the_list_says_where_the_document_stands_and_what_holds_a_line() {
    let at = |edits| Moment { edits, acts: 0 };
    let entry = |edits, deed, taken_back, held_by| PastEntry {
        made: 0,
        page_gone: false,
        at: at(edits),
        step: step(deed),
        taken_back,
        taken_out: false,
        held_by,
    };
    let past = [
        entry(3, Deed::Deleted(Thing::Stamp), true, Some(HeldBy::Gone)),
        entry(2, Deed::Moved(Thing::Note), false, None),
        entry(
            1,
            Deed::Note {
                text: String::new(),
            },
            false,
            Some(HeldBy::Later(at(2))),
        ),
    ];
    let lines = worded(&past);
    assert_eq!(
        lines
            .iter()
            .map(|line| (line.stands, line.back_to_here, line.page))
            .collect::<Vec<_>>(),
        [
            (Stands::TakenBack, true, Some(3)),
            (Stands::Done, false, Some(3)),
            (Stands::Done, true, Some(3))
        ]
    );
    assert_eq!(lines[1].held, None);
    assert_eq!(
        lines[2].held.as_deref(),
        Some("This cannot be taken out alone. This rests on it: note on page 4 moved.")
    );
    assert_eq!(held(HeldBy::Gone, &past), "This is taken back already.");
}

/// The list as the windows' trees get it (ADR 11280): newest on top, where it was done beneath it, what
/// can be done with a line inside the line, and the document as it was opened at the foot.
#[test]
fn the_rows_say_the_place_and_offer_what_can_be_done() {
    let at = |edits| Moment { edits, acts: 0 };
    let entry = |edits, deed, taken_back, taken_out, held_by| PastEntry {
        made: 0,
        page_gone: false,
        at: at(edits),
        step: step(deed),
        taken_back,
        taken_out,
        held_by,
    };
    let secret = Deed::Secret {
        field: "PIN".to_owned(),
    };
    let past = [
        entry(4, secret, true, false, Some(HeldBy::Gone)),
        entry(3, Deed::Moved(Thing::Note), false, false, None),
        entry(
            2,
            Deed::Note {
                text: "ask Ada".to_owned(),
            },
            false,
            false,
            Some(HeldBy::Later(at(3))),
        ),
        entry(
            1,
            Deed::Deleted(Thing::Stamp),
            false,
            true,
            Some(HeldBy::Gone),
        ),
    ];
    let shown: Vec<String> = rows(&worded(&past))
        .iter()
        .map(|row| {
            let under: Vec<String> = row
                .children
                .iter()
                .map(|child| {
                    let detail = child.detail.as_deref();
                    detail.map_or_else(
                        || child.label.clone(),
                        |detail| format!("{} ({detail})", child.label),
                    )
                })
                .collect();
            format!(
                "{} | {} | {}",
                row.label,
                row.detail.as_deref().unwrap_or_default(),
                under.join(", ")
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            "What I Changed |  | ",
            "Copy the List |  | ",
            "\"PIN\" filled in | Page 4, taken back | Back to Here",
            "Note moved | Page 4 | Take This One Out",
            "Note \"ask Ada\" | Page 4 | Back to Here, \
             Cannot Be Taken Out Alone (Rests on it: note on page 4 moved)",
            "Stamp deleted | Page 4, taken out | Back to Here",
            "The Document as Opened |  | Back to Here",
        ]
    );
    assert!(rows(&[]).is_empty(), "nothing done is no list");
}

#[test]
fn a_copied_list_is_counted() {
    assert!(copied("").contains("no list"));
    assert_eq!(copied("a\n"), "The list is copied: one change.");
    assert_eq!(copied("a\nb\n"), "The list is copied: 2 changes.");
}

/// A command says for how many pages it is, wherever its name stands.
#[test]
fn a_command_about_pages_says_how_many() {
    let entry = |label: &str| {
        ENTRIES
            .iter()
            .find(|entry| entry.label == label)
            .expect("it is in the table")
    };
    let (one, three) = (Steps::default().for_pages(1), Steps::default().for_pages(3));
    for (label, many) in [
        ("Delete Pages", "Delete 3 Pages"),
        ("Duplicate Page", "Duplicate 3 Pages"),
        ("Move Page Up", "Move 3 Pages Up"),
        ("Quarter Left", "Quarter Left (3 Pages)"),
        ("Empty Pages", "Empty Pages"),
        ("Save", "Save"),
    ] {
        assert_eq!(entry(label).label_with(&one), label);
        assert_eq!(entry(label).label_with(&three), many);
    }
}
