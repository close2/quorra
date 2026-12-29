//! The worker's calls carried over a pipe and answered by the broker's print system, in one
//! process: what `quorra-print --confined` does across two.

use std::sync::{Arc, Mutex, PoisonError};

use print_job::ticket::Paper;
use serde_json::json;

use super::{Asked, Brokered, Policy, Turn, answer, wire};
use crate::devmode::{Devmode, Seed};
use crate::dialog::{Answer, Choice, Request};
use crate::system::{BandJob, PrintSystem};
use print_job::capabilities::InputBin;

use crate::job::{Status, not_spooled};
use crate::wait::Ended;
use crate::{DevicePaper, Error, Job, JobTicket, QueueDefaults, SheetPaper, Spooled};

/// A print system whose dialog answers what `answer` makes and keeps the requests it was opened with; every
/// other call is the answer of a system with no printers.
struct Dialog {
    answer: Box<dyn Fn() -> Result<Answer, Error> + Send>,
    opened: Arc<Mutex<Vec<Request>>>,
}

impl PrintSystem for Dialog {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        Err(Error::NotWindows)
    }
    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        Err(Error::NotWindows)
    }
    fn queue_defaults(&mut self, _printer: &str) -> Result<QueueDefaults, Error> {
        Err(Error::NotWindows)
    }
    fn input_bins(&mut self, _printer: &str) -> Result<Vec<InputBin>, Error> {
        Err(Error::NotWindows)
    }
    fn takes_png(&mut self, _printer: &str, _sample: &[u8]) -> Result<bool, Error> {
        Err(Error::NotWindows)
    }
    fn device_papers(
        &mut self,
        _printer: &str,
        _ticket: JobTicket<'_>,
        _papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        Err(Error::NotWindows)
    }
    fn choose(&mut self, request: &Request) -> Result<Answer, Error> {
        self.opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        (self.answer)()
    }
    fn ask(&mut self, _title: &str, _question: &str, _detail: &str) -> Result<bool, Error> {
        Err(Error::NotWindows)
    }
    fn spool(&mut self, _job: &Job<'_>) -> Result<Spooled, Error> {
        Err(Error::NotWindows)
    }
    fn spool_bands(&mut self, _job: &BandJob<'_>) -> Result<Spooled, Error> {
        Err(Error::NotWindows)
    }
}

/// The worker's side of a pipe pair whose broker answers one call with `system`, and the broker's
/// thread, which returns whether that call read.
fn brokered_by(mut system: Dialog) -> (Brokered, std::thread::JoinHandle<Result<(), String>>) {
    let (mut from_worker, to_broker) = std::io::pipe().expect("a pipe");
    let (from_broker, mut to_worker) = std::io::pipe().expect("a pipe");
    let broker = std::thread::spawn(move || {
        let frame = wire::read(&mut from_worker, 1 << 20)
            .map_err(|error| error.to_string())?
            .ok_or("no call")?;
        match answer(&frame, &mut system) {
            Ok((header, payload)) => {
                wire::write(&mut to_worker, &header, &payload).map_err(|error| error.to_string())
            }
            // The broker ends the job where a call does not read; the worker sees its pipe end.
            Err(error) => Err(error.to_string()),
        }
    });
    let worker = Brokered {
        input: Box::new(from_broker),
        output: Box::new(to_broker),
    };
    (worker, broker)
}

fn request() -> Request {
    Request {
        printer: "Office".to_owned(),
        seed: Seed {
            copies: Some(2),
            paper: Some(Paper::A4),
            ..Seed::default()
        },
        tray_ticket: None,
        pages: 5,
        ranges: vec![(2, 3)],
    }
}

/// ADR 5238: the worker's dialog is the broker's, opened on the request the worker read from the
/// document, and the reader's choice comes back whole — the `DEVMODE`'s bytes included, which are
/// the job's ticket (ADR 4541).
#[test]
fn the_dialog_is_opened_by_the_broker_and_its_choice_carried_to_the_worker() {
    fn choice() -> Answer {
        Answer::Print(Choice {
            printer: "Office".to_owned(),
            devmode: (0..=255).collect(),
            fields: Devmode {
                fields: 0x0000_0102,
                copies: 3,
                ..Devmode::default()
            },
            ranges: Some(vec![(4, 5)]),
            resolutions: vec![(600, 600)],
        })
    }
    let answers: [fn() -> Result<Answer, Error>; 3] = [
        || Ok(choice()),
        || Ok(Answer::Cancelled),
        || Err(Error::NotWindows),
    ];
    for answered in answers {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let (mut worker, broker) = brokered_by(Dialog {
            answer: Box::new(answered),
            opened: Arc::clone(&opened),
        });
        assert_eq!(worker.choose(&request()), answered());
        assert_eq!(broker.join().expect("the broker's thread"), Ok(()));
        assert_eq!(
            *opened.lock().unwrap_or_else(PoisonError::into_inner),
            vec![request()]
        );
    }
}

/// ADR 5238: the broker does not open a dialog on a request the worker made outside the document,
/// and the job ends there rather than offering pages that are not in it.
#[test]
fn a_request_outside_the_document_is_refused_before_a_dialog_opens() {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let (mut worker, broker) = brokered_by(Dialog {
        answer: Box::new(|| Ok(Answer::Cancelled)),
        opened: Arc::clone(&opened),
    });
    let outside = Request {
        ranges: vec![(4, 9)],
        ..request()
    };
    let said = worker.choose(&outside);
    assert!(matches!(said, Err(Error::Brokered(_))), "{said:?}");
    let refused = broker.join().expect("the broker's thread");
    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.contains("inside the document")),
        "{refused:?}"
    );
    assert!(
        opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
    // The request as the worker wrote it, for the record of what was refused.
    assert_eq!(wire::request_to(&outside)["ranges"], json!([[4, 9]]));
}

/// The call a compromised worker makes: a `DEVMODEW`'s fixed structure alone, 220 bytes by
/// `wingdi.h`, stating `extra` bytes of a driver's own after it (`dmDriverExtra`, at byte 70).
fn devmode_call(call: &str, extra: u16) -> wire::Frame {
    let mut devmode = vec![0_u8; 220];
    devmode[68..70].copy_from_slice(&220_u16.to_le_bytes());
    devmode[70..72].copy_from_slice(&extra.to_le_bytes());
    wire::Frame {
        header: json!({
            "call": call, "printer": "P", "name": "N", "ticket": { "devmode": devmode },
            "sheets": [], "papers": [], "png": false, "wait_ms": null,
        }),
        payload: Vec::new(),
    }
}

/// `CreateDCW` and `ResetDCW` are given no length, so a `DEVMODE` that states more bytes than the
/// worker sent is refused where it is received, before any print system sees it; one that states
/// what was sent is taken.
#[test]
fn a_devmode_that_states_more_than_the_worker_sent_is_refused_on_receipt() {
    let mut system = Dialog {
        answer: Box::new(|| Ok(Answer::Cancelled)),
        opened: Arc::new(Mutex::new(Vec::new())),
    };
    for call in ["spool", "spool_bands", "device_papers"] {
        assert!(
            answer(&devmode_call(call, 0), &mut system).is_ok(),
            "{call}"
        );
        let refused = answer(&devmode_call(call, u16::MAX), &mut system);
        assert!(refused.is_err(), "{call}: {refused:?}");
    }
}

/// ADR 10114: a worker that closes its pipes and stays is ended and said to have ended, and its
/// broker is not held for as long as it stays. A script stands in the worker's place, where the
/// system runs one.
#[cfg(unix)]
#[test]
fn a_worker_that_closes_its_pipes_and_stays_is_ended() {
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "exec sleep 600 <&- >&- 2>&-"]);
    let (answered, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = super::Confined::start(
            &mut command,
            1 << 30,
            super::ProcessorTime::of(None),
            super::Win32kAtStart::Open,
            super::TokenAtStart::Full,
            None,
        );
        let _ = answered.send(started.map(|_| ()));
    });
    // A bound on a hang, a tenth of the worker's stay.
    let started = answer
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the broker is answered while the worker would stay");
    assert!(
        matches!(started, Err(super::ConfinedError::Ended { .. })),
        "{started:?}"
    );
}

#[test]
fn verify_confinement_rejects_every_degraded_layer() {
    use super::{
        Container, Installed, Token, TokenAtStart, Win32k, Win32kAtStart, verify_confinement,
    };
    let full = Installed {
        job_object: Some(1 << 30),
        win32k: Win32k::Refused,
        token: Token::Restricted,
        container: Container::Inside,
    };
    assert!(
        verify_confinement(
            Win32kAtStart::Refused,
            TokenAtStart::Restricted,
            Some("c"),
            &full
        )
        .is_ok()
    );
    for broken in [
        Installed {
            job_object: None,
            ..full.clone()
        },
        Installed {
            win32k: Win32k::NotRefused("open".to_owned()),
            ..full.clone()
        },
        Installed {
            token: Token::NotRestricted("full".to_owned()),
            ..full.clone()
        },
        Installed {
            container: Container::Outside("outside".to_owned()),
            ..full.clone()
        },
    ] {
        assert!(
            verify_confinement(
                Win32kAtStart::Refused,
                TokenAtStart::Restricted,
                Some("c"),
                &broken
            )
            .is_err(),
            "{broken:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_worker_starts_without_broker_secrets_and_is_ended_when_dropped() {
    let report = std::env::temp_dir().join(format!("quorra-worker-env-{}.txt", std::process::id()));
    let hello_file =
        std::env::temp_dir().join(format!("quorra-worker-hello-{}.bin", std::process::id()));
    let _ = std::fs::remove_file(&report);
    let _ = std::fs::remove_file(&hello_file);
    let mut hello_bytes = Vec::new();
    wire::write(
        &mut hello_bytes,
        &json!({
            "hello": { "refused": false, "why": null },
            "token": { "restricted": false, "why": null },
            "container": { "inside": false, "why": null },
        }),
        &[],
    )
    .expect("writes hello frame");
    std::fs::write(&hello_file, &hello_bytes).expect("writes hello file");
    let script = format!(
        "printf '%s\\n%s\\n%s\\n' \"$$\" \"$PWD\" \"${{QUORRA_TEST_SECRET:-absent}}\" > '{}'; \
         cat '{}'; \
         exec sleep 600",
        report.display(),
        hello_file.display()
    );
    let mut command = std::process::Command::new("sh");
    command.args(["-c", &script]);
    command.env("QUORRA_TEST_SECRET", "do-not-leak");
    let worker = super::Confined::start(
        &mut command,
        1 << 30,
        super::ProcessorTime::of(None),
        super::Win32kAtStart::Open,
        super::TokenAtStart::Full,
        None,
    )
    .expect("script greets with a valid hello");
    let written = std::fs::read_to_string(&report).expect("script wrote its env report");
    let mut lines = written.lines();
    let pid: u32 = lines.next().expect("pid").parse().expect("numeric pid");
    assert_eq!(lines.next(), Some("/"));
    assert_eq!(lines.next(), Some("absent"));
    drop(worker);
    let alive = std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .expect("kill runs")
        .success();
    assert!(!alive, "worker pid {pid} should be gone after drop");
    let _ = std::fs::remove_file(&report);
    let _ = std::fs::remove_file(&hello_file);
}

/// A print system of two installed queues, the first the default, whose dialog answers `chooses` and
/// whose question answers `says`.
struct InstalledQueues {
    chooses: Option<&'static str>,
    says: bool,
    spool_calls: usize,
}

impl Default for InstalledQueues {
    fn default() -> Self {
        Self {
            chooses: Some("Office"),
            says: true,
            spool_calls: 0,
        }
    }
}

/// The smallest whole `DEVMODE`, its last byte `last`.
fn devmode(last: u8) -> Vec<u8> {
    let mut bytes = vec![0_u8; 220];
    bytes[68..70].copy_from_slice(&220_u16.to_le_bytes());
    bytes[219] = last;
    bytes
}

impl PrintSystem for InstalledQueues {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        Ok(vec!["Office".to_owned(), "Backup".to_owned()])
    }
    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        Ok(Some("Office".to_owned()))
    }
    fn queue_defaults(&mut self, _printer: &str) -> Result<QueueDefaults, Error> {
        Ok(QueueDefaults {
            devmode: Devmode::default(),
            resolutions: Vec::new(),
            xps_driver: Some(true),
        })
    }
    fn input_bins(&mut self, _printer: &str) -> Result<Vec<InputBin>, Error> {
        Ok(Vec::new())
    }
    fn takes_png(&mut self, _printer: &str, _sample: &[u8]) -> Result<bool, Error> {
        Ok(false)
    }
    fn device_papers(
        &mut self,
        _printer: &str,
        _ticket: JobTicket<'_>,
        _papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        Ok(Vec::new())
    }
    fn choose(&mut self, _request: &Request) -> Result<Answer, Error> {
        Ok(self.chooses.map_or(Answer::Cancelled, |printer| {
            Answer::Print(Choice {
                printer: printer.to_owned(),
                devmode: devmode(0),
                fields: Devmode::default(),
                ranges: None,
                resolutions: Vec::new(),
            })
        }))
    }
    fn ask(&mut self, _title: &str, _question: &str, _detail: &str) -> Result<bool, Error> {
        Ok(self.says)
    }
    fn spool(&mut self, _job: &Job<'_>) -> Result<Spooled, Error> {
        self.spool_calls = self.spool_calls.saturating_add(1);
        Ok(Spooled {
            pages: 1,
            target: crate::Transport::Package(crate::PackageTarget::OpenXps),
            job: None,
            waited: None,
        })
    }
    fn spool_bands(&mut self, _job: &BandJob<'_>) -> Result<Spooled, Error> {
        self.spool_calls = self.spool_calls.saturating_add(1);
        Ok(Spooled {
            pages: 1,
            target: crate::Transport::GdiBands { png: false },
            job: None,
            waited: None,
        })
    }
}

/// A call with no payload.
fn call(header: serde_json::Value) -> wire::Frame {
    wire::Frame {
        header,
        payload: Vec::new(),
    }
}

/// The dialog asked for.
fn choosing() -> wire::Frame {
    let mut request = request();
    request.printer = "Office".to_owned();
    call(json!({ "call": "choose", "request": wire::request_to(&request) }))
}

/// The question put.
fn asking() -> wire::Frame {
    call(json!({ "call": "ask", "title": "t", "question": "q", "detail": "d" }))
}

/// `printer`'s defaults read, which every job asks before it writes.
fn reading(printer: &str) -> wire::Frame {
    call(json!({ "call": "queue_defaults", "printer": printer }))
}

/// Four bytes sent to `printer` under `ticket`, not followed.
fn sending(printer: &str, ticket: &serde_json::Value) -> wire::Frame {
    wire::Frame {
        header: json!({
            "call": "spool", "printer": printer, "name": "doc", "ticket": ticket, "wait_ms": null,
        }),
        payload: vec![1, 2, 3, 4],
    }
}

/// This tree's own ticket.
fn markup() -> serde_json::Value {
    json!({ "markup": "<psf:PrintTicket/>" })
}

/// The dialog's.
fn chosen() -> serde_json::Value {
    json!({ "devmode": devmode(0) })
}

/// A job to a queue, with a person there and a budget of four bytes.
fn asked(printer: Option<&str>) -> Asked {
    Asked {
        name: "doc".to_owned(),
        printer: printer.map(str::to_owned),
        to_queue: true,
        person: true,
        max_spool: 4,
        wait: None,
    }
}

/// Whether `policy` lets `frame` through to `system`. A call that is refused is refused by name.
fn permitted(policy: &mut Policy, frame: &wire::Frame, system: &mut InstalledQueues) -> bool {
    match policy.answer(frame, system) {
        Ok(_) => true,
        Err(super::ConfinedError::OutOfTurn(_)) => false,
        Err(other) => panic!("{other}"),
    }
}

/// The module's table, a row at a time: what each step may ask, in a job where every rule over the
/// table permits it.
#[test]
fn each_turn_permits_its_row_of_the_table_and_nothing_else() {
    // A row: the turn, those taken before it, and whether it reads, chooses, asks and sends.
    type Row = (&'static [Turn], Turn, [bool; 4]);
    let rows: [Row; 15] = [
        (
            &[],
            Turn::Whole { dialog: false },
            [true, false, true, true],
        ),
        (&[], Turn::State, [false; 4]),
        (&[], Turn::Choose, [true, true, false, false]),
        (&[], Turn::Prepare, [true, false, false, false]),
        (&[], Turn::Deliver, [false; 4]),
        (&[], Turn::Run, [true, false, true, true]),
        (&[Turn::Prepare], Turn::State, [false; 4]),
        (&[Turn::Prepare], Turn::Answer(true), [false; 4]),
        (&[Turn::Prepare], Turn::Prepare, [false; 4]),
        (&[Turn::Prepare], Turn::Choose, [false; 4]),
        (&[Turn::Prepare], Turn::Deliver, [false, false, false, true]),
        (&[Turn::Prepare], Turn::Run, [false, false, true, true]),
        (
            &[Turn::Prepare, Turn::Answer(false)],
            Turn::Deliver,
            [false; 4],
        ),
        (
            &[Turn::Prepare, Turn::Answer(true)],
            Turn::Deliver,
            [false, false, false, true],
        ),
        // The host put the question and has its yes, so the worker puts none (ADR 10688).
        (
            &[Turn::Prepare, Turn::Answer(true)],
            Turn::Run,
            [false, false, false, true],
        ),
    ];
    for (before, turn, row) in rows {
        let calls = [
            reading("Office"),
            choosing(),
            asking(),
            sending("Office", &markup()),
        ];
        for (frame, permits) in calls.iter().zip(row) {
            let mut policy = Policy::default();
            for &earlier in before {
                policy.begin(earlier, asked(None));
            }
            policy.begin(turn, asked(None));
            assert_eq!(
                permitted(&mut policy, frame, &mut InstalledQueues::default()),
                permits,
                "{before:?} then {turn:?}: {}",
                frame.header["call"]
            );
        }
        // The package to the caller: the same row, and nothing sent.
        let mut policy = Policy::default();
        for &step in before.iter().chain([&turn]) {
            policy.begin(
                step,
                Asked {
                    to_queue: false,
                    ..asked(None)
                },
            );
        }
        assert!(!permitted(
            &mut policy,
            &sending("Office", &markup()),
            &mut InstalledQueues::default()
        ));
    }
}

/// Rule 1: with a queue named, that one; with none, the system's default; and one the person chose in
/// the dialog because they chose it there, whether or not the list has it yet.
#[test]
fn a_job_names_one_queue_and_it_is_the_persons() {
    let mut system = InstalledQueues::default();
    for (named, theirs) in [(None, "Office"), (Some("Backup"), "Backup")] {
        for printer in ["Office", "Backup", "Unknown", r"\\attacker\pipe"] {
            let mut policy = Policy::whole(asked(named), false);
            assert_eq!(
                permitted(&mut policy, &reading(printer), &mut system),
                printer == theirs,
                "{named:?}: {printer}"
            );
            assert_eq!(
                permitted(&mut policy, &sending(printer, &markup()), &mut system),
                printer == theirs,
                "{named:?}: {printer}"
            );
        }
    }
    // A queue named that is not installed.
    let mut policy = Policy::whole(asked(Some("Unknown")), false);
    assert!(!permitted(&mut policy, &reading("Unknown"), &mut system));

    // One the dialog has just connected, for a job run whole and one taken a step at a time.
    let mut connected = InstalledQueues {
        chooses: Some(r"\\server\New"),
        ..InstalledQueues::default()
    };
    let mut whole = Policy::whole(asked(None), true);
    let mut stepped = Policy::default();
    stepped.begin(Turn::Choose, asked(None));
    for policy in [&mut whole, &mut stepped] {
        assert!(permitted(policy, &choosing(), &mut connected));
        assert!(permitted(policy, &reading(r"\\server\New"), &mut connected));
        assert!(!permitted(policy, &reading("Office"), &mut connected));
    }
    stepped.begin(Turn::Prepare, asked(None));
    stepped.begin(Turn::Deliver, asked(None));
    for policy in [&mut whole, &mut stepped] {
        assert!(!permitted(
            policy,
            &sending("Office", &chosen()),
            &mut connected
        ));
        assert!(permitted(
            policy,
            &sending(r"\\server\New", &chosen()),
            &mut connected
        ));
    }
    assert_eq!(connected.spool_calls, 2);

    // Named after the job was prepared: it goes where it was prepared for.
    let mut policy = Policy::default();
    policy.begin(Turn::Prepare, asked(Some("Office")));
    policy.begin(Turn::Deliver, asked(Some("Backup")));
    assert!(!permitted(
        &mut policy,
        &sending("Backup", &markup()),
        &mut system
    ));
    assert!(permitted(
        &mut policy,
        &sending("Office", &markup()),
        &mut system
    ));
}

/// Rule 2: a dialog that was to open must have answered with a choice, whatever step the worker
/// says comes next.
#[test]
fn nothing_is_sent_after_a_cancel_or_past_a_dialog_that_did_not_open() {
    let cancelling = || InstalledQueues {
        chooses: None,
        ..InstalledQueues::default()
    };
    for opened in [false, true] {
        let mut system = cancelling();
        let mut whole = Policy::whole(asked(None), true);
        let mut stepped = Policy::default();
        stepped.begin(Turn::Choose, asked(None));
        for policy in [&mut whole, &mut stepped] {
            assert_eq!(
                opened && permitted(policy, &choosing(), &mut system),
                opened
            );
        }
        for step in [Turn::Choose, Turn::Prepare, Turn::Deliver, Turn::Run] {
            stepped.begin(step, asked(None));
            for ticket in [markup(), chosen()] {
                assert!(!permitted(
                    &mut stepped,
                    &sending("Office", &ticket),
                    &mut system
                ));
            }
        }
        assert!(!permitted(&mut whole, &asking(), &mut system));
        assert!(!permitted(
            &mut whole,
            &sending("Office", &markup()),
            &mut system
        ));
        assert_eq!(system.spool_calls, 0);
    }
}

/// Rule 3: the question is put once, and only a yes goes on; a host's own no is a no as well.
#[test]
fn nothing_is_sent_after_a_no_and_the_question_is_put_once() {
    for says in [true, false] {
        let mut system = InstalledQueues {
            says,
            ..InstalledQueues::default()
        };
        let mut policy = Policy::whole(asked(None), false);
        assert!(permitted(&mut policy, &asking(), &mut system));
        assert!(!permitted(&mut policy, &asking(), &mut system));
        assert_eq!(
            permitted(&mut policy, &sending("Office", &markup()), &mut system),
            says
        );
    }
    let mut policy = Policy::default();
    policy.begin(Turn::Prepare, asked(None));
    policy.begin(Turn::Answer(false), asked(None));
    policy.begin(Turn::Run, asked(None));
    let mut system = InstalledQueues::default();
    for frame in [asking(), sending("Office", &markup())] {
        assert!(!permitted(&mut policy, &frame, &mut system));
    }

    // Nobody there when the job was prepared, so nobody is asked, whatever is set afterwards.
    let mut silent = Policy::default();
    silent.begin(
        Turn::Prepare,
        Asked {
            person: false,
            ..asked(None)
        },
    );
    silent.begin(Turn::Run, asked(None));
    assert!(!permitted(&mut silent, &asking(), &mut system));
}

/// ADR 10688: a worker that said its question waits sends nothing before the question has a yes, from
/// the host or from the person it is put to, whichever step it is asked to take.
#[test]
fn nothing_is_sent_while_the_question_the_worker_said_waits_has_no_yes() {
    let job = sending("Office", &markup());
    let waiting = || {
        let mut policy = Policy::default();
        policy.begin(Turn::Prepare, asked(None));
        policy.wait_for_an_answer();
        policy
    };
    let mut system = InstalledQueues::default();
    for turn in [Turn::Deliver, Turn::Run] {
        let mut policy = waiting();
        policy.begin(turn, asked(None));
        assert!(!permitted(&mut policy, &job, &mut system), "{turn:?}");
        policy.begin(Turn::Answer(true), asked(None));
        policy.begin(turn, asked(None));
        assert!(permitted(&mut policy, &job, &mut system), "{turn:?}");
    }
    for says in [true, false] {
        let mut system = InstalledQueues {
            says,
            ..InstalledQueues::default()
        };
        let mut policy = waiting();
        policy.begin(Turn::Run, asked(None));
        assert!(permitted(&mut policy, &asking(), &mut system));
        assert_eq!(permitted(&mut policy, &job, &mut system), says);
    }
}

/// What a worker reports of a job run whole: `status`, with the last fields and lines an honest one
/// has with it.
fn reported(status: i32, stopped: Option<&str>, lines: &[&str]) -> super::Finished {
    super::Finished {
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
        status,
        report: json!({
            "printer": "Office", "stopped": stopped,
            "stage": if stopped.is_some() { "stopped" } else { "delivered" },
        }),
        package: None,
    }
}

/// ADR 10687: a job run whole has the status its worker reports where that is what the print system
/// answered, and no status of the worker's where it is not.
#[test]
fn a_report_is_taken_where_it_is_what_became_of_the_job() {
    const SPOOLED: &str = "spooled: 1 pages as Package(OpenXps) to Office";
    const UNOPENED: &str = "the document does not open";
    let taken = |policy: &Policy, finished: &super::Finished| match policy.settled(finished) {
        Ok(status) => Some(status),
        Err(super::ConfinedError::Contradicted(_)) => None,
        Err(other) => panic!("{other}"),
    };
    let unopened = reported(3, Some(UNOPENED), &[UNOPENED]);
    let printed = reported(0, None, &[SPOOLED]);

    // Nothing was sent.
    let mut policy = Policy::whole(asked(None), false);
    assert_eq!(taken(&policy, &unopened), Some(Status::Unopened));
    assert_eq!(taken(&policy, &printed), None);
    for status in [1, 10, 11, -1] {
        let finished = reported(status, (status == 10).then_some("it waits"), &[]);
        assert_eq!(taken(&policy, &finished), None, "{status}");
    }

    // The queue took it.
    let send = sending("Office", &markup());
    assert!(permitted(
        &mut policy,
        &send,
        &mut InstalledQueues::default()
    ));
    assert_eq!(taken(&policy, &printed), Some(Status::Printed));
    let warned = reported(1, None, &["a loss", SPOOLED]);
    assert_eq!(taken(&policy, &warned), Some(Status::Warned));
    assert_eq!(taken(&policy, &unopened), None);
    assert_eq!(taken(&policy, &reported(0, None, &["a loss"])), None);
    let mut elsewhere = printed.clone();
    elsewhere.report["printer"] = json!("Backup");
    assert_eq!(taken(&policy, &elsewhere), None);

    // The queue took it and it failed there, or waits there; and the print system refused it.
    let spooled = |waited| Spooled {
        pages: 1,
        target: crate::Transport::Package(crate::PackageTarget::OpenXps),
        job: None,
        waited: Some(waited),
    };
    let failed = "not printed: it was deleted";
    let waits = "not yet printed: it is paused";
    let refused = "not spooled: no";
    for (answered, status, why) in [
        (
            Ok(spooled(Ended::Failed("it was deleted".to_owned()))),
            Status::Unsent,
            failed,
        ),
        (
            Ok(spooled(Ended::StillQueued("it is paused".to_owned()))),
            Status::StillQueued,
            waits,
        ),
        (
            Err(not_spooled(&Error::Brokered("no".to_owned()))),
            Status::Unsent,
            refused,
        ),
    ] {
        let mut lines = vec![why];
        if answered.is_ok() {
            lines.insert(0, SPOOLED);
        }
        policy.sent = Some(super::Sent {
            printer: "Office".to_owned(),
            bytes: 4,
            answered,
        });
        let honest = reported(status.code(), Some(why), &lines);
        assert_eq!(taken(&policy, &honest), Some(status), "{why}");
        assert_eq!(taken(&policy, &printed), None, "{why}");
        assert_eq!(taken(&policy, &unopened), None, "{why}");
    }

    // The package to the caller: one comes with a job that did not stop, and with no other.
    let caller = Asked {
        to_queue: false,
        ..asked(None)
    };
    let policy = Policy::whole(caller, false);
    for (stopped, package) in [(None, true), (None, false), (Some(UNOPENED), true)] {
        let mut finished = reported(if stopped.is_some() { 3 } else { 0 }, stopped, &[]);
        finished.package = package.then(|| vec![1]);
        let honest = package && stopped.is_none();
        assert_eq!(
            taken(&policy, &finished),
            honest.then_some(Status::Printed),
            "{stopped:?}, {package}"
        );
    }
}

/// Rules 4 and 5: one job, inside the budget it was prepared under, followed as long as was said,
/// under the ticket the person's dialog wrote.
#[test]
fn a_job_is_sent_once_within_its_budget_under_its_own_ticket() {
    let mut system = InstalledQueues::default();
    let mut policy = Policy::whole(asked(None), true);
    assert!(permitted(&mut policy, &choosing(), &mut system));
    assert!(!permitted(&mut policy, &choosing(), &mut system));
    let mut larger = sending("Office", &chosen());
    larger.payload.push(5);
    let mut followed = sending("Office", &chosen());
    followed.header["wait_ms"] = json!(1000);
    let mut renamed = sending("Office", &chosen());
    renamed.header["name"] = json!("another");
    for refused in [
        renamed,
        larger,
        followed,
        sending("Office", &markup()),
        sending("Office", &json!({ "devmode": devmode(1) })),
    ] {
        assert!(!permitted(&mut policy, &refused, &mut system));
    }
    let papers = |last| {
        call(json!({
            "call": "device_papers", "printer": "Office",
            "ticket": { "devmode": devmode(last) }, "papers": [],
        }))
    };
    assert!(!permitted(&mut policy, &papers(1), &mut system));
    assert!(permitted(&mut policy, &papers(0), &mut system));
    assert_eq!(policy.sent(), None);
    let send = sending("Office", &chosen());
    assert!(permitted(&mut policy, &send, &mut system));
    assert!(!permitted(&mut policy, &send, &mut system));
    assert_eq!(system.spool_calls, 1);
    assert_eq!(
        policy
            .sent()
            .map(|sent| (sent.printer.as_str(), sent.bytes)),
        Some(("Office", send.payload.len()))
    );
    // Nothing is asked of the print system or of the person for a job that was put (ADR 10730).
    for after in [papers(0), reading("Office"), asking(), choosing()] {
        assert!(!permitted(&mut policy, &after, &mut system), "{after:?}");
    }

    // A silent job has no `DEVMODE` of the dialog's to go under.
    let mut silent = Policy::whole(asked(None), false);
    assert!(!permitted(&mut silent, &send, &mut system));

    // A budget lowered after the job was prepared does not strand it.
    let mut lowered = Policy::default();
    lowered.begin(Turn::Prepare, asked(None));
    lowered.begin(
        Turn::Deliver,
        Asked {
            max_spool: 1,
            ..asked(None)
        },
    );
    assert!(permitted(
        &mut lowered,
        &sending("Office", &markup()),
        &mut system
    ));

    // The wait the person said is the wait asked for.
    let wait = Some(std::time::Duration::from_secs(1));
    let mut waited = Policy::whole(
        Asked {
            wait,
            ..asked(None)
        },
        false,
    );
    let mut followed = sending("Office", &markup());
    followed.header["wait_ms"] = json!(1000);
    assert!(permitted(&mut waited, &followed, &mut system));

    let mut oversized = call(json!({ "call": "takes_png", "printer": "Office" }));
    oversized.payload = vec![0_u8; usize::try_from(super::CALL_LIMIT).expect("a usize") + 1];
    let mut policy = Policy::whole(asked(None), false);
    assert!(!permitted(&mut policy, &oversized, &mut system));
}

/// ADR 10731: the document, what confined its reading and the print system's answer are written by the
/// broker, the last of them after everything a worker wrote, so no line of a worker's stands where
/// the answer is read.
#[test]
fn what_the_print_system_answered_is_the_last_word_of_a_report() {
    let start = super::Start {
        path: "a.pdf".to_owned(),
        name: "a.pdf".to_owned(),
        arguments: Vec::new(),
        password: None,
        confinement: "read in a worker".to_owned(),
        steps: false,
    };
    let own = ["document: a.pdf", "confinement: read in a worker"];
    let sentence = "spooled: 1 pages as Package(OpenXps) to Office";
    let spooled = |waited| Spooled {
        pages: 1,
        target: crate::Transport::Package(crate::PackageTarget::OpenXps),
        job: None,
        waited,
    };
    let twice = "not printed: the job was cancelled; print it again";
    let failed = "not printed: it jammed";
    let mut policy = Policy::whole(asked(None), false);
    for (waited, status, last) in [
        (None, 0, None),
        (
            Some(Ended::Printed("it left".to_owned())),
            0,
            Some("printed: it left"),
        ),
        (Some(Ended::Failed("it jammed".to_owned())), 7, Some(failed)),
    ] {
        policy.sent = Some(super::Sent {
            printer: "Office".to_owned(),
            bytes: 4,
            answered: Ok(spooled(waited)),
        });
        let stopped = (status == 7).then_some(failed);
        let answer: Vec<&str> = std::iter::once(sentence).chain(last).collect();
        let expected = |between: &[&str]| -> Vec<String> {
            [&own, between, &[super::policy::ANSWERED], &answer]
                .concat()
                .into_iter()
                .map(str::to_owned)
                .collect()
        };

        // An honest worker's lines are in the order they were written in.
        let honest = reported(status, stopped, &[&own, &["a loss"][..], &answer].concat());
        let told = policy.told(honest, &start);
        assert_eq!(told.lines, expected(&["a loss"]));

        // One that a document has taken over keeps what no field holds, and nothing else.
        let forged = "confinement: read in this process";
        let mut lying = reported(
            status,
            stopped.map(|_| "not printed: no paper"),
            &[&answer, &["document: b.pdf", forged, twice][..]].concat(),
        );
        lying.report["confinement"] = json!(forged);
        lying.report["bytes"] = json!("many");
        assert!(policy.settled(&lying).is_ok());
        let told = policy.told(lying, &start);
        assert_eq!(told.lines, expected(&[twice]));
        assert_eq!(told.report["lines"], json!(told.lines));
        assert_eq!(told.report["document"], "a.pdf");
        assert_eq!(told.report["confinement"], "read in a worker");
        assert_eq!(told.report["stopped"], json!(stopped));
        let sent = stopped.is_none().then_some(4);
        assert_eq!(told.report["bytes"]["sent"], json!(sent));
    }
}

/// A worker that greets, writes `frames` and then does what the shell's `then` says, given a moment
/// for its report.
#[cfg(unix)]
fn taken_over(name: &str, frames: &[u8], then: &str) -> std::path::PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quorra-silent-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a folder of this test's");
    let mut said = Vec::new();
    let greeting = json!({
        "hello": { "refused": false, "why": null },
        "token": { "restricted": false, "why": null },
        "container": { "inside": false, "why": null },
    });
    wire::write(&mut said, &greeting, &[]).expect("the greeting");
    said.extend_from_slice(frames);
    let words = directory.join("words");
    std::fs::write(&words, said).expect("the worker's words");
    let program = directory.join("worker");
    // Written by a process of its own, so that no other test's child holds it open for writing.
    let written = std::process::Command::new("sh")
        .args(["-c", r#"printf '%s\n' "$1" > "$0" && chmod +x "$0""#])
        .arg(&program)
        .arg(format!("#!/bin/sh\ncat '{}'\n{then}", words.display()))
        .status()
        .expect("sh runs");
    assert!(written.success());
    program
}

/// ADR 10730: once the print system has answered, a worker has a bounded time for its report, however
/// it spends it: in silence, a byte at a time, or in the middle of its report. The person is told
/// what became of the job, and that its report is not whole.
#[cfg(unix)]
#[test]
fn a_worker_that_does_not_report_a_sent_job_is_ended() {
    let moment = std::time::Duration::from_millis(400);
    let spool = sending("Office", &markup());
    let mut sent = Vec::new();
    wire::write(&mut sent, &spool.header, &spool.payload).expect("the job");
    let mut done = Vec::new();
    wire::write(&mut done, &json!({ "done": { "lines": [] } }), &[]).expect("a report");
    let half = [&sent[..], &done[..done.len() / 2]].concat();
    // A header of 65 536 bytes, and those one at a time.
    let dribbles = "printf '\\0\\0\\1\\0'\nwhile printf ' '; do sleep 0.05; done";
    for (name, frames, then, within) in [
        ("nothing", &sent, "exec sleep 60", moment),
        ("dribbles", &sent, dribbles, moment),
        ("half", &half, "echo stuck >&2\nexec sleep 60", moment),
        // It lives until its job is answered, and is not the bound's to end.
        ("dies", &half, "sleep 1.5\nexit 5", super::REPORT_WITHIN),
    ] {
        let silent = within == moment;
        let program = taken_over(name, frames, then);
        let begun = std::time::Instant::now();
        let mut worker = super::Confined::start(
            &mut std::process::Command::new(&program),
            1 << 30,
            super::ProcessorTime::of(None),
            super::Win32kAtStart::Open,
            super::TokenAtStart::Full,
            None,
        )
        .expect("the script greets");
        worker.report_within = within;
        let start = super::Start {
            path: String::new(),
            name: "doc".to_owned(),
            arguments: Vec::new(),
            password: None,
            confinement: String::new(),
            steps: false,
        };
        let mut policy = Policy::whole(asked(None), false);
        let mut system = InstalledQueues::default();
        let error = worker
            .serve_with(&start, b"", &mut system, &mut policy)
            .expect_err("no report comes");
        assert_eq!(
            matches!(error, super::ConfinedError::Silent { .. }),
            silent,
            "{name}: {error}"
        );
        assert_eq!(
            error.to_string().ends_with(": stuck"),
            then.contains("stuck"),
            "{error}"
        );
        assert!(policy.sent().is_some(), "{name}: the queue has the job");
        assert!(begun.elapsed() < std::time::Duration::from_secs(30));

        // The C caller's job, a step at a time, is held to the same.
        let mut stepped =
            super::stepped::Stepped::start(&program, "doc", b"", None).expect("the script greets");
        stepped.worker.report_within = within;
        let error = stepped
            .step(&json!({}), Turn::Run, asked(None), &mut system)
            .expect_err("no state comes");
        assert_eq!(
            matches!(error, super::ConfinedError::Silent { .. }),
            silent,
            "{name}: {error}"
        );
        assert!(stepped.sent().is_some());
        drop(std::fs::remove_dir_all(
            program.parent().expect("its folder"),
        ));
    }
}

/// ADR 10730: a worker that reads nothing holds a write as one that says nothing holds a read, and is
/// ended for it at the same moment.
#[cfg(unix)]
#[test]
fn a_worker_that_does_not_read_an_answer_is_ended() {
    let program = taken_over("unread", &[], "exec sleep 60");
    let mut worker = super::Confined::start(
        &mut std::process::Command::new(&program),
        1 << 30,
        super::ProcessorTime::of(None),
        super::Win32kAtStart::Open,
        super::TokenAtStart::Full,
        None,
    )
    .expect("the script greets");
    worker.report_until =
        std::time::Instant::now().checked_add(std::time::Duration::from_millis(200));
    // More than any pipe holds.
    let error = worker
        .say(&json!({}), &vec![0; 4 << 20])
        .expect_err("nobody reads it");
    assert!(
        matches!(error, super::ConfinedError::Silent { .. }),
        "{error}"
    );
    drop(std::fs::remove_dir_all(
        program.parent().expect("its folder"),
    ));
}

/// ADR 10613 over a worker's real pipes: one that sends its job and ends without a report leaves the
/// broker holding what the queue took; one that asks for another queue leaves it holding nothing.
#[cfg(unix)]
#[test]
fn a_job_the_queue_took_is_known_whatever_becomes_of_the_worker() {
    for (printer, sent) in [("Office", true), ("Backup", false)] {
        let said = std::env::temp_dir().join(format!(
            "quorra-worker-sent-{}-{printer}.bin",
            std::process::id()
        ));
        let mut frames = Vec::new();
        wire::write(
            &mut frames,
            &json!({
                "hello": { "refused": false, "why": null },
                "token": { "restricted": false, "why": null },
                "container": { "inside": false, "why": null },
            }),
            &[],
        )
        .expect("the greeting");
        let spool = sending(printer, &markup());
        wire::write(&mut frames, &spool.header, &spool.payload).expect("the job");
        std::fs::write(&said, &frames).expect("the worker's words");
        let mut command = std::process::Command::new("sh");
        command.args([
            "-c",
            &format!("cat '{}'; exec 1>&-; exec cat >/dev/null", said.display()),
        ]);
        let worker = super::Confined::start(
            &mut command,
            1 << 30,
            super::ProcessorTime::of(None),
            super::Win32kAtStart::Open,
            super::TokenAtStart::Full,
            None,
        )
        .expect("the script greets");
        let start = super::Start {
            path: String::new(),
            name: "doc".to_owned(),
            arguments: Vec::new(),
            password: None,
            confinement: String::new(),
            steps: false,
        };
        let mut system = InstalledQueues::default();
        let mut policy = Policy::whole(asked(None), false);
        let error = worker
            .serve_with(&start, b"", &mut system, &mut policy)
            .expect_err("no report comes");
        assert_eq!(
            matches!(error, super::ConfinedError::OutOfTurn(_)),
            !sent,
            "{error}"
        );
        assert_eq!(policy.sent().is_some(), sent);
        assert_eq!(system.spool_calls, usize::from(sent));
        drop(std::fs::remove_file(&said));
    }
}
