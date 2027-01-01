//! What tells one state of one file from another without reading it.

use std::time::SystemTime;

use pdf_syntax::FileBytes;

/// What tells one state of one file from another without reading it: the file system's own number
/// for it where it gives one, its length, when it was last written, and, on Unix, when its record
/// last changed.
///
/// Asked of the open file rather than of the path, so a file renamed over the path between the two
/// cannot answer for the one that was handed over. The record's time is what no program can put
/// back, so other bytes of the same length under the old time of writing are another state too. It
/// also moves where only the permissions or an extended attribute did, and the file then counts as
/// changed although it reads the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stamp {
    /// Bytes this window holds itself, which nothing else can change.
    Held,
    /// A file on the disk.
    OnDisk {
        /// Its length.
        length: u64,
        /// When it was last written.
        modified: SystemTime,
        /// The device it is on, and its number there.
        #[cfg(unix)]
        number: (u64, u64),
        /// When its record last changed, in seconds and nanoseconds.
        #[cfg(unix)]
        recorded: (i64, i64),
    },
}

impl Stamp {
    /// Whether a file held open that had `then` and has this now reads as it did.
    ///
    /// Its record's time is left out: it moves where another file is put in this one's place on the disk,
    /// which changes no byte of the one that is held.
    #[must_use]
    pub fn reads_the_same_as(&self, then: &Self) -> bool {
        match (self, then) {
            (Self::Held, Self::Held) => true,
            (
                Self::OnDisk {
                    length, modified, ..
                },
                Self::OnDisk {
                    length: before,
                    modified: at,
                    ..
                },
            ) => length == before && modified == at,
            (Self::Held, Self::OnDisk { .. }) | (Self::OnDisk { .. }, Self::Held) => false,
        }
    }

    /// The stamp of `bytes` now; `None` where the file system does not say.
    #[must_use]
    pub fn of(bytes: &FileBytes) -> Option<Self> {
        match bytes.metadata().ok()? {
            Some(metadata) => Self::of_metadata(&metadata),
            None => Some(Self::Held),
        }
    }

    /// The stamp of the file whose record `metadata` is; `None` where the file system does not say.
    #[must_use]
    pub fn of_metadata(metadata: &std::fs::Metadata) -> Option<Self> {
        Some(Self::OnDisk {
            length: metadata.len(),
            modified: metadata.modified().ok()?,
            #[cfg(unix)]
            number: {
                use std::os::unix::fs::MetadataExt as _;
                (metadata.dev(), metadata.ino())
            },
            #[cfg(unix)]
            recorded: {
                use std::os::unix::fs::MetadataExt as _;
                (metadata.ctime(), metadata.ctime_nsec())
            },
        })
    }
}
