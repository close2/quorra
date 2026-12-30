//! The print panel of a window that has no toolkit dialogue: this machine's CUPS queues listed,
//! one chosen, the press's route asked of it, the reader's level for what the job leaves out, and
//! the job under way — each a state the window draws as lines on a card of its own (ADR 8998).
//!
//! # Why a panel, and why only the press's route
//!
//! RFC 0009 section 2.12's first item: the winit window "submits over the same IPP path from a
//! panel of its own". GTK and Qt print a queue that is not the press's through their own dialogue,
//! in the screen's RGB (ADR 1180); this window has no such dialogue to fall back on, so a queue
//! that does not take PDF in colour is *said* — the reason [`super::Route::ask_press`] gives, and
//! that this window sends it nothing — and the panel stays open on the list for another choice.
//!
//! # The job is the document's, as Table 147 states it
//!
//! A toolkit dialogue opens on §12.2's print preferences and a person changes them; this panel
//! has no controls to change them with, so it prints what the document states — `/PrintPageRange`,
//! `/NumCopies`, `/Duplex` — and says so on the card ([`PanelJob`]). None of the five choices that
//! send a toolkit's job back to its own path (the current page or a selection, even or odd pages,
//! several pages a sheet, a scale, uncollated copies) can be made here, so none sends this job
//! anywhere but the press.
//!
//! # Nothing here waits
//!
//! Listing the queues and asking one what it takes are exchanges with the loopback address, each
//! on a thread of its own that wakes the window when its answer is in; [`Panel::look`] takes an
//! answer that has arrived and never waits for one that has not, so a window that looks once a
//! turn of its loop is never held for a frame by CUPS.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::print_submission::{JobTemplate, PrintGrant, Printer, Queue, Sides, SubmissionError};
use crate::printing::{Defaults, Held};

use super::{PressRoute, Route};

/// What a thread calls when its answer is in: the window's loop, woken.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How many queues the card shows at once, the chosen one among them.
const SHOWN: usize = 10;

/// The card's title.
pub const TITLE: &str = "Print — with the inks of the press the document was made for";

/// What the card says while CUPS is asked for its queues.
pub const LISTING: &str = "asking this machine's print system (CUPS) for its queues…";

/// What follows a queue that is not the press's, in this window, which has no other way to print
/// (ADR 8998).
pub const NOT_SENT: &str = "so this window sends it nothing: it prints only with a press's inks; \
                            choose another queue, or Escape to close";

/// The keys while a queue is chosen.
const CHOOSING_KEYS: &str = "↑ ↓ queue   ·   Enter to print   ·   Escape to close";

/// The keys while the reader's level asks about the marks a job leaves out.
const HOLDING_KEYS: &str =
    "Enter — print   ·   Escape — do not print   ·   ↓ ↑ Page Down Page Up — the list";

/// How many queues Page Down and Page Up move by ([`Panel::move_by`]): as many as the card shows. A
/// question's lines are of any length, so how many of them make a page is the window's to say
/// ([`Panel::above`]).
pub const A_PAGE: isize = SHOWN.cast_signed();

/// The longest line of a question the card scrolls by, in bytes; a longer one is cut into several, so that
/// each can be brought into a low window whole.
const LONGEST_LINE: usize = 600;

/// The keys while the job is under way.
const PRINTING_KEYS: &str = "Escape to stop the job; nothing is sent until its last page is in";

/// The keys where nothing can be chosen.
const CLOSE_KEYS: &str = "Escape to close";

/// The pages, copies and sides this panel's job carries: §12.2, Table 147's print preferences,
/// which a toolkit dialogue opens on and this panel prints as stated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelJob {
    /// The zero-based pages to print, in order.
    pub pages: Vec<usize>,
    /// The copies and sides, where the document states them.
    pub template: JobTemplate,
    /// One line naming what the job is, for the card.
    pub summary: String,
    /// The job's name in the printer's queue: the document's label.
    pub title: String,
}

impl PanelJob {
    /// The job `defaults` states for a document of `page_count` pages, named `title`.
    ///
    /// `/PrintPageRange` is one-based (Table 147's own NOTE), so page `i` is printed where
    /// [`Defaults::in_page_range`] holds for `i + 1`. `/NumCopies` is carried where it names more
    /// than one copy and fits RFC 8011's `copies`; a number past that is said and the printer's
    /// own default stands, since this panel has no person's answer to put in its place.
    /// `/Duplex`'s three names are RFC 8011 section 5.2.8's three `sides`.
    #[must_use]
    pub fn of(defaults: &Defaults, page_count: usize, title: &str) -> Self {
        let pages: Vec<usize> = (0..page_count)
            .filter(|&page| {
                i64::try_from(page)
                    .ok()
                    .and_then(|page| page.checked_add(1))
                    .is_some_and(|number| defaults.in_page_range(number))
            })
            .collect();
        let copies = defaults
            .copies
            .and_then(|copies| u16::try_from(copies).ok())
            .and_then(std::num::NonZeroU16::new)
            .filter(|copies| copies.get() > 1);
        let sides = defaults.duplex.map(|duplex| match duplex {
            pdf_model::viewer_preferences::Duplex::Simplex => Sides::OneSided,
            pdf_model::viewer_preferences::Duplex::FlipShortEdge => Sides::TwoSidedShortEdge,
            pdf_model::viewer_preferences::Duplex::FlipLongEdge => Sides::TwoSidedLongEdge,
        });
        let mut summary = if defaults.page_range.is_empty() {
            format!("every page ({})", pages.len())
        } else {
            format!(
                "the document's print range ({} of {page_count} pages)",
                pages.len()
            )
        };
        match (defaults.copies, copies) {
            // Writing into a `String` cannot fail.
            (_, Some(copies)) => {
                let _ = write!(summary, ", {copies} copies");
            }
            (Some(stated), None) if stated > 1 => {
                let _ = write!(
                    summary,
                    ", one copy: the document asks for {stated}, and that is more than a job can \
                     carry"
                );
            }
            _ => {}
        }
        match sides {
            Some(Sides::OneSided) => summary.push_str(", one-sided"),
            Some(Sides::TwoSidedLongEdge) => summary.push_str(", two-sided on the long edge"),
            Some(Sides::TwoSidedShortEdge) => summary.push_str(", two-sided on the short edge"),
            None => {}
        }
        summary.push_str(", each page at its own size, as the document asks");
        Self {
            pages,
            template: JobTemplate {
                copies,
                sides,
                ..JobTemplate::default()
            },
            summary,
            title: title.to_owned(),
        }
    }
}

/// Where the panel asks: this machine's CUPS, or — in a test — an IPP endpoint standing in for it.
#[derive(Debug, Clone)]
struct System {
    /// The address CUPS-Get-Printers is sent to.
    server: Printer,
    /// The address a queue's name is appended to.
    queues: String,
}

/// How a line of the card is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineLook {
    /// The card's title.
    Title,
    /// What the card says.
    Body,
    /// What a question says of the job, from the line the person has scrolled to: the card shows as many
    /// of these as leave its other lines in the window, and says how many it does not.
    Scrolled,
    /// What the card says less loudly: the job, the keys.
    Quiet,
    /// The queue the keys act on.
    Chosen,
    /// A queue that is not chosen.
    Offered,
}

/// One line of the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its words.
    pub text: String,
    /// How it is drawn.
    pub look: LineLook,
}

/// What [`Panel::look`] found.
#[derive(Debug)]
pub enum Look {
    /// No answer has arrived since the last look.
    Same,
    /// An answer arrived and the card is to be drawn again.
    Changed,
    /// The chosen queue takes PDF in colour: the window holds the job's losses at the reader's
    /// level and hands the answer to [`Panel::held`].
    Press(PressRoute),
}

/// What Enter did on the card.
#[derive(Debug)]
pub enum Enter {
    /// Nothing to act on.
    Nothing,
    /// The chosen queue is being asked what it takes.
    Asked,
    /// The reader answered the losses' question with *print*: start the job on this route.
    Print(PressRoute),
}

/// What Escape did on the card.
#[derive(Debug, PartialEq, Eq)]
pub enum Escape {
    /// The card is to be taken down; the print operation stands until the print key ends it.
    Close,
    /// The reader declined the losses' question; this is said and the list stands.
    Declined(String),
    /// The job under way is to be stopped, with nothing sent.
    StopJob,
}

/// What the card asks of the person now, which decides what Enter and Escape would answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Nothing but whether to close it: the queues or a queue's answer are waited for, or there are none.
    Waiting,
    /// Which queue to print to.
    Choosing,
    /// Whether to print without the marks the job leaves out.
    Asking,
    /// Whether to stop the job.
    Printing,
}

/// The state the card shows.
#[derive(Debug)]
enum Phase {
    /// CUPS is being asked for its queues.
    Listing(Receiver<Result<Vec<Queue>, SubmissionError>>),
    /// A queue is chosen on the list.
    Choosing,
    /// The chosen queue is being asked what it takes.
    Asking(Receiver<Result<PressRoute, String>>),
    /// The press's route is the chosen queue's, and the window is holding its losses.
    Routed,
    /// The viewer has not answered for the job's pages yet, so the window asks again at its next look
    /// ([`Panel::uncounted`]).
    Uncounted(Box<PressRoute>),
    /// The reader's level asks about the marks the job leaves out.
    Holding {
        /// The route the job takes on *print*.
        route: Box<PressRoute>,
        /// What it says of the job, a line each, every mark listed at its end.
        says: Vec<String>,
        /// The first of those lines the card shows.
        from: usize,
        /// What the two answers do.
        choice: String,
        /// What is said on *do not print*.
        declined: String,
    },
    /// The job is under way.
    Printing {
        /// Its queue.
        queue: String,
        /// The page drawing, and of how many.
        page: Option<(usize, usize)>,
    },
    /// Nothing can be chosen: no queue, or no answer from CUPS.
    Nothing,
}

/// The print panel's state: the grant it runs under, the job, the queues and the phase.
#[derive(Debug)]
pub struct Panel {
    /// The core's grant: nothing is asked of CUPS without it.
    grant: PrintGrant,
    /// Where the queues are asked; `None` where the panel opened with nothing to ask.
    system: Option<System>,
    /// What the job prints.
    job: PanelJob,
    /// The queues CUPS listed.
    queues: Vec<Queue>,
    /// The chosen one's index.
    at: usize,
    /// What the card shows.
    phase: Phase,
    /// The last sentence the card says under the list.
    said: Option<String>,
    /// What wakes the window when a thread's answer is in.
    wake: WakeHolder,
}

/// [`Wake`], held so the panel can say what it is in a `Debug`.
#[derive(Clone)]
struct WakeHolder(Wake);

impl std::fmt::Debug for WakeHolder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Wake")
    }
}

impl Panel {
    /// Opens the panel on this machine's CUPS, at `ipp://localhost:631/`, and starts asking it
    /// for its queues.
    #[must_use]
    pub fn open(grant: PrintGrant, job: PanelJob, wake: Wake) -> Self {
        let system = Printer::at(super::LOCAL_CUPS_SERVER).map(|server| System {
            server,
            queues: super::LOCAL_CUPS.to_owned(),
        });
        match system {
            Ok(system) => Self::open_on(grant, job, system, wake),
            // The address is a constant this module's tests parse; a refusal here would be a
            // build of `ipp` that refuses it, which is said rather than assumed away.
            Err(error) => Self::nothing(
                grant,
                job,
                wake,
                format!("this machine's print system has no address this program can use: {error}"),
            ),
        }
    }

    /// Opens the panel on the print system at `server`, whose queues are at `queues` followed by
    /// a name: an IPP endpoint a test stands up.
    ///
    /// # Errors
    ///
    /// Whatever [`Printer::at`] refuses of `server`.
    pub fn open_at(
        grant: PrintGrant,
        job: PanelJob,
        server: &str,
        queues: &str,
        wake: Wake,
    ) -> Result<Self, SubmissionError> {
        let system = System {
            server: Printer::at(server)?,
            queues: queues.to_owned(),
        };
        Ok(Self::open_on(grant, job, system, wake))
    }

    /// The panel with its listing started.
    fn open_on(grant: PrintGrant, job: PanelJob, system: System, wake: Wake) -> Self {
        let (answering, answer) = mpsc::channel();
        let server = system.server.clone();
        let waking = Arc::clone(&wake);
        let spawned = std::thread::Builder::new()
            .name("print-queues".to_owned())
            .spawn(move || {
                // A panel closed before the answer has nobody to tell.
                let _ = answering.send(server.queues(grant));
                waking();
            });
        let mut panel = Self {
            grant,
            system: Some(system),
            job,
            queues: Vec::new(),
            at: 0,
            phase: Phase::Listing(answer),
            said: None,
            wake: WakeHolder(wake),
        };
        if let Err(error) = spawned {
            panel.phase = Phase::Nothing;
            panel.said = Some(format!("no thread could be started to ask CUPS: {error}"));
        }
        panel
    }

    /// A panel with nothing to choose, and the sentence that says why.
    fn nothing(grant: PrintGrant, job: PanelJob, wake: Wake, said: String) -> Self {
        Self {
            grant,
            system: None,
            job,
            queues: Vec::new(),
            at: 0,
            phase: Phase::Nothing,
            said: Some(said),
            wake: WakeHolder(wake),
        }
    }

    /// The pages the job prints, which the window counts the losses of.
    #[must_use]
    pub fn pages(&self) -> &[usize] {
        &self.job.pages
    }

    /// The core's grant the panel runs under, which the job is submitted under.
    #[must_use]
    pub fn grant(&self) -> PrintGrant {
        self.grant
    }

    /// The job's name in the printer's queue.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.job.title
    }

    /// The job's copies and sides.
    #[must_use]
    pub fn template(&self) -> JobTemplate {
        self.job.template.clone()
    }

    /// The queues CUPS listed.
    #[must_use]
    pub fn queues(&self) -> &[Queue] {
        &self.queues
    }

    /// The chosen queue's name.
    #[must_use]
    pub fn chosen(&self) -> Option<&str> {
        self.queues.get(self.at).map(|queue| queue.name.as_str())
    }

    /// The last sentence the card says, for the terminal too.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    /// Whether the job is under way, which holds every other key.
    #[must_use]
    pub fn printing(&self) -> bool {
        matches!(self.phase, Phase::Printing { .. })
    }

    /// What the card asks now.
    #[must_use]
    pub fn stage(&self) -> Stage {
        match self.phase {
            Phase::Listing(_)
            | Phase::Asking(_)
            | Phase::Routed
            | Phase::Uncounted(_)
            | Phase::Nothing => Stage::Waiting,
            Phase::Choosing => Stage::Choosing,
            Phase::Holding { .. } => Stage::Asking,
            Phase::Printing { .. } => Stage::Printing,
        }
    }

    /// The job on `route` cannot be counted yet, because the viewer has not answered for its pages
    /// ([`crate::answering::NotYet`]): the route is kept, and [`Self::look`] hands it out again, so the
    /// window asks once more. The print stands meanwhile, since the pages are answered for inside it and
    /// nowhere else (ADR 10459). Answers whether this is news, which the window then says.
    pub fn uncounted(&mut self, route: PressRoute) -> bool {
        let news = self.said.as_deref() != Some(crate::printing::NOT_COUNTED_YET);
        self.said = Some(crate::printing::NOT_COUNTED_YET.to_owned());
        self.phase = Phase::Uncounted(Box::new(route));
        news
    }

    /// Whether the job waits for its count, in which case nobody wakes the window for it and it looks
    /// again by itself.
    #[must_use]
    pub fn is_uncounted(&self) -> bool {
        matches!(self.phase, Phase::Uncounted(_))
    }

    /// Takes an answer that has arrived, without waiting for one that has not.
    pub fn look(&mut self) -> Look {
        self.phase = match std::mem::replace(&mut self.phase, Phase::Routed) {
            Phase::Uncounted(route) => return Look::Press(*route),
            other => other,
        };
        match &self.phase {
            Phase::Listing(answer) => match answer.try_recv() {
                Err(TryRecvError::Empty) => Look::Same,
                Ok(Ok(queues)) if queues.is_empty() => {
                    self.phase = Phase::Nothing;
                    self.said = Some(
                        "this machine's print system has no queue, so there is nothing to print \
                         to; the window shows what would print until the print key ends it"
                            .to_owned(),
                    );
                    Look::Changed
                }
                Ok(Ok(queues)) => {
                    self.queues = queues;
                    self.at = 0;
                    self.phase = Phase::Choosing;
                    Look::Changed
                }
                Ok(Err(error)) => {
                    self.phase = Phase::Nothing;
                    self.said = Some(format!(
                        "this machine's print system did not list its queues ({error}); the \
                         window shows what would print until the print key ends it"
                    ));
                    Look::Changed
                }
                Err(TryRecvError::Disconnected) => {
                    self.phase = Phase::Nothing;
                    self.said = Some("the thread asking CUPS ended without an answer".to_owned());
                    Look::Changed
                }
            },
            Phase::Asking(answer) => match answer.try_recv() {
                Err(TryRecvError::Empty) => Look::Same,
                Ok(Ok(route)) => {
                    self.phase = Phase::Routed;
                    Look::Press(route)
                }
                Ok(Err(reason)) => {
                    self.phase = Phase::Choosing;
                    self.said = Some(format!("{reason}, {NOT_SENT}"));
                    Look::Changed
                }
                Err(TryRecvError::Disconnected) => {
                    self.phase = Phase::Choosing;
                    self.said =
                        Some("the thread asking the queue ended without an answer".to_owned());
                    Look::Changed
                }
            },
            _ => Look::Same,
        }
    }

    /// The reader's level for the losses of the job on `route`, as `crate::printing::hold`
    /// answered it: the route to print on now, or the question put on the card, or the refusal
    /// said and the list back. `sizes` are the print extents of the job's pages, which settle the
    /// paper it asks for.
    ///
    /// **A job whose pages may be cut or scaled is a question whatever the level**, because that is
    /// known here and seen only on the paper: the person decides before anything is sent
    /// (ADRs 9680, 9865).
    pub fn held(
        &mut self,
        route: PressRoute,
        held: Held,
        sizes: impl IntoIterator<Item = pdf_render::Size>,
    ) -> Option<PressRoute> {
        let paper = route.pages_paper(sizes);
        self.job.template.paper = paper.paper;
        // The list is announced under the line it is about, so it goes in before the paper's sentence does.
        let held = match held {
            Held::Ask {
                question,
                each,
                declined,
            } => Held::Ask {
                question: question.with_each(&each),
                each: String::new(),
                declined,
            },
            other => other,
        };
        let held = match paper.owed {
            None => held,
            Some(why) => asked_of_the_paper(held, &why, route.queue()),
        };
        match held {
            Held::Print { said } => {
                self.said = said;
                self.phase = Phase::Printing {
                    queue: route.queue().to_owned(),
                    page: None,
                };
                Some(route)
            }
            Held::Ask {
                question, declined, ..
            } => {
                self.phase = Phase::Holding {
                    route: Box::new(route),
                    says: question.reasons.lines().flat_map(pieces).collect(),
                    from: 0,
                    choice: question.choice,
                    declined,
                };
                None
            }
            Held::Refuse(said) => {
                self.said = Some(said);
                self.phase = Phase::Choosing;
                None
            }
        }
    }

    /// The question's lines above the first that is shown, for a window that goes back by a page: empty where
    /// no question is on the card.
    #[must_use]
    pub fn above(&self) -> &[String] {
        match &self.phase {
            Phase::Holding { says, from, .. } => says.get(..*from).unwrap_or_default(),
            _ => &[],
        }
    }

    /// Moves the choice `by` queues within the list, or the question `by` lines. Answers whether it moved.
    pub fn move_by(&mut self, by: isize) -> bool {
        if let Phase::Holding { says, from, .. } = &mut self.phase {
            let to = from
                .saturating_add_signed(by)
                .min(says.len().saturating_sub(1));
            return std::mem::replace(from, to) != to;
        }
        if !matches!(self.phase, Phase::Choosing) || self.queues.is_empty() {
            return false;
        }
        let last = self.queues.len().saturating_sub(1);
        let to = self.at.saturating_add_signed(by).min(last);
        let moved = to != self.at;
        self.at = to;
        moved
    }

    /// Enter: the chosen queue asked, or the losses' question answered with *print*.
    pub fn enter(&mut self) -> Enter {
        match std::mem::replace(&mut self.phase, Phase::Nothing) {
            Phase::Choosing => {
                let (Some(queue), Some(system)) =
                    (self.chosen().map(str::to_owned), self.system.as_ref())
                else {
                    self.phase = Phase::Choosing;
                    return Enter::Nothing;
                };
                let queues = system.queues.clone();
                self.said = Some(format!("asking {queue} what it takes…"));
                let (answering, answer) = mpsc::channel();
                let grant = self.grant;
                let wake = Arc::clone(&self.wake.0);
                let spawned = std::thread::Builder::new()
                    .name("print-route".to_owned())
                    .spawn(move || {
                        let _ = answering.send(ask(grant, &queues, &queue));
                        wake();
                    });
                match spawned {
                    Ok(_) => {
                        self.phase = Phase::Asking(answer);
                        Enter::Asked
                    }
                    Err(error) => {
                        self.phase = Phase::Choosing;
                        self.said = Some(format!("no thread could be started to ask it: {error}"));
                        Enter::Nothing
                    }
                }
            }
            Phase::Holding { route, .. } => {
                self.phase = Phase::Printing {
                    queue: route.queue().to_owned(),
                    page: None,
                };
                Enter::Print(*route)
            }
            other => {
                self.phase = other;
                Enter::Nothing
            }
        }
    }

    /// Escape: the losses' question declined, the job stopped, or the card taken down.
    pub fn escape(&mut self) -> Escape {
        match std::mem::replace(&mut self.phase, Phase::Choosing) {
            Phase::Holding { declined, .. } => {
                self.said = Some(declined.clone());
                Escape::Declined(declined)
            }
            printing @ Phase::Printing { .. } => {
                self.phase = printing;
                Escape::StopJob
            }
            other => {
                self.phase = other;
                Escape::Close
            }
        }
    }

    /// The job has started drawing page `index` (zero-based) of `of`.
    pub fn drawing(&mut self, index: usize, of: usize) {
        if let Phase::Printing { page, .. } = &mut self.phase {
            *page = Some((index, of));
        }
    }

    /// The card's lines, title first and keys last.
    #[must_use]
    pub fn lines(&self) -> Vec<Line> {
        self.lines_after(match &self.phase {
            Phase::Holding { from, .. } => *from,
            _ => 0,
        })
    }

    /// [`Self::lines`] with a question's whole text, for whoever is read the card and does not see how far it
    /// is scrolled (ADR 10705).
    #[must_use]
    pub fn whole(&self) -> Vec<Line> {
        self.lines_after(0)
    }

    /// The card's lines with a question's from its line `from` on.
    fn lines_after(&self, from: usize) -> Vec<Line> {
        let line = |text: &str, look| Line {
            text: text.to_owned(),
            look,
        };
        let mut lines = vec![
            line(TITLE, LineLook::Title),
            line(&self.job.summary, LineLook::Quiet),
        ];
        let keys = match &self.phase {
            Phase::Listing(_) => {
                lines.push(line(LISTING, LineLook::Body));
                CLOSE_KEYS
            }
            Phase::Choosing | Phase::Asking(_) | Phase::Routed | Phase::Uncounted(_) => {
                lines.extend(self.shown_queues());
                CHOOSING_KEYS
            }
            Phase::Holding { says, choice, .. } => {
                if from > 0 {
                    let above = format!("… {from} above: Page Up shows them …");
                    lines.push(line(&above, LineLook::Quiet));
                }
                let shown = says.get(from..).unwrap_or_default();
                lines.extend(shown.iter().map(|said| line(said, LineLook::Scrolled)));
                lines.push(line(choice, LineLook::Quiet));
                HOLDING_KEYS
            }
            Phase::Printing { queue, page } => {
                let doing = match page {
                    Some((index, of)) => format!(
                        "printing to {queue} in the press's colourants: page {} of {of}",
                        index.saturating_add(1)
                    ),
                    None => format!("printing to {queue} in the press's colourants"),
                };
                lines.push(line(&doing, LineLook::Body));
                PRINTING_KEYS
            }
            Phase::Nothing => CLOSE_KEYS,
        };
        if let Some(said) = &self.said {
            lines.push(line(said, LineLook::Body));
        }
        lines.push(line(keys, LineLook::Quiet));
        lines
    }

    /// At most [`SHOWN`] queues, the chosen one among them, each with its description.
    fn shown_queues(&self) -> Vec<Line> {
        let first = self
            .at
            .saturating_sub(SHOWN / 2)
            .min(self.queues.len().saturating_sub(SHOWN));
        self.queues
            .iter()
            .enumerate()
            .skip(first)
            .take(SHOWN)
            .map(|(index, queue)| Line {
                text: match &queue.info {
                    Some(info) => format!("{} — {info}", queue.name),
                    None => queue.name.clone(),
                },
                look: if index == self.at {
                    LineLook::Chosen
                } else {
                    LineLook::Offered
                },
            })
            .collect()
    }
}

/// `said`, one line of a question, in pieces of at most [`LONGEST_LINE`] bytes, each ending at a space
/// where it has one.
fn pieces(said: &str) -> Vec<String> {
    let mut rest = said.trim();
    let mut pieces = Vec::new();
    while !rest.is_empty() {
        let mut end = rest.floor_char_boundary(LONGEST_LINE);
        if end < rest.len()
            && let Some(space) = rest[..end].rfind(' ')
        {
            end = space;
        }
        let (piece, after) = rest.split_at(end);
        pieces.push(piece.to_owned());
        rest = after.trim_start();
    }
    pieces
}

/// `held`, with what a job that asks for no paper comes to, `why`, put to the person ahead of
/// whatever the reader's level puts there, which may be long. A job refused already is refused.
fn asked_of_the_paper(held: Held, why: &str, queue: &str) -> Held {
    let choice = "Printing sends the job all the same; not printing sends nothing, and the list of \
                  queues stands.";
    match held {
        Held::Print { said } => Held::Ask {
            question: crate::Question {
                reasons: said.map_or_else(|| why.to_owned(), |said| format!("{why}\n{said}")),
                choice: choice.to_owned(),
            },
            each: String::new(),
            declined: format!("nothing was sent to {queue}: the job was not printed"),
        },
        Held::Ask {
            question,
            each,
            declined,
        } => Held::Ask {
            question: crate::Question {
                reasons: format!("{why}\n{}", question.reasons),
                ..question
            },
            each,
            declined,
        },
        refused @ Held::Refuse(_) => refused,
    }
}

/// [`Route::ask_press`] for a queue of `system`: this machine's CUPS through the route's own
/// address, and a test's endpoint through the address it stated.
fn ask(grant: PrintGrant, queues: &str, queue: &str) -> Result<PressRoute, String> {
    if queues == super::LOCAL_CUPS {
        return Route::ask_press(grant, queue);
    }
    let printer =
        super::queue_at(queues, queue).map_err(|refused| super::not_a_queue(queue, &refused))?;
    let answer = printer.accepts(grant);
    super::press_or_reason(queue, printer, answer)
}

#[cfg(test)]
mod tests;
