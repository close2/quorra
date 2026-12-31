//! A click on a check box of the page, at the level that asks before a form is filled in, and an
//! assistive technology's click on one (ISO 32000-2 §12.5.6.19, ADR 10147).

use pdf_model::restriction::Operation;
use viewer_core::{Answer, Command, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope};
use winit::event::ElementState;

use super::{App, at, file_of, temporary, window_on};

/// A window over a text field `name` holding `stated` and a check box whose `/A` resets it, in a
/// document §12.8.2.2's `/DocMDP` certifies at Table 257's level 1, which admits no filling in.
fn a_window(name: &str, level: RestrictionLevel) -> (App, std::path::PathBuf) {
    let path = temporary(name);
    let document = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> /Perms << /DocMDP 8 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Tx /T (name) /V (stated) \
         /Rect [20 350 220 380] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /T (box) /AS /Off \
         /Rect [20 300 40 320] /AP << /N << /Yes 7 0 R /Off 7 0 R >> >> \
         /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
         /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >>] >>",
    ]);
    std::fs::write(&path, document).expect("the fixture is written");
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    app.dispatch(Command::Restrict(RestrictionScope::Window(
        RestrictionPolicy::default()
            .with(Operation::BreakCertification, RestrictionLevel::Off)
            .with(Operation::FillInForm, level),
    )));
    (app, path)
}

/// The field `name`'s value and whether the box is on.
fn stands(app: &App) -> (String, bool) {
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        return (String::new(), false);
    };
    let named = |name: &str| fields.iter().find(|field| field.name.qualified == name);
    let name = named("name").and_then(|field| field.value.as_ref());
    (
        name.map_or_else(String::new, |value| value.text.clone()),
        named("box").is_some_and(|field| field.widgets.iter().any(|widget| widget.on)),
    )
}

/// The press puts the question up, and its release comes while the card is there: a yes turns the box
/// and does what turning it does, and no button stays down.
#[test]
fn the_release_behind_the_question_waits_with_the_value() {
    let (mut app, path) = a_window("asked-box.pdf", RestrictionLevel::Ask);
    let middle = at(&app, 30.0, 310.0);
    app.cursor = (f64::from(middle.0), f64::from(middle.1));
    assert!(!app.under_a_card(ElementState::Pressed));
    app.click_page(middle, ElementState::Pressed);
    assert!(app.question.shown, "the press asks");
    assert!(app.under_a_card(ElementState::Released), "the card is up");
    assert!(!app.dragging, "the button is up");
    assert_eq!(stands(&app), ("stated".to_owned(), false));
    app.question_answered(true);
    assert_eq!(stands(&app), (String::new(), true));
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// The mouse's click on the page's own box is a value, a press and a release, and one undo all the same:
/// the box is off again and the field it reset holds what it held (ADR 10319).
#[test]
fn an_undo_of_a_clicked_box_takes_what_the_click_did() {
    let (mut app, path) = a_window("clicked-box.pdf", RestrictionLevel::Off);
    let middle = at(&app, 30.0, 310.0);
    app.click_page(middle, ElementState::Pressed);
    app.click_page(middle, ElementState::Released);
    assert_eq!(stands(&app), (String::new(), true));
    app.dispatch(Command::Undo);
    assert_eq!(stands(&app), ("stated".to_owned(), false));
    app.dispatch(Command::Redo);
    assert_eq!(stands(&app), (String::new(), true));
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// An assistive technology's click has no button to hold, so it is one edit and one undo.
#[test]
fn an_assistive_click_on_a_box_is_one_step() {
    let (mut app, path) = a_window("assisted-box.pdf", RestrictionLevel::Off);
    let middle = at(&app, 30.0, 310.0);
    app.click_for_a_client(middle);
    assert_eq!(stands(&app), (String::new(), true));
    assert!(!app.dragging);
    app.dispatch(Command::Undo);
    assert_eq!(stands(&app), ("stated".to_owned(), false));
    std::fs::remove_file(&path).expect("the fixture is removed");
}
