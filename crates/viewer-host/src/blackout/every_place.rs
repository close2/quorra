//! Every place a word stands at, looked for on a thread of its own (ADR 11412).
//!
//! Nothing is marked while it looks: the number is said first, and a person who sees that a short word
//! stands in four thousand places has marked none of them yet.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::Duration;

use pdf_model::progress::Speculation;
use viewer_core::{MOST_PLACES_AT_ONCE, Matching, Place, WordsReader};

/// How long a window waits before it looks at the search again.
pub const LOOK: Duration = Duration::from_millis(100);

/// How many pages read wait for the window at most.
const WAITING: usize = 64;

/// What a search found.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// The word.
    pub word: String,
    /// How strictly it was read, as the switches of the find bar stood when the search began.
    pub matching: Matching,
    /// Where it stands, in the pages' order.
    pub places: Vec<Place>,
    /// On how many pages.
    pub pages: usize,
    /// Whether there are more than can be marked at once; the search ended there.
    pub too_many: bool,
    /// The document's [`viewer_core::Viewer::past_count`] as the search began.
    pub(super) past: u64,
}

/// What a look at the search came to.
#[derive(Debug)]
pub(super) enum Came {
    /// It goes on.
    Nothing,
    /// It is through.
    Found(Found),
    /// Its thread ended before the last page.
    Died,
}

/// A thread that looks through the document's pages. Dropped, it is told to stop.
#[derive(Debug)]
pub(super) struct Search {
    found: Found,
    /// How many pages there are, and how many are read.
    pages: usize,
    read: usize,
    arrivals: Receiver<Vec<Place>>,
    stop: Speculation,
}

impl Search {
    /// Looks for `word` as `matching` reads it, with `reader`, in the document as [`Found::past`] has it.
    ///
    /// # Errors
    ///
    /// Where the operating system refuses a thread.
    pub(super) fn begin(
        reader: WordsReader,
        word: &str,
        matching: Matching,
        past: u64,
    ) -> std::io::Result<Self> {
        let (pages, stop) = (reader.page_count(), reader.stop());
        let (sends, arrivals) = sync_channel(WAITING);
        let needle = word.to_owned();
        std::thread::Builder::new()
            .name("every place".to_owned())
            .spawn(move || read(&reader, &needle, matching, &sends))?;
        Ok(Self {
            found: Found {
                word: word.to_owned(),
                matching,
                places: Vec::new(),
                pages: 0,
                too_many: false,
                past,
            },
            pages,
            read: 0,
            arrivals,
            stop,
        })
    }

    /// How many pages are looked through.
    pub(super) const fn pages(&self) -> usize {
        self.pages
    }

    /// Takes in what was read since.
    pub(super) fn look(&mut self) -> Came {
        loop {
            if self.read >= self.pages || self.found.too_many {
                self.stop.cancel();
                return Came::Found(Found {
                    word: std::mem::take(&mut self.found.word),
                    places: std::mem::take(&mut self.found.places),
                    ..self.found
                });
            }
            match self.arrivals.try_recv() {
                Ok(places) => {
                    self.read = self.read.saturating_add(1);
                    self.found.pages = self
                        .found
                        .pages
                        .saturating_add(usize::from(!places.is_empty()));
                    self.found.places.extend(places);
                    self.found.too_many = self.found.places.len() > MOST_PLACES_AT_ONCE;
                }
                Err(TryRecvError::Empty) => return Came::Nothing,
                Err(TryRecvError::Disconnected) => return Came::Died,
            }
        }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

/// Reads every page, until the reader is stopped or nobody listens any more. A page the document counts
/// and does not have has no places.
fn read(reader: &WordsReader, needle: &str, matching: Matching, sends: &SyncSender<Vec<Place>>) {
    for page in 0..reader.page_count() {
        let places = reader.places(page, needle, matching);
        if reader.stop().is_cancelled() || sends.send(places.unwrap_or_default()).is_err() {
            return;
        }
    }
}
