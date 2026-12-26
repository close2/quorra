//! A test host that supplies a level and drives triggers end to end through the confined worker.
//!
//! No window supplies a level for scripts yet — RFC 0008 section 11 item 3 (e) — so the host here is
//! the smallest that does: it holds a level, and at `on` hands a view state a [`ScriptWorker`]
//! through `ViewState::run_scripts_with`, the one place a host's level reaches the view (ADR 1591);
//! at `off` it hands nothing. Everything after that is the real path: the view state raises Table
//! 199's `/K` and `/F`, the runner starts `pdf-script-worker` at the first of them, the worker
//! confines itself under `pdf_sandbox::lockdown::Profile::Script` and runs the script, and the
//! outcome crosses back (ADRs 1608, 1609).
//!
//! The losses are driven through the runner directly, with a hand-made event, because a script
//! written to kill its worker is not a form anyone fills in.

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code: an explanatory panic is the intended failure, and the open cost is printed \
              for the record"
)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_model::aform::Trigger;
use pdf_model::view::{
    AnnotationReach, AnnotationState, DocumentState, Entered, FieldState, Layer, ScriptEvent,
    ScriptRunner, ScriptSite, ViewState,
};
use pdf_script_worker::{
    ANSWER_WAIT, Cause, DEADLINE, HeldClock, LocalOffset, MAX_DEATHS, ScriptWorker,
};
use pdf_syntax::Document;

/// The worker program Cargo built beside this test.
const WORKER: &str = env!("CARGO_BIN_EXE_pdf-script-worker");

/// A deadline no run of these tests is meant to reach, for a test whose verdict is the worker's own
/// death: the run then ends at the worker's signal, however slow the machine, and a worker that
/// does not die fails the test on [`Cause::Deadline`] after this rather than hanging it (ADR 1794).
const OUT_OF_THE_WAY: Duration = Duration::from_mins(1);

/// A moment short of `wait`, so that a test can stand its held clock just before the wait ends.
fn just_short_of(wait: Duration) -> Duration {
    wait.saturating_sub(Duration::from_nanos(1))
}

/// RFC 0008 section 6.3's level, as far as a host that has no dialogue needs it: `ask` and `warn`
/// supply a runner as `on` does, and differ in what the host says around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Off,
    On,
}

/// The smallest host that supplies a level.
struct Host {
    document: Document,
    view: ViewState,
    worker: Arc<ScriptWorker>,
}

impl Host {
    /// Opens `document` at `level`. The worker is constructed either way, so that a test can ask
    /// whether it was started; at `off` the view state is never handed it.
    fn open(document: Document, level: Level) -> Self {
        let worker = Arc::new(ScriptWorker::with_program(WORKER));
        let mut view = ViewState::of(&document);
        if level == Level::On {
            let runner: Arc<dyn ScriptRunner> = worker.clone();
            view.run_scripts_with(Some(runner));
        }
        Self {
            document,
            view,
            worker,
        }
    }

    fn type_into(&mut self, field: &str, text: &str) -> usize {
        self.view
            .set_field(&self.document, field, &Entered::Text(text.to_owned()))
    }

    fn commit(&mut self, field: &str) {
        self.view.commit_field(&self.document, field);
    }

    fn displayed(&self, field: &str) -> Option<String> {
        self.view.displayed_value(&self.document, field)
    }
}

/// A one-page document with one text field, `Amount`, whose `/AA` holds `actions`.
fn document(actions: &str) -> Document {
    document_with(actions, "")
}

/// [`document`], its catalog stating `catalog` as well.
fn document_with(actions: &str, catalog: &str) -> Document {
    let bodies = [
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Amount) /Rect [10 10 210 40] \
             /DA (/Helv 10 Tf 0 g) /AA << {actions} >> >>"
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
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// A keystroke script that refuses an `x`, and a format script that brackets the value: neither is
/// one `AF*` call, so Tier 0 runs neither and both go to the runner.
const SCRIPTS: &str = "/K << /S /JavaScript /JS (if \\(event.change == 'x'\\) event.rc = false;) >> \
                       /F << /S /JavaScript /JS (event.value = '<' + event.value + '>';) >>";

/// One format event on `Total`, for the tests that drive the runner directly.
fn format_event(script: &str) -> ScriptEvent<'_> {
    ScriptEvent {
        site: ScriptSite::Field(Trigger::Format),
        field: "Total",
        label: "",
        script,
        value: "12",
        change: "",
        selection: (0, 0),
        will_commit: false,
        source: "",
        fields: &[],
        page: 0,
        pages: 1,
        commit_key: None,
        field_full: false,
        change_ex: "",
        dirty: false,
        document: None,
        view: pdf_model::view::WindowView::default(),
        keys: pdf_model::view::Keys::default(),
        rich_value: "",
    }
}

#[test]
fn at_off_no_worker_is_started_and_each_script_is_reported() {
    let mut host = Host::open(document(SCRIPTS), Level::Off);
    assert!(host.type_into("Amount", "x") > 0, "nothing refused the x");
    host.commit("Amount");
    assert_eq!(host.displayed("Amount").as_deref(), Some("x"));
    assert_eq!(host.worker.spawns(), 0);
    assert!(
        host.view
            .script_reports()
            .iter()
            .all(|sentence| sentence.contains("a script this tier does not run")),
        "{:?}",
        host.view.script_reports()
    );
}

#[test]
fn at_on_the_first_trigger_starts_the_worker_and_the_scripts_run_in_it() {
    let mut host = Host::open(document(SCRIPTS), Level::On);
    assert_eq!(
        host.worker.spawns(),
        0,
        "opening the document started nothing"
    );

    assert_eq!(
        host.type_into("Amount", "x"),
        0,
        "the keystroke script, run in the worker, refused the x"
    );
    assert_eq!(
        host.worker.spawns(),
        1,
        "the first trigger started the worker"
    );
    assert!(host.type_into("Amount", "12") > 0);
    host.commit("Amount");
    assert_eq!(
        host.displayed("Amount").as_deref(),
        Some("<12>"),
        "the format script ran in the worker"
    );
    assert_eq!(
        host.worker.spawns(),
        1,
        "every later trigger used the same worker"
    );
    assert!(
        host.worker.deaths().is_empty(),
        "{:?}",
        host.worker.deaths()
    );

    let cost = host
        .worker
        .open_cost()
        .expect("the first run completed the open cost");
    println!("{}", cost.line());
    assert!(cost.spawn > Duration::ZERO && cost.first_run > Duration::ZERO);
}

/// The kernel granted what the profile asks for, on a kernel that has all three mechanisms.
#[cfg(target_os = "linux")]
#[test]
fn the_worker_reports_the_confinement_its_profile_asks_for() {
    let worker = ScriptWorker::with_program(WORKER);
    let _ = worker.run(&format_event("event.value = 'a';"));
    let confinement = worker.confinement().expect("a worker is running");
    assert!(confinement.is_enforced(), "{confinement:?}");
    assert_eq!(
        confinement.landlock,
        pdf_sandbox::lockdown::LandlockLevel::Enforced
    );
    assert_eq!(confinement.address_space_limit, 96 << 20);
}

/// The window's view crosses to the confined worker with the event, and a script's change to it
/// comes back as the edit a host carries out (ADR 1736).
#[test]
fn the_window_s_view_crosses_to_the_worker_and_a_change_to_it_comes_back() {
    use pdf_model::view::{ScriptEdit, ViewChange, WindowView, ZoomType};
    use pdf_model::viewer_preferences::PageLayout;
    let worker = ScriptWorker::with_program(WORKER);
    let result = worker.run(&ScriptEvent {
        view: WindowView {
            zoom: Some(125.0),
            zoom_type: ZoomType::FitWidth,
            layout: PageLayout::TwoColumnLeft,
        },
        ..format_event("event.value = [zoom, zoomType, layout].join('|'); zoom = 250;")
    });
    assert_eq!(
        result.value.as_deref(),
        Some("125|FitWidth|TwoColumnLeft"),
        "{result:?}"
    );
    assert_eq!(
        result.edits,
        vec![ScriptEdit::View {
            change: ViewChange::Zoom(250.0)
        }]
    );
}

/// A script reads the reader's local time as the host states it, at the run's own moment: an
/// offset of an hour east turns 1970's first instant into one o'clock, and `util.printd`'s format
/// 0 writes the offset it read (ADR 9193). A runner no host stated an offset for reads UTC.
#[test]
fn a_script_reads_the_readers_local_time() {
    let script = "event.value = util.printd(0, new Date(0));";
    let asked = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let seen = Arc::clone(&asked);
    let worker =
        ScriptWorker::with_program(WORKER).with_local_offset(LocalOffset::new(move |moment| {
            seen.store(moment, std::sync::atomic::Ordering::Relaxed);
            3600
        }));
    let result = worker.run(&format_event(script));
    assert_eq!(
        result.value.as_deref(),
        // §7.9.4's `O HH ' mm`, which ISO 32000-2 ends without the apostrophe PDF 1.7 put after
        // the minutes.
        Some("D:19700101010000+01'00"),
        "{result:?}"
    );
    assert!(
        asked.load(std::sync::atomic::Ordering::Relaxed) > 0,
        "the offset is asked at the run's moment"
    );
    let unstated = ScriptWorker::with_program(WORKER).run(&format_event(script));
    assert_eq!(
        unstated.value.as_deref(),
        Some("D:19700101000000Z"),
        "{unstated:?}"
    );
}

/// The allocation a budget admits at face value runs under the ceiling, and a repeat past the
/// loop-iteration limit is stopped by name before Boa reserves room for it — which, unstopped,
/// was 384 MiB and the worker's abort (ADR 1609).
///
/// The bounds under test are counts — bytes and iterations — so the run is held off the clock:
/// zeroing sixteen mebibytes on one loaded processor takes longer than `FIELD_EVENT`'s 100 ms of
/// wall, and the deadline kills at 250 ms. The host states both out of the way (ADR 5014).
#[test]
fn what_the_budgets_admit_runs_and_what_they_refuse_is_named_not_fatal() {
    let worker = ScriptWorker::with_program(WORKER)
        .with_deadline(OUT_OF_THE_WAY)
        .with_wall(OUT_OF_THE_WAY);
    let buffer = worker.run(&format_event(
        "var b = new ArrayBuffer(16777216); event.value = String(b.byteLength);",
    ));
    assert_eq!(buffer.value.as_deref(), Some("16777216"), "{buffer:?}");

    let repeat = worker.run(&format_event(
        "var s = 'x'.repeat(16777216); event.value = String(s.length);",
    ));
    assert_eq!(repeat.value, None);
    assert!(
        repeat
            .report
            .iter()
            .any(|sentence| sentence.contains("100000 iterations")),
        "{repeat:?}"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
    assert_eq!(worker.spawns(), 1);
}

/// The wall a host states is the one the worker holds a run to (ADR 5014): a millisecond ends a
/// loop of a few million iterations by its wall, named, and the worker lives.
#[test]
fn the_wall_a_host_states_is_the_one_the_worker_holds_a_run_to() {
    let worker = ScriptWorker::with_program(WORKER)
        .with_deadline(OUT_OF_THE_WAY)
        .with_wall(Duration::from_millis(1));
    let stopped = worker.run(&format_event(
        "for (var k = 0; k < 50; k++) { for (var i = 0; i < 99999; i++) {} } \
         event.value = 'finished';",
    ));
    assert_eq!(stopped.value, None, "{stopped:?}");
    assert!(
        stopped
            .report
            .iter()
            .any(|sentence| sentence.contains("wall-time budget of 1 ms")),
        "{stopped:?}"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// A run the engine's budgets cannot see — a native call whose callback loops just under the
/// per-frame limit, a hundred thousand times — is killed at the deadline, named, and the next
/// trigger is run by another worker.
#[test]
fn a_run_past_its_deadline_is_killed_named_and_the_next_trigger_starts_another() {
    let worker = ScriptWorker::with_program(WORKER);
    let started = Instant::now();
    let lost = worker.run(&format_event(
        "var a = new Array(100000).fill(0); \
         a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; }); \
         event.value = 'finished';",
    ));
    let spent = started.elapsed();
    assert_eq!(lost.value, None, "the field keeps its value");
    assert!(
        spent < DEADLINE * 4,
        "killed near the deadline, not after {spent:?}"
    );
    let deaths = worker.deaths();
    assert_eq!(deaths.len(), 1, "{deaths:?}");
    assert_eq!(deaths[0].cause, Cause::Deadline(DEADLINE));
    assert_eq!(deaths[0].site, ScriptSite::Field(Trigger::Format));
    assert_eq!(deaths[0].subject, "the format script of Total");
    assert!(
        lost.report
            .iter()
            .any(|sentence| sentence.contains("format script of Total")),
        "{lost:?}"
    );

    let next = worker.run(&format_event("event.value = 'again';"));
    assert_eq!(next.value.as_deref(), Some("again"), "{next:?}");
    assert_eq!(worker.spawns(), 2);
}

/// The same run moved after an `await` is a job, which Boa runs on its synchronous interpreter, so
/// the step budget sees no more of it than of a native's callback (ADR 4517's Cost): it is the
/// deadline that ends it, named as the run it belongs to, and the next trigger is run by another
/// worker (ADR 4520).
#[test]
fn a_job_past_its_deadline_is_killed_named_and_the_next_trigger_starts_another() {
    let worker = ScriptWorker::with_program(WORKER);
    let started = Instant::now();
    let lost = worker.run(&format_event(
        "(async function () { \
             await 0; \
             var a = new Array(100000).fill(0); \
             a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; }); \
             event.value = 'finished'; \
         })();",
    ));
    let spent = started.elapsed();
    assert_eq!(lost.value, None, "the field keeps its value");
    assert!(
        spent < DEADLINE * 4,
        "killed near the deadline, not after {spent:?}"
    );
    let deaths = worker.deaths();
    assert_eq!(deaths.len(), 1, "{deaths:?}");
    assert_eq!(deaths[0].cause, Cause::Deadline(DEADLINE));
    assert_eq!(deaths[0].subject, "the format script of Total");

    let next = worker.run(&format_event("event.value = 'again';"));
    assert_eq!(next.value.as_deref(), Some("again"), "{next:?}");
    assert_eq!(worker.spawns(), 2);
}

/// Growth through an operator, which no per-call budget sees, meets the ceiling: the worker aborts
/// with the allocator's sentence, the host names the trigger, and the next trigger is run.
///
/// The verdict is the worker's own death, so the runner's deadline is put out of its way: at
/// [`DEADLINE`] the growth would race the watchdog, and on a slow enough machine the watchdog's
/// kill would be read as a missing abort.
#[cfg(target_os = "linux")]
#[test]
fn growth_past_the_ceiling_ends_the_worker_and_is_named() {
    let worker = ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY);
    let lost = worker.run(&format_event(
        "var s = 'x'; for (var i = 0; i < 30; i++) { s += s; } event.value = String(s.length);",
    ));
    assert_eq!(lost.value, None, "{lost:?}");
    let deaths = worker.deaths();
    assert_eq!(deaths.len(), 1, "{deaths:?}");
    let Cause::Died(detail) = &deaths[0].cause else {
        unreachable!("the worker died rather than missing its deadline: {deaths:?}")
    };
    assert!(
        detail.contains("signal 6") && detail.contains("memory allocation"),
        "the abort and the allocator's sentence: {detail}"
    );
    let next = worker.run(&format_event("event.value = 'again';"));
    assert_eq!(next.value.as_deref(), Some("again"), "{next:?}");
}

/// On Windows the starter lays the layers on (ADR 5309): the worker greets with every one of them
/// and the script profile's own ceiling as its job object's.
#[cfg(windows)]
#[test]
fn the_worker_reports_every_windows_layer_and_its_profile_s_ceiling() {
    let worker = ScriptWorker::with_program(WORKER);
    let _ = worker.run(&format_event("event.value = 'a';"));
    let confinement = worker.confinement().expect("a worker is running");
    assert_eq!(
        confinement.system_calls,
        pdf_sandbox::lockdown::SystemCalls::Windows(pdf_sandbox::lockdown::WindowsLayers {
            app_container: true,
            win32k_refused: true,
            restricted_token: true,
            sole_process: true,
        }),
        "every layer, the container where this build directory grants it (ADR 5197)"
    );
    assert_eq!(confinement.address_space_limit, 96 << 20);
    assert_eq!(confinement.shortfall(), None);
}

/// Windows' twin of the growth test above: the job object refuses the commit, and the allocator's
/// sentence is the worker's last words.
#[cfg(windows)]
#[test]
fn growth_past_the_job_s_ceiling_ends_the_worker_and_is_named() {
    let worker = ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY);
    let lost = worker.run(&format_event(
        "var s = 'x'; for (var i = 0; i < 30; i++) { s += s; } event.value = String(s.length);",
    ));
    assert_eq!(lost.value, None, "{lost:?}");
    let deaths = worker.deaths();
    assert_eq!(deaths.len(), 1, "{deaths:?}");
    let Cause::Died(detail) = &deaths[0].cause else {
        unreachable!("the worker died rather than missing its deadline: {deaths:?}")
    };
    assert!(
        detail.contains("memory allocation"),
        "the allocator's sentence: {detail}"
    );
    let next = worker.run(&format_event("event.value = 'again';"));
    assert_eq!(next.value.as_deref(), Some("again"), "{next:?}");
}

/// After as many losses as a document is allowed, no worker is started again and every trigger is
/// told so, with the field as it was.
#[test]
fn after_its_losses_a_document_starts_no_further_worker() {
    let worker = ScriptWorker::with_program(WORKER).with_deadline(Duration::from_millis(50));
    let endless = "var a = new Array(100000).fill(0); \
                   a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; });";
    for _ in 0..MAX_DEATHS {
        let _ = worker.run(&format_event(endless));
    }
    assert_eq!(worker.spawns(), MAX_DEATHS);
    let refused = worker.run(&format_event("event.value = 'never';"));
    assert_eq!(refused.value, None);
    assert!(
        refused
            .report
            .iter()
            .any(|sentence| sentence.starts_with("scripts stopped running for this document")),
        "{refused:?}"
    );
    assert_eq!(worker.spawns(), MAX_DEATHS, "no fifth worker");
}

/// A script crosses once per worker: a second run of the same text names it by index, and a worker
/// started after a loss is sent it again.
#[test]
fn a_script_crosses_once_per_worker() {
    let worker = ScriptWorker::with_program(WORKER);
    let script = "event.value = event.value + '!';";
    assert_eq!(
        worker.run(&format_event(script)).value.as_deref(),
        Some("12!")
    );
    assert_eq!(
        worker.run(&format_event(script)).value.as_deref(),
        Some("12!")
    );
    assert_eq!(worker.spawns(), 1);
}

/// A timer's expression is held in one slot that the next replaces, so expressions built with a
/// counter never fill the worker: past the eight mebibytes both sides hold, a field script not yet
/// held still runs, and the same worker runs it (review 2483's J07, ADR 8123). Each expression is
/// half a mebibyte of comment, so twenty of them are ten mebibytes; holding each, the host declined
/// the sixteenth.
#[test]
fn timers_built_with_a_counter_do_not_fill_the_worker() {
    let worker = ScriptWorker::with_program(WORKER);
    let padding = "x".repeat(512 << 10);
    for step in 0..20 {
        let expression = format!("/*{padding}*/ var step = {step};");
        let event = ScriptEvent {
            site: ScriptSite::Timer,
            field: "",
            label: "a timer",
            ..format_event(&expression)
        };
        let ran = worker.run(&event);
        assert!(ran.report.is_empty(), "step {step}: {:?}", ran.report);
    }
    let script = "event.value = event.value + '!';";
    assert_eq!(
        worker.run(&format_event(script)).value.as_deref(),
        Some("12!")
    );
    assert_eq!(worker.spawns(), 1);
}

/// What the engine reaches when a script uses its library: each script runs inside the filter and
/// none is the filter's kill.
///
/// The allow-list of `pdf_sandbox::lockdown::Profile::Script` is what a worker issued under
/// `strace` running these (ADR 1608); a call the engine needs and the list lacks shows here as a
/// lost worker rather than as a field that stopped formatting in somebody's form.
///
/// The deadline is put out of the way, so that a lost worker here is the filter's kill and nothing
/// else: the sort below calls back into script from inside one native call, which the engine's
/// budgets do not see (ADR 1590), and at [`DEADLINE`] it was killed in 8 of 80 runs at a load
/// average of five to six, where its run took 138 to 152 ms when it lived (ADR 1794).
#[test]
fn the_engines_library_runs_inside_the_filter() {
    let worker = ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY);
    let scripts = [
        "event.value = String(Math.random() < 1);",
        "event.value = new Date(2024, 0, 5).toISOString() + Date.now();",
        "event.value = '1,234.50'.replace(/[^0-9.]/g, '').match(/(\\d+)\\.(\\d+)/)[2];",
        "event.value = JSON.stringify(JSON.parse('{\"a\": [1, 2, {\"b\": null}]}'));",
        "var m = new Map(); var s = new Set(); for (var i = 0; i < 5000; i++) { m.set('k' + i, i); \
         s.add(i % 7); } event.value = String(m.size + s.size);",
        "var a = []; for (var i = 0; i < 20000; i++) a.push((i * 7919) % 10007); \
         a.sort(function (x, y) { return x - y; }); event.value = String(a[0]);",
        "function f(n) { return n < 2 ? n : f(n - 1) + f(n - 2); } event.value = String(f(18));",
        "try { null.x; } catch (e) { event.value = e.name; }",
        "console.println('logged'); event.value = 'logged';",
        "AFNumber_Format(2, 0, 0, 0, '$', true);",
        "var s = ''; for (var i = 0; i < 2000; i++) { s = s + String.fromCharCode(65 + i % 26); \
         s = s.substring(1) + s.charAt(0); } event.value = String(s.length);",
        "var t = new Float64Array(100000); for (var i = 0; i < t.length; i++) t[i] = Math.sqrt(i); \
         event.value = t[99999].toFixed(2);",
        "event.value = escape('ä b') + unescape('%41') + 'abc'.substr(1);",
        "throw new Error('thrown on purpose');",
        "this.getField('Elsewhere');",
        "app.launchURL('https://example.com');",
        "while (true) {}",
        "event.value = util.printd(0, new Date()) + util.printd('dddd mmmm d, yyyy h:MM tt', \
         new Date(2024, 0, 5)) + util.printx('>AAA-999', 'abc123');",
        "event.value = [app.viewerType, app.viewerVersion, app.platform, app.language].join();",
        "var f = this.getField('Total'); if (f) { f.getArray(); f.setFocus(); }",
    ];
    for script in scripts {
        let result = worker.run(&format_event(script));
        assert!(
            worker.deaths().is_empty(),
            "{script}: {:?}",
            worker.deaths()
        );
        assert!(
            result
                .report
                .iter()
                .all(|sentence| !sentence.contains("did not finish")),
            "{script}: {result:?}"
        );
    }
    assert_eq!(worker.spawns(), 1);
}

/// Table 200's will-save script runs in the worker at the moment the host marks, its edit lands in
/// the view state before the save, and its `event.rc` false is reported and not obeyed (ADR 1614).
#[test]
fn a_will_save_script_runs_in_the_worker_and_cannot_refuse_the_save() {
    let document = document_with(
        "",
        "/AA << /WS << /S /JavaScript /JS (this.getField\\('Amount'\\).value = \
         util.printx\\('9-9', '12'\\) + ' ' + event.name; event.rc = false;) >> >>",
    );
    let mut host = Host::open(document, Level::On);
    assert_eq!(host.worker.spawns(), 0);
    assert_eq!(
        host.view
            .run_document_scripts(
                &host.document,
                pdf_model::view::DocumentTrigger::WillSave,
                0
            )
            .handed,
        1
    );
    assert_eq!(host.worker.spawns(), 1, "the trigger started the worker");
    assert_eq!(
        host.view
            .field_value(&host.document, "Amount")
            .map(|shown| shown.text)
            .as_deref(),
        Some("1-2 WillSave"),
        "{:?}",
        host.view.script_reports()
    );
    assert!(
        host.view
            .script_reports()
            .iter()
            .any(|sentence| sentence.contains("the save goes ahead")),
        "{:?}",
        host.view.script_reports()
    );
    assert!(host.view.save(&host.document).is_ok());
    assert!(
        host.worker.deaths().is_empty(),
        "{:?}",
        host.worker.deaths()
    );
}

/// A script nested deeper than the engine's parser can recurse is stopped by name before it is
/// parsed, and the worker lives: Boa 0.22's parser has no depth limit, and five hundred nested
/// parentheses overflowed the worker's 8 MiB main-thread stack in a release build (ADR 1609), so
/// `pdf_script`'s nesting budget refuses a script past it (ADR 1602).
#[test]
fn a_script_nested_past_the_parsers_depth_is_contained() {
    let worker = ScriptWorker::with_program(WORKER);
    let deep = format!("event.value = {}1{};", "(".repeat(5000), ")".repeat(5000));
    let result = worker.run(&format_event(&deep));
    assert_eq!(result.value, None, "{result:?}");
    assert!(
        result
            .report
            .iter()
            .any(|sentence| sentence.contains("brackets nest deeper than its budget")),
        "{result:?}"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
    let next = worker.run(&format_event("event.value = 'again';"));
    assert_eq!(next.value.as_deref(), Some("again"), "{next:?}");
    assert_eq!(worker.spawns(), 1);
}

/// The processor time, in clock ticks of a hundredth of a second, that process `pid` has used:
/// `utime` and `stime`, the twelfth and thirteenth fields after the name in `/proc/<pid>/stat`.
#[cfg(target_os = "linux")]
fn ticks_used(pid: &str) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).expect("the worker runs");
    let (_, after) = stat.rsplit_once(')').expect("the name is in parentheses");
    after
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(|ticks| ticks.parse::<u64>().expect("a count of ticks"))
        .sum()
}

/// A run the engine's own budgets stop answers inside the deadline, so the deadline kills only what
/// those budgets cannot see. Ten runs, each stopped by its wall or step budget.
///
/// **What is held to the deadline is the processor time the worker spends on a run**, which is how
/// long the run takes where the processor is its own (ADR 9887). How long a run takes on a loaded
/// machine is the machine's: a worker the scheduler sets aside for a quarter of a second is killed
/// by the deadline, as it should be, and that says nothing of the engine's budgets. So the runs are
/// given a deadline out of the way, and [`DEADLINE`] is asserted against the clock no other
/// process moves.
#[cfg(target_os = "linux")]
#[test]
fn a_run_the_engines_budgets_stop_answers_inside_the_deadline() {
    let worker = ScriptWorker::with_program(WORKER).with_deadline(OUT_OF_THE_WAY);
    // The worker is this thread's one child: a first run starts it.
    let first = worker.run(&format_event("event.value = 'started';"));
    assert_eq!(first.value.as_deref(), Some("started"), "{first:?}");
    let children = std::fs::read_to_string("/proc/thread-self/children").expect("procfs");
    let pid = children.trim();
    let spinning = "function f() { for (var i = 0; i < 90000; i++) {} } for (;;) f();";
    let mut slowest = Duration::ZERO;
    for _ in 0..10 {
        let before = ticks_used(pid);
        let result = worker.run(&format_event(spinning));
        let used = ticks_used(pid).saturating_sub(before);
        slowest = slowest.max(Duration::from_millis(used.saturating_mul(10)));
        assert!(
            result
                .report
                .iter()
                .any(|sentence| sentence.starts_with("the script was stopped")),
            "{result:?}"
        );
    }
    println!(
        "a run the budgets stop: slowest of ten {} ms of the processor",
        slowest.as_millis()
    );
    assert!(slowest < DEADLINE, "{slowest:?} of the processor");
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
    assert_eq!(worker.spawns(), 1, "no run was killed and respawned for");
}

/// A validation that asks the person is held in its worker, the commit's view state carries on
/// without waiting, and the answer resumes the script: its refusal then puts back what the field
/// showed before the typing began (ADRs 1627, 1628).
#[test]
fn a_question_holds_its_script_in_the_worker_and_the_answer_resumes_it() {
    let document = document(
        "/V << /S /JavaScript /JS (if \\(app.alert\\('Keep ' + event.value + '?', 2, 2\\) == 3\\) \
         event.rc = false;) >> \
         /F << /S /JavaScript /JS (event.value = '<' + event.value + '>';) >>",
    );
    let mut host = Host::open(document, Level::On);
    host.type_into("Amount", "5");
    let started = Instant::now();
    host.commit("Amount");
    assert!(
        started.elapsed() < DEADLINE.saturating_mul(4),
        "the commit did not wait on the person"
    );
    let question = host.worker.take_question().expect("the script asked");
    assert_eq!(
        question,
        pdf_script::Question::Alert {
            message: "Keep 5?".to_owned(),
            icon: pdf_script::Icon::Question,
            buttons: pdf_script::Buttons::YesNo,
            title: None,
        }
    );
    assert_eq!(host.worker.take_question(), None, "handed over once");
    assert_eq!(
        host.view
            .field_value(&host.document, "Amount")
            .map(|shown| shown.text)
            .as_deref(),
        Some("5"),
        "the value stands while the script waits"
    );
    host.worker
        .answer(pdf_script::Answer::Pressed(pdf_script::Button::No));
    assert!(host.view.apply_resumed(&host.document));
    assert_eq!(
        host.view
            .field_value(&host.document, "Amount")
            .map(|shown| shown.text)
            .as_deref(),
        Some(""),
        "{:?}",
        host.view.script_reports()
    );
    assert!(
        host.view
            .script_reports()
            .iter()
            .any(|sentence| sentence.contains("once its question was answered")),
        "{:?}",
        host.view.script_reports()
    );
    assert!(
        host.worker.deaths().is_empty(),
        "{:?}",
        host.worker.deaths()
    );
    assert_eq!(host.worker.spawns(), 1);
}

/// Triggers handed over while a script waits are queued behind it and run, in order, once it has
/// its answer; a question nobody answers is withdrawn after its wait, and answered as a closed
/// dialogue answers.
///
/// The wait is [`ANSWER_WAIT`] on a clock the test holds, so it runs out where the test moves the
/// clock and not while the runs before it are slow (ADR 1794).
#[test]
fn triggers_wait_behind_a_question_and_a_question_nobody_answers_is_withdrawn() {
    let clock = Arc::new(HeldClock::new());
    let worker = ScriptWorker::with_program(WORKER).with_clock(Arc::clone(&clock));
    let asked = worker.run(&format_event(
        "global.n = app.response('Name?'); event.value = String(global.n);",
    ));
    assert!(worker.waiting(), "{asked:?}");
    assert_eq!(asked.value, None);
    let queued = worker.run(&format_event("event.value = 'after ' + global.n;"));
    assert!(worker.waiting(), "{queued:?}");
    assert!(worker.take_resumed().is_none());
    assert!(
        worker.take_question().is_some(),
        "the host puts the question"
    );
    clock
        .advance(just_short_of(ANSWER_WAIT))
        .expect("two minutes on fit in an Instant");
    assert!(!worker.question_withdrawn(), "the wait has not run out");
    assert!(worker.take_resumed().is_none(), "the script still waits");
    clock
        .advance(Duration::from_nanos(1))
        .expect("a nanosecond on fits in an Instant");
    assert!(worker.question_withdrawn(), "withdrawn as the wait ends");
    assert!(!worker.question_withdrawn(), "said once");
    let first = worker.take_resumed().expect("the held run finished");
    assert_eq!(first.result.value.as_deref(), Some("null"), "{first:?}");
    let within = format!("was not answered within {} ms", ANSWER_WAIT.as_millis());
    assert!(first.result.report[0].contains(&within), "{first:?}");
    let second = worker.take_resumed().expect("the queued run ran");
    assert_eq!(
        second.result.value.as_deref(),
        Some("after null"),
        "{second:?}"
    );
    assert!(worker.take_resumed().is_none());
    // An answer that comes after the wait finds nothing waiting, and is kept nowhere.
    worker.answer(pdf_script::Answer::Typed(Some("late".to_owned())));
    assert!(worker.take_resumed().is_none());
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// Audit 3174-H08: a script queued behind a question reads the form as the answered script left it,
/// which is the order the two run in; a field the person changed while it waited is told to it, and
/// a write the answered script then makes to that field stands over what the person typed first.
#[test]
fn a_script_behind_a_question_reads_what_the_answer_changed() {
    let state = |name: &str, value: &str| FieldState {
        name: name.to_owned(),
        kind: pdf_model::view::FieldType::Text,
        value: value.to_owned(),
        flags: 0,
        char_limit: None,
        page: Some(0),
        widgets: Vec::new(),
        options: Vec::new(),
        selected: Vec::new(),
    };
    let told = [
        state("name", "old"),
        state("both", "old"),
        state("typed", "old"),
    ];
    let changed = [state("both", "person"), state("typed", "person")];
    let worker = ScriptWorker::with_program(WORKER);
    let mut asks = format_event(
        "var said = app.response('Name?'); this.getField('name').value = said; \
         this.getField('both').value = said;",
    );
    asks.fields = &told;
    worker.run(&asks);
    let mut reads = format_event(
        "event.value = ['name', 'both', 'typed'].map(function (each) \
         { return this.getField(each).value; }, this).join();",
    );
    reads.fields = &changed;
    worker.run(&reads);
    assert!(worker.take_question().is_some());
    worker.answer(pdf_script::Answer::Typed(Some("x".to_owned())));
    let first = worker.take_resumed().expect("the held run finished");
    assert_eq!(first.result.edits.len(), 2, "{first:?}");
    let second = worker.take_resumed().expect("the queued run ran");
    assert_eq!(
        second.result.value.as_deref(),
        Some("x,x,person"),
        "{second:?}"
    );
}

/// A choice field told of with `labels`, the one at `selected` chosen.
fn choice(name: &str, labels: &[&str], selected: u32) -> FieldState {
    let options: Vec<pdf_model::form::Choice> = labels
        .iter()
        .map(|label| pdf_model::form::Choice {
            export: None,
            label: (*label).to_owned(),
        })
        .collect();
    FieldState {
        name: name.to_owned(),
        kind: pdf_model::view::FieldType::ComboBox,
        value: labels
            .get(usize::try_from(selected).expect("a small index"))
            .map(|label| (*label).to_owned())
            .expect("the selected label"),
        flags: 0,
        char_limit: None,
        page: Some(0),
        widgets: Vec::new(),
        options,
        selected: vec![selected],
    }
}

/// A text field told of with `value`.
fn told_text(name: &str, value: &str) -> FieldState {
    FieldState {
        kind: pdf_model::view::FieldType::Text,
        value: value.to_owned(),
        options: Vec::new(),
        selected: Vec::new(),
        ..choice(name, &[""], 0)
    }
}

/// Finding 3266-C02: what an answered script chose, and where a list it rewrote left the
/// selection, reach the script queued behind it as the realm made them, though the queued script
/// is told of the same fields as the person had left them.
#[test]
fn a_script_behind_a_question_reads_what_the_answer_chose() {
    let told = [
        choice("chosen", &["One", "Two"], 0),
        choice("listed", &["One", "Two"], 1),
    ];
    let worker = ScriptWorker::with_program(WORKER);
    let mut asks = format_event(
        "app.response('Name?'); this.getField('chosen').currentValueIndices = 1; \
         this.getField('listed').insertItemAt('Zero', 'Zero', 0);",
    );
    asks.fields = &told;
    worker.run(&asks);
    let mut reads = format_event(
        "event.value = [this.getField('chosen').value, \
         this.getField('listed').currentValueIndices, this.getField('listed').value].join();",
    );
    reads.fields = &told;
    worker.run(&reads);
    assert!(worker.take_question().is_some());
    worker.answer(pdf_script::Answer::Typed(Some("x".to_owned())));
    worker.take_resumed().expect("the held run finished");
    let second = worker.take_resumed().expect("the queued run ran");
    assert_eq!(
        second.result.value.as_deref(),
        Some("Two,2,Two"),
        "{second:?}"
    );
}

/// Finding 3266-C02: an annotation an answered script hid, and a layer it switched off, stay so for
/// a script queued behind it that is told of the document as the host still has it.
#[test]
fn a_script_behind_a_question_reads_the_annotations_and_layers_the_answer_left() {
    let document = DocumentState {
        layers: vec![Layer {
            number: 4,
            generation: 0,
            name: "Plan".to_owned(),
            on: true,
            initially_on: true,
            locked: false,
            intent: vec!["View".to_owned()],
        }],
        annotations: vec![AnnotationState {
            number: 9,
            generation: 0,
            page: 0,
            kind: "Square".to_owned(),
            rect: [10.0, 20.0, 110.0, 70.0],
            name: None,
            contents: String::new(),
            author: None,
            modified: None,
            hidden: false,
            read_only: false,
            reach: AnnotationReach {
                printed: true,
                viewed: true,
                interactive: true,
            },
            popup_open: None,
        }],
        ..DocumentState::default()
    };
    let worker = ScriptWorker::with_program(WORKER);
    let mut asks = format_event(
        "app.response('Name?'); this.getAnnots()[0].hidden = true; \
         this.getOCGs()[0].state = false;",
    );
    asks.document = Some(&document);
    worker.run(&asks);
    let mut reads =
        format_event("event.value = [this.getAnnots()[0].hidden, this.getOCGs()[0].state].join();");
    reads.document = Some(&document);
    worker.run(&reads);
    assert!(worker.take_question().is_some());
    worker.answer(pdf_script::Answer::Typed(Some("x".to_owned())));
    worker.take_resumed().expect("the held run finished");
    let second = worker.take_resumed().expect("the queued run ran");
    assert_eq!(
        second.result.value.as_deref(),
        Some("true,false"),
        "{second:?}"
    );
}

/// A calculation queued behind one that asked a question reads what that one calculated, as it
/// does where nothing asks: Table 224's `/CO` walks the fields in order so that one may rest on
/// the one before it.
#[test]
fn a_calculation_behind_a_question_reads_what_the_answered_one_calculated() {
    let told = [told_text("Total", "1"), told_text("Tax", "0")];
    let worker = ScriptWorker::with_program(WORKER);
    let mut total = format_event("event.value = app.response('How much?');");
    total.site = ScriptSite::Field(Trigger::Calculate);
    total.field = "Total";
    total.fields = &told;
    worker.run(&total);
    let mut tax = format_event("event.value = this.getField('Total').value;");
    tax.site = ScriptSite::Field(Trigger::Calculate);
    tax.field = "Tax";
    worker.run(&tax);
    assert!(worker.take_question().is_some());
    worker.answer(pdf_script::Answer::Typed(Some("200".to_owned())));
    worker.take_resumed().expect("the held run finished");
    let second = worker.take_resumed().expect("the queued run ran");
    assert_eq!(second.result.value.as_deref(), Some("200"), "{second:?}");
}

/// Finding 3266-C04: the host tells of a changed field once. A run refused because the queue is
/// full, and one refused because its script is too long, hand what they carried to the next run.
#[test]
fn what_a_refused_run_told_of_is_told_with_the_next() {
    let worker = ScriptWorker::with_program(WORKER);
    let reads = "event.value = [this.getField('f').value, (this.getOCGs() || []).length].join();";
    let long = format!("//{}", "x".repeat(1 << 20));
    let old = [told_text("f", "old")];
    let mut first = format_event(reads);
    first.fields = &old;
    worker.run(&first);

    let new = [told_text("f", "new")];
    let mut refused = format_event(&long);
    refused.fields = &new;
    let said = worker.run(&refused).report;
    assert!(
        said.iter().any(|line| line.contains("is not run")),
        "{said:?}"
    );
    let next = worker.run(&format_event(reads));
    assert_eq!(next.value.as_deref(), Some("new,0"), "{next:?}");

    worker.run(&format_event("app.response('Name?');"));
    let mut said = Vec::new();
    for _ in 0..256 {
        said.extend(worker.run(&format_event("")).report);
    }
    assert!(
        !said.iter().any(|line| line.contains("is not run")),
        "{said:?}"
    );
    let newer = [told_text("f", "newer")];
    let document = DocumentState {
        layers: vec![Layer {
            number: 4,
            generation: 0,
            name: "Plan".to_owned(),
            on: true,
            initially_on: true,
            locked: false,
            intent: vec!["View".to_owned()],
        }],
        ..DocumentState::default()
    };
    let mut refused = format_event(reads);
    refused.fields = &newer;
    refused.document = Some(&document);
    let said = worker.run(&refused).report;
    assert!(
        said.iter().any(|line| line.contains("already wait")),
        "{said:?}"
    );
    assert!(worker.take_question().is_some());
    worker.answer(pdf_script::Answer::Typed(Some("x".to_owned())));
    while !worker.holds_nothing() {
        worker.take_question();
        while worker.take_resumed().is_some() {}
    }
    let next = worker.run(&format_event(reads));
    assert_eq!(next.value.as_deref(), Some("newer,1"), "{next:?}");
}

/// Finding 3270-C07: a trigger already queued was told only what changed after the one before it, so
/// where that one is refused it is handed what the refused one carried: it reads the new value, or
/// where no message holds that value is refused by name too, and never reads the old one.
#[test]
fn what_a_refused_queued_run_told_of_is_told_with_the_one_behind_it() {
    let layered = |name: String| DocumentState {
        layers: vec![Layer {
            number: 4,
            generation: 0,
            name,
            on: true,
            initially_on: true,
            locked: false,
            intent: vec!["View".to_owned()],
        }],
        ..DocumentState::default()
    };
    let past_a_message = "x".repeat(4 << 20);
    for (value, document, read) in [
        ("new", Some(layered(past_a_message.clone())), Some("3")),
        (past_a_message.as_str(), None, None),
    ] {
        let worker = ScriptWorker::with_program(WORKER);
        let old = [told_text("f", "before")];
        let mut asks = format_event("app.response('Name?');");
        asks.fields = &old;
        worker.run(&asks);
        let new = [told_text("f", value)];
        let mut refused = format_event("event.value = 'ran';");
        refused.fields = &new;
        refused.document = document.as_ref();
        worker.run(&refused);
        worker.run(&format_event(
            "event.value = String(this.getField('f').value.length);",
        ));
        assert!(worker.take_question().is_some());
        worker.answer(pdf_script::Answer::Typed(Some("x".to_owned())));
        worker.take_resumed().expect("the held run finished");
        let first = worker.take_resumed().expect("the first queued run");
        assert_eq!(first.result.value, None, "{:?}", first.result.report);
        let second = worker.take_resumed().expect("the second queued run");
        assert_eq!(
            second.result.value.as_deref(),
            read,
            "{:?}",
            second.result.report
        );
    }
}

/// Finding 3270-C08: the document's library runs again in a worker that replaces a lost one, and what
/// it writes at the open does not stand over what the person changed since.
#[test]
fn a_library_run_again_does_not_write_over_what_the_person_typed() {
    let worker = ScriptWorker::with_program(WORKER);
    let old = [told_text("f", "old")];
    let mut library = format_event("this.getField('f').value = ''; function lib() { return 1; }");
    library.site = ScriptSite::Library;
    library.label = "open";
    library.field = "";
    library.fields = &old;
    worker.run(&library);
    let typed = [told_text("f", "typed")];
    let mut lost = format_event(
        "var a = new Array(100000).fill(0); \
         a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; });",
    );
    lost.fields = &typed;
    worker.run(&lost);
    assert_eq!(worker.deaths().len(), 1, "the worker is lost");
    let next = worker.run(&format_event(
        "event.value = this.getField('f').value + lib();",
    ));
    assert_eq!(next.value.as_deref(), Some("typed1"), "{next:?}");
}

/// A field that went with the page an import had added is told to no worker that replaces one: the
/// runner's own record of the form loses it as the realm does (ADR 10229).
#[test]
fn a_field_that_is_gone_is_gone_from_a_new_worker_too() {
    let worker = ScriptWorker::with_program(WORKER);
    let reads = "event.value = this.numFields + ':' + String(this.getField('order'));";
    let form = [told_text("own", "1"), told_text("order", "5")];
    let mut told = format_event("event.value = this.getField('order').value;");
    told.fields = &form;
    assert_eq!(worker.run(&told).value.as_deref(), Some("5"));
    let left = DocumentState {
        fields: Some(vec!["own".to_owned()]),
        ..DocumentState::default()
    };
    let mut undone = format_event(reads);
    undone.document = Some(&left);
    assert_eq!(worker.run(&undone).value.as_deref(), Some("1:null"));
    worker.run(&format_event(
        "var a = new Array(100000).fill(0); \
         a.map(function () { for (var i = 0; i < 99999; i++) {} return 0; });",
    ));
    assert_eq!(worker.deaths().len(), 1, "the worker is lost");
    assert_eq!(
        worker.run(&format_event(reads)).value.as_deref(),
        Some("1:null")
    );
}

/// The text a response question asks.
fn asked(question: &pdf_script::Question) -> &str {
    match question {
        pdf_script::Question::Response { question, .. } => question,
        pdf_script::Question::Alert { message, .. } => message,
    }
}

/// A card is dropped once its question's wait runs out, and a press on it that arrives after is
/// never handed to the question a queued script asked since, which nobody has read (ADR 1641).
///
/// The wait runs out where the test moves its held clock past it (ADR 1794).
#[test]
fn a_late_answer_is_never_handed_to_the_question_asked_after_it() {
    let clock = Arc::new(HeldClock::new());
    let worker = ScriptWorker::with_program(WORKER).with_clock(Arc::clone(&clock));
    worker.run(&format_event(
        "event.value = String(app.response('First?'));",
    ));
    worker.run(&format_event(
        "event.value = String(app.response('Second?'));",
    ));
    assert!(
        worker.question_deadline().is_none(),
        "no host took a question"
    );
    let first = worker.take_question().expect("the first script asked");
    assert_eq!(asked(&first), "First?");
    let deadline = worker
        .question_deadline()
        .expect("a taken question has a deadline");
    assert_eq!(
        Some(deadline),
        clock.now().checked_add(ANSWER_WAIT),
        "the wait is counted from the question, on the clock that has not moved since"
    );
    let moved = clock
        .advance(ANSWER_WAIT)
        .expect("two minutes on fit in an Instant");
    assert_eq!(moved, deadline);

    // The first card's answer, after its wait ran out and before the host polled again.
    worker.answer(pdf_script::Answer::Typed(Some("late".to_owned())));
    let withdrawn = worker
        .take_resumed()
        .expect("the first run was answered for it");
    assert_eq!(
        withdrawn.result.value.as_deref(),
        Some("null"),
        "{withdrawn:?}"
    );
    assert!(worker.take_resumed().is_none(), "the second still waits");
    assert!(worker.question_withdrawn(), "the first card is dropped");
    assert!(
        worker.question_deadline().is_none(),
        "the second is not taken"
    );

    let second = worker.take_question().expect("the queued script asked");
    assert_eq!(asked(&second), "Second?");
    worker.answer(pdf_script::Answer::Typed(Some("on time".to_owned())));
    let answered = worker.take_resumed().expect("the second run finished");
    assert_eq!(
        answered.result.value.as_deref(),
        Some("on time"),
        "{answered:?}"
    );
    assert!(
        !worker.question_withdrawn(),
        "an answered question is not withdrawn"
    );
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}

/// A chain of operators with no bracket — twenty thousand terms overflowed the worker's 8 MiB
/// stack at about eleven thousand — is stopped by name before it is parsed, and the worker lives
/// (ADR 1626).
///
/// The bound is a count of nesting, so the run is held off the clock: twenty thousand terms crossing
/// to a worker on one loaded processor took longer than the 250 ms deadline (ADR 5014).
#[test]
fn an_expression_past_the_depth_budget_is_stopped_and_the_worker_lives() {
    let worker = ScriptWorker::with_program(WORKER)
        .with_deadline(OUT_OF_THE_WAY)
        .with_wall(OUT_OF_THE_WAY);
    for deep in [
        format!("event.value = 1{};", "+1".repeat(20_000)),
        format!("event.value = {}1;", "!".repeat(5_000)),
    ] {
        let result = worker.run(&format_event(&deep));
        assert!(
            result
                .report
                .iter()
                .any(|sentence| sentence.contains("nest so deep")),
            "{result:?}"
        );
    }
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
    assert_eq!(worker.spawns(), 1);
}

/// A worker whose input ends exits cleanly: status 0, no signal, so no core (ADR 1627).
#[test]
fn a_worker_whose_input_ends_exits_zero() {
    use std::io::Read as _;
    let mut child = std::process::Command::new(WORKER)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the worker starts");
    drop(child.stdin.take());
    let mut greeting = Vec::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout.read_to_end(&mut greeting).expect("its output reads");
    }
    let status = child.wait().expect("it ends");
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    assert!(!greeting.is_empty(), "it greeted before it read");
    assert!(status.success(), "{status:?}: {stderr}");
}

/// A run that fills the budget of changes to the last kibibyte ends in its answer, beside as much
/// text of the form as a run is told of, and one past the budget is stopped by name: the worker's
/// 96 MiB hold both, whatever the text costs the engine a character (ADR 9954).
#[test]
fn a_run_that_fills_the_budget_of_changes_keeps_its_worker() {
    const BUDGET: usize = 8 << 20;
    const FIELDS: usize = 32;
    let told: Vec<FieldState> = (0..FIELDS)
        .map(|index| told_text(&format!("f{index}"), &"é".repeat(40_000)))
        .collect();
    let worker = ScriptWorker::with_program(WORKER)
        .with_deadline(OUT_OF_THE_WAY)
        .with_wall(OUT_OF_THE_WAY);
    let filled_with = |character: &str, each: usize| {
        let script = format!(
            "for (var i = 0; i < {FIELDS}; i++) this.getField('f' + i).value = \
             '{character}'.repeat(100).repeat({});",
            each / character.len() / 100,
        );
        let mut event = format_event(&script);
        event.fields = &told;
        worker.run(&event)
    };
    // A byte, one of the engine's 16-bit units and two of them a character.
    for character in ["x", "é", "€", "😀"] {
        let ran = filled_with(character, BUDGET / FIELDS - 1024);
        assert_eq!(ran.edits.len(), FIELDS, "{character}: {:?}", ran.report);
        let past = filled_with(character, BUDGET / FIELDS + 1024);
        assert!(past.edits.is_empty(), "{character}");
        assert!(
            past.report
                .iter()
                .any(|said| said.contains("budget of 8388608 bytes")),
            "{character}: {:?}",
            past.report
        );
    }
    assert!(worker.deaths().is_empty(), "{:?}", worker.deaths());
}
