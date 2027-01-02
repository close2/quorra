//! *Empty Pages* and *Pages of the Same Size*: what has to be read of every page before it can be chosen.
//!
//! Read on a thread of its own ([`PagesReader`]), while the window goes on. The pages are chosen together at the
//! end: a choice that grows under a person's hands is one they cannot use.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::Duration;

use pdf_model::progress::Speculation;
use pdf_render::Size;
use viewer_core::{DocumentId, PagesReader};

/// How often a window looks whether the pages are found.
const LOOK: Duration = Duration::from_millis(100);

/// How much two pages of one size may differ, in the units of their own space: a third of a millimetre, which
/// is what programs make of one size of paper in inches, in millimetres and in whole points.
const SAME: f32 = 1.0;

/// What a page is looked at for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookFor {
    /// That nothing is drawn on it: no letter, no line, no picture and no annotation. A scan of an empty sheet
    /// is a picture, and is not one of these.
    Empty,
    /// That it is as wide and as high as this one, as a person sees them.
    TheSizeOf(usize),
}

/// Pages being looked at. Dropped, it stops.
#[derive(Debug)]
pub struct Looking {
    /// Of which document.
    document: DocumentId,
    what: LookFor,
    count: usize,
    done: Arc<AtomicUsize>,
    stop: Speculation,
    arrives: Receiver<BTreeSet<usize>>,
}

/// The pages that were looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Of which document.
    pub document: DocumentId,
    /// What they were looked at for.
    pub what: LookFor,
    /// How many pages the document had then.
    pub count: usize,
    /// They themselves.
    pub pages: BTreeSet<usize>,
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Looking {
    /// Begins to look for `what` among the pages `reader` reads of `document`.
    ///
    /// # Errors
    ///
    /// That the system gives no thread.
    pub fn begin(
        reader: PagesReader,
        document: DocumentId,
        what: LookFor,
    ) -> Result<Self, std::io::Error> {
        let (sends, arrives) = sync_channel(1);
        let (stop, count) = (reader.stop(), reader.page_count());
        let done = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&done);
        std::thread::Builder::new()
            .name("choose pages".to_owned())
            .spawn(move || {
                if let Some(pages) = look(&reader, what, &counts) {
                    // A window that has gone meanwhile hears nothing, and there is nobody to tell.
                    let _ = sends.send(pages);
                }
            })?;
        Ok(Self {
            document,
            what,
            count,
            done,
            stop,
            arrives,
        })
    }

    /// When a window looks again.
    #[must_use]
    pub const fn interval() -> Duration {
        LOOK
    }

    /// What was found, once every page was looked at.
    ///
    /// # Errors
    ///
    /// That they never will be.
    #[expect(
        clippy::result_unit_err,
        reason = "there is nothing to say of it but that"
    )]
    pub fn found(&self) -> Result<Option<Found>, ()> {
        match self.arrives.try_recv() {
            Ok(pages) => Ok(Some(Found {
                document: self.document,
                what: self.what,
                count: self.count,
                pages,
            })),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }

    /// How far it has come, in words.
    #[must_use]
    pub fn says(&self) -> String {
        format!(
            "Looking at the pages: {} of {}",
            self.done.load(Ordering::Relaxed),
            self.count
        )
    }
}

impl Found {
    /// What is said where there is none, and nothing where the choice itself shows them.
    #[must_use]
    pub fn says(&self) -> Option<&'static str> {
        (self.what == LookFor::Empty && self.pages.is_empty())
            .then_some("No page of this document is empty.")
    }
}

/// The pages that are `what`, or nothing where nobody waits any more.
fn look(reader: &PagesReader, what: LookFor, done: &AtomicUsize) -> Option<BTreeSet<usize>> {
    let stop = reader.stop();
    let wanted = match what {
        LookFor::Empty => None,
        LookFor::TheSizeOf(page) => Some(reader.size(page)?),
    };
    let mut found = BTreeSet::new();
    for page in 0..reader.page_count() {
        let is_one = match wanted {
            Some(size) => reader.size(page).is_some_and(|one| same(one, size)),
            None => reader
                .read(page)
                .is_some_and(|read| read.list.commands().is_empty()),
        };
        if stop.is_cancelled() {
            return None;
        }
        if is_one {
            found.insert(page);
        }
        done.store(page.saturating_add(1), Ordering::Relaxed);
    }
    Some(found)
}

fn same(one: Size, other: Size) -> bool {
    (one.width - other.width).abs() <= SAME && (one.height - other.height).abs() <= SAME
}
