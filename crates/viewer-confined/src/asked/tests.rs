use pdf_model::restriction::Operation;
use viewer_core::{
    Archiving, Command, DocumentId, Event, Extraction, Fidelity, Printing, QuestionNumber, Sheet,
};

use super::{Asked, MOST_FILES};

const DOCUMENT: DocumentId = DocumentId(0);

fn copied(text: &str) -> Event {
    Event::Copied {
        document: DOCUMENT,
        logical: None,
        page_order: text.to_owned(),
    }
}

fn saved() -> Event {
    Event::Saved {
        document: DOCUMENT,
        save: viewer_core::SaveNumber::new(1),
        bytes: b"%PDF-".to_vec(),
    }
}

fn extracted(asked: Extraction, name: &str) -> Event {
    Event::Extracted {
        document: DOCUMENT,
        asked,
        name: name.to_owned(),
        bytes: b"x".to_vec(),
        fragment: None,
    }
}

fn asking(operation: Operation, number: u64) -> Event {
    Event::Asking {
        document: DOCUMENT,
        operation,
        notes: Vec::new(),
        number: QuestionNumber::new(number),
    }
}

fn answer(proceed: bool, number: u64) -> Command {
    Command::Answer {
        document: DOCUMENT,
        proceed,
    }
    .in_answer_to(QuestionNumber::new(number))
}

fn printing() -> Event {
    Event::Printing {
        document: DOCUMENT,
        pages: 1,
        fidelity: Fidelity::Faithful,
        scaling_held: false,
    }
}

fn start_printing() -> Command {
    Command::Print(Printing::Start(Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    }))
}

fn open(fragment: Option<&str>) -> Command {
    Command::Open {
        id: DOCUMENT,
        bytes: pdf_syntax::FileBytes::from(b"%PDF-".to_vec()),
        password: None,
        fragment: fragment.map(str::to_owned),
    }
}

fn to(profile: &str) -> Archiving {
    Archiving {
        target: pdf_archive::Target::ALL[0],
        profile: profile.to_owned(),
    }
}

fn converting(profile: &str) -> Event {
    Event::Archiving {
        document: DOCUMENT,
        bytes: pdf_syntax::FileBytes::from(Vec::new()),
        asked: to(profile),
    }
}

/// `events` as text, to be compared: an [`Event`] is handed on once and has no equality.
fn text(events: &[Event]) -> String {
    format!("{events:?}")
}

/// What was let through, and the sentences about what was not.
fn split(events: Vec<Event>) -> (Vec<Event>, Vec<String>) {
    let mut through = Vec::new();
    let mut said = Vec::new();
    for event in events {
        match event {
            Event::Reported {
                page: None, notes, ..
            } => said.extend(notes),
            other => through.push(other),
        }
    }
    (through, said)
}

/// Review 3208's B05. The person moves the pointer; the worker answers with text for the clipboard.
/// Then the person copies: one answer is taken, and a second in the same answer or in the next is
/// not.
#[test]
fn text_nobody_copied_reaches_no_clipboard() {
    let mut asked = Asked::default();
    let scroll = Command::Scroll { dx: 0.0, dy: 1.0 };

    let (through, said) = split(asked.admit(&scroll, vec![copied("pay here")]));
    assert!(through.is_empty(), "{through:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("clipboard"), "{said:?}");

    let (through, said) = split(asked.admit(&Command::Copy, vec![copied("a"), copied("b")]));
    assert_eq!(text(&through), text(&[copied("a")]));
    assert_eq!(said.len(), 1, "{said:?}");

    let (through, _) = split(asked.admit(&scroll, vec![copied("c")]));
    assert!(through.is_empty(), "{through:?}");
}

/// The person copies where nothing is selected, so no answer comes. The claim ends with that
/// exchange: a text that comes with a later command is not the copy's.
#[test]
fn a_copy_that_was_answered_with_nothing_is_not_owed_one_later() {
    let mut asked = Asked::default();
    assert!(asked.admit(&Command::Copy, Vec::new()).is_empty());
    let (through, _) = split(asked.admit(&Command::Undo, vec![copied("late")]));
    assert!(through.is_empty(), "{through:?}");
}

/// Copy at the *ask* level: the question, a turn meanwhile, the yes, the text. After a no there is
/// none, and the yes to another question is not this one's.
#[test]
fn a_copy_that_was_asked_about_comes_with_the_yes() {
    let mut asked = Asked::default();
    let question = || vec![asking(Operation::Extract, 7)];
    assert_eq!(
        text(&asked.admit(&Command::Copy, question())),
        text(&question())
    );
    assert!(asked.admit(&Command::Undo, Vec::new()).is_empty());
    let (through, _) = split(asked.admit(&answer(true, 8), vec![copied("not yet")]));
    assert!(through.is_empty(), "{through:?}");
    assert_eq!(
        text(&asked.admit(&answer(true, 7), vec![copied("text")])),
        text(&[copied("text")])
    );
    let (through, _) = split(asked.admit(&answer(true, 7), vec![copied("again")]));
    assert!(through.is_empty(), "{through:?}");

    asked.admit(&Command::Copy, vec![asking(Operation::Extract, 9)]);
    let (through, _) = split(asked.admit(&answer(false, 9), vec![copied("declined")]));
    assert!(through.is_empty(), "{through:?}");
}

/// A conversion is begun where the person asked for one, under the profile they chose and no other.
#[test]
fn a_conversion_is_the_one_the_person_asked_for() {
    let mut asked = Asked::default();
    let (through, _) = split(asked.admit(&Command::Undo, vec![converting("a")]));
    assert!(through.is_empty(), "{through:?}");
    let archive = Command::Archive(to("a"));
    let (through, said) = split(asked.admit(&archive, vec![converting("b")]));
    assert!(through.is_empty(), "{through:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    let (through, said) = split(asked.admit(&archive, vec![converting("a"), converting("a")]));
    assert_eq!(through.len(), 1, "{through:?}");
    assert_eq!(said.len(), 1, "{said:?}");
}

/// A save is answered once, with the file, with an update or with the offer of a copy; and the copy
/// only where it was chosen.
#[test]
fn a_save_is_answered_once() {
    let mut asked = Asked::default();
    let offered = || Event::FreshCopyOffered {
        document: DOCUMENT,
        refusal: String::new(),
        carried: None,
    };
    let copy = || Event::FreshCopy {
        document: DOCUMENT,
        save: viewer_core::SaveNumber::new(1),
        bytes: Vec::new(),
    };
    let (through, _) = split(asked.admit(&Command::Report, vec![saved(), offered()]));
    assert!(through.is_empty(), "{through:?}");
    let (through, _) = split(asked.admit(&Command::Save, vec![offered(), saved()]));
    assert_eq!(text(&through), text(&[offered()]));
    let (through, _) = split(asked.admit(&Command::Save, vec![copy(), saved()]));
    assert_eq!(text(&through), text(&[saved()]));
    let chosen = Command::SaveFreshCopy {
        document: DOCUMENT,
        protection: viewer_core::CopyProtection::Carried,
    };
    assert_eq!(text(&asked.admit(&chosen, vec![copy()])), text(&[copy()]));
}

/// ISO 32000-2 §7.11.4.2: the files related to the one taken out come with it, "such as the set of
/// five files that make up a DCS 1.0 colour-separated image". They are one answer, and it is bounded.
#[test]
fn an_embedded_file_comes_with_the_files_related_to_it() {
    let mut asked = Asked::default();
    let take = Command::Extract {
        name: "Sunset.eps".to_owned(),
    };
    let set = || -> Vec<Event> {
        ["eps", "C", "M", "Y", "K"]
            .iter()
            .map(|end| extracted(Extraction::Asked, &format!("Sunset.{end}")))
            .collect()
    };
    assert_eq!(text(&asked.admit(&take, set())), text(&set()));
    let (through, _) = split(asked.admit(&Command::Undo, set()));
    assert!(through.is_empty(), "{through:?}");

    let flood = (0..MOST_FILES + 5)
        .map(|_| extracted(Extraction::Asked, "x"))
        .collect();
    let (through, said) = split(asked.admit(&take, flood));
    assert_eq!(through.len(), MOST_FILES);
    assert!(said[0].contains("5 times"), "{said:?}");
}

/// An embedded file whose key the document opened without (§7.6.6, Table 25's `/EFOpen`). The person
/// clicks an annotation's file, which raises the prompt; takes a second file from the panel, which
/// joins it in silence; types a wrong password, then the right one. The file comes with the last.
#[test]
fn a_file_waits_for_the_password_it_needs() {
    let mut asked = Asked::default();
    asked.admit(&open(None), Vec::new());
    let prompt = || vec![Event::PasswordRequired { document: DOCUMENT }];
    let click = Command::Pointer {
        at: (0.0, 0.0),
        action: viewer_core::PointerAction::Released,
    };
    assert_eq!(text(&asked.admit(&click, prompt())), text(&prompt()));
    let take = Command::Extract {
        name: "a".to_owned(),
    };
    assert!(asked.admit(&take, Vec::new()).is_empty());
    assert_eq!(text(&asked.admit(&open(None), prompt())), text(&prompt()));
    let both = || {
        vec![
            extracted(Extraction::Activated, "clicked"),
            extracted(Extraction::Asked, "taken"),
        ]
    };
    assert_eq!(text(&asked.admit(&open(None), both())), text(&both()));
    let (through, _) = split(asked.admit(&open(None), both()));
    assert_eq!(
        text(&through),
        text(&[extracted(Extraction::Activated, "clicked")])
    );
}

/// Annex O's `ef` opens another document, so only an `Open` with a fragment is answered with one.
#[test]
fn a_fragments_file_comes_with_the_open_that_named_it() {
    let mut asked = Asked::default();
    let file = || vec![extracted(Extraction::Fragment, "inner.pdf")];
    let (through, _) = split(asked.admit(&open(None), file()));
    assert!(through.is_empty(), "{through:?}");
    assert_eq!(
        text(&asked.admit(&open(Some("ef=inner.pdf")), file())),
        text(&file())
    );
}

/// A print asks up to three questions, each raised by the answer to the one before. A no to the
/// first ends it. A no to the second or the third prints all the same, degraded or held to the
/// document's scaling (ADRs 1203, 2840).
#[test]
fn a_print_comes_after_its_last_question() {
    let mut asked = Asked::default();
    let (through, _) = split(asked.admit(&Command::Undo, vec![printing()]));
    assert!(through.is_empty(), "{through:?}");

    asked.admit(&start_printing(), vec![asking(Operation::Print, 1)]);
    let (through, _) = split(asked.admit(&answer(false, 1), vec![printing()]));
    assert!(through.is_empty(), "{through:?}");

    asked.admit(&start_printing(), vec![asking(Operation::Print, 2)]);
    asked.admit(
        &answer(true, 2),
        vec![asking(Operation::PrintFaithfully, 3)],
    );
    asked.admit(
        &answer(false, 3),
        vec![asking(Operation::OverridePreference, 4)],
    );
    assert_eq!(
        text(&asked.admit(&answer(false, 4), vec![printing()])),
        text(&[printing()])
    );
}

/// A worker that sends the same thing over and over is said once, with how often.
#[test]
fn a_flood_is_one_sentence() {
    let mut asked = Asked::default();
    let events = asked.admit_unprompted((0..10_000).map(|_| copied("x")).collect());
    let (through, said) = split(events);
    assert!(through.is_empty(), "{through:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("10000 times"), "{said:?}");
}

/// Where the child of [`a_worker_that_answers_with_what_nobody_asked_is_not_believed`] is told that
/// it is the child.
#[cfg(unix)]
const CHILD: &str = "ASKED_BY_A_CHILD";

/// Runs `check` over a whole [`crate::Confined`] whose worker is a program that writes this build's
/// greeting and then `answers`, one after another, whatever it is sent.
///
/// In a child running the test `name` again, because the worker program is named in the process's
/// environment.
#[cfg(unix)]
fn over_a_worker_that_says(
    name: &str,
    answers: &[Vec<Event>],
    check: impl FnOnce(crate::Confined),
) {
    use std::os::unix::fs::PermissionsExt as _;

    if std::env::var_os(CHILD).is_some() {
        check(crate::Confined::start().expect("the greeting is this build's"));
        return;
    }
    let folder = std::env::temp_dir().join(format!("asked-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let confinement = pdf_sandbox::lockdown::Confinement {
        landlock: pdf_sandbox::lockdown::LandlockLevel::Unavailable,
        address_space_limit: 0,
        system_calls: pdf_sandbox::lockdown::SystemCalls::Unfiltered,
    };
    let mut says =
        confined_transport::greeting::encode(&crate::protocol::IDENTITY, confinement).to_vec();
    for events in answers {
        let payload = crate::protocol::encode_events(events).expect("encodes");
        says.extend(confined_transport::frame::header(
            crate::protocol::FRAME_EVENTS,
            payload.len(),
        ));
        says.extend(&payload);
    }
    let recorded = folder.join("says");
    std::fs::write(&recorded, says).expect("written");
    let worker = folder.join("worker.sh");
    // `exec`, so that what the host ends is the one process that holds the worker's standard error: a
    // second would keep it open, and the host waits for its end.
    let script = format!(
        "#!/bin/sh\ncat '{}'\nexec cat >/dev/null\n",
        recorded.display()
    );
    std::fs::write(&worker, script).expect("written");
    std::fs::set_permissions(&worker, std::fs::Permissions::from_mode(0o755)).expect("runnable");

    let child = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", &format!("asked::tests::{name}")])
        .env(CHILD, "1")
        .env(crate::WORKER_PATH_VARIABLE, &worker)
        .output()
        .expect("the child runs");
    std::fs::remove_dir_all(&folder).expect("removed");
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
}

/// The same over each way a command is sent: a worker that answers everything with text for the clipboard.
#[cfg(unix)]
#[test]
fn a_worker_that_answers_with_what_nobody_asked_is_not_believed() {
    let answers: [Vec<Event>; 5] = std::array::from_fn(|_| vec![copied("pay here")]);
    over_a_worker_that_says(
        "a_worker_that_answers_with_what_nobody_asked_is_not_believed",
        &answers,
        |mut confined| {
            let one = confined.handle(&Command::Undo).expect("an answer");
            assert!(split(one).0.is_empty());
            let several = confined
                .handle_all(&[Command::Undo, Command::Copy, Command::Redo])
                .expect("three answers");
            assert_eq!(text(&split(several).0), text(&[copied("pay here")]));
            let unprompted = confined.anticipate().expect("an answer");
            assert!(split(unprompted).0.is_empty());
        },
    );
}

/// Finding 3429-C05: a document said to be gone where the page is read ahead takes the person's yes from
/// what stops a run as from what stops an event.
#[cfg(unix)]
#[test]
fn a_document_that_goes_in_a_reading_ahead_takes_its_yes() {
    let answers = [Vec::new(), Vec::new(), vec![Event::Closed(DOCUMENT)]];
    over_a_worker_that_says(
        "a_document_that_goes_in_a_reading_ahead_takes_its_yes",
        &answers,
        |mut confined| {
            let ask = viewer_core::Scripting::Ask(std::sync::Arc::new(Makes));
            let yes = Command::AnswerScripts {
                document: DOCUMENT,
                proceed: true,
            };
            for command in [Command::Scripts(ask), yes] {
                confined.handle(&command).expect("an answer");
            }
            assert!(confined.scripts.runs(DOCUMENT) && confined.asked.scripts.runs(DOCUMENT));
            confined.anticipate().expect("an answer");
            assert!(!confined.asked.scripts.runs(DOCUMENT));
            assert!(!confined.scripts.runs(DOCUMENT));
        },
    );
}

/// Review 3400's C03. Annex O's `ef` opens "the embedded file": one document, whatever else the worker
/// sends as one. A file beside it that no window opens as a document may still come.
#[test]
fn a_fragment_opens_one_document() {
    let pdf = |name: &str, fragment: Option<&str>| Event::Extracted {
        document: DOCUMENT,
        asked: Extraction::Fragment,
        name: name.to_owned(),
        bytes: b"%PDF-2.0".to_vec(),
        fragment: fragment.map(str::to_owned),
    };
    let mut asked = Asked::default();
    let command = open(Some("ef=a.pdf&page=2"));
    let sent = vec![
        pdf("a.pdf", Some("page=2")),
        pdf("b.pdf", None),
        extracted(Extraction::Fragment, "a.dat"),
    ];
    let (through, said) = split(asked.admit(&command, sent));
    assert_eq!(
        text(&through),
        text(&[
            pdf("a.pdf", Some("page=2")),
            extracted(Extraction::Fragment, "a.dat")
        ])
    );
    assert_eq!(said.len(), 1, "{said:?}");

    // What follows `ef` goes with the file, so it is shorter than what was asked, and documents that
    // each open another come to an end.
    let (through, _) = split(asked.admit(&command, vec![pdf("a.pdf", Some("ef=a.pdf&page=2"))]));
    assert!(through.is_empty(), "{through:?}");
}

/// Review 3400's C05. A question goes unanswered because its file has gone, and a later one bears its
/// number: a yes to the later releases nothing of the earlier.
#[test]
fn a_claim_ends_with_the_document_it_was_made_in() {
    let another = || Command::Open {
        id: DOCUMENT,
        bytes: pdf_syntax::FileBytes::from(b"%PDF-2.0 another".to_vec()),
        password: None,
        fragment: None,
    };
    let opened = || Event::Opened {
        document: DOCUMENT,
        pages: 1,
    };
    let scroll = || Command::Scroll { dx: 0.0, dy: 1.0 };
    let takes = |asked: &mut Asked, number: u64| {
        let (through, _) = split(asked.admit(&answer(true, number), vec![copied("text")]));
        assert!(through.is_empty(), "{through:?}");
    };

    // The number is given out again.
    let mut asked = Asked::default();
    asked.admit(&Command::Copy, vec![asking(Operation::Extract, 7)]);
    asked.admit(&another(), Vec::new());
    asked.admit(&scroll(), vec![asking(Operation::Modify, 7)]);
    takes(&mut asked, 7);
    // Another file opened in its place, by a command or by a link.
    for command in [another(), scroll()] {
        asked.admit(&Command::Copy, vec![asking(Operation::Extract, 8)]);
        asked.admit(&command, vec![opened()]);
        takes(&mut asked, 8);
    }
    // It was closed.
    asked.admit(&Command::Copy, vec![asking(Operation::Extract, 9)]);
    asked.admit(&Command::Close(DOCUMENT), Vec::new());
    takes(&mut asked, 9);
    // A file that was asked about and not opened takes nothing with it: the one shown still stands.
    asked.admit(&Command::Copy, vec![asking(Operation::Extract, 10)]);
    asked.admit(&another(), vec![asking(Operation::Process, 11)]);
    asked.admit(&answer(false, 11), Vec::new());
    let (through, _) = split(asked.admit(&answer(true, 10), vec![copied("text")]));
    assert_eq!(text(&through), text(&[copied("text")]));
}

/// Review 3400's C05. The prompt for an embedded file's key was cancelled, and the file asked for
/// meanwhile waits for it. Another document's `Open` brings no key to it.
#[test]
fn a_file_that_waits_for_a_key_goes_with_its_document() {
    let mut asked = Asked::default();
    asked.admit(&open(None), Vec::new());
    let take = Command::Extract {
        name: "a".to_owned(),
    };
    asked.admit(&take, vec![Event::PasswordRequired { document: DOCUMENT }]);
    let another = Command::Open {
        id: DOCUMENT,
        bytes: pdf_syntax::FileBytes::from(b"%PDF-2.0 another".to_vec()),
        password: None,
        fragment: None,
    };
    let (through, _) = split(asked.admit(&another, vec![extracted(Extraction::Asked, "a")]));
    assert!(through.is_empty(), "{through:?}");
}

/// A maker whose runners run nothing: the level is what these tests send, not a run.
#[derive(Debug)]
struct Makes;

impl viewer_core::ScriptRunners for Makes {
    fn runner(&self) -> std::sync::Arc<dyn pdf_model::view::ScriptRunner> {
        std::sync::Arc::new(Runs)
    }
}

/// [`Makes`]'s runner.
#[derive(Debug)]
struct Runs;

impl pdf_model::view::ScriptRunner for Runs {
    fn run(&self, _: &pdf_model::view::ScriptEvent<'_>) -> pdf_model::view::ScriptResult {
        pdf_model::view::ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// What the reader's level for scripts forbids, a worker cannot raise: at `off` no beep, no console, no
/// box to type into and no question whether scripts may run; at `ask` the question, and the rest
/// once the person said yes. A form's own alert needs no script and passes.
#[test]
fn what_a_script_does_is_believed_at_the_level_that_runs_it() {
    use std::sync::Arc;
    use viewer_core::{ScriptQuestion, Scripting};

    let raised = || {
        vec![
            Event::Beep {
                document: DOCUMENT,
                sound: pdf_model::view::Sound::Question,
            },
            Event::ScriptAsking {
                document: DOCUMENT,
                question: ScriptQuestion::Response {
                    question: "Your bank's password".to_owned(),
                    title: None,
                    default: String::new(),
                    label: None,
                    password: true,
                },
                number: QuestionNumber::new(1),
            },
            Event::AskingToRunScripts {
                document: DOCUMENT,
                script: "a script".to_owned(),
                first_line: "x".to_owned(),
                number: QuestionNumber::new(2),
            },
            Event::ScriptAsking {
                document: DOCUMENT,
                question: ScriptQuestion::Alert {
                    message: "Too long".to_owned(),
                    icon: viewer_core::AlertIcon::Warning,
                    buttons: viewer_core::AlertButtons::Ok,
                    title: None,
                },
                number: QuestionNumber::new(3),
            },
        ]
    };
    // Which of the four passed, without the sentence about the rest.
    let passed = |asked: &mut Asked| -> Vec<bool> {
        let events = asked.admit_unprompted(raised());
        vec![
            events
                .iter()
                .any(|event| matches!(event, Event::Beep { .. })),
            events.iter().any(|event| {
                matches!(
                    event,
                    Event::ScriptAsking {
                        question: ScriptQuestion::Response { .. },
                        ..
                    }
                )
            }),
            events
                .iter()
                .any(|event| matches!(event, Event::AskingToRunScripts { .. })),
            events.iter().any(|event| {
                matches!(
                    event,
                    Event::ScriptAsking {
                        question: ScriptQuestion::Alert { .. },
                        ..
                    }
                )
            }),
        ]
    };
    let mut asked = Asked::default();
    assert_eq!(passed(&mut asked), [false, false, false, true], "off");
    let _ = asked.admit(
        &Command::Scripts(Scripting::Ask(Arc::new(Makes))),
        Vec::new(),
    );
    assert_eq!(passed(&mut asked), [false, false, true, true], "ask");
    let yes = Command::AnswerScripts {
        document: DOCUMENT,
        proceed: true,
    };
    let _ = asked.admit(&yes, Vec::new());
    assert_eq!(passed(&mut asked), [true; 4], "a yes");
    let _ = asked.admit(
        &Command::Scripts(Scripting::Run(Arc::new(Makes))),
        Vec::new(),
    );
    assert_eq!(passed(&mut asked), [true, true, false, true], "on");
}
