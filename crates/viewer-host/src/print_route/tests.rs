//! The route's choice from a stated printer answer, and the press job against the loopback IPP
//! endpoint `print_submission`'s tests stand up. No real printer is reached.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use pdf_model::icc::Rendering;
use pdf_render::{Raster, RasterFormat};

use super::{PressJob, PressOutcome, Route, Sent, cups_queue};
use crate::print_submission::tests::{
    CANCEL_JOB, PRINT_JOB, attribute, endpoint, grant, pdf_in_colour, response,
};
use crate::print_submission::{Accepts, JobTemplate, Printer, Sides, SubmissionError};
use crate::printing::PrintedSheet;

/// A printer at an address nothing is asked of.
fn somewhere() -> Printer {
    Printer::at("ipp://127.0.0.1:9/printers/somewhere").expect("an ipp address")
}

/// A page of two pixels converted into its press on its own thread, as a page that carries §10.5's
/// transfer functions is (ADR 9206): neither a raster nor a page drawn in the press.
fn converted(page: usize) -> PrintedSheet {
    PrintedSheet {
        page,
        raster: None,
        inked: None,
        converted: Some(render_cpu::PressRaster {
            width: 2,
            height: 1,
            cmyk: vec![0, 255, 255, 0, 255, 255, 0, 0],
        }),
        reports: Vec::new(),
        stopped: false,
    }
}

/// `print` driven until it is over, waited for at most ten seconds: its notes and its last word.
fn ended(print: &mut super::PressPrint) -> (Vec<String>, String) {
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    loop {
        match print.wait(Duration::from_millis(50)) {
            super::Progress::Over { notes, ending } => return (notes, ending),
            super::Progress::Next(index) => panic!("page {index} asked of a job with none to come"),
            super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
        }
    }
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
        ..Accepts::default()
    };
    let grey = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(false),
        ..Accepts::default()
    };
    let unknown = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: None,
        ..Accepts::default()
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
    assert!(
        matches!(&outcome.sent, Sent::Job(taken) if taken.id == Some(5)),
        "{outcome:?}"
    );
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
        vec![Some(0), Some(1)],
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

/// ISO 32000-2 §10.5's functions are applied "after performing any needed conversions between
/// colour spaces", so a page that carries them reaches the job converted and in no other form
/// (ADR 9206). It drew, so it is spooled and the job sent, beside pages drawn in the other two
/// (ADR 9677).
#[test]
fn a_page_converted_on_its_own_thread_is_a_page_that_drew() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &9_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![Some(0), Some(1)],
        "converted".to_owned(),
        JobTemplate::default(),
    );
    for (page, sheet) in [converted(0), drawn(1, "drawn")].into_iter().enumerate() {
        match print.wait(Duration::ZERO) {
            super::Progress::Next(index) => assert_eq!(index, page),
            other => panic!("page {page} was not asked: {other:?}"),
        }
        print.drawn(sheet, Some(crate::spool::tests::press()));
    }
    let (_, ending) = ended(&mut print);
    assert_eq!(
        ending,
        "sent to test over IPP as job 9: 2 pages in the press's colourants"
    );
    assert_eq!(served.join().expect("the endpoint")[0].operation, PRINT_JOB);
}

/// A job of three pages on both sides, last leaf first, reaches the printer as page 3, its blank
/// back, page 1 and page 2: the blank side is a page of the spool, no page the window is asked to
/// draw, and none of those the job counts (ADR 9864).
#[test]
fn a_side_left_blank_is_in_the_spool_and_is_not_drawn() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &9_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![Some(2), None, Some(0), Some(1)],
        "three pages".to_owned(),
        JobTemplate::default(),
    );
    assert_eq!(print.of(), 3);
    let mut asked = Vec::new();
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    let ending = loop {
        match print.wait(Duration::from_millis(50)) {
            super::Progress::Next(index) => {
                asked.push(index);
                print.drawn(drawn(index, "drawn"), None);
            }
            super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
            super::Progress::Over { ending, .. } => break ending,
        }
    };
    assert_eq!(asked, [2, 0, 1]);
    assert_eq!(
        ending,
        "sent to test over IPP as job 9: 3 pages as the screen shows them"
    );
    let received = served.join().expect("the endpoint");
    let document = pdf_syntax::Document::open(received[0].document.clone()).expect("a PDF");
    let pages = pdf_model::page::Pages::new(&document);
    let marked: Vec<bool> = (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page").dict;
            page.get("Contents").is_some()
        })
        .collect();
    assert_eq!(marked, [true, false, true, true]);
}

/// A page is drawn only while the spool is close behind (ADR 9678): with the job's thread held at
/// its first page, the window is asked for a second and then told to wait, however often it looks,
/// and the job holds those two; let go, it draws the rest and never holds a third. The count is of
/// the pages held, not of time, so a loaded machine decides nothing here. The address answers
/// nobody, so the job ends on that.
#[test]
fn a_page_is_drawn_only_while_the_spool_is_close_behind() {
    const PAGES: usize = 10;
    let gate = Arc::new(Mutex::new(()));
    let shut = gate.lock().expect("a gate nothing has broken");
    let route = Route::of("nowhere", somewhere(), Ok(pdf_in_colour()));
    let mut press = route.press().expect("the press's route").clone();
    press.gate = Some(Arc::clone(&gate));
    let mut print = super::PressPrint::start_job(
        press,
        grant(),
        Some(72.0),
        (0..PAGES).map(Some).collect(),
        "ten pages".to_owned(),
        JobTemplate::default(),
    );
    let mut asked = Vec::new();
    for _ in 0..PAGES {
        match print.wait(Duration::ZERO) {
            super::Progress::Next(index) => {
                asked.push(index);
                print.drawn(drawn(index, "drawn"), None);
            }
            super::Progress::Waiting => {}
            over @ super::Progress::Over { .. } => panic!("over with its thread held: {over:?}"),
        }
    }
    assert_eq!(
        asked,
        [0, 1],
        "pages drawn while the first is being spooled"
    );
    assert_eq!(print.job.held(), 2);
    drop(shut);
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    let ending = loop {
        match print.wait(Duration::from_millis(50)) {
            super::Progress::Next(index) => {
                asked.push(index);
                print.drawn(drawn(index, "drawn"), None);
                assert!(print.job.held() <= 2, "{} pages held", print.job.held());
            }
            super::Progress::Waiting => assert!(Instant::now() < until, "the job ended"),
            super::Progress::Over { ending, .. } => break ending,
        }
    };
    assert_eq!(asked, (0..PAGES).collect::<Vec<_>>());
    assert!(
        ending.starts_with("nothing printed on nowhere: "),
        "{ending}"
    );
}

/// A page that drew and cannot be spooled ends the job there, with nothing sent and its reason the
/// last word, as a page that does not draw does (ADRs 8269, 9677): the two after it are not asked
/// for, and the address answers no one, so an attempt would have been a failure instead.
#[test]
fn a_page_the_spool_cannot_take_ends_the_job_with_nothing_sent() {
    let route = Route::of("nowhere", somewhere(), Ok(pdf_in_colour()));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![Some(0), Some(1), Some(2)],
        "short".to_owned(),
        JobTemplate::default(),
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    let mut short = drawn(0, "drawn");
    if let Some(raster) = short.raster.as_mut() {
        raster.data.truncate(4);
    }
    print.drawn(short, None);
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    while !print.job.ended() {
        assert!(Instant::now() < until, "the job's thread ended");
        std::thread::sleep(Duration::from_millis(5));
    }
    let (notes, ending) = ended(&mut print);
    assert!(
        ending.starts_with("nothing was sent to nowhere: page 1 did not print: "),
        "{ending}"
    );
    assert_eq!(notes.len(), 2, "{notes:?}");
}

/// A job of one page, drawn and handed over, on the queue at `address`.
fn one_page_to(address: &str, template: JobTemplate) -> super::PressPrint {
    let printer = Printer::at(address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![Some(0)],
        "one page".to_owned(),
        template,
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    // What `PressPrint::start` does of a page's answer, with the draw already over.
    print.asked = None;
    print.drawn(drawn(0, "drawn"), None);
    print
}

/// The reader stops a job whose submission is under way: the queue takes it, so it is asked to
/// cancel it by the number it gave, and the last word is of that job rather than that nothing was
/// sent (ADR 9681). The queue answers the submission only once the stop has been pressed, and
/// says it has the submission before, so the stop falls inside it whatever the machine is doing.
#[test]
fn a_stop_during_the_submission_cancels_the_job_the_printer_took() {
    for (answered, says) in [
        (0x0000_u16, "it has cancelled it"),
        (0x0404, "it prints unless it is cancelled there"),
    ] {
        let (arrived, arriving) = mpsc::channel();
        let (press_stop, pressed) = mpsc::channel::<()>();
        let (address, served) = endpoint(2, move |request| {
            if u16::from_be_bytes([request[2], request[3]]) == PRINT_JOB {
                arrived.send(()).expect("the test is waiting");
                pressed.recv().expect("the stop was pressed");
                let mut job = vec![0x02];
                attribute(&mut job, 0x21, "job-id", &12_i32.to_be_bytes());
                response(request, 0x0000, &job)
            } else {
                response(request, answered, &[])
            }
        });
        let mut print = one_page_to(&address, JobTemplate::default());
        assert!(matches!(
            print.wait(Duration::ZERO),
            super::Progress::Waiting
        ));
        arriving
            .recv_timeout(Duration::from_secs(10))
            .expect("the submission reached the queue");
        print.stop();
        press_stop.send(()).expect("the queue is waiting");
        let (_, ending) = ended(&mut print);
        assert!(
            ending.starts_with("the stop came after test had taken the job as job 12"),
            "{ending}"
        );
        assert!(ending.contains(says), "{ending}");
        let received = served.join().expect("the endpoint");
        assert_eq!(received[1].operation, CANCEL_JOB);
        assert_eq!(
            received[1]
                .attributes
                .iter()
                .find(|(name, _)| name == "job-id")
                .map(|(_, value)| value.as_slice()),
            Some(12_i32.to_be_bytes().as_slice())
        );
    }
}

/// A window that lets go of a job the queue is already taking has not asked for it to be cancelled,
/// and has nobody left to tell: the job is left to print, and one exchange is all there is
/// (ADR 9681).
#[test]
fn a_job_let_go_of_during_its_submission_is_left_to_print() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &15_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(pdf_in_colour()));
    let sending = super::Sending {
        route: route.press().expect("the press's route").clone(),
        grant: grant(),
        title: "let go".to_owned(),
        template: JobTemplate::default(),
        // What `PressJob`'s `Drop` raises, and `PressJob::stop` raises with the other.
        stop: Arc::new(true.into()),
        recall: Arc::default(),
    };
    let sent = sending.submitted(b"%PDF-1.7".to_vec(), None);
    assert!(
        matches!(&sent, Sent::Job(taken) if taken.id == Some(15)),
        "{sent:?}"
    );
    served.join().expect("the endpoint");
}

/// A stop ends an upload the printer has stopped taking: the printer is left with a request that has
/// no end, which RFC 9112 section 8 makes an incomplete one, and nothing was sent (ADR 9868).
///
/// The printer reads the start of the request and no more until the job has ended, and the job is
/// longer than what the connection holds, so nothing but the stop can end it within the minutes the
/// upload is waited for.
#[test]
fn a_stop_ends_an_upload_that_stands_still() {
    use std::io::Read as _;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("bound").port();
    let (arrived, arriving) = mpsc::channel();
    let (ended, over) = mpsc::channel::<()>();
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a connection");
        let mut request = vec![0; 1024];
        stream.read_exact(&mut request).expect("the request begins");
        arrived.send(()).expect("the test is waiting");
        over.recv().expect("the job ended");
        // The client went away in the middle, which may reach this end as an error.
        let _ = stream.read_to_end(&mut request);
        request
    });
    let route = Route::of(
        "test",
        Printer::at(&format!("ipp://127.0.0.1:{port}/printers/test")).expect("an ipp address"),
        Ok(pdf_in_colour()),
    );
    let recall = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sending = super::Sending {
        route: route.press().expect("the press's route").clone(),
        grant: grant(),
        title: "long".to_owned(),
        template: JobTemplate::default(),
        stop: Arc::default(),
        recall: Arc::clone(&recall),
    };
    let sent = std::thread::spawn(move || {
        sending.submitted(crate::print_submission::tests::past_the_buffers(), None)
    });
    arriving.recv().expect("the upload reached the printer");
    recall.store(true, std::sync::atomic::Ordering::Relaxed);
    let sent = sent.join().expect("the job's thread");
    assert!(matches!(sent, Sent::Stopped), "{sent:?}");
    ended.send(()).expect("the printer is waiting");
    let request = served.join().expect("the endpoint");
    assert!(!request.ends_with(b"0\r\n\r\n"), "the request was finished");
}

/// A stop pressed once the queue has answered, and before the window has read that answer, is too
/// late to stop anything, and the last word says so by the job's number.
#[test]
fn a_stop_after_the_printer_answered_says_the_job_is_there() {
    let (address, served) = endpoint(1, |request| {
        let mut job = vec![0x02];
        attribute(&mut job, 0x21, "job-id", &13_i32.to_be_bytes());
        response(request, 0x0000, &job)
    });
    let mut print = one_page_to(&address, JobTemplate::default());
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Waiting
    ));
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    while !print.job.ended() {
        assert!(Instant::now() < until, "the printer answered");
        std::thread::sleep(Duration::from_millis(5));
    }
    print.stop();
    let (_, ending) = ended(&mut print);
    assert_eq!(
        ending,
        "the stop came after test had taken the job as job 13; it prints unless it is cancelled \
         there"
    );
    served.join().expect("the endpoint");
}

/// A confined worker that goes away once every page has crossed takes nothing the job still needs,
/// so the job is sent; one that goes away before that ends it.
#[test]
fn a_worker_lost_after_the_last_page_does_not_stop_the_job() {
    let (address, served) = endpoint(1, |request| response(request, 0x0000, &[]));
    let mut print = one_page_to(&address, JobTemplate::default());
    print.stop_on("the confined viewer is gone".to_owned());
    let (_, ending) = ended(&mut print);
    assert_eq!(
        ending,
        "sent to test over IPP: 1 page as the screen shows them"
    );
    served.join().expect("the endpoint");
}

/// What the printer says it did not do as asked is in the job's last word (RFC 8011 appendix
/// B.1.2.2, ADR 9682).
#[test]
fn a_job_the_printer_changed_is_not_said_to_be_whole() {
    let (address, served) = endpoint(1, |request| {
        let mut groups = vec![0x05];
        attribute(&mut groups, 0x44, "sides", b"two-sided-long-edge");
        groups.push(0x02);
        attribute(&mut groups, 0x21, "job-id", &14_i32.to_be_bytes());
        response(request, 0x0001, &groups)
    });
    let mut print = one_page_to(
        &address,
        JobTemplate {
            sides: Some(Sides::TwoSidedLongEdge),
            ..JobTemplate::default()
        },
    );
    let (_, ending) = ended(&mut print);
    assert_eq!(
        ending,
        "sent to test over IPP as job 14: 1 page as the screen shows them; the printer says it \
         ignored or changed what it was asked for: the sides of the sheet to print on"
    );
    served.join().expect("the endpoint");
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
        vec![Some(0)],
        "crossed".to_owned(),
        JobTemplate::default(),
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    let list = Arc::new(pdf_render::DisplayList::new(pdf_render::Size::new(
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
            vec![Some(0), Some(1)],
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

/// A job no dialogue settled the paper of asks for its pages' own, at their own size; one whose
/// pages are of two sizes, or whose size the printer has not got, asks for none and says so
/// (ADR 9680).
#[test]
fn a_job_with_no_dialogue_asks_for_its_pages_own_paper() {
    let a4 = (595.28_f32, 841.89_f32);
    let a3 = (841.89_f32, 1190.55_f32);
    let mut lists_a4 = pdf_in_colour();
    lists_a4.paper.sizes = vec![paper_named(21_000, 29_700)];
    for (accepts, sizes, asked, note) in [
        (pdf_in_colour(), vec![a3, a3], Some((29_700, 42_000)), None),
        (pdf_in_colour(), vec![a4, a3], None, Some("several sizes")),
        (
            lists_a4.clone(),
            vec![a3],
            None,
            Some("does not list paper"),
        ),
        (lists_a4, vec![a4], Some((21_000, 29_700)), None),
    ] {
        let printer = somewhere();
        let route = Route::of("test", printer, Ok(accepts));
        let sending = super::Sending {
            route: route.press().expect("the press's route").clone(),
            grant: grant(),
            title: "paper".to_owned(),
            template: JobTemplate::default(),
            stop: Arc::default(),
            recall: Arc::default(),
        };
        let (paper, said) = sending.paper(&sizes);
        assert_eq!(
            paper
                .and_then(|paper| paper.size)
                .map(|size| (size.x, size.y)),
            asked
        );
        match note {
            Some(note) => assert!(
                said.as_ref().is_some_and(|said| said.contains(note)),
                "{said:?}"
            ),
            None => assert_eq!(said, None),
        }
    }
}

/// The question put before a job and the job itself decide its paper by one function, so the
/// sentence a person said yes to is the one the job ends with. A printer that always scales is said
/// to scale, is asked for the pages' own paper, on which a page keeps its size best, and is not told
/// to leave a page's size alone, which it said it cannot do (ADR 9865).
#[test]
fn the_question_before_a_job_names_what_the_job_then_asks() {
    const SCALES: &str = "test scales every page to its paper: it is asked for paper of the pages' \
                          own size, on which a page may still print a little smaller than it is";
    let a4 = (595.28_f32, 841.89_f32);
    let a3 = (841.89_f32, 1190.55_f32);
    let mut lists_a4 = pdf_in_colour();
    lists_a4.paper.sizes = vec![paper_named(21_000, 29_700)];
    let mut scales = pdf_in_colour();
    scales.paper.scalings = vec!["auto".to_owned(), "fit".to_owned()];
    let cut = "each page prints at its own size on the paper the printer is set to, and what does \
               not fit it is cut";
    let resized = "this printer scales every page to the paper it is set to, so a page may print \
                  larger or smaller than it is";
    let several = "no paper is asked of test: its pages are of several sizes, and the press's route \
                   asks for one paper a job";
    let unlisted = "no paper is asked of test: this printer does not list paper of the size the job \
                    needs";
    for (accepts, sizes, paper, says) in [
        (pdf_in_colour(), vec![a4, a4], true, ""),
        (
            pdf_in_colour(),
            vec![a4, a3],
            false,
            format!("{several}; {cut}").as_str(),
        ),
        (
            lists_a4,
            vec![a3],
            false,
            format!("{unlisted}; {cut}").as_str(),
        ),
        (scales.clone(), vec![a4], true, SCALES),
        (
            scales.clone(),
            vec![a4, a3],
            false,
            format!("{several}; {resized}").as_str(),
        ),
    ] {
        let route = Route::of("test", somewhere(), Ok(accepts));
        let press = route.press().expect("the press's route").clone();
        let asked = press.pages_paper(
            sizes
                .iter()
                .map(|&(width, height)| pdf_render::Size::new(width, height)),
        );
        let sending = |paper| super::Sending {
            route: press.clone(),
            grant: grant(),
            title: "paper".to_owned(),
            template: JobTemplate {
                paper,
                ..JobTemplate::default()
            },
            stop: Arc::default(),
            recall: Arc::default(),
        };
        // Of a window that did not ask before the job, and of one that did.
        for sending in [sending(None), sending(asked.paper.clone())] {
            assert_eq!(
                sending.paper(&sizes),
                (asked.paper.clone(), asked.owed.clone())
            );
        }
        let owed = asked.owed.as_deref().unwrap_or_default();
        assert_eq!((asked.paper.is_some(), owed), (paper, says));
    }

    let (sender, received) = mpsc::channel();
    let (address, served) = endpoint(1, move |request| {
        sender.send(request.to_vec()).expect("the test is waiting");
        response(request, 0x0000, &[])
    });
    let printer = Printer::at(&address).expect("an ipp address");
    let route = Route::of("test", printer, Ok(scales));
    let mut print = super::PressPrint::start_job(
        route.press().expect("the press's route").clone(),
        grant(),
        Some(72.0),
        vec![Some(0)],
        "scaled".to_owned(),
        JobTemplate::default(),
    );
    assert!(matches!(
        print.wait(Duration::ZERO),
        super::Progress::Next(0)
    ));
    print.drawn(drawn(0, "drawn"), None);
    let (notes, _) = ended(&mut print);
    served.join().expect("the endpoint");
    assert!(notes.contains(&SCALES.to_owned()), "{notes:?}");
    let request = received.recv().expect("the submission");
    let holds = |part: &[u8]| request.windows(part.len()).any(|window| window == part);
    assert!(holds(b"media-col"), "the pages' own paper is asked for");
    assert!(!holds(b"print-scaling"), "nothing it said it cannot do");
}

/// A page on its side is turned upright in the spool the printer is sent, whose paper is asked for
/// upright, so that a printer told not to scale it has nothing to cut and nothing to decide
/// (ADR 9680). `a_page_across_its_paper_is_turned_onto_it` reads the turn itself back.
#[test]
fn a_landscape_page_reaches_the_printer_turned_to_its_paper() {
    let (sender, received) = mpsc::channel();
    let (address, served) = endpoint(1, move |request| {
        sender.send(request.to_vec()).expect("the test is waiting");
        response(request, 0x0000, &[])
    });
    let mut print = one_page_to(&address, JobTemplate::default());
    // `drawn` is two pixels by one, at the job's own scale.
    let sheet = |pixels: f32| pixels / print.scale();
    let paper = crate::print_submission::MediaSize::of_points(sheet(2.0), sheet(1.0))
        .expect("a page with an extent");
    assert!(paper.x < paper.y, "paper is asked for upright: {paper:?}");
    ended(&mut print);
    served.join().expect("the endpoint");
    let request = received.recv().expect("the submission");
    let holds = |part: &[u8]| request.windows(part.len()).any(|window| window == part);
    assert!(holds(b"] /Rotate 270 "), "the page is turned upright");
    for side in [paper.x, paper.y] {
        // RFC 8010 section 3.1.7: a member's value is an integer of four octets with no name.
        let mut member = vec![0x21, 0, 0, 0, 4];
        member.extend(side.to_be_bytes());
        assert!(holds(&member), "{side} hundredths of a millimetre");
    }
}

/// An entry of `media-size-supported` for one named paper.
fn paper_named(x: i32, y: i32) -> crate::print_submission::ListedSize {
    crate::print_submission::ListedSize {
        x: (x, x),
        y: (y, y),
    }
}

/// What a dialogue chose is asked for where the printer lists it, and every choice this route
/// cannot carry has its own reason, on which the window hands the job to its toolkit (ADR 9680).
#[test]
fn a_paper_or_a_tray_the_route_cannot_carry_is_refused_by_name() {
    use super::{Paper, Unpapered};
    let mut accepts = pdf_in_colour();
    accepts.paper.sizes = vec![paper_named(21_000, 29_700), paper_named(29_700, 42_000)];
    accepts.paper.sources = vec!["auto".to_owned(), "tray-1".to_owned()];
    accepts.paper.scalings = vec!["auto".to_owned(), "none".to_owned()];
    let route = Route::of("test", somewhere(), Ok(accepts.clone()));
    let press = route.press().expect("the press's route");
    let points = |width: f32, height: f32| pdf_render::Size { width, height };
    let a4 = points(595.28, 841.89);
    let a4_landscape = points(841.89, 595.28);
    let a3 = points(841.89, 1190.55);
    let a5 = points(419.53, 595.28);
    let on_a4 = Paper::Chosen {
        width: 595.28,
        height: 841.89,
    };
    let taken = press
        .paper(on_a4, Some("Tray1"), [a4, a4_landscape, a5])
        .expect("pages that lie on the paper chosen");
    assert_eq!(taken.source.as_deref(), Some("tray-1"));
    assert_eq!(
        taken.size.map(|size| (size.x, size.y)),
        Some((21_000, 29_700))
    );
    assert_eq!(
        press.paper(on_a4, Some("auto"), [a4]).expect("A4").source,
        None
    );
    assert_eq!(press.paper(on_a4, None, [a4, a3]), Err(Unpapered::Cut));
    assert_eq!(
        press.paper(on_a4, Some("Envelope"), [a4]),
        Err(Unpapered::Tray)
    );
    assert_eq!(
        press
            .paper(Paper::PageSize, None, [a3, a3])
            .expect("one size, listed")
            .size
            .map(|size| (size.x, size.y)),
        Some((29_700, 42_000))
    );
    assert_eq!(
        press.paper(Paper::PageSize, None, [a4, a3]),
        Err(Unpapered::SeveralSizes)
    );
    assert_eq!(
        press.paper(Paper::PageSize, None, [a5]),
        Err(Unpapered::Unlisted)
    );
    accepts.paper.scalings = vec!["auto".to_owned(), "fit".to_owned()];
    let scales = Route::of("test", somewhere(), Ok(accepts));
    assert_eq!(
        scales
            .press()
            .expect("the press's route")
            .paper(on_a4, None, [a4]),
        Err(Unpapered::Scaled)
    );
}
