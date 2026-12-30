//! The file a list lies in: read back as it was written, and at no other length and with no other bit.

use std::time::{Duration, UNIX_EPOCH};

use viewer_core::Prefix;

use super::file::{About, Unreadable, read, written};

fn about(saved: bool) -> About {
    let part = |length, digest| Prefix {
        length,
        digest: [digest; 32],
    };
    About {
        opened: part(7_000, 1),
        saved: saved.then(|| part(90, 2)),
        at: UNIX_EPOCH
            .checked_add(Duration::from_hours(500_000))
            .unwrap_or(UNIX_EPOCH),
    }
}

#[test]
fn a_list_is_read_back_whole_or_not_at_all() {
    for about in [about(false), about(true)] {
        let bytes = written(&about, b"the list");
        assert_eq!(read(&bytes), Ok((about, &b"the list"[..])));
        for length in 0..bytes.len() {
            assert_eq!(read(&bytes[..length]), Err(Unreadable::Damaged), "{length}");
        }
        for at in 0..bytes.len() {
            let mut turned = bytes.clone();
            turned[at] ^= 0x10;
            assert_eq!(read(&turned), Err(Unreadable::Damaged), "{at}");
        }
    }
}

/// A list that is whole and says that another format or version wrote it.
#[test]
fn another_versions_list_is_told_from_a_damaged_one() {
    use sha2::Digest as _;
    let bytes = written(&about(false), b"");
    for at in [16, 20] {
        let mut other = bytes[..bytes.len() - 32].to_vec();
        other[at] ^= 1;
        let sum = sha2::Sha256::digest(&other);
        other.extend(sum);
        assert_eq!(read(&other), Err(Unreadable::OfAnotherVersion), "{at}");
    }
}

/// A directory of lists for one test, with a list in it for each of the documents a test names.
struct Lists {
    here: std::path::PathBuf,
    shelf: super::Shelf,
}

impl Lists {
    fn new(name: &str) -> Self {
        let here =
            std::env::temp_dir().join(format!("quorra-elsewhere-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&here);
        std::fs::create_dir_all(here.join("letters")).expect("a directory");
        let codec = crate::kept_edits::Codec {
            encode: |_| None,
            decode: |_| None,
        };
        let shelf = super::Shelf {
            directory: here.join("unsaved"),
            codec,
        };
        Self { here, shelf }
    }

    /// A list for the document at `path`, left behind `days` ago.
    fn leave(&self, path: &std::path::Path, days: u64) -> std::path::PathBuf {
        let then = long_ago(days);
        let slot = super::slot::free(&self.shelf.directory, path)
            .expect("the directory is made")
            .expect("a place is free");
        slot.is_for(path).expect("the document is noted down");
        let about = About {
            at: then,
            ..about(false)
        };
        super::file::put(&slot.list, &written(&about, b"")).expect("the list is written");
        std::fs::File::options()
            .write(true)
            .open(&slot.list)
            .and_then(|list| list.set_modified(then))
            .expect("the list is made old");
        slot.asked_about(then).expect("the place is made old");
        slot.list.clone()
    }

    fn asks(&self) -> Option<super::elsewhere::Waiting> {
        super::elsewhere::longest_waiting(&self.shelf, std::time::SystemTime::now())
    }
}

impl Drop for Lists {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.here);
    }
}

fn long_ago(days: u64) -> std::time::SystemTime {
    std::time::SystemTime::now()
        .checked_sub(Duration::from_hours(days.saturating_mul(24)))
        .expect("the clock is past 1970")
}

/// ADR 11364: a list whose document is gone is asked about after a month, once, and stands until the
/// person throws it away; one whose folder is not there either may be on a drive in a drawer.
#[test]
fn a_list_without_its_document_is_asked_about_and_taken_away_by_the_person_alone() {
    let lists = Lists::new("gone");
    let gone = lists.here.join("letters/gone.pdf");
    let list = lists.leave(&gone, 40);
    let away = lists.here.join("drive/away.pdf");
    let kept = lists.leave(&away, 300);
    let fresh = lists.leave(&lists.here.join("letters/yesterday.pdf"), 1);

    let waiting = lists.asks().expect("the month is over");
    assert_eq!(waiting.document.as_deref(), Some(gone.as_path()));
    assert!(waiting.gone);
    let said = super::words::still_waiting(&waiting);
    assert_eq!(
        said.sentence,
        "Changes to gone.pdf from 40 days ago were never saved, and the file is not where it was."
    );
    assert!(lists.asks().is_none(), "asked once, not at every sitting");
    assert!(list.exists(), "asking takes nothing away");

    waiting.throw_away();
    assert!(!list.exists(), "the person did");
    assert!(kept.exists() && fresh.exists(), "and of that one alone");
}

/// Every other list waits a year: a document that is still there, and one on a drive that is not.
#[test]
fn a_document_that_may_come_back_is_given_a_year() {
    let lists = Lists::new("away");
    let away = lists.here.join("drive/away.pdf");
    lists.leave(&away, 400);
    let waiting = lists.asks().expect("the year is over");
    assert!(!waiting.gone, "nobody can say that it is gone");
    let said = super::words::still_waiting(&waiting);
    assert_eq!(
        said.sentence,
        "Changes to away.pdf from 400 days ago were never saved."
    );

    let there = lists.here.join("letters/there.pdf");
    std::fs::write(&there, b"a file").expect("the document is there");
    lists.leave(&there, 360);
    assert!(lists.asks().is_none());
}

/// A list a window holds is not asked about, and one taken up since it was offered is not taken away.
#[test]
fn a_list_in_use_is_nobodys_to_throw_away() {
    let lists = Lists::new("held");
    let gone = lists.here.join("letters/gone.pdf");
    let list = lists.leave(&gone, 40);
    let mut held = super::slot::left(&lists.shelf.directory, &gone).expect("it is read");
    assert_eq!(held.len(), 1);
    assert!(lists.asks().is_none());
    held.clear();
    let waiting = lists.asks().expect("nobody holds it now");
    let _taken_up = super::slot::left(&lists.shelf.directory, &gone).expect("it is read");
    waiting.throw_away();
    assert!(list.exists());
}
