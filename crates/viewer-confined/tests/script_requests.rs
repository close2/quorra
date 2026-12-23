//! A script's `app.launchURL` and `this.submitForm` through the script worker, in this process and
//! through the confined viewer, and then each level a reader can set for links and for submissions
//! (`doc/questions/A193` answer 4, ADR 7253).
//!
//! What A193 asks is "a script raising the question a link raises and never more": the script's
//! call arrives at the window as the very `Event::OpenUri` and `Event::Submit` a link annotation and
//! a submit-form action raise, and from there the window's own policy decides it — `refuse` says it
//! and opens nothing, `ask` puts the link's question, `warn` opens it and says so, `open` opens it;
//! the four submission levels the same. The worker makes no connection of its own: what crosses is
//! the URL and the composed submission, and the opener here is the test's recorder.
//!
//! The runs need `pdf-script-worker`, which only its `engine` feature builds:
//! `cargo build -p pdf-script-worker --features engine --bins`. Where it is not built, a test that
//! needs it says so and stops, as `tests/scripts.rs` does.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::time::Duration;

use viewer_confined::Confined;
use viewer_core::{Command, DocumentId, Event, Viewer};
use viewer_host::{Link, Links, Scripts, Sending, Submissions};

/// The document every test opens.
const DOCUMENT: DocumentId = DocumentId(1);

/// The URL the open action's script launches.
const LAUNCHED: &str = "https://example.org/help";

/// The URL its submission is for.
const SUBMITTED: &str = "https://example.org/cgi";

/// One page, a text field `name` holding `Ada`, and an open action whose script launches a URL and
/// submits the field as HTML Form data.
fn asking() -> Vec<u8> {
    let script = format!(
        "app.launchURL\\('{LAUNCHED}', true\\); \
         this.submitForm\\({{ cURL: '{SUBMITTED}', cSubmitAs: 'HTML', aFields: ['name'] }}\\);"
    );
    let bodies = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> \
             /OpenAction << /S /JavaScript /JS ({script}) >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /Rect [10 10 210 40] \
         /DA (/Helv 10 Tf 0 g) /P 3 0 R >>"
            .to_owned(),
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

/// Whether `pdf-script-worker` is where the window's runner looks; says so where it is not.
fn script_worker_is_built() -> bool {
    let here = if let Some(named) = std::env::var_os(pdf_script_worker::WORKER_PATH_VARIABLE) {
        std::path::Path::new(&named).is_file()
    } else {
        let name = format!(
            "{}{}",
            pdf_script_worker::WORKER_PROGRAM,
            std::env::consts::EXE_SUFFIX
        );
        std::env::current_exe()
            .ok()
            .and_then(|exe| pdf_sandbox::beside::program(&exe, &name))
            .is_some()
    };
    if !here {
        eprintln!(
            "skipped: `{}` is not built; `cargo build -p pdf-script-worker --features engine \
             --bins` builds it",
            pdf_script_worker::WORKER_PROGRAM
        );
    }
    here
}

/// A deadline, a wall and a sequence budget no run of these tests is meant to reach.
const OUT_OF_THE_WAY: Duration = Duration::from_mins(1);

/// The worker `Scripts::On` makes, with its deadline and its wall out of the way (ADR 5014).
///
/// The open action's two calls cross to the worker and back, and three clocks stand over that
/// exchange: the worker's deadline per trigger, the engine's wall per run and the view state's
/// one-second sequence budget. On a loaded machine any of them can stop the script before its
/// calls are made, and the test would then measure the machine rather than whether the calls
/// reach the window. The first two are this runner's; the third is [`opening`]'s
/// `Command::SequenceBudget` (ADR 8247).
#[derive(Debug)]
struct Unhurried;

impl viewer_core::ScriptRunners for Unhurried {
    fn runner(&self) -> std::sync::Arc<dyn pdf_model::view::ScriptRunner> {
        std::sync::Arc::new(
            pdf_script_worker::ScriptWorker::new()
                .with_deadline(OUT_OF_THE_WAY)
                .with_wall(OUT_OF_THE_WAY),
        )
    }
}

/// The commands that open the document at the reader's scripts `level` and present its first
/// frame, after which its open action runs (RFC 0008 section 6.6): at `on`, by [`Unhurried`]'s
/// worker under a sequence budget held to [`OUT_OF_THE_WAY`].
fn opening(level: Scripts) -> Vec<Command> {
    let scripting = match level {
        Scripts::On => viewer_core::Scripting::Run(std::sync::Arc::new(Unhurried)),
        other => viewer_host::scripting(other),
    };
    vec![
        Command::Resize {
            width: 400,
            height: 400,
            scale: 1.0,
        },
        Command::SequenceBudget(OUT_OF_THE_WAY),
        Command::Scripts(scripting),
        Command::Open {
            id: DOCUMENT,
            bytes: asking().into(),
            password: None,
            fragment: None,
        },
        Command::Presented,
    ]
}

/// The events the opening raised in this process's viewer.
fn here(level: Scripts) -> Vec<Event> {
    let mut viewer = Viewer::new(400, 400, 1.0);
    opening(level)
        .into_iter()
        .flat_map(|command| viewer.handle(command).collect::<Vec<_>>())
        .collect()
}

/// The events the opening raised through the confined viewer.
fn through(level: Scripts) -> Vec<Event> {
    let mut confined = Confined::start().expect("a confined viewer starts");
    let mut events = Vec::new();
    for command in opening(level) {
        events.extend(confined.handle(&command).expect("the command crosses"));
    }
    events
}

/// The URLs and the submissions among `events`.
fn requests(events: &[Event]) -> (Vec<String>, Vec<pdf_model::submission::Submission>) {
    let mut uris = Vec::new();
    let mut submissions = Vec::new();
    for event in events {
        match event {
            Event::OpenUri { document, uri } if *document == DOCUMENT => uris.push(uri.clone()),
            Event::Submit {
                document,
                submission,
            } if *document == DOCUMENT => submissions.push((**submission).clone()),
            _ => {}
        }
    }
    (uris, submissions)
}

/// At `on`, the script's two calls reach the window as a link's and a submit-form action's
/// requests, in this process and through the confined viewer alike.
#[test]
fn a_scripts_calls_reach_the_window_as_the_actions_requests() {
    if !script_worker_is_built() {
        return;
    }
    for (side, events) in [
        ("here", here(Scripts::On)),
        ("through", through(Scripts::On)),
    ] {
        let (uris, submissions) = requests(&events);
        assert_eq!(uris, [LAUNCHED], "{side}: {events:?}");
        let submission = submissions
            .first()
            .expect("the submission reaches the window");
        assert_eq!(submission.url, SUBMITTED, "{side}");
        assert_eq!(submission.body, b"name=Ada", "{side}: {submission:?}");
    }
}

/// At scripts `off` — the level `quorra-confined` is pinned to (`doc/questions/A193` answer 1) —
/// no script runs, so nothing reaches either level.
#[test]
fn at_scripts_off_no_request_is_made() {
    for (side, events) in [
        ("here", here(Scripts::Off)),
        ("through", through(Scripts::Off)),
    ] {
        let (uris, submissions) = requests(&events);
        assert!(
            uris.is_empty() && submissions.is_empty(),
            "{side}: {events:?}"
        );
    }
}

/// Each level for links, as the window applies it to the URL the script launched: `refuse` opens
/// nothing, `ask` asks before opening, `warn` opens and says so, `open` opens.
#[test]
fn the_launched_url_meets_each_level_for_links() {
    if !script_worker_is_built() {
        return;
    }
    let (uris, _) = requests(&through(Scripts::On));
    let uri = uris.first().expect("the script's URL reaches the window");
    for level in Links::ALL {
        let opened = RefCell::new(Vec::new());
        let link = viewer_host::link_through(uri, level, viewer_host::URI_HANDLER, |uri| {
            opened.borrow_mut().push(uri.to_owned());
            Ok::<(), std::convert::Infallible>(())
        });
        let opened = opened.into_inner();
        match level {
            Links::Refuse => {
                assert!(matches!(link, Link::Say(_)), "{level:?}: {link:?}");
                assert!(opened.is_empty(), "{level:?}: {opened:?}");
            }
            Links::Ask => {
                assert!(matches!(link, Link::Ask(_)), "{level:?}: {link:?}");
                assert!(opened.is_empty(), "asked before it opens: {opened:?}");
            }
            Links::Warn | Links::Open => {
                assert!(matches!(link, Link::Say(_)), "{level:?}: {link:?}");
                assert_eq!(opened, [LAUNCHED], "{level:?}");
            }
        }
    }
}

/// Each level for submissions, as the window applies it to the submission the script asked for:
/// `refuse` sends nothing, `ask` asks, `warn` sends and warns, `send` sends.
#[test]
fn the_scripts_submission_meets_each_level_for_submissions() {
    if !script_worker_is_built() {
        return;
    }
    let (_, submissions) = requests(&through(Scripts::On));
    let submission = submissions
        .first()
        .expect("the submission reaches the window");
    for level in Submissions::ALL {
        let sending = viewer_host::may_submit(submission, level);
        let expected = matches!(
            (level, &sending),
            (Submissions::Refuse, Sending::Refuse(_))
                | (Submissions::Ask, Sending::Ask(_))
                | (Submissions::Warn, Sending::Warn(_))
                | (Submissions::Send, Sending::Send)
        );
        assert!(expected, "{level:?}: {sending:?}");
    }
}
