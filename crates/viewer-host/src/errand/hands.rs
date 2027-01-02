//! What is done with a file that was written, by other programs of this system: shown where it lies, given
//! to the mail program, or taken on to the next errand in a window of its own (ADR 11658).
//!
//! What a system cannot do is not offered ([`Hands::of_this_system`]). On Linux that is asked of the
//! directories of `PATH` and not of the programs, which are started only when a person presses the button.

use std::path::Path;
use std::process::{Command, Stdio};

use super::{Errand, WORD};
use crate::place::shown;
use crate::policy::{URI_HANDLER, file_url, gvariant_string};

/// The mail program's command on Linux, from the same package as [`URI_HANDLER`].
const MAIL: &str = "xdg-email";

/// What calls the file manager over the session's bus.
const BUS: &str = "gdbus";

/// What a window can have done with a file that was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hands {
    /// It is shown in its folder.
    pub shows: bool,
    /// It goes to the mail program, or to whatever else the system shares a file by.
    pub sends: bool,
    /// The next errand begins with it.
    pub goes_on: bool,
}

impl Hands {
    /// None of it, for a window whose program has not said that it does any.
    pub const NONE: Self = Self {
        shows: false,
        sends: false,
        goes_on: false,
    };

    /// What this system can do.
    #[must_use]
    pub fn of_this_system() -> Self {
        Self::of(is_a_program)
    }

    /// The same, where `there` answers which programs there are.
    pub(super) fn of(there: impl Fn(&str) -> bool) -> Self {
        let (shows, sends) = if cfg!(any(windows, target_os = "macos")) {
            // Explorer and Finder are always there. What shares a file with other programs is a call of the
            // system's own on both, which only a window of its own toolkit can make.
            (true, false)
        } else {
            (there(BUS) || there(URI_HANDLER), there(MAIL))
        };
        Self {
            shows,
            sends,
            goes_on: true,
        }
    }
}

/// Whether `name` is a file in one of `PATH`'s directories.
fn is_a_program(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|all| {
        std::env::split_paths(&all).any(|directory| directory.join(name).is_file())
    })
}

/// One way to have something done: a program and its words.
type Way = Command;

/// The file at `path` is shown where it lies.
///
/// # Errors
///
/// The sentence to say, where no program could be started for it. One that started and then failed is said
/// on the terminal and in *Notices*.
pub fn show_in_folder(path: &Path) -> Result<(), String> {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    begun(
        ways_to_show(&path),
        format!("The folder of {} was not shown.", shown(&path)),
    )
}

/// The ways to show the file at `path`, the better first.
fn ways_to_show(path: &Path) -> Vec<Way> {
    if cfg!(windows) {
        let mut explorer = Command::new("explorer.exe");
        let mut select = std::ffi::OsString::from("/select,");
        select.push(path);
        explorer.arg(select);
        return vec![explorer];
    }
    if cfg!(target_os = "macos") {
        let mut open = Command::new("open");
        open.arg("-R").arg(path);
        return vec![open];
    }
    let mut ways = Vec::new();
    // The file manager marks the file (the FileManager1 interface of freedesktop.org); where none answers,
    // its folder opens.
    if let Some(url) = file_url(path) {
        let mut bus = Command::new(BUS);
        bus.args(["call", "--session"])
            .args(["--dest", "org.freedesktop.FileManager1"])
            .args(["--object-path", "/org/freedesktop/FileManager1"])
            .args(["--method", "org.freedesktop.FileManager1.ShowItems"])
            .arg(format!("[{}]", gvariant_string(&url)))
            .arg("''");
        ways.push(bus);
    }
    if let Some(folder) = path.parent() {
        let mut open = Command::new(URI_HANDLER);
        open.arg(folder);
        ways.push(open);
    }
    ways
}

/// The file at `path` goes to the mail program, as the file of a new message.
///
/// # Errors
///
/// As [`show_in_folder`]'s.
pub fn send(path: &Path) -> Result<(), String> {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut mail = Command::new(MAIL);
    mail.arg("--attach").arg(&path);
    begun(
        vec![mail],
        format!("{} was not given to the mail program.", shown(&path)),
    )
}

/// `errand` begins with the file at `path`, in a window of its own, beside this one and its document. `read_by`
/// are the words that say who reads documents ([`crate::side::words`]).
///
/// # Errors
///
/// The sentence to say, where this program could not be started again.
pub fn begin(errand: Errand, path: &Path, read_by: &[&str]) -> Result<(), String> {
    let why = format!("{} was not begun.", errand.command());
    let program = std::env::current_exe().map_err(|error| format!("{why} {error}"))?;
    let mut again = Command::new(program);
    again.args(read_by).args([WORD, errand.word()]).arg(path);
    let mut child = again
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("{why} {error}"))?;
    // It is a window, which a person closes in hours or minutes; waited for so that it leaves nothing
    // behind, and how it ends is its own to say.
    std::thread::Builder::new()
        .name("next-errand".to_owned())
        .spawn(move || {
            let _ended = child.wait();
        })
        .map_err(|error| format!("The next window has nobody waiting for it: {error}"))?;
    Ok(())
}

/// Starts the first of `ways`; where it ends without having done it, the next, on a thread that waits.
fn begun(mut ways: Vec<Way>, failed: String) -> Result<(), String> {
    for way in &mut ways {
        way.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    let mut ways = ways.into_iter();
    let mut started = None;
    let mut why = String::new();
    for mut way in ways.by_ref() {
        match way.spawn() {
            Ok(child) => {
                started = Some(child);
                break;
            }
            Err(error) => why = error.to_string(),
        }
    }
    let Some(mut child) = started else {
        return Err(format!("{failed} {why}"));
    };
    std::thread::Builder::new()
        .name("shown-elsewhere".to_owned())
        .spawn(move || {
            // Explorer answers 1 where it did what it was asked.
            let mut done = child.wait().is_ok_and(|status| status.success()) || cfg!(windows);
            for mut way in ways {
                done = done || way.status().is_ok_and(|status| status.success());
            }
            if !done {
                crate::say!("note: {failed} The program for it ended with an error.");
            }
        })
        .map_err(|error| format!("This computer gave no room for it ({error})."))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On Linux a word is there where its program is; the two others always have their file manager.
    #[test]
    fn what_a_system_cannot_do_is_not_offered() {
        let none = Hands::of(|_| false);
        let all = Hands::of(|_| true);
        assert!(all.shows && all.goes_on && none.goes_on);
        if cfg!(any(windows, target_os = "macos")) {
            assert!(none.shows && !all.sends);
        } else {
            assert!(!none.shows && !none.sends && all.sends);
            assert!(Hands::of(|name| name == URI_HANDLER).shows);
        }
    }

    /// The file manager is asked to mark the file, by its address, and its folder is the second way.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_file_is_named_to_the_file_manager() {
        let ways = ways_to_show(Path::new("/home/a/it's 1.pdf"));
        let [bus, folder] = ways.as_slice() else {
            panic!("two ways: {ways:?}");
        };
        let words: Vec<_> = bus.get_args().collect();
        assert!(words.contains(&std::ffi::OsStr::new("['file:///home/a/it%27s%201.pdf']")));
        assert_eq!(folder.get_args().collect::<Vec<_>>(), ["/home/a"]);
    }
}
