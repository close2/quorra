//! The worker's calls carried over a pipe and answered by the broker's print system, in one
//! process: what `quorra-print --confined` does across two.

use std::sync::{Arc, Mutex, PoisonError};

use print_job::ticket::Paper;
use serde_json::json;

use super::{Brokered, answer, wire};
use crate::devmode::{Devmode, Seed};
use crate::dialog::{Answer, Choice, Request};
use crate::system::{BandJob, PrintSystem};
use print_job::capabilities::InputBin;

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

/// A fake print system with two installed queues and a dialog returning a chosen `DEVMODE`.
struct InstalledQueues {
    printers: Vec<String>,
    devmode: Vec<u8>,
    spool_calls: usize,
}

impl PrintSystem for InstalledQueues {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        Ok(self.printers.clone())
    }
    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        Ok(self.printers.first().cloned())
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
    fn choose(&mut self, request: &Request) -> Result<Answer, Error> {
        Ok(Answer::Print(Choice {
            printer: request.printer.clone(),
            devmode: self.devmode.clone(),
            fields: Devmode::default(),
            ranges: None,
            resolutions: Vec::new(),
        }))
    }
    fn ask(&mut self, _title: &str, _question: &str, _detail: &str) -> Result<bool, Error> {
        Ok(true)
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

#[test]
fn policy_blocks_unlisted_and_unc_printers_forged_devmodes_and_disallowed_calls() {
    let mut valid_dm = vec![0_u8; 220];
    valid_dm[68..70].copy_from_slice(&220_u16.to_le_bytes());
    let mut forged_dm = valid_dm.clone();
    forged_dm[219] = 1;

    let mut system = InstalledQueues {
        printers: vec!["Office".to_owned(), "Backup".to_owned()],
        devmode: valid_dm.clone(),
        spool_calls: 0,
    };

    // Disallows choose, ask, and spool when not granted.
    let mut locked = super::Policy::new(Some("Office".to_owned()), false, false, false, 0);
    let ask = wire::Frame {
        header: json!({ "call": "ask", "title": "t", "question": "q", "detail": "d" }),
        payload: Vec::new(),
    };
    assert!(matches!(
        locked.answer(&ask, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    let spool = wire::Frame {
        header: json!({
            "call": "spool", "printer": "Office", "name": "doc",
            "ticket": { "markup": "<psf:PrintTicket/>" }, "wait_ms": null,
        }),
        payload: vec![1, 2, 3],
    };
    assert!(matches!(
        locked.answer(&spool, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    let choose = wire::Frame {
        header: json!({ "call": "choose", "request": wire::request_to(&request()) }),
        payload: Vec::new(),
    };
    assert!(matches!(
        locked.answer(&choose, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));

    // Rejects unlisted, unpinned, and UNC printer paths.
    for bad in ["Unknown", "Backup", r"\\attacker\pipe"] {
        let frame = wire::Frame {
            header: json!({ "call": "queue_defaults", "printer": bad }),
            payload: Vec::new(),
        };
        assert!(
            matches!(
                locked.answer(&frame, &mut system),
                Err(super::ConfinedError::OutOfTurn(_))
            ),
            "{bad}"
        );
    }
    let png_oversized = wire::Frame {
        header: json!({ "call": "takes_png", "printer": "Office" }),
        payload: vec![0_u8; usize::try_from(super::CALL_LIMIT).expect("fits in usize") + 1],
    };
    assert!(matches!(
        locked.answer(&png_oversized, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));

    // Allows choose once, remembers DEVMODE, rejects forged DEVMODE, caps spool size, allows spool once.
    let mut interactive = super::Policy::new(None, true, true, true, 4);
    assert!(interactive.answer(&choose, &mut system).is_ok());
    assert!(matches!(
        interactive.answer(&choose, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    let forged = wire::Frame {
        header: json!({
            "call": "device_papers", "printer": "Office",
            "ticket": { "devmode": forged_dm }, "papers": [],
        }),
        payload: Vec::new(),
    };
    assert!(matches!(
        interactive.answer(&forged, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    let too_big = wire::Frame {
        header: json!({
            "call": "spool", "printer": "Office", "name": "doc",
            "ticket": { "devmode": valid_dm }, "wait_ms": null,
        }),
        payload: vec![0_u8; 5],
    };
    assert!(matches!(
        interactive.answer(&too_big, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    let ok_spool = wire::Frame {
        header: json!({
            "call": "spool", "printer": "Office", "name": "doc",
            "ticket": { "devmode": valid_dm }, "wait_ms": null,
        }),
        payload: vec![1, 2, 3, 4],
    };
    assert!(interactive.answer(&ok_spool, &mut system).is_ok());
    assert!(matches!(
        interactive.answer(&ok_spool, &mut system),
        Err(super::ConfinedError::OutOfTurn(_))
    ));
    assert_eq!(system.spool_calls, 1);
}
