//! The window's half for two documents: a file and the one made of it, held against each other page by page
//! as they look, and any page of both drawn for a person (ADRs 11054, 11693).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use confined_transport::{Canceller, Host};
use pdf_difference::{Beside, Drawn, Expected};
use pdf_syntax::{FileBytes, Secret};

use crate::Bounds;
use crate::asking::{Handed, Lost, Worker, refused};
use crate::wire::{self, Opening};

/// One of the two documents.
#[derive(Debug)]
pub struct One {
    /// Its bytes.
    pub bytes: FileBytes,
    /// The password it opens with, where it needs one.
    pub password: Option<Secret>,
}

impl One {
    /// How it crosses, where its bytes are `handed`.
    fn opening<'a>(&'a self, handed: &'a Handed<'_>) -> Opening<'a> {
        Opening {
            document: handed.as_held(),
            password: self.password.as_ref().map_or("", Secret::reveal),
        }
    }
}

/// What may look different, and on which pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Announced {
    /// On every page that is not named by itself.
    pub everywhere: Expected,
    /// On these, counted from nought.
    pub on: BTreeMap<usize, Expected>,
}

impl Announced {
    fn of(&self, page: usize) -> Expected {
        self.on.get(&page).copied().unwrap_or(self.everywhere)
    }
}

/// What to compare.
#[derive(Debug)]
pub struct AskedOfTwo {
    /// The document as it was.
    pub was: One,
    /// The one that was made of it.
    pub is: One,
    /// What was told of how they look, so that a page on which more is different is marked
    /// ([`Beside::unexpected`]).
    pub announced: Announced,
    /// What it may take. The time for all is that of the pages that are compared; a page somebody asks to
    /// see is drawn after it too.
    pub bounds: Bounds,
    /// The worker program where it is not to be looked for beside this one.
    pub program: Option<PathBuf>,
}

/// What came of one page.
#[derive(Debug, Clone, PartialEq)]
pub enum LookedAt {
    /// It was drawn twice, and this is different; nothing, where no place is named and it kept its size.
    Drawn(Beside),
    /// It could not be drawn, or not in time, and nothing is known of it.
    Not,
}

impl LookedAt {
    /// Whether the page is known to look different.
    #[must_use]
    pub fn is_different(&self) -> bool {
        matches!(self, Self::Drawn(beside)
            if !beside.places.is_empty() || !beside.unexpected.is_empty() || beside.reshaped)
    }
}

/// What the thread has to say.
enum Heard {
    Pages(usize, usize),
    LookedAt(usize, LookedAt),
    Drawn(usize, Option<Drawn>),
    /// Every page was compared, or why not.
    Compared(Option<String>),
}

/// Two documents under comparison, or compared. Dropping it ends the worker.
#[derive(Debug)]
pub struct Two {
    heard: Receiver<Heard>,
    wanted: Sender<usize>,
    canceller: Canceller,
    pages: Option<(usize, usize)>,
    found: BTreeMap<usize, LookedAt>,
    drawn: Option<(usize, Option<Arc<Drawn>>)>,
    over: bool,
    why: Option<String>,
    enough: Arc<AtomicBool>,
}

impl std::fmt::Debug for Heard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pages(was, is) => f.debug_tuple("Pages").field(was).field(is).finish(),
            Self::LookedAt(page, _) => f.debug_tuple("LookedAt").field(page).finish(),
            Self::Drawn(page, _) => f.debug_tuple("Drawn").field(page).finish(),
            Self::Compared(why) => f.debug_tuple("Compared").field(why).finish(),
        }
    }
}

impl Two {
    /// Starts comparing. Nothing is waited for, and `wake` is called whenever there is something new to
    /// [`Self::collect`].
    #[must_use]
    pub fn start(asked: AskedOfTwo, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, heard) = channel();
        let (wanted, wants) = channel();
        let canceller = Canceller::new();
        let enough = Arc::new(AtomicBool::new(false));
        let run = Run {
            enough: Arc::clone(&enough),
            asked,
            sender,
            wants,
            wake,
            canceller: canceller.clone(),
            losses: 0,
        };
        let started = std::thread::Builder::new()
            .name("two-documents".to_owned())
            .spawn(move || run.go());
        Self {
            heard,
            wanted,
            canceller,
            pages: None,
            found: BTreeMap::new(),
            drawn: None,
            over: started.is_err(),
            why: started
                .err()
                .map(|error| format!("no thread could be had: {error}")),
            enough,
        }
    }

    /// No further page is to be compared. What was found stays, and a page can still be drawn.
    pub fn enough(&self) {
        self.enough.store(true, Ordering::Relaxed);
    }

    /// Asks for the two drawings of `page`, counted from nought, before anything else is compared.
    pub fn draw(&self, page: usize) {
        // A thread that is gone has said why, and no drawing comes.
        let _ = self.wanted.send(page);
    }

    /// Takes in what has come; whether anything has.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok(heard) = self.heard.try_recv() {
            any = true;
            match heard {
                Heard::Pages(was, is) => self.pages = Some((was, is)),
                Heard::LookedAt(page, looked_at) => {
                    self.found.insert(page, looked_at);
                }
                Heard::Drawn(page, drawn) => self.drawn = Some((page, drawn.map(Arc::new))),
                Heard::Compared(why) => {
                    self.over = true;
                    self.why = why;
                }
            }
        }
        any
    }

    /// How many pages the earlier document has and the later one, once they are opened.
    #[must_use]
    pub const fn pages(&self) -> Option<(usize, usize)> {
        self.pages
    }

    /// Every page that was looked at so far, by its place counted from nought.
    #[must_use]
    pub const fn found(&self) -> &BTreeMap<usize, LookedAt> {
        &self.found
    }

    /// The page that was drawn last for a person, with its two drawings or none where it cannot be drawn.
    #[must_use]
    pub fn drawn(&self) -> Option<(usize, Option<&Arc<Drawn>>)> {
        self.drawn
            .as_ref()
            .map(|(page, drawn)| (*page, drawn.as_ref()))
    }

    /// Whether no further page will be compared.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.over
    }

    /// Why it ended before every page was compared, for a log.
    #[must_use]
    pub fn why_ended(&self) -> Option<&str> {
        self.why.as_deref()
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}

/// A worker that holds both documents.
struct Holding {
    host: Host,
    /// How many pages they have.
    pages: (usize, usize),
}

/// The comparison's thread.
struct Run<W> {
    asked: AskedOfTwo,
    sender: Sender<Heard>,
    wants: Receiver<usize>,
    wake: W,
    canceller: Canceller,
    /// Whether nobody wants the rest compared.
    enough: Arc<AtomicBool>,
    /// How many workers were lost.
    losses: usize,
}

impl<W: Fn()> Run<W> {
    fn go(mut self) {
        let mut worker = None;
        let why = self.compare(&mut worker).err();
        self.say(Heard::Compared(why));
        // What a person wants to see is drawn for as long as somebody can ask for it.
        while let Ok(page) = self.wants.recv() {
            let page = self.wants.try_iter().last().unwrap_or(page);
            self.show(&mut worker, page);
        }
    }

    fn say(&self, heard: Heard) {
        // A window that dropped the comparison has nobody to tell.
        if self.sender.send(heard).is_ok() {
            (self.wake)();
        }
    }

    fn compare(&mut self, worker: &mut Option<Holding>) -> Result<(), String> {
        let until = Instant::now().checked_add(self.asked.bounds.all);
        let (was, is) = self.opened(worker)?.pages;
        self.say(Heard::Pages(was, is));
        for page in 0..was.min(is) {
            if let Some(wanted) = self.wants.try_iter().last() {
                self.show(worker, wanted);
            }
            if self.enough.load(Ordering::Relaxed) {
                return Err("it was stopped".to_owned());
            }
            if until.is_some_and(|until| Instant::now() >= until) {
                return Err("the time for the whole document is over".to_owned());
            }
            let question = wire::encode_beside(page, self.asked.announced.of(page));
            let found = self.ask(worker, wire::FRAME_BESIDE, &question, |kind, bytes| {
                if kind != wire::FRAME_FOUND {
                    return Err(refused(kind, bytes, Lost::Worker));
                }
                pdf_difference::wire::read_beside(bytes)
                    .map_err(|error| Lost::Worker(error.to_string()))
            });
            let (looked_at, why) = match found {
                Ok(beside) => (beside.map_or(LookedAt::Not, LookedAt::Drawn), Ok(())),
                Err(why) => (LookedAt::Not, self.lost(why)),
            };
            self.say(Heard::LookedAt(page, looked_at));
            why?;
        }
        Ok(())
    }

    /// Draws `page` of both for a person.
    fn show(&mut self, worker: &mut Option<Holding>, page: usize) {
        let question = wire::encode_look(page);
        let drawn = self.ask(worker, wire::FRAME_DRAW, &question, |kind, bytes| {
            if kind != wire::FRAME_DRAWN {
                return Err(refused(kind, bytes, Lost::Worker));
            }
            if bytes.is_empty() {
                return Ok(None);
            }
            pdf_difference::wire::read_drawn(bytes)
                .map(Some)
                .map_err(|error| Lost::Worker(error.to_string()))
        });
        let drawn = drawn.unwrap_or_else(|why| {
            // Whether another worker may be started is asked when the next one is needed.
            let _ = self.lost(why);
            None
        });
        self.say(Heard::Drawn(page, drawn));
    }

    /// One question, whose frame is of the kind `kind`. A worker whose answer is none is gone after it.
    fn ask<T>(
        &mut self,
        worker: &mut Option<Holding>,
        kind: u8,
        question: &[u8],
        read: impl FnOnce(u8, &[u8]) -> Result<T, Lost>,
    ) -> Result<T, Lost> {
        let host = &mut self.opened(worker).map_err(Lost::ForGood)?.host;
        let answer = self
            .worker()
            .exchange(host, kind, question, None)
            .and_then(|(kind, bytes)| read(kind, &bytes));
        if answer.is_err() {
            *worker = None;
        }
        answer
    }

    /// Counts a worker that is lost; why no other is to be started, where none is.
    fn lost(&mut self, why: Lost) -> Result<(), String> {
        match why {
            Lost::ForGood(why) => Err(why),
            Lost::Worker(why) => {
                self.losses = self.losses.saturating_add(1);
                if self.is_to_end() { Err(why) } else { Ok(()) }
            }
        }
    }

    fn is_to_end(&self) -> bool {
        self.losses >= self.asked.bounds.losses || self.canceller.is_cancelled()
    }

    /// A worker that holds both documents: the one there is, or a new one.
    fn opened<'a>(&mut self, worker: &'a mut Option<Holding>) -> Result<&'a mut Holding, String> {
        let holding = match worker.take() {
            Some(holding) => holding,
            None => loop {
                if self.is_to_end() {
                    return Err("no worker is left to ask".to_owned());
                }
                match self.open() {
                    Ok(holding) => break holding,
                    Err(why) => self.lost(why)?,
                }
            },
        };
        Ok(worker.insert(holding))
    }

    fn open(&self) -> Result<Holding, Lost> {
        let worker = self.worker();
        let mut host = worker.start()?;
        let (was, descriptor) = Handed::of(&self.asked.was.bytes);
        // One descriptor goes with a frame.
        let is = Handed::whole(&self.asked.is.bytes);
        let payload = wire::encode_two(self.asked.was.opening(&was), self.asked.is.opening(&is));
        let answer = worker.exchange(&mut host, wire::FRAME_OPEN_TWO, &payload, descriptor)?;
        match answer {
            (wire::FRAME_PAGES, bytes) => wire::decode_pages(&bytes)
                .map(|pages| Holding { host, pages })
                .ok_or_else(|| Lost::Worker("an answer that counts no pages".to_owned())),
            (kind, bytes) => Err(refused(kind, &bytes, Lost::ForGood)),
        }
    }

    fn worker(&self) -> Worker<'_> {
        Worker {
            program: self.asked.program.as_deref(),
            an_answer: self.asked.bounds.an_answer,
            canceller: &self.canceller,
        }
    }
}
