//! A signer's revocation status fetched through the host's port from a location its certificate
//! names, and handed to the document's validation (ADRs 4197, 4202).
//!
//! The server is a `std::net::TcpListener` bound to `127.0.0.1:0` and read by hand, as
//! `fetch_import.rs`'s is, so nothing reaches the network; a revocation fetch itself refuses the
//! loopback (`doc/questions/A1755`), so the listener answers only the fetch a test makes with the
//! loopback agreed to. The document, its root and the CRL the
//! root issued are `viewer-core`'s `fixtures/fetched_revocation/`, made by its `generate.sh`.

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::time::Duration;

use viewer_core::{Answer, Command, DocumentId, Query};
use viewer_host::remembered::Remember;
use viewer_host::submit::reach::Reach;
use viewer_host::submit::{Asked, Reply, Response, Returned, Submitter};
use viewer_seat::Seat;

const SIGNED: &[u8] =
    include_bytes!("../../viewer-core/tests/fixtures/fetched_revocation/signed.pdf");
const ROOT: &[u8] = include_bytes!("../../viewer-core/tests/fixtures/fetched_revocation/root.der");
const CRL: &[u8] = include_bytes!("../../viewer-core/tests/fixtures/fetched_revocation/crl.der");
const HOST_TIME: &str =
    include_str!("../../viewer-core/tests/fixtures/fetched_revocation/host-time-unix.txt");
const DOCUMENT: DocumentId = DocumentId(4);

/// A bound on a failure only: the wait ends at the submitter's wake.
const ANSWERED_WITHIN: Duration = Duration::from_mins(1);

/// A listener that answers one request with `status` and `body`, and hands back the request line.
fn serve_once(status: &'static str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("one connection arrives");
        let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("a request line");
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).expect("a header line");
            if header.trim_end().is_empty() {
                break;
            }
        }
        let mut stream = stream;
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/pkix-crl\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(&body);
        line.trim_end().to_owned()
    });
    (format!("http://127.0.0.1:{port}"), server)
}

/// One revocation fetch on the submitter's thread, waited for at its wake.
fn fetched(url: &str) -> Returned {
    let mut submitter = Submitter::new();
    let (wake, woken) = std::sync::mpsc::channel();
    submitter
        .fetch_revocation(
            DOCUMENT,
            url.to_owned(),
            None,
            Some(Box::new(move || {
                let _ = wake.send(());
            })),
        )
        .expect("a thread to fetch on");
    woken
        .recv_timeout(ANSWERED_WITHIN)
        .expect("the loopback answers and the fetch wakes the window");
    let [returned] = <[_; 1]>::try_from(submitter.collect()).expect("one answer");
    returned
}

/// The fixture open, its root named as the anchor at the fixture's instant.
fn viewer() -> Seat {
    let at = HOST_TIME.trim().parse::<i64>().expect("a Unix instant");
    let mut viewer = Seat::here(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: SIGNED.to_vec().into(),
            password: None,
            fragment: None,
        })
        .into_iter()
        .for_each(drop);
    viewer
        .handle(Command::Trust(viewer_core::TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                vec![("fetched-revocation-root.der".to_owned(), ROOT.to_vec())],
                "offline fetched-revocation fixture".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(at),
            ),
            acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            lists: pdf_signature::trusted_list::Lists::none(),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        }))
        .into_iter()
        .for_each(drop);
    viewer
}

/// A 2xx body is handed on as the document's material, and the sentence says so.
///
/// The answer is built as the fetch returns it: a location a certificate names is never fetched
/// from this machine (`doc/questions/A1755`), so no listener a test can open is one a revocation
/// fetch reaches, and the fetch itself is `viewer_host::submit::fetch`'s, which `submit.rs` and
/// `fetch_import.rs` exercise against one.
#[test]
fn a_crl_answer_is_handed_to_the_document_that_asked() {
    let url = "http://crl.example.test/root.crl".to_owned();
    let returned = answered(&url, 200, CRL.to_vec());
    assert_eq!(returned.asked, Asked::Revocation);
    let Some(Command::RevocationMaterial {
        document,
        url: handed,
        material,
    }) = returned.follow_up()
    else {
        panic!("a 2xx is handed to the document's validation");
    };
    assert_eq!(document, DOCUMENT);
    assert_eq!(handed, url);
    assert_eq!(material, CRL);
    let Reply::Say(said) = returned.reply() else {
        panic!("a revocation answer is said");
    };
    assert!(
        said.to_string()
            .contains("handed to the document's validation"),
        "{said}"
    );
}

/// A server that answers 404 hands nothing on.
#[test]
fn a_refusal_hands_nothing_on() {
    let returned = answered("http://crl.example.test/root.crl", 404, Vec::new());
    assert!(
        returned.follow_up().is_none(),
        "a 404 is said, and nothing is read from it"
    );
}

/// A location on this machine is refused by name, at the fetch, whatever the level was, and is
/// never asked about (`doc/questions/A1755`): nothing reaches the listener, nothing is handed on,
/// and the sentence names the address's class.
#[test]
fn a_location_on_this_machine_is_refused_by_name() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the loopback takes a listener");
    let port = listener.local_addr().expect("a bound port").port();
    let returned = fetched(&format!("http://127.0.0.1:{port}/root.crl"));
    listener
        .set_nonblocking(true)
        .expect("the listener is polled");
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "nothing was sent to the loopback"
    );
    assert!(returned.follow_up().is_none());
    let Reply::Say(said) = returned.reply() else {
        panic!("a refused location is said, never asked about");
    };
    let said = said.to_string();
    assert!(
        said.contains("refused") && said.contains("a loopback address"),
        "{said}"
    );
}

/// What a fetch from `url` returns when the server answered `status` with `body`.
fn answered(url: &str, status: u16, body: Vec<u8>) -> Returned {
    Returned {
        document: DOCUMENT,
        asked: Asked::Revocation,
        url: url.to_owned(),
        warned: None,
        answer: Ok(Response {
            status,
            media_type: Some("application/pkix-crl".to_owned()),
            location: None,
            body,
        }),
        asker_left: false,
    }
}

/// The whole route: the document's locations asked, the CRL fetched from a server, and the answer
/// handed back under the location the certificate named, after which nothing is wanted.
///
/// The certificate names `crl.example.test`, which the loopback cannot be, so the server's answer
/// is handed back as a `Returned` from that location — the shape a window's submitter gives it.
#[test]
fn a_fetched_crl_leaves_nothing_wanted() {
    let mut viewer = viewer();
    let locations = viewer_host::revocation_fetch::revocation_locations(&viewer)
        .expect("a viewer in this process knows");
    let named = locations
        .urls
        .iter()
        .find(|url| url.starts_with("http://crl."))
        .expect("the distribution point")
        .clone();
    let (base, server) = serve_once("200 OK", CRL.to_vec());
    // The test's listener stands in for the authority's server, agreed to as a person agrees to
    // a reserved address; the hand-back is what is under test.
    let loopback = Reach::Agreed(vec![std::net::Ipv4Addr::LOCALHOST.into()]);
    let answer = viewer_host::submit::fetch(&format!("{base}/root.crl"), &loopback);
    server.join().expect("the server ran");
    let returned = Returned {
        document: DOCUMENT,
        asked: Asked::Revocation,
        url: named,
        warned: None,
        answer,
        asker_left: false,
    };
    let command = returned.follow_up().expect("a 2xx is handed on");
    viewer.handle(command).into_iter().for_each(drop);
    assert!(
        matches!(viewer.query(Query::RevocationLocations), Answer::RevocationLocations(wanted) if wanted.is_empty()),
        "the root's CRL answers the signer's status"
    );
}

/// The sentences that stand for the document, front first.
fn standing(messages: &viewer_host::message_line::Messages) -> Vec<(String, Vec<&'static str>)> {
    messages
        .all(DOCUMENT)
        .into_iter()
        .map(|message| {
            (
                message.saying.sentence.clone(),
                message.acts().map(|act| act.label).collect(),
            )
        })
        .collect()
}

/// The line on a signature offers to ask the issuer where that is open, and is said anew once the
/// issuer answered: a line said once would keep saying that nobody was asked (ADR 11487).
#[test]
fn the_line_asks_the_issuer_and_says_what_it_answered() {
    let mut viewer = viewer();
    viewer.handle(Command::Report).into_iter().for_each(drop);
    let mut messages = viewer_host::message_line::Messages::default();
    let changes = viewer_host::signed_changes::SignedChanges::default();
    messages.page_seen(DOCUMENT);
    viewer_host::issuers::signatures_anew(&mut messages, &changes, &viewer, DOCUMENT, "letter.pdf");
    let before = standing(&messages);
    assert!(
        before
            .iter()
            .any(|(_, acts)| acts.first() == Some(&"Ask Now")),
        "{before:?}"
    );

    let silent = Returned {
        answer: Err(viewer_host::submit::TransmitError::Scheme(String::new())),
        ..answered("http://crl.example.test/root.crl", 200, Vec::new())
    };
    let mut issuers = viewer_host::issuers::Issuers::default();
    issuers.begun(DOCUMENT, 1);
    let reached = issuers.heard(&silent).expect("the only request ended");
    viewer_host::issuers::say(
        &mut messages,
        &changes,
        &viewer,
        DOCUMENT,
        "letter.pdf",
        reached,
    );
    let unreached = standing(&messages);
    assert!(
        unreached.iter().any(|(sentence, acts)| {
            sentence == "The issuer could not be reached." && acts.first() == Some(&"Try Again")
        }),
        "{unreached:?}"
    );

    let locations = viewer_host::revocation_fetch::revocation_locations(&viewer)
        .expect("a viewer in this process knows");
    let named = locations
        .urls
        .iter()
        .find(|url| url.starts_with("http://crl."))
        .expect("the distribution point");
    let returned = answered(named, 200, CRL.to_vec());
    issuers.begun(DOCUMENT, 1);
    let reached = issuers.heard(&returned).expect("the only request ended");
    viewer
        .handle(returned.follow_up().expect("a 2xx is handed on"))
        .into_iter()
        .for_each(drop);
    viewer_host::issuers::say(
        &mut messages,
        &changes,
        &viewer,
        DOCUMENT,
        "letter.pdf",
        reached,
    );
    let after = standing(&messages);
    assert!(
        after.iter().any(|(sentence, acts)| {
            sentence == "The issuer says that the certificate was not withdrawn."
                && acts.first() == Some(&"Keep It in the Document")
        }),
        "{after:?}"
    );
    assert!(
        !after
            .iter()
            .any(|(_, acts)| acts.contains(&"Ask Now") || acts.contains(&"Try Again")),
        "what was answered is not asked again: {after:?}"
    );
    assert_ne!(before[0], after[0], "{after:?}");
}

/// That an issuer is being asked stands until the answer comes, however long that takes, and not a
/// moment after it: a server may be slower than a line that goes by itself (ADR 11529).
#[test]
fn an_issuer_is_being_asked_until_they_answer() {
    let mut viewer = viewer();
    viewer.handle(Command::Report).into_iter().for_each(drop);
    let mut messages = viewer_host::message_line::Messages::default();
    let changes = viewer_host::signed_changes::SignedChanges::default();
    messages.page_seen(DOCUMENT);
    messages.raise(
        Some(DOCUMENT),
        "letter.pdf",
        viewer_host::message_line::about::issuers_asked(),
    );
    let much_later = std::time::Instant::now() + viewer_host::message_line::STANDS_FOR * 9;
    let look = messages.look(DOCUMENT, much_later);
    assert!(!look.changed && look.again.is_none(), "{look:?}");
    let asked = |messages: &viewer_host::message_line::Messages| {
        standing(messages)
            .iter()
            .any(|(sentence, _)| sentence.contains("is being asked"))
    };
    assert!(asked(&messages));
    let reached = viewer_host::issuers::Reached {
        answered: 0,
        silent: 1,
        ..viewer_host::issuers::Reached::default()
    };
    viewer_host::issuers::say(
        &mut messages,
        &changes,
        &viewer,
        DOCUMENT,
        "letter.pdf",
        reached,
    );
    assert!(!asked(&messages));
}

/// The fixture's instant, at which its CRL is in force.
fn host_time() -> i64 {
    HOST_TIME.trim().parse().expect("a Unix instant")
}

/// A directory of one test's own, which goes with it.
struct Directory(std::path::PathBuf);

impl Directory {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("issuers-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a directory");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The files of a window whose list would lie in `directory`, one of which was opened.
fn files(directory: &std::path::Path, private: bool) -> viewer_host::remembered::Files {
    let at = (!private).then(|| directory.join("state/files.txt"));
    let mut files = viewer_host::remembered::Files::kept_at(at, private);
    let path = directory.join("letter.pdf");
    std::fs::write(&path, SIGNED).expect("a file");
    files.seen(DOCUMENT, &path, 0, Remember::On, || None);
    files
}

/// Asks for the document of `viewer` where the list is published, and has `issuers` keep what came.
fn asks_and_keeps(
    issuers: &mut viewer_host::issuers::Issuers,
    viewer: &mut Seat,
    files: &mut viewer_host::remembered::Files,
    remember: Remember,
) -> viewer_host::issuers::Reached {
    viewer.handle(Command::Report).into_iter().for_each(drop);
    let returned = answered("http://crl.example.test/root.crl", 200, CRL.to_vec());
    issuers.begun(DOCUMENT, 1);
    let reached = issuers.heard(&returned).expect("the only request ended");
    viewer
        .handle(returned.follow_up().expect("a 2xx is handed on"))
        .into_iter()
        .for_each(drop);
    issuers.keep(viewer, DOCUMENT, files, remember, host_time(), reached)
}

/// What an issuer answered is there for the next window as long as it is in force: nobody is asked, the
/// line says from when it is, and somebody who asks again is asked for at the same place. A window that is
/// not reached then says so, and what still holds (ADR 10912, point 6).
#[test]
fn an_answer_in_force_is_used_again_and_said_with_its_day() {
    let directory = Directory::new("used-again");
    let mut first = files(directory.path(), false);
    let mut issuers = viewer_host::issuers::Issuers::default();
    let reached = asks_and_keeps(&mut issuers, &mut viewer(), &mut first, Remember::On);
    assert_eq!(reached.kept_until, Some(1_801_316_352), "{reached:?}");

    let later = host_time() + 40 * 24 * 60 * 60;
    let mut viewer = viewer();
    let mut second = files(directory.path(), false);
    let mut issuers = viewer_host::issuers::Issuers::default();
    let nothing = issuers.recall(&viewer, DOCUMENT, &second, Remember::On, later);
    assert!(nothing.is_empty(), "its signatures were not checked yet");
    viewer.handle(Command::Report).into_iter().for_each(drop);
    let kept = issuers.recall(&viewer, DOCUMENT, &second, Remember::On, later);
    assert_eq!(kept.len(), 1);
    for answer in kept {
        viewer.handle(answer).into_iter().for_each(drop);
    }
    let again = issuers.recall(&viewer, DOCUMENT, &second, Remember::On, later);
    assert!(again.is_empty(), "looked for once");
    let mut messages = viewer_host::message_line::Messages::default();
    let changes = viewer_host::signed_changes::SignedChanges::default();
    messages.page_seen(DOCUMENT);
    viewer_host::issuers::signatures_better(
        &mut messages,
        &changes,
        &viewer,
        DOCUMENT,
        "letter.pdf",
    );
    let said = standing(&messages);
    assert!(
        said.iter().any(|(sentence, acts)| {
            sentence.ends_with("The issuer's answer is of 1 December 2026.")
                && !acts.contains(&"Ask Now")
        }),
        "{said:?}"
    );

    let wanted = viewer_host::revocation_fetch::revocation_locations(&viewer).expect("known here");
    assert_eq!(wanted.urls, [] as [String; 0]);
    let places = issuers.places(DOCUMENT, wanted);
    assert_eq!(places.urls, ["http://crl.example.test/root.crl"]);
    issuers.begun(DOCUMENT, 1);
    let silent = Returned {
        answer: Err(viewer_host::submit::TransmitError::Scheme(String::new())),
        ..answered("http://crl.example.test/root.crl", 200, Vec::new())
    };
    let reached = issuers.heard(&silent).expect("the only request ended");
    let reached = issuers.keep(&viewer, DOCUMENT, &mut second, Remember::On, later, reached);
    viewer_host::issuers::say(
        &mut messages,
        &changes,
        &viewer,
        DOCUMENT,
        "letter.pdf",
        reached,
    );
    let said = standing(&messages);
    assert!(
        said.iter().any(|(sentence, _)| sentence
            == "The issuer could not be reached now. The issuer's answer is of 1 December 2026."),
        "{said:?}"
    );
}

/// Whose signatures were looked at here is written nowhere where files are not remembered: not in a window
/// whose person did not say yes, nor in a private one; and it goes with them.
#[test]
fn nothing_of_an_issuer_is_kept_where_no_files_are_remembered() {
    let directory = Directory::new("not-kept");
    let issuers_directory = directory.path().join("state/issuers");
    for (private, remember) in [
        (false, Remember::Ask),
        (false, Remember::Off),
        (true, Remember::On),
    ] {
        let mut files = files(directory.path(), private);
        let mut issuers = viewer_host::issuers::Issuers::default();
        let reached = asks_and_keeps(&mut issuers, &mut viewer(), &mut files, remember);
        assert_eq!(reached.kept_until, None);
        assert!(!issuers_directory.exists(), "{private} {remember:?}");
    }
    let here = |ends: &dyn Fn(&mut viewer_host::remembered::Files)| {
        let mut files = files(directory.path(), false);
        let mut issuers = viewer_host::issuers::Issuers::default();
        let _ = asks_and_keeps(&mut issuers, &mut viewer(), &mut files, Remember::On);
        assert!(issuers_directory.exists());
        let mut private = self::files(directory.path(), true);
        let mut viewer = viewer();
        viewer.handle(Command::Report).into_iter().for_each(drop);
        let mut issuers = viewer_host::issuers::Issuers::default();
        let kept = issuers.recall(&viewer, DOCUMENT, &private, Remember::On, host_time());
        assert!(kept.is_empty(), "a private window does not read it either");
        private.ends();
        assert!(issuers_directory.exists(), "nor does it take it away");
        ends(&mut files);
        assert!(!issuers_directory.exists());
    };
    here(&|files| files.ends());
    here(&|files| drop(files.forget_all()));
    here(&|files| drop(files.forget(&directory.path().join("letter.pdf"))));
}
