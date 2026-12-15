//! RFC 0008 section 6.3's hook, driven through `pdf_model::view::ViewState`: a script Tier 0 does
//! not run goes to a supplied runner, and with none supplied — the level `off`, the default —
//! nothing runs (ADR 1591); with the engine supplied, the open sequence, Table 197's and Table 198's
//! sites and a commit's `/V`, `/C` over `/CO` and `/F` run in the order the standard and the
//! reference give, and every change a script makes is an edit in the view state (ADRs 1602, 1603).

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use pdf_model::aform::Trigger;
use pdf_model::view::{Entered, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite, ViewState};
use pdf_syntax::Document;

/// A one-page document: the catalog states `catalog` beside `/Pages`, the page states `page` and
/// annotations `annots`, and `objects` are numbered from 4.
fn document(catalog: &str, page: &str, annots: &[u32], objects: &[String]) -> Document {
    let annots: Vec<String> = annots
        .iter()
        .map(|number| format!("{number} 0 R"))
        .collect();
    let mut bodies = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{}] {page} >>",
            annots.join(" ")
        ),
    ];
    bodies.extend(objects.iter().cloned());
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

/// A text field widget named `name`, its `/AA` holding `actions`, and `extra` entries.
fn text_field(name: &str, actions: &str, extra: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [10 10 210 40] /F 4 /P 3 0 R \
         /DA (/Helv 10 Tf 0 g) /AA << {actions} >> {extra} >>"
    )
}

/// A one-field document with `Amount`, whose `/AA` holds `actions`.
fn one_field(actions: &str) -> Document {
    document(
        "/AcroForm << /Fields [4 0 R] >>",
        "",
        &[4],
        &[text_field("Amount", actions, "")],
    )
}

/// A runner that records what it was handed and answers as told.
#[derive(Debug, Default)]
struct Recording {
    /// Each event's site, script, value and change.
    seen: Mutex<Vec<(ScriptSite, String, String, String)>>,
}

impl ScriptRunner for Recording {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push((
                event.site,
                event.script.to_owned(),
                event.value.to_owned(),
                event.change.to_owned(),
            ));
        }
        ScriptResult {
            rc: event.change != "x",
            value: (event.site == ScriptSite::Field(Trigger::Format))
                .then(|| format!("<{}>", event.value)),
            change: None,
            edits: Vec::new(),
            report: vec!["the runner ran".to_owned()],
        }
    }
}

const SCRIPTS: &str = "/K << /S /JavaScript /JS (if \\(event.change == 'x'\\) event.rc = false;) >> \
                       /F << /S /JavaScript /JS (event.value = '<' + event.value + '>';) >>";

#[test]
fn with_no_runner_supplied_nothing_runs_and_each_script_is_reported() {
    let document = one_field(SCRIPTS);
    let mut view = ViewState::of(&document);
    assert!(view.set_field(&document, "Amount", &Entered::Text("x".to_owned())) > 0);
    assert_eq!(
        view.displayed_value(&document, "Amount").as_deref(),
        Some("x")
    );
    assert!(
        view.script_reports()
            .iter()
            .all(|sentence| sentence.contains("a script this tier does not run")),
        "{:?}",
        view.script_reports()
    );
}

#[test]
fn a_supplied_runner_is_handed_the_keystroke_and_the_format() {
    let document = one_field(SCRIPTS);
    let runner = Arc::new(Recording::default());
    let mut view = ViewState::of(&document);
    view.run_scripts_with(Some(runner.clone()));
    assert_eq!(
        view.set_field(&document, "Amount", &Entered::Text("x".to_owned())),
        0,
        "the runner's rc false rejects the keystroke"
    );
    assert!(view.set_field(&document, "Amount", &Entered::Text("12".to_owned())) > 0);
    view.commit_field(&document, "Amount");
    assert_eq!(
        view.displayed_value(&document, "Amount").as_deref(),
        Some("<12>")
    );
    let seen = runner.seen.lock().expect("the record").clone();
    let sites: Vec<ScriptSite> = seen.iter().map(|(site, ..)| *site).collect();
    assert_eq!(
        sites,
        vec![
            ScriptSite::Field(Trigger::Keystroke),
            ScriptSite::Field(Trigger::Keystroke),
            ScriptSite::Field(Trigger::Keystroke),
            ScriptSite::Field(Trigger::Format)
        ],
        "the commit's format runs once and is kept"
    );
    assert!(seen.iter().all(|(_, script, ..)| !script.is_empty()));
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence == "Amount: the runner ran"),
        "{:?}",
        view.script_reports()
    );
    view.run_scripts_with(None);
    assert_eq!(
        view.displayed_value(&document, "Amount").as_deref(),
        Some("12"),
        "taking the runner back is the level off again"
    );
}

#[test]
fn with_no_runner_the_open_says_how_many_document_level_scripts_went_unrun() {
    let document = document(
        "/AcroForm << /Fields [4 0 R] >> /Names << /JavaScript << /Names [(a) 5 0 R (b) 6 0 R] >> >>",
        "",
        &[4],
        &[
            text_field("Amount", "", ""),
            "<< /S /JavaScript /JS (var a = 1;) >>".to_owned(),
            "<< /S /JavaScript /JS (var b = 2;) >>".to_owned(),
        ],
    );
    let mut view = ViewState::of(&document);
    assert_eq!(view.run_open_scripts(&document, 0), 0);
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence.contains("2 document-level script(s)")),
        "{:?}",
        view.script_reports()
    );
}

/// A runner whose every run executes the outline items `items` names, by object number.
#[derive(Debug)]
struct Executing(Vec<u32>);

impl ScriptRunner for Executing {
    fn run(&self, _event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: self
                .0
                .iter()
                .map(|number| pdf_model::view::ScriptEdit::Bookmark {
                    number: *number,
                    generation: 0,
                })
                .collect(),
            report: Vec::new(),
        }
    }
}

#[test]
fn an_executed_object_that_is_no_item_of_the_outline_told_activates_nothing_and_is_said() {
    // A realm runs in a confined worker whose answers are data (RFC 0008 section 6.2), so an item
    // it executes is checked against the outline it was told: the widget, object 4, is not one,
    // and the item, object 6, is (ADR 1934).
    let document = document(
        "/AcroForm << /Fields [4 0 R] >> /Names << /JavaScript << /Names [(a) 7 0 R] >> >> \
         /Outlines 5 0 R",
        "",
        &[4],
        &[
            text_field("Amount", "", ""),
            "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >>".to_owned(),
            "<< /Title (Only) /Parent 5 0 R /Dest [3 0 R /Fit] >>".to_owned(),
            "<< /S /JavaScript /JS (this.bookmarkRoot;) >>".to_owned(),
        ],
    );
    let mut view = ViewState::of(&document);
    view.run_scripts_with(Some(Arc::new(Executing(vec![4, 6]))));
    view.run_open_scripts(&document, 0);
    assert_eq!(
        view.take_bookmark_requests(),
        vec![pdf_syntax::ObjectId::new(6, 0)],
        "{:?}",
        view.script_reports()
    );
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence.contains("object 4 0")
                && sentence.contains("not an item of the outline")),
        "{:?}",
        view.script_reports()
    );
}

#[cfg(feature = "engine")]
mod engine {
    use std::fmt::Write as _;

    use super::{Entered, ViewState, document, one_field, text_field};
    use pdf_model::action::{PageTrigger, Trigger as AnnotationTrigger};
    use pdf_model::view::{Committed, Property};
    use pdf_script::{Budget, Engine};
    use pdf_syntax::{Document, ObjectId};

    /// A view state with the engine supplied.
    fn engine_view(document: &Document) -> ViewState {
        let mut view = ViewState::of(document);
        view.run_scripts_with(Some(Engine::runner(Budget::FIELD_EVENT)));
        view
    }

    /// The text a field holds now.
    fn value(view: &ViewState, document: &Document, name: &str) -> String {
        view.field_value(document, name)
            .map_or_default(|shown| shown.text)
    }

    /// The object identity of object `number`.
    fn id(number: u32) -> ObjectId {
        ObjectId {
            number,
            generation: 0,
        }
    }

    #[test]
    fn the_engine_rejects_formats_and_refuses_a_commit_through_the_view_state() {
        let document = one_field(
            "/K << /S /JavaScript /JS (if \\(!event.willCommit && !/^[0-9.]*$/.test\\(event.change\\)\\) \
             event.rc = false; if \\(event.willCommit && event.value == '13'\\) event.rc = false;) >> \
             /F << /S /JavaScript /JS (if \\(event.value != ''\\) AFNumber_Format\\(2, 0, 0, 0, '$', true\\);) >>",
        );
        let mut view = engine_view(&document);
        assert_eq!(
            view.set_field(&document, "Amount", &Entered::Text("1a".to_owned())),
            0
        );
        assert!(view.set_field(&document, "Amount", &Entered::Text("1234.5".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "Amount"), Committed::Accepted);
        assert_eq!(
            view.displayed_value(&document, "Amount").as_deref(),
            Some("$1,234.50")
        );
        assert!(view.set_field(&document, "Amount", &Entered::Text("13".to_owned())) > 0);
        assert!(matches!(
            view.commit_field(&document, "Amount"),
            Committed::Refused(_)
        ));
        assert_eq!(
            value(&view, &document, "Amount"),
            "1234.5",
            "a refused commit puts back what was there"
        );
    }

    #[test]
    fn a_runaway_format_leaves_the_value_as_it_stands() {
        let document = one_field("/F << /S /JavaScript /JS (while \\(true\\) {}) >>");
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "Amount", &Entered::Text("7".to_owned())) > 0);
        view.commit_field(&document, "Amount");
        assert_eq!(
            view.displayed_value(&document, "Amount").as_deref(),
            Some("7")
        );
    }

    #[test]
    fn the_open_runs_the_name_tree_the_open_action_the_page_and_its_annotations_in_order() {
        // §12.6.4.17: the name tree's scripts run "[w]hen the document is opened", defining
        // functions other scripts call; Table 198's /O "shall be executed after" the catalog's
        // /OpenAction; Table 197's /PO "shall be executed after the O action". So `mark`,
        // defined by the tree's first entry in key order, sees L, then A, then O, then P.
        let document = document(
            "/AcroForm << /Fields [4 0 R] >> \
             /Names << /JavaScript << /Names [(1 define) 5 0 R (2 mark) 6 0 R] >> >> \
             /OpenAction << /S /JavaScript /JS (mark\\('A'\\);) >>",
            "/AA << /O << /S /JavaScript /JS (mark\\('O'\\);) >> >>",
            &[4],
            &[
                text_field(
                    "Log",
                    "/PO << /S /JavaScript /JS (mark\\('P'\\);) >>",
                    "/V ()",
                ),
                "<< /S /JavaScript /JS (function mark\\(s\\) { var f = this.getField\\('Log'\\); \
                 f.value = f.valueAsString + s; }) >>"
                    .to_owned(),
                "<< /S /JavaScript /JS (mark\\('L'\\);) >>".to_owned(),
            ],
        );
        let mut view = engine_view(&document);
        assert_eq!(view.run_open_scripts(&document, 0), 5);
        assert_eq!(
            value(&view, &document, "Log"),
            "LAOP",
            "{:?}",
            view.script_reports()
        );
        assert!(
            view.script_reports().is_empty(),
            "{:?}",
            view.script_reports()
        );
    }

    #[test]
    fn a_requirement_handler_this_processor_checks_is_not_run_and_the_rest_of_the_library_is() {
        // Table 273's /RH: the handler "shall be disabled (not invoked) if the interactive PDF
        // processor can check the requirement specified in the S entry", and every Table 275
        // type is one this processor checks; the vendor type's handler is the document's to run
        // (ADR 1923).
        let document = document(
            "/AcroForm << /Fields [4 0 R] >> \
             /Requirements [ << /S /EnableJavaScripts /RH << /S /JS /Script (checkScripts) >> >> \
                             << /S /Reticulation /RH << /S /JS /Script (vendorCheck) >> >> ] \
             /Names << /JavaScript << /Names [(checkScripts) 5 0 R (setUp) 6 0 R \
                                              (vendorCheck) 7 0 R] >> >>",
            "",
            &[4],
            &[
                text_field("Log", "", "/V ()"),
                "<< /S /JavaScript /JS (this.getField\\('Log'\\).value += 'handler;';) >>"
                    .to_owned(),
                "<< /S /JavaScript /JS (this.getField\\('Log'\\).value += 'setUp;';) >>".to_owned(),
                "<< /S /JavaScript /JS (this.getField\\('Log'\\).value += 'vendor;';) >>"
                    .to_owned(),
            ],
        );
        let mut view = engine_view(&document);
        let handed = view.run_open_scripts(&document, 0);
        assert_eq!(handed, 2, "{:?}", view.script_reports());
        assert_eq!(
            value(&view, &document, "Log"),
            "setUp;vendor;",
            "{:?}",
            view.script_reports()
        );
        assert!(
            view.script_reports()
                .iter()
                .any(|report| report.contains("\"checkScripts\" was not run")
                    && report.contains("§12.11.5")),
            "the disabled handler is said: {:?}",
            view.script_reports()
        );
    }

    #[test]
    fn an_outline_items_script_runs_at_the_bookmark_event_and_calls_the_library() {
        // §12.3.3: activating an item triggers its action, and §12.6.4.17 executes an ECMAScript
        // one. The event is the reference's Bookmark/Mouse Up, the item's /Title its targetName,
        // its target the item's Bookmark, and the function Table 32's tree defined at the open is
        // the one it calls (ADRs 1904, 1934).
        let document = document(
            "/AcroForm << /Fields [4 0 R] >> \
             /Names << /JavaScript << /Names [(lib) 5 0 R] >> >> /Outlines 6 0 R",
            "",
            &[4],
            &[
                text_field("Log", "", "/V ()"),
                "<< /S /JavaScript /JS (function mark\\(s\\) { this.getField\\('Log'\\).value = s; }) >>"
                    .to_owned(),
                "<< /Type /Outlines /First 7 0 R /Last 7 0 R /Count 1 >>".to_owned(),
                "<< /Title (Totals) /Parent 6 0 R /A << /S /JavaScript /JS (mark\\(event.type + '/' + \
                 event.name + '/' + event.targetName + '/' + event.target.name + '/' + \\
                 \\(event.target.parent === this.bookmarkRoot\\)\\);) >> >>"
                    .to_owned(),
            ],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        let ran = view.run_outline_scripts(&document, ObjectId::new(7, 0), 0);
        assert_eq!(ran.handed, 1, "{:?}", view.script_reports());
        assert!(ran.changed, "the script wrote a field a page draws");
        assert_eq!(
            value(&view, &document, "Log"),
            "Bookmark/Mouse Up/Totals/Totals/true",
            "{:?}",
            view.script_reports()
        );
    }

    /// A document whose outline is two items under one, the second bold, red and closed over a
    /// child, and whose field `Log` has a format script `script`.
    fn outlined(script: &str) -> Document {
        document(
            "/AcroForm << /Fields [4 0 R] >> /Outlines 5 0 R",
            "",
            &[4],
            &[
                text_field(
                    "Log",
                    &format!("/F << /S /JavaScript /JS ({script}) >>"),
                    "/V (1)",
                ),
                "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 3 >>".to_owned(),
                "<< /Title (Book) /Parent 5 0 R /First 7 0 R /Last 8 0 R /Count 2 >>".to_owned(),
                "<< /Title (One) /Parent 6 0 R /Next 8 0 R /Dest [3 0 R /Fit] >>".to_owned(),
                "<< /Title (Two) /Parent 6 0 R /Prev 7 0 R /F 2 /C [1 0 0] /First 9 0 R \
                 /Last 9 0 R /Count -1 >>"
                    .to_owned(),
                "<< /Title (Deep) /Parent 8 0 R >>".to_owned(),
            ],
        )
    }

    #[test]
    fn the_bookmark_root_walks_the_outline_a_person_sees_and_execute_asks_the_host() {
        // The reference's "Bookmark properties" walk, read from Table 151 and Table 152: a title is
        // `name`, the sign of `/Count` is `open`, `/C` is `color`, `/F`'s bits are `style`, and an
        // item with no children has null for them. `execute` hands the item to the host, which
        // activates it as a click on it (ADR 1934).
        let document = outlined(
            "function walk\\(b, d\\) { var s = d + b.name + ':' + b.open + ':' + b.style + ':' + \\
             b.color.join\\(','\\) + ';'; if \\(b.children != null\\) for \\(var i = 0; i < \\
             b.children.length; i++\\) s += walk\\(b.children[i], d + '-'\\); return s; } \\
             var root = this.bookmarkRoot; event.value = walk\\(root, ''\\) + \\
             \\(root.children[0].children[1].parent.name\\); root.children[0].children[1].execute\\(\\); \\
             root.execute\\(\\);",
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.displayed_value(&document, "Log").as_deref(),
            Some(
                ":true:0:RGB,0,0,0;-Book:true:0:RGB,0,0,0;--One:false:0:RGB,0,0,0;\
                 --Two:false:2:RGB,1,0,0;---Deep:false:0:RGB,0,0,0;Book"
            ),
            "{:?}",
            view.script_reports()
        );
        assert_eq!(
            view.take_bookmark_requests(),
            vec![id(8)],
            "the item executed, once, and the root's execute asks for nothing"
        );
        assert!(view.take_bookmark_requests().is_empty(), "taken once");
    }

    #[test]
    fn a_write_to_a_bookmark_is_refused_as_the_document_s_structure() {
        // The reference makes `name`, `open`, `color` and `style` writable outside a reader; each
        // is what Table 151 or Table 152 states of the item, so each write is Tier 2's (ADR 1934).
        let document = outlined(
            "var b = this.bookmarkRoot.children[0]; var s = ''; \\
             ['name', 'open', 'color', 'style', 'children'].forEach\\(function \\(m\\) { \\
             try { b[m] = 1; s += m + '=;'; } catch \\(e\\) { s += e.name + ';'; } }\\); \\
             event.value = s + b.name;",
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.displayed_value(&document, "Log").as_deref(),
            Some(
                "NotAllowedError;NotAllowedError;NotAllowedError;NotAllowedError;NotAllowedError;Book"
            ),
            "{:?}",
            view.script_reports()
        );
        let reports = view.script_reports().join("\n");
        assert!(reports.contains("Bookmark.name="), "{reports}");
        assert!(reports.contains("Tier 2"), "{reports}");
    }

    #[test]
    fn a_page_closing_runs_its_annotations_first_and_then_its_own_script() {
        // Table 197's /PC "shall be executed before the C action".
        let document = document(
            "/AcroForm << /Fields [4 0 R] >>",
            "/AA << /C << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'C';) >> >>",
            &[4],
            &[text_field(
                "Log",
                "/PC << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'P';) >>",
                "/V ()",
            )],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.run_page_scripts(&document, 0, PageTrigger::Close)
                .handed,
            2
        );
        assert_eq!(value(&view, &document, "Log"), "PC");
    }

    #[test]
    fn a_page_shown_and_left_runs_each_annotation_s_visibility_with_its_open_and_close() {
        // Table 197's /PV is performed "when the page containing the annotation becomes visible"
        // and /PI when it "is no longer visible", and §12.6.3 keeps them apart from /PO and /PC:
        // "[t]he PV and PI entries allow a distinction between pages that are open and pages that
        // are visible." The open sequence is the first moment a script runs, so it runs the
        // presented page's /PO and /PV; a page's close runs its /C and its annotations' /PC only,
        // and /PI runs where the arrangement loses the page, raised as an annotation trigger of
        // its own (ADR 2986).
        let document = document(
            "/AcroForm << /Fields [4 0 R] >>",
            "/AA << /O << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'O';) >> \
             /C << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'C';) >> >>",
            &[4],
            &[text_field(
                "Log",
                "/PO << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'P';) >> \
                 /PV << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'V';) >> \
                 /PC << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'c';) >> \
                 /PI << /S /JavaScript /JS (this.getField\\('Log'\\).value += 'i';) >>",
                "/V ()",
            )],
        );
        let mut view = engine_view(&document);
        assert_eq!(view.run_open_scripts(&document, 0), 3);
        assert_eq!(value(&view, &document, "Log"), "OPV");
        assert_eq!(
            view.run_page_scripts(&document, 0, PageTrigger::Close)
                .handed,
            2
        );
        assert_eq!(value(&view, &document, "Log"), "OPVcC");
        assert_eq!(
            view.run_annotation_scripts(&document, id(4), AnnotationTrigger::PageInvisible)
                .handed,
            1
        );
        assert_eq!(value(&view, &document, "Log"), "OPVcCi");
    }

    #[test]
    fn a_widget_s_six_pointer_and_focus_events_each_run_their_script() {
        // Table 197's /E, /D, /Fo, /U, /Bl and /X, raised in the order a click and a departure
        // raise them (RFC 0008 section 6.5 step 3).
        let mark = |letter: &str| {
            format!("<< /S /JavaScript /JS (this.getField\\('Log'\\).value += '{letter}';) >>")
        };
        let actions = format!(
            "/E {} /X {} /D {} /U {} /Fo {} /Bl {}",
            mark("E"),
            mark("X"),
            mark("D"),
            mark("U"),
            mark("F"),
            mark("B")
        );
        let document = document(
            "/AcroForm << /Fields [4 0 R] >>",
            "",
            &[4],
            &[text_field("Log", &actions, "/V ()")],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        for trigger in [
            AnnotationTrigger::Enter,
            AnnotationTrigger::Down,
            AnnotationTrigger::Focus,
            AnnotationTrigger::Up,
            AnnotationTrigger::Blur,
            AnnotationTrigger::Exit,
        ] {
            assert_eq!(
                view.run_annotation_scripts(&document, id(4), trigger)
                    .handed,
                1,
                "{trigger:?}: {:?}",
                view.script_reports()
            );
        }
        assert_eq!(value(&view, &document, "Log"), "EDFUBX");
    }

    #[test]
    fn an_event_raised_before_the_open_sequence_runs_nothing_and_says_so() {
        // Table 32's tree defines the functions a document's scripts call "[w]hen the document is
        // opened"; a widget's script raised before that would meet none of them (ADR 1750).
        let document = document(
            "/AcroForm << /Fields [4 0 R] >>",
            "",
            &[4],
            &[text_field(
                "Log",
                "/U << /S /JavaScript /JS (this.getField\\('Log'\\).value = 'ran';) >>",
                "/V (before)",
            )],
        );
        let mut view = engine_view(&document);
        assert_eq!(
            view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Up)
                .handed,
            0
        );
        assert_eq!(value(&view, &document, "Log"), "before");
        assert!(
            view.script_reports()
                .iter()
                .any(|sentence| sentence.contains("open sequence")
                    && sentence.contains("has not run yet")),
            "{:?}",
            view.script_reports()
        );
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Up)
                .handed,
            1
        );
        assert_eq!(value(&view, &document, "Log"), "ran");
    }

    #[test]
    fn a_widget_s_script_answers_whether_the_page_it_draws_changed() {
        // A cursor entering a widget whose /E only logs changes nothing a page draws, so a host
        // need not interpret the page again; one that writes a field does (ADR 1762).
        let document = document(
            "/AcroForm << /Fields [4 0 R 5 0 R] >>",
            "",
            &[4, 5],
            &[
                text_field(
                    "Quiet",
                    "/E << /S /JavaScript /JS (console.println\\('entered'\\);) >> \
                     /X << /S /JavaScript /JS (this.getField\\('Out'\\).value = 'left';) >>",
                    "/V ()",
                ),
                text_field("Out", "", "/V (before)"),
            ],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        let entered = view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Enter);
        assert_eq!((entered.handed, entered.changed), (1, false));
        let left = view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Exit);
        assert_eq!((left.handed, left.changed), (1, true));
        assert_eq!(value(&view, &document, "Out"), "left");
        let again = view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Exit);
        assert_eq!(
            (again.handed, again.changed),
            (1, false),
            "the same value written again changes nothing drawn"
        );
    }

    #[test]
    fn a_button_s_mouse_up_script_writes_a_field_and_resets_another() {
        // Table 197's /U, with its /A taking precedence; the script's writes are edits, and a
        // reset is §12.7.6.3's, taking the field back to its /DV.
        let document = document(
            "/AcroForm << /Fields [4 0 R 5 0 R 6 0 R] >>",
            "",
            &[4, 5, 6],
            &[
                "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (Go) /Rect [0 0 20 20] \
                 /A << /S /JavaScript /JS (this.getField\\('Out'\\).value = 'pressed'; \
                 this.resetForm\\(['Kept']\\);) >> \
                 /AA << /U << /S /JavaScript /JS (this.getField\\('Out'\\).value = 'not reached';) >> >> >>"
                    .to_owned(),
                text_field("Out", "", "/V (before)"),
                text_field("Kept", "", "/V (typed) /DV (default)"),
            ],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Up)
                .handed,
            1
        );
        assert_eq!(value(&view, &document, "Out"), "pressed");
        assert_eq!(value(&view, &document, "Kept"), "default");
    }

    /// A form whose `/CO` is `Total`, then `Runaway`, then `Double`, over `A` and `B`.
    fn calculated(runaway: &str) -> Document {
        document(
            "/AcroForm << /Fields [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] /CO [6 0 R 7 0 R 8 0 R] >>",
            "",
            &[4, 5, 6, 7, 8],
            &[
                text_field("A", "", "/V (1)"),
                text_field("B", "", "/V (2)"),
                text_field(
                    "Total",
                    "/C << /S /JavaScript /JS (event.value = this.getField\\('A'\\).value + \
                     this.getField\\('B'\\).value + ' from ' + event.source.name;) >>",
                    "",
                ),
                text_field(
                    "Runaway",
                    &format!("/C << /S /JavaScript /JS ({runaway}) >>"),
                    "",
                ),
                text_field(
                    "Double",
                    "/C << /S /JavaScript /JS (AFSimple_Calculate\\('SUM', ['A', 'B']\\); \
                     event.value = 2 * event.value;) >>",
                    "",
                ),
            ],
        )
    }

    #[test]
    fn a_commit_walks_the_calculation_order_through_every_script() {
        let document = calculated("event.value = 'ran';");
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
        assert_eq!(
            value(&view, &document, "Total"),
            "",
            "a script's calculation waits for the commit"
        );
        assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
        assert_eq!(value(&view, &document, "Total"), "7 from A");
        assert_eq!(value(&view, &document, "Runaway"), "ran");
        assert_eq!(value(&view, &document, "Double"), "14");
    }

    /// Review 2336's S07: a one-call total read by a script field. Typing moves neither; the
    /// commit moves both, in the order, the script reading the total the walk just wrote
    /// (Table 199's `/C` "when that of another field changes", ADR 7654).
    #[test]
    fn a_one_call_total_and_the_script_reading_it_move_together_at_the_commit() {
        let document = document(
            "/AcroForm << /Fields [4 0 R 5 0 R 6 0 R] /CO [5 0 R 6 0 R] >>",
            "",
            &[4, 5, 6],
            &[
                text_field("A", "", ""),
                text_field(
                    "Total",
                    "/C << /S /JavaScript /JS (AFSimple_Calculate\\('SUM', ['A']\\)) >>",
                    "",
                ),
                text_field(
                    "Double",
                    "/C << /S /JavaScript /JS (event.value = \
                     this.getField\\('Total'\\).value * 2;) >>",
                    "",
                ),
            ],
        );
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "A", &Entered::Text("5".to_owned())) > 0);
        assert_eq!(value(&view, &document, "Total"), "");
        assert_eq!(value(&view, &document, "Double"), "");
        assert_eq!(view.commit_field(&document, "A"), Committed::Accepted);
        assert_eq!(value(&view, &document, "Total"), "5");
        assert_eq!(value(&view, &document, "Double"), "10");
    }

    #[test]
    fn a_runaway_calculation_is_stopped_with_its_place_in_the_order_named() {
        let document = calculated("while \\(true\\) {}");
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "B", &Entered::Text("3".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "B"), Committed::Accepted);
        let reports = view.script_reports();
        assert!(
            reports.iter().any(|sentence| sentence.starts_with(
                "Runaway (entry 2 of 3 in the calculation order): the script was stopped"
            )),
            "{reports:?}"
        );
        assert_eq!(
            value(&view, &document, "Runaway"),
            "",
            "a stopped run changes nothing"
        );
        assert_eq!(
            value(&view, &document, "Double"),
            "8",
            "the walk goes on past a stopped entry"
        );
    }

    #[test]
    fn a_validate_script_s_rc_false_leaves_the_field_unchanged_and_says_so() {
        let document =
            one_field("/V << /S /JavaScript /JS (if \\(event.value > 100\\) event.rc = false;) >>");
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "Amount", &Entered::Text("50".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "Amount"), Committed::Accepted);
        assert!(view.set_field(&document, "Amount", &Entered::Text("500".to_owned())) > 0);
        match view.commit_field(&document, "Amount") {
            Committed::Refused(sentence) => assert!(
                sentence.contains("validate script refused the value"),
                "{sentence}"
            ),
            other => panic!("a validate script's rc false refuses, not {other:?}"),
        }
        assert_eq!(value(&view, &document, "Amount"), "50");
    }

    #[test]
    fn the_drawn_appearance_is_the_runner_s_format() {
        let document =
            one_field("/F << /S /JavaScript /JS (event.value = '<' + event.value + '>';) >>");
        let mut view = engine_view(&document);
        assert!(view.set_field(&document, "Amount", &Entered::Text("12".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "Amount"), Committed::Accepted);
        let displayed = view.annotation(id(4)).displayed.cloned();
        assert_eq!(displayed.map(|shown| shown.shown).as_deref(), Some("<12>"));
        let bytes = view.save(&document).expect("the update writes").bytes;
        let saved = Document::open(bytes).expect("the update reads back");
        let object = saved.get(id(4));
        let widget = object.as_dict().expect("a widget");
        let normal = saved
            .get_key(widget, "AP")
            .as_dict()
            .map(|appearances| saved.get_key(appearances, "N"))
            .expect("an /AP");
        let stream = normal.as_stream().expect("a stream");
        let content = String::from_utf8_lossy(&saved.decoded_stream_data(stream).expect("decodes"))
            .into_owned();
        assert!(content.contains("(<12>) Tj"), "{content}");
    }

    #[test]
    fn a_script_s_display_and_readonly_are_edits_a_person_meets() {
        let document = document(
            "/AcroForm << /Fields [4 0 R 5 0 R] >>",
            "",
            &[4, 5],
            &[
                text_field(
                    "Trigger",
                    "/Bl << /S /JavaScript /JS (var f = this.getField\\('Target'\\); \
                     f.display = display.hidden; f.readonly = true; f.textColor = color.red;) >>",
                    "",
                ),
                text_field("Target", "", "/V (kept)"),
            ],
        );
        let mut view = engine_view(&document);
        view.run_open_scripts(&document, 0);
        assert_eq!(
            view.run_annotation_scripts(&document, id(4), AnnotationTrigger::Blur)
                .handed,
            1
        );
        assert_eq!(view.annotation_hidden(id(5)), Some(true));
        assert_eq!(
            view.set_field(&document, "Target", &Entered::Text("typed".to_owned())),
            0,
            "a script's readonly bars the person"
        );
        assert_eq!(value(&view, &document, "Target"), "kept");
        assert!(
            view.script_properties("Target")
                .iter()
                .any(|property| matches!(property, Property::TextColor(_)))
        );
        // The colour is drawn into the widget's appearance as well as kept, so nothing reports it
        // as left undrawn (ADR 1617).
        assert!(
            view.script_reports()
                .iter()
                .all(|sentence| !sentence.contains("Field.textColor")),
            "{:?}",
            view.script_reports()
        );
    }

    /// Three pages, objects 3 to 5, and the text fields `fields`, objects from 6, each on the
    /// zero-based page it names and holding the `/K` script it names.
    fn three_pages(fields: &[(&str, usize, &str)]) -> Document {
        let mut bodies = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{}] >> >>",
                (0..fields.len())
                    .map(|index| format!("{} 0 R", index.saturating_add(6)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        ];
        for page in 0..3_usize {
            let annots: Vec<String> = fields
                .iter()
                .enumerate()
                .filter(|(_, (_, on, _))| *on == page)
                .map(|(index, _)| format!("{} 0 R", index.saturating_add(6)))
                .collect();
            bodies.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{}] >>",
                annots.join(" ")
            ));
        }
        for (name, page, script) in fields {
            bodies.push(format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [10 10 210 40] /F 4 \
                 /P {} 0 R /DA (/Helv 10 Tf 0 g) /AA << /K << /S /JavaScript /JS ({script}) >> >> >>",
                page.saturating_add(3)
            ));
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
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    /// Adobe's "Doc properties" page: `this.pageNum++` advances the document to the next page. A
    /// field's script reads the page its widget is on, so the turn counts from there; the view
    /// state holds the turn for a host to make, once, and a turn past the last page is said rather
    /// than made (ADR 1640).
    #[test]
    fn a_field_script_s_page_turn_counts_from_its_own_page_and_waits_for_the_host() {
        let next = "if \\(event.willCommit\\) this.pageNum++;";
        let document = three_pages(&[("Middle", 1, next), ("Last", 2, next)]);
        let mut view = engine_view(&document);
        assert_eq!(
            view.take_page_request(),
            None,
            "no script has turned a page"
        );
        assert!(view.set_field(&document, "Middle", &Entered::Text("1".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "Middle"), Committed::Accepted);
        assert_eq!(
            view.take_page_request(),
            Some(2),
            "{:?}",
            view.script_reports()
        );
        assert_eq!(view.take_page_request(), None, "taken once");

        assert!(view.set_field(&document, "Last", &Entered::Text("1".to_owned())) > 0);
        assert_eq!(view.commit_field(&document, "Last"), Committed::Accepted);
        assert_eq!(
            view.take_page_request(),
            None,
            "{:?}",
            view.script_reports()
        );
        assert!(
            view.script_reports()
                .iter()
                .any(|sentence| sentence.contains("names no page of this document's 3")),
            "{:?}",
            view.script_reports()
        );
    }

    // Table 221: both JS text forms reach the engine, with a later action calling the definition.
    #[test]
    fn a_name_tree_script_in_a_text_stream_defines_a_function_the_open_action_executes() {
        let source = "function mark(){ this.getField('Log').value='from-stream'; }";
        let stream = format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            source.len(),
            source
        );
        let document = document(
            "/AcroForm << /Fields [4 0 R] /DR << /Font << /Helv 7 0 R >> >> >> \
             /Names << /JavaScript << /Names [(library label) 5 0 R] >> >> \
             /OpenAction << /S /JavaScript /JS (mark\\(\\);) >>",
            "/Resources << >>",
            &[4],
            &[
                text_field("Log", "", "/V ()"),
                "<< /S /JavaScript /JS 6 0 R >>".to_owned(),
                stream,
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
            ],
        );

        assert!(!document.was_recovered(), "fixture uses its exact xref");
        let mut view = engine_view(&document);
        assert_eq!(view.run_open_scripts(&document, 0), 2);
        assert_eq!(value(&view, &document, "Log"), "from-stream");
        assert!(
            view.script_reports().is_empty(),
            "{:?}",
            view.script_reports()
        );
    }

    #[test]
    fn a_direct_string_control_defines_the_same_function() {
        let source = "function mark(){ this.getField('Log').value='from-string'; }";
        let document = document(
            "/AcroForm << /Fields [4 0 R] /DR << /Font << /Helv 6 0 R >> >> >> \
             /Names << /JavaScript << /Names [(library label) 5 0 R] >> >> \
             /OpenAction << /S /JavaScript /JS (mark\\(\\);) >>",
            "/Resources << >>",
            &[4],
            &[
                text_field("Log", "", "/V ()"),
                format!("<< /S /JavaScript /JS ({source}) >>"),
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
            ],
        );
        assert!(!document.was_recovered(), "fixture uses its exact xref");
        let mut view = engine_view(&document);
        assert_eq!(view.run_open_scripts(&document, 0), 2);
        assert_eq!(value(&view, &document, "Log"), "from-string");
        assert!(
            view.script_reports().is_empty(),
            "{:?}",
            view.script_reports()
        );
    }
}
