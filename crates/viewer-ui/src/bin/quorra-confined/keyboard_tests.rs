//! Where a key and a click go in this window: into the field a person is looking at, or nowhere, and said.
//!
//! Against a real confined worker, each errand taken in as the loop takes it (`exchange::tests`).

use viewer_confined::Reply;
use viewer_core::{Command, Edit, Entered, PageTarget, Query};
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use crate::Host;
use crate::exchange::tests::{document, opened_on, turns};

/// The middle of `name` and of `box` in a window of 300 by 400 over [`a_form`]'s first page, which fills
/// it: one unit of the page is one pixel, and the page's origin is its lower left corner.
const NAME: (f32, f32) = (110.0, 375.0);
/// The middle of `box`.
const BOX: (f32, f32) = (20.0, 330.0);
/// Bare page.
const BARE: (f32, f32) = (250.0, 100.0);

/// Two pages the size of the window. On the first a text field `name` holding "Ada", a check box `box`
/// whose `/A` empties the text field `extra` (§12.7.6.3), and `extra`, holding "more".
fn a_form() -> Vec<u8> {
    let state =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream";
    document(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] \
         /DR << /Font << /F1 7 0 R >> >> /DA (/F1 12 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /F 4 /P 3 0 R /Rect [10 60 30 80] \
         /V /Off /AS /Off /AP << /N << /Yes 8 0 R /Off 8 0 R >> >> \
         /A << /S /ResetForm /Fields [(extra)] >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (extra) /V (more) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 100 210 130] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        state,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >>",
    ])
}

/// Both ends of a click, as fast as a hand makes them: the worker is asked about neither before the
/// second is given.
fn click(host: &mut Host, at: (f32, f32)) {
    host.cursor = at;
    host.click(ElementState::Pressed);
    host.click(ElementState::Released);
}

/// `text`, a key a character, without waiting for the worker.
fn type_(host: &mut Host, text: &str) {
    for character in text.chars() {
        host.press(&Key::Character(character.to_string().into()));
    }
}

/// What `name` holds, whether `box` is on, and whether `extra` holds "more", once nothing is out or owed.
fn state(host: &mut Host) -> (Option<String>, bool, bool) {
    turns(host, |_| false);
    let confined = host.confined.as_mut().expect("a worker");
    let Ok(Reply::Fields(fields)) = confined.query(Query::Fields) else {
        panic!("the fields");
    };
    let named = |name: &str| fields.iter().find(|field| field.name.qualified == name);
    (
        named("name").and_then(|field| Some(field.value.as_ref()?.text.clone())),
        named("box").is_some_and(|field| field.widgets.iter().any(|widget| widget.on)),
        named("extra")
            .and_then(|field| field.value.as_ref())
            .is_some_and(|value| value.text == "more"),
    )
}

/// Every picture the worker's answers asked for, taken in as `about_to_wait` takes them.
fn drawn(host: &mut Host) {
    let began = std::time::Instant::now();
    while host.drawing.interval().is_some() {
        assert!(began.elapsed().as_secs() < 60, "nothing was drawn");
        for finished in host.drawing.collect() {
            host.screen.landed(finished);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// **A word typed behind a click is the field's, whatever it begins with.** Press, release, `q`, `x`: the
/// worker is out with the press, so the release, the question where the keyboard is and both keys wait.
/// Taken at once, `q` closed the window with the edits before it unsaved.
#[test]
fn a_q_typed_behind_a_click_in_a_field_is_no_quit() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "qx");
    assert!(
        !host.leaving,
        "the window was closed by a letter for a field"
    );
    assert_eq!(state(&mut host).0.as_deref(), Some("Adaqx"));
    assert!(!host.leaving);

    // The same behind a Tab, whose field is not known until the worker has answered twice.
    let mut host = opened_on(a_form());
    host.press(&Key::Named(NamedKey::Tab));
    type_(&mut host, "q");
    crate::exchange::tests::land(&mut host);
    host.release_held();
    type_(&mut host, "q");
    assert_eq!(state(&mut host).0.as_deref(), Some("Adaqq"));
    assert!(!host.leaving);
}

/// A click that reached no field gives `q` back to the page, in the order it was pressed.
#[test]
fn a_q_behind_a_click_on_bare_page_still_leaves() {
    let mut host = opened_on(a_form());
    click(&mut host, BARE);
    type_(&mut host, "q");
    turns(&mut host, |host| host.leaving);
    assert!(host.leaving);
}

/// **A page turned under the typing takes nothing that was typed.** "x" goes into `name`, the wheel turns
/// the page, and the worker commits `name` as its focus leaves; then `y` and `q` come. No page shown has
/// the field, so its value is not among the worker's answers. Read as empty, `y` became the whole value
/// and "Adax" was gone.
#[test]
fn a_letter_after_the_page_has_turned_takes_nothing_from_the_field() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "x");
    host.dispatch(Command::GoTo(PageTarget::Next));
    type_(&mut host, "yq");
    turns(&mut host, |_| false);
    assert!(!host.leaving, "a letter for the field closed the window");
    host.dispatch(Command::GoTo(PageTarget::First));
    assert_eq!(state(&mut host).0.as_deref(), Some("Adax"));

    // Escape has the page's keys back, and ends nothing.
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.stopped.is_none() && !host.astray);
    type_(&mut host, "q");
    assert!(host.leaving);
}

/// The page turned away and back: the field is on the screen, the focus is not in it, and what is typed
/// on would be committed by nothing.
#[test]
fn a_letter_into_a_field_the_focus_has_left_is_said_and_not_typed() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "x");
    host.dispatch(Command::GoTo(PageTarget::Next));
    host.dispatch(Command::GoTo(PageTarget::First));
    type_(&mut host, "y");
    assert_eq!(state(&mut host).0.as_deref(), Some("Adax"));
    // A click puts the keyboard back.
    click(&mut host, NAME);
    type_(&mut host, "z");
    assert_eq!(state(&mut host).0.as_deref(), Some("Adaxz"));
}

/// **A click on a check box turns it and does what it does, as one step** (§12.7.5.2.3, §12.5.6.19).
/// Sent as a pointer alone it emptied `extra` and left the box off, a state the form does not provide for.
#[test]
fn a_click_on_a_box_turns_it_with_its_action() {
    let mut host = opened_on(a_form());
    assert_eq!(state(&mut host), (Some("Ada".to_owned()), false, true));
    click(&mut host, BOX);
    assert_eq!(state(&mut host), (Some("Ada".to_owned()), true, false));
    host.dispatch(Command::Undo);
    assert_eq!(state(&mut host), (Some("Ada".to_owned()), false, true));

    // Two clicks given at once are two turns: the second is made out of what the first left.
    click(&mut host, BOX);
    click(&mut host, BOX);
    assert!(!state(&mut host).1);

    // A press let go of beside the box turns nothing.
    host.cursor = BOX;
    host.click(ElementState::Pressed);
    host.cursor = BARE;
    host.click(ElementState::Released);
    assert!(!state(&mut host).1);
}

/// **The release of a press the page had reaches it though a card is up by then**: the worker's question,
/// or the permissions card, put up between the two ends. Kept back, the box stayed as it was and the
/// worker's viewer had a button that never came up. A press on the card is the card's.
#[test]
fn a_release_behind_a_card_is_the_page_s() {
    let mut host = opened_on(a_form());
    host.cursor = BOX;
    host.left_button(ElementState::Pressed);
    turns(&mut host, |_| false);
    host.question.shown = true;
    host.left_button(ElementState::Released);
    assert_eq!(state(&mut host), (Some("Ada".to_owned()), true, false));
    host.left_button(ElementState::Pressed);
    host.left_button(ElementState::Released);
    assert_eq!(state(&mut host), (Some("Ada".to_owned()), true, false));
}

/// What was typed before the click is a step of its own, and the click commits it.
#[test]
fn an_undo_after_a_clicked_box_leaves_what_was_typed() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "x");
    click(&mut host, BOX);
    assert_eq!(state(&mut host), (Some("Adax".to_owned()), true, false));
    host.dispatch(Command::Undo);
    assert_eq!(state(&mut host), (Some("Adax".to_owned()), false, true));
}

/// **Escape over an idle worker that holds unsaved changes ends nothing**: the first gives the field up,
/// the second is the page's, where it ended the worker and every change with it. With nothing unsaved it
/// is the abort it was.
#[test]
fn escape_over_unsaved_work_ends_no_idle_worker() {
    let mut host = opened_on(a_form());
    host.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("name"),
        value: Entered::Text("Bo".to_owned()),
    }));
    turns(&mut host, |_| false);
    drawn(&mut host);
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.stopped.is_none(), "{:?}", host.stopped);
    assert_eq!(state(&mut host).0.as_deref(), Some("Bo"));
    host.dispatch(Command::Undo);
    turns(&mut host, |_| false);
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.stopped.is_some(), "nothing is lost by it");
}

/// **A close over what was typed says it goes, though the worker has answered none of it.** The mark
/// comes from the worker, so a letter out with it, or held behind it, had none; the window ended with the
/// letter and not a word.
#[test]
fn a_close_over_a_letter_that_is_out_says_what_is_lost() {
    let mut host = opened_on(a_form());
    assert_eq!(host.closing_said(), None);
    click(&mut host, NAME);
    turns(&mut host, |_| false);
    assert_eq!(host.closing_said(), None, "nothing is typed");
    type_(&mut host, "x");
    assert!(host.busy(), "the letter is out");
    assert!(
        !host.edits.unsaved(),
        "control: the worker has said nothing yet"
    );
    assert!(host.closing_said().is_some());

    let mut host = opened_on(a_form());
    host.dispatch(Command::GoTo(PageTarget::Next));
    host.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("name"),
        value: Entered::Text("Bo".to_owned()),
    }));
    assert!(!host.edits.unsaved());
    assert!(host.closing_said().is_some(), "and one held behind it");
}

/// A value given while a click waits is not what this is about: the click still finds its field.
#[test]
fn a_click_behind_an_edit_is_decided_after_it() {
    let mut host = opened_on(a_form());
    host.dispatch(Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("name"),
        value: Entered::Text("Bo".to_owned()),
    }));
    click(&mut host, NAME);
    type_(&mut host, "b");
    assert_eq!(state(&mut host).0.as_deref(), Some("Bob"));
}
