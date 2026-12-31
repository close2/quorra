//! ISO 32000-2 §12.5.6.19 has a widget state an `/A`, performed when the annotation is activated: a
//! person who turns this window's check box has activated the widget under it, so the box's action
//! runs with its value, and one undo takes both back (ADR 10147).
//! Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::restriction::Operation;
use viewer_core::{
    Answer, Command, PointerAction, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope,
};

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};
use super::print_losses_tests::written;

/// A text field `name` holding `stated`; a check box whose `/A` resets it, which empties a field
/// stating no `/DV`; a push button that would too, were it not Table 227's read-only; and a radio button
/// that is on, stays on by Table 229's `NoToggleToOff`, and resets it as well. §12.8.2.2's `/DocMDP`
/// certifies it at Table 257's level 1, which admits no filling in.
fn a_form() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 9 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> \
         /Perms << /DocMDP 10 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R 6 0 R 9 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Tx /T (name) /V (stated) \
         /Rect [20 350 220 380] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /T (box) /AS /Off \
         /Rect [20 300 40 320] /AP << /N << /Yes 8 0 R /Off 8 0 R >> >> \
         /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /Ff 65537 /T (locked) \
         /Rect [20 250 80 280] /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /Ff 49152 /T (stays) /V /Yes \
         /AS /Yes /Rect [20 200 40 220] /AP << /N << /Yes 8 0 R /Off 8 0 R >> >> \
         /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
         /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >>] >>",
    ])
}

/// The field `name`'s value and whether the box is on.
fn stands(host: &Host) -> (String, bool) {
    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let named = |name: &str| fields.iter().find(|field| field.name.qualified == name);
    let name = named("name").and_then(|field| field.value.as_ref());
    (
        name.map_or_else(String::new, |value| value.text.clone()),
        named("box").is_some_and(|field| field.widgets.iter().any(|widget| widget.on)),
    )
}

#[gtk4::test]
fn a_check_box_turned_in_the_window_runs_its_action() {
    let path = std::env::temp_dir().join(format!("viewer-gtk-turned-{}.pdf", std::process::id()));
    std::fs::write(&path, a_form()).expect("the temporary directory takes a document");
    let host = a_window_on(&path);
    let the_box = |host: &Host| {
        host.placed
            .iter()
            .find_map(|placed| placed.widget.downcast_ref::<gtk4::CheckButton>().cloned())
    };
    turn_until(&host, "placed the box", |host| the_box(host).is_some());
    let control = the_box(&host.borrow()).expect("the box was placed above");
    control.set_active(true);
    turn_until(&host, "turned the box", |host| stands(host).1);
    assert_eq!(stands(&host.borrow()), (String::new(), true));
    let mut host = host.borrow_mut();
    host.state.viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(stands(&host), ("stated".to_owned(), false), "one step");
    let _ = std::fs::remove_file(&path);
}

/// `command` waits behind a page's read, given as the window stands.
fn waits(host: &mut Host, command: Command) {
    let front = host.state.documents.focused();
    let waiting = viewer_host::in_order::Behind::new(command, &host.state.viewer, front);
    host.state.behind_the_turn.push_back(waiting);
}

/// The same for a click on a check box: the tick stays, or a second click would turn it on twice (ADR
/// 10262).
#[gtk4::test]
fn a_box_whose_click_waits_keeps_its_tick() {
    let (host, control, path) = a_window_with("box", RestrictionLevel::Off);
    let mut host = host.borrow_mut();
    host.suppress.set(true);
    control.set_active(true);
    host.suppress.set(false);
    waits(
        &mut host,
        viewer_host::form::turned(
            pdf_syntax::ObjectId::new(1, 0),
            "box".into(),
            viewer_core::Entered::Text("Yes".to_owned()),
            None,
        ),
    );
    host.refresh();
    assert!(control.is_active(), "the click shows");
    host.state.behind_the_turn.clear();
    host.refresh();
    assert!(!control.is_active(), "the control: nothing waits");
    let _ = std::fs::remove_file(&path);
}

/// Whether §12.5.1's focus is on the box, which is object 5.
fn box_has_the_focus(host: &Host) -> bool {
    matches!(
        host.state.viewer.query(Query::Focus),
        Answer::Focus { object, .. } if object == pdf_syntax::ObjectId::new(5, 0)
    )
}

/// **A key on the page never holds the window** (ADR 10734): it is kept behind what waits, with nothing
/// read in its place, and is decided in its turn, or given up and never done.
#[gtk4::test]
fn a_key_behind_what_waits_is_kept_and_decided_or_given_up() {
    use viewer_host::native_window::NativeWindow as _;
    let (host, control, path) = a_window_with("box", RestrictionLevel::Off);
    let mut host = host.borrow_mut();
    let is_on = |host: &Host| stands(host).1;
    for given_up in [true, false] {
        while !box_has_the_focus(&host) {
            host.dispatch(Command::Focused(viewer_core::FocusMove::Next));
        }
        waits(
            &mut host,
            Command::Activate(pdf_syntax::ObjectId::new(3, 0)),
        );
        assert!(host.key(gtk4::gdk::Key::space, viewer_host::Modifiers::NONE));
        assert_eq!(host.state.behind_the_turn.len(), 2, "it waits in its turn");
        assert!(!is_on(&host));
        if given_up {
            std::thread::sleep(viewer_host::in_order::KEPT_FOR);
            host.give_up_the_presses();
        }
        let state = &mut host.state;
        state.due.append(&mut state.behind_the_turn);
        host.drain(std::collections::VecDeque::new());
        assert_eq!(is_on(&host), !given_up);
        assert_eq!(control.is_active(), !given_up);
    }
    let _ = std::fs::remove_file(&path);
}

/// A change made in a control that waits behind a page's read is not in the viewer's answer yet: the
/// control keeps what the person typed, or the next character would be added to the older value
/// (ADR 10192).
#[gtk4::test]
fn a_control_whose_change_waits_keeps_what_was_typed() {
    let path = std::env::temp_dir().join(format!("viewer-gtk-waits-{}.pdf", std::process::id()));
    std::fs::write(&path, a_form()).expect("the temporary directory takes a document");
    let host = a_window_on(&path);
    let the_line = |host: &Host| {
        host.placed
            .iter()
            .find_map(|placed| placed.widget.downcast_ref::<gtk4::Entry>().cloned())
    };
    turn_until(&host, "placed the field", |host| the_line(host).is_some());
    let mut host = host.borrow_mut();
    let line = the_line(&host).expect("the field was placed above");
    host.suppress.set(true);
    line.set_text("typed");
    host.suppress.set(false);
    waits(
        &mut host,
        Command::Edit(viewer_core::Edit::SetField {
            field: "name".into(),
            value: viewer_core::Entered::Text("typed".to_owned()),
        }),
    );
    host.refresh();
    assert_eq!(line.text(), "typed");
    host.state.behind_the_turn.clear();
    host.refresh();
    assert_eq!(line.text(), "stated", "the control: nothing waits");
    let _ = std::fs::remove_file(&path);
}

/// The control placed over the button of this name, and the window over [`a_form`], with filling in a
/// form at `level`.
fn a_window_with(
    name: &str,
    level: RestrictionLevel,
) -> (Rc<RefCell<Host>>, gtk4::CheckButton, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "viewer-gtk-clicked-{name}-{level:?}-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, a_form()).expect("the temporary directory takes a document");
    let host = a_window_on(&path);
    let placed = |host: &Host| {
        host.placed
            .iter()
            .find(|placed| placed.key.0 == name)
            .and_then(|placed| placed.widget.downcast_ref::<gtk4::CheckButton>().cloned())
            .filter(|control| control.is_mapped() && control.width() > 0)
    };
    turn_until(&host, "placed the button", |host| placed(host).is_some());
    let control = placed(&host.borrow()).expect("the button was placed above");
    let level = RestrictionPolicy::default()
        .with(Operation::BreakCertification, RestrictionLevel::Off)
        .with(Operation::FillInForm, level);
    host.borrow_mut()
        .state
        .viewer
        .handle(Command::Restrict(RestrictionScope::Window(level)))
        .for_each(drop);
    (host, control, path)
}

/// A click of the mouse on `control`, as the window takes one: the raw press and release its capture
/// controller reads, and the turn GTK makes of them.
fn click(host: &Rc<RefCell<Host>>, control: &gtk4::CheckButton) {
    let area = host.borrow().ui.page_area.clone();
    let middle = gtk4::graphene::Point::new(5.0, 5.0);
    let at = control
        .compute_point(&area, &middle)
        .expect("the control is on the page");
    let (x, y) = (f64::from(at.x()), f64::from(at.y()));
    for action in [PointerAction::Pressed, PointerAction::Released] {
        host.borrow_mut().pointer_through_a_control(x, y, action);
    }
    control.set_active(!control.is_active());
}

/// §12.5.6.19's `/A` is "performed when the annotation is activated", and a click is one activation:
/// the press and the release that reach the control are not told to the page as well (ADR 10147).
#[gtk4::test]
fn a_check_box_clicked_with_the_mouse_runs_its_action_once() {
    let (host, control, path) = a_window_with("box", RestrictionLevel::Off);
    click(&host, &control);
    assert_eq!(stands(&host.borrow()), (String::new(), true));
    host.borrow_mut()
        .state
        .viewer
        .handle(Command::Undo)
        .for_each(drop);
    assert_eq!(
        stands(&host.borrow()),
        ("stated".to_owned(), false),
        "the click is one step"
    );
    let _ = std::fs::remove_file(&path);
}

/// The level for filling in a form is asked before anything a click on the box does.
#[gtk4::test]
fn a_check_box_clicked_with_the_mouse_waits_for_the_reader_s_answer() {
    let (host, control, path) = a_window_with("box", RestrictionLevel::Ask);
    click(&host, &control);
    assert_eq!(stands(&host.borrow()), ("stated".to_owned(), false));
    host.borrow_mut()
        .state
        .viewer
        .handle(Command::Answer {
            document: viewer_core::DocumentId(1),
            proceed: false,
        })
        .for_each(drop);
    assert_eq!(stands(&host.borrow()), ("stated".to_owned(), false));
    let _ = std::fs::remove_file(&path);
}

/// Table 229's `NoToggleToOff` keeps the value of a button that is on, and it was clicked all the same.
#[gtk4::test]
fn a_radio_button_that_stays_on_runs_its_action() {
    let (host, control, path) = a_window_with("stays", RestrictionLevel::Off);
    click(&host, &control);
    assert!(control.is_active(), "it stays on");
    assert_eq!(stands(&host.borrow()).0, "", "its action ran");
    let _ = std::fs::remove_file(&path);
}
