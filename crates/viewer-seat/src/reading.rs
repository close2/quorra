//! What a window does about a page that is still to be read.
//!
//! A window in the same process as its viewer runs the reads itself, on a thread of its own, so
//! that a page turn is drawn while it is read (ADR 1871): it takes a read out, runs it and gives
//! back what it brought. A viewer that reads somewhere else has nothing to hand out, so `None`,
//! `false` and no event are true answers of it and not a silence: the window then has no read of
//! its own to wait for.

use pdf_model::progress::Parts;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{
    AheadRead, Anticipated, Anticipating, Arrived, Command, Event, Preparation, Prepared,
    ReadAhead, ReadOut,
};

use crate::Seat;

impl Seat {
    /// Performs `command` and leaves the read of the pages it brings onto the screen to the window
    /// ([`Viewer::handle_unread`]).
    pub fn handle_unread(&mut self, command: Command) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.handle_unread(command).collect()
    }

    /// Reads what [`Self::handle_unread`] left, and asks for what is to be drawn ([`Viewer::read_the_rest`]).
    pub fn read_the_rest(&mut self) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.read_the_rest().collect()
    }

    /// Asks for what is to be drawn of the pages already read ([`Viewer::ask_for_what_is_read`]).
    pub fn ask_for_what_is_read(&mut self) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.ask_for_what_is_read().collect()
    }

    /// Reads the page the document in front stands at, before the window has a viewport
    /// ([`Viewer::anticipate`]).
    pub fn anticipate(&mut self) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.anticipate().collect()
    }

    /// [`Self::anticipate`] taken apart, for a window that draws page one while it is read
    /// ([`Viewer::anticipating`]).
    pub fn anticipating(&mut self) -> Option<Anticipating<'_>> {
        let Self::Here(viewer) = self;
        viewer.anticipating()
    }

    /// Takes in what an anticipated read or a [`ReadOut`] brought ([`Viewer::anticipated`]).
    pub fn anticipated(&mut self, read: Anticipated, parts: Option<&Parts>) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.anticipated(read, parts).collect()
    }

    /// Whether a page nobody has seen is first read with its slow pictures coarse
    /// ([`Viewer::takes_a_first_look`]).
    pub fn takes_a_first_look(&mut self, takes: bool) {
        let Self::Here(viewer) = self;
        viewer.takes_a_first_look(takes);
    }

    /// Whether a page on the screen stands at that first look ([`Viewer::shows_a_first_look`]).
    #[must_use]
    pub fn shows_a_first_look(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.shows_a_first_look()
    }

    /// The page the screen waits for, handed out to be read on a thread of the window's
    /// ([`Viewer::read_out`]).
    pub fn read_out(&mut self, viewport: (u32, u32), scale: f32) -> Option<ReadOut> {
        let Self::Here(viewer) = self;
        viewer.read_out(viewport, scale)
    }

    /// Whether a page on the screen waits for a [`Self::read_out`] ([`Viewer::awaits_a_read`]).
    #[must_use]
    pub fn awaits_a_read(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.awaits_a_read()
    }

    /// Whether one of those has no picture to stand until then ([`Viewer::awaits_a_first_read`]).
    #[must_use]
    pub fn awaits_a_first_read(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.awaits_a_first_read()
    }

    /// Puts the next read off where an older state of the page can stand, and says whether it did
    /// ([`Viewer::put_off_the_read`]).
    pub fn put_off_the_read(&mut self) -> bool {
        let Self::Here(viewer) = self;
        viewer.put_off_the_read()
    }

    /// Whether a read put off has still to be handed out ([`Viewer::puts_off_a_read`]).
    #[must_use]
    pub fn puts_off_a_read(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.puts_off_a_read()
    }

    /// Whether the view may move while a read is out ([`Viewer::view_moves_beside_the_read`]).
    #[must_use]
    pub fn view_moves_beside_the_read(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.view_moves_beside_the_read()
    }

    /// Whether `page` is on the screen without the reading a frame of it is drawn from
    /// ([`Viewer::is_unread`]).
    #[must_use]
    pub fn is_unread(&self, page: usize) -> bool {
        let Self::Here(viewer) = self;
        viewer.is_unread(page)
    }

    /// Whether `page` is on the screen as an older state of the document had it ([`Viewer::is_behind`]).
    #[must_use]
    pub fn is_behind(&self, page: usize) -> bool {
        let Self::Here(viewer) = self;
        viewer.is_behind(page)
    }

    /// The page a person comes to next, handed out to be read before they do ([`Viewer::read_ahead`]).
    pub fn read_ahead(&mut self) -> Option<ReadAhead> {
        let Self::Here(viewer) = self;
        viewer.read_ahead()
    }

    /// Whether the next [`Self::read_ahead`] is asked for without waiting for rest
    /// ([`Viewer::is_scrolling`]).
    #[must_use]
    pub fn is_scrolling(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.is_scrolling()
    }

    /// Makes the read ahead the one the screen waits for, where the view has reached its page
    /// ([`Viewer::read_ahead_arrived`]).
    pub fn read_ahead_arrived(&mut self, viewport: (u32, u32), scale: f32) -> Option<Arrived> {
        let Self::Here(viewer) = self;
        viewer.read_ahead_arrived(viewport, scale)
    }

    /// Takes in what a [`ReadAhead`] read, and says whether the page is kept
    /// ([`Viewer::read_ahead_done`]).
    pub fn read_ahead_done(&mut self, read: AheadRead) -> bool {
        let Self::Here(viewer) = self;
        viewer.read_ahead_done(read)
    }

    /// What the document in front still has to read that page one did not need, to be run on a thread of
    /// the window's ([`Viewer::preparation`]).
    #[must_use]
    pub fn preparation(&self) -> Option<Preparation> {
        let Self::Here(viewer) = self;
        viewer.preparation()
    }

    /// Whether a person waits for a report that nothing is making ([`Viewer::wants_a_preparation`]).
    #[must_use]
    pub fn wants_a_preparation(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.wants_a_preparation()
    }

    /// Takes in what a [`Preparation`] read ([`Viewer::prepared`]).
    pub fn prepared(&mut self, prepared: Prepared) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.prepared(prepared).collect()
    }

    /// Whether this window makes a signed document's report on a thread of its own
    /// ([`Viewer::reports_beside`]).
    pub fn reports_beside(&mut self, beside: bool) {
        let Self::Here(viewer) = self;
        viewer.reports_beside(beside);
    }

    /// Makes here every report a person waits for and nothing is making ([`Viewer::report_in_place`]).
    pub fn report_in_place(&mut self) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.report_in_place().collect()
    }
}
