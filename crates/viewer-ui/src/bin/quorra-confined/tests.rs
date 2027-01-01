//! The window's tests: what its password, restart and question paths do without a window.
//!
//! Moved out of the dispatch file with `Host`'s methods (ADR 2352).

use std::path::PathBuf;
use std::time::Instant;

use viewer_confined::ConfinedError;
use viewer_core::{DocumentId, Event, Viewing, Zoom};
use winit::keyboard::{Key, NamedKey};

use super::Host;
use viewer_host::open_file::OpenFile;

/// `host` holding the document at `path`, as the worker was handed it.
fn holds(host: &mut Host, path: &std::path::Path) {
    host.file = OpenFile::at(path.to_owned(), None);
    let bytes = pdf_syntax::FileBytes::on_disk(path).expect("the fixture opens");
    host.file.handed_to_a_new_worker(bytes);
}

/// A host with no window, no surface and no worker: everything the password path touches
/// short of a pipe, which is exactly the part this file added.
fn a_host() -> Host {
    a_host_at("locked.pdf")
}

/// A host for `path` in `--cpu`'s shape: no instance thread, so no graphics driver is loaded.
///
/// **Every test host is made here or in [`launched`]**, and
/// [`no_test_host_loads_the_graphics_driver`] holds the file to it. A host without `--cpu` spawns
/// the thread that creates the instance, which loads the Vulkan loader and its driver; a test
/// ends long before that thread does, and the process's exit then runs the libraries' destructors
/// while the thread is still inside `dlopen` — a SIGSEGV on exit, or a hang on the loader's lock
/// (trap 338).
fn a_host_at(path: &str) -> Host {
    let mut host = Host::new(PathBuf::from(path), 0, true, false, Instant::now());
    // Somebody who has said where saves go, which a first save asks about.
    host.reader.look.save = viewer_host::saving::SaveTo::Beside;
    assert!(host.instancing.is_none(), "a test host loads no driver");
    host
}

/// A host launched with `words` after `--cpu`, as [`a_host_at`] is made and for its reason.
fn launched(words: &[String]) -> Result<Host, String> {
    let words = std::iter::once("--cpu".to_owned()).chain(words.iter().cloned());
    let arguments = crate::arguments::read(viewer_host::policy::Words::default(), words)?;
    let host = Host::launched_with(arguments, Instant::now());
    assert!(host.instancing.is_none(), "a test host loads no driver");
    Ok(host)
}

/// No test of this file makes a host that loads the graphics driver: the two helpers above are
/// the only places one is constructed (trap 338).
#[test]
fn no_test_host_loads_the_graphics_driver() {
    let source = include_str!("tests.rs");
    for constructor in [
        concat!("Host::", "new("),
        concat!("Host::", "launched_with("),
    ] {
        assert_eq!(
            source.matches(constructor).count(),
            1,
            "{constructor} is called only in a_host_at or launched"
        );
    }
}

/// §7.6.4.1's event puts the card up instead of ending the document.
///
/// The behaviour this replaces was a `stop`: before ADR 0718 the window declined every
/// encrypted document by name, so the discriminating assertion is `stopped.is_none()`.
#[test]
fn an_encrypted_document_is_prompted_for_not_refused() {
    let mut host = a_host();
    host.event(Event::PasswordRequired {
        document: DocumentId(0),
    });
    assert!(host.password.shown, "the card is up");
    assert!(host.stopped.is_none(), "the document was not given up on");
}

/// The attempts exhaust into a sentence and an open window — `viewer_host::password`'s rule
/// that no host may make `Ask::Exhausted` mean the window closes.
#[test]
fn exhausted_attempts_leave_the_window_open() {
    let mut host = a_host();
    for _ in 0..=viewer_host::password::ATTEMPTS {
        host.event(Event::PasswordRequired {
            document: DocumentId(0),
        });
        // A new `PasswordRequired` only ever follows an answered card (the retry's failed
        // open), so between events the card is answered — what was typed is not the point.
        if host.password.shown {
            let _ = host.password.take();
        }
    }
    assert!(!host.password.shown, "it stopped asking");
    assert!(host.stopped.is_none(), "and the window is still a window");
    assert!(
        host.heading.contains(viewer_host::password::EXHAUSTED),
        "the sentence is where a person will read it, was {:?}",
        host.heading
    );
}

/// A second `PasswordRequired` while the card is up leaves the card as it is, about its own file,
/// with what was typed into it and one attempt counted.
#[test]
fn a_second_password_request_leaves_the_card_that_is_up() {
    let mut host = a_host();
    for _ in 0..2 {
        host.event(Event::PasswordRequired {
            document: DocumentId(0),
        });
        host.password_key(&Key::Character("x"));
    }
    assert!(host.password.shown);
    assert_eq!(host.asking.attempts(), 1, "one prompt, one attempt");
}

/// Escape while the card is up declines the prompt; it is not [`Host::abort`].
///
/// The distinction is the whole reason `password_key` runs before the page keys: an Escape
/// that killed the worker would turn "I don't know the password" into "end the program's
/// document", two different facts about the reader.
#[test]
fn escape_declines_the_prompt_without_aborting() {
    let mut host = a_host();
    host.event(Event::PasswordRequired {
        document: DocumentId(0),
    });
    host.password_key(&Key::Named(NamedKey::Escape));
    assert!(!host.password.shown, "the card came down");
    assert!(host.stopped.is_none(), "nothing was aborted");
    assert!(
        host.heading.contains(viewer_host::password::CANCELLED),
        "the decline is said, was {:?}",
        host.heading
    );
}

/// A file that has gone away between the first open and the retry is a fact about this
/// machine: said in the heading, and the window survives it (trap 5, the flagship's rule).
#[test]
fn a_file_gone_before_the_retry_is_said_not_fatal() {
    let mut host = a_host_at("tests/does-not-exist-781.pdf");
    host.event(Event::PasswordRequired {
        document: DocumentId(0),
    });
    host.password_key(&Key::Character("x"));
    host.password_key(&Key::Named(NamedKey::Enter));
    assert!(!host.password.shown, "the card came down");
    assert!(host.stopped.is_none(), "the window is still a window");
    assert!(
        host.heading.contains("cannot reopen"),
        "the missing file is said, was {:?}",
        host.heading
    );
}

/// A worker that died leaves the window open with a restart owed, and the restart goes back
/// to the whole view the reader was looking at.
///
/// The behaviour this replaces is a `stop`: from ADR 0713 until ADR 0734 every death ended the
/// document, so the discriminating assertions are `stopped.is_none()` and the view. **The
/// magnification and the offset are in it since ADR 0737**, and they are what the assertion is
/// really about: until then a restart went back to the page and to the document's opening
/// view, which is the sentence this window used to print.
#[test]
fn a_dead_worker_leaves_a_restart_owed_at_the_readers_view() {
    let mut host = a_host();
    let was = Viewing {
        page: 4,
        layout: None,
        turned: None,
        zoom: Zoom::Scale(2.75),
        scroll: (13.0, 907.5),
    };
    host.event(Event::PageChanged {
        document: DocumentId(0),
        index: 4,
        label: None,
        of: 9,
        section: None,
    });
    host.resuming.showing(was);
    host.died(&ConfinedError::WorkerDied {
        detail: "killed by signal 6".to_owned(),
    });
    assert!(host.stopped.is_none(), "the document was not given up on");
    assert_eq!(
        host.resume.map(|reopen| reopen.view),
        Some(was),
        "the restart goes back to where the reader was, magnification and offset included"
    );
    assert!(
        host.heading.contains("restarting"),
        "and the window says so, was {:?}",
        host.heading
    );
}

/// A directory of its own for one test, holding the document and the file it names.
fn beside(test: &str) -> PathBuf {
    let directory =
        crate::scratch_dir::ScratchDir::until_the_test_ends(&format!("quorra-confined-{test}"));
    std::fs::write(directory.join("other.pdf"), b"%PDF-2.0\n").expect("the named file");
    directory
}

/// §12.6.4.3's question for a file beside the document, as the worker raises it.
fn needs_other() -> Event {
    Event::NeedsFile {
        document: DocumentId(0),
        purpose: viewer_core::Purpose::RemoteDocument,
        name: "other.pdf".to_owned(),
        beside: false,
        number: viewer_core::QuestionNumber::new(1),
    }
}

/// The *ask* level's question reaches this window as the toolkits' does: a link puts the card
/// up and Escape takes it down with nothing handed over (ADR 2040). Before it the window was
/// pinned to `refuse`, so the discriminating assertion is that the card was shown at all.
#[test]
fn a_link_at_ask_puts_the_question_and_escape_declines_it() {
    let mut host = a_host();
    host.event(Event::OpenUri {
        document: DocumentId(0),
        uri: "https://example.org/linked".to_owned(),
    });
    assert!(host.question.shown, "the question is up");
    host.press(&Key::Named(NamedKey::Escape));
    assert!(!host.question.shown, "the card came down");
    assert!(host.asked.is_none(), "and nothing is still asked");
    assert!(
        host.stopped.is_none(),
        "Escape on the card is not the abort"
    );
}

/// At `refuse` nothing is asked: the level is the reader's, and the card is the *ask* level's.
#[test]
fn a_link_at_refuse_is_not_asked() {
    let mut host = a_host();
    host.links = viewer_host::Links::Refuse;
    host.event(Event::OpenUri {
        document: DocumentId(0),
        uri: "https://example.org/linked".to_owned(),
    });
    assert!(!host.question.shown, "no question at refuse");
}

fn a_clip() -> Event {
    Event::Media {
        document: DocumentId(0),
        content_type: Some("audio/wav".to_owned()),
        media: viewer_core::Media::Embedded {
            name: "intro.wav".to_owned(),
            bytes: b"RIFF\x24\x00\x00\x00WAVE".to_vec(),
        },
        sound: None,
    }
}

/// The worker's clip reaches this window's own level, `ask` by default: the card goes up naming
/// the clip, and Escape takes it down with nothing handed over (ADR 3201).
#[test]
fn a_clip_at_the_default_is_asked_and_escape_declines_it() {
    let mut host = a_host();
    assert_eq!(host.media_files, viewer_host::MediaFiles::Ask);
    host.event(a_clip());
    assert!(host.question.shown, "the question is up");
    assert!(
        matches!(
            &host.asked,
            Some(super::asking::Asked::Media { handed, .. })
                if matches!(
                    handed.as_ref(),
                    viewer_host::Handed::Written { file_name, .. } if file_name == "clip.wav"
                )
        ),
        "the clip is what is asked about"
    );
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.asked.is_none(), "nothing is still asked");
    assert!(
        host.stopped.is_none(),
        "Escape on the card is not the abort"
    );
}

/// At `refuse` the clip is declined without a question (ADR 3201).
#[test]
fn a_clip_at_refuse_is_not_asked() {
    let mut host = a_host();
    host.media_files = viewer_host::MediaFiles::Refuse;
    host.event(a_clip());
    assert!(!host.question.shown, "no question at refuse");
    assert!(host.asked.is_none());
}

/// A file a document named is asked about, read on a `yes`, and becomes the window's document
/// when the worker says it opened — the title, the save and a resume all follow it.
#[test]
fn a_remote_file_answered_yes_becomes_the_windows_document() {
    let directory = beside("yes");
    let mut host = a_host();
    host.file = OpenFile::at(directory.join("document.pdf"), None);
    host.event(needs_other());
    assert!(host.question.shown, "the question is up");
    host.press(&Key::Named(NamedKey::Enter));
    assert!(!host.question.shown, "the card came down");
    assert_eq!(
        host.file.answered_about(),
        directory.join("other.pdf"),
        "the file was read and offered"
    );
    host.event(Event::Opened {
        document: DocumentId(0),
        pages: 1,
    });
    assert_eq!(host.file.path(), directory.join("other.pdf"));
    assert!(
        host.heading.starts_with("other.pdf"),
        "was {:?}",
        host.heading
    );
    std::fs::remove_dir_all(&directory).expect("the scratch directory goes");
}

/// An offer nothing took is spent once its command is answered: a later open of the window's
/// own document is not mistaken for it.
#[test]
fn an_offer_nothing_took_is_spent() {
    let directory = beside("spent");
    let mut host = a_host();
    host.file = OpenFile::at(directory.join("document.pdf"), None);
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    host.event(needs_other());
    assert_eq!(
        host.file.answered_about(),
        directory.join("other.pdf"),
        "read and offered at open, unasked"
    );
    host.the_answers(Vec::new(), None);
    host.event(Event::Opened {
        document: DocumentId(0),
        pages: 1,
    });
    assert_eq!(host.file.path(), directory.join("document.pdf"));
    std::fs::remove_dir_all(&directory).expect("the scratch directory goes");
}

/// A file a document named that asks for §7.6.4.1's password is the file the card is about,
/// and a cancelled prompt declines it rather than the window's own document.
#[test]
fn a_locked_remote_file_is_the_prompts_and_a_cancel_declines_it() {
    let directory = beside("locked");
    let mut host = a_host();
    host.file = OpenFile::at(directory.join("document.pdf"), None);
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    host.event(needs_other());
    host.event(Event::PasswordRequired {
        document: DocumentId(0),
    });
    assert!(host.password.shown, "the prompt is up");
    assert_eq!(host.file.prompted_for(), "other.pdf");
    host.password_key(&Key::Named(NamedKey::Escape));
    assert!(!host.file.prompts_for_an_offer(), "the hold was declined");
    assert_eq!(
        host.file.path(),
        directory.join("document.pdf"),
        "the window's own stays"
    );
    assert!(
        !host.heading.contains(viewer_host::password::CANCELLED),
        "the window's own document was not the one cancelled, was {:?}",
        host.heading
    );
    std::fs::remove_dir_all(&directory).expect("the scratch directory goes");
}

/// A card is about the file it was put for: where another file opens in this window under it, it
/// comes down and no key answers it, and what a file still to be processed asks stays up
/// (ADR 9837).
#[test]
fn a_card_goes_with_the_file_it_asks_about() {
    let opened = || Event::Opened {
        document: DocumentId(0),
        pages: 1,
    };
    let restricted = |operation| Event::Asking {
        document: DocumentId(0),
        operation,
        notes: Vec::new(),
        number: viewer_core::QuestionNumber::new(1),
    };
    let mut host = a_host();
    host.event(opened());
    host.event(Event::OpenUri {
        document: DocumentId(0),
        uri: "https://example.org/linked".to_owned(),
    });
    assert!(host.question.shown);
    host.event(opened());
    assert!(host.asked.is_none(), "the link was the first file's");
    assert!(!host.question.shown, "and its card is down");

    host.event(restricted(pdf_model::restriction::Operation::Process));
    host.event(opened());
    assert!(
        host.question.shown,
        "a file still to be processed is not the one that went"
    );
}

/// One question stands at a time: a second that arrives while one is up is declined, and the
/// first is still the one the card holds.
#[test]
fn a_second_question_is_declined_while_one_is_up() {
    let directory = beside("second");
    let mut host = a_host();
    host.file = OpenFile::at(directory.join("document.pdf"), None);
    host.event(Event::OpenUri {
        document: DocumentId(0),
        uri: "https://example.org/linked".to_owned(),
    });
    host.event(needs_other());
    assert!(
        matches!(host.asked, Some(super::asking::Asked::Link { .. })),
        "the link's question is still the one up"
    );
    std::fs::remove_dir_all(&directory).expect("the scratch directory goes");
}

/// **A document that meets each answer with its next question is asked about** (finding 3405-N02): the
/// fourth in a row waits behind the question whether the document may go on. After a yes it is put, after a
/// no it and those that follow are declined, until the person does something in the document.
#[test]
fn a_document_that_keeps_asking_is_asked_about() {
    use super::asking::Asked;
    let mut host = a_host();
    let link = || Event::OpenUri {
        document: DocumentId(0),
        uri: "https://example.org/linked".to_owned(),
    };
    let three = |host: &mut Host| {
        for _ in 0..3 {
            assert!(matches!(host.asked, Some(Asked::Link { .. })));
            host.press(&Key::Named(NamedKey::Escape));
            assert!(
                host.asked.is_none(),
                "answering one is no act in the document"
            );
            host.event(link());
        }
        assert!(matches!(host.asked, Some(Asked::GoOn { .. })));
        assert!(host.question.shown);
    };
    host.event(link());
    three(&mut host);
    host.press(&Key::Named(NamedKey::Enter));
    // The one that waited is up, and has its two more.
    three(&mut host);
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.asked.is_none() && !host.question.shown);
    host.event(link());
    assert!(host.asked.is_none(), "the document's questions are stopped");
    host.click(winit::event::ElementState::Pressed);
    host.event(link());
    assert!(matches!(host.asked, Some(Asked::Link { .. })));
}

/// **A password prompt is one of the questions a document puts in a row** (finding 3442-C06): the worker
/// meets each prompt that is cancelled with another locked file. The fourth waits behind the question whether
/// the document may go on; a no declines it and what follows, and the keys are the window's again.
#[test]
fn a_document_that_keeps_asking_for_passwords_is_asked_about() {
    use super::asking::Asked;
    let directory = beside("locked-in-a-row");
    let mut host = a_host();
    host.file = OpenFile::at(directory.join("document.pdf"), None);
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    let locked = |host: &mut Host| {
        host.event(needs_other());
        host.event(Event::PasswordRequired {
            document: DocumentId(0),
        });
    };
    for _ in 0..3 {
        locked(&mut host);
        assert!(host.password.shown);
        host.press(&Key::Named(NamedKey::Escape));
        assert!(!host.password.shown);
    }
    locked(&mut host);
    assert!(!host.password.shown, "the fourth waits");
    assert!(matches!(host.asked, Some(Asked::GoOn { .. })));
    // The one that waited is put on a yes.
    host.press(&Key::Named(NamedKey::Enter));
    assert!(host.password.shown && host.asked.is_none());
    for _ in 0..3 {
        host.press(&Key::Named(NamedKey::Escape));
        locked(&mut host);
    }
    assert!(matches!(host.asked, Some(Asked::GoOn { .. })));
    host.press(&Key::Named(NamedKey::Escape));
    assert!(host.asked.is_none() && !host.password.shown);
    locked(&mut host);
    assert!(
        host.asked.is_none() && !host.password.shown,
        "the document's questions are stopped"
    );
    std::fs::remove_dir_all(&directory).expect("the scratch directory goes");
}

/// §12.7.6.2's request as the worker raises it, to `url`.
fn submits_to(url: &str) -> Event {
    Event::Submit {
        document: DocumentId(0),
        submission: Box::new(pdf_model::submission::Submission {
            url: url.to_owned(),
            method: pdf_model::submission::Method::Post,
            format: pdf_model::submission::Format::Fdf,
            media_type: "application/vnd.fdf".to_owned(),
            body: b"%FDF-1.2\n".to_vec(),
            fields: 1,
            owed: Vec::new(),
        }),
    }
}

/// A listener on this machine that answers one request with §12.7.8.1's media type, and hands
/// back the request's first line — the transmission under test goes nowhere else.
fn one_answer() -> (String, std::thread::JoinHandle<String>) {
    use std::io::{BufRead as _, Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let served = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the window's request");
        let mut reading = std::io::BufReader::new(stream.try_clone().expect("a second handle"));
        let mut first = String::new();
        reading.read_line(&mut first).expect("the request line");
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            reading.read_line(&mut header).expect("a header");
            if header.trim().is_empty() {
                break;
            }
            if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().expect("a length");
            }
        }
        let mut body = vec![0; length];
        reading.read_exact(&mut body).expect("the body");
        let answer = b"%FDF-1.2\n";
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.fdf\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n",
            answer.len()
        )
        .expect("the answer's head");
        stream.write_all(answer).expect("the answer's body");
        first
    });
    (format!("http://127.0.0.1:{port}/submit"), served)
}

/// The answers that come back within ten seconds, collected as the loop collects them.
///
/// The test's listener is on the loopback, so the first thing back is the question about the
/// address (`doc/questions/A1755`): it goes on the card as `take_the_answers` puts it there, the
/// card names the class, and Enter agrees, as a person would.
fn answers_of(host: &mut Host) -> usize {
    let began = Instant::now();
    let mut arrived = 0usize;
    while host.submitter.interval().is_some() && began.elapsed().as_secs() < 10 {
        std::thread::sleep(viewer_host::submit::LOOK);
        for returned in host.submitter.collect() {
            if !matches!(
                returned.answer,
                Err(viewer_host::submit::TransmitError::Reserved { .. })
            ) {
                arrived = arrived.saturating_add(1);
                continue;
            }
            let viewer_host::submit::Reply::Ask(unreached) = returned.reply() else {
                panic!("a request to the loopback is asked about");
            };
            let words = unreached.question();
            assert!(
                words.reasons.contains("a loopback address"),
                "{}",
                words.reasons
            );
            host.put_the_question(super::asking::Asked::Reach { unreached }, &words);
            assert!(host.question.shown, "the address's question is up");
            host.press(&Key::Named(NamedKey::Enter));
        }
    }
    arrived
}

/// At the default level, `ask`, a form goes on the card, and Enter sends it from this side:
/// the listener reads a POST and the answer comes back to be handed to the worker (ADR 2076).
/// Before it the window was pinned to `refuse`, so the discriminating assertions are the card
/// and the request the listener read.
#[test]
fn a_form_at_ask_is_put_on_the_card_and_sent_on_a_yes() {
    let (url, served) = one_answer();
    let mut host = a_host();
    host.event(submits_to(&url));
    assert!(host.question.shown, "the question is up");
    assert!(
        host.submitter.interval().is_none(),
        "nothing is sent while it stands"
    );
    host.press(&Key::Named(NamedKey::Enter));
    assert!(!host.question.shown, "the card came down");
    assert!(host.submitter.interval().is_some(), "the request is out");
    assert_eq!(answers_of(&mut host), 1, "and its answer came back");
    let first = served.join().expect("the listener answered");
    assert!(first.starts_with("POST /submit "), "was {first:?}");
}

/// Escape on the card sends nothing.
#[test]
fn a_form_answered_no_is_not_sent() {
    let mut host = a_host();
    host.event(submits_to("http://127.0.0.1:9/submit"));
    assert!(host.question.shown, "the question is up");
    host.press(&Key::Named(NamedKey::Escape));
    assert!(!host.question.shown, "the card came down");
    assert!(host.submitter.interval().is_none(), "nothing went out");
}

/// At `refuse` nothing is asked and nothing is sent; at `send` nothing is asked and the
/// request goes out — the two levels that need no card, the first of them the control.
#[test]
fn a_form_at_refuse_is_not_sent_and_at_send_is_not_asked() {
    let mut host = a_host();
    host.submissions = viewer_host::Submissions::Refuse;
    host.event(submits_to("http://127.0.0.1:9/submit"));
    assert!(!host.question.shown, "no question at refuse");
    assert!(host.submitter.interval().is_none(), "and nothing sent");

    let (url, served) = one_answer();
    host.submissions = viewer_host::Submissions::Send;
    host.event(submits_to(&url));
    assert!(!host.question.shown, "no question at send");
    assert_eq!(answers_of(&mut host), 1, "sent, and answered");
    assert!(
        served
            .join()
            .expect("answered")
            .starts_with("POST /submit ")
    );
}

/// An import named by an absolute URI is asked at the submissions level and fetched on a
/// `yes`, as in the other three windows (ADRs 1527, 2076).
#[test]
fn an_import_named_by_a_uri_is_asked_and_fetched_on_a_yes() {
    let (url, served) = one_answer();
    let mut host = a_host();
    host.event(Event::NeedsFile {
        document: DocumentId(0),
        purpose: viewer_core::Purpose::ImportData,
        name: url.clone(),
        beside: false,
        number: viewer_core::QuestionNumber::new(1),
    });
    assert!(
        matches!(&host.asked, Some(super::asking::Asked::Fetch { url: asked, .. }) if *asked == url),
        "the fetch is the question up"
    );
    host.press(&Key::Named(NamedKey::Enter));
    assert_eq!(answers_of(&mut host), 1, "fetched, and answered");
    assert!(served.join().expect("answered").starts_with("GET /submit "));
}

/// A refusal that leaves the worker alive is not a death: nothing is restarted and the window
/// reports it, which is the old behaviour and must stay the old behaviour.
#[test]
fn a_refusal_the_worker_survived_is_not_restarted_from() {
    let mut host = a_host();
    host.died(&ConfinedError::Refused {
        detail: "a raster in a second pixel layout".to_owned(),
    });
    assert!(host.resume.is_none(), "nothing to start again");
    assert!(host.stopped.is_some(), "and it is reported");
}

/// The reader's own abort is never restarted from: a `Cancelled` viewer is one somebody
/// ended on purpose (ADR 0241), and a second worker would undo the key press.
#[test]
fn the_readers_abort_is_not_undone_by_a_restart() {
    let mut host = a_host();
    host.died(&ConfinedError::Cancelled);
    assert!(host.resume.is_none(), "Escape meant Escape");
    assert!(host.stopped.is_some());
}

/// A restart cannot fire once the window has stopped for another reason — the reader aborted
/// between the death and the loop's next turn, which is a race a deferred resume can lose.
#[test]
fn an_abort_between_the_death_and_the_restart_wins() {
    let mut host = a_host();
    host.died(&ConfinedError::WorkerDied {
        detail: "killed by signal 6".to_owned(),
    });
    let owed = host.resume.take().expect("a restart is owed");
    host.abort();
    host.reopen(owed);
    assert!(
        host.confined.is_none(),
        "no worker was started for a window the reader had ended"
    );
    assert!(
        host.stopped
            .as_deref()
            .is_some_and(|said| said.contains("aborted")),
        "and the abort is still what the window says, was {:?}",
        host.stopped
    );
}

/// ADR 10158: a save of the document the worker was handed is what the update appends, written after
/// a copy of that file; one said to follow another file, and one of a file changed since, are not
/// written.
#[test]
fn an_update_is_written_after_the_file_the_worker_was_handed() {
    let directory = beside("appended-event");
    let source = directory.join("form.pdf");
    let edited = directory.join("form.edited.pdf");
    std::fs::write(&source, b"%PDF-1.7 original").expect("write source fixture");
    let update = viewer_core::Appended::of(b"%PDF-1.7 original\nupdate".to_vec(), 17);
    let mut host = a_host();
    holds(&mut host, &source);

    for other in [&b"%PDF-1.7 ORIGINAL\nupdate"[..], b"%PDF-1.7\nupdate"] {
        let length = other.len() - b"\nupdate".len();
        let of_another = viewer_core::Appended::of(other.to_vec(), length);
        let said = host.write_appended(
            (DocumentId(0), viewer_core::SaveNumber::new(1)),
            &of_another,
        );
        assert!(said.contains("does not hold the bytes"), "{said}");
        assert!(!edited.exists());
    }

    host.event(Event::Appended {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        update: update.clone(),
    });
    assert_eq!(
        std::fs::read(&edited).expect("edited output"),
        b"%PDF-1.7 original\nupdate"
    );

    std::fs::write(&source, b"%PDF-1.7 original and more").expect("another program writes");
    let said = host.write_appended((DocumentId(0), viewer_core::SaveNumber::new(1)), &update);
    assert!(said.contains("changed on disk"), "{said}");
    assert!(!directory.join("form.edited (2).pdf").exists());
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// Review 2385's W01: an asked-for save whose bytes do not begin with the document's own is not
/// an update §7.5.6 describes, and is refused out loud.
#[test]
fn a_saved_document_that_does_not_append_to_the_file_is_refused() {
    let directory = beside("saved-event-not-appended");
    let source = directory.join("form.pdf");
    let original = b"%PDF-1.7 original";
    std::fs::write(&source, original).expect("write source fixture");

    let mut host = a_host();
    holds(&mut host, &source);
    let said = host.write_saved(
        (DocumentId(0), viewer_core::SaveNumber::new(1)),
        b"%PDF-1.7 a file of the worker's composition",
    );

    assert!(
        said.contains("prefix") && said.contains("nothing was written"),
        "{said}"
    );
    assert!(!directory.join("form.edited.pdf").exists());
    assert_eq!(std::fs::read(&source).expect("original remains"), original);
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// An asked-for save that appends to the document goes to `<stem>.edited.pdf` and leaves the
/// document's bytes alone.
#[test]
fn saved_bytes_go_to_edited_path_and_leave_ordinary_source_unchanged() {
    let directory = beside("saved-event-ordinary");
    let source = directory.join("form.pdf");
    let destination = directory.join("form.edited.pdf");
    let original = b"source-document-bytes";
    let saved = b"source-document-bytes\nappended-update";
    std::fs::write(&source, original).expect("write source fixture");

    let mut host = a_host();
    holds(&mut host, &source);
    host.event(Event::Saved {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        bytes: saved.to_vec(),
    });

    assert_eq!(std::fs::read(&destination).expect("edited output"), saved);
    assert_eq!(std::fs::read(&source).expect("original remains"), original);
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

#[test]
fn already_edited_input_gets_a_second_suffix_and_is_preserved() {
    let directory = beside("saved-event-already-edited");
    let source = directory.join("form.edited.pdf");
    let destination = directory.join("form.edited.edited.pdf");
    let original = b"already-edited-source";
    let saved = b"already-edited-source new-current-bytes";
    std::fs::write(&source, original).expect("write source fixture");

    let mut host = a_host();
    holds(&mut host, &source);
    host.event(Event::Saved {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        bytes: saved.to_vec(),
    });

    assert_eq!(
        std::fs::read(&destination).expect("second-suffix output"),
        saved
    );
    assert_eq!(std::fs::read(&source).expect("source remains"), original);
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

#[test]
fn saved_event_with_directory_at_destination_does_not_damage_source() {
    let directory = beside("saved-event-write-failure");
    let source = directory.join("form.pdf");
    let destination = directory.join("form.edited.pdf");
    let original = b"source-survives-failed-write";
    std::fs::write(&source, original).expect("write source fixture");
    std::fs::create_dir(&destination).expect("make destination unwritable as a file");
    let sentinel = destination.join("existing-content");
    std::fs::write(&sentinel, b"preserve-me").expect("write directory sentinel");

    let mut host = a_host();
    holds(&mut host, &source);
    host.event(Event::Saved {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        bytes: b"source-survives-failed-write and an update".to_vec(),
    });

    // write_saved reports the write error to stderr. This in-process test verifies the observable
    // filesystem result; asserting the diagnostic requires a subprocess/stderr-capture harness.
    assert!(
        destination.is_dir(),
        "the conflicting directory remains intact"
    );
    assert_eq!(std::fs::read(&source).expect("source remains"), original);
    assert_eq!(
        std::fs::read(&sentinel).expect("directory contents remain"),
        b"preserve-me"
    );
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// ADR 1190's rule — a host owes the control for an operation exactly when it can perform it —
/// applied to a window that fills, commits and saves forms: the reader's levels reach the worker
/// as `Command::Restrict` before its document, `Off` where none was typed (ADR 3042).
#[test]
fn the_worker_is_told_the_readers_restrictions() {
    let mut host = a_host();
    let viewer_core::Command::Restrict(viewer_core::RestrictionScope::Window(policy)) =
        host.restrict()
    else {
        panic!("the window's restrictions cross as Command::Restrict");
    };
    assert_eq!(
        policy,
        viewer_core::RestrictionPolicy::default(),
        "the reader-favouring default, `off`"
    );
    let asked = viewer_core::RestrictionPolicy::default().with(
        pdf_model::restriction::Operation::FillInForm,
        viewer_core::RestrictionLevel::Ask,
    );
    host.restrictions = asked;
    let viewer_core::Command::Restrict(viewer_core::RestrictionScope::Window(policy)) =
        host.restrict()
    else {
        panic!("the window's restrictions cross as Command::Restrict");
    };
    assert_eq!(policy, asked, "the level the reader typed");
    assert!(
        crate::arguments::CARRIED.contains(&viewer_host::RESTRICTIONS)
            && crate::arguments::CARRIED.contains(&viewer_host::IGNORE_RESTRICTIONS),
        "the command line takes the two words rather than refusing them"
    );
}

/// `--media-files=`, which the usage line names, is taken at each of its four levels and is the
/// level of the window launched with it; `refuse` declines a clip unasked and `ask` puts it on the
/// card (ADRs 3201, 7221).
#[test]
fn a_launch_takes_each_media_level_and_obeys_it() {
    for level in viewer_host::MediaFiles::ALL {
        let words = [
            format!("{}{}", viewer_host::MEDIA_FILES, level.as_str()),
            "document.pdf".to_owned(),
        ];
        let mut host =
            launched(&words).unwrap_or_else(|refused| panic!("{level:?} refused: {refused}"));
        assert_eq!(host.media_files, level);
        // `warn` and `open` hand the clip to this machine's player, which a test does not start;
        // the two levels that hand nothing over are the ones whose obeying is seen here.
        match level {
            viewer_host::MediaFiles::Refuse => {
                host.event(a_clip());
                assert!(!host.question.shown, "refuse asks nothing");
            }
            viewer_host::MediaFiles::Ask => {
                host.event(a_clip());
                assert!(host.question.shown, "ask puts the clip on the card");
            }
            viewer_host::MediaFiles::Warn | viewer_host::MediaFiles::Open => {}
        }
    }
}

/// Every act word this window carries is taken at a level rather than refused, and a word for an
/// act it does not perform is refused by name rather than taken and not obeyed.
#[test]
fn every_carried_act_word_is_taken_and_the_rest_refused() {
    for word in crate::arguments::CARRIED {
        if word == viewer_host::RESTRICTIONS || word == viewer_host::IGNORE_RESTRICTIONS {
            continue;
        }
        let typed = [format!("{word}ask"), "document.pdf".to_owned()];
        assert!(
            crate::arguments::read(viewer_host::policy::Words::default(), typed.into_iter())
                .is_ok(),
            "{word} is carried"
        );
    }
    let typed = [
        format!("{}ask", viewer_host::EMBEDDED_DOCUMENTS),
        "document.pdf".to_owned(),
    ];
    assert!(
        crate::arguments::read(viewer_host::policy::Words::default(), typed.into_iter())
            .is_err_and(|refused| refused.contains("embedded document is refused at every level"))
    );
}

/// A word that begins as an option and is none is said to be one this program has not, as every other
/// window says it, and never taken for the document's name.
#[test]
fn an_unknown_option_is_no_file() {
    let typed = ["--continous", "document.pdf"].map(str::to_owned);
    let refused = crate::arguments::read(viewer_host::policy::Words::default(), typed.into_iter());
    assert!(refused.is_err_and(|said| said == "--continous is not an option this program has"));
}

/// The person's file of settings is under this window's command line, on the side that has the
/// filesystem: its size, its arrangement and its levels are the window's, a word typed is nearer,
/// and a script's level kept from another window changes nothing here (ADRs 1616, 11240).
#[test]
fn the_kept_settings_are_under_the_command_line() {
    use viewer_host::kept_settings::AtLaunch;
    let file = crate::scratch_dir::ScratchFile::holding(
        "quorra-confined-settings",
        "it.txt",
        "window-size = 900x700\npage-layout = continuous\nlinks = open\nscripts = on\n\
         restrictions.copy = ask\n",
    );
    let start = AtLaunch::of(file.to_path_buf(), viewer_ui::window_size::DELIVERED);
    let words = ["--page-layout=two-pages", "document.pdf"].map(str::to_owned);
    let read = crate::arguments::read(start.words(), words.into_iter()).expect("read");
    assert_eq!(read.reader.look.window_size, Some((900, 700)));
    assert_eq!(
        read.reader.look.layout,
        Some(pdf_model::viewer_preferences::PageLayout::TwoPageLeft)
    );
    assert_eq!(read.links, viewer_host::Links::Open);
    assert_eq!(read.reader.scripts, viewer_host::Scripts::Off);
    assert_eq!(
        read.restrictions
            .level(pdf_model::restriction::Operation::Extract),
        viewer_core::RestrictionLevel::Ask
    );
}

/// A restriction at `ask` is put on the window's card, and Enter answers it (ADR 3042).
#[test]
fn a_restriction_at_ask_is_put_on_the_card() {
    let mut host = a_host();
    host.event(Event::Asking {
        document: DocumentId(0),
        operation: pdf_model::restriction::Operation::FillInForm,
        notes: vec!["the document asks that its form not be filled in".to_owned()],
        number: viewer_core::QuestionNumber::new(1),
    });
    assert!(host.question.shown, "the question is up");
    assert!(matches!(
        host.asked,
        Some(crate::asking::Asked::Restricted { .. })
    ));
    host.press(&Key::Named(NamedKey::Enter));
    assert!(!host.question.shown, "the card came down");
    assert!(host.asked.is_none(), "and nothing is still asked");
}

/// The whole copy offered for a save the file cannot take is put on the card: Escape writes
/// asks for nothing, and what Enter asks for is written beside the original under a name of its own
/// (ADR 10331).
#[test]
fn the_offer_of_a_copy_is_put_on_the_card_and_a_yes_writes_it() {
    let directory = beside("fresh-copy");
    let source = directory.join("form.pdf");
    let copy = directory.join("form.fresh-copy.pdf");
    std::fs::write(&source, b"%PDF-1.7 original").expect("write source fixture");
    let mut host = a_host();
    holds(&mut host, &source);
    let written = || Event::FreshCopy {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        bytes: b"%PDF-1.7 the copy".to_vec(),
    };
    for (key, expected) in [(NamedKey::Escape, false), (NamedKey::Enter, true)] {
        host.event(Event::FreshCopyOffered {
            document: DocumentId(0),
            refusal: "this file cannot take an update".to_owned(),
            carried: None,
        });
        assert!(host.question.shown, "the offer is on the card");
        // What the answer sends is held, where it can be looked at.
        host.answering = true;
        host.question_key(&Key::Named(key));
        host.answering = false;
        assert!(!host.question.shown, "the card came down");
        let asked = host.held.iter().any(|held| {
            matches!(
                held,
                crate::exchange::Held::Command {
                    command: viewer_core::Command::SaveFreshCopy { .. },
                    ..
                }
            )
        });
        assert_eq!(asked, expected, "{key:?}");
    }
    host.event(written());
    assert_eq!(
        std::fs::read(&copy).expect("the copy"),
        b"%PDF-1.7 the copy"
    );
    assert_eq!(
        std::fs::read(&source).expect("the original"),
        b"%PDF-1.7 original"
    );
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// The worker's words reach the reader's terminal escaped and bounded, whichever event carries
/// them (review 2466 B03; review 2385 W02, ADR 4040).
///
/// A compromised worker chooses an event's strings whole, and an honest one passes on a note the
/// document wrote; either can carry an escape sequence (OSC 52 writes the clipboard, OSC 0 the
/// title) or a bidirectional override. So no line this file's event arms print leaves unescaped:
/// each goes through [`crate::events::said_of_the_worker`] or [`viewer_host::terminal::line`], and
/// `viewer-host`'s `tests/every_line_is_escaped.rs` holds that the source has no other way out.
#[test]
fn the_workers_words_reach_the_terminal_escaped() {
    use viewer_host::untrusted::{SENTENCE_BYTES, escaped};

    let hostile = "\u{1b}]52;c;aGk=\u{7}\u{202e}x";
    for line in [
        format!("note: {hostile}; this window offers no copy"),
        format!("refused by the document's restrictions: {hostile}"),
        format!("page 2: {hostile}"),
        format!("{hostile}{}", "x".repeat(2 * SENTENCE_BYTES)),
    ] {
        let printed = crate::events::said_of_the_worker(&line);
        assert!(
            !printed.chars().any(escaped),
            "{printed:?} keeps a character the terminal acts on"
        );
        assert!(printed.len() <= SENTENCE_BYTES, "{} bytes", printed.len());
    }
}

/// ADR 4554: the password the card opened the window's file with is lent to that file's
/// conversion, and to no other file the window comes to hold.
#[test]
fn the_card_s_password_is_lent_to_the_conversion_of_the_file_it_opened() {
    let directory = beside("archive-password");
    let source = directory.join("locked.pdf");
    std::fs::write(&source, b"%PDF-2.0\n").expect("the file");
    let mut host = a_host();
    host.file = OpenFile::at(source, None);
    assert!(host.file.password().is_none(), "nothing was typed yet");
    host.event(Event::PasswordRequired {
        document: DocumentId(0),
    });
    for typed in ["k", "e", "s"] {
        host.password_key(&Key::Character(typed));
    }
    host.password_key(&Key::Named(NamedKey::Enter));
    assert!(!host.password.shown, "the card was answered");
    host.event(Event::Opened {
        document: DocumentId(0),
        pages: 1,
    });
    let lent = host.file.password().expect("the password is lent");
    assert_eq!(lent.reveal(), "kes");
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    std::fs::write(directory.join("other.pdf"), b"%PDF-2.0\n").expect("the other file");
    host.event(needs_other());
    host.event(Event::Opened {
        document: DocumentId(0),
        pages: 1,
    });
    assert!(
        host.file.password().is_none(),
        "a password is never lent for a file it did not open"
    );
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// A file dropped on this window is refused by name, because it holds one document, and a drop
/// that names no file by an absolute path is refused with ADR 4149's own sentence (ADR 9175).
#[test]
fn a_dropped_file_is_refused_by_name() {
    let dropped = crate::arguments::dropped(std::path::Path::new("/tmp/another.pdf"));
    assert!(
        dropped.starts_with("/tmp/another.pdf was dropped")
            && dropped.contains("this window holds one document and opens none beside it"),
        "{dropped}"
    );
    let relative = crate::arguments::dropped(std::path::Path::new("another.pdf"));
    assert!(
        relative.contains("names no file by an absolute path"),
        "{relative}"
    );
}

/// Review 2394's U08: the keys are the shared table's, so Shift and an arrow retrace the history
/// here as in the other windows (ADR 2805), and an arrow alone still turns the page.
#[test]
fn shift_and_an_arrow_retrace_as_the_shared_table_says() {
    use viewer_core::{Command, PageTarget, Retrace};
    use viewer_host::Meaning;
    let mut host = a_host();
    let left = Key::Named(NamedKey::ArrowLeft);
    assert!(matches!(
        host.meaning(&left),
        Some(Meaning::Send(Command::GoTo(PageTarget::Previous)))
    ));
    host.modifiers = winit::keyboard::ModifiersState::SHIFT;
    assert!(matches!(
        host.meaning(&left),
        Some(Meaning::Send(Command::History(Retrace::Back)))
    ));
    assert!(matches!(
        host.meaning(&Key::Named(NamedKey::ArrowRight)),
        Some(Meaning::Send(Command::History(Retrace::Forward)))
    ));
}

/// Review 2394's U08: Control and the wheel zoom about the pointer, a notch a step, and a part of
/// a notch is carried until it completes one; without Control a notch scrolls the shared row's
/// distance.
#[test]
fn control_and_the_wheel_zoom_and_a_notch_scrolls_the_shared_distance() {
    use viewer_core::Command;
    use winit::event::MouseScrollDelta;
    let mut host = a_host();
    host.cursor = (120.0, 80.0);
    let scrolled = host.wheel_commands(MouseScrollDelta::LineDelta(0.0, -1.0));
    let [Command::Scroll { dx, dy }] = scrolled.as_slice() else {
        panic!("one scroll, was {scrolled:?}");
    };
    assert!(dx.abs() < f32::EPSILON);
    assert!(
        (dy - viewer_host::SCROLL_NOTCH).abs() < f32::EPSILON,
        "{dy}"
    );

    host.modifiers = winit::keyboard::ModifiersState::CONTROL;
    let zoomed = host.wheel_commands(MouseScrollDelta::LineDelta(0.0, 1.0));
    let [
        Command::Zoom {
            zoom: Zoom::In,
            at: Some(at),
        },
    ] = zoomed.as_slice()
    else {
        panic!("one step in, was {zoomed:?}");
    };
    assert_eq!(*at, (120.0, 80.0));
    assert!(
        host.wheel_commands(MouseScrollDelta::LineDelta(0.0, -0.5))
            .is_empty()
    );
    assert!(matches!(
        host.wheel_commands(MouseScrollDelta::LineDelta(0.0, -0.5))
            .as_slice(),
        [Command::Zoom {
            zoom: Zoom::Out,
            ..
        }]
    ));
}

/// **The title names the wait for a signed document's report** (ADR 10232), from the sentence that
/// nothing is known yet to the first sentence of the report; a page's own sentences end no wait.
#[test]
fn the_title_names_signatures_still_being_checked() {
    use viewer_host::status::CHECKING_SIGNATURES;
    let mut host = a_host();
    let mut heard = |page, note: &str| {
        host.event(Event::Reported {
            document: DocumentId(0),
            page,
            notes: vec![note.to_owned()],
        });
        host.title().contains(CHECKING_SIGNATURES)
    };
    assert!(!heard(Some(0), "a mark was not drawn"));
    assert!(heard(None, viewer_core::SIGNATURES_BEING_CHECKED));
    assert!(heard(Some(0), "a mark was not drawn"));
    assert!(!heard(None, "that signature verifies under its key"));
}

/// Review 2394's U09: an edit no save has written marks the title, and a close while it is on is
/// said; a save that took the mark off leaves both as they were.
#[test]
fn an_unsaved_edit_marks_the_title_and_is_said_at_the_close() {
    let mut host = a_host();
    assert!(host.closing_said().is_none());
    host.event(Event::Dirty {
        document: DocumentId(0),
        dirty: true,
    });
    assert!(host.title().starts_with("• "), "{}", host.title());
    assert!(
        host.closing_said()
            .is_some_and(|said| said.contains("unsaved changes"))
    );
    host.event(Event::Dirty {
        document: DocumentId(0),
        dirty: false,
    });
    assert!(!host.title().starts_with("• "), "{}", host.title());
    assert!(host.closing_said().is_none());
}

/// **A close says what is lost though the worker calls the document clean** (ADR 11196): the letter
/// typed went through this window, which counts it itself.
#[test]
fn a_worker_that_denies_an_edit_does_not_silence_the_close() {
    let mut host = a_host();
    host.kept
        .sending(&[viewer_core::Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("a"),
            value: pdf_model::view::Entered::Text("1".to_owned()),
        })]);
    let clean = Event::Dirty {
        document: DocumentId(0),
        dirty: false,
    };
    let _ = host.kept.answered(std::slice::from_ref(&clean), None);
    host.event(clean);
    assert!(host.closing_said().is_some());
}

/// **A linked file that fails to open does not end the window, and one that opens is the file its
/// saves are checked against** (review 3174's H03, review 3170's C16, ADR 9567): name, path and
/// bytes change together, when the worker says the file opened.
#[test]
fn a_linked_file_is_the_windows_only_once_it_has_opened() {
    let directory = beside("linked-identity");
    let own = directory.join("document.pdf");
    let linked = directory.join("other.pdf");
    std::fs::write(&own, b"%PDF-1.7 own").expect("the window's file");
    std::fs::write(&linked, b"%PDF-1.7 linked").expect("the linked file");
    let mut host = a_host();
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    holds(&mut host, &own);
    let opened = || Event::Opened {
        document: DocumentId(0),
        pages: 1,
    };
    host.event(Event::OpenFailed {
        document: DocumentId(0),
        reason: "no page".to_owned(),
    });
    assert!(
        host.stopped.is_some(),
        "the first open that fails is the end"
    );
    host.stopped = None;
    host.the_answers(vec![opened()], None);

    host.event(needs_other());
    host.the_answers(
        vec![Event::OpenFailed {
            document: DocumentId(0),
            reason: "no page".to_owned(),
        }],
        None,
    );
    assert_eq!(host.stopped, None, "the window's own document goes on");
    assert_eq!(host.file.path(), own);

    host.event(needs_other());
    host.the_answers(vec![opened()], None);
    assert_eq!(host.file.path(), linked);
    host.event(Event::Saved {
        document: DocumentId(0),
        save: viewer_core::SaveNumber::new(1),
        bytes: b"%PDF-1.7 linked and an update".to_vec(),
    });
    assert_eq!(
        std::fs::read(directory.join("other.edited.pdf")).expect("written beside the linked file"),
        b"%PDF-1.7 linked and an update"
    );
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// **What an event asks for is sent once every event beside it is read** (ADR 9567): a link's file
/// supplied in the middle of a batch is not what the rest of that batch is about.
#[test]
fn a_file_supplied_by_an_event_is_not_what_the_next_event_is_about() {
    let directory = beside("mid-batch");
    let own = directory.join("document.pdf");
    let mut host = a_host();
    host.remote_documents = viewer_host::RemoteDocuments::Open;
    host.file = OpenFile::at(own.clone(), None);
    host.the_answers(
        vec![
            needs_other(),
            Event::Opened {
                document: DocumentId(0),
                pages: 1,
            },
        ],
        None,
    );
    assert_eq!(host.file.path(), own);
    host.release_held();
    host.the_answers(
        vec![Event::Opened {
            document: DocumentId(0),
            pages: 1,
        }],
        None,
    );
    assert_eq!(host.file.path(), directory.join("other.pdf"));
    std::fs::remove_dir_all(&directory).expect("remove temporary directory");
}

/// **Work no command of this window's made goes with its worker** — a script's, say — and is said to
/// be gone and not marked as held (review 3170's C06, ADRs 9568, 9821): the title loses its mark and
/// says the loss, and the close claims nothing.
#[test]
fn a_worker_that_dies_over_unsaved_work_is_said_to_have_lost_it() {
    let mut host = a_host();
    host.event(Event::Dirty {
        document: DocumentId(0),
        dirty: true,
    });
    host.died(&ConfinedError::WorkerDied {
        detail: "killed".to_owned(),
    });
    assert!(!host.title().starts_with(viewer_host::unsaved::MARK));
    assert!(
        host.title().contains(viewer_host::unsaved::LOST),
        "{}",
        host.title()
    );
    assert!(host.closing_said().is_none());
}
