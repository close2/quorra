//! The route's choice from a stated printer answer, and the press job against the loopback IPP
//! endpoint `print_submission`'s tests stand up. No real printer is reached.

use std::time::{Duration, Instant};

use pdf_model::icc::Rendering;
use pdf_render::{Raster, RasterFormat};

use super::{PressJob, PressOutcome, Route, Sent, cups_queue};
use crate::print_submission::tests::{
    PRINT_JOB, attribute, endpoint, grant, pdf_in_colour, response,
};
use crate::print_submission::{Accepts, JobTemplate, Printer, SubmissionError};
use crate::printing::PrintedSheet;

/// A printer at an address nothing is asked of.
fn somewhere() -> Printer {
    Printer::at("ipp://127.0.0.1:9/printers/somewhere").expect("an ipp address")
}

/// A drawn page of two pixels.
fn drawn(page: usize, report: &str) -> PrintedSheet {
    PrintedSheet {
        page,
        raster: Some(Raster {
            width: 2,
            height: 1,
            format: RasterFormat::Rgba8,
            data: vec![255, 0, 0, 255, 0, 0, 255, 255],
        }),
        inked: None,
        converted: None,
        reports: vec![report.to_owned()],
        stopped: false,
    }
}

/// The job's outcome, waited for at most ten seconds.
fn over(job: &mut PressJob) -> PressOutcome {
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    loop {
        if let Some(outcome) = job.outcome_within(Duration::from_millis(50)) {
            return outcome;
        }
        assert!(Instant::now() < until, "the job ended");
    }
}

/// Only a queue that takes PDF in colour is the press's; each other answer keeps the toolkit's
/// path and says why, naming the queue.
#[test]
fn the_route_is_the_press_s_only_where_the_queue_takes_pdf_in_colour() {
    let press = Route::of("Office", somewhere(), Ok(pdf_in_colour()));
    assert_eq!(press.press().map(super::PressRoute::queue), Some("Office"));
    let raster = Accepts {
        formats: vec!["image/urf".to_owned()],
        colour: Some(true),
    };
    let grey = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(false),
    };
    let unknown = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: None,
    };
    let silent = Err(SubmissionError::Exchange("connection refused".to_owned()));
    for (answer, says) in [
        (Ok(raster), "takes no PDF"),
        (Ok(grey), "prints no colour"),
        (silent, "connection refused"),
    ] {
        match Route::of("Office", somewhere(), answer) {
            Route::Toolkit { why } => {
                assert!(why.contains("Office") && why.contains(says), "{why}");
            }
            Route::Press(_) => panic!("{says}: the press's route"),
        }
    }
    // RFC 8011 leaves `color-supported` unanswered by some printers, and Accepts::press_cmyk
    // reads silence as colour (ADR 3911).
    assert!(
        Route::of("Office", somewhere(), Ok(unknown))
            .press()
            .is_some()
    );
}

/// The route is asked of the queue itself: an answer from the endpoint that takes PDF in colour
/// is the press's route.
#[test]
fn a_queue_s_own_answer_decides_the_route() {
    let (address, served) = endpoint(1, |request| {
        let mut printer = vec![0x04];
        attribute(
            &mut printer,
            0x49,
            "document-format-supported",
            b"application/pdf",
        );
        attribute(&mut printer, 0x22, "color-supported", &[1]);
        response(request, 0x0000, &printer)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let answer = printer.accepts(grant());
    assert!(Route::of("test", printer, answer).press().is_some());
    served.join().expect("the endpoint");
}

/// A queue's name is one path segment under this machine's CUPS, every byte outside RFC 3986's
/// unreserved set percent-encoded; an empty name is no queue.
#[test]
fn a_queue_name_is_one_encoded_segment_under_local_cups() {
    let printer = cups_queue("Office Laser/2 ü").expect("a queue");
    let written = format!("{printer:?}");
    assert!(
        written.contains("ipp://localhost:631/printers/Office%20Laser%2F2%20%C3%BC"),
        "{written}"
    );
    assert!(matches!(cups_queue(""), Err(SubmissionError::Address(_))));
    match Route::ask(grant(), "") {
        Route::Toolkit { why } => assert!(why.contains("not a CUPS queue"), "{why}"),
        Route::Press(_) => panic!("an empty name is the press's route"),
    }
}

/// A press job spools each drawn page on its own thread, keeps every page's sentences, and sends the spool as one Print-Job; the printer's `job-id` ends the job.
#[test]
fn a_press_job_spools_its_pages_and_sends_one_job() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &5_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let mut job = PressJob::start(
        route.press().expect("the press's route").clone(),
        grant(),
        1.0,
        Rendering::compensating(),
        "two pixels".to_owned(),
        JobTemplate::default(),
    );
    job.add(drawn(0, "page one's report"), None);
    job.send_off();
    let outcome = over(&mut job);
    assert!(matches!(outcome.sent, Sent::Job(Some(5))), "{outcome:?}");
    assert_eq!((outcome.in_press, outcome.in_rgb), (0, 1));
    assert!(outcome.notes.contains(&"page one's report".to_owned()));
    assert_eq!(
        outcome.sentence("test"),
        "sent to test over IPP as job 5: 1 page as the screen shows them"
    );
    let received = served.join().expect("the endpoint");
    assert_eq!(received[0].operation, PRINT_JOB);
    let document = pdf_syntax::Document::open(received[0].document.clone()).expect("a PDF");
    assert_eq!(pdf_model::page::Pages::new(&document).len(), 1);
}

/// A stopped job sends nothing, and a job no page of which drew sends nothing either: the
/// address answers no one, so an attempt would have been a failure rather than either outcome.
#[test]
fn a_stopped_or_empty_job_sends_nothing() {
    let route = Route::of("nowhere", somewhere(), Ok(pdf_in_colour()));
    let press = route.press().expect("the press's route").clone();
    let start = || {
        PressJob::start(
            press.clone(),
            grant(),
            1.0,
            Rendering::compensating(),
            "nothing".to_owned(),
            JobTemplate::default(),
        )
    };
    let mut stopped = start();
    stopped.add(drawn(0, "drawn"), None);
    stopped.stop();
    let outcome = over(&mut stopped);
    assert!(matches!(outcome.sent, Sent::Stopped), "{outcome:?}");
    assert_eq!(
        outcome.sentence("nowhere"),
        "printing stopped; nothing was sent to nowhere"
    );
    let mut empty = start();
    empty.send_off();
    let outcome = over(&mut empty);
    assert!(matches!(outcome.sent, Sent::Empty), "{outcome:?}");
}

/// A window's print whose page the core does not hand over stops there and sends nothing, on
/// the reason; one whose pages all draw sends one job.
#[test]
fn a_window_s_press_print_stops_on_a_page_not_given_and_sends_when_all_drew() {
    let route = Route::of("nowhere", somewhere(), Ok(pdf_in_colour()));
    let press = route.press().expect("the press's route").clone();
    let mut print = super::PressPrint::start_job(
        press,
        grant(),
        Some(72.0),
        vec![0, 1],
        "refused".to_owned(),
        JobTemplate::default(),
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    print.start(0, None);
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    let (notes, ending) = loop {
        match print.wait(Duration::from_millis(50)) {
            super::Progress::Over { notes, ending } => break (notes, ending),
            super::Progress::Next(index) => panic!("page {index} asked after a stop"),
            super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
        }
    };
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        ending,
        format!(
            "nothing was sent to nowhere: {}",
            crate::printing::not_to_print(0)
        )
    );
}

/// ADR 9054: a confined window's press job takes each page as its marks crossed — drawn on the
/// window's side by `PrintingPage::crossed` — with the press the worker's answer named, so the
/// page is spooled in the press's colourants and the spool sent as one Print-Job, as an
/// in-process window's is.
#[test]
fn a_press_print_of_crossed_pages_spools_them_in_the_press_s_colourants_and_sends_one_job() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &7_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![0],
        "crossed".to_owned(),
        JobTemplate::default(),
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    let list = std::sync::Arc::new(pdf_render::DisplayList::new(pdf_render::Size::new(
        2.0, 1.0,
    )));
    let target = pdf_render::TargetSpec {
        width: 2,
        height: 1,
        transform: pdf_render::Transform::IDENTITY,
    };
    let crossed = crate::printing::PrintingPage::crossed(
        0,
        list,
        Some(target),
        vec!["the worker's report".to_owned()],
    );
    print.start_crossed(0, Some((crossed, Some(crate::spool::tests::press()))));
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    let (notes, ending) = loop {
        match print.wait(Duration::from_millis(50)) {
            super::Progress::Over { notes, ending } => break (notes, ending),
            super::Progress::Next(index) => panic!("page {index} asked of a one-page job"),
            super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
        }
    };
    assert!(
        notes.contains(&"the worker's report".to_owned()),
        "{notes:?}"
    );
    assert_eq!(
        ending,
        "sent to test over IPP as job 7: 1 page in the press's colourants"
    );
    let received = served.join().expect("the endpoint");
    assert_eq!(received[0].operation, PRINT_JOB);
}

/// A crossed page the worker answered no print page for stops the job on the sentence every host
/// says, and a job stopped because its source of pages went away ends on that reason, with
/// nothing sent: the address answers no one, so an attempt would have been a failure instead.
#[test]
fn a_press_print_whose_crossed_page_is_missing_or_whose_worker_is_gone_sends_nothing() {
    let route = Route::of("nowhere", somewhere(), Ok(pdf_in_colour()));
    let press = route.press().expect("the press's route").clone();
    let start = || {
        super::PressPrint::start_job(
            press.clone(),
            grant(),
            Some(72.0),
            vec![0, 1],
            "nothing".to_owned(),
            JobTemplate::default(),
        )
    };
    let ending_of = |print: &mut super::PressPrint| {
        let until = Instant::now()
            .checked_add(Duration::from_secs(10))
            .expect("ten seconds from now");
        loop {
            match print.wait(Duration::from_millis(50)) {
                super::Progress::Over { ending, .. } => break ending,
                super::Progress::Next(index) => panic!("page {index} asked after a stop"),
                super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
            }
        }
    };
    let mut missing = start();
    assert!(matches!(
        missing.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    missing.start_crossed(0, None);
    assert_eq!(
        ending_of(&mut missing),
        format!(
            "nothing was sent to nowhere: {}",
            crate::printing::not_to_print(0)
        )
    );
    let mut gone = start();
    assert!(matches!(
        gone.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    gone.stop_on("the confined viewer it asked for the page is gone".to_owned());
    assert_eq!(
        ending_of(&mut gone),
        "nothing was sent to nowhere: the confined viewer it asked for the page is gone"
    );
}
