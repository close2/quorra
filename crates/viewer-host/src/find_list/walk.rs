//! The pages read and searched for the list, on a thread of its own (ADR 11480).
//!
//! The thread lives as long as somebody looks for something. **It keeps the pages it has read**, so that
//! another letter typed, or another switch pressed, searches words it holds and reads no page again: a
//! document of a thousand pages takes seconds to read and milliseconds to search.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_model::progress::Speculation;
use viewer_core::{Matching, PageWords, Unsearched, WordsReader};

/// The most bytes of words the thread keeps. A page past that is read again at each new word.
const MOST_KEPT: usize = 32 << 20;

/// How long pages are gathered before they are handed over: a window looks less often than this.
const GATHERED: Duration = Duration::from_millis(40);

/// How many handfuls wait for the window at most; past that the thread waits for it.
const WAITING: usize = 4;

/// What is looked for, and in what.
#[derive(Debug, Clone)]
pub(super) struct Ask {
    pub words: String,
    pub matching: Matching,
    pub reader: Arc<WordsReader>,
    /// The page in view, which is searched first.
    pub near: usize,
}

/// Where the finds of a page are in its words.
type Places = Vec<(usize, usize)>;

/// A page searched.
#[derive(Debug)]
pub(super) struct Searched {
    pub page: usize,
    /// The places, and the words they stand in, where there are any.
    pub found: Option<(Arc<PageWords>, Places)>,
    pub unsearched: Option<Unsearched>,
}

/// What the thread hands over.
#[derive(Debug)]
pub(super) struct Handful {
    /// The number of the ask it answers.
    ask: u64,
    pub pages: Vec<Searched>,
    /// Whether every page is searched.
    pub done: bool,
}

/// The thread. Dropped, it is told to stop, and ends at the page it is at.
#[derive(Debug)]
pub(super) struct Walk {
    asks: Sender<Ask>,
    arrivals: Receiver<Handful>,
    /// How many asks were made: the thread leaves off an older one.
    asked: Arc<AtomicU64>,
    /// What stops the reader now in use.
    stop: Arc<Mutex<Speculation>>,
}

impl Walk {
    /// Begins with `ask`.
    ///
    /// # Errors
    ///
    /// Where the operating system refuses a thread.
    pub(super) fn begin(ask: Ask) -> std::io::Result<Self> {
        let (asks, asked_for) = channel();
        let (sends, arrivals) = sync_channel(WAITING);
        let asked = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(Mutex::new(ask.reader.stop()));
        let last = Arc::clone(&asked);
        std::thread::Builder::new()
            .name("finds".to_owned())
            .spawn(move || walk(&asked_for, &sends, &last))?;
        let walk = Self {
            asks,
            arrivals,
            asked,
            stop,
        };
        walk.ask(ask);
        Ok(walk)
    }

    /// Something else is looked for, or in something else.
    pub(super) fn ask(&self, ask: Ask) {
        *self.stop.lock().unwrap_or_else(PoisonError::into_inner) = ask.reader.stop();
        // Counted before it is sent, so that the thread never takes the new one for an old one.
        self.asked.fetch_add(1, Ordering::Relaxed);
        // A thread that has ended is noticed where its answers are fetched.
        drop(self.asks.send(ask));
    }

    /// One handful of the newest ask, or whether there is none yet or never another.
    pub(super) fn arrived(&self) -> Result<Handful, TryRecvError> {
        loop {
            let handful = self.arrivals.try_recv()?;
            if handful.ask == self.asked.load(Ordering::Relaxed) {
                return Ok(handful);
            }
        }
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        self.stop
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .cancel();
    }
}

/// The pages kept, and how much they weigh.
#[derive(Debug, Default)]
struct Kept {
    pages: BTreeMap<usize, Arc<PageWords>>,
    weight: usize,
    reader: Option<Arc<WordsReader>>,
}

impl Kept {
    /// The pages an edit moved, or all of them where it moved everything, are forgotten.
    fn read_with(&mut self, reader: &Arc<WordsReader>) {
        if let Some(earlier) = self.reader.replace(Arc::clone(reader))
            && !Arc::ptr_eq(&earlier, reader)
        {
            self.pages
                .retain(|_, page| !reader.has_moved(&earlier, page));
            self.weight = self
                .pages
                .values()
                .map(|page| page.weight())
                .fold(0, usize::saturating_add);
        }
    }

    /// Page `page`, kept or read now.
    fn page(&mut self, page: usize, reader: &WordsReader) -> Option<Arc<PageWords>> {
        if let Some(held) = self.pages.get(&page) {
            return Some(Arc::clone(held));
        }
        let read = Arc::new(reader.read(page)?);
        let weight = self.weight.saturating_add(read.weight());
        if weight <= MOST_KEPT {
            self.weight = weight;
            self.pages.insert(page, Arc::clone(&read));
        }
        Some(read)
    }
}

/// Answers asks until there is nobody to answer.
fn walk(asks: &Receiver<Ask>, sends: &SyncSender<Handful>, last: &AtomicU64) {
    let mut kept = Kept::default();
    let mut number = 0_u64;
    while let Ok(ask) = asks.recv() {
        number = number.saturating_add(1);
        kept.read_with(&ask.reader);
        if !search(&ask, number, &mut kept, sends, last) {
            return;
        }
    }
}

/// Searches every page for one ask, the one in view first and then from the first on, until a newer ask
/// is there. Whether there is somebody to answer yet.
fn search(
    ask: &Ask,
    number: u64,
    kept: &mut Kept,
    sends: &SyncSender<Handful>,
    last: &AtomicU64,
) -> bool {
    let count = ask.reader.page_count();
    let near = ask.near.min(count.saturating_sub(1));
    let order = (near < count)
        .then_some(near)
        .into_iter()
        .chain((0..count).filter(|&page| page != near));
    let mut gathered = Vec::new();
    let mut since = Instant::now();
    for page in order {
        if last.load(Ordering::Relaxed) != number {
            return true;
        }
        let read = kept.page(page, &ask.reader);
        if ask.reader.stop().is_cancelled() {
            return true;
        }
        gathered.push(match read {
            Some(words) => {
                let places = words.find(&ask.words, ask.matching);
                Searched {
                    page,
                    unsearched: words.unsearched(),
                    found: (!places.is_empty()).then_some((words, places)),
                }
            }
            // A page the document counts and does not have: it has no words either.
            None => Searched {
                page,
                found: None,
                unsearched: None,
            },
        });
        // The first page is shown at once.
        if gathered.len() == 1 && page == near || since.elapsed() >= GATHERED {
            let pages = std::mem::take(&mut gathered);
            let handful = Handful {
                ask: number,
                pages,
                done: false,
            };
            if sends.send(handful).is_err() {
                return false;
            }
            since = Instant::now();
        }
    }
    sends
        .send(Handful {
            ask: number,
            pages: gathered,
            done: true,
        })
        .is_ok()
}
