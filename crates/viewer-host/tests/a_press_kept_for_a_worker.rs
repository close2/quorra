//! Keys pressed while the worker that reads the document has answered nothing are kept, and are decided
//! in the order they were pressed in, each out of the answers after the one before it (ADRs 10734 and
//! 11569).
//!
//! What each key comes to is not this test's to say: it is what the same keys come to one at a time in a
//! window whose document is read in its own process. What this holds beside that is that the order
//! matters here: Space turns the page until Tab has brought the focus to the check box.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use viewer_core::{Answer, Command, DocumentId, Event, Query};
use viewer_host::in_order::{Behind, Given, Press, give_up, keep, learn, next_due};
use viewer_host::{Decided, Key, Keyboard, Mode, Modifiers, System, Waiting, decide};
use viewer_seat::Seat;

#[expect(dead_code, reason = "the worker is stopped here and never killed")]
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
mod worker_process;
#[path = "../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

const DOCUMENT: DocumentId = DocumentId(1);

/// The focus to the check box, and the box turned on, off and on.
const KEYS: [Key; 4] = [Key::Tab, Key::Space, Key::Space, Key::Space];

/// Two pages, the first with a check box.
const A_CHECK_BOX: &str = "%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >> endobj
2 0 obj << /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [5 0 R] >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >> endobj
5 0 obj << /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [20 150 40 170] /F 4
/AS /Off /V /Off /AP << /N << /Yes 6 0 R /Off 6 0 R >> >> >> endobj
6 0 obj << /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>
stream

endstream endobj
trailer << /Size 7 /Root 1 0 R >>
%%EOF
";

/// A window that has a seat and what waits.
struct Window {
    seat: Seat,
    woken: Receiver<()>,
    behind: VecDeque<Behind>,
    /// The commands the keys came to, in order.
    did: Vec<String>,
    /// How often what waited had to go on waiting.
    asked_too_early: usize,
}

impl Window {
    fn over(seat: Seat, woken: Receiver<()>) -> Self {
        let mut window = Self {
            seat,
            woken,
            behind: VecDeque::new(),
            did: Vec::new(),
            asked_too_early: 0,
        };
        window.seat.handle(Command::Open {
            id: DOCUMENT,
            bytes: A_CHECK_BOX.as_bytes().to_vec().into(),
            password: None,
            fragment: None,
        });
        window.settle();
        window
    }

    /// Hears until nothing is waited for.
    fn settle(&mut self) {
        loop {
            for event in self.seat.hear() {
                assert!(!matches!(event, Event::OpenFailed { .. }), "{event:?}");
            }
            if !self.seat.waits() {
                return;
            }
            self.woken
                .recv_timeout(Duration::from_secs(120))
                .expect("the worker answers");
        }
    }

    /// What `key` comes to, or `None` where that is not known yet.
    fn decides(&self, key: Key) -> Option<Vec<Command>> {
        let decided = decide(
            System::Plain,
            &self.seat,
            key,
            Modifiers::NONE,
            Mode::Reading,
            Waiting::Nothing,
            Keyboard::Page,
        );
        match decided {
            Decided::NotYet => None,
            Decided::Send(command) => Some(vec![command]),
            Decided::Fill(commands) => Some(commands),
            Decided::Activate { annotation, .. } => Some(vec![Command::Activate(annotation)]),
            other => panic!("{key:?} is {other:?}"),
        }
    }

    /// A key pressed by a person: done, or kept where it cannot be decided or something waits.
    fn press(&mut self, key: Key) {
        let given = Given::to_a_key(&self.seat, key, Modifiers::NONE);
        if self.behind.is_empty()
            && let Some(commands) = self.decides(key)
        {
            self.carry_out(commands);
            return;
        }
        let press = Press::Key(key, Modifiers::NONE);
        keep(&mut self.behind, press, given, Instant::now());
    }

    fn carry_out(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.did.push(format!("{command:?}"));
            self.seat.handle(command);
        }
    }

    /// Does what waits, as a window's drain does: each press when its turn comes, and where the viewer
    /// has not said what that one is for, it stays and is asked about again when something was heard.
    fn does_what_waits(&mut self) {
        while !self.behind.is_empty() {
            let due = next_due(&mut self.behind, &self.seat, None);
            assert_eq!(due.passed_over, [], "{:?}", due.gone);
            if due.not_yet {
                self.asked_too_early = self.asked_too_early.saturating_add(1);
                self.settle();
                continue;
            }
            let Some((Press::Key(key, _), _)) = due.press else {
                panic!("{due:?}")
            };
            let commands = self.decides(key).expect("everything before it was heard");
            self.carry_out(commands);
            learn(&mut self.behind, &self.seat);
        }
        self.settle();
    }

    /// The page, and what the box holds.
    fn state(&self) -> String {
        let Ok(Answer::Fields(fields)) = self.seat.ask(Query::Fields) else {
            panic!("the fields are known")
        };
        let Ok(Answer::Page { index, .. }) = self.seat.ask(Query::CurrentPage) else {
            panic!("the page is known")
        };
        let on: Vec<bool> = fields
            .iter()
            .flat_map(|field| &field.widgets)
            .map(|widget| widget.on)
            .collect();
        format!("page {index}, boxes on: {on:?}")
    }
}

/// Sends the worker `signal`.
fn signal(pid: u32, signal: &str) {
    let sent = std::process::Command::new("kill")
        .args([signal, &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(sent.success());
}

#[test]
fn keys_pressed_before_an_answer_are_done_in_their_order() {
    worker_programs::require(&worker_programs::VIEW);
    let mut here = Window::over(Seat::here(600, 400, 1.0), channel().1);
    for key in KEYS {
        here.press(key);
        here.settle();
    }
    assert_eq!(here.state(), "page 0, boxes on: [true]");

    let (wake, woken) = channel();
    let seat = Seat::confined(600, 400, 1.0, move || {
        let _the_window_has_gone = wake.send(());
    });
    let mut across = Window::over(seat, woken);
    let worker = worker_process::the_worker();
    signal(worker, "-STOP");
    // Something the page shows is under way, so what the focus is on is not known.
    across.seat.handle(Command::Scroll { dx: 0.0, dy: 0.0 });
    for key in KEYS {
        across.press(key);
    }
    let decided = across.did.len();
    assert_eq!(across.behind.len(), KEYS.len() - decided);
    assert!(
        decided <= 1,
        "only Tab names its own work: {:?}",
        across.did
    );
    assert!(
        give_up(&mut across.behind, Instant::now()).is_empty(),
        "they are kept"
    );
    let due = next_due(&mut across.behind, &across.seat, None);
    assert!(due.not_yet && due.press.is_none() && due.passed_over.is_empty());
    assert_eq!(across.behind.len(), KEYS.len() - decided, "nothing is lost");
    signal(worker, "-CONT");
    across.does_what_waits();
    assert!(
        across.asked_too_early > 0,
        "each waited for the one before it"
    );
    assert_eq!(across.did, here.did);
    assert_eq!(across.state(), here.state());
}
