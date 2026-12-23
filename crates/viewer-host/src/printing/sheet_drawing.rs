//! A printed page drawn off the toolkit's thread, where the reader can stop it (review 2392-Q04,
//! ADR 4127).
//!
//! **ADR 0668's argument, at the printer's resolution.** A window's toolkit thread is the one that
//! reads keys and repaints, so a page drawn on it takes the window with it for as long as it
//! draws, and leaves no thread from which a [`pdf_render::Interrupt`] could be raised. ADR 0668
//! moved the screen's drawing off that thread for a page written to draw for 27.6 s; a printed
//! page is the same display list drawn at the job's resolution, `(dpi / 72)²` times the pixels of
//! a page at 72 dpi, once for every page in the range. So each sheet is drawn here, on a thread of
//! its own under an interrupt the rasteriser reads once per command: the toolkit's loop keeps
//! turning while it draws, says which page of how many it is at, and a stop the reader asks for
//! raises the interrupt.
//!
//! What a toolkit does with the pixels — a `QPainter` on a `QPrinter`, a cairo context GTK hands
//! its `draw-page` signal — stays the toolkit's. What is the same in both is here: the draw, the
//! stop, and the sentences a page that did not print leaves behind (trap 5).

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use pdf_model::icc::Rendering;
use pdf_model::output_intent::PrintPress;
use pdf_model::print_conversion::PrintConversion;
use pdf_render::{DisplayList, Interrupt, Raster, Rasterizer as _, TargetSpec, TransferDevice};
use render_cpu::{CpuRasterError, CpuRasterizer, PressRaster};

/// How long a toolkit waits for a sheet before it turns its loop once more.
///
/// Short enough that a key or a cancel is read within a frame or two of being pressed, long enough
/// that a page which draws in tens of milliseconds is answered by the first wait.
pub const POLL: Duration = Duration::from_millis(20);

/// What became of one sheet's draw.
#[derive(Debug)]
pub enum Drawn {
    /// The page's pixels, row-major RGBA8 with no padding.
    Drawn(Raster),
    /// The page as its press's own components on paper, where it composites in the press its
    /// print is for (ADR 9142).
    Inked(PressRaster),
    /// The page converted into its print's press through the intent's `B2A` table, with §10.5's
    /// functions on the press's four components after the conversion (ADRs 3909, 9206).
    Converted(PressRaster),
    /// The reader stopped the job while this page was drawing; nothing of it is printed.
    Stopped,
    /// The rasteriser refused the page, in its words.
    Refused(String),
}

/// One page's marks being drawn at the job's resolution on a thread of its own.
#[derive(Debug)]
pub struct SheetDrawing {
    /// Raised by [`Self::stop`], and read by the rasteriser once per command.
    interrupt: Interrupt,
    /// The thread's one answer.
    answer: Receiver<Result<Drawn, CpuRasterError>>,
    /// The answer, once it has come.
    drawn: Option<Drawn>,
}

impl SheetDrawing {
    /// Starts drawing `list` onto `target` on a thread of its own.
    ///
    /// Where the operating system refuses a thread, the sheet is refused at once and says so,
    /// rather than drawn on the toolkit's thread after all: that is the shape this type exists
    /// to remove.
    #[must_use]
    pub fn start(list: Arc<DisplayList>, target: TargetSpec) -> Self {
        Self::start_on(list, target, false, None)
    }

    /// [`Self::start`], drawing the page in its press's own components where it composites in
    /// them (`render_cpu::CpuRasterizer::rasterize_press`, ADR 9142). A page the press's ending
    /// refuses is drawn as [`Self::start`] draws it, for the conversion at the output.
    #[must_use]
    pub fn start_inked(list: Arc<DisplayList>, target: TargetSpec) -> Self {
        Self::start_on(list, target, true, None)
    }

    /// The draw, inked or as the screen draws it — or, where `conversion` is the press the job
    /// spools in and the page carries §10.5's functions, converted here so that they go on the
    /// press's components after the conversion rather than on the screen's before it (ADR 9206).
    /// A page that carries none is converted where the spool converts every other page, which
    /// gives the same ink.
    fn start_on(
        list: Arc<DisplayList>,
        target: TargetSpec,
        inked: bool,
        conversion: Option<PrintConversion>,
    ) -> Self {
        let interrupt = Interrupt::new();
        let (sending, answer) = mpsc::channel();
        let raised = interrupt.clone();
        let spawned = std::thread::Builder::new()
            .name("print-sheet".to_owned())
            .spawn(move || {
                let mut rasterizer = CpuRasterizer::new().interruptible(raised);
                let pressed = if inked {
                    match rasterizer.rasterize_press(&list, target) {
                        Err(CpuRasterError::NotInPress(_)) => None,
                        other => Some(other.map(Drawn::Inked)),
                    }
                } else {
                    None
                };
                let conversion = conversion.filter(|_| {
                    list.transfers()
                        .is_some_and(|channel| channel.device() == TransferDevice::Screen)
                });
                let drawn = pressed.unwrap_or_else(|| match conversion {
                    Some(conversion) => converted(&mut rasterizer, &list, target, &conversion),
                    None => rasterizer.rasterize(&list, target).map(Drawn::Drawn),
                });
                // A job that has gone has nobody to hand the sheet to.
                let _ = sending.send(drawn);
            });
        let drawn = spawned
            .err()
            .map(|error| Drawn::Refused(format!("no thread could be started to draw it: {error}")));
        Self {
            interrupt,
            answer,
            drawn,
        }
    }

    /// Asks the draw to stop at its next command. Idempotent; harmless once the sheet is drawn.
    pub fn stop(&self) {
        self.interrupt.raise();
    }

    /// Waits at most `within` for the sheet, answering whether it has finished — drawn, stopped
    /// or refused — so that [`Self::finish`] will not wait.
    pub fn wait_within(&mut self, within: Duration) -> bool {
        if self.drawn.is_some() {
            return true;
        }
        match self.answer.recv_timeout(within) {
            Ok(drawn) => {
                self.drawn = Some(self.judged(drawn));
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => {
                self.drawn = Some(Drawn::Refused(
                    "the thread drawing it ended without an answer".to_owned(),
                ));
                true
            }
        }
    }

    /// What became of the sheet, waiting for it where it is still drawing.
    #[must_use]
    pub fn finish(mut self) -> Drawn {
        while !self.wait_within(POLL) {}
        // `wait_within` answered true, which it does only once `drawn` holds the answer.
        self.drawn.take().unwrap_or(Drawn::Stopped)
    }

    /// The rasteriser's answer, as what became of the sheet.
    fn judged(&self, drawn: Result<Drawn, CpuRasterError>) -> Drawn {
        match drawn {
            Ok(drawn) => drawn,
            Err(CpuRasterError::Target(pdf_render::BackendError::Interrupted)) => Drawn::Stopped,
            // A draw that finished in the moment the stop was asked is still a page the reader
            // stopped: what they asked for is that nothing more prints.
            Err(_) if self.interrupt.raised() => Drawn::Stopped,
            Err(refusal) => Drawn::Refused(refusal.to_string()),
        }
    }
}

/// A page converted into its print's press with §10.5's functions on the press's four components.
/// ISO 32000-2 §10.5:
///
/// > In the sequence of steps for processing colours, the PDF processor shall apply the transfer
/// > function after performing any needed conversions between colour spaces.
///
/// So the page is drawn with its functions left off the screen's colour, converted by the
/// intent's table exactly as the spool converts every other page, and mapped on the ink.
///
/// # Errors
///
/// As the rasteriser's draw and coverage; a converted raster of the wrong shape is a refusal.
fn converted(
    rasterizer: &mut CpuRasterizer,
    list: &DisplayList,
    target: TargetSpec,
    conversion: &PrintConversion,
) -> Result<Drawn, CpuRasterError> {
    let raster = rasterizer.rasterize_for_conversion(list, target)?;
    let mut cmyk = match conversion.separate(&raster.data, raster.width, raster.height) {
        Ok(cmyk) => cmyk,
        Err(shape) => return Ok(Drawn::Refused(shape.to_string())),
    };
    rasterizer.transfer_converted(list, target, &mut cmyk)?;
    Ok(Drawn::Converted(PressRaster {
        width: raster.width,
        height: raster.height,
        cmyk,
    }))
}

/// A sheet nobody waits for any longer — a job ended, a window closed — is not worth the processor
/// time and the raster's memory, so letting go of it stops its draw.
impl Drop for SheetDrawing {
    fn drop(&mut self) {
        self.interrupt.raise();
    }
}

/// One page of a job as the core answered it, drawing — the part of a print job the two toolkit
/// windows share.
#[derive(Debug)]
pub struct PrintingPage {
    /// Which page, zero-based.
    page: usize,
    /// What the page already reports, before its draw.
    reports: Vec<String>,
    /// The core's answer for the page, where this process holds the core: what a type 1
    /// shading's programs met in the draw is asked of it afterwards (ADR 3122). `None` for a page
    /// whose marks crossed from a confined worker ([`Self::crossed`]).
    asked_after: Option<Box<viewer_core::PrintPage>>,
    /// The draw, where the page has a target to draw onto.
    drawing: Option<SheetDrawing>,
}

/// A page of a job once its draw is over.
#[derive(Debug)]
pub struct PrintedSheet {
    /// Which page, zero-based.
    pub page: usize,
    /// Its pixels, where it was drawn as the screen draws it.
    pub raster: Option<Raster>,
    /// Its press's components on paper, where it was drawn in them instead (ADR 9142).
    pub inked: Option<PressRaster>,
    /// Its press's components on paper, where it was converted into them on its own thread
    /// because it carries §10.5's functions (ADR 9206).
    pub converted: Option<PressRaster>,
    /// Every sentence the page leaves: the core's reports, what its draw met afterwards, and why
    /// it did not print where it did not.
    pub reports: Vec<String>,
    /// Whether the reader stopped the job while this page was drawing.
    pub stopped: bool,
}

impl PrintedSheet {
    /// Whether the page's draw left something to print, in whichever of the three forms it was
    /// drawn: a job asks this before it calls a page undrawn (ADR 9677).
    ///
    /// Every field is named, so that a fourth form does not compile until it is answered here.
    #[must_use]
    pub fn drew(&self) -> bool {
        let Self {
            page: _,
            raster,
            inked,
            converted,
            reports: _,
            stopped: _,
        } = self;
        raster.is_some() || inked.is_some() || converted.is_some()
    }

    /// Why a page that left nothing to print did not draw: the last of its own reports, which is
    /// its refusal, or a sentence that at least names it.
    #[must_use]
    pub fn undrawn(&self) -> String {
        self.reports
            .last()
            .cloned()
            .unwrap_or_else(|| format!("page {} could not be drawn", self.page.saturating_add(1)))
    }
}

impl PrintingPage {
    /// Starts drawing the page `Query::PrintPage` answered with.
    #[must_use]
    pub fn start(printed: Box<viewer_core::PrintPage>) -> Self {
        Self::start_as(printed, false, None)
    }

    /// Starts drawing the page `Query::PrintPage` answered with, for a job that spools in its
    /// press's colourants: in the press's own components where the page composites in them
    /// ([`pdf_model::output_intent::PrintPress::drawn_in`], ADR 9142), otherwise as
    /// [`Self::start`] draws it — converted into the press under `rendering` on the sheet's own
    /// thread where the page carries §10.5's functions (ADR 9206).
    #[must_use]
    pub fn start_onto(printed: Box<viewer_core::PrintPage>, rendering: Rendering) -> Self {
        let inked = printed.press.as_ref().is_some_and(|press| press.drawn_in);
        let conversion = conversion_into(printed.press.as_ref(), rendering);
        Self::start_as(printed, inked, conversion)
    }

    /// The page's draw, inked, converted or as the screen draws it.
    fn start_as(
        printed: Box<viewer_core::PrintPage>,
        inked: bool,
        conversion: Option<PrintConversion>,
    ) -> Self {
        let drawing = printed.target.map(|target| {
            SheetDrawing::start_on(Arc::clone(&printed.list), target, inked, conversion)
        });
        Self {
            page: printed.page,
            reports: printed.reports.clone(),
            asked_after: Some(printed),
            drawing,
        }
    }

    /// Starts drawing a page whose `Query::PrintPage` answer crossed from a confined worker: its
    /// marks, its target and its reports, as `viewer_confined::Reply::PrintPage` carries them
    /// (ADR 5261).
    ///
    /// **What this side cannot ask afterwards** is what a type 1 shading's programs met in the
    /// draw ([`viewer_core::PrintPage::faults_after_drawing`]): that record is the interpretation's,
    /// and the interpretation stayed in the worker. The confined window's screen draws the same
    /// marks under the same limit, and `doc/todo/15` names it for both.
    #[must_use]
    pub fn crossed(
        page: usize,
        list: Arc<DisplayList>,
        target: Option<TargetSpec>,
        reports: Vec<String>,
    ) -> Self {
        Self {
            page,
            reports,
            asked_after: None,
            drawing: target.map(|target| SheetDrawing::start(list, target)),
        }
    }

    /// [`Self::crossed`], for a job that spools in `press`'s colourants: drawn in the press's own
    /// components where the worker said the page composites in them, as [`Self::start_onto`]
    /// draws an in-process page (ADR 9142), and converted under `rendering` where it carries
    /// §10.5's functions (ADR 9206).
    #[must_use]
    pub fn crossed_onto(
        page: usize,
        list: Arc<DisplayList>,
        target: Option<TargetSpec>,
        reports: Vec<String>,
        press: Option<&PrintPress>,
        rendering: Rendering,
    ) -> Self {
        let inked = press.is_some_and(|press| press.drawn_in);
        let conversion = conversion_into(press, rendering);
        Self {
            page,
            reports,
            asked_after: None,
            drawing: target.map(|target| SheetDrawing::start_on(list, target, inked, conversion)),
        }
    }

    /// Asks the draw to stop at its next command.
    pub fn stop(&self) {
        if let Some(drawing) = &self.drawing {
            drawing.stop();
        }
    }

    /// Waits at most `within`, answering whether the page's draw is over.
    pub fn wait_within(&mut self, within: Duration) -> bool {
        self.drawing
            .as_mut()
            .is_none_or(|drawing| drawing.wait_within(within))
    }

    /// The page once its draw is over, waiting for it where it is still drawing.
    #[must_use]
    pub fn finish(self) -> PrintedSheet {
        let Self {
            page,
            mut reports,
            asked_after,
            drawing,
        } = self;
        let Some(drawing) = drawing else {
            // No target: the core's reports already say why (`viewer_core::PrintPage::target`).
            return PrintedSheet {
                page,
                raster: None,
                inked: None,
                converted: None,
                reports,
                stopped: false,
            };
        };
        let drawn = drawing.finish();
        if matches!(drawn, Drawn::Stopped) {
            return PrintedSheet {
                page,
                raster: None,
                inked: None,
                converted: None,
                reports,
                stopped: true,
            };
        }
        // A type 1 shading's grid is evaluated in that draw, a refused one's in part, after the
        // reports were worded, so what its programs met is asked of the page now (ADR 3122).
        if let Some(printed) = asked_after {
            reports.extend(printed.faults_after_drawing());
        }
        let (raster, inked, converted) = match drawn {
            Drawn::Drawn(raster) => (Some(raster), None, None),
            Drawn::Inked(inked) => (None, Some(inked), None),
            Drawn::Converted(converted) => (None, None, Some(converted)),
            Drawn::Refused(refusal) => {
                reports.push(format!(
                    "page {} did not print: {refusal}",
                    page.saturating_add(1)
                ));
                (None, None, None)
            }
            Drawn::Stopped => (None, None, None),
        };
        PrintedSheet {
            page,
            raster,
            inked,
            converted,
            reports,
            stopped: false,
        }
    }
}

/// The conversion into `press` under `rendering`, where the press can be converted into: one with
/// no `B2A` is none, and its page is drawn as the screen draws it, for the spool to send in RGB and
/// say why (`crate::spool::SpoolingJob::add_sheet`).
fn conversion_into(press: Option<&PrintPress>, rendering: Rendering) -> Option<PrintConversion> {
    press.and_then(|press| PrintConversion::new(Arc::clone(&press.profile), rendering).ok())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use pdf_render::{
        BlendMode, Color, Command as Mark, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Size, TargetSpec, Transform,
    };

    use super::{Drawn, SheetDrawing};

    /// A US Letter page that costs as much to draw as `fills` fills of the whole page: what a page
    /// costs is chosen by choosing how many commands to state (ADR 0650), and nothing bounds that.
    fn costly(fills: usize) -> Arc<DisplayList> {
        let size = Size {
            width: 612.0,
            height: 792.0,
        };
        let mut list = DisplayList::new(size);
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        path.push(PathCommand::LineTo(Point::new(size.width, 0.0)));
        path.push(PathCommand::LineTo(Point::new(size.width, size.height)));
        path.push(PathCommand::LineTo(Point::new(0.0, size.height)));
        path.push(PathCommand::Close);
        let path = Arc::new(path);
        for _ in 0..fills {
            list.push(Mark::Fill {
                path: Arc::clone(&path),
                transform: Transform::IDENTITY,
                paint: Paint::Solid(Color::rgb(0.1, 0.25, 0.5)),
                fill_rule: FillRule::NonZero,
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        Arc::new(list)
    }

    /// The page at 300 dpi, a printer's resolution (`super::super::DEFAULT_DPI`).
    fn at_300_dpi() -> TargetSpec {
        let scale = 300.0 / 72.0;
        TargetSpec {
            width: 2550,
            height: 3300,
            transform: Transform::scale(scale, scale),
        }
    }

    /// **A sheet is drawn off the calling thread, and a stop asked from that thread ends it as
    /// stopped, not printed** (review 2392-Q04). The page states a hundred thousand fills of the
    /// whole sheet at 300 dpi, minutes of drawing on any machine, so the two facts are read from
    /// the sheet's state and not from a clock: `start` handed back a sheet still drawing, which it
    /// cannot have done had it drawn on this thread, and the answer is `Stopped`, which the
    /// rasteriser gives only to a draw the interrupt ended before its last command. A bound in
    /// milliseconds would let the machine's load decide the verdict.
    #[test]
    fn a_sheet_past_its_budget_is_stopped_from_the_toolkits_thread() {
        let mut drawing = SheetDrawing::start(costly(100_000), at_300_dpi());
        assert!(
            !drawing.wait_within(Duration::ZERO),
            "the sheet had an answer as soon as it was started: it drew on the calling thread"
        );
        drawing.stop();
        let drawn = drawing.finish();
        assert!(
            matches!(drawn, Drawn::Stopped),
            "a stopped sheet is stopped, not printed: {drawn:?}"
        );
    }
}
