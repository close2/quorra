//! The print a `PRINT` record let through, made into a job for the system's own printing (ADR
//! 11757): the document in front as it stands, what it asks of a dialogue, and the levels the
//! person's answers in this window already gave.
//!
//! The window and the job are two readers of one document. What the window asked — §7.6.4.2's bits 3
//! and 12, the marks the paper would leave out — is not asked again by the job, and what the window
//! holds that no file does — a change not saved, a layer switched, an annotation an action hid — goes
//! with it.

use pdf_model::restriction::Operation;
use pdf_model::viewer_preferences::ViewerPreferences;
use pdf_syntax::file::FileBytes;
use print_windows::job::{AnnotationAsked, LayerAsked, Level, PrintJob};
use viewer_core::{Answer, Query, RestrictionLevel, Secret};
use viewer_host::PrintDefaults;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::printing::{MIN_DPI, PrintLosses};

use super::Window;
use crate::Status;
use crate::kinds::{DuplexKind, PrintScalingKind};

/// What a print let through has settled already.
#[derive(Debug, Clone, Copy)]
pub(super) struct LetThrough {
    /// Bit 12 held the quality: the paper gets a picture of each page (ADR 1180).
    pub(super) degraded: bool,
    /// The person read the marks it would leave out, and said to print.
    pub(super) agreed: bool,
}

/// The document a print is of, held apart from its window, so that its job is opened on a thread
/// that does not draw: opening one starts a worker and has it read the file.
#[derive(Debug)]
pub struct PrintDocument {
    name: String,
    bytes: FileBytes,
    password: Option<Secret>,
    pub(super) operations: Vec<(Operation, Level)>,
    losses: Level,
    layers: Vec<LayerAsked>,
    hidden: Vec<AnnotationAsked>,
    degraded: bool,
}

/// What a print dialogue opens with: the page a person is at, and what the document asks (§12.2,
/// Table 147).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintWishes {
    /// The page on the screen, from one as Table 147 counts; 0 where there is none.
    pub at: usize,
    /// How many copies, 0 where it asks for no number.
    pub copies: u32,
    /// The sides, `None` where it states none.
    pub sides: Option<DuplexKind>,
    /// How large the pages are to be on the paper.
    pub scaling: PrintScalingKind,
    /// The pages as a person would type them; empty for all of them.
    pub pages: String,
}

impl PrintDocument {
    /// The job, opened as `quorra_print_job_open`'s is, under the levels, the layers and the
    /// resolution the window settled.
    #[must_use]
    pub fn job(&self) -> PrintJob {
        print_windows::confined::grant_the_print_worker();
        // A file that cannot be read whole is one that does not open, which the job says.
        let bytes = self.bytes.whole().unwrap_or_default();
        let mut job = crate::printing::open_as_default(&self.name, bytes, self.password.as_ref());
        job.set_restriction_list(&self.operations, Some(self.losses));
        job.set_layers(self.layers.clone());
        job.set_hidden(self.hidden.clone());
        job.set_interactive(true);
        if self.degraded {
            // Within DPI_RANGE, so the setter takes it.
            let _ = job.set_dpi(Some(MIN_DPI));
            job.set_raster(true);
        }
        job
    }
}

impl Window {
    /// The document the print let through is of, as it stands on the screen; a change that cannot be
    /// put into it is said, and nothing is handed over rather than the page without it.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no print is standing; [`Status::Unreadable`] where the document
    /// cannot be written out, which the window has said.
    pub fn print_document(&mut self) -> Result<PrintDocument, Status> {
        let document = self.state.printing.ok_or(Status::NoAnswer)?;
        let LetThrough { degraded, agreed } = self.print_let_through.ok_or(Status::NoAnswer)?;
        let layers = match self.state.viewer.query(Query::Layers) {
            Answer::Layers(layers) => states(&layers),
            _ => Vec::new(),
        };
        let hidden = match self.state.viewer.query(Query::HiddenAnnotations) {
            Answer::HiddenAnnotations(hidden) => hidden
                .into_iter()
                .map(|(annotation, hidden)| AnnotationAsked {
                    annotation: (annotation.number, annotation.generation),
                    hidden,
                })
                .collect(),
            _ => Vec::new(),
        };
        let found = viewer_host::printing::as_it_stands(&mut self.state.viewer, document);
        let mut queue = std::collections::VecDeque::new();
        for event in found.others {
            self.react(event, &mut queue);
        }
        self.drain(queue);
        self.settle();
        let bytes = match found.bytes {
            Ok(bytes) => bytes,
            Err(why) => {
                self.say(&why);
                return Err(Status::Unreadable);
            }
        };
        Ok(PrintDocument {
            name: self.state.documents.label_of(document),
            bytes,
            password: self.state.kept.lend(document),
            operations: self.levels_of_the_job(),
            losses: match self.state.restrictions.print_losses() {
                PrintLosses::Refuse => Level::On,
                PrintLosses::Ask if !agreed => Level::Ask,
                PrintLosses::Ask | PrintLosses::Warn => Level::Warn,
                PrintLosses::Print => Level::Off,
            },
            layers,
            hidden,
            degraded,
        })
    }

    /// The reader's levels for the job's own viewer. Printing and its quality were asked as this
    /// print was let through, and a layer's state was the person's own press.
    fn levels_of_the_job(&self) -> Vec<(Operation, Level)> {
        let restrictions = &self.state.restrictions;
        let policy = restrictions.window().under(restrictions.document());
        Operation::ALL
            .into_iter()
            .map(|operation| {
                let asked = matches!(
                    operation,
                    Operation::Print | Operation::PrintFaithfully | Operation::SwitchLockedLayer
                );
                let level = match policy.level(operation) {
                    _ if asked => Level::Off,
                    RestrictionLevel::On => Level::On,
                    RestrictionLevel::Off => Level::Off,
                    RestrictionLevel::Ask => Level::Ask,
                    RestrictionLevel::Warn => Level::Warn,
                };
                (operation, level)
            })
            .collect()
    }

    /// What the document in front asks a print dialogue to open with.
    #[must_use]
    pub fn print_wishes(&self) -> PrintWishes {
        let preferences = match self.state.viewer.query(Query::Preferences) {
            Answer::Preferences(preferences) => preferences,
            _ => ViewerPreferences::default(),
        };
        let pages = match self.state.viewer.query(Query::PageCount) {
            Answer::Count(pages) => pages,
            _ => 0,
        };
        let wished = PrintDefaults::of(&preferences).within(pages);
        PrintWishes {
            at: match self.state.viewer.query(Query::CurrentPage) {
                Answer::Page { index, .. } => index.saturating_add(1),
                _ => 0,
            },
            copies: wished
                .copies
                .map_or(0, |copies| u32::try_from(copies).unwrap_or(u32::MAX)),
            sides: wished.duplex.map(DuplexKind::of),
            scaling: PrintScalingKind::of(wished.scaling),
            pages: wished
                .page_range
                .iter()
                .map(|&(first, last)| {
                    if first == last {
                        first.to_string()
                    } else {
                        format!("{first}-{last}")
                    }
                })
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

/// How many pages of a document of `count` the words name, as the job reads them (`1-3,7`); `None`
/// where they are not of that form or name none of its pages.
#[must_use]
pub fn pages_named(words: &str, count: usize) -> Option<usize> {
    let ranges = print_windows::job::page_ranges(words)?;
    let named = (1..=count)
        .filter(|page| {
            ranges
                .iter()
                .any(|&(first, last)| (first..=last).contains(page))
        })
        .count();
    (named > 0).then_some(named)
}

/// The state each group of the panel has.
fn states(layers: &[viewer_core::Layer]) -> Vec<LayerAsked> {
    layers
        .iter()
        .flat_map(|layer| match layer {
            viewer_core::Layer::Group { group, on, .. } => vec![LayerAsked {
                group: (group.number, group.generation),
                on: *on,
            }],
            viewer_core::Layer::Collection { children, .. } => states(children),
        })
        .collect()
}
