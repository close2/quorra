//! The suite's process split (ADR 2140, `doc/questions/A02`): the worker is confined, and a run
//! through it writes what the in-process route writes, byte for byte, for every verb.
//!
//! **What the equality rests on is that there is one program.** `quorra-transform-worker` runs the
//! file `quorra-transform` runs, over a world whose every answer is the machine's own; so a
//! difference here is the transport losing or reordering a byte, and nothing else can explain one.
//! The rest of this crate's tests run the binary by its default, which is the worker, so they hold
//! each verb's output to its oracle *through* the split; this file holds the split to the route it
//! replaced.

#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and the \
              confinement reached is printed for the reader of the run"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;

use scratch_dir::ScratchDir;

/// A committed document under `doc/`.
fn committed(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name)
}

/// A corpus document, where the corpus is checked out.
fn corpus(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    path.exists().then_some(path)
}

/// A new directory for one run's outputs, which no other run's files are in and which is removed
/// when the run lets go of it.
fn scratch(label: &str) -> ScratchDir {
    ScratchDir::new(&format!("pdf-transform-confined-{label}"))
}

/// What one run left: its status, its standard output and error, and every file it wrote.
#[derive(Debug, PartialEq, Eq)]
struct Ran {
    status: i32,
    stdout: Vec<u8>,
    stderr: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// Runs the program in a fresh directory, by the route `extra` selects.
fn run(arguments: &[&str], extra: Option<&str>) -> Ran {
    let dir = scratch(extra.map_or("worker", |_| "here"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_quorra-transform"));
    command.args(arguments).current_dir(&dir);
    if let Some(extra) = extra {
        command.arg(extra);
    }
    let output = command.output().expect("the program runs");
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in std::fs::read_dir(&at).expect("the directory is readable") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let name = path
                .strip_prefix(&dir)
                .expect("under the directory")
                .display()
                .to_string();
            files.insert(name, std::fs::read(&path).expect("the output is readable"));
        }
    }
    Ran {
        status: output.status.code().expect("the program exited"),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr)
            .lines()
            .filter(|line| !line.starts_with("note: --in-process:"))
            .flat_map(|line| [line, "\n"])
            .collect(),
        files,
    }
}

/// The worker is confined before it reads a byte, and says so in its greeting.
#[test]
fn the_worker_greets_its_broker_confined() {
    let worker = confined_transport::program_beside_executable(
        pdf_transform::confined::WORKER_PROGRAM,
        pdf_transform::confined::WORKER_PATH_VARIABLE,
    )
    .expect("cargo builds the worker beside the program for an integration test");
    let host = confined_transport::Host::start_under(
        &worker,
        &pdf_transform::confined::IDENTITY,
        pdf_sandbox::lockdown::Profile::Interpreter,
        &confined_transport::Canceller::new(),
    )
    .expect("the worker starts and greets");
    let confinement = host.confinement();
    println!("transform-worker: confined {confinement:?}");
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(
            confinement.is_enforced(),
            "the system-call filter or the Seatbelt profile is in force: {confinement:?}"
        );
        assert!(confinement.address_space_limit > 0, "{confinement:?}");
    }
    #[cfg(windows)]
    {
        assert_eq!(
            confinement.system_calls,
            pdf_sandbox::lockdown::SystemCalls::Windows(pdf_sandbox::lockdown::WindowsLayers {
                app_container: true,
                win32k_refused: true,
                restricted_token: true,
                sole_process: true,
            }),
            "every layer, the container where this build directory grants it (ADR 5197)"
        );
        assert_eq!(
            confinement.address_space_limit,
            4 << 30,
            "the interpreter's ceiling, held by the job (ADR 5350)"
        );
        assert_eq!(confinement.shortfall(), None);
    }
}

/// Every verb writes the same files, the same report and the same exit status through the worker
/// as in this process.
#[test]
fn every_verb_writes_what_the_in_process_route_writes() {
    let bpc = committed("PDF20_AN001-BPC.pdf");
    let bpc = bpc.to_str().expect("a path that is text");
    let af = committed("PDF20_AN002-AF.pdf");
    let af = af.to_str().expect("a path that is text");
    let payload = committed("PDF20_AN002-AF.pdf");
    let payload = payload.to_str().expect("a path that is text");
    let mut runs: Vec<Vec<&str>> = vec![
        vec!["render", bpc, "--dpi", "36", "-o", "page-%d.png"],
        vec![
            "render", bpc, "--dpi", "36", "--format", "pgm", "--pages", "1", "-o", "-",
        ],
        vec!["images", bpc, "--list"],
        vec!["images", bpc, "-o", "img-%d.png", "--report=json"],
        vec!["attachments", af, "--list"],
        vec!["attachments", af, "--save-all", "-o", "./"],
        vec![
            "attachments",
            bpc,
            "--attach",
            payload,
            "--name",
            "af.pdf",
            "-o",
            "out.pdf",
        ],
        vec!["split", bpc, "-o", "piece-%d.pdf"],
        vec!["merge", bpc, af, bpc, af, bpc, af, "-o", "merged.pdf"],
        vec!["pages", bpc, "--rotate", "+90:1-end", "-o", "turned.pdf"],
        vec!["optimize", bpc, "-o", "small.pdf"],
        vec!["redact", bpc, "-o", "redacted.pdf"],
        vec![
            "archive",
            bpc,
            "--to",
            "2b",
            "-o",
            "archived.pdf",
            "--report=json",
        ],
        vec!["render", bpc, "--pages", "99", "-o", "page-%d.png"],
        vec!["render", "absent.pdf", "-o", "page-%d.png"],
        vec!["no-such-verb"],
    ];
    let issue = corpus("issue2177.pdf");
    if let Some(issue) = issue.as_deref().and_then(Path::to_str) {
        runs.push(vec!["render", issue, "--dpi", "24", "-o", "page-%d.png"]);
    }
    let attachment = corpus("attachment.pdf");
    if let Some(attachment) = attachment.as_deref().and_then(Path::to_str) {
        runs.push(vec!["attachments", attachment, "--list"]);
        runs.push(vec![
            "attachments",
            attachment,
            "--save-all",
            "-o",
            "saved/",
        ]);
        runs.push(vec!["attachments", attachment, "--save-all", "-o", "./"]);
    }
    let masked = corpus("issue21570.pdf");
    if let Some(masked) = masked.as_deref().and_then(Path::to_str) {
        runs.push(vec!["images", masked, "-o", "img-%d.png"]);
        runs.push(vec!["images", masked, "--native", "-o", "img-%d"]);
    }
    let grey = corpus("images_1bit_grayscale.pdf");
    if let Some(grey) = grey.as_deref().and_then(Path::to_str) {
        runs.push(vec!["images", grey, "--list"]);
        runs.push(vec!["images", grey, "--native", "-o", "img-%d"]);
        runs.push(vec![
            "render",
            grey,
            "--restrictions",
            "ask",
            "-o",
            "page-%d.png",
        ]);
    }
    for arguments in &runs {
        let mut confined = run(arguments, None);
        let mut here = run(arguments, Some("--in-process"));
        if arguments.first() == Some(&"archive") {
            for ran in [&mut confined, &mut here] {
                let set_aside = set_aside_the_instant(ran);
                assert_eq!(
                    set_aside, 2,
                    "{arguments:?}: the instant and the identifier"
                );
            }
        }
        assert_eq!(confined, here, "{arguments:?}");
        println!(
            "transform-worker: {arguments:?}: exit {}, {} file(s), {} stdout byte(s) — the same",
            confined.status,
            confined.files.len(),
            confined.stdout.len()
        );
    }
}

/// Sets aside the two things in an archived file that depend on when the conversion ran, and
/// answers how many it found: the XMP history's `stEvt:when`, and the second string of the
/// trailer's `/ID`, which §14.4 makes a digest of the bytes written, that instant's included.
///
/// `archive` reads the machine's clock (`pdf_archive_convert::Clock::System`), and the two runs
/// compared here are two conversions: on a loaded machine they straddle a second. Each of the two
/// is overwritten by `#` at its own length, so every other byte of the file — the instant's
/// length and place included — is still compared.
fn set_aside_the_instant(ran: &mut Ran) -> usize {
    fn blank_between(bytes: &mut [u8], open: &[u8], close: &[u8], from: usize) -> Option<usize> {
        let find = |bytes: &[u8], what: &[u8], from: usize| {
            bytes
                .get(from..)?
                .windows(what.len())
                .position(|at| at == what)?
                .checked_add(from)
        };
        let inner = find(bytes, open, from)?.checked_add(open.len())?;
        let end = find(bytes, close, inner)?;
        bytes.get_mut(inner..end)?.fill(b'#');
        Some(end)
    }
    let mut found = 0_usize;
    for (name, bytes) in &mut ran.files {
        if !Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            continue;
        }
        let mut at = 0;
        while let Some(end) = blank_between(bytes, b"<stEvt:when>", b"</stEvt:when>", at) {
            found = found.saturating_add(1);
            at = end;
        }
        // The second of `/ID`'s two strings: past the first string's closing `>`.
        let second = bytes
            .windows(4)
            .position(|at| at == b"/ID ")
            .and_then(|id| {
                let closed = bytes.get(id..)?.iter().position(|&byte| byte == b'>')?;
                id.checked_add(closed)?.checked_add(1)
            });
        if let Some(second) = second
            && blank_between(bytes, b"<", b">", second).is_some()
        {
            found = found.saturating_add(1);
        }
    }
    found
}

/// A merge of more documents than the confinement has descriptors for still reads each one: the
/// fifth on arrives as its bytes (`confined::DOCUMENT_DESCRIPTORS`); on Windows every one does.
#[test]
fn a_merge_past_the_descriptor_ceiling_reads_every_input() {
    let bpc = committed("PDF20_AN001-BPC.pdf");
    let bpc = bpc.to_str().expect("a path that is text");
    let mut arguments = vec!["merge"];
    arguments.extend(std::iter::repeat_n(bpc, 9));
    arguments.extend(["-o", "merged.pdf"]);
    let confined = run(&arguments, None);
    assert!(
        confined.files.contains_key("merged.pdf"),
        "{}",
        confined.stderr
    );
    assert_eq!(confined, run(&arguments, Some("--in-process")));
}

/// Review 3208's B10: a name in a sentence reaches the terminal through one escape whichever
/// process reads the document, so the two routes print it alike and neither writes a control.
#[test]
fn a_name_with_an_escape_sequence_is_printed_alike_by_both_routes() {
    let arguments = ["optimize", "no\u{1b}[31mfile\u{202e}.pdf", "-o", "out.pdf"];
    for route in [None, Some("--in-process")] {
        let said = run(&arguments, route).stderr;
        assert!(said.contains("no\\u{1b}[31mfile\\u{202e}.pdf"), "{said:?}");
        assert!(
            !said.contains(['\u{1b}', '\u{202e}']),
            "{route:?} wrote a control: {said:?}"
        );
    }
}
