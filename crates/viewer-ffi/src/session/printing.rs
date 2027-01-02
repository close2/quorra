//! The granted print operation and its retained page raster.

use super::{PrintedPage, Session};
use crate::events::Events;
use crate::reads::asked;
use crate::status::Status;
use pdf_render::Rasterizer as _;
use render_cpu::CpuRasterizer;
use viewer_core::{Answer, Command, Query};

use crate::kinds::{PrintHeldKind, PrintHoldKind};

impl Session {
    /// How large one page of the print operation is, in default user space units, before it is
    /// drawn — `viewer_core::Query::PrintSize`.
    ///
    /// §12.2, Table 147's `/PickTrayByPDFSize` states "whether the PDF page size shall be used to
    /// select the input paper tray", so a caller honouring it chooses each sheet from this and
    /// states it with `quorra_print_placed` before drawing the page onto it (ADR 2919).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no print operation is running or the document has no such page.
    pub fn print_size(&self, page: usize) -> Result<(f32, f32), Status> {
        match asked(&self.viewer, Query::PrintSize(page))? {
            Answer::PrintSize(size) => Ok((size.width, size.height)),
            _ => Err(Status::NoAnswer),
        }
    }

    /// One page of the print operation `Session::print` began, rasterised on the processor.
    ///
    /// **The rasteriser is here for [`super::rasterise`]'s reason**: `viewer_core::Query::PrintPage`
    /// answers with a display list, which is clauses 8 and 9 in a data structure and not a thing
    /// to put in a header, and what a C caller wants from a printed page is pixels. It is the CPU
    /// backend rather than a device because that backend is this project's correctness oracle,
    /// which is RFC 0004's whole argument for rendering the printed page ourselves.
    ///
    /// The pixels wait here until [`Session::print_page_copy`] takes them.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no print operation is running or the document has no such page,
    /// and [`Status::RenderRefused`] where this page's marks will not go onto a raster at the
    /// job's resolution — the reason is among the page's reports either way.
    pub fn print_page(&mut self, page: usize) -> Result<(u32, u32, usize), Status> {
        let Answer::PrintPage(printed) = asked(&self.viewer, Query::PrintPage(page))? else {
            return Err(Status::NoAnswer);
        };
        let Some(target) = printed.target else {
            self.printed = None;
            return Err(Status::RenderRefused);
        };
        let raster = CpuRasterizer::new()
            .rasterize(&printed.list, target)
            .map_err(|_| Status::RenderRefused)?;
        // A type 1 shading's grid is evaluated in that draw, after the reports were worded, so
        // what its programs met is asked of the page now (ADR 3122).
        let faults = printed.faults_after_drawing();
        let mut reports = printed.reports;
        reports.extend(faults);
        let size = (raster.width, raster.height, raster.data.len());
        self.printed = Some(PrintedPage {
            page,
            raster,
            reports,
        });
        Ok(size)
    }

    /// Copies the page [`Session::print_page`] drew into a buffer the caller owns.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no page has been drawn or the one drawn is a different page, and
    /// [`Status::BufferTooSmall`] where `into` is shorter than that call said.
    pub fn print_page_copy(&self, page: usize, into: &mut [u8]) -> Result<usize, Status> {
        let data = self.print_page_pixels(page)?;
        let Some(room) = into.get_mut(..data.len()) else {
            return Err(Status::BufferTooSmall);
        };
        room.copy_from_slice(data);
        Ok(data.len())
    }

    /// The pixels of the page [`Session::print_page`] drew, which [`Self::print_page_copy`] copies:
    /// the C entry point asks for them so that it builds a slice over the caller's buffer only at
    /// their length.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no page has been drawn or the one drawn is a different page.
    pub fn print_page_pixels(&self, page: usize) -> Result<&[u8], Status> {
        let printed = self
            .printed
            .as_ref()
            .filter(|held| held.page == page)
            .ok_or(Status::NoAnswer)?;
        Ok(&printed.raster.data)
    }

    /// What could not be drawn on the page [`Session::print_page`] drew, one sentence apiece.
    ///
    /// Trap 5's channel for a printed page: a page that goes to the printer with something
    /// missing says so, rather than coming out short in silence.
    #[must_use]
    pub fn printed_reports(&self) -> &[String] {
        self.printed
            .as_ref()
            .map_or(&[] as &[String], |printed| &printed.reports)
    }

    /// ADR 4337 point 5 over the job's `pages` (zero-based), before the first is drawn: the losses
    /// counted and `level` — a `QUORRA_LEVEL_*`, the caller's reader's — applied by the one
    /// decision every print route asks (`viewer_host::printing::hold`, ADR 4797). Answers a
    /// `QUORRA_PRINT_HOLD_*`; the words are [`Self::print_held`]'s.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a level that is none, and [`Status::NoAnswer`] where no print
    /// operation is running or a page is not one of its document's. [`Status::NotYet`] where the
    /// viewer has not answered for one; nothing is held then, and the print stands, so the caller
    /// asks again.
    pub fn print_hold(&mut self, pages: &[usize], level: u32) -> Result<u32, Status> {
        let level = usize::try_from(level)
            .ok()
            .and_then(|place| viewer_host::printing::PrintLosses::ALL.get(place).copied())
            .ok_or(Status::WrongKind)?;
        self.print_held = None;
        for &page in pages {
            if !matches!(
                asked(&self.viewer, Query::PrintSize(page))?,
                Answer::PrintSize(_)
            ) {
                return Err(Status::NoAnswer);
            }
        }
        let held = viewer_host::printing::hold(&self.viewer, pages.iter().copied(), level)
            .map_err(|viewer_host::answering::NotYet| Status::NotYet)?;
        let verdict = match held {
            viewer_host::printing::Held::Print { .. } => PrintHoldKind::Print,
            viewer_host::printing::Held::Ask { .. } => PrintHoldKind::Ask,
            viewer_host::printing::Held::Refuse(_) => PrintHoldKind::Refuse,
        };
        self.print_held = Some(held);
        Ok(verdict as u32)
    }

    /// One part of the decision [`Self::print_hold`] took, a `QUORRA_PRINT_HELD_*`, or `None`
    /// where that decision has no such part — no warning on a job that prints unsaid, no question
    /// on one that is not asked — or none was taken.
    #[must_use]
    pub fn print_held(&self, part: u32) -> Option<&str> {
        use viewer_host::printing::Held;
        let held = self.print_held.as_ref()?;
        match (PrintHeldKind::from_code(part)?, held) {
            (PrintHeldKind::Title, _) => Some(viewer_host::printing::PRINT_LOSSES_TITLE),
            (PrintHeldKind::Said, Held::Print { said }) => said.as_deref(),
            (PrintHeldKind::Said, Held::Refuse(said)) => Some(said),
            (PrintHeldKind::Reasons, Held::Ask { question, .. }) => Some(&question.reasons),
            (PrintHeldKind::Choice, Held::Ask { question, .. }) => Some(&question.choice),
            (PrintHeldKind::Declined, Held::Ask { declined, .. }) => Some(declined),
            (PrintHeldKind::Each, Held::Ask { each, .. }) => Some(each),
            _ => None,
        }
    }

    /// §7.6.4.2's bit 3 asked as an operation, and the print intent if it is granted.
    #[must_use]
    pub fn print(&mut self, printing: viewer_core::Printing) -> Events {
        self.handle(Command::Print(printing))
    }
}
