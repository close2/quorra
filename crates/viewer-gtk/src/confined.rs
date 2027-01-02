//! The GTK window on `viewer-confined`'s boundary: every page comes out of `pdf-view-worker`.
//!
//! `quorra-gtk --former-confined-window document.pdf` opens this window instead of [`crate::Host`],
//! which reads through the same boundary where `--confined` says so (ADR 11640). **This
//! process never reads a byte of the document**: the file crosses to the worker as a descriptor
//! beside `Command::Open` (ADR 0812), the worker parses and interprets it under seccomp-BPF,
//! Landlock and an address-space ceiling, and what comes back is a page's pixels or its marks,
//! chosen per page by size (ADR 0607, ADR 0633). Marks are drawn here — on the graphics device
//! where its lane takes them, by `render-cpu` on [`viewer_host::drawing`]'s interruptible thread
//! where it does not; the worker draws nothing it sends (ADR 0640) — and pixels are put up as they
//! arrived. `CLAUDE.md` principle 3 is what it answers to, and
//! `doc/todo/15` is the move it is one window of (ADR 5005).
//!
//! # What it does, and what it does not yet
//!
//! It is `quorra-confined`'s charter in GTK (ADR 0713): open, turn, scroll, zoom, report and
//! abort. **Escape is the abort while the title says a wait is long**, and clears the selection
//! otherwise, since the worker it ends holds every change not saved (ADRs 0729, 9747): it kills the
//! worker with a kill the document cannot decline and raises the drawing thread's interrupt, and
//! neither waits — the worker's exchange is
//! on a thread of its own ([`courier`]), so GTK's thread is never inside a read the key would have
//! to interrupt. **A worker that dies unasked is one page's breach** (ADR 0734): the window starts
//! another, opens the file again and goes back to the reader's view, exactly (ADR 0737), with
//! [`viewer_confined::Resuming`] deciding how many restarts in a row are worth it — the same
//! decision `quorra-confined` takes, because it is the same type.
//!
//! **Selection, copy and find are served** through the seam every window now asks
//! ([`viewer_host::answering`], ADR 5069): the courier asks the worker the questions a repaint and
//! a copy need in the same exchange as the frame ([`heard`]), and the decisions — the chrome
//! layer's shapes, the copy's guard, the search's sentences — are `viewer-host`'s, the same the
//! in-process window takes. Ctrl+A selects the page, Ctrl+C copies, Ctrl+F opens the find bar.
//!
//! **The pointer is served the same way** (ADR 5101): a press, a drag, a release and a move go to
//! the worker's viewer as `Command::Pointer`, so a drag selects there and a click follows
//! §12.6.4's actions there, and the point travels with the batch so that the courier asks
//! `LinkAt`, `TextAt` and `FieldAt` about it in the same exchange. The cursor is
//! [`viewer_host::Under`]'s decision over those answers, a URI a link hands over is
//! [`viewer_host::link`]'s level and question (ADR 5102). **An encrypted document is prompted
//! for** with the GTK window's own §7.6.4.1 prompt, the password crossing inside `Command::Open`,
//! and Annex O's fragment reaches the first open (ADR 5103).
//!
//! **§14.7's structure reaches AT-SPI** ([`speaking`], ADR 5214): the in-process window's
//! `viewer_accessibility::Reading`, asked of the worker's answers with the exchange after the page
//! or the tree moved.
//!
//! **Form fields are filled and popups opened through the worker** ([`filling`], ADRs 5141 and
//! 5142): the courier asks `Fields` and `Popups` in the same exchange, the in-process window's own
//! controls are placed over the widgets the answer names, a change to one is sent as the in-process
//! window's commands, and the value and appearance the worker's document took come back with the
//! next exchange. A press on a control is told to the worker's viewer as well, so a widget's `/AA`
//! `/D` and `/U` run there, and a press on a note's open window gives it the in-process window's
//! editor, its text sent as `Edit::SetNoteText` (ADR 5165).
//!
//! **A second document opens beside the first in a worker of its own** ([`tabs`], ADR 5166): a
//! strip of tabs as the in-process window's, Ctrl+O, Ctrl+Tab and Ctrl+W, the device's lane with
//! the front tab. **A save is written by this side** ([`saving`], ADR 5167): the worker sends the
//! update's bytes, the language question is the in-process window's, and
//! [`viewer_host::saving::saved`] writes the file beside the document.
//!
//! **The files panel is the in-process window's** ([`files`], ADR 5301): §7.11.4's embedded files and
//! §12.3.5's collection are listed by [`viewer_host::panel::files_panel`] from the worker's answer,
//! and an extracted file is written by this side. A launched file that is not a PDF is handed to this
//! machine at the reader's level (ADR 5302), and Annex O.4's import named by a URL is fetched here
//! (ADR 5303).
//!
//! **Clause 13's media is the in-process window's** ([`media`], ADRs 5334, 5357): a sound plays
//! through the same player, and a clip's pictures and §13.4's posters are held up by the same
//! functions, over the rectangle the courier asks the worker for with each frame.
//!
//! **A document's scripts run in the in-process window's runner** ([`scripts`], ADRs 5382, 5397,
//! 5398): the reader's level crosses as a command, the worker's viewer is handed a relay per
//! document, and each run is a call the courier answers with the runner
//! `viewer_host::scripting` made while it waits on the command, since the worker can start no
//! process. *Ask*'s question and a script's own are put in the in-process window's dialogues, and a
//! script's beep and console requests are said and sounded as the in-process window does (ADR 5445).
//!
//! **A restriction's *ask* is the in-process window's question** ([`asking`], ADR 5446): what the
//! worker's viewer holds at the reader's *ask* level is put in the same dialogue, in the same words,
//! and the answer is `Command::Answer`, said where it declines.
//!
//! **ISO 19005's conversion and §7.6's copy encrypted afresh are the in-process window's**
//! ([`archiving`], ADRs 5413, 5414): the worker's viewer grants the one and writes the other, the
//! conversion runs in `quorra-transform-worker` over this side's copy of the file, and both are
//! written beside the document here.
//!
//! What the in-process window does beyond that — a script's console and its beep — is **not**
//! served here yet, and each is said by name on standard error when the worker's viewer asks for
//! it rather than dropped; `doc/todo/15` lists each in order (ADR 5006). That is why the switch is
//! off by default.
//!
//! # What the boundary costs the launch
//!
//! The worker's start is a process spawn and a confinement handshake, on the courier's thread
//! rather than GTK's, so it overlaps the window's own bring-up as `quorra-confined`'s does (ADR
//! 1539); `--trace=launch` says how long it took. **Marks go to the graphics device** as the
//! in-process window's pages do (`CLAUDE.md` principle 2): the device's read-back lane takes this
//! window's own request ([`Draw`]) where it took only the viewer's, and is offered each page before
//! the drawing thread, which keeps the pages the lane hands back — refused, predicted slower, or
//! with no device — and Escape's interrupt for them (ADR 5023). The device is brought up by the
//! caller before GTK, beside the worker's start ([`ConfinedDevice::bring_up`]).

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_render::{DisplayList, TargetSpec};
use viewer_confined::{Canceller, ConfinedError, Framed, Payload, Reopen, Resume, Resuming};
use viewer_core::{Command, DocumentId, Event, Find, PointerAction, Rendered, Selection};
use viewer_device::renderer::ReadBack;
use viewer_host::drawing::{DrawRequest, Drawing, Finished, PageLane, SETTLE};
use viewer_host::open_file::OpenFile;
use viewer_host::trace::{Topic, Trace};

mod annotating;
mod archiving;
mod arranging;
mod asking;
mod courier;
mod files;
mod filling;
mod heard;
mod left_unsaved;
mod media;
mod panels;
mod printing;
mod saving;
mod scripts;
mod settings;
mod speaking;
mod tabs;
#[cfg(test)]
mod tests;

use crate::host::pictures::ShowsPictures as _;
use courier::{Batch, Exchanged, Told};
use heard::Heard;

/// The one document this window holds.
const DOCUMENT: DocumentId = DocumentId(0);

/// How far one wheel notch moves the page, in device pixels: three text lines' worth, a documented
/// choice, since no clause states a distance.
const NOTCH: f32 = 48.0;

/// What the window says of a key whose act it does not carry out.
const NOT_IN_THIS_WINDOW: &str = "that key asks for something this confined window does not do: the \
                                  window that is not confined carries it";

/// How often the window looks at the courier and the drawing thread while either has work out.
///
/// The courier's answer also wakes the window directly ([`woken`]), so this is the guarantee
/// rather than the latency; the drawing thread has no wake of its own, and this is its poll.
const POLL: Duration = Duration::from_millis(8);

thread_local! {
    /// The windows a courier's wake looks at, on GTK's own thread: the wake is called on the
    /// courier's thread, where no `Rc` may go, so what crosses is a call to [`woken`].
    static WINDOWS: RefCell<Vec<Weak<RefCell<ConfinedWindow>>>> = const { RefCell::new(Vec::new()) };
}

/// What a courier's wake runs on GTK's thread: every confined window looks at what it was told.
fn woken() {
    let windows: Vec<_> = WINDOWS.with(|windows| {
        let mut windows = windows.borrow_mut();
        windows.retain(|window| window.strong_count() > 0);
        windows.iter().filter_map(Weak::upgrade).collect()
    });
    for window in windows {
        // A window already borrowed is inside a turn of its own, which looks on its way out.
        if let Ok(mut window) = window.try_borrow_mut() {
            window.look();
        }
    }
}

/// The wake a courier calls from its thread (ADR 4096: queued, never `invoke`d).
fn wake() {
    glib::idle_add_full(glib::Priority::DEFAULT, || {
        woken();
        glib::ControlFlow::Break
    });
}

/// One page's marks on their way to the drawing thread: `quorra-confined`'s `Draw`, for the
/// reason it gives — no viewer asked for these pixels, so there is nobody a `RenderToken` would
/// answer to: the worker recorded the page as [`Rendered::Listed`] when it shipped the marks (ADR
/// 0640).
#[derive(Debug, Clone)]
struct Draw {
    /// Which page, zero-based.
    page: usize,
    /// The marks, exactly as they crossed.
    list: Arc<DisplayList>,
    /// What the worker would have drawn into.
    target: TargetSpec,
    /// Which of the lists this window was sent of the page this one is, counted on this side:
    /// the viewer's own count stays with the worker. A list that crossed again as the same `Arc`
    /// (ADR 0725) keeps its number, and any other is a new picture to the device's lane.
    ink: u64,
}

impl DrawRequest for Draw {
    fn page(&self) -> usize {
        self.page
    }

    fn list(&self) -> &Arc<DisplayList> {
        &self.list
    }

    fn target(&self) -> TargetSpec {
        self.target
    }

    fn ink(&self) -> u64 {
        self.ink
    }
}

/// The graphics device for a confined window's marks, brought up on a thread of its own from the
/// moment it is made (ADR 5023).
///
/// Made by the caller before GTK, as the in-process window's lane is, so that the device's
/// bring-up overlaps GTK's own and the worker's start rather than following them.
#[derive(Debug)]
pub struct ConfinedDevice(ReadBack<Draw>);

impl ConfinedDevice {
    /// Starts the device's bring-up; nothing waits for it, and the first page offered before it is
    /// up waits in its queue or goes to the processor as its prediction says.
    ///
    /// Its wake is the couriers' (`wake`): a page read back is taken in on GTK's next turn.
    #[must_use]
    pub fn bring_up() -> Self {
        let mut lane = ReadBack::new(Some(viewer_device::Wake::new(wake)));
        lane.bring_up();
        Self(lane)
    }
}

/// What one page on the screen has come to on this side of the pipe.
#[derive(Debug)]
enum Content {
    /// Pixels to put up, at this offset from the page's origin in device pixels — `(0, 0)` for a
    /// whole page, the window's corner for a page the worker drew only as the window shows it.
    Pixels(Arc<viewer_core::PagePixels>, (f32, f32)),
    /// The marks are on the drawing thread, or queued behind another page's. The pair is the
    /// drawing's identity: a finished draw of another list or target is not this page's.
    Drawing(Arc<DisplayList>, TargetSpec),
    /// The reader stopped this page's drawing; it draws again when the view changes, which sends
    /// a new frame.
    Stopped,
    /// The page's marks could not be drawn, which is said once: the same marks are not drawn
    /// again for the next frame, since they would fail the same way.
    Refused,
}

/// One page of the frame the worker last sent.
#[derive(Debug)]
struct Slot {
    /// Which page, zero-based.
    page: usize,
    /// Where its top-left corner is in the viewport, in device pixels.
    origin: (f32, f32),
    /// The page's whole extent at this frame, in device pixels, whatever part of it `content` is.
    extent: (u32, u32),
    /// What is to be shown of it.
    content: Content,
    /// What was last shown of it, while `content` is not pixels.
    before: Option<Before>,
    /// The marks it was last drawn from, so an unchanged page across the pipe is not drawn again
    /// (ADR 0725's `Arc` identity), and their [`Draw::ink`].
    drawn_from: Option<(Arc<DisplayList>, TargetSpec, u64)>,
}

/// The last pixels a page had on the screen, kept while its marks are drawn again (ADR 10211).
///
/// A page that crosses as pixels has them when its frame arrives. One that crosses as marks has none
/// until this side has drawn them, and showed nothing for that long at every notch of a zoom. The
/// windows that hold the viewer themselves show the page's last frame until the next one lands,
/// scaled where the magnification moved (ADR 1843), and so does this one.
#[derive(Debug, Clone)]
struct Before {
    /// The pixels, and their corner's offset from the page's.
    pixels: Arc<viewer_core::PagePixels>,
    offset: (f32, f32),
    /// The page's whole extent when they were drawn.
    of: (u32, u32),
    /// The marks they were drawn from, where this side drew them.
    marks: Option<Arc<DisplayList>>,
}

impl Slot {
    /// What the page shows now: its own pixels, or the last it had while the next are drawn.
    ///
    /// **While a draw is out the last picture stands whatever changed**, an edit or a layer as much as
    /// a zoom: the screen has not caught up yet, as in every window. **Once no draw is coming it
    /// stands only as another size of the same marks.** A page whose drawing was stopped after a layer
    /// was switched off or its text taken out would otherwise go on showing what the document no
    /// longer says, and a page that could not be drawn shows nothing.
    fn shown(&self) -> Option<Before> {
        match &self.content {
            Content::Pixels(pixels, offset) => Some(Before {
                pixels: Arc::clone(pixels),
                offset: *offset,
                of: self.extent,
                marks: self
                    .drawn_from
                    .as_ref()
                    .map(|(list, _, _)| Arc::clone(list)),
            }),
            Content::Drawing(..) => self.before.clone(),
            Content::Stopped => self.before.clone().filter(|before| {
                before
                    .marks
                    .as_ref()
                    .zip(self.drawn_from.as_ref())
                    .is_some_and(|(were, (are, _, _))| Arc::ptr_eq(were, are))
            }),
            Content::Refused => None,
        }
    }
}

/// The worker as this window holds it: the courier's two ends and the kill.
#[derive(Debug)]
struct Worker {
    /// Where a batch goes.
    asks: Sender<Batch>,
    /// What comes back.
    told: Receiver<Told>,
    /// Told where a page's answer was taken, for the next to be sent (ADR 10620).
    read_waits: courier::ReadWaits,
    /// The kill the document cannot decline, from GTK's thread without waiting.
    canceller: Canceller,
    /// A batch is out and not yet answered.
    busy: bool,
    /// When the batch that is out went, which says how long the reader has waited for it.
    asked: Instant,
    /// Since when the reader has waited for a page the worker still reads, whatever it has answered
    /// meanwhile (ADR 10620).
    reading_since: Option<Instant>,
    /// The page the view was on then: another is waited for from its own turn.
    reading_page: Option<usize>,
    /// The note whose editor stands and whose window this worker is asked to open again, since the one
    /// that had it open is gone (ADR 10619).
    reopening: Option<pdf_syntax::ObjectId>,
}

impl Worker {
    /// Since when the reader has waited for this worker: for the page it reads, or for its answer.
    fn waits_since(&self) -> Option<Instant> {
        self.reading_since.or(self.busy.then_some(self.asked))
    }

    /// The worker answered with the view on `page`, and says whether it still reads what is shown there.
    /// The wait is the page's own: it begins anew where the page is another.
    fn reads(&mut self, reading: bool, page: Option<usize>) {
        let since = self.reading_since.filter(|_| self.reading_page == page);
        self.reading_since = reading.then(|| since.unwrap_or(self.asked));
        self.reading_page = page;
    }
}

/// The window as delivered: a page's own size, and no tools, which it has none of.
pub const DELIVERED: viewer_host::kept_settings::Delivered =
    viewer_host::kept_settings::Delivered {
        window_size: (800, 1000),
        tools: None,
    };

/// What the window is told at its start, besides the file.
#[derive(Debug, Clone)]
pub struct Confining {
    /// The reader's words — §12.8.1's anchors, §8.10.4's targets, §8.11.4.4's reader — which reach
    /// the worker as commands before the document (ADR 1580).
    pub reader: viewer_host::ReaderWords,
    /// The reader's levels over what a document restricts, for `Command::Restrict`.
    pub restrictions: viewer_core::RestrictionPolicy,
    /// The level a §12.6.4.8 link is handed to another program at (ADR 1155), as `--links` set
    /// it: the in-process window's, so a click on a link does the same in both (ADR 5102).
    pub links: viewer_host::Links,
    /// Annex O's fragment identifier the document was named with — the text after `#`, as it was
    /// written — which the worker's viewer follows on the first open (ADR 5103).
    pub fragment: Option<String>,
    /// The level a file a document names is opened at — §12.6.4.3's, §12.6.4.6's, §12.6.4.7's and
    /// §12.7.8's second PDF — as `--remote-documents` set it, the in-process window's (ADR 5190).
    pub remote_documents: viewer_host::RemoteDocuments,
    /// The level §12.7.6.4's import of a file beside the document is at (ADR 3991, ADR 5190).
    pub import_data: viewer_host::ImportedData,
    /// The level §12.6.4.6's launched file that is not a PDF is handed to this machine's own
    /// handler at, as `--launched-documents=` set it: the in-process window's (ADR 5302).
    pub launched_documents: viewer_host::LaunchedDocuments,
    /// The level §O.2.1's `ef` opens an embedded document at, in a tab of its own, as
    /// `--embedded-documents=` set it: the in-process window's (ADR 1331, ADR 5318).
    pub embedded_documents: viewer_host::EmbeddedDocuments,
    /// The level a request to a server is sent at, which Annex O.4's import named by a URL is
    /// fetched under, as `--submissions=` set it: the in-process window's (ADR 5303).
    pub submissions: viewer_host::Submissions,
    /// The level a print job that would leave out a mark is held at, as `--print-losses=` set
    /// it: the in-process window's (ADR 4797, ADR 5261).
    pub print_losses: viewer_host::printing::PrintLosses,
    /// The level a media clip is played here or handed to this machine's player at, as
    /// `--media-files=` set it: the in-process window's (ADR 3202, ADR 5334).
    pub media_files: viewer_host::MediaFiles,
}

/// The GTK window whose pages come from the confined worker.
#[derive(Debug)]
pub struct ConfinedWindow {
    /// Which file the worker has open: its path and name, the bytes a save is checked against and
    /// the password it opened with, all of which change together when a link's file has opened in
    /// its place (ADR 9567). A document that came out of another by §O.2.1's `ef` has the name
    /// beside its holder that `viewer_host::Named::embedded` gives it (ADR 5318).
    file: OpenFile,
    /// What the window was told at its start.
    confining: Confining,
    /// What `--trace` asked to hear.
    trace: Trace,
    /// The toplevel, which every document of its strip shares.
    window: gtk4::ApplicationWindow,
    /// The strip of documents this one is a tab of (ADR 5166).
    strip: Rc<tabs::Strip>,
    /// This document's page of the strip: the find bar over the pages.
    column: gtk4::Box,
    /// The panels beside the page (ADR 5189).
    side: panels::Side,
    /// The archival conversion this document asked for, run in `quorra-transform-worker` (ADR
    /// 5413). A tab's, as its worker is (ADR 5166): closing the tab ends it.
    converter: viewer_host::archiving::Converter,
    /// The imports named by a URL this window fetches, each on a thread of its own, made at the
    /// first (ADR 5303).
    fetches: Option<viewer_host::submit::Submitter>,
    /// Which file stands in this tab, by which an answer is known to be about one that has gone —
    /// a link's file in its place, or a worker started afresh (ADR 9837).
    files: viewer_host::asker::Files,
    /// The area the pages are over, which takes the pointer and shows its cursor.
    area: gtk4::DrawingArea,
    /// The pages, placed at their origins.
    fixed: gtk4::Fixed,
    /// The overlay the pages, the controls, the popups and the chrome are stacked in.
    overlay: gtk4::Overlay,
    /// §12.7's controls over the page, built from the worker's `Query::Fields` (ADR 5141).
    placed: Vec<crate::controls::Placed>,
    /// Where each control stands in the overlay this exchange.
    positions: filling::Positions,
    /// Held while a value is written back into a control, so that it is not sent again.
    suppress: Rc<Cell<bool>>,
    /// The paths typed into §12.7.5.3's file-select controls, read at their commit (ADR 3041).
    typed_paths: viewer_host::TypedPaths,
    /// The choice field whose list the worker granted, until the list is shown (ADR 2791).
    list_granted: Option<pdf_model::view::QualifiedName>,
    /// The keys the worker's viewer was last told, for a script's event (ADR 1762).
    keys_told: pdf_model::view::Keys,
    /// The layer §12.5.6.14's windows are put in, which takes no pointer (ADR 5142).
    popups: gtk4::Fixed,
    /// The windows the worker last said are open, as placed.
    popups_shown: Vec<viewer_core::PopupWindow>,
    /// Those windows as put in [`Self::popups`], whose labels say where a press on a note's text is.
    popups_put: Vec<crate::host::PlacedPopup>,
    /// A note's text being typed, in its window's place (ADR 5165).
    note_editor: Option<crate::host::NoteEditor>,
    /// The note a press opened an editor on: the drag and the release of that press go no further.
    pressed_a_note: Option<pdf_syntax::ObjectId>,
    /// The primary button on the controls placed over the page (ADR 5165).
    on_a_control: crate::controls::OnAControl,
    /// Whether the worker's document holds an edit no save has written, as `Event::Dirty` last
    /// said, or lost one with its worker (ADR 9568).
    edits: viewer_host::unsaved::Edits,
    /// The editing commands sent for the document, which a worker that replaces a dead one is sent
    /// again (ADR 9821).
    kept: viewer_host::kept_edits::KeptEdits,
    /// The list of what is not saved, for after a crash (ADR 10983), and the timer it is looked at by.
    left: viewer_host::left_unsaved::ByQuestion,
    looks_at_the_list: Option<glib::SourceId>,
    /// Where the next save goes, a place the person chose for a copy.
    copy_to: Option<std::path::PathBuf>,
    /// Whether the document's report and its open sequence are still owed, which its first frame on
    /// the screen asks for (ADRs 1044, 1602).
    report_due: viewer_host::report::Due,
    /// One picture per page shown, reused across frames.
    pictures: Vec<gtk4::Picture>,
    /// The textures those widgets show, each kept until its pixels change (ADR 10122).
    textures: crate::page::Textures,
    /// The frame, page by page.
    slots: Vec<Slot>,
    /// The interruptible drawing thread for pages that crossed as marks (ADR 0650), and for the
    /// pages the device's lane hands back.
    drawing: Drawing<Draw>,
    /// The graphics device, offered each page's marks first (ADR 5023); `None` for a window told to
    /// draw on the processor.
    lane: Option<ReadBack<Draw>>,
    /// How many lists of any page this window has been sent: the last [`Draw::ink`] given.
    inks: u64,
    /// The worker, while there is one.
    worker: Option<Worker>,
    /// What the reader did while a batch was out, sent as the next batch.
    held: Vec<Command>,
    /// The fields the batch that is out gives a value to, whose answer is not heard yet: their
    /// controls show what the person did and `heard` what the field held before (ADR 9749).
    changed_in_the_batch: Vec<pdf_model::view::QualifiedName>,
    /// The note the batch that is out gives words to, for the same reason (ADR 10546): one, since
    /// a window has one editor.
    note_in_the_batch: Option<pdf_syntax::ObjectId>,
    /// How many restarts in a row a breach is worth, and the view each goes back to.
    resuming: Resuming,
    /// Why the window takes no more commands, once it does not.
    stopped: Option<String>,
    /// The viewport in device pixels and the scale, once GTK has sized it.
    viewport: Option<(u32, u32, f32)>,
    /// The page the worker's viewer is on, with §12.4.2's label and the count.
    at: Option<(usize, Option<String>, usize)>,
    /// What the worker's viewer asked for that this window does not yet serve, each said once.
    unserved: BTreeSet<&'static str>,
    /// The dialogue of the question a document's script is waiting on, where one is up (ADR 5398).
    script_dialogue: scripts::ScriptDialogue,
    /// What the worker answered with the last exchange: the viewer this window asks (ADR 5069).
    heard: Heard,
    /// §7.6.4.1's attempts, counted as every window counts them (ADR 5103).
    asking: viewer_host::password::Asking,
    /// §7.6.4.1's prompt, while it is up.
    prompt: Option<gtk4::Window>,
    /// The shapes the chrome layer draws over the pages, from [`Self::heard`].
    chrome: Rc<RefCell<crate::host::Chrome>>,
    /// The layer they are drawn in.
    chrome_layer: gtk4::DrawingArea,
    /// The find bar and its entry.
    find: (gtk4::SearchBar, gtk4::SearchEntry),
    /// What the find bar is looking for; the courier asks the page's places of it each exchange.
    needle: String,
    /// The steps of the search that is running; while pages are left the window asks for the next
    /// after each one.
    steps: viewer_host::finding::Steps,
    /// How many dialogues the document has put since the person last did something in it.
    in_a_row: viewer_host::question_queue::InARow,
    /// Whether this window has said yet that turning the view leaves the file as it is.
    turn_note: viewer_host::TurnNote,
    /// The answers are owed again without a command — the needle changed while nothing was out.
    reask: bool,
    /// Where the pointer last was over the pages, in device pixels of the viewport: the point
    /// each batch asks the positional questions about (ADR 5101). `None` once it has left.
    pointer: Option<(f32, f32)>,
    /// `e`'s mode: the annotation a person holds to delete, move or resize (ADR 8397).
    arranging: arranging::Arranging,
    /// §14.7's structure on AT-SPI, through the in-process window's bridge (ADR 5214).
    speaking: speaking::Speaking,
    /// What the cursor shows the pointer is over, as last set.
    under: viewer_host::Under,
    /// The last sentence the window said, which a test reads.
    said: Option<String>,
    /// The poll, while the courier or the drawing thread has work out.
    poll: Option<glib::SourceId>,
    /// The sentence the title carries about a long draw or a stopped one.
    drawing_said: Option<String>,
    /// Whether the document's signatures are still being checked, which the title names
    /// (ADR 10232).
    checking: bool,
    /// §12.5.1's tab walk was sent and where it came to is not yet answered.
    walked: bool,
    /// How many pages have crossed as pixels and as marks, in that order: what the window tests
    /// read to know both of ADR 0607's arms were taken.
    crossed: [usize; 2],
    /// How many bytes of pages have crossed, the few that name an unchanged one included: the count
    /// the window tests judge a scroll by (ADR 10210).
    bytes: usize,
    /// How many pages the device's lane drew and handed back: what the device test reads.
    on_the_device: usize,
    /// How many workers this window has started.
    workers: usize,
    /// How many draws came back by their interrupt rather than with a picture: what the abort
    /// test reads to know the interrupt, and not the draw's end, took the thread back.
    interrupted: usize,
    /// Every sentence of every report printed, which a test counts.
    #[cfg(test)]
    reported: Vec<String>,
    /// The print job running through the worker, from its grant to its end (ADR 5261).
    print: Option<printing::PrintJob>,
    /// Whether a grant runs GTK's print dialogue, or a test drives the job's signals itself
    /// (ADR 5261).
    print_dialogue: printing::Dialogue,
    /// §13.3's sounds this document plays, and nothing — no thread, worker or helper — until the
    /// first (ADR 5334).
    sounds: viewer_host::sound::Sounds,
    /// The desktop portal's calls a clip handed over is out on, whose failures are said at a look.
    portal_calls: viewer_host::policy::PortalCalls,
    /// A clip's pictures and §13.4's posters, decoded by `pdf-media-worker` in its confinement
    /// and nothing — no thread or worker — until the first (ADR 5357).
    clips: viewer_host::video::Pictures,
    /// The widgets they are held up in, over the pages and in a media window: the in-process
    /// window's (ADR 5357).
    shown: crate::host::pictures::HeldUp,
    /// The annotations the last batch asked `Query::Screen` of (ADR 5357).
    screens_asked: Vec<pdf_syntax::ObjectId>,
    /// This window, weakly, for the callbacks it installs.
    me: Weak<RefCell<Self>>,
}

/// The area the pages are drawn in: all the room there is, and the keyboard's.
fn page_area() -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_focusable(true);
    area
}

/// What the form's controls stand on over the page, which a press beside them goes through.
fn controls_layer() -> gtk4::Fixed {
    let fixed = gtk4::Fixed::new();
    fixed.set_can_target(false);
    fixed
}

/// The layer §12.5.6.14's windows are put in: over the pages, taking no click where none stands.
fn popups_layer() -> gtk4::Fixed {
    let popups = gtk4::Fixed::new();
    popups.set_can_target(false);
    popups.set_overflow(gtk4::Overflow::Hidden);
    popups
}

impl ConfinedWindow {
    /// Opens `path` in a confined worker and a window on it.
    ///
    /// The worker is started on the courier's thread at once, before GTK has sized the window:
    /// it is told there is no viewport yet, so page one is interpreted without being drawn at a
    /// size nobody asked for, and the first `Resize` then reaches the page's marks. `device` is
    /// the graphics device marks are offered to first, and `None` draws them all on the processor.
    /// The window is a strip of one tab; another document opens beside it (`tabs`, ADR 5166).
    #[must_use]
    pub fn open(
        app: &gtk4::Application,
        path: &Path,
        confining: Confining,
        device: Option<ConfinedDevice>,
        trace: Trace,
    ) -> Rc<RefCell<Self>> {
        let fragment = confining.fragment.clone();
        let strip = tabs::Strip::new(app, confining, trace);
        *strip.spare.borrow_mut() = device.map(|device| device.0);
        let this = strip.open(path, fragment, false);
        strip.window.present();
        this.borrow().area.grab_focus();
        this
    }

    /// Keeps what the person changes where `keeper` says, and tells what reading it left to say.
    pub fn keeps_in(&mut self, mut keeper: viewer_host::kept_settings::Keeper) {
        for owed in keeper.owed() {
            self.say(&owed);
        }
        self.left.shelf = keeper.shelf(crate::CODEC);
        *self.strip.keeper.borrow_mut() = keeper;
    }

    /// Documents named after the first, each opened in a worker and a tab of its own behind it
    /// once its first page is on the screen (ADRs 1275, 5166).
    pub fn open_behind(&self, named: Vec<viewer_host::Named>) {
        self.strip.open_behind(named);
    }

    /// Another document beside this one, in front, in a worker and a tab of its own (ADR 5166):
    /// what Ctrl+O's chooser opens.
    #[must_use]
    pub fn open_beside(&self, path: &Path) -> Rc<RefCell<Self>> {
        self.strip.open(path, None, false)
    }

    /// One document of `strip`, in a worker of its own started at once; its page of the strip is
    /// [`Self::column`], which the strip puts in a tab. The device's lane is the strip's to give.
    fn in_a_tab(
        strip: &Rc<tabs::Strip>,
        path: &Path,
        embedded: Option<Arc<[u8]>>,
        confining: Confining,
        trace: Trace,
    ) -> Rc<RefCell<Self>> {
        let area = page_area();
        let fixed = controls_layer();
        let chrome = Rc::new(RefCell::new(crate::host::Chrome::default()));
        let chrome_layer = crate::host::chrome_layer(&chrome);
        let popups = popups_layer();
        let overlay = stacked(&area, &fixed, &popups, &chrome_layer);
        let positions = filling::placed_in(&overlay);
        let find = crate::host::find_bar_without_a_list();
        let mut side = panels::Side::new();
        let column = one_under_the_other(&find.0, &side.beside(&overlay));
        let this = Rc::new_cyclic(|me| {
            RefCell::new(Self {
                file: OpenFile::at(path.to_owned(), embedded),
                confining,
                trace,
                window: strip.window.clone(),
                strip: Rc::clone(strip),
                column: column.clone(),
                side,
                area: area.clone(),
                fixed,
                overlay: overlay.clone(),
                placed: Vec::new(),
                positions,
                suppress: Rc::new(Cell::new(false)),
                typed_paths: viewer_host::TypedPaths::default(),
                list_granted: None,
                keys_told: pdf_model::view::Keys::default(),
                popups,
                popups_shown: Vec::new(),
                popups_put: Vec::new(),
                note_editor: None,
                pressed_a_note: None,
                on_a_control: crate::controls::OnAControl::default(),
                edits: viewer_host::unsaved::Edits::default(),
                kept: viewer_host::kept_edits::KeptEdits::default(),
                left: left_unsaved::of(strip),
                looks_at_the_list: None,
                copy_to: None,
                report_due: viewer_host::report::Due::default(),
                pictures: Vec::new(),
                textures: crate::page::Textures::default(),
                slots: Vec::new(),
                drawing: Drawing::new(),
                lane: None,
                inks: 0,
                worker: None,
                held: Vec::new(),
                changed_in_the_batch: Vec::new(),
                note_in_the_batch: None,
                resuming: Resuming::new(),
                stopped: None,
                viewport: None,
                at: None,
                unserved: BTreeSet::new(),
                script_dialogue: None,
                fetches: None,
                files: viewer_host::asker::Files::default(),
                converter: viewer_host::archiving::Converter::new(),
                heard: Heard::default(),
                asking: viewer_host::password::Asking::new(),
                prompt: None,
                chrome,
                chrome_layer,
                find,
                needle: String::new(),
                steps: viewer_host::finding::Steps::default(),
                in_a_row: viewer_host::question_queue::InARow::default(),
                turn_note: viewer_host::TurnNote::default(),
                reask: false,
                pointer: None,
                arranging: arranging::Arranging::default(),
                speaking: speaking::Speaking::default(),
                under: viewer_host::Under::Nothing,
                said: None,
                poll: None,
                drawing_said: None,
                checking: false,
                walked: false,
                crossed: [0, 0],
                bytes: 0,
                on_the_device: 0,
                workers: 0,
                interrupted: 0,
                #[cfg(test)]
                reported: Vec::new(),
                print: None,
                print_dialogue: printing::Dialogue::Run,
                sounds: media::sounds(),
                portal_calls: viewer_host::policy::PortalCalls::new(),
                clips: viewer_host::video::Pictures::default(),
                shown: crate::host::pictures::HeldUp::default(),
                screens_asked: Vec::new(),
                me: me.clone(),
            })
        });
        WINDOWS.with(|windows| windows.borrow_mut().push(Rc::downgrade(&this)));
        this.borrow_mut().start_worker(None);
        Self::connect(&this, &area);
        this
    }

    /// The window's signals, each holding the window weakly.
    fn connect(this: &Rc<RefCell<Self>>, area: &gtk4::DrawingArea) {
        // Whether the window has the keyboard, which a screen reader follows (ADR 1565).
        let me = Rc::downgrade(this);
        let window = this.borrow().window.clone();
        window.connect_is_active_notify(move |window| {
            if let Some(this) = me.upgrade()
                && let Ok(mut this) = this.try_borrow_mut()
            {
                this.window_focused(window.is_active());
            }
        });
        let me = Rc::downgrade(this);
        area.connect_resize(move |area, width, height| {
            if let Some(this) = me.upgrade() {
                let scale = crate::host::surface_scale(area);
                this.borrow_mut().resized(width, height, scale);
            }
        });
        let wheel = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
        let me = Rc::downgrade(this);
        wheel.connect_scroll(move |_, dx, dy| {
            if let Some(this) = me.upgrade() {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a wheel's delta is a handful of notches"
                )]
                let by = (dx as f32 * NOTCH, dy as f32 * NOTCH);
                let mut this = this.borrow_mut();
                // Over a picture that overflows its rectangle, the travel is the picture's (ADR
                // 3901, ADR 5357).
                let over = this.pointer;
                if !over.is_some_and(|at| this.scroll_the_picture(at, by)) {
                    this.dispatch(Command::Scroll { dx: by.0, dy: by.1 });
                }
            }
            glib::Propagation::Stop
        });
        area.add_controller(wheel);
        Self::connect_the_pointer(this, area);
        filling::connect_the_controls_presses(this);
        let (bar, entry) = this.borrow().find.clone();
        let me = Rc::downgrade(this);
        entry.connect_search_changed(move |entry| {
            if let Some(this) = me.upgrade() {
                this.borrow_mut().retype(entry.text().to_string());
            }
        });
        let me = Rc::downgrade(this);
        entry.connect_activate(move |_| {
            if let Some(this) = me.upgrade() {
                let mut this = this.borrow_mut();
                this.read_the_find_bar();
                this.find_next(false);
            }
        });
        let me = Rc::downgrade(this);
        bar.connect_search_mode_enabled_notify(move |bar| {
            if let Some(this) = me.upgrade()
                && !bar.is_search_mode()
            {
                this.borrow_mut().stop_finding();
            }
        });
    }

    /// The pointer over the page area: a move and an arrival as [`PointerAction::Moved`], for
    /// §12.5.5's rollover appearances as much as for the cursor, and the primary button's drag
    /// as a press, its steps and a release — the in-process window's gestures (ADR 5101).
    fn connect_the_pointer(this: &Rc<RefCell<Self>>, area: &gtk4::DrawingArea) {
        let motion = gtk4::EventControllerMotion::new();
        let me = Rc::downgrade(this);
        motion.connect_motion(move |_, x, y| {
            if let Some(this) = me.upgrade() {
                this.borrow_mut().pointer(x, y, PointerAction::Moved);
            }
        });
        let me = Rc::downgrade(this);
        motion.connect_enter(move |_, x, y| {
            // An arrival can come while the window is borrowed, as a leave can: a note's editor this
            // window takes down leaves the pointer over the page under it, and GTK says so at once.
            if let Some(this) = me.upgrade()
                && let Ok(mut this) = this.try_borrow_mut()
            {
                this.pointer(x, y, PointerAction::Moved);
            }
        });
        let me = Rc::downgrade(this);
        motion.connect_leave(move |_| {
            // A leave can arrive while the window is borrowed: a modal question this window puts
            // up inside a callback takes the pointer, and GTK says so at once. The pointer is
            // then over that question, and the next move over the pages says where it is again.
            if let Some(this) = me.upgrade()
                && let Ok(mut this) = this.try_borrow_mut()
            {
                this.left();
            }
        });
        area.add_controller(motion);
        let drag = gtk4::GestureDrag::new();
        let me = Rc::downgrade(this);
        drag.connect_drag_begin(move |_, x, y| {
            if let Some(this) = me.upgrade() {
                this.borrow_mut().pointer(x, y, PointerAction::Pressed);
            }
        });
        let me = Rc::downgrade(this);
        drag.connect_drag_update(move |gesture, dx, dy| {
            if let (Some(this), Some((x, y))) = (me.upgrade(), gesture.start_point()) {
                this.borrow_mut()
                    .pointer(x + dx, y + dy, PointerAction::Dragged);
            }
        });
        let me = Rc::downgrade(this);
        drag.connect_drag_end(move |gesture, dx, dy| {
            if let (Some(this), Some((x, y))) = (me.upgrade(), gesture.start_point()) {
                this.borrow_mut()
                    .pointer(x + dx, y + dy, PointerAction::Released);
            }
        });
        area.add_controller(drag);
        Self::offer_files(this, area);
    }

    /// The commands that open the document in a new worker: the reader's words and levels first,
    /// because a policy applied halfway through is not a policy, then the open itself — with the
    /// password the document was opened with, and with Annex O's fragment only where this is not
    /// a restart, which goes back to the reader's view instead.
    fn opening(&mut self, restart: bool) -> Result<Vec<Command>, String> {
        let bytes = self
            .file
            .for_a_new_worker()
            .map_err(|problem| self.cannot_open(&problem))?;
        let supply = self.confining.reader.commands();
        for refusal in &supply.refused {
            viewer_host::say!("note: {refusal}");
        }
        let (width, height, scale) = self.viewport.unwrap_or((0, 0, 1.0));
        let mut opening = vec![Command::Resize {
            width,
            height,
            scale,
        }];
        opening.extend(supply.commands);
        opening.push(Command::Restrict(viewer_core::RestrictionScope::Window(
            self.confining.restrictions,
        )));
        // §13.2.2's viability is judged for the player a clip reaches, so the worker's viewer is
        // told before the document whether this window plays a sound itself (ADR 3417, ADR 5334).
        let hearing = self.sounds.hearing();
        opening.push(Command::PlaysHere(hearing.plays_here()));
        // And whether it shows a clip's pictures itself, in a window of their own where a
        // rendition asks for one, as the in-process GTK window does (ADRs 3545, 3587, 5357).
        opening.push(Command::ShowsVideoHere(hearing.shows_video()));
        opening.push(Command::OpensMediaWindows(hearing.media_windows()));
        opening.push(Command::Open {
            id: DOCUMENT,
            bytes,
            password: self.file.password(),
            fragment: if restart {
                None
            } else {
                self.confining.fragment.clone()
            },
        });
        Ok(opening)
    }

    /// The sentence for a file this side could not open for the worker, which is its to open and
    /// never to parse.
    fn cannot_open(&self, problem: &std::io::Error) -> String {
        format!("cannot open {}: {problem}", self.file.path().display())
    }

    /// What the prompt was answered with: the file it was about opened again in the same worker
    /// with the password inside `Command::Open` (ADR 0718's direction), or the decline said.
    fn password_supplied(&mut self, typed: Option<viewer_core::Secret>) {
        self.prompt = None;
        let typed = typed.map_or(viewer_host::password::Supplied::Cancelled, |typed| {
            viewer_host::password::supplied(typed)
        });
        let viewer_host::password::Supplied::Open(password) = typed else {
            self.password_declined(viewer_host::password::CANCELLED);
            return;
        };
        // Annex O's fragment named a place in the tab's own file, and a link's file has the place
        // the link named, which the worker's viewer holds.
        let fragment = (!self.file.prompts_for_an_offer())
            .then(|| self.confining.fragment.clone())
            .flatten();
        match self.file.retried(&password) {
            Ok(bytes) => self.dispatch(Command::Open {
                id: DOCUMENT,
                bytes,
                password: Some(password),
                fragment,
            }),
            Err(problem) => {
                let said = self.cannot_open(&problem);
                if self.file.is_open() {
                    self.password_declined(&said);
                } else {
                    self.stop(said);
                }
            }
        }
    }

    /// No password was given, which `why` says: a file a link named is declined to the worker that
    /// holds it for one (ADR 1345), and the next prompt is about another file, so its attempts are
    /// counted from none.
    fn password_declined(&mut self, why: &str) {
        self.say(why);
        if let Some(purpose) = self.file.declined() {
            self.asking = viewer_host::password::Asking::new();
            self.not_supplied(purpose);
        }
    }

    /// Starts a worker on a courier of its own, opening the document in it, and going back to
    /// `reopen`'s view where this is a restart.
    fn start_worker(&mut self, reopen: Option<Reopen>) {
        let mut opening = match self.opening(reopen.is_some()) {
            Ok(opening) => opening,
            Err(problem) => {
                self.stop(problem);
                return;
            }
        };
        if let Some(reopen) = reopen {
            // What the person did is made again in the file they did it to and in no other, and
            // what they did meanwhile goes the same way.
            let held = &mut self.held;
            let handed = self
                .kept
                .handed_again(self.file.is_the_same_again(), |goes| {
                    held.extract_if(.., |held| goes.takes(held)).collect()
                });
            if let Some(said) = handed.said {
                self.say(&said);
            }
            if handed.lost {
                self.edits_lost();
            }
            // Ahead of the view, which may be of a page the opening scripts first ran without.
            let presented = self.report_due.reopening(handed.same);
            opening.extend(self.kept.reopened(DOCUMENT, presented));
            // The view the reader was at, as the dead worker's viewer answered it — never the
            // command that killed it, which was in the batch that did not come back.
            opening.push(Command::View(handed.view.unwrap_or(reopen.view)));
            // The dead worker's questions went with its viewer, and the new one's numbers begin
            // again: what stands on the screen is about the file as that worker held it.
            self.follow_the_file(&Event::Closed(DOCUMENT));
        }
        // Nothing answers a dead worker's batch. The changes it carried are the kept list's to give the
        // new one, and the controls wait for them there (`KeptEdits::fields_owed`).
        self.changed_in_the_batch.clear();
        self.note_in_the_batch = None;
        let canceller = Canceller::new();
        let (asks, asked) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        let read_waits = courier::ReadWaits::default();
        self.screens_asked = self.screens_held_up();
        self.kept.sending(&opening);
        let opening = Batch {
            commands: opening,
            needle: self.needle.clone(),
            pointer: self.pointer,
            screens: self.screens_asked.clone(),
            holding: self.holding(),
            free_texts: Vec::new(),
            attachments: false,
            dirty: false,
            panels: Vec::new(),
            reading: false,
            place_of: None,
            // Asked once page one is on the screen, never in front of it (ADR 5317).
            presentation: false,
            printing: None,
            // The rows still wanted are asked with the batch after the opening, which has a page.
            miniatures: Vec::new(),
            previews: Vec::new(),
        };
        let tell = (tell, read_waits.clone());
        if let Err(problem) = courier::start(canceller.clone(), opening, asked, tell, wake) {
            self.stop(format!(
                "cannot start the confined viewer's thread: {problem}"
            ));
            return;
        }
        self.workers = self.workers.saturating_add(1);
        self.worker = Some(Worker {
            asks,
            told,
            read_waits,
            canceller,
            busy: true,
            asked: Instant::now(),
            reading_since: None,
            reading_page: None,
            reopening: None,
        });
        self.keep_polling();
    }

    /// The viewport GTK gave the page area, in logical pixels at `scale`.
    fn resized(&mut self, width: i32, height: i32, scale: f64) {
        let device = |logical: i32| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a widget's extent times its scale is a positive screen size"
            )]
            let pixels = (f64::from(logical.max(1)) * scale).round() as u32;
            pixels
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale is a small ratio"
        )]
        let viewport = (device(width), device(height), scale as f32);
        if self.viewport == Some(viewport) {
            return;
        }
        self.viewport = Some(viewport);
        // Until a page is up, no person had a part in the size.
        if self.pictures.is_empty() {
            self.strip.takes_the_size();
        }
        self.dispatch(Command::Resize {
            width: viewport.0,
            height: viewport.1,
            scale: viewport.2,
        });
    }

    /// One command for the worker: sent at once where nothing is out, held behind the batch that
    /// is otherwise — the newest viewport only, since an older one is a size nobody will see.
    pub(crate) fn dispatch(&mut self, command: Command) {
        if let Some(stopped) = &self.stopped {
            viewer_host::say!("note: not sent, because {stopped}");
            return;
        }
        if let Some(note) = self.turn_note.owed(&command) {
            self.say(note);
        }
        // A key held down goes on being the one act it was, whatever it asks for each time.
        if viewer_host::question_queue::is_the_persons(&command)
            && !crate::host::pressed_at::repeats()
        {
            self.in_a_row.acted();
        }
        let Some(command) = self.kept.goes_first(command) else {
            self.send_held();
            return;
        };
        if matches!(command, Command::Resize { .. }) {
            self.held
                .retain(|held| !matches!(held, Command::Resize { .. }));
        }
        // A move or a drag step behind another of its kind replaces it: the pointer's newest
        // place is the one the reader is at, and the viewer reads a drag from its press to its
        // latest point. Only the last held command, so a press or a release is never passed over.
        if let (
            Command::Pointer {
                action: newest @ (PointerAction::Moved | PointerAction::Dragged),
                ..
            },
            Some(Command::Pointer { action: held, .. }),
        ) = (&command, self.held.last())
            && newest == held
        {
            self.held.pop();
        }
        // A command the tree follows asks for it again with the batch it goes out in, as the
        // in-process window forgets what it spoke (ADR 0623).
        // Nobody listening, what was spoken is out of date for whoever attends next (ADR 8568).
        if self.speaking.is_up() && viewer_accessibility::republishes(&command) {
            if self.listened_to() {
                self.speaking.wanted = true;
            } else {
                self.speaking.spoken = None;
            }
        }
        self.held.push(command);
        self.send_held();
    }

    /// Sends what is held, if the worker is free to take it.
    fn send_held(&mut self) {
        let screens = self.screens_held_up();
        let holding = self.holding();
        let mut free_texts = self.free_texts_asked();
        let pointer = self.asked_point();
        let listened = self.listened_to();
        let Some(worker) = self.worker.as_mut() else {
            return;
        };
        let restoring = self.kept.is_restoring();
        if worker.busy || (self.held.is_empty() && !self.reask && !restoring) {
            return;
        }
        // The edits a dead worker was sent go to the new one before what was done since.
        let again = if restoring {
            self.kept.next_exchange(
                DOCUMENT,
                self.confining.restrictions,
                viewer_core::RestrictionOverride::NONE,
            )
        } else {
            None
        };
        self.reask = false;
        let making_again = again.is_some();
        let commands = if let Some(again) = again {
            again
        } else {
            let commands = next_batch(&self.file, &mut self.held);
            left_unsaved::hide_what_is_hidden(&mut self.kept, &self.heard, &commands);
            self.kept.sending(&commands);
            self.steps.sent(&commands);
            commands
        };
        if let Some(last) = commands.last() {
            self.file.sent(last);
        }
        // What a gesture waits for is asked behind everything done before it: an answer beside a
        // command still held would say what the page was before that command.
        let caught_up = !making_again && self.held.is_empty();
        if !caught_up {
            self.reask |= !free_texts.is_empty() || self.arranging.typing.removal_owed;
            free_texts.clear();
        }
        // Asked in the exchange that carries the change, so that the answer is of the document after it.
        if self.side.notebook.is_visible() && commands.iter().any(viewer_host::about::may_move) {
            self.side.wanted.owe(viewer_host::Tab::Document);
        }
        self.changed_in_the_batch = commands
            .iter()
            .filter_map(viewer_host::loading::field_changed_by)
            .cloned()
            .collect();
        self.note_in_the_batch = commands
            .iter()
            .rev()
            .find_map(viewer_host::loading::note_changed_by);
        let batch = Batch {
            commands,
            needle: self.needle.clone(),
            pointer,
            dirty: self.edits.unsaved(),
            panels: self.side.wanted.take(),
            reading: std::mem::take(&mut self.speaking.wanted),
            place_of: self
                .at
                .as_ref()
                .map(|(page, _, _)| *page)
                .filter(|_| listened),
            presentation: self.side.opening.send(),
            printing: self.print.as_mut().and_then(|job| job.asking.take()),
            miniatures: self.side.wanted_pages.iter().copied().collect(),
            previews: self.side.wanted_previews.borrow().iter().cloned().collect(),
            screens: screens.clone(),
            holding,
            free_texts,
            attachments: caught_up && self.arranging.typing.removal_owed,
        };
        if worker.asks.send(batch).is_err() {
            // The courier has ended; what it said on the way out is in `told`, and `look` takes it.
            return;
        }
        worker.busy = true;
        worker.asked = Instant::now();
        self.screens_asked = screens;
        self.keep_polling();
    }

    /// What a key means here; `true` where it was taken. The strip gives the front document every
    /// key its own three rows do not take ([`tabs::Strip`]).
    fn pressed(&mut self, key: gtk4::gdk::Key, modifiers: gtk4::gdk::ModifierType) -> bool {
        use gtk4::gdk::Key;
        if !crate::host::pressed_at::repeats() {
            self.in_a_row.acted();
        }
        // A print job holds every key but the one that stops it (ADR 4351, ADR 5261), and so does a
        // synchronous movie or sound (ADRs 3343, 3853, 5357).
        if let Some(held) = self.keys_held_by()
            && key != Key::Escape
        {
            self.say(held);
            return true;
        }
        let held = crate::host::modifiers(modifiers);
        // What is running or held here takes its key first, as in the in-process window.
        let taken = match key {
            Key::Escape if !held.ctrl && !held.alt => self.escape_ends_something(held.shift),
            // A clip held at its start or paused shows again before the key turns the page (ADR
            // 3545).
            Key::space if !held.ctrl && !held.alt => self.resume_the_clip(),
            // This window's own key, which the shared table binds to nothing.
            Key::q if !held.ctrl && !held.alt => {
                self.window.close();
                true
            }
            _ => false,
        };
        if taken {
            return true;
        }
        let Some(stated) = crate::host::key_pressed(key) else {
            return false;
        };
        // This window runs no presentation, so a key is always one of a window being read in.
        let reading = viewer_host::Mode::Reading;
        match viewer_host::meaning(crate::host::SYSTEM, stated, held, reading, self.waiting()) {
            Some(viewer_host::Meaning::Send(Command::Save)) => self.save(),
            Some(viewer_host::Meaning::Send(command @ Command::Focused(_))) => {
                self.walked = true;
                self.dispatch(command);
                // GTK moves its own focus on the same key, and `follow_the_walk` corrects it once
                // the worker has said where the walk came to.
                return false;
            }
            Some(viewer_host::Meaning::Send(command)) => self.dispatch(command),
            Some(viewer_host::Meaning::Window(act)) => return self.window_act(act),
            None => return false,
        }
        true
    }

    /// Escape, where something it ends is running or held: a conversion, with Shift (ADR 5413);
    /// the annotation held (ADR 8397); a page drawing for the printer, the worker kept (ADR 4127);
    /// or a sound and a clip's pictures (ADRs 3329, 3545, 5357).
    fn escape_ends_something(&mut self, shift: bool) -> bool {
        if shift && self.stop_archiving() {
            return true;
        }
        if self.let_go() {
            self.say("the page's annotations are let go");
            return true;
        }
        self.stop_the_printing() || self.stop_the_clip()
    }

    /// The half of the shared table that is a window's rather than the document's; whether the key
    /// was taken.
    ///
    /// **Matched with no catch-all arm**, so that a binding added to `viewer_host::keys` fails to
    /// compile here as in every other window. An act this window does not carry out is said by
    /// name rather than passed over (ADR 9748).
    fn window_act(&mut self, act: viewer_host::WindowAct) -> bool {
        use viewer_host::WindowAct;
        match act {
            WindowAct::ScrollBy(by) => {
                let scale = self.viewport.map_or(1.0, |viewport| viewport.2);
                self.dispatch(viewer_host::scroll_by(by, scale));
            }
            WindowAct::Copy => self.copy(),
            WindowAct::Find => self.show_the_find_bar(),
            WindowAct::FindAgain { backward } => {
                self.read_the_find_bar();
                // With nothing typed there is nothing to look for again, so the bar asks what.
                if self.needle.is_empty() {
                    self.show_the_find_bar();
                } else {
                    self.find_next(backward);
                }
            }
            WindowAct::Panel => self.toggle_panels(),
            WindowAct::ShowPanel(tab) => self.show_the_panel(tab),
            WindowAct::Print => self.ask_to_print(),
            WindowAct::Archive => self.archive_key(false),
            WindowAct::ChooseArchive => self.archive_key(true),
            // `escape_ends_something` has found no conversion to stop, so the key is Escape's own.
            WindowAct::StopArchive => self.dispatch(Command::Select(Selection::None)),
            WindowAct::FreeText => self.toggle_free_text(),
            WindowAct::Arrange => self.toggle_arranging(),
            WindowAct::DeleteHeld => self.delete_held(),
            WindowAct::Files(files) => self.ask_for_files(files),
            WindowAct::SaveCopy => self.ask_for_a_copy(),
            WindowAct::AbortDrawing => self.abort(),
            // The strip's own rows, which it takes before a document is given the key.
            WindowAct::NextDocument | WindowAct::CloseDocument | WindowAct::OpenDocument => {
                return false;
            }
            WindowAct::Preferences => self.put_up_the_settings(),
            WindowAct::Restrictions
            | WindowAct::ShowChanges
            | WindowAct::MakeSmaller
            | WindowAct::CleanCopy
            | WindowAct::LockedCopy
            | WindowAct::CopyForPeople
            | WindowAct::UnlockedCopy
            | WindowAct::EarlierStates
            | WindowAct::Remembered(_)
            | WindowAct::ChoosePages(_)
            | WindowAct::AllPages
            | WindowAct::Notices
            | WindowAct::FindCommand
            | WindowAct::GoToPage
            | WindowAct::Present
            | WindowAct::LeaveFullScreen
            | WindowAct::NextLayout
            | WindowAct::Layout(_)
            | WindowAct::FitControls
            | WindowAct::Measure
            | WindowAct::Separations
            | WindowAct::Guidelines
            | WindowAct::TrustedLists
            | WindowAct::FetchRevocation
            | WindowAct::SaveRevocation
            | WindowAct::SignedRevision
            | WindowAct::Note
            | WindowAct::InTheBox(_)
            | WindowAct::Decide(_)
            | WindowAct::BlackOut(_) => self.say(NOT_IN_THIS_WINDOW),
            // What its worker answers holds no word of how a signature stands (ADR 11427).
            WindowAct::SignatureLayer
            | WindowAct::IsThisSigned
            | WindowAct::AsSigned(_)
            | WindowAct::ChangedPlace { .. } => {
                self.say(viewer_host::signature_strip::NOT_IN_THIS_WINDOW);
            }
        }
        true
    }

    /// Whether the title says a wait is long, which is what makes Escape end it: the key means the
    /// abort only while the window offers it (ADR 0729).
    fn waiting(&self) -> viewer_host::Waiting {
        if self.stopped.is_none() && self.drawing_said.is_some() {
            viewer_host::Waiting::Warned
        } else {
            viewer_host::Waiting::Nothing
        }
    }

    /// The sentence for a wait that has outlasted [`viewer_host::drawing::WARN`]: a page's marks
    /// drawing on this side, a batch the worker has not answered, or a page it still reads. It says what
    /// the abort costs here, where the process it ends holds the document.
    fn long_wait(&self) -> Option<String> {
        let page = self.drawing.overlong().map(Some).or_else(|| {
            self.worker
                .as_ref()
                .filter(|worker| {
                    worker
                        .waits_since()
                        .is_some_and(|since| since.elapsed() >= viewer_host::drawing::WARN)
                })
                .map(|_| self.at.as_ref().map(|at| at.0))
        })?;
        Some(format!(
            "{}, which ends this confined viewer with every change not saved",
            viewer_host::status::still_drawing(page)
        ))
    }

    /// Gives GTK's keyboard to the control over what §12.5.1's tab walk came to, once the worker
    /// has answered where that is, and to the page where no control stands over it.
    fn follow_the_walk(&mut self) {
        // A walk still held behind the batch just answered has moved nothing yet.
        let held = self
            .held
            .iter()
            .any(|command| matches!(command, Command::Focused(_)));
        if held || !std::mem::take(&mut self.walked) {
            return;
        }
        let control = match viewer_host::answering::Answering::query(
            &self.heard,
            viewer_core::Query::Focus,
        ) {
            viewer_core::Answer::Focus { object, .. } => self
                .placed
                .iter()
                .find(|placed| placed.key.1 == object)
                .map(|placed| placed.widget.clone()),
            _ => None,
        };
        let area = self.area.clone();
        glib::idle_add_local_once(move || match control {
            Some(control) => crate::controls::give_the_keyboard(&control),
            None => {
                area.grab_focus();
            }
        });
    }

    /// The pointer, in logical pixels of the page area, told to the worker's viewer in device
    /// pixels as the in-process window tells its own (ADR 5101).
    ///
    /// What a click comes to is the worker's viewer's decision — a link followed, a push-button's
    /// action, §12.5.6.14's window opened or closed. A click on a field that takes a value never
    /// arrives here, since its control is over it and takes the press, which
    /// [`Self::pointer_through_a_control`] tells (ADR 5165); a press on an open note's window gives
    /// it an editor instead (`filling`).
    pub(crate) fn pointer(&mut self, x: f64, y: f64, action: PointerAction) {
        // A window that takes no more commands says so for a press, and a move is not news.
        if self.stopped.is_some() && action != PointerAction::Pressed {
            return;
        }
        // A print job holds a press, said, and the rest of the pointer with it (ADR 4351), and so
        // does a synchronous movie or sound (ADR 5357).
        if let Some(held) = self.print_holding().or_else(|| self.clip_holding()) {
            if action == PointerAction::Pressed {
                self.say(held);
            }
            return;
        }
        let at = self.in_device_pixels(x, y);
        // A press on a clip's controller bar, or on the snapshot standing in its picture's place,
        // is the bar's, as in the in-process window (ADR 3610, ADR 5357).
        if action == PointerAction::Pressed && self.press_the_bar(at) {
            return;
        }
        // `e`'s mode takes the pointer whole: a press there holds rather than follows (ADR 8397).
        if self.arranging.annotating.is_arranging() {
            self.arrange(at, action);
            return;
        }
        // A free text drawn or typed into again, or a carried file placed (ADR 8429).
        if self.annotate(at, (x, y), action) {
            return;
        }
        self.give_the_page(at, (x, y), action);
    }

    /// A pointer event that is the page's: an open note's, or the worker viewer's.
    fn give_the_page(&mut self, at: (f32, f32), logical: (f64, f64), action: PointerAction) {
        self.pointer = Some(at);
        if self.a_note_takes(at, logical, action) {
            return;
        }
        if action == PointerAction::Pressed {
            self.area.grab_focus();
        }
        self.dispatch(Command::Pointer { at, action });
    }

    /// A point in logical pixels of the page area, in the device pixels the viewer speaks.
    fn in_device_pixels(&self, x: f64, y: f64) -> (f32, f32) {
        let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = ((x * scale) as f32, (y * scale) as f32);
        at
    }

    /// The pointer left the page area: nothing is asked about a point any more, and the cursor is
    /// the toolkit's own again.
    fn left(&mut self) {
        self.pointer = None;
        self.show_what_is_under();
    }

    /// The cursor over the point the worker last answered about, as [`viewer_host::Under`] decides
    /// it for every window (ADRs 2856, 5101), set only when it changes. ISO 32000-2 states no
    /// cursor, so the names are GTK's convention, the in-process window's.
    fn show_what_is_under(&mut self) {
        let under = match (self.pointer, self.heard.pointed()) {
            (Some(_), Some(pointed)) => viewer_host::Under::at(&self.heard, pointed.at),
            _ => viewer_host::Under::Nothing,
        };
        if under == self.under {
            return;
        }
        self.under = under;
        self.area.set_cursor_from_name(match under {
            viewer_host::Under::Link => Some("pointer"),
            viewer_host::Under::Text => Some("text"),
            viewer_host::Under::Nothing => None,
        });
    }

    /// §12.6.4.8's URI, which the worker's viewer handed over rather than opened: resolved against
    /// the document's place and carried out at the reader's level, the in-process window's
    /// decision and words (ADR 5102). Nothing the document says changes the level.
    fn follow_the_link(&mut self, uri: &str) {
        let uri = viewer_host::resolve_uri(Some(self.file.path()), uri);
        match viewer_host::link(&uri, self.confining.links) {
            viewer_host::Link::Say(note) => self.say(&note),
            viewer_host::Link::Ask(words) => {
                let me = self.me.clone();
                let asker = self.asker();
                self.put_the_question(
                    viewer_host::Subject::Link.title(),
                    &words,
                    Rc::new(move |proceed| {
                        let Some(this) = me.upgrade() else {
                            return;
                        };
                        let mut this = this.borrow_mut();
                        if proceed && !this.still_asks(asker) {
                            return;
                        }
                        let said = viewer_host::answered(&uri, proceed);
                        this.say(&said);
                    }),
                );
            }
        }
    }

    /// Copies what is selected, where the worker last said anything is (ADR 5069): the same guard
    /// and the same command as the in-process window's, asked of the answers held here.
    fn copy(&mut self) {
        match viewer_host::copying::copy_command(&self.heard) {
            Ok(command) => self.dispatch(command),
            Err(said) => self.say(said),
        }
    }

    /// The find bar's needle changed: the places on the page are asked about it at once, and a
    /// search of the document waits for Enter.
    fn retype(&mut self, needle: String) {
        if needle == self.needle {
            return;
        }
        self.needle = needle;
        self.mark();
        self.reask = true;
        self.send_held();
    }

    /// What the window says of a key while a print job, or a synchronous movie or sound, holds it.
    fn keys_held_by(&self) -> Option<&'static str> {
        self.print_holding().or_else(|| self.clip_holding())
    }

    /// The document closes, with its tab or with the window: what it holds that no save has written
    /// is said to be lost, and everything it has running is ended — the print job, whose operation
    /// GTK otherwise waits on for ever (ADR 5261), its sound, its clip with the window the clip
    /// plays in (§13.2.5), and the worker, killed and reaped as its courier's thread ends.
    fn closes(&mut self, closing: viewer_host::unsaved::Closing) {
        self.print_closed();
        // By this window's own count of what the person did, beside the worker's word (ADR 11196).
        let waits = self.kept.a_change_is_unwritten()
            || self.held.iter().any(viewer_host::kept_edits::is_a_change);
        if self.left.closes(&self.kept, &self.file) {
            self.say(viewer_host::left_unsaved::WRITTEN_DOWN);
        } else if let Some(said) = self.edits.closed(closing, waits) {
            self.say(said);
        }
        if let Some(looks) = self.looks_at_the_list.take() {
            looks.remove();
        }
        self.sounds.end();
        self.clips.end();
        crate::host::media_window::keep_the_media_window(self);
        self.withdraw_every_dialogue();
        self.worker = None;
    }

    /// Brings the find bar up, or back to the person, with the keyboard in it and its words marked.
    fn show_the_find_bar(&self) {
        self.find.0.set_search_mode(true);
        self.find.1.grab_focus();
        self.find.1.select_region(0, -1);
    }

    /// Takes the words that stand in the bar, where it is up: the entry tells of a change only after a
    /// pause, and Enter does not wait for it (ADR 11457).
    fn read_the_find_bar(&mut self) {
        if self.find.0.is_search_mode() {
            let typed = self.find.1.text();
            self.retype(typed.to_string());
        }
    }

    /// The next occurrence anywhere in the document, or the previous one.
    fn find_next(&mut self, backward: bool) {
        if let Some(command) = viewer_host::finding::start(&self.needle, backward) {
            self.dispatch(command);
        }
    }

    /// A step of a search has answered: said, in the words that search looks for, which the bar's may
    /// have left since. One that belongs to no search is nothing to anybody: the last of a search the
    /// person has since ended, or a worker's own.
    fn searched(&mut self, found: Option<&viewer_core::Found>, remaining: usize, wrapped: bool) {
        if let Some(needle) = self.steps.heard(remaining) {
            let said = viewer_host::finding::searched(&needle, found, remaining, wrapped);
            self.say(&said);
        }
    }

    /// Asks for the next step of the search while pages are left — a page a step, as the in-process
    /// window asks on idle. Not while another search waits to be sent, which takes this one's place.
    fn search_on(&mut self) {
        let one_waits = |held: &Command| matches!(held, Command::Find(_));
        if self.steps.answered() && !self.held.iter().any(one_waits) {
            self.dispatch(Command::Find(Find::Continue));
        }
    }

    /// The find bar closed: the search is forgotten and its places no longer drawn.
    fn stop_finding(&mut self) {
        self.needle.clear();
        self.steps.ends();
        self.held.retain(|held| !matches!(held, Command::Find(_)));
        self.dispatch(Command::Find(Find::Stop));
        self.mark();
    }

    /// Draws the chrome from what the worker last answered.
    fn mark(&mut self) {
        let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
        let marked = viewer_host::answering::marked(&self.heard, &self.needle);
        let held = self.arranging.annotating.outline(&self.heard);
        let mut chrome = self.chrome.borrow_mut();
        chrome.mark(marked, scale);
        chrome.hold(held);
        drop(chrome);
        self.chrome_layer.queue_draw();
    }

    /// One sentence for the reader, on standard error as the window's other notes are — escaped,
    /// because a needle and a copy's count can carry what the reader typed or the document holds.
    fn say(&mut self, what: &str) {
        viewer_host::say!("{what}");
        self.said = Some(of_the_worker(viewer_host::plain::plain(what).into_owned()));
    }

    /// Says a [`viewer_host::Said`] that may carry a reader's warning (ADR 4062). This window's
    /// every sentence goes to standard error, which no document's `/HideWindowUI` hides, so a
    /// warning is said as any other sentence is; the one name keeps a warning's carrier from
    /// reaching `say` by an arm a later window could hide.
    fn tell(&mut self, said: &viewer_host::Said) {
        self.say(said.words());
    }

    /// **The reader's abort** (ADR 0729): the worker is killed and the drawing thread's interrupt
    /// raised, and neither is waited for. A worker the reader ended is never started again.
    pub(crate) fn abort(&mut self) {
        let page = self.drawing.abandon();
        if let Some(worker) = self.worker.as_ref() {
            worker.canceller.cancel();
        }
        self.drawing_said = page.map(|page| viewer_host::status::stopped_drawing(Some(page)));
        self.stop(format!(
            "aborted: the confined viewer for {} was ended by the reader",
            self.file.path().display()
        ));
    }

    /// The window takes no more commands, and says why — escaped and bounded, because the sentence
    /// can carry the worker's words (ADR 4040).
    fn stop(&mut self, said: String) {
        self.print_lost(&said);
        let said = of_the_worker(said);
        viewer_host::say!("{said}");
        self.stopped = Some(said);
        self.worker_gone();
        if let Some(said) = self.kept.abandoned() {
            self.say(&said);
        }
        self.edits_lost();
        self.waited_in_vain(
            viewer_host::kept_edits::Goes::Changes,
            viewer_host::kept_edits::WINDOW_STOPPED,
        );
        self.held.clear();
        self.retitle();
    }

    /// Takes what `goes` out of what waits for the worker, and says that it was not done, and `why`.
    fn waited_in_vain(&mut self, goes: viewer_host::kept_edits::Goes, why: &str) {
        let waited: Vec<Command> = self.held.extract_if(.., |held| goes.takes(held)).collect();
        if let Some(said) = viewer_host::kept_edits::not_done(&waited, why) {
            self.say(&said);
        }
    }

    /// The worker is gone, whether another is started or not, and with it a file it held for a
    /// password.
    fn worker_gone(&mut self) {
        self.worker = None;
        self.withdraw_the_prompt();
        // Its script went with it, and the next worker's asks for itself; that the worker ended is said.
        self.take_down_the_script();
        if self.steps.ends() && self.stopped.is_none() {
            self.say(viewer_host::finding::CUT_SHORT);
        }
    }

    /// The document's unsaved edits are gone, which the window says and no longer claims to hold
    /// (ADR 9568).
    fn edits_lost(&mut self) {
        if let Some(lost) = self.edits.worker_gone() {
            self.say(lost);
            self.retitle();
        }
    }

    /// The worker is gone: a breach is answered by another worker at the reader's view, while
    /// [`Resuming`] says it is worth one; anything else ends the window's reading.
    fn died(&mut self, problem: &ConfinedError) {
        self.worker_gone();
        self.print_lost(&problem.to_string());
        if self.stopped.is_some() {
            // The reader's own abort, arriving as the cancelled exchange it caused.
            return;
        }
        match self.resuming.after(problem) {
            Resume::Stop => self.stop(problem.to_string()),
            Resume::Reopen(reopen) => {
                viewer_host::say!(
                    "{problem}; starting another and returning to page {} at the magnification \
                     and position the reader was at — attempt {} of {}.",
                    reopen.view.page.saturating_add(1),
                    reopen.attempt,
                    reopen.of
                );
                self.trace.say(
                    Topic::Launch,
                    format_args!(
                        "worker restarted, attempt {} of {}",
                        reopen.attempt, reopen.of
                    ),
                );
                let death = self.kept.worker_died();
                for said in &death.said {
                    self.say(said);
                }
                if death.lost {
                    self.edits_lost();
                }
                self.speaking.forget();
                self.start_worker(Some(reopen));
            }
        }
    }

    /// Looks at what the courier told and what the drawing thread finished, and puts the result
    /// on the screen.
    fn look(&mut self) {
        self.take_the_fetches();
        self.take_the_conversions();
        self.take_the_sounds();
        loop {
            let Some(told) = self
                .worker
                .as_ref()
                .and_then(|worker| worker.told.try_recv().ok())
            else {
                break;
            };
            match told {
                Told::Started(took) => self.trace.say(
                    Topic::Launch,
                    format_args!(
                        "worker started and confined in {:.1} ms",
                        took.as_secs_f64() * 1e3
                    ),
                ),
                Told::Exchanged(exchanged) => {
                    self.exchanged(*exchanged, true);
                    self.send_held();
                }
                Told::Read(exchanged) => {
                    if let Some(worker) = self.worker.as_ref() {
                        worker.read_waits.taken();
                    }
                    self.exchanged(*exchanged, false);
                    self.send_held();
                    // One in a turn of the loop: the worker has the next ready as soon as it likes, and a
                    // key is heard between two of them. The poll comes back while anything is waited for.
                    break;
                }
                Told::Failed(problem) => {
                    self.died(&problem);
                    break;
                }
            }
        }
        self.take_the_drawn();
        self.keep_polling();
    }

    /// One batch's answer, or the page a batch left being read: the events said or served, and the frame
    /// taken. A page `answers_a_batch` not, and a batch may be out behind it: what waits for that one's
    /// answer goes on waiting (ADR 10620).
    fn exchanged(&mut self, exchanged: Exchanged, answers_a_batch: bool) {
        let Exchanged {
            events,
            frames,
            view,
            heard,
            printing,
            reading,
        } = exchanged;
        self.heard = heard;
        let mut a_batch_is_out = false;
        if let Some(worker) = self.worker.as_mut() {
            a_batch_is_out = !answers_a_batch && worker.busy;
            worker.reads(reading, view.map(|view| view.page));
        }
        if answers_a_batch {
            self.changed_in_the_batch.clear();
            self.note_in_the_batch = None;
            let opens = |held: &Command| matches!(held, Command::Activate(_));
            if let Some(worker) = self.worker.as_mut()
                && !self.held.iter().any(opens)
            {
                worker.reopening = None;
            }
        }
        if self.file.is_open()
            && events
                .iter()
                .any(|event| matches!(event, Event::Opened { .. }))
        {
            self.let_the_gestures_go();
        }
        if !a_batch_is_out {
            self.play_the_waiting_press();
            self.after_the_answers();
        }
        // Before the events: `Event::Printing` opens the dialogue on what this carried.
        self.print_answered(printing);
        self.mark();
        self.show_what_is_under();
        let behind = self.kept.is_behind();
        if !behind {
            self.place_fields();
            if !a_batch_is_out {
                self.follow_the_walk();
            }
            self.place_popups();
        }
        self.build_panels();
        self.hold_the_miniatures();
        self.hold_the_previews();
        self.take_the_presentation();
        let kept = answers_a_batch
            .then(|| self.kept.answered(&events, self.heard.focused()))
            .flatten();
        if behind && !self.kept.is_behind() {
            // The worker has every change it was owed, so its answer is what the controls show.
            self.place_fields();
            self.open_the_note_again();
            self.place_popups();
        }
        for event in events {
            if self.kept.withholds(&event) {
                self.say(viewer_host::kept_edits::WITHHELD);
            } else {
                self.event(event);
            }
        }
        if !a_batch_is_out {
            self.search_on();
        }
        if let Some(said) = kept {
            self.say(&said);
        }
        self.what_is_not_saved(answers_a_batch);
        // The worker is free from here and not from the first event: what an event sends is held
        // until every one is read, since the events left are still about the batch before it.
        if answers_a_batch {
            self.file.answered();
            if let Some(worker) = self.worker.as_mut() {
                worker.busy = false;
            }
        }
        if self.stopped.is_some() {
            return;
        }
        let shown = !frames.is_empty();
        if let Some(view) = view {
            self.looked(view, a_batch_is_out);
        }
        if shown {
            // A frame crossed, so this is where a restart goes back to, and the restart budget
            // starts again: what it bounds is a recovery that is not working (ADR 0734).
            // Not while edits are made again: the frame between two exchanges of those is where an
            // edit was made, and the reader is where they were.
            if let Some(view) = view
                && !self.kept.is_restoring()
            {
                self.resuming.showing(view);
            }
            self.take(frames);
        } else if let Some(view) = view.filter(|_| reading) {
            // What stands over the page is the page's the view has come to, so the page before does not
            // stand under it.
            self.slots.retain(|slot| slot.page == view.page);
            self.present();
        }
        // Each placement carries the pictures with it, as the in-process window's does (ADR 5357).
        self.place_the_pictures();
        self.attend(shown);
    }

    /// The view is at `view`. What is done next is measured on the page there, whether that is drawn yet or
    /// not, and so is what the batch that is out places: the worker's view came here before it.
    fn looked(&mut self, view: viewer_core::Viewing, a_batch_is_out: bool) {
        if a_batch_is_out {
            self.kept.moved_meanwhile(view);
        }
        self.kept.looked(view);
    }

    /// `Event::Opened`: the prompt's attempts end, a file a link named is this tab's now, and the
    /// panel the document opens on is due (ADR 5317) — afresh where that file replaced the one this
    /// tab showed.
    fn document_opened(&mut self) {
        self.asking.opened();
        // A file a link named, or one the worker's viewer had embedded in the file it showed.
        let replaces = self.file.is_open();
        let afresh = self.file.opened();
        // The worker is not free until every event is read, so what is held here was done to the
        // document that stood here, and to no other.
        if self
            .kept
            .opened(viewer_host::kept_edits::Shown::of(replaces, afresh))
        {
            self.waited_in_vain(
                viewer_host::kept_edits::Goes::AllButAnswers,
                viewer_host::kept_edits::ANOTHER_OPENED,
            );
        }
        if replaces || afresh {
            // Another document's pages: what this one's looked like stands in for none of them.
            self.slots.clear();
            self.place_controls_afresh();
            // Nor is the note being typed into one of its notes (ADR 9603).
            self.end_note();
            // Nothing has been asked of its signatures either.
            self.checking = false;
        }
        if afresh {
            // Another file's objects are not the ones held, so its page starts with nothing held.
            self.let_go();
            self.edits = viewer_host::unsaved::Edits::Saved;
            self.strip.rename(&self.column, self.file.name());
            self.retitle();
        }
        if afresh || !replaces {
            // Annex O's `search`, which the address it was opened at may have begun.
            self.steps.opens();
        }
        self.opening_is_due(afresh);
        self.report_due.opened();
    }

    /// `Event::OpenFailed`: the tab's reading ends where its own document did not open, and where
    /// a link's file did not the document it was reached from is still open in the worker, with
    /// whatever was typed into it.
    fn open_failed(&mut self, reason: &str) {
        let named = self.file.answered_about();
        if self.file.is_open() {
            let named = viewer_host::documents::label(named);
            self.say(&viewer_host::cannot_open(&named, reason));
        } else {
            self.stop(format!("cannot open {}: {reason}", named.display()));
        }
    }

    /// Puts the unsaved mark on or takes it off, and says it where it goes on.
    fn marked(&mut self, dirty: bool) {
        if let Some(said) = self.edits.told(dirty) {
            self.say(said);
        }
        self.retitle();
    }

    /// What the worker's viewer said.
    fn event(&mut self, event: Event) {
        self.follow_the_file(&event);
        match event {
            Event::PageChanged {
                index, label, of, ..
            } => {
                self.at = Some((index, label, of));
                self.retitle();
            }
            Event::OpenFailed { reason, .. } => self.open_failed(&reason),
            Event::PasswordRequired { .. } => self.password_required(),
            Event::Opened { .. } => self.document_opened(),
            asked @ Event::NeedsFile { .. } => self.asked_for_a_file(asked),
            Event::Refused { notes, .. } => {
                viewer_host::say!(
                    "note: {}",
                    of_the_worker(viewer_host::policy::refused(&notes))
                );
            }
            Event::Warned { notes, .. } => {
                viewer_host::say!(
                    "note: {}",
                    of_the_worker(viewer_host::policy::warned(&notes))
                );
            }
            // A document's scripts run in this side's runner, and their questions are put here in
            // the in-process window's dialogues (ADRs 5382, 5398).
            asked @ (Event::AskingToRunScripts { .. }
            | Event::ScriptAsking { .. }
            | Event::ScriptQuestionWithdrawn { .. }
            | Event::Beep { .. }
            | Event::Console { .. }) => self.scripts_asked(asked),
            // `CLAUDE.md`'s *ask*, put in the in-process window's question (ADR 5446).
            Event::Asking {
                document,
                operation,
                notes,
                number,
            } => {
                self.file.asked_about(operation);
                self.ask_whether_to_proceed(document, operation, &notes, number);
            }
            // The report is in this window's charter, printed as every window prints it.
            Event::Reported { page, notes, .. } => {
                #[cfg(test)]
                self.reported.extend(notes.iter().cloned());
                self.checking = viewer_host::status::still_checking(self.checking, page, &notes);
                self.retitle();
                print_the_report(page, notes);
            }
            Event::Copied {
                logical,
                page_order,
                ..
            } => {
                if let Some(copied) = viewer_host::copied(logical, &page_order) {
                    self.say(&copied.said());
                    self.window.clipboard().set_text(&copied.text);
                }
            }
            Event::Searched {
                found,
                remaining,
                wrapped,
                ..
            } => self.searched(found.as_ref(), remaining, wrapped),
            Event::OpenUri { uri, .. } => self.follow_the_link(&uri),
            // What the window needs nothing from: the count arrives with `PageChanged`, and a
            // damaged region is in the next frame the batch already asked for.
            // The kept edits have read the second by now (ADR 10167).
            Event::Damage(_) | Event::PassedNoEdit { .. } => {}
            // No line of this window takes a change out by itself, and its viewer would say why not.
            Event::HeldInPlace { by, .. } => {
                viewer_host::say!("{}", viewer_host::past::held(by, &[]));
            }
            Event::Dirty { dirty, .. } => {
                if let Some(dirty) = self.kept.told(dirty) {
                    self.marked(dirty);
                }
            }
            // A save, ADR 4219's offer and its copy, each the in-process window's from here on
            // (ADR 5413), and ISO 19005's grant (ADR 5414).
            event @ (Event::Saved { .. }
            | Event::Appended { .. }
            | Event::FreshCopyOffered { .. }
            | Event::FreshCopy { .. }) => self.saving(event),
            Event::Archiving { asked, .. } => self.archiving_granted(asked),
            Event::ListOpens { field, .. } => self.open_list(field),
            Event::Extracted {
                asked,
                name,
                bytes,
                fragment,
                ..
            } => self.extracted(asked, &name, bytes, fragment),
            Event::AttachmentsChanged { .. } => self.a_panel_moved(viewer_host::Tab::Files),
            Event::LayersChanged { .. } => self.a_panel_moved(viewer_host::Tab::Layers),
            Event::PagesRearranged { .. } => self.the_pages_moved(),
            granted @ Event::Printing { .. } => self.print_granted(&granted),
            other => self.media_or_unserved(other),
        }
    }

    /// The worker's frame, page by page: pixels kept as they came, marks given to the drawing
    /// thread unless the same marks are already drawn or being drawn, with the page's last picture
    /// kept until they are.
    fn take(&mut self, frames: Vec<Framed>) {
        let mut before: Vec<Option<Slot>> = std::mem::take(&mut self.slots)
            .into_iter()
            .map(Some)
            .collect();
        for framed in frames {
            let Framed {
                page,
                payload,
                origin,
                bytes,
                again: _,
                declined,
            } = framed;
            if declined {
                viewer_host::say!(
                    "note: page {} drew without a mark it could not draw",
                    page.saturating_add(1)
                );
            }
            let old = before
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|slot| slot.page == page))
                .and_then(Option::take);
            self.bytes = self.bytes.saturating_add(bytes);
            let arm = usize::from(matches!(payload, Payload::List { .. }));
            self.crossed[arm] = self.crossed[arm].saturating_add(1);
            let slot = match payload {
                Payload::Raster(raster) => Slot {
                    page,
                    origin,
                    extent: (raster.width, raster.height),
                    content: Content::Pixels(raster, (0.0, 0.0)),
                    before: None,
                    drawn_from: None,
                },
                Payload::Window {
                    target,
                    corner,
                    raster,
                } => {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a window's corner is a screen coordinate"
                    )]
                    let at = (corner.0 as f32, corner.1 as f32);
                    Slot {
                        page,
                        origin,
                        extent: (target.width, target.height),
                        content: Content::Pixels(raster, at),
                        before: None,
                        drawn_from: None,
                    }
                }
                Payload::List { list, target } => match old {
                    // A draw that was stopped is not kept: the page is on the screen again, so
                    // its picture is worth drawing now (ADR 0657).
                    Some(old)
                        if !matches!(old.content, Content::Stopped)
                            && old.drawn_from.as_ref().is_some_and(
                                |(drawn, drawn_target, _)| {
                                    Arc::ptr_eq(drawn, &list) && *drawn_target == target
                                },
                            ) =>
                    {
                        Slot { origin, ..old }
                    }
                    _ => {
                        let same_marks = old
                            .as_ref()
                            .and_then(|old| old.drawn_from.as_ref())
                            .filter(|(drawn, _, _)| Arc::ptr_eq(drawn, &list))
                            .map(|(_, _, ink)| *ink);
                        let ink = same_marks.unwrap_or_else(|| {
                            self.inks = self.inks.saturating_add(1);
                            self.inks
                        });
                        self.ask(Draw {
                            page,
                            list: Arc::clone(&list),
                            target,
                            ink,
                        });
                        Slot {
                            page,
                            origin,
                            extent: (target.width, target.height),
                            before: old.as_ref().and_then(Slot::shown),
                            content: Content::Drawing(Arc::clone(&list), target),
                            drawn_from: Some((list, target, ink)),
                        }
                    }
                },
            };
            self.slots.push(slot);
        }
        // A page being drawn that is no longer on the screen is a picture nobody will look at
        // (ADR 0657), and the drawing thread is taken back from it.
        if let Some(inside) = self.drawing.inside() {
            let shown = self.slots.iter().any(|slot| slot.page == inside);
            self.drawing.superseded(shown);
        }
        self.present();
    }

    /// One page's marks to draw: the device's lane is offered them first, and the drawing thread
    /// draws what it hands back at once ([`PageLane::offer`]) or later ([`Self::take_the_lane`]).
    fn ask(&mut self, draw: Draw) {
        let draw = match self.lane.as_mut() {
            Some(lane) => lane.offer(draw, None),
            None => Some(draw),
        };
        if let Some(draw) = draw {
            self.drawing.ask(draw);
        }
    }

    /// What the device's lane finished, with what it said traced and told and the pages it handed
    /// back given to the drawing thread — `NativeWindow::take_the_lane`'s steps, less the windows
    /// drawn ahead of a page, which this window never asks for (it offers no `shown`).
    ///
    /// The lane waits for a page in flight only while no page is on the screen, and for at most
    /// [`SETTLE`]: page one shown a poll sooner, as the in-process window's is.
    fn take_the_lane(&mut self) -> Vec<Finished<Draw>> {
        let nothing_shown = !self.slots.iter().any(|slot| slot.shown().is_some());
        let Some(lane) = self.lane.as_mut() else {
            return Vec::new();
        };
        let title = lane.title().map(str::to_owned);
        let handed = lane.collect(nothing_shown.then_some(SETTLE));
        let retitle = lane.title() != title.as_deref();
        for traced in &handed.traced {
            self.trace.say(Topic::Frames, format_args!("{traced}"));
        }
        for said in &handed.said {
            viewer_host::say!("note: {said}");
        }
        for draw in handed.back {
            self.drawing.ask(draw);
        }
        for done in &handed.finished {
            self.trace.say(
                Topic::Frames,
                format_args!(
                    "page {} drawn on the graphics device and read back in {:?}, waited {:?}",
                    done.request.page.saturating_add(1),
                    done.cost,
                    done.waited
                ),
            );
        }
        if retitle {
            self.retitle();
        }
        self.on_the_device = self.on_the_device.saturating_add(handed.finished.len());
        handed.finished
    }

    /// What the device's lane and the drawing thread finished, put in its page's slot where it is
    /// still that page's; the drawing thread's cost is the lane's price for its next prediction.
    fn take_the_drawn(&mut self) {
        let laned = self.take_the_lane();
        let drawn: Vec<Finished<Draw>> = self.drawing.collect();
        self.interrupted = self
            .interrupted
            .saturating_add(drawn.iter().filter(|done| done.outcome.is_none()).count());
        if let Some(lane) = self.lane.as_mut() {
            for done in drawn.iter().filter(|done| done.outcome.is_some()) {
                lane.processor_drew(&done.request, done.cost);
            }
        }
        let finished: Vec<Finished<Draw>> = laned.into_iter().chain(drawn).collect();
        let mut changed = false;
        for done in finished {
            let Some(slot) = self.slots.iter_mut().find(|slot| {
                matches!(&slot.content, Content::Drawing(list, target)
                    if Arc::ptr_eq(list, &done.request.list) && *target == done.request.target)
            }) else {
                continue;
            };
            for declined in &done.declined {
                viewer_host::say!(
                    "note: {}",
                    of_the_worker(format!(
                        "page {}: {declined:?}",
                        done.request.page.saturating_add(1)
                    ))
                );
            }
            slot.content = match done.outcome {
                Some(Rendered::Raster(raster)) => {
                    slot.before = None;
                    Content::Pixels(Arc::new(raster.into()), (0.0, 0.0))
                }
                Some(Rendered::Failed(why)) => {
                    viewer_host::say!(
                        "note: {}",
                        of_the_worker(format!(
                            "page {} could not be drawn: {why}",
                            done.request.page.saturating_add(1)
                        ))
                    );
                    Content::Refused
                }
                // An abandoned draw is owed to nobody (trap 20): the page shows no more than it did
                // ([`Slot::shown`]) until the view changes and the worker sends it again.
                _ => Content::Stopped,
            };
            changed = true;
        }
        let said = self.long_wait();
        if said.is_some() && said != self.drawing_said {
            self.drawing_said = said;
            self.retitle();
        } else if said.is_none()
            && self.stopped.is_none()
            && self.drawing_said.is_some()
            && self.drawing.inside().is_none()
        {
            self.drawing_said = None;
            self.retitle();
        }
        if changed {
            self.present();
        }
    }

    /// A page is on the screen: what the document says of itself, its signatures above all, and its
    /// open sequence, once a document and never in front of page one (ADRs 1044, 1602, 9942).
    ///
    /// Not of a page left on the screen while another worker opens the file.
    fn ask_what_it_owes(&mut self) {
        if self.file.is_open() && self.report_due.after_a_frame() {
            for command in viewer_host::report::owed() {
                self.dispatch(command);
            }
            self.read_the_rest_of_the_settings();
            self.left.first_page_is_up(&self.file);
            self.strip.hears_the_settings();
            self.keep_looking_at_the_list();
        }
    }

    /// Puts every page with pixels on the screen at its origin, and one whose marks are being drawn as
    /// it last looked, at the size it has now.
    fn present(&mut self) {
        let scale = f64::from(self.viewport.map_or(1.0, |(_, _, scale)| scale));
        let mut used = 0;
        let mut grew = false;
        for slot in &self.slots {
            let Some(before) = slot.shown() else {
                continue;
            };
            let placed = viewer_host::stand_in::kept(
                viewer_core::FrameView {
                    page: slot.page,
                    raster: &before.pixels,
                    origin: slot.origin,
                },
                before.offset,
                before.of,
                slot.extent,
            );
            if placed.waits_for_a_frame() {
                self.trace.say(Topic::Frames, format_args!("{placed}"));
            }
            let Some(texture) = crate::host::stand_in::picture_of(&mut self.textures, &placed)
            else {
                continue;
            };
            if used == self.pictures.len() {
                let picture = gtk4::Picture::new();
                picture.set_can_shrink(true);
                picture.set_content_fit(gtk4::ContentFit::Fill);
                self.fixed.put(&picture, 0.0, 0.0);
                self.pictures.push(picture);
                grew = true;
            }
            let picture = &self.pictures[used];
            used = used.saturating_add(1);
            crate::host::stand_in::place(&self.fixed, picture, &texture, scale);
        }
        self.textures.shown();
        for picture in &self.pictures[used..] {
            picture.set_visible(false);
            picture.set_paintable(None::<&gtk4::gdk::Paintable>);
        }
        // A page put in the layer after a clip's picture would cover it: the picture goes back up.
        if grew {
            self.place_the_pictures();
        }
        if used > 0 {
            self.ask_the_presentation();
            self.ask_what_it_owes();
            if self.strip.is_front(self.column.upcast_ref()) {
                self.strip.a_page_is_shown();
            }
        }
    }

    /// The title: the file, the page, and what the window is saying about a draw or the worker.
    fn retitle(&self) {
        let mut title = format!("{}{} — confined", self.edits.mark(), self.file.name());
        if let Some((index, label, of)) = &self.at {
            let page = index.saturating_add(1);
            // Writing to a `String` cannot fail.
            let _ = match label {
                Some(label) => write!(title, " — page {label} ({page} of {of})"),
                None => write!(title, " — page {page} of {of}"),
            };
        }
        if let Some(said) = self.drawing_said.as_ref().or(self.stopped.as_ref()) {
            title.push_str(" — ");
            title.push_str(said);
        }
        if self.checking && self.stopped.is_none() {
            title.push_str(" — ");
            title.push_str(viewer_host::status::CHECKING_SIGNATURES);
        }
        if let Some(lost) = self.edits.note() {
            title.push_str(" — ");
            title.push_str(lost);
        }
        // ADR 1831's sentence, as the in-process window's title carries it (ADR 3984).
        let lane = self
            .lane
            .as_ref()
            .map_or(Some(viewer_host::native_window::NO_DEVICE_TITLE), |lane| {
                lane.title()
            });
        if let Some(lane) = lane {
            title.push_str(" — ");
            title.push_str(lane);
        }
        // A sound sounding, with the key that stops it, or one refused (ADR 3329).
        if let Some(sounds) = self.sounds.title() {
            title.push_str(" — ");
            title.push_str(sounds);
        }
        if self.clips.holds_the_reader() {
            title.push_str(" — ");
            title.push_str(viewer_host::video::HOLDING);
        }
        if self.strip.is_front(self.column.upcast_ref()) {
            self.window
                .set_title(Some(&viewer_host::terminal::title(format_args!("{title}"))));
        }
    }

    /// This document leaves the front: the device's lane goes back to the strip for the next
    /// front, and a page this document had out on it is drawn again when it is in front again,
    /// since what the lane finishes now is no longer this document's to collect (ADR 5166).
    fn lose_the_front(&mut self) -> Option<ReadBack<Draw>> {
        let lane = self.lane.take()?;
        for slot in &mut self.slots {
            if matches!(slot.content, Content::Drawing(..)) {
                slot.content = Content::Stopped;
            }
        }
        Some(lane)
    }

    /// This document comes to the front with the device's lane, where there is one: its title is
    /// the window's, and a page left unfinished behind is asked for again.
    fn gain_the_front(&mut self, lane: Option<ReadBack<Draw>>) {
        if lane.is_some() {
            self.lane = lane;
        }
        self.retitle();
        if self
            .slots
            .iter()
            .any(|slot| matches!(slot.content, Content::Stopped))
        {
            self.reask = true;
            self.send_held();
        }
    }

    /// Keeps the poll alive while the courier or the drawing thread has work out, and lets it go
    /// once neither has.
    fn keep_polling(&mut self) {
        let wanted = self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.waits_since().is_some())
            || self.drawing.interval().is_some()
            || self.drawing.inside().is_some()
            || self.portal_calls.interval().is_some()
            || self
                .lane
                .as_ref()
                .is_some_and(|lane| lane.interval().is_some());
        match (wanted, self.poll.is_some()) {
            (true, false) => {
                let me = self.me.clone();
                self.poll = Some(glib::timeout_add_local(POLL, move || {
                    let Some(this) = me.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let Ok(mut this) = this.try_borrow_mut() else {
                        return glib::ControlFlow::Continue;
                    };
                    this.poll = None;
                    this.look();
                    // `look` installed a new poll where one is still wanted.
                    glib::ControlFlow::Break
                }));
            }
            (false, true) => {
                if let Some(poll) = self.poll.take() {
                    poll.remove();
                }
            }
            _ => {}
        }
    }

    /// The window, for a caller that holds it.
    #[must_use]
    pub fn window(&self) -> &gtk4::ApplicationWindow {
        &self.window
    }
}

/// A column of `above` and `below`.
fn one_under_the_other(
    above: &impl IsA<gtk4::Widget>,
    below: &impl IsA<gtk4::Widget>,
) -> gtk4::Box {
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(above);
    column.append(below);
    column
}

/// The page area with the layers over it, bottom to top: the pages and the pictures held up over
/// them, §12.5.6.14's windows, and the chrome's marks.
fn stacked(
    area: &gtk4::DrawingArea,
    fixed: &gtk4::Fixed,
    popups: &gtk4::Fixed,
    chrome_layer: &gtk4::DrawingArea,
) -> gtk4::Overlay {
    let overlay = gtk4::Overlay::new();
    overlay.set_overflow(gtk4::Overflow::Hidden);
    overlay.set_child(Some(area));
    overlay.add_overlay(fixed);
    // §12.7's controls go between these two as they are built (`filling`), so a popup and the
    // chrome's marks stay over them, as in the in-process window.
    overlay.add_overlay(popups);
    overlay.add_overlay(chrome_layer);
    overlay
}

/// The commands the next batch carries, taken off `held`: all of them, except that a command that
/// carries a file the worker may open goes alone, so that every event answering its batch is about
/// that file ([`OpenFile::sent`]), and that an edit goes apart from what else could be refused, so
/// that what became of it can be told ([`viewer_host::kept_edits::together`]).
fn next_batch(file: &OpenFile, held: &mut Vec<Command>) -> Vec<Command> {
    let carries = held.iter().position(|command| file.carries_a_file(command));
    let most = carries
        .map_or(held.len(), |first| first.max(1))
        .min(viewer_host::kept_edits::together(held));
    held.drain(..most).collect()
}

/// `Event::Reported`'s notes, one line each, named by the page they are about or the document.
fn print_the_report(page: Option<usize>, notes: Vec<String>) {
    for note in notes {
        let line = match page {
            Some(page) => format!("page {}: {note}", page.saturating_add(1)),
            None => format!("document: {note}"),
        };
        viewer_host::say!("{}", of_the_worker(line));
    }
}

/// A sentence that can carry the worker's words, escaped and bounded before it reaches the terminal
/// or the title (review 2385's W02, ADR 4040), as `quorra-confined` says them.
fn of_the_worker(said: String) -> String {
    use viewer_host::untrusted::{SENTENCE_BYTES, escaped};
    if said.len() > SENTENCE_BYTES || said.chars().any(escaped) {
        viewer_host::untrusted::said(&said, SENTENCE_BYTES)
    } else {
        said
    }
}

/// The name of something the worker's viewer asked for that this window does not yet serve, as
/// `doc/todo/15`'s list names it.
fn unserved(event: &Event) -> &'static str {
    match event {
        Event::RecipientRequired { .. } => {
            "a document encrypted for certain people, which needs \
             a certificate and its key"
        }
        Event::Closed(_) => "a document closed",
        Event::NeedsRender(_) => "a page drawn by this side",
        Event::Submit { .. } => "a form sent to a server (§12.7.6.2)",
        Event::SignaturePoliciesPublished { .. } => "a signature policy fetched",
        Event::Transition { .. } => "a presentation's transition (§12.4.4.2)",
        Event::Opened { .. }
        | Event::OpenFailed { .. }
        | Event::PasswordRequired { .. }
        | Event::PageChanged { .. }
        | Event::Damage(_)
        | Event::Dirty { .. }
        | Event::Saved { .. }
        | Event::Appended { .. }
        | Event::FreshCopyOffered { .. }
        | Event::FreshCopy { .. }
        | Event::Archiving { .. }
        | Event::ListOpens { .. }
        | Event::AttachmentsChanged { .. }
        | Event::PagesRearranged { .. }
        | Event::LayersChanged { .. }
        | Event::PassedNoEdit { .. }
        | Event::HeldInPlace { .. }
        | Event::Extracted { .. }
        | Event::Printing { .. }
        | Event::Refused { .. }
        | Event::Warned { .. }
        | Event::Reported { .. }
        | Event::Copied { .. }
        | Event::Searched { .. }
        | Event::OpenUri { .. }
        | Event::Media { .. }
        | Event::OperateMedia { .. }
        | Event::Poster { .. }
        | Event::AskingToRunScripts { .. }
        | Event::ScriptAsking { .. }
        | Event::ScriptQuestionWithdrawn { .. }
        | Event::Beep { .. }
        | Event::Console { .. }
        | Event::Asking { .. }
        | Event::NeedsFile { .. } => "nothing — served",
    }
}
