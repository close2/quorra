//! A script's timer counted down in the ticks a host sends, run when its period has elapsed, and a
//! script's sound handed to the host — and a window whose documents set no timer is asked to tick
//! for nothing (ADR 1702).
//!
//! The runner here is the test's own, answering the open action with the edits a script's
//! `app.setTimeOut`, `setInterval` and `beep` make and the timer's own run with a page turn, so
//! what is judged is the viewer's half and never what a script engine does with Adobe's members.

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::view::{ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite, Sound};
use viewer_core::{Answer, Command, DocumentId, Event, Query, ScriptRunners, Scripting, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

/// Three pages, a text field on the first, and an open action whose script the runner below answers.
fn three_pages() -> Vec<u8> {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS (go\\(\\);) >> \
         /AcroForm << /Fields [6 0 R] /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 7 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [6 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /F 4 /FT /Tx /T (clock) /Rect [20 20 120 40] >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A runner whose open action sets one timer and asks for a warning's sound, and whose timer's
/// run turns to the next page.
#[derive(Debug)]
struct Timing {
    repeat: bool,
}

impl ScriptRunner for Timing {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = match event.site {
            ScriptSite::OpenAction => vec![
                ScriptEdit::Timer {
                    id: 0,
                    script: "next()".to_owned(),
                    period: 500,
                    repeat: self.repeat,
                },
                ScriptEdit::Beep {
                    sound: Sound::Warning,
                },
            ],
            ScriptSite::Timer if event.script == "next()" => vec![ScriptEdit::GoTo {
                page: u32::try_from(event.page.saturating_add(1)).unwrap_or(u32::MAX),
            }],
            _ => Vec::new(),
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Timers(bool);

impl ScriptRunners for Timers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Timing { repeat: self.0 })
    }
}

/// A viewer with the document open and its open sequence run, and the events the first present
/// caused.
fn opened(runners: Option<Timers>) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    if let Some(runners) = runners {
        viewer
            .handle(Command::Scripts(Scripting::Run(Arc::new(runners))))
            .for_each(drop);
    }
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: three_pages().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events = viewer.handle(Command::Presented).collect();
    (viewer, events)
}

/// The milliseconds the viewer says may pass before a timer is owed.
fn due(viewer: &Viewer) -> Option<u32> {
    match viewer.query(Query::TimerDue) {
        Answer::TimerDue(due) => due,
        // Any other answer is not a number of milliseconds, and the tests read it as none owed.
        _ => None,
    }
}

/// The pages a command's events turned to.
fn turns(events: &[Event]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged {
                document, index, ..
            } if *document == DOCUMENT => Some(*index),
            _ => None,
        })
        .collect()
}

/// A timeout is owed after its period of ticks and not before, runs once, and is gone.
#[test]
fn a_timeout_runs_once_its_period_of_ticks_has_passed() {
    let (mut viewer, _) = opened(Some(Timers(false)));
    assert_eq!(due(&viewer), Some(500));
    let early: Vec<Event> = viewer.handle(Command::Tick { millis: 400 }).collect();
    assert!(turns(&early).is_empty(), "{early:?}");
    assert_eq!(due(&viewer), Some(100), "a hundred milliseconds are left");
    let owed: Vec<Event> = viewer.handle(Command::Tick { millis: 100 }).collect();
    assert_eq!(turns(&owed), vec![1], "{owed:?}");
    assert_eq!(due(&viewer), None, "a timeout runs once");
    let after: Vec<Event> = viewer.handle(Command::Tick { millis: 5000 }).collect();
    assert!(turns(&after).is_empty(), "{after:?}");
}

/// An interval runs every period, and a late tick runs it once rather than once per period missed.
#[test]
fn an_interval_runs_every_period_and_a_late_tick_runs_it_once() {
    let (mut viewer, _) = opened(Some(Timers(true)));
    let first: Vec<Event> = viewer.handle(Command::Tick { millis: 500 }).collect();
    assert_eq!(turns(&first), vec![1], "{first:?}");
    assert_eq!(due(&viewer), Some(500), "the next period has begun");
    let late: Vec<Event> = viewer.handle(Command::Tick { millis: 1700 }).collect();
    assert_eq!(turns(&late), vec![2], "{late:?}");
}

/// `app.beep` reaches the host as an event after the command whose script asked, once.
#[test]
fn a_scripts_sound_is_an_event_after_the_command_that_asked() {
    let (mut viewer, events) = opened(Some(Timers(false)));
    let beeps: Vec<Sound> = events
        .iter()
        .filter_map(|event| match event {
            Event::Beep { document, sound } if *document == DOCUMENT => Some(*sound),
            _ => None,
        })
        .collect();
    assert_eq!(beeps, vec![Sound::Warning], "{events:?}");
    let next: Vec<Event> = viewer.handle(Command::Tick { millis: 0 }).collect();
    assert!(
        !next.iter().any(|event| matches!(event, Event::Beep { .. })),
        "{next:?}"
    );
}

/// A runner whose open action sets one timeout, and whose timeout's run either only asks for a
/// sound or writes the value the first page's field shows.
#[derive(Debug)]
struct Ticking {
    draws: bool,
}

impl ScriptRunner for Ticking {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = match event.site {
            ScriptSite::OpenAction => vec![ScriptEdit::Timer {
                id: 0,
                script: "tick()".to_owned(),
                period: 500,
                repeat: false,
            }],
            ScriptSite::Timer if self.draws => vec![ScriptEdit::Value {
                field: "clock".to_owned(),
                value: "12:00".to_owned(),
            }],
            ScriptSite::Timer => vec![ScriptEdit::Beep {
                sound: Sound::Default,
            }],
            _ => Vec::new(),
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Tickers(bool);

impl ScriptRunners for Tickers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Ticking { draws: self.0 })
    }
}

/// The ink of every render a command's events asked for.
fn inks(events: &[Event]) -> Vec<u64> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsRender(request) => Some(request.ink),
            _ => None,
        })
        .collect()
}

/// A timer whose script changes nothing a page draws leaves the page as it was interpreted: the
/// tick it runs at asks for no render, where the same tick under a script that writes the value the
/// page shows asks for one of new ink (ADRs 1762, 11264).
#[test]
fn a_timer_that_changes_nothing_drawn_does_not_interpret_the_page_again() {
    for draws in [false, true] {
        let mut viewer = Viewer::new(800, 1000, 1.0);
        viewer
            .handle(Command::Scripts(Scripting::Run(Arc::new(Tickers(draws)))))
            .for_each(drop);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: three_pages().into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer.handle(Command::Presented).for_each(drop);
        assert_eq!(due(&viewer), Some(500), "the open action set the timeout");
        let ran: Vec<Event> = viewer.handle(Command::Tick { millis: 500 }).collect();
        assert_eq!(due(&viewer), None, "the timeout ran");
        let expected = usize::from(draws);
        assert_eq!(inks(&ran).len(), expected, "draws {draws}: {ran:?}");
    }
}

/// With no runner nothing runs, so nothing is owed: a window asks and is told to arm nothing.
#[test]
fn a_document_with_no_runner_owes_no_tick() {
    let (viewer, _) = opened(None);
    assert_eq!(due(&viewer), None);
    let empty = Viewer::new(800, 1000, 1.0);
    assert_eq!(due(&empty), None, "nor does a window with no document");
}

/// The sheet a print job is started on: ISO 216's A4 in default user space units, at 300 dots
/// per inch.
fn a4() -> viewer_core::Sheet {
    viewer_core::Sheet {
        media: Some([0.0, 0.0, 595.0, 842.0]),
        scale: 300.0 / 72.0,
        page_scale: 1.0,
    }
}

/// One printed job is one state of the document (ADR 4363): §8.11.4.5's `Print` event is applied
/// at the grant and reverted at the end, and a script's timer that came due in between would
/// change a page between two printed sheets. So a print job holds the timers still — owing
/// none, and running none on a tick a host sends anyway — and the job's end lets them go where
/// they stood.
#[test]
fn a_print_job_holds_the_timers_still_until_it_ends() {
    let (mut viewer, _) = opened(Some(Timers(true)));
    assert_eq!(due(&viewer), Some(500));
    viewer
        .handle(Command::Print(viewer_core::Printing::Start(a4())))
        .for_each(drop);
    assert_eq!(due(&viewer), None, "a print job owes no tick");
    let during: Vec<Event> = viewer.handle(Command::Tick { millis: 5000 }).collect();
    assert!(turns(&during).is_empty(), "{during:?}");
    viewer
        .handle(Command::Print(viewer_core::Printing::Finish))
        .for_each(drop);
    assert_eq!(due(&viewer), Some(500), "the timer resumes where it stood");
    let after: Vec<Event> = viewer.handle(Command::Tick { millis: 500 }).collect();
    assert_eq!(turns(&after), vec![1]);
}

/// A server's form data that arrives while a job prints is §12.7.8's import into the fields the
/// job is drawing, so it waits for the job's end, is said to wait, and is then imported exactly
/// as it would have been (ADR 4363).
#[test]
fn form_data_arriving_during_a_print_job_waits_for_its_end() {
    let respond = || {
        Command::Respond {
        document: DOCUMENT,
        answers: viewer_core::Answered::Import,
        source: "https://example.org/data.fdf".to_owned(),
        format: pdf_model::action::DataFormat::Fdf,
        bytes: b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (Name) /V (Ada) >>] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n".to_vec(),
    }
    };
    let (mut alone, _) = opened(None);
    // What the import says, which is the same sentence whenever it runs; a render request
    // carries a token that differs between two viewers and is left out.
    let unheld: Vec<String> = alone
        .handle(respond())
        .filter(|event| matches!(event, Event::Reported { .. }))
        .map(|event| format!("{event:?}"))
        .collect();
    assert!(!unheld.is_empty(), "the import says something");

    let (mut viewer, _) = opened(None);
    viewer
        .handle(Command::Print(viewer_core::Printing::Start(a4())))
        .for_each(drop);
    let during: Vec<String> = viewer
        .handle(respond())
        .map(|event| format!("{event:?}"))
        .collect();
    assert!(
        during.iter().all(|event| !unheld.contains(event)),
        "nothing of the import happened during the job: {during:?}"
    );
    assert!(
        during.iter().any(|event| event.contains("print job")),
        "the wait is said: {during:?}"
    );
    let ended: Vec<String> = viewer
        .handle(Command::Print(viewer_core::Printing::Finish))
        .map(|event| format!("{event:?}"))
        .collect();
    for event in &unheld {
        assert!(ended.contains(event), "{event} after the job: {ended:?}");
    }
}

/// A runner whose open action sets an interval, each of whose runs submits the whole document.
#[derive(Debug)]
struct Submitting;

impl ScriptRunner for Submitting {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = match event.site {
            ScriptSite::OpenAction => vec![ScriptEdit::Timer {
                id: 0,
                script: "send()".to_owned(),
                period: 500,
                repeat: true,
            }],
            ScriptSite::Timer => vec![ScriptEdit::Submit {
                url: "https://example.invalid/cgi".to_owned(),
                fields: None,
                // Table 240 bit 9, the document itself as the body.
                flags: pdf_model::action::SubmitFlags(1 << 8),
                charset: None,
            }],
            _ => Vec::new(),
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Submitters;

impl ScriptRunners for Submitters {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Submitting)
    }
}

/// Every tick of a script's interval may ask for the whole document to be sent, and each request
/// waits for the person's answer to the one before it. What waits is bounded over all the ticks:
/// two bodies of 33 MiB pass 64 MiB, the person is told once, and an end makes room for one more
/// (ADR 10534).
#[test]
fn submissions_that_wait_share_one_bound_over_every_tick() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(Submitters))))
        .for_each(drop);
    // A comment of 33 MiB between the objects and the cross-reference table, and the table's place
    // stated past it.
    let padding = 33 << 20;
    let file = String::from_utf8(three_pages()).expect("the fixture is ASCII");
    let table = file.find("xref\n0 ").expect("the fixture has a table");
    let (objects, rest) = file.split_at(table);
    let bytes = format!("{objects}%{}\n{rest}", " ".repeat(padding))
        .replace(
            &format!("startxref\n{table}"),
            &format!("startxref\n{}", table + padding + 2),
        )
        .into_bytes();
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);

    let ticks = |viewer: &mut Viewer| {
        let (mut composed, mut told) = (0_usize, 0_usize);
        for _ in 0..10 {
            for event in viewer.handle(Command::Tick { millis: 500 }) {
                match event {
                    Event::Submit { submission, .. } => {
                        assert!(submission.body.len() > padding, "the document is the body");
                        composed = composed.saturating_add(1);
                    }
                    Event::Reported { notes, .. } => {
                        let full = notes
                            .iter()
                            .filter(|note| note.contains("neither is every submission after it"));
                        told = told.saturating_add(full.count());
                    }
                    _ => {}
                }
            }
        }
        (composed, told)
    };
    assert_eq!(ticks(&mut viewer), (2, 1), "two wait, and it is said once");
    assert_eq!(ticks(&mut viewer), (0, 0), "no further one, and not again");
    viewer
        .handle(Command::Unanswered { document: DOCUMENT })
        .for_each(drop);
    assert_eq!(ticks(&mut viewer), (1, 1), "one ended, so one more waits");
}
