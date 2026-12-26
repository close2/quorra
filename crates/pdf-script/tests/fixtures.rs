//! One field's script run through the engine: what runs, what is refused by name, and what a budget
//! stops (ADRs 1590, 1591 and 1603).
//!
//! Every expected value is either the event the script itself sets — `event.rc = false` is false —
//! or `pdf_model::aform`'s own output for the same call, asked directly: the bridge's claim is
//! that a format called from a script writes what Tier 0 writes, so the test compares the two
//! rather than hand-writing either.

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::time::Instant;

use pdf_model::action::SubmitFlags;
use pdf_model::aform::{Call, Trigger};
use pdf_model::view::{
    Alignment, BorderStyle, Display, FieldState, FieldType, ScriptEdit, ScriptSite, WidgetState,
};
use pdf_script::{Budget, Ending, Event, Exceeded, Outcome, RefusalKind, Request, run};

/// A text field's state as a view state tells a realm of it.
fn field(name: &str, value: &str) -> FieldState {
    FieldState {
        name: name.to_owned(),
        kind: FieldType::Text,
        value: value.to_owned(),
        flags: 0,
        char_limit: None,
        page: Some(0),
        widgets: vec![WidgetState {
            display: Display::Visible,
            text_color: None,
            fill_color: None,
            stroke_color: None,
            border_style: BorderStyle::Solid,
            alignment: Alignment::Left,
            line_width: 1.0,
            text_size: None,
            text_font: String::new(),
            rect: [10.0, 10.0, 210.0, 40.0],
            captions: Default::default(),
            on_state: None,
        }],
        options: Vec::new(),
        selected: Vec::new(),
    }
}

/// A request for `script` at `trigger` on the field `Amount`, holding `value`.
fn request(
    trigger: Trigger,
    script: &str,
    value: &str,
    change: &str,
    will_commit: bool,
) -> Request {
    let at = u32::try_from(value.encode_utf16().count()).expect("a short value");
    Request {
        site: ScriptSite::Field(trigger),
        field: "Amount".to_owned(),
        label: String::new(),
        script: script.to_owned(),
        event: Event {
            value: value.to_owned(),
            change: change.to_owned(),
            selection_start: at,
            selection_end: at,
            will_commit,
            commit_key: 0,
            field_full: false,
            change_ex: String::new(),
            source: String::new(),
            shift: false,
            modifier: false,
            key_down: false,
            rich_value: String::new(),
        },
        fields: vec![field("Amount", value)],
        page: 0,
        pages: 1,
        dirty: false,
        document: None,
        view: pdf_model::view::WindowView::default(),
        moment: 1_704_465_015_000,
        utc_offset_seconds: 0,
    }
}

/// Runs a request under the field-event budget.
fn outcome(request: &Request) -> Outcome {
    run(request, &Budget::FIELD_EVENT)
}

#[test]
fn a_keystroke_script_that_sets_rc_false_rejects_the_character() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        "if (!/^[0-9]*$/.test(event.change)) event.rc = false;",
        "12",
        "x",
        false,
    ));
    assert_eq!(ran.ending, Ending::Finished);
    assert!(!ran.rc, "a letter is rejected: {ran:?}");
    let ran = outcome(&request(
        Trigger::Keystroke,
        "if (!/^[0-9]*$/.test(event.change)) event.rc = false;",
        "12",
        "3",
        false,
    ));
    assert!(ran.rc, "a digit stands: {ran:?}");
}

#[test]
fn a_keystroke_script_may_rewrite_the_change() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        "event.change = event.change.toUpperCase();",
        "",
        "ab",
        false,
    ));
    assert_eq!(ran.change.as_deref(), Some("AB"));
    assert!(ran.rc);
}

#[test]
fn a_format_script_formats_through_af_number_format_as_tier_0_does() {
    let tier_0 = Call::parse(r#"AFNumber_Format(2, 0, 0, 0, "$", true)"#)
        .expect("one call")
        .format("1234.5")
        .expect("formats")
        .text;
    let ran = outcome(&request(
        Trigger::Format,
        r#"if (event.value !== "") AFNumber_Format(2, 0, 0, 0, "$", true);"#,
        "1234.5",
        "",
        false,
    ));
    assert_eq!(ran.ending, Ending::Finished, "{ran:?}");
    assert_eq!(ran.value.as_deref(), Some(tier_0.as_str()));
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
}

#[test]
fn a_keystroke_script_calls_the_library_s_keystroke_function() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        "AFNumber_Keystroke(2, 0, 0, 0, \"\", true);",
        "12",
        "q",
        false,
    ));
    assert!(!ran.rc, "AFNumber_Keystroke rejects a letter: {ran:?}");
}

#[test]
fn a_runaway_loop_is_stopped_by_name_and_the_process_lives() {
    let started = Instant::now();
    let ran = outcome(&request(Trigger::Format, "while (true) {}", "1", "", false));
    let took = started.elapsed();
    match ran.ending {
        Ending::Exceeded(Exceeded::Wall(_) | Exceeded::Steps(_) | Exceeded::LoopIterations(_)) => {}
        other => panic!("a runaway loop ends over a budget, not {other:?}"),
    }
    assert_eq!(ran.value, None, "a run that did not finish changes nothing");
    assert!(ran.rc);
    println!("while (true) {{}}: {:?} after {took:?}", ran.ending);
    // A second run in the same process: the first left nothing running.
    let after = outcome(&request(
        Trigger::Format,
        "event.value = 'ok';",
        "1",
        "",
        false,
    ));
    assert_eq!(after.value.as_deref(), Some("ok"));
}

#[test]
fn a_loop_spread_across_calls_is_stopped_by_the_step_budget() {
    // Each call frame's loop stays under the loop-iteration limit, so only the steps count.
    let script = "function g() { for (var i = 0; i < 99999; i++) {} } \
                  for (var k = 0; k < 100000; k++) g();";
    let unhurried = Budget {
        wall: std::time::Duration::from_mins(10),
        ..Budget::FIELD_EVENT
    };
    let started = Instant::now();
    let ran = run(
        &request(Trigger::Format, script, "1", "", false),
        &unhurried,
    );
    let took = started.elapsed();
    assert_eq!(
        ran.ending,
        Ending::Exceeded(Exceeded::Steps(Budget::FIELD_EVENT.steps))
    );
    println!(
        "{} engine steps spent in {took:?}",
        Budget::FIELD_EVENT.steps
    );
    let ran = outcome(&request(Trigger::Format, script, "1", "", false));
    assert!(
        matches!(
            ran.ending,
            Ending::Exceeded(Exceeded::Steps(_) | Exceeded::Wall(_))
        ),
        "{:?}",
        ran.ending
    );
}

#[test]
fn a_loop_that_catches_everything_is_still_stopped() {
    let ran = outcome(&request(
        Trigger::Format,
        "for (;;) { try { new Array(5000000).fill(0); } catch (e) {} }",
        "1",
        "",
        false,
    ));
    assert!(
        matches!(ran.ending, Ending::Exceeded(Exceeded::Elements { .. })),
        "{:?}",
        ran.ending
    );
}

#[test]
fn a_five_million_element_array_is_stopped_by_name_and_the_process_lives() {
    let started = Instant::now();
    let ran = outcome(&request(
        Trigger::Format,
        "var a = new Array(5000000).fill(0); event.value = String(a.length);",
        "1",
        "",
        false,
    ));
    let took = started.elapsed();
    assert_eq!(
        ran.ending,
        Ending::Exceeded(Exceeded::Elements {
            asked: 5_000_000,
            ceiling: Budget::FIELD_EVENT.elements
        })
    );
    assert_eq!(ran.value, None);
    let sentence = ran.ending.sentence().expect("a sentence");
    assert!(sentence.contains("5000000"), "{sentence}");
    println!("new Array(5e6).fill(0): {sentence} after {took:?}");
    let after = outcome(&request(
        Trigger::Format,
        "event.value = 'ok';",
        "1",
        "",
        false,
    ));
    assert_eq!(after.value.as_deref(), Some("ok"));
}

#[test]
fn unbounded_recursion_is_stopped_by_the_engine_s_own_limit() {
    let ran = outcome(&request(
        Trigger::Format,
        "function f() { return f(); } f();",
        "1",
        "",
        false,
    ));
    assert!(
        matches!(
            ran.ending,
            Ending::Exceeded(Exceeded::Recursion(_) | Exceeded::Stack(_))
        ),
        "{:?}",
        ran.ending
    );
}

#[test]
fn a_string_asked_for_by_an_argument_is_held_to_the_budget() {
    let ran = outcome(&request(
        Trigger::Format,
        "event.value = 'x'.padStart(1e9);",
        "1",
        "",
        false,
    ));
    assert!(
        matches!(ran.ending, Ending::Exceeded(Exceeded::StringUnits { .. })),
        "{:?}",
        ran.ending
    );
}

#[test]
fn get_field_of_a_field_that_does_not_exist_answers_null() {
    // The reference's `getField` answers `null` for a name no field has; reading a property of
    // it is then the script's own `TypeError`, which ends the run as a throw.
    let ran = outcome(&request(
        Trigger::Format,
        r#"var f = this.getField("NoSuchField"); event.value = String(f === null); f.value;"#,
        "1",
        "",
        false,
    ));
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
    assert!(matches!(ran.ending, Ending::Threw(_)), "{:?}", ran.ending);
    // The event is read as the script left it before the throw (ADR 7589).
    assert_eq!(ran.value.as_deref(), Some("true"), "a throw undoes nothing");
}

#[test]
fn one_run_s_cost_is_the_construction_and_the_script() {
    let mut fastest = std::time::Duration::MAX;
    for _ in 0..20 {
        let started = Instant::now();
        let ran = outcome(&request(
            Trigger::Format,
            "event.value = '1';",
            "0",
            "",
            false,
        ));
        fastest = fastest.min(started.elapsed());
        assert_eq!(ran.value.as_deref(), Some("1"));
    }
    println!("one run of a one-statement script, fastest of 20: {fastest:?}");
}

#[test]
fn get_field_of_the_event_s_own_field_reads_its_value() {
    let ran = outcome(&request(
        Trigger::Format,
        r#"event.value = this.getField("Amount").value + "!";"#,
        "7",
        "",
        false,
    ));
    assert_eq!(ran.value.as_deref(), Some("7!"), "{ran:?}");
}

/// Adobe's reference ("app methods", `launchURL`; "Doc methods", `getURL`), at `ab3b42a7`: each
/// takes `cURL` first. `doc/questions/A193` answer 4 makes the call the question a link raises, so
/// the run refuses nothing and hands the URL out as data (ADR 7253).
#[test]
fn launch_url_and_get_url_hand_their_url_out_and_refuse_nothing() {
    let ran = outcome(&request(
        Trigger::Format,
        r#"app.launchURL("https://example.org/", true);
           this.getURL({ cURL: "https://example.org/b", bAppend: true });
           event.value = "after";"#,
        "1",
        "",
        false,
    ));
    assert_eq!(ran.ending, Ending::Finished);
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
    assert_eq!(ran.value.as_deref(), Some("after"));
    assert_eq!(
        ran.edits,
        vec![
            ScriptEdit::Launch {
                url: "https://example.org/".to_owned()
            },
            ScriptEdit::Launch {
                url: "https://example.org/b".to_owned()
            },
        ]
    );
}

/// The reference's note under both: "File and JavaScript URLs can be executed only when operating
/// in a privileged context", and no context here is privileged (RFC 0008 section 4.3).
#[test]
fn a_file_or_javascript_url_is_refused_by_name() {
    let ran = outcome(&request(
        Trigger::Format,
        r#"try { app.launchURL(" FILE:///etc/passwd"); } catch (e) { console.println(e.name); }
           try { this.getURL("javascript:void 0"); } catch (e) { console.println(e.name); }"#,
        "1",
        "",
        false,
    ));
    assert!(ran.edits.is_empty(), "{:?}", ran.edits);
    let members: Vec<&str> = ran.refusals.iter().map(|r| r.member.as_str()).collect();
    assert_eq!(members, ["app.launchURL", "this.getURL"]);
    assert_eq!(ran.log, ["NotAllowedError", "NotAllowedError"]);
}

/// `this.submitForm`'s arguments onto Table 239 and Table 240 (ADR 7253): positional, with the
/// deprecated `bFDF` false meaning HTML (bit 3), `bEmpty` bit 2, a field named by a string.
#[test]
fn submit_form_states_the_submit_form_action_its_arguments_give() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        r#"this.submitForm("https://example.org/cgi", false, true, "name", true);"#,
        "1",
        "",
        true,
    ));
    assert_eq!(ran.ending, Ending::Finished);
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
    assert_eq!(
        ran.edits,
        vec![ScriptEdit::Submit {
            url: "https://example.org/cgi".to_owned(),
            fields: Some(vec!["name".to_owned()]),
            flags: SubmitFlags((1 << 1) | (1 << 2) | (1 << 3)),
            charset: None,
        }]
    );
}

/// The object form, `cSubmitAs` before every deprecated flag (the reference's priority), an empty
/// list submitting no field, and an argument Table 239 cannot state said rather than dropped.
#[test]
fn submit_form_reads_its_object_form_and_says_what_it_cannot_carry() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        r#"this.submitForm({ cURL: "https://example.org/x", cSubmitAs: "xfdf", bPDF: true,
             aFields: [], bCanonical: true, cCharset: "utf-8", cPassword: "secret" });"#,
        "1",
        "",
        true,
    ));
    assert_eq!(
        ran.edits,
        vec![ScriptEdit::Submit {
            url: "https://example.org/x".to_owned(),
            fields: Some(Vec::new()),
            flags: SubmitFlags((1 << 5) | (1 << 9)),
            charset: Some("utf-8".to_owned()),
        }]
    );
    assert!(
        ran.notes.iter().any(|note| note.contains("cPassword")),
        "{:?}",
        ran.notes
    );
}

/// A packaging no submit-form action states is not a request an action raises, so it is refused by
/// name, and the uncaught throw stops the script.
#[test]
fn submit_form_as_xdp_is_refused_by_name() {
    let ran = outcome(&request(
        Trigger::Keystroke,
        r#"this.submitForm({ cURL: "https://example.org/", cSubmitAs: "XDP" }); event.rc = false;"#,
        "1",
        "",
        true,
    ));
    assert!(ran.rc, "the line after the refused call did not run");
    assert!(ran.edits.is_empty(), "{:?}", ran.edits);
    let refusal = ran.refusals.first().expect("the refusal is recorded");
    assert_eq!(refusal.member, "this.submitForm");
    assert!(matches!(refusal.kind, RefusalKind::Unreachable(_)));
    assert!(matches!(ran.ending, Ending::Threw(_)), "{:?}", ran.ending);
}

#[test]
fn every_member_section_4_2_admits_is_carried_or_refused_by_name() {
    // RFC 0008 section 4.2's last 21 names are bridged (ADR 1762); the list stays, as the place a
    // later admitted member waits, and is empty.
    assert!(
        pdf_script::surface::NOT_BRIDGED.is_empty(),
        "{:?}",
        pdf_script::surface::NOT_BRIDGED
    );
    let ran = outcome(&request(
        Trigger::Keystroke,
        "if (event.richValue !== undefined) event.rc = false;",
        "1",
        "",
        true,
    ));
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
    assert!(ran.rc, "a field that is not rich text has no richValue");
}

#[test]
fn validate_and_calculate_hand_back_rc_and_the_value() {
    let ran = outcome(&request(
        Trigger::Validate,
        "if (event.value > 10) event.rc = false;",
        "12",
        "",
        true,
    ));
    assert_eq!(ran.ending, Ending::Finished, "{:?}", ran.ending);
    assert!(!ran.rc, "a validate script's rc false is handed back");
    let ran = outcome(&request(
        Trigger::Calculate,
        "event.value = 6 * 7;",
        "1",
        "",
        false,
    ));
    assert_eq!(ran.value.as_deref(), Some("42"), "{ran:?}");
    assert!(ran.rc);
}

#[test]
fn a_script_that_does_not_parse_says_so() {
    let ran = outcome(&request(Trigger::Format, "event.value = ;", "1", "", false));
    assert!(
        matches!(ran.ending, Ending::Unparsed(_)),
        "{:?}",
        ran.ending
    );
}

#[test]
fn date_answers_the_request_s_moment() {
    let ran = outcome(&request(
        Trigger::Format,
        "event.value = String(new Date().getTime() === new Date().getTime() && Date.now());",
        "",
        "",
        false,
    ));
    assert_eq!(ran.value.as_deref(), Some("1704465015000"), "{ran:?}");
}

#[test]
fn every_refused_member_throws_not_allowed_error_by_name() {
    let kept = pdf_script::surface::REFUSED;
    for row in pdf_script::surface::EXCLUDED.iter().chain(kept) {
        for member in row.members {
            let spelled = format!("{}{member}", row.holder.prefix());
            let reached = match row.holder {
                pdf_script::surface::Holder::Field => format!("event.target.{member}"),
                pdf_script::surface::Holder::Layer => format!("this.getOCGs()[0].{member}"),
                pdf_script::surface::Holder::Bookmark => format!("this.bookmarkRoot.{member}"),
                _ => spelled.clone(),
            };
            // A method answers `typeof` as the reference's would and throws when called; a
            // property throws when read, so `typeof` never answers (ADR 1957).
            let mut asked = request(
                Trigger::Format,
                &format!(
                    "var t = 'threw'; try {{ t = typeof {reached}; {reached}(); }} \
                     catch (e) {{ console.println(t + ' ' + e.name); }}"
                ),
                "1",
                "",
                false,
            );
            asked.document = Some(pdf_model::view::DocumentState {
                info: Vec::new(),
                layers: vec![pdf_model::view::Layer {
                    number: 7,
                    generation: 0,
                    name: "Watermark".to_owned(),
                    on: true,
                    initially_on: true,
                    locked: false,
                    intent: vec!["View".to_owned()],
                }],
                annotations: Vec::new(),
                pages: Vec::new(),
                outline: None,
                fields: None,
            });
            let ran = outcome(&asked);
            assert_eq!(ran.ending, Ending::Finished, "{spelled}: {:?}", ran.ending);
            let met = match row.kind {
                pdf_script::surface::Member::Method => "function",
                pdf_script::surface::Member::Property => "threw",
            };
            assert_eq!(
                ran.log,
                vec![format!("{met} NotAllowedError")],
                "{spelled} throws a NotAllowedError where a script meets it"
            );
            assert_eq!(
                ran.refusals.first().map(|refusal| refusal.member.as_str()),
                Some(spelled.as_str())
            );
            // A Tier 1 member this program keeps out says its own reason, not Tier 2's (ADR 1724).
            let kind = ran.refusals.first().map(|refusal| refusal.kind.clone());
            let expected = if kept.contains(row) {
                RefusalKind::Unreachable(format!("it {}", row.reason))
            } else {
                RefusalKind::Excluded(row.reason.to_owned())
            };
            assert_eq!(kind, Some(expected), "{spelled}'s reason");
        }
    }
}

#[test]
fn a_name_the_reference_has_absent_from_an_acrobat_form_is_not_there() {
    for (holder, member) in pdf_script::surface::ABSENT {
        let spelled = format!("{}{member}", holder.prefix());
        let ran = outcome(&request(
            Trigger::Format,
            &format!(
                "console.println(typeof {spelled}); \
                 try {{ {spelled}.host; }} catch (e) {{ console.println(e.name); }}"
            ),
            "1",
            "",
            false,
        ));
        assert_eq!(ran.ending, Ending::Finished, "{spelled}: {:?}", ran.ending);
        assert_eq!(
            ran.log,
            vec!["undefined".to_owned(), "ReferenceError".to_owned()],
            "{spelled} is not there, as the reference's Acrobat form has it not there"
        );
        assert!(ran.refusals.is_empty(), "{spelled}: {:?}", ran.refusals);
    }
}

#[test]
fn the_reference_s_xfa_example_finds_an_acrobat_form() {
    // The *JavaScript for Acrobat API Reference*'s XFA page, its example verbatim but for the
    // entities: `&#160;` is the no-break space, `&quot;` the quotation mark.
    let line_one = "console.println(\"Document name: \" + this.documentFileName);\n";
    let the_rest = "// The xfa object is undefined in an Acrobat form.\n\
        if ( typeof xfa == \"object\" ) {\n\
        if ( this.dynamicXFAForm )\n\
        console.println(\" \u{a0}This is a dynamic XML form.\");\n\
        else\n\
        console.println(\" \u{a0}This is a static XML form.\");\n\
        if ( this.XFAForeground )\n\
        console.println(\" \u{a0}This document has imported artwork\");\n\
        }\n\
        else console.println(\" \u{a0}This is an Acrobat form.\");\n";
    // Its first line reads a file's name on the reader's machine, which `REFUSED` keeps out by
    // name: the example stops there, and says why.
    let ran = outcome(&request(
        Trigger::Format,
        &format!("{line_one}{the_rest}"),
        "1",
        "",
        false,
    ));
    assert!(matches!(ran.ending, Ending::Threw(_)), "{:?}", ran.ending);
    assert_eq!(
        ran.refusals.first().map(|refusal| refusal.member.as_str()),
        Some("this.documentFileName")
    );
    // The rest is the test the example exists for, and it finds what this processor shows.
    let ran = outcome(&request(Trigger::Format, the_rest, "1", "", false));
    assert_eq!(ran.ending, Ending::Finished, "{:?}", ran.ending);
    assert_eq!(ran.log, vec![" \u{a0}This is an Acrobat form.".to_owned()]);
    assert!(ran.refusals.is_empty(), "{:?}", ran.refusals);
}

#[test]
fn the_bookmark_root_answers_its_parent_and_doc_and_refuses_an_outline_it_was_not_told() {
    // The reference's "Bookmark properties": the root's parent is null and its doc is the Doc it
    // resides in. The walk its "children" example makes reads the outline, which this request does
    // not tell the realm, so the first step throws by name rather than meeting an outline that
    // looks empty (ADRs 1922, 1934).
    let ran = outcome(&request(
        Trigger::Format,
        "var root = this.bookmarkRoot; \
         console.println(String(root.parent === null && root.doc === this)); \
         try { root.children[0].name; } catch (e) { console.println(e.name); } \
         root.createChild('Next Page', 'this.pageNum++');",
        "1",
        "",
        false,
    ));
    assert_eq!(
        ran.log,
        vec!["true".to_owned(), "NotAllowedError".to_owned()],
        "{ran:?}"
    );
    assert!(matches!(ran.ending, Ending::Threw(_)), "{:?}", ran.ending);
    let named: Vec<&str> = ran
        .refusals
        .iter()
        .map(|refusal| refusal.member.as_str())
        .collect();
    assert_eq!(
        named,
        ["Bookmark.children", "Bookmark.createChild"],
        "{:?}",
        ran.refusals
    );
    assert!(
        ran.refusals[0]
            .sentence()
            .contains("is told the document's outline when a script spells bookmarkRoot"),
        "{}",
        ran.refusals[0].sentence()
    );
    assert!(
        ran.refusals[1].sentence().contains("Tier 2"),
        "{}",
        ran.refusals[1].sentence()
    );
}

#[test]
fn a_script_nested_past_the_parser_s_budget_is_stopped_before_it_is_parsed() {
    // Boa 0.22's parser has no depth limit: five hundred nested parentheses overflow an 8 MiB
    // stack. The budget stops the script by name before the parser sees it (ADR 1602).
    let deep = format!("event.value = {}1{};", "(".repeat(500), ")".repeat(500));
    let ran = outcome(&request(Trigger::Format, &deep, "1", "", false));
    assert_eq!(
        ran.ending,
        Ending::Exceeded(Exceeded::Nesting(Budget::FIELD_EVENT.nesting))
    );
    assert_eq!(ran.value, None);
    // At the budget the parser runs, on the realm thread `Engine` gives it: a test's own thread
    // has 2 MiB, which holds about sixty levels.
    let at = format!("event.value = {}2{};", "(".repeat(128), ")".repeat(128));
    let ran = pdf_script::Engine::new(Budget::FIELD_EVENT).run_request(&request(
        Trigger::Format,
        &at,
        "1",
        "",
        false,
    ));
    assert_eq!(ran.value.as_deref(), Some("2"), "{ran:?}");
}

/// The environment variable that turns this test binary into the process that walks deep values.
const DEEP_VALUE: &str = "PDF_SCRIPT_DEEP_VALUE_CHILD";

/// `JSON.stringify`, `flat` and an array's `join` follow a value's nesting by recursing in Rust,
/// where Boa's recursion limit does not count, so a value built in a loop to twenty thousand levels
/// overflowed the stack. Each is held to the nesting budget and stopped by name (review 2487's
/// H04, ADR 9218); a value inside the budget comes out as ECMA-262 sections 25.5.2 and 23.1.3
/// define it. Run in a child process, so that an overflow fails this test rather than aborting the
/// suite.
#[test]
fn a_deep_value_is_a_typed_stop_in_stringify_flat_and_join() {
    let name = "a_deep_value_is_a_typed_stop_in_stringify_flat_and_join";
    if std::env::var_os(DEEP_VALUE).is_some() {
        let off_the_clock = Budget {
            wall: std::time::Duration::from_mins(1),
            ..Budget::FIELD_EVENT
        };
        let deep = "var a = [1]; for (var i = 0; i < 20000; i++) a = [a]; ";
        for (what, walk) in [
            ("JSON.stringify", "event.value = JSON.stringify(a);"),
            (
                "JSON.stringify with a replacer",
                "event.value = JSON.stringify(a, function (k, v) { return v; });",
            ),
            (
                "JSON.stringify with a property list",
                "event.value = JSON.stringify({ x: a }, ['x']);",
            ),
            ("flat", "event.value = a.flat(Infinity).length;"),
            ("join", "event.value = String(a);"),
            ("toLocaleString", "event.value = a.toLocaleString();"),
            (
                "a caught stop",
                "try { JSON.stringify(a); } catch (e) {} event.value = 'caught';",
            ),
        ] {
            let script = format!("{deep}{walk}");
            let budget = off_the_clock;
            let ran = std::thread::Builder::new()
                .stack_size(8 << 20)
                .spawn(move || run(&request(Trigger::Format, &script, "1", "", false), &budget))
                .expect("a thread of 8 MiB")
                .join()
                .expect("the run's thread survives");
            assert_eq!(
                ran.ending,
                Ending::Exceeded(Exceeded::Nesting(Budget::FIELD_EVENT.nesting)),
                "{what}: {:?}",
                ran.sentences()
            );
            assert_eq!(ran.value, None, "{what}");
        }
        // Inside the budget each is the built-in it guards. The expected texts are ECMA-262's:
        // section 25.5.2.2 calls the replacer with the holder as `this`, step 4.b of 25.5.2.1
        // makes an array replacer the keys and their order, 23.1.3.13 flattens to the depth asked.
        for (script, expected) in [
            (
                "var a = [1]; for (var i = 0; i < 100; i++) a = [a]; \
                 event.value = JSON.stringify(a).length + ',' + String(a) + ',' + \
                 a.flat(Infinity).length;",
                "203,1,1",
            ),
            (
                "event.value = JSON.stringify({ a: 1, b: 2 }, \
                 function (k, v) { return k === 'a' ? this.b : v; });",
                "{\"a\":2,\"b\":2}",
            ),
            (
                "event.value = JSON.stringify({ c: 0, b: 1, a: { b: 2, c: 3 } }, ['b', 'a']);",
                "{\"b\":1,\"a\":{\"b\":2}}",
            ),
            (
                "event.value = JSON.stringify([1, [2, [3, [4]]]].flat(2)) + \
                 [1, [2, [3]]].join(';');",
                "[1,2,3,[4]]1;2,3",
            ),
            (
                "event.value = JSON.stringify({ a: [{ b: [] }], c: 'x' }, null, 0);",
                "{\"a\":[{\"b\":[]}],\"c\":\"x\"}",
            ),
        ] {
            let ran = run(
                &request(Trigger::Format, script, "1", "", false),
                &off_the_clock,
            );
            assert_eq!(
                ran.ending,
                Ending::Finished,
                "{script}: {:?}",
                ran.sentences()
            );
            assert_eq!(ran.value.as_deref(), Some(expected), "{script}");
        }
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", name, "--nocapture"])
        .env(DEEP_VALUE, "1")
        .output()
        .expect("the walking process");
    assert!(
        child.status.success(),
        "the child that walked deep values ended {:?}: {}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// The environment variable that turns this test binary into the process that parses deep JSON.
const DEEP_JSON: &str = "PDF_SCRIPT_DEEP_JSON_CHILD";

/// `JSON.parse` of a text built at run time reaches the parser a script's own text reaches, so
/// its nesting is held to the same budget, and a text past it stops the run by name rather than
/// as the parser's `SyntaxError` (review 2483's J05, ADR 4391). Run in a child process, so that a
/// parse that overflowed its thread's stack would fail this test rather than abort the suite.
#[test]
fn a_deep_json_text_is_a_typed_stop() {
    let name = "a_deep_json_text_is_a_typed_stop";
    if std::env::var_os(DEEP_JSON).is_some() {
        // The bound is the nesting, a count, so the wall clock is held out of its way: building
        // the text took longer than `FIELD_EVENT`'s 100 ms with eight tests to one processor
        // (ADR 4998).
        let off_the_clock = Budget {
            wall: std::time::Duration::from_mins(1),
            ..Budget::FIELD_EVENT
        };
        let script = "var s = ''; for (var i = 0; i < 2000; i++) s += '['; \
                      event.value = JSON.parse(s);";
        let ran = std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(move || {
                run(
                    &request(Trigger::Format, script, "1", "", false),
                    &off_the_clock,
                )
            })
            .expect("a thread of 8 MiB")
            .join()
            .expect("the run's thread survives");
        assert_eq!(
            ran.ending,
            Ending::Exceeded(Exceeded::Nesting(Budget::FIELD_EVENT.nesting)),
            "{:?}",
            ran.sentences()
        );
        assert_eq!(ran.value, None);
        // A text inside the budget still parses, and brackets inside a string are one value,
        // not a nesting.
        let ran = run(
            &request(
                Trigger::Format,
                "event.value = JSON.parse('[[1]]')[0][0] + \
                 JSON.parse('[\"' + '['.repeat(300) + '\\\\\"\"]')[0].length;",
                "1",
                "",
                false,
            ),
            &off_the_clock,
        );
        assert_eq!(ran.ending, Ending::Finished, "{:?}", ran.sentences());
        assert_eq!(ran.value.as_deref(), Some("302"));
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", name, "--nocapture"])
        .env(DEEP_JSON, "1")
        .output()
        .expect("the parsing process");
    assert!(
        child.status.success(),
        "the child that parsed deep JSON ended {:?}: {}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
