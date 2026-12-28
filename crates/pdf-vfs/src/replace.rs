//! How a document on disk is replaced: a new file written beside it, given what the old one
//! carried, and renamed over it.
//!
//! [`crate::generation::Backing::commit`] owes atomicity — a reader sees all of the old document or
//! all of the new one — and that is the `rename(2)`. Everything else here is about what the
//! rename must *not* do, and each is one of review 2395's findings:
//!
//! - **Leave nothing behind when it is cut short** (F06). The new bytes are written into a file
//!   with no name at all where Linux offers one (`O_TMPFILE`), and given a name only once they
//!   are on the disk, the instant before the rename moves that name over the document. A
//!   process killed while it writes leaves an inode with no directory entry, which the file
//!   system frees when the descriptor closes with it: nothing for a later open to mistake for
//!   the document, and nothing that accumulates. Where no unnamed file can be had, the file is
//!   named from its creation; either way a name of this module's shape left by a process that
//!   died is removed by the next commit of the same document, under the lock every commit holds
//!   ([`sweep`]).
//! - **Keep what the old file carried** (F07). The new file is a new inode, so whatever the
//!   inode held and the bytes do not — its group, its POSIX ACLs, its extended attributes, its
//!   mode — would be lost by a rename that carried only bytes. Each is copied from the open
//!   document before a byte is written, and one that cannot be carried refuses the commit by
//!   name ([`Unkept`]) rather than replacing the document with a file that has quietly lost it.
//!   The owner is the one thing not carried: a process that may change a file's owner is
//!   privileged, and a privileged process has no business serving a mount. On Windows the same
//!   place is held by the access list, the integrity label, the attributes and the named streams,
//!   among them the one that says a file came from the Internet (ADR 10486).

use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// An attribute of the document that the replacement could not be given, and so a commit that
/// did not happen.
///
/// The document is untouched when this is returned: every attribute is carried before the
/// rename, so a refusal here is a refusal before the only step that changes anything.
#[derive(Debug, thiserror::Error)]
#[error(
    "{document}: the replacement could not be given {attribute} that the document carries \
     ({error}), and a replacement without it would lose it; nothing was written"
)]
pub struct Unkept {
    /// The document, as the face names it.
    pub document: String,
    /// Which attribute, in words: "the group 44", "the extended attribute `user.origin`".
    pub attribute: String,
    /// What the file system said when it was asked to carry it.
    pub error: io::Error,
}

/// Why a replacement did not happen.
#[derive(Debug)]
pub(crate) enum Failed {
    /// An attribute the document carries could not be carried.
    #[cfg_attr(
        not(any(unix, windows)),
        expect(
            dead_code,
            reason = "elsewhere no attribute is carried but the mode, whose refusal is `Io`"
        )
    )]
    Unkept(Unkept),
    /// The file system's.
    Io(io::Error),
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Distinguishes one commit's temporary name from another's within this process.
static NEXT_TEMPORARY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The document's directory and its name in it, which is where every name here is made.
struct Place<'a> {
    /// The directory, which a rename does not leave.
    directory: &'a Path,
    /// The document's own name, for the temporary names that are recognisably its.
    name: String,
}

impl<'a> Place<'a> {
    /// Where `target` is.
    fn of(target: &'a Path) -> Self {
        Self {
            directory: target.parent().unwrap_or_else(|| Path::new(".")),
            name: target.file_name().map_or_else(
                || String::from("document"),
                |name| name.to_string_lossy().into_owned(),
            ),
        }
    }

    /// What a temporary name of this document begins with.
    fn prefix(&self) -> String {
        format!(".{}.pdfvfs-", self.name)
    }

    /// A temporary name for this document that nothing else holds: hidden, in the document's
    /// own directory because `rename` is atomic only within one file system, and named after
    /// this process and this write, so that two mounts of one file, or one mount committing
    /// twice, never race for one name.
    fn temporary(&self) -> PathBuf {
        let ticket = NEXT_TEMPORARY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.directory
            .join(format!("{}{}-{ticket}", self.prefix(), std::process::id()))
    }

    /// Whether `name` is one [`Place::temporary`] made for this document: the prefix, then
    /// exactly a process number, a hyphen and a ticket. Exactly, because a *document* may be
    /// called `.a.pdf.pdfvfs-1-2.pdf`, and its own temporary names begin with `a.pdf`'s prefix.
    fn made(&self, name: &str) -> bool {
        let Some(rest) = name.strip_prefix(&self.prefix()) else {
            return false;
        };
        let digits =
            |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        rest.split_once('-')
            .is_some_and(|(process, ticket)| digits(process) && digits(ticket))
    }
}

/// Removes the temporary names a commit of the document at `target` left when its process died.
///
/// **Called only under the commit's exclusive lock on the file `target` names, and only once that
/// file is known to be the one the path names.** That is what makes every such name a leftover:
/// a commit creates its name while holding the same lock on the same file, and the rename that
/// ends it gives the path a different file before the lock is let go — so no commit that is
/// still alive can hold a name of this shape while another holds that lock. With `O_TMPFILE` the
/// only such name is the one made the instant before the rename; without it, a name lives from
/// the first byte written.
///
/// A name that cannot be removed is left for the next commit: this is cleanup, and the commit it
/// runs inside has not yet done anything a failed cleanup could undo.
pub(crate) fn sweep(target: &Path) {
    let place = Place::of(target);
    let Ok(entries) = std::fs::read_dir(place.directory) else {
        return;
    };
    for entry in entries.flatten() {
        let named = entry.file_name();
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        if is_file && named.to_str().is_some_and(|name| place.made(name)) {
            // Left for the next commit if it cannot go; see above.
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Replaces the file at `target` with `bytes`, carrying what `original` — the document, open —
/// carries.
///
/// In order: a file with no name (or, where none can be had, a new name), the document's group,
/// extended attributes and ACLs, and mode given to it, the bytes written and synced, a name made
/// for it, the rename, and the directory synced. Synced before the rename, because a rename that
/// published bytes not yet on the disk would have moved the window it exists to close; the
/// directory after, because on Linux the rename is metadata and a crash can otherwise lose the
/// name while keeping both files.
///
/// **The mode is carried and the inode is not.** A replacement gives the document a new inode, so
/// a hard link to it keeps the old content and a reader holding the file open keeps reading the
/// old document — the guarantee RFC 0003 section 5.4 makes inside this crate ("an open virtual
/// file keeps the generation it was opened under"), here enforced by the kernel.
pub(crate) fn replace(target: &Path, original: &File, bytes: &[u8]) -> Result<(), Failed> {
    let place = Place::of(target);
    let carried = original.metadata()?;
    #[cfg(target_os = "linux")]
    let unnamed = unnamed(&place, &carried)?;
    // No platform but Linux has a file that is named after it is written.
    #[cfg(not(target_os = "linux"))]
    let unnamed: Option<File> = None;
    let (mut file, mut named) = if let Some(file) = unnamed {
        (file, None)
    } else {
        let temporary = place.temporary();
        (new_named(&temporary, &carried)?, Some(temporary))
    };
    let written = (|| -> Result<(), Failed> {
        carry(&place, original, &file)?;
        #[cfg(windows)]
        if let Some(temporary) = &named {
            carry_streams(&place, target, temporary)?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        let source = if let Some(temporary) = &named {
            temporary.clone()
        } else {
            let temporary = place.temporary();
            name(&file, &temporary)?;
            named = Some(temporary.clone());
            temporary
        };
        std::fs::rename(&source, target)?;
        named = None;
        // A file system that will not open a directory for reading is not a reason to fail a
        // write that has already happened.
        if let Ok(handle) = File::open(place.directory) {
            let _ = handle.sync_all();
        }
        Ok(())
    })();
    if let Some(temporary) = named {
        // The write failed after a name was made: the name goes with it. A crash here instead
        // leaves it for [`sweep`].
        let _ = std::fs::remove_file(temporary);
    }
    written
}

/// A new file at `temporary`, refused if anything is there already — a planted symbolic link
/// to somebody else's file is refused rather than followed — and created with the document's
/// mode, so the bytes are never readable by anybody the document is not readable by.
fn new_named(temporary: &Path, carried: &std::fs::Metadata) -> io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        options.mode(carried.permissions().mode() & 0o7777);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
        // Held only by what creates the file, so asked for here: a list or a label may be given
        // through this handle whatever the list then says about opening another.
        options
            .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC | WRITE_OWNER)
            .attributes(carried.file_attributes() & CREATED_WITH);
    }
    #[cfg(not(any(unix, windows)))]
    let _ = carried;
    options.open(temporary)
}

/// `winnt.h`'s `GENERIC_READ`.
#[cfg(windows)]
const GENERIC_READ: u32 = 0x8000_0000;

/// `winnt.h`'s `GENERIC_WRITE`.
#[cfg(windows)]
const GENERIC_WRITE: u32 = 0x4000_0000;

/// `winnt.h`'s `WRITE_DAC`: the access list may be set.
#[cfg(windows)]
const WRITE_DAC: u32 = 0x0004_0000;

/// `winnt.h`'s `WRITE_OWNER`, which setting an integrity label takes.
#[cfg(windows)]
const WRITE_OWNER: u32 = 0x0008_0000;

/// `winnt.h`'s `FILE_ATTRIBUTE_ENCRYPTED`.
#[cfg(windows)]
const ENCRYPTED: u32 = 0x4000;

/// The attributes the replacement is created with where the document has them: hidden (0x2),
/// system (0x4), archive (0x20), not indexed (0x2000) and encrypted, the last of which can be given
/// at no later moment. Read-only is not among them, and is given by [`carry`].
#[cfg(windows)]
const CREATED_WITH: u32 = 0x2 | 0x4 | 0x20 | 0x2000 | ENCRYPTED;

/// A file with no name in the document's directory, where Linux can make one and can later name
/// it.
///
/// Naming it later goes through `/proc/self/fd` (`linkat(2)` with `AT_SYMLINK_FOLLOW`), since
/// `AT_EMPTY_PATH` asks for a capability an unprivileged mount does not have; so a system with
/// no `/proc` takes the named route from the start rather than discover after the write that it
/// cannot finish. A file system that has no unnamed files answers `EOPNOTSUPP` (or, before Linux
/// 3.11's call existed, `EISDIR`), and that too is the named route rather than a failure.
#[cfg(target_os = "linux")]
fn unnamed(place: &Place<'_>, carried: &std::fs::Metadata) -> io::Result<Option<File>> {
    use rustix::fs::{Mode, OFlags};
    use std::os::unix::fs::PermissionsExt as _;

    if !Path::new("/proc/self/fd").is_dir() {
        return Ok(None);
    }
    let mode = Mode::from_bits_truncate(carried.permissions().mode() & 0o7777);
    match rustix::fs::open(
        place.directory,
        OFlags::TMPFILE | OFlags::WRONLY | OFlags::CLOEXEC,
        mode,
    ) {
        Ok(descriptor) => Ok(Some(File::from(descriptor))),
        Err(rustix::io::Errno::OPNOTSUPP | rustix::io::Errno::ISDIR) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Gives the unnamed `file` the name `temporary`.
#[cfg(target_os = "linux")]
fn name(file: &File, temporary: &Path) -> io::Result<()> {
    use std::os::fd::AsRawFd as _;
    let through = format!("/proc/self/fd/{}", file.as_raw_fd());
    rustix::fs::linkat(
        rustix::fs::CWD,
        through.as_str(),
        rustix::fs::CWD,
        temporary,
        rustix::fs::AtFlags::SYMLINK_FOLLOW,
    )?;
    Ok(())
}

/// Never reached: [`replace`] makes an unnamed file on Linux alone.
#[cfg(not(target_os = "linux"))]
fn name(_file: &File, _temporary: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Gives `file` what `original` carries besides its bytes: the group, the extended attributes —
/// which on Linux include the POSIX ACLs, stored as `system.posix_acl_access` — and the mode,
/// last, because a change of group clears the set-group-ID bit and an ACL written rewrites the
/// group bits of the mode.
fn carry(place: &Place<'_>, original: &File, file: &File) -> Result<(), Failed> {
    let had = original.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        if file.metadata()?.gid() != had.gid() {
            std::os::unix::fs::fchown(file, None, Some(had.gid()))
                .map_err(|error| unkept(place, format!("the group {}", had.gid()), error))?;
        }
    }
    #[cfg(target_os = "linux")]
    carry_extended(place, original, file)?;
    #[cfg(windows)]
    carry_guards(place, original, file)?;
    #[cfg(not(any(unix, windows)))]
    let _ = place;
    // Set again after the open, because the open's mode passed through the umask: what is
    // carried is the document's mode, not the process's idea of a default.
    file.set_permissions(had.permissions())?;
    Ok(())
}

/// Gives `file` the access list and the integrity label of `original`, each read back, and holds it
/// to the document's encryption, which it was created with or never will have.
#[cfg(windows)]
fn carry_guards(place: &Place<'_>, original: &File, file: &File) -> Result<(), Failed> {
    use std::os::windows::fs::MetadataExt as _;
    use windows_sandbox::{Guard, Guarded};

    let had = original.metadata()?.file_attributes() & ENCRYPTED;
    if had & !file.metadata()?.file_attributes() != 0 {
        return Err(unkept(
            place,
            String::from("the encryption"),
            io::Error::other("the file system made the new file without it"),
        ));
    }
    for (guard, words) in [
        (Guard::AccessList, "the access list"),
        (Guard::IntegrityLabel, "the integrity label"),
    ] {
        let given = Guarded::of(original, guard)
            .and_then(|guarded| guarded.give(file))
            .map_err(|error| unkept(place, String::from(words), io::Error::other(error)))?;
        if !given {
            return Err(unkept(
                place,
                String::from(words),
                io::Error::other("the file system answered another one when it was read back"),
            ));
        }
    }
    Ok(())
}

/// Copies every named stream of the document at `target` onto the file at `temporary`, once that
/// has the document's access list.
#[cfg(windows)]
fn carry_streams(place: &Place<'_>, target: &Path, temporary: &Path) -> Result<(), Failed> {
    /// The stream `name` of the file at `path`, as a path spells it.
    fn stream(path: &Path, name: &std::ffi::OsStr) -> PathBuf {
        let mut spelled = path.as_os_str().to_owned();
        spelled.push(name);
        PathBuf::from(spelled)
    }

    let names = windows_sandbox::stream_names(target).map_err(|error| {
        unkept(
            place,
            String::from("the named streams"),
            io::Error::other(error),
        )
    })?;
    for name in names {
        let copied = File::open(stream(target, &name)).and_then(|mut from| {
            let mut to = File::create(stream(temporary, &name))?;
            io::copy(&mut from, &mut to)?;
            to.sync_all()
        });
        copied.map_err(|error| {
            unkept(
                place,
                format!("the named stream `{}`", name.to_string_lossy()),
                error,
            )
        })?;
    }
    Ok(())
}

/// Copies every extended attribute `original` lists onto `file`.
///
/// Every one this process can *list* is copied, and one it cannot set refuses the commit by name.
/// `trusted.*` is listed only to a privileged process, so an unprivileged mount neither sees nor
/// carries it — which is the kernel's statement that such a process may not, and not something a
/// mount can do otherwise.
#[cfg(target_os = "linux")]
fn carry_extended(place: &Place<'_>, original: &File, file: &File) -> Result<(), Failed> {
    use rustix::io::Errno;

    let names = match listed(original) {
        Ok(names) => names,
        // A file system that keeps no extended attributes has none to carry.
        Err(Errno::OPNOTSUPP) => return Ok(()),
        Err(error) => return Err(io::Error::from(error).into()),
    };
    for entry in names.split_inclusive(|byte| *byte == 0) {
        let Ok(attribute) = std::ffi::CStr::from_bytes_with_nul(entry) else {
            continue;
        };
        let spelled = || format!("the extended attribute `{}`", attribute.to_string_lossy());
        let value = match value_of(original, attribute) {
            Ok(value) => value,
            // Removed between the listing and the reading: not there to carry.
            Err(Errno::NODATA) => continue,
            Err(error) => return Err(unkept(place, spelled(), error.into())),
        };
        rustix::fs::fsetxattr(file, attribute, &value, rustix::fs::XattrFlags::empty())
            .map_err(|error| unkept(place, spelled(), error.into()))?;
    }
    Ok(())
}

/// How many times a listing or a value that grew between being measured and being read is
/// measured again before the change is reported.
#[cfg(target_os = "linux")]
const RESIZES: usize = 4;

/// The names of `file`'s extended attributes, each ending in a NUL, as `flistxattr(2)` gives them.
#[cfg(target_os = "linux")]
fn listed(file: &File) -> Result<Vec<u8>, rustix::io::Errno> {
    let mut last = rustix::io::Errno::RANGE;
    for _ in 0..RESIZES {
        let mut names = vec![0_u8; rustix::fs::flistxattr_query(file)?];
        match rustix::fs::flistxattr(file, names.as_mut_slice()) {
            Ok(length) => {
                names.truncate(length);
                return Ok(names);
            }
            Err(error) => last = error,
        }
        if last != rustix::io::Errno::RANGE {
            break;
        }
    }
    Err(last)
}

/// The value of `file`'s extended attribute `attribute`.
#[cfg(target_os = "linux")]
fn value_of(file: &File, attribute: &std::ffi::CStr) -> Result<Vec<u8>, rustix::io::Errno> {
    let mut last = rustix::io::Errno::RANGE;
    for _ in 0..RESIZES {
        let mut value = vec![0_u8; rustix::fs::fgetxattr_query(file, attribute)?];
        match rustix::fs::fgetxattr(file, attribute, value.as_mut_slice()) {
            Ok(length) => {
                value.truncate(length);
                return Ok(value);
            }
            Err(error) => last = error,
        }
        if last != rustix::io::Errno::RANGE {
            break;
        }
    }
    Err(last)
}

/// The refusal for `attribute`.
#[cfg_attr(
    not(any(unix, windows)),
    expect(
        dead_code,
        reason = "elsewhere no attribute is carried but the mode, whose refusal is `Io`"
    )
)]
fn unkept(place: &Place<'_>, attribute: String, error: io::Error) -> Failed {
    Failed::Unkept(Unkept {
        document: place.directory.join(&place.name).display().to_string(),
        attribute,
        error,
    })
}

#[cfg(test)]
mod tests {
    use super::Place;
    use std::path::Path;

    #[test]
    fn a_temporary_name_is_recognised_exactly() {
        let place = Place::of(Path::new("/d/a.pdf"));
        assert!(place.made(".a.pdf.pdfvfs-12-0"));
        assert!(!place.made(".a.pdf.pdfvfs-12-"));
        assert!(!place.made(".a.pdf.pdfvfs-1-2.pdfvfs-3-4"));
        assert!(!place.made("a.pdf"));
        assert!(!place.made(".b.pdf.pdfvfs-12-0"));
    }

    /// A document whose access list is its own and which says it came from the Internet keeps
    /// both through a replacement (review 3208's B13).
    #[cfg(windows)]
    #[test]
    fn a_replacement_keeps_the_access_list_and_the_streams() {
        use windows_sandbox::{Guard, Guarded};

        let directory =
            std::env::temp_dir().join(format!("pdf-vfs-carried-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        let document = directory.join("d.pdf");
        std::fs::write(&document, b"old").expect("written");
        let zone = directory.join("d.pdf:Zone.Identifier");
        std::fs::write(&zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").expect("a named stream");
        // The folder's entries are taken off, and everybody may read: a list no new file here has.
        let restricted = std::process::Command::new("icacls")
            .arg(&document)
            .args(["/inheritance:d", "/grant", "*S-1-1-0:(R)"])
            .output()
            .expect("icacls runs");
        assert!(restricted.status.success(), "{restricted:?}");

        let original = std::fs::File::open(&document).expect("opened");
        let had = Guarded::of(&original, Guard::AccessList).expect("read");
        super::replace(&document, &original, b"new").expect("replaced");
        drop(original);
        assert_eq!(std::fs::read(&document).expect("read"), b"new");
        let now = Guarded::of(
            &std::fs::File::open(&document).expect("opened"),
            Guard::AccessList,
        )
        .expect("read");
        assert!(had.says_as(&now).expect("compared"));
        assert_eq!(
            std::fs::read(&zone).expect("the stream is there"),
            b"[ZoneTransfer]\r\nZoneId=3\r\n"
        );
        let _ = std::fs::remove_dir_all(&directory);
    }
}
