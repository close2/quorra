//! Where a key and a click go in this window: into the field a person is looking at, or nowhere, and said.
//!
//! Against a real confined worker, each errand taken in as the loop takes it (`exchange::tests`).

use viewer_confined::Reply;
use viewer_core::{Command, Edit, Entered, PageTarget, Query};
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::Host;
use crate::exchange::tests::{document, opened_on, turns};

/// The middle of `name` and of `box` in a window of 300 by 400 over [`a_form`]'s first page, which fills
/// it: one unit of the page is one pixel, and the page's origin is its lower left corner.
const NAME: (f32, f32) = (110.0, 375.0);
/// The middle of `box`.
const BOX: (f32, f32) = (20.0, 330.0);
/// The middle of `extra`.
const EXTRA: (f32, f32) = (110.0, 285.0);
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

/// What the text field `name` holds, once nothing is out or owed.
fn text_of(host: &mut Host, name: &str) -> Option<String> {
    turns(host, |_| false);
    let confined = host.confined.as_mut().expect("a worker");
    let Ok(Reply::Fields(fields)) = confined.query(Query::Fields) else {
        panic!("the fields");
    };
    let field = fields
        .into_iter()
        .find(|field| field.name.qualified == name)?;
    Some(field.value?.text)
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

/// [`a_form`] whose field `name` does `action` as the focus comes to it (Table 197's `/Fo`).
fn a_form_that_asks(action: &str) -> Vec<u8> {
    let text = String::from_utf8(a_form()).expect("the form is text");
    let marked = format!("/T (name) /AA << /Fo << {action} >> >>");
    // The table's offsets are made again by the writer that made the file.
    let objects: Vec<String> = text
        .split(" 0 obj\n")
        .skip(1)
        .map(|object| {
            let end = object.find("\nendobj").expect("an object ends");
            object[..end].replace("/T (name)", &marked)
        })
        .collect();
    document(&objects.iter().map(String::as_str).collect::<Vec<_>>())
}

/// **A key typed before the question was there does not answer it** (review 3367's C01, ADR 10370).
/// A click in `name`, "Bo" and Enter, all before the worker has answered the press; its answer has the
/// `/Fo` action's address or form, and the card goes up. The letters are the field's, the Enter commits
/// it, and the question stands. Handed to the card, that Enter opened the link or sent the form. An
/// Enter pressed at the card answers it.
#[test]
fn an_enter_typed_before_the_question_was_there_does_not_answer_it() {
    for action in [
        "/S /URI /URI (https://example.org/asked)",
        "/S /SubmitForm /F (http://127.0.0.1:9/) /Flags 4",
    ] {
        let mut host = opened_on(a_form_that_asks(action));
        click(&mut host, NAME);
        type_(&mut host, "Bo");
        host.press(&Key::Named(NamedKey::Enter));
        turns(&mut host, |_| false);
        assert!(
            host.question.shown && host.asked.is_some(),
            "{action}: the question was answered by a key typed before it"
        );
        assert_eq!(state(&mut host).0.as_deref(), Some("AdaBo"), "{action}");
        // Declined rather than accepted, so that the test sends nothing.
        host.press(&Key::Named(NamedKey::Escape));
        assert!(!host.question.shown && host.asked.is_none(), "{action}");
    }
}

/// **A question is pressed at once it is on the screen.** Put up and not drawn: Enter is the page's.
/// Drawn: Enter's repeat is still that Enter, and a second press is the answer.
#[test]
fn a_question_not_yet_drawn_is_answered_by_no_key() {
    let mut host = opened_on(a_form_that_asks("/S /URI /URI (https://example.org/asked)"));
    host.cards.has_a_screen();
    click(&mut host, NAME);
    turns(&mut host, |host| host.question.shown);
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.question.shown, "answered before it was seen");
    turns(&mut host, |_| false);
    let up = host.cards.standing(host.card_up());
    host.cards.shown(up);
    let repeated = host.cards.pressed(host.card_up(), true);
    host.press_at(&Key::Named(NamedKey::Escape), repeated, false);
    assert!(host.question.shown, "answered by the press before it");
    host.press(&Key::Named(NamedKey::Escape));
    turns(&mut host, |_| false);
    assert!(!host.question.shown);
}

/// **An `r` typed behind a click is the field's** (review 3367's C03, ADR 10371). Taken at once, it put
/// the restrictions card up over the form. The same behind a Tab, and with the field gone under the
/// typing, where it is refused as any letter is.
#[test]
fn an_r_typed_behind_a_click_or_a_tab_opens_no_card() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "rx");
    assert_eq!(state(&mut host).0.as_deref(), Some("Adarx"));
    assert!(!host.settings.shown);

    let mut host = opened_on(a_form());
    host.press(&Key::Named(NamedKey::Tab));
    type_(&mut host, "rr");
    assert_eq!(state(&mut host).0.as_deref(), Some("Adarr"));
    assert!(!host.settings.shown);
    host.dispatch(Command::GoTo(PageTarget::Next));
    type_(&mut host, "yr");
    turns(&mut host, |_| false);
    assert!(host.astray && !host.settings.shown);

    // On the page it is the card's, at once, and behind a click that reached no field.
    let mut host = opened_on(a_form());
    type_(&mut host, "r");
    assert!(host.settings.shown);
    type_(&mut host, "r");
    click(&mut host, BARE);
    type_(&mut host, "r");
    turns(&mut host, |_| false);
    assert!(host.settings.shown);
}

/// **A letter from before a click does not refuse the letters after it** (review 3367's C02, ADR 10371).
/// "x" in `name`; the page turns; "y", whose field is gone; back to the first page and a click in
/// `extra`; "zoe". Everything but the first is given before the worker answers. The y is said and typed
/// nowhere, and "zoe" is the field's that was clicked.
#[test]
fn a_letter_from_before_a_click_refuses_none_after_it() {
    let mut host = opened_on(a_form());
    click(&mut host, NAME);
    type_(&mut host, "x");
    host.dispatch(Command::GoTo(PageTarget::Next));
    type_(&mut host, "y");
    host.dispatch(Command::GoTo(PageTarget::First));
    click(&mut host, EXTRA);
    type_(&mut host, "zoe");
    turns(&mut host, |_| false);
    assert!(!host.astray);
    assert_eq!(text_of(&mut host, "extra").as_deref(), Some("morezoe"));
    assert_eq!(text_of(&mut host, "name").as_deref(), Some("Adax"));
}

/// **A `q` typed behind a click whose worker ends is not the page's** (review 3367's C07, ADR 10371). An
/// edit; a click in `name` and "q"; the worker ends with the press. The next one is sent the edit and
/// not the press, so nobody knows what field the q was for: it is said, and the window stays open over
/// the unsaved edit. Escape gives the page its keys back.
#[test]
fn a_q_behind_a_click_the_worker_ended_at_closes_nothing() {
    let path = std::env::temp_dir().join(format!("quorra-ended-at-{}.pdf", std::process::id()));
    std::fs::write(&path, a_form()).expect("the form is written");
    let mut host = opened_on(a_form());
    // The next worker is handed the document from its file.
    host.file = viewer_host::open_file::OpenFile::at(path.clone(), None);
    host.file.for_a_new_worker().expect("it opens");
    let _ = host.file.opened();
    click(&mut host, NAME);
    type_(&mut host, "x");
    host.press(&Key::Named(NamedKey::Enter));
    turns(&mut host, |_| false);
    click(&mut host, NAME);
    type_(&mut host, "q");
    // The errand out is the press; its worker ends under it.
    drop(host.exchanging.take());
    host.died(&viewer_confined::ConfinedError::WorkerDied {
        detail: "a test's".to_owned(),
    });
    turns(&mut host, |_| false);
    assert!(!host.leaving, "the window was closed over the edit");
    assert_eq!(text_of(&mut host, "name").as_deref(), Some("Adax"));
    host.press(&Key::Named(NamedKey::Escape));
    type_(&mut host, "q");
    assert!(host.leaving);
    std::fs::remove_file(path).expect("the form is removed");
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
/// or the card of what it may do, put up between the two ends. Kept back, the box stayed as it was and the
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

/// **The first change to a document is counted before the worker has answered it** (review 3367's C06).
/// A box pressed, and let go of: the turn is out. A click on a box behind a page turn that is out: the
/// release waits. A click in a field there, and a letter: neither has a field yet. Each is lost when
/// the window closes, and it says so. A press that is still down is no change.
#[test]
fn a_first_change_nobody_has_answered_is_counted_at_a_close() {
    let mut host = opened_on(a_form());
    host.cursor = BOX;
    host.click(ElementState::Pressed);
    turns(&mut host, |_| false);
    assert_eq!(
        host.closing_said(),
        None,
        "a button held down changes nothing"
    );
    host.click(ElementState::Released);
    assert!(host.busy(), "control: the turn is not answered");
    assert!(host.closing_said().is_some());
    assert!(state(&mut host).1, "control: the box is on");

    let mut host = opened_on(a_form());
    host.dispatch(Command::GoTo(PageTarget::First));
    host.cursor = BOX;
    host.click(ElementState::Pressed);
    assert_eq!(host.closing_said(), None);
    host.click(ElementState::Released);
    assert!(host.closing_said().is_some());

    let mut host = opened_on(a_form());
    host.dispatch(Command::GoTo(PageTarget::First));
    host.cursor = NAME;
    host.click(ElementState::Pressed);
    type_(&mut host, "x");
    assert!(
        host.closing_said().is_some(),
        "a letter for a field not known yet"
    );
}

/// The same for the abort: Escape with the document's first change out ends the worker, and the change
/// is said lost. With nothing out but a page turn, nothing is.
#[test]
fn an_abort_names_the_first_change_that_went_with_the_worker() {
    let mut host = opened_on(a_form());
    host.cursor = BOX;
    host.click(ElementState::Pressed);
    turns(&mut host, |_| false);
    host.click(ElementState::Released);
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.stopped.is_some());
    assert_eq!(host.edits, viewer_host::unsaved::Edits::Lost);

    let mut host = opened_on(a_form());
    host.dispatch(Command::GoTo(PageTarget::Next));
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.stopped.is_some());
    assert_eq!(host.edits, viewer_host::unsaved::Edits::Saved);
}

/// *Find a Command…* opens over the page and from a field, says of what this window lacks where it is,
/// and does what is chosen (ADR 11166).
#[test]
fn a_command_is_found_by_its_word_in_the_confined_window() {
    let mut host = opened_on(a_form());
    host.modifiers = ModifiersState::ALT;
    host.press(&Key::Character("q".into()));
    host.modifiers = ModifiersState::empty();
    assert!(host.commands.search.shown && !host.leaving);
    type_(&mut host, "select all");
    assert!(host.command_lines()[0].dimmed.is_some());
    host.press(&Key::Named(NamedKey::Enter));
    assert!(
        host.commands.search.shown,
        "nothing to do, and the reason stays"
    );
    for _ in 0.."select all".len() {
        host.press(&Key::Named(NamedKey::Backspace));
    }
    type_(&mut host, "measure");
    host.press(&Key::Named(NamedKey::Enter));
    // Behind the question of what an undo would do, which the list put to the worker.
    turns(&mut host, |_| false);
    assert!(!host.commands.search.shown && host.measuring.is_on());
}

/// The list says what *Undo* would take back, which only the worker knows, and dims what has nothing to do.
#[test]
fn the_list_of_commands_says_what_undo_would_take_back() {
    let mut host = opened_on(a_form());
    let line = |host: &mut Host, label: &str| {
        host.find_a_command();
        assert!(host.commands.search.shown);
        turns(host, |_| false);
        let found = host
            .command_lines()
            .into_iter()
            .find(|line| viewer_host::menu::ENTRIES[line.entry].label == label)
            .expect("the command");
        host.find_a_command();
        (found.way, found.dimmed)
    };
    let (way, dimmed) = line(&mut host, "Undo");
    assert!(!way.contains('·') && dimmed.is_some(), "{way} {dimmed:?}");
    host.press(&Key::Named(NamedKey::Tab));
    type_(&mut host, "Ada");
    turns(&mut host, |_| false);
    let (way, dimmed) = line(&mut host, "Undo");
    assert!(way.ends_with("\"Ada\" to \"AdaAda\" on page 1"), "{way}");
    assert_eq!(dimmed, None);
    assert!(line(&mut host, "Redo").1.is_some());
    host.do_the_command(
        viewer_host::menu::ENTRIES
            .iter()
            .find(|entry| entry.label == "Undo")
            .expect("the entry"),
    );
    turns(&mut host, |_| false);
    let (way, dimmed) = line(&mut host, "Redo");
    assert!(way.contains("Ada") && dimmed.is_none(), "{way} {dimmed:?}");
}

/// The card of what this document may do has its faces though no card was up before it, or it took the keys unseen.
#[test]
fn the_menu_of_a_window_that_showed_no_card_can_be_drawn() {
    let mut host = opened_on(a_form());
    assert!(host.chrome.is_none());
    host.press(&Key::Character("r".into()));
    assert!(host.settings.shown && host.chrome.is_some());
}
