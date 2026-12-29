//! RFC 0008 section 6.5's open sequence, asked for by a host once its first frame is up.
//!
//! `ViewState::run_open_scripts` runs Table 32's `/JavaScript` name tree, the `/OpenAction` script,
//! page one's `/O` and its annotations' `/PO` (ADR 1602); `Command::Presented` is how a window says
//! the moment has come, once a document. With no runner supplied — the reader's level `off`, the
//! default (ADR 1616) — the sequence runs nothing and says so, once, which is the sentence these
//! tests read.

use std::fmt::Write as _;

use std::sync::{Arc, Mutex};

use pdf_model::restriction::Operation;
use pdf_model::view::{ScriptEvent, ScriptResult, ScriptRunner};
use viewer_core::{
    Answer, Command, DocumentId, Event, Query, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, ScriptRunners, Scripting, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// One page, and a catalog whose `/Names` holds one document-level script.
fn scripted() -> Vec<u8> {
    scripted_with("")
}

/// [`scripted`], of two pages, whose catalog states `more` as well.
fn scripted_with(more: &str) -> Vec<u8> {
    let catalog =
        format!("<< /Type /Catalog /Pages 2 0 R {more} /Names << /JavaScript 4 0 R >> >>");
    let bodies = [
        catalog.as_str(),
        "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /Names [(helpers) 5 0 R] >>",
        "<< /S /JavaScript /JS (function twice\\(x\\) { return 2 * x; }) >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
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

fn sentences(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The open says nothing about the scripts, the first present runs the sequence and says that the
/// one document-level script went unrun, and a second present of the same document runs nothing.
#[test]
fn the_open_sequence_runs_at_the_first_present_and_once() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: scripted().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        !sentences(&opened)
            .iter()
            .any(|sentence| sentence.contains("document-level script")),
        "the open runs no part of the sequence: {opened:?}"
    );
    let first: Vec<Event> = viewer.handle(Command::Presented).collect();
    let said = sentences(&first);
    let Some(sentence) = said
        .iter()
        .find(|sentence| sentence.contains("document-level script"))
    else {
        panic!("the first present runs the sequence and says what it did not run: {first:?}");
    };
    assert!(
        sentence.contains("carries 1 document-level script"),
        "{sentence}"
    );
    let again: Vec<Event> = viewer.handle(Command::Presented).collect();
    assert!(sentences(&again).is_empty(), "{again:?}");
}

/// A maker of runners that write down each script they run.
#[derive(Debug, Default)]
struct Recorders(Arc<Mutex<Vec<String>>>);

impl ScriptRunners for Recorders {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Recording(Arc::clone(&self.0)))
    }
}

/// One of them.
#[derive(Debug)]
struct Recording(Arc<Mutex<Vec<String>>>);

impl ScriptRunner for Recording {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        if let Ok(mut ran) = self.0.lock() {
            ran.push(event.script.to_owned());
        }
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// **What a host says of a document it opens again holds once a person has let the document go on**
/// (review 3276's C04, ADR 9939): its opening scripts run, under the answer given for them, and it
/// is at the view the host went back to. A window that is asked about §12.11.6's requirements sends
/// both before the answer.
#[test]
fn what_is_said_of_a_document_opened_again_waits_for_the_question_about_it() {
    let ran = Arc::new(Mutex::new(Vec::new()));
    let mut viewer = Viewer::new(400, 400, 1.0);
    let mut send = |command| -> Vec<Event> { viewer.handle(command).collect() };
    send(Command::Scripts(Scripting::Ask(Arc::new(Recorders(
        Arc::clone(&ran),
    )))));
    send(Command::Restrict(RestrictionScope::Window(
        RestrictionPolicy::default().with(Operation::Process, RestrictionLevel::Ask),
    )));
    let asked = send(Command::Open {
        id: DOCUMENT,
        // Two this program does not meet, together past the 100 of §12.11.3's last paragraph.
        bytes: scripted_with(
            "/Requirements [<< /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >>]",
        )
        .into(),
        password: None,
        fragment: None,
    });
    assert!(
        matches!(asked.as_slice(), [Event::Asking { .. }]),
        "control: {asked:?}"
    );
    send(Command::Reopened {
        document: DOCUMENT,
        presented: true,
        scripts: Some(true),
    });
    send(Command::View(viewer_core::Viewing {
        page: 1,
        zoom: viewer_core::Zoom::Scale(1.0),
        scroll: (0.0, 0.0),
        layout: None,
        turned: None,
    }));
    assert!(
        ran.lock().is_ok_and(|ran| ran.is_empty()),
        "nobody said yes"
    );
    let opened = send(Command::Answer {
        document: DOCUMENT,
        proceed: true,
    });
    assert!(
        !opened
            .iter()
            .any(|event| matches!(event, Event::AskingToRunScripts { .. })),
        "that was answered: {opened:?}"
    );
    assert_eq!(ran.lock().map(|ran| ran.len()).ok(), Some(1), "{opened:?}");
    let Answer::View(view) = viewer.query(Query::View) else {
        panic!("a document is open");
    };
    assert_eq!(view.page, 1);
}
