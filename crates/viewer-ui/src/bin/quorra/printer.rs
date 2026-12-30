//! RFC 0009 section 2.12's print panel in this window: the core's grant opens it, the queues are
//! listed and asked off this loop, and the press's job is drawn, spooled and sent while the loop
//! keeps drawing frames (ADR 8998).
//!
//! The panel's states and every sentence it says are `viewer_host::print_route::panel`'s; the
//! job is `viewer_host::print_route::PressPrint`, the one GTK and Qt run (ADR 8958). What is this
//! window's is the loop: each look takes an answer that has arrived and never waits for one that
//! has not, so a queue that is slow to answer, or a page that is slow to draw, costs no frame.

use std::sync::{Arc, Mutex};

use viewer_core::{Answer, Command, Printing, Query};
use viewer_host::print_route::panel::{Enter, Escape, Look, Panel, PanelJob};
use viewer_host::print_route::{PressPrint, PressRoute, Progress, own_size_sheet};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

impl App {
    /// The core's grant: the panel opened on the document's own print preferences, and this
    /// machine's CUPS asked for its queues on a thread that wakes this loop.
    pub(crate) fn open_the_print_panel(
        &mut self,
        grant: viewer_host::print_submission::PrintGrant,
        document: viewer_core::DocumentId,
        pages: usize,
    ) {
        let preferences = match self.viewer.query(Query::Preferences) {
            Answer::Preferences(preferences) => preferences,
            _ => pdf_model::viewer_preferences::ViewerPreferences::default(),
        };
        let job = PanelJob::of(
            &viewer_host::printing::Defaults::of(&preferences),
            pages,
            &self.documents.label_of(document),
        );
        self.cards.put_up();
        self.print_panel = Some(Panel::open(grant, job, self.print_waker()));
        self.redraw();
    }

    /// What a panel's thread calls when its answer is in: this loop, woken. A window with no
    /// proxy is looked at each turn of its loop instead ([`Self::look_at_the_printing`]).
    fn print_waker(&self) -> viewer_host::print_route::panel::Wake {
        match self.waker.clone() {
            Some(proxy) => {
                // Held behind a lock so the wake is `Sync` whatever the platform's proxy is.
                let proxy = Mutex::new(proxy);
                Arc::new(move || {
                    if let Ok(proxy) = proxy.lock() {
                        // A loop that has exited has nobody to wake.
                        let _ = proxy.send_event(());
                    }
                })
            }
            None => Arc::new(|| {}),
        }
    }

    /// The panel and its job looked at once: an answer taken where one has arrived, the next page
    /// started, the job ended on its sentence. Answers whether a page of the job is still to
    /// come, or the job still to be counted, so that the loop comes round again at
    /// [`viewer_host::printing::POLL`] — the job's threads wake nobody.
    pub(crate) fn look_at_the_printing(&mut self) -> bool {
        if let Some(panel) = self.print_panel.as_mut() {
            match panel.look() {
                Look::Same => {}
                Look::Changed => {
                    if let Some(said) = panel.said() {
                        viewer_host::tell!("note: {said}");
                    }
                    self.redraw();
                }
                Look::Press(route) => self.hold_the_press_job(route),
            }
        }
        let uncounted = self.print_panel.as_ref().is_some_and(Panel::is_uncounted);
        self.mind_the_press_print() || uncounted
    }

    /// ADR 4337 point 5 for the panel's job: its pages' losses counted and the reader's
    /// `--print-losses=` applied by the one decision every print route asks, and the paper they
    /// need settled, before anything is drawn for the printer (ADRs 4797, 9680). Where the pages have
    /// not been answered for yet the panel keeps the job and this is asked again at the next look
    /// (ADR 10459).
    pub(crate) fn hold_the_press_job(&mut self, route: PressRoute) {
        let Some(panel) = self.print_panel.as_mut() else {
            return;
        };
        let Ok(held) = viewer_host::printing::hold(
            &self.viewer,
            panel.pages().to_vec(),
            self.restrictions.print_losses(),
        ) else {
            if panel.uncounted(route) {
                viewer_host::tell!("note: {}", viewer_host::printing::NOT_COUNTED_YET);
                self.redraw();
            }
            return;
        };
        let sizes = panel.pages().to_vec().into_iter().filter_map(|page| {
            match self.viewer.query(Query::PrintSize(page)) {
                Answer::PrintSize(size) => Some(size),
                _ => None,
            }
        });
        let start = panel.held(route, held, sizes);
        if let Some(said) = panel.said() {
            viewer_host::tell!("note: {said}");
        }
        if let Some(route) = start {
            self.start_the_press_print(route);
        }
        self.redraw();
    }

    /// The press's job on `route`: the panel's pages, each on its own sheet at the job's scale.
    fn start_the_press_print(&mut self, route: PressRoute) {
        let Some(panel) = self.print_panel.as_ref() else {
            return;
        };
        // The panel has no reversed order, so no side of its job is left blank.
        let pages = panel.pages().iter().copied().map(Some).collect();
        let (grant, template) = (panel.grant(), panel.template());
        let title = panel.title().to_owned();
        let queue = route.queue().to_owned();
        viewer_host::tell!(
            "note: printing to {queue} with the inks of the press the document was made for"
        );
        // The job spools in the press's colourants, so its pages are drawn for that press
        // (§11.4.7's output device, ADR 9174).
        self.dispatch(Command::Print(Printing::OntoPress));
        self.press_print = Some(PressPrint::start_job(
            route, grant, None, pages, title, template,
        ));
    }

    /// The press's job looked at once ([`PressPrint::wait`], never waiting): the next page
    /// started, or the job ended — its notes and its sentence said, the print operation ended and
    /// the panel taken down. Answers whether the job is still running.
    fn mind_the_press_print(&mut self) -> bool {
        let Some(print) = self.press_print.as_mut() else {
            return false;
        };
        let (scale, of) = (print.scale(), print.of());
        match print.wait(std::time::Duration::ZERO) {
            Progress::Waiting => true,
            Progress::Next(index) => {
                if let Answer::PrintSize(size) = self.viewer.query(Query::PrintSize(index)) {
                    self.dispatch(Command::Print(Printing::Paper(own_size_sheet(size, scale))));
                }
                let answer = match self.viewer.query(Query::PrintPage(index)) {
                    Answer::PrintPage(printed) => Some(printed),
                    _ => None,
                };
                if let Some(panel) = self.print_panel.as_mut() {
                    panel.drawing(index, of);
                }
                if let Some(print) = self.press_print.as_mut() {
                    print.start(index, answer);
                }
                self.redraw();
                true
            }
            Progress::Over { notes, ending } => {
                self.press_print = None;
                self.print_panel = None;
                for note in &notes {
                    viewer_host::tell!("note: {note}");
                }
                self.finish_the_print();
                viewer_host::tell!("note: {ending}");
                self.redraw();
                false
            }
        }
    }

    /// Ends the print standing, job or preview: §8.11.4.5's "then all groups shall revert to their
    /// prior states" ([`Printing::Finish`]), and the files that arrived meanwhile are let go, which
    /// open on the event loop's own turn ([`Self::open_the_next`]).
    pub(crate) fn finish_the_print(&mut self) {
        self.dispatch(Command::Print(Printing::Finish));
        self.printing = false;
        self.arrival_due = true;
    }

    /// A key while the panel is up, which is modal for the archive card's reason: the arrows that
    /// move between queues are the arrows that move between pages.
    pub(crate) fn print_key(&mut self, key: &Key<&str>) {
        let a_page = match key {
            Key::Named(NamedKey::PageDown) => self.a_page_of_the_card(true),
            Key::Named(NamedKey::PageUp) => self.a_page_of_the_card(false),
            _ => 0,
        };
        let Some(panel) = self.print_panel.as_mut() else {
            return;
        };
        let changed = match key {
            Key::Named(NamedKey::ArrowUp) => panel.move_by(-1),
            Key::Named(NamedKey::ArrowDown) => panel.move_by(1),
            Key::Named(NamedKey::PageUp | NamedKey::PageDown) => panel.move_by(a_page),
            Key::Named(NamedKey::Enter) => match panel.enter() {
                Enter::Nothing => false,
                Enter::Asked => {
                    if let Some(said) = panel.said() {
                        viewer_host::tell!("note: {said}");
                    }
                    true
                }
                Enter::Print(route) => {
                    self.start_the_press_print(route);
                    true
                }
            },
            Key::Named(NamedKey::Escape) => match panel.escape() {
                Escape::Close => {
                    self.print_panel = None;
                    viewer_host::tell!(
                        "note: the print panel is closed; the window shows what would print until \
                         the print key ends it"
                    );
                    true
                }
                Escape::Declined(said) => {
                    viewer_host::tell!("note: {said}");
                    true
                }
                Escape::StopJob => {
                    if let Some(print) = self.press_print.as_mut() {
                        print.stop();
                    }
                    true
                }
            },
            // A key with no meaning here. Taken anyway, because the card is modal.
            _ => false,
        };
        if changed {
            self.redraw();
        }
    }

    /// How many lines a page of the panel's card is in this window ([`viewer_ui::chrome::a_page`]).
    fn a_page_of_the_card(&self, down: bool) -> isize {
        let (Some(panel), Some(chrome), Some((_, tall, scale))) = (
            self.print_panel.as_ref(),
            self.chrome.as_ref(),
            self.window(),
        ) else {
            return 0;
        };
        viewer_ui::chrome::a_page(chrome, panel, tall, scale, down)
    }

    /// The panel's card, where it is up.
    pub(crate) fn print_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let panel = self.print_panel.as_ref()?;
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        Some(viewer_ui::chrome::print_card(
            chrome,
            &panel.lines(),
            width,
            height,
            scale,
        ))
    }
}
