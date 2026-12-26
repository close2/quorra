//! ISO 32000-2 §12.8.3.4.5's verification, made on a thread of the host's (ADR 10232): what the
//! thread that answers digests for it, what a person is told until it lands, and what an answer
//! made under something else is worth.

use std::error::Error;

use pdf_signature::signature::signed_octets_read_here;
use viewer_core::{Command, DocumentId, Event, Prepared, TrustPolicy, Viewer};

const DOCUMENT: DocumentId = DocumentId(7);
/// An `ETSI.CAdES.detached` document whose digest is the one its signer signed.
const SIGNED: &[u8] = include_bytes!("fixtures/current_crl_report/current.pdf");
/// What the report says of it once it has been checked.
const VERIFIED: &str = "signature verifies under";
/// What is said until then.
const BEING_CHECKED: &str = "are still being checked: whether they hold is not known yet";

/// Opens `SIGNED` as `id`.
fn open(id: DocumentId) -> Command {
    Command::Open {
        id,
        bytes: SIGNED.to_vec().into(),
        password: None,
        fragment: None,
    }
}

/// A window's viewer on `SIGNED`, its outline read and taken in, the report not asked for.
fn a_window() -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    viewer.reports_beside(true);
    viewer.handle(open(DOCUMENT)).for_each(drop);
    while let Some(outline) = viewer.preparation() {
        assert!(!outline.makes_a_report(), "nobody waits for the report");
        viewer.prepared(outline.run()).for_each(drop);
    }
    viewer
}

/// What `events` say of the document as a whole.
fn said(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Whether `notes` hold `words`.
fn says(notes: &[String], words: &str) -> bool {
    notes.iter().any(|note| note.contains(words))
}

/// The report a person waits for, made on another thread and not yet handed back.
fn made_beside(viewer: &Viewer) -> Result<Prepared, Box<dyn Error>> {
    assert!(viewer.wants_a_preparation(), "a person waits for a report");
    let report = viewer.preparation().ok_or("a report to make")?;
    assert!(report.makes_a_report());
    assert!(!viewer.wants_a_preparation(), "one is being made");
    std::thread::spawn(move || report.run())
        .join()
        .map_err(|_| "the thread ended without an answer".into())
}

/// The counted row: octets digested on the thread that answers, for the report every window asks for
/// at the first frame and for the open's own verification, none; the same two without a thread
/// beside them digest what the signature covers.
#[test]
fn the_thread_that_answers_digests_nothing() -> Result<(), Box<dyn Error>> {
    let asks: [fn() -> Command; 2] = [|| Command::Report, || Command::Presented];
    for command in asks {
        let mut viewer = a_window();
        let before = signed_octets_read_here();
        let asked = said(viewer.handle(command()));
        assert!(says(&asked, BEING_CHECKED), "{asked:?}");
        assert!(!says(&asked, VERIFIED), "{asked:?}");
        let mut again = said(viewer.handle(command()));
        again.extend(said(viewer.handle(Command::Presented)));
        assert!(again.is_empty(), "said once: {again:?}");
        let report = made_beside(&viewer)?;
        let landed = said(viewer.prepared(report));
        assert!(says(&landed, VERIFIED), "{landed:?}");
        assert!(!says(&landed, BEING_CHECKED), "{landed:?}");
        assert_eq!(
            signed_octets_read_here(),
            before,
            "digested where it answers"
        );
        assert!(!viewer.report_waits() && !viewer.wants_a_preparation());

        let mut alone = a_window();
        alone.reports_beside(false);
        assert_eq!(said(alone.handle(command())), landed, "the same report");
        assert!(signed_octets_read_here() > before, "the count counts");
    }
    Ok(())
}

/// A report is of the policy and the document it was asked under: under another it is dropped and
/// asked for again, for another file it is dropped; and an edit or its undo changes nothing of what
/// was signed.
#[test]
fn an_answer_is_judged_by_what_was_true_when_it_was_asked() -> Result<(), Box<dyn Error>> {
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let under_the_old = made_beside(&viewer)?;
    viewer
        .handle(Command::Trust(TrustPolicy::default()))
        .for_each(drop);
    assert_eq!(said(viewer.prepared(under_the_old)), Vec::<String>::new());
    assert!(viewer.report_waits(), "the person still waits");
    let under_the_new = made_beside(&viewer)?;
    viewer.handle(Command::Undo).for_each(drop);
    assert!(says(&said(viewer.prepared(under_the_new)), VERIFIED));

    let mut reopened = a_window();
    reopened.handle(Command::Report).for_each(drop);
    let of_the_old = made_beside(&reopened)?;
    let opened = said(reopened.handle(open(DOCUMENT)));
    assert!(!says(&opened, VERIFIED), "{opened:?}");
    assert_eq!(said(reopened.prepared(of_the_old)), Vec::<String>::new());

    let mut closed = a_window();
    closed.handle(Command::Report).for_each(drop);
    let of_none = made_beside(&closed)?;
    closed.handle(Command::Close(DOCUMENT)).for_each(drop);
    assert_eq!(said(closed.prepared(of_none)), Vec::<String>::new());
    Ok(())
}

/// A window shows what is said as being about the document in front, so a report that lands while
/// another is there is said when its own is again.
#[test]
fn a_report_waits_for_its_document_to_be_in_front() -> Result<(), Box<dyn Error>> {
    let other = DocumentId(8);
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let report = made_beside(&viewer)?;
    viewer.handle(open(other)).for_each(drop);
    viewer.handle(Command::Focus(other)).for_each(drop);
    let landed = said(viewer.prepared(report));
    assert!(!says(&landed, VERIFIED), "{landed:?}");
    let in_front = said(viewer.handle(Command::Focus(DOCUMENT)));
    assert!(says(&in_front, VERIFIED), "{in_front:?}");
    Ok(())
}

/// A host whose thread ended without an answer has the report made where it stands, as every other
/// first use is.
#[test]
fn a_report_lost_with_its_thread_is_made_in_place() -> Result<(), Box<dyn Error>> {
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let lost = viewer.preparation().ok_or("a report to make")?;
    assert!(said(viewer.report_in_place()).is_empty(), "one is coming");
    drop(lost);
    assert!(viewer.wants_a_preparation());
    assert!(says(&said(viewer.report_in_place()), VERIFIED));
    Ok(())
}
