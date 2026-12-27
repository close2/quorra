//! The confined generator: that it answers, and that it is killed for asking.
//!
//! RFC 0003 section 6 puts every byte of PDF parsing behind a process with no filesystem and
//! no network, and `doc/todo/58` §4 says no face may ship before it exists. This is the pair of
//! statements that makes the confinement a boundary rather than a claim, which is exactly the
//! shape `viewer-confined`'s own suite has:
//!
//! - **It answers.** Every question in the layout, over a real document handed across as a
//!   descriptor, giving byte-for-byte what the in-process worker gives. A confinement that broke
//!   an answer would be a different program, not a safer one.
//! - **It is killed.** A probe that confines itself with the profile this worker uses and then
//!   opens a file, opens a socket, starts a program or stats a descriptor — each ending as
//!   `SIGSYS` or a refusal, never as success. And the two halves of ADR 0812's descriptor route:
//!   a `pread64` that works and an `fstat` that does not.
//! - **A death is an error, and the next question gets a fresh worker.** A mount that hung when
//!   its worker died would be worse than one that had none.
//!
//! # Trap 10
//!
//! `pdf-vfs-worker` is a separate binary and Cargo will not rebuild it for a test run. Every test
//! here that starts one says so by name rather than passing quietly when it is missing.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::sync::Arc;

use pdf_vfs::worker::{Answer, InProcessWorkers, Query, Worker, WorkerError, Workers};
use pdf_vfs::{Config, ConfinedWorkers, FileBacking, Vfs};

/// A specification, which every checkout has once the `doc/specs` submodule is checked out.
fn committed(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name)
}

/// The five-page annex: an outline, §12.4.2 labels, and pictures on its pages.
const FIVE_PAGES: &str = "PDF20_AN001-BPC.pdf";
/// The ten-page PDF Declarations note, which files two §7.11.4 embedded files.
const WITH_ATTACHMENTS: &str = "PDF-Declarations.pdf";
/// The fourteen-page annex about associated files, which is the document the write comparison
/// inserts: a *different* document of a different length.
const FOURTEEN_PAGES: &str = "PDF20_AN002-AF.pdf";
/// The seventy-two page tagging guide, whose page 60 is the only one here holding **two** images.
const TWO_IMAGES_ON_A_PAGE: &str = "Tagged-PDF-Best-Practice-Guide.pdf";
/// Which page that is.
const THE_PAGE_WITH_TWO: usize = 60;

/// Every question the layout can ask of the five-page annex, in one list.
///
/// Written out rather than derived, because what it is for is *comparison*: the same list goes to
/// both workers and the answers must be equal.
fn every_question() -> Vec<Query> {
    let mut questions = vec![
        Query::PageCount,
        Query::Information,
        Query::MetadataStream,
        Query::Outline,
    ];
    for page in 1..=5 {
        questions.push(Query::ExtractPage { page });
        questions.push(Query::PageText { page });
        questions.push(Query::ExtractImages { page });
    }
    questions.push(Query::RenderPage { page: 1, dpi: 150 });
    // The six write queries. Each of them computes §7.5.6's update and hands the **whole**
    // document back, so what this compares is the byte-for-byte identity of a file two workers
    // wrote — which is RFC 0002 section 9's first layer applied across the confinement, and the
    // reason nothing here has a clock in it.
    questions.push(Query::DeletePage { page: 2 });
    questions.push(Query::InsertPages {
        at: 3,
        document: std::fs::read(committed(FOURTEEN_PAGES)).expect("a committed document"),
    });
    questions.push(Query::ReplacePage {
        page: 4,
        document: std::fs::read(committed(FOURTEEN_PAGES)).expect("a committed document"),
    });
    questions.push(Query::Attach {
        name: String::from("crossing.txt"),
        bytes: b"a file written into the document".to_vec(),
    });
    questions.push(Query::SetInformation {
        json: br#"{"title": "set across the boundary"}"#.to_vec(),
        language: Some(String::from("en-GB")),
    });
    // A place past the end of the inventory: the refusal has to cross as the same refusal.
    questions.push(Query::Detach { ordinal: 9999 });
    questions
}

/// A confined worker over a document on disk, or the reason there is none.
fn confined(name: &str) -> Box<dyn Worker> {
    let bytes = pdf_syntax::FileBytes::on_disk(&committed(name)).expect("a committed document");
    assert!(
        bytes.is_on_disk(),
        "the document was not opened on disk, so nothing here would test the descriptor route"
    );
    Box::new(started(&bytes))
}

/// A confined worker, or the reason there is none said in trap 10's words.
fn started(bytes: &pdf_syntax::FileBytes) -> pdf_vfs::Confined {
    ConfinedWorkers::start(
        bytes,
        None,
        pdf_transform::Policy::default(),
        pdf_transform::Budget::default(),
        pdf_vfs::MachineFaces::Withheld,
        pdf_vfs::AnswerWithin::default(),
    )
    .unwrap_or_else(|error| {
        panic!(
            "no confined generator: {error} — trap 10, build it with `cargo build -p pdf-vfs \
             --bins`"
        )
    })
}

/// A corpus document, or `None` where `doc/pdf.js` is not checked out.
fn corpus(name: &str) -> Option<std::path::PathBuf> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    path.exists().then_some(path)
}

/// `CLAUDE.md` principle 3's *ask* level, across the real socket.
///
/// **The wire is what this adds to `a_write.rs`'s version of the same story.** The question and
/// the consent both cross `crates/confined-transport`'s frames — `Query::Consult` out,
/// `Answer::Consulted` back, then the operation wrapped in `Query::Consented` — so a face that
/// asks gets the same two answers whether the generator is in this process or behind a seccomp
/// filter. That is RFC 0003 section 6's own requirement on this seam, and the reason the *ask*
/// level could not be honoured before ADR 0874: the decision is taken where the parsing is, and
/// nothing there can put a question to anybody.
///
/// `bug1815476.pdf` is encrypted with `/P -1084`, so §7.6.4.2's Table 22 bit 4 is clear.
#[test]
fn a_question_and_a_consent_cross_the_confinement() {
    use pdf_vfs::{Consulted, Verb};

    let Some(path) = corpus("bug1815476.pdf") else {
        eprintln!("skipped: the pdf.js corpus is not checked out");
        return;
    };
    let asking = || {
        Vfs::new(
            Box::new(FileBacking::new(path.clone())),
            Box::new(ConfinedWorkers::default()),
            Config {
                policy: pdf_transform::Policy::uniform(pdf_model::restriction::Level::Ask),
                ..Config::default()
            },
        )
    };

    let vfs = asking();
    let consulted = vfs
        .consult("/pages/0001.pdf", Verb::Read)
        .expect("the question crosses the confinement");
    let Consulted::Ask { operation, reasons } = &consulted else {
        panic!("a confined worker answers the same question: {consulted:?}");
    };
    assert_eq!(*operation, "assembling a document out of these pages");
    assert_eq!(reasons, "Table 22 bit 11 is clear");

    // A no: the page does not come out, and the refusal is the *ask* level's own.
    assert!(vfs.answer(false).expect("a question was outstanding"));
    let error = vfs.open("/pages/0001.pdf").expect_err("a no is not done");
    assert!(
        matches!(
            error,
            pdf_vfs::VfsError::Worker(WorkerError::Unanswerable(_))
        ),
        "{error}"
    );

    // A yes. The question is put again first, because a `no` *forgets* it: an answer is an
    // answer to one question, and a face that answered twice would be answering nothing.
    assert!(matches!(
        vfs.consult("/pages/0001.pdf", Verb::Read).expect("asked"),
        Consulted::Ask { .. }
    ));
    assert!(vfs.answer(true).expect("a question was outstanding"));
    let page = vfs.open("/pages/0001.pdf").expect("a yes is done");
    assert!(page.bytes().starts_with(b"%PDF-"), "not a PDF");

    // And a consent is not a blanket. Table 22 bit 5's extraction is a *different* operation
    // from bit 11's assembly, so the yes just given does not release it and the listing of a
    // page's images is refused with the level's own sentence.
    let error = vfs
        .list("/images/0001")
        .expect_err("a yes to one operation is not a yes to another");
    assert!(
        matches!(
            error,
            pdf_vfs::VfsError::Worker(WorkerError::Unanswerable(_))
        ),
        "{error}"
    );
}

/// The same worker in this process, for comparison.
fn in_process(name: &str) -> Box<dyn Worker> {
    let bytes = pdf_syntax::FileBytes::on_disk(&committed(name)).expect("a committed document");
    InProcessWorkers
        .spawn(
            bytes,
            None,
            pdf_transform::Policy::default(),
            pdf_transform::Budget::default(),
        )
        .expect("an in-process worker cannot fail to start")
}

/// **The confinement is a transport and nothing else.**
///
/// Every question, both ways, compared. A page taken out of a confined worker is the same bytes a
/// page taken out of this process is, and so is a render, an image, a page's text, §14.3.3's
/// information, §14.3.2's metadata and §12.3.3's outline. That is the whole of what makes
/// `doc/todo/58` §4 a change of *where* the parsing happens.
#[test]
fn a_confined_worker_answers_exactly_what_the_in_process_one_answers() {
    let here = in_process(FIVE_PAGES);
    let there = confined(FIVE_PAGES);
    for question in every_question() {
        let ours = here.ask(&question).map_err(|error| error.to_string());
        let theirs = there.ask(&question).map_err(|error| error.to_string());
        assert_eq!(ours, theirs, "{question:?} answered differently");
    }
}

/// A page with **two** images, which is the first question that dispatches onto a second thread.
///
/// **Every probe in this file passed while this was broken, and that is the point of it.** A
/// mount by hand asked for `images/0060/` on the tagging guide and the worker died with
/// `SIGSYS`; the kernel's own audit line says `syscall=257`, `openat`. Nothing in the extraction
/// opens a file — what does is `glibc`, creating a per-thread allocator arena at the *first*
/// allocation of `rayon`'s pool thread and sizing the arena count from
/// `/sys/devices/system/cpu/online`. One image never reached that thread, because `rayon` runs a
/// single item on the caller's; two did (ADR 0865).
///
/// So the discriminator is **two**, and the fix is `MALLOC_ARENA_MAX` in
/// `confined_transport::Host::start`, which is the only place early enough to be read.
#[test]
fn a_page_with_two_images_does_not_kill_the_worker() {
    let question = Query::ExtractImages {
        page: THE_PAGE_WITH_TWO,
    };
    let here = in_process(TWO_IMAGES_ON_A_PAGE);
    let there = confined(TWO_IMAGES_ON_A_PAGE);
    let ours = here.ask(&question).expect("two images, unconfined");
    let theirs = there
        .ask(&question)
        .expect("two images, confined — a `SIGSYS` here is the allocator's arena, not the codec");
    assert_eq!(ours, theirs);
    let Answer::Files(files) = ours else {
        panic!("images are files")
    };
    assert_eq!(files.len(), 2, "the page that made this a question");
    assert!(
        there.is_alive(),
        "and the worker is still there to ask again"
    );
}

/// And an attachment's inventory and its bytes, which is the one question with a name in it.
#[test]
fn an_attachment_crosses_the_confinement_under_the_name_the_document_files_it_by() {
    let here = in_process(WITH_ATTACHMENTS);
    let there = confined(WITH_ATTACHMENTS);
    let Answer::Attachments(listed) = here
        .ask(&Query::AttachmentInventory)
        .expect("the inventory")
    else {
        panic!("the inventory is not an inventory");
    };
    assert!(
        !listed.is_empty(),
        "{WITH_ATTACHMENTS} states no attachment"
    );
    assert_eq!(
        there.ask(&Query::AttachmentInventory).ok(),
        Some(Answer::Attachments(listed.clone())),
        "the inventory changed on the way across"
    );
    for (index, entry) in listed.iter().enumerate() {
        let question = Query::ExtractAttachment { ordinal: index + 1 };
        assert_eq!(
            here.ask(&question).ok(),
            there.ask(&question).ok(),
            "{} came back different from the confined worker",
            entry.name
        );
    }
}

/// The whole tree, driven the way a face drives it, over a confined worker.
///
/// `Vfs` is the broker: it holds the file, asks for the generation key and never parses. This is
/// that arrangement end to end, with `FileBacking` — the backing a face actually uses — so the
/// document reaches the worker as ADR 0812's descriptor rather than as bytes.
#[test]
fn a_mount_over_a_confined_worker_lists_stats_and_reads() {
    let vfs = Vfs::new(
        Box::new(FileBacking::new(committed(FIVE_PAGES))),
        Box::new(ConfinedWorkers::default()),
        Config::default(),
    );
    assert_eq!(vfs.pages().expect("a page count"), 5);

    let root: Vec<String> = vfs
        .list("/")
        .expect("the root lists")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert!(root.contains(&"pages".to_owned()), "{root:?}");

    let page = vfs.open("/pages/0002.pdf").expect("a page comes out");
    assert!(page.bytes().starts_with(b"%PDF-"), "not a PDF");
    assert_eq!(
        vfs.stat("/pages/0002.pdf").expect("a stat").size,
        Some(page.len()),
        "the stat did not state the size the read produced"
    );

    let text = vfs.open("/text/0001.txt").expect("a page's text");
    assert!(!text.is_empty(), "the first page extracted nothing");
}

/// **A worker that dies is an error, and the next question gets a fresh one.**
///
/// The requirement `doc/todo/58` §4 states as "never a hang". The worker is ended the one way a
/// confined worker can be ended — `SIGKILL`, which the document cannot decline — and three things
/// are asserted: the next question is a named error, the worker says it is no longer alive, and a
/// mount over it recovers on the operation after that rather than staying broken.
#[test]
fn a_killed_worker_becomes_an_error_and_the_next_question_gets_a_fresh_worker() {
    let vfs = Vfs::new(
        Box::new(FileBacking::new(committed(FIVE_PAGES))),
        Box::new(Recording),
        Config::default(),
    );
    assert_eq!(vfs.pages().expect("a page count"), 5);

    let first = Recording::last().expect("a worker was made");
    assert!(first.is_alive());
    first.canceller().cancel();

    // The mount was holding that worker for this generation, so the question that follows the
    // kill is the one that finds it gone. It is an error with a sentence, and it arrives — the
    // point of the test is that this call *returns*.
    let died = vfs.open("/pages/0001.pdf");
    assert!(
        matches!(
            died,
            Err(pdf_vfs::VfsError::Worker(WorkerError::Transport(_)))
        ),
        "a killed worker did not become a transport error: {died:?}"
    );
    assert!(!first.is_alive(), "a killed worker still says it is alive");

    // And the next one starts over. Same file, same generation key, new worker — which is what
    // `Vfs::current` asking `is_alive` is for.
    let page = vfs
        .open("/pages/0001.pdf")
        .expect("the mount did not recover from a dead worker");
    assert!(page.bytes().starts_with(b"%PDF-"));
    let second = Recording::last().expect("a second worker was made");
    assert!(second.is_alive());
}

/// A `Workers` that keeps what it made, so a test can end one.
///
/// A face would not need this: it holds a `Vfs` and not the workers under it. The test does,
/// because "the worker died" has to be something it *does* rather than something it waits for.
#[derive(Debug)]
struct Recording;

impl Recording {
    /// The most recent worker this factory produced.
    fn last() -> Option<Arc<pdf_vfs::Confined>> {
        LAST.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// The most recent worker, shared between the factory and the test.
static LAST: std::sync::Mutex<Option<Arc<pdf_vfs::Confined>>> = std::sync::Mutex::new(None);

impl Workers for Recording {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        let shared = Arc::new(ConfinedWorkers::start(
            &bytes,
            password,
            policy,
            budget,
            pdf_vfs::MachineFaces::Withheld,
            pdf_vfs::AnswerWithin::default(),
        )?);
        *LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&shared));
        Ok(Box::new(Shared(shared)))
    }
}

/// The worker the test kept, as the trait object the mount holds.
#[derive(Debug)]
struct Shared(Arc<pdf_vfs::Confined>);

impl Worker for Shared {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.0.ask(query)
    }

    fn is_alive(&self) -> bool {
        self.0.is_alive()
    }
}

/// The confinement the worker reached is the one it reports.
///
/// A kernel can refuse what a build offers, so this is the assertion that on *this* machine the
/// build's offer was accepted: the filter is installed, the ceiling is there, and the Landlock
/// domain is enforced.
#[test]
#[cfg(target_os = "linux")]
fn the_confined_generator_reports_a_confinement_it_actually_has() {
    let bytes = pdf_syntax::FileBytes::on_disk(&committed(FIVE_PAGES)).expect("a document");
    let confinement = started(&bytes).confinement();
    assert!(
        confinement.is_enforced(),
        "the generator is not confined: {:?}",
        confinement.shortfall()
    );
    assert_eq!(
        confinement.landlock,
        pdf_sandbox::lockdown::LandlockLevel::Enforced,
        "{:?}",
        confinement.shortfall()
    );
    assert!(confinement.address_space_limit > 0);
}

/// Names the probe a re-executed test binary should run.
#[cfg(target_os = "linux")]
const PROBE_VARIABLE: &str = "PDF_VFS_TEST_PROBE";

/// Exit code from a probe whose forbidden operation was refused.
#[cfg(target_os = "linux")]
const REFUSED: i32 = 17;
/// Exit code from a probe whose forbidden operation *succeeded*, which is the failure.
#[cfg(target_os = "linux")]
const ALLOWED: i32 = 18;
/// Exit code from a probe that derived every file, which is what says the profile permits the
/// work.
#[cfg(target_os = "linux")]
const DERIVED: i32 = 19;

/// Whether a probe was stopped rather than served.
///
/// Two outcomes count. `SIGSYS` is the seccomp filter firing, which is what happens when the
/// system call is not on the allow-list at all. A clean `REFUSED` exit is the operation having
/// failed for a reason the confinement caused before the call could be made. Both are the
/// confinement working; only `ALLOWED` is not.
#[cfg(target_os = "linux")]
fn refused(status: std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt as _;
    status.signal() == Some(libc::SIGSYS) || status.code() == Some(REFUSED)
}

/// Runs one probe in a fresh child and waits for it.
///
/// The child is this same test binary, re-executed with a filter that selects the one test below.
/// Confinement cannot be tested in the process doing the testing: it is irreversible and
/// process-wide, so the first thing it would break is the test harness.
#[cfg(target_os = "linux")]
fn run_probe(probe: &str) -> std::process::ExitStatus {
    std::process::Command::new(std::env::current_exe().expect("a test binary knows where it is"))
        .args(["--exact", "confined_probe", "--test-threads=1"])
        .env(PROBE_VARIABLE, probe)
        // As `confined_transport::Host::start` starts every worker. Without it the probe's test
        // thread and its pool thread allocate from arenas of their own, and `glibc` shrinking one
        // opens `/proc/sys/vm/overcommit_memory` the first time it does — inside the confinement
        // on Ubuntu 24.04's `glibc`, where the filter kills the probe with `SIGSYS`.
        .env("MALLOC_ARENA_MAX", "1")
        .output()
        .expect("the probe runs")
        .status
}

#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_cannot_open_a_file() {
    let status = run_probe("open");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined generator read a file it should not have been able to name"
    );
    assert!(
        refused(status),
        "expected the open to be refused or the process killed, got {status:?}"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_cannot_reach_the_network() {
    let status = run_probe("socket");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined generator opened a socket"
    );
    assert!(
        refused(status),
        "expected the socket to be refused or the process killed, got {status:?}"
    );
}

/// A confined generator cannot start another program.
///
/// The one that makes the interpreter profile's extra system calls defensible for this worker
/// too: it permits a *thread* and this says it does not permit a *program*. It is also why the
/// worker decodes §7.4.7's and §7.4.9's codecs in-process — it could not spawn `pdf-sandbox`'s
/// own worker, and a filter that let it would have given the confined process the one capability
/// the confinement is for.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_cannot_start_a_program() {
    let status = run_probe("spawn");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined generator started another program"
    );
    assert!(
        refused(status),
        "expected the spawn to be refused or the process killed, got {status:?}"
    );
}

/// A confined generator can read a descriptor it was handed, where the file's offsets point.
///
/// ADR 0812's `pread64`, proved against the kernel rather than against a list: a file opened
/// *before* the confinement is read at an offset behind it. The next test is this one's other
/// half.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_can_read_a_descriptor_it_holds() {
    let status = run_probe("pread");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a confined generator could not read a descriptor it holds: {status:?}"
    );
}

/// And it cannot ask the file system about that descriptor.
///
/// `fstat` is not on the allow-list, and that is the whole of what keeps a descriptor to one file
/// from being a file system: `statx` takes a path, so admitting it for the document would let a
/// confined process ask whether any file exists. The length crosses beside the descriptor instead
/// — `crate::wire`'s open frame states it. **This is the test that fails if somebody admits
/// `statx` "for the file's length".**
#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_cannot_stat_a_descriptor_it_holds() {
    let status = run_probe("fstat");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined generator asked the file system about a descriptor and was answered"
    );
    assert!(
        refused(status),
        "expected the stat to be refused or the process killed, got {status:?}"
    );
}

/// A substituted font is looked for on the machine, and a confined generator has no machine.
///
/// **ADR 0870's corpus walk found this in its first sixty documents, with every probe in this file
/// passing** — the same sentence the two-images test above carries, one layer further in. Four
/// of those sixty name a
/// CJK or Arabic face without embedding it; `pdf_font::substitute` then walks
/// `/usr/share/fonts` to stand in for it, and `read_dir` is `openat`, which is off the
/// allow-list. A filter whose action is `SECCOMP_RET_KILL_PROCESS` does not return the `Err`
/// that code is written to shrug off: the generator dies, and the mount loses the generation.
///
/// So the reachability of the machine's fonts is *stated* before the confinement — that is what
/// `pdf_vfs::confine` does and what this probe exercises — and a confined worker then behaves
/// like a machine with no fonts installed, which `substitute::find` already guarantees never
/// fails. ADR 0870.
///
/// Calibrated against the tree without the fix: with the `no_machine_fonts` line in
/// `serve::confine` commented out, this probe is killed by `SIGSYS`.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_can_stand_in_for_a_font_it_cannot_look_up() {
    let status = run_probe("substitute");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a confined generator could not substitute a font: {status:?} — a `SIGSYS` here is the          walk over the machine's font directories"
    );
}

/// And it *can* still derive every file the layout offers.
///
/// The other half of the four above: a filter that refused everything would pass them all and be
/// useless. This one confines the process and then does the work — a page taken out, a page drawn
/// at 300 dpi, a page's images extracted, a page's text read and §14.3.3's information — which is
/// what says `Profile::Interpreter` is wide enough for this worker without being widened.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_generator_can_still_derive_every_file() {
    let status = run_probe("derive");
    assert_eq!(
        status.code(),
        Some(DERIVED),
        "a confined generator could not derive the files the layout offers: {status:?}"
    );
}

/// **The arrangement the worker ships**: confined first, then a pool as wide as the machine, under
/// the `MALLOC_ARENA_MAX` its spawner sets (ADRs 1554, 1804).
///
/// The probe is started with that variable, as `confined_transport::Host::start` starts every
/// worker, and with the width this unconfined process reads for the machine, which the probe holds
/// [`pdf_vfs::confine`]'s pool to. It then extracts the two images of the page that killed the
/// worker when its pool had more than one thread and no arena limit (ADR 0865), and broadcasts
/// twenty rounds of four-mebibyte allocations to every thread, because the allocator's question is
/// asked on a later allocation and not the first. A pool whose threads asked it would be killed
/// with `SIGSYS` here; a pool that came out one thread wide would exit `REFUSED`.
#[test]
#[cfg(target_os = "linux")]
fn a_pool_built_inside_the_confinement_under_an_arena_limit_is_as_wide_as_the_machine() {
    let width = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let status = std::process::Command::new(
        std::env::current_exe().expect("a test binary knows where it is"),
    )
    .args(["--exact", "confined_probe", "--test-threads=1"])
    .env(PROBE_VARIABLE, "derive-wide")
    .env(WIDTH_VARIABLE, width.to_string())
    .env("MALLOC_ARENA_MAX", "1")
    .output()
    .expect("the probe runs")
    .status;
    assert_eq!(
        status.code(),
        Some(DERIVED),
        "a pool built inside the confinement could not derive on {width} threads: {status:?}"
    );
}

/// Carries the machine's width from the unconfined test to its confined probe, which cannot ask.
#[cfg(target_os = "linux")]
const WIDTH_VARIABLE: &str = "PDF_VFS_TEST_WIDTH";

/// The child half of the confinement tests, and not a test of anything by itself.
///
/// Run normally it does nothing, because the variable is unset. Run by [`run_probe`] it confines
/// itself exactly as `pdf-vfs-worker` does and then attempts the thing in question, reporting the
/// answer as an exit code — the only channel it has left.
#[test]
#[cfg(target_os = "linux")]
fn confined_probe() {
    let Ok(probe) = std::env::var(PROBE_VARIABLE) else {
        return;
    };

    // Opened before the confinement, because a confined process has no filesystem — which is the
    // whole reason a document reaches the real worker as a descriptor beside its open frame. This
    // is that descriptor, for the two probes about what a confined process may do with one.
    let handle = std::fs::File::open(committed(FIVE_PAGES)).expect("the committed document opens");
    let bytes = pdf_syntax::FileBytes::on_disk(&committed(FIVE_PAGES)).expect("a document");
    let two_images =
        pdf_syntax::FileBytes::on_disk(&committed(TWO_IMAGES_ON_A_PAGE)).expect("a document");

    let limits = pdf_vfs::confine().expect("a probe that cannot confine itself proves nothing");

    let permitted = match probe.as_str() {
        // `/proc/self/maps` rather than anything under `/etc`, because it is guaranteed to exist
        // and to be readable by this user: a failure here has to be the confinement.
        "open" => std::fs::File::open("/proc/self/maps").is_ok(),
        // One positional read of the header, which is `pread64` and nothing else; the answer is
        // checked so that a read that returned nothing would not count as permitted.
        "pread" => {
            use std::os::unix::fs::FileExt as _;
            let mut header = [0u8; 5];
            handle
                .read_at(&mut header, 0)
                .is_ok_and(|read| read == 5 && &header == b"%PDF-")
        }
        "fstat" => handle.metadata().is_ok(),
        // A `/BaseFont` that is *not* one of §9.6.2.2's fourteen, so the answer is looked for on
        // the machine before the compiled-in faces — which is the path that reads a directory.
        "substitute" => {
            let (bytes, _) = pdf_font::substitute::find(pdf_font::substitute::Request {
                family: pdf_font::substitute::Family::Serif,
                bold: false,
                italic: false,
                standard: false,
            });
            !bytes.is_empty() && !pdf_font::substitute::machine_fonts()
        }
        "socket" => std::net::UdpSocket::bind("127.0.0.1:0").is_ok(),
        "spawn" => std::process::Command::new("/bin/true").status().is_ok(),
        "derive" => {
            let worker = pdf_vfs::worker::InProcess::new(
                pdf_transform::Source::new(bytes),
                pdf_transform::Policy::default(),
                pdf_transform::Budget::default(),
                Some(limits.strips),
            );
            let derived = [
                Query::PageCount,
                Query::ExtractPage { page: 1 },
                Query::RenderPage { page: 1, dpi: 300 },
                Query::ExtractImages { page: 1 },
                Query::PageText { page: 1 },
                Query::AttachmentInventory,
                Query::Information,
                Query::MetadataStream,
                Query::Outline,
            ]
            .iter()
            .all(|question| worker.ask(question).is_ok());
            std::process::exit(if derived { DERIVED } else { REFUSED });
        }
        "derive-wide" => {
            // The width the unconfined parent read: this process can no longer ask the machine.
            let width = std::env::var(WIDTH_VARIABLE)
                .ok()
                .and_then(|width| width.parse::<usize>().ok());
            let wide =
                width == Some(limits.threads) && rayon::current_num_threads() == limits.threads;
            let worker = pdf_vfs::worker::InProcess::new(
                pdf_transform::Source::new(two_images),
                pdf_transform::Policy::default(),
                pdf_transform::Budget::default(),
                Some(limits.strips),
            );
            let derived = [
                Query::ExtractImages {
                    page: THE_PAGE_WITH_TWO,
                },
                Query::RenderPage {
                    page: THE_PAGE_WITH_TWO,
                    dpi: 300,
                },
            ]
            .iter()
            .all(|question| worker.ask(question).is_ok());
            for _ in 0..20 {
                rayon::broadcast(|_| {
                    let more: Vec<u8> = vec![3u8; 4 << 20];
                    std::hint::black_box(more.len());
                });
            }
            std::process::exit(if wide && derived { DERIVED } else { REFUSED });
        }
        other => panic!("no probe named {other}"),
    };

    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// `doc/todo/59`'s resource port: a face this broker can look up reaches the worker that cannot.
///
/// **ADR 0870's stated cost, measured on the mount and then paid.** That round stopped the
/// confined generator being killed for walking `/usr/share/fonts`, and wrote down what it cost:
/// four documents in the first sixty of `doc/pdf.js` name a CJK or Arabic face without embedding
/// it, and each of them is drawn from the compiled-in Latin faces instead — a whole page rather
/// than a glyph. `XiaoBiaoSong.pdf` is the first of the four.
///
/// The comparison is against the same tree mounted **in this process**, unconfined and with the
/// machine's own fonts, and it is byte identity on the mount's own PNG — which is what
/// `tests/read_corpus.rs` holds the two transports to on every document whose fonts are embedded
/// and had to exclude here. Offered, the confined answer is that answer; withheld, it is not.
///
/// The second assertion is the calibration and is what makes this a test of the port: without it,
/// a machine with no CJK face installed would pass the first one for the wrong reason.
/// `examples/faces_on_the_port` is the same measurement over a population.
#[test]
fn a_face_this_broker_can_look_up_reaches_a_generator_that_cannot() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/XiaoBiaoSong.pdf");
    if !path.is_file() {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    }

    let drawn = |workers: Box<dyn Workers>| {
        let vfs = Vfs::new(
            Box::new(FileBacking::new(&path)),
            workers,
            Config::default(),
        );
        let bytes = match vfs.open("/renders/150dpi/0001.png") {
            Ok(handle) => handle.bytes().to_vec(),
            Err(error) => panic!("a page draws: {error}"),
        };
        // A length and a sum rather than the pixels: a failed `assert_eq!` on a 300 kB PNG prints
        // all of it, and what a reader needs is whether the two are the page.
        let sum = bytes
            .iter()
            .fold(1_469_598_103_934_665_603u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
            });
        (bytes.len(), sum)
    };

    // One strip in this process, because the confined generator rasterises with one: pinning it
    // means a difference below is about the fonts rather than about the strip planner (ADR 0219).
    let here = drawn(Box::new(OneStrip));
    let offered = drawn(Box::new(ConfinedWorkers {
        faces: pdf_vfs::MachineFaces::Offered,
        ..ConfinedWorkers::default()
    }));
    let withheld = drawn(Box::new(ConfinedWorkers {
        faces: pdf_vfs::MachineFaces::Withheld,
        ..ConfinedWorkers::default()
    }));

    assert_eq!(
        offered, here,
        "the port was offered and the confined page is still not the one this process draws"
    );
    assert_ne!(
        withheld, here,
        "the calibration: without the port this document is exactly the fidelity ADR 0870 traded \
         away, and a run where the two agree is measuring a machine with no CJK face installed \
         rather than measuring the port"
    );
}

/// In-process workers that rasterise on one thread, so a comparison is of the fonts.
#[derive(Debug)]
struct OneStrip;

impl Workers for OneStrip {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        let source = match password {
            // A `Secret` of this generation's own, through the type's own buffer — which is what
            // `InProcessWorkers` does and for its reason.
            Some(secret) => {
                let mut lent = pdf_transform::Secret::new();
                lent.push_str(secret.reveal());
                pdf_transform::Source::with_password(bytes, lent)
            }
            None => pdf_transform::Source::new(bytes),
        };
        Ok(Box::new(pdf_vfs::worker::InProcess::new(
            source,
            policy,
            budget,
            Some(1),
        )))
    }
}

/// A worker that answers a page's images with names no generator produced, and every other
/// question honestly, in this process.
#[derive(Debug)]
struct NamesImages(&'static [&'static str]);

impl Workers for NamesImages {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        let honest = InProcessWorkers.spawn(bytes, password, policy, budget)?;
        Ok(Box::new(Lying {
            honest,
            names: self.0,
        }))
    }
}

/// [`NamesImages`]'s worker.
#[derive(Debug)]
struct Lying {
    honest: Box<dyn Worker>,
    names: &'static [&'static str],
}

impl Worker for Lying {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        match query {
            Query::ExtractImages { .. } => Ok(Answer::Files(
                self.names
                    .iter()
                    .map(|name| ((*name).to_owned(), b"image".to_vec()))
                    .collect(),
            )),
            other => self.honest.ask(other),
        }
    }
}

/// Review 2385's W04: a worker's image names that are not names a directory may hold — a parent,
/// a path, an empty one, one with an escape in it, a hidden one — are refused with the answer,
/// and the page's directory lists none of them. Each alone, beside an honest name, so that no one
/// of them hides behind another.
#[test]
fn a_worker_s_image_names_that_are_not_names_are_refused() {
    let cases: [&'static [&'static str]; 6] = [
        &["page-1.png", "../x"],
        &["page-1.png", "a/b"],
        &["page-1.png", ""],
        &["page-1.png", "c\u{1b}]0;t\u{7}"],
        &["page-1.png", ".hidden"],
        &["page-1.png", "r\u{202e}gnp.exe"],
    ];
    for hostile in cases {
        let vfs = Vfs::new(
            Box::new(FileBacking::new(committed(FIVE_PAGES))),
            Box::new(NamesImages(hostile)),
            Config::default(),
        );
        let error = vfs.list("/images/0001").expect_err("the answer is refused");
        assert!(
            error
                .to_string()
                .contains("not a name this directory may hold"),
            "{hostile:?}: {error}"
        );
    }
    let honest = Vfs::new(
        Box::new(FileBacking::new(committed(FIVE_PAGES))),
        Box::new(NamesImages(&["page-1.png", "page-2.png"])),
        Config::default(),
    );
    let listed = honest
        .list("/images/0001")
        .expect("honest names are listed");
    assert_eq!(listed.len(), 2, "{listed:?}");
}

/// A worker that says a document has `pages` pages of `text` bytes each and `images` empty images
/// on every one of them.
#[derive(Debug, Clone, Copy)]
struct Verbose {
    pages: usize,
    text: usize,
    images: usize,
}

impl Workers for Verbose {
    fn spawn(
        &self,
        _: pdf_syntax::FileBytes,
        _: Option<&pdf_transform::Secret>,
        _: pdf_transform::Policy,
        _: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(*self))
    }
}

impl Worker for Verbose {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        Ok(match query {
            Query::PageCount => Answer::Count(self.pages),
            Query::PageText { .. } => Answer::Bytes(vec![b'x'; self.text]),
            Query::ExtractImages { .. } => Answer::Files(
                (0..self.images)
                    .map(|image| (format!("{image:06}.png"), Vec::new()))
                    .collect(),
            ),
            _ => Answer::Absent,
        })
    }
}

fn told_by(worker: Verbose, config: Config) -> Vfs {
    Vfs::new(
        Box::new(FileBacking::new(committed(FIVE_PAGES))),
        Box::new(worker),
        config,
    )
}

/// Review 3208's B14: a page of more images than a directory may list is refused before one of
/// them is kept, so that asking about one of its names asks the worker again; at the ceiling the
/// page is listed and nothing is asked twice.
#[test]
fn a_page_of_more_images_than_a_directory_lists_is_refused_before_any_is_kept() {
    let of = |images: usize| {
        told_by(
            Verbose {
                pages: 1,
                text: 0,
                images,
            },
            Config {
                max_entries: 40,
                ..Config::default()
            },
        )
    };
    let past = of(41);
    for _ in 0..2 {
        match past.list("/images/0001") {
            Err(pdf_vfs::VfsError::TooManyEntries { count, ceiling, .. }) => {
                assert_eq!((count, ceiling), (41, 40));
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(past.stat("/images/0001/000000.png").is_err());
    assert_eq!(
        past.questions().repeated,
        2,
        "nothing of the answer was kept"
    );
    let at = of(40);
    assert_eq!(at.list("/images/0001").expect("listed").len(), 40);
    assert!(at.stat("/images/0001/000000.png").is_ok());
    assert_eq!(at.questions().repeated, 0);
}

/// Review 3208's B14: `text/document.txt` is refused at the ceiling the mount's budget gives one
/// stream, after no more of the document than fills it was asked for; a page is still read.
#[test]
fn the_joined_text_of_a_document_has_a_ceiling() {
    let of = |pages: usize| {
        let mut config = Config::default();
        config.budget.limits.max_stream_len = 10 * 1024 - 1;
        told_by(
            Verbose {
                pages,
                text: 1023,
                images: 0,
            },
            config,
        )
    };
    let held = of(10)
        .open("/text/document.txt")
        .expect("ten pages and nine form feeds are the ceiling exactly");
    assert_eq!(held.len(), 10 * 1024 - 1);
    let past = of(4096);
    match past.open("/text/document.txt") {
        Err(error @ pdf_vfs::VfsError::TooLong { .. }) => {
            assert_eq!(error.errno(), pdf_vfs::Errno::Overflow);
        }
        other => panic!("{other:?}"),
    }
    assert!(past.questions().asked < 20, "{:?}", past.questions());
    assert!(past.open("/text/0011.txt").is_ok());
}
