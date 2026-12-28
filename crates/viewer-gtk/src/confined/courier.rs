//! The thread that holds the confined worker, so that GTK's thread never waits on a pipe.
//!
//! `viewer_confined::Confined` is a blocking exchange: a command goes down the pipe and the
//! answer is read back, and a page that takes the worker long to interpret holds the reading
//! thread for as long as it does. On GTK's thread that would be a window that cannot take the
//! very key that ends the wait, so the exchange is here and GTK's thread holds only the
//! [`Canceller`] — which kills the worker from outside without asking it anything (ADR 0241), and
//! makes the read this thread is blocked in return at once.
//!
//! **One batch in, one answer out**: the window hands over the commands a person's act produced,
//! and gets back what they did — the events, the frame and the view — as one value. The frame and
//! the view are asked after every batch rather than when the window wants them because a batch is
//! only ever sent when the window will want both, and two questions on this thread cost the window
//! nothing while two round trips from GTK's thread would each be a wait.
//!
//! **A page that is being read does not hold the next batch** (ADR 10620): a batch is answered with what
//! there is after [`Confined::read_on`]'s few milliseconds, and while the page is still being read this
//! thread takes the window's next batch before it asks for more of the page. When the page is there the
//! window is told so, with the questions of the last batch asked again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};

use viewer_confined::{Canceller, Confined, ConfinedError, Framed, Reply};
use viewer_core::{Command, Event, Query, Viewing};

use super::heard::Heard;
use super::printing::{self, PrintAsk, Printed};

/// What one batch of commands came to in the worker.
#[derive(Debug)]
pub(crate) struct Exchanged {
    /// The events the batch produced, in order.
    pub events: Vec<Event>,
    /// The pages the worker's viewer has on the screen after the batch, each with its payload.
    pub frames: Vec<Framed>,
    /// Where the reader is after the batch, as the worker's viewer answers it (ADR 0737), or
    /// `None` before a document is focused.
    pub view: Option<Viewing>,
    /// The answers the window reads until the next exchange (ADR 5069).
    pub heard: Heard,
    /// What a print job was answered with this exchange, where one was asked or granted (ADR
    /// 5261).
    pub printing: Option<Printed>,
    /// Whether a page of the screen is still being read, by the worker's word.
    pub reading: bool,
}

/// How often at most the worker is asked for a page it is still reading: [`Confined::read_on`]'s own
/// wait, kept on this side too, so that a worker which answers at once has neither thread run in a circle.
const PACE: std::time::Duration = std::time::Duration::from_millis(12);

/// Whether an answer about a page that was still being read ([`Told::Read`]) waits for the window.
///
/// **At most one does** (ADR 10620). A batch's answer is bounded by the window, which sends the next
/// batch once it has the last one's answer; these answer nobody, so without this a worker that a
/// document has taken over would fill this process with them, and keep the window taking them.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReadWaits(Arc<AtomicBool>);

impl ReadWaits {
    /// The window took the one that waited.
    pub(crate) fn taken(&self) {
        self.0.store(false, Ordering::Release);
    }

    /// Whether one waits.
    fn is_so(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// One is about to be told.
    fn told(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// What the window sends the courier: the reader's commands, and the find bar's needle and the
/// pointer's last point the answers are to be asked about.
///
/// The flags are independent questions, each asked with this exchange or not and none a state of
/// another: an enumeration of them would be their product, which nobody reads (`crate::host::Host`'s
/// argument).
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent questions asked with one exchange, none a state"
)]
pub(crate) struct Batch {
    pub commands: Vec<Command>,
    pub needle: String,
    /// Where the pointer last was over the pages, in device pixels of the viewport: the point
    /// `LinkAt`, `TextAt` and `FieldAt` are asked about after the commands (ADR 5101).
    pub pointer: Option<(f32, f32)>,
    /// The document held an unsaved edit before the batch (ADR 5167).
    pub dirty: bool,
    /// The panels whose answers are wanted with this exchange (ADR 5189).
    pub panels: Vec<viewer_host::Tab>,
    /// Whether §14.7's reading answers are wanted with this exchange (ADR 5214).
    pub reading: bool,
    /// The page whose place in the viewport is asked after the commands, while an assistive
    /// technology listens: a page that moved is read out again (ADR 10055).
    pub place_of: Option<usize>,
    /// Whether Table 29's `/PageMode` and §12.3.5's collection are asked, once page one is on the
    /// screen, for the panel the document opens on (ADR 5317).
    pub presentation: bool,
    /// What a running print job asks of the worker after the commands (ADR 5261).
    pub printing: Option<PrintAsk>,
    /// The pages whose §12.3.4 row the panel's list asked for and has not been answered (ADR
    /// 5294).
    pub miniatures: Vec<usize>,
    /// The `/EmbeddedFiles` keys whose §12.3.6 preview the files panel asked for and has not been
    /// answered (ADR 5301).
    pub previews: Vec<String>,
    /// The screen and movie annotations whose clip's picture or poster the window holds up, each
    /// asked `Query::Screen` after the commands, as the in-process window asks its viewer at each
    /// placement (ADR 5357).
    pub screens: Vec<pdf_syntax::ObjectId>,
    /// Whether the window takes hold of annotations in `e`'s mode, and the one held: what can be
    /// held at the pointer's point, and where the held one is, are asked after the commands
    /// (ADR 8397).
    pub holding: Hold,
    /// The points `Query::FreeTextAt` is asked about after the commands: the middle of a
    /// rectangle just drawn, whose annotation the editor is put up on, and the pointer's point once
    /// this window has made a free text annotation a press could type into again (ADR 8429).
    pub free_texts: Vec<(f32, f32)>,
    /// Whether `Query::Attachments` is asked after the commands, for the list a removal is chosen
    /// from (ADR 8493).
    pub attachments: bool,
}

impl Batch {
    /// Leaves of a batch that was answered the questions whose answers the page changes when it is
    /// there: its commands are done, and what was asked for once was given once.
    fn only_what_the_page_changes(&mut self) {
        self.commands.clear();
        self.panels.clear();
        self.presentation = false;
        self.printing = None;
        self.miniatures.clear();
        self.previews.clear();
        self.free_texts.clear();
        self.attachments = false;
    }
}

/// What a batch asks about an annotation a person takes hold of (ADR 8397).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Hold {
    /// `e`'s mode is off, and nothing is asked.
    #[default]
    Off,
    /// The mode is on, holding this annotation if one is held.
    On(Option<pdf_syntax::ObjectId>),
}

/// What the courier tells the window.
#[derive(Debug)]
pub(crate) enum Told {
    /// The worker is running and confined, and this is how long that took — the cost the launch
    /// path pays for the boundary, said rather than hidden (`doc/todo/15`).
    Started(std::time::Duration),
    /// One batch, answered; boxed, because the answers it carries make it many times the size of
    /// the other two and every message on the channel would pay for it.
    Exchanged(Box<Exchanged>),
    /// The page an earlier batch left being read, or some of what reading it said: the answers to that
    /// batch's questions as they are now. It answers no batch.
    Read(Box<Exchanged>),
    /// The worker is gone or unusable, and this is why. The courier ends after saying it, and
    /// the worker it held is dropped, which kills and reaps it.
    Failed(ConfinedError),
}

/// Starts the courier: a worker under `canceller`, the `opening` batch sent first, and every batch
/// that arrives on `asks` after it, each answered on `told`.
///
/// The worker is started on the courier's own thread rather than the caller's, so the process
/// spawn and the confinement's handshake are off GTK's thread as well.
pub(crate) fn start(
    canceller: Canceller,
    opening: Batch,
    asks: Receiver<Batch>,
    (told, read_waits): (Sender<Told>, ReadWaits),
    wake: fn(),
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("confined courier".to_owned())
        .spawn(move || {
            let tell = |what: Told| {
                // A window that has gone has no use for the answer, and the courier ends at the
                // next batch it cannot receive either.
                let sent = told.send(what).is_ok();
                wake();
                sent
            };
            let starting = std::time::Instant::now();
            let mut confined = match Confined::start_with(&canceller) {
                Ok(confined) => confined,
                Err(problem) => {
                    tell(Told::Failed(problem));
                    return;
                }
            };
            if !tell(Told::Started(starting.elapsed())) {
                return;
            }
            let mut batch = opening;
            loop {
                let answer = match exchange(&mut confined, &mut batch) {
                    Ok(exchanged) => Told::Exchanged(Box::new(exchanged)),
                    Err(problem) => {
                        // Dropped before the window hears of it, so a window that starts another
                        // worker at once never has two alive (ADR 0734's restart).
                        drop(confined);
                        tell(Told::Failed(problem));
                        return;
                    }
                };
                if !tell(answer) {
                    return;
                }
                batch = match next(&mut confined, batch, &asks, (&read_waits, &tell)) {
                    Ok(Some(batch)) => batch,
                    // The window let go of its end: the worker is dropped with the thread.
                    Ok(None) => return,
                    Err(problem) => {
                        drop(confined);
                        tell(Told::Failed(problem));
                        return;
                    }
                };
            }
        })
}

/// A worker that may still be reading a page of the screen, as [`next`] waits beside it.
trait Reading {
    /// Whether it is.
    fn is_reading(&self) -> bool;
    /// What reading further raised.
    fn read_on(&mut self) -> Result<Vec<Event>, ConfinedError>;
    /// `batch`'s questions asked again after `events`.
    fn answers(&mut self, batch: &Batch, events: Vec<Event>) -> Result<Answered, ConfinedError>;
}

impl Reading for Confined {
    fn is_reading(&self) -> bool {
        Self::is_reading(self)
    }

    fn read_on(&mut self) -> Result<Vec<Event>, ConfinedError> {
        Self::read_on(self)
    }

    fn answers(&mut self, batch: &Batch, events: Vec<Event>) -> Result<Answered, ConfinedError> {
        answers(self, batch, events)
    }
}

/// The window's next batch, waited for, with the page `last` left being read told on `tell` when it is
/// there: `None` where the window has let go of its end. The worker is asked nothing while the window
/// has not taken what it was told last.
fn next(
    confined: &mut impl Reading,
    mut last: Batch,
    asks: &Receiver<Batch>,
    (read_waits, tell): (&ReadWaits, &impl Fn(Told) -> bool),
) -> Result<Option<Batch>, ConfinedError> {
    if confined.is_reading() {
        last.only_what_the_page_changes();
    }
    while confined.is_reading() {
        match asks.try_recv() {
            Ok(batch) => return Ok(Some(batch)),
            Err(TryRecvError::Disconnected) => return Ok(None),
            Err(TryRecvError::Empty) => {}
        }
        let began = std::time::Instant::now();
        if !read_waits.is_so() {
            let events = confined.read_on()?;
            if !events.is_empty() || !confined.is_reading() {
                let read = confined.answers(&last, events)?;
                last.dirty = read.dirty;
                read_waits.told();
                if !tell(Told::Read(Box::new(read.exchanged))) {
                    return Ok(None);
                }
            }
        }
        if confined.is_reading() {
            match asks.recv_timeout(PACE.saturating_sub(began.elapsed())) {
                Ok(batch) => return Ok(Some(batch)),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
    Ok(asks.recv().ok())
}

/// Sends one batch and asks for the frame and the view it left.
fn exchange(confined: &mut Confined, batch: &mut Batch) -> Result<Exchanged, ConfinedError> {
    let mut events = confined.handle_all_beside(&batch.commands)?;
    // An ordinary page is read within this, and arrives with the turn that asked for it.
    events.extend(confined.read_on()?);
    let answered = answers(confined, batch, events)?;
    batch.dirty = answered.dirty;
    Ok(answered.exchanged)
}

/// What [`answers`] makes: what the window is told, and whether an edit is unsaved after it.
#[derive(Debug)]
struct Answered {
    exchanged: Exchanged,
    dirty: bool,
}

/// Asks `batch`'s questions after what caused `events`.
fn answers(
    confined: &mut Confined,
    batch: &Batch,
    events: Vec<Event>,
) -> Result<Answered, ConfinedError> {
    // `Reply::None` is the worker's answer with no document focused — before the open, or after a
    // failed one — and it is no frame rather than an error. Any other reply is refused inside
    // `Confined::query` as `ConfinedError::WrongAnswer`, so nothing else reaches these arms.
    let frames = match confined.query(Query::Frame)? {
        Reply::Frame(frames) => frames,
        _ => Vec::new(),
    };
    let view = match confined.query(Query::View)? {
        Reply::View(view) => Some(view),
        _ => None,
    };
    // The batch's own edit counts: a save may follow it before another exchange.
    let dirty = events.iter().fold(batch.dirty, |dirty, event| match event {
        Event::Dirty { dirty, .. } => *dirty,
        _ => dirty,
    });
    let heard = Heard::ask(confined, batch, dirty)?;
    let printing = printing::ask(confined, batch.printing.as_ref(), &events)?;
    Ok(Answered {
        exchanged: Exchanged {
            events,
            frames,
            view,
            heard,
            printing,
            reading: confined.is_reading(),
        },
        dirty,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc;
    use std::time::Instant;

    use viewer_confined::ConfinedError;
    use viewer_core::{Command, DocumentId, Event};

    use super::{
        Answered, Batch, Exchanged, Heard, PACE, ReadWaits, Reading, Told, TryRecvError, next,
    };

    /// A worker that says something each time it is asked to read on, for as many times as it is given.
    struct Talking<'a> {
        reads: usize,
        asked: &'a Cell<usize>,
        /// The commands and panels of each batch whose questions were asked again.
        asked_again: &'a RefCell<Vec<(usize, usize)>>,
    }

    impl Reading for Talking<'_> {
        fn is_reading(&self) -> bool {
            self.asked.get() < self.reads
        }

        fn read_on(&mut self) -> Result<Vec<Event>, ConfinedError> {
            self.asked.set(self.asked.get().saturating_add(1));
            Ok(vec![Event::Dirty {
                document: DocumentId(1),
                dirty: true,
            }])
        }

        fn answers(
            &mut self,
            batch: &Batch,
            events: Vec<Event>,
        ) -> Result<Answered, ConfinedError> {
            self.asked_again
                .borrow_mut()
                .push((batch.commands.len(), batch.panels.len()));
            Ok(Answered {
                exchanged: Exchanged {
                    events,
                    frames: Vec::new(),
                    view: None,
                    heard: Heard::default(),
                    printing: None,
                    reading: self.is_reading(),
                },
                dirty: true,
            })
        }
    }

    fn a_batch() -> Batch {
        Batch {
            commands: vec![Command::Report],
            panels: vec![viewer_host::Tab::Contents],
            ..Batch::default()
        }
    }

    /// **A window that takes nothing is told one thing and no more** (review 3453's C04), however long the
    /// worker goes on saying something; its next batch is taken all the same.
    #[test]
    fn at_most_one_answer_about_a_page_waits_for_the_window() {
        let (asked, asked_again) = (Cell::new(0), RefCell::new(Vec::new()));
        let mut worker = Talking {
            reads: usize::MAX,
            asked: &asked,
            asked_again: &asked_again,
        };
        let (asks, asking) = mpsc::channel();
        let (told, tells) = mpsc::channel();
        let sending = std::thread::spawn(move || {
            std::thread::sleep(PACE.saturating_mul(10));
            asks.send(a_batch()).expect("the courier waits for it");
        });
        let tell = |what: Told| told.send(what).is_ok();
        let batch = next(
            &mut worker,
            a_batch(),
            &asking,
            (&ReadWaits::default(), &tell),
        );
        assert!(matches!(batch, Ok(Some(_))), "{batch:?}");
        sending.join().expect("the window's thread ends");
        assert!(matches!(tells.try_recv(), Ok(Told::Read(_))));
        assert!(matches!(tells.try_recv(), Err(TryRecvError::Empty)));
        assert_eq!(asked.get(), 1, "and the worker is asked nothing meanwhile");
    }

    /// A worker that answers at once is asked once in [`PACE`] and not in a circle, and the last batch's
    /// commands and what it asked for once are not sent to it a second time.
    #[test]
    fn a_page_is_asked_for_at_a_pace_and_nothing_is_done_twice() {
        const READS: usize = 6;
        let (asked, asked_again) = (Cell::new(0), RefCell::new(Vec::new()));
        let mut worker = Talking {
            reads: READS,
            asked: &asked,
            asked_again: &asked_again,
        };
        let (asks, asking) = mpsc::channel::<Batch>();
        let mut asks = Some(asks);
        let waits = ReadWaits::default();
        let (told, tells) = mpsc::channel();
        let began = Instant::now();
        let tell = |what: Told| {
            // A window that takes each at once.
            waits.taken();
            told.send(what).is_ok()
        };
        // The window lets go of its end once the page is there, which ends the wait for a batch.
        let taking = std::thread::spawn(move || {
            let read = tells.iter().take(READS).count();
            drop(asks.take());
            read
        });
        let batch = next(&mut worker, a_batch(), &asking, (&waits, &tell));
        assert!(matches!(batch, Ok(None)), "{batch:?}");
        assert_eq!(taking.join().expect("the window's thread ends"), READS);
        assert!(began.elapsed() >= PACE.saturating_mul(5), "a pace is kept");
        assert_eq!(asked_again.take(), [(0, 0); READS]);
    }
}
