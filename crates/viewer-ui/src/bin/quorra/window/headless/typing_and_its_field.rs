//! The keyboard stays with the field it was given to, or leaves it with a commit (ADR 10050).

use viewer_core::{Answer, Command, Query};
use winit::event::{ElementState, MouseScrollDelta};
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, value_of, window_on};
use crate::app::App;

/// The window on a form of `objects`, whose 1 is the catalogue naming `fields` and whose 2 is the
/// page tree of `pages`.
pub(super) fn form(name: &str, fields: &str, pages: (&str, usize), objects: &[&str]) -> App {
    let document = temporary(name);
    let catalogue = format!(
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{fields}] {} >> >>",
        "/DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont \
         /Helvetica /Encoding /WinAnsiEncoding >> >> >>"
    );
    let tree = format!("<< /Type /Pages /Kids [{}] /Count {} >>", pages.0, pages.1);
    let mut all = vec![catalogue.as_str(), tree.as_str()];
    all.extend(objects);
    std::fs::write(&document, file_of(&all)).expect("write the form");
    let app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    app
}

/// A press and its release at a point of page one's own space.
pub(super) fn press(app: &mut App, x: f32, y: f32) {
    let point = at(app, x, y);
    app.click_page(point, ElementState::Pressed);
    app.click_page(point, ElementState::Released);
}

/// `text`, one key at a time.
pub(super) fn type_in(app: &mut App, text: &str) {
    for character in text.chars() {
        let mut typed = [0; 4];
        app.pressed(&Key::Character(character.encode_utf8(&mut typed)));
    }
}

/// What the text fields here share.
pub(super) const TEXT: &str = "/Type /Annot /Subtype /Widget /FT /Tx /DA (/Helv 12 Tf 0 g)";

/// ISO 32000-2 Table 197, `/Bl`: "An action that shall be performed when the annotation loses the
/// input focus" — which is where the core commits the field. A page turned by a key takes the
/// focus, so it takes the keyboard too: the next character is not the other page's field's.
#[test]
fn a_page_turned_under_the_typing_ends_it() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots";
    let first = format!("<< {TEXT} /T (a) /Rect [20 300 220 330] >>");
    let second = format!("<< {TEXT} /T (b) /Rect [20 300 220 330] >>");
    let mut app = form(
        "typing-turn.pdf",
        "5 0 R 6 0 R",
        ("3 0 R 4 0 R", 2),
        &[
            &format!("{page} [5 0 R] >>"),
            &format!("{page} [6 0 R] >>"),
            &first,
            &second,
        ],
    );
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "x");
    app.pressed(&Key::Named(NamedKey::PageDown));
    assert!(matches!(
        app.viewer.query(Query::CurrentPage),
        Answer::Page { index: 1, .. }
    ));
    assert!(app.typing.is_none(), "the page turned has the keyboard");
    type_in(&mut app, "y");
    assert_eq!(value_of(&app, "b").as_deref(), Some(""));
    app.pressed(&Key::Named(NamedKey::PageUp));
    assert_eq!(value_of(&app, "a").as_deref(), Some("x"));
}

/// The wheel moves the page under the pointer and not the field the person is filling in: the key
/// after it types into the field that was pressed, although another field is now where it was.
#[test]
fn a_page_scrolled_under_the_typing_leaves_it_in_its_field() {
    let upper = format!("<< {TEXT} /T (upper) /Rect [20 300 220 330] >>");
    let lower = format!("<< {TEXT} /T (lower) /Rect [20 250 220 280] >>");
    let mut app = form(
        "typing-wheel.pdf",
        "4 0 R 5 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
            &upper,
            &lower,
        ],
    );
    app.dispatch(Command::Zoom {
        zoom: viewer_core::Zoom::Scale(4.0),
        at: None,
    });
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "x");
    let (_, stood) = at(&app, 120.0, 315.0);
    // Fifty points of the page at a magnification of four.
    app.wheel(MouseScrollDelta::PixelDelta(
        winit::dpi::PhysicalPosition::new(0.0, -200.0),
    ));
    let (_, stands) = at(&app, 120.0, 265.0);
    assert!(
        (stands - stood).abs() < 1.0,
        "the lower field came under the point"
    );
    type_in(&mut app, "y");
    assert_eq!(value_of(&app, "upper").as_deref(), Some("xy"));
    assert_eq!(value_of(&app, "lower").as_deref(), Some(""));
}

/// §12.7.5.3's Multiline: "If set, the field may contain multiple lines of text". An arrow goes
/// between them, and the page does not scroll under the caret.
#[test]
fn an_arrow_moves_the_caret_between_the_lines_of_a_field() {
    let field = format!("<< {TEXT} /Ff 4096 /T (lines) /Rect [20 200 220 330] >>");
    let mut app = form(
        "typing-lines.pdf",
        "4 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            &field,
        ],
    );
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "ab");
    app.pressed(&Key::Named(NamedKey::Enter));
    type_in(&mut app, "cd");
    let caret = |app: &App| app.typing.map(|typing| typing.caret);
    assert_eq!(caret(&app), Some(5));
    app.pressed(&Key::Named(NamedKey::ArrowUp));
    assert_eq!(caret(&app), Some(2), "the end of the line above");
    app.pressed(&Key::Named(NamedKey::ArrowUp));
    assert_eq!(caret(&app), Some(2), "and there is none above that");
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    assert_eq!(caret(&app), Some(5));
}

/// §12.7.5.4's field takes the focus with the press that opens its list, so that the choice is
/// committed when a press elsewhere takes the focus: a total calculated from it follows.
#[test]
fn a_choice_made_in_a_list_is_committed_when_the_focus_leaves() {
    let document = super::listed_with_a_total("typing-choice.pdf", 0);
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    let before = value_of(&app, "total");
    press(&mut app, 120.0, 330.0);
    assert!(app.choosing.is_some(), "the press opens the list");
    assert!(app.arrow_on_choices(true), "and the arrow selects");
    assert_eq!(value_of(&app, "total"), before, "a selection is no commit");
    app.close_choices();
    press(&mut app, 390.0, 10.0);
    assert_ne!(value_of(&app, "total"), before, "the focus leaving is");
}

/// Reached with Tab and no pointer: Down steps a drop-down's selection, Space shows its options,
/// and Space turns a check box, where the key table has Space and the arrows move the page
/// (ADR 10053).
#[test]
fn a_choice_and_a_check_box_are_filled_from_the_keyboard() {
    let mut app = form(
        "typing-keys.pdf",
        "4 0 R 5 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /DA (/Helv 12 Tf 0 g) /T (drop) \
             /Rect [20 300 220 330] /Opt [(Red) (Green)] /V (Red) >>",
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [20 200 40 220] /AS /Off \
             /AP << /N << /Yes 6 0 R /Off 6 0 R >> >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        ],
    );
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    assert_eq!(value_of(&app, "drop").as_deref(), Some("Green"));
    app.pressed(&Key::Named(NamedKey::Space));
    assert!(app.choosing.is_some(), "Space shows the options");
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.choosing.is_none());
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Named(NamedKey::Space));
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        panic!("the fields are answered");
    };
    assert!(
        fields
            .iter()
            .any(|field| field.name.qualified == "box" && field.widgets.iter().any(|one| one.on)),
        "Space turns the box on"
    );
}

/// An editable combo box is typed into and stepped through alike.
#[test]
fn an_arrow_steps_an_editable_combo_box() {
    let mut app = form(
        "typing-combo.pdf",
        "4 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 393216 /DA (/Helv 12 Tf 0 g) /T (c) \
             /Rect [20 300 220 330] /Opt [(Red) (Green)] /V (Red) >>",
        ],
    );
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    assert_eq!(value_of(&app, "c").as_deref(), Some("Green"));
    type_in(&mut app, "s");
    assert_eq!(value_of(&app, "c").as_deref(), Some("Greens"));
}

/// The window on one page with one text field.
pub(super) fn one_field(name: &str) -> App {
    let field = format!("<< {TEXT} /T (a) /Rect [20 300 220 330] >>");
    form(
        name,
        "4 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            &field,
        ],
    )
}

/// ISO 32000-2 §12.5.1 has the focus on one annotation, and the characters go to it: a field drawn
/// over the middle of the focused one is not the one being filled in (review 3298, C05).
#[test]
fn a_tab_types_into_the_focused_field_and_not_the_one_over_it() {
    let under = format!("<< {TEXT} /T (under) /Rect [20 100 220 130] >>");
    let over = format!("<< {TEXT} /T (over) /Rect [100 105 130 125] >>");
    let mut app = form(
        "typing-under.pdf",
        "4 0 R 5 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Tabs /A \
             /Annots [4 0 R 5 0 R] >>",
            &under,
            &over,
        ],
    );
    app.pressed(&Key::Named(NamedKey::Tab));
    type_in(&mut app, "xy");
    assert_eq!(value_of(&app, "under").as_deref(), Some("xy"));
    assert_eq!(value_of(&app, "over").as_deref(), Some(""));
    app.pressed(&Key::Named(NamedKey::Tab));
    type_in(&mut app, "z");
    assert_eq!(value_of(&app, "over").as_deref(), Some("z"));
    assert_eq!(value_of(&app, "under").as_deref(), Some("xy"));
}

/// A field typed into, then a box clicked: one undo turns the box back and leaves the typing, which
/// the click committed as the focus left the field (ADR 10146).
#[test]
fn an_undo_of_a_clicked_box_leaves_the_typing_before_it() {
    let text = format!("<< {TEXT} /T (name) /Rect [20 300 220 330] >>");
    let mut app = form(
        "typing-then-box.pdf",
        "4 0 R 5 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
            &text,
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [20 200 40 220] /AS /Off \
             /AP << /N << /Yes 6 0 R /Off 6 0 R >> >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        ],
    );
    let on = |app: &App| {
        let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
            panic!("the fields are answered");
        };
        fields
            .iter()
            .any(|field| field.name.qualified == "box" && field.widgets.iter().any(|one| one.on))
    };
    press(&mut app, 120.0, 315.0);
    type_in(&mut app, "xy");
    press(&mut app, 30.0, 210.0);
    assert!(on(&app));
    app.dispatch(Command::Undo);
    assert!(!on(&app), "the box is turned back");
    assert_eq!(value_of(&app, "name").as_deref(), Some("xy"));
}

/// §12.5.2 draws a page's annotations in their order, so the focused field lies on the large one
/// before it and under the small one after it: it is on top wherever the small one is not, and the
/// characters are its own (ADR 10111).
#[test]
fn a_field_between_two_others_is_typed_into_where_it_is_on_top() {
    let large = format!("<< {TEXT} /T (large) /Rect [10 100 390 390] >>");
    let focused = format!("<< {TEXT} /T (focused) /Rect [100 300 300 330] >>");
    let small = format!("<< {TEXT} /T (small) /Rect [180 305 220 325] >>");
    let mut app = form(
        "typing-between.pdf",
        "4 0 R 5 0 R 6 0 R",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R 6 0 R] >>",
            &large,
            &focused,
            &small,
        ],
    );
    for _ in 0..3 {
        app.pressed(&Key::Named(NamedKey::Tab));
        if matches!(app.viewer.query(Query::Focus), Answer::Focus { object, .. } if object.number == 5)
        {
            break;
        }
    }
    type_in(&mut app, "xy");
    assert_eq!(value_of(&app, "focused").as_deref(), Some("xy"));
    assert_eq!(value_of(&app, "large").as_deref(), Some(""));
    assert_eq!(value_of(&app, "small").as_deref(), Some(""));
}
