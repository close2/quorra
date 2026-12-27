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
    told: Sender<Told>,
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
                batch = match next(&mut confined, batch, &asks, &tell) {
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

/// The window's next batch, waited for, with the page `last` left being read told on `tell` when it is
/// there: `None` where the window has let go of its end.
fn next(
    confined: &mut Confined,
    mut last: Batch,
    asks: &Receiver<Batch>,
    tell: &impl Fn(Told) -> bool,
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
        let events = confined.read_on()?;
        if !events.is_empty() || !confined.is_reading() {
            let read = answers(confined, &last, events)?;
            last.dirty = read.dirty;
            if !tell(Told::Read(Box::new(read.exchanged))) {
                return Ok(None);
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
