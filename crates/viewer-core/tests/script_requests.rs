//! A script's `app.launchURL` and `this.submitForm`, carried out by the viewer as the request a link
//! annotation's URI action and a widget's submit-form action make: `Event::OpenUri` and
//! `Event::Submit`, which the host's own levels for links and for submissions then decide
//! (`doc/questions/A193` answer 4, ADR 7253).
//!
//! The runner here is the test's own, answering the open action with the edits it is built with, so
//! what is judged is the viewer's half — each request taken, said, and raised as the action's event
//! — and never what a script engine does with Adobe's members (`pdf-script`'s fixtures judge that).

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::action::SubmitFlags;
use pdf_model::view::{
    MAX_SCRIPT_REQUESTS, ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite,
};
use viewer_core::{Command, DocumentId, Event, ScriptRunners, Scripting, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

/// One page, a text field `name` holding `Ada`, and an open action whose script the runner below
/// answers.
fn one_field() -> Vec<u8> {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> \
         /OpenAction << /S /JavaScript /JS (ask\\(\\);) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /Rect [10 10 200 40] \
         /P 3 0 R >>",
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

/// A runner that answers the open action with its edits.
#[derive(Debug)]
struct Asking(Vec<ScriptEdit>);

impl ScriptRunner for Asking {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = if event.site == ScriptSite::OpenAction {
            self.0.clone()
        } else {
            Vec::new()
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
struct Askers(Vec<ScriptEdit>);

impl ScriptRunners for Askers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Asking(self.0.clone()))
    }
}

/// The events the first frame's open sequence raised, its script answering with `edits`.
fn opened_with(edits: Vec<ScriptEdit>) -> Vec<Event> {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(Askers(edits)))))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: one_field().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).collect()
}

fn launch(url: &str) -> ScriptEdit {
    ScriptEdit::Launch {
        url: url.to_owned(),
    }
}

fn said(events: &[Event], words: &str) -> bool {
    events.iter().any(|event| {
        matches!(event, Event::Reported { notes, .. }
            if notes.iter().any(|note| note.contains(words)))
    })
}

/// A launch is §12.6.4.8's `Event::OpenUri` for the URL, said first as the document's own asking.
#[test]
fn a_scripts_launch_is_the_links_open_uri_and_is_said() {
    let events = opened_with(vec![launch("https://example.org/")]);
    let uris: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            Event::OpenUri { document, uri } if *document == DOCUMENT => Some(uri.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(uris, ["https://example.org/"], "{events:?}");
    assert!(said(&events, "a script of the document asks"), "{events:?}");
}

/// A submit is §12.7.6.2's `Event::Submit`, composed from the document's fields as a widget's
/// submit-form action's is: here HTML Form format (Table 240 bit 3), the field named.
#[test]
fn a_scripts_submit_is_the_submit_form_actions_submission() {
    let events = opened_with(vec![ScriptEdit::Submit {
        url: "https://example.org/cgi".to_owned(),
        fields: Some(vec!["name".to_owned()]),
        flags: SubmitFlags(1 << 2),
        charset: None,
    }]);
    let submission = events
        .iter()
        .find_map(|event| match event {
            Event::Submit { submission, .. } => Some(submission),
            _ => None,
        })
        .expect("the script's submission reaches the host");
    assert_eq!(submission.url, "https://example.org/cgi");
    assert_eq!(submission.fields, 1, "{submission:?}");
    assert_eq!(submission.body, b"name=Ada", "{submission:?}");
}

/// More requests than [`MAX_SCRIPT_REQUESTS`] before the window carries one out: the rest are said
/// and never raised.
#[test]
fn requests_past_the_bound_are_said_and_not_raised() {
    let edits = (0..=MAX_SCRIPT_REQUESTS)
        .map(|index| launch(&format!("https://example.org/{index}")))
        .collect();
    let events = opened_with(edits);
    let raised = events
        .iter()
        .filter(|event| matches!(event, Event::OpenUri { .. }))
        .count();
    assert_eq!(raised, MAX_SCRIPT_REQUESTS, "{events:?}");
    assert!(
        said(&events, "app.launchURL is not carried out"),
        "{events:?}"
    );
}
