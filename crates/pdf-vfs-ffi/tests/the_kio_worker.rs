//! `kio/` built with `cmake`, loaded by KIO, and driven through the protocol.
//!
//! **This is the only instrument in the round that loads the plugin.** The Rust tests test the
//! core, `a_c_program_drives_the_abi` tests the ABI, and `header_and_library_agree` tests those
//! two against each other; none of them makes KIO read the plugin's metadata, decide that `pdf:`
//! is served there, fork `kioworker`, and send it a command over a socket. `kio/test/
//! drive_the_worker.cpp` is a KIO *client* — the same jobs a file manager runs — and this test
//! builds both halves and compares what came back with what RFC 0003 says the tree is.
//!
//! # What it does not establish, said plainly
//!
//! It is not Dolphin and it never sees a desktop session. It says nothing about how a listing is
//! rendered, nothing about the `archiveMimetype` association that makes a click on a PDF enter it
//! as a folder, and nothing about a person's experience of any of it. Those need a KDE session;
//! this needs a `QCoreApplication`.
//!
//! # Why a skip here is not a hole
//!
//! `doc/todo/02` §2's sequence has to stay green on a machine with no KDE, which is the whole
//! reason `kio/` is outside the cargo workspace. So: no `cmake` on the machine, or no ECM, Qt 6
//! or KF6 for it to find, and this test **prints what is missing and returns** — the shape
//! `viewer-ffi`'s C driver uses for a machine with no `cc`. Anything else that goes wrong in the
//! configure or the build is a failure, because a plugin that will not compile against a
//! toolchain that *is* there is a defect rather than an absence.

// `clippy.toml` sets `allow-expect-in-tests`, so this attribute is fulfilled by the `.expect`s in
// `what_came_back` — an ordinary function — and by none of the ones inside the `#[test]` itself.
// Worth knowing, because an expectation nothing fulfils is *itself* an error under
// `RUSTFLAGS="-D warnings"`: this file had no helper for one revision of it and the attribute
// failed the build.
#![expect(
    clippy::expect_used,
    reason = "test code: a figure the harness did not print must fail loudly rather than pass by \
              doing nothing"
)]

use std::path::Path;

#[path = "../../../tools/conformance/test-support/cargo_artifacts.rs"]
mod cargo_artifacts;
use cargo_artifacts::Artifacts;
use std::process::Command;

/// Whether a program answers `--version`.
fn present(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

/// The variable whose presence accepts a run with no session bus, in which `KDirNotify`'s
/// announcements are not judged.
const WITHOUT_BUS: &str = "PDFVIEWER_KIO_WITHOUT_BUS";

/// The sentence `cmake` prints when a `find_package` found nothing.
///
/// Told apart from every other configure failure on purpose: a missing package is this machine's
/// business and a syntax error in `kio/CMakeLists.txt` is ours.
fn a_package_is_missing(said: &str) -> bool {
    said.contains("Could not find a package configuration file") || said.contains("Could NOT find")
}

/// Whether `dbus-run-session` is here to give the harness a private session bus.
///
/// KIO's change notification travels on the session bus, which a test machine need not have
/// running; `dbus-run-session` gives the harness and every worker KIO starts for it a private
/// one (review 2395's F08). A machine that built the plugin has KIO, and KIO's own packages
/// bring the bus; one without it fails here by name, because a pass that dropped the
/// announcements' assertions would say they were checked. A machine where that is known and
/// accepted says so in `WITHOUT_BUS`, and the run then prints that they were not judged
/// (ADR 8009).
fn session_bus() -> bool {
    let bus = present("dbus-run-session");
    if !bus {
        assert!(
            std::env::var_os(WITHOUT_BUS).is_some(),
            "no dbus-run-session on this machine (Debian's dbus-daemon package), so KDirNotify's \
             announcements cannot be heard; install it, or set {WITHOUT_BUS}=1 to accept a run \
             that does not judge them"
        );
        println!(
            "not judged: KDirNotify's announcements, since {WITHOUT_BUS} accepts a machine with no \
             dbus-run-session"
        );
    }
    bus
}

#[test]
fn kio_loads_the_plugin_browses_the_tree_and_writes_two_verbs_through_it() {
    if !present("cmake") {
        println!("skipped: no cmake on this machine");
        return;
    }
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_root.join("../..");
    let artifacts = Artifacts::new(&workspace).expect("the native Cargo profile is identified");
    let private = artifacts.fixtures();
    let library = artifacts
        .library("pdf-vfs-ffi")
        .expect("the matching cdylib is built");
    let library_dir = library.parent().expect("the cdylib has a parent");
    let worker = artifacts
        .executable("pdf-vfs", "pdf-vfs-worker", &[])
        .expect("the matching confined worker is built");
    // CMake caches and plugin placement are writable state of this invocation, too.
    let build = private.join("kio-face");
    let configured = Command::new("cmake")
        .arg("-S")
        .arg(crate_root.join("../../kio"))
        .arg("-B")
        .arg(&build)
        .arg(format!(
            "-DQUORRA_VFS_INCLUDE_DIR={}",
            crate_root.join("include").display()
        ))
        .arg(format!("-DQUORRA_VFS_LIBRARY={}", library.display()))
        .output()
        .expect("cmake runs");
    if !configured.status.success() {
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&configured.stdout),
            String::from_utf8_lossy(&configured.stderr)
        );
        assert!(
            a_package_is_missing(&said),
            "cmake refused kio/CMakeLists.txt for a reason that is not a missing package:\n{said}"
        );
        println!("skipped: this machine has cmake and not the KDE toolchain:\n{said}");
        return;
    }
    let compiled = Command::new("cmake")
        .args(["--build"])
        .arg(&build)
        .output()
        .expect("cmake builds");
    assert!(
        compiled.status.success(),
        "the plugin did not build:\n{}{}",
        String::from_utf8_lossy(&compiled.stdout),
        String::from_utf8_lossy(&compiled.stderr)
    );

    // KIO finds a worker by scanning `kf6/kio/` under every plugin directory, so the plugin is
    // put where an installed one would be and `QT_PLUGIN_PATH` names the root of that layout.
    // Nothing here installs into the system: the whole point is that this runs in a build tree.
    let plugins = build.join("plugins/kf6/kio");
    std::fs::create_dir_all(&plugins).expect("a plugin directory beside the build");
    std::fs::copy(build.join("pdf.so"), plugins.join("pdf.so")).expect("the plugin is placed");

    let document = workspace.join("doc/PDF20_AN001-BPC.pdf");
    let scratch = build.join("scratch.pdf");
    std::fs::copy(&document, &scratch).expect("a scratch copy the write verbs may change");

    let bus = session_bus();
    let drive = |level: &str, scratch: &Path| {
        let mut command = if bus {
            let mut wrapped = Command::new("dbus-run-session");
            wrapped.arg("--").arg(build.join("drive_the_worker"));
            wrapped
        } else {
            Command::new(build.join("drive_the_worker"))
        };
        command
            .arg(document.canonicalize().expect("the note is on disk"))
            .arg(scratch)
            .env("QT_PLUGIN_PATH", build.join("plugins"))
            // The confined generator is beside cargo's output rather than beside `kioworker`, so
            // it is named. `pdf_vfs::WORKER_PATH_VARIABLE` exists for exactly this.
            .env("PDF_VFS_WORKER", &worker)
            // The plugin was linked against a library in the build tree, which no loader looks in.
            .env("LD_LIBRARY_PATH", library_dir);
        match level {
            "" => command.env_remove("PDF_KIO_RESTRICTIONS"),
            word => command.env("PDF_KIO_RESTRICTIONS", word),
        };
        command.output().expect("the harness runs")
    };

    let ran = drive("", &scratch);
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the KIO client failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );

    what_came_back(&said);
    if bus {
        what_was_announced(&said);
    }
    the_level_it_opens_at(&drive, &document, &build);
}

/// Review 2395's F08: what the worker told every file manager after its two commits.
///
/// A name here is a position, so a deletion renumbers every per-page directory at once, and RFC
/// 0003 section 5.4 makes a `KDirNotify` emission what keeps positional names safe. Each directory
/// held after a commit is announced, and each held before and not after is announced removed.
fn what_was_announced(said: &str) {
    let line = |prefix: &str| -> Option<String> {
        said.lines()
            .find_map(|line| line.strip_prefix(prefix))
            .map(str::to_owned)
    };
    let words = |text: &str| -> Vec<String> {
        text.split([' ', ';'])
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let deleted = line("notified after the delete: added ")
        .expect("the harness heard the worker announce the deletion");
    let (added, removed) = deleted
        .split_once("; removed")
        .expect("the line names both halves");
    let (added, removed) = (words(added), words(removed));
    for directory in ["/", "/pages", "/images", "/text", "/images/0004"] {
        assert!(
            added.iter().any(|one| one == directory),
            "{directory} renumbered and was not announced: {deleted}"
        );
    }
    for gone in ["/pages/0005.pdf", "/images/0005"] {
        assert!(
            removed.iter().any(|one| one == gone),
            "{gone} went and was not announced: {deleted}"
        );
    }
    let inserted = line("notified after the insert: added ")
        .expect("the harness heard the worker announce the insertion");
    assert!(
        words(&inserted).iter().any(|one| one == "/images/0005"),
        "the inserted page's directory was not announced: {inserted}"
    );
}

/// `CLAUDE.md` principle 3's level, chosen by the one channel a KIO worker has (ADR 0874's
/// decision 4 in `pdfworker.cpp`).
///
/// Two properties, and each is one a wrong reading would lose: a level the plugin *knows* changes
/// nothing about a document that restricts nothing, and a word it does not know is a refusal
/// naming the word rather than a silent fall back to off.
///
/// **The *ask* level itself is not driven here and cannot be**: `messageBox` needs a client with a
/// UI delegate, and this harness is a `QCoreApplication` with no session — ADR 0869's own honest
/// limit, unchanged. The two round trips are driven end to end at the boundary below this one, in
/// `a_c_program_drives_the_abi.rs`, and in `pdf-vfs`'s own suite over both transports.
fn the_level_it_opens_at(
    drive: &dyn Fn(&str, &Path) -> std::process::Output,
    document: &Path,
    build: &Path,
) {
    let second = build.join("scratch-on.pdf");
    std::fs::copy(document, &second).expect("a second scratch copy");
    let ran = drive("on", &second);
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(
        ran.status.success(),
        "a level the plugin knows broke a document that restricts nothing:\n{said}\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    what_came_back(&said);

    let third = build.join("scratch-nonsense.pdf");
    std::fs::copy(document, &third).expect("a third scratch copy");
    let ran = drive("sideways", &third);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(
        said.contains("is not one of off, on, ask, warn"),
        "a level nobody defines is refused by name:\n{said}"
    );
}

/// What KIO handed the client, checked here rather than in the C++.
fn what_came_back(said: &str) {
    for expected in [
        // RFC 0003 section 4's tree, through a `listDir` a file manager would make.
        "root: pages renders images text attachments meta",
        "pages: 0001.pdf 0002.pdf 0003.pdf 0004.pdf 0005.pdf",
        // A `get` of exactly as many bytes as the `stat` promised, which is what "agreeing with
        // the stat 1" says and is RFC 0003 section 5.5's whole point: an estimate would truncate
        // the page for every reader, the ffmpegfs lesson that section records. **The number is
        // not written here**, and that is a correction rather than laziness: a change to the
        // transform suite alone has moved an extracted page from 36 265 bytes to 36 997 with
        // nothing about this face changed (ADRs 0862 and 0865). A derived file's length is the
        // writer's figure, so pinning it here would make this face's gate fail for the transform suite's
        // reasons. What binds is the agreement, and it is read off both lines below.
        "stat: 0001.pdf, directory 0, ",
        ", type application/pdf",
        "beginning %PDF-, agreeing with the stat 1",
        // Section 5.3's three refusals, each reaching the *job's* error string as the core's own
        // sentence rather than as KIO's canned category. This is the half FUSE cannot carry, and
        // the reason this face is worth building at all.
        "mkdir: /fonts: this directory is the document's own shape",
        "rename: /pages/0001.pdf -> /pages/0002.pdf: a rename inside pages/ is a reorder",
        "put into text/: /text/0001.txt: editing a page's text through a byte stream",
        // `CLAUDE.md` principle 3's *warn* channel, arriving at a KIO job as `KJob::warning`.
        "the document said: §7.5.6 leaves a deleted object's bytes in the file",
        // Section 5.2's verbs, through KIO's own `del` and `put`, over a scratch copy — and the
        // listing renumbers, which is what makes an ordinal a position.
        "after the delete: 4 page(s)",
        // Review 2395's F14: a listing and a stat describe `pages/` one way, with the document's
        // time — the listing used to say read-only where the stat said writable.
        "pages access: listed 755 statted 755, timed 1 1",
        // Review 2395's F15: a put onto a page that exists is KIO's "already exists" without the
        // Overwrite flag, and with it the page replaced by the copied page (A1532, ADR 4233) — so
        // the count stays at four, where an insertion under a person who answered "replace"
        // would have made it five.
        "put onto 0002 without overwrite: already exists 1",
        "put onto 0002 with overwrite: replaced",
        // Both jobs are told what the overwrite stages, in the core's answer to
        // `quorra_vfs_overwrite_meaning` (ADR 4241, ADR 4253): the refused one before its
        // "replace?" question, the replacing one as it runs. A replacement is one update
        // (ADR 4239), which is what the sentence says.
        "the job without overwrite was told: Writing over /pages/0002.pdf puts every page of the \
         copied document in this page's place, as one update appended to the file.",
        "the job with overwrite was told: Writing over /pages/0002.pdf puts every page of the \
         copied document in this page's place, as one update appended to the file.",
        "after the overwrites: 4 page(s)",
        "after the insert: 5 page(s)",
        // Review 2395's F09: an upload past what one write may hold, refused by name.
        "too large: supplied ",
        "ok",
    ] {
        assert!(
            said.contains(expected),
            "KIO did not answer with {expected:?}"
        );
    }
    // And every refusal names its `errno` beside the sentence, so a script reading the error
    // string still has the number the core chose. Counted rather than matched once, because
    // three refusals sharing one substring is trap 27's shape.
    assert_eq!(
        said.matches("(EPERM)").count(),
        3,
        "each of section 5.3's three refusals carries its errno"
    );
    // The upload is refused at the block that passes `pdf_vfs::Config::max_staged_bytes` (512
    // MiB), so the worker asked for no more than that and a block or two in flight — where it
    // used to read all 600 first.
    let large = said
        .lines()
        .find_map(|line| line.strip_prefix("too large: supplied "))
        .expect("the harness reports the large upload");
    let supplied: u64 = large
        .split(' ')
        .next()
        .and_then(|count| count.parse().ok())
        .expect("a count of mebibytes");
    assert!(
        supplied <= 514 && large.contains("(EFBIG)"),
        "the worker read {large} before refusing"
    );
    // The two byte counts, read off the lines rather than written down. They have to be equal —
    // that is RFC 0003 section 5.5 — and the page has to be a page rather than an empty answer
    // that would satisfy equality trivially.
    let number_after = |prefix: &str| -> Option<u64> {
        said.lines()
            .find_map(|line| line.strip_prefix(prefix))
            .and_then(|rest| rest.split(' ').next())
            .and_then(|count| count.parse::<u64>().ok())
    };
    let stated = number_after("stat: 0001.pdf, directory 0, ")
        .expect("the harness prints the size the stat stated");
    let read = number_after("get: ").expect("the harness prints the size the get returned");
    assert_eq!(
        stated, read,
        "a stat that states a size the get does not deliver truncates the page for every reader"
    );
    assert!(
        stated > 1000,
        "{stated} bytes is not a page of the application note"
    );
}
