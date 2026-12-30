//! A test's own directory under the system's temporary one: made new, so that nothing another run
//! left is in it, and removed when the test lets go of it.
//!
//! A name built from the process id alone is not a test's own. nextest runs every test as a
//! process, the kernel hands a dead process's id to a later one, and a directory a failed or
//! killed run left behind is then the later test's directory, with the dead run's files in it.
//! `create_dir_all` takes it silently. So the directory is made with `create_dir`, which fails
//! where the name exists, and the next serial is tried; a leftover is passed over, never entered
//! and never removed — it may be a live run's, and it may be another user's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A directory this test made and nobody else holds, removed when dropped.
///
/// It reads as the [`Path`] it is, so `dir.join(..)` and `&dir` where a `&Path` is wanted both
/// work.
#[derive(Debug)]
pub(crate) struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    /// A new, empty directory named `<label>-<process>-<serial>` under the temporary directory,
    /// every character of `label` outside ASCII letters, digits, `-`, `_` and `.` written as `-`.
    ///
    /// # Panics
    ///
    /// Where the temporary directory cannot be written: a test with nowhere to write has no
    /// result to report.
    #[allow(
        clippy::panic,
        clippy::allow_attributes,
        reason = "test support: a test that cannot make its directory fails loudly"
    )]
    pub(crate) fn new(label: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir();
        // One path component: a label that prints a target or a path (`PDF/A-2b`) names no
        // directory under another.
        let label: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!("{label}-{}-{serial}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self { path },
                // Another run's, live or dead: passed over, and the next serial asked for.
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!(
                    "the temporary directory {} is not writable: {error}",
                    root.display()
                ),
            }
        }
    }
}

thread_local! {
    /// The directories [`ScratchDir::until_the_test_ends`] made on this thread.
    static OF_THIS_TEST: std::cell::RefCell<Vec<OfThisTest>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A directory the thread of a test holds, removed when that thread ends.
struct OfThisTest(PathBuf);

impl Drop for OfThisTest {
    /// Removes the directory. A failure is only said: a panic while a thread's own values are
    /// dropped aborts the process, and the tests still running in it.
    fn drop(&mut self) {
        match std::fs::remove_dir_all(&self.0) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                eprintln!("{} could not be removed: {error}", self.0.display());
            }
            _ => {}
        }
    }
}

impl ScratchDir {
    /// [`ScratchDir::new`]'s directory held by the test's thread rather than by a value, for a
    /// fixture that hands back something other than a path: it is removed when the test's thread
    /// ends, which is also where the test failed.
    ///
    /// Not for a `#[gtk4::test]`, which runs on the toolkit's thread, and that one lives until the
    /// process is gone: such a test holds a [`ScratchFile`] or a [`ScratchDir`].
    #[allow(
        dead_code,
        clippy::allow_attributes,
        reason = "shared by tests of which some need only a directory held by a value"
    )]
    pub(crate) fn until_the_test_ends(label: &str) -> PathBuf {
        let made = std::mem::ManuallyDrop::new(Self::new(label));
        OF_THIS_TEST.with_borrow_mut(|held| held.push(OfThisTest(made.path.clone())));
        made.path.clone()
    }
}

/// A file in a [`ScratchDir`] of its own, or of its own and the files [beside it](Self::beside),
/// which goes with the last of them. It reads as the file's [`Path`].
#[allow(
    dead_code,
    clippy::allow_attributes,
    reason = "shared by tests of which some need only a directory"
)]
#[derive(Debug)]
pub(crate) struct ScratchFile {
    path: PathBuf,
    /// Held for its removal.
    directory: std::sync::Arc<ScratchDir>,
}

#[allow(
    dead_code,
    clippy::allow_attributes,
    reason = "shared by tests of which some need only a directory"
)]
impl ScratchFile {
    /// `name` in a new directory labelled `label`, not written yet.
    pub(crate) fn new(label: &str, name: &str) -> Self {
        let directory = ScratchDir::new(label);
        Self {
            path: directory.join(name),
            directory: std::sync::Arc::new(directory),
        }
    }

    /// `bytes` in the file `name` of a new directory labelled `label`.
    ///
    /// # Panics
    ///
    /// Where the file cannot be written, for [`ScratchDir::new`]'s reason.
    pub(crate) fn holding(label: &str, name: &str, bytes: impl AsRef<[u8]>) -> Self {
        let file = Self::new(label, name);
        file.write(bytes.as_ref());
        file
    }

    /// `bytes` in the file `name` of this file's directory, for a document that names another by
    /// where it stands.
    ///
    /// # Panics
    ///
    /// Where the file cannot be written, for [`ScratchDir::new`]'s reason.
    pub(crate) fn beside(&self, name: &str, bytes: impl AsRef<[u8]>) -> Self {
        let file = Self {
            path: self.directory.join(name),
            directory: std::sync::Arc::clone(&self.directory),
        };
        file.write(bytes.as_ref());
        file
    }

    #[allow(
        clippy::panic,
        clippy::allow_attributes,
        reason = "test support: a test that cannot write its file fails loudly"
    )]
    fn write(&self, bytes: &[u8]) {
        if let Err(error) = std::fs::write(&self.path, bytes) {
            panic!("{} could not be written: {error}", self.path.display());
        }
    }
}

impl std::ops::Deref for ScratchFile {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for ScratchFile {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl std::ops::Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for ScratchDir {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    /// Removes the directory and what the test wrote into it. A removal that fails is reported
    /// by a panic, except while the test is already failing, where a second panic would abort
    /// the process and hide the first.
    #[allow(
        clippy::panic,
        clippy::allow_attributes,
        reason = "test support: a directory a test cannot remove fails it loudly"
    )]
    fn drop(&mut self) {
        match std::fs::remove_dir_all(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) if !std::thread::panicking() => {
                panic!("{} could not be removed: {error}", self.path.display());
            }
            Err(error) => eprintln!("{} could not be removed: {error}", self.path.display()),
        }
    }
}
