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
use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, FocusMove, PageTarget, PointerAction, Query,
    RestrictionLevel, RestrictionPolicy, RestrictionScope, Viewer,
};
use viewer_host::{Decided, Key, Keyboard, Mode, Modifiers, System, Waiting, decide};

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
    file_of(&objects)
}

/// A file of `objects`, numbered from one, the first its catalogue.
fn file_of(objects: &[String]) -> Vec<u8> {
    use std::fmt::Write as _;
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
    focused_in(form(), wanted)
}

/// A viewer with `bytes` open and §12.5.1's focus on `wanted`.
fn focused_in(bytes: Vec<u8>, wanted: ObjectId) -> Viewer {
    let mut viewer = Viewer::new(600, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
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
        System::Plain,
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

/// Table 227 bit 1's box refuses Space by name, and lets an arrow scroll the page; so does a set
/// of radio buttons it locks, whose arrows would else select.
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
    let locked = focused_in(
        buttons(
            "5 0 R",
            "6 0 R 7 0 R",
            &[
                "<< /FT /Btn /Ff 32769 /T (set) /Kids [6 0 R 7 0 R] >>",
                "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /F 4 /AS /a /Rect [20 100 40 120] \
                 /AP << /N << /a 4 0 R /Off 4 0 R >> >> >>",
                "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /F 4 /AS /Off \
                 /Rect [60 100 80 120] /AP << /N << /b 4 0 R /Off 4 0 R >> >> >>",
            ],
        ),
        ObjectId::new(6, 0),
    );
    assert!(
        matches!(decided(&locked, Key::Space), Decided::Say(said) if said.contains("Table 227"))
    );
    assert!(
        matches!(decided(&locked, Key::Down), Decided::Window(_)),
        "the arrow is the page's: {:?}",
        decided(&locked, Key::Down)
    );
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

/// The object §12.5.1's focus is on, by number.
fn focus(viewer: &Viewer) -> Option<u32> {
    match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => Some(object.number),
        _ => None,
    }
}

/// One page of buttons, objects 5 onwards, whose states share the empty appearance 4.
fn buttons(fields: &str, annotations: &str, objects: &[&str]) -> Vec<u8> {
    let mut all = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{fields}] >> >>"),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [{annotations}] >>"),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    ];
    all.extend(objects.iter().map(|object| (*object).to_owned()));
    file_of(&all)
}

/// Whether the widget `number` is hidden now: an assistive technology is told of it no longer.
fn hides(viewer: &Viewer, number: u32) -> bool {
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the question");
    };
    !pages.iter().flat_map(|page| &page.widgets).any(|node| {
        node.annotation
            .is_some_and(|widget| widget.number == number)
    })
}

/// ISO 32000-2 §12.5.6.19 has a widget state an action performed when it is activated, and Space
/// turning a box activates it as a click does: once a press, the box's `/A` hides a field and the
/// second press's is the same action again, not a second one of the first press.
#[test]
fn space_runs_what_a_click_on_the_box_runs() {
    let bytes = buttons(
        "5 0 R 6 0 R",
        "5 0 R 6 0 R",
        &[
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /T (box) /Rect [20 150 40 170] \
             /AS /Off /AP << /N << /Yes 4 0 R /Off 4 0 R >> >> \
             /A << /S /Hide /T (other) >> >>",
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (other) /Rect [60 150 90 170] >>",
        ],
    );
    let mut viewer = focused_in(bytes, BOX);
    let Decided::Fill(commands) = decided(&viewer, Key::Space) else {
        panic!("Space fills the box");
    };
    assert_eq!(
        commands
            .iter()
            .filter(
                |sent| matches!(sent, Command::Edit(Edit::Turn { widget, .. }) if *widget == BOX)
            )
            .count(),
        1,
        "turned and activated once"
    );
    assert_eq!(commands.len(), 1, "by one command: {commands:?}");
    assert!(!hides(&viewer, 6));
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "box"), [5]);
    assert!(hides(&viewer, 6), "the box's /A ran");
}

/// Table 229 bit 26: buttons of one value "turn on and off in unison", so the button after the
/// selected one may be its twin, already on. The arrow goes on to the first that is off, and
/// §12.5.1's focus with it, so the next arrow goes on from there.
#[test]
fn an_arrow_passes_a_twin_and_takes_the_focus_along() {
    let radio = |name: &str, x: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /F 4 /AS /Off /Rect [{x} 100 {} 120] \
             /AP << /N << /{name} 4 0 R /Off 4 0 R >> >> >>",
            x.saturating_add(20)
        )
    };
    let (a, twin, b, last) = (
        radio("a", 20),
        radio("a", 60),
        radio("b", 100),
        radio("b", 140),
    );
    let bytes = buttons(
        "5 0 R",
        "6 0 R 7 0 R 8 0 R 9 0 R",
        &[
            // Bit 16, a radio set, and bit 26, in unison.
            "<< /FT /Btn /Ff 33587200 /T (set) /Kids [6 0 R 7 0 R 8 0 R 9 0 R] >>",
            &a,
            &twin,
            &b,
            &last,
        ],
    );
    let mut viewer = focused_in(bytes, ObjectId::new(6, 0));
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "set"), [6, 7]);
    press(&mut viewer, Key::Down);
    assert_eq!(on(&viewer, "set"), [8, 9]);
    assert_eq!(focus(&viewer), Some(8), "the focus follows the button");
    press(&mut viewer, Key::Down);
    assert_eq!(on(&viewer, "set"), [6, 7], "past the twin, round the end");
    assert_eq!(focus(&viewer), Some(6));
    press(&mut viewer, Key::Up);
    assert_eq!(on(&viewer, "set"), [8, 9], "and back round it");
    assert_eq!(focus(&viewer), Some(9));
}

/// Table 167 bit 2: "do not render the annotation or allow it to interact with the user". A box
/// its own action hides keeps the focus's place and answers no key.
#[test]
fn no_key_turns_a_box_that_is_hidden() {
    let bytes = buttons(
        "5 0 R",
        "5 0 R",
        &[
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /T (box) /Rect [20 150 40 170] \
             /AS /Off /AP << /N << /Yes 4 0 R /Off 4 0 R >> >> \
             /A << /S /Hide /T (box) >> >>",
        ],
    );
    let mut viewer = focused_in(bytes, BOX);
    press(&mut viewer, Key::Space);
    assert!(hides(&viewer, 5));
    assert_eq!(focus(&viewer), None, "no ring round what is not there");
    assert!(
        !matches!(decided(&viewer, Key::Space), Decided::Fill(_)),
        "a hidden box is not turned"
    );
}

/// Table 197's `/U` is performed when the button is released inside the annotation, and a button
/// whose work a producer put there does it for Enter as for a click: pressed and released once,
/// and the focus is on it.
#[test]
fn enter_runs_a_push_button_s_mouse_up() {
    let bytes = buttons(
        "5 0 R 6 0 R",
        "5 0 R 6 0 R",
        &[
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /Ff 65536 /T (go) \
             /Rect [20 150 40 170] /AA << /U << /S /Hide /T (other) >> >> >>",
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (other) /Rect [60 150 90 170] >>",
        ],
    );
    let mut viewer = focused_in(bytes, BOX);
    assert!(!hides(&viewer, 6));
    match decided(&viewer, Key::Enter) {
        Decided::Activate { annotation, .. } => {
            viewer.handle(Command::Activate(annotation)).for_each(drop);
        }
        other => panic!("Enter presses the button: {other:?}"),
    }
    assert!(hides(&viewer, 6), "the button's /U ran");
    assert_eq!(focus(&viewer), Some(5));
}

/// What the box of [`certified`] does when it is activated: it hides the text field 6.
const HIDES: &str = "/A << /S /Hide /T (other) >>";

/// A check box 5 stating `actions` beside the text fields 6 and 8, in a document
/// §12.8.2.2's `/DocMDP` certifies at Table 257's level 1, which admits no filling in; opened with
/// `level` for that and with the focus on the box.
fn certified(actions: &str, level: RestrictionLevel) -> Viewer {
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 8 0 R] >> \
         /Perms << /DocMDP 7 0 R >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [5 0 R 6 0 R 8 0 R] >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /F 4 /FT /Btn /T (box) /Rect [20 150 40 170] \
             /AS /Off /AP << /N << /Yes 4 0 R /Off 4 0 R >> >> {actions} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (other) /Rect [60 150 90 170] >>"
            .to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
         /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >>] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (third) /Rect [100 150 130 170] >>"
            .to_owned(),
    ]);
    let mut viewer = focused_in(bytes, BOX);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default()
                .with(Operation::BreakCertification, RestrictionLevel::Off)
                .with(Operation::FillInForm, level),
        )))
        .for_each(drop);
    viewer
}

/// The middle of [`certified`]'s box, in the viewport.
fn the_box(viewer: &Viewer) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    (
        geometry.origin.0 + 30.0 * geometry.scale,
        geometry.origin.1 + 40.0 * geometry.scale,
    )
}

/// A press and its release on the box, as a click on the page sends them.
fn click_the_box(viewer: &mut Viewer) {
    let at = the_box(viewer);
    for action in [PointerAction::Pressed, PointerAction::Released] {
        viewer
            .handle(Command::Pointer { at, action })
            .for_each(drop);
    }
}

fn answer(viewer: &mut Viewer, proceed: bool) {
    viewer
        .handle(Command::Answer {
            document: DocumentId(1),
            proceed,
        })
        .for_each(drop);
}

/// The level a reader sets for filling in a form holds for what turning a box does as for the
/// value: at `ask` neither happens before the answer, both after a yes and neither after a no; at
/// `on` neither happens (ADR 10147).
#[test]
fn a_box_s_action_waits_for_the_reader_s_answer_with_its_value() {
    for yes in [true, false] {
        let mut viewer = certified(HIDES, RestrictionLevel::Ask);
        press(&mut viewer, Key::Space);
        assert_eq!(on(&viewer, "box"), [] as [u32; 0]);
        assert!(!hides(&viewer, 6), "nothing runs before the answer");
        answer(&mut viewer, yes);
        assert_eq!(on(&viewer, "box").len(), usize::from(yes));
        assert_eq!(hides(&viewer, 6), yes, "the action goes with the value");
    }
    let mut viewer = certified(HIDES, RestrictionLevel::On);
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "box"), [] as [u32; 0]);
    assert!(!hides(&viewer, 6), "refused, so nothing runs");
    let mut viewer = certified(HIDES, RestrictionLevel::Off);
    press(&mut viewer, Key::Space);
    assert_eq!(on(&viewer, "box"), [5]);
    assert!(hides(&viewer, 6));
}

/// The same for a click on the page, where the host sends the value and the click apart.
#[test]
fn a_clicked_box_s_action_waits_for_the_reader_s_answer_with_its_value() {
    the_level_holds_for_the_action(click_the_box);
}

/// And for a host that sends the value and the activation apart, as the C interface's caller does.
#[test]
fn an_activated_box_s_action_waits_for_the_reader_s_answer_with_its_value() {
    the_level_holds_for_the_action(|viewer| {
        viewer.handle(Command::Activate(BOX)).for_each(drop);
    });
}

/// At every level, a box's value sent and then `clicked`.
fn the_level_holds_for_the_action(clicked: impl Fn(&mut Viewer)) {
    let turn = |viewer: &mut Viewer| {
        let edit = Command::Edit(Edit::SetField {
            field: "box".into(),
            value: viewer_core::Entered::Text("Yes".to_owned()),
        });
        viewer.handle(edit).for_each(drop);
        clicked(viewer);
    };
    for yes in [true, false] {
        let mut viewer = certified(HIDES, RestrictionLevel::Ask);
        turn(&mut viewer);
        assert!(!hides(&viewer, 6), "nothing runs before the answer");
        answer(&mut viewer, yes);
        assert_eq!(on(&viewer, "box").len(), usize::from(yes));
        assert_eq!(hides(&viewer, 6), yes, "the action goes with the value");
    }
    let mut viewer = certified(HIDES, RestrictionLevel::On);
    turn(&mut viewer);
    assert!(!hides(&viewer, 6), "refused, so nothing runs");
    let mut viewer = certified(HIDES, RestrictionLevel::Off);
    turn(&mut viewer);
    assert_eq!(on(&viewer, "box"), [5]);
    assert!(hides(&viewer, 6));
}

/// **A click on the page's own box is one step to undo**, though a window sends it as three commands: the
/// value, the press and the release. So is a value with the activation behind it. One undo takes the box
/// and what turning it did, here a §12.7.6.3 reset of a field filled in before, and one redo gives both
/// back (ADR 10319).
///
/// A click some time after the value is another act, and its undo leaves the box.
#[test]
fn a_box_s_value_and_the_click_behind_it_are_one_step() {
    let filled = |actions: &str| {
        let mut viewer = certified(actions, RestrictionLevel::Off);
        for (field, value) in [("other", "kept"), ("box", "Yes")] {
            let value = Command::Edit(Edit::SetField {
                field: field.into(),
                value: viewer_core::Entered::Text(value.to_owned()),
            });
            viewer.handle(value).for_each(drop);
        }
        viewer
    };
    let stands = |viewer: &Viewer| {
        let Answer::Fields(fields) = viewer.query(Query::Fields) else {
            panic!("an open document answers the question");
        };
        let other = fields
            .iter()
            .find(|field| field.name.qualified == "other")
            .and_then(|field| field.value.as_ref())
            .map_or_else(String::new, |value| value.text.clone());
        (!on(viewer, "box").is_empty(), other)
    };
    let (done, before) = ((true, String::new()), (false, "kept".to_owned()));
    let activate = |viewer: &mut Viewer| viewer.handle(Command::Activate(BOX)).for_each(drop);
    let ways: [&dyn Fn(&mut Viewer); 2] = [&click_the_box, &activate];
    for clicked in ways {
        for actions in [
            "/A << /S /ResetForm /Fields [(other)] >>",
            "/AA << /D << /S /ResetForm /Fields [(other)] >> >>",
            "/AA << /U << /S /ResetForm /Fields [(other)] >> >>",
        ] {
            let mut viewer = filled(actions);
            clicked(&mut viewer);
            assert_eq!(stands(&viewer), done, "{actions}");
            viewer.handle(Command::Undo).for_each(drop);
            assert_eq!(stands(&viewer), before, "{actions}");
            viewer.handle(Command::Redo).for_each(drop);
            assert_eq!(stands(&viewer), done, "{actions}");
        }
    }

    // Something in between, and the click is no part of the turn.
    let mut viewer = filled("/A << /S /ResetForm /Fields [(other)] >>");
    viewer
        .handle(Command::Pointer {
            at: (0.0, 0.0),
            action: PointerAction::Moved,
        })
        .for_each(drop);
    click_the_box(&mut viewer);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(stands(&viewer), (true, "kept".to_owned()));
}

/// Table 197 has an action for the pointer's way in, one for the press, one for the release and
/// one for the way out. A key that activates a box stands for the whole click, so each is performed
/// that the click would have performed (ADR 10108).
#[test]
fn a_key_runs_what_the_pointer_would_have_run_on_the_way() {
    for on_the_way in ["E", "D", "X"] {
        let actions = format!(
            "/AA << /{on_the_way} << /S /Hide /T (other) >> /U << /S /Hide /T (third) >> >>"
        );
        let mut viewer = certified(&actions, RestrictionLevel::Off);
        press(&mut viewer, Key::Space);
        assert!(hides(&viewer, 6), "/{on_the_way} is performed");
        assert!(hides(&viewer, 8), "and /U beside /{on_the_way}");
    }
}

/// Table 240's `IncludeCoordinates` sends "the coordinates of the mouse click that caused the
/// submit-form action", so a box whose control a mouse clicked sends what a click on the page's own
/// box does, and one a key turned sends none (ADR 10147).
#[test]
fn a_turned_box_submits_where_the_mouse_turned_it() {
    let submits = "/A << /S /SubmitForm /F << /FS /URL /F (https://example.net/s) >> /Flags 28 >>";
    let open = || certified(submits, RestrictionLevel::Off);
    let sent = |viewer: &mut Viewer, commands: Vec<Command>| -> Vec<String> {
        commands
            .into_iter()
            .flat_map(|command| viewer.handle(command).collect::<Vec<_>>())
            .filter_map(|event| match event {
                viewer_core::Event::Submit { submission, .. } => Some(submission.url),
                _ => None,
            })
            .collect()
    };
    let at = the_box(&open());
    let turned = |at| {
        viewer_host::form::turned(
            BOX,
            "box".into(),
            viewer_core::Entered::Text("Yes".to_owned()),
            at,
        )
    };
    let on_the_page = sent(
        &mut open(),
        vec![
            Command::Edit(Edit::SetField {
                field: "box".into(),
                value: viewer_core::Entered::Text("Yes".to_owned()),
            }),
            Command::Pointer {
                at,
                action: PointerAction::Pressed,
            },
            Command::Pointer {
                at,
                action: PointerAction::Released,
            },
        ],
    );
    assert_eq!(on_the_page.len(), 1, "control");
    assert_eq!(sent(&mut open(), vec![turned(Some(at))]), on_the_page);
    let by_a_key = sent(&mut open(), vec![turned(None)]);
    assert_eq!(by_a_key.len(), 1);
    assert_ne!(by_a_key, on_the_page, "a key has no coordinates");
}
