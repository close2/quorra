//! The half of a native window that is not its toolkit's: the state both toolkit hosts keep about
//! the documents they show, and the methods both answer alike (ADR 1920).
//!
//! `viewer-gtk` and `viewer-qt` each drive one [`Seat`] behind a window their toolkit draws, and
//! most of what either does with it names no toolkit type: opening the next document waiting,
//! taking the drawing thread back, asking for the part of a zoomed page the viewport shows,
//! saying how a search stands, arming §12.4.4.1's transition. Those were written twice, line for
//! line, and the second copy is where two hosts stop agreeing — this crate's own test, applied to
//! a window's methods rather than to a mapping.
//!
//! Three things make a method a toolkit's and not this module's, and the trait is exactly those
//! three plus the borrow of the state: **what the window says** (a status label in GTK, an update
//! flag the C++ side reads in Qt), **how a command reaches the loop** (GTK's pump on a `VecDeque`,
//! Qt's drain), and **how the page area is drawn again** (GTK's refresh, Qt's frame flag) — with
//! the one deferral each toolkit makes differently, GTK's idle callback and Qt's flag read on the
//! next drain. Everything else a moved method needs is a field of
//! [`WindowState`], which is why a field is here: a method both hosts share reads it.
//!
//! **The event match is here too**, once and exhaustive: [`NativeWindow::react`] hands each event
//! to one method, a provided one where both toolkits answer alike and a required one where the
//! answer is a toolkit's — a dialogue, a clipboard, a panel. So the required methods past the
//! first six are exactly the events a toolkit answers its own way, and an event added to the
//! vocabulary fails to compile here, then in both hosts if its answer is theirs (ADR 1972).
//!
//! **And the launch**: [`Launch`] starts the document opening on a thread of its own before the
//! toolkit is up, and [`NativeWindow::sized`] takes the viewport's sizes, the first of which joins
//! it — each toolkit's part a typed parameter rather than a step left in the host (ADR 2172).
//!
//! What is *not* here is as deliberate. The widgets, the controls placed over the page, the
//! popups, §14.7's tree and the loop's own `run` stay each host's: `run` publishes what changed to
//! the accessibility bridge, whose crate this one does not depend on (ADR 1920 §3).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use pdf_model::quoting::quoted;
use pdf_model::view::WidgetAppearances;
use viewer_core::{Answer, Command, DocumentId, Event, Purpose, Query, SaveNumber};
use viewer_seat::Seat;

use crate::answering::NotYet;
use crate::in_order::{Behind, Given, Press};
use crate::list_dialogue::ListOf;
use crate::opened_for::OpenedOver;
use crate::trace::{Topic, Trace};

mod changes_since;
pub(crate) mod clean_copies;
mod closing;
mod hearing;
mod launch;
mod placing;
mod remembering;
mod requests;
pub mod saves;
mod settings;
mod smaller;
mod unsaved_changes;

pub use launch::{FirstSize, Joining, Launch, Refusals, Sizing};
pub use placing::{Extents, NOT_CENTRED, NOT_CENTRED_TITLE, Placement};
pub use remembering::OnTheDesktop;
pub use requests::{Asked, prints, takes_the_front};
pub(crate) use smaller::ask_what_to_take_out;

/// The identity a native window gives the one document it opens with.
pub const DOCUMENT: DocumentId = DocumentId(1);

/// What the title says of a window that has no device lane, every page of which its drawing
/// thread draws on the processor: ADR 1831's sentence for a window that has only one lane (review
/// 2342 finding H01, ADR 3984).
pub const NO_DEVICE_TITLE: &str =
    "drawn on the processor: this window does not use the graphics card";

/// The window's standing levels, from what the command line set (ADR 1145).
#[must_use]
pub fn standing(settings: crate::Settings) -> crate::Restrictions {
    crate::Restrictions::new(settings.restrictions)
        .with(crate::ActLevel::EmbeddedDocuments(
            settings.embedded_documents,
        ))
        .with(crate::ActLevel::Submissions(settings.submissions))
        .with(crate::ActLevel::Scripts(settings.scripts))
        .with(crate::ActLevel::LaunchedDocuments(
            settings.launched_documents,
        ))
        .with(crate::ActLevel::MediaFiles(settings.media_files))
        .with(crate::ActLevel::ImportedData(settings.import_data))
        .with(crate::ActLevel::FullScreen(settings.full_screen))
        .with(crate::ActLevel::PrintLosses(settings.print_losses))
        .with(crate::ActLevel::Links(settings.links))
        .with(crate::ActLevel::RemoteDocuments(settings.remote_documents))
}

/// What an open sends, in the order it sends it: every policy before the document.
///
/// One statement for the open at launch, on the opening thread, and every open after it, on the
/// window's. A policy applied halfway through is not a policy: §6.3.2.2's instruction is a
/// property of *this host* rather than of the document, which is why it is not part of `Open` — a
/// host that changes its mind sends it again and the page is rebuilt (ADR 0245) — and `Restrict`
/// is the reader's answer to what the *file* asserts, which `CLAUDE.md` says is always the
/// reader's to give.
#[must_use]
pub fn opening_commands(
    window: viewer_core::RestrictionPolicy,
    widget_appearances: WidgetAppearances,
    separations: bool,
    bytes: pdf_syntax::FileBytes,
    password: Option<viewer_core::Secret>,
    fragment: Option<String>,
) -> VecDeque<Command> {
    VecDeque::from([
        Command::Restrict(viewer_core::RestrictionScope::Window(window)),
        Command::Delegate(widget_appearances),
        // §10.8.3's simulation on the same argument: it decides what colour every mark of the
        // first interpretation is, so a preference applied after the page had been drawn would
        // have drawn the other picture first (ADR 1228).
        Command::Separations(separations),
        // A page zoomed past its window is drawn as much as the window shows of it, as `quorra`
        // draws every page, and one past the whole-page bound is not refused (ADRs 1892, 1930).
        Command::Oversize(viewer_core::Oversize::Listed),
        Command::Open {
            id: DOCUMENT,
            bytes,
            password,
            fragment,
        },
    ])
}

/// Everything one tab of a native window holds about the document in it.
///
/// A struct rather than a row of fields on the window because a window holds more than one
/// document: [`crate::Documents`] parks one of these beside every tab that is not in front and
/// swaps the whole of it in one move when the person changes tabs. A field that must not leak
/// between two documents therefore cannot be left behind by forgetting it at a call site — either
/// all of it travels or none of it does, and the compiler names a field added here and forgotten
/// there (ADR 1264).
///
/// What is **not** here is as deliberate: the window's restriction levels, `--links=`,
/// `--remote-documents=`, §10.8.3's simulation, §6.3.2.2's delegation, Table 29's full screen and
/// the window's wish for a panel are all facts about the *window* and apply to every document it
/// shows, which is `viewer_core::Command::Restrict`'s own rule for a host-supplied value. Nor are
/// the controls, the popup windows, the placed pictures or the magnification every control fits
/// at: each is rebuilt from a query on the repaint that follows a switch, so parking one would be
/// keeping a second answer to a question the core answers.
#[derive(Debug)]
pub struct Showing {
    /// Where the bytes came from, which is what rule 2 makes a host's business and not the core's.
    pub path: PathBuf,
    /// The directory §12.7.6.4's policy resolves against.
    pub directory: Option<PathBuf>,
    /// The file, kept because §7.6.4.1's second attempt opens it again with a password.
    pub bytes: pdf_syntax::FileBytes,
    /// Annex O's fragment, where the host was given one.
    pub fragment: Option<String>,
    /// §7.6.4.1's attempts, counted by [`crate::Asking`] so that three hosts count alike.
    pub asking: crate::Asking,
    /// Whether the open document still owes what it says about *itself*.
    ///
    /// Asked for once the first frame is on the screen rather than as part of opening, because
    /// §12.8's answer digests the signed part of the file and `CLAUDE.md` principle 2 keeps that
    /// off a launch. [`crate::report::Due`] holds the rule for every host. ADR 1044.
    pub report_due: crate::report::Due,
    /// Whether anything is unsaved.
    pub dirty: bool,
    /// What brings what the person did onto the disk.
    pub keeping: crate::keeping::Keeping,
    /// What the title bar says about the page.
    pub caption: String,
    /// What the title bar calls the document where §12.2's `/DisplayDocTitle` asks for its own
    /// title and it states one ([`crate::documents::document_title`]); `None` for the file's name.
    pub titled: Option<String>,
    /// §12.9's measuring: whether a press on the page is a point, and the points so far.
    ///
    /// What is shared with the other windows is [`crate::Measuring`] — when a press is a point,
    /// and what the answer says — and what is a toolkit's is the press and the status line
    /// (ADR 1191).
    pub measuring: crate::Measuring,
    /// §12.5.6.6's rectangle or §12.5.6.15's file being put on the page: whether a press is the
    /// gesture's rather than the selection's ([`crate::Annotating`], ADR 4148).
    pub annotating: crate::Annotating,
    /// The places marked to be blacked out, as the window's line has them.
    pub black_out: crate::blackout::BlackOut,
    /// The box a note of this document is written, read and answered in (ADR 11354).
    pub noting: crate::noting::Noting,
    /// The list of every comment of this document (ADR 11378).
    pub comments: crate::comment_list::CommentList,
    /// The pages chosen in the list of them (ADR 11705).
    pub choice: crate::page_choice::PageChoice,
    /// The list of pages has the document's place ([`crate::page_grid`], ADR 11748).
    pub grid: crate::page_grid::Stands,
    /// The small pictures beside the lines of *What I Changed* (ADR 11535).
    pub steps: crate::step_pictures::StepPictures,
    /// Every place of the words in the find bar (ADR 11480).
    pub finds: crate::find_list::FindList,
    /// The bar at the marked words (ADR 11355).
    pub marked_bar: crate::marked_bar::MarkedBar,
    /// Table 29's arrangement, as this window last asked for it.
    ///
    /// Kept because `l` *cycles*: the value in force is the viewer's, and a host that wanted to
    /// know it without remembering would have to ask a question this vocabulary does not have —
    /// which is the right answer, because `Query::Opening` says what the *document* asked for and
    /// that is a different sentence.
    pub layout: pdf_model::viewer_preferences::PageLayout,
    /// What this document departs from the window's restriction levels in.
    ///
    /// The one half of [`crate::Restrictions`] that belongs to a file rather than to the window:
    /// `viewer_core` already keeps the departures beside the document they are about (ADR 1145),
    /// so the menu's ticks travel with the tab and nothing is sent when one changes.
    pub departures: viewer_core::RestrictionOverride,
    /// Whether Table 29's `/PageMode` is still to be obeyed, the first time this tab is in front.
    ///
    /// A document opened behind the one showing is not displayed, and `/PageMode` is "how the
    /// document shall be displayed when opened" — so its full screen and its panel wait for the
    /// pump that first brings it to the front (ADR 1303).
    pub catalog_due: bool,
    /// The active presentation state parked by hosts that restore it with this document.
    /// `None` means its catalog has not supplied a remembered state yet. The active window's
    /// `presenting` remains authoritative until `WindowState::park_presentation` copies it here.
    parked_presentation: Option<crate::Presenting>,
    /// The pages a draw of which left marks to the library's converter, which the title names
    /// (ADR 2290); the sentences themselves are the core's, said once per page and condition.
    pub declined: std::collections::BTreeSet<usize>,
    /// Whether this document asked for §12.2's `/CenterWindow` on a platform that places every
    /// window itself, which the title names ([`NOT_CENTRED_TITLE`], ADR 2308).
    pub uncentred: bool,
    /// How many of this document's signed revisions Shift with `o` has opened, which says which
    /// signature the next press takes (ADR 3992).
    pub signed_shown: usize,
    /// The fields of this document a person changed and has not finished with, and the paths typed
    /// into its file-select fields, by the field's name — which is this document's name for it, and
    /// another document may hold a field of the same one (ADRs 9603, 9752).
    pub typed_paths: crate::TypedPaths,
    /// The search this document has running, which waits with its tab ([`crate::finding::Search`],
    /// ADR 9765).
    pub search: crate::finding::Search,
    /// Which file of all the files this program has shown this is ([`Self::sitting`]).
    sitting: Sitting,
}

/// Where the front goes back to after a document that opened behind ([`WindowState::gives_back`]).
///
/// The two are the same document unless a tab was chosen whose `Command::Focus` still waits. That one is
/// carried out in its turn, after what was given before it for the document the viewer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GivesBack {
    /// The tab of the window.
    pub tab: DocumentId,
    /// The document of the viewer.
    pub viewed: DocumentId,
}

/// What a window says of a row pressed while its panels are still those of the document that was in
/// front ([`NativeWindow::a_row_may_act`]).
pub const PANELS_BEHIND: &str = "the panels still show the document that was in front; they show this \
                             one as soon as the page being read is read";

/// One file's stay in a window: no two [`Showing`]s share one, whatever their names or tabs.
///
/// A window keeps the controls it placed for as long as the fields on the page are the same, and
/// *the same* is asked by a field's name and its widget's object, which two copies of one form
/// share. A control keeps what a person typed into it, and a password field's characters are
/// nowhere else, so the controls are one sitting's as well (ADR 9603).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sitting(u64);

impl Sitting {
    /// One that no [`Showing`] has had.
    fn next() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    /// It as a number, for a caller that is no Rust to hold and give back (ADR 10011).
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

impl Showing {
    /// Which file this is, for a window to hold beside what it built for that file.
    #[must_use]
    pub const fn sitting(&self) -> Sitting {
        self.sitting
    }

    /// The core put another file in this one's place, from bytes it already held: §12.6.4.4's
    /// embedded go-to shown in the same view, which no host read a file for.
    ///
    /// The file's name and path here stay the document's it is embedded in. What a person typed was
    /// the replaced file's, and so are the controls built for it (ADR 9752).
    pub fn replaced_in_place(&mut self) {
        self.sitting = Sitting::next();
        self.typed_paths = crate::TypedPaths::default();
        // What is held names an object of the file that has gone, and a file carried to a page was
        // chosen for it.
        self.annotating = crate::Annotating::default();
        // And what was found, counted and noted was that file's.
        self.finds.forget();
        self.signed_shown = 0;
        self.uncentred = false;
        self.declined.clear();
    }

    /// A document this window has just been handed, before anything has been read from it.
    #[must_use]
    pub fn new(path: PathBuf, bytes: pdf_syntax::FileBytes, fragment: Option<String>) -> Self {
        Self {
            directory: path.parent().map(Path::to_owned),
            path,
            bytes,
            fragment,
            asking: crate::Asking::new(),
            report_due: crate::report::Due::default(),
            dirty: false,
            keeping: crate::keeping::Keeping::default(),
            caption: String::new(),
            titled: None,
            measuring: crate::Measuring::default(),
            annotating: crate::Annotating::default(),
            choice: crate::page_choice::PageChoice::default(),
            grid: crate::page_grid::Stands::default(),
            black_out: crate::blackout::BlackOut::default(),
            noting: crate::noting::Noting::default(),
            comments: crate::comment_list::CommentList::default(),
            steps: crate::step_pictures::StepPictures::default(),
            finds: crate::find_list::FindList::default(),
            marked_bar: crate::marked_bar::MarkedBar::default(),
            layout: pdf_model::viewer_preferences::PageLayout::SinglePage,
            departures: viewer_core::RestrictionOverride::NONE,
            catalog_due: false,
            parked_presentation: None,
            declined: std::collections::BTreeSet::new(),
            uncentred: false,
            signed_shown: 0,
            typed_paths: crate::TypedPaths::default(),
            search: crate::finding::Search::default(),
            sitting: Sitting::next(),
        }
    }
}

/// The toolkit-free half of a native window's state: the viewer, the documents it shows, the
/// drawing thread and what it holds, the search, the presentation's clock, and the submissions out.
///
/// Each field is one that a method of [`NativeWindow`] reads; the fields only one toolkit's code
/// reads stay on that toolkit's `Host`, beside its widgets.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five independent facts about five subjects — a first size, a first frame, \
              §10.8.3's simulation, §14.11.2.2's guidelines and A738's substitute under a null \
              font entry — none of them a state of another, so no enumeration folds two of them \
              into one (ADRs 2440, 4141)"
)]
pub struct WindowState {
    /// The state machine every host on this boundary drives.
    pub viewer: Seat,
    /// Whether Ctrl is down, as the core was last told, which a tool in the hand reads.
    pub(crate) ctrl: bool,
    /// Everything this window holds about the document in front.
    pub showing: Showing,
    /// The documents this window has open, in the order the strip shows them.
    ///
    /// One of these until something opens a second — a `/NewWindow true` on a remote go-to, or a
    /// second file named on the command line — and the strip is hidden until then, so a window
    /// showing one document looks exactly as it did (ADR 1264).
    pub documents: crate::Documents<Showing>,
    /// The documents a reader named that are still to open beside this one — the command line's
    /// later paths and the files chosen with Ctrl + O — one at a time ([`crate::Arrivals`]).
    pub arrivals: crate::Arrivals,
    /// The document a print job is printing, from the grant ([`viewer_core::Event::Printing`]) to
    /// [`NativeWindow::finish_the_print`]: while it stands no arrival opens, because an open
    /// focuses what it opens and the job is the document in front's (ADR 4363).
    pub printing: Option<DocumentId>,
    /// Answers whose act brings a document to the front, given while [`Self::printing`] holds the
    /// front for another: carried out once the job is over, where the next arrival opens
    /// ([`NativeWindow::open_the_next`], ADR 9789).
    pub answered_during_the_print: VecDeque<(Asked, bool)>,
    /// Whether [`Asked::Close`] is up or waiting, so that a second press of the same key or button
    /// asks no second question (ADR 10054).
    pub close_asked: bool,
    /// What the running drains hold of the commands that waited ([`Self::still_waits`]).
    pub order: crate::in_order::Order,
    /// The file the archive chooser that is up was put up over, in the window of the C interface.
    pub archive_over: Option<OpenedOver<()>>,
    /// The file whose levels the rows of what this document may do were last built from
    /// ([`NativeWindow::level_chosen`]).
    pub levels_over: Option<OpenedOver<()>>,
    /// The document the last [`viewer_core::Event::FreshCopyOffered`] named, which the reader's
    /// answer copies whichever document is in front by then: the question may be one the window
    /// does not hold still (review 2470's V05, ADR 8417).
    pub fresh_copy_for: Option<DocumentId>,
    /// Where the next save of this document goes, a place the person chose
    /// ([`NativeWindow::save_a_copy`]): taken by the save that is written, and forgotten by one
    /// asked for after it.
    pub copy_to: Option<crate::clean::CopyTo>,
    /// The clean copy being made (ADR 11330).
    pub cleaner: crate::clean::Cleaner,
    /// The files that were written of this window's documents, and what it can do with one (ADR 11658).
    pub endings: crate::errand::ending::Endings,
    /// The errand this window was opened for, until the first page is on the screen (ADR 11657).
    pub errand: Option<crate::errand::Errand>,
    /// The dialogue of *Make Smaller…*, or the three steps of an archive copy, while it is open.
    pub smaller: Option<crate::smaller::InRows>,
    /// What the dialogue of *Make Smaller…* says of the document it was asked for, until a save brings the
    /// bytes: a viewer in a worker has nothing to say of it while that save is under way.
    pub smaller_told: Option<crate::locked::Told>,
    /// What is marked in the document that *Take Out What Is Marked…* was asked for, likewise.
    pub taking_out: Option<crate::blackout::TakingOut>,
    /// The document the three steps were asked for, until the grant brings its bytes.
    pub archive_steps_for: Option<DocumentId>,
    /// What the person chose in the three steps, and answered for the file they were opened over.
    pub archive_kept: Option<OpenedOver<crate::archiving::steps::Kept>>,
    /// Where lists of unsaved changes are kept; `None` in a window that keeps none (ADR 11291).
    pub shelf: Option<crate::left_unsaved::Shelf>,
    /// The files a person opened, where they are remembered (ADR 11402).
    pub files: crate::remembered::Files,
    /// The file a save was asked for of while the person is asked which language they type in, or
    /// where saves go: the answer saves that one and no other (ADRs 9993, 11288).
    pub save_held_for: Option<crate::asker::Asker>,
    /// Prints that wait for a word, and the documents printed as they are whatever was signed (ADR 11491).
    pub on_paper: crate::printing::on_paper::OnPaper,
    /// The page rasteriser, on a thread of its own.
    ///
    /// [`crate::Drawing`] is the whole arrangement; what is a toolkit's is the timer that asks it
    /// whether anything has landed.
    pub drawing: crate::Drawing,
    /// The lane beside the drawing thread, where the window has one: the graphics device, read
    /// back (ADR 2070). `None` draws every page on the drawing thread.
    pub lane: Option<Box<dyn crate::drawing::PageLane>>,
    /// A small picture of each page drawn lately, shown where a page arrives on the screen with
    /// no frame until its own lands (ADR 1866).
    pub retained: crate::stand_in::Retained,
    /// The pictures kept where they were for one refresh after a zoom command, until the zoomed
    /// frame lands or the refresh passes (A657, ADR 2510).
    pub hold: crate::stand_in::Hold,
    /// The pages zoomed past their window, drawn as it shows them (ADRs 1892, 1930).
    pub oversized: crate::oversize::Oversized,
    /// Which page this window has told the person is taking a long time to draw.
    ///
    /// **The state Escape's third row depends on** ([`crate::Waiting`]), held rather than asked
    /// for twice because it decides two different things: what the status line is saying, and
    /// what the key means while it says it. [`crate::Drawing::overlong`] is where it comes from
    /// and the drawing poll is the only thing that reads it, so a window at rest never asks.
    pub(crate) warned: Option<usize>,
    /// The launch timeline.
    pub trace: Trace,
    /// What the find bar is looking for, kept because the *page's* highlights are asked for on
    /// every repaint while the document-wide search is a plan inside `viewer-core`.
    pub needle: String,
    /// The panels to be built again, and the file those shown are of ([`crate::panel::PanelsOwed`]):
    /// owed here, and taken by the window at the end of its pump
    /// ([`WindowState::take_the_panels_owed`]).
    pub panels: crate::panel::PanelsOwed,
    /// What the viewer was asked and has not said yet, of one that answers later.
    pub to_hear: hearing::ToHear,
    /// Which list of what was changed the panel shows ([`viewer_seat::Seat::past_count`]), or
    /// nothing while nobody can see one ([`Self::owe_the_changes`]).
    pub changes_shown: Option<u64>,
    /// The document whose name the window shows, and which of its own words about itself that name is
    /// ([`Self::follow_the_title`]).
    pub title_shown: (DocumentId, u64),
    /// §12.4.4.1's clock, while a presentation is running.
    ///
    /// **`None` is a window with no timer armed at all**, rather than a timer that wakes to find
    /// nothing to do. The decision inside it — how often, what a tick carries, when Table 164's
    /// `/D` has run out — is [`crate::Clock`], shared with the other hosts.
    pub clock: Option<crate::Clock>,
    /// What turns [`Self::clock`] and a document's script timers on the toolkit's tick, and
    /// whether the window is hidden or owes a document change's synchronisation (ADR 2300).
    pub pump: crate::presentation_pump::Pump,
    /// A transition named by the core, waiting for the page it moves *to* to be rendered.
    ///
    /// §12.4.4.1's transition is one *to* a page, and the core settles after the command that
    /// turned it: the events arrive as page change, transition, render request. Beginning the
    /// effect here would animate the page being left against itself.
    pub arming: Option<pdf_model::navigation::Transition>,
    /// The page on the screen, as the list that drew it, the target the core asked for and the
    /// whole pixel the window shows it at — the face a transition would move *from*
    /// ([`crate::clock::face_as_shown`]).
    ///
    /// Kept only while a presentation is running, because it costs a `Query::PageGeometry` per
    /// page render and nothing outside §12.4.4 asks for it. The list is shared rather than
    /// copied: `RenderRequest::list` is an `Arc` precisely so that a host may keep one.
    pub shown: Option<(
        std::sync::Arc<pdf_render::DisplayList>,
        pdf_render::TargetSpec,
        (f32, f32),
    )>,
    /// Which page [`Self::shown`] is, counted from zero, so that where it stands can be read again
    /// before it is left (ADR 11122).
    pub shown_page: usize,
    /// The strip beside the page: who signed, and what only looks signed (ADR 11427).
    pub strip: crate::signature_strip::Strip,
    /// Device pixels in a logical one, as the window was last sized.
    pub(crate) strip_scale: f32,
    /// What was changed after the signatures of each open document, as far as it is found (ADR 11463).
    /// Nothing is ever asked of it in a window that shows no strip.
    pub signed_changes: crate::signed_changes::SignedChanges,
    /// The viewport in device pixels, which is the rectangle a transition's frames are drawn in.
    pub viewport: (u32, u32),
    /// The window as the core was last told it, which a page turn's drawing ahead draws into
    /// (ADR 1871); `None` before the first allocation.
    pub extent: Option<crate::loading::Window>,
    /// Page one being drawn while it is read on the opening thread, until the join hands it to
    /// [`WindowState::drawing`] (ADRs 1855, 1867).
    pub ahead: Option<crate::Ahead>,
    /// The last look at page one as it was read, shown until the page has a frame of its own.
    pub read_look: Option<crate::loading::Look>,
    /// The document opening on its own thread, until the first allocation joins it — or, where
    /// it is not ready inside `crate::drawing::WARN`, until the tick that finds it ready (ADR
    /// 1811).
    pub anticipated: Option<crate::Loading<(Seat, Vec<Event>)>>,
    /// What page one does not need, read on a thread of its own once the open has joined, until
    /// its answer is taken — or until a command closes or replaces its document, which drops it and
    /// so stops it ([`crate::Preparing`], ADR 6845).
    pub preparing: Option<crate::Preparing>,
    /// What the opening thread's named directories refused, held for the join to say in the
    /// window where [`launch::Refusals::Held`] started it (trap 5): a toolkit window does not
    /// exist while the thread runs, and a sentence only on the terminal is lost to a reader who
    /// started the window from a desktop launcher.
    pub refused: Option<std::sync::mpsc::Receiver<String>>,
    /// A page turn's read, out on a thread of its own until the window takes it in (ADR 2344).
    pub turning: Option<crate::loading::Turning>,
    /// The commands that came after a second turn while a turn's read was out, in the order they
    /// came, for the window to hand on once the read is in (ADR 2344).
    pub behind_the_turn: VecDeque<Behind>,
    /// What waited behind a read that has been taken in, to be carried out by the next
    /// [`NativeWindow::drain`], each once its turn comes ([`NativeWindow::next_command`]).
    pub due: VecDeque<Behind>,
    /// While a press that was kept is decided: when it was made, and whether it was kept again.
    pub deciding: Option<(std::time::Instant, bool)>,
    /// When what is kept for want of an answer was last decided again.
    pub decided_again: Option<std::time::Instant>,
    /// The page the reader comes to next, read on a thread of its own while the window rests or
    /// scrolls, until the window takes it in (`doc/questions/A1203`, ADRs 4243 and 10246).
    pub reading_ahead: Option<crate::loading::ReadingAhead>,
    /// The latest viewport the window was given while the document was still opening, which the
    /// join tells the core rather than the first one.
    pub awaiting: Option<Command>,
    /// The moves of the view a person asked for before the document was there (ADR 11574).
    pub before_the_document: crate::before_the_document::BeforeTheDocument,
    /// Whether the viewport has had a size, the first of which joins the open (ADR 2172).
    pub sized: bool,
    /// Whether the first frame has been reported, so that the launch line is printed once.
    pub presented: bool,
    /// Table 29's `/PageMode /FullScreen`, §12.2's chrome flags, and the way back out.
    ///
    /// **The window §12.4.4's presentation had never had** (ADR 0470). Which sentence the window
    /// is obeying is [`crate::Presenting`]'s; what is a toolkit's is how its window goes full
    /// screen and which widget each of Table 147's three flags names.
    pub presenting: crate::Presenting,
    /// §12.7.6.2's submissions on the wire, each on a `submit-form` thread of its own, and the
    /// answers that have come back — looked at on the toolkit's loop while one is out (ADR 1291).
    pub submitter: crate::submit::Submitter,
    /// The conversion to ISO 19005 `--archive` chose, or the person chose in the window, which
    /// the archive key asks for; `None` until one is chosen (ADRs 1954, 1966).
    pub archive: Option<viewer_core::Archiving>,
    /// The password each open document was opened with, which a conversion opens the file again
    /// with (ADR 1967).
    pub kept: crate::password::Kept,
    /// The conversions running, each on an `archive` thread of its own, looked for on the timer
    /// that looks for a server's answers (ADR 1954).
    pub converter: crate::archiving::Converter,
    /// The reader's words for whom this reader believes, which the trusted lists' fetch writes
    /// into and reads again (ADR 2886).
    pub trusting: crate::Trusting,
    /// How large the grid shows its pages.
    pub grid_size: crate::page_grid::GridSize,
    /// The small pictures of the pages of the document in front (ADR 11747).
    pub page_pictures: crate::page_pictures::PagePictures,
    /// What is waited for before the pages can be chosen.
    pub choosing: Option<crate::page_choice::in_a_window::Waited>,
    /// What is asked of the issuers of certificates (ADR 11487).
    pub issuers: crate::issuers::Issuers,
    /// The trusted lists' refresh, on a `fetch-trusted-lists` thread of its own while one is out,
    /// looked for on the timer that looks for a server's answers (ADR 2886).
    pub refresher: crate::trusted_list_fetch::Refresher,
    /// Whether this window listens for what another one changes of the settings, which it does from
    /// page one on.
    pub hears_settings: bool,
    /// The desktop portal's calls out, a media clip each, looked for on the timer that looks for
    /// a server's answers so that a failure after the call is said here (ADR 3219).
    pub portal_calls: crate::policy::PortalCalls,
    /// §13.3's sounds this window plays itself, where it does ([`NativeWindow::plays_sounds`]):
    /// no player, thread, worker or helper until the first, looked for on the same timer while
    /// one is decoded or sounds (ADR 3329).
    pub sounds: crate::sound::Sounds,
    /// A clip's pictures this window shows itself, where it does
    /// ([`crate::sound::Hearing::shows_video`]): no player, thread or worker until the first,
    /// looked at by the toolkit when [`NativeWindow::look_at_the_pictures`] asks (ADR 3545).
    pub pictures: crate::video::Pictures,
    /// §6.3.2.2: who draws §12.7's widgets — the toolkit's controls, or the document's own
    /// pictures.
    ///
    /// [`WidgetAppearances::Delegated`] unless the command line asked otherwise, because both
    /// toolkit hosts place a real control over every widget and leaving the appearance underneath
    /// is the duplication ADR 0244 photographed. `--draw-widget-appearances` restores §6.3.2.2's
    /// default, which is what taking the two pictures side by side needs.
    pub widget_appearances: WidgetAppearances,
    /// How much of what the document asserts over its reader this window obeys: a fact about
    /// what *this reader* has been asked to do rather than about the file.
    ///
    /// One level per operation, every one of them [`viewer_core::RestrictionLevel::Off`] unless
    /// [`crate::RESTRICTIONS`] or [`crate::IGNORE_RESTRICTIONS`] was on the command line (ADRs
    /// 0604, 1144), until the menu says otherwise. **Two scopes**: the window's levels, and what
    /// the open document departs from them in — a level set to catch one file would otherwise
    /// catch every file this window opens afterwards (ADR 1145). Beside them, the level of each
    /// act a document asks **this machine** to do — a link handed to an opener, a file opened
    /// beside this one, a form sent — whose direction runs the other way, each in its own words
    /// under the same menu (ADRs 1155, 1331, 6693).
    pub restrictions: crate::Restrictions,
    /// §10.8.3: whether this window has asked for the separation simulation.
    ///
    /// Held here rather than asked of the core, because it is a preference a person toggles and
    /// `viewer-core` holds none: this is the window's record of the answer it last sent, so the
    /// toggle knows which way to go. `--separations=` sets what it starts at (ADR 1228).
    pub separations: bool,
    /// §14.11.2.2: whether this window has asked for the guidelines on the page boundaries.
    ///
    /// Held here for [`Self::separations`]' reason, and off when a window opens (ADR 2440).
    pub guidelines: bool,
    /// A738's reader setting: whether this window has asked for text under a null `/Font` entry
    /// to be drawn in the substitute (§9.3.1, [`Command::NullFontSubstitute`]).
    ///
    /// Held here for [`Self::separations`]' reason, off when a window opens as A738 requires, and
    /// moved by [`crate::menu`]'s toggle (ADR 4141).
    pub null_font_substitute: bool,
    /// Whether this window has said yet that turning the view leaves the file as it is.
    pub turn_note: crate::TurnNote,
    /// The commands this window's *Find a Command…* did last, which stand at its head (ADR 11166).
    pub recent_commands: crate::command_search::Recent,
    /// The annotation author and the document memo's budget, as the command line started them
    /// and the preferences dialogue last set them (ADR 4191).
    pub preferences: crate::Preferences,
    /// The form of the tools, the task chosen and the tool last seen in the hand ([`crate::tools`]).
    pub tools: crate::tools::Tools,
    /// What the program has to say, one line above the page (ADR 11213).
    pub messages: crate::message_line::Messages,
    /// Whether the document's signatures are being checked, which the status line says meanwhile.
    pub checking: bool,
    /// Whether that line has a row of its own.
    pub room: crate::message_line::room::Room,
    /// How the person had the window look before its document was known, in words or in their file
    /// of settings: the first size a toolkit asks for, and the arrangement of a document that
    /// states none (ADR 11240).
    pub look: crate::kept_settings::Look,
    /// Where what the person changes is kept, or nowhere ([`crate::kept_settings::Keeper`]).
    pub keeper: crate::kept_settings::Keeper,
}

impl WindowState {
    /// The window's inside is `size` now, in points, neither full screen nor maximised.
    ///
    /// Until the first frame is up, and while Table 147's `/FitWindow` is answered, no person has
    /// had a part in it, so a later size is told from this one ([`Self::closes_at`]).
    pub fn takes_size(&mut self, size: (u32, u32)) {
        if !self.presented || self.presenting.owes_placing() {
            self.keeper.sized(size);
        }
    }

    /// The window closes with its inside at `size`, in points, as it is when neither full screen
    /// nor maximised: kept where the person made it so. Why it was not is said on the terminal,
    /// since the window is going.
    pub fn closes_at(&mut self, size: (u32, u32)) {
        if let Some(said) = self.keeper.closes_at(size) {
            crate::say!("note: {said}");
        }
    }

    /// What the title bar says after the page's caption: ADR 1831's sentence, where a page was
    /// drawn on the processor rather than the device or the window has no device lane at all
    /// ([`NO_DEVICE_TITLE`]), the pages whose marks a draw left to the
    /// library's converter (ADR 2290), and a `/CenterWindow` the platform would not carry out (ADR
    /// 2308) — each after a dash, and nothing where none holds.
    #[must_use]
    pub fn title_notes(&self) -> String {
        let mut notes = String::new();
        // A window with no lane draws every page on the processor, and says so as a lane says a
        // page it gave the processor (ADR 3984).
        let lane = self
            .lane
            .as_ref()
            .map_or(Some(NO_DEVICE_TITLE), |lane| lane.title());
        if let Some(lane) = lane {
            notes.push_str(" — ");
            notes.push_str(lane);
        }
        if self.files.is_private() {
            notes.push_str(" — ");
            notes.push_str(crate::remembered::PRIVATE_TITLE);
        }
        if let Some(declined) = crate::status::declined_pages(&self.showing.declined) {
            notes.push_str(" — ");
            notes.push_str(&declined);
        }
        if self.showing.uncentred {
            notes.push_str(" — ");
            notes.push_str(NOT_CENTRED_TITLE);
        }
        // A sound sounding, with the key that stops it, or one refused: the window's own word
        // while it holds (ADR 3329).
        if let Some(sounds) = self.sounds.title() {
            notes.push_str(" — ");
            notes.push_str(sounds);
        }
        if self.pictures.holds_the_reader() {
            notes.push_str(" — ");
            notes.push_str(crate::video::HOLDING);
        }
        crate::plain::plain(&notes).into_owned()
    }

    /// What the window says of a key or a click it refuses because a player holds the reader, or
    /// `None` where none does: a synchronous movie (Table 307's `/Synchronous`, ADR 3853) or a
    /// synchronous sound (Table 212's, ADR 3343). Escape, which dismisses either, is taken before
    /// this is asked.
    #[must_use]
    pub fn held(&self) -> Option<&'static str> {
        if self.pictures.holds_the_reader() {
            Some(crate::video::HELD)
        } else if self.sounds.holds_the_reader() {
            Some(crate::sound::HELD)
        } else {
            None
        }
    }

    /// Saves the active document's current state before its `Showing` is parked or replaced.
    ///
    /// A drag of an annotation ends here too, its release going to whatever is in front by then — but not
    /// where the front is left only for a moment (`temporary`), for a document opened behind that gives it
    /// back in the same turn: the button is still down over the same page (ADR 10373).
    pub fn park_presentation(&mut self, temporary: bool) {
        if !temporary {
            self.showing.annotating.end_the_drag();
        }
        if self.showing.parked_presentation.is_some() {
            self.showing.parked_presentation = Some(self.presenting);
        }
    }

    /// Where the front goes back to once a document opened behind has its tab, asked before that tab
    /// takes the window's.
    #[must_use]
    pub fn gives_back(&self) -> GivesBack {
        let tab = self.documents.focused();
        GivesBack {
            tab,
            viewed: self.viewer.opened_over().unwrap_or(tab),
        }
    }

    /// Takes in a file that opened in a tab behind the window's front, and answers what the tab is
    /// called; `None` for every other document, which the window takes in itself.
    ///
    /// The tab was left while what opened the file waited: an outline's item to an embedded file, a
    /// prompt answered. **The tab's own state is renewed and nothing of the front's is touched** (ADR
    /// 10372): not its panels, its layout, its presentation or the levels its menu ticks. What the new
    /// file asks of a window is asked as its tab comes to the front, as of a document opened behind.
    pub fn opened_in_a_tab_behind(&mut self, id: DocumentId) -> Option<Result<String, String>> {
        if id == self.documents.focused() || self.documents.index_of(id).is_none() {
            return None;
        }
        let arrived = match self.arrivals.settle(id) {
            None => None,
            Some(arriving) => match arriving.bytes() {
                Ok(bytes) => Some((arriving.named.path.clone(), bytes)),
                Err(error) => {
                    return Some(Err(format!(
                        "cannot keep {} open for a second attempt: {error}",
                        arriving.named.path.display()
                    )));
                }
            },
        };
        let layout = match self.viewer.query(Query::Opening) {
            Answer::Opening(opening)
                if self
                    .viewer
                    .in_front()
                    .is_some_and(|front| front.document() == id) =>
            {
                Some(opening.layout)
            }
            _ => None,
        };
        if let Some((path, _)) = &arrived {
            self.documents.relabel(id, crate::documents::label(path));
        }
        let parked = self.documents.parked_mut(id)?;
        match arrived {
            Some((path, bytes)) => *parked = Showing::new(path, bytes, None),
            None => parked.replaced_in_place(),
        }
        parked.asking.opened();
        parked.report_due.opened();
        // The core opens a document at the window's levels (ADR 1145).
        parked.departures = viewer_core::RestrictionOverride::NONE;
        parked.parked_presentation = None;
        parked.titled = None;
        parked.catalog_due = true;
        if let Some(layout) = layout {
            parked.layout = layout;
        }
        Some(Ok(crate::documents::label(&parked.path)))
    }

    /// Restores the newly focused document's state without replaying its catalog or panel commands.
    /// The adopting host must synchronize core mode, clock, transient frames and effective chrome.
    pub fn restore_presentation(&mut self) {
        self.presenting = self.showing.parked_presentation.unwrap_or_default();
    }

    /// A window's state before its document has been read: a viewer with no viewport yet, one tab
    /// for the file at `path` under [`DOCUMENT`], and no thread started for anything but `ahead`,
    /// page one's drawing beside the opening thread's read. `widget_appearances` and `settings` are
    /// what the command line asked of the window, which every open sends before its document.
    #[must_use]
    pub fn new(
        path: &Path,
        bytes: pdf_syntax::FileBytes,
        fragment: Option<String>,
        trace: Trace,
        ahead: crate::Ahead,
        widget_appearances: WidgetAppearances,
        settings: crate::Settings,
    ) -> Self {
        Self {
            viewer: crate::loading::viewer((1, 1)),
            showing: Showing::new(path.to_owned(), bytes, fragment),
            // One document, and the strip hides itself for it — the launch path opens exactly the
            // one document it always has, under exactly the name it always had (ADR 1264).
            documents: crate::Documents::new(DOCUMENT, crate::documents::label(path)),
            arrivals: crate::Arrivals::new(),
            printing: None,
            answered_during_the_print: VecDeque::new(),
            close_asked: false,
            order: crate::in_order::Order::default(),
            archive_over: None,
            levels_over: None,
            fresh_copy_for: None,
            copy_to: None,
            cleaner: crate::clean::Cleaner::default(),
            endings: crate::errand::ending::Endings::default(),
            errand: None,
            smaller: None,
            smaller_told: None,
            taking_out: None,
            archive_steps_for: None,
            archive_kept: None,
            shelf: None,
            files: crate::remembered::Files::default(),
            save_held_for: None,
            on_paper: crate::printing::on_paper::OnPaper::default(),
            ctrl: false,
            // No thread yet, and none until a page needs one: `CLAUDE.md` section 2's rule that
            // nothing page one does not need happens before page one.
            drawing: crate::Drawing::new(),
            lane: None,
            retained: crate::stand_in::Retained::default(),
            hold: crate::stand_in::Hold::default(),
            oversized: crate::oversize::Oversized::default(),
            warned: None,
            trace,
            needle: String::new(),
            panels: crate::panel::PanelsOwed::default(),
            to_hear: hearing::ToHear::default(),
            changes_shown: None,
            title_shown: (DOCUMENT, 0),
            clock: None,
            pump: crate::presentation_pump::Pump::default(),
            arming: None,
            shown: None,
            shown_page: 0,
            strip: crate::signature_strip::Strip::default(),
            strip_scale: 1.0,
            signed_changes: crate::signed_changes::SignedChanges::default(),
            viewport: (1, 1),
            extent: None,
            ahead: Some(ahead),
            read_look: None,
            anticipated: None,
            preparing: None,
            refused: None,
            turning: None,
            behind_the_turn: VecDeque::new(),
            due: VecDeque::new(),
            deciding: None,
            decided_again: None,
            reading_ahead: None,
            awaiting: None,
            before_the_document: crate::before_the_document::BeforeTheDocument::default(),
            sized: false,
            presented: false,
            presenting: crate::Presenting::default(),
            submitter: crate::submit::Submitter::new(),
            archive: None,
            kept: crate::password::Kept::new(),
            converter: crate::archiving::Converter::new(),
            trusting: crate::Trusting::default(),
            grid_size: crate::page_grid::GridSize::default(),
            page_pictures: crate::page_pictures::PagePictures::default(),
            choosing: None,
            issuers: crate::issuers::Issuers::default(),
            refresher: crate::trusted_list_fetch::Refresher::new(),
            hears_settings: false,
            portal_calls: crate::policy::PortalCalls::new(),
            sounds: crate::sound::Sounds::new(),
            pictures: crate::video::Pictures::default(),
            widget_appearances,
            restrictions: standing(settings),
            separations: settings.separations,
            guidelines: false,
            null_font_substitute: false,
            turn_note: crate::TurnNote::default(),
            recent_commands: crate::command_search::Recent::default(),
            preferences: crate::Preferences::default(),
            tools: crate::tools::Tools::default(),
            messages: crate::message_line::Messages::default(),
            checking: false,
            room: crate::message_line::room::Room::default(),
            look: crate::kept_settings::Look::default(),
            keeper: crate::kept_settings::Keeper::default(),
        }
    }

    /// The same state, with the conversion `--archive` chose for the archive key (ADR 1954).
    #[must_use]
    pub fn archiving(self, archive: Option<viewer_core::Archiving>) -> Self {
        Self { archive, ..self }
    }

    /// The same state, its document-chosen requests sent through the proxy `--proxy` configured,
    /// each once a person agreed to it (`doc/questions/A1845`, ADR 4501).
    #[must_use]
    pub fn proxied(self, proxy: Option<crate::submit::reach::Proxy>) -> Self {
        Self {
            submitter: crate::submit::Submitter::through(proxy),
            ..self
        }
    }

    /// The same state, its sounds played by `hearing`'s player: what the launch told the core
    /// (ADR 3417).
    #[must_use]
    pub fn heard_by(self, hearing: crate::sound::Hearing) -> Self {
        Self {
            sounds: self.sounds.heard_by(hearing),
            ..self
        }
    }

    /// The same state, with the reader's words for whom it believes, which the trusted lists'
    /// fetch reads (ADR 2886).
    #[must_use]
    pub fn trusting(self, trusting: crate::Trusting) -> Self {
        Self { trusting, ..self }
    }

    /// The same state, its preferences what the command line stated (ADR 4191).
    #[must_use]
    pub fn preferring(self, preferences: crate::Preferences) -> Self {
        Self {
            preferences,
            ..self
        }
    }

    /// The same state, looking as the person had it look (ADR 11240). A form of the tools that
    /// nobody stated stays the one the window has.
    #[must_use]
    pub fn with_look(self, look: crate::kept_settings::Look) -> Self {
        let mut tools = self.tools;
        tools.form = look.tools.unwrap_or(tools.form); // not a repair: nothing was said.
        Self {
            tools,
            look,
            ..self
        }
    }

    /// The same state, with the document opening on its own thread (ADR 1811).
    #[must_use]
    pub fn opening(self, anticipated: crate::Loading<(Seat, Vec<Event>)>) -> Self {
        Self {
            anticipated: Some(anticipated),
            ..self
        }
    }

    /// The same state, saying at the join what the opening thread's directories refused
    /// ([`launch::Refusals::Held`]).
    #[must_use]
    pub fn refusing(self, refused: Option<std::sync::mpsc::Receiver<String>>) -> Self {
        Self { refused, ..self }
    }

    /// The file in `document`'s tab now, as the one that asks (ADR 9837).
    #[must_use]
    pub fn asker(&self, document: DocumentId) -> crate::asker::Asker {
        self.pump.files().asker(document)
    }

    /// Reads the document's title again where an edit of this sitting may have changed it, for the title
    /// bar and the tab: whether it did (ADR 11314).
    pub fn follow_the_title(&mut self) -> bool {
        let document = self.documents.focused();
        let now = (document, self.viewer.information_count(document));
        if self.title_shown == now || self.waits_for_its_document() {
            return false;
        }
        let untouched = now.1 == 0 && self.title_shown.0 != document;
        self.title_shown = now;
        if untouched {
            return false;
        }
        let Answer::Properties {
            information,
            metadata,
        } = self.viewer.query(Query::Properties)
        else {
            return false;
        };
        if self.showing.titled.is_some() || self.asks_for_its_title() {
            self.showing.titled = crate::documents::document_title(&information, metadata.as_ref());
        }
        let label = crate::documents::titled(&information, &self.showing.path);
        self.documents.relabel(document, label);
        self.panels.owe(crate::panel::Tab::Document);
        true
    }

    /// Whether the document in front asks for its title in the title bar.
    fn asks_for_its_title(&self) -> bool {
        matches!(
            self.viewer.query(Query::Preferences),
            Answer::Preferences(preferences) if preferences.display_doc_title
        )
    }

    /// Has the list of what was changed built again where it is `in_sight` and is another one than
    /// it shows. Asked before [`Self::take_the_panels_owed`], and once the panel or its tab is turned to.
    ///
    /// While it is shut nothing is told and nothing is built, whatever is edited; a document nothing
    /// was done to costs a comparison (ADR 11280).
    pub fn owe_the_changes(&mut self, in_sight: bool) {
        if !in_sight {
            return;
        }
        let count = self.viewer.past_count(self.documents.focused());
        if self.changes_shown.unwrap_or(0) != count {
            self.panels.owe(crate::panel::Tab::Document);
        }
    }

    /// The rows of *What I Changed* for the panel being built, or none where it is not `in_sight`.
    pub fn change_rows(&mut self, in_sight: bool) -> Vec<crate::panel::PanelRow> {
        let document = self.documents.focused();
        self.changes_shown = in_sight.then(|| self.viewer.past_count(document));
        if self.changes_shown.unwrap_or(0) == 0 {
            return Vec::new();
        }
        crate::past::rows(&crate::past::lines(&self.viewer, document))
    }

    /// The panels to build again now that the window's commands have run, in the order they are
    /// offered; none while a command waits behind a turn's read, which leaves them owed.
    ///
    /// A command that waits may be the `Command::Focus` or `Command::Close` that brings the
    /// window's document to the front of the core as well, and the panels are the core's answers
    /// (ADR 9767).
    pub fn take_the_panels_owed(&mut self) -> Vec<crate::panel::Tab> {
        if self.still_waits() {
            Vec::new()
        } else {
            self.owe_the_panels_known();
            self.panels.take()
        }
    }

    /// Whether the document in front is to have its catalog's `/PageMode` and `/PageLayout` obeyed
    /// now, which it then has been: not while a command waits behind a turn's read, for the reason
    /// [`Self::take_the_panels_owed`] gives — `Query::Opening` would answer for the other document.
    pub fn take_the_catalog_owed(&mut self) -> bool {
        !self.still_waits() && std::mem::take(&mut self.showing.catalog_due)
    }

    /// Whether a command that waited is still to be carried out: behind a read, come to its turn, or in
    /// the hands of a drain that is carrying out the one before it (ADR 10349).
    #[must_use]
    pub fn still_waits(&self) -> bool {
        !self.behind_the_turn.is_empty() || !self.due.is_empty() || self.order.holds_some()
    }

    /// Whether words typed into the text box `annotation` wait to be carried out, as
    /// [`Self::note_waits`] says of a note.
    #[must_use]
    pub fn text_box_waits(&self, annotation: pdf_syntax::ObjectId) -> bool {
        self.waiting()
            .filter_map(Behind::command)
            .any(|command| match command.bare() {
                Command::Edit(viewer_core::Edit::SetFreeText { annotation: of, .. }) => {
                    *of == annotation
                }
                _ => false,
            })
            || self
                .to_hear
                .typed()
                .contains(&hearing::Typed::TextBox(annotation))
    }

    /// Whether words typed into `note` wait to be carried out, so that its window says what the note
    /// held before them: an editor is written over by no answer older than what it shows, as
    /// [`crate::loading::fields_changed_behind`] says of a field (ADR 10546).
    #[must_use]
    pub fn note_waits(&self, note: pdf_syntax::ObjectId) -> bool {
        self.waiting()
            .filter_map(Behind::command)
            .any(|command| crate::loading::note_changed_by(command) == Some(note))
            || self.to_hear.typed().contains(&hearing::Typed::Note(note))
    }

    /// The fields whose last change waits to be carried out ([`crate::loading::fields_changed_behind`]),
    /// for a window that places controls over them.
    #[must_use]
    pub fn fields_waiting(&self) -> Vec<pdf_model::view::QualifiedName> {
        let on_their_way = self.to_hear.typed().iter().filter_map(|typed| match typed {
            hearing::Typed::Field(field) => Some(field.clone()),
            _ => None,
        });
        let mut fields = crate::loading::fields_changed_behind(self.waiting());
        fields.extend(on_their_way);
        fields
    }

    /// What was given and is not carried out: behind a read, come to its turn, or behind a print job.
    fn waiting(&self) -> impl Iterator<Item = &Behind> {
        self.behind_the_turn
            .iter()
            .chain(&self.due)
            .chain(self.order.held_back())
    }

    /// Whether the document in the window's front is still to be brought to the viewer's, by a command
    /// that waits or by the end of the drain ([`crate::in_order::Order`]), so that every answer of the viewer is about the other one. A window places no field's
    /// control and no popup meanwhile: placed then, they would stand for the document in front, and
    /// where it is a copy of the other they would be left standing once it is there (ADR 10262).
    #[must_use]
    pub fn waits_for_its_document(&self) -> bool {
        self.viewer
            .in_front()
            .is_some_and(|front| front.document() != self.documents.focused())
    }

    /// Every panel has been built from the core's answers for the document in front.
    pub fn panels_built(&mut self) {
        self.panels.built_for(self.showing.sitting());
    }

    /// The next step of the search the document in front has running, or nothing: where it has
    /// none, and while a turn's read is out.
    ///
    /// A step is a command that may turn the page, so one sent while a read is out waits behind it.
    /// A window that asked on every idle notice would queue a step for each, and the read's end
    /// would run them all in one turn of its loop (ADR 9765).
    #[must_use]
    pub fn search_step(&self) -> Option<Command> {
        (self.showing.search.runs() && self.turning.is_none() && !self.still_waits())
            .then_some(Command::Find(viewer_core::Find::Continue))
    }

    /// The find bar was closed: what it looks for is forgotten, and so is every search it began, in
    /// the document in front, in each tab behind it, and still waiting for a turn's read.
    ///
    /// The bar is the window's, so a tab whose search it began has nothing left to show one with.
    pub fn forget_the_searches(&mut self) {
        self.needle.clear();
        self.showing.search = crate::finding::Search::default();
        self.showing.finds.forget();
        for parked in self.documents.every_parked_mut() {
            parked.search = crate::finding::Search::default();
            parked.finds.forget();
        }
        for waiting in [&mut self.behind_the_turn, &mut self.due] {
            waiting.retain(|waiting| !matches!(waiting.command(), Some(Command::Find(_))));
        }
    }

    /// The search `document` has running, whether it is in front or behind.
    fn search_of(&mut self, document: DocumentId) -> Option<&mut crate::finding::Search> {
        if self.documents.focused() == document {
            return Some(&mut self.showing.search);
        }
        self.documents
            .parked_mut(document)
            .map(|parked| &mut parked.search)
    }

    /// Whether anything this window runs on a thread of its own is still out, so that the
    /// timer looking for it keeps running: a server's answer, a conversion, the trusted lists'
    /// refresh, a call to the desktop portal, or a sound being decoded or sounding. And whether
    /// a list of unsaved changes is to be written or read (ADR 11291).
    #[must_use]
    pub fn looking(&self) -> bool {
        self.answers_interval().is_some()
    }

    /// How long a window's timer waits before [`NativeWindow::take_the_answers`] looks again: the
    /// interval of whichever of [`Self::looking`]'s is out, or `None` where none is.
    #[must_use]
    pub fn answers_interval(&self) -> Option<std::time::Duration> {
        let answers = self
            .submitter
            .interval()
            .or(self.converter.interval())
            .or(self.cleaner.interval())
            .or(self
                .smaller
                .as_ref()
                .and_then(crate::smaller::InRows::interval))
            .or(self.refresher.interval())
            .or(self.portal_calls.interval())
            .or(self.sounds.interval());
        answers
            .into_iter()
            .chain(self.signed_changes.interval())
            .chain(unsaved_changes::interval(self))
            .chain(crate::page_choice::in_a_window::interval(self))
            .chain(self.looks_for_places())
            .min()
    }

    /// When a search for every place of a word is looked at again, where one runs in any tab.
    fn looks_for_places(&self) -> Option<std::time::Duration> {
        std::iter::once(&self.showing)
            .chain(self.documents.every_parked())
            .any(|showing| showing.black_out.is_looking())
            .then_some(crate::blackout::every_place::LOOK)
    }

    /// When the window should look at its pages again: the drawing thread's interval or the
    /// lane's beside it, the sooner, and `None` while neither has anything out (ADR 2070) — and
    /// [`crate::drawing::POLL`] while a turn's read is out or put off, which the same look takes in
    /// (ADRs 2344, 10192), [`crate::loading::READ_AHEAD_POLL`] while a read ahead is (ADR 4243), and the time
    /// left of a held picture's refresh (ADR 2510).
    #[must_use]
    pub fn drawing_interval(&self) -> Option<std::time::Duration> {
        let lane = self.lane.as_ref().and_then(|lane| lane.interval());
        let turning = (self.turning.is_some()
            || self.viewer.puts_off_a_read()
            || !self.behind_the_turn.is_empty())
        .then_some(crate::drawing::POLL);
        let reading = self
            .reading_ahead
            .as_ref()
            .map(|_| crate::loading::READ_AHEAD_POLL);
        let holding = self.hold.wait(std::time::Instant::now());
        [self.drawing.interval(), lane, turning, reading, holding]
            .into_iter()
            .flatten()
            .min()
    }
}

/// A native window: what its toolkit does, and — provided — what both toolkit hosts do alike.
///
/// The first six required methods are the three things a toolkit does differently inside the
/// shared methods — what is said, how a command reaches the loop, and how the page area is asked
/// to be drawn again — the deferral of the next open, and the borrow of the [`WindowState`]. The
/// rest are what [`Self::react`] hands to a toolkit, because each answers the event its own way
/// (ADR 1972). Every provided method was written twice, nearly or exactly alike, before it was
/// written here (ADR 1908 §3, ADR 1920).
pub trait NativeWindow {
    /// The toolkit-free half of this window's state.
    fn state(&self) -> &WindowState;

    /// The toolkit-free half of this window's state, to change.
    fn state_mut(&mut self) -> &mut WindowState;

    /// Puts a sentence where the person reads it, and on standard output; an empty one is nothing.
    fn say(&mut self, what: &str);

    /// [`crate::WindowAct::SignedRevision`]: the next of the front document's signatures, its
    /// signed revision opened in a tab of its own titled with the signature
    /// (`doc/questions/A1198`, ADR 3992).
    fn show_signed_revision(&mut self) {
        let Answer::Signatures(signatures) = self.state().viewer.query(Query::Signatures) else {
            self.say("no document is open, so there is no signature to show as signed");
            return;
        };
        if signatures.is_empty() {
            self.say(
                "this document carries no signature, so there is no revision to show as signed",
            );
            return;
        }
        let index = self
            .state()
            .showing
            .signed_shown
            .checked_rem(signatures.len())
            .unwrap_or(0);
        self.state_mut().showing.signed_shown = index.saturating_add(1);
        self.show_as_signed(index);
    }

    /// The document in front as the signature at `place` signed it, in a tab of its own beside it
    /// ([`viewer_core::SignedBy::place`], ADR 10906).
    fn show_as_signed(&mut self, place: usize) {
        if self.state_mut().signed_waits(place) {
            return;
        }
        let state = self.state();
        let Answer::Signatures(signatures) = state.viewer.query(Query::Signatures) else {
            return;
        };
        let Some(signature) = signatures.get(place) else {
            return;
        };
        let of = state.documents.focused();
        let (title, fits) = crate::documents::as_signed(&state.viewer, of, place);
        let named = crate::Named::signed_revision(
            &state.showing.path,
            title.as_deref().unwrap_or(signature),
            fits,
        );
        let bytes = state.showing.bytes.clone();
        let what = format!(
            "opening the document as {signature} signed it, read-only (ISO 32000-2 §12.8.1)"
        );
        self.say(&what);
        self.state_mut()
            .arrivals
            .wait_signed(named, Some(bytes), of, place);
        self.later_open_the_next();
    }

    /// State `state` of the front document's file, opened in a tab of its own to be read (ADR 11332).
    fn show_earlier_state(&mut self, state: usize) {
        let of = self.state().documents.focused();
        let named =
            crate::Named::earlier_state(&self.state().showing.path, state.saturating_add(1));
        let bytes = self.state().showing.bytes.clone();
        self.state_mut()
            .arrivals
            .wait_earlier(named, Some(bytes), of, state);
        self.later_open_the_next();
    }

    /// The dialogue `of` for the document in front.
    fn list_asked(&self, of: &ListOf) -> crate::list_dialogue::ListAsked {
        match of {
            ListOf::CleanCopy(choosing) => choosing.asked(),
            ListOf::LockedCopy(told) => told.asked(),
            ListOf::UnlockedCopy(told) => told.asked_without(),
            ListOf::ForPeople(choosing) => choosing.asked(),
            ListOf::Recent(listed) => crate::remembered::asked(listed),
            ListOf::Next(written) => written.next_asked(),
            ListOf::PageRange(pages) => pages.asked(),
            ListOf::EarlierStates => {
                let state = self.state();
                crate::earlier_states::asked(
                    &state.viewer.earlier_states(state.documents.focused()),
                )
            }
        }
    }

    /// The list of pages and its grid show the choice as it is now
    /// ([`Showing::choice`]), and the line under them what it says.
    fn show_the_choice(&mut self) {}

    /// The list of pages has the document's place, or has given it back, or shows its pages larger or smaller
    /// ([`Showing::grid`], [`WindowState::grid_size`]).
    fn show_the_grid(&mut self) {}

    /// The state that `answer` chose, opened.
    fn earlier_state_chosen(&mut self, answer: &crate::list_dialogue::ListAnswer) {
        let state = self.state();
        let many = state.viewer.states_of(state.documents.focused());
        if let Some(state) = crate::earlier_states::answered(answer, many) {
            self.show_earlier_state(state);
        }
    }

    /// Presents full screen the document whose catalog asked for it, on the reader's `yes`
    /// (`doc/questions/A1157`, ADR 3991): the act `p` performs, with §12.2's
    /// `/NonFullScreenPageMode` kept as the catalog stated it.
    fn enter_the_documents_full_screen(&mut self) {
        self.state_mut().presenting.enter();
        let presenting = self.state().presenting;
        self.state_mut().showing.parked_presentation = Some(presenting);
        self.start_the_clock();
        self.dispatch(Command::Present(presenting.mode()));
        self.apply_the_chrome();
    }

    /// Says a refusal, a restriction's warning or a repair note, where the reader sees it whatever
    /// the document asked of the window's furniture.
    ///
    /// [`Self::say`]'s sentence, and the status line put back first where Table 147's
    /// `/HideWindowUI` or full screen had hidden it ([`crate::Presenting::heard`], review 2342
    /// finding H02, ADR 3981): a document that may hide the line every such sentence goes to could
    /// turn the reader's `warn` into `off`.
    fn tell(&mut self, what: &str) {
        if what.is_empty() {
            return;
        }
        if self.state_mut().presenting.heard() {
            self.apply_the_chrome();
        }
        self.say(what);
    }

    /// What a file departs in, in the words of the standard: for the terminal, where a person is told of
    /// it by a line above the page (ADR 11213). *Notices* has it in its own shape
    /// ([`crate::message_line::told`]), so a window does not keep it here. A window without that line says
    /// it as anything else.
    fn note(&mut self, what: &str) {
        self.tell(what);
    }

    /// Raises `saying` as a line above the page, about `document` or about none (ADR 11213).
    fn raise(&mut self, document: Option<DocumentId>, saying: crate::message_line::Saying) {
        let state = self.state_mut();
        let name = document.map_or_else(String::new, |document| state.documents.label_of(document));
        state.messages.raise(document, &name, saying);
    }

    /// Page one of the document in front is on the screen: what is to be said of the document may stand
    /// now, and what is known of it is said.
    fn first_page_seen(&mut self) {
        let document = self.state().documents.focused();
        self.state_mut().messages.page_seen(document);
        self.say_what_stands();
        crate::blackout::in_a_window::attend(self.state_mut());
        unsaved_changes::first_page_is_up(self);
        // The viewer is answered for a page before the window has put it up, and the list of the last
        // files is not so much as looked for until then (ADR 11402).
        if self.state().presented {
            remembering::first_page_is_up(self);
        }
        settings::listens(self);
        self.begin_the_errand();
    }

    /// Takes in what a viewer that answers later has said, with what that leads to put on `queue`: at every
    /// turn of the window's loop, and when such a viewer has asked for one. Nothing, of one that answers at
    /// once.
    fn hear_the_viewer(&mut self, queue: &mut VecDeque<Command>) {
        hearing::hear(self, queue);
    }

    /// The window put up its first frame: what [`Self::first_page_seen`] left for it.
    fn first_frame_shown(&mut self) {
        remembering::first_page_is_up(self);
    }

    /// A person chose one of the commands about the files that are remembered. What comes back is the
    /// list for the window to put up; everything else is done.
    fn remembered(&mut self, wants: crate::remembered::Wants) -> Option<ListOf> {
        remembering::wanted(self, wants)
    }

    /// *Open Recent…* was answered: the document chosen opens, or is forgotten.
    fn recent_chosen(
        &mut self,
        listed: &[crate::remembered::Listed],
        answer: &crate::list_dialogue::ListAnswer,
    ) {
        remembering::chosen(self, listed, answer);
    }

    /// The list of files the desktop keeps is to have a document, or to have some no more. Nothing in a
    /// window that has no such list to reach. Never called before the person wanted files remembered,
    /// except to take some out.
    fn on_the_desktop(&mut self, _told: OnTheDesktop) {}

    /// The lines a document's own state makes, each once: after its first page, and again once its
    /// signatures were checked.
    fn say_what_stands(&mut self) {
        let document = self.state().documents.focused();
        self.use_kept_answers(document);
        let Some(facts) = self.state().viewer.facts(document) else {
            return;
        };
        let known = facts.signatures.is_some();
        for saying in crate::message_line::about::document(&facts) {
            self.raise(Some(document), saying);
        }
        // Whoever has gone on over a certification was told already, in the question.
        if self.state().showing.dirty
            && !self.state().viewer.went_on_over_a_certification(document)
            && let Some(saying) = crate::message_line::about::changed_after_signing(&facts)
        {
            self.raise(Some(document), saying);
        }
        if known {
            self.state_mut().messages.expect(document, false);
            changes_since::ask(self, document);
        }
    }

    /// Hands `document` what is kept of the issuers' answers it wants (ADR 11523). Before anything is said of
    /// its signatures, so that nobody reads that an issuer was not asked who has answered.
    fn use_kept_answers(&mut self, document: DocumentId) {
        let state = self.state_mut();
        let remember = state.look.remember;
        let now = crate::remembered::seconds();
        let kept = state
            .issuers
            .recall(&state.viewer, document, &state.files, remember, now);
        if kept.is_empty() {
            return;
        }
        for answer in kept {
            self.dispatch(answer);
        }
        let state = self.state_mut();
        let name = state.documents.label_of(document);
        crate::issuers::signatures_better(
            &mut state.messages,
            &state.signed_changes,
            &state.viewer,
            document,
            &name,
        );
    }

    /// Whether this window shows the strip beside the page: only then is a signed document compared with
    /// what was signed.
    fn shows_the_strip(&self) -> bool {
        false
    }

    /// A file opened as `document`: nothing was said of it yet, and whether something will be is known
    /// from what opening it read.
    fn expect_a_line(&mut self, document: DocumentId) {
        let state = self.state_mut();
        let expected = state.viewer.may_have_something_to_say(document);
        state.issuers.forget(document);
        state.messages.forget(document);
        state.endings.forget(document);
        state.messages.expect(document, expected);
    }

    /// How tall the row of the line above the page is, in device pixels; none in a window that shows
    /// no such line.
    fn message_row(&self) -> u32 {
        0
    }

    /// Makes the page's area shorter by a row for the line, or as tall as it was. The size the area has
    /// then is told as any other, and the page is scrolled on by
    /// [`crate::message_line::room::Change::by`] where it is `scrolled` at this moment.
    fn change_the_room(&mut self, change: crate::message_line::room::Change, scrolled: bool) {
        let _ = (change, scrolled);
    }

    /// How tall the bar of a task is, in device pixels; none in a window whose bar takes its place from
    /// the page's area itself.
    fn bar_row(&self) -> u32 {
        0
    }

    /// How much of the top of the page's area the bar of the task takes now, in device pixels.
    fn bar_above_the_page(&self) -> u32 {
        let state = self.state();
        if state.presenting.chrome().tool_bar && crate::tools::has_a_bar(state.tools) {
            self.bar_row()
        } else {
            0
        }
    }

    /// The page moves anyway, so the row above it is what the task's bar and the lines of the document in
    /// front want (ADRs 11213, 11296).
    fn settle_the_room(&mut self, scrolled: bool) {
        let document = self.state().documents.focused();
        // A report with nothing to say is told by no event, and after it no line is to come.
        if self.state().messages.expects(document) && self.state().viewer.report_is_made(document) {
            self.state_mut().messages.expect(document, false);
        }
        let state = self.state();
        let shown =
            !state.presenting.full_screen() && state.messages.wants_room(state.documents.focused());
        let line = if shown { self.message_row() } else { 0 };
        let wanted = self.bar_above_the_page().saturating_add(line);
        if let Some(change) = self.state_mut().room.settle(wanted) {
            self.change_the_room(change, scrolled);
        }
    }

    /// `document` opened and has no pages: said, since there is no page one to wait for.
    fn say_no_pages(&mut self, document: DocumentId) {
        self.say(&crate::no_pages(&crate::documents::label(
            &self.state().showing.path,
        )));
        self.state_mut().messages.page_seen(document);
        self.raise(Some(document), crate::message_line::about::no_pages());
    }

    /// Tells a reader's `warn` level's sentence, as [`Self::tell`] tells a refusal: a warning
    /// is owed where the reader sees it whatever the document asked of the window (review 2388
    /// finding Y19, ADR 4062).
    fn warn(&mut self, warning: &crate::Warning) {
        self.tell(warning.told());
    }

    /// Says a [`crate::Said`]: told where a warning is in it, said where none is (ADR 4062).
    fn speak(&mut self, said: &crate::Said) {
        if said.warns() {
            self.tell(said.words());
        } else {
            self.say(said.words());
        }
    }

    /// Runs one command through the viewer and answers everything it produced.
    fn dispatch(&mut self, command: Command);

    /// Opens the next document waiting once the loop now running has finished.
    fn later_open_the_next(&mut self);

    /// Has the page area drawn again from what the window now holds.
    fn repaint(&mut self);

    /// Puts the caption in the title bar, from [`Showing::caption`] and the document's name.
    fn retitle(&mut self);

    /// A document opened: the first, one beside it, or one a reader named on its way to a tab.
    fn opened(&mut self, document: DocumentId, pages: usize, queue: &mut VecDeque<Command>);

    /// §7.6.4.1's prompt, for the document in front or for one on its way to a tab.
    ///
    /// §7.6.4.1: "the interactive PDF processor should prompt for a password". The prompt is a
    /// window, and a window is a host's — which is the whole reason this event exists rather than
    /// a refusal. How many times to ask is `crate::password`'s, because the clause states no
    /// number and three hosts held three copies of the same three. A document on its way to a tab
    /// of its own counts its own prompts, because the count in the window's fields is the one in
    /// front's.
    fn password_required(&mut self, document: DocumentId);

    /// §12.6.4.8's URI, resolved against this document's own location where the action left it
    /// partial, then opened, declined or put to the person by the one policy three windows share
    /// — `CLAUDE.md`'s four levels over the act of starting another program on a string the
    /// *document* chose (ADRs 1079, 1155). What the toolkit owns is the dialogue.
    fn follow_the_link(&mut self, document: DocumentId, uri: &str) {
        requests::link(self, document, uri);
    }

    /// §12.7.6.2's submission, composed by `viewer-core`; whether this machine transmits it is
    /// `crate::may_submit`'s one answer rather than the window's (ADRs 1062, 1291).
    fn submit(&mut self, document: DocumentId, submission: pdf_model::submission::Submission) {
        requests::submit(self, document, submission);
    }

    /// A file the document named and the core cannot read for itself.
    ///
    /// Three of the five purposes are asked at one of four levels and §12.7.6.4's own file is
    /// not, and the difference is what each does: an import puts another file's *values* into
    /// the document being read, while a remote go-to, a thread in another file and a named page
    /// each make this program parse a second PDF — which is the act a person may want to be
    /// asked about. `crate::under_remote_documents` is the division, written once rather than in
    /// each of three windows (ADRs 1227, 1239). An import named by an absolute URI is fetched
    /// rather than read, under the level a submission is sent at (ADR 1527).
    fn needs_file(
        &mut self,
        wanted: viewer_core::Wanted,
        name: String,
        beside: bool,
        queue: &mut VecDeque<Command>,
    ) {
        requests::needs_file(self, wanted, &name, beside, queue);
    }

    /// A signature policy's published copy, under the level the menu holds — the one answer
    /// `crate::policy::may_fetch_signature_policy` gives (ADR 1738). Declined, it is said;
    /// fetched, its answer is looked for as a submission's is and a bound PDF opens beside.
    fn fetch_policy(&mut self, document: DocumentId, policy: crate::PublishedPolicy) {
        requests::fetch_policy(self, document, policy);
    }

    /// [`crate::WindowAct::TrustedLists`]: the European Union's trusted lists fetched into the
    /// directory the reader named, under the level the menu holds — the one answer
    /// `crate::trusted_list_fetch::may_fetch_trusted_lists` gives. Declined, it is said; fetched,
    /// its answer is looked for as a submission's is, said, and the directories read again go to
    /// the core as `Command::Trust` (ADR 2886).
    fn fetch_trusted_lists(&mut self) {
        requests::trusted_lists(self);
    }

    /// [`crate::WindowAct::FetchRevocation`]: the focused document's signers' revocation status
    /// fetched from the locations their certificates name, under the level the menu holds — the
    /// one answer `crate::revocation_fetch::may_fetch_revocation` gives. Declined, it is said;
    /// fetched, each answer is looked for as a submission's is, said, and handed to the document
    /// as `Command::RevocationMaterial` (ADR 4216).
    fn fetch_revocation(&mut self) {
        requests::revocation(self);
    }

    /// [`crate::WindowAct::SaveRevocation`]: what was fetched written into the focused document's
    /// §12.8.4.3 store by the save `Command::SaveRevocation` starts, whose file comes back as
    /// every save's does (ADR 4216).
    fn save_revocation(&mut self) {
        self.state_mut().copy_to = None;
        self.dispatch(Command::SaveRevocation);
    }

    /// §7.11.4's file, or §O.2.1's, taken out of the document: written, or opened beside it.
    fn extracted(
        &mut self,
        document: DocumentId,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        requests::extracted(self, document, asked, name, bytes, fragment);
    }

    /// §7.6.4.2's bit 3 granted: the print this toolkit offers, under the core's grant — which
    /// carries the fidelity the core decided (ADR 1180) and is what a submission over IPP is made
    /// under (ADR 8958) — and whether §12.2's `/Enforce` holds its scaling (ADR 2840).
    fn print(
        &mut self,
        pages: usize,
        grant: crate::print_submission::PrintGrant,
        scaling_held: bool,
    );

    /// The grant of `Command::OpeningList`: display the drop-down list of the choice field
    /// `field` now, its form's `preOpen` having run, and send `Command::OpenedList` once it is
    /// shown or could not be, which runs its `postOpen` (XFA 3.3 page 392; ADR 2791).
    fn open_list(&mut self, field: &pdf_model::view::QualifiedName);

    /// Text a copy produced, put where this toolkit's clipboard is.
    fn to_clipboard(&mut self, text: String);

    /// Arms whatever looks for a thread's answer on this toolkit's loop, where nothing was being
    /// looked for until now: a server's, or a conversion's report (ADRs 1291, 1954).
    fn look_for_answers(&mut self);

    /// Whether this window plays §13.3's sound itself, through [`WindowState::sounds`], rather
    /// than handing the sound's file to this machine's player as any other clip. `false` unless a
    /// toolkit says otherwise: the C ABI's window plays one only where its host draws pictures, and
    /// hands it to the program hosting it otherwise (ADRs 3329, 3578).
    fn plays_sounds(&self) -> bool {
        false
    }

    /// What wakes this toolkit's loop from the sound player's thread, asked once, at the first
    /// sound. Nothing by default: the timer [`Self::look_for_answers`] arms, or the one
    /// [`WindowState::answers_interval`] sets, looks at the player while a sound is out, and that
    /// look is the guarantee either way (ADR 3329).
    fn sound_wake(&self) -> crate::sound::Wake {
        Box::new(|| {})
    }

    /// What wakes this toolkit's loop from the video player's decoding thread, asked once, at the
    /// first clip with pictures. Nothing by default: only a window that sends
    /// `viewer_core::Command::ShowsVideoHere` is handed one (ADR 3545).
    fn picture_wake(&self) -> crate::sound::Wake {
        Box::new(|| {})
    }

    /// The toolkit's look at the clip's pictures, after anything that may have changed them — a
    /// clip started, stopped, paused or resumed: take the picture that is due
    /// ([`crate::video::Pictures::look`]), put it over its screen annotation, and arm the next
    /// look. Nothing by default, for a window that shows no pictures (ADR 3545).
    fn look_at_the_pictures(&mut self) {}

    /// `CLAUDE.md`'s *ask* level over an operation the document restricts, held as
    /// [`Asked::Restricted`]: the words are `crate::restriction`'s and the dialogue the toolkit's
    /// (ADR 1145).
    fn ask_whether_to_proceed(
        &mut self,
        document: DocumentId,
        operation: pdf_model::restriction::Operation,
        notes: &[String],
        number: viewer_core::QuestionNumber,
    ) {
        let asker = self.state().asker(document);
        let words = if operation == pdf_model::restriction::Operation::BreakCertification {
            let facts = self.state().viewer.facts(document);
            crate::message_line::about::before_a_certification_breaks(facts.as_ref())
        } else {
            crate::asked(operation, notes)
        };
        self.ask(
            Asked::Restricted {
                asker,
                operation,
                number,
            },
            &words,
        );
    }

    /// RFC 0008 section 6.3's one question per document before its scripts run, held as
    /// [`Asked::Scripts`] (ADR 1616).
    fn ask_whether_to_run_scripts(
        &mut self,
        document: DocumentId,
        script: &str,
        first_line: &str,
        number: viewer_core::QuestionNumber,
    ) {
        let asker = self.state().asker(document);
        self.ask(
            Asked::Scripts { asker, number },
            &crate::asked_to_run_scripts(script, first_line),
        );
    }

    /// The person leaves the document in front: every field they changed and have not finished
    /// with is committed in it, a file-select field's file read, and a refusal said as at any
    /// commit (`crate::TypedPaths::commit_all`, ADR 9752).
    ///
    /// Asked before another document takes the front, because a commit is about the document the
    /// core has in front, what it brings about is shown on the page in front, and this window's
    /// controls are about to be another's. A print holds the front (ADR 4363) and no commit starts
    /// one, so a caller asks about one before this and not again.
    fn leave_the_fields(&mut self) {
        let commits = self.state_mut().showing.typed_paths.commit_all();
        self.send_the_commits(commits);
    }

    /// The page shows `fields` now: every field a person changed and had not finished with whose
    /// control went with the page before is committed (`crate::TypedPaths::commit_gone`, ADR 9986).
    ///
    /// Asked by a window as it places its controls. Answers `true` where something was committed,
    /// and then the window has shown what it now holds in answer to that, so the caller's `fields`
    /// are out of date and it places nothing from them.
    #[must_use = "true says the fields given are out of date"]
    fn leave_the_fields_gone(&mut self, fields: &[viewer_core::FormField]) -> bool {
        // `fields` are the other document's, and what was typed there was finished with as it was left.
        if self.state().waits_for_its_document() {
            return false;
        }
        let commits = self.state_mut().showing.typed_paths.commit_gone(fields);
        let left = !commits.is_empty();
        self.send_the_commits(commits);
        left
    }

    /// Sends what finishing with some fields asks for, and says each file that could not be read.
    fn send_the_commits(&mut self, commits: Vec<crate::form::Commit>) {
        for commit in commits {
            if let Some(refusal) = &commit.refusal {
                self.say(&refusal.to_string());
            }
            for command in commit.commands {
                self.dispatch(command);
            }
        }
    }

    /// Brings `document`'s tab to the front, as choosing the tab does, the core's
    /// `viewer_core::Command::Focus` put on `queue`: for an act a person allowed `document` that
    /// happens on the page being looked at, where another tab took the front meanwhile (ADR 9742).
    fn bring_to_front(&mut self, document: DocumentId, queue: &mut VecDeque<Command>);

    /// One question at `CLAUDE.md`'s *ask* level, put to the person now — or held while the window
    /// presents full screen and put once it has left (`crate::presentation_pump`, ADR 2309), and
    /// behind a question that waits for its answer until that is given (ADR 9741).
    fn ask(&mut self, about: Asked, words: &crate::Question) {
        crate::PresentationPump::put_up(
            self,
            crate::question_queue::Held::Question {
                about,
                words: words.clone(),
            },
        );
    }

    /// Whether `closing` may go ahead now: `false` where it would end work that is in no file, and
    /// the question is put instead, whose yes comes back as [`Self::close_unasked`] (ADR 10054).
    fn may_close(&mut self, closing: crate::unsaved::Closing) -> bool {
        closing::may_close(self, closing)
    }

    /// Closes the document in front, or the window, whatever is unsaved: the toolkit's own act,
    /// reached once [`Self::may_close`] let it through or the person did.
    fn close_unasked(&mut self, closing: crate::unsaved::Closing);

    /// Ends the presentation the window shows full screen, as the key that leaves it does.
    fn stop_presenting(&mut self);

    /// Puts one question at `CLAUDE.md`'s *ask* level in front of the person, in this toolkit's
    /// dialogue, and hands what they answered — a dismissed dialogue answers `false` — to
    /// [`Self::answer_the_question`] with the same [`Asked`] (ADR 2105). Reached through
    /// [`Self::ask`].
    fn put_the_question(&mut self, about: Asked, words: &crate::Question);

    /// Whether a question is already waiting for its answer in a dialogue a second one would take
    /// the place of; `false` for a toolkit that puts each question in a window of its own.
    fn question_waiting(&self) -> bool;

    /// Whether the key press being handled is the repeat of one held down, where the toolkit says so.
    fn a_key_repeats(&self) -> bool {
        false
    }

    /// Whether a script's question is up in a dialogue a second one — another document's script's —
    /// would take the place of; `false` for a toolkit that puts each in a window of its own.
    fn script_question_waiting(&self) -> bool;

    /// What the person answered to the question [`Self::put_the_question`] put, carried out the
    /// way every window carries it out (ADR 2105).
    fn answer_the_question(&mut self, about: Asked, proceed: bool) {
        requests::answer(self, about, proceed);
        // A toolkit with one dialogue puts up the next question only once the answer to this one
        // has been carried out (ADR 9741).
        crate::PresentationPump::put_up_what_was_held(self);
    }

    /// What the person answered to it by its third button, [`crate::restriction::Answers::instead`].
    fn answer_the_question_instead(&mut self, about: Asked) {
        requests::answer_instead(self, about);
        crate::PresentationPump::put_up_what_was_held(self);
    }

    /// Asks where the copy `copying` of the document in front goes, in this toolkit's dialogue for a
    /// place, and has it made there.
    fn choose_where(&mut self, copying: crate::clean::Copying);

    /// Shows the dialogue of *Make Smaller…* as [`WindowState::smaller`] has it now: puts it up where it is
    /// not, changes it where it is, and takes it down where there is none any more (ADR 11587).
    fn show_smaller(&mut self);

    /// *Make Smaller…* of the document in front (ADR 11586).
    fn make_smaller(&mut self) {
        smaller::ask(self);
    }

    /// What the person did in its dialogue.
    fn smaller_did(&mut self, did: crate::smaller::Did) {
        smaller::did(self, did);
    }

    /// The person wants out of what its dialogue shows: back from a page that is looked at to the rows, and
    /// whether that was all. Where it was not, the window closes the dialogue.
    fn smaller_goes_back(&mut self) -> bool {
        let up = self.state_mut().smaller.as_mut();
        let back = up.is_some_and(crate::smaller::InRows::goes_back);
        if back {
            self.show_smaller();
        }
        back
    }

    /// The person put its dialogue away: what is being worked out is stopped, and nothing is kept.
    fn close_smaller(&mut self) {
        self.state_mut().smaller = None;
    }

    /// What the person answered to the question of `document`'s script that
    /// [`Self::ask_for_a_script`] put, sent to the script; another document's script's question,
    /// which waited for the one dialogue, goes up next (ADR 9741).
    fn answer_the_script(&mut self, document: DocumentId, answer: viewer_core::ScriptAnswer) {
        // None where the question was withdrawn while its dialogue still stood: nothing waits.
        if let Some(number) = self.state_mut().pump.take_script_up(document) {
            self.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
        }
        crate::PresentationPump::put_up_what_was_held(self);
    }

    /// RFC 0008 section 4.2's `app.alert` and `app.response`, in a dialogue of its own (ADR 1628).
    fn ask_for_a_script(&mut self, document: DocumentId, question: viewer_core::ScriptQuestion);

    /// A script's question whose wait ran out, taken down without answering it again (ADR 1643).
    fn withdraw_script_question(&mut self, document: DocumentId);

    /// `app.beep`: the display's one system sound, whichever of the five was asked for (ADR 1702).
    fn beep(&mut self, document: DocumentId, sound: pdf_model::view::Sound);

    /// The bar a page still being read showed, handed over to the page being drawn (ADR 1825):
    /// while a draw is shown as it stands the bar carries how much of the page's drawing there is,
    /// and it goes when the page lands.
    fn show_the_drawing(&mut self);

    /// Obeys Table 147's `/FitWindow` and `/CenterWindow` at a frame, while
    /// [`crate::Presenting::place`] says it is owed (ADR 1429).
    fn fit_the_window(&mut self);

    /// Table 147's `/CenterWindow`, asked for by the document opening in front: obeyed where the
    /// toolkit can place its own window, and said where it cannot (trap 5, ADR 1429).
    fn asked_to_centre(&mut self);

    /// Table 147's `/FitWindow` and `/CenterWindow` answered to the window's own `extents` at
    /// `scale` device pixels per logical pixel, for a window that resizes and moves itself by
    /// request: `None` where nothing is owed. The decision `viewer-qt` and the C window share
    /// (`placing`, ADR 2308).
    fn place_the_window(&mut self, scale: f32, extents: Extents) -> Option<Placement> {
        let placement = placing::place(self, scale, extents);
        // The size a document asks for is not one the person gave the window (ADR 11240).
        if let Some(Placement::Resize { width, height }) = placement
            && let (Ok(width), Ok(height)) = (width.try_into(), height.try_into())
        {
            self.state_mut().keeper.sized((width, height));
        }
        // Said on the launch topic, because the act is the toolkit's and comes later: a drive
        // reading the window's position reads it against this line (ADR 2345).
        self.state().trace.say(
            Topic::Launch,
            format_args!("placing the window, measured {extents:?}: {placement:?}"),
        );
        placement
    }

    /// Shows the document opening in front the way Table 29's `/PageMode` asks, with the chrome
    /// [`WindowState::presenting`] now says it may have.
    fn show_the_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode);

    /// Puts the window in the state [`WindowState::presenting`] now says — full screen or not,
    /// and the chrome it may show — after a change of the document in front brought another
    /// document's presentation forward (`crate::presentation_pump`, ADR 2300).
    fn apply_the_chrome(&mut self);

    /// Runs a queue of commands the way [`Self::dispatch`] runs one: until nothing is left, then
    /// the window is refreshed.
    fn drain(&mut self, queue: VecDeque<Command>);

    /// Reads what page one does not need beside it, on a thread of its own: §12.3.3's outline and
    /// §7.7.3's page tree, placed, which the open no longer reads (ADRs 1543, 1553).
    fn prepare(&mut self);

    /// Starts the thread for a report a person waits for, where the window has none out
    /// (ADR 10232): asked after each command, and once an answer has been taken in.
    fn prepare_what_waits(&mut self) {
        if self.state().preparing.is_none() && self.state().viewer.wants_a_preparation() {
            self.prepare();
        }
    }

    /// Has every file of the document in front looked for, its list of files being `in_sight`: asked
    /// after each command and when the list is turned to, and begun once, on the thread of
    /// [`Self::prepare`] and never before the document's first page is on the screen (ADR 11687). The
    /// list is owed again by the answer's `Event::AttachmentsChanged`.
    ///
    /// A document read by a confined worker keeps the shorter list: no message asks the worker.
    fn look_for_every_file(&mut self, in_sight: bool) {
        let state = self.state_mut();
        if !in_sight || state.waits_for_its_document() || !state.presented {
            return;
        }
        if let Seat::Here(viewer) = &mut state.viewer {
            viewer.look_at_every_file();
            self.prepare_what_waits();
        }
    }

    /// Puts how far page one has got on the status line, while the document is still opening.
    fn show_the_opening(&mut self);

    /// Takes down the bar a document still opening put up, answering whether there was one to
    /// take down.
    fn take_down_the_bar(&mut self) -> bool;

    /// Does what one event asks.
    ///
    /// **One match for both toolkit windows, and exhaustive**, so that an event added to the
    /// vocabulary fails to compile here, once; where its answer is a toolkit's, the method this
    /// arm calls is a required one and both hosts then fail until each supplies it. Every arm is
    /// one line handing the event to a method (habit 103), and the clause each answers is cited
    /// at the method (ADR 1972).
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant of `viewer_core::Event`, and the count is that enum's. \
                  Splitting it would lose the exhaustive match this method exists for"
    )]
    fn react(&mut self, event: Event, queue: &mut VecDeque<Command>) {
        crate::presentation_pump::follow_the_files(self, &event, queue);
        match event {
            Event::Opened { document, pages } => {
                // The core's plan went with the file that was here before this one.
                if let Some(search) = self.state_mut().search_of(document) {
                    *search = crate::finding::Search::default();
                }
                self.expect_a_line(document);
                self.opened(document, pages, queue);
                remembering::opened(self, document);
            }
            Event::OpenFailed { document, reason } => self.open_failed(document, &reason),
            // §7.6.5.1's failed match, said with the words that supply a key (ADR 2822).
            Event::RecipientRequired { document } => {
                self.open_failed(document, &crate::policy::recipient_required());
            }
            // A dialogue a document raises waits while the window presents (ADR 2309).
            Event::PasswordRequired { document } => crate::PresentationPump::put_up(
                self,
                crate::question_queue::Held::Password { document },
            ),
            // A file held for a §12.7.8 named page's password is read and put down again, and the
            // name it was asked under is closed so the window stops holding it (ADR 1335).
            Event::Closed(document) if self.state().arrivals.is(document) => {
                self.given_up(document);
            }
            // Three events with nothing to do here, for three different reasons. A close drops
            // everything derived from the document, and the tab it had is taken down by the
            // window's own `close_document`, which asked for it; damage is what a tier-1 host
            // repaints from `Query::Frame`, and the repaint at the end of every pump has already
            // been scheduled by the time this arrives; and an undo that passed no edit is for a
            // window that keeps its edits beside its viewer, which this one does not (ADR 10167).
            Event::Closed(document) => {
                let state = self.state_mut();
                state.messages.forget(document);
                state.endings.forget(document);
                state.signed_changes.stop(document);
            }
            // A file reached elsewhere the seat has opened by now, which is whom that is for.
            Event::Damage(_) | Event::PassedNoEdit { .. } | Event::ReachedElsewhere { .. } => {}
            Event::HeldInPlace { document, by } => {
                let said = crate::past::held(by, &self.state().viewer.past(document));
                self.tell(&said);
            }
            Event::PageChanged {
                document,
                index,
                label,
                of,
                section,
            } => {
                let caption =
                    crate::documents::caption(index, label.as_deref(), of, section.as_deref());
                self.turned(document, caption);
                crate::page_choice::in_a_window::turned(self, document, index);
                remembering::turned(self.state_mut(), document, index);
            }
            Event::NeedsRender(request) => self.needs_render(request),
            Event::OpenUri { document, uri } => self.follow_the_link(document, &uri),
            Event::Submit {
                document,
                submission,
            } => self.submit(document, *submission),
            Event::NeedsFile {
                document,
                purpose,
                name,
                beside,
                number,
            } => {
                let wanted = viewer_core::Wanted {
                    document,
                    purpose,
                    number,
                };
                self.needs_file(wanted, name, beside, queue);
            }
            Event::SignaturePoliciesPublished { document, policies } => {
                self.fetch_policies(document, policies);
            }
            // §12.4.4.1: played since the window was given a clock, and named where it is not.
            Event::Transition { transition, .. } => self.arm_transition(transition),
            Event::Extracted {
                document,
                asked,
                name,
                bytes,
                fragment,
            } => self.extracted(document, asked, &name, bytes, fragment),
            Event::Saved {
                document,
                save,
                bytes,
            } => self.write_saved((document, save), &bytes),
            Event::Appended {
                document,
                save,
                update,
            } => self.write_appended((document, save), &update),
            Event::FreshCopyOffered {
                document,
                refusal,
                carried,
            } => {
                self.state_mut().fresh_copy_for = Some(document);
                let mut question = crate::saving::fresh_copy_question(&refusal, carried);
                if let Some(copy) = &self.state().copy_to
                    && copy.document == document
                    && copy.has_a_place()
                {
                    question = question.at_the_place_chosen(&copy.place);
                }
                self.offer_fresh_copy(&question);
            }
            Event::FreshCopy {
                document,
                save,
                bytes,
            } => self.write_fresh_copy((document, save), &bytes),
            Event::Dirty { document, dirty } => self.dirtied(document, dirty),
            Event::Searched {
                document,
                found,
                remaining,
                wrapped,
            } => self.searched(document, found.as_ref(), remaining, wrapped),
            Event::Reported {
                document,
                page,
                notes,
            } => {
                if !saves::is_only_the_first_step(self.state(), document, &notes) {
                    self.reported(page, &notes);
                }
            }
            Event::Refused {
                document,
                operation,
                notes,
            } => {
                // A copy that may not be made is over: the next save is not one of it.
                if operation == pdf_model::restriction::Operation::Save {
                    let _ = self.copy_place(document);
                }
                self.refused(&notes);
            }
            Event::Warned { notes, .. } => self.warned(&notes),
            printing @ Event::Printing {
                document,
                pages,
                scaling_held,
                ..
            } => {
                // `of` answers a grant for every `Event::Printing`, which is what this arm holds.
                if let Some(grant) = crate::print_submission::PrintGrant::of(&printing) {
                    self.state_mut().printing = Some(document);
                    // A print that waited may find another tab chosen since. The job shows its own
                    // document, and that tab comes to the front after it (ADR 10375).
                    if self.state().documents.focused() != document {
                        self.bring_to_front(document, queue);
                    }
                    self.print(pages, grant, scaling_held);
                }
            }
            Event::ListOpens { document, field } => self.list_opens(document, &field),
            // Table 22's bit 11 granted: the conversion runs on a thread of its own (ADR 1954).
            granted @ Event::Archiving { .. } => self.convert(granted),
            Event::Copied {
                logical,
                page_order,
                ..
            } => self.copied(logical, &page_order),
            Event::Asking {
                document,
                operation,
                notes,
                number,
            } => {
                if operation == pdf_model::restriction::Operation::Process {
                    self.state_mut().arrivals.asked_about(document);
                }
                self.ask_whether_to_proceed(document, operation, &notes, number);
            }
            Event::AskingToRunScripts {
                document,
                script,
                first_line,
                number,
            } => self.ask_whether_to_run_scripts(document, &script, &first_line, number),
            Event::ScriptAsking {
                document,
                question,
                number,
            } => crate::PresentationPump::put_up(
                self,
                crate::question_queue::Held::Script {
                    document,
                    question,
                    number,
                },
            ),
            // Withdrawn before anybody saw it, it leaves the hold and is said withdrawn as one on
            // the screen would be.
            Event::ScriptQuestionWithdrawn { document }
                if self.state_mut().pump.withdraw_held_script(document) =>
            {
                let name = self.state().documents.label_of(document);
                self.say(&crate::script_asks::withdrawn(&name));
            }
            Event::ScriptQuestionWithdrawn { document } => {
                let _ = self.state_mut().pump.take_script_up(document);
                self.withdraw_script_question(document);
                crate::PresentationPump::put_up_what_was_held(self);
            }
            Event::Beep { document, sound } => self.beep(document, sound),
            Event::Console { document, request } => self.console(document, request),
            // A sound's own samples are for a window that plays it here; one that does not hands
            // its file over as any other clip (ADRs 3301, 3329).
            Event::Media {
                document,
                content_type,
                media,
                sound,
            } => self.media(document, content_type.as_deref(), media, sound),
            Event::OperateMedia {
                document,
                annotation,
                operation,
            } => self.operate_media(document, annotation, operation),
            // §13.4's poster retrieved from the movie file, decoded beside the window (ADR 3609).
            Event::Poster {
                document,
                annotation,
                movie,
                fit,
                quarter_turns,
            } => {
                let wake = self.picture_wake();
                self.state_mut().pictures.poster(
                    crate::video::poster::Asked {
                        document,
                        annotation,
                        movie,
                        fit,
                        quarter_turns,
                    },
                    || wake,
                );
                self.look_at_the_pictures();
            }
            Event::AttachmentsChanged { document } => {
                self.panel_moved(document, crate::panel::Tab::Files);
            }
            Event::LayersChanged { document } => {
                self.state_mut().page_pictures.another();
                self.panel_moved(document, crate::panel::Tab::Layers);
            }
            // Each list names pages by where they stood.
            Event::PagesRearranged {
                document,
                went,
                led,
            } => {
                crate::page_choice::in_a_window::rearranged(self, document, &went);
                // What an earlier deletion broke is said of pages that stand elsewhere now, or is undone.
                self.state_mut()
                    .messages
                    .withdraw(Some(document), crate::message_line::Subject::LedThere);
                if let Some(saying) = crate::message_line::about::led_there(&led) {
                    self.raise(Some(document), saying);
                }
                let state = self.state_mut();
                if state.documents.focused() == document {
                    state.panels.owe_every();
                }
            }
        }
    }

    /// A page turn: the title bar, and what the pages now on the screen could not draw.
    ///
    /// §12.4.2: "Page labels and page indices need not coincide". Both are shown, because a
    /// label alone cannot say "of 320" ([`crate::documents::caption`]). A turn of a document behind
    /// the front, whose command waited for a page being read, is its own tab's caption.
    fn turned(&mut self, document: DocumentId, caption: String) {
        let state = self.state_mut();
        if state.documents.focused() == document {
            state.showing.caption = caption;
            self.retitle();
            self.restate();
        } else if let Some(showing) = state.documents.parked_mut(document) {
            showing.caption = caption;
        }
    }

    /// The files `document` lists are others than they were: §7.11.4's list was edited, or the page
    /// in view became one that carries files of its own. The panel that lists them is owed.
    ///
    /// One that is not in front owes nothing, since every panel is built again when its tab comes
    /// back.
    fn panel_moved(&mut self, document: DocumentId, tab: crate::panel::Tab) {
        let state = self.state_mut();
        if state.documents.focused() == document {
            state.panels.owe(tab);
        }
    }

    /// §8.11.4.3's switch on a layer's row was moved.
    ///
    /// The panel is built again whatever comes of it, because a toolkit's switch already shows
    /// what the person asked for, and the reader's level for a locked layer may have refused it or
    /// may still be asking (ADR 4008). Nothing moved in the document then, so nothing else says so.
    fn switch_the_layer(&mut self, group: pdf_syntax::ObjectId, on: bool) {
        if self.a_row_may_act() {
            self.state_mut().panels.owe(crate::panel::Tab::Layers);
            self.dispatch(Command::SetGroup { group, on });
        }
    }

    /// Whether a row of the panels may be acted on: only while the panels are the front document's.
    ///
    /// A row names an object, a page or a file of the document it was built from, and between a
    /// change of tab and the end of a page's read the panels are still the other document's. The
    /// row's command would wait behind the `Command::Focus` and reach the document in front, where
    /// the same number is another object. The window says so rather than doing nothing (ADR 9767).
    fn a_row_may_act(&mut self) -> bool {
        let state = self.state();
        if state.panels.are_of(state.showing.sitting()) {
            return true;
        }
        self.say(PANELS_BEHIND);
        false
    }

    /// Says again what the pages now on the screen could not draw.
    ///
    /// **`Query::Reports` is where a host that cleared its status bar finds it again**, and under
    /// Table 29's continuous arrangements it is the only way to be right: the events came page by
    /// page as each was interpreted, and a scroll that brings a page back does not interpret it
    /// again. The wording is `crate::status`'s, so that three hosts say one sentence.
    fn restate(&mut self) {
        let Answer::Reports(pages) = self.state().viewer.query(Query::Reports) else {
            return;
        };
        let said = crate::status::on_screen(&pages);
        if self.message_row() > 0 {
            self.note(&said);
        } else {
            self.say(&said);
        }
    }

    /// A page the core asks to have drawn, **handed to the drawing thread rather than drawn on the
    /// toolkit's** (ADR 0668): `rasterize` inside the toolkit's loop would let a page written to
    /// draw for 27.6 s take the window with it — no repaint, no key, and no thread from which
    /// `pdf_render::Interrupt` could be raised. What comes back arrives in the toolkit's
    /// `take_the_drawn`.
    ///
    /// The rows the window shows are drawn first, and the rest of the page after (ADR 1868). A
    /// page zoomed past its window is held, and drawn as the window shows it once the commands are
    /// run (ADRs 1892, 1930).
    fn needs_render(&mut self, request: viewer_core::RenderRequest) {
        // A page shown as an older state of the document had it is asked for under that ink, which
        // is no word that the document has gone back to it (ADR 10181).
        if !self.state().viewer.is_behind(request.page) {
            self.state_mut().retained.asked(&request);
        }
        let viewport = self.state().viewport;
        if !self.state_mut().oversized.asked(&request, viewport) {
            // The lane beside the drawing thread is offered the page first, unless the drawing
            // thread is about to finish it from the page drawn while it was read (ADR 2070).
            let request = if self.state().drawing.finishes_ahead(&request) {
                self.state().trace.say(
                    Topic::Frames,
                    format_args!(
                        "page {} is finished from its drawing made while it was read",
                        request.page.saturating_add(1)
                    ),
                );
                Some(request)
            } else {
                let shown = self.shown_of(&request);
                match self.state_mut().lane.as_mut() {
                    Some(lane) => lane.offer(request, shown),
                    None => Some(request),
                }
            };
            if let Some(request) = request {
                let seen = self.seen_of(&request);
                self.state_mut().drawing.ask_showing(request, seen);
            }
        }
    }

    /// What the lane beside the drawing thread has finished, with what it said and the requests it
    /// handed back given to the drawing thread (ADR 2070) — empty for a window with no lane.
    fn take_the_lane(&mut self) -> Vec<crate::Finished> {
        let settle = (!self.state().presented).then_some(crate::drawing::SETTLE);
        let title = self
            .state()
            .lane
            .as_ref()
            .and_then(|lane| lane.title().map(str::to_owned));
        let Some(handed) = self
            .state_mut()
            .lane
            .as_mut()
            .map(|lane| lane.collect(settle))
        else {
            return Vec::new();
        };
        for traced in &handed.traced {
            self.state()
                .trace
                .say(Topic::Frames, format_args!("{traced}"));
        }
        for said in &handed.said {
            self.say(said);
        }
        let now = self
            .state()
            .lane
            .as_ref()
            .and_then(|lane| lane.title().map(str::to_owned));
        if now != title {
            self.retitle();
            if let Some(now) = now {
                let document = self.state().documents.focused();
                self.raise(Some(document), crate::message_line::about::slower_way(&now));
            }
        }
        for request in handed.back {
            let seen = self.seen_of(&request);
            self.state_mut().drawing.ask_showing(request, seen);
        }
        // A window drawn ahead of its page answers nothing: it is the request's picture until the
        // page lands (ADR 2322), and nothing else repaints for it.
        let ahead = !handed.windows.is_empty();
        for (finished, window) in handed.windows {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} window {}x{} at {},{} drawn on the graphics device ahead of its page \
                     in {:?}, waited {:?}",
                    finished.request.page.saturating_add(1),
                    window.width,
                    window.height,
                    window.x,
                    window.y,
                    finished.cost,
                    finished.waited
                ),
            );
            if let Some(viewer_core::Rendered::Raster(raster)) = finished.outcome {
                self.state_mut()
                    .oversized
                    .ahead(&finished.request, window, raster);
            }
        }
        if ahead {
            self.repaint();
        }
        for finished in &handed.finished {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} drawn on the graphics device and read back {}x{} in {:?}",
                    finished.request.page.saturating_add(1),
                    finished.request.target.width,
                    finished.request.target.height,
                    finished.cost
                ),
            );
        }
        handed.finished
    }

    /// §12.8.3.4.4's policies, whose published copies are fetched under the same level a form is
    /// sent at and opened beside only where a copy is the one the signer signed (ADR 1738): each
    /// one asked of [`Self::fetch_policy`].
    fn fetch_policies(&mut self, document: DocumentId, policies: Vec<crate::PublishedPolicy>) {
        for policy in policies {
            self.fetch_policy(document, policy);
        }
    }

    /// Table 22's bit 11 granted: the conversion starts on a thread of its own, and its report
    /// is looked for on the toolkit's loop, armed here where nothing was being looked for (ADR
    /// 1954).
    fn convert(&mut self, granted: Event) {
        let first = !self.state().looking();
        self.start_archiving(granted);
        if first && self.state().looking() {
            self.look_for_answers();
        }
    }

    /// Whether the document has changes a save would write, in the title bar's mark.
    fn dirtied(&mut self, document: DocumentId, dirty: bool) {
        let state = self.state_mut();
        if state.documents.focused() == document {
            state.showing.dirty = dirty;
            self.retitle();
            if dirty {
                self.say_what_stands();
            }
        } else if let Some(showing) = state.documents.parked_mut(document) {
            showing.dirty = dirty;
        }
    }

    /// `CLAUDE.md`: a document's restrictions are the reader's to set, and it shall always be
    /// possible to turn them off. The sentence is `crate::refused` rather than a window's own
    /// because it names the word the argument parser takes (ADR 0604).
    fn refused(&mut self, notes: &[String]) {
        self.tell(&crate::refused(notes));
        let document = self.state().documents.focused();
        self.raise(
            Some(document),
            crate::message_line::about::not_allowed(notes),
        );
    }

    /// The *warn* level of `CLAUDE.md`'s four (ADR 0814): a sentence after an edit that went
    /// ahead. *Ask* is [`Self::ask_whether_to_proceed`], in the modal shape §7.6.4.1's password
    /// already had (ADR 1145).
    fn warned(&mut self, notes: &[String]) {
        self.tell(&crate::warned(notes));
        let document = self.state().documents.focused();
        self.raise(
            Some(document),
            crate::message_line::about::done_anyway(notes),
        );
    }

    /// What a copy produced, on the clipboard, and how much of it in which order.
    fn copied(&mut self, logical: Option<String>, page_order: &str) {
        if let Some(copied) = crate::copied(logical, page_order) {
            self.say(&copied.said());
            self.to_clipboard(copied.text);
        }
    }

    /// The list of what was changed, on the clipboard for whoever has to say what was
    /// ([`crate::past::written_out`]).
    fn copy_the_changes(&mut self) {
        let document = self.state().documents.focused();
        let text = crate::past::written_out(&self.state().viewer, document);
        self.say(&crate::past::copied(&text));
        if !text.is_empty() {
            self.to_clipboard(text);
        }
    }

    /// A script's console request: this window's console is its log, so it is said (ADR 1771).
    fn console(&mut self, document: DocumentId, request: pdf_model::view::ConsoleRequest) {
        let said =
            crate::script_timers::console(&self.state().documents.label_of(document), request);
        self.say(&said);
    }

    /// §13.2.4.2's clip, a movie's or a sound's file, under the level the window holds: handed to
    /// this machine's player through the desktop portal, put to the person first, or declined, and
    /// said in each case (ADR 3201) — and a sound holding its own samples, in a window that plays
    /// sounds, played here at the same level (ADR 3329).
    fn media(
        &mut self,
        document: DocumentId,
        content_type: Option<&str>,
        media: viewer_core::Media,
        sound: Option<Box<viewer_core::SoundData>>,
    ) {
        let label = self.state().documents.label_of(document);
        let missing = self
            .plays_sounds()
            .then(|| self.state().sounds.hearing().missing().map(str::to_owned))
            .flatten()
            .filter(|_| crate::is_a_sound(content_type, sound.is_some()));
        let directory = self.directory_of(document);
        let level = self.state().restrictions.media_files();
        let opener = self.media_opener();
        let decided = if let Some(missing) = &missing {
            // No helper to play it through: handed on as any window that plays nothing hands it,
            // and said (ADR 3417).
            crate::handing_without_helper(
                &label,
                directory.as_deref(),
                content_type,
                media,
                missing,
                level,
                opener,
            )
        } else {
            let sound = sound
                .filter(|_| self.plays_sounds() && self.state().sounds.hearing().plays_here())
                .map(|sound| *sound);
            crate::handing_here(
                &label,
                directory.as_deref(),
                content_type,
                media,
                sound,
                level,
                opener,
            )
        };
        if missing.is_some() && matches!(decided, crate::Handing::Hand { .. }) {
            self.state_mut().sounds.handed_on();
            self.retitle();
        }
        if let Some(missing) = &missing {
            self.raise(
                Some(document),
                crate::message_line::about::helper_missing(missing),
            );
        }
        match decided {
            crate::Handing::Hand {
                handed: crate::Handed::Here { name, sound },
                note,
            } => self.play_here(document, &label, &name, sound, note.as_ref()),
            crate::Handing::Hand { handed, note } => {
                self.hand_media_over(&label, &handed, note.as_ref());
            }
            crate::Handing::Ask { handed, question } => {
                let asker = self.state().asker(document);
                self.ask(Asked::Media { asker, handed }, &question);
            }
            crate::Handing::Refuse(said) => self.tell(&said),
        }
    }

    /// §13.3's sound the level or the person let through, played in this window: handed to the
    /// player, which the first sound makes with this toolkit's wake, and which starts the media
    /// worker and the sound helper on its own thread (ADRs 3301, 3317, 3329). The window links no
    /// audio library; the helper does.
    fn play_here(
        &mut self,
        id: DocumentId,
        document: &str,
        name: &str,
        sound: viewer_core::SoundData,
        note: Option<&crate::Said>,
    ) {
        let first = !self.state().looking();
        let wake = (!self.state().sounds.started()).then(|| self.sound_wake());
        let (of, clip) = (quoted(document), quoted(name));
        // A clip with pictures shows them here and sounds its sound through the same player as
        // any other (ADR 3538); its sound and its pictures start together.
        let shown = crate::video::Shown::of(id, format!("{of}: the clip {clip}"), &sound);
        self.state_mut().sounds.play(
            crate::sound::Played {
                document: id,
                label: format!("{of}: the sound {clip}"),
                sound,
            },
            || wake.unwrap_or_else(|| Box::new(|| {})),
        );
        if let Some(shown) = shown {
            let wake = self.picture_wake();
            // The pictures follow the sound just handed over (ADR 3555).
            let sound = self.state().sounds.listening();
            self.state_mut().pictures.play(shown, sound, || wake);
            self.look_at_the_pictures();
        }
        if let Some(note) = note {
            self.speak(&note.clone().after(&format!("{of}: the sound {clip} ")));
        }
        if first && self.state().looking() {
            self.look_for_answers();
        }
    }

    /// §12.6.4.14's stop, pause or resume of the rendition associated with `annotation`: performed
    /// by the player where this window plays sounds and has the associated one in hand, and its
    /// "there is no effect" said otherwise — a window that plays nothing itself handed every clip
    /// to this machine's player, which it cannot reach (ADR 3433).
    fn operate_media(
        &mut self,
        document: DocumentId,
        annotation: pdf_syntax::ObjectId,
        operation: viewer_core::MediaOperation,
    ) {
        let label = self.state().documents.label_of(document);
        // The clip's pictures answer the operation beside its sound, and the clause's "there is
        // no effect" is said only where neither acted (ADR 3433).
        let pictures = self
            .state_mut()
            .pictures
            .operate(document, annotation, operation);
        if pictures {
            self.look_at_the_pictures();
        }
        let unanswered = if self.plays_sounds() {
            self.state_mut()
                .sounds
                .operate(document, annotation, operation)
        } else {
            Some(crate::sound::unassociated(annotation, operation))
        };
        if let Some(said) = unanswered.filter(|_| !pictures) {
            self.say(&format!("{label}: {said}"));
        }
    }

    /// What the player has said since the last look: each sentence said, and the last that holds
    /// in the title (ADR 3329).
    fn take_the_sounds(&mut self) {
        let heard = self.state_mut().sounds.heard();
        if heard.is_empty() {
            return;
        }
        for said in &heard {
            self.say(said.sentence());
        }
        // Table 294's `/W` 3: the rectangle the sound plays in is painted while it plays (ADR 3407).
        for command in self.state_mut().sounds.repainted() {
            self.dispatch(command);
        }
        self.retitle();
    }

    /// Hands a clip the level or the person let through to this machine's player and says what
    /// became of it: through the desktop portal, whose failure after the call is taken in with the
    /// window's other answers and said here (ADR 3219). The C ABI's window hands it to the program
    /// hosting it instead, which is the platform's own (ADR 3217).
    fn hand_media_over(
        &mut self,
        document: &str,
        handed: &crate::Handed,
        note: Option<&crate::Said>,
    ) {
        let first = !self.state().looking();
        let portal = self.state().portal_calls.portal();
        let said = crate::policy::hand_over_media_to(document, handed, note, &portal);
        self.speak(&said);
        if first && self.state().looking() {
            self.look_for_answers();
        }
    }

    /// Hands §12.6.4.6's launched document at `path` to this machine's own handler, saying so
    /// once it is started — with `warning`, told, where the level gave one (ADR 4062) — and the
    /// reason where it could not be (ADR 2171). The C ABI's window
    /// hands it to the program hosting it instead (ADR 3217).
    fn hand_launched_over(&mut self, name: &str, path: &Path, warning: Option<&crate::Warning>) {
        let told = self.state().portal_calls.told();
        let first = !self.state().looking();
        match crate::policy::hand_over_telling(path, &told) {
            Ok(()) => self.speak(&crate::Said::with(crate::policy::handed(name), warning)),
            Err(error) => self.say(&crate::policy::not_handed(name, &error.to_string())),
        }
        if first && self.state().looking() {
            self.look_for_answers();
        }
    }

    /// What a question calls the program a URI or a launched document would be handed to:
    /// [`crate::URI_HANDLER`], or the name the C ABI's window gives the program hosting it — a
    /// question names what [`Self::hand_link_over`] and [`Self::hand_launched_over`] would do
    /// (ADR 9792).
    fn opener(&self) -> &'static str {
        crate::URI_HANDLER
    }

    /// [`Self::opener`] for a media clip, which [`Self::hand_media_over`] gives to the desktop
    /// portal.
    fn media_opener(&self) -> &'static str {
        crate::policy::DESKTOP_PORTAL
    }

    /// Hands §12.6.4.8's resolved URI, which the level or the person let through, to this
    /// machine's [`crate::URI_HANDLER`]. The C ABI's window owes it to the program hosting it
    /// instead, whose platform has an opener of its own and may have no `xdg-open` (ADR 3280).
    ///
    /// # Errors
    ///
    /// The [`crate::HandOverError`] to say where nothing was handed over.
    fn hand_link_over(&mut self, uri: &str) -> Result<(), crate::HandOverError> {
        let told = self.state().portal_calls.told();
        let first = !self.state().looking();
        crate::policy::open_uri_telling(uri, &told)?;
        if first && self.state().looking() {
            self.look_for_answers();
        }
        Ok(())
    }

    /// Takes whatever the drawing thread has finished and answers the viewer for it.
    ///
    /// **A `Finished` whose outcome is `None` is answered to nobody**, which is trap 20 and is why
    /// the type carries an `Option` rather than a `Rendered`: `Rendered::Failed` would record the
    /// page as answered for and stop the scheduler ever asking again, which freezes a page this
    /// window merely chose not to finish drawing.
    ///
    /// **Before the first frame this waits, and after it this only asks** — ADR 0678. A poll
    /// cannot be dispatched while the toolkit's loop is inside its own first frame, and that frame
    /// is the expensive one, so page one used to wait the whole of it out for an answer that was
    /// ready in three milliseconds. A window with nothing on the screen has no frame to spoil and
    /// no input to lose, and `crate::drawing::SETTLE` bounds the whole of what it may spend.
    fn take_the_drawn(&mut self, queue: &mut VecDeque<Command>) {
        self.take_the_turn(queue);
        self.take_the_read_ahead();
        let laned = self.take_the_lane();
        let drawn = if self.state().presented {
            self.state_mut().drawing.collect()
        } else {
            self.state_mut().drawing.settle(crate::drawing::SETTLE)
        };
        if let Some(lane) = self.state_mut().lane.as_mut() {
            for finished in drawn.iter().filter(|finished| finished.outcome.is_some()) {
                lane.processor_drew(&finished.request, finished.cost);
            }
        }
        let drawn: Vec<crate::Finished> = laned.into_iter().chain(drawn).collect();
        // A draw that ended takes the bar it was showing with it.
        if !drawn.is_empty() {
            self.show_the_drawing();
        }
        for finished in drawn {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} {} {}x{} in {:?}, waited {:?}",
                    finished.request.page.saturating_add(1),
                    if finished.outcome.is_some() {
                        "rasterised"
                    } else {
                        "abandoned after"
                    },
                    finished.request.target.width,
                    finished.request.target.height,
                    finished.cost,
                    finished.waited
                ),
            );
            self.declined_in(&finished.request, finished.declined, queue);
            let Some(rendered) = finished.outcome else {
                continue;
            };
            // The page's own frame, so the window that stood in for it since a notch back is let
            // go (ADR 1930).
            self.state_mut().oversized.answered_whole(&finished.request);
            if let viewer_core::Rendered::Raster(raster) = &rendered {
                let began = std::time::Instant::now();
                if self.state_mut().retained.landed(&finished.request, raster) {
                    self.state().trace.say(
                        Topic::Frames,
                        format_args!(
                            "page {} retained, {} held, in {:?}",
                            finished.request.page.saturating_add(1),
                            self.state().retained.len(),
                            began.elapsed()
                        ),
                    );
                }
            }
            queue.push_back(Command::RenderReady {
                token: finished.request.token,
                rendered,
            });
            self.answered(&finished.request, queue);
        }
        self.take_the_windows(queue);
        self.mind_a_long_draw();
        self.mind_the_hold();
    }

    /// The refresh rate of the display the window is on, in millihertz, where the toolkit is
    /// asked for it at the moment of a zoom command; `None` where the window is told it instead
    /// (`WindowState::hold`) or the toolkit states none.
    fn refresh_millihertz(&self) -> Option<u32> {
        None
    }

    /// A zoom command is about to be handled: the pictures on the screen are kept where they are,
    /// for [`crate::stand_in::Hold`] to paint for one refresh (A657, ADR 2510).
    ///
    /// Asked before the viewer handles the command, because afterwards the viewer answers the
    /// geometry the zoom gave and the one the pictures were shown at is gone.
    fn hold_the_pictures(&mut self) {
        if let Some(rate) = self.refresh_millihertz() {
            self.state_mut().hold.refresh_is(Some(rate));
        }
        let document = self.state().documents.focused();
        let state = self.state_mut();
        let viewer = &state.viewer;
        let Answer::Frame(frames) = viewer.query(Query::Frame) else {
            return;
        };
        let geometry = |page| match viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some(geometry),
            _ => None,
        };
        state
            .hold
            .zoomed(std::time::Instant::now(), document, &frames, geometry);
    }

    /// Asks for the page area to be drawn again once, at the first look after a held picture's
    /// refresh has passed with its zoomed frame still not there, so that it stands in (ADR 2510).
    fn mind_the_hold(&mut self) {
        // The poll runs every millisecond; the viewer is asked only while a look is owed.
        if self.state().hold.wait(std::time::Instant::now()).is_none() {
            return;
        }
        let document = self.state().documents.focused();
        let state = self.state_mut();
        let viewer = &state.viewer;
        let Answer::Frame(frames) = viewer.query(Query::Frame) else {
            return;
        };
        let geometry = |page| match viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some(geometry),
            _ => None,
        };
        let lapsed = state
            .hold
            .lapsed(std::time::Instant::now(), document, &frames, geometry);
        drop(frames);
        if lapsed {
            self.repaint();
        }
    }

    /// What a draw of `request`'s page declined, handed to the viewer, which says each condition
    /// once (`Command::Declined`), and named in the title (ADR 2290).
    fn declined_in(
        &mut self,
        request: &viewer_core::RenderRequest,
        declined: Vec<viewer_core::Declined>,
        queue: &mut VecDeque<Command>,
    ) {
        if declined.is_empty() {
            return;
        }
        queue.push_back(Command::Declined {
            document: request.document,
            page: request.page,
            declined,
        });
        let state = self.state_mut();
        if state.documents.focused() == request.document {
            if state.showing.declined.insert(request.page) {
                self.retitle();
            }
        } else if let Some(showing) = state.documents.parked_mut(request.document) {
            showing.declined.insert(request.page);
        }
    }

    /// What follows the viewer's being answered for `request`, by its whole frame or by the first
    /// window drawn of it (ADR 1930).
    fn answered(&mut self, request: &viewer_core::RenderRequest, queue: &mut VecDeque<Command>) {
        // The reader has their page, so the document may now be asked what it says about
        // itself — §12.8's signatures above all, whose answer digests the signed part of the
        // file — and its open sequence may run (ADR 1602). Once per opened document, and only
        // for the document in front: both commands are about the focused one, and a page of a
        // tab behind is asked for by its own frame on the screen (`crate::report`, ADRs 1044,
        // 2544).
        if request.document == self.state().documents.focused()
            && self.state_mut().showing.report_due.after_a_frame()
        {
            queue.extend(crate::report::owed());
            self.first_page_seen();
        }
        // Table 147's `/FitWindow` and `/CenterWindow` are about the first displayed page's
        // size, which is known now and not before (ADR 1429).
        if self.state().presenting.owes_placing() {
            self.fit_the_window();
        }
        // §12.4.4.1: the page a transition moves *to* is the one whose list has just
        // arrived, so this is where an armed one can begin. The face is kept whether or not
        // anything is presenting — it is an `Arc` and a target, and no rasterisation — because
        // §12.6.4.15's transition needs a page to move *from* and states no mode (ADR 1216).
        self.face_arrived(request);
    }

    /// Takes the windows the drawing has finished, and answers the viewer for the first of each
    /// request — the host took its list (ADR 1892).
    fn take_the_windows(&mut self, queue: &mut VecDeque<Command>) {
        let windows = self.state_mut().drawing.windows();
        // A window that lands after its request was answered is a scroll's, and nothing else
        // repaints for it: the look that found it does, as a glimpse is repainted for. A window
        // abandoned changes no picture, so it asks for none (ADR 1972).
        let repaint = windows
            .iter()
            .any(|(finished, _)| finished.outcome.is_some());
        for (mut finished, window) in windows {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} window {}x{} at {},{} {} in {:?}, waited {:?}",
                    finished.request.page.saturating_add(1),
                    window.width,
                    window.height,
                    window.x,
                    window.y,
                    if finished.outcome.is_some() {
                        "rasterised"
                    } else {
                        "abandoned"
                    },
                    finished.cost,
                    finished.waited
                ),
            );
            if finished.outcome.is_none() {
                self.state_mut()
                    .oversized
                    .abandoned(&finished.request, window);
                continue;
            }
            let declined = std::mem::take(&mut finished.declined);
            self.declined_in(&finished.request, declined, queue);
            let request = finished.request.clone();
            if let Some((token, rendered)) = self.state_mut().oversized.landed(finished, window) {
                queue.push_back(Command::RenderReady { token, rendered });
                self.answered(&request, queue);
            }
        }
        if repaint {
            self.repaint();
        }
    }

    /// Puts §12.7.6.2's request on a `submit-form` thread of its own, and the answer is looked
    /// for on the toolkit's loop, at `crate::submit::LOOK`, while one is out.
    fn send_form(
        &mut self,
        document: DocumentId,
        submission: pdf_model::submission::Submission,
        warned: Option<crate::Warning>,
    ) {
        self.say(&crate::policy::submission_note(&submission, None));
        let first = !self.state().looking();
        if let Err(sentence) = self
            .state_mut()
            .submitter
            .send(document, submission, warned, None)
        {
            self.say(&sentence);
            self.dispatch(Command::Unanswered { document });
            return;
        }
        if first {
            self.look_for_answers();
        }
    }

    /// Puts a policy's GET on a `fetch-policy` thread of its own, looked for as a submission's
    /// answer is.
    fn start_policy_fetch(
        &mut self,
        document: DocumentId,
        policy: crate::PublishedPolicy,
        warned: Option<crate::Warning>,
    ) {
        self.say(&crate::policy::policy_fetch_note(&policy));
        let first = !self.state().looking();
        if let Err(sentence) = self
            .state_mut()
            .submitter
            .fetch_policy(document, policy, warned, None)
        {
            self.say(&sentence);
            return;
        }
        if first {
            self.look_for_answers();
        }
    }

    /// Table 29's two display entries, and §12.2's chrome flags with them.
    ///
    /// `/PageLayout` is the *viewer's* to apply — it read the catalog when the document opened —
    /// and what the window needs from it is the value `l` cycles from, so that the first press
    /// moves off what the document asked for rather than back onto it. `/PageMode` is "how the
    /// document shall be displayed when opened", which is a panel for three of its six names,
    /// nothing for `UseNone`, and since ADR 0470 a full-screen window for `FullScreen`.
    ///
    /// `in_front` is false for a document opened behind the one showing. Its layout is its own tab's
    /// and is taken, but its `/PageMode` is "how the document shall be displayed when opened" and it
    /// is not displayed: the window's full screen, presentation and panel stay the front
    /// document's, so a presentation running when a second document arrives keeps its full screen
    /// (ADR 1303).
    fn obey_the_catalog(&mut self, queue: &mut VecDeque<Command>, in_front: bool) {
        let Answer::Opening(opening) = self.state().viewer.query(Query::Opening) else {
            return;
        };
        self.state_mut().showing.layout = opening.layout;
        // The person's own arrangement is not one a document asked for.
        if opening.layout != self.state().look.layout.unwrap_or_default() {
            self.say(&format!(
                "this document asks for the page layout {}",
                crate::layout_name(opening.layout)
            ));
        }
        if !in_front {
            return;
        }
        if let Answer::Preferences(preferences) = self.state().viewer.query(Query::Preferences) {
            self.state_mut().presenting = crate::Presenting::opening(opening, &preferences);
            // Table 29's `FullScreen` is the document's request and the level is the reader's
            // (`doc/questions/A1157`, ADR 3991). A sentence is told after the state is set, so that
            // in full screen it brings the status line back (ADR 3981).
            let mut entering = None;
            if self.state().presenting.full_screen() {
                entering = Some(crate::policy::entering_full_screen(
                    self.state().restrictions.full_screen(),
                    || {
                        self.state()
                            .viewer
                            .holds_a_signature(self.state().documents.focused())
                    },
                ));
                if !matches!(entering, Some(crate::policy::Entering::Enter(_))) {
                    self.state_mut().presenting.hold();
                }
            }
            let presenting = self.state().presenting;
            self.state_mut().showing.parked_presentation = Some(presenting);
            // Trap 5: a document asking for something and getting silence. Table 147's three
            // flags name widgets the window hides on request, and the menu bar's flag reaches the
            // command menus and not the one holding this reader's own restriction levels, which
            // it keeps on purpose (`crate::restriction::NOT_THE_DOCUMENTS_TO_HIDE`, ADR 6189).
            if preferences.hide_menubar {
                self.say(crate::restriction::NOT_THE_DOCUMENTS_TO_HIDE);
            }
            if preferences.center_window {
                self.asked_to_centre();
            }
            // §12.2's `/DisplayDocTitle`: the title bar shows the document's own title, by the rule
            // the other two windows take too. The metadata stream is read only for a document
            // that asks, so a document that does not costs its opening nothing here.
            let titled = if preferences.display_doc_title {
                match self.state().viewer.query(Query::Properties) {
                    Answer::Properties {
                        information,
                        metadata,
                    } => crate::documents::document_title(&information, metadata.as_ref()),
                    _ => None,
                }
            } else {
                None
            };
            self.state_mut().showing.titled = titled;
            self.retitle();
            match entering {
                None | Some(crate::policy::Entering::Enter(None)) => {}
                Some(
                    crate::policy::Entering::Enter(Some(said))
                    | crate::policy::Entering::Stay(said),
                ) => self.tell(&said),
                Some(crate::policy::Entering::Ask(question)) => {
                    let asker = self.state().asker(self.state().documents.focused());
                    self.ask(Asked::FullScreen { asker }, &question);
                }
            }
        }
        // Queued rather than dispatched: this runs inside `react`, and `dispatch` would start a
        // second pump under the first. `queue` is what that parameter is for.
        if self.state().presenting.full_screen() {
            self.start_the_clock();
            let mode = self.state().presenting.mode();
            queue.push_back(Command::Present(mode));
        }
        self.show_the_page_mode(opening.mode);
    }

    /// One look at a document still opening: joins it where it is ready, and otherwise moves the
    /// bar. Answers whether to look again.
    fn mind_the_opening(&mut self) -> bool {
        if !self
            .state()
            .anticipated
            .as_ref()
            .is_some_and(crate::Loading::ended)
        {
            self.show_the_opening();
            self.show_the_read();
            return self.state().anticipated.is_some();
        }
        // A bar that never went up is not taken down with a sentence: a page read between
        // `GLIMPSE_AFTER` and `WARN` was shown as it was read and said nothing (ADR 1811).
        if self.take_down_the_bar() {
            self.say(crate::loading::READ);
        }
        if let Some(resize) = self.state_mut().awaiting.take() {
            self.take_the_opening(resize);
        }
        false
    }

    /// §7.6.4.1: opens the document, with a password where one has been supplied.
    fn open_document(&mut self, password: Option<viewer_core::Secret>) {
        if let Some(password) = &password {
            self.state_mut().kept.keep(DOCUMENT, password);
        }
        let state = self.state();
        let commands = opening_commands(
            state.restrictions.window(),
            state.widget_appearances,
            state.separations,
            state.showing.bytes.clone(),
            password,
            state.showing.fragment.clone(),
        );
        self.drain(commands);
    }

    /// The viewport took a size, in device pixels — the first joins the open — under what
    /// `sizing` says this toolkit does (ADRs 1539, 1811, 1855, 2172). Answers what is left for the
    /// toolkit to do.
    fn sized(&mut self, width: u32, height: u32, scale: f32, sizing: Sizing) -> Joining {
        launch::sized(self, width, height, scale, sizing)
    }

    /// How tall the row is that a document with something to say has above its page one, in device pixels:
    /// none where the window presents full screen, which shows no line.
    fn line_to_come(&self) -> u32 {
        if self.state().presenting.full_screen() {
            0
        } else {
            self.bar_above_the_page().saturating_add(self.message_row())
        }
    }

    /// `resize` less the row of the line above the page, where the document that has opened will have
    /// something to say: page one is drawn beneath the line from the beginning, and the line comes to a
    /// place kept for it (ADR 11213).
    fn less_a_line(&mut self, resize: Command) -> Command {
        let document = self.state().documents.focused();
        let row = self.line_to_come();
        match resize {
            Command::Resize {
                width,
                height,
                scale,
            } if row > 0
                && self.state().room.row() == 0
                && self.state().viewer.may_have_something_to_say(document) =>
            {
                if let Some(change) = self.state_mut().room.settle(row) {
                    self.change_the_room(change, false);
                }
                Command::Resize {
                    width,
                    height: height.saturating_sub(row).max(1),
                    scale,
                }
            }
            resize => resize,
        }
    }

    /// Takes in the document the opening thread opened, and tells it its viewport.
    fn take_the_opening(&mut self, resize: Command) {
        // Page one as it was drawn while it was read goes to the drawing, whose first frame of it
        // is finished from that drawing rather than drawn (ADR 1855).
        if let Some(ahead) = self.state_mut().ahead.take() {
            self.state_mut().drawing.draw_ahead(ahead);
        }
        let joined = self
            .state_mut()
            .anticipated
            .take()
            .map(crate::Loading::join);
        let Some(Ok((viewer, opened))) = joined else {
            if joined.is_some() {
                crate::say!("the thread opening the document panicked; opening it here instead");
            }
            self.dispatch(resize);
            self.open_document(None);
            self.move_as_asked_before();
            self.say_what_the_opening_refused();
            return;
        };
        self.state_mut().viewer = viewer;
        let resize = self.less_a_line(resize);
        self.state().trace.say(
            Topic::Launch,
            format_args!("document joined, {} event(s)", opened.len()),
        );
        // Asked before the open's events are answered, so that the panels built from them do not
        // read the outline on this thread first (ADR 1553).
        self.prepare();
        // The opening thread's viewer never heard a setting the reader chose from the menu while
        // it read, and the one it replaces did: sent again before the first frame is asked for, so
        // that frame is drawn under it (A738, ADR 4141).
        let substitute: Vec<Event> = if self.state().null_font_substitute {
            let state = self.state_mut();
            state.viewer.handle(Command::NullFontSubstitute(true))
        } else {
            Vec::new()
        };
        // And the preferences dialogue's two, for the same reason (ADR 4191).
        let preferred: Vec<Event> = {
            let state = self.state_mut();
            let again = state.preferences.again();
            again
                .into_iter()
                .flat_map(|command| state.viewer.handle(command))
                .collect()
        };
        let resized: Vec<Event> = self.state_mut().viewer.handle(resize);
        let mut queue = VecDeque::new();
        for event in opened
            .into_iter()
            .chain(substitute)
            .chain(preferred)
            .chain(resized)
        {
            self.react(event, &mut queue);
        }
        self.drain(queue);
        // The opening thread read page one for its first look. No command need follow a launch, nor a
        // caller of the C interface say that it rests, so the page itself is handed out here.
        if self.state().viewer.shows_a_first_look() && self.state().turning.is_none() {
            self.hand_out_the_page_itself();
        }
        self.move_as_asked_before();
        self.say_what_the_opening_refused();
    }

    /// Carries out what a person asked of the view while the document was still being opened.
    fn move_as_asked_before(&mut self) {
        for command in self.state_mut().before_the_document.take() {
            self.dispatch(command);
        }
    }

    /// What the opening thread's named directories refused, where [`launch::Refusals::Held`] kept
    /// it: said once the thread is joined, when everything it refused has been sent.
    ///
    /// **After the document's own sentences**, so that a window with one status line ends its open
    /// on the refusal rather than on a sentence about the page layout: a reader who started the
    /// window from a desktop launcher has no terminal to read it on (review 2392-Q09, trap 5).
    ///
    /// And what the person's file of settings held that was not understood, for the same reader.
    fn say_what_the_opening_refused(&mut self) {
        for owed in self.state_mut().keeper.owed() {
            self.say(&owed);
        }
        let Some(refused) = self.state_mut().refused.take() else {
            return;
        };
        for refusal in refused.try_iter() {
            self.say(&refusal);
        }
    }

    /// §7.6.4.1: a person typed a password, or dismissed the prompt with nothing in it.
    ///
    /// Exhaustive over `Supplied` on purpose, which is what holds three hosts level.
    fn password_supplied(&mut self, document: DocumentId, password: viewer_core::Secret) {
        match crate::password::supplied(password) {
            // The document the prompt was about, from its own bytes: one on its way to a tab —
            // a file named, an embedded file §O.2.1's `ef` opened, a file §12.6.4.3 reached —
            // or the first, which is the only other document a prompt is put about (ADR 1332).
            crate::Supplied::Open(secret) if self.state().arrivals.is(document) => {
                self.open_arriving(secret);
            }
            crate::Supplied::Open(secret) if document == DOCUMENT => {
                self.open_document(Some(secret));
            }
            crate::Supplied::Open(_) => {
                self.say(&crate::documents::not_asked(document));
            }
            crate::Supplied::Cancelled => {
                self.say(crate::password::CANCELLED);
                self.cancelled(document);
            }
        }
    }

    /// Puts page one up as it stands while it is read, where a newer look at it has been drawn
    /// since the last (ADRs 1855, 1867), for the window to show until the page has a frame of its
    /// own. Nothing is answered to the core, which has no document yet; the frame that answers is
    /// the first.
    fn show_the_read(&mut self) {
        let Some(look) = self.state().ahead.as_ref().and_then(crate::Ahead::look) else {
            return;
        };
        if self
            .state()
            .read_look
            .as_ref()
            .is_some_and(|shown| shown.serial == look.serial)
        {
            return;
        }
        let commands = look.commands;
        let first = self.state().read_look.is_none();
        self.state_mut().read_look = Some(look);
        self.repaint();
        self.state().trace.say(
            Topic::Frames,
            format_args!("page 1 shown as it is read, {commands} commands drawn"),
        );
        if first {
            self.state().trace.say(
                Topic::Launch,
                format_args!(
                    "page shown as it is read at {:?}",
                    self.state().trace.since_start()
                ),
            );
        }
    }

    /// One page's refusals, where the window says things, with the page named.
    ///
    /// **The page is named because under a column it has to be**: `Event::Reported` has always
    /// carried which page it is about, and a host that dropped it was attributing one page's
    /// refusals to whichever page a person happened to be looking at. `None` is what the
    /// *document* says about itself before any page is drawn, and belongs to no page.
    fn reported(&mut self, page: Option<usize>, said: &[String]) {
        let notes = said.join("; ");
        match page {
            Some(page) => self.note(&format!("page {}: {notes}", page.saturating_add(1))),
            None => self.note(&notes),
        }
        // The one of these sentences a person waits by stands in the status line until it is over.
        if self.message_row() > 0 {
            let checked = std::mem::take(&mut self.state_mut().checking);
            let checking = crate::status::still_checking(checked, page, said);
            self.state_mut().checking = checking;
            if checking && !checked {
                self.tell(viewer_core::SIGNATURES_BEING_CHECKED);
            } else if checked && !checking {
                self.tell("The signatures were checked.");
            }
        }
        let state = self.state();
        let document = state.documents.focused();
        let name = state.documents.label_of(document);
        let Some(page) = page else {
            crate::message_line::told::keep(&state.viewer, document, &name, said);
            self.state_mut().messages.told(document, &name, said);
            self.say_what_stands();
            return;
        };
        if let Some(saying) = crate::message_line::told::of_a_page(&name, page, said) {
            self.raise(Some(document), saying);
        }
    }

    /// §7.5.6's update of a document that has no file of its own, written beside the one it came
    /// from.
    ///
    /// Rule 2 in one method: the core produced the bytes and the host owns the filesystem, and
    /// [`crate::saving::saved`] is the one writer every window uses (ADR 4031).
    ///
    /// Beside `document`'s own file, which need not be the one in front, and the core is told once
    /// the bytes are on disk — the one thing that takes the unsaved mark off (ADR 8415).
    ///
    /// Nothing is written that does not begin with the document: over a worker the bytes are another
    /// process's word ([`crate::saving::extends`], ADR 4039).
    fn write_saved(&mut self, (document, save): (DocumentId, SaveNumber), bytes: &[u8]) {
        let mut is_the_document = false;
        let extends = self
            .state()
            .viewer
            .file_of(document)
            .ok_or_else(|| crate::asker::ASKER_GONE.to_owned())
            .and_then(|original| crate::saving::extends(&original, bytes));
        if let Err(refusal) = extends {
            self.written((document, save), Err(refusal));
            return;
        }
        let said = self
            .path_of(document)
            .ok_or_else(|| {
                "the document saved is no longer open, so nothing was written".to_owned()
            })
            .and_then(|path| match self.copy_place(document) {
                Some(copy) if copy.copying.is_some() => {
                    clean_copies::make(self, copy, Ok(bytes.into()));
                    Ok(None)
                }
                Some(copy) => crate::saving::copied(&copy.place, bytes).map(Some),
                None => {
                    is_the_document = true;
                    crate::saving::saved(&path, bytes).map(Some)
                }
            });
        if is_the_document && said.is_ok() {
            changes_since::ask_of_the_saved(self, document, || Ok(bytes.into()));
        }
        if let Some(said) = said.transpose() {
            self.written((document, save), said);
        }
    }

    /// A document on disk saved: its file is copied from the handle the viewer reads it by, and the
    /// update written after it (ADR 10158), into the file itself, beside it or as a copy
    /// ([`crate::saving::save_update`], ADR 11289).
    fn write_appended(
        &mut self,
        (document, save): (DocumentId, SaveNumber),
        update: &viewer_core::Appended,
    ) {
        match self.path_of(document) {
            Some(path) => saves::written(self, (document, save), &path, update),
            None => self.written(
                (document, save),
                Err("the document saved is no longer open, so nothing was written".to_owned()),
            ),
        }
    }

    /// The whole copy the reader asked for, written beside `document` by
    /// [`crate::saving::fresh_copy`] (ADR 4219), and the core told once it is on disk (ADR 8415).
    fn write_fresh_copy(&mut self, (document, save): (DocumentId, SaveNumber), bytes: &[u8]) {
        let said = self
            .path_of(document)
            .ok_or_else(|| {
                "the document copied is no longer open, so nothing was written".to_owned()
            })
            .and_then(|path| match self.copy_place(document) {
                Some(copy) if copy.copying.is_some() => {
                    clean_copies::make(self, copy, Ok(bytes.into()));
                    Ok(None)
                }
                Some(copy) => crate::saving::copied(&copy.place, bytes).map(Some),
                None => crate::saving::fresh_copy(&path, bytes).map(Some),
            });
        if let Some(said) = said.transpose() {
            self.written((document, save), said);
        }
    }

    /// The place chosen for the save of `document` that is being written, once.
    fn copy_place(&mut self, document: DocumentId) -> Option<crate::clean::CopyTo> {
        self.state_mut()
            .copy_to
            .take_if(|copy| copy.document == document)
    }

    /// The document in front saved as another file, at `place`, which the person chose: the bytes a
    /// save writes, and asked and refused as one is (ADR 10842 point 2). The document in front
    /// stays the one that was opened.
    ///
    /// Not over an open document: it is being read from, and a person who names it wants *Save*.
    fn save_a_copy(&mut self, place: PathBuf) {
        self.save_as(place, None);
    }

    /// The document in front written at `place` as `copying` says: the bytes a save writes go to the
    /// worker that makes the copy of them (ADRs 11330, 11375). The document stays unsaved.
    fn save_a_made_copy(&mut self, place: PathBuf, copying: crate::clean::Copying) {
        self.save_as(place, Some(copying));
    }

    /// The dialogue of *Save a Copy with a Password…* for the document in front, or where `without`
    /// that of *Save a Copy without a Password…*; `None` where the document is not to be changed and
    /// this reader's level is to obey that, which the window has then said (ADR 11373).
    fn locked_copy_of_the_front(&mut self, without: bool) -> Option<ListOf> {
        let told = clean_copies::told_or_said(self)?;
        Some(if without {
            ListOf::UnlockedCopy(told)
        } else {
            ListOf::LockedCopy(told)
        })
    }

    /// The dialogue of *Save a Copy for Certain People…* for the document in front, at its first step;
    /// `None` as for [`Self::locked_copy_of_the_front`]. Whoever is kept on this machine is read now
    /// (ADR 11548).
    fn copy_for_people_of_the_front(&mut self) -> Option<ListOf> {
        let told = clean_copies::told_or_said(self)?;
        let state = self.state();
        let folder = crate::for_people::folder(&state.files, state.look.remember);
        let choosing = crate::for_people::Choosing::of(told, &state.viewer, folder);
        Some(ListOf::ForPeople(Box::new(choosing)))
    }

    /// The dialogue of *Save a Clean Copy…* for the document in front.
    fn clean_copy_of_the_front(&self) -> ListOf {
        ListOf::CleanCopy(clean_copies::choosing(self.state()))
    }

    /// [`Self::save_a_copy`], or where `copying` says so [`Self::save_a_made_copy`].
    fn save_as(&mut self, place: PathBuf, copying: Option<crate::clean::Copying>) {
        let state = self.state_mut();
        let front = state.documents.focused();
        let open = crate::saving::is_the_file(&state.showing.path, &place)
            || state
                .documents
                .every_parked_mut()
                .any(|parked| crate::saving::is_the_file(&parked.path, &place));
        if open {
            self.say(&format!(
                "{} is open here, so the copy needs another name; nothing was written",
                crate::place::shown(&place)
            ));
            return;
        }
        if copying
            .as_ref()
            .is_some_and(crate::clean::Copying::is_made_first)
        {
            smaller::save(self, &place);
            return;
        }
        // Nothing is made anew for a document as it once was: its bytes are the file (ADR 11506).
        if copying.is_none()
            && let Some(bytes) = self.state().viewer.as_it_was(front)
        {
            let said = crate::saving::copied_whole(&place, &bytes);
            self.raise(
                Some(front),
                crate::message_line::about::written(said.as_deref().map_err(String::as_str)),
            );
            self.say(&said.unwrap_or_else(|refusal| refusal));
            return;
        }
        self.state_mut().copy_to = Some(crate::clean::CopyTo {
            document: front,
            place,
            copying,
        });
        self.dispatch(Command::Save);
    }

    /// What a write said, and [`Command::Written`] where it is on disk; a refusal leaves the
    /// document's unsaved mark on (review 2470's V01, ADR 8415).
    fn written(
        &mut self,
        (document, save): (DocumentId, SaveNumber),
        said: Result<String, String>,
    ) {
        if said.is_ok() {
            self.dispatch(Command::Written { document, save });
            saves::say_what_is_still_there(self, document);
        }
        self.raise(
            Some(document),
            crate::message_line::about::written(said.as_deref().map_err(String::as_str)),
        );
        self.say(&said.unwrap_or_else(|refusal| refusal));
    }

    /// The file `document` was opened from, in front or parked.
    fn path_of(&mut self, document: DocumentId) -> Option<PathBuf> {
        let state = self.state_mut();
        if state.documents.focused() == document {
            return Some(state.showing.path.clone());
        }
        state
            .documents
            .parked_mut(document)
            .map(|showing| showing.path.clone())
    }

    /// The directory `document`'s own file is in, which a file it names is resolved against and one
    /// taken out of it is written to — the asking document's, whichever is in front (§7.11.2's
    /// relative file specifications).
    fn directory_of(&mut self, document: DocumentId) -> Option<PathBuf> {
        let state = self.state_mut();
        if state.documents.focused() == document {
            return state.showing.directory.clone();
        }
        state
            .documents
            .parked_mut(document)
            .and_then(|showing| showing.directory.clone())
    }

    /// The list a script or the reader's level held, displayed: on the page of the document it is a
    /// field of, which comes to the front where another took it while the question waited (ADRs
    /// 2791, 9789).
    fn list_opens(&mut self, document: DocumentId, field: &pdf_model::view::QualifiedName) {
        let mut queue = VecDeque::new();
        requests::bring_forward(self, document, &mut queue);
        if !queue.is_empty() {
            self.drain(queue);
        }
        self.open_list(field);
    }

    /// §7.11.4's file, written beside the `document` it came out of by
    /// [`crate::saving::extracted`], the one writer every window uses: a new file under a cleaned
    /// name, never over anything and never over the document (ADRs 4031, 9789).
    fn write_extracted(
        &mut self,
        document: DocumentId,
        asked: viewer_core::Extraction,
        name: &str,
        bytes: &[u8],
    ) {
        let (directory, path) = (self.directory_of(document), self.path_of(document));
        let said =
            crate::saving::extracted(asked, directory.as_deref(), path.as_deref(), name, bytes);
        self.say(&said.unwrap_or_else(|refusal| refusal));
    }

    /// ADR 0668's second half: takes the drawing thread back from a page the arrangement has
    /// stopped showing.
    ///
    /// The *rule* is [`crate::Drawing`]'s and the same in both native windows; what this supplies
    /// is the one fact that type cannot ask for itself, because it holds no viewer: a page Table
    /// 29's arrangement does not show has no place on the screen, so `Query::PageGeometry`
    /// answers `Answer::None` for it.
    fn take_the_thread_back(&mut self) {
        let Some(page) = self.state().drawing.inside() else {
            return;
        };
        // A draw for a tab behind this one is still wanted, and the geometry below is the front's.
        if self
            .state()
            .drawing
            .inside_document()
            .is_some_and(|document| document != self.state().documents.focused())
        {
            return;
        }
        // A viewer that has not said where the page is has not said that it is nowhere.
        let shown = matches!(
            self.state().viewer.ask(Query::PageGeometry(page)),
            Ok(Answer::Geometry(_)) | Err(NotYet)
        );
        if self.state_mut().drawing.superseded(shown) {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} left the arrangement while it was being drawn, so the draw was \
                     abandoned",
                    page.saturating_add(1)
                ),
            );
        }
    }

    /// Asks the drawing for the part of each page zoomed past its window that the viewport shows
    /// and nothing drawn holds — after a zoom to such a page, and after a scroll out of the window
    /// drawn of it (ADRs 1892, 1930).
    fn ask_for_windows(&mut self) {
        let state = self.state_mut();
        let viewer = &state.viewer;
        let due = state.oversized.due(
            state.documents.focused(),
            |page| match viewer.query(Query::PageGeometry(page)) {
                Answer::Geometry(geometry) => Some(geometry),
                _ => None,
            },
            state.viewport,
        );
        for (request, window) in due {
            state.trace.say(
                Topic::Frames,
                format_args!(
                    "page {} asked as the window shows it, {}x{} at {},{} of {}x{}",
                    request.page.saturating_add(1),
                    window.width,
                    window.height,
                    window.x,
                    window.y,
                    request.target.width,
                    request.target.height
                ),
            );
            state.drawing.ask_window(request, window);
        }
    }

    /// Tells the person about a draw that has outlasted [`crate::drawing::WARN`], and takes the
    /// sentence back when it ends.
    ///
    /// **The *warn* half of the owner's "warn the user and allow the user to abort, however don't
    /// block"**, on the poll the window already runs while something is being drawn — so nothing
    /// new wakes for it and a window at rest asks nothing. The decision, the duration and the
    /// wording are all this crate's; what is a toolkit's is the status line.
    ///
    /// It says something only when the answer *changes*, which is not tidiness: the poll runs
    /// every millisecond, and a status line rewritten a thousand times a second is one nobody can
    /// read.
    fn mind_a_long_draw(&mut self) {
        let overlong = self.state().drawing.overlong();
        if overlong == self.state().warned {
            return;
        }
        let was = self.state_mut().warned.take();
        self.state_mut().warned = overlong;
        let document = self.state().documents.focused();
        let slow = crate::message_line::Subject::SlowPage;
        self.state_mut().messages.withdraw(Some(document), slow);
        if let Some(page) = overlong {
            self.raise(Some(document), crate::message_line::about::slow(Some(page)));
        }
        match (was, overlong) {
            (_, Some(page)) => self.say(&crate::still_drawing(Some(page))),
            // A page that finished on its own: the sentence offered a key it no longer has a job
            // for, so it is withdrawn rather than left standing.
            (Some(page), None) => self.say(&crate::drew_after_all(Some(page))),
            (None, None) => {}
        }
    }

    /// The same of a document that a worker reads, which nothing polls: a window looks while a worker is
    /// waited for, and this says whether to look again.
    fn mind_a_long_read(&mut self) -> bool {
        hearing::mind_a_long_read(self)
    }

    /// Whether this window has offered the key that stops a draw — [`crate::Waiting`].
    ///
    /// Read off the state's `warned` rather than asked of the drawing again, and the difference
    /// is the point: what decides Escape's meaning is whether the window has *said* something, not
    /// whether a clock has passed. A key that changed meaning a millisecond before the sentence
    /// appeared would be the guess the sentence exists to remove.
    fn waiting(&self) -> crate::Waiting {
        if self.state().warned.is_some() || self.state().has_warned_of_a_read() {
            crate::Waiting::Warned
        } else {
            crate::Waiting::Nothing
        }
    }

    /// Stops the draw the sentence above offered to stop — [`crate::WindowAct::AbortDrawing`].
    ///
    /// Nothing is reported to the viewer for it (trap 20), so the page keeps whatever it was
    /// showing and is drawn again the next time the view changes, which is what the sentence says.
    fn stop_the_long_draw(&mut self) {
        let stopped = self.state_mut().drawing.abandon();
        self.state_mut().warned = None;
        let document = self.state().documents.focused();
        let slow = crate::message_line::Subject::SlowPage;
        self.state_mut().messages.withdraw(Some(document), slow);
        if let Some(page) = stopped {
            self.say(&crate::stopped_drawing(Some(page)));
        } else {
            self.state_mut().stop_the_long_read();
        }
    }

    /// The part of `request`'s page the viewport shows, where that is less than the page: what
    /// the lane beside the drawing thread may draw ahead of the page (ADR 2322).
    fn shown_of(&self, request: &viewer_core::RenderRequest) -> Option<crate::oversize::Window> {
        if request.document != self.state().documents.focused() {
            return None;
        }
        let Answer::Geometry(geometry) =
            self.state().viewer.query(Query::PageGeometry(request.page))
        else {
            return None;
        };
        crate::oversize::shown(request.target, geometry, self.state().viewport).filter(|window| {
            (window.width, window.height) != (request.target.width, request.target.height)
        })
    }

    /// The rows of a request's target this window shows, for the drawing to draw first — `None`
    /// for a page of a document behind the one in front, which the arrangement does not place
    /// (ADR 1868).
    fn seen_of(&self, request: &viewer_core::RenderRequest) -> Option<std::ops::Range<u32>> {
        if request.document != self.state().documents.focused() {
            return None;
        }
        match self.state().viewer.query(Query::PageGeometry(request.page)) {
            Answer::Geometry(geometry) => {
                crate::drawing::seen(request.target, geometry, self.state().viewport.1)
            }
            _ => None,
        }
    }

    /// One command through the viewer — a page turn through [`Self::turn`] — answering what it
    /// raised, or `None` for a command that waits behind a turn's read and is handed on by
    /// [`Self::take_the_turn`].
    ///
    /// **A second turn waits for the first turn's read, and so does every command after it**, in
    /// the order they came (ADR 2344), but for an edit, which passes a view that waits (ADR 10181);
    /// [`crate::loading::waits`] is the rule, once for this window and `quorra`'s. A command that
    /// comes while the read is out and no turn waits is handled at once — a frame answered, a
    /// scroll, a zoom — and the core leaves the pages being read, and any the view uncovers, unread
    /// for it (ADR 10139). **A tick waits as a turn does**, because §12.4.4.1's `/Dur` turns the page
    /// inside one and its read is handed out as a turn's is (ADR 2360).
    fn through_the_viewer(&mut self, command: Command) -> Option<Vec<Event>> {
        let opening = self.state().anticipated.is_some();
        let command = self
            .state_mut()
            .before_the_document
            .keep(command, opening)?;
        crate::Preparing::forget_if_superseded(&mut self.state_mut().preparing, &command);
        let out = self.state().turning.is_some();
        if out
            && crate::loading::waits(
                &command,
                &self.state().viewer,
                &self.state().behind_the_turn,
            )
        {
            self.state().trace.say(
                Topic::Events,
                format_args!(
                    "{} waits for page {}'s read",
                    crate::trace::described(&command, 60),
                    self.state()
                        .turning
                        .as_ref()
                        .map_or(0, |turning| turning.page().saturating_add(1))
                ),
            );
            let state = self.state_mut();
            let front = state.documents.focused();
            let waiting = Behind::new(command, &state.viewer, front);
            state.behind_the_turn.push_back(waiting);
            return None;
        }
        if matches!(command, Command::Zoom { .. }) {
            self.hold_the_pictures();
        }
        if let Command::Keys(keys) = &command {
            self.state_mut().ctrl = keys.modifier;
        }
        if crate::loading::may_turn(&command) {
            self.follow_the_face();
        }
        // A read ahead that has ended is taken in first, so that a command that comes to its page
        // finds it read (ADR 10247).
        self.land_the_read_ahead();
        // While a read is out no second one is handed out, so what comes past the test above is
        // handled whole and what it uncovers waits for `Self::take_the_turn`.
        let note = self.state_mut().turn_note.owed(&command);
        let recorded = unsaved_changes::goes(self.state_mut(), &command);
        self.state_mut().types(&command);
        let again = self.state().showing.keeping.is_putting_back();
        let mut events = if !out && !again && crate::loading::may_turn(&command) {
            self.turn(command)
        } else {
            self.state_mut().viewer.handle(command)
        };
        unsaved_changes::came(self, recorded, &mut events);
        crate::blackout::in_a_window::attend(self.state_mut());
        self.prepare_what_waits();
        if let Some(note) = note {
            if self.message_row() > 0 {
                let document = self.state().documents.focused();
                self.raise(
                    Some(document),
                    crate::message_line::about::only_the_view_is_turned(note),
                );
            } else {
                self.say(note);
            }
        }
        Some(events)
    }

    /// A page turn, with the page it brings on read on a thread of its own and drawn while it is
    /// read (ADRs 1871, 1886, 2344).
    ///
    /// `quorra`'s `App::turn`, in this window, with the read off the toolkit's thread: the turn is
    /// handled with the read left to this window ([`Seat::handle_unread`]) and the read handed
    /// out ([`Seat::read_out`]) to a thread [`crate::Ahead::read_out`] spawns, the page drawn
    /// beside it; the handler returns at once, so the window paints the page's retained picture
    /// while it is read, and [`Self::take_the_turn`] takes the read in when it ends, after which
    /// the frame is finished by [`WindowState::drawing`] from that drawing where the request is
    /// for that list at that target. Nothing is drawn ahead until the read has run
    /// `GLIMPSE_AFTER`. Every unread page the turn brings on is in the one read, Table 29's
    /// two-page spreads included (ADR 2360). Where the core hands out no read — a page holding
    /// §12.5.3's replacement — the page is read here as before, beside the same drawing (trap
    /// 154's arrangement), and before the first allocation there is no target to draw into, and
    /// the turn is handled whole. A tick, a link followed or another command that only may turn is
    /// a turn where it turned the page — §12.4.4.1's `/Dur`, §12.3.2's destination — and is
    /// otherwise ended at once, as [`Seat::handle`] would have (ADR 8342). A scroll, zoom or
    /// resize that uncovers an unread page hands that page's read out as a turn does, and is
    /// otherwise ended at once too (ADR 8365).
    fn turn(&mut self, command: Command) -> Vec<Event> {
        let Some(window) = self.state().extent else {
            return self.state_mut().viewer.handle(command);
        };
        let uncovering = crate::loading::uncovers(&command);
        let certain = crate::loading::turns_whatever_it_meets(&command);
        let mut events: Vec<Event> = self.state_mut().viewer.handle_unread(command);
        let turned = certain || crate::loading::turned(&events);
        // A page uncovered while this command waited behind a read is handed out here too, whatever
        // the command did (ADR 10155).
        if !turned && !uncovering && !self.state().viewer.awaits_a_read() {
            events.extend(self.state_mut().viewer.read_the_rest());
            return events;
        }
        let (viewport, scale) = (window.viewport(), window.scale);
        // The page this came to may be the one being read ahead: its read goes on, as the read the
        // screen waits for (ADR 10247).
        let state = self.state_mut();
        if state.reading_ahead.is_some()
            && let Some(arrived) = state.viewer.read_ahead_arrived(viewport, scale)
            && let Some(reading) = state.reading_ahead.take()
        {
            state.trace.say(
                Topic::Frames,
                format_args!(
                    "page {} reached {:?} into its read ahead",
                    arrived.page.saturating_add(1),
                    reading.since()
                ),
            );
            let ahead = crate::Ahead::page_sized();
            ahead.window_is(window);
            state.turning = Some(ahead.take_over(reading, arrived, || ()));
            return events;
        }
        let read_out = state.viewer.read_out(viewport, scale);
        if read_out.is_none() && !turned {
            events.extend(self.state_mut().viewer.read_the_rest());
            return events;
        }
        let ahead = crate::Ahead::page_sized();
        ahead.window_is(window);
        if let Some(read_out) = read_out {
            self.state().trace.say(
                Topic::Frames,
                format_args!(
                    "page {} read off the toolkit thread",
                    read_out.page().saturating_add(1)
                ),
            );
            // The toolkit windows look for the read's end on their drawing poll, which runs at
            // `drawing::POLL` while it is out, so nothing needs waking.
            self.state_mut().turning = Some(ahead.read_out(read_out, || ()));
            return events;
        }
        events.extend(ahead.anticipate(&mut self.state_mut().viewer));
        events.extend(self.state_mut().viewer.read_the_rest());
        self.state_mut().drawing.draw_ahead(ahead);
        events
    }

    /// Reads the page the reader comes to next on a thread of its own, the way `quorra`'s loop does
    /// (`doc/questions/A1203` and `A2806`, ADRs 4227, 4243 and 10246).
    ///
    /// **Called by the toolkit once its pump has run dry and the window is repainted** — GTK's
    /// `pump` and Qt's `drain` after their refresh, and the C ABI's caller through
    /// `quorra_window_idle` from its own idle notice — so the frames in front are up before the
    /// read starts, and each tick of a scroll asks. The core hands a read out only once every page on
    /// the screen has been presented, and one it cancelled or kept lets the next start at once
    /// ([`Seat::read_ahead`]). Nothing is started while a turn's read is out, while a search is
    /// still reading pages, or while a command waits behind a turn.
    fn read_ahead_at_rest(&mut self) {
        let state = self.state();
        if state.reading_ahead.is_some()
            || state.turning.is_some()
            || !state.behind_the_turn.is_empty()
            || state.showing.search.runs()
        {
            return;
        }
        let Some(ahead) = self.state_mut().viewer.read_ahead() else {
            return;
        };
        let page = ahead.page();
        let state = self.state_mut();
        // The toolkit windows look for the read's end on their drawing poll, which runs at
        // `READ_AHEAD_POLL` while it is out, so nothing needs waking.
        match crate::loading::ReadingAhead::spawn(ahead, || ()) {
            Ok(reading) => {
                state.reading_ahead = Some(reading);
                state.trace.say(
                    Topic::Frames,
                    format_args!("page {} read ahead", page.saturating_add(1)),
                );
            }
            Err(error) => state.trace.say(
                Topic::Frames,
                format_args!("no thread to read the next page ahead on: {error}"),
            ),
        }
    }

    /// Hands out the read of a page that stands at its first look ([`Seat::shows_a_first_look`]).
    fn hand_out_the_page_itself(&mut self) {
        let window = self.state().extent;
        let (events, next) = crate::loading::read_again(&mut self.state_mut().viewer, window);
        self.hand_on(next);
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        if !queue.is_empty() {
            self.drain(queue);
        }
    }

    /// Takes in a read ahead once it has ended, on the look the drawing already gets, and starts
    /// the next where there is one ([`Self::read_ahead_at_rest`]).
    fn take_the_read_ahead(&mut self) {
        if self.land_the_read_ahead() {
            self.read_ahead_at_rest();
        }
    }

    /// Takes in a read ahead that has ended, and says whether its thread is free for the next:
    /// not after a panic, which the person is told.
    fn land_the_read_ahead(&mut self) -> bool {
        let state = self.state_mut();
        let Some(reading) = state
            .reading_ahead
            .take_if(|reading| crate::loading::ReadingAhead::ended(reading))
        else {
            return false;
        };
        let (page, read) = (reading.page(), reading.since());
        let kept = reading.land(&mut state.viewer);
        state.trace.say(
            Topic::Frames,
            format_args!(
                "page {} read ahead in {read:?}, {}",
                page.saturating_add(1),
                match kept {
                    Some(true) => "kept",
                    Some(false) => "dropped",
                    None => "its thread panicked; nothing is kept of it",
                }
            ),
        );
        if kept.is_none() {
            self.say(&crate::loading::read_ahead_stopped(page));
        }
        kept.is_some()
    }

    /// Takes in a turn's read once it has ended — [`Self::turn`]'s second half, on the look the
    /// drawing already gets — and hands out one that was put off for a search's step, where the
    /// search has ended meanwhile ([`Self::land_the_turn`]).
    fn take_the_turn(&mut self, queue: &mut VecDeque<Command>) {
        match self.state().turning.as_ref() {
            Some(turning) if turning.ended() => self.land_the_turn(queue),
            None if self.state().viewer.puts_off_a_read()
                && !self.state().showing.search.runs() =>
            {
                let window = self.state().extent;
                let (events, next) =
                    crate::loading::read_again(&mut self.state_mut().viewer, window);
                self.hand_on(next);
                for event in events {
                    self.react(event, queue);
                }
            }
            _ => self.give_up_the_presses(),
        }
    }

    /// Runs the next read, where there is one, on a thread of its own.
    fn hand_on(&mut self, next: Option<viewer_core::ReadOut>) {
        if let (Some(next), Some(window)) = (next, self.state().extent) {
            let ahead = crate::Ahead::page_sized();
            ahead.window_is(window);
            self.state_mut().turning = Some(ahead.read_out(next, || ()));
        }
    }

    /// Keeps `press`, meant for `given`, behind what waits, until its turn or until it is given up
    /// ([`Self::give_up_the_presses`]). The window goes on meanwhile (ADR 10734).
    ///
    /// A press decided in its turn and still not decidable is kept a second time, from when it was made.
    fn keep_a_press(&mut self, press: Press, given: Given) {
        let state = self.state_mut();
        let made = match state.deciding.as_mut() {
            Some((made, again)) => {
                *again = true;
                *made
            }
            None => std::time::Instant::now(),
        };
        state.trace.say(
            Topic::Events,
            format_args!("{press:?} is kept until what waits is done"),
        );
        crate::in_order::keep(&mut state.behind_the_turn, press, given, made);
    }

    /// Whether `key`, which reached the page, was kept because what it operates is known only once what
    /// waits is done ([`crate::in_order::key_waits`]). Every other key [`crate::decide`] is asked about
    /// next.
    ///
    /// A letter behind a kept press is said and not used: the press may have been the Tab that gives a
    /// field the keyboard, and the letter then text and no command.
    fn keep_the_key(
        &mut self,
        key: crate::Key,
        held: crate::Modifiers,
        keyboard: crate::Keyboard,
    ) -> bool {
        let state = self.state();
        if keyboard == crate::Keyboard::Control {
            return false;
        }
        if !held.ctrl
            && !held.alt
            && key.writes()
            && (state.keyboard_is_owed() || crate::in_order::a_press_waits(&state.behind_the_turn))
        {
            self.say(crate::in_order::KEYBOARD_NOT_SETTLED);
            return true;
        }
        if !crate::in_order::key_waits(&state.viewer, key, held, &state.behind_the_turn) {
            return false;
        }
        let given = Given::to_a_key(&state.viewer, key, held);
        self.keep_a_press(Press::Key(key, held), given);
        true
    }

    /// Keeps `key` because the viewer has not answered what it is decided out of
    /// ([`crate::Decided::NotYet`]): it is decided again as the answer comes, or given up.
    fn keep_the_undecided(&mut self, key: crate::Key, held: crate::Modifiers) {
        let given = Given::to_a_key(&self.state().viewer, key, held);
        self.keep_a_press(Press::Key(key, held), given);
    }

    /// Whether a press made out of what stands at `at` was kept because something waits.
    fn keep_what_is_at(&mut self, at: (f32, f32), press: Press) -> bool {
        let state = self.state();
        let waits = !state.behind_the_turn.is_empty();
        if waits {
            let given = Given::to_a_click(&state.viewer, at);
            self.keep_a_press(press, given);
        }
        waits
    }

    /// Whether `act`, which reads the shown document's own answers, was kept because the tab that was
    /// chosen still waits for a page's read, so that the viewer answers for another.
    fn keep_for_its_document(&mut self, act: crate::WindowAct) -> bool {
        let state = self.state();
        let waits = state.waits_for_its_document() && state.turning.is_some();
        if waits {
            let given = Given::of_the_tab(&state.viewer, state.documents.focused());
            self.keep_a_press(Press::Act(act), given);
        }
        waits
    }

    /// Whether `act` was kept because the viewer has not answered what it is made out of: it is done as the
    /// answer comes, or given up where none does. Never of a viewer that answers at once.
    fn keep_until_answered(&mut self, act: crate::WindowAct) -> bool {
        hearing::keep_until_answered(self, act)
    }

    /// Whether the command chosen at `index` of [`crate::menu::ENTRIES`] was kept because the viewer has not
    /// answered whether there is anything for it to do.
    fn keep_the_choice(&mut self, index: usize) -> bool {
        hearing::keep_the_choice(self, index)
    }

    /// Carries out `press`, whose turn has come.
    fn decide_the_press(&mut self, press: Press);

    /// Takes the presses out that have waited too long for the page being read, and says that they were
    /// not done; what stood behind them and needs no more waiting goes on.
    ///
    /// Where no read is out, what is kept waits for an answer, so each is decided again at the pace the
    /// window looks at.
    fn give_up_the_presses(&mut self) {
        let now = std::time::Instant::now();
        let state = self.state_mut();
        let given_up = crate::in_order::give_up(&mut state.behind_the_turn, now);
        if given_up.is_empty() {
            let again = state.turning.is_none()
                && !state.behind_the_turn.is_empty()
                && state
                    .decided_again
                    .is_none_or(|last| now.saturating_duration_since(last) >= crate::drawing::POLL);
            if again {
                state.decided_again = Some(now);
                state.due.append(&mut state.behind_the_turn);
                self.drain(VecDeque::new());
            }
            return;
        }
        let page = state.turning.as_ref().map(crate::loading::Turning::page);
        crate::in_order::free_the_rest(&mut state.behind_the_turn, &mut state.due, &state.viewer);
        self.say(&crate::in_order::given_up(page));
        for press in given_up.into_iter().flatten() {
            self.pass_over(&press);
        }
        // Carries out what no longer waits, and puts back a control that shows what was given up.
        self.drain(VecDeque::new());
    }

    /// A press that will not be carried out: what it would have begun is over.
    fn pass_over(&mut self, press: &Press) {
        if let Press::Pointer(_, action) = press {
            self.state_mut().showing.annotating.pass_over(*action);
        }
    }

    /// Turns a check box or a radio button whose control was clicked, `turn` being
    /// [`crate::form::turned`]'s command: where the box is still on the screen, under the same point where
    /// a mouse clicked it (ADR 10262), and behind what waits, or not at all where that takes too long.
    fn turn_the_box(&mut self, turn: Command) {
        let state = self.state_mut();
        if state.turning.is_some()
            && crate::loading::waits(&turn, &state.viewer, &state.behind_the_turn)
        {
            let front = state.documents.focused();
            let now = std::time::Instant::now();
            let waiting = Behind::pressed(turn, &state.viewer, front, now);
            state.behind_the_turn.push_back(waiting);
            self.drain(VecDeque::new());
        } else {
            self.dispatch(turn);
        }
    }

    /// Dispatches `command`, made over the file the window shows ([`crate::OpenedOver`]): where that file
    /// has still to be brought to the viewer's front, behind the command that brings it.
    fn dispatch_to_the_shown(&mut self, command: Command) {
        let state = self.state_mut();
        if state.waits_for_its_document() && state.turning.is_some() {
            let front = state.documents.focused();
            let waiting = Behind::for_the_tab(command, &state.viewer, front);
            state.behind_the_turn.push_back(waiting);
            self.drain(VecDeque::new());
        } else {
            self.dispatch(command);
        }
    }

    /// Whether a control over a field may change it: not while the tab that was chosen still waits for a
    /// page's read, since the page and the controls on the screen are the other document's until then.
    /// The person is told, as at a row of the panels ([`Self::a_row_may_act`]). What a control says as
    /// the keyboard leaves it is no act, and is passed over without a word.
    fn a_control_may_act(&mut self) -> bool {
        let may = !self.state().waits_for_its_document();
        if !may {
            self.say(crate::in_order::NOT_THERE_ANY_MORE);
        }
        may
    }

    /// Takes in a turn's read, its end waited for where it has not come, answers what it raised, and
    /// leaves the commands that waited for it to the drain that follows (ADR 2344,
    /// [`Self::next_command`]). Pages the view uncovered while it ran go out in the next read (ADR 10139).
    fn land_the_turn(&mut self, queue: &mut VecDeque<Command>) {
        let Some(turning) = self.state_mut().turning.take() else {
            return;
        };
        let (page, read) = (turning.page(), turning.since());
        let (mut events, ahead) = turning.land(&mut self.state_mut().viewer);
        let window = self.state().extent;
        let state = self.state_mut();
        // The one thing these windows do only while no read is out ([`WindowState::search_step`]).
        let searching = state.showing.search.runs();
        let waiting = state.behind_the_turn.front().and_then(Behind::command);
        let (asked, next) = crate::loading::read_on(&mut state.viewer, window, waiting, searching);
        events.extend(asked);
        self.state_mut().drawing.draw_ahead(ahead);
        self.hand_on(next);
        self.state().trace.say(
            Topic::Frames,
            format_args!(
                "page {} read off the toolkit thread in {read:?}, {} event(s)",
                page.saturating_add(1),
                events.len()
            ),
        );
        for event in events {
            self.react(event, queue);
        }
        let state = self.state_mut();
        state.due.append(&mut state.behind_the_turn);
    }

    /// The next command a [`Self::drain`] carries out: one off its own `queue`, and where that is empty
    /// one that waited behind a read, `due` being the drain's own hold of those.
    ///
    /// So what an event asks for comes before the next command that waited, as it does where nothing
    /// waited: a document opened behind gives the front back before the letter typed after it. One whose
    /// document, page or control has gone is said and not carried out ([`crate::in_order::next_due`]).
    /// The drain holds them itself, so that a drain inside one of its commands leaves the rest to it.
    fn next_command(
        &mut self,
        queue: &mut VecDeque<Command>,
        due: &mut VecDeque<Behind>,
    ) -> Option<Command> {
        loop {
            let state = self.state_mut();
            let read_out = state.turning.is_some();
            let turn = state.order.next(
                queue,
                due,
                &mut state.due,
                &state.viewer,
                read_out.then_some(&mut state.behind_the_turn),
                crate::in_order::Window {
                    front: state.documents.focused(),
                    printing: state.printing.is_some(),
                },
            );
            if let Some(said) = turn.gone.and_then(crate::in_order::Standing::said) {
                self.say(said);
            }
            for press in &turn.passed_over {
                self.pass_over(press);
            }
            if let Some(chosen) = turn.front {
                self.bring_to_front(chosen, queue);
            }
            if turn.not_yet {
                let state = self.state_mut();
                state.order.let_go(due.len());
                state.behind_the_turn.append(due);
            }
            let Some((press, made)) = turn.press else {
                if turn
                    .command
                    .as_ref()
                    .is_some_and(crate::question_queue::is_the_persons)
                {
                    crate::PresentationPump::the_person_acted(self);
                }
                return turn.command;
            };
            self.state_mut().deciding = Some((made, false));
            self.decide_the_press(press);
            let state = self.state_mut();
            let kept_again = state.deciding.take().is_some_and(|(_, kept)| kept);
            if kept_again && state.turning.is_none() {
                // The viewer has still not answered, and what stands behind the press waits with it.
                state.order.let_go(due.len());
                state.behind_the_turn.append(due);
            } else {
                crate::in_order::learn(due, &state.viewer);
            }
        }
    }

    /// A step of `document`'s search reported. Says what it found, and how much is left to read.
    ///
    /// A document that is not in front counts its own pages and says nothing: a step that waited
    /// for a turn's read may answer after its tab went behind, and Annex O's `search` may be in the
    /// address of a document opened behind (ADR 9765).
    fn searched(
        &mut self,
        document: DocumentId,
        found: Option<&viewer_core::Found>,
        remaining: usize,
        wrapped: bool,
    ) {
        let front = self.state().documents.focused() == document;
        let Some(search) = self.state_mut().search_of(document) else {
            return;
        };
        search.heard(remaining);
        if front {
            let said = crate::finding::searched(search.needle(), found, remaining, wrapped);
            self.say(&said);
        }
    }

    /// The next occurrence anywhere in the document, or the previous one.
    fn find(&mut self, backward: bool) {
        if let Some(command) = crate::finding::start(&self.state().needle, backward) {
            let state = self.state_mut();
            state.showing.search = crate::finding::Search::of(&state.needle);
            self.dispatch(command);
        }
    }

    /// Asks for what is selected on the page to be copied, which `Event::Copied` answers with the
    /// text for the toolkit's clipboard (ADR 0519).
    ///
    /// Which of §14.8.2.5's two orders the text is in is *not* a window's decision and is
    /// [`crate::copied`]: the same question in all three windowed hosts, and the third copy of it
    /// is where two of them would stop agreeing.
    fn copy_selection(&mut self) {
        match crate::copying::copy_command(&self.state().viewer) {
            Ok(command) => self.dispatch(command),
            Err(said) => self.say(said),
        }
    }

    /// One more point of §12.9's measurement, and what the path comes to now.
    ///
    /// The points are this window's — a rubber band is chrome — and the arithmetic is the
    /// document's, which is the split `viewer_core::Query::Measure` exists for: Table 267's
    /// conversions and §12.9.2's formatting are a reading of the file, and no host holds either.
    ///
    /// A point put down while something waits keeps its turn, and joins nothing where the page under it
    /// has gone: it was put down on the page the person saw.
    fn measure(&mut self, at: (f32, f32)) {
        if !self.keep_what_is_at(at, Press::Measure(at)) {
            self.measure_now(at);
        }
    }

    /// [`Self::measure`], for a point whose turn has come.
    fn measure_now(&mut self, at: (f32, f32)) {
        if !self.state_mut().showing.measuring.point(at) {
            return;
        }
        self.say_what_is_measured();
    }

    /// Says what the points put down so far come to, or, where the viewer has not answered for them, says
    /// it as the answer is heard.
    fn say_what_is_measured(&mut self) {
        let points = self.state().showing.measuring.points().to_vec();
        if points.is_empty() || self.state_mut().measure_waits(&points) {
            return;
        }
        let (traced, located) = match self.state().viewer.query(Query::Measure(&points)) {
            Answer::Measured { traced, located } => (Some(traced), located),
            _ => (None, None),
        };
        self.say(&crate::measuring::said(
            points.len(),
            traced.as_ref(),
            located.as_ref(),
        ));
    }

    /// Starts §12.4.4.1's clock, which is what makes this a presentation rather than a big page.
    fn start_the_clock(&mut self) {
        if self.state().clock.is_none() {
            self.state_mut().clock = Some(crate::Clock::started(std::time::Instant::now()));
        }
    }

    /// The viewport a transition's frames are shaped in, in this window's own device pixels.
    #[expect(
        clippy::cast_precision_loss,
        reason = "window dimensions are far below f32's exact integer range"
    )]
    fn viewport_rect(&self) -> pdf_render::Rect {
        pdf_render::Rect::from_corners(
            pdf_render::Point::new(0.0, 0.0),
            pdf_render::Point::new(
                self.state().viewport.0 as f32,
                self.state().viewport.1 as f32,
            ),
        )
    }

    /// Takes `transition` to be drawn when the page it moves *to* arrives, or says why it is not.
    ///
    /// Armed rather than begun: `Seat::handle` settles after the command that turned the page,
    /// so the events arrive as page change, transition, render request, and the arriving page's
    /// list is in the last of the three. §12.4.4.1's transition is one *to* a page, so waiting for
    /// that page's own request is the clause's order as well as this host's.
    fn arm_transition(&mut self, transition: pdf_model::navigation::Transition) {
        if !crate::Clock::shapes(&transition, self.viewport_rect()) {
            // The core has already said *why* through `Event::Reported`; a second sentence here
            // would say it twice.
            return;
        }
        // §12.6.4.15 states no mode: a processor "shall render the state of the page viewing area
        // as it exists after completion of the previous action and display it using a transition
        // specified in the action dictionary". So a window that is not presenting gets a clock of
        // its own for the one effect and drops it when it ends (ADR 1216).
        if self.state().clock.is_none() {
            self.state_mut().clock =
                Some(crate::Clock::for_one_transition(std::time::Instant::now()));
        }
        self.state_mut().arming = Some(transition);
    }

    /// The whole pixel the window shows a page at, so that a face is the settled page pixel for
    /// pixel and the transition's last frame meets it without a seam (ADR 1865); `None` for a page
    /// that is not on the screen.
    fn stands_at(&self, page: usize) -> Option<(f32, f32)> {
        match self.state().viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some(crate::stand_in::whole_pixel(geometry.origin)),
            _ => None,
        }
    }

    /// Reads again where the page on the screen stands, before a command that may turn it.
    ///
    /// A window that changes size around a page drawn at the same target moves the page and asks
    /// for no frame of it: presenting takes the header and the status line away, and a page as wide
    /// as the window then stands lower than the frame that drew it was told. A transition begun
    /// from the place that frame was given jumps the page being left (ADR 11122).
    fn follow_the_face(&mut self) {
        if self.state().shown.is_none() {
            return;
        }
        let stands = self.stands_at(self.state().shown_page);
        if let (Some(stands), Some((.., at))) = (stands, self.state_mut().shown.as_mut()) {
            *at = stands;
        }
    }

    /// Keeps the page just rendered as a transition's face, and begins one that was armed.
    ///
    /// Two page rasterisations happen here and none per frame: the page being left and the page
    /// arriving, each at its own size and put where the window shows it. A transition that
    /// re-rasterised per frame would pay a page's interpretation sixty times a second for the
    /// length of it.
    ///
    /// Only the page of the document in front is a face: a document opening behind it draws its
    /// first page too, and that page is not the one a presented page turn leaves (ADR 1303).
    fn face_arrived(&mut self, request: &viewer_core::RenderRequest) {
        if request.document != self.state().documents.focused() {
            return;
        }
        if self.state_mut().face_waits(request) {
            return;
        }
        let origin = self.stands_at(request.page).unwrap_or((0.0, 0.0));
        let arriving = (std::sync::Arc::clone(&request.list), request.target, origin);
        self.state_mut().shown_page = request.page;
        let Some(transition) = self.state_mut().arming.take() else {
            self.state_mut().shown = Some(arriving);
            return;
        };
        let leaving = self.state_mut().shown.replace(arriving.clone());
        let Some((list, target, at)) = leaving else {
            self.say(&format!(
                "transition: {:?} was named with no page to move from, so the page is shown at \
                 once",
                transition.style
            ));
            return;
        };
        let began = std::time::Instant::now();
        let (Some(outgoing), Some(incoming)) = (
            crate::clock::face_as_shown(&list, target, at, self.state().viewport),
            crate::clock::face_as_shown(&arriving.0, arriving.1, arriving.2, self.state().viewport),
        ) else {
            self.say(&format!(
                "transition: {:?} was named but the pages behind it would not rasterise, so the \
                 page is shown at once",
                transition.style
            ));
            return;
        };
        self.state().trace.say(
            Topic::Frames,
            format_args!(
                "TRANSITION {:?} over {} s: two {}x{} pages rasterised in {:?}",
                transition.style,
                transition.duration,
                self.state().viewport.0,
                self.state().viewport.1,
                began.elapsed()
            ),
        );
        if let Some(clock) = self.state_mut().clock.as_mut() {
            clock.begin(transition, outgoing, incoming, std::time::Instant::now());
        }
    }

    /// A document that could not be opened, said by the name it arrived under — a tab on its way
    /// in, or the one in front — and the next one waiting started.
    fn open_failed(&mut self, document: DocumentId, reason: &str) {
        let name = match self.state_mut().arrivals.settle(document) {
            Some(arriving) => crate::documents::label(&arriving.named.path),
            None => crate::documents::label(&self.state().showing.path),
        };
        self.say(&crate::cannot_open(&name, reason));
        self.raise(None, crate::message_line::about::not_opened(&name, reason));
        self.later_open_the_next();
    }

    /// Every server's answer that has arrived: imported, opened beside, or said (ADR 1291).
    fn take_the_answers(&mut self) {
        for returned in self.state_mut().submitter.collect() {
            let (document, url) = (returned.document, returned.url.clone());
            // A signature policy's copy goes on to the document's validation after the sentence
            // saying what was fetched (ADR 2624), and a submission that brought no form data ends
            // with the `postSubmit` events after the sentence saying how (ADR 2764).
            let follow_up = returned.follow_up();
            let reached = self.state_mut().issuers.heard(&returned);
            let of_an_issuer = matches!(returned.asked, crate::submit::Asked::Revocation);
            match returned.reply() {
                crate::submit::Reply::Import {
                    answers,
                    format,
                    bytes,
                    note,
                } => {
                    self.speak(&note);
                    self.dispatch(answers.respond(document, url, format, bytes));
                }
                crate::submit::Reply::Document { bytes, mut note } => {
                    match crate::submit::keep_answer(&bytes) {
                        Ok(path) => {
                            note.push_str(&format!("; kept at {}", path.display()));
                            self.speak(&note);
                            self.state_mut()
                                .arrivals
                                .wait(crate::Named::file(path), false);
                            self.open_the_next();
                        }
                        Err(sentence) => {
                            note.push_str(&format!("; {sentence}"));
                            self.speak(&note);
                        }
                    }
                }
                // What an issuer's server sent is said by the line above the page, in a person's words.
                crate::submit::Reply::Say(note) if of_an_issuer && !note.warns() => {
                    self.note(note.words());
                }
                crate::submit::Reply::Say(note) => self.speak(&note),
                crate::submit::Reply::Ask(unreached) => {
                    let words = unreached.question();
                    let asker = self.state().asker(document);
                    self.ask(Asked::Reach { asker, unreached }, &words);
                }
            }
            if let Some(command) = follow_up {
                self.dispatch(command);
            }
            if let Some(reached) = reached {
                let state = self.state_mut();
                let name = state.documents.label_of(document);
                let remember = state.look.remember;
                let reached = state.issuers.keep(
                    &state.viewer,
                    document,
                    &mut state.files,
                    remember,
                    crate::remembered::seconds(),
                    reached,
                );
                crate::issuers::say(
                    &mut state.messages,
                    &state.signed_changes,
                    &state.viewer,
                    document,
                    &name,
                    reached,
                );
                self.repaint();
            }
        }
        // The trusted lists' refresh: what became of them said, then the policy read again
        // handed to the core, which words every verdict from it afresh (ADR 2886).
        if let Some(refreshed) = self.state_mut().refresher.collect() {
            for line in &refreshed.said {
                self.speak(line);
            }
            settings::trust_was_read(self, refreshed);
        }
        for failed in self.state_mut().portal_calls.collect() {
            self.say(&failed);
        }
        self.take_the_sounds();
        self.take_the_conversions();
        clean_copies::look(self);
        smaller::look(self);
        changes_since::look(self);
        unsaved_changes::look(self);
        crate::page_choice::in_a_window::look(self);
        crate::blackout::in_a_window::look(self.state_mut());
    }

    /// The archive key: to what was chosen at launch, or the three steps where nothing was (ADR 11667).
    fn ask_to_archive(&mut self) {
        match crate::archiving::pressed(self.state().archive.as_ref()) {
            crate::archiving::Pressed::Convert(command) => {
                // Steps that were asked for and not granted are not what this key asks for.
                self.state_mut().archive_steps_for = None;
                self.dispatch(command);
            }
            crate::archiving::Pressed::Choose(_) => self.choose_the_archive_again(),
        }
    }

    /// The button of the dialogue in rows was pressed that goes on.
    fn smaller_goes(&mut self) {
        smaller::goes(self);
    }

    /// The three steps of an archive copy of the document in front, whether or not the window holds a choice:
    /// they begin on it, and closing them before the third leaves it as it was (ADR 11667).
    fn choose_the_archive_again(&mut self) {
        smaller::ask_for_an_archive(self);
    }

    /// Puts the dialogue of settings up in this toolkit's own controls: [`Self::settings_offered`], then
    /// [`Self::settings_pages`], each change handed to [`Self::setting_given`] as it is made. The window
    /// of the C interface puts its one of three entries instead, whose answer is
    /// [`Self::preferences_chosen_with_typing`] (ADRs 4191, 4991).
    fn offer_preferences(&mut self);

    /// Puts ADR 4172's refusal in front of the person in this toolkit's own dialogue, with
    /// `question`'s words and three answers: the copy under the document's own handler, the
    /// default and one press; the copy at revision 6 under a user and an owner password typed
    /// twice each ([`crate::saving::revision6_refusal`]); or the document left unsaved. The answer
    /// is [`Self::fresh_copy_chosen`] or [`Self::fresh_copy_at_revision6_chosen`], or nothing
    /// where it was declined or closed (ADRs 4219 and 4331).
    fn offer_fresh_copy(&mut self, question: &crate::saving::FreshCopyQuestion);

    /// The person asked for the whole copy a refused save offered, under the document's own
    /// handler: the core writes it, and [`Event::FreshCopy`] brings it back to be written beside
    /// the document (ADR 4219).
    ///
    /// The copy is of the document the offer named, not of the one in front when the answer comes
    /// (review 2470's V05, ADR 8417).
    fn fresh_copy_chosen(&mut self) {
        self.copy_of_the_offered(viewer_core::CopyProtection::Carried);
    }

    /// The person asked for the whole copy at revision 6 under `user` and `owner`, the passwords
    /// typed for it, as [`Self::fresh_copy_chosen`] otherwise (ADR 4331).
    fn fresh_copy_at_revision6_chosen(
        &mut self,
        user: viewer_core::Secret,
        owner: viewer_core::Secret,
    ) {
        self.copy_of_the_offered(viewer_core::CopyProtection::Revision6 {
            user_password: user,
            owner_password: owner,
        });
    }

    /// [`Command::SaveFreshCopy`] for the document the last offer named, or a sentence where no
    /// offer stands (ADR 8417).
    fn copy_of_the_offered(&mut self, protection: viewer_core::CopyProtection) {
        match self.state_mut().fresh_copy_for.take() {
            Some(document) => self.dispatch(Command::SaveFreshCopy {
                document,
                protection,
            }),
            None => self.say("no whole copy was offered, so none was written"),
        }
    }

    /// Puts [`crate::typing::QUESTION`] in front of the person in this toolkit's own dialogue,
    /// titled [`crate::typing::QUESTION_TITLE`]: an entry holding `question.offered`, the reason
    /// beside it where `question.refused` holds one, and two answers — [`crate::typing::STATE_IT`],
    /// which Enter presses, and [`crate::typing::STATE_NONE`]. The answer is
    /// [`Self::typing_language_answered`] with the entry's text or the empty text, or
    /// [`Self::typing_language_withdrawn`] where the dialogue was closed (ADR 5125).
    ///
    /// Every window that saves puts it; one that could not would say so and state none, never the
    /// platform's reading unseen.
    fn ask_typing_language(&mut self, question: &crate::typing::Question);

    /// What this window does before `command`: [`crate::typing::Ahead::Run`] with the language
    /// the reader stated to send first, or [`crate::typing::Ahead::Held`] where the save waits for
    /// the person's answer — the question put by [`Self::ask_typing_language`] at the first save
    /// the core says would read the language ([`Query::SaveReadsTypingLanguage`]), or the person
    /// told that it is already up. Every window's loop runs it before each command (ADR 5125).
    fn typing_ahead(&mut self, command: &Command) -> crate::typing::Ahead {
        use crate::typing::{Ahead, Step};
        if hearing::keeps_a_save(self, command)
            || crate::blackout::in_a_window::holds_a_save(self, command)
            || saves::asks_where(self, command)
            || saves::is_not_what_was_signed(self, command)
        {
            return Ahead::Held;
        }
        let state = self.state_mut();
        let viewer = &state.viewer;
        let step = state.preferences.typing_ahead(command, || {
            matches!(
                viewer.query(Query::SaveReadsTypingLanguage),
                Answer::SaveReadsTypingLanguage(true)
            )
        });
        match step {
            Step::Run(first) => Ahead::Run(first),
            Step::Ask(question) => {
                state.save_held_for = Some(state.asker(state.documents.focused()));
                self.ask_typing_language(&question);
                Ahead::Held
            }
            Step::Waiting => {
                self.say("the save waits for the language you type in; answer the question first");
                Ahead::Held
            }
        }
    }

    /// The person answered the language question with `answer`, a tag or the empty text for none:
    /// the window keeps it for its life, says so, and makes the save that asked. A tag of the
    /// wrong shape puts the question again with the reason (ADR 5125).
    fn typing_language_answered(&mut self, answer: &str) {
        match self.state_mut().preferences.typing_mut().answered(answer) {
            Ok((said, held)) => {
                self.say(&said);
                let [_, _, typing] = self.state().preferences.values();
                self.keep(typing);
                if held {
                    self.make_the_held_save();
                }
            }
            Err(again) => {
                self.say(&again.refused);
                self.ask_typing_language(&again);
            }
        }
    }

    /// `why` a button of the line can do nothing, said in the line itself, where the person looks.
    fn say_why_not(&mut self, why: &str) {
        let document = self.state().documents.focused();
        self.raise(Some(document), crate::message_line::about::why_not(why));
        self.say(why);
    }

    /// The person answered a line that asks something.
    fn replied(&mut self, reply: crate::message_line::Reply) {
        use crate::message_line::{Reply, Subject};
        let document = self.state().documents.focused();
        match reply {
            Reply::SaveTo(to) => saves::goes(self, to),
            Reply::EarlierTextKnown => {
                let state = self.state_mut();
                state.look.earlier_text_known = true;
                state
                    .messages
                    .withdraw(Some(document), Subject::EarlierText);
                self.keep(crate::kept_settings::Value::EarlierText(false));
            }
            Reply::ShowSigned(place) => self.show_as_signed(place),
            Reply::PrintAsItIs => saves::print_as_it_is(self),
            Reply::StopCleanCopy => clean_copies::stop(self),
            Reply::PutBack => unsaved_changes::wanted_back(self),
            Reply::ThrowAway => unsaved_changes::thrown_away(self),
            Reply::KeepAnyway => unsaved_changes::kept_anyway(self),
            Reply::SaveMarked(yes) => crate::blackout::in_a_window::save_answered(self, yes),
            Reply::MarkFound(yes) => crate::blackout::in_a_window::found_answered(self, yes),
            Reply::OpenTheNewFile => {
                self.state_mut()
                    .messages
                    .withdraw(Some(document), Subject::CleanCopy);
                let written = self.state().endings.of(document);
                if let Some(path) = written.map(|written| written.path.clone()) {
                    remembering::open_one(self, path);
                }
            }
            Reply::ShowInFolder | Reply::SendTheFile | Reply::NextErrand => {
                let Some(written) = self.state().endings.of(document).cloned() else {
                    return;
                };
                let done = match reply {
                    Reply::ShowInFolder => self.show_in_folder(&written.path),
                    Reply::SendTheFile => self.send_the_file(&written.path),
                    _ => {
                        self.offer_the_next(ListOf::Next(written));
                        Ok(())
                    }
                };
                if let Err(why) = done {
                    self.say_why_not(&why);
                }
            }
            Reply::CopyTheCommand => {
                let source = self.path_of(document);
                let cleaner = &self.state().cleaner;
                let line = source.and_then(|source| cleaner.command_of(document, &source));
                if let Some(line) = line {
                    self.raise(
                        Some(document),
                        crate::message_line::about::command_copied(&line),
                    );
                    self.to_clipboard(line);
                }
            }
            Reply::RememberFiles(on) => remembering::remember(self, on),
            Reply::GoToPage(page) => remembering::go_there(self, page),
        }
    }

    /// The save that waited for the language or for where it goes, of the file it was asked for: where a tab brought to
    /// the front or another file in that tab is what a save would write now, it is not made, and
    /// the window says so (ADR 9993).
    fn make_the_held_save(&mut self) {
        let state = self.state_mut();
        let front = state.asker(state.documents.focused());
        if state
            .save_held_for
            .take()
            .is_none_or(|asker| asker == front)
        {
            self.dispatch(Command::Save);
        } else {
            self.say(
                "not saved: the document you asked to save is not the one in front any more; \
                 bring it to the front and save again",
            );
        }
    }

    /// The language question was closed unanswered: nothing is saved, nothing is stated, and the
    /// next save asks again (ADR 5125).
    fn typing_language_withdrawn(&mut self) {
        if self.state_mut().preferences.typing_mut().withdrawn() {
            self.say("not saved: the language you type in was not answered, and the next save asks again");
        }
    }

    /// The person accepted the preferences dialogue with `author` and `memo` in its two entries:
    /// both reach every open document and every later one, and the window says so, or says why the
    /// budget was refused and changes neither (ADR 4191).
    fn preferences_chosen(&mut self, author: &str, memo: &str) {
        let chosen = self.state_mut().preferences.set(author, memo);
        self.preferences_said(chosen);
    }

    /// The person accepted a preferences dialogue that also holds the language they type in, as
    /// [`Self::preferences_chosen`] with `typing` read by [`crate::Preferences::set_with_typing`]:
    /// a refused tag changes none of the three (ADR 4991).
    fn preferences_chosen_with_typing(&mut self, author: &str, memo: &str, typing: &str) {
        let chosen = self
            .state_mut()
            .preferences
            .set_with_typing(author, memo, typing);
        self.preferences_said(chosen);
    }

    /// Sends what an accepted dialogue set and says so, or says why it was refused: the refusal's
    /// sentence is the dialogue's whole answer to the person.
    fn preferences_said(&mut self, chosen: Result<(Vec<Command>, String), impl std::fmt::Display>) {
        match chosen {
            Ok((commands, said)) => {
                for command in commands {
                    self.dispatch(command);
                }
                for value in self.state().preferences.values() {
                    self.keep(value);
                }
                self.say(&said);
            }
            Err(refused) => self.say(&refused.to_string()),
        }
    }

    /// The rows of what this document may do are built from the levels that stand for the file shown
    /// now.
    fn levels_offered(&mut self) {
        self.state_mut().levels_over = Some(OpenedOver::now(self, |_| ()));
    }

    /// The person picked a level: sent to the viewer, and kept for the next opening of the rows. One of
    /// the document's own is that of the file whose levels they showed, and is given to no other (ADR
    /// 10348).
    fn level_chosen(&mut self, chose: crate::Chose) {
        let over = self.state().levels_over.clone();
        if chose.scope == crate::Scope::Document
            && over.is_some_and(|over| over.take(self, crate::restriction::OF_ANOTHER).is_none())
        {
            return;
        }
        let command = self.state_mut().restrictions.chose(chose);
        self.dispatch(command);
        self.say(&crate::restriction::chosen(chose));
        if let Some(value) = crate::kept_settings::Value::of_a_choice(chose) {
            self.keep(value);
        }
    }

    /// What the person changed goes into their file of settings, or the window says why it does
    /// not (ADR 11240).
    fn keep(&mut self, value: crate::kept_settings::Value) {
        if let crate::kept_settings::Value::PageLayout(layout) = value {
            self.state_mut().look.layout = Some(layout);
            self.dispatch(Command::LayoutWhereUnstated(layout));
        }
        if let Some(said) = self.state_mut().keeper.keep_or_say(value) {
            self.say(&said);
        }
    }

    /// The pages of `which` as this window has them now (ADR 11346). What page one did not need is
    /// read first, where it is not yet.
    fn settings_pages(
        &mut self,
        which: crate::settings_dialogue::Which,
    ) -> Vec<crate::settings_dialogue::Page> {
        settings::pages(self, which)
    }

    /// The dialogue of `which` is put up over the document in front.
    fn settings_offered(&mut self, which: crate::settings_dialogue::Which) {
        if which == crate::settings_dialogue::Which::ThisDocument {
            self.levels_offered();
        }
    }

    /// What a person did in the row of `name` of `which`: it holds from now on, in this window and in
    /// what is kept.
    ///
    /// # Errors
    ///
    /// The sentence that stands beside the row, where what was written is no value of it or the
    /// organisation fixed it. Nothing changes.
    fn setting_given(
        &mut self,
        which: crate::settings_dialogue::Which,
        name: crate::kept_settings::Name,
        given: crate::settings_dialogue::Given<'_>,
    ) -> Result<(), String> {
        settings::given(self, which, name, given)
    }

    /// Every setting on the page at `page` of `which` is what it was before anybody changed it, save
    /// what the organisation fixed.
    fn page_as_delivered(&mut self, which: crate::settings_dialogue::Which, page: usize) {
        settings::as_delivered(self, which, page);
    }

    /// Another window of this person's changed a setting: this one has it too
    /// ([`crate::kept_settings::watch`]).
    fn settings_heard(&mut self) {
        let news = self.state_mut().keeper.read_again();
        for value in &news {
            settings::holds(self, value);
        }
        if !news.is_empty() {
            self.settings_moved();
        }
    }

    /// What takes [`Self::settings_heard`] to this window's own thread, called from another one: `false`
    /// once there is no window to take it to. `None` for a window that is not told
    /// ([`crate::kept_settings::watch`]).
    fn hears_the_settings(&mut self) -> Option<Box<dyn FnMut() -> bool + Send>> {
        None
    }

    /// Something of the settings is different and nobody did it in this window's dialogue: a toolkit
    /// that has it up shows it anew.
    fn settings_moved(&mut self) {}

    /// `Event::Archiving`, the grant: the conversion starts in `quorra-transform-worker`, looked
    /// for on the timer a server's answer is (ADRs 1954, 4441). Any other event is not a grant and
    /// starts nothing. A second conversion while one runs is refused and said; a missing worker is
    /// a question, and only its yes converts in this process (ADR 4443).
    fn start_archiving(&mut self, granted: Event) {
        let Event::Archiving {
            document,
            bytes,
            asked,
        } = granted
        else {
            return;
        };
        if self.state_mut().archive_steps_for.take() == Some(document) {
            smaller::begin_the_steps(self, document, bytes);
            return;
        }
        // The copy goes beside the document it is of, which may not be the one in front by the time
        // its question is answered (ADR 9789).
        let Some(path) = self.path_of(document) else {
            self.say(crate::asker::ASKER_GONE);
            return;
        };
        let password = self.state().kept.lend(document);
        let started = self
            .state_mut()
            .converter
            .start(document, path, bytes, asked, password, None);
        match started {
            Ok(said)
            | Err(
                crate::archiving::NotStarted::Busy(said)
                | crate::archiving::NotStarted::NoThread(said),
            ) => self.say(&said),
            Err(crate::archiving::NotStarted::Refused(lines)) => {
                for line in &lines {
                    self.say(line);
                }
            }
            Err(crate::archiving::NotStarted::WorkerMissing(question)) => {
                if matches!(self.state().viewer, Seat::Here(_)) {
                    self.ask(Asked::Unconfined { document }, &question);
                    return;
                }
                // The yes would read the document in this process, where a worker reads it so that this one
                // does not (ADR 11701).
                let _said_below = self.state_mut().converter.answer_unconfined(false, None);
                let why = crate::archiving::not_converted_here(&question);
                self.say(&why);
                self.raise(
                    Some(document),
                    crate::message_line::about::no_archive_copy(&why),
                );
            }
        }
    }

    /// The person's answer to the missing worker's question (ADR 4443).
    fn unconfined_answered(&mut self, proceed: bool) {
        let first = !self.state().looking();
        let said = self.state_mut().converter.answer_unconfined(proceed, None);
        self.say(&said);
        if first && self.state().looking() {
            self.look_for_answers();
        }
    }

    /// Shift+Escape: the conversion running is stopped, its worker ended and nothing written; with
    /// none running the key is Escape's own, the selection cleared (ADR 4442).
    fn stop_archiving(&mut self) {
        match self.state_mut().converter.stop() {
            Some(said) => self.say(&said),
            None if self.state().cleaner.is_running() => clean_copies::stop(self),
            None => self.dispatch(Command::Select(viewer_core::Selection::None)),
        }
    }

    /// What the conversion has said since the last look, said in order, and the file written
    /// beside the document it was read from once it finishes.
    fn take_the_conversions(&mut self) {
        for arrived in self.state_mut().converter.collect() {
            match arrived {
                crate::archiving::Arrived::Started(_) => {}
                crate::archiving::Arrived::Said(line)
                | crate::archiving::Arrived::Stopped(line) => {
                    self.say(&line);
                }
                crate::archiving::Arrived::Finished { path, converted } => {
                    self.archive_copy_finished(&path, &converted);
                }
            }
        }
    }

    /// The archive copy is written beside its document and said: on the terminal as what it is, and in the
    /// line with what can be done with it (ADR 11658).
    fn archive_copy_finished(&mut self, path: &Path, converted: &crate::archiving::Converted) {
        use crate::message_line::about;
        let document = converted.document;
        match crate::archiving::put_beside(path, converted) {
            Ok(written) => {
                self.say(&crate::archiving::wrote(&written, converted));
                let saying = about::a_new_file(&written, &crate::archiving::kind_of(converted));
                let saying = self.state_mut().endings.ended(document, written, saying);
                self.raise(Some(document), saying);
            }
            Err(why) => {
                self.say(&why);
                self.raise(Some(document), about::no_archive_copy(&why));
            }
        }
    }

    /// The file at `path` is shown where it lies ([`crate::errand::hands`]).
    ///
    /// # Errors
    ///
    /// The sentence to say, where it could not be.
    fn show_in_folder(&mut self, path: &Path) -> Result<(), String> {
        crate::errand::hands::show_in_folder(path)
    }

    /// The file at `path` goes to the program for mail.
    ///
    /// # Errors
    ///
    /// As [`Self::show_in_folder`].
    fn send_the_file(&mut self, path: &Path) -> Result<(), String> {
        crate::errand::hands::send(path)
    }

    /// `errand` begins with the file at `path`, beside this window and its documents.
    ///
    /// # Errors
    ///
    /// As [`Self::show_in_folder`].
    fn begin_beside(&mut self, errand: crate::errand::Errand, path: &Path) -> Result<(), String> {
        let read_by = crate::side::words(&self.state().viewer);
        crate::errand::hands::begin(errand, path, read_by)
    }

    /// Puts up the short list `of` what is next, whose answer is [`Self::next_chosen`].
    fn offer_the_next(&mut self, of: ListOf);

    /// The person chose what is next with `written`.
    fn next_chosen(
        &mut self,
        written: &crate::errand::ending::Written,
        answer: &crate::list_dialogue::ListAnswer,
    ) {
        if let Some(errand) = written.next_chosen(answer)
            && let Err(why) = self.begin_beside(errand, &written.path)
        {
            self.say_why_not(&why);
        }
    }

    /// The errand this window was opened for begins, now that its first page is there to be seen.
    fn begin_the_errand(&mut self) {
        if self.state_mut().errand.take() == Some(crate::errand::Errand::BlackOut) {
            // The tool is in the hand, and nothing is marked yet that could be asked about.
            crate::blackout::in_a_window::act(self, crate::blackout::Act::Mark);
            self.apply_the_chrome();
        }
    }

    /// §O.2.1's embedded document, on its way to a tab of its own beside the one holding it.
    fn open_embedded(
        &mut self,
        document: DocumentId,
        name: &str,
        bytes: Vec<u8>,
        fragment: Option<String>,
    ) {
        self.say(&crate::opening_embedded(name, fragment.as_deref()));
        let directory = self.directory_of(document);
        let named = crate::Named::embedded(directory.as_deref(), name, fragment);
        let behind = document != self.state().documents.focused();
        self.state_mut()
            .arrivals
            .wait_held(named, bytes.into(), behind);
        self.later_open_the_next();
    }

    /// A name held out for a document Table 203's `/NewWindow true` would open beside this one.
    ///
    /// **An offer rather than a request**, which is `viewer_core::Command::Beside`'s own shape: the
    /// name is used only where the action states the entry, and one this window offers and nothing
    /// opens under is simply skipped. It is offered per supplied file so that the reserve is never
    /// stale — a name held across two clicks would have the second document open under the first's
    /// identity, which `Command::Open`'s rule makes a *replacement* of a tab somebody is reading.
    ///
    /// The file waits beside the name in [`crate::Arrivals`], so that a document which opens under
    /// it gets its tab and one that asks for §7.6.4.1's password is asked about as itself
    /// (ADR 1332). `asked` is the document that named the file and what for.
    fn offer_a_name(
        &mut self,
        path: &Path,
        read: &[u8],
        asked: (DocumentId, Purpose),
        queue: &mut VecDeque<Command>,
    ) {
        let state = self.state_mut();
        let name = state
            .arrivals
            .offer(&mut state.documents, path.to_owned(), read, asked);
        queue.push_back(Command::Beside(Some(name)));
    }

    /// How many pages this window keeps a small picture of, per
    /// [`crate::stand_in::RETAINED_PAGES_WORD`]; zero turns the whole of it off (ADR 1866).
    fn retain_pages(&mut self, extent: usize) {
        self.state_mut().retained = crate::stand_in::Retained::new(extent);
    }

    /// The command line's later paths, each to open as a tab behind the first once page one is up.
    fn open_behind(&mut self, named: Vec<crate::Named>) {
        for one in named {
            self.state_mut().arrivals.wait(one, true);
        }
    }

    /// Ends the print job, however it ended: §8.11.4.5's "then all groups shall revert to their
    /// prior states" ([`viewer_core::Printing::Finish`]), and the arrivals let go. Each host opens
    /// what waited in its own way — on its loop rather than inside the callback that ended the job
    /// — so this does not open it (ADR 4363).
    fn finish_the_print(&mut self) {
        self.state_mut().printing = None;
        self.dispatch(Command::Print(viewer_core::Printing::Finish));
    }

    /// Starts the next document waiting to open, where none is on its way.
    ///
    /// `viewer_core::Command::Open` under the name [`crate::Arrivals`] reserved, so the core hands
    /// the document every answer this reader has given exactly as it did the first
    /// (`Viewer::adopt`, ADR 1263); the tab is added when `Event::Opened` names it.
    fn open_the_next(&mut self) {
        // A print job is the document in front's, and an open focuses what it opens: the
        // arrival waits, and the host opens it once [`Self::finish_the_print`] ends the job
        // (ADRs 4351, 4363).
        if self.state_mut().printing.is_some() {
            return;
        }
        // An answer given during the job goes before a file named during it: the person was asked
        // first. It may start a job of its own, which the rest then waits for.
        while let Some((about, proceed)) = self.state_mut().answered_during_the_print.pop_front() {
            requests::answer(self, about, proceed);
            if self.state().printing.is_some() {
                return;
            }
        }
        // Then the document whose password was typed meanwhile, which is on its way already.
        if let Some(password) = self.state_mut().arrivals.take_typed() {
            self.open_arriving(password);
            return;
        }
        if let Some(declined) = self.state_mut().arrivals.declined() {
            self.dispatch(declined);
        }
        loop {
            // One opened behind gives the front back before anything is placed, and the typing in
            // the document in front goes on.
            if self.state().arrivals.next_takes_the_front() {
                self.leave_the_fields();
            }
            let state = self.state_mut();
            let Some(arriving) = state.arrivals.start(&mut state.documents) else {
                return;
            };
            let id = arriving.id;
            match arriving.opening(None) {
                Ok(open) => {
                    self.dispatch(open);
                    return;
                }
                Err(refusal) => {
                    self.say(&refusal.to_string());
                    self.state_mut().arrivals.settle(id);
                }
            }
        }
    }

    /// §7.6.4.1's second attempt, for the document on its way to a tab rather than the one in
    /// front, whose fields are finished with first, as at [`Self::open_the_next`].
    ///
    /// **A print standing holds it** as it holds a document that has not started: the job is of the
    /// document in front, and an open focuses what it opens. The password waits with the document
    /// and is tried where the next arrival would open (ADRs 4363, 9930).
    fn open_arriving(&mut self, password: viewer_core::Secret) {
        if self.state().printing.is_some() {
            self.say(crate::printing::HELD);
            self.state_mut().arrivals.keep_typed(password);
            return;
        }
        let Some(id) = self.state().arrivals.current().map(|arriving| arriving.id) else {
            return;
        };
        self.state_mut().kept.keep(id, &password);
        let Some(open) = self
            .state()
            .arrivals
            .current()
            .map(|arriving| arriving.opening(Some(password)))
        else {
            return;
        };
        match open {
            Ok(open) => {
                if self.state().arrivals.current_takes_the_front() {
                    self.leave_the_fields();
                }
                self.dispatch(open);
            }
            Err(refusal) => {
                self.say(&refusal.to_string());
                self.given_up(id);
            }
        }
    }

    /// A document on its way to a tab that will not arrive — cancelled, refused, declined — and the
    /// next one waiting, which may now start. Nothing for any other name.
    fn given_up(&mut self, id: DocumentId) {
        if self.state_mut().arrivals.settle(id).is_some() || id == DOCUMENT {
            self.later_open_the_next();
        }
    }

    /// [`Self::given_up`], for §7.6.4.1's prompt cancelled or out of attempts: a file a document
    /// named is declined to the core as well, where the next arrival starts (ADR 1345).
    fn cancelled(&mut self, id: DocumentId) {
        self.state_mut().kept.forget(id);
        if self.state_mut().arrivals.cancel(id) || id == DOCUMENT {
            self.later_open_the_next();
        }
    }

    /// What to call the document: the title it states where §12.2 asks for it, else the file's
    /// own name.
    fn named(&self) -> String {
        self.state()
            .showing
            .titled
            .clone()
            .unwrap_or_else(|| crate::documents::label(&self.state().showing.path))
    }

    /// What the title bar says about the page, which is what the window is called after the name.
    fn caption(&self) -> &str {
        &self.state().showing.caption
    }
}
