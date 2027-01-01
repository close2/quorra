//! Where a file this program writes for a person lands, and what it is called.
//!
//! Two kinds of file leave a window for the reader's disk: §7.11.4's embedded file a person chose
//! to save, and §7.5.6's incremental update a save produces. Both are written beside the document,
//! which is the hosts' location rule (`doc/questions/Q1342` asks whether it should become a
//! question), and both are written **by this module and no other**, under four rules:
//!
//! - **Nothing already there is written over.** The file is created with
//!   `OpenOptions::create_new`, which is `O_CREAT | O_EXCL`: it fails on a name already taken —
//!   a file, a directory, or a symbolic link, which is therefore never followed — and the next
//!   free name, `name (2).ext`, is taken instead and said. Two invoices that both carry
//!   `factur-x.xml` leave two files.
//! - **The open document is never a candidate**, even under a name that resolves to it.
//! - **The name is the document's words and not a path.** [`file_name`] keeps one ordinary last
//!   component and refuses a name with none; the path written is asserted to be a child of the
//!   directory as canonicalised, so no name can leave it.
//! - **A name another system would read otherwise is made ordinary, and the change is said**:
//!   a Windows device name, a stream colon, trailing dots and spaces, controls, a leading dot.
//!
//! **The document's own file is written over by one function**, [`save_update`], where the person has
//! chosen that *Save* goes into it: into a new file beside it that then takes its name, and never
//! over a file somebody else has changed (`into`, ADR 11289).
//!
//! **A copy the person names is the other exception to the first**: [`copied`] writes where a dialogue of
//! the system's put it, which has asked already where a file stands there. It never takes the place
//! of an open document ([`is_the_file`]).
//!
//! ISO 32000-2 §12.5.6.15 is why a store is a person's act at all — "activating the annotation
//! extracts the embedded file and gives the user an opportunity to view it or store it in the file
//! system" — and §7.11.3's Table 43 why the name is untrusted: `/F` and `/UF` are strings a
//! producer wrote, and the clause states no policy for where they land, because a policy is a
//! property of the processor. Review 2378's A01, A03, A04 and A12; ADR 4031.
//!
//! **A Mark of the Web is written on Windows**, as the `Zone.Identifier` stream with `ZoneId=3`, so
//! the shell treats the file as it treats a download: a document's attachment came from wherever
//! the document did, and this program cannot know that place was trusted. **No other platform gets
//! a mark**, and that is said rather than pretended: macOS's `com.apple.quarantine` is an extended
//! attribute std cannot set and this crate forbids the unsafe call that would, and Linux desktops
//! honour no such mark. On every platform a file whose name or first bytes say it runs rather than
//! shows is said to be a program.

mod into;

pub use into::{AsSaved, Landed, SaveTo, Whither, save_update};

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use pdf_transform::pattern::{fitted, split_extension};
use viewer_core::Extraction;

/// How many `name (n).ext` candidates a save tries before it says the directory is full of them.
const CANDIDATES: u32 = 1000;

/// The names Windows gives its devices, which a file named so — with any extension — opens instead
/// of a file, compared without regard to case. `COM` and `LPT` take the digits 0 to 9 and the
/// superscripts ¹, ² and ³, which Windows also reads as digits.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

/// A name the document wrote, made one ordinary file name, with every change said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName {
    /// The name to write.
    pub name: String,
    /// What was changed to make it, one phrase each, empty where the name was already ordinary.
    pub changes: Vec<&'static str>,
}

/// One ordinary file name out of a name a document wrote, or the sentence saying there is none.
///
/// The last component after either separator, because `/` and `\` both separate on some system
/// this program runs on and a name written on one is read on the other. Refused: a name whose
/// last component is empty, `.` or `..`, a drive alone (`C:`), and a network share's root
/// (`\\host\share`), none of which names a file. Then, in order, each change said:
/// the characters `pdf_transform::pattern::sanitise` replaces — both separators, controls,
/// Unicode's bidirectional controls (which make a file manager show a name other than the one
/// written) and Windows' `<>:"|?*`, the colon being the one that would write an NTFS stream —
/// become `_`; trailing dots and spaces are removed, as Windows would remove them; a leading dot,
/// which hides a file and makes `.bashrc` a shell's start-up file, is removed; a Windows device
/// name gets a `_` in front; and a name longer than [`NAME_BYTES`] is cut to it, its extension
/// kept (ADR 9049).
///
/// # Errors
///
/// The sentence to say, where the name holds no file name.
pub fn file_name(written: &str) -> Result<FileName, String> {
    let refused = |why: &str| Err(format!("the embedded file's name {written:?} {why}"));
    let separator = |character: char| character == '/' || character == '\\';
    let mut changes = Vec::new();
    if written.starts_with("//") || written.starts_with("\\\\") {
        let parts = written
            .split(separator)
            .filter(|part| !part.is_empty())
            .count();
        if parts <= 2 {
            return refused("names a network share rather than a file");
        }
    }
    let last = written.rsplit(separator).next().unwrap_or(written);
    if last != written {
        changes.push("only its last component was kept");
    }
    if matches!(last, "" | "." | "..") {
        return refused("ends in no file name");
    }
    if is_a_drive(last) {
        return refused("names a drive rather than a file");
    }
    let mut name = pdf_transform::pattern::sanitise(last);
    if name != last {
        changes.push("characters no file name may hold became _");
    }
    let trimmed = name.trim_end_matches(['.', ' ']);
    if trimmed.len() != name.len() {
        changes.push("trailing dots and spaces were removed");
        name = trimmed.to_owned();
    }
    let visible = name.trim_start_matches('.');
    if visible.len() != name.len() {
        changes.push("a leading dot, which hides a file, was removed");
        name = visible.to_owned();
    }
    if name.is_empty() {
        return refused("holds no file name once cleaned");
    }
    if is_a_device(&name) {
        changes.push("a Windows device name was given a _ in front");
        name.insert(0, '_');
    }
    if name.len() > NAME_BYTES {
        changes.push("a name longer than a file name may be was cut, its extension kept");
        let (stem, extension) = split_extension(&name);
        name = fitted(stem, extension);
    }
    Ok(FileName { name, changes })
}

/// The longest file name [`file_name`] answers, in bytes (ADR 9049).
pub const NAME_BYTES: usize = pdf_transform::pattern::COMPONENT_BYTES;

/// The file name of `document` with `ending` in its extension's place, as every file written
/// beside it is called: `form.pdf` and `.edited.pdf` are `form.edited.pdf`, and a stem that would
/// leave no room for the ending is cut (ADR 10550). `None` where the path names no file.
#[must_use]
pub fn named_after(document: &Path, ending: &str) -> Option<String> {
    let stem = document.file_stem()?.to_string_lossy();
    Some(fitted(&stem, ending))
}

/// Where the dialogue for the place of a copy begins: the directory of `document`, where its path has
/// one, and its name with `ending`.
#[must_use]
pub fn folder_and_name(document: &Path, ending: &str) -> (Option<PathBuf>, String) {
    let directory = document
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(Path::to_owned);
    (
        directory,
        named_after(document, ending).unwrap_or_default(), // not a repair: an empty name is typed over.
    )
}

/// Whether a component is a drive letter and its colon alone.
fn is_a_drive(component: &str) -> bool {
    let mut characters = component.chars();
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (Some(letter), Some(':'), None) if letter.is_ascii_alphabetic()
    )
}

/// Whether Windows reads a file name as one of its devices: the part before the first dot, with
/// trailing spaces dropped, is a device's name.
fn is_a_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = stem.to_uppercase();
    if DEVICES.contains(&upper.as_str()) {
        return true;
    }
    let numbered = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"));
    numbered.is_some_and(|rest| {
        let mut characters = rest.chars();
        matches!(
            (characters.next(), characters.next()),
            (Some('0'..='9' | '¹' | '²' | '³'), None)
        )
    })
}

/// Where a file named `name` would be written in `directory`, before any collision is looked at.
///
/// The directory is canonicalised and the path is checked to be its child, so that whatever the
/// name was, the path cannot be anywhere else.
///
/// # Errors
///
/// The sentence to say, where the name holds no file name or the directory cannot be resolved.
pub fn extraction_target(directory: &Path, name: &str) -> Result<(PathBuf, FileName), String> {
    let cleaned = file_name(name)?;
    let directory = canonical(directory)?;
    let path = directory.join(&cleaned.name);
    if path.parent() != Some(directory.as_path()) {
        return Err(format!(
            "the embedded file's name {name:?} does not name a file in {}",
            crate::place::shown(&directory)
        ));
    }
    Ok((path, cleaned))
}

/// The directory, resolved, or the sentence saying it cannot be.
fn canonical(directory: &Path) -> Result<PathBuf, String> {
    // `Path::new("x.pdf").parent()` is the empty path, which is the current directory.
    let directory = if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    };
    directory
        .canonicalize()
        .map_err(|error| format!("cannot find {}: {error}", crate::place::shown(directory)))
}

/// Writes `bytes` as a new file named `name` in `directory`, or as the next free `name (n).ext`,
/// and answers the path written. Never the file at `avoid`, and never over anything.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn write_new(
    directory: &Path,
    name: &str,
    bytes: &[u8],
    avoid: Option<&Path>,
) -> Result<PathBuf, String> {
    create_new(directory, split_extension(name), avoid, |file| {
        file.write_all(bytes)
    })
}

/// Writes `bytes` beside `document`, named [`named_after`] it with `ending`, or as the next free
/// name after that, and answers the path written: [`write_new`]'s rules.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub(crate) fn write_after(document: &Path, ending: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    create_after(document, ending, |file| file.write_all(bytes))
}

/// [`write_after`], for a file `put` writes.
fn create_after(
    document: &Path,
    ending: &str,
    put: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<PathBuf, String> {
    let Some(stem) = document.file_stem() else {
        return Err(format!(
            "cannot name a file after {}: it names none itself",
            crate::place::shown(document)
        ));
    };
    let directory = document.parent().unwrap_or_else(|| Path::new("."));
    create_new(
        directory,
        (&stem.to_string_lossy(), ending),
        Some(document),
        put,
    )
}

/// [`write_new`], for a file `put` writes: a file it refuses is taken back, and its error said.
///
/// The name is `stem` and `ending`, which may hold a word as well as an extension; an ordinal goes
/// between the two, `form.edited (2).pdf`, and only the stem gives way to it.
fn create_new(
    directory: &Path,
    (stem, ending): (&str, &str),
    avoid: Option<&Path>,
    put: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<PathBuf, String> {
    let directory = canonical(directory)?;
    let avoid = avoid.and_then(|path| path.canonicalize().ok());
    let (word, extension) = ending.split_at(ending.rfind('.').unwrap_or(ending.len()));
    for ordinal in 1..=CANDIDATES {
        let candidate = if ordinal == 1 {
            fitted(stem, ending)
        } else {
            fitted(stem, &format!("{word} ({ordinal}){extension}"))
        };
        let path = directory.join(&candidate);
        if path.parent() != Some(directory.as_path()) {
            return Err(format!(
                "{candidate:?} does not name a file in {}",
                crate::place::shown(&directory)
            ));
        }
        if avoid.as_deref() == Some(path.as_path()) {
            continue;
        }
        let file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "cannot write {}: {error}",
                    crate::place::shown(&path)
                ));
            }
        };
        written(&path, file, put)?;
        synced_directory(&directory, &path)?;
        return Ok(path);
    }
    Err(format!(
        "{} already holds \"{stem}{ending}\" and {CANDIDATES} numbered names after it, so nothing was written",
        crate::place::shown(&directory)
    ))
}

/// What [`write_new`] asks of the file it created: the bytes, and then the disk's word that it
/// holds them.
///
/// A trait so that a test can stand in a file whose disk refuses at the sync, which no file
/// system in a unit test can be made to do (review 2470's V02, ADR 8415).
trait Durable: std::io::Write {
    /// `std::fs::File::sync_all`: the data and what names it, on the disk.
    fn sync(&mut self) -> std::io::Result<()>;
}

impl Durable for std::fs::File {
    fn sync(&mut self) -> std::io::Result<()> {
        self.sync_all()
    }
}

/// `file`, created a moment ago at `path`, written by `put` and synced; on any error the file
/// is removed and the sentence to say answered.
///
/// **A save is counted only once the disk has said so.** `write_all` hands the bytes to the page
/// cache, `std::fs::File::flush` does nothing for a file, and closing it by `Drop` discards the
/// error close reports, so `ENOSPC` or `EDQUOT` met at writeback — delayed allocation, NFS, a quota
/// checked late — is reported by `sync_all` or by nothing. ADR 4377 syncs the command line's
/// outputs for the same reason (ADR 8415).
fn written<F: Durable>(
    path: &Path,
    mut file: F,
    put: impl FnOnce(&mut F) -> std::io::Result<()>,
) -> Result<(), String> {
    let Err(error) = put(&mut file).and_then(|()| file.sync()) else {
        return Ok(());
    };
    // The file is this call's own, created a moment ago, so removing it removes nothing
    // anybody else wrote; a half-written file left behind would be a file that lies.
    drop(file);
    Err(match std::fs::remove_file(path) {
        Ok(()) => format!("cannot write {}: {error}", crate::place::shown(path)),
        Err(also) => format!(
            "cannot write {}: {error}; the partial file is left there ({also})",
            crate::place::shown(path)
        ),
    })
}

/// The directory that now names `path` synced, so that the name survives what the file's own
/// sync survives (ADR 4377's second half); the file is taken back where it fails. A platform whose
/// standard library opens no directory has nothing to sync.
fn synced_directory(directory: &Path, path: &Path) -> Result<(), String> {
    if !cfg!(unix) {
        return Ok(());
    }
    let Err(error) = std::fs::File::open(directory).and_then(|opened| opened.sync_all()) else {
        return Ok(());
    };
    Err(match std::fs::remove_file(path) {
        Ok(()) => format!(
            "cannot write {}: its directory could not be synced: {error}",
            crate::place::shown(path)
        ),
        Err(also) => format!(
            "cannot write {}: its directory could not be synced: {error}; the file is left \
             there ({also})",
            crate::place::shown(path)
        ),
    })
}

/// A name's stem and its ending with the dot, `("report", ".pdf")`; a name whose only dot is its
/// first character has no ending.
fn split_ending(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    }
}

/// Writes §7.11.4's file a person asked for, beside the document, and answers the sentence to say.
///
/// `directory` is the document's directory, `None` where it has none, which refuses rather than
/// resolving against the current directory; `open_document` is the document's own file, never
/// written. The extraction's provenance is asked first, of [`crate::may_write_extracted`]: a URI's
/// fragment and a click's offer write nothing.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn extracted(
    asked: Extraction,
    directory: Option<&Path>,
    open_document: Option<&Path>,
    name: &str,
    bytes: &[u8],
) -> Result<String, String> {
    // The document's own name for the file, marked off and bounded (ADRs 10413, 10704).
    let shown = pdf_model::quoting::quoted(name);
    crate::may_write_extracted(asked)
        .map_err(|refusal| format!("the embedded file {shown}: {refusal}"))?;
    let Some(directory) = directory else {
        return Err(format!(
            "cannot write the embedded file {shown}: the document is not in a known directory"
        ));
    };
    let (target, cleaned) = extraction_target(directory, name)?;
    let parent = target.parent().unwrap_or(directory);
    let path = write_new(parent, &cleaned.name, bytes, open_document)?;
    let mut sentence = format!(
        "wrote {} bytes to {}",
        bytes.len(),
        crate::place::shown(&path)
    );
    if !cleaned.changes.is_empty() {
        let _ = write!(
            sentence,
            " — the document named it {shown}, and {}",
            cleaned.changes.join(", ")
        );
    }
    if is_a_program(&cleaned.name, bytes) {
        sentence.push_str(
            " — its name or its first bytes say it is a program, which this reader did not run",
        );
    }
    sentence.push_str(&marked(&path));
    Ok(sentence)
}

/// Writes §7.5.6's update beside `document` as `<stem>.edited.pdf`, or the next free name after
/// it, and answers the sentence to say.
///
/// Never over the document and never over an earlier update, so an embedded document opened in a
/// tab of its own, whose name is the one it was filed under, never writes over its container's
/// update either.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn saved(document: &Path, bytes: &[u8]) -> Result<String, String> {
    beside(document, bytes.len(), |file| file.write_all(bytes))
}

/// [`saved`], for an update of a file on disk, which is copied from `original` and never carried
/// (ADR 10158): the same bytes in the same place, with a window of the file in memory at a time.
///
/// `original` is the file the document was opened from, held since: in process
/// [`viewer_core::Viewer::file_of`]'s, and in a confined window the one its worker was handed, for
/// [`saved_update`]'s reason. A file that is no longer the one the update was written over is
/// refused by [`viewer_core::Prefix::copy`], and what had been copied is taken back. A worker's
/// `update` can hold only what follows the document: nothing it says reaches the bytes before.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn appended(
    document: &Path,
    original: &pdf_syntax::file::FileBytes,
    update: &viewer_core::Appended,
) -> Result<String, String> {
    let (length, put) = joined(original, update)?;
    beside(document, length, put)
}

/// `update` after the file it was written over, as what writes both and how long they are.
fn joined(
    original: &pdf_syntax::file::FileBytes,
    update: &viewer_core::Appended,
) -> Result<
    (
        usize,
        impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
    ),
    String,
> {
    use pdf_syntax::write::CopyError;
    update
        .prefix
        .stands_in(original)
        .map_err(|refusal| format!("{refusal}; nothing was written"))?;
    let length = update.prefix.length.saturating_add(update.section.len());
    Ok((length, |file: &mut std::fs::File| {
        update
            .prefix
            .copy(original, file)
            .map_err(|refusal| match refusal {
                CopyError::Io(error) => error,
                refusal => std::io::Error::other(refusal),
            })?;
        file.write_all(&update.section)
    }))
}

/// [`saved`], to the file at `place`, which the person chose in a dialogue that asked before it
/// named one that is there (ADR 10842 point 2).
///
/// # Errors
///
/// The sentence to say, where nothing was written and what stood at `place` stands there still.
pub fn copied(place: &Path, bytes: &[u8]) -> Result<String, String> {
    put_at(place, bytes.len(), |file| file.write_all(bytes))
}

/// [`copied`], for bytes that may still be on the disk.
///
/// # Errors
///
/// As [`copied`]'s, and where the file they are read from no longer has them all.
pub fn copied_whole(place: &Path, bytes: &pdf_syntax::file::FileBytes) -> Result<String, String> {
    put_at(place, bytes.len(), |file| {
        let written = bytes.in_windows(|window| file.write_all(window))?;
        if written == bytes.len() {
            Ok(())
        } else {
            Err(std::io::Error::other("the file is shorter than it was"))
        }
    })
}

/// [`copied`], for an update of a file on disk: [`appended`]'s bytes and its refusals.
///
/// # Errors
///
/// As [`copied`]'s, and where `original` is no longer the file the update was written over.
pub fn copied_with_an_update(
    place: &Path,
    original: &pdf_syntax::file::FileBytes,
    update: &viewer_core::Appended,
) -> Result<String, String> {
    let (length, put) = joined(original, update)?;
    put_at(place, length, put)
}

/// The document an update makes, in memory: `original` itself where the update appends nothing.
///
/// # Errors
///
/// As [`copied_with_an_update`]'s.
pub fn with_an_update(
    original: &pdf_syntax::file::FileBytes,
    update: &viewer_core::Appended,
) -> Result<pdf_syntax::file::FileBytes, String> {
    update
        .prefix
        .stands_in(original)
        .map_err(|refusal| format!("{refusal}; nothing was written"))?;
    if update.section.is_empty() && update.prefix.length == original.len() {
        return Ok(original.clone());
    }
    let length = update.prefix.length.saturating_add(update.section.len());
    let mut whole = Vec::new();
    whole
        .try_reserve_exact(length)
        .map_err(|error| format!("{length} bytes do not fit in memory: {error}"))?;
    update
        .prefix
        .copy(original, &mut whole)
        .map_err(|refusal| format!("{refusal}; nothing was written"))?;
    whole.extend_from_slice(&update.section);
    Ok(whole.into())
}

/// `length` bytes written by `put` to `place`, over whatever file stands there: into a new file
/// beside it first, which takes the name once the disk holds it whole, so that a write that fails
/// leaves the file that was there.
fn put_at(
    place: &Path,
    length: usize,
    put: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<String, String> {
    let (Some(directory), Some(name)) = (place.parent(), place.file_name()) else {
        return Err(format!("{} names no file", crate::place::shown(place)));
    };
    let written = create_new(directory, (&name.to_string_lossy(), ".part"), None, put)?;
    if let Err(error) = std::fs::rename(&written, place) {
        let left = match std::fs::remove_file(&written) {
            Ok(()) => String::new(),
            Err(also) => format!("; {} is left there ({also})", crate::place::shown(&written)),
        };
        return Err(format!(
            "cannot write {}: {error}{left}",
            crate::place::shown(place)
        ));
    }
    Ok(format!(
        "saved {length} bytes to {}",
        crate::place::shown(place)
    ))
}

/// Whether `place` is the file at `document`, under whatever name.
#[must_use]
pub fn is_the_file(document: &Path, place: &Path) -> bool {
    match (document.canonicalize(), place.canonicalize()) {
        (Ok(document), Ok(place)) => document == place,
        _ => document == place,
    }
}

/// An update of `length` bytes, written by `put` beside `document` under [`saved`]'s name for it.
fn beside(
    document: &Path,
    length: usize,
    put: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<String, String> {
    let path = create_after(document, ".edited.pdf", put)?;
    Ok(format!(
        "saved {length} bytes to {}",
        crate::place::shown(&path)
    ))
}

/// The question a window asks where §7.5.6's update was refused and a whole copy can be written
/// instead, with the two answers that write one (ADRs 4172, 4219 and 4331).
///
/// Every window asks it in these words, so that which copy is the weak one is decided once: the
/// owner's `doc/questions/A1635` wants the copy under the document's own handler labelled weak
/// wherever it is offered, naming its algorithm, and the algorithm is the document's
/// ([`viewer_core::Event::FreshCopyOffered`]'s `carried`), never a fixed string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FreshCopyQuestion {
    /// The refusal, what each copy is, and where it will go.
    pub words: String,
    /// The default answer, one press: a copy under the document's own handler and passwords,
    /// its cipher named and, where ISO 32000-2 deprecates it, called weak; or, of a document that
    /// is not encrypted, a copy that is not.
    pub carried: String,
    /// The other answer: a copy at revision 6, AES-256, under two passwords typed for it.
    pub revision6: String,
}

/// Where such a copy goes unless the person said a place, as the question says it.
const BESIDE_THE_DOCUMENT: &str = "beside the document as <name>.fresh-copy.pdf";

impl FreshCopyQuestion {
    /// The same for a copy whose `place` the person chose already.
    #[must_use]
    pub fn at_the_place_chosen(mut self, place: &Path) -> Self {
        let chosen = format!("as {}", crate::place::shown(place));
        self.words = self.words.replace(BESIDE_THE_DOCUMENT, &chosen);
        self
    }

    /// The same on a window's question card, which has two answers and no field to type a password
    /// in: the default copy, or none.
    #[must_use]
    pub fn on_a_card(self) -> crate::Question {
        crate::Question {
            reasons: self.words,
            choice: format!(
                "\"{}\": {}. \"{}\" leaves the document unsaved. A copy under new passwords is \
                 offered by the GTK, Qt and Windows windows.",
                crate::restriction::GO_AHEAD,
                self.carried,
                crate::restriction::DO_NOT
            ),
        }
    }
}

/// [`FreshCopyQuestion`] for a refused update's `refusal`, offering the copy under `carried`, the
/// document's own cipher, beside revision 6 (ADR 4331).
#[must_use]
pub fn fresh_copy_question(
    refusal: &str,
    carried: Option<viewer_core::HandlerCipher>,
) -> FreshCopyQuestion {
    let (kept, carried) = match carried {
        Some(cipher) => {
            // §7.6.6 Table 25 marks `V2` and `AESV2` "deprecated in PDF 2.0" (ADR 4331).
            let cipher = if cipher.deprecated() {
                format!("{cipher}: weak, deprecated in PDF 2.0")
            } else {
                cipher.to_string()
            };
            (
                format!("keep the document's own passwords and its encryption ({cipher})"),
                format!("Save a copy under the same passwords ({cipher})"),
            )
        }
        None => (
            "be written without encryption, as the document is".to_owned(),
            "Save a copy without encryption".to_owned(),
        ),
    };
    FreshCopyQuestion {
        words: format!(
            "{refusal}.\n\nA copy of the document with your changes can be written whole \
             instead, {BESIDE_THE_DOCUMENT}, with a new file identifier. \
             It can {kept}, or be encrypted afresh with AES-256 under a user password and an \
             owner password you type for it. A digital signature of the document does not cross \
             to a copy. The original file is left as it is."
        ),
        carried,
        revision6: "Save a copy with new passwords (AES-256)".to_owned(),
    }
}

/// Why a window's "new passwords" answer cannot be given yet, or `None` where it can (ADR 4331).
///
/// Each password is typed twice, because a copy under a password nobody can type again keeps the
/// edits from the person who made them; and the owner password is required, because an empty one
/// is the password every reader tries first (§7.6.4.1), so the copy would name no owner at all.
#[must_use]
pub fn revision6_refusal(
    user: &str,
    user_again: &str,
    owner: &str,
    owner_again: &str,
) -> Option<&'static str> {
    if owner.is_empty() {
        Some("type an owner password for the copy")
    } else if user != user_again {
        Some("the user password and its repetition differ")
    } else if owner != owner_again {
        Some("the owner password and its repetition differ")
    } else {
        None
    }
}

/// Writes the whole copy a refused update offered beside `document` as
/// `<stem>.fresh-copy.pdf`, or the next free name after it, and answers the sentence to say
/// (ADR 4219).
///
/// Never over the document and never over an earlier file, as [`saved`]. A copy is a new file
/// rather than the document's bytes with something appended, so there is nothing of the
/// document's for a confined worker's answer to be checked against; it is written only where it
/// begins as §7.5.2 begins a PDF file, and under a name that runs nothing.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn fresh_copy(document: &Path, bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(b"%PDF-") {
        return Err(
            "the copy does not begin with a PDF header (ISO 32000-2 §7.5.2), so nothing was written"
                .to_owned(),
        );
    }
    let path = write_after(document, ".fresh-copy.pdf", bytes)?;
    Ok(format!(
        "wrote a whole copy, {} bytes, to {}",
        bytes.len(),
        crate::place::shown(&path)
    ))
}

/// [`saved`], for an update a **confined worker** computed: written only where its bytes begin
/// with `original`'s, which §7.5.6 makes every update do, and which the host checks without
/// reading either as a PDF (review 2385's W01, ADR 4039). A worker that answered with anything
/// else has been compromised or has a defect, and its bytes are not written.
///
/// **`original` is the file the worker was handed, never the path reopened.** An editor or a
/// sync client that replaces a file by writing another and renaming it over the name leaves the
/// worker's descriptor on the old file and the path on the new one; checked against the path,
/// every save of the reader's work would be refused with nothing else offered, while the question
/// the check asks — did the worker invent bytes that are not the document's — is answered by the
/// bytes it read (review 2470's V03, ADR 8415). The broker keeps the `FileBytes` whose descriptor
/// it passed across.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn saved_update(
    document: &Path,
    original: &pdf_syntax::file::FileBytes,
    update: &[u8],
) -> Result<String, String> {
    confined_transport::untrusted::appended(original.len(), |range| original.read(range), update)
        .map_err(|refusal| format!("{refusal}; nothing was written"))?;
    saved(document, update)
}

/// [`copied`], for a whole file a confined worker sent: checked as [`saved_update`]'s is.
///
/// # Errors
///
/// As [`copied`]'s, and where `update` does not begin with the document.
pub fn copied_update(
    place: &Path,
    original: &pdf_syntax::file::FileBytes,
    update: &[u8],
) -> Result<String, String> {
    confined_transport::untrusted::appended(original.len(), |range| original.read(range), update)
        .map_err(|refusal| format!("{refusal}; nothing was written"))?;
    copied(place, update)
}

/// Whether a file's name or its first bytes say it runs rather than shows — the media hand-off's
/// two tests, `RUN_BY_HANDLERS` and `EXECUTABLE_STARTS`.
fn is_a_program(name: &str, bytes: &[u8]) -> bool {
    let ending = split_ending(name).1.trim_start_matches('.');
    crate::policy::RUN_BY_HANDLERS
        .iter()
        .any(|handled| handled.eq_ignore_ascii_case(ending))
        || crate::policy::begins_as_a_program(bytes)
}

/// Writes the Mark of the Web beside a file just written, and answers what to add to the sentence.
#[cfg(windows)]
fn marked(path: &Path) -> String {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    match std::fs::write(&stream, b"[ZoneTransfer]\r\nZoneId=3\r\n") {
        Ok(()) => String::new(),
        Err(error) => format!(" — and it carries no Mark of the Web: {error}"),
    }
}

/// No platform but Windows has a mark std can write, as the module says.
#[cfg(not(windows))]
fn marked(_path: &Path) -> String {
    String::new()
}
#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::path::{Path, PathBuf};

    use viewer_core::Extraction;

    use super::{
        copied, extracted, extraction_target, file_name, fresh_copy, is_the_file, saved,
        saved_update,
    };

    /// A copy takes the name the person gave, over a file that stood there, and leaves no other
    /// file behind; a place that cannot be written keeps what it held.
    #[test]
    fn a_copy_takes_the_name_it_was_given() {
        let directory = scratch("copied");
        let place = directory.join("copy.pdf");
        std::fs::write(&place, b"older").expect("a file");
        let said = copied(&place, b"%PDF-1.7 newer").expect("written");
        assert!(said.contains("copy.pdf"), "{said}");
        assert_eq!(read(&place), b"%PDF-1.7 newer");
        let taken = directory.join("taken");
        std::fs::create_dir(&taken).expect("a directory of that name");
        assert!(copied(&taken, b"bytes").is_err());
        let mut names: Vec<_> = std::fs::read_dir(&directory)
            .expect("the directory")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["copy.pdf", "taken"], "no part is left behind");
        assert!(is_the_file(&place, &directory.join(".").join("copy.pdf")));
        assert!(!is_the_file(&place, &taken));
    }

    /// A directory of its own under the system's temporary one, empty.
    fn scratch(test: &str) -> PathBuf {
        crate::scratch_dir::ScratchDir::until_the_test_ends(&format!("saving-{test}"))
            .canonicalize()
            .expect("the scratch directory exists")
    }

    fn read(path: &Path) -> Vec<u8> {
        std::fs::read(path).expect("the file is there")
    }

    /// An embedded file's name holding a bidirectional override is written with the override
    /// replaced and the change said, so a file manager shows the name that was written
    /// (review 2501-I04, ADR 4040).
    #[test]
    fn a_name_with_a_bidirectional_override_is_cleaned_and_said() {
        let cleaned = file_name("invoice\u{202E}fdp.exe").expect("a file name");
        assert_eq!(cleaned.name, "invoice_fdp.exe");
        assert_eq!(
            cleaned.changes,
            vec!["characters no file name may hold became _"]
        );
    }

    /// A name past a file name's length is cut to it on a character boundary, with its
    /// extension kept, and the cut is said (ADR 9049).
    #[test]
    fn a_name_too_long_for_a_file_system_is_cut_keeping_its_extension() {
        let cleaned = file_name(&format!("{}.pdf", "é".repeat(300))).expect("a file name");
        assert!(
            cleaned.name.len() <= super::NAME_BYTES,
            "{}",
            cleaned.name.len()
        );
        assert!(cleaned.name.ends_with("é.pdf"), "{}", cleaned.name);
        assert!(cleaned.changes.iter().any(|change| change.contains("cut")));
        let plain = file_name(&"a".repeat(300)).expect("a file name");
        assert_eq!(plain.name, "a".repeat(super::NAME_BYTES));
        assert_eq!(
            file_name("short.pdf").map(|cleaned| cleaned.changes),
            Ok(Vec::new())
        );
    }

    /// Review 2385's W01: a worker's update that does not begin with the document is not written,
    /// and one that does is written as [`saved`] writes it.
    #[test]
    fn a_worker_s_update_is_written_only_where_it_appends_to_the_document() {
        let directory = scratch("worker-update");
        let document = directory.join("form.pdf");
        std::fs::write(&document, b"%PDF-1.7 original").expect("the document");
        let original = pdf_syntax::file::FileBytes::on_disk(&document).expect("the worker's file");
        let refused = saved_update(&document, &original, b"%PDF-1.7 the worker's own file")
            .expect_err("a file of the worker's composition is refused");
        assert!(
            refused.contains("prefix") && refused.contains("nothing was written"),
            "{refused}"
        );
        assert!(!directory.join("form.edited.pdf").exists());
        let said = saved_update(&document, &original, b"%PDF-1.7 original\nappended")
            .expect("an append is written");
        assert!(said.contains("form.edited.pdf"), "{said}");
        assert_eq!(
            read(&directory.join("form.edited.pdf")),
            b"%PDF-1.7 original\nappended"
        );
        assert_eq!(read(&document), b"%PDF-1.7 original");
    }

    /// Review 2470's V03: the file replaced under its name after the worker was handed it — a
    /// new file renamed over the path — does not refuse the worker's update, which is checked
    /// against the bytes the worker read; an update that does not begin with them is still refused.
    #[test]
    fn a_worker_s_update_is_checked_against_the_file_it_was_handed_not_the_path() {
        let directory = scratch("replaced-under");
        let document = directory.join("form.pdf");
        std::fs::write(&document, b"%PDF-1.7 original").expect("the document");
        let original = pdf_syntax::file::FileBytes::on_disk(&document).expect("the worker's file");
        let replacement = directory.join("form.pdf.partial");
        std::fs::write(&replacement, b"%PDF-1.7 another producer's file").expect("written");
        std::fs::rename(&replacement, &document).expect("renamed over the name");
        let said = saved_update(
            &document,
            &original,
            b"%PDF-1.7 original\n1 0 obj null endobj",
        )
        .expect("the update extends the file the worker read");
        assert!(said.contains("form.edited.pdf"), "{said}");
        let refused = saved_update(&document, &original, b"%PDF-1.7 another producer's file\nx")
            .expect_err("bytes that are not the worker's file are refused");
        assert!(refused.contains("nothing was written"), "{refused}");
    }

    /// A disk that refuses at the sync, as `ENOSPC` at writeback does.
    struct RefusedAtSync(Vec<u8>);

    impl std::io::Write for RefusedAtSync {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl super::Durable for RefusedAtSync {
        fn sync(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
        }
    }

    /// ADR 10158: an update of a file on disk is written after a copy of that file, and one whose
    /// file is no longer the file it was written over is not written at all, whichever way it
    /// changed. §7.5.6 leaves "its original contents intact", and a file spliced from two states of
    /// a document has neither's.
    #[test]
    fn an_update_goes_after_the_file_it_was_written_over_and_after_no_other() {
        let directory = scratch("appended-to-the-file");
        let document = directory.join("form.pdf");
        let edited = directory.join("form.edited.pdf");
        let original = b"%PDF-1.7 original";
        let an_hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let update =
            viewer_core::Appended::of(b"%PDF-1.7 original\nupdate".to_vec(), original.len());
        // Written an hour ago, so that a write in this test cannot fall in the same tick of the
        // file system's clock.
        let opened = || {
            std::fs::write(&document, original).expect("the document");
            std::fs::File::options()
                .write(true)
                .open(&document)
                .and_then(|file| file.set_modified(an_hour_ago))
                .expect("dated");
            pdf_syntax::file::FileBytes::on_disk(&document).expect("opens")
        };

        let handle = opened();
        for (what, now) in [
            ("longer", &b"%PDF-1.7 original and more"[..]),
            ("shorter", b"%PDF-1.7"),
            ("written to", b"%PDF-1.7 ORIGINAL"),
        ] {
            std::fs::write(&document, now).expect("changed in place");
            let refused = super::appended(&document, &handle, &update).expect_err(what);
            assert!(
                refused.contains(what) && refused.contains("nothing was written"),
                "{refused}"
            );
            assert!(!edited.exists(), "{what}");
            assert_eq!(read(&document), now, "the document is left as it is");
        }

        // The same length and the old time put back: the file system says nothing, and the bytes
        // copied are not the ones the update was written over, so what was copied is taken back.
        std::fs::write(&document, b"%PDF-1.7 ORIGINAL").expect("changed in place");
        std::fs::File::options()
            .write(true)
            .open(&document)
            .and_then(|file| file.set_modified(an_hour_ago))
            .expect("dated");
        let refused = super::appended(&document, &handle, &update).expect_err("other bytes");
        assert!(refused.contains("does not hold the bytes"), "{refused}");
        assert!(!edited.exists());

        // Replaced by a rename: the handle is on the file that was opened (review 2470's V03).
        let handle = opened();
        let other = directory.join("other.pdf");
        std::fs::write(&other, b"%PDF-1.7 another producer's").expect("another file");
        std::fs::rename(&other, &document).expect("renamed over the document");
        let said = super::appended(&document, &handle, &update).expect("the file opened stands");
        assert!(said.starts_with("saved 24 bytes to "), "{said}");
        assert_eq!(read(&edited), b"%PDF-1.7 original\nupdate");
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// A save that fails half way leaves the document as it was, the file saved before it as it
    /// was, and nothing of its own (ADR 10158).
    #[test]
    fn a_save_that_fails_half_way_leaves_every_file_as_it_was() {
        let directory = scratch("fails-half-way");
        let document = directory.join("form.pdf");
        std::fs::write(&document, b"%PDF-1.7 original").expect("the document");
        std::fs::write(directory.join("form.edited.pdf"), b"the first save").expect("a save");
        let refused = super::beside(&document, 30, |file| {
            file.write_all(b"%PDF-1.7 orig")?;
            Err(std::io::Error::other("no space left on device"))
        })
        .expect_err("the disk is full");
        assert!(refused.contains("no space left"), "{refused}");
        assert_eq!(read(&document), b"%PDF-1.7 original");
        assert_eq!(read(&directory.join("form.edited.pdf")), b"the first save");
        assert!(!directory.join("form.edited (2).pdf").exists());
        let _ = std::fs::remove_dir_all(&directory);
    }

    /// Review 2470's V02: a save the disk refuses at the sync is not counted as written, and the
    /// file it created is taken back.
    #[test]
    fn a_save_the_disk_refuses_at_the_sync_is_not_written() {
        let directory = scratch("refused-at-sync");
        let path = directory.join("form.edited.pdf");
        std::fs::write(&path, b"").expect("the file write_new created");
        let refused = super::written(&path, RefusedAtSync(Vec::new()), |file| {
            file.write_all(b"%PDF-1.7 update")
        })
        .expect_err("a refused sync is a refused save");
        assert!(refused.contains("cannot write"), "{refused}");
        assert!(!path.exists(), "the file is taken back");
        let kept = std::fs::File::create(&path).expect("created");
        super::written(&path, kept, |file| file.write_all(b"%PDF-1.7 update"))
            .expect("a file the disk keeps is written");
        assert_eq!(read(&path), b"%PDF-1.7 update");
    }

    /// Two `ZUGFeRD` invoices in one folder both carry `factur-x.xml`: the second save takes the
    /// next free name and the first file keeps its bytes.
    #[test]
    fn a_save_never_writes_over_a_file_already_there() {
        let directory = scratch("collision");
        std::fs::write(directory.join("factur-x.xml"), b"one").expect("the first invoice's file");
        let said = extracted(
            Extraction::Asked,
            Some(&directory),
            None,
            "factur-x.xml",
            b"second",
        )
        .expect("written");
        assert_eq!(read(&directory.join("factur-x.xml")), b"one");
        assert_eq!(read(&directory.join("factur-x (2).xml")), b"second");
        assert!(said.contains("factur-x (2).xml"), "{said}");
    }

    /// ADR 4219: the copy a refused update offered goes beside the document under a name of its
    /// own, never over the document or an earlier copy, and bytes that do not begin as a PDF file
    /// are not written at all.
    #[test]
    fn a_fresh_copy_is_written_beside_the_document_and_never_over_it() {
        let directory = scratch("fresh-copy");
        let document = directory.join("form.pdf");
        std::fs::write(&document, b"%PDF-1.4 the original").expect("the document");
        let said = fresh_copy(&document, b"%PDF-1.4 the copy").expect("written");
        assert_eq!(read(&document), b"%PDF-1.4 the original");
        assert_eq!(
            read(&directory.join("form.fresh-copy.pdf")),
            b"%PDF-1.4 the copy"
        );
        assert!(said.contains("form.fresh-copy.pdf"), "{said}");
        fresh_copy(&document, b"%PDF-1.4 again").expect("written");
        assert_eq!(
            read(&directory.join("form.fresh-copy (2).pdf")),
            b"%PDF-1.4 again"
        );
        let refused = fresh_copy(&document, b"MZ not a PDF").expect_err("refused");
        assert!(refused.contains("§7.5.2"), "{refused}");
    }

    /// ADR 4331: the question offers both copies, and the one under the document's own handler
    /// names the document's cipher and, where Table 25 deprecates it, calls it weak.
    #[test]
    fn the_question_names_the_documents_own_cipher_and_calls_a_deprecated_one_weak() {
        use viewer_core::HandlerCipher;
        let rc4 = super::fresh_copy_question("refused", Some(HandlerCipher::Rc4 { key_bits: 40 }));
        assert_eq!(
            rc4.carried,
            "Save a copy under the same passwords (RC4 with a 40-bit key: weak, deprecated in PDF \
             2.0)"
        );
        assert_eq!(rc4.revision6, "Save a copy with new passwords (AES-256)");
        assert!(rc4.words.starts_with("refused."), "{}", rc4.words);
        assert!(rc4.words.contains("RC4 with a 40-bit key"), "{}", rc4.words);
        let aes = super::fresh_copy_question("refused", Some(HandlerCipher::Aes128));
        assert!(aes.carried.contains("AES-128: weak"), "{}", aes.carried);
        let strong = super::fresh_copy_question("refused", Some(HandlerCipher::Aes256));
        assert!(!strong.carried.contains("weak"), "{}", strong.carried);
        // `doc/questions/A2805`: a signature does not cross, whatever the document is encrypted by.
        assert!(strong.words.contains("signature"), "{}", strong.words);
        let plain = super::fresh_copy_question("refused", None);
        assert_eq!(plain.carried, "Save a copy without encryption");
        assert!(!plain.words.contains("own passwords"), "{}", plain.words);
        assert!(plain.words.contains("signature"), "{}", plain.words);
    }

    /// ADR 4331: the new passwords are typed twice, and an owner password is required.
    #[test]
    fn revision_6_asks_for_an_owner_password_and_each_password_twice() {
        use super::revision6_refusal;
        assert!(revision6_refusal("", "", "", "").is_some());
        assert!(revision6_refusal("a", "b", "owner", "owner").is_some());
        assert!(revision6_refusal("a", "a", "owner", "ownr").is_some());
        assert_eq!(revision6_refusal("", "", "owner", "owner"), None);
        assert_eq!(revision6_refusal("user", "user", "owner", "owner"), None);
    }

    /// A symbolic link at the name is not followed: the file it points at keeps its bytes.
    #[cfg(unix)]
    #[test]
    fn a_save_does_not_follow_a_link_at_its_name() {
        let directory = scratch("link");
        let inside = directory.join("inside");
        std::fs::create_dir_all(&inside).expect("a directory");
        std::fs::write(directory.join("outside.txt"), b"keep").expect("the outside file");
        std::os::unix::fs::symlink("../outside.txt", inside.join("a.txt")).expect("a link");
        extracted(Extraction::Asked, Some(&inside), None, "a.txt", b"attack").expect("written");
        assert_eq!(read(&directory.join("outside.txt")), b"keep");
        assert_eq!(read(&inside.join("a (2).txt")), b"attack");
    }

    /// An attachment named as the document holding it does not truncate the document.
    #[test]
    fn a_save_never_writes_the_open_document() {
        let directory = scratch("container");
        let document = directory.join("report.pdf");
        std::fs::write(&document, b"%PDF-1.7 the container").expect("the document");
        extracted(
            Extraction::Asked,
            Some(&directory),
            Some(&document),
            "report.pdf",
            b"%PDF-1.7 the attachment",
        )
        .expect("written");
        assert_eq!(read(&document), b"%PDF-1.7 the container");
        assert_eq!(
            read(&directory.join("report (2).pdf")),
            b"%PDF-1.7 the attachment"
        );
    }

    /// A name with no file name in it is refused, never joined whole and never resolved against
    /// the current directory; every name that is written lands in the directory itself.
    #[test]
    fn a_name_that_is_not_a_file_name_is_refused() {
        let directory = scratch("refused");
        for name in [
            "..",
            "/",
            "",
            ".",
            "C:",
            "\\\\host\\share",
            "//host/share",
            "...",
            " . ",
        ] {
            assert!(
                extraction_target(&directory, name).is_err(),
                "{name:?} is refused"
            );
        }
        assert!(extracted(Extraction::Asked, None, None, "a.txt", b"x").is_err());
        for name in [
            "../../etc/passwd",
            "C:\\Windows\\x.dll",
            "\\\\host\\share\\x.txt",
            "a/b",
        ] {
            let (path, _) = extraction_target(&directory, name).expect("a last component");
            assert_eq!(path.parent(), Some(directory.as_path()), "{name:?}");
        }
    }

    /// Device names, streams, trailing dots and spaces, controls and a leading dot are each made
    /// into an ordinary visible name, and the change is said.
    #[test]
    fn a_name_windows_or_a_shell_would_read_otherwise_is_cleaned() {
        let cleaned = |name: &str| file_name(name).expect("a name").name;
        assert_eq!(cleaned("CON"), "_CON");
        assert_eq!(cleaned("nul.txt"), "_nul.txt");
        assert_eq!(cleaned("com1.tar.gz"), "_com1.tar.gz");
        assert_eq!(cleaned("a.pdf:x"), "a.pdf_x");
        assert_eq!(cleaned("name. "), "name");
        assert_eq!(cleaned("a\u{7}b"), "a_b");
        assert_eq!(cleaned(".bashrc"), "bashrc");
        assert_eq!(cleaned("console.txt"), "console.txt");
        assert_eq!(
            file_name("factur-x.xml").expect("a name").changes,
            Vec::<&str>::new()
        );
        assert_eq!(
            file_name(".bashrc").expect("a name").changes,
            ["a leading dot, which hides a file, was removed"]
        );
    }

    /// A click's offer writes nothing.
    #[test]
    fn an_offered_file_is_not_written() {
        let directory = scratch("offered");
        assert!(extracted(Extraction::Activated, Some(&directory), None, "a.txt", b"x").is_err());
        assert!(!directory.join("a.txt").exists());
    }

    /// A program is said to be one.
    #[test]
    fn a_program_is_named_as_one() {
        let directory = scratch("program");
        let said = extracted(Extraction::Asked, Some(&directory), None, "run.sh", b"echo")
            .expect("written");
        assert!(said.contains("is a program"), "{said}");
        let said = extracted(
            Extraction::Asked,
            Some(&directory),
            None,
            "x.bin",
            b"\x7fELF",
        )
        .expect("written");
        assert!(said.contains("is a program"), "{said}");
    }

    /// §7.5.6's update never writes over an earlier one, and an embedded document's own save never
    /// over the container's (review 2378's A12).
    #[test]
    fn an_update_never_writes_over_an_earlier_one() {
        let directory = scratch("update");
        let document = directory.join("report.pdf");
        std::fs::write(&document, b"%PDF-1.7").expect("the document");
        saved(&document, b"first update").expect("written");
        let embedded = crate::Named::embedded(Some(&directory), "report.pdf", None);
        saved(&embedded.path, b"the embedded one's update").expect("written");
        assert_eq!(read(&directory.join("report.edited.pdf")), b"first update");
        assert_eq!(
            read(&directory.join("report.edited (2).pdf")),
            b"the embedded one's update"
        );
        assert_eq!(read(&document), b"%PDF-1.7");
    }
}
