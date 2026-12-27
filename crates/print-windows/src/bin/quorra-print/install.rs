//! `quorra-print --install` (ADRs 5197 and 10612): the one step an unpacked copy of these programs
//! takes before its first confined print. Windows starts a worker in an `AppContainer`, which may run
//! only a program that `ALL APPLICATION PACKAGES` may read and execute
//! (<https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation>); a folder under
//! Program Files grants that already, and one a person unzipped into their own profile does not.
//! This grants read and execute on each worker the archive ships, by name ([`shipped_workers`]): the
//! print's, without which nothing is printed, and the viewer's, each of which starts without its
//! container where it is not granted. It asks first with the check a start makes, grants where that
//! says no, and reads the grant back with it (ADR 10689).
//!
//! The grant is made by Windows' own `icacls`, from the system directory and never from `PATH`:
//! the files are the reader's own (they unpacked them), so no elevation is asked for, and nothing
//! else in the folder is changed. A file unpacked over one of them later is a new file with no
//! grant, so the step is taken again after each unpacking.

use std::path::{Path, PathBuf};

use print_windows::confined::{
    ANY_PACKAGE, APP_CONTAINER, WORKER_PROGRAM, container_may_run, shipped_workers,
};
use print_windows::job::Status;

/// What became of one worker: the line that says its container may run it, or why it may not.
type Outcome = Result<String, String>;

/// Every worker granted that was not already, each said on standard output; the status is 0 where
/// every one may be started in its container, 7 where one may not or none was reached, and 2 on a
/// system with no `AppContainer` to grant anything to.
pub(crate) fn install() -> Status {
    if !cfg!(windows) {
        println!(
            "install: an AppContainer is Windows', and this build is not for Windows: there is \
             nothing to grant"
        );
        return Status::Usage;
    }
    let (lines, status) = match granted() {
        Ok(outcomes) => said(&outcomes),
        Err(why) => (vec![format!("install: {why}")], Status::Unsent),
    };
    for line in lines {
        println!("{line}");
    }
    status
}

/// The lines for `outcomes`, and the status they come to: one worker that may not be started is
/// said with every other, and the whole is then no success (ADR 10689).
fn said(outcomes: &[Outcome]) -> (Vec<String>, Status) {
    let mut lines: Vec<String> = outcomes
        .iter()
        .map(|outcome| match outcome {
            Ok(line) | Err(line) => format!("install: {line}"),
        })
        .collect();
    let refused = outcomes.iter().filter(|outcome| outcome.is_err()).count();
    if refused == 0 {
        return (lines, Status::Printed);
    }
    lines.push(format!(
        "install: not done: {refused} of the {} workers here may not run in an AppContainer",
        outcomes.len()
    ));
    (lines, Status::Unsent)
}

/// Each worker in `folder` a grant is made on: every one of [`shipped_workers`] that is there. A
/// folder may hold the printing programs alone, and then only their worker is.
///
/// # Errors
///
/// That the print's own worker is not there, without which `--install` would grant what nothing
/// here needs and say it was done.
fn to_grant(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let program = |name: &str| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let print = program(WORKER_PROGRAM);
    if !print.is_file() {
        return Err(format!(
            "{} is not present beside this program",
            print.display()
        ));
    }
    Ok(shipped_workers()
        .map(program)
        .filter(|worker| worker.is_file())
        .collect())
}

/// What became of each of [`to_grant`]'s workers.
fn granted() -> Result<Vec<Outcome>, String> {
    let own = std::env::current_exe()
        .map_err(|error| format!("this program's own path is not known: {error}"))?;
    let folder = own
        .parent()
        .ok_or_else(|| format!("{} is in no folder", own.display()))?;
    let workers = to_grant(folder)?;
    let icacls = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("icacls.exe"));
    Ok(each(
        &workers,
        // The print worker's container stands for them all: the grant is to every package, and the
        // entry of one container is what no install makes.
        |worker| container_may_run(worker, APP_CONTAINER).map_err(|error| error.to_string()),
        |worker| match &icacls {
            Some(icacls) => grant(icacls, worker),
            None => Err(format!(
                "{} was not granted: SystemRoot is not set, so Windows' icacls cannot be found",
                worker.display()
            )),
        },
    ))
}

/// Each of `workers` that `may_run` does not already answer yes for given to `grant` and asked
/// again, whatever became of the one before it: a viewer's worker that cannot be granted is no
/// reason to leave the print's without its grant. A worker whose container may run it already is not
/// touched, so a folder under Program Files needs no administrator.
fn each(
    workers: &[PathBuf],
    may_run: impl Fn(&Path) -> Result<bool, String>,
    grant: impl Fn(&Path) -> Result<(), String>,
) -> Vec<Outcome> {
    workers
        .iter()
        .map(|worker| {
            let shown = worker.display();
            // A list that cannot be read is one a grant may still mend; the reading after it says.
            if may_run(worker) == Ok(true) {
                return Ok(format!(
                    "an AppContainer may run {shown} already, and nothing was changed on it"
                ));
            }
            grant(worker)?;
            match may_run(worker) {
                Ok(true) => Ok(format!(
                    "an AppContainer may run {shown}: ALL APPLICATION PACKAGES ({ANY_PACKAGE}) is \
                     granted read and execute on it"
                )),
                Ok(false) => Err(format!(
                    "the grant was made, and {shown} still does not grant the AppContainer read \
                     and execute (an entry on the file itself denies it)"
                )),
                Err(error) => Err(format!(
                    "the grant was made, and {shown} cannot be read back: {error}"
                )),
            }
        })
        .collect()
}

/// Read and execute granted on `worker` alone, with no inheritance flags, by `icacls`.
fn grant(icacls: &Path, worker: &Path) -> Result<(), String> {
    let output = std::process::Command::new(icacls)
        .arg(worker)
        .arg("/grant")
        .arg(format!("*{ANY_PACKAGE}:(RX)"))
        .output()
        .map_err(|error| {
            format!(
                "{} was not granted: {} did not run: {error}",
                worker.display(),
                icacls.display()
            )
        })?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{} refused the grant on {} ({}): {}",
        icacls.display(),
        worker.display(),
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// ADR 10612: each worker that is there is granted, nothing else in the folder is, and a folder
    /// without the print's own worker is refused.
    #[test]
    fn every_shipped_worker_in_the_folder_is_granted_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("quorra-install-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&folder));
        std::fs::create_dir_all(&folder).expect("a folder of this test's");
        let file = |name: &str| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        for name in ["pdf-sandbox-worker", "pdf-view-worker", "quorra-print"] {
            std::fs::write(file(name), b"").expect("a stand-in");
        }
        assert!(
            to_grant(&folder).is_err(),
            "the print's worker is not there"
        );
        std::fs::write(file(WORKER_PROGRAM), b"").expect("a stand-in");
        let mut granted = to_grant(&folder).expect("the print's worker is there");
        granted.sort();
        assert_eq!(
            granted,
            [
                file("pdf-sandbox-worker"),
                file("pdf-view-worker"),
                file(WORKER_PROGRAM)
            ]
        );
        drop(std::fs::remove_dir_all(&folder));
    }

    /// ADR 10689: a worker that cannot be granted, the first among them, keeps none after it from its
    /// grant; each is said, and the whole is not a success.
    #[test]
    fn a_worker_that_cannot_be_granted_stops_no_other_and_is_no_success() {
        let workers = ["pdf-media-worker", "pdf-view-worker", WORKER_PROGRAM].map(PathBuf::from);
        let given = RefCell::new(Vec::new());
        let outcomes = each(
            &workers,
            |worker| Ok(given.borrow().contains(&worker.to_path_buf())),
            |worker| {
                if *worker == workers[0] {
                    return Err(format!("{} is somebody else's", worker.display()));
                }
                given.borrow_mut().push(worker.to_path_buf());
                Ok(())
            },
        );
        assert_eq!(*given.borrow(), workers[1..]);
        let (lines, status) = said(&outcomes);
        assert_eq!(status, Status::Unsent);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[0].contains("somebody else's"), "{lines:?}");
        assert!(lines[2].contains(WORKER_PROGRAM), "{lines:?}");
        assert!(lines[3].contains("not done: 1 of the 3"), "{lines:?}");

        // A grant that is made and does not hold, and one that cannot be read, are none either.
        for answer in [Ok(false), Err("access is denied".to_owned())] {
            let outcomes = each(&workers, |_| answer.clone(), |_| Ok(()));
            assert!(outcomes.iter().all(Result::is_err), "{outcomes:?}");
            assert_eq!(said(&outcomes).1, Status::Unsent);
        }
    }

    /// ADR 10689: where every container may already run its worker, as under Program Files, nothing is
    /// asked of `icacls` and the install has succeeded.
    #[test]
    fn a_worker_its_container_may_run_already_is_not_granted_again() {
        let workers = ["pdf-view-worker", WORKER_PROGRAM].map(PathBuf::from);
        let outcomes = each(
            &workers,
            |_| Ok(true),
            |worker| panic!("{} is granted again", worker.display()),
        );
        let (lines, status) = said(&outcomes);
        assert_eq!(status, Status::Printed);
        assert!(
            lines.iter().all(|line| line.contains("already")),
            "{lines:?}"
        );
    }
}
