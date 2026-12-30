//! Table 197's six pointer and focus events of a widget, Table 198's page open and close and
//! §12.3.3's outline item activated, each handed to the document's runner at the event that raises
//! it, and the refusal of the same ECMAScript actions said only where no runner was supplied (ADRs
//! 1752, 1904).
//!
//! The runner here is the test's own and records the site of every script it is handed, so what is
//! judged is the viewer's half — which event reaches the runner, in which order — and never what a
//! script engine does with Adobe's members.

#![expect(
    clippy::panic,
    reason = "a test's failure is its purpose, and the geometry helper runs outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use pdf_model::action::{PageTrigger, Trigger};
use pdf_model::view::{ScriptEvent, ScriptResult, ScriptRunner, ScriptSite};
use viewer_core::{
    Answer, Command, DocumentId, Event, PageTarget, PointerAction, Query, ScriptRunners, Scripting,
    Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// The widget's `/Rect`, in the page's default user space.
const RECT: [f32; 4] = [100.0, 100.0, 300.0, 150.0];

/// The page's height, which the y flip is measured about.
const PAGE_HEIGHT: f32 = 400.0;

/// A script action whose text names its event.
fn script(name: &str) -> String {
    format!("<< /S /JavaScript /JS ({name}) >>")
}

/// Two pages, the first carrying a text field whose `/AA` states all six of Table 197's pointer and
/// focus events and a link whose `/A` is a script, both pages stating Table 198's `/O` and `/C`,
/// and an outline whose one item's `/A` is a script.
fn two_pages() -> Vec<u8> {
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /F 4 /P 3 0 R \
         /Rect [100 100 300 150] /AA << /E {} /X {} /D {} /U {} /Fo {} /Bl {} >> >>",
        script("E"),
        script("X"),
        script("D"),
        script("U"),
        script("Fo"),
        script("Bl"),
    );
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> /Outlines 7 0 R >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [5 0 R 6 0 R] \
             /AA << /O {} /C {} >> >>",
            script("O1"),
            script("C1")
        ),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /AA << /O {} /C {} >> >>",
            script("O2"),
            script("C2")
        ),
        widget,
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [100 300 300 350] /A {} >>",
            script("L")
        ),
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>".to_owned(),
        format!("<< /Title (Totals) /Parent 7 0 R /A {} >>", script("B")),
    ];
    written(&bodies)
}

/// A file of `bodies`, numbered from 1, the first the catalog.
fn written(bodies: &[String]) -> Vec<u8> {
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

/// Every script a runner was handed, as its site and its text.
type Handed = Arc<Mutex<Vec<(ScriptSite, String)>>>;

/// A runner that records what it is handed and changes nothing.
#[derive(Debug)]
struct Recording(Handed);

impl ScriptRunner for Recording {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((event.site, event.script.to_owned()));
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Recorders(Handed);

impl ScriptRunners for Recorders {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Recording(Arc::clone(&self.0)))
    }
}

/// A viewer with the document open and page one presented, under a recording runner or none.
fn opened(handed: Option<&Handed>) -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    if let Some(handed) = handed {
        viewer
            .handle(Command::Scripts(Scripting::Run(Arc::new(Recorders(
                Arc::clone(handed),
            )))))
            .for_each(drop);
    }
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_pages().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);
    viewer
}

/// The middle of the widget, in the window's pixels.
fn on_widget(viewer: &Viewer) -> (f32, f32) {
    on_rect(viewer, RECT)
}

/// The middle of `rect` on page one, in the window's pixels.
fn on_rect(viewer: &Viewer, rect: [f32; 4]) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let (x, y) = (
        f32::midpoint(rect[0], rect[2]),
        f32::midpoint(rect[1], rect[3]),
    );
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (PAGE_HEIGHT - y) * geometry.scale,
    )
}

/// A point on page one outside the widget and the link, between the two.
fn beside_widget(viewer: &Viewer) -> (f32, f32) {
    on_rect(viewer, [100.0, 270.0, 300.0, 280.0])
}

/// The events of one pointer message.
fn point(viewer: &mut Viewer, at: (f32, f32), action: PointerAction) -> Vec<Event> {
    viewer.handle(Command::Pointer { at, action }).collect()
}

/// Every sentence the events say.
fn said(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// A cursor entering, a press, a release, the cursor leaving and a press beside the widget hand
/// the runner `/E`, `/D`, `/Fo`, `/U`, `/X` and `/Bl` in §12.6.3's order, and say no refusal.
#[test]
fn a_widgets_pointer_and_focus_events_reach_the_runner_in_their_order() {
    let handed = Handed::default();
    let mut viewer = opened(Some(&handed));
    handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    let (on, beside) = (on_widget(&viewer), beside_widget(&viewer));
    let mut events = Vec::new();
    events.extend(point(&mut viewer, beside, PointerAction::Moved));
    events.extend(point(&mut viewer, on, PointerAction::Moved));
    events.extend(point(&mut viewer, on, PointerAction::Pressed));
    events.extend(point(&mut viewer, on, PointerAction::Released));
    events.extend(point(&mut viewer, beside, PointerAction::Moved));
    events.extend(point(&mut viewer, beside, PointerAction::Pressed));
    events.extend(point(&mut viewer, beside, PointerAction::Released));
    let sites: Vec<(ScriptSite, String)> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let annotation = |trigger, text: &str| (ScriptSite::Annotation(trigger), text.to_owned());
    assert_eq!(
        sites,
        vec![
            annotation(Trigger::Enter, "E"),
            annotation(Trigger::Down, "D"),
            annotation(Trigger::Focus, "Fo"),
            annotation(Trigger::Up, "U"),
            annotation(Trigger::Exit, "X"),
            annotation(Trigger::Blur, "Bl"),
        ],
        "{events:?}"
    );
    let refused: Vec<String> = said(&events)
        .into_iter()
        .filter(|note| note.contains("JavaScript"))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
}

/// The control: with no runner, nothing is handed over and the release says the script was not
/// run, as it did before the runner had a site here.
#[test]
fn with_no_runner_the_scripts_refusal_is_said() {
    let mut viewer = opened(None);
    let on = on_widget(&viewer);
    let mut events = Vec::new();
    events.extend(point(&mut viewer, on, PointerAction::Moved));
    events.extend(point(&mut viewer, on, PointerAction::Pressed));
    events.extend(point(&mut viewer, on, PointerAction::Released));
    let refused = said(&events)
        .into_iter()
        .filter(|note| note.contains("was not done — JavaScript"))
        .count();
    assert!(refused >= 4, "{events:?}");
}

/// A page turn hands the runner the page left's `/C` and then the page reached's `/O`; page one's
/// `/O` was the open sequence's, at the first present, and only once.
#[test]
fn a_page_turn_hands_the_runner_the_close_and_then_the_open() {
    let handed = Handed::default();
    let mut viewer = opened(Some(&handed));
    let at_open: Vec<(ScriptSite, String)> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .drain(..)
        .collect();
    assert_eq!(
        at_open,
        vec![(ScriptSite::Page(PageTrigger::Open), "O1".to_owned())],
        "the open sequence ran page one's /O once"
    );
    let events: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(1))).collect();
    let turned: Vec<(ScriptSite, String)> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        turned,
        vec![
            (ScriptSite::Page(PageTrigger::Close), "C1".to_owned()),
            (ScriptSite::Page(PageTrigger::Open), "O2".to_owned()),
        ],
        "{events:?}"
    );
    assert!(
        !said(&events).iter().any(|note| note.contains("JavaScript")),
        "{events:?}"
    );
}

/// A click on a link whose `/A` is a script hands the runner the link's `/U`, which Table 197's
/// precedence makes the `/A`, and says no refusal of it.
#[test]
fn a_links_click_hands_its_script_to_the_runner() {
    let handed = Handed::default();
    let mut viewer = opened(Some(&handed));
    handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    let on = on_rect(&viewer, [100.0, 300.0, 300.0, 350.0]);
    let mut events = Vec::new();
    events.extend(point(&mut viewer, on, PointerAction::Moved));
    events.extend(point(&mut viewer, on, PointerAction::Pressed));
    events.extend(point(&mut viewer, on, PointerAction::Released));
    let sites: Vec<(ScriptSite, String)> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        sites,
        vec![(ScriptSite::Annotation(Trigger::Up), "L".to_owned())],
        "{events:?}"
    );
    assert!(
        !said(&events).iter().any(|note| note.contains("JavaScript")),
        "{events:?}"
    );
}

/// The outline's one item, whose `/A` is a script.
const OUTLINE_ITEM: pdf_syntax::ObjectId = pdf_syntax::ObjectId::new(8, 0);

/// Activating an outline item whose Table 151 `/A` is a script hands the runner that script at the
/// item's own site, and says no refusal of it (ADR 1904).
#[test]
fn an_outline_items_activation_hands_its_script_to_the_runner() {
    let handed = Handed::default();
    let mut viewer = opened(Some(&handed));
    handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    let events: Vec<Event> = viewer.handle(Command::Activate(OUTLINE_ITEM)).collect();
    let sites: Vec<(ScriptSite, String)> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        sites,
        vec![(
            ScriptSite::Outline {
                number: OUTLINE_ITEM.number,
                generation: OUTLINE_ITEM.generation,
            },
            "B".to_owned()
        )],
        "{events:?}"
    );
    assert!(
        !said(&events).iter().any(|note| note.contains("JavaScript")),
        "{events:?}"
    );
}

/// The control: with no runner the item's script is handed to nothing and the activation says it
/// declined the script.
#[test]
fn with_no_runner_an_outline_items_script_is_refused_out_loud() {
    let mut viewer = opened(None);
    let events: Vec<Event> = viewer.handle(Command::Activate(OUTLINE_ITEM)).collect();
    assert!(
        said(&events).iter().any(
            |note| note.contains("this item asks for something that was not done — JavaScript")
        ),
        "{events:?}"
    );
}

/// A runner that writes the widget's field at every event, which changes what the page draws.
#[derive(Debug)]
struct Writing;

impl ScriptRunner for Writing {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: vec![pdf_model::view::ScriptEdit::Value {
                field: "Name".to_owned(),
                value: event.script.to_owned(),
            }],
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Writers;

impl ScriptRunners for Writers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Writing)
    }
}

/// The ink each render request a pointer message asked for was of.
fn inks(events: &[Event]) -> Vec<u64> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsRender(request) => Some(request.ink),
            _ => None,
        })
        .collect()
}

/// A `/E` script that changes nothing a page draws leaves the page as it was interpreted: the
/// cursor entering the widget asks for no render, where the same entry under a runner that writes
/// the field asks for one of new ink (ADR 1771).
#[test]
fn a_script_that_changes_nothing_drawn_does_not_interpret_the_page_again() {
    let handed = Handed::default();
    let mut viewer = opened(Some(&handed));
    let (on, beside) = (on_widget(&viewer), beside_widget(&viewer));
    point(&mut viewer, beside, PointerAction::Moved);
    let quiet = point(&mut viewer, on, PointerAction::Moved);
    assert!(
        handed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(site, _)| *site == ScriptSite::Annotation(Trigger::Enter)),
        "the /E script was handed over"
    );
    assert_eq!(inks(&quiet), Vec::<u64>::new(), "{quiet:?}");

    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(Writers))))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_pages().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);
    point(&mut viewer, beside, PointerAction::Moved);
    let written = point(&mut viewer, on, PointerAction::Moved);
    assert_eq!(inks(&written).len(), 1, "{written:?}");
}

/// A runner whose every script asks the console to be shown, then cleared.
#[derive(Debug)]
struct Consoling;

impl ScriptRunner for Consoling {
    fn run(&self, _: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: vec![
                pdf_model::view::ScriptEdit::Console(pdf_model::view::ConsoleCommand::Show),
                pdf_model::view::ScriptEdit::Console(pdf_model::view::ConsoleCommand::Clear),
            ],
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Consolers;

impl ScriptRunners for Consolers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Consoling)
    }
}

/// A script's `console.show` and `console.clear` reach the host as `Event::Console`, in the order
/// asked, after the command whose script asked; and nothing the page draws changed (ADR 1771).
#[test]
fn a_scripts_console_requests_reach_the_host_in_order() {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(Consolers))))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_pages().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);
    let (on, beside) = (on_widget(&viewer), beside_widget(&viewer));
    point(&mut viewer, beside, PointerAction::Moved);
    let entered = point(&mut viewer, on, PointerAction::Moved);
    let asked: Vec<pdf_model::view::ConsoleCommand> = entered
        .iter()
        .filter_map(|event| match event {
            Event::Console { document, request } if *document == DOCUMENT => Some(request.command),
            _ => None,
        })
        .collect();
    assert_eq!(
        asked,
        vec![
            pdf_model::view::ConsoleCommand::Show,
            pdf_model::view::ConsoleCommand::Clear
        ],
        "{entered:?}"
    );
    assert_eq!(inks(&entered), Vec::<u64>::new(), "{entered:?}");
}

/// Every key state a runner was handed at an event.
type KeysSeen = Arc<Mutex<Vec<pdf_model::view::Keys>>>;

/// A runner that records the keys each event carried.
#[derive(Debug)]
struct KeyReading(KeysSeen);

impl ScriptRunner for KeyReading {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.keys);
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct KeyReaders(KeysSeen);

impl ScriptRunners for KeyReaders {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(KeyReading(Arc::clone(&self.0)))
    }
}

/// The keys a host last sent are what a script reads at the event the pointer raises next, and
/// in a document opened after they were sent (ADR 1771).
#[test]
fn a_script_reads_the_keys_the_host_last_sent() {
    let seen = KeysSeen::default();
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(KeyReaders(
            Arc::clone(&seen),
        )))))
        .for_each(drop);
    let held = pdf_model::view::Keys {
        shift: true,
        modifier: true,
        arrows: false,
    };
    viewer.handle(Command::Keys(held)).for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: two_pages().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);
    let (on, beside) = (on_widget(&viewer), beside_widget(&viewer));
    point(&mut viewer, beside, PointerAction::Moved);
    seen.lock().unwrap_or_else(PoisonError::into_inner).clear();
    point(&mut viewer, on, PointerAction::Moved);
    viewer
        .handle(Command::Keys(pdf_model::view::Keys::default()))
        .for_each(drop);
    point(&mut viewer, beside, PointerAction::Moved);
    let read: Vec<pdf_model::view::Keys> =
        seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(read, vec![held, pdf_model::view::Keys::default()]);
}

/// Two pages, the first carrying a link whose `/A` is a script that executes the outline's one
/// item, whose `/A` goes to page two and then runs a script.
fn executed_item() -> Vec<u8> {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [5 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [100 300 300 350] /A {} >>",
            script("this.bookmarkRoot.children[0].execute\\(\\);")
        ),
        "<< /Type /Outlines /First 7 0 R /Last 7 0 R /Count 1 >>".to_owned(),
        format!(
            "<< /Title (Totals) /Parent 6 0 R /A << /S /GoTo /D [4 0 R /Fit] /Next {} >> >>",
            script("B")
        ),
    ];
    written(&bodies)
}

/// A runner that records what it is handed and, where a script spells `execute`, executes the
/// outline item `executed_item` holds, as the engine's `Bookmark.execute()` would.
#[derive(Debug)]
struct Executing(Handed);

impl ScriptRunner for Executing {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((event.site, event.script.to_owned()));
        let edits = if event.script.contains("execute") {
            vec![pdf_model::view::ScriptEdit::Bookmark {
                number: 7,
                generation: 0,
            }]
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
struct Executors(Handed);

impl ScriptRunners for Executors {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Executing(Arc::clone(&self.0)))
    }
}

/// A script's `Bookmark.execute()` is carried out as a click on the item: its `/A` chain's go-to
/// turns the page and its script reaches the runner at the item's own site (ADR 1934).
#[test]
fn an_executed_outline_item_is_activated_as_a_click_activates_it() {
    let handed = Handed::default();
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Scripts(Scripting::Run(Arc::new(Executors(
            Arc::clone(&handed),
        )))))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: executed_item().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Presented).for_each(drop);
    handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    let on = on_rect(&viewer, [100.0, 300.0, 300.0, 350.0]);
    let mut events = Vec::new();
    events.extend(point(&mut viewer, on, PointerAction::Moved));
    events.extend(point(&mut viewer, on, PointerAction::Pressed));
    events.extend(point(&mut viewer, on, PointerAction::Released));
    let sites: Vec<ScriptSite> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(site, _)| *site)
        .collect();
    assert_eq!(
        sites,
        vec![
            ScriptSite::Annotation(Trigger::Up),
            ScriptSite::Outline {
                number: 7,
                generation: 0
            }
        ],
        "{events:?}"
    );
    assert!(
        matches!(
            viewer.query(Query::CurrentPage),
            Answer::Page { index: 1, .. }
        ),
        "the item's go-to turned the page: {events:?}"
    );
}

/// A press on what no event or field reaches says why it did nothing, at the level that runs no
/// scripts too: Table 31's sentence on an annotation written into `/Annots` as a dictionary, and
/// §12.7.3's on a widget in a document whose catalog names no interactive form — each once, and
/// nothing at all for a press beside both (ADR 1970).
#[test]
fn a_press_on_what_nothing_reaches_says_why_once() {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R \
         << /Type /Annot /Subtype /Square /F 4 /Rect [100 300 300 350] >>] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /F 4 /P 3 0 R \
         /Rect [100 100 300 150] >>"
            .to_owned(),
    ];
    // Off, and then a level that runs scripts, where the page's open has said both already.
    for runs in [false, true] {
        let mut viewer = Viewer::new(800, 1000, 1.0);
        let mut events = Vec::new();
        if runs {
            let handed = Handed::default();
            events.extend(
                viewer.handle(Command::Scripts(Scripting::Run(Arc::new(Recorders(
                    handed,
                ))))),
            );
        }
        events.extend(viewer.handle(Command::Open {
            id: DOCUMENT,
            bytes: written(&bodies).into(),
            password: None,
            fragment: None,
        }));
        events.extend(viewer.handle(Command::Presented));
        let (widget, direct, beside) = (
            on_widget(&viewer),
            on_rect(&viewer, [100.0, 300.0, 300.0, 350.0]),
            beside_widget(&viewer),
        );
        for at in [beside, widget, widget, direct, direct] {
            events.extend(point(&mut viewer, at, PointerAction::Pressed));
            events.extend(point(&mut viewer, at, PointerAction::Released));
        }
        let said = said(&events);
        let about = |needle: &str| said.iter().filter(|line| line.contains(needle)).count();
        assert_eq!(
            about("names no interactive form dictionary"),
            1,
            "runs {runs}: {said:#?}"
        );
        assert_eq!(about("Table 31 says"), 1, "runs {runs}: {said:#?}");
    }
}
