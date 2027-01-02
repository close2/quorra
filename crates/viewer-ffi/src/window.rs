//! `quorra_window`: a native window's toolkit-free half, driven from C (RFC 0010 section 3.2, ADR
//! 2088).
//!
//! The vocabulary layer — [`crate::Session`] and the entry points that take a `quorra_viewer *` —
//! hands a caller `viewer-core`'s messages and leaves the loop to it: which event opens a dialogue,
//! when the drawing thread is looked at, what the title says. Three windows answer those questions
//! alike because [`NativeWindow`] holds the answers once; a C host that wrote them again would be
//! the copy `doc/todo/30` warns of. This module is that trait implemented for a caller on the far
//! side of the ABI: [`Window`] holds a [`WindowState`] as `viewer-gtk` and `viewer-qt` do, and the
//! required methods a toolkit answers its own way leave a record in the window's [`Owing`] rather
//! than calling into the caller.
//!
//! # Records rather than callbacks
//!
//! RFC 0010 section 3.2 proposed a table of C function pointers the host fills. ADR 0247 refused
//! callbacks for this ABI on the ground that a caller answering one could call back into the
//! viewer while it is borrowed, and that ground holds here twice over: a `say` called from inside
//! [`NativeWindow::drain`] is a moment `&mut Window` is held, and in C# a callback that throws ends
//! the process. So each required method owes a record, and the caller takes the batch after the
//! entry point returns — the shape `viewer-qt` already has with its update flags, for the same
//! reason: Rust never calls into the toolkit (ADR 2088, RFC 0010 section 3.2a).
//!
//! # What the window does and what it hands back
//!
//! The window opens its document on a thread of its own and joins it at the first resize, draws
//! every page on the drawing thread, and asks to be looked at again on a tick whose interval it
//! states; a key goes through `viewer_host::keys` as every window's does, and the acts the shared
//! trait can carry out it carries out. What only a toolkit can do — the find bar, the panel, the
//! file chooser — comes back as the `QUORRA_ACT_*` [`crate::ActKind`] names, as
//! `quorra_key_press` hands it back. The pointer, Control and the wheel (`wheel`, ADR 2152), the
//! find bar's search and the strip of open documents are the window's too, and the panels' rows,
//! the controls placed over the page and the marks over it are read and committed through it
//! (`shown`, ADR 2104). The three requests a toolkit answers with a dialogue — ISO 19005's
//! chooser, a script's question and a print let through — are records the caller answers, the
//! window asking each as every window asks it (ADR 2121).

mod about;
#[cfg(test)]
mod about_tests;
mod accessible;
#[cfg(test)]
mod accessible_tests;
#[cfg(test)]
mod activated_tests;
mod annotating;
#[cfg(test)]
mod annotating_tests;
#[cfg(test)]
mod answered_for_tests;
#[cfg(test)]
mod archive_tests;
mod arranging;
#[cfg(test)]
mod arranging_tests;
#[cfg(test)]
mod asker_tests;
#[cfg(test)]
mod blackout_tests;
#[cfg(test)]
mod certified_tests;
mod changes;
#[cfg(test)]
mod changes_tests;
mod choosing;
#[cfg(test)]
mod choosing_tests;
mod chrome;
#[cfg(test)]
mod chrome_tests;
#[cfg(test)]
mod closing_tests;
mod commands;
mod commenting;
#[cfg(test)]
mod commenting_tests;
mod context_menu;
#[cfg(test)]
mod context_menu_tests;
#[cfg(test)]
mod document_acts_tests;
pub(crate) mod errands;
#[cfg(test)]
mod errands_tests;
mod finding;
#[cfg(test)]
mod finding_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod in_order_tests;
#[cfg(test)]
mod kept_pixels_tests;
mod kept_settings;
#[cfg(test)]
mod kept_settings_tests;
mod lists;
#[cfg(test)]
mod lists_tests;
#[cfg(test)]
mod made_again_tests;
mod message_line;
#[cfg(test)]
mod message_line_tests;
mod noting;
#[cfg(test)]
mod noting_tests;
mod opening;
#[cfg(test)]
mod opening_tests;
mod owed;
#[cfg(test)]
mod panels_tests;
#[cfg(test)]
mod picture_tests;
mod pictures;
mod placement;
#[cfg(test)]
mod preferences_tests;
#[cfg(test)]
mod print_losses_tests;
mod printing;
#[cfg(test)]
mod printing_tests;
#[cfg(test)]
mod question_tests;
mod repainted;
#[cfg(test)]
mod replaced_file_tests;
mod restrictions;
#[cfg(test)]
mod revocation_tests;
#[cfg(test)]
mod search_tests;
mod shown;
#[cfg(test)]
mod signature_report_tests;
mod signatures;
#[cfg(test)]
mod signatures_tests;
mod smaller;
#[cfg(test)]
mod smaller_tests;
#[cfg(test)]
mod trusted_list_tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod twin_forms_tests;
#[cfg(test)]
mod typing_tests;
mod waiting;
#[cfg(test)]
mod warning_tests;
mod wheel;
/// The check a test makes before it spawns another package's worker program (trap 10, ADR 4750).
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

use std::collections::VecDeque;
use std::path::Path;

use pdf_model::view::WidgetAppearances;
use viewer_core::{Answer, Command, DocumentId, Event, Query};
use viewer_host::PresentationPump as _;
use viewer_host::message_line::room;
use viewer_host::native_window::{
    Asked, DOCUMENT, FirstSize, GivesBack, Launch, NativeWindow, Refusals, Showing, Sizing,
    WindowState,
};
use viewer_host::trace::{Topic, Trace};

pub use accessible::{
    Accessible, AccessibleActKind, AccessibleElement, AccessibleTextKind, AccessibleUnitKind,
};
pub use choosing::{CameKind, Chosen};
pub use chrome::WindowChrome;
pub use commenting::{
    Comment, CommentAct, CommentActKind, CommentTextKind, Comments, CommentsTextKind, Run,
};
pub use context_menu::AskedKind;
pub use errands::{ErrandTextKind, HAND_GOES_ON, HAND_SENDS, HAND_SHOWS, WorkKind};
pub use finding::{FindBarTextKind, FindTextKind, Finds, FindsTextKind, FoundRow};
pub(crate) use lists::HoldsSettings;
pub use lists::{AskedList, ListTextKind, Listed, ListedKind};
pub use message_line::{MessageKind, MessageTextKind, NoticeTextKind, Notices, Said};
pub use noting::{BarKind, BoxButtonKind, BoxTextKind, NoteBox};
pub use owed::{OwedKind, Owing};
pub use pictures::PictureInfo;
pub use placement::{WindowExtents, WindowPlacement};
pub use printing::{PrintDocument, PrintWishes, pages_named};
pub use repainted::Repainted;
pub use signatures::{Signatures, SignaturesLine, SignaturesLineKind, SignaturesTextKind};
pub use smaller::{Smaller, SmallerRow, SmallerTextKind};
pub use wheel::WheelKind;

use crate::keyboard::ActKind;
use crate::status::Status;
use owed::Owed;

/// The C window's part of the sizes a window takes: its first is a resize. Table 147's
/// `/FitWindow` and `/CenterWindow` are owed to the caller as `QUORRA_OWED_PLACE`, answered by
/// `quorra_window_place` on the window's own extents (ADRs 1429, 2172, 2308).
const SIZING: Sizing = Sizing {
    first: FirstSize::Resize,
};

/// A granted print [`viewer_host::printing::hold`] put to the person, kept until the answer: what
/// the `PRINT` record would carry, and what a "Do not" says (ADR 4829).
#[derive(Debug)]
struct HeldPrint {
    /// The number its question was owed under, which the answer names back (ADR 9741).
    number: u64,
    /// The document's page count, which the record carries.
    pages: usize,
    /// The fidelity the core granted (ADR 1180).
    fidelity: viewer_core::Fidelity,
    /// Whether §12.2's `/Enforce` holds the print scaling (ADR 2840).
    scaling_held: bool,
    /// The sentence a "Do not" says, which names every loss.
    declined: String,
    /// Every loss, a line each, for the caller's list under the question (ADR 10656).
    each: String,
}

/// A granted print whose pages the viewer has not answered for yet, so that nobody knows what it would
/// leave out: held again at each [`Window::tick`] (ADR 10459).
#[derive(Debug, Clone, Copy)]
struct UncountedPrint {
    /// The document's page count.
    pages: usize,
    /// The fidelity the core granted (ADR 1180).
    fidelity: viewer_core::Fidelity,
    /// Whether §12.2's `/Enforce` holds the print scaling (ADR 2840).
    scaling_held: bool,
}

/// One native window's toolkit-free half, and the whole of what a `quorra_window *` points at.
///
/// A plain struct with no interior mutability, for [`crate::Session`]'s reason: C owns it, every
/// entry point takes it as `*mut`, and nothing in this module calls back into the caller, so no
/// second borrow can begin while one is held.
#[derive(Debug)]
pub struct Window {
    /// The half every native window shares (ADR 1920).
    pub(crate) state: WindowState,
    /// What this window owes its host since the host last took it.
    owing: Owing,
    /// Device pixels per logical pixel, from the last resize.
    scale: f32,
    /// The sentence the status line now says.
    status: String,
    /// The one question at the *ask* level that is waiting for its answer, by the number it was
    /// owed under: the next is owed once this one is answered, and an answer to another number
    /// finds nothing here (ADR 9741).
    question: Option<(u64, Asked)>,
    /// How many questions this window has owed, which numbers the next.
    questions_owed: u64,
    /// A granted print held on its losses at the *ask* level, waiting for the answer before its
    /// `PRINT` record is owed (ADR 4829); `None` while no such question is out.
    print_question: Option<HeldPrint>,
    /// What the print standing has settled, `None` while none was let through (ADR 11757).
    print_let_through: Option<printing::LetThrough>,
    /// A granted print waiting for its count, `None` once it is counted or over.
    print_uncounted: Option<UncountedPrint>,
    /// Which document §7.6.4.1's prompt now out is about; `None` while no prompt is out, so that a
    /// password nobody asked for opens nothing.
    prompting: Option<DocumentId>,
    /// Whether the next document waiting may open once the call now running returns.
    arrival_due: bool,
    /// When the presentation pump wants its next turn, as the last entry point left it: the
    /// interval is a pull through `&self`, so the wait is asked where the window may change
    /// (ADR 2300).
    presentation_at: Option<std::time::Instant>,
    /// The frame of a transition in flight, which the page area shows in place of the pages.
    playing: Option<viewer_core::PagePixels>,
    /// How many of a clip's pictures this window has taken, so that a new one is told apart from
    /// the last where it shows at the same place (ADR 3578).
    picture_count: u64,
    /// Whether the bar of a document still opening past `WARN` has been said, which it is once.
    bar_said: bool,
    /// The controls and popups the caller was last told of (ADR 2104).
    shown: shown::Shown,
    /// The errand this window was opened for without a page on the screen, until its document is there.
    begins: Option<viewer_host::errand::Errand>,
    /// ISO 19005's chooser while it is out, answered once by [`Self::archive`] (ADR 2121).
    choosing: Option<viewer_host::archiving::Choosing>,
    /// What the copy is whose place the caller was asked for, `None` where the place is a plain
    /// copy's (ADRs 11330, 11375).
    copying: Option<viewer_host::clean::Copying>,
    /// The next step of *Save a Copy for Certain People…*, of the document it is asked of, until the caller
    /// reads it.
    next_list: Option<(
        viewer_host::native_window::Sitting,
        viewer_host::list_dialogue::ListOf,
    )>,
    /// A script's question while it is out, and when the window last looked for its withdrawal:
    /// answered once by [`Self::answer_script`], or withdrawn by the core past its wait (ADR 1643).
    script: Option<(DocumentId, viewer_core::ScriptQuestion, std::time::Instant)>,
    /// Each file in a directory the reader named that is not an anchor or not a target document,
    /// sent by the opening thread and said at the next [`Self::take_owed`] (trap 5, ADR 2156).
    refused: std::sync::mpsc::Receiver<String>,
    /// What Control and the wheel have travelled and not yet spent on a step (ADR 2152).
    zoom_wheel: viewer_host::ZoomWheel,
    /// The keys the core was last told the window holds, so that a pointer moving with none
    /// changed tells it nothing (ADR 2732).
    keys_told: pdf_model::view::Keys,
    /// What the caller's tools last showed (ADR 11173).
    pub(crate) look: Option<viewer_host::tools::Look>,
    /// The menu under the pointer that is open, or was closed with nothing chosen (ADR 11232).
    context_menu: Option<viewer_host::context_menu::Opened>,
    /// The words being marked, which a bar is to come for (ADR 11421).
    marking: noting::Marking,
    /// What the caller has of the list of comments.
    commenting: commenting::Commenting,
    /// What the caller has of the list of finds.
    listing: finding::Listing,
    /// Why what was typed last into the page's or the size's field meant nothing; empty where it
    /// did.
    typed_wrong: String,
    /// The line above the page (ADR 11272).
    line: message_line::Line,
    /// Where the workers are heard, of a window whose documents they read
    /// ([`Stated::confined`](crate::Stated::confined)).
    bell: Option<waiting::Bell>,
    /// How many commands that can change what an assistive technology is told were carried out.
    told_changes: u64,
    /// While set, the window takes in nothing its threads have finished, so a turn's read stays out
    /// however soon it ends: a test holds the read open here, at something it owns, rather than
    /// racing it (ADR 2437).
    #[cfg(test)]
    holding: bool,
}

impl Window {
    /// Reads `path`'s bytes from disk and starts opening the document on a thread of its own,
    /// under what `words` states — the levels and policies, and the reader's other words: the
    /// anchors, the target documents, who is reading, the conversion the archive key asks for.
    /// `viewer_host::policy::Words`' defaults where a host stated none, as a window with no command
    /// line holds them (ADRs 2120, 2156).
    ///
    /// **Nothing is drawn until the first [`Self::resize`]**, which joins the open: the viewport
    /// decides the resolution page one is drawn at, which is `viewer-qt`'s shape and the reason
    /// the two launch timelines measure one thing (ADR 1539).
    ///
    /// # Errors
    ///
    /// [`Status::Unreadable`] where the file cannot be opened.
    pub fn open(
        path: &Path,
        fragment: Option<String>,
        words: viewer_host::policy::Words,
    ) -> Result<Self, Status> {
        // The host plays: every clip is judged for the hand-off and given to it (ADR 3408).
        Self::open_hearing(path, fragment, words, viewer_host::sound::Hearing::HandsOn)
    }

    /// [`Self::open`], its clips played by `hearing`'s player: the host's opener
    /// ([`viewer_host::sound::Hearing::HandsOn`]), or this program's, which shows a clip's
    /// pictures through [`Self::picture`] where `hearing` says so (ADR 3578).
    ///
    /// # Errors
    ///
    /// [`Status::Unreadable`] where the file cannot be opened.
    pub fn open_hearing(
        path: &Path,
        fragment: Option<String>,
        words: viewer_host::policy::Words,
        hearing: viewer_host::sound::Hearing,
    ) -> Result<Self, Status> {
        let (settings, reader) = words.into_parts();
        let bytes = pdf_syntax::FileBytes::on_disk(path).map_err(|_| Status::Unreadable)?;
        let (refusing, refused) = std::sync::mpsc::channel();
        let launch = Launch::start(
            bytes,
            fragment,
            WidgetAppearances::Delegated,
            settings,
            reader,
            Refusals::Sent(refusing),
            hearing,
        );
        let mut state = launch.state(path, Trace::off(std::time::Instant::now()));
        // What is done with a file is the caller's, and it says what it can (`errands`).
        state.endings =
            viewer_host::errand::ending::Endings::with(viewer_host::errand::hands::Hands::NONE);
        let mut tools = crate::RibbonState::first();
        // The person's own form, where they stated one or their settings hold one.
        tools.form = state.look.tools.unwrap_or(tools.form); // not a repair: nothing was said.
        state.tools = tools;
        Ok(Self {
            state,
            owing: Owing::default(),
            scale: 1.0,
            status: String::new(),
            question: None,
            questions_owed: 0,
            print_question: None,
            print_uncounted: None,
            print_let_through: None,
            prompting: None,
            keys_told: pdf_model::view::Keys::default(),
            arrival_due: false,
            presentation_at: None,
            playing: None,
            picture_count: 0,
            bar_said: false,
            shown: shown::Shown::default(),
            begins: None,
            choosing: None,
            copying: None,
            next_list: None,
            script: None,
            zoom_wheel: viewer_host::ZoomWheel::default(),
            refused,
            look: None,
            typed_wrong: String::new(),
            line: message_line::Line::default(),
            told_changes: 0,
            bell: None,
            context_menu: None,
            marking: noting::Marking::default(),
            commenting: commenting::Commenting::default(),
            listing: finding::Listing::default(),
            #[cfg(test)]
            holding: false,
        })
    }

    /// [`Self::open_hearing`] under everything `settings` states, keeping what the person changes where
    /// they say so (ADR 11275).
    ///
    /// # Errors
    ///
    /// [`Status::Unreadable`] where the file cannot be opened, and [`Status::NoWorker`] where a worker was
    /// to read it and is not there.
    pub fn open_under(
        path: &Path,
        fragment: Option<String>,
        settings: &crate::Stated,
    ) -> Result<Self, Status> {
        let mut words = settings.words();
        let mut bell = None;
        if let Some(workers) = settings.workers() {
            crate::confining::a_worker_to_start()?;
            let (side, its) = waiting::Bell::of(workers);
            words.read_by(side);
            bell = Some(its);
        }
        let mut window = Self::open_hearing(path, fragment, words, settings.hearing())?;
        window.bell = bell;
        window.state.keeper = settings.keeper();
        window.state.shelf = window.state.keeper.shelf(CODEC);
        window.state.files = window.state.keeper.files();
        Ok(window)
    }

    /// Everything owed since the last call, leaving nothing owed.
    #[must_use]
    pub fn take_owed(&mut self) -> Owing {
        while let Ok(refusal) = self.refused.try_recv() {
            self.say(&refusal);
        }
        self.owing.take()
    }

    /// The title bar's text as it now stands: the name, the caption and the notes every window's
    /// title carries after them ([`WindowState::title_notes`]), so a C caller that cannot move its
    /// window sees the centre it was not given as the toolkits' windows show it (ADR 2328).
    #[must_use]
    pub fn title(&self) -> String {
        let mark = if self.state.showing.dirty { "• " } else { "" };
        let notes = self.state.title_notes();
        if self.state.showing.caption.is_empty() {
            return format!("{mark}{}{notes}", self.named());
        }
        format!(
            "{mark}{} — {}{notes}",
            self.named(),
            self.state.showing.caption
        )
    }

    /// The status line's sentence as it now stands.
    #[must_use]
    pub fn status(&self) -> &str {
        &self.status
    }

    /// The viewport changed size, in device pixels; the first resize joins the open.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange64`] for an empty viewport or a scale that is not a finite positive
    /// number, and nothing changes.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) -> Result<(), Status> {
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0.0 {
            return Err(Status::OutOfRange64);
        }
        if (width, height) != self.state.viewport {
            self.put_the_bar_away();
        }
        self.scale = scale;
        // The caller's tick looks at a document still opening, so nothing is armed for it here.
        let _ = self.sized(width, height, scale, SIZING);
        self.scroll_on_with_the_line();
        self.settle();
        Ok(())
    }

    /// One look at everything running beside the window: the document still opening, a server's
    /// answer, the outline read beside page one, and the pages drawn — answered, and drawn again
    /// where anything landed.
    ///
    /// **A look that finds nothing owes nothing**, which is `viewer-qt`'s `drawing_pump` answer:
    /// a page being drawn is looked at about a thousand times a second.
    pub fn tick(&mut self) {
        if self.state.awaiting.is_some() {
            self.mind_the_opening();
        }
        self.take_the_answers();
        self.take_the_preparation();
        if let Some(print) = self.print_uncounted.take() {
            self.hold_the_print(print, true);
        }
        self.look_for_the_withdrawal();
        // Annex O's search, one page per tick, as `viewer-qt`'s zero-length timer steps it.
        if let Some(step) = self.state.search_step() {
            self.dispatch(step);
        }
        let mut queue = VecDeque::new();
        // What is heard with no event in it is still an answer the picture is made out of.
        let heard = self.has_rung();
        if self.waits() {
            let _looks_again = self.mind_a_long_read();
        }
        #[cfg(not(test))]
        self.take_the_drawn(&mut queue);
        #[cfg(test)]
        if !self.holding {
            self.take_the_drawn(&mut queue);
        }
        if heard {
            self.takes_in_what_was_said(queue);
        } else if queue.is_empty() && self.state.due.is_empty() {
            if self.state.drawing.glimpsed() {
                self.repaint();
            }
        } else {
            self.drain(queue);
        }
        // §12.4.4's pump, at its own time: the tick also wakes for a page being drawn, and a
        // transition's frame is rasterised once a frame interval, not once a drawing poll.
        let now = std::time::Instant::now();
        if self.presentation_at.is_some_and(|at| at <= now)
            && let viewer_host::Turned::Frame(frame) = self.turn_the_presentation(now)
        {
            self.playing = frame.map(Into::into);
            self.repaint();
        }
        // A clip's next picture, which nothing but this tick looks for (ADR 3578).
        self.show_the_pictures();
        self.settle();
    }

    /// The refresh rate of the display the window is on, in millihertz, `0` where the platform
    /// states none: one refresh is how long a zoom command's old picture is kept (ADR 2510).
    pub fn refresh_is(&mut self, millihertz: u32) {
        self.state.hold.refresh_is(Some(millihertz));
    }

    /// The window was hidden or shown again: the presentation parks while nobody can see it, and
    /// the time it was hidden is not display time (ADR 2300).
    pub fn shown(&mut self, shown: bool) {
        if self.window_shown(shown, std::time::Instant::now()) && !shown && self.playing.is_some() {
            self.playing = None;
            self.repaint();
        }
        self.settle();
    }

    /// The caller's loop has nothing left to do: the page the reader comes to next is read on a thread
    /// of its own, and [`Self::tick`] takes it in when [`Self::interval`] says (ADR 4243). The
    /// toolkit windows do this at the end of their own pump; this window's pump is its caller's
    /// loop, so the caller says when it rests.
    pub fn idle(&mut self) {
        self.read_ahead_at_rest();
    }

    /// When the window wants [`Self::tick`] again, in milliseconds, or `None` while nothing beside
    /// it is running — so a window showing a drawn page wakes for it exactly never.
    #[must_use]
    pub fn interval(&self) -> Option<u32> {
        let looking = self.state.answers_interval();
        let mut interval = match (self.state.drawing_interval(), looking) {
            (Some(drawing), Some(looking)) => Some(drawing.min(looking)),
            (drawing, looking) => drawing.or(looking),
        };
        if self.state.preparing.is_some() {
            let poll = viewer_host::drawing::POLL;
            interval = Some(interval.map_or(poll, |interval| interval.min(poll)));
        }
        if self.waits() {
            let poll = viewer_host::drawing::POLL;
            interval = Some(interval.map_or(poll, |interval| interval.min(poll)));
        }
        if self.state.awaiting.is_some() {
            let tick = viewer_host::loading::TICK;
            interval = Some(interval.map_or(tick, |interval| interval.min(tick)));
        }
        if self.print_uncounted.is_some() {
            let poll = viewer_host::printing::POLL;
            interval = Some(interval.map_or(poll, |interval| interval.min(poll)));
        }
        // A script's question wakes the window once its wait has passed, to have it withdrawn
        // (ADR 1643): `viewer-gtk`'s one timeout, as an interval.
        if let Some((.., looked)) = self.script.as_ref() {
            let left = viewer_host::script_asks::wake_after().saturating_sub(looked.elapsed());
            interval = Some(interval.map_or(left, |interval| interval.min(left)));
        }
        // §12.4.4's pump: a presentation's clock, a transition's frames, a script's timers.
        if let Some(at) = self.presentation_at {
            let left = at.saturating_duration_since(std::time::Instant::now());
            interval = Some(interval.map_or(left, |interval| interval.min(left)));
        }
        // A clip's next picture, or the decoding thread's queue while it has queued nothing.
        if let Some(left) = self.picture_wait() {
            interval = Some(interval.map_or(left, |interval| interval.min(left)));
        }
        // A line above the page that says what was done goes by itself.
        if let Some(at) = self.line.again {
            let left = at.saturating_duration_since(std::time::Instant::now());
            interval = Some(interval.map_or(left, |interval| interval.min(left)));
        }
        if self.comments_want_a_look() {
            let look = viewer_host::comment_list::LOOK;
            interval = Some(interval.map_or(look, |interval| interval.min(look)));
        }
        if self.finds_want_a_look() {
            let look = viewer_host::find_list::LOOK;
            interval = Some(interval.map_or(look, |interval| interval.min(look)));
        }
        // A search with pages left takes its next page as soon as the caller's loop is idle.
        if self.state.search_step().is_some() {
            interval = Some(std::time::Duration::ZERO);
        }
        interval.map(|interval| u32::try_from(interval.as_millis()).unwrap_or(u32::MAX))
    }

    /// A key, already one of `viewer_host::Key`'s, with the platform's *command* modifier.
    ///
    /// Decided by `viewer_host::decide`, as `quorra_key_press` and the three windows decide it; the
    /// acts [`NativeWindow`] carries out
    /// alike for every window are carried out here, and the rest are handed back.
    pub fn press(&mut self, key: viewer_host::Key, held: viewer_host::Modifiers) -> (ActKind, f32) {
        // A tab's `exit` and `enter` read the keys held, which the press itself carries.
        self.keys(pdf_model::view::Keys {
            shift: held.shift,
            modifier: held.ctrl,
            arrows: false,
        });
        // A clip's pictures stop and resume with its sound, and a silent clip's pictures take the
        // key alone (ADR 3578, Qt's and GTK's rule).
        if matches!(key, viewer_host::Key::Escape) {
            let pictures = self.stop_the_pictures();
            if self.state.sounds.stop() || pictures {
                self.settle();
                return (ActKind::Nothing, 0.0);
            }
        }
        if matches!(key, viewer_host::Key::Space) {
            let pictures = self.resume_the_pictures();
            if self.state.sounds.resume() || pictures {
                self.settle();
                return (ActKind::Nothing, 0.0);
            }
        }
        // A synchronous sound or movie holds the reader until it ends: every other key is refused
        // and said, as the three toolkit windows refuse it (ADRs 3343, 3853).
        if let Some(held) = self.state.held() {
            self.say(held);
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        // Then the bar at the marked words, the box of a note and the tool: one step a press.
        if matches!(key, viewer_host::Key::Escape) {
            if self.key_at_the_bar(key, true) {
                return (ActKind::Nothing, 0.0);
            }
            if self.state.showing.noting.is_open() {
                self.note_box_leave();
                return (ActKind::Nothing, 0.0);
            }
        }
        // The tool in the hand takes Escape next, and the task's bar after it, one step a press; the
        // selection stays.
        if matches!(key, viewer_host::Key::Escape) && self.step_back() {
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        // Enter with the *Text Box* tool in the hand puts a box in the middle of the page (ADR 11313), and
        // the frame of *Black Out…* moves by the arrows (ADR 11410).
        if let Some(pointed) = viewer_host::annotating::tool_key(self, key, held) {
            self.after_the_gesture(pointed);
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        let plain = held == viewer_host::Modifiers::default();
        // The same with the *Note* tool puts a note there, whose box comes with it.
        if matches!(key, viewer_host::Key::Enter) && plain && viewer_host::noting::tool_by_key(self)
        {
            self.owe_what_moved();
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        if self.key_at_the_bar(key, plain) {
            return (ActKind::Nothing, 0.0);
        }
        // The page has the keyboard: a control the caller placed over it that has it keeps its own
        // keys, and does not pass them here.
        let page = viewer_host::Keyboard::Page;
        if self.keep_the_key(key, held, page) {
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        let answer = self.decide_the_key(key, held);
        self.settle();
        answer
    }

    /// What `key`, which reached the page, comes to as the viewer stands, done, or handed back.
    pub(super) fn decide_the_key(
        &mut self,
        key: viewer_host::Key,
        held: viewer_host::Modifiers,
    ) -> (ActKind, f32) {
        let page = viewer_host::Keyboard::Page;
        let mode = if self.state.presenting.full_screen() {
            viewer_host::Mode::Presenting
        } else {
            viewer_host::Mode::Reading
        };
        let waiting = self.waiting();
        match viewer_host::decide(
            crate::keyboard::SYSTEM,
            &self.state.viewer,
            key,
            held,
            mode,
            waiting,
            page,
        ) {
            viewer_host::Decided::NotYet => {
                self.keep_the_undecided(key, held);
                (ActKind::Nothing, 0.0)
            }
            decided => self.act_on(decided),
        }
    }

    /// What a press or a menu's row was decided to be, done, or handed back where it is the
    /// caller's.
    fn act_on(&mut self, decided: viewer_host::Decided) -> (ActKind, f32) {
        match decided {
            viewer_host::Decided::Activate { annotation, .. } => {
                self.dispatch(Command::Activate(annotation));
            }
            viewer_host::Decided::Comment(comment) => self.open_the_box_of(comment),
            viewer_host::Decided::Send(command) => {
                let command = self.state.showing.choice.aimed(command);
                // A save asked for now is beside the document, whatever became of a copy asked for
                // before it.
                if matches!(command, Command::Save) {
                    self.state.copy_to = None;
                }
                let marked = matches!(command, Command::Select(viewer_core::Selection::All));
                self.dispatch(command);
                if marked {
                    self.words_were_marked(viewer_host::marked_bar::By::TheKeyboard);
                }
            }
            viewer_host::Decided::Fill(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            // A drop-down's grant is owed to the caller, which displays the list
            // (`QUORRA_OWED_LIST_OPENS`, ADR 2791); a list box's options are on the page already.
            viewer_host::Decided::List { name, drops, .. } => {
                if drops {
                    self.dispatch(Command::OpeningList {
                        field: name.qualified,
                    });
                }
            }
            viewer_host::Decided::Say(sentence) => self.say(&sentence),
            viewer_host::Decided::NotYet => self.say(viewer_host::answering::NOT_ANSWERED_YET),
            viewer_host::Decided::Nothing => {}
            viewer_host::Decided::Window(act) => return self.window_act(act),
        }
        (ActKind::Nothing, 0.0)
    }

    /// The wheel or a scroll bar moved the view, in device pixels.
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        // A synchronous sound or movie holds the reader (ADRs 3343, 3853).
        if self.state.held().is_some() {
            return;
        }
        self.put_the_bar_away();
        self.dispatch(Command::Scroll { dx, dy });
        self.settle();
    }

    /// The wheel moved `by`, in device pixels, with the pointer at `at` in device pixels of the
    /// viewport: over an `/F 3` picture that overflows its rectangle the travel scrolls the part
    /// shown (ADR 3901), and otherwise it is [`Self::scroll`]. Answers whether it was the
    /// picture's.
    pub fn wheel(&mut self, by: (f32, f32), at: (f32, f32)) -> bool {
        if self.state.held().is_some() {
            return false;
        }
        if self.scroll_the_picture(at, by) {
            self.settle();
            return true;
        }
        self.scroll(by.0, by.1);
        false
    }

    /// Control and the wheel: whole zoom steps about `at`, the pointer in device pixels of the
    /// viewport, which is the point of the page that stays still, as it is in the three toolkit
    /// windows. Answers the steps taken, positive in.
    ///
    /// `travel` is the wheel turned away from the person in `unit`; `viewer_host::ZoomWheel`
    /// spends it and carries the fraction a high-resolution wheel leaves, so a gesture is counted
    /// as `viewer-gtk` and `viewer-qt` count it (ADRs 1118, 2152).
    pub fn wheel_zoom(&mut self, travel: f32, unit: WheelKind, at: (f32, f32)) -> i32 {
        if self.state.held().is_some() {
            return 0;
        }
        let steps = unit.steps(&mut self.zoom_wheel, travel);
        let zoom = if steps > 0 {
            viewer_core::Zoom::In
        } else {
            viewer_core::Zoom::Out
        };
        self.put_the_bar_away();
        for _ in 0..steps.unsigned_abs() {
            self.dispatch(Command::Zoom { zoom, at: Some(at) });
        }
        self.settle();
        steps
    }

    /// The pointer at `at`, in device pixels of the viewport, answering whether it is now over
    /// §12.5.6.5's activation region — the one cursor every window changes.
    ///
    /// §12.9's measuring takes a press before the text selection does, which is the one gesture it
    /// takes away (ADR 1191).
    pub fn pointer(&mut self, at: (f32, f32), action: viewer_core::PointerAction) -> bool {
        // A synchronous sound or movie holds the reader: a press is refused and said, and the rest
        // of a gesture it began goes nowhere (ADRs 3343, 3853).
        if let Some(held) = self.state.held() {
            if matches!(action, viewer_core::PointerAction::Pressed) {
                self.say(held);
            }
            return false;
        }
        // A press on a clip's controller bar is the bar's (ADR 3610): the page never sees it.
        if matches!(action, viewer_core::PointerAction::Pressed) && self.press_the_bar(at) {
            return false;
        }
        // §12.5.6.6's rectangle and §12.5.6.15's file take the press while one is armed, and a
        // press on a free text annotation goes back into it (ADRs 4148, 8430); `e`'s mode takes the
        // pointer whole, and nothing under it is a link to follow (ADR 8398).
        if self.annotate(at, action) {
            self.settle();
            return false;
        }
        if self.state.showing.measuring.is_on() {
            if matches!(action, viewer_core::PointerAction::Pressed) {
                self.measure(at);
                // A point put down is §12.9's traced path moved, a mark nothing dispatched draws.
                self.repaint();
            }
        } else {
            self.on_the_page(at, action);
        }
        let over = matches!(
            self.state.viewer.query(Query::LinkAt(at)),
            Answer::Link(true)
        );
        self.settle();
        over
    }

    /// An event of the pointer that is the page's: it may bring up the box of a comment, and mark words.
    fn on_the_page(&mut self, at: (f32, f32), action: viewer_core::PointerAction) {
        use viewer_core::PointerAction;
        let mut told = at;
        match action {
            PointerAction::Moved => self.the_pointer_leaves_the_bar(at),
            PointerAction::Released => told = viewer_host::noting::clicked(&mut self.state, at),
            PointerAction::Pressed => self.marking.pressed = Some(at),
            PointerAction::Dragged => {
                self.marking.pressed = self.marking.pressed.map(|_| at);
            }
        }
        // A press let go elsewhere than it was last heard of was dragged there, and a system that is busy
        // tells a caller of the two ends alone.
        let lifted = action == PointerAction::Released;
        let began = if lifted {
            self.marking.pressed.take()
        } else {
            None
        };
        if began.is_some_and(|heard| heard != at) {
            self.dispatch(Command::Pointer {
                at,
                action: PointerAction::Dragged,
            });
        }
        self.dispatch(Command::Pointer { at: told, action });
        if began.is_some() {
            self.words_were_marked(viewer_host::marked_bar::By::ThePointer(at));
        }
    }

    /// What the keyboard holds, told to the core where it changed since it was last told: a
    /// script reads Shift and the modifier at its event, an interactive form field's
    /// `event.shift` and `event.modifier` and an XFA field's `$event.shift` and `$event.modifier`,
    /// and whether an arrow key made a choice field's selection (ADRs 1762, 2732). The caller
    /// sends it before the pointer or key that raises an event, as every other window does.
    pub fn keys(&mut self, keys: pdf_model::view::Keys) {
        if keys == self.keys_told {
            return;
        }
        self.keys_told = keys;
        self.dispatch(Command::Keys(keys));
        self.settle();
    }

    /// Annex O's document-wide search for what the find bar holds, forwards or backwards; the
    /// pages after the first are read on the tick, one each (ADR 0250).
    pub fn find(&mut self, needle: &str, backward: bool) {
        needle.clone_into(&mut self.state.needle);
        NativeWindow::find(self, backward);
        self.settle();
    }

    /// The find bar closed: the search ends and its highlights go.
    pub fn find_stop(&mut self) {
        self.state.forget_the_searches();
        self.owing.owe(Owed::Finds);
        self.dispatch(Command::Find(viewer_core::Find::Stop));
        self.settle();
    }

    /// How many documents the window's strip holds, the one in front among them.
    #[must_use]
    pub fn document_count(&self) -> usize {
        self.state.documents.len()
    }

    /// What the strip calls the document at `index`, or `None` past the end.
    #[must_use]
    pub fn document_label(&self, index: usize) -> Option<&str> {
        self.state
            .documents
            .iter()
            .nth(index)
            .map(|(_, label)| label)
    }

    /// Where in the strip the document in front is.
    #[must_use]
    pub fn focused_document(&self) -> usize {
        self.state.documents.focused_index()
    }

    /// Brings the document at `index` in the strip to the front.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for an index the strip does not hold.
    pub fn choose_document(&mut self, index: usize) -> Result<(), Status> {
        let id = self
            .state
            .documents
            .id_at(index)
            .ok_or(Status::OutOfRange)?;
        // A print job is the document in front's, and the caller prints what the screen shows:
        // another tab brought forward mid-job would print the rest from the wrong document and
        // leave the printed one under §8.11.4.5's print state (review 2473-W01, ADR 4363).
        if id != self.state.documents.focused() {
            if self.holds_for_the_print() {
                return Ok(());
            }
            // The fields of the document left are finished with while the core has it in front
            // (ADR 9752).
            self.leave_the_fields();
            self.put_the_bar_away();
        }
        if self.take_the_front(id, false) {
            self.state.panels.owe_every();
            self.dispatch(Command::Focus(id));
        }
        self.settle();
        Ok(())
    }

    /// Opens the file at `path` beside the documents shown, in a tab of its own — a file chooser's
    /// answer — once the documents already waiting have opened ([`viewer_host::Arrivals`]).
    pub fn open_beside(&mut self, path: &Path) {
        self.state
            .arrivals
            .wait(viewer_host::Named::file(path.to_owned()), false);
        self.open_the_next();
        self.settle();
    }

    /// Opens the file at `path` in a tab behind the one in front, which stays there: the later of
    /// several files a person named at once, as every window opens its command line's.
    pub fn open_behind(&mut self, path: &Path) {
        self.state
            .arrivals
            .wait(viewer_host::Named::file(path.to_owned()), true);
        self.open_the_next();
        self.settle();
    }

    /// `named` open in tabs behind the one in front, from the next call on that settles the window: the
    /// first size it is told.
    pub(crate) fn waits_behind(&mut self, named: impl Iterator<Item = viewer_host::Named>) {
        for one in named {
            self.state.arrivals.wait(one, true);
            self.arrival_due = true;
        }
    }

    /// Closes the document in front and brings its neighbour forward, answering `true` where it
    /// was the last — closing the window, which is the caller's to do.
    ///
    /// Where the document holds work that is in no file nothing closes and a question is owed
    /// (ADR 10054): its yes closes the document, and the window as `Owed::Close`.
    pub fn close_document(&mut self) -> bool {
        // The document in front is the one printing while a job stands (ADR 4363).
        let last = !self.holds_for_the_print()
            && self.may_close(viewer_host::unsaved::Closing::Tab)
            && self.close_the_front();
        self.settle();
        last
    }

    /// The window's own close button: `true` where the caller may close it now, `false` where a
    /// document in any tab holds work that is in no file and a question is owed instead, whose yes
    /// is owed back as `Owed::Close` (ADR 10054).
    pub fn closing(&mut self) -> bool {
        let may = self.may_close(viewer_host::unsaved::Closing::Window);
        self.settle();
        may
    }

    /// [`Self::close_document`]'s act, whatever is unsaved.
    fn close_the_front(&mut self) -> bool {
        let closing = self.state.documents.focused();
        self.state.park_presentation(false);
        self.state.showing.departures = self.state.restrictions.document();
        match self.state.documents.close(closing, &mut self.state.showing) {
            viewer_host::Close::Last => {
                // The window goes with its last document, and its clip with it (ADR 3329).
                self.state.sounds.end();
                self.state.pictures.end();
                true
            }
            viewer_host::Close::Unknown => false,
            viewer_host::Close::Done { state, focused } => {
                // Its clip ends with it; another document's sounds on (ADR 3329).
                self.state.sounds.closed(closing);
                self.state.pictures.closed(closing);
                self.show_the_pictures();
                self.restore_document_presentation(false);
                self.state
                    .restrictions
                    .depart(self.state.showing.departures);
                let label = viewer_host::documents::label(&state.path);
                drop(state);
                self.state.kept.forget(closing);
                self.state.panels.owe_every();
                self.drain(VecDeque::from([
                    Command::Close(closing),
                    Command::Focus(focused),
                ]));
                self.retitle();
                self.owing.owe(Owed::Strip);
                self.say(&viewer_host::documents::closed(
                    &label,
                    self.state.documents.len(),
                ));
                false
            }
        }
    }

    /// §7.6.4.1: the person typed a password for `document`, or closed the prompt (`None`).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no prompt is out for that document.
    pub fn password(&mut self, document: u64, password: Option<String>) -> Result<(), Status> {
        let Some(prompted) = self.prompting.filter(|prompted| prompted.0 == document) else {
            return Err(Status::NoAnswer);
        };
        // Taken by the answer, so a prompt closed twice answers once.
        self.prompting = None;
        self.password_supplied(prompted, password.unwrap_or_default().into());
        self.settle();
        Ok(())
    }

    /// The person answered the question owed as `question` at the *ask* level, carried out as
    /// every window carries it out (ADR 2105); taking the question is what makes a dialogue closed
    /// twice answer once.
    ///
    /// **By number, because the next question is owed before this call returns** (ADR 9741): a
    /// dialogue answered twice — a click the toolkit delivered late — would otherwise spend its
    /// second answer on words the person has not read.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no question of that number is waiting.
    pub fn answer_question(&mut self, question: u64, proceed: bool) -> Result<(), Status> {
        if let Some((_, about)) = self.question.take_if(|(number, _)| *number == question) {
            NativeWindow::answer_the_question(self, about, proceed);
        } else {
            let held = self
                .print_question
                .take_if(|held| held.number == question)
                .ok_or(Status::NoAnswer)?;
            if proceed {
                self.owe_the_print(held.pages, held.fidelity, held.scaling_held, true);
            } else {
                self.print_not_sent(&held.declined);
            }
            viewer_host::PresentationPump::put_up_what_was_held(self);
        }
        self.settle();
        Ok(())
    }

    /// The answer to the question numbered `question` by the button [`crate::QuestionLabelKind::Instead`]
    /// names. What the caller does next is handed back: [`ActKind::SaveCopy`] for the place of
    /// the copy that button is about, as after a list that asks for one.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no question of that number is waiting, and [`Status::WrongKind`] for
    /// one without that button.
    pub fn answer_question_instead(&mut self, question: u64) -> Result<ActKind, Status> {
        let held = self.question.as_ref();
        let (_, about) = held
            .filter(|(number, _)| *number == question)
            .ok_or(Status::NoAnswer)?;
        if about.subject().answers().instead.is_none() {
            return Err(Status::WrongKind);
        }
        let Some((_, about)) = self.question.take() else {
            return Err(Status::NoAnswer);
        };
        self.copying = None;
        NativeWindow::answer_the_question_instead(self, about);
        self.settle();
        Ok(if self.copying.is_some() {
            ActKind::SaveCopy
        } else {
            ActKind::Nothing
        })
    }

    /// [`Self::answer_question`] for whichever question is waiting, for a test about what an answer
    /// does rather than about which question it is for.
    #[cfg(test)]
    fn answer_what_waits(&mut self, proceed: bool) -> Result<(), Status> {
        let print = self.print_question.as_ref().map(|held| held.number);
        let shared = self.question.as_ref().map(|(number, _)| *number);
        let number = shared.or(print).ok_or(Status::NoAnswer)?;
        self.answer_question(number, proceed)
    }

    /// Owes `text` as the next question, in a dialogue called `title` whose buttons are `answers`,
    /// answering the number it is owed under.
    fn owe_a_question(
        &mut self,
        (title, answers): (&'static str, viewer_host::restriction::Answers),
        text: String,
    ) -> u64 {
        self.questions_owed = self.questions_owed.saturating_add(1);
        let number = self.questions_owed;
        self.owing.owe(Owed::Question {
            number,
            title,
            answers,
            text,
        });
        number
    }

    /// Every mark the print whose question waits would leave out, a line each; `None` where none waits.
    #[must_use]
    pub fn print_losses(&self) -> Option<&str> {
        self.print_question.as_ref().map(|held| held.each.as_str())
    }

    /// Lets go of the losses' question of a print that has ended, and of the count it waited for: a yes
    /// or a count that comes later would owe a `PRINT` for no standing job (ADR 4829). What waited
    /// behind the question is owed now.
    fn forget_the_print_question(&mut self) {
        self.print_uncounted = None;
        if self.print_question.take().is_some() {
            viewer_host::PresentationPump::put_up_what_was_held(self);
        }
    }

    /// The person chose in ISO 19005's chooser: the target and the profile at these indices, or —
    /// either negative — closed it having chosen nothing, which is said (ADR 1966). Taking the
    /// chooser is what makes a dialogue closed twice answer once.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no chooser is out, and [`Status::OutOfRange`] for an index past
    /// its lists, which leaves it out.
    pub fn archive(&mut self, target: i32, profile: i32) -> Result<(), Status> {
        let mut choosing = self.choosing.take().ok_or(Status::NoAnswer)?;
        let (Ok(target), Ok(profile)) = (usize::try_from(target), usize::try_from(profile)) else {
            self.say(viewer_host::archiving::NOT_CHOSEN);
            return Ok(());
        };
        if target >= choosing.targets().len() || profile >= choosing.profiles().len() {
            self.choosing = Some(choosing);
            return Err(Status::OutOfRange);
        }
        choosing.set_target(target);
        choosing.set_profile(profile);
        self.archive_chosen(choosing.chosen());
        self.settle();
        Ok(())
    }

    /// The target and the profile are chosen: the window keeps the choice for its life, says so, and asks
    /// for the conversion (ADR 1966) — of the file the chooser was put up over, and of none where another is
    /// shown by now (ADR 10348).
    fn archive_chosen(&mut self, asked: viewer_core::Archiving) {
        self.say(&viewer_host::archiving::remembered(&asked));
        self.state.archive = Some(asked.clone());
        let over = self.state.archive_over.take();
        if over.is_some_and(|over| {
            over.take(self, viewer_host::archiving::CHOSEN_FOR_ANOTHER)
                .is_none()
        }) {
            return;
        }
        self.dispatch(Command::Archive(asked));
    }

    /// The archive key: what was chosen before, or the chooser where nothing was. A caller that has the
    /// three steps answers the record by [`Self::archive_steps_open`].
    fn archive_or_offer(&mut self) {
        match viewer_host::archiving::pressed(self.state.archive.as_ref()) {
            viewer_host::archiving::Pressed::Convert(command) => {
                // Steps that were asked for and not granted are not what this key asks for.
                self.state.archive_steps_for = None;
                self.dispatch(command);
            }
            viewer_host::archiving::Pressed::Choose(_) => self.offer_to_archive(),
        }
    }

    /// The chooser of `quorra_window_archive`, over the file that is shown now: held, and owed as one record
    /// on the target and the profile it starts on. The lists are `quorra_archive_target`'s and
    /// `quorra_archive_profile`'s, which are the chooser's own (ADRs 1966, 2121).
    fn offer_to_archive(&mut self) {
        use viewer_host::archiving::{CHOOSING, CHOOSING_TITLE, Choosing};
        let choosing = Choosing::starting_on(self.state.archive.as_ref());
        self.state.archive_steps_for = None;
        self.state.archive_over = Some(viewer_host::OpenedOver::now(self, |_| ()));
        self.owing.owe(Owed::Archive {
            target: choosing.target_index(),
            profile: choosing.profile_index(),
            words: format!("{CHOOSING_TITLE}\n{CHOOSING}"),
        });
        self.choosing = Some(choosing);
    }

    /// The person answered the script question `document` asked, as `viewer-qt`'s dialogue answers
    /// it: said, then sent (ADR 1628).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no question from that document is out — a dialogue closed twice,
    /// or one whose question was withdrawn.
    pub fn answer_script(
        &mut self,
        document: u64,
        answer: viewer_core::ScriptAnswer,
    ) -> Result<(), Status> {
        let (asked, question, _) = self
            .script
            .take_if(|(asked, ..)| asked.0 == document)
            .ok_or(Status::NoAnswer)?;
        let password = matches!(
            question,
            viewer_core::ScriptQuestion::Response { password: true, .. }
        );
        self.say(&viewer_host::script_asks::answered(&answer, password));
        NativeWindow::answer_the_script(self, asked, answer);
        self.settle();
        Ok(())
    }

    /// Whether a standing print job holds a change of the document in front, said where it does
    /// (ADR 4363).
    fn holds_for_the_print(&mut self) -> bool {
        if self.state.printing.is_none() {
            return false;
        }
        self.say(viewer_host::printing::HELD);
        self.settle();
        true
    }

    /// The print the window owed a `PRINT` for is over, however it ended: §8.11.4.5's groups
    /// revert and the pages go back to the screen's reading (`Printing::Finish`, as the toolkit
    /// windows end theirs).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no print is standing.
    pub fn print_finish(&mut self) -> Result<(), Status> {
        if self.state.printing.is_none() {
            return Err(Status::NoAnswer);
        }
        self.finish_the_print();
        self.forget_the_print_question();
        // An arrival that waited for the job opens now (ADR 4363).
        self.open_the_next();
        self.settle();
        Ok(())
    }

    /// A tick of no time once a script's question has waited past its wait, after which the core
    /// withdraws a question nobody answered; looked for again a wait later, so a runner that has
    /// not withdrawn it yet is not asked on every tick.
    fn look_for_the_withdrawal(&mut self) {
        let due = self.script.as_mut().is_some_and(|(.., looked)| {
            let due = looked.elapsed() >= viewer_host::script_asks::wake_after();
            if due {
                *looked = std::time::Instant::now();
            }
            due
        });
        if due {
            self.dispatch(Command::Tick { millis: 0 });
        }
    }

    /// The caller put the page area on the screen: the launch's first frame is counted from the
    /// first of these that shows a page, and the documents waiting behind it may start then and
    /// not one moment sooner (`CLAUDE.md` section 2).
    pub fn presented(&mut self) {
        if self.state.presented {
            return;
        }
        let shows = self.state.oversized.shows(self.state.documents.focused())
            || matches!(self.state.viewer.query(Query::Frame), Answer::Frame(frames) if !frames.is_empty());
        if shows {
            self.state.presented = true;
            self.state.read_look = None;
            self.state.trace.say(
                Topic::Launch,
                format_args!(
                    "first frame on the screen at {:?}",
                    self.state.trace.since_start()
                ),
            );
            self.first_frame_shown();
            self.later_open_the_next();
            self.settle();
        }
    }

    /// How many pictures the page area shows now.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames().len()
    }

    /// Where one picture goes and how large it is shown: the raster's facts with its origin where
    /// the window shows it, and the extent it is shown at, which differs from the raster's for a
    /// frame from before a zoom (ADR 1843).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for an index the page area does not show.
    pub fn frame(&self, index: usize) -> Result<(crate::FrameInfo, (u32, u32)), Status> {
        let frames = self.frames();
        let placed = frames.get(index).ok_or(Status::NoAnswer)?;
        let raster = placed.frame.raster;
        Ok((
            crate::FrameInfo {
                page: placed.frame.page,
                width: raster.width,
                height: raster.height,
                format: raster.format,
                bytes: raster.data.len(),
                origin: placed.shown_at(),
            },
            placed.extent,
        ))
    }

    /// Copies one picture's pixels into a buffer the caller owns, the one copy tier 1 costs.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for an index the page area does not show, and
    /// [`Status::BufferTooSmall`] where `into` is shorter than the picture, writing nothing.
    pub fn frame_copy(&self, index: usize, into: &mut [u8]) -> Result<usize, Status> {
        let data = self.frame_pixels(index)?;
        let room = into.get_mut(..data.len()).ok_or(Status::BufferTooSmall)?;
        room.copy_from_slice(data);
        Ok(data.len())
    }

    /// One picture's pixels, which [`Self::frame_copy`] copies: the C entry point asks for them so
    /// that it builds a slice over the caller's buffer only at their length.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] for an index the page area does not show.
    pub fn frame_pixels(&self, index: usize) -> Result<&[u8], Status> {
        let frames = self.frames();
        let raster = frames.get(index).ok_or(Status::NoAnswer)?.frame.raster;
        Ok(&raster.data)
    }

    /// The pictures the page area shows: the viewer's frames, a page still being drawn as it
    /// stands, a frame from before a zoom scaled to where the page is now, and a page with no frame
    /// shown from its retained picture — the rules `viewer-gtk` and `viewer-qt` paint by (ADRs
    /// 1825, 1843, 1866, 1867, 1930).
    fn frames(&self) -> Vec<viewer_host::stand_in::Placed<'_>> {
        // A transition in flight is the whole viewport, and the pages behind it are its faces.
        if let Some(raster) = self.playing.as_ref() {
            // The page the effect moves to, whose frame the transition's last one becomes.
            let page = match self.state.viewer.query(Query::CurrentPage) {
                Answer::Page { index, .. } => index,
                _ => 0,
            };
            return vec![viewer_host::stand_in::Placed {
                frame: viewer_core::FrameView {
                    page,
                    raster,
                    origin: (0.0, 0.0),
                },
                extent: (raster.width, raster.height),
                retained: false,
                held: false,
            }];
        }
        let geometry = |page| match self.state.viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some(geometry),
            _ => None,
        };
        let focused = self.state.documents.focused();
        let frames = match self.state.viewer.query(Query::Frame) {
            Answer::Frame(frames) => frames,
            _ => Vec::new(),
        };
        if frames.is_empty()
            && !self.state.oversized.shows(focused)
            && self.state.drawing.partial().is_none()
            && (self.state.anticipated.is_some() || self.state.drawing_interval().is_some())
            && let Some(look) = self.state.read_look.as_ref()
        {
            return vec![look.placed(geometry)];
        }
        self.state.oversized.place(
            self.state.retained.fill(
                self.state.hold.placed(
                    std::time::Instant::now(),
                    focused,
                    viewer_host::drawing::over_frames(
                        frames,
                        self.state.drawing.partial(),
                        focused,
                        geometry,
                    ),
                    geometry,
                ),
                focused,
                geometry,
            ),
            self.state.drawing.partial(),
            focused,
            geometry,
            self.state.viewport,
        )
    }

    /// What every entry point does before it returns: the next document waiting starts, once the
    /// call that made it due has finished, which is `viewer-qt`'s flag read on the next drain, and
    /// while a scroll goes on the page it moves toward is read, because a caller's loop that is
    /// scrolling is not idle ([`Self::idle`], ADR 10246).
    fn settle(&mut self) {
        self.wait_for_the_worker();
        while std::mem::take(&mut self.arrival_due) {
            self.open_the_next();
        }
        if self.state.viewer.is_scrolling() {
            self.read_ahead_at_rest();
        }
        self.begin_what_is_due();
        self.look_at_the_comments();
        self.look_at_the_finds();
        self.ask_what_the_front_owes();
        let now = std::time::Instant::now();
        self.look_at_the_line(now);
        self.presentation_at = self
            .presentation_wait(now)
            .and_then(|wait| now.checked_add(wait));
    }

    /// *Go to Page…*, whose field is the caller's. Tools the person hid come back for it; those the document
    /// hid do not, which is said here so that no caller finds out by itself (ADR 11312).
    fn asks_for_a_page(&mut self, act: viewer_host::WindowAct) -> (ActKind, f32) {
        self.state.tools.hidden = false;
        if self.state.presenting.chrome().tool_bar {
            return ActKind::of(act);
        }
        self.say(viewer_host::tools::NO_PAGE_FIELD);
        (ActKind::Nothing, 0.0)
    }

    /// The half of the key table that is a window's rather than a message: carried out where the
    /// shared trait carries it out for every window, and handed back where it is a toolkit's.
    ///
    /// Matched exhaustively, so that a binding added to `viewer_host::keys` fails to compile here
    /// as it does in the three windows.
    fn window_act(&mut self, act: viewer_host::WindowAct) -> (ActKind, f32) {
        use viewer_host::WindowAct;
        match act {
            WindowAct::ScrollBy(by) => self.dispatch(viewer_host::scroll_by(by, self.scale)),
            WindowAct::Copy => self.copy_selection(),
            WindowAct::Measure => {
                let on = self.state.showing.measuring.toggle();
                self.say(&viewer_host::measuring::switched(on));
                // The mode ended takes the traced path with it (ADR 2168).
                self.repaint();
            }
            WindowAct::Separations => {
                self.state.separations = !self.state.separations;
                self.dispatch(Command::Separations(self.state.separations));
                self.say(&viewer_host::separations_note(self.state.separations));
            }
            WindowAct::Guidelines => {
                self.state.guidelines = !self.state.guidelines;
                self.dispatch(Command::Guidelines(self.state.guidelines));
                self.say(&viewer_host::guidelines_note(self.state.guidelines));
            }
            WindowAct::NextLayout => {
                self.lay_out(viewer_host::next_layout(self.state.showing.layout));
            }
            WindowAct::Layout(layout) => self.lay_out(layout),
            // With nothing typed there is nothing to look for again, so the caller's bar asks what.
            WindowAct::FindAgain { .. } if self.state.needle.is_empty() => {
                return ActKind::of(WindowAct::Find);
            }
            WindowAct::FindAgain { backward } => NativeWindow::find(self, backward),
            // §7.6.4.2's bit 3, decided as the three windows decide it, and the grant comes back
            // as a `PRINT` record (ADRs 1180, 2121, 2157).
            WindowAct::Print => match viewer_host::print_key(viewer_host::Printer::Preview {
                standing: self.state.printing.is_some(),
            }) {
                viewer_host::PrintKey::Ask(command) => self.dispatch(command),
                viewer_host::PrintKey::End(said) => {
                    self.finish_the_print();
                    self.forget_the_print_question();
                    self.say(said);
                    self.open_the_next();
                }
            },
            WindowAct::Archive => self.archive_or_offer(),
            WindowAct::ChooseArchive => self.offer_to_archive(),
            WindowAct::Preferences => self.offer_preferences(),
            WindowAct::AbortDrawing => self.stop_the_long_draw(),
            WindowAct::StopArchive => self.stop_archiving(),
            // The level, the question and the refresh's thread are the shared trait's, so the
            // caller is owed a question or a sentence and never the act (ADR 2886).
            WindowAct::TrustedLists => self.fetch_trusted_lists(),
            // The same shared trait's, and the save the core's, whose file comes back as every
            // save's does (ADR 4216).
            WindowAct::FetchRevocation => self.fetch_revocation(),
            WindowAct::SaveRevocation => self.save_revocation(),
            WindowAct::SignedRevision => self.show_signed_revision(),
            // What `w` sends is what this page's controls measured, so the window carries it out
            // from the caller's last measure, as `viewer-qt` does from its own (ADR 2169).
            WindowAct::FitControls => self.fit_the_controls(),
            // An annotation already on the page is held, moved, resized and deleted by
            // `viewer_host::Annotating`'s gesture, carried out here (ADR 8398).
            WindowAct::Arrange => self.toggle_arranging(),
            // §12.5.6.6's rectangle, drawn by the same gesture; the editor is owed (ADR 8430).
            WindowAct::FreeText => self.toggle_free_text(),
            WindowAct::DeleteHeld => self.delete_held(),
            // The list alone is the caller's to put up; it asks for it with [`Self::list_of`].
            WindowAct::Remembered(viewer_host::remembered::Wants::List) => {
                return ActKind::of(act);
            }
            WindowAct::BlackOut(act) => self.black_out(act),
            WindowAct::Note | WindowAct::InTheBox(_) | WindowAct::Decide(_) => self.note_act(act),
            WindowAct::SignatureLayer
            | WindowAct::IsThisSigned
            | WindowAct::AsSigned(_)
            | WindowAct::ChangedPlace { .. } => self.about_the_signatures(act),
            // A toolkit's: a widget shown, a dialogue opened, a tab strip's order, a window put
            // full screen — handed back as `quorra_key_press` hands them back.
            WindowAct::Present | WindowAct::LeaveFullScreen => {
                self.presentation(matches!(act, WindowAct::LeaveFullScreen));
                return ActKind::of(act);
            }
            WindowAct::GoToPage => return self.asks_for_a_page(act),
            WindowAct::ChoosePages(which) => {
                // The range is asked by `quorra_window_list_read`, which makes its list itself.
                let _ = viewer_host::page_choice::in_a_window::choose(self, which);
                return ActKind::of(act);
            }
            WindowAct::Remembered(wants) => {
                let _ = self.remembered(wants);
                return (ActKind::Nothing, 0.0);
            }
            // What was answered of a copy asked for before is not this one's.
            WindowAct::SaveCopy | WindowAct::CopyForPeople => {
                self.copying = None;
                self.next_list = None;
                return ActKind::of(act);
            }
            WindowAct::Find
            | WindowAct::CleanCopy
            | WindowAct::EarlierStates
            | WindowAct::MakeSmaller
            | WindowAct::LockedCopy
            | WindowAct::UnlockedCopy
            | WindowAct::Panel
            | WindowAct::ShowPanel(_)
            | WindowAct::ShowChanges
            | WindowAct::Restrictions
            | WindowAct::Notices
            | WindowAct::FindCommand
            | WindowAct::NextDocument
            | WindowAct::CloseDocument
            | WindowAct::OpenDocument
            // A file chooser or a list of names is the caller's toolkit's, as Ctrl + O's is
            // (ADR 8887).
            | WindowAct::Files(_) => return ActKind::of(act),
        }
        (ActKind::Nothing, 0.0)
    }

    /// Table 29's arrangement of the pages changed to `layout`, and said.
    fn lay_out(&mut self, layout: pdf_model::viewer_preferences::PageLayout) {
        self.state.showing.layout = layout;
        self.dispatch(Command::Layout(layout));
        self.say(&viewer_host::layout_note(layout));
        self.restate();
        self.keep(viewer_host::kept_settings::Value::PageLayout(layout));
    }

    /// One command through the viewer, with what it produced put back on the queue.
    fn run(&mut self, command: Command, queue: &mut VecDeque<Command>) {
        let supplied = matches!(
            command.bare(),
            Command::Supply { .. } | Command::SupplyFor { .. }
        );
        // What an assistive technology was told may be so no longer, which one rule says for every window.
        if viewer_accessibility::republishes(&command) {
            self.told_changes = self.told_changes.wrapping_add(1);
        }
        // A command that waits behind a turn's read is handed on when the read is in (ADR 2344).
        let Some(events) = self.through_the_viewer(command) else {
            return;
        };
        for event in events {
            self.react(event, queue);
        }
        // Every event the supply caused has been seen, so an offer nothing took is spent.
        if supplied {
            self.state.arrivals.supplied();
        }
    }

    /// The launch document's outline and page tree, if the thread reading them has answered.
    fn take_the_preparation(&mut self) {
        let Some(preparing) = self.state.preparing.as_ref() else {
            return;
        };
        let prepared = match preparing.try_take() {
            Ok(prepared) => Some(prepared),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            // The thread ended without an answer; the first use reads it instead.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        let outline = preparing.reads_the_outline();
        self.state.preparing = None;
        let mut queue = VecDeque::new();
        let events: Vec<Event> = match prepared {
            Some(prepared) => self.state.viewer.prepared(prepared),
            None => self.state.viewer.report_in_place(),
        };
        for event in events {
            self.react(event, &mut queue);
        }
        if outline {
            self.state.panels.owe(viewer_host::Tab::Contents);
        }
        self.drain(queue);
        self.prepare_what_waits();
    }

    /// A document that arrived under a name this window was holding out gets a tab of its own,
    /// and answers the document it gives the front back to where it was opened behind.
    fn opened_beside(&mut self, id: DocumentId) -> Option<GivesBack> {
        let Some(arriving) = self.state.arrivals.settle(id) else {
            // The first document, or one the core put in the place of the one in front.
            if id == self.state.documents.focused() {
                self.state.showing.replaced_in_place();
            }
            return None;
        };
        let (path, behind, bytes) = (
            arriving.named.path.clone(),
            arriving.behind.then(|| self.state.gives_back()),
            arriving.bytes(),
        );
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(error) => {
                self.say(&format!(
                    "cannot keep {} open for a second attempt: {error}",
                    viewer_host::place::shown(&path)
                ));
                return None;
            }
        };
        let label = viewer_host::documents::label(&path);
        if self.state.documents.index_of(id).is_some() {
            self.state.documents.relabel(id, label);
            if id == self.state.documents.focused() {
                self.state.showing = Showing::new(path, bytes, None);
                self.restore_document_presentation(false);
            }
            self.retitle();
            return None;
        }
        self.state
            .documents
            .add(id, label.clone(), Showing::new(path, bytes, None));
        self.owing.owe(Owed::Strip);
        if self.take_the_front(id, behind.is_some()) {
            self.state.panels.owe_every();
        }
        self.say(&viewer_host::documents::opened_beside(
            &label,
            self.state.documents.len(),
        ));
        behind
    }

    /// Brings a document's tab to the front, its departures from the window's levels with it
    /// (ADR 1145); `false` where it is already there or is not one of this window's.
    fn take_the_front(&mut self, id: DocumentId, temporary: bool) -> bool {
        self.state.park_presentation(temporary);
        self.state.showing.departures = self.state.restrictions.document();
        if !self.state.documents.focus(id, &mut self.state.showing) {
            return false;
        }
        self.state
            .restrictions
            .depart(self.state.showing.departures);
        self.restore_document_presentation(temporary);
        self.retitle();
        self.owing.owe(Owed::Strip);
        true
    }

    /// `print` held on its losses at the reader's level, and owed, put to the person or refused as that
    /// comes out. Where the viewer has not answered for its pages yet the print stands and is held again
    /// at the next [`Self::tick`]; `again` is whether it already waited, which is said once.
    fn hold_the_print(&mut self, print: UncountedPrint, again: bool) {
        // What an earlier print settled is not this one's.
        self.print_let_through = None;
        let UncountedPrint {
            pages,
            fidelity,
            scaling_held,
        } = print;
        let Ok(held) = viewer_host::printing::hold(
            &self.state.viewer,
            0..pages,
            self.state.restrictions.print_losses(),
        ) else {
            self.print_uncounted = Some(print);
            if !again {
                self.say(viewer_host::printing::NOT_COUNTED_YET);
            }
            return;
        };
        match held {
            viewer_host::printing::Held::Print { said } => {
                if let Some(said) = said {
                    self.say(&said);
                }
                self.owe_the_print(pages, fidelity, scaling_held, false);
            }
            viewer_host::printing::Held::Ask {
                question,
                each,
                declined,
            } => {
                let number = self.owe_a_question(
                    (
                        viewer_host::printing::PRINT_LOSSES_TITLE,
                        viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
                    ),
                    format!("{}\n\n{}", question.reasons, question.choice),
                );
                self.print_question = Some(HeldPrint {
                    number,
                    pages,
                    fidelity,
                    scaling_held,
                    declined,
                    each,
                });
            }
            viewer_host::printing::Held::Refuse(said) => self.print_not_sent(&said),
        }
    }

    /// A print held on its losses and not sent: said, and the print ended as the caller's
    /// [`Window::print_finish`] would end it, so §8.11.4.5's groups revert and an arrival that
    /// waited opens (ADR 4363).
    fn print_not_sent(&mut self, said: &str) {
        self.say(said);
        self.finish_the_print();
        self.open_the_next();
    }

    /// The `PRINT` record a print the hold let through is owed as; `agreed` is whether the person was
    /// asked about its losses and said to print.
    fn owe_the_print(
        &mut self,
        pages: usize,
        fidelity: viewer_core::Fidelity,
        scaling_held: bool,
        agreed: bool,
    ) {
        self.print_let_through = Some(printing::LetThrough {
            degraded: fidelity == viewer_core::Fidelity::Degraded,
            agreed,
        });
        let defaults = match self.state.viewer.query(Query::Preferences) {
            Answer::Preferences(preferences) => viewer_host::PrintDefaults::of(&preferences),
            _ => viewer_host::PrintDefaults::of(
                &pdf_model::viewer_preferences::ViewerPreferences::default(),
            ),
        };
        // §12.2's `/Enforce` where the reader's level obeys it: said, and the record carries the
        // scaling a C caller's own dialogue locks its control to (ADRs 2840, 2908).
        if let Some(note) = defaults.held_note(scaling_held) {
            self.say(note);
        }
        if let Some(note) = viewer_host::printing::destination_refused(fidelity) {
            self.say(note);
        }
        let words = format!(
            "printing, over {pages} page(s) — the pages on the screen are what would print until \
             the print is finished"
        );
        self.owing.owe(Owed::Print {
            pages,
            degraded: fidelity == viewer_core::Fidelity::Degraded,
            held: defaults.held_scaling(scaling_held),
            words: words.clone(),
        });
        self.say(&words);
    }
}

/// How a command becomes bytes in the list of what a person has not saved: as it crosses to a confined
/// worker (ADR 11291).
const CODEC: viewer_host::left_unsaved::Codec = viewer_host::left_unsaved::Codec {
    encode: viewer_confined::wire::encode_command,
    decode: viewer_confined::wire::decode_command,
};

/// What the window says of a key it kept until its page was there and that then came to an act the caller
/// carries out: the caller has long been answered that there is none.
const KEPT_FOR_THE_CALLER: &str = "the page this key was for had still to be read; press it again";

/// Keeps what a window says for the list of notices, which holds what stood on a line above the page and
/// what a window prints: this library prints nothing, so its sentences are kept where they are owed.
fn keep_for_the_notices(what: &str) {
    if !what.is_empty() {
        viewer_host::message_line::kept::printed(what);
    }
}

impl NativeWindow for Window {
    fn offer_the_next(&mut self, of: viewer_host::list_dialogue::ListOf) {
        self.next_list = Some((self.state.showing.sitting(), of));
    }

    fn show_in_folder(&mut self, path: &Path) -> Result<(), String> {
        self.for_the_hosts_hands(path, Owed::ShowFile)
    }

    fn send_the_file(&mut self, path: &Path) -> Result<(), String> {
        self.for_the_hosts_hands(path, Owed::SendFile)
    }

    fn begin_beside(
        &mut self,
        errand: viewer_host::errand::Errand,
        path: &Path,
    ) -> Result<(), String> {
        self.for_the_hosts_hands(path, |path| {
            Owed::BeginErrand(errands::place_of(errand), path)
        })
    }

    fn state(&self) -> &WindowState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WindowState {
        &mut self.state
    }

    /// Owed as a record, not printed: what a library's caller does with a sentence — a status
    /// bar, a log, both — is the caller's (RFC 0010 section 8, question 3).
    fn say(&mut self, what: &str) {
        if what.is_empty() {
            return;
        }
        keep_for_the_notices(what);
        let what = viewer_host::plain::plain(what).into_owned();
        what.clone_into(&mut self.status);
        self.owing.owe(Owed::Said(what));
    }

    /// Said to a caller that shows no line above the page. One that does has it from that line, and every
    /// caller has it in the list of notices, whose shape is `viewer_host::message_line::told`'s.
    fn note(&mut self, what: &str) {
        if self.message_row() == 0 && !what.is_empty() {
            if self.state.presenting.heard() {
                self.apply_the_chrome();
            }
            let what = viewer_host::plain::plain(what).into_owned();
            what.clone_into(&mut self.status);
            self.owing.owe(Owed::Said(what));
        }
    }

    fn message_row(&self) -> u32 {
        self.line.height
    }

    fn bar_row(&self) -> u32 {
        self.line.bar
    }

    /// The caller reads the row after each call and gives the page's area its new size; the page is
    /// scrolled on once that arrives, at [`Window::resize`].
    fn change_the_room(&mut self, change: room::Change, scrolled: bool) {
        self.line.scrolls = scrolled.then_some(change.by);
    }

    /// Owed to the host, which opens it with the platform's opener (ADR 3217).
    fn hand_media_over(
        &mut self,
        document: &str,
        handed: &viewer_host::Handed,
        note: Option<&viewer_host::Said>,
    ) {
        self.media_for_the_host(document, handed, note);
    }

    /// This window plays a clip itself where its host draws the pictures and the sound helper is
    /// there (ADR 3578); otherwise every clip went to the host's opener.
    fn plays_sounds(&self) -> bool {
        self.state.sounds.hearing().plays_here()
    }

    /// No wake: the host's timer, armed at `quorra_window_interval`, looks (ADR 3578).
    fn look_at_the_pictures(&mut self) {
        self.show_the_pictures();
    }

    /// Owed to the host, which opens it with the platform's opener (ADR 3217).
    fn hand_launched_over(
        &mut self,
        name: &str,
        path: &Path,
        warning: Option<&viewer_host::Warning>,
    ) {
        self.launched_for_the_host(name, path, warning);
    }

    /// Owed to the host, which opens it with the platform's opener (ADR 3280).
    fn hand_link_over(&mut self, uri: &str) -> Result<(), viewer_host::HandOverError> {
        self.link_for_the_host(uri)
    }

    /// The caller was told that the key was the window's when it was kept, so an act it would have to do
    /// itself is no longer one it can be handed.
    fn decide_the_press(&mut self, press: viewer_host::Press) {
        use viewer_host::Press;
        match press {
            Press::Key(key, held) => {
                if self.decide_the_key(key, held).0 != ActKind::Nothing {
                    self.say(KEPT_FOR_THE_CALLER);
                }
            }
            Press::Pointer(at, action) => {
                let pointed = viewer_host::annotating::carry_out(self, at, action);
                if !self.after_the_gesture(pointed) {
                    self.dispatch(Command::Pointer { at, action });
                }
            }
            Press::Measure(at) => self.measure_now(at),
            Press::Chosen(index) => {
                if let Some(entry) = viewer_host::menu::ENTRIES.get(index)
                    && self.choose_entry(entry).0 != ActKind::Nothing
                {
                    self.say(KEPT_FOR_THE_CALLER);
                }
            }
            Press::Type(at) => {
                let pointed = viewer_host::annotating::type_at(self, at);
                self.after_the_gesture(pointed);
            }
            Press::Act(act) => {
                self.window_act(act);
            }
            // A client's click reaches this window as the caller's two pointer events, and it keeps
            // nothing under a number.
            Press::Click(_) | Press::Own(_) => {}
        }
    }

    fn dispatch(&mut self, command: Command) {
        self.drain(VecDeque::from([command]));
    }

    fn later_open_the_next(&mut self) {
        self.arrival_due = true;
    }

    fn on_the_desktop(&mut self, told: viewer_host::native_window::OnTheDesktop) {
        use viewer_host::native_window::OnTheDesktop;
        let named = |path: std::path::PathBuf| path.to_string_lossy().into_owned();
        match told {
            OnTheDesktop::Opened(path) => self.owing.owe(Owed::FileOpened(named(path))),
            // A window that keeps no list told that one of nothing, and takes nothing out of it.
            OnTheDesktop::Forgotten(_) if !self.state.files.has_a_list() => {}
            OnTheDesktop::Forgotten(paths) => {
                for path in paths {
                    self.owing.owe(Owed::FileForgotten(named(path)));
                }
            }
        }
    }

    fn shows_the_strip(&self) -> bool {
        true
    }

    fn repaint(&mut self) {
        self.owe_the_repaint();
        // What lies over the page and beside it is made from the same state.
        self.owe_what_moved();
    }

    fn retitle(&mut self) {
        let title = self.title();
        self.owing.owe(Owed::Title(title));
    }

    /// The caller's dialogue, as a record: the three entries' text — the author, the memo budget
    /// and the language the reader types in — a line feed between each, answered by
    /// `quorra_window_preferences_typing`, or by `quorra_window_preferences` where the caller's
    /// dialogue holds the first two alone (ADRs 4191, 4991, 5039). A caller that puts up every
    /// setting reads their list instead ([`Window::list_of`], ADR 11419).
    fn offer_preferences(&mut self) {
        let preferences = &self.state().preferences;
        let words = format!(
            "{}\n{}\n{}",
            preferences.author_text(),
            preferences.memo_text(),
            preferences.typing_text()
        );
        self.owing.owe(Owed::Preferences(words));
    }

    fn settings_moved(&mut self) {
        self.owing.owe(Owed::Settings);
    }

    /// The caller's save chooser, as a record of its two answers' labels and what it says,
    /// answered by `quorra_window_fresh_copy` or `quorra_window_fresh_copy_revision6` (ADRs 4219
    /// and 4331). The labels come first because the words hold line feeds of their own.
    fn offer_fresh_copy(&mut self, question: &viewer_host::saving::FreshCopyQuestion) {
        self.owing.owe(Owed::FreshCopy(format!(
            "{}\n{}\n{}",
            question.carried, question.revision6, question.words
        )));
    }

    /// The caller's language question, as a record of its title, what it asks, what its entry
    /// starts on and why it was put again, answered by `quorra_window_typing_language` (ADR 5125).
    fn ask_typing_language(&mut self, question: &viewer_host::typing::Question) {
        use viewer_host::typing::{QUESTION, QUESTION_TITLE};
        self.owing.owe(Owed::TypingLanguage(format!(
            "{QUESTION_TITLE}\n{QUESTION}\n{}\n{}",
            question.offered, question.refused
        )));
    }

    fn opened(&mut self, document: DocumentId, pages: usize, queue: &mut VecDeque<Command>) {
        if let Some(renewed) = self.state.opened_in_a_tab_behind(document) {
            if let Err(said) = renewed {
                self.say(&said);
            }
            self.owing.owe(Owed::Strip);
            self.later_open_the_next();
            return;
        }
        let presentation_was_due = self.state.pump.synchronizing();
        let behind = self.opened_beside(document);
        if pages == 0 {
            self.say_no_pages(document);
        }
        self.state.showing.asking.opened();
        self.state.restrictions.opened();
        self.state.showing.report_due.opened();
        self.obey_the_catalog(queue, behind.is_none());
        self.state.pump.owe_synchronizing();
        self.state.showing.catalog_due = behind.is_some();
        self.state.panels.owe_every();
        if let Some(front) = behind
            && self.take_the_front(front.tab, true)
        {
            queue.push_back(Command::Focus(front.viewed));
            // A temporary background-open swap did not change the active presentation.
            if !presentation_was_due {
                self.state.pump.take_synchronizing();
            }
        }
        if document != DOCUMENT || pages == 0 {
            self.later_open_the_next();
        }
    }

    fn opener(&self) -> &'static str {
        opening::HOST_OPENER
    }

    fn media_opener(&self) -> &'static str {
        opening::HOST_OPENER
    }

    fn bring_to_front(&mut self, document: DocumentId, queue: &mut VecDeque<Command>) {
        if self.take_the_front(document, false) {
            queue.push_back(Command::Focus(document));
            self.state.panels.owe_every();
        }
    }

    fn close_unasked(&mut self, closing: viewer_host::unsaved::Closing) {
        let window = match closing {
            viewer_host::unsaved::Closing::Tab => {
                !self.holds_for_the_print() && self.close_the_front()
            }
            viewer_host::unsaved::Closing::Window => {
                self.state.sounds.end();
                self.state.pictures.end();
                true
            }
        };
        if window {
            self.owing.owe(Owed::Close);
        }
    }

    fn stop_presenting(&mut self) {
        self.presentation(true);
    }

    fn password_required(&mut self, document: DocumentId) {
        if !viewer_host::documents::may_ask_about(&mut self.state.arrivals, document, DOCUMENT) {
            self.say(&viewer_host::documents::not_asked(document));
            return;
        }
        let (asked, about) = match self.state.arrivals.named_mut(document) {
            Some(arriving) => (
                arriving.asking.required(),
                viewer_host::documents::label(&arriving.named.path),
            ),
            None => (self.state.showing.asking.required(), self.named()),
        };
        match asked {
            viewer_host::Ask::Prompt { attempt, of } => {
                let words = viewer_host::password::prompt(&about, attempt, of);
                self.prompting = Some(document);
                self.owing.owe(Owed::Password {
                    document,
                    words: format!("{}\n{}", words.question, words.counted),
                });
            }
            viewer_host::Ask::Exhausted => {
                self.say(viewer_host::password::EXHAUSTED);
                self.cancelled(document);
            }
        }
    }

    /// The grant, held on its losses and then owed as one record standing until the caller ends
    /// it: the pages on the screen are what would print meanwhile, §8.11.4.5's `Print` event in
    /// force, as `viewer-qt` shows them (ADRs 1180, 2121). The notes the toolkit windows say before
    /// their dialogue are said before the record.
    ///
    /// **Held before the record, on every page** (ADR 4829): the record is the last thing this
    /// library hands over before the caller prints, and the caller's own dialogue chooses the pages
    /// after it, so the count cannot wait for that choice and covers each page a caller may print —
    /// GTK's rule where its dialogue chose no range. The decision is
    /// [`viewer_host::printing::hold`], the one every print route takes (ADR 4797), at the level
    /// the restrictions menu and `QUORRA_POLICY_PRINT_LOSSES` set. An *ask* is owed as a question
    /// and the record waits for [`Window::answer_question`]; a refusal, or a "Do not", ends the
    /// print here.
    fn print(
        &mut self,
        pages: usize,
        grant: viewer_host::print_submission::PrintGrant,
        scaling_held: bool,
    ) {
        let print = UncountedPrint {
            pages,
            fidelity: grant.fidelity(),
            scaling_held,
        };
        self.hold_the_print(print, false);
    }

    fn to_clipboard(&mut self, text: String) {
        self.owing.owe(Owed::Clipboard(text));
    }

    /// Nothing to arm: [`Window::interval`] includes a server's answer and a conversion's report
    /// whenever one is out (ADRs 1291, 1954).
    fn look_for_answers(&mut self) {}

    /// Held, and owed as one record: its two paragraphs joined by an empty line, as `viewer-qt`
    /// joins them for its one label; answered with `quorra_window_answer_question`.
    fn put_the_question(&mut self, about: Asked, words: &viewer_host::Question) {
        let text = format!("{}\n\n{}", words.reasons, words.choice);
        let number =
            self.owe_a_question((about.subject().title(), about.subject().answers()), text);
        self.question = Some((number, about));
    }

    /// Held for the caller's dialogue for a place, which it is told to put up.
    fn choose_where(&mut self, copying: viewer_host::clean::Copying) {
        self.copying = Some(copying);
    }

    /// One question at a time, as `viewer-qt`'s one dialogue holds it.
    fn question_waiting(&self) -> bool {
        self.question.is_some() || self.print_question.is_some()
    }

    /// One script's question at a time: the record names its document, and the window holds the
    /// one the answer to it is for.
    fn script_question_waiting(&self) -> bool {
        self.script.is_some()
    }

    /// Held, and owed as one record in Adobe's numbers (ADR 2060 decision 5): a dialogue of its
    /// own, since its buttons are the script's and an entry may stand under its text (ADR 1628).
    fn ask_for_a_script(&mut self, document: DocumentId, question: viewer_core::ScriptQuestion) {
        let name = self.state.documents.label_of(document);
        self.say(&viewer_host::script_asks::put(&name, &question));
        self.owing.owe(Owed::Script {
            document,
            title: viewer_host::script_asks::title(&name, &question),
            question: question.clone(),
        });
        self.script = Some((document, question, std::time::Instant::now()));
    }

    /// The question is taken, so an answer afterwards reaches nothing, and the caller is owed the
    /// closing of its dialogue (ADR 1643).
    fn withdraw_script_question(&mut self, document: DocumentId) {
        if self
            .script
            .take_if(|(asked, ..)| *asked == document)
            .is_some()
        {
            self.owing.owe(Owed::ScriptWithdrawn { document });
        }
        let name = self.state.documents.label_of(document);
        self.say(&viewer_host::script_asks::withdrawn(&name));
    }

    fn beep(&mut self, document: DocumentId, sound: pdf_model::view::Sound) {
        self.owing.owe(Owed::Beep);
        let name = self.state.documents.label_of(document);
        self.say(&viewer_host::script_timers::played(
            &name,
            sound,
            "the caller",
        ));
    }

    /// Owed, for the caller's control is the one that drops down (ADR 2791).
    fn open_list(&mut self, field: &pdf_model::view::QualifiedName) {
        self.owing.owe(Owed::ListOpens(field.clone()));
    }

    /// Nothing to push: the bar is the caller's, read from the status line it is owed.
    fn show_the_drawing(&mut self) {}

    /// Owed, and read by the caller: `quorra_window_smaller_read`.
    fn show_smaller(&mut self) {
        self.owing.owe(Owed::Smaller);
    }

    fn fit_the_window(&mut self) {
        self.owing.owe(Owed::Place);
    }

    /// Owed with the placement: the caller centres the window where its own extents are known.
    fn asked_to_centre(&mut self) {
        self.owing.owe(Owed::Place);
    }

    /// Owed as a record the caller answers by reading `quorra_window_chrome` (ADR 2200).
    fn apply_the_chrome(&mut self) {
        self.owing.owe(Owed::Chrome(None));
    }

    fn show_the_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        if self.state.presenting.full_screen() {
            self.say("presenting full screen (§7.7.2's FullScreen page mode) — Escape comes back");
        }
        let collection = match self.state.viewer.query(Query::Collection) {
            Answer::Collection { collection, .. } => Some(collection),
            _ => None,
        };
        let panel = (mode != pdf_model::viewer_preferences::PageMode::FullScreen).then(|| {
            viewer_host::Tab::at_opening(mode, collection.as_ref())
                .map(crate::tabs::number)
                .and_then(|tab| i32::try_from(tab).ok())
                .unwrap_or(-1)
        });
        self.owing.owe(Owed::Chrome(panel));
    }

    /// Runs commands until nothing is left, reacting to what each produces; a page that finished
    /// meanwhile answers the viewer, so the queue is drained again rather than the answer waiting
    /// for the next tick (ADR 0668).
    fn drain(&mut self, mut queue: VecDeque<Command>) {
        let mut due = VecDeque::new();
        loop {
            while let Some(command) = self.next_command(&mut queue, &mut due) {
                // The language the person types in, on the way to a save: stated first, or the
                // save held while the caller asks its person, once (ADRs 4957, 5125).
                let viewer_host::typing::Ahead::Run(language) = self.typing_ahead(&command) else {
                    continue;
                };
                // Table 166's `/M` is read on the way to a save, at the one moment every window
                // reads it (ADR 1160).
                if let Some(clock) = viewer_host::modification::before(&command) {
                    self.run(clock, &mut queue);
                }
                if let Some(language) = language {
                    self.run(language, &mut queue);
                }
                let moved = room::moves_the_page(&command).then(|| room::scrolls(&command));
                self.run(command, &mut queue);
                if let Some(scrolled) = moved {
                    self.settle_the_room(scrolled);
                }
            }
            self.ask_for_windows();
            self.take_the_thread_back();
            #[cfg(not(test))]
            self.take_the_drawn(&mut queue);
            #[cfg(test)]
            if !self.holding {
                self.take_the_drawn(&mut queue);
            }
            self.hear_the_viewer(&mut queue);
            if queue.is_empty() && self.state.due.is_empty() && self.state.take_the_catalog_owed() {
                self.obey_the_catalog(&mut queue, true);
                self.state.pump.owe_synchronizing();
            }
            self.synchronize_if_owed(&mut queue);
            if queue.is_empty() && self.state.due.is_empty() {
                break;
            }
        }
        // Nothing typed is the common case, and asks for no fields.
        if !self.state.showing.typed_paths.is_empty() {
            let fields = viewer_host::form::fields(&self.state.viewer);
            if self.leave_the_fields_gone(&fields) {
                return;
            }
        }
        self.owe_the_panels();
        // Idempotent and after every drain, which keeps the window a function of the viewer's
        // state rather than of the order events arrived in (ADR 0244 finding 5).
        self.repaint();
    }

    fn prepare(&mut self) {
        self.state.viewer.reports_beside(true);
        self.state.preparing = self
            .state
            .viewer
            .preparation()
            .map(|preparation| viewer_host::Preparing::start(preparation, || {}));
    }

    fn show_the_opening(&mut self) {
        let Some(reading) = self
            .state
            .anticipated
            .as_ref()
            .and_then(viewer_host::Loading::showing)
        else {
            return;
        };
        let sentence = viewer_host::loading::reading(reading);
        if sentence != self.status {
            self.bar_said = true;
            self.say(&sentence);
        }
    }

    fn take_down_the_bar(&mut self) -> bool {
        std::mem::take(&mut self.bar_said)
    }
}
