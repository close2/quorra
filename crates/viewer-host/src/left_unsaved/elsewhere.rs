//! Lists that wait for a document nobody has opened again: how long one stands, and who may take it
//! away (ADR 11364).
//!
//! **Nobody but a person takes one away.** What a list holds is somebody's work, and no program can
//! tell a document that is gone from one on a drive that is in a drawer. So a list stands for as long
//! as nobody says otherwise, and after a while the person is asked, once, and not again for as long:
//! after [`GONE`] where the document is missing from a folder that is there, and after [`AWAY`] in
//! every other case, a drive that is not plugged in among them.
//!
//! It is asked when this program first writes a list of its own in a sitting, on a thread, and never
//! at a launch.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::slot::Slot;
use super::{Shelf, file, slot};
use crate::kept_edits::List;

/// How long a list stands unasked whose document is missing from a folder that is there.
pub(super) const GONE: Duration = Duration::from_hours(30 * 24);

/// How long every other list stands unasked: its document is where it was and is not opened, or its
/// folder cannot be seen at all, or nothing says which document it is of.
pub(super) const AWAY: Duration = Duration::from_hours(365 * 24);

/// A list that has waited its time.
#[derive(Debug)]
pub(super) struct Waiting {
    /// The document, where the list says which.
    pub(super) document: Option<PathBuf>,
    /// Whether the document is missing from a folder that is there.
    pub(super) gone: bool,
    /// How many changes there are, where that can be read.
    pub(super) changes: Option<usize>,
    /// How long ago the last of them was made.
    pub(super) ago: Duration,
    /// The list.
    list: PathBuf,
}

impl Waiting {
    /// Takes the list away, unless a window has taken it up since it was offered.
    pub(super) fn throw_away(self) {
        if let Ok(Some(slot)) = slot::again(&self.list) {
            let _ = slot.empty();
        }
    }
}

/// The list that has waited longest past its time as of `now`, which from here on is not offered again
/// until as much time has passed once more. `None` where there is none.
pub(super) fn longest_waiting(lists: &Shelf, now: SystemTime) -> Option<Waiting> {
    let mut longest: Option<(Slot, Waiting)> = None;
    for slot in slot::everybodys(&lists.directory).ok()? {
        let Some(waiting) = waits(lists, &slot, now) else {
            continue;
        };
        if longest
            .as_ref()
            .is_none_or(|(_, longest)| longest.ago < waiting.ago)
        {
            longest = Some((slot, waiting));
        }
    }
    let (slot, waiting) = longest?;
    // Where that cannot be noted down it would be asked at every sitting, so it is not asked.
    slot.asked_about(now).ok()?;
    Some(waiting)
}

/// What there is to ask about the list in `slot`, where its time is up.
fn waits(lists: &Shelf, slot: &Slot, now: SystemTime) -> Option<Waiting> {
    let document = slot.document();
    let gone = document.as_deref().is_some_and(is_gone);
    // A clock that was set back since says that no time has passed.
    let since = |then: SystemTime| now.duration_since(then).unwrap_or_default();
    let waited = since(slot.written().ok()?);
    let stands = if gone { GONE } else { AWAY };
    let asked = slot.last_asked().map_or(waited, since);
    if waited.min(asked) < stands {
        return None;
    }
    let bytes = super::bytes_of(&slot.list)?;
    let read = file::read(&bytes).ok();
    Some(Waiting {
        document,
        gone,
        changes: read
            .and_then(|(_, list)| List::read(list, lists.codec))
            .map(|list| list.changes()),
        ago: read.map_or(waited, |(about, _)| since(about.at)),
        list: slot.list.clone(),
    })
}

/// Whether `document` is missing from a folder that is there. One in a folder that cannot be seen may be
/// on a drive or a machine that is away.
fn is_gone(document: &Path) -> bool {
    let missing = document
        .symlink_metadata()
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    missing && document.parent().is_some_and(Path::is_dir)
}
