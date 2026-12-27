//! What a commit leaves on the disk, and what a mount serves while another program writes into
//! the document — review 2395's F06, F07 and F17, each written failing first.
//!
//! - **F06**: a commit killed while it writes leaves nothing beside the document, and a temporary
//!   name a dead commit left is removed by the next commit (ADR 4207).
//! - **F07**: the replacement keeps the document's group, its POSIX ACL and its extended
//!   attributes (ADR 4208).
//! - **F17**: an answer the worker read while the document was written into in place is not
//!   served, and the next operation serves the document as it is then (ADR 4209).
//!
//! Linux only: the file system's attributes and `/proc/<pid>/fd` are what is being tested.
#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pdf_vfs::generation::{Backing as _, FileBacking};
use pdf_vfs::worker::{Answer, InProcessWorkers, Query, Worker, WorkerError, Workers};
use pdf_vfs::{Config, Errno, Vfs};

/// A document of these objects, numbered from 1 in order, the first being the catalog, with
/// ISO 32000-2 §7.5.4's cross-reference table and §7.5.5's trailer.
fn built(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(table.as_bytes());
    out
}

/// One page and one embedded file, §7.11.4's, named `name` and holding `data`.
fn filed(name: &str, data: &str) -> Vec<u8> {
    built(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [({name}) 4 0 R] \
             >> >> >>"
        ),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> >>"),
        format!("<< /Type /Filespec /UF ({name}) /EF << /F 5 0 R >> >>"),
        format!(
            "<< /Type /EmbeddedFile /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        ),
    ])
}

/// A directory of its own for one test, emptied first.
fn directory(test: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pdf-vfs-{test}"));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    // The path a descriptor's link shows, which the killed commit's watcher compares with.
    std::fs::canonicalize(&directory).expect("canonical")
}

/// What `directory` holds, by name, sorted.
fn held(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("listed")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn mounted(document: &Path) -> Vfs {
    Vfs::new(
        Box::new(FileBacking::new(document)),
        Box::new(InProcessWorkers),
        Config::default(),
    )
}

/// The environment variable that turns this test binary into the process that is killed.
const KILLED: &str = "PDF_VFS_COMMIT_TO_BE_KILLED";

/// The file size, in bytes, past which the committing child is killed: far below the update it
/// writes, and far above the document it reads first.
const KILLED_PAST: u64 = 1 << 20;

/// F06: a commit killed while it writes. The child limits the size of a file it may write
/// (`RLIMIT_FSIZE`) below the update it then commits, and leaves `SIGXFSZ` at its default
/// action, so the kernel kills it inside the replacement's `write` — with the replacement open in
/// the document's directory, every time, rather than whenever a parent polling its descriptors
/// happened to look (review 2488's X02, ADR 4388). Afterwards the directory holds the document
/// and nothing else, and the document is the old one.
#[test]
fn a_commit_killed_while_it_writes_leaves_nothing_beside_the_document() {
    use std::os::unix::process::ExitStatusExt as _;

    if let Some(document) = std::env::var_os(KILLED) {
        let backing = FileBacking::new(PathBuf::from(document));
        let from = backing.generation().expect("keyed");
        let mut update = std::fs::read(backing.path()).expect("read");
        update.resize(update.len().saturating_add(4 << 20), b'%');
        let limit = |most| rustix::process::Rlimit {
            current: Some(most),
            maximum: Some(most),
        };
        rustix::process::setrlimit(rustix::process::Resource::Core, limit(0))
            .expect("no core file");
        rustix::process::setrlimit(rustix::process::Resource::Fsize, limit(KILLED_PAST))
            .expect("the size limit");
        let _ = backing.commit_over(&from, &update, &|_| Ok(()));
        return;
    }
    let directory = directory("f06-killed");
    let document = directory.join("killed.pdf");
    let original = filed("a.txt", "AAAA");
    assert!(
        original.len() < 1 << 16,
        "the document is far below the limit"
    );
    std::fs::write(&document, &original).expect("written");

    let status = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args([
            "--exact",
            "a_commit_killed_while_it_writes_leaves_nothing_beside_the_document",
            "--nocapture",
        ])
        .env(KILLED, &document)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("the committing process");
    assert_eq!(
        status.signal(),
        Some(libc::SIGXFSZ),
        "the child was killed by the size limit inside its write: {status:?}"
    );

    assert_eq!(
        held(&directory),
        ["killed.pdf"],
        "a killed commit left a file"
    );
    assert_eq!(
        std::fs::read(&document).expect("read"),
        original,
        "a commit killed before its rename leaves the old document"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// F06's second half: a temporary name a dead commit left — here planted, as a process killed
/// between naming its file and renaming it would leave it — is removed by the next commit of the
/// same document, and a name that only resembles one is not.
#[test]
fn a_leftover_temporary_name_is_removed_by_the_next_commit() {
    let directory = directory("f06-swept");
    let document = directory.join("swept.pdf");
    std::fs::write(&document, filed("a.txt", "AAAA")).expect("written");
    let leftover = directory.join(".swept.pdf.pdfvfs-4194305-0");
    let resembling = directory.join(".swept.pdf.pdfvfs-notes");
    std::fs::write(&leftover, b"half a document").expect("planted");
    std::fs::write(&resembling, b"somebody's").expect("planted");

    mounted(&document)
        .write("/attachments/b.txt", b"2")
        .expect("committed");
    assert_eq!(
        held(&directory),
        [".swept.pdf.pdfvfs-notes", "swept.pdf"],
        "the leftover stays, or the resembling name went"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// `system.posix_acl_access`'s value: version 2, then (tag, permissions, identifier) entries in
/// tag order — the owner `rw-`, the user `nobody` `r--`, the group `r--`, the mask `r--`, the
/// others nothing. The layout is the kernel's `posix_acl_xattr_header`.
fn an_acl() -> Vec<u8> {
    const UNDEFINED: u32 = u32::MAX;
    let mut value = 2_u32.to_le_bytes().to_vec();
    for (tag, permissions, identifier) in [
        (0x01_u16, 6_u16, UNDEFINED),
        (0x02, 4, 65_534),
        (0x04, 4, UNDEFINED),
        (0x10, 4, UNDEFINED),
        (0x20, 0, UNDEFINED),
    ] {
        value.extend_from_slice(&tag.to_le_bytes());
        value.extend_from_slice(&permissions.to_le_bytes());
        value.extend_from_slice(&identifier.to_le_bytes());
    }
    value
}

/// An extended attribute of the file at `path`.
fn attribute(path: &Path, name: &str) -> Vec<u8> {
    let mut value = vec![0_u8; 4096];
    let length = rustix::fs::getxattr(path, name, value.as_mut_slice())
        .unwrap_or_else(|error| panic!("{name} of {}: {error}", path.display()));
    value.truncate(length);
    value
}

/// The variable whose presence accepts a run by a process of one group only, in which the
/// group's keeping is not judged.
const ONE_GROUP: &str = "PDFVIEWER_VFS_ONE_GROUP";

/// A group this process belongs to besides the one a new file is given, if it has one.
fn another_group(given: u32) -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").expect("status");
    status
        .lines()
        .find_map(|line| line.strip_prefix("Groups:"))?
        .split_whitespace()
        .filter_map(|group| group.parse().ok())
        .find(|group| *group != given)
}

/// F07: the replacement is given the document's group, its ACL, its extended attribute and its
/// mode.
#[test]
fn the_replacement_keeps_the_group_the_acl_and_the_extended_attributes() {
    let directory = directory("f07-kept");
    let document = directory.join("kept.pdf");
    std::fs::write(&document, filed("a.txt", "AAAA")).expect("written");
    let given = std::fs::metadata(&document).expect("stat").gid();
    let group = another_group(given);
    if let Some(group) = group {
        std::os::unix::fs::chown(&document, None, Some(group)).expect("a group of ours");
    } else {
        // A new file is given `given` whatever the commit does, so with no other group the
        // assertion on the group below holds unmade: that fails here unless it is accepted by
        // name, and is said either way (ADR 8117).
        assert!(
            std::env::var_os(ONE_GROUP).is_some(),
            "this process belongs to one group only, so a kept group cannot be told from a given \
             one; run it as a member of a second group, or set {ONE_GROUP}=1 to accept a run \
             that does not judge it"
        );
        println!(
            "not judged: the group's keeping, since {ONE_GROUP} accepts a process of one group"
        );
    }
    rustix::fs::setxattr(
        &document,
        "user.quorra.origin",
        b"kept across a commit",
        rustix::fs::XattrFlags::empty(),
    )
    .expect("a user attribute");
    rustix::fs::setxattr(
        &document,
        "system.posix_acl_access",
        &an_acl(),
        rustix::fs::XattrFlags::empty(),
    )
    .expect("an access ACL");
    std::fs::set_permissions(&document, std::fs::Permissions::from_mode(0o640)).expect("a mode");
    let acl = attribute(&document, "system.posix_acl_access");
    let before = std::fs::metadata(&document).expect("stat");

    mounted(&document)
        .write("/attachments/b.txt", b"2")
        .expect("committed");

    let after = std::fs::metadata(&document).expect("stat");
    assert_ne!(
        after.ino(),
        before.ino(),
        "the commit did not replace the file"
    );
    assert_eq!(after.gid(), before.gid(), "the group was not kept");
    assert_eq!(after.mode() & 0o7777, before.mode() & 0o7777, "the mode");
    assert_eq!(
        attribute(&document, "user.quorra.origin"),
        b"kept across a commit"
    );
    assert_eq!(attribute(&document, "system.posix_acl_access"), acl);
    let _ = std::fs::remove_dir_all(&directory);
}

/// Workers whose answer to the first request for an embedded file is read while another
/// program writes a different document into the same file, in place.
#[derive(Debug)]
struct WrittenInto {
    document: PathBuf,
    with: Vec<u8>,
    done: Arc<AtomicBool>,
}

impl Workers for WrittenInto {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(WritesInto {
            inner: InProcessWorkers.spawn(bytes, password, policy, budget)?,
            document: self.document.clone(),
            with: self.with.clone(),
            done: Arc::clone(&self.done),
        }))
    }
}

#[derive(Debug)]
struct WritesInto {
    inner: Box<dyn Worker>,
    document: PathBuf,
    with: Vec<u8>,
    done: Arc<AtomicBool>,
}

impl Worker for WritesInto {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        if matches!(query, Query::ExtractAttachment { .. })
            && !self.done.swap(true, Ordering::SeqCst)
        {
            // `fs::write` truncates the file it opens: the same inode, new bytes.
            std::fs::write(&self.document, &self.with).expect("written in place");
        }
        self.inner.ask(query)
    }

    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.inner.ask_consented(query)
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }
}

/// F17: the embedded file is read while the document is written into. The two documents have
/// one layout and differ in the file's four bytes, so the worker's earlier reading of the
/// cross-reference table still finds the stream, now holding the other document's bytes — an
/// answer that the generation's key does not describe. It is not served; the next read serves
/// the new document under the new document's key.
#[test]
fn an_answer_read_while_the_document_is_written_into_is_not_served() {
    let directory = directory("f17-in-place");
    let document = directory.join("rewritten.pdf");
    std::fs::write(&document, filed("a.txt", "AAAA")).expect("written");
    // Back in time, so that the write in place cannot land on the same tick of the clock.
    std::fs::File::options()
        .write(true)
        .open(&document)
        .expect("opened")
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
        .expect("dated");
    let inode = std::fs::metadata(&document).expect("stat").ino();
    let vfs = Vfs::new(
        Box::new(FileBacking::new(&document)),
        Box::new(WrittenInto {
            document: document.clone(),
            with: filed("a.txt", "BBBB"),
            done: Arc::new(AtomicBool::new(false)),
        }),
        Config::default(),
    );
    let served = vfs.generation().expect("keyed");

    match vfs.open("/attachments/a.txt") {
        Err(error) => assert_eq!(error.errno(), Errno::Stale, "{error}"),
        Ok(handle) => panic!(
            "served {:?} under the generation {:?}, read before the write",
            String::from_utf8_lossy(handle.read(0, 16)),
            handle.generation()
        ),
    }
    assert_eq!(
        std::fs::metadata(&document).expect("stat").ino(),
        inode,
        "the write was not in place"
    );
    let handle = vfs.open("/attachments/a.txt").expect("read again");
    assert_eq!(handle.read(0, 16), b"BBBB");
    assert_ne!(handle.generation(), served);
    let _ = std::fs::remove_dir_all(&directory);
}

/// Review 3208's B15: another program holding the document's lock holds up the write that needs
/// it and nothing else, for a stated time, and the refusal names the lock.
#[test]
fn a_lock_another_program_holds_stops_one_write_and_no_reading() {
    let directory = directory("held-lock");
    let document = directory.join("d.pdf");
    let bytes =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"))
            .expect("a committed document");
    std::fs::write(&document, &bytes).expect("written");
    let other = std::fs::File::open(&document).expect("opened by another program");
    other.lock().expect("locked by it");

    let vfs = Arc::new(mounted(&document));
    assert_eq!(vfs.pages().expect("counted"), 5);
    let (sent, removed) = std::sync::mpsc::channel();
    let deleting = Arc::clone(&vfs);
    std::thread::spawn(move || {
        let _ = sent.send(deleting.remove("/pages/0002.pdf"));
    });
    std::thread::sleep(std::time::Duration::from_millis(500));
    let (sent, read) = std::sync::mpsc::channel();
    let reading = Arc::clone(&vfs);
    std::thread::spawn(move || {
        let listed = reading.list("/pages").map(|entries| entries.len());
        let _ = sent.send((listed, reading.stat("/text/0001.txt").is_ok()));
    });
    let (listed, stated) = read
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("a listing and a read go on while the write waits");
    assert_eq!((listed.expect("listed"), stated), (5, true));

    let refused = removed
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the write is answered")
        .expect_err("nothing was written");
    assert!(refused.to_string().contains("lock"), "{refused}");
    assert_eq!(std::fs::read(&document).expect("read"), bytes);

    // Let go, and the same delete goes through.
    drop(other);
    assert_eq!(vfs.remove("/pages/0002.pdf").expect("deleted").pages, 4);
    let _ = std::fs::remove_dir_all(&directory);
}

/// While a write waits for another program's lock the mount goes on, and so may the write: a
/// second close of the same file waits beside the first and files nothing twice, and what is
/// written meanwhile is filed by the close that follows it, never dropped (ADR 10484).
#[test]
fn a_write_that_waits_for_a_lock_is_filed_once_and_whole() {
    let directory = directory("waited-lock");
    let document = directory.join("d.pdf");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
        &document,
    )
    .expect("a committed document");
    let other = std::fs::File::open(&document).expect("opened by another program");
    other.lock().expect("locked by it");
    let vfs = Arc::new(Vfs::new(
        Box::new(FileBacking::new(&document)),
        Box::new(InProcessWorkers),
        Config {
            lock_wait: std::time::Duration::from_secs(60),
            ..Config::default()
        },
    ));
    let id = vfs.create("/attachments/note.txt").expect("begun");
    vfs.write_at(id, 0, b"half").expect("staged");
    let closes: Vec<_> = (0..2)
        .map(|_| {
            let vfs = Arc::clone(&vfs);
            std::thread::spawn(move || vfs.flush(id))
        })
        .collect();
    std::thread::sleep(std::time::Duration::from_millis(500));
    vfs.write_at(id, 4, b" and half")
        .expect("staged while the close waits");
    drop(other);
    for close in closes {
        close
            .join()
            .expect("joined")
            .expect("both closes are answered");
    }
    vfs.flush(id).expect("the close after the last bytes");
    assert!(vfs.release(id).is_none(), "nothing written is left out");
    assert_eq!(
        vfs.open("/attachments/note.txt").expect("filed").bytes(),
        b"half and half"
    );
    assert_eq!(vfs.list("/attachments").expect("listed").len(), 1);
    let _ = std::fs::remove_dir_all(&directory);
}

/// The document replaced by another program while a write waits for its lock: the write is of a
/// document that is gone, so it is refused, and what the other program put there stands.
#[test]
fn a_document_replaced_while_a_write_waits_is_not_written_over() {
    let directory = directory("replaced-while-waiting");
    let document = directory.join("d.pdf");
    let note = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    std::fs::copy(&note, &document).expect("a committed document");
    let other = std::fs::File::open(&document).expect("opened by another program");
    other.lock().expect("locked by it");
    let vfs = Arc::new(Vfs::new(
        Box::new(FileBacking::new(&document)),
        Box::new(InProcessWorkers),
        Config {
            lock_wait: std::time::Duration::from_secs(60),
            ..Config::default()
        },
    ));
    let id = vfs.create("/attachments/note.txt").expect("begun");
    vfs.write_at(id, 0, b"a note").expect("staged");
    let closing = {
        let vfs = Arc::clone(&vfs);
        std::thread::spawn(move || vfs.flush(id))
    };
    std::thread::sleep(std::time::Duration::from_millis(500));
    let mut theirs = std::fs::read(&note).expect("read");
    theirs.extend_from_slice(b"\n% theirs\n");
    let beside = directory.join("theirs.pdf");
    std::fs::write(&beside, &theirs).expect("written");
    std::fs::rename(&beside, &document).expect("renamed over");
    let refused = closing.join().expect("joined").expect_err("not theirs");
    assert_eq!(refused.errno(), Errno::Stale, "{refused}");
    assert_eq!(std::fs::read(&document).expect("read"), theirs);
    assert!(vfs.release(id).is_some(), "said to be abandoned");
    let _ = std::fs::remove_dir_all(&directory);
}
