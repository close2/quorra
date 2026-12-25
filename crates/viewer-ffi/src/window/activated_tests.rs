//! `quorra_window_toggle_field` and `quorra_window_activate`: a box turned runs its action with its
//! value as one step (ISO 32000-2 §12.5.6.19's `/A`), and a button out of reach is said rather
//! than ignored (ADRs 10147, 10108).

use std::fmt::Write as _;

use viewer_core::{Answer, Command, Query};
use viewer_host::native_window::NativeWindow as _;

use super::{OwedKind, Window};

/// A text field `name` holding `stated`; a check box whose `/A` resets it, which empties a field
/// stating no `/DV`; and a push button that would too, were it not Table 227's read-only.
fn a_form() -> String {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Tx /T (name) /V (stated) \
         /Rect [20 350 220 380] /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /T (box) /AS /Off \
         /Rect [20 300 40 320] /AP << /N << /Yes 8 0 R /Off 8 0 R >> >> \
         /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Btn /Ff 65537 /T (locked) \
         /Rect [20 250 80 280] /A << /S /ResetForm /Fields [(name)] >> >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
    ])
}

/// The objects, numbered from 1, as a file whose catalog is the first.
fn written(objects: &[&str]) -> String {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// The field `name`'s value and whether the box is on.
fn stands(window: &Window) -> (String, bool) {
    let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let named = |name: &str| fields.iter().find(|field| field.name.qualified == name);
    let name = named("name").and_then(|field| field.value.as_ref());
    (
        name.map_or_else(String::new, |value| value.text.clone()),
        named("box").is_some_and(|field| field.widgets.iter().any(|widget| widget.on)),
    )
}

/// A window over [`a_form`], with nothing owed.
fn opened(name: &str) -> Window {
    let path = std::env::temp_dir().join(format!("quorra-ffi-{name}-{}.pdf", std::process::id()));
    std::fs::write(&path, a_form()).expect("the form is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    let _ = std::fs::remove_file(&path);
    window
}

#[test]
fn a_box_turned_runs_its_action_in_one_step() {
    let mut window = opened("turned");
    window.toggle_field(5, 0, true).expect("the box");
    assert_eq!(stands(&window), (String::new(), true));
    window.dispatch(Command::Undo);
    assert_eq!(stands(&window), ("stated".to_owned(), false), "one step");
}

#[test]
fn a_read_only_push_button_activated_is_said_and_does_nothing() {
    let mut window = opened("locked");
    window.activate(6, 0);
    assert_eq!(stands(&window).0, "stated");
    let owed = window.take_owed();
    let said: Vec<&str> = (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Said))
        .filter_map(|index| owed.text(index).ok())
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said.iter()
            .all(|said| said.contains("locked") && said.contains("Table 227")),
        "{said:?}"
    );
}
