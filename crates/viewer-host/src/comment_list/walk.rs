//! The pages read for the list, on a thread of its own, the page in view first (ADR 11378).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

use pdf_model::progress::Speculation;
use viewer_core::{CommentsOfPage, CommentsReader};

use super::entry::Entry;

/// How many pages read wait for the window at most: past that the thread waits for it, so that a
/// document of thousands of pages is not held twice.
const WAITING: usize = 64;

/// A page read: its comments as the list shows them, and what tells later whether it has moved.
#[derive(Debug)]
pub(super) struct Read {
    pub page: usize,
    pub entries: Vec<Arc<Entry>>,
    pub more: usize,
    pub of: CommentsOfPage,
}

/// A thread at the pages not read yet. Dropped, it is told to stop, and ends at the page it is at.
#[derive(Debug)]
pub(super) struct Walk {
    near: Arc<AtomicUsize>,
    stop: Speculation,
    arrivals: Receiver<Read>,
}

/// The page of `unread` to read next: the nearest from `near` on, else the nearest before it.
pub(super) fn next(unread: &BTreeSet<usize>, near: usize) -> Option<usize> {
    unread
        .range(near..)
        .next()
        .or_else(|| unread.range(..near).next_back())
        .copied()
}

impl Walk {
    /// Reads `unread` with `reader`, beginning at `near`.
    ///
    /// # Errors
    ///
    /// Where the operating system refuses a thread.
    pub(super) fn over(
        reader: Arc<CommentsReader>,
        unread: BTreeSet<usize>,
        near: usize,
    ) -> std::io::Result<Self> {
        let near = Arc::new(AtomicUsize::new(near));
        let stop = reader.stop();
        let (sends, arrivals) = sync_channel(WAITING);
        let about = Arc::clone(&near);
        std::thread::Builder::new()
            .name("comments".to_owned())
            .spawn(move || walk(&reader, unread, &about, &sends))?;
        Ok(Self {
            near,
            stop,
            arrivals,
        })
    }

    /// The page in view, whose neighbours are read next.
    pub(super) fn nearer(&self, page: usize) {
        self.near.store(page, Ordering::Relaxed);
    }

    /// One page read since the last look, or whether there is none yet or never another.
    pub(super) fn arrived(&self) -> Result<Read, TryRecvError> {
        self.arrivals.try_recv()
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

/// Reads until nothing is left, the reader is stopped or the list has gone.
fn walk(
    reader: &CommentsReader,
    mut unread: BTreeSet<usize>,
    near: &AtomicUsize,
    sends: &SyncSender<Read>,
) {
    while let Some(page) = next(&unread, near.load(Ordering::Relaxed)) {
        unread.remove(&page);
        let Some(mut of) = reader.read(page) else {
            if reader.stop().is_cancelled() {
                return;
            }
            // A page the document counts and does not have: it has no comments either.
            continue;
        };
        let entries = std::mem::take(&mut of.comments)
            .iter()
            .map(|comment| Arc::new(Entry::of(page, comment)))
            .collect();
        let read = Read {
            page,
            entries,
            more: of.more,
            of,
        };
        if sends.send(read).is_err() {
            return;
        }
    }
}
