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
    ///   interpreted as it stands, its frame answered and none outstanding. So nothing of this
    ///   runs before page one is up, and page one pays nothing for it;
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
                    && on_screen.behind.is_none()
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

    /// Gives the memo the room a page just read has taken in it, from the pages left before the
    /// spread just left (ADR 10138). One lock of the memo per read of a page.
    pub(super) fn yield_to_the_memo(open: &mut Open) {
        let budget = open.kept_budget();
        open.kept.fit_earlier(budget);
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
            .filter(|&page| open.kept.holds(page, open.ink, open.view.magnification()))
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
}
