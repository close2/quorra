//! When a form calculates, and what a walk of Table 224's `/CO` says it did not reach (ADRs 7654,
//! 7655).
//!
//! ISO 32000-2 §12.6.3's Table 199 performs `/C` "to recalculate the value of this field when that
//! of another field changes" and `/V` "when the field's value is changed": the same change, which
//! is the commit, so neither kind of calculation runs while a person types. §12.7.3's Table 224
//! makes `/CO` "(Required if any fields in the document have additional- actions dictionaries
//! containing a C entry …)" and Table 199 has it define the order; a form that states none
//! calculates nothing and says so, and an order cut at the walk's bound says so too. Every
//! expected value is the sum `AFSimple_Calculate` states, or the runner's own answer.

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use pdf_model::aform::Trigger;
use pdf_model::view::{
    Committed, Entered, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite, ViewState,
};
use pdf_syntax::Document;

/// A one-page document whose objects are given from 4 on, with an interactive form dictionary
/// whose body is `form`, every object after the page being one of its widgets.
fn form_document(form: &str, objects: &[&str]) -> Document {
    let mut bodies = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm {form} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
    ];
    let annots: Vec<String> = (0..objects.len())
        .map(|index| format!("{} 0 R", index.saturating_add(4)))
        .collect();
    bodies.push(format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{}] >>",
        annots.join(" ")
    ));
    bodies.extend(objects.iter().map(|body| (*body).to_owned()));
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
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// A text field widget named `name` whose `/V` is the object `value`, with `/AA` `actions`.
fn text_field(name: &str, rect: &str, value: &str, actions: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [{rect}] /V {value} \
         /DA (/Helv 10 Tf 0 g) /AA << {actions} >> >>"
    )
}

/// `Total`'s calculation: the sum of `A`, as one call of the library.
const SUM: &str = "/C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", [\"A\"]\\)) >>";

/// `Double`'s calculation: a script, which only a runner runs.
const SCRIPTED: &str =
    "/C << /S /JavaScript /JS (event.value = this.getField\\(\"Total\"\\).value * 2;) >>";

/// What `name` shows.
fn shown(view: &ViewState, document: &Document, name: &str) -> String {
    view.field_value(document, name)
        .map_or_else(String::new, |shown| shown.text)
}

/// A runner that answers every calculation with `"ran"` and records the `event.source` of each.
#[derive(Debug, Default)]
struct Calculating {
    /// The source of each calculation handed, in order.
    sources: Mutex<Vec<String>>,
}

impl ScriptRunner for Calculating {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let calculates = event.site == ScriptSite::Field(Trigger::Calculate);
        if calculates && let Ok(mut sources) = self.sources.lock() {
            sources.push(event.source.to_owned());
        }
        ScriptResult {
            rc: true,
            value: calculates.then(|| "ran".to_owned()),
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// The sources the runner was handed so far.
fn sources(runner: &Calculating) -> Vec<String> {
    runner
        .sources
        .lock()
        .map_or_else(|_| Vec::new(), |held| held.clone())
}

/// A view state over `document` with a [`Calculating`] runner.
fn running(document: &Document) -> (ViewState, Arc<Calculating>) {
    let runner = Arc::new(Calculating::default());
    let mut view = ViewState::of(document);
    view.run_scripts_with(Some(Arc::clone(&runner) as Arc<dyn ScriptRunner>));
    (view, runner)
}

/// `A`, `Total` (one call, the sum of `A`) and `Double` (a script), ordered by `order`.
fn chained(order: &str) -> Document {
    form_document(
        &format!("<< /Fields [4 0 R 5 0 R 6 0 R] {order} >>"),
        &[
            &text_field("A", "10 10 110 30", "()", ""),
            &text_field("Total", "10 40 110 60", "()", SUM),
            &text_field("Double", "10 70 110 90", "()", SCRIPTED),
        ],
    )
}

/// Review 2336's S07: typing calculates nothing of either kind, and the commit calculates both, in
/// the order, with `event.source` the field committed.
#[test]
fn typing_calculates_nothing_and_the_commit_calculates_both_kinds() {
    let document = chained("/CO [5 0 R 6 0 R]");
    let (mut view, runner) = running(&document);
    assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
    assert_eq!(
        shown(&view, &document, "Total"),
        "",
        "a typed character changes no value"
    );
    assert!(sources(&runner).is_empty(), "{:?}", sources(&runner));
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(shown(&view, &document, "Total"), "5");
    assert_eq!(shown(&view, &document, "Double"), "ran");
    assert_eq!(sources(&runner), vec!["A".to_owned()]);
}

/// A clear is whole when it is made, with no commit to follow, so both kinds calculate at it.
#[test]
fn a_clear_calculates_both_kinds_at_once() {
    let document = chained("/CO [5 0 R 6 0 R]");
    let (mut view, runner) = running(&document);
    assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert!(view.set_field(&document, "A", &Entered::Cleared) > 0);
    // `AFSimple_Calculate` reads a field stating no number as zero (ADR 1578).
    assert_eq!(shown(&view, &document, "Total"), "0");
    assert_eq!(sources(&runner), vec!["A".to_owned(), "A".to_owned()]);
}

/// Abandoning typing puts the value back and calculates nothing, since the typing calculated
/// nothing.
#[test]
fn abandoned_typing_calculates_nothing() {
    let document = chained("/CO [5 0 R 6 0 R]");
    let (mut view, runner) = running(&document);
    assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
    assert!(view.abandon_typing(&document, "A"));
    assert_eq!(shown(&view, &document, "Total"), "");
    assert!(sources(&runner).is_empty(), "{:?}", sources(&runner));
}

/// Review 2336's S06: fields with `/C` and no `/CO` calculate nothing, and a sentence names them.
#[test]
fn a_form_with_no_calculation_order_calculates_nothing_and_says_so() {
    for (order, how) in [
        ("", "states no /CO"),
        ("/CO << >>", "states a /CO that is not an array"),
    ] {
        let document = chained(order);
        let (mut view, runner) = running(&document);
        assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
        assert_eq!(shown(&view, &document, "Total"), "", "{order}");
        assert!(sources(&runner).is_empty(), "{order}");
        let reports = view.script_reports();
        assert!(
            reports.iter().any(
                |sentence| sentence.starts_with("Double, Total: the field states")
                    && sentence.contains(how)
                    && sentence.contains("Table 224")
            ),
            "{reports:?}"
        );
    }
}

/// A form none of whose fields calculates owes no sentence about a missing `/CO`.
#[test]
fn a_form_that_calculates_nothing_needs_no_order() {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&text_field("A", "10 10 110 30", "()", "")],
    );
    let (mut view, _runner) = running(&document);
    assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert!(
        view.script_reports().is_empty(),
        "{:?}",
        view.script_reports()
    );
}

/// Review 2336's S05: an order of 4 097 entries is walked to its 4 096th, and the cut is said.
#[test]
fn an_order_past_the_bound_is_cut_and_the_cut_said() {
    let mut order = String::from("/CO [");
    for _ in 0..4096 {
        order.push_str("4 0 R ");
    }
    order.push_str("5 0 R]");
    let document = chained(&order);
    let (mut view, _runner) = running(&document);
    assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(
        shown(&view, &document, "Total"),
        "",
        "entry 4 097 is past the walk's bound"
    );
    let reports = view.script_reports();
    assert!(
        reports.iter().any(|sentence| sentence.starts_with(
            "the calculation order lists 4097 fields, and a walk takes its first 4096: the fields \
             from entry 4097 on were not recalculated"
        )),
        "{reports:?}"
    );
}
