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

/// The same over a whole [`crate::Confined`] and each way a command is sent: a program that writes
/// this build's greeting and then, whatever it is sent, text for the clipboard.
///
/// In a child, because the worker program is named in the process's environment.
#[cfg(unix)]
#[test]
fn a_worker_that_answers_with_what_nobody_asked_is_not_believed() {
    use std::os::unix::fs::PermissionsExt as _;

    if std::env::var_os(CHILD).is_some() {
        let mut confined = crate::Confined::start().expect("the greeting is this build's");
        let one = confined.handle(&Command::Undo).expect("an answer");
        assert!(split(one).0.is_empty());
        let several = confined
            .handle_all(&[Command::Undo, Command::Copy, Command::Redo])
            .expect("three answers");
        assert_eq!(text(&split(several).0), text(&[copied("pay here")]));
        let unprompted = confined.anticipate().expect("an answer");
        assert!(split(unprompted).0.is_empty());
        return;
    }
    let folder = std::env::temp_dir().join(format!("asked-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let confinement = pdf_sandbox::lockdown::Confinement {
        landlock: pdf_sandbox::lockdown::LandlockLevel::Unavailable,
        address_space_limit: 0,
        system_calls: pdf_sandbox::lockdown::SystemCalls::Unfiltered,
    };
    let mut says =
        confined_transport::greeting::encode(&crate::protocol::IDENTITY, confinement).to_vec();
    let payload = crate::protocol::encode_events(&[copied("pay here")]).expect("encodes");
    for _ in 0..5 {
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
        .args([
            "--exact",
            "asked::tests::a_worker_that_answers_with_what_nobody_asked_is_not_believed",
        ])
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
