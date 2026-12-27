//! Form fields filled and §12.5.6.14's windows opened through the confined window, against the
//! in-process viewer given the same commands (ADRs 5141, 5142).
//!
//! The comparison is 2612's (`super::pointer`): the in-process window asks its
//! `viewer_core::Viewer`, the confined window asks what its courier heard, and both read the
//! answers through the same `viewer-host` functions — [`viewer_host::form::fields`] and
//! [`viewer_host::popup::open`]. The confined window's controls are driven as GTK drives them,
//! through their own signals, so what reaches the worker is what a person's typing sends.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::view::QualifiedName;
use viewer_core::{Command, Committing, Edit, Entered, PointerAction, Query, Viewer};

use super::pointer::{both_sides, hover, on_page_one, point};
use super::{shown, turn_until, written};
use crate::confined::{ConfinedWindow, Content};

/// One page of 300 by 200 points holding three fields and a note: a text field `name` (`/V` Ada)
/// over [160 140 280 180]; a check box `agree`, off, over [20 20 40 40], whose `/AP` names its on
/// state `/Yes` (§12.7.5.2.3); a combo box `colour` (Table 233 bit 18) choosing among Red, Green and
/// Blue, Red chosen, over [160 20 280 50]; and a §12.5.6.4 text annotation over [20 150 44 174]
/// whose §12.5.6.14 popup, closed, is [60 60 150 130]. The `/DA` is §12.7.4.3's, for the values'
/// appearances.
pub(super) fn a_form() -> Vec<u8> {
    a_form_whose_box("")
}

/// [`a_form`], with `states` among the check box's entries.
fn a_form_whose_box(states: &str) -> Vec<u8> {
    let content = "BT /F1 24 Tf 20 100 Td (Hello) Tj ET";
    let mark = "0 g 3 3 14 14 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R 10 0 R 11 0 R] /DR << /Font \
         << /F1 3 0 R >> >> /DA (/F1 12 Tf 0 g) >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 3 0 R \
         >> >> /Contents 9 0 R /Annots [8 0 R 10 0 R 11 0 R 12 0 R 13 0 R] >>"
            .to_owned(),
        // Unused, so that the objects keep the numbers the dictionaries above name.
        "<< >>".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length {} >>\nstream\n{mark}\n\
             endstream",
            mark.len().saturating_add(1)
        ),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /DA (/F1 12 Tf 0 g) \
         /Rect [160 140 280 180] /P 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Off /AS /Off /F 4 /Rect [20 \
             20 40 40] /AP << /N << /Yes 6 0 R /Off 7 0 R >> >> /P 4 0 R {states} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /T (colour) /Opt [(Red) (Green) \
         (Blue)] /V (Red) /F 4 /DA (/F1 12 Tf 0 g) /Rect [160 20 280 50] /P 4 0 R >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [20 150 44 174] /Contents (A note through the pipe) \
         /T (Ada) /Popup 13 0 R /P 4 0 R >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Popup /Rect [60 60 150 130] /Parent 12 0 R /Open false >>"
            .to_owned(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// The control the confined window placed for the field named `name`, as the widget it is.
pub(super) fn control<W: IsA<gtk4::Widget>>(window: &Rc<RefCell<ConfinedWindow>>, name: &str) -> W {
    turn_until(window, "placed the field's control", |window| {
        window
            .placed
            .iter()
            .any(|placed| placed.key.0 == QualifiedName::root(name))
    });
    let window = window.borrow();
    let placed = window
        .placed
        .iter()
        .find(|placed| placed.key.0 == QualifiedName::root(name))
        .expect("the control was placed above");
    placed
        .widget
        .clone()
        .downcast::<W>()
        .expect("the field's control is the widget the in-process window builds for its type")
}

/// The window's loop turned until the worker has answered everything sent.
pub(super) fn settled(window: &Rc<RefCell<ConfinedWindow>>) {
    turn_until(window, "answered every batch and read its page", |window| {
        window.held.is_empty()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
    });
}

/// The commands given to the in-process viewer, and its frame asked for, as the courier asks the
/// worker's after every batch.
pub(super) fn give(viewer: &mut Viewer, commands: Vec<Command>) {
    for command in commands {
        let _ = viewer.handle(command).count();
    }
    let _ = viewer.query(Query::Frame);
}

/// The value the field named `name` holds, as `Query::Fields` answered it.
pub(super) fn value_of(fields: &[viewer_core::FormField], name: &str) -> Option<String> {
    fields
        .iter()
        .find(|field| field.name.qualified == QualifiedName::root(name))
        .and_then(|field| field.value.as_ref())
        .map(|shown| shown.text.clone())
}

/// Page one's pixels as the window shows them.
fn page_one(window: &ConfinedWindow) -> Option<Vec<u8>> {
    window.slots.iter().find_map(|slot| match &slot.content {
        Content::Pixels(raster, _) if slot.page == 0 => Some(raster.data.clone()),
        _ => None,
    })
}

/// **A value typed into the control is the worker's field value, as it is the in-process
/// viewer's** (ADR 5141): the window places the in-process window's entry over `name`, showing
/// the value the worker read; text set into it and Enter send `Edit::SetField` and
/// `Command::CommitField` to the worker, the in-process viewer is given the same two commands, and
/// both answer the same fields afterwards. The page the worker draws back shows the new
/// appearance, the entry shows what the field took, and the worker says the document holds an
/// unsaved edit.
#[gtk4::test]
fn a_value_typed_through_the_worker_is_the_field_s_value_as_in_process() {
    let path = written("typed", &a_form());
    let (window, mut viewer) = both_sides(&path);
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    assert_eq!(entry.text(), "Ada");
    assert_eq!(
        viewer_host::form::fields(&window.borrow().heard),
        viewer_host::form::fields(&viewer)
    );
    let before = page_one(&window.borrow());
    entry.set_text("Grace");
    entry.emit_activate();
    let name = QualifiedName::root("name");
    give(
        &mut viewer,
        vec![
            Command::Edit(Edit::SetField {
                field: name.clone(),
                value: Entered::Text("Grace".to_owned()),
            }),
            Command::CommitField {
                field: name,
                by: Committing::Enter,
            },
        ],
    );
    assert_eq!(
        value_of(&viewer_host::form::fields(&viewer), "name").as_deref(),
        Some("Grace")
    );
    turn_until(&window, "heard the field take the typed value", |window| {
        value_of(&viewer_host::form::fields(&window.heard), "name").as_deref() == Some("Grace")
    });
    settled(&window);
    assert_eq!(
        viewer_host::form::fields(&window.borrow().heard),
        viewer_host::form::fields(&viewer)
    );
    turn_until(&window, "showed the field's new appearance", |window| {
        shown(window, 0) && page_one(window) != before
    });
    assert_eq!(entry.text(), "Grace");
    assert!(
        window.borrow().edits.unsaved(),
        "the worker says the document holds an edit no save has written"
    );
    let _ = std::fs::remove_file(&path);
}

/// **A field typed into is finished with as its page is left** (ISO 32000-2 §12.7.5.3, ADR 9986): the
/// control goes with the page, and the commit is sent once and names the field it was typed into.
#[gtk4::test]
fn a_field_being_typed_in_is_finished_with_as_its_page_is_turned() {
    let form = String::from_utf8(a_form())
        .expect("the form is ASCII")
        .replace(
            "/Count 1 /Kids [4 0 R]",
            "/Count 2 /Kids [4 0 R << /Type /Page /MediaBox [0 0 300 200] >>]",
        );
    let path = written("turned", form.as_bytes());
    let (window, _viewer) = both_sides(&path);
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    entry.set_text("Grace");
    settled(&window);
    assert!(!window.borrow().typed_paths.is_empty());
    window
        .borrow_mut()
        .dispatch(Command::GoTo(viewer_core::PageTarget::Last));
    turn_until(&window, "left the page of the field", |window| {
        window.placed.is_empty()
    });
    assert!(window.borrow().typed_paths.is_empty());
    settled(&window);
    window
        .borrow_mut()
        .dispatch(Command::GoTo(viewer_core::PageTarget::First));
    let entry = control::<gtk4::Entry>(&window, "name");
    assert_eq!(entry.text(), "Grace");
    let _ = std::fs::remove_file(&path);
}

/// **A check box ticked and a drop-down's option chosen are the same choices through the worker**
/// (ADR 5141): each control's own signal sends what the in-process window's sends — the check
/// box's §12.7.5.2.3 on state, through `viewer_host::toggling`, and the drop-down's position in
/// Table 234's `/Opt` — and both viewers answer the same fields afterwards, which the controls show.
#[gtk4::test]
fn a_box_ticked_and_an_option_chosen_through_the_worker_are_as_in_process() {
    let path = written("chosen", &a_form());
    let (window, mut viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let drop = control::<gtk4::DropDown>(&window, "colour");
    settled(&window);
    assert!(!check.is_active());
    assert_eq!(drop.selected(), 0);
    check.set_active(true);
    drop.set_selected(1);
    let fields = viewer_host::form::fields(&viewer);
    let agree = fields
        .iter()
        .find(|field| field.name.qualified == QualifiedName::root("agree"))
        .expect("the in-process viewer names the check box");
    let widget = &agree.widgets[0];
    let viewer_host::form::Clicked::Toggles { entered, .. } = viewer_host::toggling(
        &agree.name,
        widget.annotation,
        agree.read_only,
        true,
        false,
        widget.on_state.as_deref(),
    ) else {
        panic!("a check box that is not read-only toggles");
    };
    give(
        &mut viewer,
        vec![
            Command::Edit(Edit::SetField {
                field: QualifiedName::root("agree"),
                value: entered,
            }),
            Command::Edit(Edit::SetField {
                field: QualifiedName::root("colour"),
                value: Entered::Chosen(vec![1]),
            }),
        ],
    );
    assert_eq!(
        value_of(&viewer_host::form::fields(&viewer), "colour").as_deref(),
        Some("Green")
    );
    settled(&window);
    assert_eq!(
        viewer_host::form::fields(&window.borrow().heard),
        viewer_host::form::fields(&viewer)
    );
    assert!(check.is_active());
    assert_eq!(drop.selected(), 1);
    let _ = std::fs::remove_file(&path);
}

/// **A box ticked through the worker is activated there** (ISO 32000-2 §12.5.6.19): its `/A` runs
/// with its value, and what the action did to another field is what that field's control shows
/// (ADR 10147).
#[gtk4::test]
fn a_box_ticked_through_the_worker_runs_its_action() {
    let form = a_form_whose_box("/A << /S /ResetForm /Fields [(name)] >>");
    let path = written("ticked-action", &form);
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    assert_eq!(entry.text(), "Ada");
    check.set_active(true);
    turn_until(&window, "reset the text field", |_| entry.text() == "");
    settled(&window);
    assert!(check.is_active());
    let _ = std::fs::remove_file(&path);
}

/// **A box clicked with the mouse is one act in the worker** (ADR 10147): the press and the release
/// that reach the control are not told as well, so its action runs once and one undo takes both back.
#[gtk4::test]
fn a_box_clicked_through_the_worker_runs_its_action_once() {
    let form = a_form_whose_box("/A << /S /ResetForm /Fields [(name)] >>");
    let path = written("clicked-action", &form);
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    turn_until(&window, "allocated the box's control", |_| {
        check.width() > 0 && check.is_mapped()
    });
    let overlay = window.borrow().overlay.clone();
    let inside = check
        .compute_point(&overlay, &gtk4::graphene::Point::new(5.0, 5.0))
        .expect("the box is in the overlay");
    let (x, y) = (f64::from(inside.x()), f64::from(inside.y()));
    for action in [PointerAction::Pressed, PointerAction::Released] {
        window.borrow_mut().pointer_through_a_control(x, y, action);
    }
    check.set_active(true);
    turn_until(&window, "reset the text field", |_| entry.text() == "");
    settled(&window);
    assert!(check.is_active());
    window.borrow_mut().dispatch(Command::Undo);
    settled(&window);
    assert_eq!(entry.text(), "Ada");
    assert!(!check.is_active(), "one step");
    let _ = std::fs::remove_file(&path);
}

/// **What a person did while the worker was at the batch before it stays on its control** (ADR
/// 9749). The box's tick goes out at once; the text and the option are held behind it, so the first
/// answer to come back holds neither, and a control written from it would show the value the person
/// has just replaced — and give the next key that value to be typed into.
#[gtk4::test]
fn a_change_held_behind_a_batch_is_not_taken_back_by_its_answer() {
    let path = written("held-change", &a_form());
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    let drop = control::<gtk4::DropDown>(&window, "colour");
    settled(&window);
    check.set_active(true);
    assert!(
        window
            .borrow()
            .worker
            .as_ref()
            .is_some_and(|worker| worker.busy),
        "the tick is out"
    );
    entry.set_text("Grace");
    drop.set_selected(2);
    for field in ["name", "colour"] {
        assert!(
            window.borrow().held.iter().any(|command| matches!(
                command,
                Command::Edit(Edit::SetField { field: held, .. }) if *held == field
            )),
            "{field} waits behind it"
        );
    }
    turn_until(&window, "answered every batch", |window| {
        assert_eq!(entry.text(), "Grace");
        assert_eq!(drop.selected(), 2);
        window.held.is_empty()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
    });
    let fields = viewer_host::form::fields(&window.borrow().heard);
    assert_eq!(value_of(&fields, "name").as_deref(), Some("Grace"));
    assert_eq!(value_of(&fields, "colour").as_deref(), Some("Blue"));
    let _ = std::fs::remove_file(&path);
}

/// **A box ticked while the worker is busy keeps its tick, as the text before it does** (ADRs 9749,
/// 10147): the answer to the batch that was out knows nothing of it.
#[gtk4::test]
fn a_box_ticked_behind_a_batch_is_not_taken_back_by_its_answer() {
    let path = written("held-tick", &a_form());
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    entry.set_text("Grace");
    check.set_active(true);
    assert!(holds_a_turn(&window), "the tick waits behind the text");
    turn_until(&window, "answered every batch", |window| {
        assert!(check.is_active());
        window.held.is_empty()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
    });
    let fields = viewer_host::form::fields(&window.borrow().heard);
    assert!(fields.iter().any(
        |field| field.name.qualified == "agree" && field.widgets.iter().any(|widget| widget.on)
    ));
    let _ = std::fs::remove_file(&path);
}

/// **A tick that waits is given up with the file it was made in** (ADR 9752): the field it names is
/// that file's, and a box of the same name in the next one is another box.
#[gtk4::test]
fn a_box_ticked_in_a_file_that_was_replaced_is_given_up() {
    let path = written("replaced-tick", &a_form());
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    entry.set_text("Grace");
    check.set_active(true);
    assert!(holds_a_turn(&window));
    window.borrow_mut().place_controls_afresh();
    assert!(!holds_a_turn(&window));
    settled(&window);
    let _ = std::fs::remove_file(&path);
}

/// Whether a button turned waits for the worker.
fn holds_a_turn(window: &Rc<RefCell<ConfinedWindow>>) -> bool {
    window
        .borrow()
        .held
        .iter()
        .any(|command| matches!(command, Command::Edit(Edit::Turn { .. })))
}

/// **A choice that waits for the worker is a position in the list the control showed** (ISO 32000-2
/// §12.7.5.4, ADR 9750). A script's new list reaches the window before the choice reaches the
/// worker: the position is another option there, so the choice is given up and the drop-down lists
/// what the field has now. Text held beside it names no option and stays.
#[gtk4::test]
fn a_choice_held_while_the_options_changed_is_given_up() {
    let path = written("held-choice", &a_form());
    let (window, _viewer) = both_sides(&path);
    let check = control::<gtk4::CheckButton>(&window, "agree");
    let entry = control::<gtk4::Entry>(&window, "name");
    let drop = control::<gtk4::DropDown>(&window, "colour");
    settled(&window);
    check.set_active(true);
    entry.set_text("Grace");
    drop.set_selected(2);
    let mut fields = viewer_host::form::fields(&window.borrow().heard);
    let place = fields
        .iter()
        .position(|field| field.name.qualified == QualifiedName::root("colour"))
        .expect("the combo box");
    let pdf_model::form::Control::Choice(choice) = &mut fields[place].control else {
        panic!("a choice field");
    };
    choice.options.remove(0);
    window.borrow_mut().make_again(&fields, &[place]);
    assert!(
        !window.borrow().held.iter().any(|command| matches!(
            command,
            Command::Edit(Edit::SetField {
                value: Entered::Chosen(_),
                ..
            })
        )),
        "the choice named an option of the old list"
    );
    let listed = control::<gtk4::DropDown>(&window, "colour")
        .model()
        .map(|model| model.n_items());
    assert_eq!(listed, Some(2));
    settled(&window);
    let fields = viewer_host::form::fields(&window.borrow().heard);
    assert_eq!(value_of(&fields, "colour").as_deref(), Some("Red"));
    assert_eq!(value_of(&fields, "name").as_deref(), Some("Grace"));
    let _ = std::fs::remove_file(&path);
}

/// No window open.
const NONE: [viewer_core::PopupWindow; 0] = [];

/// The window's popup layer's children.
pub(super) fn popups_placed(window: &ConfinedWindow) -> usize {
    std::iter::successors(window.popups.first_child(), WidgetExt::next_sibling).count()
}

/// A click — the pointer moved there, then a press and a release at that point — on both sides.
pub(super) fn click(window: &Rc<RefCell<ConfinedWindow>>, viewer: &mut Viewer, at: (f32, f32)) {
    hover(window, viewer, at);
    let _ = point(window, viewer, at, PointerAction::Pressed);
    let _ = point(window, viewer, at, PointerAction::Released);
    let _ = viewer.query(Query::Frame);
}

/// **A note's popup opens and closes through the worker as in process** (ADR 5142): a click on
/// the §12.5.6.4 text annotation reaches the worker's viewer as `Command::Pointer`, which opens
/// §12.5.6.14's window (§12.5.1's "opening a popup window displaying a text note"); both viewers
/// then answer the same open window, the confined window puts it in its popup layer, and a second
/// click closes it on both sides.
#[gtk4::test]
fn a_note_s_popup_opens_and_closes_through_the_worker_as_in_process() {
    let path = written("popup", &a_form());
    let (window, mut viewer) = both_sides(&path);
    settled(&window);
    assert_eq!(viewer_host::popup::open(&viewer), NONE);
    assert_eq!(viewer_host::popup::open(&window.borrow().heard), NONE);
    // Near the `/Rect`'s top-left corner: a text annotation "shall behave as if the NoZoom and
    // NoRotate annotation flags ... were always set" (§12.5.6.4), so its icon keeps its size as
    // the page is magnified and the `/Rect`'s middle at this magnification is off it.
    let on_the_note = on_page_one(&viewer, (22.0, 172.0));
    click(&window, &mut viewer, on_the_note);
    let opened = viewer_host::popup::open(&viewer);
    assert_eq!(opened.len(), 1, "a click on the note opens its window");
    turn_until(&window, "showed the note's window", |window| {
        popups_placed(window) == 1
    });
    settled(&window);
    assert_eq!(viewer_host::popup::open(&window.borrow().heard), opened);
    assert_eq!(popups_placed(&window.borrow()), 1);
    click(&window, &mut viewer, on_the_note);
    assert_eq!(viewer_host::popup::open(&viewer), NONE);
    turn_until(&window, "closed the note's window", |window| {
        popups_placed(window) == 0
    });
    settled(&window);
    assert_eq!(viewer_host::popup::open(&window.borrow().heard), NONE);
    let _ = std::fs::remove_file(&path);
}
