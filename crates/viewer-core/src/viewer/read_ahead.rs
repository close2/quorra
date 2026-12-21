//! The next page read while the reader looks at this one, and the page just left kept, so that a
//! turn either way finds its page read (`doc/questions/A1203`, ADRs 4227 and 4228).
//!
//! **The owner's conditions, each a line below.** The read starts only after the page in front
//! has been presented ([`Viewer::read_ahead`] hands nothing out before), so page one pays nothing
//! of it. It runs on a thread of the host's — the core spawns nothing (rule 4). Any command
//! cancels it ([`Viewer::handle`]), at the interpreter's next periodic check
//! ([`pdf_model::progress::Speculation`]). What it reads is kept within the document memo's budget
//! and behind the page just left ([`crate::open::kept`]), and its claim on the memo evicts nothing
//! ([`pdf_model::progress::Speculation`]'s second rule).

use std::sync::Arc;

use pdf_model::progress::Speculation;

use super::{DocumentId, Viewer};
use crate::event::Event;
use crate::open::kept::{Held, KeptPage};
use crate::open::{OnScreen, Open};

/// The read a host has out ([`Viewer::read_ahead`]): which page, and the handle that cancels it.
#[derive(Debug)]
pub(super) struct AheadOut {
    /// Its serial, which the read carries back.
    serial: u64,
    /// The cancel shared with the read.
    speculation: Speculation,
}

impl AheadOut {
    /// Stops the read at its next check; whatever it returns is then dropped.
    pub(super) fn cancel(&self) {
        self.speculation.cancel();
    }
}

/// The page after the arrangement, to be read on a thread of the host's while nothing is asked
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
    ink: u64,
    serial: u64,
    speculation: Speculation,
}

/// What a [`ReadAhead`] read, for [`Viewer::read_ahead_done`].
pub struct AheadRead {
    id: DocumentId,
    page: usize,
    document: Arc<pdf_syntax::Document>,
    read: crate::open::Read,
    ink: u64,
    magnification: Option<f32>,
    serial: u64,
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
    /// Reads the page, on whatever thread the host runs this on, under the speculation the next
    /// command cancels.
    #[must_use]
    pub fn read(&self) -> AheadRead {
        let read = self.speculation.during(|| {
            crate::open::first_read(
                &self.document,
                self.object.clone(),
                &self.view,
                &self.fonts,
                &self.references,
            )
        });
        AheadRead {
            id: self.id,
            page: self.page,
            document: Arc::clone(&self.document),
            read,
            ink: self.ink,
            magnification: self.view.magnification(),
            serial: self.serial,
            speculation: self.speculation.clone(),
        }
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
}

impl Viewer {
    /// The page after the focused document's arrangement, handed out to be read on a thread of
    /// the host's while the reader looks at this one (`doc/questions/A1203`, ADR 4227).
    ///
    /// **Asked when the host is idle, and only then.** A host calls this once nothing is queued
    /// and the frame in front has gone up; it runs [`ReadAhead::read`] on a thread of its own and
    /// hands the result to [`Self::read_ahead_done`]. The next [`Self::handle`] cancels the read,
    /// whatever the command, and its result is then dropped: a person's input never waits behind
    /// a page nobody asked for.
    ///
    /// `None` — nothing to read — where:
    /// - **a page of the arrangement has not been presented**: every page on the screen is
    ///   interpreted, its frame answered and none outstanding. So nothing of this runs before
    ///   page one is up, and page one pays nothing for it;
    /// - a read ahead or a turn's read ([`Self::read_out`]) is already out;
    /// - the document memo's budget is zero (`Command::MemoBudget`): the host keeps nothing
    ///   across pages, and a page read ahead is a page kept;
    /// - the arrangement shows the last page, or every page of the next spread is already kept and
    ///   current.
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
                    && on_screen.shown.is_some()
                    && on_screen.pending.is_none()
            });
        if !presented || open.fonts.memo_budget() == 0 {
            return None;
        }
        let page = Self::next_spread(open)
            .into_iter()
            .find(|&page| !open.kept.holds(page, open.ink, open.view.magnification()))?;
        let object = open.page(page)?;
        let serial = self.next_out;
        let speculation = Speculation::new();
        let read = ReadAhead {
            id,
            page,
            object,
            document: Arc::clone(&open.document),
            view: open.view.clone(),
            fonts: Arc::clone(&open.fonts),
            references: Arc::clone(&open.references),
            ink: open.ink,
            serial,
            speculation: speculation.clone(),
        };
        self.next_out = serial.wrapping_add(1);
        self.ahead = Some(AheadOut {
            serial,
            speculation,
        });
        Some(read)
    }

    /// Stops the read ahead that is out, without a command, and says whether one was: what it
    /// returns is then dropped by [`Self::read_ahead_done`]. For a host that has a reason to stop
    /// it other than input — the confined worker's host, whose cancel crosses as a message of its
    /// own (ADR 4244). Any command stops it as well ([`Self::handle`]).
    pub fn cancel_read_ahead(&mut self) -> bool {
        self.ahead.take().inspect(AheadOut::cancel).is_some()
    }

    /// Takes in what a [`ReadAhead`] read, and says whether the page is now kept.
    ///
    /// Dropped — `false` — where a command came in since it was handed out (the command cancelled
    /// it), where the document is no longer the one it read or its ink has moved, where the page
    /// has arrived on the screen meanwhile, and where it does not fit the memo's budget beside the
    /// page just left (ADR 4228).
    pub fn read_ahead_done(&mut self, read: AheadRead) -> bool {
        if self
            .ahead
            .as_ref()
            .is_none_or(|out| out.serial != read.serial)
        {
            return false;
        }
        self.ahead = None;
        if read.speculation.is_cancelled() {
            return false;
        }
        let Some(open) = self.documents.get_mut(&read.id) else {
            return false;
        };
        if !Arc::ptr_eq(&open.document, &read.document)
            || open.ink != read.ink
            || open.on(read.page).is_some()
        {
            return false;
        }
        let budget = open.kept_budget();
        let spread = Self::next_spread(open);
        open.kept.read_ahead(
            KeptPage::ahead(read.page, read.read, read.ink, read.magnification),
            &spread,
            budget,
        )
    }

    /// The pages of the row after the last page on the screen: what a turn forward brings on.
    fn next_spread(open: &Open) -> Vec<usize> {
        open.on_screen
            .iter()
            .map(|on_screen| on_screen.page)
            .max()
            .map_or_default(|last| {
                crate::layout::pages_in(
                    open.layout,
                    crate::layout::row_of(open.layout, last).saturating_add(1),
                    open.page_count,
                )
            })
    }

    /// Puts back every page the arrangement brings on that is kept and still current: the page
    /// read ahead through [`Self::install`], as a read made now would be installed, and the page
    /// left as it stood, saying its own reports again as a page read again says them.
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

    /// Keeps the interpreted pages the arrangement let go of, as many of the last of them in page
    /// order as a row of the arrangement holds, standing as the spread just left (ADR 4245).
    pub(super) fn keep_what_left(open: &mut Open, left: Vec<OnScreen>) {
        let (ink, magnification) = (open.ink, open.view.magnification());
        let budget = open.kept_budget();
        let kept: Vec<KeptPage> = left
            .into_iter()
            .filter_map(|on_screen| {
                let OnScreen {
                    page,
                    object,
                    interpreted,
                    replaceable,
                    ..
                } = on_screen;
                interpreted.map(|interpreted| {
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
