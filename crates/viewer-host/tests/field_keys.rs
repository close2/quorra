//! §12.5.1's focus on a check box, a radio set and §12.7.5.4's two choice fields, operated from the
//! keyboard: [`viewer_host::decide`] answers for the focused field before the key table does.
//!
//! The keys are this program's choice, as `viewer_host::pressed` says; what each comes to is the
//! standard's. Table 229 bit 15 decides whether a selected radio button may be turned off, Table
//! 227 bit 1 whether a field answers at all, and Table 233 bits 18, 22 and 27 what a choice does.

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::form::Control;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, FocusMove, PageTarget, Query, Viewer};
use viewer_host::{Decided, Key, Keyboard, Mode, Modifiers, Waiting, decide};

/// The check box.
const BOX: ObjectId = ObjectId::new(5, 0);
/// The check box Table 227 bit 1 locks.
const LOCKED: ObjectId = ObjectId::new(6, 0);
/// The first of a radio set's three buttons.
const FIRST: ObjectId = ObjectId::new(8, 0);
/// The list box of three options.
const LIST: ObjectId = ObjectId::new(11, 0);
/// The drop-down of two, committed on selection.
const DROP: ObjectId = ObjectId::new(12, 0);
/// The list box Table 233 bit 22 lets several be selected in.
const SEVERAL: ObjectId = ObjectId::new(13, 0);

/// One page of every field these keys operate.
fn form() -> Vec<u8> {
    use std::fmt::Write as _;
    let button = |rest: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /F 4 /AS /Off \
             /AP << /N << /Yes 14 0 R /Off 14 0 R >> >> {rest} >>"
        )
    };
    let radio = |name: &str, x: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /F 4 /AS /Off /Rect [{x} 100 {} 120] \
             /AP << /N << /{name} 14 0 R /Off 14 0 R >> >> >>",
            x.saturating_add(20)
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /DA (/F 12 Tf) /Fields \
         [5 0 R 6 0 R 7 0 R 11 0 R 12 0 R 13 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots \
         [5 0 R 6 0 R 8 0 R 9 0 R 10 0 R 11 0 R 12 0 R 13 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        button("/FT /Btn /T (box) /Rect [20 150 40 170]"),
        button("/FT /Btn /Ff 1 /T (locked) /Rect [60 150 80 170]"),
        "<< /FT /Btn /Ff 49152 /T (set) /Kids [8 0 R 9 0 R 10 0 R] >>".to_owned(),
        radio("a", 20),
        radio("b", 60),
        radio("c", 100),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Ch /T (list) /Rect [20 50 80 90] \
         /Opt [(Red) (Green) (Blue)] /V (Red) >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Ch /Ff 67239936 /T (drop) \
         /Rect [100 50 160 70] /Opt [(One) (Two)] /V (One) >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Ch /Ff 2097152 /T (several) \
         /Rect [180 50 240 90] /Opt [(Red) (Green) (Blue)] /V [(Red) (Blue)] >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer with [`form`] open and §12.5.1's focus on `wanted`.
fn focused_on(wanted: ObjectId) -> Viewer {
    let mut viewer = Viewer::new(600, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    for _ in 0..9 {
        viewer
            .handle(Command::Focused(FocusMove::Next))
            .for_each(drop);
        if matches!(viewer.query(Query::Focus), Answer::Focus { object, .. } if object == wanted) {
            return viewer;
        }
    }
    panic!("§12.5.1's walk never reached {wanted:?}");
}

/// What `key` comes to while the page has the keyboard.
fn decided(viewer: &Viewer, key: Key) -> Decided {
    decide(
        viewer,
        key,
        Modifiers::NONE,
        Mode::Reading,
        Waiting::Nothing,
        Keyboard::Page,
    )
}

/// Presses `key` and does what a window does with a filled field.
fn press(viewer: &mut Viewer, key: Key) {
    match decided(viewer, key) {
        Decided::Fill(commands) => {
            for command in commands {
                viewer.handle(command).for_each(drop);
            }
        }
        other => panic!("{key:?} fills the focused field: {other:?}"),
    }
}

/// Which widgets of `name` are on, by object number.
fn on(viewer: &Viewer, name: &str) -> Vec<u32> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the fields are answered");
    };
    fields
        .iter()
        .filter(|field| field.name.qualified == name)
        .flat_map(|field| &field.widgets)
        .filter(|widget| widget.on)
        .map(|widget| widget.annotation.number)
        .collect()
}

/// Which options of the choice field `name` are selected.
fn selected(viewer: &Viewer, name: &str) -> Vec<usize> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the fields are answered");
    };
    fields
        .iter()
        .find(|field| field.name.qualified == name)
        .and_then(|field| match &field.control {
            Control::Choice(choice) => Some(choice.selected.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} is a choice field"))
}

/// Space turns the focused check box on and off again, and turns no page.
#[test]
fn space_toggles_the_focused_check_box() {
    let mut viewer = focused_on(BOX);
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "box"), [5]);
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "box"), [] as [u32; 0]);
    // An arrow means nothing to one box, so it is the page's.
    assert!(matches!(decided(&viewer, Key::Down), Decided::Window(_)));
}

/// Table 227 bit 1's box refuses Space by name, and lets an arrow scroll the page.
#[test]
fn a_locked_check_box_says_so() {
    let viewer = focused_on(LOCKED);
    assert!(
        matches!(decided(&viewer, Key::Space), Decided::Say(said) if said.contains("Table 227"))
    );
    assert!(matches!(
        decided(&viewer, Key::Right),
        Decided::Send(Command::GoTo(PageTarget::Next))
    ));
}

/// Arrows go round a radio set, and Table 229 bit 15 (this set states it) keeps the selected one
/// on when Space asks for it again.
#[test]
fn arrows_select_the_next_button_of_a_radio_set() {
    let mut viewer = focused_on(FIRST);
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "set"), [8]);
    assert!(
        matches!(decided(&viewer, Key::Space), Decided::Say(_)),
        "selecting the currently selected button has no effect"
    );
    press(&mut viewer, Key::Down);
    assert_eq!(on(&viewer, "set"), [9]);
    press(&mut viewer, Key::Right);
    assert_eq!(on(&viewer, "set"), [10]);
    press(&mut viewer, Key::Right);
    assert_eq!(on(&viewer, "set"), [8], "round the end of the set");
    press(&mut viewer, Key::Up);
    assert_eq!(on(&viewer, "set"), [10], "and back round it");
}

/// Up and Down step a list box's selection and stop at its ends; Space shows its options.
#[test]
fn arrows_step_a_list_boxs_selection() {
    let mut viewer = focused_on(LIST);
    assert!(matches!(decided(&viewer, Key::Up), Decided::Nothing));
    press(&mut viewer, Key::Down);
    press(&mut viewer, Key::Down);
    assert_eq!(selected(&viewer, "list"), [2]);
    assert!(matches!(decided(&viewer, Key::Down), Decided::Nothing));
    assert!(matches!(
        decided(&viewer, Key::Space),
        Decided::List { annotation, drops: false, .. } if annotation == LIST
    ));
}

/// A combo box's selection steps too, its list is one that drops down, and Table 233 bit 27
/// commits the selection as it is made.
#[test]
fn arrows_step_a_drop_down_and_commit_where_the_field_asks() {
    let mut viewer = focused_on(DROP);
    assert!(matches!(
        decided(&viewer, Key::Space),
        Decided::List { annotation, drops: true, .. } if annotation == DROP
    ));
    assert!(matches!(
        decided(&viewer, Key::Down),
        Decided::Fill(sent) if matches!(sent.last(), Some(Command::CommitField { .. }))
    ));
    press(&mut viewer, Key::Down);
    assert_eq!(selected(&viewer, "drop"), [1]);
}

/// Several selected options are not replaced by an arrow: the options are shown, to walk there.
#[test]
fn an_arrow_leaves_a_selection_of_several_alone() {
    let viewer = focused_on(SEVERAL);
    assert!(matches!(
        decided(&viewer, Key::Down),
        Decided::List { annotation, .. } if annotation == SEVERAL
    ));
    assert_eq!(selected(&viewer, "several"), [0, 2]);
}
