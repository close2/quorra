//! Shift + R fetches the focused document's signers' revocation status at each of the network
//! level's answers, and Ctrl + Shift + R saves what came back into the document's §12.8.4.3 store,
//! as every window carries them out (`viewer_host::WindowAct::FetchRevocation` and
//! `SaveRevocation`, ADR 4216).
//!
//! The document is `viewer-core`'s `fixtures/fetched_revocation_loopback/`, whose signer's
//! certificate names a distribution point and a responder on this machine's loopback at a fixed
//! port; its `generate.sh` (beside `fetched_revocation/`) made it with keys it discarded. The
//! server is a `TcpListener` bound to that port, which nothing reaches: a revocation location on this
//! machine is refused (`doc/questions/A1755`).

use std::net::TcpListener;
use std::path::{Path, PathBuf};

use viewer_host::{ActLevel, Key, Modifiers, Submissions};

use super::{ActKind, OwedKind, Window};

const SIGNED: &[u8] =
    include_bytes!("../../../viewer-core/tests/fixtures/fetched_revocation_loopback/signed.pdf");
const ROOT: &[u8] =
    include_bytes!("../../../viewer-core/tests/fixtures/fetched_revocation_loopback/root.der");
/// Where the fixture's certificate says its status is published.
const SERVER: &str = "127.0.0.1:47391";
const DISTRIBUTION_POINT: &str = "http://127.0.0.1:47391/root.crl";
const RESPONDER: &str = "http://127.0.0.1:47391/responder/";

/// A window on the fixture whose reader named its root with `--trust-anchors`, at `level`.
fn window(name: &str, level: Submissions) -> (Window, PathBuf, PathBuf) {
    let base =
        std::env::temp_dir().join(format!("quorra-revocation-{}-{name}", std::process::id()));
    // A directory left by an earlier run is the one thing to clear; its absence is the usual case.
    let _ = std::fs::remove_dir_all(&base);
    let anchors = base.join("anchors");
    std::fs::create_dir_all(&anchors).expect("a temporary directory");
    std::fs::write(anchors.join("root.der"), ROOT).expect("the anchor");
    let path = base.join("signed.pdf");
    std::fs::write(&path, SIGNED).expect("the document");
    let mut words = viewer_host::policy::Words::default();
    words
        .take(
            std::ffi::OsStr::new(viewer_host::policy::TRUST_ANCHORS),
            &mut std::iter::once(anchors.as_os_str().to_owned()),
        )
        .expect("the directory is one");
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window.state.restrictions = window.state.restrictions.with(ActLevel::Submissions(level));
    let _ = window.take_owed();
    (window, path, base)
}

/// Every sentence and every question the window owes since it was last asked, in order.
fn owed(window: &mut Window) -> (Vec<String>, Vec<String>) {
    let owed = window.take_owed();
    let mut said = Vec::new();
    let mut asked = Vec::new();
    for index in 0..owed.len() {
        let text = owed.text(index).map(str::to_owned);
        match (owed.kind(index), text) {
            (Some(OwedKind::Said), Ok(text)) => said.push(text),
            (Some(OwedKind::Question), Ok(text)) => asked.push(text),
            _ => {}
        }
    }
    (said, asked)
}

/// Shift + R, as `quorra_window_press` takes it.
fn press(window: &mut Window) -> (ActKind, f32) {
    window.press(Key::R, Modifiers::SHIFT)
}

/// Ticks until every fetch is in, as a caller's timer would, and answers what was said.
fn answered(window: &mut Window) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..400 {
        window.tick();
        said.extend(owed(window).0);
        if window.state.answers_interval().is_none() {
            return said;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the fetches did not come back: {said:?}");
}

fn remove(base: &Path) {
    std::fs::remove_dir_all(base).expect("the fixture is removed");
}

/// `refuse` sends nothing and says why, and the window is owed no act.
#[test]
fn refuse_sends_nothing_and_says_why() {
    let (mut window, _, base) = window("refuse", Submissions::Refuse);
    assert_eq!(press(&mut window), (ActKind::Nothing, 0.0));
    let (said, asked) = owed(&mut window);
    assert!(asked.is_empty(), "{asked:?}");
    assert!(
        said.iter()
            .any(|line| line.starts_with("revocation: not fetched")
                && line.contains("send nothing to a server")),
        "{said:?}"
    );
    assert!(window.state.answers_interval().is_none(), "no thread");
    remove(&base);
}

/// `ask` owes a question naming both locations, and a `no` fetches nothing and says so.
#[test]
fn ask_names_every_location_and_a_no_fetches_nothing() {
    let (mut window, _, base) = window("ask", Submissions::Ask);
    assert_eq!(press(&mut window), (ActKind::Nothing, 0.0));
    let (_, asked) = owed(&mut window);
    let [question] = asked.as_slice() else {
        panic!("one question: {asked:?}");
    };
    assert!(question.contains(DISTRIBUTION_POINT), "{question}");
    assert!(question.contains(RESPONDER), "{question}");
    window
        .answer_what_waits(false)
        .expect("a question was waiting");
    let (said, _) = owed(&mut window);
    assert!(
        said.iter()
            .any(|line| line.starts_with("revocation: not fetched — you answered")),
        "{said:?}"
    );
    assert!(window.state.answers_interval().is_none(), "no thread");
    remove(&base);
}

/// `send` fetches nothing from this machine: both locations the fixture's certificate names are on
/// the loopback, and a revocation location there is refused by name at every level, never asked
/// about (`doc/questions/A1755`). Nothing reaches the listener, and each refusal names the
/// address's class. What fetched material does to the store is `viewer-core`'s
/// `tests/fetched_revocation.rs`, which hands it over as a window would.
#[test]
fn send_refuses_a_location_on_this_machine_by_name() {
    let listener = TcpListener::bind(SERVER).expect("the fixture's port is free on the loopback");
    let (mut window, _path, base) = window("send", Submissions::Send);
    assert_eq!(press(&mut window), (ActKind::Nothing, 0.0));
    let said = answered(&mut window);
    listener
        .set_nonblocking(true)
        .expect("the listener is polled");
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "nothing was sent to the loopback"
    );
    let refused: Vec<&String> = said
        .iter()
        .filter(|line| line.contains("was refused") && line.contains("a loopback address"))
        .collect();
    assert_eq!(refused.len(), 2, "{said:?}");
    assert!(
        !said
            .iter()
            .any(|line| line.contains("handed to the document's validation")),
        "{said:?}"
    );
    remove(&base);
}
