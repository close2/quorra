//! ISO 32000-2 §12.5.6.19 has a widget state an `/A`, performed when the annotation is activated: a
//! person who turns this window's check box has activated the widget under it, so the box's action
//! runs with its value, and one undo takes both back (ADR 10147).

use pdf_model::restriction::Operation;
use viewer_core::{Answer, Command, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope};

use super::super::Host;
use super::{opened, written};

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

#[test]
fn a_check_box_turned_in_the_window_runs_its_action() {
    let (mut host, path) = a_window_at("turned", RestrictionLevel::Off);
    let index = host.control_named("box").expect("the box is placed");
    host.toggle_control(index, true);
    assert_eq!(stands(&host), (String::new(), true));
    host.state
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    assert_eq!(stands(&host), ("stated".to_owned(), false), "one step");
    std::fs::remove_file(&path).expect("the document is removed");
}

/// A change made in a control that waits behind a page's read is not in the viewer's answer yet: the
/// window is told, and writes nothing into that control, whichever kind it is (ADRs 10192, 10262).
#[test]
fn a_control_whose_change_waits_is_not_written() {
    let (mut host, path) = a_window_at("waits", RestrictionLevel::Off);
    let waits = |host: &Host| -> Vec<bool> {
        let controls = host.controls();
        controls.iter().map(|control| control.unanswered).collect()
    };
    let typed = Command::Edit(viewer_core::Edit::SetField {
        field: "name".into(),
        value: viewer_core::Entered::Text("typed".to_owned()),
    });
    let turned = viewer_host::form::turned(
        pdf_syntax::ObjectId::new(1, 0),
        "box".into(),
        viewer_core::Entered::Text("Yes".to_owned()),
        None,
    );
    for (name, change) in [("name", typed), ("box", turned)] {
        assert!(!waits(&host).contains(&true));
        let index = host.control_named(name).expect("the field is placed");
        let front = host.state.documents.focused();
        let change = viewer_host::in_order::Behind::new(change, &host.state.viewer, front);
        host.state.behind_the_turn.push_back(change);
        let waiting = waits(&host);
        assert!(waiting[index], "{name}");
        assert_eq!(waiting.iter().filter(|waits| **waits).count(), 1);
        host.state.behind_the_turn.clear();
    }
    std::fs::remove_file(&path).expect("the document is removed");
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
#[test]
fn a_key_behind_what_waits_is_kept_and_decided_or_given_up() {
    use viewer_host::native_window::NativeWindow as _;
    /// `Qt::Key_Space`.
    const SPACE: u32 = 0x20;
    let (mut host, path) = a_window_at("kept", RestrictionLevel::Off);
    for given_up in [true, false] {
        while !box_has_the_focus(&host) {
            host.dispatch(Command::Focused(viewer_core::FocusMove::Next));
        }
        let front = host.state.documents.focused();
        let before = Command::Activate(pdf_syntax::ObjectId::new(3, 0));
        let before = viewer_host::in_order::Behind::new(before, &host.state.viewer, front);
        host.state.behind_the_turn.push_back(before);
        host.key(SPACE, false, false, false);
        assert_eq!(host.state.behind_the_turn.len(), 2, "it waits in its turn");
        assert!(!stands(&host).1);
        if given_up {
            std::thread::sleep(viewer_host::in_order::KEPT_FOR);
            host.give_up_the_presses();
        }
        let state = &mut host.state;
        state.due.append(&mut state.behind_the_turn);
        host.drain(std::collections::VecDeque::new());
        assert_eq!(stands(&host).1, !given_up);
    }
    std::fs::remove_file(&path).expect("the document is removed");
}

/// A window over [`a_form`] with filling in a form at `level`.
fn a_window_at(name: &str, level: RestrictionLevel) -> (Host, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "quorra-qt-clicked-{name}-{level:?}-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, a_form()).expect("the document is written");
    let mut host = opened(&path);
    host.pump(Vec::new());
    let level = RestrictionPolicy::default()
        .with(Operation::BreakCertification, RestrictionLevel::Off)
        .with(Operation::FillInForm, level);
    host.state
        .viewer
        .handle(Command::Restrict(RestrictionScope::Window(level)))
        .into_iter()
        .for_each(drop);
    (host, path)
}

/// A click of the mouse on the button of this name, which turns its control `on`, as the window's
/// event filter tells one: the press and the release over the control, then its `toggled`.
fn click(host: &mut Host, name: &str, on: bool) {
    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let quad = fields
        .iter()
        .find(|field| field.name.qualified == name)
        .map(|field| field.widgets[0].quad)
        .expect("the page has the button");
    let [left, top, _, _, right, bottom, _, _] = quad;
    let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    let index = host.control_named(name).expect("the button is placed");
    for action in [1, 3] {
        host.pointer_on_control(index, x, y, action, true);
    }
    host.toggle_control(index, on);
}

/// §12.5.6.19's `/A` is "performed when the annotation is activated", and a click is one activation:
/// the press and the release that reach the control are not told to the page as well (ADR 10147).
#[test]
fn a_check_box_clicked_with_the_mouse_runs_its_action_once() {
    let (mut host, path) = a_window_at("box", RestrictionLevel::Off);
    click(&mut host, "box", true);
    assert_eq!(stands(&host), (String::new(), true));
    host.state
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    assert_eq!(stands(&host), ("stated".to_owned(), false), "one step");

    let (mut asked, other) = a_window_at("box", RestrictionLevel::Ask);
    click(&mut asked, "box", true);
    assert_eq!(stands(&asked), ("stated".to_owned(), false), "asked first");
    for path in [path, other] {
        std::fs::remove_file(&path).expect("the document is removed");
    }
}

/// Table 229's `NoToggleToOff` keeps the value of a button that is on, and it was clicked all the same.
#[test]
fn a_radio_button_that_stays_on_runs_its_action() {
    let (mut host, path) = a_window_at("stays", RestrictionLevel::Off);
    click(&mut host, "stays", false);
    assert_eq!(stands(&host).0, "", "its action ran");
    std::fs::remove_file(&path).expect("the document is removed");
}
