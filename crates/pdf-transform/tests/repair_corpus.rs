//! Every damaged file of the corpus, and files damaged here, through `repair` (ADR 11220).
//!
//! What a repair promises is asked of each: the copy opens, a reader mends nothing in it, and its
//! pages draw as the damaged file's do. The files are the corpus's own that this reader has to mend
//! something in, and whole files of the corpus damaged in the ways a file is damaged: cut at the
//! end, its table of contents written over, a hole of zero bytes, and its line ends changed by a
//! transfer.
//!
//! A repair that is refused is counted by its sentence, and a page that draws differently or a copy
//! that still has something to mend is printed with the file's name.
//!
//! # Running it
//!
//! ```text
//! RAYON_NUM_THREADS=8 cargo test -p pdf-transform --test repair_corpus -- --ignored --nocapture
//! ```

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    reason = "test code: a run that cannot read its corpus must fail loudly, its census counts \
              files and pages, and the census output is the point of the run"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pdf_transform::repair::{Account, PageState, Picture, RepairPlan};
use pdf_transform::{Budget, Listed, MemorySinks, Plan, Policy, Secret, Source, apply};

#[path = "../../pdf-model/tests/support/corpus_passwords.rs"]
#[expect(
    dead_code,
    reason = "the references' spelling of a password is the oracle's; this walk hands the document to nothing but this tree"
)]
mod corpus_passwords;

/// Fails the gate if this build cannot reach the sandboxed image decoder (trap 10).
///
/// The damaged file and its copy are drawn by the same build, so without the worker they would agree on
/// pages whose images are missing.
fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!(
            "the sandboxed image decoder is not available, so both sides of every comparison \
             would be drawn without CCITT, JBIG2 or JPEG 2000 images: {error}"
        );
    }
}

/// The corpus files, or `None` when the submodule is not checked out.
fn corpus() -> Option<Vec<PathBuf>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    files.sort();
    (!files.is_empty()).then_some(files)
}

/// What was counted over one set of files.
#[derive(Default)]
struct Tally {
    whole: usize,
    damaged: usize,
    nothing_left: usize,
    complete: usize,
    guessed: usize,
    pages: usize,
    pages_not_complete: usize,
    pages_empty: usize,
    found_again: usize,
    same: usize,
    differ: usize,
    not_drawn: usize,
    not_compared: usize,
    refused: BTreeMap<String, Vec<String>>,
}

/// The account of one file, or why there is none.
fn account(name: &str, bytes: Vec<u8>) -> Result<Account, String> {
    let source = match corpus_passwords::corpus_password(name) {
        Some(known) => Source::with_password(bytes, Secret::from(known.password.to_owned())),
        None => Source::new(bytes),
    };
    let plan = Plan::Repair(RepairPlan {
        source: 0,
        names: None,
        whole_too: false,
        compare_for: Duration::from_secs(20),
    });
    let budget = Budget {
        max_pixels: 1 << 24,
        ..Budget::default()
    };
    let report = apply(
        &plan,
        &[source],
        &MemorySinks::new(),
        &Policy::default(),
        &budget,
    )
    .map_err(|refusal| refusal.to_string())?;
    report
        .listed
        .into_iter()
        .find_map(|listed| match listed {
            Listed::Repair(account) => Some(*account),
            _ => None,
        })
        .ok_or_else(|| "no account".to_owned())
}

impl Tally {
    /// Counts one file.
    fn add(&mut self, name: &str, bytes: Vec<u8>) {
        let account = match account(name, bytes) {
            Ok(account) => account,
            Err(why) => {
                self.refused.entry(why).or_default().push(name.to_owned());
                return;
            }
        };
        if !account.is_damaged() {
            self.whole += 1;
            return;
        }
        self.damaged += 1;
        let count = |of: &dyn Fn(&pdf_transform::repair::PageDone) -> bool| {
            account.pages.iter().filter(|page| of(page)).count()
        };
        self.complete += usize::from(account.complete() == account.pages_there_should_be());
        self.guessed += usize::from(account.order_is_a_guess);
        self.pages += account.pages.len();
        self.pages_not_complete += count(&|page| page.state == PageState::Incomplete);
        self.pages_empty += count(&|page| page.state == PageState::Empty);
        self.found_again += count(&|page| page.found_again);
        self.same += count(&|page| page.picture == Picture::Same);
        self.not_drawn += count(&|page| matches!(page.picture, Picture::NotDrawn(_)));
        self.not_compared += count(&|page| page.picture == Picture::NotCompared);
        let differ = count(&|page| page.picture == Picture::Differs);
        self.differ += differ;
        if differ > 0 {
            println!("  {name}: {differ} pages differ");
        }
        match &account.left {
            Some(left) if left.is_empty() => self.nothing_left += 1,
            Some(left) => {
                for one in left {
                    for class in &one.classes {
                        println!("  {name}: left in the copy: {}", class.name);
                    }
                    if one.classes.is_empty() {
                        println!("  {name}: left in the copy: {}", one.what.key());
                    }
                }
            }
            None => println!("  {name}: no copy: {}", account.headline()),
        }
    }

    /// Prints the counts.
    fn say(&self, what: &str) {
        println!(
            "repair, {what}: {} files whole, {} damaged; of these {} copies with nothing left to \
             mend, {} with every page complete, {} with a guessed order; {} pages: {} not \
             complete, {} empty, {} found again; {} drawn the same, {} different, {} not drawn, \
             {} not compared",
            self.whole,
            self.damaged,
            self.nothing_left,
            self.complete,
            self.guessed,
            self.pages,
            self.pages_not_complete,
            self.pages_empty,
            self.found_again,
            self.same,
            self.differ,
            self.not_drawn,
            self.not_compared
        );
        for (why, names) in &self.refused {
            println!("  refused {}: {why} ({})", names.len(), names.join(", "));
        }
    }
}

/// The file's name.
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .expect("a file of the corpus has a name")
}

#[test]
#[ignore = "a walk over the corpus"]
fn the_corpus_s_damaged_files() {
    require_the_sandbox();
    let Some(files) = corpus() else {
        println!("repair: the corpus is not checked out");
        return;
    };
    let mut tally = Tally::default();
    for path in files {
        tally.add(
            &name_of(&path),
            std::fs::read(&path).expect("the file reads"),
        );
    }
    tally.say("the corpus");
    assert_eq!(tally.differ, 0, "a page of a copy draws otherwise");
}

/// One way a file is damaged.
type Damage = (&'static str, fn(Vec<u8>) -> Vec<u8>);

/// The four ways, each as it happens: a download that stops, a program that writes over the end, a
/// disk that gives back zeros, and a transfer that takes the file for text.
const DAMAGES: [Damage; 4] = [
    ("cut at three quarters", |mut bytes| {
        bytes.truncate(bytes.len() / 4 * 3);
        bytes
    }),
    ("table of contents written over", |mut bytes| {
        let mut from = 0;
        while let Some(at) = find(&bytes, b"startxref", from) {
            for byte in bytes.iter_mut().skip(at).take(20) {
                *byte = b' ';
            }
            from = at;
        }
        let mut from = 0;
        while let Some(at) = find(&bytes, b"xref", from) {
            for byte in bytes.iter_mut().skip(at).take(60) {
                *byte = b'#';
            }
            from = at;
        }
        bytes
    }),
    ("a hole of zero bytes", |mut bytes| {
        let from = bytes.len() / 2;
        let long = (bytes.len() / 20).min(4096);
        for byte in bytes.iter_mut().skip(from).take(long) {
            *byte = 0;
        }
        bytes
    }),
    ("line ends changed", |bytes| {
        let mut out = Vec::with_capacity(bytes.len());
        for byte in bytes {
            if byte == b'\n' {
                out.push(b'\r');
            }
            out.push(byte);
        }
        out
    }),
];

/// Where `what` stands at or after `from`.
fn find(bytes: &[u8], what: &[u8], from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(what.len())
        .position(|window| window == what)
        .map(|at| at + from)
}

#[test]
#[ignore = "a walk over the corpus"]
fn whole_files_damaged_here() {
    require_the_sandbox();
    let Some(files) = corpus() else {
        println!("repair: the corpus is not checked out");
        return;
    };
    // One in nine, which is a hundred files: enough to meet every way a producer writes a file.
    let files: Vec<PathBuf> = files.into_iter().step_by(9).collect();
    let mut differ = 0;
    for (what, damage) in DAMAGES {
        let mut tally = Tally::default();
        for path in &files {
            let bytes = std::fs::read(path).expect("the file reads");
            tally.add(&name_of(path), damage(bytes));
        }
        tally.say(what);
        differ += tally.differ;
    }
    assert_eq!(differ, 0, "a page of a copy draws otherwise");
}
