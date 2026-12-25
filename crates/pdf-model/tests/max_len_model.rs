//! ISO 32000-2 §12.7.5.3, Table 232's `/MaxLen` held by the model, whoever sets the value.
//!
//! Table 232: `/MaxLen` is "The maximum length of the field's text, in characters." The entry
//! states the *field's* text, so a value a host sets through [`ViewState::set_field`], a value a
//! calculation script writes (Table 199's `/C`) and a value an FDF file imports (§12.7.8.3.2) are
//! all held to `/MaxLen` characters — the owner's answer `doc/questions/A834`, item 1, and ADR
//! 2840. A value stated whole keeps its first `/MaxLen`; characters entered into a value already
//! there are left out before any it held is (ADR 10052).

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::forms_data::FormsData;
use pdf_model::view::{Committed, Entered, ScriptEvent, ScriptResult, ScriptRunner, ViewState};
use pdf_syntax::{Document, ObjectId};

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

/// A text field widget stating `/MaxLen` `max_len` and `/AA` `actions`.
fn limited(name: &str, rect: &str, max_len: u32, actions: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [{rect}] /MaxLen {max_len} \
         /DA (/Helv 10 Tf 0 g) /AA << {actions} >> >>"
    )
}

/// The `/V` a save writes for the widget object `widget`, decoded as §7.9.2.2's text string.
fn saved_value(view: &ViewState, document: &Document, widget: u32) -> String {
    let bytes = view.save(document).expect("the update writes").bytes;
    let saved = Document::open(bytes).expect("the update reads back");
    let object = saved.get(ObjectId {
        number: widget,
        generation: 0,
    });
    let dict = object.as_dict().expect("a widget");
    let value = saved.get_key(dict, "V");
    pdf_syntax::text_string::text_string(value.as_string().expect("a text /V"))
}

/// Table 232 over `set_field`: fourteen characters into `/MaxLen 10` keep the first ten, in the
/// value read back and in the `/V` a save writes.
#[test]
fn a_value_set_through_the_model_is_cut_to_max_len() {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&limited("Name", "10 10 390 40", 10, "")],
    );
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(
            &document,
            "Name",
            &Entered::Text("Fish & <chips>".to_owned())
        ),
        1
    );
    let shown = view.field_value(&document, "Name").map(|shown| shown.text);
    assert_eq!(shown.as_deref(), Some("Fish & <ch"));
    assert_eq!(saved_value(&view, &document, 4), "Fish & <ch");
}

/// The control: a value within `/MaxLen` is taken whole, so the cut is the limit and not a
/// change to every value.
#[test]
fn a_value_within_max_len_is_taken_whole() {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&limited("Name", "10 10 390 40", 10, "")],
    );
    let mut view = ViewState::of(&document);
    view.set_field(&document, "Name", &Entered::Text("Fish".to_owned()));
    assert_eq!(
        view.field_value(&document, "Name")
            .map(|shown| shown.text)
            .as_deref(),
        Some("Fish")
    );
}

/// Table 232 over §12.7.8.3.2's import: an FDF `/V` longer than the target's `/MaxLen` keeps its
/// first `/MaxLen` characters; `/MaxLen` is inherited from the parent field (Table 226).
#[test]
fn an_imported_value_is_cut_to_the_inherited_max_len() {
    let document = form_document(
        "<< /Fields [5 0 R] >>",
        &[
            "<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 10 390 40] \
             /DA (/Helv 10 Tf 0 g) >>",
            "<< /FT /Tx /T (Code) /MaxLen 4 /Kids [4 0 R] >>",
        ],
    );
    let fdf = Document::open(
        b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (Code) /V (ABCDEFGH) >> ] >> >>\nendobj\n\
          trailer\n<< /Root 1 0 R >>\n%%EOF\n"
            .to_vec(),
    )
    .expect("an FDF file is opened by the PDF reader");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    let mut view = ViewState::of(&document);
    assert_eq!(view.import(&document, &data).widgets, 1);
    assert_eq!(
        view.field_value(&document, "Code")
            .map(|shown| shown.text)
            .as_deref(),
        Some("ABCD")
    );
}

/// Table 232 over Table 199's `/C`: a calculation's result is the field's text, so `12.5` into
/// `/MaxLen 2` keeps `12`.
#[test]
fn a_calculated_value_is_cut_to_max_len() {
    let sum =
        "/C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", [\"Line.1\", \"Line.2\"]\\)) >>";
    let document = form_document(
        "<< /Fields [4 0 R 5 0 R 6 0 R] /CO [6 0 R] >>",
        &[
            &limited("Line.1", "10 10 110 30", 20, ""),
            &limited("Line.2", "10 40 110 60", 20, ""),
            &limited("Total", "10 70 110 90", 2, sum),
        ],
    );
    let mut view = ViewState::of(&document);
    // A calculation follows a committed value (ADR 7654).
    view.set_field(&document, "Line.1", &Entered::Text("10".to_owned()));
    assert_eq!(view.commit_field(&document, "Line.1"), Committed::Accepted);
    view.set_field(&document, "Line.2", &Entered::Text("2.5".to_owned()));
    assert_eq!(view.commit_field(&document, "Line.2"), Committed::Accepted);
    assert_eq!(
        view.field_value(&document, "Total")
            .map(|shown| shown.text)
            .as_deref(),
        Some("12")
    );
}

/// The value a text field of `/MaxLen` 5 holding `ABCDE` comes to where `entered` is sent, and the
/// sentences said.
fn entered_over_a_full_field(entered: &str, entries: &str) -> (String, Vec<String>) {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Code) /Rect [10 10 390 40] /V (ABCDE) \
             /DA (/Helv 10 Tf 0 g) {entries} >>"
        )],
    );
    let mut view = ViewState::of(&document);
    view.set_field(&document, "Code", &Entered::Text(entered.to_owned()));
    let shown = view.field_value(&document, "Code").map(|shown| shown.text);
    (shown.expect("a text field"), view.take_left_out())
}

/// Table 232's "maximum length of the field's text" with Table 231's `DoNotScroll` beside it —
/// "Once the field is full, no further text shall be accepted" — is about the text entered: a
/// character typed or a run pasted before the end of a full field is what is not taken, and the
/// field's own characters stay (ADR 10052).
#[test]
fn a_full_field_leaves_out_what_was_entered_and_keeps_what_it_held() {
    // Bit 25 is `Comb`, which Table 231 admits only beside `/MaxLen`.
    let comb = "/MaxLen 5 /Ff 16777216";
    let (held, said) = entered_over_a_full_field("ABxCDE", comb);
    assert_eq!(held, "ABCDE");
    assert_eq!(said.len(), 1, "{said:?}");
    // Two characters replaced by a paste of four leave room for two of them.
    assert_eq!(entered_over_a_full_field("AwxyzDE", comb).0, "AwxDE");
    // Deleting is no text entered, whatever the field holds beside its limit.
    let (held, said) = entered_over_a_full_field("ACDE", "/MaxLen 3");
    assert_eq!((held.as_str(), said.len()), ("ACDE", 0));
}

/// The value a field of `/V` `held` comes to where `entered` is sent.
fn entered_over(held: &str, entered: &str, entries: &str) -> String {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Code) /Rect [10 10 390 90] /V ({held}) \
             /DA (/Helv 10 Tf 0 g) {entries} >>"
        )],
    );
    let mut view = ViewState::of(&document);
    view.set_field(&document, "Code", &Entered::Text(entered.to_owned()));
    let shown = view.field_value(&document, "Code").map(|shown| shown.text);
    shown.expect("a text field")
}

/// A window's editor answers the whole value with line breaks and spaces of its own spelling, and
/// the ones the file states are no text entered: a full field leaves out the character typed and
/// keeps its lines (ADR 10107).
#[test]
fn a_full_field_keeps_its_lines_however_the_file_spells_them() {
    // Bit 13 is `Multiline`.
    let full = |held: &str, entered: &str, most: usize| {
        entered_over(held, entered, &format!("/Ff 4096 /MaxLen {most}"))
    };
    assert_eq!(full("one\\rtwo", "Xone\ntwo", 7), "one\ntwo");
    assert_eq!(full("one\\rtwo", "onXe\ntwo", 7), "one\ntwo");
    assert_eq!(full("one\\rtwo", "one\ntwoX", 7), "one\ntwo");
    // The file's two characters for one break are one in the editor, which leaves room for one.
    assert_eq!(full("one\\r\\ntwo", "XYone\ntwo", 8), "Xone\ntwo");
    // 0xA0 of PDFDocEncoding is the euro sign, so the no-break space is written in UTF-16BE.
    assert_eq!(
        full(
            "\\376\\377\\000a\\000\\240\\000b\\000\\r\\000c",
            "Xa b\nc",
            5
        ),
        "a b\nc"
    );
    // A deletion of a whole line, and a line break entered, are what they were.
    assert_eq!(full("one\\rtwo", "two", 7), "two");
    assert_eq!(full("one\\rtwo", "one\n\ntwo", 8), "one\n\ntwo");
}

/// A runner whose keystroke script answers every change in capitals, which is what a form's own
/// "capitals only" script does with `event.change`.
#[derive(Debug)]
struct Capitals;

impl ScriptRunner for Capitals {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: (!event.will_commit).then(|| event.change.to_uppercase()),
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// What a text field of `entries` with a [`Capitals`] keystroke script comes to where `entered` is
/// sent, and the sentences said.
fn entered_in_capitals(entered: &str, entries: &str) -> (String, Vec<String>) {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Code) /Rect [10 10 390 40] \
             /DA (/Helv 10 Tf 0 g) /AA << /K << /S /JavaScript /JS (capitals) >> >> {entries} >>"
        )],
    );
    let mut view = ViewState::of(&document);
    view.run_scripts_with(Some(Arc::new(Capitals)));
    view.set_field(&document, "Code", &Entered::Text(entered.to_owned()));
    let shown = view.field_value(&document, "Code").map(|shown| shown.text);
    (shown.expect("a text field"), view.take_left_out())
}

/// Characters a field has no room for are left out whether or not its keystroke script rewrites
/// the rest, and the person is told either way (ADR 10148).
#[test]
fn a_cut_a_script_rewrote_the_rest_of_is_said() {
    let (held, said) = entered_in_capitals("abcdef", "/MaxLen 3");
    assert_eq!(held, "ABC");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said.iter().all(|said| said.contains('3')), "{said:?}");
    let (held, said) = entered_in_capitals("abc", "/MaxLen 3");
    assert_eq!(held, "ABC");
    assert_eq!(said, [] as [String; 0], "nothing was left out");
}

/// A line break entered behind one the file spells as a carriage return is a second break after a
/// script's rewrite too: §12.7.5.3's multiline field has the empty line the person made.
#[test]
fn a_break_entered_behind_a_carriage_return_makes_an_empty_line() {
    let entries = "/Ff 4096 /V (a\\rb)";
    for sent in ["a\n\nxb", "a\r\nxb", "a\r\n\r\nxb"] {
        let (held, _) = entered_in_capitals(sent, entries);
        let lines: Vec<String> = held
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(str::to_owned)
            .collect();
        let expected: &[&str] = if sent == "a\r\nxb" {
            &["a", "Xb"]
        } else {
            &["a", "", "Xb"]
        };
        assert_eq!(lines, expected, "{sent:?} came to {held:?}");
    }
}

/// Table 232 counts "characters", and a window that spells every line break as two of them sends a
/// full field back longer than it is. Nothing was entered, so nothing is cut and nothing grows.
#[test]
fn a_window_s_spelling_of_a_break_does_not_pass_the_limit() {
    // A line feed, and U+2029 in §7.9.2.2's UTF-16BE: one character each, of one byte and of three.
    for stated in ["(one\\ntwo)", "<FEFF006F006E0065202900740077006F>"] {
        a_break_keeps_its_length(&format!("/Ff 4096 /MaxLen 7 /V {stated}"));
    }
}

/// A field of `entries` holding two lines at its limit, sent back with a carriage return and a line
/// feed between them.
fn a_break_keeps_its_length(entries: &str) {
    let document = form_document(
        "<< /Fields [4 0 R] >>",
        &[&format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Code) /Rect [10 10 390 40] \
             /DA (/Helv 10 Tf 0 g) {entries} >>"
        )],
    );
    let mut view = ViewState::of(&document);
    view.set_field(&document, "Code", &Entered::Text("one\r\ntwo".to_owned()));
    let shown = view
        .field_value(&document, "Code")
        .map_or_else(String::new, |shown| shown.text);
    assert!(shown.chars().count() <= 7, "{shown:?}");
    assert_eq!(shown.lines().collect::<Vec<_>>(), ["one", "two"]);
    assert_eq!(view.take_left_out(), [] as [String; 0]);
}
