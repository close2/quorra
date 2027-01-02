//! The job's steps, each as the executable took it: the queue, the document, the dialog, the
//! pages, the package written and checked, the one decision on its losses, and the spool
//! (RFC 0017 sections 4.2 and 4.3, ADRs 4526, 4541, 4543 and 4585).
//!
//! The order is the argument. Nothing reaches Windows before every check this tree can make has
//! passed or the reader's level has said to print anyway: ADR 4340's check 1 on the print display
//! list, ADR 4337's annotation losses, and check 3's text half on the package as written — each
//! text field's printed characters found again among the package's own glyph runs (ADR 4481). A
//! loss goes through `print_job::job::decide` once for the whole job (ADR 4512).

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;

use pdf_model::restriction::Operation;
use pdf_render::{BackendError, TargetSpec};
use pdf_syntax::ObjectId;
use print_job::capabilities::{self, InputBin};
use print_job::job::{Decision, Level, Loss, Mode};
use print_job::ticket::Tray;
use viewer_core::{
    Answer, Command, DocumentId, Event, PrintPage, Printing, Query, Rendered, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, Secret, Sheet, Viewer,
};

use super::arrange::{self, SheetPaper};
use super::{
    AnnotationAsked, LayerAsked, Output, Question, Restriction, Route, Settings, Status, Stop,
    TrayAsked, Treatment,
};
use crate::devmode::{Devmode, PaperSize, Seed, fallback_dpi};
use crate::dialog::{Answer as DialogAnswer, chosen_ranges, offered_ranges};
use crate::settings::{Chosen, Source, answered, choose as chosen_from};
use crate::system::{BandJob, PrintSystem};
use crate::wait::Ended;
use crate::{Duplex, JobTicket, Orientation, Spooled};

/// The resolution fallback regions are drawn at where neither the setting nor the printer states
/// one: RFC 0017 section 2.3's column.
const DPI: f32 = 300.0;

/// The one document this viewer holds.
const DOCUMENT: DocumentId = DocumentId(1);

/// The job's report a line at a time, its status so far, and what it found, typed.
#[derive(Debug)]
pub(super) struct Record {
    /// What the report says.
    pub(super) lines: Vec<String>,
    /// RFC 0017 section 4.2's status.
    pub(super) status: Status,
    /// Every Table 22 restriction the viewer asked, and what was done about it.
    pub(super) restrictions: Vec<Restriction>,
    /// Every loss the job's decision weighed.
    pub(super) losses: Vec<Loss>,
    /// The queue the plan names; `None` where the caller takes the package or none was planned.
    pub(super) printer: Option<String>,
    /// The resolution fallback regions are drawn at, and where it came from.
    pub(super) dpi: Option<(f32, &'static str)>,
    /// The pages selected, and the document's count.
    pub(super) pages: Option<(usize, usize)>,
    /// What each page's interpretation said, zero-based page first (`PrintPage::reports`): a
    /// repair the interpretation made, or a mark that prints otherwise than shown.
    pub(super) notes: Vec<(usize, String)>,
    /// Every region the package carries as the oracle's raster.
    pub(super) fallbacks: Vec<print_job::xps::Fallback>,
    /// The package's size as written, which is what the queue or the caller is given.
    pub(super) package_bytes: Option<usize>,
    /// Why the lists above are not whole, where the worker that held them did not report the job.
    pub(super) incomplete: Option<String>,
}

impl Record {
    pub(super) fn new() -> Self {
        Self {
            lines: Vec::new(),
            status: Status::Printed,
            restrictions: Vec::new(),
            losses: Vec::new(),
            printer: None,
            dpi: None,
            pages: None,
            notes: Vec::new(),
            fallbacks: Vec::new(),
            package_bytes: None,
            incomplete: None,
        }
    }

    fn say(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    fn restricted(&mut self, note: &str, treatment: Treatment) {
        self.restrictions.push(Restriction {
            note: note.to_owned(),
            treatment,
        });
    }
}

/// A stop with its status and the report's last line.
fn stop(status: Status, why: impl Into<String>) -> Stop {
    Stop {
        status,
        why: why.into(),
    }
}

/// The stop a job is that the print system did not take: said by the job that sent it, and by a
/// broker whose worker did not live to say it.
pub(crate) fn not_spooled(error: &crate::Error) -> Stop {
    stop(Status::Unsent, format!("not spooled: {error}"))
}

/// The document open in a viewer of its own, with Table 147 and its page count.
pub(super) struct Opened {
    viewer: Viewer,
    preferences: pdf_model::viewer_preferences::ViewerPreferences,
    page_count: usize,
}

/// The queue a job goes to, and what it states.
struct Destination {
    /// Its name, as `EnumPrinters` lists it.
    printer: String,
    /// Its `DEVMODE` and resolutions, where they could be read.
    queue: Option<crate::QueueDefaults>,
}

/// What [`prepare`] hands to [`deliver`].
#[derive(Debug)]
pub(super) struct Ready {
    /// The package.
    pub(super) package: Vec<u8>,
    /// The ticket this tree wrote, which a silent job is spooled under.
    ticket: print_job::ticket::Ticket,
    /// The dialog's whole `DEVMODE`, which a chosen job is spooled under instead (ADR 4541).
    devmode: Option<Vec<u8>>,
    /// The queue; `None` where the caller takes the package.
    printer: Option<String>,
    /// On the GDI route, what the band stream in `package` goes under (ADR 5054).
    gdi: Option<GdiReady>,
}

/// What a GDI job's band stream goes under.
#[derive(Debug)]
struct GdiReady {
    /// Whether its strips are PNG.
    png: bool,
    /// Each sheet's size in points and the paper it asks for.
    sheets: Vec<PaperAsked>,
}

/// One GDI sheet's size in points, and the paper it asks for where it asks for its own.
type PaperAsked = ((f32, f32), Option<crate::SheetPaper>);

/// What the job's settings are, from wherever each came.
pub(super) struct Plan {
    /// The one-based ranges, and where they came from.
    ranges: Chosen<Vec<(usize, usize)>>,
    /// Copies.
    copies: Chosen<u32>,
    /// Sides.
    duplex: Chosen<Duplex>,
    /// Paper; a dialog's paper this tree has no name for is reported by its number and left to the
    /// `DEVMODE`.
    paper: Chosen<PaperSize>,
    /// Collation: `--collate`, or the dialog's.
    collate: Chosen<bool>,
    /// Each page on paper of its own size: `--paper=auto` or `--tray auto`, else a silent job's
    /// Table 147 `/PickTrayByPDFSize` (ADR 4870).
    by_page: Chosen<bool>,
    /// The input bin.
    tray: Chosen<Tray>,
    /// The paper the queue states, which the sheets are where nothing names one.
    queue_paper: Option<PaperSize>,
    /// How the job's paper lies: the dialog's `DEVMODE`'s answer, else the queue's. A named paper
    /// is a portrait size, whoever named it, and no option turns it (ADR 9669).
    orientation: Option<Orientation>,
    /// The dialog's `DEVMODE`, for a chosen job.
    devmode: Option<Vec<u8>>,
    /// The resolution fallback regions are drawn at, and where it came from.
    dpi: (f32, &'static str),
    /// The queue.
    printer: Option<String>,
    /// The resolution a v3 queue's XPS-to-GDI conversion renders at, where the queue's driver is
    /// known not to take XPS (ADR 5055); `None` for an XPS queue, or one not read.
    v3_dpi: Option<f32>,
}

/// The queue, then the system's dialog opened on it (ADR 4541).
pub(super) fn choose(
    settings: &Settings,
    document: &Opened,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<Plan, Stop> {
    // Before the dialog opens, so that nobody chooses a printer for a job that cannot be one.
    not_contradictory(settings)?;
    let Some(destination) = destination(settings, system, record)? else {
        return Err(stop(
            Status::Usage,
            "a job whose package the caller takes has no printer to choose",
        ));
    };
    let tray = dialog_tray(settings, record, || system.input_bins(&destination.printer))?;
    ask_the_dialog(
        settings,
        &document.preferences,
        document.page_count,
        &destination,
        tray.as_ref(),
        system,
        record,
    )
}

/// The tray the dialog opens on (ADR 4974): the one `--tray` names, looked up in the queue the
/// dialog opens on as a silent job's is ([`offered_tray`]), so a name it does not offer stops the
/// job before the dialog opens rather than being dropped by a driver that did not know it.
///
/// The dialog's `DEVMODE` is the job's ticket (ADR 4541), so the tray goes into the `DEVMODE` the
/// dialog opens on, where the reader sees it under the dialog's own paper source and may change
/// it, and the bin the reader leaves there is the one printed.
fn dialog_tray(
    settings: &Settings,
    record: &mut Record,
    bins: impl FnOnce() -> Result<Vec<InputBin>, crate::Error>,
) -> Result<Option<Tray>, Stop> {
    let asked = chosen_from(asked_keyword(settings), None);
    Ok(offered_tray(settings, true, asked, record, bins)?.value)
}

/// The settings that contradict one another, each refused as a usage error before a page is read.
fn not_contradictory(settings: &Settings) -> Result<(), Stop> {
    if settings.paper.is_some() && (settings.paper_by_page || asks_auto(settings)) {
        return Err(stop(
            Status::Usage,
            "each page's paper from the page and one named paper contradict each other",
        ));
    }
    if settings.raster && settings.no_fallback {
        return Err(stop(Status::Usage, super::RASTER_REFUSES_NOTHING));
    }
    if settings.route == Route::Gdi && !settings.raster {
        return Err(stop(Status::Usage, super::GDI_IS_A_RASTER));
    }
    Ok(())
}

/// Selects the document pages to print from `plan`, falling back to every page when a document's
/// `/PrintPageRange` names none of its pages while keeping `Status::Usage` for caller ranges.
fn select_plan_pages(
    plan: &mut Plan,
    page_count: usize,
    record: &mut Record,
) -> Result<Vec<usize>, Stop> {
    let selected = selected_pages(plan.ranges.value.as_deref(), page_count);
    if !selected.is_empty() {
        return Ok(selected);
    }
    if plan.ranges.from == Source::Document && page_count > 0 {
        record.say(format!(
            "the document's /PrintPageRange names no page of its {page_count}, so every page is \
             printed"
        ));
        plan.ranges = Chosen {
            value: None,
            from: Source::Queue,
        };
        return Ok((0..page_count).collect());
    }
    Err(stop(
        Status::Usage,
        format!("no page of the document's {page_count} is in the range asked for"),
    ))
}

/// Everything before the package leaves this tree: the queue and what it states where the dialog
/// has not chosen, the pages, the package written and checked, and the job's one decision on its
/// losses — with the question it puts, where it puts one.
pub(super) fn prepare(
    settings: &Settings,
    document: Opened,
    plan: Option<Plan>,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<(Ready, Option<Question>), Stop> {
    let Opened {
        mut viewer,
        preferences,
        page_count,
    } = document;
    not_contradictory(settings)?;
    let mut plan = match plan {
        Some(plan) => plan,
        None => silent(settings, &preferences, system, record)?,
    };
    let selected = select_plan_pages(&mut plan, page_count, record)?;
    say_plan(&plan, (selected.len(), page_count), settings.raster, record);
    let mode = if plan.devmode.is_some() || settings.interactive {
        Mode::Dialog
    } else {
        Mode::Silent
    };
    if !settings.operations.is_empty() {
        restrict(&mut viewer, &settings.operations);
    }
    switch_layers(&mut viewer, &settings.layers);
    hide_annotations(&mut viewer, &settings.hidden);
    let Started {
        pages: page_count_started,
        asked,
        scaling_held,
    } = start(&mut viewer, plan.dpi.0, mode, record)?;
    if page_count_started != page_count {
        return Err(stop(
            Status::Refused,
            format!(
                "the print job counts {page_count_started} pages where the document counted \
                 {page_count}"
            ),
        ));
    }
    let sizes = selected
        .iter()
        .map(|&index| match viewer.query(Query::PrintSize(index)) {
            Answer::PrintSize(size) => Ok((size.width, size.height)),
            _ => Err(stop(
                Status::Refused,
                format!("page {} has no size to print at", index.saturating_add(1)),
            )),
        })
        .collect::<Result<Vec<_>, Stop>>()?;
    let (arranged, orientation) =
        arrangement(settings, &plan, &preferences, scaling_held, &sizes, record)?;
    let pages = drawn(
        &mut viewer,
        &selected,
        &sizes,
        &arranged.media,
        plan.dpi.0,
        system,
    )?;
    for page in &pages {
        for report in &page.reports {
            record.say(format!("page {}: {report}", page.page.saturating_add(1)));
            record.notes.push((page.page, report.clone()));
        }
    }
    let sheets = arranged.sheets;
    let by_page = plan.by_page.value == Some(true);
    let ticket = print_job::ticket::Ticket {
        copies: plan.copies.value,
        duplex: plan.duplex.value,
        // Each sheet asks for its own paper where the pages choose it.
        paper: match plan.paper.value {
            Some(PaperSize::Named(paper)) if !by_page => Some(paper),
            _ => None,
        },
        orientation,
        collate: plan.collate.value,
        tray: plan.tray.value.clone(),
    };
    let (package, written_losses, gdi) =
        by_route(&pages, &sheets, &ticket, &plan, settings, system, record)?;
    let mut losses = losses_of(&pages);
    losses.extend(written_losses);
    let question = decide(losses, &asked, settings.losses, mode, record)?;
    viewer
        .handle(Command::Print(Printing::Finish))
        .for_each(drop);
    Ok((
        Ready {
            package,
            ticket,
            devmode: plan.devmode,
            printer: plan.printer,
            gdi,
        },
        question,
    ))
}

/// The sheets the pages go onto (ADR 4869): the scale from `--scale`, else Table 147's
/// `/PrintScaling`, held where the document enforces it and the reader's level obeys; the paper
/// each page's own where the plan takes it from the page, else the paper named — by `--paper`, the
/// dialog, or the queue, lying as the plan's orientation has it — else none known; and `--n-up`'s
/// pages a sheet. With them, how the job's one paper lies, which its ticket states: the placement
/// is made on a sheet lying that way, so the device must be told the same (ADR 9669).
fn arrangement(
    settings: &Settings,
    plan: &Plan,
    preferences: &pdf_model::viewer_preferences::ViewerPreferences,
    scaling_held: bool,
    sizes: &[(f32, f32)],
    record: &mut Record,
) -> Result<(arrange::Arranged, Option<Orientation>), Stop> {
    let (scaling, held) = arrange::scaling(
        settings.scaling,
        preferences.print_scaling,
        preferences.enforce_print_scaling,
        scaling_held,
    );
    if let Some(held) = held {
        record.say(held);
    }
    let scale = scaling.value.unwrap_or_default();
    record.say(format!("pages a sheet: {}", settings.per_sheet.count()));
    let named = plan.paper.value.or(plan.queue_paper);
    let mut lies = None;
    let paper = if plan.by_page.value == Some(true) {
        SheetPaper::ByPage
    } else if let Some(PaperSize::Named(paper)) = named {
        let orientation = plan.orientation.unwrap_or_default();
        let (width, height) = orientation.laid(paper.points());
        record.say(format!(
            "sheets: {paper:?} in {}, {width} by {height} points ({})",
            orientation.word(),
            match (plan.orientation, &plan.devmode) {
                (None, _) => "no DEVMODE states an orientation",
                (Some(_), Some(_)) => "the dialog's orientation",
                (Some(_), None) => "the queue's orientation",
            }
        ));
        lies = Some(orientation);
        SheetPaper::One((width, height))
    } else {
        record.say(format!(
            "sheets: no paper this job knows the size of, so each page is a sheet of its own \
             size, at its own size, {}",
            match settings.route {
                Route::Xps => "and the printer places it",
                Route::Gdi => {
                    "from the paper's top left corner, and what passes the paper's edge is cut"
                }
            }
        ));
        SheetPaper::Unknown
    };
    let arranged = arrange::sheets(sizes, paper, scale, settings.per_sheet)
        .map_err(|arrange::Unplaceable(why)| stop(Status::Usage, why))?;
    let placed = arrange::placed_at(scale, &arranged, settings.per_sheet);
    record.say(match scaling.from {
        // Neither the reader nor the document chose: Table 147's `AppDefault`, this program's own.
        Source::Queue => {
            format!("scale: {placed} (this program's default, Table 147's AppDefault)")
        }
        from => setting("scale", Some(placed), from),
    });
    Ok((arranged, lies))
}

/// Each selected page interpreted against the cell it lands in (ADR 4902).
///
/// §12.5.6.22 places a `FixedPrint` watermark against "the dimensions of the target media", and
/// under n-up "as if the dimensions of the printed page were limited to a single portion of the
/// page" — so each page reaches the interpretation after its own media does, sent as
/// `Printing::Paper` where it differs from the page before's. The resolution is the job's times
/// the page's scale on the sheet: a page drawn at half size lands on the paper at the printer's
/// resolution from a quarter of the pixels, which is the raster its fallback regions are cut
/// from.
#[expect(
    clippy::vec_box,
    reason = "each page as `Answer::PrintPage` hands it over, boxed, which is how every later step \
              of the job takes the pages"
)]
fn drawn(
    viewer: &mut Viewer,
    selected: &[usize],
    sizes: &[(f32, f32)],
    media: &[arrange::PageMedia],
    dpi: f32,
    system: &mut dyn PrintSystem,
) -> Result<Vec<Box<PrintPage>>, Stop> {
    let mut current = start_sheet(dpi);
    let mut pages: Vec<Box<PrintPage>> = Vec::new();
    for ((&index, &(width, height)), placed) in selected.iter().zip(sizes).zip(media) {
        let sheet = Sheet {
            media: placed.media,
            scale: pixels_per_unit(dpi) * placed.page_scale,
            page_scale: placed.page_scale,
        };
        // A confined worker's budget of processor time grows by the page it is about to read.
        let megapixels = f64::from(width * sheet.scale) * f64::from(height * sheet.scale) / 1e6;
        system.page_begun(megapixels).map_err(|error| {
            stop(
                Status::Unsent,
                format!("page {} was not begun: {error}", index.saturating_add(1)),
            )
        })?;
        if sheet != current {
            let events: Vec<Event> = viewer
                .handle(Command::Print(Printing::Paper(sheet)))
                .collect();
            settle(viewer, events);
            current = sheet;
        }
        match viewer.query(Query::PrintPage(index)) {
            Answer::PrintPage(mut page) => {
                in_bands(&mut page, sheet.scale);
                pages.push(page);
            }
            _ => {
                return Err(stop(
                    Status::Refused,
                    format!("page {} did not print", index.saturating_add(1)),
                ));
            }
        }
    }
    Ok(pages)
}

/// A page whose whole raster is past [`viewer_core::MAX_PIXELS`] at this resolution, given the
/// target the core refused it, so that it prints (RFC 0017 section 3.8's bands, ADR 4999).
///
/// The core refuses the target because a host that draws the page draws it whole, and the budget
/// bounds that allocation. This job does not: the page is written as XPS markup, and only its
/// fallback regions are the oracle's pixels, each drawn in bands within the same budget
/// ([`print_job::xps::Options::band_pixels`]). So the budget still bounds every raster this job
/// draws, and the core's sentence that the page will not print is replaced by one that says how it
/// does. Any other refusal — a page that rounds to no pixels, or one past `MAX_EXTENT` a side, a
/// precision limit — stands.
fn in_bands(page: &mut PrintPage, scale: f32) {
    if page.target.is_some() {
        return;
    }
    let Err(refusal @ BackendError::TargetTooLarge { .. }) =
        TargetSpec::for_page(&page.list, scale, viewer_core::MAX_PIXELS)
    else {
        return;
    };
    let Ok(target) = TargetSpec::for_page(&page.list, scale, u64::MAX) else {
        return;
    };
    let number = page.page.saturating_add(1);
    let refused = PrintPage::will_not_print(number, &refusal);
    page.reports.retain(|report| *report != refused);
    page.reports.push(format!(
        "page {number} is {} by {} pixels at this resolution, past the {} one raster may hold, so \
         what of it is drawn as the oracle's raster is drawn in bands",
        target.width,
        target.height,
        viewer_core::MAX_PIXELS
    ));
    page.target = Some(target);
}

/// The sheet a job starts on: no media known yet, at the job's resolution.
fn start_sheet(dpi: f32) -> Sheet {
    Sheet {
        media: None,
        scale: pixels_per_unit(dpi),
        page_scale: 1.0,
    }
}

/// Pixels per default user space unit at `dpi`.
fn pixels_per_unit(dpi: f32) -> f32 {
    dpi / 72.0
}

/// The plan's report lines: the pages, each setting and where it came from, and the resolution.
fn say_plan(
    plan: &Plan,
    (selected, page_count): (usize, usize),
    raster: bool,
    record: &mut Record,
) {
    record.printer.clone_from(&plan.printer);
    record.dpi = Some(plan.dpi);
    record.pages = Some((selected, page_count));
    record.say(format!(
        "pages: {} of {page_count} ({})",
        selected,
        match plan.ranges.from {
            Source::Queue => "every page",
            from => from.word(),
        }
    ));
    for line in [
        setting("copies", worded(&plan.copies), plan.copies.from),
        setting("collate", worded(&plan.collate), plan.collate.from),
        setting("duplex", worded(&plan.duplex), plan.duplex.from),
        setting(
            "paper",
            plan.paper.value.map(|paper| paper.to_string()),
            plan.paper.from,
        ),
        setting(
            "paper by each page's size",
            worded(&plan.by_page),
            plan.by_page.from,
        ),
        setting(
            "tray",
            plan.tray.value.as_ref().map(tray_words),
            plan.tray.from,
        ),
    ] {
        record.say(line);
    }
    record.say(format!("resolution: {} dpi ({})", plan.dpi.0, plan.dpi.1));
    if raster {
        record.say(
            "raster: every page as the oracle's raster at that resolution, as the reader asked \
             (option)",
        );
    }
}

/// The reader's level per operation (RFC 0017 section 4.2's `--restrictions`), set on the window
/// before the print job starts, which is where the viewer asks Table 22's bits 3 and 12; a later
/// pair over an earlier one, as every window folds the list.
fn restrict(viewer: &mut Viewer, operations: &[(Operation, Level)]) {
    let policy = operations.iter().fold(
        RestrictionPolicy::default(),
        |policy, &(operation, level)| policy.with(operation, restriction_level(level)),
    );
    let events: Vec<Event> = viewer
        .handle(Command::Restrict(RestrictionScope::Window(policy)))
        .collect();
    settle(viewer, events);
}

/// The groups put into the states asked for, those that go off first: of a set of which one alone
/// may be on (Table 99's `/RBGroups`), one that comes on then finds the rest off as they were asked.
fn switch_layers(viewer: &mut Viewer, layers: &[LayerAsked]) {
    let off = layers.iter().filter(|layer| !layer.on);
    for layer in off.chain(layers.iter().filter(|layer| layer.on)) {
        let (number, generation) = layer.group;
        let events: Vec<Event> = viewer
            .handle(Command::SetGroup {
                group: ObjectId::new(number, generation),
                on: layer.on,
            })
            .collect();
        settle(viewer, events);
    }
}

/// What an action hid or showed in the window hidden or shown here, before the print begins: what the
/// print event then does to an annotation is done to the one the window had.
fn hide_annotations(viewer: &mut Viewer, asked: &[AnnotationAsked]) {
    for &AnnotationAsked { annotation, hidden } in asked {
        let (number, generation) = annotation;
        let events: Vec<Event> = viewer
            .handle(Command::Print(Printing::Hidden {
                annotation: ObjectId::new(number, generation),
                hidden,
            }))
            .collect();
        settle(viewer, events);
    }
}

/// The queue, named or the default, and what its `DEVMODE` states; `None` where the caller takes
/// the package, which sends nothing. For a chosen job it is where the dialog opens.
fn destination(
    settings: &Settings,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<Option<Destination>, Stop> {
    if settings.output == Output::Package {
        return Ok(None);
    }
    let printer = named_printer(settings, system)
        .map_err(|error| stop(Status::Unsent, format!("not spooled: {error}")))?;
    record.say(format!(
        "printer: {printer} ({})",
        if settings.printer.is_some() {
            "named"
        } else {
            "the default"
        }
    ));
    let queue = match system.queue_defaults(&printer) {
        Ok(queue) => {
            record.say(queue_line(
                "the queue's DEVMODE",
                queue.devmode,
                queue.xps_driver,
            ));
            Some(queue)
        }
        Err(error) => {
            record.say(format!("the queue's DEVMODE was not read: {error}"));
            None
        }
    };
    Ok(Some(Destination { printer, queue }))
}

/// The queue `--printer` names, else the default.
fn named_printer(
    settings: &Settings,
    system: &mut dyn PrintSystem,
) -> Result<String, crate::Error> {
    system.printers().and_then(|known| {
        let default = if settings.printer.is_none() {
            system.default_printer()?
        } else {
            None
        };
        crate::choose_printer(settings.printer.as_deref(), &known, default)
    })
}

/// The bins the job's queue offers, each option once (ADR 4973): `quorra_print_job_trays`' list.
pub(super) fn trays(
    settings: &Settings,
    system: &mut dyn PrintSystem,
) -> Result<Vec<InputBin>, Stop> {
    let bins = named_printer(settings, system)
        .and_then(|printer| system.input_bins(&printer))
        .map_err(|error| {
            stop(
                Status::Unsent,
                format!(
                    "the queue's trays, named in its PrintCapabilities, were not read: {error}"
                ),
            )
        })?;
    Ok(each_once(bins))
}

/// Each option once, in the order stated, at the first feature that offers it.
fn each_once(bins: Vec<InputBin>) -> Vec<InputBin> {
    let mut once: Vec<InputBin> = Vec::new();
    for bin in bins {
        if !once
            .iter()
            .any(|seen| seen.namespace == bin.namespace && seen.name == bin.name)
        {
            once.push(bin);
        }
    }
    once
}

/// Whether the reader asked for `--tray auto`.
fn asks_auto(settings: &Settings) -> bool {
    settings.tray.as_ref().is_some_and(TrayAsked::is_auto)
}

/// The reader's tray where it is one of the schema's five; a queue's own is looked up later
/// ([`offered_tray`]).
fn asked_keyword(settings: &Settings) -> Option<Tray> {
    match &settings.tray {
        Some(TrayAsked::Keyword(tray)) => Some(tray.clone()),
        Some(TrayAsked::Queue(_)) | None => None,
    }
}

/// A silent job's tray against the queue's `PrintCapabilities` (ADR 4949).
///
/// A name of the queue's own is looked up there — for a package the caller takes, in the queue
/// `--printer` names or the default, which is where the package is meant to go — and stated
/// under the feature that offers it; a name it does not offer stops the job naming every bin it
/// does, so a tray is never dropped by a driver that did not know it. One of the schema's five,
/// sent to a queue, is checked the same way where the queue's capabilities can be read, and stated
/// as the queue offers it. `auto` is not looked up: `AutoSelect` is what a printer does where no
/// bin is stated, so a queue that offers no bin by that name loses nothing by it.
///
/// `spooled` is whether the job goes to a queue; `bins` reads the bins of the queue it goes to, or
/// is meant for.
fn offered_tray(
    settings: &Settings,
    spooled: bool,
    tray: Chosen<Tray>,
    record: &mut Record,
    bins: impl FnOnce() -> Result<Vec<InputBin>, crate::Error>,
) -> Result<Chosen<Tray>, Stop> {
    let offered = |bin: &InputBin, record: &mut Record| {
        record.say(format!(
            "the printer offers the tray {bin} under {}",
            bin.feature.keyword()
        ));
        Chosen {
            value: Some(Tray::Offered(bin.clone())),
            from: Source::Option,
        }
    };
    match &settings.tray {
        None | Some(TrayAsked::Keyword(Tray::Auto)) => Ok(tray),
        Some(TrayAsked::Keyword(keyword)) => {
            if !spooled {
                return Ok(tray);
            }
            let word = keyword.keyword().unwrap_or_default();
            match bins() {
                Ok(bins) => match capabilities::keyword_bin(&bins, word) {
                    Some(bin) => Ok(offered(bin, record)),
                    None => Err(stop(
                        Status::Usage,
                        capabilities::NotChosen::NotOffered {
                            asked: format!("psk:{word}"),
                            offered: capabilities::offered(&bins),
                        }
                        .to_string(),
                    )),
                },
                Err(error) => {
                    record.say(format!(
                        "the queue's input bins were not read ({error}), so psk:{word} is stated \
                         without them"
                    ));
                    Ok(tray)
                }
            }
        }
        Some(TrayAsked::Queue(name)) => {
            let bins = bins().map_err(|error| {
                stop(
                    Status::Unsent,
                    format!(
                        "--tray {name:?} is a printer's own tray, named in its queue's \
                         PrintCapabilities, which were not read: {error}"
                    ),
                )
            })?;
            capabilities::choose(&bins, name)
                .map(|bin| offered(bin, record))
                .map_err(|refused| stop(Status::Usage, refused.to_string()))
        }
    }
}

/// The tray as the report words it: one of the five by its name, a queue's by its label, its
/// option and the feature that offers it.
fn tray_words(tray: &Tray) -> String {
    match tray {
        Tray::Offered(bin) => format!("{bin} under {}", bin.feature.keyword()),
        keyword => format!("{keyword:?}"),
    }
}

/// A `DEVMODE`'s report line.
fn queue_line(what: &str, devmode: Devmode, xps_driver: Option<bool>) -> String {
    let stated = devmode.settings();
    format!(
        "{what}: copies {:?}, collate {:?}, duplex {:?}, paper {:?}, orientation {:?}, resolution \
         {:?}; XPS driver {}",
        stated.copies,
        stated.collate,
        stated.duplex,
        stated.paper,
        stated.orientation,
        devmode.resolution(),
        match xps_driver {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        }
    )
}

/// The document open in a viewer of its own, with Table 147 and the page count; `password` is the
/// reader's, where one was given (ADR 4544).
pub(super) fn open(bytes: Vec<u8>, password: Option<&Secret>) -> Result<Opened, Stop> {
    let mut viewer = Viewer::new(800, 800, 1.0);
    // A copy for this document: a `Secret` is not `Clone`, and each open takes its own (ADR 4544).
    let password = password.map(|password| {
        let mut copy = Secret::new();
        copy.push_str(password.reveal());
        copy
    });
    let supplied = password.is_some();
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password,
            fragment: None,
        })
        .collect();
    if let Some(refused) = unopened(&events, supplied) {
        return Err(stop(Status::Unopened, refused));
    }
    settle(&mut viewer, events);
    let preferences = match viewer.query(Query::Preferences) {
        Answer::Preferences(preferences) => preferences,
        _ => pdf_model::viewer_preferences::ViewerPreferences::default(),
    };
    let Answer::Count(page_count) = viewer.query(Query::PageCount) else {
        return Err(stop(
            Status::Unopened,
            "the document opened with no page count",
        ));
    };
    Ok(Opened {
        viewer,
        preferences,
        page_count,
    })
}

/// What [`start`] found: the print job's page count, and each Table 22 restriction the viewer
/// asked about under `--choose`, which the job's one question puts after the dialog (ADR 4569).
struct Started {
    /// The pages the print job counts.
    pages: usize,
    /// One sentence per restriction asked, each held for the question.
    asked: Vec<String>,
    /// `Event::Printing`'s `scaling_held`: the reader's level obeys a `/PrintScaling` the document
    /// enforces (ADR 2840).
    scaling_held: bool,
}

/// The print job started at `dpi`, or the refusal of the document's restrictions.
///
/// For a job with a person to ask — chosen in the dialog, or set interactive — a question the viewer asks (`Event::Asking`, Table 22's bit 3 or bit 12 at
/// `ask`) is answered yes **for the interpretation only**: the pages have to be read for paper
/// before the job knows its losses, and the reader is owed one question naming the restriction and
/// every loss together (ADR 4569). Nothing leaves this tree until the job's question has been put
/// and had a yes; a no stops the job with nothing spooled. A silent job has nobody to ask,
/// so a question refuses it, as ADR 4337 point 5 has it.
fn start(viewer: &mut Viewer, dpi: f32, mode: Mode, record: &mut Record) -> Result<Started, Stop> {
    let mut events: Vec<Event> = viewer
        .handle(Command::Print(Printing::Start(start_sheet(dpi))))
        .collect();
    let mut asked = Vec::new();
    loop {
        match started(&events, mode, record) {
            Reading::Printing(pages, scaling_held) => {
                settle(viewer, events);
                return Ok(Started {
                    pages,
                    asked,
                    scaling_held,
                });
            }
            Reading::Asking(notes) => {
                asked.extend(notes);
                let answered: Vec<Event> = viewer
                    .handle(Command::Answer {
                        document: DOCUMENT,
                        proceed: true,
                    })
                    .collect();
                settle(viewer, events);
                events = answered;
            }
            Reading::Refused => {
                return Err(stop(
                    Status::Restricted,
                    "refused: the document's restrictions on printing, at the reader's level"
                        .to_owned(),
                ));
            }
        }
    }
}

/// What one batch of the viewer's events says about a print job.
enum Reading {
    /// It is printing, with this many pages, and whether its scaling is held to the document's.
    Printing(usize, bool),
    /// It waits on a question, whose sentences these are.
    Asking(Vec<String>),
    /// A restriction refused it, or asked where nobody can answer, or it did not start.
    Refused,
}

/// The print job's state in `events`, saying each restriction and each warned one.
fn started(events: &[Event], mode: Mode, record: &mut Record) -> Reading {
    let mut pages = None;
    for event in events {
        match event {
            Event::Printing {
                pages: count,
                scaling_held,
                ..
            } => pages = Some((*count, *scaling_held)),
            Event::Warned { notes, .. } => {
                for note in notes {
                    record.say(format!("restriction, printed at warn: {note}"));
                    record.restricted(note, Treatment::Warned);
                }
            }
            Event::Asking { notes, .. } if mode == Mode::Dialog => {
                for note in notes {
                    record.say(format!("restriction, asked after the dialog: {note}"));
                    record.restricted(note, Treatment::Asked);
                }
                return Reading::Asking(notes.clone());
            }
            Event::Refused { notes, .. } | Event::Asking { notes, .. } => {
                for note in notes {
                    record.say(format!("restriction: {note}"));
                    record.restricted(note, Treatment::Refused);
                }
                return Reading::Refused;
            }
            _ => {}
        }
    }
    pages.map_or(Reading::Refused, |(count, held)| {
        Reading::Printing(count, held)
    })
}

/// What Table 147 asks of a print dialog, as this program's types.
struct Requested {
    /// `/PrintPageRange`, one-based and inclusive.
    ranges: Option<Vec<(usize, usize)>>,
    /// `/NumCopies`, where at least one.
    copies: Option<u32>,
    /// `/Duplex`.
    duplex: Option<Duplex>,
}

/// Table 147's entries as this program's types.
fn table_147(preferences: &pdf_model::viewer_preferences::ViewerPreferences) -> Requested {
    let ranges = (!preferences.print_page_range.is_empty()).then(|| {
        preferences
            .print_page_range
            .iter()
            .filter_map(|&(first, last)| {
                Some((usize::try_from(first).ok()?, usize::try_from(last).ok()?))
            })
            .collect()
    });
    // Table 147's `/NumCopies` is an integer with no stated range; a count below one states no
    // copies to print.
    let copies = preferences
        .num_copies
        .and_then(|copies| u32::try_from(copies).ok())
        .filter(|copies| *copies > 0);
    let duplex = preferences.duplex.map(|duplex| match duplex {
        pdf_model::viewer_preferences::Duplex::Simplex => Duplex::Simplex,
        pdf_model::viewer_preferences::Duplex::FlipShortEdge => Duplex::FlipShortEdge,
        pdf_model::viewer_preferences::Duplex::FlipLongEdge => Duplex::FlipLongEdge,
    });
    Requested {
        ranges,
        copies,
        duplex,
    }
}

/// A silent job's queue and settings, its tray looked up in the queue's capabilities where the
/// reader named one ([`offered_tray`]).
fn silent(
    settings: &Settings,
    preferences: &pdf_model::viewer_preferences::ViewerPreferences,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<Plan, Stop> {
    let destination = destination(settings, system, record)?;
    let mut plan = silent_plan(settings, preferences, destination.as_ref(), record);
    let printer = destination.map(|destination| destination.printer);
    plan.tray = offered_tray(settings, printer.is_some(), plan.tray, record, || {
        printer
            .map_or_else(|| named_printer(settings, system), Ok)
            .and_then(|printer| system.input_bins(&printer))
    })?;
    Ok(plan)
}

/// A silent job's settings, RFC 0017 section 4.3's order: options, else Table 147, else the queue
/// — except `/NumCopies`, which a silent job does not take (ADR 4546).
fn silent_plan(
    settings: &Settings,
    preferences: &pdf_model::viewer_preferences::ViewerPreferences,
    destination: Option<&Destination>,
    record: &mut Record,
) -> Plan {
    let document = table_147(preferences);
    if let (None, Some(asked)) = (settings.copies, document.copies) {
        record.say(format!(
            "the document's /NumCopies asks for {asked}: a silent job prints a document's copy \
             count only where --copies states it, or under --choose, where the dialog offers it \
             (ADR 4546)"
        ));
    }
    let queue = destination.and_then(|destination| destination.queue.as_ref());
    // §12.2 Table 147's `/PickTrayByPDFSize` presets the dialogue's box; a silent job has no
    // dialogue, so the entry is its default where the reader named neither a paper nor a tray.
    let asked = settings.paper_by_page || asks_auto(settings);
    let named = settings.paper.is_some() || settings.tray.is_some();
    let by_page = chosen_from(
        asked.then_some(true),
        (!named && preferences.pick_tray_by_pdf_size == Some(true)).then_some(true),
    );
    let tray = chosen_from(
        asked_keyword(settings),
        (by_page.value == Some(true)).then_some(Tray::Auto),
    );
    Plan {
        ranges: chosen_from(settings.pages.clone(), document.ranges),
        copies: chosen_from(settings.copies, None),
        duplex: chosen_from(settings.duplex, document.duplex),
        paper: chosen_from(settings.paper.map(PaperSize::Named), None),
        collate: chosen_from(settings.collate, None),
        by_page,
        tray,
        queue_paper: queue.and_then(|queue| queue.devmode.settings().paper),
        orientation: queue.and_then(|queue| queue.devmode.settings().orientation),
        devmode: None,
        dpi: resolution(
            settings.dpi,
            queue.map(|queue| (queue.devmode, queue.resolutions.as_slice())),
        ),
        printer: destination.map(|destination| destination.printer.clone()),
        v3_dpi: queue.and_then(v3_dpi),
    }
}

/// The tray the dialog opens on, said.
fn say_offered_tray(tray: Option<&Tray>, record: &mut Record) {
    if let Some(tray) = tray {
        record.say(format!(
            "the dialog is offered the tray {} ({}), in the DEVMODE its driver converts from a \
             ticket stating it",
            tray_words(tray),
            Source::Option.word()
        ));
    }
}

/// Under `--choose`: the dialog opened on the destination, offered the job's settings — options,
/// else Table 147, `/NumCopies` included, since this is the dialog §12.2 names — and its answer
/// taken whole (ADR 4541). A cancelled dialog is RFC 0017 section 4.2's status 8.
fn ask_the_dialog(
    settings: &Settings,
    preferences: &pdf_model::viewer_preferences::ViewerPreferences,
    page_count: usize,
    destination: &Destination,
    tray: Option<&Tray>,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<Plan, Stop> {
    let document = table_147(preferences);
    let ranges = chosen_from(settings.pages.clone(), document.ranges);
    let copies = chosen_from(settings.copies, document.copies);
    let duplex = chosen_from(settings.duplex, document.duplex);
    let paper = chosen_from(settings.paper, None);
    for (name, offered) in [
        ("copies", copies.value.map(|copies| copies.to_string())),
        ("duplex", duplex.value.map(|duplex| format!("{duplex:?}"))),
        ("paper", paper.value.map(|paper| format!("{paper:?}"))),
        (
            "pages",
            ranges.value.as_ref().map(|ranges| format!("{ranges:?}")),
        ),
    ] {
        if let Some(offered) = offered {
            let from = match name {
                "copies" => copies.from,
                "duplex" => duplex.from,
                "paper" => paper.from,
                _ => ranges.from,
            };
            record.say(format!(
                "the dialog is offered {name} {offered} ({})",
                from.word()
            ));
        }
    }
    say_offered_tray(tray, record);
    let pages = u32::try_from(page_count).unwrap_or(u32::MAX);
    let request = crate::dialog::Request {
        printer: destination.printer.clone(),
        seed: Seed {
            copies: copies.value,
            collate: settings.collate,
            duplex: duplex.value,
            paper: paper.value,
        },
        tray_ticket: tray.map(crate::dialog::tray_ticket),
        pages,
        ranges: offered_ranges(ranges.value.as_deref(), pages),
    };
    let choice = match system.choose(&request) {
        Ok(DialogAnswer::Print(choice)) => choice,
        Ok(DialogAnswer::Cancelled) => {
            return Err(stop(
                Status::Cancelled,
                "the print dialog was cancelled, and nothing was printed".to_owned(),
            ));
        }
        Err(error) => {
            return Err(stop(
                Status::Unsent,
                format!("the print dialog did not open: {error}"),
            ));
        }
    };
    record.say(format!("printer: {} (the dialog)", choice.printer));
    let v3 = chosen_v3_dpi(destination, &choice, system, record);
    record.say(queue_line("the dialog's DEVMODE", choice.fields, None));
    let stated = choice.fields.settings();
    Ok(Plan {
        ranges: match chosen_ranges(choice.ranges.as_deref()) {
            Some(picked) => answered(Some(picked)),
            // All: every page, which is the dialog's answer too.
            None => Chosen {
                value: None,
                from: Source::Dialog,
            },
        },
        copies: answered(stated.copies),
        duplex: answered(stated.duplex),
        paper: answered(stated.paper),
        collate: answered(stated.collate),
        // The dialog has no box `/PickTrayByPDFSize` presets, so only the reader's own option
        // takes each page's paper from the page; the dialog's paper is otherwise the person's.
        by_page: chosen_from(
            (settings.paper_by_page || asks_auto(settings)).then_some(true),
            None,
        ),
        // The dialog's `DEVMODE` states the bin the reader left in it, `--tray`'s included, so the
        // package's own ticket states none that could contradict it (ADR 4974).
        tray: Chosen {
            value: None,
            from: Source::Dialog,
        },
        queue_paper: stated.paper,
        orientation: stated.orientation,
        dpi: resolution(
            settings.dpi,
            Some((choice.fields, choice.resolutions.as_slice())),
        ),
        printer: Some(choice.printer),
        devmode: Some(choice.devmode),
        v3_dpi: v3,
    })
}

/// Whether the queue chosen in the dialog is a v3 GDI driver, and the resolution it renders at:
/// the dialog's own `DEVMODE` resolution when valid, else the queue's default, else `DPI`.
fn chosen_v3_dpi(
    destination: &Destination,
    choice: &crate::dialog::Choice,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Option<f32> {
    let chosen_queue = if destination.printer == choice.printer {
        destination.queue.clone()
    } else {
        match system.queue_defaults(&choice.printer) {
            Ok(queue) => {
                record.say(queue_line(
                    "the chosen queue's DEVMODE",
                    queue.devmode,
                    queue.xps_driver,
                ));
                Some(queue)
            }
            Err(error) => {
                record.say(format!("the chosen queue's DEVMODE was not read: {error}"));
                None
            }
        }
    };
    chosen_queue
        .as_ref()
        .filter(|queue| queue.xps_driver == Some(false))
        .map(|queue| {
            choice
                .fields
                .resolution()
                .and_then(|(x, y)| u16::try_from(x.max(y)).ok())
                .map(f32::from)
                .or_else(|| v3_dpi(queue))
                .unwrap_or(DPI)
        })
}

/// Where `queue`'s driver is known not to take XPS — a v3 GDI driver, whose queue converts the
/// package with XGC — the resolution it renders at: its `DEVMODE`'s, the larger of the two, else
/// RFC 0017 section 2.3's 300 (ADR 5055).
fn v3_dpi(queue: &crate::QueueDefaults) -> Option<f32> {
    (queue.xps_driver == Some(false)).then(|| {
        queue
            .devmode
            .resolution()
            .and_then(|(x, y)| u16::try_from(x.max(y)).ok())
            .map_or(DPI, f32::from)
    })
}

/// The resolution fallback regions are drawn at (ADR 4545): `--dpi`, else the printer's own, else
/// RFC 0017 section 2.3's column.
fn resolution(
    option: Option<f32>,
    printer: Option<(Devmode, &[(i32, i32)])>,
) -> (f32, &'static str) {
    if let Some(dpi) = option {
        return (dpi, "option");
    }
    match printer.and_then(|(devmode, listed)| fallback_dpi(devmode.resolution(), listed)) {
        Some(dpi) => (dpi, "the printer's, held to 150-600"),
        None => (DPI, "the printer states none; RFC 0017 section 2.3's 300"),
    }
}

/// The package written, each fallback said, and the losses check 3's text half finds in it.
fn package(
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    ticket: &print_job::ticket::Ticket,
    settings: &Settings,
    record: &mut Record,
) -> Result<(Vec<u8>, Vec<Loss>), Stop> {
    let to_write: Vec<print_job::xps::PageToWrite<'_>> = pages
        .iter()
        .map(|page| {
            Some(print_job::xps::PageToWrite {
                list: &page.list,
                target: page.target?,
                glyphs: &page.glyphs,
                tiled_fills: &page.tiled_fills,
                images: &page.images,
                colours: &page.colours,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| {
            stop(
                Status::Refused,
                "a page is past the size a page may be drawn at this resolution".to_owned(),
            )
        })?;
    let written = print_job::xps::write_sheets(
        &to_write,
        sheets,
        ticket,
        &print_job::xps::Options {
            jpeg_passthrough: settings.jpeg_passthrough,
            native_colour: settings.native_colour,
            context_colour_in_runs: settings.context_colour_in_runs,
            tiled_brush_in_runs: settings.tiled_brush_in_runs,
            tiled_paths_as_brushes: settings.tiled_paths_as_brushes,
            raster: settings.raster,
            band_pixels: NonZeroU64::new(viewer_core::MAX_PIXELS),
        },
    )
    .map_err(|error| {
        stop(
            Status::Refused,
            format!("the package was not written: {error}"),
        )
    })?;
    for line in fallback_lines(&written.fallbacks) {
        record.say(line);
    }
    if settings.native_colour {
        // ADR 4618 point 5: a job that took native colour says so, and counts each colour left in
        // sRGB by why — the interpretation's reasons, then the writer's.
        let left = pages
            .iter()
            .fold(pdf_render::ColoursInSrgb::default(), |sum, page| {
                let page = page.colours_in_srgb;
                pdf_render::ColoursInSrgb {
                    transparency: sum.transparency.saturating_add(page.transparency),
                    transfer: sum.transfer.saturating_add(page.transfer),
                    overprint: sum.overprint.saturating_add(page.overprint),
                    intent: sum.intent.saturating_add(page.intent),
                    blending_space: sum.blending_space.saturating_add(page.blending_space),
                    profile: sum.profile.saturating_add(page.profile),
                }
            });
        record.say(format!(
            "native colour: {} colours under the document's own profiles ({} profile parts); \
             in sRGB by the interpretation {left:?}, by the writer {:?}",
            written.colours.native, written.colours.profiles, written.colours.as_srgb
        ));
    }
    record.fallbacks.clone_from(&written.fallbacks);
    if settings.no_fallback && !written.fallbacks.is_empty() {
        for line in fallback_lines(&written.fallbacks) {
            record.say(format!("refused: {line}"));
        }
        return Err(stop(
            Status::Refused,
            format!(
                "--no-fallback: {} regions would print as the oracle's raster, each named above, \
                 so nothing was sent",
                written.fallbacks.len()
            ),
        ));
    }
    let lost = if settings.raster {
        // Check 3's text half reads the package's glyph runs, and a page sent as the oracle's
        // raster has none: its text is the oracle's own drawing of it (ADR 4975).
        record.say(
            "check 3's text half: not read, as every page is the oracle's raster and holds no \
             glyph run",
        );
        Vec::new()
    } else {
        text_half(&written, pages, record)?
    };
    record.say(format!(
        "package: {} bytes, {} pages on {} sheets, {} fallback regions",
        written.package.len(),
        pages.len(),
        sheets.len(),
        written.fallbacks.len()
    ));
    record.package_bytes = Some(written.package.len());
    within_budget(&written, settings.max_spool(), record)?;
    Ok((written.package, lost))
}

/// The losses check 3's text half finds in the package, and the fields it could not read said.
fn text_half(
    written: &print_job::xps::Written,
    pages: &[Box<PrintPage>],
    record: &mut Record,
) -> Result<Vec<Loss>, Stop> {
    let (lost, drawn) =
        text_lost(&written.package, pages, &written.fallbacks).map_err(|error| {
            stop(
                Status::Refused,
                format!("the package written does not read back: {error}"),
            )
        })?;
    if drawn > 0 {
        record.say(format!(
            "check 3's text half: {drawn} fields not read, as each stands in a region that is \
             the oracle's raster and holds no glyph run"
        ));
    }
    Ok(lost)
}

/// The transport's bytes by the route asked (ADR 5053): the XPS package, held on a v3 queue to what
/// XGC is predicted to make of it, or the GDI band stream; with what check 3's text half found lost.
#[expect(
    clippy::type_complexity,
    reason = "the three things the route's step hands back, each named where it is taken apart"
)]
fn by_route(
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    ticket: &print_job::ticket::Ticket,
    plan: &Plan,
    settings: &Settings,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<(Vec<u8>, Vec<Loss>, Option<GdiReady>), Stop> {
    match settings.route {
        Route::Xps => {
            let (package, lost) = package(pages, sheets, ticket, settings, record)?;
            if let Some(dpi) = plan.v3_dpi {
                flattened_within_budget(
                    &package, dpi, pages, sheets, plan, settings, system, record,
                )?;
            }
            Ok((package, lost, None))
        }
        Route::Gdi => {
            let papers: Vec<PaperAsked> = sheets
                .iter()
                .map(|sheet| (sheet.size, sheet.media.map(sheet_paper)))
                .collect();
            let cut = cut_sheets(pages, sheets, &papers, ticket, plan, system)?;
            let (stream, png) = gdi_bands(pages, sheets, plan, settings, system, record)?;
            Ok((
                stream,
                cut,
                Some(GdiReady {
                    png,
                    sheets: papers,
                }),
            ))
        }
    }
}

/// RFC 0017 section 3.8's budget on a v3 queue (ADR 5055): the package as written plus every bitmap
/// XGC is expected to flatten from it, uncompressed at the queue's resolution, said on every such
/// job by construct; past `--max-spool` the job is not started, and the stop names the area to
/// blame and the size of the alternative, `--raster --route gdi`.
#[expect(
    clippy::too_many_arguments,
    reason = "the package, its resolution, the pages and sheets it came from, and the job's plan, \
              settings, print system and record: a struct of them would be built for this call alone"
)]
fn flattened_within_budget(
    package: &[u8],
    dpi: f32,
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    plan: &Plan,
    settings: &Settings,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<(), Stop> {
    let budget = settings.max_spool().get();
    let Some(predicted) = v3_past_budget(package, dpi, budget, record)? else {
        return Ok(());
    };
    let alternative = raster_alternative(pages, sheets, plan, settings, system);
    record.say(format!("refused: {alternative}"));
    Err(stop(
        Status::SpoolTooLarge,
        format!(
            "the spool XGC is predicted to make, {predicted} bytes, passes --max-spool's {budget}, \
             so nothing was sent"
        ),
    ))
}

/// The prediction for `package` on a v3 queue rendering at `dpi`, said, and the construct to blame
/// said where the package and the bitmaps together pass `budget`: `Some` predicted spool where they
/// do.
fn v3_past_budget(
    package: &[u8],
    dpi: f32,
    budget: u64,
    record: &mut Record,
) -> Result<Option<u64>, Stop> {
    let read = print_job::xps::read_pages(package, &print_job::xps::Limits::default()).map_err(
        |error| {
            stop(
                Status::Refused,
                format!("the package written does not read back: {error}"),
            )
        },
    )?;
    let prediction = print_job::xgc::predict_pages(&read, dpi);
    let size = u64::try_from(package.len()).unwrap_or(u64::MAX);
    let predicted = size.saturating_add(prediction.bytes);
    let parts: Vec<String> = prediction
        .by_construct()
        .iter()
        .map(|(construct, pixels, bytes)| {
            format!("{} {pixels} px, {bytes} bytes", construct.words())
        })
        .collect();
    record.say(format!(
        "v3 queue: its driver does not take XPS, so the spooler converts the package with XGC at \
         {dpi} dpi; it may flatten into uncompressed bitmaps {}, a predicted spool of {predicted} \
         bytes (a prediction from RFC 0017 section 3.5's v3 column, not a count)",
        if parts.is_empty() {
            "nothing".to_owned()
        } else {
            parts.join("; ")
        }
    ));
    if predicted <= budget {
        return Ok(None);
    }
    if let Some(largest) = prediction.largest() {
        record.say(format!(
            "refused: the largest is {} on sheet {} at {:?} points, {} bytes",
            largest.construct.words(),
            largest.sheet.saturating_add(1),
            largest.rect,
            largest.bytes
        ));
    }
    Ok(Some(predicted))
}

/// The size `--raster --route gdi` would send in this job's place, drawn and counted under the same
/// budget, in the report's words.
fn raster_alternative(
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    plan: &Plan,
    settings: &Settings,
    system: &mut dyn PrintSystem,
) -> String {
    let (encoding, how) = encoding_for(plan.printer.as_deref(), system);
    let lists: Vec<&pdf_render::DisplayList> = pages.iter().map(|page| &*page.list).collect();
    match print_job::gdi::write(
        &lists,
        sheets,
        &print_job::gdi::Options {
            dpi: plan.dpi.0,
            encoding,
            band_pixels: NonZeroU64::new(viewer_core::MAX_PIXELS),
            budget: settings.max_spool(),
        },
    ) {
        Ok(written) => format!(
            "--raster --route gdi sends {} bytes at {} dpi ({how}), within the budget",
            written.spool, plan.dpi.0
        ),
        Err(error) => format!("--raster --route gdi does not fit either ({how}): {error}"),
    }
}

/// Whether a GDI job's strips go as PNG: where a queue is named, its driver is asked with a strip
/// of the kind every strip is; with none, or where it cannot be asked, uncompressed, the budget's
/// worst case. Answers the encoding and the report's words for why.
fn encoding_for(
    printer: Option<&str>,
    system: &mut dyn PrintSystem,
) -> (print_job::gdi::Encoding, String) {
    let Some(printer) = printer else {
        return (
            print_job::gdi::Encoding::Uncompressed,
            "no queue to ask CHECKPNGFORMAT, so uncompressed".to_owned(),
        );
    };
    let sample = match print_job::gdi::png_sample() {
        Ok(sample) => sample,
        Err(error) => {
            return (
                print_job::gdi::Encoding::Uncompressed,
                format!("no PNG to ask CHECKPNGFORMAT with ({error}), so uncompressed"),
            );
        }
    };
    match system.takes_png(printer, &sample) {
        Ok(true) => (
            print_job::gdi::Encoding::Png,
            "the driver answers CHECKPNGFORMAT, so PNG".to_owned(),
        ),
        Ok(false) => (
            print_job::gdi::Encoding::Uncompressed,
            "the driver does not answer CHECKPNGFORMAT, so uncompressed".to_owned(),
        ),
        Err(error) => (
            print_job::gdi::Encoding::Uncompressed,
            format!("CHECKPNGFORMAT was not asked ({error}), so uncompressed"),
        ),
    }
}

/// Each sheet of a GDI job that does not lie on the paper its queue's driver answers it with, as a
/// loss (ADR 9671): GDI cuts at the device's edge and says nothing, so the paper is read before the
/// job's one decision, by the same calls the job makes, and the reader's level decides a cut as it
/// decides any other lost mark. A package the caller takes has no device to ask.
fn cut_sheets(
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    papers: &[PaperAsked],
    ticket: &print_job::ticket::Ticket,
    plan: &Plan,
    system: &mut dyn PrintSystem,
) -> Result<Vec<Loss>, Stop> {
    let Some(printer) = &plan.printer else {
        return Ok(Vec::new());
    };
    // Each paper once: a driver is asked as often as the job has papers, not sheets.
    let asked: Vec<Option<crate::SheetPaper>> = papers
        .iter()
        .map(|&(_, paper)| paper)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let markup = ticket.markup();
    let ticket = plan
        .devmode
        .as_deref()
        .map_or(JobTicket::Markup(&markup), JobTicket::Devmode);
    let answered = system
        .device_papers(printer, ticket, &asked)
        .map_err(|error| {
            stop(
                Status::Unsent,
                format!("not spooled: the paper the printer prints on was not read: {error}"),
            )
        })?;
    if answered.len() != asked.len() {
        return Err(stop(
            Status::Unsent,
            format!(
                "not spooled: the printer answered {} papers of the {} asked",
                answered.len(),
                asked.len()
            ),
        ));
    }
    let on: BTreeMap<_, _> = asked.into_iter().zip(answered).collect();
    Ok(sheets
        .iter()
        .zip(papers)
        .enumerate()
        .filter_map(|(number, (sheet, (size, paper)))| {
            let device = on.get(paper).filter(|device| !device.holds(*size))?;
            let page = sheet
                .cells
                .first()
                .and_then(|cell| pages.get(cell.page))
                .map_or(0, |page| page.page);
            Some(Loss {
                page,
                sentence: format!(
                    "sheet {}, from page {}: it is {} by {} points and {}, so what lies past the \
                     paper's edge is cut",
                    number.saturating_add(1),
                    page.saturating_add(1),
                    size.0,
                    size.1,
                    device.points().map_or_else(
                        || "the printer states no paper for it".to_owned(),
                        |(width, height)| {
                            format!("the printer's paper for it {width:.1} by {height:.1}")
                        }
                    )
                ),
            })
        })
        .collect())
}

/// `--raster --route gdi` (RFC 0017 section 3.8, ADRs 5053 and 5054): every sheet the oracle's
/// raster in strips, PNG where the queue's driver takes it, counted against `--max-spool` before
/// anything is sent; a stream past it is the stop, with the figure counted and what would fit.
/// Answers the stream, and whether its strips are PNG.
fn gdi_bands(
    pages: &[Box<PrintPage>],
    sheets: &[print_job::xps::SheetToWrite],
    plan: &Plan,
    settings: &Settings,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<(Vec<u8>, bool), Stop> {
    let (encoding, how) = encoding_for(plan.printer.as_deref(), system);
    record.say(format!("route: gdi, {how}"));
    let lists: Vec<&pdf_render::DisplayList> = pages.iter().map(|page| &*page.list).collect();
    let budget = settings.max_spool();
    let written = print_job::gdi::write(
        &lists,
        sheets,
        &print_job::gdi::Options {
            dpi: plan.dpi.0,
            encoding,
            band_pixels: NonZeroU64::new(viewer_core::MAX_PIXELS),
            budget,
        },
    )
    .map_err(|error| match error {
        print_job::gdi::GdiError::PastTheBudget { .. } => {
            record.say(format!("refused: {error}"));
            stop(
                Status::SpoolTooLarge,
                format!(
                    "the GDI spool passes --max-spool, so nothing was sent; {}",
                    if encoding == print_job::gdi::Encoding::Png {
                        "a lower --dpi or a larger --max-spool sends it"
                    } else {
                        "a lower --dpi, a larger --max-spool, or --raster on the XPS route, whose \
                         bands are PNG, sends it"
                    }
                ),
            )
        }
        other => stop(
            Status::Refused,
            format!("the bands were not written: {other}"),
        ),
    })?;
    record.say(format!(
        "bands: {} strips of up to {} rows in {} drawn bands, {} white strips left out, {} grey \
         at 8 bits; spool {} bytes of --max-spool's {}",
        written.strips,
        print_job::gdi::STRIP_ROWS,
        written.bands,
        written.white,
        written.grey,
        written.spool,
        budget.get()
    ));
    record.package_bytes = Some(written.stream.len());
    Ok((written.stream, encoding == print_job::gdi::Encoding::Png))
}

/// A sheet's own paper as its `DEVMODE` states it: a named paper's `DMPAPER_` number, else its
/// size in tenths of a millimetre (ADR 4870), and how it lies.
fn sheet_paper(media: print_job::ticket::SheetMedia) -> crate::SheetPaper {
    crate::SheetPaper {
        size: match media.size {
            print_job::ticket::MediaSize::Named(paper) => {
                crate::SheetSize::Number(crate::devmode::paper_number(paper))
            }
            print_job::ticket::MediaSize::Custom { width, height } => {
                let tenths = |microns: u32| i16::try_from(microns / 100).unwrap_or(i16::MAX);
                crate::SheetSize::Tenths {
                    width: tenths(width),
                    length: tenths(height),
                }
            }
        },
        orientation: media.orientation,
    }
}

/// Each fallback region as the report's line: its page, whether it is the whole page, its
/// rectangle in points, its pixels and bytes, and the row of RFC 0017 section 3.5 that forced it.
fn fallback_lines(fallbacks: &[print_job::xps::Fallback]) -> impl Iterator<Item = String> + '_ {
    fallbacks.iter().map(|fallback| {
        format!(
            "fallback: page {}, {} at {:?}, {} px{}, {} bytes, {}",
            fallback.page.saturating_add(1),
            if fallback.whole_page {
                "the page"
            } else {
                "a region"
            },
            fallback.rect,
            fallback.pixels,
            if fallback.bands > 1 {
                format!(" in {} bands", fallback.bands)
            } else {
                String::new()
            },
            fallback.bytes,
            fallback.construct.row(),
        )
    })
}

/// RFC 0017 section 3.8's budget (ADR 4709): a package past `budget` is not started, and the stop
/// says its figure, the budget, and the share of it the fallback regions carry — the one part of
/// the package a lower `--dpi` shrinks.
fn within_budget(
    written: &print_job::xps::Written,
    budget: NonZeroU64,
    record: &mut Record,
) -> Result<(), Stop> {
    let size = u64::try_from(written.package.len()).unwrap_or(u64::MAX);
    if size <= budget.get() {
        return Ok(());
    }
    let in_fallbacks = written.fallbacks.iter().fold(0_u64, |sum, fallback| {
        sum.saturating_add(u64::try_from(fallback.bytes).unwrap_or(u64::MAX))
    });
    record.say(format!(
        "refused: the package is {size} bytes, past --max-spool's {} bytes; its fallback regions \
         carry {in_fallbacks} bytes of it",
        budget.get()
    ));
    Err(stop(
        Status::SpoolTooLarge,
        format!(
            "the spool passes --max-spool, so nothing was sent; a larger --max-spool sends it{}",
            if in_fallbacks > 0 {
                ", and a lower --dpi draws its fallback regions smaller"
            } else {
                ""
            }
        ),
    ))
}

/// ADR 4512's one decision for the job at the losses' `level` (ADR 7045): printed, or the question
/// it puts, or the stop. A silent job never asks; one with a person to ask turns an `ask` — or no
/// level stated — into one question, every loss in it (ADR 4542), and every Table 22 restriction
/// [`start`] held for it (ADR 4569).
fn decide(
    losses: Vec<Loss>,
    asked: &[String],
    level: Option<Level>,
    mode: Mode,
    record: &mut Record,
) -> Result<Option<Question>, Stop> {
    record.losses.extend(losses.iter().cloned());
    match with_restrictions(print_job::job::decide(losses, level, mode), asked) {
        Decision::Print { said, warned } => {
            for loss in &said {
                record.say(format!("printed with a loss: {}", loss.sentence));
            }
            if warned && !said.is_empty() {
                record.status = Status::Warned;
            }
            Ok(None)
        }
        Decision::Ask(losses) => Ok(Some(Question {
            restrictions: asked.to_vec(),
            losses,
        })),
        Decision::Refuse(losses) => {
            let status = if level == Some(Level::On) {
                Status::Restricted
            } else {
                Status::Refused
            };
            Err(refuse(
                &losses,
                record,
                status,
                "a silent job refuses a page that would print without a mark; \
                 --restrictions=losses:warn prints it and says each, and --choose asks",
            ))
        }
    }
}

/// The question's answer said: a yes prints past everything it named (status 1); a no — or a
/// question the system could not put, `Err` with why — spools nothing.
pub(super) fn conclude(
    question: &Question,
    answer: Result<bool, String>,
    record: &mut Record,
) -> Result<(), Stop> {
    // A no to a question that named a restriction is the restriction's refusal, status 4; one
    // that named only losses is theirs, status 5.
    let refused = if question.restrictions.is_empty() {
        Status::Refused
    } else {
        Status::Restricted
    };
    match answer {
        Ok(true) => {
            for note in &question.restrictions {
                record.say(format!(
                    "printed past a restriction, as the reader answered: {note}"
                ));
            }
            for loss in &question.losses {
                record.say(format!(
                    "printed with a loss, as the reader answered: {}",
                    loss.sentence
                ));
            }
            record.status = Status::Warned;
            Ok(())
        }
        Ok(false) => Err(refuse(
            &question.losses,
            record,
            refused,
            "the reader answered no",
        )),
        Err(error) => Err(refuse(
            &question.losses,
            record,
            refused,
            &format!("the question could not be put: {error}"),
        )),
    }
}

/// The losses' decision with the restrictions [`start`] held for the question: a restriction the
/// viewer asked about is asked about whatever the losses decided, so a job that would have printed
/// asks, and one that would have asked asks about both. The losses' refusal stands; it is
/// reachable only at `on`, where the viewer refuses rather than asks (ADR 4569).
fn with_restrictions(decision: Decision, asked: &[String]) -> Decision {
    match decision {
        Decision::Print { said, .. } if !asked.is_empty() => Decision::Ask(said),
        decided => decided,
    }
}

/// Each loss said as refused, and the stop with `status` and `why`.
fn refuse(losses: &[Loss], record: &mut Record, status: Status, why: &str) -> Stop {
    for loss in losses {
        record.say(format!("refused: {}", loss.sentence));
    }
    stop(status, why)
}

/// The package to the queue as the job `name`, and, under a wait, followed there until it ends.
pub(super) fn deliver(
    name: &str,
    settings: &Settings,
    ready: &Ready,
    system: &mut dyn PrintSystem,
    record: &mut Record,
) -> Result<Spooled, Stop> {
    let Some(printer) = &ready.printer else {
        return Err(stop(Status::Unsent, "not spooled: no printer"));
    };
    let markup = ready.ticket.markup();
    let ticket = match &ready.devmode {
        Some(devmode) => JobTicket::Devmode(devmode),
        None => JobTicket::Markup(&markup),
    };
    if let Some(ceiling) = settings.wait {
        record.say(format!(
            "waiting up to {} s for the job to leave the queue",
            ceiling.as_secs()
        ));
    }
    let spooled = match &ready.gdi {
        None => system.spool(&crate::Job {
            printer,
            name,
            ticket,
            package: &ready.package,
            wait: settings.wait,
        }),
        Some(gdi) => system.spool_bands(&BandJob {
            printer,
            name,
            ticket,
            stream: &ready.package,
            sheets: &gdi.sheets,
            png: gdi.png,
            wait: settings.wait,
        }),
    }
    .map_err(|error| not_spooled(&error))?;
    record.say(spooled.sentence(printer));
    if let Some(stop) = spooled.stop() {
        return Err(stop);
    }
    if let Some(printed) = spooled.printed() {
        record.say(printed);
    }
    Ok(spooled)
}

impl Spooled {
    /// The report's line for a job the queue `printer` took: said by the job that sent it, and by a
    /// broker whose worker did not live to say it.
    pub(crate) fn sentence(&self, printer: &str) -> String {
        format!(
            "spooled: {} pages as {:?} to {printer}{}",
            self.pages,
            self.target,
            self.job
                .map_or_else(String::new, |job| format!(", job {job}"))
        )
    }

    /// The report's line for a followed job that printed, after [`Self::sentence`].
    pub(crate) fn printed(&self) -> Option<String> {
        match &self.waited {
            Some(Ended::Printed(how)) => Some(format!("printed: {how}")),
            None | Some(Ended::Failed(_) | Ended::StillQueued(_)) => None,
        }
    }

    /// The stop a followed job's end is, where it did not print within the wait.
    pub(crate) fn stop(&self) -> Option<Stop> {
        match &self.waited {
            None | Some(Ended::Printed(_)) => None,
            Some(Ended::Failed(how)) => Some(stop(Status::Unsent, format!("not printed: {how}"))),
            Some(Ended::StillQueued(how)) => {
                Some(stop(Status::StillQueued, format!("not yet printed: {how}")))
            }
        }
    }
}

/// One setting's report line, its value already worded.
fn setting(name: &str, value: Option<String>, from: Source) -> String {
    match value {
        Some(value) => format!("{name}: {value} ({})", from.word()),
        None => format!("{name}: {}", from.word()),
    }
}

/// A chosen setting's value worded by its `Debug` form, which is what each of these types prints.
fn worded<T: std::fmt::Debug>(chosen: &Chosen<T>) -> Option<String> {
    chosen.value.as_ref().map(|value| format!("{value:?}"))
}

/// The zero-based pages `ranges` (one-based, inclusive) select of `count`, in order and once
/// each; every page where no range is stated.
///
/// The ranges are taken in the order of their first pages, each adding only the pages past the last
/// one added, so what is held is never more than the document's pages: a file states as many ranges
/// as it likes (Table 147's `/PrintPageRange` has no most), and each may be every page.
fn selected_pages(ranges: Option<&[(usize, usize)]>, count: usize) -> Vec<usize> {
    let Some(ranges) = ranges else {
        return (0..count).collect();
    };
    let mut ranges: Vec<(usize, usize)> = ranges
        .iter()
        .map(|&(first, last)| (first.saturating_sub(1), last.min(count)))
        .collect();
    ranges.sort_unstable();
    let mut pages = Vec::new();
    let mut next = 0;
    for (first, end) in ranges {
        pages.extend(first.max(next)..end);
        next = next.max(end);
    }
    pages
}

/// Each page's losses (ADR 4512 point 1), with its page.
fn losses_of(pages: &[Box<PrintPage>]) -> Vec<Loss> {
    pages
        .iter()
        .flat_map(|page| {
            page.losses().into_iter().map(|sentence| Loss {
                page: page.page,
                sentence,
            })
        })
        .collect()
}

/// Check 3's text half before anything is sent (ADR 4481): the package read back, and each text
/// field's printed characters looked for among its own page's glyph runs inside the widget.
///
/// Answered beside the losses: how many fields the runs do not hold whole because the writer drew
/// all or part of their text as the oracle's raster. A raster has no glyph run and its text is the
/// oracle's own drawing of it, so what the runs are short of is on the paper all the same, and
/// neither refusing nor passing such a field in silence would say what happened (ADR 10056).
fn text_lost(
    package: &[u8],
    pages: &[Box<PrintPage>],
    fallbacks: &[print_job::xps::Fallback],
) -> Result<(Vec<Loss>, usize), String> {
    let read = print_job::xps::read_pages(package, &print_job::xps::Limits::default())
        .map_err(|error| error.to_string())?;
    let mut losses = Vec::new();
    let mut drawn = 0usize;
    for (index, (page, back)) in pages.iter().zip(&read).enumerate() {
        let rasters: Vec<_> = fallbacks
            .iter()
            .filter(|fallback| fallback.page == index)
            .collect();
        for field in page.fields.iter().filter(|field| field.is_text) {
            let text = print_job::check::FieldText {
                name: &field.field,
                printed: &field.printed,
                area: field.area,
            };
            // A field drawn after the region that crosses it is in the runs whole, and is not
            // counted.
            for lost in print_job::check::text_kept(&back.glyphs, &[text]) {
                if stands_in_a_raster(&page.glyphs, field, &lost.read, &rasters) {
                    drawn = drawn.saturating_add(1);
                    continue;
                }
                losses.push(Loss {
                    page: page.page,
                    sentence: format!(
                        "page {}: field {:?} printed {:?}, and the package's glyph runs there read \
                         {:?}",
                        page.page.saturating_add(1),
                        lost.field,
                        lost.printed,
                        lost.read
                    ),
                });
            }
        }
    }
    Ok((losses, drawn))
}

/// Whether what the runs' `read` is short of `field` by stands in one of `rasters`: some of the
/// field's glyphs meet a raster, and the runs hold every one that meets none (ADR 10112).
///
/// The page's `glyphs` say where each of its characters was drawn. Where they do not name all of
/// the field's — a face with no code to name a glyph by — a missing character has no known place,
/// and a raster over any of the field's box may hold it.
fn stands_in_a_raster(
    glyphs: &[pdf_render::GlyphMark],
    field: &pdf_model::printed::FieldOnPaper,
    read: &str,
    rasters: &[&print_job::xps::Fallback],
) -> bool {
    /// The slack [`print_job::check::text_kept`] allows a centre.
    const SLACK: f32 = 0.01;
    let compact = |text: &str| -> String { text.chars().filter(|c| !c.is_whitespace()).collect() };
    let (mut named, mut outside) = (String::new(), String::new());
    let mut within = false;
    for glyph in glyphs {
        let Some(hull) = glyph.outline.hull() else {
            continue;
        };
        let place = hull.mapped(glyph.transform);
        let centre = [
            f32::midpoint(place.min.x, place.max.x),
            f32::midpoint(place.min.y, place.max.y),
        ];
        if !field.area.is_none_or(|[x0, y0, x1, y1]| {
            (x0 - SLACK..=x1 + SLACK).contains(&centre[0])
                && (y0 - SLACK..=y1 + SLACK).contains(&centre[1])
        }) {
            continue;
        }
        named.push_str(&glyph.text);
        let marked = [place.min.x, place.min.y, place.max.x, place.max.y];
        if rasters.iter().any(|raster| drawn_in(raster, Some(marked))) {
            within = true;
        } else {
            outside.push_str(&glyph.text);
        }
    }
    if compact(&named) != compact(&field.printed) {
        return rasters.iter().any(|raster| drawn_in(raster, field.area));
    }
    // The runs keep the page's order, so what stands outside every raster is in them in its own.
    let read = compact(read);
    let mut read = read.chars();
    within
        && compact(&outside)
            .chars()
            .all(|wanted| read.any(|held| held == wanted))
}

/// Whether some of a box, in the list's space as the region is, is `fallback`'s raster; a field
/// stating no box is read over the whole page, so any raster on it may hold its text.
fn drawn_in(fallback: &print_job::xps::Fallback, area: Option<[f32; 4]>) -> bool {
    let rect = fallback.rect;
    fallback.whole_page
        || area.is_none_or(|[x0, y0, x1, y1]| {
            x0 < rect.max.x && x1 > rect.min.x && y0 < rect.max.y && y1 > rect.min.y
        })
}

/// The sentence an open that did not succeed is reported with, if it did not; `supplied` is
/// whether a password was given, which makes a second request for one a wrong password.
fn unopened(events: &[Event], supplied: bool) -> Option<String> {
    events.iter().find_map(|event| match event {
        Event::OpenFailed { reason, .. } => Some(format!("the document does not open: {reason}")),
        Event::PasswordRequired { .. } if supplied => Some(
            "the password read from standard input opens neither as the user's nor as the \
             owner's password (§7.6.4.1)"
                .to_owned(),
        ),
        Event::PasswordRequired { .. } => Some(
            "the document needs a password: --password-stdin reads it from standard input"
                .to_owned(),
        ),
        _ => None,
    })
}

/// `--restrictions`' level as the viewer's (`CLAUDE.md`'s four).
fn restriction_level(level: Level) -> RestrictionLevel {
    match level {
        Level::Off => RestrictionLevel::Off,
        Level::Warn => RestrictionLevel::Warn,
        Level::Ask => RestrictionLevel::Ask,
        Level::On => RestrictionLevel::On,
    }
}

/// Answers each render request as presented without rasterizing a screen frame, since print
/// interpretation reads pages via `Query::PrintPage`.
fn settle(viewer: &mut Viewer, events: Vec<Event>) {
    for event in events {
        let Event::NeedsRender(request) = event else {
            continue;
        };
        let more: Vec<Event> = viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Presented,
            })
            .collect();
        settle(viewer, more);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fixtures;

    /// A package whose one page holds a translucent 100 × 50 point square over an opaque one: at
    /// 144 dpi XGC may flatten the translucent one into 200 × 100 pixels, 60 000 bytes (ADR 5055).
    fn translucent_package() -> Vec<u8> {
        use pdf_render::paint::{BlendMode, Color, Paint};
        use pdf_render::{Command, DisplayList, FillRule, Path, PathCommand, Point, Size};
        let square = |x0: f32, y0: f32, x1: f32, y1: f32, a: f32| {
            let mut path = Path::new();
            path.push(PathCommand::MoveTo(Point::new(x0, y0)));
            path.push(PathCommand::LineTo(Point::new(x1, y0)));
            path.push(PathCommand::LineTo(Point::new(x1, y1)));
            path.push(PathCommand::LineTo(Point::new(x0, y1)));
            path.push(PathCommand::Close);
            Command::Fill {
                path: std::sync::Arc::new(path),
                transform: pdf_render::Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color {
                    r: 0.0,
                    g: 0.0,
                    b: 1.0,
                    a,
                }),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            }
        };
        let mut list = DisplayList::new(Size::new(300.0, 200.0));
        list.push(square(0.0, 0.0, 300.0, 10.0, 1.0));
        list.push(square(50.0, 50.0, 150.0, 100.0, 0.5));
        print_job::xps::write(
            &[print_job::xps::PageToWrite {
                list: &list,
                target: TargetSpec::for_page(&list, 2.0, 1 << 26).expect("a small page"),
                glyphs: &[],
                tiled_fills: &[],
                images: &[],
                colours: &[],
            }],
            &print_job::ticket::Ticket::default(),
            &print_job::xps::Options::default(),
        )
        .expect("the package is written")
        .package
    }

    #[test]
    fn on_a_v3_queue_the_package_and_what_xgc_may_flatten_are_held_to_the_budget() {
        let package = translucent_package();
        let size = u64::try_from(package.len()).expect("a small package");
        let predicted = size + 60_000;
        let mut record = Record::new();
        assert_eq!(
            v3_past_budget(&package, 144.0, predicted, &mut record).ok(),
            Some(None),
            "a prediction equal to the budget is within it"
        );
        assert!(
            record.lines[0].contains("opacity 20000 px, 60000 bytes"),
            "{:?}",
            record.lines
        );
        let mut record = Record::new();
        assert_eq!(
            v3_past_budget(&package, 144.0, predicted - 1, &mut record).ok(),
            Some(Some(predicted))
        );
        assert!(
            record.lines[1].starts_with("refused: the largest is opacity on sheet 1"),
            "{:?}",
            record.lines
        );
    }

    /// `clear` under §7.6.4's standard security handler with an empty user password and Table 22's
    /// bit 3 clear: a document that opens and asserts that it may not be printed.
    fn unprintable(clear: &[u8]) -> Vec<u8> {
        use pdf_syntax::serialize::{Assembly, Form, Options};
        let source =
            pdf_syntax::Document::open_with_limits(clear.to_vec(), pdf_syntax::Limits::DEFAULT)
                .expect("the fixture opens");
        let mut assembly = Assembly::new(vec![&source]);
        for number in 1..=64 {
            let id = ObjectId::new(number, 0);
            if matches!(source.get(id), pdf_syntax::Object::Null) {
                break;
            }
            assembly.copy(0, id).expect("the assembly takes it");
        }
        assembly.set_root(ObjectId::new(1, 0));
        let mut out = Vec::new();
        pdf_syntax::serialize_encrypted(
            &assembly,
            pdf_syntax::Version { major: 1, minor: 7 },
            Options::new(Form::of(&source)),
            &pdf_syntax::Protection {
                user_password: "",
                owner_password: "the owner's",
                access: pdf_syntax::Access {
                    print: false,
                    ..pdf_syntax::Access::ALL
                },
                encrypt_metadata: true,
            },
            &mut pdf_syntax::SystemEntropy,
            &mut out,
        )
        .expect("the fixture is encrypted");
        out
    }

    /// A viewer holding `bytes` with print at the reader's `ask`.
    /// A queue's capabilities as the Print Schema's framework writes them, with the schema's
    /// `Manual` and a driver's own `ns0000:Tray2` under `JobInputBin` (`print_job::capabilities`'
    /// sample is the fuller one).
    const TRAYS: &str = "<psf:PrintCapabilities \
        xmlns:psf=\"http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework\" \
        xmlns:psk=\"http://schemas.microsoft.com/windows/2003/08/printing/printschemakeywords\" \
        xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
        xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" \
        xmlns:ns0000=\"http://schemas.example.com/printing/contoso\" version=\"1\">\
        <psf:Feature name=\"psk:JobInputBin\"><psf:Option name=\"psk:Manual\"/>\
        <psf:Option name=\"ns0000:Tray2\"><psf:Property name=\"psk:DisplayName\">\
        <psf:Value xsi:type=\"xsd:string\">Tray 2</psf:Value></psf:Property></psf:Option>\
        </psf:Feature></psf:PrintCapabilities>";

    fn asked(tray: TrayAsked) -> Settings {
        Settings {
            tray: Some(tray),
            ..Settings::default()
        }
    }

    fn queue() -> Result<Vec<InputBin>, crate::Error> {
        Ok(capabilities::input_bins(TRAYS)?)
    }

    fn unasked() -> Chosen<Tray> {
        chosen_from(None, None)
    }

    /// ADR 4949: a tray of the queue's own is the bin its capabilities offer under that label,
    /// stated in the ticket under the feature that offers it, and the report says which.
    #[test]
    fn a_queues_own_tray_by_its_label_is_the_bin_it_offers() {
        let mut record = Record::new();
        let chosen = offered_tray(
            &asked(TrayAsked::Queue("tray 2".to_owned())),
            true,
            unasked(),
            &mut record,
            queue,
        )
        .unwrap_or_else(|stop| panic!("{}", stop.why));
        let Some(Tray::Offered(bin)) = &chosen.value else {
            panic!("{chosen:?}");
        };
        assert_eq!((bin.name.as_str(), chosen.from), ("Tray2", Source::Option));
        assert_eq!(
            tray_words(chosen.value.as_ref().unwrap_or(&Tray::Auto)),
            "\"Tray 2\" (ns0000:Tray2) under psk:JobInputBin"
        );
        assert!(
            record
                .lines
                .iter()
                .any(|line| line.contains("offers the tray \"Tray 2\"")),
            "{:?}",
            record.lines
        );
    }

    /// A name the queue does not offer stops the job, status 2, naming every bin it does; one of
    /// the schema's five it does not offer the same, sent to a queue.
    #[test]
    fn a_tray_the_queue_does_not_offer_is_refused_naming_those_it_does() {
        for tray in [
            TrayAsked::Queue("Tray 9".to_owned()),
            TrayAsked::Keyword(Tray::Cassette),
        ] {
            let stopped = offered_tray(
                &asked(tray.clone()),
                true,
                unasked(),
                &mut Record::new(),
                queue,
            )
            .expect_err("not offered");
            assert_eq!(stopped.status, Status::Usage, "{tray:?}");
            assert!(
                stopped
                    .why
                    .ends_with("it offers psk:Manual, \"Tray 2\" (ns0000:Tray2)"),
                "{}",
                stopped.why
            );
        }
    }

    /// One of the five the queue offers is stated as it offers it; `auto` and a package the caller
    /// takes read nothing; a queue's own tray whose queue cannot be read is status 7.
    #[test]
    fn the_schemas_own_trays_are_checked_only_where_a_queue_is_read() {
        let manual = offered_tray(
            &asked(TrayAsked::Keyword(Tray::Manual)),
            true,
            unasked(),
            &mut Record::new(),
            queue,
        )
        .unwrap_or_else(|stop| panic!("{}", stop.why));
        assert!(matches!(&manual.value, Some(Tray::Offered(bin)) if bin.is_keyword("Manual")));
        let unread = || -> Result<Vec<InputBin>, crate::Error> { panic!("nothing is read") };
        for (tray, spooled) in [
            (TrayAsked::Keyword(Tray::Auto), true),
            (TrayAsked::Keyword(Tray::Cassette), false),
        ] {
            let given = chosen_from(asked_keyword(&asked(tray.clone())), None);
            let kept = offered_tray(
                &asked(tray),
                spooled,
                given.clone(),
                &mut Record::new(),
                unread,
            )
            .unwrap_or_else(|stop| panic!("{}", stop.why));
            assert_eq!(kept, given);
        }
        let stopped = offered_tray(
            &asked(TrayAsked::Queue("Tray 2".to_owned())),
            false,
            unasked(),
            &mut Record::new(),
            || Err(crate::Error::NotWindows),
        )
        .expect_err("no queue was read");
        assert_eq!(stopped.status, Status::Unsent);
        assert!(stopped.why.contains("PrintCapabilities"), "{}", stopped.why);
    }

    /// ADR 4974: under `--choose` the tray named is the one the dialog opens on, looked up in the
    /// dialog's queue as a silent job's is — a queue's own by its label, one of the five as the
    /// queue offers it, `auto` read from nowhere — and handed to the driver as a ticket stating
    /// only that bin; a name the queue does not offer stops the job before the dialog opens.
    #[test]
    fn under_choose_the_tray_named_is_the_one_the_dialog_opens_on() {
        let mut record = Record::new();
        let own = dialog_tray(
            &asked(TrayAsked::Queue("Tray 2".to_owned())),
            &mut record,
            queue,
        )
        .unwrap_or_else(|stop| panic!("{}", stop.why));
        let Some(own) = own else {
            panic!("no tray for the dialog")
        };
        let ticket = crate::dialog::tray_ticket(&own);
        assert!(
            ticket.contains(
                "<psf:Feature name=\"psk:JobInputBin\"><psf:Option name=\"qbin:Tray2\"/>"
            ),
            "{ticket}"
        );
        for absent in [
            "JobCopiesAllDocuments",
            "PageMediaSize",
            "JobDuplex",
            "Collate",
        ] {
            assert!(!ticket.contains(absent), "{absent} in {ticket}");
        }
        let manual = dialog_tray(
            &asked(TrayAsked::Keyword(Tray::Manual)),
            &mut Record::new(),
            queue,
        )
        .unwrap_or_else(|stop| panic!("{}", stop.why));
        assert!(matches!(&manual, Some(Tray::Offered(bin)) if bin.is_keyword("Manual")));
        let unread = || -> Result<Vec<InputBin>, crate::Error> { panic!("nothing is read") };
        let auto = dialog_tray(
            &asked(TrayAsked::Keyword(Tray::Auto)),
            &mut Record::new(),
            unread,
        )
        .unwrap_or_else(|stop| panic!("{}", stop.why));
        assert_eq!(auto, Some(Tray::Auto));
        assert_eq!(
            dialog_tray(&Settings::default(), &mut Record::new(), unread)
                .unwrap_or_else(|stop| panic!("{}", stop.why)),
            None
        );
        let refused = dialog_tray(
            &asked(TrayAsked::Queue("Tray 9".to_owned())),
            &mut Record::new(),
            queue,
        )
        .expect_err("not offered");
        assert_eq!(refused.status, Status::Usage);
        let unreadable = dialog_tray(
            &asked(TrayAsked::Queue("Tray 2".to_owned())),
            &mut Record::new(),
            || Err(crate::Error::NotWindows),
        )
        .expect_err("no queue was read");
        assert_eq!(unreadable.status, Status::Unsent);
    }

    /// ADR 4973: the trays a C caller is offered are the queue's own as it states them, an option
    /// two features offer listed once; off Windows no queue is read, which is status 7.
    #[test]
    fn the_trays_offered_are_each_option_once_and_unread_off_windows() {
        let twice = TRAYS.replace(
            "</psf:Feature></psf:PrintCapabilities>",
            "</psf:Feature><psf:Feature name=\"psk:PageInputBin\">\
             <psf:Option name=\"ns0000:Tray2\"/><psf:Option name=\"ns0000:Tray3\"/>\
             </psf:Feature></psf:PrintCapabilities>",
        );
        let bins = capabilities::input_bins(&twice).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(bins.len(), 4);
        let once: Vec<(String, &str)> = each_once(bins)
            .iter()
            .map(|bin| (bin.written.clone(), bin.feature.keyword()))
            .collect();
        assert_eq!(
            once,
            [
                ("psk:Manual".to_owned(), "psk:JobInputBin"),
                ("ns0000:Tray2".to_owned(), "psk:JobInputBin"),
                ("ns0000:Tray3".to_owned(), "psk:PageInputBin"),
            ]
        );
        // Off Windows there is no queue to read; on Windows the default queue answers.
        if !cfg!(windows) {
            let stopped = trays(&Settings::default(), &mut crate::system::ThisProcess)
                .expect_err("no queue off Windows");
            assert_eq!(stopped.status, Status::Unsent);
            assert!(stopped.why.contains("PrintCapabilities"), "{}", stopped.why);
        }
    }

    fn asking_viewer(bytes: Vec<u8>) -> Viewer {
        let mut viewer = Viewer::new(800, 800, 1.0);
        let policy = RestrictionPolicy::default()
            .with(Operation::Print, RestrictionLevel::Ask)
            .with(Operation::PrintFaithfully, RestrictionLevel::Ask);
        let events: Vec<Event> = viewer
            .handle(Command::Restrict(RestrictionScope::Window(policy)))
            .collect();
        settle(&mut viewer, events);
        let events: Vec<Event> = viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .collect();
        settle(&mut viewer, events);
        viewer
    }

    /// Only the picture a character was drawn in excuses the runs of it: a raster beside a field's
    /// text, or over a part of it, leaves the rest to be found, and none of these fields is in the
    /// package's runs, which hold no text at all (ADR 10112).
    #[test]
    fn a_raster_excuses_the_characters_it_holds_and_no_others() {
        let mut viewer = asking_viewer(fixtures::filled_form_on(""));
        let mut record = Record::new();
        assert!(start(&mut viewer, 72.0, Mode::Dialog, &mut record).is_ok());
        let Answer::PrintPage(page) = viewer.query(Query::PrintPage(0)) else {
            panic!("the page is read for paper");
        };
        let pages = [page];
        // The first field's box is [72 680 372 710], and its text ends well before the middle.
        let judged = |x0: f32, x1: f32| {
            let raster = print_job::xps::Fallback {
                page: 0,
                rect: pdf_render::Rect::from_corners(
                    pdf_render::Point::new(x0, 675.0),
                    pdf_render::Point::new(x1, 715.0),
                ),
                construct: print_job::xps::Construct::Asked,
                whole_page: false,
                pixels: 1,
                bytes: 1,
                bands: 1,
                commands: 0,
            };
            let (lost, drawn) = text_lost(&translucent_package(), &pages, &[raster])
                .unwrap_or_else(|error| panic!("the package reads back: {error}"));
            (lost.len(), drawn)
        };
        assert_eq!(judged(365.0, 380.0), (3, 0), "beside the text");
        assert_eq!(judged(60.0, 84.0), (3, 0), "over its first character");
        assert_eq!(judged(60.0, 300.0), (2, 1), "over all of it");
    }

    /// Table 22's bit 3 at `ask` under `--choose` is held for the job's one question rather than
    /// refused (ADR 4569); a silent job, with nobody to ask, refuses it with status 4.
    #[test]
    fn a_restriction_at_ask_joins_the_question_under_choose_and_refuses_a_silent_job() {
        let bytes = unprintable(&fixtures::vector_page());
        let mut record = Record::new();
        let mut viewer = asking_viewer(bytes.clone());
        let started = start(&mut viewer, 72.0, Mode::Dialog, &mut record)
            .unwrap_or_else(|stop| panic!("the dialog's job started: {}", stop.why));
        assert_eq!(started.pages, 1);
        assert_eq!(
            started.asked.len(),
            1,
            "bit 3 alone is clear: {:?}",
            started.asked
        );
        assert!(
            matches!(viewer.query(Query::PrintPage(0)), Answer::PrintPage(_)),
            "the page is read for paper before the question"
        );

        let mut viewer = asking_viewer(bytes);
        let mut record = Record::new();
        let refused = start(&mut viewer, 72.0, Mode::Silent, &mut record);
        assert!(matches!(
            refused,
            Err(Stop {
                status: Status::Restricted,
                ..
            })
        ));
        assert_eq!(
            record.restrictions,
            vec![Restriction {
                note: started.asked[0].clone(),
                treatment: Treatment::Refused,
            }],
            "the refusal is returned typed"
        );
    }

    /// The question asks wherever a restriction was held, names it before every loss, and a job
    /// with neither prints as the losses' decision said.
    #[test]
    fn the_one_question_names_each_restriction_and_every_loss() {
        let asked = vec!["printing is not permitted (Table 22, bit 3)".to_owned()];
        let loss = Loss {
            page: 0,
            sentence: "page 1: an annotation (object 6) was not drawn".to_owned(),
        };
        let printing = print_job::job::decide(Vec::new(), Some(Level::Ask), Mode::Dialog);
        assert_eq!(
            with_restrictions(printing.clone(), &asked),
            Decision::Ask(Vec::new())
        );
        assert_eq!(with_restrictions(printing.clone(), &[]), printing);
        let asking = print_job::job::decide(vec![loss.clone()], Some(Level::Ask), Mode::Dialog);
        assert_eq!(
            with_restrictions(asking, &asked),
            Decision::Ask(vec![loss.clone()])
        );
        let question = |restrictions: &[String], losses: &[Loss]| Question {
            restrictions: restrictions.to_vec(),
            losses: losses.to_vec(),
        };
        assert_eq!(
            question(&asked, std::slice::from_ref(&loss)).detail(),
            format!("Restriction: {}\n{}", asked[0], loss.sentence)
        );
        assert!(question(&asked, &[]).headline().contains("restrictions"));
        assert!(
            question(&asked, std::slice::from_ref(&loss))
                .headline()
                .contains("losses")
        );
        assert!(
            !question(&[], std::slice::from_ref(&loss))
                .headline()
                .contains("restrictions")
        );
    }

    #[test]
    fn ranges_select_each_page_once_and_in_order_within_the_document() {
        assert_eq!(selected_pages(None, 3), vec![0, 1, 2]);
        assert_eq!(
            selected_pages(Some(&[(7, 7), (1, 3), (2, 2)]), 10),
            vec![0, 1, 2, 6]
        );
        assert_eq!(selected_pages(Some(&[(2, 9)]), 3), vec![1, 2]);
        assert_eq!(selected_pages(Some(&[(5, 6)]), 3), Vec::<usize>::new());
    }

    /// §12.2, Table 147's `/PrintPageRange`: "The array shall contain an even number of integers to
    /// be interpreted in pairs", and the entry states no most: 100 000 ranges of every page of 10 000 are those
    /// 10 000 pages, held once each and never as the thousand million the ranges write out.
    #[test]
    fn many_ranges_over_the_same_pages_are_those_pages_once() {
        let ranges = vec![(1, 10_000); 100_000];
        let pages = selected_pages(Some(&ranges), 10_000);
        assert_eq!(pages, (0..10_000).collect::<Vec<usize>>());
        assert!(pages.capacity() <= 20_000, "{}", pages.capacity());
    }

    #[test]
    fn print_page_range_outside_document_falls_back_to_all_pages_unless_caller_asked() {
        use std::fmt::Write as _;

        let mut pdf = String::from("%PDF-2.0\n");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintPageRange [5 6] >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ];
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            let _ = writeln!(pdf, "{} 0 obj\n{body}\nendobj", index + 1);
        }
        let xref = pdf.len();
        pdf.push_str("xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(pdf, "{offset:010} 00000 n ");
        }
        let _ = write!(
            pdf,
            "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );

        let settings = Settings {
            output: Output::Package,
            ..Settings::default()
        };
        let opened = open(pdf.as_bytes().to_vec(), None).expect("opens");
        let mut record = Record::new();
        let (ready, _) = prepare(
            &settings,
            opened,
            None,
            &mut crate::system::ThisProcess,
            &mut record,
        )
        .expect("out-of-bounds /PrintPageRange falls back to all pages");
        assert_ne!(ready.package, [] as [u8; 0]);
        assert!(
            record
                .lines
                .iter()
                .any(|line| line.contains("/PrintPageRange names no page")),
            "{:?}",
            record.lines
        );

        let explicit = Settings {
            output: Output::Package,
            pages: Some(vec![(5, 6)]),
            ..Settings::default()
        };
        let opened = open(pdf.into_bytes(), None).expect("opens");
        let mut record = Record::new();
        let refused = prepare(
            &explicit,
            opened,
            None,
            &mut crate::system::ThisProcess,
            &mut record,
        )
        .expect_err("explicit --pages outside document is still a usage error");
        assert_eq!(refused.status, Status::Usage);
    }

    #[test]
    fn switching_to_a_v3_queue_in_the_dialog_uses_its_driver_and_dialog_dpi() {
        struct Switching;
        impl PrintSystem for Switching {
            fn printers(&mut self) -> Result<Vec<String>, crate::Error> {
                Ok(vec!["V4".to_owned(), "V3".to_owned()])
            }
            fn default_printer(&mut self) -> Result<Option<String>, crate::Error> {
                Ok(Some("V4".to_owned()))
            }
            fn queue_defaults(
                &mut self,
                printer: &str,
            ) -> Result<crate::QueueDefaults, crate::Error> {
                let is_v3 = printer == "V3";
                Ok(crate::QueueDefaults {
                    devmode: Devmode {
                        fields: crate::devmode::DM_PRINTQUALITY,
                        print_quality: 300,
                        ..Devmode::default()
                    },
                    resolutions: vec![(300, 300), (600, 600)],
                    xps_driver: Some(!is_v3),
                })
            }
            fn input_bins(&mut self, _printer: &str) -> Result<Vec<InputBin>, crate::Error> {
                Ok(Vec::new())
            }
            fn takes_png(&mut self, _printer: &str, _sample: &[u8]) -> Result<bool, crate::Error> {
                Ok(false)
            }
            fn device_papers(
                &mut self,
                _printer: &str,
                _ticket: JobTicket<'_>,
                _papers: &[Option<crate::SheetPaper>],
            ) -> Result<Vec<crate::DevicePaper>, crate::Error> {
                Ok(Vec::new())
            }
            fn choose(
                &mut self,
                _request: &crate::dialog::Request,
            ) -> Result<DialogAnswer, crate::Error> {
                Ok(DialogAnswer::Print(crate::dialog::Choice {
                    printer: "V3".to_owned(),
                    devmode: vec![0_u8; 220],
                    fields: Devmode {
                        fields: crate::devmode::DM_PRINTQUALITY,
                        print_quality: 600,
                        ..Devmode::default()
                    },
                    ranges: None,
                    resolutions: vec![(600, 600)],
                }))
            }
            fn ask(
                &mut self,
                _title: &str,
                _question: &str,
                _detail: &str,
            ) -> Result<bool, crate::Error> {
                Ok(true)
            }
            fn spool(&mut self, _job: &crate::Job<'_>) -> Result<Spooled, crate::Error> {
                Err(crate::Error::NotWindows)
            }
            fn spool_bands(&mut self, _job: &BandJob<'_>) -> Result<Spooled, crate::Error> {
                Err(crate::Error::NotWindows)
            }
        }
        let destination = Destination {
            printer: "V4".to_owned(),
            queue: Some(crate::QueueDefaults {
                devmode: Devmode::default(),
                resolutions: Vec::new(),
                xps_driver: Some(true),
            }),
        };
        let mut record = Record::new();
        let plan = ask_the_dialog(
            &Settings::default(),
            &pdf_model::viewer_preferences::ViewerPreferences::default(),
            1,
            &destination,
            None,
            &mut Switching,
            &mut record,
        )
        .expect("dialog succeeds");
        assert_eq!(plan.printer.as_deref(), Some("V3"));
        assert_eq!(plan.v3_dpi, Some(600.0));
    }
}
