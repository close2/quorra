//! Printing through the worker (ADR 5261), driven at the job's signals rather than through GTK's
//! operation: under `Xvfb` GTK finds no printer to run one on, so each test calls what
//! `begin-print` and `draw-page` call, on a sheet that records what was done to it.
//!
//! What these tests claim is this window's half: the grant crosses with the dialogue's answers,
//! the hold is the worker's losses decided at the reader's level, and a refused job is cancelled
//! *before* its deferred page is finished and paints nothing. That GTK then spools nothing is GTK
//! 4.18.6's source (`doc/todo/15`), which no test here can run.

use std::cell::RefCell;
use std::rc::Rc;

use viewer_host::printing::PrintLosses;

use super::panels::a_document;
use super::{a_window_confined, nothing_restricted, turn_until, with_control, written};
use crate::confined::ConfinedWindow;
use crate::confined::printing::ConfinedPrinting;
use crate::host::printing::{PrintingWindow, Spooling};

/// A sheet that records what the job did to it, in order.
#[derive(Debug, Default)]
pub(super) struct Recorded(RefCell<Vec<String>>);

impl Recorded {
    fn did(&self, what: impl Into<String>) {
        self.0.borrow_mut().push(what.into());
    }

    pub(super) fn done(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

impl Spooling for Recorded {
    fn defer(&self) {
        self.did("defer");
    }

    fn cancel(&self) {
        self.did("cancel");
    }

    fn stop_on(&self, ending: String) {
        self.did(format!("stop: {ending}"));
    }

    fn finish(&self) {
        self.did("finish");
    }

    fn paint(&self, raster: &pdf_render::Raster) -> Result<(), String> {
        self.did(format!("paint {}x{}", raster.width, raster.height));
        Ok(())
    }

    fn chosen(&self, pages: usize) -> Vec<usize> {
        (0..pages).collect()
    }

    fn of(&self) -> i32 {
        2
    }
}

/// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337 point
/// 4), as object 4 with Table 167's Print flag (`/F 4`) set, on the first of two 300-point pages.
fn a_stamp_with_no_appearance() -> Vec<u8> {
    a_document(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".to_owned(),
        ],
        None,
    )
}

/// A window on the stamped document at `level`, its job granted by Ctrl+P with the dialogue not
/// run, and the side the dialogue would ask.
pub(super) fn granted(
    label: &str,
    level: PrintLosses,
) -> (Rc<RefCell<ConfinedWindow>>, ConfinedPrinting) {
    let path = written(label, &a_stamp_with_no_appearance());
    let window = a_window_confined(
        &path,
        None,
        crate::confined::Confining {
            print_losses: level,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| {
        window.viewport.is_some() && window.at.is_some()
    });
    window.borrow_mut().print_dialogue = crate::confined::printing::Dialogue::Driven;
    with_control(&window, gtk4::gdk::Key::p);
    turn_until(&window, "was granted the job", |window| {
        window.print.as_ref().is_some_and(|job| job.pages == 2)
    });
    let side = ConfinedPrinting(Rc::downgrade(&window));
    (window, side)
}

/// **A job the worker's count refuses spools nothing** (ADR 5261): the grant brought every
/// page's `PrintSize` with it, so `request-page-setup` is answered without the pipe; `begin-print`
/// holds nothing; the first `draw-page` defers, the courier counts the stamp's loss on the
/// worker's answers, and `--print-losses=refuse` cancels the job and only then finishes the
/// deferred page — nothing painted — and the job ends on the sentence that names the loss.
#[gtk4::test]
fn a_job_the_workers_count_refuses_is_cancelled_before_its_page_is_finished() {
    let (window, side) = granted("print-refused", PrintLosses::Refuse);
    let size = side
        .print_size(1)
        .expect("the grant carried page two's size");
    assert_eq!((size.width, size.height), (300.0, 300.0));
    assert_eq!(
        side.begin(vec![0, 1]),
        None,
        "begin-print holds nothing here"
    );

    let sheet = Rc::new(Recorded::default());
    side.draw(Rc::clone(&sheet) as Rc<dyn Spooling>, 0);
    turn_until(&window, "finished the deferred page", |_| {
        sheet.done().last().is_some_and(|last| last == "finish")
    });
    assert_eq!(
        sheet.done(),
        ["defer", "cancel", "finish"],
        "a refused job is cancelled before its deferred page is finished, and paints nothing"
    );
    let refused = side.end().expect("the job ends on its refusal");
    assert!(
        refused.starts_with("nothing was printed")
            && refused.contains("--print-losses=refuse")
            && refused.contains("object 4"),
        "the refusal names the level and the stamp: {refused}"
    );
    assert!(window.borrow().print.is_none(), "the job has ended");
}

/// **A job the level lets through draws its page from the worker's marks** (ADR 5261): the count
/// passes at `--print-losses=print`, the page's marks are asked and drawn off GTK's thread at the
/// job's resolution — 300 points at 300 dots per inch is 1250 pixels — painted, and finished.
#[gtk4::test]
fn a_job_the_level_lets_through_paints_the_workers_page() {
    let (window, side) = granted("print-through", PrintLosses::Print);
    let sheet = Rc::new(Recorded::default());
    side.draw(Rc::clone(&sheet) as Rc<dyn Spooling>, 1);
    turn_until(&window, "finished the printed page", |_| {
        sheet.done().last().is_some_and(|last| last == "finish")
    });
    assert_eq!(sheet.done(), ["defer", "paint 1250x1250", "finish"]);
    assert_eq!(side.end(), None, "a job that printed ends on no refusal");
}

/// The press's route the dialogue would hand on for both pages of the stamped document, to a
/// queue at an address nothing answers, so no job can be sent anywhere.
fn chosen_for_nowhere() -> crate::host::printing::PressChosen {
    let printer = viewer_host::print_submission::Printer::at("ipp://127.0.0.1:9/printers/nowhere")
        .expect("an ipp address");
    let accepts = viewer_host::print_submission::Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(true),
        ..viewer_host::print_submission::Accepts::default()
    };
    let route = viewer_host::print_route::Route::of("nowhere", printer, Ok(accepts));
    crate::host::printing::PressChosen {
        route: route.press().expect("a queue taking PDF in colour").clone(),
        pages: vec![Some(0), Some(1)],
        dpi: Some(72.0),
        template: viewer_host::print_submission::JobTemplate::default(),
    }
}

/// **The press's route in the confined window** (ADR 9054): the grant `Event::Printing` carried
/// is what the dialogue offers it under, the job's hold is the worker's count — asked here since
/// GTK's operation stopped before the first `draw-page` — and each page's marks cross, are drawn
/// and spooled on this side and submitted under that grant. The queue's address answers nobody,
/// so the job ends on the failure, said out loud, as the in-process window's would.
#[gtk4::test]
fn the_press_route_spools_the_workers_pages_here_and_says_what_the_printer_did() {
    let (window, side) = granted("press-through", PrintLosses::Print);
    assert!(side.press_grant().is_some(), "the grant offers the route");
    side.press(chosen_for_nowhere());
    turn_until(&window, "ended the press's job", |window| {
        window.print.is_none()
    });
    let said = window.borrow().said.clone().unwrap_or_default();
    assert!(
        said.starts_with("nothing printed on nowhere: "),
        "the job reached the printer's address and says what became of it: {said}"
    );
}

/// A press job the worker's count refuses sends nothing and ends on the sentence that names the
/// loss, with no GTK operation left to finish.
#[gtk4::test]
fn a_press_job_the_workers_count_refuses_sends_nothing_and_says_why() {
    let (window, side) = granted("press-refused", PrintLosses::Refuse);
    side.press(chosen_for_nowhere());
    turn_until(&window, "ended the refused job", |window| {
        window.print.is_none()
    });
    let said = window.borrow().said.clone().unwrap_or_default();
    assert!(
        said.starts_with("nothing was printed")
            && said.contains("set to refuse such a job")
            && said.contains("object 4"),
        "the refusal names the level and the stamp: {said}"
    );
}
