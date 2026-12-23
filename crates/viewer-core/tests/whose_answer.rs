//! An answer reaches the file its question was about, and no file that has taken its place under the
//! same name (ADR 9837): ISO 32000-2 §12.6.4.3's jump without `/NewWindow` replaces the document in
//! its tab, and a yes to the first file's scripts, import or restricted act is the first file's.
//!
//! What is judged of a script is whether the host was asked for a runner at all, which is what a yes
//! at `CLAUDE.md`'s *ask* level releases.

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pdf_model::view::{ScriptEvent, ScriptResult, ScriptRunner};
use viewer_core::{
    Command, DocumentId, Event, Purpose, QuestionNumber, ScriptRunners, Scripting, Viewer,
};

const TAB: DocumentId = DocumentId(1);
/// §12.7.6.4's file, filling the field `named`.
const DATA: &[u8] =
    b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (named) /V (imported) >>] >> >>\n\
                      endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";

/// One page and one text field, `named`, opened with `action`.
fn file(action: &str) -> Vec<u8> {
    file_whose_page(action, "")
}

/// [`file`], with `entries` in its page's dictionary.
fn file_whose_page(action: &str, entries: &str) -> Vec<u8> {
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 12 Tf 0 g) >> \
             /OpenAction {action} >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
             /Annots [4 0 R] {entries} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (named) /Rect [20 20 220 50] /F 4 >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A file whose open action runs a script and goes to `b.pdf` in its own place.
fn runs_and_goes() -> Vec<u8> {
    file(
        "<< /S /JavaScript /JS (var a = 1;) \
         /Next << /S /GoToR /F (b.pdf) /D [0 /Fit] /NewWindow false >> >>",
    )
}

/// A file whose open action runs a script.
fn runs() -> Vec<u8> {
    file("<< /S /JavaScript /JS (var b = 2;) >>")
}

/// A file whose open action imports form data and goes to `b.pdf` in its own place.
fn imports_and_goes() -> Vec<u8> {
    file(
        "<< /S /ImportData /F (data.fdf) \
         /Next << /S /GoToR /F (b.pdf) /D [0 /Fit] /NewWindow false >> >>",
    )
}

/// A runner that does nothing: that it was asked for is what is judged.
#[derive(Debug)]
struct Idle;

impl ScriptRunner for Idle {
    fn run(&self, _: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// Counts the runners it was asked for.
#[derive(Debug, Default)]
struct Runners {
    made: AtomicUsize,
}

impl ScriptRunners for Runners {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        self.made.fetch_add(1, Ordering::SeqCst);
        Arc::new(Idle)
    }
}

/// `bytes` opened under [`TAB`] in a viewer that asks before a script runs, and shown.
fn opened(bytes: Vec<u8>) -> (Viewer, Arc<Runners>, Vec<Event>) {
    let runners = Arc::new(Runners::default());
    let mut viewer = Viewer::new(400, 400, 1.0);
    let asks = Arc::clone(&runners) as Arc<dyn ScriptRunners>;
    viewer
        .handle(Command::Scripts(Scripting::Ask(asks)))
        .for_each(drop);
    let events = open(&mut viewer, bytes);
    (viewer, runners, events)
}

fn open(viewer: &mut Viewer, bytes: Vec<u8>) -> Vec<Event> {
    let mut events: Vec<Event> = viewer
        .handle(Command::Open {
            id: TAB,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    events.extend(viewer.handle(Command::Presented));
    events
}

/// The number of the one question about scripts among `events`.
fn scripts(events: &[Event]) -> QuestionNumber {
    let asked: Vec<QuestionNumber> = events
        .iter()
        .filter_map(|event| match event {
            Event::AskingToRunScripts { number, .. } => Some(*number),
            _ => None,
        })
        .collect();
    let [number] = asked.as_slice() else {
        panic!("one question about scripts: {events:?}");
    };
    *number
}

/// The number of the request for a file wanted for `purpose` among `events`.
fn wanted(events: &[Event], purpose: Purpose) -> QuestionNumber {
    events
        .iter()
        .find_map(|event| match event {
            Event::NeedsFile {
                purpose: asked,
                number,
                ..
            } if *asked == purpose => Some(*number),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{purpose:?} is asked for: {events:?}"))
}

/// `b.pdf` supplied to the jump the first file made, and shown.
fn replaced(viewer: &mut Viewer, jump: QuestionNumber, bytes: Vec<u8>) -> Vec<Event> {
    let mut events: Vec<Event> = viewer
        .handle(
            Command::SupplyFor {
                document: TAB,
                purpose: Purpose::RemoteDocument,
                bytes: Some(bytes),
            }
            .in_answer_to(jump),
        )
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { document: TAB, .. })),
        "the file takes the first one's place: {events:?}"
    );
    events.extend(viewer.handle(Command::Presented));
    events
}

fn yes() -> Command {
    Command::AnswerScripts {
        document: TAB,
        proceed: true,
    }
}

/// Whether `events` say that an answer was not carried out.
fn refused(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(event, Event::Reported { notes, .. }
            if notes.iter().any(|note| note.contains("was not carried out")))
    })
}

#[test]
fn a_yes_to_one_files_scripts_runs_no_other_files() {
    let (mut viewer, runners, events) = opened(runs_and_goes());
    let first = scripts(&events);
    let events = replaced(
        &mut viewer,
        wanted(&events, Purpose::RemoteDocument),
        runs(),
    );
    let second = scripts(&events);
    assert_ne!(first, second);

    let said: Vec<Event> = viewer.handle(yes().in_answer_to(first)).collect();
    assert_eq!(
        runners.made.load(Ordering::SeqCst),
        0,
        "the file that was asked about has gone"
    );
    assert!(refused(&said), "{said:?}");

    let said: Vec<Event> = viewer.handle(yes().in_answer_to(second)).collect();
    assert_eq!(runners.made.load(Ordering::SeqCst), 1, "its own question");
    assert!(!refused(&said), "{said:?}");
}

/// Nothing in a bare yes says which file's words it was given to, and a host may put the second
/// file's question before the first's, so once one file has gone unanswered none is carried out: a
/// no to the new file and then a yes meant for the old one would otherwise run the new one's.
#[test]
fn no_bare_yes_grants_where_a_file_went_unanswered() {
    let (mut viewer, runners, events) = opened(runs_and_goes());
    let _ = scripts(&events);
    let events = replaced(
        &mut viewer,
        wanted(&events, Purpose::RemoteDocument),
        runs(),
    );
    let second = scripts(&events);

    let no = Command::AnswerScripts {
        document: TAB,
        proceed: false,
    };
    viewer.handle(no).for_each(drop);
    for _ in 0..3 {
        let said: Vec<Event> = viewer.handle(yes()).collect();
        assert!(refused(&said), "{said:?}");
    }
    assert_eq!(runners.made.load(Ordering::SeqCst), 0);
    viewer.handle(yes().in_answer_to(second)).for_each(drop);
    assert_eq!(
        runners.made.load(Ordering::SeqCst),
        1,
        "the question still waits for an answer that names it"
    );
}

/// A host whose every question is answered before the file goes leaves the number out safely.
#[test]
fn a_bare_yes_is_the_new_files_where_the_old_one_was_answered() {
    let (mut viewer, runners, events) = opened(runs_and_goes());
    viewer
        .handle(Command::AnswerScripts {
            document: TAB,
            proceed: false,
        })
        .for_each(drop);
    let events = replaced(
        &mut viewer,
        wanted(&events, Purpose::RemoteDocument),
        runs(),
    );
    let _ = scripts(&events);
    let said: Vec<Event> = viewer.handle(yes()).collect();
    assert!(!refused(&said), "{said:?}");
    assert_eq!(runners.made.load(Ordering::SeqCst), 1);
}

/// The same with the tab closed and its name given out again.
#[test]
fn a_yes_that_outlives_a_close_runs_nothing_in_the_file_opened_after_it() {
    let (mut viewer, runners, events) = opened(runs());
    let first = scripts(&events);
    viewer.handle(Command::Close(TAB)).for_each(drop);
    let events = open(&mut viewer, runs());
    let second = scripts(&events);

    viewer.handle(yes().in_answer_to(first)).for_each(drop);
    assert_eq!(runners.made.load(Ordering::SeqCst), 0);
    viewer.handle(yes().in_answer_to(second)).for_each(drop);
    assert_eq!(runners.made.load(Ordering::SeqCst), 1);
}

/// §12.7.6.4's data the first file asked for is not poured into the second.
#[test]
fn form_data_one_file_asked_for_fills_no_other() {
    let (mut viewer, _, events) = opened(imports_and_goes());
    let import = wanted(&events, Purpose::ImportData);
    let jump = wanted(&events, Purpose::RemoteDocument);
    // `b.pdf` has a request of its own open, its page's Table 198 `/O`, which is the one a bare
    // answer would have filled.
    let asks = file_whose_page(
        "[3 0 R /Fit]",
        "/AA << /O << /S /ImportData /F (own.fdf) >> >>",
    );
    let events = replaced(&mut viewer, jump, asks);
    let own = wanted(&events, Purpose::ImportData);

    let supply = |number| {
        Command::SupplyFor {
            document: TAB,
            purpose: Purpose::ImportData,
            bytes: Some(DATA.to_vec()),
        }
        .in_answer_to(number)
    };
    let imported = |events: &[Event]| {
        events.iter().any(|event| {
            matches!(event, Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains("1 field(s)")))
        })
    };
    let said: Vec<Event> = viewer.handle(supply(import)).collect();
    assert!(refused(&said) && !imported(&said), "{said:?}");
    let said: Vec<Event> = viewer.handle(supply(own)).collect();
    assert!(imported(&said), "{said:?}");
}

/// A question is answered once: a second answer of the same number is said and does nothing.
#[test]
fn a_question_is_answered_once() {
    let (mut viewer, runners, events) = opened(runs());
    let question = scripts(&events);
    let no = Command::AnswerScripts {
        document: TAB,
        proceed: false,
    };
    viewer.handle(no.in_answer_to(question)).for_each(drop);
    let said: Vec<Event> = viewer.handle(yes().in_answer_to(question)).collect();
    assert!(refused(&said), "{said:?}");
    assert_eq!(runners.made.load(Ordering::SeqCst), 0);
}
