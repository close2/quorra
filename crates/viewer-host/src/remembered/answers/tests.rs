//! What is kept of an issuer's answer, and for how long.

use std::path::{Path, PathBuf};

use super::{TOGETHER, all, find, forget, keep};

/// A CRL of 1 December 2026, 13:38:12 UTC, whose next is to come on 30 January 2027, 13:39:12 UTC.
const CRL: &[u8] =
    include_bytes!("../../../../viewer-core/tests/fixtures/fetched_revocation/crl.der");
/// An OCSP response of 1 December 2026, 13:09:12 UTC, in force until 30 January 2027, 13:09:12 UTC.
const RESPONSE: &[u8] =
    include_bytes!("../../../../viewer-core/tests/fixtures/fetched_revocation/ocsp-response.der");
const LISTED: i64 = 1_796_132_292;
const NEXT_LIST: i64 = 1_801_316_352;
const NEXT_RESPONSE: i64 = 1_801_314_552;
const AT_THE_LIST: &str = "http://crl.example.test/root.crl";
const AT_THE_RESPONDER: &str = "http://ocsp.example.test/responder/abc";

/// A directory of one test's own, which goes with it.
struct Directory(PathBuf);

impl Directory {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("answers-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a directory");
        Self(path)
    }

    fn issuers(&self) -> PathBuf {
        self.0.join("state/issuers")
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An answer is in force from its `thisUpdate` to its `nextUpdate` (RFC 5280 sections 5.1.2.4 and 5.1.2.5,
/// RFC 6960 section 4.2.2.1), both seconds included, and not one longer.
#[test]
fn an_answer_is_used_in_its_own_time_and_not_beyond() {
    let directory = Directory::new("time");
    let issuers = directory.issuers();
    assert!(find(&issuers, AT_THE_LIST, LISTED).is_none());
    assert!(!keep(&issuers, AT_THE_LIST, CRL, LISTED - 1).expect("nothing is written"));
    assert!(!keep(&issuers, AT_THE_LIST, CRL, NEXT_LIST + 1).expect("nothing is written"));
    assert!(!issuers.exists(), "nothing to keep makes no directory");
    assert!(keep(&issuers, AT_THE_LIST, CRL, LISTED).expect("kept"));
    assert!(keep(&issuers, AT_THE_RESPONDER, RESPONSE, LISTED).expect("kept"));
    let at = |url, now| find(&issuers, url, now);
    assert_eq!(at(AT_THE_LIST, NEXT_LIST).as_deref(), Some(CRL));
    assert_eq!(at(AT_THE_LIST, NEXT_LIST + 1), None);
    assert_eq!(
        at(AT_THE_LIST, LISTED - 1),
        None,
        "a clock that was set back"
    );
    assert_eq!(
        at(AT_THE_RESPONDER, NEXT_RESPONSE).as_deref(),
        Some(RESPONSE)
    );
    assert_eq!(at(AT_THE_RESPONDER, NEXT_RESPONSE + 1), None);
    assert_eq!(at("http://crl.example.test/another.crl", LISTED), None);
}

/// Another answer from the same place takes the first one's, and what has ended goes when one is kept.
#[test]
fn one_place_has_one_answer_and_what_has_ended_goes() {
    let directory = Directory::new("one");
    let issuers = directory.issuers();
    assert!(keep(&issuers, AT_THE_LIST, CRL, LISTED).expect("kept"));
    assert!(keep(&issuers, AT_THE_LIST, RESPONSE, LISTED).expect("kept"));
    assert_eq!(all(&issuers).len(), 1);
    assert_eq!(
        find(&issuers, AT_THE_LIST, LISTED).as_deref(),
        Some(RESPONSE)
    );
    assert!(keep(&issuers, AT_THE_RESPONDER, CRL, NEXT_LIST).expect("kept"));
    assert_eq!(all(&issuers).len(), 1, "the response had ended");
    forget(&issuers).expect("forgotten");
    assert!(!issuers.exists());
    forget(&issuers).expect("nothing is there to forget");
}

/// What is no answer is neither kept nor used, whatever its name says, and a pipe is not opened.
#[test]
fn what_is_no_answer_is_not_used() {
    let directory = Directory::new("no-answer");
    let issuers = directory.issuers();
    let page = b"<html>Please sign in to this network</html>";
    assert!(!keep(&issuers, AT_THE_LIST, page, LISTED).expect("nothing is written"));
    assert!(keep(&issuers, AT_THE_LIST, CRL, LISTED).expect("kept"));
    let kept = all(&issuers).pop().expect("one").path;
    let half = CRL.get(..CRL.len() / 2).expect("a half");
    std::fs::write(&kept, half).expect("written");
    assert_eq!(find(&issuers, AT_THE_LIST, LISTED), None);
    std::fs::remove_file(&kept).expect("removed");
    std::fs::create_dir(&kept).expect("a directory of that name");
    assert_eq!(find(&issuers, AT_THE_LIST, LISTED), None);
}

/// Those that end first go where all together would take too much.
#[test]
fn what_ends_first_goes_for_a_new_one() {
    let directory = Directory::new("room");
    let issuers = directory.issuers();
    assert!(keep(&issuers, AT_THE_LIST, CRL, LISTED).expect("kept"));
    let large = |until: i64| -> PathBuf {
        let path = issuers.join(format!("{until}-{}.answer", "0".repeat(64)));
        let file = std::fs::File::create(&path).expect("a file");
        file.set_len(TOGETHER / 2).expect("its length");
        path
    };
    let (sooner, later) = (large(NEXT_LIST + 1), large(NEXT_LIST + 2));
    assert!(keep(&issuers, AT_THE_RESPONDER, RESPONSE, LISTED).expect("kept"));
    let there = |path: &Path| path.exists();
    assert!(there(&later) && !there(&sooner));
    assert_eq!(
        find(&issuers, AT_THE_LIST, LISTED),
        None,
        "it ended before both"
    );
    assert!(find(&issuers, AT_THE_RESPONDER, LISTED).is_some());
}

/// Nobody else on this computer reads whose signatures were looked at here.
#[cfg(unix)]
#[test]
fn only_the_person_can_read_them() {
    use std::os::unix::fs::PermissionsExt as _;
    let directory = Directory::new("mode");
    let issuers = directory.issuers();
    assert!(keep(&issuers, AT_THE_LIST, CRL, LISTED).expect("kept"));
    let mode = |path: &Path| path.metadata().expect("there").permissions().mode() & 0o777;
    assert_eq!(mode(&issuers), 0o700);
    assert_eq!(mode(&all(&issuers).pop().expect("one").path), 0o600);
}
