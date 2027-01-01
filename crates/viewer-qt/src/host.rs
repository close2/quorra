//! One document, one viewer, and everything the Qt side asks it for.
//!
//! The loop is the one `viewer-ui`, `tests/headless.rs` and `viewer-gtk` already run — a command
//! in, the events it produced out, and the ones asking for work answered until nothing is left —
//! because the vocabulary is what is being tested and a host that invented its own scheduling
//! would be testing that instead.
//!
//! # No Qt type appears in this module
//!
//! That is not a style rule; it is what makes the crate's `unsafe` position defensible. Every
//! `unsafe` token in `viewer-qt` is inside one macro expansion in `crate::bridge`, and it stays
//! there because the Rust half of the host never touches a `QObject`. What crosses is values:
//! rows, controls, quadrilaterals, a frame's dimensions and a borrowed slice of its pixels. Every
//! `pub(crate)` method on [`Host`] is something the C++ side calls, and each is a `Command` or a
//! question; none of them knows what a widget is.
//!
//! # Where the state lives, and why it is a plain `Box`
//!
//! C++ owns this struct for the whole life of `QApplication::exec` and calls into it from Qt's
//! signal handlers, one at a time, on the one thread Qt runs its event loop on. There is no path
//! from here back into Qt, so there is no re-entrancy to guard: `viewer-gtk` needs
//! `Rc<RefCell<Host>>` and a `try_borrow_mut` because `gtk4-rs` callbacks are `'static` closures
//! the Rust side installs, and this host needs neither because the callbacks are C++ lambdas.
//! Two ownership models, one vocabulary — ADR 0246.
//!
//! # One struct, its methods filed by concern
//!
//! [`Host`] is one state machine and this module holds it, the document in front
//! ([`Showing`]) and the constructor; each child module is one concern's `impl Host` block with
//! the free items only that concern uses, so a method is found by what it is about (ADR 1908):
//! [`opening`] the launch, [`react`] the loop, [`drawing`] the drawing thread, [`stand_in`] what
//! the page area paints, [`presentation`] §12.4.4's clock and transitions, [`window`] the title,
//! the status line and the window's placement, [`input`] the keys and the pointer, [`tabs`] the
//! strip of open documents, [`faces`] the machine's faces, [`panels`] the eight panels, [`find`] the
//! find bar, [`forms`] §12.7's placed controls, [`notes`] §12.5.6.14's popups, [`questions`] the
//! dialogues a person answers, [`settings`] the dialogue of settings, and [`printing`] RFC 0004's print
//! path. What a document asks of this machine is carried out by `viewer_host::native_window` for
//! every window, and this one holds the dialogue (ADR 2105).

mod annotating;
mod archiving;
mod context_menu;
mod drawing;
pub use drawing::device_lane;
mod comments;
mod faces;
mod find;
mod finds;
mod forms;
mod input;
mod lists;
mod message_line;
mod notes;
mod noting;
mod opening;
mod panels;
mod pictures;
mod presentation;
mod printing;
mod questions;
mod react;
mod ribbon;
mod settings;
mod signature_strip;
mod smaller;
mod stand_in;
mod tabs;
#[cfg(test)]
mod tests;
mod tools;
mod window;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use pdf_model::view::WidgetAppearances;
use viewer_core::{Command, DocumentId, FormField};
use viewer_host::native_window::{
    Asked, DOCUMENT, Launch, NativeWindow, OnTheDesktop, Refusals, Showing, WindowState,
};
use viewer_host::panel::Tab;
use viewer_host::trace::{Topic, Trace};

use crate::bridge::ffi::{QtQuad, QtUpdate};

pub(crate) use input::wheel_in_pixels;
pub(crate) use input::{command_not_found, command_prompt, no_page_field};
pub(crate) use notes::{leader_cycles, reached_stop, rule_pieces, rule_thickness};
pub(crate) use panels::{outline_ink, qt_page};
pub(crate) use ribbon::in_two_lines;

use forms::Placement;
use panels::Flat;
use printing::{PrintJob, PrintedPage};

/// The window as delivered: its size in logical pixels, the one `viewer-gtk` has
/// too, so that the launch numbers of the two can be read side by side, and the form of its tools.
pub const DELIVERED: viewer_host::kept_settings::Delivered =
    viewer_host::kept_settings::Delivered {
        window_size: (1000, 1100),
        tools: Some(viewer_host::tools::Form::Small),
    };

/// Why the host could not start.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// The file named on the command line could not be read.
    #[error("cannot read {path}: {error}")]
    Unreadable {
        /// What was named.
        path: PathBuf,
        /// What the operating system said.
        error: String,
    },
}

/// How many panels this window has, which is `viewer_host::Tab`'s own count.
///
/// §12.3.3's outline, §12.3.4's miniatures, §8.11.4.3's `/Order`, §7.11.4's embedded files,
/// §12.4.3's threads, §14.3.3's information and §12.5.6's comments. Five are answers of five different
/// types that `viewer_host::panel` turns into one row shape, so the only thing left to distinguish
/// is which panel a row is in and it crosses the bridge as an index into
/// [`viewer_host::Tab::ALL`]. §12.3.4's holds no rows at all — its pictures are asked for a page at
/// a time by [`Host::page_row`] — and the comments' rows are `viewer_host::comment_list`'s, so the
/// slots of those two stay empty here and the C++ side gives each a view of its own.
const PANELS: usize = Tab::ALL.len();

/// One document, one viewer, and the loop between them.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about one window, each read in one place and none a state"
)]
pub struct Host {
    /// The toolkit-free half of this window's state, shared with the other toolkit host
    /// (`viewer_host::native_window`, ADR 1920).
    pub(crate) state: WindowState,
    /// The machine's faces for characters of a tab's or a panel row's label the compiled-in face
    /// lacks, asked by file off this thread (ADRs 1406, 1418), and how many of them the window has
    /// registered with Qt.
    ///
    /// Qt's own fallback goes by *family*, and on a machine where the face covering a label shares
    /// its family name with Latin faces it picks one of those and draws boxes; the file the covering
    /// search names, registered with `QFontDatabase`, is what the tab strip and the panels are then
    /// set in.
    faces: viewer_host::machine_faces::MachineFaces,
    /// How many of [`Self::faces`] the C++ side has taken.
    faces_taken: usize,
    /// Which document the password prompt now on its way to the screen is about.
    ///
    /// The prompt is one `QDialog` and the answer comes back as a bare string, so this is how the
    /// answer finds a document that is not yet in the strip.
    prompting: DocumentId,
    /// Whether C++ owes this side a call to [`Host::arrive`]: the next of
    /// [`WindowState::arrivals`] may start, or [`Self::owes_its_report`] names a document.
    arrival_due: bool,
    /// Whether the next of [`WindowState::arrivals`] may start when [`Host::arrive`] is called.
    next_due: bool,
    /// The document in front whose frame `painted` found on the screen while it still owed what
    /// `viewer_host::report::owed` asks, answered on [`Host::arrive`] if it is still in front.
    owes_its_report: Option<DocumentId>,
    /// Whether the strip of documents has changed since C++ last asked.
    documents_moved: bool,
    /// The line above the page (ADR 11213).
    line: message_line::Line,
    /// Whether the last document was closed, so the window should go with it.
    closing: bool,
    /// Device pixels per logical pixel, from the screen Qt put the window on.
    scale: f32,
    /// Whether the reader wants the panel of three trees on the screen.
    ///
    /// **A wish, beside Table 29's *permission***. [`Host::chrome`] shows the panel only where the
    /// clause allows one and the person asked for one, so leaving full screen puts back what the
    /// reader had. `o` is the key, in all three hosts since ADR 0526.
    panel_shown: bool,
    /// The page mode a document that has just come to the front opens in, until the panel it asks
    /// for has been decided, which takes the collection the panels are built from.
    opening_mode: Option<pdf_model::viewer_preferences::PageMode>,
    /// The panel the C++ side is to turn to, once: what a document opened on or left full screen
    /// for. Which one is showing is the reader's from then on (ADR 9772).
    panel_asked: Option<Tab>,
    /// Which tab of the panel is in front, by its place in [`Tab::ALL`], as the C++ side says.
    panel_tab: usize,
    /// What the grant said about the job, for the dialogue that opens on it.
    ///
    /// `None` where none is running. Read once rather than queried per dialogue field, because
    /// every one of §12.2's Table 147 entries is a statement about the moment the dialogue opens.
    print: Option<PrintJob>,
    /// ISO 19005's conversion being chosen, for the dialogue `QtUpdate::archive_dialogue`
    /// announced; `None` where none is (ADR 1966).
    archive_choice: Option<viewer_host::archiving::Choosing>,
    /// The page the print job last asked for, rasterised and waiting for the C++ side.
    ///
    /// One at a time, for `viewer_ffi::Session`'s reason: an A4 page at 300 dots per inch is 35
    /// megabytes, and a print job draws a page, spools it and moves on.
    printed: Option<PrintedPage>,
    /// The page of the print job drawing on a thread of its own, until it is over (ADR 4127).
    sheet: Option<printing::Sheet>,
    /// A print job on the press's route, from the dialogue's close until the printer has answered
    /// (ADR 8958).
    press_print: Option<viewer_host::print_route::PressPrint>,
    /// `CLAUDE.md`'s *ask* level: what the standing question is about, and what it says.
    ///
    /// One at a time — the next is put up once this one is answered (ADR 9741) — and `None` while
    /// nothing is outstanding, so that a dialogue closed twice answers once.
    question: Option<(Asked, viewer_host::Question)>,
    /// RFC 0008 section 4.2's `app.alert` or `app.response` a script is waiting on: which
    /// document's, what that document is called, and what it asks — taken once, by the answer,
    /// so that a dialogue closed twice answers once (ADR 1628).
    script_question: Option<(DocumentId, String, viewer_core::ScriptQuestion)>,
    /// The script's dialogue is up, or asked for: it outlives a question withdrawn from under it
    /// until C++ has closed it, and its answer would be the next question's if that were put up
    /// meanwhile (ADR 9741).
    script_dialogue: bool,
    /// What to put above the entry, worded when the prompt is asked for and read once by C++.
    prompt: String,
    /// The most recent sentence for a person.
    message: String,
    /// The three trees.
    trees: [Vec<Flat>; PANELS],
    /// Why each of them is empty, where it is: [`viewer_host::panel::why_empty`]'s answer, kept as the
    /// rows are built.
    panels_empty: [Option<&'static str>; PANELS],
    /// The fields of the page being shown, as `Query::Fields` last answered.
    fields: Vec<FormField>,
    /// One entry per control, in the order the C++ side placed them.
    placed: Vec<Placement>,
    /// Which of them the C++ side has still to make again, by index (ADR 9750).
    remade: Vec<u32>,
    /// The file the controls were placed for: another file's are other controls, however alike
    /// its fields (ADR 9603).
    placed_in: Option<viewer_host::native_window::Sitting>,
    /// §12.5.6.14's open windows, as `Query::Popups` last answered.
    ///
    /// Kept rather than asked for twice: `refresh` compares this against the new answer to decide
    /// whether the C++ side has to rebuild the widgets, and `popups` then hands over what the
    /// comparison was made on. `viewer_core::PopupWindow` is `PartialEq`, which is the whole test.
    popups_shown: Vec<viewer_core::PopupWindow>,
    /// The file those are of: a copy's are equal to them, and are other notes (ADR 10348).
    popups_in: Option<viewer_host::native_window::Sitting>,
    /// The box of a note as Qt has it (ADR 11354).
    note_box: Option<viewer_host::noting::Shown>,
    /// How the words were marked whose bar's place is still to be asked for (ADR 11355).
    marked_by: Option<viewer_host::marked_bar::By>,
    /// A press on the page marks words, and its release brings the bar.
    marks_words: bool,
    /// What the row of buttons, the bar beneath it and the two fields last showed, or nothing
    /// before the window has asked.
    look: Option<viewer_host::tools::Look>,
    /// What the pointer was last over: §12.5.6.5's activation region, the page's text, or neither.
    ///
    /// Kept so that the cursor is changed when the answer changes rather than on every motion
    /// event, which is the same economy `viewer-gtk` makes for the same reason.
    under: viewer_host::Under,
    /// Where the pointer last was, device pixels of the viewport: the wheel's event carries no
    /// place, and over an `/F 3` picture that overflows its rectangle the wheel is the picture's
    /// (ADR 3901).
    pointer_at: Option<(f32, f32)>,
    /// Whether the pointer message being taken is over a check box's or a radio button's control,
    /// whose turning is what its press and its release do (ADR 10147).
    on_a_box: bool,
    /// Where the button came up on such a control, until the control says what it turned to.
    clicked_at: Option<(f32, f32)>,
    /// The menu that is open over the page or a tab (ADR 11212).
    context_menu: Option<viewer_host::context_menu::Opened>,
    /// The keys the core was last told of (ADR 1771).
    keys_told: pdf_model::view::Keys,
    /// What has changed since the C++ side last asked.
    update: QtUpdate,
    /// What the save chooser `QtUpdate::fresh_copy` asks for says and offers (ADRs 4219, 4331).
    fresh_copy_question: viewer_host::saving::FreshCopyQuestion,
    /// What the language question `QtUpdate::typing_language` asks for starts on (ADR 5125).
    typing_question: viewer_host::typing::Question,
    /// §14.7's tree on AT-SPI, brought up after the first frame and never before it (ADR 0623).
    pub(crate) accessibility: Option<viewer_accessibility::Bridge>,
    /// The page and viewport last published to it, so that a tree is not rebuilt per frame.
    pub(crate) spoken: Option<viewer_accessibility::Showing>,
    /// Where the window is on the screen, as Qt last reported it: the frame, then the contents.
    ///
    /// **The half of AT-SPI's geometry `viewer-gtk` has no answer for.** It is kept here rather
    /// than handed straight on because a `moveEvent` arrives before the first paint and the
    /// adapter does not exist until after it.
    pub(crate) window_at: Option<crate::access::WindowPlace>,
    /// Whether this window has the keyboard, as Qt last reported it — kept for `window_at`'s
    /// reason: the window is activated before the first paint, and the adapter does not exist
    /// until after it (ADR 1565).
    pub(crate) window_active: bool,
    /// The field and widget an assistive technology's click aimed the keyboard at, until C++
    /// asks for it after the drain (ADR 1566).
    pub(crate) aimed: Option<(pdf_model::view::FieldName, pdf_syntax::ObjectId)>,
    /// Where the page area's top-left corner sits in the window's contents, in device pixels, as Qt
    /// last reported it — the document node's transform, so a node is placed where the page is
    /// rather than at the contents' corner (ADR 1528).
    pub(crate) page_at: (f32, f32),
    /// Set from `accesskit_unix`'s own thread when a client asks for something.
    pub(crate) access_pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// A wheel's travel counted into whole notches of scroll as `viewer-gtk`'s controller counts
    /// it (ADR 2274).
    discrete_wheel: viewer_host::DiscreteWheel,
    /// The magnification at which every control on this page would fit its `/Rect`, where they do
    /// not fit now.
    ///
    /// **ADR 0245's third decision, on the far side of a bridge.** `viewer_host::ControlFit`
    /// computes it from what `Query::Fields` answers and what Qt says a control's minimum is, and
    /// the second of those two is the reason this host was the last to have it: a
    /// `minimumSizeHint` is a C++ value, so the numbers have to cross before the arithmetic can
    /// happen. `w` sends the answer as `Zoom::Scale`, as it does in `viewer-gtk`; it is offered
    /// rather than applied, because a viewer that magnified a page by itself because a form is on
    /// it would be answering a question nobody asked (rule 5).
    fit_magnification: Option<f32>,
    /// The frame of a transition in flight, which is what this window shows instead of a page;
    /// the presentation pump rasterises it (`viewer_host::presentation_pump`, ADR 2300).
    ///
    /// A whole `Raster` rather than a display list, because what crosses this bridge is pixels:
    /// `collect_frames` hands the C++ sink borrowed slices and a transition frame has to be
    /// somewhere for that borrow to point at.
    playing: Option<viewer_core::PagePixels>,
    /// Whether the bar of a document still opening past `WARN` has been said on the terminal,
    /// which it is once, the moment it goes up.
    bar_said: bool,
    /// §14.8.2.5's text between the key that copied it and the C++ side taking it to `QClipboard`.
    ///
    /// Empty at every other moment, because `take_clipboard` clears it: this is a hand-over and
    /// not a second clipboard. `viewer-ui` keeps its string for a different reason — it is what
    /// Ctrl + V pastes into a field — and this host pastes with `QLineEdit`'s own binding, so
    /// there is nothing here to keep.
    clipboard: String,
    /// The document the file dialogue that is up was opened over: the one whose attachments the
    /// removal lists (ADR 9743), or the one a file is chosen for (ADR 9993).
    /// With the names a removal is chosen from, and none for a file to attach.
    files_of: Option<viewer_host::OpenedOver<Vec<String>>>,
    /// The file the dialogue of *Save a Copy…* asks about.
    copy_of: Option<viewer_host::OpenedOver<Option<viewer_host::clean::Copying>>>,
    /// The list that is up with the file it was put up over, what it shows, and what stands in it.
    list: Option<(
        viewer_host::OpenedOver<viewer_host::list_dialogue::ListOf>,
        viewer_host::list_dialogue::ListAsked,
        viewer_host::list_dialogue::ListAnswer,
    )>,
    /// The files chosen by that list's second button, until its answer.
    list_files: Vec<PathBuf>,
    /// §12.5.6.6's annotation being typed into, and what it said when that began, with the file it is an
    /// object of: the letters go to no other file's annotation of the same number (ADRs 9603, 11313).
    free_text: Option<(viewer_host::OpenedOver<pdf_syntax::ObjectId>, String)>,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Host")
            .field("path", &self.state.showing.path)
            .field("dirty", &self.state.showing.dirty)
            .field("placed", &self.placed.len())
            .finish_non_exhaustive()
    }
}

/// One `[x0, y0, … x3, y3]` as the bridge carries it.
fn quad(corners: [f32; 8]) -> QtQuad {
    QtQuad {
        x0: corners[0],
        y0: corners[1],
        x1: corners[2],
        y1: corners[3],
        x2: corners[4],
        y2: corners[5],
        x3: corners[6],
        y3: corners[7],
    }
}

/// Every flag clear, which is what `take_update` leaves behind.
fn nothing_changed() -> QtUpdate {
    QtUpdate {
        frame: false,
        panels: 0,
        changes: false,
        controls: false,
        chrome: false,
        popups: false,
        note_box: false,
        marked: noting::NOTHING,
        cursor: false,
        tools: false,
        title: false,
        status: false,
        password: false,
        question: false,
        script_question: false,
        menu: false,
        window: false,
        clipboard: false,
        find_bar: false,
        notices: false,
        said: false,
        find_command: false,
        type_a_page: false,
        print_dialogue: false,
        archive_dialogue: false,
        documents: false,
        choose_document: false,
        files: 0,
        copy: false,
        list: false,
        free_text: false,
        smaller: false,
        settings: false,
        settings_moved: false,
        hears_settings: false,
        fresh_copy: false,
        typing_language: false,
        placement: false,
        beep: false,
        list_opens: -1,
    }
}

/// A colour component in `0.0..=1.0` as the 0..=255 level a `QColor` takes.
///
/// Shared by `pdf_render::SURROUND` and Table 166's `/C`, because two roundings of one convention
/// is exactly the kind of thing that comes to differ by a level and be argued about.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a colour component in 0..=1 scaled by 255"
)]
fn level(component: f32) -> u8 {
    (component.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// A colour as Qt's `QRgb` takes it, `0xRRGGBB`.
fn packed(colour: pdf_render::Color) -> u32 {
    u32::from(level(colour.r)) << 16 | u32::from(level(colour.g)) << 8 | u32::from(level(colour.b))
}

/// What to call the document in a title bar: its file name, or the whole path where it has none.
fn named(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl Host {
    /// Reads the document's bytes and builds the host around them.
    ///
    /// **The document opens here, on a thread of its own, and page one is interpreted there**
    /// (ADR 1539): Qt's application, its window and the first resize take longer than the open
    /// does, and need nothing of it. The thread's `Viewer` has no viewport, so nothing is drawn
    /// until the first resize joins it — the viewport's size decides the resolution page one is
    /// rasterised at, and a page drawn at a guessed size would be drawn twice. The sequence is
    /// [`Launch`], which `viewer-gtk` and the C window start alike, so the launch timelines
    /// measure the same thing (ADR 2172).
    ///
    /// `reader` is the reader's policy words, which become their commands on that thread and
    /// before the document (ADR 1580); what a named directory refused is said on the terminal.
    ///
    /// # Errors
    ///
    /// [`HostError::Unreadable`] where the file named cannot be read.
    pub fn open(
        path: &Path,
        fragment: Option<String>,
        widget_appearances: WidgetAppearances,
        settings: viewer_host::Settings,
        reader: viewer_host::ReaderWords,
        trace: Trace,
    ) -> Result<Self, HostError> {
        Self::open_beside(
            viewer_host::Ahead::page_sized(),
            path,
            fragment,
            widget_appearances,
            settings,
            reader,
            trace,
        )
    }

    /// [`Self::open`] with the drawing beside the read handed in: a test hands in one that holds the
    /// read, so that it does not hang on how fast its machine reads (ADR 11214).
    fn open_beside(
        ahead: viewer_host::Ahead,
        path: &Path,
        fragment: Option<String>,
        widget_appearances: WidgetAppearances,
        settings: viewer_host::Settings,
        reader: viewer_host::ReaderWords,
        trace: Trace,
    ) -> Result<Self, HostError> {
        // Open on disk rather than read whole: the core reads what page one needs through the
        // handle, and the file's size stops being the launch's cost (ADR 0809).
        let bytes =
            pdf_syntax::FileBytes::on_disk(path).map_err(|error| HostError::Unreadable {
                path: path.to_owned(),
                error: error.to_string(),
            })?;
        trace.say(
            Topic::Launch,
            format_args!("opened {} bytes of {} on disk", bytes.len(), path.display()),
        );
        let launch = Launch::start_beside(
            ahead,
            bytes,
            fragment,
            widget_appearances,
            settings,
            reader,
            Refusals::Held,
            // This window plays a sound itself where its helper is there (ADR 3417), and shows
            // a clip's pictures itself too (ADR 3562).
            viewer_host::sound::Hearing::of_a_showing_window(),
        );
        Ok(Self {
            state: launch.state(path, trace),
            // No thread and nothing read until a label holds a character the compiled-in face
            // lacks, and then off this thread (ADR 1406).
            faces: viewer_host::machine_faces::MachineFaces::new(),
            faces_taken: 0,
            prompting: DOCUMENT,
            arrival_due: false,
            next_due: false,
            owes_its_report: None,
            documents_moved: false,
            line: message_line::Line::default(),
            closing: false,
            scale: 1.0,
            // The panel is what this window opens with, and `o` is what takes it away.
            // Nothing is shown beside the page until the document says which panel it opens on
            // (`Tab::at_opening`, ADR 9772); `o` is the reader's own way in.
            panel_shown: false,
            opening_mode: None,
            panel_asked: None,
            panel_tab: 0,
            print: None,
            archive_choice: None,
            press_print: None,
            printed: None,
            sheet: None,
            question: None,
            script_question: None,
            script_dialogue: false,
            prompt: String::new(),
            message: String::new(),
            trees: std::array::from_fn(|_| Vec::new()),
            panels_empty: [None; PANELS],
            fields: Vec::new(),
            placed: Vec::new(),
            remade: Vec::new(),
            placed_in: None,
            popups_shown: Vec::new(),
            popups_in: None,
            note_box: None,
            marked_by: None,
            look: None,
            under: viewer_host::Under::Nothing,
            pointer_at: None,
            on_a_box: false,
            clicked_at: None,
            context_menu: None,
            keys_told: pdf_model::view::Keys::default(),
            update: nothing_changed(),
            fresh_copy_question: viewer_host::saving::FreshCopyQuestion::default(),
            typing_question: viewer_host::typing::Question::default(),
            accessibility: None,
            spoken: None,
            window_at: None,
            window_active: false,
            aimed: None,
            page_at: (0.0, 0.0),
            access_pending: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            discrete_wheel: viewer_host::DiscreteWheel::default(),
            fit_magnification: None,
            playing: None,
            bar_said: false,
            // Table 147's and Table 29's own defaults, replaced by what the catalog states the
            // moment the document opens.
            clipboard: String::new(),
            files_of: None,
            copy_of: None,
            list: None,
            list_files: Vec::new(),
            free_text: None,
            marks_words: false,
        })
    }
}

/// What Qt does inside the methods the two toolkit hosts share: the update flags the C++ side reads
/// for the status line and the frame, the drain, and a flag the next drain reads for the next open
/// (ADR 1920).
///
/// Each forwards to this host's own method of the same name, which a path through the type
/// reaches before the trait's: inherent methods are looked up first.
impl NativeWindow for Host {
    fn state(&self) -> &WindowState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WindowState {
        &mut self.state
    }

    fn say(&mut self, what: &str) {
        Self::say(self, what);
    }

    fn on_the_desktop(&mut self, told: OnTheDesktop) {
        let (paths, gone) = match told {
            OnTheDesktop::Opened(path) => (vec![path], false),
            OnTheDesktop::Forgotten(paths) => (paths, true),
        };
        for path in paths {
            crate::bridge::ffi::tell_the_desktop(&path.to_string_lossy(), gone);
        }
    }

    fn note(&mut self, what: &str) {
        if !what.is_empty() {
            viewer_host::trace_line!("note: {what}");
        }
    }

    fn shows_the_strip(&self) -> bool {
        true
    }

    fn message_row(&self) -> u32 {
        self.line.height(self.scale)
    }

    fn bar_row(&self) -> u32 {
        self.line.bar(self.scale)
    }

    fn change_the_room(&mut self, change: viewer_host::message_line::room::Change, scrolled: bool) {
        self.line.scrolls = scrolled.then_some(change.by);
    }

    fn decide_the_press(&mut self, press: viewer_host::Press) {
        use viewer_host::Press;
        match press {
            Press::Key(key, held) => {
                self.decide_the_key(key, held);
            }
            Press::Pointer(at, action) => {
                let pointed = viewer_host::annotating::carry_out(self, at, action);
                if !self.after_the_gesture(pointed) {
                    self.dispatch(Command::Pointer { at, action });
                }
            }
            Press::Click(at) => self.click_at(at),
            Press::Measure(at) => self.measure_now(at),
            Press::Chosen(index) => self.choose_command(index),
            Press::Type(at) => {
                let pointed = viewer_host::annotating::type_at(self, at);
                self.after_the_gesture(pointed);
            }
            Press::Act(act) => self.window_act(act),
            // This window keeps none under a number.
            Press::Own(_) => {}
        }
    }

    fn dispatch(&mut self, command: Command) {
        Self::dispatch(self, command);
    }

    fn later_open_the_next(&mut self) {
        Self::later_open_the_next(self);
    }

    fn repaint(&mut self) {
        self.update.frame = true;
        // What lies over the page and beside it is drawn from the same state.
        self.mind_the_popups();
    }

    fn offer_to_archive(&mut self, choosing: viewer_host::archiving::Choosing) {
        self.offer_the_archive_choice(choosing);
    }

    fn offer_preferences(&mut self) {
        self.update.settings = true;
    }

    /// Qt watches the folder itself, on its own loop, so no thread of this program's waits.
    fn hears_the_settings(&mut self) -> Option<Box<dyn FnMut() -> bool + Send>> {
        self.update.hears_settings = true;
        None
    }

    fn settings_moved(&mut self) {
        self.update.settings_moved = true;
    }

    fn offer_fresh_copy(&mut self, question: &viewer_host::saving::FreshCopyQuestion) {
        self.fresh_copy_question = question.clone();
        self.update.fresh_copy = true;
    }

    fn ask_typing_language(&mut self, question: &viewer_host::typing::Question) {
        self.typing_question = question.clone();
        self.update.typing_language = true;
    }

    fn opened(&mut self, document: DocumentId, pages: usize, queue: &mut VecDeque<Command>) {
        Self::opened(self, document, pages, queue);
    }

    fn password_required(&mut self, document: DocumentId) {
        Self::password_required(self, document);
    }

    fn choose_where(&mut self, copying: viewer_host::clean::Copying) {
        self.ask_for_a_copy(Some(copying));
    }

    fn put_the_question(&mut self, about: Asked, words: &viewer_host::Question) {
        Self::put_the_question(self, about, words);
    }

    fn bring_to_front(&mut self, document: DocumentId, queue: &mut VecDeque<Command>) {
        if self.take_the_front(document, false) {
            queue.push_back(Command::Focus(document));
            self.state.panels.owe_every();
        }
    }

    fn close_unasked(&mut self, closing: viewer_host::unsaved::Closing) {
        match closing {
            viewer_host::unsaved::Closing::Tab => self.close_the_front(),
            viewer_host::unsaved::Closing::Window => self.close_the_window(),
        }
    }

    fn stop_presenting(&mut self) {
        if self.state.presenting.full_screen() {
            self.present_or_stop();
        }
    }

    /// One dialogue, so one question at a time.
    fn question_waiting(&self) -> bool {
        self.question.is_some()
    }

    /// One dialogue for the scripts of every document, so one of their questions at a time.
    fn script_question_waiting(&self) -> bool {
        self.script_dialogue
    }

    fn withdraw_script_question(&mut self, document: DocumentId) {
        Self::withdraw_script_question(self, document);
    }

    fn beep(&mut self, document: DocumentId, sound: pdf_model::view::Sound) {
        Self::beep(self, document, sound);
    }

    fn retitle(&mut self) {
        self.update.title = true;
    }

    /// Nothing to push: the C++ side reads the bar from `Host::loading_permille` whenever it
    /// reads the status line, and a draw that has ended has no share to show (ADR 1825).
    fn show_the_drawing(&mut self) {}

    fn show_smaller(&mut self) {
        self.update.smaller = true;
    }

    /// A flag: the window asks `place_window` with its own extents, which Rust does not know, and
    /// obeys `/CenterWindow` there too (ADR 1429).
    fn fit_the_window(&mut self) {
        self.update.placement = true;
    }

    /// Nothing here: `place_window` centres the window at the frame that fits it, where its own
    /// extents are known (ADR 1429).
    fn asked_to_centre(&mut self) {}

    /// The window's chrome and panel are the C++ side's, read from `Host::chrome` on the flag,
    /// and full screen is said here, where `viewer-gtk` says it as it shows the mode.
    /// Flagged, and the window asks `Host::chrome` what it may look like now.
    fn apply_the_chrome(&mut self) {
        self.update.window = true;
    }

    fn show_the_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        self.opening_mode = Some(mode);
        if self.state.presenting.full_screen() {
            self.say("presenting full screen (§7.7.2's FullScreen page mode) — Escape comes back");
        }
        self.update.window = true;
    }

    fn drain(&mut self, queue: VecDeque<Command>) {
        Self::drain(self, queue);
    }

    fn prepare(&mut self) {
        Self::prepare(self);
    }

    fn show_the_opening(&mut self) {
        Self::show_the_opening(self);
    }

    /// The bar is the C++ side's, drawn from `Host::loading_permille`, which has nothing to show
    /// once the document is joined; what is this side's is whether it was ever said.
    fn take_down_the_bar(&mut self) -> bool {
        self.bar_said
    }

    fn open_list(&mut self, field: &pdf_model::view::QualifiedName) {
        self.list_opens(field);
    }

    fn print(
        &mut self,
        pages: usize,
        grant: viewer_host::print_submission::PrintGrant,
        scaling_held: bool,
    ) {
        self.showing_what_would_print(pages, grant.fidelity(), scaling_held);
        // The grant itself, which a submission over IPP is made under (ADR 8958).
        if let Some(job) = self.print.as_mut() {
            job.granted(grant);
        }
    }

    /// A flag for the C++ side, which owns the clipboard, because Rust never calls a Qt object.
    fn to_clipboard(&mut self, text: String) {
        self.clipboard = text;
        self.update.clipboard = true;
    }

    /// Nothing to arm: the timer `Host::drawing_wait` sets looks for a server's answer and a
    /// conversion's report whenever one is out (ADRs 1291, 1954).
    fn look_for_answers(&mut self) {}

    /// This window plays §13.3's sound itself, through the sound helper (ADR 3329).
    ///
    /// **No wake**: what the player says is taken in on the timer `Host::drawing_wait` sets,
    /// which [`WindowState::answers_interval`] holds at `viewer_host::sound::LOOK` while a sound is
    /// decoded or sounds. A wake from the player's thread into `QApplication::exec` would cost
    /// this crate a second hand-written `unsafe` token — `drawing`'s `device_lane`'s reason — so
    /// the trait's own wake, which wakes nothing, stands.
    fn plays_sounds(&self) -> bool {
        true
    }

    /// No wake here either, for the same reason: the timer `Host::drawing_wait` arms looks at the
    /// clip's next time, and at the decoding thread's queue while it has queued nothing (ADR 3562).
    fn look_at_the_pictures(&mut self) {
        self.show_the_pictures();
    }

    fn ask_for_a_script(&mut self, document: DocumentId, question: viewer_core::ScriptQuestion) {
        Self::ask_for_a_script(self, document, question);
    }
}
