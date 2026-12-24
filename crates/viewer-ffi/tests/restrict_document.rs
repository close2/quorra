//! `quorra_restrict_document_operation` where a caller holds more than one document: the level is
//! the focused document's alone, and every other departure of each stays where it was put
//! (ADR 1145).

use pdf_model::restriction::Operation;
use pdf_model::view::Entered;
use viewer_core::RestrictionLevel;
use viewer_ffi::{EventKind, Session};

/// One page with one text field `a` stating Table 227's `ReadOnly`, whose level is `on` until a
/// reader says otherwise, so that filling it in shows the level its document is at.
fn read_only_field() -> Vec<u8> {
    b"%PDF-1.7\n\
      1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
      /DA (/Helv 12 Tf 0 g) >> >>\nendobj\n\
      2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
      3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>\nendobj\n\
      4 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /Ff 1 /F 4 \
      /Rect [20 20 120 40] >>\nendobj\n\
      trailer\n<< /Root 1 0 R /Size 5 >>\n"
        .to_vec()
}

/// Whether the document in front refuses to have its read-only field filled in.
fn refuses(session: &mut Session) -> bool {
    let events = session.set_field("a", Entered::Text("typed".to_owned()));
    (0..events.len()).any(|index| events.kind(index) == Ok(EventKind::Refused))
}

/// A departure set on one document is not carried to the next by a second one set there, and is
/// still the first document's after another has been opened and given its own.
#[test]
fn a_departure_is_the_document_it_was_set_on() {
    let mut session = Session::new(400, 400, 1.0);
    drop(session.open(1, read_only_field(), None, None));
    assert!(refuses(&mut session), "the default is on");
    drop(session.restrict_document(Operation::ChangeReadOnly, Some(RestrictionLevel::Off)));
    assert!(!refuses(&mut session), "the first document departs");

    drop(session.open(2, read_only_field(), None, None));
    drop(session.focus(1));
    drop(session.restrict_document(Operation::Extract, Some(RestrictionLevel::Ask)));
    assert!(
        !refuses(&mut session),
        "the first departure stays beside the second"
    );

    drop(session.focus(2));
    drop(session.restrict_document(Operation::Extract, Some(RestrictionLevel::Ask)));
    assert!(
        refuses(&mut session),
        "the second document never departed for a read-only field"
    );
}
