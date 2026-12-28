//! `quorra-print`: a PDF printed on Windows with no window, through the Print Document Package
//! API (RFC 0017 section 4.2 and section 4.3's silent mode, ADRs 4526 and 4527).
//!
//! ```text
//! quorra-print [options] FILE.pdf...
//! ```
//!
//! Each document is one job: read by `viewer-core` under the print intent, its losses decided at
//! the reader's level (ADR 4512), written by `print-job` as one XPS package, and handed to the
//! named or the default queue — or, under `--dry-run OUT`, written to a file on any system. The
//! report goes to standard output; the exit status is RFC 0017 section 4.2's, and for several documents
//! the largest of theirs. `--choose` opens the system's print dialog first (ADR 4541), `--wait`
//! follows each job in the queue (ADR 4543), and `--password-stdin` reads §7.6's password from
//! standard input (ADR 4544). `--max-spool` holds the package to a budget (ADR 4709),
//! `--no-fallback` refuses a region XPS cannot hold (ADR 4710), `--raster` sends every page as the
//! oracle's raster (ADR 4975), and `--report json` writes each
//! document's report as one JSON object (ADR 4711). The options RFC 0017 section 6 places in a later phase answer status
//! 9 and name the phase, rather than printing as though they had been honoured.
//!
//! The job is the library's (`print_windows::job`, ADR 4585), which `viewer-ffi`'s
//! `quorra_print_*` drives as well; this program reads its command line and its files, sets the
//! job one setting at a time, and prints the job's report. It holds no `unsafe`: every Windows
//! call is the library's, and takes only bytes the library wrote, names and settings.
#![forbid(unsafe_code)]
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line program: its report and its usage are its output"
)]

mod confined;
mod install;
mod options;
mod run;

use options::{Options, Refusal};
use pdf_sandbox::untrusted;
use print_windows::job::Status;
use run::{Ran, not_run};

/// RFC 0017 section 4.4's stated loss where a document is read in this process on Windows: what
/// does not confine it, and why it is read here — on Windows only `--unconfined` asks for it
/// (ADRs 5199 and 5238).
#[cfg(windows)]
fn confinement(_options: &Options) -> String {
    "Windows confinement is not installed for this job (RFC 0017 section 4.4): --unconfined asks \
     for it; decoders run in the worker process under the request deadline and MAX_PIXELS, and \
     the document is interpreted in this process"
        .to_owned()
}

/// RFC 0017 section 4.4's line where the program is built for another system, which spools nothing.
#[cfg(not(windows))]
fn confinement(_options: &Options) -> String {
    "Windows confinement is not installed (RFC 0017 section 4.4), and this build is not for \
     Windows: decoders run in the worker process, and the document is interpreted in this process"
        .to_owned()
}

/// A line of the report as a terminal is given it: a resource, a queue or a refusal named in it can
/// be the document's words or the worker's, so it is escaped and bounded (ADRs 4040, 10413). The
/// report as JSON is data for a program, and is written as JSON writes it.
fn shown(line: &str) -> String {
    untrusted::said(line, untrusted::SENTENCE_BYTES)
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments == ["--install"] {
        std::process::exit(install::install().code());
    }
    let options = match options::parse(&arguments) {
        Ok(options) => options,
        Err(Refusal::Help) => {
            println!("{}", options::USAGE);
            std::process::exit(Status::Printed.code());
        }
        Err(Refusal::Usage(why)) => {
            eprintln!("quorra-print: {why}\n{}", options::USAGE);
            std::process::exit(Status::Usage.code());
        }
        Err(Refusal::NotBuilt { option, phase }) => {
            eprintln!(
                "quorra-print: {option} is not built yet: RFC 0017 section 6 builds it in phase {phase}, \
                 and nothing was printed"
            );
            std::process::exit(Status::NotBuilt.code());
        }
    };
    let password = if options.password_stdin {
        match read_password() {
            Ok(password) => Some(password),
            Err(error) => {
                eprintln!("quorra-print: --password-stdin: standard input was not read: {error}");
                std::process::exit(Status::Unopened.code());
            }
        }
    } else {
        None
    };
    let mut worst = Status::Printed;
    for file in &options.files {
        let (lines, status, report) = job(file, &options, password.as_ref());
        if options.json {
            // One object a document, one to a line (ADR 4711 point 1), so a reader of several
            // documents' reports splits them at line ends.
            println!("{report}");
        } else {
            for line in &lines {
                println!("{}", shown(line));
            }
            println!("status: {}", status.code());
        }
        worst = worst.max(status);
    }
    std::process::exit(worst.code());
}

/// Reads `path`, refusing a file larger than `limit` before reading its contents into memory.
fn read_input(path: &str, limit: Option<u64>) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let file =
        std::fs::File::open(path).map_err(|error| format!("the file cannot be read: {error}"))?;
    let Some(max) = limit else {
        let mut bytes = Vec::new();
        std::io::BufReader::new(file)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("the file cannot be read: {error}"))?;
        return Ok(bytes);
    };
    if let Ok(metadata) = file.metadata()
        && metadata.is_file()
        && metadata.len() > max
    {
        return Err(format!(
            "the file is {} bytes, past the {max} a confined worker is given",
            metadata.len()
        ));
    }
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("the file cannot be read: {error}"))?;
    if u64::try_from(bytes.len()).map_or(true, |length| length > max) {
        return Err(format!(
            "the file is past the {max} bytes a confined worker is given"
        ));
    }
    Ok(bytes)
}

/// One document's job: its file read, the job run — here, or under `--confined` in a worker
/// (ADR 5077) — and, under `--dry-run`, its package written to the file named. Answers the
/// report's lines, the status, and the report as ADR 4711's object.
fn job(
    path: &str,
    options: &Options,
    password: Option<&viewer_core::Secret>,
) -> (Vec<String>, Status, serde_json::Value) {
    let limit = options
        .confined()
        .then_some(print_windows::confined::DOCUMENT_LIMIT);
    let bytes = match read_input(path, limit) {
        Ok(bytes) => bytes,
        Err(why) => {
            let confinement = confinement(options);
            let lines = vec![
                format!("document: {path}"),
                format!("confinement: {confinement}"),
                why,
            ];
            let report = not_run(
                path,
                Status::Unopened,
                &lines[2],
                &lines,
                options,
                &confinement,
            );
            return (lines, Status::Unopened, report);
        }
    };
    let ran = if options.confined() {
        match confined::run(path, &bytes, options, password) {
            Ok(ran) => ran,
            Err((confinement, why)) => {
                let lines = vec![
                    format!("document: {path}"),
                    format!("confinement: {confinement}"),
                    why,
                ];
                let report = not_run(
                    path,
                    Status::Unopened,
                    &lines[2],
                    &lines,
                    options,
                    &confinement,
                );
                return (lines, Status::Unopened, report);
            }
        }
    } else {
        run::run(
            path,
            bytes,
            options,
            password,
            &confinement(options),
            Box::new(print_windows::system::ThisProcess),
        )
    };
    dry_run(ran, options)
}

/// `--dry-run`'s file written from the package the job reached, and the report's last fields.
fn dry_run(ran: Ran, options: &Options) -> (Vec<String>, Status, serde_json::Value) {
    let Ran {
        mut lines,
        mut status,
        mut report,
        package,
    } = ran;
    let mut dry_run = serde_json::Value::Null;
    if let (Some(out), Some(package)) = (&options.dry_run, package) {
        let written = match std::fs::write(out, package) {
            Ok(()) => {
                lines.push(format!(
                    "dry run: the {} is written to {out}",
                    match options.route {
                        print_windows::job::Route::Xps => "package",
                        print_windows::job::Route::Gdi => "GDI band stream",
                    }
                ));
                None
            }
            Err(error) => {
                lines.push(format!("dry run: {out} could not be written: {error}"));
                status = Status::Unsent;
                Some(error.to_string())
            }
        };
        dry_run = serde_json::json!({ "path": out, "error": written });
    }
    if let Some(object) = report.as_object_mut() {
        object.insert("dry_run".to_owned(), dry_run);
        // ADR 5198's start times, which only a confined job has.
        object.entry("worker").or_insert(serde_json::Value::Null);
        // The program's status, which a dry run's unwritten file makes 7 after the job's own.
        object.insert("status".to_owned(), status.code().into());
        object.insert("lines".to_owned(), lines.clone().into());
    }
    (lines, status, report)
}

/// §7.6.4.1's password, the first line of standard input without its line ending, read once for
/// every document (ADR 4544). It never passes through the command line, where any process on the
/// machine could read it. An empty input is the empty password, as a document with no user
/// password is opened with.
fn read_password() -> std::io::Result<viewer_core::Secret> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    // Cut in place, so the password is never copied into a second buffer.
    let kept = line.trim_end_matches(['\n', '\r']).len();
    line.truncate(kept);
    Ok(viewer_core::Secret::from(line))
}
