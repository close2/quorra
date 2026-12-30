//! ISO 32000-2 §12.7.5.4: a choice crosses to the field as a position in Table 234's `/Opt`, so a
//! `quorra_window` says that a drop-down made for another list is made again, and says it of that
//! control alone (ADR 9750). A value that changed under a control is owed too, and nothing is made
//! again for it (ADR 11386).

use std::fmt::Write as _;

use viewer_core::{Answer, Query};
use viewer_host::form::Built;

use super::{OwedKind, Window};

/// A text field and a combo box over `/Opt [(a) (b)]`, on one page.
fn form() -> String {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (name) \
         /Rect [20 350 220 380] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Ch /Ff 131072 /T (country) \
         /Opt [(a) (b)] /Rect [20 300 220 330] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// What the window owes about its controls: whether each is made again, or `None` where it owes
/// nothing about them.
fn made_again(window: &mut Window) -> Option<Vec<bool>> {
    let owed = window.take_owed();
    let record = (0..owed.len()).find(|index| owed.kind(*index) == Some(OwedKind::Controls))?;
    Some(
        (0..)
            .map_while(|control| owed.control_remade(record, control).ok())
            .collect(),
    )
}

#[test]
fn a_drop_down_made_for_another_list_is_owed_and_the_field_beside_it_is_not() {
    let path =
        std::env::temp_dir().join(format!("quorra-ffi-made-again-{}.pdf", std::process::id()));
    std::fs::write(&path, form()).expect("the form is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    assert_eq!(
        made_again(&mut window),
        Some(vec![true, true]),
        "the page's first"
    );
    window.owe_what_moved();
    assert_eq!(made_again(&mut window), None, "nothing changed");

    let Answer::Fields(mut fields) = window.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let pdf_model::form::Control::Choice(choice) = &mut fields[1].control else {
        panic!("a choice field");
    };
    choice.options.remove(0);
    window.shown.controls[1] =
        Built::of(&fields[1], &fields[1].widgets[0]).expect("a combo box is placed");
    window.owe_what_moved();
    assert_eq!(made_again(&mut window), Some(vec![false, true]));
    std::fs::remove_file(&path).expect("the form is removed");
}

/// ISO 32000-2 §12.7.4.3: a control shows its field's value, so a value that changes under it with
/// nobody's hand on it — a change taken out, an undo, a redo — is owed, and no control is made again.
#[test]
fn a_value_that_changes_under_its_control_is_owed() {
    let path =
        std::env::temp_dir().join(format!("quorra-ffi-value-owed-{}.pdf", std::process::id()));
    std::fs::write(&path, form()).expect("the form is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window
        .set_field_text("name", "Grace".to_owned())
        .expect("typed");
    window.commit_field("name").expect("finished with");
    window
        .set_field_text("name", "Hedy".to_owned())
        .expect("typed");
    window.commit_field("name").expect("finished with");
    let _ = made_again(&mut window);

    let holds = |window: &Window| {
        let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
            panic!("the page's fields are answered");
        };
        fields[0].value.as_ref().map(|value| value.text.clone())
    };
    let choose = |window: &mut Window, label: &str| {
        let row = crate::menu::rows()
            .iter()
            .position(|entry| entry.label == label);
        window.choose(row.expect("a row")).expect("chosen");
    };
    let shown_again = Some(vec![false, false]);

    let newest = viewer_host::past::lines(&window.state.viewer, window.state.documents.focused())
        .first()
        .expect("a change")
        .at;
    window
        .act_on_a_change(crate::kinds::RowKind::TakeOut, newest)
        .expect("taken out");
    assert_eq!(holds(&window).as_deref(), Some("Grace"));
    assert_eq!(made_again(&mut window), shown_again, "taken out");
    choose(&mut window, "Undo");
    assert_eq!(holds(&window).as_deref(), Some("Hedy"));
    assert_eq!(made_again(&mut window), shown_again, "an undo of that");
    choose(&mut window, "Undo");
    assert_eq!(holds(&window).as_deref(), Some("Grace"));
    assert_eq!(made_again(&mut window), shown_again, "an undo");
    choose(&mut window, "Redo");
    assert_eq!(holds(&window).as_deref(), Some("Hedy"));
    assert_eq!(made_again(&mut window), shown_again, "a redo");
    window
        .act_on_a_change(
            crate::kinds::RowKind::BackTo,
            viewer_core::Moment::default(),
        )
        .expect("back");
    assert_eq!(made_again(&mut window), shown_again, "back to the start");
    window.owe_what_moved();
    assert_eq!(made_again(&mut window), None, "nothing changed");
    std::fs::remove_file(&path).expect("the form is removed");
}
