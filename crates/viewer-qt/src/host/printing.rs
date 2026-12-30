//! RFC 0004's print path: the grant, the dialogue's job and paper, each page drawn on the
//! processor and painted by the C++ side (ADR 1180; filed here by ADR 1908).

use viewer_core::{Answer, Command, Printing, Query};
use viewer_host::native_window::NativeWindow;
use viewer_host::printing::PageSet;

use crate::bridge::ffi::{
    QtPagePaper, QtPressJob, QtPrintArrangement, QtPrintCell, QtPrintHold, QtPrintJob, QtPrintPlace,
};

use super::Host;

/// What the grant said about a print job, for the dialogue that opens on it.
pub(super) struct PrintJob {
    /// How many pages the document has.
    pages: usize,
    /// The page's own extent in §8.3.2.3's points, after §7.7.3.3's `/Rotate`.
    page: (f32, f32),
    /// §7.6.4.2's Table 22 bit 12, as the core answered it.
    fidelity: viewer_core::Fidelity,
    /// The core's grant, which a submission over IPP is made under (ADR 8958): `None` until
    /// [`Self::granted`] hands it over.
    grant: Option<viewer_host::print_submission::PrintGrant>,
    /// §12.2's Table 147, as the dialogue's opening state.
    defaults: viewer_host::PrintDefaults,
    /// Whether §12.2's `/Enforce` holds the dialogue's scaling to the document's (ADR 2840).
    scaling_held: bool,
    /// The last sheet a page chose by its size and the core was told of, so that a run of pages
    /// of one size states it once (ADR 2919).
    paper_by_page: Option<(f32, f32)>,
    /// The last sheet a page's own cell stated to the core, so that a run of pages of one size
    /// states it once (ADR 5559).
    sheet_by_cell: Option<viewer_core::Sheet>,
    /// The paper and the arrangement the dialogue settled on, as [`Host::print_paper`] was
    /// told them, which every page's own cell is placed on.
    arrangement: Option<Arrangement>,
    /// What the printer cannot mark of the sheet laid in, as it lies there ([`Host::print_margins`]).
    margins: viewer_host::printing::HardMargins,
    /// Whether a page of this job has been drawn, which is what makes its end a job that was sent.
    drawn_any: bool,
    /// The page, zero-based, last begun, which is where a stop that comes between two pages ends
    /// the job.
    last_begun: Option<usize>,
    /// What ended the job before its last page, where something did: the first of them.
    cut_short: Option<CutShort>,
    /// How many pages the print system keeps of a job cut short, because it takes none back.
    kept: usize,
    /// The file the job is written to, where it is not sent to a printer.
    file: Option<String>,
    /// Which pages alone that file has, where the dialogue still showed such a choice.
    only: Option<&'static str>,
    /// What the job says where its losses are not printed: the sentence a declined question
    /// would end it on, until it is answered, and then the job's last word where it was declined
    /// or refused (ADR 4797).
    held_back: Option<String>,
    /// Whether the job's losses stopped it before any page was drawn.
    refused: bool,
}

impl PrintJob {
    /// The core's grant of this job, which the press's route is submitted under.
    pub(super) fn granted(&mut self, grant: viewer_host::print_submission::PrintGrant) {
        self.grant = Some(grant);
    }
}

/// The paper and the arrangement a person chose in the print dialogue.
#[derive(Debug, Clone, Copy)]
struct Arrangement {
    /// The sheet's extent, in points.
    paper: (f32, f32),
    /// The printer's resolution, in dots per inch.
    dpi: f32,
    /// How a page meets its cell.
    scaling: viewer_host::printing::Scaling,
    /// How many pages share a sheet.
    per_sheet: viewer_host::printing::PagesPerSheet,
}

/// Where the `index`th page of a sheet goes in `arrangement`, a page of `extent` on a printer that cannot
/// mark `margins`; `None` where paper or page have no extent.
fn placed_on(
    arrangement: Arrangement,
    margins: viewer_host::printing::HardMargins,
    extent: (f32, f32),
    index: usize,
) -> Option<viewer_host::printing::OnTheSheet> {
    viewer_host::printing::on_the_sheet(
        arrangement.paper,
        margins,
        extent,
        arrangement.scaling,
        arrangement.per_sheet,
        index,
    )
}

/// What ended a job before its last page.
#[derive(Debug)]
enum CutShort {
    /// The reader stopped it at this page, zero-based (ADR 4127).
    Stopped(usize),
    /// A page did not print, which this sentence says with its number: a job goes out whole or
    /// not at all (ADR 8269, ADR 9684).
    Undrawn(String),
    /// The print system did not take this page, zero-based (ADR 9684).
    NotTaken(usize),
}

impl CutShort {
    /// The job's last word, where the print system keeps `kept` of its pages, or `file` holds them.
    fn last_word(&self, kept: usize, file: Option<&str>) -> String {
        let why = match self {
            Self::Stopped(page) => {
                format!("printing was stopped at page {}", page.saturating_add(1))
            }
            Self::Undrawn(sentence) => sentence.clone(),
            Self::NotTaken(page) if file.is_some() => {
                format!("page {} was not written", page.saturating_add(1))
            }
            Self::NotTaken(page) => format!(
                "the print system did not take page {} of the job",
                page.saturating_add(1)
            ),
        };
        match (file, kept) {
            (Some(file), 0) => format!("{why}; no page was written to {file}"),
            (Some(file), 1) => {
                format!("{why}; {file} is not the whole job: it was given 1 page of it")
            }
            (Some(file), pages) => {
                format!("{why}; {file} is not the whole job: it was given {pages} pages of it")
            }
            (None, 0) => format!("{why}; nothing was sent to the printer"),
            (None, 1) => format!(
                "{why}; the print system takes no job back, so the 1 page it was given prints \
                 unless the job is cancelled in its queue"
            ),
            (None, pages) => format!(
                "{why}; the print system takes no job back, so the {pages} pages it was given \
                 print unless the job is cancelled in its queue"
            ),
        }
    }
}

/// The page of the job drawing on a thread of its own, until [`Host::print_page_wait`] finds its
/// draw over (review 2392-Q04, ADR 4127).
#[derive(Debug)]
pub(super) struct Sheet {
    /// Which page, zero-based.
    page: usize,
    /// The draw, or `None` where the core answered no page to print.
    drawing: Option<viewer_host::printing::PrintingPage>,
}

/// One printed page, rasterised and waiting for the C++ side to paint it.
pub(super) struct PrintedPage {
    /// Its pixels, or `None` where the page could not be drawn — the sentences said why.
    raster: Option<pdf_render::Raster>,
}

impl Host {
    /// The grant, on a window whose printing is a picture of what would print.
    ///
    /// §12.5.3's bit 3, §8.11.4.5's `Print` event and §12.5.6.22's sheet are already in force on
    /// every page this window draws, which is RFC 0004 §6's preview. The spool is ADR 1180's
    /// deferral and is named here rather than left as a key that appears to do nothing.
    pub(super) fn showing_what_would_print(
        &mut self,
        pages: usize,
        fidelity: viewer_core::Fidelity,
        scaling_held: bool,
    ) {
        let page = match self.state.viewer.query(Query::PageGeometry(0)) {
            Answer::Geometry(geometry) => (geometry.page.width, geometry.page.height),
            _ => (0.0, 0.0),
        };
        let defaults = match self.state.viewer.query(Query::Preferences) {
            Answer::Preferences(preferences) => viewer_host::PrintDefaults::of(&preferences),
            _ => viewer_host::PrintDefaults::of(
                &pdf_model::viewer_preferences::ViewerPreferences::default(),
            ),
        };
        if let Some(note) = defaults.held_note(scaling_held) {
            self.say(note);
        }
        // §7.6.4.2's Table 22 bit 12, said before the dialogue rather than after a destination was
        // chosen — the same moment `viewer-gtk` says it, because it is the same sentence.
        if let Some(note) = viewer_host::printing::destination_refused(fidelity) {
            self.say(note);
        }
        self.print = Some(PrintJob {
            pages,
            page,
            fidelity,
            grant: None,
            defaults,
            scaling_held,
            paper_by_page: None,
            sheet_by_cell: None,
            arrangement: None,
            margins: viewer_host::printing::HardMargins::default(),
            drawn_any: false,
            last_begun: None,
            cut_short: None,
            kept: 0,
            file: None,
            only: None,
            held_back: None,
            refused: false,
        });
        self.update.print_dialogue = true;
        self.say(&format!(
            "printing, over {pages} page(s) — the pages on the screen are what would print; \
             press the key again to stop"
        ));
    }

    /// The job [`QtUpdate::print_dialogue`] announced, as a dialogue opens on it.
    ///
    /// [`QtUpdate::print_dialogue`]: crate::bridge::ffi::QtUpdate::print_dialogue
    pub(crate) fn print_job(&self) -> QtPrintJob {
        let Some(job) = self.print.as_ref() else {
            return empty_print_job();
        };
        QtPrintJob {
            pages: job.pages,
            page_width: job.page.0,
            page_height: job.page.1,
            degraded: job.fidelity == viewer_core::Fidelity::Degraded,
            refusal: viewer_host::printing::destination_refused(job.fidelity)
                .unwrap_or_default()
                .to_owned(),
            enforcement: job
                .defaults
                .held_note(job.scaling_held)
                .unwrap_or_default()
                .to_owned(),
            scaling_held: job.scaling_held && job.defaults.scaling_enforced,
            copies: narrow(job.defaults.copies.unwrap_or_default()),
            duplex: match job.defaults.duplex {
                None => -1,
                Some(pdf_model::viewer_preferences::Duplex::Simplex) => 0,
                Some(pdf_model::viewer_preferences::Duplex::FlipLongEdge) => 1,
                Some(pdf_model::viewer_preferences::Duplex::FlipShortEdge) => 2,
            },
            // One-based, as Table 147's own NOTE insists, and every pair: §12.2's
            // `/PrintPageRange` is "an array containing an even number of integers" naming each
            // range, and Qt's `QPageRanges` holds several, so the dialogue opens on all of them
            // as the GTK host's does (ADR 2814).
            page_ranges: job
                .defaults
                .page_range
                .iter()
                .flat_map(|&(first, last)| [narrow(first), narrow(last)])
                .collect(),
            no_scaling: job.defaults.scaling
                == pdf_model::viewer_preferences::PrintScaling::NoScaling,
            tray_by_page_size: job.defaults.tray_by_page_size(),
            tray_label: viewer_host::printing::TRAY_BY_PAGE_SIZE.to_owned(),
            shared_label: viewer_host::printing::ACTUAL_SIZE_SHARED.to_owned(),
            press_label: viewer_host::print_route::OFFER.to_owned(),
        }
    }

    /// What the printer cannot mark along the edges of the sheet, in points: none for a file.
    ///
    /// Every page is fitted inside them by the one arithmetic every window prints with
    /// ([`viewer_host::printing::on_the_sheet`], ADR 10711). `turned` says the sheet is landscape and
    /// the four are the upright paper's. Which way the print system then turns the paper Qt does not
    /// say, so each edge takes the wider of the two that may come to lie there.
    pub(crate) fn print_margins(
        &mut self,
        top: f32,
        bottom: f32,
        left: f32,
        right: f32,
        turned: bool,
    ) {
        use viewer_host::printing::{HardMargins, Turn};
        if let Some(job) = self.print.as_mut() {
            job.margins = HardMargins::new(top, bottom, left, right).turned(if turned {
                Turn::LandscapeEitherWay
            } else {
                Turn::Upright
            });
        }
    }

    /// The paper and the arrangement a person chose in that dialogue — `Printing::Paper`.
    ///
    /// **This is where §12.5.6.22's matrix B stops being the identity in this program**: a page
    /// shrunk onto the sheet or placed in an n-up cell states the factor it was scaled by, and a
    /// fixed print watermark is drawn immune to it (ADR 1204).
    pub(crate) fn print_paper(
        &mut self,
        paper_width: f32,
        paper_height: f32,
        dpi: f32,
        scaling: u8,
        per_sheet: u8,
    ) {
        let Some(job) = self.print.as_mut() else {
            return;
        };
        let arrangement = Arrangement {
            paper: (paper_width, paper_height),
            dpi,
            scaling: scale_mode(scaling),
            per_sheet: pages_per_sheet(per_sheet),
        };
        job.arrangement = Some(arrangement);
        let scale = viewer_host::printing::scale_at(job.fidelity, Some(dpi));
        let placed = placed_on(arrangement, job.margins, job.page, 0);
        let sheet = placed.map_or_else(
            || viewer_core::Sheet {
                media: Some([0.0, 0.0, paper_width.max(0.0), paper_height.max(0.0)]),
                scale,
                page_scale: 1.0,
            },
            |placed| viewer_host::printing::sheet_of(&placed, scale),
        );
        self.dispatch(Command::Print(Printing::Paper(sheet)));
    }

    /// §12.2, Table 147's `/PickTrayByPDFSize`, for one page: the paper it goes on is its own size.
    ///
    /// The entry is "whether the PDF page size shall be used to select the input paper tray", and
    /// a print system picks a tray by the paper a sheet asks for — so where the dialogue's box is
    /// checked the C++ side asks this before each page, sets the printer's page layout to the
    /// answer, and paints the page over the whole sheet at its own size. `page` is zero-based.
    ///
    /// **The sheet reaches the core before the page is drawn, where it changed**: §12.5.6.22 places
    /// a `FixedPrint` watermark against "the dimensions of the target media", and each page's media
    /// is now its own, the page on it at matrix B's identity (ADR 2919).
    ///
    /// `known` is false where no job is running or the document has no such page.
    pub(crate) fn print_page_paper(&mut self, page: usize, dpi: f32) -> QtPagePaper {
        let unknown = QtPagePaper {
            known: false,
            short_side: 0.0,
            long_side: 0.0,
            landscape: false,
        };
        let Answer::PrintSize(size) = self.state.viewer.query(Query::PrintSize(page)) else {
            return unknown;
        };
        let Some(job) = self.print.as_mut() else {
            return unknown;
        };
        let paper = viewer_host::printing::paper_for_page(size.width, size.height);
        let (width, height) = paper.as_placed();
        let sheet = viewer_core::Sheet {
            media: Some([0.0, 0.0, width, height]),
            scale: viewer_host::printing::scale_at(job.fidelity, Some(dpi)),
            // The page on paper of its own size: §12.5.6.22's "usual case".
            page_scale: 1.0,
        };
        if job.paper_by_page.replace((width, height)) != Some((width, height)) {
            self.dispatch(Command::Print(Printing::Paper(sheet)));
        }
        QtPagePaper {
            known: true,
            short_side: paper.short,
            long_side: paper.long,
            landscape: paper.landscape,
        }
    }

    /// Where page `page` (zero-based) is painted as the `index`th page of its sheet, on the paper
    /// and in the arrangement [`Self::print_paper`] was given, placed by **that page's own** print
    /// extent; its §12.5.6.22 sheet is stated to the core before it is drawn where it changed
    /// (review 2372-R01, ADR 5559).
    ///
    /// ISO 32000-2 §7.7.3.3's Table 31 gives every page its own `/MediaBox` and `/Rotate`, so a
    /// landscape page in a portrait document, or an A3 insert among A4 pages, has a cell of its
    /// own shape; a cell computed once for the first page would stretch it. The extent is
    /// `Query::PrintSize`, the page's print boundary, rather than the geometry of the page as it
    /// is shown. An empty cell (`width` zero) is a page with no extent, or a job no paper was
    /// chosen for, and draws nothing.
    pub(crate) fn print_page_cell(&mut self, page: usize, index: usize) -> QtPrintCell {
        let empty = QtPrintCell {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        let Answer::PrintSize(size) = self.state.viewer.query(Query::PrintSize(page)) else {
            return empty;
        };
        let Some(job) = self.print.as_mut() else {
            return empty;
        };
        let extent = (size.width, size.height);
        let Some(arrangement) = job.arrangement else {
            return empty;
        };
        let Some(placed) = placed_on(arrangement, job.margins, extent, index) else {
            return empty;
        };
        let scale = viewer_host::printing::scale_at(job.fidelity, Some(arrangement.dpi));
        let sheet = viewer_host::printing::sheet_of(&placed, scale);
        if job.sheet_by_cell.replace(sheet) != Some(sheet) {
            self.dispatch(Command::Print(Printing::Paper(sheet)));
        }
        if placed.overhangs {
            self.say(&viewer_host::printing::cut_at_the_edges(page));
        }
        QtPrintCell {
            x: placed.cell.origin.0,
            y: placed.cell.origin.1,
            width: placed.cell.extent.0,
            height: placed.cell.extent.1,
        }
    }

    /// Says where the printer cannot mark all of page `page` (zero-based) on a paper of the page's own
    /// size, which [`Self::print_page_paper`] answered and the printer now has in.
    pub(crate) fn print_page_on_its_paper(&mut self, page: usize) {
        use viewer_host::printing::{PagesPerSheet, Scaling, on_the_sheet};
        let Some(job) = self.print.as_ref() else {
            return;
        };
        let is_cut = job.paper_by_page.is_some_and(|own| {
            on_the_sheet(
                own,
                job.margins,
                own,
                Scaling::ActualSize,
                PagesPerSheet::One,
                0,
            )
            .is_some_and(|placed| placed.overhangs)
        });
        if is_cut {
            self.say(&viewer_host::printing::cut_at_the_edges(page));
        }
    }

    /// Where each page of one sheet is painted, for the arrangement `print_paper` was given.
    pub(crate) fn print_cells(
        &self,
        paper_width: f32,
        paper_height: f32,
        scaling: u8,
        per_sheet: u8,
    ) -> Vec<QtPrintCell> {
        let Some(job) = self.print.as_ref() else {
            return Vec::new();
        };
        let arrangement = Arrangement {
            paper: (paper_width, paper_height),
            dpi: 0.0,
            scaling: scale_mode(scaling),
            per_sheet: pages_per_sheet(per_sheet),
        };
        (0..arrangement.per_sheet.count())
            .filter_map(|index| placed_on(arrangement, job.margins, job.page, index))
            .map(|placed| placed.cell)
            .map(|cell| QtPrintCell {
                x: cell.origin.0,
                y: cell.origin.1,
                width: cell.extent.0,
                height: cell.extent.1,
            })
            .collect()
    }

    /// ADR 4337 point 5 for this window's job, asked by the C++ side once the dialogue is accepted
    /// and before it begins a page: the losses on `pages` counted and the reader's
    /// `--print-losses=` applied by the one decision every print route asks
    /// ([`viewer_host::printing::hold`], ADR 4797).
    ///
    /// A warning is said here; a refusal is the job's last word, said by [`Self::print_finish`]
    /// once the C++ side ends the job; a question is handed to the C++ side, whose answer comes
    /// back as [`Self::print_answered`]. Where the viewer has not answered for a page yet the C++ side
    /// asks this again while its loop turns, and the print stands meanwhile (ADR 10459).
    pub(crate) fn print_hold(&mut self, mut pages: Vec<usize>) -> QtPrintHold {
        // The marks are named in the document's order, whichever end the job starts from.
        pages.sort_unstable();
        let decision = viewer_host::printing::hold(
            &self.state.viewer,
            pages,
            self.state.restrictions.print_losses(),
        );
        let Ok(decision) = decision else {
            return QtPrintHold {
                verdict: 3,
                title: viewer_host::printing::PRINT_LOSSES_TITLE.to_owned(),
                reasons: viewer_host::printing::NOT_COUNTED_YET.to_owned(),
                choice: String::new(),
            };
        };
        let mut hold = QtPrintHold {
            verdict: 0,
            title: viewer_host::printing::PRINT_LOSSES_TITLE.to_owned(),
            reasons: String::new(),
            choice: String::new(),
        };
        match decision {
            viewer_host::printing::Held::Print { said } => {
                if let Some(said) = said {
                    self.say(&said);
                }
            }
            viewer_host::printing::Held::Ask {
                question,
                each,
                declined,
            } => {
                let question = question.with_each(&each);
                hold.verdict = 1;
                hold.reasons = question.reasons;
                hold.choice = question.choice;
                if let Some(job) = self.print.as_mut() {
                    job.held_back = Some(declined);
                }
            }
            viewer_host::printing::Held::Refuse(said) => {
                hold.verdict = 2;
                if let Some(job) = self.print.as_mut() {
                    job.held_back = Some(said);
                    job.refused = true;
                }
            }
        }
        hold
    }

    /// The answer to [`Self::print_hold`]'s question: a `yes` draws the job as it is, and a `no`
    /// ends it on the marks it would have left out.
    pub(crate) fn print_answered(&mut self, proceed: bool) {
        if let Some(job) = self.print.as_mut() {
            if proceed {
                job.held_back = None;
            } else {
                job.refused = true;
            }
        }
    }

    /// Starts drawing one page of the job on the processor — the backend this project's oracle
    /// is — on a thread of its own, so that the window's loop keeps turning while it draws.
    ///
    /// **Not on the toolkit's thread**: a page at a printer's resolution is `(dpi / 72)²` times
    /// a 72 dpi page's pixels, and a page that draws for seconds would take the window with it,
    /// with no key read and no thread from which the draw could be stopped (ADR 0668's argument,
    /// review 2392-Q04, ADR 4127). [`Self::print_page_wait`] is asked until the draw is over, and
    /// [`Self::print_stop`] stops it.
    pub(crate) fn print_page_start(&mut self, page: usize) {
        self.printed = None;
        if let Some(job) = self.print.as_mut() {
            job.last_begun = Some(page);
        }
        let drawing = match self.state.viewer.query(Query::PrintPage(page)) {
            Answer::PrintPage(printed) => Some(viewer_host::printing::PrintingPage::start(printed)),
            _ => None,
        };
        self.sheet = Some(Sheet { page, drawing });
    }

    /// Waits at most `millis` for the page [`Self::print_page_start`] started, and says how large
    /// its raster is once its draw is over.
    ///
    /// Empty while it is still drawing; `[width, height]` in samples once drawn; `[0, 0]` where
    /// the page is not this document's to print, its marks will not go onto a raster at the job's
    /// resolution, or the reader stopped it. Every refusal is said, and is the job's end: the C++
    /// side draws no further page, and [`Self::print_finish`]'s last word gives the reason
    /// (trap 5, ADR 9684).
    pub(crate) fn print_page_wait(&mut self, millis: u32) -> Vec<u32> {
        let Some(sheet) = self.sheet.as_mut() else {
            return vec![0, 0];
        };
        if let Some(drawing) = sheet.drawing.as_mut()
            && !drawing.wait_within(std::time::Duration::from_millis(u64::from(millis)))
        {
            return Vec::new();
        }
        let Some(Sheet { page, drawing }) = self.sheet.take() else {
            return vec![0, 0];
        };
        let Some(printed) = drawing.map(viewer_host::printing::PrintingPage::finish) else {
            // The core answered no print page, and leaves saying so to the host: the sentence
            // every host says, which names the page, so it is kept as it was said.
            return self.sheet_reported(page, None, &[viewer_host::printing::not_to_print(page)]);
        };
        if printed.stopped {
            // The job's last word names the page it was stopped at (`Self::print_stop`).
            return vec![0, 0];
        }
        self.sheet_reported(page, printed.raster, &printed.reports)
    }

    /// Ends the job at the page last begun, stopping its draw where it is still drawing: the
    /// reader's cancel (ADR 4127).
    pub(crate) fn print_stop(&mut self) {
        if let Some(drawing) = self.sheet.as_ref().and_then(|sheet| sheet.drawing.as_ref()) {
            drawing.stop();
        }
        if let Some(job) = self.print.as_mut()
            && let Some(page) = job.last_begun
        {
            job.cut_short.get_or_insert(CutShort::Stopped(page));
        }
    }

    /// Ends the job before its first page, while it waits to be counted ([`Self::print_hold`]): the
    /// reader's cancel, which [`Self::print_finish`] then says.
    pub(crate) fn print_stop_uncounted(&mut self) {
        if let Some(job) = self.print.as_mut() {
            job.held_back = Some(viewer_host::printing::STOPPED_UNCOUNTED.to_owned());
            job.refused = true;
        }
    }

    /// The print system did not take page `page`, zero-based: the job ends there (ADR 9684).
    pub(crate) fn print_not_taken(&mut self, page: usize) {
        if let Some(job) = self.print.as_mut() {
            job.cut_short.get_or_insert(CutShort::NotTaken(page));
        }
    }

    /// The job is written to `file`, which its last word then speaks of rather than of a printer.
    ///
    /// Where the dialogue's odd, even or `listed` pages were chosen the file has those alone, and
    /// the word says so: Qt's dialogue shows these choices out of reach for a file, so a person may
    /// not expect one made before the file was chosen to hold (ADR 9864).
    pub(crate) fn print_to_file(&mut self, file: &str, set: u8, listed: bool) {
        if let Some(job) = self.print.as_mut() {
            job.only = match (page_set(set), listed) {
                (PageSet::All, false) => None,
                (PageSet::All, true) => Some("the listed pages"),
                (PageSet::Odd, false) => Some("the odd pages"),
                (PageSet::Odd, true) => Some("the odd ones of the listed pages"),
                (PageSet::Even, false) => Some("the even pages"),
                (PageSet::Even, true) => Some("the even ones of the listed pages"),
            };
            job.file = Some(if file.is_empty() {
                "the file".to_owned()
            } else {
                file.to_owned()
            });
        }
    }

    /// How many `pages` of a job cut short the print system keeps, having been asked to take the
    /// job back and not doing so, for [`Self::print_finish`]'s last word.
    pub(crate) fn print_kept(&mut self, pages: usize) {
        if let Some(job) = self.print.as_mut() {
            job.kept = pages;
        }
    }

    /// The `pages` the dialogue chose, zero-based and in the document's order, as the spool of a
    /// job laid out by `arrangement` holds them ([`viewer_host::printing::spooled`], ADR 9864).
    #[expect(
        clippy::unused_self,
        reason = "the C++ side calls the bridge's functions on the host it holds"
    )]
    pub(crate) fn print_order(
        &self,
        pages: &[usize],
        arrangement: QtPrintArrangement,
    ) -> Vec<QtPrintPlace> {
        let arrangement = viewer_host::printing::Arrangement {
            set: page_set(arrangement.set),
            per_sheet: pages_per_sheet(arrangement.per_sheet),
            on_a_side: arrangement.on_a_side,
            two_sided: arrangement.two_sided,
            last_first: arrangement.last_first,
        };
        viewer_host::printing::spooled(pages, arrangement)
            .into_iter()
            .map(|place| QtPrintPlace {
                page: place.page.unwrap_or_default(),
                index: place.index,
                blank: place.page.is_none(),
            })
            .collect()
    }

    /// A page whose draw is over: its pixels kept for the C++ side, its sentences said, and a page
    /// that did not print kept as what the job ends on.
    fn sheet_reported(
        &mut self,
        page: usize,
        raster: Option<pdf_render::Raster>,
        reports: &[String],
    ) -> Vec<u32> {
        let size = raster
            .as_ref()
            .map_or_else(|| vec![0, 0], |raster| vec![raster.width, raster.height]);
        for report in reports {
            self.say(report);
        }
        if let Some(job) = self.print.as_mut() {
            job.drawn_any = true;
            if size == [0, 0] {
                let number = page.saturating_add(1);
                // A refusal that already names its page — the rasteriser's, and the core's for a
                // target it will not make — is kept as it was said.
                let sentence = match reports.last() {
                    Some(last) if last.starts_with(&format!("page {number} ")) => last.clone(),
                    Some(last) => format!("page {number} did not print: {last}"),
                    None => format!("page {number} did not print"),
                };
                job.cut_short.get_or_insert(CutShort::Undrawn(sentence));
            }
        }
        self.printed = Some(PrintedPage { raster });
        size
    }

    /// That page's pixels, row-major RGBA8 with no padding — the layout every raster here has.
    pub(crate) fn print_page_pixels(&self) -> &[u8] {
        self.printed
            .as_ref()
            .and_then(|printed| printed.raster.as_ref())
            .map_or(&[], |raster| raster.data.as_slice())
    }

    /// The end of the operation — §8.11.4.5's "then all groups shall revert to their prior
    /// states". Harmless where none is running, which is what lets the window send it from
    /// wherever its job actually ended.
    ///
    /// Where every page of the job was drawn and taken, the job was sent, and its last word says
    /// so. Where one was not, or the reader stopped it, the last word gives the reason and what is
    /// still to be expected of the printer: the window's last sentence is the one a person reads
    /// (ADR 4045, ADR 9684).
    pub(crate) fn print_finish(&mut self) {
        // A page still drawing is stopped by letting go of it (`viewer_host::printing::SheetDrawing`).
        self.sheet = None;
        let last = self.print.take().and_then(|job| {
            if job.refused {
                return job.held_back;
            }
            if let Some(cut_short) = job.cut_short {
                return Some(cut_short.last_word(job.kept, job.file.as_deref()));
            }
            job.drawn_any.then(|| match &job.file {
                Some(file) => match job.only {
                    Some(only) => format!(
                        "the print job was written to {file}: {only} alone, as the dialogue showed"
                    ),
                    None => format!("the print job was written to {file}"),
                },
                None => "the print job was sent".to_owned(),
            })
        });
        self.finish_the_print();
        // An arrival that waited for the job opens once Qt's loop turns again (ADR 4363).
        self.later_open_the_next();
        self.printed = None;
        if let Some(last) = last {
            self.say(&last);
        }
    }
}

/// The choice [`QtPrintArrangement`]'s `set` numbers.
const fn page_set(set: u8) -> PageSet {
    match set {
        1 => PageSet::Odd,
        2 => PageSet::Even,
        _ => PageSet::All,
    }
}

impl Host {
    /// The press's route for the job the dialogue settled on, where the person left its box
    /// checked (ADR 8958): `queue` is asked what it takes, and where it takes PDF in colour the job
    /// goes that way — `job`'s pages in the order they print, each at its own size,
    /// with the dialogue's copies and sides, and on its paper from its tray (ADR 9680). What the
    /// route does not send, uncollated copies, several pages a sheet and a paper or tray the printer
    /// does not list, takes the job through the `QPrinter`. Answers
    /// whether it went; where it did not, the window has said why.
    ///
    /// Asked here, on the window's thread, once the dialogue has closed: Qt's dialogue says
    /// nothing as its printer changes, so there is no earlier moment to ask, and a print system on
    /// this machine answers in milliseconds.
    pub(crate) fn print_press_start(&mut self, queue: &str, job: &QtPressJob) -> bool {
        let Some(grant) = self.print.as_ref().and_then(|job| job.grant) else {
            return false;
        };
        if let Some(why) = not_the_press_s(job) {
            self.say(why);
            return false;
        }
        let route = match viewer_host::print_route::Route::ask(grant, queue) {
            viewer_host::print_route::Route::Press(route) => route,
            viewer_host::print_route::Route::Toolkit { why } => {
                self.say(&why);
                return false;
            }
        };
        let paper = if job.by_page_size {
            viewer_host::print_route::Paper::PageSize
        } else {
            viewer_host::print_route::Paper::Chosen {
                width: job.paper_width,
                height: job.paper_height,
            }
        };
        let tray = option(job, "InputSlot").or_else(|| option(job, "media-source"));
        let spool: Vec<Option<usize>> = job
            .pages
            .iter()
            .map(|place| (!place.blank).then_some(place.page))
            .collect();
        let extents = spool.iter().flatten().filter_map(|&page| {
            match self.state.viewer.query(Query::PrintSize(page)) {
                Answer::PrintSize(size) => Some(size),
                _ => None,
            }
        });
        let paper = match route.paper(paper, tray, extents) {
            Ok(paper) => paper,
            Err(why) => {
                self.say(&viewer_host::print_route::not_on_that_paper(why));
                return false;
            }
        };
        let sides = match job.duplex {
            0 => Some(viewer_host::print_submission::Sides::OneSided),
            1 => Some(viewer_host::print_submission::Sides::TwoSidedLongEdge),
            2 => Some(viewer_host::print_submission::Sides::TwoSidedShortEdge),
            _ => None,
        };
        let template = viewer_host::print_submission::JobTemplate {
            copies: u16::try_from(job.copies.max(1))
                .ok()
                .and_then(std::num::NonZeroU16::new),
            sides,
            paper: Some(paper),
            options: viewer_host::print_submission::PrintOption::carried(
                job.options
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|[name, value]| (name.as_str(), value.as_str())),
            ),
            ..viewer_host::print_submission::JobTemplate::default()
        };
        // The name the job goes into the queue under: the window's title, which names the
        // document as the person sees it.
        let title = self.title();
        self.say(&format!(
            "printing to {queue} with the inks of the press the document was made for"
        ));
        // The job spools in the press's colourants, so its pages are drawn for that press
        // (§11.4.7's output device, ADR 9174).
        self.dispatch(Command::Print(Printing::OntoPress));
        self.press_print = Some(viewer_host::print_route::PressPrint::start_job(
            route,
            grant,
            (job.dpi > 0.0).then_some(job.dpi),
            spool,
            title,
            template,
        ));
        true
    }

    /// Waits at most `millis` for the press's job and does what it asks next: the next page's
    /// sheet stated and its drawing started, or, once the printer has answered, every sentence the
    /// pages left, the job ended (§8.11.4.5's revert) and its last word said. Answers the page,
    /// zero-based, now drawing, or `-1` once the job is over.
    pub(crate) fn print_press_wait(&mut self, millis: u32) -> i64 {
        let Some(print) = self.press_print.as_mut() else {
            return -1;
        };
        let (scale, within) = (
            print.scale(),
            std::time::Duration::from_millis(u64::from(millis)),
        );
        match print.wait(within) {
            viewer_host::print_route::Progress::Waiting => i64::MAX,
            viewer_host::print_route::Progress::Next(index) => {
                if let Answer::PrintSize(size) = self.state.viewer.query(Query::PrintSize(index)) {
                    self.dispatch(Command::Print(Printing::Paper(
                        viewer_host::print_route::own_size_sheet(size, scale),
                    )));
                }
                let answer = match self.state.viewer.query(Query::PrintPage(index)) {
                    Answer::PrintPage(printed) => Some(printed),
                    _ => None,
                };
                if let Some(print) = self.press_print.as_mut() {
                    print.start(index, answer);
                }
                i64::try_from(index).unwrap_or(i64::MAX)
            }
            viewer_host::print_route::Progress::Over { notes, ending } => {
                self.press_print = None;
                for note in &notes {
                    self.say(note);
                }
                self.print_finish();
                self.say(&ending);
                -1
            }
        }
    }

    /// The reader's cancel on the press's route: the page drawing stops and nothing is sent; the
    /// job ends once [`Self::print_press_wait`] reads it.
    pub(crate) fn print_press_stop(&mut self) {
        if let Some(print) = self.press_print.as_mut() {
            print.stop();
        }
    }
}

/// The value of the print system's own option `name`, where the dialogue set it.
fn option<'job>(job: &'job QtPressJob, name: &str) -> Option<&'job str> {
    job.options
        .as_chunks::<2>()
        .0
        .iter()
        .find(|[named, _]| named == name)
        .map(|[_, value]| value.as_str())
}

/// Why the press's route does not carry `job`, where the dialogue chose something no Print-Job of
/// it states (ADR 8958).
///
/// `page-set` and `number-up` are CUPS's names for the even or odd pages alone and for the pages
/// a sheet, which are what Qt's dialogue sets from its own tabs. The window chooses the even or odd
/// pages itself and takes the first from the options (ADR 9864), so one still here was not taken.
fn not_the_press_s(job: &QtPressJob) -> Option<&'static str> {
    if job.copies > 1 && !job.collate {
        Some(viewer_host::print_route::NOT_UNCOLLATED)
    } else if option(job, "page-set").is_some_and(|set| set != "all") {
        Some(viewer_host::print_route::NOT_EVEN_ODD)
    } else if option(job, "number-up").is_some_and(|pages| pages != "1") {
        Some(viewer_host::print_route::NOT_N_UP)
    } else {
        None
    }
}

/// A job that is not running, which is what a window gets if it asks at any other moment.
fn empty_print_job() -> QtPrintJob {
    QtPrintJob {
        pages: 0,
        page_width: 0.0,
        page_height: 0.0,
        degraded: false,
        refusal: String::new(),
        enforcement: String::new(),
        scaling_held: false,
        copies: 0,
        duplex: -1,
        page_ranges: Vec::new(),
        tray_by_page_size: false,
        tray_label: viewer_host::printing::TRAY_BY_PAGE_SIZE.to_owned(),
        shared_label: viewer_host::printing::ACTUAL_SIZE_SHARED.to_owned(),
        press_label: viewer_host::print_route::OFFER.to_owned(),
        no_scaling: false,
    }
}

/// RFC 0004 §6's scale modes, as the bridge numbers them: 0 actual size, 1 shrink, 2 fit.
///
/// Anything else is the default, because a number this side does not know is a dialogue saying
/// nothing rather than asking for something strange.
fn scale_mode(code: u8) -> viewer_host::printing::Scaling {
    match code {
        0 => viewer_host::printing::Scaling::ActualSize,
        2 => viewer_host::printing::Scaling::FitToPage,
        _ => viewer_host::printing::Scaling::ShrinkToFit,
    }
}

/// RFC 0004 §6's 1, 2 and 4, as the bridge numbers them — the count itself.
fn pages_per_sheet(count: u8) -> viewer_host::printing::PagesPerSheet {
    match count {
        2 => viewer_host::printing::PagesPerSheet::Two,
        4 => viewer_host::printing::PagesPerSheet::Four,
        _ => viewer_host::printing::PagesPerSheet::One,
    }
}

/// A one-based page number or a copy count as the `i32` a `QPrintDialog` takes.
///
/// A number that does not fit is `0`, which is this bridge's "the document stated none": a
/// document asking for four billion copies has said nothing a dialogue can open on.
fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or_default()
}
