//! A document's scripts through the confined worker, run by the window's own runner (ADRs 5382,
//! 5397).
//!
//! The worker's viewer is handed a relay per document, and each run is a call the window answers
//! with the runner `viewer_host::scripting` made for the reader's level — the in-process window's.
//! So what is asked here is whether the relay changes anything: a calculation through the worker
//! equals the in-process viewer's, a script that never ends is killed at `pdf_script_worker`'s
//! deadline on this side, a document whose scripts kill their worker `MAX_DEATHS` times stops
//! running scripts with the in-process sentence, and at `off` the worker calls nothing.
//!
//! The runs need `pdf-script-worker`, which only its `engine` feature builds:
//! `cargo build -p pdf-script-worker --features engine --bins` puts it where the window's runner
//! looks. Where it is not built, a test that needs it says so and stops, as a corpus test does
//! without its corpus.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use viewer_confined::{Confined, Reply};
use viewer_core::{Answer, Command, Committing, DocumentId, Edit, Event, Query, Viewer};
use viewer_host::Scripts;

/// The document every test opens.
const DOCUMENT: DocumentId = DocumentId(1);

/// A calculation no budget of the engine's own sees: a native call whose callback loops just under
/// the per-frame limit, a hundred thousand times. Only the window's deadline ends it.
const ENDLESS: &str = "var a = new Array(100000).fill(0); \
                       a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; }); \
                       event.value = 'finished';";

/// A one-page form: `A`, a text field holding `1`, and `Total`, whose §12.6.3 calculation script
/// is `calculation` and which §12.7.3's `/CO` names.
fn form(calculation: &str) -> Vec<u8> {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /CO [5 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /V (1) /Rect [10 10 210 40] \
         /DA (/Helv 10 Tf 0 g) >>"
            .to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Total) /V (0) /Rect [10 50 210 80] \
             /DA (/Helv 10 Tf 0 g) /AA << /C << /S /JavaScript /JS ({calculation}) >> >> >>"
        ),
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

/// A calculation that is not one `AF*` call, so that Tier 0 does not run it and the runner does.
const DOUBLED: &str = "event.value = String\\(Number\\(this.getField\\('A'\\).value\\) * 2\\);";

/// Whether `pdf-script-worker` is where the window's runner looks: the variable that names it, or
/// beside this binary and one directory up. Says so where it is not.
fn script_worker_is_built() -> bool {
    let here = if let Some(named) = std::env::var_os(pdf_script_worker::WORKER_PATH_VARIABLE) {
        std::path::Path::new(&named).is_file()
    } else {
        let name = format!(
            "{}{}",
            pdf_script_worker::WORKER_PROGRAM,
            std::env::consts::EXE_SUFFIX
        );
        std::env::current_exe()
            .ok()
            .and_then(|exe| pdf_sandbox::beside::program(&exe, &name))
            .is_some()
    };
    if !here {
        eprintln!(
            "skipped: `{}` is not built; `cargo build -p pdf-script-worker --features engine \
             --bins` builds it",
            pdf_script_worker::WORKER_PROGRAM
        );
    }
    here
}

/// The commands that open `bytes` at the reader's `level`, as the window sends them.
fn opening(bytes: &[u8], level: Scripts) -> Vec<Command> {
    vec![
        Command::Resize {
            width: 400,
            height: 400,
            scale: 1.0,
        },
        Command::Scripts(viewer_host::scripting(level)),
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        },
    ]
}

/// `A` typed as `typed` and committed, as a window sends a person's entry.
fn filling(typed: &str) -> [Command; 2] {
    [
        Command::Edit(Edit::SetField {
            field: "A".into(),
            value: pdf_model::view::Entered::Text(typed.to_owned()),
        }),
        Command::CommitField {
            field: "A".into(),
            by: Committing::Enter,
        },
    ]
}

/// A confined viewer with `bytes` open at `level`.
fn confined(bytes: &[u8], level: Scripts) -> Confined {
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle_all(&opening(bytes, level))
        .expect("the opening crosses");
    confined
}

/// The commands that open `bytes` at `level` as [`opening`] does, with [`unhurried`]'s runners
/// and sequence budget in place of `viewer_host::scripting`'s, for a test whose subject is what a
/// run leaves rather than how long it takes.
fn opening_unhurried(bytes: &[u8], level: Scripts) -> Vec<Command> {
    let mut commands = opening(bytes, level);
    let at = commands
        .iter()
        .position(|command| matches!(command, Command::Scripts(_)))
        .expect("the opening states its level");
    commands.splice(at..=at, unhurried(level));
    commands
}

/// A confined viewer that has handled [`opening_unhurried`].
fn confined_unhurried(bytes: &[u8], level: Scripts) -> Confined {
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle_all(&opening_unhurried(bytes, level))
        .expect("the opening crosses");
    confined
}

/// Fills `A` through the worker, and answers every sentence a report said on the way.
fn fill_through(confined: &mut Confined, typed: &str) -> Vec<String> {
    let mut said = Vec::new();
    for command in filling(typed) {
        for event in confined.handle(&command).expect("the entry crosses") {
            if let Event::Reported { notes, .. } = event {
                said.extend(notes);
            }
        }
    }
    said
}

/// The form's fields as the worker's viewer holds them.
fn fields_through(confined: &mut Confined) -> Vec<viewer_core::FormField> {
    let Reply::Fields(fields) = confined.query(Query::Fields).expect("the form crosses") else {
        panic!("the page states a form");
    };
    fields
}

/// `Total`'s value as `fields` show it.
fn total(fields: &[viewer_core::FormField]) -> String {
    let total = fields
        .iter()
        .find(|field| field.name.qualified == "Total")
        .expect("the form states Total");
    format!("{:?}", total.value)
}

/// A calculation through the worker leaves the form as the in-process viewer leaves it: the same
/// runner, asked from the other side of the boundary, assigned the same value. Both sides are
/// given [`unhurried`]'s clocks, so the comparison is not a race with the machine (ADR 8727).
#[test]
fn a_calculation_through_the_worker_is_the_in_process_one() {
    if !script_worker_is_built() {
        return;
    }
    let bytes = form(DOUBLED);
    let mut through = confined_unhurried(&bytes, Scripts::On);
    let said = fill_through(&mut through, "21");
    let crossed = fields_through(&mut through);

    let mut here = Viewer::new(400, 400, 1.0);
    for command in opening_unhurried(&bytes, Scripts::On)
        .into_iter()
        .chain(filling("21"))
    {
        for _ in here.handle(command) {}
    }
    let Answer::Fields(ours) = here.query(Query::Fields) else {
        panic!("the page states a form here too");
    };

    assert!(
        total(&crossed).contains("42"),
        "the calculation ran through the worker: {} ({said:?})",
        total(&crossed)
    );
    assert_eq!(
        crossed, ours,
        "the form through the worker is the form here"
    );
    assert!(
        through.script_calls() > 0,
        "the run was the window's runner's"
    );
}

/// A calculation that never ends is killed at the deadline by the window's runner, and the field
/// keeps its value: the worker added no budget, and its command answered.
#[test]
fn a_looping_script_is_killed_at_the_deadline_on_this_side() {
    if !script_worker_is_built() {
        return;
    }
    let mut through = confined(&form(ENDLESS), Scripts::On);
    let started = Instant::now();
    let said = fill_through(&mut through, "21");
    let spent = started.elapsed();

    assert!(
        total(&fields_through(&mut through)).contains("\"0\""),
        "Total keeps its value: {}",
        total(&fields_through(&mut through))
    );
    let deadline = pdf_script_worker::DEADLINE.as_millis();
    assert!(
        said.iter().any(
            |sentence| sentence.contains("the calculate script of Total")
                && sentence.contains(&format!("not answered after {deadline} ms"))
        ),
        "the in-process sentence for a run past the deadline: {said:?}"
    );
    // Slow machines start workers slowly; a minute is what no deadline could be mistaken for.
    assert!(
        spent < Duration::from_mins(1),
        "the command answered after the kill, in {spent:?}"
    );
}

/// After `MAX_DEATHS` losses the window's runner starts no further worker, and the next trigger is
/// told so in the sentence an in-process window reads.
#[test]
fn a_document_whose_scripts_kill_their_worker_stops_running_scripts() {
    if !script_worker_is_built() {
        return;
    }
    let mut through = confined(&form(ENDLESS), Scripts::On);
    let mut said = Vec::new();
    for entry in 0..=pdf_script_worker::MAX_DEATHS {
        said = fill_through(&mut through, &entry.to_string());
    }
    assert!(
        said.iter()
            .any(|sentence| sentence.contains("scripts stopped running for this document")),
        "the trigger after the last loss: {said:?}"
    );
}

/// At `off` the worker's viewer is handed no runner, so it calls the window for nothing and no
/// script worker is started for it; the calculation is reported as not run.
#[test]
fn at_off_the_worker_calls_nothing() {
    let mut through = confined(&form(DOUBLED), Scripts::Off);
    let said = fill_through(&mut through, "21");
    assert_eq!(
        through.script_calls(),
        0,
        "nothing relayed at off: {said:?}"
    );
    assert!(
        total(&fields_through(&mut through)).contains("\"0\""),
        "nothing calculated"
    );
}

/// **At `on` a document whose scripts have not run is polled without a call** (ADR 5416): the
/// window holds no runner for a relay that has asked for no run, so each of the viewer's polls
/// after a command is answered in the worker, and a key typed into a field and a scroll cross with
/// no call. **Nor, once its run has finished, is it polled again** (ADR 5447): the run's answer says
/// the window's runner holds nothing, so the scroll after it crosses with no call either. The run is
/// held to [`unhurried`]'s clocks: that it ran and what it leaves polled are the claim, not how
/// soon (ADR 8822).
#[test]
fn at_on_a_document_whose_scripts_hold_nothing_is_polled_without_a_call() {
    let mut through = confined_unhurried(&form(DOUBLED), Scripts::On);
    let [typed, _] = filling("21");
    through.handle(&typed).expect("the key crosses");
    through
        .handle(&Command::Scroll { dx: 0.0, dy: 1.0 })
        .expect("the scroll crosses");
    assert_eq!(through.script_calls(), 0, "no poll was asked of the window");
    if !script_worker_is_built() {
        return;
    }
    let said = fill_through(&mut through, "21");
    assert!(
        total(&fields_through(&mut through)).contains("\"42\""),
        "the calculation ran: {said:?}"
    );
    let ran = through.script_calls();
    assert!(ran > 0, "the run was the window's runner's");
    through
        .handle(&Command::Scroll { dx: 0.0, dy: 1.0 })
        .expect("the scroll crosses");
    assert_eq!(
        through.script_calls(),
        ran,
        "after a run that finished, no poll is asked of the window"
    );
}

/// A calculation that asks the person, then assigns once answered; once `Total` holds what it
/// assigns, the recalculation that assignment causes asks nothing.
const ASKING: &str = "if \\(event.value != '7'\\) app.alert\\('sure?'\\); event.value = '7';";

/// **A script waiting on a person keeps its polls asked until it has finished** (ADR 5447): while
/// the window's runner holds the question, every command's polls are the window's to answer — the
/// answer has to reach the script, and its result has to come back — and once the answered run has
/// resumed and been taken, the runner holds nothing and the polls stop. Its runs are held to
/// [`unhurried`]'s clocks, and the wait for the resumed run outlasts them: a run past its deadline
/// is killed on this side and can never resume, so the wait ends either way (ADR 8822).
#[test]
fn a_script_waiting_on_a_person_is_polled_until_it_has_finished() {
    if !script_worker_is_built() {
        return;
    }
    let mut through = confined_unhurried(&form(ASKING), Scripts::On);
    let mut asked = false;
    for command in filling("21") {
        for event in through.handle(&command).expect("the entry crosses") {
            asked |= matches!(event, Event::ScriptAsking { .. });
        }
    }
    assert!(asked, "the script's question crossed");
    let holding = through.script_calls();
    through
        .handle(&Command::Scroll { dx: 0.0, dy: 1.0 })
        .expect("the scroll crosses");
    assert!(
        through.script_calls() > holding,
        "a question held keeps the polls asked"
    );
    through
        .handle(&Command::AnswerScript {
            document: DOCUMENT,
            answer: viewer_core::ScriptAnswer::Pressed(viewer_core::AlertButton::Ok),
        })
        .expect("the answer crosses");
    let began = Instant::now();
    while !total(&fields_through(&mut through)).contains("\"7\"") {
        assert!(
            began.elapsed() < OUT_OF_THE_WAY * 2,
            "the answered script resumed"
        );
        through
            .handle(&Command::Tick { millis: 0 })
            .expect("the tick crosses");
    }
    let resumed = through.script_calls();
    through
        .handle(&Command::Scroll { dx: 0.0, dy: 1.0 })
        .expect("the scroll crosses");
    assert_eq!(
        through.script_calls(),
        resumed,
        "a run that has resumed and been taken leaves nothing to poll"
    );
}

/// **A batch crosses at once while a level that runs is held, and every call made inside it is
/// answered** (ADR 5486): the window writes the whole batch before it reads, a command in it asks
/// the window's runner, and the worker's link holds the commands written ahead of that call's
/// answer for its reader. The calculation committed inside a batch assigns what it assigns one
/// command at a time, and a question held keeps every command of a later batch polling the window.
/// Its runs are held to [`unhurried`]'s clocks: what the batch answers is the claim, not how soon.
#[test]
fn a_batch_crosses_at_once_and_the_calls_inside_it_are_answered() {
    if !script_worker_is_built() {
        return;
    }
    let mut through = confined_unhurried(&form(DOUBLED), Scripts::On);
    let mut batch = Vec::from(filling("21"));
    batch.push(Command::Scroll { dx: 0.0, dy: 1.0 });
    through.handle_all(&batch).expect("the batch crosses");
    assert!(
        through.script_calls() > 0,
        "the run inside the batch was the window's runner's"
    );
    assert!(
        total(&fields_through(&mut through)).contains("\"42\""),
        "the calculation ran inside the batch"
    );

    let mut asking = confined_unhurried(&form(ASKING), Scripts::On);
    let asked = asking
        .handle_all(&filling("21"))
        .expect("the entry crosses")
        .into_iter()
        .any(|event| matches!(event, Event::ScriptAsking { .. }));
    assert!(asked, "the script's question crossed");
    let holding = asking.script_calls();
    let scroll = || Command::Scroll { dx: 0.0, dy: 1.0 };
    asking
        .handle_all(&[scroll(), scroll(), scroll(), scroll()])
        .expect("the batch crosses");
    assert!(
        asking.script_calls() >= holding.saturating_add(4),
        "each command of the batch polled the window: {} after {holding}",
        asking.script_calls()
    );
    // Still in step: a query after the batch is answered as a query.
    assert!(!total(&fields_through(&mut asking)).contains("\"7\""));
}

/// A calculation that sounds the reference's second sound and asks for the console, then assigns.
const SOUNDING: &str =
    "app.beep\\(2\\); console.show\\(\\); console.clear\\(\\); event.value = '7';";

/// The beeps and console requests among `events`, as the comparison reads them.
fn sounded(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .filter(|event| matches!(event, Event::Beep { .. } | Event::Console { .. }))
        .map(|event| format!("{event:?}"))
        .collect()
}

/// **A script's beep and console requests cross as the in-process viewer raises them** (ADR 5445):
/// the run is the window's runner's, its outcome carries `app.beep` and `console.show` and
/// `console.clear` back to the worker's viewer, and the viewer raises `Event::Beep` and
/// `Event::Console` after the command, the same events in the same order as in process. Both
/// sides' runs are held to [`unhurried`]'s clocks: a run killed at the quarter-second deadline
/// keeps nothing it raised, and a loaded machine would decide the comparison (ADR 8822).
#[test]
fn a_script_s_beep_and_console_cross_as_the_in_process_viewer_raises_them() {
    if !script_worker_is_built() {
        return;
    }
    let bytes = form(SOUNDING);
    let mut through = confined_unhurried(&bytes, Scripts::On);
    let mut crossed = Vec::new();
    for command in filling("21") {
        crossed.extend(sounded(
            through.handle(&command).expect("the entry crosses"),
        ));
    }

    let mut here = Viewer::new(400, 400, 1.0);
    let mut ours = Vec::new();
    for command in opening_unhurried(&bytes, Scripts::On)
        .into_iter()
        .chain(filling("21"))
    {
        ours.extend(sounded(here.handle(command)));
    }

    assert_eq!(
        crossed.len(),
        3,
        "a beep and two console requests through the worker: {crossed:?}"
    );
    assert_eq!(
        crossed, ours,
        "the events through the worker are the events here"
    );
}

/// A hybrid form of one subform `form1` (ISO 32000-2 §12.7.9, XFA 3.3): the input `Units`; `Total`,
/// whose `FormCalc` calculation is `Units * 2`; `Triple`, whose JavaScript calculation is
/// `Units.rawValue * 3`; and `Mark`, whose JavaScript calculation assigns `Units`' value to `Echo`
/// through its raw value, each with a widget down the page. A script element's content type names
/// its language.
fn hybrid_form() -> Vec<u8> {
    let javascript = "contentType=\"application/x-javascript\"";
    let field = |name: &str, calculation: &str| {
        format!(
            "<field name=\"{name}\"><ui><textEdit/></ui><value><text/></value>{calculation}</field>"
        )
    };
    let fields = [
        field("Units", ""),
        field("Total", "<calculate><script>Units * 2</script></calculate>"),
        field(
            "Triple",
            &format!("<calculate><script {javascript}>Units.rawValue * 3</script></calculate>"),
        ),
        field("Echo", ""),
        field(
            "Mark",
            &format!(
                "<calculate><script {javascript}>Echo.rawValue = Units.rawValue; 1</script>\
                 </calculate>"
            ),
        ),
    ]
    .concat();
    let named = ["Units", "Total", "Triple", "Echo", "Mark"];
    let stream = |text: &str| {
        format!(
            "<< /Length {} >>\nstream\n{text}\nendstream",
            text.len().saturating_add(1)
        )
    };
    let template = format!(
        "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"><subform name=\"form1\">\
         {fields}</subform></template>"
    );
    let datasets = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                    <xfa:data><form1><Units>1</Units></form1></xfa:data></xfa:datasets>";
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
        stream(&template),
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

/// The hybrid form presented, then Units typed as 21 and committed: the two moments a form's
/// calculations run at (XFA 3.3 page 379), as a window sends them.
fn presenting_and_typing() -> Vec<Command> {
    let units: pdf_model::view::QualifiedName = "form1[0].Units[0]".into();
    vec![
        Command::Presented,
        Command::Edit(Edit::SetField {
            field: units.clone(),
            value: pdf_model::view::Entered::Text("21".to_owned()),
        }),
        Command::CommitField {
            field: units,
            by: Committing::Enter,
        },
    ]
}

/// Every note `events` reported.
fn notes_of(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

/// A deadline, a wall and a sequence budget no run of these tests is meant to reach.
const OUT_OF_THE_WAY: Duration = Duration::from_mins(1);

/// What both sides are told after the open: sequences held to [`OUT_OF_THE_WAY`], then scripts
/// run at `level` by `viewer_host::scripting`'s runners with their deadline and wall held to it
/// too (ADRs 5014, 8727).
///
/// The form tests ask whether the worker's form and the in-process one agree, and every clock
/// between a keystroke and the calculated value makes that answer a measure of the machine: a
/// calculation's questions cross to the worker's form and back, and on a loaded machine they
/// outlast the run's deadline, the form realm's wall or the view state's one-second sequence
/// budget. The run stops, the activation keeps nothing it calculated, and the fields differ for
/// a reason that is not the subject. The first two are the runner's, stated through
/// `viewer_host::scripting_held_to` at every level so that `warn`'s sentence and the desk a held
/// question crosses are the product's; the third is `Command::SequenceBudget` (ADRs 7333, 7389).
fn unhurried(level: Scripts) -> [Command; 2] {
    let clocks = viewer_host::ScriptClocks {
        deadline: OUT_OF_THE_WAY,
        wall: OUT_OF_THE_WAY,
    };
    [
        Command::SequenceBudget(OUT_OF_THE_WAY),
        Command::Scripts(viewer_host::scripting_held_to(level, clocks)),
    ]
}

/// The hybrid form at `level` through the worker and in process: each side's fields once the
/// commands have been handled, the notes each reported, and the calls the worker made.
///
/// Both sides open the document with scripts off and are then given [`unhurried`], so that the
/// same runners and the same budget stand over both.
fn the_form_on_both_sides(
    level: Scripts,
) -> (
    Vec<viewer_core::FormField>,
    Vec<String>,
    Vec<viewer_core::FormField>,
    Vec<String>,
    usize,
) {
    let bytes = hybrid_form();
    let mut through = confined(&bytes, Scripts::Off);
    through
        .handle_all(&unhurried(level))
        .expect("the level and the budget cross");
    let mut said_through = Vec::new();
    for command in presenting_and_typing() {
        said_through.extend(notes_of(
            through.handle(&command).expect("the command crosses"),
        ));
    }
    let crossed = fields_through(&mut through);

    let mut here = Viewer::new(400, 400, 1.0);
    let mut said_here = Vec::new();
    for command in opening(&bytes, Scripts::Off)
        .into_iter()
        .chain(unhurried(level))
    {
        for _ in here.handle(command) {}
    }
    for command in presenting_and_typing() {
        said_here.extend(notes_of(here.handle(command).collect::<Vec<_>>()));
    }
    let Answer::Fields(ours) = here.query(Query::Fields) else {
        panic!("the page states a form here too");
    };
    (
        crossed,
        said_through,
        ours,
        said_here,
        through.script_calls(),
    )
}

/// The value of the field `form1[0].<short>[0]` as `fields` show it.
fn xfa_value(fields: &[viewer_core::FormField], short: &str) -> String {
    let qualified = format!("form1[0].{short}[0]");
    let field = fields
        .iter()
        .find(|field| field.name.qualified == qualified)
        .expect("the form states the field");
    format!("{:?}", field.value)
}

/// **A form's scripts through the worker leave the form as the in-process viewer leaves it**
/// (ADR 5501): the window's runner runs each `FormCalc` and JavaScript calculation, asking the
/// worker's form what the script reads and telling it what the script assigns, and the fields
/// afterwards — the calculated values, the value a script assigned to another field — are the
/// in-process viewer's, from the same document and the same keystrokes.
#[test]
fn a_form_s_calculations_through_the_worker_are_the_in_process_ones() {
    if !script_worker_is_built() {
        return;
    }
    let (crossed, said_through, ours, said_here, calls) = the_form_on_both_sides(Scripts::On);
    for (short, value) in [("Total", "42"), ("Triple", "63"), ("Echo", "21")] {
        assert!(
            xfa_value(&crossed, short).contains(value),
            "{short} through the worker is {value}: {} ({said_through:?})",
            xfa_value(&crossed, short)
        );
    }
    assert_eq!(
        crossed, ours,
        "the form through the worker is the form here"
    );
    assert_eq!(said_through, said_here, "and so is what each side said");
    assert!(calls > 0, "the runs were the window's runner's");
}

/// **At `warn` the runner's sentence about a form's scripts crosses too** (ADR 5501): the
/// activation asks the runner once what it says of form scripts that ran, and the window's runner
/// answers with the in-process sentence.
#[test]
fn at_warn_a_form_s_runs_are_said_as_in_process() {
    if !script_worker_is_built() {
        return;
    }
    let (crossed, said_through, ours, said_here, _) = the_form_on_both_sides(Scripts::Warn);
    assert_eq!(
        crossed, ours,
        "the form through the worker is the form here"
    );
    assert!(
        said_here
            .iter()
            .any(|note| note.contains("its form's calculations ran")),
        "the in-process viewer says that the form's scripts ran: {said_here:?}"
    );
    assert_eq!(said_through, said_here, "and the worker says what it says");
}

/// What the scripts said among `events`, as the comparison reads it: the notes and each question
/// put to the person. Drawing is not compared, because the worker draws the page itself where the
/// in-process viewer asks its host to.
fn reported(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                Event::Reported { .. }
                    | Event::ScriptAsking { .. }
                    | Event::AskingToRunScripts { .. }
                    | Event::ScriptQuestionWithdrawn { .. }
            )
        })
        .map(|event| format!("{event:?}"))
        .collect()
}

/// The steps of [`a_level_handed_over_after_the_open_asks_as_in_process`] at `level`: the level
/// handed over, the entry typed, and at *ask* the person's yes to running the document's scripts.
fn steps(level: Scripts) -> Vec<Vec<Command>> {
    let mut steps = vec![Vec::from(unhurried(level)), Vec::from(filling("21"))];
    if level == Scripts::Ask {
        steps.push(vec![Command::AnswerScripts {
            document: DOCUMENT,
            proceed: true,
        }]);
    }
    steps
}

/// Whether `events` hold a question a script put to the person.
fn asks(events: &[String]) -> bool {
    events.iter().any(|event| event.starts_with("ScriptAsking"))
}

/// **A level handed over after the open takes effect without reopening, at every level, as it
/// does in process** (CLAUDE.md's four levels, ADR 1616): the confined viewer opens the asking
/// form at `off`, is given each level, and a person types and answers as before. The runner that
/// arrives late walks Table 224's `/CO` over the values already there, so at `on` and `warn` the
/// calculation's `app.alert` crosses with the level itself, and the entry typed afterwards waits
/// behind it; at *ask* the entry asks whether the document's scripts run, and the walk follows the
/// answer; at `off` nothing asks. Each step's events are the in-process viewer's, a batch sent
/// while the question is held polls the window once a command, and the answered run resumes.
#[test]
fn a_level_handed_over_after_the_open_asks_as_in_process() {
    if !script_worker_is_built() {
        return;
    }
    for level in [Scripts::Off, Scripts::On, Scripts::Warn, Scripts::Ask] {
        let bytes = form(ASKING);
        let mut through = confined(&bytes, Scripts::Off);
        let mut here = Viewer::new(400, 400, 1.0);
        for command in opening(&bytes, Scripts::Off) {
            for _ in here.handle(command) {}
        }
        let mut asked_at = None;
        for (step, (theirs, ours)) in steps(level).into_iter().zip(steps(level)).enumerate() {
            let crossed = reported(through.handle_all(&theirs).expect("the step crosses"));
            let ours = reported(
                ours.into_iter()
                    .flat_map(|command| here.handle(command).collect::<Vec<_>>()),
            );
            assert_eq!(
                crossed, ours,
                "{level:?}, step {step}: the worker says what we say"
            );
            if asks(&crossed) {
                asked_at.get_or_insert(step);
            }
        }
        let expected = match level {
            Scripts::Off => None,
            Scripts::Ask => Some(2),
            _ => Some(0),
        };
        assert_eq!(asked_at, expected, "{level:?}: where the question crossed");
        if expected.is_none() {
            assert_eq!(
                through.script_calls(),
                0,
                "at off the window is never called"
            );
            continue;
        }
        let holding = through.script_calls();
        let scroll = || Command::Scroll { dx: 0.0, dy: 1.0 };
        through
            .handle_all(&[scroll(), scroll(), scroll(), scroll()])
            .expect("the batch crosses");
        assert!(
            through.script_calls() >= holding.saturating_add(4),
            "{level:?}: each command of the batch polled the window: {} after {holding}",
            through.script_calls()
        );
        through
            .handle(&Command::AnswerScript {
                document: DOCUMENT,
                answer: viewer_core::ScriptAnswer::Pressed(viewer_core::AlertButton::Ok),
            })
            .expect("the answer crosses");
        let began = Instant::now();
        while !total(&fields_through(&mut through)).contains("\"7\"") {
            assert!(
                began.elapsed() < OUT_OF_THE_WAY,
                "{level:?}: the answered script resumed"
            );
            through
                .handle(&Command::Tick { millis: 0 })
                .expect("the tick crosses");
        }
    }
}

/// A maker whose runners do nothing, and which holds how many of them are alive.
#[derive(Debug, Default)]
struct Counted(std::sync::Arc<()>);

/// One of [`Counted`]'s runners, alive as long as the window holds it.
#[derive(Debug)]
struct Idle(#[expect(dead_code, reason = "held to be counted")] std::sync::Arc<()>);

impl viewer_core::ScriptRunners for Counted {
    fn runner(&self) -> std::sync::Arc<dyn pdf_model::view::ScriptRunner> {
        std::sync::Arc::new(Idle(std::sync::Arc::clone(&self.0)))
    }
}

impl pdf_model::view::ScriptRunner for Idle {
    fn run(&self, _: &pdf_model::view::ScriptEvent<'_>) -> pdf_model::view::ScriptResult {
        pdf_model::view::ScriptResult {
            rc: true,
            value: Some("ran".to_owned()),
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// **A document's runner goes with the document** (ADR 9571): the seventieth
/// scripted document one window opens runs its scripts as the first did, past the sixty-four a
/// window runs at once, whether each took the last one's place or was closed; and the window
/// holds one runner throughout rather than one for every document it ever showed.
#[test]
fn a_document_s_runner_is_let_go_when_the_document_closes() {
    let alive = std::sync::Arc::new(());
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Scripts(viewer_core::Scripting::Run(
            std::sync::Arc::new(Counted(std::sync::Arc::clone(&alive))),
        )))
        .expect("the level crosses");
    let held = std::sync::Arc::strong_count(&alive);
    for opened in 0..70_u32 {
        confined
            .handle(&Command::Open {
                id: DOCUMENT,
                bytes: form(DOUBLED).into(),
                password: None,
                fragment: None,
            })
            .expect("the open crosses");
        let said = fill_through(&mut confined, "2");
        assert!(
            !said.iter().any(|note| note.contains("not run")),
            "document {opened}: {said:?}"
        );
        assert!(
            total(&fields_through(&mut confined)).contains("ran"),
            "document {opened}"
        );
        assert_eq!(
            std::sync::Arc::strong_count(&alive),
            held.saturating_add(1),
            "document {opened}: one runner is held"
        );
        if opened % 2 == 0 {
            confined
                .handle(&Command::Close(DOCUMENT))
                .expect("the close crosses");
            assert_eq!(std::sync::Arc::strong_count(&alive), held);
        }
    }
}
