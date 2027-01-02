//! The outputs a pass writes to files: each staged beside its name and put in place only when the
//! pass succeeded (ADR 3812).
//!
//! The serializer writes a document as it walks it (`pdf_syntax::serialize`), so a verb that fails
//! after its first byte — a stream that does not encode, a budget passed, a full disk — has already
//! written part of a file. Written straight to its name, that part would be left there: a truncated
//! PDF under the name the person asked for, over whatever file stood there before. A redaction is
//! where that costs most, since the file it replaces may be the one the person meant to keep and
//! the part written is not a redaction of anything. So every output is written to a hidden file in
//! the same directory, and [`Sinks::commit`] renames each onto its name once the verb has answered
//! — every one of them, or where one cannot be put in place none, the names given back what they
//! held (ADR 4131); sinks dropped uncommitted remove what they staged. The same directory because a
//! rename within one file system is the one step that replaces a file whole (POSIX `rename(2)`): a
//! reader of the name sees the old file or the new one, never a part.
//!
//! **What a name may replace is the owner's rule** (`doc/questions/A1413`, ADR 4047), and
//! [`Guard`] holds it for the run. An output that is an input — the same file, however it was
//! named, so a hard or a symbolic link to it counts — is a usage error unless `--replace-input`
//! says otherwise. A name the operator wrote replaces what stands there, as it always has, with
//! no `--force` to learn to type reflexively. And a name the document chose (`%t`, `%l`) never
//! replaces anything: it is put in place with `link(2)`, which fails where the name exists, so
//! not even a file that appears during the pass is lost to it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pdf_transform::Sinks;

/// Every hidden file this process has staged and not yet put in place or removed, for
/// [`exit_after_a_panic`]: under `panic = "abort"` no [`FileSinks`] is dropped, so the
/// panic hook is the one place left to remove them (2472-T03, ADR 4378).
static STAGED_HERE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Changes [`STAGED_HERE`]. Nothing that can panic runs while it is held, so the hook's wait for it
/// ends once the thread holding it finishes these few lines.
fn staged_here<T>(change: impl FnOnce(&mut Vec<PathBuf>) -> T) -> T {
    change(
        &mut STAGED_HERE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

/// Creates the hidden file `hidden` and lists it, in one step under [`STAGED_HERE`]: the hook holds
/// the list from its first removal to the exit, so a file another thread is creating is either
/// listed and removed or not yet created when the process ends.
///
/// Where `name` holds a file, the hidden one is its owner's alone until [`keep_access`] gives it
/// that file's mode, so what is written is never open to more than what it replaces.
fn create_staged(hidden: &Path, name: &Path) -> std::io::Result<std::fs::File> {
    // `create_new`: a file already at the hidden name is another writer's, never this one's to
    // truncate.
    let mut options = std::fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if name.exists() {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = name;
    staged_here(|here| {
        let file = options.open(hidden)?;
        here.push(hidden.to_path_buf());
        Ok(file)
    })
}

/// Gives the hidden file the group and the mode of the file at `name` it is about to replace; a
/// name that holds nothing leaves it as it was created.
///
/// A document its owner keeps to themselves stays so, whatever the process's mode mask (ADR 9895).
/// Where the group cannot be given, its bits would name another group, which then gets what
/// everybody gets.
#[cfg(unix)]
fn keep_access(hidden: &Path, name: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let held = match std::fs::metadata(name) {
        Ok(held) => held,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let made = std::fs::metadata(hidden)?;
    let one_group = made.gid() == held.gid()
        || std::os::unix::fs::chown(hidden, None, Some(held.gid())).is_ok();
    match mode_to_set(
        held.permissions().mode(),
        made.permissions().mode(),
        one_group,
    ) {
        Some(bits) => std::fs::set_permissions(hidden, std::fs::Permissions::from_mode(bits)),
        None => Ok(()),
    }
}

/// The mode to give a file made with the mode `made` in place of one with the mode `held`, or
/// `None` where it has that mode already.
///
/// chmod(2) is the owner's to call, and on a mount whose files all belong to one fixed user the
/// process that made the file may not be its owner; a file that is right as it stands is not
/// asked about. `one_group` is whether both files have the one group.
#[cfg(unix)]
fn mode_to_set(held: u32, made: u32, one_group: bool) -> Option<u32> {
    let held = held & 0o777;
    let wanted = if one_group {
        held
    } else {
        (held & 0o707) | ((held & 0o007) << 3)
    };
    (made & 0o777 != wanted).then_some(wanted)
}

/// A platform without modes: the directory the file is made in gives it its access.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the Unix one can fail, and the caller asks both alike"
)]
fn keep_access(_hidden: &Path, _name: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Removes every hidden file a pass of this process has staged and ends the process with `code`,
/// from the panic hook: a pass that panicked failed, and what it staged is removed as
/// [`FileSinks`]' drop removes it. Each file is tried once and an error is not reported, as in the
/// drop. The list stays held until the exit, so no other thread stages a file after the removal.
pub(super) fn exit_after_a_panic(code: u8) -> ! {
    let held = STAGED_HERE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for hidden in held.iter() {
        let _ = std::fs::remove_file(hidden);
    }
    std::process::exit(i32::from(code))
}

/// Panics once an output is staged, where a debug build's environment names
/// `QUORRA_TRANSFORM_PANIC_AFTER_OPEN`: the seam `tests/panics.rs` drives the panic path through,
/// since no input makes this program panic on purpose. A release build has no such variable.
#[cfg(debug_assertions)]
fn panic_if_a_test_asks() {
    assert!(
        std::env::var_os("QUORRA_TRANSFORM_PANIC_AFTER_OPEN").is_none(),
        "QUORRA_TRANSFORM_PANIC_AFTER_OPEN: a panic after an output was staged"
    );
}

/// A release build never panics on request.
#[cfg(not(debug_assertions))]
fn panic_if_a_test_asks() {}

/// One output staged: the hidden file written, and the name it is renamed onto.
#[derive(Debug)]
struct Staged {
    /// The file being written.
    hidden: PathBuf,
    /// The name the plan expanded.
    name: PathBuf,
    /// Whether the verb took it back ([`Sinks::discard`]): its hidden file is gone, and it stays
    /// in the list so that its name is still one this pass used and its position is not given to
    /// another output's hidden file.
    taken_back: bool,
}

/// A file as the file system knows it, whatever path named it: its device and inode where the
/// platform states them, which is what makes a hard link and a symbolic link the same file.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Identity {
    /// `st_dev`.
    device: u64,
    /// `st_ino`.
    inode: u64,
}

/// A file as the file system knows it: its canonical path, which resolves a symbolic link, where
/// the standard library states no file index.
#[cfg(not(unix))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Identity {
    /// The path with every link and `..` resolved.
    path: PathBuf,
}

/// The file `path` names, following symbolic links; `None` where nothing is there to identify.
#[cfg(unix)]
fn identity(path: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt as _;
    let metadata = std::fs::metadata(path).ok()?;
    Some(Identity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}

/// The file `path` names, following symbolic links; `None` where nothing is there to identify.
#[cfg(not(unix))]
fn identity(path: &Path) -> Option<Identity> {
    std::fs::canonicalize(path)
        .ok()
        .map(|path| Identity { path })
}

/// What one run's outputs may replace, read off its command line once (A1413, ADR 4047).
#[derive(Debug, Clone, Default)]
pub(super) struct Guard {
    /// Each input that exists, as the file it is.
    inputs: Vec<Identity>,
    /// `--replace-input`: the operator said an output may be an input.
    replace_input: bool,
    /// Whether the document chooses part of every output name (`Pattern::document_chooses`).
    document_chooses: bool,
}

impl Guard {
    /// The rule for a run that reads `inputs` and writes names the document does or does not
    /// choose.
    pub(super) fn new<'a>(
        inputs: impl IntoIterator<Item = &'a Path>,
        replace_input: bool,
        document_chooses: bool,
    ) -> Self {
        Self {
            inputs: inputs.into_iter().filter_map(identity).collect(),
            replace_input,
            document_chooses,
        }
    }

    /// Whether a file may be put at `name`, asked when the output is opened and again just
    /// before it is put in place.
    pub(super) fn admits(&self, name: &Path) -> std::io::Result<()> {
        // First, because it is the stronger rule and covers the input too: a name the document
        // chose replaces nothing, so an attachment named like the input is that one file
        // declined rather than the operator's mistake. `symlink_metadata`, because a link that
        // points nowhere is still a name a file stands at.
        if self.document_chooses && std::fs::symlink_metadata(name).is_ok() {
            return Err(taken(name));
        }
        if !self.replace_input
            && let Some(file) = identity(name)
            && self.inputs.contains(&file)
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "{} is an input of this run, and an output replaces an input only under \
                     --replace-input",
                    name.display()
                ),
            ));
        }
        Ok(())
    }
}

/// The refusal of a name the document chose that a file already holds.
fn taken(name: &Path) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        format!(
            "{} already exists, and a name the document chose never replaces a file",
            name.display()
        ),
    )
}

/// Puts `hidden` at `name` only where nothing stands at `name`, atomically: `link(2)` fails with
/// `EEXIST` rather than replace, which a check followed by a rename cannot promise. A file system
/// that has no hard links gets the file copied into one created with `create_new`, the same
/// promise made by `O_EXCL`.
fn place_without_replacing(hidden: &Path, name: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(hidden, name) {
        Ok(()) => return std::fs::remove_file(hidden),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(taken(name)),
        Err(_) => {}
    }
    let mut placed = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(name)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                taken(name)
            } else {
                error
            }
        })?;
    let copied = std::fs::File::open(hidden)
        .and_then(|mut from| std::io::copy(&mut from, &mut placed))
        .and_then(|_| placed.sync_all());
    if let Err(error) = copied {
        // The file at `name` is the one this call created, so a part of it is this run's own
        // to take back; the error says why the output is not there.
        drop(placed);
        let _ = std::fs::remove_file(name);
        return Err(error);
    }
    std::fs::remove_file(hidden)
}

/// Sinks that write files at the names the plan expands, staged until the pass is committed.
///
/// The name is a path as given: relative to the working directory, its parent directory
/// existing. Nothing is created but the file (and, until the commit, its hidden sibling).
#[derive(Debug, Default)]
pub(super) struct FileSinks {
    /// Every output opened and not yet put in place.
    staged: Mutex<Vec<Staged>>,
    /// What the outputs may replace.
    guard: Guard,
    /// Where every name that got its output is told.
    told: Option<Arc<Mutex<Vec<PathBuf>>>>,
    /// Every step that makes a commit durable, in order, for a test to read: a crash cannot be
    /// staged in a unit test, so the order of the syncs and the renames is what one asserts.
    #[cfg(test)]
    steps: Mutex<Vec<String>>,
}

impl FileSinks {
    /// Sinks held to `guard`.
    pub(super) fn new(guard: Guard) -> Self {
        Self {
            staged: Mutex::default(),
            guard,
            told: None,
            #[cfg(test)]
            steps: Mutex::default(),
        }
    }

    /// The same, telling `names` of every output a commit puts in place.
    pub(super) fn telling(mut self, names: Arc<Mutex<Vec<PathBuf>>>) -> Self {
        self.told = Some(names);
        self
    }

    /// Records one step of a commit where a test reads them; nothing otherwise.
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "a test's journal is the self")
    )]
    fn note(&self, step: impl FnOnce() -> String) {
        #[cfg(test)]
        self.steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(step());
        #[cfg(not(test))]
        let _ = step;
    }

    /// Puts `hidden`'s bytes on the disk before anything names them (2472-T05, ADR 4377).
    ///
    /// A rename is atomic for a running system and says nothing about the disk: after a power
    /// loss the name can be found holding an empty or a partial file while the file it held is
    /// already unlinked, which is the one outcome staging exists to prevent. Opened for writing
    /// because some platforms flush only a handle that may write; nothing is written through it.
    fn sync_file(&self, hidden: &Path) -> std::io::Result<()> {
        std::fs::File::options()
            .write(true)
            .open(hidden)?
            .sync_all()?;
        self.note(|| format!("sync {}", hidden.display()));
        Ok(())
    }

    /// Puts the directory entry a rename or a link made on the disk, so that the name that now
    /// holds the output survives a crash as the file's bytes do (POSIX `fsync(2)` on the
    /// directory). Platforms whose standard library opens no directory have their file system's
    /// own journal and nothing here to call.
    fn sync_directory(&self, name: &Path) -> std::io::Result<()> {
        let directory = match name.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        // `cfg!` rather than `#[cfg]`, so that the call is compiled on every platform and the
        // function stays fallible on each: with the attribute, the other platforms compile a body
        // that cannot fail behind a signature that says it can.
        if cfg!(unix) {
            std::fs::File::open(directory)?.sync_all()?;
        }
        self.note(|| format!("sync {}/", directory.display()));
        Ok(())
    }
}

/// The hidden sibling `name` is written as: in its directory, so the rename is within one file
/// system, and named by this process and the output's position so two runs never share one.
fn hidden_beside(name: &Path, position: usize) -> PathBuf {
    hidden_as(name, position, "partial")
}

/// `name`'s hidden sibling with the ending `role`, the name in it cut where it would leave the
/// process, the position and the role no room: a name a directory holds has a hidden one beside it
/// (ADR 10550).
fn hidden_as(name: &Path, position: usize, role: &str) -> PathBuf {
    let file = name
        .file_name()
        .map_or_else(|| "output".into(), |file| file.to_string_lossy());
    name.with_file_name(pdf_transform::pattern::fitted(
        &format!(".{file}"),
        &format!(".{}-{position}.{role}", std::process::id()),
    ))
}

impl Sinks for FileSinks {
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let name = PathBuf::from(name);
        let mut staged = self
            .staged
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // One name twice in a pass would have the second rename replace the first, which is
        // the confined broker's rule too (`confined::OpenedSinks`).
        if staged.iter().any(|output| output.name == name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "{} is already written by this run, and a second file would replace the first",
                    name.display()
                ),
            ));
        }
        self.guard.admits(&name)?;
        let hidden = hidden_beside(&name, staged.len());
        let file = create_staged(&hidden, &name)?;
        staged.push(Staged {
            hidden,
            name,
            taken_back: false,
        });
        drop(staged);
        panic_if_a_test_asks();
        Ok(Box::new(std::io::BufWriter::new(file)))
    }

    /// Removes the hidden file of an output the verb declined after writing part of it, so that
    /// the commit leaves its name holding what it held (2472-T01, ADR 4375).
    fn discard(&self, name: &str) -> std::io::Result<()> {
        let name = PathBuf::from(name);
        let mut staged = self
            .staged
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(output) = staged
            .iter_mut()
            .find(|output| output.name == name && !output.taken_back)
        else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{} was not opened by this pass", name.display()),
            ));
        };
        std::fs::remove_file(&output.hidden)?;
        output.taken_back = true;
        staged_here(|here| here.retain(|hidden| *hidden != output.hidden));
        Ok(())
    }

    /// Puts every staged output in place, or none of them (2397-C09).
    ///
    /// Each output is renamed onto its name in turn, and the file a name held is first kept
    /// under a hidden name beside it, so that an output that cannot be put in place — a
    /// directory at its name, a guard that now refuses it, a file system that stopped taking
    /// writes — takes back the ones before it: each name is given back the file it held, and a
    /// name that held nothing is emptied again. **What this cannot promise is stated rather than
    /// hidden.** Between the first rename and a failure's take-back, a reader of an earlier name
    /// sees this run's file; a take-back that itself fails is named in the error with where the
    /// earlier file is kept; and a run killed between `open` and the end of the commit leaves its
    /// `.partial` and `.kept` files beside the names, the earlier files among them, for a person
    /// to see — nothing sweeps them, since a file this process did not write is never its to
    /// delete (ADR 4131).
    fn commit(&self) -> std::io::Result<()> {
        let mut staged = self
            .staged
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut placed: Vec<Placed> = Vec::with_capacity(staged.len());
        for (position, output) in staged.iter().enumerate() {
            if output.taken_back {
                continue;
            }
            match self
                .sync_file(&output.hidden)
                .and_then(|()| self.place(output, position))
            {
                Ok(done) => placed.push(done),
                Err(error) => {
                    let unrestored = take_back(placed);
                    let after = if unrestored.is_empty() {
                        "no output of this run was put in place, and every name holds what it \
                         held before"
                            .to_owned()
                    } else {
                        format!(
                            "the outputs put in place before it were taken back except: {}",
                            unrestored.join("; ")
                        )
                    };
                    return Err(std::io::Error::new(
                        error.kind(),
                        format!(
                            "{} cannot be put in place ({error}); {after}",
                            output.name.display()
                        ),
                    ));
                }
            }
        }
        // Every name now holds its output; the directories' entries go to the disk before the
        // earlier files are let go of, so a crash leaves each name the new file or the old one.
        let mut directories: Vec<PathBuf> = Vec::new();
        for done in &placed {
            if !directories
                .iter()
                .any(|seen| seen.parent() == done.name.parent())
            {
                directories.push(done.name.clone());
            }
        }
        if let Some((name, error)) = directories
            .iter()
            .find_map(|name| self.sync_directory(name).err().map(|error| (name, error)))
        {
            let unrestored = take_back(placed);
            let after = if unrestored.is_empty() {
                String::from("every output was taken back")
            } else {
                format!(
                    "the outputs were taken back except: {}",
                    unrestored.join("; ")
                )
            };
            return Err(std::io::Error::new(
                error.kind(),
                format!(
                    "the directory of {} could not be written to the disk ({error}); {after}",
                    name.display()
                ),
            ));
        }
        if let Some(told) = &self.told {
            told.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend(placed.iter().map(|done| done.name.clone()));
        }
        for done in placed {
            if let Some(kept) = done.kept {
                // The earlier file was replaced as the operator asked; its kept link is this
                // run's own, and one that cannot be removed is left beside the name to be seen.
                let _ = std::fs::remove_file(kept);
            }
        }
        staged_here(|here| {
            here.retain(|hidden| staged.iter().all(|output| output.hidden != *hidden));
        });
        staged.clear();
        Ok(())
    }
}

/// One output a commit has put in place, and what its name held before.
#[derive(Debug)]
struct Placed {
    /// The name.
    name: PathBuf,
    /// Where the file the name held is kept until the commit ends; `None` where it held none.
    kept: Option<PathBuf>,
}

impl FileSinks {
    /// Puts one staged output at its name, keeping what the name held.
    fn place(&self, output: &Staged, position: usize) -> std::io::Result<Placed> {
        // Asked again: the names were checked when opened, and the pass ran in between.
        self.guard.admits(&output.name)?;
        if self.guard.document_chooses {
            self.note(|| format!("link {}", output.name.display()));
            place_without_replacing(&output.hidden, &output.name)?;
            return Ok(Placed {
                name: output.name.clone(),
                kept: None,
            });
        }
        keep_access(&output.hidden, &output.name)?;
        let kept = keep(&output.name, position)?;
        self.note(|| format!("rename {}", output.name.display()));
        if let Err(error) = std::fs::rename(&output.hidden, &output.name) {
            if let Some(kept) = &kept {
                let _ = std::fs::remove_file(kept);
            }
            return Err(error);
        }
        Ok(Placed {
            name: output.name.clone(),
            kept,
        })
    }
}

/// Keeps the file at `name` under a hidden name beside it, by a hard link, so the name goes on
/// holding it until the rename replaces it; `None` where nothing is there to keep, or where a
/// directory is, which the rename then refuses. A file system without hard links gets a copy.
fn keep(name: &Path, position: usize) -> std::io::Result<Option<PathBuf>> {
    match std::fs::symlink_metadata(name) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
        Ok(metadata) if metadata.is_dir() => return Ok(None),
        Ok(_) => {}
    }
    let kept = hidden_as(name, position, "kept");
    if std::fs::hard_link(name, &kept).is_err() {
        std::fs::copy(name, &kept)?;
    }
    Ok(Some(kept))
}

/// Takes back what a failed commit put in place, last first, and answers with a sentence for
/// each name it could not give back its earlier state.
fn take_back(placed: Vec<Placed>) -> Vec<String> {
    let mut unrestored = Vec::new();
    for done in placed.into_iter().rev() {
        let restored = match &done.kept {
            Some(kept) => std::fs::rename(kept, &done.name),
            None => std::fs::remove_file(&done.name),
        };
        if let Err(error) = restored {
            unrestored.push(match &done.kept {
                Some(kept) => format!(
                    "{} holds this run's file ({error}), and the earlier one is at {}",
                    done.name.display(),
                    kept.display()
                ),
                None => format!(
                    "{} holds this run's file and could not be removed ({error})",
                    done.name.display()
                ),
            });
        }
    }
    unrestored
}

impl Drop for FileSinks {
    fn drop(&mut self) {
        let staged = self
            .staged
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        staged_here(|here| {
            here.retain(|hidden| staged.iter().all(|output| output.hidden != *hidden));
        });
        for output in staged.drain(..).filter(|output| !output.taken_back) {
            // A pass that was not committed failed, and its report says how; a hidden file that
            // cannot be removed is left for the person to see beside the name, which is still
            // the file it was before the pass (or absent).
            let _ = std::fs::remove_file(&output.hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary one, removed by the caller.
    fn directory(label: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!(
            "quorra-transform-files-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a temporary directory");
        at
    }

    /// Every file in `at`, by name.
    fn listed(at: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(at)
            .expect("the directory reads")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_pass_that_fails_after_writing_leaves_the_file_that_was_there() {
        let at = directory("failed");
        let name = at.join("out.pdf");
        std::fs::write(&name, b"the file the person had").expect("the earlier file");
        {
            let sinks = FileSinks::default();
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer
                .write_all(b"%PDF-2.0\n1 0 obj")
                .expect("the first part");
            writer.flush().expect("the part reaches the disk");
            // The verb fails here, as a serializer error mid-body does: the writer and the sinks
            // are dropped and `commit` is never called.
        }
        assert_eq!(
            std::fs::read(&name).expect("the name still reads"),
            b"the file the person had",
            "a failed pass wrote over the file at its name"
        );
        assert_eq!(listed(&at), ["out.pdf"], "the staged part was left behind");
        let _ = std::fs::remove_dir_all(&at);
    }

    /// 3206-W08: a name as long as a directory takes is staged, kept and replaced like any other.
    #[test]
    fn a_name_at_the_limit_is_written_over_and_nothing_is_left_beside_it() {
        let at = directory("long-name");
        let name = at.join(format!("{}.pdf", "é".repeat(125)));
        std::fs::write(&name, b"the file the person had").expect("the earlier file");
        let sinks = FileSinks::default();
        let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
        writer.write_all(b"%PDF-2.0").expect("it is written");
        drop(writer);
        sinks.commit().expect("it is put in place");
        assert_eq!(std::fs::read(&name).expect("it reads"), b"%PDF-2.0");
        assert_eq!(listed(&at).len(), 1, "a hidden file was left behind");
        let _ = std::fs::remove_dir_all(&at);
    }

    /// The mode is set only where it is another, and the group's bits are everybody's where the
    /// group could not be given.
    #[cfg(unix)]
    #[test]
    fn a_mode_that_is_right_already_is_not_set() {
        assert_eq!(mode_to_set(0o100_600, 0o100_600, true), None);
        assert_eq!(mode_to_set(0o100_777, 0o100_777, false), None);
        assert_eq!(mode_to_set(0o100_600, 0o100_644, true), Some(0o600));
        assert_eq!(mode_to_set(0o100_664, 0o100_600, true), Some(0o664));
        assert_eq!(mode_to_set(0o100_664, 0o100_600, false), Some(0o644));
        assert_eq!(mode_to_set(0o100_660, 0o100_600, false), None);
    }

    /// A file written over another has that file's mode, and is its owner's alone until then; a
    /// name that held nothing gets the process's default.
    #[cfg(unix)]
    #[test]
    fn a_replaced_file_keeps_its_mode() {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &Path| {
            let held = std::fs::metadata(path).expect("a file");
            held.permissions().mode() & 0o777
        };
        let at = directory("mode");
        let fresh = at.join("fresh.pdf");
        std::fs::write(&fresh, b"a new file").expect("a file");
        let default = mode(&fresh);
        for (had, expected) in [
            (Some(0o600), 0o600),
            (Some(0o664), 0o664),
            (Some(0o400), 0o400),
            (None, default),
        ] {
            let name = at.join(format!("{had:?}.pdf"));
            if let Some(had) = had {
                std::fs::write(&name, b"the file the person had").expect("the earlier file");
                std::fs::set_permissions(&name, std::fs::Permissions::from_mode(had))
                    .expect("its mode");
            }
            let sinks = FileSinks::default();
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer.write_all(b"%PDF-2.0").expect("it is written");
            drop(writer);
            if had.is_some() {
                let hidden = hidden_beside(&name, 0);
                assert_eq!(mode(&hidden), 0o600, "{had:?}: while it is written");
            }
            sinks.commit().expect("it is put in place");
            assert_eq!(std::fs::read(&name).expect("it reads"), b"%PDF-2.0");
            assert_eq!(mode(&name), expected, "{had:?}");
        }
        let _ = std::fs::remove_dir_all(&at);
    }

    /// A file written over another has that file's group as well as its mode: a mode that names a
    /// group is about the group the person gave the file.
    ///
    /// An account in one group alone has no second group to give a file, and asks nothing here.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_replaced_file_keeps_its_group() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let at = directory("group");
        let name = at.join("shared.pdf");
        std::fs::write(&name, b"the file the person had").expect("the earlier file");
        let own = std::fs::metadata(&name).expect("a file").gid();
        let status = std::fs::read_to_string("/proc/self/status").expect("the process's status");
        let groups = status
            .lines()
            .find_map(|line| line.strip_prefix("Groups:"))
            .unwrap_or_default();
        let other = groups
            .split_whitespace()
            .filter_map(|group| group.parse::<u32>().ok())
            .find(|group| *group != own);
        if let Some(other) = other {
            std::os::unix::fs::chown(&name, None, Some(other)).expect("its group");
            std::fs::set_permissions(&name, std::fs::Permissions::from_mode(0o640))
                .expect("its mode");
            let sinks = FileSinks::default();
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer.write_all(b"%PDF-2.0").expect("it is written");
            drop(writer);
            sinks.commit().expect("it is put in place");
            let held = std::fs::metadata(&name).expect("a file");
            assert_eq!(std::fs::read(&name).expect("it reads"), b"%PDF-2.0");
            assert_eq!(held.gid(), other);
            assert_eq!(held.permissions().mode() & 0o777, 0o640);
        }
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_name_the_document_chose_is_not_replaced_even_by_a_file_that_appears_during_the_pass() {
        let at = directory("chosen");
        let name = at.join("a.txt");
        let sinks = FileSinks::new(Guard::new([], false, true));
        let mut writer = sinks
            .open(&name.to_string_lossy())
            .expect("nothing is there yet");
        writer.write_all(b"the document's").expect("written");
        writer.flush().expect("flushed");
        drop(writer);
        assert_eq!(
            sinks
                .open(&name.to_string_lossy())
                .err()
                .map(|error| error.kind()),
            Some(std::io::ErrorKind::AlreadyExists),
            "a second output of one name in a pass"
        );
        // Another writer puts a file at the name between the open and the commit.
        std::fs::write(&name, b"somebody's").expect("the other file");
        let refused = sinks.commit().expect_err("the commit does not replace it");
        assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
        drop(sinks);
        assert_eq!(std::fs::read(&name).expect("it reads"), b"somebody's");
        assert_eq!(listed(&at), ["a.txt"], "the staged file is taken back");
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_committed_pass_puts_every_output_in_place() {
        let at = directory("committed");
        let names = [at.join("a.pdf"), at.join("b.pdf")];
        let sinks = FileSinks::default();
        for (name, text) in names.iter().zip([b"first", b"other"]) {
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer.write_all(text).expect("written");
            writer.flush().expect("flushed");
        }
        assert_eq!(listed(&at).len(), 2, "both staged");
        assert!(!names[0].exists(), "nothing is at a name before the commit");
        sinks.commit().expect("the pass commits");
        drop(sinks);
        assert_eq!(listed(&at), ["a.pdf", "b.pdf"]);
        assert_eq!(std::fs::read(&names[1]).expect("it reads"), b"other");
        let _ = std::fs::remove_dir_all(&at);
    }
    /// 2397-C09: a commit that cannot put its k-th output in place leaves the k-1 before it as
    /// they were — the file a name held is back at it, and a name that held nothing holds nothing
    /// — and the error says that no output was put in place.
    #[test]
    fn a_commit_that_fails_part_way_puts_back_what_it_already_replaced() {
        let at = directory("part-way");
        let kept = at.join("a.pdf");
        let new = at.join("b.pdf");
        let blocked = at.join("c.pdf");
        std::fs::write(&kept, b"the file the person had").expect("the earlier file");
        let sinks = FileSinks::default();
        for name in [&kept, &new, &blocked] {
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer.write_all(b"this run's").expect("written");
            writer.flush().expect("flushed");
        }
        // A directory appears at the third name during the pass, so its rename fails after the
        // first two have been made.
        std::fs::create_dir(&blocked).expect("the directory");
        let refused = sinks
            .commit()
            .expect_err("a directory cannot be replaced by a file");
        drop(sinks);
        let said = refused.to_string();
        assert!(said.contains("c.pdf"), "the error names the output: {said}");
        assert!(
            said.contains("no output of this run was put in place"),
            "the error says what the names hold: {said}"
        );
        assert_eq!(
            std::fs::read(&kept).expect("the name still reads"),
            b"the file the person had",
            "an output replaced before the failure was left in place"
        );
        assert!(
            !new.exists(),
            "an output at a name that held nothing was left in place"
        );
        assert_eq!(
            listed(&at),
            ["a.pdf", "c.pdf"],
            "a staged or a kept file was left behind"
        );
        let _ = std::fs::remove_dir_all(&at);
    }

    /// 2472-T05: each staged file is synced before the rename that names it, and the directory
    /// after the renames and before the commit answers, so that a crash after the commit finds
    /// every name holding its new file (ADR 4377).
    #[test]
    fn a_commit_syncs_each_file_before_its_rename_and_the_directory_after() {
        let at = directory("durable");
        let names = [at.join("a.pdf"), at.join("b.pdf")];
        std::fs::write(&names[0], b"the file the person had").expect("the earlier file");
        let sinks = FileSinks::default();
        for name in &names {
            let mut writer = sinks.open(&name.to_string_lossy()).expect("it opens");
            writer.write_all(b"this run's").expect("written");
            writer.flush().expect("flushed");
        }
        sinks.commit().expect("the pass commits");
        let steps = sinks
            .steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let position = |step: &str| {
            steps
                .iter()
                .position(|taken| taken == step)
                .unwrap_or_else(|| panic!("{step:?} was not taken: {steps:?}"))
        };
        for (index, name) in names.iter().enumerate() {
            let hidden = hidden_beside(name, index);
            assert!(
                position(&format!("sync {}", hidden.display()))
                    < position(&format!("rename {}", name.display())),
                "{} is synced before its rename: {steps:?}",
                name.display()
            );
        }
        let directory = position(&format!("sync {}/", at.display()));
        assert!(
            directory > position(&format!("rename {}", names[1].display())),
            "the directory is synced after the last rename: {steps:?}"
        );
        assert_eq!(
            steps.iter().filter(|step| step.ends_with('/')).count(),
            1,
            "one directory, synced once: {steps:?}"
        );
        drop(sinks);
        assert_eq!(
            listed(&at),
            ["a.pdf", "b.pdf"],
            "no kept or staged file is left"
        );
        let _ = std::fs::remove_dir_all(&at);
    }

    /// A document of `count` empty pages, its cross-reference table at the offsets it states.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a fixture's object numbers are sums of a handful of small counts"
    )]
    fn pages_document(count: usize) -> Vec<u8> {
        let kids: Vec<String> = (0..count).map(|at| format!("{} 0 R", at + 3)).collect();
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {count} /MediaBox [0 0 200 200] >>",
                kids.join(" ")
            ),
        ];
        objects.extend((0..count).map(|_| "<< /Type /Page /Parent 2 0 R >>".to_owned()));
        let mut file = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (at, object) in objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", at + 1).as_bytes());
        }
        let table = file.len();
        file.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        file.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        file
    }

    /// A writer that takes `room` bytes and then fails, as a disk that fills part-way does.
    struct FillsUp<W> {
        /// Where the bytes it takes go.
        inner: W,
        /// How many more it takes.
        room: usize,
    }

    impl<W: Write> Write for FillsUp<W> {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`taken` is at most `room`, so the subtraction cannot pass zero"
        )]
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            if self.room == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::StorageFull,
                    "the disk filled",
                ));
            }
            let taken = data.len().min(self.room);
            self.room -= taken;
            self.inner.write(&data[..taken])
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.inner.flush()
        }
    }

    /// [`FileSinks`] whose output `failing` stops after its first bytes.
    struct OneFails {
        /// The sinks.
        inner: FileSinks,
        /// The output whose writing fails.
        failing: String,
    }

    impl Sinks for OneFails {
        fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
            let writer = self.inner.open(name)?;
            if name == self.failing {
                return Ok(Box::new(FillsUp {
                    inner: writer,
                    room: 40,
                }));
            }
            Ok(writer)
        }

        fn discard(&self, name: &str) -> std::io::Result<()> {
            self.inner.discard(name)
        }

        fn commit(&self) -> std::io::Result<()> {
            self.inner.commit()
        }
    }

    /// 2472-T01: a split piece whose writing failed after its file was opened is declined by name,
    /// and the commit that `convert` makes after the verb answers puts the other pieces in place
    /// and leaves that piece's name holding what it held — never the part that was written.
    #[test]
    fn a_piece_declined_after_its_file_opened_is_not_put_in_place() {
        use pdf_transform::split::{Pieces, SplitPlan};
        use pdf_transform::{Budget, Plan, Policy, Source, apply};

        let at = directory("declined-piece");
        let pattern = at.join("out-%d.pdf");
        let second = at.join("out-2.pdf");
        std::fs::write(&second, b"keep").expect("the earlier file");
        let sinks = OneFails {
            inner: FileSinks::default(),
            failing: second.to_string_lossy().into_owned(),
        };
        let report = apply(
            &Plan::Split(SplitPlan {
                source: 0,
                pages: "1-3".parse().expect("a selection"),
                pieces: Pieces::EachPage,
                names: pattern.to_string_lossy().parse().expect("a pattern"),
            }),
            &[Source::new(pages_document(3))],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("the split answers, declining one piece");
        assert_eq!(
            report
                .refused
                .iter()
                .map(|declined| declined.subject.clone())
                .collect::<Vec<_>>(),
            [second.to_string_lossy().into_owned()],
            "the report declines the piece whose writing failed"
        );
        sinks.commit().expect("the other pieces are put in place");
        drop(sinks);
        assert_eq!(
            std::fs::read(&second).expect("the name still reads"),
            b"keep",
            "the declined piece's part was put in place over the file the name held"
        );
        for whole in ["out-1.pdf", "out-3.pdf"] {
            let bytes = std::fs::read(at.join(whole)).expect("the piece was put in place");
            let document = pdf_syntax::Document::open(bytes).expect("the piece opens");
            assert!(!document.was_recovered(), "{whole} is whole");
        }
        assert_eq!(
            listed(&at),
            ["out-1.pdf", "out-2.pdf", "out-3.pdf"],
            "a staged file was left behind"
        );
        let _ = std::fs::remove_dir_all(&at);
    }
}
