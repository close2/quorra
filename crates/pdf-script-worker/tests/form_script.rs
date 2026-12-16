//! A hybrid form's calculations, `FormCalc` and JavaScript, run in the confined worker, through the
//! view state a host supplied a runner to, and answer the form's questions from the host's side of
//! the pipe (XFA 3.3 pages 379–380 and 641–642; ADRs 2524, 2545).
//!
//! The form is a real hybrid file; the path is the real one — the view state activates, the
//! runner starts `pdf-script-worker` at the first script, the worker confines itself and evaluates
//! with `pdf_formcalc` or in its form's JavaScript realm, and every path, value and assignment
//! crosses the pipe as a question.

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    reason = "a test asserts, and a failed assertion is its report"
)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use pdf_model::view::{Entered, FormOverride, FormOverrideMode, ScriptRunner, ViewState};
use pdf_script_worker::{Cause, ScriptWorker};
use pdf_syntax::Document;

/// The worker program Cargo built beside this test.
const WORKER: &str = env!("CARGO_BIN_EXE_pdf-script-worker");

/// A deadline no run of these tests is meant to reach.
const OUT_OF_THE_WAY: Duration = Duration::from_mins(1);

/// A field with a text value, a text edit, and the automation elements `inside` states.
fn field(name: &str, inside: &str) -> String {
    format!("<field name=\"{name}\"><ui><textEdit/></ui><value><text/></value>{inside}</field>")
}

/// A `calculate` element running `script`, with the `override` the attribute text states.
fn calculate(script: &str, attributes: &str) -> String {
    format!("<calculate {attributes}><script>{script}</script></calculate>")
}

/// A `calculate` element running `script` as JavaScript (page 106's `contentType`), with the
/// `override` the attribute text states.
fn javascript(script: &str, attributes: &str) -> String {
    format!(
        "<calculate {attributes}><script contentType=\"application/x-javascript\">{script}\
         </script></calculate>"
    )
}

/// A hybrid form: one subform `form1` of `template`, a widget and a data value for every field
/// of `values`, each at `form1[0].<name>[0]`.
fn document(template: &str, values: &[(&str, &str)]) -> Document {
    let stream = |text: &str| {
        format!(
            "<< /Length {} >>\nstream\n{text}\nendstream",
            text.len().saturating_add(1)
        )
    };
    let template = format!(
        "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
         <subform name=\"form1\">{template}</subform></template>"
    );
    let mut data = String::new();
    for (name, value) in values {
        let _ = write!(data, "<{name}>{value}</{name}>");
    }
    let datasets = format!(
        "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data><form1>\
         {data}</form1></xfa:data></xfa:datasets>"
    );
    let widgets: Vec<String> = (0..values.len())
        .map(|i| format!("{} 0 R", i.saturating_add(7)))
        .collect();
    let widgets = widgets.join(" ");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /XFA [(template) 5 0 R (datasets) 6 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [{widgets}] >>"),
        format!("<< /T (form1[0]) /Kids [{widgets}] >>"),
        stream(&template),
        stream(&datasets),
    ];
    for (index, (name, value)) in values.iter().enumerate() {
        let y = 700_usize.saturating_sub(30_usize.saturating_mul(index));
        objects.push(format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /Parent 4 0 R /T ({name}[0]) /P 3 0 R \
             /V ({value}) /Rect [72 {y} 300 {}] /DA (/Helv 10 Tf 0 g) >>",
            y.saturating_add(20)
        ));
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let _ = write!(
        out,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// The PDF field name of `short`, a template name under `form1`.
fn name(short: &str) -> String {
    format!("form1[0].{short}[0]")
}

/// A view state of `document` that runs its scripts in `worker`.
fn view_with(document: &Document, worker: &Arc<ScriptWorker>) -> ViewState {
    let mut view = ViewState::of(document);
    let runner: Arc<dyn ScriptRunner> = worker.clone();
    view.run_scripts_with(Some(runner));
    view
}

/// [`view_with`], its sequences held to [`OUT_OF_THE_WAY`] rather than the second a window's are
/// (ADR 3469's `hold_sequences_to`), for a test of a bound that is not the clock.
///
/// A run of ten thousand questions crosses the pipe twenty thousand times, and at a load of a
/// hundred, or eight such runs on one processor, that took longer than the sequence's second: the
/// clock stopped the activation before the bound under test was reached, and the report named the
/// clock instead (ADR 4998). The bound under test is a count, so the test that reads it must not be
/// raced by a clock.
fn view_off_the_clock(document: &Document, worker: &Arc<ScriptWorker>) -> ViewState {
    let mut view = view_with(document, worker);
    view.hold_sequences_to(OUT_OF_THE_WAY);
    view
}

fn shown(view: &ViewState, document: &Document, short: &str) -> Option<String> {
    view.field_value(document, name(short)).map(|v| v.text)
}

/// The merge's calculations run in the worker, which is confined, and what they computed is in the
/// view state as a typed value is.
#[test]
fn a_merge_runs_the_calculations_in_the_confined_worker() {
    let template = [
        field("Units", ""),
        field("Price", ""),
        field("Total", &calculate("Units * Price", "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "3"), ("Price", "4"), ("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);

    assert!(view.activate_form_on_merge(&document), "a value changed");
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("12"));
    assert_eq!(worker.spawns(), 1, "one worker serves the whole activation");
    let confinement = worker.confinement().expect("a worker is running");
    assert!(confinement.is_enforced(), "{confinement:?}");

    // A person's entry into an input runs the calculation that reads it, in the same worker.
    assert!(view.set_field(&document, name("Units"), &Entered::Text("5".to_owned())) > 0);
    view.commit_field(&document, name("Units"));
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("20"));
    assert_eq!(worker.spawns(), 1);
}

/// A JavaScript calculation runs in the same confined worker, reads its inputs by their naked
/// names and `rawValue` (pages 106 and 413), and is run again at a person's entry (page 379).
#[test]
fn a_javascript_calculation_runs_in_the_confined_worker() {
    let template = [
        field("Units", ""),
        field("Price", ""),
        field("Total", &javascript("Units.rawValue * Price.rawValue", "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "3"), ("Price", "4"), ("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);

    assert!(
        view.activate_form_on_merge(&document),
        "{:?}",
        view.script_reports()
    );
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("12"));
    let confinement = worker.confinement().expect("a worker is running");
    assert!(confinement.is_enforced(), "{confinement:?}");

    assert!(view.set_field(&document, name("Units"), &Entered::Text("5".to_owned())) > 0);
    view.commit_field(&document, name("Units"));
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("20"));
    assert_eq!(worker.spawns(), 1, "one worker serves both languages' runs");
}

/// A container object's child is a path from that container, which the worker asks the host for
/// as one (page 107's `resolveNode` of a node, the basic references of page 90), and an assignment
/// to a container's `rawValue` is an assignment the host's form makes.
#[test]
fn a_child_of_a_container_object_is_resolved_from_it_by_the_host() {
    let script = "var form = xfa.resolveNode(\"form1\");\n\
                  form.Price.rawValue = 7;\n\
                  form.Units.rawValue * form.Price.rawValue";
    let template = [
        field("Units", ""),
        field("Price", ""),
        field("Total", &javascript(script, "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "3"), ("Price", "4"), ("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    assert!(
        view.activate_form_on_merge(&document),
        "{:?}",
        view.script_reports()
    );
    assert_eq!(shown(&view, &document, "Price").as_deref(), Some("7"));
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("21"));
}

/// The plant of ADR 2545's carrying: a JavaScript calculation that never ends, run at a person's
/// entry, is stopped in the worker by the budget of a field's event (page 380's means of ending a
/// seemingly infinite loop), the activation's calculated values are dropped, the person's entry is
/// kept, and the report names the limit the stopped run spent past. The worker is not lost: the realm stopped
/// the script, and the next run is served by the same process.
#[test]
fn a_javascript_calculation_that_never_ends_is_stopped_and_the_entry_is_kept() {
    for script in [
        "for (;;) {}",
        "var n = 0; while (true) { for (var i = 0; i &lt; 1000000; i++) { n += i; } }",
        "function f() { return f() + 1; } f()",
        "for (var i = 0; i &lt; 90000; i++) { for (var j = 0; j &lt; 90000; j++) {} }",
    ] {
        let template = [
            field("Units", ""),
            field("Double", &javascript("Units.rawValue * 2", "")),
            field("Total", &javascript(script, "")),
        ]
        .concat();
        let document = document(&template, &[("Units", "3"), ("Double", ""), ("Total", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        let started = std::time::Instant::now();
        view.activate_form_on_merge(&document);
        assert!(view.set_field(&document, name("Units"), &Entered::Text("5".to_owned())) > 0);
        view.commit_field(&document, name("Units"));
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert_eq!(
            shown(&view, &document, "Units").as_deref(),
            Some("5"),
            "{script}: the person's entry is kept"
        );
        assert_eq!(
            shown(&view, &document, "Total").as_deref(),
            Some(""),
            "{script}"
        );
        assert_eq!(
            shown(&view, &document, "Double").as_deref(),
            Some(""),
            "{script}: what the stopped activation calculated is dropped"
        );
        let said = view.script_reports().join("\n");
        assert!(
            said.contains("the activation ended after")
                && said.contains("(the script was stopped: "),
            "{script}: the activation's sentence quotes the run's own stop: {said}"
        );
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
        assert_eq!(worker.spawns(), 1, "{script}");
    }
}

/// A form's JavaScript is held to the wall its host states, as a field event's is (ADRs 5014,
/// 7333): twenty thousand loop steps, some 400 ms of a debug worker's time and well inside the
/// activation's steps, finish under a wall out of the way and are stopped under one of a
/// millisecond. The form realm was built under a field event's 100 ms whatever the host stated,
/// so the first half failed there.
#[test]
fn a_form_s_javascript_is_held_to_the_wall_its_host_states() {
    let script = "var n = 0; for (var i = 0; i &lt; 20; i++) { for (var j = 0; j &lt; 1000; j++) \
                  { n += j; } } n";
    let template = [field("Units", ""), field("Total", &javascript(script, ""))].concat();
    let document = document(&template, &[("Units", "3"), ("Total", "")]);
    for (wall, expected) in [
        (OUT_OF_THE_WAY, Some("9990000")),
        (Duration::from_millis(1), Some("")),
    ] {
        let worker = Arc::new(
            ScriptWorker::with_program(WORKER)
                .with_deadline(OUT_OF_THE_WAY)
                .with_wall(wall),
        );
        let mut view = view_off_the_clock(&document, &worker);
        view.activate_form_on_merge(&document);
        let said = view.script_reports().join("\n");
        assert_eq!(
            shown(&view, &document, "Total").as_deref(),
            expected,
            "under a wall of {wall:?}: {said}"
        );
        if wall < OUT_OF_THE_WAY {
            assert!(
                said.contains("on a run that was stopped (")
                    && said.contains("its wall-time budget of 1 ms"),
                "the activation names the wall that ended it: {said}"
            );
            assert!(!said.contains("steps limit"), "and not its steps: {said}");
        }
    }
}

/// An activation a run's deadline ends names the deadline (ADR 7390): the worker is killed, and
/// the activation's sentence quotes the run's, which says how long the worker was given. It said
/// "ended on its steps limit" for a run that had spent none, because a run a clock stops comes
/// back past the steps it was handed.
///
/// **Nothing but the deadline can end this run, whatever the machine** (ADR 7477). The script is
/// 10^18 callbacks inside nested `map` calls, which is ADR 1590's named gap: inside one native call
/// no slice yields, so neither the engine's wall nor its steps are looked at, and every call stays
/// under its loop, recursion and element limits. So the worker answers nothing until it is killed,
/// and the deadline need not be shorter than any piece of work to be the bound that ended it.
#[test]
fn an_activation_a_run_s_deadline_ends_names_the_deadline() {
    let endless = "var a = new Array(1000000).fill(0); a.map(function () { return a.map(function \
                   () { return a.map(function () { return 0; }).length; }).length; }).length";
    let template = [field("Units", ""), field("Total", &javascript(endless, ""))].concat();
    let document = document(&template, &[("Units", "3"), ("Total", "")]);
    let worker = Arc::new(
        ScriptWorker::with_program(WORKER)
            .with_deadline(Duration::from_millis(1))
            .with_wall(OUT_OF_THE_WAY),
    );
    let mut view = view_off_the_clock(&document, &worker);
    view.activate_form_on_merge(&document);
    let said = view.script_reports().join("\n");
    assert_eq!(
        shown(&view, &document, "Total").as_deref(),
        Some(""),
        "{said}"
    );
    assert!(
        said.contains("on a run that was stopped (")
            && said.contains("its worker had not answered after 1 ms and was stopped"),
        "the activation names the deadline that ended it: {said}"
    );
    assert!(!said.contains("steps limit"), "and not its steps: {said}");
}

/// With no runner supplied, which is the level `off`, no worker starts and nothing is calculated.
#[test]
fn without_a_runner_nothing_runs_and_nothing_starts() {
    let template = [
        field("Units", ""),
        field("Total", &calculate("Units * 2", "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "3"), ("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER));
    let mut view = ViewState::of(&document);
    assert!(!view.activate_form_on_merge(&document));
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some(""));
    assert_eq!(worker.spawns(), 0);
}

/// Page 642: a person's entry into a calculated field is a message for the host to present, an
/// error where the calculation's `override` is `error` (the entry is replaced) and a warning where
/// it is `warning` (the entry stands); `ignore` and `disabled` ask for none.
#[test]
fn an_entry_into_a_calculated_field_is_flagged_for_the_host_by_its_override() {
    for (attributes, flagged, shown_after) in [
        ("override=\"error\"", Some(FormOverrideMode::Error), "6"),
        ("", Some(FormOverrideMode::Error), "6"),
        (
            "override=\"warning\"",
            Some(FormOverrideMode::Warning),
            "99",
        ),
        ("override=\"ignore\"", None, "6"),
        ("override=\"disabled\"", None, "99"),
    ] {
        let template = [
            field("Units", ""),
            field("Total", &calculate("Units * 2", attributes)),
        ]
        .concat();
        let document = document(&template, &[("Units", "3"), ("Total", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        assert!(
            view.take_form_overrides().is_empty(),
            "a merge enters nothing"
        );

        assert!(view.set_field(&document, name("Total"), &Entered::Text("99".to_owned())) > 0);
        view.commit_field(&document, name("Total"));
        assert_eq!(
            view.take_form_overrides(),
            flagged
                .map(|mode| FormOverride {
                    field: name("Total"),
                    mode
                })
                .into_iter()
                .collect::<Vec<_>>(),
            "{attributes:?}"
        );
        assert_eq!(
            shown(&view, &document, "Total").as_deref(),
            Some(shown_after),
            "{attributes:?}"
        );
    }
}

/// A script that puts more questions than a run may is ended by the host with the error the
/// refusal is: the script is the one that cannot spend the pipe, and the form is never grown.
#[test]
fn a_script_that_puts_too_many_questions_is_ended_with_a_sentence() {
    let script = "var i = 0\nwhile (i &lt; 20000) do\ni = i + 1\n$ = i\nendwhile\n$";
    let template = field("Total", &calculate(script, ""));
    let document = document(&template, &[("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_off_the_clock(&document, &worker);
    view.activate_form_on_merge(&document);
    let said = view.script_reports().join("\n");
    assert!(said.contains("more than 10000 questions"), "{said}");
    // The host's bound is a refusal of the question, told as one, and not a construct this
    // program lacks (ADR 8153).
    assert!(said.contains("question was refused"), "{said}");
    assert!(!said.contains("is not evaluated by this program"), "{said}");
    assert_eq!(
        worker.spawns(),
        1,
        "the worker was not lost: it was told no"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// A run that reaches the deadline loses its worker, the activation ends there, and the next run
/// starts another worker.
#[test]
fn a_run_past_the_deadline_loses_its_worker_and_the_next_run_starts_another() {
    let script = "var i = 0\nwhile (i &lt; 20000) do\ni = i + 1\n$ = i\nendwhile\n$";
    let template = field("Total", &calculate(script, ""));
    let document = document(&template, &[("Total", "")]);
    let worker =
        Arc::new(ScriptWorker::with_program(WORKER).with_deadline(Duration::from_millis(30)));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    let deaths = worker.deaths();
    assert_eq!(deaths.len(), 1, "{:?}", view.script_reports());
    assert!(matches!(deaths[0].cause, Cause::Deadline(_)), "{deaths:?}");
    view.activate_form_on_merge(&document);
    assert_eq!(worker.spawns(), 2, "the next run started another worker");
}

/// A script that builds a megabyte and assigns it again and again is held by the activation's
/// limit on assigned text (ADR 2507), which a conversation does not move: the host's `Form`
/// charges every assignment, so the worker is no way round it.
#[test]
fn a_script_that_assigns_megabytes_is_held_to_the_activations_text_limit() {
    let script = "var s = \"x\"\nvar i = 0\nwhile (i &lt; 20) do\ns = Concat(s, s)\ni = i + 1\nendwhile\n\
                  var j = 0\nwhile (j &lt; 200) do\n$ = s\nj = j + 1\nendwhile\n$";
    let template = field("Total", &calculate(script, ""));
    let document = document(&template, &[("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    let said = view.script_reports().join("\n");
    assert!(
        said.contains("bytes limit") || said.contains("ran out of room for text"),
        "{said}"
    );
    assert!(!said.contains("is not evaluated by this program"), "{said}");
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some(""));
}

/// A runner that spends a fixed time on each form script before handing it to the worker, as a
/// hostile form of many calculations each just under the deadline does.
#[derive(Debug)]
struct Slow {
    inner: Arc<ScriptWorker>,
    each: Duration,
}

impl ScriptRunner for Slow {
    fn run(&self, event: &pdf_model::view::ScriptEvent<'_>) -> pdf_model::view::ScriptResult {
        self.inner.run(event)
    }

    fn run_form_script(
        &self,
        form: &mut pdf_model::xfa::Form<'_>,
        node: usize,
        language: pdf_model::xfa::FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> pdf_model::xfa::Ran {
        std::thread::sleep(self.each);
        self.inner
            .run_form_script(form, node, language, script, steps_left)
    }
}

/// Many runs, each far under the deadline of one, are held to the sequence budget together: the
/// activation stops, every value it calculated is dropped and the report says it was the clock
/// (ADR 2525).
#[test]
fn many_runs_each_under_the_deadline_are_held_to_the_sequence_budget() {
    for language in [calculate, javascript] {
        held_to_the_sequence_budget(language);
    }
}

/// The sequence budget's test for the calculations `language` writes.
fn held_to_the_sequence_budget(language: fn(&str, &str) -> String) {
    let template: String = (0..20)
        .map(|i| field(&format!("C{i}"), &language("1", "")))
        .collect();
    let names: Vec<String> = (0..20).map(|i| format!("C{i}")).collect();
    let values: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "")).collect();
    let document = document(&template, &values);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = ViewState::of(&document);
    let slow: Arc<dyn ScriptRunner> = Arc::new(Slow {
        inner: worker,
        each: Duration::from_millis(150),
    });
    view.run_scripts_with(Some(slow));

    let started = std::time::Instant::now();
    assert!(!view.activate_form_on_merge(&document), "nothing is kept");
    let took = started.elapsed();
    assert!(
        took < Duration::from_secs(3),
        "twenty runs of 150 ms were stopped at the budget, not after {took:?}"
    );
    for short in &names {
        assert_eq!(
            shown(&view, &document, short).as_deref(),
            Some(""),
            "{short}"
        );
    }
    let said = view.script_reports().join("\n");
    assert!(said.contains("ran longer than their budget"), "{said}");
    assert!(
        said.contains(
            "on a run that was stopped (the scripts' sequence budget of 1000 ms was \
                       spent before it ran)"
        ),
        "the activation names the sequence budget that ended it (ADR 7390): {said}"
    );
}

/// An activation the sequence clock stops still says what the scripts it had already run ended
/// with: the first calculation runs and throws, the clock refuses the second, and the report
/// carries the first one's sentence beside the clock's (ADR 5015).
#[test]
fn an_activation_the_clock_stops_keeps_the_sentence_a_script_it_ran_ended_with() {
    let throws = javascript("throw new Error('the calculation said this itself');", "");
    let template = [field("A", &throws), field("B", &throws)].concat();
    let document = document(&template, &[("A", ""), ("B", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = ViewState::of(&document);
    let slow: Arc<dyn ScriptRunner> = Arc::new(Slow {
        inner: worker,
        each: Duration::from_millis(150),
    });
    view.run_scripts_with(Some(slow));
    view.hold_sequences_to(Duration::from_millis(100));

    view.activate_form_on_merge(&document);
    let said = view.script_reports().join("\n");
    assert!(said.contains("ran longer than their budget"), "{said}");
    assert!(
        said.contains("the calculation said this itself"),
        "the first run's sentence is kept: {said}"
    );
}

/// Page 642: a person's entry made before the merge ran — the runner arrived late, as at `ask` — is
/// kept where the calculation's `override` is `warning`, and replaced where it is `error`, as it
/// would have been had the merge come first.
#[test]
fn an_entry_made_before_a_late_merge_is_treated_as_an_entry() {
    for (attributes, shown_after, flagged) in [
        (
            "override=\"warning\"",
            "99",
            Some(FormOverrideMode::Warning),
        ),
        ("override=\"error\"", "6", Some(FormOverrideMode::Error)),
        ("override=\"disabled\"", "99", None),
    ] {
        let template = [
            field("Units", ""),
            field("Total", &calculate("Units * 2", attributes)),
        ]
        .concat();
        let document = document(&template, &[("Units", "3"), ("Total", "")]);
        let mut view = ViewState::of(&document);
        assert!(view.set_field(&document, name("Total"), &Entered::Text("99".to_owned())) > 0);
        view.commit_field(&document, name("Total"));
        assert_eq!(shown(&view, &document, "Total").as_deref(), Some("99"));

        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let runner: Arc<dyn ScriptRunner> = worker;
        view.run_scripts_with(Some(runner));
        view.activate_form_on_merge(&document);
        assert_eq!(
            shown(&view, &document, "Total").as_deref(),
            Some(shown_after),
            "{attributes}"
        );
        assert_eq!(
            view.take_form_overrides(),
            flagged
                .map(|mode| FormOverride {
                    field: name("Total"),
                    mode
                })
                .into_iter()
                .collect::<Vec<_>>(),
            "{attributes}"
        );
    }
}

/// A late merge over many entered fields is one sequence: the entries it re-raises share the
/// merge's budget and do not each begin another (ADR 2525).
#[test]
fn a_late_merge_and_its_entries_share_one_sequence_budget() {
    let count = 12;
    let names: Vec<String> = (0..count).map(|i| format!("C{i}")).collect();
    let template: String = names
        .iter()
        .map(|n| field(n, &calculate("1", "override=\"warning\"")))
        .collect();
    let values: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "")).collect();
    let document = document(&template, &values);
    let mut view = ViewState::of(&document);
    for short in &names {
        assert!(view.set_field(&document, name(short), &Entered::Text("9".to_owned())) > 0);
        view.commit_field(&document, name(short));
    }
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let slow: Arc<dyn ScriptRunner> = Arc::new(Slow {
        inner: worker,
        each: Duration::from_millis(150),
    });
    view.run_scripts_with(Some(slow));

    let started = std::time::Instant::now();
    view.activate_form_on_merge(&document);
    let took = started.elapsed();
    assert!(
        took < Duration::from_millis(2500),
        "the merge and twelve re-raised entries shared one budget of a second, not {took:?}"
    );
    for short in &names {
        assert_eq!(
            shown(&view, &document, short).as_deref(),
            Some("9"),
            "{short}"
        );
    }
}

/// An `event` element of `activity` running `script` as JavaScript (page 106's `contentType`).
fn javascript_event(activity: &str, script: &str) -> String {
    format!(
        "<event activity=\"{activity}\"><script contentType=\"application/x-javascript\">\
         {script}</script></event>"
    )
}

/// XFA 3.3 pages 390–391: the focus reaching a field runs its `enter` event in the confined
/// worker, and a value the event sets wakes the calculation that reads it (page 379).
#[test]
fn an_enter_event_runs_in_the_confined_worker_and_wakes_a_calculation() {
    let template = [
        field("Units", &javascript_event("enter", "this.rawValue = 4;")),
        field("Double", &javascript("Units.rawValue * 2", "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "1"), ("Double", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert_eq!(shown(&view, &document, "Double").as_deref(), Some("2"));
    assert!(view.activate_form_on_enter(&document, (&name("Units"), None), None));
    assert_eq!(shown(&view, &document, "Units").as_deref(), Some("4"));
    assert_eq!(shown(&view, &document, "Double").as_deref(), Some("8"));
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// The plant: an `exit` event that never ends, raised after the commit a loss of focus makes, as
/// `viewer-core` raises it. The worker stops it within the activation's budget, the person's entry
/// stands, and what the stopped activation set is dropped.
#[test]
fn an_exit_event_that_never_ends_is_stopped_and_the_entry_is_kept() {
    for script in [
        "Other.rawValue = 9; for (;;) {}",
        "Other.rawValue = 9; function f() { return f() + 1; } f()",
        "Other.rawValue = 9; for (var i = 0; i &lt; 90000; i++) { for (var j = 0; j &lt; 90000; j++) {} }",
    ] {
        let template = [
            field("Units", &javascript_event("exit", script)),
            field("Other", ""),
        ]
        .concat();
        let document = document(&template, &[("Units", "3"), ("Other", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        let started = std::time::Instant::now();
        assert!(view.set_field(&document, name("Units"), &Entered::Text("5".to_owned())) > 0);
        view.commit_field(&document, name("Units"));
        let changed = view.activate_form_on_exit(
            &document,
            (&name("Units"), None),
            Some((&name("Other"), None)),
            None,
        );
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert!(!changed, "{script}");
        assert_eq!(
            shown(&view, &document, "Units").as_deref(),
            Some("5"),
            "{script}: the person's entry is kept"
        );
        assert_eq!(
            shown(&view, &document, "Other").as_deref(),
            Some(""),
            "{script}: what the stopped event set is dropped"
        );
        let said = view.script_reports().join("\n");
        assert!(said.contains("its exit event"), "{script}: {said}");
        assert!(
            said.contains("nothing it calculated is kept"),
            "{script}: {said}"
        );
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
    }
}

/// XFA 3.3 page 391: a click within a field runs its `click` event in the confined worker, and a
/// value the event sets wakes the calculation that reads it (page 379).
#[test]
fn a_click_event_runs_in_the_confined_worker_and_wakes_a_calculation() {
    let template = [
        field(
            "Add",
            &javascript_event("click", "Units.rawValue = Number(Units.rawValue) + 1;"),
        ),
        field("Units", ""),
        field("Double", &javascript("Units.rawValue * 2", "")),
    ]
    .concat();
    let document = document(&template, &[("Add", ""), ("Units", "1"), ("Double", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert!(view.activate_form_on_click(&document, &name("Add"), None));
    assert_eq!(shown(&view, &document, "Units").as_deref(), Some("2"));
    assert_eq!(shown(&view, &document, "Double").as_deref(), Some("4"));
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// A JavaScript event of `activity` bound to the Form DOM that listens to every object it contains
/// (XFA 3.3 pages 387 and 706), running `script`.
fn form_listener(activity: &str, script: &str) -> String {
    format!(
        "<event activity=\"{activity}\" ref=\"$form\" listen=\"refAndDescendents\"><script \
         contentType=\"application/x-javascript\">{script}</script></event>"
    )
}

/// XFA 3.3 pages 387 and 392: a release within a field is the field's `mouseUp`, and an event bound
/// to the Form DOM that listens hears it, in the confined worker; a press runs the `mouseDown` the
/// same way, and neither runs the other's.
#[test]
fn a_listening_event_hears_a_fields_mouse_up_and_mouse_down_in_the_worker() {
    let template = [
        field(
            "Watcher",
            &[
                form_listener("mouseUp", "Up.rawValue = 7;"),
                form_listener("mouseDown", "Down.rawValue = 3;"),
            ]
            .concat(),
        ),
        field("Button", ""),
        field("Up", ""),
        field("Down", ""),
    ]
    .concat();
    let values = [("Watcher", ""), ("Button", ""), ("Up", ""), ("Down", "")];
    let document = document(&template, &values);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert!(view.activate_form_on_mouse_up(&document, &name("Button"), None));
    assert_eq!(shown(&view, &document, "Up").as_deref(), Some("7"));
    assert_eq!(shown(&view, &document, "Down").as_deref(), Some(""));
    assert!(view.activate_form_on_mouse_down(&document, &name("Button"), None));
    assert_eq!(shown(&view, &document, "Down").as_deref(), Some("3"));
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// The plant: a listening event that never ends, heard from a click within a field whose own
/// `click` event runs first and says so. The worker stops the activation within its budget, the
/// field's own event is in the report, and what the stopped activation set is dropped.
#[test]
fn a_listening_click_that_never_ends_is_stopped_after_the_fields_own_event_ran() {
    for script in [
        "Other.rawValue = 9; for (;;) {}",
        "Other.rawValue = 9; function f() { return f() + 1; } f()",
        "Other.rawValue = 9; for (var i = 0; i &lt; 90000; i++) { for (var j = 0; j &lt; 90000; j++) {} }",
    ] {
        let template = [
            field("Watcher", &form_listener("click", script)),
            field(
                "Button",
                &javascript_event("click", "throw new Error(\"own-click-ran\");"),
            ),
            field("Other", ""),
        ]
        .concat();
        let document = document(&template, &[("Watcher", ""), ("Button", ""), ("Other", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        let started = std::time::Instant::now();
        let changed = view.activate_form_on_click(&document, &name("Button"), None);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert!(!changed, "{script}");
        assert_eq!(
            shown(&view, &document, "Other").as_deref(),
            Some(""),
            "{script}: what the stopped event set is dropped"
        );
        let said = view.script_reports().join("\n");
        assert!(said.contains("own-click-ran"), "{script}: {said}");
        assert!(
            said.contains("nothing it calculated is kept"),
            "{script}: {said}"
        );
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
    }
}

/// The plant: a `click` event that never ends, raised after a person's entry into another field
/// was committed. The worker stops it within the activation's budget, the entry stands, and what
/// the stopped activation set is dropped.
#[test]
fn a_click_event_that_never_ends_is_stopped_and_the_entry_is_kept() {
    for script in [
        "Other.rawValue = 9; for (;;) {}",
        "Other.rawValue = 9; function f() { return f() + 1; } f()",
        "Other.rawValue = 9; for (var i = 0; i &lt; 90000; i++) { for (var j = 0; j &lt; 90000; j++) {} }",
    ] {
        let template = [
            field("Units", ""),
            field("Button", &javascript_event("click", script)),
            field("Other", ""),
        ]
        .concat();
        let document = document(&template, &[("Units", "3"), ("Button", ""), ("Other", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        let started = std::time::Instant::now();
        assert!(view.set_field(&document, name("Units"), &Entered::Text("5".to_owned())) > 0);
        view.commit_field(&document, name("Units"));
        let changed = view.activate_form_on_click(&document, &name("Button"), None);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert!(!changed, "{script}");
        assert_eq!(
            shown(&view, &document, "Units").as_deref(),
            Some("5"),
            "{script}: the person's entry is kept"
        );
        assert_eq!(
            shown(&view, &document, "Other").as_deref(),
            Some(""),
            "{script}: what the stopped event set is dropped"
        );
        let said = view.script_reports().join("\n");
        assert!(said.contains("its click event"), "{script}: {said}");
        assert!(
            said.contains("nothing it calculated is kept"),
            "{script}: {said}"
        );
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
    }
}

/// A `ready` event bound to the Form DOM (XFA 3.3 page 388), written in JavaScript.
fn javascript_ready(script: &str) -> String {
    format!(
        "<event activity=\"ready\" ref=\"$form\"><script contentType=\"application/x-javascript\">\
         {script}</script></event>"
    )
}

/// The Form DOM's `ready` runs in the confined worker at the end of the open sequence, after the
/// merge's calculations (page 388), and what it sets wakes the calculations that read it.
#[test]
fn a_ready_event_runs_in_the_worker_after_the_merge() {
    let template = [
        field("Units", ""),
        field("Start", &javascript_ready("Units.rawValue = 7;")),
        field("Total", &calculate("Units * 2", "")),
    ]
    .concat();
    let document = document(&template, &[("Units", "3"), ("Start", ""), ("Total", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    assert!(view.activate_form_on_merge(&document), "a value changed");
    assert_eq!(shown(&view, &document, "Units").as_deref(), Some("7"));
    assert_eq!(shown(&view, &document, "Total").as_deref(), Some("14"));
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// The plant: a `ready` script that never ends. The sequence clock the merge started stops it
/// within the activation's budget, what it set is dropped, and the form keeps what the merge
/// calculated, which is what the window draws.
#[test]
fn a_ready_event_that_never_ends_is_stopped_and_the_merge_is_kept() {
    for script in [
        "Other.rawValue = 9; for (;;) {}",
        "Other.rawValue = 9; function f() { return f() + 1; } f()",
        "Other.rawValue = 9; for (var i = 0; i &lt; 90000; i++) { for (var j = 0; j &lt; 90000; j++) {} }",
    ] {
        let template = [
            field("Units", ""),
            field("Start", &javascript_ready(script)),
            field("Total", &calculate("Units * 2", "")),
            field("Other", ""),
        ]
        .concat();
        let document = document(
            &template,
            &[("Units", "3"), ("Start", ""), ("Total", ""), ("Other", "")],
        );
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        let started = std::time::Instant::now();
        let changed = view.activate_form_on_merge(&document);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert!(changed, "{script}: the merge's calculation is kept");
        assert_eq!(
            shown(&view, &document, "Total").as_deref(),
            Some("6"),
            "{script}: the merge's value is drawn"
        );
        assert_eq!(
            shown(&view, &document, "Other").as_deref(),
            Some(""),
            "{script}: what the stopped event set is dropped"
        );
        let said = view.script_reports().join("\n");
        assert!(said.contains("its ready event"), "{script}: {said}");
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
    }
}

/// XFA 3.3 pages 398 and 404: a JavaScript event bound to the Form DOM that hears a click (page
/// 387) reads the field clicked from `$event.target`, and `$event.name` and `xfa.event.name` are
/// the activity, each a question the worker puts to the host. Two clicks name each field in turn.
#[test]
fn a_listening_event_reads_the_clicked_field_from_event_target_in_the_worker() {
    let template = [
        field(
            "Watcher",
            &form_listener(
                "click",
                "Seen.rawValue = $event.target.rawValue + '/' + $event.name + '/' + \
                 xfa.event.name;",
            ),
        ),
        field("One", ""),
        field("Two", ""),
        field("Seen", ""),
    ]
    .concat();
    let values = [
        ("Watcher", ""),
        ("One", "first"),
        ("Two", "second"),
        ("Seen", ""),
    ];
    let document = document(&template, &values);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert!(view.activate_form_on_click(&document, &name("One"), None));
    assert_eq!(
        shown(&view, &document, "Seen").as_deref(),
        Some("first/click/click"),
        "{:?}",
        view.script_reports()
    );
    assert!(view.activate_form_on_click(&document, &name("Two"), None));
    assert_eq!(
        shown(&view, &document, "Seen").as_deref(),
        Some("second/click/click")
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// Page 399: a script may write `change`, `selStart`, `selEnd` and `cancelAction` only, so a
/// JavaScript click writing `$event.name` or `$event.target` is stopped with the sentence, and
/// its later statement does not run.
#[test]
fn a_javascript_write_to_a_read_only_event_property_is_reported() {
    for (write, said) in [
        ("$event.name = 'other';", "$event.name: read-only"),
        ("$event.target = 1;", "$event.target: read-only"),
    ] {
        let script = format!("{write} Seen.rawValue = 1;");
        let template = [
            field("Button", &javascript_event("click", &script)),
            field("Seen", ""),
        ]
        .concat();
        let document = document(&template, &[("Button", ""), ("Seen", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        assert!(
            !view.activate_form_on_click(&document, &name("Button"), None),
            "{write}"
        );
        assert_eq!(
            shown(&view, &document, "Seen").as_deref(),
            Some(""),
            "{write}"
        );
        let reports = view.script_reports().join("\n");
        assert!(
            reports.contains(said) && reports.contains("page 399"),
            "{write}: {reports}"
        );
    }
}

/// Page 400: a JavaScript `change` event that writes `$event.change` changes `$event.newText`,
/// which is placed into the field after the event's scripts, so a person's entry committed
/// through the view is the field's value as the script rewrote it; `$event.prevText` is what the
/// field showed before the typing began.
#[test]
fn a_change_event_rewrites_the_entry_through_event_change_in_the_worker() {
    let template = [
        field(
            "Name",
            &javascript_event(
                "change",
                "Seen.rawValue = $event.prevText + '>' + $event.newText; \
                 $event.change = $event.change.toUpperCase();",
            ),
        ),
        field("Echo", &javascript("Name.rawValue + '!'", "")),
        field("Seen", ""),
    ]
    .concat();
    let document = document(&template, &[("Name", "jones"), ("Echo", ""), ("Seen", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert!(view.set_field(&document, name("Name"), &Entered::Text("smith".to_owned())) > 0);
    view.commit_field(&document, name("Name"));
    assert_eq!(
        shown(&view, &document, "Name").as_deref(),
        Some("SMITH"),
        "{:?}",
        view.script_reports()
    );
    assert_eq!(shown(&view, &document, "Echo").as_deref(), Some("SMITH!"));
    assert_eq!(
        shown(&view, &document, "Seen").as_deref(),
        Some("jones>smith"),
        "prevText is what the field showed before the typing began"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// XFA 3.3 page 391: the pointer moving into a field's region runs its `mouseEnter`, and out of it
/// its `mouseExit`, in the confined worker; `$event.name` says which.
#[test]
fn the_pointer_crossing_a_field_runs_its_mouse_enter_and_mouse_exit_in_the_worker() {
    let crossing = [
        javascript_event("mouseEnter", "Seen.rawValue = 'in:' + $event.name;"),
        javascript_event("mouseExit", "Seen.rawValue = 'out:' + $event.name;"),
    ]
    .concat();
    let template = [field("Button", &crossing), field("Seen", "")].concat();
    let document = document(&template, &[("Button", ""), ("Seen", "")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);
    view.activate_form_on_merge(&document);
    assert!(view.activate_form_on_mouse_enter(&document, &name("Button"), None));
    assert_eq!(
        shown(&view, &document, "Seen").as_deref(),
        Some("in:mouseEnter")
    );
    assert!(view.activate_form_on_mouse_exit(&document, &name("Button"), None));
    assert_eq!(
        shown(&view, &document, "Seen").as_deref(),
        Some("out:mouseExit")
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// The plant: a `mouseEnter` script that never ends is stopped within its budget, what it set is
/// dropped, and the report names the event.
#[test]
fn a_mouse_enter_event_that_never_ends_is_stopped() {
    for script in [
        "Other.rawValue = 9; for (;;) {}",
        "Other.rawValue = 9; while (true) {}",
    ] {
        let template = [
            field("Button", &javascript_event("mouseEnter", script)),
            field("Other", ""),
        ]
        .concat();
        let document = document(&template, &[("Button", ""), ("Other", "")]);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        let started = std::time::Instant::now();
        let changed = view.activate_form_on_mouse_enter(&document, &name("Button"), None);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "{script}: {took:?}");
        assert!(!changed, "{script}");
        assert_eq!(
            shown(&view, &document, "Other").as_deref(),
            Some(""),
            "{script}"
        );
        let said = view.script_reports().join("\n");
        assert!(said.contains("its mouseEnter event"), "{script}: {said}");
        assert!(
            said.contains("nothing it calculated is kept"),
            "{script}: {said}"
        );
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
    }
}

/// XFA 3.3 page 382's script test in JavaScript, run in the confined worker: a merge, the form's
/// initialization, tests every container, and the field whose script returns `false` for its
/// value is held for the host with its level (page 881's default, `error`) and the designer's
/// message (page 383). An entry that makes the value one the script accepts holds nothing more,
/// and an entry the script refuses holds the message again (page 382's interactive validation).
#[test]
fn a_javascript_validation_script_runs_in_the_worker_and_its_failure_is_held_for_the_host() {
    use pdf_model::xfa::Level;
    let template = field(
        "Amount",
        "<validate><message><text name=\"scriptTest\">At most 100.</text></message>\
         <script contentType=\"application/x-javascript\">this.rawValue &lt;= 100</script>\
         </validate>",
    );
    let document = document(&template, &[("Amount", "150")]);
    let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
    let mut view = view_with(&document, &worker);

    view.activate_form_on_merge(&document);
    let held = view.take_form_validations();
    assert_eq!(held.len(), 1, "{:?}", view.script_reports());
    let failed = &held[0][0];
    assert_eq!(
        (
            failed.container.as_str(),
            failed.level,
            failed.message.as_deref()
        ),
        (name("Amount").as_str(), Level::Error, Some("At most 100."))
    );

    view.set_field(&document, name("Amount"), &Entered::Text("50".to_owned()));
    view.commit_field(&document, name("Amount"));
    let validations = view.take_form_validations();
    assert!(validations.is_empty(), "{validations:?}");
    view.set_field(&document, name("Amount"), &Entered::Text("500".to_owned()));
    view.commit_field(&document, name("Amount"));
    assert_eq!(view.take_form_validations().len(), 1);
}

/// XFA 3.3 pages 389, 398 and 402, in JavaScript through the confined worker: a click on a field
/// raises the submit, so the `preSubmit` bound to the Form DOM reads the click's `$event.target`
/// (page 389's example 10.7), and a script that sets `xfa.event.cancelAction` aborts the submit;
/// `postSubmit` then runs under the same click, as page 389 has it after a cancelled submit.
#[test]
fn a_javascript_pre_submit_reads_the_click_and_cancels_the_submit_in_the_worker() {
    let bound = |activity: &str, script: &str| {
        format!(
            "<event activity=\"{activity}\" ref=\"$form\"><script \
             contentType=\"application/x-javascript\">{script}</script></event>"
        )
    };
    let template = [
        field(
            "One",
            &bound(
                "preSubmit",
                "Seen.rawValue = $event.target.rawValue + '/' + xfa.event.cancelAction; \
                 if ($event.target.rawValue == 'stop') xfa.event.cancelAction = true;",
            ),
        ),
        field(
            "Two",
            &bound("postSubmit", "After.rawValue = $event.target.rawValue;"),
        ),
        field("Seen", ""),
        field("After", ""),
    ]
    .concat();
    for (one, cancelled) in [("go", false), ("stop", true)] {
        let values = [("One", one), ("Two", ""), ("Seen", ""), ("After", "")];
        let document = document(&template, &values);
        let worker = Arc::new(ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY));
        let mut view = view_with(&document, &worker);
        view.activate_form_on_merge(&document);
        // The fixture's widgets follow the six objects before them, One's first.
        let widget = Some(pdf_syntax::ObjectId {
            number: 7,
            generation: 0,
        });
        let pre = view.activate_form_before_submit(&document, widget);
        assert_eq!(pre.cancelled, cancelled, "{:?}", view.script_reports());
        assert_eq!(
            shown(&view, &document, "Seen").as_deref(),
            Some(format!("{one}/0").as_str())
        );
        assert!(view.activate_form_after_submit(&document, widget));
        assert_eq!(shown(&view, &document, "After").as_deref(), Some(one));
        assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
    }
}
