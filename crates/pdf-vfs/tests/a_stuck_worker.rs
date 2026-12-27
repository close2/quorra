//! What the mount does about a worker that does not answer, and about two programs at one name
//! (ADRs 10482 and 10485).
//!
//! The worker here is a real one that stops answering when it is told to: what ends a real
//! process by the clock is `confined.rs`'s own test, and what is asked here is what the operations
//! waiting behind it are told.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use pdf_transform::{Budget, Policy, Secret};
use pdf_vfs::worker::{Answer, InProcessWorkers, Query, Worker, WorkerError, Workers};
use pdf_vfs::{Config, Errno, FileBacking, MemoryBacking, Vfs, VfsError};

/// The five-page note a mount is made of here.
fn note() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"))
        .expect("a committed document")
}

/// One file's bytes out of the tree.
fn read(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.open(path).expect(path).bytes().to_vec()
}

/// What the workers of a mount are told, and how many were started.
#[derive(Debug, Default)]
struct Orders {
    /// The next question finds its worker ended under another one.
    ended: AtomicBool,
    /// A worker that is started never answers its first question.
    stuck: AtomicBool,
    started: AtomicUsize,
}

#[derive(Debug)]
struct Stops(Arc<Orders>);

#[derive(Debug)]
struct Stopping {
    worker: Box<dyn Worker>,
    orders: Arc<Orders>,
    alive: AtomicBool,
}

impl Workers for Stops {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&Secret>,
        policy: Policy,
        budget: Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        self.0.started.fetch_add(1, Ordering::SeqCst);
        if self.0.stuck.load(Ordering::SeqCst) {
            return Err(WorkerError::Overran {
                after: Duration::from_secs(300),
                working: false,
            });
        }
        Ok(Box::new(Stopping {
            worker: InProcessWorkers.spawn(bytes, password, policy, budget)?,
            orders: Arc::clone(&self.0),
            alive: AtomicBool::new(true),
        }))
    }
}

impl Worker for Stopping {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        if self.orders.ended.swap(false, Ordering::SeqCst) {
            self.alive.store(false, Ordering::SeqCst);
            return Err(WorkerError::NotAsked);
        }
        self.worker.ask(query)
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

/// A question that was waiting when its worker was ended is asked of the next worker, whatever
/// the operation: a read, a listing, a write and a delete are answered and none is done twice.
#[test]
fn what_waited_behind_a_stuck_question_is_asked_of_the_next_worker() {
    let orders = Arc::new(Orders::default());
    let vfs = Vfs::new(
        Box::new(MemoryBacking::new("d.pdf", note())),
        Box::new(Stops(Arc::clone(&orders))),
        Config::default(),
    );
    let page = read(&vfs, "/pages/0003.pdf");
    assert_eq!(orders.started.load(Ordering::SeqCst), 1);

    let end = || orders.ended.store(true, Ordering::SeqCst);
    end();
    assert_ne!(read(&vfs, "/text/0001.txt"), [] as [u8; 0]);
    end();
    assert_eq!(vfs.list("/attachments").expect("listed again").len(), 0);
    end();
    assert_eq!(vfs.write("/pages/0006.pdf", &page).expect("filed").pages, 6);
    end();
    assert_eq!(vfs.remove("/pages/0002.pdf").expect("deleted").pages, 5);
    assert!(!orders.ended.load(Ordering::SeqCst), "each order was met");
}

/// A document whose worker never gives its first answer is refused in a sentence, and the next
/// operation is not made to wait as long again for the same document; a document changed since is
/// opened.
#[test]
fn a_document_that_cannot_be_opened_in_time_is_not_waited_for_twice() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pdf-vfs-unopened");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("d.pdf");
    std::fs::write(&document, note()).expect("written");
    let orders = Arc::new(Orders::default());
    orders.stuck.store(true, Ordering::SeqCst);
    let vfs = Vfs::new(
        Box::new(FileBacking::new(&document)),
        Box::new(Stops(Arc::clone(&orders))),
        Config::default(),
    );
    for _ in 0..3 {
        let refused = vfs.list("/pages").expect_err("nothing answers");
        assert_eq!(refused.errno(), Errno::TimedOut, "{refused}");
    }
    assert_eq!(orders.started.load(Ordering::SeqCst), 1);

    orders.stuck.store(false, Ordering::SeqCst);
    let mut longer = note();
    longer.extend_from_slice(b"\n% longer\n");
    std::fs::write(&document, longer).expect("written");
    assert_eq!(vfs.list("/pages").expect("listed").len(), 5);
    let _ = std::fs::remove_dir_all(&directory);
}

/// Two programs at one name: the first to close is the document's, and the other's close is
/// refused rather than answered as though its bytes were kept.
#[test]
fn the_second_of_two_programs_at_one_name_is_refused_at_its_close() {
    let vfs = Vfs::new(
        Box::new(MemoryBacking::new("d.pdf", note())),
        Box::new(InProcessWorkers),
        Config::default(),
    );
    let page = read(&vfs, "/pages/0003.pdf");
    let programs = [
        vfs.create("/attachments/note.txt").expect("the first"),
        vfs.create("/attachments/note.txt").expect("the second"),
    ];
    for (id, bytes) in programs.into_iter().zip([b"first ", b"second"]) {
        vfs.write_at(id, 0, bytes).expect("staged");
    }
    vfs.flush(programs[0]).expect("filed");
    assert!(matches!(
        vfs.flush(programs[1]),
        Err(VfsError::AlreadyFiled { .. })
    ));
    assert_eq!(read(&vfs, "/attachments/note.txt"), b"first ");
    assert!(vfs.release(programs[1]).is_some(), "said to be abandoned");

    let programs = [(); 2].map(|()| vfs.create_replacing("/pages/0002.pdf").expect("begun"));
    for id in programs {
        vfs.write_at(id, 0, &page).expect("staged");
    }
    vfs.flush(programs[0]).expect("replaced");
    assert!(matches!(
        vfs.flush(programs[1]),
        Err(VfsError::Changed { .. })
    ));
    assert_eq!(vfs.pages().expect("counted"), 5);
}
