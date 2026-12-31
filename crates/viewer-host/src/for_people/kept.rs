//! The people a copy was made for before, kept on this machine for the next one: a folder with one
//! certificate in a file each, readable by its owner alone (ADR 11548).
//!
//! It lies beside the list of the last files and follows the same word: what a person who does not want
//! to be remembered chooses is neither written nor read, and *Forget All Files* takes it away. **It is
//! read when the dialogue is opened and at no other time**, so that a window begins without it.
//!
//! A file is named by the sum over the certificate in it, and one whose name is not its sum, that is
//! too large or no person's is passed over: what lies there is this program's own and worth little.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pdf_transform::protect::people::Person;
use sha2::Digest as _;

use crate::left_unsaved::{put, slot};

/// The most people who are kept. Whoever was chosen longest ago goes for a new one.
pub(super) const MOST: usize = 50;

/// The largest file of a person that is read, in bytes. A certificate takes one or two thousand.
pub(super) const LARGEST: u64 = 256 * 1024;

/// How many names in the folder are looked at, whoever else put them there.
const LOOKED_AT: usize = 1000;

/// What the name of a file ends in, and that of the person's own certificate.
const ENDING: &str = "cer";
const OWN: &str = "own.cer";

/// Whom the folder holds.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The person's own certificate, where they said which it is.
    pub(super) own: Option<Person>,
    /// The others, the one chosen last first.
    pub(super) others: Vec<Person>,
}

/// The sum over `certificate`, by which a file is named and one person told from another.
pub(super) fn sum(certificate: &[u8]) -> String {
    use std::fmt::Write as _;
    sha2::Sha256::digest(certificate)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // A `String` takes every write.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn place(folder: &Path, person: &Person, own: bool) -> PathBuf {
    let ending = if own { OWN } else { ENDING };
    folder.join(format!("{}.{ending}", sum(person.certificate())))
}

/// The bytes of the file at `path`, where it is a file and no larger than [`LARGEST`].
pub(super) fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    // Asked of the name before the file is opened: opening a pipe would wait for its other end.
    if !path.metadata()?.is_file() {
        return Err(io::Error::other("it is not a file"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LARGEST.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > LARGEST {
        return Err(io::Error::other("it is far too large for a certificate"));
    }
    Ok(bytes)
}

/// Whom `folder` holds. One that is not there holds nobody.
pub(super) fn read(folder: &Path) -> Kept {
    let mut kept = Kept::default();
    let mut files = files(folder);
    files.truncate(MOST);
    for (_, path) in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let Some((named, ending)) = name.split_once('.') else {
            continue;
        };
        let Some(person) = read_file(&path)
            .ok()
            .and_then(|bytes| Person::read(&bytes).ok())
            .filter(|person| sum(person.certificate()) == named)
        else {
            continue;
        };
        if ending == OWN {
            kept.own.get_or_insert(person);
        } else {
            kept.others.push(person);
        }
    }
    kept
}

/// The files of the folder that may be a person's, the one written last first.
fn files(folder: &Path) -> Vec<(SystemTime, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .take(LOOKED_AT)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            let found = entry.metadata().ok()?;
            let named = path.extension().is_some_and(|ending| ending == ENDING);
            (named && found.is_file())
                .then(|| (found.modified().unwrap_or(SystemTime::UNIX_EPOCH), path))
        })
        .collect();
    files.sort_by(|(one, _), (other, _)| other.cmp(one));
    files
}

/// Keeps `others`, and `own` as the person's own, as chosen now; the oldest go where they are too many.
pub(super) fn keep<'a>(
    folder: &Path,
    own: Option<&Person>,
    others: impl Iterator<Item = &'a Person>,
) -> io::Result<()> {
    slot::make(folder)?;
    for person in others {
        put(&place(folder, person, false), person.certificate())?;
    }
    if let Some(own) = own {
        let at = place(folder, own, true);
        put(&at, own.certificate())?;
        // There is one of oneself, who is not one of the others as well.
        for (_, path) in files(folder) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path != at && name.ends_with(OWN) {
                gone(&path)?;
            }
        }
        gone(&place(folder, own, false))?;
    }
    for (_, path) in files(folder).into_iter().skip(MOST) {
        gone(&path)?;
    }
    Ok(())
}

/// Takes `person` out of the folder.
pub(super) fn forget(folder: &Path, person: &Person) -> io::Result<()> {
    gone(&place(folder, person, false))?;
    gone(&place(folder, person, true))
}

/// Takes everybody out of it, and it with them where nobody else put something there.
pub(crate) fn forget_all(folder: &Path) -> io::Result<()> {
    for (_, path) in files(folder) {
        gone(&path)?;
    }
    // A folder with something else in it stays, and is no person's.
    let _ = std::fs::remove_dir(folder);
    Ok(())
}

fn gone(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
