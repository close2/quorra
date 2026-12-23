//! ISO 32000-2 §12.7.5.4: a choice crosses to the field as a position in Table 234's `/Opt`, so the
//! drop-down whose list a script rewrote is made again, and only that one (ADR 9750).

use viewer_core::{Answer, Query};
use viewer_host::form::control_kind;

use super::super::forms::placement;
use super::{opened, written};

/// A text field and a combo box over `/Opt [(a) (b)]`.
fn a_form() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (name) \
         /Rect [20 350 220 380] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Ch /Ff 131072 /T (country) \
         /Opt [(a) (b)] /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ])
}

/// 3215-A06: the control on the screen was made for a list the field no longer has. Neither the
/// field's name nor its widget differs, and the rest of the page's controls stay where a person may
/// be typing.
#[test]
fn a_drop_down_made_for_another_list_is_made_again_and_no_other_control_is() {
    let path =
        std::env::temp_dir().join(format!("quorra-qt-made-again-{}.pdf", std::process::id()));
    std::fs::write(&path, a_form()).expect("the document is written");
    let mut host = opened(&path);
    host.pump(Vec::new());
    let _ = host.take_update();
    let _ = host.controls_made_again();

    host.pump(Vec::new());
    assert!(!host.take_update().controls);
    assert!(host.controls_made_again().is_empty(), "nothing changed");

    let Answer::Fields(mut fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let pdf_model::form::Control::Choice(choice) = &mut fields[1].control else {
        panic!("a choice field");
    };
    choice.options.remove(0);
    let of_another_list = placement(
        &fields[1],
        &fields[1].widgets[0],
        &control_kind(&fields[1].control),
    )
    .expect("a combo box is placed");
    host.placed[1] = of_another_list;
    host.pump(Vec::new());
    assert!(!host.take_update().controls, "the page's controls stay");
    assert_eq!(host.controls_made_again(), [1]);
    assert_eq!(host.control_options(1), ["a", "b"]);
    std::fs::remove_file(&path).expect("the document is removed");
}
