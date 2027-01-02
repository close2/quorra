//! The window's whole state, and the questions it answers about itself.
//!
//! [`App`] is what winit hands every event to, so every other module in this program is an `impl`
//! block on it: the fields are here because a field read in two modules has to be declared in
//! one, and the methods here are the ones that belong to no single feature — the window's extent,
//! the title bar, and the lists a document states once and cannot change.

use std::path::PathBuf;
use std::sync::Arc;

use pdf_render::TargetSpec;
use viewer_core::{Answer, Command, Query};
use viewer_host::native_window::GivesBack;
use viewer_seat::Seat;
use viewer_ui::chrome::{About, Chrome, FindBar, Sidebar};

use crate::arguments::Backend;
use crate::presentation::Presentation;
use crate::surface::State;
use crate::timing::{FrameLog, Launch};
use crate::trace::Trace;
use crate::typing::{Choosing, Drawing, Obscured, Typing};

/// What the one outstanding question is about, at `CLAUDE.md`'s *ask* level.
///
/// **Two subjects and one card**, because a person meets one prompt and this window draws one: an
/// operation `viewer-core` is holding until an answer comes back, or §12.6.4.8's URI, which no
/// core is holding at all because starting a program on this machine is the host's own act.
/// Closed, so that a third subject cannot be answered by the wrong branch (ADR 1155).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Pending {
    /// An edit the viewer is holding, answered by `viewer_core::Command::Answer`.
    Restricted {
        /// Which document it is holding it for.
        document: viewer_core::DocumentId,
        /// Which operation the document restricts.
        operation: pdf_model::restriction::Operation,
        /// Which of the viewer's questions it is, which the answer names (ADR 9837).
        number: viewer_core::QuestionNumber,
    },
    /// §12.6.4.8's resolved URI, answered by `viewer_host::answered`.
    Link {
        /// The document whose link or script it is.
        document: viewer_core::DocumentId,
        /// The URI as `viewer_host::resolve_uri` left it.
        uri: String,
    },
    /// §12.7.6.2's composed request, answered by sending it or by saying it was not (ADR 1291).
    Submit {
        /// The document whose form it is, which is where an FDF answer goes.
        document: viewer_core::DocumentId,
        /// The request exactly as `pdf_model::submission::compose` made it.
        submission: Box<pdf_model::submission::Submission>,
    },
    /// A request whose host resolved to an address on this machine or its network, answered by
    /// sending it again to those addresses (`doc/questions/A1755`, ADR 4436).
    Reach {
        /// The request, and the addresses the question names.
        unreached: Box<viewer_host::submit::Unreached>,
    },
    /// An import's form data named by an absolute URI, answered by fetching it (ADR 1527).
    Fetch {
        /// The request the viewer is holding, whose document the answer is imported into.
        wanted: viewer_core::Wanted,
        /// The URI as the fragment or the action named it.
        url: String,
    },
    /// A signature policy's published copy, answered by fetching it (ADR 1738).
    Policy {
        /// The document whose signature named it, which a bound copy opens beside.
        document: viewer_core::DocumentId,
        /// The URL, the identifier and the digest the signer committed to.
        policy: Box<viewer_host::PublishedPolicy>,
    },
    /// The European Union's trusted lists, answered by fetching them into the directory the
    /// reader named (ADR 2886), with the lists the focused document's signature policies
    /// reference, which the question named (ADR 2936).
    TrustedLists {
        /// The locations the core answered with when the question was put.
        references: Vec<String>,
    },
    /// The focused document's signers' revocation status, answered by fetching it from every
    /// location the question named (ADR 4216).
    Revocation {
        /// The document whose certificates name them.
        document: viewer_core::DocumentId,
        /// The locations the core answered with when the question was put.
        locations: Vec<String>,
    },
    /// ISO 32000-2 §7.5.6's update refused for a file keyed on no identifier (ADR 4172) or one
    /// whose cross-reference table was rebuilt (ADR 10241), and the whole copy offered instead (ADR 4219), answered by asking for it under the
    /// document's own handler with [`viewer_core::Command::SaveFreshCopy`] (review 2473's W03).
    FreshCopy {
        /// The document the offer named, which is the one copied whichever is in front by the
        /// time the reader answers (ADR 8417).
        document: viewer_core::DocumentId,
    },
    /// A file a document named, answered by reading it and supplying it (ADRs 1227, 1239).
    RemoteDocument {
        /// The request the viewer is holding, which the file is supplied to.
        wanted: viewer_core::Wanted,
        /// The file as the *document* named it, for the sentence a decline prints.
        name: String,
        /// Where `viewer_host::resolve_import` put it, which is what would be read.
        path: PathBuf,
    },
    /// §12.6.4.6's launched document that is not a PDF, answered by handing it to this machine's
    /// own handler (ADR 2171).
    LaunchedDocument {
        /// The document whose link named it.
        document: viewer_core::DocumentId,
        /// The file as the *document* named it, for the sentence either answer prints.
        name: String,
        /// Where `viewer_host::resolve_import` put it, which is what would be handed over.
        path: PathBuf,
    },
    /// §12.7.6.4's file beside the document, read and supplied on a `yes` (ADR 3991).
    Import {
        /// The request the viewer is holding, whose document's directory the file is looked for in
        /// and whose fields it fills.
        wanted: viewer_core::Wanted,
        /// The file as the *document* named it.
        name: String,
    },
    /// Table 29's `/PageMode /FullScreen`, presented on a `yes` (ADR 3991).
    FullScreen {
        /// The document whose catalog asked.
        document: viewer_core::DocumentId,
    },
    /// A conversion to ISO 19005 whose confined worker is missing, run in this process on a
    /// `yes` and not at all on a `no`; the conversion is held by the window's converter (ADR 4443).
    Unconfined,
    /// A close over work that is in no file, answered by closing without saving or by leaving
    /// everything open (ADR 10054).
    Close {
        /// What would close.
        closing: viewer_host::unsaved::Closing,
        /// The document that was in front.
        document: viewer_core::DocumentId,
        /// What it would leave behind, which names the answers.
        subject: viewer_host::Subject,
    },
    /// Clause 13's media file, answered by handing it to this machine's player (ADR 3201), or by
    /// playing a sound in this window (ADR 3301).
    Media {
        /// Which document, so that a sound played on a `yes` stops when it closes.
        id: viewer_core::DocumentId,
        /// The document's label, for the sentence either answer prints.
        document: String,
        /// What would be handed over.
        handed: viewer_host::Handed,
    },
    /// §O.2.1's embedded document, answered by opening it in a tab of its own (ADR 1331).
    Embedded {
        /// The document holding it.
        document: viewer_core::DocumentId,
        /// The name the document filed it under.
        name: String,
        /// Its bytes, out of the holding document.
        bytes: Vec<u8>,
        /// What followed `ef` in the fragment, which applies to it.
        fragment: Option<String>,
    },
    /// RFC 0008 section 6.3's one question per document, answered by
    /// `viewer_core::Command::AnswerScripts` (ADR 1616).
    Scripts {
        /// The document whose scripts are waiting.
        document: viewer_core::DocumentId,
        /// Which of the viewer's questions it is, which the answer names (ADR 9837).
        number: viewer_core::QuestionNumber,
    },
    /// RFC 0008 section 4.2's `app.alert` or `app.response`: a script waiting on the person,
    /// answered by `viewer_core::Command::AnswerScript` (ADR 1628).
    Script {
        /// The document whose script asks.
        document: viewer_core::DocumentId,
        /// What it asks: the buttons the keys answer with, or the entry's.
        question: viewer_core::ScriptQuestion,
        /// Which of the viewer's questions it is, which the answer names (ADR 9837).
        number: viewer_core::QuestionNumber,
    },
}

impl Pending {
    /// Whether carrying out this answer brings the asking document to the front, or opens one
    /// there: `viewer_host::native_window::Asked::takes_the_front`'s rule, for this window's own
    /// subjects.
    pub(crate) fn takes_the_front(&self, proceed: bool) -> bool {
        match self {
            Self::Restricted { operation, .. } => {
                viewer_host::native_window::takes_the_front(*operation, proceed)
            }
            Self::RemoteDocument { wanted, .. } => proceed && wanted.purpose.is_a_jump(),
            Self::FullScreen { .. } => proceed,
            _ => false,
        }
    }

    /// Whether the question goes with the file `event` took from `document`'s tab, so that no key
    /// answers for a file the reader is no longer looking at (ADR 9837).
    ///
    /// The rule is `viewer_host::native_window::Asked::lost_its_asker`'s: a file still to be
    /// processed has not opened and is not the one that went; the trusted lists and a conversion
    /// are the reader's own; and a link and a composed request outlive a *close*, because a closing
    /// document's script may ask for either.
    pub(crate) fn goes_with(
        &self,
        document: viewer_core::DocumentId,
        event: &viewer_core::Event,
    ) -> bool {
        let closes = matches!(event, viewer_core::Event::Closed(_));
        match self {
            Self::Restricted {
                document: asks,
                operation,
                ..
            } => *asks == document && *operation != pdf_model::restriction::Operation::Process,
            Self::Link { document: asks, .. } | Self::Submit { document: asks, .. } => {
                *asks == document && !closes
            }
            Self::Reach { unreached } => unreached.document() == document && !closes,
            Self::Fetch { wanted, .. }
            | Self::RemoteDocument { wanted, .. }
            | Self::Import { wanted, .. } => wanted.document == document,
            Self::Policy { document: asks, .. }
            | Self::Revocation { document: asks, .. }
            | Self::FreshCopy { document: asks }
            | Self::LaunchedDocument { document: asks, .. }
            | Self::FullScreen { document: asks }
            | Self::Media { id: asks, .. }
            | Self::Embedded { document: asks, .. }
            | Self::Scripts { document: asks, .. }
            | Self::Script { document: asks, .. } => *asks == document,
            Self::TrustedLists { .. } | Self::Unconfined | Self::Close { .. } => false,
        }
    }

    /// What the two keys of its card do.
    pub(crate) const fn answers(&self) -> viewer_host::restriction::Answers {
        match self {
            Self::Close { subject, .. } => subject.answers(),
            Self::Restricted {
                operation: pdf_model::restriction::Operation::BreakCertification,
                ..
            } => viewer_host::Subject::Certified.answers(),
            Self::Revocation { .. } => viewer_host::Subject::Revocation.answers(),
            _ => viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
        }
    }
}

/// Everything this window holds about the document **in front**, and nothing about the others.
///
/// **Parked beside every tab that is not in front**, by `viewer_host::Documents`, and swapped in
/// one move by [`App::park`] and [`App::unpark`]. The two native hosts keep the same set of facts
/// as a field on their own host struct; this one keeps them where they already are — [`App`]'s
/// fields are read by name from eight modules — and moves them through a struct that names every
/// one of them. The completeness is compiler-checked in both directions: `park` constructs this
/// and `unpark` destructures it, and neither may leave a field out. ADR 1264.
#[derive(Debug)]
pub(crate) struct Showing {
    /// The file's name, for the title bar.
    pub(crate) title: String,
    /// Where the bytes came from.
    pub(crate) path: PathBuf,
    /// Annex O's fragment identifier.
    pub(crate) fragment: Option<String>,
    /// The directory §12.7.6.4's policy resolves against.
    pub(crate) directory: Option<PathBuf>,
    /// What the title bar says about the page.
    pub(crate) caption: String,
    /// §12.9's measuring: whether a press is a point, and the points put down so far.
    pub(crate) measuring: viewer_host::Measuring,
    /// What the title bar says about the path being measured.
    pub(crate) measured: String,
    /// Whether anything a person did to this document is unsaved.
    pub(crate) dirty: bool,
    /// §7.6.4.1's attempts against this document.
    pub(crate) asking: viewer_host::Asking,
    /// Whether this document still owes what it says about itself.
    pub(crate) report_due: viewer_host::report::Due,
    /// Table 29's arrangement, as this window last asked for it for this document.
    pub(crate) layout: pdf_model::viewer_preferences::PageLayout,
    /// What this document departs from the window's restriction levels in.
    ///
    /// The one half of `viewer_host::Restrictions` that belongs to a file rather than to the
    /// window: `viewer_core` already keeps the departures beside the document they are about
    /// (ADR 1145), so the menu's ticks travel with the tab and nothing is sent when one changes.
    pub(crate) departures: viewer_core::RestrictionOverride,
    /// Whether Table 29's `/PageMode` is still to be obeyed, the first time this tab is in front.
    pub(crate) catalog_due: bool,
    /// Table 29's `FullScreen`, §12.2's chrome flags and the way back out, for this document: each
    /// tab's own, so a document brought forward presents under its own mode (ADRs 2200, 2300).
    pub(crate) presenting: viewer_host::Presenting,
    /// Whether this document's §12.2 `/CenterWindow` was asked of a platform that places windows
    /// itself, which the title says while the document is in front.
    pub(crate) uncentred: bool,
    /// The pages of this document the core asked this window to draw, which is what its tab shows
    /// when it comes back to the front.
    ///
    /// A document's rather than the window's: `viewer_core` asks once per page and does not ask
    /// again for a page it was told is on the screen, so a list left in the window's fields when a
    /// tab went behind would be drawn under the next tab's name (ADR 1275).
    pub(crate) requests: Vec<viewer_core::RenderRequest>,
    /// Which of its fields or annotations has the keyboard.
    pub(crate) typing: Option<Typing>,
    /// What has been typed into the password field that has it.
    pub(crate) obscured: Option<Obscured>,
    /// §12.7.5.4's choice field whose options are on the screen.
    pub(crate) choosing: Option<Choosing>,
    /// The drop-down list asked for and not yet granted.
    pub(crate) list_asked: Option<Choosing>,
    /// `e`'s mode and the annotation held in it. An annotation is held by its object number, and
    /// two documents of one producer number theirs alike, so what is held in this one is never
    /// moved or deleted in another (ADR 9746).
    pub(crate) arranging: viewer_host::Annotating,
    /// The box of a note on this document's page, and what was typed there and not kept.
    pub(crate) noting: viewer_host::noting::Noting,
    /// The pages chosen in the list of them (ADR 11705).
    pub(crate) choice: viewer_host::page_choice::PageChoice,
    /// Where the list of pages stands.
    pub(crate) grid: viewer_host::page_grid::Stands,
    /// The list of all its comments (ADR 11378).
    pub(crate) comments: viewer_host::comment_list::CommentList,
    /// The places marked to be blacked out, as the line has them.
    pub(crate) black_out: viewer_host::blackout::BlackOut,
    /// Where that list is scrolled and what is typed in.
    pub(crate) comments_pane: viewer_ui::chrome::CommentsPane,
    /// The finds of the words in the bar, and where their list is scrolled.
    pub(crate) finds: viewer_host::find_list::FindList,
    /// Likewise.
    pub(crate) finds_pane: viewer_ui::chrome::FindsPane,
    /// The free text rectangle being drawn on this document's page.
    pub(crate) drawing: Option<Drawing>,
    /// The line a file is attached to this document or removed from it by.
    pub(crate) filing: crate::filing::Filing,
    /// What brings what the person did to it onto the disk.
    pub(crate) keeping: viewer_host::keeping::Keeping,
    /// How many of this document's signed revisions Shift with `o` has opened, which says which
    /// signature the next press takes (ADR 3992).
    pub(crate) signed_shown: usize,
    /// The search this document has running, which waits with its tab (ADR 9765).
    pub(crate) search: viewer_host::finding::Search,
    /// Where the person left this document's lists in the panel (ADR 9768).
    pub(crate) places: viewer_ui::chrome::Places,
}
impl Showing {
    /// What this window holds of a document it has just been handed, before anything is read from it.
    fn fresh(path: PathBuf, fragment: Option<String>) -> Self {
        Self {
            title: path.to_string_lossy().into_owned(),
            directory: path.parent().map(std::path::Path::to_path_buf),
            path,
            fragment,
            caption: String::new(),
            measuring: viewer_host::Measuring::default(),
            measured: String::new(),
            dirty: false,
            asking: viewer_host::Asking::new(),
            report_due: viewer_host::report::Due::default(),
            catalog_due: false,
            presenting: viewer_host::Presenting::default(),
            uncentred: false,
            layout: pdf_model::viewer_preferences::PageLayout::SinglePage,
            departures: viewer_core::RestrictionOverride::NONE,
            requests: Vec::new(),
            typing: None,
            obscured: None,
            choosing: None,
            list_asked: None,
            arranging: viewer_host::Annotating::default(),
            noting: viewer_host::noting::Noting::default(),
            choice: viewer_host::page_choice::PageChoice::default(),
            grid: viewer_host::page_grid::Stands::default(),
            comments: viewer_host::comment_list::CommentList::default(),
            black_out: viewer_host::blackout::BlackOut::default(),
            comments_pane: viewer_ui::chrome::CommentsPane::default(),
            finds: viewer_host::find_list::FindList::default(),
            finds_pane: viewer_ui::chrome::FindsPane::default(),
            drawing: None,
            filing: crate::filing::Filing::default(),
            keeping: viewer_host::keeping::Keeping::default(),
            signed_shown: 0,
            search: viewer_host::finding::Search::default(),
            places: viewer_ui::chrome::Places::default(),
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about a window, each read in one place: whether a button is \
              down, which modifiers are held, whether the core has been told about the last \
              frame, whether anything is unsaved, and what this run asked of the graphics stack"
)]
pub(crate) struct App {
    /// The documents this window has open, in the order the strip shows them.
    ///
    /// One of these until something opens a second — a `/NewWindow true` on a remote go-to — and
    /// the strip draws nothing at all for one, so a window showing one document looks exactly as
    /// it did (ADR 1264).
    pub(crate) documents: viewer_host::Documents<Showing>,
    /// The documents a reader named that are still to open beside this one — the command line's
    /// later paths and the ones typed after Ctrl + O — one at a time (`viewer_host::Arrivals`).
    pub(crate) arrivals: viewer_host::Arrivals,
    /// How many signed revisions Shift with `o` has opened of the document in front, which says
    /// which signature the next press takes (ADR 3992).
    pub(crate) signed_shown: usize,
    /// Whether the next of [`App::arrivals`] may start, which the loop answers when it next waits.
    ///
    /// A flag rather than a call because every place a document settles is inside a pump, and
    /// opening the next from there would be a second command loop inside the first.
    pub(crate) arrival_due: bool,
    /// The line Ctrl + O puts over the page, where a person types the path of a document to open
    /// beside this one — this window's counterpart of the other two's file dialogue (ADR 1275).
    pub(crate) opener: FindBar,
    /// The line one of §7.11.4's three chords puts in the same band, for a path to attach or a
    /// name to remove — this window's counterpart of the other two's file dialogues (ADR 8887).
    pub(crate) filing: crate::filing::Filing,
    /// What brings what the person did to the document in front onto the disk.
    pub(crate) keeping: viewer_host::keeping::Keeping,
    /// The document a save was asked of while the person is asked where saves go (ADR 11288).
    pub(crate) save_held_for: Option<viewer_core::DocumentId>,
    /// Prints that wait for a word, and the documents printed as they are whatever was signed (ADR 11491).
    pub(crate) on_paper: viewer_host::printing::on_paper::OnPaper,
    /// Where the next save of this document goes, a place the person chose for a copy.
    pub(crate) copy_to: Option<viewer_host::clean::CopyTo>,
    /// The clean copy being made (ADR 11330).
    pub(crate) cleaner: viewer_host::clean::Cleaner,
    /// The last file written of each document, and what can be done with it (ADR 11658).
    pub(crate) endings: viewer_host::errand::ending::Endings,
    /// What the command line opened this window for, until page one is seen.
    pub(crate) errand: Option<viewer_host::errand::Errand>,
    /// The card with a list on it, and what its answer is for.
    pub(crate) list_card: viewer_ui::chrome::ListCard,
    /// *Make Smaller…* while it is up, and its card, which makes room for the line the place is typed in.
    pub(crate) smaller: Option<viewer_host::smaller::InRows>,
    /// Its card.
    pub(crate) smaller_card: viewer_ui::chrome::SmallerCard,
    /// What [`Self::list_card`] asks, of which document.
    pub(crate) list_asks: Option<(viewer_core::DocumentId, viewer_host::list_dialogue::ListOf)>,
    /// Where lists of unsaved changes are kept; `None` in a window that keeps none (ADR 11291).
    pub(crate) shelf: Option<viewer_host::left_unsaved::Shelf>,
    /// The files a person opened, where they are remembered (ADR 11402).
    pub(crate) remembered: viewer_host::remembered::Files,
    /// Whether the panel's lists are to be asked again once the core has this window's document in
    /// front, which is when the `Command::Focus` that brings it there has run: at the end of a
    /// pump, and not while a command waits behind a turn's read (ADR 9767). Until then the lists
    /// and the properties are those of the document left, and no row of them is acted on.
    pub(crate) lists_due: bool,
    /// The rows of *What I Changed*, as the panel has them.
    pub(crate) changes: crate::sidebar::Changes,
    /// The small pictures beside them (ADR 11535).
    pub(crate) steps: viewer_host::step_pictures::StepPictures,
    /// When they are looked at again, and whether one came since they were drawn.
    pub(crate) steps_due: Option<std::time::Instant>,
    /// Likewise.
    pub(crate) steps_moved: bool,
    /// What the running pumps hold of the commands that waited (`viewer_host::in_order::Order`).
    pub(crate) order: viewer_host::in_order::Order,
    /// Whether the first frame has reached the window, which is when the command line's later
    /// documents may start.
    pub(crate) launched: bool,
    /// The strip of tabs this window draws for itself, rebuilt whenever the list moves.
    pub(crate) strip: viewer_ui::chrome::DocumentStrip,
    /// Whether the last document was closed, so the window goes with it.
    ///
    /// A flag rather than a call, because the key table hands out a `viewer_host::WindowAct` and
    /// the event loop is only in scope where a window event arrives (ADR 1264).
    pub(crate) leaving: bool,
    /// Everything about documents, pages and clicks.
    pub(crate) viewer: Seat,
    /// The file's name, for the title bar.
    pub(crate) title: String,
    /// The file itself, kept because §7.6.4.1's prompt has to open it again with a password.
    ///
    /// The path rather than the bytes: a host that held a copy of every document it had failed
    /// to open would be holding a copy of every document.
    pub(crate) path: PathBuf,
    /// Annex O's fragment identifier, kept for the same reason as the path.
    ///
    /// A document that asked for a password and got one is opened a second time, and the URI that
    /// named it said `#page=5` both times.
    pub(crate) fragment: Option<String>,
    /// The directory the open document is in, where one can be named.
    ///
    /// The whole of this program's answer to "which files may a document ask for". §12.7.6.4's
    /// import-data action carries a file specification the *document* wrote, so honouring it
    /// unrestricted would let a PDF read any path this process can — and the clause states no
    /// policy, because a policy is a property of the processor. See [`App::supply`].
    pub(crate) directory: Option<PathBuf>,
    /// What the title bar says about the page, from the last `PageChanged`.
    pub(crate) caption: String,
    /// What the title bar says about a frame that is taking a long time to draw, if anything.
    ///
    /// **The state Escape's third row depends on** (`viewer_host::Waiting`), and the *warn* half
    /// of the owner's "warn the user and allow the user to abort, however don't block". The two
    /// native hosts hold the same field and put the sentence in a status bar; this window has no
    /// status band and never had one, so it goes where this host already puts what the pages on
    /// the screen could not draw — the title, [`App::retitle`] — and on standard
    /// output like every other note here.
    ///
    /// On the device path only for a page the device refused, while the processor draws it: the
    /// render thread's own frame is raster's and no interrupt reaches it (ADR 0725), and the
    /// processor's draw of a refused one takes the same interrupt `--cpu`'s does (ADR 1821). This
    /// window warns about what it can also stop and says nothing about what it cannot.
    pub(crate) still_drawing: Option<String>,
    /// What the window says while the frame on it was drawn on the processor because the graphics
    /// device refused it, or nothing.
    ///
    /// `CLAUDE.md` principle 2 has the processor draw a frame the device refuses, "reported out
    /// loud", and a line on standard output is not out loud to a person looking at the window. So
    /// it goes where [`Self::still_drawing`] goes, the title, and is written only when the answer
    /// changes — a page the device refuses once is one sentence, not one per frame (ADR 1466).
    pub(crate) on_the_processor: Option<String>,
    /// The grounds on which the device last declined a §8.7.4.5.2 function shading and drew it
    /// from the processor's grid: said on the terminal and in the title when they change, for
    /// [`Self::on_the_processor`]'s reason (ADR 0376, review 2338 finding V04).
    pub(crate) function_refusals: Vec<String>,
    /// The sounds this window plays itself (ADR 3301): `None` until the first, so that the player's
    /// thread, its worker and the audio device are all made by a sound and never by the launch.
    pub(crate) player: Option<viewer_host::sound::Player>,
    /// The player's last word while it holds — a sound sounding, or one refused — which the title
    /// carries for [`Self::on_the_processor`]'s reason: a line on standard output is not said to a
    /// person looking at the window. `None` once a sound ends or is stopped.
    pub(crate) sounding: Option<viewer_host::sound::Heard>,
    /// A clip's pictures this window shows itself (ADR 3545): `None` until the first, so that the
    /// decoding thread and its worker are made by a clip and never by the launch.
    pub(crate) video: Option<viewer_host::video::VideoPlayer>,
    /// Table 306's posters retrieved from their movie files (ADR 3609): no thread or worker until
    /// the first.
    pub(crate) posters: viewer_host::video::Posters,
    /// The picture up, converted on the processor, where no graphics device draws this window; a
    /// device's picture is a texture the device keeps (`crate::pictures`).
    pub(crate) picture: Option<pdf_render::Raster>,
    /// The window of its own a clip that Table 294's `/W` 0 or 1 asks for is shown in, while one
    /// is in hand (ADR 3587).
    pub(crate) media_window: Option<crate::media_window::MediaWindow>,
    /// What this window's toolkit can do for such a window on the display the loop reached, told
    /// to the core when the document is taken in (ADR 3587).
    pub(crate) media_screens: pdf_model::media::Screens,
    /// Who plays this window's sounds, as the core was told at the launch (ADRs 3350, 3417): the
    /// opening thread's answer, taken in with its document (ADR 9352), and asked at the first
    /// sound where no opening gave one.
    pub(crate) hearing: Option<viewer_host::sound::Hearing>,
    /// Whether the last sound was handed to this machine's player for want of the helper, which
    /// the title says until the next sound, for [`Self::sounding`]'s reason (ADR 3417).
    pub(crate) handed_on: bool,
    /// The bar of how much of the frame in flight the processor has drawn, or nothing — ADR 1811's
    /// bar carrying the draw's share once the read is over (ADR 1831), in the title for
    /// [`Self::still_drawing`]'s reason. Written only when the bar changes.
    pub(crate) drawn_so_far: Option<String>,
    /// §12.9's measuring: whether a press is a point, and the points put down so far.
    ///
    /// `viewer_host::Measuring` is shared with the two native windows — when a press is a point,
    /// and what the answer says — and what is this host's is the press and the title bar
    /// (ADR 1191).
    pub(crate) measuring: viewer_host::Measuring,
    /// What the title bar says about the path being measured, or nothing.
    ///
    /// Beside [`Self::still_drawing`] and for its reason: this window has no status band, so a
    /// sentence a person is reading while they click goes where this host already puts what a
    /// page could not draw.
    pub(crate) measured: String,
    /// The renders `viewer-core` has asked for, one per page of Table 29's arrangement, in page
    /// order — kept so an expose can redraw them.
    ///
    /// **A list since ADR 0442.** `Command::Layout`'s five continuous and two-page values put
    /// several pages in one window and the core asks for one render apiece; a host holding the
    /// newest would draw a column with a hole in it. What takes an entry *out* is
    /// [`App::arrangement`]: `Query::PageGeometry` answers `Answer::None` for a page the
    /// arrangement no longer shows, which is the only thing this host needed in order to follow a
    /// scroll and is why obeying the clause added no message to the boundary.
    pub(crate) requests: Vec<viewer_core::RenderRequest>,
    /// The tokens of those requests the core has not yet been told about.
    ///
    /// One per page rather than one flag, because an arrangement has one outstanding request per
    /// page on the screen and the token is what says which page an answer is about. Drained when
    /// a frame reaches the window.
    pub(crate) unacknowledged: Vec<viewer_core::RenderToken>,
    /// The page and placement last put on the screen, for §12.4.4's transition to draw from.
    ///
    /// **The page being left, exactly where it was.** A transition is a picture between two
    /// pages, and by the time `Event::Transition` arrives the core has already moved on — so the
    /// outgoing page is this, kept at the moment it was presented rather than reconstructed
    /// afterwards from a geometry that now describes the page arriving.
    pub(crate) presented: Option<(Arc<pdf_render::DisplayList>, TargetSpec)>,
    /// §12.4.4's presentation, while `p` has one running. `None` is a window reading a document.
    pub(crate) presentation: Option<Presentation>,
    /// §12.6.4.15's transition action in a window that is *not* presenting, while one is drawing.
    ///
    /// A field of its own rather than a second reason for [`App::presentation`] to be `Some`,
    /// because the existence of that value is what presentation mode means in this window — the
    /// arrow keys walk §12.4.4.2's states, Escape comes back, and none of that is asked for by an
    /// action's transition. §12.6.4.15 states no mode at all: a processor "shall render the state
    /// of the page viewing area as it exists after completion of the previous action and display
    /// it using a transition specified in the action dictionary". So this is the same clock and
    /// the same frames under the other clause, and it is dropped the turn it runs out (ADR 1216).
    pub(crate) effect: Option<Presentation>,
    /// Whether winit last said the window is occluded — hidden from view entirely
    /// (`WindowEvent::Occluded`). One of the two words this window reads for "nobody can see
    /// it"; [`App::window_hidden`] is both.
    pub(crate) occluded: bool,
    /// Whether §12.4.4.1's clock is parked because nobody can see the window (ADR 2300's rule,
    /// which `viewer_host::PresentationPump::window_shown` keeps for the other three windows).
    pub(crate) hidden: bool,
    /// Table 29's `/PageMode /FullScreen`, §12.2's chrome flags, and the way back out.
    ///
    /// **The window a presentation had never had.** Which of Table 147's flags this window is
    /// obeying and which page mode §12.2 says to come back to are decided by
    /// [`viewer_host::Presenting`], shared with the other two hosts because none of it is a fact
    /// about winit; what is this host's is `set_fullscreen` and the key that asks for it. ADR 0470.
    pub(crate) presenting: viewer_host::Presenting,
    /// Whether the document in front asked §12.2's `/CenterWindow` of a platform that places
    /// windows itself — a Wayland compositor — so the title says the window is not centred, as
    /// `viewer_host::native_window`'s windows say it (`NOT_CENTRED_TITLE`).
    pub(crate) uncentred: bool,
    /// Table 29's arrangement as this window last asked for it — what `l` cycles from.
    ///
    /// The *document's* value until somebody presses the key, because §7.7.2 states the layout a
    /// document opens in and says nothing about what a reader chooses afterwards.
    pub(crate) layout: pdf_model::viewer_preferences::PageLayout,
    /// How the person had the window look, in words or in their file of settings (ADR 11240).
    pub(crate) look: viewer_host::kept_settings::Look,
    /// Where what the person changes is kept.
    pub(crate) keeper: viewer_host::kept_settings::Keeper,
    /// A transition named but not yet begun, waiting for the arriving page's own display list.
    ///
    /// See [`App::arm_transition`]: the core settles after the page turn, so the render request
    /// for the page being moved to arrives one event *after* the transition that names it.
    pub(crate) arming: Option<pdf_model::navigation::Transition>,
    /// Where the pointer last was, in device pixels.
    ///
    /// `winit` reports movement and clicks as separate events, so a click needs the position
    /// remembered from the last `CursorMoved` — the click itself carries none.
    pub(crate) cursor: (f64, f64),
    /// What to say about what is happening, from `--trace`.
    ///
    /// A viewer that will not draw a page has to be able to say how far it got, and the four
    /// steps between a key press and a frame — command, interpretation, draw, present — are
    /// invisible from outside the process. This makes them visible, in order, with a duration
    /// apiece and a clock; the *last line printed* is the step that did not finish.
    pub(crate) trace: Trace,
    /// Every frame this run has drawn, for the summary printed when it exits.
    pub(crate) frames: FrameLog,
    /// Whether the window is showing a reprojection, and what it would take to draw the next one.
    ///
    /// **A view change whose frame takes most of a second used to move nothing at all.** This is
    /// the state behind [`crate::stale`]: the view the last real frame drew, what it cost, and
    /// whether what is on the screen right now is the real thing. It lives here rather than in
    /// `viewer-core` because the knowledge is a presenter's — when a frame was asked for, when it
    /// arrived, and what the last one cost — and because nothing that judges a picture may ever
    /// be able to reach an approximate one (`doc/todo/37` rule 2, ADR 0378).
    pub(crate) stale: crate::stale::Stale,
    /// How often this window may present, and when it next may.
    ///
    /// **`doc/todo/36`**: the presenter is a clock rather than a reaction, and this is the clock.
    /// It is the surface's own refresh rate from the moment there is a window (`resumed`), and
    /// `doc/todo/36`'s floor of 60 Hz until then and on a display that states none. Nothing wakes
    /// for it — `about_to_wait` arms it only while a frame is owed — so an idle window costs
    /// exactly what it did before this field existed.
    pub(crate) cadence: crate::cadence::Cadence,
    /// Whether to draw with `render-cpu` rather than the graphics device, from `--cpu`.
    ///
    /// The same rasteriser the reference oracle is built on, and the same one that draws a page
    /// the device refuses. As a *flag* it is a diagnostic a person can pull without a debugger:
    /// if a page appears under `--cpu` and not without it, the difference is the device.
    ///
    /// **And it now decides whether there is a device at all.** A run with this flag creates no
    /// instance, selects no adapter and makes no device, and presents through
    /// [`viewer_ui::software::SoftwareSurface`] instead — so it is also the answer to a driver
    /// that will not load, which is what the project owner needed it to be and what it was not.
    /// ADR 0221.
    pub(crate) processor: bool,
    /// How many whole pages this window retains a low-resolution picture of, from
    /// `--proxy-pages`.
    ///
    /// **A host's setting and it could not be anything else** (`doc/todo/37`, ADR 0443). The
    /// pictures are stand-ins, so rule 2 keeps everything that makes one inside this binary: a
    /// count that became a `Command` or a field of a boundary type would make a wrong picture
    /// visible to the tree that judges pictures. It sits beside [`Self::processor`] and
    /// [`Self::backend`] for the same reason those do.
    pub(crate) proxy_pages: usize,
    /// Which coverage lane draws the page, from `--coverage`: the magnification
    /// policy, or one lane pinned for a measuring session.
    pub(crate) coverage: crate::arguments::CoverageChoice,
    /// The lane the last asked frame used — the sticky half of
    /// [`viewer_device::lane::lane_for`], so a chrome-only ask keeps its replay.
    pub(crate) lane: Option<raster_gpu::Coverage>,
    /// Magnifications the atlas has drawn (linear parts, by bits, newest last, at most
    /// eight) — the revisit half of [`viewer_device::lane::lane_for`].
    pub(crate) atlas_saw: Vec<[u32; 4]>,
    /// The settled frame's resolution factor, from `--supersample`: 1 off, 2 on.
    ///
    /// A host's setting for [`Self::proxy_pages`]'s reason: what it changes is how a
    /// picture is *presented*, which is this binary's alone, and nothing a gate could
    /// link to. The device path reads it; `--cpu` ignores it, because the composing
    /// thread draws at window resolution by construction.
    pub(crate) supersample: u32,
    /// The driver stack asked for, from `--backend` or from
    /// [`DEFAULT_BACKEND`](crate::arguments::DEFAULT_BACKEND).
    ///
    /// Kept past `main` for one job: `resumed` needs it to say what was asked for when no adapter
    /// matched, and to decide between refusing and falling back.
    pub(crate) backend: Option<Backend>,
    /// Whether a person named [`App::backend`] or this program defaulted to it.
    ///
    /// **A backend a person named is honoured or refused; one this program chose gives way.** A
    /// machine that has no adapter for the flag is a question with an answer — "this machine has
    /// no such adapter, here is what it has" — and answering it beats starting on a stack the
    /// person was trying to avoid. A machine that has no adapter for the *default* is a machine
    /// this project guessed wrong about, and it gets a note and every backend.
    pub(crate) backend_asked_for: bool,
    /// Whether the button is down, which is what separates a move from a drag.
    pub(crate) dragging: bool,
    /// Whether the platform's command modifier is held — Ctrl, or ⌘ on macOS — which is what
    /// separates a wheel scroll from a wheel zoom.
    ///
    /// `winit` reports a modifier change as its own event and puts nothing in the wheel's, so a
    /// host that wants to know has to remember. Ctrl + wheel is a convention rather than a
    /// clause, and it is the one every desktop viewer has converged on. ADRs 0166, 2856.
    pub(crate) control: bool,
    /// Whether Alt is held, for the shared table's rows with it.
    pub(crate) alt: bool,
    /// Whether shift is held, which is the only thing that distinguishes §12.5.1's tab from
    /// its shift-tab: winit reports one key for both.
    pub(crate) shift: bool,
    /// Where the touchpad's two-finger double tap goes back to, once it has gone in (ADR 2856).
    pub(crate) smart_zoom: viewer_host::SmartZoom,
    /// Whether anything a person did is unsaved.
    pub(crate) dirty: bool,
    /// §7.6.4.1's attempts, counted by [`viewer_host::Asking`] so that three hosts count alike.
    pub(crate) asking: viewer_host::Asking,
    /// Whether the open document still owes what it says about *itself*.
    ///
    /// Asked for once the first frame is on the screen rather than as part of opening, because
    /// §12.8's answer digests the signed part of the file and `CLAUDE.md` principle 2 keeps that
    /// off a launch — which is the very figure `crates/viewer-ui/tests/launch_path.rs` measures
    /// on this host's own `open_document`. [`viewer_host::report::Due`] is the rule. ADR 1044.
    pub(crate) report_due: viewer_host::report::Due,
    /// Whether the document in front still owes Table 29's `/PageMode` its first obeying.
    ///
    /// A document opened behind the one showing is not displayed, and `/PageMode` is "how the
    /// document shall be displayed when opened", so its full screen and its panel wait for the
    /// pump that first brings it to the front (ADR 1303).
    pub(crate) catalog_due: bool,
    /// §7.6.4.1's prompt, over the page — this host's own, because it has no toolkit to ask.
    pub(crate) password: viewer_ui::chrome::PasswordCard,
    /// `CLAUDE.md`'s *ask* level, over the page, for the same reason one line up.
    pub(crate) question: viewer_ui::chrome::QuestionCard,
    /// The settings, and what this document may do, on a card this window draws for itself (ADR 11346).
    ///
    /// The `r` key puts the second up. A window with no menu bar is still a window a reader must be able
    /// to turn a document's restrictions off in, which `CLAUDE.md` says shall always be possible
    /// (ADR 1145).
    pub(crate) menu: viewer_ui::chrome::SettingsCard,
    /// The row of tools, the bar of the task and the tool in the hand (ADRs 10752, 11297).
    pub(crate) tool_state: crate::tools::ToolState,
    /// *Find a Command…*, which in this window without menus is the menu (ADRs 10761, 11166).
    pub(crate) commands: viewer_ui::chrome::CommandCard,
    /// The menu of a right click, while one is open (ADR 11212).
    pub(crate) context_menu: Option<crate::context_menu::OpenMenu>,
    /// What the program has to say, one line above the page (ADR 11213).
    pub(crate) messages: viewer_host::message_line::Messages,
    /// Whether that line has a row of its own.
    pub(crate) room: viewer_host::message_line::room::Room,
    /// What this window keeps of the line between two frames.
    pub(crate) line: crate::message_line::LineState,
    /// The words of *Notices*, while they and not the licences are on the card of [`Self::about`].
    pub(crate) notices: Option<crate::message_line::Said>,
    /// Whether text under a null `/Font` entry is drawn in the substitute, held for `guidelines`'
    /// reason.
    pub(crate) null_font_substitute: bool,
    /// Whether this window has said yet that turning the view leaves the file as it is.
    pub(crate) turn_note: viewer_host::TurnNote,
    /// The two policies that menu edits: this window's levels, and what the open document departs
    /// from them in.
    ///
    /// The menu's third group, what a document asks this machine to do, is held here too: §12.6.4.8's
    /// link at `--links=`'s level and §12.6.4.3's file beside at `--remote-documents=`'s, each read
    /// where this window does the act (ADRs 1155, 1227, 6693).
    pub(crate) restrictions: viewer_host::Restrictions,
    /// §12.7.6.2's submissions on the wire, each on a thread of its own, and the answers that have
    /// come back — collected when the thread wakes this loop (ADR 1291).
    pub(crate) submitter: viewer_host::submit::Submitter,
    /// Which file stands in each tab, by which a question is known to be about one that has gone
    /// (ADR 9837).
    pub(crate) files: viewer_host::asker::Files,
    /// The conversion `--archive` chose, or the person chose in the three steps, which
    /// the archive key asks for (ADRs 1954, 11667).
    pub(crate) archive: Option<viewer_core::Archiving>,
    /// Which card each key was pressed at, so that none answers a card it was pressed before (ADR
    /// 10370).
    pub(crate) cards: viewer_host::card_keys::CardKeys,
    /// The document whose bytes are asked for to begin the three steps with.
    pub(crate) archive_steps_for: Option<viewer_core::DocumentId>,
    /// What the person chose in them, and answered for this document.
    pub(crate) archive_kept: Option<(viewer_core::DocumentId, viewer_host::archiving::steps::Kept)>,
    /// The password each open document was opened with, which a conversion opens the file again
    /// with (ADR 1967).
    pub(crate) kept: viewer_host::password::Kept,
    /// The conversions running, each on an `archive` thread of its own that wakes this loop when
    /// it is done — collected where a server's answer is (ADR 1954).
    pub(crate) converter: viewer_host::archiving::Converter,
    /// The reader's words for whom this reader believes, which the trusted lists' fetch writes
    /// into and reads again (ADR 2886).
    pub(crate) trusting: viewer_host::Trusting,
    /// The words the reader said, as the settings have them now: what a change of one of them is told the
    /// viewer beside (`settings.rs`).
    pub(crate) reader: viewer_host::ReaderWords,
    /// Whether another window changed a setting since this one looked, once it listens (ADR 11347).
    pub(crate) settings_news: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// What is asked of the issuers of certificates (ADR 11487).
    pub(crate) issuers: viewer_host::issuers::Issuers,
    /// The trusted lists' refresh, on a thread of its own that wakes this loop when it is done —
    /// collected where a server's answer is (ADR 2886).
    pub(crate) refresher: viewer_host::trusted_list_fetch::Refresher,
    /// What the standing question is about.
    ///
    /// Kept for [`App::locked`]'s reason one field down — the card is answered on a later turn of
    /// the event loop than the one that put it up — and `None` while nothing is outstanding, so
    /// that a card dismissed twice answers once.
    pub(crate) asked: Option<Pending>,
    /// The cards documents raised and this window has not put up yet, in the order raised: held
    /// while it presents full screen (ADR 2329) and while another card is up (ADR 9741).
    pub(crate) held: viewer_host::question_queue::QuestionQueue<Pending>,
    /// When a script's question on the card stops being asked if nobody answers it, where one is
    /// up: the loop wakes then and sends a tick of no time, so that the viewer asks and the card
    /// is dropped as the wait runs out rather than at the person's next key (ADR 1643).
    pub(crate) script_wait: Option<std::time::Instant>,
    /// When this window last told the core that time passed for a document's script timers, while
    /// no presentation's clock does (ADR 1702).
    pub(crate) script_ticker: viewer_host::script_timers::Ticker,
    /// Why there is no document, where there is none — `Event::OpenFailed`, or a page tree with no
    /// leaves. **Held rather than a `std::process::exit(1)`**, so that this host says the sentence
    /// and stays up as the other two do (ADR 0564).
    pub(crate) refused: viewer_ui::chrome::Refusal,
    /// Whether this window has ever put chrome up over no page at all.
    ///
    /// What it decides is what an *empty* overlay list means on a window with no page:
    /// before the first such frame it means the launch path — present nothing, so that no blank
    /// frame goes up in front of page one — and after it, take the chrome away. See
    /// [`App::without_a_page`](crate::surface).
    pub(crate) drawn_without_a_page: bool,
    /// Which document the prompt is about, from [`viewer_core::Event::PasswordRequired`].
    ///
    /// Kept because the card is answered on a later turn of the event loop than the one that put
    /// it up: the identity is the *host's* by construction (`Command::Open` names it), so it is
    /// carried rather than re-derived.
    pub(crate) locked: Option<viewer_core::DocumentId>,
    /// The fonts this program draws its own text with, or why it cannot.
    ///
    /// An `Option` because a build whose compiled-in faces will not parse must still show the
    /// document: the panel is chrome and the page is the point. The refusal is printed once.
    pub(crate) chrome: Option<Chrome>,
    /// The three lists a document keeps about itself, as this program draws them.
    pub(crate) panel: Sidebar,
    /// `/NOTICE`, over the page, which is the About panel the owner asked for.
    pub(crate) about: About,
    /// The find bar, and what a search has said. Opened with `/`.
    pub(crate) find: FindBar,
    /// The search the document in front has running, whose pages left to read are what makes the
    /// loop ask for another step: `viewer-core` reads one page per `Find::Continue` and this host
    /// pumps them from its own event loop, so the window keeps drawing while a thousand-page
    /// document is searched. The document's rather than the window's, because the core steps the
    /// plan of the document in front (ADR 9765).
    pub(crate) search: viewer_host::finding::Search,
    /// Whether the search has just found a word that the bar, which lies over the page's top, may
    /// cover: looked at once no page is being read, which is when the word is selected and has a
    /// place (ADR 9770).
    pub(crate) found_under_the_bar: bool,
    /// When the find bar's progress count was last repainted, for
    /// [`SEARCH_PROGRESS`](crate::find::SEARCH_PROGRESS).
    ///
    /// A clock, in a host, which is where `doc/ui-boundary.md` puts one: rule 3 leaves
    /// `viewer-core` without one precisely so that a host can spend its own.
    pub(crate) searched_at: Option<std::time::Instant>,
    /// §12.3.3's outline, taken when the document comes to the front.
    ///
    /// Copied out of the queries rather than asked for per frame, and not for speed: the outline is
    /// a property of an immutable document that no edit reaches, and what moves the files says so
    /// (`Event::AttachmentsChanged`) — which is exactly not true of §8.11's layers, whose whole
    /// point is that a click changes them, so those are asked for every time.
    pub(crate) outline: pdf_model::outline::Outline,
    /// §7.11.4's embedded files, and those of the page in view: taken with the outline, and again
    /// whenever `Event::AttachmentsChanged` says that a page turn or an edit moved them (ADR 9766).
    pub(crate) attachments: Vec<pdf_model::attachment::Attachment>,
    /// §14.13.2's associated files outside the document, from `Query::ExternalFiles`, taken
    /// with [`Self::attachments`] and listed after them (ADR 2799).
    pub(crate) external_files: Vec<pdf_model::attachment::ExternalAssociatedFile>,
    /// §12.4.3's article threads, likewise: `Query::Articles` reads them on demand and the list
    /// belongs to a document that no edit reaches.
    pub(crate) articles: Vec<pdf_model::article::Thread>,
    /// §12.3.5's collection, where the catalog states one — read once, like the rest.
    ///
    /// `None` for every document anyone has opened. Where it is `Some`, the files tab draws
    /// §12.3.5.2's folder tree and the schema's columns instead of a flat list, and §12.3.5.1's
    /// resolved `/D` decides which of its rows is the document the file says to open on, and
    /// Table 153's `/Sort` the order they stand in.
    pub(crate) collection: Option<(
        pdf_model::collection::Collection,
        pdf_model::collection::Initial,
        Vec<String>,
    )>,
    /// §14.3.3's Table 349, likewise.
    pub(crate) information: pdf_model::metadata::Information,
    /// Which document's own words those are, and how often this sitting changed them.
    pub(crate) said_of: Option<(viewer_core::DocumentId, u64)>,
    /// §14.3.2's metadata stream, read — `None` where the catalog names none.
    ///
    /// **Three states rather than a `bool`**, because `pdf_model::xmp` gives `viewer-core`
    /// something to answer with (ADR 0186). The three states matter to a host and only to a host: a
    /// document that states no metadata and one whose metadata this program could not read get two
    /// different sentences in the properties tab.
    pub(crate) metadata: Option<Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
    /// The field a person is typing into: the point on the page that named it, and where in its
    /// value the next character goes.
    ///
    /// **The host keeps the point, not the text.** §12.7.5.3's `DoNotScroll` makes a field take
    /// only as much of a value as fits its rectangle (ADR 0197), so a buffer of what had been
    /// typed would diverge from the field on the first character past the edge — while a point is
    /// a place, and the field does not move. Every keystroke re-asks `Query::FieldAt` for the
    /// value the *document* now holds and sends that value plus one character back, which makes
    /// divergence impossible rather than unlikely.
    ///
    /// **The caret is an offset and nothing more.** Where it *is* on the screen is
    /// `Query::Caret`'s answer, because the place the next character will be drawn is
    /// §12.7.4.3's arithmetic and not this host's — the same division `Query::Selection` and
    /// `Query::Focus` already draw. The offset is clamped to the value after every edit, which is
    /// what keeps it inside a value the field truncated.
    ///
    /// `None` is a host that is not typing, which is every host until somebody clicks a field.
    pub(crate) typing: Option<Typing>,
    /// What has been typed into the password field that has the keyboard, which the core answers
    /// with bullets (ISO 32000-2 §12.7.5.3, Table 231 bit 14; ADR 9520).
    pub(crate) obscured: Option<Obscured>,
    /// §12.7.5.4's choice field whose options are on the screen, if one is.
    ///
    /// **The tier-2 counterpart of a `GtkDropDown` and a `QComboBox`**, and it is state rather
    /// than a widget for the reason [`Choosing`] gives: what is kept is which field was pressed,
    /// and where its options go on the screen is derived from `Query::Fields` for every frame. A
    /// host that draws its own chrome has to hold this; a host that places somebody else's
    /// widgets has the toolkit hold it. ADR 0596.
    pub(crate) choosing: Option<Choosing>,
    /// A drop-down list a person asked for and the core has not yet granted: XFA 3.3 page 392's
    /// `preOpen` runs between the press and the display, so the list is displayed at
    /// `Event::ListOpens` and not at the press (ADR 2791).
    pub(crate) list_asked: Option<Choosing>,
    /// What Ctrl + C and Ctrl + X took out of a field — or `c` took off the page — for Ctrl + V
    /// to put back.
    ///
    /// **The program's own, beside the platform's rather than instead of it** (ADR 0519). What a
    /// field's three keys mean is the *viewer's* question — which characters, which is the range
    /// `Query::FieldSelection` draws and `Edit::SetField` replaces, and nothing about it crosses
    /// the boundary, which is ADR 0225's finding. Where those characters *go* is the platform's,
    /// and [`App::platform_clipboard`] is now that end: this string is what Ctrl + V pastes back,
    /// and every copy that fills it also offers it to the session.
    ///
    /// Kept rather than read back from the platform, and deliberately: `arboard`'s X11 backend
    /// reads a clipboard by asking whoever owns the selection and waiting for them, so a paste
    /// that went to the platform would put another program's response time inside a keystroke.
    pub(crate) clipboard: String,
    /// The session's clipboard, connected the first time somebody copies and never at startup.
    ///
    /// **Not a `String` and not this host's**: X11's `CLIPBOARD` selection, Wayland's data device,
    /// `NSPasteboard` and `OpenClipboard` are four platforms' answers to one question, and
    /// `viewer_ui::clipboard` is where the one this program builds against is named. `viewer-core`
    /// has no command for it and needs none — `Query::Selection` and `Query::LogicalSelection`
    /// already answer with the text, which is `doc/todo/30`'s claim tested for the seventh time.
    pub(crate) platform_clipboard: viewer_ui::clipboard::Clipboard,
    /// §12.5.6.6's rectangle while a person is drawing one, in the page viewport's pixels.
    ///
    /// **`Some` only between `f` and the release that ends the drag**, which is a mode a highlight
    /// does not need: a free text annotation's geometry is a box a person drew rather than text
    /// they swept, so there is nothing on the page for a press to mean until they have drawn it.
    /// `f` arms it, the next press records the first corner, and the release sends
    /// `Edit::FreeText` with both. Which key, and that there is a mode at all, are this host's —
    /// the standard describes the annotation and says nothing about how a person comes to make
    /// one.
    pub(crate) drawing: Option<Drawing>,
    /// `e`'s mode: an annotation already on the page held, moved, resized and deleted.
    ///
    /// **`viewer_host::Annotating`'s, the same state the two toolkit windows keep**, used for its
    /// arranging half alone: this window's free text is [`Self::drawing`], because its editor is
    /// drawn on its own page, but holding an annotation is the same gesture in every window and
    /// the same edits at its end (ADR 8389).
    pub(crate) arranging: viewer_host::Annotating,
    /// The box of a note on this document's page, and what was typed there and not kept.
    pub(crate) noting: viewer_host::noting::Noting,
    /// The pages chosen in the list of them (ADR 11705).
    pub(crate) choice: viewer_host::page_choice::PageChoice,
    /// Where the list of pages of the document in front stands, and how large the grid's pages are.
    pub(crate) grid: viewer_host::page_grid::Stands,
    pub(crate) grid_size: viewer_host::page_grid::GridSize,
    /// The panel was on the screen before the grid was.
    pub(crate) panel_before: bool,
    /// The small pictures of its pages, when they are looked at again, and whether one came.
    pub(crate) page_pictures: viewer_host::page_pictures::PagePictures,
    pub(crate) pictures_due: Option<std::time::Instant>,
    /// The last page that was pressed, where and when: a second press at once there is a double click, for the
    /// same page though the first may have scrolled the list.
    pub(crate) page_pressed: Option<(usize, (f32, f32), std::time::Instant)>,
    /// When the panel's edge was pressed last, for the same.
    pub(crate) edge_pressed: Option<std::time::Instant>,
    /// The list of all its comments (ADR 11378).
    pub(crate) comments: viewer_host::comment_list::CommentList,
    /// The button held down in the list of pages.
    pub(crate) page_held: Option<crate::choosing::Held>,
    /// The pages being looked at for *Empty Pages* and *Pages of the Same Size*.
    pub(crate) pages_looked_at: Option<viewer_host::page_choice::looking::Looking>,
    /// The places marked to be blacked out, as the line has them.
    pub(crate) black_out: viewer_host::blackout::BlackOut,
    /// Where that list is scrolled and what is typed in.
    pub(crate) comments_pane: viewer_ui::chrome::CommentsPane,
    /// The finds of the words in the bar (ADR 11481), when they are looked at again, and where their list
    /// is scrolled.
    pub(crate) finds: viewer_host::find_list::FindList,
    /// Likewise.
    pub(crate) finds_due: Option<std::time::Instant>,
    /// Likewise.
    pub(crate) finds_pane: viewer_ui::chrome::FindsPane,
    /// The bar at this document's marked words.
    pub(crate) marked_bar: viewer_host::marked_bar::MarkedBar,
    /// This window's half of the two: the caret, and what has the keyboard.
    /// When the list of comments is looked at again, and whether it moved since it was drawn.
    pub(crate) comments_due: Option<std::time::Instant>,
    /// Likewise.
    pub(crate) comments_moved: bool,
    /// When a row of it was last pressed.
    pub(crate) comments_pressed: Option<std::time::Instant>,
    pub(crate) at_the_note: crate::noting::AtTheNote,
    /// The strip beside the page: who signed, and what only looks signed (ADR 11427).
    pub(crate) signatures: crate::signatures::Signatures,
    /// The name a person's notes bear, and whether they were asked for one.
    pub(crate) preferences: viewer_host::Preferences,
    /// Whether §8.11.4.5's print operation is running, which is what this window shows while it is.
    ///
    /// **This host shows what would print, and prints from a panel of its own.** There is no
    /// toolkit here and therefore no toolkit print dialogue. While the operation stands the window
    /// is RFC 0004's preview — Table 167's bit 3 applied to the annotations, §8.11.4.5's `Print`
    /// event to the layers, §12.5.6.22's watermarks against the sheet — and the same key ends it;
    /// over it, [`Self::print_panel`] offers this machine's CUPS queues (ADR 8998).
    pub(crate) printing: bool,
    /// Answers whose act brings a document to the front, given while [`Self::printing`] stands:
    /// carried out once it has ended ([`Self::answer_what_waited_for_the_print`], ADR 9789).
    pub(crate) answered_during_the_print: std::collections::VecDeque<(Pending, bool)>,
    /// Whether [`Pending::Close`] is up or waiting, so that a second press asks no second
    /// question.
    pub(crate) close_asked: bool,
    /// RFC 0009 section 2.12's panel, from the grant until it is closed or its job ends: the
    /// queues listed, one chosen, the press's route asked of it (ADR 8998).
    pub(crate) print_panel: Option<viewer_host::print_route::panel::Panel>,
    /// The panel's job on the press's route, from the reader's go-ahead until the printer has
    /// answered: each page drawn off this loop, spooled and sent on the job's own thread (ADR 8958).
    pub(crate) press_print: Option<viewer_host::print_route::PressPrint>,
    /// Whether §10.8.3's separation simulation is on, which is this reader's preference.
    ///
    /// Held here rather than asked of the core for `printing`'s reason turned round: the core
    /// holds the *answer* it was last given and this is the window's record of what it told it,
    /// so a toggle knows which way to go and the menu knows what to show. `--separations=` sets
    /// what it starts at (ADR 1228).
    /// Where the language a save states for what this reader types comes from: `--typing-language`,
    /// or none, said at the first save that would state one, because this window cannot ask
    /// (ADRs 4957, 5125).
    pub(crate) typing_language: viewer_host::typing::Typing,
    pub(crate) separations: bool,
    /// Whether §14.11.2.2's guidelines are on, held for `separations`' reason; off when the window
    /// opens (ADR 2440).
    pub(crate) guidelines: bool,
    /// §12.3.4's tab: one entry per page, with its label and its decoded thumbnail.
    ///
    /// **Empty until that tab is first shown**, which is principle 2 with a clause behind it:
    /// §12.3.4's NOTE says thumbnails "are not required, and can be included for some pages and
    /// not for others", so building this list means decoding every miniature a document carries,
    /// and a document opens at a page rather than at a contact sheet. Filled once and kept,
    /// because a thumbnail is a property of an immutable document — the same argument the
    /// outline and the attachments are cached under, and exactly not the layers'.
    pub(crate) pages: viewer_host::Miniatures<pdf_render::Image>,
    /// §12.3.6's preview pictures for §12.3.5's attachments, by `/EmbeddedFiles` key.
    ///
    /// Empty until the files tab draws a layout made of pictures of the attachments — Table 160's
    /// `FilmStrip`, `FreeForm` and `Linear` — because a preview is an embedded document opened and
    /// a page's `/Thumb` decoded, which is exactly the eager work `CLAUDE.md` section 2 forbids on
    /// the launch path. Filled and kept for the same reason the pages are: an attachment's picture
    /// is a property of an immutable document.
    pub(crate) previews: viewer_host::panel::Previews<pdf_render::Image>,
    /// How many rows §12.3.4's tab has, which is the document's page count.
    pub(crate) page_count: usize,
    pub(crate) state: Option<State>,
    /// The thread opening the document, until the window and the device have been brought up and
    /// the document is ready.
    ///
    /// `None` from the moment it is joined — in `resumed`, for a document ready inside
    /// `viewer_host::drawing::WARN`, or on the [`viewer_host::loading::TICK`] that finds it ready
    /// for one that is not (ADR 1811). So every later event, command and query sees an ordinary
    /// `Seat`, and what this file knows of the thread is the bar [`Self::loading`] carries.
    pub(crate) opening: Option<viewer_host::Loading<crate::Opened>>,
    /// Page one drawn while it is read, on the opening thread at the target the window's size
    /// foretells (ADR 1855): told the window's size, shown while the document opens, and handed to
    /// the window's renderer — or, under `--cpu`, its composer — when the document is taken in.
    /// `None` once it has been handed over.
    pub(crate) ahead: Option<viewer_host::Ahead>,
    /// A page turn's read, out on a thread of its own with the page drawn beside it, until the
    /// loop takes it in (ADRs 2344, 2360): [`App::turn`] hands it out and `App::take_the_turn`
    /// takes it in.
    pub(crate) turning: Option<viewer_host::loading::Turning>,
    /// Whether frames go up while [`Self::turning`] is out: the view has moved over the pages
    /// already read since it was where a turn put it (ADR 10139). False for a turn's own read,
    /// whose frame waits for the page the turn is to (ADR 2360).
    pub(crate) moved_beside_the_read: bool,
    /// Whether what a person types still goes where they are typing.
    pub(crate) keyboard: crate::typing::Keyboard,
    /// The page the reader comes to next, read on a thread of its own while the window rests or
    /// scrolls, until the loop takes it in (`doc/questions/A1203`, ADRs 4227 and 10246):
    /// `App::read_ahead`.
    pub(crate) reading_ahead: Option<viewer_host::loading::ReadingAhead>,
    /// The moves of the view a person asked for before the document was there (ADR 11574).
    pub(crate) before_the_document: viewer_host::before_the_document::BeforeTheDocument,
    /// The commands that came behind a turn whose read is out — a second turn, and every command
    /// after it — handed on in order once the read is in (ADR 2344).
    pub(crate) behind_the_turn: std::collections::VecDeque<viewer_host::in_order::Behind>,
    /// The presses among them that are this window's own, until each is decided or given up (ADR 10734).
    pub(crate) presses: crate::typing::Keeping,
    /// The page a free text rectangle's first corner was put down on, while the rest is drawn.
    pub(crate) drawn_on: Option<viewer_host::in_order::Given>,
    /// Whether page one has been put up as it is read, which the launch timeline marks once.
    pub(crate) read_shown: bool,
    /// What the title says about a document still opening past `WARN`, or nothing.
    ///
    /// Kept so that a tick rewrites the title only when the sentence changes.
    pub(crate) loading: Option<String>,
    /// The thread creating the graphics instance, which is 80% of what bring-up blocks for.
    ///
    /// **`None` under `--cpu`, where it was never spawned** — the one place in this program that
    /// distinguishes "the instance is not ready yet" from "there will not be one", and both read
    /// as `None` here only because `resumed` asks `processor` first.
    pub(crate) instancing: Option<std::thread::JoinHandle<raster_gpu::LaunchInstance>>,
    /// The launch path's milestones, printed once under `--trace` when the first frame lands.
    pub(crate) launch: Launch,
    /// §14.7's structure on AT-SPI, once there is a page to put there.
    ///
    /// **`None` until the first frame has been presented**, and that is `CLAUDE.md`'s startup
    /// rule rather than laziness for its own sake: bringing this up creates a thread and a D-Bus
    /// connection, and page one may not wait behind either. Once it exists it costs nothing per
    /// page — `accesskit_unix` keeps every adapter inactive until an assistive technology is
    /// actually present, so publishing a page a screen reader is not reading is a lock and a
    /// clone. ADR 0214.
    pub(crate) accessibility: Option<viewer_accessibility::Bridge>,
    /// Whether an assistive technology was attending when [`App::attend`] last looked, which is
    /// when the window's place on the screen began to be asked for (ADR 10298).
    pub(crate) attended: bool,
    /// The page last handed to it and where it was, so that one is not rebuilt per frame.
    pub(crate) spoken: Option<crate::access::Spoken>,
    /// The card last handed to it in the page's place, or `None` where the page is what it says.
    pub(crate) card_spoken: Option<viewer_accessibility::Asked>,
    /// What wakes this event loop from a thread that is not in it.
    ///
    /// **The one thing in this program that arrives from outside the window system.**
    /// `accesskit_unix` runs its D-Bus connection on a thread of its own, so a client's action
    /// request is handed to [`App::act`] through a queue rather than through winit — and a window
    /// resting in `ControlFlow::Wait` would not come round to read it. This is winit's only answer
    /// to that, and it is the whole of what the user event carries.
    ///
    /// `None` before the loop exists, which is every path that never gets one: the constructor
    /// runs before `EventLoop::new`, and a bridge given a waker that does nothing still publishes
    /// its tree.
    pub(crate) waker: Option<winit::event_loop::EventLoopProxy<()>>,
    /// The launch document's §12.3.3 outline and §7.7.3 page tree, being read on a thread of
    /// their own while page one is drawn (`viewer_core::Preparation`, ADR 1543).
    ///
    /// `Some` from the join until the answer is taken; the panel's outline and the caption's
    /// section arrive with it rather than in front of page one. A command that closes or replaces
    /// the document drops it, which stops it (`viewer_host::Preparing`, ADR 6845).
    pub(crate) preparing: Option<viewer_host::Preparing>,
}

/// What the launch path hands the window it builds: the command line's answers, the policy the
/// reader set, and the work already under way on other threads when the window is made.
///
/// One value rather than twenty arguments, so that [`App::new`] is the one place a window's state
/// starts, for the launch path and for a test that drives the window without a display alike.
pub(crate) struct Launching {
    /// The document the launch is for.
    pub(crate) path: PathBuf,
    /// The command line's later documents, opened beside the first once page one is shown.
    pub(crate) also: Vec<viewer_host::Named>,
    /// Annex O's fragment the command line named.
    pub(crate) fragment: Option<String>,
    /// What the run traces.
    pub(crate) trace: Trace,
    /// Whether the processor draws every frame (`--cpu`).
    pub(crate) processor: bool,
    /// [`App::proxy_pages`]' value.
    pub(crate) proxy_pages: usize,
    /// [`App::supersample`]'s value.
    pub(crate) supersample: u32,
    /// [`App::coverage`]'s value.
    pub(crate) coverage: crate::arguments::CoverageChoice,
    /// [`App::backend`]'s value.
    pub(crate) backend: Option<Backend>,
    /// [`App::backend_asked_for`]'s value.
    pub(crate) backend_asked_for: bool,
    /// The restriction levels the reader set, which the menu edits.
    pub(crate) standing: viewer_host::Restrictions,
    /// [`App::archive`]'s value.
    pub(crate) archive: Option<viewer_core::Archiving>,
    /// [`App::reader`]'s value.
    pub(crate) reader: viewer_host::ReaderWords,
    /// [`App::trusting`]'s value.
    pub(crate) trusting: viewer_host::Trusting,
    /// [`App::typing_language`]'s value.
    pub(crate) typing_language: viewer_host::typing::Typing,
    /// [`App::preferences`]' value.
    pub(crate) preferences: viewer_host::Preferences,
    /// [`App::separations`]' value.
    pub(crate) separations: bool,
    /// The panel's fonts, where they loaded.
    pub(crate) chrome: Option<Chrome>,
    /// The thread opening the document, which the window joins when it has a size to give it.
    pub(crate) opening: Option<viewer_host::Loading<crate::Opened>>,
    /// Page one's drawing while it is read.
    pub(crate) ahead: Option<viewer_host::Ahead>,
    /// The thread loading the graphics driver, where the device is to draw.
    pub(crate) instancing: Option<std::thread::JoinHandle<raster_gpu::LaunchInstance>>,
    /// The launch's clock.
    pub(crate) launch: Launch,
    /// [`App::look`]'s value.
    pub(crate) look: viewer_host::kept_settings::Look,
    /// [`App::keeper`]'s value.
    pub(crate) keeper: viewer_host::kept_settings::Keeper,
}

/// Moves the corners of `quad` from the page's viewport to the window, whose corner of it is `edge`.
pub(crate) fn place_in_the_window(quad: &mut [f32; 8], edge: (f32, f32)) {
    for corner in quad.as_chunks_mut::<2>().0 {
        corner[0] += edge.0;
        corner[1] += edge.1;
    }
}

impl App {
    /// The window's state before the window exists, from what the launch path gathered.
    #[expect(
        clippy::too_many_lines,
        reason = "one field per line of the window's state, each with the reason for its first value"
    )]
    pub(crate) fn new(launching: Launching) -> Self {
        let Launching {
            path,
            also,
            fragment,
            trace,
            processor,
            proxy_pages,
            supersample,
            coverage,
            backend,
            backend_asked_for,
            standing,
            archive,
            trusting,
            reader,
            preferences,
            typing_language,
            separations,
            chrome,
            opening,
            ahead,
            instancing,
            launch,
            look,
            keeper,
        } = launching;
        Self {
            look,
            shelf: keeper.shelf(viewer_host::left_unsaved::Codec {
                encode: viewer_confined::wire::encode_command,
                decode: viewer_confined::wire::decode_command,
            }),
            remembered: keeper.files(),
            keeper,
            // No viewport until the window exists. The core renders nothing into one with no
            // extent, which is exactly right: there is nothing to render into yet.
            viewer: viewer_host::loading::viewer((0, 0)),
            // One document, and the strip draws nothing at all for one — the launch path opens
            // exactly the one document it always has, under exactly the name it always had.
            documents: viewer_host::Documents::new(
                crate::DOCUMENT,
                viewer_host::documents::label(std::path::Path::new(&path)),
            ),
            // The command line's later documents wait here until page one is on the screen
            // (`CLAUDE.md` section 2): each goes behind the first, which is the one this launch is for.
            signed_shown: 0,
            arrivals: {
                let mut arrivals = viewer_host::Arrivals::new();
                for named in also {
                    arrivals.wait(named, true);
                }
                arrivals
            },
            arrival_due: false,
            opener: FindBar::default(),
            filing: crate::filing::Filing::default(),
            keeping: viewer_host::keeping::Keeping::default(),
            save_held_for: None,
            on_paper: viewer_host::printing::on_paper::OnPaper::default(),
            copy_to: None,
            cleaner: viewer_host::clean::Cleaner::default(),
            endings: viewer_host::errand::ending::Endings::default(),
            errand: None,
            list_card: viewer_ui::chrome::ListCard::default(),
            smaller: None,
            smaller_card: viewer_ui::chrome::SmallerCard::default(),
            list_asks: None,
            lists_due: false,
            changes: crate::sidebar::Changes::default(),
            steps: viewer_host::step_pictures::StepPictures::default(),
            steps_due: None,
            steps_moved: false,
            order: viewer_host::in_order::Order::default(),
            launched: false,
            strip: viewer_ui::chrome::DocumentStrip::default(),
            leaving: false,
            previews: viewer_host::panel::Previews::new(),
            title: path.to_string_lossy().into_owned(),
            path: PathBuf::from(&path),
            fragment,
            // §12.7.6.4's import-data action names a file, and this is the only place that name is
            // allowed to mean anything: a *sibling of the document being shown*. See `supply`.
            directory: std::path::Path::new(&path)
                .parent()
                .map(std::path::Path::to_path_buf),
            caption: String::new(),
            still_drawing: None,
            on_the_processor: None,
            function_refusals: Vec::new(),
            player: None,
            sounding: None,
            video: None,
            posters: viewer_host::video::Posters::default(),
            picture: None,
            media_window: None,
            media_screens: pdf_model::media::Screens::default(),
            handed_on: false,
            hearing: None,
            drawn_so_far: None,
            measuring: viewer_host::Measuring::default(),
            measured: String::new(),
            requests: Vec::new(),
            unacknowledged: Vec::new(),
            presented: None,
            presentation: None,
            effect: None,
            occluded: false,
            hidden: false,
            // Table 147's and Table 29's own defaults — a window showing all of its chrome — replaced
            // by whatever the catalog states the moment the document opens (`App::obey_page_mode`).
            presenting: viewer_host::Presenting::default(),
            uncentred: false,
            // Table 29's own default, replaced by whatever the catalog states the moment the document
            // opens (`App::obey_page_mode`).
            layout: pdf_model::viewer_preferences::PageLayout::SinglePage,
            arming: None,
            trace,
            processor,
            proxy_pages,
            supersample,
            coverage,
            lane: None,
            atlas_saw: Vec::new(),
            backend,
            backend_asked_for,
            cursor: (0.0, 0.0),
            dragging: false,
            control: false,
            alt: false,
            shift: false,
            smart_zoom: viewer_host::SmartZoom::default(),
            dirty: false,
            asking: viewer_host::Asking::new(),
            report_due: viewer_host::report::Due::default(),
            catalog_due: false,
            password: viewer_ui::chrome::PasswordCard::default(),
            question: viewer_ui::chrome::QuestionCard::default(),
            menu: viewer_ui::chrome::SettingsCard::default(),
            commands: viewer_ui::chrome::CommandCard::default(),
            context_menu: None,
            tool_state: crate::tools::ToolState::default(),
            messages: viewer_host::message_line::Messages::default(),
            room: viewer_host::message_line::room::Room::default(),
            line: crate::message_line::LineState::default(),
            notices: None,
            null_font_substitute: false,
            turn_note: viewer_host::TurnNote::default(),
            restrictions: standing,
            submitter: viewer_host::submit::Submitter::new(),
            files: viewer_host::asker::Files::default(),
            archive,
            cards: viewer_host::card_keys::CardKeys::default(),
            archive_steps_for: None,
            archive_kept: None,
            kept: viewer_host::password::Kept::new(),
            converter: viewer_host::archiving::Converter::new(),
            trusting,
            reader,
            settings_news: None,
            typing_language,
            issuers: viewer_host::issuers::Issuers::default(),
            refresher: viewer_host::trusted_list_fetch::Refresher::new(),
            asked: None,
            held: viewer_host::question_queue::QuestionQueue::default(),
            script_wait: None,
            script_ticker: viewer_host::script_timers::Ticker::default(),
            refused: viewer_ui::chrome::Refusal::default(),
            locked: None,
            drawn_without_a_page: false,
            chrome,
            panel: Sidebar::default(),
            about: About::default(),
            find: FindBar::default(),
            search: viewer_host::finding::Search::default(),
            found_under_the_bar: false,
            searched_at: None,
            outline: pdf_model::outline::Outline::default(),
            attachments: Vec::new(),
            external_files: Vec::new(),
            articles: Vec::new(),
            collection: None,
            typing: None,
            obscured: None,
            choosing: None,
            list_asked: None,
            clipboard: String::new(),
            // Connects to nothing here, which is `CLAUDE.md`'s second principle: a clipboard is not
            // needed to show page one, so the session is not asked for one until somebody copies.
            platform_clipboard: viewer_ui::clipboard::Clipboard::new(),
            drawing: None,
            arranging: viewer_host::Annotating::default(),
            noting: viewer_host::noting::Noting::default(),
            grid: viewer_host::page_grid::Stands::default(),
            grid_size: viewer_host::page_grid::GridSize::default(),
            panel_before: false,
            page_pictures: viewer_host::page_pictures::PagePictures::default(),
            pictures_due: None,
            page_pressed: None,
            edge_pressed: None,
            choice: viewer_host::page_choice::PageChoice::default(),
            page_held: None,
            pages_looked_at: None,
            comments: viewer_host::comment_list::CommentList::default(),
            black_out: viewer_host::blackout::BlackOut::default(),
            comments_pane: viewer_ui::chrome::CommentsPane::default(),
            marked_bar: viewer_host::marked_bar::MarkedBar::default(),
            comments_due: None,
            finds: viewer_host::find_list::FindList::default(),
            finds_due: None,
            finds_pane: viewer_ui::chrome::FindsPane::default(),
            comments_moved: false,
            comments_pressed: None,
            at_the_note: crate::noting::AtTheNote::default(),
            signatures: crate::signatures::Signatures::default(),
            preferences,
            printing: false,
            answered_during_the_print: std::collections::VecDeque::new(),
            close_asked: false,
            print_panel: None,
            press_print: None,
            separations,
            guidelines: false,
            pages: viewer_host::Miniatures::new(),
            page_count: 0,
            information: pdf_model::metadata::Information::default(),
            said_of: None,
            metadata: None,
            state: None,
            opening,
            ahead,
            turning: None,
            moved_beside_the_read: false,
            keyboard: crate::typing::Keyboard::default(),
            reading_ahead: None,
            before_the_document: viewer_host::before_the_document::BeforeTheDocument::default(),
            behind_the_turn: std::collections::VecDeque::new(),
            presses: crate::typing::Keeping::default(),
            drawn_on: None,
            read_shown: false,
            loading: None,
            instancing,
            launch,
            frames: FrameLog::default(),
            stale: crate::stale::Stale::default(),
            // Replaced with the surface's own rate the moment there is a window; `doc/todo/36`'s
            // floor until then, which is what a program with no display to ask presents at.
            cadence: crate::cadence::Cadence::default(),
            accessibility: None,
            attended: false,
            spoken: None,
            card_spoken: None,
            waker: None,
            preparing: None,
        }
    }
}

impl App {
    /// The window's extent in device pixels and its scale factor, once there is a window.
    pub(crate) fn window(&self) -> Option<(u32, u32, f32)> {
        let state = self.state.as_ref()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        let scale = state.window.scale_factor() as f32;
        Some((state.size.0, state.size.1, scale))
    }

    /// How many device pixels down the left edge the panel occupies.
    ///
    /// **The page's viewport is the window less this.** A panel drawn *over* the page would
    /// hide part of it and leave the core centring the page behind the panel; telling the core
    /// about the smaller viewport instead is what makes a fitted page fit what is visible. It
    /// also means every coordinate crossing the boundary — a pointer going in, a selection quad
    /// coming out — is offset by exactly this and nothing else.
    pub(crate) fn inset(&self) -> u32 {
        self.window()
            .map_or(0, |(_, _, scale)| self.panel.inset(scale))
    }

    /// Where the page's viewport begins in the window, in device pixels: right of the panel and beneath
    /// the row of the line above the page (ADR 11213).
    pub(crate) fn corner(&self) -> (f32, f32) {
        // Before there is a window nothing is drawn at any scale, the panel neither.
        self.viewport_in(self.window().unwrap_or((0, 0, 0.0))).0
    }

    /// The page's viewport in a window of `window`'s extent and scale: where it begins and how large
    /// it is.
    pub(crate) fn viewport_in(&self, window: (u32, u32, f32)) -> ((f32, f32), (u32, u32)) {
        let (width, height, scale) = window;
        let (left, top) = (self.panel.inset(scale), self.room.row());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a panel's width and a line's height in pixels, which are hundreds"
        )]
        let corner = (left as f32, top as f32);
        let size = (
            width
                .saturating_sub(left)
                .saturating_sub(self.signatures.strip.width())
                .max(1),
            height.saturating_sub(top).max(1),
        );
        (corner, size)
    }

    /// Tells the core how much of the window is the page's, after the panel or the line above the page
    /// appeared or went. Either moves the page, so the line's row is what the lines want now (ADR 11214).
    pub(crate) fn resize_page(&mut self) {
        let Some((width, height, scale)) = self.window() else {
            return;
        };
        self.give_the_line_its_row();
        self.follow_the_signatures();
        self.dispatch(Command::Resize {
            width: self.page_width(width),
            height: height.saturating_sub(self.room.row()).max(1),
            scale,
        });
        self.redraw();
    }

    /// Whether the pointer is over the panel rather than over the page.
    pub(crate) fn over_panel(&self) -> bool {
        let (across, down) = at(self.cursor);
        if self.grid.is_open() {
            let wide = self
                .window()
                .map_or(0, |(width, _, _)| self.page_width(width));
            return down >= self.panel_top() && f64::from(across) < f64::from(wide);
        }
        let edge = self.corner().0;
        edge > 0.0 && across < edge && down >= self.panel_top()
    }

    /// Where the panel begins: beneath the row of tools and the find bar, which would cover its tabs.
    pub(crate) fn panel_top(&self) -> f32 {
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let covered = self.tools_height() + self.find_covers(scale);
        // The grid stands in the page's place, beneath the line above the page.
        if self.grid.is_open() {
            covered.max(self.corner().1)
        } else {
            covered
        }
    }

    /// The pointer as the panel has it.
    pub(crate) fn in_the_panel(&self) -> (f32, f32) {
        let (across, down) = at(self.cursor);
        (across, down - self.panel_top())
    }

    /// How tall the panel is and at which scale, once there is a window.
    pub(crate) fn panel_extent(&self) -> Option<(u32, f32)> {
        let (_, height, scale) = self.window()?;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the height of two rows of buttons in whole pixels, which is tens"
        )]
        let row = self.panel_top() as u32;
        Some((height.saturating_sub(row), scale))
    }

    /// Which tab of the strip of open documents is at `at`, in the window's device pixels.
    pub(crate) fn tab_under(&self, (across, down): (f32, f32)) -> Option<usize> {
        let (width, _, scale) = self.window()?;
        if !self.strip_shown() {
            return None;
        }
        let at = (across, down - self.tools_height());
        self.strip.tab_at(at, width, scale)
    }

    /// A window point in the page's own viewport, which begins where the panel ends and beneath the
    /// line.
    pub(crate) fn on_page(&self, cursor: (f64, f64)) -> (f32, f32) {
        let corner = self.corner();
        let (x, y) = at(cursor);
        (x - corner.0, y - corner.1)
    }

    /// Asks the window to draw again, where there is one.
    pub(crate) fn redraw(&self) {
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }

    /// Writes the title bar from every state it carries, through [`crate::title::composed`] —
    /// the one composer, so that no state's sentence is lost to another's write (ADR 8341).
    ///
    /// What the pages on screen could not draw is a count rather than the list: a page may report
    /// dozens of items and a title bar that scrolls off the screen tells a person less than a
    /// number does. The items themselves are printed, in the core's own words. **Asked rather than
    /// counted from the event**, since Table 29's arrangements were obeyed: the events arrive one
    /// page at a time as each is interpreted, so a title written from the last of them would say
    /// what one page of a column of four could not draw. `Seat::undrawn` answers for every page
    /// on the screen, and leaves out the repairs, which took nothing off a page (ADR 11118).
    pub(crate) fn retitle(&self) {
        if let Some(state) = self.state.as_ref() {
            state.window.set_title(&crate::title::composed(
                self.dirty,
                &self.named(),
                &self.caption,
                &self.said_about_the_drawing(),
                self.viewer.undrawn(),
            ));
        }
    }

    // -------------------------------------------------------------------------------------
    // The strip of open documents (ADR 1264). The order, the names and the picture are this
    // window's; `viewer_host::Documents` is the bookkeeping the three hosts share.
    // -------------------------------------------------------------------------------------

    /// Takes everything this window holds about the document in front, ready to be parked.
    ///
    /// The pair with [`Self::unpark`]: this constructs [`Showing`] and that destructures it, so a
    /// field added to it fails to compile in both and cannot be left behind.
    ///
    /// The button's release goes to whatever is in front by then, so a drag ends here — but not where the
    /// front is left only for a moment (`temporary`), for a document opened behind that gives it back in
    /// the same turn (ADR 10373).
    fn park(&mut self, temporary: bool) -> Showing {
        if !temporary {
            self.arranging.end_the_drag();
        }
        self.no_note_in_sight();
        if matches!(self.drawing, Some(Drawing::From(_))) {
            self.drawing = Some(Drawing::Armed);
        }
        Showing {
            title: std::mem::take(&mut self.title),
            path: std::mem::take(&mut self.path),
            fragment: self.fragment.take(),
            directory: self.directory.take(),
            caption: std::mem::take(&mut self.caption),
            measuring: std::mem::take(&mut self.measuring),
            measured: std::mem::take(&mut self.measured),
            dirty: self.dirty,
            asking: std::mem::replace(&mut self.asking, viewer_host::Asking::new()),
            report_due: std::mem::take(&mut self.report_due),
            catalog_due: std::mem::take(&mut self.catalog_due),
            presenting: self.presenting,
            uncentred: std::mem::take(&mut self.uncentred),
            layout: self.layout,
            departures: self.restrictions.document(),
            requests: std::mem::take(&mut self.requests),
            typing: self.typing.take(),
            obscured: self.obscured.take(),
            choosing: self.choosing.take(),
            list_asked: self.list_asked.take(),
            arranging: std::mem::take(&mut self.arranging),
            noting: std::mem::take(&mut self.noting),
            choice: std::mem::take(&mut self.choice),
            grid: std::mem::take(&mut self.grid),
            comments: std::mem::take(&mut self.comments),
            black_out: std::mem::take(&mut self.black_out),
            comments_pane: std::mem::take(&mut self.comments_pane),
            finds: std::mem::take(&mut self.finds),
            finds_pane: std::mem::take(&mut self.finds_pane),
            drawing: self.drawing.take(),
            filing: std::mem::take(&mut self.filing),
            keeping: std::mem::take(&mut self.keeping),
            signed_shown: std::mem::take(&mut self.signed_shown),
            search: std::mem::take(&mut self.search),
            places: self.panel.take_places(),
        }
    }

    /// Puts a document's own state back into this window's fields.
    fn unpark(&mut self, showing: Showing) {
        let Showing {
            title,
            path,
            fragment,
            directory,
            caption,
            measuring,
            measured,
            dirty,
            asking,
            report_due,
            catalog_due,
            presenting,
            uncentred,
            layout,
            departures,
            requests,
            typing,
            obscured,
            choosing,
            list_asked,
            arranging,
            noting,
            choice,
            grid,
            comments,
            black_out,
            comments_pane,
            finds,
            finds_pane,
            drawing,
            filing,
            keeping,
            signed_shown,
            search,
            places,
        } = showing;
        self.presenting = presenting;
        self.uncentred = uncentred;
        self.title = title;
        self.path = path;
        self.fragment = fragment;
        self.directory = directory;
        self.caption = caption;
        self.measuring = measuring;
        self.measured = measured;
        self.dirty = dirty;
        self.asking = asking;
        self.report_due = report_due;
        self.catalog_due = catalog_due;
        self.layout = layout;
        self.restrictions.depart(departures);
        self.requests = requests;
        self.typing = typing;
        self.obscured = obscured;
        self.choosing = choosing;
        self.list_asked = list_asked;
        self.arranging = arranging;
        self.noting = noting;
        self.choice = choice;
        self.grid = grid;
        self.comments = comments;
        self.black_out = black_out;
        self.comments_pane = comments_pane;
        self.finds = finds;
        self.finds_pane = finds_pane;
        self.drawing = drawing;
        self.filing = filing;
        self.keeping = keeping;
        self.signed_shown = signed_shown;
        self.search = search;
        self.panel.put_places(places);
    }

    /// Takes the keyboard out of whatever field of the document in front had it, and what was
    /// typed into a password field with it; the line a file is attached or removed by; and what
    /// the find bar says of the document it searched.
    ///
    /// Every one of these is found again by a field's name or by an index into one document's
    /// lists, and two documents may name a field alike, so none may outlive its document's turn
    /// in front (ADR 9603). A file's line names an attached file of one document, or places a
    /// chosen one on it, and a count of matches is one document's (ADR 9746).
    ///
    /// [`Self::list_asked`] is not among them: it is no control on the page but a question the
    /// core still holds, whose grant brings the document back and shows the list, so it is parked
    /// with its document and ends where the file is replaced (ADR 9930).
    pub(crate) fn put_the_keyboard_away(&mut self) {
        self.typing = None;
        self.obscured = None;
        self.choosing = None;
        self.filing = crate::filing::Filing::default();
        self.find.note.clear();
        // The two cards over the page are answered for the document they were opened over, and one that
        // took the front under them was not asked about (ADR 10348).
        self.menu.hide();
        self.context_menu = None;
        if self.commands.search.shown {
            self.commands.search.toggle();
        }
        self.archive_steps_for = None;
        // The same tab is another file's now, to which the answers do not belong.
        self.archive_kept = (self.archive_kept.take())
            .map(|(document, kept)| (document, kept.without_the_answers()));
        if self.smaller.is_some() {
            self.put_the_smaller_away();
        }
    }

    /// Lets go of what a person held of the page, of how far its signed revisions were gone through
    /// and of where its lists were left, where another document takes this one's place in its tab:
    /// a held annotation is an object number, and the number is another annotation's there (ADR
    /// 9746). A list asked for goes too: the field is the old file's, and so was the question.
    pub(crate) fn let_go_of_the_document(&mut self) {
        self.arranging = viewer_host::Annotating::default();
        self.noting = viewer_host::noting::Noting::default();
        self.no_note_in_sight();
        self.black_out = viewer_host::blackout::BlackOut::default();
        self.drawing = None;
        self.choice = viewer_host::page_choice::PageChoice::default();
        self.grid = viewer_host::page_grid::Stands::default();
        self.list_asked = None;
        self.signed_shown = 0;
        self.changes = crate::sidebar::Changes::default();
        drop(self.panel.take_places());
    }

    /// Brings the strip's own picture level with what this window holds.
    fn restrip(&mut self) {
        self.strip.labels = self
            .documents
            .iter()
            .map(|(_, label)| label.to_owned())
            .collect();
        self.strip.focused = self.documents.focused_index();
    }

    /// Brings one of the open documents to the front.
    ///
    /// Two things move together and neither may move without the other: what this window holds
    /// about the document ([`Showing`]), and the document scope of the restriction menu — which
    /// `viewer_core` already keeps beside the document it is about (ADR 1145).
    pub(crate) fn show_document(&mut self, id: viewer_core::DocumentId) {
        if id != self.documents.focused() && self.documents.index_of(id).is_some() {
            self.leave_field(None);
            self.put_the_keyboard_away();
        }
        let mut parked = self.park(false);
        if !self.documents.focus(id, &mut parked) {
            self.unpark(parked);
            return;
        }
        self.unpark(parked);
        self.restrip();
        // The panel's lists are the document's, so a tab brought to the front brings its own —
        // the outline, the files, the threads and Table 349 are all asked of the focused document,
        // so they are asked once the core has it there.
        self.lists_due = true;
        self.dispatch(Command::Focus(id));
        self.bring_the_presentation_forward();
        self.mind_the_tools();
        self.retitle();
        self.redraw();
    }

    /// The file `document` was opened from, in front or parked.
    pub(crate) fn path_of(&mut self, document: viewer_core::DocumentId) -> Option<PathBuf> {
        if self.documents.focused() == document {
            return Some(self.path.clone());
        }
        self.documents
            .parked_mut(document)
            .map(|showing| showing.path.clone())
    }

    /// Whether a tab still holds `document`: a question waits for its answer longer than a tab
    /// need stand.
    pub(crate) fn is_open(&self, document: viewer_core::DocumentId) -> bool {
        self.documents.index_of(document).is_some()
    }

    /// The directory `document`'s own file is in, which a file it names is resolved against — the
    /// asking document's, whichever is in front (§7.11.2's relative file specifications).
    pub(crate) fn directory_of(&mut self, document: viewer_core::DocumentId) -> Option<PathBuf> {
        if self.documents.focused() == document {
            return self.directory.clone();
        }
        self.documents
            .parked_mut(document)
            .and_then(|showing| showing.directory.clone())
    }

    /// Whether the strip of tabs may be shown: not under Table 29's `FullScreen`.
    ///
    /// The strip is this window's own control over which document is in front, and `FullScreen`
    /// shows "no menu bar, window controls, or any other window visible" — so a presentation hides
    /// it with the sidebar and the find bar, and a strip that is not drawn takes no press either.
    pub(crate) fn strip_shown(&self) -> bool {
        self.presenting.chrome().other_windows
    }

    /// A press landed on the strip of tabs, where there is one. Answers whether it did.
    pub(crate) fn pressed_the_strip(&mut self, at: (f32, f32)) -> bool {
        let Some(index) = self.tab_under(at) else {
            return false;
        };
        if let Some(id) = self.documents.id_at(index) {
            self.show_document(id);
        }
        true
    }

    /// A name held out for a document Table 203's `/NewWindow true` would open beside this one.
    ///
    /// **An offer rather than a request**, which is `viewer_core::Command::Beside`'s own shape:
    /// the name is used only where the action states the entry, and one this window offers and
    /// nothing opens under is simply skipped (ADR 1263).
    ///
    /// The file waits beside the name in `viewer_host::Arrivals`, so that a document which opens
    /// under it gets its tab and one that asks for §7.6.4.1's password is asked about as itself
    /// (ADR 1332). `asked` is the document that named the file and what for.
    pub(crate) fn offer_a_name(
        &mut self,
        path: &std::path::Path,
        read: &[u8],
        asked: (viewer_core::DocumentId, viewer_core::Purpose),
    ) {
        let name = self
            .arrivals
            .offer(&mut self.documents, path.to_path_buf(), read, asked);
        self.dispatch(Command::Beside(Some(name)));
    }

    /// A document opened beside the one that was showing, under the name this window offered.
    ///
    /// The core has already made it the focused document — a person who followed a link asking for
    /// a new window asked to be reading the destination — so what is left here is the tab, the
    /// swap of this window's own per-document state, and the sentence.
    ///
    /// A document a *reader* named arrives here too, under the name `viewer_host::Arrivals` reserved
    /// for it; what comes back is the tab to put in front again, for one named behind the first.
    pub(crate) fn opened_beside(&mut self, id: viewer_core::DocumentId) -> Option<GivesBack> {
        let arriving = self.arrivals.settle(id)?;
        let (path, fragment, behind) = (
            arriving.named.path,
            arriving.named.fragment,
            arriving.behind.then(|| self.gives_back()),
        );
        let label = viewer_host::documents::label(&path);
        // §12.6.4.3's `/NewWindow false`, reached after §7.6.4.1's prompt: the document it was
        // reached from is replaced in its own tab, so the tab and this window's fields become the
        // new file's rather than a second tab being added (ADR 1332).
        if id == self.documents.focused() {
            self.documents.relabel(id, label);
            self.title = path.to_string_lossy().into_owned();
            self.directory = path.parent().map(std::path::Path::to_path_buf);
            self.path = path;
            self.fragment = None;
            self.restrip();
            self.retitle();
            self.redraw();
            return None;
        }
        let fresh = Showing::fresh(path, fragment);
        // One opened behind gives the front back in this same turn, and a person typing in the
        // front one goes on typing.
        if behind.is_none() {
            self.put_the_keyboard_away();
        }
        // Added parked and then focused, which is the one order that keeps `Documents`' invariant:
        // the state of the document in front lives in this window's fields and nowhere else.
        self.documents.add(id, label.clone(), fresh);
        let mut current = self.park(behind.is_some());
        self.documents.focus(id, &mut current);
        self.unpark(current);
        self.restrip();
        self.retitle();
        self.redraw();
        viewer_host::tell!(
            "note: {}",
            viewer_host::documents::opened_beside(&label, self.documents.len())
        );
        behind
    }

    /// Where the front goes back to once a document opened behind has its tab
    /// (`viewer_host::native_window::WindowState::gives_back`).
    fn gives_back(&self) -> GivesBack {
        let tab = self.documents.focused();
        GivesBack {
            tab,
            viewed: self.viewer.opened_over().unwrap_or(tab),
        }
    }

    /// Takes the front back for a document, inside the pump that is settling the command which
    /// opened another: this window's swap here, and the core's focus on the pump's own queue.
    pub(crate) fn give_back_the_front(
        &mut self,
        front: GivesBack,
        queue: &mut std::collections::VecDeque<Command>,
    ) {
        let mut parked = self.park(true);
        let moved = self.documents.focus(front.tab, &mut parked);
        self.unpark(parked);
        if moved {
            self.restrip();
            queue.push_back(Command::Focus(front.viewed));
            self.lists_due = true;
            self.redraw();
        }
    }

    /// Brings `document`'s tab to the front inside a pump, for a command that is about it: a tab chosen
    /// while a read was out, or a print granted for the document left since. The core has the document in
    /// front already, or has it there by the command the pump carries out next, so what is asked of it
    /// goes behind that one (ADRs 10372, 10375).
    pub(crate) fn bring_to_front(
        &mut self,
        document: viewer_core::DocumentId,
        queue: &mut std::collections::VecDeque<Command>,
    ) {
        if self.documents.index_of(document).is_none() {
            return;
        }
        self.put_the_keyboard_away();
        let mut parked = self.park(false);
        self.documents.focus(document, &mut parked);
        self.unpark(parked);
        self.restrip();
        self.lists_due = true;
        queue.push_back(self.the_presentation_in_front());
        self.apply_chrome();
        self.redraw();
    }

    /// Takes in a file that opened in a tab behind this window's front, and answers whether `document` is
    /// one: `viewer_host::native_window::WindowState::opened_in_a_tab_behind` in a window that is no such
    /// window. The tab's own state is renewed and nothing of the front's is touched (ADR 10372).
    pub(crate) fn opened_in_a_tab_behind(&mut self, document: viewer_core::DocumentId) -> bool {
        if document == self.documents.focused() || self.documents.index_of(document).is_none() {
            return false;
        }
        let arrived = self
            .arrivals
            .settle(document)
            .map(|arriving| arriving.named.path);
        if let Some(path) = &arrived {
            self.documents
                .relabel(document, viewer_host::documents::label(path));
        }
        if let Some(showing) = self.documents.parked_mut(document) {
            let path = arrived.unwrap_or_else(|| std::mem::take(&mut showing.path));
            *showing = Showing::fresh(path, None);
            showing.asking.opened();
            showing.report_due.opened();
            showing.catalog_due = true;
        }
        self.restrip();
        self.redraw();
        true
    }

    /// Closes the document in front, once the person has said what becomes of work in no file.
    pub(crate) fn close_document(&mut self) {
        if self.may_close(viewer_host::unsaved::Closing::Tab) {
            self.close_the_front();
        }
    }

    /// Whether `closing` may go ahead now: `false` where it would end work that is in no file, and
    /// the card asks instead. `viewer_host::native_window::NativeWindow::may_close`'s decision in
    /// a window that is no such window, in the same words (ADR 10054).
    pub(crate) fn may_close(&mut self, closing: viewer_host::unsaved::Closing) -> bool {
        use viewer_host::unsaved::{ASKED, Closing, question};
        let front = self.documents.focused();
        let open: Vec<_> = self
            .documents
            .iter()
            .map(|(id, label)| (id, label.to_owned()))
            .collect();
        // An edit that waits for a page's read has not made its document dirty yet (ADRs 10181, 10262).
        let waited_for =
            viewer_host::loading::documents_with_an_edit(&self.behind_the_turn, &self.viewer);
        let unsaved: Vec<String> = open
            .into_iter()
            .filter(|(id, _)| {
                if *id == front {
                    self.dirty || waited_for.contains(id)
                } else {
                    closing == Closing::Window
                        && (waited_for.contains(id)
                            || self
                                .documents
                                .parked_mut(*id)
                                .is_some_and(|parked| parked.dirty))
                }
            })
            .map(|(_, label)| label)
            .collect();
        let marked = self.marked_in(closing);
        let Some((subject, words)) = question(closing, &unsaved, &marked) else {
            self.let_the_changes_go(closing);
            return true;
        };
        if self.close_asked {
            viewer_host::tell!("note: {ASKED}");
            return false;
        }
        // A card waits for a presentation to end, and a person who asked to close has ended it.
        self.leave_full_screen();
        self.close_asked = true;
        self.put_a_question(
            Pending::Close {
                closing,
                document: front,
                subject,
            },
            &words,
        );
        false
    }

    /// The answer to [`Self::may_close`]'s question: a yes closes what was asked about, and a `no`
    /// leaves it open.
    pub(crate) fn close_answered(
        &mut self,
        closing: viewer_host::unsaved::Closing,
        document: viewer_core::DocumentId,
        proceed: bool,
    ) {
        self.close_asked = false;
        if !proceed {
            viewer_host::tell!("note: {}", viewer_host::unsaved::STAYS);
            return;
        }
        match closing {
            viewer_host::unsaved::Closing::Window => {
                self.let_the_changes_go(closing);
                self.leaving = true;
            }
            // The card is modal, so no key has brought another tab forward; an arrival may have.
            viewer_host::unsaved::Closing::Tab if self.documents.index_of(document).is_none() => {}
            viewer_host::unsaved::Closing::Tab => {
                if self.documents.focused() != document {
                    let mut queue = std::collections::VecDeque::from([Command::Focus(document)]);
                    self.bring_to_front(document, &mut queue);
                    self.pump(queue);
                }
                self.let_the_changes_go(closing);
                self.close_the_front();
            }
        }
    }

    /// Closes the document in front, or the window where it is the only one.
    ///
    /// `viewer_host::documents::Close::Last` is where the two part: a window with one document
    /// left has nothing to show after the close, and closing the window here is the event loop
    /// being told to exit (ADR 1264).
    fn close_the_front(&mut self) {
        let closing = self.documents.focused();
        let mut parked = self.park(false);
        match self.documents.close(closing, &mut parked) {
            viewer_host::Close::Last => {
                self.unpark(parked);
                viewer_host::start::the_last_one_closed();
                self.leaving = true;
            }
            viewer_host::Close::Unknown => self.unpark(parked),
            viewer_host::Close::Done { state, focused } => {
                self.unpark(parked);
                self.find.note.clear();
                let label = viewer_host::documents::label(&state.path);
                drop(state);
                self.kept.forget(closing);
                self.restrip();
                // Its sound ends with it; a sound of another document sounds on (ADR 3301).
                if let Some(player) = self.player.as_mut() {
                    player.closed(closing);
                }
                // And its clip's pictures (ADR 3545).
                if let Some(video) = self.video.as_mut() {
                    video.closed(closing);
                }
                self.posters.closed(closing);
                self.show_the_pictures();
                // One pump for the two, so that what the arriving document owes — its lists, its
                // catalog's page mode — is asked for once the core has it in front, and not
                // between them, where the core's own choice of the next document is.
                self.lists_due = true;
                self.pump(std::collections::VecDeque::from([
                    Command::Close(closing),
                    Command::Focus(focused),
                ]));
                self.bring_the_presentation_forward();
                self.retitle();
                self.redraw();
                viewer_host::tell!(
                    "note: {}",
                    viewer_host::documents::closed(&label, self.documents.len())
                );
            }
        }
    }

    /// What the title carries about a frame that is taking a long time to draw, or nothing.
    ///
    /// Part of every title [`Self::retitle`] writes, because a warning erased by the next page
    /// turn would be a window offering a key it has stopped naming.
    pub(crate) fn said_about_the_drawing(&self) -> String {
        let mut drawing = self
            .still_drawing
            .as_ref()
            .or(self.loading.as_ref())
            .map_or_else(String::new, |said| format!(" — {said}"));
        if let Some(bar) = &self.drawn_so_far {
            drawing.push_str(" — ");
            drawing.push_str(bar);
        }
        // A window on the processor's surface has no device lane at all (ADR 8341).
        let no_device = self
            .state
            .as_ref()
            .is_some_and(|state| matches!(state.surface, crate::surface::Surface::Processor(_)));
        if let Some(said) = crate::title::lane(no_device, self.on_the_processor.as_deref()) {
            drawing.push_str(" — ");
            drawing.push_str(said);
        }
        if self.uncentred {
            drawing.push_str(" — ");
            drawing.push_str(viewer_host::native_window::NOT_CENTRED_TITLE);
        }
        if self.remembered.is_private() {
            drawing.push_str(" — ");
            drawing.push_str(viewer_host::remembered::PRIVATE_TITLE);
        }
        if self.viewer.checks_signatures() {
            drawing.push_str(" — ");
            drawing.push_str(viewer_host::status::CHECKING_SIGNATURES);
        }
        if let Some(said) = viewer_host::status::function_shadings(&self.function_refusals) {
            drawing.push_str(" — ");
            drawing.push_str(&said);
        }
        match &self.sounding {
            Some(viewer_host::sound::Heard::Playing(_)) => {
                drawing.push_str(" — playing a sound, Escape stops it");
            }
            Some(viewer_host::sound::Heard::Holding(_)) => {
                drawing.push_str(
                    " — playing a sound synchronously, nothing but Escape is taken until it ends, \
                     and Escape cancels it",
                );
            }
            Some(viewer_host::sound::Heard::Paused(_)) => {
                drawing.push_str(" — ");
                drawing.push_str(viewer_host::sound::PAUSED);
            }
            Some(said) => {
                drawing.push_str(" — ");
                drawing.push_str(said.sentence());
            }
            None if self.handed_on => {
                drawing.push_str(" — ");
                drawing.push_str(viewer_host::sound::HANDED_ON);
            }
            None => {}
        }
        // A synchronous movie holding the reader, with the key that dismisses it (ADR 3853).
        if self
            .video
            .as_ref()
            .is_some_and(viewer_host::video::VideoPlayer::holds_the_reader)
        {
            drawing.push_str(" — ");
            drawing.push_str(viewer_host::video::HOLDING);
        }
        if self.measured.is_empty() {
            drawing
        } else {
            format!("{drawing} — {}", self.measured)
        }
    }

    /// Tells the person about a frame that has outlasted `viewer_host::drawing::WARN`, and takes
    /// the sentence back when it ends.
    ///
    /// **The *warn* half of the owner's "warn the user and allow the user to abort, however don't
    /// block"**, on the tick this window already runs. What is shared with the two native windows
    /// is the duration, the wording and the key (`viewer_host::still_drawing`); what differs is
    /// only what a warning is *about*, because this thread draws Table 29's whole arrangement at
    /// once rather than a page at a time — so the sentence names the view.
    ///
    /// It says something only when the answer *changes*: a tick that rewrote the title every
    /// refresh would be a title nobody can read.
    pub(crate) fn mind_a_long_draw(&mut self) {
        let overlong = self
            .composer_ref()
            .is_some_and(crate::composer::Composer::overlong)
            || self
                .device_window_ref()
                .is_some_and(crate::renderer::Window::overlong);
        if overlong == self.still_drawing.is_some() {
            return;
        }
        let said = if overlong {
            viewer_host::still_drawing(None)
        } else {
            // The frame finished on its own: the sentence offered a key it no longer has a job
            // for, so it is withdrawn rather than left standing.
            viewer_host::drew_after_all(None)
        };
        viewer_host::tell!("note: {said}");
        self.say_it_is_slow(overlong);
        self.still_drawing = overlong.then_some(said);
        self.retitle();
    }

    /// Puts how much of the frame in flight the processor has drawn in the title, and takes it back
    /// when the frame lands (ADR 1831).
    ///
    /// The cells and their two glyphs are `viewer_host::loading::bar`'s, so that the read's bar and
    /// the draw's look like one bar that has moved on; the share is a fraction of the arrangement's
    /// commands weighted by the rows each strip owns (`viewer_ui::software::Assembly::fraction`),
    /// where the read's is a fraction of the page's stream (ADR 1811), and the words say which.
    pub(crate) fn mind_the_share(&mut self, fraction: Option<f64>) {
        let bar = fraction.map(|fraction| {
            let fraction = fraction.clamp(0.0, 1.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "a share in [0, 1] of a few dozen cells, and of a hundred"
            )]
            let (full, percent) = (
                ((fraction * DRAWN_CELLS as f64).round() as usize).min(DRAWN_CELLS),
                (fraction * 100.0).floor() as u32,
            );
            format!(
                "{}{} {percent} % of the page drawn",
                "\u{2588}".repeat(full),
                "\u{2591}".repeat(DRAWN_CELLS.saturating_sub(full)),
            )
        });
        if bar == self.drawn_so_far {
            return;
        }
        self.drawn_so_far = bar;
        self.retitle();
    }

    /// Whether this window has offered the key that stops a draw — `viewer_host::Waiting`.
    ///
    /// Read off [`App::still_drawing`] rather than asked of the composer again: what decides
    /// Escape's meaning is whether the window has *said* something, not whether a clock has
    /// passed.
    pub(crate) fn waiting(&self) -> viewer_host::Waiting {
        if self.still_drawing.is_some() {
            viewer_host::Waiting::Warned
        } else {
            viewer_host::Waiting::Nothing
        }
    }

    /// Stops the draw the sentence above offered to stop — `viewer_host::WindowAct::AbortDrawing`.
    ///
    /// Nothing is reported to the core for it (trap 20), so the window keeps whatever it was
    /// showing and draws again the next time the view changes, which is what the sentence says.
    ///
    /// **On the device path it reaches one frame only**: raster has no interrupt, so a frame the
    /// device is drawing cannot be taken back at all (ADR 0725), and [`App::mind_a_long_draw`]
    /// offers the key there only while the processor draws a page the device refused, which takes
    /// the interrupt (ADR 1821). `--cpu` is the other surface with an interruptible thread.
    pub(crate) fn stop_the_long_draw(&mut self) {
        let stopped = self
            .composer()
            .is_some_and(crate::composer::Composer::abandon)
            || self
                .device_window()
                .is_some_and(crate::renderer::Window::abandon);
        self.still_drawing = None;
        self.say_it_is_slow(false);
        if stopped {
            viewer_host::tell!("note: {}", viewer_host::stopped_drawing(None));
        }
        self.retitle();
    }

    /// What the title bar calls the document — §12.2's `/DisplayDocTitle`.
    ///
    /// Table 147: "\[a] flag specifying whether the window's title bar should display the document
    /// title taken from the dc:title element of the XMP metadata stream … If false, the title bar
    /// should instead display the name of the PDF file containing the document." The title is
    /// [`viewer_host::documents::document_title`]'s, the rule the other two windows take too: XMP's
    /// `dc:title`, and §14.3.3's `/Info /Title` where the document states none or its stream could
    /// not be read (ADRs 0186, 1429). The last of those is printed by [`Self::gather`], because it
    /// is the one case where this program failed at something.
    pub(crate) fn named(&self) -> String {
        // While the lists are owed, the properties held are those of the document left.
        if self.lists_due || !self.display_doc_title() {
            return self.title.clone();
        }
        viewer_host::documents::document_title(&self.information, self.metadata.as_ref())
            .unwrap_or_else(|| self.title.clone())
    }

    /// Table 147's `/DisplayDocTitle`, **default false**.
    pub(crate) fn display_doc_title(&self) -> bool {
        matches!(
            self.viewer.query(Query::Preferences),
            Answer::Preferences(preferences) if preferences.display_doc_title
        )
    }

    /// Takes the lists of the document in front when it opens.
    ///
    /// §12.3.3's outline and §12.4.3's article threads are properties of an immutable document, so
    /// what the panel holds is a copy that cannot go stale; §7.11.4's files are taken again when
    /// `Event::AttachmentsChanged` says they moved. §8.11's layers are *not* here, because nothing
    /// of them is copied.
    ///
    /// `in_front` is false for a document opened behind the one showing: Table 29's `/PageMode` is
    /// "how the document shall be displayed when opened", and one opened behind is not displayed,
    /// so its page mode is not obeyed and the window's full screen, presentation and panel stay
    /// the front document's: a presentation running when a second document arrives keeps its full
    /// screen rather than taking the newcomer's `UseNone` (ADR 1303).
    pub(crate) fn gather(&mut self, in_front: bool) {
        self.take_the_lists();
        // §12.2 names XMP's `dc:title` and this program now reads it; see `named`. What is left
        // to say out loud is the case where it *could not* — a document that asks for its title
        // and whose metadata stream this reader refused, which is the one situation where the
        // fallback to §14.3.3's `/Info /Title` is still a substitution rather than the clause.
        if let Some(Err(error)) = self.metadata.as_ref() {
            viewer_host::tell!("note: this document's metadata could not be read: {error}");
            if self.display_doc_title() {
                viewer_host::tell!(
                    "note: it asks for the title stated there in the title bar; its other title is \
                     shown instead"
                );
            }
        }
        self.retitle();
        self.obey_page_mode(in_front);
        self.catalog_due = !in_front;
        self.say_what_the_panel_holds();
    }

    /// The lists the panel shows and the dictionary the tab is named from, asked of the document
    /// in front: once when it opens and again whenever its tab is brought to the front, as when
    /// the tab that was in front is closed.
    ///
    /// The miniatures and the pictures of a collection's files are forgotten here, because they are
    /// kept by page and by file name and every document has a page one (ADR 9768).
    pub(crate) fn take_the_lists(&mut self) {
        self.lists_due = false;
        self.pages.clear();
        self.take_the_outline();
        self.take_the_files();
        if let Answer::Articles(threads) = self.viewer.query(Query::Articles) {
            self.articles = threads;
        }
        self.collection = match self.viewer.query(Query::Collection) {
            Answer::Collection {
                collection,
                initial,
                order,
            } => Some((collection, initial, order)),
            _ => None,
        };
        self.take_what_is_said();
    }

    /// What the document in front says of itself, for *About*, the tab's name and the title bar.
    pub(crate) fn take_what_is_said(&mut self) {
        if let Answer::Properties {
            information,
            metadata,
        } = self.viewer.query(Query::Properties)
        {
            self.information = information;
            self.metadata = metadata;
        }
        // The tab's name, from the answer just taken rather than from a second decode (ADR 1275).
        let label = viewer_host::documents::titled(&self.information, &self.path);
        self.documents.relabel(self.documents.focused(), label);
        self.restrip();
    }

    /// The outline of the document in front, or word that it is still being read: asked with the other
    /// lists, and again once the thread that read it is done.
    pub(crate) fn take_the_outline(&mut self) {
        // Not while the launch document's outline is being read off this thread: asking here
        // would read it on the thread that draws, in front of page one (ADR 1543). The answer's
        // arrival asks again.
        let reading = self
            .preparing
            .as_ref()
            .is_some_and(viewer_host::Preparing::reads_the_outline)
            && self.documents.focused() == crate::DOCUMENT;
        self.panel.outline_being_read(reading);
        // Until then the panel has no outline, rather than that of the tab last in front.
        if reading {
            self.outline = pdf_model::outline::Outline::default();
        } else if let Answer::Outline(outline) = self.viewer.query(Query::Outline) {
            self.outline = outline;
        }
    }

    /// The files of the document in front and of its page in view, for the panel, with no picture
    /// kept of the ones listed before: a picture is kept by file name, and two pages may each
    /// carry a file of one name.
    pub(crate) fn take_the_files(&mut self) {
        self.previews.clear();
        if let Answer::Attachments(files) = self.viewer.query(Query::Attachments) {
            self.attachments = files;
        }
        if let Answer::ExternalFiles(files) = self.viewer.query(Query::ExternalFiles) {
            self.external_files = files;
        }
    }

    /// The one line a terminal is told about what the panel holds, when a document opens.
    pub(crate) fn say_what_the_panel_holds(&self) {
        if self.preparing.is_some() {
            return;
        }
        let layers = self.layers().len();
        if !self.outline.items.is_empty()
            || !self.attachments.is_empty()
            || !self.articles.is_empty()
            || layers > 0
        {
            viewer_host::tell!(
                "{}: {} outline item(s), {layers} layer entr(ies), {} embedded file(s), {} \
                 article thread(s) — press o for the panel",
                self.title,
                self.outline.visible_count(),
                self.attachments.len(),
                self.articles.len()
            );
        }
    }

    /// Table 29: opens the window and the panel the document asks for.
    ///
    /// §7.7.2's `/PageMode` is "how the document shall be displayed when opened". Four of the six
    /// answers name a panel this program has; **`FullScreen` is the fifth** and is the window `p`
    /// opens (ADR 0470). `UseNone` asks for nothing and is the sixth.
    ///
    /// **`/PageLayout` is obeyed here as it stands**, and this host asks the viewer for nothing.
    ///
    /// A tier-2 surface draws the whole arrangement (ADR 0442), so what this is for is the value
    /// `l` cycles **from** — the core read the catalog for itself when the document opened, and a
    /// host that started its cycle at `SinglePage` would move the first press onto what the
    /// document already asked for.
    ///
    /// `in_front` false takes the layout, which is the tab's own, and leaves the rest to
    /// `catalog_due` (ADR 1303).
    pub(crate) fn obey_page_mode(&mut self, in_front: bool) {
        let Answer::Opening(opening) = self.viewer.query(Query::Opening) else {
            return;
        };
        self.layout = opening.layout;
        if !in_front {
            return;
        }
        let Answer::Preferences(preferences) = self.viewer.query(Query::Preferences) else {
            return;
        };
        self.presenting = viewer_host::Presenting::opening(opening, &preferences);
        // Table 29's `FullScreen` is the document's request and the level is the reader's
        // (`doc/questions/A1157`, ADR 3991).
        let mut asked = None;
        if self.presenting.full_screen() {
            match viewer_host::policy::entering_full_screen(self.restrictions.full_screen(), || {
                self.viewer.holds_a_signature(self.documents.focused())
            }) {
                viewer_host::Entering::Enter(said) => {
                    if let Some(said) = said {
                        viewer_host::tell!("note: {said}");
                    }
                }
                viewer_host::Entering::Stay(said) => {
                    self.presenting.hold();
                    viewer_host::tell!("note: {said}");
                }
                viewer_host::Entering::Ask(question) => {
                    self.presenting.hold();
                    asked = Some(question);
                }
            }
        }
        // A document arriving in front of one that was presenting — a link's new window, or the
        // file replacing it in place — takes the window under its own mode (ADR 2300 §3).
        if self.presentation.is_some() {
            self.bring_the_presentation_forward();
        }
        self.report_unobeyable_chrome();
        if let Some(question) = asked {
            let document = self.documents.focused();
            self.put_a_question(Pending::FullScreen { document }, &question);
        } else if self.presenting.full_screen()
            || opening.mode != pdf_model::viewer_preferences::PageMode::FullScreen
        {
            self.open_on_the_asked_panel(opening.mode);
        }
        // The person's own arrangement is not one a document asked for.
        if opening.layout != self.look.layout.unwrap_or_default() {
            viewer_host::tell!(
                "note: this document asks for the page layout {} — press l for the next one",
                viewer_host::layout_name(opening.layout)
            );
        }
    }

    /// Shows a document that has just come to the front the way it asks to be: Table 29's
    /// `FullScreen`, or the panel `viewer_host::Tab::at_opening` names from the page mode and the
    /// collection — the rule of every window — and no panel where it names none (ADR 9772).
    fn open_on_the_asked_panel(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        if matches!(mode, pdf_model::viewer_preferences::PageMode::FullScreen) {
            self.show_page_mode(mode);
            return;
        }
        let collection = self
            .collection
            .as_ref()
            .map(|(collection, _, _)| collection);
        match viewer_host::Tab::at_opening(mode, collection) {
            Some(tab) => self.panel.show(tab),
            None => self.panel.shown = false,
        }
    }

    /// Shows the document the way one of Table 29's six page modes asks for.
    ///
    /// Two callers, and that is the point of it being a function: the document opening, where
    /// §7.7.2 states "how the document shall be displayed when opened", and full screen ending,
    /// where §12.2's `/NonFullScreenPageMode` states "how to display the document on exiting
    /// full-screen mode". One mapping, so the two sentences cannot drift apart.
    ///
    /// `FullScreen` cannot arrive from the second caller: `pdf_model`'s reader refuses that name
    /// for `/NonFullScreenPageMode`, because it is that entry's own condition.
    pub(crate) fn show_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        use pdf_model::viewer_preferences::PageMode;
        // Which panel each name opens is `viewer_host::Tab`'s, shared with the other two hosts
        // since `doc/todo/30`'s item 4; what is left here is `FullScreen`, which is not a panel.
        if let Some(tab) = viewer_host::Tab::of_page_mode(mode) {
            self.panel.show(tab);
        } else if matches!(mode, PageMode::FullScreen) {
            self.begin_presentation();
        }
    }

    /// Table 29's arrangement of the pages changed to `layout`, and said.
    pub(crate) fn lay_out(&mut self, layout: pdf_model::viewer_preferences::PageLayout) {
        self.layout = layout;
        viewer_host::tell!("{}", viewer_host::layout_note(layout));
        self.dispatch(Command::Layout(self.layout));
        self.look.layout = Some(layout);
        self.dispatch(Command::LayoutWhereUnstated(layout));
        self.keep_setting(viewer_host::kept_settings::Value::PageLayout(layout));
    }

    /// What the person changed goes into their file of settings, or the terminal has why it does
    /// not (ADR 11240).
    pub(crate) fn keep_setting(&mut self, value: viewer_host::kept_settings::Value) {
        if let Some(said) = self.keeper.keep_or_say(value) {
            viewer_host::tell!("note: {said}");
        }
    }
}

/// A window position as the device pixels `viewer-core` speaks in.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a window coordinate is a small number of pixels"
)]
pub(crate) fn at(cursor: (f64, f64)) -> (f32, f32) {
    (cursor.0 as f32, cursor.1 as f32)
}

/// How many characters the title's bar of a draw is — the opening's twenty (`window.rs`'s
/// `BAR_CELLS`), so that the two read as one bar.
const DRAWN_CELLS: usize = 20;
