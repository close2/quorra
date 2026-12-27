//! `quorra-print-worker`: the confined half of `quorra-print --confined` (RFC 0017 section 4.4's
//! phase 4, ADRs 5077 and 5157). Its broker starts it suspended with win32k's system calls refused
//! from its creation and holds it in a job object before it runs; it reads the policy back, greets
//! the broker, reads the job and the document from its standard input, runs the job
//! [`run::run`] runs in-process with every Windows call put to the broker, and reports on its
//! standard output. A start that asks for steps is a C caller's job (ADR 5254): the worker then
//! holds it and takes each step its broker sends, until the broker's end of the pipe closes.
//!
//! **It is a program of its own** because a process created with win32k refused cannot load
//! `user32.dll`, which `quorra-print` imports for its dialog and its question: this one names no
//! function of the library that reaches `user32.dll` or `gdi32.dll`, so neither is among its
//! imports, and CI reads its import table to say so.
#![forbid(unsafe_code)]
#![expect(
    clippy::print_stderr,
    reason = "a worker's last words go to its standard error, which its broker reads"
)]

#[expect(
    dead_code,
    reason = "the worker reads the options its broker parsed; the program's own uses of them — \
              its usage text, its files — are not the worker's"
)]
mod options;
mod run;

use print_windows::confined::{Brokered, Container, Finished, Token, Win32k, finish};
use print_windows::job::Status;

fn main() {
    std::process::exit(worker());
}

/// The worker's half, and its process's exit status: win32k refused, the job read from the
/// broker, run, and reported.
fn worker() -> i32 {
    // The document's images are decoded in this process, under its own layers, as the confined
    // viewer's are on Linux (ADR 0218): a process in an `AppContainer` may make no pipe — the
    // standard library's and `CreatePipe`'s are named pipes — so it can start no decoder of its
    // own, and asking for one drew no image (ADR 5289). The job's ceiling counts the decodes.
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    // Before a byte of the document is read (ADRs 5079 and 5157).
    let win32k = Win32k::as_started();
    let token = Token::as_started();
    let container = Container::as_started();
    let (system, start, document) = match Brokered::greet(
        Box::new(std::io::stdin()),
        Box::new(std::io::stdout()),
        &win32k,
        &token,
        &container,
    ) {
        Ok(greeted) => greeted,
        Err(error) => {
            eprintln!("quorra-print worker: the job did not arrive: {error}");
            return Status::Usage.code();
        }
    };
    if start.steps {
        // The process's one standard input and output, which `system` speaks over too: every
        // handle to them reads and writes the same buffered stream, in order.
        return match print_windows::job::drive(
            Box::new(system),
            &start,
            document,
            &mut std::io::stdin(),
            &mut std::io::stdout(),
        ) {
            Ok(()) => Status::Printed.code(),
            Err(error) => {
                eprintln!(
                    "quorra-print worker: a step did not read or its state was not sent: {error}"
                );
                Status::Unsent.code()
            }
        };
    }
    let finished = match options::parse(&start.arguments) {
        Ok(options) => {
            let password = start.password.map(viewer_core::Secret::from);
            let ran = run::run(
                &start.path,
                document,
                &options,
                password.as_ref(),
                &start.confinement,
                Box::new(system),
            );
            Finished {
                lines: ran.lines,
                status: ran.status.code(),
                report: ran.report,
                package: ran.package,
            }
        }
        // The broker parsed the same command line before it started the worker.
        Err(refusal) => {
            let why = format!("the broker's command line does not read: {refusal:?}");
            let lines = vec![
                format!("document: {}", start.path),
                format!("confinement: {}", start.confinement),
                why.clone(),
            ];
            let report = run::not_run(
                &start.path,
                Status::Usage,
                &why,
                &lines,
                &options::Options::default(),
                &start.confinement,
            );
            Finished {
                lines,
                status: Status::Usage.code(),
                report,
                package: None,
            }
        }
    };
    match finish(&mut std::io::stdout(), &finished) {
        Ok(()) => Status::Printed.code(),
        Err(error) => {
            eprintln!("quorra-print worker: the report was not sent: {error}");
            Status::Unsent.code()
        }
    }
}
