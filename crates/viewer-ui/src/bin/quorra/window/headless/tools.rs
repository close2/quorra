//! The row of tools in the window that draws its own (ADRs 10752, 11297): one tool in the hand however
//! it was taken up, its bar with it, Escape one step at a time, and the two fields.

use viewer_core::{Answer, Query};
use viewer_host::menu::{ENTRIES, Task};
use viewer_host::tools::{Aim, Place};
use viewer_ui::chrome::ToolPart;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, window_on};
use crate::app::App;
use crate::tools::Strip;
use crate::typing::Drawing;

/// Three pages, the last of which the document calls *Annex*.
fn window(name: &str) -> App {
    let document = temporary(name);
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> >>";
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D >> 2 << /P (Annex) >>] >> >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
            page,
            page,
            page,
        ]),
    )
    .expect("write the document");
    let app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    app
}

/// The button of the command called `label`.
fn press(app: &mut App, label: &str) {
    let index = ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .expect("a command of the table");
    app.press_a_part(Strip::Row, ToolPart::At(Place::Command(index)), false);
}

fn typed(app: &mut App, words: &str) {
    for letter in words.chars() {
        app.pressed(&Key::Character(letter.to_string().as_str()));
    }
}

fn page(app: &App) -> usize {
    match app.viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => index,
        _ => usize::MAX,
    }
}

/// A letter takes a tool up as its button does, its bar comes, and the one before it goes down. Escape
/// gives up what is begun, then the tool, then the bar.
#[test]
fn one_tool_is_in_the_hand_and_escape_goes_back_by_steps() {
    let mut app = window("quorra-tools-hand.pdf");
    assert_eq!(app.tool_state.tools.task, Task::Read);
    app.pressed(&Key::Character("t"));
    assert_eq!(
        (app.aim(), app.tool_state.tools.task),
        (Aim::Point, Task::Comment)
    );
    app.pressed(&Key::Character("e"));
    assert_eq!(
        (app.aim(), app.tool_state.tools.task),
        (Aim::Thing, Task::Edit)
    );
    assert!(app.drawing.is_none(), "the text box went down");
    app.pressed(&Key::Character("m"));
    assert_eq!(
        (app.aim(), app.tool_state.tools.task),
        (Aim::Point, Task::Comment)
    );
    assert!(!app.arranging.is_arranging());
    app.measure((10.0, 10.0));

    let escape = Key::Named(NamedKey::Escape);
    app.pressed(&escape);
    assert!(
        app.measuring.is_on() && app.measuring.points().is_empty(),
        "the path"
    );
    app.pressed(&escape);
    assert_eq!(
        (app.aim(), app.measuring.is_on()),
        (Aim::Nothing, false),
        "the tool"
    );
    assert_eq!(app.tool_state.tools.task, Task::Comment);
    app.pressed(&escape);
    assert_eq!(app.tool_state.tools.task, Task::Read, "the bar");
}

/// Its button once more puts a tool down, and the second press of a double click keeps it.
#[test]
fn a_double_click_keeps_the_text_box() {
    let mut app = window("quorra-tools-kept.pdf");
    let draw = |app: &mut App| {
        for (at, element) in [
            ((50.0, 50.0), ElementState::Pressed),
            ((150.0, 90.0), ElementState::Released),
        ] {
            app.cursor = at;
            let drawing = app.drawing.expect("the tool is in the hand");
            app.draw_free_text(drawing, element);
        }
    };
    press(&mut app, "Text Box");
    draw(&mut app);
    assert_eq!(
        (app.drawing.is_some(), app.aim()),
        (false, Aim::Nothing),
        "used once, it goes down"
    );
    app.pressed(&Key::Named(NamedKey::Escape));

    press(&mut app, "Zoom In");
    press(&mut app, "Text Box");
    press(&mut app, "Text Box");
    draw(&mut app);
    assert!(matches!(app.drawing, Some(Drawing::Armed)), "kept");
}

/// The page's field takes the document's name for a page and a place, and says why another word means
/// nothing; the page stays. A letter typed there is no command.
#[test]
fn a_page_is_typed() {
    let mut app = window("quorra-tools-page.pdf");
    let field = ToolPart::At(Place::Page);
    let enter = Key::Named(NamedKey::Enter);
    app.press_a_part(Strip::Row, field, false);
    typed(&mut app, "2");
    app.pressed(&enter);
    assert_eq!(page(&app), 1);
    assert!(!app.tool_state.has_the_keyboard());

    app.press_a_part(Strip::Row, field, false);
    typed(&mut app, "met");
    app.pressed(&enter);
    assert_eq!((page(&app), app.aim()), (1, Aim::Nothing));
    assert!(app.tool_state.has_the_keyboard(), "it says why and waits");
    // What was wrong is replaced by what is typed next.
    typed(&mut app, "annex");
    app.pressed(&enter);
    assert_eq!(page(&app), 2);
}

/// The choice of the task opens on the one chosen, and choosing another brings its bar.
#[test]
fn a_task_is_chosen_from_its_list() {
    let mut app = window("quorra-tools-task.pdf");
    app.press_a_part(Strip::Row, ToolPart::At(Place::Task), true);
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert_eq!(app.tool_state.tools.task, Task::Comment);
    assert!(app.context_menu.is_none());
}

/// A file carried to the page is put down by the next press, which then is the page's again.
#[test]
fn a_file_is_put_on_the_page_by_a_press() {
    let mut app = window("quorra-tools-pin.pdf");
    let file = temporary("quorra-tools-pin.txt");
    std::fs::write(&file, "a file").expect("write the file to attach");
    let Ok(chosen) = viewer_host::attaching::read_to_attach(&file) else {
        panic!("a file that is there is read");
    };
    let _ = std::fs::remove_file(&file);
    let _ = app.arranging.carry(chosen);
    app.mind_the_tools();
    assert_eq!(
        (app.aim(), app.tool_state.tools.task),
        (Aim::Point, Task::Comment)
    );
    let place = at(&app, 200.0, 200.0);
    app.click_page(place, ElementState::Pressed);
    app.click_page(place, ElementState::Released);
    assert_eq!(app.aim(), Aim::Nothing, "put down by its use");
    assert!(app.dirty, "the pin is in the document");
    assert!(!app.dragging);
}

/// The row can be hidden, and its command, which stays in the list, brings it back.
#[test]
fn the_row_is_hidden_and_shown() {
    let mut app = window("quorra-tools-hidden.pdf");
    let entry = ENTRIES
        .iter()
        .find(|entry| entry.label == "Tool Bar")
        .expect("a command of the table");
    assert!(app.command_is_on(entry) && app.command_dimmed(entry).is_none());
    app.do_the_command(entry);
    assert!(!app.command_is_on(entry));
    app.do_the_command(entry);
    assert!(app.command_is_on(entry));
}
