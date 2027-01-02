//! What a person types while a page is read is all in the field, and a close asks about it (ADR
//! 10181).
//!
//! This window keeps no text of its own: a key is made into an edit out of the value the viewer
//! answers with, so an edit that waited would be undone by the next. The read is one the test hands
//! out and takes in, because a window with no surface reads its pages where it stands.

use viewer_core::{Answer, Command, Edit, Entered, PageTarget, PointerAction, Query, Zoom};
use viewer_host::unsaved::Closing;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::typing_and_its_field::{TEXT, form, press, type_in};
use super::{open_beside, temporary, value_of};
use crate::app::App;
use crate::typing::{Drawing, Keyboard};

/// The window on a column of five pages at a scale of one, typing into the field at the foot of the
/// first, with the read of the fourth out.
fn typing_beside_a_read(name: &str) -> App {
    let mut app = column(name, &format!("<< {TEXT} /T (a) /Rect [20 20 220 50] >>"));
    press(&mut app, 120.0, 35.0);
    assert!(app.typing.is_some(), "the field has the keyboard");
    uncover(&mut app);
    app
}

/// The window on a column of five pages at a scale of one, `field` on the first.
fn column(name: &str, field: &str) -> App {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>";
    let mut app = form(
        name,
        "8 0 R",
        ("3 0 R 4 0 R 5 0 R 6 0 R 7 0 R", 5),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [8 0 R] >>",
            page,
            page,
            page,
            page,
            field,
            "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream",
        ],
    );
    app.dispatch(Command::Layout(
        pdf_model::viewer_preferences::PageLayout::OneColumn,
    ));
    app.dispatch(Command::Zoom {
        zoom: Zoom::Scale(1.0),
        at: None,
    });
    app
}

/// Hands out the read of the fourth page, which the view is moved to show the head of.
fn uncover(app: &mut App) {
    // Pages of 400 with a gap between them in a viewport of 1000: the fourth begins below 1200.
    app.viewer
        .handle_unread(Command::Scroll { dx: 0.0, dy: 300.0 })
        .into_iter()
        .for_each(drop);
    let read = app
        .viewer
        .read_out((800, 1000), 1.0)
        .expect("the fourth page is uncovered unread");
    app.turning = Some(crate::drawing_ahead().read_out(read, || ()));
}

/// Takes in every read out, as the loop does when a read's thread wakes it.
fn rest(app: &mut App) {
    while app.turning.is_some() {
        app.take_the_turn();
        std::thread::yield_now();
    }
    assert!(app.behind_the_turn.is_empty());
}

#[test]
fn five_keys_during_a_read_are_five_characters() {
    let mut app = typing_beside_a_read("typed-beside.pdf");
    type_in(&mut app, "ab");
    assert_eq!(value_of(&app, "a").as_deref(), Some("ab"));
    // A turn that waits, which is where an edit behind it would have waited too.
    app.dispatch(Command::GoTo(PageTarget::Last));
    assert_eq!(app.behind_the_turn.len(), 1, "the control: the turn waits");
    type_in(&mut app, "cde");
    assert_eq!(value_of(&app, "a").as_deref(), Some("abcde"));
    assert!(
        !app.may_close(Closing::Window),
        "a close asks about what was typed"
    );
    app.question_answered(false);
    rest(&mut app);
    app.dispatch(Command::GoTo(PageTarget::First));
    assert_eq!(value_of(&app, "a").as_deref(), Some("abcde"));
}

/// Behind something that may change the document an edit keeps its place. The key first has what waits
/// carried out, so that it is made into an edit of what the field then says.
#[test]
fn a_key_behind_what_an_edit_waits_for_has_it_done_first() {
    let mut app = typing_beside_a_read("typed-behind.pdf");
    app.dispatch(Command::Tick { millis: 0 });
    app.dispatch(Command::Separations(true));
    app.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("a"),
        value: Entered::Text("x".to_owned()),
    }));
    assert_eq!(app.behind_the_turn.len(), 3, "the control: the edit waits");
    assert!(!app.dirty, "the viewer was not given it");
    assert!(!app.may_close(Closing::Window), "and a close asks");
    app.question_answered(false);
    type_in(&mut app, "y");
    assert!(
        app.turning.is_some(),
        "the window did not stand still for it"
    );
    rest(&mut app);
    let value = value_of(&app, "a").expect("the field has a text value");
    assert!(value.contains('x') && value.contains('y'), "{value}");
}

/// **What a person types behind a click on a field is all in the field once its page is there** (ADR
/// 10734): the click waits for the read, the letters wait behind the click with the text they write, and
/// the window stands still for none of them.
#[test]
fn a_click_on_a_field_and_the_word_after_it_wait_together() {
    let mut app = column(
        "click-and-word.pdf",
        &format!("<< {TEXT} /T (a) /Rect [20 20 220 50] >>"),
    );
    uncover(&mut app);
    a_click_waits(&mut app);
    press(&mut app, 120.0, 35.0);
    type_in(&mut app, "save");
    assert!(app.turning.is_some(), "the read is still out");
    assert_eq!(value_of(&app, "a").as_deref(), Some(""));
    assert!(!app.may_close(Closing::Window), "and a close asks");
    app.question_answered(false);
    rest(&mut app);
    assert_eq!(value_of(&app, "a").as_deref(), Some("save"));
}

/// **A press that waits too long is said not to have been done, and never is** (ADR 10734). The letters
/// after it were for the field it was on, and are no commands of the page's.
#[test]
fn a_click_on_a_field_that_waits_too_long_is_given_up_with_the_word_after_it() {
    let mut app = column(
        "click-given-up.pdf",
        &format!("<< {TEXT} /T (a) /Rect [20 20 220 50] >>"),
    );
    uncover(&mut app);
    a_click_waits(&mut app);
    press(&mut app, 120.0, 35.0);
    type_in(&mut app, "a");
    let due = app.give_up_the_presses().expect("the loop wakes for it");
    assert!(due > std::time::Instant::now());
    assert_eq!(
        app.behind_the_turn.len(),
        4,
        "the click's two ends and the letter"
    );
    std::thread::sleep(viewer_host::in_order::KEPT_FOR);
    assert_eq!(app.give_up_the_presses(), None);
    assert_eq!(app.behind_the_turn.len(), 1, "the command still waits");
    assert!(app.turning.is_some(), "and the read is still out");
    type_in(&mut app, "e");
    assert!(!app.arranging.is_arranging(), "`e` was for the field");
    rest(&mut app);
    assert!(app.typing.is_none());
    assert_eq!(value_of(&app, "a").as_deref(), Some(""));
}

/// Something that waits behind the read and may change the document: a click where nothing is.
fn a_click_waits(app: &mut App) {
    app.dispatch(Command::Activate(pdf_syntax::ObjectId::new(3, 0)));
    assert_eq!(app.behind_the_turn.len(), 1, "the control: it waits");
}

/// Whether the check box or the list of [`column`] says `wanted` of itself.
fn control(app: &App) -> pdf_model::form::Control {
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        panic!("a form is open");
    };
    let field = fields.first().expect("page one has one field");
    field.control.clone()
}

/// A box on page one, on under the name `Yes`.
const BOX: &str = "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /V /Off /AS /Off \
                   /Rect [20 20 60 60] /AP << /N << /Yes 9 0 R /Off 9 0 R >> >> >>";

/// **A letter typed for a field that a turn took away is no command of the page's** (ADR 10192). The
/// press on the field waited for by the turn has the turn made first, and the page it lands on is
/// another; `s` there would save, so the letters are said and do nothing until the person has seen it.
#[test]
fn a_letter_for_a_field_that_a_turn_took_away_is_no_command() {
    let mut app = column(
        "astray.pdf",
        &format!("<< {TEXT} /T (a) /Rect [20 20 220 50] >>"),
    );
    uncover(&mut app);
    app.dispatch(Command::GoTo(PageTarget::Last));
    press(&mut app, 120.0, 35.0);
    rest(&mut app);
    assert!(app.typing.is_none(), "no field stands there now");
    assert_eq!(app.keyboard, Keyboard::Astray);
    type_in(&mut app, "e");
    assert!(
        !app.arranging.is_arranging(),
        "`e` is the page's key to arrange by"
    );
    app.pressed(&Key::Named(NamedKey::Escape));
    type_in(&mut app, "e");
    assert!(
        app.arranging.is_arranging(),
        "the control: and is again now"
    );
}

/// The same where the person was typing already: what they type until the turn is made is in the field,
/// and what they type just after it goes nowhere.
#[test]
fn a_letter_after_the_turn_that_took_its_field_is_no_command() {
    let mut app = typing_beside_a_read("astray-after.pdf");
    app.pressed(&Key::Named(NamedKey::PageDown));
    app.dispatch(Command::GoTo(PageTarget::Last));
    type_in(&mut app, "be");
    assert_eq!(value_of(&app, "a").as_deref(), Some("be"));
    rest(&mut app);
    assert!(app.typing.is_none(), "the turn took the field away");
    type_in(&mut app, "e");
    assert!(!app.arranging.is_arranging());
}

/// ISO 32000-2 Table 231 bit 14: the document answers with bullets, so the characters are this window's
/// to hold — through a page turn that waits, and through one that turns nothing.
#[test]
fn a_password_typed_beside_a_turn_keeps_its_characters() {
    let field = format!("<< {TEXT} /T (a) /Ff 8192 /Rect [20 20 220 50] >>");
    let held = |app: &App| {
        let typing = app.typing.expect("the field has the keyboard");
        app.typed_password(typing)
    };
    let mut app = column("password-beside.pdf", &field);
    press(&mut app, 120.0, 35.0);
    uncover(&mut app);
    type_in(&mut app, "ab");
    app.pressed(&Key::Named(NamedKey::PageDown));
    assert!(
        !app.behind_the_turn.is_empty(),
        "the control: the turn waits"
    );
    type_in(&mut app, "c");
    assert_eq!(held(&app).as_deref(), Some("abc"));
    rest(&mut app);

    let mut app = column("password-last.pdf", &field);
    app.dispatch(Command::GoTo(PageTarget::First));
    press(&mut app, 120.0, 35.0);
    type_in(&mut app, "ab");
    app.pressed(&Key::Named(NamedKey::PageUp));
    type_in(&mut app, "c");
    assert_eq!(
        held(&app).as_deref(),
        Some("abc"),
        "no page before the first"
    );
}

/// **Two clicks on a check box leave it as it was** (ADR 10192), whatever waits behind a read: each is
/// the other value than the box has, so what waits is carried out before the box is asked.
#[test]
fn two_clicks_on_a_box_behind_what_waits_leave_it_as_it_was() {
    let mut app = column("box-behind.pdf", BOX);
    uncover(&mut app);
    a_click_waits(&mut app);
    let on = |app: &App| {
        matches!(
            control(app),
            pdf_model::form::Control::CheckBox { on: true, .. }
        )
    };
    press(&mut app, 40.0, 40.0);
    assert!(!on(&app), "the window did not stand still for it");
    rest(&mut app);
    assert!(on(&app), "the first click turns it on");
    uncover_again(&mut app);
    a_click_waits(&mut app);
    press(&mut app, 40.0, 40.0);
    rest(&mut app);
    assert!(!on(&app), "and the second off");
}

/// Every page on the screen changed at once, and the read of them handed out.
fn uncover_again(app: &mut App) {
    app.viewer
        .handle_unread(Command::Separations(true))
        .into_iter()
        .for_each(drop);
    let read = app
        .viewer
        .read_out((800, 1000), 1.0)
        .expect("the pages are read again");
    app.turning = Some(crate::drawing_ahead().read_out(read, || ()));
}

/// A key on a list with the focus selects the option after the one selected, so each key is made after
/// the one before it is done.
#[test]
fn two_arrows_on_a_list_behind_what_waits_are_two_options() {
    let list = "<< /Type /Annot /Subtype /Widget /FT /Ch /T (l) /DA (/Helv 12 Tf 0 g) \
                /Opt [(one) (two) (three) (four)] /V (one) /Rect [20 20 220 100] >>";
    let mut app = column("list-behind.pdf", list);
    app.dispatch(Command::Focused(viewer_core::FocusMove::Next));
    uncover(&mut app);
    a_click_waits(&mut app);
    // The arrow before it, made and waiting: the next key counts from where it leaves the list.
    app.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("l"),
        value: Entered::Chosen(vec![1]),
    }));
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    rest(&mut app);
    let pdf_model::form::Control::Choice(choice) = control(&app) else {
        panic!("page one's field is a list");
    };
    assert_eq!(choice.selected, [2]);
}

/// A press beside a read that nothing waits behind waits for nothing itself.
#[test]
fn a_press_beside_a_read_stops_nothing() {
    let mut app = column("press-beside.pdf", BOX);
    uncover(&mut app);
    press(&mut app, 40.0, 40.0);
    assert!(app.turning.is_some(), "the read is still out");
    app.dispatch(Command::Pointer {
        at: (5.0, 5.0),
        action: PointerAction::Moved,
    });
    rest(&mut app);
}

/// Two tabs on copies of one form, a check box at the same place in both, the first in front with a
/// read out and something waiting behind it; and the second's name.
fn two_tabs(name: &str) -> (App, viewer_core::DocumentId) {
    two_tabs_of(name, BOX)
}

/// [`two_tabs`], `annotation` in the place of the check box.
fn two_tabs_of(name: &str, annotation: &str) -> (App, viewer_core::DocumentId) {
    let mut app = column(name, annotation);
    let copy = temporary(&format!("copy-{name}"));
    let bytes = app
        .viewer
        .file_of(crate::DOCUMENT)
        .expect("the first is open");
    std::fs::write(&copy, bytes.whole().expect("it is read")).expect("a copy is written");
    open_beside(&mut app, &copy, false);
    let second = app.documents.focused();
    assert_ne!(second, crate::DOCUMENT, "the copy is in front");
    app.dispatch(Command::Layout(
        pdf_model::viewer_preferences::PageLayout::OneColumn,
    ));
    app.dispatch(Command::Zoom {
        zoom: Zoom::Scale(1.0),
        at: None,
    });
    // As far down as the first will be, so that the two boxes are under one point of the window.
    app.dispatch(Command::Scroll { dx: 0.0, dy: 300.0 });
    app.show_document(crate::DOCUMENT);
    uncover(&mut app);
    a_click_waits(&mut app);
    (app, second)
}

/// Whether the box of the document in front is on.
fn is_on(app: &App) -> bool {
    matches!(
        control(app),
        pdf_model::form::Control::CheckBox { on: true, .. }
    )
}

/// A tab chosen while a page is read leaves the first document's page on the screen until the read is
/// in. A press on it is no press on the second's page, however alike the two are (ADR 10262).
#[test]
fn a_press_after_a_change_of_tab_that_waits_does_nothing_in_the_other() {
    let (mut app, second) = two_tabs("other-tab.pdf");
    app.show_document(second);
    assert!(!app.behind_the_turn.is_empty(), "the control: it waits");
    press(&mut app, 40.0, 40.0);
    rest(&mut app);
    let front = app.viewer.in_front().expect("a document is in front");
    assert_eq!(front.document(), second);
    assert!(!is_on(&app), "the second's box is as it was");
    press(&mut app, 40.0, 40.0);
    assert!(is_on(&app), "the control: a press the person sees");
    app.show_document(crate::DOCUMENT);
    rest(&mut app);
    assert!(!is_on(&app), "and the first's was not turned either");
}

/// A close names the document an edit waits for, and not the tab that was chosen since.
#[test]
fn a_close_asks_about_the_document_whose_edit_waits() {
    let (mut app, second) = two_tabs("other-close.pdf");
    app.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("b"),
        value: Entered::Text("Yes".to_owned()),
    }));
    app.show_document(second);
    assert!(
        app.may_close(Closing::Tab),
        "the tab in front holds no work"
    );
    assert!(!app.may_close(Closing::Window), "the one behind does");
}

/// §12.5.6.6's rectangle drawn while something waits is made once that is done, and typed into: made
/// behind it, there was nothing there yet to type into, and the window said that none was made.
#[test]
fn a_rectangle_drawn_while_something_waits_is_typed_into() {
    let (mut app, _) = two_tabs("drawn-waits.pdf");
    app.drawing = Some(Drawing::Armed);
    for (cursor, element) in [
        ((100.0, 20.0), ElementState::Pressed),
        ((220.0, 60.0), ElementState::Released),
    ] {
        app.cursor = cursor;
        let drawing = app.drawing.expect("the rectangle is being drawn");
        app.draw_free_text(drawing, element);
    }
    rest(&mut app);
    assert!(app.typing.is_some(), "and the rectangle has the keyboard");
}

/// What a person holds in the tab that was chosen is outlined and deleted once its page is the one on
/// the screen, and not while the first document's still is.
#[test]
fn what_is_held_in_a_tab_that_waits_is_neither_outlined_nor_let_go() {
    let square = "<< /Type /Annot /Subtype /Square /Rect [20 20 120 120] /C [1 0 0] /F 4 >>";
    let (mut app, second) = two_tabs_of("held-waits.pdf", square);
    rest(&mut app);
    app.show_document(second);
    app.pressed(&Key::Character("e"));
    press(&mut app, 70.0, 70.0);
    let held = app.arranging.held();
    assert!(held.is_some(), "the control: it is held");
    assert!(
        app.held_list((0.0, 0.0), 800, 1000).is_some(),
        "and outlined"
    );
    app.show_document(crate::DOCUMENT);
    app.dispatch(Command::GoTo(PageTarget::First));
    app.dispatch(Command::GoTo(PageTarget::Next));
    app.viewer
        .handle_unread(Command::GoTo(PageTarget::Last))
        .into_iter()
        .for_each(drop);
    let read = app
        .viewer
        .read_out((800, 1000), 1.0)
        .expect("the last page is unread");
    app.turning = Some(crate::drawing_ahead().read_out(read, || ()));
    a_click_waits(&mut app);
    app.show_document(second);
    assert!(app.held_list((0.0, 0.0), 800, 1000).is_none());
    app.pressed(&Key::Named(NamedKey::Delete));
    assert_eq!(app.arranging.held(), held);
    rest(&mut app);
    assert_eq!(app.arranging.held(), held);
    assert!(app.held_list((0.0, 0.0), 800, 1000).is_some());
}

/// The document whose tab is in front, and the one the viewer answers about.
fn fronts(app: &App) -> [Option<viewer_core::DocumentId>; 2] {
    [
        Some(app.documents.focused()),
        app.viewer.in_front().map(|front| front.document()),
    ]
}

/// A third copy of the form, named to be opened in front or `behind`, whose `Command::Open` waits.
fn a_third_waits(app: &mut App, name: &str, behind: bool) -> std::path::PathBuf {
    let third = temporary(&format!("third-{behind}-{name}"));
    let bytes = app
        .viewer
        .file_of(crate::DOCUMENT)
        .expect("the first is open");
    std::fs::write(&third, bytes.whole().expect("it is read")).expect("a copy is written");
    app.arrivals
        .wait(viewer_host::Named::file(third.clone()), behind);
    app.open_the_next();
    assert_eq!(app.documents.len(), 2, "the control: the open waits");
    third
}

/// **The tab that is selected is the document that is shown** (ADR 10372; review 3359's C01). A third file
/// is opened while a read is out and then the second tab is chosen; and the other order.
#[test]
fn a_tab_and_an_open_that_wait_leave_one_document_in_front() {
    for behind in [false, true] {
        let (mut app, second) = two_tabs(&format!("open-choose-{behind}.pdf"));
        let path = a_third_waits(&mut app, "after.pdf", behind);
        app.show_document(second);
        rest(&mut app);
        std::fs::remove_file(path).expect("the third is removed");
        assert_eq!(app.documents.len(), 3, "the control: it opened");
        assert_eq!(fronts(&app), [Some(second); 2], "chosen last, {behind}");

        let (mut app, second) = two_tabs(&format!("choose-open-{behind}.pdf"));
        app.show_document(second);
        let path = a_third_waits(&mut app, "before.pdf", behind);
        rest(&mut app);
        std::fs::remove_file(path).expect("the third is removed");
        assert_eq!(app.documents.len(), 3, "the control: it opened");
        let expected = if behind {
            Some(second)
        } else {
            app.documents.id_at(2)
        };
        assert_eq!(fronts(&app), [expected; 2], "opened last, {behind}");
    }
}

/// **A file that opens in the tab behind is not taken in as the front tab's** (review 3359's C02): another
/// file waits to open in the first tab, the second is chosen, and what is held there is held still.
#[test]
fn a_file_opened_in_the_tab_behind_changes_nothing_of_the_front() {
    let (mut app, second) = two_tabs("replaced-behind.pdf");
    let bytes = app.viewer.file_of(crate::DOCUMENT).expect("it is open");
    app.dispatch(Command::Open {
        id: crate::DOCUMENT,
        bytes,
        password: None,
        fragment: None,
    });
    app.show_document(second);
    app.signed_shown = 7;
    app.measured = "the second's own".to_owned();
    rest(&mut app);
    assert_eq!(fronts(&app), [Some(second); 2]);
    assert_eq!(
        (app.signed_shown, app.measured.as_str()),
        (7, "the second's own")
    );
    assert!(
        app.documents
            .parked_mut(crate::DOCUMENT)
            .expect("the first is behind")
            .catalog_due
    );
}

/// **An embedded file that takes the tab takes what was put to the document before it** (review 3359's
/// C09): it comes under the tab's own name and none of its own, and the archive's steps, the field being
/// typed into and the menu stayed up over it.
#[test]
fn a_file_under_no_name_of_its_own_puts_the_cards_down() {
    let mut app = column(
        "embedded-takes.pdf",
        &format!("<< {TEXT} /T (a) /Rect [20 20 220 50] >>"),
    );
    app.dispatch(Command::GoTo(PageTarget::First));
    press(&mut app, 120.0, 35.0);
    app.pressed(&Key::Character("a"));
    assert!(app.typing.is_some(), "the control");
    app.archive_in_steps();
    assert!(app.smaller_card.shown(), "the control");
    let bytes = app.viewer.file_of(crate::DOCUMENT).expect("it is open");
    app.dispatch(Command::Open {
        id: crate::DOCUMENT,
        bytes,
        password: None,
        fragment: None,
    });
    assert!(!app.smaller_card.shown() && app.smaller.is_none());
    assert!(app.typing.is_none());
}

/// **A question is answered only by a key pressed after it was on the screen** (ADR 10370; review 3367's
/// C01). The keys are queued by the display while the question is put up: `y` and Return typed at the page
/// answer nothing, and the same keys pressed after a frame that holds the card do.
#[test]
fn a_key_pressed_before_a_question_was_on_the_screen_does_not_answer_it() {
    let (mut app, _) = two_tabs("asked-late.pdf");
    app.cards.has_a_screen();
    app.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("b"),
        value: Entered::Text("Yes".to_owned()),
    }));
    let before = app.cards.pressed(app.card_up(), false);
    assert!(!app.may_close(Closing::Window), "the control: it asks");
    assert!(app.question.shown);
    app.pressed_at(&Key::Named(NamedKey::Enter), before);
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.question.shown, "neither was pressed at the card");
    assert!(!app.leaving);
    app.cards.shown(app.cards.standing(app.card_up()));
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.question.shown, "the control: this one was");
}
