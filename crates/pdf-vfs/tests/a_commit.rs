//! What a commit leaves, what a mount holds while it waits for one, and which file a name means
//! from one generation to the next — review 2395's F12, F13 and F16 to F19, each written failing
//! first.
//!
//! - **F12**: a name the document spells exactly keeps naming its file after a foreign update
//!   adds a file whose name only replacement made the same (ADR 4135).
//! - **F13**: a `flush` whose update was written and whose next generation could not be built
//!   answers that the write happened, and a second `flush` adds no second revision.
//! - **F16**: a page count no document can have is refused where it is read, and an honest one
//!   past the listing ceiling is refused before a name is built.
//! - **F17**: the generation a mount serves carries the key of the bytes it holds.
//! - **F18**: the writes in flight in one mount are bounded together, by name.
//! - **F19**: a duplicate descriptor's early `close` does not leave the document with the file
//!   as it stood then (ADR 4136).
//! - **A key not read back**: a commit whose new key the backing cannot answer says so, and the
//!   next key is counted as another program's edit rather than as an opening (ADR 6509).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use pdf_vfs::generation::{Backing, CommitError, Generation};
use pdf_vfs::worker::{Answer, InProcessWorkers, Query, Worker, WorkerError, Workers};
use pdf_vfs::{Config, Errno, MemoryBacking, Provenance, Vfs, VfsError};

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

/// A stream object's text, its `/Length` counted.
fn stream(dictionary: &str, data: &str) -> String {
    format!(
        "<< {dictionary} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// §7.9.2.2's UTF-16BE text string, as a hexadecimal string with its byte order mark.
fn text_string(text: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in text.encode_utf16() {
        let _ = write!(out, "{unit:04X}");
    }
    out.push('>');
    out
}

/// One page, and §7.7.4's `/EmbeddedFiles` tree filing these files under these keys, in the
/// order given — which the caller gives sorted, as §7.9.6 requires of a name tree.
fn filed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut entries = String::new();
    let mut objects = vec![
        String::new(),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> >>"),
    ];
    for (name, data) in files {
        let specification = objects.len().saturating_add(1);
        let _ = write!(entries, "{} {specification} 0 R ", text_string(name));
        objects.push(format!(
            "<< /Type /Filespec /UF {} /EF << /F {} 0 R >> >>",
            text_string(name),
            specification.saturating_add(1)
        ));
        objects.push(stream("/Type /EmbeddedFile", data));
    }
    objects[0] = format!(
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [{entries}] >> >> >>"
    );
    built(&objects)
}

fn read(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.open(path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .bytes()
        .to_vec()
}

fn names(vfs: &Vfs, path: &str) -> Vec<String> {
    let mut out: Vec<String> = vfs
        .list(path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    out.sort();
    out
}

/// The document as the backing holds it now.
fn on_disk(backing: &MemoryBacking) -> Vec<u8> {
    let bytes = backing.bytes().expect("readable");
    bytes.read(0..bytes.len()).into_owned()
}

/// How many §7.5.5 `%%EOF` markers, which is how many revisions §7.5.6 has appended plus one.
fn revisions(bytes: &[u8]) -> usize {
    bytes.windows(5).filter(|window| window == b"%%EOF").count()
}

/// A backing a test can share with the mount and change under it.
#[derive(Debug)]
struct Shared(Arc<MemoryBacking>);

impl Backing for Shared {
    fn generation(&self) -> std::io::Result<Generation> {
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
    fn commit_over(
        &self,
        from: &Generation,
        bytes: &[u8],
        check: &dyn Fn(&pdf_syntax::FileBytes) -> Result<(), String>,
    ) -> Result<(), CommitError> {
        self.0.commit_over(from, bytes, check)
    }
}

fn mounted_over(backing: &Arc<MemoryBacking>, workers: Box<dyn Workers>, config: Config) -> Vfs {
    Vfs::new(Box::new(Shared(Arc::clone(backing))), workers, config)
}

/// F12: the name `a_b` the document spells is still `a_b`'s after a foreign update files `a/b`,
/// which sorts before it in the tree and which a directory can only list as `a_b` too.
#[test]
fn a_name_the_document_spells_keeps_its_file_when_a_replaced_spelling_arrives() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[("a_b", "old")])));
    let vfs = mounted_over(&backing, Box::new(InProcessWorkers), Config::default());
    assert_eq!(read(&vfs, "/attachments/a_b"), b"old");

    backing.replace(filed(&[("a/b", "new"), ("a_b", "old")]));
    assert_eq!(read(&vfs, "/attachments/a_b"), b"old");
    // `~2` is this program's spelling of a second file under one listed name (ADR 4051), a
    // choice no clause makes (review 2488's X07).
    assert_eq!(read(&vfs, "/attachments/a_b~2"), b"new");
    assert_eq!(names(&vfs, "/attachments"), ["a_b", "a_b~2"]);
}

/// Review 2472's T06, ADR 4135: every name the document spells is claimed before a suffix is
/// given, so a second `a` takes no suffix the document spells itself, and removing that second
/// `a` moves no name to another file.
#[test]
fn a_suffix_takes_no_name_the_document_spells() {
    let backing = Arc::new(MemoryBacking::new(
        "d.pdf",
        filed(&[("a", "one"), ("a", "two"), ("a~2", "three")]),
    ));
    let vfs = mounted_over(&backing, Box::new(InProcessWorkers), Config::default());
    assert_eq!(read(&vfs, "/attachments/a~2"), b"three");
    assert_eq!(read(&vfs, "/attachments/a~3"), b"two");
    assert_eq!(names(&vfs, "/attachments"), ["a", "a~2", "a~3"]);

    backing.replace(filed(&[("a", "one"), ("a~2", "three")]));
    assert_eq!(read(&vfs, "/attachments/a~2"), b"three");
}

/// Workers that cannot start their `fail`-th worker (counted from one), and count every start.
#[derive(Debug)]
struct Starts {
    started: Arc<AtomicUsize>,
    fail: usize,
}

impl Workers for Starts {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        let this = self
            .started
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        if this == self.fail {
            return Err(WorkerError::Refused(String::from(
                "this worker was told not to start",
            )));
        }
        InProcessWorkers.spawn(bytes, password, policy, budget)
    }
}

/// F13: the write landed, the generation after it did not; `flush` says the first and does not
/// hide the second, and the next `close` does not file the file again.
#[test]
fn a_write_that_landed_is_reported_as_landed_when_the_next_generation_cannot_be_read() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(
        &backing,
        Box::new(Starts {
            started: Arc::new(AtomicUsize::new(0)),
            fail: 2,
        }),
        Config::default(),
    );
    let id = vfs.create("/attachments/n.txt").expect("created");
    vfs.write_at(id, 0, b"note").expect("staged");
    let committed = vfs.flush(id).expect("the update was written");
    let unserved = committed
        .unserved
        .as_deref()
        .expect("and says the generation after it was not read");
    assert!(committed.warnings.iter().any(|warning| warning == unserved));
    assert_ne!(committed.to, committed.from);
    assert_eq!(revisions(&on_disk(&backing)), 2);

    vfs.flush(id).expect("a second close has nothing to do");
    assert!(vfs.release(id).is_none(), "the write was committed");
    assert_eq!(revisions(&on_disk(&backing)), 2, "and was not filed twice");
    assert_eq!(read(&vfs, "/attachments/n.txt"), b"note");
    assert_eq!(vfs.provenance().expect("served"), Provenance::Ours);
}

/// Workers whose page count is whatever the test says.
#[derive(Debug)]
struct Claiming(usize);

impl Workers for Claiming {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(Claims {
            inner: InProcessWorkers.spawn(bytes, password, policy, budget)?,
            pages: self.0,
        }))
    }
}

#[derive(Debug)]
struct Claims {
    inner: Box<dyn Worker>,
    pages: usize,
}

impl Worker for Claims {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        if matches!(query, Query::PageCount) {
            return Ok(Answer::Count(self.pages));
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

/// F16: a count no page tree can reach is the worker's mistake or its lie, and is refused
/// before anything is sized by it.
#[test]
fn a_page_count_no_document_can_have_is_refused_where_it_is_read() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(
        &backing,
        Box::new(Claiming(usize::MAX >> 4)),
        Config::default(),
    );
    match vfs.list("/pages") {
        Err(error) => assert_eq!(error.errno(), Errno::InputOutput, "{error}"),
        Ok(entries) => panic!("listed {} pages", entries.len()),
    }
}

/// F16: a count a document can state, past the listing ceiling, is refused by the ceiling — and
/// before the names are built, which the small ceiling here makes the only way to be quick.
#[test]
fn a_listing_past_the_ceiling_is_refused_before_its_names_are_built() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(
        &backing,
        Box::new(Claiming(1 << 20)),
        Config {
            max_entries: 8,
            ..Config::default()
        },
    );
    for directory in ["/pages", "/renders/150dpi", "/images", "/text"] {
        match vfs.list(directory) {
            Err(VfsError::TooManyEntries { count, ceiling, .. }) => {
                assert!(count >= 1 << 20, "{directory}: {count}");
                assert_eq!(ceiling, 8);
            }
            other => panic!("{directory}: {other:?}"),
        }
    }
}

/// A backing whose first reading of the bytes finds the document already replaced — a foreign
/// program's rename landing between the key and the bytes.
#[derive(Debug)]
struct Swapping {
    inner: MemoryBacking,
    next: Mutex<Option<Vec<u8>>>,
}

impl Backing for Swapping {
    fn generation(&self) -> std::io::Result<Generation> {
        self.inner.generation()
    }
    fn bytes(&self) -> std::io::Result<pdf_syntax::FileBytes> {
        if let Some(next) = self
            .next
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            self.inner.replace(next);
        }
        self.inner.bytes()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn commit(&self, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.commit(bytes)
    }
}

/// F17: the generation built is labelled with the key of the bytes it was built from, so the
/// next operation finds it current rather than rebuilding it as somebody else's edit.
#[test]
fn a_generation_carries_the_key_of_the_bytes_it_holds() {
    let started = Arc::new(AtomicUsize::new(0));
    let backing = Swapping {
        inner: MemoryBacking::new("d.pdf", filed(&[("one.txt", "1")])),
        next: Mutex::new(Some(filed(&[("two.txt", "2")]))),
    };
    let vfs = Vfs::new(
        Box::new(backing),
        Box::new(Starts {
            started: Arc::clone(&started),
            fail: 0,
        }),
        Config::default(),
    );
    assert_eq!(names(&vfs, "/attachments"), ["two.txt"]);
    assert_eq!(vfs.provenance().expect("served"), Provenance::Opened);
    assert_eq!(
        started.load(Ordering::SeqCst),
        1,
        "built once, for its own key"
    );
}

/// F18: three writes of a mebibyte each, in a mount that may stage two together.
#[test]
fn the_writes_in_flight_are_bounded_together() {
    const MEBIBYTE: usize = 1 << 20;
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(
        &backing,
        Box::new(InProcessWorkers),
        Config {
            max_staged_bytes: MEBIBYTE,
            max_staged_total: 2 * MEBIBYTE,
            ..Config::default()
        },
    );
    let ids: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|name| {
            vfs.create(&format!("/attachments/{name}.bin"))
                .expect("created")
        })
        .collect();
    let block = vec![7_u8; MEBIBYTE];
    vfs.write_at(ids[0], 0, &block).expect("the first is held");
    vfs.write_at(ids[1], 0, &block).expect("the second is held");
    match vfs.write_at(ids[2], 0, &block) {
        Err(error @ VfsError::InFlightFull { .. }) => {
            assert_eq!(error.errno(), Errno::NoSpace, "{error}");
        }
        other => panic!("the third: {other:?}"),
    }
    match vfs.truncate(ids[2], 2) {
        Err(VfsError::InFlightFull { .. }) => {}
        other => panic!("a truncation that grows is a write: {other:?}"),
    }
    vfs.flush(ids[0]).expect("committed");
    assert!(vfs.release(ids[0]).is_none());
    vfs.write_at(ids[2], 0, &block)
        .expect("what a released write held is free again");
}

/// F19: `create`, write `ab`, a duplicate's `close`, write `cd`, the writer's `close`: the
/// document holds `abcd` under the one name, as the file a regular file system would hold.
#[test]
fn a_duplicate_closing_first_does_not_leave_the_file_cut_short() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(&backing, Box::new(InProcessWorkers), Config::default());
    let id = vfs.create("/attachments/n.txt").expect("created");
    vfs.write_at(id, 0, b"ab").expect("staged");
    vfs.flush(id)
        .expect("the duplicate's close commits what had arrived");
    assert_eq!(read(&vfs, "/attachments/n.txt"), b"ab");
    vfs.write_at(id, 2, b"cd").expect("the writer goes on");
    vfs.flush(id)
        .expect("the writer's close files the whole file");
    assert_eq!(read(&vfs, "/attachments/n.txt"), b"abcd");
    assert_eq!(names(&vfs, "/attachments"), ["n.txt"]);
    assert!(vfs.release(id).is_none());
    // The first close's update, then one commit of two appended sections: the copy it filed
    // taken out of the tree, and the whole file filed.
    assert_eq!(revisions(&on_disk(&backing)), 4);
}

/// F19, for pages: an insertion is a position and not a name, so a second `close` with bytes
/// written since would insert the pages twice, and is refused by name.
#[test]
fn pages_a_duplicate_inserted_are_not_inserted_again() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = mounted_over(&backing, Box::new(InProcessWorkers), Config::default());
    let page = filed(&[]);
    let id = vfs.create("/pages/0002.pdf").expect("created");
    vfs.write_at(id, 0, &page).expect("staged");
    vfs.flush(id).expect("inserted");
    assert_eq!(vfs.pages().expect("counted"), 2);
    vfs.write_at(id, u64::try_from(page.len()).expect("small"), b"\n")
        .expect("staged");
    match vfs.flush(id) {
        Err(error @ VfsError::InsertedAlready { .. }) => {
            assert_eq!(error.errno(), Errno::Exists, "{error}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(vfs.pages().expect("counted"), 2);
}

/// A backing whose key cannot be read once, right after a commit of the mount's has replaced
/// the file: what a file system that stops answering, or a program that renames the document
/// away, looks like from the mount.
#[derive(Debug)]
struct Unkeyed {
    inner: Arc<MemoryBacking>,
    armed: AtomicBool,
}

impl Backing for Unkeyed {
    fn generation(&self) -> std::io::Result<Generation> {
        if self.armed.swap(false, Ordering::SeqCst) {
            return Err(std::io::Error::other("the file system did not answer"));
        }
        self.inner.generation()
    }
    fn bytes(&self) -> std::io::Result<pdf_syntax::FileBytes> {
        self.inner.bytes()
    }
    fn describe(&self) -> String {
        self.inner.describe()
    }
    fn commit(&self, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.commit(bytes)
    }
    fn commit_over(
        &self,
        from: &Generation,
        bytes: &[u8],
        check: &dyn Fn(&pdf_syntax::FileBytes) -> Result<(), String>,
    ) -> Result<(), CommitError> {
        self.inner.commit_over(from, bytes, check)?;
        self.armed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// The commit replaced the file and its new key could not be read: the write is reported as
/// landed with the key's error as its unserved sentence, and with no key of its own known, the
/// next generation is another program's edit — so a write staged before it is `ESTALE` rather
/// than rebased over an edit nobody can tell from this mount's (ADR 6509).
#[test]
fn a_commit_whose_key_cannot_be_read_back_says_so_and_claims_no_key_as_its_own() {
    let backing = Arc::new(MemoryBacking::new("d.pdf", filed(&[])));
    let vfs = Vfs::new(
        Box::new(Unkeyed {
            inner: Arc::clone(&backing),
            armed: AtomicBool::new(false),
        }),
        Box::new(InProcessWorkers),
        Config::default(),
    );
    let first = vfs.create("/attachments/a.txt").expect("created");
    let second = vfs.create("/attachments/b.txt").expect("created");
    vfs.write_at(first, 0, b"one").expect("staged");
    vfs.write_at(second, 0, b"two").expect("staged");

    let committed = vfs.flush(first).expect("the update was written");
    let unserved = committed
        .unserved
        .as_deref()
        .expect("and says its key was not read back");
    assert!(
        unserved.contains("the file system did not answer"),
        "{unserved}"
    );
    assert!(unserved.contains("as another program's edit"), "{unserved}");
    assert!(committed.warnings.iter().any(|warning| warning == unserved));
    assert_eq!(
        committed.to, committed.from,
        "no key was read after the write"
    );
    assert_eq!(revisions(&on_disk(&backing)), 2);

    assert_eq!(read(&vfs, "/attachments/a.txt"), b"one");
    assert_eq!(vfs.provenance().expect("served"), Provenance::Foreign);
    match vfs.flush(second) {
        Err(VfsError::Changed { path }) => assert_eq!(path, "/attachments/b.txt"),
        other => panic!("{other:?}"),
    }
    assert_eq!(revisions(&on_disk(&backing)), 2, "nothing was rebased");
}
