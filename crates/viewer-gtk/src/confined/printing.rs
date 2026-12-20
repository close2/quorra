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

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::viewer_preferences::ViewerPreferences;
use viewer_confined::{Confined, ConfinedError, Reply};
use viewer_core::{Command, Event, Printing, Query};
use viewer_host::printing::{Held, Loss, PrintingPage};

use crate::host::printing::{
    PRINT_HELD, PrintingWindow, Spooling, TOO_MANY_PAGES, default_printer, drawing_note,
    finish_the_printed_page, not_to_print, run_the_print_dialogue, said_before_the_dialogue,
    stopped_at,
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
}

/// §12.2's Table 147 and each page's size, as the dialogue opens on them.
#[derive(Debug)]
pub(crate) struct Opening {
    /// `Query::Preferences`, where the document was answered for.
    preferences: Option<ViewerPreferences>,
    /// `Query::PrintSize` of every page, in order.
    sizes: Vec<Option<pdf_render::Size>>,
}

/// A page's marks for the printer, as they crossed: what `PrintingPage::crossed` draws.
#[derive(Debug)]
pub(crate) struct CrossedPage {
    /// Which page, zero-based.
    page: usize,
    /// Its marks.
    list: Arc<pdf_render::DisplayList>,
    /// What they are drawn onto, or `None` where the worker refused the page a target.
    target: Option<pdf_render::TargetSpec>,
    /// What the page already reports.
    reports: Vec<String>,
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
        let mut sizes = Vec::with_capacity(pages);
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
        Some(PrintAsk::Count(pages)) => {
            let mut losses = Vec::new();
            for &page in pages {
                // The answer, its display list with it, is dropped at the end of this arm: what
                // the job keeps of a page before it is drawn is its losses (ADR 4797's cost).
                if let Reply::PrintPage {
                    fields,
                    annotations_lost,
                    ..
                } = confined.query(Query::PrintPage(page))?
                {
                    losses.extend(
                        viewer_core::PrintPage::losses_of(page, &fields, &annotations_lost)
                            .into_iter()
                            .map(|sentence| Loss { page, sentence }),
                    );
                }
            }
            Ok(Some(Printed::Counted(losses)))
        }
        Some(&PrintAsk::Page(page)) => Ok(Some(Printed::Page(
            match confined.query(Query::PrintPage(page))? {
                Reply::PrintPage {
                    page,
                    list,
                    target,
                    reports,
                    ..
                } => Some(Box::new(CrossedPage {
                    page,
                    list,
                    target,
                    reports,
                })),
                _ => None,
            },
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

    /// The worker's viewer is behind the pipe, and the spool writer that would draw its pages here
    /// is not built (`doc/todo/76` row 9), so this window's dialogue offers no press route.
    fn press_grant(&self) -> Option<viewer_host::print_submission::PrintGrant> {
        None
    }

    /// Never reached, since [`Self::press_grant`] offers no route; ended and said were it ever.
    fn press(&self, chosen: crate::host::printing::PressChosen) {
        self.say(&format!(
            "this window cannot spool for {}, so nothing was sent",
            chosen.route.queue()
        ));
        if let Some(refused) = self.end() {
            self.say(&refused);
        }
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
        }
    }

    /// `Event::Printing`: the dialogue, opened on the answers that crossed with the grant.
    pub(super) fn print_granted(
        &mut self,
        pages: usize,
        fidelity: viewer_core::Fidelity,
        scaling_held: bool,
    ) {
        let job = self.print.get_or_insert_with(PrintJob::default);
        job.pages = pages;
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
    fn print_counted(&mut self, losses: Vec<Loss>) {
        match viewer_host::printing::hold_counted(losses, self.confining.print_losses) {
            Held::Print { said } => {
                if let Some(said) = said {
                    self.say(&said);
                }
                self.print_held_through();
            }
            Held::Refuse(said) => self.refuse_the_print(said),
            Held::Ask { question, declined } => {
                let me = self.me.clone();
                crate::host::question_window(
                    &self.window,
                    viewer_host::printing::PRINT_LOSSES_TITLE,
                    &question,
                    Rc::new(move |proceed| {
                        let declined = declined.clone();
                        later(&me, move |window| {
                            if proceed {
                                window.print_held_through();
                            } else {
                                window.refuse_the_print(declined);
                            }
                        });
                    }),
                );
            }
        }
    }

    /// The hold let the job through: the deferred page's marks are asked.
    fn print_held_through(&mut self) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        job.counted = true;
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
        let Some((drawing, _)) = self.print.as_ref().and_then(|job| job.drawing.as_ref()) else {
            return false;
        };
        drawing.stop();
        true
    }

    /// The worker is gone while a page waited on it: the job spools nothing more, and says why.
    pub(super) fn print_lost(&mut self, why: &str) {
        if self
            .print
            .as_ref()
            .is_some_and(|job| job.deferred.is_some())
        {
            self.refuse_the_print(format!(
                "printing ended: the confined viewer it asked for the page is gone ({why})"
            ));
        }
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
