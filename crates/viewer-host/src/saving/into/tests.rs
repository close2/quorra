//! A save into the open file: what it writes, and each case in which the file is left alone.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a helper that cannot do its part fails the test that called it"
)]

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use pdf_syntax::file::FileBytes;
use viewer_core::Appended;

use super::{AsSaved, Landed, SIDE, SaveTo, Whither, into_the_file, save_update};

const ORIGINAL: &[u8] = b"%PDF-1.7 the producer's";

/// A directory of its own and `form.pdf` in it, opened as a window opens it.
fn a_document(test: &str) -> (PathBuf, PathBuf, FileBytes) {
    let directory = std::env::temp_dir().join(format!("into-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("form.pdf");
    std::fs::write(&document, ORIGINAL).expect("the document");
    let opened = FileBytes::on_disk(&document).expect("opened");
    (directory, document, opened)
}

fn an_update(section: &str) -> Appended {
    let mut whole = ORIGINAL.to_vec();
    whole.extend_from_slice(section.as_bytes());
    Appended::of(whole, ORIGINAL.len())
}

fn save(document: &Path, opened: &FileBytes, section: &str, stands: Option<&AsSaved>) -> Landed {
    save_update(
        document,
        opened,
        &an_update(section),
        SaveTo::IntoTheFile,
        stands,
    )
    .expect("saved")
}

fn read(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).expect("there")).expect("text")
}

fn names_in(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(directory)
        .expect("the directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        })
        .collect();
    names.sort();
    names
}

/// The save beside, said with a reason, and the document as it was.
fn left_alone(landed: &Landed, document: &Path, holds: &str, reason: &str) {
    let Whither::Beside(Some(why)) = &landed.whither else {
        panic!("{landed:?}");
    };
    assert!(why.contains(reason), "{why}");
    assert!(landed.path.ends_with("form.edited.pdf"), "{landed:?}");
    assert_eq!(read(document), holds);
    assert!(landed.stands.is_none());
}

/// Two saves write the producer's bytes and one update, the second in the first's place, and the
/// opened file goes on reading as it was; permissions stand and nothing is left behind.
#[test]
fn a_save_goes_into_the_file_and_the_next_one_in_its_place() {
    let (directory, document, opened) = a_document("twice");
    #[cfg(unix)]
    std::fs::set_permissions(&document, std::fs::Permissions::from_mode(0o640)).expect("set");
    let first = save(&document, &opened, "\none", None);
    assert_eq!(first.whither, Whither::Into);
    assert_eq!(read(&document), "%PDF-1.7 the producer's\none");
    assert_eq!(&*opened.read(0..opened.len()), ORIGINAL);
    let second = save(&document, &opened, "\ntwo", first.stands.as_ref());
    assert_eq!(second.whither, Whither::Into);
    assert_eq!(read(&document), "%PDF-1.7 the producer's\ntwo");
    // What says that the document has a place of its own, asked of the file whose name is gone.
    assert!(opened.metadata().expect("asked").is_some());
    #[cfg(unix)]
    assert_eq!(document.metadata().expect("there").mode() & 0o777, 0o640);
    assert_eq!(names_in(&directory), ["form.pdf"]);
}

/// Killed between the side file and the swap, the document is what it was; the file that is left
/// is taken over by the next save.
#[test]
fn a_save_stopped_before_the_swap_leaves_the_document_and_the_next_one_goes_on() {
    let (directory, document, opened) = a_document("stopped");
    let side = directory.join(format!("form.pdf{SIDE}"));
    let stopped = std::panic::catch_unwind(|| {
        let update = an_update("\nlost");
        let _ = into_the_file(&document, &opened, &update, None, |path| {
            assert_eq!(path, side);
            assert_eq!(read(path), "%PDF-1.7 the producer's\nlost");
            // A kill runs no destructor, so what it leaves is put there by hand below.
            panic!("stopped");
        });
    });
    assert!(stopped.is_err());
    assert_eq!(read(&document), "%PDF-1.7 the producer's");
    std::fs::write(
        &side,
        b"half of a much longer file that a killed program left",
    )
    .expect("left");
    assert_eq!(
        save(&document, &opened, "\nkept", None).whither,
        Whither::Into
    );
    assert_eq!(read(&document), "%PDF-1.7 the producer's\nkept");
    assert_eq!(names_in(&directory), ["form.pdf"]);
}

/// A side file another window is writing is its own.
#[test]
fn a_side_file_in_use_is_not_written_to() {
    let (directory, document, opened) = a_document("in-use");
    let side = directory.join(format!("form.pdf{SIDE}"));
    let held = std::fs::File::create(&side).expect("theirs");
    held.lock().expect("held");
    let landed = save(&document, &opened, "\none", None);
    left_alone(
        &landed,
        &document,
        "%PDF-1.7 the producer's",
        "another window",
    );
    drop(held);
}

/// So is what a link leads to that somebody put at that name.
#[cfg(unix)]
#[test]
fn a_link_in_the_side_files_place_is_not_followed() {
    let (directory, document, opened) = a_document("link-in-the-way");
    let side = directory.join(format!("form.pdf{SIDE}"));
    let elsewhere = directory.join("elsewhere");
    std::fs::write(&elsewhere, b"not ours").expect("written");
    std::os::unix::fs::symlink(&elsewhere, &side).expect("a link");
    let landed = save(&document, &opened, "\ntwo", None);
    assert!(
        matches!(landed.whither, Whither::Beside(Some(_))),
        "{landed:?}"
    );
    assert_eq!(read(&elsewhere), "not ours");
}

/// A file replaced or written to by another program is never written over: neither before the first
/// save nor between two. One that was only given a tag is still the document.
#[test]
fn a_file_somebody_else_changed_is_left_alone() {
    let (directory, document, opened) = a_document("changed");
    let other = directory.join("other");
    std::fs::write(&other, b"their version").expect("written");
    std::fs::rename(&other, &document).expect("put in its place");
    let landed = save(&document, &opened, "\none", None);
    left_alone(&landed, &document, "their version", "another program");

    let (_, document, opened) = a_document("changed-between");
    let first = save(&document, &opened, "\none", None);
    #[cfg(unix)]
    std::fs::set_permissions(&document, std::fs::Permissions::from_mode(0o600)).expect("set");
    let second = save(&document, &opened, "\ntwo", first.stands.as_ref());
    assert_eq!(
        second.whither,
        Whither::Into,
        "its bytes are what they were"
    );
    // Past the tick of the file system's clock in which the save wrote it.
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(&document, b"%PDF-1.7 the producer's\ntw0").expect("theirs, as long");
    let third = save(&document, &opened, "\nthree", second.stands.as_ref());
    left_alone(
        &third,
        &document,
        "%PDF-1.7 the producer's\ntw0",
        "another program",
    );
}

/// The very file written to in place: the producer's bytes are nowhere any more, so no update of
/// them can be written, and that is said.
#[test]
fn a_file_written_to_in_place_is_no_document_an_update_fits() {
    let (directory, document, opened) = a_document("in-place");
    std::fs::write(&document, b"%PDF-1.7 the producer's and more").expect("theirs");
    let refused = save_update(
        &document,
        &opened,
        &an_update("\none"),
        SaveTo::IntoTheFile,
        None,
    )
    .expect_err("nothing to append to");
    assert!(refused.contains("nothing was written"), "{refused}");
    assert_eq!(names_in(&directory), ["form.pdf"]);
}

/// A second name would go on leading to the file as it was.
#[test]
fn a_file_with_a_second_name_is_left_alone() {
    let (directory, document, opened) = a_document("two-names");
    std::fs::hard_link(&document, directory.join("same.pdf")).expect("a second name");
    let landed = save(&document, &opened, "\none", None);
    left_alone(
        &landed,
        &document,
        "%PDF-1.7 the producer's",
        "another name",
    );
}

/// Through a symbolic link the file it leads to is written, and the link stays one.
#[cfg(unix)]
#[test]
fn a_symbolic_link_stays_one_and_its_file_is_written() {
    let (directory, document, _) = a_document("link");
    let link = directory.join("link.pdf");
    std::os::unix::fs::symlink("form.pdf", &link).expect("a link");
    let opened = FileBytes::on_disk(&link).expect("opened");
    let landed = save(&link, &opened, "\none", None);
    assert_eq!(landed.whither, Whither::Into);
    assert_eq!(landed.path, link);
    assert!(link.symlink_metadata().expect("there").is_symlink());
    assert_eq!(read(&document), "%PDF-1.7 the producer's\none");
}

/// A file that may only be read is left alone although its directory could take another; in a
/// directory that takes none nothing is written, and the sentence says both reasons.
#[cfg(unix)]
#[test]
fn a_read_only_file_goes_beside_and_a_read_only_folder_takes_nothing() {
    let mode = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("set");
    };
    let (_, document, opened) = a_document("read-only");
    mode(&document, 0o444);
    let landed = save(&document, &opened, "\none", None);
    left_alone(
        &landed,
        &document,
        "%PDF-1.7 the producer's",
        "may not be written",
    );

    let (directory, document, opened) = a_document("read-only-folder");
    mode(&directory, 0o555);
    let refused = save_update(
        &document,
        &opened,
        &an_update("\none"),
        SaveTo::IntoTheFile,
        None,
    );
    mode(&directory, 0o755);
    let refused = refused.expect_err("nowhere to write");
    assert!(
        refused.contains("cannot write") && refused.contains("beside it"),
        "{refused}"
    );
    assert_eq!(read(&document), "%PDF-1.7 the producer's");
}

/// What somebody attached to the file is on the new one.
#[cfg(unix)]
#[test]
fn what_is_attached_to_the_file_goes_with_it() {
    use rustix::fs::{XattrFlags, getxattr, setxattr};
    let (_, document, opened) = a_document("attached");
    if setxattr(&document, "user.comment", b"mine", XattrFlags::empty()).is_err() {
        return; // This directory's file system keeps none.
    }
    assert_eq!(
        save(&document, &opened, "\none", None).whither,
        Whither::Into
    );
    let mut value = [0_u8; 16];
    let length = getxattr(&document, "user.comment", &mut value[..]).expect("still there");
    assert_eq!(&value[..length], b"mine");
}

/// Beside, where the person has it so, without a reason.
#[test]
fn beside_the_file_is_what_it_always_was() {
    let (_, document, opened) = a_document("beside");
    let update = an_update("\none");
    let landed = save_update(&document, &opened, &update, SaveTo::Beside, None).expect("saved");
    assert_eq!(landed.whither, Whither::Beside(None));
    assert_eq!(read(&document), "%PDF-1.7 the producer's");
    assert_eq!(read(&landed.path), "%PDF-1.7 the producer's\none");
}

/// Windows' own: a program that has the document open and does not let it be deleted or written to
/// keeps it, whichever of the two it refuses, and the person is told that it is held.
#[cfg(windows)]
#[test]
fn a_file_another_program_holds_is_left_alone() {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    for shared in [FILE_SHARE_READ, FILE_SHARE_READ | FILE_SHARE_WRITE] {
        let (directory, document, opened) = a_document(&format!("held-{shared}"));
        let theirs = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(shared)
            .open(&document)
            .expect("theirs");
        let landed = save(&document, &opened, "\none", None);
        left_alone(
            &landed,
            &document,
            "%PDF-1.7 the producer's",
            "another program has it open",
        );
        assert_eq!(names_in(&directory), ["form.edited.pdf", "form.pdf"]);
        drop(theirs);
        let landed = save(&document, &opened, "\ntwo", None);
        assert_eq!(landed.whither, Whither::Into);
    }
}

/// The access list, the stream that says where a file came from and the attributes are on the new file.
/// One that is read-only is left alone.
#[cfg(windows)]
#[test]
fn what_windows_keeps_of_a_file_goes_with_it() {
    use std::os::windows::fs::MetadataExt as _;
    use windows_sandbox::{Guard, Guarded};
    const FILE_ATTRIBUTE_HIDDEN: u32 = 2;
    let (directory, document, _) = a_document("carried");
    let mark = directory.join("form.pdf:Zone.Identifier");
    std::fs::write(&mark, b"[ZoneTransfer]\r\nZoneId=3\r\n").expect("a mark");
    for (program, words) in [
        // The guests of this machine, who are nobody here.
        ("icacls", &["/deny", "*S-1-5-32-546:(R)", "/Q"][..]),
        ("attrib", &["+H"][..]),
    ] {
        let mut command = std::process::Command::new(program);
        let ran = if program == "attrib" {
            command.args(words).arg(&document).status()
        } else {
            command.arg(&document).args(words).status()
        };
        assert!(ran.expect("it runs").success(), "{program}");
    }
    let list = |path: &Path| {
        let file = std::fs::File::open(path).expect("opened");
        Guarded::of(&file, Guard::AccessList).expect("read")
    };
    let before = list(&document);
    let opened = FileBytes::on_disk(&document).expect("opened");
    let landed = save(&document, &opened, "\none", None);
    assert_eq!(landed.whither, Whither::Into);
    assert!(list(&document).says_as(&before).expect("compared"));
    assert_eq!(read(&mark), "[ZoneTransfer]\r\nZoneId=3\r\n");
    let attributes = document.metadata().expect("there").file_attributes();
    assert_ne!(attributes & FILE_ATTRIBUTE_HIDDEN, 0);

    let (_, document, opened) = a_document("read-only");
    let mut only_read = document.metadata().expect("there").permissions();
    only_read.set_readonly(true);
    std::fs::set_permissions(&document, only_read).expect("set");
    let landed = save(&document, &opened, "\none", None);
    left_alone(
        &landed,
        &document,
        "%PDF-1.7 the producer's",
        "may not be written",
    );
}
