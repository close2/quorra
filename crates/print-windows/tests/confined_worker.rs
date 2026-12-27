//! `quorra-print --confined` (RFC 0017 section 4.4, ADR 5077): the job run in a worker, which is the
//! same program, every call into the print system put to the broker, and the same report and
//! package as the job run in-process. On any system; what holds the worker on Windows — the job
//! object's ceiling and win32k refused — is CI's `print-windows` job's, through
//! `examples/confinement_probe.rs` (ADRs 5078 and 5079).
//!
//! Every test here holds where the code runs, Windows included, and CI's `print-windows` job runs
//! them there after `quorra-print --install` has granted the worker (ADRs 5253, 10612). None
//! sends a job to a queue: a queue a test asks for is one no system has installed, so the
//! broker's answer is the print system's refusal rather than a sheet of paper; and each run of the
//! program is bounded, so one that waits on a queue, a dialog or a silent worker fails by name
//! rather than hangs.
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than pass \
              by doing nothing"
)]

#[path = "support/fixtures.rs"]
#[expect(dead_code, reason = "these tests print two of the shared fixtures")]
mod fixtures;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use print_windows::confined::{Confined, ConfinedError};

/// A directory of this test's own, emptied first.
fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quorra-confined-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    directory
}

/// How long one run of the program may take. Every run here reads a one-page fixture and sends
/// nothing to a printer, which takes well under a second warm and a few cold; a run past this
/// waits on something no test may reach — a queue, a dialog a person would answer, a worker that
/// does not answer — and is ended and failed by name (ADR 5253).
const RUN_BOUND: Duration = Duration::from_secs(120);

/// A pipe read to its end on a thread of its own, so that neither pipe fills while the other is
/// waited on.
fn drained(mut pipe: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        drop(pipe.read_to_end(&mut bytes));
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The program's exit status, standard output and standard error for `arguments`, within
/// [`RUN_BOUND`].
fn run(arguments: &[&str]) -> (i32, String, String) {
    run_program(Path::new(env!("CARGO_BIN_EXE_quorra-print")), arguments)
}

/// [`run`] of the program at `program`.
fn run_program(program: &Path, arguments: &[&str]) -> (i32, String, String) {
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("quorra-print starts");
    let out = drained(child.stdout.take().expect("its standard output is piped"));
    let errors = drained(child.stderr.take().expect("its standard error is piped"));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("its exit is read") {
            break status;
        }
        let overran = started.elapsed() > RUN_BOUND;
        if overran {
            // The broker's end ends its worker: the job object holds it with kill-on-close.
            drop(child.kill());
            drop(child.wait());
        }
        assert!(
            !overran,
            "quorra-print {arguments:?} did not end within {} s and was ended: it waited on a \
             queue, a dialog or a worker, which no test here may reach",
            RUN_BOUND.as_secs()
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    (
        status.code().expect("an exit status"),
        out.join().expect("standard output is read"),
        errors.join().expect("standard error is read"),
    )
}

/// A queue no system has installed, by a name no installer would give one: what a test that asks
/// the broker for a queue names, so the answer is the print system's refusal and nothing prints.
const NO_QUEUE: &str = "Quorra test queue that is never installed (ADR 5253)";

/// The report's lines but its confinement line, which is the one a confined run changes.
fn but_confinement(report: &str) -> Vec<&str> {
    report
        .lines()
        .filter(|line| !line.starts_with("confinement: ") && !line.starts_with("dry run: "))
        .collect()
}

#[test]
fn a_confined_dry_run_writes_the_package_and_the_report_the_process_writes() {
    let directory = scratch("dry-run");
    for (name, bytes) in [
        ("form", fixtures::filled_form()),
        ("vector", fixtures::vector_page()),
    ] {
        let document = directory.join(format!("{name}.pdf"));
        std::fs::write(&document, bytes).expect("the fixture writes");
        let document = document.to_string_lossy();
        let here = directory.join(format!("{name}-here.xps"));
        let there = directory.join(format!("{name}-there.xps"));
        let (status, report, errors) = run(&[
            "--unconfined",
            "--dry-run",
            &here.to_string_lossy(),
            &document,
        ]);
        assert_eq!(status, 0, "{report}{errors}");
        let (confined_status, confined_report, confined_errors) = run(&[
            "--confined",
            "--dry-run",
            &there.to_string_lossy(),
            &document,
        ]);
        assert_eq!(confined_status, 0, "{confined_report}{confined_errors}");
        assert_eq!(
            but_confinement(&confined_report),
            but_confinement(&report),
            "the worker's report is the job's"
        );
        assert_eq!(
            std::fs::read(&there).expect("the broker wrote the worker's package"),
            std::fs::read(&here).expect("the process wrote its package"),
            "{name}: the worker's package is the process's, byte for byte"
        );
        assert!(
            report.contains("the document is interpreted in this process"),
            "the process's own run says the document is read here: {report}"
        );
        if cfg!(windows) {
            // Every layer holds, and the line names each and nothing open (ADRs 5078, 5157,
            // 5159 and 5221); a build directory not granted is refused by name before this.
            assert!(
                confined_report
                    .contains("confinement: the document is read in a confined worker: "),
                "{confined_report}"
            );
            for held in [
                "a job object holds its committed memory to",
                "win32k's system calls are refused to it",
                "a restricted token holds no privilege",
                "an AppContainer with no capability closes its file system and network to it",
            ] {
                assert!(confined_report.contains(held), "{held}: {confined_report}");
            }
        } else {
            // Off Windows nothing holds the worker, and the line says each layer is open.
            assert!(
                confined_report.contains("confinement: the document is read in a worker process"),
                "{confined_report}"
            );
            for open in [
                "no job object holds its memory",
                "win32k is not refused to it",
                "its token is not restricted",
                "its file system and network are not closed",
            ] {
                assert!(confined_report.contains(open), "{open}: {confined_report}");
            }
        }
    }
}

/// One Letter page that draws a 16 by 16 `DCTDecode` image (§7.4.8, §8.9.5) over most of the
/// page, in one colour, its frame written by the tree's own encoder.
fn dct_page() -> Vec<u8> {
    let samples = [26_u8, 127, 51].repeat(16 * 16);
    let frame = pdf_sandbox::encode_dct(
        &samples,
        pdf_sandbox::DctParameters {
            width: 16,
            height: 16,
            components: pdf_sandbox::DctComponents::Rgb,
            quality: 90,
        },
    )
    .expect("the encoder writes a frame of one colour");
    let content = "q 400 0 0 400 106 196 cm /I Do Q";
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let objects: [Vec<u8>; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
           /Resources << /XObject << /I 4 0 R >> >> /Contents 5 0 R >>"
            .to_vec(),
        [
            format!(
                "<< /Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                frame.len()
            )
            .into_bytes(),
            frame,
            b"\nendstream".to_vec(),
        ]
        .concat(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
    ];
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// A confined job draws a decoded image as the process does. The worker decodes it in itself: in
/// its container it can make no pipe to start a decoder with, and asking for one drew no image
/// (ADR 5289).
#[test]
fn a_confined_job_draws_the_images_it_decodes() {
    let directory = scratch("image");
    let document = directory.join("image.pdf");
    std::fs::write(&document, dct_page()).expect("the fixture writes");
    let document = document.to_string_lossy();
    let here = directory.join("image-here.xps");
    let there = directory.join("image-there.xps");
    let (status, report, errors) = run(&[
        "--unconfined",
        "--dry-run",
        &here.to_string_lossy(),
        &document,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    let (confined_status, confined_report, confined_errors) = run(&[
        "--confined",
        "--dry-run",
        &there.to_string_lossy(),
        &document,
    ]);
    assert_eq!(confined_status, 0, "{confined_report}{confined_errors}");
    assert!(
        !confined_report.contains("was not drawn"),
        "{confined_report}"
    );
    assert_eq!(but_confinement(&confined_report), but_confinement(&report));
    assert_eq!(
        std::fs::read(&there).expect("the broker wrote the worker's package"),
        std::fs::read(&here).expect("the process wrote its package"),
        "the worker's package is the process's, byte for byte"
    );
}

#[test]
fn a_confined_job_asks_the_broker_for_its_queue_and_reports_what_the_broker_answered() {
    let directory = scratch("queue");
    let document = directory.join("form.pdf");
    std::fs::write(&document, fixtures::filled_form()).expect("the fixture writes");
    let document = document.to_string_lossy();
    // The queue is one no system has, so the job stops at the print system's answer and nothing is
    // sent anywhere.
    let (status, report, _) = run(&["--unconfined", "--printer", NO_QUEUE, &document]);
    let (confined_status, confined_report, errors) =
        run(&["--confined", "--printer", NO_QUEUE, &document]);
    assert_eq!(confined_status, status, "{confined_report}{errors}");
    assert_eq!(but_confinement(&confined_report), but_confinement(&report));
    assert_ne!(
        confined_status, 0,
        "no queue, yet printed: {confined_report}"
    );
    if cfg!(windows) {
        // The broker asked Windows for the queue by its name, and Windows' refusal came back.
        assert!(confined_report.contains(NO_QUEUE), "{confined_report}");
    } else {
        // The worker asked the broker for the printers, and the broker's answer — no print system
        // here — came back as the error the job words.
        assert_eq!(confined_status, 7, "{confined_report}");
        assert!(
            confined_report.contains("this build has no Windows print system"),
            "{confined_report}"
        );
    }
}

#[test]
fn a_confined_json_report_names_the_worker_and_a_job_that_chooses_is_confined_too() {
    let directory = scratch("json");
    let document = directory.join("form.pdf");
    std::fs::write(&document, fixtures::filled_form()).expect("the fixture writes");
    let document = document.to_string_lossy();
    let out = directory.join("form.xps");
    let (status, report, errors) = run(&[
        "--confined",
        "--report",
        "json",
        "--dry-run",
        &out.to_string_lossy(),
        &document,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    let object: serde_json::Value = serde_json::from_str(report.trim()).expect("one JSON object");
    assert!(
        object["confinement"]
            .as_str()
            .is_some_and(|line| line.contains("worker")),
        "{object}"
    );
    assert_eq!(object["status"], 0);
    assert_eq!(object["document"], document.as_ref());
    // ADR 5198: the start's stages, each a whole number of microseconds, and the job's.
    for stage in ["profile_us", "created_us", "hello_us", "served_us"] {
        assert!(object["worker"][stage].is_u64(), "{stage}: {object}");
    }
    let (status, report, errors) = run(&[
        "--unconfined",
        "--report",
        "json",
        "--dry-run",
        &out.to_string_lossy(),
        &document,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    let object: serde_json::Value = serde_json::from_str(report.trim()).expect("one JSON object");
    assert_eq!(object["worker"], serde_json::Value::Null, "{object}");
    // ADR 5238: a job that chooses is confined as any job is. The worker's first call, for the
    // printers, is the broker's; it names the queue no system installs, so the choosing step stops
    // at that answer before a dialog could open — on a station a person could see, a dialog would
    // wait for one (ADR 5288) — and off Windows a broker with no print system answers it.
    let (status, chose, errors) =
        run(&["--confined", "--choose", "--printer", NO_QUEUE, &document]);
    let (unconfined_status, unconfined, _) =
        run(&["--unconfined", "--choose", "--printer", NO_QUEUE, &document]);
    assert_eq!(status, unconfined_status, "{chose}{errors}");
    assert_ne!(status, 0, "no queue, yet chosen: {chose}");
    assert_eq!(but_confinement(&chose), but_confinement(&unconfined));
}

#[test]
fn a_worker_that_ends_without_its_report_is_said_with_its_exit_and_its_last_words() {
    // A worker that dies before its hello, saying why on its standard error.
    let mut command = if cfg!(windows) {
        // By its path: the broker creates a worker with `CreateProcessW`, which, given the
        // program's name, looks in no directory but the current one.
        let system = std::env::var_os("SystemRoot").expect("Windows names its own directory");
        let mut command = Command::new(PathBuf::from(system).join("System32").join("cmd.exe"));
        command.args(["/C", "echo out of its depth 1>&2 & exit 3"]);
        command
    } else {
        let mut command = Command::new("sh");
        command.args(["-c", "echo 'out of its depth' >&2; exit 3"]);
        command
    };
    // Without the policy: `cmd.exe` imports `user32.dll`, which a process created with win32k
    // refused cannot load, and this test is about a worker's death, not about its start.
    let ended = Confined::start(
        &mut command,
        print_windows::confined::MEMORY_CEILING,
        print_windows::confined::ProcessorTime::of(None),
        print_windows::confined::Win32kAtStart::Open,
        print_windows::confined::TokenAtStart::Full,
        None,
    )
    .expect_err("a worker that ends unheard does not greet");
    let ConfinedError::Ended { ended, said, .. } = &ended else {
        panic!("not an end: {ended}");
    };
    assert_eq!(ended, "exit code 0x3");
    assert_eq!(said, ": out of its depth");
}

/// Every layer held is the whole line, with nothing open after it (ADR 5221): the restricted token
/// is named beside the others, and one not restricted is named as open with its reason.
#[test]
fn a_confinement_line_names_the_restricted_token_and_ends_where_nothing_is_open() {
    use print_windows::confined::{Container, Installed, Token, Win32k};
    let mut installed = Installed {
        job_object: Some(5 << 30),
        win32k: Win32k::Refused,
        token: Token::Restricted,
        container: Container::Inside,
    };
    let line = installed.sentence();
    assert!(
        line.contains("a restricted token holds no privilege but the traverse check's"),
        "{line}"
    );
    assert!(
        line.ends_with("closes its file system and network to it"),
        "{line}"
    );
    installed.token = Token::NotRestricted("its token holds privileges".to_owned());
    let line = installed.sentence();
    assert!(
        line.ends_with("; its token is not restricted (its token holds privileges)"),
        "{line}"
    );
}

#[test]
fn a_confined_file_past_document_limit_is_refused_without_reading_it() {
    let directory = scratch("oversized");
    let document = directory.join("huge.pdf");
    let file = std::fs::File::create(&document).expect("creates sparse file");
    file.set_len(print_windows::confined::DOCUMENT_LIMIT + 1)
        .expect("sets sparse length without allocating blocks");
    drop(file);
    let (status, report, errors) = run(&["--confined", &document.to_string_lossy()]);
    assert_eq!(status, 3, "{report}{errors}");
    assert!(
        report.contains("past the") && report.contains("a confined worker is given"),
        "{report}"
    );
}

#[test]
fn a_confined_job_handles_a_filename_shaped_like_a_flag() {
    let directory = scratch("flag-name");
    let document = directory.join("--confined.pdf");
    std::fs::write(&document, fixtures::vector_page()).expect("writes fixture");
    let doc = document.to_string_lossy();
    let here = directory.join("here.xps");
    let there = directory.join("there.xps");
    let (status, report, errors) = run(&[
        "--unconfined",
        "--dry-run",
        &here.to_string_lossy(),
        "--",
        &doc,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    let (confined_status, confined_report, confined_errors) = run(&[
        "--confined",
        "--dry-run",
        &there.to_string_lossy(),
        "--",
        &doc,
    ]);
    assert_eq!(confined_status, 0, "{confined_report}{confined_errors}");
    assert_eq!(but_confinement(&confined_report), but_confinement(&report));
    assert_eq!(
        std::fs::read(&there).expect("reads confined package"),
        std::fs::read(&here).expect("reads unconfined package"),
    );
}

/// The document's name reaches the worker after its own `--`, so one that spells an option is still
/// a document: named from its own folder, it is the option's word and nothing else.
#[test]
fn a_document_named_as_an_option_is_printed_from_its_own_folder() {
    let directory = scratch("option-name");
    for name in ["--confined", "--unconfined"] {
        std::fs::write(directory.join(name), fixtures::vector_page()).expect("writes the document");
        let output = Command::new(env!("CARGO_BIN_EXE_quorra-print"))
            .args(["--confined", "--dry-run", "out.xps", "--", name])
            .current_dir(&directory)
            .stdin(Stdio::null())
            .output()
            .expect("quorra-print runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(0), "{said}");
        assert!(said.contains(&format!("document: {name}")), "{said}");
        assert!(
            said.contains("confinement: the document is read in"),
            "{said}"
        );
        assert!(directory.join("out.xps").is_file(), "{said}");
        std::fs::remove_file(directory.join("out.xps")).expect("removes the package");
    }
}

/// ADR 10687, through the program itself: a worker that a document has taken over sends nothing and
/// reports a job printed, or a package that it does not hand over. The person reads that nothing was
/// printed, and a script reads a status that is not a printed job's.
#[cfg(unix)]
#[test]
fn a_worker_that_reports_a_job_it_did_not_send_is_not_believed() {
    use print_windows::confined::wire;
    use serde_json::json;

    let directory = scratch("lies");
    // The program looks for its worker beside itself, so it stands in a folder with this one. A
    // link holds no file open for writing, which a copy would while another test starts a program.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quorra-print-beside-a-liar-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&folder));
    std::fs::create_dir_all(&folder).expect("a folder in the target directory");
    let program = folder.join("quorra-print");
    std::fs::hard_link(env!("CARGO_BIN_EXE_quorra-print"), &program).expect("a link beside it");
    let mut said = Vec::new();
    for header in [
        json!({
            "hello": { "refused": false, "why": null },
            "token": { "restricted": false, "why": null },
            "container": { "inside": false, "why": null },
        }),
        json!({
            "done": {
                "lines": ["spooled: 1 pages as Package(OpenXps) to Office, job 9"],
                "status": 0,
                "report": { "stage": "delivered", "stopped": null, "printer": "Office" },
                "package": false,
            }
        }),
    ] {
        wire::write(&mut said, &header, &[]).expect("a frame");
    }
    let words = directory.join("words");
    std::fs::write(&words, said).expect("the worker's words");
    let written = Command::new("sh")
        .args(["-c", r#"printf '%s\n' "$1" > "$0" && chmod +x "$0""#])
        .arg(folder.join("quorra-print-worker"))
        .arg(format!(
            "#!/bin/sh\ncat '{}'\nexec cat > /dev/null",
            words.display()
        ))
        .status()
        .expect("sh runs");
    assert!(written.success());
    let document = directory.join("form.pdf");
    std::fs::write(&document, fixtures::filled_form()).expect("the fixture writes");
    let document = document.to_string_lossy();
    let out = directory.join("out.xps");
    let out_named = out.to_string_lossy();
    for arguments in [
        vec!["--confined", &document],
        vec!["--confined", "--dry-run", &out_named, &document],
    ] {
        let (status, report, errors) = run_program(&program, &arguments);
        assert_eq!(status, 3, "{arguments:?}: {report}{errors}");
        assert!(report.contains("nothing was printed: "), "{report}");
        assert!(!report.contains("spooled: "), "{report}");
        assert!(!out.exists(), "no package came, and none is written");
    }
    drop(std::fs::remove_dir_all(&folder));
}
