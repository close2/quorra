//! Printing through GTK's print dialogue: the settings, the sheet, and each page painted into the print context.
//!
//! **Both GTK windows run the one dialogue** (ADR 5261). What differs between them is where the
//! viewer is — in this process, or behind the confined worker's pipe — and so where a page's
//! size, the job's hold and each page's marks are asked: [`PrintingWindow`] is that difference,
//! and [`run_the_print_dialogue`] is everything else — Table 147's settings, §12.2's held scale,
//! the paper by page size, Table 22 bit 12's refused file, the paper sent before a page is drawn,
//! and the sentence the job ends on.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Command, Printing, Query};
use viewer_host::answering::NotYet;
use viewer_host::native_window::NativeWindow;
use viewer_host::printing::{HardMargins, Turn};

use super::{Host, with};

pub(crate) use viewer_host::in_order::PRINT_HELD;

/// What the print dialogue both GTK windows run asks of the window it was opened over (ADR 5261).
pub(crate) trait PrintingWindow {
    /// Says `note` where the window says things.
    fn say(&self, note: &str);
    /// Sends `command` to the viewer the window reads, in this process or behind the pipe.
    fn send(&self, command: Command);
    /// `Query::PrintSize` of `page`, zero-based: the size Table 147's `/PickTrayByPDFSize` gives
    /// it paper of.
    fn print_size(&self, page: usize) -> Option<pdf_render::Size>;
    /// `begin-print`, once the paper is sent: the job held over `pages`, zero-based, before any
    /// page is drawn, or the sentence it is refused with. A window that holds the job later
    /// answers `None` here.
    fn begin(&self, pages: Vec<usize>) -> Option<String>;
    /// `draw-page` for `page`, zero-based, on `sheet`.
    fn draw(&self, sheet: Rc<dyn Spooling>, page: i32);
    /// The job is over, however it ended: §8.11.4.5's groups revert and the inputs are let go.
    /// Answers the sentence a job held after `begin-print` was refused with, where one was.
    fn end(&self) -> Option<String>;
    /// The core's grant, under which this window spools a page and submits it over IPP itself —
    /// the in-process viewer's pages, or the pages a confined worker's marks crossed as (ADRs
    /// 8958, 9054). `None` offers the dialogue no press route.
    fn press_grant(&self) -> Option<viewer_host::print_submission::PrintGrant>;
    /// Runs the press's route for the job the dialogue settled on ([`PressChosen`]): each page
    /// drawn, spooled and sent, and the job ended once it is over.
    fn press(&self, chosen: PressChosen);
}

/// The job a dialogue sent down the press's route: the queue's answer, and what the person chose
/// that the job carries (ADR 8958).
#[derive(Debug)]
pub(crate) struct PressChosen {
    /// The queue, and what it said it takes.
    pub(crate) route: viewer_host::print_route::PressRoute,
    /// The spool from its first page to its last: the document's pages, zero-based, and nothing for
    /// a side left blank (`viewer_host::printing::spooled`).
    pub(crate) pages: Vec<Option<usize>>,
    /// The printer's resolution, where the settings state one.
    pub(crate) dpi: Option<f32>,
    /// The copies and sides the dialogue chose.
    pub(crate) template: viewer_host::print_submission::JobTemplate,
}

/// One sheet of a running job: the operation, the context its page is drawn into, and §7.6.4.2's
/// bit 12 fidelity the job was granted at.
#[derive(Debug, Clone)]
pub(crate) struct Sheet {
    /// The job.
    pub(crate) operation: gtk4::PrintOperation,
    /// The page's context.
    pub(crate) context: gtk4::PrintContext,
    /// What Table 22 bit 12 leaves of the job.
    pub(crate) fidelity: viewer_core::Fidelity,
    /// Where on the context the page is painted, in points from its top-left corner: `x`, `y`,
    /// width and height ([`placed_on_the_context`]); `None` for the context's corner at the
    /// page's own size.
    pub(crate) into: Option<[f64; 4]>,
    /// The sentence the job ends on where it was stopped for a reason ([`Spooling::stop_on`]),
    /// shared with the closing of [`run_the_print_dialogue`].
    pub(crate) ending: Ending,
}

/// The sentence a job that was stopped for a reason ends on, in place of "printing cancelled" or
/// "the print job was sent" (ADR 8269): one cell the operation's closures share, set where the
/// job is stopped and read once `run` returns.
pub(crate) type Ending = Rc<RefCell<Option<String>>>;

/// What a page drawn for the printer does with its sheet: the operations of `GtkPrintOperation`
/// a deferred page needs, named so that a test drives the hold and the page without a printer
/// (GTK's operation runs only where it found one, and under `Xvfb` it finds none).
pub(crate) trait Spooling {
    /// `gtk_print_operation_set_defer_drawing`: the page is finished later.
    fn defer(&self);
    /// `gtk_print_operation_cancel`: nothing more is spooled.
    fn cancel(&self);
    /// The job stops at this page for a reason, and ends on `ending` rather than on "printing
    /// cancelled", which would say the person stopped it, or "the print job was sent", which
    /// would say it printed: [`Self::cancel`], with the sentence kept for the job's end (ADR 8269).
    fn stop_on(&self, ending: String);
    /// `gtk_print_operation_draw_page_finish`: the deferred page is over. **After [`Self::cancel`]
    /// this is what lets the operation end**: GTK 4.18.6 reads its cancel only once the deferred
    /// page is finished, and spools nothing when it is set (`doc/todo/15`, ADR 5261).
    fn finish(&self);
    /// Paints a page's pixels into the sheet.
    ///
    /// # Errors
    ///
    /// cairo's own, worded.
    fn paint(&self, raster: &pdf_render::Raster) -> Result<(), String>;
    /// The pages, zero-based, of a document of `pages` the job prints ([`pages_to_print`]).
    fn chosen(&self, pages: usize) -> Vec<usize>;
    /// How many pages the job prints, for the status line.
    fn of(&self) -> i32;
}

impl Spooling for Sheet {
    fn defer(&self) {
        self.operation.set_defer_drawing();
    }

    fn cancel(&self) {
        self.operation.cancel();
    }

    fn stop_on(&self, ending: String) {
        self.ending.replace(Some(ending));
        self.operation.cancel();
    }

    fn finish(&self) {
        self.operation.draw_page_finish();
    }

    fn paint(&self, raster: &pdf_render::Raster) -> Result<(), String> {
        let into = self.into.unwrap_or_else(|| {
            // The raster is in printer pixels and the context in points, so the page at its own
            // size is the raster divided by the job's scale.
            let scale = f64::from(sheet_of_context(&self.context, self.fidelity).scale);
            let factor = if scale > 0.0 { 1.0 / scale } else { 1.0 };
            [
                0.0,
                0.0,
                f64::from(raster.width) * factor,
                f64::from(raster.height) * factor,
            ]
        });
        paint_raster(&self.context.cairo_context(), raster, into).map_err(|error| error.to_string())
    }

    fn chosen(&self, pages: usize) -> Vec<usize> {
        pages_to_print(&self.operation, pages)
    }

    fn of(&self) -> i32 {
        self.operation.n_pages_to_print()
    }
}

/// What the window says while `page` (zero-based) of a job of `of` draws for the printer.
pub(crate) fn drawing_note(page: usize, of: i32) -> String {
    format!(
        "drawing page {} of {of} to print — Escape stops the job",
        page.saturating_add(1)
    )
}

/// What a job ends on where a page could not be drawn, `why` naming it: it stops there, and
/// nothing is sent (ADR 8269).
///
/// **Stopped rather than printed without the page.** A sheet GTK took as drawn with nothing
/// painted on it is spooled blank, so going on would hand the person a printout that is not the
/// document — a page white where the producer's marks were — while the window said the job was
/// sent. A job that stops says which page and why, and GTK, which reads the cancel once the
/// deferred page is finished, spools none of it (`doc/todo/15`, ADR 5261): the same ending a job
/// refused by its losses has (ADR 4797).
pub(crate) fn stopped_at(why: &str) -> String {
    format!("printing stopped and nothing was sent: {why}")
}

/// A page whose draw is over, finished on its sheet: painted at 1/scale — a raster in printer
/// pixels on a context measured in §8.3.2.3's points — or, where the reader stopped it, the job
/// cancelled at this page, or, where it could not be drawn or painted, the job stopped there on
/// the reason ([`stopped_at`]); then the deferred page is finished. Answers what the window says.
///
/// Everything the page could not draw is said rather than swallowed, which is trap 5 applied to a
/// page nobody is looking at while it prints.
pub(crate) fn finish_the_printed_page(
    drawing: viewer_host::printing::PrintingPage,
    spooling: &dyn Spooling,
) -> Vec<String> {
    let printed = drawing.finish();
    let mut said = printed.reports;
    let number = printed.page.saturating_add(1);
    if printed.stopped {
        // GTK reads its cancel once the deferred page is finished, and ends the operation there,
        // which `run` answers as a cancel.
        said.push(format!("printing was stopped at page {number}"));
        spooling.cancel();
    } else if let Some(raster) = printed.raster {
        if let Err(error) = spooling.paint(&raster) {
            let why = format!("page {number} did not print: {error}");
            spooling.stop_on(stopped_at(&why));
            said.push(why);
        }
    } else {
        // No raster and not stopped: the page's own reports say why it was not drawn
        // (`viewer_host::printing::PrintedSheet::reports`), its refusal last.
        let why = said
            .last()
            .cloned()
            .unwrap_or_else(|| format!("page {number} could not be drawn"));
        spooling.stop_on(stopped_at(&why));
    }
    spooling.finish();
    said
}

/// The sentences owed before a print dialogue opens on `defaults`: §12.2's `/Enforce` where the
/// reader's level obeys it (ADRs 2840, 2908), and §7.6.4.2's Table 22 bit 12 — a person about to
/// pick *Print to File* is told the file is the thing this document withholds, and
/// [`run_the_print_dialogue`]'s refusal is what enforces it (ADR 1203).
pub(crate) fn said_before_the_dialogue(
    defaults: &viewer_host::PrintDefaults,
    scaling_held: bool,
    fidelity: viewer_core::Fidelity,
) -> Vec<&'static str> {
    defaults
        .held_note(scaling_held)
        .into_iter()
        .chain(viewer_host::printing::destination_refused(fidelity))
        .collect()
}

/// Runs `GtkPrintOperation` over `window` for a job of `pages` the viewer granted at `fidelity`,
/// asking `side` what only the window's viewer answers (ADR 5261).
///
/// **Scheduled rather than run here, and that is not tidiness.** `GtkPrintOperation::run` turns
/// the main loop until the job is finished, and every callback it raises on the way —
/// `begin-print`, `draw-page`, `end-print` — comes back into the window, which borrows it.
/// Running it inside the caller's borrow would leave that borrow standing for the length of the
/// job. An idle turn ends the borrow first.
///
/// What GTK draws is what this program drew: the marks are the document's, rasterised by the
/// processor backend that is this project's correctness oracle, and painted into the print
/// context. Nothing is composed here — no page number, no header, no watermark — because
/// `CLAUDE.md`'s authoring exclusion puts marks this program invented on the far side of the line.
pub(crate) fn run_the_print_dialogue(
    window: gtk4::Window,
    pages: i32,
    fidelity: viewer_core::Fidelity,
    defaults: viewer_host::PrintDefaults,
    scaling_held: bool,
    side: Rc<dyn PrintingWindow>,
) {
    // §12.2's `/Enforce` held in the dialogue: its scale control locked and the job built on the
    // document's scaling, by [`the_paper_tab`] (ADRs 2840, 2908).
    let held = defaults.held_scaling(scaling_held);
    let page_count = usize::try_from(pages).unwrap_or_default();
    let defaults = defaults.within(page_count);
    glib::idle_add_local_once(move || {
        let operation = the_operation(pages, &defaults);
        let said = Rc::clone(&side);
        let (by_page_size, scaling) = the_paper_tab(
            &operation,
            held,
            (
                defaults.tray_by_page_size(),
                opening_scaling(defaults.scaling),
            ),
            Rc::new(move |note: &str| said.say(note)),
        );
        // The press's route, offered where this window spools and the chosen queue takes PDF in
        // colour (ADR 8958): its box joins the tab built above, and the queue is asked each time
        // the dialogue's printer changes.
        let offer = side
            .press_grant()
            .map(|grant| Rc::new(PressOffer::new(grant, held.is_some())));
        if let Some(offer) = &offer {
            PressOffer::watch(offer, &operation);
        }
        let sized = Rc::clone(&side);
        let by_size = Rc::clone(&by_page_size);
        operation.connect_request_page_setup(move |_, _, page, setup| {
            if by_size.get() {
                choose_the_paper_by_page(&*sized, page, setup);
            }
        });
        // The sentence a job stopped for a reason ends on, in place of "printing cancelled": the
        // reason is the thing the person is owed (ADRs 4797, 8269).
        let ending: Ending = Rc::default();
        let pressed = connect_the_beginning(
            &operation,
            Rc::clone(&side),
            fidelity,
            page_count,
            Rc::clone(&ending),
            offer.map(|offer| (offer, Rc::clone(&by_page_size))),
        );
        let draw = Rc::clone(&side);
        let stopping = Rc::clone(&ending);
        let last_sheet: Rc<std::cell::Cell<Option<viewer_core::Sheet>>> = Rc::default();
        operation.connect_draw_page(move |operation, context, page| {
            // A page on paper of its own size is placed at it, as the tray box asks; otherwise at
            // the scaling the tab chose.
            let mode = if by_page_size.get() {
                viewer_host::printing::Scaling::ActualSize
            } else {
                scaling.get()
            };
            let extent = usize::try_from(page)
                .ok()
                .and_then(|index| draw.print_size(index));
            let placed = placed_on_the_context(context, extent, mode, fidelity);
            if let Some(note) = placed.overhangs.then(|| {
                // not a repair: GTK numbers a job's pages from zero.
                viewer_host::printing::cut_at_the_edges(usize::try_from(page).unwrap_or_default())
            }) {
                draw.say(&note);
            }
            // §12.5.6.22's media is the page's cell, so it reaches the viewer before the page is
            // drawn wherever it changed — once for a run of pages of one size (ADR 7863).
            if last_sheet.replace(Some(placed.sheet)) != Some(placed.sheet) {
                draw.send(Command::Print(Printing::Paper(placed.sheet)));
            }
            draw.draw(
                Rc::new(Sheet {
                    operation: operation.clone(),
                    context: context.clone(),
                    fidelity,
                    into: placed.into,
                    ending: Rc::clone(&stopping),
                }),
                page,
            );
        });
        // §8.11.4.5: the `Print` event's changes "persist only for the duration of the print
        // operation; then all groups shall revert to their prior states". `run` returns when the
        // job is over, however it ended, which is the duration the clause names.
        super::pressed_at::guard_the_print_dialogue(window.upcast_ref());
        let outcome = operation.run(gtk4::PrintOperationAction::PrintDialog, Some(&window));
        if let Some(chosen) = pressed.take() {
            side.press(chosen);
            return;
        }
        let refused_later = side.end();
        side.say(&the_job_ends_on(
            outcome.map_err(|error| error.to_string()),
            ending.take().or(refused_later),
            the_file_written(&operation).as_deref(),
        ));
    });
}

/// `begin-print` for [`run_the_print_dialogue`]: Table 22 bit 12's refused file, the chosen paper
/// sent, the job's losses held, and — where the dialogue left the press's box chosen — GTK stopped
/// before its first page, the job handed on in the cell this answers (ADR 8958). `pressing` is that
/// box, with the tray box beside it, whose answer is the paper such a job asks for (ADR 9680).
/// `ending` holds the sentence a job stopped for a reason ends on.
fn connect_the_beginning(
    operation: &gtk4::PrintOperation,
    begin: Rc<dyn PrintingWindow>,
    fidelity: viewer_core::Fidelity,
    page_count: usize,
    holding: Ending,
    pressing: Option<(Rc<PressOffer>, Rc<std::cell::Cell<bool>>)>,
) -> Rc<RefCell<Option<PressChosen>>> {
    let pressed: Rc<RefCell<Option<PressChosen>>> = Rc::default();
    let press_chosen = Rc::clone(&pressed);
    operation.connect_begin_print(move |operation, context| {
        // Table 22 bit 12's other half, and the one a resolution cannot answer: a job written
        // to a file is a document a faithful copy could be generated from whatever it was
        // drawn at. `output-uri` is what GTK's file backend puts in the settings, so a
        // destination that names one is the destination the bit withholds — refused by name,
        // with the job stopped before a page is drawn (ADR 1203).
        if writes_a_file(operation)
            && let Some(note) = refused(fidelity)
        {
            begin.say(note);
            holding.replace(Some(note.to_owned()));
            operation.cancel();
            return;
        }
        // The paper the person actually chose, which is the one §12.5.6.22 places a watermark
        // against. It reaches the viewer before a page is drawn, and it asks nothing: bit 3
        // was answered before this dialogue existed.
        begin.send(Command::Print(Printing::Paper(sheet_of_context(
            context, fidelity,
        ))));
        // ADR 4337 point 5, after the dialogue and before the first page is drawn: GTK spools
        // nothing until `draw-page` has run, so a job cancelled here leaves nothing in a
        // queue (ADR 4797).
        if let Some(refused) = begin.begin(pages_to_print(operation, page_count)) {
            holding.replace(Some(refused));
            operation.cancel();
            return;
        }
        // The press's route, chosen: GTK is stopped before its first page, so nothing of the
        // toolkit's job reaches a queue, and the job continues on the press's route once
        // `run` returns (ADR 8958).
        if let Some((offer, by_page_size)) = &pressing
            && let Some(route) = offer.chosen()
            && let Some(settings) = operation.print_settings()
        {
            let paper = if by_page_size.get() {
                viewer_host::print_route::Paper::PageSize
            } else {
                the_paper_of(&context.page_setup())
            };
            match press_job_of(route, &settings, page_count, paper, &|page| {
                begin.print_size(page)
            }) {
                Ok(chosen) => {
                    press_chosen.replace(Some(chosen));
                    operation.cancel();
                }
                Err(why) => begin.say(&why),
            }
        }
    });
    pressed
}

/// The sentence a job ends on once `run` answered `outcome`, where `stopped` is the reason it was
/// stopped for, if it was (ADRs 4797, 8269).
///
/// **A reason outranks the outcome.** GTK answers a job cancelled from `begin-print` or
/// `draw-page` as `Cancel` — `gtk_print_operation_run` ends on `priv->cancelled` — which is also
/// its answer for the person's own Cancel, so "printing cancelled" would put a cancel the person
/// did not press in place of the refusal they are owed: Table 22 bit 12's refused file would be
/// said for an instant and then overwritten. Only a job nothing stopped is said to be sent, and one
/// that went to `file` is said to be there, since no printer has it (ADR 9684).
pub(crate) fn the_job_ends_on(
    outcome: Result<gtk4::PrintOperationResult, String>,
    stopped: Option<String>,
    file: Option<&str>,
) -> String {
    match (outcome, stopped) {
        (Err(error), _) => format!("the print job failed: {error}"),
        (Ok(_), Some(reason)) => reason,
        (Ok(gtk4::PrintOperationResult::Cancel), None) => "printing cancelled".to_owned(),
        (Ok(_), None) => match file {
            Some(file) => format!("the print job was written to {file}"),
            None => "the print job was sent".to_owned(),
        },
    }
}

/// §12.2, Table 147's `/PickTrayByPDFSize`, for one page: its paper is the page's own size.
///
/// The entry is "whether the PDF page size shall be used to select the input paper tray", and a
/// print system picks a tray by the paper a sheet asks for — so `request-page-setup`, which GTK
/// emits before each page is drawn, sets this page's paper to the size `viewer_core::Query::PrintSize`
/// answers, turned where the page is wider than tall ([`viewer_host::printing::paper_for_page`]).
/// The page then lands on it at its own size, and `draw-page` sends the sheet that says so
/// (ADRs 2919, 7863).
fn choose_the_paper_by_page(window: &dyn PrintingWindow, page: i32, setup: &gtk4::PageSetup) {
    let Ok(index) = usize::try_from(page) else {
        return;
    };
    let Some(size) = window.print_size(index) else {
        return;
    };
    set_the_paper(
        setup,
        viewer_host::printing::paper_for_page(size.width, size.height),
    );
}

/// One page placed on its print context: the sheet the viewer is told and the rectangle the
/// raster is painted into.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OnTheContext {
    /// §12.5.6.22's media and scale for this page ([`viewer_host::printing::placed`]).
    sheet: viewer_core::Sheet,
    /// Where the raster goes, in points from the context's top-left corner: `x`, `y`, width and
    /// height; `None` for the context's corner at the page's own size.
    into: Option<[f64; 4]>,
    /// Whether the page is larger at the scaling chosen than what the printer can mark, so that
    /// its edges are cut — which is said, never left to be found on the paper.
    overhangs: bool,
}

/// Where a page of `size` lands on `context` at `scaling`: centred, and scaled as the mode says.
///
/// **The placement is a choice, and it is this program's rather than the standard's.** Table 147's
/// `/PrintScaling` names "the interactive PDF processor's default print scaling" and states none,
/// and nothing in ISO 32000-2 says where on a sheet of paper a page goes; Qt's window and the
/// windowless printer place by `print_job::sheet`'s arithmetic, which centres, so this one does too
/// and the same document prints alike from all three (ADRs 1204, 4869, 7863). *Fit* is to the part
/// of the sheet the printer can mark ([`on_the_sheet`](viewer_host::printing::on_the_sheet), ADRs
/// 9605 and 10711). A page whose size the viewer cannot
/// answer keeps the context's corner at its own size, which is
/// [`sheet_of_context`]'s sheet.
fn placed_on_the_context(
    context: &gtk4::PrintContext,
    size: Option<pdf_render::Size>,
    scaling: viewer_host::printing::Scaling,
    fidelity: viewer_core::Fidelity,
) -> OnTheContext {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a sheet's dimensions in points and a printer's resolution in dots per inch: \
                  hundreds each, which an f32 resolves exactly"
    )]
    let (width, height, dpi) = (
        context.width() as f32,
        context.height() as f32,
        context.dpi_x() as f32,
    );
    #[expect(
        clippy::cast_possible_truncation,
        reason = "margins in points, tens each, which an f32 resolves exactly enough"
    )]
    let margins = context
        .hard_margins()
        .map_or_default(|(top, bottom, left, right)| {
            HardMargins::new(top as f32, bottom as f32, left as f32, right as f32)
        })
        .turned(turn_of(context.page_setup().orientation()));
    placed_on(
        (width, height),
        margins,
        size,
        scaling,
        viewer_host::printing::scale_at(fidelity, Some(dpi)),
    )
}

/// How a sheet of this orientation lies against its paper, which is what GTK states a printer's hard
/// margins for: `gtk_print_context_get_hard_margins` answers the paper's own, however the page setup
/// turns it, and `gtk_page_setup_get_top_margin` and its three fellows are where GTK says which edge
/// comes to lie where.
fn turn_of(orientation: gtk4::PageOrientation) -> Turn {
    match orientation {
        gtk4::PageOrientation::Landscape => Turn::Landscape,
        gtk4::PageOrientation::ReversePortrait => Turn::UpsideDown,
        gtk4::PageOrientation::ReverseLandscape => Turn::ReverseLandscape,
        // An orientation this binding does not name is one GTK added since, and none is known to be.
        _ => Turn::Upright,
    }
}

/// [`placed_on_the_context`]'s arithmetic, on a context of `paper` points whose printer cannot
/// mark `margins`, at `scale` pixels per point.
fn placed_on(
    paper: (f32, f32),
    margins: HardMargins,
    size: Option<pdf_render::Size>,
    scaling: viewer_host::printing::Scaling,
    scale: f32,
) -> OnTheContext {
    use viewer_host::printing::{PagesPerSheet, on_the_sheet, sheet_of};

    let placed = size.and_then(|size| {
        let page = (size.width, size.height);
        on_the_sheet(paper, margins, page, scaling, PagesPerSheet::One, 0)
    });
    let Some(placed) = placed else {
        // [`sheet_of_context`]'s sheet: the context's corner, at the page's own size.
        return OnTheContext {
            sheet: viewer_core::Sheet {
                media: Some([0.0, 0.0, paper.0.max(0.0), paper.1.max(0.0)]),
                scale,
                page_scale: 1.0,
            },
            into: None,
            overhangs: false,
        };
    };
    let ((left, bottom), (width, height)) = (placed.cell.origin, placed.cell.extent);
    OnTheContext {
        sheet: sheet_of(&placed, scale),
        // The cell's corner runs up from the sheet's lower-left one; cairo's down from the top-left.
        into: Some([left, paper.1 - bottom - height, width, height].map(f64::from)),
        overhangs: placed.overhangs,
    }
}

/// The scaling the tab opens on for §12.2's `/PrintScaling`.
///
/// Table 147: `None` "indicates no page scaling", which is actual size. `AppDefault` is "the
/// interactive PDF processor's default print scaling", and this program's is shrink to fit, as
/// `viewer_host::printing::Scaling`'s own default says and Qt's dialogue opens on.
fn opening_scaling(
    scaling: pdf_model::viewer_preferences::PrintScaling,
) -> viewer_host::printing::Scaling {
    match scaling {
        pdf_model::viewer_preferences::PrintScaling::NoScaling => {
            viewer_host::printing::Scaling::ActualSize
        }
        pdf_model::viewer_preferences::PrintScaling::AppDefault => {
            viewer_host::printing::Scaling::ShrinkToFit
        }
    }
}

/// The in-process window, as the dialogue asks it: its own viewer answers at once.
struct InProcess(
    std::rc::Weak<RefCell<Host>>,
    viewer_host::print_submission::PrintGrant,
);

impl PrintingWindow for InProcess {
    fn say(&self, note: &str) {
        with(&self.0, |host| host.say(note));
    }

    fn send(&self, command: Command) {
        with(&self.0, |host| host.dispatch(command));
    }

    fn print_size(&self, page: usize) -> Option<pdf_render::Size> {
        let mut size = None;
        with(&self.0, |host| {
            if let Answer::PrintSize(answered) = host.state.viewer.query(Query::PrintSize(page)) {
                size = Some(answered);
            }
        });
        size
    }

    /// ADR 4337 point 5 in `begin-print`: every chosen page's losses counted of this process's
    /// viewer and the reader's level applied (ADR 4797).
    fn begin(&self, pages: Vec<usize>) -> Option<String> {
        match held_once_counted(&self.0, pages) {
            Some(viewer_host::printing::Held::Print { said }) => {
                if let Some(said) = said {
                    self.say(&said);
                }
                None
            }
            Some(viewer_host::printing::Held::Refuse(said)) => Some(said),
            Some(viewer_host::printing::Held::Ask {
                question,
                each,
                declined,
            }) => (!answered_now(&self.0, &question.with_each(&each))).then_some(declined),
            // The host was busy: nothing was counted, so nothing is printed.
            None => Some(PRINT_NOT_COUNTED.to_owned()),
        }
    }

    fn draw(&self, sheet: Rc<dyn Spooling>, page: i32) {
        with(&self.0, |host| host.start_a_printed_page(sheet, page));
    }

    fn end(&self) -> Option<String> {
        with(&self.0, Host::end_the_print_job);
        None
    }

    fn press_grant(&self) -> Option<viewer_host::print_submission::PrintGrant> {
        Some(self.1)
    }

    fn press(&self, chosen: PressChosen) {
        let grant = self.1;
        with(&self.0, |host| host.start_the_press_print(grant, chosen));
    }
}

impl Host {
    /// §7.6.4.2's bit 3, asked before anything appears on the screen.
    ///
    /// **The policy question comes first and the dialogue second**, which is the order
    /// `CLAUDE.md`'s four levels need: *ask* raises [`Event::Asking`](viewer_core::Event::Asking) and is answered in a modal
    /// window of its own, and a print dialogue already on the screen while that question stands
    /// would be two dialogues about one press. So this sends the message and stops; the dialogue
    /// is [`Self::open_the_print_dialogue`], reached from [`Event::Printing`](viewer_core::Event::Printing).
    ///
    /// The sheet sent here is the platform's default page setup, because the person has not been
    /// asked yet. What they choose reaches the core as [`Printing::Paper`] from the operation's
    /// `begin-print`, before any page is drawn.
    pub(super) fn ask_to_print(&mut self) {
        match viewer_host::print_key(default_printer()) {
            viewer_host::PrintKey::Ask(command) => self.dispatch(command),
            // Answered for the preview alone: a dialogue's job ends the print it started, so its
            // key ends none. Said rather than dropped were it ever answered here (ADR 2157).
            viewer_host::PrintKey::End(said) => self.say(said),
        }
    }

    /// Runs the print dialogue once the core has granted the operation
    /// ([`run_the_print_dialogue`]), with §12.2's half of Table 147 as its opening state.
    pub(super) fn open_the_print_dialogue(
        &mut self,
        pages: usize,
        grant: viewer_host::print_submission::PrintGrant,
        scaling_held: bool,
    ) {
        let fidelity = grant.fidelity();
        let Ok(pages) = i32::try_from(pages) else {
            self.say(TOO_MANY_PAGES);
            self.end_the_print_job();
            return;
        };
        // Read here rather than inside the operation because the answer borrows this host and the
        // operation must not.
        let defaults = match self.state.viewer.query(Query::Preferences) {
            Answer::Preferences(preferences) => viewer_host::PrintDefaults::of(&preferences),
            _ => viewer_host::PrintDefaults::of(
                &pdf_model::viewer_preferences::ViewerPreferences::default(),
            ),
        };
        for note in said_before_the_dialogue(&defaults, scaling_held, fidelity) {
            self.say(note);
        }
        run_the_print_dialogue(
            self.ui.window.clone().upcast(),
            pages,
            fidelity,
            defaults,
            scaling_held,
            Rc::new(InProcess(self.me(), grant)),
        );
    }

    /// ADR 4337 point 5 for this window's job: the losses on `pages` counted and the reader's
    /// `--print-losses=` applied, by the one decision every print route asks
    /// ([`viewer_host::printing::hold`], ADR 4797).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not answered for a page; the job stands.
    pub(super) fn hold_the_job(
        &self,
        pages: &[usize],
    ) -> Result<viewer_host::printing::Held, NotYet> {
        viewer_host::printing::hold(
            &self.state.viewer,
            pages.iter().copied(),
            self.state.restrictions.print_losses(),
        )
    }

    /// Starts drawing one page of the job, on a thread of its own, for the print context.
    ///
    /// The page is asked for under print intent — `Query::PrintPage` answers nothing unless the
    /// core granted the operation — and rasterised on the processor at the job's resolution.
    ///
    /// **Not on GTK's thread** (review 2392-Q04, ADR 4127): a page at a printer's resolution is
    /// `(dpi / 72)²` times a 72 dpi page's pixels, and one that draws for seconds would take the
    /// window with it, with no key read and no thread from which the draw could be stopped — ADR
    /// 0668's argument for the screen. So the operation is told its drawing is deferred
    /// (`gtk_print_operation_set_defer_drawing`), the page draws as
    /// `viewer_host::printing::PrintingPage`, and [`Self::mind_the_printed_page`] paints it and
    /// finishes the page once it is drawn; the status line says which page of how many is
    /// drawing, and Escape stops the job ([`Self::stop_the_printing`]).
    fn start_a_printed_page(&mut self, sheet: Rc<dyn Spooling>, page: i32) {
        let Ok(index) = usize::try_from(page) else {
            return;
        };
        match self.answer_of_a_print_page(index) {
            Ok(Some(printed)) => {
                self.print_sheet = Some(viewer_host::printing::PrintingPage::start(printed));
            }
            Ok(None) => {
                // Not deferred, so GTK reads the stop once `draw-page` returns, and spools nothing
                // blank in the page's place (ADR 8269).
                let why = not_to_print(index);
                self.say(&why);
                sheet.stop_on(stopped_at(&why));
                return;
            }
            Err(NotYet) => self.print_awaits = Some(Awaited::Page(index)),
        }
        sheet.defer();
        self.say(&drawing_note(index, sheet.of()));
        let me = self.me();
        glib::timeout_add_local(viewer_host::printing::POLL, move || {
            let mut over = true;
            with(&me, |host| over = host.mind_the_printed_page(&*sheet));
            if over {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// The page of the print at `index` as the viewer answers it, `None` where there is none to print: a
    /// worker that has gone for good answers for none.
    ///
    /// # Errors
    ///
    /// [`NotYet`] where a worker has still to answer.
    fn answer_of_a_print_page(
        &self,
        index: usize,
    ) -> Result<Option<Box<viewer_core::PrintPage>>, NotYet> {
        let viewer = &self.state.viewer;
        if !viewer.knows(Query::PrintPage(index)) && viewer.ended().is_none() {
            return Err(NotYet);
        }
        Ok(match viewer.query(Query::PrintPage(index)) {
            Answer::PrintPage(printed) => Some(printed),
            _ => None,
        })
    }

    /// The deferred page a worker had not answered for, looked at once: it starts drawing as the answer is
    /// there. Answers whether the page is over, because the person stopped the job or there is no such page.
    fn mind_the_awaited_page(&mut self, sheet: &dyn Spooling) -> bool {
        let why = match self.print_awaits {
            None => return false,
            Some(Awaited::Stopped(index)) => {
                let number = index.saturating_add(1);
                sheet.cancel();
                format!("printing was stopped at page {number}")
            }
            Some(Awaited::Page(index)) => match self.answer_of_a_print_page(index) {
                Err(NotYet) => return false,
                Ok(Some(printed)) => {
                    self.print_awaits = None;
                    self.print_sheet = Some(viewer_host::printing::PrintingPage::start(printed));
                    return false;
                }
                Ok(None) => {
                    let why = not_to_print(index);
                    sheet.stop_on(stopped_at(&why));
                    why
                }
            },
        };
        self.print_awaits = None;
        sheet.finish();
        self.say(&why);
        true
    }

    /// The page [`Self::start_a_printed_page`] deferred, looked at once, and finished on its
    /// sheet once its draw is over ([`finish_the_printed_page`]). Answers whether it is.
    fn mind_the_printed_page(&mut self, sheet: &dyn Spooling) -> bool {
        if self.mind_the_awaited_page(sheet) {
            return true;
        }
        if self.print_awaits.is_some() {
            return false;
        }
        let Some(drawing) = self.print_sheet.as_mut() else {
            // Nothing deferred any longer: the operation ended without this page.
            return true;
        };
        if !drawing.wait_within(std::time::Duration::ZERO) {
            return false;
        }
        let Some(drawing) = self.print_sheet.take() else {
            return true;
        };
        for note in finish_the_printed_page(drawing, sheet) {
            self.say(&note);
        }
        true
    }

    /// Ends the print job: §8.11.4.5's groups revert, the inputs are let go, and a file that
    /// arrived meanwhile opens (ADRs 4351, 4363).
    pub(super) fn end_the_print_job(&mut self) {
        self.finish_the_print();
        self.later_open_the_next();
    }

    /// What the window says of an input it holds, or `None` where nothing holds the reader: a
    /// print job (ADR 4351), a synchronous movie or a synchronous sound (ADRs 3853, 3343).
    ///
    /// A print job holds from the grant that opens its dialogue to the end that
    /// [`Self::end_the_print_job`] sends (`viewer_host::WindowState::printing`).
    /// `Printing::Finish` and `Query::PrintPage` act on the document in front, and GTK's
    /// `gtk_print_operation_run` turns a loop of its own that delivers a press, a tool button, a
    /// tab chosen, a dropped file and an arriving one while the dialogue is down and a page draws.
    /// Any of them that moved the focus or turned the page would leave the printed document under
    /// the print operation's intent for the rest of its life and print the rest blank, and one
    /// that reached a script could change a field between two printed pages. So each is held and
    /// said, as a synchronous sound holds them (ADR 3343), and an arriving file waits its turn
    /// until the job ends. The Qt window holds the same inputs with a window-modal progress
    /// dialogue (ADR 4127), and what reaches the core on its own — a timer's tick, a server's
    /// answer — the core holds itself (ADR 4363).
    pub(super) fn holding(&self) -> Option<&'static str> {
        if self.state.printing.is_some() {
            Some(PRINT_HELD)
        } else {
            self.state.held()
        }
    }

    /// A tool button's command, unless something holds the reader, which is said instead (ADR
    /// 4351).
    pub(super) fn press_a_tool(&mut self, command: Command) {
        if let Some(held) = self.holding() {
            self.say(held);
            return;
        }
        self.dispatch(command);
    }

    /// Escape while a page draws for the printer: the draw stops at its next command, and the job
    /// ends at that page (ADR 4127). While the job still waits for its count it ends there. Answers
    /// whether there was either to stop.
    pub(super) fn stop_the_printing(&mut self) -> bool {
        if std::mem::take(&mut self.print_uncounted) {
            return true;
        }
        if let Some(print) = self.press_print.as_mut() {
            print.stop();
            return true;
        }
        if let Some(Awaited::Page(index)) = self.print_awaits {
            self.print_awaits = Some(Awaited::Stopped(index));
            return true;
        }
        let Some(drawing) = self.print_sheet.as_ref() else {
            return false;
        };
        drawing.stop();
        true
    }

    /// The press's route for the job the dialogue settled on (ADR 8958): each page asked under
    /// print intent on its own sheet, drawn off GTK's thread as a toolkit page is (ADR 4127),
    /// spooled and sent on the job's own thread, and the job ended once the printer has answered.
    /// The status line says which page is drawing, and Escape stops the job with nothing sent.
    pub(super) fn start_the_press_print(
        &mut self,
        grant: viewer_host::print_submission::PrintGrant,
        chosen: PressChosen,
    ) {
        let title = self.ui.window.title().map(|title| title.to_string());
        let queue = chosen.route.queue().to_owned();
        // The job spools in the press's colourants, so its pages are drawn for that press
        // (§11.4.7's output device, ADR 9174).
        self.dispatch(Command::Print(Printing::OntoPress));
        self.press_print = Some(viewer_host::print_route::PressPrint::start_job(
            chosen.route,
            grant,
            chosen.dpi,
            chosen.pages,
            title.unwrap_or_else(|| queue.clone()),
            chosen.template,
        ));
        self.say(&format!(
            "printing to {queue} with the inks of the press the document was made for"
        ));
        let me = self.me();
        glib::timeout_add_local(viewer_host::printing::POLL, move || {
            let mut over = true;
            with(&me, |host| over = host.mind_the_press_print());
            if over {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Gives the press's job the page it asked for, where the viewer has answered for it.
    fn start_the_page_awaited(&mut self) {
        let Some(Awaited::Page(index)) = self.print_awaits else {
            return;
        };
        if let Ok(answer) = self.answer_of_a_print_page(index) {
            self.print_awaits = None;
            if let Some(print) = self.press_print.as_mut() {
                print.start(index, answer);
            }
        }
    }

    /// The press's job looked at once ([`viewer_host::print_route::PressPrint::wait`]): the next
    /// page started, or the job ended on its sentence. Answers whether it is over.
    fn mind_the_press_print(&mut self) -> bool {
        let Some(print) = self.press_print.as_mut() else {
            return true;
        };
        let (scale, of) = (print.scale(), print.of());
        match print.wait(std::time::Duration::ZERO) {
            viewer_host::print_route::Progress::Waiting => {
                self.start_the_page_awaited();
                false
            }
            viewer_host::print_route::Progress::Next(index) => {
                // Known since the pages were counted, and the same on every paper.
                if let Answer::PrintSize(size) = self.state.viewer.query(Query::PrintSize(index)) {
                    self.dispatch(Command::Print(Printing::Paper(
                        viewer_host::print_route::own_size_sheet(size, scale),
                    )));
                }
                self.say(&drawing_note(index, i32::try_from(of).unwrap_or(i32::MAX)));
                self.print_awaits = Some(Awaited::Page(index));
                self.start_the_page_awaited();
                false
            }
            viewer_host::print_route::Progress::Over { notes, ending } => {
                self.press_print = None;
                self.print_awaits = None;
                for note in &notes {
                    self.say(note);
                }
                self.end_the_print_job();
                self.say(&ending);
                true
            }
        }
    }
}

/// The printer Ctrl+P asks for in both GTK windows: the dialogue, on the platform's default page
/// setup, because the person has not been asked yet.
pub(crate) fn default_printer() -> viewer_host::Printer {
    viewer_host::Printer::Dialogue(sheet_of(&gtk4::PageSetup::new()))
}

/// What a job says where the document has more pages than GTK's operation can number.
pub(crate) const TOO_MANY_PAGES: &str = "this document has more pages than a print job can name";

/// What a job says of a page the viewer answered no print page for: the sentence every host says.
pub(crate) use viewer_host::printing::not_to_print;

/// What a job says where its losses could not be counted because the host was busy.
const PRINT_NOT_COUNTED: &str = "nothing was printed: the window was busy, so the marks this job \
                                 would leave out could not be counted before it was sent";

/// The pages, zero-based, the dialogue's settings name: its ranges where it chose ranges, and
/// otherwise every page — a superset where it chose the current page or a selection, so that
/// a loss is never missed by the count (ADR 4797).
pub(crate) fn pages_to_print(operation: &gtk4::PrintOperation, pages: usize) -> Vec<usize> {
    let Some(settings) = operation.print_settings() else {
        return (0..pages).collect();
    };
    pages_in_settings(&settings, pages)
}

/// What the hold of the job on `pages` comes to, once the viewer has answered for each of them; `None`
/// where the host was busy.
///
/// A viewer in this process answers at once. Where one has not yet, the job waits in a loop of its own,
/// as it does for [`answered_now`]'s question, for the same reason: the first page is drawn as soon as
/// `begin-print` returns. The window's loop turns meanwhile, which is what brings the answer, and the
/// print stands, because the pages are answered for inside it alone (ADR 10459). Escape ends the wait.
pub(super) fn held_once_counted(
    me: &std::rc::Weak<RefCell<Host>>,
    pages: Vec<usize>,
) -> Option<viewer_host::printing::Held> {
    let mut first = None;
    with(me, |host| {
        first = Some(host.hold_the_job(&pages));
        if first == Some(Err(NotYet)) {
            host.print_uncounted = true;
            host.say(viewer_host::printing::NOT_COUNTED_YET);
        }
    });
    if let Ok(held) = first? {
        return Some(held);
    }
    let turning = glib::MainLoop::new(None, false);
    let counted = Rc::new(RefCell::new(None));
    let (over, into, window) = (turning.clone(), Rc::clone(&counted), me.clone());
    glib::timeout_add_local(viewer_host::printing::POLL, move || {
        let mut waits = window.strong_count() > 0;
        with(&window, |host| {
            let held = if host.print_uncounted {
                host.hold_the_job(&pages)
            } else {
                Ok(viewer_host::printing::Held::Refuse(
                    viewer_host::printing::STOPPED_UNCOUNTED.to_owned(),
                ))
            };
            if let Ok(held) = held {
                host.print_uncounted = false;
                into.replace(Some(held));
                waits = false;
            }
        });
        if waits {
            return glib::ControlFlow::Continue;
        }
        over.quit();
        glib::ControlFlow::Break
    });
    turning.run();
    counted.take()
}

/// [`viewer_host::printing::Held::Ask`]'s question, put now and answered before this returns:
/// GTK draws the first page as soon as `begin-print` returns, so the job waits in a loop of its
/// own while the person reads it — the turn `gtk_print_operation_run` itself takes for its
/// dialogue. A window that could not be put, because the host was busy, answers no.
fn answered_now(me: &std::rc::Weak<RefCell<Host>>, question: &viewer_host::Question) -> bool {
    let answer = Rc::new(std::cell::Cell::new(None));
    let turning = glib::MainLoop::new(None, false);
    let mut put = false;
    with(me, |host| {
        let said = Rc::clone(&answer);
        let over = turning.clone();
        host.put_a_question(
            (
                viewer_host::printing::PRINT_LOSSES_TITLE,
                viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
            ),
            question,
            Rc::new(move |_, proceed| {
                said.set(Some(proceed));
                over.quit();
            }),
        );
        put = true;
    });
    if put && answer.get().is_none() {
        turning.run();
    }
    answer.get().unwrap_or(false)
}

/// The operation a print dialogue opens on: `pages` pages, the document's defaults as its
/// settings, and its context the whole sheet.
///
/// **Points**, so that the context's coordinates are §8.3.2.3's default user space units and the
/// only scaling left is the one the window applies to its own raster.
///
/// **The full page**, because [`sheet_of_context`] hands the context's extent to the core as
/// §12.5.6.22's target media, and Table 194 positions a `/FixedPrint` watermark "as a percentage of
/// the width of the target media". Without it GTK's context is the printable area, its origin
/// inside the printer's hard margins: the watermark would be placed against that area and every
/// page shifted by the margins. The Qt host sets `QPrinter::setFullPage` for the same reason.
fn the_operation(pages: i32, defaults: &viewer_host::PrintDefaults) -> gtk4::PrintOperation {
    let operation = gtk4::PrintOperation::new();
    operation.set_n_pages(pages);
    operation.set_print_settings(Some(&print_settings(defaults)));
    operation.set_unit(gtk4::Unit::Points);
    operation.set_use_full_page(true);
    operation.set_embed_page_setup(true);
    operation
}

/// §12.2's Table 147, as the settings a `GtkPrintOperation` opens its dialogue on.
///
/// **Defaults and not instructions**, which is what each of those entries states: "\[t]he page
/// scaling option that shall be selected when a print dialogue is displayed for this document",
/// "\[t]he paper handling option that shall be used when printing the PDF file from the print
/// dialogue", "\[t]he page numbers used to initialise the print dialogue box when the PDF file is
/// printed", "\[t]he number of copies that shall be printed when the print dialog is opened for
/// this PDF file". A person changes any of them in the dialogue this seeds; Table 148's
/// `/Enforce` is a restriction at the reader's level, and where that level holds it
/// [`the_paper_tab`] keeps the scale this function set.
///
/// **`/PrintPageRange` is one-based and `GtkPageRange` is not**, which is the whole reason
/// `viewer_host::PrintDefaults` keeps the clause's own numbering: the conversion is here, at the
/// one place the two vocabularies meet, rather than in a value that would then be
/// indistinguishable from the other kind.
///
/// **`/PickTrayByPDFSize` is not a setting here**: Table 147 states it as a *check box in the print
/// dialogue*, and `GtkPrintSettings` has no such setting — `set_default_source` names a tray rather
/// than asking for one to be chosen by page size. The box is on [`the_paper_tab`], and checked it
/// gives each page paper of its own size (ADR 2919).
fn print_settings(defaults: &viewer_host::PrintDefaults) -> gtk4::PrintSettings {
    use pdf_model::viewer_preferences::{Duplex, PrintScaling};

    let settings = gtk4::PrintSettings::new();
    if let Some(copies) = defaults
        .copies
        .and_then(|copies| i32::try_from(copies).ok())
    {
        settings.set_n_copies(copies);
    }
    if let Some(duplex) = defaults.duplex {
        settings.set_duplex(match duplex {
            Duplex::Simplex => gtk4::PrintDuplex::Simplex,
            Duplex::FlipShortEdge => gtk4::PrintDuplex::Vertical,
            Duplex::FlipLongEdge => gtk4::PrintDuplex::Horizontal,
        });
    }
    // "None, which indicates no page scaling" — GTK states a percentage, and no scaling is 100.
    if defaults.scaling == PrintScaling::NoScaling {
        settings.set_scale(percentage(PrintScaling::NoScaling));
    }
    let ranges: Vec<gtk4::PageRange> = defaults
        .page_range
        .iter()
        .filter_map(|&(first, last)| {
            let first = i32::try_from(first).ok()?;
            let last = i32::try_from(last).ok()?;
            Some(gtk4::PageRange::new(
                first.saturating_sub(1),
                last.saturating_sub(1),
            ))
        })
        .collect();
    if !ranges.is_empty() {
        settings.set_page_ranges(&ranges);
        settings.set_print_pages(gtk4::PrintPages::Ranges);
    }
    settings
}

/// §12.2's `/PrintScaling` as the percentage `GtkPrintSettings` states a scale in.
///
/// Table 147: `None` "indicates no page scaling", which is GTK's 100. `AppDefault` is "the
/// interactive PDF processor's default print scaling", which this host states on its own tab as
/// shrink to fit ([`opening_scaling`]); GTK's percentage, applied after it, is left at 100 for
/// both, so what differs between them is the placement and not the toolkit's scale.
fn percentage(scaling: pdf_model::viewer_preferences::PrintScaling) -> f64 {
    match scaling {
        pdf_model::viewer_preferences::PrintScaling::NoScaling
        | pdf_model::viewer_preferences::PrintScaling::AppDefault => 100.0,
    }
}

/// The operation's own tab of GTK's print dialogue: §12.2, Table 147's tray box, the page's
/// scaling on the sheet, and `/Enforce`'s hold where the reader's level obeys it. GTK gives an
/// operation one custom tab, so all three are on it.
///
/// **The scaling** is RFC 0004 §6's three modes, the ones Qt's dialogue offers, opening on
/// `scaling` ([`opening_scaling`]) and read back at `custom-widget-apply` into the second cell this
/// returns, which `draw-page` asks of each page. GTK's own percentage is a further scale the
/// toolkit applies to the context after this placement, and stays the reader's (ADR 7863).
///
/// **The tray box** is `/PickTrayByPDFSize`'s: "\[i]f PickTrayByPDFSize is true, the check box in
/// the print dialogue associated with input paper tray shall be checked". GTK's own dialogue has no
/// such box — `GtkPrintSettings` names a tray rather than asking for one by size — so the tab
/// carries it, opening on `tray_by_page_size` and read back at `custom-widget-apply` into the cell
/// this returns, which `request-page-setup` asks before each page (ADR 2919).
///
/// **The hold**, where `held` is the document's enforced scaling (ADR 2908). Table 147's
/// `/Enforce` names preferences "that shall be enforced by PDF processors and that shall not be
/// overridden by subsequent selections in the application user interface", and the reader's level
/// for `OverridePreference` has said to obey it. Two halves, each through GTK's public print API,
/// and the second does not depend on the first:
///
/// - **The control is locked.** `GtkPrintOperation` builds its `GtkPrintUnixDialog` with
///   `GTK_PRINT_CAPABILITY_SCALE` among the capabilities it handles itself, and the dialogue makes
///   its scale control sensitive only where that capability is offered by the application or by
///   the printer. The tab carries the held sentence, and from it the dialogue it was placed in is
///   reached and that one capability withdrawn, at a priority above the dialogue's first frame. A
///   printer whose own backend states the capability would leave the control live; no backend GTK
///   ships does (ADR 2908).
/// - **The job keeps the scale.** `custom-widget-apply` runs when the reader accepts the dialogue,
///   after its settings are the operation's and before GTK builds the job whose scale it applies to
///   every page, so the scale is set back to the document's there — said when it had moved.
///
/// Every other control of the dialogue stays the reader's: `/Enforce` names `/PrintScaling` alone.
#[expect(
    clippy::doc_markdown,
    reason = "verbatim quotation: Table 147 spells PickTrayByPDFSize without backticks"
)]
fn the_paper_tab(
    operation: &gtk4::PrintOperation,
    held: Option<pdf_model::viewer_preferences::PrintScaling>,
    (tray_by_page_size, scaling): (bool, viewer_host::printing::Scaling),
    say: Rc<dyn Fn(&str)>,
) -> (
    Rc<std::cell::Cell<bool>>,
    Rc<std::cell::Cell<viewer_host::printing::Scaling>>,
) {
    let by_page_size = Rc::new(std::cell::Cell::new(false));
    // A held `/PrintScaling` holds this choice too: the document's, whatever the tab shows.
    let scaling = held.map_or(scaling, opening_scaling);
    let chosen_scaling = Rc::new(std::cell::Cell::new(scaling));
    operation.set_custom_tab_label(Some(if held.is_some() {
        "Paper and scaling"
    } else {
        "Paper"
    }));
    let unlocked = Rc::clone(&say);
    // **The handler keeps the tab it answers with.** The signal's return is `transfer none` and
    // gtk-rs hands GTK a borrowed pointer, so a tab nothing on this side still holds is finalised
    // before the dialogue takes it, and GTK finds no tab at all.
    let kept: RefCell<Option<gtk4::Box>> = RefCell::new(None);
    operation.connect_create_custom_widget(move |_| {
        let tab = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        kept.replace(Some(tab.clone()));
        let tray = gtk4::CheckButton::with_label(viewer_host::printing::TRAY_BY_PAGE_SIZE);
        tray.set_active(tray_by_page_size);
        tab.append(&tray);
        let modes = gtk4::DropDown::from_strings(&SCALINGS.map(|(label, _)| label));
        modes.set_selected(
            SCALINGS
                .iter()
                .position(|(_, mode)| *mode == scaling)
                .and_then(|at| u32::try_from(at).ok())
                .unwrap_or_default(),
        );
        modes.set_sensitive(held.is_none());
        tab.append(&modes);
        if held.is_some() {
            let note = gtk4::Label::new(Some(HELD_TAB));
            note.set_wrap(true);
            tab.append(&note);
            let placed = tab.clone();
            let unlocked = Rc::clone(&unlocked);
            // The tab is placed in the dialogue as soon as this handler returns, so the next turn
            // of the loop finds it there; `HIGH` runs that turn ahead of the dialogue's first frame.
            glib::idle_add_local_full(glib::Priority::HIGH, move || {
                if !lock_the_scale(&placed) {
                    unlocked(UNLOCKED);
                }
                glib::ControlFlow::Break
            });
        }
        Some(tab.upcast())
    });
    let chosen = Rc::clone(&by_page_size);
    let chosen_mode = Rc::clone(&chosen_scaling);
    operation.connect_custom_widget_apply(move |operation, tab| {
        chosen.set(the_tray_box(tab).is_some_and(|tray| tray.is_active()));
        if held.is_none()
            && let Some((_, mode)) = the_scaling_box(tab)
                .and_then(|modes| usize::try_from(modes.selected()).ok())
                .and_then(|at| SCALINGS.get(at))
        {
            chosen_mode.set(*mode);
        }
        if let Some(scaling) = held
            && let Some(settings) = operation.print_settings()
            && keep_the_scale(&settings, scaling)
        {
            say(SET_BACK);
        }
    });
    (by_page_size, chosen_scaling)
}

/// The press's route as the dialogue offers it: one box on the paper tab, sensitive only while
/// the chosen printer is a CUPS queue that takes PDF in colour (ADR 8958).
///
/// **The queue is asked off GTK's thread.** CUPS answers on the loopback address in milliseconds
/// and a machine without it refuses at once, but a print system that has hung would hold the
/// dialogue for the whole of an IPP exchange's minute. So each printer the dialogue moves to is
/// asked on a thread of its own, the box insensitive until the answer comes, and an answer for a
/// printer the person has since moved away from is dropped.
struct PressOffer {
    /// The core's grant, which every exchange with a printer is made under.
    grant: viewer_host::print_submission::PrintGrant,
    /// Whether §12.2's `/Enforce` holds the tab's scaling, which the box then never frees.
    held: bool,
    /// The box, once the tab holds it.
    check: RefCell<Option<gtk4::CheckButton>>,
    /// The printer last asked about, by the name the dialogue gave it.
    asked: RefCell<Option<String>>,
    /// That printer's answer, once it came.
    route: RefCell<Option<viewer_host::print_route::Route>>,
}

/// The name the press's box carries on the tab, which [`PressOffer`] finds it by.
const PRESS_BOX: &str = "press-route";

impl PressOffer {
    /// An offer under `grant`, with no printer asked yet, on a tab whose scaling `held` locks.
    fn new(grant: viewer_host::print_submission::PrintGrant, held: bool) -> Self {
        Self {
            grant,
            held,
            check: RefCell::new(None),
            asked: RefCell::new(None),
            route: RefCell::new(None),
        }
    }

    /// `update-custom-widget`, which GTK emits with the tab whenever the dialogue's printer
    /// changes: the box joins the tab the first time, and the printer now chosen is asked.
    fn watch(offer: &Rc<Self>, operation: &gtk4::PrintOperation) {
        let offer = Rc::clone(offer);
        operation.connect_update_custom_widget(move |_, tab, _, settings| {
            offer.place(tab);
            offer.consider(settings.printer().map(|name| name.to_string()));
        });
    }

    /// Adds the box to `tab` where it is not there yet.
    fn place(&self, tab: &gtk4::Widget) {
        if self.check.borrow().is_some() {
            return;
        }
        let Some(tab) = tab.downcast_ref::<gtk4::Box>() else {
            return;
        };
        let check = gtk4::CheckButton::with_label(viewer_host::print_route::OFFER);
        check.set_widget_name(PRESS_BOX);
        check.set_sensitive(false);
        // Chosen, each page goes at its own size, so the tab's scaling says nothing meanwhile.
        let held = self.held;
        let scaled = tab.clone().upcast::<gtk4::Widget>();
        check.connect_toggled(move |check| {
            if let Some(modes) = the_scaling_box(&scaled) {
                modes.set_sensitive(!check.is_active() && !held);
            }
        });
        tab.append(&check);
        self.check.replace(Some(check));
    }

    /// The printer the dialogue now names: asked about, unless it is the one asked last.
    fn consider(self: &Rc<Self>, printer: Option<String>) {
        if *self.asked.borrow() == printer {
            return;
        }
        self.asked.replace(printer.clone());
        self.route.replace(None);
        self.show(None);
        let Some(name) = printer else {
            return;
        };
        let (answering, answer) = std::sync::mpsc::channel();
        let grant = self.grant;
        let queue = name.clone();
        let spawned = std::thread::Builder::new()
            .name("print-queue".to_owned())
            .spawn(move || {
                // A dialogue that has closed has nobody to tell.
                let _ = answering.send(viewer_host::print_route::Route::ask(grant, &queue));
            });
        if let Err(error) = spawned {
            self.answered(
                &name,
                viewer_host::print_route::Route::Toolkit {
                    why: format!("no thread could be started to ask {name}: {error}"),
                },
            );
            return;
        }
        let me = Rc::downgrade(self);
        glib::timeout_add_local(viewer_host::printing::POLL, move || {
            match answer.try_recv() {
                Ok(route) => {
                    if let Some(offer) = me.upgrade() {
                        offer.answered(&name, route);
                    }
                    glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
            }
        });
    }

    /// `name`'s answer: kept and shown where `name` is still the printer chosen.
    fn answered(&self, name: &str, route: viewer_host::print_route::Route) {
        if self.asked.borrow().as_deref() != Some(name) {
            return;
        }
        self.show(Some(&route));
        self.route.replace(Some(route));
    }

    /// The box as `route` leaves it: sensitive and chosen where the queue takes PDF in colour —
    /// the press's route is that printer's default — and otherwise insensitive, with the reason
    /// as its tooltip.
    fn show(&self, route: Option<&viewer_host::print_route::Route>) {
        let Some(check) = self.check.borrow().clone() else {
            return;
        };
        let (press, why) = match route {
            Some(viewer_host::print_route::Route::Press(_)) => (true, None),
            Some(viewer_host::print_route::Route::Toolkit { why }) => (false, Some(why.as_str())),
            None => (false, None),
        };
        check.set_sensitive(press);
        check.set_active(press);
        check.set_tooltip_text(why);
    }

    /// The route the person left chosen when the dialogue closed, where it is the press's.
    fn chosen(&self) -> Option<viewer_host::print_route::PressRoute> {
        let active = self
            .check
            .borrow()
            .as_ref()
            .is_some_and(|check| check.is_active() && check.is_sensitive());
        if !active {
            return None;
        }
        self.route
            .borrow()
            .as_ref()
            .and_then(viewer_host::print_route::Route::press)
            .cloned()
    }
}

/// The paper `setup` puts a page on, for a job whose tray box is not checked.
fn the_paper_of(setup: &gtk4::PageSetup) -> viewer_host::print_route::Paper {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a paper's side in points is a few thousand, which an f32 holds to far less than \
                  the millimetre two papers are told apart by"
    )]
    let points = |side: f64| side as f32;
    viewer_host::print_route::Paper::Chosen {
        width: points(setup.paper_width(gtk4::Unit::Points)),
        height: points(setup.paper_height(gtk4::Unit::Points)),
    }
}

/// The press's job the dialogue's `settings` describe for a document of `page_count` pages, or
/// the sentence that says which of its choices the press's route cannot carry. `paper` is what the
/// dialogue settled on, and `size_of` a page's print extent.
///
/// What it carries: every page or the page ranges, the order, the copies and the sides (RFC 8011
/// section 5.2's `copies` and `sides`), the paper and its tray (ADR 9680), and what the queue itself
/// offers, by its own names ([`queue_options_in`]). What it cannot carry
/// is refused rather than dropped, so the job goes the toolkit's way instead of printing other
/// paper than the dialogue showed: the current page or a selection, even or odd pages alone,
/// several pages a sheet, a scale, uncollated copies (ADR 8958), and a paper or a tray the printer
/// does not list, or one its pages do not fit (`viewer_host::print_route::Unpapered`).
pub(crate) fn press_job_of(
    route: viewer_host::print_route::PressRoute,
    settings: &gtk4::PrintSettings,
    page_count: usize,
    paper: viewer_host::print_route::Paper,
    size_of: &dyn Fn(usize) -> Option<pdf_render::Size>,
) -> Result<PressChosen, String> {
    if !matches!(
        settings.print_pages(),
        gtk4::PrintPages::All | gtk4::PrintPages::Ranges
    ) {
        return Err(viewer_host::print_route::NOT_CURRENT.to_owned());
    }
    if settings.page_set() != gtk4::PageSet::All {
        return Err(viewer_host::print_route::NOT_EVEN_ODD.to_owned());
    }
    if settings.number_up() > 1 {
        return Err(viewer_host::print_route::NOT_N_UP.to_owned());
    }
    if (settings.scale() - 100.0).abs() > f64::EPSILON {
        return Err(viewer_host::print_route::NOT_SCALED.to_owned());
    }
    let options = queue_options_in(settings)?;
    let copies = u16::try_from(settings.n_copies().max(1)).unwrap_or(u16::MAX);
    if copies > 1 && !settings.is_collate() {
        return Err(viewer_host::print_route::NOT_UNCOLLATED.to_owned());
    }
    let pages: Vec<Option<usize>> = viewer_host::printing::spooled(
        &pages_in_settings(settings, page_count),
        viewer_host::printing::Arrangement {
            two_sided: settings.duplex() != gtk4::PrintDuplex::Simplex,
            last_first: settings.is_reverse(),
            ..viewer_host::printing::Arrangement::default()
        },
    )
    .into_iter()
    .map(|place| place.page)
    .collect();
    // GTK's CUPS backend keeps the tray's option under the queue's own name for it, and under
    // `default-source` for every backend.
    let tray = ["cups-InputSlot", "cups-media-source", "default-source"]
        .into_iter()
        .find_map(|key| settings.get(key));
    let paper = route
        .paper(
            paper,
            tray.as_deref(),
            pages.iter().flatten().filter_map(|&page| size_of(page)),
        )
        .map_err(viewer_host::print_route::not_on_that_paper)?;
    let sides = match settings.duplex() {
        gtk4::PrintDuplex::Simplex => viewer_host::print_submission::Sides::OneSided,
        // GTK's horizontal duplex turns the sheet about its long edge, as its CUPS backend sends it.
        gtk4::PrintDuplex::Horizontal => viewer_host::print_submission::Sides::TwoSidedLongEdge,
        _ => viewer_host::print_submission::Sides::TwoSidedShortEdge,
    };
    let dpi = settings.resolution();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a printer's resolution in dots per inch is a few thousand at most"
    )]
    let dpi = (dpi > 0).then_some(dpi as f32);
    Ok(PressChosen {
        route,
        pages,
        dpi,
        template: viewer_host::print_submission::JobTemplate {
            copies: std::num::NonZeroU16::new(copies),
            sides: Some(sides),
            paper: Some(paper),
            options,
            ..viewer_host::print_submission::JobTemplate::default()
        },
    })
}

/// What the dialogue chose of the queue's own options, for the press's route to hand back to it.
///
/// GTK's CUPS backend keeps each as `cups-` and the option's name, and sends it to the queue as an
/// attribute of that name, except one whose value is `gtk-ignore-value`. The cover sheets and the
/// time the job is held until it keeps under GTK's names as well, `cover-before`, `cover-after` and
/// `print-at`, and writes in the queue's form when it makes the job; where it has not, they are
/// written so here.
///
/// # Errors
///
/// The sentence for a job to be printed at an hour GTK has not written in the queue's form: GTK's
/// hour is this machine's and the queue's is UTC, and a job at the wrong hour is not what was
/// chosen (ADR 9932).
fn queue_options_in(
    settings: &gtk4::PrintSettings,
) -> Result<Vec<viewer_host::print_submission::PrintOption>, String> {
    const IGNORED: &str = "gtk-ignore-value";
    let mut chosen: Vec<(String, String)> = Vec::new();
    settings.foreach(|key, value| {
        if let Some(name) = key.strip_prefix("cups-").filter(|_| value != IGNORED) {
            chosen.push((name.to_owned(), value.to_owned()));
        }
    });
    // GTK keeps them in a hash table, whose order is no one's choice.
    chosen.sort_unstable();
    let has = |chosen: &[(String, String)], name: &str| chosen.iter().any(|(key, _)| key == name);
    let cover = |key: &str| settings.get(key).map(String::from);
    let (before, after) = (cover("cover-before"), cover("cover-after"));
    if !has(&chosen, "job-sheets") && (before.is_some() || after.is_some()) {
        let sheet = |cover: Option<String>| cover.unwrap_or_else(|| "none".to_owned());
        chosen.push((
            "job-sheets".to_owned(),
            format!("{},{}", sheet(before), sheet(after)),
        ));
    }
    if !has(&chosen, "job-hold-until") {
        match settings.get("print-at").as_deref() {
            Some("on-hold") => chosen.push(("job-hold-until".to_owned(), "indefinite".to_owned())),
            Some("at") => return Err(viewer_host::print_route::NOT_AT_AN_HOUR.to_owned()),
            _ => {}
        }
    }
    Ok(viewer_host::print_submission::PrintOption::carried(
        chosen
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    ))
}

/// The pages, zero-based, `settings` print: its ranges where it chose ranges, otherwise every
/// page.
fn pages_in_settings(settings: &gtk4::PrintSettings, pages: usize) -> Vec<usize> {
    if settings.print_pages() != gtk4::PrintPages::Ranges {
        return (0..pages).collect();
    }
    let mut chosen: Vec<usize> = settings
        .page_ranges()
        .iter()
        .flat_map(|range| {
            let first = usize::try_from(range.start()).unwrap_or_default();
            let last = usize::try_from(range.end()).unwrap_or_default();
            first..=last.min(pages.saturating_sub(1))
        })
        .collect();
    chosen.sort_unstable();
    chosen.dedup();
    chosen
}

/// The scalings [`the_paper_tab`] offers, in the order Qt's dialogue lists them.
const SCALINGS: [(&str, viewer_host::printing::Scaling); 3] = [
    ("Actual size", viewer_host::printing::Scaling::ActualSize),
    ("Shrink to fit", viewer_host::printing::Scaling::ShrinkToFit),
    ("Fit to page", viewer_host::printing::Scaling::FitToPage),
];

/// The scaling list on [`the_paper_tab`]'s tab: its second child.
fn the_scaling_box(tab: &gtk4::Widget) -> Option<gtk4::DropDown> {
    tab.first_child()?
        .next_sibling()
        .and_downcast::<gtk4::DropDown>()
}

/// The tray box on [`the_paper_tab`]'s tab: its first child.
fn the_tray_box(tab: &gtk4::Widget) -> Option<gtk4::CheckButton> {
    tab.first_child().and_downcast::<gtk4::CheckButton>()
}

/// Sets a page setup's paper to one page's own, as [`viewer_host::printing::paper_for_page`]
/// chose it.
///
/// **A paper GTK knows by name where the page is one**, within [`NAMED_PAPER_TOLERANCE`]: a print
/// system finds the tray holding A4 from the name `iso_a4`, and a page stated as 595.276 by 841.89
/// points is A4 to every person who drew it. Elsewhere the paper is a custom size of the page's own
/// dimensions, which a print system that cannot feed it says so for — the clause's own "no effect
/// on operating systems that do not provide the ability to pick the input tray by size".
fn set_the_paper(setup: &gtk4::PageSetup, paper: viewer_host::printing::PagePaper) {
    let (short, long) = (f64::from(paper.short), f64::from(paper.long));
    let named = gtk4::PaperSize::paper_sizes(false)
        .into_iter()
        .find(|named| {
            let (width, height) = (
                named.width(gtk4::Unit::Points),
                named.height(gtk4::Unit::Points),
            );
            (width - short).abs() <= NAMED_PAPER_TOLERANCE
                && (height - long).abs() <= NAMED_PAPER_TOLERANCE
        });
    let size = named.unwrap_or_else(|| {
        gtk4::PaperSize::new_custom("page", "This page's size", short, long, gtk4::Unit::Points)
    });
    setup.set_paper_size(&size);
    setup.set_orientation(if paper.landscape {
        gtk4::PageOrientation::Landscape
    } else {
        gtk4::PageOrientation::Portrait
    });
}

/// How far, in points, a page may be from a named paper and still be printed on it — one
/// millimetre, a documented choice: no clause states a tolerance, and the standard sizes GTK names
/// are rounded to the millimetre (ISO 216's A4 is 210 by 297 mm), so a page stated to finer than
/// that is the same paper (ADR 2919).
const NAMED_PAPER_TOLERANCE: f64 = 72.0 / 25.4;

/// What the dialogue's own tab says where the scaling is held.
const HELD_TAB: &str = "This document enforces its print scaling (ISO 32000-2 §12.2, Table 147's \
                        /Enforce) and your level obeys it, so the scale is locked to the scaling \
                        it states. The level is yours to change in the settings.";

/// Said where the dialogue could not be found to lock: the job is held all the same.
const UNLOCKED: &str = "the print dialogue's scale could not be locked; the print keeps the \
                        scaling the document enforces whatever is chosen there";

/// Said where a scale chosen in the dialogue was set back.
const SET_BACK: &str = "the scale chosen in the print dialogue was set back to the scaling this \
                        document enforces (ISO 32000-2 §12.2, Table 147's /Enforce)";

/// Withdraws `GTK_PRINT_CAPABILITY_SCALE` from the dialogue `tab` was placed in.
///
/// `false` where `tab` is in no `GtkPrintUnixDialog`, which is what the caller says.
fn lock_the_scale(tab: &impl IsA<gtk4::Widget>) -> bool {
    let Some(dialog) = tab.as_ref().root().and_downcast::<gtk4::PrintUnixDialog>() else {
        return false;
    };
    dialog.set_manual_capabilities(
        dialog
            .manual_capabilities()
            .difference(gtk4::PrintCapabilities::SCALE),
    );
    true
}

/// Sets `settings`' scale to the document's held `scaling`; `true` where it had been changed.
#[expect(
    clippy::float_cmp,
    reason = "both sides are GTK's stored percentage and a constant of this file; a scale the \
              dialogue moved by any amount is a moved scale"
)]
fn keep_the_scale(
    settings: &gtk4::PrintSettings,
    scaling: pdf_model::viewer_preferences::PrintScaling,
) -> bool {
    let kept = percentage(scaling);
    let moved = settings.scale() != kept;
    settings.set_scale(kept);
    moved
}

/// The sheet a page setup describes, in §12.5.6.22's terms.
///
/// `PaperSize` answers in points, which is §8.3.2.3's default user space unit, so the paper's
/// rectangle needs no conversion at all. The resolution is the platform's own until the print
/// context reports one, so this is [`viewer_host::printing::DEFAULT_DPI`].
fn sheet_of(setup: &gtk4::PageSetup) -> viewer_core::Sheet {
    let paper = setup.paper_size();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a sheet's dimensions in points: hundreds, and an f32 resolves them exactly"
    )]
    viewer_host::printing::sheet(
        paper.width(gtk4::Unit::Points) as f32,
        paper.height(gtk4::Unit::Points) as f32,
        None,
    )
}

/// The sheet a print context describes, in §12.5.6.22's terms.
///
/// The context answers in points and in dots per inch, which are §8.3.2.3's unit and the number
/// `viewer_host::printing::scale` clamps — so this is the one place the toolkit's numbers become
/// the job's, and [`Host::mind_the_printed_page`] asks the same function of the same context so
/// that the sheet and the raster cannot disagree about the resolution.
fn sheet_of_context(
    context: &gtk4::PrintContext,
    fidelity: viewer_core::Fidelity,
) -> viewer_core::Sheet {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a sheet's dimensions in points and a printer's resolution in dots per inch: \
                  hundreds each, which an f32 resolves exactly"
    )]
    let (width, height, dpi) = (
        context.width() as f32,
        context.height() as f32,
        context.dpi_x() as f32,
    );
    viewer_core::Sheet {
        media: Some([0.0, 0.0, width.max(0.0), height.max(0.0)]),
        // §7.6.4.2's Table 22 bit 12: a withheld one draws the job at this module's own floor.
        scale: viewer_host::printing::scale_at(fidelity, Some(dpi)),
        // The page at the context's corner at its own size: §12.5.6.22's "usual case", the sheet a
        // job states before it knows a page's size. Each page's own placement is
        // [`placed_on_the_context`]'s, and GTK's percentage is the toolkit's scale on top of it,
        // which is not one this program composed (ADRs 1204, 7863).
        page_scale: 1.0,
    }
}

/// The file this operation's job was written to, as GTK's file backend states it, or `None` where
/// the job went to a printer.
fn the_file_written(operation: &gtk4::PrintOperation) -> Option<String> {
    let uri = operation
        .print_settings()?
        .get(gtk4::PRINT_SETTINGS_OUTPUT_URI)?;
    // A path is what a person knows the file by; an address that is no local file is said whole.
    Some(
        gtk4::gio::File::for_uri(&uri)
            .path()
            .map_or_else(|| uri.to_string(), |path| path.display().to_string()),
    )
}

/// Whether this operation's destination writes a document rather than marking paper.
///
/// GTK's file backend states `output-uri` in the print settings, which is the one fact that
/// distinguishes *Print to File* from a printer without this host naming a backend or a printer
/// by its label. A job with no settings at all is not a file.
fn writes_a_file(operation: &gtk4::PrintOperation) -> bool {
    operation.print_settings().is_some_and(|settings| {
        settings.get(gtk4::PRINT_SETTINGS_OUTPUT_URI).is_some()
            || settings
                .get(gtk4::PRINT_SETTINGS_OUTPUT_FILE_FORMAT)
                .is_some()
    })
}

/// The sentence a refused destination is said with, shared with the other windows.
fn refused(fidelity: viewer_core::Fidelity) -> Option<&'static str> {
    viewer_host::printing::destination_refused(fidelity)
}

/// Paints one rasterised page into a print context's cairo surface, filling `into`: `x`, `y`,
/// width and height in points from the context's top-left corner.
///
/// **Two conversions and a placement.** cairo's `ARgb32` is native-endian 32-bit words with the
/// alpha premultiplied, and [`pdf_render::Raster`] is straight RGBA bytes, so each pixel is
/// reordered and multiplied here; and the raster, in printer pixels, is scaled onto the rectangle
/// [`placed_on_the_context`] chose — the same placement the sheet sent to the viewer states, so
/// §12.5.6.22's matrix and the paint cannot disagree.
///
/// # Errors
///
/// cairo's own, where the surface could not be made or the paint failed.
fn paint_raster(
    cairo: &gtk4::cairo::Context,
    raster: &pdf_render::Raster,
    into: [f64; 4],
) -> Result<(), gtk4::cairo::Error> {
    let format = gtk4::cairo::Format::ARgb32;
    let Ok(width) = i32::try_from(raster.width) else {
        return Err(gtk4::cairo::Error::InvalidSize);
    };
    let Ok(height) = i32::try_from(raster.height) else {
        return Err(gtk4::cairo::Error::InvalidSize);
    };
    let stride = format.stride_for_width(raster.width)?;
    let Ok(row_bytes) = usize::try_from(stride) else {
        return Err(gtk4::cairo::Error::InvalidStride);
    };
    let (Ok(pixels), Ok(rows)) = (
        usize::try_from(raster.width),
        usize::try_from(raster.height),
    ) else {
        return Err(gtk4::cairo::Error::InvalidSize);
    };
    let mut data = vec![0_u8; row_bytes.saturating_mul(rows)];
    for (y, row) in raster
        .data
        .chunks_exact(pixels.saturating_mul(4))
        .enumerate()
    {
        let start = y.saturating_mul(row_bytes);
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let alpha = u32::from(pixel[3]);
            // Premultiplied, rounded the way cairo's own converters round: the value times the
            // alpha plus a half, divided by 255. Every operand is a byte, so the largest
            // intermediate is 255 × 255 + 127 and the saturating forms are exact arithmetic here
            // rather than a clamp that could fire.
            let premultiplied = |channel: u8| -> u8 {
                let scaled = u32::from(channel).saturating_mul(alpha).saturating_add(127);
                let rounded = scaled
                    .saturating_add(scaled.checked_div(255).unwrap_or_default())
                    .checked_div(256)
                    .unwrap_or_default();
                u8::try_from(rounded).unwrap_or(u8::MAX)
            };
            let word = [
                premultiplied(pixel[2]),
                premultiplied(pixel[1]),
                premultiplied(pixel[0]),
                pixel[3],
            ];
            // Native-endian words, which is what cairo means by `ARgb32`; on a little-endian
            // machine that is blue, green, red, alpha in memory order, which is what is written.
            let at = start.saturating_add(x.saturating_mul(4));
            if let Some(room) = data.get_mut(at..at.saturating_add(4)) {
                room.copy_from_slice(&if cfg!(target_endian = "little") {
                    word
                } else {
                    [word[3], word[2], word[1], word[0]]
                });
            }
        }
    }
    let surface = gtk4::cairo::ImageSurface::create_for_data(data, format, width, height, stride)?;
    cairo.save()?;
    let [x, y, across, down] = into;
    cairo.translate(x, y);
    // A raster with no pixels has no scale to fill a rectangle by, and paints nothing either way.
    if width > 0 && height > 0 {
        cairo.scale(across / f64::from(width), down / f64::from(height));
    }
    cairo.set_source_surface(&surface, 0.0, 0.0)?;
    cairo.paint()?;
    cairo.restore()
}

/// §12.2's `/Enforce` held in GTK's own dialogue, driven through the signals `GtkPrintOperation`
/// raises and the dialogue it builds. Run under a display: `xvfb-run -a cargo test -p viewer-gtk
/// --lib printing`.
#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gtk4::glib;
    use gtk4::prelude::*;
    use pdf_model::viewer_preferences::PrintScaling;

    use super::{SET_BACK, print_settings, set_the_paper, the_paper_tab, the_tray_box};

    /// The capabilities `GtkPrintOperation` gives the dialogue it builds, in `get_print_dialog`
    /// of GTK's `gtkprintoperation-unix.c`: the ones it applies to the job itself.
    fn the_operations_capabilities() -> gtk4::PrintCapabilities {
        gtk4::PrintCapabilities::PAGE_SET
            | gtk4::PrintCapabilities::COPIES
            | gtk4::PrintCapabilities::COLLATE
            | gtk4::PrintCapabilities::REVERSE
            | gtk4::PrintCapabilities::SCALE
            | gtk4::PrintCapabilities::PREVIEW
            | gtk4::PrintCapabilities::NUMBER_UP
            | gtk4::PrintCapabilities::NUMBER_UP_LAYOUT
    }

    /// What an operation's tab said, one sentence apiece.
    type Said = Rc<RefCell<Vec<String>>>;

    /// An operation with its tab — the hold attached where `held`, the tray box opening on `tray` —
    /// what it said, and the cell the tray box is read back into.
    fn operation(
        held: bool,
        tray: bool,
    ) -> (gtk4::PrintOperation, Said, Rc<std::cell::Cell<bool>>) {
        let operation = gtk4::PrintOperation::new();
        let said = Rc::new(RefCell::new(Vec::new()));
        let heard = Rc::clone(&said);
        let (by_page_size, _) = the_paper_tab(
            &operation,
            held.then_some(PrintScaling::NoScaling),
            (tray, viewer_host::printing::Scaling::ShrinkToFit),
            Rc::new(move |note: &str| heard.borrow_mut().push(note.to_owned())),
        );
        (operation, said, by_page_size)
    }

    /// The dialogue as `get_print_dialog` builds it — its capabilities, then the operation's
    /// `create-custom-widget` and the tab it answered — and the loop turned until idle, or for
    /// two seconds at most.
    ///
    /// **At most**, because `cargo test` runs the crate's window tests in one process and an
    /// earlier test's window is still on the loop: its sources can keep the loop from ever being
    /// idle, and an unbounded turn then never returns (ADR 4559). The dialogue's own work is
    /// done in far less than the bound.
    fn the_dialogue(
        operation: &gtk4::PrintOperation,
    ) -> (gtk4::PrintUnixDialog, Option<gtk4::Widget>) {
        let dialog = gtk4::PrintUnixDialog::new(None, None::<&gtk4::Window>);
        dialog.set_manual_capabilities(the_operations_capabilities());
        let tab = operation
            .emit_by_name::<Option<glib::Object>>("create-custom-widget", &[])
            .and_downcast::<gtk4::Widget>();
        if let Some(tab) = &tab {
            dialog.add_custom_tab(tab, &gtk4::Label::new(Some("tab")));
        }
        let started = std::time::Instant::now();
        while glib::MainContext::default().iteration(false)
            && started.elapsed() < std::time::Duration::from_secs(2)
        {}
        (dialog, tab)
    }

    /// The reader's choice of 150 % in the dialogue, accepted: the settings become the
    /// operation's and `custom-widget-apply` runs, which is `handle_print_response`'s order.
    fn accepted(operation: &gtk4::PrintOperation, tab: Option<&gtk4::Widget>) -> f64 {
        let settings = print_settings(&viewer_host::PrintDefaults::of(
            &pdf_model::viewer_preferences::ViewerPreferences {
                print_scaling: PrintScaling::NoScaling,
                enforce_print_scaling: true,
                ..pdf_model::viewer_preferences::ViewerPreferences::default()
            },
        ));
        settings.set_scale(150.0);
        operation.set_print_settings(Some(&settings));
        let placeholder = gtk4::Label::new(None).upcast::<gtk4::Widget>();
        operation.emit_by_name::<()>("custom-widget-apply", &[tab.unwrap_or(&placeholder)]);
        operation
            .print_settings()
            .map_or(f64::NAN, |settings| settings.scale())
    }

    /// The operation a dialogue opens on: its context the whole sheet, which Table 194's
    /// `/FixedPrint` percentages are "of the width of the target media" against, and the
    /// document's `/NumCopies` and `/PrintPageRange` as `viewer_host::PrintDefaults` held them —
    /// a reversed pair left out, the rest ending at the last page — and a huge count as stated,
    /// which the dialogue shows before anything is sent (ADR 9441).
    #[gtk4::test]
    fn the_operation_is_the_whole_sheet_and_opens_on_held_defaults() {
        let defaults =
            viewer_host::PrintDefaults::of(&pdf_model::viewer_preferences::ViewerPreferences {
                print_page_range: vec![(5, 2), (1, 999)],
                num_copies: Some(2_147_483_647),
                ..pdf_model::viewer_preferences::ViewerPreferences::default()
            })
            .within(10);
        let operation = super::the_operation(10, &defaults);
        assert!(operation.property::<bool>("use-full-page"));
        let settings = operation
            .print_settings()
            .expect("the operation's settings");
        assert_eq!(settings.n_copies(), 2_147_483_647);
        let ranges: Vec<(i32, i32)> = settings
            .page_ranges()
            .iter()
            .map(|range| (range.start(), range.end()))
            .collect();
        assert_eq!(ranges, vec![(0, 9)], "GtkPageRange counts from 0");
    }

    /// §12.2, Table 147's `/Enforce`: a held preference "shall not be overridden by subsequent
    /// selections in the application user interface", so the dialogue's scale control is locked —
    /// `GTK_PRINT_CAPABILITY_SCALE` withdrawn, every other capability left the reader's — and its
    /// own tab says why.
    #[gtk4::test]
    fn a_held_scaling_locks_the_dialogues_scale_and_nothing_else() {
        let (operation, said, _) = operation(true, false);
        let (dialog, tab) = the_dialogue(&operation);
        assert_eq!(
            dialog.manual_capabilities(),
            the_operations_capabilities().difference(gtk4::PrintCapabilities::SCALE)
        );
        let tab = tab
            .and_then(|tab| tab.last_child())
            .and_downcast::<gtk4::Label>()
            .expect("the held sentence is the tab's last line");
        assert!(
            tab.text().contains("Table 147's /Enforce"),
            "{}",
            tab.text()
        );
        assert!(
            said.borrow().is_empty(),
            "locked, so nothing more to say: {said:?}"
        );
    }

    /// The same sentence's second half: whatever the dialogue let through, the job GTK builds after
    /// `custom-widget-apply` keeps the document's scaling — Table 147's `None`, "no page scaling",
    /// GTK's 100 — and the reader is told the choice was set back.
    #[gtk4::test]
    fn a_held_scaling_is_what_the_job_is_built_on() {
        let (operation, said, _) = operation(true, false);
        let (_dialog, tab) = the_dialogue(&operation);
        assert_eq!(accepted(&operation, tab.as_ref()), 100.0);
        assert_eq!(said.borrow().as_slice(), [SET_BACK]);
    }

    /// The control (trap 13): where the reader's level does not hold it — `off`, `warn`, or a
    /// `yes` at `ask`, each of which grants `scaling_held` false (ADR 2840) — the dialogue is
    /// GTK's own, the scale stays live, and the reader's 150 % is the job's.
    #[gtk4::test]
    fn an_unheld_scaling_is_the_readers() {
        let (operation, said, _) = operation(false, false);
        let (dialog, tab) = the_dialogue(&operation);
        let tab = tab.expect("the tray box's tab is always there");
        assert!(
            tab.last_child().and_downcast::<gtk4::Label>().is_none(),
            "nothing held, so no held sentence"
        );
        assert_eq!(dialog.manual_capabilities(), the_operations_capabilities());
        assert_eq!(accepted(&operation, Some(&tab)), 150.0);
        assert!(said.borrow().is_empty());
    }

    /// §12.2, Table 147's `/PickTrayByPDFSize`: "\[i]f PickTrayByPDFSize is true, the check box in
    /// the print dialogue associated with input paper tray shall be checked" — and "\[t]his setting
    /// influences only the preset values", so the box is the reader's: what is accepted is what
    /// the job does, each way (ADR 2919).
    #[gtk4::test]
    #[expect(
        clippy::doc_markdown,
        reason = "verbatim quotation: Table 147 spells PickTrayByPDFSize without backticks"
    )]
    fn the_tray_box_opens_as_the_document_asks_and_prints_as_the_reader_leaves_it() {
        for (stated, flipped) in [(true, false), (true, true), (false, false), (false, true)] {
            let (operation, _, by_page_size) = operation(false, stated);
            let (_dialog, tab) = the_dialogue(&operation);
            let tab = tab.expect("the tray box's tab");
            let tray = the_tray_box(&tab).expect("the tray box is the tab's first line");
            assert_eq!(
                tray.is_active(),
                stated,
                "the box opens on the document's value"
            );
            assert_eq!(
                tray.label().as_deref(),
                Some(viewer_host::printing::TRAY_BY_PAGE_SIZE)
            );
            if flipped {
                tray.set_active(!stated);
            }
            accepted(&operation, Some(&tab));
            assert_eq!(by_page_size.get(), stated != flipped, "the box as accepted");
        }
    }

    /// The box checked, a page's paper is its own size: a landscape A4 page is A4 turned — the
    /// paper a print system finds the tray for — and a page no paper is named for is a custom size
    /// of its own dimensions.
    #[gtk4::test]
    fn a_page_is_printed_on_paper_of_its_own_size() {
        let setup = gtk4::PageSetup::new();
        set_the_paper(
            &setup,
            viewer_host::printing::paper_for_page(841.89, 595.276),
        );
        assert_eq!(setup.paper_size().name().as_str(), "iso_a4");
        assert_eq!(setup.orientation(), gtk4::PageOrientation::Landscape);
        set_the_paper(&setup, viewer_host::printing::paper_for_page(300.0, 200.0));
        let paper = setup.paper_size();
        assert!(paper.is_custom(), "{}", paper.name());
        // GTK keeps a custom paper in millimetres, so the points come back to within a rounding.
        assert!((paper.width(gtk4::Unit::Points) - 200.0).abs() < 1e-6);
        assert!((paper.height(gtk4::Unit::Points) - 300.0).abs() < 1e-6);
        assert_eq!(setup.orientation(), gtk4::PageOrientation::Landscape);
    }
}

/// Where a page lands on the context, without a printer (ADR 7863).
#[cfg(test)]
mod placement_tests {
    use viewer_host::printing::{HardMargins, Scaling, Turn};

    use super::{opening_scaling, placed_on, turn_of};

    /// A file's sheet has no strip that cannot be marked.
    fn none() -> HardMargins {
        HardMargins::default()
    }

    const A4: (f32, f32) = (595.0, 842.0);

    fn size(width: f32, height: f32) -> pdf_render::Size {
        pdf_render::Size { width, height }
    }

    /// Table 147's `/PrintScaling` absent is `AppDefault`, which opens on shrink to fit: an A3
    /// page on A4 paper is drawn smaller and centred, and the sheet the viewer is told says so.
    #[test]
    fn an_a3_page_on_a4_paper_shrinks_and_is_centred() {
        let scaling = opening_scaling(pdf_model::viewer_preferences::PrintScaling::AppDefault);
        assert_eq!(scaling, Scaling::ShrinkToFit);
        let placed = placed_on(A4, none(), Some(size(842.0, 1191.0)), scaling, 2.0);
        assert!(placed.sheet.page_scale < 1.0, "shrunk: {placed:?}");
        assert!(!placed.overhangs, "nothing cut");
        let [x, y, width, height] = placed.into.expect("a placement");
        assert!(
            (x * 2.0 + width - f64::from(A4.0)).abs() < 1e-3
                && (y * 2.0 + height - f64::from(A4.1)).abs() < 1e-3,
            "centred on both axes: {placed:?}"
        );
        assert!(
            (placed.sheet.scale - 2.0 * placed.sheet.page_scale).abs() < 1e-6,
            "the raster is drawn at the page's own scale"
        );
    }

    /// `None` is "no page scaling": actual size, centred, and a page larger than the paper is
    /// said to overhang rather than cut silently.
    #[test]
    fn no_scaling_keeps_the_size_and_says_when_it_overhangs() {
        let scaling = opening_scaling(pdf_model::viewer_preferences::PrintScaling::NoScaling);
        assert_eq!(scaling, Scaling::ActualSize);
        let placed = placed_on(A4, none(), Some(size(842.0, 1191.0)), scaling, 2.0);
        assert!((placed.sheet.page_scale - 1.0).abs() < f32::EPSILON);
        assert!(placed.overhangs, "the A3 page overhangs A4");
        let fits = placed_on(A4, none(), Some(size(595.0, 842.0)), scaling, 2.0);
        assert_eq!(
            fits.into,
            Some([0.0, 0.0, 595.0, 842.0]),
            "A4 on A4 fills it"
        );
        assert!(!fits.overhangs);
    }

    /// A printer cannot mark its hard margins, so a page fitted to the sheet is fitted inside
    /// them, while the media the viewer is told is the sheet, since §12.5.6.22's Table 194 states
    /// a watermark's `/H` and `/V` as percentages of the target media (ADR 9605). At its own size the page stays where it is and the cut
    /// is said.
    #[test]
    fn a_page_is_fitted_inside_the_printers_hard_margins() {
        let margins = HardMargins::new(12.0, 36.0, 12.0, 18.0);
        let page = Some(size(A4.0, A4.1));
        for scaling in [Scaling::ShrinkToFit, Scaling::FitToPage] {
            let placed = placed_on(A4, margins, page, scaling, 2.0);
            let [x, y, width, height] = placed.into.expect("a placement");
            let near = 1e-3;
            assert!(
                x >= 12.0 - near
                    && y >= 12.0 - near
                    && x + width <= f64::from(A4.0) - 18.0 + near
                    && y + height <= f64::from(A4.1) - 36.0 + near,
                "inside what the printer marks: {placed:?}"
            );
            assert!(!placed.overhangs, "nothing cut: {placed:?}");
            let shrink = placed.sheet.page_scale;
            let [left, bottom, right, top] = placed.sheet.media.expect("a medium");
            let near = 1e-2;
            assert!(
                ((right - left) * shrink - A4.0).abs() < near
                    && ((top - bottom) * shrink - A4.1).abs() < near,
                "the medium is the whole sheet: {placed:?}"
            );
            #[expect(clippy::cast_possible_truncation, reason = "a few points")]
            let x = x as f32;
            assert!((left * shrink + x).abs() < near, "from its corner");
        }
        let placed = placed_on(A4, margins, page, Scaling::ActualSize, 2.0);
        assert_eq!(placed.into, Some([0.0, 0.0, 595.0, 842.0]));
        assert!(placed.overhangs, "and what the margins take is said");
    }

    /// GTK states a printer's margins for the paper upright, and a landscape sheet has the paper's
    /// bottom along its left edge and its top along its right (review 3212 R01): a page as wide as the
    /// sheet is fitted between those two.
    #[test]
    fn a_landscape_sheet_has_the_papers_margins_turned_with_it() {
        use gtk4::PageOrientation::{Landscape, Portrait, ReverseLandscape, ReversePortrait};
        let paper = HardMargins::new(12.0, 36.0, 12.0, 18.0);
        let page = Some(size(842.0, 474.0));
        for (orientation, left, right) in [(Landscape, 36.0, 12.0), (ReverseLandscape, 12.0, 36.0)]
        {
            let margins = paper.turned(turn_of(orientation));
            let placed = placed_on((842.0, 595.0), margins, page, Scaling::ShrinkToFit, 2.0);
            let [x, _, width, _] = placed.into.expect("a placement");
            assert!(
                x >= left - 1e-3 && x + width <= 842.0 - right + 1e-3 && !placed.overhangs,
                "{orientation:?}: {placed:?}"
            );
        }
        assert_eq!(turn_of(Portrait), Turn::Upright);
        assert_eq!(turn_of(ReversePortrait), Turn::UpsideDown);
    }

    /// A page whose size the viewer did not answer keeps the context's corner at its own size.
    #[test]
    fn an_unknown_page_keeps_the_corner() {
        let placed = placed_on(A4, none(), None, Scaling::ShrinkToFit, 2.0);
        assert_eq!(placed.into, None);
        assert!((placed.sheet.page_scale - 1.0).abs() < f32::EPSILON);
    }
}

/// The page of a print job that is to be drawn and that a worker has still to answer for, by its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Awaited {
    /// It is drawn as it comes.
    Page(usize),
    /// The person stopped the job while it was waited for.
    Stopped(usize),
}

/// What a print job ends on: a reason it was stopped for outlives GTK's `Cancel`, and a page that
/// cannot be drawn stops the job rather than going to paper blank (ADR 8269).
#[cfg(test)]
mod ending_tests {
    use std::cell::RefCell;
    use std::sync::Arc;

    use super::{Spooling, finish_the_printed_page, stopped_at, the_job_ends_on};

    /// A sheet that records what was done to it, whose paint fails where `paint_fails` says so.
    #[derive(Default)]
    struct Recorded {
        done: RefCell<Vec<String>>,
        paint_fails: bool,
    }

    impl Spooling for Recorded {
        fn defer(&self) {
            self.done.borrow_mut().push("defer".to_owned());
        }
        fn cancel(&self) {
            self.done.borrow_mut().push("cancel".to_owned());
        }
        fn stop_on(&self, ending: String) {
            self.done.borrow_mut().push(format!("stop: {ending}"));
        }
        fn finish(&self) {
            self.done.borrow_mut().push("finish".to_owned());
        }
        fn paint(&self, _raster: &pdf_render::Raster) -> Result<(), String> {
            if self.paint_fails {
                Err("out of memory".to_owned())
            } else {
                self.done.borrow_mut().push("paint".to_owned());
                Ok(())
            }
        }
        fn chosen(&self, pages: usize) -> Vec<usize> {
            (0..pages).collect()
        }
        fn of(&self) -> i32 {
            3
        }
    }

    /// An empty ten-point page drawn at its own size, so that its draw finishes at once.
    fn a_page(
        page: usize,
        drawn: bool,
        reports: Vec<String>,
    ) -> viewer_host::printing::PrintingPage {
        let list = pdf_render::DisplayList::new(pdf_render::Size {
            width: 10.0,
            height: 10.0,
        });
        let target = drawn.then_some(pdf_render::TargetSpec {
            width: 10,
            height: 10,
            transform: pdf_render::Transform::IDENTITY,
        });
        viewer_host::printing::PrintingPage::crossed(page, Arc::new(list), target, reports)
    }

    /// **ISO 32000-2 §7.6.4.2, Table 22 bit 12**: a file destination the bit withholds is refused
    /// by name, and GTK then answers the job as `Cancel`. The refusal is the sentence the job ends
    /// on, not "printing cancelled", which the person did not press.
    #[test]
    fn a_refused_file_destination_is_what_the_job_ends_on() {
        let refusal = "this document withholds a faithful copy, so it is not printed to a file";
        assert_eq!(
            the_job_ends_on(
                Ok(gtk4::PrintOperationResult::Cancel),
                Some(refusal.to_owned()),
                None
            ),
            refusal
        );
        assert_eq!(
            the_job_ends_on(Ok(gtk4::PrintOperationResult::Cancel), None, None),
            "printing cancelled",
            "the person's own Cancel is still said as one"
        );
        assert_eq!(
            the_job_ends_on(Ok(gtk4::PrintOperationResult::Apply), None, None),
            "the print job was sent"
        );
        assert_eq!(
            the_job_ends_on(
                Ok(gtk4::PrintOperationResult::Apply),
                None,
                Some("/tmp/a.pdf")
            ),
            "the print job was written to /tmp/a.pdf",
            "a file is spoken of as a file"
        );
        assert_eq!(
            the_job_ends_on(
                Ok(gtk4::PrintOperationResult::Apply),
                Some("printing stopped and nothing was sent: page 2 did not print".to_owned()),
                Some("/tmp/a.pdf")
            ),
            "printing stopped and nothing was sent: page 2 did not print",
            "a stopped job is never said to be sent"
        );
    }

    /// **A page that could not be painted stops the job** (principle 1, ADR 8269): the sheet is
    /// stopped on the reason before it is finished, so GTK spools nothing blank in its place.
    #[test]
    fn a_page_that_cannot_be_painted_stops_the_job_before_its_sheet_is_finished() {
        let sheet = Recorded {
            paint_fails: true,
            ..Recorded::default()
        };
        let said = finish_the_printed_page(a_page(1, true, Vec::new()), &sheet);
        let why = "page 2 did not print: out of memory";
        assert_eq!(said, vec![why.to_owned()]);
        assert_eq!(
            sheet.done.into_inner(),
            vec![format!("stop: {}", stopped_at(why)), "finish".to_owned()]
        );
    }

    /// The page a worker has not answered for yet when GTK asks for it is drawn as the answer comes, and not
    /// taken for one that will not print; and a job the person stops before that ends on the stop.
    #[gtk4::test]
    fn a_page_answered_later_is_drawn_when_it_is_there() {
        use viewer_core::{Command, Printing, Sheet};
        let _later = super::super::hearing::Later::from_now_on();
        let host = super::super::chrome_tests::a_window();
        let paper = Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        };
        for (stops, ends) in [
            (false, ["defer", "paint", "finish"]),
            (true, ["defer", "cancel", "finish"]),
        ] {
            let started = Command::Print(Printing::Start(paper));
            host.borrow_mut().told(started);
            let sheet = std::rc::Rc::new(Recorded::default());
            host.borrow_mut()
                .start_a_printed_page(std::rc::Rc::clone(&sheet) as _, 0);
            assert!(
                host.borrow().print_awaits.is_some(),
                "the page was there at once"
            );
            if stops {
                assert!(host.borrow_mut().stop_the_printing());
            }
            super::super::chrome_tests::turn_until(&host, "finished the sheet", |_| {
                sheet.done.borrow().len() == ends.len()
            });
            assert_eq!(*sheet.done.borrow(), ends);
            host.borrow_mut().told(Command::Print(Printing::Finish));
        }
    }

    /// A page the viewer gave no target, its reports saying why, stops the job on that reason.
    #[test]
    fn a_page_with_nothing_to_draw_onto_stops_the_job_on_its_reason() {
        let reason = "page 3 did not print: it needs more pixels than a page may have";
        let sheet = Recorded::default();
        let said = finish_the_printed_page(a_page(2, false, vec![reason.to_owned()]), &sheet);
        assert_eq!(said, vec![reason.to_owned()]);
        assert_eq!(
            sheet.done.into_inner(),
            vec![format!("stop: {}", stopped_at(reason)), "finish".to_owned()]
        );
    }

    /// A page that drew and painted goes on as before: nothing stops the job.
    #[test]
    fn a_page_that_drew_is_painted_and_the_job_goes_on() {
        let sheet = Recorded::default();
        let said = finish_the_printed_page(a_page(0, true, Vec::new()), &sheet);
        assert!(said.is_empty(), "{said:?}");
        assert_eq!(sheet.done.into_inner(), vec!["paint", "finish"]);
    }
}

#[cfg(test)]
mod print_defaults_settings_spec_audit;
