//! What stands in the row, the foot and the bars, what the two fields show and take, and which tool
//! is in the hand. The rules are ADRs 10752, 10757 and 11127's; page names are §12.4.2's.

use std::path::Path;

use viewer_seat::Seat;

use super::*;
use crate::menu::plain_row;
use crate::native_window::DOCUMENT;
use crate::trace::Trace;

/// Every system there is.
const SYSTEMS: [System; 4] = [System::Windows, System::Gnome, System::Kde, System::Plain];

/// The names of `places`, a thing that is no command in brackets.
fn names(places: &[Place]) -> Vec<String> {
    places
        .iter()
        .map(|place| match place {
            Place::Command(index) => ENTRIES[*index].label.to_owned(),
            Place::Menu(menu) => format!("{} ▸", menu.label),
            other => format!("[{other:?}]"),
        })
        .collect()
}

#[test]
fn every_name_in_a_row_is_in_the_table() {
    for slots in [ONE_ROW, HEADER, FOOT] {
        assert_eq!(places(slots).len(), slots.len());
    }
    for tool in [
        Tool::TextBox,
        Tool::AttachedFile,
        Tool::HeldThing,
        Tool::Measure,
    ] {
        assert!(named(tool.label()).is_some(), "{}", tool.label());
    }
}

/// The one row holds what the table's own column says it does, in the same order.
#[test]
fn the_one_row_is_the_table_s() {
    let row = layout(System::Kde).row;
    let mut commands: Vec<&str> = row
        .iter()
        .filter_map(|place| match place {
            Place::Command(index) => Some(ENTRIES[*index].label),
            _ => None,
        })
        .collect();
    // At its end, the button to the other form.
    assert_eq!(commands.pop(), Some(LARGE));
    let stated: Vec<&str> = plain_row().iter().map(|entry| entry.label).collect();
    assert_eq!(commands, stated);
}

/// ADR 11126's first sentence: page, size and task can be read on every system.
#[test]
fn page_size_and_task_are_in_sight_everywhere() {
    for system in SYSTEMS {
        let layout = layout(system);
        let all: Vec<Place> = layout.row.into_iter().chain(layout.foot).collect();
        for place in [Place::Page, Place::Size, Place::Task, Place::Hand] {
            assert_eq!(
                all.iter().filter(|one| **one == place).count(),
                1,
                "{place:?} on {system:?}"
            );
        }
    }
}

/// ADR 11126's errand *highlight words already marked* is one step wherever the row has no room for
/// the button: it comes with the marking, and can be pressed then.
#[test]
fn highlight_is_one_step_away_once_words_are_marked() {
    let highlight = Place::Command(named("Highlight").expect("it is in the table"));
    for system in SYSTEMS {
        let layout = layout(system);
        assert!(
            layout.row.contains(&highlight) != layout.for_marked_words.contains(&highlight),
            "{system:?}"
        );
    }
}

/// Every button without words has a picture. That it lies in its square is `crate::picture`'s test.
#[test]
fn a_button_without_words_has_a_picture() {
    let wordless = ENTRIES
        .iter()
        .filter(|entry| stands_without_words(entry))
        .map(|entry| entry.label);
    for label in wordless.chain(std::iter::once(MORE)) {
        assert!(crate::picture::picture(label).is_some(), "{label}");
    }
}

#[test]
fn a_bar_holds_its_task_but_for_what_the_row_shows() {
    assert_eq!(bar(System::Kde, Task::Read), Bar::default());
    let comment = bar(System::Kde, Task::Comment);
    assert_eq!(
        names(&comment.shown),
        [
            "Note",
            "[Line]",
            "Underline",
            "Strike Out",
            "[Line]",
            "Measure",
            "[Line]",
            "Reply",
            "Done",
            "Next Comment"
        ]
    );
    assert_eq!(
        names(&comment.behind),
        [
            "Wavy Underline",
            "[Line]",
            "Attach a File to a Page…",
            "[Line]",
            "Previous Comment",
            "Mark As ▸"
        ]
    );
    // GNOME's header bar has neither the highlight nor the text box, and its foot has the text box: its
    // bar has the highlight.
    assert_eq!(
        names(&bar(System::Gnome, Task::Comment).shown),
        [
            "Highlight",
            "[Line]",
            "Note",
            "[Line]",
            "Underline",
            "Strike Out",
            "[Line]",
            "Measure",
            "[Line]",
            "Reply",
            "Done",
            "Next Comment"
        ]
    );
    let document = bar(System::Kde, Task::Document);
    assert_eq!(
        names(&document.shown),
        [
            "Make Smaller…",
            "[Line]",
            "Make an Archive Copy…",
            "[Line]",
            "Attach a File…",
            "Earlier States…",
            "[Line]",
            "What This Document May Do…"
        ]
    );
    assert_eq!(
        names(&document.behind),
        [
            "Choose the Archive Kind…",
            "Stop the Conversion",
            "[Line]",
            "Remove an Attached File…"
        ]
    );
}

/// Each command of a task a person can choose is in its bar, behind it, or in the row: none is lost.
#[test]
fn a_task_loses_no_command() {
    for system in SYSTEMS {
        let above = layout(system);
        for task in [Task::Comment, Task::Document] {
            let bar = bar(system, task);
            let all: Vec<&Place> = above
                .row
                .iter()
                .chain(&above.foot)
                .chain(&bar.shown)
                .chain(&bar.behind)
                .collect();
            for (index, entry) in ENTRIES.iter().enumerate() {
                let place = entry.within.map_or(Place::Command(index), Place::Menu);
                assert!(
                    entry.task != task || all.contains(&&place),
                    "{} on {system:?}",
                    entry.label
                );
            }
        }
    }
}

/// What stays in sight of `places`, each command and field ten wide and each line one.
fn left(places: &[Place], room: i32) -> Vec<String> {
    let widths: Vec<i32> = places
        .iter()
        .map(|place| match place {
            Place::Line => 1,
            Place::Space | Place::Hand => 0,
            _ => 10,
        })
        .collect();
    let stays = fit(places, &widths, room, 10);
    let kept: Vec<Place> = places
        .iter()
        .zip(stays)
        .filter(|(place, stays)| *stays && !matches!(place, Place::Space | Place::Hand))
        .map(|(place, _)| *place)
        .collect();
    names(&kept)
}

#[test]
fn a_narrow_row_gives_up_its_last_things_first_and_the_page_last() {
    let row = layout(System::Kde).row;
    let whole = left(&row, 1000);
    assert_eq!(whole.first().map(String::as_str), Some("Side Panel"));
    assert_eq!(whole.last().map(String::as_str), Some(LARGE));
    // 19 buttons and fields are 190 wide and the six lines 6; one less has no room for all.
    assert_eq!(left(&row, 196), whole);
    let narrower = left(&row, 195);
    // The list of commands opens without its button, which so goes before the last.
    assert_eq!(narrower.last().map(String::as_str), Some("Print…"));
    assert!(!narrower.contains(&COMMANDS.to_owned()), "{narrower:?}");
    let narrow = left(&row, 60);
    assert_eq!(
        narrow,
        [
            "Side Panel",
            "[Line]",
            "Back",
            "[Line]",
            "[Page]",
            "[Line]",
            "[Size]"
        ]
    );
    assert_eq!(left(&row, 35), ["[Page]", "[Line]", "[Size]"]);
    assert_eq!(left(&row, 20), ["[Page]"], "the page's number goes last");
}

#[test]
fn a_size_is_a_name_or_a_number_with_or_without_its_sign() {
    let zoomed = |typed: &str| match size_typed(typed) {
        Ok(Command::Zoom { zoom, at: None }) => zoom,
        other => panic!("{typed}: {other:?}"),
    };
    assert_eq!(zoomed("100"), Zoom::Scale(ACTUAL_SIZE));
    assert_eq!(zoomed(" 100 % "), Zoom::Scale(ACTUAL_SIZE));
    assert_eq!(zoomed("12,5%"), Zoom::Scale(ACTUAL_SIZE * 0.125));
    assert_eq!(zoomed("fit width"), Zoom::FitWidth);
    assert_eq!(
        zoomed("87% · Fit Page"),
        Zoom::FitPage,
        "the field's own words"
    );
    for (label, zoom) in SIZES {
        assert_eq!(zoomed(label), zoom);
    }
    for wrong in ["", "0", "-5", "6401", "large", "NaN", "inf"] {
        let said = size_typed(wrong).expect_err(wrong);
        assert!(said.contains("from 1 to 6400"), "{said}");
    }
}

/// Four pages named i, ii, 1 and 2 (§12.4.2's own way of numbering front matter), with the word
/// *Words* on each.
fn four_pages() -> Vec<u8> {
    let content = "BT /F1 24 Tf 40 100 Td (Words) Tj ET";
    let mut objects =
        vec![
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /r >> 2 << /S /D >>] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R 7 0 R 8 0 R] /Count 4 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    for _ in 0..4 {
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents 4 0 R >>"
                .to_owned(),
        );
    }
    let mut file = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend(format!("{} 0 obj\n{object}\nendobj\n", at.saturating_add(1)).bytes());
    }
    let xref = file.len();
    file.extend(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        )
        .bytes(),
    );
    for offset in offsets {
        file.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    file.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len().saturating_add(1)
        )
        .bytes(),
    );
    file
}

/// A window of 600 by 400 over [`four_pages`], with no toolkit.
pub(crate) fn window() -> WindowState {
    let mut viewer: Seat = crate::loading::viewer((600, 400));
    let events: Vec<_> = viewer.handle(Command::Open {
        id: DOCUMENT,
        bytes: four_pages().into(),
        password: None,
        fragment: None,
    });
    assert!(!events.is_empty());
    let mut window = WindowState::new(
        Path::new("four.pdf"),
        four_pages().into(),
        None,
        Trace::off(std::time::Instant::now()),
        crate::Ahead::page_sized(),
        pdf_model::view::WidgetAppearances::Delegated,
        crate::Settings {
            restrictions: viewer_core::RestrictionPolicy::uniform(
                viewer_core::RestrictionLevel::Off,
            ),
            links: crate::Links::Refuse,
            remote_documents: crate::RemoteDocuments::Refuse,
            embedded_documents: crate::EmbeddedDocuments::Refuse,
            submissions: crate::Submissions::Refuse,
            separations: false,
            scripts: crate::Scripts::Off,
            launched_documents: crate::LaunchedDocuments::Refuse,
            media_files: crate::MediaFiles::Refuse,
            import_data: crate::ImportedData::Ask,
            full_screen: crate::FullScreen::Ask,
            print_losses: crate::printing::PrintLosses::Ask,
        },
    );
    window.viewer = viewer;
    window
}

pub(crate) fn looked(window: &mut WindowState) -> Look {
    look(window, System::Kde, 1.0, false)
}

#[test]
fn the_page_s_field_shows_the_name_and_the_place() {
    let mut window = window();
    assert_eq!(
        looked(&mut window).page,
        PageField {
            shown: "i".to_owned(),
            beside: "(1 of 4)".to_owned()
        }
    );
    // "1" is the third page's name and the first page's place: the name wins.
    let go = page_typed(&window.viewer, " 1 ").expect("a page");
    assert!(matches!(go, Command::GoTo(PageTarget::Index(2))), "{go:?}");
    window.viewer.handle(go).into_iter().for_each(drop);
    assert_eq!(
        looked(&mut window).page,
        PageField {
            shown: "1".to_owned(),
            beside: "(3 of 4)".to_owned()
        }
    );
    for (typed, index) in [("ii", 1), ("II", 1), ("3", 2), ("4", 3)] {
        let go = page_typed(&window.viewer, typed).expect(typed);
        assert!(
            matches!(go, Command::GoTo(PageTarget::Index(at)) if at == index),
            "{typed}: {go:?}"
        );
    }
    for wrong in ["5", "0", "iii", "-1"] {
        let said = page_typed(&window.viewer, wrong).expect_err(wrong);
        assert!(said.contains("4 pages"), "{said}");
    }
}

/// The size is said in hundredths of the size on paper, 96 logical pixels to the inch, whatever the
/// display's scale, with the way of fitting that is on.
#[test]
fn the_size_s_field_says_which_way_of_fitting_is_on() {
    let mut window = window();
    // A page 300 by 200 in a window of 600 by 400 is drawn at 2 pixels a point: 150%.
    assert_eq!(looked(&mut window).size.shown, "150% · Fit Page");
    assert_eq!(looked(&mut window).size.chosen, Some(0));
    window
        .viewer
        .handle(size_typed("75").expect("a size"))
        .into_iter()
        .for_each(drop);
    assert_eq!(looked(&mut window).size.shown, "75%");
    assert_eq!(looked(&mut window).size.chosen, Some(4));
    window
        .viewer
        .handle(size_typed("80").expect("a size"))
        .into_iter()
        .for_each(drop);
    assert_eq!(looked(&mut window).size.chosen, None);
}

/// The names of the buttons that are lit.
fn on(look: &Look) -> Vec<&'static str> {
    look.lit
        .iter()
        .filter(|lit| lit.on)
        .map(|lit| ENTRIES[lit.entry].label)
        .collect()
}

#[test]
fn a_tool_brings_its_bar_and_is_the_only_one() {
    let mut window = window();
    assert_eq!(looked(&mut window).task, Task::Read);
    window.showing.measuring.toggle();
    let look = looked(&mut window);
    assert_eq!((look.task, look.aim), (Task::Comment, Aim::Point));
    assert_eq!(on(&look), ["Measure"]);
    // Another taken up puts the first down, and the other way round.
    window.showing.annotating.toggle_free_text();
    let look = looked(&mut window);
    assert_eq!(on(&look), ["Text Box"]);
    assert!(!window.showing.measuring.is_on());
    window.showing.measuring.toggle();
    assert_eq!(on(&looked(&mut window)), ["Measure"]);
    assert!(!window.showing.annotating.is_armed());
    // A person may choose another bar with the tool still in the hand, and sees it there.
    window.tools.task = Task::Read;
    let look = looked(&mut window);
    assert_eq!(look.task, Task::Read);
    assert_eq!(look.apart.map(|at| ENTRIES[at].label), Some("Measure"));
}

/// A task is found in both forms or in neither: every tab of the ribbon has its bar, and no bar but
/// *Read*'s is empty, whichever system the window is for (ADR 11296).
#[test]
fn a_task_has_a_tab_and_a_bar() {
    assert_eq!(ribbon::tabs().collect::<Vec<_>>(), TASKS);
    for system in [System::Gnome, System::Kde, System::Windows, System::Plain] {
        for task in TASKS {
            let empty = bar(system, task).shown.is_empty();
            assert_eq!(empty, task == Task::Read, "{task:?} on {system:?}");
            let tools = Tools {
                task,
                ..Tools::default()
            };
            assert_eq!(has_a_bar(tools), !empty, "{task:?} on {system:?}");
        }
    }
}

/// Of two tools the newer is in the hand, its bar comes with it, and its button is there.
#[test]
fn a_tool_brings_the_bar_that_has_it() {
    let mut window = window();
    window.showing.measuring.toggle();
    assert_eq!(looked(&mut window).task, Task::Comment);
    window.showing.annotating.toggle_arranging();
    let look = looked(&mut window);
    assert_eq!((look.task, look.apart), (Task::Edit, None));
    assert_eq!(on(&look), ["Move or Resize"]);
    assert!(!window.showing.measuring.is_on(), "one tool in the hand");
    // Another task may be chosen while it is held, and the row itself then shows it.
    window.tools.task = Task::Sign;
    let look = looked(&mut window);
    assert_eq!(look.task, Task::Sign);
    assert_eq!(
        look.apart.map(|at| ENTRIES[at].label),
        Some("Move or Resize")
    );
}

#[test]
fn escape_goes_back_one_step_at_a_time() {
    let mut window = window();
    window.showing.measuring.toggle();
    window.showing.measuring.point((10.0, 10.0));
    assert_eq!(looked(&mut window).task, Task::Comment);
    assert!(step_back(&mut window).is_some(), "the path");
    assert!(window.showing.measuring.is_on());
    assert!(step_back(&mut window).is_some(), "the tool");
    assert_eq!(looked(&mut window).aim, Aim::Nothing);
    assert_eq!(window.tools.task, Task::Comment);
    assert!(step_back(&mut window).is_some(), "the bar");
    assert_eq!(looked(&mut window).task, Task::Read);
    assert_eq!(step_back(&mut window), None, "nothing is left");
}

/// Marked words keep the bar: Escape takes the marking away first, which is the key table's own.
#[test]
fn escape_unmarks_before_it_closes_the_bar() {
    let mut window = window();
    window.tools.task = Task::Comment;
    let highlight = |look: &Look| {
        look.lit
            .iter()
            .find(|lit| ENTRIES[lit.entry].label == "Highlight")
            .and_then(|lit| lit.dimmed)
    };
    assert!(
        highlight(&looked(&mut window)).is_some(),
        "nothing is marked"
    );
    window
        .viewer
        .handle(Command::Select(viewer_core::Selection::All))
        .into_iter()
        .for_each(drop);
    assert_eq!(highlight(&looked(&mut window)), None);
    assert_eq!(step_back(&mut window), None);
    window
        .viewer
        .handle(Command::Select(viewer_core::Selection::None))
        .into_iter()
        .for_each(drop);
    assert!(step_back(&mut window).is_some());
}

/// A double click keeps the text box in the hand after a box is drawn; once, it puts itself down.
#[test]
fn a_kept_tool_is_not_put_down_by_its_use() {
    use viewer_core::PointerAction;
    let mut window = window();
    let draw = |window: &mut WindowState| {
        for (at, action) in [
            ((20.0, 20.0), PointerAction::Pressed),
            ((90.0, 60.0), PointerAction::Released),
        ] {
            let _ = window
                .showing
                .annotating
                .pointer(&window.viewer, at, action);
        }
    };
    window.showing.annotating.toggle_free_text();
    draw(&mut window);
    assert_eq!(looked(&mut window).aim, Aim::Nothing);
    window.showing.annotating.toggle_free_text();
    keep_in_the_hand(&mut window);
    draw(&mut window);
    assert_eq!(looked(&mut window).aim, Aim::Point);
    assert!(step_back(&mut window).is_some());
    assert_eq!(looked(&mut window).aim, Aim::Nothing);
    window.showing.annotating.toggle_free_text();
    draw(&mut window);
    assert_eq!(
        looked(&mut window).aim,
        Aim::Nothing,
        "keeping ends with putting down"
    );
}

/// A screen reader hears of a button that can be on whether it is; the button for the other form is
/// there only while that form is not, and has nothing to say of the kind.
#[test]
fn the_button_for_the_other_form_is_no_switch() {
    for system in SYSTEMS {
        for form in ["Large with Words", "Small in One Row"] {
            let entry = &ENTRIES[named(form).expect("the table has both forms")];
            assert!(entry.is_switch(system), "{form} is ticked in a menu");
            assert!(!can_stand_as_on(entry, system), "{form}");
        }
    }
}
