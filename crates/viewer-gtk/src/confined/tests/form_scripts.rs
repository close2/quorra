//! An XFA form's scripts through the confined worker, run by this side's runner against the
//! worker's form, beside the in-process viewer given the same commands (ADR 5501).

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use pdf_model::view::{QualifiedName, ScriptRunner};
use pdf_script_worker::ScriptWorker;
use viewer_core::{Command, Committing, Edit, Entered, ScriptRunners, Scripting, Viewer};

use super::filling::{give, settled};
use super::{a_window_confined, nothing_restricted, turn_until, written};
use crate::worker_programs;

/// A hybrid form of one subform `form1` (ISO 32000-2 §12.7.9, XFA 3.3): the input `Units`;
/// `Total`, whose `FormCalc` calculation is `Units * 2`; and `Mark`, whose JavaScript calculation
/// assigns `Units`' value to `Echo` through its raw value.
fn a_hybrid_form() -> Vec<u8> {
    let template = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
        <subform name=\"form1\">\
        <field name=\"Units\"><ui><textEdit/></ui><value><text/></value></field>\
        <field name=\"Total\"><ui><textEdit/></ui><value><text/></value>\
        <calculate><script>Units * 2</script></calculate></field>\
        <field name=\"Echo\"><ui><textEdit/></ui><value><text/></value></field>\
        <field name=\"Mark\"><ui><textEdit/></ui><value><text/></value>\
        <calculate><script contentType=\"application/x-javascript\">\
        Echo.rawValue = Units.rawValue; 1</script></calculate></field>\
        </subform></template>";
    let datasets = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
        <xfa:data><form1><Units>1</Units></form1></xfa:data></xfa:datasets>";
    let named = ["Units", "Total", "Echo", "Mark"];
    let stream = |text: &str| {
        format!(
            "<< /Length {} >>\nstream\n{text}\nendstream",
            text.len().saturating_add(1)
        )
    };
    let kids: Vec<String> = (0..named.len())
        .map(|at| format!("{} 0 R", at.saturating_add(7)))
        .collect();
    let kids = kids.join(" ");
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /XFA [(template) 5 0 R (datasets) 6 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
             /Annots [{kids}] >>"
        ),
        format!("<< /T (form1[0]) /Kids [{kids}] >>"),
        stream(template),
        stream(datasets),
    ];
    let mut y = 340_u32;
    for name in named {
        bodies.push(format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /Parent 4 0 R /T ({name}[0]) /P 3 0 R \
             /V () /Rect [20 {y} 220 {}] /F 4 /DA (/Helv 12 Tf 0 g) >>",
            y.saturating_add(20)
        ));
        y = y.saturating_sub(40);
    }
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

/// A deadline, a wall and a sequence budget no run of this test is meant to reach.
const OUT_OF_THE_WAY: Duration = Duration::from_mins(1);

/// The runners a level that runs scripts makes, `viewer_host::scripting`'s worker, with its
/// deadline and its wall out of the way (ADR 5014).
///
/// The test asks whether the worker's form and the in-process one agree, and a run's clocks made
/// the answer a measure of the machine: on a loaded one, a calculation's questions crossing to the
/// worker's form and back outlasted `pdf_script_worker::DEADLINE` or the form realm's wall, the run
/// was stopped, the activation kept nothing it had calculated, and the window never heard `Total`.
/// The view state's one-second sequence budget is the third clock, and [`unhurried`] states it
/// out of the way too (ADRs 7333, 7389).
#[derive(Debug)]
struct Unhurried;

impl ScriptRunners for Unhurried {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(
            ScriptWorker::with_program(worker_programs::require(&worker_programs::SCRIPT))
                .with_deadline(OUT_OF_THE_WAY)
                .with_wall(OUT_OF_THE_WAY),
        )
    }
}

/// Sequences held to [`OUT_OF_THE_WAY`] and scripts run by [`Unhurried`]'s runners: the commands
/// both sides are given after the open.
pub(super) fn unhurried() -> [Command; 2] {
    [
        Command::SequenceBudget(OUT_OF_THE_WAY),
        Command::Scripts(Scripting::Run(Arc::new(Unhurried))),
    ]
}

/// `Units` typed as `21` and committed, as the window's entry sends them.
fn typing() -> Vec<Command> {
    let units = QualifiedName::from("form1[0].Units[0]");
    vec![
        Command::Edit(Edit::SetField {
            field: units.clone(),
            value: Entered::Text("21".to_owned()),
        }),
        Command::CommitField {
            field: units,
            by: Committing::Enter,
        },
    ]
}

/// The value the field `form1[0].<short>[0]` holds, as `Query::Fields` answered it.
fn value_of(fields: &[viewer_core::FormField], short: &str) -> Option<String> {
    let qualified = format!("form1[0].{short}[0]");
    fields
        .iter()
        .find(|field| field.name.qualified == qualified)
        .and_then(|field| field.value.as_ref())
        .map(|shown| shown.text.clone())
}

/// **A form's calculations run through the worker as in process** (ADR 5501): with scripts run
/// the confined window's runner runs `Total`'s `FormCalc` and `Mark`'s JavaScript, asking the
/// worker's form what each reads and telling it what each assigns, and the fields the courier
/// hears afterwards are the in-process viewer's, given the same document, runners and keystrokes.
/// Both sides open the document with scripts off and are then given [`unhurried`], so that no run
/// on either side is under a deadline a loaded machine can reach (ADR 7333).
#[gtk4::test]
fn a_form_s_calculations_through_the_worker_are_the_in_process_ones() {
    worker_programs::require(&worker_programs::SCRIPT);
    let bytes = a_hybrid_form();
    let path = written("xfa-calculated", &bytes);
    let window = a_window_confined(&path, None, nothing_restricted());
    settled(&window);
    for command in unhurried().into_iter().chain(typing()) {
        window.borrow_mut().dispatch(command);
    }
    turn_until(&window, "heard Total calculated from Units", |window| {
        value_of(&viewer_host::form::fields(&window.heard), "Total").as_deref() == Some("42")
    });
    settled(&window);

    // The same viewport as the window's, so that each widget's quad in device pixels is too.
    let (width, height, scale) = window
        .borrow()
        .viewport
        .expect("the window was sized before it settled");
    let mut viewer = Viewer::new(width, height, scale);
    give(
        &mut viewer,
        [
            Command::Restrict(viewer_core::RestrictionScope::Window(
                viewer_core::RestrictionPolicy::uniform(viewer_core::RestrictionLevel::Off),
            )),
            Command::Open {
                id: viewer_core::DocumentId(1),
                bytes: bytes.into(),
                password: None,
                fragment: None,
            },
        ]
        .into_iter()
        .chain(unhurried())
        .chain(typing())
        .collect(),
    );
    let ours = viewer_host::form::fields(&viewer);
    assert_eq!(
        value_of(&ours, "Echo").as_deref(),
        Some("21"),
        "the in-process JavaScript assigned Echo"
    );
    assert_eq!(viewer_host::form::fields(&window.borrow().heard), ours);
    let _ = std::fs::remove_file(&path);
}
