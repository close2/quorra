//! A file supplied by [`Command::SupplyFor`] reaches the document it names, whichever is in front
//! (ADR 9742): ISO 32000-2 §12.7.6.4's form data and a decline where the document stands, and a
//! §12.6.4.3 jump with the document brought to the front.

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Event, Purpose, Query, Viewer};

const FIRST: DocumentId = DocumentId(1);
const SECOND: DocumentId = DocumentId(2);
/// The link whose action imports `data.fdf`.
const IMPORTS: ObjectId = ObjectId::new(5, 0);
/// The link whose action goes to `other.pdf`.
const GOES: ObjectId = ObjectId::new(6, 0);
const DATA: &[u8] =
    b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (named) /V (imported) >>] >> >>\n\
                      endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";

/// One page with a text field and the two links.
fn form() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 12 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
         /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (named) /Rect [20 20 220 50] /F 4 >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 200 400 400] \
         /A << /S /ImportData /F (data.fdf) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 100 400 200] \
         /A << /S /GoToR /F (other.pdf) /D [0 /Fit] >> >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The first document's `link` followed, and the second opened in front of it before the file
/// arrives.
fn asked(link: ObjectId, purpose: Purpose) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    open(&mut viewer, FIRST);
    let events: Vec<Event> = viewer.handle(Command::Activate(link)).collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::NeedsFile { document: FIRST, purpose: asked, .. } if *asked == purpose
        )),
        "{events:?}"
    );
    open(&mut viewer, SECOND);
    viewer
}

fn open(viewer: &mut Viewer, id: DocumentId) {
    viewer
        .handle(Command::Open {
            id,
            bytes: form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
}

/// What the field of the document in front holds.
fn value(viewer: &Viewer) -> Option<String> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("a form answers its fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == "named")
        .and_then(|field| field.value)
        .map(|value| value.text)
        .filter(|text| !text.is_empty())
}

#[test]
fn form_data_fills_the_document_that_asked_behind_the_one_in_front() {
    let mut viewer = asked(IMPORTS, Purpose::ImportData);
    viewer
        .handle(Command::SupplyFor {
            document: FIRST,
            purpose: Purpose::ImportData,
            bytes: Some(DATA.to_vec()),
        })
        .for_each(drop);
    assert_eq!(value(&viewer), None, "the document in front asked nothing");
    viewer.handle(Command::Focus(FIRST)).for_each(drop);
    assert_eq!(value(&viewer).as_deref(), Some("imported"));
}

#[test]
fn a_decline_is_said_of_the_document_that_asked() {
    let mut viewer = asked(IMPORTS, Purpose::ImportData);
    let events: Vec<Event> = viewer
        .handle(Command::SupplyFor {
            document: FIRST,
            purpose: Purpose::ImportData,
            bytes: None,
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { document: FIRST, notes, .. }
                if notes.iter().any(|note| note.contains("data.fdf"))
        )),
        "{events:?}"
    );
}

#[test]
fn a_jump_brings_the_document_that_made_it_to_the_front() {
    let mut viewer = asked(GOES, Purpose::RemoteDocument);
    let events: Vec<Event> = viewer
        .handle(Command::SupplyFor {
            document: FIRST,
            purpose: Purpose::RemoteDocument,
            bytes: Some(form()),
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Opened {
                document: FIRST,
                ..
            }
        )),
        "the file replaces the document that named it: {events:?}"
    );
}

#[test]
fn a_file_for_a_document_that_closed_is_dropped() {
    let mut viewer = asked(IMPORTS, Purpose::ImportData);
    viewer.handle(Command::Close(FIRST)).for_each(drop);
    let answered = viewer
        .handle(Command::SupplyFor {
            document: FIRST,
            purpose: Purpose::ImportData,
            bytes: Some(DATA.to_vec()),
        })
        .count();
    assert_eq!(answered, 0);
    assert_eq!(value(&viewer), None);
}
