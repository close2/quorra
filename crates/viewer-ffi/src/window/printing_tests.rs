//! What a print let through becomes (ADR 11757): a job over the document as it stands in the window,
//! which asks nothing the window asked already. The package is the caller's, so that no printer is
//! needed and the job is the same on every system.

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use print_windows::job::{Level, Output, Prepared, PrintJob, Status as Exit};
use viewer_core::Command;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::Level as Asked;

use super::print_losses_tests::{STAMPED, opened, print};
use super::{PrintWishes, Window, pages_named};
use crate::Status;
use crate::kinds::{DuplexKind, PrintScalingKind};

/// §8.11: a page whose one rectangle is in a layer that the document turns on, of a document that
/// asks for three copies, both sides, no scaling and its second and third page (§12.2, Table 147).
const LAYERED: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /Order [6 0 R] >> >> \
     /ViewerPreferences << /NumCopies 3 /Duplex /DuplexFlipLongEdge /PrintPageRange [2 3] \
     /PrintScaling /None >> >>",
    "<< /Type /Pages /Kids [3 0 R 4 0 R 7 0 R] /Count 3 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 5 0 R \
     /Resources << /Properties << /Above 6 0 R >> >> >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    "<< /Length 41 >>\nstream\n/OC /Above BDC 20 20 200 200 re f EMC    \nendstream",
    "<< /Type /OCG /Name (Above) >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
];

/// §12.6.4.11: a link that hides the square beside it, and one that shows a square its file hides
/// (Table 167's bit 2); each square has an appearance and the bit to print it.
const HIDING: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>",
    "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A << /S /Hide /T 6 0 R >> >>",
    "<< /Type /Annot /Subtype /Link /Rect [30 0 50 20] /A << /S /Hide /T 7 0 R /H false >> >>",
    "<< /Type /Annot /Subtype /Square /F 4 /Rect [20 20 120 60] /AP << /N 8 0 R >> >>",
    "<< /Type /Annot /Subtype /Square /F 6 /Rect [20 80 120 120] /AP << /N 8 0 R >> >>",
    "<< /Type /XObject /Subtype /Form /BBox [0 0 100 40] /Length 16 >>\nstream\n\
     10 10 50 20 re f\nendstream",
];

/// The job of the print now standing, its package kept here.
fn job(window: &mut Window) -> PrintJob {
    let mut job = window.print_document().expect("a print stands").job();
    job.set_output(Output::Package);
    job
}

/// The package of page one of the print now standing.
fn first_page(window: &mut Window) -> Vec<u8> {
    let mut job = job(window);
    job.set_pages(Some(vec![(1, 1)]));
    assert_eq!(job.prepare(), Ok(Prepared::Ready), "{:?}", job.report());
    job.package().expect("it is prepared").to_vec()
}

#[test]
fn what_was_done_and_not_saved_is_printed_and_stays_unsaved() {
    let (mut window, path) = opened("as-it-stands", LAYERED, None);
    assert_eq!(
        window.print_document().err(),
        Some(Status::NoAnswer),
        "nothing prints yet"
    );
    print(&mut window);
    let before = first_page(&mut window);
    window.print_finish().expect("it stood");

    window.dispatch(Command::Edit(viewer_core::Edit::Pages {
        which: viewer_core::WhichPages::These(vec![1]),
        work: viewer_core::PageWork::Delete,
    }));
    assert!(window.state.showing.dirty);
    print(&mut window);
    let mut after = job(&mut window);
    after.set_pages(Some(vec![(1, 9)]));
    assert_eq!(after.prepare(), Ok(Prepared::Ready), "{:?}", after.report());
    let said = after.report().join("\n");
    assert!(
        said.contains("2 of 2"),
        "the page taken out is not printed: {said}"
    );
    assert!(window.state.showing.dirty, "and nothing was saved");
    window.print_finish().expect("it stood");

    window.dispatch(Command::Undo);
    print(&mut window);
    assert_eq!(
        first_page(&mut window),
        before,
        "taken back, it is the file"
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn a_layer_switched_off_in_the_window_is_off_on_paper() {
    let (mut window, path) = opened("layers", LAYERED, None);
    print(&mut window);
    let shown = first_page(&mut window);
    window.print_finish().expect("it stood");
    window.dispatch(Command::SetGroup {
        group: ObjectId::new(6, 0),
        on: false,
    });
    print(&mut window);
    let hidden = first_page(&mut window);
    assert!(
        hidden.len() < shown.len(),
        "the rectangle is gone: {} and {}",
        hidden.len(),
        shown.len()
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn what_an_action_hid_or_showed_is_so_on_paper() {
    let (mut window, path) = opened("hiding", HIDING, None);
    print(&mut window);
    let as_filed = first_page(&mut window);
    window.print_finish().expect("it stood");

    window.dispatch(Command::Activate(ObjectId::new(4, 0)));
    print(&mut window);
    let none = first_page(&mut window);
    window.print_finish().expect("it stood");
    assert!(
        none.len() < as_filed.len(),
        "the square that was hidden is gone: {} and {}",
        none.len(),
        as_filed.len()
    );

    window.dispatch(Command::Activate(ObjectId::new(5, 0)));
    print(&mut window);
    let other = first_page(&mut window);
    assert!(
        other.len() > none.len(),
        "the square that was shown is there: {} and {}",
        other.len(),
        none.len()
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn what_the_window_asked_is_not_asked_again() {
    let (mut window, path) = opened("asked-once", STAMPED, Some(Asked::Ask));
    print(&mut window);
    window.answer_what_waits(true).expect("the question waits");
    let document = window.print_document().expect("a yes lets it through");
    for asked in [Operation::Print, Operation::PrintFaithfully] {
        assert!(document.operations.contains(&(asked, Level::Off)));
    }
    let mut job = document.job();
    job.set_output(Output::Package);
    assert_eq!(job.prepare(), Ok(Prepared::Ready), "{:?}", job.report());
    assert_eq!(
        job.status(),
        Exit::Warned,
        "what the paper leaves out is said"
    );
    assert_eq!(job.losses().len(), 1);
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn a_dialogue_opens_on_what_the_document_asks() {
    let (window, path) = opened("wishes", LAYERED, None);
    assert_eq!(
        window.print_wishes(),
        PrintWishes {
            at: 1,
            copies: 3,
            sides: Some(DuplexKind::FlipLongEdge),
            scaling: PrintScalingKind::NoScaling,
            pages: "2-3".to_owned(),
        }
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
    let (window, path) = opened("no-wishes", STAMPED, None);
    assert_eq!(
        window.print_wishes(),
        PrintWishes {
            at: 1,
            copies: 0,
            sides: None,
            scaling: PrintScalingKind::AppDefault,
            pages: String::new(),
        }
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn typed_pages_are_counted_once_each_and_only_where_the_document_has_them() {
    assert_eq!(pages_named("1-3, 2, 7", 10), Some(4));
    assert_eq!(pages_named("3-90", 4), Some(2));
    for wrong in ["", "5", "0", "3-1", "one", "1-"] {
        assert_eq!(pages_named(wrong, 4), None, "{wrong}");
    }
}
