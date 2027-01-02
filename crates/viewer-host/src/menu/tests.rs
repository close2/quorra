//! What holds the table to the keys, to its own rules and to the names that were decided.

use std::collections::BTreeSet;

use super::{Chord, Does, ENTRIES, Entry, Heading, Picture, Submenu, Task, Weight, plain_row};
use crate::Tab;
use crate::attaching::Files;
use crate::keys::{Hold, Key, Meaning, Mode, Modifiers, System, Waiting, WindowAct, meaning};

/// Everything that can be held with a key.
fn held() -> impl Iterator<Item = Modifiers> {
    (0..8).map(|bits: u8| Modifiers {
        shift: bits & 1 != 0,
        ctrl: bits & 2 != 0,
        alt: bits & 4 != 0,
    })
}

/// What an entry does on `system`, as the text of a [`Meaning`].
fn offered(system: System, entry: &Entry) -> Option<String> {
    let meant = match entry.does {
        Does::Chord { .. } => entry.means(system)?,
        Does::Files(files) => Meaning::Window(WindowAct::Files(files)),
        Does::Layout(layout) => Meaning::Window(WindowAct::Layout(layout)),
        Does::RotateView(asked) => Meaning::Send(viewer_core::Command::RotateView(asked)),
        Does::Pages(work) => Meaning::Send(viewer_core::Command::Edit(viewer_core::Edit::Pages {
            which: viewer_core::WhichPages::InFront,
            work,
        })),
        Does::ChoosePages(which) => Meaning::Window(WindowAct::ChoosePages(which)),
        Does::AllPages => Meaning::Window(WindowAct::AllPages),
        Does::Panel(tab) => Meaning::Window(WindowAct::ShowPanel(tab)),
        Does::StepComment { onward } => return Some(format!("a step, onward: {onward}")),
        Does::WhatIChanged => Meaning::Window(WindowAct::ShowChanges),
        Does::CleanCopy => Meaning::Window(WindowAct::CleanCopy),
        Does::MakeSmaller => Meaning::Window(WindowAct::MakeSmaller),
        Does::LockedCopy => Meaning::Window(WindowAct::LockedCopy),
        Does::CopyForPeople => Meaning::Window(WindowAct::CopyForPeople),
        Does::UnlockedCopy => Meaning::Window(WindowAct::UnlockedCopy),
        Does::EarlierStates => Meaning::Window(WindowAct::EarlierStates),
        Does::SignatureLayer => Meaning::Window(WindowAct::SignatureLayer),
        Does::AsSigned => Meaning::Window(WindowAct::AsSigned(Hold::Turned)),
        Does::IsThisSigned => Meaning::Window(WindowAct::IsThisSigned),
        Does::Remembered(wants) => Meaning::Window(WindowAct::Remembered(wants)),
        Does::InTheBox(button) => Meaning::Window(WindowAct::InTheBox(button)),
        Does::State(state) => Meaning::Window(WindowAct::Decide(state)),
        Does::BlackOut(act) => Meaning::Window(WindowAct::BlackOut(act)),
        Does::FollowLink
        | Does::Notices
        | Does::HiddenNotices
        | Does::ToolBar
        | Does::Tools(_)
        | Does::SavesTo(_)
        | Does::FoldTools
        | Does::NullFontSubstitute => return None,
    };
    Some(format!("{meant:?}"))
}

/// The entry with this label, which `no_name_stands_twice` says there is one of.
fn labelled(label: &str) -> &'static Entry {
    ENTRIES
        .iter()
        .find(|entry| entry.label == label)
        .unwrap_or_else(|| panic!("no entry is called {label}"))
}

/// The menus inside menus, each once, in the table's order.
fn submenus() -> Vec<&'static Submenu> {
    let mut found: Vec<&'static Submenu> = Vec::new();
    for submenu in ENTRIES.iter().filter_map(|entry| entry.within) {
        if !found.contains(&submenu) {
            found.push(submenu);
        }
    }
    found
}

/// **The instrument that keeps the menu and the keys from drifting** (ADR 4140): every meaning the
/// key table states outside a presentation, on every system, is some entry's.
///
/// Scrolling by an arrow key is the one exception, and the module's documentation says why.
#[test]
fn every_command_the_key_table_states_has_an_entry() {
    for system in System::ALL {
        let offered: BTreeSet<String> = ENTRIES
            .iter()
            .filter_map(|entry| offered(system, entry))
            .collect();
        for key in Key::ALL {
            for held in held() {
                for waiting in [Waiting::Nothing, Waiting::Warned] {
                    let Some(meant) = meaning(system, *key, held, Mode::Reading, waiting) else {
                        continue;
                    };
                    if matches!(meant, Meaning::Window(WindowAct::ScrollBy(_))) {
                        continue;
                    }
                    // A menu cannot be held, so its entry turns what the key shows while it is down.
                    let meant = match meant {
                        Meaning::Window(WindowAct::AsSigned(Hold::Begun)) => {
                            Meaning::Window(WindowAct::AsSigned(Hold::Turned))
                        }
                        meant => meant,
                    };
                    let text = format!("{meant:?}");
                    assert!(
                        offered.contains(&text),
                        "{key:?} means {text} on {system:?} and no menu entry offers it"
                    );
                }
            }
        }
    }
}

/// Every entry does something on every system, the same thing on each, and no two do the same.
///
/// The document's details are the one thing with two names: *Details…* where every program has a
/// file's properties, and *About* where the panel's own tab is called so.
#[test]
fn every_entry_is_one_meaning_of_its_own() {
    let mut seen: Vec<(String, &str)> = Vec::new();
    for entry in ENTRIES {
        if matches!(
            entry.does,
            Does::FollowLink
                | Does::Notices
                | Does::HiddenNotices
                | Does::ToolBar
                | Does::Tools(_)
                | Does::SavesTo(_)
                | Does::FoldTools
                | Does::NullFontSubstitute
        ) {
            continue;
        }
        let text = offered(System::Plain, entry)
            .unwrap_or_else(|| panic!("{}'s chord means nothing", entry.label));
        for system in System::ALL {
            assert_eq!(
                offered(system, entry).as_ref(),
                Some(&text),
                "{} does something else on {system:?}",
                entry.label
            );
        }
        if entry.does != Does::Panel(Tab::Document) {
            assert!(
                seen.iter().all(|(other, _)| *other != text),
                "{} does what another entry does: {text}",
                entry.label
            );
            seen.push((text, entry.label));
        }
    }
}

/// No chord is shown beside two entries on one system, so a person never reads a key that does
/// something else. Escape is *Clear the Selection* and, while a page is warned about, *Stop
/// Drawing*: two conditions, and so two.
#[test]
fn no_chord_stands_beside_two_entries() {
    for system in System::ALL {
        let mut seen: Vec<(Chord, bool)> = Vec::new();
        for entry in ENTRIES {
            let Some(chord) = entry.chord(system) else {
                continue;
            };
            let warned = matches!(
                entry.does,
                Does::Chord {
                    waiting: Waiting::Warned
                }
            );
            assert!(
                !seen.contains(&(chord, warned)),
                "{} has another entry's key on {system:?}",
                entry.label
            );
            seen.push((chord, warned));
        }
    }
}

/// An entry that is no chord and shows one shows the chord the key table reads as that same act.
#[test]
fn a_chord_shown_beside_a_file_command_is_that_command_s() {
    for entry in ENTRIES {
        let Does::Files(files) = entry.does else {
            continue;
        };
        for system in System::ALL {
            let Some((key, held)) = entry.chord(system) else {
                continue;
            };
            assert!(matches!(
                meaning(system, key, held, Mode::Reading, Waiting::Nothing),
                Some(Meaning::Window(WindowAct::Files(meant))) if meant == files
            ));
            assert!(meaning(system, key, held, Mode::Presenting, Waiting::Nothing).is_none());
        }
    }
    for files in [Files::AttachToDocument, Files::AttachToPage, Files::Detach] {
        assert!(
            ENTRIES.iter().any(|entry| entry.does == Does::Files(files)),
            "no entry offers {files:?}"
        );
    }
}

/// Every entry of the menus, and a part of how what it does is written.
const EXPECTED: &[(&str, &str)] = &[
    ("Open…", "Window(OpenDocument)"),
    ("Open Recent…", "Window(Remembered(List))"),
    ("Reopen Closed Tab", "Window(Remembered(ReopenTab))"),
    (
        "Open What Was Open Last Time",
        "Window(Remembered(LastTime))",
    ),
    ("Remember Files", "Window(Remembered(Remember))"),
    ("Forget This File", "Window(Remembered(ForgetThis))"),
    ("Forget All Files", "Window(Remembered(ForgetAll))"),
    ("Save", "Send(Save)"),
    ("Save a Copy…", "Window(SaveCopy)"),
    ("Save a Clean Copy…", "Window(CleanCopy)"),
    ("Save a Copy with a Password…", "Window(LockedCopy)"),
    ("Save a Copy for Certain People…", "Window(CopyForPeople)"),
    ("Save a Copy without a Password…", "Window(UnlockedCopy)"),
    ("Print…", "Window(Print)"),
    ("Details…", "Window(ShowPanel(Document))"),
    ("Next Document", "Window(NextDocument)"),
    ("Close Tab", "Window(CloseDocument)"),
    ("Settings…", "Window(Preferences)"),
    ("Undo", "Send(Undo)"),
    ("Redo", "Send(Redo)"),
    ("What I Changed", "Window(ShowChanges)"),
    ("Copy", "Window(Copy)"),
    ("Delete", "Window(DeleteHeld)"),
    ("Select All", "Send(Select(All))"),
    ("Clear the Selection", "Send(Select(None))"),
    ("Find…", "Window(Find)"),
    ("Find Next", "Window(FindAgain { backward: false })"),
    ("Find Previous", "Window(FindAgain { backward: true })"),
    ("Move or Resize", "Window(Arrange)"),
    ("Black Out…", "Window(BlackOut(Mark))"),
    ("Black Out Every Place…", "Window(BlackOut(EveryPlace))"),
    ("Take Out What Is Marked…", "Window(BlackOut(TakeOut))"),
    ("Discard the Marks", "Window(BlackOut(Discard))"),
    ("Black", "Window(BlackOut(Fill(Black)))"),
    ("White", "Window(BlackOut(Fill(White)))"),
    ("Grey", "Window(BlackOut(Fill(Grey)))"),
    ("Zoom In", "zoom: In"),
    ("Zoom Out", "zoom: Out"),
    ("Actual Size", "zoom: Scale(1.3333334)"),
    ("Fit Page", "zoom: FitPage"),
    ("Fit Width", "zoom: FitWidth"),
    ("Fit Fields", "Window(FitControls)"),
    ("Single Page", "Window(Layout(SinglePage))"),
    ("Continuous", "Window(Layout(OneColumn))"),
    ("Two Pages", "Window(Layout(TwoPageLeft))"),
    ("Two Pages, Continuous", "Window(Layout(TwoColumnLeft))"),
    ("Two Pages, Cover Alone", "Window(Layout(TwoPageRight))"),
    (
        "Two Pages, Cover Alone, Continuous",
        "Window(Layout(TwoColumnRight))",
    ),
    ("Next Page Layout", "Window(NextLayout)"),
    ("Left", "Send(RotateView(Left))"),
    ("Right", "Send(RotateView(Right))"),
    ("As in the File", "Send(RotateView(AsInTheFile))"),
    ("Side Panel", "Window(Panel)"),
    ("All Pages", "Window(AllPages)"),
    ("Contents", "Window(ShowPanel(Contents))"),
    ("Pages", "Window(ShowPanel(Pages))"),
    ("Comments", "Window(ShowPanel(Comments))"),
    ("Finds", "Window(ShowPanel(Finds))"),
    ("Layers", "Window(ShowPanel(Layers))"),
    ("Files", "Window(ShowPanel(Files))"),
    ("Read", "Window(ShowPanel(Articles))"),
    ("About", "Window(ShowPanel(Document))"),
    ("Signature Layer", "Window(SignatureLayer)"),
    ("Simulate the Separations", "Window(Separations)"),
    ("Page Boundary Guidelines", "Window(Guidelines)"),
    ("Present", "Window(Present)"),
    ("Stop Drawing", "Window(AbortDrawing)"),
    ("Next Page", "Send(GoTo(Next))"),
    ("Previous Page", "Send(GoTo(Previous))"),
    ("First Page", "Send(GoTo(First))"),
    ("Last Page", "Send(GoTo(Last))"),
    ("Go to Page…", "Window(GoToPage)"),
    ("Back", "Send(History(Back))"),
    ("Forward", "Send(History(Forward))"),
    ("Next Field", "Send(Focused(Next))"),
    ("Previous Field", "Send(Focused(Previous))"),
    ("Highlight", "Highlight"),
    ("Underline", "Underline"),
    ("Strike Out", "StrikeOut"),
    ("Wavy Underline", "Squiggly"),
    ("Note", "Window(Note)"),
    ("Text Box", "Window(FreeText)"),
    ("Attach a File to a Page…", "Window(Files(AttachToPage))"),
    ("Measure", "Window(Measure)"),
    ("Reply", "Window(InTheBox(Reply))"),
    ("Done", "Window(InTheBox(Done))"),
    ("Next Comment", "a step, onward: true"),
    ("Previous Comment", "a step, onward: false"),
    ("Accepted", "Window(Decide(Accepted))"),
    ("Rejected", "Window(Decide(Rejected))"),
    ("Cancelled", "Window(Decide(Cancelled))"),
    ("Undecided", "Window(Decide(NothingIndicated))"),
    ("Ticked", "Window(Decide(Marked))"),
    ("Not Ticked", "Window(Decide(Unmarked))"),
    ("Every Page", "Window(ChoosePages(All))"),
    ("Odd Pages", "Window(ChoosePages(Odd))"),
    ("Even Pages", "Window(ChoosePages(Even))"),
    ("Pages of the Same Size", "Window(ChoosePages(SameSize))"),
    ("Empty Pages", "Window(ChoosePages(Empty))"),
    ("Page Range…", "Window(ChoosePages(Range))"),
    ("The Other Pages", "Window(ChoosePages(TheOthers))"),
    ("Quarter Left", "work: Turn(ThreeQuarters)"),
    ("Quarter Right", "work: Turn(Quarter)"),
    ("Half Way Round", "work: Turn(Half)"),
    ("Delete Pages", "work: Delete"),
    ("Duplicate Page", "work: Duplicate"),
    ("Move Page Up", "work: Up"),
    ("Move Page Down", "work: Down"),
    ("Is This Signed?", "Window(IsThisSigned)"),
    ("Show the Signed Version", "Window(SignedRevision)"),
    ("Show the Signed Page", "Window(AsSigned(Turned))"),
    (
        "Next Change After Signing",
        "Window(ChangedPlace { backward: false })",
    ),
    (
        "Previous Change After Signing",
        "Window(ChangedPlace { backward: true })",
    ),
    ("Fetch the Trusted Lists", "Window(TrustedLists)"),
    ("Fetch the Revocation Status", "Window(FetchRevocation)"),
    ("Save What Was Fetched", "Window(SaveRevocation)"),
    ("Make Smaller…", "Window(MakeSmaller)"),
    ("Make an Archive Copy…", "Window(Archive)"),
    ("Choose the Archive Kind…", "Window(ChooseArchive)"),
    ("Stop the Conversion", "Window(StopArchive)"),
    ("Attach a File…", "Window(Files(AttachToDocument))"),
    ("Earlier States…", "Window(EarlierStates)"),
    ("Remove an Attached File…", "Window(Files(Detach))"),
    ("What This Document May Do…", "Window(Restrictions)"),
    ("Find a Command…", "Window(FindCommand)"),
    ("Third-Party Notices", "Window(Notices)"),
];

/// **The label is pinned to what it does**: a row moved to another command fails here rather than
/// leaving a menu entry that says one thing and does another.
#[test]
fn each_label_names_what_it_does() {
    let offered: Vec<_> = ENTRIES
        .iter()
        .filter_map(|entry| Some((entry.label, offered(System::Plain, entry)?)))
        .collect();
    assert_eq!(offered.len(), EXPECTED.len());
    for ((label, text), &(wanted, fragment)) in offered.iter().zip(EXPECTED) {
        assert_eq!(*label, wanted);
        assert!(text.contains(fragment), "{label} does {text}");
    }
}

/// The names ADR 10753 decided, and the ones it retired: a menu says none of the words that only
/// this project uses for a thing.
#[test]
fn the_inner_words_are_gone() {
    for retired in [
        "Pages panel",
        "Signed revision",
        "Hold an annotation",
        "Restriction levels",
        "Free text annotation",
        "Fit the form's fields",
    ] {
        assert!(
            ENTRIES
                .iter()
                .all(|entry| !entry.label.eq_ignore_ascii_case(retired)),
            "{retired} is one of our own words"
        );
    }
}

/// The names' shape: a capital on each word that carries something, at most six words, and "…" as
/// one character.
#[test]
fn a_name_is_short_and_written_as_a_name() {
    let small = [
        "a", "an", "the", "to", "for", "of", "or", "in", "with", "without",
    ];
    let labels = ENTRIES
        .iter()
        .map(|entry| entry.label)
        .chain(submenus().into_iter().map(|submenu| submenu.label));
    for label in labels {
        assert!(label.split(' ').count() <= 6, "{label} is long");
        assert!(!label.contains("..."), "{label} has three points");
        for (place, word) in label.split(' ').enumerate() {
            let capital = word.chars().next().is_some_and(char::is_uppercase);
            assert!(
                capital || (place > 0 && small.contains(&word)),
                "{word} in {label}"
            );
        }
    }
}

/// No name stands twice, so the search and a manual can speak of a command by its name.
#[test]
fn no_name_stands_twice() {
    let mut seen = BTreeSet::new();
    for entry in ENTRIES {
        assert!(seen.insert(entry.label), "{} stands twice", entry.label);
    }
    for submenu in submenus() {
        assert!(seen.insert(submenu.label), "{} stands twice", submenu.label);
    }
}

/// Every entry has its tip, its task, its group and the words that find it.
#[test]
fn every_entry_has_a_tip_a_task_a_weight_and_words_that_find_it() {
    for entry in ENTRIES {
        let label = entry.label;
        sentence(label, entry.tip);
        assert!(!entry.also.is_empty(), "{label} is found by its name alone");
        for word in entry.also {
            assert_eq!(*word, word.to_lowercase(), "{label}: {word}");
        }
        let in_a_menu_alone = entry.weight == Weight::Menu;
        let of_the_file = entry.task == Task::File;
        assert_eq!(
            entry.group.is_empty(),
            of_the_file,
            "{label}'s group does not fit its task"
        );
        assert!(
            of_the_file || !in_a_menu_alone,
            "{label} belongs to a task and has no place in its tab"
        );
        if let Some(reason) = entry.needs.reason() {
            assert_ne!(reason, "");
        }
    }
    for submenu in submenus() {
        sentence(submenu.label, submenu.tip);
        assert_ne!(submenu.also, [""; 0]);
    }
}

/// A tip is one sentence, and names no clause and no key of the standard's.
fn sentence(label: &str, tip: &str) {
    assert!(tip.ends_with('.'), "{label}'s tip is no sentence");
    assert_eq!(
        tip.matches(". ").count(),
        0,
        "{label}'s tip is two sentences"
    );
    // A clause's sign and a key of the format both begin with one of these.
    assert!(
        !tip.contains(['\u{a7}', '/']),
        "{label}'s tip speaks to a specialist"
    );
    assert_ne!(tip, label);
}

/// What stands in one submenu stands together, under one heading, in one group and at one weight,
/// since a ribbon shows it as one button.
#[test]
fn a_submenu_is_one_thing() {
    for submenu in submenus() {
        let places: Vec<usize> = ENTRIES
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.within == Some(submenu))
            .map(|(place, _)| place)
            .collect();
        assert!(places.len() > 1, "{} holds one entry", submenu.label);
        assert!(
            places.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "{} is in two pieces",
            submenu.label
        );
        let first = &ENTRIES[places[0]];
        for place in places {
            let entry = &ENTRIES[place];
            assert_eq!(entry.heading, first.heading);
            assert_eq!(entry.task, first.task);
            assert_eq!(entry.group, first.group);
            assert_eq!(entry.weight, first.weight);
            assert_eq!(entry.row, None, "{} is inside a menu", entry.label);
        }
    }
}

/// The plain row of buttons, from left to right, with a place for each and none for two.
#[test]
fn the_plain_row_is_in_its_order() {
    let row = plain_row();
    let labels: Vec<_> = row.iter().map(|entry| entry.label).collect();
    assert_eq!(
        labels,
        [
            "Side Panel",
            "Back",
            "Forward",
            "Previous Page",
            "Next Page",
            "Zoom Out",
            "Zoom In",
            "Undo",
            "Redo",
            "Highlight",
            "Text Box",
            "Find…",
            "Find a Command…",
            "Save",
            "Print…",
        ]
    );
    for (place, entry) in row.iter().enumerate() {
        assert_eq!(entry.row.map(usize::from), Some(place), "{}", entry.label);
        assert!(
            entry.picture != Picture::Words,
            "{} is a button without a picture",
            entry.label
        );
    }
}

/// The headings, those shown, and their letters: no letter opens two menus, and each is in its
/// title.
#[test]
fn a_heading_is_shown_once_a_command_stands_under_it() {
    let shown: Vec<_> = Heading::shown().map(Heading::title).collect();
    assert_eq!(
        shown,
        [
            "File", "Edit", "View", "Go", "Comment", "Pages", "Sign", "Document", "Help"
        ]
    );
    let mut letters = BTreeSet::new();
    for heading in Heading::ALL {
        assert!(heading.title().contains(heading.letter()));
        assert!(letters.insert(heading.letter().to_ascii_uppercase()));
        let of_it = heading.entries().count();
        assert_eq!(
            of_it,
            ENTRIES
                .iter()
                .filter(|entry| entry.heading == heading)
                .count()
        );
    }
}

/// The headings' entries follow one another in the table, so a number in it is a place in a menu.
#[test]
fn the_table_goes_heading_by_heading() {
    let mut headings: Vec<Heading> = Vec::new();
    for entry in ENTRIES {
        if headings.last() != Some(&entry.heading) {
            headings.push(entry.heading);
        }
    }
    let shown: Vec<_> = Heading::shown().collect();
    assert_eq!(headings, shown);
}

/// What GNOME's second menu holds: the program's own commands.
#[test]
fn three_entries_are_about_the_program() {
    let of_the_program: Vec<_> = ENTRIES
        .iter()
        .filter(|entry| entry.is_of_the_program())
        .map(|entry| entry.label)
        .collect();
    assert_eq!(
        of_the_program,
        ["Settings…", "Notices", "Third-Party Notices"]
    );
}

/// The panel's entries are the panel's tabs, all of them, under the names the tabs have, and the
/// layouts' under the names a window says when one changes.
#[test]
fn the_submenus_name_what_the_window_names() {
    for tab in Tab::ALL {
        assert_eq!(labelled(tab.label()).does, Does::Panel(*tab));
    }
    let mut layout = pdf_model::viewer_preferences::PageLayout::SinglePage;
    for _ in 0..6 {
        assert_eq!(
            labelled(crate::layout_name(layout)).does,
            Does::Layout(layout)
        );
        layout = crate::next_layout(layout);
    }
}
