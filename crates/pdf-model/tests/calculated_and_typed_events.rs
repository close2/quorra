//! A calculated value is validated before it stands, and a typing keystroke's `event.change` is the
//! change typed (ADRs 7590, 7591).
//!
//! ISO 32000-2 §12.6.3's Table 199 performs `/V` "when the field's value is changed", which a
//! calculation does, and Adobe's "Event type/name combinations" page says the recalculated fields
//! "may in turn generate additional Field/Validate" events. Its "event properties" page makes
//! `change` "the change in value that the user has just typed" and, at Field/Keystroke, `value`
//! "the text in the text field before the keystroke is applied". Every expected value below is the
//! stated value, `AFRange_Validate`'s stated range, or the edit between the two texts.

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

/// A form of `A` and `Total`, `Total` calculated from `A` and validated by `validate`.
fn summed(validate: &str) -> Document {
    form_document(
        "<< /Fields [4 0 R 5 0 R] /CO [5 0 R] >>",
        &[
            &text_field("A", "10 10 110 30", "()", ""),
            &text_field("Total", "10 40 110 60", "()", &format!("{SUM} {validate}")),
        ],
    )
}

/// What `name` shows.
fn shown(view: &ViewState, document: &Document, name: &str) -> String {
    view.field_value(document, name)
        .map_or_else(String::new, |shown| shown.text)
}

/// One event a [`Recording`] runner was handed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Handed {
    /// The site.
    site: ScriptSite,
    /// `event.value`.
    value: String,
    /// `event.change`.
    change: String,
    /// `event.selStart` and `event.selEnd`, as byte offsets.
    selection: (usize, usize),
    /// `event.changeEx`.
    change_ex: String,
}

/// A runner that records each event and answers as `answer` says.
struct Recording {
    /// Every event handed, in order.
    handed: Mutex<Vec<Handed>>,
    /// What the runner answers for an event: its `rc` and its rewritten `change`.
    answer: fn(&ScriptEvent<'_>) -> (bool, Option<String>),
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Recording")
    }
}

impl ScriptRunner for Recording {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        if let Ok(mut handed) = self.handed.lock() {
            handed.push(Handed {
                site: event.site,
                value: event.value.to_owned(),
                change: event.change.to_owned(),
                selection: event.selection,
                change_ex: event.change_ex.to_owned(),
            });
        }
        let (rc, change) = (self.answer)(event);
        ScriptResult {
            rc,
            value: None,
            change,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// A view state over `document` whose runner answers as `answer` says.
fn running(
    document: &Document,
    answer: fn(&ScriptEvent<'_>) -> (bool, Option<String>),
) -> (ViewState, Arc<Recording>) {
    let runner = Arc::new(Recording {
        handed: Mutex::new(Vec::new()),
        answer,
    });
    let mut view = ViewState::of(document);
    view.run_scripts_with(Some(Arc::clone(&runner) as Arc<dyn ScriptRunner>));
    (view, runner)
}

/// Every event `runner` was handed at `site`.
fn handed_at(runner: &Recording, site: ScriptSite) -> Vec<Handed> {
    runner
        .handed
        .lock()
        .expect("the record")
        .iter()
        .filter(|handed| handed.site == site)
        .cloned()
        .collect()
}

// --- S02: a calculated value is validated (Table 199's `/V`, ADR 7590) ---------------------------

/// `AFRange_Validate(true, 0, true, 100)` refuses a calculated 250: `Total` keeps what it showed,
/// and a sentence names the refusal; a calculated 40 lies in the range and stands.
#[test]
fn a_calculated_value_outside_its_range_is_not_taken() {
    let document = summed("/V << /S /JavaScript /JS (AFRange_Validate\\(true, 0, true, 100\\)) >>");
    let mut view = ViewState::of(&document);
    view.set_field(&document, "A", &Entered::Text("40".to_owned()));
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(shown(&view, &document, "Total"), "40");
    view.set_field(&document, "A", &Entered::Text("250".to_owned()));
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(
        shown(&view, &document, "Total"),
        "40",
        "the refused 250 is not taken"
    );
    assert!(
        view.script_reports()
            .iter()
            .any(|report| report.starts_with("Total: ") && report.contains("\"250\" was not taken")),
        "{:?}",
        view.script_reports()
    );
}

/// A validate script on the calculated field is handed the calculated value, and its `event.rc`
/// false leaves the field as it was.
#[test]
fn a_validate_script_judges_the_calculated_value() {
    let document =
        summed("/V << /S /JavaScript /JS (if \\(event.value > 100\\) event.rc = false;) >>");
    let (mut view, runner) = running(&document, |event| {
        let refuses = event.site == ScriptSite::Field(Trigger::Validate)
            && event.field == "Total"
            && event.value.parse::<f64>().is_ok_and(|value| value > 100.0);
        (!refuses, None)
    });
    view.set_field(&document, "A", &Entered::Text("7".to_owned()));
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(shown(&view, &document, "Total"), "7");
    view.set_field(&document, "A", &Entered::Text("250".to_owned()));
    assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
    assert_eq!(shown(&view, &document, "Total"), "7");
    let validated: Vec<String> = handed_at(&runner, ScriptSite::Field(Trigger::Validate))
        .into_iter()
        .map(|handed| handed.value)
        .collect();
    assert_eq!(
        validated,
        ["7", "250"],
        "each calculated value, validated once"
    );
}

// --- S03: a typing keystroke's change is the change (ADR 7591) -----------------------------------

/// A field holding `value` whose `/K` is a script the runner answers.
///
/// `/V` is written as §7.9.2.2's UTF-16BE text string, so that any character is held as itself.
fn keyed(value: &str) -> Document {
    let mut utf16 = String::from("<FEFF");
    for unit in value.encode_utf16() {
        let _ = write!(utf16, "{unit:04X}");
    }
    utf16.push('>');
    form_document(
        "<< /Fields [4 0 R] >>",
        &[&text_field(
            "Code",
            "10 10 210 30",
            &utf16,
            "/K << /S /JavaScript /JS (event.rc = true;) >>",
        )],
    )
}

/// What the keystroke of typing `typed` into a field holding `held` was handed, and what the field
/// then shows.
fn typing(held: &str, typed: &str) -> (Handed, String) {
    let document = keyed(held);
    let (mut view, runner) = running(&document, |_| (true, None));
    view.set_field(&document, "Code", &Entered::Text(typed.to_owned()));
    let handed = handed_at(&runner, ScriptSite::Field(Trigger::Keystroke));
    assert_eq!(handed.len(), 1, "one keystroke, not {handed:?}");
    let one = handed.first().expect("the keystroke");
    (one.clone(), shown(&view, &document, "Code"))
}

/// One character typed at the end: the change is that character and the selection the caret.
#[test]
fn an_insertion_is_the_character_typed() {
    let (handed, shows) = typing("12", "123");
    assert_eq!(
        (
            handed.value.as_str(),
            handed.change.as_str(),
            handed.selection
        ),
        ("12", "3", (2, 2))
    );
    assert_eq!(handed.change_ex, "3");
    assert_eq!(shows, "123");
}

/// A character deleted: the change is empty and the selection the deleted character.
#[test]
fn a_deletion_is_an_empty_change() {
    let (handed, shows) = typing("1234", "134");
    assert_eq!((handed.change.as_str(), handed.selection), ("", (1, 2)));
    assert_eq!(shows, "134");
}

/// A selection replaced: the selection is the replaced range and the change what replaced it.
#[test]
fn a_replaced_selection_is_its_range_and_the_new_text() {
    let (handed, shows) = typing("1234", "1x4");
    assert_eq!((handed.change.as_str(), handed.selection), ("x", (1, 3)));
    assert_eq!(shows, "1x4");
}

/// A paste is "a string of characters" in one change.
#[test]
fn a_paste_is_one_change_of_several_characters() {
    let (handed, shows) = typing("ab", "a-pasted-b");
    assert_eq!(
        (handed.change.as_str(), handed.selection),
        ("-pasted-", (1, 1))
    );
    assert_eq!(shows, "a-pasted-b");
}

/// A character outside ASCII is one character: offsets stay on its boundaries.
#[test]
fn offsets_fall_on_character_boundaries() {
    let (handed, _) = typing("äö", "äüö");
    assert_eq!((handed.change.as_str(), handed.selection), ("ü", (2, 2)));
}

/// A script's rewritten change replaces the selection, as `AFMergeChange` assembles it: the text
/// before the keystroke stays.
#[test]
fn a_rewritten_change_is_merged_into_the_text_before_it() {
    let document = keyed("ab");
    let (mut view, _) = running(&document, |event| (true, Some(event.change.to_uppercase())));
    view.set_field(&document, "Code", &Entered::Text("abcd".to_owned()));
    assert_eq!(shown(&view, &document, "Code"), "abCD");
}

/// The reference's own example of a script reading the keystroke: a limit of four characters
/// counted as `event.value.length + event.change.length` refuses the fifth and takes the third.
#[test]
fn a_length_limit_read_from_the_event_counts_one_character_a_keystroke() {
    let answer = |event: &ScriptEvent<'_>| {
        let length = event.value.chars().count() + event.change.chars().count()
            - event
                .value
                .get(event.selection.0..event.selection.1)
                .map_or(0, |cut| cut.chars().count());
        (length <= 4, None)
    };
    let document = keyed("12");
    let (mut view, _) = running(&document, answer);
    view.set_field(&document, "Code", &Entered::Text("123".to_owned()));
    assert_eq!(
        shown(&view, &document, "Code"),
        "123",
        "the third character is taken"
    );
    let document = keyed("1234");
    let (mut view, _) = running(&document, answer);
    view.set_field(&document, "Code", &Entered::Text("12345".to_owned()));
    assert_eq!(
        shown(&view, &document, "Code"),
        "1234",
        "the fifth is refused"
    );
}
