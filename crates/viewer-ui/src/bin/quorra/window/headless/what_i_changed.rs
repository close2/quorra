//! *What I Changed* in the side panel (ADR 11280): told only while it is looked at, and worked by keys.

use viewer_host::Key;

use super::typing_and_its_field::{TEXT, form, press, type_in};
use super::value_of;
use crate::app::App;

/// What the panel's list says, as a screen reader is told it: each row, the one the keys act on in
/// brackets.
fn said(app: &App) -> Vec<String> {
    let asked = app.panel_aloud().expect("the keyboard is in the list");
    asked
        .parts
        .into_iter()
        .filter_map(|part| match part {
            viewer_accessibility::Part::Row { words, chosen } if chosen => {
                Some(format!("[{words}]"))
            }
            viewer_accessibility::Part::Row { words, .. } => Some(words),
            _ => None,
        })
        .skip_while(|words| words != "What I Changed")
        .collect()
}

#[test]
fn the_list_is_told_while_it_is_looked_at_and_worked_by_keys() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>";
    let mut app = form(
        "what-i-changed.pdf",
        "4 0 R 5 0 R",
        ("3 0 R", 1),
        &[
            page,
            &format!("<< {TEXT} /T (a) /Rect [20 300 220 330] >>"),
            &format!("<< {TEXT} /T (b) /Ff 8192 /Rect [20 200 220 230] >>"),
        ],
    );
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "x");
    press(&mut app, 120.0, 215.0);
    type_in(&mut app, "y");
    press(&mut app, 300.0, 50.0);
    app.fill_the_changes();
    assert_eq!(app.panel_aloud(), None, "the list is shut");

    app.show_the_changes();
    assert_eq!(
        said(&app),
        [
            "What I Changed",
            "Copy the List",
            "[\"b\" filled in, Page 1]",
            "\"x\" in \"a\", Page 1",
            "The Document as Opened"
        ]
    );
    // Down to the line of the first field, open it, and take it out; the keyboard stays on that line.
    for key in [Key::Down, Key::Right, Key::Down, Key::Down] {
        assert!(app.panel_key(key));
    }
    assert!(said(&app).contains(&"[Take This One Out]".to_owned()));
    app.panel_key(Key::Enter);
    app.fill_the_changes();
    assert_eq!(value_of(&app, "a").as_deref(), Some(""));
    assert_eq!(
        said(&app),
        [
            "What I Changed",
            "Copy the List",
            "Taken out: \"x\" in \"a\", Page 1",
            "\"b\" filled in, Page 1",
            "[\"x\" in \"a\", Page 1, taken out]",
            "Back to Here",
            "The Document as Opened"
        ]
    );
    let document = app.documents.focused();
    assert_eq!(
        viewer_host::past::written_out(&app.viewer, document),
        "\"b\" filled in on page 1\n",
        "what is in the document now, and nothing of a password's"
    );
    // Enter on a line goes there and gives the page the keyboard.
    app.panel_key(Key::Enter);
    assert!(!app.panel.has_the_keyboard());
}

/// Each line in sight gets its small picture while the window is drawn, and the shut list asks for none
/// (ADR 11535).
#[test]
fn the_lines_in_sight_get_their_pictures() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>";
    let mut app = form(
        "steps.pdf",
        "4 0 R",
        ("3 0 R", 1),
        &[page, &format!("<< {TEXT} /T (a) /Rect [20 300 220 330] >>")],
    );
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "x");
    press(&mut app, 300.0, 50.0);
    app.redraw();
    app.fill_the_changes();
    app.mind_the_steps_in(700, 1.0);
    assert!(!app.steps.wants_a_look(), "the list is shut");

    app.show_the_changes();
    app.fill_the_changes();
    let began = std::time::Instant::now();
    app.mind_the_steps_in(700, 1.0);
    while app.steps.wants_a_look() {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(1),
            "it comes to an end"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.mind_the_steps_in(700, 1.0);
    }
    let at = app.viewer.past(app.documents.focused())[0].at;
    assert!(app.steps.picture(at).is_some());
    assert_eq!(
        app.steps.bytes() % (72 * 48 * 4),
        0,
        "it is the only line with a place"
    );
}
