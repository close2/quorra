//! A job driven one step at a time in a confined worker (ADR 5254): the C ABI's job, whose caller
//! takes each step — choose, prepare, answer, deliver — and reads the job between them.
//!
//! ```text
//!   broker (the C caller's process)                    worker (quorra-print-worker)
//!   ───────────────────────────────                    ────────────────────────────
//!   start { steps: true } + document ─────────────────► PrintJob::open_with(Brokered)
//!   step { "state", settings }       ─────────────────► the job's state
//!                                    ◄───────────────── state { stage, status, report, … }
//!   step { "prepare", settings }     ─────────────────► job.prepare()
//!          call answered by the job's system ◄────────► Brokered: printers, ask, …
//!                                    ◄───────────────── state { …, package: true } + package
//!   …                                                   (the pipe's end ends the worker)
//! ```
//!
//! The worker holds the whole job, so the document is opened, read and written as a package only
//! there; the broker holds the settings, as the in-process job does, sends them with every step,
//! and reads back what the step left for the C caller's readers. Every call into the print system
//! is still the broker's, answered as `quorra-print --confined` answers it.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::wire::{self, Frame};
use super::{
    ANY_PACKAGE, APP_CONTAINER, Confined, ConfinedError, DOCUMENT_LIMIT, MEMORY_CEILING,
    PACKAGE_LIMIT, Policy, Start, TokenAtStart, Win32kAtStart, container_may_run,
};
use crate::system::PrintSystem;

/// `pdf_sandbox::WORKER_PROGRAM`, the decoder a worker starts for JBIG2 and JPEG 2000, which runs
/// in the worker's `AppContainer` and is looked for beside it; this crate does not link
/// `pdf-sandbox` to read the name.
pub const DECODER_PROGRAM: &str = "pdf-sandbox-worker";

/// The program named `name` beside this process's own: where `quorra-print` finds its worker, and
/// where a C caller's job finds it unless the caller names another.
///
/// # Errors
///
/// Why, where this process's own path is not known.
pub fn beside_this_program(name: &str) -> Result<PathBuf, String> {
    std::env::current_exe()
        .map(|own| own.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .map_err(|error| format!("this program's own path is not known: {error}"))
}

/// The program named `name` beside the loaded module (DLL or executable) containing this code,
/// falling back to [`beside_this_program`] when no sibling sits beside the module.
///
/// # Errors
///
/// Why, where neither module nor executable path is known.
pub fn beside_this_module(name: &str) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let module = crate::abi::confine::module_path()
            .map(|own| own.with_file_name(&file))
            .map_err(|error| format!("this module's own path is not known: {error}"));
        match module {
            Ok(path) if path.exists() => Ok(path),
            Ok(path) => match beside_this_program(name) {
                Ok(exe_sibling) if exe_sibling.exists() => Ok(exe_sibling),
                _ => Ok(path),
            },
            Err(module_error) => beside_this_program(name).map_err(|_| module_error),
        }
    }
    #[cfg(not(windows))]
    {
        beside_this_program(name)
    }
}

/// ADR 5197's check, before anything is created: the container may run `worker`, or the reason it
/// may not, naming the grant and the two ways on. `quorra-print-worker` decodes images in-process
/// (ADR 5289), so no separate decoder executable is checked.
///
/// # Errors
///
/// The reason, as a report's line.
pub fn granted(worker: &Path) -> Result<(), String> {
    match container_may_run(worker, APP_CONTAINER) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!(
            "the AppContainer {APP_CONTAINER} may not run {}: ALL APPLICATION PACKAGES \
             ({ANY_PACKAGE}) is not granted read and execute on it (ADR 5197); \
             `quorra-print --install` grants it on that program",
            worker.display()
        )),
        Err(error) => Err(format!(
            "the grant on {} cannot be read: {error}",
            worker.display()
        )),
    }
}

/// The broker's half of a stepped job: the worker, held, and the confinement line it was found
/// under.
#[derive(Debug)]
pub(crate) struct Stepped {
    worker: Confined,
    confinement: String,
    chosen_printer: Option<String>,
    chosen_devmode: Option<Vec<u8>>,
}

impl Stepped {
    /// `worker` started confined as `quorra-print --confined` starts its own (ADRs 5157, 5159,
    /// 5197, 5221), and given `document` to open as the job `name`.
    ///
    /// # Errors
    ///
    /// Why the worker was not started or did not take the document, as a report's line.
    pub(crate) fn start(
        worker: &Path,
        name: &str,
        document: &[u8],
        password: Option<&str>,
    ) -> Result<Self, String> {
        if u64::try_from(document.len()).map_or(true, |length| length > DOCUMENT_LIMIT) {
            return Err(format!(
                "the document is {} bytes, past the {DOCUMENT_LIMIT} a confined worker is given",
                document.len()
            ));
        }
        granted(worker)?;
        let mut confined = Confined::start(
            &mut Command::new(worker),
            MEMORY_CEILING,
            Win32kAtStart::Refused,
            TokenAtStart::Restricted,
            Some(APP_CONTAINER),
        )
        .map_err(|error| format!("the confined worker {}: {error}", worker.display()))?;
        let confinement = confined.installed().sentence();
        let start = Start {
            path: name.to_owned(),
            name: name.to_owned(),
            arguments: Vec::new(),
            password: password.map(str::to_owned),
            confinement: confinement.clone(),
            steps: true,
        };
        confined
            .send_start(&start, document)
            .map_err(|error| format!("the confined worker did not take the document: {error}"))?;
        Ok(Self {
            worker: confined,
            confinement,
            chosen_printer: None,
            chosen_devmode: None,
        })
    }

    /// The confinement line, [`super::Installed::sentence`] for this worker.
    pub(crate) fn confinement(&self) -> &str {
        &self.confinement
    }

    /// Whether a `"choose"` step in this worker session returned a printer and `DEVMODE`.
    pub(crate) fn has_chosen(&self) -> bool {
        self.chosen_devmode.is_some()
    }

    /// `step` sent, each call the worker puts while it takes it answered by `system` under
    /// `policy`, and the state it left read.
    ///
    /// # Errors
    ///
    /// [`ConfinedError`] where a frame does not read, violates `policy`, comes out of turn, or the
    /// worker ends.
    pub(crate) fn step(
        &mut self,
        step: &Value,
        policy: Policy,
        system: &mut dyn PrintSystem,
    ) -> Result<Frame, ConfinedError> {
        let mut policy =
            policy.with_choice(self.chosen_printer.clone(), self.chosen_devmode.clone());
        if let Err(error) = wire::write(&mut self.worker.input, step, &[]) {
            return Err(self.worker.ended(&error.to_string()));
        }
        loop {
            let frame = self.worker.next(PACKAGE_LIMIT)?;
            if frame.header.get("state").is_some() {
                if policy.chosen_devmode.is_some() {
                    self.chosen_printer = policy.chosen_printer;
                    self.chosen_devmode = policy.chosen_devmode;
                }
                return Ok(frame);
            }
            let (answer, payload) = policy.answer(&frame, system)?;
            if let Err(error) = wire::write(&mut self.worker.input, &answer, &payload) {
                return Err(self.worker.ended(&error.to_string()));
            }
        }
    }
}
