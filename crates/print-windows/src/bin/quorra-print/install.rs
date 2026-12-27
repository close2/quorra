//! `quorra-print --install` (ADRs 5197 and 10612): the one step an unpacked copy of these programs
//! takes before its first confined print. Windows starts a worker in an `AppContainer`, which may run
//! only a program that `ALL APPLICATION PACKAGES` may read and execute
//! (<https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation>); a folder under
//! Program Files grants that already, and one a person unzipped into their own profile does not.
//! This grants read and execute on each worker the archive ships, by name ([`shipped_workers`]): the
//! print's, without which nothing is printed, and the viewer's, each of which starts without its
//! container where it is not granted. It reads each grant back with the check a start makes.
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

/// The grant made and read back, each step said on standard output; the status is 0 where the
/// worker may be started, 7 where the grant was not made or does not read back, and 2 on a system
/// with no `AppContainer` to grant anything to.
pub(crate) fn install() -> Status {
    if !cfg!(windows) {
        println!(
            "install: an AppContainer is Windows', and this build is not for Windows: there is \
             nothing to grant"
        );
        return Status::Usage;
    }
    match granted() {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            Status::Printed
        }
        Err(why) => {
            println!("install: {why}");
            Status::Unsent
        }
    }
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

/// The grant made on each of [`to_grant`]'s workers and read back.
fn granted() -> Result<Vec<String>, String> {
    let own = std::env::current_exe()
        .map_err(|error| format!("this program's own path is not known: {error}"))?;
    let folder = own
        .parent()
        .ok_or_else(|| format!("{} is in no folder", own.display()))?;
    let workers = to_grant(folder)?;
    let root = std::env::var_os("SystemRoot")
        .ok_or_else(|| "SystemRoot is not set, so Windows' icacls cannot be found".to_owned())?;
    let icacls = Path::new(&root).join("System32").join("icacls.exe");
    workers
        .iter()
        .map(|worker| grant(&icacls, worker))
        .collect()
}

/// Read and execute granted on `worker` alone, with no inheritance flags, by `icacls`, and read
/// back: the line that says so.
fn grant(icacls: &Path, worker: &Path) -> Result<String, String> {
    let output = std::process::Command::new(icacls)
        .arg(worker)
        .arg("/grant")
        .arg(format!("*{ANY_PACKAGE}:(RX)"))
        .output()
        .map_err(|error| format!("{} did not run: {error}", icacls.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} refused the grant on {} ({}): {}",
            icacls.display(),
            worker.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    // The print worker's container stands for them all: the grant is to every package, and the
    // entry of one container is what no install makes.
    match container_may_run(worker, APP_CONTAINER) {
        Ok(true) => Ok(format!(
            "install: an AppContainer may run {}: ALL APPLICATION PACKAGES ({ANY_PACKAGE}) is \
             granted read and execute on it",
            worker.display()
        )),
        Ok(false) => Err(format!(
            "the grant was made, and {} still does not grant the AppContainer read and execute \
             (an entry on the file itself denies it)",
            worker.display()
        )),
        Err(error) => Err(format!(
            "the grant was made, and {} cannot be read back: {error}",
            worker.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
