//! The window's half: a comparison under way, on a thread that asks a worker one page after another.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use confined_transport::{Canceller, Host};
use pdf_difference::{Report, Seen, Survey};
use pdf_syntax::{FileBytes, Secret};

use crate::asking::{Handed, Lost, Worker, refused};
use crate::wire::{self, Opening};

/// What a comparison may take. The worker ends each answer itself long before the first of these; they
/// are for one that does not.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    /// The processor time of one answer, after which the worker is ended.
    pub an_answer: Duration,
    /// How long the whole comparison may go on. What was not looked at by then is not looked at.
    pub all: Duration,
    /// How many workers may be lost before no other is started.
    pub losses: usize,
}

impl Default for Bounds {
    /// A minute of processor time for an answer, three times what the worker allows itself; twenty
    /// minutes for the document, which is a second for each page of a long book; and two workers lost.
    fn default() -> Self {
        Self {
            an_answer: Duration::from_mins(1),
            all: Duration::from_mins(20),
            losses: 2,
        }
    }
}

/// What to compare.
#[derive(Debug)]
pub struct Asked {
    /// The file, as it was opened or saved.
    pub bytes: FileBytes,
    /// The password it opened with, where it needed one.
    pub password: Option<Secret>,
    /// What it may take.
    pub bounds: Bounds,
    /// The worker program where it is not to be looked for beside this one.
    pub program: Option<PathBuf>,
}

impl Asked {
    /// The file `bytes`, which opens with `password`, compared under the usual bounds.
    #[must_use]
    pub fn of(bytes: FileBytes, password: Option<Secret>) -> Self {
        Self {
            bytes,
            password,
            bounds: Bounds::default(),
            program: None,
        }
    }
}

/// What the thread has to say.
enum Heard {
    Surveyed(Survey),
    Seen(usize, Seen),
    GivenUp(usize),
    /// The last word, with why where it was not the end of the work.
    Ended(Option<String>),
}

/// A comparison under way, or over. Dropping it ends it.
#[derive(Debug)]
pub struct Comparison {
    heard: Receiver<Heard>,
    in_view: Arc<Mutex<Vec<usize>>>,
    canceller: Canceller,
    report: Report,
    why: Option<String>,
}

impl std::fmt::Debug for Heard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Surveyed(_) => f.write_str("Surveyed"),
            Self::Seen(page, _) => f.debug_tuple("Seen").field(page).finish(),
            Self::GivenUp(page) => f.debug_tuple("GivenUp").field(page).finish(),
            Self::Ended(why) => f.debug_tuple("Ended").field(why).finish(),
        }
    }
}

impl Comparison {
    /// Starts comparing. Nothing is waited for: a worker that is not there is found out on the
    /// comparison's own thread, and [`Self::report`] says then that it cannot be said.
    ///
    /// `wake` is called whenever there is something new to [`Self::collect`].
    #[must_use]
    pub fn start(asked: Asked, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, heard) = channel();
        let in_view = Arc::new(Mutex::new(Vec::new()));
        let canceller = Canceller::new();
        let run = Run {
            asked,
            sender,
            wake,
            in_view: Arc::clone(&in_view),
            canceller: canceller.clone(),
        };
        let started = std::thread::Builder::new()
            .name("what-changed".to_owned())
            .spawn(move || run.go());
        let mut comparison = Self {
            heard,
            in_view,
            canceller,
            report: Report::default(),
            why: None,
        };
        if let Err(error) = started {
            comparison.report.ended();
            comparison.why = Some(format!("no thread could be had: {error}"));
        }
        comparison
    }

    /// Says which pages are in view, counted from nought, so that they are looked at before the rest.
    /// The page being looked at is finished first.
    pub fn in_view(&self, pages: impl IntoIterator<Item = usize>) {
        let mut in_view = self.in_view.lock().unwrap_or_else(PoisonError::into_inner);
        in_view.clear();
        in_view.extend(pages);
    }

    /// Takes in what has come; whether anything has.
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok(heard) = self.heard.try_recv() {
            any = true;
            match heard {
                Heard::Surveyed(survey) => self.report.surveyed(survey),
                Heard::Seen(page, seen) => self.report.seen(page, seen),
                Heard::GivenUp(page) => self.report.given_up(page),
                Heard::Ended(why) => {
                    self.report.ended();
                    self.why = why;
                }
            }
        }
        any
    }

    /// What is known so far.
    #[must_use]
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Why the comparison ended before its work did, for a log; a person is told by the report.
    #[must_use]
    pub fn why_ended(&self) -> Option<&str> {
        self.why.as_deref()
    }

    /// The worker's process, while there is one.
    #[must_use]
    pub fn process_id(&self) -> Option<u32> {
        self.canceller.process_id()
    }
}

impl Drop for Comparison {
    fn drop(&mut self) {
        self.canceller.cancel();
    }
}

/// The comparison's thread.
struct Run<W> {
    asked: Asked,
    sender: Sender<Heard>,
    wake: W,
    in_view: Arc<Mutex<Vec<usize>>>,
    canceller: Canceller,
}

impl<W: Fn()> Run<W> {
    fn go(self) {
        let why = self.compare().err();
        self.say(Heard::Ended(why));
    }

    fn say(&self, heard: Heard) {
        // A window that dropped the comparison has nobody to tell.
        if self.sender.send(heard).is_ok() {
            (self.wake)();
        }
    }

    fn compare(&self) -> Result<(), String> {
        let until = Instant::now().checked_add(self.asked.bounds.all);
        let mut losses = 0_usize;
        let mut lost = |why: Lost| match why {
            Lost::ForGood(why) => Err(why),
            Lost::Worker(why) => {
                losses = losses.saturating_add(1);
                if losses >= self.asked.bounds.losses || self.canceller.is_cancelled() {
                    Err(why)
                } else {
                    Ok(())
                }
            }
        };
        let mut left: Option<Vec<usize>> = None;
        let mut worker: Option<Host> = None;
        loop {
            let host = match worker.as_mut() {
                Some(host) => host,
                None => match self.open() {
                    Ok((host, survey)) => {
                        if left.is_none() {
                            left = Some(survey.to_look_at.clone());
                            self.say(Heard::Surveyed(survey));
                        }
                        worker.insert(host)
                    }
                    Err(why) => {
                        lost(why)?;
                        continue;
                    }
                },
            };
            let Some(page) = left.as_mut().and_then(|left| self.next(left)) else {
                return Ok(());
            };
            if until.is_some_and(|until| Instant::now() >= until) {
                return Err("the time for the whole document is over".to_owned());
            }
            match self.look(host, page) {
                Ok(seen) => self.say(Heard::Seen(page, seen)),
                Err(why) => {
                    worker = None;
                    self.say(Heard::GivenUp(page));
                    lost(why)?;
                }
            }
        }
    }

    /// Takes the next page to look at out of `left`: the first of those in view, or else the first.
    fn next(&self, left: &mut Vec<usize>) -> Option<usize> {
        let in_view = self.in_view.lock().unwrap_or_else(PoisonError::into_inner);
        let at = in_view
            .iter()
            .find_map(|page| left.iter().position(|left| left == page))
            .unwrap_or(0);
        (at < left.len()).then(|| left.remove(at))
    }

    /// Starts a worker and hands it the document.
    fn open(&self) -> Result<(Host, Survey), Lost> {
        let worker = self.worker();
        let mut host = worker.start()?;
        let (held, descriptor) = Handed::of(&self.asked.bytes);
        let payload = wire::encode_open(Opening {
            document: held.as_held(),
            password: self.asked.password.as_ref().map_or("", Secret::reveal),
        });
        drop(held);
        let answer = worker.exchange(&mut host, wire::FRAME_OPEN, &payload, descriptor)?;
        let survey = match answer {
            (wire::FRAME_SURVEY, bytes) => pdf_difference::wire::read_survey(&bytes)
                .map_err(|error| Lost::Worker(error.to_string()))?,
            (kind, bytes) => return Err(refused(kind, &bytes, Lost::ForGood)),
        };
        Ok((host, survey))
    }

    fn worker(&self) -> Worker<'_> {
        Worker {
            program: self.asked.program.as_deref(),
            an_answer: self.asked.bounds.an_answer,
            canceller: &self.canceller,
        }
    }

    fn look(&self, host: &mut Host, page: usize) -> Result<Seen, Lost> {
        let question = wire::encode_look(page);
        match self
            .worker()
            .exchange(host, wire::FRAME_LOOK, &question, None)?
        {
            (wire::FRAME_SEEN, bytes) => pdf_difference::wire::read_seen(&bytes)
                .map_err(|error| Lost::Worker(error.to_string())),
            (kind, bytes) => Err(refused(kind, &bytes, Lost::Worker)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Canceller, FileBytes, Run, channel};
    use std::sync::{Arc, Mutex};

    /// The pages in view first, in the order they are said, and then the rest from the front.
    #[test]
    fn the_pages_in_view_are_looked_at_first() {
        let (sender, _heard) = channel();
        let in_view = Arc::new(Mutex::new(vec![9, 7, 5]));
        let run = Run {
            asked: Asked::of(FileBytes::from(Vec::new()), None),
            sender,
            wake: || {},
            in_view: Arc::clone(&in_view),
            canceller: Canceller::new(),
        };
        let mut left = vec![1, 2, 5, 7, 8];
        assert_eq!(run.next(&mut left), Some(7));
        assert_eq!(run.next(&mut left), Some(5));
        assert_eq!(run.next(&mut left), Some(1));
        // Scrolled on: page nine of the document is in view now.
        in_view.lock().unwrap().splice(.., [8]);
        assert_eq!(run.next(&mut left), Some(8));
        assert_eq!(run.next(&mut left), Some(2));
        assert_eq!(run.next(&mut left), None);
    }
}
