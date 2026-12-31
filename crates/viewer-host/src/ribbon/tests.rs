//! That every command stands in the ribbon and none twice, what gives way in a narrow window, and
//! what a key means to it. The rules are ADRs 11127 and 11188's.

use std::collections::BTreeSet;

use super::*;
use crate::menu::Submenu;
use crate::tools::Body;
use crate::tools::tests::{looked, window};

/// What stands at `place`, in words.
fn name(place: Place) -> String {
    match place {
        Place::Command(index) => ENTRIES[index].label.to_owned(),
        Place::Menu(menu) => format!("{} ▸", menu.label),
        other => format!("[{other:?}]"),
    }
}

fn names(places: &[Place]) -> Vec<String> {
    places.iter().copied().map(name).collect()
}

/// The commands `places` hold, those inside a menu one by one.
fn commands(places: &[Place]) -> Vec<&'static str> {
    let inside = |menu: &'static Submenu| {
        ENTRIES
            .iter()
            .filter(move |entry| entry.within == Some(menu))
            .map(|entry| entry.label)
    };
    let mut all = Vec::new();
    for place in places {
        match place {
            Place::Command(index) => all.push(ENTRIES[*index].label),
            Place::Menu(menu) => all.extend(inside(menu)),
            _ => {}
        }
    }
    all
}

#[test]
fn every_group_has_its_place() {
    let stated: BTreeSet<&str> = ENTRIES
        .iter()
        .map(|entry| entry.group)
        .filter(|group| !group.is_empty())
        .collect();
    for group in stated {
        assert!(
            ORDER.contains(&group),
            "{group} has no place among the tabs"
        );
    }
    // A group belongs to one tab, or its name says two things.
    for group in ORDER {
        let of: Vec<Task> = Task::ALL
            .into_iter()
            .filter(|task| {
                ENTRIES
                    .iter()
                    .any(|entry| entry.task == *task && entry.group == group)
            })
            .collect();
        assert!(of.len() <= 1, "{group} stands in {of:?}");
    }
}

/// The first tab, whole: the order of the groups and the order in each.
#[test]
fn the_first_tab_is_for_reading() {
    let shown: Vec<_> = groups(Task::Read)
        .iter()
        .map(|group| {
            (
                group.name,
                names(&group.large).join(", "),
                names(&group.small).join(", "),
                names(&group.behind).join(", "),
            )
        })
        .collect();
    let shown: Vec<_> = shown
        .iter()
        .map(|(name, large, small, behind)| {
            (*name, large.as_str(), small.as_str(), behind.as_str())
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "Page",
                "Previous Page, Next Page",
                "Back, Forward, First Page, Last Page",
                "Go to Page…, Follow the Link"
            ),
            (
                "Size",
                "Fit Page, Fit Width",
                "Zoom Out, Zoom In, Actual Size",
                "Fit Fields"
            ),
            ("Layout", "Page Layout ▸", "Rotate View ▸, Present", ""),
            (
                "Look",
                "",
                "",
                "Signature Layer, Show Hidden Notices, Print Preview Aids ▸, Stop Drawing"
            ),
            ("Find", "Find…", "Find Next, Find Previous", ""),
            (
                "Beside the page",
                "Side Panel",
                "Panel ▸",
                "Tools ▸, Tool Bar"
            ),
        ]
    );
    // *Pages* has no command yet, and an empty tab would be a riddle.
    assert_eq!(
        tabs().map(Task::title).collect::<Vec<_>>(),
        ["Read", "Comment", "Edit", "Form", "Sign", "Document"]
    );
}

/// **Every command stands in the ribbon and none twice**, at each of the widths ADR 11127 names: a
/// wide window, one under 700, and one in which hardly anything has room. *Save* and *Find a
/// Command…* are in the *File* menu besides, where a person looks who does not know the picture.
#[test]
fn every_command_stands_somewhere_and_none_twice() {
    let line = line();
    let widths: Vec<i32> = line
        .iter()
        .map(|place| match place {
            Place::Space | Place::Hand => 0,
            Place::Tabs => 420,
            Place::Size | Place::Page | Place::Search => 140,
            _ => 40,
        })
        .collect();
    for room in [1400, 1000, 699, 400, 200, 0] {
        let fitted = fit_line(&widths, 100, room);
        let (mut shown, mut lost) = (Vec::new(), Vec::new());
        for (place, stays) in line.iter().zip(&fitted.stays) {
            if *stays { &mut shown } else { &mut lost }.push(*place);
        }
        let mut all = commands(&shown);
        if shown.contains(&Place::Search) {
            all.push("Find a Command…");
        }
        let twice: BTreeSet<&str> = all.iter().copied().collect();
        all.extend(commands(&file_menu(&lost)).into_iter().filter(|label| {
            !(twice.contains(label) && ["Save", "Find a Command…"].contains(label))
        }));
        for task in tabs() {
            let groups = groups(task);
            let widths = vec![
                Widths {
                    large: 200,
                    small: 120,
                    one: 60,
                };
                groups.len()
            ];
            // Whatever shape a group has, its button or *more* opens all of it.
            let shapes = fit(&widths, room, 30);
            for (group, shape) in groups.iter().zip(shapes) {
                match shape {
                    Shape::Large | Shape::Small => {
                        all.extend(commands(&group.large));
                        all.extend(commands(&group.small));
                        all.extend(commands(&group.behind));
                    }
                    Shape::One | Shape::More => all.extend(commands(&group.as_menu())),
                }
            }
        }
        let mut wanted: Vec<&str> = ENTRIES.iter().map(|entry| entry.label).collect();
        // The end of the line has the button to the other form, as its *Tools* menu does.
        if shown.contains(&Place::Command(
            named("Small in One Row").expect("in the table"),
        )) || !lost.is_empty()
        {
            wanted.push("Small in One Row");
        }
        wanted.sort_unstable();
        all.sort_unstable();
        assert_eq!(all, wanted, "{room} wide");
    }
}

/// ADR 11127 point 7: large pictures go first, from the end, then groups become one button each,
/// and what is left over goes behind *more*.
#[test]
fn a_narrow_body_gives_way_from_its_end() {
    use Shape::{Large, More, One, Small};
    let groups = [Widths {
        large: 100,
        small: 60,
        one: 30,
    }; 3];
    assert_eq!(fit(&groups, 300, 20), [Large, Large, Large]);
    assert_eq!(fit(&groups, 299, 20), [Large, Large, Small]);
    assert_eq!(fit(&groups, 219, 20), [Small, Small, Small]);
    assert_eq!(fit(&groups, 179, 20), [Small, Small, One]);
    assert_eq!(fit(&groups, 90, 20), [One, One, One]);
    assert_eq!(fit(&groups, 89, 20), [One, One, More]);
    assert_eq!(fit(&groups, 49, 20), [More, More, More]);
    // A group that is one small command is no wider than the button for it, and stays as it is.
    let small = Widths {
        large: 25,
        small: 25,
        one: 30,
    };
    assert_eq!(fit(&[groups[0], small], 90, 20), [Small, Large]);
    assert_eq!(fit(&[groups[0], small], 60, 20), [One, Large]);
}

#[test]
fn the_page_s_number_goes_last() {
    let places = line();
    let widths: Vec<i32> = places
        .iter()
        .map(|place| match place {
            Place::Space | Place::Hand => 0,
            Place::Tabs => 400,
            _ => 100,
        })
        .collect();
    let shown = |room: i32| -> (bool, Vec<String>) {
        let line = fit_line(&widths, 100, room);
        let stays: Vec<Place> = places
            .iter()
            .zip(line.stays)
            .filter(|(place, stays)| *stays && !matches!(place, Place::Space | Place::Hand))
            .map(|(place, _)| *place)
            .collect();
        (line.one_tab, names(&stays))
    };
    assert_eq!(shown(1200).1.len(), 9);
    let (one_tab, without) = shown(1199);
    assert!(
        !one_tab && !without.contains(&"[Search]".to_owned()),
        "{without:?}"
    );
    assert!(shown(1099).0, "the tabs are one button");
    // Under 700 they are one, whatever there would be room for.
    assert!(fit_line(&[10; 11], 10, NARROW - 1).one_tab);
    assert!(!fit_line(&[10; 11], 10, NARROW).one_tab);
    assert_eq!(shown(400).1, ["[File]", "[Tabs]", "[Page]", "[Size]"]);
    assert_eq!(shown(300).1, ["[File]", "[Tabs]", "[Page]"]);
    assert_eq!(shown(0).1, ["[File]", "[Tabs]", "[Page]"]);
}

/// Each thing in a tab has one letter that nothing else there has, and none that is elsewhere on
/// other keyboards.
#[test]
fn each_thing_in_a_tab_has_a_letter_of_its_own() {
    for task in tabs() {
        let given = letters(task);
        let mut seen = BTreeSet::new();
        for (reach, letter) in &given {
            assert!(seen.insert(*letter), "{letter} twice in {}", task.title());
            assert!(!"JYZ".contains(*letter), "{reach:?} has {letter}");
        }
        let wanted: usize = groups(task)
            .iter()
            .map(|group| 1 + group.large.len() + group.small.len())
            .sum();
        assert_eq!(given.len(), wanted, "{}", task.title());
    }
    let highlight = Reach::Place(Place::Command(named("Highlight").expect("in the table")));
    assert!(letters(Task::Comment).contains(&(highlight, 'H')));
    let tabs: BTreeSet<char> = tabs()
        .map(Task::letter)
        .chain(['F', 'V', 'G', 'H'])
        .collect();
    assert_eq!(tabs.len(), 6 + 4, "two tabs of one letter");
    for heading in crate::menu::Heading::ALL {
        let of_the_tab = Task::ALL
            .into_iter()
            .chain([Task::File])
            .find(|task| task.title() == heading.title());
        if let Some(task) = of_the_tab {
            assert_eq!(task.letter(), heading.letter().to_ascii_uppercase());
        }
    }
}

fn chosen(window: &mut WindowState, label: &str) {
    let entry = &ENTRIES[named(label).expect("in the table")];
    let _ = crate::menu::chosen(crate::keys::System::Kde, window, entry);
}

#[test]
fn a_change_of_form_loses_nothing() {
    let mut window = window();
    window.showing.measuring.toggle();
    let small = looked(&mut window);
    assert_eq!((small.form, small.task), (Form::Small, Task::Comment));
    chosen(&mut window, "Large with Words");
    let large = looked(&mut window);
    assert_eq!((large.form, large.task), (Form::Large, Task::Comment));
    assert_eq!((&large.page, &large.size), (&small.page, &small.size));
    assert_eq!(large.aim, small.aim, "the tool stays in the hand");
    assert_eq!(large.apart, None, "its button is in the open tab");
    // The open tab's task has its bar in the other form.
    let _ = tab_pressed(&mut window, Task::Sign);
    chosen(&mut window, "Small in One Row");
    assert_eq!(looked(&mut window).task, Task::Sign);
    chosen(&mut window, "Large with Words");
    assert_eq!(looked(&mut window).task, Task::Sign);
    assert!(
        looked(&mut window).apart.is_some(),
        "the tool, from another tab"
    );
    // Hidden tools come back with the form.
    chosen(&mut window, "Tool Bar");
    assert!(looked(&mut window).hidden);
    chosen(&mut window, "Large with Words");
    assert!(!looked(&mut window).hidden);
}

#[test]
fn the_open_tab_folds_the_body_away() {
    let mut window = window();
    chosen(&mut window, "Fold the Tools Away");
    assert_eq!(window.tools.body, Body::Open, "the row has nothing to fold");
    assert!(!fold_key(&mut window));
    chosen(&mut window, "Large with Words");
    assert_eq!(looked(&mut window).body, Body::Open);
    assert_eq!(tab_pressed(&mut window, Task::Comment), None);
    assert!(tab_pressed(&mut window, Task::Comment).is_some());
    let look = looked(&mut window);
    assert_eq!(look.body, Body::Folded);
    let lit = |look: &crate::tools::Look, label| {
        let index = named(label).expect("in the table");
        look.lit.iter().any(|lit| lit.entry == index)
    };
    assert!(lit(&look, "Save") && !lit(&look, "Highlight"));
    // Then a tab opens it over the page until something is chosen, or Escape, or the tab again.
    assert_eq!(tab_pressed(&mut window, Task::Comment), None);
    assert_eq!(looked(&mut window).body, Body::OverThePage);
    chosen(&mut window, "Text Box");
    assert_eq!(looked(&mut window).body, Body::Folded);
    let _ = tab_pressed(&mut window, Task::Read);
    assert!(crate::tools::step_back(&mut window).is_some());
    assert_eq!(looked(&mut window).body, Body::Folded);
    let _ = tab_pressed(&mut window, Task::Read);
    let _ = tab_pressed(&mut window, Task::Read);
    assert_eq!(looked(&mut window).body, Body::Folded);
    assert!(fold_key(&mut window));
    assert_eq!(looked(&mut window).body, Body::Open);
}

/// Escape leaves the open tab where it is: it is no bar to be closed.
#[test]
fn escape_closes_no_tab() {
    let mut window = window();
    chosen(&mut window, "Large with Words");
    let _ = tab_pressed(&mut window, Task::Document);
    assert_eq!(crate::tools::step_back(&mut window), None);
    assert_eq!(looked(&mut window).task, Task::Document);
}

#[test]
fn alt_shows_letters_and_a_second_one_chooses() {
    let mut window = window();
    let alt = |window: &mut WindowState| {
        assert_eq!(press(window, Press::Alt), Step::Pass);
        press(window, Press::AltReleased)
    };
    assert_eq!(alt(&mut window), Step::Pass, "the row has no letters");
    chosen(&mut window, "Large with Words");
    assert_eq!(alt(&mut window), Step::Taken);
    assert_eq!(looked(&mut window).letters, Letters::Tabs);
    assert_eq!(press(&mut window, Press::Letter('c', false)), Step::Taken);
    let look = looked(&mut window);
    assert_eq!(
        (look.task, look.letters),
        (Task::Comment, Letters::Commands)
    );
    // Escape goes back one step at a time.
    assert_eq!(press(&mut window, Press::Escape), Step::Taken);
    assert_eq!(looked(&mut window).letters, Letters::Tabs);
    assert_eq!(press(&mut window, Press::Escape), Step::Taken);
    assert_eq!(press(&mut window, Press::Escape), Step::Pass);
    // Alt held with the letter goes there at once, and the next letter chooses.
    assert_eq!(press(&mut window, Press::Alt), Step::Pass);
    assert_eq!(press(&mut window, Press::Letter('c', true)), Step::Taken);
    assert_eq!(press(&mut window, Press::AltReleased), Step::Pass);
    let text_box = Reach::Place(Place::Command(named("Text Box").expect("in the table")));
    assert_eq!(
        press(&mut window, Press::Letter('t', false)),
        Step::Choose(text_box)
    );
    assert_eq!(looked(&mut window).letters, Letters::Hidden);
    assert_eq!(press(&mut window, Press::Letter('t', false)), Step::Pass);
    assert_eq!(press(&mut window, Press::Letter('f', true)), Step::File);
    // View and Go have no tab: *Read* has their commands. Q is the search's.
    assert_eq!(press(&mut window, Press::Letter('v', true)), Step::Taken);
    assert_eq!(looked(&mut window).task, Task::Read);
    assert_eq!(press(&mut window, Press::Letter('q', true)), Step::Pass);
    // Folded, a letter opens the tab over the page.
    fold(&mut window.tools);
    assert_eq!(press(&mut window, Press::Letter('e', true)), Step::Taken);
    assert_eq!(looked(&mut window).body, Body::OverThePage);
}

/// A key of a keyboard that writes another script is read by its place.
#[test]
fn a_letter_is_known_by_its_place_on_the_board() {
    for (code, letter) in [(54, 'C'), (27, 'R'), (58, 'M'), (10, '1'), (52, 'Z')] {
        assert_eq!(letter_at(Position::Xkb(code)), Some(letter));
        let ascii = u32::from(letter);
        assert_eq!(letter_at(Position::WindowsVirtualKey(ascii)), Some(letter));
    }
    for code in [0, 9, 19, 36, 47, 59, 500] {
        assert_eq!(letter_at(Position::Xkb(code)), None, "{code}");
    }
}

#[test]
fn a_long_name_stands_on_two_lines() {
    for (label, lines) in [
        ("Highlight", "Highlight"),
        ("Text Box", "Text Box"),
        ("Previous Page", "Previous\nPage"),
        ("Make an Archive Copy…", "Make an\nArchive Copy…"),
    ] {
        assert_eq!(in_two_lines(label), lines);
    }
}

/// A group that is one button shows a picture, also where its first tool stands with its words alone.
#[test]
fn every_group_has_a_picture() {
    for task in tabs() {
        for group in groups(task) {
            assert!(
                group.pictured().is_some(),
                "{} in {}",
                group.name,
                task.title()
            );
        }
    }
    let look = groups(Task::Read)
        .into_iter()
        .find(|group| group.name == "Look");
    assert_eq!(look.expect("there").pictured(), Some("Print Preview Aids"));
}
