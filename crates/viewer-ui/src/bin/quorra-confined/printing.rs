//! RFC 0009 section 2.12's print panel in the confined window: the worker's grant opens it, the
//! chosen queue's route is asked off this loop, and the press's job is held, crossed page by page,
//! drawn, spooled and sent on this side while the loop keeps drawing frames (ADR 9110).
//!
//! **The panel and the job are the in-process window's** — `viewer_host::print_route::panel` says
//! every line the card shows and `viewer_host::print_route::PressPrint` draws, spools and submits
//! — and the worker's two questions are `viewer_confined`'s, the ones the confined GTK window asks
//! (`Confined::print_losses`, `Confined::print_page`). What is this window's is that the worker
//! is a process: the hold and each page are errands (`exchange`), held behind a busy worker like
//! any other request, and a worker that dies takes the job with it, said out loud.
//!
//! The card is modal while it is up, for the archive card's reason — its arrows choose a queue,
//! not a page — and its keys are taken at once, even while the worker is busy, because none of
//! them asks the worker anything directly: Enter's job and the hold go through `ask_print`, which
//! holds them behind whatever is out.

use std::sync::Mutex;
use std::time::Instant;

use viewer_confined::Reply;
use viewer_core::{Command, Printing, Query};
use viewer_host::print_route::panel::{Enter, Escape, Look, Panel, PanelJob};
use viewer_host::print_route::{PressPrint, PressRoute, Progress, own_size_sheet};
use viewer_host::print_submission::PrintGrant;
use viewer_host::printing::{Held as Hold, Loss, PrintingPage};
use winit::keyboard::{Key, NamedKey};

use crate::Host;
use crate::exchange::{Answer, Held, Woken, commanded};

/// The print operation this window holds: the preview that stands, the panel over it, and the job.
#[derive(Debug, Default)]
pub(crate) struct Print {
    /// `Event::Printing` granted an operation the print key has not ended: the worker draws every
    /// page as it would print (RFC 0004 §6's preview, ADR 1180).
    pub(crate) standing: bool,
    /// The panel, where the grant opened it and nothing has taken it down.
    pub(crate) panel: Option<Panel>,
    /// The route whose pages' losses the worker is counting: ADR 4337 point 5's hold, asked once
    /// the route is chosen.
    holding: Option<PressRoute>,
    /// The press's job, from its first page to its sentence.
    pub(crate) job: Option<Box<PressPrint>>,
    /// The page of the job asked of the worker, where one is: nothing is looked at meanwhile, since
    /// [`PressPrint::wait`] would hand on the next.
    awaiting: Option<usize>,
}

/// What the print job asks of the worker, as an errand of its own.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PrintAsk {
    /// These pages' losses and print extents, zero-based: the job's hold.
    Count(Vec<usize>),
    /// This page, zero-based, on its own sheet at the job's scale: §12.5.6.22's media sent ahead of
    /// the page (ADR 8958), then the page's marks and press.
    Page {
        /// Which page.
        index: usize,
        /// The job's scale.
        scale: f32,
    },
}

impl Host {
    /// The print key: §7.6.4.2's bit 3 asked on Table 193's unknown sheet, or the preview that
    /// stands ended — `viewer_host::print_key`'s decision, the one every window takes.
    pub(crate) fn print_pressed(&mut self) {
        match viewer_host::print_key(viewer_host::Printer::Preview {
            standing: self.print.standing,
        }) {
            viewer_host::PrintKey::Ask(command) => self.dispatch(command),
            viewer_host::PrintKey::End(said) => {
                self.dispatch(Command::Print(Printing::Finish));
                self.print.standing = false;
                viewer_host::tell!("note: {said}");
            }
        }
    }

    /// The worker's grant: the preview stands, and the panel opens on the document's own print
    /// preferences with this machine's CUPS asked for its queues on a thread that wakes this loop.
    ///
    /// The preferences are asked here, on the loop's thread, for `read_ahead`'s reason: the worker
    /// answers Table 147 from the catalogue it holds, without reading a page.
    pub(crate) fn print_granted(&mut self, grant: Option<PrintGrant>, pages: usize) {
        self.print.standing = true;
        let Some(grant) = grant else {
            return;
        };
        let preferences = match self
            .confined
            .as_mut()
            .map(|confined| confined.query(Query::Preferences))
        {
            Some(Ok(Reply::Preferences(preferences))) => *preferences,
            // A refusal here is the worker's, and the next errand finds it; the panel opens on
            // Table 147's defaults meanwhile.
            _ => pdf_model::viewer_preferences::ViewerPreferences::default(),
        };
        let job = PanelJob::of(
            &viewer_host::printing::Defaults::of(&preferences),
            pages,
            &self.name(),
        );
        self.cards.put_up();
        self.print.panel = Some(Panel::open(grant, job, self.print_waker()));
        self.card_changed();
    }

    /// What a panel's thread calls when its answer is in: this loop, woken. A window with no proxy
    /// is looked at each turn of its loop instead.
    fn print_waker(&self) -> viewer_host::print_route::panel::Wake {
        match self.waker.clone() {
            Some(proxy) => {
                // Held behind a lock so the wake is `Sync` whatever the platform's proxy is.
                let proxy = Mutex::new(proxy);
                std::sync::Arc::new(move || {
                    if let Ok(proxy) = proxy.lock() {
                        // A loop that has exited has nobody to wake.
                        let _ = proxy.send_event(Woken::Printing);
                    }
                })
            }
            None => std::sync::Arc::new(|| {}),
        }
    }

    /// The panel and its job looked at once: an answer taken where one has arrived, the next page
    /// asked, the job ended on its sentence. Answers whether a job is under way.
    pub(crate) fn look_at_the_printing(&mut self) -> bool {
        if let Some(panel) = self.print.panel.as_mut() {
            match panel.look() {
                Look::Same => {}
                Look::Changed => {
                    if let Some(said) = panel.said() {
                        viewer_host::tell!("note: {said}");
                    }
                    self.card_changed();
                }
                Look::Press(route) => self.hold_the_press_job(route),
            }
        }
        self.mind_the_press_print()
    }

    /// ADR 4337 point 5 for the panel's job: its pages' losses counted by the worker, and the
    /// reader's `--print-losses=` applied once the count is in ([`Self::print_counted`]).
    fn hold_the_press_job(&mut self, route: PressRoute) {
        let Some(panel) = self.print.panel.as_ref() else {
            return;
        };
        let pages = panel.pages().to_vec();
        self.print.holding = Some(route);
        self.ask_print(PrintAsk::Count(pages));
    }

    /// Asks the worker `ask` as an errand, or holds it behind the errand out now.
    pub(crate) fn ask_print(&mut self, ask: PrintAsk) {
        if self.must_hold() {
            self.hold(Held::Print(ask));
            return;
        }
        // A question the job no longer owes — a worker gone, a job stopped — is nothing.
        let owed = match &ask {
            PrintAsk::Count(_) => self.print.holding.is_some(),
            PrintAsk::Page { index, .. } => self.print.awaiting == Some(*index),
        };
        if !owed {
            return;
        }
        match ask {
            PrintAsk::Count(pages) => {
                self.start(move |confined| Answer::Counted(counted(confined, &pages)));
            }
            PrintAsk::Page { index, scale } => self.start(move |confined| {
                let sent = Instant::now();
                let paper = match confined.query(Query::PrintSize(index)) {
                    Ok(Reply::PrintSize(size)) => Some(commanded(
                        confined,
                        &Command::Print(Printing::Paper(own_size_sheet(size, scale))),
                        sent,
                    )),
                    Ok(_) => None,
                    Err(problem) => {
                        return Answer::Printed {
                            index,
                            paper: None,
                            page: Err(problem),
                        };
                    }
                };
                let page = confined.print_page(index);
                Answer::Printed { index, paper, page }
            }),
        }
    }

    /// The worker's count is in: `viewer_host::printing::hold_counted` at the reader's level, the
    /// decision every print route asks, the paper settled by `sizes`, and the job started, put to the reader on the card, or
    /// refused with the list back.
    pub(crate) fn print_counted(
        &mut self,
        losses: Vec<viewer_confined::PageLoss>,
        sizes: Vec<pdf_render::Size>,
    ) {
        let Some(route) = self.print.holding.take() else {
            return;
        };
        let held = viewer_host::printing::hold_counted(
            losses
                .into_iter()
                .map(|(page, sentence)| Loss { page, sentence })
                .collect(),
            self.print_losses,
        );
        let Some(panel) = self.print.panel.as_mut() else {
            return;
        };
        let start = panel.held(route, held, sizes);
        if let Some(said) = panel.said() {
            viewer_host::tell!("note: {said}");
        }
        if let Some(route) = start {
            self.start_the_press_print(route);
        }
        self.card_changed();
    }

    /// The press's job on `route`: the panel's pages, each on its own sheet at the job's scale.
    fn start_the_press_print(&mut self, route: PressRoute) {
        let Some(panel) = self.print.panel.as_ref() else {
            return;
        };
        let (grant, pages, template) = (panel.grant(), panel.pages().to_vec(), panel.template());
        let title = panel.title().to_owned();
        viewer_host::tell!(
            "note: printing to {} with the inks of the press the document was made for",
            route.queue()
        );
        // The job spools in the press's colourants, so the worker draws its pages for that press
        // (§11.4.7's output device, ADR 9174).
        self.dispatch(Command::Print(Printing::OntoPress));
        // The panel has no reversed order, so no side of its job is left blank.
        let pages = pages.into_iter().map(Some).collect();
        self.print.job = Some(Box::new(PressPrint::start_job(
            route, grant, None, pages, title, template,
        )));
    }

    /// The press's job looked at once ([`PressPrint::wait`], never waiting): the next page asked of
    /// the worker, or the job ended — its notes and its sentence said, the print operation ended
    /// and the panel taken down. Answers whether the job is still running.
    fn mind_the_press_print(&mut self) -> bool {
        let Some(job) = self.print.job.as_mut() else {
            return false;
        };
        if self.print.awaiting.is_some() {
            return true;
        }
        let (scale, of) = (job.scale(), job.of());
        match job.wait(std::time::Duration::ZERO) {
            Progress::Waiting => true,
            Progress::Next(index) => {
                self.print.awaiting = Some(index);
                if let Some(panel) = self.print.panel.as_mut() {
                    panel.drawing(index, of);
                }
                self.ask_print(PrintAsk::Page { index, scale });
                self.card_changed();
                true
            }
            Progress::Over { notes, ending } => {
                self.print.job = None;
                self.print.panel = None;
                for note in &notes {
                    viewer_host::tell!("note: {note}");
                }
                // A worker gone took its print operation with it; there is nothing to end.
                if self.print.standing {
                    self.dispatch(Command::Print(Printing::Finish));
                    self.print.standing = false;
                }
                viewer_host::tell!("note: {ending}");
                self.card_changed();
                false
            }
        }
    }

    /// The asked page crossed: drawn off this loop for the press's job, or the job stopped where
    /// the worker answered no print page.
    pub(crate) fn print_crossed(
        &mut self,
        index: usize,
        crossed: Option<viewer_confined::CrossedPage>,
    ) {
        if self.print.awaiting != Some(index) {
            return;
        }
        self.print.awaiting = None;
        let Some(job) = self.print.job.as_mut() else {
            return;
        };
        let rendering = job.rendering();
        job.start_crossed(
            index,
            crossed.map(|crossed| {
                let viewer_confined::CrossedPage {
                    page,
                    list,
                    target,
                    reports,
                    press,
                } = crossed;
                (
                    PrintingPage::crossed_onto(
                        page,
                        list,
                        target,
                        reports,
                        press.as_ref(),
                        rendering,
                    ),
                    press,
                )
            }),
        );
    }

    /// The worker is gone, with `why`: its print operation went with it, so the job spools nothing
    /// more and a hold being counted refuses, each said; a panel with nothing under way comes down.
    pub(crate) fn print_lost(&mut self, why: &str) {
        if !self.print.standing && self.print.panel.is_none() {
            return;
        }
        self.print.standing = false;
        let lost = format!("the confined viewer it asked for the page is gone ({why})");
        if let Some(job) = self.print.job.as_mut() {
            // Nothing will cross for the page asked, so the job is looked at again and ends.
            self.print.awaiting = None;
            job.stop_on(lost);
            return;
        }
        if let Some(route) = self.print.holding.take()
            && let Some(panel) = self.print.panel.as_mut()
        {
            panel.held(
                route,
                Hold::Refuse(format!("nothing was printed: {lost}")),
                [],
            );
            if let Some(said) = panel.said() {
                viewer_host::tell!("note: {said}");
            }
        }
        if self.print.panel.take().is_some() {
            viewer_host::tell!(
                "note: the print panel is closed: the confined viewer that granted the print is \
                 gone ({why})"
            );
            self.card_changed();
        }
    }

    /// A key while the panel is up, taken whatever it is because the card is modal. Answers
    /// whether the card is up.
    pub(crate) fn print_card_key(&mut self, key: &Key) -> bool {
        let a_page = match key {
            Key::Named(NamedKey::PageDown) => self.a_page_of_the_card(true),
            Key::Named(NamedKey::PageUp) => self.a_page_of_the_card(false),
            _ => 0,
        };
        let Some(panel) = self.print.panel.as_mut() else {
            return false;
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
                    self.print.panel = None;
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
                    if let Some(job) = self.print.job.as_mut() {
                        job.stop();
                    }
                    true
                }
            },
            _ => false,
        };
        if changed {
            self.card_changed();
        }
        true
    }

    /// The card's lines, where the panel is up, for a test that has no window to draw it in.
    #[cfg(test)]
    fn print_list_lines(&self) -> Vec<viewer_host::print_route::panel::Line> {
        self.print
            .panel
            .as_ref()
            .map_or_else(Vec::new, Panel::lines)
    }

    /// How many lines a page of the panel's card is in this window ([`viewer_ui::chrome::a_page`]).
    fn a_page_of_the_card(&self, down: bool) -> isize {
        let (Some(panel), Some(chrome), Some(window)) = (
            self.print.panel.as_ref(),
            self.chrome.as_ref(),
            self.window.as_ref(),
        ) else {
            return 0;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        let scale = window.scale_factor() as f32;
        viewer_ui::chrome::a_page(chrome, panel, window.inner_size().height, scale, down)
    }

    /// The panel's card, where it is up.
    pub(crate) fn print_list(
        &self,
        chrome: &viewer_ui::chrome::Chrome,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<pdf_render::DisplayList> {
        let panel = self.print.panel.as_ref()?;
        Some(viewer_ui::chrome::print_card(
            chrome,
            &panel.lines(),
            width,
            height,
            scale,
        ))
    }
}

/// The losses on `pages` and the pages' print extents, which a page the worker has no size for
/// leaves out: it is refused by name when it is asked for.
fn counted(
    confined: &mut viewer_confined::Confined,
    pages: &[usize],
) -> Result<(Vec<viewer_confined::PageLoss>, Vec<pdf_render::Size>), viewer_confined::ConfinedError>
{
    let losses = confined.print_losses(pages)?;
    let mut sizes = Vec::new();
    for &page in pages {
        if let Reply::PrintSize(size) = confined.query(Query::PrintSize(page))? {
            sizes.push(size);
        }
    }
    Ok((losses, sizes))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, Read as _, Write as _};
    use std::time::{Duration, Instant};

    use viewer_host::print_route::Route;
    use viewer_host::print_route::panel::{Panel, PanelJob};
    use viewer_host::print_submission::{Accepts, Printer};
    use viewer_host::printing::PrintLosses;
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    use crate::Host;
    use crate::exchange::tests::{document, land, opened_on};

    /// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337
    /// point 4), as object 4 with Table 167's Print flag (`/F 4`) set, on the first of two
    /// 300-point pages — the confined GTK window's test document.
    fn a_stamp_with_no_appearance() -> Vec<u8> {
        document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        ])
    }

    /// Control + P, as the reader presses it.
    fn control_p(host: &mut Host) {
        host.modifiers = ModifiersState::CONTROL;
        host.press(&Key::Character("p".into()));
        host.modifiers = ModifiersState::empty();
    }

    /// A window on the stamped document at `level`, its operation granted by Control + P and its
    /// panel put on a print system at an address nothing answers, so that the only queue a test
    /// prints to is the one it names.
    fn granted(level: PrintLosses) -> Host {
        granted_on(a_stamp_with_no_appearance(), level)
    }

    /// [`granted`], on `bytes`.
    fn granted_on(bytes: Vec<u8>, level: PrintLosses) -> Host {
        let mut host = opened_on(bytes);
        host.print_losses = level;
        control_p(&mut host);
        assert!(host.busy(), "the print key went to the worker as an errand");
        land(&mut host);
        assert!(host.print.standing, "the worker granted the operation");
        let grant = host
            .print
            .panel
            .as_ref()
            .map(Panel::grant)
            .expect("the grant opened the panel");
        let job = PanelJob::of(
            &viewer_host::printing::Defaults::of(
                &pdf_model::viewer_preferences::ViewerPreferences::default(),
            ),
            2,
            "stamp",
        );
        host.print.panel = Some(
            Panel::open_at(
                grant,
                job,
                "ipp://127.0.0.1:9/",
                "ipp://127.0.0.1:9/printers/",
                std::sync::Arc::new(|| {}),
            )
            .expect("an ipp address"),
        );
        host
    }

    /// The press's route to the queue at `address`, which takes PDF in colour.
    fn route_to(address: &str) -> super::PressRoute {
        let printer = Printer::at(address).expect("an ipp address");
        let accepts = Accepts {
            formats: vec!["application/pdf".to_owned()],
            colour: Some(true),
            ..Accepts::default()
        };
        Route::of("test", printer, Ok(accepts))
            .press()
            .expect("a queue taking PDF in colour")
            .clone()
    }

    /// The loop's turns, as `about_to_wait` takes them, until `done` or a minute has gone.
    fn turn_until(host: &mut Host, what: &str, done: impl Fn(&Host) -> bool) {
        let began = Instant::now();
        while !done(host) {
            assert!(began.elapsed() < Duration::from_secs(60), "never {what}");
            host.mind_the_exchange();
            if !host.busy() && !host.held.is_empty() {
                host.release_held();
            }
            host.look_at_the_printing();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A queue on this machine's loopback that answers one IPP request with `successful-ok`, and
    /// hands back the request's body: the job under test goes nowhere else.
    fn one_queue() -> (String, std::thread::JoinHandle<Vec<u8>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        let served = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("the job's request");
            let mut reading = std::io::BufReader::new(stream.try_clone().expect("a handle"));
            let (mut length, mut chunked) = (None, false);
            loop {
                let mut header = String::new();
                reading.read_line(&mut header).expect("a header");
                let header = header.trim().to_ascii_lowercase();
                if header.is_empty() {
                    break;
                }
                if let Some(value) = header.strip_prefix("content-length:") {
                    length = value.trim().parse::<usize>().ok();
                }
                chunked |= header.starts_with("transfer-encoding:") && header.contains("chunked");
            }
            let mut body = Vec::new();
            if chunked {
                loop {
                    let mut size = String::new();
                    reading.read_line(&mut size).expect("a chunk's size");
                    let size = usize::from_str_radix(size.trim(), 16).expect("a hexadecimal size");
                    let mut chunk = vec![0; size];
                    reading.read_exact(&mut chunk).expect("the chunk");
                    body.extend_from_slice(&chunk);
                    let mut end = String::new();
                    reading.read_line(&mut end).expect("the chunk's end");
                    if size == 0 {
                        break;
                    }
                }
            } else {
                body = vec![0; length.expect("a stated length")];
                reading.read_exact(&mut body).expect("the body");
            }
            // RFC 8010 section 3.1.1: version 1.1, `successful-ok`, the request's id, and the
            // operation attributes every response begins with.
            let mut answer = vec![0x01, 0x01, 0x00, 0x00];
            answer.extend_from_slice(body.get(4..8).expect("a request id"));
            answer.push(0x01);
            for (tag, name, value) in [
                (0x47_u8, "attributes-charset", "utf-8"),
                (0x48, "attributes-natural-language", "en"),
            ] {
                answer.push(tag);
                answer.extend_from_slice(&u16::try_from(name.len()).expect("short").to_be_bytes());
                answer.extend_from_slice(name.as_bytes());
                answer.extend_from_slice(&u16::try_from(value.len()).expect("short").to_be_bytes());
                answer.extend_from_slice(value.as_bytes());
            }
            answer.push(0x03);
            let mut stream = stream;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n",
                answer.len()
            )
            .expect("the answer's head");
            stream.write_all(&answer).expect("the answer's body");
            body
        });
        (format!("ipp://127.0.0.1:{port}/printers/test"), served)
    }

    /// **The print key opens the panel on the worker's grant, and the same key ends the preview**
    /// (ADRs 1180, 9110): Control + P asks §7.6.4.2's bit 3 as an errand, `Event::Printing` opens
    /// the card, Escape takes the card down with the preview standing, and Control + P again
    /// ends the operation in the worker.
    #[test]
    fn the_print_key_opens_the_panel_and_ends_the_preview() {
        let mut host = granted(PrintLosses::Print);
        assert!(
            !host.print_list_lines().is_empty(),
            "the card is drawn while the panel is up"
        );
        host.press(&Key::Named(NamedKey::Escape));
        assert!(
            host.print.panel.is_none() && host.print.standing && host.stopped.is_none(),
            "Escape on the card takes the card down, not the worker"
        );
        control_p(&mut host);
        assert!(!host.print.standing, "the key again ends the preview");
        land(&mut host);
        assert!(host.stopped.is_none(), "{:?}", host.stopped);
    }

    /// **The press's job crosses each page and is submitted on this side** (ADR 9110): the route
    /// chosen, the worker counts both pages' losses, `--print-losses=print` lets the stamp's
    /// through, each page is asked as an errand of its own and drawn here, and the job reaches
    /// the loopback queue as one Print-Job carrying a PDF. The operation then ends in the worker
    /// and the card comes down.
    #[test]
    fn a_press_job_crosses_each_page_and_is_submitted_here() {
        let mut host = granted(PrintLosses::Print);
        let (address, served) = one_queue();
        host.hold_the_press_job(route_to(&address));
        assert!(host.busy(), "the hold went to the worker as an errand");
        turn_until(&mut host, "ended the job", |host| {
            host.print.job.is_none() && host.print.panel.is_none()
        });
        let body = served.join().expect("the queue's thread");
        assert_eq!(
            body.get(2..4),
            Some(&[0x00, 0x02][..]),
            "RFC 8011 section 4.2.1's Print-Job"
        );
        assert!(
            body.windows(5).any(|window| window == b"%PDF-"),
            "the job carries the spooled PDF"
        );
        assert!(
            !host.print.standing && host.stopped.is_none(),
            "{:?}",
            host.stopped
        );
    }

    /// **A job the worker's count refuses sends nothing**: at `--print-losses=refuse` the card
    /// says the refusal, naming the level and the stamp's object, and the list is back.
    #[test]
    fn a_press_job_the_workers_count_refuses_sends_nothing() {
        let mut host = granted(PrintLosses::Refuse);
        host.hold_the_press_job(route_to("ipp://127.0.0.1:9/printers/nowhere"));
        turn_until(&mut host, "decided the hold", |host| {
            host.print.holding.is_none() && !host.busy()
        });
        assert!(host.print.job.is_none(), "no job started");
        let said = host
            .print
            .panel
            .as_ref()
            .and_then(Panel::said)
            .unwrap_or_default()
            .to_owned();
        assert!(
            said.starts_with("nothing was printed")
                && said.contains("set to refuse such a job")
                && said.contains("object 4"),
            "the refusal names the level and the stamp: {said}"
        );
    }

    /// **A job whose pages need two papers asks before it is sent** (ADR 9680): the worker answers
    /// each page's size with its count, so the card says what may be cut while nothing has been
    /// drawn, whatever the level for the losses, and Escape leaves the list with nothing sent.
    #[test]
    fn a_press_job_of_two_page_sizes_asks_before_it_is_sent() {
        let mut host = granted_on(
            document(&[
                "<< /Type /Catalog /Pages 2 0 R >>",
                "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 900] >>",
            ]),
            PrintLosses::Print,
        );
        host.hold_the_press_job(route_to("ipp://127.0.0.1:9/printers/nowhere"));
        turn_until(&mut host, "decided the hold", |host| {
            host.print.holding.is_none() && !host.busy()
        });
        assert!(host.print.job.is_none(), "no job started");
        let lines = host.print_list_lines();
        assert!(
            lines
                .iter()
                .any(|line| line.text.contains("its pages are of several sizes")),
            "{lines:?}"
        );
        host.press(&Key::Named(NamedKey::Escape));
        assert!(
            host.print.job.is_none() && host.print.panel.is_some(),
            "nothing is sent, and the list stands"
        );
    }

    /// **A worker gone while a page is out ends the job with nothing sent**: the reader's abort
    /// while the first page is asked stops the job on the sentence naming the worker, the job
    /// ends without a Print-Job reaching the queue, and the card comes down.
    #[test]
    fn a_worker_gone_while_a_page_is_out_ends_the_job_with_nothing_sent() {
        let mut host = granted(PrintLosses::Print);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        listener
            .set_nonblocking(true)
            .expect("a listener that does not wait");
        let port = listener.local_addr().expect("its address").port();
        host.hold_the_press_job(route_to(&format!("ipp://127.0.0.1:{port}/printers/test")));
        turn_until(&mut host, "asked the first page", |host| {
            host.print.awaiting.is_some() && host.busy()
        });
        host.abort();
        turn_until(&mut host, "ended the job", |host| host.print.job.is_none());
        assert!(host.print.panel.is_none() && !host.print.standing);
        assert!(listener.accept().is_err(), "nothing reached the queue");
    }
}
