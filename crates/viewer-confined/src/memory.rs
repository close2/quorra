//! What a host remembers from one confined worker to the one that replaces it: which pages ended a
//! worker, and what the person did that no frame has shown them yet.
//!
//! **A page nobody has gone to may cost one worker, and not one after every restart** (review 3367's
//! C05, ADR 10406). The worker reads the page a person comes to next while they look at this one. A
//! page whose reading ends the worker would otherwise be read ahead again by the next one as soon as
//! its first frame was up, and since that frame also gives the budget of restarts back
//! ([`crate::Resuming::showing`]), the page before it would never answer again.
//!
//! **The worker says what it is reading, because only it knows** ([`crate::notice`]): it begins a
//! read ahead by itself while a view scrolls, and a scroll or a turn may come to that page. What it
//! says decides only which pages are not read ahead and which gestures are made again, so a worker a
//! document has subverted gains nothing by lying here.
//!
//! **What the person did is made again only where they did not cause the death.** A scroll or a zoom
//! that met a worker ended by a read ahead went with it for no fault of its own, and is made again
//! after the view is put back. One the page was being read *for* may be what ended the worker, and is
//! not (ADR 0734's rule).

use std::sync::{Arc, Mutex, PoisonError};

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Command, PageTarget, RotateView, Viewing, Zoom};

use crate::notice::Reads;

/// The most pages remembered as being read for the screen at once: what an arrangement shows at most.
const MOST_PAGES: usize = 8;

/// The most gestures remembered since the last frame. Past it none is: a host that shows that many
/// without asking where the reader is goes back to the last view it was told, as after any death.
const MOST_GESTURES: usize = 64;

/// A command that moves the view and changes nothing else, kept so that it can be made again.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Gesture {
    Scroll { dx: f32, dy: f32 },
    Zoom { zoom: Zoom, at: Option<(f32, f32)> },
    GoTo(PageTarget),
    Layout(PageLayout),
    RotateView(RotateView),
    View(Viewing),
}

impl Gesture {
    /// The gesture `command` is, where it is one.
    fn of(command: &Command) -> Option<Self> {
        match command {
            Command::Scroll { dx, dy } => Some(Self::Scroll { dx: *dx, dy: *dy }),
            Command::Zoom { zoom, at } => Some(Self::Zoom {
                zoom: *zoom,
                at: *at,
            }),
            Command::GoTo(target) => Some(Self::GoTo(*target)),
            Command::Layout(layout) => Some(Self::Layout(*layout)),
            Command::RotateView(asked) => Some(Self::RotateView(*asked)),
            Command::View(view) => Some(Self::View(*view)),
            _ => None,
        }
    }

    /// The command it was.
    const fn command(self) -> Command {
        match self {
            Self::Scroll { dx, dy } => Command::Scroll { dx, dy },
            Self::Zoom { zoom, at } => Command::Zoom { zoom, at },
            Self::GoTo(target) => Command::GoTo(target),
            Self::Layout(layout) => Command::Layout(layout),
            Self::RotateView(asked) => Command::RotateView(asked),
            Self::View(view) => Command::View(view),
        }
    }
}

/// What one document's workers are remembered by.
#[derive(Debug, Default)]
struct Remembered {
    /// The page the worker reads ahead.
    ahead: Option<usize>,
    /// The pages it reads because the view has come to them, until it has answered.
    here: Vec<usize>,
    /// The pages the view has gone on from while their thread runs: no answer says that it has ended.
    left: Vec<usize>,
    /// The pages whose reading ended a worker.
    ended_one: Vec<usize>,
    /// What the person did since the last frame, in order.
    gestures: Vec<Gesture>,
    /// Whether [`Self::gestures`] ran past [`MOST_GESTURES`] since the last frame.
    too_many: bool,
    /// What is to be made again in the next worker.
    again: Vec<Gesture>,
}

/// A handle on what a host remembers of one document's workers, for [`crate::Confined::remember_in`].
///
/// [`crate::Resuming`] makes it and each worker's [`crate::Confined`] is given it. Cloned, it is the
/// same memory: the two are held on two threads in turn.
#[derive(Debug, Clone, Default)]
pub struct Memory(Arc<Mutex<Remembered>>);

impl Memory {
    /// The memory, whole whatever a thread that held it did: each change below is one assignment or
    /// one push.
    fn with<T>(&self, act: impl FnOnce(&mut Remembered) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The worker said what it reads.
    pub(crate) fn reads(&self, reads: Reads) {
        self.with(|memory| match reads {
            Reads::Ahead(page) => memory.ahead = Some(page),
            Reads::Here(page) => {
                if memory.ahead == Some(page) {
                    memory.ahead = None;
                }
                // The oldest goes first: it is of a page the view has left while the worker read on.
                if !memory.here.contains(&page) {
                    if memory.here.len() >= MOST_PAGES {
                        memory.here.remove(0);
                    }
                    memory.here.push(page);
                }
            }
            Reads::NothingAhead => memory.ahead = None,
            Reads::Left => memory.left = std::mem::take(&mut memory.here),
            Reads::NothingLeft => memory.left.clear(),
        });
    }

    /// The worker answered, so what it read for that answer is read.
    pub(crate) fn answered(&self) {
        self.with(|memory| memory.here.clear());
    }

    /// `command` is about to be sent.
    pub(crate) fn sending(&self, command: &Command) {
        let Some(gesture) = Gesture::of(command) else {
            return;
        };
        self.with(|memory| {
            // A view states all the others do.
            if matches!(gesture, Gesture::View(_)) {
                memory.gestures.clear();
                memory.too_many = false;
            }
            if memory.too_many || memory.gestures.len() >= MOST_GESTURES {
                memory.gestures.clear();
                memory.too_many = true;
            } else {
                memory.gestures.push(gesture);
            }
        });
    }

    /// Another document was opened in the same worker: page numbers are this one's now.
    pub(crate) fn another_document(&self) {
        self.with(|memory| *memory = Remembered::default());
    }

    /// The pages no worker is to read ahead.
    pub(crate) fn not_ahead(&self) -> Vec<usize> {
        self.with(|memory| memory.ended_one.clone())
    }

    /// A frame showed the person what they did.
    pub(crate) fn shown(&self) {
        self.with(|memory| {
            memory.gestures.clear();
            memory.too_many = false;
        });
    }

    /// The worker died: the pages it was reading are not read ahead again, and what the person did
    /// since the last frame is owed to the next worker where none of it was what a page was read for.
    pub(crate) fn died(&self) {
        self.with(|memory| {
            let gestures = std::mem::take(&mut memory.gestures);
            memory.too_many = false;
            let ahead = memory.ahead.take();
            let here = std::mem::take(&mut memory.here);
            let left = std::mem::take(&mut memory.left);
            memory.again = if ahead.is_some() && here.is_empty() && left.is_empty() {
                gestures
            } else {
                Vec::new()
            };
            for page in here.into_iter().chain(left).chain(ahead) {
                if !memory.ended_one.contains(&page) {
                    memory.ended_one.push(page);
                }
            }
        });
    }

    /// What the person did that went with the last worker, once, in order.
    pub(crate) fn again(&self) -> Vec<Command> {
        let again = self.with(|memory| std::mem::take(&mut memory.again));
        again.into_iter().map(Gesture::command).collect()
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, PageTarget, Zoom};

    use super::{MOST_GESTURES, MOST_PAGES, Memory};
    use crate::notice::Reads;

    fn scroll(dy: f32) -> Command {
        Command::Scroll { dx: 0.0, dy }
    }

    /// The commands made again, as they print: a [`Command`] compares with nothing.
    fn again(memory: &Memory) -> Vec<String> {
        said(&memory.again())
    }

    fn said(commands: &[Command]) -> Vec<String> {
        commands
            .iter()
            .map(|command| format!("{command:?}"))
            .collect()
    }

    /// A page being read ahead when its worker died is remembered, and everything the person did
    /// since the last frame is made again, once.
    #[test]
    fn a_page_read_ahead_that_ended_the_worker_costs_the_person_nothing() {
        let memory = Memory::default();
        memory.sending(&scroll(10.0));
        memory.shown();
        memory.reads(Reads::Ahead(1));
        let did = [
            scroll(40.0),
            Command::Zoom {
                zoom: Zoom::In,
                at: Some((3.0, 4.0)),
            },
        ];
        for command in &did {
            memory.sending(command);
        }
        memory.sending(&Command::Copy);
        memory.died();
        assert_eq!(memory.not_ahead(), [1]);
        assert_eq!(again(&memory), said(&did));
        assert_eq!(again(&memory), [""; 0], "once");
    }

    /// A page the view had come to is remembered too, whether or not it was being read ahead, and
    /// the command it was read for is not made again.
    #[test]
    fn a_page_gone_to_that_ended_the_worker_is_not_gone_to_again() {
        for ahead in [true, false] {
            let memory = Memory::default();
            if ahead {
                memory.reads(Reads::Ahead(1));
            }
            memory.sending(&Command::GoTo(PageTarget::Next));
            memory.reads(Reads::Here(1));
            memory.died();
            assert_eq!(memory.not_ahead(), [1]);
            assert_eq!(again(&memory), [""; 0]);
        }
    }

    /// A page that was read, ahead or here, is no reason for a later death, and a death with nothing
    /// being read is made good as it always was: by the view alone.
    #[test]
    fn a_page_that_was_read_is_not_remembered() {
        let memory = Memory::default();
        memory.reads(Reads::Ahead(1));
        memory.reads(Reads::NothingAhead);
        memory.reads(Reads::Here(2));
        memory.answered();
        memory.sending(&scroll(10.0));
        memory.died();
        assert_eq!(memory.not_ahead(), [0_usize; 0]);
        assert_eq!(again(&memory), [""; 0]);
    }

    /// A page the view has gone on from is what a death is of until its thread has ended, whatever the
    /// worker answered meanwhile (review 3453's C08); the page gone on to is not the only one.
    #[test]
    fn a_page_left_is_blamed_until_its_thread_has_ended() {
        let memory = Memory::default();
        memory.reads(Reads::Here(1));
        memory.reads(Reads::Left);
        memory.answered();
        memory.reads(Reads::Here(2));
        memory.died();
        assert_eq!(memory.not_ahead(), [2, 1]);

        let memory = Memory::default();
        memory.reads(Reads::Here(1));
        memory.reads(Reads::Left);
        memory.reads(Reads::NothingLeft);
        memory.answered();
        memory.died();
        assert_eq!(memory.not_ahead(), [0_usize; 0]);
    }

    /// Another document's pages are other pages.
    #[test]
    fn another_document_is_remembered_by_nothing() {
        let memory = Memory::default();
        memory.reads(Reads::Ahead(1));
        memory.died();
        memory.another_document();
        assert_eq!(memory.not_ahead(), [0_usize; 0]);
    }

    /// What a worker says and what a host never shows are both bounded.
    #[test]
    fn what_is_remembered_is_bounded() {
        let memory = Memory::default();
        for page in 0..1_000 {
            memory.reads(Reads::Here(page));
        }
        memory.died();
        let last: Vec<usize> = (1_000 - MOST_PAGES..1_000).collect();
        assert_eq!(memory.not_ahead(), last, "the pages read last");

        memory.reads(Reads::Ahead(1_000));
        for _ in 0..=MOST_GESTURES {
            memory.sending(&scroll(1.0));
        }
        memory.sending(&scroll(1.0));
        memory.died();
        assert_eq!(
            again(&memory),
            [""; 0],
            "part of a run of scrolls is no place"
        );
    }
}
