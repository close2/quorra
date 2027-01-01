//! The confined worker's life: starting it, opening the document in it, stopping it, and starting another when it dies.
//!
//! Methods of [`crate::Host`], which this file continues (ADR 2352).

use std::time::Instant;

use viewer_confined::{Canceller, Confined, ConfinedError, Reopen, Resume};
use viewer_core::Command;
use viewer_host::kept_edits::{Goes, WINDOW_STOPPED, not_done};
use viewer_host::trace::Topic;
use viewer_ui::chrome::Chrome;

use crate::exchange::Held;
use crate::{DOCUMENT, Host, OVERSIZE, Opened, Presentation, start_worker};

impl Host {
    /// Starts a confined worker, and offers it the machine's faces where this host was asked to.
    ///
    /// One function rather than two call sites, because the first worker and the one that replaces
    /// a dead one must be given the same thing: a window whose *second* worker lost the port would
    /// draw a page differently after a crash, which is the shape nobody would look for.
    fn start_confined(&self, canceller: &Canceller) -> Result<Confined, ConfinedError> {
        start_worker(canceller, self.faces, self.resuming.memory())
    }

    /// Starts the worker and opens the document in it on a thread of its own, while the window
    /// and the graphics device come up on this one (ADR 1539).
    ///
    /// **The launch path's overlap, in this window's shape.** The worker is a process, so what
    /// the thread holds is a pipe: it starts the worker, tells it there is no viewport yet, and
    /// sends `Command::Open`, and the worker interprets page one with nothing to render it into
    /// (`viewer_confined::worker`'s `perform` calls `Viewer::anticipate` after an open). Decoding
    /// stays where it was, inside the confined process; this thread is in the unconfined host and
    /// reads only the file's descriptor and the worker's frames (trap 83 is about the other side).
    /// The first `Resize` after the join then goes straight to the page's marks.
    pub(crate) fn anticipate(&mut self) {
        let (path, faces, canceller, trace, reader, restrict) = (
            self.file.path().to_owned(),
            self.faces,
            self.canceller.clone(),
            self.trace,
            self.reader.clone(),
            self.restrict(),
        );
        let memory = self.resuming.memory();
        self.opening = Some(viewer_host::Loading::start_reporting(move |progress| {
            let starting = Instant::now();
            let mut confined =
                start_worker(&canceller, faces, memory).map_err(|e| e.to_string())?;
            // The worker relays how far its page has got inside the exchange this thread waits on,
            // and the window reads the figure this stores it in (ADR 1811).
            confined.report_progress_to(progress);
            trace.say(
                Topic::Launch,
                format_args!(
                    "worker started and confined in {:.1} ms",
                    starting.elapsed().as_secs_f64() * 1e3
                ),
            );
            // Opened rather than read: the file crosses to the worker as its descriptor beside
            // `Command::Open`, and this side holds no byte of it (ADR 0812).
            let bytes = pdf_syntax::FileBytes::on_disk(&path)
                .map_err(|problem| format!("cannot open {}: {problem}", path.display()))?;
            // The reader's policy before the document, for `Command::Restrict`'s reason: a policy
            // applied halfway through is not a policy. Read here, on this side's filesystem, and
            // carried across the wire as bytes (ADR 1580).
            let supply = reader.commands();
            for refusal in &supply.refused {
                viewer_host::say!("note: {refusal}");
            }
            // No viewport until the window has one, first: the worker's own starting size would
            // have page one drawn at a size nobody asked for. Then the policies and the open, all
            // sent before the first answer is read, so the worker goes from one to the next
            // without waiting for this thread between them (ADR 4301).
            let mut opening = vec![Command::Resize {
                width: 0,
                height: 0,
                scale: 1.0,
            }];
            opening.extend(supply.commands);
            let handed = bytes.clone();
            opening.extend([
                restrict,
                // This window has no control of a toolkit's to lay over a check box, so the page
                // shows one where the file gives it no look (ADR 11363).
                Command::Delegate(pdf_model::view::WidgetAppearances::Operated),
                OVERSIZE,
                Command::Open {
                    id: DOCUMENT,
                    bytes,
                    password: None,
                    fragment: None,
                },
            ]);
            let mut events = confined.handle_all(&opening).map_err(|e| e.to_string())?;
            trace.say(Topic::Launch, format_args!("document opened in the worker"));
            // Page one read while the device comes up, as `quorra` reads it on its opening thread
            // (ADR 1539): an exchange of its own, so the open above was answered without it (ADR
            // 4271).
            events.extend(confined.anticipate().map_err(|e| e.to_string())?);
            trace.say(Topic::Launch, format_args!("page one read in the worker"));
            Ok(Opened {
                confined,
                events,
                handed,
            })
        }));
    }

    /// The reader's levels for a document's restrictions, as the worker is told them before its
    /// document: `Command::Restrict` for the whole window, so the worker answers form filling,
    /// saving, selection and copying as the other windows' viewers do.
    ///
    /// ADR 1190's rule is that "a host owes the control for an operation exactly when it can
    /// perform that operation", and this window fills, commits and saves forms (ADRs 1592, 1987),
    /// so it owes the reader the levels. `Off` is the default, the reader-favouring end
    /// (`CLAUDE.md` principle 3), so a reader who sets nothing is refused nothing (ADR 3042).
    pub(crate) const fn restrict(&self) -> Command {
        Command::Restrict(viewer_core::RestrictionScope::Window(self.restrictions))
    }

    /// The worker is gone or unusable; every later command is declined with this sentence.
    ///
    /// The handle is dropped here rather than kept: dropping a `Confined` kills and **reaps** its
    /// worker, and a host that only cancelled would sit beside a zombie for the rest of the
    /// window's life — observed in this program's own first abort, `pdf-view-worker` `<defunct>`
    /// until exit.
    ///
    /// The sentence can carry a worker's words, so it reaches the terminal and the title escaped
    /// and bounded (review 2385's W02, ADR 4040).
    pub(crate) fn stop(&mut self, said: String) {
        use viewer_host::untrusted::{SENTENCE_BYTES, escaped};
        let said = if said.len() > SENTENCE_BYTES || said.chars().any(escaped) {
            viewer_host::untrusted::said(&said, SENTENCE_BYTES)
        } else {
            said
        };
        viewer_host::say!("{said}");
        // The first change of all may be what the worker is out with, and it has raised no mark for it.
        if self.holds_unsaved_work() {
            let _ = self.edits.told(true);
        }
        // A print operation was the worker's, and it went with it.
        self.print_lost(&said);
        self.stopped = Some(said);
        self.confined = None;
        self.the_worker_is_gone();
        if let Some(said) = self.kept.abandoned() {
            viewer_host::say!("note: {said}");
        }
        self.edits_lost();
        // Nothing is left to do what the reader did meanwhile, and nothing is being waited for.
        let waited = take_what_goes(&mut self.held, &mut self.typing, Goes::Changes);
        if let Some(said) = not_done(&waited, WINDOW_STOPPED) {
            viewer_host::say!("note: {said}");
        }
        self.held.clear();
        self.waiting = None;
        self.retitle();
        self.show_why_it_is_empty();
    }

    /// Puts why the window stopped on the window itself where no page is on it: a title is cut short, and
    /// a person who began this from a desktop has no terminal to read (ADR 11575).
    fn show_why_it_is_empty(&mut self) {
        if self.window.is_none() || self.screen.shows_a_page() {
            return;
        }
        if self.chrome.is_none() {
            match Chrome::new() {
                Ok(chrome) => self.chrome = Some(chrome),
                Err(said) => {
                    viewer_host::say!("note: this build cannot draw words on its window ({said})");
                    return;
                }
            }
        }
        self.card_changed();
    }

    /// What went with the worker whether another is started or not: the prompt about a file it held,
    /// and the button it was told is down.
    pub(crate) fn the_worker_is_gone(&mut self) {
        self.on_button = None;
        // The edits are made again and the focus is not, so typing goes on without it.
        self.typing_goes_on = self.typing.is_some();
        if self.password.shown {
            drop(self.password.take());
            self.card_changed();
        }
    }

    /// Every edit no save had written is gone: said in the window, whose mark then claims nothing
    /// that is no longer anywhere (ADR 9568).
    fn edits_lost(&mut self) {
        if let Some(lost) = self.edits.worker_gone() {
            viewer_host::say!("note: {lost}");
        }
    }

    /// The confined viewer answered with a refusal instead of a message: another worker, or not.
    ///
    /// **A dead worker is one page's breach, not the document's end**, and this is where that is
    /// decided. `viewer_confined::Resuming` owns the decision — which refusals are worth another
    /// worker, and how many in a row — because it is the part two confined hosts must not disagree
    /// about; what is here is what only a host has: the file, the window, and the page.
    ///
    /// The dead handle is dropped now rather than at the resume, for the reason [`Host::stop`]
    /// drops it: a `Confined` reaps its worker where a `Canceller` only kills, and a window with
    /// a `<defunct>` process beside it is what the first abort in this program's life left behind.
    pub(crate) fn died(&mut self, problem: &ConfinedError) {
        // Whether another worker starts or not, the print operation was this one's (ADR 9110).
        self.print_lost(&problem.to_string());
        match self.resuming.after(problem) {
            Resume::Stop => self.stop(problem.to_string()),
            Resume::Reopen(reopen) => {
                self.confined = None;
                self.the_worker_is_gone();
                // A press or a Tab the worker had, and with it where the keyboard was going: what was
                // typed behind it was for a field nobody will name now (ADR 10371).
                self.astray |= self.settling;
                let death = self.kept.worker_died();
                for said in death.said {
                    viewer_host::say!("note: {said}");
                }
                if death.lost {
                    self.edits_lost();
                }
                // The document scope's levels are the reader's for this document, which the
                // restart reopens: kept for its `Opened` (ADR 7254).
                self.carried_departures = Some(self.departures);
                viewer_host::say!(
                    "{problem}; starting another and returning to page {} at the magnification \
                     and position the reader was at — attempt {} of {}.",
                    reopen.view.page.saturating_add(1),
                    reopen.attempt,
                    reopen.of
                );
                self.heading = format!(
                    "{} — restarting the confined viewer ({} of {})",
                    self.name(),
                    reopen.attempt,
                    reopen.of
                );
                self.retitle();
                self.resume = Some(reopen);
            }
        }
    }

    /// Starts another worker for the same document and puts the reader back on their page.
    ///
    /// The pages already on the screen are left exactly where they are — `doc/todo/37`'s
    /// show-what-it-had, and the reason nothing here forgets them: they are pixels and marks this
    /// side already holds, and a window that blanked while it recovered would tell the reader
    /// something worse than the truth. The next frame replaces them, page by page, when it lands.
    ///
    /// The resume sends the extent, the document and the view, and the edits the last worker was
    /// sent follow once the document is open ([`Host::make_again`]), once: a worker they end is
    /// replaced by one that is not sent them (ADR 9824). If the document's own open is what kills a
    /// worker, this fails again and `Resuming`'s budget ends it.
    ///
    /// **The view is one command and not three** (ADR 0737): [`Command::View`] states the page,
    /// the magnification and the offset together, in the values [`viewer_core::Query::View`]
    /// answered with, which is what makes the restore exact. Replaying a `GoTo`, a `Zoom` and a `Scroll` of the
    /// difference would land near it and would need this window to know which of the three resets
    /// the others.
    pub(crate) fn reopen(&mut self, reopen: Reopen) {
        if self.stopped.is_some() {
            return;
        }
        let bytes = match self.file.for_a_new_worker() {
            Ok(bytes) => bytes,
            Err(problem) => {
                self.stop(format!(
                    "cannot open {}: {problem}",
                    self.file.path().display()
                ));
                return;
            }
        };
        let (held, typing) = (&mut self.held, &mut self.typing);
        let handed = self
            .kept
            .handed_again(self.file.is_the_same_again(), |goes| {
                take_what_goes(held, typing, goes)
            });
        if let Some(said) = handed.said {
            viewer_host::say!("note: {said}");
        }
        if handed.lost {
            self.edits_lost();
            self.retitle();
        }
        if !handed.same {
            // The levels the reader set for the document were set for the one that has gone.
            self.departures = viewer_core::RestrictionOverride::NONE;
            self.carried_departures = None;
        }
        let password = self.file.password();
        // The dead worker's question went with its viewer, and the new one's numbers begin again.
        self.follow_the_file(&viewer_core::Event::Closed(DOCUMENT));
        self.take_down_the_card();
        // A canceller of its own, because a cancellation holds the worker it was made for: the
        // old one names a process that has already been reaped, and Escape must reach the new one.
        let canceller = Canceller::new();
        let starting = Instant::now();
        let confined = match self.start_confined(&canceller) {
            Ok(confined) => confined,
            Err(problem) => {
                self.stop(problem.to_string());
                return;
            }
        };
        self.trace.say(
            Topic::Launch,
            format_args!(
                "worker started again and confined in {:.1} ms",
                starting.elapsed().as_secs_f64() * 1e3
            ),
        );
        // Asked of the new worker rather than assumed from the old one: a kernel's answer is
        // about the process that asked, and a person relying on the sandbox is owed each one.
        if let Some(short) = confined.confinement().shortfall() {
            viewer_host::say!("confinement shortfall: {short}");
        }
        self.canceller = canceller;
        self.confined = Some(confined);

        // The restart goes in front of whatever the reader did while the last worker was dying:
        // those acts are for the view this puts back.
        self.ahead_of_the_held(|host| {
            if let Some(window) = host.window.as_ref() {
                let extent = window.inner_size();
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a display's scale factor is a small ratio"
                )]
                let scale = window.scale_factor() as f32;
                host.dispatch(Command::Resize {
                    width: extent.width,
                    height: extent.height,
                    scale,
                });
            }
            // The new worker is a new viewer, so it is told again what the first one was told.
            let restrict = host.restrict();
            for command in host
                .reader
                .commands()
                .commands
                .into_iter()
                .chain([restrict, OVERSIZE])
            {
                host.dispatch(command);
            }
            host.dispatch(Command::Open {
                id: DOCUMENT,
                bytes,
                // The one it was opened with, so a restart asks for nothing already given.
                password,
                fragment: None,
            });
            // Ahead of the view, which may be of a page the open sequence first ran without.
            let presented = host.report_due.reopening(handed.same);
            if let Some(reopened) = host.kept.reopened(DOCUMENT, presented) {
                host.dispatch(reopened);
            }
            host.dispatch(Command::View(handed.view.unwrap_or(reopen.view)));
            // What the reader did after the frame that view is of. It waits with the view behind the
            // edits made again, which put back an earlier one. Taken in any case, since in another
            // document it is owed to nobody.
            let again = host.resuming.again();
            if handed.same && handed.view.is_none() {
                for command in again {
                    host.dispatch(command);
                }
            }
        });
    }

    /// The reader's abort: ends the worker and takes back the drawing thread, blocking on
    /// neither.
    ///
    /// `doc/todo/15` asked for exactly this pair — the `Canceller` is the kill the document
    /// cannot decline (ADR 0241), and the interrupt is what reaches the draw a kill does not,
    /// because on the marks arm the drawing is this side's (ADR 0650).
    pub(crate) fn abort(&mut self) {
        self.drawing.superseded(false);
        self.canceller.cancel();
        self.stop(format!(
            "aborted: the confined viewer for {} was ended by the reader",
            self.file.path().display()
        ));
    }

    /// Ends a worker that is still performing something as this window leaves.
    ///
    /// The command's thread holds the worker's handle, and a process that leaves does not run that
    /// thread's drop, which is what would otherwise have ended it: the worker would draw on into a
    /// pipe nobody reads. The kill is the abort's own (ADR 0241).
    pub(crate) fn end_a_busy_worker(&self) {
        if self.busy() {
            self.canceller.cancel();
        }
    }

    /// Takes in the worker and the document the opening thread started, and tells it the
    /// window's size as it is now.
    pub(crate) fn take_the_opening(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let extent = window.inner_size();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        let scale = window.scale_factor() as f32;
        if self.loading.take().is_some() {
            viewer_host::tell!("note: {}", viewer_host::loading::READ);
        }
        // A reader who pressed Escape while the bar was up has ended this worker already, and the
        // window says so; what the thread then answers is the cancel it was told.
        if self.stopped.is_some() {
            drop(self.opening.take().map(viewer_host::Loading::join));
            self.retitle();
            return;
        }
        let opened = match self.opening.take().map(viewer_host::Loading::join) {
            Some(Ok(Ok(opened))) => opened,
            Some(Ok(Err(problem))) => {
                self.stop(problem);
                return;
            }
            Some(Err(_)) => {
                self.stop("the thread opening the document panicked".to_owned());
                return;
            }
            None => {
                self.stop("no document was opened for this window".to_owned());
                return;
            }
        };
        self.trace
            .say(Topic::Launch, format_args!("document joined"));
        // A kernel can refuse what a build offers, and a person relying on the sandbox is owed
        // the difference out loud (`Confined::confinement` is a report, not a promise).
        if let Some(short) = opened.confined.confinement().shortfall() {
            viewer_host::say!("confinement shortfall: {short}");
        }
        self.confined = Some(opened.confined);
        self.file.handed_to_a_new_worker(opened.handed);
        // The size sent below is the window's now, so a size taken while the open was out is owed
        // to nobody; the keys taken then go after what the open itself caused (ADR 1827).
        self.held.retain(|held| {
            !matches!(
                held,
                Held::Command {
                    command: Command::Resize { .. },
                    ..
                }
            )
        });
        self.ahead_of_the_held(|host| {
            host.the_answers(opened.events, None);
            host.dispatch(Command::Resize {
                width: extent.width,
                height: extent.height,
                scale,
            });
        });
        // A window with nothing on the screen yet waits for page one instead of polling for it,
        // out of the launch's one-refresh budget (ADR 0678) — same rule, same numbers, third
        // window. Behind a device that wait is for the first frame the render thread finishes,
        // asked for by the frame pull inside the open's dispatch; under `--cpu`, and for a
        // device-refused fallback, it is the drawing thread's.
        if let Some(Presentation::Device(device)) = self.presentation.as_mut()
            && let Some(landed) = device.settle(viewer_host::drawing::SETTLE)
        {
            self.frame_landed(landed);
        }
        for mut finished in self.drawing.settle(viewer_host::drawing::SETTLE) {
            self.declined_in(
                finished.request.page,
                std::mem::take(&mut finished.declined),
            );
            self.screen.landed(finished);
        }
        self.redraw();
    }

    /// Puts the worker's figure for the page in the title, and says so once on the way in.
    pub(crate) fn mind_the_opening(&mut self) {
        let Some(reading) = self
            .opening
            .as_ref()
            .and_then(viewer_host::Loading::showing)
        else {
            return;
        };
        let sentence = viewer_host::loading::reading(reading);
        let said = match viewer_host::loading::bar(reading, 20) {
            Some(bar) => format!("{bar} {sentence}"),
            None => sentence.clone(),
        };
        if self.loading.as_deref() == Some(said.as_str()) {
            return;
        }
        if self.loading.is_none() {
            viewer_host::tell!("note: {sentence}");
        }
        self.loading = Some(said);
        self.retitle();
    }
}

/// Takes what `goes` out of `held`, and where a change does, the keys with it: a key types into the
/// field that has the keyboard, or undoes, and what it would have been typed behind is gone. `typing`
/// ends with the edits it was one of; the keys typed there are named as the entry they were part of.
/// A key that only moves the reader stays, as the command it means does ([`Goes::takes`]): pressed on
/// the page and not in a field, it is as good in the document that opened. A point measured is one
/// of the document's as well.
pub(crate) fn take_what_goes(
    held: &mut std::collections::VecDeque<Held>,
    typing: &mut Option<pdf_model::view::QualifiedName>,
    goes: Goes,
) -> Vec<Command> {
    let keys_go = goes != Goes::Answers;
    let mut typed = if keys_go { typing.take() } else { None };
    let typed_into_a_field = typed.is_some();
    let mut gone = Vec::new();
    for one in std::mem::take(held) {
        match one {
            Held::Command { command, .. } if goes.takes(&command) => gone.push(command),
            Held::Key {
                ref key, modifiers, ..
            } if keys_go && (typed_into_a_field || !moves_the_reader(key, modifiers, goes)) => {
                if let Some(field) = typed.take() {
                    gone.push(Command::Edit(viewer_core::Edit::SetField {
                        field,
                        value: viewer_core::Entered::Cleared,
                    }));
                }
            }
            Held::Click { cursor, state, .. } if goes.takes(&pointer(cursor, state)) => {
                gone.push(pointer(cursor, state));
            }
            Held::Chosen { .. } if keys_go => {}
            Held::Point { .. } if matches!(goes, Goes::Everything | Goes::AllButAnswers) => {}
            other => held.push_back(other),
        }
    }
    gone
}

/// One end of a click as the command it is where it turns no button.
pub(crate) fn pointer(at: (f32, f32), state: winit::event::ElementState) -> Command {
    Command::Pointer {
        at,
        action: match state {
            winit::event::ElementState::Pressed => viewer_core::PointerAction::Pressed,
            winit::event::ElementState::Released => viewer_core::PointerAction::Released,
        },
    }
}

/// Whether `key`, pressed on the page with `modifiers`, means a command that is not among those that
/// `goes` takes, or a scroll.
fn moves_the_reader(
    key: &winit::keyboard::Key,
    modifiers: winit::keyboard::ModifiersState,
    goes: Goes,
) -> bool {
    let Some(stated) = viewer_ui::winit_input::stated(&key.as_ref()) else {
        return false;
    };
    let held = viewer_ui::winit_input::held(modifiers);
    match viewer_host::meaning(
        viewer_ui::winit_input::SYSTEM,
        stated,
        held,
        viewer_host::Mode::Reading,
        viewer_host::Waiting::Nothing,
    ) {
        Some(viewer_host::Meaning::Send(command)) => !goes.takes(&command),
        Some(viewer_host::Meaning::Window(act)) => {
            matches!(act, viewer_host::WindowAct::ScrollBy(_))
        }
        None => false,
    }
}
