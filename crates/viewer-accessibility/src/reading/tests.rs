//! [`republishes`]: what a command changes decides whether §14.7's tree is published again.

use accesskit::{Role, Toggled};
use viewer_core::{
    Answer, Command, Committing, DocumentId, FocusMove, PointerAction, Query, Viewer,
};

use super::{Reading, republishes};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// The commands review 2325's Y04 named, each of which changes a field or a layer without moving
/// the page or the viewport, so [`super::Showing`] cannot see it.
#[test]
fn what_changes_a_field_or_a_layer_republishes() {
    let widget = pdf_syntax::ObjectId::new(4, 0);
    for command in [
        Command::Activate(widget),
        Command::CommitField {
            field: "name".into(),
            by: Committing::Enter,
        },
        Command::CancelField {
            field: "name".into(),
        },
        Command::Focused(FocusMove::Next),
        Command::Tick { millis: 100 },
        Command::Audience(pdf_model::optional_content::Audience::default()),
        Command::Clock(None),
        Command::Presented,
    ] {
        assert!(republishes(&command), "{command:?}");
    }
}

/// What moves only the view is [`super::Showing`]'s to compare, and a pointer sample is not a click.
#[test]
fn what_moves_only_the_view_does_not() {
    for command in [
        Command::Scroll { dx: 0.0, dy: 10.0 },
        Command::Pointer {
            at: (1.0, 1.0),
            action: PointerAction::Moved,
        },
        Command::Separations(true),
        Command::Copy,
    ] {
        assert!(!republishes(&command), "{command:?}");
    }
}

/// Assembles a document from object bodies, with object 1 the catalog.
fn assembled(objects: &[&str]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body.as_bytes());
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// Whether the one check box on the screen is published ticked, from a reading gathered now.
fn ticked(viewer: &Viewer) -> Option<Toggled> {
    let reading = Reading::of(viewer, "a window", "a document", (400.0, 400.0));
    let update = reading.with_view(crate::tree::build);
    update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::CheckBox)
        .and_then(|(_, node)| node.toggled())
}

/// The host's half, end to end: a push button's §12.7.6.3 reset-form action, carried out by the
/// Space or Enter a focused button takes ([`Command::Activate`]), clears a ticked box, and the
/// tree a host rebuilds because [`republishes`] said so announces it unticked.
#[test]
fn a_button_that_clears_a_box_is_heard_to_have_cleared_it() {
    let bytes = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (clear) /Rect [10 10 60 30] \
         /P 3 0 R /A << /S /ResetForm >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Yes /AS /Yes \
         /Rect [10 150 30 170] /P 3 0 R /AP << /N << /Yes 6 0 R /Off 6 0 R >> >> >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
    ]);
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    assert!(matches!(
        viewer.query(Query::CurrentPage),
        Answer::Page { .. }
    ));
    assert_eq!(ticked(&viewer), Some(Toggled::True), "the file's /V");

    let activate = Command::Activate(pdf_syntax::ObjectId::new(4, 0));
    assert!(republishes(&activate), "the host rebuilds the tree");
    viewer.handle(activate).for_each(drop);
    assert_eq!(
        ticked(&viewer),
        Some(Toggled::False),
        "§12.7.6.3's reset took the box to its default, which is off"
    );
}
