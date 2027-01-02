//! The next page read while the reader looks at this one, and the page just left kept, so that a
//! turn either way, or a scroll, finds its page read (`doc/questions/A1203` and `A2806`, ADRs 4227,
//! 4228 and 10246).
//!
//! **The owner's conditions, each a line below.** The read starts only after the page in front
//! has been presented ([`Viewer::read_ahead`] hands nothing out before), so page one pays nothing
//! of it. It runs on a thread of the host's — the core spawns nothing (rule 4) — and there is one
//! at a time. A command that leaves its page wanted lets it run, and any other cancels it
//! ([`spares_the_read`], [`still_wanted`]), at the interpreter's next periodic check
//! ([`pdf_model::progress::Speculation`]). What it reads is kept within the document memo's budget
//! and behind the page just left ([`crate::open::kept`]), and its claim on the memo evicts nothing
//! ([`pdf_model::progress::Speculation`]'s second rule).

use std::sync::Arc;

use pdf_model::progress::{Parts, Speculation};

use super::anticipation::{Anticipated, Foreseen, Out, ReadUnder};
use super::layout::tell_the_size;
use super::{DocumentId, Viewer};
use crate::command::Command;
use crate::event::Event;
use crate::open::kept::{Held, KeptPage};
use crate::open::{OnScreen, Open, Travel};

/// The read a host has out ([`Viewer::read_ahead`]): which page, and the handle that cancels it.
#[derive(Debug)]
pub(super) struct AheadOut {
    /// The document it is of, and the file open under that id when it was handed out.
    id: DocumentId,
    document: Arc<pdf_syntax::Document>,
    /// The page it reads.
    page: usize,
    /// How large the page is by itself, in user space units.
    size: pdf_render::Size,
    /// The magnification it would be drawn at as the page in front when it was handed out
    /// ([`Open::magnification_of`]): what a zoom and a resize move, and a turn or a scroll does not.
    fitted: Option<f32>,
    /// What it reads the page under, its serial among it.
    under: ReadUnder,
    /// The cancel shared with the read.
    speculation: Speculation,
    /// Where the read hands its list over as it builds it, for a drawing begun beside it once the
    /// page is on the screen ([`Viewer::read_ahead_arrived`]).
    parts: Parts,
}

impl AheadOut {
    /// Stops the read at its next check; whatever it returns is then dropped.
    pub(super) fn cancel(&self) {
        self.speculation.cancel();
    }
}

/// Whether `command` lets a read ahead run on where the view it leaves still wants the page
/// ([`still_wanted`]); every other command cancels the read before it is carried out
/// (`doc/questions/A2806`, ADR 10246).
///
/// **Every command is named, so that a new one has to be placed.** One belongs in the first arm
/// only where all it can do to the read is seen in what [`still_wanted`] compares: the document in
/// front, the ink, the zoom and the pages on the screen. A command of which that is in
/// doubt cancels, which costs a read begun again and never a wrong page.
///
/// A turn, a link followed and a click are in the first arm because what they come to is not known
/// until they have been carried out: a turn onto the page being read wants it more than before, and
/// one elsewhere is found out afterwards. A step of a search cancels, because it reads pages itself
/// on the same cores.
const fn spares_the_read(command: &Command) -> bool {
    match command {
        // The view moved, or did not.
        Command::Scroll { .. }
        | Command::GoTo(_)
        | Command::ShowChange(_)
        | Command::ShowComment { .. }
        | Command::View(_)
        | Command::History(_)
        | Command::Zoom { .. }
        | Command::Resize { .. }
        | Command::Layout(_)
        | Command::RotateView(_)
        | Command::Focus(_)
        // What a person does with the page they look at.
        | Command::Pointer { .. }
        | Command::Activate(_)
        | Command::Select(_)
        | Command::Copy
        | Command::Focused(_)
        | Command::Keys(_)
        // Time, a frame answered, and what a window says of itself.
        | Command::Tick { .. }
        | Command::RenderReady { .. }
        | Command::Declined { .. }
        | Command::Presented
        | Command::Report => true,
        // The document, or which one there is.
        Command::Open { .. }
        | Command::Close(_)
        | Command::Reopened { .. }
        | Command::OpenSignedRevision { .. }
        | Command::OpenEarlierState { .. }
        | Command::AsSigned(_)
        | Command::Edit(_)
        | Command::Undo
        | Command::Redo
        | Command::BackTo(_)
        | Command::TakeOut(_)
        | Command::CommitField { .. }
        | Command::CancelField { .. }
        | Command::OpeningList { .. }
        | Command::OpenedList { .. }
        | Command::Supply { .. }
        | Command::SupplyFor { .. }
        | Command::Respond { .. }
        | Command::Unanswered { .. }
        | Command::References(_)
        // What a page draws, and who may do what with it.
        | Command::SetGroup { .. }
        | Command::DrawPale(_)
        | Command::Audience(_)
        | Command::Separations(_)
        | Command::Guidelines(_)
        | Command::LayoutWhereUnstated(_)
        | Command::NullFontSubstitute(_)
        | Command::Delegate(_)
        | Command::Oversize(_)
        | Command::Restrict(_)
        | Command::PlayingIn { .. }
        | Command::InHand { .. }
        | Command::Present(_)
        // What a script may do, and the answers one waits for.
        | Command::Scripts(_)
        | Command::SequenceBudget(_)
        | Command::AnswerScripts { .. }
        | Command::AnswerScript { .. }
        | Command::InAnswerTo { .. }
        | Command::Answer { .. }
        // Work that wants the cores or the memory itself.
        | Command::Find(_)
        | Command::Print(_)
        | Command::Archive(_)
        | Command::Extract { .. }
        | Command::Save
        | Command::SaveRevocation
        | Command::SaveFreshCopy { .. }
        | Command::Written { .. }
        | Command::OnDisk { .. }
        | Command::MemoBudget(_)
        // Settings, which nobody changes many times a second.
        | Command::Trust(_)
        | Command::Recipient(_)
        | Command::Clock(_)
        | Command::Author(_)
        | Command::TypingLanguage(_)
        | Command::PlaysHere(_)
        | Command::ShowsVideoHere(_)
        | Command::OpensMediaWindows(_)
        | Command::Beside(_)
        | Command::OpensElsewhere(_)
        | Command::ReachedBy { .. }
        | Command::PolicyCopy { .. }
        | Command::RevocationMaterial { .. } => false,
    }
}

/// How a command moves the view, for whether a scroll goes on after it ([`Open::travel`]).
#[derive(Debug, Clone, Copy)]
pub(super) enum Moves {
    /// It is a scroll, which says the way itself.
    Scroll,
    /// It lays the pages out again, so that what was scrolled over is no longer there.
    Lays,
    /// Any other, with the page the view stood at before it: a turn, a link or a script may have
    /// taken the view elsewhere.
    From(Option<usize>),
}

impl Moves {
    /// How `command` moves the view, which stands at `open`.
    pub(super) fn by(command: &Command, open: Option<&Open>) -> Self {
        match command {
            Command::Scroll { .. } => Self::Scroll,
            Command::Zoom { .. } | Command::Layout(_) | Command::RotateView(_) => Self::Lays,
            _ => Self::From(open.map(|open| open.page_index)),
        }
    }

    /// Whether a scroll that moved `open` is over once the command has been carried out.
    fn ends_a_scroll(self, open: &Open) -> bool {
        match self {
            Self::Scroll => false,
            Self::Lays => true,
            Self::From(page) => page != Some(open.page_index),
        }
    }
}

/// Whether the read of `ahead` would run beside a read made in place, for nothing: `open`, the
/// document `id` whose pages are about to be read there, has its page among them or no longer wants
/// it.
pub(super) fn runs_beside(
    ahead: &AheadOut,
    id: DocumentId,
    open: &Open,
    window: ((u32, u32), f32),
) -> bool {
    open.on(ahead.page).is_some() || !still_wanted(ahead, Some(id), Some(open), window)
}

/// Whether the read of `ahead` is still a read of the page as it would be read now, and that page
/// one the reader is about to need: on the screen and waiting for its read, or among those
/// [`Viewer::wanted_ahead`] names. `window` is the viewport and the display's scale.
///
/// **A page on its way is asked whether a zoom or a resize changed its size, and not whether the page
/// in front has another one** (ADR 10404): a scroll into a page of another size changes how large
/// every page is drawn, and nearly no page depends on that. **A page that has arrived is not asked at
/// all**: its read is what the screen waits for, and [`Viewer::anticipated`] places again, or has read
/// again, the few whose marks were made for another size.
fn still_wanted(
    ahead: &AheadOut,
    focused: Option<DocumentId>,
    open: Option<&Open>,
    window: ((u32, u32), f32),
) -> bool {
    let (viewport, scale) = window;
    open.is_some_and(|open| {
        focused == Some(ahead.id)
            && Arc::ptr_eq(&open.document, &ahead.document)
            && open.ink == ahead.under.ink
            && open.on(ahead.page).map_or_else(
                || {
                    open.magnification_of(ahead.size, viewport, scale) == ahead.fitted
                        && Viewer::wanted_ahead(open, window).contains(&ahead.page)
                },
                |on_screen| on_screen.interpreted.is_none(),
            )
    })
}

/// Whether `page` is to be read ahead: nothing kept of it is of use when the view reaches it, and no
/// host has said to leave it out.
fn is_to_be_read(open: &Open, page: usize, (viewport, scale): ((u32, u32), f32)) -> bool {
    !open.not_ahead.contains(&page)
        && !open.kept.holds(page, open.ink, || {
            reached_at(open, page, (viewport, scale)).map(|device| device / scale)
        })
}

/// How large `page`, which is not on the screen, will be drawn when the view reaches it, in device
/// pixels per user space unit.
fn reached_at(open: &Open, page: usize, (viewport, scale): ((u32, u32), f32)) -> Option<f32> {
    let current = crate::layout::current_when_reached(open, page, viewport, scale);
    open.magnification_at(current, viewport, scale)
}

/// The page the reader comes to next, to be read on a thread of the host's
/// ([`Viewer::read_ahead`]).
#[derive(Debug)]
pub struct ReadAhead {
    id: DocumentId,
    page: usize,
    object: pdf_model::Page,
    document: Arc<pdf_syntax::Document>,
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    references: Arc<pdf_model::reference::Supply>,
    under: ReadUnder,
    speculation: Speculation,
    parts: Parts,
}

/// The page of a read ahead, come onto the screen before the read has ended
/// ([`Viewer::read_ahead_arrived`]).
#[derive(Debug)]
pub struct Arrived {
    /// Which page it is, counted from zero.
    pub page: usize,
    /// Where its first frame will be drawn, as [`crate::ReadOut::foreseen`] foretells a turn's.
    pub foreseen: Option<Foreseen>,
    /// The list as far as it is read, and the rest as it comes: what a drawing beside the read is
    /// made from, and what [`Viewer::anticipated`] is told the finished list by.
    pub parts: Parts,
}

/// What a [`ReadAhead`] read, for [`Viewer::read_ahead_done`].
pub struct AheadRead {
    id: DocumentId,
    page: usize,
    document: Arc<pdf_syntax::Document>,
    read: crate::open::Read,
    under: ReadUnder,
    speculation: Speculation,
}

impl std::fmt::Debug for AheadRead {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AheadRead")
            .field("id", &self.id)
            .field("page", &self.page)
            .field("cancelled", &self.speculation.is_cancelled())
            .finish_non_exhaustive()
    }
}

impl ReadAhead {
    /// Reads the page, on whatever thread the host runs this on, under the speculation a command
    /// that no longer wants the page cancels.
    #[must_use]
    pub fn read(&self) -> AheadRead {
        let read = self.speculation.during(|| {
            self.parts.during(|| {
                crate::open::first_read(
                    &self.document,
                    self.object.clone(),
                    &self.view,
                    &self.fonts,
                    &self.references,
                    crate::open::Look::Whole,
                )
            })
        });
        AheadRead {
            id: self.id,
            page: self.page,
            document: Arc::clone(&self.document),
            read,
            under: self.under,
            speculation: self.speculation.clone(),
        }
    }

    /// Whether the read was cancelled, so that what it returns is dropped.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.speculation.is_cancelled()
    }

    /// The page it reads, from zero.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }
}

impl AheadRead {
    /// Whether the read was cancelled, in which case [`Viewer::read_ahead_done`] drops it.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.speculation.is_cancelled()
    }

    /// The page it read, from zero.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// The read as one the screen waits for, for [`Viewer::anticipated`]: what a host makes of it
    /// once [`Viewer::read_ahead_arrived`] has answered.
    #[must_use]
    pub fn arrived(self) -> Anticipated {
        let stopped = self.speculation.is_cancelled();
        Anticipated::of_a_read_ahead(
            self.id,
            self.page,
            self.document,
            (self.read, stopped),
            self.under,
        )
    }
}

impl Viewer {
    /// The page the reader of the focused document comes to next, handed out to be read on a
    /// thread of the host's while the reader looks at this one (`doc/questions/A1203` and `A2806`,
    /// ADRs 4227 and 10246): the page after the arrangement, or the page before it where a scroll
    /// up a continuous one is what moved the view last.
    ///
    /// **Asked when the host is idle, and while it scrolls** ([`Self::is_scrolling`]). A host calls
    /// this once nothing is queued and the frame in front has gone up, and after each frame of a
    /// scroll; it runs [`ReadAhead::read`] on a thread of its own and hands the result to
    /// [`Self::read_ahead_done`]. A command that leaves the page wanted lets the read run; any other
    /// cancels it, and its result is then dropped. Where the view reaches the page before the read
    /// has ended, [`Self::read_ahead_arrived`] makes it the read the screen waits for.
    ///
    /// `None` — nothing to read — where:
    /// - **a page of the arrangement has not been presented**: every page on the screen is
    ///   interpreted as it stands, its frame answered and none outstanding. So nothing of this
    ///   runs before page one is up, and page one pays nothing for it;
    /// - a read ahead or a turn's read ([`Self::read_out`]) is already out;
    /// - the document memo's budget is zero (`Command::MemoBudget`): the host keeps nothing
    ///   across pages, and a page read ahead is a page kept;
    /// - the arrangement shows the last page, or every page of the next spread is already kept and
    ///   current;
    /// - the page was read ahead beside these same pages and did not fit the budget;
    /// - a host said the page is not to be read ahead ([`Self::read_nothing_ahead_of`]);
    /// - the page will be drawn at another size than the page in front, and §8.11.4.5 switches a layer
    ///   between the two: what is read before the switch is of no use after it.
    ///
    /// **It is read for the size it will be drawn at when the view reaches it** (ADR 10404), which is
    /// another than that of the page in front where the window is fitted to pages of several sizes.
    ///
    /// **One page at a time, of the next spread.** Under a one-page arrangement that is the next
    /// page; under Table 29's two-page arrangements it is the first page of the next spread not
    /// yet read, so a host that asks again once a read is in gets the spread's second page
    /// (ADR 4245).
    pub fn read_ahead(&mut self) -> Option<ReadAhead> {
        if self.ahead.is_some() || self.out.is_some() {
            return None;
        }
        let id = self.focused?;
        let open = self.documents.get(&id)?;
        let presented = !open.on_screen.is_empty()
            && open.on_screen.iter().all(|on_screen| {
                on_screen.interpreted.is_some()
                    && on_screen.behind.is_none()
                    && on_screen.shown.is_some()
                    && on_screen.pending.is_none()
            });
        if !presented || open.fonts.memo_budget() == 0 {
            return None;
        }
        let window = (self.viewport, self.scale);
        let page = Self::wanted_ahead(open, window)
            .into_iter()
            .find(|&page| is_to_be_read(open, page, window))
            .filter(|&page| !open.kept.had_no_room_for(page))?;
        let reached_at = reached_at(open, page, window)?;
        let mut view = open.view.clone();
        let told = tell_the_size(
            &mut view,
            (open.zoom, open.layout),
            Some(reached_at),
            self.scale,
        );
        if told.supersedes_ink() {
            return None;
        }
        let object = open.page(page)?;
        let size = pdf_model::content::displayed_size(&object);
        let serial = self.next_out;
        let under = ReadUnder::now(open, &view, serial);
        let speculation = Speculation::new();
        let parts = Parts::new();
        let read = ReadAhead {
            id,
            page,
            object,
            document: Arc::clone(&open.document),
            view,
            fonts: Arc::clone(&open.fonts),
            references: Arc::clone(&open.references),
            under,
            speculation: speculation.clone(),
            parts: parts.clone(),
        };
        self.ahead = Some(AheadOut {
            id,
            document: Arc::clone(&open.document),
            page,
            size,
            fitted: open.magnification_of(size, self.viewport, self.scale),
            under,
            speculation,
            parts,
        });
        self.next_out = serial.wrapping_add(1);
        Some(read)
    }

    /// Leaves `pages` of the document in front out of every read ahead from now on, in place of the
    /// pages said before: each is read only when the view comes to it.
    ///
    /// For a host whose worker a page ended while it was read (ADR 10406): a page nobody has gone to
    /// may cost one worker and not one after every restart. A read ahead of one of them that is out
    /// is cancelled.
    pub fn read_nothing_ahead_of(&mut self, pages: &[usize]) {
        let Some(open) = self.focused_mut() else {
            return;
        };
        if open.not_ahead != pages {
            open.not_ahead = pages.to_vec();
        }
        if self
            .ahead
            .as_ref()
            .is_some_and(|ahead| pages.contains(&ahead.page))
        {
            self.cancel_read_ahead();
        }
    }

    /// Whether a scroll over a continuous arrangement is what moved the view last: when a host asks
    /// for the next [`Self::read_ahead`] without waiting for its loop to rest (`doc/questions/A2806`).
    #[must_use]
    pub fn is_scrolling(&self) -> bool {
        self.focused()
            .is_some_and(|open| open.travel.is_some() && crate::layout::continuous(open.layout))
    }

    /// Makes the read ahead that is out the read the screen waits for, where the view has reached its
    /// page before it ended: a [`Self::handle_unread`] turned to the page or scrolled onto it
    /// (`doc/questions/A2806`, ADR 10247).
    ///
    /// **From here it is a read [`Self::read_out`] handed out**: no command cancels it, no `settle`
    /// reads its page a second time, and the host gives what it reads to [`Self::anticipated`], as
    /// [`AheadRead::arrived`]. Stopping it to begin the same page again would cost the person the part
    /// that is already read. `viewport` and `scale` are [`Self::read_out`]'s, for the frame foretold.
    ///
    /// `None` where no read ahead is out, where its page is not on the screen or is read already, and
    /// where another read is out; the host then asks [`Self::read_out`], which cancels a read ahead a
    /// host has lost, so that two never run at once.
    pub fn read_ahead_arrived(&mut self, viewport: (u32, u32), scale: f32) -> Option<Arrived> {
        if self.out.is_some() {
            return None;
        }
        let budget = self.raster_budget();
        let (page, foreseen, of) = {
            let ahead = self.ahead.as_ref()?;
            let open = self.focused()?;
            if open.on(ahead.page).is_none()
                || !still_wanted(ahead, self.focused, Some(open), (self.viewport, self.scale))
            {
                return None;
            }
            (
                ahead.page,
                Foreseen::of(open, ahead.page, (viewport, scale), budget),
                Arc::clone(&open.document),
            )
        };
        let ahead = self.ahead.take()?;
        self.out = Some(Out::of(
            (ahead.id, of),
            vec![page],
            ahead.under,
            ahead.speculation,
        ));
        Some(Arrived {
            page,
            foreseen,
            parts: ahead.parts,
        })
    }

    /// Cancels the read ahead that is out where `command` does not spare it, before the command is
    /// carried out.
    pub(super) fn mind_the_read_ahead_before(&mut self, command: &Command) {
        if !spares_the_read(command) {
            self.cancel_read_ahead();
        }
    }

    /// Forgets which way a scroll went, where the command just carried out moved the view another
    /// way (`moves`), and cancels the read ahead that is out where the view as it now stands does not
    /// want it.
    pub(super) fn mind_the_read_ahead(&mut self, moves: Moves) {
        if let Some(open) = self.focused_mut()
            && moves.ends_a_scroll(open)
        {
            open.travel = None;
        }
        if let Some(ahead) = &self.ahead
            && !still_wanted(
                ahead,
                self.focused,
                self.documents.get(&ahead.id),
                (self.viewport, self.scale),
            )
        {
            self.cancel_read_ahead();
        }
    }

    /// Stops the read ahead that is out, without a command, and says whether one was: what it
    /// returns is then dropped by [`Self::read_ahead_done`]. For a host that has a reason to stop
    /// it other than input — the confined worker's host, whose cancel crosses as a message of its
    /// own (ADR 4244). A command that no longer wants the page stops it as well ([`Self::handle`]).
    pub fn cancel_read_ahead(&mut self) -> bool {
        self.ahead.take().inspect(AheadOut::cancel).is_some()
    }

    /// Takes in what a [`ReadAhead`] read, and says whether the page is now kept.
    ///
    /// Dropped — `false` — where a command cancelled it since it was handed out, where the document
    /// is no longer the one it read or its ink has moved, where the page has arrived on the screen
    /// meanwhile, and where it does not fit the memo's budget beside the page just left (ADR 4228).
    pub fn read_ahead_done(&mut self, read: AheadRead) -> bool {
        if self
            .ahead
            .as_ref()
            .is_none_or(|out| out.under.serial != read.under.serial)
        {
            return false;
        }
        self.ahead = None;
        if read.speculation.is_cancelled() {
            return false;
        }
        let window = (self.viewport, self.scale);
        let Some(open) = self.documents.get_mut(&read.id) else {
            return false;
        };
        if !Arc::ptr_eq(&open.document, &read.document)
            || open.ink != read.under.ink
            || open.on(read.page).is_some()
        {
            return false;
        }
        let budget = open.kept_budget();
        let spread = Self::wanted_ahead(open, window);
        open.kept.read_ahead(
            KeptPage::ahead(
                read.page,
                read.read,
                read.under.ink,
                read.under.magnification,
            ),
            &spread,
            budget,
        )
    }

    /// The pages the reader comes to next, which is what a read ahead is of: the row after the last
    /// page on the screen, or the row before the first where a scroll up a continuous arrangement
    /// moved the view last (`doc/questions/A2806`).
    ///
    /// **Where that row above was left and is still kept, the row below again**, so that somebody who
    /// scrolls back a little has the page after this one read as ADR 4227 has it. Where the row above
    /// was itself read ahead, nothing more: one page is read ahead of the reader at a time.
    fn wanted_ahead(open: &Open, window: ((u32, u32), f32)) -> Vec<usize> {
        let pages = || open.on_screen.iter().map(|on_screen| on_screen.page);
        let row = |page: usize| crate::layout::row_of(open.layout, page);
        let pages_in = |row: usize| crate::layout::pages_in(open.layout, row, open.page_count);
        if open.travel == Some(Travel::Up)
            && crate::layout::continuous(open.layout)
            && let Some(above) = pages().min().and_then(|first| row(first).checked_sub(1))
        {
            let above = pages_in(above);
            if above
                .iter()
                .any(|&page| open.kept.holds_ahead(page) || is_to_be_read(open, page, window))
            {
                return above;
            }
        }
        pages()
            .max()
            .map_or_default(|last| pages_in(row(last).saturating_add(1)))
    }

    /// Gives the memo the room a page just read has taken in it, from the pages left before the
    /// spread just left (ADR 10138). One lock of the memo per read of a page.
    pub(super) fn yield_to_the_memo(open: &mut Open) {
        let budget = open.kept_budget();
        open.kept.fit_earlier(budget);
    }

    /// Puts back every page the arrangement brings on that is kept and still current: the page
    /// read ahead through [`Self::install`], as a read made now would be installed, and the page
    /// left as it stood, saying its own reports again as a page read again says them. One whose
    /// annotations §12.5.3 places by the magnification, and which was read for another, has them placed
    /// again from what was kept of it, as a zoom has them on the screen (ADR 10405).
    pub(super) fn bring_back_kept(open: &mut Open, id: DocumentId, events: &mut Vec<Event>) {
        let (ink, magnification) = (open.ink, open.view.magnification());
        for index in 0..open.on_screen.len() {
            let Some(on_screen) = open.on_screen.get(index) else {
                continue;
            };
            if on_screen.interpreted.is_some() {
                continue;
            }
            let page = on_screen.page;
            let Some(kept) = open.kept.take(page, ink, magnification) else {
                continue;
            };
            if !kept.answers(ink, magnification) {
                if let Some((object, replaceable)) = kept.into_placed_again() {
                    let on_screen = &mut open.on_screen[index];
                    on_screen.object = object;
                    on_screen.replaceable = Some(replaceable);
                    if let Some(read) = crate::open::interpret_to_draw(open, page) {
                        Self::install(open, id, index, read, events);
                    }
                }
                continue;
            }
            match kept.held {
                Held::Ahead(read) => {
                    Self::install(open, id, index, read, events);
                }
                Held::Left {
                    interpreted,
                    replaceable,
                    object,
                } => {
                    let own = interpreted
                        .reports
                        .get(..interpreted.own_reports)
                        .unwrap_or_default();
                    if !own.is_empty() {
                        events.push(Event::Reported {
                            document: id,
                            page: Some(page),
                            notes: own.to_vec(),
                        });
                    }
                    open.revision = open.revision.saturating_add(1);
                    let revision = open.revision;
                    let on_screen = &mut open.on_screen[index];
                    on_screen.object = object;
                    on_screen.revision = revision;
                    if replaceable.is_some() {
                        on_screen.replaceable = replaceable;
                    }
                    on_screen.interpreted = Some(interpreted);
                }
            }
        }
    }

    /// Keeps the interpreted pages the arrangement let go of: as many of the last of them in page
    /// order as a row of the arrangement holds standing as the spread just left (ADR 4245), and
    /// the pages left before them behind it, while the budget has room (ADR 10138).
    ///
    /// **What it buys and what it costs.** A column of twelve pages scrolled to its end and back
    /// reads on 0 ticks of the way back, where keeping one spread read on ten
    /// (`tests/read_ahead.rs`); the cost is memory, never past the figure the host stated for the
    /// memo and these together.
    ///
    /// A page that left while it was shown as an older state of the document had it is not kept (ADR
    /// 10181): a page brought back is a page read, and that one was not.
    pub(super) fn keep_what_left(open: &mut Open, left: Vec<OnScreen>) {
        let (ink, magnification) = (open.ink, open.view.magnification());
        let budget = open.kept_budget();
        let kept: Vec<KeptPage> = left
            .into_iter()
            .filter(|on_screen| on_screen.behind.is_none())
            .filter_map(|on_screen| {
                let OnScreen {
                    page,
                    object,
                    interpreted,
                    replaceable,
                    ..
                } = on_screen;
                interpreted.map(|interpreted| {
                    // The content half of a page a person worked in is a second copy of its list,
                    // which the budget is not charged for: it goes with the page, and is kept only
                    // where a zoom has a use for it.
                    let replaceable = replaceable.filter(|_| interpreted.view_dependent);
                    KeptPage::left(page, (interpreted, replaceable, object), ink, magnification)
                })
            })
            .collect();
        if !kept.is_empty() {
            open.kept
                .leave(kept, crate::layout::columns(open.layout), budget);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::{DocumentId, Viewer};
    use crate::command::{Command, PageTarget, Rendered};
    use crate::event::Event;

    /// `pages` pages of the same size, each with the same few marks on it, so that every one is
    /// charged the same.
    fn alike(pages: usize) -> Vec<u8> {
        let kids: Vec<String> = (0..pages)
            .map(|page| format!("{} 0 R", page.saturating_add(4)))
            .collect();
        let content = "0 0 10 10 re f ".repeat(200);
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!(
                "<< /Type /Pages /Count {pages} /Kids [{}] >>",
                kids.join(" ")
            ),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        objects.extend((0..pages).map(|_| {
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 3 0 R >>".to_owned()
        }));
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let (xref, size) = (out.len(), objects.len().saturating_add(1));
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        out.into_bytes()
    }

    /// Handles `command` and says every frame it asked for went up.
    fn shown(viewer: &mut Viewer, command: Command) {
        let mut owed: Vec<Event> = viewer.handle(command).collect();
        while let Some(event) = owed.pop() {
            if let Event::NeedsRender(request) = event {
                owed.extend(viewer.handle(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Presented,
                }));
            }
        }
    }

    /// The pages kept, under the ink and magnification the view stands at.
    fn kept(viewer: &Viewer) -> Vec<usize> {
        let open = &viewer.documents[&DocumentId(1)];
        (0..open.page_count)
            .filter(|&page| {
                open.kept
                    .holds(page, open.ink, || open.view.magnification())
            })
            .collect()
    }

    /// Under a budget of three pages, the three left last are kept and the ones before them are
    /// not; a page read ahead takes the place of the one left longest ago and never of the page
    /// just left; and a budget lowered to one page keeps the page just left (ADR 10138).
    #[test]
    fn the_pages_left_earlier_are_the_first_to_go() {
        let mut viewer = Viewer::new(100, 100, 1.0);
        shown(
            &mut viewer,
            Command::Open {
                id: DocumentId(1),
                bytes: alike(9).into(),
                password: None,
                fragment: None,
            },
        );
        let page = viewer.documents[&DocumentId(1)]
            .on_screen
            .iter()
            .find_map(|on_screen| on_screen.interpreted.as_ref())
            .expect("page one is read")
            .bytes;
        assert!(page > 0, "a page with marks on it is charged for");
        let budget = page.saturating_mul(3);
        shown(&mut viewer, Command::MemoBudget(budget));
        for _ in 0..5 {
            shown(&mut viewer, Command::GoTo(PageTarget::Next));
        }
        assert_eq!(kept(&viewer), [2, 3, 4], "the three pages left last");

        let ahead = viewer.read_ahead().expect("the page after the one shown");
        assert_eq!(ahead.page(), 6);
        assert!(viewer.read_ahead_done(ahead.read()), "kept");
        assert_eq!(kept(&viewer), [3, 4, 6], "in place of the longest left");
        assert!(viewer.documents[&DocumentId(1)].kept.charge() <= budget);

        shown(&mut viewer, Command::MemoBudget(page));
        assert_eq!(kept(&viewer), [4], "the page just left goes last");
    }

    /// **What the read ahead costs somebody who looks at one page and no other**, counted: one read
    /// of one page, whose operators are those of the page looked at where the two are alike, and that
    /// one page's list held within the memo's budget. However long they look, and whatever they do that
    /// moves the view nowhere else, it is paid once (review 3367's C09, ADR 10405).
    #[test]
    fn a_reader_of_one_page_pays_for_one_page_more_and_once() {
        let mut viewer = Viewer::new(100, 100, 1.0);
        let counted = |act: &mut dyn FnMut()| {
            let progress = pdf_model::progress::Progress::new();
            progress.watch(act);
            progress.read().operators
        };
        let front = counted(&mut || {
            shown(
                &mut viewer,
                Command::Open {
                    id: DocumentId(1),
                    bytes: alike(9).into(),
                    password: None,
                    fragment: None,
                },
            );
        });
        let page = viewer.documents[&DocumentId(1)]
            .on_screen
            .iter()
            .find_map(|on_screen| on_screen.interpreted.as_ref())
            .expect("page one is read")
            .bytes;
        let (mut reads, mut operators) = (0, 0);
        for at in 0..100_u16 {
            if let Some(ahead) = viewer.read_ahead() {
                reads += 1;
                operators += counted(&mut || {
                    assert!(viewer.read_ahead_done(ahead.read()));
                });
            }
            shown(
                &mut viewer,
                Command::Pointer {
                    at: (f32::from(at), 50.0),
                    action: crate::command::PointerAction::Moved,
                },
            );
            shown(&mut viewer, Command::Tick { millis: 16 });
        }
        let held = viewer.documents[&DocumentId(1)].kept.charge();
        println!("one page looked at: {reads} read, {operators} operators, {held} bytes held");
        assert!(front > 0 && page > 0);
        assert_eq!((reads, operators, held), (1, front, page));
    }
}
