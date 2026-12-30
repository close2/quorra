//! Printing through the worker: GTK's print dialogue over this window, the job's pages asked of
//! the worker's viewer and drawn on this side (ADR 5261).
//!
//! **The dialogue is the in-process window's** ([`crate::host::printing::run_the_print_dialogue`]);
//! what this module supplies is [`PrintingWindow`] for a viewer behind a pipe. GTK's print
//! operation asks three things synchronously that only the worker answers, and GTK's thread never
//! waits on the pipe (ADR 5005), so each is answered without a wait:
//!
//! - **The dialogue's opening state and each page's paper** — §12.2's Table 147 (`Query::Preferences`)
//!   and Table 147's `/PickTrayByPDFSize` (`Query::PrintSize` of every page) — are asked by the
//!   courier in the exchange whose batch carried the grant (`Event::Printing`), and the dialogue
//!   opens on their answers. `request-page-setup` reads them here.
//! - **The job's hold** (ADR 4337 point 5, ADR 4797) moves from `begin-print` to the first
//!   `draw-page`, which defers its drawing (`gtk_print_operation_set_defer_drawing`): the courier
//!   asks `Query::PrintPage` of every chosen page and counts each answer's losses as it arrives,
//!   letting the display list go at its count, so no page's marks are held for the job. The
//!   count comes back as [`Printed::Counted`] and `viewer_host::printing::hold_counted` decides it
//!   — the decision every print route asks.
//! - **A refused job spools nothing**: the operation is cancelled and *then* its deferred page is
//!   finished. GTK 4.18.6's `gtk_print_operation_cancel` only sets a flag, which is read once the
//!   deferred page is finished, and `unix_end_run` returns before `gtk_print_job_send` when it is
//!   set; without the finish the operation waits on the page indefinitely (`doc/todo/15`).
//!
//! Each page's marks are then asked one page at a time, drawn off GTK's thread as
//! `viewer_host::printing::PrintingPage`, painted and finished, and Escape stops the page that is
//! drawing, as in the in-process window.
//!
//! **The press's route is offered here too** (ADR 9054). The worker sends each page's marks with
//! the press its output intent names, and this side — which holds the grant and the socket —
//! draws, spools and submits them through `viewer_host::print_route::PressPrint`, as the
//! in-process window does; the job's hold is asked once the dialogue chose the route, since GTK's
//! operation stops before the first `draw-page` that holds a toolkit job here.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::viewer_preferences::ViewerPreferences;
use viewer_confined::{Confined, ConfinedError, CrossedPage, Reply};
use viewer_core::{Command, Event, Printing, Query};
use viewer_host::printing::{Held, Loss, PrintingPage};

use viewer_host::print_route::{PressPrint, Progress};
use viewer_host::print_submission::PrintGrant;

use crate::host::printing::{
    PRINT_HELD, PressChosen, PrintingWindow, Spooling, TOO_MANY_PAGES, default_printer,
    drawing_note, finish_the_printed_page, not_to_print, run_the_print_dialogue,
    said_before_the_dialogue, stopped_at,
};

use super::ConfinedWindow;
use super::filling::later;

/// What a running job asks the worker after a batch's commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PrintAsk {
    /// The losses of these pages, zero-based: the job's hold.
    Count(Vec<usize>),
    /// This page's marks, zero-based, to draw for the printer.
    Page(usize),
    /// This page's marks and press, zero-based, to draw for the press's route (ADR 9054).
    Press(usize),
}

/// What the worker answered a print job with.
#[derive(Debug)]
pub(crate) enum Printed {
    /// What the dialogue opens on, asked in the exchange that carried `Event::Printing`.
    Opening(Box<Opening>),
    /// Every loss on the pages [`PrintAsk::Count`] named.
    Counted(Vec<Loss>),
    /// [`PrintAsk::Page`]'s page, or `None` where the worker's viewer answered no print page.
    Page(Option<Box<CrossedPage>>),
    /// [`PrintAsk::Press`]'s page, or `None` where the worker's viewer answered no print page.
    Pressed(Option<Box<CrossedPage>>),
}

/// §12.2's Table 147 and each page's size, as the dialogue opens on them.
#[derive(Debug)]
pub(crate) struct Opening {
    /// `Query::Preferences`, where the document was answered for.
    preferences: Option<ViewerPreferences>,
    /// `Query::PrintSize` of every page, in order.
    sizes: Vec<Option<pdf_render::Size>>,
}

/// The courier's half: what a batch's print job is answered with, asked after its commands.
///
/// A batch whose events grant a job is answered with its [`Opening`]; a batch carrying `ask` with
/// what it asked. The two never share a batch, since a job asks nothing before its dialogue
/// opens.
///
/// **What the opening costs** is one `PrintSize` round trip per page, made once per job on the
/// courier's thread: GTK's thread asks none of them, and the dialogue's tray box may be checked by
/// the reader for a document that did not ask for it, so every page's size is owed.
///
/// # Errors
///
/// The pipe's, which end the courier as any other question's do.
pub(super) fn ask(
    confined: &mut Confined,
    ask: Option<&PrintAsk>,
    events: &[Event],
) -> Result<Option<Printed>, ConfinedError> {
    if let Some(pages) = events.iter().find_map(|event| match event {
        Event::Printing { pages, .. } => Some(*pages),
        _ => None,
    }) {
        let preferences = match confined.query(Query::Preferences)? {
            Reply::Preferences(preferences) => Some(*preferences),
            _ => None,
        };
        // Grown as the answers arrive rather than reserved from the count the worker gave.
        let mut sizes = Vec::new();
        for page in 0..pages {
            sizes.push(match confined.query(Query::PrintSize(page))? {
                Reply::PrintSize(size) => Some(size),
                _ => None,
            });
        }
        return Ok(Some(Printed::Opening(Box::new(Opening {
            preferences,
            sizes,
        }))));
    }
    match ask {
        None => Ok(None),
        Some(PrintAsk::Count(pages)) => Ok(Some(Printed::Counted(
            confined
                .print_losses(pages)?
                .into_iter()
                .map(|(page, sentence)| Loss { page, sentence })
                .collect(),
        ))),
        Some(&PrintAsk::Page(page)) => Ok(Some(Printed::Page(
            confined.print_page(page)?.map(Box::new),
        ))),
        Some(&PrintAsk::Press(page)) => Ok(Some(Printed::Pressed(
            confined.print_page(page)?.map(Box::new),
        ))),
    }
}

/// Whether a grant runs GTK's print dialogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialogue {
    /// The dialogue runs, and GTK's operation raises the job's signals.
    Run,
    /// A test raises them itself, since GTK's operation finds no printer under `Xvfb` (ADR 5261).
    Driven,
}

/// A page the job deferred, waiting on the worker or on the reader.
struct Deferred {
    /// The sheet it is finished on.
    sheet: Rc<dyn Spooling>,
    /// Which page, zero-based.
    page: usize,
}

impl std::fmt::Debug for Deferred {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Deferred")
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

/// A print job, from the grant that opens its dialogue to the end that `Printing::Finish` sends.
#[derive(Debug, Default)]
pub(crate) struct PrintJob {
    /// How many pages the document has, as the grant said.
    pub(super) pages: usize,
    /// Each page's `Query::PrintSize`, asked with the grant.
    sizes: Vec<Option<pdf_render::Size>>,
    /// The job was held and may print: its losses were counted and the level let it through.
    counted: bool,
    /// What the next batch asks of the worker.
    pub(super) asking: Option<PrintAsk>,
    /// The page waiting on the worker's answer or the reader's.
    deferred: Option<Deferred>,
    /// The page drawing for the printer, and the sheet it is finished on.
    drawing: Option<(PrintingPage, Deferred)>,
    /// The sentence the job was refused with after `begin-print`, which it ends on.
    refused: Option<String>,
    /// §12.2's Table 147, which the dialogue opens on, until it does.
    preferences: Option<ViewerPreferences>,
    /// The core's grant, which the press's route is offered and submitted under (ADR 9054).
    grant: Option<PrintGrant>,
    /// The press's route, once the dialogue chose it.
    pressing: Option<Pressing>,
}

#[cfg(test)]
impl PrintJob {
    /// Whether a page of the job waits on the worker or on the reader.
    pub(super) fn has_deferred(&self) -> bool {
        self.deferred.is_some()
    }
}

/// The press's route in this window (ADR 9054): the worker sends each page's marks and press as it
/// already sends a printed page's, and this side — which holds the printer's grant — draws, spools
/// and submits them exactly as the in-process window does. The worker's system calls do not
/// change, and it names no path.
#[derive(Debug)]
enum Pressing {
    /// The dialogue chose it, and the job's hold is asked: GTK's operation was stopped in
    /// `begin-print`, before the first `draw-page` that holds a toolkit job here.
    Held(Box<PressChosen>),
    /// The job runs, and `awaiting` is the page whose marks are being asked of the worker.
    Running {
        /// The job, boxed as the chosen job is, since a window holds one of these at most.
        print: Box<PressPrint>,
        /// The page asked and not yet crossed, zero-based.
        awaiting: Option<usize>,
    },
}

/// The confined window, as the print dialogue asks it (ADR 5261).
pub(super) struct ConfinedPrinting(pub(super) Weak<RefCell<ConfinedWindow>>);

impl PrintingWindow for ConfinedPrinting {
    fn say(&self, note: &str) {
        let note = note.to_owned();
        later(&self.0, move |window| window.say(&note));
    }

    fn send(&self, command: Command) {
        later(&self.0, move |window| window.dispatch(command));
    }

    fn print_size(&self, page: usize) -> Option<pdf_render::Size> {
        let window = self.0.upgrade()?;
        let window = window.try_borrow().ok()?;
        window.print.as_ref()?.sizes.get(page).copied().flatten()
    }

    /// Holds nothing: the hold is the first `draw-page`'s, where it may defer.
    fn begin(&self, _pages: Vec<usize>) -> Option<String> {
        None
    }

    fn draw(&self, sheet: Rc<dyn Spooling>, page: i32) {
        // Deferred at once, whatever the window is doing: a page GTK took as drawn would be
        // spooled blank.
        sheet.defer();
        let Ok(page) = usize::try_from(page) else {
            sheet.finish();
            return;
        };
        if self.0.strong_count() == 0 {
            // The window has gone, and nothing will answer the page.
            sheet.cancel();
            sheet.finish();
            return;
        }
        later(&self.0, move |window| window.print_a_page(sheet, page));
    }

    fn end(&self) -> Option<String> {
        let window = self.0.upgrade()?;
        let Ok(mut window) = window.try_borrow_mut() else {
            // Ended on the window's next turn, and its sentence said there.
            later(&self.0, |window| {
                if let Some(refused) = window.end_the_print_job() {
                    window.say(&refused);
                }
            });
            return None;
        };
        window.end_the_print_job()
    }

    /// The grant `Event::Printing` carried: this side spools the pages that cross and submits
    /// them under it (ADR 9054). Asked inside the dialogue's own idle turn, when the window is not
    /// borrowed.
    fn press_grant(&self) -> Option<PrintGrant> {
        let window = self.0.upgrade()?;
        let window = window.try_borrow().ok()?;
        window.print.as_ref()?.grant
    }

    fn press(&self, chosen: PressChosen) {
        later(&self.0, move |window| window.start_the_press_print(chosen));
    }
}

impl ConfinedWindow {
    /// Ctrl+P: §7.6.4.2's bit 3 asked of the worker's viewer, whose grant (`Event::Printing`)
    /// opens the dialogue, as the in-process window's does.
    pub(super) fn ask_to_print(&mut self) {
        if self.print.is_some() {
            self.say(PRINT_HELD);
            return;
        }
        match viewer_host::print_key(default_printer()) {
            viewer_host::PrintKey::Ask(command) => self.dispatch(command),
            viewer_host::PrintKey::End(said) => self.say(said),
        }
    }

    /// What the courier answered a print job with this exchange.
    pub(super) fn print_answered(&mut self, printed: Option<Printed>) {
        match printed {
            None => {}
            Some(Printed::Opening(opening)) => {
                let Opening { preferences, sizes } = *opening;
                self.print = Some(PrintJob {
                    pages: sizes.len(),
                    sizes,
                    preferences,
                    ..PrintJob::default()
                });
            }
            Some(Printed::Counted(losses)) => self.print_counted(losses),
            Some(Printed::Page(page)) => self.print_crossed(page),
            Some(Printed::Pressed(page)) => self.press_crossed(page),
        }
    }

    /// `Event::Printing`: the dialogue, opened on the answers that crossed with the grant.
    pub(super) fn print_granted(&mut self, granted: &Event) {
        let Event::Printing {
            pages,
            fidelity,
            scaling_held,
            ..
        } = *granted
        else {
            return;
        };
        let job = self.print.get_or_insert_with(PrintJob::default);
        job.pages = pages;
        job.grant = PrintGrant::of(granted);
        let preferences = job.preferences.take().unwrap_or_default();
        if self.print_dialogue == Dialogue::Driven {
            return;
        }
        let Ok(count) = i32::try_from(pages) else {
            self.say(TOO_MANY_PAGES);
            drop(self.end_the_print_job());
            return;
        };
        let defaults = viewer_host::PrintDefaults::of(&preferences);
        for note in said_before_the_dialogue(&defaults, scaling_held, fidelity) {
            self.say(note);
        }
        run_the_print_dialogue(
            self.window.clone().upcast(),
            count,
            fidelity,
            defaults,
            scaling_held,
            Rc::new(ConfinedPrinting(self.me.clone())),
        );
    }

    /// `draw-page`, deferred: the job's hold asked of the worker before its first page, then each
    /// page's marks.
    pub(super) fn print_a_page(&mut self, sheet: Rc<dyn Spooling>, page: usize) {
        let Some(job) = self.print.as_mut() else {
            // The job ended while the page waited for this turn.
            sheet.cancel();
            sheet.finish();
            return;
        };
        job.asking = Some(if job.counted {
            PrintAsk::Page(page)
        } else {
            PrintAsk::Count(sheet.chosen(job.pages))
        });
        job.deferred = Some(Deferred { sheet, page });
        self.reask = true;
        self.send_held();
    }

    /// The job's losses, counted by the courier: `viewer_host::printing::hold_counted` at the
    /// reader's `--print-losses=`, as every print route decides it.
    pub(super) fn print_counted(&mut self, losses: Vec<Loss>) {
        match viewer_host::printing::hold_counted(losses, self.confining.print_losses) {
            Held::Print { said } => {
                if let Some(said) = said {
                    self.say(&said);
                }
                self.print_held_through();
            }
            Held::Refuse(said) => self.refuse_the_print(said),
            Held::Ask {
                question,
                each,
                declined,
            } => {
                let me = self.me.clone();
                // Not through `put_the_question`: the list is bounded already, and this window scrolls it.
                self.raise(super::asking::Dialogue::Question {
                    title: viewer_host::printing::PRINT_LOSSES_TITLE.to_owned(),
                    words: question.with_each(&each),
                    answers: viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
                    answer: Rc::new(move |proceed| {
                        let declined = declined.clone();
                        later(&me, move |window| {
                            if proceed {
                                window.print_held_through();
                            } else {
                                window.refuse_the_print(declined);
                            }
                        });
                    }),
                });
            }
        }
    }

    /// The hold let the job through: the deferred page's marks are asked, or the press's job
    /// starts.
    fn print_held_through(&mut self) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        job.counted = true;
        if let Some(Pressing::Held(chosen)) = job.pressing.take() {
            self.run_the_press_print(*chosen);
            return;
        }
        if let Some(deferred) = &job.deferred {
            job.asking = Some(PrintAsk::Page(deferred.page));
            self.reask = true;
            self.send_held();
        }
    }

    /// The job spools nothing and ends on `said`: cancelled, and *then* its deferred page
    /// finished, which is the order GTK 4.18.6 needs to end the operation without sending it.
    fn refuse_the_print(&mut self, said: String) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        if job.pressing.is_some() {
            // GTK's operation is already over, so nobody asks `end` for the sentence: the job
            // ends here and says it.
            drop(self.end_the_print_job());
            self.say(&said);
            return;
        }
        job.refused = Some(said);
        if let Some(deferred) = job.deferred.take() {
            deferred.sheet.cancel();
            deferred.sheet.finish();
        }
    }

    /// The deferred page's marks, crossed: drawn off GTK's thread, painted and finished once drawn.
    fn print_crossed(&mut self, crossed: Option<Box<CrossedPage>>) {
        let Some(deferred) = self.print.as_mut().and_then(|job| job.deferred.take()) else {
            return;
        };
        let Some(crossed) = crossed else {
            let why = not_to_print(deferred.page);
            self.say(&why);
            deferred.sheet.stop_on(stopped_at(&why));
            deferred.sheet.finish();
            return;
        };
        let CrossedPage {
            page,
            list,
            target,
            reports,
            ..
        } = *crossed;
        let drawing = PrintingPage::crossed(page, list, target, reports);
        self.say(&drawing_note(page, deferred.sheet.of()));
        if let Some(job) = self.print.as_mut() {
            job.drawing = Some((drawing, deferred));
        }
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::printing::POLL, move || {
            let Some(window) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // A window inside a turn of its own is looked at on the next tick.
            let Ok(mut window) = window.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            if window.mind_the_printed_page() {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// The press's route, chosen in the dialogue (ADR 9054): the job's hold asked of the worker
    /// over the chosen pages first, since GTK's operation was stopped before the first `draw-page`
    /// that holds a toolkit job in this window.
    fn start_the_press_print(&mut self, chosen: PressChosen) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        job.asking = Some(PrintAsk::Count(
            chosen.pages.iter().flatten().copied().collect(),
        ));
        job.pressing = Some(Pressing::Held(Box::new(chosen)));
        self.reask = true;
        self.send_held();
    }

    /// The hold let the press's job through: it starts, each page asked of the worker in turn
    /// and drawn, spooled and submitted on this side — the in-process window's
    /// `start_the_press_print`, with the pages crossing in place of an in-process viewer's
    /// answers. Escape stops it with nothing sent.
    fn run_the_press_print(&mut self, chosen: PressChosen) {
        let Some(grant) = self.print.as_ref().and_then(|job| job.grant) else {
            // No grant, no press offer: the dialogue could not have chosen this route.
            return;
        };
        // The job spools in the press's colourants, so the worker draws its pages for that press
        // (§11.4.7's output device, ADR 9174).
        self.dispatch(Command::Print(Printing::OntoPress));
        let Some(job) = self.print.as_mut() else {
            return;
        };
        let title = self.window.title().map(|title| title.to_string());
        let queue = chosen.route.queue().to_owned();
        job.pressing = Some(Pressing::Running {
            print: Box::new(PressPrint::start_job(
                chosen.route,
                grant,
                chosen.dpi,
                chosen.pages,
                title.unwrap_or_else(|| queue.clone()),
                chosen.template,
            )),
            awaiting: None,
        });
        self.say(&format!(
            "printing to {queue} with the inks of the press the document was made for"
        ));
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::printing::POLL, move || {
            let Some(window) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // A window inside a turn of its own is looked at on the next tick.
            let Ok(mut window) = window.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            if window.mind_the_press_print() {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// The press's job looked at once: the next page's sheet sent and its marks asked of the
    /// worker, or the job ended on its sentence. Answers whether it is over. Nothing is looked at
    /// while a page is being asked, since [`PressPrint::wait`] would hand on the next.
    fn mind_the_press_print(&mut self) -> bool {
        let Some(job) = self.print.as_mut() else {
            return true;
        };
        let Some(Pressing::Running { print, awaiting }) = job.pressing.as_mut() else {
            return true;
        };
        if awaiting.is_some() {
            return false;
        }
        let (scale, of) = (print.scale(), print.of());
        match print.wait(std::time::Duration::ZERO) {
            Progress::Waiting => false,
            Progress::Next(index) => {
                *awaiting = Some(index);
                let size = job.sizes.get(index).copied().flatten();
                job.asking = Some(PrintAsk::Press(index));
                // §12.5.6.22's media is the page's own on the press's route, so it reaches the
                // worker ahead of the page, in the same batch (ADR 8958).
                if let Some(size) = size {
                    self.dispatch(Command::Print(Printing::Paper(
                        viewer_host::print_route::own_size_sheet(size, scale),
                    )));
                }
                self.say(&drawing_note(index, i32::try_from(of).unwrap_or(i32::MAX)));
                self.reask = true;
                self.send_held();
                false
            }
            Progress::Over { notes, ending } => {
                for note in &notes {
                    self.say(note);
                }
                drop(self.end_the_print_job());
                self.say(&ending);
                true
            }
        }
    }

    /// The asked page's marks and press, crossed: drawn off GTK's thread for the press's job, or
    /// the job stopped where the worker answered no print page.
    fn press_crossed(&mut self, crossed: Option<Box<CrossedPage>>) {
        let Some(Pressing::Running { print, awaiting }) =
            self.print.as_mut().and_then(|job| job.pressing.as_mut())
        else {
            return;
        };
        let Some(index) = awaiting.take() else {
            return;
        };
        let rendering = print.rendering();
        print.start_crossed(
            index,
            crossed.map(|crossed| {
                let CrossedPage {
                    page,
                    list,
                    target,
                    reports,
                    press,
                } = *crossed;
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

    /// The page drawing for the printer, looked at once, and finished on its sheet once its draw
    /// is over. Answers whether it is.
    fn mind_the_printed_page(&mut self) -> bool {
        let Some(job) = self.print.as_mut() else {
            return true;
        };
        let Some((drawing, _)) = job.drawing.as_mut() else {
            return true;
        };
        if !drawing.wait_within(std::time::Duration::ZERO) {
            return false;
        }
        let Some((drawing, deferred)) = job.drawing.take() else {
            return true;
        };
        for note in finish_the_printed_page(drawing, &*deferred.sheet) {
            self.say(&note);
        }
        true
    }

    /// Escape while a page draws for the printer: the draw stops at its next command, and the
    /// job ends at that page (ADR 4127). Answers whether a page was drawing.
    pub(super) fn stop_the_printing(&mut self) -> bool {
        if let Some(Pressing::Running { print, .. }) =
            self.print.as_mut().and_then(|job| job.pressing.as_mut())
        {
            print.stop();
            return true;
        }
        let Some((drawing, _)) = self.print.as_ref().and_then(|job| job.drawing.as_ref()) else {
            return false;
        };
        drawing.stop();
        true
    }

    /// The worker is gone while a page waited on it: the job spools nothing more, and says why.
    pub(super) fn print_lost(&mut self, why: &str) {
        let lost = format!("the confined viewer it asked for the page is gone ({why})");
        match self.print.as_mut().and_then(|job| job.pressing.as_mut()) {
            Some(Pressing::Running { print, awaiting }) if awaiting.is_some() => {
                // Nothing will cross for the page asked, so the job is looked at again.
                *awaiting = None;
                print.stop_on(lost);
                return;
            }
            Some(Pressing::Held(_)) => {
                self.refuse_the_print(format!("nothing was printed: {lost}"));
                return;
            }
            _ => {}
        }
        if self
            .print
            .as_ref()
            .is_some_and(|job| job.deferred.is_some())
        {
            self.refuse_the_print(format!("printing ended: {lost}"));
        }
    }

    /// The document closes over its job: a deferred page is cancelled and finished, which lets GTK's
    /// operation end, a press's job sends nothing more, and what ended is said.
    pub(super) fn print_closed(&mut self) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        if let Some(deferred) = job.deferred.take() {
            deferred.sheet.cancel();
            deferred.sheet.finish();
        }
        if let Some(Pressing::Running { print, .. }) = job.pressing.as_mut() {
            print.stop();
        }
        drop(self.end_the_print_job());
        self.say("printing ended: the document closed before its print job was over");
    }

    /// The job is over: §8.11.4.5's groups revert in the worker's viewer and the inputs are let
    /// go. Answers the sentence the job was refused with after `begin-print`, where it was.
    pub(super) fn end_the_print_job(&mut self) -> Option<String> {
        let job = self.print.take()?;
        if let Some((drawing, deferred)) = job.drawing {
            drawing.stop();
            deferred.sheet.cancel();
            deferred.sheet.finish();
        }
        self.dispatch(Command::Print(Printing::Finish));
        job.refused
    }

    /// What the window says of an input the job holds, where one does (ADR 4351): a page turned
    /// or a tab chosen mid-job would leave the worker's viewer under the print operation's
    /// intent.
    pub(super) fn print_holding(&self) -> Option<&'static str> {
        self.print.is_some().then_some(PRINT_HELD)
    }
}
