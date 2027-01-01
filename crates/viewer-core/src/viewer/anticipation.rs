//! Page one drawn from the document's first bytes before the rest is read, and the handles that
//! carry that work to another thread.

use std::sync::Arc;

use pdf_model::progress::Speculation;
use pdf_render::{DisplayList, TargetSpec};

use super::{DocumentId, Viewer};
#[cfg(doc)]
use crate::RenderRequest;
use crate::command::Command;
use crate::event::Event;
use crate::open::kept::KeptPage;
use crate::open::{Open, Report};

impl Viewer {
    /// What the focused document still has to read that page one does not need, for a host to
    /// run on a thread of its own.
    ///
    /// **The launch path's third overlap** (ADR 1543). [`Command::Open`] no longer reads
    /// §12.3.3's outline or places §7.7.3's whole page tree — together 100.6 M of the 185.1 M
    /// instructions ISO 32000-2's open executed — so the opening [`Event::PageChanged`] names no
    /// section unless they are already read. A host takes this once it has asked for page one,
    /// calls [`crate::Preparation::run`] on any thread, and hands the result to
    /// [`Self::prepared`]; the core spawns nothing and blocks on nothing (rule 4). `None` where
    /// there is nothing to read: no document, or both already read.
    ///
    /// The document in front, or one behind it that waits for its report or for its files
    /// ([`Self::wants_a_preparation`]).
    #[must_use]
    pub fn preparation(&self) -> Option<crate::Preparation> {
        let of = |id: DocumentId| self.documents.get(&id)?.preparation(id, &self.trust);
        self.focused.and_then(of).or_else(|| {
            let waits =
                |(id, open): (&DocumentId, &Open)| open.waits_for_a_preparation().then_some(*id);
            self.documents.iter().find_map(waits).and_then(of)
        })
    }

    /// Whether a step of a search leaves a page alone while this host reads it ([`Self::read_out`]):
    /// it then says how many pages remain and has read none, and the step after the page's end finds it
    /// read (ADR 10620).
    ///
    /// Off until a host says so, and then such a step reads the page a second time in place. A host
    /// that says so sends the next step only after it has given the read some time: it would be
    /// answered the same at once.
    pub const fn searches_beside_the_read(&mut self, beside: bool) {
        self.searches_beside = beside;
    }

    /// Whether this host makes the report of a document that is signed, or may have been, on a thread of its own, by running a
    /// [`Self::preparation`] whenever [`Self::wants_a_preparation`] says one is wanted (ADR 10232).
    ///
    /// Off until a host says so, and then [`Command::Report`] and [`Command::Presented`] digest what
    /// the signatures cover before they answer, as a first use does with whatever no preparation
    /// has brought. On, neither digests anything: each says that the signatures are being checked,
    /// and the report is said when it lands, or once its document is in front again.
    pub const fn reports_beside(&mut self, beside: bool) {
        self.reports_beside = beside;
    }

    /// Whether a person waits for a document's report and nothing is making it: a document opened
    /// after the first, or one whose report was made under a trust policy that has changed since. Or
    /// for every file of a document ([`Self::look_at_every_file`]).
    /// A host asks after every command, and runs a [`Self::preparation`] where none of its own is out.
    #[must_use]
    pub fn wants_a_preparation(&self) -> bool {
        self.documents.values().any(Open::waits_for_a_preparation)
    }

    /// A person sees the list of the front document's files: [`crate::Query::Attachments`] is to answer every file it
    /// carries, the ones its other pages, their content and its structure elements name among them
    /// (ISO 32000-2 §14.13), and not only the document's own and those of the page in view.
    ///
    /// That enters every page, so it is a [`Self::preparation`], never begun before the document's
    /// first page was shown, and its answer raises [`Event::AttachmentsChanged`] where it lengthens
    /// the list. Said again it does nothing, so a host says it after every command while the list is
    /// in sight. A document opened from a collection lists the collection's files (ADR 11687).
    pub fn look_at_every_file(&mut self) {
        if let Some(open) = self.focused_mut()
            && open.presented
            && super::answers::collection_frame(open).is_none()
        {
            open.want_every_file();
        }
    }

    /// Whether the front document's report was asked for and is still to be said: what a host that
    /// answers in turns waits for before it answers the next.
    ///
    /// The person was told that its signatures are being checked, unless it names none and an earlier
    /// revision of its file is being asked for one (ADR 10466).
    #[must_use]
    pub fn report_waits(&self) -> bool {
        self.focused().is_some_and(|open| open.report.waits())
    }

    /// Whether the person was told that the front document's signatures are being checked, and has not
    /// been told more: what a window's title names. A document that names no signature is not said to
    /// have one while its earlier revisions are asked, though [`Self::report_waits`] for it too.
    #[must_use]
    pub fn checks_signatures(&self) -> bool {
        self.focused()
            .is_some_and(|open| open.report == Report::Waiting)
    }

    /// Makes here every report a person waits for and nothing is making, for a host that could get
    /// no thread or whose thread ended without an answer; what a first use does with the rest.
    pub fn report_in_place(&mut self) -> impl Iterator<Item = Event> + use<> {
        let mut events = Vec::new();
        for open in self.documents.values() {
            if open.wants_its_report_made() {
                let _ = open.about(&self.trust);
            }
        }
        self.say_the_report_that_waited(&mut events);
        events.into_iter()
    }

    /// Takes in what a [`crate::Preparation`] read, and says the page again with its section.
    ///
    /// An answer for a document no longer open, or for another file opened since under the same
    /// id, is dropped: it names its file as well as its id (trap 104). Where the document is the
    /// one in front and its page has a section, [`Event::PageChanged`] is raised again with it —
    /// the caption the opening announcement could not complete.
    pub fn prepared(&mut self, prepared: crate::Prepared) -> impl Iterator<Item = Event> + use<> {
        let mut events = Vec::new();
        let id = prepared.id;
        let of_the_files = prepared.every_file.is_some();
        let cut = prepared.every_file.as_ref().and_then(|every| every.cut);
        let taken = self
            .documents
            .get_mut(&id)
            .is_some_and(|open| open.prepared(prepared));
        if taken && of_the_files {
            events.push(Event::AttachmentsChanged { document: id });
            if let Some(cut) = cut {
                events.push(Event::Reported {
                    document: id,
                    page: None,
                    notes: vec![cut.said()],
                });
            }
        } else if taken
            && self.focused == Some(id)
            && let Some(open) = self.documents.get(&id)
            && open.section_at(open.page_index, false).is_some()
        {
            self.announce_page_reading(false, &mut events);
        }
        self.say_the_report_that_waited(&mut events);
        events.into_iter()
    }

    /// Interprets the page the focused document stands at, before the host has a viewport.
    ///
    /// **The launch path's second overlap** (ADR 1531). A host that opens its document on a
    /// thread of its own while the graphics device comes up on another (ADR 0182) calls this on
    /// the document's thread, after [`Command::Open`] and any page it was asked to open at; the
    /// first [`Command::Resize`] then finds the page interpreted and asks for its render at once.
    /// Measured on the launch gate's five documents, the interpretation is 0.6 to 18.6 ms that
    /// stood after the device was up and is now inside the time the device takes to come up.
    ///
    /// Nothing here is decided that the first `settle` does not ask again. The page is interpreted
    /// under the view as it stands, with no magnification yet, and `settle` treats it as it treats
    /// any interpretation: dropped by `Open::reinterpret` where the magnification it then learns is
    /// one the page notices (§12.5.3's `NoZoom`), by `Open::stale` where the ink moves, and by the
    /// arrangement where the page is not on the screen at all. So the frame the host draws is the
    /// frame an interpretation at the first resize would have drawn.
    pub fn anticipate(&mut self) -> impl Iterator<Item = Event> + use<> {
        let mut events = Vec::new();
        let delegated = self.delegated;
        if let Some(id) = self.focused
            && let Some(open) = self.documents.get_mut(&id)
        {
            // §6.3.2.2's "unless otherwise instructed" is the host's word, and `settle` carries
            // it into the view before it interprets; carried here too, or a host that delegates
            // its widgets has the page interpreted ahead thrown away by the first `settle` and
            // interpreted again behind the device — what the native windows measured (ADR 1539).
            if open.view.set_widget_appearances(delegated) {
                open.stale();
            }
            let page = open.page_index;
            if open.on(page).is_none()
                && let Some(object) = open.page(page)
            {
                open.on_screen.push(crate::open::OnScreen {
                    page,
                    object,
                    origin: (0.0, 0.0),
                    raster: (0, 0),
                    interpreted: None,
                    replaceable: None,
                    worked_in: false,
                    behind: None,
                    revision: 0,
                    shown: None,
                    frame: None,
                    pending: None,
                    refused: None,
                });
                open.on_screen.sort_by_key(|on_screen| on_screen.page);
            }
            Self::interpret_arranged(open, id, None, &mut events);
        }
        events.into_iter()
    }

    /// Whether a page nobody has seen yet is first read with its slow JPEG 2000 pictures at a coarser
    /// level of their codestream, and shown so while it is read whole (`doc/questions/A2842`, ADR
    /// 10665). Off until a host says so.
    ///
    /// **A host that says so hands out the page's own read**: while [`Self::awaits_a_read`] it asks
    /// [`Self::read_out`], as after an edit made beside a read, and no command it sends meanwhile
    /// reads the page in place. Only [`Self::anticipating`] and [`Self::read_out`] make a first look,
    /// so [`Self::anticipate`], a page read ahead and everything that is not a window's page is
    /// read whole whatever a host says.
    pub const fn takes_a_first_look(&mut self, takes: bool) {
        self.first_look = takes;
    }

    /// [`Self::anticipate`] taken apart, so that a host can draw page one on a thread of its own
    /// while the page is read on another (ADR 1855): the page is set up exactly as `anticipate`
    /// sets it up, and what comes back is the read to run and the target its first frame will be
    /// asked at, both borrowing this viewer. `None` where there is nothing to read — no document,
    /// or a page already interpreted — and then [`Self::anticipate`] is all there is to do.
    ///
    /// **And the same for the page a turn brings on** (ADR 1871): after [`Self::handle_unread`]
    /// the arrangement holds the page unread, and this hands out its read exactly as it hands out
    /// page one's.
    ///
    /// **The core still spawns nothing** (rule 4): [`Reader::read`] runs on whatever thread
    /// the host runs it on, and [`Self::anticipated`] takes what it read in, after which the
    /// viewer is exactly the viewer `anticipate` would have left.
    pub fn anticipating(&mut self) -> Option<Anticipating<'_>> {
        self.set_up_the_read(false)
            .map(|(anticipating, _)| anticipating)
    }

    /// [`Self::anticipating`]'s set-up, with every other unread page of the arrangement named
    /// beside the read where `more` admits them — [`Self::read_out`]'s, for a turn that brings on
    /// more than one page (ADR 2360). Where `more` admits them and the page stands interpreted,
    /// the first unread page of the arrangement is the read (ADR 8365), and where none is unread,
    /// the pages shown as an older state of the document had them (ADR 10181): those have a picture
    /// and an unread one has none. `None` where nothing is to be read, where the read's page or
    /// another unread page holds a replacement (its read is `crate::open::interpret`'s, not the
    /// first read), or where other pages are unread and `more` is false.
    fn set_up_the_read(
        &mut self,
        more: bool,
    ) -> Option<(Anticipating<'_>, Vec<(usize, pdf_model::Page)>)> {
        let delegated = self.delegated;
        let budget = self.raster_budget();
        let id = self.focused?;
        let open = self.documents.get_mut(&id)?;
        if open.view.set_widget_appearances(delegated) {
            open.stale();
        }
        let page = open.page_index;
        if open.on(page).is_none() {
            let object = open.page(page)?;
            open.on_screen.push(crate::open::OnScreen {
                page,
                object,
                origin: (0.0, 0.0),
                raster: (0, 0),
                interpreted: None,
                replaceable: None,
                worked_in: false,
                behind: None,
                revision: 0,
                shown: None,
                frame: None,
                pending: None,
                refused: None,
            });
            open.on_screen.sort_by_key(|on_screen| on_screen.page);
        }
        // A scroll, zoom or resize leaves the page the view stands at where it was, read, and
        // uncovers an unread one beside it: where `more` admits it, the first unread page in page
        // order is the read handed out and drawn beside it, so that such a page leaves the host's
        // thread as a turned-to one does (ADR 8365).
        let unread = |on_screen: &crate::open::OnScreen| on_screen.interpreted.is_none();
        let behind = |on_screen: &crate::open::OnScreen| on_screen.behind.is_some();
        let standing = open.on(page)?;
        // Which pages this read is of: those with no reading, or else those with an older one.
        let wanted: &dyn Fn(&crate::open::OnScreen) -> bool = if unread(standing) {
            &unread
        } else if !more {
            return None;
        } else if open.on_screen.iter().any(unread) {
            &unread
        } else {
            &behind
        };
        let page = if wanted(standing) {
            page
        } else {
            open.on_screen
                .iter()
                .find(|on_screen| wanted(on_screen))?
                .page
        };
        let on_screen = open.on(page)?;
        if on_screen.replaceable.is_some() {
            return None;
        }
        let object = on_screen.object.clone();
        let unseen = |on_screen: &crate::open::OnScreen| {
            on_screen.interpreted.is_none() && on_screen.shown.is_none()
        };
        let look = if self.first_look && open.on_screen.iter().filter(|one| wanted(one)).all(unseen)
        {
            crate::open::Look::First
        } else {
            crate::open::Look::Whole
        };
        let others: Vec<&crate::open::OnScreen> = open
            .on_screen
            .iter()
            .filter(|on_screen| on_screen.page != page && wanted(on_screen))
            .collect();
        if others.iter().any(|other| other.replaceable.is_some()) || (!more && !others.is_empty()) {
            return None;
        }
        let others = others
            .iter()
            .map(|other| (other.page, other.object.clone()))
            .collect();
        Some((
            Anticipating {
                open,
                reader: Reader {
                    id,
                    page,
                    object,
                    document: Arc::clone(&open.document),
                    view: &open.view,
                    fonts: &open.fonts,
                    references: &open.references,
                    look,
                },
                budget,
            },
            others,
        ))
    }

    /// [`Self::anticipating`] for a read the host runs on a thread of its own while this viewer
    /// goes on answering on the host's (ADR 2344): the page a [`Self::handle_unread`] brought on,
    /// handed out as an owned [`ReadOut`] with the target its first frame is foretold at, for a
    /// viewport of `viewport` device pixels at `scale`.
    ///
    /// **Until the read comes back, no `settle` reads the page**, so a command handled in the
    /// meantime — a frame answered, a zoom, a tick — neither reads it a second time on the host's
    /// thread nor asks for it to be drawn; [`Self::anticipated`] takes it in, and
    /// [`Self::read_the_rest`] then asks for its frame. **A page the view uncovers meanwhile is
    /// left unread too** (ADR 10139): the host calls this again once the read is in, before
    /// [`Self::read_the_rest`], and is handed those. The read is of the ink as it stands now, and a
    /// page whose read comes back to other ink is shown as it was read and handed out once more (ADR
    /// 10181).
    ///
    /// **Every page the command brought on unread is handed out**, the page it stands at first and
    /// the rest of the arrangement's unread pages after it in page order, so that a turn of Table
    /// 29's two-page arrangements leaves the host's thread as a single page's does (ADR 2360); the
    /// first is the one foretold and drawn beside its read. **And a page a scroll, zoom or resize
    /// uncovered beside the one the view stands at** (ADR 8365): where that page is already
    /// interpreted, the first unread page in page order is the one foretold. `None` where nothing
    /// is to be read, or where an unread page holds §12.5.3's replacement, whose read is not the
    /// first read; the host then reads as [`Self::anticipate`] does.
    ///
    /// **The core still spawns nothing** (rule 4): the thread is the host's.
    pub fn read_out(&mut self, viewport: (u32, u32), scale: f32) -> Option<ReadOut> {
        // What was put off is asked for here, whatever it comes to.
        if self.puts_off_a_read() {
            self.out = None;
        }
        let serial = self.next_out;
        let stop = Speculation::asked_for();
        let read_out = {
            let (anticipating, more) = self.set_up_the_read(true)?;
            let foreseen = anticipating.foresee(viewport, scale);
            let Anticipating { open, reader, .. } = anticipating;
            ReadOut {
                look: reader.look,
                id: reader.id,
                page: reader.page,
                object: reader.object,
                document: reader.document,
                view: open.view.clone(),
                fonts: Arc::clone(&open.fonts),
                references: Arc::clone(&open.references),
                serial,
                foreseen,
                more,
                ink: open.ink,
                layers: open.view_superseded,
                stop: stop.clone(),
            }
        };
        self.next_out = serial.wrapping_add(1);
        self.out = Some(Out {
            document: read_out.id,
            of: Arc::clone(&read_out.document),
            pages: std::iter::once(read_out.page)
                .chain(read_out.more.iter().map(|&(page, _)| page))
                .collect(),
            serial,
            put_off: false,
            stop: Some(stop),
        });
        // The screen's own read is the one that runs: a read ahead still out is of a page the view
        // has no use for yet, or one its host has lost, and two never run at once (ADR 10246).
        self.cancel_read_ahead();
        Some(read_out)
    }

    /// Whether the read that is out ([`Self::read_out`]) is still of a page the screen waits for. It is
    /// not once the view has gone on to another page, or its document is closed or no longer in front.
    #[must_use]
    pub fn wants_the_read(&self) -> bool {
        self.out.as_ref().is_some_and(|out| {
            self.focused == Some(out.document)
                && self.focused().is_some_and(|open| {
                    out.is_of(out.document, open)
                        && out.pages.iter().any(|&page| {
                            open.on(page).is_some_and(|on_screen| {
                                on_screen.interpreted.is_none() || on_screen.behind.is_some()
                            })
                        })
                })
        })
    }

    /// Lets go of the read that is out: it stops at the interpreter's next periodic check, what it
    /// brings back is dropped, and its pages are to be handed out again where they are on the screen
    /// ([`Self::awaits_a_read`]).
    ///
    /// For a host that turns on without waiting for a page it has left, the confined worker (ADR
    /// 10620). The thread is the host's, and it waits for that one's end before it runs the next
    /// read, so that two never run at once.
    pub fn let_go_of_the_read(&mut self) {
        if let Some(stop) = self.out.take().and_then(|out| out.stop) {
            stop.cancel();
        }
    }

    /// Takes in the read [`Reader::read`] or [`ReadOut::read`] made, as [`Self::anticipate`]
    /// would have, and names the list to `parts` so that a drawer handed it later knows it for
    /// the one it drew.
    ///
    /// A read out ([`Self::read_out`]) is taken in where the page still waits for it, **and no
    /// change since drops it** (ADR 10181). A scroll changes nothing about it, nor does a zoom where
    /// the page has no mark that depends on the magnification (ADR 10139); where §12.5.3's `NoZoom`
    /// makes it depend, its annotations are placed again from the read's own content half. Otherwise
    /// the ink has moved, or the magnification has over a page it marks, and the page goes up as it
    /// was read: a state the document had, and the one a person would have seen had the read ended
    /// before the change. It is behind then ([`Self::is_behind`]), and handed out once more. **Not
    /// where a zoom would then show a mark wrong**: with a layer the magnification switched meanwhile,
    /// or a `NoZoom` mark that cannot be placed again, the reading is of no state the document had at
    /// this size, so it is dropped, the last picture of the page stands and it is read again. A page
    /// that has left the screen is kept off it where the ink still stands (`crate::open::kept`).
    pub fn anticipated(
        &mut self,
        read: Anticipated,
        parts: Option<&pdf_model::progress::Parts>,
    ) -> impl Iterator<Item = Event> + use<> {
        // What was let go before its end is a part of a page, and no page.
        if read.stopped {
            return Vec::new().into_iter();
        }
        self.take_a_whole_read_in(read, parts)
    }

    /// [`Self::anticipated`] of a read that ran to its end.
    fn take_a_whole_read_in(
        &mut self,
        read: Anticipated,
        parts: Option<&pdf_model::progress::Parts>,
    ) -> std::vec::IntoIter<Event> {
        let mut events = Vec::new();
        let Anticipated {
            id,
            page,
            document,
            read,
            out,
            more,
            stopped: _,
        } = read;
        if let Some(read_under) = &out
            && self
                .out
                .as_ref()
                .is_some_and(|out| out.serial == read_under.serial)
        {
            self.out = None;
        }
        let Some(open) = self.documents.get_mut(&id) else {
            return events.into_iter();
        };
        if !Arc::ptr_eq(&open.document, &document) {
            return events.into_iter();
        }
        let ink_moved = out
            .as_ref()
            .is_some_and(|read_under| read_under.ink != open.ink);
        let magnified = out
            .as_ref()
            .is_some_and(|read_under| read_under.magnification != open.view.magnification());
        let superseded = out
            .as_ref()
            .is_some_and(|read_under| read_under.layers != open.view_superseded);
        // The page drawn beside the read first, so that the list named to `parts` is its own.
        let reads = read
            .map(|done| (page, done, true))
            .into_iter()
            .chain(more.into_iter().map(|(page, done)| (page, done, false)));
        for (page, mut done, drawn) in reads {
            let Some(index) = open
                .on_screen
                .iter()
                .position(|on_screen| on_screen.page == page)
            else {
                if let Some(read_under) = &out
                    && !ink_moved
                    && !done.coarse
                {
                    let budget = open.kept_budget();
                    open.kept.came_late(
                        KeptPage::ahead(page, done, read_under.ink, read_under.magnification),
                        budget,
                    );
                }
                continue;
            };
            let on_screen = &mut open.on_screen[index];
            // Read as the document stands since the read was handed out: a kept page brought back.
            if out.is_some()
                && ((on_screen.interpreted.is_some() && on_screen.behind.is_none())
                    || on_screen.replaceable.is_some())
            {
                continue;
            }
            let moved_marks = magnified && done.interpretation.view_dependent;
            if moved_marks && !ink_moved && done.replaceable.is_some() {
                on_screen.object = done.object.clone();
                on_screen.replaceable = done.replaceable.take();
                if let Some(replaced) = crate::open::interpret_to_draw(open, page) {
                    Self::install(open, id, index, replaced, &mut events);
                    continue;
                }
            }
            // What the page was read under, where that is not how the document stands or not all of
            // the page is read.
            let older = ink_moved || moved_marks;
            let behind = (older || done.coarse).then(|| crate::open::Behind {
                ink: out.as_ref().map_or(open.ink, |read_under| read_under.ink),
                fixed: done.interpretation.view_dependent
                    && open.view.any_no_zoom(&open.document, &done.object),
                coarse: done.coarse,
            });
            if superseded || behind.is_some_and(|behind| moved_marks && behind.fixed) {
                open.on_screen[index].is_read_again();
                continue;
            }
            if behind.is_some() {
                // A content half of another state of the document re-places nothing in this one.
                done.replaceable = None;
                open.on_screen[index].replaceable = None;
            }
            let list = Self::install(open, id, index, done, &mut events);
            open.on_screen[index].behind = behind;
            if older {
                // Nor is its text what a search of the document as it stands finds.
                open.readbacks.forget(page);
            }
            if let Some(list) = list
                && drawn
                && let Some(parts) = parts
            {
                parts.keep(&list);
            }
        }
        Self::yield_to_the_memo(open);
        events.into_iter()
    }

    /// Whether the pages on the screen include one that waits for a read of its own: one the view
    /// uncovered while another read was out, one that a magnification changed then took its reading
    /// from (ADRs 10139, 10155), or one shown as an older state of the document had it (ADR 10181).
    /// The host hands it out with [`Self::read_out`].
    #[must_use]
    pub fn awaits_a_read(&self) -> bool {
        self.focused().is_some_and(|open| {
            open.on_screen.iter().any(|on_screen| {
                on_screen.behind.is_some()
                    || (on_screen.interpreted.is_none() && on_screen.revision == 0)
            })
        })
    }

    /// Whether a page on the screen stands at its first look ([`Self::takes_a_first_look`]), its own
    /// read still to come: what a host at rest asks before it rests.
    #[must_use]
    pub fn shows_a_first_look(&self) -> bool {
        self.focused().is_some_and(|open| {
            open.on_screen
                .iter()
                .any(|on_screen| on_screen.behind.is_some_and(|behind| behind.coarse))
        })
    }

    /// Puts off the next read where every page that waits for one is shown as an older state of the
    /// document had it, and answers whether it did (ADR 10192).
    ///
    /// For a host whose loop has other work — a search's next step, a script's timer — which it does
    /// only while no read is out: somebody typing beside a slow page has one page read after another,
    /// and none of that work would ever come round. The host does one round of it and hands the read
    /// out with [`Self::read_out`]. Until then the pages are left as they are, as they are while a read
    /// is out: nothing handled in between reads one in place.
    pub fn put_off_the_read(&mut self) -> bool {
        if self.out.is_some() {
            return self.puts_off_a_read();
        }
        let Some(document) = self.focused else {
            return false;
        };
        if !self.awaits_a_read() || self.awaits_a_first_read() {
            return false;
        }
        let Some(of) = self.focused().map(|open| Arc::clone(&open.document)) else {
            return false;
        };
        self.out = Some(Out {
            document,
            of,
            pages: Vec::new(),
            serial: self.next_out,
            put_off: true,
            stop: None,
        });
        self.next_out = self.next_out.wrapping_add(1);
        true
    }

    /// Whether a read is put off ([`Self::put_off_the_read`]) and has still to be handed out.
    #[must_use]
    pub fn puts_off_a_read(&self) -> bool {
        self.out.as_ref().is_some_and(|out| out.put_off)
    }

    /// Whether a page on the screen that waits for a read ([`Self::awaits_a_read`]) has no picture of
    /// its own to stand until then.
    #[must_use]
    pub fn awaits_a_first_read(&self) -> bool {
        self.focused().is_some_and(|open| {
            open.on_screen
                .iter()
                .any(|on_screen| on_screen.interpreted.is_none() && on_screen.revision == 0)
        })
    }

    /// Whether `page` stands on the screen as it was read under an older state of the document,
    /// because something changed while it was read; the read of it as it stands is out or handed
    /// out next (ADR 10181). A picture of it is not one of the document's ink now, which a host that
    /// retains pictures by the ink asks before it takes a request's for that.
    #[must_use]
    pub fn is_behind(&self, page: usize) -> bool {
        self.focused()
            .and_then(|open| open.on(page))
            .is_some_and(|on_screen| on_screen.behind.is_some())
    }

    /// Whether `page` stands on the screen without the reading a frame of it is drawn from. What a
    /// host still holds of such a page was read for another magnification or another state of the
    /// document, and is not the page (ADR 10155).
    #[must_use]
    pub fn is_unread(&self, page: usize) -> bool {
        self.focused()
            .and_then(|open| open.on(page))
            .is_some_and(|on_screen| on_screen.interpreted.is_none())
    }

    /// The pages on the screen that stand without a reading and have to be read from their content, in
    /// page order: what [`Self::read_the_rest`] reads, for a host that says so before it does.
    #[must_use]
    pub fn unread_pages(&self) -> Vec<usize> {
        self.focused().map_or_default(|open| {
            open.on_screen
                .iter()
                .filter(|on_screen| {
                    on_screen.interpreted.is_none() && on_screen.replaceable.is_none()
                })
                .map(|on_screen| on_screen.page)
                .collect()
        })
    }

    /// [`Self::handle`], with the read of the pages the command brings onto the screen left to the
    /// host, so that a page turn can be drawn while it is read as page one is (ADR 1871).
    ///
    /// Everything the command does is done, in the order `handle` does it, except that the
    /// arrangement's unread pages stay unread and nothing is asked to be drawn of them. The host
    /// then reads the one page through [`Self::anticipating`] and takes it in with
    /// [`Self::anticipated`] — or calls [`Self::anticipate`] where `anticipating` answers `None` —
    /// and ends with [`Self::read_the_rest`], which a host must call: until it does, the pages
    /// the command brought on are neither read nor asked for.
    ///
    /// **The core still spawns nothing** (rule 4), and the read is the one `handle` would have
    /// made: [`Reader::read`] makes the first read `crate::open::interpret` makes of a page with
    /// no replacement, and `anticipating` hands out none for a page that holds one.
    pub fn handle_unread(&mut self, command: Command) -> impl Iterator<Item = Event> + use<> {
        self.unread = true;
        let events: Vec<Event> = self.handle(command).collect();
        self.unread = false;
        events.into_iter()
    }

    /// Reads whatever of the arrangement is still unread and asks for what is to be drawn — the
    /// end of a [`Self::handle_unread`].
    pub fn read_the_rest(&mut self) -> impl Iterator<Item = Event> + use<> {
        let mut events = Vec::new();
        self.settle(&mut events);
        self.say_whether_the_files_moved(&mut events);
        self.say_whether_the_layers_moved(&mut events);
        events.into_iter()
    }

    /// [`Self::read_the_rest`] without the reading: asks for what is to be drawn of the pages
    /// already read and leaves the others unread.
    ///
    /// For a host that has taken a read in while commands wait behind it (ADR 10139): the first of
    /// them is handled next and may take the view elsewhere, so reading what the view uncovered
    /// meanwhile would hold that command up for a page it leaves. A host owes the viewer a
    /// [`Self::read_the_rest`] after it, as after [`Self::handle_unread`].
    pub fn ask_for_what_is_read(&mut self) -> impl Iterator<Item = Event> + use<> {
        self.unread = true;
        let events: Vec<Event> = self.read_the_rest().collect();
        self.unread = false;
        events.into_iter()
    }

    /// Whether a scroll, zoom or resize may be handled while a read is out ([`Self::read_out`]),
    /// rather than wait for it (ADR 10139).
    ///
    /// It may, unless the read will move the view itself once it is in: §12.3.2's destination
    /// whose place on the page is known only from the page's contents, or an occurrence a search
    /// landed on. Those come first in the order the person gave them, and a scroll handled before
    /// them would be undone by them. Nor may it where the read is of a document no longer in
    /// front, whose end hands the one in front no read of its own until then.
    #[must_use]
    pub fn view_moves_beside_the_read(&self) -> bool {
        self.focused()
            .is_none_or(|open| open.pending_views.is_empty() && open.pending_selection.is_none())
            && self.out.as_ref().is_none_or(|out| {
                self.focused
                    .zip(self.focused())
                    .is_some_and(|(id, open)| out.is_of(id, open))
            })
    }
}

impl crate::Preparation {
    /// The document [`Viewer::preparation`] took this for, which a host names when it says
    /// something about the reading — that no thread could be had for it, say.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.id
    }
}

/// Page one's read and its first frame's target, borrowed from the viewer between
/// [`Viewer::anticipating`] and [`Viewer::anticipated`] (ADR 1855).
///
/// Both halves read the document's state and change none of it, so a host may run
/// [`Reader::read`] on one thread while [`Self::foresee`] is asked on another.
#[derive(Debug)]
pub struct Anticipating<'a> {
    open: &'a Open,
    reader: Reader<'a>,
    budget: u64,
}

/// The read half of [`Anticipating`]: what reading the page needs, and nothing of the document's
/// state that it does not.
#[derive(Debug)]
pub struct Reader<'a> {
    id: DocumentId,
    page: usize,
    object: pdf_model::Page,
    document: Arc<pdf_syntax::Document>,
    view: &'a pdf_model::view::ViewState,
    fonts: &'a pdf_model::FontCache,
    references: &'a pdf_model::reference::Supply,
    look: crate::open::Look,
}

/// What [`Reader::read`] read, for [`Viewer::anticipated`].
pub struct Anticipated {
    id: DocumentId,
    page: usize,
    /// The file it was read from, so that an answer for another file opened under the same id
    /// is told apart (trap 104).
    document: Arc<pdf_syntax::Document>,
    read: Option<crate::open::Read>,
    /// For a [`ReadOut`]'s read, what it was read under, which the viewer may have moved past
    /// while it ran.
    out: Option<ReadUnder>,
    /// The other pages a [`ReadOut`] read after the first, in page order (ADR 2360).
    more: Vec<(usize, crate::open::Read)>,
    /// Whether the read was let go before it ended, so that what it read is a part of a page.
    stopped: bool,
}

impl Anticipated {
    /// What a read ahead read of a page that has come onto the screen since
    /// ([`Viewer::read_ahead_arrived`]).
    pub(super) fn of_a_read_ahead(
        id: DocumentId,
        page: usize,
        document: Arc<pdf_syntax::Document>,
        (read, stopped): (crate::open::Read, bool),
        under: ReadUnder,
    ) -> Self {
        Self {
            id,
            page,
            document,
            read: Some(read),
            out: Some(under),
            more: Vec::new(),
            stopped,
        }
    }
}

/// What the pages of a [`ReadOut`] or a [`crate::ReadAhead`] were read under.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReadUnder {
    /// The read's serial.
    pub(super) serial: u64,
    /// [`Open::ink`] when it was handed out.
    pub(super) ink: u64,
    /// The magnification its view stated.
    pub(super) magnification: Option<f32>,
    /// [`Open::view_superseded`] when it was handed out.
    layers: u64,
}

impl ReadUnder {
    /// What a page of `open` handed out now, as `serial`, is read under, with `view`: the document's
    /// own, told the size the page will be drawn at.
    pub(super) fn now(open: &Open, view: &pdf_model::view::ViewState, serial: u64) -> Self {
        Self {
            serial,
            ink: open.ink,
            magnification: view.magnification(),
            layers: open.view_superseded,
        }
    }
}

/// A page turn's read, owned, for a thread of the host's choosing while the viewer goes on
/// answering on the host's own (ADR 2344) — [`Viewer::read_out`]'s answer.
///
/// [`Reader`] borrows the viewer for the length of the read, so the host's thread can do nothing
/// else until it ends; this holds its own handles on the same document, font cache and target
/// files, and a copy of the view the page is read under.
#[derive(Debug)]
pub struct ReadOut {
    id: DocumentId,
    page: usize,
    object: pdf_model::Page,
    document: Arc<pdf_syntax::Document>,
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    references: Arc<pdf_model::reference::Supply>,
    serial: u64,
    foreseen: Option<Foreseen>,
    /// The arrangement's other unread pages, read after the first (ADR 2360).
    more: Vec<(usize, pdf_model::Page)>,
    /// [`Open::ink`] when it was handed out.
    ink: u64,
    /// [`Open::view_superseded`] when it was handed out.
    layers: u64,
    /// What stops it ([`Viewer::let_go_of_the_read`]).
    stop: Speculation,
    look: crate::open::Look,
}

/// The pages a [`ReadOut`] is reading, as the viewer remembers them until the read comes back.
#[derive(Debug, Clone)]
pub(super) struct Out {
    document: DocumentId,
    /// The document itself: another may stand under the same identifier before the read has ended.
    of: Arc<pdf_syntax::Document>,
    pub(super) pages: Vec<usize>,
    serial: u64,
    /// Whether no read is running: the host does other work first ([`Viewer::put_off_the_read`]).
    put_off: bool,
    /// What stops the read, where one is running.
    stop: Option<Speculation>,
}

impl Out {
    /// Whether it reads the document `id` names, which is `open` now.
    pub(super) fn is_of(&self, id: DocumentId, open: &Open) -> bool {
        self.document == id && Arc::ptr_eq(&self.of, &open.document)
    }

    /// Whether `page` of `open`, which `id` names, is being read.
    pub(super) fn reads(&self, id: DocumentId, open: &Open, page: usize) -> bool {
        !self.put_off && self.is_of(id, open) && self.pages.contains(&page)
    }

    /// The read of `pages` that runs under `under`, which `stop` stops.
    pub(super) fn of(
        (document, of): (DocumentId, Arc<pdf_syntax::Document>),
        pages: Vec<usize>,
        under: ReadUnder,
        stop: Speculation,
    ) -> Self {
        Self {
            document,
            of,
            pages,
            serial: under.serial,
            put_off: false,
            stop: Some(stop),
        }
    }
}

impl ReadOut {
    /// Reads the page, handing its list over to `parts` as it is built — the read
    /// [`Reader::read`] makes — and then the arrangement's other unread pages, outside `parts`,
    /// because the drawing beside the read is of the first page alone (ADR 2360).
    #[must_use]
    pub fn read(&self, parts: &pdf_model::progress::Parts) -> Anticipated {
        let (read, more) = self.stop.during(|| {
            let read = parts.during(|| self.first_read(self.object.clone()));
            let more = self
                .more
                .iter()
                .map(|(page, object)| (*page, self.first_read(object.clone())))
                .collect();
            (read, more)
        });
        Anticipated {
            id: self.id,
            page: self.page,
            document: Arc::clone(&self.document),
            read: Some(read),
            out: Some(ReadUnder {
                serial: self.serial,
                ink: self.ink,
                magnification: self.view.magnification(),
                layers: self.layers,
            }),
            more,
            stopped: self.stop.is_cancelled(),
        }
    }

    /// One page's first read, under the view and with the caches the read was handed out with.
    fn first_read(&self, object: pdf_model::Page) -> crate::open::Read {
        crate::open::first_read(
            &self.document,
            object,
            &self.view,
            &self.fonts,
            &self.references,
            self.look,
        )
    }

    /// How many pages are being read: the first and the arrangement's others (ADR 2360).
    #[must_use]
    pub fn pages(&self) -> usize {
        self.more.len().saturating_add(1)
    }

    /// Where the page's first frame will be drawn, foretold when the read was handed out
    /// ([`Anticipating::foresee`]).
    #[must_use]
    pub const fn foreseen(&self) -> Option<Foreseen> {
        self.foreseen
    }

    /// Which page is being read, counted from zero.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }
}

/// Where page one's first frame will be drawn, asked before the page has been read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foreseen {
    /// The target the core will ask the page to be drawn at — [`RenderRequest::target`].
    pub target: TargetSpec,
    /// Where that raster sits in the viewport, in device pixels —
    /// [`crate::Answer::Geometry`]'s origin.
    pub origin: (f32, f32),
    /// Which page it is, counted from zero — the page the document opens at.
    pub page: usize,
}

/// Written by hand because a read is a whole interpretation, which nobody wants printed.
impl std::fmt::Debug for Anticipated {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Anticipated")
            .field("id", &self.id)
            .field("page", &self.page)
            .field("read", &self.read.is_some())
            .finish_non_exhaustive()
    }
}

impl<'a> Anticipating<'a> {
    /// The read, for a thread of the host's choosing.
    #[must_use]
    pub fn reader(&self) -> &Reader<'a> {
        &self.reader
    }

    /// The target and placement the first frame of the page will be asked at, for a viewport of
    /// `viewport` device pixels at `scale` — by the same arithmetic the core's own request takes
    /// once it is told the viewport (`Open::magnification`, `TargetSpec::for_page`,
    /// `layout::origin_of`), so there is no second opinion about either (ADR 0118).
    ///
    /// **A forecast and not a promise**: what happens between now and the first resize can move
    /// it — a page that notices its magnification is read again, a resize lands first — so a host
    /// compares it with the request when the request comes, and draws the page whole where the two
    /// differ.
    #[must_use]
    pub fn foresee(&self, viewport: (u32, u32), scale: f32) -> Option<Foreseen> {
        Foreseen::of(self.open, self.reader.page, (viewport, scale), self.budget)
    }
}

impl Foreseen {
    /// [`Anticipating::foresee`] for `page` of `open`, in a window of a viewport and a scale, where a
    /// page's raster may hold `budget` pixels.
    pub(super) fn of(
        open: &Open,
        page: usize,
        (viewport, scale): ((u32, u32), f32),
        budget: u64,
    ) -> Option<Self> {
        let magnification = open.magnification(viewport, scale)?;
        let size = open.page_size(page)?;
        let target = TargetSpec::for_page(&DisplayList::new(size), magnification, budget).ok()?;
        let origin = crate::layout::origin_of(open, page, viewport, scale, magnification)?;
        Some(Self {
            target,
            origin,
            page,
        })
    }
}

impl Reader<'_> {
    /// Reads the page, handing its list over to `parts` as it is built.
    #[must_use]
    pub fn read(&self, parts: &pdf_model::progress::Parts) -> Anticipated {
        Anticipated {
            id: self.id,
            page: self.page,
            document: Arc::clone(&self.document),
            read: Some(parts.during(|| {
                crate::open::first_read(
                    &self.document,
                    self.object.clone(),
                    self.view,
                    self.fonts,
                    self.references,
                    self.look,
                )
            })),
            out: None,
            more: Vec::new(),
            stopped: false,
        }
    }
}
