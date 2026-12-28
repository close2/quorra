//! The panel against the loopback IPP endpoint `print_submission`'s tests stand up, standing in
//! for CUPS at its root and at one queue. No real printer is reached and no job is sent.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pdf_model::viewer_preferences::{Duplex, ViewerPreferences};

use super::{Enter, Escape, LineLook, Look, NOT_SENT, Panel, PanelJob};
use crate::print_submission::tests::{
    CUPS_GET_PRINTERS, GET_PRINTER_ATTRIBUTES, attribute, endpoint_at, grant, response,
};
use crate::print_submission::{JobTemplate, Sides};
use crate::printing::{Defaults, Held};

/// A US Letter page, in points.
const LETTER: pdf_render::Size = pdf_render::Size {
    width: 612.0,
    height: 792.0,
};

/// A job of two pages with nothing stated.
fn job() -> PanelJob {
    PanelJob::of(&Defaults::of(&ViewerPreferences::default()), 2, "a job")
}

/// CUPS-Get-Printers' answer: one `printer-attributes-tag` group per queue (RFC 8010 section
/// 3.5.1's 0x04), each with its `printer-name` (nameWithoutLanguage, 0x42) and, where given, its
/// `printer-info` (textWithoutLanguage, 0x41).
fn listing(request: &[u8], queues: &[(&str, Option<&str>)]) -> Vec<u8> {
    let mut groups = Vec::new();
    for (name, info) in queues {
        groups.push(0x04);
        attribute(&mut groups, 0x42, "printer-name", name.as_bytes());
        if let Some(info) = info {
            attribute(&mut groups, 0x41, "printer-info", info.as_bytes());
        }
    }
    response(request, 0x0000, &groups)
}

/// Get-Printer-Attributes' answer for a queue that takes `format`, in colour.
fn takes(request: &[u8], format: &str) -> Vec<u8> {
    let mut printer = vec![0x04];
    attribute(
        &mut printer,
        0x49,
        "document-format-supported",
        format.as_bytes(),
    );
    attribute(&mut printer, 0x22, "color-supported", &[1]);
    response(request, 0x0000, &printer)
}

/// The panel on the endpoint at `address` (its queue's address, as `endpoint_at` gives it), with
/// a wake that counts.
fn open(address: &str, wakes: &Arc<AtomicUsize>) -> Panel {
    let root = address
        .strip_suffix("printers/test")
        .expect("the endpoint's queue address");
    let counting = Arc::clone(wakes);
    Panel::open_at(
        grant(),
        job(),
        root,
        &format!("{root}printers/"),
        Arc::new(move || {
            counting.fetch_add(1, Ordering::Relaxed);
        }),
    )
    .expect("a loopback address")
}

/// Looks until an answer has arrived, for at most ten seconds.
fn answered(panel: &mut Panel) -> Look {
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("ten seconds from now");
    loop {
        match panel.look() {
            Look::Same => {}
            other => return other,
        }
        assert!(Instant::now() < until, "an answer arrived");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The queues are asked of the print system's root by CUPS-Get-Printers, for their names and
/// descriptions alone; each is offered under its name with its description, the first chosen, and
/// the thread wakes the window once its answer is in.
#[test]
fn the_queues_are_listed_by_name_with_their_descriptions() {
    let (address, served) = endpoint_at(vec!["/"], |request| {
        listing(
            request,
            &[
                ("Office", Some("Second floor")),
                ("Proof", None),
                ("Same", Some("Same")),
            ],
        )
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    let names: Vec<&str> = panel
        .queues()
        .iter()
        .map(|queue| queue.name.as_str())
        .collect();
    assert_eq!(names, ["Office", "Proof", "Same"]);
    assert_eq!(panel.chosen(), Some("Office"));
    let lines = panel.lines();
    let chosen: Vec<&str> = lines
        .iter()
        .filter(|line| line.look == LineLook::Chosen)
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(chosen, ["Office — Second floor"]);
    // A description that only repeats the name is not shown twice.
    assert!(lines.iter().any(|line| line.text == "Same"), "{lines:?}");
    assert!(panel.move_by(1));
    assert_eq!(panel.chosen(), Some("Proof"));
    assert!(panel.move_by(5));
    assert_eq!(panel.chosen(), Some("Same"));
    assert!(!panel.move_by(1), "the choice stops at the last queue");
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    let received = served.join().expect("the endpoint");
    let asked = received.first().expect("one request");
    assert_eq!(asked.operation, CUPS_GET_PRINTERS);
    let values: Vec<&[u8]> = asked
        .attributes
        .iter()
        .skip_while(|(name, _)| name != "requested-attributes")
        .take(2)
        .map(|(_, value)| value.as_slice())
        .collect();
    assert_eq!(
        values,
        [b"printer-name".as_slice(), b"printer-info".as_slice()]
    );
    assert!(
        !asked
            .attributes
            .iter()
            .any(|(name, _)| name == "printer-uri"),
        "CUPS-Get-Printers names no printer"
    );
}

/// CUPS answers a system with no queue `client-error-not-found` (0x0406): the panel says there is
/// nothing to print to and offers nothing to choose.
#[test]
fn a_system_with_no_queue_is_said_and_offers_nothing() {
    let (address, served) = endpoint_at(vec!["/"], |request| response(request, 0x0406, &[]));
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    assert_eq!(panel.queues(), []);
    assert!(
        panel
            .said()
            .is_some_and(|said| said.contains("has no queue")),
        "{:?}",
        panel.said()
    );
    assert!(matches!(panel.enter(), Enter::Nothing));
    assert_eq!(panel.escape(), Escape::Close);
    served.join().expect("the endpoint");
}

/// The chosen queue is asked what it takes at its own address; one that takes PDF in colour is
/// the press's, and the job starts where the reader's level lets it print — after which Escape
/// stops the job rather than closing the card.
#[test]
fn a_queue_that_takes_pdf_in_colour_is_the_press_s_and_its_job_starts() {
    let (address, served) = endpoint_at(vec!["/", "/printers/test"], |request| {
        if u16::from_be_bytes([request[2], request[3]]) == CUPS_GET_PRINTERS {
            listing(request, &[("test", None)])
        } else {
            takes(request, "application/pdf")
        }
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    assert!(matches!(panel.enter(), Enter::Asked));
    let Look::Press(route) = answered(&mut panel) else {
        panic!("the press's route: {:?}", panel.said());
    };
    assert_eq!(route.queue(), "test");
    // Pages nobody has answered for yet: the job is neither sent nor refused, and the next look hands
    // the route out again, so that the window asks once more (ADR 10459).
    assert!(panel.uncounted(route), "the wait is said");
    assert!(panel.is_uncounted() && !panel.printing());
    let Look::Press(route) = panel.look() else {
        panic!("the job still waits for its count");
    };
    assert!(!panel.uncounted(route), "and said once");
    let Look::Press(route) = panel.look() else {
        panic!("the job still waits for its count");
    };
    let route = panel
        .held(route, Held::Print { said: None }, [LETTER, LETTER])
        .expect("the level lets it print");
    assert_eq!(route.queue(), "test");
    assert!(panel.printing());
    panel.drawing(0, 2);
    assert!(
        panel
            .lines()
            .iter()
            .any(|line| line.text.ends_with("page 1 of 2")),
        "{:?}",
        panel.lines()
    );
    assert_eq!(panel.escape(), Escape::StopJob);
    assert!(
        panel.printing(),
        "the job ends when the window has stopped it"
    );
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
    let received = served.join().expect("the endpoint");
    assert_eq!(
        received
            .iter()
            .map(|asked| asked.operation)
            .collect::<Vec<_>>(),
        [CUPS_GET_PRINTERS, GET_PRINTER_ATTRIBUTES]
    );
}

/// A queue that takes no PDF is not the press's: the reason names it, this window says it sends
/// nothing, and the list stands for another choice. Where the reader's level asks about the
/// marks a job leaves out, the question is put on the card and *do not print* is said.
#[test]
fn a_queue_that_is_not_the_press_s_is_said_and_a_declined_job_is_said() {
    let (address, served) = endpoint_at(vec!["/", "/printers/test", "/printers/test"], {
        let asked = AtomicUsize::new(0);
        move |request| {
            if u16::from_be_bytes([request[2], request[3]]) == CUPS_GET_PRINTERS {
                listing(request, &[("test", None)])
            } else if asked.fetch_add(1, Ordering::Relaxed) == 0 {
                takes(request, "image/urf")
            } else {
                takes(request, "application/pdf")
            }
        }
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    assert!(matches!(panel.enter(), Enter::Asked));
    assert!(matches!(answered(&mut panel), Look::Changed));
    let said = panel.said().expect("the reason").to_owned();
    assert!(said.starts_with("test takes no PDF"), "{said}");
    assert!(said.ends_with(NOT_SENT), "{said}");
    assert!(!panel.printing());
    assert!(matches!(panel.enter(), Enter::Asked));
    let Look::Press(route) = answered(&mut panel) else {
        panic!("the press's route: {:?}", panel.said());
    };
    let question = crate::Question {
        reasons: "this job leaves out 2 marks".to_owned(),
        choice: "your level asks".to_owned(),
    };
    assert!(
        panel
            .held(
                route,
                Held::Ask {
                    question,
                    each: format!(
                        "Each of them:\npage 1: a mark (object 4)\npage 2: {}",
                        "a word ".repeat(200)
                    ),
                    declined: "nothing was printed".to_owned(),
                },
                [LETTER],
            )
            .is_none()
    );
    assert!(
        panel
            .lines()
            .iter()
            .any(|line| line.text == "this job leaves out 2 marks")
    );
    // Every mark is on the card, by scrolling, in lines a low window can show; the paper's notice comes
    // first and the answers stay (findings 3423-C03 and C07).
    let scrolled = |panel: &Panel| -> Vec<String> {
        let lines = panel.lines();
        let shown = lines.iter().filter(|line| line.look == LineLook::Scrolled);
        shown.map(|line| line.text.clone()).collect()
    };
    let whole = scrolled(&panel);
    assert_eq!(
        whole[..4],
        [
            "this job leaves out 2 marks",
            crate::restriction::EACH_BELOW,
            "Each of them:",
            "page 1: a mark (object 4)"
        ]
    );
    assert_eq!(whole.len(), 7, "the long one is in three pieces");
    assert!(whole.iter().all(|line| line.len() <= 600));
    assert!(!panel.move_by(-1), "it is at its top");
    assert!(panel.move_by(3));
    assert_eq!(scrolled(&panel), whole[3..]);
    let lines = panel.lines();
    assert!(lines.iter().any(|line| line.text.starts_with("… 3 above")));
    assert!(lines.iter().any(|line| line.text == "your level asks"));
    assert_eq!(panel.above(), &whole[..3]);
    assert!(panel.move_by(super::A_PAGE));
    assert_eq!(scrolled(&panel), whole[6..], "its last line stays");
    assert!(!panel.move_by(1));
    assert_eq!(
        panel.escape(),
        Escape::Declined("nothing was printed".to_owned())
    );
    assert!(!panel.printing());
    assert!(matches!(panel.enter(), Enter::Asked), "the list stands");
    drop(panel);
    served.join().expect("the endpoint");
}

/// A job whose pages are of two sizes asks for no paper, and what does not fit the printer's own is
/// cut there, so it is put to the person before anything is drawn or sent, whatever the reader's
/// level says of the job's losses: declined, the list stands; accepted, it is sent asking for no
/// paper (ADR 9680).
#[test]
fn a_job_whose_paper_cannot_be_asked_for_is_a_question_before_it_is_sent() {
    let (address, served) = endpoint_at(vec!["/", "/printers/test", "/printers/test"], |request| {
        if u16::from_be_bytes([request[2], request[3]]) == CUPS_GET_PRINTERS {
            listing(request, &[("test", None)])
        } else {
            takes(request, "application/pdf")
        }
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    let tabloid = pdf_render::Size::new(792.0, 1224.0);
    for prints in [false, true] {
        assert!(matches!(panel.enter(), Enter::Asked));
        let Look::Press(route) = answered(&mut panel) else {
            panic!("the press's route: {:?}", panel.said());
        };
        assert!(
            panel
                .held(route, Held::Print { said: None }, [LETTER, tabloid])
                .is_none(),
            "the job waits for the person"
        );
        assert!(!panel.printing());
        assert!(
            panel.lines().iter().any(|line| {
                line.text
                    .starts_with("no paper is asked of test: its pages are of several sizes")
                    && line.text.ends_with("what does not fit it is cut")
            }),
            "{:?}",
            panel.lines()
        );
        if prints {
            assert!(matches!(panel.enter(), Enter::Print(_)));
            assert_eq!(panel.template().paper, None);
        } else {
            assert_eq!(
                panel.escape(),
                Escape::Declined("nothing was sent to test: the job was not printed".to_owned())
            );
        }
    }
    served.join().expect("the endpoint");
}

/// Finding 3442-C03. Where a job owes the paper's sentence and leaves out marks, the line that says every
/// one of them is listed stands under the one that says how many they are, and not under the paper's.
#[test]
fn the_list_is_announced_under_what_it_lists() {
    let (address, served) = endpoint_at(vec!["/", "/printers/test"], |request| {
        if u16::from_be_bytes([request[2], request[3]]) == CUPS_GET_PRINTERS {
            listing(request, &[("test", None)])
        } else {
            takes(request, "application/pdf")
        }
    });
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut panel = open(&address, &wakes);
    assert!(matches!(answered(&mut panel), Look::Changed));
    assert!(matches!(panel.enter(), Enter::Asked));
    let Look::Press(route) = answered(&mut panel) else {
        panic!("the press's route: {:?}", panel.said());
    };
    let held = Held::Ask {
        question: crate::Question {
            reasons: "this job leaves out 2 marks\nof two kinds".to_owned(),
            choice: "your level asks".to_owned(),
        },
        each: "Each of them:\npage 1: a mark (object 4)".to_owned(),
        declined: "nothing was printed".to_owned(),
    };
    let tabloid = pdf_render::Size::new(792.0, 1224.0);
    assert!(panel.held(route, held, [LETTER, tabloid]).is_none());
    let lines = panel.lines();
    let says: Vec<&str> = lines
        .iter()
        .filter(|line| line.look == LineLook::Scrolled)
        .map(|line| line.text.as_str())
        .collect();
    assert!(says[0].starts_with("no paper is asked of test"), "{says:?}");
    assert_eq!(
        says[1..],
        [
            "this job leaves out 2 marks",
            crate::restriction::EACH_BELOW,
            "of two kinds",
            "Each of them:",
            "page 1: a mark (object 4)",
        ]
    );
    served.join().expect("the endpoint");
}

/// The job is Table 147's: `/PrintPageRange` one-based, `/NumCopies` where a job can carry it,
/// `/Duplex` as RFC 8011's `sides`; a number of copies past `copies`' range is said and left to
/// the printer.
#[test]
fn the_job_is_the_document_s_print_preferences() {
    let stated = ViewerPreferences {
        print_page_range: vec![(2, 3), (5, 9)],
        num_copies: Some(3),
        duplex: Some(Duplex::FlipLongEdge),
        ..ViewerPreferences::default()
    };
    let job = PanelJob::of(&Defaults::of(&stated), 5, "a job");
    assert_eq!(job.pages, [1, 2, 4]);
    assert_eq!(
        job.template,
        JobTemplate {
            copies: std::num::NonZeroU16::new(3),
            sides: Some(Sides::TwoSidedLongEdge),
            ..JobTemplate::default()
        }
    );
    assert!(job.summary.contains("3 of 5 pages"), "{}", job.summary);
    let many = ViewerPreferences {
        num_copies: Some(70_000),
        ..ViewerPreferences::default()
    };
    let job = PanelJob::of(&Defaults::of(&many), 2, "a job");
    assert_eq!(job.pages, [0, 1]);
    assert_eq!(job.template, JobTemplate::default());
    assert!(job.summary.contains("/NumCopies 70000"), "{}", job.summary);
}
