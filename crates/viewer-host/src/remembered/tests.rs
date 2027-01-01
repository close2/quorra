//! What is written of the files a person opened, and what is not.

use std::path::{Path, PathBuf};

use viewer_core::DocumentId;

use super::store::{Change, List, WindowName, change, read};
use super::{Files, Place, Remember, Seen, how_long_ago, sum};

const FRONT: DocumentId = DocumentId(1);
const BEHIND: DocumentId = DocumentId(2);

/// A directory of one test's own, which goes with it.
struct Directory(PathBuf);

impl Directory {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("remembered-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a directory");
        Self(path)
    }

    /// Where the list would lie: in a directory that is not there yet.
    fn list(&self) -> PathBuf {
        self.0.join("state/files.txt")
    }

    /// A file called `name` in it.
    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, b"a file").expect("a file");
        path
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn window(list: PathBuf) -> Files {
    Files::kept_at(Some(list), false)
}

fn none() -> Option<super::Sum> {
    None
}

/// The list is there after a yes, and before it neither the file nor its directory is.
#[test]
fn nothing_is_written_before_the_person_says_yes() {
    let here = Directory::new("yes");
    let (list, file) = (here.list(), here.file("a.pdf"));
    for remember in [Remember::Ask, Remember::Off] {
        let mut files = window(list.clone());
        let seen = files.seen(FRONT, &file, 0, remember, none);
        assert_eq!(seen.asks, remember == Remember::Ask);
        files.turned(FRONT, 7, remember);
        files.arrived(BEHIND, &here.file("b.pdf"), remember, None);
        files.tab_closed(BEHIND, remember);
        assert_eq!(files.listed(remember), []);
        assert_eq!(files.last_time(remember), []);
        let _ = files.forget(&file);
        let _ = files.forget_all();
        files.window_closed();
        assert!(!here.0.join("state").exists(), "{remember:?}");
    }
    let mut files = window(list.clone());
    assert!(files.seen(FRONT, &file, 0, Remember::Ask, none).asks);
    files.turned(FRONT, 7, Remember::Ask);
    assert_eq!(files.begins(), std::slice::from_ref(&file));
    files.window_closed();
    assert_eq!(read(&list).0.0[0].page, 7);
}

/// A private window writes nothing whatever the switch says, asks nothing, and still opens a closed tab
/// again.
#[test]
fn a_private_window_remembers_nothing() {
    let here = Directory::new("private");
    let mut files = Files::kept_at(None, true);
    for remember in [Remember::Ask, Remember::On] {
        let seen = files.seen(FRONT, &here.file("a.pdf"), 0, remember, none);
        assert_eq!(seen, Seen::default());
    }
    assert_eq!(files.begins(), Vec::<PathBuf>::new());
    files.tab_closed(FRONT, Remember::On);
    assert!(files.can_reopen());
    files.window_closed();
    assert_eq!(files.listed(Remember::On), []);
}

/// The question is put once in a window, over the first document there would be something of.
#[test]
fn the_question_is_put_once() {
    let here = Directory::new("once");
    let mut files = window(here.list());
    assert!(
        files
            .seen(FRONT, &here.file("a.pdf"), 0, Remember::Ask, none)
            .asks
    );
    for (document, name) in [(FRONT, "a.pdf"), (BEHIND, "b.pdf")] {
        let seen = files.seen(document, &here.file(name), 0, Remember::Ask, none);
        assert!(!seen.asks);
    }
}

/// The page is offered once, and a look at the first page loses it not.
#[test]
fn the_page_somebody_stopped_at_comes_back() {
    let here = Directory::new("page");
    let file = here.file("a.pdf");
    let sitting = |turns: &[usize]| {
        let mut files = window(here.list());
        let seen = files.seen(FRONT, &file, 0, Remember::On, none);
        let over: Vec<bool> = turns
            .iter()
            .map(|page| files.turned(FRONT, *page, Remember::On))
            .collect();
        files.window_closed();
        (seen.stopped, over)
    };
    assert_eq!(sitting(&[0, 5, 213]), (None, vec![false; 3]));
    assert_eq!(sitting(&[0]), (Some(213), vec![false]));
    assert_eq!(sitting(&[0, 1, 2]), (Some(213), vec![false, true, false]));
    assert_eq!(sitting(&[]).0, Some(2));
}

/// A file renamed is known by its identifiers; a copy of a file that is still there is another.
#[test]
fn a_file_is_known_again_under_another_name() {
    let here = Directory::new("renamed");
    let identifiers = sum(&[b"one".to_vec(), b"two".to_vec()]);
    let (old, new) = (here.file("old.pdf"), here.0.join("new.pdf"));
    let mut files = window(here.list());
    files.seen(FRONT, &old, 0, Remember::On, || identifiers);
    files.turned(FRONT, 9, Remember::On);
    files.window_closed();

    std::fs::copy(&old, &new).expect("copied");
    let seen = |path: &Path| {
        let mut files = window(here.list());
        let seen = files.seen(FRONT, path, 0, Remember::On, || identifiers);
        files.window_closed();
        seen.stopped
    };
    assert_eq!(seen(&new), None);
    let mut files = window(here.list());
    files.forget(&new);
    std::fs::remove_file(&old).expect("gone");
    assert_eq!(seen(&new), Some(9));
    assert_eq!(files.listed(Remember::On).len(), 1);
}

/// Two identifiers that join into the same bytes are two, and none is no document's.
#[test]
fn a_sum_is_over_both_strings_apart() {
    let of = |one: &[u8], two: &[u8]| sum(&[one.to_vec(), two.to_vec()]);
    assert_ne!(of(b"ab", b"c"), of(b"a", b"bc"));
    assert_eq!(of(b"", b""), None);
}

/// Every name a system allows comes back as it was: with spaces, line ends and bytes that are no text.
#[test]
fn every_name_is_written_so_that_it_is_read_again() {
    let here = Directory::new("names");
    let mut names = vec![
        PathBuf::from("/a b/c%20d.pdf"),
        PathBuf::from("/l\nine/\u{e4}\u{1f4c4}.pdf"),
    ];
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        names.push(PathBuf::from(std::ffi::OsStr::from_bytes(b"/\xff\xfe.pdf")));
    }
    let opened = |(number, path): (u8, &PathBuf)| Change::Opened {
        path: path.clone(),
        sum: Some([number; 16]),
        at: 5,
        window: WindowName {
            begun: 3,
            process: 4,
        },
    };
    change(&here.list(), (0..).zip(&names).map(opened).collect()).expect("written");
    let (list, wrong) = read(&here.list());
    assert_eq!(wrong, None);
    names.reverse();
    let back: Vec<PathBuf> = list.0.into_iter().map(|entry| entry.path).collect();
    assert_eq!(back, names);
}

/// A file that is no list, one far too large, and a directory in its place are an empty list, said once
/// in a window; the first two are begun anew by the next document.
#[test]
fn a_broken_list_is_an_empty_one_and_said_once() {
    let here = Directory::new("broken");
    let file = here.file("a.pdf");
    std::fs::create_dir_all(here.0.join("state")).expect("a directory");
    let huge = [b"quorra-files 1\n".to_vec(), vec![b'x'; 300 * 1024]].concat();
    for bytes in [b"\xff\xfe".to_vec(), Vec::new(), huge] {
        std::fs::write(here.list(), bytes).expect("written");
        let mut files = window(here.list());
        assert_eq!(files.listed(Remember::On), []);
        assert_eq!(files.listed(Remember::On), []);
        assert!(files.trouble().is_some());
        assert_eq!(files.trouble(), None);
        files.seen(FRONT, &file, 0, Remember::On, none);
        files.window_closed();
        assert_eq!(read(&here.list()).0.0.len(), 1);
    }
    std::fs::remove_file(here.list()).expect("gone");
    std::fs::create_dir(here.list()).expect("a directory in its place");
    let mut files = window(here.list());
    files.seen(FRONT, &file, 0, Remember::On, none);
    files.window_closed();
    assert!(files.trouble().is_some());
    assert!(here.list().is_dir());
}

/// A line that is no document is passed over, and the others stand.
#[test]
fn a_wrong_line_costs_that_line() {
    let here = Directory::new("line");
    std::fs::create_dir_all(here.0.join("state")).expect("a directory");
    let text = "quorra-files 1\n0 1 - - /zero.pdf\n3 1 - - relative.pdf\n3 1 - - /a.pdf\nnothing\n\
                3 1 - - /b.pdf more\n3 1 - - /%zz.pdf\n";
    std::fs::write(here.list(), text).expect("written");
    let (list, wrong) = read(&here.list());
    assert_eq!(list.0.len(), 1);
    assert!(wrong.is_some_and(|wrong| wrong.contains("5 could not be read")));
}

/// Only so many are kept, however long their names are, and what is written is read again.
#[test]
fn the_list_is_bounded_in_documents_and_in_bytes() {
    let here = Directory::new("bounded");
    let long = "\u{e4}".repeat(1_900);
    let opened = |index: usize| Change::Opened {
        path: PathBuf::from(format!("/{long}/{index}.pdf")),
        sum: None,
        at: 1,
        window: WindowName {
            begun: 1,
            process: 1,
        },
    };
    change(&here.list(), (0..80).map(opened).collect()).expect("written");
    let (list, wrong) = read(&here.list());
    assert_eq!(wrong, None);
    assert!((1..=super::MOST).contains(&list.0.len()));
    assert!(list.0[0].path.ends_with("79.pdf"));
}

/// Windows that write at once lose none of one another's documents.
#[test]
fn several_windows_at_once_keep_all_entries() {
    let here = Directory::new("windows");
    std::thread::scope(|scope| {
        for number in 0..8_u64 {
            let here = &here;
            scope.spawn(move || {
                let mut files = window(here.list());
                for of in 0..5_u64 {
                    let path = here.file(&format!("{number}-{of}.pdf"));
                    files.arrived(DocumentId(of), &path, Remember::On, None);
                }
                files.window_closed();
                assert_eq!(files.trouble(), None);
            });
        }
    });
    assert_eq!(window(here.list()).listed(Remember::On).len(), 40);
}

/// *Open What Was Open Last Time* gives the documents of the window before this one: neither a tab
/// that was closed in it nor one that is open here already, nor one that is gone.
#[test]
fn last_time_is_the_window_before_this_one() {
    let mut list = List::default();
    let (earlier, later, this) = (
        WindowName {
            begun: 1,
            process: 9,
        },
        WindowName {
            begun: 2,
            process: 3,
        },
        WindowName {
            begun: 3,
            process: 1,
        },
    );
    for (name, window) in [
        ("/x", earlier),
        ("/a", later),
        ("/b", later),
        ("/c", later),
        ("/d", this),
    ] {
        list.takes(Change::Opened {
            path: PathBuf::from(name),
            sum: None,
            at: 1,
            window,
        });
    }
    list.takes(Change::Closed {
        path: PathBuf::from("/b"),
    });
    let then: Vec<&Path> = list
        .last_time(this)
        .into_iter()
        .map(|entry| entry.path.as_path())
        .collect();
    assert_eq!(then, [Path::new("/a"), Path::new("/c")]);

    let here = Directory::new("last");
    let (open, gone, wanted) = (
        here.file("open.pdf"),
        here.file("gone.pdf"),
        here.file("wanted.pdf"),
    );
    let mut before = window(here.list());
    before.name = Some(earlier);
    for (number, path) in [&open, &gone, &wanted].into_iter().enumerate() {
        let document = DocumentId(u64::try_from(number).expect("three"));
        before.seen(document, path, 0, Remember::On, none);
        before.turned(document, 4, Remember::On);
    }
    before.window_closed();
    std::fs::remove_file(&gone).expect("gone");
    let mut files = window(here.list());
    files.seen(FRONT, &open, 0, Remember::On, none);
    let places = files.last_time(Remember::On);
    assert_eq!(
        places,
        [Place {
            path: wanted,
            page: 4
        }]
    );
    assert_eq!(
        places[0].clone().named().fragment.as_deref(),
        Some("page=5")
    );
    let listed = files.listed(Remember::On);
    assert_eq!(listed.iter().filter(|row| row.gone).count(), 1);
}

/// What is forgotten is gone from the disk, and a window that still has it open does not bring it back.
#[test]
fn what_is_forgotten_stays_forgotten() {
    let here = Directory::new("forgotten");
    let (one, two) = (here.file("one.pdf"), here.file("two.pdf"));
    let mut files = window(here.list());
    files.seen(FRONT, &one, 0, Remember::On, none);
    files.seen(BEHIND, &two, 0, Remember::On, none);
    assert_eq!(files.forget(&one), "one.pdf is forgotten.");
    files.turned(FRONT, 3, Remember::On);
    files.tab_closed(FRONT, Remember::On);
    let text = || std::fs::read_to_string(here.list()).unwrap_or_default();
    files.settle();
    assert!(!text().contains("one.pdf") && text().contains("two.pdf"));
    assert_eq!(files.forget_all(), "All files are forgotten.");
    files.turned(BEHIND, 3, Remember::On);
    files.window_closed();
    assert!(!here.list().exists());
}

/// The last tabs closed come back in turn, at their pages, and nothing of them is on the disk.
#[test]
fn a_closed_tab_comes_back_at_its_page() {
    let here = Directory::new("closed");
    let (one, two) = (here.file("one.pdf"), here.file("two.pdf"));
    let mut files = window(here.list());
    files.seen(FRONT, &one, 0, Remember::Off, none);
    files.seen(BEHIND, &two, 2, Remember::Off, none);
    files.turned(FRONT, 6, Remember::Off);
    files.tab_closed(FRONT, Remember::Off);
    files.tab_closed(BEHIND, Remember::Off);
    assert_eq!(files.reopen(), Some(Place { path: two, page: 2 }));
    assert_eq!(files.reopen(), Some(Place { path: one, page: 6 }));
    assert_eq!(files.reopen(), None);
    assert!(!files.can_reopen());
    assert!(!here.list().exists());
}

/// The file is its owner's alone to read.
#[cfg(unix)]
#[test]
fn only_its_owner_reads_the_list() {
    use std::os::unix::fs::PermissionsExt as _;
    let here = Directory::new("owner");
    let mut files = window(here.list());
    files.seen(FRONT, &here.file("a.pdf"), 0, Remember::On, none);
    files.window_closed();
    let mode = |path: &Path| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
    assert_eq!(mode(&here.list()), 0o600);
    assert_eq!(mode(&here.0.join("state")), 0o700);
}

#[test]
fn a_time_is_said_as_a_person_says_it() {
    const HOUR: u64 = 3_600;
    let now = 1_798_642_800;
    for (before, said) in [
        (0, "Less than an hour ago"),
        (HOUR, "An hour ago"),
        (23 * HOUR, "23 hours ago"),
        (30 * HOUR, "A day ago"),
        (7 * 24 * HOUR, "7 days ago"),
        (30 * 24 * HOUR, "30 November 2026"),
    ] {
        assert_eq!(how_long_ago(now - before, now), said);
    }
    // A clock that was set back.
    assert_eq!(how_long_ago(now + HOUR, now), "Less than an hour ago");
}

/// A page of 200 by 100 with a black square in its left half.
fn document() -> Vec<u8> {
    let marks = "0 0 100 100 re f";
    format!(
        "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] \
         /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
         /Resources << >> >>\nendobj\n4 0 obj\n<< /Length {} >>\nstream\n{marks}\nendstream\nendobj\ntrailer\n\
         << /Size 5 /Root 1 0 R >>\n%%EOF\n",
        marks.len()
    )
    .into_bytes()
}

fn shows(viewer: &mut viewer_seat::Seat, id: DocumentId, bytes: Vec<u8>) {
    viewer
        .handle(viewer_core::Command::Open {
            id,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .into_iter()
        .for_each(drop);
}

/// Waits for the picture of the document at `path`.
fn pictured(files: &Files, path: &Path) -> crate::step_pictures::Small {
    let began = std::time::Instant::now();
    loop {
        if let Some(small) = files.picture_of(path) {
            return small;
        }
        assert!(
            began.elapsed() < std::time::Duration::from_mins(1),
            "it comes"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn kept(here: &Directory) -> usize {
    std::fs::read_dir(here.0.join("state/files.pictures")).map_or(0, Iterator::count)
}

/// A remembered document has its first page in small beside the list, for its owner alone, and forgetting
/// the document takes it away.
#[test]
fn a_remembered_document_has_a_picture_until_it_is_forgotten() {
    let here = Directory::new("pictures");
    let (one, two) = (here.file("one.pdf"), here.file("two.pdf"));
    let mut viewer = crate::loading::viewer((400, 400));
    shows(&mut viewer, FRONT, document());
    shows(&mut viewer, BEHIND, document());
    for remember in [Remember::Ask, Remember::Off] {
        let mut files = window(here.list());
        files.seen(FRONT, &one, 0, remember, none);
        files.picture(&viewer, [FRONT], remember);
        assert!(files.painter.is_none(), "nobody said yes");
    }

    let mut files = window(here.list());
    files.seen(FRONT, &one, 0, Remember::On, none);
    files.seen(BEHIND, &two, 0, Remember::On, none);
    files.settle();
    files.picture(&viewer, [FRONT, BEHIND], Remember::On);
    let small = pictured(&files, &one);
    assert_eq!(
        (small.width, small.height),
        (108, 54),
        "twice as wide as high"
    );
    let at = |x: usize, y: usize| small.rgba[(y * 108 + x) * 4];
    assert!(
        at(20, 27) < 10 && at(80, 27) > 245,
        "the page, the right way round"
    );
    pictured(&files, &two);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let place = here.0.join("state/files.pictures");
        let mode =
            |path: &Path| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
        assert_eq!(mode(&place), 0o700);
        for one in std::fs::read_dir(&place).expect("it is there") {
            assert_eq!(mode(&one.expect("a file").path()), 0o600);
        }
    }

    files.forget(&one);
    assert_eq!((files.picture_of(&one), kept(&here)), (None, 1));
    std::fs::remove_file(&two).expect("thrown away");
    assert_eq!(files.listed(Remember::On).len(), 1);
    assert_eq!(kept(&here), 0, "a document that is gone leaves none");
    files.forget_all();
    assert!(!here.0.join("state/files.pictures").exists());
}

/// What is drawn for a document forgotten meanwhile, or once no files are to be remembered, is not kept.
#[test]
fn nothing_is_kept_after_a_no() {
    let here = Directory::new("pictures-no");
    let file = here.file("a.pdf");
    let mut viewer = crate::loading::viewer((400, 400));
    shows(&mut viewer, FRONT, document());
    let mut files = window(here.list());
    files.seen(FRONT, &file, 0, Remember::On, none);
    files.settle();
    files.picture(&viewer, [FRONT], Remember::On);
    pictured(&files, &file);
    files.ends();
    assert_eq!(kept(&here), 0);
    assert!(
        here.list().exists(),
        "the list is there until it is forgotten"
    );

    // Asked for again, and forgotten before it is drawn.
    files.picture(&viewer, [FRONT], Remember::On);
    files.forget(&file);
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    assert_eq!(kept(&here), 0);
}

/// An encrypted document has no picture, and loses the one it had before it was encrypted.
#[test]
fn an_encrypted_document_leaves_no_picture() {
    let here = Directory::new("pictures-locked");
    let file = here.file("a.pdf");
    let mut viewer = crate::loading::viewer((400, 400));
    shows(&mut viewer, FRONT, document());
    let mut files = window(here.list());
    files.seen(FRONT, &file, 0, Remember::On, none);
    files.settle();
    files.picture(&viewer, [FRONT], Remember::On);
    pictured(&files, &file);

    let mut viewer = crate::loading::viewer((400, 400));
    let locked = include_bytes!(
        "../../../pdf-archive-convert/tests/a-file-per-rule/file-structure--no-encryption.pdf"
    );
    shows(&mut viewer, FRONT, locked.to_vec());
    assert!(
        viewer.page_of(FRONT).is_some(),
        "it asks nobody for a password"
    );
    let mut files = window(here.list());
    files.seen(FRONT, &file, 0, Remember::On, none);
    files.settle();
    files.picture(&viewer, [FRONT], Remember::On);
    assert_eq!((files.picture_of(&file), kept(&here)), (None, 0));
}

/// A file that is no picture, or one larger than any, is none.
#[test]
fn a_broken_picture_is_none() {
    let here = Directory::new("pictures-broken");
    let file = here.file("a.pdf");
    let mut viewer = crate::loading::viewer((400, 400));
    shows(&mut viewer, FRONT, document());
    let mut files = window(here.list());
    files.seen(FRONT, &file, 0, Remember::On, none);
    files.settle();
    files.picture(&viewer, [FRONT], Remember::On);
    pictured(&files, &file);
    let place = std::fs::read_dir(here.0.join("state/files.pictures"))
        .expect("it is there")
        .next()
        .expect("one")
        .expect("a file")
        .path();
    let whole = std::fs::read(&place).expect("read");
    let longer = [whole.as_slice(), &[0; 3]].concat();
    let huge = [b"quorra-p".as_slice(), &[0xFF; 4], &[0; 300]].concat();
    for broken in [&whole[..whole.len() - 1], &longer, &huge, &whole[..9], b""] {
        std::fs::write(&place, broken).expect("written");
        assert_eq!(files.picture_of(&file), None);
    }
}
