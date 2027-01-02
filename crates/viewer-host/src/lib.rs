//! The half of a native host that is not the toolkit.
//!
//! # Why this crate exists, and what discovered it
//!
//! What a native host decides without naming a toolkit type lives here: the three panel answers
//! turned into one row shape, a §12.7 field decided into the control it is, §12.7.6.4's file
//! policy, and a launch timeline (ADR 0244). Toolkit-free is deliberate — it is the only part of a
//! native host a workspace test suite can see without a display — and it is a fact about *hosts*
//! rather than about GTK.
//!
//! The second host is the evidence (ADR 0246). `crates/viewer-qt` is Qt 6 through a C++ bridge: a
//! different widget model, a different ownership model, a different language on the far side — and
//! it wants the same modules unchanged. So they are here, depended on by both hosts and by neither
//! toolkit, and `viewer-gtk`'s public interface is `Host` and `HostError` and nothing else.
//!
//! **This is not [`viewer_core`]'s work and deliberately not in it.** That crate is a
//! *vocabulary* — `Command` in, `Event` out, `Query` → `Answer` beside them — and a mapping from
//! three of its answers into one row shape is a convenience for whoever draws a tree, not a
//! statement about a document. Putting it in the core would make the core answer a question no
//! clause asks. Putting it in each host would have it written twice, and the second copy is where
//! two hosts stop agreeing about what §12.3.3's `/Count` sign means.
//!
//! # What is in it
//!
//! - [`arrangement`] — moving between Table 29's six `/PageLayout` values, which the clause states
//!   and says nothing about cycling. The third host would have been the third copy.
//! - [`panel`] — §12.3.3's outline, §8.11.4.3's `/Order`, §7.11.4's embedded files, §12.3.5's
//!   portable collection, §12.4.3's article threads and §14.3.3's document information, as one
//!   [`PanelRow`] tree with a [`RowAction`] per row. Six answers, six types, one shape a platform
//!   tree can hold. §12.3.4's
//!   miniatures are the sixth panel and the one that is not a row, so what is shared for them is
//!   [`page_entry`] and the picture stays each toolkit's. The comments are the seventh and the
//!   places of a search the eighth, whose rows are [`comment_list`]'s and [`find_list`]'s. [`Tab`] is
//!   the list of the eight itself,
//!   which is what makes `doc/todo/30`'s "all three hosts stay level" a thing a compiler checks.
//! - [`form`] — §12.7.5's field, decided into the [`ControlKind`] a platform builds. One variant
//!   per *control* rather than one per clause type, because the clause's choice field is two
//!   controls and its button field is three. **And what a click on one comes to** ([`Clicked`]),
//!   which is §12.7.5.2's rule and Tables 227 and 229 — written three times in three windows
//!   before it was written here, and the three had already stopped agreeing about Table 227.
//! - [`presentation`] — Table 29's `/PageMode /FullScreen`, §12.2's three chrome flags and the
//!   page mode §12.2 says to come back to. The *toolkit call* differs in all three hosts and
//!   which sentence a window is obeying does not, which is this crate's test applied to a window.
//! - [`clock`] — §12.4.4.1's own clock: how often a presentation is ticked, what a tick carries,
//!   and how long Table 164's transition has left to run. `viewer-core` has none by rule 3, and
//!   the three event loops that could supply one — `glib::timeout_add_local`, `QTimer`, winit's
//!   `ControlFlow::WaitUntil` — agree about every question the clause asks and differ in every
//!   letter of how it is asked.
//! - [`presentation_pump`] — the turn between those two clocks and a document's script timers,
//!   which each window used to write for itself: what a tick tells the core, when a transition's
//!   frame is due, and the two states that park a presentation without ending it — a hidden
//!   window, and another document in front (ADR 2300).
//! - [`question_queue`] — the dialogues a document raises, one after another: a second question
//!   waits for the answer to the first rather than taking its place, and all of them wait while the
//!   window presents full screen (ADRs 2309, 9741).
//! - [`documents`] — the documents one window has open, in the order it shows them, and which of
//!   them is in front. `viewer_core` has held a map of them since it existed and every window put
//!   one name in it; what a second tab needs is the bookkeeping no toolkit supplies — which names
//!   are open, what closing one does to the front, and where a window's per-document state goes
//!   while the person is reading the other. A `gtk4::Notebook` against a `QTabWidget` against a
//!   strip a program draws is what a toolkit is; the rules are one decision (ADR 1264).
//! - [`drawing`] — the rasterisation of a page, on a thread of its own, with the one rule that says
//!   when to take that thread back. Both native windows used to draw inside the arm that received
//!   `Event::NeedsRender`, on the toolkit's main thread, so a page written to be expensive took the
//!   window with it and `pdf_render::Interrupt` — a flag *another* thread raises — had no thread to
//!   be raised from. It is here rather than in either host for this crate's own test: the second
//!   copy is where two hosts stop agreeing, and what a *toolkit* supplies is only the timer.
//!   **And the one clock in it**, which raises nothing: a draw that outlasts [`drawing::WARN`] is
//!   one a person is told about and offered a key for, which is the owner's "warn the user and
//!   allow the user to abort, however don't block" and is not the deadline ADR 0657 refused.
//! - [`answering`] — the viewer a window asks, in process or behind the confined worker's pipe
//!   (ADR 5069): one trait with [`viewer_core::Viewer::query`]'s signature, and the chrome layer's
//!   four questions written once against it. [`finding`] is the search's command and sentences.
//! - [`copying`] — §14.8.2.5's two content orders, and which of them the text a person copies out
//!   of the program is in. The *clipboard* is a platform surface and there are four of them here;
//!   which order to hand it, and what to say about the one it did not get, is one decision.
//! - [`printing`] — §12.2's half of Table 147 as the state a print dialogue opens in, and the
//!   resolution a printed page is drawn at. `GtkPrintOperation` against `QPrinter` against an IPP
//!   attribute is what a print system is; which of Table 147's eight entries each of them is
//!   opening on, and the budget RFC 0004 puts on the resolution, is one decision.
//! - [`keys`] — what a key press means, once it has reached the page. Three windowed hosts had
//!   three tables and they disagreed about the arrows, about `f` and about Escape; the *toolkit
//!   key* is `gdk::Key` against `Qt::Key` against `winit::keyboard::Key` and what a press means is
//!   this project's reading of §12.5.1 and §12.4.4.2 plus a page of choices written down as
//!   choices. Escape has three rows now, and the third of them is the abort above: it is offered
//!   only while the window is showing the sentence that names the key ([`Waiting`]), so a binding
//!   that means two things never means the second one silently.
//! - [`fit`] — the magnification at which every §12.7 control fits the `/Rect` its document states
//!   for it, from the rectangles `Query::Fields` answers with and the minimum sizes a toolkit
//!   measures. ADR 0245's scale question, answered with the messages that already existed.
//! - [`password`] — §7.6.4.1's attempts, and the sentence a host says when they are used up. The
//!   clause says an *interactive* processor **should** prompt and states no number; three hosts
//!   held three copies of the number, and the third copy is where `viewer-ui` came to exit the
//!   process for want of a terminal.
//! - [`restriction`] — `CLAUDE.md`'s four levels as a person *sets* them: the menu each window
//!   draws, the two scopes it edits, and the question the *ask* level puts. The levels are one
//!   clause's and the widget is a toolkit's; 48 menu entries written three times would be three
//!   answers to every question about wording, order and what a tick means (ADR 1145).
//! - [`place`] — a path as a person writes it, for a sentence, a label or a list (ADR 11387).
//! - [`policy`] — §12.7.6.4's import-data file, under the narrowest policy that still performs the
//!   action, and §O.2.1's embedded file, which a URI may name and a person may not have.
//!   `viewer_core`'s rule 2 is that the crate has no filesystem, so this is where that rule reaches
//!   a person. **And [`IGNORE_RESTRICTIONS`] with [`refused`] beside it**, which is `CLAUDE.md`'s
//!   "it shall always be possible to turn them off" as one word and one sentence, so that no window
//!   names a flag its own argument parser rejects (ADR 0604).
//! - [`script_asks`] — a document's script asking the person something, `app.alert` and
//!   `app.response`: the title naming the document, `quorra`'s keys for each button, and the lines
//!   every window prints as it puts the question and as it is answered (ADR 1628).
//! - [`status`] — what the pages on the screen could not draw, worded for a status bar, the two
//!   sentences a window says when there is no document to draw at all, and the three a window says
//!   about a draw that is taking too long to wait for. One wording, three widgets: `Query::Reports`
//!   answers per page since Table 29's arrangements were obeyed, and a note that did not say which
//!   page it was about would be a note about one of four. The other two are `Event::OpenFailed` and
//!   a document with no pages, which no window answers by leaving the process (ADR 0564).
//! - [`archiving`] — a conversion to ISO 19005 a person asked for: the `--archive` word, the run on
//!   a thread of its own through `pdf_archive_convert`'s converter and `pdf_transform`'s one
//!   shared executor, and the file written beside the document, for the three windows and the C
//!   library alike (ADR 1954).
//! - [`before_and_after`] — what a task that writes a document anew does to its pages: which look different,
//!   and any page as it is and as it will be, for the dialogue of that task (ADRs 11693, 11695).
//! - [`clean`] — *Save a Clean Copy…*: the ticks and sentences of its dialogue, and the run in
//!   `quorra-transform-worker` that writes the copy and reads it again (ADR 11330).
//! - [`start`] — the window of a program that was started without a document.
//! - [`remembered`] — the last files a person opened and the page they stopped at, kept only after they
//!   agreed, and read by nobody on the way to page one (ADR 10978).
//! - [`earlier_states`] — *Earlier States…*: the states a file was saved in, each with its day and
//!   what the save did, in the words every window lists (ADR 11332).
//! - [`list_dialogue`] — the one shape of the two dialogues above that are lists.
//! - [`settings_dialogue`] — the pages of the dialogue of settings, its rows, words and values, and why one
//!   cannot be changed; [`kept_settings`] is what each is and where it is kept (ADRs 11240, 11346).
//! - [`popup`] — §12.5.6.14's window: the title bar's two texts, the body, and the upright box it
//!   occupies. The clause gives a popup *no appearance stream*, so the window is furniture rather
//!   than ink and a host draws it — which two of the three did not, until they were made to.
//! - [`machine_faces`] — a character the interface's compiled-in faces lack, asked of the machine
//!   by file on a thread of its own, and the window woken when the face lands. `quorra` draws the
//!   face in its chrome and `quorra-qt` registers the same file with Qt (ADR 1382, ADR 1406); two
//!   windows asking the question two ways is where one of them draws boxes.
//! - [`geometry`] — the axis-aligned bound of a quadrilateral. Both native hosts had written it,
//!   identically, before [`popup`] wanted it a third and fourth time.
//! - [`wheel`] — Control and the wheel: how much travel is one zoom step, in all three windows.
//! - [`stand_in`] — the rectangle a page's pixels are shown in: after a zoom, the last frame scaled
//!   to the extent the page has now until the new frame lands, in both toolkit windows (ADR 1843);
//!   a page's own pixels at a whole device pixel (ADR 1865); and a page with no frame shown from a
//!   small picture kept from its last one (ADR 1866).
//! - [`native_window`] — the half of a toolkit window's state no toolkit owns, and the methods
//!   both toolkit hosts answer alike over it, provided by one trait whose required methods are what
//!   a toolkit does differently inside them: the sentence said, the command dispatched, the next
//!   open deferred (ADR 1920).
//! - [`annotating`] — the press that draws §12.5.6.6's free text rectangle or places §12.5.6.15's
//!   file, and the press that goes back into a free text annotation to retype it (ADR 4148).
//! - [`opened_for`] — an editor, a chooser or a menu that acts later than it was opened, held with the
//!   file it was opened over, so that it acts on that file or on none (ADR 10348).
//! - [`attaching`] — §7.11.4's files put into a document and taken out of it from a window's menu:
//!   the chosen file read and named, and the names a removal is chosen from (ADR 4147).
//! - [`dropping`] — a dropped file turned into the path [`open_chosen`] opens, and a dropped
//!   address refused by name rather than fetched (ADR 4149).
//! - [`terminal`] — the one way a window's program prints a line, which may carry a document's
//!   words: nothing in it is obeyed by the terminal (ADR 10443);
//! - [`trace`] — `--trace=<topics>`, in the line format `viewer-ui` prints, so that two hosts'
//!   launch timelines can be read side by side. `CLAUDE.md` makes the launch path a measured
//!   thing and a host is a program a person runs.
//!
//! # What is *not* in it, and why
//!
//! No widget, no window, no event loop, and no pixel format. Each of those is where the two hosts
//! genuinely differ — `gdk::MemoryTexture` against `QImage`, `GtkTreeListModel`'s lazy children
//! against `QAbstractItemModel`'s eager ones — and a shared abstraction over them would be an
//! invention rather than a finding. ADR 0246 records what the second host asked of the boundary
//! and what it asked of this crate, which was nothing.

#![forbid(unsafe_code)]

pub mod about;
pub mod annotating;
pub mod answering;
pub mod archiving;
pub mod arrangement;
pub mod asker;
pub mod attaching;
pub mod before_and_after;
pub mod before_the_document;
pub mod blackout;
pub mod c_text;
pub mod card_keys;
pub mod clean;
pub mod clock;
pub mod command_search;
pub mod comment_list;
pub mod context_menu;
pub mod copying;
pub mod cursor;
pub mod documents;
pub mod drawing;
pub mod dropping;
pub mod earlier_states;
pub mod errand;
pub mod find_list;
pub mod finding;
pub mod fit;
pub mod for_people;
pub mod form;
pub mod geometry;
pub mod gesture;
mod in_hand;
pub mod in_order;
pub mod issuers;
pub mod keeping;
pub mod kept_settings;
pub mod keys;
pub mod left_unsaved;
pub mod list_dialogue;
pub mod loading;
pub mod locked;
pub mod machine_faces;
pub mod marked_bar;
pub mod measuring;
pub mod menu;
pub mod message_line;
pub mod modification;
pub mod native_window;
pub mod noting;
pub mod open_file;
pub mod opened_for;
pub mod oversize;
pub mod page_choice;
pub mod page_grid;
pub mod page_pictures;
pub mod panel;
pub mod password;
pub mod past;
pub mod picture;
pub mod place;
pub mod plain;
pub mod policy;
pub mod popup;
pub mod preferences;
pub mod preparing;
pub mod presentation;
pub mod presentation_pump;
pub mod print_route;
pub mod print_submission;
pub mod printing;
pub mod question_queue;
pub mod reader;
pub mod remembered;
pub mod report;
pub mod restriction;
pub mod revocation_fetch;
pub mod ribbon;
/// A program a test writes and runs, written by a child process so that it is never busy when run
/// (trap 335, ADR 5237).
#[cfg(all(test, unix))]
#[path = "../../../tools/conformance/test-support/runnable.rs"]
mod runnable;
pub mod said;
pub mod saving;
/// The check a test makes before it spawns another package's worker program (trap 10, ADR 4750).
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
pub mod script_asks;
pub mod script_timers;
pub mod settings_dialogue;
pub mod side;
pub mod signature_strip;
pub mod signed_changes;
pub mod smaller;
pub mod sound;
pub mod spool;
pub mod stand_in;
pub mod start;
pub mod status;
pub mod step_pictures;
pub mod submit;
pub mod terminal;
pub mod tools;
pub mod trace;
pub mod trusted_list_fetch;
pub mod typing;
pub mod unsaved;
pub mod video;
pub mod wheel;
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

pub use annotating::{Annotating, Placed, Pointed};
pub use arrangement::{TurnNote, layout_name, layout_note, next_layout};
pub use attaching::Files;
pub use clock::{Clock, face, face_target};
/// The host-side escape and the update check every host applies to a confined worker's words
/// and bytes (review 2385, ADRs 4039 and 4040).
pub use confined_transport::untrusted;
// What a window keeps of a confined document, which the seat keeps for every window (ADR 11572).
pub use copying::{ContentOrder, Copied, copied};
pub use cursor::Under;
pub use documents::{Arrivals, Arriving, Close, Documents, Named};
pub use drawing::{DrawRequest, Drawing, Finished, Partial};
pub use dropping::{dropped, dropped_path};
pub use fit::ControlFit;
pub use form::{
    Clicked, Commit, ControlKind, Pressed, TypedPaths, clicked, commit_of, control_kind, field_at,
    pressed, stepped, toggling, turned,
};
pub use geometry::{bounds, covers, in_use};
pub use gesture::{SmartZoom, pinch};
pub use in_order::Press;
pub use keys::{
    Decided, Hold, Key, Keyboard, Meaning, Mode, Modifiers, PRINT_ENDED, PrintKey, Printer, System,
    Waiting, WindowAct, ctrl_meaning, decide, meaning, print_key, scroll_by,
};
pub use loading::{Ahead, Loading};
pub use measuring::Measuring;
pub use opened_for::OpenedOver;
pub use panel::{
    Held, ItemStyle, KEPT_MINIATURES, ListedFile, Miniatures, PageEntry, PanelRow, RowAction, Tab,
    article_rows, attachment_rows, collection_rows, external_rows, file_rows, layer_rows,
    outline_rows, page_entry, property_rows, stamp,
};
pub use password::{Ask, Asking, Supplied, Wording};
/// What a signature names as its policy's published copy, as `viewer_core` hands it over (ADR
/// 1738): re-exported so that a window needs no dependency of its own on the crate that read it.
pub use pdf_signature::policy::PublishedPolicy;
pub use policy::{
    ACCEPT_PHASED_OUT_SUITES, ACCEPT_UNKNOWN_REVOCATION, AnchorRefusal, ChooserRefusal,
    EMBEDDED_DOCUMENTS, EmbeddedDocuments, ExtractionRefusal, HandOverError, IGNORE_RESTRICTIONS,
    INTERFACE_LANGUAGE, ImportRefusal, LINK_SCHEMES, LINKS, Link, Links, MACHINE_FONTS,
    MACHINE_FONTS_VARIABLE, OPENING_EMBEDDED, Opening, READER_NAME, READER_ORGANISATION,
    READER_TITLE, REAL_TIME_REVOCATION, REFERENCE_FILES, REMOTE_DOCUMENTS, RESTRICTIONS,
    RUNNING_SCRIPTS, ReadRefusal, ReferenceRefusal, Remote, RemoteDocuments, SCRIPTS,
    SCRIPTS_PINNED, SEPARATIONS, SUBMISSIONS, SUBMIT_SCHEMES, ScriptClocks, Scripts, Sending,
    Setting, SettingError, Settings, Submissions, TRUST_ANCHORS, TRUSTED_LISTS, URI_HANDLER,
    Unpacking, WordError, answered, answered_through, asked_for, asked_to_fetch, asked_to_open,
    asked_to_open_embedded, asked_to_open_remote, asked_to_run_scripts, asked_to_submit, audience,
    chosen_reads, embedded_declined, embedded_documents, embedded_note, fetch_note,
    guidelines_note, handable_uri, import_is_fetched, link, link_through, links, may_choose_file,
    may_fetch_import, may_open_extracted, may_open_uri, may_submit, may_write_extracted,
    offers_machine_fonts, open_chosen, open_uri, open_uri_telling, opening_embedded,
    opens_as_document, read_import, reference_files, refused, remote, remote_declined,
    remote_documents, remote_note, resolve_import, resolve_uri, restrictions, scripting,
    scripting_held_to, scripts, scripts_answered, separations, separations_note,
    shown_in_a_question, submissions, supply_note, trust_anchors, trusted_lists, unanswerable,
    under_remote_documents, uri_note, warned,
};
pub use policy::{
    Entering, FULL_SCREEN, FullScreen, IMPORT_DATA, ImportedData, Importing, LAUNCHED_DOCUMENTS,
    Launched, LaunchedDocuments,
};
pub use policy::{
    Handed, Handing, MEDIA_FILES, MediaFiles, hand_over_media, handing, handing_here,
    handing_without_helper, is_a_sound,
};
pub use popup::Window;
pub use preferences::Preferences;
pub use preparing::Preparing;
pub use presentation::{Chrome, Placing, Presenting, centred, fitted};
pub use presentation_pump::{PresentationPump, Turned};
pub use printing::Defaults as PrintDefaults;
pub use reader::{ReaderSupply, ReaderWords, Trusting};
pub use restriction::{
    Act, ActEntry, ActLevel, Chose, Entry, Question, Restrictions, Row, Scope, Subject, act_chosen,
    asked, chosen, declined, told, went_ahead,
};
pub use said::{Said, Warning};
pub use side::Side;
pub use status::{
    cannot_open, drew_after_all, no_pages, on_screen, still_drawing, stopped_drawing,
};
pub use trace::{Topic, Trace, parse_topics};
pub use viewer_seat::{kept_edits, stamp};
pub use wheel::{
    DiscreteWheel, SCROLL_NOTCH, WheelTravel, ZOOM_PIXELS, ZoomTravel, ZoomWheel, magnification,
    placement_receipt,
};

/// The third-party notices every binary in this tree is obliged to carry with it.
///
/// **A licence obligation rather than a courtesy, and it is a host's rather than a crate's.** Both
/// licences covering the standard 14 font programs (§9.6.2.2) that `pdf-font` compiles in require a
/// *binary* distribution to reproduce their notices "in the documentation and/or other materials
/// provided with the distribution", and every program a person runs out of this tree is such a
/// distribution. It is here, beside [`keys::WindowAct::Notices`], because it was `viewer-ui`'s
/// private constant while the two native hosts shipped the same font programs and showed nothing at
/// all — the third copy of a decision being where two hosts stop agreeing, one more time.
pub const NOTICE: &str = include_str!("../../../NOTICE");
