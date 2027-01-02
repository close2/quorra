//! The window, and everything that crosses [`viewer_core`]'s boundary to fill it.
//!
//! One `Viewer`, one `render-cpu` rasteriser, and GTK4 widgets on the other side. The loop is the
//! one `viewer-ui` and `tests/headless.rs` already run — a command in, the events it produced out,
//! and the ones asking for work answered until nothing is left — because the vocabulary is what is
//! being tested and a host that invented its own scheduling would be testing that instead.
//!
//! # Where the pixels go
//!
//! A [`gtk4::Overlay`] whose main child is a [`gtk4::Fixed`]. The page is a [`gtk4::Picture`]
//! inside the `Fixed`, moved to the origin [`viewer_core::Query::Frame`] reports; §12.7's
//! controls are `Fixed` children at their widgets' own rectangles. On top of both is a
//! [`gtk4::DrawingArea`] that cannot be targeted by input and draws nothing but chrome —
//! the selection, the focus ring — in the platform's own colour.
//!
//! That third layer is also where the viewport's *size* comes from: `GtkDrawingArea::resize` is
//! the only size signal GTK4 gives application code without subclassing a widget, and subclassing
//! is a larger thing to take on than one signal is worth.
//!
//! **`#![forbid(unsafe_code)]` is not what rules subclassing out** — checked by writing the
//! subclass rather than by reading the attribute (ADR 0623). `#[glib::object_subclass]` expands to
//! `unsafe impl` and `unsafe` blocks, but the `unsafe_code` lint does not fire on a proc-macro's
//! expansion, so a `GObject` implementing `gtk4::Accessible` compiles in this crate today with the
//! `forbid` untouched. The reason not to subclass is a judgement about cost, which is a different
//! kind of claim from a compiler-enforced impossibility — and stating the second where only the
//! first is true is how a floor gets written down that nobody re-checks (trap 17, and ADR 0508's
//! rule paying a third time).
//!
//! # The modules
//!
//! This file is the [`Host`] and the state it keeps between two callbacks; what it does is in its
//! children, each named by what it is (ADR 1906). The launch is `opening`, the loop `react`, the
//! drawing thread's side `drawing`, and the pictures a frame puts up `stand_in`; §12.4.4's clock
//! is `presentation`; the window's widgets, title and chrome are `window`, and what a person does
//! to it is `input`. The strip of documents is `tabs`, the eight panels `panels`, the find bar
//! `find`; the controls over the page are `forms`, the popups `notes`, and a note's rich text
//! `rich_text`. What the window asks a person is `questions`, the dialogue of settings `settings`, the
//! timer a document's request is looked for on `requests`, and what is printed `printing`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use pictures::ShowsPictures;

use gtk4::glib;
use pdf_model::view::WidgetAppearances;
use viewer_core::{Command, DocumentId};
use viewer_host::native_window::{
    Asked, DOCUMENT, Launch, NativeWindow, OnTheDesktop, Refusals, Showing, WindowState,
};

use crate::controls::Placed;
use viewer_host::panel::{self, Miniatures};
use viewer_host::trace::{Topic, Trace};

pub(crate) mod annotating;
#[cfg(test)]
mod archive_in_the_worker;
#[cfg(test)]
mod choice_rows_tests;
#[cfg(test)]
mod chrome_tests;
mod command_list;
mod commands;
mod context_menu;
#[cfg(test)]
mod context_menu_tests;
mod drawing;
#[cfg(test)]
mod early_zoom_tests;
#[cfg(test)]
mod late_answers_tests;
pub(crate) mod lists;
#[cfg(test)]
mod note_box_tests;
mod observation;
#[cfg(test)]
mod opening_panel_tests;
#[cfg(test)]
mod print_losses_tests;
#[cfg(test)]
mod ribbon_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod signature_report_tests;
#[cfg(test)]
mod turned_controls_tests;
#[cfg(test)]
mod undo_words_tests;
/// The check a test makes before it spawns another package's worker program (trap 10, ADR 4750).
#[cfg(test)]
use crate::worker_programs;
pub use drawing::device_lane;
pub use hearing::confined_side;
mod find;
mod finds;
mod forms;
mod fresh_copy;
mod hearing;
pub(crate) use fresh_copy::fresh_copy_chooser;
mod comments;
mod input;
pub(crate) mod media_window;
mod message_line;
#[cfg(test)]
mod message_line_tests;
mod notes;
mod noting;
mod opening;
mod panels;
pub(crate) mod pictures;
#[cfg(test)]
mod played_here;
mod presentation;
pub(crate) mod pressed_at;
pub(crate) mod printing;
pub(crate) mod questions;
mod react;
#[cfg(test)]
mod replaced_file;
mod requests;
mod ribbon;
mod rich_text;
mod settings;
#[cfg(test)]
mod shown_here;
mod signature_strip;
#[cfg(test)]
mod signature_strip_tests;
pub(crate) mod smaller;
mod sounds;
pub(crate) mod stand_in;
mod tabs;
#[cfg(test)]
mod test_application;
#[cfg(test)]
mod tests;
mod text_box;
pub(crate) mod tools;
#[cfg(test)]
mod trusted_lists_shift_t;
mod typing;
#[cfg(test)]
mod typing_tests;
/// The language question's shared test support, which the confined window's tests read too.
#[cfg(test)]
pub(crate) use typing_tests::{typed_note, typing_question};
mod window;

pub(crate) use input::{SYSTEM, in_widget, key_pressed, modifiers};
pub(crate) use notes::{NoteEditor, PlacedPopup, keys_held, note_place};
pub(crate) use panels::{dim_the_empty, notebook_page};
/// The registered application the confined window's tests open it on, as this window's do.
#[cfg(test)]
pub(crate) use test_application::registered as test_application_registered;
pub(crate) use typing::typing_question;
/// The check the confined window's tests make before they spawn `pdf-view-worker` (trap 10, ADR
/// 4750), here because the shared check is compiled once per crate, as this module.
#[cfg(test)]
pub(crate) fn require_the_view_worker() {
    worker_programs::require(&worker_programs::VIEW);
}
/// The scale a page is drawn at and the extent it is shown at, which the confined window reads as
/// this one does (ADR 2250).
pub(crate) use find::find_bar_without_a_list;
pub(crate) use questions::{
    beep, closes_on_escape, password_window, question_window, script_window,
};
use window::build_window;
pub(crate) use window::{chrome_layer, logical, panel_notebook, surface_scale};

/// Queues `call` on GTK's main context from another thread — a decoding, playing or drawing
/// thread's wake — so that it runs on the thread that turns the context, where the windows its
/// thread-local list holds live (ADR 4096).
///
/// Never `MainContext::invoke`: where the context has no owner at that moment, `invoke` runs the
/// call at once on the waking thread, whose list is empty, so the wake is lost; and for the call's
/// length that thread owns the context, so GTK's own thread panics at its next local source. A
/// loop that owns its context throughout, as `gtk4::Application::run` does, never meets either; a
/// loop that turns it one iteration at a time meets both. The priority is `invoke`'s own.
pub(crate) fn on_gtk_s_thread(call: fn()) {
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        call();
        glib::ControlFlow::Break
    });
}

/// What a window does with the word a person pressed on one of `Host::put_a_question`'s two
/// buttons.
///
/// Boxed and reference-counted because the dialogue outlives the call that built it: GTK holds the
/// closure in two places — each button, and the handler for a window closed without pressing
/// either — and neither may capture the `Host`, so what each captures is this and the weak handle
/// beside it.
type Answered = Rc<dyn Fn(&mut Host, bool)>;

/// The window as delivered: its size in logical pixels, an 800 × 1000 page
/// viewport, `quorra`'s, with the side panel beside it and the strip and status line above and below
/// (ADR 3105), and the form of its tools.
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

/// The document named on the command line, opening — and its first page interpreted — on a thread
/// of its own while GTK comes up (ADR 1539).
///
/// **The launch path's overlap, in this window's shape.** What GTK needs before a first allocation
/// — the display, the theme, the window, its realisation — is 90 to 140 ms under Xvfb, and none of
/// it needs the document, so the open is started before `Application::run`. The sequence is
/// [`Launch`], which `viewer-qt` and the C window start alike (ADR 2172); what is this window's is
/// the path it names and the error an unreadable one is.
#[derive(Debug)]
pub struct Opening {
    /// What was named.
    path: PathBuf,
    /// The document opening on its thread, until the first allocation joins it.
    launch: Launch,
}

impl Opening {
    /// Opens the file and starts the thread that opens the document in it.
    ///
    /// `reader` is the reader's policy words, which become their commands on that thread and
    /// before the document (ADR 1580); what a named directory refused is said in the window at the
    /// join, and on the terminal with it.
    ///
    /// # Errors
    ///
    /// [`HostError::Unreadable`] where the file named cannot be read.
    pub fn start(
        path: &Path,
        fragment: Option<String>,
        widget_appearances: WidgetAppearances,
        settings: viewer_host::Settings,
        reader: viewer_host::ReaderWords,
    ) -> Result<Self, HostError> {
        // This window plays a sound itself where its helper is there (ADR 3417), shows a clip's
        // pictures itself too (ADR 3545), and in a window of their own where the rendition asks
        // for one (ADR 3587).
        let hearing =
            viewer_host::sound::Hearing::of_a_window_opening_windows(media_window::SCREENS);
        Self::start_hearing(
            viewer_host::Ahead::page_sized(),
            path,
            fragment,
            widget_appearances,
            settings,
            reader,
            hearing,
        )
    }

    /// [`Self::start`] with the drawing beside the read and who plays a clip settled by the caller: a
    /// test hands in a drawing that holds the read, so that it does not hang on how fast its machine reads
    /// (ADR 11214), and the second is not settled by a look for the sound helper beside this executable: a test of what the window shows states the player it
    /// shows for, so its result does not depend on which programs the build that ran it built
    /// (ADR 4789).
    fn start_hearing(
        ahead: viewer_host::Ahead,
        path: &Path,
        fragment: Option<String>,
        widget_appearances: WidgetAppearances,
        settings: viewer_host::Settings,
        reader: viewer_host::ReaderWords,
        hearing: viewer_host::sound::Hearing,
    ) -> Result<Self, HostError> {
        #[cfg(test)]
        let reader = viewer_host::ReaderWords {
            side: hearing::side_under_test(),
            ..reader
        };
        // Open on disk rather than read whole: the core reads what page one needs through the
        // handle, and the file's size stops being the launch's cost (ADR 0809).
        let bytes =
            pdf_syntax::FileBytes::on_disk(path).map_err(|error| HostError::Unreadable {
                path: path.to_owned(),
                error: error.to_string(),
            })?;
        Ok(Self {
            path: path.to_owned(),
            launch: Launch::start_beside(
                ahead,
                bytes,
                fragment,
                widget_appearances,
                settings,
                reader,
                Refusals::Held,
                hearing,
            ),
        })
    }
}

/// What the chrome layer draws, kept apart from the [`Host`] on purpose.
///
/// GTK draws from its own main loop, so a draw function that reached into the host would borrow
/// it at a moment nothing else chose. This is the one piece of state both sides touch, it is
/// written only by [`Host::refresh`] and read only by the draw function, and keeping it separate
/// is what makes that provable rather than argued.
#[derive(Debug, Default)]
pub(crate) struct Chrome {
    /// §12.5.6.10's target: what is selected, in device pixels of the viewport.
    selection: Vec<[f32; 8]>,
    /// Every occurrence of the find bar's string on this page, in the same pixels.
    ///
    /// Beside the selection rather than folded into it, because the two say different things and
    /// a person needs both at once: these are *where else* the word is and the selection is
    /// *which one you are on*. Drawn first and fainter, so the current occurrence reads as the
    /// one the platform's own selection colour is over.
    matches: Vec<[f32; 8]>,
    /// Annex O's `highlight`: the rectangles the URI's fragment named, in the same pixels.
    ///
    /// Table Annex O.4 leaves what one looks like to a processor — "\[t]he nature of the
    /// highlighting is implementation-dependent" — and this platform's honest answer is the same
    /// one it gives a match: the theme's own colour at an alpha of its own, because GTK exposes no
    /// second colour to ask for.
    highlights: Vec<[f32; 8]>,
    /// §12.5.1's ring, in the same pixels.
    focus: Option<[f32; 8]>,
    /// §12.9's traced path — the points a person has put down while measuring — in the same
    /// pixels.
    ///
    /// **The rubber band, which is chrome and not a message.** The clause states no state for a
    /// viewer to be in, so the points are the host's (`viewer_host::Measuring`) and what they look
    /// like is this platform's; `viewer_core::Query::Measure` answers what they *mean* and never
    /// sees a pixel of this. Drawn over everything else, because it is the one shape a person is
    /// making rather than one the document or a search put there (ADR 1264).
    measuring: Vec<[f32; 2]>,
    /// The annotation a person holds to delete, move or resize, as `viewer_host::Annotating`
    /// outlines it — where it is, or where the drag in progress would put it — in the same pixels.
    /// Its handles are this platform's to draw (ADR 8389).
    held: Option<[f32; 8]>,
    /// The frames round what is signed or looks so, and the shade while a card is open
    /// (`viewer_host::signature_strip`), in the same pixels.
    over: viewer_host::signature_strip::Over,
    /// Where the box over the page stands, in logical pixels: it is beneath this layer, and the shade
    /// leaves it light.
    card: Option<[f64; 4]>,
    /// Device pixels per logical pixel, because GTK draws in logical ones.
    scale: f64,
}

impl Chrome {
    /// The shapes the confined window was last answered with, at `scale` (ADR 5069); it measures
    /// nothing, so the rubber band stays empty.
    pub(crate) fn mark(&mut self, marked: viewer_host::answering::Marked, scale: f64) {
        self.selection = marked.selection;
        self.matches = marked.matches;
        self.highlights = marked.highlights;
        self.focus = marked.focus;
        self.scale = scale;
    }

    /// The annotation held, outlined where `viewer_host::Annotating` puts it, or nothing held.
    pub(crate) const fn hold(&mut self, held: Option<[f32; 8]>) {
        self.held = held;
    }

    /// The held annotation's outline, as drawn.
    #[cfg(test)]
    pub(crate) const fn held(&self) -> Option<[f32; 8]> {
        self.held
    }

    /// The selection's shapes, as drawn.
    #[cfg(test)]
    pub(crate) fn selection(&self) -> &[[f32; 8]] {
        &self.selection
    }

    /// The find bar's places, as drawn.
    #[cfg(test)]
    pub(crate) fn matches(&self) -> &[[f32; 8]] {
        &self.matches
    }
}

/// What one of [`Tab`](viewer_host::panel::Tab)'s panels turned out to hold.
///
/// Two shapes rather than one, because §12.3.4's is genuinely not a tree: five of the panels are
/// a [`panel::PanelRow`] apiece, that one is a page count whose pictures are fetched a row at a
/// time, and the comments fill themselves. Collapsing them would mean either a row type carrying a
/// picture nobody else has or a list of miniatures decoded before anybody looked at one, and
/// `CLAUDE.md` section 2 forbids the second.
#[derive(Debug)]
enum Panel {
    /// A tree of rows.
    Rows(Vec<panel::PanelRow>),
    /// §12.3.4: how many pages there are. The miniatures come from [`Host::page_sink`].
    Pages(usize),
    /// Every comment, which fills itself while it is seen ([`comments`]).
    Comments,
    /// Every find of the words in the bar ([`finds`]).
    Finds,
}

/// The widgets, held so that the loop can put things in them.
#[derive(Debug)]
struct Ui {
    /// Opt-in refresh-to-paint observation, shared with existing input diagnostics.
    probe: Rc<window::ZoomProbe>,
    /// The toplevel.
    window: gtk4::ApplicationWindow,
    /// The page and the form controls.
    fixed: gtk4::Fixed,
    /// §12.5.6.14's popup windows, in a layer of their own over the page.
    ///
    /// Not in [`Ui::fixed`], and the reason is in `build_window`: a `GtkFixed` measures its
    /// children and a window the document put beside the page would then decide how wide the
    /// window is.
    popups: gtk4::Fixed,
    /// The pixels of every page Table 29's arrangement is showing, one widget apiece.
    ///
    /// Grown when a layout puts more pages on the screen and never shrunk — a `GtkPicture` with
    /// no paintable and `set_visible(false)` costs a hidden widget, and destroying and rebuilding
    /// them on every scroll would churn the widget tree at scroll speed.
    pictures: Vec<gtk4::Picture>,
    /// The textures those widgets show, each kept until its pixels change (ADR 10122).
    textures: crate::page::Textures,
    /// The layer that measures the viewport and draws the interactive chrome.
    chrome: gtk4::DrawingArea,
    /// Where each of [`viewer_host::Tab`]'s panels goes, in [`viewer_host::Tab::ALL`]'s order.
    ///
    /// A slot apiece rather than six named fields, because the list of panels is
    /// `viewer_host::Tab` and a second list here would be a second thing to keep level with the
    /// other two hosts. [`Tab::index`](viewer_host::panel::Tab::index) is what addresses one.
    slots: Vec<gtk4::Box>,
    /// The panels' notebook — Table 29's "any other window", and what the page mode opens.
    tabs: gtk4::Notebook,
    /// The strip of open documents, one notebook page apiece.
    ///
    /// A real [`gtk4::Notebook`] rather than a row of buttons, because a notebook is what this
    /// platform's tab strip *is* — keyboard traversal, the overflow arrows, the theme's own
    /// spacing — and the one thing it wants that this window cannot give it is a separate widget
    /// tree per page. There is one view here and it holds whichever document is in front, so
    /// every page but the current one is an empty [`gtk4::Box`] and [`Ui::split`] is moved into
    /// the page that becomes current. Reparenting on a tab change costs one allocation and
    /// happens when a person clicks; keeping a panel tree, a page picture and a set of controls
    /// per document would cost them all the time (ADR 1264).
    ///
    /// Its own tabs are hidden while one document is open, so a window that opened one file looks
    /// exactly as it did before this existed.
    documents: gtk4::Notebook,
    /// The splitter it sits in, because full screen takes the notebook *out* rather than hiding
    /// it: a `GtkPaned` keeps a position that was set, and a hidden child would leave the space.
    split: gtk4::Paned,
    /// The page's own half of that splitter, held across the times it is not in it.
    ///
    /// Table 158's `/Direction` `N` takes it out — "\[t]he entire window region shall be dedicated
    /// to the file navigation view" — the same way full screen takes the notebook out, and for
    /// the same reason: a `GtkPaned` keeps a position that was set (ADR 1252).
    page_area: gtk4::Overlay,
    /// The page's area and the strip beside it, under the line.
    beside: gtk4::Box,
    /// The strip that says who signed.
    strip: signature_strip::StripWidgets,
    /// The line above the page and its place (ADR 11213).
    message: message_line::Place,
    /// The tools beside the page, which are what §12.2's `/HideToolbar` hides here with the find
    /// bar.
    tools: tools::ToolWidgets,
    /// The key table's command menus, which are what §12.2's `/HideMenubar` hides here.
    ///
    /// Apart from [`Ui::levels`] because the flag reaches one and not the other: the commands are
    /// the producer's to hide, every one still on its key, and the levels are the reader's
    /// (A2234, ADR 6189).
    commands: commands::CommandMenus,
    /// *What This Document May Do*, which stands here while §12.2's `/HideMenubar` has taken
    /// [`Ui::commands`]: no document hides the reader's own levels (ADR 6189).
    levels: gtk4::Button,
    /// The separator and the status label, which are §12.2's `/HideWindowUI`.
    status_bar: gtk4::Box,
    /// Trap 5's channel reaching a person: what the page could not draw, and what was refused.
    status: gtk4::Label,
    /// How far page one has got while the document is still opening past `WARN`, and hidden
    /// otherwise (ADR 1811).
    loading: gtk4::ProgressBar,
    /// The find bar, which is a real [`gtk4::SearchBar`] and not a rectangle this host draws.
    find: gtk4::SearchBar,
    /// The string in it.
    find_entry: gtk4::SearchEntry,
    /// What stands beside the string.
    find_beside: find::Beside,
    /// The dialogues of settings that are up.
    settings: Vec<crate::settings::Dialogue>,
    /// The dialogue of *Make Smaller…*, while it is up.
    smaller: Option<smaller::Dialogue>,
}

/// One document, one window, and the loop between them.
///
/// `struct_excessive_bools` is asking for a state machine, and there is no state here to make one
/// of: each flag is an independent fact about a *different* clause's window — whether the document
/// is open, whether it is unsaved, whether the first frame has been reported, whether the reader
/// asked for Table 29's panel. Packing four unrelated sentences into one enumeration would make a
/// state out of their product, which is fifteen states nobody wrote down. The same argument
/// `viewer_host::Chrome` is written under.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about one window, each read in one place and none a state"
)]
pub struct Host {
    /// The toolkit-free half of this window's state, shared with the other toolkit host
    /// (`viewer_host::native_window`, ADR 1920).
    pub(crate) state: WindowState,
    /// Where the pointer last was over the page, in logical pixels of the page area.
    ///
    /// GTK puts no position in a scroll event, so the point a Control + wheel zoom keeps still is
    /// the last one the motion controller reported; `None` before the pointer has entered.
    pointer_at: Option<(f64, f64)>,
    /// Whether a step of the search is on GTK's idle queue, outside the host so that the step
    /// takes it down before it borrows the host ([`Host::pump_search`]).
    search_posted: Rc<Cell<bool>>,
    /// The frame of a transition in flight, which the page area shows in place of the pages; the
    /// presentation pump rasterises it (`viewer_host::presentation_pump`, ADR 2300).
    playing: Option<viewer_core::PagePixels>,
    /// A clip's picture held up over its screen annotation, and its next look (ADR 3545).
    shown: pictures::HeldUp,
    /// The one-shot waiting to ask [`WindowState::drawing`] whether a page has finished.
    ///
    /// **`None` is a window that wakes for this exactly never**, which is the same shape
    /// [`Host::armed`] has one clause over: `pump_drawing` re-arms only while `Drawing::interval`
    /// answers `Some`, and it answers `None` the moment the thread is idle.
    drawing_armed: Option<glib::SourceId>,
    /// The page of a print job drawing on a thread of its own while GTK's print operation waits
    /// for it, until it is painted (review 2392-Q04, ADR 4127).
    print_sheet: Option<viewer_host::printing::PrintingPage>,
    /// The page that a worker reads is looked at, for a bar to go up where that is long.
    looks_at_the_reading: bool,
    /// The timer of [`Self::look_for_answers`] runs.
    looks_for_answers: bool,
    /// The page of a print job that is drawn once the worker that reads the document has answered for it.
    print_awaits: Option<printing::Awaited>,
    /// The menu a person asked for that opens once the worker has said what it is made out of.
    menu_awaits: Option<context_menu::Awaited>,
    /// A print job waits for its pages to be counted, until they are or Escape ends it (ADR 10459).
    print_uncounted: bool,
    /// A print job on the press's route, from the dialogue's close until the printer has answered
    /// (ADR 8958).
    press_print: Option<viewer_host::print_route::PressPrint>,
    /// The dialogue a script's question stands on, while it is up: which document asked, the
    /// window, and whether it has been answered — what [`viewer_core::Event::ScriptQuestionWithdrawn`] takes
    /// down, marked answered first so that closing it does not answer the script twice (ADR 1643).
    script_dialogue: Option<(DocumentId, gtk4::Window, Rc<Cell<bool>>)>,
    /// The widgets.
    ui: Ui,
    /// What the chrome layer draws.
    chrome: Rc<RefCell<Chrome>>,
    /// Set while this host is writing values into its own controls, so that the write is not
    /// mistaken for a person typing.
    suppress: Rc<Cell<bool>>,
    /// This host, so that a dialogue's callback can reach it after the borrow that opened it ends.
    me: Weak<RefCell<Self>>,
    /// Device pixels per logical pixel: the surface's own scale, fractional where the compositor
    /// states one ([`window::surface_scale`], ADR 2250).
    scale: f64,
    /// §12.3.4's miniatures, decoded when a row is drawn and bounded by [`viewer_host::Miniatures`].
    ///
    /// Beside the host's own fields rather than among them, because the closure a `GtkListView`
    /// binds a row with reaches it while the host may itself be borrowed — the same reason
    /// [`Host::chrome`] is an [`Rc<RefCell<Chrome>>`].
    miniatures: Rc<RefCell<Miniatures<gtk4::gdk::MemoryTexture>>>,
    /// The list of pages, once its panel is filled.
    page_list: Option<Rc<crate::pages::PageList>>,
    /// A look at the pictures of its pages is on its way.
    pages_armed: bool,
    /// The document whose pages it holds.
    pages_of: Option<DocumentId>,
    /// §12.3.6's preview pictures, decoded when a collection row is bound and bounded by
    /// [`viewer_host::panel::Previews`].
    ///
    /// Empty for every document that states no `/Collection`, and for every collection presented
    /// as a tree, a details view or a tile view: only Table 160's `FilmStrip`, `FreeForm` and
    /// `Linear` are made of pictures of the attachments, and a preview is an embedded document
    /// opened (ADR 1251).
    previews: Rc<RefCell<panel::Previews<gtk4::gdk::MemoryTexture>>>,
    /// The switches of the layers panel, which follow the document's states without the panel being
    /// built again (ADR 9769).
    layer_switches: crate::tree::Switches,
    /// The tree of the panel that holds *What I Changed*, which follows that list (ADR 11280).
    changes: Option<crate::tree::Kept>,
    /// Whether the pictures beside them are looked at again soon.
    steps_armed: bool,
    /// The controls over the page, and which fields they are for.
    placed: Vec<Placed>,
    /// The file [`Self::placed`] were built for. A control holds what was
    /// typed into it and two documents may have the same fields, so another file's are other
    /// controls however alike (ADR 9603).
    placed_in: Option<viewer_host::native_window::Sitting>,
    /// The field whose drop-down list the core granted and this window is displaying: its
    /// popover's showing is then the display rather than a person asking for one (ADR 2791).
    list_granted: Option<pdf_model::view::QualifiedName>,
    /// §12.5.6.14's open popup windows, as the widgets placed for them.
    popups: Vec<PlacedPopup>,
    /// The answer those widgets were built from, so that a repaint that changes nothing rebuilds
    /// nothing. `viewer_core::PopupWindow` is `PartialEq`, which is what makes the comparison the
    /// whole test.
    popups_shown: Vec<viewer_core::PopupWindow>,
    /// The box of the note being written or read (ADR 11354).
    note_box: Option<noting::NoteBox>,
    /// The list of all comments, of the document in front.
    comments: Option<comments::CommentsPanel>,
    /// A look at it is on its way.
    comments_armed: bool,
    /// The list of all finds, of the document in front.
    finds: Option<finds::FindsPanel>,
    /// A look at them is on its way.
    finds_armed: bool,
    /// The bar at the marked words (ADR 11355).
    bar: Option<noting::Bar>,
    /// A press on the page marks words, and its release brings the bar.
    marks_words: bool,
    /// The text box a person is typing into, and the editor over it (ADR 11313).
    text_box_editor: Option<text_box::TextBoxEditor>,
    /// The press now held went down on a comment's window: its release does not reach the page either.
    pressed_a_note: bool,
    /// The keys the core was last told of (ADR 1771).
    keys_told: pdf_model::view::Keys,
    /// The primary button on §12.7's controls placed over the page.
    on_a_control: crate::controls::OnAControl,
    /// Whether the page's drag began on such a control, and is therefore that control's press.
    dragging_a_control: bool,
    /// What the pointer was last over: §12.5.6.5's activation region, the page's text, or neither.
    ///
    /// Kept so that the cursor changes when the answer changes rather than on every motion
    /// event: `gdk_surface_set_cursor` is a round trip to the display server and a pointer moved
    /// across a page produces hundreds of them a second.
    under: viewer_host::Under,
    /// §14.7's tree on AT-SPI, brought up after the first frame and never before it.
    ///
    /// **`None` until [`Host::attend`] has run once**, which is `CLAUDE.md`'s startup rule: the
    /// bridge spawns a thread that connects to the session bus, and page one may not wait behind
    /// a D-Bus round trip for a screen reader that is probably not there (ADR 0623).
    pub(crate) accessibility: Option<viewer_accessibility::Bridge>,
    /// The page and viewport last published to it, and where the viewport sat in the window, so
    /// that a tree is not rebuilt per frame.
    pub(crate) spoken: Option<(viewer_accessibility::Showing, (f32, f32))>,
    /// Set from `accesskit_unix`'s own thread when a client asks for something.
    ///
    /// The only value in this host that crosses a thread boundary, and it carries no payload on
    /// purpose: the request itself is read back on the main thread through
    /// `Bridge::requested`, against the tree the client actually walked.
    pub(crate) access_pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// How often the drain below is waking, so that the source is re-armed only when it changes.
    pub(crate) access_interval: Option<i32>,
    /// The source draining that flag, at the interval the bridge asks for.
    pub(crate) access_draining: Option<glib::SourceId>,
    /// The magnification at which every control on this page would fit its `/Rect`, where they do
    /// not fit now.
    ///
    /// **ADR 0245's third decision, and it needed no message.** `viewer_host::ControlFit` computes
    /// it from what `Query::Fields` already answers and what GTK already says a control's minimum
    /// is; `w` sends it as `Zoom::Scale`. It is offered rather than applied, because a viewer that
    /// magnified a page by itself because a form is on it would be answering a question nobody
    /// asked — which gesture asks for it is chrome, and chrome is a host's (rule 5).
    fit_magnification: Option<f32>,
    /// Whether the reader wants the panel of three trees on the screen.
    ///
    /// **A wish, beside Table 29's *permission***. `Presenting::chrome`'s `other_windows` says
    /// whether the clause allows a panel at all and this says whether the person asked for one;
    /// `apply_chrome` shows it only where both are true, so leaving full screen puts back what the
    /// reader had rather than what the document last permitted. `o` is the key, in all three hosts
    /// since ADR 0526.
    panel_wanted: bool,
    /// Whether the collection in front gives its files the whole window (Table 158's `/Direction`
    /// `N`), which it has while the panel is shown.
    files_take_the_window: bool,
    /// Table 29's `/PageMode` of the document that has just opened in front, waiting for the panels
    /// to be built from its answers.
    ///
    /// The panel a document opens on is `viewer_host::panel::Tab::at_opening`'s, which needs the
    /// collection as well as the mode, and [`Self::build_panels`] asks `Query::Collection` straight
    /// after the catalog is obeyed — so the mode waits here for that one answer rather than asking
    /// the collection a second time (ADR 5333). Taken once, so a tab brought back to the front
    /// keeps the panel its reader left it with.
    opening_mode: Option<pdf_model::viewer_preferences::PageMode>,
    /// The one-shot waiting to turn the clock, so that it can be moved when the interval changes.
    ///
    /// One source at a time, removed and re-armed rather than repeating: a transition wants a
    /// frame every sixtieth of a second and a still page wants a tick every tenth, and a repeating
    /// source cannot change its mind.
    armed: Option<glib::SourceId>,
}

/// The next of Table 29's six arrangements, in the order that table states them.
///
/// A host's choice and not a clause's: the standard states the six and says nothing about moving
/// between them, because moving between them is a user interface.
/// How wide the panel is, in logical pixels, when it is showing.
///
/// Named because Table 29's `FullScreen` needs to put the divider back where it was: hiding the
/// notebook is not enough on its own, since a `GtkPaned` keeps a position that was set.
///
/// **The screen is what decided it**: the tab labels and a tree do not share three hundred logical
/// pixels, although the tabs stand down the side.
const PANEL_WIDTH: i32 = 380;

/// How far §12.5.6.14's text sits from the edge of its window, in logical pixels.
///
/// A choice, and written down as one: the clause states a rectangle and not one word about what a
/// window looks like inside it. The other two hosts make the same choice in their own units.
const POPUP_PADDING: i32 = 5;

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

impl Host {
    /// Builds the window and everything hanging off it, and shows it.
    ///
    /// The document is opening on `opening`'s thread, and the first allocation joins it: the
    /// viewport's size decides the resolution page one is rasterised at, and a page drawn at a
    /// guessed size would be drawn twice (ADR 1539).
    #[must_use]
    pub fn open(app: &gtk4::Application, opening: Opening, trace: Trace) -> Rc<RefCell<Self>> {
        let Opening { path, launch } = opening;
        let path = path.as_path();
        trace.say(
            Topic::Launch,
            format_args!(
                "opened {} bytes of {} on disk",
                launch.bytes().len(),
                path.display()
            ),
        );
        let host = Rc::new_cyclic(|me| {
            let chrome = Rc::new(RefCell::new(Chrome {
                scale: 1.0,
                ..Chrome::default()
            }));
            let ui = build_window(app, path, me, &chrome, launch.look().window_size);
            trace.say(Topic::Launch, format_args!("window built"));
            RefCell::new(Self {
                state: launch.state(path, trace),
                pointer_at: None,
                search_posted: Rc::new(Cell::new(false)),
                playing: None,
                shown: pictures::HeldUp::default(),
                drawing_armed: None,
                print_sheet: None,
                print_awaits: None,
                menu_awaits: None,
                looks_at_the_reading: false,
                looks_for_answers: false,
                print_uncounted: false,
                press_print: None,
                script_dialogue: None,
                ui,
                chrome,
                suppress: Rc::new(Cell::new(false)),
                me: me.clone(),
                scale: 1.0,
                miniatures: Rc::new(RefCell::new(Miniatures::new())),
                page_list: None,
                pages_armed: false,
                pages_of: None,
                previews: Rc::new(RefCell::new(panel::Previews::new())),
                layer_switches: crate::tree::Switches::default(),
                changes: None,
                steps_armed: false,
                placed: Vec::new(),
                placed_in: None,
                list_granted: None,
                popups: Vec::new(),
                popups_shown: Vec::new(),
                note_box: None,
                comments: None,
                comments_armed: false,
                finds: None,
                finds_armed: false,
                bar: None,
                marks_words: false,
                text_box_editor: None,
                keys_told: pdf_model::view::Keys::default(),
                pressed_a_note: false,
                on_a_control: crate::controls::OnAControl::default(),
                dragging_a_control: false,
                under: viewer_host::Under::Nothing,
                accessibility: None,
                spoken: None,
                access_pending: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                access_interval: None,
                access_draining: None,
                fit_magnification: None,
                // Nothing is shown beside the page until the document says which panel it opens
                // on (`Tab::at_opening`, ADR 5333); `o` is the reader's own way in.
                panel_wanted: false,
                files_take_the_window: false,
                opening_mode: None,
                // Table 147's and Table 29's own defaults, replaced by what the catalog states
                // the moment the document opens.
                armed: None,
            })
        });
        hearing::wakes(&host);
        host
    }

    /// This host, weakly, for a callback that has to reach it after the borrow that armed it ends.
    pub(crate) fn me(&self) -> Weak<RefCell<Self>> {
        self.me.clone()
    }
}

/// What GTK does inside the methods the two toolkit hosts share: the status label, the pump, the
/// repaint, and an idle callback for the next open (ADR 1920).
///
/// Each forwards to this host's own method of the same name, which a path through the type
/// reaches before the trait's: inherent methods are looked up first.
impl NativeWindow for Host {
    fn offer_the_next(&mut self, of: viewer_host::list_dialogue::ListOf) {
        self.ask_a_list(of);
    }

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
        crate::recent::tell(told);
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
        self.row_of_the_line()
    }

    fn bar_row(&self) -> u32 {
        self.row_of_the_bar()
    }

    fn change_the_room(&mut self, change: viewer_host::message_line::room::Change, scrolled: bool) {
        self.change_the_row(change, scrolled);
    }

    fn decide_the_press(&mut self, press: viewer_host::Press) {
        use viewer_host::Press;
        match press {
            Press::Key(key, held) => {
                if self.key_of_a_tool(key, held).is_none() {
                    self.decide_the_key(key, held, viewer_host::Keyboard::Page);
                }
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
            Press::Act(act) => {
                self.window_act(act);
            }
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
        self.refresh();
    }

    /// `None` while the window has no surface or monitor, which leaves the period the hold has.
    fn refresh_millihertz(&self) -> Option<u32> {
        use gtk4::gdk::prelude::{DisplayExt, MonitorExt};
        use gtk4::prelude::{NativeExt, WidgetExt};
        let surface = self.ui.window.surface()?;
        let monitor = self.ui.window.display().monitor_at_surface(&surface)?;
        u32::try_from(monitor.refresh_rate()).ok()
    }

    fn offer_preferences(&mut self) {
        self.put_up_the_settings(viewer_host::settings_dialogue::Which::Settings, 0);
    }

    fn hears_the_settings(&mut self) -> Option<Box<dyn FnMut() -> bool + Send>> {
        Some(crate::settings::hears(&self.me, |host| {
            host.try_borrow_mut().is_ok_and(|mut host| {
                host.settings_heard();
                true
            })
        }))
    }

    fn settings_moved(&mut self) {
        self.show_the_settings_anew();
    }

    fn offer_fresh_copy(&mut self, question: &viewer_host::saving::FreshCopyQuestion) {
        self.put_up_the_fresh_copy_chooser(question);
    }

    fn ask_typing_language(&mut self, question: &viewer_host::typing::Question) {
        self.put_up_the_typing_question(question);
    }

    fn bring_to_front(&mut self, document: DocumentId, queue: &mut VecDeque<Command>) {
        self.show_document(document, queue, false);
    }

    fn opened(&mut self, document: DocumentId, pages: usize, queue: &mut VecDeque<Command>) {
        Self::opened(self, document, pages, queue);
    }

    fn password_required(&mut self, document: DocumentId) {
        Self::password_required(self, document);
    }

    fn put_the_question(&mut self, about: Asked, words: &viewer_host::Question) {
        Self::put_the_question(self, about, words);
    }

    fn choose_where(&mut self, copying: viewer_host::clean::Copying) {
        self.choose_a_made_copy(copying);
    }

    fn show_smaller(&mut self) {
        self.draw_the_smaller();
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

    /// Each question is a window of its own, so none waits behind another.
    fn question_waiting(&self) -> bool {
        false
    }

    /// A window of its own too, and one at a time: the window it withdraws when a script's wait
    /// runs out is the one it holds, so a second script's question waits for the first's answer.
    fn script_question_waiting(&self) -> bool {
        self.script_dialogue.is_some()
    }

    fn withdraw_script_question(&mut self, document: DocumentId) {
        Self::withdraw_script_question(self, document);
    }

    fn beep(&mut self, document: DocumentId, sound: pdf_model::view::Sound) {
        Self::beep(self, document, sound);
    }

    fn retitle(&mut self) {
        Self::retitle(self);
    }

    fn show_the_drawing(&mut self) {
        Self::show_the_drawing(self);
    }

    fn fit_the_window(&mut self) {
        Self::fit_the_window(self);
    }

    /// GTK 4 gives a program no way to place its own top-level window, so `/CenterWindow` is said
    /// rather than dropped, and named in the title while it stands (trap 5, ADRs 1429, 2308).
    fn asked_to_centre(&mut self) {
        self.say(window::NO_POSITION_TO_SET);
        self.state.showing.uncentred = true;
        self.retitle();
    }

    /// The panel itself is chosen when the panels are built from the same opening's answers
    /// (`Host::open_on_the_asked_panel`), because the rule reads the collection too.
    fn show_the_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        self.opening_mode = Some(mode);
        self.show_page_mode(mode);
        self.apply_chrome();
    }

    fn apply_the_chrome(&mut self) {
        self.apply_chrome();
    }

    fn drain(&mut self, queue: VecDeque<Command>) {
        self.pump(queue);
    }

    fn prepare(&mut self) {
        Self::prepare(self);
    }

    fn show_the_opening(&mut self) {
        Self::show_the_opening(self);
    }

    fn take_down_the_bar(&mut self) -> bool {
        Self::take_down_the_bar(self)
    }

    /// The dialogue is opened *after* the grant and from outside the borrow the core's answer was
    /// read in, because `GtkPrintOperation::run` turns the main loop and every callback it raises
    /// comes back through `with` (ADR 1180).
    /// The grant: the field's popover is shown from an idle, because showing it reports the
    /// showing, which reaches this window again, and this runs inside its pump (ADR 2791).
    ///
    /// The popover is looked for in the idle and not before it: a `preOpen` script may rewrite the
    /// list, and the refresh between the grant and the idle then makes the control again
    /// (ADR 9750).
    fn open_list(&mut self, field: &pdf_model::view::QualifiedName) {
        self.list_granted = Some(field.clone());
        let me = self.me.clone();
        let field = field.clone();
        glib::idle_add_local_once(move || {
            let mut popover = None;
            with(&me, |host| {
                popover = host.list_popover(&field);
                if popover.is_none() {
                    // The control went with a frame since the press: the display failed, which
                    // page 392 fires `postOpen` for too.
                    host.list_granted = None;
                    host.dispatch(Command::OpenedList { field });
                }
            });
            // Outside the borrow, because showing it is reported to this window.
            if let Some(popover) = popover {
                gtk4::prelude::PopoverExt::popup(&popover);
            }
        });
    }

    fn print(
        &mut self,
        pages: usize,
        grant: viewer_host::print_submission::PrintGrant,
        scaling_held: bool,
    ) {
        self.open_the_print_dialogue(pages, grant, scaling_held);
    }

    fn to_clipboard(&mut self, text: String) {
        gtk4::prelude::WidgetExt::clipboard(&self.ui.chrome).set_text(&text);
    }

    fn look_for_answers(&mut self) {
        Self::look_for_answers(self);
    }

    /// This window plays §13.3's sound itself, through the sound helper (ADR 3329).
    fn plays_sounds(&self) -> bool {
        true
    }

    /// GTK's main context, invoked from the player's thread (ADR 3329).
    fn sound_wake(&self) -> viewer_host::sound::Wake {
        sounds::wake(self.me.clone())
    }

    /// GTK's main context, invoked from the video player's decoding thread (ADR 3545).
    fn picture_wake(&self) -> viewer_host::sound::Wake {
        pictures::wake(self.me.clone())
    }

    fn show_the_choice(&mut self) {
        self.show_what_is_chosen();
    }

    fn show_the_grid(&mut self) {
        self.apply_chrome();
        if let Some(list) = self
            .page_list
            .clone()
            .filter(|_| self.state.showing.grid.is_open())
        {
            glib::idle_add_local_once(move || list.enter());
        }
    }

    fn look_at_the_pictures(&mut self) {
        self.show_the_pictures();
    }

    fn ask_for_a_script(&mut self, document: DocumentId, question: viewer_core::ScriptQuestion) {
        Self::ask_for_a_script(self, document, &question);
    }
}

/// Runs `what` against the host, or says why it could not.
///
/// A callback that arrives while the host is already borrowed is a callback GTK raised from
/// inside one of this host's own writes — dropping it is right, and saying so is trap 5.
pub(crate) fn with(me: &Weak<RefCell<Host>>, what: impl FnOnce(&mut Host)) {
    let Some(host) = me.upgrade() else {
        return;
    };
    match host.try_borrow_mut() {
        Ok(mut host) => {
            what(&mut host);
            // Every way a person or the document acts on the window ends here.
            host.show_the_tools();
        }
        Err(_) => viewer_host::say!("note: the host was busy and an action was dropped"),
    }
}
