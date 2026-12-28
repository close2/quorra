//! The FUSE face driven the way a kernel drives it, with no kernel and no mount.
//!
//! **A mount in a gate is a different question from a mount by hand**, and this file is the first
//! of the two. `fuser`'s pure-Rust path asks the kernel for `/dev/fuse` and runs `fusermount3` to
//! attach it, so a gate that mounted would be measuring the machine's kernel configuration, its
//! `fuse` group membership and `/etc/fuse.conf` — none of which is a property of this tree, and
//! any of which turns the gate into a coin toss (the same argument `viewer-ffi`'s C-compiler gate
//! makes for skipping). So what is held here is everything between the kernel's verb and the
//! core's answer:
//!
//! - the inode table, which is the one piece of state a FUSE face has that a core does not;
//! - `lookup`, `getattr` and `readdir` over RFC 0003 section 4's tree;
//! - `open`/`read`, and RFC 0003 section 5.4's rule that an open file keeps its generation;
//! - `create`/`write`/`flush`/`release`, which is what `cp` into a mount *is*, with §7.5.6's
//!   prefix property read off the file afterwards;
//! - every refusal RFC 0003 section 5.3 argues for, as the `errno` the kernel is handed.
//!
//! What is *not* held here is `fuser`'s wire format: the reply objects can only be made by a FUSE
//! session that has a channel. The one thing that could be checked without one is the table that
//! turns a [`pdf_vfs::Errno`] into a `fuser::Errno`, and that is checked in `kernel.rs`'s own unit
//! tests, exhaustively, against the numbers the core states.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture's object numbers are sums of a handful of small counts"
)]

use std::sync::{Arc, Mutex};

use pdf_fuse::{Face, ROOT};
use pdf_vfs::layout::Kind;
use pdf_vfs::worker::InProcessWorkers;
use pdf_vfs::{Config, Errno, MemoryBacking, Vfs};

/// A specification, which every checkout has once the `doc/specs` submodule is checked out.
fn committed(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name)
}

/// The five-page annex, which has an outline and §12.4.2 labels.
const FIVE_PAGES: &str = "PDF20_AN001-BPC.pdf";
/// The fourteen-page annex about associated files.
const FOURTEEN_PAGES: &str = "PDF20_AN002-AF.pdf";

/// A backing the test and the face both hold, so that "what reached the file" is readable here.
#[derive(Debug)]
struct SharedBacking(Arc<MemoryBacking>);

impl pdf_vfs::generation::Backing for SharedBacking {
    fn generation(&self) -> std::io::Result<pdf_vfs::generation::Generation> {
        self.0.generation()
    }
    fn bytes(&self) -> std::io::Result<pdf_syntax::FileBytes> {
        self.0.bytes()
    }
    fn describe(&self) -> String {
        self.0.describe()
    }
    fn commit(&self, bytes: &[u8]) -> std::io::Result<()> {
        self.0.commit(bytes)
    }
}

/// Everything the face logged, which is where RFC 0003 section 5.3's sentences go.
type Journal = Arc<Mutex<Vec<String>>>;

/// A face over a committed document, with its backing and its log.
fn mounted(name: &str) -> (Arc<MemoryBacking>, Face, Journal) {
    let bytes = std::fs::read(committed(name)).expect("a committed document");
    let backing = Arc::new(MemoryBacking::new(name, bytes));
    let journal: Journal = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&journal);
    let face = Face::new(
        Vfs::new(
            Box::new(SharedBacking(Arc::clone(&backing))),
            Box::new(InProcessWorkers),
            Config::default(),
        ),
        Box::new(move |sentence: &str| {
            sink.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(sentence.to_owned());
        }),
    );
    (backing, face, journal)
}

/// The whole document, as it is on the backing right now.
fn on_disk(backing: &MemoryBacking) -> Vec<u8> {
    use pdf_vfs::generation::Backing as _;
    let bytes = backing.bytes().expect("the backing reads");
    bytes.read(0..bytes.len()).into_owned()
}

/// The names one directory holds, sorted.
fn names(face: &Face, ino: u64) -> Vec<String> {
    let mut out: Vec<String> = face
        .readdir(ino)
        .expect("a directory")
        .into_iter()
        .map(|node| {
            node.path
                .rsplit_once('/')
                .map_or(node.path.clone(), |(_, name)| name.to_owned())
        })
        .collect();
    out.sort();
    out
}

/// Walks a path from the root the way the kernel does: one `lookup` per component.
fn walk(face: &Face, path: &str) -> Result<pdf_fuse::Node, Errno> {
    let mut ino = ROOT;
    let mut node = face.getattr(ROOT)?;
    for component in path.split('/').filter(|part| !part.is_empty()) {
        node = face.lookup(ino, component)?;
        ino = node.ino;
    }
    Ok(node)
}

/// The root is RFC 0003 section 4's six directories, and every inode is its own.
#[test]
fn the_root_is_the_layouts_own_tree_and_every_name_keeps_its_number() {
    let (_backing, face, _log) = mounted(FIVE_PAGES);
    assert_eq!(
        names(&face, ROOT),
        vec!["attachments", "images", "meta", "pages", "renders", "text"]
    );
    let root = face.getattr(ROOT).expect("the root stats");
    assert_eq!(root.kind, Kind::Directory);
    assert_eq!(root.ino, ROOT);

    // One inode per path, stable for the life of the mount and never shared between two names —
    // which is the whole of what a POSIX inode promises and the most a tree of *positions* can
    // honestly give (`pdf_fuse`'s own module comment has the argument).
    let first = face.lookup(ROOT, "pages").expect("pages/").ino;
    assert_eq!(face.lookup(ROOT, "pages").expect("again").ino, first);
    let mut seen = std::collections::BTreeSet::new();
    for name in names(&face, ROOT) {
        assert!(
            seen.insert(face.lookup(ROOT, &name).expect("a directory").ino),
            "{name} shares an inode with something else"
        );
    }
    assert!(!seen.contains(&ROOT), "nothing else is the root");
}

/// A page out of the mount: `stat` states its true size, and a read is the core's own bytes.
///
/// RFC 0003 section 5.5's rule is what makes this a test rather than a demonstration — "no
/// virtual file is stat'd before it is generated" — because the kernel clamps a read at the size
/// a `stat` gave it, so a size that is not the file's length truncates every page.
#[test]
fn a_page_states_its_true_size_and_reads_back_in_pieces() {
    let (_backing, face, _log) = mounted(FIVE_PAGES);
    let node = walk(&face, "/pages/0003.pdf").expect("the third page");
    assert_eq!(node.kind, Kind::File);
    let size = node.size.expect("a file states a size");
    assert!(size > 0);

    let handle = face.open(node.ino, false).expect("opens");
    let whole = face.read(handle, 0, u32::MAX).expect("reads");
    assert_eq!(u64::try_from(whole.len()).expect("fits"), size);
    assert!(whole.starts_with(b"%PDF-"), "a page out of pages/ is a PDF");

    // A short read at the end and an empty one past it, which is what `read(2)` does.
    let head = face.read(handle, 0, 16).expect("reads");
    assert_eq!(head, whole.get(..16).expect("long enough"));
    let tail = face
        .read(handle, size.saturating_sub(4), 64)
        .expect("reads the end");
    assert_eq!(tail.len(), 4);
    assert_eq!(
        face.read(handle, size, 16).expect("past the end"),
        [] as [u8; 0]
    );
    face.release(handle);

    // A handle this mount did not hand out is `ENOENT` rather than somebody else's file.
    assert_eq!(face.read(handle, 0, 8), Err(Errno::NoSuchFile));
}

/// An open file keeps the generation it was opened under, whatever happens to the document.
///
/// RFC 0003 section 5.4, and the reason [`pdf_vfs::Handle`] holds bytes rather than a path: "No
/// reader ever receives a splice of two generations."
#[test]
fn an_open_file_survives_the_document_being_replaced_underneath_it() {
    let (backing, face, _log) = mounted(FIVE_PAGES);
    let node = walk(&face, "/text/0002.txt").expect("page two's text");
    let handle = face.open(node.ino, false).expect("opens");
    let before = face.read(handle, 0, u32::MAX).expect("reads");

    backing.replace(std::fs::read(committed(FOURTEEN_PAGES)).expect("a document"));

    assert_eq!(
        face.read(handle, 0, u32::MAX).expect("still reads"),
        before,
        "the bytes are the generation's, and that generation is gone"
    );
    // And the next open sees the new document: fourteen pages where there were five.
    assert_eq!(
        names(&face, walk(&face, "/pages").expect("pages/").ino).len(),
        14
    );
    face.release(handle);
}

/// `cp` into `attachments/`, verb by verb: create, write, flush, release.
///
/// The four the kernel actually sends, in the order it sends them, with §7.5.6's prefix property
/// read off the file after the commit — "changes shall be appended to the end of the file,
/// leaving its original contents intact".
#[test]
fn copying_a_file_into_attachments_is_create_write_flush_release() {
    let (backing, face, log) = mounted(FIVE_PAGES);
    let before = on_disk(&backing);
    let directory = walk(&face, "/attachments").expect("attachments/").ino;
    let payload = b"the bytes a person copied in\n";

    let (node, handle) = face.create(directory, "note.txt").expect("created");
    assert_eq!(node.size, Some(0));
    assert!(node.writable);
    assert_eq!(
        face.write(handle, 0, payload).expect("written"),
        u32::try_from(payload.len()).expect("fits")
    );

    // The staged write is in the tree and not in the document — which is what makes `cp` work,
    // because every copying tool stats what it has just written.
    assert_eq!(
        face.getattr(node.ino).expect("stat").size,
        Some(u64::try_from(payload.len()).expect("fits"))
    );
    assert_eq!(on_disk(&backing), before, "and nothing is in the document");

    face.flush(handle).expect("committed");
    let after = on_disk(&backing);
    assert!(after.len() > before.len());
    assert_eq!(&after[..before.len()], &before[..], "§7.5.6's prefix");
    face.release(handle);

    // Read it back through the tree, the way a second program would.
    let node = walk(&face, "/attachments/note.txt").expect("the embedded file");
    let handle = face.open(node.ino, false).expect("opens");
    assert_eq!(face.read(handle, 0, u32::MAX).expect("reads"), payload);
    face.release(handle);
    assert!(
        log.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty(),
        "a copy that worked has nothing to say"
    );

    // And out again. RFC 0003 section 5.3 insists §7.5.6's one consequence be said where a
    // person deletes — "[a] deleted page or attachment is unreferenced, not erased" — and a
    // mount's only place to say it is this log.
    face.unlink(directory, "note.txt").expect("removed");
    // Snapshotted before the lookup below, which is *meant* to fail and would log its own
    // `ENOENT` into the same journal.
    let said = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .join("\n");
    assert_eq!(walk(&face, "/attachments/note.txt"), Err(Errno::NoSuchFile));
    assert!(said.contains("§7.5.6"), "{said}");
    assert!(said.contains("note.txt"), "{said}");
}

/// A write the kernel never flushes: nothing is committed, and the face says so.
///
/// RFC 0003 section 5.4 is why `release` is where this is noticed and not where it is decided:
/// "`release` reaches nobody, which is why it is only cleanup".
#[test]
fn a_write_that_is_released_without_a_flush_says_nothing_was_committed() {
    let (backing, face, log) = mounted(FIVE_PAGES);
    let before = on_disk(&backing);
    let directory = walk(&face, "/attachments").expect("attachments/").ino;

    let (node, handle) = face.create(directory, "half.txt").expect("created");
    face.write(handle, 0, b"half a file").expect("written");
    face.truncate(handle, 4).expect("truncated");
    assert_eq!(face.getattr(node.ino).expect("stat").size, Some(4));
    face.release(handle);

    assert_eq!(on_disk(&backing), before, "the document is untouched");
    assert_eq!(walk(&face, "/attachments/half.txt"), Err(Errno::NoSuchFile));
    let said = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .join("\n");
    assert!(said.contains("nothing was committed"), "{said}");
}

/// A page inserted through the mount, and the renumbering the next listing shows.
#[test]
fn a_document_copied_into_pages_inserts_at_the_names_position() {
    let (backing, face, _log) = mounted(FIVE_PAGES);
    let before = on_disk(&backing);
    let other = std::fs::read(committed(FOURTEEN_PAGES)).expect("a committed document");
    let directory = walk(&face, "/pages").expect("pages/").ino;
    assert_eq!(names(&face, directory).len(), 5);

    let (_node, handle) = face.create(directory, "0004.pdf").expect("created");
    let mut at = 0_u64;
    // In pieces, because that is how the kernel delivers a copy of any size.
    for chunk in other.chunks(4096) {
        let written = face.write(handle, at, chunk).expect("written");
        at = at.saturating_add(u64::from(written));
    }
    face.flush(handle).expect("committed");
    face.release(handle);

    assert_eq!(names(&face, directory).len(), 19);
    let after = on_disk(&backing);
    assert_eq!(&after[..before.len()], &before[..], "§7.5.6's prefix");

    // And a page deleted, which is `rm`.
    face.unlink(directory, "0001.pdf").expect("deleted");
    assert_eq!(names(&face, directory).len(), 18);
}

/// Every refusal RFC 0003 section 5.3 argues for, as the `errno` the kernel is handed — and the
/// sentence beside it, which is the half FUSE has no room for.
#[test]
fn the_refusals_reach_the_kernel_as_numbers_and_the_log_as_sentences() {
    let (_backing, face, log) = mounted(FIVE_PAGES);
    let cases = [
        // Derived artefacts: a read-only view of something else.
        ("/renders/150dpi", "0001.png", Errno::ReadOnly),
        ("/meta", "xmp.xml", Errno::ReadOnly),
        ("/meta", "outline.json", Errno::ReadOnly),
        // Semantic refusals: this program will not do it.
        ("/text", "0001.txt", Errno::OperationNotPermitted),
        ("/images/0001", "01.png", Errno::OperationNotPermitted),
    ];
    for (directory, name, expected) in cases {
        let parent = walk(&face, directory).expect(directory).ino;
        let outcome = face.create(parent, name);
        assert!(
            matches!(outcome, Err(error) if error == expected),
            "{directory}/{name}: {:?}",
            outcome.map(|(node, _)| node.path)
        );
    }

    // A rename is RFC 0003 section 5.3's first refusal, whatever it names.
    let pages = walk(&face, "/pages").expect("pages/").ino;
    assert_eq!(
        face.rename(pages, "0001.pdf", pages, "0002.pdf"),
        Errno::OperationNotPermitted
    );
    // And a directory of the caller's own is not a thing this tree has.
    assert_eq!(face.mkdir(ROOT, "mine"), Errno::OperationNotPermitted);

    // Every one of them said why, because FUSE hands the caller a number and nothing else.
    let said = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(said.len() >= 7, "{said:?}");
    for sentence in &said {
        assert!(
            sentence.contains('E'),
            "a refusal's log line names its errno: {sentence}"
        );
    }
}

/// Names the kernel can send that this tree cannot hold.
#[test]
fn a_name_with_a_solidus_and_an_inode_nobody_handed_out() {
    let (_backing, face, _log) = mounted(FIVE_PAGES);
    assert_eq!(face.lookup(ROOT, "pages/0001.pdf"), Err(Errno::Invalid));
    assert_eq!(face.lookup(ROOT, ""), Err(Errno::Invalid));
    assert_eq!(face.getattr(9_999_999), Err(Errno::NoSuchFile));
    assert_eq!(face.readdir(9_999_999), Err(Errno::NoSuchFile));
    assert_eq!(face.lookup(ROOT, "fonts"), Err(Errno::NoSuchFile));
}

/// The invalidation thread's question, answered by the generation key and nothing else.
///
/// RFC 0003 section 5.4 puts the notifications in a separate task; what that task needs from the
/// face is *whether to send any*, and this is that.
#[test]
fn the_notifier_is_told_exactly_when_the_document_changed() {
    let (backing, face, _log) = mounted(FIVE_PAGES);
    let first = face.changed_since(None).expect("a first key").key;
    assert!(
        face.changed_since(Some(first)).is_none(),
        "an unchanged document is nothing to invalidate"
    );

    // The names the thread would invalidate are the ones this mount has handed out, each under
    // the directory it is in.
    walk(&face, "/pages/0002.pdf").expect("a page");
    let known = face.known();
    assert!(
        known
            .iter()
            .any(|(_, _, name)| name == "0002.pdf" || name == "pages"),
        "{known:?}"
    );
    assert!(
        known.iter().all(|(parent, ino, _)| *parent != *ino),
        "nothing is its own parent"
    );

    backing.replace(std::fs::read(committed(FOURTEEN_PAGES)).expect("a document"));
    let second = face
        .changed_since(Some(first))
        .expect("the document changed")
        .key;
    assert_ne!(first, second);
    assert!(face.changed_since(Some(second)).is_none());
}

/// `cp` onto a name that already exists, which RFC 0003 section 5.2 (as A1532 amended it) makes a
/// replacement of that page.
///
/// **Every one of these assertions is a defect a real kernel found and no test here had**, and
/// the reason is one sentence: `cp(1)` does not issue `create` for a name that exists. It issues
/// `openat(…, O_WRONLY|O_TRUNC)` and then `write(2)` — and this face answered that with a *read*
/// handle, so `cp new.pdf mnt/pages/0004.pdf`, the example RFC 0003 section 5.2 leads with, could
/// not be done at all: the first byte came back `EPERM`. `strace` has it verbatim in ADR
/// 0864.
///
/// So the three shapes are held here together, because they are one decision:
///
/// - a write-intent `open` on a name the layout says a write *means* something at stages that
///   write, exactly as `create` does;
/// - a write-intent `open` on a derived file refuses **at the open**, with the sentence RFC 0003
///   section 5.3 wrote for it — which is where a program looks for it, and is what a *new* name in
///   the same directory had always done;
/// - the kernel's own `O_TRUNC`, which arrives as a `setattr` of size zero carrying **no file
///   handle** (`fuser` does not negotiate `FUSE_ATOMIC_O_TRUNC`), reaches the write in flight
///   rather than being accepted and ignored.
#[test]
fn a_write_open_on_a_name_that_exists_is_the_verb_cp_actually_uses() {
    let (backing, face, log) = mounted(FIVE_PAGES);
    let before = on_disk(&backing);
    let page = walk(&face, "/pages/0002.pdf").expect("the second page");
    let one_page = std::fs::read(committed(FOURTEEN_PAGES)).expect("a document");

    // What `cp` does, in the order it does it.
    let handle = face.open(page.ino, true).expect("opens for writing");
    face.truncate_at(page.ino, 0).expect("the kernel's O_TRUNC");
    face.write(handle, 0, &one_page).expect("written");
    face.flush(handle).expect("committed");
    face.release(handle);

    let after = on_disk(&backing);
    assert_eq!(&after[..before.len()], &before[..], "§7.5.6's prefix");
    assert_eq!(
        names(&face, walk(&face, "/pages").expect("pages/").ino).len(),
        5 - 1 + 14,
        "the second page is replaced by the incoming document's pages (A1532), and the listing \
         renumbered"
    );

    // A read-only file refuses at the open rather than at the first byte, and says why.
    let text = walk(&face, "/text/0001.txt").expect("page one's text");
    assert_eq!(face.open(text.ino, true), Err(Errno::OperationNotPermitted));
    let render = walk(&face, "/renders/150dpi/0001.png").expect("a render");
    assert!(face.open(render.ino, false).is_ok(), "reading is fine");
    assert_eq!(face.open(render.ino, true), Err(Errno::ReadOnly));
    let said = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .join("\n");
    assert!(said.contains("RFC 0005"), "{said}");
    assert!(said.contains("derived from the document"), "{said}");

    // And a truncation of a file nobody has open for writing is not a thing this tree can mean.
    assert_eq!(
        face.truncate_at(text.ino, 0),
        Err(Errno::OperationNotPermitted)
    );
}

/// A document of one page per word, each page showing its word in Helvetica.
fn pages_showing(words: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;
    let page_of = |index: usize| 4 + 2 * index;
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            (0..words.len())
                .map(|index| format!("{} 0 R", page_of(index)))
                .collect::<Vec<_>>()
                .join(" "),
            words.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for (index, word) in words.iter().enumerate() {
        let content = format!("BT /F1 12 Tf 20 100 Td ({word}) Tj ET");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 3 \
             0 R >> >> /Contents {} 0 R >>",
            page_of(index) + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ));
    }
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
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(table.as_bytes());
    out
}

/// Every page's text through the mount, in order: open, read, release, as `cat` does.
fn texts(face: &Face) -> Vec<String> {
    let count = names(face, walk(face, "/pages").expect("pages/").ino).len();
    (1..=count)
        .map(|page| {
            let node = walk(face, &format!("/text/{page:04}.txt")).expect("a page's text");
            let handle = face.open(node.ino, false).expect("opens");
            let bytes = face.read(handle, 0, 1 << 16).expect("reads");
            face.release(handle);
            String::from_utf8_lossy(&bytes).trim().to_owned()
        })
        .collect()
}

/// `cp new.pdf pages/0002.pdf` onto a page that exists replaces it, and `cp` to a new name one
/// past the end appends: RFC 0003 section 5.2 as A1532 amended it (ADR 4232), over documents this
/// test builds.
#[test]
fn a_copy_onto_a_page_replaces_it_and_a_copy_to_a_new_name_appends() {
    let backing = Arc::new(MemoryBacking::new(
        "pages.pdf",
        pages_showing(&["ONE", "TWO", "THREE"]),
    ));
    let log: Journal = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    let face = Face::new(
        Vfs::new(
            Box::new(SharedBacking(Arc::clone(&backing))),
            Box::new(InProcessWorkers),
            Config::default(),
        ),
        Box::new(move |sentence: &str| {
            sink.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(sentence.to_owned());
        }),
    );
    let before = on_disk(&backing);
    let page = walk(&face, "/pages/0002.pdf").expect("the second page");

    // What `cp` does onto a name that exists: open for writing, the kernel's O_TRUNC, the bytes,
    // the close.
    let handle = face.open(page.ino, true).expect("opens for writing");
    face.truncate_at(page.ino, 0).expect("the kernel's O_TRUNC");
    face.write(handle, 0, &pages_showing(&["NEWA", "NEWB"]))
        .expect("written");
    let committed = face
        .flush(handle)
        .expect("committed")
        .expect("a write was committed");
    face.release(handle);
    assert_eq!(committed.meaning, pdf_vfs::layout::Write::ReplacePage);
    let after = on_disk(&backing);
    assert_eq!(&after[..before.len()], &before[..], "§7.5.6's prefix");
    assert_eq!(texts(&face), ["ONE", "NEWA", "NEWB", "THREE"]);
    // The replaced page's bytes stay in the file, and the mount's log says so.
    let said = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .join("\n");
    assert!(said.contains("§7.5.6"), "{said}");

    // A new name is `create`, and in `pages/` that is an insertion — here an append.
    let directory = walk(&face, "/pages").expect("pages/").ino;
    let (_node, handle) = face.create(directory, "0005.pdf").expect("created");
    face.write(handle, 0, &pages_showing(&["LAST"]))
        .expect("written");
    face.flush(handle).expect("committed");
    face.release(handle);
    assert_eq!(texts(&face), ["ONE", "NEWA", "NEWB", "THREE", "LAST"]);
}

/// `rm pages/0003.pdf` and then `cp new.pdf pages/0003.pdf`, before anything lists `pages/`
/// again: the name is a tombstone, and the kernel's `create` of it is `ENOENT` as every verb on it
/// is (A1404); the name after the listing's last is the one that appends, and it answers to its
/// page (ADR 4240). Over documents this test builds.
#[test]
fn a_deleted_name_past_the_end_is_enoent_and_the_name_after_the_listing_appends() {
    let backing = Arc::new(MemoryBacking::new(
        "pages.pdf",
        pages_showing(&["ONE", "TWO", "THREE"]),
    ));
    let face = Face::new(
        Vfs::new(
            Box::new(SharedBacking(Arc::clone(&backing))),
            Box::new(InProcessWorkers),
            Config::default(),
        ),
        Box::new(|_: &str| {}),
    );
    let directory = walk(&face, "/pages").expect("pages/").ino;
    assert_eq!(names(&face, directory).len(), 3);
    face.unlink(directory, "0003.pdf")
        .expect("the last page deleted");

    assert_eq!(face.lookup(directory, "0003.pdf"), Err(Errno::NoSuchFile));
    assert_eq!(
        face.create(directory, "0003.pdf").map(|_| ()),
        Err(Errno::NoSuchFile),
        "a create of a tombstone is ENOENT, not an append"
    );

    let (_node, handle) = face
        .create(directory, "0004.pdf")
        .expect("the name after the listing's last");
    face.write(handle, 0, &pages_showing(&["LAST"]))
        .expect("written");
    let committed = face
        .flush(handle)
        .expect("committed")
        .expect("a write was committed");
    face.release(handle);
    assert_eq!(committed.meaning, pdf_vfs::layout::Write::InsertPages);
    walk(&face, "/pages/0004.pdf").expect("the appended page answers to its name");
    assert_eq!(texts(&face), ["ONE", "TWO", "LAST"]);
}

/// A `close(2)` of a file nothing was ever written to is not a write.
///
/// `touch(1)` opens `O_WRONLY|O_CREAT`, sets the times and closes without a byte. Committing that
/// as a zero-length write made `touch mnt/pages/0001.pdf` fail with "not a PDF: no %PDF- header in
/// the first 0 bytes" — an input/output error about a document nobody had touched (ADR 0864).
/// The times themselves are still refused, which is what `touch` should be told.
#[test]
fn an_open_for_writing_that_writes_nothing_commits_nothing_and_says_nothing() {
    let (backing, face, log) = mounted(FIVE_PAGES);
    let before = on_disk(&backing);
    let page = walk(&face, "/pages/0002.pdf").expect("the second page");

    let handle = face.open(page.ino, true).expect("opens for writing");
    face.flush(handle)
        .expect("a close of an untouched file is not an error");
    face.release(handle);

    assert_eq!(on_disk(&backing), before, "the document is untouched");
    assert!(
        log.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty(),
        "and nothing was announced"
    );

    // Truncating it *is* an act, so a close after one is a write of no bytes and is refused —
    // which is what `: > mnt/pages/0002.pdf` means and what it now says.
    let handle = face.open(page.ino, true).expect("opens for writing");
    face.truncate_at(page.ino, 0).expect("the kernel's O_TRUNC");
    assert_eq!(face.flush(handle), Err(Errno::InputOutput));
    face.release(handle);
    assert_eq!(on_disk(&backing), before, "still untouched");
}

/// A name that is simply not there is an absence, and an absence is not logged.
///
/// RFC 0003 section 5.3's requirement is about *refusals*, which is what the mount's own log
/// exists for. A file manager probes `.directory` in every directory it opens, macOS writes
/// `.DS_Store` and `git` looks for `.gitignore`; a mount by hand produced fifteen `ENOENT` lines
/// before it had been asked to do anything at all (ADR 0864).
#[test]
fn a_name_the_document_does_not_have_is_not_a_refusal() {
    let (_backing, face, log) = mounted(FIVE_PAGES);
    for directory in ["/", "/pages", "/text", "/renders/150dpi", "/attachments"] {
        let ino = walk(&face, directory).expect("a directory").ino;
        assert_eq!(face.lookup(ino, ".directory"), Err(Errno::NoSuchFile));
        assert_eq!(face.lookup(ino, ".DS_Store"), Err(Errno::NoSuchFile));
    }
    assert!(
        log.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty(),
        "a probe for a name that is not there has nothing to say"
    );
}

/// Review 3208's B10: a line the mount logs is one line, with nothing in it a terminal obeys and
/// no longer than a sentence, whatever name it is about.
#[test]
fn a_logged_line_writes_no_escape_and_forges_no_line() {
    use pdf_vfs::untrusted::{SENTENCE_BYTES, escaped};

    let (_, face, journal) = mounted(FIVE_PAGES);
    let hostile = format!("\u{1b}[2J\nquorrafs: d.pdf: committed {}", "x".repeat(8192));
    let root = 1;
    let _ = face.rename(root, &hostile, root, "\u{202e}fdp.a");
    let said = journal
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(!said.is_empty(), "a refusal is logged");
    for line in &said {
        assert!(!line.chars().any(escaped), "{line:?}");
        assert!(line.len() <= SENTENCE_BYTES, "{} bytes", line.len());
    }
}

/// Two programs write one name at once. The truncation the kernel sends after the second one's
/// open carries no handle, and it is the second one's: the first program's bytes stay, and the
/// file it files is whole.
#[test]
fn a_second_openers_truncation_does_not_cut_the_first_ones_write() {
    let (_, face, _) = mounted(FIVE_PAGES);
    let attachments = face.lookup(ROOT, "attachments").expect("a directory").ino;
    let (node, first) = face.create(attachments, "note.txt").expect("created");
    face.write(first, 0, b"the first half, ").expect("staged");
    let second = face
        .open(node.ino, true)
        .expect("opened by another program");
    face.truncate_at(node.ino, 0).expect("the kernel's O_TRUNC");
    face.write(first, 16, b"and the second").expect("staged");
    face.flush(first).expect("filed");
    let held = face.vfs().open("/attachments/note.txt").expect("filed");
    assert_eq!(held.bytes(), b"the first half, and the second");
    face.release(first);
    // The second program's own write is answered at its own close, never in silence.
    face.write(second, 0, b"another file").expect("staged");
    assert_eq!(
        face.flush(second).expect_err("the name is filed"),
        Errno::Exists
    );
}
