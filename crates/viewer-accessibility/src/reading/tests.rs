//! [`republishes`]: what a command changes decides whether §14.7's tree is published again.

use accesskit::{Role, Toggled};
use viewer_core::{
    Answer, Command, Committing, DocumentId, FocusMove, PointerAction, Query, Viewer,
};

use super::{Reading, Showing, republishes};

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

/// A page of one check box and one link, opened in a window of 400 by 400.
fn a_box_and_a_link() -> Viewer {
    let bytes = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /Rect [90 90 110 110] /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Link /Rect [90 60 110 80] /Contents (the terms) \
         /A << /S /URI /URI (https://example.org) >> >>",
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
    viewer
}

/// A scroll moves every place in the tree, so it is a page shown somewhere new and the tree is
/// published again (ADR 10055): the bridge answers a client's click from the tree it holds, and
/// one gathered before the scroll would click where the link was.
#[test]
fn a_page_that_moved_is_read_again_where_it_now_is() {
    let mut viewer = a_box_and_a_link();
    viewer
        .handle(Command::Zoom {
            zoom: viewer_core::Zoom::Scale(8.0),
            at: None,
        })
        .for_each(drop);
    let place = |viewer: &Viewer| {
        let reading = Reading::of(viewer, "a window", "a document", (400.0, 400.0));
        let clicks = reading.with_view(crate::tree::click_places);
        clicks.last().map(|(_, place)| *place).expect("the link's")
    };
    let (shown, was) = (Showing::of(&viewer, 400, 400), place(&viewer));
    assert_eq!(Showing::of(&viewer, 400, 400), shown, "nothing moved");
    viewer
        .handle(Command::Scroll { dx: 0.0, dy: 30.0 })
        .for_each(drop);
    assert_ne!(Showing::of(&viewer, 400, 400), shown, "the page moved");
    let now = place(&viewer);
    assert!(
        ((was[1] - now[1]).abs() - 30.0).abs() < 0.01,
        "the link moved with it by the scroll: {was:?} to {now:?}"
    );
}

/// Tab puts §12.5.1's focus on an annotation, and the tree says which (ADR 10055) — unless the
/// window's toolkit placed a control of its own there, which has the focus on the same bus.
#[test]
fn the_annotation_tab_reached_is_the_trees_focus() {
    let mut viewer = a_box_and_a_link();
    let focused = |viewer: &Viewer, controls: &[pdf_syntax::ObjectId]| {
        let reading = Reading::of(viewer, "a window", "a document", (400.0, 400.0))
            .beside_the_controls(controls.iter().copied());
        let update = reading.with_view(|view| crate::tree::build_noted(view, &reading.notes()));
        let (_, node) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == update.focus)
            .expect("the update holds what it focuses");
        node.role()
    };
    assert_eq!(focused(&viewer, &[]), Role::Window, "nothing has it yet");
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    assert_eq!(focused(&viewer, &[]), Role::CheckBox);
    let control = pdf_syntax::ObjectId::new(4, 0);
    assert_eq!(focused(&viewer, &[control]), Role::Window);
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    assert_eq!(focused(&viewer, &[control]), Role::Link);
}

/// A page a scroll brought on while its read is out is published once it is read, though nothing
/// has moved since: the tree gathered before it had none of its text (ADR 10139).
#[test]
fn a_page_read_after_it_was_shown_is_published_again() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: assembled(&[
                "<< /Type /Catalog /Pages 2 0 R /PageLayout /OneColumn >>",
                "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 400] >>",
            ])
            .into(),
            password: None,
            fragment: None,
        },
        Command::Zoom {
            zoom: viewer_core::Zoom::Scale(2.0),
            at: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
        .handle_unread(Command::Scroll { dx: 0.0, dy: 600.0 })
        .for_each(drop);
    let unread = Showing::of(&viewer, 400, 400).expect("a document is open");
    viewer.read_the_rest().for_each(drop);
    let read = Showing::of(&viewer, 400, 400).expect("a document is open");
    assert!(unread.place.is_some(), "the page a person is on was read");
    assert_eq!(unread.place, read.place, "and has not moved");
    assert_ne!(unread, read, "and what is on the screen has changed");
}
